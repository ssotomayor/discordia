//! Drives `Core` as Kotlin will: from another thread, through the exported calls only.

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::*;

const PATIENCE: Duration = Duration::from_secs(30);

/// A core is one per process, and the tests in this binary run in parallel.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

struct Host {
    dir: PathBuf,
}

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
        Err("no vault in a test host".into())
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
        let changes = Arc::new(Changes::default());
        let core = Core::new(Arc::new(Host { dir: dir.clone() }), changes.clone()).expect("core");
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

    fn call<T>(&self, call: impl Future<Output = Answer<T>>) -> T {
        self.runtime
            .block_on(call)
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
    row.content.iter().filter_map(|n| n.text.clone()).collect()
}

#[test]
fn a_front_end_signs_in_connects_and_chats_through_the_exported_core() {
    let _one = locked(&ONE_AT_A_TIME);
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
    let refused = front
        .runtime
        .block_on(front.core.confirm_identity(draft.clone(), "  ".into()));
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
        sent.content.iter().any(|n| n.kind == NodeKind::Bold),
        "{:?}",
        sent.content
    );
    let bold = sent
        .content
        .iter()
        .find(|n| n.kind == NodeKind::Bold)
        .unwrap();
    assert_eq!(
        sent.content[bold.first_child as usize].text.as_deref(),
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
                .filter(|r| r.edited && !r.edit_pending && text_of(r) == "edited now")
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
    let after = front.runtime.block_on(front.core.guilds());
    assert!(matches!(after, Err(CoreError::Failed { detail }) if detail == STOPPED));
}

#[test]
fn a_second_core_waits_for_the_first_to_shut_down() {
    let _one = locked(&ONE_AT_A_TIME);
    let first = Front::start();
    let second = Core::new(
        Arc::new(Host {
            dir: first.dir.clone(),
        }),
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

struct Vault(Result<Vec<u8>, String>);

impl Platform for Vault {
    fn config_dir(&self) -> String {
        String::new()
    }
    fn cache_dir(&self) -> String {
        String::new()
    }
    fn system_language(&self) -> String {
        String::new()
    }
    fn vault_passphrase(&self) -> Result<Vec<u8>, CoreError> {
        self.0.clone().map_err(CoreError::from)
    }
}

#[test]
fn a_vault_passphrase_is_taken_only_as_android_made_it() {
    let hex = "0123456789abcdef".repeat(4);
    let taken = passphrase_from(&Vault(Ok(hex.clone().into_bytes()))).unwrap();
    assert_eq!(taken.as_str(), hex);
    for bad in [hex.to_uppercase(), hex[1..].to_string(), String::new()] {
        assert!(passphrase_from(&Vault(Ok(bad.into_bytes()))).is_err());
    }
    let missing = passphrase_from(&Vault(Err("The Android Keystore key is missing.".into())));
    assert_eq!(missing.unwrap_err(), "The Android Keystore key is missing.");
}

// No core here: one sets the process's folders, which other tests in this binary read.
#[test]
fn the_platform_wakes_the_sockets_as_the_jni_natives_did() {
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
    let _one = locked(&ONE_AT_A_TIME);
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
