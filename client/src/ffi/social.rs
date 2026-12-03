//! Social and DMs beyond the list: contacts, the conversation on screen, a tap's
//! conversation, encrypted pictures and view-once ones (trap 7: no gateway here).

use std::collections::HashSet;

use super::*;
use crate::nostr::dm_image::Status;
use crate::nostr::service::NostrCmd;

const OPENING: &str = "Opening…";
const NOT_YOURS_TO_OPEN: &str = "Only the person it was sent to can open it.";
const ACCEPT_TO_OPEN: &str = "View-once picture — accept this conversation to open it.";
pub(super) const NOT_VIEW_ONCE: &str = "That picture is not a view-once picture.";

/// `nostr::call_history::Outcome`, already Missed once a ring ran out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CallOutcome {
    Started,
    Missed,
    Failed,
    Busy,
    Declined,
    Answered,
}

/// A call-history entry: `outgoing` when I was the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct CallRecord {
    pub outcome: CallOutcome,
    pub outgoing: bool,
}

/// A conversation's newest message for the list; `at_millis` is corrected (trap 18).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DmLast {
    pub at_millis: i64,
    pub mine: bool,
    pub content: String,
    pub plain: String,
    pub image: bool,
    pub call: Option<CallRecord>,
}

/// Someone in my Nostr contact list, `name` resolved (trap 8).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Contact {
    pub pubkey: String,
    pub name: String,
    pub avatar: Option<String>,
}

/// `nostr::dm_image::Status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DmImageStatus {
    Uploading,
    Loading,
    Waiting,
    Evicted,
    Failed,
    UploadFailed,
    Ready,
}

#[uniffi::export]
impl Core {
    /// My public contact list, myself left out, as the Social panel lists it.
    pub async fn contacts(&self) -> Answer<Vec<Contact>> {
        self.read(Vec::new(), |s, _| contacts(s)).await
    }

    /// A conversation a notification tap asked for, until `dm_notification_handled`.
    pub async fn dm_notification_open(&self) -> Answer<Option<String>> {
        self.read(None, |s, _| s.dm_notification_open.map(|c| c.to_string()))
            .await
    }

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

    /// Whether the selected conversation is on screen: only then is it being
    /// read, and its count and alerts held back.
    pub async fn set_dm_pane_open(&self, open: bool) -> Answer<()> {
        self.run(move |inner| async move {
            crate::account_state::show_dm_pane(inner.state()?, open);
            Ok(())
        })
        .await
    }

    pub async fn set_dm_muted(&self, channel_id: String, muted: bool) -> Answer<()> {
        self.set_channel_muted(channel_id, muted).await
    }

    /// A row is on screen or gone: a picture loads only while someone looks,
    /// and leaves memory after. The front end is one view per message, which
    /// reloads as the chat's view does whenever the picture is due again.
    pub async fn watch_dm_image(&self, message_id: String, watching: bool) -> Answer<()> {
        let message = id(&message_id)?;
        self.run(move |inner| async move {
            let account = inner.account()?;
            let mut state = account.state();
            let held = inner.dm_viewers.borrow_mut().remove(&message);
            if let Some((viewer, task)) = held {
                if watching {
                    inner
                        .dm_viewers
                        .borrow_mut()
                        .insert(message, (viewer, task));
                    return Ok(());
                }
                task.cancel();
                if let Some(image) = state.write().dm_images.get_mut(&message) {
                    image.leave(viewer);
                }
                return Ok(());
            }
            if !watching {
                return Ok(());
            }
            let Some(channel) = state.peek().dm_images.get(&message).map(|i| i.channel_id) else {
                return Err(NOT_HERE.into());
            };
            let viewer = uuid::Uuid::new_v4();
            crate::dm_image_view::see(state, message, viewer, false);
            let owner = account.identity().pubkey.clone();
            let watch = async move {
                let mut changes = state.changes();
                loop {
                    let load = crate::dm_image_view::due_load(
                        state,
                        owner.clone(),
                        channel,
                        message,
                        viewer,
                    );
                    if let Some(load) = load {
                        load.await;
                    }
                    if changes.changed().await.is_err() {
                        break;
                    }
                }
            };
            let task = account.owned(|| crate::service_task::spawn(watch));
            inner
                .dm_viewers
                .borrow_mut()
                .insert(message, (viewer, task));
            Ok(())
        })
        .await
    }

    /// A ready picture's bytes, held in memory only; `original` loads the full
    /// size for the viewer, as its upgrade does, without keeping it here.
    pub async fn dm_image(&self, message_id: String, original: bool) -> Answer<Option<Vec<u8>>> {
        let message = id(&message_id)?;
        self.run(move |inner| async move {
            let (ready, descriptor, owner) = {
                let account = inner.account()?;
                let state = account.state();
                let s = state.read();
                let Some(image) = s.dm_images.get(&message) else {
                    return Ok(None);
                };
                let ready = image.ready().map(|(data, full)| (data.clone(), full));
                let descriptor = (original
                    && ready.as_ref().is_none_or(|(_, full)| !full)
                    && crate::dm_image_view::allowed(&s, image.channel_id))
                .then(|| image.descriptor.clone());
                (ready, descriptor, account.identity().pubkey.clone())
            };
            let data = match descriptor {
                Some(descriptor) => crate::nostr::dm_image::load_original(&owner, &descriptor)
                    .await
                    .ok()
                    .map(std::sync::Arc::new),
                None => ready.map(|(data, _)| data),
            };
            Ok(data.and_then(|d| crate::chat_image::data_url_bytes(&d).ok()))
        })
        .await
    }

    /// A failed or evicted download, again; an upload goes again through the service.
    pub async fn retry_dm_image(&self, message_id: String) -> Answer<()> {
        let message = id(&message_id)?;
        self.run(move |inner| async move {
            let account = inner.account()?;
            crate::dm_image_view::retry(&mut account.state().write(), account.nostr(), message);
            Ok(())
        })
        .await
    }

    /// Stops one of my pictures still going out.
    pub async fn cancel_dm_image(&self, message_id: String) -> Answer<()> {
        let message_id = id(&message_id)?;
        self.run(move |inner| async move {
            inner
                .account()?
                .nostr()
                .send(NostrCmd::CancelImage { message_id });
            Ok(())
        })
        .await
    }

    /// Opening spends it: the message is deleted and these bytes are the only copy
    /// left. A failure is also `error()`.
    pub async fn open_view_once(&self, channel_id: String, message_id: String) -> Answer<Vec<u8>> {
        let (channel, message) = (id(&channel_id)?, id(&message_id)?);
        self.run(move |inner| async move {
            let (state, nostr, me) = {
                let account = inner.account()?;
                let me = account.identity().pubkey.clone();
                (account.state(), account.nostr().clone(), me)
            };
            let descriptor = {
                let s = state.peek();
                let image = s.dm_images.get(&message).ok_or(NOT_HERE)?;
                if !image.descriptor.view_once {
                    return Err(NOT_VIEW_ONCE.into());
                }
                let (mine, accepted) =
                    crate::dm_image_view::view_once_standing(&s, &me, channel, message);
                if mine {
                    return Err(NOT_YOURS_TO_OPEN.into());
                }
                if !accepted {
                    return Err(ACCEPT_TO_OPEN.into());
                }
                image.descriptor.clone()
            };
            if !inner.opening.borrow_mut().insert(message) {
                return Err(OPENING.into());
            }
            let mut shown = None;
            let done = crate::dm_image_view::open_view_once(
                state,
                nostr,
                channel,
                message,
                descriptor,
                |data| shown = Some(data),
            )
            .await;
            inner.opening.borrow_mut().remove(&message);
            done?;
            let data = shown.ok_or(NOT_HERE)?;
            Ok(crate::chat_image::data_url_bytes(&data)?)
        })
        .await
    }
}

/// Each watched picture's one view, and the task that loads it when due.
pub(super) type Viewers =
    RefCell<std::collections::HashMap<Id, (uuid::Uuid, crate::service_task::Task)>>;

/// Being opened: a second press waits for the first, as the button disables itself.
pub(super) type Opening = RefCell<HashSet<Id>>;

pub(crate) fn contacts(s: &AppState) -> Vec<Contact> {
    let me = s.self_user.as_ref().map(|u| u.pubkey.as_str());
    s.contacts
        .contacts
        .iter()
        .filter(|c| Some(c.pubkey.as_str()) != me)
        .map(|c| Contact {
            name: s.display_name(&c.pubkey),
            avatar: project::picture(s, &c.pubkey, false, false),
            pubkey: c.pubkey.clone(),
        })
        .collect()
}

fn outcome(o: crate::nostr::call_history::Outcome) -> CallOutcome {
    use crate::nostr::call_history::Outcome as O;
    match o {
        O::Started => CallOutcome::Started,
        O::Missed => CallOutcome::Missed,
        O::Failed => CallOutcome::Failed,
        O::Busy => CallOutcome::Busy,
        O::Declined => CallOutcome::Declined,
        O::Answered => CallOutcome::Answered,
    }
}

/// The entry's outcome as of `now` (seconds), as `CallHistoryRow` labels it.
pub(crate) fn call_record(s: &AppState, message: Id, now: i64) -> Option<CallRecord> {
    let entry = s.dm_call_history.get(&message)?;
    let me = s.self_user.as_ref().map(|u| u.pubkey.as_str())?;
    Some(CallRecord {
        outcome: outcome(entry.outcome(now, s.clock_offset(&entry.record.caller))),
        outgoing: entry.record.caller == me,
    })
}

/// A chat row is a call entry only once the entry is confirmed, as the chat draws it.
pub(crate) fn row_call(s: &AppState, m: &crate::protocol::Message, now: i64) -> Option<CallRecord> {
    let confirmed = s.dm_call_history.get(&m.id).is_some_and(|e| e.confirmed);
    let dm = s.dm_of(m.channel_id).is_some();
    (dm && confirmed)
        .then(|| call_record(s, m.id, now))
        .flatten()
}

pub(crate) fn dm_last(s: &AppState, channel: Id, now: i64) -> Option<DmLast> {
    let m = s.dm_last_message(channel)?;
    let me = s.self_user.as_ref().map(|u| u.pubkey.as_str());
    let content = crate::dm_transfer::Invitation::display_text(&m.content);
    Some(DmLast {
        at_millis: m.created_at.timestamp_millis(),
        mine: Some(m.author.pubkey.as_str()) == me,
        content: content.to_owned(),
        plain: crate::features::markup_parse::plain(content),
        image: m.image.is_some(),
        call: call_record(s, m.id, now),
    })
}

pub(crate) fn dm_image_status(status: &Status) -> DmImageStatus {
    match status {
        Status::Uploading => DmImageStatus::Uploading,
        Status::UploadFailed(_) => DmImageStatus::UploadFailed,
        Status::Waiting => DmImageStatus::Waiting,
        Status::Loading { .. } => DmImageStatus::Loading,
        Status::Ready { .. } => DmImageStatus::Ready,
        Status::Evicted => DmImageStatus::Evicted,
        Status::Failed(_) => DmImageStatus::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nostr::call_history::{Outcome, Record};

    fn me(s: &mut AppState, pubkey: &str) {
        s.self_user = Some(crate::protocol::User {
            pubkey: pubkey.into(),
            username: "me".into(),
        });
    }

    fn message(id: Id, channel: Id, author: &str, content: &str) -> crate::protocol::Message {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "channel_id": channel,
            "author": {"pubkey": author, "username": author},
            "content": content,
            "created_at": "2026-11-30T10:00:00Z",
        }))
        .unwrap()
    }

    #[test]
    fn contacts_leave_me_out_and_resolve_names() {
        let mut s = AppState::empty();
        me(&mut s, "me");
        for pubkey in ["me", "pat"] {
            s.contacts = std::mem::take(&mut s.contacts).with(crate::nostr::nip02::Contact {
                pubkey: pubkey.into(),
                relay: None,
                petname: None,
            });
        }
        let listed = contacts(&s);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].pubkey, "pat");
        assert_eq!(listed[0].name, s.display_name("pat"));
    }

    #[test]
    fn the_last_message_says_who_sent_it_and_how_it_reads() {
        let mut s = AppState::empty();
        me(&mut s, "me");
        let channel = crate::nostr::nip17::conversation_id("pat");
        s.dms.push(crate::state::DmInfo {
            channel_id: channel,
            other_pubkey: "pat".into(),
        });
        assert_eq!(dm_last(&s, channel, 0), None);
        let m = message(Id::new_v4(), channel, "me", "**hi**");
        s.messages.insert(channel, vec![m.clone()]);
        let last = dm_last(&s, channel, 0).unwrap();
        assert!(last.mine && !last.image && last.call.is_none());
        assert_eq!(
            (last.content.as_str(), last.plain.as_str()),
            ("**hi**", "hi")
        );
        assert_eq!(last.at_millis, m.created_at.timestamp_millis());
    }

    #[test]
    fn a_call_entry_is_a_record_once_its_caller_confirmed_it() {
        let mut s = AppState::empty();
        me(&mut s, "me");
        let record = Record {
            version: 1,
            call_id: uuid::Uuid::new_v4(),
            caller: "pat".into(),
            callee: "me".into(),
            started_at: 0,
            outcome: Outcome::Started,
        };
        let channel = crate::nostr::nip17::conversation_id("pat");
        let row = message(record.id(), channel, "pat", "[Voice call]");
        crate::nostr::call_history::merge(&mut s, "me", record.clone(), "me", 0);
        assert_eq!(row_call(&s, &row, 0), None, "a callee cannot attest a call");
        crate::nostr::call_history::merge(&mut s, "me", record, "pat", 0);
        let rung = call_record(&s, row.id, 1).unwrap();
        assert_eq!(
            rung,
            CallRecord {
                outcome: CallOutcome::Started,
                outgoing: false
            }
        );
        assert_eq!(
            row_call(&s, &row, 100).unwrap().outcome,
            CallOutcome::Missed
        );
    }
    #[test]
    fn every_picture_status_has_its_name() {
        assert_eq!(dm_image_status(&Status::Waiting), DmImageStatus::Waiting);
        assert_eq!(
            dm_image_status(&Status::UploadFailed("x".into())),
            DmImageStatus::UploadFailed
        );
        assert_eq!(dm_image_status(&Status::Evicted), DmImageStatus::Evicted);
    }
}
