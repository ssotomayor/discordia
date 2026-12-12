//! A signed-in account at Home, as `AccountView` runs it, without Dioxus. A server
//! session (gateway, voice, `Leaving`) is the next layer and binds to `handoff`.

use std::time::Duration;

use tokio::sync::{mpsc, watch};

use crate::account_state as effects;
use crate::agents::Agents;
use crate::bookmarks::{self, Bookmarks};
use crate::i18n::Language;
use crate::identity::Identity;
use crate::nostr::service::{NostrCmd, NostrTx, spawn_nostr};
use crate::push::registration::RelayClient;
use crate::service_task::{self, Owner, Task};
use crate::settings::ClientSettings;
use crate::state::AppState;
use crate::store::{Store, StoreOwner};
use crate::voice_handoff::Bridge;

const STOP_PATIENCE: Duration = Duration::from_secs(5);

pub(crate) struct Config {
    pub settings: ClientSettings,
    /// `None` keeps this install off the push relay, as a build without one.
    pub push_relay: Option<RelayClient>,
}

impl Config {
    pub(crate) fn load() -> Self {
        Self {
            settings: crate::settings::load_or_default(),
            push_relay: crate::push::relay(),
        }
    }
}

pub(crate) struct Account {
    identity: Identity,
    push_relay: Option<RelayClient>,
    settings: Store<ClientSettings>,
    state: Store<AppState>,
    nostr: NostrTx,
    bookmarks: Bookmarks,
    agents: Agents,
    handoff: Bridge,
    #[cfg(target_os = "android")]
    calls: (uuid::Uuid, crate::call_notifications::Bridge),
    voice_invites: crate::voice_invites::VoiceInviteConnector,
    /// Where a voice invitation followed at Home asks its owner to connect.
    connects: Option<mpsc::UnboundedReceiver<crate::state::SessionMode>>,
    owner: Owner,
    stores: Vec<StoreOwner>,
}

impl Account {
    /// Must run inside a `LocalSet`: every task it starts is `spawn_local`.
    pub(crate) fn start(identity: Identity, config: Config) -> Self {
        crate::i18n::set_current(config.settings.language);
        let (settings, settings_owner) = Store::new(config.settings);
        let (state, state_owner) = Store::new(effects::initial_state(&settings.peek()));
        let (saved, saved_owner) = Store::new(bookmarks::State::default());
        let (agent_list, list_owner) = Store::new(crate::agents::store::load(&identity.pubkey));
        let (agent_runs, runs_owner) = Store::new(std::collections::HashMap::new());
        let owner = Owner::new();
        let handoff = Bridge::default();
        let push_relay = config.push_relay.clone();
        let (invites, invite_receiver) = mpsc::unbounded_channel();
        let (connect, connects) = mpsc::unbounded_channel();
        let (nostr, bookmarks, agents) = service_task::owned_by(owner, || {
            effects::note_saved_profile(state, identity.pubkey.clone());
            let (commands, receiver) = mpsc::unbounded_channel();
            service_task::spawn(bookmarks::serve(
                identity.pubkey.clone(),
                bookmarks::key_for(&identity),
                receiver,
                saved,
                state,
            ));
            let relays = crate::nostr::dm_relays(&settings.peek());
            let nostr = spawn_nostr(
                identity.clone(),
                relays.clone(),
                state,
                settings,
                handoff.clone(),
            );
            let agents = Agents::launch(identity.pubkey.clone(), agent_list, agent_runs);
            service_task::spawn(sync_agents(
                agents.clone(),
                identity.display_name.clone(),
                state,
                settings,
            ));
            crate::left_off::begin(state, &identity);
            let device =
                crate::push::device::start(config.push_relay.clone(), identity.clone(), relays);
            service_task::spawn(crate::push::desk::keep(state));
            let lease = crate::push::attention::start_lease(
                config.push_relay,
                identity.clone(),
                state.peek().attending(),
            );
            service_task::spawn(crate::push::tap::take(state, identity.pubkey.clone()));
            #[cfg(target_os = "android")]
            service_task::spawn(super::android::notifications(
                state,
                identity.pubkey.clone(),
                nostr.clone(),
            ));
            let watcher = Effects {
                account: identity.pubkey.clone(),
                display_name: identity.display_name.clone(),
                state,
                settings,
                nostr: nostr.clone(),
                device,
                lease,
                peers_write: None,
                memos: Memos::default(),
            };
            service_task::spawn(watcher.run(state.changes(), settings.changes()));
            service_task::spawn(crate::voice_invites::receive(
                state,
                invite_receiver,
                move |mode| {
                    let _ = connect.send(mode);
                },
            ));
            (
                nostr,
                Bookmarks {
                    state: saved,
                    commands,
                },
                agents,
            )
        });
        #[cfg(target_os = "android")]
        let calls = service_task::owned_by(owner, || {
            super::android::call_controls(state, nostr.clone())
        });
        Self {
            identity,
            push_relay,
            settings,
            state,
            nostr,
            bookmarks,
            agents,
            handoff,
            #[cfg(target_os = "android")]
            calls,
            voice_invites: crate::voice_invites::VoiceInviteConnector(invites),
            connects: Some(connects),
            owner,
            stores: vec![
                runs_owner,
                list_owner,
                saved_owner,
                state_owner,
                settings_owner,
            ],
        }
    }

    pub(crate) fn identity(&self) -> &Identity {
        &self.identity
    }

    /// As the account card's rename: the synced profile, then the key's file, then Nostr.
    pub(crate) fn rename(&mut self, name: &str) -> Result<(), String> {
        let (name, local) = crate::account_card::save_rename(&self.identity.pubkey, name)?;
        self.identity
            .set_display_name(crate::protocol::canonical_username(&name))?;
        self.nostr.send(NostrCmd::PublishProfile(local));
        self.nostr.send(NostrCmd::PublishName(name));
        Ok(())
    }

    /// As `AccountView`'s adopt effect: another device's rename becomes this key's name
    /// without being republished as ours. True when the name changed.
    pub(crate) fn adopt_synced_name(&mut self) -> bool {
        let Some(name) =
            crate::profile::synced_rename(&self.identity.pubkey, &self.identity.display_name)
        else {
            return false;
        };
        match self
            .identity
            .set_display_name(crate::protocol::canonical_username(&name))
        {
            Ok(()) => {
                self.nostr
                    .send(NostrCmd::PublishName(self.identity.display_name.clone()));
                true
            }
            Err(e) => {
                tracing::warn!(error = %e, "synced account name not applied");
                false
            }
        }
    }

    pub(crate) fn push_relay(&self) -> Option<RelayClient> {
        self.push_relay.clone()
    }

    pub(crate) fn state(&self) -> Store<AppState> {
        self.state
    }

    pub(crate) fn settings(&self) -> Store<ClientSettings> {
        self.settings
    }

    pub(crate) fn nostr(&self) -> &NostrTx {
        &self.nostr
    }

    pub(crate) fn bookmarks(&self) -> &Bookmarks {
        &self.bookmarks
    }

    pub(crate) fn agents(&self) -> &Agents {
        &self.agents
    }

    pub(crate) fn handoff(&self) -> &Bridge {
        &self.handoff
    }

    /// Where a session binds its guild call for the notification's buttons.
    #[cfg(target_os = "android")]
    pub(crate) fn calls(&self) -> &crate::call_notifications::Bridge {
        &self.calls.1
    }

    /// What a voice invitation's card sends when no session can switch for it.
    pub(crate) fn voice_invites(&self) -> &crate::voice_invites::VoiceInviteConnector {
        &self.voice_invites
    }

    /// The owner's, once: each is a session to start, as `AccountView`'s `on_connect`.
    pub(crate) fn take_connects(
        &mut self,
    ) -> Option<mpsc::UnboundedReceiver<crate::state::SessionMode>> {
        self.connects.take()
    }

    /// What `f` spawns is the account's, and ends with it.
    pub(crate) fn owned<R>(&self, f: impl FnOnce() -> R) -> R {
        service_task::owned_by(self.owner, f)
    }

    pub(crate) fn running_tasks(&self) -> usize {
        service_task::running_owned(self.owner)
    }

    /// As `AccountView` unmounting: what it holds is released, then its tasks
    /// end, and only then the stores they write go. Returns the tasks still alive.
    pub(crate) async fn stop(self) -> usize {
        crate::left_off::end(&self.identity.pubkey);
        #[cfg(target_os = "android")]
        crate::call_notifications::stop(self.calls.0);
        service_task::cancel_owned(self.owner);
        let owner = self.owner;
        let gone = async {
            while service_task::running_owned(owner) > 0 {
                tokio::task::yield_now().await;
            }
        };
        let _ = tokio::time::timeout(STOP_PATIENCE, gone).await;
        let left = service_task::running_owned(owner);
        drop(self.nostr);
        drop(self.bookmarks);
        drop(self.agents);
        drop(self.stores);
        left
    }
}

/// `use_agents`'s effect: the list, the hosted address and the DM relays, sent
/// to the service whenever one of them moves.
async fn sync_agents(
    agents: Agents,
    owner_name: String,
    state: Store<AppState>,
    settings: Store<ClientSettings>,
) {
    let (mut listed, mut written, mut saved) =
        (agents.list.changes(), state.changes(), settings.changes());
    let mut sent = None;
    let mut list_moved = true;
    loop {
        let host = crate::agents::service::self_host(&state.read());
        let relays = crate::agents::service::dm_relays(&settings.read());
        let inputs = Some((host, relays, settings.read().emoji_blob_server.clone()));
        if list_moved || inputs != sent {
            let (host, relays, blobs) = inputs.clone().unwrap_or_default();
            let list = agents.list.peek().clone();
            agents.sync(list, host, relays, blobs, owner_name.clone());
            sent = inputs;
        }
        list_moved = tokio::select! {
            changed = listed.changed() => match changed {
                Ok(()) => true,
                Err(_) => break,
            },
            changed = written.changed() => match changed {
                Ok(()) => false,
                Err(_) => break,
            },
            changed = saved.changed() => match changed {
                Ok(()) => false,
                Err(_) => break,
            },
        };
    }
}

/// `use_memo` without a scope: a value passes only when it differs from the last.
pub(super) struct Memo<T>(Option<T>);

impl<T> Default for Memo<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: PartialEq + Clone> Memo<T> {
    pub(super) fn changed(&mut self, next: T) -> Option<T> {
        if self.0.as_ref() == Some(&next) {
            return None;
        }
        self.0 = Some(next.clone());
        Some(next)
    }
}

#[derive(Default)]
struct Memos {
    language: Memo<Language>,
    avatar: Memo<crate::profile::Recoverable>,
    name: Memo<String>,
    dm_read: Memo<u64>,
    channel_read: Memo<u64>,
    read_sync: Memo<effects::ReadSync>,
    selections: Memo<Vec<crate::channel_selection::RememberedTextChannel>>,
    place: Memo<crate::left_off::Place>,
    clock: Memo<Vec<(String, i64)>>,
    guild_mates: Memo<bool>,
    standing: Memo<effects::Standing>,
    peers: Memo<crate::push::peers::Snapshot>,
    relays: Memo<Vec<String>>,
    focused: Memo<bool>,
    on_screen: Memo<Option<crate::protocol::Id>>,
    saved_emoji: Memo<Vec<crate::settings::SavedEmoji>>,
    volumes: Memo<effects::Volumes>,
}

/// The effects `AccountView` mounts, in its order, one pass per wake.
struct Effects {
    account: String,
    display_name: String,
    state: Store<AppState>,
    settings: Store<ClientSettings>,
    nostr: NostrTx,
    device: watch::Sender<Vec<String>>,
    lease: watch::Sender<bool>,
    peers_write: Option<Task>,
    memos: Memos,
}

impl Effects {
    async fn run(mut self, mut state: watch::Receiver<u64>, mut settings: watch::Receiver<u64>) {
        loop {
            self.pass();
            let woke = tokio::select! {
                changed = state.changed() => changed,
                changed = settings.changed() => changed,
            };
            if woke.is_err() {
                break;
            }
            state.borrow_and_update();
            settings.borrow_and_update();
        }
    }

    fn pass(&mut self) {
        let (mut state, settings) = (self.state, self.settings);
        let memos = &mut self.memos;
        // Each value is read in its own statement: a held read across a write panics.
        let language = settings.read().language;
        if let Some(language) = memos.language.changed(language) {
            crate::i18n::set_current(language);
        }
        let avatar = crate::profile::recoverable_avatar(&state.read(), &self.account);
        if let Some(available) = memos.avatar.changed(avatar) {
            crate::profile::recover_account_avatar(available, &self.account, state);
        }
        if let Some(name) = memos.name.changed(self.display_name.clone()) {
            self.nostr.send(NostrCmd::PublishName(name));
        }
        let revision = state.read().read_marks_revision;
        if memos.dm_read.changed(revision).is_some() {
            effects::save_dm_read_marks(state, settings);
        }
        if memos.channel_read.changed(revision).is_some() {
            effects::save_channel_read_marks(state, settings);
        }
        let sync = effects::read_sync(&state.read(), false);
        if let Some(sync) = memos.read_sync.changed(sync) {
            self.nostr.send(effects::read_marks_changed(sync));
        }
        let selections = crate::channel_selection::selections(&state.read());
        if let Some(selections) = memos.selections.changed(selections) {
            crate::channel_selection::persist(selections, state, settings);
        }
        let place = crate::left_off::place_of(&state.read());
        if let Some(place) = memos.place.changed(place) {
            crate::left_off::note_place(place);
        }
        let offsets = effects::clock_offsets(&state.read());
        if let Some(offsets) = memos.clock.changed(offsets) {
            effects::save_clock_offsets(offsets, settings);
        }
        let guild_mates = effects::has_guild_mates_to_accept(&state.read());
        if memos.guild_mates.changed(guild_mates) == Some(true) {
            state.write().accept_guild_mates();
        }
        let standing = effects::dm_standing(&state.read());
        if let Some(standing) = memos.standing.changed(standing) {
            effects::save_dm_standing(standing, settings);
        }
        let peers = crate::push::peers::snapshot(&state.read(), &self.account);
        if let Some(Some((peers, avatars))) = memos.peers.changed(peers) {
            if let Some(task) = self.peers_write.take() {
                task.cancel();
            }
            self.peers_write = Some(service_task::spawn(crate::push::peers::rewrite(
                peers, avatars,
            )));
        }
        let relays = crate::nostr::dm_relays(&settings.read());
        if let Some(relays) = memos.relays.changed(relays) {
            crate::push::replace(&self.device, relays);
        }
        let focused = state.read().attending();
        if let Some(focused) = memos.focused.changed(focused) {
            crate::push::replace(&self.lease, focused);
        }
        let on_screen = state.read().unread_on_screen();
        if let Some(on_screen) = memos.on_screen.changed(on_screen) {
            effects::read_on_screen(state, on_screen);
        }
        let saved = state.read().saved_emoji.clone();
        if let Some(saved) = memos.saved_emoji.changed(saved) {
            effects::save_saved_emoji(saved, settings);
        }
        let volumes = effects::volumes(&state.read());
        if let Some(volumes) = memos.volumes.changed(volumes) {
            effects::save_volumes(volumes, settings);
        }
    }
}
