//! A guild's events (`events.rs`): asking for them, how the dialog lists and words
//! them, and the form's local dates and times.

use chrono::{DateTime, Datelike, Local, NaiveDate, TimeZone, Timelike, Utc};

use crate::protocol::{ChannelKind, ClientMessage, EventDraft, EventRepeat, GuildEvent, Id};
use crate::state::{AppState, GatewayTx};
use crate::store::{Store, prelude::*};

pub(crate) const REPEATS: &[(EventRepeat, &str)] = &[
    (EventRepeat::Never, "Does not repeat"),
    (EventRepeat::Daily, "Every day"),
    (EventRepeat::Weekly, "Every week"),
    (EventRepeat::Monthly, "Every month"),
    (EventRepeat::Yearly, "Every year"),
];

pub(crate) const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub(crate) fn month_name(month: u32) -> String {
    crate::i18n::label(MONTHS[(month as usize).saturating_sub(1) % 12]).to_string()
}

/// Day, month, year in the order the language writes them.
pub(crate) fn shown_date(date: NaiveDate) -> String {
    crate::i18n::text(
        "{0} {1} {2}",
        &[
            date.day().to_string(),
            month_name(date.month()),
            date.year().to_string(),
        ],
    )
}

/// Asks once per guild and session: clearing the session empties the map, so a
/// reconnect asks again. The empty list stands for a question already asked.
pub(crate) fn request(mut state: Store<AppState>, gateway: &GatewayTx, guild_id: Id) {
    let s = state.read();
    if !s.server_events || s.guild_events.contains_key(&guild_id) {
        return;
    }
    drop(s);
    state.write().guild_events.insert(guild_id, Vec::new());
    gateway.send(ClientMessage::FetchGuildEvents { guild_id });
}

pub(crate) fn local(at: DateTime<Utc>, format: &str) -> String {
    at.with_timezone(&Local).format(format).to_string()
}

pub(crate) fn local_parts(at: DateTime<Utc>) -> (NaiveDate, (u32, u32)) {
    let at = at.with_timezone(&Local);
    (at.date_naive(), (at.hour(), at.minute()))
}

pub(crate) fn local_instant(date: NaiveDate, (hour, minute): (u32, u32)) -> Option<DateTime<Utc>> {
    let naive = date.and_hms_opt(hour, minute, 0)?;
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|at| at.with_timezone(&Utc))
}

/// An all-day span: local midnight of its first day to that of the day after its last.
pub(crate) fn day_span(
    first: NaiveDate,
    last: NaiveDate,
) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    Some((
        local_instant(first, (0, 0))?,
        local_instant(last.succ_opt()?, (0, 0))?,
    ))
}

/// The last day an all-day event covers: its end is the next day's midnight.
pub(crate) fn last_day(ends_at: DateTime<Utc>) -> NaiveDate {
    local_parts(ends_at - chrono::Duration::seconds(1)).0
}

pub(crate) fn shown_when(event: &GuildEvent, start: DateTime<Utc>, end: DateTime<Utc>) -> String {
    let first = local_parts(start).0;
    if event.all_day {
        let last = last_day(end);
        let days = if last > first {
            format!("{} – {}", shown_date(first), shown_date(last))
        } else {
            shown_date(first)
        };
        crate::i18n::text("All day · {0}", &[days])
    } else {
        format!("{} · {}", shown_date(first), local(start, "%H:%M"))
    }
}

/// The dialog's line under an event's name: live, its next run, or ended.
pub(crate) fn when(
    event: &GuildEvent,
    run: Option<(DateTime<Utc>, DateTime<Utc>)>,
    now: DateTime<Utc>,
) -> String {
    match run {
        Some((start, _)) if start <= now && event.all_day => {
            crate::i18n::text("Happening now · all day", &[])
        }
        Some((start, end)) if start <= now => {
            crate::i18n::text("Happening now · until {0}", &[local(end, "%H:%M")])
        }
        Some((start, end)) => shown_when(event, start, end),
        None => crate::i18n::text("Ended", &[]),
    }
}

pub(crate) fn host_label(state: &AppState, channel_id: Option<Id>) -> Option<String> {
    let channel = state.channels.iter().find(|c| Some(c.id) == channel_id)?;
    Some(match channel.kind {
        ChannelKind::Voice => format!("🔊 {}", channel.name),
        _ => format!("# {}", channel.name),
    })
}

pub(crate) fn repeat_label(repeat: EventRepeat) -> String {
    let label = REPEATS
        .iter()
        .find(|(r, _)| *r == repeat)
        .map_or("Does not repeat", |(_, l)| l);
    crate::i18n::label(label).to_string()
}

/// An event, its current or next run, its host and its cover as the event holds it.
pub(crate) type EventRow = (
    GuildEvent,
    Option<(DateTime<Utc>, DateTime<Utc>)>,
    Option<String>,
    Option<String>,
);

/// The dialog's list: the next to run first, ended ones last.
pub(crate) fn rows(s: &AppState, guild_id: Id, now: DateTime<Utc>) -> Vec<EventRow> {
    let mut events: Vec<EventRow> = s
        .guild_events
        .get(&guild_id)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|e| {
            let run = e.occurrence(now);
            let host = host_label(s, e.channel_id);
            let cover = e.cover.clone();
            (e, run, host, cover)
        })
        .collect();
    events.sort_by_key(|(e, run, ..)| (run.is_none(), run.map_or(e.starts_at, |r| r.0)));
    events
}

/// The channels an event may be held in.
pub(crate) fn hosts(s: &AppState, guild_id: Id) -> Vec<(Id, String)> {
    s.channels
        .iter()
        .filter(|c| {
            c.guild_id == guild_id && matches!(c.kind, ChannelKind::Text | ChannelKind::Voice)
        })
        .map(|c| (c.id, host_label(s, Some(c.id)).unwrap_or_default()))
        .collect()
}

/// A cover picked for an event may be as large as an avatar.
pub(crate) fn cover_limit(s: &AppState) -> usize {
    s.file_policy().max_avatar_bytes as usize
}

/// The form's default run: the next full hour, for an hour.
pub(crate) fn default_span(event: Option<&GuildEvent>) -> (DateTime<Utc>, DateTime<Utc>) {
    match event {
        Some(e) => (e.starts_at, e.ends_at),
        None => {
            let next = Local::now() + chrono::Duration::hours(1);
            let start = next
                .with_minute(0)
                .and_then(|t| t.with_second(0))
                .and_then(|t| t.with_nanosecond(0))
                .unwrap_or(next)
                .with_timezone(&Utc);
            (start, start + chrono::Duration::hours(1))
        }
    }
}

/// The form's fields as it holds them: local days, and times as hour and minute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Form {
    pub name: String,
    pub description: String,
    pub all_day: bool,
    pub start_date: NaiveDate,
    pub start_time: (u32, u32),
    pub end_date: NaiveDate,
    pub end_time: (u32, u32),
    pub repeat: EventRepeat,
    pub host: Option<Id>,
    pub cover: Option<String>,
}

impl Form {
    /// What the form opens on: `event`'s values, or a fresh hour.
    pub(crate) fn of(event: Option<&GuildEvent>) -> Self {
        let (start, end) = default_span(event);
        let all_day = event.is_some_and(|e| e.all_day);
        Self {
            name: event.map(|e| e.name.clone()).unwrap_or_default(),
            description: event.map(|e| e.description.clone()).unwrap_or_default(),
            all_day,
            start_date: local_parts(start).0,
            start_time: local_parts(start).1,
            end_date: if all_day {
                last_day(end)
            } else {
                local_parts(end).0
            },
            end_time: local_parts(end).1,
            repeat: event.map_or(EventRepeat::Never, |e| e.repeat),
            host: event.and_then(|e| e.channel_id),
            cover: event.and_then(|e| e.cover.clone()),
        }
    }
}

/// The form's Save: the span from its local days and times, then the protocol's checks.
pub(crate) fn save(
    gateway: &GatewayTx,
    guild_id: Id,
    editing: Option<Id>,
    form: &Form,
) -> Result<(), String> {
    // All day is one day: the form shows no end, so a stale `end_date` must not widen it.
    let span = if form.all_day {
        day_span(form.start_date, form.start_date)
    } else {
        local_instant(form.start_date, form.start_time)
            .zip(local_instant(form.end_date, form.end_time))
    };
    let Some((starts_at, ends_at)) = span else {
        return Err(crate::i18n::text("Pick a start and an end time.", &[]));
    };
    let draft = EventDraft {
        name: form.name.clone(),
        description: form.description.clone(),
        starts_at,
        ends_at,
        channel_id: form.host,
        repeat: form.repeat,
        cover: form.cover.clone(),
        all_day: form.all_day,
    }
    .validated()?;
    gateway.send(ClientMessage::SaveGuildEvent {
        guild_id,
        event_id: editing,
        draft,
    });
    Ok(())
}

pub(crate) fn delete(gateway: &GatewayTx, guild_id: Id, event_id: Id) {
    gateway.send(ClientMessage::DeleteGuildEvent { guild_id, event_id });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picked_local_time_round_trips_through_utc() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 20).unwrap();
        let at = local_instant(day, (20, 30)).unwrap();
        assert_eq!(local_parts(at), (day, (20, 30)));
        assert!(local_instant(day, (24, 0)).is_none());
    }

    #[test]
    fn an_all_day_span_covers_its_days_from_local_midnight() {
        let first = NaiveDate::from_ymd_opt(2026, 11, 20).unwrap();
        let (start, end) = day_span(first, first).unwrap();
        assert_eq!(local_parts(start), (first, (0, 0)));
        assert_eq!(local_parts(end), (first.succ_opt().unwrap(), (0, 0)));
        assert_eq!(
            last_day(end),
            first,
            "the end is the next midnight, the last day is the first"
        );
        let last = NaiveDate::from_ymd_opt(2026, 11, 22).unwrap();
        assert_eq!(last_day(day_span(first, last).unwrap().1), last);
    }

    #[test]
    fn an_all_day_event_is_saved_as_its_one_day_whatever_end_was_left_behind() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let day = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        let form = Form {
            name: "Birthday".into(),
            all_day: true,
            start_date: day,
            end_date: NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(),
            ..Form::of(None)
        };
        save(&GatewayTx(tx), Id::nil(), None, &form).unwrap();
        let Some(ClientMessage::SaveGuildEvent { draft, .. }) = rx.try_recv().ok() else {
            panic!("nothing saved");
        };
        assert_eq!(
            (draft.starts_at, draft.ends_at),
            day_span(day, day).unwrap()
        );
    }

    #[test]
    fn a_fresh_form_opens_on_the_next_hour_and_a_bad_time_is_refused() {
        let form = Form::of(None);
        assert_eq!(form.start_time.1, 0);
        assert_eq!(form.repeat, EventRepeat::Never);
        let gateway = GatewayTx(tokio::sync::mpsc::unbounded_channel().0);
        let mut bad = form.clone();
        bad.start_time = (25, 0);
        assert_eq!(
            save(&gateway, Id::nil(), None, &bad).unwrap_err(),
            "Pick a start and an end time."
        );
        assert!(
            save(&gateway, Id::nil(), None, &form).is_err(),
            "a name is required"
        );
        assert_eq!(repeat_label(EventRepeat::Weekly), "Every week");
    }
}
