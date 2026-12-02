//! Polls (`polls.rs`): the form, the card in a message row, a vote and its end.

use super::*;
use crate::poll_card::{DEFAULT_DURATION, DURATIONS};

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PollDuration {
    /// What `create_poll` takes.
    pub index: u32,
    pub label: String,
    /// `None`: open until its author or a moderator ends it.
    pub seconds: Option<u32>,
    pub default: bool,
}

/// The form's bounds, from the protocol.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PollRules {
    pub question_chars: u32,
    pub answer_chars: u32,
    pub min_answers: u32,
    pub max_answers: u32,
    pub durations: Vec<PollDuration>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PollAnswer {
    pub text: String,
    pub count: u32,
    /// Its share of the votes, 0–100, as the bar fills.
    pub percent: u32,
    pub chosen: bool,
    /// Who chose it, by display name, joined; empty on an anonymous poll.
    pub voters: String,
}

/// The poll card of a message row; the question is the row's `content`.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PollCard {
    pub answers: Vec<PollAnswer>,
    pub multiple: bool,
    pub anonymous: bool,
    pub changeable: bool,
    pub total: u32,
    pub open: bool,
    /// No press counts: ended, or a final vote already cast.
    pub locked: bool,
    /// Its author, or a moderator, may end it while open.
    pub can_end: bool,
    /// "Poll ended", "Ends in 3 h", "Open until ended", in the client's English.
    pub status: String,
    /// "Votes are final" is shown: open, no changing, none cast yet.
    pub final_note: bool,
    pub closes_at_millis: Option<i64>,
}

#[uniffi::export]
impl Core {
    pub fn poll_rules(&self) -> PollRules {
        PollRules {
            question_chars: crate::protocol::POLL_QUESTION_CHARS as u32,
            answer_chars: crate::protocol::POLL_OPTION_CHARS as u32,
            min_answers: crate::protocol::POLL_MIN_OPTIONS as u32,
            max_answers: crate::protocol::POLL_MAX_OPTIONS as u32,
            durations: DURATIONS
                .iter()
                .enumerate()
                .map(|(index, (seconds, label))| PollDuration {
                    index: index as u32,
                    label: label.to_string(),
                    seconds: *seconds,
                    default: index == DEFAULT_DURATION,
                })
                .collect(),
        }
    }

    /// The form's Post; blank answers are dropped and the rest checked as the server will.
    #[allow(clippy::too_many_arguments)]
    pub async fn create_poll(
        &self,
        channel_id: String,
        question: String,
        answers: Vec<String>,
        anonymous: bool,
        multiple: bool,
        changeable: bool,
        duration: u32,
    ) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            crate::poll_card::create(
                &inner.gateway()?,
                channel,
                &question,
                &answers,
                anonymous,
                multiple,
                changeable,
                duration as usize,
            )?;
            Ok(())
        })
        .await
    }

    /// A press on answer `option`: shown at once, then sent; a second press takes it back.
    pub async fn vote_poll(&self, message_id: String, option: u32) -> Answer<()> {
        let message = id(&message_id)?;
        self.run(move |inner| async move {
            let (channel, poll) = inner.held(message, |m| m.poll.clone())?;
            let poll = poll.ok_or(NOT_HERE)?;
            let option = u8::try_from(option).map_err(|_| CoreError::from(NOT_HERE))?;
            let me = inner.pubkey().unwrap_or_default();
            let gateway = inner.gateway()?;
            crate::poll_card::vote(
                inner.state()?,
                &gateway,
                channel,
                message,
                &poll,
                &me,
                option,
            );
            Ok(())
        })
        .await
    }

    pub async fn end_poll(&self, message_id: String) -> Answer<()> {
        let message = id(&message_id)?;
        self.run(move |inner| async move {
            let (channel, ()) = inner.held(message, |_| ())?;
            crate::poll_card::end(&inner.gateway()?, channel, message);
            Ok(())
        })
        .await
    }
}

pub(crate) fn poll_card(
    s: &AppState,
    m: &crate::protocol::Message,
    now: chrono::DateTime<chrono::Utc>,
) -> Option<PollCard> {
    let poll = m.poll.as_ref()?;
    let view = crate::poll_card::view(s, m.channel_id, poll, &m.author.pubkey, now);
    Some(PollCard {
        answers: poll
            .options
            .iter()
            .enumerate()
            .map(|(index, text)| PollAnswer {
                text: text.clone(),
                count: poll.counts.get(index).copied().unwrap_or(0),
                percent: crate::poll_card::percent(poll, index),
                chosen: poll.mine.contains(&(index as u8)),
                voters: view.names.get(index).cloned().unwrap_or_default(),
            })
            .collect(),
        multiple: poll.multiple,
        anonymous: poll.anonymous,
        changeable: poll.changeable,
        total: view.total,
        open: view.open,
        locked: view.locked,
        can_end: view.can_end,
        status: view.status,
        final_note: view.final_note,
        closes_at_millis: poll.closes_at.map(|at| at.timestamp_millis()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_counts_marks_mine_and_ends_when_its_time_is_up() {
        let mut s = AppState::empty();
        s.self_user = Some(crate::protocol::User {
            pubkey: "me".into(),
            username: "me".into(),
        });
        let now = chrono::Utc::now();
        let mut m: crate::protocol::Message = serde_json::from_value(serde_json::json!({
            "id": Id::new_v4(),
            "channel_id": Id::nil(),
            "author": {"pubkey": "me", "username": "me"},
            "content": "Lunch?",
            "created_at": "2026-11-30T10:00:00Z",
        }))
        .unwrap();
        m.poll = Some(crate::protocol::Poll {
            options: vec!["yes".into(), "no".into()],
            counts: vec![3, 1],
            voters: vec![Vec::new(), Vec::new()],
            mine: vec![0],
            changeable: false,
            closes_at: Some(now + chrono::Duration::hours(2)),
            ..Default::default()
        });
        let card = poll_card(&s, &m, now).unwrap();
        assert_eq!(card.total, 4);
        assert_eq!(
            (card.answers[0].percent, card.answers[0].chosen),
            (75, true)
        );
        assert!(card.open && card.locked && card.can_end && !card.final_note);
        assert_eq!(card.status, "Ends in 2 h");
        let later = poll_card(&s, &m, now + chrono::Duration::hours(3)).unwrap();
        assert!(!later.open && !later.can_end);
        assert_eq!(later.status, "Poll ended");
        m.poll = None;
        assert!(poll_card(&s, &m, now).is_none());
    }
}
