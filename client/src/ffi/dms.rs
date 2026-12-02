//! Direct messages and the chat's extras: what never touches the gateway (trap 7)
//! goes through the account's Nostr service, as the Dioxus composer sends it.

use super::*;
use crate::dm_standing::DmStanding as Standing;
use crate::nostr::service::NostrCmd;

#[uniffi::export]
impl Core {
    /// The Inbox, most recent first.
    pub async fn dms(&self) -> Answer<Vec<DmRow>> {
        self.read(Vec::new(), |s, _| project::dms(s, Standing::Inbox))
            .await
    }

    /// Messages from people you share no server with and have not added.
    pub async fn dm_requests(&self) -> Answer<Vec<DmRow>> {
        self.read(Vec::new(), |s, _| project::dms(s, Standing::Request))
            .await
    }

    pub async fn dm_request_count(&self) -> Answer<u32> {
        self.read(0, |s, _| s.dm_request_count() as u32).await
    }

    /// Opens a conversation already in the list, and reads it.
    pub async fn open_dm(&self, channel_id: String) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            let mut state = inner.state()?;
            crate::channel_selection::open_dm(&mut state, &inner.gateway_or_home(), channel);
            Ok(())
        })
        .await
    }

    /// An npub or a hex key, as the start-a-DM field takes it; the error is its English.
    pub fn pubkey_from_input(&self, input: String) -> Answer<String> {
        crate::identity::pubkey_from_input(&input).map_err(CoreError::from)
    }

    /// Opens (or reopens) the conversation with `pubkey`, which accepts it.
    pub async fn start_dm(&self, pubkey: String) -> Answer<()> {
        let peer = crate::identity::pubkey_from_input(&pubkey)?;
        self.nostr(NostrCmd::Open { peer }).await
    }

    /// This machine only; the relays keep their copy, and a new message reopens it.
    pub async fn forget_dm(&self, pubkey: String) -> Answer<()> {
        self.run(move |inner| async move {
            crate::state::forget_dm(inner.state()?, inner.settings()?, &pubkey);
            Ok(())
        })
        .await
    }

    pub async fn accept_dm_request(&self, pubkey: String) -> Answer<()> {
        self.run(move |inner| async move {
            inner.state()?.write().accept_dm(&pubkey);
            Ok(())
        })
        .await
    }

    pub async fn ignore_dm_request(&self, pubkey: String) -> Answer<()> {
        self.run(move |inner| async move {
            inner.state()?.write().ignore_dm(&pubkey);
            Ok(())
        })
        .await
    }

    /// Mutes the key in the public Nostr mute list: its messages are dropped.
    pub async fn block_dm(&self, pubkey: String) -> Answer<()> {
        self.nostr(NostrCmd::SetMute {
            peer: pubkey,
            mute: true,
        })
        .await
    }

    /// The public contact list (trap 9).
    pub async fn set_contact(&self, pubkey: String, keep: bool) -> Answer<()> {
        self.nostr(NostrCmd::SetContact { peer: pubkey, keep })
            .await
    }

    /// A DM the relays did not accept goes again.
    pub async fn retry(&self, message_id: String) -> Answer<()> {
        let message_id = id(&message_id)?;
        self.nostr(NostrCmd::Retry { message_id }).await
    }

    /// The conversation a notification tap opened (`dm_alerts::open_inbox`), until handled.
    pub async fn dm_notification_open(&self) -> Answer<Option<String>> {
        self.read(None, |s, _| s.dm_notification_open.map(|c| c.to_string()))
            .await
    }

    /// The front end shows the tapped conversation, as `MobileSocial` clears the mark.
    pub async fn dm_notification_handled(&self) -> Answer<()> {
        self.run(|inner| async move {
            let mut state = inner.state()?;
            if state.peek().dm_notification_open.is_some() {
                state.write().dm_notification_open = None;
            }
            Ok(())
        })
        .await
    }

    /// The DM home: DM mode on, the preferred conversation selected, as a phone's rail does.
    pub async fn select_dms(&self) -> Answer<()> {
        self.run(|inner| async move {
            crate::rail::open_dm_home(&mut inner.state()?.write(), true);
            Ok(())
        })
        .await
    }

    /// Saves or unsaves a held message, once the bookmark store is loaded and idle.
    pub async fn toggle_bookmark(&self, message_id: String) -> Answer<()> {
        let message = id(&message_id)?;
        self.run(move |inner| async move {
            let state = inner.state()?;
            let saved = {
                let s = state.peek();
                let held = s.messages.values().flatten().find(|m| m.id == message);
                held.and_then(|m| crate::bookmarks::SavedMessage::capture(&s, m))
            };
            let Some(saved) = saved else {
                return Err(NOT_HERE.into());
            };
            let account = inner.account()?;
            let store = account.bookmarks();
            let ready = {
                let held = store.state.peek();
                held.loaded && !held.busy
            };
            if ready {
                store.toggle(saved);
            }
            Ok(())
        })
        .await
    }

    /// Puts a picked emoji first in the recent list the quick reactions read.
    pub async fn note_emoji_used(&self, emoji: String) -> Answer<()> {
        self.run(move |inner| async move {
            crate::compose::note_emoji_used(inner.settings()?, &emoji);
            Ok(())
        })
        .await
    }

    /// Everyone `@` may complete to here, unranked.
    pub async fn mention_candidates(&self, channel_id: String) -> Answer<Vec<MentionCandidate>> {
        let channel = id(&channel_id)?;
        self.read(Vec::new(), move |s, _| {
            project::mention_candidates(s, channel)
        })
        .await
    }

    /// The built-in emoji with their shortcode names, in the pickers' order.
    pub fn unicode_emoji(&self) -> Vec<UnicodeEmoji> {
        project::unicode_emoji()
    }
}

impl Core {
    async fn nostr(&self, command: NostrCmd) -> Answer<()> {
        self.run(move |inner| async move {
            inner.account()?.nostr().send(command);
            Ok(())
        })
        .await
    }
}
