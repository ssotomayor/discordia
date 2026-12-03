use dioxus::prelude::*;

use super::driver::{self, Mode, Panel};
use super::*;
use crate::features::settings_mic_status::Status;

#[component]
pub fn MicrophoneTestPanel(mut exclusive: Signal<bool>) -> Element {
    let mut state = crate::state::use_app_state();
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let voice = use_voice_tx();
    let mut panel = use_signal(Panel::default);
    let gateway = crate::state::use_gateway();
    use_drop(move || {
        if let Ok(mut locked) = exclusive.try_write() {
            *locked = false;
        }
        state.write().mic_test_active = false;
    });
    use_future(move || {
        driver::drive(state, panel, move |locked| {
            if *exclusive.peek() != locked {
                exclusive.set(locked);
            }
        })
    });
    let busy = driver::busy(&state.read());
    let selected = panel.read().mode;
    let adjusting = !matches!(selected, Mode::Idle | Mode::Monitor);
    let meter_level = driver::meter_level(&panel.read(), busy, state.read().mic_level);
    let hidden_meter = 100 - meter_level;
    let status_voice = voice.clone();
    let total_millis = driver::ADJUST_MILLIS;
    let total_seconds = total_millis / 1000;
    let elapsed_millis = panel.read().elapsed.min(total_millis);
    let seconds = elapsed_millis as f32 / 1000.0;
    let progress = elapsed_millis / 1000;
    let instruction = driver::instruction(seconds);
    rsx! {
        section { class: "dxf-mic-check",
            "data-active": matches!(selected, Mode::Monitor | Mode::Record) || busy,
            "data-tone": panel.read().status.tone(),
            div { class: "dxf-mic-eyebrow", {crate::i18n::text(if busy { "Call microphone" } else if selected == Mode::Monitor { "Local test in progress" } else { "Test and adjust" }, &[])} }
            if !adjusting {
                div { class: "dxf-mic-status", role: "status", "aria-live": "polite",
                    span { class: "dxf-mic-status-dot", "aria-hidden": "true",
                        if panel.read().status.tone() == "warning" { "!" }
                        else if matches!(panel.read().status, Status::Muted | Status::Deafened) { span { dangerous_inner_html: crate::features::icons::MIC_OFF } }
                    }
                    h4 { {crate::i18n::label(panel.read().status.title())} }
                }
                p { class: "dxf-mic-status-detail", {crate::i18n::label(panel.read().status.detail())} }
            }
            if !adjusting || selected == Mode::Record {
                    div { class: "dxf-mic-meter", role: "meter", aria_label: crate::i18n::text("Microphone level", &[]), "aria-valuemin": "0", "aria-valuemax": "100", "aria-valuenow": meter_level,
                        div { class: "dxf-mic-meter-fill", style: "width: {hidden_meter}%;" }
                        div { class: "dxf-mic-meter-segments", "aria-hidden": "true" }
                        if meter_level > 0 { div { class: "dxf-mic-meter-marker", style: "left: {meter_level}%;", "aria-hidden": "true" } }
                    }

            }
            if busy { p { class: "mt-2 text-[12px] text-[var(--text-dim)]", {crate::i18n::text("Leave your voice call to test the microphone.", &[])} } }
            else if selected == Mode::Record {
                p { class: "mt-2 text-[13px] text-[var(--text)]", role: "status", {crate::i18n::label(instruction)} }
                if driver::reading(seconds) {
                    blockquote { class: "mt-3 mb-2 rounded border border-[var(--border)] p-3 text-[14px] text-[var(--text)]",
                        {crate::i18n::text("I am testing my microphone. My voice should sound clear, complete, and without interruptions.", &[])}
                    }
                }
                progress { class: "w-full mt-2", max: "{total_millis}", value: "{elapsed_millis}", aria_label: crate::i18n::text("Microphone adjustment progress", &[]) }
                p { class: "text-[11px] text-[var(--text-dim)]", "{progress} / {total_seconds} s" }
            } else if selected == Mode::Analyze {
                p { class: "mt-2 text-[12px] text-[var(--text-muted)]", role: "status", {crate::i18n::text("Comparing voice profiles on this device…", &[])} }
            } else if let Some(data) = driver::recommendation(&panel.read()) {
                if data.keep_current {
                    p { class: "mt-2 text-[12px] text-[var(--text)]", role: "status", {crate::i18n::text("No automatic adjustment reduced background noise while preserving speech. Your settings have not changed.", &[])} }
                } else {
                p { class: "mt-2 text-[12px] text-[var(--text)]",
                    {crate::i18n::text("Recommended: {0} · volume {1}% · sensitivity {2}", &[crate::i18n::label(data.config.processing.profile.label()).to_string(), data.config.volume.to_string(), peak_to_db_label(data.config.threshold)])}
                }
                }
                if data.limited_gain { p { class: "mt-1 text-[11px] text-[var(--text-dim)]", {crate::i18n::text("Your input is quiet. Moving the microphone closer can improve it further.", &[])} } }
                if data.background_noise { p { class: "mt-1 text-[12px] text-[var(--text-muted)]", role: "status", {crate::i18n::text("Some background noise remains to preserve quiet words. Compare both samples before applying.", &[])} } }
                div { class: "flex gap-2 mt-2 flex-wrap",
                    button { class: "rounded px-3 py-1 text-[12px] border border-[var(--border)] text-[var(--text)]", "aria-pressed": selected == Mode::Before, onclick: move |_| { let next = if panel.peek().mode == Mode::Before { Mode::Ready } else { Mode::Before }; panel.write().choose(next, false) }, {crate::i18n::text("Listen to current", &[])} }
                    if !data.keep_current { button { class: "rounded px-3 py-1 text-[12px] border border-[var(--border)] text-[var(--text)]", "aria-pressed": selected == Mode::After, onclick: move |_| { let next = if panel.peek().mode == Mode::After { Mode::Ready } else { Mode::After }; panel.write().choose(next, false) }, {crate::i18n::text("Listen to recommended", &[])} } }
                    button { class: "rounded px-3 py-1 text-[12px] border border-[var(--border)] text-[var(--text)]", onclick: move |_| panel.write().choose(Mode::Record, true), {crate::i18n::text("Repeat adjustment", &[])} }
                    if !data.keep_current { button { class: "rounded px-3 py-1 text-[12px] border border-[var(--border)] text-[var(--text)]",
                        onclick: move |_| driver::apply_recommendation(state, settings, &voice, panel), {crate::i18n::text("Apply recommendation", &[])}
                    } }
                }
                p { class: "mt-2 text-[11px] text-[var(--text-dim)]", role: "status",
                    if matches!(selected, Mode::Before | Mode::After) { {crate::i18n::text("Playing your sample. Tap the same button to stop.", &[])} }
                    else if !data.keep_current { {crate::i18n::text("Compare both samples before applying. Listen for clear, steady speech.", &[])} }
                }
            }
                div { class: "dxf-mic-test-actions",
                    if !adjusting && !busy {
                        p { class: "dxf-mic-private-note", {crate::i18n::text(if selected == Mode::Monitor { "Only you hear this test. Use headphones to avoid feedback." } else { "Only you hear the test. The 15-second adjustment applies after you confirm." }, &[])} }
                    }
                    button { class: "dxf-mic-test-button", disabled: busy || adjusting,
                        onclick: move |_| { let next = if panel.peek().mode == Mode::Monitor { Mode::Idle } else { Mode::Monitor }; panel.write().choose(next, true) },
                        if selected == Mode::Monitor { {crate::i18n::text("Stop test", &[])} } else { {crate::i18n::text("Test microphone", &[])} }
                    }
                if !adjusting && panel.read().status.action().is_some() {
                if let Some(action) = panel.read().status.action() {
                    button { class: "dxf-mic-adjust-button", r#type: "button", onclick: move |_| {
                        match panel.peek().status {
                            Status::Muted | Status::Deafened => {
                                let followup = state.write().voice.change_mute(crate::state::MuteChange::Unmute);
                                if let Some(followup) = followup { followup.send(&gateway, &status_voice); }
                            }
                            Status::ZeroVolume | Status::OutputHigh => { let _ = document::eval("document.getElementById('mic-volume')?.scrollIntoView({block:'center'}); document.getElementById('mic-volume')?.focus();"); }
                            _ => { let _ = document::eval("document.getElementById('mic-input')?.scrollIntoView({block:'center'}); document.getElementById('mic-input')?.focus();"); }
                        }
                    }, {crate::i18n::label(action)} }
                }
                } else {
                    button { class: "dxf-mic-adjust-button", disabled: busy || adjusting,
                        onclick: move |_| panel.write().choose(Mode::Record, true),
                        {crate::i18n::text("Adjust my microphone", &[])}
                    }
                }
                }
            if adjusting { button { class: "mt-2 rounded px-3 py-1 text-[12px] border border-[var(--border)] text-[var(--text-muted)]", onclick: move |_| panel.write().mode = Mode::Idle, {crate::i18n::text("Keep my settings", &[])} } }
            if let Some(failure) = panel.read().error.clone() { p { class: "mt-2 text-[12px]", style: "color: var(--danger);", role: "alert", {crate::i18n::message(failure.message())} } }
        }
    }
}
