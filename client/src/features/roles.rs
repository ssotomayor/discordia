use dioxus::prelude::*;

use crate::protocol::{Id, Permission, Role};
use crate::role_admin;
use crate::state::{use_app_state, use_gateway};

/// A role saves on its own button, not with the guild settings' Save: a role
/// change reaches members at once, as the server applies it.
#[component]
pub fn RolesEditor(guild_id: Id) -> Element {
    let state = use_app_state();
    let gateway = use_gateway();

    let roles: Vec<Role> = use_memo(move || state.read().roles_of(guild_id).to_vec())();
    let is_owner = state.read().is_owner(guild_id);

    let mut editing = use_signal(|| None::<Id>);
    let mut name = use_signal(String::new);
    let mut color = use_signal(|| None::<String>);
    let mut perms = use_signal(Vec::<Permission>::new);
    let mut dragging = use_signal(|| None::<Id>);
    let mut drop_target = use_signal(|| None::<Id>);
    let ids: Vec<Id> = roles.iter().map(|r| r.id).collect();

    let mut reset_form = move || {
        editing.set(None);
        name.set(String::new());
        color.set(None);
        perms.set(Vec::new());
    };

    let mut submit = {
        let gateway = gateway.clone();
        move || {
            if role_admin::save(&gateway, guild_id, editing(), &name(), color(), perms()) {
                reset_form();
            }
        }
    };

    rsx! {
                div { class: "grid grid-cols-2 gap-4 items-start",
                    div {
                        class: "space-y-2",
                        // Pointer drag, not HTML5 DnD: Windows turns HTML5 DnD off
                        // while the wry file-drop handler is installed.
                        onpointerup: {
                            let gateway = gateway.clone();
                            let ids = ids.clone();
                            move |_| {
                                if let (Some(moved), Some(target)) = (dragging(), drop_target()) {
                                    role_admin::reorder(&gateway, guild_id, &ids, moved, target);
                                }
                                dragging.set(None);
                                drop_target.set(None);
                            }
                        },
                        onpointerleave: move |_| {
                            dragging.set(None);
                            drop_target.set(None);
                        },
                        onpointercancel: move |_| {
                            dragging.set(None);
                            drop_target.set(None);
                        },
                        div { class: "text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1.5",
                            {crate::i18n::text("Defined roles", &[])}
                        }
                        if roles.len() > 1 {
                            div { class: "text-[10px] text-[var(--text-dim)] -mt-1",
                                {crate::i18n::text("Drag to reorder. The top role is listed first when members are ordered by role.", &[])}
                            }
                        }
                        if roles.is_empty() {
                            div { class: "text-xs text-[var(--text-dim)] py-2",
                                {crate::i18n::text("No roles yet. Create one below, then assign it from the member list (right-click a member).", &[])}
                            }
                        }
                        for role in roles.iter().cloned() {
                            {
                                let gw_del = gateway.clone();
                                let rid = role.id;
                                let lifted = if dragging() == Some(role.id) { "opacity-40" } else { "" };
                                let r_name = role.name.clone();
                                let r_color = role.color.clone();
                                let r_perms = role.permissions.clone();
                                let selected = editing() == Some(rid);
                                let row_cls = if selected {
                                    "border-[var(--accent)]"
                                } else {
                                    "border-[var(--border)] hover:border-[var(--border-strong)]"
                                };
                                rsx! {
                                    div {
                                        key: "{rid}",
                                        class: "border {row_cls} {lifted} rounded-md p-2.5 flex flex-col gap-1.5 cursor-pointer transition-colors",
                                        onpointerdown: move |e: PointerEvent| {
                                            if e.held_buttons().contains(
                                                dioxus::html::input_data::MouseButton::Primary,
                                            ) {
                                                dragging.set(Some(rid));
                                                drop_target.set(None);
                                            }
                                        },
                                        onpointerenter: move |_| {
                                            if dragging().is_some() {
                                                drop_target.set(Some(rid));
                                            }
                                        },
                                        onclick: move |_| {
                                            editing.set(Some(rid));
                                            name.set(r_name.clone());
                                            color.set(r_color.clone());
                                            perms.set(r_perms.clone());
                                        },
                                        div { class: "flex items-center gap-2",
                                            span {
                                                class: "w-3 h-3 rounded-full shrink-0 border border-[var(--border)]",
                                                style: format!(
                                                    "background-color: {};",
                                                    role.color.as_deref().unwrap_or("transparent")
                                                ),
                                            }
                                            span { class: "text-sm text-[var(--text)] font-medium truncate flex-1",
                                                "{role.name}"
                                            }
                                            button {
                                                class: "text-[10px] uppercase tracking-wider text-[var(--danger)] border border-[var(--danger)]/40 rounded px-2 py-0.5 hover:bg-[var(--danger)]/10 transition-colors",
                                                onclick: move |e| {
                                                    e.stop_propagation();
                                                    role_admin::delete(&gw_del, guild_id, rid);
                                                },
                                                {crate::i18n::text("Delete", &[])}
                                            }
                                        }
                                        div { class: "flex flex-wrap gap-1",
                                            for p in role.permissions.iter().copied().filter(|p| p.on_roles()) {
                                                span { class: "text-[9px] px-1.5 py-px rounded bg-white/[0.04] text-[var(--text-muted)]",
                                                    {crate::i18n::label(p.label())}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "border border-[var(--border)] rounded-md p-3",
                        div { class: "flex items-center mb-1.5",
                            span { class: "text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)] flex-1",
                                if editing().is_some() { {crate::i18n::text("Edit role", &[])} } else { {crate::i18n::text("New role", &[])} }
                            }
                            if editing().is_some() {
                                button {
                                    class: "text-[10px] uppercase tracking-wider text-[var(--text-dim)] hover:text-[var(--text-muted)]",
                                    onclick: move |_| reset_form(),
                                    {crate::i18n::text("+ new instead", &[])}
                                }
                            }
                        }
                        div { class: "space-y-2",
                            div { class: "flex items-center gap-2",
                                input {
                                    class: "flex-1 bg-transparent border border-[var(--border)] focus:border-[var(--accent)] rounded px-2 py-1 text-xs text-[var(--text)] outline-none transition-colors",
                                    placeholder: crate::i18n::text("Role name (e.g. Moderator)", &[]),
                                    value: "{name}",
                                    maxlength: 32,
                                    oninput: move |e| name.set(e.value()),
                                }
                                input {
                                    r#type: "color",
                                    class: "w-7 h-7 rounded border border-[var(--border)] bg-transparent cursor-pointer",
                                    value: "{color().unwrap_or_else(|| \"#e0a06a\".into())}",
                                    oninput: move |e| color.set(Some(e.value())),
                                }
                            }
                            div { class: "text-[10px] uppercase tracking-wider text-[var(--text-dim)] pt-1", {crate::i18n::text("Permissions", &[])} }
                            p { class: "text-[11px] text-[var(--text-dim)]",
                                {crate::i18n::text("Everyone can already read, post, react, upload, send stickers and join voice. A role adds the powers below.", &[])}
                            }
                            for grant in role_admin::grants(is_owner) {
                                {
                                    let (p, owner_only, locked) = (grant.permission, grant.owner_only, grant.locked);
                                    rsx! {
                                        label {
                                            class: if locked {
                                                "flex items-start gap-2 text-xs text-[var(--text-dim)] cursor-not-allowed select-none"
                                            } else {
                                                "flex items-start gap-2 text-xs text-[var(--text)] cursor-pointer select-none"
                                            },
                                            input {
                                                r#type: "checkbox",
                                                class: "mt-0.5",
                                                disabled: locked,
                                                checked: perms.read().contains(&p),
                                                onchange: move |_| {
                                                    let mut v = perms.write();
                                                    if let Some(i) = v.iter().position(|x| *x == p) { v.remove(i); }
                                                    else { v.push(p); }
                                                },
                                            }
                                            div { class: "flex flex-col gap-0.5 min-w-0",
                                                div { class: "flex items-center gap-2",
                                                    span { {crate::i18n::label(p.label())} }
                                                    if owner_only {
                                                        span { class: "text-[8px] px-1 py-px rounded bg-[var(--warn)]/15 text-[var(--warn)] uppercase tracking-wider font-semibold",
                                                            {crate::i18n::text("Only the owner can grant", &[])}
                                                        }
                                                    }
                                                }
                                                span { class: "text-[11px] text-[var(--text-dim)]", {crate::i18n::label(p.description())} }
                                            }
                                        }
                                    }
                                }
                            }
                            button {
                                class: "w-full mt-1 rounded px-2 py-1.5 text-[11px] uppercase tracking-wider text-[var(--accent)] border border-[var(--border)] hover:border-[var(--accent)] transition-colors",
                                onclick: move |_| submit(),
                                if editing().is_some() { {crate::i18n::text("Save role", &[])} } else { {crate::i18n::text("Create role", &[])} }
                            }
                        }
                    }
                }
    }
}
