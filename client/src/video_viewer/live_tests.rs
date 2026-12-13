//! Two sessions through the bundled SFU, encrypted; ignored without one (`docs/MAP.md`, "Native
//! video viewer"). Linux has no native publisher, so `Sender` is a generated `#video` track.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use livekit::options::{TrackPublishOptions, VideoCodec, VideoEncoding};
use livekit::prelude::*;
use livekit::track::{LocalTrack, LocalVideoTrack, TrackSource};
use livekit::webrtc::video_frame::{I420Buffer, VideoFrame, VideoRotation};
use livekit::webrtc::video_source::native::NativeVideoSource;
use livekit::webrtc::video_source::{RtcVideoSource, VideoResolution};

use super::{TestSeen, TestSink, VideoKind};
use crate::headless::account::Account;
use crate::headless::session::{Session, Then};
use crate::identity::Identity;
use crate::protocol::{ClientMessage, Id};
use crate::state::{AppState, ServerSession, SessionMode};
use crate::store::Store;

const PATIENCE: Duration = Duration::from_secs(45);
const SIDE: (u32, u32) = (320, 240);

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .unwrap()
}

async fn until<T>(
    state: Store<AppState>,
    what: &str,
    mut found: impl FnMut(&AppState) -> Option<T>,
) -> T {
    let mut changes = state.changes();
    let wait = async {
        loop {
            if let Some(value) = found(&state.read()) {
                return value;
            }
            let _ = tokio::time::timeout(Duration::from_millis(200), changes.changed()).await;
        }
    };
    tokio::time::timeout(PATIENCE, wait)
        .await
        .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

async fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    let wait = async {
        while !done() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    tokio::time::timeout(PATIENCE, wait)
        .await
        .unwrap_or_else(|_| panic!("timed out waiting for {what}"));
}

/// The bundled SFU on its own ports, and a server whose voice goes to it.
struct Media {
    _sfu: discordia_server::livekit_bundle::LivekitSubprocess,
    _server: discordia_server::ServerHandle,
    server_url: String,
}

async fn media() -> Media {
    use discordia_server::livekit_bundle::{
        Advertise, Credentials, ports_from, spawn_livekit_with_ports,
    };
    let dir = std::env::temp_dir().join(format!("discordia-viewer-{}", uuid::Uuid::new_v4()));
    let creds = Credentials::generate();
    let base = 21_000 + (std::process::id() % 3000) as u16 * 3;
    let ports = ports_from(Some(&base.to_string()));
    let sfu = spawn_livekit_with_ports(
        Advertise::Mapped([127, 0, 0, 1].into()),
        &creds,
        &dir,
        ports,
    )
    .await
    .expect("the bundled SFU: build without LIVEKIT_BUNDLE_SKIP");
    let livekit = discordia_server::livekit::LiveKitConfig::new(
        &dir,
        Some(format!("ws://127.0.0.1:{}", ports.ws)),
        Some((creds.key.clone(), creds.secret.clone())),
        Vec::new(),
    );
    let cfg = discordia_server::ServerConfig {
        livekit,
        operators: Default::default(),
        identities: Default::default(),
        launch: Default::default(),
        data_dir: dir,
        admission: Default::default(),
    };
    let server = discordia_server::spawn("127.0.0.1:0".parse().unwrap(), 100, cfg)
        .await
        .expect("spawn server");
    Media {
        server_url: format!("ws://{}", server.addr),
        _sfu: sfu,
        _server: server,
    }
}

fn voice_channel(s: &AppState) -> Option<Id> {
    s.channels
        .iter()
        .find(|c| c.kind == crate::protocol::ChannelKind::Voice)
        .map(|c| c.id)
}

struct Member {
    account: Account,
    session: Session,
    pubkey: String,
}

impl Member {
    fn state(&self) -> Store<AppState> {
        self.account.state()
    }
}

/// Signs in, joins the first voice channel, and waits for the call's key.
async fn member(name: &str, relay: &str, server_url: &str) -> (Member, Id) {
    let identity = Identity::create(name).unwrap();
    let pubkey = identity.pubkey.clone();
    let account = Account::start(identity, crate::headless::tests::config(relay));
    let session = Session::start(
        &account,
        SessionMode::Remote {
            server_url: server_url.to_string(),
        },
    );
    let state = account.state();
    let channel = until(state, "Ready with a voice channel", |s| {
        (s.server_session() == ServerSession::Live)
            .then(|| voice_channel(s))
            .flatten()
    })
    .await;
    crate::voice_controls::join(state, session.gateway(), channel).expect("admitted");
    until(state, "the server to put us in the channel", |s| {
        (s.server_voice_channel() == Some(channel)).then_some(())
    })
    .await;
    (
        Member {
            account,
            session,
            pubkey,
        },
        channel,
    )
}

/// A `#video` publisher on the token the native camera and screen use.
struct Sender {
    room: Arc<Room>,
    sid: TrackSid,
    feeding: Arc<AtomicBool>,
    _feeder: tokio::task::JoinHandle<()>,
}

impl Sender {
    async fn start(member: &Member, source_kind: TrackSource) -> Self {
        let (url, token) = until(member.state(), "the native video token", |s| {
            s.screen_video_token.clone()
        })
        .await;
        let ice = member.state().peek().ice_servers.clone();
        let (room, _events) = Room::connect(
            &url,
            &token,
            crate::features::voice::screen_room_options(&ice),
        )
        .await
        .expect("the #video room");
        let room = Arc::new(room);
        crate::e2ee::register_room(&room, crate::e2ee::RoomKind::Screen);
        let source = NativeVideoSource::new(
            VideoResolution {
                width: SIDE.0,
                height: SIDE.1,
            },
            source_kind == TrackSource::Screenshare,
        );
        let name = if source_kind == TrackSource::Camera {
            "camera"
        } else {
            "screen"
        };
        let track =
            LocalVideoTrack::create_video_track(name, RtcVideoSource::Native(source.clone()));
        let publication = room
            .local_participant()
            .publish_track(
                LocalTrack::Video(track),
                TrackPublishOptions {
                    source: source_kind,
                    video_codec: VideoCodec::H264,
                    simulcast: false,
                    video_encoding: Some(VideoEncoding {
                        max_framerate: 30.0,
                        max_bitrate: 600_000,
                    }),
                    ..Default::default()
                },
            )
            .await
            .expect("publish the generated track");
        assert_eq!(
            publication.encryption_type(),
            livekit::e2ee::EncryptionType::Gcm,
            "the track is published encrypted"
        );
        let feeding = Arc::new(AtomicBool::new(true));
        let on = feeding.clone();
        let feeder = tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_millis(33));
            let mut at = 0i64;
            loop {
                tick.tick().await;
                if !on.load(Ordering::Relaxed) {
                    continue;
                }
                at += 33_000;
                let mut buffer = I420Buffer::new(SIDE.0, SIDE.1);
                let (y, u, v) = buffer.data_mut();
                y.fill(81);
                u.fill(90);
                v.fill(240);
                source.capture_frame(&VideoFrame {
                    rotation: VideoRotation::VideoRotation0,
                    timestamp_us: at,
                    frame_metadata: None,
                    buffer,
                });
            }
        });
        Self {
            room,
            sid: publication.sid(),
            feeding,
            _feeder: feeder,
        }
    }

    async fn stop(self) {
        self._feeder.abort();
        let _ = self
            .room
            .local_participant()
            .unpublish_track(&self.sid)
            .await;
        let _ = self.room.close().await;
    }
}

fn seen(sink: &TestSink) -> TestSeen {
    sink.0.lock().unwrap().clone()
}

async fn leave(members: Vec<Member>) {
    for m in members {
        let left = m
            .session
            .leave(Then::Home {
                fallback: None,
                reason: String::new(),
            })
            .await;
        assert_eq!(left.tasks, 0, "tasks outlived the session");
        m.account.stop().await;
    }
}

#[test]
#[ignore = "needs the bundled SFU: build without LIVEKIT_BUNDLE_SKIP"]
fn a_camera_reaches_another_sessions_surface_encrypted_and_stops_with_it() {
    assert!(crate::e2ee::enabled(), "this test is about encrypted media");
    tokio::task::LocalSet::new().block_on(&runtime(), async {
        crate::identity::test_config_dir();
        let relay = crate::headless::tests::relay::start().await;
        let media = media().await;
        let (alice, channel) = member("Alice", &relay, &media.server_url).await;
        let (bob, bob_channel) = member("Bob", &relay, &media.server_url).await;
        assert_eq!(channel, bob_channel);

        // The first key exchange between two live calls: both hold the same one.
        let key_a = until(alice.state(), "Alice's media key", |s| {
            s.media_key.held_for(channel)
        })
        .await;
        let key_b = until(bob.state(), "Bob's media key", |s| {
            s.media_key.held_for(channel).filter(|k| *k == key_a)
        })
        .await;
        assert_eq!(key_a, key_b);
        until(alice.state(), "Alice to settle on Bob's key too", |s| {
            (s.media_key.held_for(channel) == Some(key_b)).then_some(())
        })
        .await;

        let camera = Sender::start(&alice, TrackSource::Camera).await;
        alice
            .session
            .gateway()
            .send(ClientMessage::SetCamera { on: true });
        until(bob.state(), "Bob to see Alice's camera on", |s| {
            s.voice_states
                .iter()
                .any(|v| v.user_pubkey == alice.pubkey && v.camera_on)
                .then_some(())
        })
        .await;

        bob.state()
            .write()
            .cameras_watching
            .insert(alice.pubkey.clone());
        let surface = TestSink::default();
        let id = bob.session.viewer().sinks().attach(
            &alice.pubkey,
            VideoKind::Camera,
            Box::new(surface.clone()),
        );
        eventually("decoded frames on Bob's surface", || {
            seen(&surface).frames >= 10
        })
        .await;
        let got = seen(&surface);
        assert_eq!(got.size, Some(SIDE), "decoded at the published size");
        let [r, g, b, a] = got.first_pixel.expect("a pixel");
        assert!(
            r > 200 && g < 60 && b < 60 && a == 255,
            "the generated red, decrypted: {r},{g},{b},{a}"
        );
        let tile = bob.session.viewer().tiles()[&(alice.pubkey.clone(), VideoKind::Camera)].clone();
        assert!(tile.subscribed);

        // Not drawn: not subscribed, so nothing more arrives.
        assert!(bob.session.viewer().sinks().detach(id));
        eventually("Bob's viewer to drop Alice's camera", || {
            !bob.session
                .viewer()
                .tiles()
                .get(&(alice.pubkey.clone(), VideoKind::Camera))
                .is_some_and(|t| t.subscribed)
        })
        .await;
        let stopped_at = seen(&surface).frames;
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(
            seen(&surface).frames,
            stopped_at,
            "a detached surface is never called"
        );

        let again = TestSink::default();
        bob.session.viewer().sinks().attach(
            &alice.pubkey,
            VideoKind::Camera,
            Box::new(again.clone()),
        );
        eventually("frames again after drawing it again", || {
            seen(&again).frames >= 5
        })
        .await;

        // Alice stops: the track goes, the surface is told, the state follows.
        camera.stop().await;
        alice
            .session
            .gateway()
            .send(ClientMessage::SetCamera { on: false });
        eventually("Bob's surface to be cleared", || seen(&again).cleared >= 1).await;
        until(bob.state(), "Bob to see Alice's camera off", |s| {
            (!s.voice_states
                .iter()
                .any(|v| v.user_pubkey == alice.pubkey && v.camera_on))
            .then_some(())
        })
        .await;
        assert!(
            !bob.session
                .viewer()
                .tiles()
                .get(&(alice.pubkey.clone(), VideoKind::Camera))
                .is_some_and(|t| t.subscribed)
        );
        leave(vec![alice, bob]).await;
    });
}

#[test]
#[ignore = "needs the bundled SFU: build without LIVEKIT_BUNDLE_SKIP"]
fn a_frozen_screen_is_resubscribed_and_resumes() {
    tokio::task::LocalSet::new().block_on(&runtime(), async {
        crate::identity::test_config_dir();
        let relay = crate::headless::tests::relay::start().await;
        let media = media().await;
        let (alice, channel) = member("Alice", &relay, &media.server_url).await;
        let (bob, _) = member("Bob", &relay, &media.server_url).await;
        let key = until(alice.state(), "Alice's media key", |s| {
            s.media_key.held_for(channel)
        })
        .await;
        until(bob.state(), "Bob's media key", |s| {
            (s.media_key.held_for(channel) == Some(key)).then_some(())
        })
        .await;

        let screen = Sender::start(&alice, TrackSource::Screenshare).await;
        // What a native publisher reports, so a receiver expects frames while it says it sends them.
        let status = serde_json::json!({"version": 2, "sid": screen.sid.as_str(),
            "width": SIDE.0, "height": SIDE.1, "primaryWidth": SIDE.0, "primaryHeight": SIDE.1,
            "captureFps": 30, "primaryFps": 30, "adaptive": false, "bandwidth": false});
        let reporter = {
            let room = screen.room.clone();
            tokio::spawn(async move {
                loop {
                    let _ = room
                        .local_participant()
                        .publish_data(livekit::DataPacket {
                            payload: serde_json::to_vec(&status).unwrap(),
                            topic: Some(super::policy::QUALITY_TOPIC.into()),
                            reliable: true,
                            ..Default::default()
                        })
                        .await;
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            })
        };

        bob.state()
            .write()
            .screen_viewing
            .watch(alice.pubkey.clone());
        let surface = TestSink::default();
        bob.session.viewer().sinks().attach(
            &alice.pubkey,
            VideoKind::Screen,
            Box::new(surface.clone()),
        );
        eventually("the screen on Bob's surface", || {
            seen(&surface).frames >= 10
        })
        .await;

        screen.feeding.store(false, Ordering::Relaxed);
        let started = std::time::Instant::now();
        eventually("Bob to resubscribe the frozen screen", || {
            bob.session
                .viewer()
                .repairs()
                .resubscribed
                .load(Ordering::Relaxed)
                >= 1
        })
        .await;
        let waited = started.elapsed();
        assert!(
            waited >= Duration::from_secs(12),
            "a stall is twelve seconds of evidence, not {waited:?}"
        );
        assert_eq!(
            bob.session
                .viewer()
                .repairs()
                .redialled
                .load(Ordering::Relaxed),
            0
        );
        let tile = bob.session.viewer().tiles()[&(alice.pubkey.clone(), VideoKind::Screen)].clone();
        eprintln!("[test] stalled tile after {waited:?}: {tile:?}");

        let before = seen(&surface).frames;
        screen.feeding.store(true, Ordering::Relaxed);
        eventually("frames after the resubscribe", || {
            seen(&surface).frames > before + 5
        })
        .await;
        reporter.abort();
        screen.stop().await;
        leave(vec![alice, bob]).await;
    });
}
