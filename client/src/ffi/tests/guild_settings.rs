//! Guild settings, roles, bans, emoji, sounds and the accent through the exported core.

use super::*;

/// 16-bit mono PCM at 8 kHz: long enough to be a sound, small enough to stay under the byte cap.
fn wav_file(dir: &std::path::Path, name: &str, secs: f32) -> String {
    std::fs::create_dir_all(dir).unwrap();
    let rate = 8000_u32;
    let samples = (rate as f32 * secs) as u32;
    let mut bytes = Vec::new();
    let data = samples * 2;
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for i in 0..samples {
        let v = ((i as f32 * 0.05).sin() * 8000.0) as i16;
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path.display().to_string()
}

fn settings_until<R>(
    front: &Front,
    gid: &str,
    what: &str,
    found: impl Fn(GuildSettings) -> Option<R>,
) -> R {
    front.until(
        what,
        |core| {
            let gid = gid.to_string();
            async move { core.guild_settings(gid).await }
        },
        found,
    )
}

#[test]
fn an_owner_runs_every_settings_tab_through_the_exported_core() {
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
    let gid = front
        .until(
            "Ready",
            |core| async move { core.guilds().await },
            |guilds| guilds.into_iter().next(),
        )
        .id;
    front.call(front.core.open_guild_settings(gid.clone()));
    let snap = settings_until(&front, &gid, "the invite code", |s| {
        s.invite.is_some().then_some(s)
    });
    assert_eq!(snap.tabs.len(), 7, "the owner sees every tab");
    assert!(snap.can.owner && snap.can.ban);
    let clean = front.call(
        front
            .core
            .guild_settings_changes(gid.clone(), snap.draft.clone()),
    );
    assert!(!clean.dirty && clean.unsaved.is_empty());

    let mut draft = snap.draft.clone();
    draft.description = "  a place for readers  ".into();
    draft.leveling.per_message = u32::MAX;
    draft.leveling.tiers = vec![
        TierDraft {
            xp: 500,
            name: "Sage".into(),
            color: None,
            emoji: "📚".into(),
        },
        TierDraft {
            xp: 10,
            name: "Reader".into(),
            color: Some("#ff0000".into()),
            emoji: "📖".into(),
        },
    ];
    let pending = front.call(
        front
            .core
            .guild_settings_changes(gid.clone(), draft.clone()),
    );
    assert!(pending.dirty);
    assert_eq!(pending.unsaved, [GuildTab::Overview, GuildTab::Leveling]);
    let mut blank = draft.clone();
    blank.name = " ".into();
    assert!(
        front
            .ask(front.core.save_guild_settings(gid.clone(), blank))
            .is_err()
    );
    front.call(front.core.save_guild_settings(gid.clone(), draft.clone()));
    let saved = settings_until(&front, &gid, "both echoes", |s| {
        (s.draft.description == "a place for readers" && s.draft.leveling.tiers.len() == 2)
            .then_some(s)
    });
    assert_eq!(
        saved.draft.leveling.per_message,
        crate::protocol::MAX_XP_PER_ACTION,
        "sanitized as the server stores it"
    );
    let names: Vec<_> = saved
        .draft
        .leveling
        .tiers
        .iter()
        .map(|t| t.name.as_str())
        .collect();
    assert_eq!(names, ["Reader", "Sage"], "sorted by threshold");
    assert_eq!(
        (
            saved.draft.gate,
            saved.draft.private,
            saved.draft.panic_mode
        ),
        (snap.draft.gate, snap.draft.private, snap.draft.panic_mode),
        "nothing else was sent"
    );
    let after = front.call(
        front
            .core
            .guild_settings_changes(gid.clone(), saved.draft.clone()),
    );
    assert!(!after.dirty);
    front.call(front.core.set_member_sort(gid.clone(), MemberSort::Rank));
    settings_until(&front, &gid, "the member order", |s| {
        (s.member_sort == MemberSort::Rank).then_some(())
    });

    front.call(front.core.save_role(
        gid.clone(),
        None,
        "Mod".into(),
        Some("#00ff00".into()),
        vec![Permission::ManageMessages],
    ));
    front.call(
        front
            .core
            .save_role(gid.clone(), None, "Helper".into(), None, vec![]),
    );
    assert!(
        front
            .ask(
                front
                    .core
                    .save_role(gid.clone(), None, "  ".into(), None, vec![])
            )
            .is_err()
    );
    let roles = settings_until(&front, &gid, "both roles", |s| {
        (s.roles.len() >= 2).then_some(s.roles)
    });
    let id_of =
        |roles: &[RoleRow], name: &str| roles.iter().find(|r| r.name == name).map(|r| r.id.clone());
    let (moderator, helper) = (
        id_of(&roles, "Mod").unwrap(),
        id_of(&roles, "Helper").unwrap(),
    );
    let mod_row = roles.iter().find(|r| r.id == moderator).unwrap();
    assert_eq!(mod_row.permissions, [Permission::ManageMessages]);
    assert_eq!(mod_row.color.as_deref(), Some("#00ff00"));
    front.call(front.core.save_role(
        gid.clone(),
        Some(moderator.clone()),
        "Moderator".into(),
        None,
        vec![Permission::ManageMessages, Permission::KickMembers],
    ));
    settings_until(&front, &gid, "the role edited", |s| {
        s.roles
            .iter()
            .any(|r| r.id == moderator && r.name == "Moderator" && r.permissions.len() == 2)
            .then_some(())
    });
    let before: Vec<_> = front
        .call(front.core.guild_settings(gid.clone()))
        .roles
        .iter()
        .map(|r| r.id.clone())
        .collect();
    let (top, bottom) = (before[0].clone(), before[before.len() - 1].clone());
    front.call(
        front
            .core
            .move_role(gid.clone(), bottom.clone(), top.clone()),
    );
    settings_until(&front, &gid, "the roles reordered", |s| {
        (s.roles.first().map(|r| r.id.as_str()) == Some(bottom.as_str())).then_some(())
    });
    front.call(front.core.delete_role(gid.clone(), helper.clone()));
    settings_until(&front, &gid, "the role deleted", |s| {
        (!s.roles.iter().any(|r| r.id == helper)).then_some(())
    });

    let pat = Peer::start(relay, "Pat");
    pat.connect(url);
    member_until(&front, &gid, "Pat in the guild", |list| {
        list.iter().any(|m| m.pubkey == pat.pubkey)
    });
    front.call(front.core.ban(gid.clone(), pat.pubkey.clone()));
    front.call(front.core.open_guild_settings(gid.clone()));
    let banned = settings_until(&front, &gid, "the ban and its audit entry", |s| {
        (s.bans.iter().any(|b| b.pubkey == pat.pubkey)
            && s.audit.iter().any(|a| a.target == pat.pubkey))
        .then_some(s)
    });
    assert_eq!(banned.audit[0].actor_name, "Ola");
    front.call(front.core.unban(gid.clone(), pat.pubkey.clone()));
    settings_until(&front, &gid, "the ban lifted", |s| {
        (!s.bans.iter().any(|b| b.pubkey == pat.pubkey)).then_some(())
    });

    let png = picture_file(&front.dir, "wave.png", 90);
    assert!(
        front
            .ask(front.core.add_emoji(gid.clone(), "x".into(), png.clone()))
            .is_err(),
        "a one-letter name is refused"
    );
    front.call(front.core.add_emoji(gid.clone(), ":Wave:".into(), png));
    let emoji = settings_until(&front, &gid, "the emoji", |s| {
        s.emojis.into_iter().find(|e| e.shortcode == "wave")
    });
    assert!(emoji.media.starts_with("media:") && emoji.provenance.is_some());
    front.call(
        front
            .core
            .rename_emoji(gid.clone(), emoji.id.clone(), "hello".into()),
    );
    settings_until(&front, &gid, "the emoji renamed", |s| {
        s.emojis
            .iter()
            .any(|e| e.id == emoji.id && e.shortcode == "hello")
            .then_some(())
    });
    front.call(front.core.delete_emoji(gid.clone(), emoji.id.clone()));
    settings_until(&front, &gid, "the emoji gone", |s| {
        s.emojis.is_empty().then_some(())
    });

    let long = wav_file(&front.dir, "speech.wav", 7.0);
    let refused = front.ask(front.core.stage_sound(gid.clone(), long));
    assert!(
        matches!(&refused, Err(CoreError::Failed { detail }) if detail == "Skipped speech.wav: longer than 5.5 seconds."),
        "{refused:?}"
    );
    let short = wav_file(&front.dir, "ding.wav", 0.5);
    let staged = front.call(front.core.stage_sound(gid.clone(), short));
    assert_eq!(staged.name, "ding");
    assert!(staged.secs > 0.4 && staged.secs < 1.0, "{}", staged.secs);
    assert_eq!(front.call(front.core.staged_sounds(gid.clone())).len(), 1);
    front.call(front.core.add_sounds(
        gid.clone(),
        vec![SoundUpload {
            key: staged.key,
            name: "Ding".into(),
            emoji: Some("🔔".into()),
        }],
    ));
    let sound = settings_until(&front, &gid, "the sound", |s| {
        s.sounds.into_iter().find(|x| x.name == "Ding")
    });
    assert_eq!(sound.emoji.as_deref(), Some("🔔"));
    assert!(front.call(front.core.staged_sounds(gid.clone())).is_empty());
    front.call(
        front
            .core
            .rename_sound(gid.clone(), sound.id.clone(), "Dong".into()),
    );
    settings_until(&front, &gid, "the sound renamed, its emoji kept", |s| {
        s.sounds
            .iter()
            .any(|x| x.name == "Dong" && x.emoji.as_deref() == Some("🔔"))
            .then_some(())
    });
    front.call(front.core.toggle_sound_favorite(sound.id.clone()));
    settings_until(&front, &gid, "the star", |s| {
        s.sounds.iter().any(|x| x.favorite).then_some(())
    });
    front.call(front.core.delete_sound(gid.clone(), sound.id.clone()));
    settings_until(&front, &gid, "the sound gone", |s| {
        s.sounds.is_empty().then_some(())
    });

    assert!(
        front
            .ask(
                front
                    .core
                    .set_guild_accent(gid.clone(), Some("nope".into()))
            )
            .is_err()
    );
    front.call(
        front
            .core
            .set_guild_accent(gid.clone(), Some("#FF8800".into())),
    );
    settings_until(&front, &gid, "the accent", |s| {
        (s.accent.as_deref() == Some("#ff8800")).then_some(())
    });
    front.call(front.core.set_guild_accent(gid.clone(), None));
    settings_until(&front, &gid, "the accent reset", |s| {
        s.accent.is_none().then_some(())
    });

    drop(pat);
    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}
