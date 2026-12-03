use std::collections::HashSet;

use dioxus::prelude::*;

use crate::nostr::service::{NostrCmd, NostrTx};
use crate::protocol::Id;
use crate::state::{SessionMode, use_app_state, use_gateway};

pub(crate) use super::voice_invite_link::{
    INVITE_LIFETIME_SECS, VoiceInviteInfo, is_expired_message, parse_voice_invite,
    strip_voice_invite,
};
pub(crate) use crate::voice_invites::{
    Follow, VoiceInviteConnector, can_invite_to, dialog_address, follow, invitation, recipients,
    request_code, send,
};

#[component]
pub fn VoiceInviteCardRow(invite: VoiceInviteInfo) -> Element {
    let mut state = use_app_state();
    let gateway = use_gateway();
    let rail = try_consume_context::<crate::features::server_rail::ServerRail>();
    let mode = try_consume_context::<SessionMode>();
    let connector = try_consume_context::<VoiceInviteConnector>();
    let mobile_tab = try_consume_context::<Signal<super::workspace::MobileTab>>();

    let is_connected_here = state.read().connected_voice_channel() == Some(invite.channel_id);
    let channel_title = if invite.channel_name.is_empty() {
        crate::i18n::text("Voice channel", &[])
    } else {
        invite.channel_name.clone()
    };
    let guild_title = if invite.guild_name.is_empty() {
        crate::i18n::text("Community", &[])
    } else {
        invite.guild_name.clone()
    };

    let on_join = move |_| {
        let known = || match rail {
            Some(rail) => rail.known.peek().clone(),
            None => crate::known_servers::load(),
        };
        match follow(state, mode.as_ref(), known, &invite) {
            Err(why) => state.write().error_toast = Some(why),
            Ok(Follow::Here) => {}
            Ok(Follow::Join(join_msg)) => {
                if let Some(mut tab) = mobile_tab {
                    tab.set(super::workspace::MobileTab::Chat);
                }
                if let Some(message) = join_msg {
                    gateway.send(message);
                }
            }
            Ok(Follow::Switch(server, pending)) => {
                if let Some(rail) = rail {
                    rail.request_voice_invite(server, pending);
                } else {
                    let sent = connector
                        .as_ref()
                        .is_some_and(|connector| connector.0.send((server, pending)).is_ok());
                    if !sent {
                        state.write().error_toast = Some(crate::i18n::text(
                            "Could not start the server connection.",
                            &[],
                        ));
                    }
                }
            }
        }
    };

    rsx! {
        div {
            class: "flex items-center justify-between gap-3 p-3 mt-1.5 rounded-xl border border-[var(--border)] bg-[var(--panel2)] max-w-md",
            div { class: "flex items-center gap-3 min-w-0",
                div {
                    class: "w-9 h-9 rounded-lg bg-[var(--accent-soft)] text-[var(--accent)] flex items-center justify-center shrink-0",
                    span {
                        class: "w-5 h-5",
                        dangerous_inner_html: crate::features::icons::SPEAKER,
                    }
                }
                div { class: "flex-1 min-w-0",
                    div { class: "font-semibold text-sm truncate text-[var(--text)]", "{channel_title}" }
                    div { class: "text-xs text-[var(--text-dim)] truncate", "{guild_title}" }
                }
            }
            if is_connected_here {
                span {
                    class: "text-xs font-medium text-[var(--up)] px-3 py-1.5 rounded-lg bg-green-500/10 shrink-0",
                    {crate::i18n::text("Connected", &[])}
                }
            } else {
                button {
                    r#type: "button",
                    class: "px-3 py-1.5 rounded-lg bg-[var(--accent)] text-black font-semibold text-xs hover:brightness-110 active:scale-[0.98] transition-all shrink-0",
                    onclick: on_join,
                    {crate::i18n::text("Join voice channel", &[])}
                }
            }
        }
    }
}

#[component]
pub(super) fn VoiceInviteDialog(channel_id: Id, on_close: EventHandler<()>) -> Element {
    let state = use_app_state();
    let gateway = use_gateway();
    let nostr = use_context::<NostrTx>();
    let mode = use_context::<SessionMode>();
    let mut query = use_signal(String::new);
    let mut queued = use_signal(HashSet::<String>::new);
    let mut error = use_signal(|| false);
    use_hook(move || request_code(state, &gateway, channel_id));
    let s = state.read();
    let channel = s.channels.iter().find(|c| c.id == channel_id).cloned();
    let Some(channel) = channel.filter(|c| can_invite_to(&s, c)) else {
        return rsx! { div { class: "dxf-backdrop-in fixed inset-0 z-50 flex items-center justify-center bg-black/50",
            div { class: "p-4 bg-[var(--panel-solid)] border border-[var(--border)] rounded-lg",
                p { {crate::i18n::text("This voice channel is no longer available.", &[])} }
                button { onclick: move |_| on_close.call(()), {crate::i18n::text("Close", &[])} }
            }
        } };
    };
    let peers = recipients(&s, &channel, &query());
    let peer_count = peers.len();
    let address = dialog_address(&s, &mode);
    let code = s.invites.get(&channel.guild_id).cloned();
    drop(s);
    rsx! {
        div { class: "dxf-voice-invite-backdrop dxf-backdrop-in",
            onclick: move |_| on_close.call(()),
            section { class: "dxf-voice-invite dxf-modal-in",
                role: "dialog", aria_modal: "true", aria_label: crate::i18n::text("Invite to voice by DM", &[]),
                onclick: move |e| e.stop_propagation(),
                header { class: "dxf-voice-invite-header",
                    div { class: "dxf-voice-invite-heading",
                        h3 { class: "dxf-display", {crate::i18n::text("Better together", &[])} }
                        p { class: "dxf-voice-invite-description", {crate::i18n::text("Invite someone to your voice channel.", &[])} }
                    }
                    button { r#type: "button", class: "dxf-voice-invite-close", aria_label: crate::i18n::text("Close", &[]), onclick: move |_| on_close.call(()),
                        span { aria_hidden: "true", dangerous_inner_html: super::icons::CLOSE }
                    }
                }
                div { class: "dxf-voice-invite-channel",
                    span { class: "dxf-voice-invite-channel-icon", aria_hidden: "true", dangerous_inner_html: super::icons::SPEAKER }
                    div { class: "dxf-voice-invite-channel-info",
                        span { class: "dxf-voice-invite-channel-name", title: "{channel.name}", "{channel.name}" }
                        div { class: "dxf-voice-invite-channel-label", {crate::i18n::text("Voice channel", &[])} }
                    }
                }
                if channel.access.is_some() {
                    p { class: "dxf-voice-invite-notice", {crate::i18n::text("Only members with access to this channel are shown.", &[])} }
                }
                label { class: "dxf-voice-invite-search",
                    span { class: "dxf-voice-invite-search-icon", aria_hidden: "true", dangerous_inner_html: super::icons::SEARCH }
                    input { r#type: "search", value: "{query}",
                        aria_label: crate::i18n::text("Search people", &[]), placeholder: crate::i18n::text("Search people", &[]),
                        oninput: move |e| query.set(e.value()),
                    }
                }
                div { class: "dxf-voice-invite-people-heading",
                    h4 { {crate::i18n::text("People", &[])} }
                    span { class: "dxf-voice-invite-count",
                        if peer_count == 1 { {crate::i18n::text("1 person", &[])} }
                        else { {crate::i18n::text("{0} people", &[peer_count.to_string()])} }
                    }
                }
                if error() { p { role: "alert", class: "dxf-voice-invite-notice dxf-voice-invite-error", {crate::i18n::text("Could not queue the invitation. Try again.", &[])} } }
                div { class: "dxf-voice-invite-list",
                    if peers.is_empty() { p { class: "dxf-voice-invite-empty", {crate::i18n::text("No eligible people found. Add a contact or open a DM first.", &[])} } }
                    for (peer, name) in peers {
                        {
                            let was_queued = queued.read().contains(&peer);
                            let text = invitation(&state.read(), &channel, &peer, address.as_deref(), code.as_deref());
                            let can_send = text.is_some();
                            let tx = nostr.clone();
                            let open = nostr.clone();
                            let open_peer = peer.clone();
                            let send_peer = peer.clone();
                            let cid = channel_id;
                            let address = address.clone();
                            let code = code.clone();
                            rsx! {
                                div { key: "{peer}", class: "dxf-voice-invite-person",
                                    super::profiles::Avatar { pubkey: peer.clone(), name: name.clone(), size: "dxf-voice-invite-avatar" }
                                    div { class: "dxf-voice-invite-person-info", title: "{peer}",
                                        span { class: "dxf-voice-invite-person-name", title: "{name}", "{name}" }
                                        span { class: "dxf-voice-invite-person-id", "#{crate::identity::discriminator(&peer)}" }
                                    }
                                    if was_queued {
                                        button { r#type: "button", class: "dxf-voice-invite-send dxf-voice-invite-queued",
                                            aria_label: format!("{}: {name}", crate::i18n::text("Open DM", &[])),
                                            title: crate::i18n::text("Open the DM to check delivery or retry. Invitations do not change channel access.", &[]),
                                            onclick: move |_| { open.send(NostrCmd::Open { peer: open_peer.clone() }); on_close.call(()); },
                                            span { aria_hidden: "true", dangerous_inner_html: super::icons::CHECK }
                                            span { {crate::i18n::text("Open DM", &[])} }
                                        }
                                    } else {
                                        button { r#type: "button", class: "dxf-voice-invite-send", disabled: !can_send,
                                            aria_label: format!("{}: {name}", crate::i18n::text("Invite", &[])),
                                            "data-voice-invite-peer": "{peer}",
                                            onclick: move |_| {
                                                if queued.peek().contains(&send_peer) { return; }
                                                let sent = send(&state.read(), &tx, cid, &send_peer, address.as_deref(), code.as_deref());
                                                match sent {
                                                    Some(true) => {
                                                        queued.write().insert(send_peer.clone());
                                                        error.set(false);
                                                    }
                                                    Some(false) => error.set(true),
                                                    None => {}
                                                }
                                            },
                                            span { aria_hidden: "true", dangerous_inner_html: super::icons::SEND }
                                            span { {crate::i18n::text("Invite", &[])} }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if address.is_none() {
                    p { class: "dxf-voice-invite-notice dxf-voice-invite-warning", {crate::i18n::text("A public server address is needed to invite people outside this community.", &[])} }
                } else if code.is_none() && crate::rail::can_invite(&state.read(), channel.guild_id) {
                    p { class: "dxf-voice-invite-notice", {crate::i18n::text("Fetching the invite code…", &[])} }
                }
                footer { class: "dxf-voice-invite-footer",
                    p { class: "dxf-voice-invite-status", role: "status",
                        if queued.read().is_empty() {
                            {crate::i18n::text("Invitations arrive by private message.", &[])}
                        } else {
                            {crate::i18n::text("Invitation queued. Open the DM to check delivery.", &[])}
                        }
                    }
                    div { class: "dxf-voice-invite-expiry",
                        span { aria_hidden: "true", dangerous_inner_html: super::icons::CLOCK }
                        span { {crate::i18n::text("Invitations expire after 24 hours and disappear from the chat.", &[])} }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{ChannelAccess, ClientMessage};
    use crate::state::AppState;
    use crate::voice_invites::tests::fixture;

    #[test]
    fn send_button_rechecks_access_and_queues_one_dm_without_joining_voice() {
        dioxus::html::set_event_converter(Box::new(dioxus::html::SerializedHtmlEventConverter));
        use dioxus::core::{AttributeValue, Mutation};
        use std::{any::Any, cell::RefCell, rc::Rc};
        use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
        type Export = Rc<
            RefCell<
                Option<(
                    Signal<AppState>,
                    UnboundedReceiver<NostrCmd>,
                    UnboundedReceiver<ClientMessage>,
                )>,
            >,
        >;
        let export: Export = Rc::default();
        let mut dom = VirtualDom::new_with_props(
            |export: Export| {
                let state = use_signal(|| fixture().0);
                let (nostr, gateway) = use_hook(|| {
                    let (nostr, dm) = NostrTx::test_channel_pair();
                    let (tx, gateway) = unbounded_channel();
                    *export.borrow_mut() = Some((state, dm, gateway));
                    (nostr, crate::state::GatewayTx(tx))
                });
                provide_context(state);
                provide_context(nostr);
                provide_context(gateway);
                provide_context(SessionMode::Remote {
                    server_url: "wss://example.com".into(),
                });
                let channel_id = state.peek().channels[0].id;
                rsx! { VoiceInviteDialog { channel_id, on_close: |_| {} } }
            },
            export.clone(),
        );
        let edits = dom.rebuild_to_vec();
        let button = edits
            .edits
            .iter()
            .find_map(|edit| match edit {
                Mutation::SetAttribute {
                    name: "data-voice-invite-peer",
                    value: AttributeValue::Text(value),
                    id,
                    ..
                } if *value == "alice" => Some(*id),
                _ => None,
            })
            .unwrap();
        let (mut state, mut dm, mut gateway) = export.borrow_mut().take().unwrap();
        let click = |dom: &VirtualDom| {
            let data: Rc<dyn Any> = Rc::new(dioxus::html::PlatformEventData::new(Box::new(
                dioxus::html::SerializedMouseData::default(),
            )));
            dom.runtime()
                .handle_event("click", Event::new(data, true), button);
        };
        state.write().channels[0].access = Some(ChannelAccess::default());
        click(&dom);
        assert!(dm.try_recv().is_err());
        state.write().channels[0].access = None;
        click(&dom);
        match dm.try_recv().unwrap() {
            NostrCmd::Send {
                peer,
                text,
                reply_to,
                emoji,
                replaces,
            } => {
                assert_eq!(peer, "alice");
                assert!(text.contains("Lounge") && text.contains("Community"));
                assert!(reply_to.is_none() && emoji.is_empty() && replaces.is_none());
            }
            _ => panic!("expected an invitation DM"),
        }
        click(&dom);
        assert!(
            dm.try_recv().is_err(),
            "double clicks must not duplicate invitations"
        );
        assert!(
            gateway.try_recv().is_err(),
            "inviting must not join or move voice"
        );
    }
}
