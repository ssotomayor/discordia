//! A poll: the form's choices and send, the card's reading of a poll, and a vote.

use crate::protocol::{ClientMessage, Id, Permission, Poll};
use crate::state::{AppState, GatewayTx};
use crate::store::{Store, prelude::*};

pub(crate) const DURATIONS: &[(Option<u32>, &str)] = &[
    (Some(60 * 60), "1 hour"),
    (Some(4 * 60 * 60), "4 hours"),
    (Some(24 * 60 * 60), "1 day"),
    (Some(3 * 24 * 60 * 60), "3 days"),
    (Some(7 * 24 * 60 * 60), "1 week"),
    (None, "Until I end it"),
];
pub(crate) const DEFAULT_DURATION: usize = 2;

/// The composer offers a poll only in a guild channel of a server that takes them.
pub(crate) fn polls_allowed(s: &AppState, is_dm: bool) -> bool {
    !is_dm && s.server_polls
}

/// The form's Post: answers left blank are dropped, the rest checked as the server will.
#[allow(clippy::too_many_arguments)]
pub(crate) fn create(
    gateway: &GatewayTx,
    channel_id: Id,
    question: &str,
    answers: &[String],
    anonymous: bool,
    multiple: bool,
    changeable: bool,
    duration: usize,
) -> Result<(), String> {
    let filled: Vec<String> = answers
        .iter()
        .filter(|a| !a.trim().is_empty())
        .cloned()
        .collect();
    let (question, options) = crate::protocol::validate_poll(question, &filled)?;
    gateway.send(ClientMessage::CreatePoll {
        channel_id,
        question,
        options,
        anonymous,
        multiple,
        changeable,
        duration_secs: DURATIONS
            .get(duration)
            .unwrap_or(&DURATIONS[DEFAULT_DURATION])
            .0,
    });
    Ok(())
}

/// What a press on `option` makes the voter's choices.
pub(crate) fn next_choices(poll: &Poll, option: u8) -> Vec<u8> {
    let mut next = poll.mine.clone();
    if poll.multiple {
        match next.iter().position(|&c| c == option) {
            Some(at) => {
                next.remove(at);
            }
            None => {
                next.push(option);
                next.sort_unstable();
            }
        }
    } else if next == [option] {
        next.clear();
    } else {
        next = vec![option];
    }
    next
}

/// Shows a vote before the server confirms it; its `PollUpdate` then replaces the counts.
pub(crate) fn choose(poll: &mut Poll, me: &str, next: Vec<u8>) {
    for &old in &poll.mine {
        if let Some(count) = poll.counts.get_mut(usize::from(old)) {
            *count = count.saturating_sub(1);
        }
    }
    for list in &mut poll.voters {
        list.retain(|voter| voter != me);
    }
    for &new in &next {
        if let Some(count) = poll.counts.get_mut(usize::from(new)) {
            *count += 1;
        }
        if !poll.anonymous
            && let Some(list) = poll.voters.get_mut(usize::from(new))
        {
            list.push(me.to_string());
        }
    }
    poll.mine = next;
}

pub(crate) fn time_left(
    until: chrono::DateTime<chrono::Utc>,
    now: chrono::DateTime<chrono::Utc>,
) -> String {
    let secs = (until - now).num_seconds().max(0);
    match secs {
        0..60 => crate::i18n::text("Ends in under a minute", &[]),
        60..3600 => crate::i18n::text("Ends in {0} min", &[(secs / 60).to_string()]),
        3600..86_400 => crate::i18n::text("Ends in {0} h", &[(secs / 3600).to_string()]),
        _ => crate::i18n::text("Ends in {0} d", &[(secs / 86_400).to_string()]),
    }
}

/// The card's reading of a poll at `now`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct View {
    pub open: bool,
    /// No press counts: ended, or a final vote already cast.
    pub locked: bool,
    pub can_end: bool,
    /// Who chose each answer, joined, by display name.
    pub names: Vec<String>,
    pub total: u32,
    pub status: String,
    /// Open, final votes, and none cast yet.
    pub final_note: bool,
}

pub(crate) fn view(
    s: &AppState,
    channel_id: Id,
    poll: &Poll,
    author: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> View {
    let open = poll.is_open(now);
    let me = s
        .self_user
        .as_ref()
        .map(|u| u.pubkey.clone())
        .unwrap_or_default();
    let moderates = s
        .channels
        .iter()
        .find(|c| c.id == channel_id)
        .is_some_and(|c| s.can(c.guild_id, Permission::ManageMessages));
    let names = poll
        .voters
        .iter()
        .map(|voters| {
            voters
                .iter()
                .map(|v| s.display_name(v))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .collect();
    let status = if !open {
        crate::i18n::text("Poll ended", &[])
    } else if let Some(at) = poll.closes_at {
        time_left(at, now)
    } else {
        crate::i18n::text("Open until ended", &[])
    };
    View {
        open,
        locked: !open || (!poll.changeable && !poll.mine.is_empty()),
        can_end: open && (author == me || moderates),
        names,
        total: poll.total(),
        status,
        final_note: open && !poll.changeable && poll.mine.is_empty(),
    }
}

/// An answer's share of the votes, as the card's bar fills.
pub(crate) fn percent(poll: &Poll, index: usize) -> u32 {
    let total = poll.total();
    let count = poll.counts.get(index).copied().unwrap_or(0);
    if total == 0 {
        0
    } else {
        count * 100 / total.max(1)
    }
}

/// A press on an answer: shown at once, then sent. A final vote already cast takes none.
pub(crate) fn vote(
    mut state: Store<AppState>,
    gateway: &GatewayTx,
    channel_id: Id,
    message_id: Id,
    poll: &Poll,
    me: &str,
    option: u8,
) {
    let next = next_choices(poll, option);
    if !poll.changeable && !poll.mine.is_empty() {
        return;
    }
    if let Some(shown) = state
        .write()
        .messages
        .get_mut(&channel_id)
        .and_then(|msgs| msgs.iter_mut().find(|m| m.id == message_id))
        .and_then(|m| m.poll.as_mut())
    {
        choose(shown, me, next.clone());
    }
    gateway.send(ClientMessage::VotePoll {
        channel_id,
        message_id,
        choices: next,
    });
}

pub(crate) fn end(gateway: &GatewayTx, channel_id: Id, message_id: Id) {
    gateway.send(ClientMessage::ClosePoll {
        channel_id,
        message_id,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poll(multiple: bool, anonymous: bool) -> Poll {
        Poll {
            options: vec!["a".into(), "b".into(), "c".into()],
            multiple,
            anonymous,
            changeable: true,
            counts: vec![0, 0, 0],
            voters: if anonymous {
                Vec::new()
            } else {
                vec![Vec::new(); 3]
            },
            ..Default::default()
        }
    }

    #[test]
    fn a_press_picks_moves_or_takes_back_a_single_choice() {
        let mut p = poll(false, false);
        assert_eq!(next_choices(&p, 1), vec![1]);
        p.mine = vec![1];
        assert_eq!(next_choices(&p, 2), vec![2]);
        assert_eq!(next_choices(&p, 1), Vec::<u8>::new());
    }

    #[test]
    fn a_press_toggles_one_answer_of_a_multiple_choice() {
        let mut p = poll(true, false);
        p.mine = vec![2];
        assert_eq!(next_choices(&p, 0), vec![0, 2]);
        p.mine = vec![0, 2];
        assert_eq!(next_choices(&p, 2), vec![0]);
    }

    #[test]
    fn an_early_vote_moves_counts_and_names_only_on_a_public_poll() {
        let mut p = poll(false, false);
        choose(&mut p, "me", vec![1]);
        assert_eq!(
            (p.counts.clone(), p.voters[1].clone()),
            (vec![0, 1, 0], vec!["me".to_string()])
        );
        choose(&mut p, "me", vec![2]);
        assert_eq!(p.counts, vec![0, 0, 1]);
        assert!(p.voters[1].is_empty());

        let mut hidden = poll(false, true);
        choose(&mut hidden, "me", vec![0]);
        assert_eq!(hidden.counts, vec![1, 0, 0]);
        assert!(hidden.voters.is_empty());
        assert_eq!(hidden.mine, vec![0]);
    }
}
