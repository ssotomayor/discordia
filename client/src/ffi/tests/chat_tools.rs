//! Search, pins, polls, events and saved messages, through the exported core.

use super::*;

#[test]
fn search_pins_polls_events_and_bookmarks_go_through_the_exported_core() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    let ola = signed_in(&front, "ws://127.0.0.1:9", "Ola");
    let (url, _server) = front
        .runtime
        .block_on(crate::headless_tests::start_server_with(
            [ola.pubkey.clone()].into(),
        ));
    front.call(front.core.connect_address(url));
    let guild = front.until(
        "the guild after Ready",
        |core| async move { core.guilds().await },
        |guilds| guilds.into_iter().next(),
    );
    let gid = guild.id.clone();
    let channel = front
        .call(front.core.select_guild(gid.clone()))
        .expect("a channel");
    front.call(front.core.open_chat_tools(channel.clone()));
    let limits = front.call(front.core.file_limits(gid.clone()));
    assert!(limits.can_edit && limits.files_kb <= limits.max_files_kb);
    front.call(front.core.set_file_limits(gid.clone(), 1, 1, 1, 1));
    front.until(
        "the new file limits",
        |core| {
            let gid = gid.clone();
            async move { core.file_limits(gid).await }
        },
        |l| (l.files_kb == 1 && l.days == 1).then_some(()),
    );
    let refused = front.ask(front.core.set_file_limits(gid.clone(), 0, 1, 1, 1));
    assert!(
        matches!(refused, Err(CoreError::Failed { detail }) if detail.starts_with("This server allows"))
    );

    front.call(
        front
            .core
            .send_message(channel.clone(), "find the needle".into(), None),
    );
    front.call(
        front
            .core
            .send_message(channel.clone(), "plain hay".into(), None),
    );
    let needle = window_until(&front, &channel, "both messages", |w| {
        (w.rows.len() >= 2)
            .then(|| {
                w.rows
                    .iter()
                    .find(|r| r.content == "find the needle")
                    .map(|r| r.id.clone())
            })
            .flatten()
    });
    let found = front.call(front.core.search_messages(
        channel.clone(),
        SearchQuery {
            text: "needle".into(),
            ..SearchQuery::default()
        },
        0,
    ));
    assert_eq!(found.rows.len(), 1);
    assert_eq!(found.rows[0].id, needle);
    assert!(!found.has_newer && !found.has_older);
    assert!(
        front
            .call(front.core.pinned_messages(channel.clone(), 0))
            .rows
            .is_empty()
    );
    front.call(front.core.pin(needle.clone(), true));
    window_until(&front, &channel, "the pin", |w| {
        row(&w, &needle).filter(|r| r.pinned).map(|_| ())
    });
    let pins = front.call(front.core.pinned_messages(channel.clone(), 0));
    assert_eq!(
        pins.rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        [needle.as_str()]
    );
    let backwards = front.ask(front.core.search_messages(
        channel.clone(),
        SearchQuery {
            after: "2026-02-02".into(),
            before: "2026-02-01".into(),
            ..SearchQuery::default()
        },
        0,
    ));
    assert!(backwards.is_err());

    let window = front.call(front.core.chat_window(channel.clone()));
    assert!(window.polls, "a guild channel of a server that takes polls");
    let rules = front.core.poll_rules();
    assert!(rules.durations.iter().any(|d| d.default));
    front.call(front.core.create_poll(
        channel.clone(),
        "Lunch?".into(),
        vec!["yes".into(), "  ".into(), "no".into()],
        false,
        false,
        true,
        0,
    ));
    let poll = window_until(&front, &channel, "the poll", |w| {
        w.rows.iter().find(|r| r.poll.is_some()).cloned()
    });
    assert_eq!(poll.content, "Lunch?");
    assert_eq!(
        poll.poll.as_ref().unwrap().answers.len(),
        2,
        "the blank answer is dropped"
    );
    front.call(front.core.vote_poll(poll.id.clone(), 1));
    let voted = window_until(&front, &channel, "my vote", |w| {
        row(&w, &poll.id)
            .and_then(|r| r.poll.clone())
            .filter(|p| p.answers[1].chosen && p.total == 1)
    });
    assert!(voted.answers[1].voters.contains("Ola") && voted.can_end);
    front.call(front.core.end_poll(poll.id.clone()));
    window_until(&front, &channel, "the poll ended", |w| {
        row(&w, &poll.id)
            .and_then(|r| r.poll.clone())
            .filter(|p| !p.open && p.status == "Poll ended")
    });

    let listed = front.call(front.core.guild_events(gid.clone()));
    assert!(listed.enabled && listed.can_manage && listed.events.is_empty());
    let choices = front.call(front.core.event_form(gid.clone(), None));
    assert!(choices.hosts.iter().any(|h| h.channel_id == channel));
    let now = chrono::Local::now() - chrono::Duration::minutes(5);
    let later = now + chrono::Duration::hours(2);
    let mut form = choices.form;
    form.name = "Game night".into();
    form.start_date = now.format("%Y-%m-%d").to_string();
    form.start_hour = chrono::Timelike::hour(&now);
    form.start_minute = chrono::Timelike::minute(&now);
    form.end_date = later.format("%Y-%m-%d").to_string();
    form.end_hour = chrono::Timelike::hour(&later);
    form.end_minute = chrono::Timelike::minute(&later);
    form.host_channel_id = Some(channel.clone());
    front.call(front.core.save_event(gid.clone(), None, form));
    let live = front.until(
        "the event, live",
        |core| {
            let gid = gid.clone();
            async move { core.guild_events(gid).await }
        },
        |l| l.events.into_iter().find(|e| e.live),
    );
    assert_eq!(live.name, "Game night");
    assert!(live.when.starts_with("Happening now"));
    let rail = front.until(
        "the live event on the guild",
        |core| async move { core.guilds().await },
        |g| g.into_iter().find(|g| g.live_event.is_some()),
    );
    assert_eq!(rail.live_event.as_deref(), Some("Game night"));
    let editing = front.call(front.core.event_form(gid.clone(), Some(live.id.clone())));
    assert_eq!(editing.form.name, "Game night");
    front.call(front.core.delete_event(gid.clone(), live.id.clone()));
    front.until(
        "the event gone",
        |core| {
            let gid = gid.clone();
            async move { core.guild_events(gid).await }
        },
        |l| l.events.is_empty().then_some(()),
    );

    front.call(front.core.toggle_bookmark(needle.clone()));
    let saved = front.until(
        "the saved message",
        |core| async move { core.bookmarks().await },
        |b| b.groups.into_iter().next(),
    );
    assert_eq!(saved.messages[0].content, "find the needle");
    assert_eq!(saved.jump_channel_id.as_deref(), Some(channel.as_str()));
    front.call(
        front
            .core
            .remove_bookmark(saved.key.clone(), needle.clone()),
    );
    front.until(
        "the bookmark removed",
        |core| async move { core.bookmarks().await },
        |b| b.groups.is_empty().then_some(()),
    );
}
