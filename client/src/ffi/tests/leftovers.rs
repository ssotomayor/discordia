//! A jump to a message no longer held, and a watched stream's level, through the exported core.

use super::*;

#[test]
fn a_jump_to_an_unloaded_message_fetches_its_page_and_a_stream_level_reads_back() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    let relay = front
        .runtime
        .block_on(crate::headless::tests::relay::start());
    let ola = signed_in(&front, &relay, "Ola");
    let (url, _server) = front
        .runtime
        .block_on(crate::headless_tests::start_server_with(
            [ola.pubkey.clone()].into(),
        ));
    front.call(front.core.connect_address(url));
    let gid = front
        .until(
            "Ready",
            |core| async move { core.guilds().await },
            |guilds| guilds.into_iter().next(),
        )
        .id;
    let channel = front
        .call(front.core.select_guild(gid))
        .expect("a text channel opens");
    for n in 0..5 {
        front.call(
            front
                .core
                .send_message(channel.clone(), format!("line {n}"), None),
        );
    }
    let rows = window_until(&front, &channel, "five lines", |w| {
        (w.rows.iter().filter(|r| r.mine).count() >= 5).then_some(w.rows)
    });
    let first = rows
        .iter()
        .find(|r| text_of(r) == "line 0")
        .unwrap()
        .clone();

    // As if only the newest page were held: the first line is history again.
    let held: Id = channel.parse().unwrap();
    front.call(front.core.run(move |inner| async move {
        let mut state = inner.state()?;
        if let Some(list) = state.write().messages.get_mut(&held) {
            let keep = list.len() - 2;
            list.drain(..keep);
        }
        Ok(())
    }));
    front.call(front.core.jump_to_message(
        channel.clone(),
        first.id.clone(),
        first.created_at_millis,
    ));
    let jump = front.until(
        "the jump's page",
        |core| {
            let channel = channel.clone();
            async move { core.message_jump(channel).await }
        },
        |j| j.filter(|j| !j.loading),
    );
    assert_eq!(jump.message_id, first.id);
    assert!(!jump.page_first_id.is_empty());
    assert!(
        front
            .call(front.core.chat_window(channel.clone()))
            .rows
            .iter()
            .any(|r| r.id == first.id),
        "the fetched page is held"
    );
    front.call(front.core.jump_done());
    assert!(
        front
            .call(front.core.message_jump(channel.clone()))
            .is_none()
    );

    front.call(front.core.run(|inner| async move {
        inner.state()?.write().screen_viewing.watch("streamer");
        Ok(())
    }));
    front.call(front.core.set_stream_volume("streamer".into(), 40));
    let level = front.call(front.core.stream_audio());
    assert_eq!((level[0].volume, level[0].gain), (40, 0.4));
    front.call(front.core.set_stream_muted("streamer".into(), true));
    let level = front.call(front.core.stream_audio());
    assert!(level[0].muted && level[0].gain == 0.0);
    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}
