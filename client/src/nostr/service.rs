//! The Nostr DM service: one task, owning the relay pool, feeding `AppState`.
//!
//! Shaped like `net::spawn_gateway` deliberately — a task that owns a
//! connection and mutates the same `Store<AppState>` the UI renders, with a
//! command channel for the other direction. A reader who understands one
//! understands the other.
//!
//! **Direct messages no longer touch the gateway.** Nothing here goes near the
//! server: the conversation lives on relays, so it survives changing servers,
//! self-hosting, or the host deleting its database. That is the whole reason
//! this exists.
//!
//! ## Fitting Nostr into a UI built for channels
//!
//! The DM surface was written against `dms: Vec<DmInfo>` and
//! `messages: HashMap<Id, Vec<Message>>`, both keyed by `Uuid`. Nostr has no
//! Uuids — a conversation is identified by the other person's pubkey and a
//! message by a 32-byte event id. Rather than rewrite every DM view, both are
//! *derived*: `conversation_id` hashes the peer's pubkey into a stable Uuid,
//! and `message_id` does the same for an event id. Deterministic, so the same
//! conversation is the same Uuid on every launch and every device, and the
//! mapping back to the real event id is kept in `AppState::nostr_event_ids`
//! for replies.

use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use super::outbox::{Draft, Effect, Input, Kind, Outbox, Wraps};
use super::relay::{Filter, RelayEvent, RelayPool};
use super::{event, metadata, nip02, nip17, nip51, nip59, profile, read_marks, xp};
use crate::identity::Identity;
use crate::protocol::{Id, Message, User};
use crate::service_task::spawn;
use crate::state::{AppState, DmInfo};
use crate::store::{Store, prelude::*};

/// What the UI asks the service to do.
pub enum NostrCmd {
    Image {
        peer: String,
        server: String,
        data_url: String,
        file_name: Option<String>,
        text: String,
        /// The NIP-30 tags for the custom emoji in `text`.
        emoji: Vec<(String, String)>,
        reply_to: Option<String>,
        view_once: bool,
        queued: tokio::sync::oneshot::Sender<Result<(), String>>,
        permit: tokio::sync::OwnedSemaphorePermit,
    },
    CancelImage {
        message_id: Id,
    },
    Call(crate::features::dm_call_actor::Action),
    Retry {
        message_id: Id,
    },
    React {
        channel_id: Id,
        message_id: Id,
        emoji: String,
        /// The NIP-30 url of a `:code:` reaction.
        picture: Option<String>,
    },
    /// Edit an existing direct message and publish the update.
    Edit {
        channel_id: Id,
        message_id: Id,
        text: String,
        emoji: Vec<(String, String)>,
    },
    /// Delete a direct message and publish the deletion. Ours, or a view-once
    /// picture sent to us: opening one is deleting it for both.
    Delete {
        channel_id: Id,
        message_id: Id,
    },
    /// Send `text` to `peer`, optionally answering a message. `emoji` are
    /// the NIP-30 tags for the custom emoji in `text`.
    Send {
        peer: String,
        text: String,
        reply_to: Option<String>,
        emoji: Vec<(String, String)>,
        /// The `Hold` this message takes the place of.
        replaces: Option<String>,
    },
    /// Show a message with the pending clock before it can be built: a DM's
    /// id hashes its emoji tags, and those wait on the pictures' upload.
    Hold {
        key: String,
        peer: String,
        text: String,
        reply_to: Option<String>,
        emoji: Vec<(String, String)>,
    },
    /// Make sure a conversation with `peer` exists in the list, and select it.
    Open {
        peer: String,
    },
    /// Fetch history older than any held, for the conversation `channel_id`.
    LoadEarlier {
        channel_id: Id,
    },
    /// Add or remove a contact, and publish the whole replaced list.
    SetContact {
        peer: String,
        keep: bool,
    },
    /// Block or unblock a key, and publish the whole replaced mute list.
    SetMute {
        peer: String,
        mute: bool,
    },
    /// Republish the cross-server total. Sent when the ledger moves, and
    /// ignored when the number has not actually changed since the last one:
    /// kind 30078 is replaceable, so a re-send costs every relay a write.
    PublishXp(xp::GlobalXp),
    ReadMarksChanged {
        flush: bool,
    },
    /// The profile just saved on this device, for the account's other ones.
    PublishProfile(crate::profile::LocalProfile),
    PublishName(String),
    /// Look an app's manifest up on our relays, for a guild about to install it.
    FetchAppManifest {
        author: String,
    },
    /// The app blocklists a guild follows, to hand to its host.
    FetchBlocklists {
        authors: Vec<String>,
    },
    /// Gift-wrap to an app where it was just installed, on the relays its
    /// manifest names. Sent only after the host listed the install.
    TellApp {
        app: String,
        relays: Vec<String>,
        notice: crate::protocol::AppInstallNotice,
    },
}

/// Handle the UI holds.
#[derive(Clone)]
pub struct NostrTx(UnboundedSender<NostrCmd>);

impl NostrTx {
    #[cfg(test)]
    pub(crate) fn test_channel() -> Self {
        Self(unbounded_channel().0)
    }
    #[cfg(test)]
    pub(crate) fn test_channel_pair() -> (Self, tokio::sync::mpsc::UnboundedReceiver<NostrCmd>) {
        let (tx, rx) = unbounded_channel();
        (Self(tx), rx)
    }
    pub fn try_send(&self, cmd: NostrCmd) -> bool {
        self.0.send(cmd).is_ok()
    }
    pub fn send(&self, cmd: NostrCmd) {
        let _ = self.0.send(cmd);
    }
}

pub use super::nip17::conversation_id;
pub(crate) use super::nip17::message_id;

/// Start the service. Returns the handle the UI sends through.
pub fn spawn_nostr(
    identity: Identity,
    relays: Vec<String>,
    state: Store<AppState>,
    settings: Store<crate::settings::ClientSettings>,
    handoff: crate::voice_handoff::Bridge,
) -> NostrTx {
    let (tx, mut rx) = unbounded_channel::<NostrCmd>();
    let handle = NostrTx(tx);

    spawn(async move {
        let mut state = state;
        let mut settings = settings;
        let our_pubkey = identity.pubkey.clone();
        let secret = identity.secret_key();
        let (call_outgoing, mut call_signals) = unbounded_channel();
        let (record_tx, mut call_records) = unbounded_channel();
        let calls = crate::features::dm_call_actor::spawn_service(
            our_pubkey.clone(),
            state,
            call_outgoing,
            record_tx,
            handoff,
        );
        let (pool, mut events) = RelayPool::connect_with_wakeups(relays.clone(), super::wakeups());

        // No author filter: gift wraps are signed by ephemeral keys. `p` is
        // the only handle.
        pool.subscribe_resuming_whole(
            SUB_DM,
            vec![
                Filter {
                    kinds: Some(vec![nip59::KIND_GIFT_WRAP]),
                    p: Some(vec![our_pubkey.clone()]),
                    limit: Some(DM_WINDOW),
                    ..Default::default()
                },
                Filter {
                    kinds: Some(vec![
                        nip02::KIND_CONTACTS,
                        nip17::KIND_DM_RELAYS,
                        nip51::KIND_MUTE_LIST,
                    ]),
                    authors: Some(vec![our_pubkey.clone()]),
                    limit: Some(6),
                    ..Default::default()
                },
                Filter {
                    kinds: Some(vec![xp::KIND_APP_DATA]),
                    authors: Some(vec![our_pubkey.clone()]),
                    d: Some(
                        [xp::D_TAGS, profile::D_TAGS, read_marks::D_TAGS]
                            .concat()
                            .into_iter()
                            .map(str::to_string)
                            .collect(),
                    ),
                    limit: Some(6),
                    ..Default::default()
                },
            ],
            RESUME_SLACK,
            Filter {
                kinds: Some(vec![nip59::KIND_GIFT_WRAP]),
                p: Some(vec![our_pubkey.clone()]),
                limit: Some(super::older::PAGE),
                ..Default::default()
            },
        );
        let mut history = super::older::History::new(relays.clone());

        pool.publish(nip17::dm_relay_list(&secret, &relays, now()));
        // Without kind 0 two Gromi clients read each other as keys. It waits
        // for the synced profile: this device's name may be another's old one.
        let mut own_name = OwnName {
            pending: Some(identity.display_name.clone()),
            ..Default::default()
        };

        // Offline nothing else ever sets this, and your own messages then read
        // as your own truncated key. The gateway's `Ready` overwrites it with
        // the authoritative username when there is one — hence `is_none`, which
        // is what keeps this a fallback rather than a competing source.
        {
            let mut s = state.write();
            if s.self_user.is_none() {
                s.self_user = Some(User {
                    pubkey: our_pubkey.clone(),
                    username: identity.display_name.clone(),
                });
            }
        }

        // Whoever the metadata subscription currently asks about. Held so the
        // REQ is re-issued when the set grows and not on every message.
        let mut named: Vec<String> = Vec::new();
        request_names(&pool, &state, &our_pubkey, &mut named);

        let mut xp_publisher = xp::Publisher::new(xp::PUBLISH_COOLDOWN);
        // Nothing goes out before the relays have replayed (`Replay::settled`):
        // a fresh device would otherwise replace the account's marks with its own few.
        let mut marks_checked = false;
        let mut marks_publisher = read_marks::Publisher::default();
        let mut marks_held_at = i64::MIN;
        let mut marks_tick = tokio::time::interval(std::time::Duration::from_secs(15));
        marks_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        // The newest profile the relays hold or we sent them: what a relay's
        // copy must beat to be adopted, and whose pictures need no re-upload.
        let mut synced: Option<profile::SyncedProfile> = None;
        let mut xp_at: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
        let mut profile_checked = false;
        let (profile_tx, mut profile_rx) = unbounded_channel::<profile::SyncedProfile>();
        let mut routes = super::delivery::Routes::default();
        let mut senders = super::delivery::Senders::new();
        let mut outbox = Outbox::default();
        for (peer, theirs, ours) in super::delivery::load(&our_pubkey).await {
            if let Ok(rumor) = nip59::unwrap(&secret, &ours)
                && theirs
                    .tags
                    .iter()
                    .any(|tag| tag.first().is_some_and(|t| t == "p") && tag.get(1) == Some(&peer))
            {
                let is_delete = rumor.kind == nip17::KIND_DELETION;
                let is_edit = nip17::edit_target(&rumor).is_some();
                let is_reaction =
                    super::reactions::receive(&mut state.write(), &our_pubkey, &rumor);
                let history = super::call_history::open(&our_pubkey, &rumor)
                    .ok()
                    .flatten();
                let system = history.is_some() || is_delete || is_edit || is_reaction;
                if is_edit || is_delete {
                    apply_dm_change(&rumor, &our_pubkey, &mut state, &mut settings);
                }
                if let Some(record) = history {
                    insert_call_record(
                        record,
                        &rumor.pubkey,
                        &our_pubkey,
                        &mut state,
                        Source::Ours,
                        rumor.created_at,
                    );
                } else if !is_delete
                    && !is_edit
                    && !is_reaction
                    && let Ok(msg) = nip17::open_rumor(&our_pubkey, &rumor)
                    && msg.author == our_pubkey
                    && msg.peer == peer
                {
                    insert_message_with_settings(
                        &msg,
                        &our_pubkey,
                        &mut state,
                        Some(&mut settings),
                        Source::Ours,
                        false,
                    );
                }
                let id = message_id(&rumor.id);
                if let Ok(message) = nip17::open_rumor(&our_pubkey, &rumor) {
                    note_image(&rumor, &message, &mut state);
                }
                let waits = !state.peek().dm_images.contains_key(&id);
                let wraps = Wraps { peer, theirs, ours };
                outbox.recover(id, wraps, system, waits, std::time::Instant::now());
                show(&mut state, &outbox, id);
            }
        }
        let (delivery_tx, mut delivery_rx) = unbounded_channel();
        let (image_tx, mut image_rx) =
            unbounded_channel::<(String, Result<super::dm_image::Job, String>)>();
        let mut images = super::dm_image::Queue::default();
        for job in tokio::task::spawn_blocking(move || super::dm_image::load_jobs(&secret))
            .await
            .unwrap_or_default()
        {
            show_image_job(&job, &our_pubkey, &mut state, &mut outbox);
            images.jobs.insert(job.id.clone(), job);
        }
        take_pushed(&secret, &our_pubkey, &mut state, &mut settings).await;
        // A push to a process still running lands in the inbox too, and a tap
        // resumes this service rather than starting it.
        let mut resumes = crate::net::wake::Resumes::subscribe();
        let mut delivery_tick = tokio::time::interval(std::time::Duration::from_millis(100));
        delivery_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        let mut mute_changes = nip51::Changes::default();
        let mut replay = Replay::default();
        let mut catch_up = super::older::CatchUp::default();
        let catch_up_since = now() - CATCH_UP_SPAN;
        let started = std::time::Instant::now();
        let mut first_wait = Box::pin(tokio::time::sleep(REPLAY_PATIENCE));

        loop {
            // Apply local blocks immediately, but merge the relay's private tags before signing.
            if mute_changes.pending() && replay.settled(&state.peek().nostr_relays_up) {
                let mut next = state.peek().mutes.clone();
                next.created_at = now().max(next.created_at.saturating_add(1));
                pool.publish(nip51::mute_list_event(&secret, &next, next.created_at));
                state.write().set_mutes(next);
                mute_changes = nip51::Changes::default();
            }
            let syncing = replay.syncing(
                &state.peek().nostr_relays_up,
                started.elapsed() < REPLAY_PATIENCE,
            );
            if state.peek().dm_syncing != syncing {
                state.write().dm_syncing = syncing;
            }
            if !catch_up.begun() {
                let up = state.peek().nostr_relays_up.clone();
                if replay.settled(&up) && catch_up.begin(&up, std::time::Instant::now()) {
                    pool.fetch_older(
                        SUB_DM_CATCH_UP,
                        catch_up_filters(&our_pubkey, catch_up_since),
                        SUB_DM,
                    );
                }
            }
            if (!marks_checked || !profile_checked) && replay.settled(&state.peek().nostr_relays_up)
            {
                if !marks_checked {
                    marks_checked = true;
                    marks_tick.reset_immediately();
                }
                // Saved here while no relay answered, or before profiles synced.
                if !profile_checked {
                    profile_checked = true;
                    let local = crate::profile::load(&our_pubkey);
                    let synced_at = synced.as_ref().map_or(0, |s| s.updated_at);
                    let newest_name = newest_name(local.as_ref(), synced.as_ref());
                    if let Some(local) = local
                        && local.updated_at > synced_at
                    {
                        share_profile(local, synced.clone(), settings, secret, profile_tx.clone());
                    }
                    if let Some(name) = newest_name.or(own_name.pending.take()) {
                        own_name.publish(&pool, &secret, state, &our_pubkey, name);
                    }
                }
            }
            images.pump(secret, &settings.peek().blob_servers, &image_tx);
            tokio::select! {
                Some((key, result)) = image_rx.recv() => {
                    if !images.jobs.contains_key(&key) { continue; }
                    images.complete(&key);
                    let result = match result {
                        Ok(job) => {
                            images.jobs.insert(key.clone(), job.clone());
                            queue_image_message(&job, &secret, &our_pubkey, &routes, &mut outbox, &mut state).await
                        }
                        Err(error) => Err(error),
                    };
                    match result {
                        Ok(()) => {
                            if let Some(job) = images.remove(&key, &our_pubkey) {
                                release(&mut state, &mut outbox, &job.peer, &job.id);
                            }
                        }
                        Err(error) => {
                            images.failed.insert(key.clone());
                            if let Some(image) = state.write().dm_images.get_mut(&message_id(&key)) { image.upload_failed(error); }
                            advance(&mut state, &mut outbox, message_id(&key), Input::Refuse);
                        }
                    }
                }
                cmd = rx.recv() => match cmd {
                    Some(NostrCmd::Image { peer, server, data_url, file_name, text, emoji, reply_to, view_once, queued, permit }) => {
                        let _permit = permit;
                        if images.jobs.len() >= super::dm_image::MAX_JOBS || !outbox.fits(2, 0) || state.peek().mutes.contains(&peer) {
                            let _ = queued.send(Err("Image queue is full or this contact is blocked. Your draft was kept.".into()));
                            continue;
                        }
                        let prepared = tokio::task::spawn_blocking(move || {
                            // `prepare` drops a view-once picture's preview, so none is made.
                            let preview_data_url = (!view_once && !data_url.starts_with("data:application/octet-stream;"))
                                .then(|| crate::chat_image::preview_data_url(&data_url).ok().flatten())
                                .flatten();
                            super::dm_image::prepare(
                                &secret,
                                super::dm_image::PrepareImage {
                                    peer,
                                    server,
                                    data: data_url,
                                    file_name,
                                    preview_data_url,
                                    text,
                                    emoji,
                                    reply_to,
                                    view_once,
                                },
                            )
                        }).await;
                        match prepared {
                            Ok(Ok(job)) => {
                                show_image_job(&job, &our_pubkey, &mut state, &mut outbox);
                                images.jobs.insert(job.id.clone(), job);
                                let _ = queued.send(Ok(()));
                            }
                            other => { let error = other.ok().and_then(Result::err).unwrap_or_else(|| "Could not prepare encrypted image.".into()); let _ = queued.send(Err(error)); }
                        }
                    }
                    Some(NostrCmd::CancelImage { message_id: id }) => {
                        if let Some(key) = images.key(id) && let Some(job) = images.remove(&key, &our_pubkey) { release(&mut state, &mut outbox, &job.peer, &job.id); }
                    }
                    Some(NostrCmd::Call(action)) => {
                        if calls.send(crate::features::dm_call_actor::Command::Action(action)).is_err() {
                            state.write().error_toast = Some("Voice call service is unavailable.".into());
                        }
                    }
                    Some(NostrCmd::Hold { key, peer, text, reply_to, emoji }) => {
                        let held = nip17::ChatMessage {
                            id: key,
                            author: our_pubkey.clone(),
                            peer,
                            content: text,
                            created_at: now(),
                            reply_to,
                            emoji,
                            view_once: false,
                        };
                        insert_message_with_settings(&held, &our_pubkey, &mut state, Some(&mut settings), Source::Ours, false);
                        let id = message_id(&held.id);
                        let nip17::ChatMessage { id: key, peer, content: text, reply_to, emoji, .. } = held;
                        outbox.hold(id, key, Draft { peer, text, reply_to, emoji });
                        show(&mut state, &outbox, id);
                    }
                    Some(NostrCmd::React { channel_id, message_id: mid, emoji, picture }) => {
                        let custom = super::reactions::custom_code(&emoji).is_some();
                        if !custom && !super::reactions::valid_emoji(&emoji) { continue; }
                        let picture = picture.filter(|url| custom && super::reactions::valid_picture(url));
                        let target = {
                            let s = state.peek();
                            s.dm_of(channel_id).and_then(|dm| {
                                let message = s.messages.get(&channel_id)?.iter().find(|message| message.id == mid)?;
                                let id = s.nostr_event_ids.get(&mid)?.clone();
                                let added = !message.reactions.iter().any(|reaction| reaction.emoji == emoji && reaction.users.contains(&our_pubkey));
                                let ts = s.dm_reactions.next_time(channel_id, mid, &our_pubkey, &emoji, now());
                                Some((dm.other_pubkey.clone(), id, added, ts))
                            })
                        };
                        let Some((peer, target, added, ts)) = target else {
                            state.write().error_toast = Some(crate::i18n::text("This message is still sending. Try reacting again in a moment.", &[]));
                            continue;
                        };
                        if custom && added && picture.is_none() { continue; }
                        if !outbox.fits(1, 0) {
                            state.write().error_toast = Some("Too many pending messages to react.".into());
                            continue;
                        }
                        let rumor = super::reactions::rumor(&our_pubkey, &peer, &target, &emoji, picture.as_deref(), added, ts);
                        match nip17::wrap_both(&secret, &peer, &rumor, ts) {
                            Ok((theirs, ours)) => {
                                let id = message_id(&rumor.id);
                                let due = routes.ready_at(&peer, std::time::Instant::now());
                                outbox.queue(id, Wraps { peer, theirs, ours }, Kind::System { attempts: 0 }, due, true);
                                show(&mut state, &outbox, id);
                                if let Err(error) = super::delivery::persist(&our_pubkey, &outbox).await {
                                    state.write().error_toast = Some(format!("Could not save pending messages: {error}"));
                                }
                                super::reactions::receive(&mut state.write(), &our_pubkey, &rumor);
                            }
                            Err(error) => state.write().error_toast = Some(format!("Not sent — {error}")),
                        }
                    }
                    Some(NostrCmd::Edit { channel_id, message_id: mid, text, emoji }) => {
                        let peer = state.peek().dm_of(channel_id).map(|d| d.other_pubkey.clone());
                        let original_rumor_id = state.peek().nostr_event_ids.get(&mid).cloned();
                        if let (Some(peer), Some(orig_id)) = (peer, original_rumor_id) {
                            let previous = state.peek().messages.get(&channel_id)
                                .and_then(|messages| messages.iter().find(|m| m.id == mid && m.author.pubkey == our_pubkey))
                                .map(|m| m.edited_at);
                            // A held message has no event yet for an edit to name.
                            let Some(previous) = previous.filter(|_| outbox.held(mid).is_none()) else { continue; };
                            if !outbox.fits(1, 0) { state.write().error_toast = Some("Too many pending messages to edit.".into()); continue; }
                            let ts = next_dm_edit_time(previous, now());
                            let rumor = nip17::chat_edit_rumor(&our_pubkey, &peer, &orig_id, &text, &emoji, ts);
                            match nip17::wrap_both(&secret, &peer, &rumor, ts) {
                                Ok((theirs, ours)) => {
                                    let edited_at = chrono::DateTime::from_timestamp(ts, 0);
                                    state.write().apply_message_edit(channel_id, mid, text, edited_at);
                                    state.write().dm_edit_versions.insert(mid, (ts, rumor.id.clone()));
                                    if emoji.is_empty() { state.write().dm_emoji.remove(&mid); }
                                    else { state.write().dm_emoji.insert(mid, emoji); }
                                    let id = message_id(&rumor.id);
                                    let due = routes.ready_at(&peer, std::time::Instant::now());
                                    outbox.queue(id, Wraps { peer, theirs, ours }, Kind::System { attempts: 0 }, due, true);
                                    show(&mut state, &outbox, id);
                                    if let Err(error) = super::delivery::persist(&our_pubkey, &outbox).await {
                                        state.write().error_toast = Some(format!("Could not save pending messages: {error}"));
                                    }
                                }
                                Err(e) => {
                                    state.write().error_toast = Some(format!("Not sent — {e}"));
                                }
                            }
                        }
                    }
                    Some(NostrCmd::Delete { channel_id, message_id: mid }) => {
                        if let Some(key) = images.key(mid) {
                            if let Some(job) = images.remove(&key, &our_pubkey) { release(&mut state, &mut outbox, &job.peer, &job.id); }
                            continue;
                        }
                        // Never sent, so nothing to retract; its `Send` finds the hold gone and drops.
                        if let Some((key, peer)) = outbox.held(mid).map(|(key, draft)| (key.to_owned(), draft.peer.clone())) {
                            release(&mut state, &mut outbox, &peer, &key);
                            continue;
                        }
                        let peer = state.peek().dm_of(channel_id).map(|d| d.other_pubkey.clone());
                        let original_rumor_id = state.peek().nostr_event_ids.get(&mid).cloned();
                        if let (Some(peer), Some(orig_id)) = (peer, original_rumor_id) {
                            let is_image = state.peek().dm_images.contains_key(&mid);
                            let once = state.peek().dm_images.get(&mid).is_some_and(|image| image.descriptor.view_once);
                            if !once && !state.peek().messages.get(&channel_id).is_some_and(|messages| messages.iter().any(|m| m.id == mid && m.author.pubkey == our_pubkey)) { continue; }
                            if once {
                                // Gone here whether or not the word gets out: it must not open twice.
                                state.write().delete_message_locally(channel_id, mid);
                                state.write().dm_deleted_ids.insert(orig_id.clone());
                                let mut next = settings.peek().clone();
                                next.delete_dm_message(&orig_id);
                                settings.set(next.clone());
                                crate::settings::save(&next);
                            }
                            if !outbox.fits(1, 0) { state.write().error_toast = Some("Too many pending messages to delete.".into()); continue; }
                            let ts = now();
                            let mut rumor = nip17::chat_deletion_rumor(&our_pubkey, &peer, &orig_id, ts);
                            if is_image {
                                for tag in &mut rumor.tags { if tag.first().is_some_and(|t| t == "k") { tag[1] = super::dm_image::KIND.to_string(); } }
                                rumor = event::rumor(&our_pubkey, ts, nip17::KIND_DELETION, rumor.tags, rumor.content);
                            }
                            match nip17::wrap_both(&secret, &peer, &rumor, ts) {
                                Ok((theirs, ours)) => {
                                    outbox.withdraw(mid);
                                    state.write().delete_message_locally(channel_id, mid);
                                    state.write().dm_deleted_ids.insert(orig_id.clone());
                                    let mut next = settings.peek().clone();
                                    next.delete_dm_message(&orig_id);
                                    settings.set(next.clone());
                                    crate::settings::save(&next);

                                    let id = message_id(&rumor.id);
                                    let due = routes.ready_at(&peer, std::time::Instant::now());
                                    outbox.queue(id, Wraps { peer, theirs, ours }, Kind::System { attempts: 0 }, due, true);
                                    show(&mut state, &outbox, id);
                                    if let Err(error) = super::delivery::persist(&our_pubkey, &outbox).await {
                                        state.write().error_toast = Some(format!("Could not save pending messages: {error}"));
                                    }
                                }
                                Err(e) => {
                                    state.write().error_toast = Some(format!("Not sent — {e}"));
                                }
                            }
                        }
                    }
                    Some(NostrCmd::Send { peer, text, reply_to, emoji, replaces }) => {
                        let draft = Draft { peer, text, reply_to, emoji };
                        send_draft(draft, replaces, &secret, &our_pubkey, &routes, &mut outbox, &mut state).await;
                        // Speaking first also introduces somebody: this is the
                        // path a pasted npub takes when the composer is used
                        // before the conversation exists.
                        request_names(&pool, &state, &our_pubkey, &mut named);
                    }
                    Some(NostrCmd::Open { peer }) => {
                        open_conversation(&peer, &mut state);
                        request_names(&pool, &state, &our_pubkey, &mut named);
                    }
                    Some(NostrCmd::LoadEarlier { channel_id }) => {
                        let (held, up) = {
                            let s = state.peek();
                            (s.messages.get(&channel_id).map_or(0, Vec::len), s.nostr_relays_up.clone())
                        };
                        if history.start(channel_id, held, &up, std::time::Instant::now()) {
                            pool.fetch_older(SUB_DM_OLDER, older_filters(&our_pubkey), SUB_DM);
                        }
                        show_history(&history, &mut state);
                    }
                    Some(NostrCmd::Retry { message_id }) => {
                        let Some(change) = advance(&mut state, &mut outbox, message_id, Input::Retry) else { continue; };
                        if change.effect != Effect::Resubmit {
                            request_names(&pool, &state, &our_pubkey, &mut Vec::new());
                        } else if let Some(key) = images.key(message_id) {
                            images.retry(&key, settings.peek().dm_blob_server.as_deref());
                            if let Some(image) = state.write().dm_images.get_mut(&message_id) { image.retry_upload(); }
                        } else if let Some((key, draft)) = outbox.held(message_id).map(|(key, draft)| (key.to_owned(), draft.clone())) {
                            send_draft(draft, Some(key), &secret, &our_pubkey, &routes, &mut outbox, &mut state).await;
                        }
                    }
                    Some(NostrCmd::SetContact { peer, keep }) => {
                        // Read-modify-write, never append: kind 3 is
                        // replaceable, so publishing a partial list deletes
                        // everyone missing from it.
                        let current = state.read().contacts.clone();
                        let next = if keep {
                            current.with(nip02::Contact {
                                pubkey: peer.clone(),
                                relay: None,
                                petname: None,
                            })
                        } else {
                            current.without(&peer)
                        };
                        pool.publish(nip02::contact_list_event(&secret, &next, now()));
                        state.write().contacts = next;
                        super::call_history::reconcile(&mut state.write(), &our_pubkey, now());
                        request_names(&pool, &state, &our_pubkey, &mut named);
                    }
                    Some(NostrCmd::SetMute { peer, mute }) => {
                        mute_changes.set(peer, mute);
                        let next = mute_changes.overlay(state.peek().mutes.clone());
                        state.write().set_mutes(next);
                    }
                    Some(NostrCmd::FetchAppManifest { author }) => {
                        pool.subscribe(
                            SUB_APP,
                            vec![Filter {
                                kinds: Some(vec![crate::protocol::APP_MANIFEST_KIND as u16]),
                                authors: Some(vec![author]),
                                d: Some(crate::protocol::APP_MANIFEST_DS.map(str::to_string).to_vec()),
                                limit: Some(2),
                                ..Default::default()
                            }],
                        );
                    }
                    Some(NostrCmd::FetchBlocklists { authors }) => {
                        if !authors.is_empty() {
                            pool.subscribe(
                                SUB_BLOCKLISTS,
                                vec![Filter {
                                    kinds: Some(vec![crate::protocol::APP_BLOCKLIST_KIND as u16]),
                                    authors: Some(authors),
                                    d: Some(crate::protocol::APP_BLOCKLIST_DS.map(str::to_string).to_vec()),
                                    ..Default::default()
                                }],
                            );
                        }
                    }
                    Some(NostrCmd::TellApp { app, relays, notice }) => {
                        match gromi_nostr::app_notice::wrap(&secret, &app, &notice, now()) {
                            Ok(gift) => {
                                let delivery = senders.publish(gift, relays);
                                spawn(async move {
                                    if delivery.await != super::delivery::Delivery::Accepted {
                                        state.write().error_toast = Some("No relay took the notice telling the app where it was installed, so it will not connect by itself.".into());
                                    }
                                });
                            }
                            Err(e) => tracing::warn!(error = %e, "could not wrap the app's install notice"),
                        }
                    }
                    Some(NostrCmd::PublishName(name)) => {
                        if profile_checked {
                            own_name.publish(&pool, &secret, state, &our_pubkey, name);
                        } else {
                            own_name.pending = Some(name);
                        }
                    }
                    Some(NostrCmd::ReadMarksChanged { flush }) => {
                        if marks_checked {
                            if flush {
                                marks_publisher.flush();
                            }
                            marks_tick.reset_immediately();
                        }
                    }
                    Some(NostrCmd::PublishProfile(local)) => {
                        share_profile(local, synced.clone(), settings, secret, profile_tx.clone());
                    }
                    Some(NostrCmd::PublishXp(total)) => {
                        if state.read().global_xp.get(&our_pubkey) != Some(&total) {
                            state.write().global_xp.insert(our_pubkey.clone(), total);
                        }
                        if let Some(total) = xp_publisher.offer(total, std::time::Instant::now()) {
                            pool.publish(xp::xp_event(&secret, &total, now()));
                        }
                    }
                    None => break,
                },
                record = call_records.recv() => {
                    if let Some(record) = record {
                        insert_call_record(record.clone(), &our_pubkey, &our_pubkey, &mut state, Source::Ours, now());
                        if !outbox.fits(1, 0) {
                            state.write().error_toast = Some("Too many pending messages to save call history.".into());
                            continue;
                        }
                        let result = super::call_history::rumor(&our_pubkey, &record, now()).and_then(|rumor| {
                            let peer = record.peer(&our_pubkey).ok_or("Invalid call participants")?.to_owned();
                            let (theirs, ours) = nip17::wrap_both(&secret, &peer, &rumor, now())?;
                            Ok((message_id(&rumor.id), Wraps { peer, theirs, ours }))
                        });
                        match result {
                            Ok((id, wraps)) => {
                                outbox.queue(id, wraps, Kind::System { attempts: 0 }, std::time::Instant::now(), true);
                                if let Err(error) = super::delivery::persist(&our_pubkey, &outbox).await {
                                    outbox.withdraw(id);
                                    state.write().error_toast = Some(format!("Could not save call history: {error}"));
                                }
                                show(&mut state, &outbox, id);
                            }
                            Err(error) => state.write().error_toast = Some(error),
                        }
                    }
                }
                _ = tokio::time::sleep(std::time::Duration::from_secs(
                    super::call_history::next_expiry(&state.peek()).map(|at| at.saturating_sub(now()).max(0) as u64).unwrap_or(3600)
                )), if super::call_history::next_expiry(&state.peek()).is_some() => {
                    super::call_history::expire(&mut state.write(), &our_pubkey, now());
                }
                outgoing = call_signals.recv() => {
                    if let Some((peer, signal)) = outgoing {
                        let wrap = super::calls::rumor(&our_pubkey, &peer, &signal)
                            .and_then(|rumor| nip59::wrap_with_expiration(&secret, &peer, &rumor, now(), Some(super::calls::relay_expiration(signal.sent_at))));
                        match wrap {
                            Ok(wrap) => {
                                let published = senders.publish_call(wrap, routes.targets(&peer, &relays), signal.sent_at + super::calls::TTL);
                                let calls = calls.clone();
                                spawn(async move {
                                    let accepted = published.await == super::delivery::Delivery::Accepted;
                                    if !accepted {
                                        tracing::warn!(call_id = %signal.call_id, "DM call signal was not accepted by any recipient relay");
                                    }
                                    if calls.send(crate::features::dm_call_actor::Command::Published { call_id: signal.call_id, accepted }).is_err() {
                                        tracing::debug!("Call ended before relay publication completed");
                                    }
                                });
                            }
                            Err(error) => {
                                state.write().error_toast = Some(error);
                                if calls.send(crate::features::dm_call_actor::Command::Published { call_id: signal.call_id, accepted: false }).is_err() {
                                    tracing::debug!("Call service stopped");
                                }
                            }
                        }
                    }
                }
                _ = delivery_tick.tick(), if outbox.queued() => {
                    for (id, wraps) in outbox.dispatch(std::time::Instant::now()) {
                        show(&mut state, &outbox, id);
                        let delivery = senders.publish_dm(wraps.theirs, routes.targets(&wraps.peer, &relays));
                        let result_tx = delivery_tx.clone();
                        pool.publish(wraps.ours);
                        spawn(async move {
                            let _ = result_tx.send((id, delivery.await));
                        });
                    }
                }
                shared = profile_rx.recv() => {
                    if let Some(shared) = shared
                        && synced.as_ref().is_none_or(|s| s.updated_at <= shared.updated_at)
                    {
                        match profile::profile_event(&secret, &our_pubkey, &shared) {
                            Ok(event) => pool.publish(event),
                            Err(e) => tracing::warn!(error = %e, "could not sign the profile"),
                        }
                        synced = Some(shared);
                    }
                }
                result = delivery_rx.recv() => {
                    if let Some((id, status)) = result {
                        let answer = Input::Answer { accepted: status == super::delivery::Delivery::Accepted };
                        if advance(&mut state, &mut outbox, id, answer).is_some_and(|change| change.effect == Effect::Accepted)
                            && let Err(error) = super::delivery::persist(&our_pubkey, &outbox).await
                        {
                            state.write().error_toast = Some(format!("Could not update pending messages: {error}"));
                        }
                    }
                }
                _ = &mut first_wait, if started.elapsed() < REPLAY_PATIENCE => {}
                () = resumes.next() => {
                    take_pushed(&secret, &our_pubkey, &mut state, &mut settings).await;
                }
                _ = tokio::time::sleep_until(
                    tokio::time::Instant::from_std(replay.next_due().unwrap_or_else(std::time::Instant::now))
                ), if replay.next_due().is_some() => {
                    for relay in replay.give_up_on_overdue(std::time::Instant::now()) {
                        eprintln!("[nostr] {relay}: no end of stored events after {}s; not waiting for it", REPLAY_PATIENCE.as_secs());
                    }
                }
                _ = tokio::time::sleep_until(
                    tokio::time::Instant::from_std(catch_up.due().unwrap_or_else(std::time::Instant::now))
                ), if catch_up.due().is_some() => {
                    pool.unsubscribe(SUB_DM_CATCH_UP);
                    if catch_up.overdue(&state.peek().nostr_relays_up, std::time::Instant::now()) {
                        pool.fetch_older(SUB_DM_CATCH_UP, catch_up_filters(&our_pubkey, catch_up_since), SUB_DM);
                    }
                }
                _ = tokio::time::sleep_until(
                    tokio::time::Instant::from_std(history.due().unwrap_or_else(std::time::Instant::now))
                ), if history.due().is_some() => {
                    if let Some(done) = history.overdue(std::time::Instant::now()) {
                        pool.unsubscribe(SUB_DM_OLDER);
                        page_back(done, &mut history, &pool, &our_pubkey, &mut state);
                    }
                }
                _ = marks_tick.tick(), if marks_checked => {
                    let marks = state.peek().read_marks();
                    match marks_publisher.offer(marks, &secret, &our_pubkey, now(), std::time::Instant::now()) {
                        Ok(Some(event)) => pool.publish(event),
                        Ok(None) => {}
                        Err(e) => tracing::warn!(error = %e, "could not sign the read marks"),
                    }
                }
                _ = tokio::time::sleep_until(
                    tokio::time::Instant::from_std(xp_publisher.due_at().unwrap_or_else(std::time::Instant::now))
                ), if xp_publisher.due_at().is_some() => {
                    if let Some(total) = xp_publisher.take_due(std::time::Instant::now()) {
                        pool.publish(xp::xp_event(&secret, &total, now()));
                    }
                }
                ev = events.recv() => match ev {
                    Some(RelayEvent::Event { relay: from, subscription, event }) => match event.kind {
                        nip17::KIND_DM_RELAYS => routes.note(&event),
                        nip02::KIND_CONTACTS if event.pubkey == our_pubkey => {
                            state.write().contacts = nip02::parse_contact_list(&event);
                            super::call_history::reconcile(&mut state.write(), &our_pubkey, now());
                            request_names(&pool, &state, &our_pubkey, &mut named);
                        }
                        nip51::KIND_MUTE_LIST if event.pubkey == our_pubkey => {
                            // A relay can forge one, and the next mute would sign the
                            // forgery; a far-future one would pin itself for good.
                            if !event.verify() || event.created_at > now() + 600 {
                                continue;
                            }
                            // Relays serve stale copies of a replaceable event too.
                            if let Some(list) = nip51::parse_mute_list(&event)
                                && list.created_at > state.peek().mutes.created_at
                            {
                                state.write().set_mutes(mute_changes.overlay(list));
                            }
                        }
                        metadata::KIND_METADATA => {
                            // Anyone's, not only the people we asked about: a
                            // relay may answer another filter with one, and a
                            // name we did not ask for costs a map entry.
                            if let Some(name) = metadata::name_from(&event) {
                                // Never a plain insert: see `note_name`. A
                                // rename that lands before a slow relay's copy
                                // of the old one would otherwise be undone.
                                state.write().note_name(&event.pubkey, name, event.created_at);
                            }
                        }
                        k if u32::from(k) == crate::protocol::APP_MANIFEST_KIND
                            && event.tag("d").is_some_and(|d| crate::protocol::APP_MANIFEST_DS.contains(&d)) =>
                        {
                            let newer = state
                                .peek()
                                .relay_app_manifests
                                .get(&event.pubkey)
                                .is_none_or(|(at, _)| *at < event.created_at);
                            if newer && let Ok(json) = serde_json::to_string(&*event) {
                                state
                                    .write()
                                    .relay_app_manifests
                                    .insert(event.pubkey.clone(), (event.created_at, json));
                            }
                        }
                        k if u32::from(k) == crate::protocol::APP_BLOCKLIST_KIND
                            && event.tag("d").is_some_and(|d| crate::protocol::APP_BLOCKLIST_DS.contains(&d)) =>
                        {
                            let newer = state
                                .peek()
                                .relay_blocklists
                                .get(&event.pubkey)
                                .is_none_or(|(at, _)| *at < event.created_at);
                            if newer && let Ok(json) = serde_json::to_string(&*event) {
                                state
                                    .write()
                                    .relay_blocklists
                                    .insert(event.pubkey.clone(), (event.created_at, json));
                            }
                        }
                        profile::KIND_APP_DATA
                            if event.tag("d").is_some_and(|d| profile::D_TAGS.contains(&d)) => {
                            // A far-future copy would beat every later edit for good.
                            if event.created_at > now() + 600 {
                                continue;
                            }
                            let Some(theirs) = profile::parse_profile(&secret, &our_pubkey, &event) else {
                                continue;
                            };
                            if synced.as_ref().is_some_and(|s| s.updated_at >= theirs.updated_at) {
                                continue;
                            }
                            synced = Some(theirs.clone());
                            adopt_profile(theirs, our_pubkey.clone(), state);
                        }
                        read_marks::KIND_APP_DATA
                            if event.tag("d").is_some_and(|d| read_marks::D_TAGS.contains(&d)) => {
                            if event.created_at > now() + 600 {
                                continue;
                            }
                            let Some(theirs) = read_marks::parse_marks(&secret, &our_pubkey, &event) else {
                                continue;
                            };
                            marks_publisher.accepted(&event.id);
                            state.write().adopt_read_marks(&theirs);
                            // A stale relay's copy is not what the newest holds,
                            // so it must not stop the union going back out.
                            if event.created_at >= marks_held_at {
                                marks_held_at = event.created_at;
                                marks_publisher.note_held(theirs, event.created_at);
                            }
                        }
                        xp::KIND_APP_DATA => {
                            // Self-asserted: stored beside the key that signed
                            // it and drawn as a claim, never used to gate.
                            // Two names, so two copies per key: the older must not win.
                            let newer = xp_at.get(&event.pubkey).is_none_or(|at| *at <= event.created_at);
                            if newer && let Some(total) = xp::parse_xp(&event) {
                                xp_at.insert(event.pubkey.clone(), event.created_at);
                                state.write().global_xp.insert(event.pubkey.clone(), total);
                            }
                        }
                        nip59::KIND_GIFT_WRAP => {
                            let Ok(rumor) = nip59::unwrap(&secret, &event) else { continue; };
                            let older = subscription == SUB_DM_OLDER || subscription == SUB_DM_CATCH_UP;
                            if rumor.kind == super::calls::KIND_CALL && older {
                                continue;
                            }
                            if rumor.kind == super::calls::KIND_CALL {
                                let offset = state.peek().clock_offset(&rumor.pubkey);
                                let sender_now = super::calls::sender_now(now(), offset);
                                match super::calls::open(&rumor, &our_pubkey, sender_now) {
                                    Ok(signal) => {
                                        if matches!(signal.body, super::calls::Body::Invite) {
                                            insert_call_record(super::call_history::Record {
                                                version: 1, call_id: signal.call_id, caller: rumor.pubkey.clone(),
                                                callee: our_pubkey.clone(), started_at: signal.sent_at,
                                                outcome: super::call_history::Outcome::Started,
                                            }, &rumor.pubkey, &our_pubkey, &mut state, Source::Relay, rumor.created_at);
                                        }
                                        if calls.send(crate::features::dm_call_actor::Command::Incoming(crate::features::dm_call_actor::Incoming { author: rumor.pubkey, signal })).is_err() {
                                            tracing::debug!("Call service stopped");
                                        }
                                    }
                                    Err(reason) => tracing::warn!(%reason, clock_offset = offset, age_secs = sender_now.saturating_sub(rumor.created_at), "Rejected incoming DM call signal"),
                                }
                                continue;
                            }
                            match super::call_history::open(&our_pubkey, &rumor) {
                                Ok(Some(record)) => {
                                    insert_call_record(record, &rumor.pubkey, &our_pubkey, &mut state, Source::Relay, rumor.created_at);
                                    request_names(&pool, &state, &our_pubkey, &mut named);
                                    continue;
                                }
                                Err(error) => { tracing::warn!(%error, "Rejected call history record"); continue; }
                                Ok(None) => {},
                            }
                            let is_reaction = super::reactions::receive(&mut state.write(), &our_pubkey, &rumor);
                            if is_reaction || apply_dm_change(&rumor, &our_pubkey, &mut state, &mut settings) {
                                continue;
                            }
                            // A page of older history arrives after its relay has replayed: still backlog.
                            let live = !older && replay.live(&state.peek().nostr_relays_up, &from);
                            if let Ok(msg) = nip17::open_rumor(&our_pubkey, &rumor) {
                                insert_message_with_settings(
                                    &msg,
                                    &our_pubkey,
                                    &mut state,
                                    Some(&mut settings),
                                    Source::Relay,
                                    live,
                                );
                                note_image(&rumor, &msg, &mut state);
                            }
                            request_names(&pool, &state, &our_pubkey, &mut named);
                        }
                        _ => {}
                    },
                    Some(RelayEvent::Connected(url)) => {
                        eprintln!("[nostr] {url}: connected");
                        // A reconnect re-issues the subscriptions, so this relay
                        // is replaying again until it says otherwise.
                        replay.connected(&url, std::time::Instant::now());
                        state.write().nostr_relays_up.insert(url);
                        outbox.reconnected(std::time::Instant::now());
                    }
                    Some(RelayEvent::Disconnected { relay, why }) => {
                        // Pool retries automatically; this is the only source
                        // of the disconnect reason for status.
                        eprintln!("[nostr] {relay}: disconnected ({why}), retrying");
                        replay.disconnected(&relay);
                        state.write().nostr_relays_up.remove(&relay);
                        if let Some(done) = history.disconnected(&relay) {
                            page_back(done, &mut history, &pool, &our_pubkey, &mut state);
                        }
                        if catch_up.disconnected(&relay, &state.peek().nostr_relays_up, std::time::Instant::now()) {
                            pool.fetch_older(SUB_DM_CATCH_UP, catch_up_filters(&our_pubkey, catch_up_since), SUB_DM);
                        }
                    }
                    Some(RelayEvent::Published { relay, id, accepted, message }) => {
                        if accepted {
                            marks_publisher.accepted(&id);
                        }
                        // Publish succeeds if any relay accepts; a single
                        // rejection is not a failure but is the only signal of
                        // partial delivery.
                        if !accepted {
                            eprintln!(
                                "[nostr] {relay}: rejected event {id}{}",
                                if message.is_empty() {
                                    String::new()
                                } else {
                                    format!(" ({message})")
                                }
                            );
                        }
                    }
                    Some(RelayEvent::EndOfStored { relay, subscription, count }) => {
                        if subscription == SUB_DM_CATCH_UP {
                            if catch_up.finished(&relay, count, &state.peek().nostr_relays_up, std::time::Instant::now()) {
                                pool.fetch_older(SUB_DM_CATCH_UP, catch_up_filters(&our_pubkey, catch_up_since), SUB_DM);
                            }
                            continue;
                        }
                        if subscription == SUB_DM_OLDER {
                            if let Some(done) = history.finished(&relay, count) {
                                page_back(done, &mut history, &pool, &our_pubkey, &mut state);
                            }
                            continue;
                        }
                        if subscription != SUB_DM { continue; }
                        history.replayed(&relay, count);
                        show_history(&history, &mut state);
                        eprintln!("[nostr] {relay}: finished replaying stored events");
                        replay.finished(&relay);
                    }
                    None => break,
                },
            }
        }
    });

    handle
}

/// What a push alerted on is backlog: it is not news twice.
async fn take_pushed(
    secret: &secp256k1::SecretKey,
    our_pubkey: &str,
    state: &mut Store<AppState>,
    settings: &mut Store<crate::settings::ClientSettings>,
) {
    let account = our_pubkey.to_string();
    let pushed = tokio::task::spawn_blocking(move || {
        crate::push::inbox::take_in(&crate::identity::config_dir(), &account)
    })
    .await
    .unwrap_or_default();
    for wrap in pushed {
        if let Ok(rumor) = nip59::unwrap(secret, &wrap)
            && (rumor.kind == nip17::KIND_CHAT || rumor.kind == super::dm_image::KIND)
            && nip17::edit_target(&rumor).is_none()
            && let Ok(msg) = nip17::open_rumor(our_pubkey, &rumor)
        {
            insert_message_with_settings(
                &msg,
                our_pubkey,
                state,
                Some(settings),
                Source::Relay,
                false,
            );
            note_image(&rumor, &msg, state);
        }
    }
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn share_profile(
    local: crate::profile::LocalProfile,
    previous: Option<profile::SyncedProfile>,
    settings: Store<crate::settings::ClientSettings>,
    secret: secp256k1::SecretKey,
    done: UnboundedSender<profile::SyncedProfile>,
) {
    let server = settings.peek().emoji_blob_server.clone();
    spawn(async move {
        let previous = previous.unwrap_or_default();
        let shared =
            profile::SyncedProfile::share(local, &previous, server.as_deref(), &secret, now())
                .await;
        let _ = done.send(shared);
    });
}

fn adopt_profile(theirs: profile::SyncedProfile, our_pubkey: String, mut state: Store<AppState>) {
    spawn(async move {
        let avatar = profile::resolve(&theirs.avatar).await;
        let banner = profile::resolve(&theirs.banner).await;
        let current = crate::profile::load(&our_pubkey).unwrap_or_default();
        // Saved here while the pictures downloaded, and newer still.
        if current.updated_at >= theirs.updated_at {
            return;
        }
        let local = theirs.into_local(&current, avatar, banner);
        if let Err(e) = crate::profile::save(&our_pubkey, &local) {
            tracing::warn!(error = %e, "synced profile not saved");
            return;
        }
        let mut app = state.write();
        app.profile_synced_at = local.updated_at;
        app.note_account_profile(our_pubkey, local);
    });
}

/// The subscription carrying gift wraps and our own replaceable events.
const SUB_DM: &str = "dxf-dm";
/// One-shot pages of gift wraps older than `SUB_DM` brought.
const SUB_DM_OLDER: &str = "dxf-dm-older";
/// Gift wraps per relay at start. The DM list is built from them, so fewer drops
/// older conversations off it until someone pages back.
const DM_WINDOW: u32 = 500;
/// A wrap's stamp is up to `MAX_BACKDATE` before it was sent, so a reconnect asks
/// that far behind the newest it holds, and an hour more for clocks.
const RESUME_SLACK: i64 = nip59::MAX_BACKDATE + 3600;

/// Pages back from the start window to here: every message sent in the last
/// `MAX_BACKDATE` then holds, whatever its stamp (`older::CatchUp`).
const SUB_DM_CATCH_UP: &str = "dxf-dm-catch-up";
const CATCH_UP_SPAN: i64 = 2 * nip59::MAX_BACKDATE + 3600;

fn catch_up_filters(our_pubkey: &str, since: i64) -> Vec<Filter> {
    vec![Filter {
        kinds: Some(vec![nip59::KIND_GIFT_WRAP]),
        p: Some(vec![our_pubkey.to_string()]),
        since: Some(since),
        limit: Some(super::older::PAGE),
        ..Default::default()
    }]
}

fn older_filters(our_pubkey: &str) -> Vec<Filter> {
    vec![Filter {
        kinds: Some(vec![nip59::KIND_GIFT_WRAP]),
        p: Some(vec![our_pubkey.to_string()]),
        limit: Some(super::older::PAGE),
        ..Default::default()
    }]
}

fn show_history(history: &super::older::History, state: &mut Store<AppState>) {
    let look = history.look();
    if state.peek().dm_older != look {
        state.write().dm_older = look;
    }
}

/// A page ended: fetch another if the conversation it was for gained nothing.
fn page_back(
    done: super::older::Done,
    history: &mut super::older::History,
    pool: &RelayPool,
    our_pubkey: &str,
    state: &mut Store<AppState>,
) {
    let (held, up) = {
        let s = state.peek();
        (
            s.messages.get(&done.channel()).map_or(0, Vec::len),
            s.nostr_relays_up.clone(),
        )
    };
    if history.again(done, held, &up, std::time::Instant::now()) {
        pool.fetch_older(SUB_DM_OLDER, older_filters(our_pubkey), SUB_DM);
    }
    show_history(history, state);
}

/// The subscription carrying kind 0 for the people we can see.
///
/// Its own id because it is re-issued whenever a new peer appears, and a `REQ`
/// replays everything under the id it names — sharing `SUB_DM` would have
/// re-delivered every gift wrap each time somebody new said hello.
const SUB_NAMES: &str = "dxf-names";

/// The name from the newest profile edit on any device; `None` when that edit
/// came from a build that did not sync names.
fn newest_name(
    local: Option<&crate::profile::LocalProfile>,
    synced: Option<&profile::SyncedProfile>,
) -> Option<String> {
    match (local, synced) {
        (Some(local), Some(synced)) if synced.updated_at > local.updated_at => synced.name.clone(),
        (Some(local), _) => local.name.clone(),
        (None, synced) => synced.and_then(|s| s.name.clone()),
    }
}

#[derive(Default)]
struct OwnName {
    pending: Option<String>,
    published: String,
    at: i64,
}

impl OwnName {
    fn publish(
        &mut self,
        pool: &RelayPool,
        secret: &secp256k1::SecretKey,
        mut state: Store<AppState>,
        our_pubkey: &str,
        name: String,
    ) {
        let name = crate::protocol::canonical_username(&name);
        if name == self.published {
            return;
        }
        let observed = state
            .peek()
            .nostr_names
            .get(our_pubkey)
            .map_or(0, |(_, at)| *at);
        self.at = now().max(self.at.max(observed).saturating_add(1));
        let event = metadata::own_metadata_event(secret, &name, self.at);
        apply_own_name(&mut state.write(), our_pubkey, &name, self.at);
        self.published = name;
        pool.publish(event);
    }
}

fn apply_own_name(state: &mut AppState, pubkey: &str, name: &str, at: i64) {
    state.note_name(pubkey, name.to_owned(), at);
}

/// One app at a time: each lookup replaces the last under this id.
const SUB_APP: &str = "dxf-app";
const SUB_BLOCKLISTS: &str = "dxf-app-blocklists";

/// Most keys the name subscription will ask about at once.
///
/// A `REQ` is one frame and relays cap how large one may be; a contact list of
/// two thousand keys would get the whole filter rejected and leave us with no
/// names at all rather than most of them. Conversation peers are taken first
/// because they are the names actually on screen.
const NAME_AUTHOR_CAP: usize = 256;

/// Whose name is worth asking a relay for, in the order it matters.
///
/// Ourselves first: offline there is no gateway roster to say who we are, so
/// our own published name is the only one there is. Then the people we are
/// talking to, then the rest of the contact list — the cap bites at the far end
/// of that, which is the end nobody is looking at.
fn names_wanted(state: &AppState, our_pubkey: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let push = |pk: &str, out: &mut Vec<String>| {
        if pk.len() == 64 && !out.iter().any(|p| p == pk) {
            out.push(pk.to_string());
        }
    };
    push(our_pubkey, &mut out);
    for dm in &state.dms {
        push(&dm.other_pubkey, &mut out);
    }
    for c in &state.contacts.contacts {
        push(&c.pubkey, &mut out);
    }
    out.truncate(NAME_AUTHOR_CAP);
    out
}

/// Re-issue the name subscription if the set of people it covers has grown.
///
/// `asked` is what the standing REQ currently names. Comparing against it is
/// what keeps this off the hot path: every inbound message calls this, and all
/// but the ones that introduce somebody new return without touching a relay.
fn request_names(
    pool: &RelayPool,
    state: &Store<AppState>,
    our_pubkey: &str,
    asked: &mut Vec<String>,
) {
    let want = names_wanted(&state.read(), our_pubkey);
    if want == *asked || want.is_empty() {
        return;
    }
    *asked = want.clone();
    // No `limit`: kind 0 is replaceable, so a relay holds at most one per key
    // and the author list is the bound. A limit here would instead cap the
    // *total*, quietly starving whoever sorted last.
    pool.subscribe(
        SUB_NAMES,
        vec![
            Filter {
                kinds: Some(vec![metadata::KIND_METADATA, nip17::KIND_DM_RELAYS]),
                authors: Some(want.clone()),
                ..Default::default()
            },
            // Same authors, same reason for no `limit`: one per key per `d`.
            Filter {
                kinds: Some(vec![xp::KIND_APP_DATA]),
                authors: Some(want),
                d: Some(xp::D_TAGS.iter().map(|d| d.to_string()).collect()),
                ..Default::default()
            },
        ],
    );
}

/// Make sure the conversation exists in the list and select it. Only the
/// person opens one, so it is accepted, not a request they made themselves.
fn open_conversation(peer: &str, state: &mut Store<AppState>) {
    let cid = conversation_id(peer);
    let mut s = state.write();
    s.choose_dm(peer, Some(crate::state::DmChoice::Accepted));
    if !s.dms.iter().any(|d| d.channel_id == cid) {
        s.dms.push(DmInfo {
            channel_id: cid,
            other_pubkey: peer.to_string(),
        });
    }
    s.dm_mode = true;
    s.selected_channel = Some(cid);
    s.request_composer_focus(cid);
    if let Some(account) = s.self_user.as_ref().map(|user| user.pubkey.clone()) {
        super::call_history::reconcile(&mut s, &account, now());
    }
    s.mark_dm_read(cid);
}

/// Wraps and queues what the person wrote. A refused send leaves the `Hold` it
/// `replaces` failed with its draft, so Retry can send it again.
async fn send_draft(
    draft: Draft,
    replaces: Option<String>,
    secret: &secp256k1::SecretKey,
    our_pubkey: &str,
    routes: &super::delivery::Routes,
    outbox: &mut Outbox,
    state: &mut Store<AppState>,
) {
    let held = replaces.as_deref().map(message_id);
    if held.is_some_and(|held| outbox.held(held).is_none()) {
        return;
    }
    let refuse = |why: String, draft: Draft, outbox: &mut Outbox, state: &mut Store<AppState>| {
        state.write().error_toast = Some(why);
        if let (Some(held), Some(key)) = (held, &replaces) {
            outbox.hold(held, key.clone(), draft);
            advance(state, outbox, held, Input::Refuse);
        }
    };
    if !outbox.fits(1, usize::from(held.is_some())) {
        let why = "Too many messages await delivery. Retry a failed message first.";
        return refuse(why.into(), draft, outbox, state);
    }
    let ts = now();
    let (peer, reply_to) = (&draft.peer, draft.reply_to.as_deref());
    let rumor = nip17::chat_rumor(our_pubkey, peer, &draft.text, reply_to, &draft.emoji, ts);
    // Refused rather than sent in the clear: there is no cleartext path to fall back to.
    let (theirs, ours) = match nip17::wrap_both(secret, peer, &rumor, ts) {
        Ok(wraps) => wraps,
        Err(e) => return refuse(format!("Not sent — {e}"), draft, outbox, state),
    };
    if let Some(key) = &replaces {
        release(state, outbox, &draft.peer, key);
    }
    let Draft {
        peer,
        text,
        reply_to,
        emoji,
    } = draft;
    let msg = nip17::ChatMessage {
        id: rumor.id.clone(),
        author: our_pubkey.to_string(),
        peer: peer.clone(),
        content: text,
        created_at: ts,
        reply_to,
        emoji,
        view_once: false,
    };
    insert_message(&msg, our_pubkey, state, Source::Ours, false);
    let id = message_id(&rumor.id);
    let due = routes.ready_at(&peer, std::time::Instant::now());
    outbox.queue(id, Wraps { peer, theirs, ours }, Kind::Chat, due, true);
    show(state, outbox, id);
    if let Err(error) = super::delivery::persist(our_pubkey, outbox).await {
        state.write().error_toast = Some(format!("Could not save pending messages: {error}"));
    }
}

/// Writes a row's mark and the composer's count from the outbox, their one source.
fn show(state: &mut Store<AppState>, outbox: &Outbox, id: Id) {
    mark(state, outbox, id, outbox.shown(id));
}

fn mark(
    state: &mut Store<AppState>,
    outbox: &Outbox,
    id: Id,
    mark: Option<super::delivery::Delivery>,
) {
    let pending = outbox.pending();
    {
        let s = state.peek();
        if s.dm_delivery.get(&id) == mark.as_ref() && s.dm_pending == pending {
            return;
        }
    }
    let mut s = state.write();
    match mark {
        Some(mark) => {
            s.dm_delivery.insert(id, mark);
        }
        None => {
            s.dm_delivery.remove(&id);
        }
    }
    s.dm_pending = pending;
}

fn advance(
    state: &mut Store<AppState>,
    outbox: &mut Outbox,
    id: Id,
    input: Input,
) -> Option<super::outbox::Change> {
    let change = outbox.apply(id, input, std::time::Instant::now())?;
    mark(state, outbox, id, change.mark);
    Some(change)
}

/// Takes a held row away: its message was wrapped, or its image went out or was cancelled.
fn release(state: &mut Store<AppState>, outbox: &mut Outbox, peer: &str, key: &str) {
    outbox.withdraw(message_id(key));
    withdraw_held(state, peer, key);
    show(state, outbox, message_id(key));
}

/// How long a connected relay may go without ending its replay before the
/// others stop waiting for it.
const REPLAY_PATIENCE: std::time::Duration = std::time::Duration::from_secs(20);

/// Which relays have finished replaying the DM subscription since they
/// connected, and which ran out of patience first.
#[derive(Default)]
struct Replay {
    done: std::collections::HashSet<String>,
    due: std::collections::HashMap<String, std::time::Instant>,
    given_up: std::collections::HashSet<String>,
}

impl Replay {
    /// A reconnect re-issues the subscriptions, so the relay replays again.
    fn connected(&mut self, relay: &str, now: std::time::Instant) {
        self.disconnected(relay);
        self.due.insert(relay.to_string(), now + REPLAY_PATIENCE);
    }

    fn disconnected(&mut self, relay: &str) {
        self.done.remove(relay);
        self.due.remove(relay);
        self.given_up.remove(relay);
    }

    fn finished(&mut self, relay: &str) {
        self.due.remove(relay);
        self.given_up.remove(relay);
        self.done.insert(relay.to_string());
    }

    fn next_due(&self) -> Option<std::time::Instant> {
        self.due.values().min().copied()
    }

    fn give_up_on_overdue(&mut self, now: std::time::Instant) -> Vec<String> {
        let overdue: Vec<String> = self
            .due
            .iter()
            .filter(|(_, due)| **due <= now)
            .map(|(relay, _)| relay.clone())
            .collect();
        for relay in &overdue {
            self.due.remove(relay);
            self.given_up.insert(relay.clone());
        }
        overdue
    }

    /// Every connected relay has replayed or been given up on, and one at
    /// least replayed: having read nothing is not the account's state.
    fn settled(&self, up: &std::collections::HashSet<String>) -> bool {
        up.iter().any(|relay| self.done.contains(relay))
            && up
                .iter()
                .all(|relay| self.done.contains(relay) || self.given_up.contains(relay))
    }

    /// Before any relay connects, only while `waiting` for the first.
    fn syncing(&self, up: &std::collections::HashSet<String>, waiting: bool) -> bool {
        if up.is_empty() {
            return waiting;
        }
        up.iter().any(|relay| self.due.contains_key(relay))
    }

    /// Only an event sent moments ago says anything about its sender's clock (trap 18).
    /// A relay given up on is still replaying: what it brings is backlog.
    fn live(&self, up: &std::collections::HashSet<String>, from: &str) -> bool {
        self.done.contains(from) && self.settled(up)
    }
}

/// Where a message came from. Only a relay can be replaying deleted history;
/// what we just typed here is new by construction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Source {
    Ours,
    Relay,
}

/// Whether a delete still hides this message.
///
/// Relays replay the whole history on every launch, so a cleared conversation
/// would walk back in without this. Strictly below the mark, and never for our
/// own send: both are the same second of a delete, and dropping a message
/// someone actually sent is worse than a stale one reappearing once.
///
/// `at` is the message's time already put on our clock, which the mark is on
/// too; comparing the sender's raw stamp hid a genuinely new message for as
/// long as the two clocks were apart.
fn hidden_by_delete(s: &AppState, peer: &str, at: i64, source: Source) -> bool {
    source == Source::Relay && s.dm_cleared_at.get(peer).is_some_and(|mark| at < *mark)
}

/// How far a sender's stamp may sit from ours before we call it a clock
/// difference rather than the delivery taking a moment. Wide enough that
/// network delay and a relay holding an event never move a conversation.
const CLOCK_DEADBAND_SECS: i64 = super::calls::CLOCK_DEADBAND;

/// Re-estimate how far ahead an author's clock runs, from a message that was
/// sent moments ago.
///
/// The latest sample rather than the largest: an author who fixes their clock
/// has to be able to bring the correction back to zero. The deadband is what
/// keeps ordinary latency from rewriting a conversation on every message.
fn note_sender_clock(s: &mut AppState, author: &str, claimed: i64, seen_at: i64) {
    let sample = claimed - seen_at;
    if (sample - s.clock_offset(author)).abs() <= CLOCK_DEADBAND_SECS {
        return;
    }
    eprintln!("[nostr] {author}: clock reads {sample}s from ours; correcting");
    s.note_clock_offset(author, sample);
}

/// Inside the deadband no offset is learned, so a clock two seconds behind
/// would still file a quick reply above the question it answers. A live
/// message therefore never goes behind the newest one held: the order it
/// arrived in is the order it happened. Replayed history keeps its stamps.
fn filed_at(created_at: i64, newest_held: Option<i64>, live: bool) -> i64 {
    match newest_held {
        Some(newest)
            if live && created_at < newest && newest - created_at <= CLOCK_DEADBAND_SECS =>
        {
            newest
        }
        _ => created_at,
    }
}

/// Put a message into the conversation it belongs to, in time order.
///
/// Relays replay stored events in whatever order they like and the same message
/// arrives from several of them, so this both deduplicates and sorts rather
/// than appending.
fn withdraw_held(state: &mut Store<AppState>, peer: &str, key: &str) {
    let (cid, mid) = (conversation_id(peer), message_id(key));
    let mut s = state.write();
    if let Some(held) = s.messages.get_mut(&cid) {
        held.retain(|m| m.id != mid);
    }
    s.nostr_event_ids.remove(&mid);
    s.dm_emoji.remove(&mid);
    s.dm_images.remove(&mid);
}

fn show_image_job(
    job: &super::dm_image::Job,
    owner: &str,
    state: &mut Store<AppState>,
    outbox: &mut Outbox,
) {
    let message = nip17::ChatMessage {
        id: job.id.clone(),
        author: owner.into(),
        peer: job.peer.clone(),
        content: if job.image.is_file() {
            super::nip17::FILE_PLACEHOLDER.into()
        } else {
            super::nip17::IMAGE_PLACEHOLDER.into()
        },
        created_at: job.created_at,
        reply_to: job.reply_to.clone(),
        emoji: Vec::new(),
        view_once: job.image.view_once,
    };
    insert_message(&message, owner, state, Source::Ours, false);
    let id = message_id(&job.id);
    let channel_id = conversation_id(&job.peer);
    if !job.emoji.is_empty() {
        state.write().dm_emoji.insert(id, job.emoji.clone());
    }
    state.write().dm_images.insert(
        id,
        super::dm_image::Image::uploading(channel_id, job.image.clone(), &job.text),
    );
    outbox.hold_upload(id, job.peer.clone());
    show(state, outbox, id);
}

fn note_image(rumor: &event::Rumor, message: &nip17::ChatMessage, state: &mut Store<AppState>) {
    let id = message_id(&rumor.id);
    let channel = conversation_id(&message.peer);
    let mut s = state.write();
    if !s
        .messages
        .get(&channel)
        .is_some_and(|messages| messages.iter().any(|msg| msg.id == id))
        || s.dm_deleted_ids.contains(&rumor.id)
    {
        return;
    }
    if let Ok(descriptor) = super::dm_image::Descriptor::parse(rumor) {
        s.dm_images
            .entry(id)
            .or_insert_with(|| super::dm_image::Image::received(channel, descriptor));
    }
}

/// The picture, then its caption answering it.
fn image_rumors(job: &super::dm_image::Job, owner: &str) -> Vec<event::Rumor> {
    let rumor = job
        .image
        .rumor(owner, &job.peer, job.reply_to.as_deref(), job.created_at);
    let mut rumors = vec![rumor];
    if !job.text.is_empty() {
        rumors.push(nip17::chat_rumor(
            owner,
            &job.peer,
            &job.text,
            Some(&rumors[0].id),
            &job.emoji,
            job.created_at,
        ));
    }
    rumors
}

async fn queue_image_message(
    job: &super::dm_image::Job,
    secret: &secp256k1::SecretKey,
    owner: &str,
    routes: &super::delivery::Routes,
    outbox: &mut Outbox,
    state: &mut Store<AppState>,
) -> Result<(), String> {
    let rumors = image_rumors(job, owner);
    // The upload's own two places are already counted.
    if !outbox.fits(rumors.len(), 2) {
        return Err("Too many messages await delivery.".into());
    }
    let mut inserted = Vec::new();
    for (index, rumor) in rumors.iter().enumerate() {
        let (theirs, ours) = nip17::wrap_both(secret, &job.peer, rumor, now())?;
        let id = message_id(&rumor.id);
        let peer = job.peer.clone();
        let due = routes.ready_at(&job.peer, std::time::Instant::now());
        // Only the caption waits behind other uploads; the picture is one of them.
        if outbox.queue(id, Wraps { peer, theirs, ours }, Kind::Chat, due, index > 0) {
            inserted.push(id);
        }
    }
    if let Err(error) = super::delivery::persist(owner, outbox).await {
        for id in inserted {
            outbox.withdraw(id);
        }
        return Err(error);
    }
    for rumor in rumors {
        let message = nip17::open_rumor(owner, &rumor)?;
        insert_message(&message, owner, state, Source::Ours, false);
        note_image(&rumor, &message, state);
        show(state, outbox, message_id(&rumor.id));
    }
    Ok(())
}

fn insert_call_record(
    record: super::call_history::Record,
    author: &str,
    account: &str,
    state: &mut Store<AppState>,
    source: Source,
    published_at: i64,
) {
    let Some(peer) = record.peer(account) else {
        return;
    };
    let snapshot = state.peek();
    let created_at = record
        .started_at
        .saturating_sub(snapshot.clock_offset(&record.caller));
    if hidden_by_delete(&snapshot, peer, created_at, source) {
        return;
    }
    let at = if record.outcome == super::call_history::Outcome::Missed {
        published_at.saturating_sub(snapshot.clock_offset(author))
    } else {
        now()
    };
    drop(snapshot);
    super::call_history::merge(&mut state.write(), account, record, author, at);
}

fn next_dm_edit_time(previous: Option<chrono::DateTime<chrono::Utc>>, clock: i64) -> i64 {
    // Relay replay can reverse arrivals; consecutive local edits need distinct versions.
    previous.map_or(clock, |previous| {
        clock.max(previous.timestamp().saturating_add(1))
    })
}

fn apply_dm_change(
    rumor: &super::event::Rumor,
    our_pubkey: &str,
    state: &mut Store<AppState>,
    settings: &mut Store<crate::settings::ClientSettings>,
) -> bool {
    let deletion = rumor.kind == nip17::KIND_DELETION;
    let target = if deletion {
        nip17::deletion_target(rumor)
    } else {
        nip17::edit_target(rumor)
    };
    let Some(target) = target else {
        return deletion;
    };
    let Some(recipient) = rumor.tag("p") else {
        return true;
    };
    if rumor.pubkey != our_pubkey && recipient != our_pubkey {
        return true;
    }
    if target.len() != 64 || !target.bytes().all(|b| b.is_ascii_hexdigit()) {
        return true;
    }
    let peer = if rumor.pubkey == our_pubkey {
        recipient
    } else {
        &rumor.pubkey
    };
    let cid = conversation_id(peer);
    let mid = message_id(target);
    let mut s = state.write();
    if s.mutes.contains(peer) || s.dm_deleted_ids.contains(target) {
        return true;
    }
    let existing = s
        .messages
        .get(&cid)
        .and_then(|messages| messages.iter().find(|m| m.id == mid))
        .map(|m| (m.author.pubkey.clone(), m.edited_at));
    let key = (target.to_owned(), rumor.pubkey.clone());
    if deletion {
        if let Some((author, _)) = existing {
            // The issuer is in this conversation, or the target would not be found in it.
            let opened = s
                .dm_images
                .get(&mid)
                .is_some_and(|image| image.descriptor.view_once);
            if author != rumor.pubkey && !opened {
                return true;
            }
            s.dm_deleted_ids.insert(target.to_owned());
            s.delete_message_locally(cid, mid);
            drop(s);
            let mut next = settings.peek().clone();
            next.delete_dm_message(target);
            settings.set(next.clone());
            crate::settings::save(&next);
        } else if s.pending_dm_deletions.len() < 512 {
            s.pending_dm_deletions.insert(key);
        }
    } else {
        let Some(edited_at) = chrono::DateTime::from_timestamp(rumor.created_at, 0) else {
            return true;
        };
        let emoji = nip17::emoji_tags(rumor);
        if let Some((author, previous)) = existing {
            let version = (rumor.created_at, rumor.id.clone());
            if author != rumor.pubkey
                || previous.is_some_and(|p| p > edited_at)
                || s.dm_edit_versions
                    .get(&mid)
                    .is_some_and(|held| held >= &version)
            {
                return true;
            }
            s.dm_edit_versions.insert(mid, version);
            s.apply_message_edit(cid, mid, rumor.content.clone(), Some(edited_at));
            if emoji.is_empty() {
                s.dm_emoji.remove(&mid);
            } else {
                s.dm_emoji.insert(mid, emoji);
            }
        } else if s.pending_dm_edits.get(&key).is_none_or(|p| {
            (p.created_at, p.rumor_id.as_str()) < (rumor.created_at, rumor.id.as_str())
        }) && (s.pending_dm_edits.contains_key(&key) || s.pending_dm_edits.len() < 512)
        {
            s.pending_dm_edits.insert(
                key,
                crate::state::PendingDmEdit {
                    author: rumor.pubkey.clone(),
                    rumor_id: rumor.id.clone(),
                    content: rumor.content.clone(),
                    created_at: rumor.created_at,
                    emoji,
                },
            );
        }
    }
    true
}

fn insert_message(
    msg: &nip17::ChatMessage,
    our_pubkey: &str,
    state: &mut Store<AppState>,
    source: Source,
    live: bool,
) {
    insert_message_with_settings(msg, our_pubkey, state, None, source, live);
}

fn insert_message_with_settings(
    msg: &nip17::ChatMessage,
    our_pubkey: &str,
    state: &mut Store<AppState>,
    settings: Option<&mut Store<crate::settings::ClientSettings>>,
    source: Source,
    live: bool,
) {
    if state.peek().mutes.contains(&msg.peer) {
        return;
    }
    let cid = conversation_id(&msg.peer);
    let mid = message_id(&msg.id);
    let mut s = state.write();
    if msg.author == our_pubkey {
        s.choose_dm(&msg.peer, Some(crate::state::DmChoice::Accepted));
    }

    // A DM carries the time its sender wrote on it, and nothing keeps two
    // clocks in step: without this a peer running a minute behind has every
    // reply filed a minute above the question it answers.
    if live && source == Source::Relay && msg.author != our_pubkey {
        note_sender_clock(&mut s, &msg.author, msg.created_at, now());
    }
    let created_at = msg.created_at - s.clock_offset(&msg.author);
    let newest_held = s
        .messages
        .get(&cid)
        .and_then(|held| held.last())
        .map(|m| m.created_at.timestamp());
    let created_at = filed_at(created_at, newest_held, live || source == Source::Ours);

    if hidden_by_delete(&s, &msg.peer, created_at, source) || s.dm_deleted_ids.contains(&msg.id) {
        return;
    }

    let pending_key = (msg.id.clone(), msg.author.clone());
    // A view-once picture is also deleted by whoever it was sent to, on opening it.
    let opened = msg.view_once
        && s.pending_dm_deletions
            .iter()
            .any(|(id, by)| id == &msg.id && (by == our_pubkey || by == &msg.peer));
    let deleted = s.pending_dm_deletions.remove(&pending_key) || opened;
    s.pending_dm_deletions.retain(|(id, _)| id != &msg.id);
    let pending_edit = s
        .pending_dm_edits
        .remove(&pending_key)
        .filter(|p| p.author == msg.author);
    s.pending_dm_edits.retain(|(id, _), _| id != &msg.id);
    if deleted {
        s.dm_deleted_ids.insert(msg.id.clone());
        drop(s);
        if let Some(settings) = settings {
            let mut next = settings.peek().clone();
            next.delete_dm_message(&msg.id);
            settings.set(next.clone());
            crate::settings::save(&next);
        }
        return;
    }

    if !s.dms.iter().any(|d| d.channel_id == cid) {
        s.dms.push(DmInfo {
            channel_id: cid,
            other_pubkey: msg.peer.clone(),
        });
    }
    s.nostr_event_ids.insert(mid, msg.id.clone());
    let reply_to = msg
        .reply_to
        .as_deref()
        .and_then(|target| super::replies::quote(&s, cid, &msg.author, created_at, target));

    let fresh = s.insert_message(
        cid,
        Message {
            event_notice: None,
            level_up: None,
            poll: None,
            author_bot: false,
            edited_at: None,
            image_metadata: None,
            attachment: None,
            pinned: false,
            id: mid,
            channel_id: cid,
            author: User {
                pubkey: msg.author.clone(),
                // The key, deliberately — not a name looked up now. Nostr carries
                // no username, so any name here would be borrowed from the gateway
                // roster or the contact list, and both of those arrive later than
                // this and can go away again. `features::chat` resolves the name
                // for DM authors at render; storing one froze whichever answer was
                // true when the wrap was opened, which is why a friend read as a
                // key until the next message re-derived it.
                username: crate::identity::truncate_pubkey(&msg.author),
            },
            content: msg.content.clone(),
            image: None,
            reactions: Vec::new(),
            reply_to,
            created_at: chrono::DateTime::from_timestamp(created_at, 0)
                .unwrap_or_else(chrono::Utc::now),
        },
    );
    if !fresh {
        return;
    }
    super::reactions::apply_pending(&mut s, cid, mid);

    if !msg.emoji.is_empty() {
        s.dm_emoji.insert(mid, msg.emoji.clone());
    }

    if let Some(pending) = pending_edit {
        let edited_at = chrono::DateTime::from_timestamp(pending.created_at, 0);
        s.dm_edit_versions
            .insert(mid, (pending.created_at, pending.rumor_id));
        s.apply_message_edit(cid, mid, pending.content, edited_at);
        if pending.emoji.is_empty() {
            s.dm_emoji.remove(&mid);
        } else {
            s.dm_emoji.insert(mid, pending.emoji);
        }
    }
    super::replies::resolve_waiting(&mut s, cid, mid);

    #[cfg(any(target_os = "android", target_os = "windows"))]
    crate::dm_alerts::received(&s, msg, our_pubkey, live && source == Source::Relay);

    if msg.author != our_pubkey {
        s.note_dm_arrival(cid, &msg.peer, created_at);
    }
}

#[cfg(all(test, feature = "ui"))]
mod tests {
    use crate::render_check::Checked;
    use dioxus::prelude::*;
    fn relays(names: &[&str]) -> std::collections::HashSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn a_silent_relay_stops_blocking_the_others_but_what_it_brings_stays_backlog() {
        let t0 = std::time::Instant::now();
        let up = relays(&["a", "b"]);
        let mut replay = super::Replay::default();
        replay.connected("a", t0);
        replay.connected("b", t0);
        replay.finished("a");
        assert!(!replay.settled(&up));
        assert!(!replay.live(&up, "a"));

        let second = std::time::Duration::from_secs(1);
        assert!(
            replay
                .give_up_on_overdue(t0 + super::REPLAY_PATIENCE - second)
                .is_empty()
        );
        assert_eq!(
            replay.give_up_on_overdue(t0 + super::REPLAY_PATIENCE),
            vec!["b".to_string()]
        );
        assert_eq!(replay.next_due(), None, "nothing left to wait for");
        assert!(replay.settled(&up));
        assert!(replay.live(&up, "a"));
        assert!(!replay.live(&up, "b"), "b never ended its replay");

        replay.finished("b");
        assert!(replay.live(&up, "b"));
    }

    #[test]
    fn a_reconnect_replays_again_and_having_read_nothing_is_not_settled() {
        let t0 = std::time::Instant::now();
        let up = relays(&["a"]);
        let mut replay = super::Replay::default();
        replay.connected("a", t0);
        replay.give_up_on_overdue(t0 + super::REPLAY_PATIENCE);
        assert!(!replay.settled(&up), "no relay replayed anything");

        replay.finished("a");
        assert!(replay.live(&up, "a"));
        replay.connected("a", t0 + super::REPLAY_PATIENCE);
        assert!(!replay.live(&up, "a"));
        assert!(replay.next_due().is_some());
    }

    #[test]
    fn a_dm_syncs_while_a_connected_relay_replays_and_waits_only_so_long_for_the_first() {
        let t0 = std::time::Instant::now();
        let mut replay = super::Replay::default();
        assert!(replay.syncing(&relays(&[]), true));
        assert!(
            !replay.syncing(&relays(&[]), false),
            "offline is not loading"
        );

        let up = relays(&["a", "b"]);
        replay.connected("a", t0);
        replay.connected("b", t0);
        replay.finished("a");
        assert!(replay.syncing(&up, false));
        replay.give_up_on_overdue(t0 + super::REPLAY_PATIENCE);
        assert!(
            !replay.syncing(&up, false),
            "a silent relay is not waited on forever"
        );
    }

    #[test]
    fn the_newest_edit_names_the_account_and_an_unnamed_one_defers() {
        let local = |at, name: Option<&str>| crate::profile::LocalProfile {
            name: name.map(str::to_owned),
            updated_at: at,
            ..Default::default()
        };
        let synced = |at, name: Option<&str>| profile::SyncedProfile {
            name: name.map(str::to_owned),
            updated_at: at,
            ..Default::default()
        };
        let other_device = synced(20, Some("Windows"));
        assert_eq!(
            newest_name(Some(&local(10, Some("Mac"))), Some(&other_device)).as_deref(),
            Some("Windows")
        );
        assert_eq!(
            newest_name(Some(&local(30, Some("Mac"))), Some(&other_device)).as_deref(),
            Some("Mac")
        );
        assert_eq!(
            newest_name(None, Some(&other_device)).as_deref(),
            Some("Windows")
        );
        assert_eq!(
            newest_name(Some(&local(10, None)), Some(&synced(20, None))),
            None
        );
        assert_eq!(newest_name(None, None), None);
    }

    #[test]
    fn renaming_updates_the_live_account_and_every_human_membership() {
        let mut state = AppState::empty();
        state.self_user = Some(User {
            pubkey: "me".into(),
            username: "Before".into(),
        });
        for (pubkey, bot) in [("me", false), ("me", false), ("me", true), ("other", false)] {
            state.members.push(crate::protocol::Member {
                user: User {
                    pubkey: pubkey.into(),
                    username: "Before".into(),
                },
                guild_id: Id::new_v4(),
                online: true,
                mobile: false,
                bot,
                roles: vec![],
                xp: 0,
                look: Default::default(),
                agent: None,
                reads: None,
            });
        }
        apply_own_name(&mut state, "me", "After", 101);
        assert_eq!(state.display_name("me"), "After");
        assert_eq!(state.nostr_names["me"], ("After".into(), 101));
        assert_eq!(
            state
                .members
                .iter()
                .map(|member| member.user.username.as_str())
                .collect::<Vec<_>>(),
            ["After", "After", "Before", "Before"]
        );
        assert!(!state.note_name("me", "Before".into(), 100));
        assert_eq!(state.display_name("me"), "After");
    }

    use super::*;

    /// The whole UI keys off these, so they must be stable across launches and
    /// distinct between peers. A random id would split one conversation into a
    /// new thread every time the app started.
    #[test]
    fn derived_ids_are_stable_and_distinct() {
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        assert_eq!(conversation_id(&a), conversation_id(&a));
        assert_ne!(conversation_id(&a), conversation_id(&b));
        assert_eq!(message_id("beef"), message_id("beef"));
        assert_ne!(message_id("beef"), message_id("cafe"));
        // And the two derivations must not collide with each other, or a
        // message could be mistaken for a conversation.
        assert_ne!(conversation_id(&a).as_bytes(), message_id(&a).as_bytes());
    }

    fn key(c: char) -> String {
        c.to_string().repeat(64)
    }

    #[test]
    fn a_held_message_waits_with_the_clock_and_leaves_no_trace() {
        use dioxus::prelude::*;
        let mut dom = VirtualDom::new(|| rsx! {});
        dom.rebuild_checked();
        dom.in_scope(ScopeId::ROOT, || {
            let (me, peer) = (key('a'), key('b'));
            let mut state = Signal::new(AppState::empty());
            let held = nip17::ChatMessage {
                id: "held-1".into(),
                author: me.clone(),
                peer: peer.clone(),
                content: "hi :wave:".into(),
                created_at: now(),
                reply_to: None,
                emoji: vec![("wave".into(), "data:image/gif;base64,AA==".into())],
                view_once: false,
            };
            insert_message(&held, &me, &mut state, Source::Ours, false);
            let mid = message_id("held-1");
            let mut outbox = Outbox::default();
            outbox.hold(mid, "held-1".into(), draft(&peer));
            show(&mut state, &outbox, mid);
            assert_eq!(state.read().messages[&conversation_id(&peer)].len(), 1);
            assert!(state.read().dm_emoji.contains_key(&mid));
            assert_eq!(state.read().dm_pending, 1);

            release(&mut state, &mut outbox, &peer, "held-1");
            let s = state.read();
            assert!(s.messages[&conversation_id(&peer)].is_empty());
            assert!(!s.dm_delivery.contains_key(&mid));
            assert!(!s.dm_emoji.contains_key(&mid));
            assert!(!s.nostr_event_ids.contains_key(&mid));
            assert_eq!(s.dm_pending, 0);
        });
    }

    fn draft(peer: &str) -> Draft {
        Draft {
            peer: peer.into(),
            text: "hi".into(),
            reply_to: None,
            emoji: vec![],
        }
    }

    #[test]
    fn a_held_message_ends_failed_when_its_send_is_refused_and_drops_once_deleted() {
        use super::super::delivery::{Delivery, Routes};
        use dioxus::prelude::*;
        use futures_util::FutureExt;
        let mut dom = VirtualDom::new(|| rsx! {});
        dom.rebuild_checked();
        dom.in_scope(ScopeId::ROOT, || {
            let secret = secp256k1::SecretKey::from_slice(&[3; 32]).unwrap();
            let (me, peer) = (event::xonly_hex(&secret), key('b'));
            let mut state = Signal::new(AppState::empty());
            let routes = Routes::default();
            let mut outbox = Outbox::default();
            let mid = message_id("held-1");
            outbox.hold(mid, "held-1".into(), draft(&peer));
            state.write().nostr_event_ids.insert(mid, "held-1".into());
            for n in 1..super::super::outbox::CAP as u128 {
                outbox.hold(Id::from_u128(n), n.to_string(), draft(&peer));
            }
            let mut sent = draft(&peer);
            sent.text = "final".into();
            send_draft(
                sent.clone(),
                Some("held-1".into()),
                &secret,
                &me,
                &routes,
                &mut outbox,
                &mut state,
            )
            .now_or_never()
            .unwrap();
            assert_eq!(state.read().dm_delivery[&mid], Delivery::Failed);
            assert_eq!(outbox.held(mid), Some(("held-1", &sent)));
            assert!(state.read().error_toast.is_some());

            // Deleted while its emoji uploaded: the late `Send` must not resurrect it.
            outbox.withdraw(Id::from_u128(7));
            outbox.withdraw(mid);
            send_draft(
                draft(&peer),
                Some("held-1".into()),
                &secret,
                &me,
                &routes,
                &mut outbox,
                &mut state,
            )
            .now_or_never()
            .unwrap();
            assert!(outbox.wrapped().next().is_none());
            assert!(state.read().messages.is_empty());
        });
    }

    fn chat(id: &str, author: &str, peer: &str, at: i64) -> nip17::ChatMessage {
        nip17::ChatMessage {
            id: id.into(),
            author: author.into(),
            peer: peer.into(),
            content: "hello".into(),
            created_at: at,
            reply_to: None,
            emoji: Vec::new(),
            view_once: false,
        }
    }

    fn in_scope(f: impl FnOnce()) {
        use dioxus::prelude::*;
        let mut dom = VirtualDom::new(|| rsx! {});
        dom.rebuild_checked();
        dom.in_scope(ScopeId::ROOT, f);
    }

    #[test]
    fn encrypted_image_replay_preserves_loaded_data_and_server_navigation_keeps_metadata() {
        in_scope(|| {
            let sender = secp256k1::SecretKey::from_slice(&[3; 32]).unwrap();
            let recipient = secp256k1::SecretKey::from_slice(&[4; 32]).unwrap();
            let (peer, owner) = (event::xonly_hex(&sender), event::xonly_hex(&recipient));
            let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
            let (mut image, _) = super::super::dm_image::encrypt(png).unwrap();
            image.url = format!("https://example.com/{}.bin", image.hash);
            let rumor = image.rumor(&peer, &owner, None, 100);
            let message = nip17::open_rumor(&owner, &rumor).unwrap();
            let mut state = Signal::new(AppState::empty());
            insert_message(&message, &owner, &mut state, Source::Relay, false);
            note_image(&rumor, &message, &mut state);
            let id = message_id(&rumor.id);
            let bytes = {
                let mut s = state.write();
                let viewer = uuid::Uuid::new_v4();
                let image = s.dm_images.get_mut(&id).unwrap();
                image.see(viewer, false);
                let (token, _) = image.start(viewer).unwrap();
                super::super::dm_image::finish_load(
                    &mut s.dm_images,
                    id,
                    token,
                    true,
                    Ok(png.into()),
                );
                s.dm_images[&id].ready().unwrap().0.clone()
            };
            insert_message(&message, &owner, &mut state, Source::Relay, false);
            note_image(&rumor, &message, &mut state);
            assert!(std::sync::Arc::ptr_eq(
                state.peek().dm_images[&id].ready().unwrap().0,
                &bytes
            ));
            state.write().clear_server_session();
            assert!(state.peek().dm_images.contains_key(&id));
            state
                .write()
                .delete_message_locally(conversation_id(&peer), id);
            assert!(!state.peek().dm_images.contains_key(&id));
        });
    }

    #[test]
    fn deletion_before_an_encrypted_image_cannot_recreate_its_download() {
        in_scope(|| {
            let (peer, owner) = (key('a'), key('b'));
            let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
            let (mut image, _) = super::super::dm_image::encrypt(png).unwrap();
            image.url = format!("https://example.com/{}.bin", image.hash);
            let rumor = image.rumor(&peer, &owner, None, 100);
            let mut state = Signal::new(AppState::empty());
            let mut settings = Signal::new(crate::settings::ClientSettings::default());
            let deletion = nip17::chat_deletion_rumor(&peer, &owner, &rumor.id, 101);
            assert!(apply_dm_change(
                &deletion,
                &owner,
                &mut state,
                &mut settings
            ));
            let message = nip17::open_rumor(&owner, &rumor).unwrap();
            insert_message(&message, &owner, &mut state, Source::Relay, false);
            note_image(&rumor, &message, &mut state);
            assert!(state.peek().dm_images.is_empty());
            assert!(state.peek().dm_deleted_ids.contains(&rumor.id));
        });
    }

    /// Our self-copies replay too, so a conversation we started stays accepted
    /// on a fresh device.
    #[test]
    fn writing_first_accepts_the_conversation() {
        in_scope(|| {
            let (me, peer) = (key('a'), key('b'));
            let mut state = Signal::new(AppState::empty());
            insert_message(
                &chat("q", &me, &peer, 100),
                &me,
                &mut state,
                Source::Relay,
                false,
            );
            insert_message(
                &chat("r", &peer, &peer, 200),
                &me,
                &mut state,
                Source::Relay,
                false,
            );
            let s = state.read();
            assert_eq!(s.dm_standing(&peer), crate::state::DmStanding::Inbox);
            assert_eq!(s.dm_unread(conversation_id(&peer)), 1);
        });
    }

    #[test]
    fn a_reply_shows_its_quote_whichever_arrives_first() {
        in_scope(|| {
            let (me, peer) = (key('a'), key('b'));
            let reply = nip17::ChatMessage {
                reply_to: Some("q".into()),
                ..chat("r", &peer, &peer, 200)
            };
            for order in [["q", "r"], ["r", "q"]] {
                let mut state = Signal::new(AppState::empty());
                for id in order {
                    let msg = if id == "q" {
                        chat("q", &me, &peer, 100)
                    } else {
                        reply.clone()
                    };
                    insert_message(&msg, &me, &mut state, Source::Relay, false);
                }
                let s = state.read();
                let held = &s.messages[&conversation_id(&peer)];
                let quote = held.iter().find(|m| m.id == message_id("r")).unwrap();
                let quote = quote.reply_to.as_ref().expect("a DM reply keeps its quote");
                assert_eq!(
                    (quote.message_id, quote.author_pubkey.as_str()),
                    (message_id("q"), me.as_str())
                );
                assert_eq!(quote.excerpt, "hello");
            }
        });
    }

    #[test]
    fn a_stranger_lands_in_requests() {
        in_scope(|| {
            let (me, peer) = (key('a'), key('b'));
            let mut state = Signal::new(AppState::empty());
            insert_message(
                &chat("r", &peer, &peer, 200),
                &me,
                &mut state,
                Source::Relay,
                false,
            );
            let s = state.read();
            assert_eq!(s.dm_request_count(), 1);
            assert_eq!(s.dm_unread(conversation_id(&peer)), 0);
            assert_eq!(s.dm_notify_tick, 0);
        });
    }

    #[test]
    fn a_blocked_key_never_opens_a_conversation() {
        in_scope(|| {
            let (me, peer) = (key('a'), key('b'));
            let mut state = Signal::new(AppState::empty());
            state.write().mutes = nip51::MuteList::default().with(&peer);
            insert_message(
                &chat("r", &peer, &peer, 200),
                &me,
                &mut state,
                Source::Relay,
                false,
            );
            let s = state.read();
            assert!(s.dms.is_empty());
            assert!(s.messages.is_empty());
        });
    }

    fn with_dm(state: &mut AppState, peer: &str) {
        state.dms.push(crate::state::DmInfo {
            channel_id: conversation_id(peer),
            other_pubkey: peer.to_string(),
        });
    }

    /// Ourselves, then the people on screen, then the rest — and each key once,
    /// because a contact you are also talking to is one person.
    #[test]
    fn the_people_worth_naming_are_ordered_and_deduplicated() {
        let me = key('a');
        let talking = key('b');
        let contact = key('c');
        let mut s = AppState::empty();
        with_dm(&mut s, &talking);
        with_dm(&mut s, &contact);
        for pk in [&talking, &contact] {
            s.contacts = s.contacts.clone().with(nip02::Contact {
                pubkey: pk.clone(),
                relay: None,
                petname: None,
            });
        }

        assert_eq!(names_wanted(&s, &me), vec![me, talking, contact]);
    }

    /// A contact list is public and can be anything; a malformed key in one
    /// must not go into a filter, because a relay may reject the whole `REQ`
    /// over it and then no name resolves at all.
    #[test]
    fn a_malformed_key_never_reaches_a_filter() {
        let me = key('a');
        let mut s = AppState::empty();
        with_dm(&mut s, "not-a-pubkey");
        s.contacts = s.contacts.clone().with(nip02::Contact {
            pubkey: String::new(),
            relay: None,
            petname: None,
        });

        assert_eq!(names_wanted(&s, &me), vec![me]);
    }

    /// The cap has to bite at the end nobody is looking at: a long contact list
    /// must not push the conversation you have open out of the filter.
    #[test]
    fn the_cap_drops_contacts_not_conversations() {
        let me = key('a');
        let talking = key('b');
        let mut s = AppState::empty();
        with_dm(&mut s, &talking);
        for i in 0..NAME_AUTHOR_CAP * 2 {
            s.contacts = s.contacts.clone().with(nip02::Contact {
                pubkey: format!("{i:064x}"),
                relay: None,
                petname: None,
            });
        }

        let want = names_wanted(&s, &me);
        assert_eq!(want.len(), NAME_AUTHOR_CAP);
        assert_eq!(want[0], me);
        assert_eq!(want[1], talking);
    }

    /// Offline with nobody to talk to, our own name is still worth asking for —
    /// it is the only one there is when no gateway roster exists.
    /// What a delete is for: the relays still hold the events and hand them
    /// back on the next launch.
    #[test]
    fn replayed_history_stays_deleted() {
        let peer = key('b');
        let mut s = AppState::empty();
        s.clear_dm(&peer, 100);

        assert!(hidden_by_delete(&s, &peer, 99, Source::Relay));
        assert!(!hidden_by_delete(&s, &peer, 101, Source::Relay));
    }

    /// Delete, then write to the same person inside that second. Both stamps
    /// come from `now()`, so they are equal — and the message we just sent to
    /// the relays has to appear here too.
    #[test]
    fn writing_again_reopens_the_conversation() {
        let peer = key('b');
        let mut s = AppState::empty();
        s.clear_dm(&peer, 100);

        assert!(!hidden_by_delete(&s, &peer, 100, Source::Ours));
        // And once it comes back from a relay on the next launch, still ours.
        assert!(!hidden_by_delete(&s, &peer, 100, Source::Relay));
    }

    /// A delete is one conversation's, however old the message is.
    #[test]
    fn a_delete_never_reaches_another_peer() {
        let cleared = key('b');
        let other = key('c');
        let mut s = AppState::empty();
        s.clear_dm(&cleared, 100);

        assert!(!hidden_by_delete(&s, &other, 1, Source::Relay));
    }

    /// The case the deadband exists for: a message that took a moment to
    /// arrive is not a sender whose clock is wrong.
    #[test]
    fn ordinary_delivery_delay_is_not_a_clock_difference() {
        let author = key('a');
        let mut s = AppState::empty();
        note_sender_clock(&mut s, &author, 1_000, 1_002);
        assert_eq!(s.clock_offset(&author), 0);
    }

    /// And the case it must not swallow: a peer a quarter of an hour behind.
    #[test]
    fn a_skewed_sender_is_corrected_onto_our_clock() {
        let author = key('a');
        let mut s = AppState::empty();
        note_sender_clock(&mut s, &author, 1_000 - 900, 1_000);
        assert_eq!(s.clock_offset(&author), -900);

        // And once they fix it, the correction has to come back off.
        note_sender_clock(&mut s, &author, 2_000, 2_000);
        assert_eq!(s.clock_offset(&author), 0);
    }

    /// The case under the deadband (#186): two machines two seconds apart,
    /// a reply written after the question. It has to file after it.
    #[test]
    fn a_reply_from_inside_the_deadband_files_after_the_message_it_answers() {
        let ours_at = 1_000;
        assert_eq!(filed_at(ours_at - 2, Some(ours_at), true), ours_at);
        assert_eq!(filed_at(ours_at + 3, Some(ours_at), true), ours_at + 3);
        assert_eq!(filed_at(ours_at, None, true), ours_at);
    }

    /// Replayed history is old and arrives in any order: it keeps its stamps.
    /// So does a live straggler from beyond the deadband, which is a slow
    /// relay, not a clock — and past the deadband `note_sender_clock` has it.
    #[test]
    fn replayed_history_and_old_stragglers_keep_their_stamps() {
        assert_eq!(filed_at(998, Some(1_000), false), 998);
        let long_ago = 1_000 - CLOCK_DEADBAND_SECS - 1;
        assert_eq!(filed_at(long_ago, Some(1_000), true), long_ago);
    }
    #[test]
    fn call_history_versions_use_independent_delivery_ids() {
        use super::super::call_history::{self, Outcome, Record};
        let key = |byte| secp256k1::SecretKey::from_slice(&[byte; 32]).unwrap();
        let record = Record {
            version: 1,
            call_id: uuid::Uuid::new_v4(),
            caller: super::super::event::xonly_hex(&key(1)),
            callee: super::super::event::xonly_hex(&key(2)),
            started_at: 100,
            outcome: Outcome::Started,
        };
        let started = call_history::rumor(&record.caller, &record, 100).unwrap();
        let missed = call_history::rumor(
            &record.caller,
            &Record {
                outcome: Outcome::Missed,
                ..record.clone()
            },
            145,
        )
        .unwrap();
        assert_ne!(message_id(&started.id), message_id(&missed.id));
        let mut pending = std::collections::HashMap::from([
            (message_id(&started.id), started),
            (message_id(&missed.id), missed),
        ]);
        let missed_id = pending
            .iter()
            .find(|(_, rumor)| rumor.created_at == 145)
            .map(|(id, _)| *id)
            .unwrap();
        pending.retain(|id, _| *id == missed_id);
        assert!(pending.contains_key(&missed_id));
    }

    #[test]
    fn fast_edits_keep_the_latest_text_through_encryption_and_reordered_replay() {
        let sender = secp256k1::SecretKey::from_slice(&[7; 32]).unwrap();
        let recipient = secp256k1::SecretKey::from_slice(&[8; 32]).unwrap();
        let author = super::super::event::xonly_hex(&sender);
        let peer = super::super::event::xonly_hex(&recipient);
        let emojis = vec![("cat".into(), "data:image/png;base64,AA==".into())];
        let original = nip17::chat_rumor(&author, &peer, "original", None, &emojis, 100);
        let first_at = next_dm_edit_time(None, 200);
        let last_at = next_dm_edit_time(chrono::DateTime::from_timestamp(first_at, 0), 200);
        assert_eq!(first_at, 200);
        assert_eq!(last_at, 201);
        assert_eq!(
            next_dm_edit_time(chrono::DateTime::from_timestamp(last_at, 0), 150),
            202
        );
        let edits = [
            nip17::chat_edit_rumor(&author, &peer, &original.id, "first", &emojis, first_at),
            nip17::chat_edit_rumor(&author, &peer, &original.id, "last", &[], last_at),
        ];
        for loaded in [false, true] {
            for order in [[0, 1], [1, 0]] {
                in_scope(|| {
                    let mut state = Signal::new(AppState::empty());
                    let mut settings = Signal::new(crate::settings::ClientSettings::default());
                    let original = nip17::open_rumor(&peer, &original).unwrap();
                    if loaded {
                        insert_message(&original, &peer, &mut state, Source::Relay, false);
                    }
                    for index in order {
                        let (gift, _) =
                            nip17::wrap_both(&sender, &peer, &edits[index], 200).unwrap();
                        let rumor = nip59::unwrap(&recipient, &gift).unwrap();
                        assert!(apply_dm_change(&rumor, &peer, &mut state, &mut settings));
                    }
                    insert_message(&original, &peer, &mut state, Source::Relay, false);
                    insert_message(&original, &peer, &mut state, Source::Relay, false);
                    let s = state.read();
                    let message = &s.messages[&conversation_id(&author)][0];
                    assert_eq!(message.content, "last");
                    assert_eq!(message.edited_at.unwrap().timestamp(), last_at);
                    assert!(!s.dm_emoji.contains_key(&message.id));
                });
            }
        }
    }

    #[test]
    fn same_second_edits_converge_across_accounts_and_replay_orders() {
        let (author, peer) = (key('a'), key('b'));
        let original = nip17::chat_rumor(&author, &peer, "original", None, &[], 100);
        let edits = [
            nip17::chat_edit_rumor(&author, &peer, &original.id, "device one", &[], 200),
            nip17::chat_edit_rumor(&author, &peer, &original.id, "device two", &[], 200),
        ];
        let expected = edits.iter().max_by_key(|r| &r.id).unwrap().content.clone();
        for account in [&author, &peer] {
            for loaded in [false, true] {
                for order in [[0, 1], [1, 0]] {
                    in_scope(|| {
                        let mut state = Signal::new(AppState::empty());
                        let mut settings = Signal::new(crate::settings::ClientSettings::default());
                        let message = nip17::open_rumor(account, &original).unwrap();
                        if loaded {
                            insert_message(&message, account, &mut state, Source::Relay, false);
                        }
                        for index in order {
                            apply_dm_change(&edits[index], account, &mut state, &mut settings);
                        }
                        insert_message(&message, account, &mut state, Source::Relay, false);
                        assert_eq!(
                            state.read().messages[&conversation_id(&message.peer)][0].content,
                            expected
                        );
                    });
                }
            }
        }
    }

    #[test]
    fn forged_changes_cannot_replace_an_authors_pending_changes() {
        let me = key('a');
        let peer = key('b');
        for deletion in [false, true] {
            for reverse in [false, true] {
                in_scope(|| {
                    let original = nip17::chat_rumor(&me, &peer, "original", None, &[], 100);
                    let make = |author: &str, recipient: &str| {
                        if deletion {
                            nip17::chat_deletion_rumor(author, recipient, &original.id, 200)
                        } else {
                            nip17::chat_edit_rumor(
                                author,
                                recipient,
                                &original.id,
                                "authorized",
                                &[],
                                200,
                            )
                        }
                    };
                    let mut changes = [make(&me, &peer), make(&peer, &me)];
                    if reverse {
                        changes.reverse();
                    }
                    let mut state = Signal::new(AppState::empty());
                    let mut settings = Signal::new(crate::settings::ClientSettings::default());
                    for change in changes {
                        assert!(apply_dm_change(&change, &me, &mut state, &mut settings));
                    }
                    let message = nip17::open_rumor(&me, &original).unwrap();
                    insert_message(&message, &me, &mut state, Source::Relay, false);
                    let s = state.read();
                    if deletion {
                        assert!(s.dm_deleted_ids.contains(&original.id));
                    } else {
                        assert_eq!(s.messages[&conversation_id(&peer)][0].content, "authorized");
                    }
                    assert!(s.pending_dm_edits.is_empty());
                    assert!(s.pending_dm_deletions.is_empty());
                });
            }
        }
    }

    #[test]
    fn dm_changes_validate_the_recipient_and_bound_unsynced_candidates() {
        in_scope(|| {
            let (me, peer, outsider) = (key('a'), key('b'), key('c'));
            let mut state = Signal::new(AppState::empty());
            let mut settings = Signal::new(crate::settings::ClientSettings::default());
            for index in 0..513 {
                let target = format!("{index:064x}");
                let foreign =
                    nip17::chat_edit_rumor(&peer, &outsider, &target, "foreign", &[], 200);
                apply_dm_change(&foreign, &me, &mut state, &mut settings);
                let edit = nip17::chat_edit_rumor(&peer, &me, &target, "new", &[], 200);
                apply_dm_change(&edit, &me, &mut state, &mut settings);
                let deletion = nip17::chat_deletion_rumor(&peer, &me, &target, 200);
                apply_dm_change(&deletion, &me, &mut state, &mut settings);
            }
            let s = state.read();
            assert_eq!(s.pending_dm_edits.len(), 512);
            assert_eq!(s.pending_dm_deletions.len(), 512);
            assert!(
                s.pending_dm_edits
                    .values()
                    .all(|edit| edit.content == "new")
            );
            assert!(s.dm_deleted_ids.is_empty());
        });
    }

    #[test]
    fn deleted_dm_messages_are_dropped_and_cannot_be_replayed() {
        in_scope(|| {
            let (me, peer) = (key('a'), key('b'));
            let mut state = Signal::new(AppState::empty());
            state.write().dm_deleted_ids.insert("del-1".to_string());
            insert_message(
                &chat("del-1", &peer, &peer, 200),
                &me,
                &mut state,
                Source::Relay,
                false,
            );
            let s = state.read();
            assert!(!s.messages.contains_key(&conversation_id(&peer)));
        });
    }

    #[test]
    fn pending_edits_are_applied_when_original_message_arrives() {
        in_scope(|| {
            let (me, peer) = (key('a'), key('b'));
            let mut state = Signal::new(AppState::empty());
            state.write().pending_dm_edits.insert(
                ("orig-1".to_string(), peer.clone()),
                crate::state::PendingDmEdit {
                    author: peer.clone(),
                    rumor_id: "edit-1".into(),
                    content: "updated text".to_string(),
                    created_at: 250,
                    emoji: vec![],
                },
            );
            insert_message(
                &chat("orig-1", &peer, &peer, 200),
                &me,
                &mut state,
                Source::Relay,
                false,
            );
            let s = state.read();
            let msg = &s.messages[&conversation_id(&peer)][0];
            assert_eq!(msg.content, "updated text");
            assert!(msg.edited_at.is_some());
            assert_eq!(msg.edited_at.unwrap().timestamp(), 250);
            assert!(s.pending_dm_edits.is_empty());
        });
    }

    #[test]
    fn unsynced_edit_from_non_author_is_rejected_when_message_arrives() {
        in_scope(|| {
            let (me, peer, imposter) = (key('a'), key('b'), key('c'));
            let mut state = Signal::new(AppState::empty());
            // Imposter attempts to edit peer's message before it syncs
            state.write().pending_dm_edits.insert(
                ("orig-1".to_string(), peer.clone()),
                crate::state::PendingDmEdit {
                    author: imposter,
                    rumor_id: "forged-edit".into(),
                    content: "malicious edit".to_string(),
                    created_at: 250,
                    emoji: vec![],
                },
            );
            insert_message(
                &chat("orig-1", &peer, &peer, 200),
                &me,
                &mut state,
                Source::Relay,
                false,
            );
            let s = state.read();
            let msg = &s.messages[&conversation_id(&peer)][0];
            assert_eq!(msg.content, "hello");
            assert!(msg.edited_at.is_none());
            assert!(s.pending_dm_edits.is_empty());
        });
    }

    #[test]
    fn unsynced_deletion_from_non_author_is_rejected_when_message_arrives() {
        in_scope(|| {
            let (me, peer, imposter) = (key('a'), key('b'), key('c'));
            let mut state = Signal::new(AppState::empty());
            // Imposter attempts to delete peer's message before it syncs
            state
                .write()
                .pending_dm_deletions
                .insert(("del-target".to_string(), imposter));
            insert_message(
                &chat("del-target", &peer, &peer, 200),
                &me,
                &mut state,
                Source::Relay,
                false,
            );
            let s = state.read();
            assert!(s.messages.contains_key(&conversation_id(&peer)));
            assert_eq!(s.messages[&conversation_id(&peer)].len(), 1);
            assert!(!s.dm_deleted_ids.contains("del-target"));
            assert!(s.pending_dm_deletions.is_empty());
        });
    }

    #[test]
    fn unsynced_deletion_from_author_is_applied_when_message_arrives() {
        in_scope(|| {
            let (me, peer) = (key('a'), key('b'));
            let mut state = Signal::new(AppState::empty());
            state
                .write()
                .pending_dm_deletions
                .insert(("del-target".to_string(), peer.clone()));
            insert_message(
                &chat("del-target", &peer, &peer, 200),
                &me,
                &mut state,
                Source::Relay,
                false,
            );
            let s = state.read();
            assert!(!s.messages.contains_key(&conversation_id(&peer)));
            assert!(s.dm_deleted_ids.contains("del-target"));
            assert!(s.pending_dm_deletions.is_empty());
        });
    }

    fn picture(author: &str, to: &str, view_once: bool) -> event::Rumor {
        let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
        let (mut image, _) = super::super::dm_image::encrypt(png).unwrap();
        image.url = format!("https://example.com/{}.bin", image.hash);
        image.view_once = view_once;
        image.rumor(author, to, None, 100)
    }

    #[test]
    fn a_pictures_caption_carries_its_custom_emoji() {
        let sender = event::xonly_hex(&secp256k1::SecretKey::from_slice(&[3; 32]).unwrap());
        let peer = event::xonly_hex(&secp256k1::SecretKey::from_slice(&[4; 32]).unwrap());
        let emoji = vec![(
            "blob".to_string(),
            "https://example.com/blob.png".to_string(),
        )];
        let image =
            super::super::dm_image::Descriptor::parse(&picture(&sender, &peer, false)).unwrap();
        let job = super::super::dm_image::Job {
            id: uuid::Uuid::new_v4().to_string(),
            peer: peer.clone(),
            text: "look :blob:".into(),
            emoji: emoji.clone(),
            reply_to: None,
            server: "https://example.com".into(),
            created_at: 100,
            image,
        };
        let rumors = image_rumors(&job, &sender);
        assert_eq!(rumors.len(), 2);
        assert!(nip17::emoji_tags(&rumors[0]).is_empty());
        assert_eq!(nip17::emoji_tags(&rumors[1]), emoji);
        assert_eq!(nip17::open_rumor(&peer, &rumors[1]).unwrap().emoji, emoji);
    }

    #[test]
    fn opening_a_view_once_picture_deletes_it_for_both_and_only_that_kind() {
        let sender = event::xonly_hex(&secp256k1::SecretKey::from_slice(&[3; 32]).unwrap());
        let viewer = event::xonly_hex(&secp256k1::SecretKey::from_slice(&[4; 32]).unwrap());
        for (view_once, deleted) in [(true, true), (false, false)] {
            // The sender's side: the word that it was opened comes from the other person.
            in_scope(|| {
                let rumor = picture(&sender, &viewer, view_once);
                let message = nip17::open_rumor(&sender, &rumor).unwrap();
                let mut state = Signal::new(AppState::empty());
                let mut settings = Signal::new(crate::settings::ClientSettings::default());
                insert_message(&message, &sender, &mut state, Source::Ours, false);
                note_image(&rumor, &message, &mut state);
                let opened = nip17::chat_deletion_rumor(&viewer, &sender, &rumor.id, 200);
                assert!(apply_dm_change(&opened, &sender, &mut state, &mut settings));
                let s = state.peek();
                let held = s
                    .messages
                    .get(&conversation_id(&viewer))
                    .is_some_and(|messages| !messages.is_empty());
                assert_eq!(!held, deleted, "view_once={view_once}");
                assert_eq!(s.dm_deleted_ids.contains(&rumor.id), deleted);
            });
        }
    }

    #[test]
    fn a_view_once_picture_opened_elsewhere_never_shows_on_a_device_that_syncs_later() {
        let sender = event::xonly_hex(&secp256k1::SecretKey::from_slice(&[3; 32]).unwrap());
        let viewer = event::xonly_hex(&secp256k1::SecretKey::from_slice(&[4; 32]).unwrap());
        let stranger = key('c');
        for (view_once, by, deleted) in [
            (true, &viewer, true),
            (true, &sender, true),
            (true, &stranger, false),
            (false, &viewer, false),
        ] {
            // The viewer's second device: the deletion replays before the picture.
            in_scope(|| {
                let rumor = picture(&sender, &viewer, view_once);
                let message = nip17::open_rumor(&viewer, &rumor).unwrap();
                let mut state = Signal::new(AppState::empty());
                state
                    .write()
                    .pending_dm_deletions
                    .insert((rumor.id.clone(), by.clone()));
                insert_message(&message, &viewer, &mut state, Source::Relay, false);
                note_image(&rumor, &message, &mut state);
                let s = state.peek();
                let held = s
                    .messages
                    .get(&conversation_id(&sender))
                    .is_some_and(|messages| !messages.is_empty());
                assert_eq!(!held, deleted, "view_once={view_once} by={by}");
                assert_eq!(s.dm_images.is_empty(), deleted);
                assert!(s.pending_dm_deletions.is_empty());
            });
        }
    }

    #[test]
    fn delete_message_locally_cleans_up_state() {
        let mut s = AppState::empty();
        let cid = conversation_id("peer-1");
        let mid = message_id("rumor-1");
        s.messages.insert(
            cid,
            vec![Message {
                event_notice: None,
                level_up: None,
                poll: None,
                id: mid,
                channel_id: cid,
                author: User {
                    pubkey: "peer-1".into(),
                    username: "peer".into(),
                },
                content: "hi".into(),
                created_at: chrono::Utc::now(),
                edited_at: None,
                reactions: vec![],
                reply_to: None,
                image: None,
                image_metadata: None,
                attachment: None,
                pinned: false,
                author_bot: false,
            }],
        );
        s.nostr_event_ids.insert(mid, "rumor-1".into());
        s.dm_delivery
            .insert(mid, super::super::delivery::Delivery::Accepted);
        s.dm_emoji.insert(mid, vec![("smile".into(), "url".into())]);

        s.delete_message_locally(cid, mid);
        assert!(s.messages[&cid].is_empty());
        assert!(!s.nostr_event_ids.contains_key(&mid));
        assert!(!s.dm_delivery.contains_key(&mid));
        assert!(!s.dm_emoji.contains_key(&mid));
    }
}
