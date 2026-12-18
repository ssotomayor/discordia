//! The UniFFI surface for a native front end (#566). Every call is posted to the
//! one core thread and answered from there (trap 44): no `Store` is touched elsewhere.

mod account_card;
mod agents;
mod apps;
mod bookmarks;
mod calls;
mod camera_preview;
#[cfg(target_os = "android")]
mod capture;
mod chat_tools;
mod diagnostics;
mod direct_transfer;
mod discord_import;
mod dms;
mod events;
mod guild_settings;
mod home;
mod hub;
mod invites;
mod jump;
mod media;
mod mic;
mod os_events;
mod platform;
mod polls;
mod profile;
mod profile_editor;
mod project;
mod server_settings;
mod settings;
mod social;
mod soundboard;
mod streams;
#[cfg(target_os = "android")]
mod surface;
#[cfg(test)]
mod tests;
mod updates;
pub mod video;
mod workspace;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::Future;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};

use crate::headless::account::{Account, Config};
use crate::headless::session::{Request, Session as Live, Then};
use crate::identity::Identity as Key;
use crate::protocol::{ClientMessage, Id};
use crate::session_effects::Fallback;
use crate::settings::ClientSettings;
use crate::state::{AppState, GatewayTx, ServerSession, SessionMode};
use crate::store::Store;
pub use account_card::*;
pub use agents::*;
pub use apps::*;
pub use bookmarks::*;
pub use camera_preview::*;
pub use chat_tools::*;
pub use diagnostics::*;
pub use discord_import::*;
pub use events::*;
pub use guild_settings::*;
pub use home::*;
pub use hub::*;
pub use invites::*;
pub use jump::*;
pub use mic::*;
pub use os_events::*;
pub use platform::*;
pub use polls::*;
pub use profile::*;
pub use profile_editor::*;
pub use project::*;
pub use server_settings::*;
pub use settings::*;
pub use social::*;
pub use soundboard::*;
pub use streams::*;
pub use updates::*;

/// A burst of writes inside one frame is one `changed()`.
const QUIET: Duration = Duration::from_millis(16);
const MEDIA_PATIENCE: Duration = Duration::from_secs(20);

const ONE_CORE: &str = "Another core is running in this process.";
const STOPPED: &str = "The core has stopped.";
const NO_ACCOUNT: &str = "No account is signed in.";
const NO_SESSION: &str = "Not connected to a server.";
const NO_DRAFT: &str = "That key is no longer waiting to be saved.";
const NAME_MISSING: &str = "Give it a name.";
const UNKNOWN_SERVER: &str = "That server is not in your list.";
const NOT_HERE: &str = "That message is no longer here.";
const BAD_ID: &str = "That id is not valid.";
const NO_SOUND: &str = "That sound is not in this voice channel's guild.";

#[cfg(test)]
static TASKS_AT_STOP: Mutex<Option<usize>> = Mutex::new(None);

/// Folders and language are the process's (`identity::set_process_dirs`, `i18n`).
static ALIVE: AtomicBool = AtomicBool::new(false);

/// What a raw JNI entry reaches the core through, since a `Surface` cannot cross UniFFI.
#[cfg(target_os = "android")]
static RUNNING: Mutex<std::sync::Weak<Core>> = Mutex::new(std::sync::Weak::new());

#[cfg(target_os = "android")]
fn running() -> Option<Arc<Core>> {
    locked(&RUNNING).upgrade()
}

#[derive(Debug, uniffi::Error)]
pub enum CoreError {
    /// The client's English message; the front end translates it as the UI does (`i18n::message`).
    Failed { detail: String },
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Failed { detail } => f.write_str(detail),
        }
    }
}

impl std::error::Error for CoreError {}

impl From<String> for CoreError {
    fn from(detail: String) -> Self {
        Self::Failed { detail }
    }
}

impl From<&str> for CoreError {
    fn from(detail: &str) -> Self {
        Self::Failed {
            detail: detail.to_string(),
        }
    }
}

type Answer<T> = Result<T, CoreError>;

impl From<uniffi::UnexpectedUniFFICallbackError> for CoreError {
    fn from(error: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Failed {
            detail: error.reason,
        }
    }
}

#[uniffi::export(with_foreign)]
pub trait Listener: Send + Sync {
    /// State changed; re-pull what is on screen. Called on the core thread, a
    /// burst coalesced into one call: the front end hops threads itself.
    fn changed(&self);
}

type Job = Box<dyn FnOnce(Rc<Inner>) + Send>;

#[derive(uniffi::Object)]
pub struct Core {
    jobs: Mutex<Option<mpsc::UnboundedSender<Job>>>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn id(raw: &str) -> Answer<Id> {
    raw.parse().map_err(|_| BAD_ID.into())
}

#[uniffi::export]
impl Core {
    /// One per process: the folders and the language it sets are the process's.
    #[uniffi::constructor]
    pub fn new(platform: Arc<dyn Platform>, listener: Arc<dyn Listener>) -> Answer<Arc<Self>> {
        if ALIVE.swap(true, Ordering::SeqCst) {
            return Err(ONE_CORE.into());
        }
        let dirs = crate::identity::Dirs {
            config: platform.config_dir().into(),
            cache: platform.cache_dir().into(),
        };
        #[cfg(target_os = "android")]
        {
            crate::android::remember_dirs(dirs.config.clone(), dirs.cache.clone());
            crate::android::set_host(Some(Arc::new(platform::Host(platform.clone()))));
            platform::register_ports();
        }
        crate::identity::set_process_dirs(Some(dirs));
        crate::i18n::set_system_language(platform.system_language());
        #[cfg(target_os = "android")]
        {
            static LOGGING: std::sync::Once = std::sync::Once::new();
            LOGGING.call_once(crate::init_logging);
        }
        let (jobs, mut queue) = mpsc::unbounded_channel::<Job>();
        let thread = std::thread::Builder::new()
            .name("gromi-core".into())
            .spawn(move || {
                #[cfg(test)]
                crate::identity::see_process_dirs();
                // Multi-thread, as under Dioxus desktop: services `tokio::spawn` onto its workers.
                let mut runtime = tokio::runtime::Builder::new_multi_thread();
                #[cfg(all(target_os = "android", not(test)))]
                {
                    crate::android::attach_worker();
                    runtime.on_thread_start(crate::android::attach_worker);
                }
                #[cfg(test)]
                runtime.on_thread_start(crate::identity::see_process_dirs);
                let runtime = match runtime.enable_all().build() {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        tracing::error!(%error, "core runtime did not start");
                        return;
                    }
                };
                tokio::task::LocalSet::new().block_on(&runtime, async move {
                    let inner = Rc::new(Inner::new(listener));
                    while let Some(job) = queue.recv().await {
                        job(inner.clone());
                    }
                    inner.stop().await;
                    #[cfg(test)]
                    {
                        *locked(&TASKS_AT_STOP) = Some(crate::service_task::running());
                    }
                });
            });
        let thread = match thread {
            Ok(thread) => thread,
            Err(error) => {
                release();
                return Err(format!("core thread: {error}").into());
            }
        };
        let core = Arc::new(Self {
            jobs: Mutex::new(Some(jobs)),
            thread: Mutex::new(Some(thread)),
        });
        #[cfg(target_os = "android")]
        {
            *locked(&RUNNING) = Arc::downgrade(&core);
        }
        Ok(core)
    }

    /// Leaves the session, stops the account and joins the core thread.
    /// Blocks until that is done: call it off the UI thread.
    pub fn shutdown(&self) {
        drop(locked(&self.jobs).take());
        let thread = locked(&self.thread).take();
        if let Some(thread) = thread {
            let _ = thread.join();
            release();
        }
    }

    /// Android's default network changed: every socket looks again (`onNetworkChanged`).
    pub fn on_network_changed(&self) {
        crate::wakeups::network_changed();
    }

    /// The app came to the foreground or left it; a resume wakes the sockets that slept.
    pub fn on_app_visibility(&self, resumed: bool) {
        on_app_visibility_changed(resumed);
    }

    pub async fn found_identities(&self) -> Answer<Vec<FoundIdentity>> {
        self.run(|_| async move {
            Ok(crate::identity::detected()
                .iter()
                .map(project::found_identity)
                .collect())
        })
        .await
    }

    /// The signed-in key; before sign-in, the one this device last used.
    pub async fn active_identity(&self) -> Answer<Option<Identity>> {
        self.run(|inner| async move {
            if let Some(account) = inner.account.borrow().as_ref() {
                let state = account.state();
                let s = state.read();
                return Ok(Some(project::identity(account.identity(), Some(&s))));
            }
            Ok(Key::load()?
                .as_ref()
                .map(|key| project::identity(key, None)))
        })
        .await
    }

    pub async fn signed_in_identity(&self) -> Answer<Option<Identity>> {
        self.run(|inner| async move {
            Ok(inner.account.borrow().as_ref().map(|account| {
                let state = account.state();
                let snapshot = state.read();
                project::identity(account.identity(), Some(&snapshot))
            }))
        })
        .await
    }

    pub async fn draft_identity(&self) -> Answer<IdentityDraft> {
        self.run(|inner| async move {
            let key = crate::identity_flow::draft()?;
            let draft = project::draft(&key);
            inner.drafts.borrow_mut().insert(key.pubkey.clone(), key);
            Ok(draft)
        })
        .await
    }

    pub async fn confirm_identity(&self, draft: IdentityDraft, display_name: String) -> Answer<()> {
        self.run(move |inner| async move {
            let name = crate::identity_flow::chosen_name(&display_name).ok_or(NAME_MISSING)?;
            let key = inner
                .drafts
                .borrow_mut()
                .remove(&draft.pubkey)
                .ok_or(NO_DRAFT)?;
            let key = crate::identity_flow::confirm(key, name)?;
            inner.sign_in(key).await;
            Ok(())
        })
        .await
    }

    pub async fn restore_from_phrase(&self, phrase: String, display_name: String) -> Answer<()> {
        self.run(move |inner| async move {
            crate::identity_flow::chosen_name(&display_name).ok_or(NAME_MISSING)?;
            let key = crate::identity_flow::restore_from_phrase(&phrase, &display_name)?;
            inner.sign_in(key).await;
            Ok(())
        })
        .await
    }

    pub async fn import_private_key(&self, key: String, display_name: String) -> Answer<()> {
        self.run(move |inner| async move {
            crate::identity_flow::chosen_name(&display_name).ok_or(NAME_MISSING)?;
            let key = crate::identity_flow::import_private_key(&key, &display_name)?;
            inner.sign_in(key).await;
            Ok(())
        })
        .await
    }

    pub async fn sign_in(&self, pubkey: String) -> Answer<()> {
        self.run(move |inner| async move {
            let key = Key::sign_in(&pubkey)?;
            inner.sign_in(key).await;
            Ok(())
        })
        .await
    }

    pub async fn sign_out(&self) -> Answer<()> {
        self.run(|inner| async move {
            inner.sign_out().await;
            Ok(())
        })
        .await
    }

    /// Takes the key off this device; signs it out first when it is the one signed in.
    pub async fn forget(&self, pubkey: String) -> Answer<()> {
        self.run(move |inner| async move {
            let signed_in = inner
                .account
                .borrow()
                .as_ref()
                .is_some_and(|a| a.identity().pubkey == pubkey);
            if signed_in {
                inner.sign_out().await;
            }
            crate::identity::forget(&pubkey)?;
            inner.listener.changed();
            Ok(())
        })
        .await
    }

    pub async fn language(&self) -> Answer<String> {
        self.run(|inner| async move {
            let language = match inner.account.borrow().as_ref() {
                Some(account) => account.settings().peek().language,
                None => crate::settings::load_or_default().language,
            };
            Ok(language.value().to_string())
        })
        .await
    }

    /// `system`, or a tag the language selector offers (`en`, `es`, `pt-BR`, `zh-CN`, `ja`).
    pub async fn set_language(&self, code: String) -> Answer<()> {
        self.run(move |inner| async move {
            let language = crate::i18n::Language::from_value(&code);
            let settings = inner.account.borrow().as_ref().map(Account::settings);
            match settings {
                Some(settings) => crate::i18n::choose(settings, language),
                None => {
                    let (settings, _owner) = Store::new(crate::settings::load_or_default());
                    crate::i18n::choose(settings, language);
                    crate::i18n::set_current(language);
                }
            }
            inner.listener.changed();
            Ok(())
        })
        .await
    }

    pub async fn relays(&self) -> Answer<RelayCount> {
        let none = RelayCount {
            up: 0,
            total: 0,
            links: Vec::new(),
        };
        self.read(none, |s, settings| {
            project::relays(s, &crate::nostr::dm_relays(settings))
        })
        .await
    }

    /// The toast the desktop shows (`AppState::error_toast`), until `dismiss_error`.
    pub async fn error(&self) -> Answer<Option<String>> {
        self.read(None, |s, _| s.error_toast.clone()).await
    }

    pub async fn dismiss_error(&self) -> Answer<()> {
        self.run(|inner| async move {
            let mut state = inner.state()?;
            if state.peek().error_toast.is_some() {
                state.write().error_toast = None;
            }
            Ok(())
        })
        .await
    }

    pub async fn known_servers(&self) -> Answer<Vec<KnownServer>> {
        self.run(|_| async move {
            Ok(crate::known_servers::load()
                .iter()
                .map(project::known_server)
                .collect())
        })
        .await
    }

    /// Non-null from a connect until the session is left.
    pub async fn session(&self) -> Answer<Option<Session>> {
        self.run(|inner| async move {
            let mode = inner
                .session
                .borrow()
                .as_ref()
                .map(|live| live.params().mode.clone());
            let (Some(mode), Ok(state)) = (mode, inner.state()) else {
                return Ok(None);
            };
            let known = crate::known_servers::load();
            Ok(Some(project::session(&state.read(), &mode, &known)))
        })
        .await
    }

    pub async fn connection(&self) -> Answer<ConnectionStatus> {
        self.read(ConnectionStatus::Disconnected, |s, _| project::status(s))
            .await
    }

    /// A saved server by `KnownServer::key`; from inside a session, as the server rail switches.
    pub async fn connect(&self, server_key: String) -> Answer<()> {
        self.run(move |inner| async move {
            let server = crate::known_servers::load()
                .into_iter()
                .find(|s| s.key() == server_key)
                .ok_or(UNKNOWN_SERVER)?;
            inner.switch(server, None, None).await
        })
        .await
    }

    pub async fn connect_address(&self, address: String) -> Answer<()> {
        self.run(move |inner| async move {
            let mode = crate::session_effects::remote_mode(&address);
            inner.connect_from_home(mode).await
        })
        .await
    }

    pub async fn disconnect(&self) -> Answer<()> {
        self.run(|inner| async move {
            inner.go_home(String::new()).await;
            Ok(())
        })
        .await
    }

    /// In rail order: the saved order, then the ones I own.
    pub async fn guilds(&self) -> Answer<Vec<Guild>> {
        self.read(Vec::new(), |s, settings| {
            project::guilds(s, &settings.guild_order, chrono::Utc::now())
        })
        .await
    }

    pub async fn channels(&self, guild_id: String) -> Answer<Vec<Channel>> {
        let guild = id(&guild_id)?;
        self.read(Vec::new(), move |s, _| project::channels(s, guild))
            .await
    }

    /// Any guild's, in the member list's order.
    pub async fn members(&self, guild_id: String) -> Answer<Vec<Member>> {
        let guild = id(&guild_id)?;
        self.read(Vec::new(), move |s, _| project::members(s, guild))
            .await
    }

    pub async fn selection(&self) -> Answer<Selection> {
        let none = Selection {
            dm_mode: false,
            guild_id: None,
            channel_id: None,
        };
        self.read(none, |s, _| project::selection(s)).await
    }

    pub async fn chat_window(&self, channel_id: String) -> Answer<ChatWindow> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            let account = inner.account()?;
            let me = account.identity().pubkey.clone();
            let (state, settings) = (account.state(), account.settings());
            let saved = account.bookmarks().state;
            let cx = project::RowContext {
                bookmarks: Some(&saved.read()),
            };
            Ok(project::chat_window(
                &state.read(),
                &settings.read(),
                channel,
                Some(&me),
                &cx,
            ))
        })
        .await
    }

    /// Picks the guild and opens its default channel, which it returns.
    pub async fn select_guild(&self, guild_id: String) -> Answer<Option<String>> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let (mut state, gateway) = (inner.state()?, inner.gateway()?);
            let target = crate::channel_selection::pick_guild(&mut state.write(), guild);
            // The channel list's live-event badge asks for the guild's events.
            crate::guild_events::request(state, &gateway, guild);
            if let Some(channel) = target {
                crate::channel_selection::open_text_channel(&mut state, &gateway, channel);
            }
            Ok(target.map(|c| c.to_string()))
        })
        .await
    }

    pub async fn select_channel(&self, channel_id: String) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            let (mut state, gateway) = (inner.state()?, inner.gateway_or_home());
            if state.peek().dm_of(channel).is_some() {
                crate::channel_selection::open_dm(&mut state, channel);
            } else {
                crate::channel_selection::open_text_channel(&mut state, &gateway, channel);
            }
            Ok(())
        })
        .await
    }

    pub async fn load_older(&self, channel_id: String) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            let state = inner.state()?;
            if state.peek().dm_of(channel).is_some() {
                inner
                    .account()?
                    .nostr()
                    .send(crate::nostr::service::NostrCmd::LoadEarlier {
                        channel_id: channel,
                    });
                return Ok(());
            }
            let gateway = inner.gateway()?;
            let page = {
                let s = state.peek();
                let held = s
                    .messages
                    .get(&channel)
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                held.first()
                    .filter(|_| crate::chat_view::has_older_page(false, held.len()))
                    .map(|oldest| crate::chat_view::older_page(channel, oldest))
            };
            if let Some(page) = page {
                gateway.send(page);
            }
            Ok(())
        })
        .await
    }

    pub async fn send_message(
        &self,
        channel_id: String,
        text: String,
        reply_to: Option<String>,
    ) -> Answer<()> {
        let channel = id(&channel_id)?;
        let reply_to = reply_to.as_deref().map(id).transpose()?;
        self.run(move |inner| async move {
            let content = text.trim().to_string();
            if content.is_empty() {
                return Ok(());
            }
            let peer = inner
                .state()?
                .peek()
                .dm_of(channel)
                .map(|d| d.other_pubkey.clone());
            if let Some(peer) = peer {
                return inner.send_dm(channel, peer, content, reply_to);
            }
            let (state, gateway) = (inner.state()?, inner.gateway()?);
            if !crate::chat_view::server_takes_messages(&state.peek()) {
                return Err(crate::chat_view::RECONNECTING.into());
            }
            gateway.send(crate::chat_view::text_message(channel, content, reply_to));
            Ok(())
        })
        .await
    }

    pub async fn edit_message(&self, message_id: String, text: String) -> Answer<()> {
        let message = id(&message_id)?;
        self.run(move |inner| async move {
            let (channel, (original, has_media)) = inner.held(message, |m| {
                (
                    m.content.clone(),
                    m.image.is_some() || m.attachment.is_some(),
                )
            })?;
            let mut state = inner.state()?;
            let has_media = has_media || state.peek().dm_images.contains_key(&message);
            let Some(text) = crate::chat_view::edited_text(&original, &text, has_media) else {
                return Ok(());
            };
            if crate::chat_view::guild_of(&state.peek(), channel).is_some() {
                let gateway = inner.gateway()?;
                let edit =
                    crate::chat_view::edit_in_guild(&mut state.write(), channel, message, text);
                gateway.send(edit);
            } else {
                let edit = crate::compose::dm_edit(&state.read(), channel, message, text);
                inner.account()?.nostr().send(edit);
            }
            Ok(())
        })
        .await
    }

    pub async fn delete_message(&self, message_id: String) -> Answer<()> {
        let message = id(&message_id)?;
        self.run(move |inner| async move {
            let (channel, ()) = inner.held(message, |_| ())?;
            let state = inner.state()?;
            if crate::chat_view::guild_of(&state.peek(), channel).is_some() {
                inner.gateway()?.send(ClientMessage::DeleteMessage {
                    channel_id: channel,
                    message_id: message,
                });
            } else {
                inner
                    .account()?
                    .nostr()
                    .send(crate::nostr::service::NostrCmd::Delete {
                        channel_id: channel,
                        message_id: message,
                    });
            }
            Ok(())
        })
        .await
    }

    pub async fn react(&self, message_id: String, emoji: String) -> Answer<()> {
        let message = id(&message_id)?;
        self.run(move |inner| async move {
            let (channel, ()) = inner.held(message, |_| ())?;
            let account = inner.account()?;
            if account.state().peek().dm_of(channel).is_some() {
                account.owned(|| {
                    crate::compose::react_in_dm(
                        account.state(),
                        account.settings(),
                        account.nostr().clone(),
                        Some(account.identity().secret_key()),
                        channel,
                        message,
                        emoji,
                    )
                });
                return Ok(());
            }
            let gateway = inner.gateway()?;
            gateway.send(ClientMessage::React {
                channel_id: channel,
                message_id: message,
                emoji,
            });
            Ok(())
        })
        .await
    }

    pub async fn pin(&self, message_id: String, on: bool) -> Answer<()> {
        let message = id(&message_id)?;
        self.run(move |inner| async move {
            let (channel, ()) = inner.held(message, |_| ())?;
            let Some(gateway) = inner.guild_gateway(channel)? else {
                return Ok(());
            };
            gateway.send(ClientMessage::PinMessage {
                channel_id: channel,
                message_id: message,
                pinned: on,
            });
            Ok(())
        })
        .await
    }

    /// At most one mark every two seconds per channel, however often it is called.
    pub async fn set_typing(&self, channel_id: String) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            let Some(gateway) = inner.guild_gateway(channel)? else {
                return Ok(());
            };
            let now = std::time::Instant::now();
            let last = inner.typing.borrow().get(&channel).copied();
            if crate::chat_view::typing_due(&inner.state()?.peek(), channel, last, now) {
                inner.typing.borrow_mut().insert(channel, now);
                gateway.send(ClientMessage::Typing {
                    channel_id: channel,
                });
            }
            Ok(())
        })
        .await
    }

    pub async fn mark_read(&self, channel_id: String) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            let mut state = inner.state()?;
            if state.peek().dm_of(channel).is_some() {
                state.write().mark_dm_read(channel);
            } else {
                state.write().mark_channel_read(channel);
            }
            Ok(())
        })
        .await
    }

    pub async fn voice(&self) -> Answer<Voice> {
        self.read(project::voice(&AppState::empty()), |s, _| project::voice(s))
            .await
    }

    pub async fn voice_occupants(&self, channel_id: String) -> Answer<Vec<VoiceOccupant>> {
        let channel = id(&channel_id)?;
        self.read(Vec::new(), move |s, _| {
            project::voice_occupants(s, channel, std::time::Instant::now())
        })
        .await
    }

    pub async fn join_voice(&self, channel_id: String) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            let (mut state, gateway) = (inner.state()?, inner.gateway()?);
            // The front end shows the refusal itself; nothing here reads the notice.
            crate::voice_controls::join(state, &gateway, channel).map_err(|needs| {
                state.write().locked_channel = None;
                CoreError::from(needs.lines().join("\n"))
            })
        })
        .await
    }

    pub async fn leave_voice(&self) -> Answer<()> {
        self.run(|inner| async move {
            let (gateway, voice) = inner.route()?;
            crate::voice_controls::leave(&gateway, &voice);
            Ok(())
        })
        .await
    }

    pub async fn set_muted(&self, muted: bool) -> Answer<()> {
        self.mute(crate::state::MuteChange::SetMuted(muted)).await
    }

    pub async fn set_deafened(&self, deafened: bool) -> Answer<()> {
        self.mute(crate::state::MuteChange::SetDeafened(deafened))
            .await
    }

    /// 0 to 200 percent, for this device only.
    pub async fn set_user_volume(&self, pubkey: String, pct: u32) -> Answer<()> {
        let pct = pct.min(200);
        self.run(move |inner| async move {
            let mut state = inner.state()?;
            match inner.route() {
                Ok((_, voice)) => {
                    crate::voice_controls::set_user_volume(state, &voice, &pubkey, pct)
                }
                // A DM call's audio reads the volumes itself, as its panel's slider relies on.
                Err(_) => {
                    state.write().user_volumes.insert(pubkey, pct);
                }
            }
            Ok(())
        })
        .await
    }

    /// A sound of the guild whose voice channel I am in, as the soundboard plays it.
    pub async fn play_sound(&self, sound_id: String) -> Answer<()> {
        let sound_id = id(&sound_id)?;
        self.run(move |inner| async move {
            let mut state = inner.state()?;
            let (gateway, voice) = inner.route()?;
            let sound = {
                let s = state.peek();
                if let Some(why) = crate::voice_controls::sound_blocked(&s) {
                    return Err(why.into());
                }
                s.voice_guild()
                    .and_then(|guild| s.sounds_of(guild).iter().find(|x| x.id == sound_id))
                    .cloned()
                    .ok_or(NO_SOUND)?
            };
            if crate::voice_controls::cooling(inner.last_sound.get()) {
                return Ok(());
            }
            if crate::voice_controls::blob_of(&state.peek(), &sound).is_none() {
                crate::net::resolve_media(&mut state.write(), &gateway.0);
                return Err("Loading…".into());
            }
            inner.last_sound.set(Some(std::time::Instant::now()));
            crate::voice_controls::play(state, gateway, voice, sound);
            Ok(())
        })
        .await
    }

    pub async fn dm_call(&self) -> Answer<Option<DmCall>> {
        self.run(|inner| async move {
            let Ok(state) = inner.state() else {
                return Ok(None);
            };
            let s = state.read();
            Ok(project::dm_call(&s, inner.call_since.get()))
        })
        .await
    }

    pub async fn start_call(&self, peer: String) -> Answer<()> {
        self.call(crate::features::dm_call_actor::Action::Start(peer))
            .await
    }

    pub async fn accept_call(&self) -> Answer<()> {
        self.call(crate::features::dm_call_actor::Action::Accept)
            .await
    }

    /// Declining is ending a call that never started, as the call panel's button does.
    pub async fn decline_call(&self) -> Answer<()> {
        self.call(crate::features::dm_call_actor::Action::End).await
    }

    pub async fn end_call(&self) -> Answer<()> {
        self.call(crate::features::dm_call_actor::Action::End).await
    }
}

impl Core {
    /// A session's bar sends its followup; a DM call's panel has no gateway to tell.
    async fn mute(&self, change: crate::state::MuteChange) -> Answer<()> {
        self.run(move |inner| async move {
            let state = inner.state()?;
            let route = inner.route().ok();
            crate::voice_controls::change_mute(state, change, route.as_ref().map(|(g, v)| (g, v)));
            Ok(())
        })
        .await
    }

    async fn call(&self, action: crate::features::dm_call_actor::Action) -> Answer<()> {
        self.run(move |inner| async move {
            inner
                .account()?
                .nostr()
                .send(crate::nostr::service::NostrCmd::Call(action));
            Ok(())
        })
        .await
    }

    async fn run<R, F, Fut>(&self, work: F) -> Answer<R>
    where
        R: Send + 'static,
        F: FnOnce(Rc<Inner>) -> Fut + Send + 'static,
        Fut: Future<Output = Answer<R>> + 'static,
    {
        self.run_request(false, work).await
    }

    async fn run_request<R, F, Fut>(&self, cancel_on_drop: bool, work: F) -> Answer<R>
    where
        R: Send + 'static,
        F: FnOnce(Rc<Inner>) -> Fut + Send + 'static,
        Fut: Future<Output = Answer<R>> + 'static,
    {
        let (answer, answered) = oneshot::channel();
        let job: Job = Box::new(move |inner| {
            tokio::task::spawn_local(async move {
                let mut answer = answer;
                if cancel_on_drop {
                    tokio::select! {
                        biased;
                        () = answer.closed() => {}
                        result = work(inner) => { let _ = answer.send(result); }
                    }
                } else {
                    let _ = answer.send(work(inner).await);
                }
            });
        });
        let posted = locked(&self.jobs)
            .as_ref()
            .is_some_and(|jobs| jobs.send(job).is_ok());
        if !posted {
            return Err(STOPPED.into());
        }
        answered.await.unwrap_or_else(|_| Err(STOPPED.into()))
    }

    /// A foreign caller's thread has no runtime, so blocking work goes to the core's.
    async fn blocking<R, F>(&self, work: F) -> Answer<R>
    where
        R: Send + 'static,
        F: FnOnce() -> Answer<R> + Send + 'static,
    {
        self.run(move |_| async move {
            tokio::task::spawn_blocking(work)
                .await
                .map_err(|e| CoreError::from(e.to_string()))?
        })
        .await
    }

    /// A read with no account answers `empty`.
    async fn read<R, F>(&self, empty: R, project: F) -> Answer<R>
    where
        R: Send + 'static,
        F: FnOnce(&AppState, &ClientSettings) -> R + Send + 'static,
    {
        self.run(move |inner| async move {
            let (Ok(state), Ok(settings)) = (inner.state(), inner.settings()) else {
                return Ok(empty);
            };
            let settings = settings.read();
            Ok(project(&state.read(), &settings))
        })
        .await
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn app_visibility(resumed: bool) {
    if resumed {
        crate::wakeups::note_resume();
    }
}

fn release() {
    #[cfg(target_os = "android")]
    crate::android::set_host(None);
    crate::identity::set_process_dirs(None);
    ALIVE.store(false, Ordering::SeqCst);
}

/// What lives on the core thread.
struct Inner {
    listener: Arc<dyn Listener>,
    drafts: RefCell<HashMap<String, Key>>,
    account: RefCell<Option<Account>>,
    session: RefCell<Option<Live>>,
    /// Bumped whenever a session is taken out, so a stale one's report is ignored.
    generation: Cell<u64>,
    fallback: RefCell<Option<Fallback>>,
    typing: RefCell<HashMap<Id, std::time::Instant>>,
    last_sound: Cell<Option<std::time::Instant>>,
    call_since: Cell<project::CallSince>,
    notifier: RefCell<Option<tokio::task::JoinHandle<()>>>,
    /// The rail's: each other server's probe, and a switch underway.
    probes: RefCell<HashMap<String, crate::rail::Probe>>,
    switch: RefCell<Option<crate::rail::Switch>>,
    /// Why the last session ended, as Home shows it until the next connect.
    connect_error: RefCell<Option<String>>,
    resume_tried: Cell<bool>,
    dm_viewers: social::Viewers,
    opening: social::Opening,
    backups: RefCell<Vec<crate::drive::Found>>,
    home_voice: settings::HomeVoice,
    mic_panel: mic::MicPanelSlot,
    updates: updates::UpdaterSlot,
    /// The verified file handed to the front end's installer.
    update_path: RefCell<Option<std::path::PathBuf>>,
    /// The account's connect requests (a voice invitation followed at Home).
    connects: RefCell<Option<tokio::task::JoinHandle<()>>>,
    hub: hub::HubSlot,
    discord_import: discord_import::ImportSlot,
    voice_invite: invites::VoiceInviteSlot,
    staged: guild_settings::StagedSounds,
    app_lookup: apps::LookupSlot,
    agent_consent: agents::AgentConsentSlot,
    jump: jump::JumpSlot,
    camera_preview: camera_preview::PreviewSlot,
}

impl Inner {
    fn new(listener: Arc<dyn Listener>) -> Self {
        Self {
            listener,
            drafts: RefCell::default(),
            account: RefCell::default(),
            session: RefCell::default(),
            generation: Cell::new(0),
            fallback: RefCell::default(),
            typing: RefCell::default(),
            last_sound: Cell::new(None),
            call_since: Cell::new(None),
            notifier: RefCell::default(),
            probes: RefCell::default(),
            switch: RefCell::default(),
            connect_error: RefCell::default(),
            resume_tried: Cell::new(false),
            dm_viewers: RefCell::default(),
            opening: RefCell::default(),
            backups: RefCell::default(),
            home_voice: RefCell::default(),
            mic_panel: RefCell::default(),
            updates: RefCell::default(),
            update_path: RefCell::default(),
            connects: RefCell::default(),
            hub: RefCell::default(),
            discord_import: Default::default(),
            voice_invite: RefCell::default(),
            staged: RefCell::default(),
            app_lookup: RefCell::default(),
            agent_consent: RefCell::default(),
            jump: RefCell::default(),
            camera_preview: RefCell::default(),
        }
    }

    fn account(&self) -> Answer<std::cell::Ref<'_, Account>> {
        std::cell::Ref::filter_map(self.account.borrow(), Option::as_ref)
            .map_err(|_| NO_ACCOUNT.into())
    }

    fn state(&self) -> Answer<Store<AppState>> {
        Ok(self.account()?.state())
    }

    fn settings(&self) -> Answer<Store<ClientSettings>> {
        Ok(self.account()?.settings())
    }

    fn pubkey(&self) -> Option<String> {
        self.account().ok().map(|a| a.identity().pubkey.clone())
    }

    fn gateway(&self) -> Answer<GatewayTx> {
        self.session
            .borrow()
            .as_ref()
            .map(|live| live.gateway().clone())
            .ok_or_else(|| NO_SESSION.into())
    }

    fn route(&self) -> Answer<(GatewayTx, crate::voice_cmd::VoiceTx)> {
        self.session
            .borrow()
            .as_ref()
            .map(|live| (live.gateway().clone(), live.voice().clone()))
            .ok_or_else(|| NO_SESSION.into())
    }

    /// A guild channel's gateway; `None` for a DM, which never touches it (trap 7).
    fn guild_gateway(&self, channel: Id) -> Answer<Option<GatewayTx>> {
        if self.state()?.peek().dm_of(channel).is_some() {
            return Ok(None);
        }
        self.gateway().map(Some)
    }

    /// At Home every panel's gateway is one nobody reads, as `HomeView` provides.
    fn gateway_or_home(&self) -> GatewayTx {
        self.gateway()
            .unwrap_or_else(|_| GatewayTx(mpsc::unbounded_channel().0))
    }

    /// The composer's DM send; what it refuses keeps the draft.
    fn send_dm(
        &self,
        channel: Id,
        peer: String,
        content: String,
        reply_to: Option<Id>,
    ) -> Answer<()> {
        let account = self.account()?;
        let state = account.state();
        if !crate::compose::dm_has_room(&state.peek()) {
            return Err(crate::compose::DM_OUTBOX_FULL.into());
        }
        let reply_event = reply_to.and_then(|id| state.peek().nostr_event_ids.get(&id).cloned());
        let sent = account.owned(|| {
            crate::compose::send_text_dm(
                state,
                account.settings(),
                account.nostr(),
                account.identity().secret_key(),
                channel,
                peer,
                content,
                reply_event,
            )
        });
        if sent {
            return Ok(());
        }
        let toast = state.peek().error_toast.clone();
        Err(toast.unwrap_or_else(|| STOPPED.to_string()).into())
    }

    /// The channel a held message is in, with what `pick` reads of it.
    fn held<T>(
        &self,
        message: Id,
        pick: impl FnOnce(&crate::protocol::Message) -> T,
    ) -> Answer<(Id, T)> {
        let state = self.state()?;
        let s = state.peek();
        let found = s.messages.iter().find_map(|(channel, held)| {
            held.iter().find(|m| m.id == message).map(|m| (*channel, m))
        });
        found
            .map(|(channel, m)| (channel, pick(m)))
            .ok_or_else(|| NOT_HERE.into())
    }

    /// As `App` mounting `AccountView` for a key: another account goes first.
    async fn sign_in(self: &Rc<Self>, key: Key) {
        if self.pubkey().as_deref() == Some(key.pubkey.as_str()) {
            return;
        }
        self.stop_account().await;
        let mut account = Account::start(key, Config::load());
        account.adopt_synced_name();
        self.serve_connects(account.take_connects());
        self.notify_on(
            account.state(),
            account.settings(),
            account.bookmarks().state,
        );
        *self.account.borrow_mut() = Some(account);
        home::resume_once(self);
        self.listener.changed();
    }

    /// As `App`'s sign-out: the key stays, the device forgets who was here.
    async fn sign_out(self: &Rc<Self>) {
        let key = self.account().ok().map(|a| a.identity().clone());
        self.stop_account().await;
        if let Some(key) = key {
            crate::push::sign_out(key);
        }
        let _ = crate::identity::sign_out();
        let _ = crate::session::clear();
        crate::left_off::clear();
        self.listener.changed();
    }

    async fn stop_account(self: &Rc<Self>) {
        self.go_home(String::new()).await;
        if let Some(notifier) = self.notifier.borrow_mut().take() {
            notifier.abort();
        }
        if let Some(connects) = self.connects.borrow_mut().take() {
            connects.abort();
        }
        self.hub.borrow_mut().take();
        self.close_import().await;
        self.voice_invite.borrow_mut().take();
        self.staged.borrow_mut().clear();
        self.app_lookup.borrow_mut().take();
        self.agent_consent.borrow_mut().take();
        self.dm_viewers.borrow_mut().clear();
        self.backups.borrow_mut().clear();
        self.close_mic_panel();
        self.stop_home_voice().await;
        let account = self.account.borrow_mut().take();
        if let Some(account) = account {
            let left = account.stop().await;
            if left > 0 {
                tracing::warn!(left, "account tasks outlived the account");
            }
        }
    }

    async fn stop(self: &Rc<Self>) {
        self.stop_account().await;
    }

    /// One `changed()` per quiet frame, whatever wrote: the gateway, the Nostr
    /// service, an effect or a command.
    fn notify_on(
        self: &Rc<Self>,
        state: Store<AppState>,
        settings: Store<ClientSettings>,
        bookmarks: Store<crate::bookmarks::State>,
    ) {
        let (mut written, mut saved) = (state.changes(), settings.changes());
        let mut marked = bookmarks.changes();
        let inner: Weak<Self> = Rc::downgrade(self);
        let mut synced = state.peek().profile_synced_at;
        let task = tokio::task::spawn_local(async move {
            loop {
                let woke = tokio::select! {
                    changed = written.changed() => changed,
                    changed = saved.changed() => changed,
                    changed = marked.changed() => changed,
                };
                if woke.is_err() {
                    break;
                }
                tokio::time::sleep(QUIET).await;
                written.borrow_and_update();
                saved.borrow_and_update();
                marked.borrow_and_update();
                let Some(inner) = inner.upgrade() else { break };
                let at = state.peek().profile_synced_at;
                if at != synced
                    && let Ok(mut account) = inner.account.try_borrow_mut()
                    && let Some(account) = account.as_mut()
                {
                    synced = at;
                    account.adopt_synced_name();
                }
                inner.observe_hub();
                inner.observe_jump();
                // Disarmed once the new server lets us in, as `AccountView` does.
                if state.peek().server_session() == ServerSession::Live {
                    inner.fallback.borrow_mut().take();
                }
                let since = project::call_since(
                    inner.call_since.get(),
                    state.peek().dm_call.as_ref(),
                    chrono::Utc::now().timestamp_millis(),
                );
                inner.call_since.set(since);
                inner.listener.changed();
            }
        });
        if let Some(old) = self.notifier.borrow_mut().replace(task) {
            old.abort();
        }
    }

    fn take_session(&self) -> Option<Live> {
        self.generation.set(self.generation.get().wrapping_add(1));
        self.typing.borrow_mut().clear();
        self.switch.borrow_mut().take();
        self.probes.borrow_mut().clear();
        *self.jump.borrow_mut() = Default::default();
        self.session.borrow_mut().take()
    }

    fn start_session(self: &Rc<Self>, mode: SessionMode) -> Answer<()> {
        self.connect_error.borrow_mut().take();
        self.cancel_home_voice();
        let here = crate::known_servers::server_key(&mode);
        let mut live = Live::start(&*self.account()?, mode);
        let requests = live.take_requests();
        *self.session.borrow_mut() = Some(live);
        self.supervise(requests, self.generation.get());
        self.probe_known(&here);
        self.listener.changed();
        Ok(())
    }

    /// What only the session's owner can do for it: go home when it is lost, or switch.
    fn supervise(self: &Rc<Self>, mut requests: mpsc::UnboundedReceiver<Request>, generation: u64) {
        let inner: Weak<Self> = Rc::downgrade(self);
        tokio::task::spawn_local(async move {
            while let Some(request) = requests.recv().await {
                let Some(inner) = inner.upgrade() else { break };
                if inner.generation.get() != generation {
                    break;
                }
                let done = match request {
                    Request::Lost(reason) => {
                        inner.go_home(reason).await;
                        Ok(())
                    }
                    Request::Switch { server, guild } => inner.switch(server, guild, None).await,
                };
                if let Err(error) = done {
                    tracing::warn!(%error, "session request failed");
                }
            }
        });
    }

    /// Home, or back where a switch came from when the new server never let us in.
    async fn go_home(self: &Rc<Self>, reason: String) {
        let Some(live) = self.take_session() else {
            return;
        };
        let fallback = self.fallback.borrow_mut().take().map(Box::new);
        let left = live
            .leave(Then::Home {
                fallback,
                reason: reason.clone(),
            })
            .await;
        if left.tasks > 0 {
            tracing::warn!(left = left.tasks, "session tasks outlived the session");
        }
        match left.back {
            Some(back) => {
                if let Err(error) = self.start_session(back.mode) {
                    tracing::warn!(%error, "could not go back to the previous server");
                }
            }
            None => home::note_ended(self, &reason),
        }
        self.listener.changed();
    }

    /// As `AccountView`'s `on_connect` for what the account asks (`Account::take_connects`).
    fn serve_connects(self: &Rc<Self>, connects: Option<mpsc::UnboundedReceiver<SessionMode>>) {
        let Some(mut connects) = connects else { return };
        let inner: Weak<Self> = Rc::downgrade(self);
        let task = tokio::task::spawn_local(async move {
            while let Some(mode) = connects.recv().await {
                let Some(inner) = inner.upgrade() else { break };
                if let Err(error) = inner.connect_from_home(mode).await {
                    tracing::warn!(%error, "voice invitation connect failed");
                }
            }
        });
        if let Some(old) = self.connects.borrow_mut().replace(task) {
            old.abort();
        }
    }

    /// From Home a plain connect; from a session, the server rail's switch.
    async fn switch(
        self: &Rc<Self>,
        server: crate::known_servers::KnownServer,
        guild: Option<Id>,
        voice_invite: Option<crate::state::PendingVoiceInvite>,
    ) -> Answer<()> {
        let state = self.state()?;
        let Some(live) = self.take_session() else {
            return self.start_session(server.mode);
        };
        let from = live.params().clone();
        let left = live.leave(Then::Switch).await;
        if left.tasks > 0 {
            tracing::warn!(left = left.tasks, "session tasks outlived the session");
        }
        let back = crate::session_effects::begin_switch(state, &from, &server, guild, voice_invite);
        *self.fallback.borrow_mut() = Some(back);
        self.start_session(server.mode)
    }

    /// The home screen's connect form: there is no session to switch from there.
    async fn connect_from_home(self: &Rc<Self>, mode: SessionMode) -> Answer<()> {
        self.go_home(String::new()).await;
        self.start_session(mode)
    }
}
