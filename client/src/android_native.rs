//! `crate::android` for the native app (#566): no Activity, tao or `ndk_context`.
//! The front end answers through `ffi::Platform`; media, capture, the updater and
//! the clipboard are refused until a later step wires them.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

use jni::JNIEnv;
use jni::objects::JObject;
use zeroize::Zeroizing;

pub(crate) use crate::wakeups::{network_changes, nostr_wakeups, note_resume, resumes};

const NOT_YET: &str = "Not available in this build yet.";
const NO_HOST: &str = "The identity vault cannot be opened before the app has started.";

/// What only the running front end can answer; `ffi::Core` registers it.
pub(crate) trait Host: Send + Sync {
    /// The vault passphrase, lowercase hex. The front end owns `vault.backend`
    /// and never makes a key once anything is stored (trap 23).
    fn vault_passphrase(&self) -> Result<Zeroizing<String>, String>;
    fn system_language(&self) -> String;
}

static HOST: parking_lot::RwLock<Option<Arc<dyn Host>>> = parking_lot::RwLock::new(None);
static DIRS: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();

pub(crate) fn set_host(host: Option<Arc<dyn Host>>) {
    *HOST.write() = host;
}

fn host() -> Option<Arc<dyn Host>> {
    HOST.read().clone()
}

/// Android's folders never move, so the first core's stay valid after it stops.
pub(crate) fn remember_dirs(config: PathBuf, cache: PathBuf) {
    let _ = DIRS.set((config, cache));
}

pub fn config_dir() -> PathBuf {
    match DIRS.get() {
        Some((config, _)) => config.clone(),
        None => {
            // Falling back to a working or temporary directory would misplace the identity.
            eprintln!("Android private storage was accessed before initialization");
            std::process::exit(1);
        }
    }
}

pub fn cache_dir() -> PathBuf {
    match DIRS.get() {
        Some((_, cache)) => cache.clone(),
        None => config_dir(),
    }
}

pub fn vault_passphrase() -> Result<Zeroizing<String>, String> {
    host().ok_or(NO_HOST)?.vault_passphrase()
}

pub fn system_language() -> String {
    host()
        .map(|host| host.system_language())
        .unwrap_or_default()
}

static CAPTURE_SLOTS: AtomicU32 = AtomicU32::new(1);

pub fn next_slot() -> u32 {
    CAPTURE_SLOTS.fetch_add(1, Ordering::Relaxed)
}

pub fn register_frame_sink(
    _slot: u32,
    _sink: Arc<dyn Fn(crate::sysvideo::Frame) + Send + Sync>,
    _fatal: tokio::sync::mpsc::UnboundedSender<String>,
) {
}

pub fn filter_capture_frames(_slot: u32, _admit: Arc<dyn Fn() -> bool + Send + Sync>) {}

pub fn unregister_frame_sink(_slot: u32) {}

pub(crate) fn dispatch(_action: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) + Send + 'static) {}

pub(crate) async fn on_ui<T: Send + 'static>(
    _action: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    Err(NOT_YET.into())
}

pub async fn ensure_media_ready() -> Result<(), String> {
    Err(NOT_YET.into())
}

pub fn check_voice_ready() -> Result<(), String> {
    Err(NOT_YET.into())
}

pub fn check_microphone_permission() -> Result<(), String> {
    Err(NOT_YET.into())
}

pub async fn prepare_camera() -> Result<(), String> {
    Err(NOT_YET.into())
}

pub async fn prepare_voice() -> Result<(), String> {
    Err(NOT_YET.into())
}

pub struct BackgroundCall {}

impl BackgroundCall {
    pub async fn start() -> Result<Self, String> {
        Err(NOT_YET.into())
    }
}

pub fn playback_capture_supported() -> bool {
    false
}

pub fn read_clipboard_image() -> Result<Vec<u8>, String> {
    Err(NOT_YET.into())
}

/// `None` is a build the updater leaves alone, as a debug Dioxus build reports.
pub fn update_version() -> Result<Option<u64>, String> {
    Ok(None)
}

pub async fn install_update(_path: &std::path::Path, _version: u64) -> Result<bool, String> {
    Err(NOT_YET.into())
}

pub fn display_size() -> Result<(u32, u32), String> {
    Err(NOT_YET.into())
}

pub fn camera_devices() -> Result<Vec<crate::state::CameraDevice>, String> {
    Err(NOT_YET.into())
}

pub async fn start_screen_share(
    _slot: u32,
    _width: u32,
    _height: u32,
    _fps: u32,
) -> Result<(), String> {
    Err(NOT_YET.into())
}

pub async fn screen_capture_pressure() -> Result<u8, String> {
    Err(NOT_YET.into())
}

pub async fn resize_screen_share(
    _slot: u32,
    _settings: crate::sysvideo::Settings,
) -> Result<(), String> {
    Err(NOT_YET.into())
}

pub async fn start_camera_capture(
    _slot: u32,
    _device: Option<String>,
    _width: u32,
    _height: u32,
    _fps: u32,
) -> Result<(), String> {
    Err(NOT_YET.into())
}

pub fn stop_screen_share(_slot: u32) {}

pub fn stop_camera_capture(_slot: u32) {}

pub async fn stop_camera_capture_wait(_slot: u32) -> Result<(), String> {
    Ok(())
}
