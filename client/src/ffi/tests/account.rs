//! Home, the account card, Social and the call panel's own settings, through the exported core.

use super::*;

fn failed<T: std::fmt::Debug>(answer: Answer<T>) -> String {
    match answer {
        Err(CoreError::Failed { detail }) => detail,
        Ok(value) => panic!("expected a failure, got {value:?}"),
    }
}

fn saved_settings(front: &Front) -> ClientSettings {
    let raw = std::fs::read_to_string(front.dir.join("config").join("settings.json")).unwrap();
    crate::settings::parse(&raw).expect("settings.json parses")
}

/// A rendezvous with `fox` listed, as a host's registration leaves it.
async fn rendezvous_listing_fox() -> String {
    use discordia_rendezvous::registry::{HostEntry, Registry};
    let registry = std::sync::Arc::new(Registry::new());
    registry
        .claim_host(
            "fox",
            None,
            HostEntry {
                name: Some("Fox den".into()),
                description: None,
                public: true,
                transport_key: None,
                transport_addrs: vec!["203.0.113.4:7000".into()],
                location: Some(crate::protocol::rendezvous::GeoPoint {
                    lat: 40.4,
                    lon: -3.7,
                }),
                address: None,
                owner: None,
                last_seen_ms: Default::default(),
                superseded: Default::default(),
            },
        )
        .unwrap();
    let ctx = discordia_rendezvous::AppCtx {
        registry,
        config: std::sync::Arc::new(discordia_rendezvous::Config::default()),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let app = discordia_rendezvous::router(ctx)
            .into_make_service_with_connect_info::<std::net::SocketAddr>();
        axum::serve(listener, app).await.unwrap();
    });
    format!("ws://{addr}")
}

#[test]
fn home_and_the_account_card_go_through_the_exported_core() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    let live = front.runtime.block_on(rendezvous_listing_fox());
    let dead = "ws://127.0.0.1:9".to_string();
    crate::settings::save(&ClientSettings {
        dm_relays: vec!["ws://127.0.0.1:9".into()],
        rendezvous_servers: vec![live.clone(), dead.clone()],
        language: crate::i18n::Language::English,
        ..Default::default()
    });
    let draft = front.call(front.core.draft_identity());
    front.call(front.core.confirm_identity(draft.clone(), "Ana".into()));

    assert_eq!(
        front.call(front.core.recovery_phrase()).as_deref(),
        Some(draft.phrase.as_str()),
        "the card shows the phrase at Home"
    );
    let path = front
        .call(front.core.identity_file_path())
        .expect("a key file");
    assert!(std::path::Path::new(&path).exists());

    assert_eq!(
        failed(front.runtime.block_on(front.core.rename("   ".into()))),
        NAME_MISSING
    );
    front.call(front.core.rename("  Bea  ".into()));
    let me = front.call(front.core.active_identity()).unwrap();
    assert_eq!(me.display_name, "Bea");
    assert_eq!(
        crate::identity::detected()
            .iter()
            .find(|f| f.pubkey == me.pubkey)
            .map(|f| f.display_name.clone())
            .as_deref(),
        Some("Bea"),
        "the key's file holds the new name"
    );

    assert_eq!(
        failed(
            front
                .runtime
                .block_on(front.core.add_emoji_server("http://x.example".into()))
        ),
        "The address must start with https://."
    );
    front.call(front.core.add_emoji_server("https://blobs.example/".into()));
    assert!(
        failed(
            front
                .runtime
                .block_on(front.core.add_dm_file_server("https://localhost".into()))
        )
        .contains("public HTTPS")
    );
    front.call(
        front
            .core
            .add_dm_file_server("https://files.example".into()),
    );
    let servers = front.call(front.core.blob_servers());
    assert_eq!(servers.emoji.as_deref(), Some("https://blobs.example"));
    assert_eq!(servers.dm_files.as_deref(), Some("https://files.example"));
    assert!(servers.added.contains(&"https://files.example".to_string()));
    let saved = saved_settings(&front);
    assert_eq!(
        saved.emoji_blob_server.as_deref(),
        Some("https://blobs.example")
    );
    assert_eq!(
        saved.dm_blob_server.as_deref(),
        Some("https://files.example")
    );
    front.call(front.core.set_dm_file_server(None));
    front.call(
        front
            .core
            .remove_blob_server("https://blobs.example".into()),
    );
    let saved = saved_settings(&front);
    assert_eq!(saved.dm_blob_server, None);
    assert!(
        !saved
            .blob_servers
            .contains(&"https://blobs.example".to_string())
    );

    let rules = front.core.backup_rules();
    assert_eq!(
        failed(
            front.runtime.block_on(
                front
                    .core
                    .back_up_to_google("unused".into(), Some("short".into()))
            )
        ),
        format!("At least {} characters.", rules.min_password_chars),
        "the form's rule, before Google is asked anything"
    );

    let listed = front.call(front.core.rendezvous_servers());
    assert_eq!(listed.len(), 2);
    assert!(listed.iter().all(|r| r.removable));
    let answers = front.call(front.core.discover_servers());
    assert_eq!(answers.len(), 2);
    let fox = answers[0]
        .hosts
        .as_ref()
        .expect("the live rendezvous answers");
    assert_eq!(fox.len(), 1);
    assert!(fox[0].direct && fox[0].fresh);
    assert_eq!(fox[0].name.as_deref(), Some("Fox den"));
    assert!(fox[0].location.is_some());
    assert!(answers[1].hosts.is_none() && answers[1].error.is_some());

    let missed = failed(
        front
            .runtime
            .block_on(front.core.join_by_code("owl".into(), None)),
    );
    assert!(
        missed.starts_with("No rendezvous in your list knows"),
        "{missed}"
    );
    assert!(front.call(front.core.session()).is_none());
    front.call(front.core.join_by_code(" fox ".into(), None));
    assert!(front.call(front.core.session()).is_some());
    assert_eq!(
        crate::session::load().unwrap().map(|s| s.mode),
        Some(SessionMode::ByCode {
            rendezvous_url: live.clone(),
            code: "fox".into()
        }),
        "every rendezvous was asked, and the one that knows the code is dialled"
    );
    front.call(front.core.disconnect());
    assert_eq!(
        front.call(front.core.last_session()).map(|l| l.label),
        Some("Code · fox".to_string())
    );

    assert_eq!(
        front
            .core
            .compose_rendezvous("r.example".into(), false, "".into())
            .as_deref(),
        Some("ws://r.example:7700")
    );
    assert!(
        failed(
            front
                .runtime
                .block_on(front.core.add_rendezvous("not an address at all".into()))
        )
        .contains("address")
    );
    front.call(front.core.remove_rendezvous(dead.clone()));
    front.call(front.core.remove_rendezvous(live.clone()));
    let left = front.call(front.core.rendezvous_servers());
    assert_eq!(left.len(), 1, "the last one stays");
    assert!(!left[0].removable);
    assert_eq!(
        saved_settings(&front).rendezvous_servers,
        std::slice::from_ref(&live)
    );

    let (url, _server) = front
        .runtime
        .block_on(crate::headless_tests::start_server());
    front.call(front.core.connect_address(url.clone()));
    front.until(
        "Ready",
        |core| async move { core.connection().await },
        |c| (c == ConnectionStatus::Ready).then_some(()),
    );
    assert_eq!(
        failed(front.runtime.block_on(front.core.recovery_phrase())),
        account_card::NOT_AT_HOME,
        "trap 23: never inside a session"
    );
    front.call(front.core.disconnect());
    assert_eq!(
        front.call(front.core.last_session()).map(|l| l.label),
        Some(format!("Remote · {url}"))
    );
    assert_eq!(
        front.call(front.core.connect_error()),
        None,
        "a plain leave"
    );
    front.call(front.core.reconnect());
    front.until(
        "Ready again",
        |core| async move { core.connection().await },
        |c| (c == ConnectionStatus::Ready).then_some(()),
    );
    front.call(front.core.disconnect());

    front.call(front.core.connect_address("ws://127.0.0.1:9".into()));
    let why = front.until(
        "the reason Home shows",
        |core| async move { core.connect_error().await },
        |e| e,
    );
    assert!(!why.is_empty());
    assert!(front.call(front.core.session()).is_none());
    front.call(front.core.connect_address(url));
    assert_eq!(
        front.call(front.core.connect_error()),
        None,
        "a connect clears it"
    );
    front.call(front.core.disconnect());

    // A sealed phrase that derives another key is dropped, not shown (trap 23).
    front.call(front.core.sign_out());
    let other = Key::create("other").unwrap();
    let crate::identity::IdentitySource::Phrase(phrase) = &other.source else {
        panic!("a created key has a phrase")
    };
    let mnemonic = bip39::Mnemonic::parse_in_normalized(bip39::Language::English, phrase).unwrap();
    let passphrase = crate::keyvault::passphrase().unwrap();
    let sealed =
        crate::keyvault::seal(&mnemonic.to_entropy(), &passphrase, crate::keyvault::LOG_N).unwrap();
    let mut file: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    file["entropy"] = serde_json::Value::String(sealed);
    std::fs::write(&path, file.to_string()).unwrap();
    front.call(front.core.sign_in(me.pubkey.clone()));
    assert_eq!(front.call(front.core.recovery_phrase()), None);

    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}

#[test]
fn requests_the_pane_pictures_and_the_call_panel_go_through_the_exported_core() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    let relay = front
        .runtime
        .block_on(crate::headless::tests::relay::start());
    let ana = signed_in(&front, &relay, "Ana");
    let (ben, cy, dee) = (
        Peer::start(relay.clone(), "Ben"),
        Peer::start(relay.clone(), "Cy"),
        Peer::start(relay.clone(), "Dee"),
    );
    let say = |peer: &Peer, text: &str| {
        peer.nostr(crate::nostr::service::NostrCmd::Send {
            peer: ana.pubkey.clone(),
            text: text.into(),
            reply_to: None,
            emoji: Vec::new(),
            replaces: None,
        })
    };
    say(&ben, "hi from ben");
    say(&cy, "hi from cy");
    say(&dee, "hi from dee");
    let requests = front.until(
        "three requests",
        |core| async move { core.dm_requests().await },
        |rows| (rows.len() == 3).then_some(rows),
    );
    assert_eq!(front.call(front.core.dm_request_count()), 3);
    assert!(requests.iter().all(|r| r.standing == DmStanding::Request));
    let from_ben = requests
        .iter()
        .find(|r| r.peer_pubkey == ben.pubkey)
        .unwrap();
    let last = from_ben.last.clone().expect("the request's last message");
    assert_eq!((last.content.as_str(), last.mine), ("hi from ben", false));

    front.call(front.core.accept_dm_request(ben.pubkey.clone()));
    front.call(front.core.ignore_dm_request(cy.pubkey.clone()));
    front.call(front.core.block_dm(dee.pubkey.clone()));
    let inbox = dm_rows(&front, "Ben in the inbox", |r| r.peer_pubkey == ben.pubkey);
    assert_eq!(inbox.standing, DmStanding::Inbox);
    front.until(
        "no requests left",
        |core| async move { core.dm_requests().await },
        |rows| rows.is_empty().then_some(()),
    );
    let dms = front.call(front.core.dms());
    assert!(dms.iter().all(|r| r.peer_pubkey == ben.pubkey));

    // The selected conversation counts as unread until the screen says it is on it.
    let channel = inbox.channel_id.clone();
    front.call(front.core.open_dm(channel.clone()));
    front.call(front.core.set_dm_pane_open(false));
    say(&ben, "are you there");
    dm_rows(&front, "unread while the pane is closed", |r| {
        r.peer_pubkey == ben.pubkey && r.unread == 1
    });
    let read_at = |front: &Front| {
        let ben = ben.pubkey.clone();
        front.call(front.core.run(move |inner| async move {
            Ok(inner.state()?.peek().dm_read_at.get(&ben).copied())
        }))
    };
    let before = read_at(&front);
    front.call(front.core.set_dm_pane_open(true));
    dm_rows(&front, "read once on screen", |r| {
        r.peer_pubkey == ben.pubkey && r.unread == 0
    });
    let deadline = Instant::now() + PATIENCE;
    while read_at(&front) == before {
        assert!(
            Instant::now() < deadline,
            "the read mark moved, not only the count"
        );
        std::thread::sleep(Duration::from_millis(20));
    }

    front.call(front.core.set_dm_muted(channel.clone(), true));
    dm_rows(&front, "muted", |r| r.peer_pubkey == ben.pubkey && r.muted);

    // Pictures: the core holds the state machine; no Blossom server is reachable here,
    // so a load fails as the chat shows it, and a view-once open fails before spending it.
    let (picture, once) = front.call(front.core.run({
        let channel = channel.clone();
        let peer = ben.pubkey.clone();
        move |inner| async move {
            let channel = id(&channel)?;
            let mut state = inner.state()?;
            let mut held = Vec::new();
            for view_once in [false, true] {
                let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
                let (mut descriptor, _) = crate::nostr::dm_image::encrypt(png)?;
                descriptor.view_once = view_once;
                let message = Id::new_v4();
                let row: crate::protocol::Message = serde_json::from_value(serde_json::json!({
                    "id": message,
                    "channel_id": channel,
                    "author": {"pubkey": peer, "username": "Ben"},
                    "content": "",
                    "created_at": "2026-11-30T10:00:00Z",
                }))
                .unwrap();
                let mut s = state.write();
                s.messages.entry(channel).or_default().push(row);
                s.dm_images.insert(
                    message,
                    crate::nostr::dm_image::Image::received(channel, descriptor),
                );
                held.push(message.to_string());
            }
            Ok((held[0].clone(), held[1].clone()))
        }
    }));
    let image_of = |front: &Front, message: &str| {
        let window = front.call(front.core.chat_window(channel.clone()));
        row(&window, message).and_then(|r| r.dm_image.clone())
    };
    let waiting = image_of(&front, &picture).expect("the picture's row");
    assert_eq!(waiting.status, DmImageStatus::Waiting);
    assert!(waiting.accepted && !waiting.mine);
    assert_eq!(
        front.call(front.core.dm_image(picture.clone(), false)),
        None
    );
    front.call(front.core.watch_dm_image(picture.clone(), true));
    let failed_load = window_until(&front, &channel, "the load's failure", |w| {
        row(&w, &picture)
            .and_then(|r| r.dm_image.clone())
            .filter(|i| i.status == DmImageStatus::Failed)
    });
    assert!(failed_load.failed.is_some());
    front.call(front.core.retry_dm_image(picture.clone()));
    front.call(front.core.watch_dm_image(picture.clone(), false));
    assert_eq!(
        image_of(&front, &picture).map(|i| i.status),
        Some(DmImageStatus::Waiting)
    );

    front.call(front.core.dismiss_error());
    let why = failed(
        front
            .runtime
            .block_on(front.core.open_view_once(channel.clone(), once.clone())),
    );
    assert_eq!(
        front.call(front.core.error()),
        Some(why),
        "a failure is the toast too"
    );
    assert!(
        image_of(&front, &once).is_some(),
        "a failed open spends nothing"
    );
    assert_eq!(
        failed(
            front
                .runtime
                .block_on(front.core.open_view_once(channel.clone(), picture.clone()))
        ),
        social::NOT_VIEW_ONCE
    );

    front.call(front.core.set_mic_volume(250));
    assert_eq!(front.call(front.core.mic_volume()), 200);
    assert_eq!(saved_settings(&front).mic_volume, 200);
    front.call(front.core.set_user_muted(ben.pubkey.clone(), true));
    let muted = front.call(front.core.run({
        let ben = ben.pubkey.clone();
        move |inner| async move { Ok(inner.state()?.peek().user_muted.contains(&ben)) }
    }));
    assert!(muted);
    front.call(front.core.set_user_muted(ben.pubkey.clone(), false));

    drop((ben, cy, dee));
    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}
