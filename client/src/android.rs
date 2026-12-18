//! `crate::android` for the native app (#566): no Activity and no tao. The
//! front end answers through `ffi::Platform`; `NativeRuntime.initialize` gives
//! the process its JVM and application context. Its capturers' frames come back
//! through `ffi/capture.rs` into `capture_sinks`.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use jni::JNIEnv;
use jni::objects::JObject;
use zeroize::Zeroizing;

pub(crate) use crate::wakeups::{network_changes, nostr_wakeups, note_resume, resumes};

const NOT_YET: &str = "Not available in this build yet.";
const NO_HOST: &str = "The identity vault cannot be opened before the app has started.";
const NO_APP: &str = "Not available before the app has started.";
const MICROPHONE_REQUIRED: &str =
    "Microphone permission is required. Enable it in Android app settings.";
const CAMERA_REQUIRED: &str = "Camera permission is required. Enable it in Android app settings.";
/// The classes checked before WebRTC starts: without them the
/// first voice call fails in Java rather than here.
const WEBRTC_CLASSES: [&str; 4] = [
    "livekit/org/jni_zero/JniZero",
    "livekit/org/jni_zero/CommonApis",
    "livekit/org/webrtc/ContextUtils",
    "livekit/org/webrtc/DefaultVideoEncoderFactory",
];

pub(crate) type Later<T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send>>;

/// What only the running front end can answer; `ffi::Core` registers it.
pub(crate) trait Host: Send + Sync {
    /// The vault passphrase, lowercase hex. The front end owns `vault.backend`
    /// and never makes a key once anything is stored (trap 23).
    fn vault_passphrase(&self) -> Result<Zeroizing<String>, String>;
    fn system_language(&self) -> String;
    fn microphone_granted(&self) -> Result<bool, String>;
    fn request_microphone(&self) -> Later<bool>;
    fn camera_granted(&self) -> Result<bool, String>;
    fn request_camera(&self) -> Later<bool>;
    fn start_call_service(&self, slot: u32) -> Later<bool>;
    fn stop_call_service(&self, slot: u32) -> Result<(), String>;
    fn notification_command(&self, method: &str, payload: String) -> Result<(), String>;
    fn set_notification_account(&self, account: String, labels: String) -> Result<(), String>;
    fn request_push_token(&self) -> Result<(), String>;
    fn push_available(&self) -> Result<bool, String>;
    fn installed_version(&self) -> Result<Option<u64>, String>;
    fn install_update(&self, path: String, version: u64) -> Later<bool>;
    fn cancel_update(&self) -> Result<(), String>;
    fn camera_devices(&self) -> Result<Vec<crate::state::CameraDevice>, String>;
    fn start_camera_capture(
        &self,
        slot: u32,
        device: Option<String>,
        width: u32,
        height: u32,
        fps: u32,
    ) -> Later<bool>;
    fn stop_camera_capture(&self, slot: u32) -> Result<(), String>;
    fn stop_camera_capture_wait(&self, slot: u32) -> Later<()>;
    fn display_size(&self) -> Result<(u32, u32), String>;
    fn request_screen_capture(&self) -> Later<bool>;
    fn start_screen_share(&self, slot: u32, width: u32, height: u32, fps: u32) -> Later<bool>;
    fn resize_screen_share(&self, slot: u32, width: u32, height: u32, fps: u32) -> Later<bool>;
    fn stop_screen_share(&self, slot: u32) -> Result<(), String>;
    fn screen_capture_pressure(&self) -> Result<u8, String>;
    fn playback_capture_supported(&self) -> Result<bool, String>;
    fn start_playback_audio(&self, slot: u32) -> Later<bool>;
    fn playback_audio_active(&self, slot: u32) -> Later<bool>;
    fn stop_playback_audio(&self, slot: u32) -> Result<(), String>;
}

static HOST: parking_lot::RwLock<Option<Arc<dyn Host>>> = parking_lot::RwLock::new(None);
static DIRS: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
static PERMISSION_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
/// WebRTC's Java side, started once by `NativeRuntime.initialize`.
static WEBRTC: OnceLock<Result<(), String>> = OnceLock::new();

pub(crate) fn set_host(host: Option<Arc<dyn Host>>) {
    *HOST.write() = host;
}

fn host() -> Option<Arc<dyn Host>> {
    HOST.read().clone()
}

/// From `GromiApp.onCreate` on the main thread, before any core: cpal, the
/// DNS reader and netdev find the JVM and the application through `ndk_context`.
/// FindClass here sees the app's classes, which WebRTC's class loader needs.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_gromi_app_platform_NativeRuntime_initialize(
    mut env: JNIEnv<'_>,
    _runtime: JObject<'_>,
    context: JObject<'_>,
) -> jni::sys::jboolean {
    let ready = WEBRTC.get_or_init(|| initialize(&mut env, &context));
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    match ready {
        Ok(()) => jni::sys::JNI_TRUE,
        Err(_) => jni::sys::JNI_FALSE,
    }
}

fn initialize(env: &mut JNIEnv<'_>, context: &JObject<'_>) -> Result<(), String> {
    let application = env
        .call_method(
            context,
            "getApplicationContext",
            "()Landroid/content/Context;",
            &[],
        )
        .and_then(|value| value.l())
        .map_err(system_error)?;
    let application = env.new_global_ref(application).map_err(system_error)?;
    let vm = env
        .get_java_vm()
        .map_err(system_error)?
        .get_java_vm_pointer();
    let context = application.as_obj().as_raw();
    // Both keep the reference for the life of the process.
    std::mem::forget(application);
    // SAFETY: the VM and a global reference that is never deleted; this runs once per process.
    unsafe { ndk_context::initialize_android_context(vm.cast(), context.cast()) };
    for name in WEBRTC_CLASSES {
        if env.find_class(name).is_err() {
            let _ = env.exception_clear();
            return Err(format!("{name} is not in the APK"));
        }
    }
    // SAFETY: as above; WebRTC's FindClass needs this application Java frame.
    let ready =
        unsafe { webrtc_sys::android::ffi::init_android_context(vm.cast(), context as usize) };
    if ready {
        Ok(())
    } else {
        Err("WebRTC did not take the application context".into())
    }
}

// WebRTC caches JNIEnv in TLS. A temporary attachment by a callback must never
// detach a worker that WebRTC will reuse on the next dial.
pub(crate) fn attach_worker() {
    let vm = ndk_context::android_context().vm();
    // SAFETY: NativeRuntime supplied this process-wide VM before starting the core.
    let attached = unsafe { jni::JavaVM::from_raw(vm.cast()) }
        .and_then(|vm| vm.attach_current_thread_permanently().map(|_| ()));
    if let Err(error) = attached {
        tracing::error!(%error, "could not attach Android worker");
    }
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

pub use crate::capture_sinks::{
    filter_capture_frames, next_slot, register_frame_sink, unregister_frame_sink,
};

pub(crate) async fn on_ui<T: Send + 'static>(
    _action: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    Err(NOT_YET.into())
}

pub async fn ensure_media_ready() -> Result<(), String> {
    static LOGGED: std::sync::Once = std::sync::Once::new();
    match WEBRTC.get() {
        Some(Ok(())) => Ok(()),
        Some(Err(error)) => {
            LOGGED.call_once(|| tracing::error!(%error, "Android WebRTC initialization failed"));
            Err("Android voice initialization failed.".into())
        }
        None => Err("Android voice is not initialized yet.".into()),
    }
}

pub fn check_voice_ready() -> Result<(), String> {
    match WEBRTC.get() {
        Some(Ok(())) => Ok(()),
        _ => Err("Android voice is not initialized yet.".into()),
    }
}

pub fn check_microphone_permission() -> Result<(), String> {
    if host().ok_or(NO_APP)?.microphone_granted()? {
        Ok(())
    } else {
        Err(MICROPHONE_REQUIRED.into())
    }
}

pub fn check_camera_permission() -> Result<(), String> {
    if host().ok_or(NO_APP)?.camera_granted()? {
        Ok(())
    } else {
        Err(CAMERA_REQUIRED.into())
    }
}

pub fn camera_permission_granted() -> bool {
    host().is_some_and(|host| host.camera_granted().unwrap_or(false))
}

/// Asked for on use, like the microphone: a camera starts only after the person agrees.
pub async fn prepare_camera() -> Result<(), String> {
    let _guard = PERMISSION_LOCK.lock().await;
    if check_camera_permission().is_ok() {
        return Ok(());
    }
    let asked = host().ok_or(NO_APP)?.request_camera();
    let granted = tokio::time::timeout(Duration::from_secs(60), asked)
        .await
        .map_err(|_| "Camera permission request timed out.".to_string())??;
    if granted {
        check_camera_permission()
    } else {
        Err(CAMERA_REQUIRED.into())
    }
}

/// Asked for on use: a refusal keeps nobody from chatting.
pub async fn prepare_voice() -> Result<(), String> {
    ensure_media_ready().await?;
    let _guard = PERMISSION_LOCK.lock().await;
    if check_microphone_permission().is_ok() {
        return Ok(());
    }
    let asked = host().ok_or(NO_APP)?.request_microphone();
    let granted = tokio::time::timeout(Duration::from_secs(60), asked)
        .await
        .map_err(|_| "Microphone permission request timed out.".to_string())??;
    if granted {
        check_microphone_permission()
    } else {
        Err(MICROPHONE_REQUIRED.into())
    }
}

/// The call foreground service, held for the microphone while this lives.
pub struct BackgroundCall {
    slot: u32,
    active: bool,
}

static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Whether a call holds the microphone, which is when the app holds Android's call audio.
pub fn in_call() -> bool {
    CALLS.load(std::sync::atomic::Ordering::Relaxed) > 0
}

impl BackgroundCall {
    pub async fn start() -> Result<Self, String> {
        let host = host().ok_or(NO_APP)?;
        let mut guard = Self {
            slot: next_slot(),
            active: false,
        };
        let started =
            tokio::time::timeout(Duration::from_secs(10), host.start_call_service(guard.slot))
                .await
                .map_err(|_| "Android call foreground service timed out.".to_string())??;
        if !started {
            return Err("Android could not keep this call active in the background. Open the app and try again.".into());
        }
        guard.active = true;
        CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        crate::call_notifications::wake();
        Ok(guard)
    }
}

impl Drop for BackgroundCall {
    fn drop(&mut self) {
        if self.active {
            CALLS.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
            crate::call_notifications::wake();
        }
        let stopped = host()
            .ok_or_else(|| NO_APP.to_string())
            .and_then(|host| host.stop_call_service(self.slot));
        if let Err(error) = stopped {
            tracing::warn!(%error, "Android call foreground service cleanup failed");
        }
    }
}

pub(crate) fn notification_command(method: &'static str, payload: String) {
    let done = host()
        .ok_or_else(|| NO_APP.to_string())
        .and_then(|host| host.notification_command(method, payload));
    if let Err(error) = done {
        tracing::warn!(%error, method, "Android notification operation failed");
    }
}

pub(crate) fn set_notification_account(account: String, labels: String) {
    let done = host()
        .ok_or_else(|| NO_APP.to_string())
        .and_then(|host| host.set_notification_account(account, labels));
    if let Err(error) = done {
        tracing::warn!(%error, "Could not initialize DM notifications");
    }
}

/// The front end reports the stored token and the notification switch through
/// `on_push_platform` before this returns, then fetches a fresh token.
pub(crate) fn request_push_token() -> Result<(), String> {
    host().ok_or(NO_APP)?.request_push_token()
}

/// False in a build without the `FIREBASE_*` values: Firebase never started.
pub(crate) fn push_available() -> bool {
    host().is_some_and(|host| host.push_available().unwrap_or(false))
}

fn system_error(error: jni::errors::Error) -> String {
    format!("Android system call failed: {error}")
}

/// Android 10 and later, whose projection can record other apps' playback.
pub fn playback_capture_supported() -> bool {
    host().is_some_and(|host| host.playback_capture_supported().unwrap_or(false))
}

/// The share's own projection, so no second consent; this app's sounds are left out.
pub async fn start_playback_audio(slot: u32) -> Result<bool, String> {
    host().ok_or(NO_APP)?.start_playback_audio(slot).await
}

pub async fn playback_audio_active(slot: u32) -> Result<bool, String> {
    host().ok_or(NO_APP)?.playback_audio_active(slot).await
}

pub fn stop_playback_audio(slot: u32) {
    if let Some(Err(error)) = host().map(|host| host.stop_playback_audio(slot)) {
        tracing::warn!(%error, "Android playback capture cleanup failed");
    }
}

pub fn read_clipboard_image() -> Result<Vec<u8>, String> {
    Err(NOT_YET.into())
}

/// `None` is a build the updater leaves alone: debug, or another package.
pub fn update_version() -> Result<Option<u64>, String> {
    match host() {
        Some(host) => host.installed_version(),
        None => Ok(None),
    }
}

pub async fn install_update(path: &std::path::Path, version: u64) -> Result<bool, String> {
    let path = path
        .to_str()
        .ok_or("Invalid Android update path.")?
        .to_owned();
    let host = host().ok_or("Android update installation is unavailable.")?;
    struct Cancel(Arc<dyn Host>);
    impl Drop for Cancel {
        fn drop(&mut self) {
            if let Err(error) = self.0.cancel_update() {
                tracing::debug!(%error, "Android update cancel failed");
            }
        }
    }
    let installing = host.install_update(path, version);
    let _cancel = Cancel(host);
    tokio::time::timeout(Duration::from_secs(15 * 60), installing)
        .await
        .map_err(|_| "Android installer did not respond. You can try again.".to_owned())?
}

pub fn display_size() -> Result<(u32, u32), String> {
    host().ok_or(NO_APP)?.display_size()
}

pub fn camera_devices() -> Result<Vec<crate::state::CameraDevice>, String> {
    host().ok_or(NO_APP)?.camera_devices()
}

pub async fn start_screen_share(
    slot: u32,
    width: u32,
    height: u32,
    fps: u32,
) -> Result<(), String> {
    let started = host()
        .ok_or(NO_APP)?
        .start_screen_share(slot, width, height, fps);
    if answered_within(SCREEN_CONSENT, started, SCREEN_TIMED_OUT).await? {
        Ok(())
    } else {
        Err(SCREEN_REFUSED.into())
    }
}

/// Asked on its own, before the app announces a share.
pub async fn request_screen_capture() -> Result<(), String> {
    let granted = host().ok_or(NO_APP)?.request_screen_capture();
    if answered_within(SCREEN_CONSENT, granted, SCREEN_TIMED_OUT).await? {
        Ok(())
    } else {
        Err(SCREEN_REFUSED.into())
    }
}

pub async fn screen_capture_pressure() -> Result<u8, String> {
    host().ok_or(NO_APP)?.screen_capture_pressure()
}

pub async fn resize_screen_share(
    slot: u32,
    settings: crate::sysvideo::Settings,
) -> Result<(), String> {
    let resized = host().ok_or(NO_APP)?.resize_screen_share(
        slot,
        settings.width,
        settings.height,
        settings.fps,
    );
    let applied = answered_within(CAMERA_START, resized, SCREEN_TIMED_OUT).await?;
    if applied {
        Ok(())
    } else {
        Err("Android screen capture could not change its budget".into())
    }
}

pub async fn start_camera_capture(
    slot: u32,
    device: Option<String>,
    width: u32,
    height: u32,
    fps: u32,
) -> Result<(), String> {
    let started = host()
        .ok_or(NO_APP)?
        .start_camera_capture(slot, device, width, height, fps);
    if answered_within(CAMERA_START, started, CAMERA_TIMED_OUT).await? {
        Ok(())
    } else {
        Err("The camera could not be opened.".into())
    }
}

/// Never waited on: callers may be dropping a publication.
pub fn stop_screen_share(slot: u32) {
    if let Some(Err(error)) = host().map(|host| host.stop_screen_share(slot)) {
        tracing::warn!(%error, "Couldn't stop an Android capture");
    }
}

pub fn stop_camera_capture(slot: u32) {
    if let Some(Err(error)) = host().map(|host| host.stop_camera_capture(slot)) {
        tracing::warn!(%error, "Couldn't stop an Android capture");
    }
}

pub async fn stop_camera_capture_wait(slot: u32) -> Result<(), String> {
    host().ok_or(NO_APP)?.stop_camera_capture_wait(slot).await
}

const SCREEN_CONSENT: Duration = Duration::from_secs(60);
const CAMERA_START: Duration = Duration::from_secs(20);
const SCREEN_TIMED_OUT: &str = "The screen capture request timed out.";
const CAMERA_TIMED_OUT: &str = "The camera did not start in time.";
const SCREEN_REFUSED: &str = "Screen sharing was refused.";

async fn answered_within<T>(limit: Duration, answer: Later<T>, late: &str) -> Result<T, String> {
    tokio::time::timeout(limit, answer)
        .await
        .map_err(|_| late.to_string())?
}
