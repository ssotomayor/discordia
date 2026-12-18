#![cfg_attr(not(feature = "ui"), allow(dead_code, unused_imports))]
// Android's `thread_local!` expands to OS-key storage, which this lint flags even with a `const` initializer.
#![cfg_attr(target_os = "android", allow(clippy::missing_const_for_thread_local))]

#[cfg(feature = "ui")]
pub(crate) use dioxus::desktop as platform;

mod accent_color;
mod account_card;
mod account_state;
#[cfg(feature = "ui")]
mod activity_bundle;
#[cfg(feature = "ui")]
mod activity_window;
mod agc;
mod agent_editor;
mod agents;
#[cfg(target_os = "android")]
mod android;
#[cfg(feature = "ui")]
mod app;
#[cfg(feature = "ui")]
mod app_badge;
mod app_install;
mod appearance_settings;
mod audio_device;
mod audio_diag;
mod audio_queue;
mod audio_settings;
mod avatar_cache;
mod bookmarks;
mod bot_command_form;
#[cfg(any(target_os = "android", test))]
mod call_notifications;
mod camera_control;
mod camera_quality;
#[cfg(target_os = "android")]
mod capture_sinks;
mod channel_admin;
mod channel_selection;
mod chat_image;
mod chat_view;
#[cfg(feature = "ui")]
mod clipboard;
mod compose;
mod connection_routes;
mod denoise;
mod e2ee;
mod echo;
mod message_search;
mod mic_profile;
#[cfg(feature = "ui")]
mod text_menu;
#[macro_use]
mod devlog;
mod directory;
mod discord_import_flow;
#[cfg(any(target_os = "android", target_os = "windows", test))]
mod dm_alerts;
mod dm_image_view;
#[cfg(any(target_os = "android", target_os = "windows", test))]
mod dm_notifications;
mod dm_standing;
pub mod dm_transfer;
mod drive;
mod emoji;
mod features;
#[cfg(feature = "ffi")]
pub mod ffi;
#[cfg(all(feature = "ffi", feature = "ui"))]
compile_error!(
    "`ffi` is for a native front end: build it with --no-default-features --features ffi"
);
#[cfg(feature = "ffi")]
uniffi::setup_scaffolding!();
#[doc(hidden)]
#[cfg(feature = "ui")]
pub use app::livekit_bundle_js;
#[doc(hidden)]
#[cfg(feature = "ui")]
pub use features::screenshare::SCREEN_JS;
#[cfg(feature = "ui")]
mod file_dialog;
mod giphy;
#[cfg(feature = "ui")]
mod gnome_avatar;
#[cfg(feature = "ui")]
mod google_drive;
mod guild_events;
mod guild_hub_flow;
mod guild_settings_form;
#[cfg(not(feature = "ui"))]
mod headless;
#[cfg(all(test, not(feature = "ui")))]
mod headless_tests;
mod host;
mod i18n;
mod identity;
mod identity_backup;
mod identity_flow;
#[cfg(feature = "ui")]
mod image_assets;
mod image_edit;
mod invites;
mod keyvault;
mod known_servers;
mod left_off;
#[cfg(not(target_os = "android"))]
mod legacy_folder;
mod leveling;
#[cfg(test)]
#[path = "../../vendor/livekit/src/rtc_engine/start_bitrate.rs"]
mod livekit_start_bitrate_tests;
#[cfg(test)]
mod livekit_transport_tests;
mod local_camera;
mod local_share;
mod media_cache;
mod media_tokens;
mod mediakey;
mod member_list;
mod mention_tap;
mod native_sounds;
mod net;
mod nostr;
#[cfg(feature = "ui")]
mod owner_check;
mod playback_limiter;
mod poll_card;
mod portmap;
mod ports;
mod presence;
mod profile;
mod profile_editor;
mod protocol;
pub mod push;
mod push_relay;
mod quic;
mod rail;
mod rawmic;
#[cfg(feature = "ui")]
#[cfg(test)]
mod render_check;
#[cfg(feature = "selfhost")]
mod rendezvous;
mod role_admin;
mod route_reporting;
#[cfg(feature = "ui")]
mod server_lookup;
mod server_settings_form;
mod service_task;
mod session;
mod session_effects;
mod settings;
mod sfu_tunnel;
#[cfg(feature = "ui")]
#[cfg(target_os = "windows")]
mod single_instance;
mod sound_admin;
mod sound_decode;
mod sound_policy;
mod state;
#[cfg(feature = "ui")]
mod state_hooks;
mod store;
mod stream_audio;
mod stream_placement;
mod sysaudio;
mod syscamera;
mod sysvideo;
mod themes;
mod topology_legs;
mod tzgeo;
mod ui_size;
mod update;
mod version;
#[cfg(not(feature = "ui"))]
mod video_viewer;
mod voice_cmd;
mod voice_controls;
mod voice_handoff;
mod voice_invites;
mod voice_record;
mod voice_session;
#[cfg(any(target_os = "android", feature = "ffi"))]
mod wakeups;
#[cfg(feature = "ui")]
#[cfg(target_os = "windows")]
mod webview2;
#[cfg(feature = "ui")]
#[cfg(target_os = "windows")]
mod windows_notifications;
mod xp_ledger;

#[cfg(feature = "ui")]
#[cfg(target_os = "windows")]
use crate::platform::tao::window::Icon;
#[cfg(feature = "ui")]
use crate::platform::{Config, WindowBuilder, tao::dpi::LogicalSize};
#[cfg(feature = "ui")]
use dioxus::LaunchBuilder;

pub fn log_crate_root() -> &'static str {
    module_path!().split("::").next().unwrap_or("gromi")
}

fn init_logging() {
    let sink = Sink::open();
    let ansi = matches!(sink, Sink::Stdout);
    let _ = tracing_subscriber::fmt()
        .with_env_filter(default_filter())
        .with_target(false)
        .with_ansi(ansi)
        .with_writer(move || sink.clone())
        .try_init();
    redirect_std_handles();
    install_panic_hook();
    tracing::info!(
        version = version::VERSION,
        pid = std::process::id(),
        "Gromi starting"
    );
}

#[cfg(target_os = "windows")]
fn redirect_std_handles() {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Console::{STD_ERROR_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle};

    if cfg!(debug_assertions) {
        return;
    }
    let Some(file) = LOG_FILE.get() else { return };
    let raw = file
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_raw_handle();
    unsafe {
        let _ = SetStdHandle(STD_OUTPUT_HANDLE, HANDLE(raw as _));
        let _ = SetStdHandle(STD_ERROR_HANDLE, HANDLE(raw as _));
    }
}

#[cfg(target_os = "macos")]
fn redirect_std_handles() {
    use std::os::fd::AsRawFd;

    let Some(file) = LOG_FILE.get() else { return };
    let file = file.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: the locked file keeps its descriptor open while dup2 replaces stderr.
    let result = unsafe { libc::dup2(file.as_raw_fd(), libc::STDERR_FILENO) };
    if result == -1 {
        let error = std::io::Error::last_os_error();
        drop(file);
        tracing::warn!(%error, "could not redirect stderr to the application log");
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn redirect_std_handles() {}

const LOG_MAX_BYTES: u64 = 5 * 1024 * 1024;

/// The second launch uses this title to grant the primary foreground permission.
#[cfg(feature = "ui")]
pub(crate) const MAIN_WINDOW_TITLE: &str = "Gromi";

/// Set on the process the updater spawns to replace a running one: the
/// single-instance guard waits for the old process instead of focusing it.
pub(crate) const RESTART_FLAG: &str = "--replaced";

static LOG_FILE: std::sync::OnceLock<std::sync::Arc<std::sync::Mutex<std::fs::File>>> =
    std::sync::OnceLock::new();

fn log_path() -> std::path::PathBuf {
    identity::config_dir().join("logs").join("gromi.log")
}

#[derive(Clone)]
enum Sink {
    Stdout,
    File(std::sync::Arc<std::sync::Mutex<std::fs::File>>),
}

impl Sink {
    fn open() -> Self {
        if cfg!(debug_assertions) {
            return Self::Stdout;
        }
        Self::open_file().unwrap_or(Self::Stdout)
    }

    fn open_file() -> Option<Self> {
        let path = log_path();
        std::fs::create_dir_all(path.parent()?).ok()?;
        rotate(&path, LOG_MAX_BYTES);
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .ok()?;
        let file = LOG_FILE.get_or_init(|| std::sync::Arc::new(std::sync::Mutex::new(file)));
        Some(Self::File(file.clone()))
    }
}

impl std::io::Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        #[cfg(target_os = "android")]
        logcat::write(buf);
        match self {
            Self::File(f) => f.lock().unwrap_or_else(|e| e.into_inner()).write_all(buf),
            Self::Stdout => std::io::stdout().write_all(buf),
        }
        .map(|()| buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::File(f) => f.lock().unwrap_or_else(|e| e.into_inner()).flush(),
            Self::Stdout => std::io::stdout().flush(),
        }
    }
}

// The log file is in private storage a release APK cannot hand out, so it also goes to logcat.
#[cfg(any(target_os = "android", test))]
mod logcat {
    #[cfg(target_os = "android")]
    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(
            priority: std::ffi::c_int,
            tag: *const std::ffi::c_char,
            text: *const std::ffi::c_char,
        ) -> std::ffi::c_int;
    }

    // liblog cuts an entry near 4 KB, which would cut a panic backtrace short.
    #[cfg(target_os = "android")]
    const ENTRY_BYTES: usize = 4000;

    #[cfg(target_os = "android")]
    pub(crate) fn write(line: &[u8]) {
        let priority = priority(line);
        let text = String::from_utf8_lossy(line);
        for chunk in chunks(text.trim_end(), ENTRY_BYTES) {
            let Ok(text) = std::ffi::CString::new(chunk.replace('\0', "")) else {
                continue;
            };
            unsafe { __android_log_write(priority, c"Gromi".as_ptr(), text.as_ptr()) };
        }
    }

    pub(super) fn priority(line: &[u8]) -> std::ffi::c_int {
        let head = &line[..line.len().min(48)];
        let has = |level: &[u8]| head.windows(level.len()).any(|w| w == level);
        if has(b"ERROR") {
            6
        } else if has(b" WARN") {
            5
        } else if has(b" INFO") {
            4
        } else {
            3
        }
    }

    pub(super) fn chunks(text: &str, max: usize) -> impl Iterator<Item = &str> {
        let mut rest = text;
        std::iter::from_fn(move || {
            if rest.is_empty() {
                return None;
            }
            let mut end = rest.len().min(max);
            if end < rest.len() {
                while !rest.is_char_boundary(end) {
                    end -= 1;
                }
                if let Some(newline) = rest[..end].rfind('\n').filter(|&at| at > 0) {
                    end = newline + 1;
                }
            }
            let (head, tail) = rest.split_at(end);
            rest = tail;
            Some(head.trim_end_matches('\n'))
        })
    }
}

fn rotate(path: &std::path::Path, max_bytes: u64) {
    let full = std::fs::metadata(path).is_ok_and(|m| m.len() >= max_bytes);
    if full {
        let _ = std::fs::rename(path, path.with_extension("log.1"));
    }
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("{info}\n{}", std::backtrace::Backtrace::force_capture());
        previous(info);
    }));
}

fn default_filter() -> tracing_subscriber::EnvFilter {
    use tracing_subscriber::EnvFilter;
    EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(format!(
            "warn,{}=info,gromi=info,Gromi=info,gromi_server=info,dioxus_desktop=info",
            log_crate_root()
        ))
    })
}

#[cfg(feature = "ui")]
pub fn run() {
    #[cfg(target_os = "windows")]
    if std::env::args().any(|arg| arg == windows_notifications::REGISTER_FLAG) {
        match windows_notifications::register_identity() {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("Could not register Windows notifications: {error}");
                std::process::exit(1);
            }
        }
    }
    // SAFETY: before the app starts any thread.
    let adopted = unsafe { protocol::legacy::adopt_legacy_env() };
    let moved = identity::migrate_legacy_config_dir();
    register_ports();
    init_logging();
    if let Some(line) = moved {
        tracing::info!("{line}");
    }
    if !adopted.is_empty() {
        tracing::info!("read old DISCORDIA_* variables as {}", adopted.join(", "));
    }
    voice_record::start_from_env();

    #[cfg(target_os = "windows")]
    init_windows_identity();

    // The installer runs this binary with `--ensure-webview2` while a user's
    // Gromi may be open, so that probe must not be mistaken for a launch.
    #[cfg(target_os = "windows")]
    if !std::env::args().any(|arg| arg == webview2::ENSURE_FLAG) && !single_instance::acquire() {
        return;
    }

    #[cfg(target_os = "windows")]
    app::init_tray_quit_bridge();

    update::sweep_outgoing();

    #[cfg(target_os = "windows")]
    webview2::gate();

    #[cfg(target_os = "windows")]
    {
        let base_args = "--unsafely-treat-insecure-origin-as-secure=\
             http://dioxus.index.html,http://dioxus.index.html/";
        let existing = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
        let arguments = if existing.is_empty() {
            base_args.to_owned()
        } else {
            format!("{base_args} {existing}")
        };
        #[cfg(debug_assertions)]
        let arguments = match crate::protocol::legacy::var("GROMI_WEBVIEW_DEBUG_PORT")
            .ok()
            .and_then(|value| value.parse::<std::num::NonZeroU16>().ok())
        {
            Some(port) => format!(
                "{arguments} --remote-debugging-address=127.0.0.1 --remote-debugging-port={port}"
            ),
            None => arguments,
        };
        // SAFETY: WebView2 reads this before launch; no WebView threads exist yet.
        unsafe {
            std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", arguments);
        }
    }

    {
        let window = WindowBuilder::new()
            .with_title(MAIN_WINDOW_TITLE)
            .with_inner_size(LogicalSize::new(1440.0, 900.0))
            // The binding case is the social drawer open: it floors at 600 and the
            // connect form stops being readable under ~420. Anything narrower and
            // the form starts wrapping its own controls.
            .with_min_inner_size(LogicalSize::new(1024.0, 600.0))
            .with_always_on_top(false)
            .with_window_icon(load_window_icon());
        #[cfg(target_os = "windows")]
        let window = {
            use crate::platform::tao::platform::windows::WindowBuilderExtWindows;
            window.with_decorations(false).with_undecorated_shadow(true)
        };
        let window = mac_window(window);
        LaunchBuilder::new()
            .with_cfg(apply_menu(
                app::desktop_config(settings::load_or_default().language.resolve())
                    .with_window(window)
                    .with_custom_event_handler(activity_window::on_event),
            ))
            .launch(app::App);
    }
}

#[cfg(feature = "ui")]
fn register_ports() {
    ports::register(ports::Ports {
        // State changes outside a Dioxus runtime (tests, a torn-down window) have no page to tell.
        webview_js: |js| {
            if dioxus::core::Runtime::try_current().is_some() {
                let _ = dioxus::document::eval(js);
            }
        },
        activity: features::activities::inbound,
        stop_webview_media: || {
            Box::pin(async {
                let mut stop = dioxus::document::eval(features::workspace::STOP_WEBVIEW_MEDIA_JS);
                stop.recv::<bool>()
                    .await
                    .map(|_| ())
                    .map_err(|_| "Could not stop the voice channel media.".to_string())
            })
        },
        #[cfg(target_os = "windows")]
        dm_notification: dm_notifications::show,
    });
}

#[cfg(feature = "ui")]
#[cfg(target_os = "windows")]
fn init_windows_identity() {
    // SAFETY: Windows receives a static, NUL-terminated UTF-16 application identifier.
    if let Err(error) = unsafe {
        windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(windows::core::w!(
            "com.gromi.app"
        ))
    } {
        tracing::warn!(%error, "could not set Gromi's Windows application identity");
    }
    if let Err(error) = windows_notifications::register_identity() {
        tracing::warn!(%error, "could not register Gromi's notification shortcut");
    }
}

#[cfg(feature = "ui")]
#[cfg(target_os = "macos")]
fn apply_menu(cfg: Config) -> Config {
    cfg
}

#[cfg(feature = "ui")]
#[cfg(not(target_os = "macos"))]
fn apply_menu(cfg: Config) -> Config {
    cfg.with_menu(None)
}

#[cfg(feature = "ui")]
#[cfg(target_os = "windows")]
fn load_window_icon() -> Option<Icon> {
    let png = include_bytes!("../assets/icon-1024.png");
    let img = image::load_from_memory(png).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).ok()
}

#[cfg(feature = "ui")]
#[cfg(not(target_os = "windows"))]
fn load_window_icon() -> Option<crate::platform::tao::window::Icon> {
    None
}

#[cfg(feature = "ui")]
#[cfg(target_os = "macos")]
fn mac_window(w: WindowBuilder) -> WindowBuilder {
    use crate::platform::tao::platform::macos::WindowBuilderExtMacOS;
    w.with_titlebar_transparent(true)
        .with_title_hidden(true)
        .with_fullsize_content_view(true)
}

#[cfg(feature = "ui")]
#[cfg(not(target_os = "macos"))]
fn mac_window(w: WindowBuilder) -> WindowBuilder {
    w
}

#[cfg(test)]
mod logging_tests {
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "launched by macOS Launch Services with an isolated config directory"]
    fn bundle_stderr_reaches_the_log() {
        assert!(crate::protocol::legacy::var_os("GROMI_CONFIG_DIR").is_some());
        let _sink = super::Sink::open_file().expect("open the bundle log");
        super::redirect_std_handles();
        eprintln!("stderr from Launch Services");
    }

    #[test]
    fn an_event_from_this_crate_reaches_the_writer() {
        use std::sync::{Arc, Mutex};
        #[derive(Clone, Default)]
        struct Capture(Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Capture {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let capture = Capture::default();
        let sink = capture.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_env_filter(super::default_filter())
            .with_target(false)
            .with_ansi(false)
            .with_writer(move || sink.clone())
            .finish();

        tracing::subscriber::with_default(subscriber, || {
            tracing::info!(marker = "reachability", "direct path lost to the relay");
            tracing::info!(target: "dioxus_desktop::edits", "Webview first edit batch acknowledged");
            tracing::debug!("noise that should stay filtered out");
        });

        let printed = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
        assert!(
            printed.contains("direct path lost to the relay"),
            "nothing was printed — the filter does not match this crate: {printed:?}"
        );
        assert!(!printed.contains("noise that should stay"), "{printed}");
        assert!(
            printed.contains("Webview first edit batch acknowledged"),
            "{printed}"
        );
    }

    #[test]
    fn logcat_entries_keep_their_level_and_split_long_lines_whole() {
        use super::logcat::{chunks, priority};
        assert_eq!(priority(b"2026-11-15T10:00:00.000000Z  WARN stall"), 5);
        assert_eq!(priority(b"2026-11-15T10:00:00.000000Z ERROR boom"), 6);
        assert_eq!(priority(b"2026-11-15T10:00:00.000000Z  INFO hi"), 4);
        assert_eq!(priority(b"2026-11-15T10:00:00.000000Z DEBUG x"), 3);

        let text = "first line\nsecond line\nthird é line";
        let parts: Vec<_> = chunks(text, 16).collect();
        assert_eq!(parts, ["first line", "second line", "third é line"]);
        assert!(chunks("ééééé", 3).all(|part| part == "é"));
        assert_eq!(chunks("", 10).count(), 0);
    }

    #[test]
    fn a_full_log_rolls_over_and_keeps_one_generation() {
        let dir = std::env::temp_dir().join("dxf-log-rotate-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("gromi.log");
        let rolled = dir.join("gromi.log.1");

        std::fs::write(&path, b"0123456789").unwrap();
        super::rotate(&path, 100);
        assert!(
            path.exists(),
            "rotated a log that was nowhere near the limit"
        );
        assert!(!rolled.exists());

        super::rotate(&path, 10);
        assert!(!path.exists(), "the full log was left in place");
        assert_eq!(std::fs::read(&rolled).unwrap(), b"0123456789");

        std::fs::write(&path, b"newer").unwrap();
        super::rotate(&path, 1);
        assert_eq!(std::fs::read(&rolled).unwrap(), b"newer");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
