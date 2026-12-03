//! Server Settings through the exported core: refused to a member, read and saved by the operator.

use super::*;

fn ready(front: &Front) {
    front.until(
        "Ready",
        |core| async move { core.guilds().await },
        |guilds| (!guilds.is_empty()).then_some(()),
    );
}

#[test]
fn an_operator_reads_and_saves_server_settings_and_a_member_is_refused() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    let relay = front
        .runtime
        .block_on(crate::headless::tests::relay::start());
    let ola = signed_in(&front, &relay, "Ola");
    let (elsewhere, _theirs) = front
        .runtime
        .block_on(crate::headless_tests::start_server_with(Default::default()));
    front.call(front.core.connect_address(elsewhere));
    ready(&front);
    for refused in [
        front.ask(front.core.open_server_settings()).err(),
        front.ask(front.core.server_settings()).err(),
        front.ask(front.core.set_apps_policy(AppsPolicy::Off)).err(),
    ] {
        assert!(
            matches!(refused, Some(CoreError::Failed { ref detail }) if detail == "Only this server's operator can do that."),
            "{refused:?}"
        );
    }

    let (mine, _server) = front
        .runtime
        .block_on(crate::headless_tests::start_server_with(
            [ola.pubkey.clone()].into(),
        ));
    front.call(front.core.connect_address(mine));
    let deadline = Instant::now() + PATIENCE;
    while front.ask(front.core.server_settings()).is_err() {
        assert!(Instant::now() < deadline, "never the operator's Ready");
        let seen = front.changes.seen();
        front.changes.wait_past(seen, deadline);
    }
    front.call(front.core.open_server_settings());
    let snap = front.until(
        "the settings and the Apps tab",
        |core| async move { core.server_settings().await },
        |s| (s.form.is_some() && s.apps.is_some()).then_some(s),
    );
    let mut form = snap.form.unwrap();
    assert_eq!(snap.apps.unwrap().policy, AppsPolicy::Open);
    form.name = "Book Club".into();
    form.upload_kb = "lots".into();
    let bad = front.ask(front.core.save_server_settings(form.clone(), false));
    assert!(
        matches!(bad, Err(CoreError::Failed { ref detail }) if detail == "Chat files must be a whole number."),
        "{bad:?}"
    );
    form.upload_kb = "2000".into();
    form.message_days = "30".into();
    let changes = front.call(front.core.server_settings_changes(form.clone()));
    assert!(changes.dirty);
    assert_eq!(changes.shortens_history, Some(30));
    assert!(
        front
            .ask(front.core.save_server_settings(form.clone(), false))
            .is_err(),
        "a shorter history asks first"
    );
    front.call(front.core.save_server_settings(form, true));
    front.until(
        "the saved name",
        |core| async move { core.server_settings().await },
        |s| {
            s.form
                .filter(|f| f.name == "Book Club" && f.message_days == "30")
                .map(|_| ())
        },
    );
    front.call(front.core.set_apps_policy(AppsPolicy::Approved));
    front.until(
        "the policy",
        |core| async move { core.server_settings().await },
        |s| {
            s.apps
                .filter(|a| a.policy == AppsPolicy::Approved)
                .map(|_| ())
        },
    );
    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}
