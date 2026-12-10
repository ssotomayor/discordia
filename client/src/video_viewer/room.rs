//! `SCREEN_JS`'s `connect` and its room events, for a native front end: one
//! LiveKit room under the bare identity that subscribes video and never publishes.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use livekit::prelude::*;
use livekit::track::{TrackDimension, TrackKind, VideoQuality};
use livekit::webrtc::video_stream::native::NativeVideoStream;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

use super::health::{Health, inbound_health};
use super::policy::{
    FirstFrame, Layer, QualityPolicy, RECOVERY_FORGOTTEN_MS, RESUBSCRIBE_AFTER_MS, Recovery,
    Repair, Report, VideoKind, Wants, base_identity, camera_dimensions, initial_quality, kind_of,
    parse_status, quality_step, record_status, recover, wanted,
};
use super::sink::{Pump, Sinks};
use super::{Tile, Tiles};
use crate::features::screen_stats::WebViewStats;
use crate::features::video_lifecycle::{self, Action, Event, Status, Target};
use crate::state::{AppState, GatewayTx};
use crate::store::{Store, prelude::*};

const TICK: Duration = Duration::from_secs(1);
/// `reconnectTimer`: the SDK's own reconnection gets this long before the room is redialled.
const RECONNECT_PATIENCE: Duration = Duration::from_secs(12);
const KEY_RETRY: Duration = Duration::from_secs(5);

type Attempt = Pin<Box<dyn Future<Output = (u64, Result<Joined, Failure>)>>>;

struct Joined {
    room: Arc<Room>,
    events: mpsc::UnboundedReceiver<RoomEvent>,
}

enum Failure {
    /// `screen-room-error`: retried, after renewing the token when it was refused.
    Room(String),
    /// `e2ee-error` for a key that did not come: nothing joins in the clear.
    Key(String),
    /// The call moved on while joining; the next target says what to do.
    Stale,
}

struct Entry {
    base: String,
    kind: VideoKind,
    publication: RemoteTrackPublication,
    participant: RemoteParticipant,
    track: RemoteVideoTrack,
    pump: Pump,
    health: Option<Health>,
    first_frame: bool,
    number: u64,
    last_frames: (u64, Instant),
    fps: Option<f64>,
}

struct Live {
    generation: u64,
    room: Arc<Room>,
    tracks: HashMap<String, Entry>,
    reconnect_at: Option<Instant>,
}

struct Driver {
    state: Store<AppState>,
    gateway: GatewayTx,
    sinks: Sinks,
    tiles: Arc<Mutex<Tiles>>,
    repairs: Arc<super::Repairs>,
    events: mpsc::UnboundedSender<Event>,
    visible: bool,
    generation: u64,
    live: Option<Live>,
    reports: HashMap<String, Report>,
    policies: HashMap<String, QualityPolicy>,
    recoveries: HashMap<String, Recovery>,
    startup: HashMap<String, FirstFrame>,
    resubscribe: Vec<(Instant, String, String, u64)>,
    key_retry_at: Instant,
    stats: WebViewStats,
    stats_on: bool,
    stats_epoch: u64,
    stats_track: Option<String>,
    tracks_seen: u64,
    clock: Instant,
    seen: Option<(String, HashSet<String>)>,
}

pub(super) async fn run(
    state: Store<AppState>,
    gateway: GatewayTx,
    sinks: Sinks,
    (tiles, repairs): (Arc<Mutex<Tiles>>, Arc<super::Repairs>),
    mut visible: watch::Receiver<bool>,
    mut stop: mpsc::UnboundedReceiver<oneshot::Sender<()>>,
) {
    let (targets, target_rx) = watch::channel(None::<Target>);
    let (events, event_rx) = mpsc::unbounded_channel();
    let (actions_tx, mut actions) = mpsc::unbounded_channel();
    crate::service_task::spawn(video_lifecycle::run(target_rx, event_rx, move |action| {
        let _ = actions_tx.send(action);
    }));
    let mut driver = Driver {
        state,
        gateway,
        sinks: sinks.clone(),
        tiles,
        repairs,
        events,
        visible: *visible.borrow_and_update(),
        generation: 0,
        live: None,
        reports: HashMap::new(),
        policies: HashMap::new(),
        recoveries: HashMap::new(),
        startup: HashMap::new(),
        resubscribe: Vec::new(),
        key_retry_at: Instant::now(),
        stats: WebViewStats::default(),
        stats_on: false,
        stats_epoch: 0,
        stats_track: None,
        tracks_seen: 0,
        clock: Instant::now(),
        seen: None,
    };
    let mut changes = state.changes();
    let mut drawn = sinks.changes();
    let mut attempt: Option<Attempt> = None;
    let mut room_events: Option<mpsc::UnboundedReceiver<RoomEvent>> = None;
    let mut tick = tokio::time::interval(TICK);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    driver.follow(&targets);
    loop {
        let wake = driver.next_wake();
        tokio::select! {
            changed = changes.changed() => {
                if changed.is_err() { break; }
                changes.borrow_and_update();
                driver.follow(&targets);
            }
            Some(action) = actions.recv() => {
                room_events = None;
                attempt = driver.act(action).await;
            }
            (generation, joined) = async { attempt.as_mut().expect("guarded").await }, if attempt.is_some() => {
                attempt = None;
                room_events = driver.joined(generation, joined).await;
            }
            event = async { room_events.as_mut().expect("guarded").recv().await }, if room_events.is_some() => {
                match event {
                    Some(event) => {
                        if !driver.on_event(event) {
                            room_events = None;
                        }
                    }
                    None => room_events = None,
                }
            }
            changed = drawn.changed() => {
                if changed.is_err() { break; }
                drawn.borrow_and_update();
                driver.refresh();
            }
            changed = visible.changed() => {
                if changed.is_err() { break; }
                driver.visible = *visible.borrow_and_update();
                // `setMediaPanelVisibility`: what was measured while hidden says nothing now.
                if let Some(live) = driver.live.as_mut() {
                    for entry in live.tracks.values_mut() { entry.health = None; }
                }
                driver.refresh();
            }
            _ = tick.tick() => driver.tick().await,
            _ = tokio::time::sleep_until(wake.unwrap_or_else(Instant::now)), if wake.is_some() => {
                driver.timers();
            }
            done = stop.recv() => {
                driver.close().await;
                if let Some(done) = done { let _ = done.send(()); }
                break;
            }
        }
    }
    drop(targets);
    driver.close().await;
}

impl Driver {
    fn now(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }

    fn me(&self) -> String {
        self.state
            .peek()
            .self_user
            .as_ref()
            .map(|u| u.pubkey.clone())
            .unwrap_or_default()
    }

    fn report(&self, generation: u64, status: Status) {
        let _ = self.events.send(Event { generation, status });
    }

    /// The connection condition, and what subscriptions read from the state.
    fn follow(&mut self, targets: &watch::Sender<Option<Target>>) {
        let next = crate::features::screen_capture::screen_connection_target(&self.state.read());
        targets.send_if_modified(|current| {
            if *current == next {
                return false;
            }
            *current = next;
            true
        });
        let seen = (
            self.me(),
            self.state
                .read()
                .screen_viewing
                .inline()
                .cloned()
                .collect::<HashSet<_>>(),
        );
        if self.seen.as_ref() != Some(&seen) {
            self.seen = Some(seen);
            self.refresh();
        }
    }

    fn wants<R>(&self, read: impl FnOnce(&Wants<'_>) -> R) -> R {
        let (me, watched) = self.seen.clone().unwrap_or_default();
        let drawn = self.sinks.drawn();
        read(&Wants {
            me: &me,
            visible: self.visible,
            watched: &watched,
            drawn: &drawn,
        })
    }

    fn screen_wanted(&self, base: &str) -> bool {
        self.wants(|w| wanted(VideoKind::Screen, base, w))
    }

    /// `refreshViewerSubscriptions`, the startup timers of the screens shown, and
    /// each camera's requested size.
    fn refresh(&mut self) {
        let wanted_screens: BTreeSet<String> = self.wants(|w| {
            w.drawn
                .iter()
                .filter(|(base, kind)| *kind == VideoKind::Screen && wanted(*kind, base, w))
                .map(|(base, _)| base.clone())
                .collect()
        });
        let now = self.now();
        self.startup.retain(|base, _| wanted_screens.contains(base));
        for base in &wanted_screens {
            self.startup
                .entry(base.clone())
                .or_insert_with(|| FirstFrame::new(now));
        }
        let Some(live) = self.live.as_ref() else {
            return;
        };
        let decisions: Vec<(RemoteTrackPublication, bool)> = self.wants(|w| {
            let mut out = Vec::new();
            for participant in live.room.remote_participants().values() {
                let identity = participant.identity().0;
                for publication in participant.track_publications().values() {
                    if publication.kind() != TrackKind::Video {
                        continue;
                    }
                    let desired = wanted(kind_of(publication.source()), &identity, w);
                    out.push((publication.clone(), desired));
                }
            }
            out
        });
        for (publication, desired) in decisions {
            if publication.is_desired() != desired {
                publication.set_subscribed(desired);
            }
        }
        for entry in live.tracks.values() {
            if entry.kind == VideoKind::Camera {
                let sizes = self.sinks.sizes(&entry.base, VideoKind::Camera);
                if !sizes.is_empty() {
                    let (w, h) = camera_dimensions(sizes);
                    entry
                        .publication
                        .update_video_dimensions(TrackDimension(w, h));
                }
            }
        }
        self.publish_tiles();
    }

    async fn act(&mut self, action: Action) -> Option<Attempt> {
        self.close().await;
        match action {
            Action::Disconnect => None,
            Action::Connect { target, generation } => {
                self.generation = generation;
                Some(Box::pin(join(self.state, target, generation)))
            }
        }
    }

    async fn joined(
        &mut self,
        generation: u64,
        joined: Result<Joined, Failure>,
    ) -> Option<mpsc::UnboundedReceiver<RoomEvent>> {
        match joined {
            Ok(Joined { room, events }) if generation == self.generation => {
                self.live = Some(Live {
                    generation,
                    room,
                    tracks: HashMap::new(),
                    reconnect_at: None,
                });
                self.report(generation, Status::Connected);
                self.refresh();
                Some(events)
            }
            Ok(Joined { room, .. }) => {
                close_room(&room).await;
                None
            }
            Err(Failure::Stale) => {
                self.report(generation, Status::Retry);
                None
            }
            Err(Failure::Room(detail)) => {
                if generation != self.generation {
                    return None;
                }
                if crate::media_tokens::authentication_error(&detail)
                    && let Some(message) = crate::media_tokens::request(
                        &mut self.state.write(),
                        crate::protocol::MediaTokenKind::Screen,
                    )
                {
                    self.gateway.send(message);
                }
                let detail = crate::media_tokens::error_detail(&detail);
                eprintln!("[screen] screen room connection failed: {detail}");
                self.state.write().error_toast = Some(format!(
                    "Couldn't connect to the screen stream: {detail}. Retrying…"
                ));
                self.report(generation, Status::Retry);
                None
            }
            Err(Failure::Key(detail)) => {
                eprintln!("[screen] e2ee setup failed: {detail}");
                self.state.write().error_toast = Some(format!(
                    "Encryption could not be enabled for this call ({detail}). \
                     The stream room was not joined, so nothing was sent in the clear; \
                     leave and rejoin the channel to try again."
                ));
                self.report(generation, Status::Retry);
                None
            }
        }
    }

    /// One room event; `false` once the room is gone.
    fn on_event(&mut self, event: RoomEvent) -> bool {
        if self.live.is_none() {
            return false;
        }
        match event {
            RoomEvent::TrackPublished { .. } | RoomEvent::Reconnected => {
                self.set_reconnect(None);
                self.refresh();
            }
            RoomEvent::TrackSubscribed {
                track: RemoteTrack::Video(track),
                publication,
                participant,
            } => self.subscribed(track, publication, participant),
            RoomEvent::TrackUnsubscribed { publication, .. } => {
                self.unsubscribed(publication.sid().as_str());
            }
            RoomEvent::TrackUnpublished { publication, .. } => {
                let sid = publication.sid().as_str().to_string();
                self.reports.remove(&sid);
                self.unsubscribed(&sid);
            }
            RoomEvent::DataReceived {
                payload,
                topic,
                participant: Some(participant),
                ..
            } => {
                if let Some(status) = parse_status(topic.as_deref(), &payload)
                    && participant
                        .track_publications()
                        .keys()
                        .any(|sid| sid.as_str() == status.sid)
                {
                    let now = self.now();
                    record_status(&mut self.reports, status, now);
                }
            }
            RoomEvent::E2eeStateChanged { participant, state } => {
                use livekit::webrtc::native::frame_cryptor::EncryptionState;
                if !matches!(state, EncryptionState::Ok | EncryptionState::New) {
                    eprintln!(
                        "[screen] cannot decrypt media from {}: {state:?}",
                        participant.identity().0
                    );
                    if !self.state.peek().media_undecryptable {
                        self.state.write().media_undecryptable = true;
                    }
                    let channel = self.state.peek().server_voice_channel();
                    if matches!(
                        state,
                        EncryptionState::DecryptionFailed | EncryptionState::MissingKey
                    ) && Instant::now() >= self.key_retry_at
                        && let Some(channel) = channel
                    {
                        self.state.write().resync_media_key(channel);
                        self.key_retry_at = Instant::now() + KEY_RETRY;
                    }
                }
            }
            RoomEvent::ConnectionStateChanged(ConnectionState::Reconnecting)
            | RoomEvent::Reconnecting => {
                eprintln!("[screen] screen room disconnected: reconnecting");
                let at = Instant::now() + RECONNECT_PATIENCE;
                if let Some(live) = self.live.as_mut() {
                    live.reconnect_at.get_or_insert(at);
                }
            }
            RoomEvent::ConnectionStateChanged(ConnectionState::Connected) => {
                self.set_reconnect(None);
            }
            RoomEvent::Disconnected { reason } => {
                eprintln!("[screen] screen room disconnected: {reason:?}; reconnecting");
                let generation = self.live.as_ref().map_or(0, |l| l.generation);
                self.clear_tracks();
                self.live = None;
                self.report(generation, Status::Retry);
                return false;
            }
            _ => {}
        }
        true
    }

    fn set_reconnect(&mut self, at: Option<Instant>) {
        if let Some(live) = self.live.as_mut() {
            live.reconnect_at = at;
        }
    }

    fn subscribed(
        &mut self,
        track: RemoteVideoTrack,
        publication: RemoteTrackPublication,
        participant: RemoteParticipant,
    ) {
        let identity = participant.identity().0;
        let base = base_identity(&identity).to_string();
        let kind = kind_of(publication.source());
        let sid = publication.sid().as_str().to_string();
        let now = self.now();
        if kind == VideoKind::Screen {
            self.policies.remove(&sid);
            publication.set_video_quality(VideoQuality::High);
            if self.startup.contains_key(&base) {
                self.startup.insert(base.clone(), FirstFrame::new(now));
            }
            self.stats_track = Some(sid.clone());
        }
        self.tracks_seen += 1;
        let pump = Pump::start(
            NativeVideoStream::new(track.rtc_track()),
            self.sinks.clone(),
            base.clone(),
            kind,
        );
        let Some(live) = self.live.as_mut() else {
            return;
        };
        live.tracks.insert(
            sid,
            Entry {
                base,
                kind,
                publication,
                participant,
                track,
                pump,
                health: None,
                first_frame: false,
                number: self.tracks_seen,
                last_frames: (0, Instant::now()),
                fps: None,
            },
        );
        self.refresh();
    }

    fn unsubscribed(&mut self, sid: &str) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        if live.tracks.remove(sid).is_none() {
            return;
        }
        self.policies.remove(sid);
        if self.stats_track.as_deref() == Some(sid) {
            self.stats_track = None;
            if self.stats_on {
                self.post_stats(&super::stats::inactive());
            }
        }
        self.publish_tiles();
    }

    /// `clearRemoteTracks`.
    fn clear_tracks(&mut self) {
        self.recoveries.clear();
        self.reports.clear();
        self.policies.clear();
        self.resubscribe.clear();
        self.stats_track = None;
        if let Some(live) = self.live.as_mut() {
            live.tracks.clear();
        }
        if self.state.peek().screen_share_in_stats.is_some() {
            self.post_stats(&super::stats::inactive());
        }
        self.publish_tiles();
    }

    async fn close(&mut self) {
        self.clear_tracks();
        if let Some(live) = self.live.take() {
            close_room(&live.room).await;
        }
    }

    fn next_wake(&self) -> Option<Instant> {
        let resubscribe = self.resubscribe.iter().map(|(at, ..)| *at).min();
        let reconnect = self.live.as_ref().and_then(|l| l.reconnect_at);
        [resubscribe, reconnect].into_iter().flatten().min()
    }

    fn timers(&mut self) {
        let now = Instant::now();
        let due: Vec<_> = {
            let (due, later) = self.resubscribe.drain(..).partition(|(at, ..)| *at <= now);
            self.resubscribe = later;
            due
        };
        for (_, base, sid, generation) in due {
            let Some(live) = self.live.as_ref() else {
                break;
            };
            if live.generation != generation || !self.screen_wanted(&base) {
                continue;
            }
            let Some(publication) = screen_publication(&live.room, &base) else {
                continue;
            };
            if publication.sid().as_str() != sid {
                continue;
            }
            publication.set_subscribed(true);
            let own = base == self.me();
            let poor = live
                .tracks
                .get(&sid)
                .is_some_and(|e| e.participant.connection_quality() == ConnectionQuality::Poor);
            if publication.track().is_some()
                && initial_quality(own, poor, self.policies.get(&sid)) == Some(Layer::High)
            {
                publication.set_video_quality(VideoQuality::High);
            }
        }
        let Some(live) = self.live.as_mut() else {
            return;
        };
        if live.reconnect_at.is_some_and(|at| at <= now) {
            live.reconnect_at = None;
            if live.room.connection_state() != ConnectionState::Connected {
                eprintln!(
                    "[screen] screen room disconnected: Video reconnection timed out; reconnecting"
                );
                let generation = live.generation;
                self.report(generation, Status::Retry);
            }
        }
    }

    /// `recoverScreen`.
    fn recover_screen(&mut self, base: &str) {
        let Some(live) = self.live.as_ref() else {
            return;
        };
        if !self.screen_wanted(base) || live.room.connection_state() != ConnectionState::Connected {
            return;
        }
        let publication = screen_publication(&live.room, base);
        let generation = live.generation;
        let now = self.now();
        match recover(&mut self.recoveries, base, publication.is_some(), now) {
            Repair::Wait => {}
            Repair::Redial => {
                self.repairs
                    .redialled
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                eprintln!(
                    "[screen] screen room disconnected: No decodable video arrived; retrying the video room"
                );
                self.report(generation, Status::Retry);
            }
            Repair::Resubscribe => {
                let Some(publication) = publication else {
                    return;
                };
                self.repairs
                    .resubscribed
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                publication.set_subscribed(false);
                self.resubscribe.push((
                    Instant::now() + Duration::from_millis(RESUBSCRIBE_AFTER_MS),
                    base.to_string(),
                    publication.sid().as_str().to_string(),
                    generation,
                ));
            }
        }
    }

    /// Once a second: `previewStats` for each screen shown, `awaitFirstFrame`'s
    /// timers, and `pollRemoteScreenStats` while Diagnostics is open.
    async fn tick(&mut self) {
        let now = self.now();
        let me = self.me();
        let diagnostics = self.state.peek().media_diagnostics;
        if diagnostics != self.stats_on {
            self.stats_on = diagnostics;
            self.stats_epoch += 1;
            if !diagnostics {
                self.post_stats(&super::stats::inactive());
            }
        }
        let mut readings = HashMap::new();
        let mut first_frames = Vec::new();
        if let Some(live) = self.live.as_mut() {
            for (sid, entry) in live.tracks.iter_mut() {
                let frames = entry
                    .pump
                    .shown
                    .frames
                    .load(std::sync::atomic::Ordering::Relaxed);
                let elapsed = entry.last_frames.1.elapsed().as_secs_f64();
                if elapsed > 0.0 {
                    entry.fps = Some(frames.saturating_sub(entry.last_frames.0) as f64 / elapsed);
                }
                entry.last_frames = (frames, Instant::now());
                if frames > 0 && !entry.first_frame {
                    entry.first_frame = true;
                    first_frames.push((sid.clone(), entry.base.clone(), entry.kind));
                }
                let screen_shown = entry.kind == VideoKind::Screen && entry.base != me;
                let for_stats =
                    self.stats_on && self.stats_track.as_deref().is_none_or(|s| s == sid);
                if screen_shown || for_stats {
                    let stats = entry.track.get_stats().await.unwrap_or_default();
                    readings.insert(sid.clone(), stats);
                }
            }
        }
        for (sid, base, kind) in first_frames {
            if kind != VideoKind::Screen {
                continue;
            }
            if let Some(first) = self.startup.get_mut(&base) {
                first.arrived = true;
            }
            self.initial_quality(&sid, &base);
        }
        let shown: Vec<String> = self.startup.keys().cloned().collect();
        for base in shown {
            self.preview(&base, &readings, now);
            let due = self.startup.get_mut(&base).is_some_and(|f| f.due(now));
            if due {
                self.recover_screen(&base);
            }
        }
        if self.stats_on {
            self.poll_remote_stats(&readings, now);
        }
        self.publish_tiles();
    }

    fn initial_quality(&self, sid: &str, base: &str) {
        let Some(entry) = self.live.as_ref().and_then(|l| l.tracks.get(sid)) else {
            return;
        };
        let poor = entry.participant.connection_quality() == ConnectionQuality::Poor;
        if initial_quality(base == self.me(), poor, self.policies.get(sid)) == Some(Layer::High) {
            entry.publication.set_video_quality(VideoQuality::High);
        }
    }

    /// `previewStats` for one shown screen.
    fn preview(
        &mut self,
        base: &str,
        readings: &HashMap<String, Vec<livekit::webrtc::stats::RtcStats>>,
        now: u64,
    ) {
        let waiting = self.startup.get(base).is_some_and(|f| f.waiting(now));
        let entry_sid = self.live.as_ref().and_then(|l| {
            l.tracks
                .iter()
                .find(|(_, e)| e.kind == VideoKind::Screen && e.base == base)
                .map(|(sid, _)| sid.clone())
        });
        let mut tile = Tile {
            health_reason: if waiting { "waiting-video" } else { "" },
            stalled: waiting,
            ..Tile::default()
        };
        let Some(sid) = entry_sid else {
            self.set_tile(base, VideoKind::Screen, tile);
            return;
        };
        let wanted = self.screen_wanted(base);
        let mut recover = false;
        let mut forget = false;
        let mut requests = Vec::new();
        {
            let live = self.live.as_mut().expect("entry found above");
            let entry = live.tracks.get_mut(&sid).expect("entry found above");
            tile.subscribed = true;
            tile.frames = entry
                .pump
                .shown
                .frames
                .load(std::sync::atomic::Ordering::Relaxed);
            let poor = entry.participant.connection_quality() == ConnectionQuality::Poor;
            let found = readings
                .get(&sid)
                .and_then(|r| super::stats::inbound_video(r));
            if !wanted {
                entry.health = None;
            }
            if let Some((inbound, _)) = found {
                let (w, h, fps) = super::stats::received(inbound);
                tile.size = if cfg!(target_os = "android") {
                    entry.pump.shown.size()
                } else {
                    w.zip(h)
                };
                tile.fps = fps;
                let presented = super::stats::Presented {
                    playback_id: self
                        .sinks
                        .drawn()
                        .contains(&(base.to_string(), VideoKind::Screen))
                        .then(|| format!("screenshare-viewer-{base}")),
                    frames: Some(tile.frames),
                };
                let fresh = self
                    .reports
                    .get(&sid)
                    .filter(|r| now.saturating_sub(r.at) < super::policy::REPORT_FRESH_MS)
                    .map(|r| r.status.clone());
                let mut health_reason = "";
                if wanted {
                    let sample = super::stats::sample(inbound, &presented, now as f64);
                    health_reason = inbound_health(&mut entry.health, &sample, fresh.as_ref(), now);
                }
                if let Some(progress) = entry.health.as_ref() {
                    if progress.recover && wanted {
                        recover = true;
                    } else if progress.stalled_since.is_none()
                        && now.saturating_sub(progress.started) >= RECOVERY_FORGOTTEN_MS
                    {
                        forget = true;
                    }
                    tile.stalled = tile.stalled || progress.stalled_since.is_some();
                }
                let (quality, layers) = quality_step(
                    self.reports.get_mut(&sid),
                    &mut self.policies,
                    &sid,
                    (f64::from(w.unwrap_or(0)), f64::from(h.unwrap_or(0))),
                    poor,
                    now,
                );
                tile.quality_reason = quality.unwrap_or("");
                requests = layers;
                if !(waiting && health_reason.is_empty()) {
                    tile.health_reason = health_reason;
                }
            }
            for layer in &requests {
                entry.publication.set_video_quality(match layer {
                    Layer::Medium => VideoQuality::Medium,
                    Layer::High => VideoQuality::High,
                });
            }
        }
        if recover {
            self.recover_screen(base);
        } else if forget {
            self.recoveries.remove(base);
        }
        self.set_tile(base, VideoKind::Screen, tile);
    }

    /// `pollRemoteScreenStats`: the newest screen, or any other once it is gone.
    fn poll_remote_stats(
        &mut self,
        readings: &HashMap<String, Vec<livekit::webrtc::stats::RtcStats>>,
        now: u64,
    ) {
        let me = self.me();
        let Some(live) = self.live.as_ref() else {
            self.post_stats(&super::stats::inactive());
            return;
        };
        let sid = self
            .stats_track
            .clone()
            .filter(|sid| live.tracks.contains_key(sid))
            .or_else(|| {
                live.tracks
                    .iter()
                    .find(|(_, e)| e.kind == VideoKind::Screen && e.base != me)
                    .map(|(sid, _)| sid.clone())
            });
        let Some(sid) = sid else {
            self.post_stats(&super::stats::inactive());
            return;
        };
        self.stats_track = Some(sid.clone());
        let entry = &live.tracks[&sid];
        let message = match readings
            .get(&sid)
            .and_then(|r| super::stats::inbound_video(r))
        {
            None => super::stats::waiting(&sid),
            Some((inbound, codec)) => {
                let presented = super::stats::Presented {
                    playback_id: Some(format!("screenshare-viewer-{}", entry.base)),
                    frames: Some(
                        entry
                            .pump
                            .shown
                            .frames
                            .load(std::sync::atomic::Ordering::Relaxed),
                    ),
                };
                let key = format!("{}/{}/{}", self.stats_epoch, entry.number, inbound.rtc.id);
                super::stats::diagnostic(&sid, &key, inbound, codec, &presented, now as f64)
            }
        };
        self.post_stats(&message);
    }

    fn post_stats(&mut self, message: &serde_json::Value) {
        let stats = self.stats.update(message, false);
        if self.state.peek().screen_share_in_stats != stats {
            self.state.write().screen_share_in_stats = stats;
        }
    }

    fn set_tile(&self, base: &str, kind: VideoKind, tile: Tile) {
        self.tiles
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert((base.to_string(), kind), tile);
    }

    /// Every received track and every screen shown, for the strip.
    fn publish_tiles(&self) {
        let mut tiles = Tiles::new();
        let previous = self
            .tiles
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        let now = self.now();
        for base in self.startup.keys() {
            let key = (base.clone(), VideoKind::Screen);
            let waiting = self.startup.get(base).is_some_and(|f| f.waiting(now));
            let tile = previous.get(&key).cloned().unwrap_or(Tile {
                health_reason: if waiting { "waiting-video" } else { "" },
                stalled: waiting,
                ..Tile::default()
            });
            tiles.insert(key, tile);
        }
        if let Some(live) = self.live.as_ref() {
            for entry in live.tracks.values() {
                let key = (entry.base.clone(), entry.kind);
                let frames = entry
                    .pump
                    .shown
                    .frames
                    .load(std::sync::atomic::Ordering::Relaxed);
                let tile = tiles
                    .entry(key.clone())
                    .or_insert_with(|| previous.get(&key).cloned().unwrap_or_default());
                tile.subscribed = true;
                tile.frames = frames;
                if entry.kind == VideoKind::Camera {
                    tile.size = entry.pump.shown.size();
                    tile.fps = entry.fps;
                } else if cfg!(target_os = "android") {
                    tile.size = entry.pump.shown.size();
                }
            }
        }
        *self
            .tiles
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = tiles;
    }
}

/// `screenPublication`: the screen a person publishes, under any of their identities.
fn screen_publication(room: &Room, base: &str) -> Option<RemoteTrackPublication> {
    let mut found = None;
    for participant in room.remote_participants().values() {
        if base_identity(&participant.identity().0) != base {
            continue;
        }
        for publication in participant.track_publications().values() {
            if publication.kind() == TrackKind::Video
                && kind_of(publication.source()) == VideoKind::Screen
            {
                found = Some(publication.clone());
            }
        }
    }
    found
}

/// `connect`: the call's key first, so nothing is received before it can be read (trap 29).
async fn join(
    state: Store<AppState>,
    target: Target,
    generation: u64,
) -> (u64, Result<Joined, Failure>) {
    let result = async {
        let guard = crate::media_tokens::CallGuard::new(&state.peek());
        #[cfg(target_os = "android")]
        crate::android::ensure_media_ready()
            .await
            .map_err(Failure::Room)?;
        let channel = state.peek().server_voice_channel();
        if let Some(channel) = channel
            && let Err(error) = crate::e2ee::ensure_channel_key(channel, state).await
        {
            return Err(if guard.current(&state.peek()) {
                Failure::Key("The channel key did not arrive".into())
            } else {
                let _ = error;
                Failure::Stale
            });
        }
        if !guard.current(&state.peek()) {
            return Err(Failure::Stale);
        }
        let options = crate::features::voice::screen_room_options(&target.ice_servers);
        let (room, events) = Room::connect(&target.url, &target.token, options)
            .await
            .map_err(|e| Failure::Room(e.to_string()))?;
        let room = Arc::new(room);
        crate::e2ee::register_room(&room, crate::e2ee::RoomKind::Screen);
        if !guard.current(&state.peek()) {
            close_room(&room).await;
            return Err(Failure::Stale);
        }
        Ok(Joined { room, events })
    }
    .await;
    (generation, result)
}

async fn close_room(room: &Room) {
    match tokio::time::timeout(crate::features::voice::ROOM_CLOSE_TIMEOUT, room.close()).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => eprintln!("[screen] viewer room close failed: {e}"),
        Err(_) => eprintln!("[screen] viewer room close timed out"),
    }
}
