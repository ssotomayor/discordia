//! A Kotlin `Surface` as a `FrameSink`: the one video entry that cannot be UniFFI.
//! Called on Android's main thread from `SurfaceHolder.Callback`, never the core's (trap 44).

use std::sync::Mutex;

use jni::JNIEnv;
use jni::objects::{JObject, JString};
use jni::sys::{jint, jlong};
use ndk::hardware_buffer_format::HardwareBufferFormat;
use ndk::native_window::{NativeWindow, NativeWindowTransform};

use super::video::{VideoKind, attach_sink, detach_sink, resize_sink};
use crate::video_viewer::{FrameSink, Rgba, Rotation, SinkId};

const BYTES_PER_PIXEL: usize = 4;

/// The buffers follow the frame's size, and the compositor turns them: no copy rotates.
struct WindowSink {
    window: NativeWindow,
    shape: Mutex<Option<(u32, u32, Rotation)>>,
}

impl WindowSink {
    fn reshape(&self, width: u32, height: u32, rotation: Rotation) -> bool {
        let mut shape = self.shape.lock().unwrap_or_else(|e| e.into_inner());
        if *shape == Some((width, height, rotation)) {
            return true;
        }
        let (Ok(w), Ok(h)) = (i32::try_from(width), i32::try_from(height)) else {
            return false;
        };
        let transform = match rotation {
            Rotation::Deg0 => NativeWindowTransform::IDENTITY,
            Rotation::Deg90 => NativeWindowTransform::ROTATE_90,
            Rotation::Deg180 => NativeWindowTransform::ROTATE_180,
            Rotation::Deg270 => NativeWindowTransform::ROTATE_270,
        };
        let set = self
            .window
            .set_buffers_geometry(w, h, Some(HardwareBufferFormat::R8G8B8A8_UNORM))
            .and_then(|()| self.window.set_buffers_transform(transform));
        match set {
            Ok(()) => {
                *shape = Some((width, height, rotation));
                true
            }
            Err(error) => {
                tracing::debug!(%error, "video surface refused its geometry");
                false
            }
        }
    }
}

impl FrameSink for WindowSink {
    fn frame(&self, frame: &Rgba<'_>) {
        if frame.width == 0
            || frame.height == 0
            || !self.reshape(frame.width, frame.height, frame.rotation)
        {
            return;
        }
        // A surface being torn down refuses the lock; the next frame or `detach` settles it.
        let Ok(mut buffer) = self.window.lock(None) else {
            return;
        };
        let rows = buffer.height().min(frame.height as usize);
        let row_bytes = buffer.width().min(frame.width as usize) * BYTES_PER_PIXEL;
        let dst_stride = buffer.stride() * BYTES_PER_PIXEL;
        let src_stride = frame.stride as usize;
        let bits = buffer.bits().cast::<u8>();
        for y in 0..rows {
            let Some(src) = frame.data.get(y * src_stride..y * src_stride + row_bytes) else {
                break;
            };
            // SAFETY: the locked buffer is `stride * height` pixels and `y < height`, `row_bytes <= width * 4`.
            unsafe {
                std::ptr::copy_nonoverlapping(src.as_ptr(), bits.add(y * dst_stride), row_bytes)
            };
        }
    }

    fn cleared(&self) {
        let Ok(mut buffer) = self.window.lock(None) else {
            return;
        };
        if let Some(bytes) = buffer.bytes() {
            bytes.fill(std::mem::MaybeUninit::new(0));
        }
    }
}

/// `VideoSurfaces.nativeAttach`: 0 when there is no surface or no session to draw.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_discordia_app_platform_VideoSurfaces_nativeAttach(
    mut env: JNIEnv<'_>,
    _class: JObject<'_>,
    surface: JObject<'_>,
    pubkey: JString<'_>,
    kind: jint,
) -> jlong {
    let Ok(pubkey) = env.get_string(&pubkey).map(String::from) else {
        return 0;
    };
    let kind = if kind == 1 {
        VideoKind::Screen
    } else {
        VideoKind::Camera
    };
    // SAFETY: a live JNI call's env and a `android.view.Surface` reference it holds.
    let Some(window) =
        (unsafe { NativeWindow::from_surface(env.get_raw().cast(), surface.as_raw().cast()) })
    else {
        return 0;
    };
    let Some(core) = super::running() else {
        return 0;
    };
    let sink = Box::new(WindowSink {
        window,
        shape: Mutex::new(None),
    });
    match attach_sink(&core, pubkey, kind, sink) {
        Ok(SinkId(id)) => jlong::try_from(id).unwrap_or(0),
        Err(error) => {
            tracing::debug!(%error, "video surface not attached");
            0
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_discordia_app_platform_VideoSurfaces_nativeResize(
    _env: JNIEnv<'_>,
    _class: JObject<'_>,
    id: jlong,
    width: jint,
    height: jint,
) {
    let (Ok(id), Ok(width), Ok(height)) = (
        u64::try_from(id),
        u32::try_from(width),
        u32::try_from(height),
    ) else {
        return;
    };
    if let Some(core) = super::running() {
        let _ = resize_sink(&core, SinkId(id), width, height);
    }
}

/// Returns once the sink is gone, so the `Surface` may be released after it.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_discordia_app_platform_VideoSurfaces_nativeDetach(
    _env: JNIEnv<'_>,
    _class: JObject<'_>,
    id: jlong,
) {
    let Ok(id) = u64::try_from(id) else {
        return;
    };
    if let Some(core) = super::running() {
        let _ = detach_sink(&core, SinkId(id));
    }
}
