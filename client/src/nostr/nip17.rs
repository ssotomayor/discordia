//! Every message is wrapped twice, to them and to us: a wrap opens only for
//! the key it was addressed to, including for its sender.

use secp256k1::SecretKey;

use crate::protocol::Id;

use super::event::{self, Event, Rumor};
use super::nip59;

/// A stable `Uuid` for the conversation with `peer`.
///
/// Derived rather than random so it is the same on every device and after
/// every restart — the UI uses it as a map key, and a fresh id each launch
/// would split one conversation into many.
pub fn conversation_id(peer_pubkey: &str) -> Id {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"dxf/nostr-dm/conversation/v1");
    h.update(peer_pubkey.as_bytes());
    let d = h.finalize();
    Id::from_bytes(d[..16].try_into().expect("16 bytes"))
}

/// A stable `Uuid` for a Nostr event id, so a message has a key the UI can use.
pub(crate) fn message_id(event_id: &str) -> Id {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"dxf/nostr-dm/message/v1");
    h.update(event_id.as_bytes());
    let d = h.finalize();
    Id::from_bytes(d[..16].try_into().expect("16 bytes"))
}

pub const KIND_CHAT: u16 = 14;
pub const KIND_DELETION: u16 = 5;
pub const KIND_DM_RELAYS: u16 = 10050;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub id: String,
    pub author: String,
    pub peer: String,
    pub content: String,
    pub created_at: i64,
    pub reply_to: Option<String>,
    /// NIP-30: `:code:` in the content draws `url`. The url is a data URL
    /// today (see `features::chat::dm_emoji_tags`).
    pub emoji: Vec<(String, String)>,
    /// A picture either person may delete: the one it was sent to, by opening it.
    pub view_once: bool,
}

/// What an image message carries as text; the picture itself is in its tags.
pub const IMAGE_PLACEHOLDER: &str = "[Encrypted image]";
pub const FILE_PLACEHOLDER: &str = "[Encrypted file]";

pub fn chat_rumor(
    from_pubkey: &str,
    to_pubkey: &str,
    text: &str,
    reply_to: Option<&str>,
    emoji: &[(String, String)],
    now: i64,
) -> Rumor {
    let mut tags = vec![vec!["p".to_string(), to_pubkey.to_string()]];
    if let Some(id) = reply_to {
        tags.push(vec![
            "e".to_string(),
            id.to_string(),
            String::new(),
            "reply".to_string(),
        ]);
    }
    for (code, url) in emoji {
        tags.push(vec!["emoji".to_string(), code.clone(), url.clone()]);
    }
    event::rumor(from_pubkey, now, KIND_CHAT, tags, text.to_string())
}

pub fn chat_edit_rumor(
    from_pubkey: &str,
    to_pubkey: &str,
    original_rumor_id: &str,
    text: &str,
    emoji: &[(String, String)],
    now: i64,
) -> Rumor {
    let mut tags = vec![
        vec!["p".to_string(), to_pubkey.to_string()],
        vec!["edit".to_string(), original_rumor_id.to_string()],
        vec![
            "e".to_string(),
            original_rumor_id.to_string(),
            String::new(),
            "root".to_string(),
        ],
    ];
    for (code, url) in emoji {
        tags.push(vec!["emoji".to_string(), code.clone(), url.clone()]);
    }
    event::rumor(from_pubkey, now, KIND_CHAT, tags, text.to_string())
}

pub fn edit_target(rumor: &Rumor) -> Option<&str> {
    if rumor.kind != KIND_CHAT {
        return None;
    }
    rumor
        .tags
        .iter()
        .find(|t| t.first().map(String::as_str) == Some("edit"))
        .and_then(|t| t.get(1).map(String::as_str))
}

pub fn chat_deletion_rumor(
    from_pubkey: &str,
    to_pubkey: &str,
    target_rumor_id: &str,
    now: i64,
) -> Rumor {
    let tags = vec![
        vec!["p".to_string(), to_pubkey.to_string()],
        vec!["e".to_string(), target_rumor_id.to_string()],
        vec!["k".to_string(), KIND_CHAT.to_string()],
    ];
    event::rumor(
        from_pubkey,
        now,
        KIND_DELETION,
        tags,
        "Message deleted".to_string(),
    )
}

pub fn deletion_target(rumor: &Rumor) -> Option<&str> {
    if rumor.kind != KIND_DELETION {
        return None;
    }
    rumor
        .tags
        .iter()
        .find(|t| t.first().map(String::as_str) == Some("e"))
        .and_then(|t| t.get(1).map(String::as_str))
}

/// NIP-30 tags, in order, skipping any whose code could not be a shortcode.
pub fn emoji_tags(rumor: &Rumor) -> Vec<(String, String)> {
    rumor
        .tags
        .iter()
        .filter(|t| t.first().map(String::as_str) == Some("emoji"))
        .filter_map(|t| match (t.get(1), t.get(2)) {
            (Some(code), Some(url))
                if crate::protocol::valid_shortcode(code) && !url.is_empty() =>
            {
                Some((code.clone(), url.clone()))
            }
            _ => None,
        })
        .collect()
}

pub fn wrap_both(
    sender_secret: &SecretKey,
    recipient_pubkey: &str,
    rumor: &Rumor,
    now: i64,
) -> Result<(Event, Event), String> {
    let theirs = nip59::wrap(sender_secret, recipient_pubkey, rumor, now)?;
    let ours = nip59::wrap(sender_secret, &event::xonly_hex(sender_secret), rumor, now)?;
    Ok((theirs, ours))
}

#[cfg(test)]
pub fn open_chat(
    our_secret: &SecretKey,
    our_pubkey: &str,
    gift: &Event,
) -> Result<ChatMessage, String> {
    let rumor = nip59::unwrap(our_secret, gift)?;
    open_rumor(our_pubkey, &rumor)
}

pub fn open_rumor(our_pubkey: &str, rumor: &Rumor) -> Result<ChatMessage, String> {
    if rumor.kind != KIND_CHAT && rumor.kind != super::dm_image::KIND {
        return Err(format!("not a chat message (kind {})", rumor.kind));
    }
    if rumor.kind == super::dm_image::KIND {
        super::dm_image::Descriptor::parse(rumor)?;
    }
    let recipient = rumor
        .tag("p")
        .ok_or("a chat message must name its recipient")?
        .to_string();
    let peer = if rumor.pubkey == our_pubkey {
        recipient
    } else {
        rumor.pubkey.clone()
    };
    if rumor.pubkey != our_pubkey && recipient_of(rumor) != Some(our_pubkey.to_string()) {
        return Err("this message is not part of a conversation we are in".into());
    }
    let reply_to = rumor
        .tags
        .iter()
        .find(|t| {
            t.first().map(String::as_str) == Some("e")
                && t.get(3).map(String::as_str) == Some("reply")
        })
        .or_else(|| {
            if edit_target(rumor).is_none() {
                rumor
                    .tags
                    .iter()
                    .find(|t| t.first().map(String::as_str) == Some("e"))
            } else {
                None
            }
        })
        .and_then(|t| t.get(1))
        .cloned();
    Ok(ChatMessage {
        id: rumor.id.clone(),
        author: rumor.pubkey.clone(),
        peer,
        content: if rumor.kind == super::dm_image::KIND {
            if rumor.tag("file-type") == Some("application/octet-stream") {
                FILE_PLACEHOLDER.into()
            } else {
                IMAGE_PLACEHOLDER.into()
            }
        } else {
            rumor.content.clone()
        },
        created_at: rumor.created_at,
        reply_to,
        emoji: emoji_tags(rumor),
        view_once: rumor.kind == super::dm_image::KIND
            && rumor.tag(super::dm_image::VIEW_ONCE_TAG).is_some(),
    })
}

fn recipient_of(rumor: &Rumor) -> Option<String> {
    rumor.tag("p").map(str::to_string)
}

pub fn dm_relay_list(secret: &SecretKey, relays: &[String], now: i64) -> Event {
    let tags = relays
        .iter()
        .map(|r| vec!["relay".to_string(), r.clone()])
        .collect();
    event::sign_with(secret, now, KIND_DM_RELAYS, tags, String::new())
}

#[allow(dead_code)]
pub fn parse_dm_relay_list(event: &Event) -> Vec<String> {
    if event.kind != KIND_DM_RELAYS {
        return Vec::new();
    }
    event
        .tags
        .iter()
        .filter(|t| t.first().map(String::as_str) == Some("relay"))
        .filter_map(|t| t.get(1).cloned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nostr::event::xonly_hex;

    fn key(seed: u8) -> SecretKey {
        SecretKey::from_slice(&[seed; 32]).expect("valid key")
    }

    #[test]
    fn both_sides_read_the_same_conversation() {
        let (alice, bob) = (key(1), key(2));
        let (a_pub, b_pub) = (xonly_hex(&alice), xonly_hex(&bob));
        let r = chat_rumor(&a_pub, &b_pub, "are you there?", None, &[], 1_700_000_000);
        let (theirs, ours) = wrap_both(&alice, &b_pub, &r, 1_700_000_000).expect("wrap");

        let at_bob = open_chat(&bob, &b_pub, &theirs).expect("bob reads it");
        assert_eq!(at_bob.content, "are you there?");
        assert_eq!(at_bob.author, a_pub);
        assert_eq!(at_bob.peer, a_pub, "for bob the peer is alice");

        let at_alice = open_chat(&alice, &a_pub, &ours).expect("alice reads her own copy");
        assert_eq!(at_alice.content, "are you there?");
        assert_eq!(at_alice.peer, b_pub, "for alice the peer is bob");
        assert_eq!(at_alice.id, at_bob.id, "one message, one id, two copies");
    }

    #[test]
    fn our_own_copy_is_addressed_to_us() {
        let (alice, bob) = (key(1), key(2));
        let (a_pub, b_pub) = (xonly_hex(&alice), xonly_hex(&bob));
        let r = chat_rumor(&a_pub, &b_pub, "note to self", None, &[], 1_700_000_000);
        let (theirs, ours) = wrap_both(&alice, &b_pub, &r, 1_700_000_000).expect("wrap");
        assert_eq!(ours.tag("p"), Some(a_pub.as_str()));
        assert_eq!(theirs.tag("p"), Some(b_pub.as_str()));
        assert_ne!(ours.pubkey, theirs.pubkey);
    }

    #[test]
    fn a_reply_points_at_its_parent() {
        let (alice, bob) = (key(1), key(2));
        let (a_pub, b_pub) = (xonly_hex(&alice), xonly_hex(&bob));
        let first = chat_rumor(&a_pub, &b_pub, "question", None, &[], 1_700_000_000);
        let second = chat_rumor(
            &b_pub,
            &a_pub,
            "answer",
            Some(&first.id),
            &[],
            1_700_000_100,
        );
        let (to_alice, _) = wrap_both(&bob, &a_pub, &second, 1_700_000_100).expect("wrap");
        let got = open_chat(&alice, &a_pub, &to_alice).expect("open");
        assert_eq!(got.reply_to.as_deref(), Some(first.id.as_str()));
    }

    #[test]
    fn emoji_tags_ride_the_rumor_and_only_valid_codes_come_back() {
        let (alice, bob) = (key(1), key(2));
        let (a_pub, b_pub) = (xonly_hex(&alice), xonly_hex(&bob));
        let tags = vec![
            (
                "blobcat".to_string(),
                "data:image/png;base64,AA==".to_string(),
            ),
            ("Bad Code".to_string(), "data:x".to_string()),
            ("empty".to_string(), String::new()),
        ];
        let r = chat_rumor(&a_pub, &b_pub, "hi :blobcat:", None, &tags, 1_700_000_000);
        assert_eq!(r.tags.iter().filter(|t| t[0] == "emoji").count(), 3);
        let msg = open_rumor(&b_pub, &r).unwrap();
        assert_eq!(msg.emoji, vec![tags[0].clone()]);
    }

    #[test]
    fn a_message_between_other_people_is_refused() {
        let (alice, bob, carol) = (key(1), key(2), key(3));
        let (b_pub, c_pub) = (xonly_hex(&bob), xonly_hex(&carol));
        let r = chat_rumor(&b_pub, &c_pub, "about alice…", None, &[], 1_700_000_000);
        let to_alice = nip59::wrap(&bob, &xonly_hex(&alice), &r, 1_700_000_000).expect("wrap");
        let err = open_chat(&alice, &xonly_hex(&alice), &to_alice).expect_err("refused");
        assert!(
            err.contains("not part of a conversation we are in"),
            "{err}"
        );
    }

    #[test]
    fn only_chat_kinds_become_messages() {
        let (alice, bob) = (key(1), key(2));
        let b_pub = xonly_hex(&bob);
        let not_chat = event::rumor(&xonly_hex(&alice), 1_700_000_000, 9999, vec![], "x".into());
        let gift = nip59::wrap(&alice, &b_pub, &not_chat, 1_700_000_000).expect("wrap");
        assert!(open_chat(&bob, &b_pub, &gift).is_err());
    }

    #[test]
    fn the_dm_relay_list_round_trips() {
        let relays = vec!["wss://a.example".to_string(), "wss://b.example".to_string()];
        let e = dm_relay_list(&key(1), &relays, 1_700_000_000);
        assert_eq!(e.kind, KIND_DM_RELAYS);
        assert!(e.content.is_empty(), "the list carries no content");
        assert!(e.verify());
        assert_eq!(parse_dm_relay_list(&e), relays);
    }

    #[test]
    fn edit_rumor_targets_original_message() {
        let (alice, bob) = (key(1), key(2));
        let (a_pub, b_pub) = (xonly_hex(&alice), xonly_hex(&bob));
        let first = chat_rumor(&a_pub, &b_pub, "hello", None, &[], 1_700_000_000);
        let edited = chat_edit_rumor(&a_pub, &b_pub, &first.id, "hello world", &[], 1_700_000_010);
        assert_eq!(edited.kind, KIND_CHAT);
        assert_eq!(edit_target(&edited), Some(first.id.as_str()));
        let msg = open_rumor(&b_pub, &edited).expect("open edit rumor");
        assert_eq!(msg.content, "hello world");
        assert_eq!(msg.reply_to, None, "edit target is not a reply");
    }

    #[test]
    fn deletion_rumor_targets_original_message() {
        let (alice, bob) = (key(1), key(2));
        let (a_pub, b_pub) = (xonly_hex(&alice), xonly_hex(&bob));
        let first = chat_rumor(&a_pub, &b_pub, "sensitive info", None, &[], 1_700_000_000);
        let deleted = chat_deletion_rumor(&a_pub, &b_pub, &first.id, 1_700_000_020);
        assert_eq!(deleted.kind, KIND_DELETION);
        assert_eq!(deletion_target(&deleted), Some(first.id.as_str()));
    }
}
