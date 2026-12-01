//! What Android tells the core. Each event is a JNI native of the Dioxus APK and,
//! like it, writes process state the running account reads, so it needs no `Core`
//! and never waits for one: Kotlin may call it while the core is calling Kotlin.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use super::platform::DmAlert;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CallAction {
    Mute,
    Unmute,
    Deafen,
    Undeafen,
    Hangup,
}

impl CallAction {
    /// The notification's codes, as `DioxusForegroundService` sends them.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    fn code(self) -> i32 {
        match self {
            Self::Mute => 1,
            Self::Unmute => 2,
            Self::Deafen => 3,
            Self::Undeafen => 4,
            Self::Hangup => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PushPlatform {
    pub token: String,
    pub package_name: String,
    pub enabled: bool,
}

/// A DM notification's Reply (`reply` set) or Mark as read.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DmAction {
    pub account: String,
    pub peer: String,
    pub reply: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MentionTap {
    pub account: String,
    pub origin: String,
    pub guild: String,
    pub channel: String,
    pub message: String,
}

/// A process the push may have started: no `Core`, no folders but this one (trap 40).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ColdContext {
    pub config_dir: String,
    pub language: String,
}

/// Reads the Keystore key and never creates one (trap 23): `None` when it is missing.
#[uniffi::export(with_foreign)]
pub trait ColdVault: Send + Sync {
    fn passphrase(&self) -> Option<Vec<u8>>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AlertKind {
    Dm,
    Mention,
    Ping,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MentionAlert {
    pub account: String,
    pub origin: String,
    pub guild: String,
    pub channel: String,
    pub message_id: String,
    pub author: String,
    pub author_name: String,
    pub guild_name: String,
    pub channel_name: String,
    pub text: String,
    pub silent: bool,
    pub at: i64,
}

/// `push::headless::Alert`: `dm` is set for a DM, `mention` for a mention.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PushAlert {
    pub kind: AlertKind,
    pub dm: Option<DmAlert>,
    pub mention: Option<MentionAlert>,
}

impl From<crate::push::headless::Alert> for PushAlert {
    fn from(alert: crate::push::headless::Alert) -> Self {
        use crate::push::headless::Alert;
        match alert {
            Alert::Dm {
                account,
                peer,
                sender,
                message,
                public,
                silent,
                at,
                id,
            } => Self {
                kind: AlertKind::Dm,
                dm: Some(DmAlert {
                    account,
                    peer,
                    sender,
                    message,
                    public_text: public,
                    silent,
                    at,
                    id,
                }),
                mention: None,
            },
            Alert::Mention {
                account,
                origin,
                guild,
                channel,
                message_id,
                author,
                author_name,
                guild_name,
                channel_name,
                text,
                silent,
                at,
            } => Self {
                kind: AlertKind::Mention,
                dm: None,
                mention: Some(MentionAlert {
                    account,
                    origin,
                    guild: guild.to_string(),
                    channel: channel.to_string(),
                    message_id: message_id.to_string(),
                    author,
                    author_name,
                    guild_name,
                    channel_name,
                    text,
                    silent,
                    at,
                }),
            },
            Alert::Ping => Self {
                kind: AlertKind::Ping,
                dm: None,
                mention: None,
            },
        }
    }
}

/// `onDmNotificationOpened`: the account the notification was posted for opens it.
#[uniffi::export]
pub fn on_dm_notification_opened(account: String, peer: String) {
    #[cfg(any(target_os = "android", test))]
    crate::dm_notifications::tapped(account, peer);
    #[cfg(not(any(target_os = "android", test)))]
    let _ = (account, peer);
}

/// `onMentionNotificationOpened`.
#[uniffi::export]
pub fn on_mention_notification_opened(tap: MentionTap) {
    if let Some(tap) = crate::push::tap::from_parts(
        &tap.account,
        &tap.origin,
        &tap.guild,
        &tap.channel,
        &tap.message,
    ) {
        crate::push::tap::open_mention(tap);
    }
}

/// `onDmNotificationVisibility`: false may be the last word, since Android can
/// end the process any time after a pause.
#[uniffi::export]
pub fn on_app_visibility_changed(resumed: bool) {
    #[cfg(target_os = "android")]
    crate::dm_notifications::visibility(resumed);
    #[cfg(not(target_os = "android"))]
    super::app_visibility(resumed);
}

/// `onDmNotificationSettingsChanged`.
#[uniffi::export]
pub fn on_notification_settings_changed() {
    #[cfg(any(target_os = "android", test))]
    crate::dm_notifications::settings_changed();
}

/// `onProcessEnding`, on the way to `killProcess`.
#[uniffi::export]
pub fn on_process_ending(restarting: bool) {
    #[cfg(target_os = "android")]
    crate::wakeups::process_ending(restarting);
    #[cfg(not(target_os = "android"))]
    let _ = restarting;
}

/// `DioxusForegroundService.onCallAction`: a button of the ongoing call's notification.
#[uniffi::export]
pub fn on_call_action(token: String, action: CallAction) {
    #[cfg(target_os = "android")]
    crate::call_notifications::act(token, action.code());
    #[cfg(not(target_os = "android"))]
    let _ = (token, action);
}

/// `DioxusNotifier.onPushPlatform`: only updates `device::platform()`; the
/// running account's loop acts on it.
#[uniffi::export]
pub fn on_push_platform(platform: PushPlatform) {
    crate::push::device::set_platform(crate::push::device::platform_from(
        &platform.token,
        &platform.package_name,
        platform.enabled,
    ));
}

/// `DioxusDmActions.onLiveAction`: a notification button while its account runs.
#[uniffi::export]
pub fn on_dm_action(action: DmAction) {
    #[cfg(any(target_os = "android", test))]
    crate::dm_notifications::live_action(action.account, action.peer, action.reply);
    #[cfg(not(any(target_os = "android", test)))]
    let _ = action;
}

fn cold_passphrase(vault: &dyn ColdVault) -> Result<String, String> {
    let bytes = vault
        .passphrase()
        .ok_or("The Android Keystore key is missing.")?;
    super::platform::hex_passphrase(zeroize::Zeroizing::new(bytes))
        .map(|mut secret| std::mem::take(&mut *secret))
}

/// `DioxusPushService.handlePush`: at most one alert from the files on disk
/// alone. The vault is asked only once every check that needs no key passed.
#[uniffi::export]
pub fn handle_push(
    context: ColdContext,
    data: HashMap<String, String>,
    vault: Arc<dyn ColdVault>,
) -> Option<PushAlert> {
    catch_unwind(AssertUnwindSafe(|| {
        let dir = PathBuf::from(context.config_dir);
        if !dir.is_absolute() {
            return None;
        }
        let data = serde_json::to_string(&data).ok()?;
        crate::push::headless::handle_push(
            &dir,
            &data,
            &context.language,
            crate::push::unix_now(),
            || cold_passphrase(&*vault),
            crate::push::headless::fetch_event_blocking,
        )
    }))
    .ok()
    .flatten()
    .map(PushAlert::from)
}

/// `DioxusDmActions.handleAction`: a notification button with no account
/// running, under `handle_push`'s rules. True when done.
#[uniffi::export]
pub fn handle_dm_action(config_dir: String, action: DmAction, vault: Arc<dyn ColdVault>) -> bool {
    let done = catch_unwind(AssertUnwindSafe(|| -> Result<(), String> {
        let dir = PathBuf::from(config_dir);
        if !dir.is_absolute()
            || crate::identity::active_in(&dir).as_deref() != Some(&action.account)
        {
            return Err("not this device's account".into());
        }
        let now = crate::push::unix_now();
        match action.reply {
            None => crate::push::actions::mark_read(&dir, &action.peer, now),
            Some(text) => {
                crate::push::actions::reply(&dir, &action.account, &action.peer, &text, now, || {
                    cold_passphrase(&*vault)
                })
            }
        }
    }));
    match done {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            tracing::warn!(%error, "notification action not done");
            false
        }
        Err(_) => false,
    }
}
