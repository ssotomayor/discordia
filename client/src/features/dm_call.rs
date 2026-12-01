use std::time::Duration;

use dioxus::core::Task;
use dioxus::prelude::*;

use super::dm_call_actor::guild_busy;
pub use super::dm_call_actor::{Action, Phase};
use crate::state::use_app_state;

#[component]
pub fn CallButton(peer: String, #[props(default)] redial: bool) -> Element {
    let state = use_app_state();
    let nostr = use_context::<crate::nostr::service::NostrTx>();
    let unavailable = state.read().dm_call.is_some() || guild_busy(&state.read());
    let opacity = if unavailable { "0.45" } else { "1" };
    rsx! {
        dioxus_grid_layout::NoDrag { button {
            class: "transition-colors hover:brightness-125",
            style: "display: inline-flex; align-items: center; gap: 7px; margin-left: auto; padding: 7px 11px; border: 1px solid var(--border); border-radius: 8px; background-color: var(--bg2); color: var(--text-muted); font-size: 12px; opacity: {opacity};",
            disabled: unavailable,
            title: if unavailable { crate::i18n::text("End your current voice session to start a call", &[]) } else { crate::i18n::text("Start a private voice call", &[]) },
            onclick: move |_| nostr.send(crate::nostr::service::NostrCmd::Call(Action::Start(peer.clone()))),
            span { style: "display: flex;", aria_hidden: "true", dangerous_inner_html: super::icons::PHONE }
            {crate::i18n::text(if redial { "Call back" } else { "Call" }, &[])}
        } }
    }
}

#[component]
pub fn CallHistoryRow(message: crate::protocol::Message) -> Element {
    let state = use_app_state();
    let snapshot = state.read();
    let Some(entry) = snapshot.dm_call_history.get(&message.id) else {
        return rsx! {};
    };
    let Some(account) = snapshot.self_user.as_ref().map(|user| user.pubkey.as_str()) else {
        return rsx! {};
    };
    let Some(peer) = entry.record.peer(account).map(str::to_owned) else {
        return rsx! {};
    };
    let outcome = entry.outcome(
        chrono::Utc::now().timestamp(),
        snapshot.clock_offset(&entry.record.caller),
    );
    let label = crate::nostr::call_history::Record {
        outcome,
        ..entry.record.clone()
    }
    .label(account);
    let label = crate::i18n::text(label, &[]);
    let color = if outcome == crate::nostr::call_history::Outcome::Missed {
        "var(--danger, #e57373)"
    } else {
        "var(--text-muted)"
    };
    let time = message
        .created_at
        .with_timezone(&chrono::Local)
        .format("%H:%M")
        .to_string();
    rsx! {
        div { style: "display: flex; align-items: center; flex-wrap: wrap; gap: 10px; padding: 12px; margin: 8px 0; border: 1px solid var(--border); border-radius: 10px; background-color: var(--bg2);",
            span { style: "display: flex; color: {color};", aria_hidden: "true", dangerous_inner_html: super::icons::PHONE }
            span { style: "flex: 1; color: {color}; font-size: 13px;", "{label}" }
            time { style: "font-size: 11px; color: var(--text-dim);", "{time}" }
            if outcome != crate::nostr::call_history::Outcome::Started {
                CallButton { peer, redial: true }
            }
        }
    }
}

#[component]
pub fn CallAlert() -> Element {
    let state = use_app_state();
    let phase = use_memo(move || state.read().dm_call.as_ref().map(|call| call.phase));
    let mut ringing = use_signal(|| None::<Task>);
    let mut previous = use_signal(|| None::<Phase>);
    use_effect(move || {
        let current = phase();
        if let Some(task) = ringing.write().take() {
            task.cancel();
        }
        crate::native_sounds::call_ring(None);
        let tone = match current {
            Some(Phase::Incoming) => Some("call-incoming"),
            Some(Phase::Ringing) => Some("call-outgoing"),
            _ => None,
        };
        if let Some(tone) = tone {
            ringing.set(Some(spawn(async move {
                loop {
                    crate::native_sounds::call_ring(Some(tone));
                    tokio::time::sleep(Duration::from_secs(3)).await;
                }
            })));
        } else if current == Some(Phase::Connected) && *previous.peek() != Some(Phase::Connected) {
            super::sounds::sfx("call-connected");
        } else if current.is_none() && previous.peek().is_some() {
            super::sounds::sfx("call-ended");
        }
        #[cfg(target_os = "windows")]
        if current == Some(Phase::Incoming) {
            if let Some(call) = state.peek().dm_call.as_ref() {
                let caller_name = state.peek().display_name(&call.peer);
                let account = try_consume_context::<crate::identity::Identity>()
                    .map(|id| id.pubkey)
                    .unwrap_or_default();
                crate::windows_notifications::show_call_notification(
                    &account,
                    &caller_name,
                    &call.peer,
                );
            }
        } else {
            crate::windows_notifications::hide_call_notification();
        }
        previous.set(current);
    });
    use_drop(move || {
        if let Some(task) = ringing.peek().as_ref() {
            task.cancel();
        }
        crate::native_sounds::call_ring(None);
        #[cfg(target_os = "windows")]
        crate::windows_notifications::hide_call_notification();
    });
    rsx! {}
}

#[component]
pub fn CallPanel(#[props(default)] embedded: bool) -> Element {
    let mut state = use_app_state();
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let nostr = use_context::<crate::nostr::service::NostrTx>();
    let Some(call) = state.read().dm_call.clone() else {
        return rsx! {};
    };
    let name = state.read().display_name(&call.peer);
    let muted = state.read().voice.muted();
    let mic_volume = state.read().mic_volume;
    let deafened = state.read().voice.deafened();
    let volume = state
        .read()
        .user_volumes
        .get(&call.peer)
        .copied()
        .unwrap_or(100)
        .min(200);
    let locally_muted = state.read().user_muted.contains(&call.peer);
    let status_color = match call.phase {
        Phase::Connected => "var(--success)",
        Phase::Reconnecting => "var(--warn)",
        _ => "var(--accent)",
    };
    let hint = match call.phase {
        Phase::Incoming if guild_busy(&state.read()) => {
            "Accepting leaves your voice channel and stops its camera and screen share."
        }
        Phase::Incoming => "Your microphone stays off until you accept.",
        Phase::Switching => {
            "Leaving your voice channel to answer this private call. Ending this call will not rejoin the channel."
        }
        Phase::Ringing => "Waiting for an answer.",
        Phase::Connecting => "Establishing a secure voice connection.",
        Phase::Connected => "Only you and this contact can hear this call.",
        Phase::Reconnecting => "Trying to restore your voice connection.",
    };
    let accept = nostr.clone();
    let audio_peer = call.peer.clone();
    let placement = if embedded {
        "position: relative; width: 100%; border-radius: 0;"
    } else {
        "position: fixed; top: 72px; right: 20px; z-index: 10000; width: min(356px, calc(100vw - 40px)); max-height: calc(100vh - 96px); overflow-y: auto; border-radius: 14px;"
    };
    rsx! {
        dioxus_grid_layout::NoDrag {
            section {
                class: "dxf-pop-in",
                style: "{placement} border-width: 1px; border-style: solid; border-color: var(--border-strong); background-color: var(--panel-solid, var(--bg2)); color: var(--text);",
                role: "region", aria_label: crate::i18n::text("Private voice call", &[]),
                div { style: "height: 3px; background-color: {status_color};" }
                div { style: "padding: 16px;",
                    div { style: "display: flex; align-items: center; gap: 12px;",
                        super::profiles::Avatar { pubkey: call.peer.clone(), name: name.clone(), size: "w-10 h-10", text: "text-sm" }
                        div { style: "flex: 1; min-width: 0;",
                            div { style: "display: flex; align-items: center; gap: 5px; margin-bottom: 3px; font-size: 10px; letter-spacing: 0.06em; color: var(--text-dim);",
                                span { style: "display: flex;", aria_hidden: "true", dangerous_inner_html: super::icons::SHIELD }
                                {crate::i18n::text("PRIVATE VOICE CALL", &[])}
                            }
                            div { style: "overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 16px; font-weight: 650;", title: "{name}", "{name}" }
                        }
                    }
                    div { style: "display: flex; align-items: center; gap: 7px; margin-top: 15px; font-size: 12px; color: {status_color};", role: "status", aria_live: "polite",
                        span { style: "width: 6px; height: 6px; flex-shrink: 0; border-radius: 50%; background-color: {status_color};" }
                        {crate::i18n::label(call.phase.label())}
                    }
                    p { style: "margin: 6px 0 0; font-size: 11px; line-height: 1.5; color: var(--text-dim);", {crate::i18n::label(hint)} }
                    if let Some(error) = &call.microphone_error {
                        p { role: "status", style: "margin: 6px 0 0; font-size: 11px; color: var(--warn);",
                            {crate::i18n::text("Microphone unavailable — retrying. {0}", std::slice::from_ref(error))}
                        }
                    }
                }
                div { style: "display: flex; gap: 8px; padding: 0 16px 16px;",
                    if call.phase == Phase::Incoming {
                        CallControl { icon: super::icons::PHONE, label: crate::i18n::text("Accept", &[]), tone: "accept",
                            on_press: move |_| accept.send(crate::nostr::service::NostrCmd::Call(Action::Accept)) }
                        CallControl { icon: super::icons::PHONE_HANGUP, label: crate::i18n::text("Decline", &[]), tone: "danger",
                            on_press: move |_| nostr.send(crate::nostr::service::NostrCmd::Call(Action::End)) }
                    } else if call.phase == Phase::Switching {
                        CallControl { icon: super::icons::PHONE_HANGUP, label: crate::i18n::text("End call", &[]), tone: "danger",
                            on_press: move |_| nostr.send(crate::nostr::service::NostrCmd::Call(Action::End)) }
                    } else {
                        CallControl {
                            icon: if muted || deafened { super::icons::MIC_OFF } else { super::icons::MIC },
                            label: if muted { crate::i18n::text("Unmute mic", &[]) } else { crate::i18n::text("Mute mic", &[]) },
                            active: muted || deafened, toggle: true, disabled: deafened,
                            on_press: move |_| { let _ = state.write().voice.change_mute(crate::state::MuteChange::ToggleMute); }
                        }
                        CallControl {
                            icon: if deafened { super::icons::HEADPHONES_OFF } else { super::icons::HEADPHONES },
                            label: if deafened { crate::i18n::text("Undeafen", &[]) } else { crate::i18n::text("Deafen", &[]) },
                            active: deafened, toggle: true,
                            on_press: move |_| { let _ = state.write().voice.change_mute(crate::state::MuteChange::ToggleDeafen); }
                        }
                        CallControl { icon: super::icons::PHONE_HANGUP,
                            label: if call.phase == Phase::Ringing { crate::i18n::text("Cancel", &[]) } else { crate::i18n::text("End call", &[]) }, tone: "danger",
                            on_press: move |_| nostr.send(crate::nostr::service::NostrCmd::Call(Action::End)) }
                    }
                }
                if !matches!(call.phase, Phase::Incoming | Phase::Switching) {
                    div { style: "padding: 12px 16px; border-top-width: 1px; border-top-style: solid; border-top-color: var(--border); background-color: var(--bg2);",
                        div { style: "display: flex; align-items: center; justify-content: space-between; margin-bottom: 8px; font-size: 11px;",
                            label { r#for: "dm-microphone-volume", style: "color: var(--text-muted);", {crate::i18n::text("Microphone volume", &[])} }
                            span { style: "font-variant-numeric: tabular-nums; color: var(--text-dim);", "{mic_volume}%" }
                        }
                        input { id: "dm-microphone-volume", r#type: "range", min: "0", max: "200", step: "5", value: "{mic_volume}",
                            style: "width: 100%; min-width: 0; accent-color: var(--accent); cursor: pointer;",
                            aria_label: crate::i18n::text("Microphone volume", &[]), aria_valuetext: "{mic_volume} percent",
                            oninput: move |event| {
                                if let Ok(value) = event.value().parse::<u16>() {
                                    let volume = value.min(200);
                                    state.write().mic_volume = volume;
                                    settings.write().mic_volume = volume;
                                }
                            },
                            onchange: move |_| crate::settings::save(&settings.peek()),
                        }
                        p { style: "margin: 6px 0 0; font-size: 10px; color: var(--text-dim);",
                            {crate::i18n::text("Changes how loud your contact hears you.", &[])}
                        }
                    }
                    div { style: "padding: 12px 16px; border-top-width: 1px; border-top-style: solid; border-top-color: var(--border); background-color: var(--bg2);",
                        div { style: "display: flex; align-items: center; justify-content: space-between; margin-bottom: 8px; font-size: 11px;",
                            label { r#for: "dm-call-volume", style: "color: var(--text-muted);", {crate::i18n::text("Call volume", &[])} }
                            span { style: "font-variant-numeric: tabular-nums; color: var(--text-dim);", if locally_muted || deafened { {crate::i18n::text("Muted", &[])} } else { "{volume}%" } }
                        }
                        div { style: "display: flex; align-items: center; gap: 10px;",
                            button {
                                class: "hover:brightness-125", title: if locally_muted { crate::i18n::text("Unmute contact", &[]) } else { crate::i18n::text("Mute contact", &[]) },
                                aria_label: if locally_muted { crate::i18n::text("Unmute contact", &[]) } else { crate::i18n::text("Mute contact", &[]) }, aria_pressed: locally_muted.to_string(),
                                style: "display: flex; padding: 5px; border-radius: 5px; color: var(--text-muted);",
                                onclick: move |_| {
                                    let mut s = state.write();
                                    if !s.user_muted.remove(&audio_peer) { s.user_muted.insert(audio_peer.clone()); }
                                },
                                span { aria_hidden: "true", dangerous_inner_html: if locally_muted || deafened { super::icons::SPEAKER_OFF } else { super::icons::SPEAKER } }
                            }
                            input { id: "dm-call-volume", r#type: "range", min: "0", max: "200", step: "5", value: "{volume}",
                                style: "width: 100%; min-width: 0; accent-color: var(--accent); cursor: pointer;", disabled: deafened,
                                aria_label: crate::i18n::text("Call volume", &[]), aria_valuetext: "{volume} percent",
                                oninput: move |event| {
                                    if let Ok(value) = event.value().parse::<u32>() {
                                        let mut s = state.write();
                                        s.user_volumes.insert(call.peer.clone(), value.min(200));
                                        if value > 0 { s.user_muted.remove(&call.peer); }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn CallControl(
    icon: &'static str,
    #[props(into)] label: String,
    #[props(default = "neutral")] tone: &'static str,
    #[props(default)] active: bool,
    #[props(default)] toggle: bool,
    #[props(default)] disabled: bool,
    on_press: EventHandler<()>,
) -> Element {
    let opacity = if disabled { "0.5" } else { "1" };
    let (color, background, border) = if tone == "danger" || active {
        (
            "var(--danger)",
            "color-mix(in srgb, var(--danger) 10%, transparent)",
            "color-mix(in srgb, var(--danger) 30%, transparent)",
        )
    } else if tone == "accept" {
        (
            "var(--success)",
            "color-mix(in srgb, var(--success) 12%, transparent)",
            "color-mix(in srgb, var(--success) 40%, transparent)",
        )
    } else {
        ("var(--text-muted)", "var(--bg2)", "var(--border)")
    };
    rsx! {
        button {
            class: "transition-colors hover:brightness-125",
            style: "display: flex; flex: 1; flex-direction: column; align-items: center; justify-content: center; gap: 7px; min-height: 58px; padding: 9px 5px; border-width: 1px; border-style: solid; border-color: {border}; border-radius: 9px; background-color: {background}; color: {color}; font-size: 11px; font-weight: 550; opacity: {opacity};",
            disabled, title: if disabled { crate::i18n::text("Undeafen before enabling your microphone", &[]) } else { crate::i18n::message(&label) },
            aria_label: label.clone(), aria_pressed: if toggle { Some(active.to_string()) } else { None },
            onclick: move |_| on_press.call(()),
            span { style: "display: flex;", aria_hidden: "true", dangerous_inner_html: icon }
            "{label}"
        }
    }
}
