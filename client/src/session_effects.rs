//! The bodies of `WorkspaceView`'s effects that are logic, shared with `headless::session`.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use tokio::time::Instant;

use crate::known_servers::{KnownGuild, KnownServer};
use crate::protocol::{ClientMessage, Id, VoiceState};
use crate::push::attention::{Gate, Poll};
use crate::push::tap::{Here, PendingTap, Route};
use crate::service_task::Task;
use crate::state::{
    AppState, ConnectionStatus, GatewayTx, ServerSession, SessionMode, SessionParams, VoicePhase,
};
use crate::store::{Store, prelude::*};

/// A cap on the teardown, so a wedged webview or SFU cannot trap the session.
pub(crate) const LEAVE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

/// `Some` is what `sent` becomes; `None` leaves it as it was.
pub(crate) fn sync_mobile_presence(
    mut state: Store<AppState>,
    visible: bool,
    sent: Option<bool>,
    gateway: &GatewayTx,
) -> Option<Option<bool>> {
    if state.peek().show_mobile_presence != visible {
        state.write().show_mobile_presence = visible;
    }
    if state.read().server_session() != ServerSession::Live {
        Some(None)
    } else if cfg!(target_os = "android")
        && state.read().server_mobile_presence_updates
        && sent != Some(visible)
    {
        gateway.send(ClientMessage::SetMobilePresence { mobile: visible });
        Some(Some(visible))
    } else {
        None
    }
}

/// `Some` is what `sent` becomes; `None` leaves it as it was.
pub(crate) fn sync_username(
    state: Store<AppState>,
    name: &str,
    sent: Option<&str>,
    gateway: &GatewayTx,
) -> Option<Option<String>> {
    if state.read().server_session() != ServerSession::Live {
        Some(None)
    } else if sent != Some(name) {
        gateway.send(ClientMessage::UpdateUsername {
            username: name.to_string(),
        });
        Some(Some(name.to_string()))
    } else {
        None
    }
}

pub(crate) fn send_synced_profile(state: Store<AppState>, owner: &str, gateway: &GatewayTx) {
    if let Some(local) = crate::profile::load(owner) {
        let snapshot = state.peek();
        gateway.send(local.set_profile_message(snapshot.profile_of(owner)));
    }
}

/// Only a Ready session says what the server's guilds are.
pub(crate) fn seen_guilds(s: &AppState) -> Option<Vec<KnownGuild>> {
    (s.server_session() == ServerSession::Live).then(|| {
        s.guilds
            .iter()
            .map(|g| KnownGuild {
                id: g.id,
                name: g.name.clone(),
                icon: g.icon.clone(),
                icon_image: g.icon_image.clone(),
            })
            .collect::<Vec<_>>()
    })
}

pub(crate) fn remember_live_server(
    list: &mut Vec<KnownServer>,
    mode: &SessionMode,
    guilds: Vec<KnownGuild>,
    named: Option<String>,
    origin: Option<String>,
) {
    crate::known_servers::upsert(list, mode.clone(), Some(guilds));
    if let Some(server) = list
        .iter_mut()
        .find(|s| s.key() == crate::known_servers::server_key(mode))
    {
        if let Some(name) = named {
            server.name = Some(name);
        }
        if let Some(origin) = origin {
            server.origin = Some(origin);
        }
    }
    crate::known_servers::save(list);
}

pub(crate) type AttentionInputs = (Option<u64>, bool);

pub(crate) fn attention_inputs(s: &AppState) -> AttentionInputs {
    // A server without push predates the message and answers it with an error.
    let listens = s.server_session() == ServerSession::Live && s.server_info.push.is_some();
    (listens.then_some(s.readies), s.attending())
}

/// Tells the server whether anyone is here (`AppState::attending`), so a
/// desktop nobody is at lets the phone ring.
pub(crate) struct Attention {
    gate: Rc<RefCell<Gate>>,
    seen: Option<u64>,
    timer: Option<Task>,
}

impl Attention {
    pub(crate) fn new(attending: bool) -> Self {
        Self {
            gate: Rc::new(RefCell::new(Gate::new(attending, Instant::now()))),
            seen: None,
            timer: None,
        }
    }

    pub(crate) fn update(&mut self, (ready, focused): AttentionInputs, gateway: &GatewayTx) {
        let now = Instant::now();
        let send = {
            let gateway = gateway.clone();
            move |attended| gateway.send(ClientMessage::SetAttention { attended })
        };
        {
            let mut gate = self.gate.borrow_mut();
            gate.focus(focused, now);
            if ready.is_none() {
                gate.lost();
            } else if ready != self.seen
                && let Some(attended) = gate.ready()
            {
                send(attended);
            }
        }
        self.seen = ready;
        if let Some(task) = self.timer.take() {
            task.cancel();
        }
        let gate = self.gate.clone();
        let next = gate.borrow_mut().poll(now);
        match next {
            Poll::Send(attended) => send(attended),
            Poll::At(at) => {
                self.timer = Some(crate::service_task::spawn(async move {
                    tokio::time::sleep_until(at).await;
                    if let Poll::Send(attended) = gate.borrow_mut().poll(Instant::now()) {
                        send(attended);
                    }
                }))
            }
            Poll::Idle => {}
        }
    }
}

pub(crate) type MentionInputs = (PendingTap, bool, Option<String>, bool);

pub(crate) fn mention_inputs(s: &AppState) -> Option<MentionInputs> {
    let in_call = s
        .voice
        .channel_id()
        .or(s.voice.joining_channel_id())
        .is_some();
    s.mention_tap.clone().map(|pending| {
        (
            pending,
            s.server_session() == ServerSession::Live,
            s.server_origin.clone(),
            in_call,
        )
    })
}

/// What a mention tap asks of the session once its state is settled.
pub(crate) enum MentionStep {
    Open { guild: Id, channel: Id },
    Switch { server: KnownServer, guild: Id },
    Nothing,
}

pub(crate) fn route_mention(
    mut state: Store<AppState>,
    (pending, ready, origin, in_call): MentionInputs,
    account: &str,
    switching: bool,
    known: &[KnownServer],
) -> MentionStep {
    let here = Here {
        account,
        at_home: false,
        live_origin: origin.as_deref(),
        ready,
        in_call,
        switching,
        known: crate::push::tap::known_at(known, &pending.tap.origin),
    };
    match crate::push::tap::route(&pending, &here) {
        Route::Select => {
            state.write().mention_tap = None;
            MentionStep::Open {
                guild: pending.tap.guild,
                channel: pending.tap.channel,
            }
        }
        Route::Switch(server) => {
            state.write().mention_tap = Some(PendingTap {
                launched: true,
                ..pending.clone()
            });
            MentionStep::Switch {
                server,
                guild: pending.tap.guild,
            }
        }
        Route::StayInCall => {
            let mut s = state.write();
            s.mention_tap = None;
            s.error_toast = Some(crate::i18n::text(
                "Leave the voice call to open that mention.",
                &[],
            ));
            MentionStep::Nothing
        }
        Route::Drop => {
            state.write().mention_tap = None;
            MentionStep::Nothing
        }
        Route::Wait | Route::Connect(_) => MentionStep::Nothing,
    }
}

/// Typing marks lapse after five seconds without a fresh one.
pub(crate) async fn expire_typing(state: Store<AppState>) {
    let mut state = state;
    loop {
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        let now = std::time::Instant::now();
        let stale = {
            let s = state.read();
            s.typing.values().any(|set| {
                set.values()
                    .any(|(_, t)| now.duration_since(*t).as_secs() >= 5)
            })
        };
        if stale {
            let mut s = state.write();
            for set in s.typing.values_mut() {
                set.retain(|_, (_, t)| now.duration_since(*t).as_secs() < 5);
            }
            s.typing.retain(|_, set| !set.is_empty());
        }
    }
}

/// Where a switch from the server rail came from, to go back to if the
/// server it went to never lets this client in.
pub(crate) struct Fallback {
    pub params: SessionParams,
    pub guild: Option<Id>,
    pub target: String,
    /// `AppState::readies` at the switch: only a Ready after it says the new server let us in.
    pub readies: u64,
}

/// Only a server that never let this client in is undone. An empty reason is
/// a leave someone asked for, which goes home like any other.
pub(crate) fn undo_switch<T>(back: Option<T>, got_in: bool, reason: &str) -> Option<T> {
    back.filter(|_| !got_in && !reason.is_empty())
}

/// Armed by a switch, disarmed once the new server lets us in.
#[cfg(not(feature = "ui"))]
pub(crate) fn begin_switch(
    mut state: Store<AppState>,
    from: &SessionParams,
    server: &KnownServer,
    guild: Option<Id>,
    voice_invite: Option<crate::state::PendingVoiceInvite>,
) -> Fallback {
    let here = state.peek().selected_guild;
    let back = Fallback {
        params: from.clone(),
        guild: here,
        target: server.label(),
        readies: state.peek().readies,
    };
    state.write().prepare_server_switch(guild, voice_invite);
    back
}

/// What `on_disconnect` does to the account once a session has ended: the
/// session to go back to when a switch never got in, else nothing.
pub(crate) fn session_ended(
    mut state: Store<AppState>,
    fallback: Option<Fallback>,
    reason: &str,
) -> Option<SessionParams> {
    let got_in = fallback
        .as_ref()
        .is_some_and(|back| state.peek().readies != back.readies);
    state.write().clear_server_session();
    if let Some(back) = undo_switch(fallback, got_in, reason) {
        let why = reason
            .split("\n\n")
            .next()
            .unwrap_or(reason)
            .trim()
            .to_string();
        let mut s = state.write();
        s.open_guild_on_ready = back.guild;
        s.error_toast = Some(format!(
            "Couldn't get into {}: {why}. You're back where you were.",
            back.target
        ));
        return Some(back.params);
    }
    state.write().mention_tap = None;
    None
}

/// What a typed server address dials.
pub(crate) fn remote_mode(typed: &str) -> SessionMode {
    SessionMode::Remote {
        server_url: typed.trim().to_string(),
    }
}

/// A code needs no lookup when there is only one rendezvous to ask.
#[cfg(feature = "ffi")]
pub(crate) fn only_rendezvous(rendezvous: &[String]) -> Option<String> {
    match rendezvous {
        [only] => Some(only.clone()),
        _ => None,
    }
}

#[cfg(feature = "ffi")]
pub(crate) fn code_mode(rendezvous_url: String, code: String) -> SessionMode {
    SessionMode::ByCode {
        rendezvous_url,
        code,
    }
}

/// Asks every rendezvous in the list which one knows the code.
#[cfg(feature = "ffi")]
pub(crate) async fn find_code_mode(
    rendezvous: &[String],
    typed: String,
) -> Result<SessionMode, String> {
    match crate::net::find_code(rendezvous, &typed).await {
        Some(r) => Ok(code_mode(r, typed)),
        None => Err(format!(
            "No rendezvous in your list knows \u{201c}{typed}\u{201d}. Check the code, or add the rendezvous your friend publishes on."
        )),
    }
}

/// Stops this session's media before the gateway closes (trap 17): the native
/// rooms through the voice service, the webview's through `webview`.
pub(crate) async fn stop_media(voice: &crate::voice_cmd::VoiceTx, webview: crate::ports::Stopped) {
    let (done_tx, done_rx) = tokio::sync::oneshot::channel();
    voice.send(crate::voice_cmd::VoiceCmd::Disconnect {
        done: Some(done_tx),
    });
    let teardown = async move {
        let _ = webview.await;
        let _ = done_rx.await;
    };
    if tokio::time::timeout(LEAVE_TIMEOUT, teardown).await.is_err() {
        eprintln!("[discordia] media teardown timed out; leaving anyway");
    }
}

/// The last speaking flag the server was told.
#[derive(Default)]
pub(crate) struct Speaking(bool);

impl Speaking {
    pub(crate) fn update(&mut self, now: bool, gateway: &GatewayTx) {
        if now != self.0 {
            self.0 = now;
            gateway.send(ClientMessage::SetSpeaking { speaking: now });
        }
    }
}

pub(crate) fn active_camera_watches(state: &AppState) -> BTreeSet<String> {
    let Some(channel) = state.voice.channel_id() else {
        return BTreeSet::new();
    };
    state
        .cameras_watching
        .iter()
        .filter(|pubkey| {
            state.voice_states.iter().any(|voice| {
                voice.user_pubkey == **pubkey
                    && voice.camera_on
                    && voice.channel_id == Some(channel)
            })
        })
        .cloned()
        .collect()
}

pub(crate) type CameraWatchReport = (bool, u64, Option<Id>, Vec<String>);

pub(crate) fn camera_watch_report(s: &AppState) -> CameraWatchReport {
    (
        s.server_session() == ServerSession::Live && s.voice.phase() == VoicePhase::Connected,
        s.voice_session_epoch,
        s.voice.channel_id(),
        active_camera_watches(s).into_iter().collect::<Vec<_>>(),
    )
}

fn others_in(
    channel: Option<Id>,
    me: Option<&str>,
    among: impl Fn(Id) -> Vec<String>,
) -> Vec<String> {
    match (channel, me) {
        (Some(cid), Some(me)) => among(cid).into_iter().filter(|p| p != me).collect(),
        _ => Vec::new(),
    }
}

/// The call's sounds and the camera watches the server is told, each step
/// acting only on a change since the last one it saw.
pub(crate) struct VoiceSounds {
    phase: VoicePhase,
    viewing: HashSet<String>,
    camera_viewing: BTreeSet<String>,
    camera_report: Option<(u64, Id, Vec<String>)>,
    status: ConnectionStatus,
    sharing: bool,
    peers: (Option<Id>, Vec<String>),
    sharers: (Option<Id>, Vec<String>),
}

impl VoiceSounds {
    pub(crate) fn new(s: &AppState) -> Self {
        Self {
            phase: VoicePhase::Idle,
            viewing: s.screen_viewing.sharers(),
            camera_viewing: active_camera_watches(s),
            camera_report: None,
            status: ConnectionStatus::Connecting,
            sharing: false,
            peers: (None, Vec::new()),
            sharers: (None, Vec::new()),
        }
    }

    pub(crate) fn phase(&mut self, now: VoicePhase) {
        let prev = self.phase;
        if now == prev {
            return;
        }
        self.phase = now;
        match now {
            VoicePhase::Connected => sfx("connect"),
            VoicePhase::Idle | VoicePhase::Error
                if matches!(prev, VoicePhase::Connected | VoicePhase::Connecting) =>
            {
                sfx("disconnect")
            }
            _ => {}
        }
    }

    pub(crate) fn viewing(&mut self, now: HashSet<String>) {
        if now == self.viewing {
            return;
        }
        let started = now.iter().any(|pk| !self.viewing.contains(pk));
        let stopped = self.viewing.iter().any(|pk| !now.contains(pk));
        self.viewing = now;
        if started {
            sfx("watch-start");
        } else if stopped {
            sfx("watch-stop");
        }
    }

    pub(crate) fn camera_viewing(&mut self, now: BTreeSet<String>) {
        if now == self.camera_viewing {
            return;
        }
        let started = now.iter().any(|pk| !self.camera_viewing.contains(pk));
        let stopped = self.camera_viewing.iter().any(|pk| !now.contains(pk));
        self.camera_viewing = now;
        if started {
            sfx("camera-watch-start");
        }
        if stopped {
            sfx("camera-watch-stop");
        }
    }

    pub(crate) fn camera_report(
        &mut self,
        (ready, epoch, channel, cameras): CameraWatchReport,
        gateway: &GatewayTx,
    ) {
        if !ready {
            self.camera_report = None;
            return;
        }
        let Some(channel) = channel else {
            self.camera_report = None;
            return;
        };
        let next = (epoch, channel, cameras);
        if self.camera_report.as_ref() == Some(&next) {
            return;
        }
        gateway.send(ClientMessage::SetCameraWatching {
            cameras: next.2.clone(),
        });
        self.camera_report = Some(next);
    }

    pub(crate) fn status(&mut self, now: ConnectionStatus) {
        let prev = self.status;
        if now == prev {
            return;
        }
        self.status = now;
        match (prev, now) {
            (ConnectionStatus::Connecting, ConnectionStatus::Ready) => sfx("connect"),
            (_, ConnectionStatus::Disconnected) => sfx("server-disconnect"),
            _ => {}
        }
    }

    pub(crate) fn sharing(&mut self, now: bool) {
        if now == self.sharing {
            return;
        }
        self.sharing = now;
        if now {
            sfx("stream-start");
        } else {
            sfx("stream-stop");
        }
    }

    pub(crate) fn peers(&mut self, channel: Option<Id>, states: &[VoiceState], me: Option<&str>) {
        let peers = others_in(channel, me, |cid| {
            states
                .iter()
                .filter(|v| v.channel_id == Some(cid))
                .map(|v| v.user_pubkey.clone())
                .collect()
        });
        if channel != self.peers.0 {
            self.peers = (channel, peers);
            return;
        }
        if self.peers.1.iter().any(|p| !peers.contains(p)) {
            sfx("peer-leave");
        }
        self.peers.1 = peers;
    }

    pub(crate) fn sharers(
        &mut self,
        channel: Option<Id>,
        shares: &HashMap<Id, Vec<String>>,
        me: Option<&str>,
    ) {
        let sharers = others_in(channel, me, |cid| {
            shares.get(&cid).cloned().unwrap_or_default()
        });
        if channel != self.sharers.0 {
            self.sharers = (channel, sharers);
            return;
        }
        let prev = &self.sharers.1;
        let started = sharers.iter().any(|p| !prev.contains(p));
        let stopped = prev.iter().any(|p| !sharers.contains(p));
        if started {
            sfx("peer-stream-start");
        }
        if stopped {
            sfx("peer-stream-stop");
        }
        self.sharers.1 = sharers;
    }
}

fn sfx(name: &str) {
    crate::native_sounds::play(name);
}
