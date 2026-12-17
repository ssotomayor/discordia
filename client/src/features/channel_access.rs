//! Mounted at the workspace root: the channel list is a grid panel, and a
//! raised one traps `position: fixed` children (trap 22).

use dioxus::prelude::*;

use crate::protocol::{
    Channel, ChannelAccess, ChannelKind, ClientMessage, Leveling, MAX_ACCESS_USERS, Permission,
};
use crate::state::{use_app_state, use_gateway};

#[component]
pub fn ChannelAccessHost() -> Element {
    let state = use_app_state();
    let open = state
        .read()
        .channel_access_open
        .and_then(|cid| state.read().channels.iter().find(|c| c.id == cid).cloned());
    // A one-element list, so opening another channel remounts the drafts (trap 6).
    rsx! {
        for channel in open {
            ChannelAccessDialog { key: "{channel.id}", channel }
        }
    }
}

/// Why a locked voice channel kept us out. Read when shown, so a role or
/// rank gained meanwhile changes it.
#[component]
pub fn LockedChannelNotice() -> Element {
    let mut state = use_app_state();
    let shown = {
        let s = state.read();
        s.locked_channel
            .and_then(|cid| s.channels.iter().find(|c| c.id == cid))
            .map(|c| (c.name.clone(), s.entry_refusal(c)))
    };
    let Some((name, needs)) = shown else {
        return rsx! {};
    };
    let close = move |_| state.write().locked_channel = None;
    let lines = needs.map(|n| n.lines()).unwrap_or_default();
    rsx! {
        div {
            class: "dxf-backdrop-in fixed inset-0 z-[70] flex items-center justify-center bg-black/50 p-6",
            onclick: close,
            div {
                class: "dxf-modal-in w-[360px] max-w-full flex flex-col bg-[var(--panel-solid)] border border-[var(--border)] rounded-lg shadow-xl overflow-hidden",
                "data-dxf-steady": "true",
                role: "alertdialog",
                onclick: move |e: MouseEvent| e.stop_propagation(),
                div { class: "px-4 py-3 border-b border-[var(--border)] flex items-center gap-2",
                    span { "🔒" }
                    h3 { class: "text-sm font-medium text-[var(--accent-strong)] flex-1 truncate",
                        {crate::i18n::text("{0} is locked", &[name])}
                    }
                }
                div { class: "p-4 space-y-2 text-sm text-[var(--text)]",
                    if lines.is_empty() {
                        div { {crate::i18n::text("You can join it now.", &[])} }
                    }
                    for (i, line) in lines.into_iter().enumerate() {
                        div { key: "{i}", class: "space-y-2",
                            if i > 0 {
                                div { class: "text-[10px] uppercase tracking-wider text-[var(--text-dim)]",
                                    {crate::i18n::text("or", &[])}
                                }
                            }
                            div { "{line}" }
                        }
                    }
                }
                div { class: "px-3 py-2.5 border-t border-[var(--border)] flex justify-end",
                    button {
                        class: "dxf-cta",
                        autofocus: true,
                        onclick: close,
                        {crate::i18n::text("OK", &[])}
                    }
                }
            }
        }
    }
}

#[component]
fn ChannelAccessDialog(channel: Channel) -> Element {
    let mut state = use_app_state();
    let gateway = use_gateway();
    let guild_id = channel.guild_id;
    let channel_id = channel.id;

    let voice = channel.kind == ChannelKind::Voice;
    let mut mode = use_signal(|| match &channel.access {
        None => Mode::Everyone,
        Some(a) if a.visible => Mode::Locked,
        Some(_) => Mode::Hidden,
    });
    let mut roles = use_signal(|| channel.access.clone().unwrap_or_default().roles);
    let mut users = use_signal(|| channel.access.clone().unwrap_or_default().users);
    let min_level = use_signal(|| channel.access.as_ref().and_then(|a| a.min_level));
    let mut filter = use_signal(String::new);
    let leveling = state.read().leveling_of(guild_id);
    let restricted = mode() != Mode::Everyone;

    let guild_roles = state.read().roles_of(guild_id).to_vec();
    let managers_note = state.read().can(guild_id, Permission::ManageChannels);
    let people: Vec<(String, String)> = {
        let s = state.read();
        let needle = filter().trim().to_lowercase();
        let mut v: Vec<(String, String)> = s
            .members
            .iter()
            .filter(|m| m.guild_id == guild_id && !m.bot)
            .map(|m| (m.user.pubkey.clone(), s.display_name(&m.user.pubkey)))
            .filter(|(pk, name)| {
                needle.is_empty()
                    || name.to_lowercase().contains(&needle)
                    || pk.starts_with(&needle)
            })
            .collect();
        // The chosen first, so a long member list never hides who is already in.
        v.sort_by(|a, b| {
            let (ia, ib) = (users.read().contains(&a.0), users.read().contains(&b.0));
            ib.cmp(&ia)
                .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
        });
        v
    };
    let chosen = users.read().len();

    let close = move |_| state.write().channel_access_open = None;
    let save = {
        let gateway = gateway.clone();
        move |_| {
            let visible = mode() == Mode::Locked;
            let access = (mode() != Mode::Everyone).then(|| ChannelAccess {
                roles: roles(),
                users: users(),
                visible,
                min_level: min_level().filter(|_| visible),
            });
            gateway.send(ClientMessage::SetChannelAccess { channel_id, access });
            state.write().channel_access_open = None;
        }
    };

    rsx! {
        div {
            class: "dxf-backdrop-in fixed inset-0 z-[70] flex items-center justify-center bg-black/50 p-6",
            onclick: close,
            div {
                class: "dxf-modal-in w-[480px] max-w-full max-h-full flex flex-col bg-[var(--panel-solid)] border border-[var(--border)] rounded-lg shadow-xl overflow-hidden",
                "data-dxf-steady": "true",
                onclick: move |e: MouseEvent| e.stop_propagation(),
                div { class: "px-4 py-3 border-b border-[var(--border)] flex items-center shrink-0",
                    h3 { class: "text-sm font-medium text-[var(--accent-strong)] flex-1 truncate", {crate::i18n::text("Who can see {0}", &[(channel . name).to_string()])} }
                    button {
                        class: "text-[var(--text-dim)] hover:text-[var(--text)] text-lg leading-none",
                        onclick: close,
                        "✕"
                    }
                }
                div { class: "flex-1 overflow-y-auto p-4 space-y-3",
                    label { class: "flex items-center gap-2 text-xs text-[var(--text)] cursor-pointer select-none",
                        input {
                            r#type: "radio",
                            checked: mode() == Mode::Everyone,
                            onchange: move |_| mode.set(Mode::Everyone),
                        }
                        {crate::i18n::text("Everyone in the guild", &[])}
                    }
                    label { class: "flex items-center gap-2 text-xs text-[var(--text)] cursor-pointer select-none",
                        input {
                            r#type: "radio",
                            checked: mode() == Mode::Hidden,
                            onchange: move |_| mode.set(Mode::Hidden),
                        }
                        {crate::i18n::text("Only the roles and people below", &[])}
                    }
                    if voice {
                        label { class: "flex items-center gap-2 text-xs text-[var(--text)] cursor-pointer select-none",
                            input {
                                r#type: "radio",
                                checked: mode() == Mode::Locked,
                                onchange: move |_| mode.set(Mode::Locked),
                            }
                            {crate::i18n::text("Everyone sees it; only the roles, people or rank below can join", &[])}
                        }
                    }
                    if mode() == Mode::Hidden {
                        div { class: "text-[10px] text-[var(--text-dim)]",
                            {crate::i18n::text("Everyone else never sees the channel or who is in it. Anyone who can manage channels always sees it", &[])}
                            if managers_note { {crate::i18n::text(", you included.", &[])} } else { "." }
                        }
                    }
                    if mode() == Mode::Locked {
                        div { class: "text-[10px] text-[var(--text-dim)]",
                            {crate::i18n::text("Everyone sees the channel and who is in it. Anyone else who tries to join is told what it asks for. Anyone who can manage channels can always join", &[])}
                            if managers_note { {crate::i18n::text(", you included.", &[])} } else { "." }
                        }
                        RankPicker { leveling: leveling.clone(), min_level }
                    }
                    if restricted {
                        div {
                            div { class: "text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1", {crate::i18n::text("Roles", &[])} }
                            if guild_roles.is_empty() {
                                div { class: "text-xs text-[var(--text-dim)]", {crate::i18n::text("This guild has no roles yet.", &[])} }
                            }
                            for role in guild_roles.iter().cloned() {
                                {
                                    let rid = role.id;
                                    let on = roles.read().contains(&rid);
                                    rsx! {
                                        label {
                                            key: "{rid}",
                                            class: "flex items-center gap-2 py-0.5 text-xs text-[var(--text)] cursor-pointer select-none",
                                            input {
                                                r#type: "checkbox",
                                                checked: on,
                                                onchange: move |_| toggle(&mut roles, rid),
                                            }
                                            span {
                                                style: role.color.as_deref().map(|c| format!("color: {c};")).unwrap_or_default(),
                                                "{role.name}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div {
                            div { class: "flex items-center gap-2 mb-1",
                                div { class: "text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)] flex-1", {crate::i18n::text("People", &[])} }
                                div { class: "text-[10px] text-[var(--text-dim)]", {crate::i18n::text("{0} chosen", &[(chosen).to_string()])} }
                            }
                            input {
                                class: "w-full mb-1.5 bg-transparent border border-[var(--border)] focus:border-[var(--accent)] rounded px-2 py-1 text-xs text-[var(--text)] outline-none",
                                placeholder: crate::i18n::text("Find a member by name or key…", &[]),
                                value: "{filter}",
                                oninput: move |e| filter.set(e.value()),
                            }
                            div { class: "max-h-56 overflow-y-auto",
                                for (pk, name) in people.into_iter() {
                                    {
                                        let on = users.read().contains(&pk);
                                        let full = !on && chosen >= MAX_ACCESS_USERS;
                                        let short = crate::identity::truncate_pubkey(&pk);
                                        let key = pk.clone();
                                        rsx! {
                                            label {
                                                key: "{key}",
                                                class: "flex items-center gap-2 py-0.5 text-xs text-[var(--text)] cursor-pointer select-none",
                                                input {
                                                    r#type: "checkbox",
                                                    checked: on,
                                                    disabled: full,
                                                    onchange: move |_| toggle(&mut users, pk.clone()),
                                                }
                                                span { class: "truncate flex-1", "{name}" }
                                                span { class: "font-mono text-[10px] text-[var(--text-dim)]", "{short}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "px-3 py-2.5 border-t border-[var(--border)] flex items-center justify-end gap-2 shrink-0",
                    button {
                        class: "dxf-btn-quiet",
                        onclick: close,
                        {crate::i18n::text("Cancel", &[])}
                    }
                    button {
                        class: "dxf-cta",
                        onclick: save,
                        {crate::i18n::text("Save", &[])}
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Everyone,
    Hidden,
    Locked,
}

/// A guild with ranks picks one by name; one without asks for a level.
#[component]
fn RankPicker(leveling: Leveling, min_level: Signal<Option<u32>>) -> Element {
    let ranked = !leveling.tiers.is_empty();
    let current = min_level().map(|l| l.to_string()).unwrap_or_default();
    let pick = move |e: FormEvent| {
        min_level.set(e.value().trim().parse::<u32>().ok().filter(|l| *l > 0));
    };
    rsx! {
        div {
            div { class: "text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1",
                if ranked { {crate::i18n::text("Rank", &[])} } else { {crate::i18n::text("Level", &[])} }
            }
            if !leveling.enabled {
                div { class: "text-[10px] text-[var(--text-dim)] mb-1",
                    {crate::i18n::text("Leveling is off in this guild, so nobody is earning toward this.", &[])}
                }
            }
            if ranked {
                select {
                    class: "w-full bg-[var(--panel-solid)] border border-[var(--border)] rounded px-2 py-1 text-xs text-[var(--text)] outline-none",
                    value: "{current}",
                    onchange: pick,
                    option { value: "", selected: current.is_empty(), {crate::i18n::text("No rank needed", &[])} }
                    for (i, tier) in leveling.tiers.iter().enumerate() {
                        option {
                            key: "{i}",
                            value: "{i + 1}",
                            selected: current == (i + 1).to_string(),
                            "{tier.name}"
                        }
                    }
                }
            } else {
                input {
                    class: "w-24 bg-transparent border border-[var(--border)] focus:border-[var(--accent)] rounded px-2 py-1 text-xs text-[var(--text)] outline-none",
                    r#type: "number",
                    min: "1",
                    placeholder: crate::i18n::text("None", &[]),
                    value: "{current}",
                    oninput: pick,
                }
            }
        }
    }
}

fn toggle<T: PartialEq + 'static>(list: &mut Signal<Vec<T>>, item: T) {
    let mut v = list.write();
    match v.iter().position(|x| *x == item) {
        Some(i) => {
            v.remove(i);
        }
        None => v.push(item),
    }
}
