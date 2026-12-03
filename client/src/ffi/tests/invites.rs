//! Add guild, guild invites and voice invitations by DM, through the exported core.

use super::*;

fn members_of(front: &Front, gid: &str, what: &str, found: impl Fn(&[Member]) -> bool) {
    member_until(front, gid, what, |list| found(list));
}

#[test]
fn a_guild_is_created_invited_to_rotated_and_its_voice_shared_by_dm() {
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
    front.call(front.core.connect_address(url.clone()));
    front.until(
        "Ready",
        |core| async move { core.guilds().await },
        |guilds| guilds.into_iter().next(),
    );

    front.call(front.core.open_guild_hub());
    let hub = front.call(front.core.guild_hub(String::new()));
    assert!(hub.ready && hub.may_create && !hub.busy);
    let refused = front.ask(front.core.create_guild("   ".into()));
    assert!(
        refused.is_err(),
        "a blank name is refused as the form refuses it"
    );
    front.call(front.core.create_guild("Book Club".into()));
    front.until(
        "the hub's confirmation",
        |core| async move { core.guild_hub(String::new()).await },
        |hub| (hub.finished == Some(HubFinish::Joined)).then_some(()),
    );
    let club = front
        .call(front.core.guilds())
        .into_iter()
        .find(|g| g.name == "Book Club")
        .expect("the new guild");
    let gid = club.id.clone();
    front.call(front.core.browse_guilds(false));
    front.until(
        "the catalog",
        |core| async move { core.guild_hub(String::new()).await },
        |hub| hub.catalog_loaded.then_some(()),
    );

    front.call(front.core.open_guild_invite(gid.clone()));
    let invite = front.until(
        "the invite code",
        |core| {
            let gid = gid.clone();
            async move { core.guild_invite(gid).await }
        },
        |i| i.code.is_some().then_some(i),
    );
    assert!(invite.can_invite && invite.can_rotate && invite.guild_name == "Book Club");
    assert!(
        invite.addresses.is_empty() && invite.message.is_none(),
        "a loopback server offers no address"
    );
    let code = invite.code.unwrap();

    let pat = Peer::start(relay, "Pat");
    pat.connect(url);
    pat.send(ClientMessage::JoinByInvite {
        code: code.clone(),
        accept: false,
        pow_nonce: None,
    });
    members_of(&front, &gid, "Pat joined by the code", |list| {
        list.iter().any(|m| m.pubkey == pat.pubkey)
    });

    front.call(front.core.kick(gid.clone(), pat.pubkey.clone()));
    members_of(&front, &gid, "Pat kicked", |list| {
        !list.iter().any(|m| m.pubkey == pat.pubkey)
    });
    front.call(front.core.rotate_invite(gid.clone()));
    let rotated = front.until(
        "a new code",
        |core| {
            let gid = gid.clone();
            async move { core.guild_invite(gid).await }
        },
        |i| i.code.filter(|c| *c != code),
    );
    pat.send(ClientMessage::JoinByInvite {
        code: code.clone(),
        accept: false,
        pow_nonce: None,
    });
    pat.until("the old code refused", |s| s.error_toast.clone());
    pat.send(ClientMessage::JoinByInvite {
        code: rotated,
        accept: false,
        pow_nonce: None,
    });
    members_of(&front, &gid, "Pat back by the new code", |list| {
        list.iter().any(|m| m.pubkey == pat.pubkey)
    });

    front.call(front.core.create_channel(
        gid.clone(),
        "Lounge".into(),
        ChannelKind::Voice,
        DividerStyle::Title,
    ));
    let lounge = channel_until(&front, &gid, "the voice channel", |list| {
        named(list, "Lounge").is_some()
    });
    let lounge = named(&lounge, "Lounge").unwrap().id.clone();
    assert!(
        !front
            .call(
                front
                    .core
                    .voice_invite_dialog(lounge.clone(), String::new())
            )
            .available,
        "only from inside the call"
    );
    front.call(front.core.join_voice(lounge.clone()));
    front.until(
        "in the call",
        |core| async move { core.voice().await },
        |v| (v.channel_id.as_deref() == Some(lounge.as_str())).then_some(()),
    );
    // No SFU listens here: the dial fails whenever it gets there, and a failed call
    // closes the dialog ("only from inside the call"). A room that is up outlives that failure.
    let room: Id = lounge.parse().unwrap();
    front.call(front.core.run(move |inner| async move {
        let mut state = inner.state()?;
        let mut s = state.write();
        s.voice_event(crate::state::VoiceEvent::Granted(room));
        s.voice_event(crate::state::VoiceEvent::RoomUp(room));
        Ok(())
    }));
    front.call(front.core.start_dm(pat.pubkey.clone()));
    front.call(front.core.open_voice_invite(lounge.clone()));
    let dialog = front.until(
        "Pat in the invitation dialog",
        |core| {
            let lounge = lounge.clone();
            async move { core.voice_invite_dialog(lounge, "pa".into()).await }
        },
        |d| {
            d.people
                .iter()
                .any(|p| p.pubkey == pat.pubkey && p.can_send)
                .then_some(d)
        },
    );
    assert!(dialog.available && dialog.channel_name == "Lounge" && !dialog.restricted);
    front.call(
        front
            .core
            .send_voice_invite(lounge.clone(), pat.pubkey.clone()),
    );
    let deadline = Instant::now() + PATIENCE;
    loop {
        let seen = front.changes.seen();
        let dialog = front.call(
            front
                .core
                .voice_invite_dialog(lounge.clone(), String::new()),
        );
        let marked = dialog
            .people
            .iter()
            .any(|p| p.pubkey == pat.pubkey && p.queued);
        if dialog.any_queued && marked {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "Pat never showed as queued: {dialog:?}"
        );
        front.changes.wait_past(seen, deadline);
    }
    let ola_key = ola.pubkey.clone();
    let text = pat.until("the invitation at Pat", move |s| {
        s.messages
            .get(&crate::nostr::nip17::conversation_id(&ola_key))?
            .iter()
            .find(|m| crate::features::parse_voice_invite(&m.content).is_some())
            .map(|m| m.content.clone())
    });

    front.call(front.core.leave_voice());
    front.until(
        "out of the call",
        |core| async move { core.voice().await },
        |v| v.channel_id.is_none().then_some(()),
    );
    pat.nostr(crate::nostr::service::NostrCmd::Send {
        peer: ola.pubkey.clone(),
        text,
        reply_to: None,
        emoji: Vec::new(),
        replaces: None,
    });
    let dm = dm_rows(&front, "Pat's DM", |r| r.peer_pubkey == pat.pubkey).channel_id;
    let card = window_until(&front, &dm, "the card from Pat", |w| {
        w.rows
            .into_iter()
            .find(|r| !r.mine && r.voice_invite_card.is_some())
    });
    let shown = card.voice_invite_card.clone().unwrap();
    assert!(card.voice_invite && !shown.connected);
    assert_eq!(
        (shown.guild_name.as_str(), shown.channel_name.as_str()),
        ("Book Club", "Lounge")
    );
    assert!(shown.expires_at_millis.is_some());
    front.call(front.core.follow_voice_invite(card.id.clone()));
    front.until(
        "back in the call by the card",
        |core| async move { core.voice().await },
        |v| (v.channel_id.as_deref() == Some(lounge.as_str())).then_some(()),
    );
    drop(pat);
    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}
