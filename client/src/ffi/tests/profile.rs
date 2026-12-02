//! The profile editor and a rename from another device, through the exported core.

use super::*;

#[test]
fn the_profile_editor_saves_and_a_synced_rename_is_adopted() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    let me = signed_in(&front, "ws://127.0.0.1:9", "Ana");
    assert_eq!(front.call(front.core.profile_editing()), None, "no session");
    let (url, _server) = front
        .runtime
        .block_on(crate::headless_tests::start_server());
    front.call(front.core.connect_address(url));
    let guild = front.until(
        "a guild after Ready",
        |core| async move { core.guilds().await },
        |guilds| guilds.into_iter().next(),
    );
    let editing = front
        .call(front.core.profile_editing())
        .expect("the editor in a session");
    assert_eq!(editing.draft.name, "Ana");
    assert_eq!(editing.owns_guild, guild.can.owner);

    let picture = picture_file(&front.dir, "face.png", 90);
    let avatar = front.call(front.core.profile_picture(
        picture,
        CropShape::Square,
        CropRect {
            x: 0.0,
            y: 0.0,
            width: 16.0,
            height: 16.0,
        },
    ));
    assert!(avatar.starts_with("data:image/"));
    let mut draft = editing.draft;
    draft.name = "Anabel".into();
    draft.bio = "  hello  ".into();
    draft.status = "dnd".into();
    draft.avatar = Some(avatar);
    front.call(front.core.save_profile(draft));
    assert_eq!(
        front
            .call(front.core.active_identity())
            .unwrap()
            .display_name,
        "Anabel"
    );
    let saved = crate::profile::load(&me.pubkey).expect("this device's copy");
    assert_eq!(saved.bio.as_deref(), Some("hello"));
    assert_eq!(saved.status.as_deref(), Some("dnd"));
    let reread = front.until(
        "the server's copy of the profile",
        |core| async move { core.profile_editing().await },
        |e| e.filter(|e| e.draft.bio == "hello" && e.draft.avatar.is_some()),
    );
    assert_eq!(reread.draft.status, "dnd");

    front.call(front.core.set_stats_polling(true));
    assert!(
        front.call(front.core.media_stats()).voice.is_empty(),
        "not in a call"
    );
    front.call(front.core.set_stats_polling(false));
    front.call(front.core.set_screen_share_audio(false));
    front.call(front.core.set_screen_adaptive_quality(true));
    assert!(!front.call(front.core.video()).share_audio);
    assert!(front.call(front.core.screen_adaptive_quality()));
    assert!(front.call(front.core.saved_emoji()).is_empty());
    let source = front.call(
        front
            .core
            .crop_source(picture_file(&front.dir, "crop.png", 10), CropShape::Banner),
    );
    assert_eq!(
        (source.width, source.height, source.animated),
        (16, 16, false)
    );

    // Another device renamed the key: its synced profile is newer than ours.
    let mut synced = saved.clone();
    synced.name = Some("Bea".into());
    synced.updated_at += 1;
    crate::profile::save(&me.pubkey, &synced).unwrap();
    let at = synced.updated_at;
    front.call(front.core.run(move |inner| async move {
        inner.state()?.write().profile_synced_at = at;
        Ok(())
    }));
    front.until(
        "the synced name",
        |core| async move { core.active_identity().await },
        |id| id.filter(|id| id.display_name == "Bea"),
    );
}
