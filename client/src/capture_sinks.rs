//! The capture half both Android bridges share (`android.rs`, `ffi/capture.rs`): a
//! capturer per slot and its frame sink, and a Java I420 frame copied for WebRTC.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use jni::JNIEnv;
use jni::objects::{JByteBuffer, JObject};
use jni::sys::{jint, jlong};
use livekit::webrtc::video_frame::{I420Buffer, VideoRotation};

/// One native capturer per slot; the slot is echoed back with every frame, so a
/// capturer that outlives its publication cannot push into the next one.
static CAPTURE_SLOTS: AtomicU32 = AtomicU32::new(1);
static CAPTURE_SINKS: parking_lot::Mutex<Option<CaptureSinks>> = parking_lot::Mutex::new(None);

type CaptureSinks = std::collections::HashMap<u32, CaptureEntry>;

struct CaptureEntry {
    sink: Arc<dyn Fn(crate::sysvideo::Frame) + Send + Sync>,
    fatal: tokio::sync::mpsc::UnboundedSender<String>,
    admit: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
}

pub fn next_slot() -> u32 {
    CAPTURE_SLOTS.fetch_add(1, Ordering::Relaxed)
}

pub fn register_frame_sink(
    slot: u32,
    sink: Arc<dyn Fn(crate::sysvideo::Frame) + Send + Sync>,
    fatal: tokio::sync::mpsc::UnboundedSender<String>,
) {
    CAPTURE_SINKS
        .lock()
        .get_or_insert_with(CaptureSinks::new)
        .insert(
            slot,
            CaptureEntry {
                sink,
                fatal,
                admit: None,
            },
        );
}

pub fn filter_capture_frames(slot: u32, admit: Arc<dyn Fn() -> bool + Send + Sync>) {
    if let Some(entry) = CAPTURE_SINKS
        .lock()
        .as_mut()
        .and_then(|sinks| sinks.get_mut(&slot))
    {
        entry.admit = Some(admit);
    }
}

pub fn unregister_frame_sink(slot: u32) {
    if let Some(sinks) = CAPTURE_SINKS.lock().as_mut() {
        sinks.remove(&slot);
    }
}

fn capture_sink(slot: u32) -> Option<Arc<dyn Fn(crate::sysvideo::Frame) + Send + Sync>> {
    CAPTURE_SINKS
        .lock()
        .as_ref()
        .and_then(|sinks| sinks.get(&slot))
        .map(|entry| entry.sink.clone())
}

fn capture_fatal(slot: u32) -> Option<tokio::sync::mpsc::UnboundedSender<String>> {
    CAPTURE_SINKS
        .lock()
        .as_ref()
        .and_then(|sinks| sinks.get(&slot))
        .map(|entry| entry.fatal.clone())
}

/// `shouldCaptureVideoFrame`: asked before `toI420`, so a refused frame costs no conversion.
pub(crate) fn admits(slot: jint) -> jni::sys::jboolean {
    let admit = CAPTURE_SINKS
        .lock()
        .as_ref()
        .and_then(|sinks| sinks.get(&(slot as u32)).map(|entry| entry.admit.clone()));
    u8::from(admit.is_some_and(|filter| filter.is_none_or(|filter| filter())))
}

/// `onVideoFrame`: the planes are copied before the capturer reuses them.
#[allow(clippy::too_many_arguments)]
pub(crate) fn deliver_frame(
    mut env: JNIEnv<'_>,
    slot: jint,
    y: JObject<'_>,
    u: JObject<'_>,
    v: JObject<'_>,
    stride_y: jint,
    stride_u: jint,
    stride_v: jint,
    width: jint,
    height: jint,
    rotation: jint,
    timestamp_ns: jlong,
    conversion_ns: jlong,
) {
    let Some(sink) = capture_sink(slot as u32) else {
        return;
    };
    let copy_started = std::time::Instant::now();
    let frame = read_frame(
        &mut env,
        y,
        u,
        v,
        [stride_y, stride_u, stride_v],
        width,
        height,
        rotation,
        timestamp_ns,
    );
    // A capturer thread must never return to Java with a pending exception.
    if env.exception_check().unwrap_or(false)
        && let Err(error) = env.exception_clear()
    {
        tracing::warn!(%error, "Couldn't clear an Android frame exception");
    }
    match frame {
        Ok(mut frame) => {
            frame.copy_time = copy_started.elapsed();
            frame.conversion_time = std::time::Duration::from_nanos(conversion_ns.max(0) as u64);
            sink(frame);
        }
        Err(error) => tracing::warn!(%error, "dropped an Android video frame"),
    }
}

/// `onCaptureStopped`: Android ended the capture, so its publication is told.
pub(crate) fn capture_stopped(slot: jint) {
    if let Some(fatal) = capture_fatal(slot as u32) {
        let _ = fatal.send("the capture ended".into());
    }
}

#[allow(clippy::too_many_arguments)]
fn read_frame(
    env: &mut JNIEnv<'_>,
    y: JObject<'_>,
    u: JObject<'_>,
    v: JObject<'_>,
    strides: [jint; 3],
    width: jint,
    height: jint,
    rotation: jint,
    timestamp_ns: jlong,
) -> Result<crate::sysvideo::Frame, String> {
    let width = u32::try_from(width).map_err(|_| "invalid frame width".to_string())?;
    let height = u32::try_from(height).map_err(|_| "invalid frame height".to_string())?;
    if width == 0
        || height == 0
        || width > 8192
        || height > 8192
        || u64::from(width) * u64::from(height) > 16_777_216
    {
        return Err("invalid frame size".into());
    }
    let mut buffer = I420Buffer::new(width, height);
    let (stride_y, stride_u, stride_v) = buffer.strides();
    let (out_y, out_u, out_v) = buffer.data_mut();
    copy_plane(env, &y, strides[0], height, out_y, stride_y)?;
    copy_plane(env, &u, strides[1], height.div_ceil(2), out_u, stride_u)?;
    copy_plane(env, &v, strides[2], height.div_ceil(2), out_v, stride_v)?;
    let rotation = match rotation.rem_euclid(360) {
        90 => VideoRotation::VideoRotation90,
        180 => VideoRotation::VideoRotation180,
        270 => VideoRotation::VideoRotation270,
        _ => VideoRotation::VideoRotation0,
    };
    let timestamp_us = if timestamp_ns > 0 {
        timestamp_ns / 1000
    } else {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_micros() as i64)
            .unwrap_or(0)
    };
    Ok(crate::sysvideo::Frame {
        buffer,
        timestamp_us,
        rotation,
        conversion_time: std::time::Duration::ZERO,
        copy_time: std::time::Duration::ZERO,
    })
}

fn copy_plane(
    env: &mut JNIEnv<'_>,
    plane: &JObject<'_>,
    source_stride: jint,
    rows: u32,
    destination: &mut [u8],
    destination_stride: u32,
) -> Result<(), String> {
    let source_stride =
        usize::try_from(source_stride).map_err(|_| "invalid plane stride".to_string())?;
    let rows = usize::try_from(rows).map_err(|_| "invalid plane height".to_string())?;
    let buffer = <&JByteBuffer<'_>>::from(plane);
    let address = env
        .get_direct_buffer_address(buffer)
        .map_err(system_error)?;
    let capacity = env
        .get_direct_buffer_capacity(buffer)
        .map_err(system_error)?;
    // SAFETY: a direct ByteBuffer stays put for the duration of the JNI call.
    let source = unsafe { std::slice::from_raw_parts(address, capacity) };
    crate::sysvideo::copy_i420_plane_into(
        source,
        source_stride,
        rows,
        destination,
        destination_stride,
    )
}

fn system_error(error: jni::errors::Error) -> String {
    format!("Android system call failed: {error}")
}
