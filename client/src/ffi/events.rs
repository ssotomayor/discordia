//! A guild's events (`events.rs`): the list, the form, a cover, delete. Asking for
//! them is what makes `Guild::live_event` appear: the selected guild's are asked for.

use chrono::NaiveDate;

use super::*;
use crate::guild_events::{Form, REPEATS};
use crate::protocol::{EventRepeat as Repeat, Permission};

const BAD_DATE: &str = "Pick a start and an end time.";
const NO_EVENT: &str = "That event is no longer here.";

/// `protocol::EventRepeat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EventRepeat {
    Never,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RepeatChoice {
    pub repeat: EventRepeat,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EventHost {
    pub channel_id: String,
    /// `# name` or `🔊 name`.
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EventRow {
    pub id: String,
    pub name: String,
    pub description: String,
    /// "Happening now · until 21:00", the next run, or "Ended", in the client's English.
    pub when: String,
    pub live: bool,
    /// Has a current or next run.
    pub upcoming: bool,
    pub repeat: EventRepeat,
    /// `None` for an event that does not repeat.
    pub repeat_label: Option<String>,
    pub host_channel_id: Option<String>,
    pub host_label: Option<String>,
    /// A `media:` sentinel or a data URL; `Core::media` resolves either.
    pub cover: Option<String>,
    pub all_day: bool,
    pub created_by: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EventList {
    /// The server keeps events; without them the button is not shown.
    pub enabled: bool,
    /// Manage Events: New, Edit and Delete are shown.
    pub can_manage: bool,
    /// The next to run first, ended ones last.
    pub events: Vec<EventRow>,
    /// The button's count: events with a current or next run.
    pub upcoming: u32,
    pub live: bool,
}

/// The form in local time: dates `YYYY-MM-DD`, times as hour and minute.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EventForm {
    pub name: String,
    pub description: String,
    pub all_day: bool,
    pub start_date: String,
    pub start_hour: u32,
    pub start_minute: u32,
    /// For an all-day event, the last day it covers.
    pub end_date: String,
    pub end_hour: u32,
    pub end_minute: u32,
    pub repeat: EventRepeat,
    pub host_channel_id: Option<String>,
    /// A `media:` sentinel kept from the event, or what `event_cover` made.
    pub cover: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EventFormChoices {
    pub form: EventForm,
    pub hosts: Vec<EventHost>,
    pub repeats: Vec<RepeatChoice>,
    pub cover_limit_bytes: u64,
    pub name_chars: u32,
    pub description_chars: u32,
}

#[uniffi::export]
impl Core {
    /// The events button and dialog; asks the server once per guild and session.
    pub async fn guild_events(&self, guild_id: String) -> Answer<EventList> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let state = inner.state()?;
            if let Ok(gateway) = inner.gateway() {
                crate::guild_events::request(state, &gateway, guild);
            }
            Ok(event_list(&state.read(), guild, chrono::Utc::now()))
        })
        .await
    }

    /// The form for a new event (`event_id` null) or one to edit.
    pub async fn event_form(
        &self,
        guild_id: String,
        event_id: Option<String>,
    ) -> Answer<EventFormChoices> {
        let guild = id(&guild_id)?;
        let event = event_id.as_deref().map(id).transpose()?;
        self.run(move |inner| async move {
            let state = inner.state()?;
            let s = state.read();
            let editing = match event {
                Some(event) => Some(find(&s, guild, event)?.clone()),
                None => None,
            };
            Ok(EventFormChoices {
                form: form_record(&Form::of(editing.as_ref())),
                hosts: crate::guild_events::hosts(&s, guild)
                    .into_iter()
                    .map(|(id, label)| EventHost {
                        channel_id: id.to_string(),
                        label,
                    })
                    .collect(),
                repeats: REPEATS
                    .iter()
                    .map(|(repeat, label)| RepeatChoice {
                        repeat: repeat_record(*repeat),
                        label: label.to_string(),
                    })
                    .collect(),
                cover_limit_bytes: crate::guild_events::cover_limit(&s, guild) as u64,
                name_chars: crate::protocol::EVENT_NAME_CHARS as u32,
                description_chars: crate::protocol::EVENT_DESCRIPTION_CHARS as u32,
            })
        })
        .await
    }

    /// The form's Save: a new event when `event_id` is null.
    pub async fn save_event(
        &self,
        guild_id: String,
        event_id: Option<String>,
        form: EventForm,
    ) -> Answer<()> {
        let guild = id(&guild_id)?;
        let editing = event_id.as_deref().map(id).transpose()?;
        let form = form_of(form)?;
        self.run(move |inner| async move {
            crate::guild_events::save(&inner.gateway()?, guild, editing, &form)?;
            Ok(())
        })
        .await
    }

    pub async fn delete_event(&self, guild_id: String, event_id: String) -> Answer<()> {
        let (guild, event) = (id(&guild_id)?, id(&event_id)?);
        self.run(move |inner| async move {
            crate::guild_events::delete(&inner.gateway()?, guild, event);
            Ok(())
        })
        .await
    }

    /// "Cover image…": the picked file as a data URL, within the guild's avatar limit.
    pub async fn event_cover(&self, guild_id: String, path: String) -> Answer<String> {
        let guild = id(&guild_id)?;
        let limit = self
            .read(
                crate::protocol::DEFAULT_GUILD_AVATAR_BYTES as usize,
                move |s, _| crate::guild_events::cover_limit(s, guild),
            )
            .await?;
        self.blocking(move || {
            Ok(crate::chat_image::read_file_with_limit(
                std::path::Path::new(&path),
                limit,
            )?)
        })
        .await
    }
}

fn find(s: &AppState, guild: Id, event: Id) -> Answer<&crate::protocol::GuildEvent> {
    s.guild_events
        .get(&guild)
        .and_then(|events| events.iter().find(|e| e.id == event))
        .ok_or_else(|| NO_EVENT.into())
}

pub(crate) fn repeat_record(repeat: Repeat) -> EventRepeat {
    match repeat {
        Repeat::Never => EventRepeat::Never,
        Repeat::Daily => EventRepeat::Daily,
        Repeat::Weekly => EventRepeat::Weekly,
        Repeat::Monthly => EventRepeat::Monthly,
        Repeat::Yearly => EventRepeat::Yearly,
    }
}

fn repeat_of(repeat: EventRepeat) -> Repeat {
    match repeat {
        EventRepeat::Never => Repeat::Never,
        EventRepeat::Daily => Repeat::Daily,
        EventRepeat::Weekly => Repeat::Weekly,
        EventRepeat::Monthly => Repeat::Monthly,
        EventRepeat::Yearly => Repeat::Yearly,
    }
}

fn day(raw: &str) -> Answer<NaiveDate> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| BAD_DATE.into())
}

fn form_of(f: EventForm) -> Answer<Form> {
    Ok(Form {
        name: f.name,
        description: f.description,
        all_day: f.all_day,
        start_date: day(&f.start_date)?,
        start_time: (f.start_hour, f.start_minute),
        end_date: day(&f.end_date)?,
        end_time: (f.end_hour, f.end_minute),
        repeat: repeat_of(f.repeat),
        host: f.host_channel_id.as_deref().map(id).transpose()?,
        cover: f.cover,
    })
}

pub(crate) fn form_record(f: &Form) -> EventForm {
    EventForm {
        name: f.name.clone(),
        description: f.description.clone(),
        all_day: f.all_day,
        start_date: f.start_date.format("%Y-%m-%d").to_string(),
        start_hour: f.start_time.0,
        start_minute: f.start_time.1,
        end_date: f.end_date.format("%Y-%m-%d").to_string(),
        end_hour: f.end_time.0,
        end_minute: f.end_time.1,
        repeat: repeat_record(f.repeat),
        host_channel_id: f.host.map(|h| h.to_string()),
        cover: f.cover.as_deref().map(project::sentinel),
    }
}

pub(crate) fn event_list(s: &AppState, guild: Id, now: chrono::DateTime<chrono::Utc>) -> EventList {
    let events: Vec<EventRow> = crate::guild_events::rows(s, guild, now)
        .into_iter()
        .map(|(event, run, host, _)| EventRow {
            id: event.id.to_string(),
            name: event.name.clone(),
            description: event.description.clone(),
            when: crate::guild_events::when(&event, run, now),
            live: run.is_some_and(|(start, _)| start <= now),
            upcoming: run.is_some(),
            repeat: repeat_record(event.repeat),
            repeat_label: (event.repeat != Repeat::Never)
                .then(|| crate::guild_events::repeat_label(event.repeat)),
            host_channel_id: event.channel_id.map(|c| c.to_string()),
            host_label: host,
            cover: event.cover.as_deref().map(project::sentinel),
            all_day: event.all_day,
            created_by: event.created_by.clone(),
        })
        .collect();
    EventList {
        enabled: s.server_events,
        can_manage: s.can(guild, Permission::ManageEvents),
        upcoming: events.iter().filter(|e| e.upcoming).count() as u32,
        live: events.iter().any(|e| e.live),
        events,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_puts_the_live_event_first_and_ended_ones_last() {
        let guild = Id::new_v4();
        let now = chrono::Utc::now();
        let event = |name: &str, starts: i64, hours: i64| crate::protocol::GuildEvent {
            id: Id::new_v4(),
            guild_id: guild,
            name: name.into(),
            description: String::new(),
            starts_at: now + chrono::Duration::hours(starts),
            ends_at: now + chrono::Duration::hours(starts + hours),
            channel_id: None,
            repeat: Repeat::Never,
            cover: None,
            created_by: "ab".into(),
            all_day: false,
        };
        let mut s = AppState::empty();
        s.server_events = true;
        s.guild_events.insert(
            guild,
            vec![
                event("past", -5, 1),
                event("later", 3, 1),
                event("now", -1, 2),
            ],
        );
        let list = event_list(&s, guild, now);
        let names: Vec<_> = list.events.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["now", "later", "past"]);
        assert!(list.live && list.events[0].live);
        assert_eq!(list.upcoming, 2);
        assert_eq!(list.events[2].when, "Ended");
        assert!(list.events[0].when.starts_with("Happening now"));
        let form = form_record(&Form::of(Some(&s.guild_events[&guild][1])));
        assert_eq!(form.name, "later");
        assert_eq!(form_of(form.clone()).unwrap().name, "later");
        let mut bad = form;
        bad.start_date = "soon".into();
        assert!(form_of(bad).is_err());
    }
}
