//! Frames from the Kotlin capturers (`platform/Capture.kt`): a frame's planes cannot
//! cross UniFFI. Called on a capturer's own thread, never the core's (trap 44).

use jni::JNIEnv;
use jni::objects::{JObject, JShortArray, JString};
use jni::sys::{jboolean, jint, jlong};

/// Asked before `toI420`, so a frame the slot would drop is never converted.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_discordia_app_platform_Capture_shouldCaptureVideoFrame(
    _env: JNIEnv<'_>,
    _class: JObject<'_>,
    slot: jint,
) -> jboolean {
    crate::capture_sinks::admits(slot)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_discordia_app_platform_Capture_onVideoFrame(
    env: JNIEnv<'_>,
    _class: JObject<'_>,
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
    crate::capture_sinks::deliver_frame(
        env,
        slot,
        y,
        u,
        v,
        stride_y,
        stride_u,
        stride_v,
        width,
        height,
        rotation,
        timestamp_ns,
        conversion_ns,
    );
}

/// Android ended the capture (the camera failed, the projection was revoked).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_discordia_app_platform_Capture_onCaptureStopped(
    _env: JNIEnv<'_>,
    _class: JObject<'_>,
    slot: jint,
) {
    crate::capture_sinks::capture_stopped(slot);
}

/// 480 samples of the share's playback; false tells the reader to stop.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_discordia_app_platform_Capture_onPlaybackAudio(
    env: JNIEnv<'_>,
    _class: JObject<'_>,
    slot: jint,
    samples: JShortArray<'_>,
) -> jboolean {
    crate::sysaudio::playback_samples(env, slot, samples)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_discordia_app_platform_Capture_onPlaybackAudioError(
    env: JNIEnv<'_>,
    _class: JObject<'_>,
    slot: jint,
    message: JString<'_>,
) {
    crate::sysaudio::playback_error(env, slot, message);
}
