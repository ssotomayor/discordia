use std::collections::HashMap;
use std::time::{Duration, Instant};

use libwebrtc::{
    audio_track::RtcAudioTrack,
    media_stream_track::MediaStreamTrack,
    peer_connection::{
        AnswerOptions, IceGatheringState, OfferOptions, PeerConnection, PeerConnectionState,
    },
    peer_connection_factory::{
        ContinualGatheringPolicy, IceServer, IceTransportsType, PeerConnectionFactory,
        RtcConfiguration,
    },
    session_description::{SdpType, SessionDescription},
};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use uuid::Uuid;

pub use super::dm_call_view::{CallView, Phase};
use crate::nostr::calls::{Body, EndReason, Signal as CallSignal};
use crate::service_task::Task;
use crate::state::{AppState, VoicePhase};
use crate::store::{Store, prelude::*};
use stage::{Effect, Event, Job, Next, Stage, Transition};

#[path = "dm_call_stage.rs"]
mod stage;

pub enum Action {
    Start(String),
    Accept,
    End,
}

pub struct Incoming {
    pub author: String,
    pub signal: CallSignal,
}

pub enum Command {
    Action(Action),
    HandoffReady {
        call_id: Uuid,
        result: Result<(), String>,
    },
    Incoming(Incoming),
    Published {
        call_id: Uuid,
        accepted: bool,
    },
    Native {
        call_id: Uuid,
        event: NativeEvent,
    },
}

pub enum NativeEvent {
    State(PeerConnectionState),
    Track(libwebrtc::audio_track::RtcAudioTrack),
    Description(Result<(bool, String), String>),
    RemoteDescription(Result<(), String>),
}

struct Session {
    id: Uuid,
    incoming: bool,
    started_at: i64,
    peer: String,
    remote_device: Option<Uuid>,
    stage: Stage,
    media: Option<Media>,
    #[cfg(target_os = "android")]
    _background_call: Option<crate::android::BackgroundCall>,
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(job) = self.stage.job() {
            job.cancel();
        }
    }
}

/// The call's microphone and playback: the voice engine's, reached through `ports::call_audio`.
pub(crate) trait CallAudio {
    fn track(&self) -> RtcAudioTrack;
    fn microphone_error(&self) -> Option<String>;
    fn receive(&mut self, track: RtcAudioTrack, peer: String);
    fn update(&mut self, state: Store<AppState>);
}

struct Media {
    connection: PeerConnection,
    audio: Option<Box<dyn CallAudio>>,
}

impl Drop for Media {
    fn drop(&mut self) {
        self.audio.take();
        self.connection.on_track(None);
        self.connection.on_connection_state_change(None);
        self.connection.close();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handled {
    Refused,
    Applied,
    /// Applied, and the call is to be answered once the voice service is ready.
    Answer,
}

pub fn spawn_service(
    our_key: String,
    state: Store<AppState>,
    outgoing: UnboundedSender<(String, CallSignal)>,
    records: UnboundedSender<crate::nostr::call_history::Record>,
    handoff: crate::voice_handoff::Bridge,
) -> UnboundedSender<Command> {
    let (tx, mut rx) = unbounded_channel();
    let service_tx = tx.clone();
    crate::service_task::spawn(async move {
        let mut actor = Actor {
            our_key,
            device: Uuid::new_v4(),
            state,
            outgoing,
            records,
            tx: service_tx,
            handoff,
            session: None,
            finished: HashMap::new(),
        };
        let mut tick = tokio::time::interval(Duration::from_millis(150));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                command = rx.recv() => match command {
                    Some(Command::Action(Action::Accept)) => {
                        if actor.press_accept() {
                            actor.perform_action(Action::Accept).await;
                        }
                    },
                    Some(Command::Action(action)) => actor.perform_action(action).await,
                    Some(Command::HandoffReady { call_id, result }) => {
                        if actor.complete_handoff(call_id, result) {
                            actor.perform_action(Action::Accept).await;
                        }
                    },
                    Some(Command::Incoming(incoming)) => actor.incoming(incoming),
                    Some(Command::Native { call_id, event }) => actor.native(call_id, event),
                    Some(Command::Published { call_id, accepted: false }) if actor.session.as_ref().is_some_and(|s| s.id == call_id) => {
                        actor.handle(Event::Unpublished);
                    },
                    Some(Command::Published { .. }) => {},
                    None => break,
                },
                _ = tick.tick() => actor.tick(),
            }
        }
    });
    tx
}

struct Actor {
    our_key: String,
    device: Uuid,
    state: Store<AppState>,
    outgoing: UnboundedSender<(String, CallSignal)>,
    records: UnboundedSender<crate::nostr::call_history::Record>,
    tx: UnboundedSender<Command>,
    handoff: crate::voice_handoff::Bridge,
    session: Option<Session>,
    finished: HashMap<(String, Uuid), Instant>,
}

pub(crate) fn guild_busy(state: &AppState) -> bool {
    state.server_voice_channel().is_some()
        || state.voice.channel_id().is_some()
        || matches!(
            state.voice.phase(),
            VoicePhase::Connecting | VoicePhase::Connected
        )
}

impl Actor {
    /// Every change to the current call's stage passes through here.
    fn handle(&mut self, event: Event) -> Handled {
        let Some(current) = self.session.as_ref().map(|s| s.stage) else {
            return Handled::Refused;
        };
        let Some(Transition { effects, next }) =
            stage::transition(current, event, Instant::now(), &mut |job| self.start(job))
        else {
            return Handled::Refused;
        };
        let mut handled = Handled::Applied;
        for effect in effects {
            match effect {
                Effect::Record(outcome) => self.history(outcome),
                Effect::Send(body) => self.send(body),
                Effect::Bind(device) => {
                    if let Some(s) = &mut self.session {
                        s.remote_device = Some(device);
                    }
                }
                Effect::Answer => handled = Handled::Answer,
            }
        }
        match next {
            Next::Stay => {}
            Next::To(stage) => {
                if let Some(s) = &mut self.session {
                    s.stage = stage;
                }
            }
            Next::End(ending) => {
                if let Some(outcome) = ending.record {
                    self.history(outcome);
                }
                if let Some(reason) = ending.signal {
                    self.send(Body::End { reason });
                }
                if let Some(s) = self.session.take() {
                    self.remember(s.peer.clone(), s.id);
                }
                if let Some(toast) = ending.toast {
                    self.state.write().error_toast = Some(toast);
                }
            }
        }
        self.update_view();
        handled
    }

    fn start(&mut self, job: Job) -> Result<Task, String> {
        match job {
            Job::Handoff => {
                let call_id = self.session.as_ref().ok_or("Call ended")?.id;
                let bridge = self.handoff.clone();
                let state = self.state;
                let tx = self.tx.clone();
                Ok(crate::service_task::spawn(async move {
                    let result = bridge.leave(state).await;
                    let _ = tx.send(Command::HandoffReady { call_id, result });
                }))
            }
            Job::Describe(offer) => self.describe(offer),
            Job::ApplyAnswer(sdp) => {
                let s = self.session.as_ref().ok_or("Call ended")?;
                let peer = s.media.as_ref().ok_or("Call ended")?.connection.clone();
                let tx = self.tx.clone();
                let id = s.id;
                Ok(crate::service_task::spawn(async move {
                    let result = apply_description(&peer, &sdp, SdpType::Answer).await;
                    if tx
                        .send(Command::Native {
                            call_id: id,
                            event: NativeEvent::RemoteDescription(result),
                        })
                        .is_err()
                    {
                        peer.close();
                    }
                }))
            }
        }
    }

    async fn perform_action(&mut self, action: Action) {
        #[cfg(target_os = "android")]
        let start_voice = self.needs_voice_start(&action);
        #[cfg(target_os = "android")]
        if start_voice && let Err(error) = crate::android::prepare_voice().await {
            if matches!(action, Action::Accept) {
                self.handle(Event::Fail(error));
            } else {
                self.state.write().error_toast = Some(error);
            }
            return;
        }
        self.action(action);
        #[cfg(target_os = "android")]
        if start_voice
            && self.session.as_ref().is_some_and(|session| {
                matches!(session.stage.phase(), Phase::Ringing | Phase::Connecting)
                    && session._background_call.is_none()
            })
        {
            match crate::android::BackgroundCall::start().await {
                Ok(guard) => {
                    if let Some(session) = &mut self.session {
                        session._background_call = Some(guard);
                    }
                }
                Err(error) => {
                    self.handle(Event::Fail(error));
                }
            }
        }
    }

    /// Whether to go on and answer; in guild voice this starts the handoff instead.
    fn press_accept(&mut self) -> bool {
        let guild_busy = guild_busy(&self.state.peek());
        self.handle(Event::Press { guild_busy }) == Handled::Answer
    }

    fn complete_handoff(&mut self, call_id: Uuid, result: Result<(), String>) -> bool {
        if self.session.as_ref().is_none_or(|s| s.id != call_id) {
            return false;
        }
        let guild_busy = guild_busy(&self.state.peek());
        self.handle(Event::HandoffDone { result, guild_busy }) == Handled::Answer
    }

    #[cfg(any(target_os = "android", test))]
    fn needs_voice_start(&self, action: &Action) -> bool {
        if guild_busy(&self.state.peek()) {
            return false;
        }
        match action {
            Action::Start(peer) => {
                self.session.is_none()
                    && peer != &self.our_key
                    && peer.len() == 64
                    && hex::decode(peer).is_ok()
            }
            Action::Accept => self
                .session
                .as_ref()
                .is_some_and(|s| matches!(s.stage.phase(), Phase::Incoming | Phase::Switching)),
            Action::End => false,
        }
    }

    fn emit(&self, peer: &str, id: Uuid, target: Option<Uuid>, body: Body) {
        let signal = CallSignal {
            version: 1,
            call_id: id,
            device: self.device,
            target,
            sent_at: if matches!(body, Body::Invite) {
                self.session
                    .as_ref()
                    .map(|session| session.started_at)
                    .unwrap_or_else(|| chrono::Utc::now().timestamp())
            } else {
                chrono::Utc::now().timestamp()
            },
            body,
        };
        if self.outgoing.send((peer.into(), signal)).is_err() {
            tracing::warn!("DM call signaling service stopped");
        }
    }

    fn send(&self, body: Body) {
        if let Some(s) = &self.session {
            self.emit(&s.peer, s.id, s.remote_device, body);
        }
    }

    fn update_view(&mut self) {
        self.state.write().dm_call = self.session.as_ref().map(|s| CallView {
            call_id: s.id,
            peer: s.peer.clone(),
            phase: s.stage.phase(),
            microphone_error: s
                .media
                .as_ref()
                .and_then(|media| media.audio.as_ref())
                .and_then(|audio| audio.microphone_error()),
        });
    }

    fn history(&mut self, outcome: crate::nostr::call_history::Outcome) {
        use crate::nostr::call_history::{self, Outcome, Record};
        let Some(session) = &self.session else {
            return;
        };
        let record = Record {
            version: 1,
            call_id: session.id,
            started_at: session.started_at,
            outcome,
            caller: if session.incoming {
                session.peer.clone()
            } else {
                self.our_key.clone()
            },
            callee: if session.incoming {
                self.our_key.clone()
            } else {
                session.peer.clone()
            },
        };
        let author = if outcome == Outcome::Failed {
            &self.our_key
        } else if matches!(outcome, Outcome::Started | Outcome::Missed) {
            &record.caller
        } else {
            &record.callee
        };
        call_history::merge(
            &mut self.state.write(),
            &self.our_key,
            record.clone(),
            author,
            chrono::Utc::now().timestamp(),
        );
        if author == &self.our_key {
            let _ = self.records.send(record);
        }
    }

    fn remember(&mut self, peer: String, id: Uuid) {
        if self.finished.len() >= 256
            && let Some(oldest) = self
                .finished
                .iter()
                .min_by_key(|(_, time)| **time)
                .map(|(key, _)| key.clone())
        {
            self.finished.remove(&oldest);
        }
        self.finished.insert((peer, id), Instant::now());
    }

    fn begin(&mut self, session: Session) {
        self.session = Some(session);
        self.history(crate::nostr::call_history::Outcome::Started);
    }

    fn action(&mut self, action: Action) {
        match action {
            Action::Start(peer) => {
                if self.session.is_some() || guild_busy(&self.state.peek()) {
                    self.state.write().error_toast =
                        Some("End your current voice session before starting a DM call.".into());
                    return;
                }
                if peer == self.our_key || peer.len() != 64 || hex::decode(&peer).is_err() {
                    return;
                }
                self.state
                    .write()
                    .choose_dm(&peer, Some(crate::state::DmChoice::Accepted));
                self.begin(Session {
                    id: Uuid::new_v4(),
                    incoming: false,
                    started_at: chrono::Utc::now().timestamp(),
                    peer,
                    remote_device: None,
                    stage: Stage::ringing(Instant::now()),
                    media: None,
                    #[cfg(target_os = "android")]
                    _background_call: None,
                });
                self.send(Body::Invite);
                self.update_view();
            }
            Action::Accept => {
                let guild_busy = guild_busy(&self.state.peek());
                self.handle(Event::Accept { guild_busy });
            }
            Action::End => {
                self.handle(Event::Hangup);
            }
        }
    }

    fn incoming(&mut self, incoming: Incoming) {
        let Incoming { author, signal } = incoming;
        if author == self.our_key {
            return;
        }
        let offset = self.state.peek().clock_offset(&author);
        let now = crate::nostr::calls::sender_now(chrono::Utc::now().timestamp(), offset);
        if let Err(reason) = signal.validate(now) {
            tracing::warn!(%reason, call_id = %signal.call_id, clock_offset = offset, "Rejected queued DM call signal");
            return;
        }
        let known = {
            let s = self.state.peek();
            s.dm_standing(&author) == crate::state::DmStanding::Inbox
                && (s.contacts.contains(&author)
                    || s.dms.iter().any(|dm| dm.other_pubkey == author))
        };
        if !known {
            return;
        }
        let ours = self
            .session
            .as_ref()
            .is_some_and(|s| s.id == signal.call_id && s.peer == author);
        if signal.target.is_some_and(|target| target != self.device) {
            if matches!(signal.body, Body::Offer { .. }) && ours {
                self.handle(Event::AnsweredElsewhere);
            }
            return;
        }
        if self
            .finished
            .contains_key(&(author.clone(), signal.call_id))
        {
            return;
        }
        if matches!(signal.body, Body::Invite) {
            if self.finished.len() >= 256 || ours {
                return;
            }
            // A simultaneous outgoing call yields on the same key ordering at both ends.
            if self
                .session
                .as_ref()
                .is_some_and(|s| s.peer == author && s.stage.phase() == Phase::Ringing)
                && self.our_key > author
            {
                self.handle(Event::Hangup);
            }
            if self.session.is_some() {
                let _ = self.records.send(crate::nostr::call_history::Record {
                    version: 1,
                    call_id: signal.call_id,
                    caller: author.clone(),
                    callee: self.our_key.clone(),
                    started_at: signal.sent_at,
                    outcome: crate::nostr::call_history::Outcome::Busy,
                });
                self.emit(
                    &author,
                    signal.call_id,
                    Some(signal.device),
                    Body::End {
                        reason: EndReason::Busy,
                    },
                );
                self.remember(author, signal.call_id);
                return;
            }
            self.begin(Session {
                id: signal.call_id,
                incoming: true,
                started_at: signal.sent_at,
                peer: author,
                remote_device: Some(signal.device),
                stage: Stage::incoming(Instant::now()),
                media: None,
                #[cfg(target_os = "android")]
                _background_call: None,
            });
            self.update_view();
            return;
        }
        if !ours {
            if matches!(signal.body, Body::End { .. }) {
                self.remember(author, signal.call_id);
            }
            return;
        }
        if self
            .session
            .as_ref()
            .and_then(|s| s.remote_device)
            .is_some_and(|device| device != signal.device)
        {
            return;
        }
        let event = match signal.body {
            Body::Invite => return,
            Body::Accept => Event::Accepted {
                device: signal.device,
            },
            Body::Offer { sdp } => Event::Offer(sdp),
            Body::Answer { sdp } => Event::Answer(sdp),
            Body::End { reason } => Event::Ended(reason),
        };
        self.handle(event);
    }

    /// Creates the call's media and starts making our offer, or the answer to `offer`.
    fn describe(&mut self, offer: Option<String>) -> Result<Task, String> {
        #[cfg(target_os = "android")]
        crate::android::check_voice_ready()?;
        let factory = PeerConnectionFactory::default();
        let connection = factory
            .create_peer_connection(ice_configuration()?)
            .map_err(|e| e.to_string())?;
        let audio = match crate::ports::call_audio(&factory, self.state) {
            Ok(audio) => audio,
            Err(error) => {
                connection.close();
                return Err(error);
            }
        };
        if let Err(error) = connection.add_track(audio.track().into(), &["dm-voice"]) {
            connection.close();
            return Err(error.to_string());
        }
        let Some(s) = &mut self.session else {
            connection.close();
            return Err("Call ended".into());
        };
        let id = s.id;
        let tx = self.tx.clone();
        connection.on_connection_state_change(Some(Box::new(move |state| {
            if tx
                .send(Command::Native {
                    call_id: id,
                    event: NativeEvent::State(state),
                })
                .is_err()
            {
                tracing::debug!("DM call receiver stopped");
            }
        })));
        let tx = self.tx.clone();
        connection.on_track(Some(Box::new(move |event| {
            if let MediaStreamTrack::Audio(track) = event.track
                && tx
                    .send(Command::Native {
                        call_id: id,
                        event: NativeEvent::Track(track),
                    })
                    .is_err()
            {
                tracing::debug!("DM call receiver stopped");
            }
        })));
        s.media = Some(Media {
            connection: connection.clone(),
            audio: Some(audio),
        });
        let tx = self.tx.clone();
        Ok(crate::service_task::spawn(async move {
            let result = tokio::time::timeout(
                Duration::from_secs(20),
                local_description(&connection, offer),
            )
            .await
            .map_err(|_| "ICE discovery timed out. Check your STUN/TURN configuration.".to_string())
            .and_then(|result| result);
            if tx
                .send(Command::Native {
                    call_id: id,
                    event: NativeEvent::Description(result),
                })
                .is_err()
            {
                connection.close();
            }
        }))
    }

    fn native(&mut self, id: Uuid, event: NativeEvent) {
        let Some(s) = &mut self.session else {
            return;
        };
        if s.id != id {
            return;
        }
        let event = match event {
            NativeEvent::State(PeerConnectionState::Connected) => Event::Connected,
            NativeEvent::State(PeerConnectionState::Disconnected) => Event::Disconnected,
            NativeEvent::State(PeerConnectionState::Failed | PeerConnectionState::Closed) => {
                Event::Lost
            }
            NativeEvent::State(_) => return,
            NativeEvent::Track(track) => {
                if let Some(audio) = s.media.as_mut().and_then(|media| media.audio.as_mut()) {
                    audio.receive(track, s.peer.clone());
                }
                return;
            }
            NativeEvent::Description(result) => Event::Described(result),
            NativeEvent::RemoteDescription(result) => Event::AnswerApplied(result),
        };
        self.handle(event);
    }

    fn tick(&mut self) {
        self.finished
            .retain(|_, ended| ended.elapsed() < Duration::from_secs(120));
        let guild_busy = guild_busy(&self.state.peek());
        if self.handle(Event::Tick { guild_busy }) != Handled::Refused {
            return;
        }
        if let Some(s) = &mut self.session
            && let Some(media) = &mut s.media
            && let Some(audio) = &mut media.audio
        {
            let previous_error = audio.microphone_error();
            audio.update(self.state);
            if let Err(error) =
                sync_voice_bitrate(&media.connection, self.state.peek().voice_bitrate_kbps)
            {
                tracing::debug!(%error, "DM voice bitrate update will retry");
            }
            if previous_error != audio.microphone_error() {
                self.update_view();
            }
        }
    }
}

fn sync_voice_bitrate(connection: &PeerConnection, kbps: u32) -> Result<(), String> {
    let bitrate = u64::from(crate::settings::normalize_voice_bitrate(kbps)) * 1000;
    for sender in connection.senders() {
        let mut parameters = sender.parameters();
        if parameters.encodings.is_empty()
            || parameters
                .encodings
                .iter()
                .all(|encoding| encoding.max_bitrate == Some(bitrate))
        {
            continue;
        }
        for encoding in &mut parameters.encodings {
            encoding.max_bitrate = Some(bitrate);
            encoding.priority = libwebrtc::rtp_parameters::Priority::High;
        }
        sender
            .set_parameters(parameters)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ServerConfig {
    urls: Vec<String>,
    #[serde(default)]
    username: String,
    #[serde(default)]
    password: String,
}

fn ice_configuration() -> Result<RtcConfiguration, String> {
    let raw = std::env::var("DISCORDIA_DM_ICE_SERVERS")
        .unwrap_or_else(|_| "[{\"urls\":[\"stun:stun.cloudflare.com:3478\"]}]".into());
    let relay_only = std::env::var("DISCORDIA_DM_RELAY_ONLY").is_ok_and(|value| value == "1");
    parse_ice_configuration(&raw, relay_only)
}

fn parse_ice_configuration(raw: &str, relay_only: bool) -> Result<RtcConfiguration, String> {
    let servers: Vec<ServerConfig> = serde_json::from_str(raw)
        .map_err(|_| "Invalid DISCORDIA_DM_ICE_SERVERS JSON".to_string())?;
    if servers.len() > 8
        || servers.iter().any(|s| {
            s.urls.is_empty()
                || s.urls.len() > 8
                || s.urls.iter().any(|url| {
                    url.len() > 512
                        || !["stun:", "stuns:", "turn:", "turns:"]
                            .iter()
                            .any(|scheme| url.starts_with(scheme))
                })
        })
    {
        return Err("Invalid STUN/TURN server list".into());
    }
    if relay_only
        && !servers.iter().any(|s| {
            s.urls
                .iter()
                .any(|url| url.starts_with("turn:") || url.starts_with("turns:"))
        })
    {
        return Err("Relay-only calls require a TURN server.".into());
    }
    let mut config = RtcConfiguration::default();
    config.ice_servers = servers
        .into_iter()
        .map(|s| IceServer {
            urls: s.urls,
            username: s.username,
            password: s.password,
        })
        .collect();
    config.continual_gathering_policy = ContinualGatheringPolicy::GatherOnce;
    config.ice_transport_type = if relay_only {
        IceTransportsType::Relay
    } else {
        IceTransportsType::All
    };
    Ok(config)
}

async fn apply_description(peer: &PeerConnection, sdp: &str, kind: SdpType) -> Result<(), String> {
    let description = SessionDescription::parse(sdp, kind).map_err(|e| e.to_string())?;
    peer.set_remote_description(description)
        .await
        .map_err(|e| e.to_string())
}

async fn local_description(
    peer: &PeerConnection,
    offer: Option<String>,
) -> Result<(bool, String), String> {
    let candidates = std::sync::Arc::new(parking_lot::Mutex::new(Vec::new()));
    let gathered = candidates.clone();
    peer.on_ice_candidate(Some(Box::new(move |candidate| {
        let mut gathered = gathered.lock();
        if gathered.len() < 64 {
            gathered.push(candidate.to_string());
        }
    })));
    struct Gathering(PeerConnection);
    impl Drop for Gathering {
        fn drop(&mut self) {
            self.0.on_ice_candidate(None);
        }
    }
    let _gathering = Gathering(peer.clone());
    let answer = offer.is_some();
    let description = if let Some(offer) = offer {
        apply_description(peer, &offer, SdpType::Offer).await?;
        peer.create_answer(AnswerOptions::default()).await
    } else {
        peer.create_offer(OfferOptions {
            offer_to_receive_audio: true,
            ..Default::default()
        })
        .await
    }
    .map_err(|e| e.to_string())?;
    // The SDK exposes only the committed SDP; an offer is pending until answered.
    let mut description_text = description.to_string();
    peer.set_local_description(description)
        .await
        .map_err(|e| e.to_string())?;
    // An unreachable STUN server must not prevent trying already collected routes.
    let complete = tokio::time::timeout(Duration::from_secs(10), async {
        while peer.ice_gathering_state() != IceGatheringState::Complete {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .is_ok();
    let candidates = candidates.lock();
    if candidates.is_empty() {
        return Err("No network route was found for the voice call. Try another network.".into());
    }
    if !complete {
        tracing::warn!(
            candidates = candidates.len(),
            "DM ICE discovery still pending; trying collected candidates"
        );
    }
    for candidate in candidates.iter() {
        description_text.push_str("a=");
        description_text.push_str(candidate);
        description_text.push_str("\r\n");
    }
    if complete {
        description_text.push_str("a=end-of-candidates\r\n");
    }
    if description_text.len() > crate::nostr::calls::MAX_SDP {
        return Err("Voice description is too large".into());
    }
    Ok((answer, description_text))
}

#[cfg(all(test, feature = "ui"))]
#[path = "dm_call_tests.rs"]
mod tests;
