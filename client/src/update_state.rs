//! The update dialog's state machine and words, shared by the Dioxus panel and the FFI.

use std::path::PathBuf;
use std::time::SystemTime;

use crate::version::Update;

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Check {
    #[default]
    Idle,
    Searching,
    Current,
    Local,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Phase {
    #[default]
    Offered,
    Downloading,
    Ready(PathBuf),
    Leaving(PathBuf),
    Installing,
    Finished,
    Opened,
    Failed(String),
}

impl Phase {
    /// An install under way: the app must not close before it does.
    pub fn prevents_close(&self) -> bool {
        matches!(
            self,
            Phase::Leaving(_) | Phase::Installing | Phase::Finished
        )
    }
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub offer: Option<Update>,
    pub check: Check,
    pub phase: Phase,
    pub progress: (u64, Option<u64>),
    pub checked: Option<SystemTime>,
    pub dismissed: bool,
    pub in_call: bool,
    pub install_error: Option<String>,
}

impl State {
    #[cfg(any(target_os = "android", test, feature = "ffi"))]
    pub(crate) fn android_install_finished(&mut self, path: PathBuf, result: Result<bool, String>) {
        match result {
            Ok(true) => self.phase = Phase::Finished,
            result => {
                self.install_error = Some(match result {
                    Ok(false) => "Installation cancelled. The verified download is ready to retry."
                        .to_owned(),
                    Err(error) => error,
                    Ok(true) => unreachable!(),
                });
                self.phase = Phase::Ready(path);
            }
        }
    }

    pub(crate) fn can_check(&self) -> bool {
        self.check != Check::Searching
            && matches!(
                self.phase,
                Phase::Offered | Phase::Failed(_) | Phase::Opened
            )
    }

    pub(crate) fn download_finished(&mut self, result: Option<Result<PathBuf, String>>) {
        self.phase = match result {
            Some(Ok(path)) => Phase::Ready(path),
            Some(Err(error)) => Phase::Failed(error),
            None => {
                self.progress = (0, None);
                Phase::Offered
            }
        };
    }

    pub(crate) fn checked(&mut self, result: Result<crate::version::CheckResult, String>) {
        self.checked = Some(SystemTime::now());
        match result {
            Ok(crate::version::CheckResult::Available(offer)) => {
                if self.offer.as_ref() != Some(&offer) {
                    self.dismissed = false;
                    self.phase = Phase::Offered;
                    self.install_error = None;
                }
                self.offer = Some(offer);
                self.check = Check::Idle;
            }
            Ok(crate::version::CheckResult::Current) => self.check = Check::Current,
            Ok(crate::version::CheckResult::Local) => self.check = Check::Local,
            Err(message) => self.check = Check::Failed(message),
        }
    }
    /// The check button: false when a check or a download is under way.
    pub(crate) fn begin_check(&mut self) -> bool {
        if !self.can_check() {
            return false;
        }
        self.check = Check::Searching;
        true
    }

    /// The offer a download may start for: none while checking or past the offer.
    pub(crate) fn download_offer(&self) -> Option<Update> {
        if self.check == Check::Searching
            || !matches!(self.phase, Phase::Offered | Phase::Failed(_))
        {
            return None;
        }
        self.offer.clone().filter(|offer| offer.download.is_some())
    }

    pub(crate) fn start_download(&mut self) {
        self.phase = Phase::Downloading;
        self.install_error = None;
        self.progress = (0, None);
        self.dismissed = false;
    }

    /// The verified download an install may start from: never in a call.
    pub(crate) fn install_path(&self) -> Option<PathBuf> {
        if self.in_call {
            return None;
        }
        match &self.phase {
            Phase::Ready(path) => Some(path.clone()),
            _ => None,
        }
    }

    /// Once the session is left (trap 17); never in a call.
    pub(crate) fn leaving_path(&self) -> Option<PathBuf> {
        if self.in_call {
            return None;
        }
        match &self.phase {
            Phase::Leaving(path) => Some(path.clone()),
            _ => None,
        }
    }
}

/// Whether a voice channel or a DM call holds the app, as the account's effect reads it.
pub(crate) fn in_call(state: &crate::state::AppState) -> bool {
    state.dm_call.is_some()
        || matches!(
            state.voice.phase(),
            crate::state::VoicePhase::Connecting | crate::state::VoicePhase::Connected
        )
}

/// The panel's heading; `android` words the install as Android does.
pub(crate) fn title(state: &State, android: bool) -> &'static str {
    match &state.phase {
        Phase::Downloading => "Downloading update…",
        Phase::Ready(_) => "Ready to install",
        Phase::Leaving(_) => "Closing your session…",
        Phase::Installing => "Installing update…",
        Phase::Finished if android => "Update installed. Open Discordia to continue.",
        Phase::Finished => "Installed — restarting Discordia.",
        Phase::Opened => "Verified — finish in the installer window.",
        Phase::Failed(_) => "Update failed",
        _ if state.offer.is_some() => "A new version is available",
        _ if state.check == Check::Searching => "Checking for updates…",
        _ if matches!(state.check, Check::Failed(_)) => "Could not check for updates",
        _ if state.check == Check::Current => "You're up to date",
        _ if state.check == Check::Local => "Local build",
        _ => "Keep Discordia up to date",
    }
}

pub(crate) fn detail(state: &State, android: bool) -> &'static str {
    match &state.phase {
        Phase::Ready(_) if android => {
            "Android will ask you to confirm installation. Your account and settings are kept."
        }
        Phase::Ready(_) => "The app restarts only when you choose.",
        Phase::Downloading => "You can keep using Discordia.",
        Phase::Leaving(_) | Phase::Installing | Phase::Finished => {
            if android {
                "Allow updates from Discordia if Android asks, then confirm installation."
            } else {
                "Do not close Discordia while the update is installed."
            }
        }
        _ if state.check == Check::Local && state.offer.is_none() => {
            "This is a local build. Automatic updates are available in published releases."
        }
        _ if state.offer.is_some() && android => "Download now and install when it suits you.",
        _ if state.offer.is_some() => "Download now and restart when it suits you.",
        _ if state.check == Check::Current => "You're using the latest available version.",
        _ if matches!(state.check, Check::Failed(_)) => "Check your connection and try again.",
        _ => "Check for a new version whenever you want.",
    }
}

/// The panel's icon: available, busy, success, error or local.
pub(crate) fn kind(state: &State) -> &'static str {
    match &state.phase {
        _ if state.install_error.is_some() => "error",
        Phase::Failed(_) => "error",
        Phase::Downloading | Phase::Leaving(_) | Phase::Installing => "busy",
        Phase::Ready(_) | Phase::Finished | Phase::Opened => "success",
        _ if state.offer.is_some() => "available",
        _ if state.check == Check::Searching => "busy",
        _ if matches!(state.check, Check::Failed(_)) => "error",
        _ if state.check == Check::Current => "success",
        _ if state.check == Check::Local => "local",
        _ => "available",
    }
}

/// While the verified download waits on a call.
pub(crate) fn call_note(android: bool) -> &'static str {
    if android {
        "Finish your call before installing. The download is ready."
    } else {
        "Finish your call before restarting. The download is ready."
    }
}

/// The verified download of `offer`, painting progress as the bar does; `None` when cancelled.
pub(crate) async fn fetch(
    offer: &Update,
    download: &crate::version::Download,
    cancelled: tokio::sync::oneshot::Receiver<()>,
    mut paint: impl FnMut(u64, Option<u64>),
) -> Option<Result<PathBuf, String>> {
    let mut painted = 0;
    download_or_cancel(
        cancelled,
        super::fetch_verified(
            &offer.tag,
            &download.asset,
            &download.asset_url,
            &download.signature_url,
            move |got, total| {
                if super::should_paint(got, painted, total) {
                    painted = got;
                    paint(got, total);
                }
            },
        ),
    )
    .await
}

pub(crate) async fn download_or_cancel<T>(
    cancelled: tokio::sync::oneshot::Receiver<()>,
    operation: impl std::future::Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        biased;
        _ = cancelled => None,
        result = operation => Some(result),
    }
}

#[cfg(test)]
pub(crate) fn offer(tag: &str) -> Update {
    Update {
        tag: tag.into(),
        url: "https://github.com/ssotomayor/discordia/releases".into(),
        download: Some(crate::version::Download {
            asset: "test".into(),
            asset_url: "https://example.invalid/test".into(),
            signature_url: "https://example.invalid/test.minisig".into(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;

    #[tokio::test]
    async fn cancellation_drops_an_active_download_and_skips_a_cancelled_one() {
        let (cancel, cancelled) = tokio::sync::oneshot::channel();
        cancel.send(()).unwrap();
        let result =
            download_or_cancel(cancelled, async { panic!("cancelled download started") }).await;
        assert_eq!(result, None::<()>);

        struct Dropped(Rc<std::cell::Cell<bool>>);
        impl Drop for Dropped {
            fn drop(&mut self) {
                self.0.set(true);
            }
        }
        let dropped = Rc::new(std::cell::Cell::new(false));
        let guard = Dropped(dropped.clone());
        let (cancel, cancelled) = tokio::sync::oneshot::channel();
        let (started, active) = tokio::sync::oneshot::channel();
        let operation = async move {
            let _guard = guard;
            started.send(()).unwrap();
            std::future::pending::<()>().await;
        };
        let cancellation = async move {
            active.await.unwrap();
            cancel.send(()).unwrap();
        };
        let (result, ()) = tokio::join!(download_or_cancel(cancelled, operation), cancellation);
        assert_eq!(result, None);
        assert!(dropped.get());
    }

    #[test]
    fn cancelling_a_download_resets_progress_and_retains_the_offer_for_retry() {
        let mut state = State {
            offer: Some(offer("v1")),
            phase: Phase::Downloading,
            progress: (30, Some(46)),
            ..Default::default()
        };
        state.download_finished(None);
        assert_eq!(state.phase, Phase::Offered);
        assert_eq!(state.progress, (0, None));
        assert_eq!(state.offer, Some(offer("v1")));
        state.download_finished(Some(Err("offline".into())));
        assert_eq!(state.phase, Phase::Failed("offline".into()));
        state.download_finished(Some(Ok("verified.apk".into())));
        assert_eq!(state.phase, Phase::Ready("verified.apk".into()));
    }

    #[test]
    fn a_failed_check_keeps_the_offer_and_a_new_release_restores_the_banner() {
        let mut state = State::default();
        state.checked(Ok(crate::version::CheckResult::Available(offer("v1"))));
        state.dismissed = true;
        state.checked(Err("offline".into()));
        assert_eq!(state.offer, Some(offer("v1")));
        assert!(state.dismissed);
        assert!(state.checked.is_some());
        assert!(state.can_check());
        state.checked(Ok(crate::version::CheckResult::Available(offer("v1"))));
        assert!(state.dismissed);
        state.checked(Ok(crate::version::CheckResult::Available(offer("v2"))));
        assert!(!state.dismissed);
        assert_eq!(state.offer, Some(offer("v2")));
    }

    #[test]
    fn android_cancel_and_failure_preserve_the_verified_download_for_retry() {
        let path = PathBuf::from("verified.apk");
        let mut state = State {
            phase: Phase::Installing,
            ..Default::default()
        };
        state.android_install_finished(path.clone(), Ok(false));
        assert_eq!(state.phase, Phase::Ready(path.clone()));
        assert!(state.install_error.as_ref().unwrap().contains("cancelled"));
        state.android_install_finished(path.clone(), Err("permission denied".into()));
        assert_eq!(state.phase, Phase::Ready(path.clone()));
        assert_eq!(state.install_error.as_deref(), Some("permission denied"));
        state.android_install_finished(path, Ok(true));
        assert_eq!(state.phase, Phase::Finished);
    }

    #[test]
    fn checks_distinguish_local_current_and_failure_and_wait_for_downloads() {
        let mut state = State::default();
        state.checked(Ok(crate::version::CheckResult::Local));
        assert_eq!(state.check, Check::Local);
        state.checked(Ok(crate::version::CheckResult::Current));
        assert_eq!(state.check, Check::Current);
        state.checked(Err("offline".into()));
        assert_eq!(state.check, Check::Failed("offline".into()));
        for phase in [
            Phase::Downloading,
            Phase::Ready("verified".into()),
            Phase::Leaving("verified".into()),
            Phase::Installing,
            Phase::Finished,
        ] {
            state.phase = phase;
            assert!(!state.can_check());
        }
        state.phase = Phase::Offered;
        state.check = Check::Searching;
        assert!(!state.can_check());
    }

    #[test]
    fn the_words_follow_the_phase_and_the_platform() {
        let mut state = State {
            offer: Some(offer("v1")),
            ..Default::default()
        };
        assert_eq!(title(&state, true), "A new version is available");
        assert_eq!(
            detail(&state, true),
            "Download now and install when it suits you."
        );
        assert_eq!(kind(&state), "available");
        assert!(state.download_offer().is_some());
        state.start_download();
        assert_eq!(state.phase, Phase::Downloading);
        assert!(state.download_offer().is_none() && !state.begin_check());
        state.download_finished(Some(Ok("verified.apk".into())));
        assert_eq!(
            detail(&state, true),
            "Android will ask you to confirm installation. Your account and settings are kept."
        );
        state.in_call = true;
        assert_eq!(state.install_path(), None);
        state.in_call = false;
        assert_eq!(state.install_path(), Some("verified.apk".into()));
        state.phase = Phase::Finished;
        assert_eq!(
            title(&state, true),
            "Update installed. Open Discordia to continue."
        );
        assert_eq!(title(&state, false), "Installed — restarting Discordia.");
        let mut s = crate::state::AppState::empty();
        assert!(!in_call(&s));
        s.voice.force_phase(crate::state::VoicePhase::Connected);
        assert!(in_call(&s));
    }
}
