use dioxus::prelude::*;

use crate::nostr::service::{NostrCmd, NostrTx};
use crate::state::{DmStanding, use_app_state};

pub(super) fn attachment_label(content: &str) -> Option<String> {
    match content {
        crate::nostr::nip17::FILE_PLACEHOLDER => Some(crate::i18n::text("File", &[])),
        crate::nostr::nip17::IMAGE_PLACEHOLDER => Some(crate::i18n::text("📎 image", &[])),
        _ => None,
    }
}

/// Conversations from keys we share nothing with (#311). Opening one marks it
/// read but accepts nothing; replying, or Accept, does.
#[component]
pub fn RequestList(#[props(default)] on_open: Option<EventHandler<()>>) -> Element {
    let mut state = use_app_state();
    let nostr = use_context::<NostrTx>();

    let snapshot = state.read();
    let selected = snapshot.selected_channel;
    let rows: Vec<(crate::state::DmInfo, String, Option<String>)> = snapshot
        .dms_by_recency(DmStanding::Request)
        .into_iter()
        .map(|dm| {
            let name = snapshot.display_name(&dm.other_pubkey);
            let preview = snapshot.dm_last_message(dm.channel_id).map(|m| {
                attachment_label(&m.content).unwrap_or_else(|| {
                    crate::dm_transfer::Invitation::display_text(&m.content).to_owned()
                })
            });
            (dm, name, preview)
        })
        .collect();
    let mut hidden: Vec<_> = snapshot.ignored_requests().map(str::to_owned).collect();
    hidden.sort();
    let mut blocked = snapshot
        .mutes
        .pubkeys()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    blocked.sort();
    blocked.dedup();
    drop(snapshot);

    rsx! {
        if rows.is_empty() {
            div { class: "px-2.5 py-3 text-[12.5px] text-[var(--text-dim)] leading-relaxed text-pretty",
                {crate::i18n::text("No requests. Messages from people you share no server with, and have not added, wait here.", &[])}
            }
        }
        for (dm, name, preview) in rows {
            {
                let cid = dm.channel_id;
                let cls = if selected == Some(cid) {
                    "bg-[var(--panel2)]"
                } else {
                    "hover:bg-[var(--bg2)]"
                };

                rsx! {
                    div {
                        key: "rq-{cid}",
                        class: "px-2.5 py-2 rounded-[10px] transition-colors {cls}",
                        button {
                            class: "w-full flex items-center gap-2.5 text-left",
                            onclick: move |_| {
                                let mut s = state.write();
                                s.dm_mode = true;
                                s.selected_channel = Some(cid);
                                s.mark_dm_read(cid);
                                drop(s);
                                if let Some(on_open) = on_open { on_open.call(()); }
                            },
                            crate::features::profiles::Avatar {
                                pubkey: dm.other_pubkey.clone(),
                                name: name.clone(),
                                size: "w-[34px] h-[34px]",
                                text: "text-xs",
                            }
                            span { class: "flex-1 min-w-0",
                                span { class: "block truncate text-[12.5px] font-medium text-[var(--text)]", "{name}" }
                                if let Some(p) = preview {
                                    span { class: "block truncate mt-0.5 text-[12.5px] text-[var(--text-muted)]", "{p}" }
                                }
                            }
                        }
                        RequestActions { peer: dm.other_pubkey.clone() }
                    }
                }
            }
        }
        for peer in hidden {
            button { class: "dxf-btn-quiet dxf-btn-sm w-full", key: "restore-{peer}",
                title: "{peer}",
                onclick: { let key = peer.clone(); move |_| state.write().choose_dm(&key, None) },
                {crate::i18n::text("Restore request", &[])} " · " {state.read().display_name(&peer)}
            }
        }
        for peer in blocked {
            button { class: "dxf-btn-quiet dxf-btn-sm w-full", key: "unblock-{peer}",
                title: "{peer}",
                onclick: { let key = peer.clone(); let tx = nostr.clone(); move |_| tx.send(NostrCmd::SetMute { peer: key.clone(), mute: false }) },
                {crate::i18n::text("Unblock", &[])} " · " {state.read().display_name(&peer)}
            }
        }
    }
}

#[component]
pub fn RequestActions(peer: String) -> Element {
    let mut state = use_app_state();
    let nostr = use_context::<NostrTx>();
    let accept = peer.clone();
    let ignore = peer.clone();
    let block = peer;
    rsx! {
        div { class: "mt-2 flex gap-1.5",
            button {
                class: "dxf-cta dxf-btn-sm flex-1",
                title: crate::i18n::text("Move this conversation to your messages.", &[]),
                onclick: move |_| state.write().accept_dm(&accept),
                {crate::i18n::text("Accept", &[])}
            }
            button {
                class: "dxf-btn-quiet dxf-btn-sm flex-1",
                title: crate::i18n::text("Hide this request on this machine.", &[]),
                onclick: move |_| state.write().ignore_dm(&ignore),
                {crate::i18n::text("Ignore", &[])}
            }
            button {
                class: "dxf-btn-danger dxf-btn-sm flex-1",
                title: crate::i18n::text("Mute this key in your public Nostr mute list. Its messages are dropped.", &[]),
                onclick: move |_| nostr.send(NostrCmd::SetMute { peer: block.clone(), mute: true }),
                {crate::i18n::text("Block", &[])}
            }
        }
    }
}
