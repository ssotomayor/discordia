#[cfg(target_os = "android")]
use crate::dm_alerts::apply_action;
#[cfg(all(feature = "ui", any(target_os = "android", target_os = "windows")))]
use crate::dm_alerts::notification_read_marks;
#[cfg(any(target_os = "android", target_os = "windows"))]
use crate::dm_alerts::{Notice, open_inbox};
#[cfg(target_os = "android")]
use crate::nostr::service::conversation_id;
use crate::state::AppState;
#[cfg(any(target_os = "android", target_os = "windows"))]
use crate::state::DmStanding;
#[cfg(target_os = "android")]
use crate::store::Store;
#[cfg(all(target_os = "android", feature = "ui"))]
use crate::store::prelude::*;

/// The read marks no notification was told of yet, each told once.
#[cfg(any(target_os = "android", target_os = "windows", test))]
pub(crate) fn newly_read(
    marks: Vec<(String, i64)>,
    dismissed: &std::collections::HashMap<String, i64>,
) -> Vec<(String, i64)> {
    marks
        .into_iter()
        .filter(|(peer, at)| dismissed.get(peer) != Some(at))
        .collect()
}

#[cfg(any(target_os = "android", all(target_os = "windows", feature = "ui")))]
pub(crate) fn dismiss_read(account: &str, peer: &str, at: i64) {
    #[cfg(target_os = "windows")]
    crate::windows_notifications::dismiss_dm_notification(account, peer, at);
    #[cfg(target_os = "android")]
    native::dispatch(
        "dismissReadDmNotification",
        serde_json::json!({
            "account": account,
            "peer": peer,
            "at": at,
        })
        .to_string(),
    );
}

#[cfg(feature = "ui")]
#[cfg(any(target_os = "android", target_os = "windows"))]
fn use_read_notification_dismissal(state: dioxus::prelude::Signal<AppState>, account: String) {
    use dioxus::prelude::*;
    let peers = use_memo(move || notification_read_marks(&state.read()));
    let mut dismissed = use_signal(std::collections::HashMap::new);
    use_effect(move || {
        let fresh = newly_read(peers(), &dismissed.peek());
        for (peer, at) in fresh {
            dismiss_read(&account, &peer, at);
            dismissed.write().insert(peer, at);
        }
    });
}

/// A notification's Reply or Mark as read, for the account it was posted for.
#[cfg(any(target_os = "android", test))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NotificationAction {
    account: String,
    peer: String,
    reply: Option<String>,
}

#[cfg(any(target_os = "android", target_os = "windows", test))]
#[derive(Clone, Default)]
pub(crate) struct NativeState {
    #[cfg(any(target_os = "android", test))]
    resumed: bool,
    open: Option<(String, String)>,
    #[cfg(any(target_os = "android", test))]
    actions: Vec<NotificationAction>,
}

#[cfg(any(target_os = "android", target_os = "windows", test))]
pub(crate) fn events() -> &'static tokio::sync::watch::Sender<NativeState> {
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

#[cfg(feature = "ui")]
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

#[cfg(feature = "ui")]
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

/// The "Direct messages" choice in the notification settings holds on both
/// paths: the push filter reads it from `push.json`, and so does this.
#[cfg(target_os = "android")]
pub(crate) fn show(notice: Notice) {
    if crate::push::device::preferences().dms {
        match serde_json::to_string(&notice) {
            Ok(payload) => native::dispatch("showDmNotification", payload),
            Err(error) => tracing::warn!(%error, "Could not prepare DM notification"),
        }
    }
}

#[cfg(any(target_os = "android", test))]
pub(crate) fn permission_changes() -> &'static tokio::sync::watch::Sender<u64> {
    static CHANGES: std::sync::OnceLock<tokio::sync::watch::Sender<u64>> =
        std::sync::OnceLock::new();
    CHANGES.get_or_init(|| tokio::sync::watch::channel(0).0)
}

/// Android's notification permission or settings may have changed.
#[cfg(any(target_os = "android", test))]
pub(crate) fn settings_changed() {
    permission_changes().send_modify(|revision| *revision = revision.wrapping_add(1));
}

/// The app came to the foreground or left it.
#[cfg(target_os = "android")]
pub(crate) fn visibility(resumed: bool) {
    events().send_modify(|state| state.resumed = resumed);
    if resumed {
        crate::android::note_resume();
    } else {
        // Android may end the process any time after this without another word.
        crate::left_off::keep(false);
    }
}

/// A DM notification was tapped: its account opens the conversation.
#[cfg(any(target_os = "android", test))]
pub(crate) fn tapped(account: String, peer: String) {
    if account.parse::<secp256k1::XOnlyPublicKey>().is_ok()
        && peer.parse::<secp256k1::XOnlyPublicKey>().is_ok()
    {
        events().send_modify(|state| state.open = Some((account, peer)));
    }
}

/// A button on a notification while this account runs: the running service
/// sends, so the reply joins its outbox like any other.
#[cfg(any(target_os = "android", test))]
pub(crate) fn live_action(account: String, peer: String, reply: Option<String>) {
    if crate::protocol::is_canonical_pubkey(&account) && crate::protocol::is_canonical_pubkey(&peer)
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

/// One look at what Android said, for `account`: the foreground flag, its
/// notification buttons, and a tap. Returns the tapped peer to open.
#[cfg(target_os = "android")]
pub(crate) fn take_events(
    mut state: Store<AppState>,
    account: &str,
    event: NativeState,
    nostr: &crate::nostr::service::NostrTx,
) -> Option<String> {
    if state.peek().app_foreground != event.resumed {
        state.write().app_foreground = event.resumed;
    }
    if event.actions.iter().any(|a| a.account == account) {
        let mut mine = Vec::new();
        events().send_if_modified(|event| {
            let (ours, rest): (Vec<NotificationAction>, Vec<NotificationAction>) =
                std::mem::take(&mut event.actions)
                    .into_iter()
                    .partition(|a| a.account == account);
            event.actions = rest;
            mine = ours;
            !mine.is_empty()
        });
        for action in mine {
            if let Some(send) = apply_action(&mut state.write(), &action.peer, action.reply) {
                nostr.send(send);
            }
        }
    }
    let (owner, peer) = event.open?;
    if owner != account {
        return None;
    }
    events().send_if_modified(|event| {
        if event.open.as_ref() == Some(&(owner.clone(), peer.clone())) {
            event.open = None;
            true
        } else {
            false
        }
    });
    Some(peer)
}

/// Opens a tapped conversation once it is in the inbox; false while it is not.
#[cfg(target_os = "android")]
pub(crate) fn open_tapped(mut state: Store<AppState>, peer: &str) -> bool {
    if state.read().dm_standing(peer) != DmStanding::Inbox {
        return false;
    }
    open_inbox(&mut state.write(), peer)
}

/// The DM on screen, and whether the screen is.
#[cfg(any(target_os = "android", test))]
pub(crate) fn viewing(current: &AppState) -> (String, bool) {
    let peer = current
        .dm_in_view()
        .and_then(|channel| current.dm_of(channel))
        .map(|dm| dm.other_pubkey.clone())
        .unwrap_or_default();
    (peer, current.app_foreground)
}

/// Viewing a DM reads it, and takes its notification away.
#[cfg(target_os = "android")]
pub(crate) fn view(mut state: Store<AppState>, (peer, foreground): (String, bool)) {
    if foreground && !peer.is_empty() {
        state.write().mark_dm_read(conversation_id(&peer));
    }
    native::dispatch("dismissDmNotification", peer);
}

/// Tells Android whose notifications these are, before anything is shown.
#[cfg(target_os = "android")]
pub(crate) fn begin(account: String) {
    // A push may start a process with no Rust UI; Kotlin keeps these for it.
    let labels = serde_json::json!({
        "dm": crate::i18n::text("Private messages", &[]),
        "mention": crate::i18n::text("Mentions", &[]),
        "ping": crate::i18n::text("Notifications are working", &[]),
        "reply": crate::i18n::text("Reply", &[]),
        "read": crate::i18n::text("Mark as read", &[]),
    })
    .to_string();
    crate::android::set_notification_account(account, labels);
    // Synchronous, so `push::device` starts from the platform's state, not
    // from an empty one that reads as "unregister this device".
    if let Err(error) = crate::android::request_push_token() {
        tracing::warn!(%error, "Could not read the push platform state");
    }
}

#[cfg(target_os = "android")]
pub(crate) fn end(account: String) {
    native::dispatch("clearDmNotificationAccount", account);
}

#[cfg(all(target_os = "android", feature = "ui"))]
pub(crate) use native::{NotificationSettings, use_notifications};

#[cfg(target_os = "android")]
mod native {
    use super::*;
    #[cfg(feature = "ui")]
    use dioxus::prelude::*;
    #[cfg(feature = "ui")]
    use jni::{
        JNIEnv,
        objects::{JObject, JString, JValue},
    };

    #[cfg(feature = "ui")]
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_dev_dioxus_main_MainActivity_onDmNotificationSettingsChanged(
        _env: JNIEnv<'_>,
        _activity: JObject<'_>,
    ) {
        settings_changed();
    }

    #[cfg(feature = "ui")]
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_dev_dioxus_main_MainActivity_onDmNotificationVisibility(
        _env: JNIEnv<'_>,
        _activity: JObject<'_>,
        resumed: jni::sys::jboolean,
    ) {
        visibility(resumed != 0);
    }

    #[cfg(feature = "ui")]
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
            tapped(account, peer);
        }
    }

    #[cfg(feature = "ui")]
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
        if let (Some(account), Some(peer)) = (account, peer) {
            live_action(account, peer, reply);
        }
    }

    pub(super) fn dispatch(method: &'static str, value: String) {
        crate::android::notification_command(method, value);
    }

    #[cfg(feature = "ui")]
    pub(crate) fn use_notifications(state: Signal<AppState>, account: String) {
        use_read_notification_dismissal(state, account.clone());
        let setup_account = account.clone();
        use_hook(move || begin(setup_account));
        let mut pending = use_signal(|| None::<String>);
        let active_account = account.clone();
        let nostr = use_context::<crate::nostr::service::NostrTx>();
        use_hook(move || {
            crate::service_task::spawn(async move {
                let mut receiver = events().subscribe();
                loop {
                    let event = receiver.borrow_and_update().clone();
                    if let Some(peer) = take_events(state, &active_account, event, &nostr) {
                        pending.set(Some(peer));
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
            if open_tapped(state, &peer) {
                pending.set(None);
            }
        });
        let viewing = use_memo(move || viewing(&state.read()));
        use_effect(move || view(state, viewing()));
        use_drop(move || end(account));
    }

    #[cfg(feature = "ui")]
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

    #[cfg(feature = "ui")]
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

    #[cfg(feature = "ui")]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_mark_is_told_once_per_time() {
        let dismissed = [("a".to_string(), 5)].into_iter().collect();
        let marks = vec![("a".to_string(), 5), ("b".to_string(), 7)];
        assert_eq!(newly_read(marks, &dismissed), [("b".to_string(), 7)]);
        let later = vec![("a".to_string(), 6)];
        assert_eq!(newly_read(later, &dismissed), [("a".to_string(), 6)]);
    }

    #[test]
    fn only_real_keys_reach_the_running_account() {
        let (account, peer) = ("a".repeat(64), "b".repeat(64));
        let valid =
            crate::nostr::event::xonly_hex(&secp256k1::SecretKey::from_slice(&[3; 32]).unwrap());
        tapped("nope".into(), valid.clone());
        assert!(events().borrow().open.is_none());
        tapped(valid.clone(), valid.clone());
        assert_eq!(events().borrow().open, Some((valid.clone(), valid)));
        events().send_modify(|state| state.open = None);

        live_action("NOT HEX".into(), peer.clone(), None);
        assert!(events().borrow().actions.is_empty());
        live_action(account.clone(), peer.clone(), Some("hi".into()));
        let action = events().borrow().actions[0].clone();
        assert_eq!(
            (action.account, action.peer, action.reply),
            (account, peer, Some("hi".to_string()))
        );
        events().send_modify(|state| state.actions.clear());
        assert!(!events().borrow().resumed);

        let before = *permission_changes().borrow();
        settings_changed();
        assert_eq!(*permission_changes().borrow(), before.wrapping_add(1));
    }

    #[test]
    fn what_is_viewed_is_the_dm_on_screen_and_whether_the_app_is() {
        let mut state = AppState::empty();
        state.app_foreground = false;
        assert_eq!(viewing(&state), (String::new(), false));
        let peer = "c".repeat(64);
        state.choose_dm(&peer, Some(crate::state::DmChoice::Accepted));
        let channel = crate::nostr::service::conversation_id(&peer);
        state.dms.push(crate::state::DmInfo {
            channel_id: channel,
            other_pubkey: peer.clone(),
        });
        state.dm_mode = true;
        state.dm_pane_open = true;
        state.selected_channel = Some(channel);
        state.app_foreground = true;
        assert_eq!(viewing(&state), (peer, true));
    }
}
