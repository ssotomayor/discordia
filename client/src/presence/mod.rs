//! What we tell a guild someone is doing, and the two things that can say it.
//!
//! Both producers are local. The server re-checks nothing here and cannot: an
//! activity is a claim about a machine it has no view of, exactly like `bot`
//! and `client_version` in `Identify` (trap 12). Lying costs nobody anything.

mod artwork;
pub mod detect;
mod installed;
pub mod ipc;
mod processes;
#[cfg(feature = "ui")]
mod service;
mod xbox;

#[cfg(feature = "ui")]
pub use service::PresenceService;

use std::sync::Arc;

use crate::protocol::Activity;

/// How often the process table is walked while a game is showing. Long, because
/// the scan is the whole cost of the feature.
const SCAN_ACTIVE: std::time::Duration = std::time::Duration::from_secs(15);

/// With nothing found the walk doubles away from the active cadence, up to this.
const SCAN_IDLE_MAX: std::time::Duration = std::time::Duration::from_secs(60);

struct ScanWorker {
    _stop: std::sync::mpsc::Sender<()>,
    extra: Arc<parking_lot::Mutex<Vec<(String, String)>>>,
}

fn scan_until_stopped(
    tx: tokio::sync::mpsc::UnboundedSender<(Source, Option<Activity>)>,
    stop: std::sync::mpsc::Receiver<()>,
    mut scan: impl FnMut() -> Option<Activity>,
) {
    // A game already running stays responsive; with nothing found the walk
    // spaces out and resets the moment one is spotted.
    let mut idle_walks = 0u32;
    loop {
        if stop.try_recv() != Err(std::sync::mpsc::TryRecvError::Empty) {
            break;
        }
        let activity = scan();
        idle_walks = if activity.is_some() {
            0
        } else {
            (idle_walks + 1).min(2)
        };
        if tx.send((Source::Detected, activity)).is_err() {
            return;
        }
        let wait = match idle_walks {
            0 => SCAN_ACTIVE,
            1 => SCAN_ACTIVE * 2,
            _ => SCAN_IDLE_MAX,
        };
        if stop.recv_timeout(wait) != Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
            break;
        }
    }
    if tx.send((Source::Detected, None)).is_err() {
        tracing::debug!("presence session already closed");
    }
}

impl ScanWorker {
    fn start(
        tx: tokio::sync::mpsc::UnboundedSender<(Source, Option<Activity>)>,
        extra: Vec<(String, String)>,
    ) -> Self {
        let (stop, stopped) = std::sync::mpsc::channel();
        let extra = Arc::new(parking_lot::Mutex::new(extra));
        let latest = extra.clone();
        std::thread::spawn(move || {
            let mut detector = detect::Detector::new(&latest.lock());
            scan_until_stopped(tx, stopped, || {
                detector.update_extra(&latest.lock());
                detector.scan()
            });
        });
        Self { _stop: stop, extra }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// A game that told us itself, through the local socket.
    Rpc,
    /// A process we recognised.
    Detected,
}

/// A game that describes itself beats one we merely spotted running, whatever
/// order the two arrived in.
#[derive(Default)]
pub struct Merge {
    rpc: Option<Activity>,
    detected: Option<Activity>,
}

impl Merge {
    pub fn apply(&mut self, source: Source, activity: Option<Activity>) {
        match source {
            Source::Rpc => self.rpc = activity,
            Source::Detected => self.detected = activity,
        }
    }

    pub fn current(&self) -> Option<&Activity> {
        self.rpc.as_ref().or(self.detected.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::ActivityKind;

    #[test]
    fn ending_a_session_wakes_the_scanner_without_waiting_for_the_next_scan() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let (stop, stopped) = std::sync::mpsc::channel();
        let worker = ScanWorker {
            _stop: stop,
            extra: Arc::default(),
        };
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            scan_until_stopped(tx, stopped, || named("Factorio"));
            done_tx.send(()).expect("test completion receiver");
        });
        assert_eq!(rx.blocking_recv().unwrap().1, named("Factorio"));
        drop(worker);
        done_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("scanner must wake when its owner is dropped");
        thread.join().unwrap();
        assert_eq!(rx.blocking_recv(), Some((Source::Detected, None)));
        assert!(rx.blocking_recv().is_none());
    }

    #[test]
    fn a_cancelled_scanner_does_not_start_another_process_scan() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        drop(stop);
        scan_until_stopped(tx, stopped, || panic!("cancelled scan ran"));
        assert_eq!(rx.blocking_recv(), Some((Source::Detected, None)));
    }

    fn named(name: &str) -> Option<Activity> {
        Some(Activity {
            image: None,
            kind: ActivityKind::Playing,
            name: name.to_string(),
            details: None,
            state: None,
            started_ms: None,
        })
    }

    #[test]
    fn a_game_that_speaks_for_itself_outranks_one_we_spotted() {
        let mut m = Merge::default();
        m.apply(Source::Detected, named("Factorio"));
        assert_eq!(m.current().map(|a| a.name.as_str()), Some("Factorio"));

        m.apply(Source::Rpc, named("Seablock"));
        assert_eq!(m.current().map(|a| a.name.as_str()), Some("Seablock"));
    }

    #[test]
    fn losing_the_socket_falls_back_to_the_process_we_can_still_see() {
        let mut m = Merge::default();
        m.apply(Source::Detected, named("Factorio"));
        m.apply(Source::Rpc, named("Seablock"));

        m.apply(Source::Rpc, None);
        assert_eq!(m.current().map(|a| a.name.as_str()), Some("Factorio"));

        m.apply(Source::Detected, None);
        assert!(m.current().is_none());
    }
}
