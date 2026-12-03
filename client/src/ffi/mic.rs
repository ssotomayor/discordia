//! The microphone test, level meter and 15 s adjustment of the Audio settings
//! (`MicrophoneTestPanel`): the same loop, run while the front end shows the panel.

use super::*;
use crate::features::settings_mic_status::Status;
use crate::features::voice::mic_test::driver::{self, Mode, Panel};
use crate::store::StoreOwner;

/// The panel's loop while it is on screen.
pub(super) struct MicPanel {
    panel: Store<Panel>,
    _owner: StoreOwner,
    tasks: [tokio::task::JoinHandle<()>; 2],
}

impl Drop for MicPanel {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

pub(super) type MicPanelSlot = RefCell<Option<MicPanel>>;

/// `MicrophoneTestPanel`'s mode: the panel sets it, the core moves it on when a step ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MicTestMode {
    Idle,
    Monitor,
    Record,
    Analyze,
    Ready,
    Before,
    After,
}

/// `settings_mic_status::Status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MicStatus {
    Idle,
    Listening,
    Good,
    InputHigh,
    OutputHigh,
    Muted,
    Deafened,
    ZeroVolume,
    Unavailable,
    AdjustmentFailed,
}

/// The adjustment's result as the panel words it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MicRecommendation {
    pub profile: MicProfile,
    /// 0–200 percent.
    pub volume: u32,
    /// The gate's peak in thousandths.
    pub threshold: u32,
    /// The threshold as the panel shows it (`peak_to_db_label`).
    pub sensitivity_label: String,
    /// Nothing improved: Apply and "Listen to recommended" are not offered.
    pub keep_current: bool,
    pub limited_gain: bool,
    pub background_noise: bool,
}

/// Peaks are thousandths of full scale.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MicTest {
    pub mode: MicTestMode,
    pub status: MicStatus,
    /// The status in the client's English: heading, detail and its button, if any.
    pub status_title: String,
    pub status_detail: String,
    pub status_action: Option<String>,
    /// The local test's processed level.
    pub monitor_peak: u32,
    /// The adjustment's raw level.
    pub recording_peak: u32,
    /// The call's level (`mic_level`).
    pub call_peak: u32,
    /// The meter's fill, 0–100, as the panel draws it.
    pub meter_percent: u32,
    pub elapsed_ms: u64,
    pub total_ms: u64,
    /// While recording: what to do now, and whether the text to read is shown.
    pub instruction: Option<String>,
    pub reading: bool,
    pub recommendation: Option<MicRecommendation>,
    pub error: Option<String>,
    /// A voice channel or DM call: the test waits for it to end.
    pub in_call: bool,
}

#[uniffi::export]
impl Core {
    /// The panel is on screen (true) or gone (false): only then does the loop run,
    /// every 30 ms, as it does while `MicrophoneTestPanel` is mounted.
    pub async fn set_mic_test_open(&self, open: bool) -> Answer<()> {
        self.run(move |inner| async move {
            if open {
                inner.open_mic_panel()?;
            } else {
                inner.close_mic_panel();
            }
            Ok(())
        })
        .await
    }

    pub async fn mic_test(&self) -> Answer<MicTest> {
        self.run(|inner| async move {
            let panel = inner.mic_panel.borrow().as_ref().map(|p| p.panel);
            let state = inner.state().ok();
            let empty = AppState::empty();
            let s = state.as_ref().map(|s| s.read());
            let s = s.as_deref().unwrap_or(&empty);
            Ok(match panel {
                Some(panel) => mic_test(&panel.read(), s),
                None => mic_test(&Panel::default(), s),
            })
        })
        .await
    }

    /// Opens the panel first when it is not; `Record` starts the 15 s adjustment.
    pub async fn set_mic_test_mode(&self, mode: MicTestMode, clear_error: bool) -> Answer<()> {
        self.run(move |inner| async move {
            let mut panel = inner.open_mic_panel()?;
            panel.write().choose(mode_of(mode), clear_error);
            Ok(())
        })
        .await
    }

    /// Saves and applies the recommendation, remembering it for this device.
    pub async fn apply_mic_recommendation(&self) -> Answer<()> {
        self.run(|inner| async move {
            let panel = inner
                .mic_panel
                .borrow()
                .as_ref()
                .map(|p| p.panel)
                .ok_or(NO_RECOMMENDATION)?;
            let voice = inner.settings_voice()?;
            driver::apply_recommendation(inner.state()?, inner.settings()?, &voice, panel);
            Ok(())
        })
        .await
    }
}

const NO_RECOMMENDATION: &str = "There is no recommendation to apply.";

impl Inner {
    fn open_mic_panel(self: &Rc<Self>) -> Answer<Store<Panel>> {
        if let Some(open) = self.mic_panel.borrow().as_ref() {
            return Ok(open.panel);
        }
        let mut state = self.state()?;
        if !state.peek().audio_settings {
            state.write().audio_settings = true;
        }
        let (panel, owner) = Store::new(Panel::default());
        let looping = tokio::task::spawn_local(driver::drive(state, panel, |_| {}));
        let listener = self.listener.clone();
        let mut changes = panel.changes();
        let heard = tokio::task::spawn_local(async move {
            while changes.changed().await.is_ok() {
                tokio::time::sleep(QUIET).await;
                changes.borrow_and_update();
                listener.changed();
            }
        });
        *self.mic_panel.borrow_mut() = Some(MicPanel {
            panel,
            _owner: owner,
            tasks: [looping, heard],
        });
        Ok(panel)
    }

    /// As the panel's unmount and the dialog's close.
    pub(super) fn close_mic_panel(&self) {
        if self.mic_panel.borrow_mut().take().is_none() {
            return;
        }
        if let Ok(mut state) = self.state() {
            let mut s = state.write();
            s.mic_test_active = false;
            s.audio_settings = false;
        }
    }
}

fn mode_of(mode: MicTestMode) -> Mode {
    match mode {
        MicTestMode::Idle => Mode::Idle,
        MicTestMode::Monitor => Mode::Monitor,
        MicTestMode::Record => Mode::Record,
        MicTestMode::Analyze => Mode::Analyze,
        MicTestMode::Ready => Mode::Ready,
        MicTestMode::Before => Mode::Before,
        MicTestMode::After => Mode::After,
    }
}

fn mode_record(mode: Mode) -> MicTestMode {
    match mode {
        Mode::Idle => MicTestMode::Idle,
        Mode::Monitor => MicTestMode::Monitor,
        Mode::Record => MicTestMode::Record,
        Mode::Analyze => MicTestMode::Analyze,
        Mode::Ready => MicTestMode::Ready,
        Mode::Before => MicTestMode::Before,
        Mode::After => MicTestMode::After,
    }
}

fn status_record(status: Status) -> MicStatus {
    match status {
        Status::Idle => MicStatus::Idle,
        Status::Listening => MicStatus::Listening,
        Status::Good => MicStatus::Good,
        Status::InputHigh => MicStatus::InputHigh,
        Status::OutputHigh => MicStatus::OutputHigh,
        Status::Muted => MicStatus::Muted,
        Status::Deafened => MicStatus::Deafened,
        Status::ZeroVolume => MicStatus::ZeroVolume,
        Status::Unavailable => MicStatus::Unavailable,
        Status::AdjustmentFailed => MicStatus::AdjustmentFailed,
    }
}

pub(crate) fn mic_test(panel: &Panel, s: &AppState) -> MicTest {
    let in_call = driver::busy(s);
    let elapsed_ms = panel.elapsed.min(driver::ADJUST_MILLIS);
    let seconds = elapsed_ms as f32 / 1000.0;
    let recording = panel.mode == Mode::Record;
    MicTest {
        mode: mode_record(panel.mode),
        status: status_record(panel.status),
        status_title: panel.status.title().into(),
        status_detail: panel.status.detail().into(),
        status_action: panel.status.action().map(Into::into),
        monitor_peak: panel.level.3,
        recording_peak: panel.recording_peak,
        call_peak: s.mic_level,
        meter_percent: driver::meter_level(panel, in_call, s.mic_level),
        elapsed_ms,
        total_ms: driver::ADJUST_MILLIS,
        instruction: recording.then(|| driver::instruction(seconds).into()),
        reading: recording && driver::reading(seconds),
        recommendation: driver::recommendation(panel).map(|r| MicRecommendation {
            profile: settings::profile_of(r.config.processing.profile),
            volume: u32::from(r.config.volume),
            threshold: r.config.threshold,
            sensitivity_label: crate::features::voice::peak_to_db_label(r.config.threshold),
            keep_current: r.keep_current,
            limited_gain: r.limited_gain,
            background_noise: r.background_noise,
        }),
        error: panel.error.as_ref().map(|f| f.message().to_string()),
        in_call,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::voice::mic_test::driver::Failure;

    #[test]
    fn the_panel_reads_its_mode_levels_and_failure() {
        let mut s = AppState::empty();
        s.mic_level = 1000;
        let panel = Panel {
            mode: Mode::Record,
            elapsed: 2_500,
            recording_peak: 1000,
            status: Status::Good,
            ..Panel::default()
        };
        let test = mic_test(&panel, &s);
        assert_eq!(test.mode, MicTestMode::Record);
        assert_eq!(test.meter_percent, 100);
        assert_eq!(test.call_peak, 1000);
        assert_eq!(test.total_ms, 15_000);
        assert_eq!(
            test.instruction.as_deref(),
            Some("Read the text in your normal voice.")
        );
        assert!(test.reading && !test.in_call);
        assert_eq!(test.status_title, "Good level");
        assert!(test.status_action.is_none());

        let failed = Panel {
            error: Some(Failure::from(
                "No microphone is available. Connect one and try again.",
            )),
            status: Status::Unavailable,
            ..Panel::default()
        };
        let test = mic_test(&failed, &AppState::empty());
        assert_eq!(test.status, MicStatus::Unavailable);
        assert_eq!(test.status_action.as_deref(), Some("Check devices"));
        assert!(test.error.unwrap().starts_with("No microphone"));
        assert_eq!(test.meter_percent, 0);
        assert!(test.instruction.is_none() && test.recommendation.is_none());
    }

    #[test]
    fn every_mode_maps_both_ways() {
        for mode in [
            MicTestMode::Idle,
            MicTestMode::Monitor,
            MicTestMode::Record,
            MicTestMode::Analyze,
            MicTestMode::Ready,
            MicTestMode::Before,
            MicTestMode::After,
        ] {
            assert_eq!(mode_record(mode_of(mode)), mode);
        }
    }
}
