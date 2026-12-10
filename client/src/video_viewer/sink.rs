//! Where decoded video goes: surfaces the front end attaches per person and kind,
//! and the thread per received track that converts frames for them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use futures_util::StreamExt;
use livekit::webrtc::video_frame::native::VideoFrameBufferExt;
use livekit::webrtc::video_frame::{VideoFormatType, VideoRotation};
use livekit::webrtc::video_stream::native::NativeVideoStream;
use tokio::sync::{oneshot, watch};

use super::policy::VideoKind;

/// Clockwise; the sink turns the picture, as `ANativeWindow_setBuffersTransform` can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rotation {
    Deg0,
    Deg90,
    Deg180,
    Deg270,
}

impl From<VideoRotation> for Rotation {
    fn from(rotation: VideoRotation) -> Self {
        match rotation {
            VideoRotation::VideoRotation0 => Rotation::Deg0,
            VideoRotation::VideoRotation90 => Rotation::Deg90,
            VideoRotation::VideoRotation180 => Rotation::Deg180,
            VideoRotation::VideoRotation270 => Rotation::Deg270,
        }
    }
}

/// Bytes R, G, B, A per pixel, `stride` bytes per row: `WINDOW_FORMAT_RGBA_8888`'s layout.
pub struct Rgba<'a> {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub rotation: Rotation,
    pub timestamp_us: i64,
    pub data: &'a [u8],
}

/// A surface. Called on the track's own thread, never the decoder's or the core's;
/// a slow sink loses frames, it never queues them.
pub trait FrameSink: Send {
    fn frame(&self, frame: &Rgba<'_>);
    /// The track went away: show nothing rather than its last picture.
    fn cleared(&self);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SinkId(pub u64);

struct Attached {
    pubkey: String,
    kind: VideoKind,
    sink: Box<dyn FrameSink>,
    size: Option<(u32, u32)>,
}

#[derive(Default)]
struct Registry {
    attached: BTreeMap<u64, Attached>,
}

/// Process-wide, so a front end holding an id from an ended session detaches nothing of the next.
static NEXT_SINK: AtomicU64 = AtomicU64::new(1);

/// The session's surfaces. A frame is delivered under the lock, so once `detach`
/// returns the sink is never called again.
#[derive(Clone)]
pub struct Sinks {
    registry: Arc<Mutex<Registry>>,
    revision: Arc<watch::Sender<u64>>,
}

impl Default for Sinks {
    fn default() -> Self {
        Self {
            registry: Arc::default(),
            revision: Arc::new(watch::channel(0).0),
        }
    }
}

impl Sinks {
    fn lock(&self) -> MutexGuard<'_, Registry> {
        self.registry
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn bump(&self) {
        self.revision.send_modify(|r| *r = r.wrapping_add(1));
    }

    pub fn attach(&self, pubkey: &str, kind: VideoKind, sink: Box<dyn FrameSink>) -> SinkId {
        let id = {
            let mut registry = self.lock();
            let id = NEXT_SINK.fetch_add(1, Ordering::Relaxed);
            registry.attached.insert(
                id,
                Attached {
                    pubkey: pubkey.to_string(),
                    kind,
                    sink,
                    size: None,
                },
            );
            id
        };
        self.bump();
        SinkId(id)
    }

    pub fn detach(&self, id: SinkId) -> bool {
        let gone = self.lock().attached.remove(&id.0).is_some();
        if gone {
            self.bump();
        }
        gone
    }

    /// The surface's size in pixels, which a camera's requested layer follows.
    pub fn resize(&self, id: SinkId, width: u32, height: u32) {
        let changed = self
            .lock()
            .attached
            .get_mut(&id.0)
            .is_some_and(|a| a.size.replace((width, height)) != Some((width, height)));
        if changed {
            self.bump();
        }
    }

    pub(crate) fn changes(&self) -> watch::Receiver<u64> {
        self.revision.subscribe()
    }

    pub(crate) fn drawn(&self) -> BTreeSet<(String, VideoKind)> {
        self.lock()
            .attached
            .values()
            .map(|a| (a.pubkey.clone(), a.kind))
            .collect()
    }

    pub(crate) fn sizes(&self, pubkey: &str, kind: VideoKind) -> Vec<(u32, u32)> {
        self.lock()
            .attached
            .values()
            .filter(|a| a.pubkey == pubkey && a.kind == kind)
            .filter_map(|a| a.size)
            .collect()
    }

    /// Whom the frame reached; with nobody, the caller skips converting the next.
    fn deliver(&self, pubkey: &str, kind: VideoKind, frame: &Rgba<'_>) -> usize {
        let registry = self.lock();
        let mut reached = 0;
        for a in registry.attached.values() {
            if a.pubkey == pubkey && a.kind == kind {
                a.sink.frame(frame);
                reached += 1;
            }
        }
        reached
    }

    fn wanted(&self, pubkey: &str, kind: VideoKind) -> bool {
        self.lock()
            .attached
            .values()
            .any(|a| a.pubkey == pubkey && a.kind == kind)
    }

    pub(crate) fn clear(&self, pubkey: &str, kind: VideoKind) {
        for a in self.lock().attached.values() {
            if a.pubkey == pubkey && a.kind == kind {
                a.sink.cleared();
            }
        }
    }
}

/// What one received track's thread has shown, for `playbackSample` and the strip.
#[derive(Default)]
pub(crate) struct Shown {
    pub frames: AtomicU64,
    /// Width and height of the last frame, rotation applied.
    pub size: AtomicU64,
}

impl Shown {
    pub(crate) fn size(&self) -> Option<(u32, u32)> {
        let packed = self.size.load(Ordering::Relaxed);
        (packed != 0).then_some(((packed >> 32) as u32, packed as u32))
    }
}

/// The track's thread: the latest decoded frame only, converted when someone draws it.
pub(crate) struct Pump {
    stop: Option<oneshot::Sender<()>>,
    pub shown: Arc<Shown>,
}

impl Pump {
    pub(crate) fn start(
        stream: NativeVideoStream,
        sinks: Sinks,
        pubkey: String,
        kind: VideoKind,
    ) -> Self {
        let (stop, stopped) = oneshot::channel();
        let shown = Arc::new(Shown::default());
        let counters = shown.clone();
        let runtime = tokio::runtime::Handle::current();
        tokio::task::spawn_blocking(move || {
            runtime.block_on(pump(stream, sinks, pubkey, kind, counters, stopped));
        });
        Self {
            stop: Some(stop),
            shown,
        }
    }
}

impl Drop for Pump {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

async fn pump(
    mut stream: NativeVideoStream,
    sinks: Sinks,
    pubkey: String,
    kind: VideoKind,
    shown: Arc<Shown>,
    mut stopped: oneshot::Receiver<()>,
) {
    let mut pixels = Vec::new();
    #[cfg(target_os = "android")]
    let mut last_screen_draw = None::<std::time::Instant>;
    loop {
        let frame = tokio::select! {
            _ = &mut stopped => break,
            frame = stream.next() => match frame {
                Some(frame) => frame,
                None => break,
            },
        };
        let (width, height) = (frame.buffer.width(), frame.buffer.height());
        if width == 0 || height == 0 {
            continue;
        }
        let rotation = Rotation::from(frame.rotation);
        let (w, h) = match rotation {
            Rotation::Deg90 | Rotation::Deg270 => (height, width),
            _ => (width, height),
        };
        shown
            .size
            .store((u64::from(w) << 32) | u64::from(h), Ordering::Relaxed);
        if !sinks.wanted(&pubkey, kind) {
            continue;
        }
        #[cfg(target_os = "android")]
        if kind == VideoKind::Screen {
            let now = std::time::Instant::now();
            if last_screen_draw.is_some_and(|last| now.duration_since(last).as_millis() < 32) {
                continue;
            }
            last_screen_draw = Some(now);
        }
        let stride = width * 4;
        pixels.resize((stride * height) as usize, 0);
        frame.buffer.to_i420().to_argb(
            VideoFormatType::ABGR,
            &mut pixels,
            stride,
            width as i32,
            height as i32,
        );
        let rgba = Rgba {
            width,
            height,
            stride,
            rotation,
            timestamp_us: frame.timestamp_us,
            data: &pixels,
        };
        if sinks.deliver(&pubkey, kind, &rgba) > 0 {
            shown.frames.fetch_add(1, Ordering::Relaxed);
        }
    }
    stream.close();
    sinks.clear(&pubkey, kind);
}

/// A sink for tests: counts frames and keeps the last size and a pixel.
#[cfg(test)]
#[derive(Clone, Default)]
pub(crate) struct TestSink(pub Arc<Mutex<TestSeen>>);

#[cfg(test)]
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TestSeen {
    pub frames: u64,
    pub size: Option<(u32, u32)>,
    pub first_pixel: Option<[u8; 4]>,
    pub cleared: u64,
}

#[cfg(test)]
impl FrameSink for TestSink {
    fn frame(&self, frame: &Rgba<'_>) {
        let mut seen = self.0.lock().unwrap();
        seen.frames += 1;
        seen.size = Some((frame.width, frame.height));
        seen.first_pixel = frame.data.get(..4).map(|p| [p[0], p[1], p[2], p[3]]);
    }

    fn cleared(&self) {
        self.0.lock().unwrap().cleared += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_detached_sink_is_never_called_and_a_frame_reaches_every_matching_one() {
        let sinks = Sinks::default();
        let mut changes = sinks.changes();
        let (a, b, other) = (
            TestSink::default(),
            TestSink::default(),
            TestSink::default(),
        );
        let first = sinks.attach("alice", VideoKind::Camera, Box::new(a.clone()));
        sinks.attach("alice", VideoKind::Camera, Box::new(b.clone()));
        sinks.attach("alice", VideoKind::Screen, Box::new(other.clone()));
        assert!(changes.has_changed().unwrap());
        changes.borrow_and_update();
        let pixels = [255, 0, 0, 255];
        let frame = Rgba {
            width: 1,
            height: 1,
            stride: 4,
            rotation: Rotation::Deg0,
            timestamp_us: 0,
            data: &pixels,
        };
        assert_eq!(sinks.deliver("alice", VideoKind::Camera, &frame), 2);
        assert!(sinks.detach(first));
        assert!(!sinks.detach(first));
        assert_eq!(sinks.deliver("alice", VideoKind::Camera, &frame), 1);
        assert_eq!(a.0.lock().unwrap().frames, 1);
        assert_eq!(b.0.lock().unwrap().frames, 2);
        assert_eq!(other.0.lock().unwrap().frames, 0);
        assert_eq!(b.0.lock().unwrap().first_pixel, Some([255, 0, 0, 255]));
        sinks.clear("alice", VideoKind::Camera);
        assert_eq!(b.0.lock().unwrap().cleared, 1);
        assert_eq!(a.0.lock().unwrap().cleared, 0);
        assert!(changes.has_changed().unwrap());
        assert_eq!(
            sinks.drawn(),
            BTreeSet::from([
                ("alice".to_string(), VideoKind::Camera),
                ("alice".to_string(), VideoKind::Screen)
            ])
        );
    }

    #[test]
    fn sizes_follow_resize_and_an_unchanged_size_is_quiet() {
        let sinks = Sinks::default();
        let id = sinks.attach("bob", VideoKind::Camera, Box::new(TestSink::default()));
        let mut changes = sinks.changes();
        changes.borrow_and_update();
        sinks.resize(id, 640, 360);
        assert!(changes.has_changed().unwrap());
        changes.borrow_and_update();
        sinks.resize(id, 640, 360);
        assert!(!changes.has_changed().unwrap());
        assert_eq!(sinks.sizes("bob", VideoKind::Camera), vec![(640, 360)]);
    }
}
