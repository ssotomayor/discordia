use dioxus::prelude::*;

use crate::features::{account::AccountView, identity_setup::IdentitySetupView};
use crate::identity::Identity;
use crate::session;
use crate::state::{SessionMode, SessionParams};
use url::Url;

#[cfg(target_os = "windows")]
static TRAY_QUIT_RECEIVER: std::sync::OnceLock<
    std::sync::Mutex<Option<tokio::sync::mpsc::UnboundedReceiver<()>>>,
> = std::sync::OnceLock::new();
#[cfg(target_os = "windows")]
static TRAY_RESTORE_RECEIVER: std::sync::OnceLock<
    std::sync::Mutex<Option<tokio::sync::mpsc::UnboundedReceiver<()>>>,
> = std::sync::OnceLock::new();
#[cfg(target_os = "windows")]
static TRAY_RESTORE_SENDER: std::sync::OnceLock<tokio::sync::mpsc::UnboundedSender<()>> =
    std::sync::OnceLock::new();
#[cfg(target_os = "windows")]
static TRAY_QUIT_AVAILABLE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(target_os = "windows")]
pub fn request_restore() {
    if let Some(sender) = TRAY_RESTORE_SENDER.get() {
        let _ = sender.send(());
    }
}

#[cfg(target_os = "windows")]
pub fn init_tray_quit_bridge() {
    TRAY_QUIT_AVAILABLE.store(true, std::sync::atomic::Ordering::SeqCst);

    let (quit_sender, quit_receiver) = tokio::sync::mpsc::unbounded_channel();
    let (restore_sender, restore_receiver) = tokio::sync::mpsc::unbounded_channel();

    let _ = TRAY_RESTORE_SENDER.set(restore_sender.clone());

    if TRAY_QUIT_RECEIVER
        .set(std::sync::Mutex::new(Some(quit_receiver)))
        .is_err()
    {
        tracing::warn!("Tray quit bridge was already initialized");
        return;
    }
    if TRAY_RESTORE_RECEIVER
        .set(std::sync::Mutex::new(Some(restore_receiver)))
        .is_err()
    {
        tracing::warn!("Tray restore bridge was already initialized");
        return;
    }

    crate::single_instance::init_restore_bridge(restore_sender.clone());

    crate::platform::trayicon::menu::MenuEvent::set_event_handler(Some(
        move |event: crate::platform::trayicon::menu::MenuEvent| {
            if event.id.0.as_str() == "gromi-quit" {
                tracing::info!("Received exit request from tray menu");
                if quit_sender.send(()).is_err() {
                    tracing::warn!("Tray quit request could not reach the app");
                }
            }
        },
    ));
    crate::platform::trayicon::TrayIconEvent::set_event_handler(Some(
        move |event: crate::platform::trayicon::TrayIconEvent| {
            if matches!(
                event,
                crate::platform::trayicon::TrayIconEvent::Click {
                    button: crate::platform::trayicon::MouseButton::Left,
                    ..
                }
            ) {
                tracing::info!("Received restore request from tray icon");
                if restore_sender.send(()).is_err() {
                    tracing::warn!("Tray restore request could not reach the app");
                }
            }
        },
    ));
}

pub fn start_window_drag() {
    crate::platform::window().drag();
}

pub fn open_external(url: &str) {
    let Some(url) = openable(url) else { return };
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{HSTRING, PCWSTR, w};
        let target = HSTRING::from(url.as_str());
        // SAFETY: every pointer outlives the call and ShellExecuteW does not retain them.
        unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &target,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        #[cfg(target_os = "macos")]
        let opener = "open";
        #[cfg(not(target_os = "macos"))]
        let opener = "xdg-open";
        let _ = std::process::Command::new(opener).arg(url.as_str()).spawn();
    }
}

/// Chat text reaches this. Anything but a parsed web URL is refused because the
/// opener dispatches on scheme, and `cmd /C start` once read `&` as a command.
fn openable(url: &str) -> Option<Url> {
    let url = Url::parse(url).ok()?;
    (matches!(url.scheme(), "http" | "https") && url.host_str().is_some()).then_some(url)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    /// The head alone, for 16–32px.
    Small,
    /// The head with headphones, for 64px and up.
    Full,
    /// The full mark over the wordmark.
    Lockup,
}

impl Mark {
    fn svgs(self) -> (&'static str, &'static str) {
        match self {
            Mark::Small => (
                include_str!("../assets/brand/gromi-mark-small.svg"),
                include_str!("../assets/brand/gromi-mark-small-on-dark.svg"),
            ),
            Mark::Full => (
                include_str!("../assets/brand/gromi-mark.svg"),
                include_str!("../assets/brand/gromi-mark-on-dark.svg"),
            ),
            Mark::Lockup => (
                include_str!("../assets/brand/gromi-lockup.svg"),
                &LOCKUP_ON_DARK,
            ),
        }
    }
}

/// No lockup ships for dark grounds; it is the dark mark over the light wordmark,
/// which share the lockup's coordinates.
static LOCKUP_ON_DARK: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    let lockup = include_str!("../assets/brand/gromi-lockup.svg");
    let open = &lockup[..lockup.find("</title>").map_or(0, |i| i + "</title>".len())];
    let body = |svg: &'static str| {
        let start = svg.find("</title>").map_or(0, |i| i + "</title>".len());
        svg[start..].trim_end().trim_end_matches("</svg>")
    };
    format!(
        "{open}{}{}</svg>",
        body(include_str!("../assets/brand/gromi-mark-on-dark.svg")),
        body(include_str!("../assets/brand/gromi-wordmark-light.svg"))
    )
});

/// Both colourings are in the page; `.dxf-light` on the app root picks which shows,
/// so a theme change needs no re-render here.
#[component]
pub fn GromiMark(kind: Mark, #[props(into)] class: String) -> Element {
    let (light, dark) = kind.svgs();
    rsx! {
        span { class: "dxf-mark {class}", "aria-hidden": "true",
            span { class: "dxf-mark-light", dangerous_inner_html: light }
            span { class: "dxf-mark-dark", dangerous_inner_html: dark }
        }
    }
}

/// The hat from the brand page, alone: speaking, loading and typing wear it.
pub const HAT_SVG: &str = r#"<svg viewBox="0 0 20 20" aria-hidden="true"><path fill="currentColor" d="M3 18 C6 11 10 4 15 2 C18 1 20 4 18 7 C17 6 16 7 16 8 C16 11 17 15 18 18 C13 16 8 16 3 18Z"/></svg>"#;

/// Three hats hopping in turn, where dots would say "something is coming".
#[component]
pub fn HopHats() -> Element {
    rsx! {
        span { class: "dxf-hats", "aria-hidden": "true",
            for i in 0..3 {
                span { key: "{i}", dangerous_inner_html: HAT_SVG }
            }
        }
    }
}

/// The small mark peeking over a toadstool, above an empty state's words.
#[component]
pub fn PeekingGnome() -> Element {
    rsx! {
        span { class: "dxf-peek", "aria-hidden": "true",
            GromiMark { kind: Mark::Small, class: "dxf-peek-mark" }
            span { class: "dxf-peek-cap" }
        }
    }
}

// Generated by the Tailwind watcher dx starts, and committed: a plain
// `cargo build` has no dx to regenerate it.
const TAILWIND_CSS: &str = include_str!("../assets/tailwind.css");

/// Inlined, not `src`: a machine with no route to the internet must still be
/// able to show a share.
const LIVEKIT_JS: &str = include_str!("../assets/livekit-client.umd.js");

const LIVEKIT_E2EE_WORKER_JS: &str = include_str!("../assets/livekit-client.e2ee.worker.js");

/// Runs after the worker's own script so it can wrap the handler that script
/// installed. Keeps every CryptoKey inside the worker; see the file.
const E2EE_WORKER_SHIM_JS: &str = include_str!("../assets/e2ee-worker-shim.js");

const BASE_CSS: &str = "
/* Variable *names* are the styling interface, so new palette entries are added
   rather than renamed; `theme_vars()` overrides these inline on the app root. */
:root {
  --bg: #1C1220; --bg2: #2A1D2F;
  --panel-solid: #241828; --panel: #241828; --panel2: #2C1E31;
  --edge: #33243A; --edge-strong: #46334D;
  --border: #3A2A40; --border-strong: #55405C;
  --text: #FFF2DD; --text-muted: #BBA8B8; --text-dim: #A48FA2;
  --accent: #C4174E; --accent-soft: rgba(196,23,78,.16); --accent-strong: #F2809A;
  --up: #6FAE5E; --success: #6FAE5E;
  --violet: #C79BE8; --amber: #F2C14E; --warn: #F2C14E;
  --danger: #FF8A7D;
  --on-accent: #FFF2DD; --window: #120A14;
  --ease: cubic-bezier(0.4, 0.0, 0.2, 1);
  --safe-top: env(safe-area-inset-top, 0px);
  --safe-bottom: env(safe-area-inset-bottom, 0px);
  --safe-left: env(safe-area-inset-left, 0px);
  --safe-right: env(safe-area-inset-right, 0px);
}
html, body, #main { height: 100%; margin: 0; }
.dxf-workspace-mobile .dxf-workspace-header { display: grid; grid-template-columns: 24px minmax(0, 1fr) auto; gap: 4px; flex-shrink: 0; min-width: 0; }
.dxf-workspace-mobile .dxf-workspace-brand { grid-column: 1; grid-row: 1; }
.dxf-workspace-mobile .dxf-workspace-tools { grid-column: 3; grid-row: 1; margin-left: 0; gap: 0; }
.dxf-workspace-mobile .dxf-disconnect-label { display: none; }
.dxf-workspace-mobile .dxf-connection-controls { grid-column: 2; grid-row: 1; width: 100%; max-width: 100%; min-width: 0; flex-wrap: nowrap; }
.dxf-workspace-mobile .dxf-connection-controls > button:not(.dxf-server-disconnect):not(.dxf-encryption-badge) { flex: 1 1 0; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.dxf-encryption-icon { display: none; }
.dxf-route-mobile { display: none; }
.dxf-workspace-mobile .dxf-route-full { display: none; }
.dxf-workspace-mobile .dxf-route-mobile { display: inline; }
.dxf-workspace-mobile .dxf-encryption-badge { flex: 0 0 44px; padding: 0; }
.dxf-workspace-mobile .dxf-encryption-label { display: none; }
.dxf-workspace-mobile .dxf-encryption-icon { display: inline-block; width: 16px; height: 16px; vertical-align: middle; }
.dxf-workspace-mobile .dxf-encryption-icon svg { width: 100%; height: 100%; }
.dxf-workspace-mobile .dxf-server-disconnect { justify-content: center; flex: 0 0 44px; padding: 0; }
.dxf-workspace-mobile .dxf-workspace-header button { min-height: 44px; min-width: 44px; }
.dxf-activities-dialog { max-width: calc(100vw - 2rem); max-height: calc(100dvh - 2rem); overflow-y: auto; }

@media (max-width: 768px) {
  .dxf-touch-target,
  .dxf-mobile-nav button {
    min-height: 44px;
    min-width: 44px;
  }
}

.app-bg-layer { position: fixed; inset: 0; z-index: 0; background-size: cover; background-position: center; pointer-events: none; }
.app-shell { position: relative; z-index: 1; height: 100%; width: 100%; }
body {
  background: var(--bg);
  color: var(--text);
  font-family: 'Figtree', -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
}
.dxf-display { font-family: 'Fredoka', 'Figtree', sans-serif; letter-spacing: -0.005em; }
code, kbd, .dxf-mono, .font-mono { font-family: 'JetBrains Mono', ui-monospace, SFMono-Regular, Menlo, monospace; }
* { box-sizing: border-box; }
::-webkit-scrollbar { width: 10px; height: 10px; }
::-webkit-scrollbar-track { background: transparent; }
::-webkit-scrollbar-thumb { background: var(--border-strong); border-radius: 8px; transition: background 0.2s var(--ease); }
::-webkit-scrollbar-thumb:hover { background: color-mix(in srgb, var(--accent) 38%, transparent); }
button { cursor: pointer; }
button:disabled { cursor: not-allowed; }
.dxf-message-bookmark { display: inline-flex; align-items: center; justify-content: center; flex: 0 0 28px; width: 28px; height: 28px; padding: 0; line-height: 1; color: var(--text-muted); -webkit-app-region: no-drag; }
.dxf-message-bookmark span, .dxf-message-bookmark svg { display: block; width: 16px; height: 16px; pointer-events: none; }
.dxf-message-bookmark:hover, .dxf-message-bookmark[aria-pressed='true'] { color: var(--accent-strong); border-color: var(--accent); }
.dxf-message-bookmark[aria-pressed='true'] { background-color: var(--accent-soft); }
.dxf-message-bookmark[aria-pressed='true'] svg { fill: currentColor; }
.dxf-message-bookmark:disabled { opacity: .45; }
.dxf-message-bookmark:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
input::placeholder { color: var(--text-dim); }

/* The tick is a background image: WebKit draws ::before on an input, Firefox
   does not. Its ink is .dxf-cta's, so a checked box reads as that button. */
input:is([type='checkbox'], [type='radio']) {
  appearance: none; -webkit-appearance: none; flex-shrink: 0;
  width: 16px; height: 16px; margin: 0; border-radius: 5px; cursor: pointer;
  border: 1.5px solid var(--border-strong); background-color: var(--panel2);
  background-repeat: no-repeat; background-position: center; background-size: 100% 100%;
  vertical-align: middle;
}
input[type='radio'] { border-radius: 50%; }
input:is([type='checkbox'], [type='radio']):hover:not(:disabled) { border-color: var(--accent); }
input:is([type='checkbox'], [type='radio']):checked {
  border-color: var(--accent);
  animation: dxf-check-pop 0.16s var(--ease);
}
input[type='checkbox']:checked {
  background-image: url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Cpath d='M4 8.5l2.5 2.5L12 5.5' fill='none' stroke='%231a1206' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E\"),
                    linear-gradient(135deg, var(--accent-strong), var(--accent));
}
input[type='radio']:checked {
  background-image: radial-gradient(circle, var(--on-accent) 0 2.5px, transparent 3px),
                    linear-gradient(135deg, var(--accent-strong), var(--accent));
}
input:is([type='checkbox'], [type='radio']):focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
input:is([type='checkbox'], [type='radio']):disabled { opacity: 0.45; cursor: not-allowed; }
@keyframes dxf-check-pop { from { transform: scale(0.82); } }
@media (prefers-reduced-motion: reduce) { input:is([type='checkbox'], [type='radio']):checked { animation: none; } }

/* An open list is drawn by the system from color-scheme, not from our variables:
   without it Windows painted a white list under the theme's light text. */
:root { color-scheme: dark; }
select:not([multiple]) {
  --dxf-chevron: var(--text-muted);
  appearance: none; -webkit-appearance: none;
  padding-right: 28px; text-overflow: ellipsis; cursor: pointer;
  background-image:
    linear-gradient(45deg, transparent 50%, var(--dxf-chevron) 50%),
    linear-gradient(135deg, var(--dxf-chevron) 50%, transparent 50%);
  background-position: calc(100% - 15px) 50%, calc(100% - 10px) 50%;
  background-size: 5px 5px; background-repeat: no-repeat;
}
select:not([multiple]):hover:not(:disabled) {
  --dxf-chevron: var(--accent);
  border-color: color-mix(in srgb, var(--accent) 45%, var(--border-strong));
}
select:not([multiple]):focus { --dxf-chevron: var(--accent); border-color: var(--accent); }
select:not([multiple]):focus-visible { box-shadow: 0 0 0 3px var(--accent-soft); }
select:disabled { opacity: 0.55; cursor: not-allowed; }
option, optgroup { background-color: var(--panel-solid); color: var(--text); }
option:disabled { color: var(--text-dim); }

/* WebKit keeps the system menu; Chromium (WebView2) lets us draw the list. Touch
   screens keep the platform's own picker. */
@supports (appearance: base-select) {
  @media (pointer: fine) {
    select:not([multiple]), ::picker(select) { appearance: base-select; }
    select:not([multiple])::picker-icon { display: none; }
    ::picker(select) {
      margin-block: 4px; padding: 4px; max-height: min(320px, 60vh); overflow-y: auto;
      background-color: var(--panel-solid); color: var(--text);
      border: 1px solid var(--border-strong); border-radius: 10px;
      box-shadow: 0 14px 34px -10px rgba(0, 0, 0, 0.6);
    }
    select:not([multiple]) option {
      display: flex; align-items: center; gap: 8px;
      padding: 6px 10px; border-radius: 6px; cursor: pointer;
      background-color: transparent; font-weight: 400;
    }
    select:not([multiple]) option:is(:hover, :focus-visible):not(:disabled) {
      background-color: var(--accent-soft); outline: none;
    }
    select:not([multiple]) option:checked { color: var(--accent-strong); font-weight: 600; }
    select:not([multiple]) option::checkmark { color: var(--accent-strong); }
  }
}

/* Size lives here, unlayered, so it beats a call site's padding and font
   utilities: a form cannot drift back to a look of its own. */
.dxf-cta, .dxf-btn-quiet, .dxf-btn-danger {
  display: inline-flex; align-items: center; justify-content: center; gap: 6px;
  min-height: 34px; padding: 0 16px; border-radius: 9px; border: 1px solid transparent;
  font-size: 13px; font-weight: 600; line-height: 1.15; letter-spacing: 0.01em;
  text-transform: none; white-space: nowrap; cursor: pointer; user-select: none;
  transition: filter .15s var(--ease), box-shadow .15s var(--ease), background-color .15s var(--ease),
              border-color .15s var(--ease), color .15s var(--ease), transform .1s var(--ease);
}
.dxf-btn-sm { min-height: 28px; padding: 0 12px; border-radius: 7px; font-size: 12px; }
.dxf-btn-lg { min-height: 44px; padding: 0 20px; border-radius: 12px; font-size: 15px; }
:is(.dxf-cta, .dxf-btn-quiet, .dxf-btn-danger):focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
:is(.dxf-cta, .dxf-btn-quiet, .dxf-btn-danger):active:not(:disabled) { transform: translateY(1px); }
:is(.dxf-cta, .dxf-btn-quiet, .dxf-btn-danger):disabled { cursor: not-allowed; }
@media (prefers-reduced-motion: reduce) { :is(.dxf-cta, .dxf-btn-quiet, .dxf-btn-danger):active:not(:disabled) { transform: none; } }
.dxf-cta {
  background-image: linear-gradient(100deg, var(--accent-strong), var(--accent));
  color: var(--on-accent); font-weight: 700;
  box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 35%, transparent),
              0 4px 16px -4px color-mix(in srgb, var(--accent) 60%, transparent);
}
.dxf-cta:hover:not(:disabled) {
  filter: brightness(1.08);
  box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 60%, transparent),
              0 6px 24px -4px color-mix(in srgb, var(--accent) 85%, transparent);
}
/* Not `opacity`: a faded gradient still reads as the live button. Off gets its
   own surface, so the eye stops offering it. */
.dxf-cta:disabled {
  background-image: none; background-color: var(--panel2); box-shadow: none;
  border-color: var(--border); color: var(--text-dim); font-weight: 600;
}
.dxf-btn-quiet { background-color: transparent; border-color: var(--border-strong); color: var(--text-muted); }
.dxf-btn-quiet[aria-pressed='true'] { background-color: var(--accent-soft); border-color: var(--accent); color: var(--text); }
.dxf-btn-quiet:hover:not(:disabled) {
  background-color: var(--panel2); color: var(--text);
  border-color: color-mix(in srgb, var(--accent) 45%, var(--border-strong));
}
.dxf-btn-danger {
  background-color: color-mix(in srgb, var(--danger) 14%, transparent);
  border-color: color-mix(in srgb, var(--danger) 55%, transparent); color: var(--danger);
}
.dxf-btn-danger:hover:not(:disabled) {
  background-color: var(--danger); border-color: var(--danger); color: #fff;
  box-shadow: 0 4px 16px -4px color-mix(in srgb, var(--danger) 70%, transparent);
}
:is(.dxf-btn-quiet, .dxf-btn-danger):disabled { opacity: 0.5; }
.dxf-wordmark { color: var(--text); }

.dxf-fold > summary { list-style: none; }
.dxf-fold > summary::-webkit-details-marker { display: none; }
.dxf-fold > summary::before { content: '▸'; margin-right: 7px; }
.dxf-fold[open] > summary::before { content: '▾'; }

.app-bg-pattern { position: fixed; inset: 0; z-index: 0; pointer-events: none; }
.dxf-theme-grid { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 8px; margin-bottom: 16px; }
.dxf-theme-tile { display: flex; flex-direction: column; align-items: stretch; gap: 5px; min-width: 0; }
.dxf-theme-swatch { display: block; width: 100%; height: 44px; border-radius: 8px; }
.dxf-theme-name { min-height: 26px; font-size: 10px; line-height: 1.3; color: var(--text-muted); overflow-wrap: anywhere; }
.app-bg-grid {
  background-color: var(--bg);
  background-image: linear-gradient(var(--edge) 1px, transparent 1px),
                    linear-gradient(90deg, var(--edge) 1px, transparent 1px);
  background-size: 28px 28px;
}
.app-bg-dots {
  background-color: var(--bg);
  background-image: radial-gradient(var(--edge) 1.4px, transparent 1.4px);
  background-size: 22px 22px;
}
.app-bg-aurora {
  background:
    radial-gradient(circle at 25% 30%, color-mix(in srgb, var(--accent) 22%, transparent), transparent 50%),
    radial-gradient(circle at 75% 70%, color-mix(in srgb, var(--violet) 18%, transparent), transparent 50%),
    var(--bg);
}
.app-bg-mesh {
  background-color: var(--bg);
  background-image:
    radial-gradient(circle at 20% 20%, var(--accent-soft), transparent 45%),
    radial-gradient(circle at 85% 80%, color-mix(in srgb, var(--violet) 10%, transparent), transparent 45%);
}
.app-bg-sunset {
  background:
    linear-gradient(160deg, color-mix(in srgb, var(--accent) 12%, var(--bg)), var(--bg) 60%),
    radial-gradient(circle at 70% 15%, color-mix(in srgb, var(--accent) 26%, transparent), transparent 45%);
}

/* `transform` is deliberately absent: drags are driven by transform through
   document::eval, and interpolating it would fight the pointer. */
button, a, input, textarea, select, summary, [role='button'] {
  transition: color 0.15s var(--ease),
              background-color 0.15s var(--ease),
              border-color 0.18s var(--ease),
              opacity 0.15s var(--ease);
}
button:active:not(:disabled) { transform: scale(0.985); }

.panel-hover {
  transition: border-color 0.2s var(--ease), background-color 0.2s var(--ease),
              box-shadow 0.25s var(--ease);
}
.panel-hover:hover {
  border-color: var(--border-strong);
  box-shadow: 0 0 10px -1px rgba(224, 160, 106, 0.16);
}

@keyframes dxf-fade-in {
  from { opacity: 0; transform: translateY(4px); }
  to   { opacity: 1; transform: translateY(0); }
}
.fade-in { animation: dxf-fade-in 0.18s var(--ease) both; }
.dxf-fade { animation: dxf-fade-in 0.2s var(--ease) both; }
/* A wait shorter than this needs no word: most pictures arrive before it shows. */
.dxf-late { animation: dxf-fade-in 0.2s var(--ease) 2s both; }

/* Held back a beat so a page that arrives at once never flashes placeholder rows. */
.dxf-skeleton { display: flex; flex-direction: column; justify-content: flex-end; gap: 18px; min-height: 100%; animation: dxf-fade-in 0.2s var(--ease) 0.15s both; }
.dxf-skeleton-row { display: flex; gap: 12px; }
.dxf-skeleton-bar { background-color: var(--border-strong); border-radius: 6px; animation: dxf-skeleton-pulse 1.4s ease-in-out infinite; }
.dxf-skeleton-avatar { width: 36px; height: 36px; border-radius: 50%; flex-shrink: 0; }
.dxf-skeleton-lines { flex: 1; display: flex; flex-direction: column; gap: 8px; padding-top: 4px; }
.dxf-skeleton-line { height: 10px; }
@keyframes dxf-skeleton-pulse { 0%, 100% { opacity: 0.45; } 50% { opacity: 0.9; } }
/* A sweep, not a pulse: the box keeps its text legible, and starts off-edge so a quick load never flashes. */
.dxf-image-skeleton {
  background-image: linear-gradient(100deg, transparent 35%, color-mix(in srgb, var(--text) 9%, transparent) 50%, transparent 65%);
  background-size: 250% 100%;
  background-repeat: no-repeat;
  animation: dxf-image-sweep 1.6s ease-in-out 0.15s infinite backwards;
}
@keyframes dxf-image-sweep { from { background-position: 130% 0; } to { background-position: -30% 0; } }
@media (prefers-reduced-motion: reduce) { .dxf-skeleton, .dxf-skeleton-bar, .dxf-image-skeleton { animation: none; } .dxf-image-skeleton { background-image: none; } }

.dx-spinner { width: 12px; height: 12px; border-radius: 50%; border: 2px solid rgba(255,255,255,0.12); border-top-color: var(--accent); display: inline-block; margin-right: 8px; animation: dxf-spin 1s linear infinite; }
@keyframes dxf-spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }

/* Message arrival — a quick fade + slide-up as each new row mounts.

   `backwards`, not `both`, on purpose: `forwards` would leave the final
   `transform: translateY(0)` applied for the row's whole life, and a transform
   makes an element a stacking context *and* the containing block for any
   `position: fixed` descendant. That trapped the message hover-menu's z-index
   inside its own row (so the next row painted over the menu and swallowed the
   clicks) and would reduce a `fixed inset-0` dismiss layer to covering one row.
   The `to` state is identical to the row's unanimated style, so dropping it
   after the run is visually a no-op. */
@keyframes dxf-msg-in {
  from { opacity: 0; transform: translateY(5px); }
  to   { opacity: 1; transform: translateY(0); }
}
.dxf-msg-in { animation: dxf-msg-in 0.16s var(--ease) backwards; }

@keyframes dxf-pop {
  0%   { transform: scale(0.6); opacity: 0; }
  60%  { transform: scale(1.12); }
  100% { transform: scale(1); opacity: 1; }
}
.dxf-pop { animation: dxf-pop 0.18s var(--ease) both; }

@keyframes dxf-modal-in {
  0%   { opacity: 0; transform: scale(0.92) translateY(6px); }
  60%  { opacity: 1; transform: scale(1.02) translateY(0); }
  /* `none`, not scale(1): a transform left by `both` makes the dialog the box
     every `fixed` overlay inside it (the crop editor) is placed in. */
  100% { transform: none; }
}
.dxf-modal-in { animation: dxf-modal-in 0.22s cubic-bezier(0.34, 1.56, 0.64, 1) both; transform-origin: center; }
@keyframes dxf-backdrop-in { from { opacity: 0; } to { opacity: 1; } }
.dxf-backdrop-in { animation: dxf-backdrop-in 0.15s var(--ease) both; }

@keyframes dxf-pop-in { from { opacity: 0; transform: scale(0.96); } to { opacity: 1; transform: scale(1); } }
.dxf-pop-in { animation: dxf-pop-in 0.12s var(--ease) both; }
/* Opens at the pointer; near a window edge (a rail docked right) it moves back
   in by its own overflow, at most to the pointer's other side. */
.dxf-ctx-menu {
  position: absolute; left: var(--mx); top: var(--my);
  translate: max(-100%, min(0px, calc(100vw - var(--mx) - 100% - 8px)))
             max(-100%, min(0px, calc(100vh - var(--my) - 100% - 8px)));
}
/* Hover help for icon buttons, drawn here because `title` waits a second and looks like the OS.
   Opens below and leftward so it stays inside the chat panel; `data-tip-side=top` for the composer. */
[data-tip]::after {
  content: attr(data-tip); position: absolute; right: 0; top: calc(100% + 6px); z-index: 50;
  pointer-events: none; white-space: nowrap; max-width: 16rem; overflow: hidden; text-overflow: ellipsis;
  padding: 4px 8px; border-radius: 6px; font-size: 11px; font-weight: 400; line-height: 1.3;
  letter-spacing: normal; text-transform: none; background-color: var(--panel-solid); color: var(--text);
  border: 1px solid var(--border-strong); box-shadow: 0 6px 18px rgba(0,0,0,.45);
  opacity: 0; transition: opacity 0.12s var(--ease);
}
[data-tip]:hover::after, [data-tip]:focus-visible::after { opacity: 1; transition-delay: 0.35s; }
[data-tip-side=top]::after { top: auto; bottom: calc(100% + 6px); }
/* A control only the operator or the guild owner is shown. The badge's own tip is the only
   way to learn why, so a click on it stays on the badge. */
.dxf-only { position: relative; }
.dxf-only-badge {
  position: absolute; top: 3px; right: 3px; z-index: 1; width: 12px; height: 12px;
  display: flex; align-items: center; justify-content: center;
  color: var(--amber); opacity: .75; cursor: help; transition: opacity .15s var(--ease);
}
.dxf-only-badge:hover { opacity: 1; }
.dxf-only-badge svg { width: 10px; height: 10px; }
.dxf-only-badge::after { font-size: 10px; padding: 3px 6px; }
.dxf-only-corner {
  top: -5px; right: -5px; width: 14px; height: 14px; border-radius: 50%; opacity: 1;
  background-color: var(--panel-solid); border: 1px solid var(--border-strong);
}
/* A list of names, not a label: anchored at the left edge, wrapping instead of cut short. */
[data-tip-wrap]::after { left: 0; right: auto; white-space: normal; width: max-content; }
/* Sized up front, like the emoji picker: results arriving must not resize it. */
.dxf-gif-popover { width: min(26rem, calc(100vw - 2rem)); height: min(28rem, 60vh); }
.dxf-gif-scroll { flex: 1 1 auto; min-height: 0; overflow-y: auto; overscroll-behavior: contain; }
.dxf-gif-grid { columns: 2; column-gap: 4px; }
.dxf-gif-cell { display: block; width: 100%; margin-bottom: 4px; break-inside: avoid; background-color: var(--panel2); }
.dxf-gif-cell img { display: block; width: 100%; height: 100%; object-fit: cover; }
/* A fixed height, so a GIF loading after the chat is measured never moves it. */
.dxf-gif-embed { display: block; height: 200px; max-width: 100%; object-fit: contain; object-position: left center; }
/* Stops 2px short of the avatar below, which the message row and avatar each push down 2px. */
.dxf-reply-gutter { position: relative; align-self: stretch; }
.dxf-reply-spine { position: absolute; left: 17px; right: -10px; top: 50%; bottom: -2px; border-left: 2px solid var(--border-strong); border-top: 2px solid var(--border-strong); border-top-left-radius: 6px; pointer-events: none; }
.dxf-reply-quote { color: var(--text-muted); }
.dxf-reply-quote:hover .dxf-reply-excerpt { color: var(--text); }
.dxf-emoji-popover { display: flex; flex-direction: column; }
/* Fixed in both axes: a search narrows the list, not the dialog. */
.dxf-emoji-body { display: flex; gap: 6px; min-height: 0; height: min(22rem, 50vh); }
.dxf-emoji-rail { display: flex; flex-direction: column; gap: 2px; flex-shrink: 0; padding-right: 6px; border-right: 1px solid var(--border); overflow-y: auto; scrollbar-width: none; }
.dxf-emoji-rail::-webkit-scrollbar { display: none; }
.dxf-emoji-rail-btn { width: 28px; height: 28px; flex-shrink: 0; display: flex; align-items: center; justify-content: center; border-radius: 6px; font-size: 18px; line-height: 1; color: var(--text-muted); opacity: 0.55; filter: grayscale(1); transition: opacity 120ms, filter 120ms, background-color 120ms; }
.dxf-emoji-rail-btn:hover, .dxf-emoji-rail-btn[data-active] { opacity: 1; filter: none; background-color: color-mix(in srgb, var(--text) 8%, transparent); }
.dxf-emoji-rail-btn[data-active] { color: var(--accent-strong); }
.dxf-emoji-rail-btn img { width: 20px; height: 20px; object-fit: contain; }
.dxf-emoji-rail-icon { display: block; width: 16px; height: 16px; }
.dxf-emoji-rail-icon svg { width: 100%; height: 100%; }
/* Positioned so a section's offsetTop is measured from it: the rail jumps by setting scrollTop. */
.dxf-emoji-scroll { position: relative; flex: 1 1 auto; min-width: 0; min-height: 0; overflow-y: auto; overscroll-behavior: contain; scrollbar-gutter: stable; }
/* An offscreen group is neither laid out nor drawn; the colour glyphs were most of a cold open. */
.dxf-emoji-deferred { content-visibility: auto; contain-intrinsic-size: auto 334px auto var(--dxf-emoji-h); }
.dxf-emoji-cols { grid-template-columns: repeat(8, 40px); }
.dxf-emoji-heading { position: sticky; top: 0; z-index: 1; padding: 0 4px 4px; background-color: var(--panel-solid); color: var(--text-dim); font-size: 9px; text-transform: uppercase; letter-spacing: 0.05em; }
.dxf-emoji-cell { width: 40px; height: 40px; font-size: 28px; line-height: 1; }
.dxf-emoji-cell img { max-width: 32px; max-height: 32px; object-fit: contain; }

.dxf-composer { white-space: pre-wrap; overflow-wrap: anywhere; max-height: 10rem; overflow-x: hidden; overflow-y: auto; scrollbar-width: none; outline: none; cursor: text; }
.dxf-composer::-webkit-scrollbar { display: none; }
.dxf-composer:empty::before { content: attr(data-placeholder); color: var(--text-dim); pointer-events: none; }
.dxf-composer img { height: 1.5em; width: auto; display: inline-block; vertical-align: -0.4em; margin: 0 1px; }

.dxf-file-card { display: flex; align-items: center; flex-wrap: wrap; gap: 12px; width: min(100%, 28rem); box-sizing: border-box; margin-top: 8px; padding: 12px; border: 1px solid var(--border); border-radius: 12px; background-color: var(--panel2); }
.dxf-file-card:focus-within { border-color: var(--accent); }
.dxf-file-type { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; width: 44px; height: 52px; flex-shrink: 0; border-radius: 8px; background-color: var(--accent-soft); color: var(--accent-strong); }
.dxf-file-type svg { display: block; width: 22px; height: 22px; }
.dxf-badge svg { display: block; width: 100%; height: 100%; }
.dxf-spoiler { background-color: var(--text-dim); border-radius: 3px; cursor: pointer; user-select: none; -webkit-user-select: none; }
.dxf-spoiler > span { visibility: hidden; }
.dxf-spoiler-shown { background-color: color-mix(in srgb, var(--text-dim) 22%, transparent); cursor: auto; user-select: auto; -webkit-user-select: auto; }
.dxf-spoiler-shown > span { visibility: visible; }
.dxf-view-once { margin-top: 4px; display: inline-flex; align-items: center; gap: 12px; padding: 8px 12px; border-radius: 8px; border: 1px solid var(--border); background-color: var(--panel2); color: var(--text-muted); font-size: 12px; }
.dxf-view-once button { color: var(--accent-strong); }
.dxf-view-once-open { color: var(--accent-strong); border-color: var(--accent); cursor: pointer; }
.dxf-view-once-open:disabled { color: var(--text-muted); border-color: var(--border); cursor: default; }
.dxf-view-once-toggle { font-size: 10px; text-transform: uppercase; letter-spacing: 0.05em; padding: 3px 8px; border-radius: 999px; border: 1px solid var(--border); color: var(--text-dim); }
.dxf-view-once-on { color: var(--accent-strong); border-color: var(--accent); background-color: var(--accent-soft); }
.dxf-format-bar { display: flex; gap: 4px; margin-bottom: 6px; }
.dxf-format-bar button { min-width: 28px; height: 26px; padding: 0 8px; border-radius: 6px; border: 1px solid var(--border); background-color: var(--panel2); color: var(--text-muted); font-size: 12px; line-height: 1; }
.dxf-format-bar button:hover { color: var(--accent-strong); border-color: var(--accent); }
.dxf-platform-mobile .dxf-format-bar button { min-width: 40px; height: 36px; font-size: 14px; }
.dxf-md { white-space: normal; }
.dxf-md > :first-child { margin-top: 0; }
.dxf-md p { margin: 0.15em 0; }
.dxf-md h1 { font-size: 1.4em; font-weight: 700; line-height: 1.25; margin: 0.4em 0 0.15em; }
.dxf-md h2 { font-size: 1.2em; font-weight: 700; line-height: 1.3; margin: 0.35em 0 0.1em; }
.dxf-md h3 { font-size: 1.05em; font-weight: 700; margin: 0.3em 0 0.1em; }
.dxf-md ul { list-style: disc; padding-left: 1.4em; margin: 0.15em 0; }
.dxf-md ol { list-style: decimal; padding-left: 1.6em; margin: 0.15em 0; }
.dxf-md blockquote { border-left: 3px solid var(--border-strong); padding-left: 0.6em; margin: 0.2em 0; color: var(--text-muted); }
.dxf-md code { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 0.9em; background-color: var(--panel2); border-radius: 4px; padding: 0.05em 0.3em; }
.dxf-md pre { background-color: var(--panel2); border: 1px solid var(--border); border-radius: 6px; padding: 0.5em 0.7em; margin: 0.25em 0; overflow-x: auto; }
.dxf-md pre code { background-color: transparent; padding: 0; white-space: pre; }
.dxf-md hr { border: 0; border-top: 1px solid var(--border); margin: 0.5em 0; }
.dxf-file-type > span:last-child { font-size: 9px; font-weight: 700; letter-spacing: 0.04em; }
.dxf-file-info { flex: 1 1 110px; min-width: 0; }
.dxf-file-name { color: var(--text); font-size: 13px; font-weight: 600; line-height: 1.4; overflow-wrap: anywhere; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; overflow: hidden; }
.dxf-file-meta { display: flex; flex-wrap: wrap; gap: 4px 10px; margin-top: 4px; color: var(--text-dim); font-size: 11px; }
.dxf-file-download { display: inline-flex; align-items: center; justify-content: center; gap: 6px; flex-shrink: 0; margin-left: auto; padding: 8px 10px; border: 1px solid var(--border-strong); border-radius: 8px; color: var(--text-muted); background-color: var(--panel); font-size: 11px; font-weight: 600; }
.dxf-file-download svg { display: block; }
.dxf-file-download:hover:not(:disabled) { border-color: var(--accent); color: var(--accent-strong); }
.dxf-file-download:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.dxf-file-download:disabled { opacity: 0.55; cursor: default; }
.dxf-file-card[data-expired=true] .dxf-file-type { color: var(--text-dim); background-color: var(--panel); }
.dxf-file-expired, .dxf-file-error { color: var(--danger); }
.dxf-file-error { flex-basis: 100%; margin: 0; font-size: 11px; overflow-wrap: anywhere; }

/* The connecting screen. Scanlines and a rolling band, because a dial that
   cannot report progress should at least look like it is doing something —
   there is no denominator here, only a wait. */
.dxf-crt {
  background-image: repeating-linear-gradient(
    to bottom,
    rgba(0,0,0,0.22) 0px, rgba(0,0,0,0.22) 1px,
    transparent 1px, transparent 3px);
  animation: dxf-crt-flicker 5.5s steps(1, end) infinite;
}
@keyframes dxf-crt-flicker {
  0%, 96%, 100% { opacity: 1; }
  97%           { opacity: 0.86; }
  98%           { opacity: 1; }
  99%           { opacity: 0.92; }
}
@keyframes dxf-crt-roll {
  from { transform: translateY(-30vh); }
  to   { transform: translateY(130vh); }
}
.dxf-crt-roll {
  height: 22vh;
  background: linear-gradient(to bottom, transparent,
    color-mix(in srgb, var(--accent) 9%, transparent), transparent);
  animation: dxf-crt-roll 3.6s linear infinite;
}
@keyframes dxf-connect-bob {
  0%, 100% { transform: translateY(0) scale(1); }
  50%      { transform: translateY(-14px) scale(1.04); }
}
.dxf-connect-bob { animation: dxf-connect-bob 1.5s var(--ease) infinite; }
@keyframes dxf-ellipsis { 0% { opacity: 0.25; } 50% { opacity: 1; } 100% { opacity: 0.25; } }
.dxf-ellipsis > span { animation: dxf-ellipsis 1.2s var(--ease) infinite; }
.dxf-ellipsis > span:nth-child(2) { animation-delay: 0.15s; }
.dxf-ellipsis > span:nth-child(3) { animation-delay: 0.3s; }

/* The rail reads its own shape: wider than tall, it is a row. Doubled
   selectors outrank the column utilities written on the same elements. */
.dxf-guilds-frame { container-type: size; }
/* Over the rail while rearranging; only its buttons take the pointer. */
.dxf-rail-dock { pointer-events: none; }
.dxf-rail-dock-buttons { pointer-events: auto; }
@container (orientation: landscape) {
  .dxf-guilds-panel.dxf-guilds-panel { flex-direction: row; }
  .dxf-guilds-panel .dxf-guilds-grip {
    height: auto; width: 1.75rem; border-bottom-width: 0;
    border-right: 1px solid var(--border);
  }
  .dxf-guilds-panel .dxf-guilds-list {
    flex-direction: row; overflow-x: auto; overflow-y: hidden; padding: 0 12px;
  }
  .dxf-guilds-panel .dxf-guilds-list > * { flex-shrink: 0; }
  .dxf-guilds-panel .dxf-rail-section { width: auto; flex-direction: row; }
  .dxf-guilds-panel .dxf-rail-sep { width: 1px; height: 1.5rem; margin: 0 4px; }
  .dxf-guilds-panel .dxf-server-header { width: 6rem; }
  .dxf-rail-dock .dxf-rail-dock-buttons { flex-direction: row; }
}

/* A popover in the top layer, placed beside its tile by `shell::show_tip`: inside the
   rail's grid panel any tip is clipped by its scroll or covered by the next panel. */
.dxf-tip {
  position: fixed; inset: auto; margin: 0; transform: translateY(-50%);
  z-index: 40; pointer-events: none; white-space: nowrap; max-width: 15rem; overflow: hidden;
  text-overflow: ellipsis; padding: 4px 8px; border-radius: 6px; font-size: 11px;
  background: var(--panel-solid); color: var(--text);
  border: 1px solid var(--border-strong); box-shadow: 0 6px 18px rgba(0,0,0,.45);
}
.dxf-pending { animation: dxf-ellipsis 1.2s var(--ease) infinite; }

/* The update bar with no denominator: a silent installer reports nothing, so
   this says the process is alive, not how far along it is. */
@keyframes dxf-bar-slide { from { transform: translateX(-100%); } to { transform: translateX(400%); } }
.dxf-bar-slide { animation: dxf-bar-slide 1.1s cubic-bezier(0.4, 0, 0.2, 1) infinite; }

/* The dot sets `color` to its status colour so the currentColor ring matches. */
@keyframes dxf-dot-pulse {
  0%   { box-shadow: 0 0 0 0 currentColor; }
  70%  { box-shadow: 0 0 0 4px transparent; }
  100% { box-shadow: 0 0 0 0 transparent; }
}
.dxf-dot-pulse { animation: dxf-dot-pulse 2.4s var(--ease) infinite; }

/* macOS fullsize content view leaves no titlebar to grab. Controls inside a
   drag region must opt out with .dxf-no-drag or they stop being clickable. */
.dxf-drag-region { -webkit-app-region: drag; user-select: none; }
.dxf-no-drag { -webkit-app-region: no-drag; }

.dxf-speaking-hat {
  position: absolute; left: 5px; top: -9px; width: 12px; height: 12px;
  color: var(--accent); pointer-events: none; transform: rotate(-12deg);
  animation: dxf-hat-bob 0.9s var(--ease) infinite alternate;
}
.dxf-speaking-hat svg, .dxf-hats svg { display: block; width: 100%; height: 100%; }
@keyframes dxf-hat-bob {
  from { transform: translateY(0) rotate(-12deg); }
  to   { transform: translateY(-2px) rotate(-6deg); }
}
.dxf-hats { display: inline-flex; align-items: flex-end; gap: 2px; margin-right: 6px; vertical-align: -1px; }
.dxf-hats > span { width: 10px; height: 10px; animation: dxf-hat-hop 1.2s var(--ease) infinite; }
.dxf-hats > span:nth-child(1) { color: var(--accent); }
.dxf-hats > span:nth-child(2) { color: color-mix(in srgb, var(--accent) 62%, var(--bg)); animation-delay: 0.15s; }
.dxf-hats > span:nth-child(3) { color: color-mix(in srgb, var(--accent) 38%, var(--bg)); animation-delay: 0.3s; }
@keyframes dxf-hat-hop {
  0%, 60%, 100% { transform: translateY(0); }
  30%           { transform: translateY(-4px); }
}
.dxf-peek { position: relative; display: block; width: 120px; height: 104px; margin: 0 auto 14px; }
.dxf-peek-mark { position: absolute; left: 24px; top: 0; width: 66px; height: 78px; }
.dxf-peek-cap {
  position: absolute; left: 0; bottom: 0; width: 120px; height: 42px;
  border-radius: 60px 60px 10px 10px; background-color: var(--warn);
  background-image: radial-gradient(circle, var(--on-accent) 0 4.5px, transparent 5px),
                    radial-gradient(circle, var(--on-accent) 0 6px, transparent 6.5px);
  background-size: 12px 12px, 14px 14px; background-repeat: no-repeat;
  background-position: 26px 21px, 76px 10px;
}
@media (prefers-reduced-motion: reduce) {
  .dxf-speaking-hat, .dxf-hats > span { animation: none; }
}
.dxf-mark { display: inline-flex; flex-shrink: 0; }
.dxf-mark > span { display: contents; }
.dxf-mark svg { display: block; width: 100%; height: 100%; }
.dxf-mark .dxf-mark-light, .dxf-light .dxf-mark .dxf-mark-dark { display: none; }
.dxf-light .dxf-mark .dxf-mark-light { display: contents; }
";

pub use crate::themes::{THEMES, theme_vars};

pub fn accent_vars(accent: &str) -> String {
    let ink = crate::themes::ink_on(accent)
        .map(|ink| format!(" --on-accent: {ink};"))
        .unwrap_or_default();
    format!(
        "--accent: {accent}; --accent-strong: {accent}; \
         --accent-soft: color-mix(in srgb, {accent} 14%, transparent);{ink}"
    )
}

const FONT_FIGTREE: Asset = asset!("/assets/fonts/figtree.woff2");
const FONT_FREDOKA: Asset = asset!("/assets/fonts/fredoka.woff2");
const FONT_JETBRAINS_MONO: Asset = asset!("/assets/fonts/jetbrainsmono.woff2");

fn font_face_css() -> String {
    format!(
        "@font-face{{font-family:'Figtree';font-style:normal;font-weight:300 900;\
           font-display:swap;src:url({body}) format('woff2');}}\
         @font-face{{font-family:'Fredoka';font-style:normal;font-weight:300 700;\
           font-display:swap;src:url({display}) format('woff2');}}\
         @font-face{{font-family:'JetBrains Mono';font-style:normal;font-weight:400 700;\
           font-display:swap;src:url({jb}) format('woff2');}}",
        body = FONT_FIGTREE,
        display = FONT_FREDOKA,
        jb = FONT_JETBRAINS_MONO,
    )
}

pub(crate) fn desktop_config(language: crate::i18n::Language) -> crate::platform::Config {
    // Document styles are queued after DOM mutations; bootstrap CSS must precede the first frame.
    crate::platform::Config::new()
        .with_background_color((18, 17, 16, 255))
        .with_custom_head(format!(
            "<style>{TAILWIND_CSS}</style><style>{}</style><style>{BASE_CSS}</style>",
            font_face_css()
        ))
        .with_custom_index(desktop_index(language))
}

fn desktop_index(language: crate::i18n::Language) -> String {
    include_str!("../assets/desktop.html")
        .replace("__LANGUAGE__", language.tag())
        .replace(
            "<!-- STARTUP_LOGO -->",
            include_str!("../assets/brand/gromi-mark-on-dark.svg"),
        )
        .replace(
            "Loading Gromi…",
            &crate::i18n::translate(language, "Loading Gromi…", &[]),
        )
        .replace("/* STARTUP_SCRIPT */", include_str!("../assets/startup.js"))
}

/// The root keeps an opaque `--bg`; the shell above it does not.
///
/// The two layers exist for one reason: the pattern is painted on a fixed layer
/// *between* them, and `HomeView` and `WorkspaceView` both fill themselves with
/// `bg-[var(--bg)]`. Overriding `--bg` on the root — which is what the custom
/// image did — makes the pattern's own ground transparent too; overriding it on
/// the shell leaves the pattern something to sit on and takes the lid off it.
///
/// This is why every pattern did nothing at all before: the layer was drawn and
/// then painted over, every time.
fn shell_style(has_image: bool, pattern_class: &str) -> String {
    let mut out = String::new();
    if has_image || !pattern_class.is_empty() {
        out.push_str("--bg: transparent; --window: transparent;");
    }
    // Panels stay solid for a pattern and go translucent for a photograph. Both
    // let the ground through where the app paints `--bg`, the chat log
    // included — a background nobody can see behind the biggest surface in the
    // window is the bug this function exists to fix.
    if has_image {
        out.push_str("--panel: color-mix(in srgb, var(--panel-solid) 66%, transparent);");
    }
    out
}

fn background_pattern_class(pattern: &str) -> &'static str {
    match pattern {
        "grid" => "app-bg-pattern app-bg-grid",
        "dots" => "app-bg-pattern app-bg-dots",
        "aurora" => "app-bg-pattern app-bg-aurora",
        "mesh" => "app-bg-pattern app-bg-mesh",
        "sunset" => "app-bg-pattern app-bg-sunset",
        _ => "",
    }
}

#[cfg(target_os = "windows")]
fn window_close_behavior(
    tray_icon_available: bool,
    tray_quit_available: bool,
) -> crate::platform::WindowCloseBehaviour {
    use crate::platform::WindowCloseBehaviour;

    if tray_icon_available && tray_quit_available {
        WindowCloseBehaviour::WindowHides
    } else {
        WindowCloseBehaviour::WindowCloses
    }
}

#[component]
pub fn App() -> Element {
    let mut exit = use_signal(|| Exit::Staying);
    use_context_provider(|| QuitRequest(exit));
    let mut session = use_signal(|| None::<SessionParams>);
    let settings = use_signal(crate::settings::load_or_default);
    use_context_provider(|| settings);
    let locale =
        use_hook(move || Signal::new_in_scope(settings.peek().language.resolve(), ScopeId::ROOT));
    use_drop(move || locale.manually_drop());
    use_context_provider(|| crate::i18n::Locale(locale));
    let updates = crate::update::use_updates();
    let quit_window = crate::platform::use_window();
    // macOS keeps a closed app in the Dock, which is also how it comes back and quits.
    let close_hides = use_signal(|| cfg!(target_os = "macos"));
    let close_window = quit_window.clone();
    use_hook(move || {
        close_window.set_close_behavior(crate::platform::WindowCloseBehaviour::WindowHides)
    });
    let window_id = quit_window.window.id();
    let reopened = quit_window.clone();
    crate::platform::use_wry_event_handler(move |event, _| {
        use crate::platform::tao::event::{Event, WindowEvent};
        match event {
            Event::WindowEvent {
                window_id: id,
                event: WindowEvent::CloseRequested,
                ..
            } if *id == window_id && !*close_hides.peek() => {
                let quit = exit.peek().quit();
                exit.set(quit);
            }
            Event::Reopen { .. } => {
                reopened.set_visible(true);
                reopened.window.set_focus();
            }
            _ => {}
        }
    });
    use_effect(move || {
        let (phase, in_call) = {
            let current = updates.state.read();
            (current.phase.clone(), current.in_call)
        };
        let (next, act) = exit_step(exit(), session.read().is_some(), in_call, &phase);
        if next != *exit.peek() {
            exit.set(next);
        }
        match act {
            ExitAct::Wait => {}
            ExitAct::Install => updates.install_after_disconnect(),
            ExitAct::Close => {
                quit_window.set_close_behavior(crate::platform::WindowCloseBehaviour::WindowCloses);
                quit_window.close();
            }
        }
    });
    #[cfg(target_os = "windows")]
    {
        use crate::platform::{
            WindowCloseBehaviour,
            muda::{Menu, MenuItem},
            trayicon::TrayIconBuilder,
        };

        let tray_window = crate::platform::use_window();
        let tray_quit_available = TRAY_QUIT_AVAILABLE.load(std::sync::atomic::Ordering::SeqCst);
        use_future(move || {
            let receiver = TRAY_QUIT_RECEIVER
                .get()
                .and_then(|receiver| receiver.lock().ok())
                .and_then(|mut receiver| receiver.take());
            async move {
                if let Some(mut receiver) = receiver
                    && receiver.recv().await.is_some()
                {
                    let quit = exit.peek().quit();
                    exit.set(quit);
                }
            }
        });

        let tray_restore_window = tray_window.clone();
        use_future(move || {
            let receiver = TRAY_RESTORE_RECEIVER
                .get()
                .and_then(|receiver| receiver.lock().ok())
                .and_then(|mut receiver| receiver.take());
            let tray_window = tray_restore_window.clone();
            async move {
                if let Some(mut receiver) = receiver {
                    while let Some(()) = receiver.recv().await {
                        tray_window.set_close_behavior(WindowCloseBehaviour::WindowHides);
                        tray_window.set_visible(true);
                        tray_window.window.set_minimized(false);
                        tray_window.window.set_focus();
                    }
                }
            }
        });

        let tray_exit =
            use_hook(|| MenuItem::with_id("gromi-quit", crate::i18n::label("Exit"), true, None));
        let exit = tray_exit.clone();
        use_effect(move || tray_exit.set_text(crate::i18n::label("Exit")));
        let tray_icon = use_hook(move || {
            let menu = Menu::new();
            if let Err(error) = menu.append(&exit) {
                tracing::warn!("Could not create tray menu: {error}");
                return None;
            }

            let builder = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false);
            let icon = image::load_from_memory(include_bytes!("../assets/icon-1024.png"))
                .ok()
                .map(|image| {
                    let image = image
                        .resize(32, 32, image::imageops::FilterType::Lanczos3)
                        .to_rgba8();
                    let (width, height) = image.dimensions();
                    crate::platform::trayicon::Icon::from_rgba(image.into_raw(), width, height)
                });
            let builder = match icon {
                Some(Ok(icon)) => builder.with_icon(icon),
                Some(Err(error)) => {
                    tracing::warn!("Could not load tray icon: {error}");
                    builder
                }
                None => builder,
            };

            match builder.build() {
                Ok(icon) => Some(icon),
                Err(error) => {
                    tracing::warn!("Could not create tray icon: {error}");
                    None
                }
            }
        });

        use_effect(move || {
            let mut close_hides = close_hides;
            close_hides.set(
                window_close_behavior(tray_icon.is_some(), tray_quit_available)
                    == WindowCloseBehaviour::WindowHides,
            );
        });
    }

    let mut load_failure = None;
    let mut identity = use_signal(|| {
        let identity = Identity::load().unwrap_or_else(|error| {
            tracing::warn!(%error, "could not open the saved identity");
            load_failure = Some(error);
            None
        });
        // Bind the old shared cache before sign-in can select a different account.
        if let Some(identity) = &identity
            && let Err(error) = crate::profile::migrate_legacy(&identity.pubkey)
        {
            tracing::warn!(%error, "could not migrate the account profile");
        }
        identity
    });
    let mut load_failure = use_signal(|| load_failure);
    let mut update_dialog = use_signal(|| false);
    use_effect(move || {
        let request = *updates.open_request.read();
        if request > 0 && identity.peek().is_none() {
            update_dialog.set(true);
        }
    });
    let mut error = use_signal(|| None::<String>);
    let last_session = use_signal(|| session::load().ok().flatten());
    use_hook(move || {
        let Some(identity) = identity.peek().clone() else {
            return;
        };
        let saved = last_session.peek().clone();
        let Some(mode) = session::resume_at_start(saved, false) else {
            return;
        };
        session.set(Some(SessionParams { mode, identity }));
        spawn(async move {
            tokio::time::sleep(session::RESUME_SETTLE).await;
            if session.peek().is_some() {
                let _ = session::set_live(true);
            }
        });
    });

    let appearance = settings.read();
    let theme = appearance.theme.clone();
    let size_css = crate::ui_size::text_css(appearance.text_size_percent);
    let accent = appearance.accent.clone();
    let background = appearance.background.clone();
    let pattern = appearance.pattern.clone();
    let scrim = (appearance.background_dim.min(95) as f64) / 100.0;
    drop(appearance);
    let pattern_class = if background.is_some() {
        ""
    } else {
        background_pattern_class(&pattern)
    };

    let ground = if crate::themes::is_light(&theme) {
        "dxf-light"
    } else {
        ""
    };
    let mut root_style = theme_vars(&theme).to_string();
    if let Some(a) = &accent {
        root_style.push_str(&accent_vars(a));
    }
    let shell = shell_style(background.is_some(), pattern_class);

    rsx! {
        AppHead {}
        style { {include_str!("../assets/updates.css")} }
        style { "{size_css}" }

        div {
            class: "dxf-ui {ground} h-screen w-screen bg-[var(--bg)] text-[var(--text)] antialiased overflow-hidden",
            style: "{root_style}; display:flex; flex-direction:column;",
            if !pattern_class.is_empty() {
                div { class: "{pattern_class}" }
            }
            if let Some(img) = background {
                div { class: "app-bg-layer", style: "background-image: url('{img}');" }
                div { class: "app-bg-layer", style: "background: rgba(0,0,0,{scrim});" }
            }
            crate::update::UpdateBanner {}
            if identity.read().is_none() && update_dialog() {
                div { class: "fixed inset-0 z-[70] flex items-center justify-center bg-black/50 p-6",
                    onclick: move |_| update_dialog.set(false),
                    div { class: "dxf-update-dialog", role: "dialog", aria_modal: "true", aria_label: crate::i18n::text("Updates", &[]),
                        onclick: move |event: MouseEvent| event.stop_propagation(),
                        button { class: "dxf-update-dismiss", aria_label: crate::i18n::text("Close", &[]), onclick: move |_| update_dialog.set(false), "×" }
                        crate::update::UpdatePanel {}
                    }
                }
            }
            div { class: "app-shell", style: "{shell}; flex:1; min-height:0; height:auto;",
            match (identity.read().clone(), session.read().clone()) {
                (None, _) => rsx! {
                    div { class: "flex flex-col h-full",
                        if cfg!(target_os = "windows") {
                            crate::features::shell::TitleBar {}
                        }
                        div { class: "flex-1 min-h-0",
                            IdentitySetupView {
                                notice: load_failure(),
                                on_done: move |new_id: Identity| {
                                    load_failure.set(None);
                                    identity.set(Some(new_id));
                                },
                            }
                        }
                    }
                },
                (Some(id), active_session) => rsx! {
                    for id in std::iter::once(id) {
                    AccountView {
                        key: "{id.pubkey}",
                        identity: id,
                        session: active_session.clone(),
                        error: error(),
                        last_session: last_session.read().clone(),
                        on_connect: move |params: SessionParams| {
                            error.set(None);
                            let _ = session::begin(&params.mode);
                            session.set(Some(params));
                        },
                        on_rename: move |new_name: String| {
                            let current = identity.peek().clone();
                            if let Some(mut renamed) = current {
                                renamed.set_display_name(crate::protocol::canonical_username(&new_name))?;
                                identity.set(Some(renamed));
                                error.set(None);
                                Ok(())
                            } else {
                                Err(crate::i18n::text("No account is signed in.", &[]))
                            }
                        },
                        on_sign_out: move |_| {
                            let _ = crate::identity::sign_out();
                            let _ = session::clear();
                            crate::left_off::clear();
                            session.set(None);
                            identity.set(None);
                            if *exit.peek() == Exit::Staying {
                                updates.check();
                            }
                        },
                        on_disconnect: move |reason: String| {
                            error.set(if reason.is_empty() { None } else { Some(reason) });
                            let _ = session::set_live(false);
                            session.set(None);
                            if *exit.peek() == Exit::Staying {
                                updates.check();
                            }
                        },
                    }
                    }
                },
            }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct QuitRequest(pub Signal<Exit>);

impl QuitRequest {
    /// Reads reactively: an effect that asks re-runs when the app starts going down.
    pub(crate) fn requested(&self) -> bool {
        (self.0)() != Exit::Staying
    }
}

/// Why the app is going down, if it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Exit {
    Staying,
    /// The window was closed, or the tray's Exit chosen.
    Quit,
    /// Leaving the session to install a downloaded update.
    Update,
}

impl Exit {
    fn quit(self) -> Exit {
        match self {
            Exit::Staying => Exit::Quit,
            going => going,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExitAct {
    Wait,
    Install,
    Close,
}

/// Where going down stands, and what to do next. Nothing acts while a session
/// is open: it is torn down first (trap 17), and an install also waits out calls.
fn exit_step(
    exit: Exit,
    session: bool,
    in_call: bool,
    phase: &crate::update::UpdatePhase,
) -> (Exit, ExitAct) {
    use crate::update::UpdatePhase as Phase;
    let exit = match (exit, phase) {
        (_, Phase::Leaving(_)) => Exit::Update,
        (Exit::Update, phase) if phase.prevents_close() => Exit::Update,
        // A failed install, or one handed to its own installer window, keeps the app.
        (Exit::Update, _) => Exit::Staying,
        (unchanged, _) => unchanged,
    };
    let act = match exit {
        Exit::Staying => ExitAct::Wait,
        _ if session => ExitAct::Wait,
        Exit::Quit => ExitAct::Close,
        Exit::Update if in_call || !matches!(phase, Phase::Leaving(_)) => ExitAct::Wait,
        Exit::Update => ExitAct::Install,
    };
    (exit, act)
}

pub(crate) fn session_key(p: &SessionParams) -> String {
    let mode = match &p.mode {
        SessionMode::Remote { server_url } => format!("remote:{server_url}"),
        SessionMode::SelfHost {
            allow_lan,
            manual_ip,
            rendezvous_url,
            publish_public,
            ..
        } => {
            format!(
                "selfhost:{allow_lan}:{}:{publish_public}:{manual_ip:?}",
                rendezvous_url.as_deref().unwrap_or("")
            )
        }
        SessionMode::ByCode {
            rendezvous_url,
            code,
            ..
        } => {
            format!("bycode:{rendezvous_url}:{code}")
        }
    };
    format!("{mode}|{}|{}", p.identity.display_name, p.identity.pubkey)
}

/// Lazily builds the idempotent initialization script for LiveKit and its E2EE worker.
pub fn livekit_bundle_js() -> &'static str {
    static BUNDLE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BUNDLE.get_or_init(|| {
        let worker_json = serde_json::to_string(&format!("{LIVEKIT_E2EE_WORKER_JS}\n{E2EE_WORKER_SHIM_JS}"))
            .unwrap_or_else(|_| "null".into());
        let mut out = String::with_capacity(LIVEKIT_JS.len() + worker_json.len() + 256);
        out.push_str("if (!window.LivekitClient && !window.LiveKitClient) {\n  const _lk_t0 = (typeof performance !== 'undefined' ? performance.now() : Date.now());\n  try {\n");
        out.push_str(LIVEKIT_JS);
        out.push_str("\n  } catch (e) {\n    console.error('[dxScreen] livekit bundle load error:', e);\n  }\n  window.__dxfLivekitLoadMs = (typeof performance !== 'undefined' ? performance.now() : Date.now()) - _lk_t0;\n}\nif (!window.__dxfE2eeWorkerSrc) {\n  window.__dxfE2eeWorkerSrc = ");
        out.push_str(&worker_json);
        out.push_str(";\n}\n");
        out
    })
}

#[component]
/// Prop-less so Dioxus memoizes it — re-evaluating it warns "Changing the
/// props of Style/Script is not supported".
pub(crate) fn AppHead() -> Element {
    crate::image_assets::use_image_assets();
    rsx! {
        document::Style { {include_str!("../assets/stream-viewer.css")} }
        document::Style { {include_str!("../assets/accent-palette.css")} }
        document::Style { {include_str!("../assets/guild-hub.css")} }
        document::Style { {include_str!("../assets/text-menu.css")} }
        document::Style { {include_str!("../assets/image-viewer.css")} }
        document::Style { {include_str!("../assets/voice-drag.css")} }
        document::Style { {include_str!("../assets/voice-invite.css")} }
        document::Style { {include_str!("../assets/soundboard.css")} }
        document::Style { {include_str!("../assets/home.css")} }
        crate::text_menu::TextMenu {}
        crate::i18n::LanguageDocument {}
        document::Script { {include_str!("../assets/backdrop-press.js")} }
        document::Script { {include_str!("../assets/steady-height.js")} }
        document::Script { {include_str!("../assets/gif-playback.js")} }
        document::Script { {include_str!("../assets/activity-clock.js")} }
        document::Script { {include_str!("../assets/stream-controls.js")} }
        if crate::sysvideo::supported() {
            document::Script { "window.__dxfNativeCapture = true;" }
        }
        document::Script { {crate::features::screenshare::SCREEN_JS} }
    }
}

#[cfg(test)]
mod tests {
    use super::openable;

    #[test]
    fn livekit_bundle_is_lazy_idempotent_and_contains_worker() {
        let bundle1 = super::livekit_bundle_js();
        let bundle2 = super::livekit_bundle_js();
        assert!(std::ptr::eq(bundle1, bundle2));
        assert!(bundle1.contains("if (!window.LivekitClient && !window.LiveKitClient)"));
        assert!(bundle1.contains("window.__dxfE2eeWorkerSrc ="));
        assert!(bundle1.contains("LivekitClient"));
    }

    #[test]
    fn startup_document_uses_the_selected_language_before_mounting() {
        use crate::i18n::Language;
        for (language, tag, loading) in [
            (Language::English, "en", "Loading Gromi…"),
            (Language::Spanish, "es", "Cargando Gromi…"),
            (Language::Portuguese, "pt-BR", "Carregando Gromi…"),
            (Language::ChineseSimplified, "zh-CN", "正在加载 Gromi…"),
            (Language::Japanese, "ja", "Gromi を読み込み中…"),
        ] {
            let html = super::desktop_index(language);
            assert!(html.contains(&format!("<html lang=\"{tag}\">")));
            assert!(html.contains(&format!("<span>{loading}</span>")));
            assert!(!html.contains("/* STARTUP_SCRIPT */"));
            assert!(!html.contains("<!-- STARTUP_LOGO -->"));
            assert!(html.contains("viewBox=\"14 6 256 276\""), "the full mark");
        }
    }

    #[cfg(target_os = "windows")]
    use super::window_close_behavior;

    #[cfg(target_os = "windows")]
    #[test]
    fn tray_close_behavior_hides_window_when_tray_support_is_ready() {
        let behavior = window_close_behavior(true, true);
        assert!(matches!(
            behavior,
            crate::platform::WindowCloseBehaviour::WindowHides
        ));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn tray_close_behavior_closes_window_when_tray_support_is_missing() {
        let behavior = window_close_behavior(false, true);
        assert!(matches!(
            behavior,
            crate::platform::WindowCloseBehaviour::WindowCloses
        ));
    }

    #[test]
    fn rejects_non_web_schemes() {
        assert!(openable("javascript:alert(1)").is_none());
        assert!(openable("file:///etc/passwd").is_none());
    }

    #[test]
    fn rejects_http_without_host() {
        assert!(openable("http://").is_none());
    }

    #[test]
    fn keeps_shell_metacharacters_as_url_text() {
        let url = openable("https://a.b/?x&calc").expect("a well-formed https URL");
        assert_eq!(url.host_str(), Some("a.b"));
        assert_eq!(url.query(), Some("x&calc"));
    }
}

#[cfg(test)]
mod exit_tests {
    use super::{Exit, ExitAct, exit_step};
    use crate::update::UpdatePhase as Phase;

    #[test]
    fn what_going_down_does_next() {
        use Exit::*;
        use ExitAct::*;
        let leaving = || Phase::Leaving("verified".into());
        let ready = || Phase::Ready("verified".into());
        // (exit, session, in_call, phase) -> (exit, act)
        let table = [
            (Staying, true, false, Phase::Offered, (Staying, Wait)),
            (Staying, false, false, ready(), (Staying, Wait)),
            (Quit, true, true, Phase::Offered, (Quit, Wait)),
            (Quit, false, true, Phase::Offered, (Quit, Close)),
            (Quit, false, false, Phase::Failed("x".into()), (Quit, Close)),
            (Staying, true, false, leaving(), (Update, Wait)),
            (Quit, true, false, leaving(), (Update, Wait)),
            (Staying, false, false, leaving(), (Update, Install)),
            (Update, false, true, leaving(), (Update, Wait)),
            (Update, false, false, leaving(), (Update, Install)),
            (Update, false, false, Phase::Installing, (Update, Wait)),
            (Update, false, false, Phase::Finished, (Update, Wait)),
            (
                Update,
                false,
                false,
                Phase::Failed("x".into()),
                (Staying, Wait),
            ),
            (Update, false, false, Phase::Opened, (Staying, Wait)),
            (Update, true, false, ready(), (Staying, Wait)),
            (Update, false, false, Phase::Offered, (Staying, Wait)),
        ];
        for (exit, session, in_call, phase, expected) in table {
            let label = format!("{exit:?} session={session} in_call={in_call} {phase:?}");
            let next = exit_step(exit, session, in_call, &phase);
            assert_eq!(next, expected, "{label}");
            // The effect re-runs on its own write; a second step must settle.
            assert_eq!(
                exit_step(next.0, session, in_call, &phase).0,
                next.0,
                "{label}"
            );
        }
    }

    #[test]
    fn a_quit_never_overrides_an_update_under_way() {
        assert_eq!(Exit::Staying.quit(), Exit::Quit);
        assert_eq!(Exit::Quit.quit(), Exit::Quit);
        assert_eq!(Exit::Update.quit(), Exit::Update);
    }
}

#[cfg(test)]
mod background_tests {
    use super::{background_pattern_class, shell_style};

    #[test]
    fn a_pattern_lifts_the_lid_that_was_hiding_it() {
        let cls = background_pattern_class("dots");
        assert!(!cls.is_empty());
        let shell = shell_style(false, cls);
        assert!(
            shell.contains("--bg: transparent"),
            "the shell has to stop painting over the pattern layer"
        );
        assert!(
            !shell.contains("--panel"),
            "panels stay solid for a pattern; only a photograph earns translucency"
        );
    }

    #[test]
    fn no_pattern_and_no_image_leaves_every_surface_alone() {
        assert_eq!(background_pattern_class("none"), "");
        assert_eq!(shell_style(false, ""), "");
    }

    #[test]
    fn an_image_still_gets_translucent_panels() {
        let shell = shell_style(true, "");
        assert!(shell.contains("--bg: transparent"));
        assert!(shell.contains("--panel"));
    }

    #[test]
    fn every_offered_pattern_resolves_to_a_layer() {
        for (id, _, _) in crate::features::appearance::BACKGROUND_TILES {
            let cls = background_pattern_class(id);
            if *id == "none" {
                assert!(cls.is_empty());
            } else {
                assert!(cls.starts_with("app-bg-pattern "), "{id} draws nothing");
            }
        }
    }

    /// `--bg` is overridden to `transparent` whenever a pattern or an image is
    /// on, so anything using it as *ink* disappears: two unread badges, then the
    /// date and time pickers' selected cell.
    #[test]
    fn nothing_paints_foreground_with_the_overridable_ground() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/features");
        let mut seen = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            seen += 1;
            assert!(
                !std::fs::read_to_string(&path)
                    .unwrap()
                    .contains("text-[var(--bg)]"),
                "{}: ink on the accent is --on-accent; --bg goes transparent under a background",
                path.display()
            );
        }
        assert!(seen > 20, "read the features directory");
    }
}
