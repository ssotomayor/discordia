use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use discordia_bot::{Bot, BotIdentity};
use discordia_server::livekit::LiveKitConfig;
use discordia_server::protocol::{ChannelKind, ClientMessage, Id, ServerMessage};

async fn next_timeout(session: &mut Bot) -> ServerMessage {
    tokio::time::timeout(Duration::from_secs(5), session.next_event())
        .await
        .expect("timed out waiting for a gateway event")
        .expect("connection closed unexpectedly")
}

fn temp_data_dir() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "discordia-persist-{}-{}-{n}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

async fn spawn_on(dir: &Path) -> (String, discordia_server::ServerHandle) {
    let preferred: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let cfg = discordia_server::ServerConfig {
        livekit: LiveKitConfig::from_env(dir),
        operators: Default::default(),
        identities: Default::default(),
        launch: Default::default(),
        data_dir: dir.to_path_buf(),
        admission: Default::default(),
    };
    let handle = discordia_server::spawn(preferred, 100, cfg)
        .await
        .expect("spawn");
    (format!("ws://{}", handle.addr), handle)
}

const TINY_PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

#[tokio::test]
async fn state_survives_restart_and_media_is_offloaded() {
    let dir = temp_data_dir();

    let owner_id = BotIdentity::generate();
    let (guild_id, text_channel): (Id, Id);
    {
        let (url, handle) = spawn_on(&dir).await;
        let mut owner = Bot::connect_as_user(&url, &owner_id, "Owner")
            .await
            .unwrap();
        loop {
            if matches!(next_timeout(&mut owner).await, ServerMessage::Ready { .. }) {
                break;
            }
        }
        owner
            .send(&ClientMessage::CreateGuild {
                name: "Persistent".into(),
                template: None,
            })
            .await
            .unwrap();
        (guild_id, text_channel) = loop {
            if let ServerMessage::GuildJoined {
                guild, channels, ..
            } = next_timeout(&mut owner).await
            {
                let text = channels
                    .iter()
                    .find(|c| c.kind == ChannelKind::Text)
                    .unwrap()
                    .id;
                break (guild.id, text);
            }
        };
        owner
            .send_message(text_channel, "survives restarts")
            .await
            .unwrap();
        owner
            .send(&ClientMessage::SendMessage {
                image_name: None,
                channel_id: text_channel,
                content: "with an image".into(),
                image: Some(TINY_PNG.into()),
                image_preview: None,
                reply_to: None,
            })
            .await
            .unwrap();
        let mut seen = 0;
        while seen < 2 {
            if let ServerMessage::MessageCreate(_) = next_timeout(&mut owner).await {
                seen += 1;
            }
        }
        owner
            .send(&ClientMessage::CreateGuildEmoji {
                guild_id,
                shortcode: "wave".into(),
                image: TINY_PNG.into(),
            })
            .await
            .unwrap();
        while !matches!(
            next_timeout(&mut owner).await,
            ServerMessage::GuildEmojis { emojis, .. } if !emojis.is_empty()
        ) {}
        owner
            .send(&ClientMessage::CreateChannel {
                user_limit: 0,
                guild_id,
                name: "games".into(),
                kind: ChannelKind::Divider,
                topic: None,
                divider: discordia_server::protocol::DividerStyle::Centered,
            })
            .await
            .unwrap();
        while !matches!(
            next_timeout(&mut owner).await,
            ServerMessage::ChannelCreate(_)
        ) {}
        handle.abort();
    }

    let blobs: Vec<_> = std::fs::read_dir(dir.join("media"))
        .expect("media dir exists")
        .filter_map(|e| e.ok())
        .collect();
    assert!(!blobs.is_empty(), "image was offloaded to the blob store");
    assert!(dir.join("discordia.db").exists(), "sqlite file exists");

    let (url, handle) = spawn_on(&dir).await;
    let mut owner = Bot::connect_as_user(&url, &owner_id, "Owner")
        .await
        .unwrap();
    let (guilds, emojis, channels) = loop {
        if let ServerMessage::Ready {
            guilds,
            emojis,
            channels,
            ..
        } = next_timeout(&mut owner).await
        {
            break (guilds, emojis, channels);
        }
    };
    assert!(
        channels.iter().any(|c| c.kind == ChannelKind::Divider
            && c.divider == discordia_server::protocol::DividerStyle::Centered),
        "a divider and its style survived the restart"
    );
    assert!(
        guilds.iter().any(|g| g.id == guild_id),
        "owned guild survived the restart (membership rehydrated)"
    );
    assert!(
        emojis
            .iter()
            .any(|e| e.guild_id == guild_id && e.shortcode == "wave"),
        "a guild emoji survived the restart"
    );

    owner
        .send(&ClientMessage::FetchMessages {
            channel_id: text_channel,
            limit: 50,
            before_ms: None,
        })
        .await
        .unwrap();
    let history = loop {
        if let ServerMessage::MessageHistory {
            channel_id,
            messages,
        } = next_timeout(&mut owner).await
            && channel_id == text_channel
        {
            break messages;
        }
    };
    assert_eq!(history.len(), 2, "both messages survived");
    assert_eq!(history[0].content, "survives restarts");
    assert_eq!(history[1].content, "with an image");
    let img = history[1].image.as_deref().expect("image survived");
    assert!(
        img.starts_with("media:") && img.ends_with(".png"),
        "history names the blob, it does not carry it: {img}"
    );

    owner
        .send(&ClientMessage::FetchEmoji {
            images: vec![img.trim_start_matches("media:").to_string()],
        })
        .await
        .unwrap();
    let blob = loop {
        if let ServerMessage::EmojiBlobs { blobs } = next_timeout(&mut owner).await {
            break blobs.into_iter().next().expect("one blob");
        }
    };
    assert_eq!(blob.data_url, TINY_PNG, "the bytes come back on request");

    handle.abort();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn replies_are_quoted_server_side_and_survive_restart() {
    let dir = temp_data_dir();
    let author_id = BotIdentity::generate();
    let replier_id = BotIdentity::generate();

    let (guild_id, chan_a, chan_b, parent_id);
    {
        let (url, handle) = spawn_on(&dir).await;
        let mut author = Bot::connect_as_user(&url, &author_id, "Author")
            .await
            .unwrap();
        author
            .send(&ClientMessage::CreateGuild {
                name: "Replies".into(),
                template: None,
            })
            .await
            .unwrap();
        (guild_id, chan_a) = loop {
            if let ServerMessage::GuildJoined {
                guild, channels, ..
            } = next_timeout(&mut author).await
            {
                let text = channels
                    .iter()
                    .find(|c| c.kind == ChannelKind::Text)
                    .unwrap()
                    .id;
                break (guild.id, text);
            }
        };
        author
            .send(&ClientMessage::CreateChannel {
                user_limit: 0,
                divider: Default::default(),
                guild_id,
                name: "other".into(),
                kind: ChannelKind::Text,
                topic: None,
            })
            .await
            .unwrap();
        chan_b = loop {
            if let ServerMessage::ChannelCreate(c) = next_timeout(&mut author).await
                && c.id != chan_a
            {
                break c.id;
            }
        };

        author
            .send_message(chan_a, "the message being answered")
            .await
            .unwrap();
        parent_id = loop {
            if let ServerMessage::MessageCreate(m) = next_timeout(&mut author).await
                && m.channel_id == chan_a
            {
                break m.id;
            }
        };

        let mut replier = Bot::connect_as_user(&url, &replier_id, "Replier")
            .await
            .unwrap();
        replier
            .send(&ClientMessage::JoinGuild {
                guild_id,
                accept: true,
                pow_nonce: None,
            })
            .await
            .unwrap();
        loop {
            if let ServerMessage::GuildJoined { .. } = next_timeout(&mut replier).await {
                break;
            }
        }
        replier
            .reply_message(chan_a, "answering you", parent_id)
            .await
            .unwrap();
        let reply = loop {
            if let ServerMessage::MessageCreate(m) = next_timeout(&mut replier).await
                && m.content == "answering you"
            {
                break m;
            }
        };
        let q = reply.reply_to.expect("reply carries a quote");
        assert_eq!(q.message_id, parent_id);
        assert_eq!(
            q.author_pubkey,
            author_id.pubkey(),
            "quote is attributed to the parent's author"
        );
        assert_eq!(
            q.excerpt, "the message being answered",
            "excerpt comes from the server's row, not the client"
        );

        replier
            .reply_message(chan_b, "wrong channel", parent_id)
            .await
            .unwrap();
        let stray = loop {
            if let ServerMessage::MessageCreate(m) = next_timeout(&mut replier).await
                && m.content == "wrong channel"
            {
                break m;
            }
        };
        assert!(
            stray.reply_to.is_none(),
            "an id from another channel must not be quotable"
        );

        handle.abort();
    }

    let (url, handle) = spawn_on(&dir).await;
    let mut author = Bot::connect_as_user(&url, &author_id, "Author")
        .await
        .unwrap();
    loop {
        if let ServerMessage::Ready { .. } = next_timeout(&mut author).await {
            break;
        }
    }
    author
        .send(&ClientMessage::FetchMessages {
            channel_id: chan_a,
            limit: 50,
            before_ms: None,
        })
        .await
        .unwrap();
    let history = loop {
        if let ServerMessage::MessageHistory { messages, .. } = next_timeout(&mut author).await {
            break messages;
        }
    };
    let reply = history
        .iter()
        .find(|m| m.content == "answering you")
        .expect("reply survived the restart");
    let q = reply.reply_to.as_ref().expect("quote survived the restart");
    assert_eq!(q.message_id, parent_id);
    assert_eq!(q.excerpt, "the message being answered");
    handle.abort();
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn every_kind_of_blob_reference_is_found() {
    let dir = temp_data_dir();
    let (url, handle) = spawn_on(&dir).await;

    let owner = BotIdentity::generate();
    let mut session = Bot::connect_as_user(&url, &owner, "Owner").await.unwrap();
    loop {
        if matches!(
            next_timeout(&mut session).await,
            ServerMessage::Ready { .. }
        ) {
            break;
        }
    }
    session
        .send(&ClientMessage::CreateGuild {
            name: "Blobs".into(),
            template: None,
        })
        .await
        .unwrap();
    let (guild_id, channel_id) = loop {
        if let ServerMessage::GuildJoined {
            guild, channels, ..
        } = next_timeout(&mut session).await
        {
            let text = channels
                .iter()
                .find(|c| c.kind == ChannelKind::Text)
                .expect("text channel")
                .id;
            break (guild.id, text);
        }
    };

    session
        .send(&ClientMessage::SendMessage {
            image_name: None,
            channel_id,
            content: "picture".into(),
            image: Some(TINY_PNG.into()),
            image_preview: None,
            reply_to: None,
        })
        .await
        .unwrap();
    const OTHER_PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
    session
        .send(&ClientMessage::CreateGuildEmoji {
            guild_id,
            shortcode: "party".into(),
            image: OTHER_PNG.into(),
        })
        .await
        .unwrap();
    // A sound row stores the `media:` form, unlike an emoji row.
    const SILENT_WAV: &str =
        "data:audio/wav;base64,UklGRiQAAABXQVZFZm10IBAAAAABAAEAgLsAAAB3AQACABAAZGF0YQAAAAA=";
    session
        .send(&ClientMessage::CreateGuildSound {
            guild_id,
            name: "silence".into(),
            audio: SILENT_WAV.into(),
            emoji: None,
        })
        .await
        .unwrap();
    // A bundle is referenced only through the install's manifest, by hash.
    let page = b"<!doctype html><p>bundle</p>";
    let sha = {
        use sha2::Digest;
        hex::encode(sha2::Sha256::digest(page))
    };
    let app = BotIdentity::generate();
    let manifest = discordia_server::protocol::AppManifest {
        name: "Bundle".into(),
        description: String::new(),
        icon: String::new(),
        version: 1,
        permissions: Vec::new(),
        intents: Vec::new(),
        commands: Vec::new(),
        agent: None,
        activity: Some(discordia_server::protocol::ActivityManifest {
            sha256: sha,
            capabilities: Vec::new(),
            max_players: 1,
            url: None,
        }),
    };
    session
        .send(&ClientMessage::InstallBot {
            guild_id,
            bot_pubkey: app.pubkey().to_string(),
            name: String::new(),
            permissions: Vec::new(),
            intents: Vec::new(),
            manifest: Some(app.sign_manifest(&manifest)),
        })
        .await
        .unwrap();
    session
        .send(&ClientMessage::UploadActivityBundle {
            guild_id,
            bot_pubkey: app.pubkey().to_string(),
            data_url: {
                use base64::Engine;
                format!(
                    "data:{};base64,{}",
                    discordia_server::protocol::BUNDLE_MIME,
                    base64::engine::general_purpose::STANDARD.encode(page)
                )
            },
        })
        .await
        .unwrap();
    // A guild's picture for an app lives only in the install's look.
    const LOOK_PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGPgORH1HwAEQAIu0lxEEAAAAABJRU5ErkJggg==";
    session
        .send(&ClientMessage::SetAppLook {
            guild_id,
            bot_pubkey: app.pubkey().to_string(),
            name: String::new(),
            look: discordia_server::protocol::GuildLook {
                avatar: Some(LOOK_PNG.into()),
                ..Default::default()
            },
        })
        .await
        .unwrap();

    tokio::time::sleep(Duration::from_millis(400)).await;

    let store = discordia_server::store::Store::open(&dir.join("discordia.db"))
        .await
        .expect("open the store the server just wrote");
    let referenced = store.referenced_media().await.expect("scan references");

    let on_disk: Vec<String> = std::fs::read_dir(dir.join("media"))
        .expect("media dir")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.'))
        .collect();

    assert!(!on_disk.is_empty(), "something was written");
    assert!(
        on_disk.iter().any(|n| n.ends_with(".wav")),
        "the sound was stored: {on_disk:?}"
    );
    assert!(
        on_disk.iter().filter(|n| n.ends_with(".png")).count() >= 3,
        "the app's picture was stored beside the message's and the emoji's: {on_disk:?}"
    );
    assert!(
        on_disk.iter().any(|n| n.ends_with(".dxa")),
        "the bundle was stored: {on_disk:?}"
    );
    for name in &on_disk {
        assert!(
            referenced.contains(name),
            "blob {name} is on disk and unreferenced — the sweep would delete it.\n\
             referenced: {referenced:?}"
        );
    }

    handle.abort();
}

#[tokio::test]
async fn concurrent_redemptions_cannot_lose_each_other() {
    let dir = temp_data_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let store = discordia_server::store::Store::open(&dir.join("discordia.db"))
        .await
        .expect("open store");

    let guild = Id::new_v4();
    store
        .set_invite(guild, "code12345678", None, Some(5), "owner")
        .await
        .expect("mint");

    let (a, b) = tokio::join!(
        store.bump_invite_uses("code12345678"),
        store.bump_invite_uses("code12345678"),
    );
    a.expect("first bump");
    b.expect("second bump");

    let loaded = store.load_all().await.expect("reload");
    let invite = loaded
        .invites
        .iter()
        .find(|i| i.code == "code12345678")
        .expect("the invite survived");
    assert_eq!(
        invite.uses, 2,
        "both redemptions must be counted — a lost one hands the code back a use"
    );
    assert_eq!(invite.max_uses, Some(5), "the cap round-trips");
}

#[tokio::test]
async fn a_markdown_channel_keeps_the_setting_and_only_text_takes_it() {
    let dir = temp_data_dir();
    let owner_id = BotIdentity::generate();
    let text: Id;
    {
        let (url, handle) = spawn_on(&dir).await;
        let mut owner = Bot::connect_as_user(&url, &owner_id, "Owner")
            .await
            .unwrap();
        owner
            .send(&ClientMessage::CreateGuild {
                name: "Docs".into(),
                template: None,
            })
            .await
            .unwrap();
        let channels = loop {
            if let ServerMessage::GuildJoined { channels, .. } = next_timeout(&mut owner).await {
                break channels;
            }
        };
        let of = |kind| channels.iter().find(|c| c.kind == kind).unwrap().clone();
        let (t, voice) = (of(ChannelKind::Text), of(ChannelKind::Voice));
        text = t.id;

        let mut update =
            async |c: &discordia_server::protocol::Channel, name: &str, markdown: Option<bool>| {
                owner
                    .send(&ClientMessage::UpdateChannel {
                        channel_id: c.id,
                        divider: None,
                        name: Some(name.into()),
                        topic: None,
                        read_only: Some(false),
                        position: None,
                        user_limit: None,
                        slowmode_secs: Some(0),
                        markdown,
                    })
                    .await
                    .unwrap();
                loop {
                    if let ServerMessage::ChannelUpdate(u) = next_timeout(&mut owner).await
                        && u.id == c.id
                    {
                        return u;
                    }
                }
            };
        assert!(update(&t, &t.name, Some(true)).await.markdown);
        assert!(
            update(&t, "notes", None).await.markdown,
            "an update that does not mention it keeps it"
        );
        assert!(
            !update(&voice, &voice.name, Some(true)).await.markdown,
            "a voice channel has no messages to render"
        );
        handle.abort();
    }
    tokio::time::sleep(Duration::from_millis(200)).await;

    let (url, handle) = spawn_on(&dir).await;
    let mut owner = Bot::connect_as_user(&url, &owner_id, "Owner")
        .await
        .unwrap();
    let channels = loop {
        if let ServerMessage::Ready { channels, .. } = next_timeout(&mut owner).await {
            break channels;
        }
    };
    assert!(channels.iter().any(|c| c.id == text && c.markdown));
    handle.abort();
}

#[tokio::test]
async fn a_guild_s_look_for_an_app_survives_a_restart() {
    let dir = temp_data_dir();
    let owner_id = BotIdentity::generate();
    let app = BotIdentity::generate();
    let look = discordia_server::protocol::GuildLook {
        avatar: None,
        banner: None,
        bio: Some("Dressed by this guild".into()),
    };
    let guild_id = {
        let (url, handle) = spawn_on(&dir).await;
        let mut owner = Bot::connect_as_user(&url, &owner_id, "Owner")
            .await
            .unwrap();
        while !matches!(next_timeout(&mut owner).await, ServerMessage::Ready { .. }) {}
        owner
            .send(&ClientMessage::CreateGuild {
                name: "Looks".into(),
                template: None,
            })
            .await
            .unwrap();
        let guild_id = loop {
            if let ServerMessage::GuildJoined { guild, .. } = next_timeout(&mut owner).await {
                break guild.id;
            }
        };
        owner
            .send(&ClientMessage::InstallBot {
                guild_id,
                bot_pubkey: app.pubkey().to_string(),
                name: "Plain".into(),
                permissions: vec![discordia_server::protocol::Permission::SendMessages],
                intents: Vec::new(),
                manifest: None,
            })
            .await
            .unwrap();
        owner
            .send(&ClientMessage::SetAppLook {
                guild_id,
                bot_pubkey: app.pubkey().to_string(),
                name: "Dressed".into(),
                look: look.clone(),
            })
            .await
            .unwrap();
        loop {
            if let ServerMessage::MemberJoin(m) = next_timeout(&mut owner).await
                && m.user.username == "Dressed"
            {
                break;
            }
        }
        handle.abort();
        guild_id
    };

    let (url, handle) = spawn_on(&dir).await;
    let mut owner = Bot::connect_as_user(&url, &owner_id, "Owner")
        .await
        .unwrap();
    let members = loop {
        if let ServerMessage::Ready { members, .. } = next_timeout(&mut owner).await {
            break members;
        }
    };
    let row = members
        .iter()
        .find(|m| m.guild_id == guild_id && m.user.pubkey == app.pubkey())
        .expect("the app's row came back");
    assert_eq!(row.user.username, "Dressed");
    assert_eq!(
        row.look, look,
        "rebuilt from the install, which is its only copy"
    );
    handle.abort();
    let _ = std::fs::remove_dir_all(&dir);
}
