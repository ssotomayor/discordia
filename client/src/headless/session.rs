//! A server session, as `WorkspaceView` runs it, without Dioxus: the gateway, the
//! voice service and the logic effects, and `Leaving` with its media teardown.

use std::collections::HashSet;
use std::time::Duration;

use tokio::sync::{mpsc, watch};

use super::account::{Account, Memo};
use crate::features::screen_capture::{self, ScreenBridgeState};
use crate::features::voice::{StreamPlaybackControls, start_voice_service};
use crate::known_servers::KnownServer;
use crate::net::{GatewayShutdown, spawn_gateway};
use crate::nostr::service::NostrTx;
use crate::protocol::{ClientMessage, Id};
use crate::service_task::{self, Owner};
use crate::session_effects as effects;
use crate::settings::ClientSettings;
use crate::state::{AppState, GatewayTx, SessionMode, SessionParams};
use crate::store::Store;
use crate::voice_cmd::{VoiceCmd, VoiceTx};
use crate::voice_handoff::Binding;

const STOP_PATIENCE: Duration = Duration::from_secs(5);

/// What only the owner of the session can do: it ends the session to do it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Request {
    /// The gateway ended the session, with its report.
    Lost(String),
    /// A mention tap names a guild on another saved server.
    Switch {
        server: KnownServer,
        guild: Option<Id>,
    },
}

pub(crate) struct Session {
    params: SessionParams,
    state: Store<AppState>,
    gateway: GatewayTx,
    voice: VoiceTx,
    shutdown: GatewayShutdown,
    requests: mpsc::UnboundedReceiver<Request>,
    owner: Owner,
    _handoff: Binding,
    #[cfg(target_os = "android")]
    _calls: crate::call_notifications::GuildBinding,
    viewer: crate::video_viewer::Viewer,
}

/// Where leaving goes: `on_disconnect` or `on_switch`.
pub(crate) enum Then {
    Home {
        fallback: Option<Box<effects::Fallback>>,
        /// The gateway's report; empty for a leave someone asked for.
        reason: String,
    },
    /// The switch arms its own fallback once the old session is gone.
    Switch,
}

/// Where a session went once it was left.
pub(crate) struct Left {
    /// A switch that never got in goes back here (`session_effects::session_ended`).
    pub back: Option<SessionParams>,
    /// Tasks still alive after the session's patience ran out.
    pub tasks: usize,
}

impl Session {
    /// As `WorkspaceView` mounting under `account`. Must run inside its `LocalSet`.
    pub(crate) fn start(account: &Account, mode: SessionMode) -> Self {
        let params = SessionParams {
            mode,
            identity: account.identity().clone(),
        };
        let _ = crate::session::begin(&params.mode);
        let state = account.state();
        let owner = Owner::new();
        let (requests_tx, requests) = mpsc::unbounded_channel();
        let (gateway, voice, shutdown, handoff, viewer) = service_task::owned_by(owner, || {
            let (voice_tx, playback) = start_voice_service(state);
            let lost = requests_tx.clone();
            let (gateway, shutdown) =
                spawn_gateway(params.clone(), state, voice_tx.clone(), move |reason| {
                    let _ = lost.send(Request::Lost(reason));
                });
            let voice = VoiceTx(voice_tx);
            let handoff = account.handoff().bind(gateway.clone(), voice.clone());
            let watcher = Effects {
                params: params.clone(),
                state,
                settings: account.settings(),
                gateway: gateway.clone(),
                nostr: account.nostr().clone(),
                requests: requests_tx,
                mention_push: crate::push::gateway::start(
                    account.push_relay(),
                    params.identity.clone(),
                    gateway.clone(),
                ),
                attention: effects::Attention::new(state.peek().attending()),
                reporter: crate::route_reporting::Reporter::default(),
                known: crate::known_servers::load(),
                sent_presence: None,
                sent_name: None,
                profile_sent_at: state.peek().profile_synced_at,
                memos: Memos::default(),
                media: Media {
                    voice: voice.clone(),
                    playback,
                    sounds: effects::VoiceSounds::new(&state.peek()),
                    speaking: effects::Speaking::default(),
                    gains: (Vec::new(), None),
                    announced: None,
                    share: None,
                    #[cfg(any(target_os = "android", target_os = "windows"))]
                    camera: None,
                },
            };
            service_task::spawn(watcher.run(state.changes(), account.settings().changes()));
            service_task::spawn(effects::expire_typing(state));
            service_task::spawn(crate::media_tokens::renew(state, gateway.clone()));
            let viewer = crate::video_viewer::Viewer::start(state, gateway.clone());
            (gateway, voice, shutdown, handoff, viewer)
        });
        #[cfg(target_os = "android")]
        let calls =
            crate::call_notifications::bind(account.calls(), gateway.clone(), voice.clone());
        Self {
            params,
            state,
            gateway,
            voice,
            shutdown,
            requests,
            owner,
            _handoff: handoff,
            #[cfg(target_os = "android")]
            _calls: calls,
            viewer,
        }
    }

    pub(crate) fn params(&self) -> &SessionParams {
        &self.params
    }

    pub(crate) fn gateway(&self) -> &GatewayTx {
        &self.gateway
    }

    pub(crate) fn voice(&self) -> &VoiceTx {
        &self.voice
    }

    /// The room that receives video in place of the webview's (trap 10).
    pub(crate) fn viewer(&self) -> &crate::video_viewer::Viewer {
        &self.viewer
    }

    /// What the session asks of its owner; taken once.
    pub(crate) fn take_requests(&mut self) -> mpsc::UnboundedReceiver<Request> {
        std::mem::replace(&mut self.requests, mpsc::unbounded_channel().1)
    }

    pub(crate) fn running_tasks(&self) -> usize {
        service_task::running_owned(self.owner)
    }

    /// `Leaving` (trap 17), then what `on_disconnect` does to the account, then
    /// the session's tasks end as its view would unmount.
    pub(crate) async fn leave(self, then: Then) -> Left {
        self.gateway.send(ClientMessage::LeaveVoice);
        let webview = crate::ports::stop_webview_media();
        let viewer = self.viewer.stop();
        let stopped: crate::ports::Stopped = Box::pin(async move {
            let stopped = webview.await;
            viewer.await;
            stopped
        });
        effects::stop_media(&self.voice, stopped).await;
        if tokio::time::timeout(effects::LEAVE_TIMEOUT, self.shutdown.close())
            .await
            .is_err()
        {
            tracing::warn!("gateway teardown timed out; leaving anyway");
        }
        let back = match then {
            Then::Home { fallback, reason } => {
                let back = effects::session_ended(self.state, fallback.map(|b| *b), &reason);
                if back.is_none() {
                    let _ = crate::session::set_live(false);
                }
                back
            }
            Then::Switch => None,
        };
        service_task::cancel_owned(self.owner);
        let owner = self.owner;
        let gone = async {
            while service_task::running_owned(owner) > 0 {
                tokio::task::yield_now().await;
            }
        };
        let _ = tokio::time::timeout(STOP_PATIENCE, gone).await;
        Left {
            back,
            tasks: service_task::running_owned(owner),
        }
    }
}

#[derive(Default)]
struct Memos {
    routes: Memo<Option<crate::route_reporting::Snapshot>>,
    seen: Memo<Option<Vec<crate::known_servers::KnownGuild>>>,
    named: Memo<Option<String>>,
    origin: Memo<Option<String>>,
    mention_push: Memo<Option<crate::push::gateway::Live>>,
    attention: Memo<effects::AttentionInputs>,
    mention: Memo<Option<effects::MentionInputs>>,
    profile: Memo<i64>,
    polling: Memo<bool>,
    watching: Memo<HashSet<String>>,
    sharing: Memo<(bool, Option<Id>)>,
}

/// What `WorkspaceView`'s media children hold between their effects' runs.
struct Media {
    voice: VoiceTx,
    playback: StreamPlaybackControls,
    sounds: effects::VoiceSounds,
    speaking: effects::Speaking,
    gains: (Vec<(String, f32)>, Option<u64>),
    announced: Option<Id>,
    share: Option<ScreenBridgeState>,
    /// `None` until the camera bridge's first pass, which is its mount.
    #[cfg(any(target_os = "android", target_os = "windows"))]
    camera: Option<Option<crate::camera_control::NativeCamera>>,
}

/// The effects `WorkspaceView` mounts that are logic, in its order, one pass per wake.
struct Effects {
    params: SessionParams,
    state: Store<AppState>,
    settings: Store<ClientSettings>,
    gateway: GatewayTx,
    nostr: NostrTx,
    requests: mpsc::UnboundedSender<Request>,
    mention_push: watch::Sender<Option<crate::push::gateway::Live>>,
    attention: effects::Attention,
    reporter: crate::route_reporting::Reporter,
    known: Vec<KnownServer>,
    sent_presence: Option<bool>,
    sent_name: Option<String>,
    profile_sent_at: i64,
    memos: Memos,
    media: Media,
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
        let (state, settings) = (self.state, self.settings);
        let memos = &mut self.memos;
        // Each value is read in its own statement: a held read across a write panics.
        let visible = settings.read().show_mobile_presence;
        if let Some(sent) =
            effects::sync_mobile_presence(state, visible, self.sent_presence, &self.gateway)
        {
            self.sent_presence = sent;
        }
        if let Some(sent) = effects::sync_username(
            state,
            &self.params.identity.display_name,
            self.sent_name.as_deref(),
            &self.gateway,
        ) {
            self.sent_name = sent;
        }
        let routes = crate::route_reporting::Snapshot::from_state(&state.read());
        if let Some(routes) = memos.routes.changed(routes)
            && let Some(report) = self.reporter.update(routes)
        {
            self.gateway.send(report);
        }
        let seen = effects::seen_guilds(&state.read());
        let named = state.read().server_info.name.clone();
        let origin = state.read().server_origin.clone();
        let fresh = [
            memos.seen.changed(seen.clone()).is_some(),
            memos.named.changed(named.clone()).is_some(),
            memos.origin.changed(origin.clone()).is_some(),
        ];
        if fresh.contains(&true)
            && let Some(guilds) = seen
        {
            effects::remember_live_server(
                &mut self.known,
                &self.params.mode,
                guilds,
                named,
                origin,
            );
        }
        let live = crate::push::gateway::live(&state.read());
        if let Some(live) = memos.mention_push.changed(live) {
            crate::push::replace(&self.mention_push, live);
        }
        let inputs = effects::attention_inputs(&state.read());
        if let Some(inputs) = memos.attention.changed(inputs) {
            self.attention.update(inputs, &self.gateway);
        }
        crate::features::pending_notice::send_due(state, Some(&self.nostr));
        let mention = effects::mention_inputs(&state.read());
        if let Some(Some(inputs)) = memos.mention.changed(mention) {
            match effects::route_mention(
                state,
                inputs,
                &self.params.identity.pubkey,
                false,
                &self.known,
            ) {
                effects::MentionStep::Open { guild, channel } => {
                    let target = crate::channel_selection::mention_target(
                        &mut self.state.write(),
                        guild,
                        channel,
                    );
                    if let Some(channel) = target {
                        crate::channel_selection::open_text_channel(
                            &mut self.state,
                            &self.gateway,
                            channel,
                        );
                    }
                }
                effects::MentionStep::Switch { server, guild } => {
                    let _ = self.requests.send(Request::Switch {
                        server,
                        guild: Some(guild),
                    });
                }
                effects::MentionStep::Nothing => {}
            }
        }
        let at = state.read().profile_synced_at;
        if memos.profile.changed(at).is_some() && at != self.profile_sent_at {
            self.profile_sent_at = at;
            effects::send_synced_profile(state, &self.params.identity.pubkey, &self.gateway);
        }
        self.media_pass();
    }

    /// `VoiceSounds`, `VoiceSpeakingBridge`, `ScreenShareBridge`, `CameraBridge` and
    /// `MediaKeyBridge`, in mount order.
    fn media_pass(&mut self) {
        let (state, settings) = (self.state, self.settings);
        let (memos, media) = (&mut self.memos, &mut self.media);
        let sounds = &mut media.sounds;
        let phase = state.read().voice.phase();
        sounds.phase(phase);
        let viewing = state.read().screen_viewing.sharers();
        sounds.viewing(viewing);
        let cameras = effects::active_camera_watches(&state.read());
        sounds.camera_viewing(cameras);
        let report = effects::camera_watch_report(&state.read());
        sounds.camera_report(report, &self.gateway);
        let status = state.read().status;
        sounds.status(status);
        let sharing = state.read().screen_share.is_live();
        sounds.sharing(sharing);
        {
            let s = state.read();
            let me = s.self_user.as_ref().map(|u| u.pubkey.clone());
            sounds.peers(s.voice.channel_id(), &s.voice_states, me.as_deref());
            sounds.sharers(s.voice.channel_id(), &s.screen_shares, me.as_deref());
        }
        let speaking = state.read().voice.speaking;
        media.speaking.update(speaking, &self.gateway);

        // The voice bar sends this on every state change; the command is idempotent.
        let polling = crate::voice_controls::stats_polling(&state.read());
        if let VoiceCmd::SetStatsPolling { enabled } = polling
            && memos.polling.changed(enabled).is_some()
        {
            media.voice.send(polling);
        }

        let watching = state.read().screen_viewing.sharers();
        let watched = memos.watching.changed(watching.clone());
        if watched.is_some() {
            media.voice.send(VoiceCmd::SyncStreamWatches);
        }
        if let Some((desired, epoch)) =
            screen_capture::stream_gains(state, &media.gains.0, media.gains.1)
        {
            screen_capture::apply_stream_gains(&watching, &desired, &media.playback, &media.voice);
            media.gains = (desired, Some(epoch));
        }
        let sharing = {
            let s = state.read();
            (s.screen_share.is_live(), s.voice.channel_id())
        };
        if let Some(sharing) = memos.sharing.changed(sharing) {
            media.announced = screen_capture::announce(media.announced, sharing, &self.gateway);
        }
        if let Some(sent) =
            screen_capture::reconcile(state, settings, media.share.as_ref(), &media.voice)
        {
            media.share = Some(sent);
        }
        #[cfg(any(target_os = "android", target_os = "windows"))]
        {
            if media.camera.is_none() {
                crate::camera_control::refresh_cameras(state);
                let mut state = state;
                state.write().camera_capture_available = true;
            }
            let last = media.camera.take().flatten();
            let sent = crate::camera_control::sync_native_camera(
                state,
                settings,
                last.as_ref(),
                &media.voice,
                &self.gateway,
            );
            media.camera = Some(sent.or(last));
        }

        crate::mediakey::rekey_if_pending(state, &self.gateway);
        let roster = crate::mediakey::roster(&state.read());
        crate::mediakey::distribute(state, roster, &self.gateway);
    }
}
