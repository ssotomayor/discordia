use crate::nostr::{nip17::ChatMessage, service::conversation_id};
use crate::state::{AppState, DmStanding};

#[derive(serde::Serialize)]
pub(crate) struct Notice {
    pub(crate) account: String,
    pub(crate) peer: String,
    pub(crate) sender: String,
    pub(crate) message: String,
    /// What a locked screen shows in place of `message`.
    pub(crate) public: String,
    pub(crate) silent: bool,
    pub(crate) at: i64,
    pub(crate) id: String,
}

#[cfg(any(target_os = "android", target_os = "windows", test))]
pub(crate) fn notification_read_marks(state: &AppState) -> Vec<(String, i64)> {
    let mut peers: Vec<_> = state
        .dm_read_at
        .iter()
        .map(|(peer, at)| (peer.clone(), at.saturating_add(state.clock_offset(peer))))
        .collect();
    peers.sort();
    peers
}

fn notice(
    state: &AppState,
    message: &ChatMessage,
    account: &str,
    live: bool,
    show_text: impl FnOnce() -> bool,
) -> Option<Notice> {
    let channel = conversation_id(&message.peer);
    let at = message.created_at - state.clock_offset(&message.author);
    if !live
        || state.account_is_dnd(account)
        || message.author == account
        || message.author != message.peer
        || state.dm_standing(&message.peer) != DmStanding::Inbox
        || state.is_muted(channel)
        || state
            .dm_read_at
            .get(&message.peer)
            .is_some_and(|read| at < *read)
    {
        return None;
    }
    Some(Notice {
        account: account.into(),
        peer: message.peer.clone(),
        sender: state
            .display_name(&message.peer)
            .chars()
            .filter(|c| !c.is_control())
            .take(100)
            .collect(),
        message: crate::push::dm_alert_text(&message.content, show_text(), |key| {
            crate::i18n::text(key, &[])
        }),
        public: crate::i18n::text("New private message", &[]),
        silent: !crate::sound_policy::sound_enabled("dm"),
        at: message.created_at,
        id: message.id.clone(),
    })
}

#[cfg(any(target_os = "android", target_os = "windows"))]
fn shows_text() -> bool {
    crate::settings::load_or_default().dm_notification_text
}

#[cfg(any(target_os = "android", target_os = "windows"))]
pub(crate) fn received(state: &AppState, message: &ChatMessage, account: &str, live: bool) {
    if let Some(notice) = notice(state, message, account, live, shows_text) {
        crate::ports::dm_notification(notice);
    }
}

pub(crate) fn open_inbox(state: &mut AppState, peer: &str) -> bool {
    if state.dm_standing(peer) != DmStanding::Inbox {
        return false;
    }
    let channel = conversation_id(peer);
    if !state.dms.iter().any(|dm| dm.channel_id == channel) {
        state.dms.push(crate::state::DmInfo {
            channel_id: channel,
            other_pubkey: peer.into(),
        });
    }
    state.dm_mode = true;
    state.selected_channel = Some(channel);
    state.dm_notification_open = Some(channel);
    state.dm_opened_by_tap = Some(channel);
    true
}

/// What one does to the running account: a reply goes out as the composer's
/// would, and either reads the conversation, as answering it in the app does.
#[cfg(any(target_os = "android", test))]
pub(crate) fn apply_action(
    state: &mut AppState,
    peer: &str,
    reply: Option<String>,
) -> Option<crate::nostr::service::NostrCmd> {
    let text = reply
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
        .filter(|text| text.chars().count() <= crate::push::actions::MAX_REPLY_CHARS);
    let channel = conversation_id(peer);
    // Listed, never selected: the person is answering from outside the app.
    if state.dm_of(channel).is_none() && state.dm_standing(peer) == DmStanding::Inbox {
        state.dms.push(crate::state::DmInfo {
            channel_id: channel,
            other_pubkey: peer.into(),
        });
    }
    state.mark_dm_read(channel);
    text.map(|text| crate::nostr::service::NostrCmd::Send {
        peer: peer.to_string(),
        text,
        reply_to: None,
        emoji: Vec::new(),
        replaces: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notification_reply_sends_like_the_composer_and_reads_the_conversation() {
        let peer = "b".repeat(64);
        let mut state = AppState::empty();
        state.choose_dm(&peer, Some(crate::state::DmChoice::Accepted));
        let channel = conversation_id(&peer);
        state.change_dm_unread(channel, crate::state::UnreadChange::Arrived);
        let sent = apply_action(&mut state, &peer, Some("  on my way ".into()));
        assert!(matches!(
            sent,
            Some(crate::nostr::service::NostrCmd::Send { peer: to, text, reply_to: None, replaces: None, .. })
                if to == peer && text == "on my way"
        ));
        assert_eq!(state.dm_unread(channel), 0);
        state.change_dm_unread(channel, crate::state::UnreadChange::Arrived);
        assert!(apply_action(&mut state, &peer, None).is_none());
        assert_eq!(state.dm_unread(channel), 0);
        assert!(apply_action(&mut state, &peer, Some("   ".into())).is_none());
    }

    #[test]
    fn native_read_marks_use_the_senders_clock_even_before_history_replays() {
        let mut state = AppState::empty();
        state.dm_read_at.insert("peer".into(), 100);
        state.dm_clock_offset.insert("peer".into(), 7);
        assert_eq!(notification_read_marks(&state), vec![("peer".into(), 107)]);
        state.change_dm_unread(conversation_id("peer"), crate::state::UnreadChange::Arrived);
        assert_eq!(notification_read_marks(&state), vec![("peer".into(), 107)]);
        let mut message = message();
        message.created_at = 108;
        state.choose_dm("peer", Some(crate::state::DmChoice::Accepted));
        assert!(notice(&state, &message, "self", true, || true).is_some());
    }

    #[test]
    fn do_not_disturb_prevents_native_message_alerts_even_without_a_server() {
        let mut state = AppState::empty();
        state.choose_dm("peer", Some(crate::state::DmChoice::Accepted));
        assert!(notice(&state, &message(), "self", true, || true).is_some());
        state.profiles.insert(
            "self".into(),
            crate::protocol::Profile {
                pubkey: "self".into(),
                status: Some("dnd".into()),
                ..Default::default()
            },
        );
        assert!(notice(&state, &message(), "self", true, || true).is_none());
        state.note_account_profile(
            "self".into(),
            crate::profile::LocalProfile {
                status: Some("dnd".into()),
                ..Default::default()
            },
        );
        state.clear_server_session();
        assert!(notice(&state, &message(), "self", true, || true).is_none());
        state.account_dnd.as_mut().unwrap().0 = "another-account".into();
        assert!(notice(&state, &message(), "self", true, || true).is_some());
    }

    fn message() -> ChatMessage {
        ChatMessage {
            id: "event".into(),
            author: "peer".into(),
            peer: "peer".into(),
            content: "private content".into(),
            created_at: 100,
            reply_to: None,
            emoji: vec![],
            view_once: false,
        }
    }

    #[test]
    fn only_new_unread_inbox_messages_can_notify() {
        let mut state = AppState::empty();
        let mut message = message();
        assert!(notice(&state, &message, "self", true, || true).is_none());
        state.choose_dm("peer", Some(crate::state::DmChoice::Accepted));
        assert!(notice(&state, &message, "self", true, || true).is_some());
        assert!(notice(&state, &message, "self", false, || true).is_none());
        state.dm_read_at.insert("peer".into(), 101);
        assert!(notice(&state, &message, "self", true, || true).is_none());
        state.dm_read_at.clear();
        state.muted_channels.insert(conversation_id("peer"));
        assert!(notice(&state, &message, "self", true, || true).is_none());
        state.muted_channels.clear();
        message.author = "self".into();
        assert!(notice(&state, &message, "self", true, || true).is_none());
    }

    #[test]
    fn the_dm_body_is_in_the_payload_only_when_the_setting_allows_and_never_in_the_public_line() {
        let mut state = AppState::empty();
        state.choose_dm("peer", Some(crate::state::DmChoice::Accepted));
        let shown = notice(&state, &message(), "self", true, || true).unwrap();
        assert_eq!(shown.message, "private content");
        assert_eq!(shown.public, "New private message");
        let hidden = notice(&state, &message(), "self", true, || false).unwrap();
        assert!(
            !serde_json::to_string(&hidden)
                .unwrap()
                .contains("private content")
        );
    }

    #[test]
    fn an_alert_line_is_one_bounded_line_and_names_what_is_not_text() {
        let english = |key: &'static str| key.to_string();
        let long = "x".repeat(crate::push::DM_ALERT_CHARS + 50);
        let invite = "discordia://voice/00000000-0000-0000-0000-000000000001/00000000-0000-0000-0000-000000000002";
        for (content, show, expected) in [
            ("hello", true, "hello".to_string()),
            ("hello", false, "New private message".to_string()),
            (
                "two\nlines\tand\u{7} a bell",
                true,
                "two lines and a bell".to_string(),
            ),
            ("  \n ", true, "New private message".to_string()),
            (
                crate::nostr::nip17::IMAGE_PLACEHOLDER,
                true,
                "Sent a picture".to_string(),
            ),
            (
                crate::nostr::nip17::IMAGE_PLACEHOLDER,
                false,
                "New private message".to_string(),
            ),
            (invite, true, "Invited you to a voice channel".to_string()),
            (
                long.as_str(),
                true,
                format!("{}…", "x".repeat(crate::push::DM_ALERT_CHARS)),
            ),
        ] {
            assert_eq!(
                crate::push::dm_alert_text(content, show, english),
                expected,
                "{content:?}"
            );
        }
        let with_note = format!("join us {invite}");
        assert_eq!(
            crate::push::dm_alert_text(&with_note, true, english),
            "join us"
        );
    }

    #[test]
    fn background_chat_does_not_mark_incoming_messages_as_read() {
        let mut state = AppState::empty();
        let channel = conversation_id("peer");
        state.choose_dm("peer", Some(crate::state::DmChoice::Accepted));
        state.dm_mode = true;
        state.dm_pane_open = true;
        state.selected_channel = Some(channel);
        state.app_foreground = false;
        state.note_dm_arrival(channel, "peer", 100);
        assert_eq!(state.dm_unread(channel), 1);
        assert!(!state.dm_read_at.contains_key("peer"));
        state.app_foreground = true;
        state.note_dm_arrival(channel, "peer", 101);
        assert_eq!(state.dm_read_at.get("peer"), Some(&101));
    }

    #[test]
    fn ignored_or_blocked_peers_do_not_notify() {
        let mut state = AppState::empty();
        state.choose_dm("peer", Some(crate::state::DmChoice::Ignored));
        assert!(notice(&state, &message(), "self", true, || true).is_none());
        state.choose_dm("peer", None);
        state.choose_dm("peer", Some(crate::state::DmChoice::Accepted));
        state.mutes = crate::nostr::nip51::MuteList::from_pubkeys(["peer".into()]);
        assert!(notice(&state, &message(), "self", true, || true).is_none());
    }

    #[test]
    fn a_fresh_message_in_the_same_second_as_the_read_mark_can_notify() {
        let mut state = AppState::empty();
        state.choose_dm("peer", Some(crate::state::DmChoice::Accepted));
        state.dm_read_at.insert("peer".into(), 100);
        assert!(notice(&state, &message(), "self", true, || true).is_some());
    }

    #[test]
    fn opening_a_notification_preserves_voice_and_does_not_accept_strangers() {
        let mut state = AppState::empty();
        let voice = crate::protocol::Id::new_v4();
        state.voice.force_channel(Some(voice));
        assert!(!open_inbox(&mut state, "stranger"));
        assert!(state.selected_channel.is_none());
        state.choose_dm("peer", Some(crate::state::DmChoice::Accepted));
        assert!(open_inbox(&mut state, "peer"));
        assert_eq!(state.voice.channel_id(), Some(voice));
        assert_eq!(state.dm_notification_open, Some(conversation_id("peer")));
        assert!(state.dm_mode);
        assert_ne!(
            state.dm_choice("stranger"),
            Some(crate::state::DmChoice::Accepted)
        );
    }
}
