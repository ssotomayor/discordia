//! An app looked up by key, installed with consent, commanded, widened and removed
//! through the exported core, against a real app on `discordia-bot`.

use discordia_bot::{Bot, BotIdentity};
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;

use super::*;
use crate::protocol::{
    AppManifest, ArgValue, BotCommand, CommandOption, Intent as Wanted, Permission as Grant,
    ServerMessage,
};

fn manifest(version: u64, permissions: Vec<Grant>) -> AppManifest {
    AppManifest {
        name: "Dice".into(),
        description: "Rolls for the table".into(),
        icon: "🎲".into(),
        version,
        permissions,
        intents: vec![Wanted::GuildMessages],
        commands: vec![roller()],
        agent: None,
        activity: None,
    }
}

fn roller() -> BotCommand {
    BotCommand::new("roll", "Roll")
        .option(CommandOption::choice(
            "die",
            "Die",
            &[("d6", "D6"), ("d20", "D20")],
        ))
        .option(CommandOption::integer("times", "Times", 1, 5).shown_when("die", &["d20"]))
        .option(CommandOption::text("note", "Note", 40).optional())
        .option(CommandOption::members("who", "Who", 1, 2).optional())
}

/// Every event a relay holds that matches `filter`.
async fn relay_events(relay: &str, filter: serde_json::Value) -> Vec<serde_json::Value> {
    let (mut socket, _) = tokio_tungstenite::connect_async(relay).await.unwrap();
    let req = serde_json::json!(["REQ", "count", filter]);
    socket.send(Message::Text(req.to_string())).await.unwrap();
    let mut out = Vec::new();
    while let Some(Ok(Message::Text(text))) = socket.next().await {
        let frame: serde_json::Value = serde_json::from_str(&text).unwrap();
        match frame[0].as_str() {
            Some("EVENT") => out.push(frame[2].clone()),
            Some("EOSE") => break,
            _ => {}
        }
    }
    out
}

async fn publish(relay: &str, event: &str) {
    let (mut socket, _) = tokio_tungstenite::connect_async(relay).await.unwrap();
    let event: serde_json::Value = serde_json::from_str(event).unwrap();
    let frame = serde_json::json!(["EVENT", event]);
    socket.send(Message::Text(frame.to_string())).await.unwrap();
    let _ = socket.next().await;
}

async fn next_of<T>(bot: &mut Bot, mut want: impl FnMut(ServerMessage) -> Option<T>) -> T {
    let wait = async {
        loop {
            let event = bot.next_event().await.expect("the app's connection closed");
            if let Some(found) = want(event) {
                return found;
            }
        }
    };
    tokio::time::timeout(PATIENCE, wait)
        .await
        .expect("the app timed out")
}

fn integrations_until<R>(
    front: &Front,
    gid: &str,
    what: &str,
    found: impl Fn(Integrations) -> Option<R>,
) -> R {
    front.until(
        what,
        |core| {
            let gid = gid.to_string();
            async move { core.integrations(gid).await }
        },
        found,
    )
}

fn input(id: &str, value: &str) -> CommandInput {
    CommandInput {
        id: id.into(),
        value: value.into(),
        members: Vec::new(),
    }
}

#[test]
fn an_app_is_looked_up_installed_commanded_widened_and_removed_through_the_exported_core() {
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
    let channel = front
        .call(front.core.select_guild(gid.clone()))
        .expect("a text channel opens");
    front.call(front.core.open_integrations(gid.clone()));
    let empty = integrations_until(&front, &gid, "the owner's integrations", |i| {
        i.can_manage.then_some(i)
    });
    assert!(empty.installs.is_empty());
    assert!(!empty.installable.is_empty() && empty.intents.len() == 4);

    let app = BotIdentity::generate();
    let key = app.pubkey().to_string();
    let v1 = app.sign_manifest_with_relays(
        &manifest(1, vec![Grant::SendMessages]),
        std::slice::from_ref(&relay),
    );
    front.runtime.block_on(publish(&relay, &v1));
    assert!(
        front
            .ask(front.core.look_up_app(gid.clone(), "nsec1nope".into()))
            .is_err(),
        "a private key is refused as the field refuses it"
    );
    assert!(
        front
            .ask(front.core.install_app(gid.clone(), key.clone()))
            .is_err(),
        "nothing is installed before it is looked up"
    );
    front.call(
        front
            .core
            .look_up_app(gid.clone(), crate::identity::npub_of(&key)),
    );
    let consent = integrations_until(&front, &gid, "the manifest from the relay", |i| {
        match i.lookup {
            Some(AppLookup::Found { consent }) => Some(consent),
            _ => None,
        }
    });
    assert_eq!((consent.name.as_str(), consent.version), ("Dice", 1));
    assert_eq!(consent.permissions[0].permission, Permission::SendMessages);
    assert_eq!(consent.intents[0].intent, Intent::GuildMessages);
    assert_eq!(consent.commands, ["Roll"]);
    assert!(consent.installed_version.is_none() && consent.widens.is_empty());
    assert!(
        consent.unreachable,
        "a loopback server has no address an app elsewhere could dial"
    );

    // What the consent queues when the session has an address (a loopback one has
    // none): the session's effect must send it once the host lists the install.
    let notice = crate::features::pending_notice::PendingNotice {
        app: key.clone(),
        relays: vec![relay.clone()],
        notice: crate::protocol::AppInstallNotice {
            server: "wss://chat.example.org".into(),
            guild_id: gid.parse().unwrap(),
        },
        asked_at: chrono::Utc::now().timestamp(),
    };
    front.call(front.core.run(move |inner| async move {
        inner.state()?.write().app_notices.push(notice);
        Ok(())
    }));
    front.call(front.core.install_app(gid.clone(), key.clone()));
    let row = integrations_until(&front, &gid, "the install", |i| {
        i.installs.into_iter().find(|r| r.bot_pubkey == key)
    });
    assert_eq!(row.version, Some(1));
    assert_eq!(row.permissions.len(), 1);
    assert!(row.update.is_none());
    let wraps = serde_json::json!({"kinds": [1059], "#p": [key.clone()]});
    let deadline = Instant::now() + PATIENCE;
    while front
        .runtime
        .block_on(relay_events(&relay, wraps.clone()))
        .is_empty()
    {
        assert!(Instant::now() < deadline, "the install notice never went");
        std::thread::sleep(Duration::from_millis(50));
    }

    let mut bot = front.runtime.block_on(async {
        let mut bot = Bot::connect(&url, &app, "Dice").await.unwrap();
        next_of(&mut bot, |m| {
            matches!(m, ServerMessage::Ready { .. }).then_some(())
        })
        .await;
        bot.register_commands(vec![roller()]).await.unwrap();
        bot
    });
    let set = front.until(
        "the bot's commands",
        |core| {
            let (gid, key) = (gid.clone(), key.clone());
            async move { core.bot_commands(gid, key).await }
        },
        |set| set.filter(|s| s.usable),
    );
    assert_eq!(set.channel_id.as_deref(), Some(channel.as_str()));
    let kinds: Vec<_> = set.commands[0].fields.iter().map(|f| &f.kind).collect();
    assert!(matches!(kinds[0], CommandFieldKind::Choice { .. }));
    assert_eq!(*kinds[1], CommandFieldKind::Integer { min: 1, max: 5 });
    assert_eq!(*kinds[2], CommandFieldKind::Text { max_len: 40 });
    assert_eq!(*kinds[3], CommandFieldKind::Members { min: 1, max: 2 });
    let dialog = front
        .call(front.core.command_dialog(
            gid.clone(),
            key.clone(),
            "roll".into(),
            vec![input("die", "d20")],
        ))
        .unwrap();
    assert_eq!(dialog.shown, ["die", "times", "note", "who"]);
    let people = front.call(front.core.command_people(gid.clone(), "ola".into(), vec![]));
    assert_eq!(people.len(), 1);

    let refused = front.ask(front.core.invoke_command(
        gid.clone(),
        channel.clone(),
        key.clone(),
        "roll".into(),
        vec![input("die", "d20"), input("times", "lots")],
    ));
    assert!(
        matches!(refused, Err(CoreError::Failed { ref detail }) if detail == "Times must be a whole number"),
        "{refused:?}"
    );
    let mut who = input("who", "");
    who.members = vec![people[0].pubkey.clone()];
    front.call(front.core.invoke_command(
        gid.clone(),
        channel.clone(),
        key.clone(),
        "roll".into(),
        vec![
            input("die", "d20"),
            input("times", " 3 "),
            input("note", "for luck"),
            who,
        ],
    ));
    front.runtime.block_on(async {
        let invocation = next_of(&mut bot, |m| match m {
            ServerMessage::CommandInvoked(inv) => Some(inv),
            _ => None,
        })
        .await;
        let values: Vec<_> = invocation.args.iter().map(|a| a.value.clone()).collect();
        assert_eq!(
            values,
            [
                ArgValue::Choice("d20".into()),
                ArgValue::Integer(3),
                ArgValue::Text("for luck".into()),
                ArgValue::Members(vec![ola.pubkey.clone()]),
            ]
        );
        bot.respond(&invocation, "7, 12, 20").await.unwrap();
    });
    let note = front.until(
        "the private answer",
        |core| {
            let channel = channel.clone();
            async move { core.command_notes(channel).await }
        },
        |notes| notes.into_iter().next(),
    );
    assert_eq!(note.content, "7, 12, 20");
    assert_eq!(note.bot_pubkey, key);
    front.call(front.core.dismiss_command_note(note.invocation_id));
    assert!(
        front
            .call(front.core.command_notes(channel.clone()))
            .is_empty()
    );

    front.runtime.block_on(async {
        bot.register_manifest(
            &app,
            &manifest(2, vec![Grant::SendMessages, Grant::AddReactions]),
        )
        .await
        .unwrap();
    });
    let update = integrations_until(&front, &gid, "the wider version waiting", |i| {
        i.installs.into_iter().find_map(|r| r.update)
    });
    assert_eq!(update.version, 2);
    assert_eq!(update.asks_more, ["Add reactions"]);
    front.call(front.core.approve_app_update(gid.clone(), key.clone()));
    let approved = integrations_until(&front, &gid, "the approval", |i| {
        i.installs
            .into_iter()
            .find(|r| r.version == Some(2) && r.update.is_none())
    });
    assert!(
        approved
            .permissions
            .iter()
            .any(|p| p.permission == Permission::AddReactions)
    );

    front.call(front.core.uninstall_app(gid.clone(), key.clone()));
    integrations_until(&front, &gid, "the removal", |i| {
        i.installs.is_empty().then_some(())
    });
    assert_eq!(
        front.runtime.block_on(relay_events(&relay, wraps)).len(),
        1,
        "the notice went once"
    );
    drop(bot);
    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}
