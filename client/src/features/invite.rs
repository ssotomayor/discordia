use dioxus::prelude::*;

use crate::invites::server_addresses;
use crate::protocol::{GuildVisibility, Id};
use crate::state::{SessionMode, use_app_state, use_gateway};

pub use crate::rail::can_invite;

#[component]
pub fn InviteDialog(guild_id: Id, on_close: EventHandler<()>) -> Element {
    let state = use_app_state();
    let gateway = use_gateway();
    let mode = try_use_context::<SessionMode>();
    let mut copied = use_signal(|| None::<&'static str>);
    use_hook(move || crate::invites::request(&gateway, guild_id));

    let s = state.read();
    let guild = s.guilds.iter().find(|g| g.id == guild_id);
    let name = guild.map(|g| g.name.clone()).unwrap_or_default();
    let public = guild.is_some_and(|g| g.visibility == GuildVisibility::Public);
    let code = s.invites.get(&guild_id).cloned();
    let addresses = mode
        .as_ref()
        .map(|m| server_addresses(m, s.host_info.as_ref(), s.resolved_share.as_deref()))
        .unwrap_or_default();
    let self_hosted = matches!(mode, Some(SessionMode::SelfHost { .. }));
    drop(s);

    let message = crate::invites::message(&name, addresses.first(), code.as_ref());
    let mut copy = move |what: &'static str, text: &str| {
        if crate::clipboard::copy_text(text) {
            copied.set(Some(what));
        }
    };

    rsx! {
        div {
            class: "dxf-backdrop-in fixed inset-0 z-50 flex items-center justify-center bg-black/50",
            onclick: move |_| on_close.call(()),
            div {
                class: "dxf-modal-in w-[22rem] flex flex-col bg-[var(--panel-solid)] border border-[var(--border)] rounded-lg shadow-xl overflow-hidden",
                onclick: move |e| e.stop_propagation(),
                div { class: "px-4 py-3 border-b border-[var(--border)] flex items-center",
                    h3 { class: "text-sm font-medium text-[var(--text)] flex-1 truncate",
                        {crate::i18n::text("Invite people to {0}", std::slice::from_ref(&name))}
                    }
                    button {
                        class: "text-[var(--text-dim)] hover:text-[var(--text)] text-lg leading-none",
                        onclick: move |_| on_close.call(()),
                        "✕"
                    }
                }
                div { class: "px-4 py-3 flex flex-col gap-3",
                    div { class: "flex flex-col gap-1.5",
                        div { class: "text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]",
                            {crate::i18n::text("1. Server address", &[])}
                        }
                        if addresses.is_empty() {
                            p { class: "text-[11px] text-[var(--warn)] leading-relaxed",
                                if self_hosted {
                                    {crate::i18n::text("Only this machine can reach this server. Turn on direct connections or publish it to a rendezvous from the home screen.", &[])}
                                } else {
                                    {crate::i18n::text("You reached this server on this machine only. Ask its operator for the address friends use.", &[])}
                                }
                            }
                        }
                        for (i, address) in addresses.iter().cloned().enumerate() {
                            CopyRow {
                                key: "{address}",
                                value: address.clone(),
                                copied: copied() == Some(if i == 0 { "address" } else { "share" }),
                                on_copy: move |_| copy(if i == 0 { "address" } else { "share" }, &address),
                            }
                        }
                        p { class: "text-[10.5px] text-[var(--text-dim)] leading-relaxed",
                            {crate::i18n::text("They paste it into Add a server, beside the guild list.", &[])}
                        }
                    }
                    div { class: "flex flex-col gap-1.5",
                        div { class: "text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]",
                            {crate::i18n::text("2. Invite code", &[])}
                        }
                        match code.clone() {
                            Some(code) => rsx! {
                                CopyRow {
                                    value: code.clone(),
                                    copied: copied() == Some("code"),
                                    on_copy: move |_| copy("code", &code),
                                }
                            },
                            None => rsx! {
                                p { class: "text-[11px] text-[var(--text-dim)]", {crate::i18n::text("Fetching the invite code…", &[])} }
                            },
                        }
                        p { class: "text-[10.5px] text-[var(--text-dim)] leading-relaxed",
                            {crate::i18n::text("Then the + below the guilds → Explore → Have an invite code?", &[])}
                            if public {
                                {crate::i18n::text(" This guild is public, so they can also find it under Explore.", &[])}
                            }
                        }
                    }
                }
                div { class: "px-4 py-3 border-t border-[var(--border)] flex items-center justify-end gap-2",
                    button {
                        class: "px-3 py-1 rounded text-[11px] text-[var(--text-muted)] hover:text-[var(--text)] transition-colors",
                        onclick: move |_| on_close.call(()),
                        {crate::i18n::text("Close", &[])}
                    }
                    if let Some(message) = message {
                        button {
                            class: "px-3 py-1 rounded text-[11px] uppercase tracking-wider text-[var(--accent)] border border-[var(--border)] hover:border-[var(--accent)] transition-colors",
                            title: crate::i18n::text("Copies both steps as one message to send", &[]),
                            onclick: move |_| copy("message", &message),
                            if copied() == Some("message") { {crate::i18n::text("Copied", &[])} } else { {crate::i18n::text("Copy invite message", &[])} }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn CopyRow(value: String, copied: bool, on_copy: EventHandler<()>) -> Element {
    rsx! {
        div { class: "flex items-center gap-2 bg-[var(--panel2)] border border-[var(--border)] rounded-md pl-2.5 pr-1 py-1",
            code { class: "flex-1 min-w-0 truncate font-mono text-[12px] text-[var(--text)] select-all", title: "{value}", "{value}" }
            button {
                class: "w-6 h-6 shrink-0 flex items-center justify-center rounded text-[var(--text-dim)] hover:text-[var(--accent)] transition-colors",
                title: if copied { crate::i18n::text("Copied", &[]) } else { crate::i18n::text("Copy", &[]) },
                onclick: move |_| on_copy.call(()),
                span {
                    class: "block w-3.5 h-3.5",
                    dangerous_inner_html: if copied { super::icons::CHECK } else { super::icons::COPY },
                }
            }
        }
    }
}
