use std::collections::HashMap;

use dioxus::prelude::*;

use super::icons;
pub(crate) use crate::bot_command_form::{
    PICKER_ROWS, Person, build_args, first_choices, person_matches, selected_text_channel,
    shown_options,
};
use crate::protocol::{BotCommand, ClientMessage, CommandOption, Id, OptionKind};
use crate::state::{CommandForm, use_app_state, use_gateway};

const SECTION: &str = "font-mono text-[10.5px] uppercase tracking-[0.1em] text-[var(--text-dim)]";
const FIELD: &str = "w-full h-10 px-3 rounded-[13px] bg-[var(--panel-solid)] border border-[var(--border)] focus:border-[var(--accent)] text-sm text-[var(--text)] outline-none transition-colors";
/// How long a row says a command was sent before it reads as itself again.
const SENT_FOR: std::time::Duration = std::time::Duration::from_secs(2);

/// The command a row just sent, shared by the card's list and its form.
#[derive(Clone, Copy)]
pub struct CommandSent(pub Signal<Option<String>>);

/// The card provides it, so a run from the form confirms on the list it returns to.
pub fn use_command_sent() -> CommandSent {
    use_context_provider(|| CommandSent(Signal::new(None)))
}

fn confirm_sent(sent: CommandSent, command: String) {
    let CommandSent(mut signal) = sent;
    signal.set(Some(command.clone()));
    spawn(async move {
        tokio::time::sleep(SENT_FOR).await;
        if signal.peek().as_deref() == Some(command.as_str()) {
            signal.set(None);
        }
    });
}

/// A bot's commands on its profile card, one row each with what it does. A press
/// runs a command with no fields, or opens its form in the card. Hidden where the
/// viewer lacks a command's permission; the server refuses it regardless (trap 5).
#[component]
pub fn BotCommandsSection(bot_pubkey: String) -> Element {
    let mut state = use_app_state();
    let gateway = use_gateway();
    let sent = use_context::<CommandSent>();
    let mut filter = use_signal(String::new);

    let s = state.read();
    let Some(guild_id) = s.selected_guild else {
        return rsx! { Fragment {} };
    };
    let Some(online) = crate::bot_command_form::bot_online(&s, guild_id, &bot_pubkey) else {
        return rsx! { Fragment {} };
    };
    let commands: Vec<BotCommand> =
        crate::bot_command_form::visible_commands(&s, guild_id, &bot_pubkey);
    if commands.is_empty() {
        return rsx! { Fragment {} };
    }
    let channel = selected_text_channel(&s, guild_id);
    let bot_name = s.display_name(&bot_pubkey);
    drop(s);
    let usable = online && channel.is_some();
    let channel_name = channel
        .as_ref()
        .map(|(_, name)| name.clone())
        .unwrap_or_default();
    let just_sent = sent.0.read().clone();
    let count = commands.len();
    let filterable = count > FILTER_FROM;
    let needle = filter.read().trim().to_lowercase();
    let commands: Vec<BotCommand> = commands
        .into_iter()
        .filter(|c| !filterable || needle.is_empty() || command_matches(c, &needle))
        .collect();

    rsx! {
        div { class: "mt-4 flex flex-col gap-2",
            div { class: "flex items-center justify-between gap-2 flex-wrap",
                span { class: SECTION, {crate::i18n::text("Commands · {0}", &[count.to_string()])} }
                {where_it_runs(online, channel.as_ref().map(|(_, name)| name.as_str()))}
            }
            div { class: "rounded-[14px] border border-[var(--border)] bg-[var(--panel-solid)] overflow-hidden",
                if !online {
                    {notice(icons::CLOUD_OFF, "var(--text-dim)", crate::i18n::text("{0} is offline. Its commands come back when it does.", std::slice::from_ref(&bot_name)))}
                } else if channel.is_none() {
                    {notice(icons::INFO, "var(--warn)", crate::i18n::text("Open a text channel to use them. Commands run in the channel you have open.", &[]))}
                }
                if filterable {
                    label { class: "flex items-center gap-2 h-10 px-3 border-b border-[var(--border)] text-[var(--text-dim)]",
                        span { class: "flex w-4 h-4 shrink-0 [&>svg]:w-full [&>svg]:h-full", dangerous_inner_html: icons::SEARCH }
                        input {
                            class: "flex-1 min-w-0 h-full bg-transparent outline-none text-[13px] text-[var(--text)] placeholder:text-[var(--text-dim)]",
                            placeholder: crate::i18n::text("Find a command", &[]),
                            value: "{filter}",
                            oninput: move |e| filter.set(e.value()),
                        }
                    }
                }
                // Half a sixth row shows when there are more, so the list reads as scrollable.
                div { class: "max-h-[18rem] overflow-y-auto overscroll-contain",
                if commands.is_empty() {
                    div { class: "px-3.5 py-3 text-xs text-[var(--text-dim)]", {crate::i18n::text("No command matches", &[])} }
                }
                for (i, cmd) in commands.into_iter().enumerate() {
                    {
                        let channel_id = channel.as_ref().map(|(id, _)| *id);
                        let gateway = gateway.clone();
                        let bot_pubkey = bot_pubkey.clone();
                        let opens_form = !cmd.options.is_empty();
                        let done = just_sent.as_deref() == Some(cmd.id.as_str());
                        let label = if opens_form {
                            crate::i18n::text("{0}, opens options", std::slice::from_ref(&cmd.label))
                        } else {
                            crate::i18n::text("{0}, runs now in #{1}", &[cmd.label.clone(), channel_name.clone()])
                        };
                        rsx! {
                            Fragment { key: "{cmd.id}",
                            if i > 0 { div { class: "h-px ml-3.5 bg-[var(--border)]" } }
                            button {
                                class: if done { "w-full flex items-center gap-3 min-h-[52px] pl-3.5 pr-2 py-2 text-left bg-[color-mix(in_srgb,var(--up)_8%,transparent)]" } else { "w-full flex items-center gap-3 min-h-[52px] pl-3.5 pr-2 py-2 text-left transition-colors enabled:hover:bg-white/[0.03] disabled:cursor-default" },
                                disabled: !usable,
                                aria_label: "{label}",
                                onclick: move |_| {
                                    let Some(channel_id) = channel_id else { return };
                                    if opens_form {
                                        state.write().command_form = Some(CommandForm {
                                            bot_pubkey: bot_pubkey.clone(),
                                            command: cmd.id.clone(),
                                        });
                                    } else {
                                        gateway.send(ClientMessage::InvokeCommand {
                                            guild_id,
                                            channel_id,
                                            bot_pubkey: bot_pubkey.clone(),
                                            command: cmd.id.clone(),
                                            args: Vec::new(),
                                            parent: None,
                                        });
                                        confirm_sent(sent, cmd.id.clone());
                                    }
                                },
                                div { class: "flex-1 min-w-0 flex flex-col gap-0.5",
                                    span { class: "text-sm font-medium text-[var(--text)]", "{cmd.label}" }
                                    if done {
                                        span { class: "text-xs text-[var(--up)]", role: "status", {crate::i18n::text("Sent to #{0}", std::slice::from_ref(&channel_name))} }
                                    } else if !cmd.description.is_empty() {
                                        span { class: "text-xs text-[var(--text-dim)] truncate", "{cmd.description}" }
                                    }
                                }
                                if opens_form {
                                    span { class: "flex items-center gap-0.5 pl-1 font-mono text-[10.5px] text-[var(--text-dim)]",
                                        if usable { "{cmd.options.len()}" }
                                        span { class: "flex w-[22px] h-[22px] [&>svg]:w-full [&>svg]:h-full", style: if usable { "color: var(--text-muted);" } else { "color: var(--border);" }, dangerous_inner_html: icons::CHEVRON_RIGHT }
                                    }
                                } else if done {
                                    span { class: "w-9 h-9 shrink-0 rounded-[11px] flex items-center justify-center [&>svg]:w-5 [&>svg]:h-5", style: "background: color-mix(in srgb, var(--up) 16%, transparent); color: var(--up);", dangerous_inner_html: icons::CHECK }
                                } else {
                                    span { class: "w-9 h-9 shrink-0 rounded-[11px] flex items-center justify-center [&>svg]:w-[18px] [&>svg]:h-[18px]", style: if usable { "background: var(--accent-soft); color: var(--accent);" } else { "background: var(--bg2); color: var(--border);" }, dangerous_inner_html: icons::PLAY }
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
}

/// A bot with more commands than this gets a box to find one.
const FILTER_FROM: usize = 6;

fn command_matches(c: &BotCommand, needle: &str) -> bool {
    c.label.to_lowercase().contains(needle)
        || c.id.to_lowercase().contains(needle)
        || c.description.to_lowercase().contains(needle)
}

/// The channel commands run in, as a chip; offline and no-channel are chips of their own.
fn where_it_runs(online: bool, channel: Option<&str>) -> Element {
    const CHIP: &str = "flex items-center gap-1.5 px-2 py-[3px] rounded-lg font-mono text-[11.5px]";
    match (online, channel) {
        (false, _) => rsx! {
            span { class: "{CHIP} border border-[var(--border)] text-[var(--text-muted)]", style: "background: var(--bg2);",
                span { class: "w-1.5 h-1.5 rounded-full", style: "background: var(--text-dim);" }
                {crate::i18n::text("Offline", &[])}
            }
        },
        (true, None) => rsx! {
            span { class: "{CHIP} text-[var(--warn)]", style: "background: color-mix(in srgb, var(--warn) 12%, transparent);",
                span { class: "flex w-3.5 h-3.5 [&>svg]:w-full [&>svg]:h-full", dangerous_inner_html: icons::HASH }
                {crate::i18n::text("No channel", &[])}
            }
        },
        (true, Some(name)) => rsx! {
            span { class: "flex items-center gap-1.5 text-xs text-[var(--text-muted)]",
                {crate::i18n::text("Runs in", &[])}
                span { class: "{CHIP} border border-[var(--border)] text-[var(--text)]", style: "background: var(--bg2);",
                    span { class: "w-1.5 h-1.5 rounded-full", style: "background: var(--up);" }
                    "#{name}"
                }
            }
        },
    }
}

fn notice(icon: &'static str, tint: &'static str, text: String) -> Element {
    rsx! {
        div { class: "flex items-start gap-2.5 px-3.5 py-3 border-b border-[var(--border)] text-[13px] leading-snug text-[var(--text-muted)]",
            span { class: "flex shrink-0 w-[18px] h-[18px] mt-px [&>svg]:w-full [&>svg]:h-full", style: "color: {tint};", dangerous_inner_html: icon }
            span { class: "flex-1 min-w-0", "{text}" }
        }
    }
}

/// A command's form, in place of the profile card's body: back returns to the card.
/// Keyed by the card in a one-element list, so a second form starts empty (trap 6).
#[component]
pub fn CommandView(form: CommandForm) -> Element {
    let mut state = use_app_state();
    let gateway = use_gateway();
    let sent = use_context::<CommandSent>();

    let s = state.read();
    let guild_id = s.selected_guild;
    let cmd = guild_id
        .and_then(|g| crate::bot_command_form::command(&s, g, &form.bot_pubkey, &form.command));
    let online = guild_id.is_some_and(|g| crate::bot_command_form::online(&s, g, &form.bot_pubkey));
    let channel = guild_id.and_then(|g| selected_text_channel(&s, g));
    let bot_name = s.display_name(&form.bot_pubkey);
    let people: Vec<Person> = guild_id
        .map(|g| crate::bot_command_form::people(&s, g))
        .unwrap_or_default();
    drop(s);

    let initial = cmd.as_ref().map(first_choices).unwrap_or_default();
    let values = use_signal(move || initial);
    let picked = use_signal(HashMap::<String, Vec<String>>::new);
    let searches = use_signal(HashMap::<String, String>::new);
    let mut picker_open = use_signal(|| None::<String>);
    let mut form_error = use_signal(|| None::<String>);
    let mut attempted = use_signal(|| false);

    let back = move |_| state.write().command_form = None;
    let (Some(cmd), Some(guild_id)) = (cmd, guild_id) else {
        return rsx! { Fragment {} };
    };
    let shown: Vec<CommandOption> = shown_options(&cmd, &values.read())
        .into_iter()
        .cloned()
        .collect();
    let missing: Vec<String> = shown
        .iter()
        .filter(|o| o.required && is_empty(o, &values.read(), &picked.read()))
        .map(|o| o.id.clone())
        .collect();
    let (required, optional): (Vec<CommandOption>, Vec<CommandOption>) =
        shown.into_iter().partition(|o| o.required);
    let run_cmd = cmd.clone();
    let runnable = online && channel.is_some();
    let blocked = !runnable || (attempted() && !missing.is_empty());
    let channel_name = channel
        .as_ref()
        .map(|(_, name)| name.clone())
        .unwrap_or_default();
    let flagged = missing.clone();
    let fields = move |list: Vec<CommandOption>| {
        rsx! {
            for opt in list {
                {field_block(&opt, values, picked, searches, picker_open, &people, attempted() && flagged.contains(&opt.id))}
            }
        }
    };

    rsx! {
        div { class: "flex flex-col min-h-0 h-full",
            onclick: move |_| picker_open.set(None),
            div { class: "flex items-center gap-1.5 pl-1.5 pr-3 py-2.5 border-b border-[var(--border)] shrink-0",
                button {
                    class: "w-11 h-11 shrink-0 flex items-center justify-center rounded-xl text-[var(--text)] hover:bg-white/[0.04] [&>svg]:w-[22px] [&>svg]:h-[22px]",
                    aria_label: crate::i18n::text("Back to {0}", std::slice::from_ref(&bot_name)),
                    onclick: back,
                    dangerous_inner_html: icons::ARROW_LEFT,
                }
                div { class: "flex-1 min-w-0 flex flex-col",
                    span { class: "dxf-display text-lg font-bold text-[var(--text)] truncate", "{cmd.label}" }
                    if !cmd.description.is_empty() {
                        span { class: "text-[12.5px] text-[var(--text-muted)] truncate", "{cmd.description}" }
                    }
                }
            }
            div { class: "flex-1 min-h-0 overflow-y-auto px-[18px] pt-4 pb-[18px] flex flex-col gap-4",
                if !required.is_empty() {
                    {group_heading(crate::i18n::text("Required · {0}", &[required.len().to_string()]))}
                    {fields(required)}
                }
                if !optional.is_empty() {
                    {group_heading(crate::i18n::text("Optional · {0}", &[optional.len().to_string()]))}
                    {fields(optional)}
                }
                if let Some(err) = form_error() {
                    div { class: "text-xs text-[var(--danger)]", {crate::i18n::message(&err)} }
                }
            }
            div { class: "shrink-0 px-[18px] pt-3 pb-4 border-t border-[var(--border)] flex items-center gap-2",
                button {
                    class: "min-h-12 px-4 rounded-[13px] text-sm text-[var(--text-muted)] hover:text-[var(--text)] hover:bg-white/[0.04]",
                    onclick: back,
                    {crate::i18n::text("Cancel", &[])}
                }
                button {
                    class: if blocked { "flex-1 min-h-12 px-3 rounded-[13px] flex items-center justify-center gap-2 text-[14.5px] font-semibold cursor-default [&>span>svg]:w-[18px] [&>span>svg]:h-[18px]" } else { "dxf-cta flex-1 min-h-12 px-3 rounded-[13px] flex items-center justify-center gap-2 text-[14.5px] font-semibold [&>span>svg]:w-[18px] [&>span>svg]:h-[18px]" },
                    style: if blocked { "background: var(--bg2); color: var(--text-dim);" } else { "" },
                    disabled: !runnable,
                    aria_disabled: if blocked { "true" } else { "false" },
                    onclick: move |_| {
                        let Some((channel_id, _)) = channel.clone() else { return };
                        if !missing.is_empty() {
                            attempted.set(true);
                            return;
                        }
                        match build_args(&run_cmd, &values.read(), &picked.read()) {
                            Ok(args) => {
                                gateway.send(ClientMessage::InvokeCommand {
                                    guild_id,
                                    channel_id,
                                    bot_pubkey: form.bot_pubkey.clone(),
                                    command: run_cmd.id.clone(),
                                    args,
                                    parent: None,
                                });
                                confirm_sent(sent, run_cmd.id.clone());
                                state.write().command_form = None;
                            }
                            Err(e) => form_error.set(Some(e)),
                        }
                    },
                    span { class: "flex", dangerous_inner_html: icons::PLAY }
                    if runnable { {crate::i18n::text("Run in #{0}", std::slice::from_ref(&channel_name))} } else { {crate::i18n::text("Run", &[])} }
                }
            }
        }
    }
}

fn is_empty(
    opt: &CommandOption,
    values: &HashMap<String, String>,
    picked: &HashMap<String, Vec<String>>,
) -> bool {
    match opt.kind {
        OptionKind::Members { .. } => picked.get(&opt.id).is_none_or(Vec::is_empty),
        _ => values.get(&opt.id).is_none_or(|v| v.trim().is_empty()),
    }
}

fn group_heading(text: String) -> Element {
    rsx! {
        div { class: "{SECTION} flex items-center gap-2.5",
            "{text}"
            span { class: "flex-1 h-px bg-[var(--border)]" }
        }
    }
}

/// How many people a members field takes, said next to its label.
fn members_hint(min: u8, max: u8) -> String {
    if min == max {
        crate::i18n::text("pick {0}", &[max.to_string()])
    } else if min <= 1 {
        crate::i18n::text("up to {0}", &[max.to_string()])
    } else {
        crate::i18n::text("{0}–{1} people", &[min.to_string(), max.to_string()])
    }
}

fn field_block(
    opt: &CommandOption,
    values: Signal<HashMap<String, String>>,
    picked: Signal<HashMap<String, Vec<String>>>,
    searches: Signal<HashMap<String, String>>,
    picker_open: Signal<Option<String>>,
    people: &[Person],
    missing: bool,
) -> Element {
    let hint = match opt.kind {
        OptionKind::Members { min, max } => Some(members_hint(min, max)),
        OptionKind::Integer { min, max } => Some(format!("{min}–{max}")),
        _ => None,
    };
    let error = match opt.kind {
        OptionKind::Members { .. } => crate::i18n::text("Pick someone to run this", &[]),
        _ => crate::i18n::text("Fill this in to run it", &[]),
    };
    rsx! {
        div { key: "{opt.id}", class: "flex flex-col gap-2",
            div { class: "flex flex-col gap-[3px]",
                div { class: "flex items-baseline justify-between gap-2",
                    span { class: "text-[13.5px] font-semibold text-[var(--text)]", "{opt.label}" }
                    if let Some(hint) = hint {
                        span { class: "font-mono text-[10.5px] text-[var(--text-dim)] whitespace-nowrap", "{hint}" }
                    }
                }
                if !opt.description.is_empty() {
                    span { class: "text-[12.5px] leading-snug text-[var(--text-muted)]", "{opt.description}" }
                }
            }
            {field(opt, values, picked, searches, picker_open, people, missing)}
            if missing {
                span { class: "flex items-center gap-1.5 text-xs text-[var(--danger)]",
                    span { class: "flex w-[15px] h-[15px] [&>svg]:w-full [&>svg]:h-full", dangerous_inner_html: icons::ALERT }
                    "{error}"
                }
            }
        }
    }
}

fn field(
    opt: &CommandOption,
    mut values: Signal<HashMap<String, String>>,
    picked: Signal<HashMap<String, Vec<String>>>,
    searches: Signal<HashMap<String, String>>,
    picker_open: Signal<Option<String>>,
    people: &[Person],
    missing: bool,
) -> Element {
    let id = opt.id.clone();
    let current = values.read().get(&id).cloned().unwrap_or_default();
    match opt.kind.clone() {
        OptionKind::Text { max_len } => rsx! {
            input {
                class: FIELD,
                maxlength: max_len as i64,
                value: "{current}",
                oninput: move |e| { values.write().insert(id.clone(), e.value()); },
            }
        },
        OptionKind::Integer { min, max } => stepper(id, &opt.label, min, max, current, values),
        // The select is invisible over a box we draw: WebKit pins a select's text to its top.
        OptionKind::Choice { choices } => {
            let shown = choices
                .iter()
                .find(|c| c.value == current)
                .map_or_else(|| "—".to_string(), |c| c.label.clone());
            rsx! {
                div { class: "relative flex items-center gap-2 h-10 px-3 rounded-[13px] bg-[var(--panel-solid)] border border-[var(--border)] focus-within:border-[var(--accent)] transition-colors",
                    span { class: "flex-1 min-w-0 truncate text-sm text-[var(--text)]", "{shown}" }
                    span { class: "pointer-events-none flex w-4 h-4 shrink-0 rotate-90 text-[var(--text-muted)] [&>svg]:w-full [&>svg]:h-full", dangerous_inner_html: icons::CHEVRON_RIGHT }
                    select {
                        class: "absolute inset-0 w-full h-full opacity-0 cursor-pointer",
                        aria_label: "{opt.label}",
                        value: "{current}",
                        onchange: move |e| { values.write().insert(id.clone(), e.value()); },
                        if !opt.required {
                            option { value: "", "—" }
                        }
                        for c in choices.iter() {
                            option { key: "{c.value}", value: "{c.value}", selected: c.value == current, "{c.label}" }
                        }
                    }
                }
            }
        }
        OptionKind::Members { max, .. } => {
            member_picker(id, max, picked, searches, picker_open, people, missing)
        }
    }
}

/// − and + around the number, which can still be typed; an empty field reads "—".
fn stepper(
    id: String,
    label: &str,
    min: i64,
    max: i64,
    current: String,
    mut values: Signal<HashMap<String, String>>,
) -> Element {
    let now = current.trim().parse::<i64>().ok();
    let next = move |delta: i64| match now {
        Some(n) => (n + delta).clamp(min, max),
        None => min,
    };
    let (id_down, id_up, id_typed) = (id.clone(), id.clone(), id);
    let negative = min < 0;
    const STEP: &str = "w-10 h-10 shrink-0 flex items-center justify-center rounded-[13px] border border-[var(--border)] text-[var(--text-muted)] enabled:hover:text-[var(--text)] enabled:hover:border-[var(--accent)] disabled:opacity-40 [&>svg]:w-5 [&>svg]:h-5";
    rsx! {
        div { class: "flex items-center gap-1.5",
            button {
                class: STEP,
                aria_label: crate::i18n::text("Decrease {0}", &[label.to_string()]),
                disabled: now.is_none_or(|n| n <= min),
                onclick: move |_| { values.write().insert(id_down.clone(), next(-1).to_string()); },
                dangerous_inner_html: icons::MINUS,
            }
            input {
                class: "flex-1 min-w-0 h-10 rounded-[13px] bg-[var(--panel-solid)] border border-[var(--border)] focus:border-[var(--accent)] text-center font-mono text-[15px] text-[var(--text)] placeholder:text-[var(--text-dim)] outline-none",
                inputmode: "numeric",
                placeholder: "—",
                value: "{current}",
                onkeydown: move |e| {
                    if !number_key(&e.key(), e.modifiers(), negative) {
                        e.prevent_default();
                    }
                },
                // A paste or a drop skips the key filter.
                oninput: move |e| { values.write().insert(id_typed.clone(), digits_only(&e.value(), negative)); },
            }
            button {
                class: STEP,
                aria_label: crate::i18n::text("Increase {0}", &[label.to_string()]),
                disabled: now.is_some_and(|n| n >= max),
                onclick: move |_| { values.write().insert(id_up.clone(), next(1).to_string()); },
                dangerous_inner_html: icons::PLUS,
            }
        }
    }
}

/// Picked people as chips in the field with a search beside them; the list under it
/// stays open while people are added, until the ✕, Escape, a click outside or a full field.
fn member_picker(
    id: String,
    max: u8,
    picked: Signal<HashMap<String, Vec<String>>>,
    mut searches: Signal<HashMap<String, String>>,
    mut picker_open: Signal<Option<String>>,
    people: &[Person],
    missing: bool,
) -> Element {
    let chosen = picked.read().get(&id).cloned().unwrap_or_default();
    let needle = searches.read().get(&id).cloned().unwrap_or_default();
    let open = picker_open.read().as_deref() == Some(id.as_str());
    let full = chosen.len() >= max as usize && max > 1;
    let chips: Vec<Person> = chosen
        .iter()
        .filter_map(|k| people.iter().find(|p| &p.pubkey == k).cloned())
        .collect();
    let matches: Vec<Person> = people
        .iter()
        .filter(|p| !chosen.contains(&p.pubkey) && person_matches(p, &needle))
        .take(PICKER_ROWS)
        .cloned()
        .collect();
    let border = if missing {
        "border-[var(--danger)]"
    } else if open {
        "border-[var(--accent)]"
    } else {
        "border-[var(--border)]"
    };
    let first = matches.first().map(|p| p.pubkey.clone());
    let (id_input, id_focus, id_click, id_enter) = (id.clone(), id.clone(), id.clone(), id.clone());
    rsx! {
        div { class: "flex flex-col gap-2",
            onclick: move |e| e.stop_propagation(),
            div { class: "flex flex-wrap items-center gap-1.5 min-h-10 px-2 py-[3px] rounded-[13px] bg-[var(--panel-solid)] border {border} transition-colors",
                for p in chips {
                    {
                        let id = id.clone();
                        let pk = p.pubkey.clone();
                        rsx! {
                            span { key: "{p.pubkey}", class: "flex items-center gap-1.5 p-[3px] rounded-[10px]", style: "background: var(--bg2);",
                                super::profiles::Avatar { pubkey: p.pubkey.clone(), name: p.name.clone(), size: "w-6 h-6 rounded-md", text: "text-[10px]" }
                                span { class: "text-[13px] text-[var(--text)]", "{p.name}" }
                                button {
                                    class: "w-6 h-6 flex items-center justify-center rounded-md text-[var(--text-muted)] hover:text-[var(--text)] hover:bg-white/[0.06] [&>svg]:w-3.5 [&>svg]:h-3.5",
                                    aria_label: crate::i18n::text("Remove {0}", std::slice::from_ref(&p.name)),
                                    onclick: move |_| {
                                        let mut picked = picked;
                                        if let Some(list) = picked.write().get_mut(&id) {
                                            list.retain(|k| k != &pk);
                                        }
                                    },
                                    dangerous_inner_html: icons::CLOSE,
                                }
                            }
                        }
                    }
                }
                label { class: "flex-1 min-w-[110px] flex items-center gap-1.5 pl-1 text-[var(--text-dim)]",
                    span { class: "flex w-[18px] h-[18px] shrink-0 [&>svg]:w-full [&>svg]:h-full", dangerous_inner_html: icons::SEARCH }
                    input {
                        class: "flex-1 min-w-0 h-8 bg-transparent outline-none text-[13px] text-[var(--text)] placeholder:text-[var(--text-dim)] disabled:opacity-50",
                        placeholder: crate::i18n::text("Search by name or npub", &[]),
                        disabled: full,
                        value: "{needle}",
                        onfocus: move |_| picker_open.set(Some(id_focus.clone())),
                        // Focus stays here after a pick, so a click is how the list comes back.
                        onclick: move |_| picker_open.set(Some(id_click.clone())),
                        oninput: move |e| {
                            searches.write().insert(id_input.clone(), e.value());
                            picker_open.set(Some(id_input.clone()));
                        },
                        onkeydown: move |e| match e.key() {
                            Key::Escape => picker_open.set(None),
                            Key::Enter if open => {
                                e.prevent_default();
                                if let Some(pk) = first.clone() {
                                    pick_member(&id_enter, &pk, max, picked, searches, picker_open);
                                }
                            }
                            _ => {}
                        },
                    }
                }
            }
            // In the form's flow, not over it: an open list pushes the fields below down.
            if open {
                div { class: "flex flex-col rounded-xl border border-[var(--border)] bg-[var(--panel-solid)]",
                    div { class: "flex items-center justify-between pl-3 pr-1 pt-1",
                        span { class: "text-[11px] text-[var(--text-dim)]",
                            if matches.is_empty() { {crate::i18n::text("No one matches", &[])} } else { {crate::i18n::text("Add people", &[])} }
                        }
                        button {
                            class: "w-7 h-7 flex items-center justify-center rounded-lg text-[var(--text-muted)] hover:text-[var(--text)] hover:bg-white/[0.06] [&>svg]:w-4 [&>svg]:h-4",
                            aria_label: crate::i18n::text("Close list", &[]),
                            title: crate::i18n::text("Close list", &[]),
                            onmousedown: move |e| e.prevent_default(),
                            onclick: move |_| picker_open.set(None),
                            dangerous_inner_html: icons::CLOSE,
                        }
                    }
                    div { class: "max-h-48 overflow-y-auto pb-1",
                    for p in matches {
                        {
                            let id = id.clone();
                            let pk = p.pubkey.clone();
                            let short = crate::identity::truncate_pubkey(&p.npub);
                            rsx! {
                                button {
                                    key: "{p.pubkey}",
                                    class: "w-full text-left px-3 py-1.5 flex items-center gap-2 text-[13px] text-[var(--text)] hover:bg-white/[0.04]",
                                    // The search keeps focus, so the next name can be typed straight away.
                                    onmousedown: move |e| e.prevent_default(),
                                    onclick: move |_| pick_member(&id, &pk, max, picked, searches, picker_open),
                                    super::profiles::Avatar { pubkey: p.pubkey.clone(), name: p.name.clone(), size: "w-6 h-6 rounded-md", text: "text-[10px]" }
                                    span { class: "flex-1 truncate", "{p.name}" }
                                    span { class: "font-mono text-[10px] text-[var(--text-dim)]", "{short}" }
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

/// Adds `pk` to the field (or replaces it when the field takes one) and clears the search;
/// the list stays open for the next person until the field is full.
fn pick_member(
    id: &str,
    pk: &str,
    max: u8,
    mut picked: Signal<HashMap<String, Vec<String>>>,
    mut searches: Signal<HashMap<String, String>>,
    mut picker_open: Signal<Option<String>>,
) {
    let mut all = picked.write();
    let list = all.entry(id.to_string()).or_default();
    if max == 1 {
        *list = vec![pk.to_string()];
    } else if list.len() < max as usize && !list.iter().any(|k| k == pk) {
        list.push(pk.to_string());
    }
    let done = max == 1 || list.len() >= max as usize;
    drop(all);
    searches.write().remove(id);
    if done {
        picker_open.set(None);
    }
}

/// Whether a key may reach a number field: digits, editing and moving, and shortcuts.
fn number_key(key: &Key, mods: Modifiers, negative: bool) -> bool {
    if mods.ctrl() || mods.meta() {
        return true;
    }
    match key {
        Key::Character(c) => c
            .chars()
            .all(|ch| ch.is_ascii_digit() || (negative && ch == '-')),
        _ => true,
    }
}

fn digits_only(typed: &str, negative: bool) -> String {
    let typed = typed.trim();
    let sign = if negative && typed.starts_with('-') {
        "-"
    } else {
        ""
    };
    let digits: String = typed.chars().filter(char::is_ascii_digit).collect();
    format!("{sign}{digits}")
}

/// A bot's private answers in this channel, below the messages. Only this
/// session has them: the server never stored them.
#[component]
pub fn CommandNotes(channel_id: Id) -> Element {
    let mut state = use_app_state();
    let notes: Vec<(Id, String, String)> = {
        let s = state.read();
        s.command_notes
            .iter()
            .filter(|n| n.channel_id == channel_id)
            .map(|n| {
                (
                    n.invocation_id,
                    s.display_name(&n.bot_pubkey),
                    n.content.clone(),
                )
            })
            .collect()
    };
    rsx! {
        for (id, bot, content) in notes {
            div {
                key: "{id}",
                class: "dxf-fade mt-2 rounded-lg border border-dashed border-[var(--border)] px-3 py-2",
                div { class: "flex items-center gap-2",
                    span { class: "font-semibold text-[var(--accent)] text-xs", "{bot}" }
                    span { class: "text-[10px] uppercase tracking-wider text-[var(--text-dim)]", {crate::i18n::text("only you can see this", &[])} }
                    button {
                        class: "ml-auto text-[10px] uppercase tracking-wider text-[var(--text-dim)] hover:text-[var(--text)]",
                        onclick: move |_| state.write().command_notes.retain(|n| n.invocation_id != id),
                        {crate::i18n::text("Dismiss", &[])}
                    }
                }
                div { class: "mt-1 text-sm text-[var(--text)] whitespace-pre-wrap break-words", "{content}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{digits_only, members_hint, number_key};
    use dioxus::prelude::{Key, Modifiers};

    #[test]
    fn a_number_field_takes_digits_and_a_sign_only_where_the_range_goes_below_zero() {
        let key = |c: &str| Key::Character(c.into());
        assert!(number_key(&key("7"), Modifiers::empty(), false));
        assert!(!number_key(&key("a"), Modifiers::empty(), false));
        assert!(!number_key(&key("-"), Modifiers::empty(), false));
        assert!(number_key(&key("-"), Modifiers::empty(), true));
        assert!(number_key(&Key::Backspace, Modifiers::empty(), false));
        assert!(number_key(&key("v"), Modifiers::META, false), "paste");
        assert_eq!(digits_only(" 1a2b3 ", false), "123");
        assert_eq!(digits_only("-4x", false), "4");
        assert_eq!(digits_only("-4x", true), "-4");
        assert_eq!(digits_only("abc", true), "");
    }

    #[test]
    fn a_members_field_says_how_many_people_it_takes() {
        assert_eq!(members_hint(1, 1), "pick 1");
        assert_eq!(members_hint(2, 2), "pick 2");
        assert_eq!(members_hint(1, 7), "up to 7");
        assert_eq!(members_hint(0, 5), "up to 5");
        assert_eq!(members_hint(2, 5), "2–5 people");
    }
}
