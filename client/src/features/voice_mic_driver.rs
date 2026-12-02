use tokio::sync::mpsc::UnboundedReceiver;

use super::*;
use crate::features::settings_mic_status::{Levels, Status};
use crate::mic_profile::{Calibration, Config, Context};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Mode {
    #[default]
    Idle,
    Monitor,
    Record,
    Analyze,
    Ready,
    Before,
    After,
}

#[derive(Clone, Debug)]
pub(crate) enum Failure {
    Device(String),
    Adjustment(String),
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self::Device(message)
    }
}

impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        Self::Device(message.into())
    }
}

impl Failure {
    pub(crate) fn status(&self) -> Status {
        match self {
            Self::Device(_) => Status::Unavailable,
            Self::Adjustment(_) => Status::AdjustmentFailed,
        }
    }

    pub(crate) fn message(&self) -> &str {
        match self {
            Self::Device(message) | Self::Adjustment(message) => message,
        }
    }
}

struct Recording {
    _mic: MicCapture,
    rx: crate::audio_queue::AudioReceiver<f32>,
    faults: UnboundedReceiver<AudioFault>,
    start: Instant,
    checked: Instant,
    context: Context,
    config: Config,
    frames: Vec<calibration::Hop>,
}

impl Recording {
    fn start(state: Store<AppState>) -> Result<Self, String> {
        let (tx, rx) = crate::audio_queue::channel();
        let (fault_tx, faults) = unbounded_channel();
        let mic = MicCapture::start(
            tx,
            state,
            Arc::new(AtomicBool::new(false)),
            Arc::new(GateStats::default()),
            fault_tx,
        )?;
        let context = calibration::context(&state.peek())?;
        Ok(Self {
            _mic: mic,
            rx,
            faults,
            start: Instant::now(),
            checked: Instant::now(),
            context,
            config: Config::from_state(&state.peek()),
            frames: Vec::with_capacity(calibration::SECONDS as usize * 100),
        })
    }

    fn collect(&mut self, state: &AppState) -> Result<u32, String> {
        if self.faults.try_recv().is_ok() {
            return Err(
                "The microphone became unavailable. Reconnect it and repeat the adjustment.".into(),
            );
        }
        if self.checked.elapsed() > std::time::Duration::from_millis(500) {
            if calibration::context(state)? != self.context {
                return Err("The audio device changed. Repeat the microphone adjustment.".into());
            }
            self.checked = Instant::now();
        }
        let mut peak = 0.0_f32;
        while let Ok(frame) = self.rx.try_recv() {
            let Some(elapsed) = frame.captured.checked_duration_since(self.start) else {
                continue;
            };
            if !frame.is_fresh() || elapsed.as_secs_f32() >= calibration::SECONDS as f32 {
                continue;
            }
            if self.frames.len() >= calibration::MAX_FRAMES {
                return Err(
                    "The microphone returned invalid audio. Try another input device.".into(),
                );
            }
            peak = frame.samples.iter().fold(peak, |peak, s| peak.max(s.abs()));
            self.frames.push(calibration::Hop {
                at: elapsed.as_secs_f32(),
                samples: frame.samples,
            });
        }
        Ok((peak * 1000.0).round().clamp(0.0, 1000.0) as u32)
    }
}

pub(crate) struct Prepared {
    analysis: calibration::Analysis,
    context: Context,
    original: Config,
}

struct Job {
    handle: tokio::task::JoinHandle<Result<Prepared, String>>,
    cancel: Arc<AtomicBool>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.handle.abort();
    }
}

struct Player {
    _playback: PlaybackMixer,
    task: tokio::task::JoinHandle<()>,
    faults: UnboundedReceiver<AudioFault>,
}

struct ComparisonAudio<'a> {
    frames: std::slice::Chunks<'a, f32>,
    resampler: Option<AudioResampler>,
    output: Vec<f32>,
    rate: usize,
    finished: bool,
}

impl<'a> ComparisonAudio<'a> {
    fn new(samples: &'a [f32], rate: u32) -> Self {
        Self {
            frames: samples.chunks(FRAME_SAMPLES),
            resampler: AudioResampler::new(SAMPLE_RATE, rate),
            output: Vec::new(),
            rate: rate as usize,
            finished: false,
        }
    }

    fn refill(&mut self, handle: &PlaybackHandle, track: u64) -> bool {
        let Some(mut queued) = handle.queued_samples(track) else {
            return true;
        };
        if queued <= self.rate / 2 {
            // A recorded clip can stay ahead of device callbacks without a 10 ms producer timer.
            while queued < self.rate && !self.finished {
                let Some(frame) = self.frames.next() else {
                    self.finished = true;
                    break;
                };
                let samples = if let Some(resampler) = &mut self.resampler {
                    resampler.process_into(frame, &mut self.output);
                    &self.output[..]
                } else {
                    frame
                };
                let Some((depth, _, _, _)) =
                    handle.push(track, samples, self.rate as u32, self.rate + samples.len())
                else {
                    return true;
                };
                queued = depth;
            }
        }
        self.finished && queued == 0
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Player {
    fn start(state: Store<AppState>, data: Arc<Prepared>, after: bool) -> Result<Self, String> {
        let controls = AudioControls::from_state(&state.peek());
        controls.deafened.store(false, Ordering::Relaxed);
        controls.gains.lock().clear();
        let (reference, _rx) = crate::audio_queue::reference_channel();
        let (fault_tx, faults) = unbounded_channel();
        let playback = PlaybackMixer::start(state, controls, reference, fault_tx);
        if !playback.is_open() {
            return Err("No audio output is available for the microphone test.".into());
        }
        let handle = playback.handle();
        let track = handle.add_buffered_track("mic-comparison".into());
        let task = tokio::spawn(async move {
            let samples = if after {
                &data.analysis.recommended
            } else {
                &data.analysis.current
            };
            let mut audio = ComparisonAudio::new(samples, handle.rate());
            while !audio.refill(&handle, track) {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            // The final samples may still be in the device's own output buffer.
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            handle.remove_track(track);
        });
        Ok(Self {
            _playback: playback,
            task,
            faults,
        })
    }
}

/// What the microphone panel draws; the panel sets `mode` and `error`, the loop the rest.
#[derive(Default)]
pub(crate) struct Panel {
    pub mode: Mode,
    pub elapsed: u64,
    /// The local test's gate peak, gate open, raw peak and processed peak.
    pub level: (u32, bool, u32, u32),
    pub status: Status,
    pub error: Option<Failure>,
    pub recording_peak: u32,
    pub prepared: Option<Arc<Prepared>>,
}

impl Panel {
    /// The panel's button: a mode, and whether it clears the last failure first.
    pub(crate) fn choose(&mut self, mode: Mode, clear_error: bool) {
        if clear_error {
            self.error = None;
        }
        self.mode = mode;
    }
}

/// `MicrophoneTestPanel`'s loop while it is shown: every 30 ms it moves the mode on and
/// re-reads the levels. `exclusive` hears whether an adjustment holds the panel.
pub(crate) async fn drive(
    mut state: Store<AppState>,
    mut panel: Store<Panel>,
    mut exclusive: impl FnMut(bool),
) {
    let mut monitor: Option<MicrophoneTest> = None;
    let mut recording: Option<Recording> = None;
    let mut job: Option<Job> = None;
    let mut player: Option<Player> = None;
    let mut playing = Mode::Idle;
    let mut context_checked = Instant::now();
    let mut feedback = Levels::default();
    let mut feedback_context = None;
    loop {
        if (!state.peek().audio_settings || in_call(&state.peek()))
            && panel.peek().mode != Mode::Idle
        {
            panel.write().mode = Mode::Idle;
        }
        let selected = panel.peek().mode;
        exclusive(!matches!(selected, Mode::Idle | Mode::Monitor));
        if selected != Mode::Monitor {
            monitor = None;
        }
        if selected != Mode::Record {
            recording = None;
        }
        if selected != Mode::Analyze {
            job = None;
        }
        if !matches!(selected, Mode::Before | Mode::After) {
            player = None;
            playing = Mode::Idle;
        }
        if selected == Mode::Idle && panel.peek().prepared.is_some() {
            panel.write().prepared = None;
        }
        let update: Result<(), Failure> = async {
            if selected == Mode::Monitor {
                if monitor.as_ref().is_some_and(|m| m.devices != devices(&state.peek())) { monitor = None; }
                if monitor.is_none() { monitor = MicrophoneTest::start(state, || panel.peek().mode == Mode::Monitor).await?; }
                if let Some(test) = &mut monitor {
                    let next = test.update(&state.peek())?;
                    if panel.peek().level != next { panel.write().level = next; }
                    let fallback = test.denoise_fallback();
                    if state.peek().denoise_fallback != fallback { state.write().denoise_fallback = fallback; }
                }
            } else if selected == Mode::Record {
                if recording.is_none() { panel.write().prepared = None; recording = Some(Recording::start(state)?); panel.write().elapsed = 0; }
                if let Some(capture) = &mut recording {
                    panel.write().recording_peak = capture.collect(&state.peek())?;
                    let milliseconds = capture.start.elapsed().as_millis() as u64;
                    if panel.peek().elapsed != milliseconds { panel.write().elapsed = milliseconds; }
                    if milliseconds >= calibration::SECONDS * 1000 {
                        let context = capture.context.clone();
                        let config = capture.config;
                        let frames = std::mem::take(&mut capture.frames);
                        recording = None;
                        let cancel = Arc::new(AtomicBool::new(false));
                        let worker_cancel = cancel.clone();
                        let handle = tokio::task::spawn_blocking(move || {
                            let analysis = calibration::analyze(frames, config, worker_cancel)?;
                            Ok(Prepared { analysis, context, original: config })
                        });
                        job = Some(Job { handle, cancel });
                        panel.write().mode = Mode::Analyze;
                    }
                }
            } else if selected == Mode::Analyze {
                if job.as_ref().is_some_and(|job| job.handle.is_finished()) {
                    if let Some(job) = &mut job {
                        let result = (&mut job.handle).await.map_err(|e| Failure::Adjustment(format!("Microphone analysis failed: {e}")))?.map_err(Failure::Adjustment)?;
                        if calibration::context(&state.peek())? != result.context { return Err("The audio device changed. Repeat the microphone adjustment.".into()); }
                        let mut next = panel.write();
                        next.prepared = Some(Arc::new(result));
                        next.mode = Mode::Ready;
                    }
                    job = None;
                }
            } else if matches!(selected, Mode::Ready | Mode::Before | Mode::After) {
                let data = panel.peek().prepared.clone();
                if let Some(data) = data {
                    if Config::from_state(&state.peek()) != data.original {
                        return Err("The audio device or settings changed. Repeat the microphone adjustment.".into());
                    }
                    if context_checked.elapsed() > std::time::Duration::from_millis(500) {
                        if calibration::context(&state.peek())? != data.context { return Err("The audio device changed. Repeat the microphone adjustment.".into()); }
                        context_checked = Instant::now();
                    }
                    if matches!(selected, Mode::Before | Mode::After) {
                        if playing != selected { player = None; player = Some(Player::start(state, data, selected == Mode::After)?); playing = selected; }
                        if player.as_mut().is_some_and(|p| p.faults.try_recv().is_ok()) { return Err("The audio device changed. Repeat the microphone adjustment.".into()); }
                        if player.as_ref().is_some_and(|p| p.task.is_finished()) { panel.write().mode = Mode::Ready; }
                    }
                }
            }
            Ok(())
        }.await;
        if let Err(message) = update {
            let mut next = panel.write();
            next.error = Some(message);
            next.mode = Mode::Idle;
        }
        let monitoring = monitor.is_some() && panel.peek().mode == Mode::Monitor;
        let capturing = monitoring || recording.is_some();
        if state.peek().mic_test_active != capturing {
            state.write().mic_test_active = capturing;
        }
        let current = state.peek();
        let connected = current.voice.phase() == VoicePhase::Connected
            || current
                .dm_call
                .as_ref()
                .is_some_and(|c| c.phase == crate::features::dm_call_view::Phase::Connected);
        let context = (
            devices(&current),
            Config::from_state(&current),
            monitoring,
            connected,
        );
        if feedback_context.as_ref() != Some(&context) {
            feedback = Levels::default();
            feedback_context = Some(context);
        }
        let level = panel.peek().level;
        let next = if (monitoring || connected) && current.mic_volume == 0 {
            Status::ZeroVolume
        } else if connected && current.voice.deafened() {
            Status::Deafened
        } else if connected && current.voice.muted() {
            Status::Muted
        } else if connected
            && (current.active_input_device.is_none()
                || current
                    .dm_call
                    .as_ref()
                    .is_some_and(|c| c.microphone_error.is_some()))
        {
            Status::Unavailable
        } else if let Some(failure) = panel.peek().error.as_ref() {
            failure.status()
        } else if monitoring {
            feedback.sample(Instant::now(), level.2, if level.1 { level.3 } else { 0 })
        } else if connected {
            feedback.sample(
                Instant::now(),
                current.mic_level_pre,
                if current.voice.speaking {
                    current.mic_level
                } else {
                    0
                },
            )
        } else {
            Status::Idle
        };
        drop(current);
        if panel.peek().status != next {
            panel.write().status = next;
        }
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    }
}

/// The panel's Apply: saves the recommendation for this device and hands it to the voice service.
pub(crate) fn apply_recommendation(
    mut state: Store<AppState>,
    mut settings: Store<crate::settings::ClientSettings>,
    voice: &VoiceTx,
    mut panel: Store<Panel>,
) {
    let data = panel.peek().prepared.clone();
    if let Some(data) = data {
        if data.analysis.keep_current {
            return;
        }
        if calibration::context(&state.peek()).as_ref() != Ok(&data.context)
            || Config::from_state(&state.peek()) != data.original
        {
            let mut next = panel.write();
            next.error = Some(Failure::Adjustment(
                "The audio device or settings changed. Repeat the microphone adjustment.".into(),
            ));
            next.mode = Mode::Idle;
            return;
        }
        let mut next = settings.peek().clone();
        data.analysis.config.apply_settings(&mut next);
        crate::mic_profile::remember(
            &mut next.mic_calibrations,
            Calibration {
                version: 1,
                context: data.context.clone(),
                config: data.analysis.config,
            },
        );
        settings.set(next.clone());
        crate::settings::save(&next);
        data.analysis.config.apply_state(&mut state.write());
        voice.send(VoiceCmd::ApplyMicrophone {
            config: data.analysis.config,
        });
        panel.write().mode = Mode::Idle;
    }
}

/// The analysis as the panel words it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Recommendation {
    pub config: Config,
    pub keep_current: bool,
    pub limited_gain: bool,
    pub background_noise: bool,
}

pub(crate) fn recommendation(panel: &Panel) -> Option<Recommendation> {
    panel.prepared.as_ref().map(|data| Recommendation {
        config: data.analysis.config,
        keep_current: data.analysis.keep_current,
        limited_gain: data.analysis.limited_gain,
        background_noise: data.analysis.background_noise,
    })
}

pub(crate) const ADJUST_MILLIS: u64 = calibration::SECONDS * 1000;

/// The meter's fill, 0–100: the recording's peak, the local test's, or the call's.
pub(crate) fn meter_level(panel: &Panel, busy: bool, call_level: u32) -> u32 {
    let selected = panel.mode;
    if selected == Mode::Record {
        peak_to_meter_pct(panel.recording_peak)
    } else if (!busy && selected != Mode::Monitor)
        || matches!(
            panel.status,
            Status::Muted | Status::Deafened | Status::Unavailable
        )
    {
        0
    } else if selected == Mode::Monitor {
        peak_to_meter_pct(panel.level.3)
    } else {
        peak_to_meter_pct(call_level)
    }
}

/// What the adjustment asks for at `seconds` into its recording.
pub(crate) fn instruction(seconds: f32) -> &'static str {
    if seconds < calibration::NORMAL_START {
        "Stay quiet while we measure the room."
    } else if seconds < calibration::SOFT_START {
        "Read the text in your normal voice."
    } else if seconds < calibration::QUIET_START {
        "Read the same text softly, without whispering or moving away from the microphone."
    } else {
        "Stay quiet again."
    }
}

/// Whether the text to read is still shown at `seconds`.
pub(crate) fn reading(seconds: f32) -> bool {
    seconds < calibration::QUIET_START
}

pub(crate) fn busy(state: &AppState) -> bool {
    in_call(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_playback_preserves_every_sample_despite_irregular_refill_timing() {
        let samples: Vec<_> = (0..SAMPLE_RATE as usize * 3)
            .map(|i| (i as f32 * 0.021).sin() * 0.3 + (i as f32 * 0.053).sin() * 0.1)
            .collect();
        for rate in [44_100, 48_000, 96_000, 192_000] {
            let controls = AudioControls::from_state(&AppState::empty());
            let handle = PlaybackHandle {
                tracks: Arc::new(Mutex::new(MixerTracks::default())),
                device_rate: Arc::new(AtomicU32::new(rate)),
                gains: controls.gains,
                stream_gains: controls.stream_gains,
                soundboard_pct: controls.soundboard_pct,
            };
            let track = handle.add_buffered_track("mic-comparison".into());
            let mut audio = ComparisonAudio::new(&samples, rate);
            let mut expected = Vec::new();
            let mut resampler = AudioResampler::new(SAMPLE_RATE, rate);
            let mut scratch = Vec::new();
            for frame in samples.chunks(FRAME_SAMPLES) {
                if let Some(resampler) = &mut resampler {
                    resampler.process_into(frame, &mut scratch);
                    expected.extend_from_slice(&scratch);
                } else {
                    expected.extend_from_slice(frame);
                }
            }
            let mut actual = Vec::new();
            let mut step = 0;
            while !audio.refill(&handle, track) {
                let queued = handle.queued_samples(track).unwrap();
                assert!(queued <= rate as usize + rate as usize / 20);
                let requested = rate as usize * [10, 80, 250, 400, 30][step % 5] / 1000;
                if audio.frames.len() > 0 {
                    assert!(
                        queued >= requested,
                        "playback starved before the clip ended"
                    );
                }
                let mut tracks = handle.tracks.lock();
                for _ in 0..requested.min(queued) {
                    actual.push(next_playback_sample(&mut tracks));
                }
                step += 1;
                assert!(step < 100);
            }
            assert_eq!(actual, expected, "recorded waveform changed at {rate} Hz");
            assert_eq!(handle.tracks.lock().buffers[&track].starved, 0);
            handle.remove_track(track);
            assert!(handle.queued_samples(track).is_none());
        }
    }

    #[test]
    fn analysis_rejection_keeps_adjustment_available_instead_of_device_remedy() {
        let failure = Failure::Adjustment(
            "The adjustment could not separate your voice from background noise. Test the microphone to check the input; your settings have not changed.".into(),
        );
        assert_eq!(failure.status(), Status::AdjustmentFailed);
        assert_eq!(failure.status().action(), None);
        assert!(failure.message().contains("background noise"));
        let device = Failure::from("No microphone is available. Connect one and try again.");
        assert_eq!(device.status(), Status::Unavailable);
        assert_eq!(device.status().action(), Some("Check devices"));
    }

    #[test]
    fn the_meter_follows_the_recording_the_local_test_or_the_call() {
        let mut panel = Panel {
            mode: Mode::Record,
            recording_peak: 1000,
            ..Panel::default()
        };
        assert_eq!(meter_level(&panel, false, 0), 100);
        panel.mode = Mode::Idle;
        assert_eq!(
            meter_level(&panel, false, 1000),
            0,
            "idle and not in a call"
        );
        assert_eq!(meter_level(&panel, true, 1000), 100, "the call's level");
        panel.status = Status::Muted;
        assert_eq!(meter_level(&panel, true, 1000), 0);
        panel.status = Status::Good;
        panel.mode = Mode::Monitor;
        panel.level = (0, true, 0, 1000);
        assert_eq!(meter_level(&panel, false, 0), 100);
    }

    #[test]
    fn the_adjustment_walks_through_its_phases_by_the_clock() {
        assert_eq!(instruction(0.0), "Stay quiet while we measure the room.");
        assert_eq!(instruction(2.0), "Read the text in your normal voice.");
        assert!(instruction(8.0).starts_with("Read the same text softly"));
        assert_eq!(instruction(14.0), "Stay quiet again.");
        assert!(reading(13.0) && !reading(14.0));
        assert_eq!(ADJUST_MILLIS, 15_000);
        let mut panel = Panel {
            error: Some(Failure::from("gone")),
            ..Panel::default()
        };
        panel.choose(Mode::Record, false);
        assert!(panel.error.is_some());
        panel.choose(Mode::Monitor, true);
        assert!(panel.error.is_none() && panel.mode == Mode::Monitor);
        assert!(recommendation(&panel).is_none());
    }
}
