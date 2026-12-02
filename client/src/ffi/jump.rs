//! Jumping to a message (search, pins, a reply's quote, saved messages): `Chat`'s
//! jump effect, run per quiet frame, fetching older pages until the row is held.

use super::*;
use crate::chat_view::JumpStep;

/// Older pages already asked for, and the row found for the list to scroll to.
#[derive(Default)]
pub(super) struct Jump {
    fetched: Option<i64>,
    found: Option<(Id, Id, Id)>,
}

pub(super) type JumpSlot = RefCell<Jump>;

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MessageJump {
    pub channel_id: String,
    pub message_id: String,
    /// The first row of its page of 50: bring that page in, then the row.
    pub page_first_id: String,
    /// Still fetching older history; `false` once the row is held: scroll and highlight it.
    pub loading: bool,
}

#[uniffi::export]
impl Core {
    /// Jump: `at_ms` is the message's time (a result's or a quote's). Only for
    /// the channel on screen; a DM's history is never fetched (trap 7).
    pub async fn jump_to_message(
        &self,
        channel_id: String,
        message_id: String,
        at_ms: i64,
    ) -> Answer<()> {
        let (channel, message) = (id(&channel_id)?, id(&message_id)?);
        self.run(move |inner| async move {
            inner.jump.borrow_mut().found = None;
            inner.state()?.write().message_jump = Some((channel, message, at_ms));
            inner.observe_jump();
            Ok(())
        })
        .await
    }

    /// The jump under way or done in `channel_id`; `None` once dropped or acknowledged.
    pub async fn message_jump(&self, channel_id: String) -> Answer<Option<MessageJump>> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            let pending = inner.state()?.peek().message_jump;
            Ok(message_jump(channel, pending, inner.jump.borrow().found))
        })
        .await
    }

    /// The list scrolled to it and marked it.
    pub async fn jump_done(&self) -> Answer<()> {
        self.run(|inner| async move {
            inner.jump.borrow_mut().found = None;
            Ok(())
        })
        .await
    }
}

impl Inner {
    /// One pass of the jump effect, against the channel on screen.
    pub(super) fn observe_jump(&self) {
        let Ok(mut state) = self.state() else { return };
        let Some(jump) = state.peek().message_jump else {
            return;
        };
        let selected = state.peek().selected_channel;
        let step = crate::chat_view::jump_step(&state.peek(), selected, jump);
        match step {
            JumpStep::Drop => state.write().message_jump = None,
            JumpStep::Found { page, target } => {
                state.write().message_jump = None;
                self.jump.borrow_mut().found = Some((jump.0, page, target));
                self.listener.changed();
            }
            JumpStep::Fetch { before_ms } => {
                let mut held = self.jump.borrow_mut();
                if held.fetched != Some(before_ms)
                    && let Ok(gateway) = self.gateway()
                {
                    held.fetched = Some(before_ms);
                    gateway.send(crate::chat_view::jump_fetch(jump.0, before_ms));
                }
            }
            JumpStep::Wait => {}
        }
    }
}

pub(crate) fn message_jump(
    channel: Id,
    pending: Option<(Id, Id, i64)>,
    found: Option<(Id, Id, Id)>,
) -> Option<MessageJump> {
    if let Some((c, page, target)) = found.filter(|(c, ..)| *c == channel) {
        return Some(MessageJump {
            channel_id: c.to_string(),
            message_id: target.to_string(),
            page_first_id: page.to_string(),
            loading: false,
        });
    }
    pending
        .filter(|(c, ..)| *c == channel)
        .map(|(c, target, _)| MessageJump {
            channel_id: c.to_string(),
            message_id: target.to_string(),
            page_first_id: String::new(),
            loading: true,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(channel: Id, at: i64) -> crate::protocol::Message {
        serde_json::from_value(serde_json::json!({
            "id": Id::new_v4(),
            "channel_id": channel,
            "author": {"pubkey": "a", "username": "a"},
            "content": "hi",
            "created_at": chrono::DateTime::from_timestamp_millis(at).unwrap(),
        }))
        .unwrap()
    }

    #[test]
    fn a_jump_fetches_back_until_the_row_is_held_then_names_its_page() {
        let mut s = AppState::empty();
        let channel = Id::new_v4();
        let held: Vec<_> = (0..60).map(|i| message(channel, 1_000 + i)).collect();
        s.messages.insert(channel, held[55..].to_vec());
        let target = held[3].id;
        let jump = (channel, target, 1_003);
        assert_eq!(
            crate::chat_view::jump_step(&s, Some(channel), jump),
            JumpStep::Fetch { before_ms: 1_055 }
        );
        assert_eq!(
            crate::chat_view::jump_step(&s, Some(Id::new_v4()), jump),
            JumpStep::Drop,
            "only in the channel on screen"
        );
        s.messages.insert(channel, held.clone());
        assert_eq!(
            crate::chat_view::jump_step(&s, Some(channel), jump),
            JumpStep::Found {
                page: held[0].id,
                target
            }
        );
        let older = (channel, Id::new_v4(), 1_200);
        assert_eq!(
            crate::chat_view::jump_step(&s, Some(channel), older),
            JumpStep::Drop,
            "newer than the oldest held yet not held: gone"
        );
        let shown = message_jump(channel, Some(jump), None).unwrap();
        assert!(shown.loading);
        let shown = message_jump(channel, None, Some((channel, held[0].id, target))).unwrap();
        assert!(!shown.loading && shown.page_first_id == held[0].id.to_string());
        assert!(message_jump(Id::new_v4(), Some(jump), None).is_none());
    }
}
