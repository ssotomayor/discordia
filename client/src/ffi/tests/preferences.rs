//! The settings screens, through the exported core: each setter read back and saved.

use super::*;

fn saved(front: &Front) -> ClientSettings {
    let raw = std::fs::read_to_string(front.dir.join("config").join("settings.json")).unwrap();
    crate::settings::parse(&raw).expect("settings.json parses")
}

fn refused<T: std::fmt::Debug>(answer: Answer<T>) -> String {
    match answer {
        Err(CoreError::Failed { detail }) => detail,
        Ok(value) => panic!("expected a refusal, got {value:?}"),
    }
}

#[test]
fn every_setting_is_read_back_and_saved_through_the_exported_core() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    signed_in(&front, "ws://127.0.0.1:9", "Ana");
    let call = |f: &Front| f.ask(f.core.general_settings()).unwrap();

    front.call(front.core.set_show_mobile_presence(false));
    front.call(front.core.set_dm_notification_text(true));
    front.call(front.core.set_publish_global_level(true));
    let general = call(&front);
    assert!(
        !general.show_mobile_presence && general.notification_text && general.publish_global_level
    );
    let s = saved(&front);
    assert!(!s.show_mobile_presence && s.dm_notification_text && s.publish_global_level);

    front.call(front.core.select_mic_profile(MicProfile::Noisy));
    let audio = front.call(front.core.audio_settings());
    assert_eq!(audio.mic.profile, MicProfile::Noisy);
    assert!(audio.mic.denoise && audio.mic.gate);
    assert_eq!(audio.mic.suppression, 30);
    assert_eq!(saved(&front).denoise_atten_lim_db, 30);
    let mut custom = audio.mic;
    custom.gate = false;
    custom.threshold = front.core.mic_threshold_for_percent(70);
    let before = saved(&front).mic_sensitivity;
    assert_ne!(before, custom.threshold);
    front.call(front.core.set_mic_config(custom, false));
    assert_eq!(
        saved(&front).mic_sensitivity,
        before,
        "a slider saves only once it settles"
    );
    front.call(front.core.set_mic_config(custom, true));
    let audio = front.call(front.core.audio_settings());
    assert_eq!(
        audio.mic.profile,
        MicProfile::Custom,
        "a control makes the profile custom"
    );
    assert!(!audio.mic.gate);
    assert_eq!(audio.mic.threshold, custom.threshold);
    assert_eq!(audio.sensitivity_percent, 70);
    let s = saved(&front);
    assert!(!s.mic_processing.gate);
    assert_eq!(s.mic_sensitivity, custom.threshold);
    assert!(
        s.mic_custom_config.is_some(),
        "the custom setup was kept when Noisy replaced it"
    );
    front.call(front.core.set_mic_headphones(true));
    let mic = front.call(front.core.audio_settings()).mic;
    assert!(mic.headphones && !mic.echo);
    front.call(front.core.set_voice_bitrate_kbps(64));
    front.call(front.core.set_sfx_volume(40, true));
    front.call(front.core.set_soundboard_volume(150, true));
    front.call(front.core.select_output_device(Some("Speaker X".into())));
    let audio = front.call(front.core.audio_settings());
    assert_eq!(
        (
            audio.voice_bitrate_kbps,
            audio.sfx_volume,
            audio.soundboard_volume
        ),
        (64, 40, 100)
    );
    assert_eq!(audio.selected_output.as_deref(), Some("Speaker X"));
    let s = saved(&front);
    assert_eq!(
        (s.voice_bitrate_kbps, s.sfx_volume, s.soundboard_volume),
        (64, 40, 100)
    );
    assert_eq!(s.selected_output_device.as_deref(), Some("Speaker X"));
    assert!(
        !s.mic_processing.headphones,
        "another output is speakers until told otherwise"
    );

    assert!(refused(front.ask(front.core.set_theme("plaid".into()))).contains("theme"));
    let theme = crate::themes::THEMES.last().unwrap().id.to_string();
    front.call(front.core.set_theme(theme.clone()));
    assert!(refused(front.ask(front.core.set_accent(Some("#fff".into())))).contains("hex"));
    front.call(front.core.set_accent(Some("#E0A06A".into())));
    front.call(front.core.set_keep_my_accent(true));
    front.call(front.core.set_pattern("dots".into()));
    front.call(front.core.set_text_size_percent(10));
    front.call(front.core.set_emoji_size_percent(240));
    let look = front.call(front.core.appearance());
    assert_eq!(look.theme, theme);
    assert_eq!(look.accent.as_deref(), Some("#e0a06a"));
    assert!(look.keep_my_accent && front.call(front.core.keep_my_accent()));
    assert_eq!(
        (look.pattern.as_str(), look.text_size, look.emoji_size),
        ("dots", 80, 240)
    );
    let picture = picture_file(&front.dir.join("picked"), "wall.png", 30);
    front.call(front.core.set_background_image(picture));
    front.call(front.core.set_background_dim(95));
    let look = front.call(front.core.appearance());
    assert!(look.has_background);
    assert_eq!(look.background_dim, 90);
    let bytes = front
        .call(front.core.background_image())
        .expect("the image");
    assert_eq!(
        image::guess_format(&bytes).unwrap(),
        image::ImageFormat::Png
    );
    let s = saved(&front);
    assert!(
        s.background
            .as_deref()
            .is_some_and(|b| b.starts_with("data:image/png;base64,"))
    );
    assert_eq!(
        (s.theme.as_str(), s.text_size_percent, s.background_dim),
        (theme.as_str(), 80, 90)
    );
    front.call(front.core.set_pattern("grid".into()));
    front.call(front.core.reset_sizes());
    let look = front.call(front.core.appearance());
    assert!(!look.has_background, "a tile drops the picture");
    assert_eq!((look.text_size, look.emoji_size), (100, 100));

    let idle = front.call(front.core.mic_test());
    assert_eq!(
        (idle.mode, idle.status),
        (MicTestMode::Idle, MicStatus::Idle)
    );
    // CI has no microphone, but a developer's machine may have a live one.
    front.call(front.core.run(|_| async move {
        crate::features::voice::NO_TEST_MIC.set(true);
        Ok(())
    }));
    front.call(front.core.set_mic_test_mode(MicTestMode::Record, true));
    let failed = front.until(
        "the adjustment to fail without a microphone",
        |core| async move { core.mic_test().await },
        |test| test.error.is_some().then_some(test),
    );
    assert_eq!(failed.mode, MicTestMode::Idle);
    assert!(matches!(
        failed.status,
        MicStatus::Unavailable | MicStatus::AdjustmentFailed
    ));
    assert!(front.ask(front.core.apply_mic_recommendation()).is_ok());
    front.call(front.core.set_mic_test_mode(MicTestMode::Monitor, true));
    front.call(front.core.set_mic_test_open(false));
    assert_eq!(front.call(front.core.mic_test()).mode, MicTestMode::Idle);

    front.call(front.core.check_for_update());
    let checked = front.until(
        "a test build's check",
        |core| async move { core.updates().await },
        |u| (u.check == UpdateCheck::Local).then_some(u),
    );
    assert_eq!(checked.title, "Local build");
    assert!(checked.available_version.is_none() && checked.last_checked_millis.is_some());
    // A release on offer whose artifact cannot be fetched: the download fails as the panel's would.
    front.call(front.core.run(|inner| async move {
        let mut updates = inner.updater();
        let mut offer = crate::update::state::offer("v9");
        offer.download.as_mut().unwrap().signature_url = "http://127.0.0.1:9/sig".into();
        updates
            .write()
            .checked(Ok(crate::version::CheckResult::Available(offer)));
        Ok(())
    }));
    front.call(front.core.download_update());
    let failed = front.until(
        "the download to fail",
        |core| async move { core.updates().await },
        |u| (u.phase == UpdatePhase::Failed).then_some(u),
    );
    assert!(failed.phase_error.unwrap().contains("signature"));
    assert_eq!(
        refused(front.ask(front.core.install_update())),
        "There is no verified update to install."
    );
    front.call(front.core.dismiss_update());
    assert!(front.call(front.core.updates()).dismissed);

    let diagnostics = front.core.diagnostics();
    assert!(!diagnostics.version.is_empty() && !diagnostics.log_path.is_empty());
    assert_eq!(
        front.call(front.core.your_connection()),
        None,
        "no session at Home"
    );

    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}
