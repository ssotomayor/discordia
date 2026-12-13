//! Drives `Core` as Kotlin will: from another thread, through the exported calls only.

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::platform::passphrase_from;
use super::*;

mod account;
mod agents;
mod apps;
mod chat_tools;
mod discord_import;
mod foreign;
mod guild_settings;
mod invites;
mod leftovers;
mod preferences;
mod profile;
mod server_settings;

const PATIENCE: Duration = Duration::from_secs(30);

/// A core is one per process, and the tests in this binary run in parallel.
static ONE_AT_A_TIME: &Mutex<()> = &crate::identity::PROCESS_DIRS_IN_USE;

struct Host {
    dir: PathBuf,
    vault: Result<Vec<u8>, String>,
    told: Mutex<Vec<String>>,
}

impl Host {
    fn at(dir: PathBuf) -> Self {
        Self {
            dir,
            vault: Err("no vault in a test host".into()),
            told: Mutex::default(),
        }
    }

    fn with_vault(vault: Result<Vec<u8>, String>) -> Self {
        Self {
            vault,
            ..Self::at(PathBuf::new())
        }
    }

    fn note(&self, what: String) -> Result<(), CoreError> {
        locked(&self.told).push(what);
        Ok(())
    }
}

#[async_trait::async_trait]
impl Platform for Host {
    fn config_dir(&self) -> String {
        self.dir.join("config").display().to_string()
    }
    fn cache_dir(&self) -> String {
        self.dir.join("cache").display().to_string()
    }
    fn system_language(&self) -> String {
        "en-US".into()
    }
    fn vault_passphrase(&self) -> Result<Vec<u8>, CoreError> {
        self.vault.clone().map_err(CoreError::from)
    }
    fn permission_granted(&self, _: AppPermission) -> Result<bool, CoreError> {
        Ok(true)
    }
    async fn request_permission(&self, _: AppPermission) -> Result<bool, CoreError> {
        Ok(true)
    }
    async fn start_call_service(&self, _: CallMedia, _: i64) -> Result<bool, CoreError> {
        Ok(true)
    }
    fn stop_call_service(&self, _: CallMedia, _: i64) -> Result<(), CoreError> {
        Ok(())
    }
    fn update_call_notification(&self, notice: Option<CallNotice>) -> Result<(), CoreError> {
        self.note(format!("call {notice:?}"))
    }
    fn set_notification_account(
        &self,
        account: String,
        labels: NotificationLabels,
    ) -> Result<(), CoreError> {
        self.note(format!("account {account} {labels:?}"))
    }
    fn clear_notification_account(&self, account: String) -> Result<(), CoreError> {
        self.note(format!("clear {account}"))
    }
    fn show_dm_notification(&self, alert: DmAlert) -> Result<(), CoreError> {
        self.note(format!("show {alert:?}"))
    }
    fn dismiss_dm_notification(&self, peer: String) -> Result<(), CoreError> {
        self.note(format!("dismiss {peer}"))
    }
    fn dismiss_read_dm_notification(
        &self,
        account: String,
        peer: String,
        at: i64,
    ) -> Result<(), CoreError> {
        self.note(format!("read {account} {peer} {at}"))
    }
    fn request_push_token(&self) -> Result<(), CoreError> {
        Ok(())
    }
    fn push_available(&self) -> Result<bool, CoreError> {
        Ok(false)
    }
    fn installed_version(&self) -> Result<Option<i64>, CoreError> {
        Ok(None)
    }
    async fn install_update(&self, _: String, _: i64) -> Result<bool, CoreError> {
        Ok(false)
    }
    fn cancel_update(&self) -> Result<(), CoreError> {
        Ok(())
    }
    fn camera_devices(&self) -> Result<Vec<video::CameraDevice>, CoreError> {
        Ok(Vec::new())
    }
    async fn start_camera_capture(
        &self,
        _: u32,
        _: Option<String>,
        _: u32,
        _: u32,
        _: u32,
    ) -> Result<bool, CoreError> {
        Ok(false)
    }
    fn stop_camera_capture(&self, _: u32) -> Result<(), CoreError> {
        Ok(())
    }
    async fn stop_camera_capture_wait(&self, _: u32) -> Result<(), CoreError> {
        Ok(())
    }
    fn display_size(&self) -> Result<ScreenSize, CoreError> {
        Ok(ScreenSize {
            width: 1080,
            height: 2400,
        })
    }
    async fn request_screen_capture(&self) -> Result<bool, CoreError> {
        Ok(false)
    }
    async fn start_screen_share(&self, _: u32, _: u32, _: u32, _: u32) -> Result<bool, CoreError> {
        Ok(false)
    }
    async fn resize_screen_share(&self, _: u32, _: u32, _: u32, _: u32) -> Result<bool, CoreError> {
        Ok(false)
    }
    fn stop_screen_share(&self, _: u32) -> Result<(), CoreError> {
        Ok(())
    }
    fn screen_capture_pressure(&self) -> Result<u8, CoreError> {
        Ok(0)
    }
    fn playback_capture_supported(&self) -> Result<bool, CoreError> {
        Ok(false)
    }
    async fn start_playback_audio(&self, _: u32) -> Result<bool, CoreError> {
        Ok(false)
    }
    async fn playback_audio_active(&self, _: u32) -> Result<bool, CoreError> {
        Ok(false)
    }
    fn stop_playback_audio(&self, _: u32) -> Result<(), CoreError> {
        Ok(())
    }
}

#[derive(Default)]
struct Changes {
    count: Mutex<u64>,
    bell: Condvar,
}

impl Listener for Changes {
    fn changed(&self) {
        *locked(&self.count) += 1;
        self.bell.notify_all();
    }
}

impl Changes {
    fn seen(&self) -> u64 {
        *locked(&self.count)
    }

    fn wait_past(&self, seen: u64, deadline: Instant) {
        let count = locked(&self.count);
        let left = deadline.saturating_duration_since(Instant::now());
        let _ = self.bell.wait_timeout_while(count, left, |n| *n <= seen);
    }
}

struct Front {
    core: Arc<Core>,
    changes: Arc<Changes>,
    runtime: tokio::runtime::Runtime,
    dir: PathBuf,
}

impl Front {
    fn start() -> Self {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../target")
            .join(format!("test-ffi-{}", uuid::Uuid::new_v4()));
        crate::identity::see_process_dirs();
        let changes = Arc::new(Changes::default());
        let core = Core::new(Arc::new(Host::at(dir.clone())), changes.clone()).expect("core");
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        Self {
            core,
            changes,
            runtime,
            dir,
        }
    }

    /// As Kotlin calls: the caller's thread polls the future and has no Tokio runtime.
    fn ask<T>(&self, call: impl Future<Output = Answer<T>>) -> Answer<T> {
        foreign::block_on(call)
    }

    fn call<T>(&self, call: impl Future<Output = Answer<T>>) -> T {
        self.ask(call)
            .unwrap_or_else(|e| panic!("core call failed: {e}"))
    }

    /// Re-pulls after every `changed()`, as a screen would, until `found` answers.
    fn until<T, R, Fut>(
        &self,
        what: &str,
        pull: impl Fn(Arc<Core>) -> Fut,
        found: impl Fn(T) -> Option<R>,
    ) -> R
    where
        Fut: Future<Output = Answer<T>>,
    {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let seen = self.changes.seen();
            if let Some(value) = found(self.call(pull(self.core.clone()))) {
                return value;
            }
            if Instant::now() >= deadline {
                panic!("timed out waiting for {what}");
            }
            self.changes.wait_past(seen, deadline);
        }
    }
}

fn row<'a>(window: &'a ChatWindow, id: &str) -> Option<&'a MessageRow> {
    window.rows.iter().find(|r| r.id == id)
}

fn text_of(row: &MessageRow) -> String {
    row.nodes.iter().filter_map(|n| n.text.clone()).collect()
}

#[test]
fn a_front_end_signs_in_connects_and_chats_through_the_exported_core() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    crate::settings::save(&ClientSettings {
        // Nothing listens there: no test reaches a public relay (trap 33).
        dm_relays: vec!["ws://127.0.0.1:9".into()],
        language: crate::i18n::Language::English,
        ..Default::default()
    });
    assert!(front.dir.join("config").join("settings.json").exists());

    let draft = front.call(front.core.draft_identity());
    assert_eq!(draft.phrase.split_whitespace().count(), 12);
    let refused = front.ask(front.core.confirm_identity(draft.clone(), "  ".into()));
    assert!(matches!(refused, Err(CoreError::Failed { detail }) if detail == NAME_MISSING));
    front.call(front.core.confirm_identity(draft.clone(), "Ana".into()));
    let me = front.call(front.core.active_identity()).expect("signed in");
    assert_eq!(
        (me.pubkey.as_str(), me.display_name.as_str()),
        (draft.pubkey.as_str(), "Ana")
    );
    assert!(me.has_phrase);
    assert!(
        front
            .call(front.core.found_identities())
            .iter()
            .any(|f| f.pubkey == me.pubkey)
    );
    assert_eq!(front.call(front.core.language()), "en");

    let (url, _server) = front
        .runtime
        .block_on(crate::headless_tests::start_server());
    front.call(front.core.connect_address(url));
    let guild = front.until(
        "a guild after Ready",
        |core| async move { core.guilds().await },
        |guilds| guilds.into_iter().next(),
    );
    assert!(front.call(front.core.session()).is_some());
    assert_eq!(front.call(front.core.connection()), ConnectionStatus::Ready);
    let channel = front
        .call(front.core.select_guild(guild.id.clone()))
        .expect("the guild's default channel");
    let selection = front.call(front.core.selection());
    assert_eq!(selection.channel_id.as_deref(), Some(channel.as_str()));
    assert!(!selection.dm_mode);
    assert!(
        front
            .call(front.core.channels(guild.id.clone()))
            .iter()
            .any(|c| c.id == channel && c.kind == ChannelKind::Text)
    );

    let words = format!("hello **there** {}", uuid::Uuid::new_v4());
    front.call(
        front
            .core
            .send_message(channel.clone(), words.clone(), None),
    );
    let sent = front.until(
        "our message back from the server",
        |core| {
            let channel = channel.clone();
            async move { core.chat_window(channel).await }
        },
        |window| {
            window
                .rows
                .iter()
                .find(|r| text_of(r).contains(&words[words.len() - 36..]))
                .cloned()
        },
    );
    assert_eq!(sent.author_name, "Ana");
    assert_eq!(sent.author_pubkey, me.pubkey);
    assert!(sent.mine && sent.can_edit && sent.can_delete);
    assert!(
        sent.nodes.iter().any(|n| n.kind == NodeKind::Bold),
        "{:?}",
        sent.nodes
    );
    let bold = sent
        .nodes
        .iter()
        .find(|n| n.kind == NodeKind::Bold)
        .unwrap();
    assert_eq!(
        sent.nodes[bold.first_child as usize].text.as_deref(),
        Some("there")
    );

    front.call(
        front
            .core
            .edit_message(sent.id.clone(), "edited _now_".into()),
    );
    front.until(
        "the edit",
        |core| {
            let channel = channel.clone();
            async move { core.chat_window(channel).await }
        },
        |window| {
            row(&window, &sent.id)
                .filter(|r| {
                    r.edited_at_millis.is_some() && !r.edit_pending && text_of(r) == "edited now"
                })
                .map(|_| ())
        },
    );
    front.call(front.core.react(sent.id.clone(), "👍".into()));
    front.until(
        "the reaction",
        |core| {
            let channel = channel.clone();
            async move { core.chat_window(channel).await }
        },
        |window| {
            row(&window, &sent.id)
                .filter(|r| {
                    r.reactions
                        .iter()
                        .any(|x| x.emoji == "👍" && x.mine && x.count == 1)
                })
                .map(|_| ())
        },
    );
    front.call(front.core.delete_message(sent.id.clone()));
    front.until(
        "the deletion",
        |core| {
            let channel = channel.clone();
            async move { core.chat_window(channel).await }
        },
        |window| row(&window, &sent.id).is_none().then_some(()),
    );

    front.call(front.core.disconnect());
    assert!(front.call(front.core.session()).is_none());
    assert!(
        front.call(front.core.guilds()).is_empty(),
        "trap 7: the server's state goes with it"
    );
    assert!(
        crate::session::load()
            .unwrap()
            .is_some_and(|saved| !saved.live),
        "a left session is not resumed (trap 41)"
    );
    assert!(
        front
            .call(front.core.known_servers())
            .iter()
            .any(|k| k.guilds.iter().any(|g| g.id == guild.id)),
        "a server that was Ready is saved with its guilds"
    );

    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
    let after = front.ask(front.core.guilds());
    assert!(matches!(after, Err(CoreError::Failed { detail }) if detail == STOPPED));
}

#[test]
fn another_test_never_sees_a_running_core_s_folders() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    assert!(crate::identity::config_dir().starts_with(&front.dir));
    let dir = front.dir.clone();
    let elsewhere = std::thread::spawn(move || {
        !crate::identity::config_dir().starts_with(&dir)
            && !crate::identity::cache_dir().starts_with(&dir)
    });
    assert!(elsewhere.join().unwrap());
    front.core.shutdown();
}

#[test]
fn the_rail_adds_an_address_and_refuses_a_code_no_rendezvous_knows() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    crate::settings::save(&ClientSettings {
        dm_relays: vec!["ws://127.0.0.1:9".into()],
        // Nothing listens there: a code is looked up nowhere real.
        rendezvous_servers: vec!["http://127.0.0.1:9".into()],
        language: crate::i18n::Language::English,
        ..Default::default()
    });
    let draft = front.call(front.core.draft_identity());
    front.call(front.core.confirm_identity(draft, "Ana".into()));

    let address = "quic://abc@127.0.0.1:9";
    front.call(front.core.add_server(format!("  {address} ")));
    let key = crate::known_servers::server_key(&crate::state::SessionMode::Remote {
        server_url: address.into(),
    });
    assert!(
        front
            .call(front.core.known_servers())
            .iter()
            .any(|k| k.key == key)
    );
    assert!(front.call(front.core.rail()).reach.contains_key(&key));

    let refused = front.ask(front.core.add_server("purple-fox-42".into()));
    assert!(
        matches!(refused, Err(CoreError::Failed { detail }) if detail.starts_with("No rendezvous in your list knows that code."))
    );
    front.call(front.core.add_server("   ".into()));
    assert_eq!(front.call(front.core.known_servers()).len(), 1);
    front.core.shutdown();
}

#[test]
fn a_second_core_waits_for_the_first_to_shut_down() {
    let _one = locked(ONE_AT_A_TIME);
    let first = Front::start();
    let second = Core::new(
        Arc::new(Host::at(first.dir.clone())),
        Arc::new(Changes::default()),
    );
    assert!(matches!(second, Err(CoreError::Failed { detail }) if detail == ONE_CORE));
    assert!(crate::identity::config_dir().starts_with(&first.dir));
    first.core.shutdown();
    assert!(!crate::identity::config_dir().starts_with(&first.dir));
    let again = Front::start();
    assert!(again.call(again.core.active_identity()).is_none());
    again.core.shutdown();
}

#[test]
fn a_vault_passphrase_is_taken_only_as_android_made_it() {
    let hex = "0123456789abcdef".repeat(4);
    let taken = passphrase_from(&Host::with_vault(Ok(hex.clone().into_bytes()))).unwrap();
    assert_eq!(taken.as_str(), hex);
    for bad in [hex.to_uppercase(), hex[1..].to_string(), String::new()] {
        assert!(passphrase_from(&Host::with_vault(Ok(bad.into_bytes()))).is_err());
    }
    let missing = passphrase_from(&Host::with_vault(Err(
        "The Android Keystore key is missing.".into(),
    )));
    assert_eq!(missing.unwrap_err(), "The Android Keystore key is missing.");
}

// The wakeups are process-wide, and a core's test may wake them too.
#[test]
fn the_platform_wakes_the_sockets_as_the_jni_natives_did() {
    let _one = locked(ONE_AT_A_TIME);
    let (mut network, mut nostr, resumes) = (
        crate::wakeups::network_changes(),
        crate::wakeups::nostr_wakeups(),
        crate::wakeups::resumes(),
    );
    crate::wakeups::network_changed();
    assert!(network.has_changed().unwrap() && nostr.has_changed().unwrap());
    assert!(!resumes.has_changed().unwrap());
    network.mark_unchanged();
    nostr.mark_unchanged();
    app_visibility(false);
    assert!(!nostr.has_changed().unwrap() && !resumes.has_changed().unwrap());
    app_visibility(true);
    assert!(resumes.has_changed().unwrap() && nostr.has_changed().unwrap());
    assert!(!network.has_changed().unwrap());
}

#[test]
fn mute_and_deafen_reach_the_server_and_come_back_through_the_exported_core() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    crate::settings::save(&ClientSettings {
        dm_relays: vec!["ws://127.0.0.1:9".into()],
        language: crate::i18n::Language::English,
        ..Default::default()
    });
    let draft = front.call(front.core.draft_identity());
    front.call(front.core.confirm_identity(draft.clone(), "Vic".into()));
    let (url, _server) = front
        .runtime
        .block_on(crate::headless_tests::start_server());
    front.call(front.core.connect_address(url));
    let guild = front.until(
        "a guild after Ready",
        |core| async move { core.guilds().await },
        |guilds| guilds.into_iter().next(),
    );
    let channel = front
        .call(front.core.channels(guild.id.clone()))
        .into_iter()
        .find(|c| c.kind == ChannelKind::Voice)
        .expect("the guild's voice channel");
    assert_eq!(front.call(front.core.voice()).phase, VoicePhase::Idle);
    assert!(
        front
            .call(front.core.voice_occupants(channel.id.clone()))
            .is_empty()
    );

    front.call(front.core.join_voice(channel.id.clone()));
    let occupant = |muted: bool, deafened: bool| {
        let pubkey = draft.pubkey.clone();
        move |list: Vec<VoiceOccupant>| {
            list.into_iter()
                .find(|o| o.pubkey == pubkey && o.muted == muted && o.deafened == deafened)
        }
    };
    let seated = front.until(
        "the server to seat us",
        |core| {
            let channel = channel.id.clone();
            async move { core.voice_occupants(channel).await }
        },
        occupant(false, false),
    );
    assert!(seated.is_self);
    assert_eq!(seated.name, "Vic");
    assert_eq!(
        front.call(front.core.voice()).channel_id.as_deref(),
        Some(channel.id.as_str())
    );

    front.call(front.core.set_muted(true));
    let mine = front.call(front.core.voice());
    assert!(mine.muted && !mine.deafened);
    front.until(
        "the server's echo of the mute",
        |core| {
            let channel = channel.id.clone();
            async move { core.voice_occupants(channel).await }
        },
        occupant(true, false),
    );
    front.call(front.core.set_deafened(true));
    front.until(
        "the server's echo of the deafen",
        |core| {
            let channel = channel.id.clone();
            async move { core.voice_occupants(channel).await }
        },
        occupant(true, true),
    );
    front.call(front.core.set_deafened(false));
    let mine = front.call(front.core.voice());
    assert!(
        mine.muted && !mine.deafened,
        "undeafening restores the mute it found"
    );
    front.call(front.core.set_muted(false));
    front.until(
        "both off at the server",
        |core| {
            let channel = channel.id.clone();
            async move { core.voice_occupants(channel).await }
        },
        occupant(false, false),
    );

    front.call(front.core.leave_voice());
    front.until(
        "the channel to empty",
        |core| {
            let channel = channel.id.clone();
            async move { core.voice_occupants(channel).await }
        },
        |list| list.is_empty().then_some(()),
    );
    assert!(front.call(front.core.dm_call()).is_none());
    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}

#[test]
fn notification_commands_reach_the_platform_typed_as_the_dioxus_apk_s_kotlin_read_them() {
    use super::platform::{notification_command, set_notification_account};
    let host = Host::at(PathBuf::new());
    let notice = crate::dm_alerts::Notice {
        account: "a".into(),
        peer: "p".into(),
        sender: "Sam".into(),
        message: "hi".into(),
        public: "New private message".into(),
        silent: true,
        at: 7,
        id: "i".into(),
    };
    let calls = [
        (
            "showDmNotification",
            serde_json::to_string(&notice).unwrap(),
        ),
        ("dismissDmNotification", "p".into()),
        (
            "dismissReadDmNotification",
            r#"{"account":"a","peer":"p","at":9}"#.into(),
        ),
        ("clearDmNotificationAccount", "a".into()),
        ("updateCallNotification", "null".into()),
        (
            "updateCallNotification",
            serde_json::json!({
                "token": "t", "muted": true, "deafened": false, "channel": "c",
                "voice": "v", "camera": "m", "screen": "s", "mute": "u",
                "sound": "o", "hangup": "h", "muted_status": "ms", "deafened_status": "ds",
            })
            .to_string(),
        ),
    ];
    for (method, payload) in calls {
        notification_command(&host, method, payload).unwrap();
    }
    assert!(notification_command(&host, "somethingElse", String::new()).is_err());
    let labels = r#"{"dm":"d","mention":"m","ping":"p","reply":"r","read":"e"}"#;
    set_notification_account(&host, "a".into(), labels).unwrap();
    let told = locked(&host.told).clone();
    assert_eq!(told.len(), 7);
    assert!(told[0].contains(r#"public_text: "New private message""#) && told[0].contains("at: 7"));
    assert_eq!(told[1..4], ["dismiss p", "read a p 9", "clear a"]);
    assert_eq!(told[4], "call None");
    assert!(told[5].contains(r#"muted_status: "ms""#) && told[5].contains(r#"token: Some("t")"#));
    assert!(told[6].starts_with("account a") && told[6].contains(r#"read: "e""#));
}

type Side = Rc<RefCell<PeerSide>>;
type PeerJob = Box<dyn FnOnce(Side) -> std::pin::Pin<Box<dyn Future<Output = ()>>> + Send>;

/// The other person: a headless account, and a session when asked, on a thread of
/// its own with its own folder, since a second `Core` would be refused (trap 44).
struct PeerSide {
    account: Option<Account>,
    session: Option<Live>,
}

struct Peer {
    pubkey: String,
    username: String,
    jobs: Option<mpsc::UnboundedSender<PeerJob>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Peer {
    fn start(relay: String, name: &str) -> Self {
        let (jobs, mut queue) = mpsc::unbounded_channel::<PeerJob>();
        let (told, pubkey) = std::sync::mpsc::channel();
        let name = name.to_string();
        let username = name.clone();
        let thread = std::thread::spawn(move || {
            crate::identity::test_config_dir();
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            tokio::task::LocalSet::new().block_on(&runtime, async move {
                let key = Key::create(&name).unwrap();
                told.send(key.pubkey.clone()).unwrap();
                let side = Rc::new(RefCell::new(PeerSide {
                    account: Some(Account::start(key, crate::headless::tests::config(&relay))),
                    session: None,
                }));
                while let Some(job) = queue.recv().await {
                    job(side.clone()).await;
                }
                let session = side.borrow_mut().session.take();
                if let Some(session) = session {
                    session
                        .leave(Then::Home {
                            fallback: None,
                            reason: String::new(),
                        })
                        .await;
                }
                let account = side.borrow_mut().account.take();
                if let Some(account) = account {
                    account.stop().await;
                }
            });
        });
        Self {
            pubkey: pubkey.recv().unwrap(),
            username,
            jobs: Some(jobs),
            thread: Some(thread),
        }
    }

    fn run<T: Send + 'static, Fut: Future<Output = T> + 'static>(
        &self,
        job: impl FnOnce(Side) -> Fut + Send + 'static,
    ) -> T {
        let (answer, answered) = std::sync::mpsc::channel();
        let job: PeerJob = Box::new(move |side| {
            Box::pin(async move {
                let _ = answer.send(job(side).await);
            })
        });
        self.jobs.as_ref().unwrap().send(job).ok().unwrap();
        answered
            .recv_timeout(PATIENCE * 2)
            .expect("the peer answered")
    }

    fn state(side: &Side) -> Store<AppState> {
        side.borrow().account.as_ref().unwrap().state()
    }

    /// Waits on the peer's own store until `found` answers.
    fn until<T: Send + 'static>(
        &self,
        what: &'static str,
        mut found: impl FnMut(&AppState) -> Option<T> + Send + 'static,
    ) -> T {
        self.run(move |side| async move {
            let state = Self::state(&side);
            let mut changes = state.changes();
            let wait = async {
                loop {
                    if let Some(value) = found(&state.read()) {
                        return value;
                    }
                    let _ = changes.changed().await;
                }
            };
            tokio::time::timeout(PATIENCE, wait)
                .await
                .unwrap_or_else(|_| panic!("the peer timed out waiting for {what}"))
        })
    }

    fn connect(&self, url: String) {
        self.run(move |side| async move {
            let live = {
                let held = side.borrow();
                Live::start(
                    held.account.as_ref().unwrap(),
                    SessionMode::Remote { server_url: url },
                )
            };
            side.borrow_mut().session = Some(live);
        });
        self.until("the peer's Ready", |s| {
            (s.status == crate::state::ConnectionStatus::Ready).then_some(())
        });
    }

    fn send(&self, message: ClientMessage) {
        self.run(move |side| async move {
            side.borrow()
                .session
                .as_ref()
                .unwrap()
                .gateway()
                .send(message);
        });
    }

    fn nostr(&self, command: crate::nostr::service::NostrCmd) {
        self.run(move |side| async move {
            side.borrow()
                .account
                .as_ref()
                .unwrap()
                .nostr()
                .send(command);
        });
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        drop(self.jobs.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A raw frame from the core's session, for what no export sends.
fn core_sends(front: &Front, message: ClientMessage) {
    front.call(front.core.run(move |inner| async move {
        inner.gateway()?.send(message);
        Ok(())
    }));
}

fn signed_in(front: &Front, relay: &str, name: &str) -> Identity {
    crate::settings::save(&ClientSettings {
        dm_relays: vec![relay.to_string()],
        language: crate::i18n::Language::English,
        ..Default::default()
    });
    let draft = front.call(front.core.draft_identity());
    front.call(front.core.confirm_identity(draft, name.into()));
    front.call(front.core.active_identity()).expect("signed in")
}

fn dm_rows(front: &Front, what: &str, found: impl Fn(&DmRow) -> bool) -> DmRow {
    front.until(
        what,
        |core| async move { core.dms().await },
        |rows| rows.into_iter().find(|r| found(r)),
    )
}

fn window_until<R>(
    front: &Front,
    channel: &str,
    what: &str,
    found: impl Fn(ChatWindow) -> Option<R>,
) -> R {
    let channel = channel.to_string();
    front.until(
        what,
        |core| {
            let channel = channel.clone();
            async move { core.chat_window(channel).await }
        },
        found,
    )
}

#[test]
fn a_dm_goes_both_ways_through_the_exported_core() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    let relay = front
        .runtime
        .block_on(crate::headless::tests::relay::start());
    let ana = signed_in(&front, &relay, "Ana");
    let ben = Peer::start(relay.clone(), "Ben");

    let refused = front.ask(front.core.start_dm("nsec1nope".into()));
    assert!(refused.is_err(), "a private key is not a peer");
    let npub = crate::identity::npub_of(&ben.pubkey);
    assert_eq!(
        front.core.pubkey_from_input(npub.clone()).unwrap(),
        ben.pubkey
    );
    front.call(front.core.start_dm(npub));
    let listed = dm_rows(&front, "the conversation in the list", |r| {
        r.peer_pubkey == ben.pubkey
    });
    assert_eq!(
        listed.standing,
        DmStanding::Inbox,
        "opening a DM accepts it"
    );
    let channel = listed.channel_id.clone();
    front.call(front.core.open_dm(channel.clone()));
    let selection = front.call(front.core.selection());
    assert!(selection.dm_mode);
    assert_eq!(selection.channel_id.as_deref(), Some(channel.as_str()));

    let words = format!("hello ben {}", uuid::Uuid::new_v4());
    front.call(
        front
            .core
            .send_message(channel.clone(), words.clone(), None),
    );
    let sent = window_until(&front, &channel, "the relay's OK", |w| {
        assert!(w.is_dm && w.can_send);
        w.rows
            .into_iter()
            .find(|r| r.content == words && r.delivery == Some(Delivery::Accepted))
    });
    assert!(sent.mine && sent.can_edit && sent.can_delete && !sent.can_pin);
    dm_rows(&front, "my message last in the list", |r| {
        r.peer_pubkey == ben.pubkey && r.last.as_ref().is_some_and(|l| l.mine && !l.image)
    });
    let theirs = ben.until("Ana's message at Ben", {
        let (words, ana) = (words.clone(), ana.pubkey.clone());
        move |s| {
            s.messages
                .get(&crate::nostr::nip17::conversation_id(&ana))?
                .iter()
                .find(|m| m.content == words)
                .map(|m| m.author.pubkey.clone())
        }
    });
    assert_eq!(theirs, ana.pubkey);

    front.call(front.core.react(sent.id.clone(), "👍".into()));
    window_until(&front, &channel, "my reaction", |w| {
        row(&w, &sent.id)
            .filter(|r| r.reactions.iter().any(|x| x.emoji == "👍" && x.mine))
            .map(|_| ())
    });
    ben.until("the reaction at Ben", {
        let (words, ana) = (words.clone(), ana.pubkey.clone());
        move |s| {
            s.messages
                .get(&crate::nostr::nip17::conversation_id(&ana))?
                .iter()
                .find(|m| m.content == words && m.reactions.iter().any(|r| r.emoji == "👍"))
                .map(|_| ())
        }
    });

    let edited = format!("edited {}", uuid::Uuid::new_v4());
    front.call(front.core.edit_message(sent.id.clone(), edited.clone()));
    window_until(&front, &channel, "my edit", |w| {
        row(&w, &sent.id)
            .filter(|r| r.content == edited && r.edited_at_millis.is_some())
            .map(|_| ())
    });
    ben.until("the edit at Ben", {
        let (edited, ana) = (edited.clone(), ana.pubkey.clone());
        move |s| {
            s.messages
                .get(&crate::nostr::nip17::conversation_id(&ana))?
                .iter()
                .find(|m| m.content == edited)
                .map(|_| ())
        }
    });

    let reply = format!("hi ana {}", uuid::Uuid::new_v4());
    ben.nostr(crate::nostr::service::NostrCmd::Send {
        peer: ana.pubkey.clone(),
        text: reply.clone(),
        reply_to: None,
        emoji: Vec::new(),
        replaces: None,
    });
    let row_with_reply = dm_rows(&front, "Ben's reply, unread, in the list", |r| {
        r.peer_pubkey == ben.pubkey && r.unread == 1 && r.preview.as_deref() == Some(&reply)
    });
    assert_eq!(row_with_reply.name, "Ben");
    assert!(!row_with_reply.last.as_ref().is_some_and(|l| l.mine));
    assert_eq!(front.call(front.core.rail()).dm_unread, 1);
    front.call(front.core.mark_read(channel.clone()));
    dm_rows(&front, "the read mark", |r| {
        r.peer_pubkey == ben.pubkey && r.unread == 0
    });
    let candidates = front.call(front.core.mention_candidates(channel.clone()));
    assert!(candidates.iter().any(|c| c.pubkey == ben.pubkey));

    front.call(front.core.delete_message(sent.id.clone()));
    window_until(&front, &channel, "my deletion", |w| {
        row(&w, &sent.id).is_none().then_some(())
    });
    ben.until("the deletion at Ben", {
        let (edited, ana) = (edited.clone(), ana.pubkey.clone());
        move |s| {
            let held = s
                .messages
                .get(&crate::nostr::nip17::conversation_id(&ana))?;
            (!held.iter().any(|m| m.content == edited)).then_some(())
        }
    });

    front.call(front.core.set_channel_muted(channel.clone(), true));
    dm_rows(&front, "the mute", |r| {
        r.peer_pubkey == ben.pubkey && r.muted
    });
    front.call(front.core.forget_dm(ben.pubkey.clone()));
    front.until(
        "the conversation forgotten",
        |core| async move { core.dms().await },
        |rows| rows.is_empty().then_some(()),
    );

    drop(ben);
    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}

fn channel_until(
    front: &Front,
    guild: &str,
    what: &str,
    found: impl Fn(&[Channel]) -> bool,
) -> Vec<Channel> {
    let guild = guild.to_string();
    front.until(
        what,
        |core| {
            let guild = guild.clone();
            async move { core.channels(guild).await }
        },
        |list| found(&list).then_some(list),
    )
}

fn member_until(
    front: &Front,
    guild: &str,
    what: &str,
    found: impl Fn(&[Member]) -> bool,
) -> Vec<Member> {
    let guild = guild.to_string();
    front.until(
        what,
        |core| {
            let guild = guild.clone();
            async move { core.members(guild).await }
        },
        |list| found(&list).then_some(list),
    )
}

fn named<'a>(list: &'a [Channel], name: &str) -> Option<&'a Channel> {
    list.iter().find(|c| c.name == name)
}

#[test]
fn an_operator_runs_channels_and_members_through_the_exported_core() {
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
    let guild = front.until(
        "the system guild after Ready",
        |core| async move { core.guilds().await },
        |guilds| guilds.into_iter().next(),
    );
    assert!(guild.can.owner && guild.can.manage_channels && guild.can.system);
    let gid = guild.id.clone();
    let pat = Peer::start(relay, "Pat");
    pat.connect(url);
    member_until(&front, &gid, "Pat in the guild", |list| {
        list.iter().any(|m| m.pubkey == pat.pubkey && m.online)
    });

    front.call(front.core.create_channel(
        gid.clone(),
        "lobby".into(),
        ChannelKind::Text,
        DividerStyle::Title,
    ));
    front.call(front.core.create_channel(
        gid.clone(),
        "secret".into(),
        ChannelKind::Voice,
        DividerStyle::Title,
    ));
    front.call(front.core.create_channel(
        gid.clone(),
        "  ".into(),
        ChannelKind::Text,
        DividerStyle::Title,
    ));
    let list = channel_until(&front, &gid, "both new channels", |list| {
        named(list, "lobby").is_some() && named(list, "secret").is_some()
    });
    let lobby = named(&list, "lobby").unwrap().id.clone();
    let secret = named(&list, "secret").unwrap().id.clone();
    let general = list
        .iter()
        .find(|c| c.kind == ChannelKind::Text && c.id != lobby)
        .expect("the guild's own text channel")
        .clone();

    front.call(front.core.update_channel(
        lobby.clone(),
        " lounge ".into(),
        Some("chat here".into()),
        None,
    ));
    channel_until(&front, &gid, "the renamed channel", |list| {
        named(list, "lounge").is_some_and(|c| c.topic.as_deref() == Some("chat here"))
    });
    // Each update carries only what it changes, so neither undoes the other.
    front.call(front.core.set_channel_read_only(lobby.clone(), true));
    channel_until(&front, &gid, "the read-only channel", |list| {
        named(list, "lounge").is_some_and(|c| c.read_only)
    });
    front.call(front.core.set_channel_markdown(lobby.clone(), true));
    channel_until(&front, &gid, "the edited channel", |list| {
        named(list, "lounge")
            .is_some_and(|c| c.topic.as_deref() == Some("chat here") && c.read_only && c.markdown)
    });
    front.call(front.core.move_channel(lobby.clone(), general.id.clone()));
    channel_until(&front, &gid, "lounge above general", |list| {
        let at = |id: &str| list.iter().position(|c| c.id == id);
        at(&lobby) < at(&general.id)
    });
    let order = front.call(front.core.channels(gid.clone()));
    let back: Vec<ChannelPosition> = order
        .iter()
        .filter(|c| c.id == lobby || c.id == general.id)
        .map(|c| ChannelPosition {
            channel_id: if c.id == lobby {
                general.id.clone()
            } else {
                lobby.clone()
            },
            position: c.position,
        })
        .collect();
    front.call(front.core.reorder_channels(gid.clone(), back));
    channel_until(&front, &gid, "general above lounge again", |list| {
        let at = |id: &str| list.iter().position(|c| c.id == id);
        at(&general.id) < at(&lobby)
    });

    assert!(pat.until("Pat sees the voice channel", {
        let secret = secret.clone();
        move |s| Some(s.channels.iter().any(|c| c.id.to_string() == secret))
    }));
    front.call(front.core.set_channel_access(
        secret.clone(),
        Some(ChannelAccess {
            roles: vec![],
            users: vec![ola.pubkey.clone()],
            visible: false,
            min_level: None,
        }),
    ));
    channel_until(&front, &gid, "the access marker", |list| {
        named(list, "secret").is_some_and(|c| c.access.is_some())
    });
    pat.until("the channel hidden from Pat (trap 30)", {
        let secret = secret.clone();
        move |s| (!s.channels.iter().any(|c| c.id.to_string() == secret)).then_some(())
    });
    front.call(front.core.set_channel_access(secret.clone(), None));
    pat.until("the channel back for Pat", {
        let secret = secret.clone();
        move |s| {
            s.channels
                .iter()
                .any(|c| c.id.to_string() == secret)
                .then_some(())
        }
    });

    front.call(front.core.select_channel(lobby.clone()));
    pat.send(ClientMessage::SendMessage {
        image_name: None,
        channel_id: general.id.parse().unwrap(),
        content: "hey @Ola".into(),
        image: None,
        image_preview: None,
        reply_to: None,
    });
    let rows = channel_until(&front, &gid, "general unread with a mention", |list| {
        list.iter()
            .any(|c| c.id == general.id && c.unread && c.mentions == 1)
    });
    assert!(!rows.iter().any(|c| c.id == lobby && c.unread));
    let tile = front
        .call(front.core.guilds())
        .into_iter()
        .find(|g| g.id == gid)
        .unwrap();
    assert!(tile.unread && tile.mentions == 1);
    front.call(front.core.set_guild_muted(gid.clone(), true));
    let tile = front
        .call(front.core.guilds())
        .into_iter()
        .find(|g| g.id == gid)
        .unwrap();
    assert!(tile.muted && !tile.unread, "a muted guild shows no unread");
    front.call(front.core.set_guild_muted(gid.clone(), false));

    core_sends(
        &front,
        ClientMessage::CreateRole {
            guild_id: gid.parse().unwrap(),
            name: "Mod".into(),
            color: Some("#ff0000".into()),
            permissions: Vec::new(),
        },
    );
    let role = front.until(
        "the new role",
        |core| {
            let gid = gid.clone();
            async move { core.roles(gid).await }
        },
        |roles| roles.into_iter().find(|r| r.name == "Mod"),
    );
    assert_eq!(role.color, Some(0xFFFF_0000));
    front.call(
        front
            .core
            .set_role(gid.clone(), pat.pubkey.clone(), role.id.clone(), true),
    );
    let list = member_until(&front, &gid, "Pat's role", |list| {
        list.iter()
            .any(|m| m.pubkey == pat.pubkey && m.roles.contains(&role.id))
    });
    // Pat's message above earned some already.
    let earned = list.iter().find(|m| m.pubkey == pat.pubkey).unwrap().xp;
    front.call(front.core.add_xp(gid.clone(), pat.pubkey.clone(), 40));
    member_until(&front, &gid, "Pat's XP", |list| {
        list.iter()
            .any(|m| m.pubkey == pat.pubkey && m.xp == earned + 40)
    });
    front.call(front.core.set_xp(gid.clone(), pat.pubkey.clone(), 7));
    let list = member_until(&front, &gid, "Pat's XP set", |list| {
        list.iter().any(|m| m.pubkey == pat.pubkey && m.xp == 7)
    });
    let pat_row = list.iter().find(|m| m.pubkey == pat.pubkey).unwrap();
    assert!(pat_row.can.kick && pat_row.can.ban && pat_row.can.adjust_xp && !pat_row.is_self);
    assert!(
        front
            .call(front.core.member_sections(gid.clone()))
            .iter()
            .any(|s| s.pubkeys.contains(&pat.pubkey))
    );

    front.call(front.core.open_profile(pat.pubkey.clone()));
    let card = front
        .call(front.core.profile_card())
        .expect("the card is open");
    assert_eq!(card.name, pat.username);
    assert!(card.roles.len() == 1 && card.roles[0].id == role.id);
    front.call(front.core.close_profile());
    assert!(front.call(front.core.profile_card()).is_none());
    let account = front.call(front.core.my_account()).expect("in a session");
    assert_eq!(
        (account.pubkey, account.name),
        (ola.pubkey.clone(), "Ola".to_string())
    );

    pat.run({
        let secret: crate::protocol::Id = secret.parse().unwrap();
        move |side| async move {
            let held = side.borrow();
            let session = held.session.as_ref().unwrap();
            crate::voice_controls::join(Peer::state(&side), session.gateway(), secret)
                .expect("admitted");
        }
    });
    member_until(&front, &gid, "Pat in a call", |list| {
        list.iter().any(|m| m.pubkey == pat.pubkey && m.in_call)
    });
    front.call(front.core.disconnect_voice(gid.clone(), pat.pubkey.clone()));
    member_until(&front, &gid, "Pat out of the call", |list| {
        list.iter().any(|m| m.pubkey == pat.pubkey && !m.in_call)
    });

    front.call(front.core.delete_channel(secret.clone()));
    front.call(front.core.delete_channel(lobby.clone()));
    channel_until(&front, &gid, "both channels gone", |list| {
        named(list, "secret").is_none() && named(list, "lounge").is_none()
    });

    front.call(front.core.kick(gid.clone(), pat.pubkey.clone()));
    member_until(&front, &gid, "Pat kicked", |list| {
        !list.iter().any(|m| m.pubkey == pat.pubkey)
    });
    pat.send(ClientMessage::JoinGuild {
        guild_id: gid.parse().unwrap(),
        accept: false,
        pow_nonce: None,
    });
    member_until(&front, &gid, "Pat back", |list| {
        list.iter().any(|m| m.pubkey == pat.pubkey)
    });
    front.call(front.core.ban(gid.clone(), pat.pubkey.clone()));
    member_until(&front, &gid, "Pat banned", |list| {
        !list.iter().any(|m| m.pubkey == pat.pubkey)
    });

    core_sends(
        &front,
        ClientMessage::CreateGuild {
            name: "Temp".into(),
            template: None,
        },
    );
    let temp = front.until(
        "the new guild",
        |core| async move { core.guilds().await },
        |guilds| guilds.into_iter().find(|g| g.name == "Temp"),
    );
    assert!(temp.can.owner && temp.can.can_delete && !temp.can.system);
    front.call(front.core.delete_guild(temp.id.clone()));
    front.until(
        "the guild deleted",
        |core| async move { core.guilds().await },
        |guilds| (!guilds.iter().any(|g| g.name == "Temp")).then_some(()),
    );

    drop(pat);
    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}

#[test]
fn a_switch_asks_first_can_be_cancelled_and_then_goes() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    let relay = front
        .runtime
        .block_on(crate::headless::tests::relay::start());
    signed_in(&front, &relay, "Sam");
    let (here, _a) = front
        .runtime
        .block_on(crate::headless_tests::start_server());
    let (there, _b) = front
        .runtime
        .block_on(crate::headless_tests::start_server());
    let ready = |front: &Front| {
        front.until(
            "Ready",
            |core| async move { core.connection().await },
            |status| (status == ConnectionStatus::Ready).then_some(()),
        )
    };
    front.call(front.core.connect_address(there.clone()));
    ready(&front);
    let there_key = front.call(front.core.session()).unwrap().server.key;
    front.call(front.core.connect_address(here));
    ready(&front);
    let here_key = front.call(front.core.session()).unwrap().server.key;
    assert_ne!(here_key, there_key);
    front.until(
        "the other server probed",
        |core| async move { core.rail().await },
        |rail| (rail.reach.get(&there_key) == Some(&ServerReach::Up)).then_some(()),
    );

    let guild = front.call(front.core.guilds()).remove(0);
    let voice = front
        .call(front.core.channels(guild.id.clone()))
        .into_iter()
        .find(|c| c.kind == ChannelKind::Voice)
        .expect("a voice channel");
    // A real join is taken back once no SFU answers, sometimes before the switch reads its cost.
    let dialing: Id = voice.id.parse().unwrap();
    front.call(front.core.run(move |inner| async move {
        inner.state()?.write().voice.force_channel(Some(dialing));
        Ok(())
    }));
    front.call(front.core.request_switch(there_key.clone(), None));
    let prompt = front.until(
        "the switch to ask",
        |core| async move { core.switch_prompt().await },
        |prompt| prompt,
    );
    assert_eq!(prompt.call_channel.as_deref(), Some(voice.name.as_str()));
    assert_eq!(
        front.call(front.core.rail()).switching_to.as_deref(),
        Some(there_key.as_str())
    );
    front.call(front.core.cancel_switch());
    assert!(front.call(front.core.switch_prompt()).is_none());
    assert!(front.call(front.core.rail()).switching_to.is_none());
    assert_eq!(
        front.call(front.core.session()).unwrap().server.key,
        here_key
    );

    front.call(front.core.request_switch(there_key.clone(), None));
    front.until(
        "the switch to ask again",
        |core| async move { core.switch_prompt().await },
        |prompt| prompt,
    );
    front.call(front.core.confirm_switch());
    front.until(
        "the other server",
        |core| async move { core.session().await },
        |session| session.filter(|s| s.server.key == there_key).map(|_| ()),
    );
    ready(&front);

    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}

#[test]
fn a_gated_guild_asks_and_its_rules_are_accepted_through_the_exported_core() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    let relay = front
        .runtime
        .block_on(crate::headless::tests::relay::start());
    signed_in(&front, &relay, "Newcomer");
    let op = Peer::start(relay, "Op");
    let (url, _server) = front
        .runtime
        .block_on(crate::headless_tests::start_server_with(
            [op.pubkey.clone()].into(),
        ));
    op.connect(url.clone());
    op.send(ClientMessage::CreateGuild {
        name: "Home".into(),
        template: None,
    });
    let home = op.until("the operator's new guild", |s| {
        s.guilds.iter().find(|g| g.name == "Home").map(|g| g.id)
    });
    op.send(ClientMessage::SetJoinGate {
        guild_id: home,
        gate: crate::protocol::JoinGate::Rules,
        rules: Some("Be kind.".into()),
    });
    op.until("the gate", move |s| {
        s.guilds
            .iter()
            .any(|g| g.id == home && g.join_gate == crate::protocol::JoinGate::Rules)
            .then_some(())
    });
    op.send(ClientMessage::SetDefaultGuild {
        guild_id: Some(home),
    });
    op.until("the default", move |s| {
        (s.default_guild == Some(home)).then_some(())
    });

    front.call(front.core.connect_address(url));
    let prompt = front.until(
        "the rules",
        |core| async move { core.rules_prompt().await },
        |prompt| prompt,
    );
    assert_eq!(prompt.rules, "Be kind.");
    assert_eq!(prompt.guild_name.as_deref(), Some("Home"));
    assert!(
        !front
            .call(front.core.guilds())
            .iter()
            .any(|g| g.id == home.to_string()),
        "not a member before accepting"
    );
    front.call(front.core.accept_rules());
    assert!(front.call(front.core.rules_prompt()).is_none());
    front.until(
        "the guild joined",
        |core| async move { core.guilds().await },
        |guilds| {
            guilds
                .iter()
                .any(|g| g.id == home.to_string())
                .then_some(())
        },
    );

    drop(op);
    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}

fn picture_file(dir: &std::path::Path, name: &str, shade: u8) -> String {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    image::RgbaImage::from_pixel(16, 16, image::Rgba([shade, 40, 90, 255]))
        .save(&path)
        .unwrap();
    path.display().to_string()
}

fn newest_row(
    front: &Front,
    channel: &str,
    what: &str,
    found: impl Fn(&MessageRow) -> bool,
) -> MessageRow {
    window_until(front, channel, what, |w| {
        w.rows.into_iter().rev().find(|r| found(r))
    })
}

#[test]
fn pictures_files_gifs_and_stickers_go_through_the_exported_core() {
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
    front.call(front.core.connect_address(url));
    let guild = front.until(
        "a guild after Ready",
        |core| async move { core.guilds().await },
        |guilds| guilds.into_iter().next(),
    );
    let channel = front
        .call(front.core.select_guild(guild.id.clone()))
        .expect("the default channel");
    let files = front.dir.join("picked");

    let photo = picture_file(&files, "photo.png", 200);
    let draft = front.call(front.core.prepare_attachment(
        channel.clone(),
        photo.clone(),
        None,
        true,
    ));
    assert!(draft.image && draft.bytes > 0 && draft.name.is_none());
    front.call(
        front
            .core
            .send_attachment(channel.clone(), "look".into(), None, draft, false),
    );
    let sent = newest_row(&front, &channel, "the picture", |r| {
        r.image.as_ref().is_some_and(|i| !i.upload_pending)
    });
    let media = sent.image.unwrap().media;
    assert!(media.starts_with("media:"), "{media}");
    let preview = front.call(front.core.media(media.clone()));
    assert!(preview.is_some_and(|bytes| !bytes.is_empty()));
    let original = front.call(front.core.original_media(media.clone()));
    assert!(original.is_some_and(|bytes| !bytes.is_empty()));
    assert!(
        front.call(front.core.cached_media(media)).is_none(),
        "never fetched through this server"
    );

    std::fs::write(files.join("notes.txt"), b"some notes").unwrap();
    let notes = files.join("notes.txt").display().to_string();
    let draft = front.call(
        front
            .core
            .prepare_attachment(channel.clone(), notes, None, false),
    );
    assert_eq!(
        (draft.name.as_deref(), draft.bytes),
        (Some("notes.txt"), 10)
    );
    front.call(
        front
            .core
            .send_attachment(channel.clone(), String::new(), None, draft, false),
    );
    let filed = newest_row(&front, &channel, "the file", |r| r.attachment.is_some());
    let file = filed.attachment.unwrap();
    assert_eq!((file.name.as_str(), file.bytes), ("notes.txt", 10));
    assert_eq!(
        front.call(front.core.original_media(file.media)).as_deref(),
        Some(&b"some notes"[..])
    );

    front.call(front.core.send_gif(channel.clone(), "abc123".into(), None));
    newest_row(&front, &channel, "the GIF", |r| {
        r.gif.as_deref() == Some(crate::giphy::embed_url("abc123").as_str())
    });

    front.call(front.core.refresh_stickers());
    let shelf = front.call(front.core.stickers());
    assert_eq!(shelf.guild_id.as_deref(), Some(guild.id.as_str()));
    assert!(shelf.can_manage);
    let wave = picture_file(&files, "wave.png", 30);
    let unnamed = front.ask(
        front
            .core
            .create_sticker(guild.id.clone(), " ".into(), wave.clone()),
    );
    assert!(matches!(unnamed, Err(CoreError::Failed { detail }) if detail == NAME_MISSING));
    front.call(
        front
            .core
            .create_sticker(guild.id.clone(), "wave".into(), wave),
    );
    let sticker = front.until(
        "the new sticker",
        |core| async move { core.stickers().await },
        |shelf| shelf.stickers.into_iter().find(|s| s.shortcode == "wave"),
    );
    front.call(front.core.send_sticker(channel.clone(), sticker.id.clone()));
    newest_row(&front, &channel, "the sticker", |r| {
        r.image.as_ref().is_some_and(|i| i.sticker)
    });
    front.call(front.core.delete_sticker(guild.id.clone(), sticker.id));
    front.until(
        "the sticker gone",
        |core| async move { core.stickers().await },
        |shelf| shelf.stickers.is_empty().then_some(()),
    );

    let picture = std::fs::read(picture_file(&files, "lp.png", 90)).unwrap();
    core_sends(
        &front,
        ClientMessage::CreateGuildEmoji {
            guild_id: guild.id.parse().unwrap(),
            shortcode: "lp".into(),
            image: crate::chat_image::data_url("image/png", &picture),
        },
    );
    let emoji = window_until(&front, &channel, "the guild's emoji", |w| {
        w.custom_emoji.into_iter().find(|e| e.shortcode == "lp")
    });
    assert_eq!(emoji.guild_id.as_deref(), Some(guild.id.as_str()));
    assert!(front.call(front.core.media(emoji.media.clone())).is_some());
    front.call(
        front
            .core
            .save_emoji("mine".into(), emoji.media.clone(), guild.id.clone()),
    );
    let saved = window_until(&front, &channel, "the saved name", |w| {
        w.custom_emoji
            .into_iter()
            .find(|e| e.saved_as.as_deref() == Some("mine"))
    });
    assert_eq!(saved.media, emoji.media);
    front.call(front.core.note_emoji_used(":lp:".into()));
    assert_eq!(front.call(front.core.recent_emoji())[0], ":lp:");
    front.call(front.core.remove_saved_emoji(emoji.media));
    window_until(&front, &channel, "the saved emoji removed", |w| {
        w.custom_emoji
            .iter()
            .all(|e| e.saved_as.is_none())
            .then_some(())
    });

    assert!(!front.call(front.core.voice()).soundboard_open);
    front.call(front.core.toggle_soundboard());
    assert!(front.call(front.core.voice()).soundboard_open);
    let groups = front.core.unicode_emoji();
    assert!(groups.iter().any(|e| e.group == EmojiGroup::Flags));

    front.core.shutdown();
    assert_eq!(*locked(&TASKS_AT_STOP), Some(0), "tasks outlived the core");
}
