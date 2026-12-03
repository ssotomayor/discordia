//! Add guild → Discord through the exported core, against a loopback stand-in for Discord.

use super::*;
use crate::discord_import_flow::Endpoints;
use crate::protocol::{GuildCreation, ServerLimits, ServerSettings};

const TOKEN: &str = "good-bot-token";
const REFUSED: &str =
    "the server did not create the guild; it may have refused (guild limit?) — see the toast";

fn png() -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(16, 16, image::Rgba([200, 40, 90, 255]))
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    bytes
}

/// Two servers; Alpha Club has a category, two text channels, a voice one, two roles and an emoji.
async fn fake_discord() -> Endpoints {
    use axum::http::{HeaderMap, StatusCode, header};
    use axum::response::{IntoResponse, Response};
    use axum::{Json, Router, routing::get};
    use serde_json::{Value, json};

    fn answer(headers: &HeaderMap, body: Value) -> Response {
        let auth = headers.get("authorization").and_then(|v| v.to_str().ok());
        if auth != Some(&format!("Bot {TOKEN}")) {
            return (StatusCode::UNAUTHORIZED, "401: Unauthorized").into_response();
        }
        Json(body).into_response()
    }
    fn api(body: Value) -> axum::routing::MethodRouter {
        get(move |headers: HeaderMap| {
            let body = body.clone();
            async move { answer(&headers, body) }
        })
    }
    let picture = png();
    let cdn = get(move || {
        let picture = picture.clone();
        async move { ([(header::CONTENT_TYPE, "image/png")], picture) }
    });
    let app = Router::new()
        .route(
            "/api/users/@me/guilds",
            api(json!([
                { "id": "200", "name": "Zeta Lounge" },
                { "id": "100", "name": "Alpha Club" },
            ])),
        )
        .route(
            "/api/guilds/100",
            api(json!({
                "name": "Alpha Club", "icon": "abc", "banner": null,
                "description": "Brought over for a test",
            })),
        )
        .route(
            "/api/guilds/100/channels",
            api(json!([
                { "id": "10", "type": 4, "name": "Talk", "position": 0 },
                { "id": "11", "type": 0, "name": "general", "position": 0, "parent_id": "10",
                  "topic": "Say hi", "permission_overwrites": [{ "id": "100", "deny": "2048" }] },
                { "id": "12", "type": 0, "name": "rules", "position": 0, "rate_limit_per_user": 5 },
                { "id": "13", "type": 2, "name": "Lounge", "position": 1, "parent_id": "10" },
            ])),
        )
        .route(
            "/api/guilds/100/roles",
            api(json!([
                { "id": "100", "name": "@everyone", "position": 0, "permissions": "0" },
                { "id": "21", "name": "Mods", "color": 16711680, "position": 2, "permissions": "8192" },
                { "id": "22", "name": "Members", "position": 1, "permissions": "0" },
            ])),
        )
        .route(
            "/api/guilds/100/emojis",
            api(json!([{ "id": "900", "name": "PartyCat", "animated": false }])),
        )
        .route("/cdn/icons/100/abc.png", cdn.clone())
        .route("/cdn/emojis/900.png", cdn);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    Endpoints {
        api: leak(format!("http://{addr}/api")),
        cdn: leak(format!("http://{addr}/cdn")),
    }
}

fn point_at(front: &Front, discord: Endpoints) {
    front.call(front.core.run(move |inner| async move {
        inner.discord_import.discord.set(discord);
        Ok(())
    }));
}

fn import_until<R>(front: &Front, what: &str, found: impl Fn(DiscordImport) -> Option<R>) -> R {
    front.until(
        what,
        |core| async move { core.discord_import().await },
        found,
    )
}

fn ready(front: &Front) {
    front.until(
        "Ready",
        |core| async move { core.connection().await },
        |c| (c == ConnectionStatus::Ready).then_some(()),
    );
}

/// Token, list, plan, then the import itself, which `WAIT_FOR_SERVER` paces.
fn read_alpha_club(front: &Front, discord: Endpoints) -> DiscordImportPlan {
    front.call(front.core.open_discord_import());
    point_at(front, discord);
    front.call(front.core.set_discord_token(TOKEN.into()));
    front.call(front.core.find_discord_servers());
    import_until(front, "the servers", |d| {
        (d.step == DiscordImportStep::Servers).then_some(())
    });
    front.call(front.core.choose_discord_server("100".into()));
    import_until(front, "the plan", |d| d.plan)
}

#[test]
fn a_discord_server_is_listed_read_and_imported_through_the_exported_core() {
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
    let discord = front.runtime.block_on(fake_discord());
    front.call(front.core.connect_address(url));
    ready(&front);

    front.call(front.core.open_discord_import());
    point_at(&front, discord);
    let fresh = front.call(front.core.discord_import());
    assert_eq!(fresh.step, DiscordImportStep::Token);
    assert!(!fresh.token_set && !fresh.can_find && !fresh.locked);

    front.call(front.core.set_discord_token("  not-the-token ".into()));
    front.call(front.core.find_discord_servers());
    let refused = import_until(&front, "the token refused", |d| {
        (!d.busy).then_some(d.error).flatten()
    });
    assert_eq!(refused, "Discord rejected that token");

    front.call(front.core.set_discord_token(TOKEN.into()));
    let typed = front.call(front.core.discord_import());
    assert!(typed.token_set && typed.can_find);
    front.call(front.core.find_discord_servers());
    let listed = import_until(&front, "the servers", |d| {
        (d.step == DiscordImportStep::Servers).then_some(d)
    });
    assert!(listed.error.is_none(), "a new ask clears the last error");
    let names: Vec<&str> = listed.servers.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Alpha Club", "Zeta Lounge"]);
    assert!(!format!("{listed:?}").contains(TOKEN), "the token stays in");
    let unknown = front.ask(front.core.choose_discord_server("999".into()));
    assert!(
        matches!(unknown, Err(CoreError::Failed { ref detail }) if detail == "That server is not in the list."),
        "{unknown:?}"
    );

    front.call(front.core.choose_discord_server("100".into()));
    let plan = import_until(&front, "the plan", |d| d.plan);
    let channels: Vec<(&str, bool)> = plan
        .channels
        .iter()
        .map(|c| (c.name.as_str(), c.voice))
        .collect();
    assert_eq!(
        channels,
        [("rules", false), ("general", false), ("Lounge", true)]
    );
    assert_eq!(plan.channels[0].slowmode_secs, 5);
    assert!(plan.channels[1].read_only, "@everyone may not send there");
    let roles: Vec<(&str, Option<&str>)> = plan
        .roles
        .iter()
        .map(|r| (r.name.as_str(), r.color.as_deref()))
        .collect();
    assert_eq!(roles, [("Members", None), ("Mods", Some("#ff0000"))]);
    assert_eq!(plan.emojis.len(), 1);
    assert_eq!(plan.emojis[0].shortcode, "partycat");
    assert!(
        plan.icon
            .as_deref()
            .is_some_and(|i| i.starts_with("data:image/png;base64,"))
    );
    assert!(
        plan.skipped.iter().any(|s| s.starts_with("1 categories")),
        "{:?}",
        plan.skipped
    );

    front.call(front.core.start_discord_import());
    let working = import_until(&front, "progress", |d| d.progress.map(|p| (p, d.locked)));
    assert!(working.1, "the dialog stays open while it runs");
    assert_eq!(working.0.total, plan.writes);
    assert!(
        !front.call(front.core.close_discord_import()),
        "no closing mid-import"
    );
    let done = import_until(&front, "the result", |d| {
        matches!(d.step, DiscordImportStep::Done | DiscordImportStep::Failed).then_some(d)
    });
    assert_eq!(done.step, DiscordImportStep::Done, "{:?}", done.failure);
    assert!(!done.locked);
    assert!(
        done.summary
            .as_deref()
            .is_some_and(|s| s.starts_with("3 of 3 channels")),
        "{:?}",
        done.summary
    );
    let gid = done.guild_id.unwrap();
    let guild = front
        .call(front.core.guilds())
        .into_iter()
        .find(|g| g.id == gid)
        .expect("the imported guild");
    assert_eq!(guild.name, "Alpha Club");
    let mut made: Vec<String> = front
        .call(front.core.channels(gid.clone()))
        .into_iter()
        .map(|c| c.name)
        .collect();
    made.sort();
    assert_eq!(made, ["Lounge", "general", "rules"]);
    let guild_id: Id = gid.parse().unwrap();
    let (roles, emojis) = front.call(front.core.run(move |inner| async move {
        let state = inner.state()?;
        let s = state.peek();
        Ok((
            s.roles_of(guild_id)
                .iter()
                .map(|r| r.name.clone())
                .collect::<Vec<_>>(),
            s.emojis_of(guild_id)
                .iter()
                .map(|e| e.shortcode.clone())
                .collect::<Vec<_>>(),
        ))
    }));
    assert!(
        roles.iter().any(|r| r == "Mods") && roles.iter().any(|r| r == "Members"),
        "{roles:?}"
    );
    assert_eq!(emojis, ["partycat"]);

    front.call(front.core.open_imported_guild());
    let selection = front.call(front.core.selection());
    assert_eq!(selection.guild_id.as_deref(), Some(gid.as_str()));
    assert!(!selection.dm_mode);
    let closed = front.call(front.core.discord_import());
    assert_eq!(closed.step, DiscordImportStep::Token);
    assert!(
        !closed.token_set,
        "Open guild closes the panel, and the token with it"
    );
}

/// Nothing up front refuses: the panel runs, and the server's refusal ends it (trap 5).
#[test]
fn a_member_who_may_not_create_guilds_is_refused_by_the_server() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    let relay = front
        .runtime
        .block_on(crate::headless::tests::relay::start());
    let pat = Peer::start(relay.clone(), "Pat");
    signed_in(&front, &relay, "Ola");
    let (url, _server) = front
        .runtime
        .block_on(crate::headless_tests::start_server_with(
            [pat.pubkey.clone()].into(),
        ));
    let discord = front.runtime.block_on(fake_discord());
    pat.connect(url.clone());
    pat.send(ClientMessage::SetServerSettings {
        settings: ServerSettings {
            limits: ServerLimits {
                guild_creation: GuildCreation::Operators,
                ..Default::default()
            },
            ..Default::default()
        },
    });
    pat.until("operators only", |s| {
        (s.server_info.limits.guild_creation == GuildCreation::Operators).then_some(())
    });
    front.call(front.core.connect_address(url));
    ready(&front);
    front.call(front.core.open_guild_hub());
    assert!(
        !front.call(front.core.guild_hub(String::new())).may_create,
        "the Create tab hides its form; the Discord tab does not"
    );

    read_alpha_club(&front, discord);
    front.call(front.core.start_discord_import());
    let failed = import_until(&front, "the refusal", |d| d.failure);
    assert_eq!(failed, REFUSED);
    assert_eq!(
        front.call(front.core.error()).as_deref(),
        Some("only this server's operator creates guilds here")
    );
    assert!(
        !front
            .call(front.core.guilds())
            .iter()
            .any(|g| g.name == "Alpha Club")
    );
    assert!(front.call(front.core.close_discord_import()));
}
