//! The headless stand-in for `SCREEN_JS`'s receiver, under the same bare identity
//! (trap 10): only `headless::Session` starts it, and a UI build does not compile it.

mod health;
mod policy;
mod room;
mod sink;
mod stats;

use std::collections::BTreeMap;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use tokio::sync::{mpsc, oneshot, watch};

use crate::state::{AppState, GatewayTx};
use crate::store::Store;

pub use policy::VideoKind;
#[cfg(test)]
mod live_tests;
pub use sink::{FrameSink, Rgba, Rotation, SinkId, Sinks};
#[cfg(test)]
pub(crate) use sink::{TestSeen, TestSink};

/// One person's camera or screen as this device receives it, for the media strip.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Tile {
    pub subscribed: bool,
    /// Frames handed to a surface since the track came.
    pub frames: u64,
    pub size: Option<(u32, u32)>,
    pub fps: Option<f64>,
    /// `previewStats`' `healthReason` and `qualityReason`, as `screenshare::visible_health_reason` reads them.
    pub health_reason: &'static str,
    pub quality_reason: &'static str,
    /// No first frame after twelve seconds, or no new frame while one is expected.
    pub stalled: bool,
}

pub(crate) type Tiles = BTreeMap<(String, VideoKind), Tile>;

/// How often a frozen screen was resubscribed, and the room redialled for one.
#[derive(Default)]
pub(crate) struct Repairs {
    pub resubscribed: AtomicU64,
    pub redialled: AtomicU64,
}

pub(crate) struct Viewer {
    sinks: Sinks,
    tiles: Arc<Mutex<Tiles>>,
    repairs: Arc<Repairs>,
    visible: watch::Sender<bool>,
    stop: mpsc::UnboundedSender<oneshot::Sender<()>>,
}

impl Viewer {
    /// Inside the session's owner, as its other services: the room follows the
    /// call (`screen_capture::screen_connection_target`) from here on.
    pub(crate) fn start(state: Store<AppState>, gateway: GatewayTx) -> Self {
        let sinks = Sinks::default();
        let tiles = Arc::new(Mutex::new(Tiles::new()));
        let repairs = Arc::new(Repairs::default());
        let (visible, visible_rx) = watch::channel(true);
        let (stop, stop_rx) = mpsc::unbounded_channel();
        crate::service_task::spawn(room::run(
            state,
            gateway,
            sinks.clone(),
            (tiles.clone(), repairs.clone()),
            visible_rx,
            stop_rx,
        ));
        Self {
            sinks,
            tiles,
            repairs,
            visible,
            stop,
        }
    }

    pub(crate) fn sinks(&self) -> &Sinks {
        &self.sinks
    }

    /// `setMediaPanelVisibility`: a hidden strip decodes nothing.
    pub(crate) fn set_visible(&self, visible: bool) {
        self.visible
            .send_if_modified(|v| std::mem::replace(v, visible) != visible);
    }

    pub(crate) fn tiles(&self) -> Tiles {
        self.tiles
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub(crate) fn repairs(&self) -> &Repairs {
        &self.repairs
    }

    /// Leaves the room; resolves once it is closed, or at once if the viewer already ended.
    pub(crate) fn stop(&self) -> impl std::future::Future<Output = ()> + 'static {
        let (done, stopped) = oneshot::channel();
        let sent = self.stop.send(done).is_ok();
        async move {
            if sent {
                let _ = stopped.await;
            }
        }
    }
}
