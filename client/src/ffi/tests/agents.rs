//! One of my agents saved with a sealed key, listed, tried against a loopback
//! provider, paused and deleted through the exported core.

use super::*;

/// An OpenAI-compatible provider on loopback that always says the same thing.
async fn mock_provider() -> String {
    use axum::{Json, Router, routing::post};
    let app = Router::new().route(
        "/v1/chat/completions",
        post(|| async {
            Json(serde_json::json!({
                "choices": [{ "message": { "content": "pong from the mock" }, "finish_reason": "stop" }],
                "usage": { "total_tokens": 5 }
            }))
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}/v1")
}

const SECRET: &str = "sk-never-returned-1234";

#[test]
fn an_agent_is_saved_listed_tried_paused_and_deleted_through_the_exported_core() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    let relay = front
        .runtime
        .block_on(crate::headless::tests::relay::start());
    signed_in(&front, &relay, "Ola");
    let provider = front.runtime.block_on(mock_provider());

    let panel = front.call(front.core.agents());
    assert!(panel.mine.is_empty() && !panel.operator);
    let fresh = front.call(front.core.agent_editor(None));
    assert!(fresh.pubkey.is_none() && !fresh.key_set);
    let mut form = fresh.form;
    form.preset = AgentPreset::Custom;
    form.base_url = provider;
    form.model = "mock-1".into();
    let unnamed = front.ask(front.core.save_agent(None, form.clone(), SECRET.into()));
    assert!(
        matches!(unnamed, Err(CoreError::Failed { ref detail }) if detail == "Give it a name."),
        "{unnamed:?}"
    );
    form.name = "Helper".into();
    let key = front.call(front.core.save_agent(None, form.clone(), SECRET.into()));
    let row = front.until(
        "the saved agent",
        |core| async move { core.agents().await },
        |p| p.mine.into_iter().next(),
    );
    assert_eq!(
        (row.pubkey.as_str(), row.name.as_str()),
        (key.as_str(), "Helper")
    );
    assert!(row.enabled && row.runs.is_empty());

    let editor = front.call(front.core.agent_editor(Some(key.clone())));
    assert!(editor.key_set, "the sealed key is reported, not returned");
    assert!(!format!("{editor:?}").contains(SECRET));
    assert_eq!(editor.form.model, "mock-1");

    let reply = front.call(front.core.try_agent(
        Some(key.clone()),
        editor.form.clone(),
        String::new(),
        " hello ".into(),
        false,
    ));
    assert_eq!(reply, "pong from the mock");

    front.call(front.core.set_agent_enabled(key.clone(), false));
    front.until(
        "the pause",
        |core| async move { core.agents().await },
        |p| p.mine.into_iter().find(|r| !r.enabled),
    );
    assert!(
        front.ask(front.core.server_agent_editor(None)).is_err(),
        "only an operator edits server agents"
    );
    front.call(front.core.delete_agent(key.clone()));
    front.until(
        "the deletion",
        |core| async move { core.agents().await },
        |p| p.mine.is_empty().then_some(()),
    );
    assert!(front.ask(front.core.agent_editor(Some(key))).is_err());
    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}
