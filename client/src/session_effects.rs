//! The bodies of `WorkspaceView`'s effects that are logic, shared with `headless::session`.

use std::cell::RefCell;
use std::rc::Rc;

use tokio::time::Instant;

use crate::known_servers::{KnownGuild, KnownServer};
use crate::protocol::{ClientMessage, Id};
use crate::push::attention::{Gate, Poll};
use crate::push::tap::{Here, PendingTap, Route};
use crate::service_task::Task;
use crate::state::{AppState, GatewayTx, ServerSession, SessionMode, SessionParams};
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
    } else if cfg!(any(target_os = "android", target_os = "ios"))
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
pub(crate) fn only_rendezvous(rendezvous: &[String]) -> Option<String> {
    match rendezvous {
        [only] => Some(only.clone()),
        _ => None,
    }
}

pub(crate) fn code_mode(rendezvous_url: String, code: String) -> SessionMode {
    SessionMode::ByCode {
        rendezvous_url,
        code,
    }
}

/// Asks every rendezvous in the list which one knows the code.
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
