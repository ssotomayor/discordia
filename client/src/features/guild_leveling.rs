//! The guild settings section for experience: what earns it, where, and what
//! the results are called.
//!
//! Its own file because the dialog that holds it is already long, and its own
//! *component* rather than its own dialog because everything in there saves
//! through one button — so the draft lives in the parent and this only edits it.

use dioxus::prelude::*;

use crate::protocol::{Channel, ChannelKind, Id, LevelUpPost, Leveling};
use crate::state::use_app_state;

const FIELD: &str = "w-16 bg-transparent border border-[var(--edge)] focus:border-[var(--accent)] rounded px-2 py-1 text-xs text-[var(--text)] outline-none transition-colors";
const HEADING: &str =
    "text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1.5";
const HINT: &str = "text-[10px] text-[var(--text-dim)] mt-1";

/// `draft` is the parent's, so the dialog's one Save sees every edit made here.
#[component]
pub fn LevelingEditor(guild_id: Id, draft: Signal<Leveling>) -> Element {
    let state = use_app_state();

    let (channels, any_hidden): (Vec<Channel>, bool) =
        crate::guild_settings_form::earning_channels(&state.read(), guild_id);

    let enabled = draft.read().enabled;

    rsx! {
        div { class: "border-t border-[var(--border)] pt-3",
            div { class: HEADING, {crate::i18n::text("Levels", &[])} }

            label { class: "flex items-center gap-2 text-xs text-[var(--text)] cursor-pointer select-none",
                input {
                    r#type: "checkbox",
                    checked: enabled,
                    onchange: move |e| draft.write().enabled = e.checked(),
                }
                span { {crate::i18n::text("Members earn experience here", &[])} }
            }

            if enabled {
                div { class: "mt-3",
                    div { class: HEADING, {crate::i18n::text("Earned by", &[])} }
                    AmountRow {
                        label: crate::i18n::text("Sending a message", &[]),
                        value: draft.read().per_message,
                        onset: move |v| draft.write().per_message = v,
                    }
                    AmountRow {
                        label: crate::i18n::text("Adding a reaction", &[]),
                        value: draft.read().per_reaction,
                        onset: move |v| draft.write().per_reaction = v,
                    }
                    AmountRow {
                        label: crate::i18n::text("Each minute in voice", &[]),
                        value: draft.read().per_voice_minute,
                        onset: move |v| draft.write().per_voice_minute = v,
                    }
                    div { class: "flex items-center gap-2 mt-1.5",
                        span { class: "text-xs text-[var(--text-muted)] flex-1", {crate::i18n::text("Cooldown between awards", &[])} }
                        input {
                            class: FIELD,
                            r#type: "number",
                            min: "0",
                            max: "{crate::protocol::MAX_XP_COOLDOWN}",
                            value: "{draft.read().cooldown_secs}",
                            oninput: move |e| {
                                let v = e.value().trim().parse::<u32>().unwrap_or(0);
                                draft.write().cooldown_secs = v.min(crate::protocol::MAX_XP_COOLDOWN);
                            },
                        }
                        span { class: "text-xs text-[var(--text-muted)] w-16", {crate::i18n::text("seconds", &[])} }
                    }
                    div { class: HINT,
                        {crate::i18n::text("Zero pays out every time. Voice ignores this — a minute is already the gap.", &[])}
                    }
                }

                div { class: "mt-3",
                    div { class: HEADING, {crate::i18n::text("Earned in", &[])} }
                    if channels.is_empty() {
                        div { class: "text-xs text-[var(--text-dim)]", {crate::i18n::text("No channels yet.", &[])} }
                    }
                    div { class: "max-h-32 overflow-y-auto",
                        for c in channels.iter().cloned() {
                            {
                                let cid = c.id;
                                let picked = draft.read().channels.contains(&cid);
                                rsx! {
                                    label {
                                        key: "{cid}",
                                        class: "flex items-center gap-2 py-0.5 text-xs text-[var(--text)] cursor-pointer select-none",
                                        input {
                                            r#type: "checkbox",
                                            checked: picked,
                                            onchange: move |_| {
                                                let mut d = draft.write();
                                                match d.channels.iter().position(|x| *x == cid) {
                                                    Some(i) => { d.channels.remove(i); }
                                                    None => d.channels.push(cid),
                                                }
                                            },
                                        }
                                        span { class: "truncate",
                                            if matches!(c.kind, ChannelKind::Voice) { "🔊 " } else { "# " }
                                            "{c.name}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: HINT,
                        if draft.read().channels.is_empty() {
                            {crate::i18n::text("Nothing ticked means every channel earns.", &[])}
                        } else {
                            {crate::i18n::text("Only the ticked channels earn.", &[])}
                        }
                        if any_hidden {
                            " "
                            {crate::i18n::text("Hidden channels never earn.", &[])}
                        }
                    }
                }

                TierEditor { draft, guild_id }

                LevelUpEditor { draft, channels: channels.clone() }

            }
        }
    }
}

#[component]
fn AmountRow(#[props(into)] label: String, value: u32, onset: EventHandler<u32>) -> Element {
    rsx! {
        div { class: "flex items-center gap-2 mt-1.5",
            span { class: "text-xs text-[var(--text-muted)] flex-1", "{label}" }
            input {
                class: FIELD,
                r#type: "number",
                min: "0",
                max: "{crate::protocol::MAX_XP_PER_ACTION}",
                value: "{value}",
                oninput: move |e| {
                    let v = e.value().trim().parse::<u32>().unwrap_or(0);
                    onset.call(v.min(crate::protocol::MAX_XP_PER_ACTION));
                },
            }
            span { class: "text-xs text-[var(--text-muted)] w-16", {crate::i18n::text("xp", &[])} }
        }
    }
}

/// Rows are held in the order they were added and only sorted on save — sorting
/// as someone types turns a half-entered threshold into a jump up the list.
#[component]
fn TierEditor(draft: Signal<Leveling>, guild_id: Id) -> Element {
    let tiers = draft.read().tiers.clone();
    let full = tiers.len() >= crate::protocol::MAX_TIERS;

    rsx! {
        div { class: "mt-3",
            div { class: "flex items-center gap-2 mb-1.5",
                div { class: "text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)] flex-1",
                    {crate::i18n::text("Rank names", &[])}
                }
                div { class: "text-[10px] text-[var(--text-dim)]",
                    "{tiers.len()}/{crate::protocol::MAX_TIERS}"
                }
            }
            if tiers.is_empty() {
                div { class: "text-xs text-[var(--text-dim)] mb-1.5",
                    {crate::i18n::text("No names yet — members show as Lv1, Lv2 and so on.", &[])}
                }
            }
            for (i, t) in tiers.iter().cloned().enumerate() {
                div { key: "{i}", class: "flex items-center gap-2 py-0.5",
                    input {
                        class: FIELD,
                        r#type: "number",
                        min: "0",
                        value: "{t.xp}",
                        oninput: move |e| {
                            let v = e.value().trim().parse::<u64>().unwrap_or(0);
                            if let Some(row) = draft.write().tiers.get_mut(i) {
                                row.xp = v;
                            }
                        },
                    }
                    span { class: "text-[10px] text-[var(--text-dim)] shrink-0", {crate::i18n::text("xp", &[])} }
                    input {
                        class: "flex-1 min-w-0 bg-transparent border border-[var(--edge)] focus:border-[var(--accent)] rounded px-2 py-1 text-xs text-[var(--text)] outline-none transition-colors",
                        placeholder: crate::i18n::text("Rank name", &[]),
                        maxlength: crate::protocol::MAX_TIER_NAME as i64,
                        value: "{t.name}",
                        oninput: move |e| {
                            let v = e.value();
                            if let Some(row) = draft.write().tiers.get_mut(i) {
                                row.name = v;
                            }
                        },
                    }
                    div { class: "relative shrink-0 flex items-center",
                        crate::features::channels::TopicEmojiPicker {
                            guild_id,
                            current: Some(t.emoji.clone()),
                            title: crate::i18n::text("Emoji shown beside this rank's members", &[]),
                            on_pick: move |emoji: String| {
                                if let Some(row) = draft.write().tiers.get_mut(i) {
                                    row.emoji = emoji;
                                }
                            },
                        }
                    }
                    input {
                        r#type: "color",
                        class: "w-7 h-7 rounded border border-[var(--border)] bg-transparent cursor-pointer shrink-0",
                        value: "{t.color.clone().unwrap_or_else(|| \"#e0a06a\".into())}",
                        oninput: move |e| {
                            let v = e.value();
                            if let Some(row) = draft.write().tiers.get_mut(i) {
                                row.color = Some(v);
                            }
                        },
                    }
                    button {
                        class: "text-[10px] uppercase tracking-wider text-[var(--text-dim)] hover:text-[var(--danger)] transition-colors shrink-0",
                        onclick: move |_| {
                            let mut d = draft.write();
                            if i < d.tiers.len() {
                                d.tiers.remove(i);
                            }
                        },
                        {crate::i18n::text("Remove", &[])}
                    }
                }
            }
            if !full {
                button {
                    class: "dxf-btn-quiet dxf-btn-sm mt-1.5",
                    onclick: move |_| {
                        let next = crate::guild_settings_form::next_tier(&draft.read().tiers);
                        draft.write().tiers.push(next);
                    },
                    {crate::i18n::text("+ Rank", &[])}
                }
            }
            div { class: HINT,
                {crate::i18n::text("A member wears the highest rank they have reached. Rows are sorted by threshold when you save, and one without a name is dropped.", &[])}
            }
        }
    }
}

/// `channels` is the earning list; only its text channels can take a post.
#[component]
fn LevelUpEditor(draft: Signal<Leveling>, channels: Vec<Channel>) -> Element {
    let post = draft.read().level_up_post;
    let chosen = match post {
        LevelUpPost::Off => "off".to_string(),
        LevelUpPost::Earned => "earned".to_string(),
        LevelUpPost::Channel(id) => id.to_string(),
    };
    let words = ["{user}", "{level}", "{rank}", "{rankEmoji}"].map(String::from);

    rsx! {
        div { class: "mt-3",
            div { class: HEADING, {crate::i18n::text("Level-up announcement", &[])} }
            select {
                class: "w-full bg-[var(--panel-solid)] text-[var(--text)] border border-[var(--border)] rounded px-2 py-1 text-sm",
                value: chosen,
                onchange: move |e| {
                    draft.write().level_up_post = match e.value().as_str() {
                        "off" => LevelUpPost::Off,
                        "earned" => LevelUpPost::Earned,
                        id => id.parse().map(LevelUpPost::Channel).unwrap_or_default(),
                    };
                },
                option { value: "off", {crate::i18n::text("Don't announce", &[])} }
                option { value: "earned", {crate::i18n::text("Where it was earned", &[])} }
                // The select's `value` is set before looped options exist, so it alone reopens on "off".
                for c in channels.iter().filter(|c| c.kind == ChannelKind::Text) {
                    option { key: "{c.id}", value: "{c.id}", selected: post == LevelUpPost::Channel(c.id), "# {c.name}" }
                }
            }
            if post != LevelUpPost::Off {
                input {
                    class: "w-full mt-1.5 bg-transparent border border-[var(--edge)] focus:border-[var(--accent)] rounded px-2 py-1 text-xs text-[var(--text)] outline-none transition-colors",
                    placeholder: crate::protocol::DEFAULT_LEVEL_UP_MESSAGE,
                    maxlength: crate::protocol::MAX_LEVEL_UP_MESSAGE as i64,
                    value: "{draft.read().level_up_message}",
                    oninput: move |e| draft.write().level_up_message = e.value(),
                }
                div { class: HINT,
                    {crate::i18n::text("{0} mentions the person, {1} is their new level, {2} their rank and {3} its emoji.", &words)}
                    if post == LevelUpPost::Earned {
                        " "
                        {crate::i18n::text("A minute in voice posts in the first text channel.", &[])}
                    }
                    if !draft.read().tiers.is_empty() {
                        " "
                        {crate::i18n::text("With ranks, a post goes out only when someone reaches a new rank, and the level is that rank's number.", &[])}
                    }
                }
            }
        }
    }
}
