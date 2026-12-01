#[cfg(target_os = "android")]
use crate::dm_alerts::apply_action;
use crate::dm_alerts::{Notice, notification_read_marks, open_inbox};
#[cfg(target_os = "android")]
use crate::nostr::service::conversation_id;
use crate::state::{AppState, DmStanding};

#[cfg(any(target_os = "android", target_os = "windows"))]
fn use_read_notification_dismissal(state: dioxus::prelude::Signal<AppState>, account: String) {
    use dioxus::prelude::*;
    let peers = use_memo(move || notification_read_marks(&state.read()));
    let mut dismissed = use_signal(std::collections::HashMap::new);
    use_effect(move || {
        for (peer, at) in peers() {
            if dismissed.peek().get(&peer) == Some(&at) {
                continue;
            }
            #[cfg(target_os = "windows")]
            crate::windows_notifications::dismiss_dm_notification(&account, &peer, at);
            #[cfg(target_os = "android")]
            native::dispatch(
                "dismissReadDmNotification",
                serde_json::json!({
                    "account": account,
                    "peer": &peer,
                    "at": at,
                })
                .to_string(),
            );
            dismissed.write().insert(peer, at);
        }
    });
}

/// A notification's Reply or Mark as read, for the account it was posted for.
#[cfg(target_os = "android")]
#[derive(Clone, Debug, PartialEq)]
struct NotificationAction {
    account: String,
    peer: String,
    reply: Option<String>,
}

#[cfg(any(target_os = "android", target_os = "windows"))]
#[derive(Clone, Default)]
struct NativeState {
    #[cfg(target_os = "android")]
    resumed: bool,
    open: Option<(String, String)>,
    #[cfg(target_os = "android")]
    actions: Vec<NotificationAction>,
}

#[cfg(any(target_os = "android", target_os = "windows"))]
fn events() -> &'static tokio::sync::watch::Sender<NativeState> {
    static EVENTS: std::sync::OnceLock<tokio::sync::watch::Sender<NativeState>> =
        std::sync::OnceLock::new();
    EVENTS.get_or_init(|| tokio::sync::watch::channel(NativeState::default()).0)
}

#[cfg(target_os = "windows")]
pub fn request_open_dm(account: &str, peer: &str) {
    if account.parse::<secp256k1::XOnlyPublicKey>().is_ok()
        && peer.parse::<secp256k1::XOnlyPublicKey>().is_ok()
    {
        events().send_modify(|state| state.open = Some((account.to_string(), peer.to_string())));
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn show(notice: Notice) {
    crate::windows_notifications::show_dm_notification(
        &notice.account,
        &notice.sender,
        &notice.message,
        &notice.peer,
        notice.at,
    );
}

#[cfg(target_os = "windows")]
pub(crate) fn use_notifications(mut state: dioxus::prelude::Signal<AppState>, account: String) {
    use dioxus::prelude::*;
    use_read_notification_dismissal(state, account.clone());
    let mut pending = use_signal(|| None::<String>);
    let active_account = account.clone();
    use_hook(move || {
        crate::service_task::spawn(async move {
            let mut receiver = events().subscribe();
            loop {
                let event = receiver.borrow_and_update().clone();
                if let Some((owner, peer)) = event.open
                    && owner == active_account
                {
                    pending.set(Some(peer.clone()));
                    events().send_if_modified(|event| {
                        if event.open.as_ref() == Some(&(owner.clone(), peer.clone())) {
                            event.open = None;
                            true
                        } else {
                            false
                        }
                    });
                }
                if receiver.changed().await.is_err() {
                    break;
                }
            }
        })
    });
    use_effect(move || {
        let Some(peer) = pending() else {
            return;
        };
        if state.read().dm_standing(&peer) != DmStanding::Inbox {
            return;
        }
        if open_inbox(&mut state.write(), &peer) {
            pending.set(None);
        }
    });
}

#[cfg(target_os = "android")]
pub(crate) fn show(notice: Notice) {
    if crate::push::device::preferences().dms {
        match serde_json::to_string(&notice) {
            Ok(payload) => native::dispatch("showDmNotification", payload),
            Err(error) => tracing::warn!(%error, "Could not prepare DM notification"),
        }
    }
}

#[cfg(target_os = "android")]
pub(crate) use native::{NotificationSettings, use_notifications};

#[cfg(target_os = "android")]
mod native {
    use super::*;
    use dioxus::prelude::*;
    use jni::{
        JNIEnv,
        objects::{JObject, JString, JValue},
    };

    fn permission_changes() -> &'static tokio::sync::watch::Sender<u64> {
        static CHANGES: std::sync::OnceLock<tokio::sync::watch::Sender<u64>> =
            std::sync::OnceLock::new();
        CHANGES.get_or_init(|| tokio::sync::watch::channel(0).0)
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_dev_dioxus_main_MainActivity_onDmNotificationSettingsChanged(
        _env: JNIEnv<'_>,
        _activity: JObject<'_>,
    ) {
        permission_changes().send_modify(|revision| *revision = revision.wrapping_add(1));
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_dev_dioxus_main_MainActivity_onDmNotificationVisibility(
        _env: JNIEnv<'_>,
        _activity: JObject<'_>,
        resumed: jni::sys::jboolean,
    ) {
        events().send_modify(|state| state.resumed = resumed != 0);
        if resumed != 0 {
            crate::android::note_resume();
        } else {
            // Android may end the process any time after this without another word.
            crate::left_off::keep(false);
        }
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_dev_dioxus_main_MainActivity_onDmNotificationOpened(
        mut env: JNIEnv<'_>,
        _activity: JObject<'_>,
        account: JString<'_>,
        peer: JString<'_>,
    ) {
        let result = (|| -> Result<(String, String), jni::errors::Error> {
            Ok((
                env.get_string(&account)?.into(),
                env.get_string(&peer)?.into(),
            ))
        })();
        if env.exception_check().unwrap_or(false) {
            if let Err(error) = env.exception_clear() {
                tracing::warn!(%error, "Could not clear notification JNI exception");
            }
        }
        if let Ok((account, peer)) = result {
            if account.parse::<secp256k1::XOnlyPublicKey>().is_ok()
                && peer.parse::<secp256k1::XOnlyPublicKey>().is_ok()
            {
                events().send_modify(|state| state.open = Some((account, peer)));
            }
        }
    }

    /// A button on a notification while this account runs: the running service
    /// sends, so the reply joins its outbox like any other.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_discordia_app_DioxusDmActions_onLiveAction(
        mut env: JNIEnv<'_>,
        _receiver: JObject<'_>,
        account: JString<'_>,
        peer: JString<'_>,
        reply: JString<'_>,
    ) {
        fn read(env: &mut JNIEnv<'_>, value: &JString<'_>) -> Option<String> {
            if value.is_null() {
                return None;
            }
            env.get_string(value).map(String::from).ok()
        }
        let account = read(&mut env, &account);
        let peer = read(&mut env, &peer);
        let reply = read(&mut env, &reply);
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        if let (Some(account), Some(peer)) = (account, peer)
            && crate::protocol::is_canonical_pubkey(&account)
            && crate::protocol::is_canonical_pubkey(&peer)
        {
            events().send_modify(|state| {
                state.actions.push(NotificationAction {
                    account,
                    peer,
                    reply,
                })
            });
        }
    }

    pub(super) fn dispatch(method: &'static str, value: String) {
        crate::android::notification_command(method, value);
    }

    pub(crate) fn use_notifications(mut state: Signal<AppState>, account: String) {
        use_read_notification_dismissal(state, account.clone());
        let setup_account = account.clone();
        use_hook(move || {
            // A push may start a process with no Rust UI; Kotlin keeps these for it.
            let labels = serde_json::json!({
                "dm": crate::i18n::text("Private messages", &[]),
                "mention": crate::i18n::text("Mentions", &[]),
                "ping": crate::i18n::text("Notifications are working", &[]),
                "reply": crate::i18n::text("Reply", &[]),
                "read": crate::i18n::text("Mark as read", &[]),
            })
            .to_string();
            crate::platform::wry::prelude::dispatch(move |env, activity, _| {
                let result = (|| -> Result<(), jni::errors::Error> {
                    let account = env.new_string(setup_account)?;
                    let labels = env.new_string(labels)?;
                    env.call_method(
                        activity,
                        "setDmNotificationAccount",
                        "(Ljava/lang/String;Ljava/lang/String;)V",
                        &[JValue::Object(&account), JValue::Object(&labels)],
                    )?;
                    Ok(())
                })();
                if let Err(error) = result {
                    tracing::warn!(%error, "Could not initialize DM notifications");
                }
                if env.exception_check().unwrap_or(false) {
                    if let Err(error) = env.exception_clear() {
                        tracing::warn!(%error, "Could not clear notification exception");
                    }
                }
            });
            // Synchronous, so `push::device` starts from the platform's state, not
            // from an empty one that reads as "unregister this device".
            if let Err(error) = crate::android::request_push_token() {
                tracing::warn!(%error, "Could not read the push platform state");
            }
        });
        let mut pending = use_signal(|| None::<String>);
        let active_account = account.clone();
        let nostr = use_context::<crate::nostr::service::NostrTx>();
        use_hook(move || {
            crate::service_task::spawn(async move {
                let mut receiver = events().subscribe();
                loop {
                    let event = receiver.borrow_and_update().clone();
                    if state.peek().app_foreground != event.resumed {
                        state.write().app_foreground = event.resumed;
                    }
                    if event.actions.iter().any(|a| a.account == active_account) {
                        let mut mine = Vec::new();
                        events().send_if_modified(|event| {
                            let (ours, rest): (Vec<NotificationAction>, Vec<NotificationAction>) =
                                std::mem::take(&mut event.actions)
                                    .into_iter()
                                    .partition(|a| a.account == active_account);
                            event.actions = rest;
                            mine = ours;
                            !mine.is_empty()
                        });
                        for action in mine {
                            if let Some(send) =
                                apply_action(&mut state.write(), &action.peer, action.reply)
                            {
                                nostr.send(send);
                            }
                        }
                    }
                    if let Some((owner, peer)) = event.open {
                        if owner == active_account {
                            pending.set(Some(peer.clone()));
                            events().send_if_modified(|event| {
                                if event.open.as_ref() == Some(&(owner.clone(), peer.clone())) {
                                    event.open = None;
                                    true
                                } else {
                                    false
                                }
                            });
                        }
                    }
                    if receiver.changed().await.is_err() {
                        break;
                    }
                }
            })
        });
        use_effect(move || {
            let Some(peer) = pending() else {
                return;
            };
            if state.read().dm_standing(&peer) != DmStanding::Inbox {
                return;
            }
            if open_inbox(&mut state.write(), &peer) {
                pending.set(None);
            }
        });
        let viewing = use_memo(move || {
            let current = state.read();
            let peer = current
                .dm_in_view()
                .and_then(|channel| current.dm_of(channel))
                .map(|dm| dm.other_pubkey.clone())
                .unwrap_or_default();
            (peer, current.app_foreground)
        });
        use_effect(move || {
            let (peer, foreground) = viewing();
            if foreground && !peer.is_empty() {
                state.write().mark_dm_read(conversation_id(&peer));
            }
            dispatch("dismissDmNotification", peer);
        });
        use_drop(move || dispatch("clearDmNotificationAccount", account));
    }

    async fn notification_state(enable: Option<bool>) -> Result<String, String> {
        crate::android::on_ui(move |env, activity| {
            let value = if let Some(enable) = enable {
                env.call_method(
                    activity,
                    "enableDmNotifications",
                    "(Z)Ljava/lang/String;",
                    &[JValue::Bool(u8::from(enable))],
                )
            } else {
                env.call_method(activity, "dmNotificationState", "()Ljava/lang/String;", &[])
            }
            .and_then(|value| value.l())
            .map_err(|error| error.to_string())?;
            env.get_string(&JString::from(value))
                .map(|value| value.into())
                .map_err(|error| error.to_string())
        })
        .await
    }

    /// Optimistic: the box flips at once and flips back only if `push.json` refused.
    fn flip(
        mut preferences: Signal<crate::push::device::Preferences>,
        mut failed: Signal<bool>,
        dms: bool,
        on: bool,
    ) {
        let mut next = *preferences.peek();
        if dms {
            next.dms = on;
        } else {
            next.mentions = on;
        }
        preferences.set(next);
        failed.set(false);
        crate::service_task::spawn(async move {
            let result = if dms {
                crate::push::device::set_dms(on).await
            } else {
                crate::push::device::set_mentions(on).await
            };
            if result.is_err() {
                preferences.set(crate::push::device::preferences());
                failed.set(true);
            }
        });
    }

    #[component]
    pub(crate) fn NotificationSettings() -> Element {
        let mut status = use_signal(|| "loading".to_string());
        let mut busy = use_signal(|| false);
        let push = use_hook(crate::android::push_available);
        let preferences = use_signal(crate::push::device::preferences);
        let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
        let failed = use_signal(|| false);
        use_future(move || async move {
            status.set(
                notification_state(None)
                    .await
                    .unwrap_or_else(|_| "unavailable".into()),
            );
        });
        let enabled = status() == "enabled";
        let status_label = match status().as_str() {
            "loading" | "updating" => "Checking…",
            "pending" => "Waiting for Android notification permission…",
            "enabled" => "Enabled",
            _ => "Disabled",
        };
        let description = if push {
            "Notify about new private messages and mentions, even when Discordia is closed. Some phones delay alerts for apps in the background."
        } else {
            "Notify about new private messages while Discordia is running. Notifications may stop if Android closes the app."
        };
        rsx! {
            section { class: "mt-6 border-t border-[var(--border)] pt-4", aria_busy: busy() || status() == "loading",
                h3 { class: "font-semibold", {crate::i18n::text("Notifications", &[])} }
                p { class: "mt-2 text-sm text-[var(--text-muted)]", {crate::i18n::text(description, &[])} }
                p { role: "status", class: "mt-2 text-sm", {crate::i18n::text(status_label, &[])} }
                if status() == "blocked" {
                    p { class: "text-sm text-[var(--text-muted)]", {crate::i18n::text("Allow notifications in Android settings to receive DM alerts.", &[])} }
                }
                if status() == "unavailable" {
                    p { role: "alert", class: "text-sm", {crate::i18n::text("Notification settings could not be read. Try again.", &[])} }
                }
                button { class: "mt-3 min-h-[44px] rounded border border-[var(--border)] px-3", disabled: busy() || status() == "loading",
                    onclick: move |_| {
                        if busy() || status() == "loading" {
                            return;
                        }
                        busy.set(true);
                        status.set("updating".into());
                        crate::service_task::spawn(async move {
                            let result = async {
                                let mut changes = permission_changes().subscribe();
                                let mut current = notification_state(Some(!enabled)).await?;
                                while current == "pending" {
                                    status.set("pending".into());
                                    changes.changed().await.map_err(|error| error.to_string())?;
                                    current = notification_state(None).await?;
                                }
                                Ok::<_, String>(current)
                            };
                            let result = tokio::time::timeout(std::time::Duration::from_secs(90), result).await;
                            status.set(match result { Ok(Ok(status)) => status, _ => "unavailable".into() });
                            busy.set(false);
                        });
                    },
                    {crate::i18n::text(if busy() { "Checking…" } else if enabled { "Disable notifications" } else { "Enable notifications" }, &[])}
                }
                if enabled {
                    div { class: "mt-3 flex flex-col",
                        label { class: "flex items-center gap-2 min-h-[44px] cursor-pointer select-none",
                            input {
                                r#type: "checkbox",
                                class: "accent-[var(--accent)]",
                                checked: preferences().dms,
                                onchange: move |e| flip(preferences, failed, true, e.checked()),
                            }
                            span { class: "text-sm", {crate::i18n::text("Direct messages", &[])} }
                        }
                        label { class: "ml-6 flex items-center gap-2 min-h-[44px] cursor-pointer select-none",
                            input {
                                r#type: "checkbox",
                                class: "accent-[var(--accent)]",
                                checked: settings.read().dm_notification_text,
                                disabled: !preferences().dms,
                                onchange: move |e| {
                                    let mut next = settings.read().clone();
                                    next.dm_notification_text = e.checked();
                                    settings.set(next.clone());
                                    crate::settings::save(&next);
                                },
                            }
                            span { class: "text-sm", {crate::i18n::text("Show message text in notifications", &[])} }
                        }
                        p { class: "ml-6 text-sm text-[var(--text-muted)]", {crate::i18n::text("When off, a notification only says who wrote to you.", &[])} }
                        label { class: "flex items-center gap-2 min-h-[44px] cursor-pointer select-none",
                            input {
                                r#type: "checkbox",
                                class: "accent-[var(--accent)]",
                                checked: preferences().mentions,
                                onchange: move |e| flip(preferences, failed, false, e.checked()),
                            }
                            span { class: "text-sm", {crate::i18n::text("Mentions", &[])} }
                        }
                        if push {
                            p { class: "ml-6 text-sm text-[var(--text-muted)]", {crate::i18n::text("When someone mentions you on a server you have opened on this phone.", &[])} }
                        }
                        if failed() {
                            p { role: "alert", class: "text-sm", {crate::i18n::text("Could not save that choice. Try again.", &[])} }
                        }
                    }
                }
            }
        }
    }
}
