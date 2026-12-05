use std::path::PathBuf;
#[cfg(not(target_os = "android"))]
use std::time::Duration;

use dioxus::prelude::*;
use futures_util::StreamExt;

pub use super::state::{Check, Phase, State};
use crate::version::Update;

enum Command {
    Check,
    Download(Update, tokio::sync::oneshot::Receiver<()>),
    Install(PathBuf),
}

#[derive(Clone, Copy)]
pub struct Updates {
    pub state: Signal<State>,
    pub open_request: Signal<u64>,
    commands: Coroutine<Command>,
    cancellation: Signal<Option<tokio::sync::oneshot::Sender<()>>>,
}

impl Updates {
    pub fn check(mut self) {
        if !self.state.peek().can_check() {
            return;
        }
        self.state.write().begin_check();
        self.commands.send(Command::Check);
    }

    fn download(mut self) {
        let offer = self.state.peek().download_offer();
        if let Some(offer) = offer {
            let (cancel, cancelled) = tokio::sync::oneshot::channel();
            self.cancellation.set(Some(cancel));
            self.state.write().start_download();
            self.commands.send(Command::Download(offer, cancelled));
        }
    }

    fn cancel_download(mut self) {
        if self.state.peek().phase == Phase::Downloading
            && let Some(cancel) = self.cancellation.write().take()
        {
            let _ = cancel.send(());
        }
    }

    fn request_install(mut self) {
        let Some(path) = self.state.peek().install_path() else {
            return;
        };
        self.state.write().install_error = None;
        self.state.write().phase = Phase::Leaving(path);
    }

    pub fn install_after_disconnect(mut self) {
        let Some(path) = self.state.peek().leaving_path() else {
            return;
        };
        self.state.write().phase = Phase::Installing;
        self.commands.send(Command::Install(path));
    }

    #[cfg(test)]
    pub fn prevents_close(self) -> bool {
        self.state.read().phase.prevents_close()
    }

    pub fn open(mut self) {
        let next = self.open_request.peek().wrapping_add(1);
        self.open_request.set(next);
    }
}

pub fn use_updates() -> Updates {
    let mut state = use_hook(|| Signal::new_in_scope(State::default(), ScopeId::ROOT));
    let open_request = use_hook(|| Signal::new_in_scope(0_u64, ScopeId::ROOT));
    let mut cancellation = use_hook(|| Signal::new_in_scope(None, ScopeId::ROOT));
    use_drop(move || {
        state.manually_drop();
        open_request.manually_drop();
        cancellation.manually_drop();
    });
    let commands = use_coroutine(move |mut rx: UnboundedReceiver<Command>| async move {
        while let Some(command) = rx.next().await {
            match command {
                Command::Check => {
                    let result = crate::version::check_for_update().await;
                    state.write().checked(result);
                }
                Command::Download(offer, cancelled) => {
                    let mut held = state;
                    let result = super::state::fetch(
                        offer,
                        cancelled,
                        move |newer| held.write().superseded(newer),
                        |got, total| state.write().progress = (got, total),
                    )
                    .await;
                    cancellation.write().take();
                    state.write().download_finished(result);
                }
                Command::Install(path) => {
                    #[cfg(target_os = "android")]
                    {
                        let tag = state
                            .peek()
                            .offer
                            .as_ref()
                            .map(|offer| offer.tag.clone())
                            .unwrap_or_default();
                        let result = super::android::install(&path, &tag).await;
                        state.write().android_install_finished(path, result);
                    }
                    #[cfg(not(target_os = "android"))]
                    {
                        let result = tokio::task::spawn_blocking(move || {
                            super::perform(&super::plan_install(path))
                        })
                        .await;
                        match result {
                            Ok(Ok(super::Applied::Opened)) => state.write().phase = Phase::Opened,
                            Ok(Ok(_)) => {
                                state.write().phase = Phase::Finished;
                                tokio::time::sleep(Duration::from_millis(900)).await;
                                std::process::exit(0);
                            }
                            Ok(Err(error)) => state.write().phase = Phase::Failed(error),
                            Err(error) => state.write().phase = Phase::Failed(error.to_string()),
                        }
                    }
                }
            }
        }
    });
    #[cfg(target_os = "android")]
    use_hook(move || crate::platform::window().keep_alive_task(commands.task()));
    let updates = Updates {
        state,
        open_request,
        commands,
        cancellation,
    };
    use_context_provider(|| updates);
    use_effect(move || updates.check());
    updates
}

#[component]
pub fn UpdateBanner() -> Element {
    let mut updates = use_context::<Updates>();
    let state = updates.state.read();
    if state.offer.is_none() || state.dismissed {
        return rsx! {};
    }
    let title = match state.phase {
        Phase::Downloading => "Downloading update…",
        Phase::Ready(_) => "Ready to install",
        Phase::Leaving(_) | Phase::Installing | Phase::Finished => "Updating Discordia…",
        Phase::Failed(_) => "Update failed",
        _ => "A new update is available",
    };
    let detail = match state.phase {
        Phase::Downloading => "You can keep using Discordia.",
        Phase::Ready(_) if cfg!(target_os = "android") => {
            "Install when it suits you. Android will ask for confirmation."
        }
        Phase::Ready(_) => "Restart when it suits you.",
        _ => "Improvements and fixes for Discordia.",
    };
    rsx! {
        section { class: "dxf-update-banner", role: "status", "aria-live": "polite",
            UpdateStatusIcon { kind: "available" }
            div { class: "dxf-update-banner-copy", strong { {crate::i18n::label(title)} } p { {crate::i18n::label(detail)} } }
            button { class: "dxf-update-primary", onclick: move |_| updates.open(), {crate::i18n::text("View update", &[])} }
            button { class: "dxf-update-dismiss", aria_label: crate::i18n::text("Dismiss update notice", &[]), onclick: move |_| updates.state.write().dismissed = true, "×" }
        }
    }
}

#[component]
fn UpdateStatusIcon(kind: &'static str) -> Element {
    let path = match kind {
        "success" => "M5 12l4 4L19 6",
        "error" => "M12 7v6M12 17h.01M21 12a9 9 0 1 1-18 0a9 9 0 0 1 18 0",
        "busy" => "M20 12a8 8 0 1 1-2.3-5.7M20 4v5h-5",
        "local" => "M12 11v6M12 7h.01",
        _ => "M12 3v12m-5-5 5 5 5-5M3 15v5h18v-5",
    };
    rsx! {
        span { class: "dxf-update-icon", "data-state": kind, "aria-hidden": "true",
            svg { view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", stroke_linejoin: "round",
                path { d: path }
            }
        }
    }
}

#[component]
pub fn UpdatePanel() -> Element {
    let updates = use_context::<Updates>();
    let state = updates.state.read().clone();
    let android = cfg!(target_os = "android");
    let title = super::state::title(&state, android);
    let detail = super::state::detail(&state, android);
    let kind = super::state::kind(&state);
    let checked = state
        .checked
        .map(chrono::DateTime::<chrono::Local>::from)
        .map(|time| time.format("%Y-%m-%d · %H:%M").to_string());
    let (got, total) = state.progress;
    let pct = total
        .filter(|total| *total > 0)
        .map(|total| got.min(total) * 100 / total);
    rsx! {
        style { {include_str!("../assets/updates.css")} }
        section { class: "dxf-updates",
            h3 { {crate::i18n::text("Updates", &[])} }
            div { class: "dxf-update-card",
                div { class: "dxf-update-card-heading", role: "status", "aria-live": "polite",
                    UpdateStatusIcon { kind }
                    div { h4 { {crate::i18n::label(title)} } p { {crate::i18n::label(detail)} } }
                }
                div { class: "dxf-update-versions",
                    span { {crate::i18n::text("Installed version: {0}", &[crate::version::VERSION.to_string()])} }
                    if let Some(offer) = &state.offer { span { {crate::i18n::text("Available version: {0}", std::slice::from_ref(&offer.tag))} } }
                }
                if state.phase == Phase::Downloading {
                    if let Some(pct) = pct {
                        progress { max: "100", value: "{pct}", aria_label: crate::i18n::text("Update download progress", &[]) }
                        p { "{pct}% · {super::mib(got)} / {super::mib(total.unwrap_or(0))}" }
                    } else {
                        progress { aria_label: crate::i18n::text("Update download progress", &[]) }
                        p { {crate::i18n::text("{0} downloaded", &[super::mib(got)])} }
                    }
                }
                if let Phase::Failed(message) = &state.phase { p { class: "dxf-update-error", role: "alert", {crate::i18n::message(message)} } }
                if let Some(message) = &state.install_error { p { class: "dxf-update-error", role: "alert", {crate::i18n::message(message)} } }
                if state.offer.is_some() {
                  div { class: "dxf-update-actions",
                    if let Phase::Ready(_) = &state.phase {
                        button { class: "dxf-update-primary", disabled: state.in_call, onclick: move |_| updates.request_install(), {crate::i18n::text(if cfg!(target_os = "android") { "Install update" } else { "Restart and update" }, &[])} }
                    } else if matches!(state.phase, Phase::Offered | Phase::Failed(_)) && state.offer.as_ref().is_some_and(|offer| offer.download.is_some()) {
                        button { class: "dxf-update-primary", disabled: state.check == Check::Searching, onclick: move |_| updates.download(), {crate::i18n::text("Download update", &[])} }
                    }
                    if state.phase == Phase::Downloading {
                        button { class: "dxf-update-secondary", aria_label: crate::i18n::text("Cancel download", &[]), onclick: move |_| updates.cancel_download(), {crate::i18n::text("Cancel download", &[])} }
                    }
                    if let Some(offer) = state.offer.clone() {
                        button { class: "dxf-update-secondary", onclick: move |_| crate::app::open_external(&offer.url), {crate::i18n::text("View release notes", &[])} }
                    }
                  }
                }
                if matches!(state.phase, Phase::Ready(_)) && state.in_call { p { {crate::i18n::text(super::state::call_note(android), &[])} } }
                if let Check::Failed(message) = &state.check {
                    p { class: "dxf-update-error", role: "alert", {crate::i18n::text("Could not check for updates. Try again.", &[])} }
                    details { summary { {crate::i18n::text("Details", &[])} } {crate::i18n::message(message)} }
                }
                div { class: "dxf-update-footer",
                    if let Some(checked) = checked {
                        p { {crate::i18n::text("Last checked: {0}", &[checked])} }
                    } else {
                        p { {crate::i18n::text("No checks yet", &[])} }
                    }
                    button { class: "dxf-update-secondary", disabled: !state.can_check(), onclick: move |_| updates.check(),
                        if state.check == Check::Searching { {crate::i18n::text("Checking for updates…", &[])} }
                        else { {crate::i18n::text("Check for updates", &[])} }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::state::offer;
    use super::*;
    use crate::render_check::Checked;
    use dioxus::core::{AttributeValue, Mutation};
    use std::{cell::RefCell, rc::Rc};

    type Export = Rc<RefCell<Option<Updates>>>;

    #[test]
    fn a_retained_offer_keeps_the_heading_and_icon_consistent_during_rechecks() {
        for check in [
            Check::Idle,
            Check::Searching,
            Check::Failed("offline".into()),
            Check::Current,
            Check::Local,
        ] {
            let mut dom = VirtualDom::new_with_props(
                |check: Check| {
                    let state = use_signal(|| State {
                        offer: Some(offer("v1")),
                        check,
                        ..Default::default()
                    });
                    let open_request = use_signal(|| 0);
                    let commands = use_coroutine(|_rx: UnboundedReceiver<Command>| async {});
                    let cancellation = use_signal(|| None);
                    use_context_provider(|| Updates {
                        state,
                        open_request,
                        commands,
                        cancellation,
                    });
                    rsx! { UpdatePanel {} }
                },
                check.clone(),
            );
            let mutations = dom.rebuild_to_vec();
            assert!(
                mutations.edits.iter().any(|edit| matches!(
                    edit,
                    Mutation::CreateTextNode { value, .. } if value == "A new version is available"
                )),
                "check={check:?}"
            );
            assert!(
                mutations.edits.iter().any(|edit| matches!(
                    edit,
                    Mutation::SetAttribute {
                        name: "data-state",
                        value: AttributeValue::Text(kind),
                        ..
                    } if kind == "available"
                )),
                "check={check:?}"
            );
        }
    }

    #[test]
    fn downloads_do_not_install_and_restart_waits_for_calls_and_disconnect() {
        let export: Export = Rc::new(RefCell::new(None));
        let mut dom = VirtualDom::new_with_props(
            |export: Export| {
                let state = use_signal(|| State {
                    offer: Some(offer("v1")),
                    ..Default::default()
                });
                let open_request = use_signal(|| 0);
                let commands = use_coroutine(|_rx: UnboundedReceiver<Command>| async {});
                let cancellation = use_signal(|| None);
                *export.borrow_mut() = Some(Updates {
                    state,
                    open_request,
                    commands,
                    cancellation,
                });
                rsx! { div {} }
            },
            export.clone(),
        );
        dom.rebuild_checked();
        let mut updates = export.borrow().unwrap();
        updates.check();
        updates.download();
        assert_eq!(updates.state.peek().phase, Phase::Offered);
        updates.state.write().check = Check::Idle;
        updates.download();
        assert_eq!(updates.state.peek().phase, Phase::Downloading);
        updates.request_install();
        assert_eq!(updates.state.peek().phase, Phase::Downloading);
        let path = PathBuf::from("verified");
        updates.state.write().phase = Phase::Ready(path.clone());
        updates.state.write().in_call = true;
        updates.request_install();
        assert_eq!(updates.state.peek().phase, Phase::Ready(path.clone()));
        updates.state.write().in_call = false;
        updates.request_install();
        assert_eq!(updates.state.peek().phase, Phase::Leaving(path.clone()));
        assert!(updates.prevents_close());
        updates.state.write().in_call = true;
        updates.install_after_disconnect();
        assert_eq!(updates.state.peek().phase, Phase::Leaving(path));
        updates.state.write().in_call = false;
        updates.install_after_disconnect();
        assert_eq!(updates.state.peek().phase, Phase::Installing);
        assert!(updates.prevents_close());
        updates.state.write().phase = Phase::Failed("installer unavailable".into());
        assert!(!updates.prevents_close());
        assert!(updates.state.peek().can_check());
    }
}
