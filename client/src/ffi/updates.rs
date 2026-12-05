//! App → Updates: the same check, verified download and state machine as the
//! Dioxus panel (`update::state`). Installing is the front end's: it gets the verified path.

use super::*;
use crate::store::StoreOwner;
use crate::update::state::{Check, Phase, State};

pub(super) struct Updater {
    state: Store<State>,
    _owner: StoreOwner,
    cancel: Option<oneshot::Sender<()>>,
    heard: tokio::task::JoinHandle<()>,
    resumed: tokio::task::JoinHandle<()>,
}

impl Drop for Updater {
    fn drop(&mut self) {
        self.heard.abort();
        self.resumed.abort();
    }
}

fn check(mut state: Store<State>) {
    if !state.peek().can_check() {
        return;
    }
    state.write().begin_check();
    tokio::task::spawn_local(async move {
        let result = crate::version::check_for_update().await;
        state.write().checked(result);
    });
}

pub(super) type UpdaterSlot = RefCell<Option<Updater>>;

const NOT_READY: &str = "There is no verified update to install.";
const FINISH_CALL: &str = "Finish your call before installing. The download is ready.";

/// `update_ui::Check`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UpdateCheck {
    Idle,
    Searching,
    Current,
    Local,
    Failed,
}

/// `update_ui::Phase`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UpdatePhase {
    Offered,
    Downloading,
    Ready,
    Leaving,
    Installing,
    Finished,
    Opened,
    Failed,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UpdateState {
    pub installed_version: String,
    /// The release on offer; `None` until a check finds one.
    pub available_version: Option<String>,
    pub release_url: Option<String>,
    /// The offer has an artifact for this platform: Download is shown.
    pub downloadable: bool,
    pub check: UpdateCheck,
    pub check_error: Option<String>,
    pub phase: UpdatePhase,
    pub phase_error: Option<String>,
    /// The verified file, from `Ready` on: what the front end installs.
    pub ready_path: Option<String>,
    pub install_error: Option<String>,
    pub downloaded: u64,
    pub total: Option<u64>,
    /// 0–100 when the length is known.
    pub percent: Option<u32>,
    pub last_checked_millis: Option<i64>,
    /// The banner was dismissed for this offer.
    pub dismissed: bool,
    /// A call blocks installing.
    pub in_call: bool,
    pub can_check: bool,
    /// The panel's heading, detail and icon (`available`, `busy`, `success`, `error`, `local`).
    pub title: String,
    pub detail: String,
    pub kind: String,
}

#[uniffi::export]
impl Core {
    pub async fn updates(&self) -> Answer<UpdateState> {
        self.run(|inner| async move {
            let state = inner.updater();
            inner.sync_update_call(state);
            Ok(update_state(&state.read()))
        })
        .await
    }

    /// As the app does once at start and the panel's button: a check already under way is left alone.
    pub async fn check_for_update(&self) -> Answer<()> {
        self.run(|inner| async move {
            check(inner.updater());
            Ok(())
        })
        .await
    }

    pub async fn download_update(&self) -> Answer<()> {
        self.run(|inner| async move {
            let mut state = inner.updater();
            let Some(offer) = state.peek().download_offer() else {
                return Ok(());
            };
            let (cancel, cancelled) = oneshot::channel();
            if let Some(updater) = inner.updates.borrow_mut().as_mut() {
                updater.cancel = Some(cancel);
            }
            state.write().start_download();
            let weak = Rc::downgrade(&inner);
            tokio::task::spawn_local(async move {
                let mut held = state;
                let result = crate::update::state::fetch(
                    offer,
                    cancelled,
                    move |newer| held.write().superseded(newer),
                    |got, total| state.write().progress = (got, total),
                )
                .await;
                if let Some(inner) = weak.upgrade()
                    && let Some(updater) = inner.updates.borrow_mut().as_mut()
                {
                    updater.cancel.take();
                }
                state.write().download_finished(result);
            });
            Ok(())
        })
        .await
    }

    pub async fn cancel_update_download(&self) -> Answer<()> {
        self.run(|inner| async move {
            let state = inner.updater();
            if state.peek().phase == Phase::Downloading
                && let Some(cancel) = inner
                    .updates
                    .borrow_mut()
                    .as_mut()
                    .and_then(|u| u.cancel.take())
            {
                let _ = cancel.send(());
            }
            Ok(())
        })
        .await
    }

    /// The banner's ×.
    pub async fn dismiss_update(&self) -> Answer<()> {
        self.run(|inner| async move {
            inner.updater().write().dismissed = true;
            Ok(())
        })
        .await
    }

    /// Refused in a call; leaves the session first (trap 17), then answers the verified
    /// file for the front end to install, and waits in `Installing` for `update_install_finished`.
    pub async fn install_update(&self) -> Answer<String> {
        self.run(|inner| async move {
            let mut state = inner.updater();
            inner.sync_update_call(state);
            if state.peek().in_call {
                return Err(FINISH_CALL.into());
            }
            let path = state.peek().install_path().ok_or(NOT_READY)?;
            state.write().install_error = None;
            state.write().phase = Phase::Leaving(path);
            inner.go_home(String::new()).await;
            inner.sync_update_call(state);
            let path = state.peek().leaving_path().ok_or(NOT_READY)?;
            state.write().phase = Phase::Installing;
            *inner.update_path.borrow_mut() = Some(path.clone());
            Ok(path.display().to_string())
        })
        .await
    }

    /// The platform installer's answer: installed, cancelled (`false`), or its error.
    pub async fn update_install_finished(
        &self,
        installed: bool,
        error: Option<String>,
    ) -> Answer<()> {
        self.run(move |inner| async move {
            let mut state = inner.updater();
            if state.peek().phase != Phase::Installing {
                return Err(NOT_READY.into());
            }
            let staged = inner.update_path.borrow_mut().take().ok_or(NOT_READY)?;
            let result = match error {
                Some(error) => Err(error),
                None => Ok(installed),
            };
            state.write().android_install_finished(staged, result);
            Ok(())
        })
        .await
    }
}

impl Inner {
    pub(super) fn updater(self: &Rc<Self>) -> Store<State> {
        if let Some(updater) = self.updates.borrow().as_ref() {
            return updater.state;
        }
        let (state, owner) = Store::new(State::default());
        let listener = self.listener.clone();
        let mut changes = state.changes();
        let heard = tokio::task::spawn_local(async move {
            while changes.changed().await.is_ok() {
                tokio::time::sleep(QUIET).await;
                changes.borrow_and_update();
                listener.changed();
            }
        });
        let mut resumes = crate::wakeups::resumes();
        let resumed = tokio::task::spawn_local(async move {
            while resumes.changed().await.is_ok() {
                if state.peek().check_is_stale() {
                    check(state);
                }
            }
        });
        *self.updates.borrow_mut() = Some(Updater {
            state,
            _owner: owner,
            cancel: None,
            heard,
            resumed,
        });
        state
    }

    /// The account's effect: a call holds the install back.
    fn sync_update_call(&self, mut updates: Store<State>) {
        let in_call = self
            .state()
            .is_ok_and(|s| crate::update::state::in_call(&s.peek()));
        if updates.peek().in_call != in_call {
            updates.write().in_call = in_call;
        }
    }
}

pub(crate) fn update_state(s: &State) -> UpdateState {
    let android = cfg!(target_os = "android");
    let (got, total) = s.progress;
    let (phase, phase_error, ready_path) = match &s.phase {
        Phase::Offered => (UpdatePhase::Offered, None, None),
        Phase::Downloading => (UpdatePhase::Downloading, None, None),
        Phase::Ready(path) => (UpdatePhase::Ready, None, Some(path)),
        Phase::Leaving(path) => (UpdatePhase::Leaving, None, Some(path)),
        Phase::Installing => (UpdatePhase::Installing, None, None),
        Phase::Finished => (UpdatePhase::Finished, None, None),
        Phase::Opened => (UpdatePhase::Opened, None, None),
        Phase::Failed(why) => (UpdatePhase::Failed, Some(why.clone()), None),
    };
    let (check, check_error) = match &s.check {
        Check::Idle => (UpdateCheck::Idle, None),
        Check::Searching => (UpdateCheck::Searching, None),
        Check::Current => (UpdateCheck::Current, None),
        Check::Local => (UpdateCheck::Local, None),
        Check::Failed(why) => (UpdateCheck::Failed, Some(why.clone())),
    };
    UpdateState {
        installed_version: crate::version::VERSION.to_string(),
        available_version: s.offer.as_ref().map(|o| o.tag.clone()),
        release_url: s.offer.as_ref().map(|o| o.url.clone()),
        downloadable: s.offer.as_ref().is_some_and(|o| o.download.is_some()),
        check,
        check_error,
        phase,
        phase_error,
        ready_path: ready_path.map(|p| p.display().to_string()),
        install_error: s.install_error.clone(),
        downloaded: got,
        total,
        percent: total
            .filter(|total| *total > 0)
            .map(|total| (got.min(total) * 100 / total) as u32),
        last_checked_millis: s
            .checked
            .map(|at| chrono::DateTime::<chrono::Utc>::from(at).timestamp_millis()),
        dismissed: s.dismissed,
        in_call: s.in_call,
        can_check: s.can_check(),
        title: crate::update::state::title(s, android).into(),
        detail: crate::update::state::detail(s, android).into(),
        kind: crate::update::state::kind(s).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::state::offer;

    #[test]
    fn the_panel_reads_offer_progress_and_phase() {
        let mut s = State {
            offer: Some(offer("v2")),
            phase: Phase::Downloading,
            progress: (50, Some(200)),
            ..Default::default()
        };
        let read = update_state(&s);
        assert_eq!(read.available_version.as_deref(), Some("v2"));
        assert!(read.downloadable && !read.can_check);
        assert_eq!(
            (read.phase, read.percent),
            (UpdatePhase::Downloading, Some(25))
        );
        assert_eq!(read.kind, "busy");
        s.download_finished(Some(Ok("verified.apk".into())));
        let read = update_state(&s);
        assert_eq!(read.phase, UpdatePhase::Ready);
        assert_eq!(read.ready_path.as_deref(), Some("verified.apk"));
        s.download_finished(Some(Err("offline".into())));
        let read = update_state(&s);
        assert_eq!(read.phase_error.as_deref(), Some("offline"));
        s.checked(Err("dns".into()));
        let read = update_state(&s);
        assert_eq!(
            (read.check, read.check_error.as_deref()),
            (UpdateCheck::Failed, Some("dns"))
        );
        assert!(read.last_checked_millis.is_some());
    }
}
