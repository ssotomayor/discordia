use std::sync::Arc;
use std::time::{Duration, Instant};

use livekit::options::TrackPublishOptions;
use livekit::prelude::*;
use livekit::track::{LocalAudioTrack, LocalTrack, TrackSource};
use livekit::webrtc::audio_source::native::NativeAudioSource;
use livekit::webrtc::prelude::{AudioSourceOptions, RtcAudioSource};
use livekit_api::access_token::{AccessToken, VideoGrants};
use nnnoiseless::DenoiseState;

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: u32 = 1;

#[path = "../src/connection_routes.rs"]
mod connection_routes;
#[path = "../src/features/voice_endpoints.rs"]
mod voice_endpoints;
#[path = "../src/features/voice_subscriptions.rs"]
mod voice_subscriptions;

#[tokio::test]
async fn an_unnegotiated_transceiver_has_no_receiving_direction() {
    use livekit::webrtc::{
        MediaType,
        peer_connection_factory::PeerConnectionFactory,
        rtp_transceiver::{RtpTransceiverDirection, RtpTransceiverInit},
    };

    let factory = PeerConnectionFactory::default();
    let connection = factory.create_peer_connection(Default::default()).unwrap();
    let transceiver = connection
        .add_transceiver_for_media(
            MediaType::Audio,
            RtpTransceiverInit {
                direction: RtpTransceiverDirection::RecvOnly,
                stream_ids: Vec::new(),
                send_encodings: Vec::new(),
            },
        )
        .unwrap();
    assert!(transceiver.mid().is_none());
    assert_eq!(
        transceiver.current_direction(),
        Some(RtpTransceiverDirection::Inactive)
    );
    connection.close();
}

#[tokio::test]
async fn initial_signal_budget_covers_a_stalled_websocket_without_waiting_for_validation() {
    stalled_signal_respects_budget(Duration::from_secs(5)).await;
}

#[tokio::test]
async fn initial_signal_budget_also_covers_validation_after_websocket_failure() {
    stalled_signal_respects_budget(Duration::from_millis(20)).await;
}

async fn stalled_signal_respects_budget(websocket_timeout: Duration) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (_stream, _) = listener.accept().await.unwrap();
        std::future::pending::<()>().await;
    });
    let token = AccessToken::with_api_key("test-key", "test-secret")
        .with_identity("timeout-test")
        .with_grants(VideoGrants {
            room_join: true,
            room: "timeout-test".into(),
            ..Default::default()
        })
        .to_jwt()
        .unwrap();
    let mut options = RoomOptions::default();
    options.join_retries = 0;
    options.connect_timeout = websocket_timeout;
    options.signal_connect_timeout = Some(Duration::from_millis(100));
    let started = Instant::now();
    let error = tokio::time::timeout(Duration::from_secs(2), Room::connect(&url, &token, options))
        .await
        .expect("signaling must not wait for the SDK validation timeout")
        .expect_err("stalled WebSocket must fail");
    server.abort();
    assert!(
        error
            .to_string()
            .contains("initial signaling budget exhausted"),
        "{error}"
    );
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
#[ignore = "starts the bundled SFU; verifies alternate IPv6 signaling and decoded audio without rendezvous"]
async fn alternate_ipv6_endpoint_delivers_audio_without_rendezvous() {
    alternate_endpoint_delivers_audio(true, false, TrackSource::Microphone).await;
}

#[tokio::test]
#[ignore = "starts the bundled SFU; verifies failed IPv6 signaling selects IPv4 and delivers decoded audio"]
async fn alternate_ipv4_endpoint_delivers_audio_without_rendezvous() {
    alternate_endpoint_delivers_audio(false, false, TrackSource::Microphone).await;
}

#[tokio::test]
#[ignore = "starts the bundled SFU; verifies native bearer signaling through the gateway and decoded audio"]
async fn gateway_signaling_delivers_native_audio_without_rendezvous() {
    alternate_endpoint_delivers_audio(false, true, TrackSource::Microphone).await;
}

#[tokio::test]
#[ignore = "starts the bundled SFU; verifies screen audio stays distinct from microphone audio"]
async fn bundled_sfu_preserves_screen_audio_source() {
    alternate_endpoint_delivers_audio(false, false, TrackSource::ScreenshareAudio).await;
}

async fn alternate_endpoint_delivers_audio(
    ipv6: bool,
    through_gateway: bool,
    track_source: TrackSource,
) {
    use futures_util::StreamExt;
    use livekit::webrtc::audio_stream::native::NativeAudioStream;

    // RUST_LOG=livekit::rtc_engine::peer_transport=debug prints every SDP.
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("discordia_server::livekit_bundle=info".parse().unwrap()),
        )
        .with_test_writer()
        .try_init();
    let creds = discordia_server::livekit_bundle::Credentials::generate();
    let data_dir = std::env::temp_dir().join(format!("discordia-direct-{}", uuid::Uuid::new_v4()));
    let _sfu = discordia_server::livekit_bundle::spawn_livekit(
        discordia_server::livekit_bundle::Advertise::Local,
        &creds,
        &data_dir,
    )
    .await
    .unwrap();
    let port = discordia_server::livekit_bundle::ports().ws;
    let gateway = if through_gateway {
        let config = discordia_server::ServerConfig {
            livekit: discordia_server::livekit::LiveKitConfig {
                explicit_url: None,
                port,
                api_key: creds.key.clone(),
                api_secret: creds.secret.clone(),
                ..discordia_server::livekit::LiveKitConfig::from_env(&data_dir)
            },
            operators: Default::default(),
            identities: Default::default(),
            launch: Default::default(),
            data_dir: data_dir.join("gateway"),
            admission: Default::default(),
        };
        Some(
            discordia_server::spawn("127.0.0.1:0".parse().unwrap(), 0, config)
                .await
                .unwrap(),
        )
    } else {
        None
    };
    // The gateway tunnels only for someone in the call the token names.
    let (_caller, publisher, room_name) = match &gateway {
        Some(gateway) => {
            let (session, key, channel) = join_call(gateway.addr).await;
            (Some(session), key, format!("voice-{channel}"))
        }
        None => (
            None,
            "publisher".to_string(),
            format!("direct-{}", uuid::Uuid::new_v4()),
        ),
    };
    let mint = |identity: &str| {
        AccessToken::with_api_key(&creds.key, &creds.secret)
            .with_identity(identity)
            .with_grants(VideoGrants {
                room_join: true,
                room: room_name.clone(),
                can_publish: true,
                can_subscribe: true,
                ..Default::default()
            })
            .to_jwt()
            .unwrap()
    };
    let closed = tokio::net::TcpListener::bind(if ipv6 { "127.0.0.1:0" } else { "[::1]:0" })
        .await
        .unwrap();
    let unavailable = format!("ws://{}", closed.local_addr().unwrap());
    drop(closed);
    let publisher_token = mint(&publisher);
    let available = if let Some(gateway) = &gateway {
        format!("ws://{}/sfu", gateway.addr)
    } else if ipv6 {
        format!("ws://[::1]:{port}")
    } else {
        format!("ws://127.0.0.1:{port}")
    };
    let mut options = RoomOptions::default();
    options.join_retries = 0;
    options.connect_timeout = Duration::from_secs(2);
    options.signal_connect_timeout = Some(Duration::from_secs(4));
    let ((publisher, _events), selected) =
        voice_endpoints::try_endpoints(unavailable, vec![available.clone()], |url| {
            let token = publisher_token.clone();
            let options = options.clone();
            async move {
                Room::connect(&url, &token, options)
                    .await
                    .map_err(|e| e.to_string())
            }
        })
        .await
        .unwrap_or_else(|error| {
            panic!("publisher could not join {room_name} via {available}: {error}")
        });
    assert_eq!(selected, available);
    let selective = track_source == TrackSource::ScreenshareAudio;
    let mut listener_options = RoomOptions::default();
    listener_options.auto_subscribe = false;
    let (listener, mut events) = Room::connect(
        &format!("ws://127.0.0.1:{port}"),
        &mint("listener"),
        listener_options,
    )
    .await
    .unwrap_or_else(|error| panic!("listener could not join {room_name} via port {port}: {error}"));
    let source = NativeAudioSource::new(AudioSourceOptions::default(), SAMPLE_RATE, CHANNELS, 1000);
    let track =
        LocalAudioTrack::create_audio_track("direct-tone", RtcAudioSource::Native(source.clone()));
    publisher
        .local_participant()
        .publish_track(
            LocalTrack::Audio(track),
            TrackPublishOptions {
                source: track_source,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let feeder = spawn_tone(source, 0.0, 0.2, None);
    let (watch_tx, mut watched) = tokio::sync::watch::channel(std::collections::HashSet::new());
    if selective {
        let result = tokio::time::timeout(Duration::from_millis(250), async {
            while let Some(event) = voice_subscriptions::next_event(
                &listener,
                "listener",
                true,
                &mut watched,
                &mut events,
            )
            .await
            {
                assert!(
                    !matches!(event, RoomEvent::TrackSubscribed { .. }),
                    "unwatched screen audio was subscribed"
                );
            }
        })
        .await;
        assert!(result.is_err());
        watch_tx.send_replace(std::collections::HashSet::from(["publisher".into()]));
    }
    let watch_started = Instant::now();
    let ev = if selective {
        selective_audio_event(&listener, &mut watched, &mut events, true, true).await
    } else {
        selective_audio_event(&listener, &mut watched, &mut events, false, true).await
    };
    let RoomEvent::TrackSubscribed {
        track: RemoteTrack::Audio(audio),
        publication,
        ..
    } = ev
    else {
        panic!("no audio track");
    };
    assert_eq!(publication.source(), track_source);
    let mut stream = NativeAudioStream::new(audio.rtc_track(), SAMPLE_RATE as i32, CHANNELS as i32);
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let frame = stream.next().await.expect("audio stream closed");
            if frame.data.iter().any(|sample| sample.unsigned_abs() > 100) {
                break;
            }
        }
    })
    .await
    .expect("direct audio did not decode");
    drop(stream);
    if selective {
        println!(
            "screen audio selection to first decoded tone: {:?}",
            watch_started.elapsed()
        );
        for pause in [
            Duration::ZERO,
            Duration::from_millis(250),
            Duration::from_secs(2),
        ] {
            watch_tx.send_replace(Default::default());
            let stopped = Instant::now();
            selective_audio_event(&listener, &mut watched, &mut events, true, false).await;
            assert!(!publication.is_desired());
            assert!(publication.track().is_none());
            println!(
                "screen audio deselection to unsubscribe: {:?}",
                stopped.elapsed()
            );
            tokio::time::sleep(pause).await;
            watch_tx.send_replace(std::collections::HashSet::from(["publisher".into()]));
            let restarted = Instant::now();
            let RoomEvent::TrackSubscribed {
                track: RemoteTrack::Audio(audio),
                ..
            } = selective_audio_event(&listener, &mut watched, &mut events, true, true).await
            else {
                panic!("screen audio did not resume")
            };
            let mut resumed =
                NativeAudioStream::new(audio.rtc_track(), SAMPLE_RATE as i32, CHANNELS as i32);
            tokio::time::timeout(Duration::from_secs(8), async {
                loop {
                    let frame = resumed.next().await.expect("resumed stream closed");
                    if frame.data.iter().any(|sample| sample.unsigned_abs() > 100) {
                        break;
                    }
                }
            })
            .await
            .expect("resumed screen audio did not decode");
            println!(
                "screen audio reselection to decoded tone: {:?}",
                restarted.elapsed()
            );
        }
    }
    let send_route = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let published = publisher.get_stats().await.unwrap();
            if let Some(route) = connection_routes::selected_media_route(&published.publisher_stats)
            {
                break route;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("publisher must have a selected audio route");
    let receive_route = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let received = listener.get_stats().await.unwrap();
            if let Some(route) = connection_routes::selected_media_routes(
                &received.publisher_stats,
                &received.subscriber_stats,
            )
            .1
            {
                break route;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("listener must have a selected audio route");
    for route in [send_route, receive_route] {
        assert!(!route.relayed, "{route:?}");
        assert_ne!(route.family, "IP unknown", "{route:?}");
        assert!(
            matches!(route.protocol.as_str(), "udp" | "tcp"),
            "{route:?}"
        );
    }
    feeder.stop().await;
    listener.close().await.unwrap();
    publisher.close().await.unwrap();
}

async fn join_call(gateway: std::net::SocketAddr) -> (discordia_bot::Bot, String, uuid::Uuid) {
    use discordia_server::protocol::{ChannelKind, ClientMessage, ServerMessage};
    let id = discordia_bot::BotIdentity::generate();
    let mut bot =
        discordia_bot::Bot::connect_as_user(&format!("ws://{gateway}/gateway"), &id, "Caller")
            .await
            .unwrap();
    let next = async |bot: &mut discordia_bot::Bot| {
        tokio::time::timeout(Duration::from_secs(5), bot.next_event())
            .await
            .unwrap()
            .unwrap()
    };
    bot.send(&ClientMessage::CreateGuild {
        name: "Call".into(),
        template: None,
    })
    .await
    .unwrap();
    let guild_id = loop {
        if let ServerMessage::GuildJoined { guild, .. } = next(&mut bot).await {
            break guild.id;
        }
    };
    bot.send(&ClientMessage::CreateChannel {
        user_limit: 0,
        divider: Default::default(),
        guild_id,
        name: "Room".into(),
        kind: ChannelKind::Voice,
        topic: None,
    })
    .await
    .unwrap();
    let channel = loop {
        if let ServerMessage::ChannelCreate(ch) = next(&mut bot).await
            && ch.name == "Room"
        {
            break ch.id;
        }
    };
    bot.send(&ClientMessage::JoinVoice {
        channel_id: channel,
        preferences: None,
    })
    .await
    .unwrap();
    loop {
        if let ServerMessage::VoiceStateUpdate(vs) = next(&mut bot).await
            && vs.channel_id == Some(channel)
        {
            break;
        }
    }
    (bot, id.pubkey().to_string(), channel)
}

async fn selective_audio_event(
    room: &Room,
    watched: &mut tokio::sync::watch::Receiver<std::collections::HashSet<String>>,
    events: &mut tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
    screen_only: bool,
    subscribed: bool,
) -> RoomEvent {
    tokio::time::timeout(Duration::from_secs(8), async {
        while let Some(event) =
            voice_subscriptions::next_event(room, "listener", screen_only, watched, events).await
        {
            if matches!(
                (&event, subscribed),
                (RoomEvent::TrackSubscribed { .. }, true)
                    | (RoomEvent::TrackUnsubscribed { .. }, false)
            ) {
                return event;
            }
        }
        panic!("screen audio event stream closed")
    })
    .await
    .expect("screen audio selection did not complete")
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.into())
}

fn token(identity: &str, room: &str, can_publish: bool) -> String {
    AccessToken::with_api_key(
        &env_or("LIVEKIT_API_KEY", "devkey"),
        &env_or(
            "LIVEKIT_API_SECRET",
            "secret-must-be-at-least-32-chars-long",
        ),
    )
    .with_identity(identity)
    .with_name(identity)
    .with_grants(VideoGrants {
        room_join: true,
        room: room.to_string(),
        can_publish,
        can_subscribe: true,
        can_publish_data: can_publish,
        ..Default::default()
    })
    .to_jwt()
    .expect("mint")
}

async fn publish_silence(room: &Room, source: TrackSource) -> Result<(), String> {
    let src = NativeAudioSource::new(AudioSourceOptions::default(), SAMPLE_RATE, CHANNELS, 1000);
    let track = LocalAudioTrack::create_audio_track("probe", RtcAudioSource::Native(src));
    room.local_participant()
        .publish_track(
            LocalTrack::Audio(track),
            TrackPublishOptions {
                source,
                ..Default::default()
            },
        )
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

async fn wait_for(
    events: &mut tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
    label: &str,
    pred: impl Fn(&RoomEvent) -> bool,
) -> RoomEvent {
    let deadline = Duration::from_secs(15);
    tokio::time::timeout(deadline, async {
        loop {
            let ev = events.recv().await.expect("event stream closed");
            println!("[{label}] {ev:?}");
            if pred(&ev) {
                return ev;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("[{label}] timed out after {deadline:?}"))
}

#[tokio::test]
#[ignore = "needs a running LiveKit server; see the module docs"]
async fn subscribe_only_identity_still_receives_audio() {
    let url = env_or("LIVEKIT_URL", "ws://127.0.0.1:7880");
    let room_name = format!("screen-{}", uuid::Uuid::new_v4());
    let pubkey = "a".repeat(64);

    let (sharer, mut sharer_events) = Room::connect(
        &url,
        &token(&pubkey, &room_name, true),
        RoomOptions::default(),
    )
    .await
    .expect("sharer connects");

    let (listener, mut listener_events) = Room::connect(
        &url,
        &token(&format!("{pubkey}#audio"), &room_name, false),
        RoomOptions::default(),
    )
    .await
    .expect("the subscribe-only identity must still be allowed to connect");

    println!("both peers connected to {room_name}");

    publish_silence(&sharer, TrackSource::Screenshare)
        .await
        .expect("sharer publishes");

    wait_for(&mut listener_events, "listener", |ev| {
        matches!(ev, RoomEvent::TrackSubscribed { .. })
    })
    .await;

    let refused = publish_silence(&listener, TrackSource::Microphone).await;
    assert!(
        refused.is_err(),
        "the SFU accepted a publish from an identity minted without publish rights"
    );
    println!(
        "publish did not succeed, as required: {}",
        refused.unwrap_err()
    );

    let _ = sharer_events.recv().await;
    listener.close().await.ok();
    sharer.close().await.ok();
}

const FRAME: usize = 480;
const WARMUP_HOPS: usize = 100;
const TONE_HZ: f32 = 440.0;
const AMPLITUDE: f32 = 0.5;

fn tone_purity(samples: &[f32], hz: f32) -> f32 {
    const WINDOW: usize = 4800;
    if samples.len() < WINDOW {
        return goertzel_ratio(samples, hz);
    }
    let mut acc = 0.0f32;
    let mut n = 0usize;
    for chunk in samples.as_chunks::<WINDOW>().0 {
        acc += goertzel_ratio(chunk, hz);
        n += 1;
    }
    acc / n as f32
}

fn goertzel_ratio(samples: &[f32], hz: f32) -> f32 {
    let n = samples.len() as f32;
    let k = (n * hz / SAMPLE_RATE as f32).round();
    let w = 2.0 * std::f32::consts::PI * k / n;
    let (cw, sw) = (w.cos(), w.sin());
    let coeff = 2.0 * cw;
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    let mut total = 0.0f32;
    for &x in samples {
        let s0 = x + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
        total += x * x;
    }
    let re = s1 - s2 * cw;
    let im = s2 * sw;
    let at_hz = 2.0 * (re * re + im * im) / n;
    if total <= f32::EPSILON {
        0.0
    } else {
        (at_hz / total).clamp(0.0, 1.0)
    }
}

fn band_energy(samples: &[f32], hz: f32, half_width: f32) -> f32 {
    const WINDOW: usize = 4800; // 10 Hz bins
    if samples.len() < WINDOW {
        return goertzel_ratio(samples, hz);
    }
    let step = SAMPLE_RATE as f32 / WINDOW as f32;
    let mut acc = 0.0f32;
    let mut n = 0usize;
    for chunk in samples.as_chunks::<WINDOW>().0 {
        let mut f = hz - half_width;
        let mut sum = 0.0f32;
        while f <= hz + half_width {
            sum += goertzel_ratio(chunk, f);
            f += step;
        }
        acc += sum.min(1.0);
        n += 1;
    }
    acc / n as f32
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

fn tone_samples(n: usize, amplitude: f32) -> Vec<f32> {
    let step = 2.0 * std::f32::consts::PI * TONE_HZ / SAMPLE_RATE as f32;
    let mut phase = 0.0f32;
    (0..n)
        .map(|_| {
            let v = phase.sin() * amplitude;
            phase = (phase + step) % (2.0 * std::f32::consts::PI);
            v
        })
        .collect()
}

fn spawn_tone(
    source: NativeAudioSource,
    noise: f32,
    amplitude: f32,
    denoise: Option<f32>,
) -> Feeder {
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let rt = tokio::runtime::Handle::current();
    let handle = tokio::task::spawn_blocking(move || {
        let mut phase = 0.0f32;
        let step = 2.0 * std::f32::consts::PI * TONE_HZ / SAMPLE_RATE as f32;
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut model = denoise.map(|_| DenoiseState::new());
        let original_mix = denoise.map_or(0.0, |db| 10f32.powf(-db / 20.0));
        let mut noisy = [0.0; FRAME];
        let mut enhanced = [0.0; FRAME];
        let mut previous = [0.0; FRAME];
        let mut applied = Applied::default();
        let mut next_frame = Instant::now();
        while !flag.load(std::sync::atomic::Ordering::Relaxed) {
            let mut hop: Vec<f32> = (0..FRAME)
                .map(|_| {
                    let mut v = phase.sin() * amplitude;
                    phase = (phase + step) % (2.0 * std::f32::consts::PI);
                    if noise > 0.0 {
                        seed = seed
                            .wrapping_mul(6364136223846793005)
                            .wrapping_add(1442695040888963407);
                        let u = (seed >> 40) as f32 / (1u32 << 23) as f32 - 1.0;
                        v += u * noise;
                    }
                    v.clamp(-1.0, 1.0)
                })
                .collect();

            if let Some(m) = model.as_mut() {
                let before = rms(&hop);
                for (input, sample) in noisy.iter_mut().zip(&hop) {
                    *input = sample * 32_768.0;
                }
                m.process_frame(&mut enhanced, &noisy);
                for ((sample, filtered), original) in
                    hop.iter_mut().zip(enhanced).zip(&mut previous)
                {
                    let current = *sample;
                    let filtered = filtered / 32_768.0;
                    *sample = filtered + (*original - filtered) * original_mix;
                    *original = current;
                }
                let after = rms(&hop);
                if applied.skipped < WARMUP_HOPS {
                    applied.skipped += 1;
                } else if before > 0.0 {
                    applied.energy_in += (before as f64) * (before as f64);
                    applied.energy_out += (after as f64) * (after as f64);
                    applied.hops += 1;
                }
            }

            let data: Vec<i16> = hop
                .iter()
                .map(|v| (v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
                .collect();
            let frame = livekit::webrtc::audio_frame::AudioFrame {
                data: data.into(),
                sample_rate: SAMPLE_RATE,
                num_channels: CHANNELS,
                samples_per_channel: FRAME as u32,
            };
            if rt.block_on(source.capture_frame(&frame)).is_err() {
                return applied;
            }
            next_frame += Duration::from_secs_f64(FRAME as f64 / SAMPLE_RATE as f64);
            std::thread::sleep(next_frame.saturating_duration_since(Instant::now()));
        }
        applied
    });
    Feeder {
        handle: Some(handle),
        stop,
    }
}

struct Feeder {
    handle: Option<tokio::task::JoinHandle<Applied>>,
    stop: Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for Feeder {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Feeder {
    async fn stop(mut self) -> Applied {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let handle = self.handle.take().expect("stop is called once");
        match handle.await {
            Ok(applied) => applied,
            Err(e) => panic!("the feeder died before the measurement finished: {e}"),
        }
    }
}

#[derive(Default)]
struct Applied {
    energy_in: f64,
    energy_out: f64,
    hops: usize,
    skipped: usize,
}

impl Applied {
    fn mean_db(&self) -> Option<f32> {
        (self.hops > 0).then(|| 10.0 * (self.energy_out / self.energy_in).log10() as f32)
    }
}

#[derive(Clone, Copy)]
struct Config {
    apm: bool,
    red: bool,
    dtx: bool,
    max_bitrate: Option<u64>,
    noise: f32,
    talker_key: Option<&'static str>,
    listener_key: Option<&'static str>,
    agc: Option<bool>,
    amplitude: f32,
    denoise: Option<f32>,
}

fn room_options(key: Option<&str>) -> RoomOptions {
    let mut opts = RoomOptions::default();
    if let Some(key) = key {
        let provider = livekit::e2ee::key_provider::KeyProvider::with_shared_key(
            livekit::e2ee::key_provider::KeyProviderOptions::default(),
            key.as_bytes().to_vec(),
        );
        opts.encryption = Some(livekit::e2ee::E2eeOptions {
            encryption_type: livekit::e2ee::EncryptionType::Gcm,
            key_provider: provider,
        });
    }
    opts
}

impl Config {
    fn transport_only() -> Self {
        Self {
            apm: false,
            red: true,
            dtx: true,
            max_bitrate: None,
            noise: 0.0,
            talker_key: None,
            listener_key: None,
            agc: None,
            amplitude: AMPLITUDE,
            denoise: None,
        }
    }

    fn quiet_with_agc(amplitude: f32, agc: bool) -> Self {
        Self {
            amplitude,
            agc: Some(agc),
            ..Self::transport_only()
        }
    }

    fn encrypted(talker: &'static str, listener: &'static str) -> Self {
        Self {
            talker_key: Some(talker),
            listener_key: Some(listener),
            ..Self::transport_only()
        }
    }
}

struct Metrics {
    frames: usize,
    samples: usize,
    rate: f32,
    r_in: f32,
    r_out: f32,
    db: f32,
    purity_in: f32,
    purity_out: f32,
    band_in: f32,
    band_out: f32,
    in_bytes: u64,
    h2: f32,
    h3: f32,
    applied_db: Option<f32>,
}

async fn measure_round_trip(cfg: Config) -> Metrics {
    use futures_util::StreamExt as _;
    use livekit::webrtc::audio_stream::native::NativeAudioStream;

    let url = env_or("LIVEKIT_URL", "ws://127.0.0.1:7880");
    let room_name = format!("voice-{}", uuid::Uuid::new_v4());

    let (talker, _t_events) = Room::connect(
        &url,
        &token("talker", &room_name, true),
        room_options(cfg.talker_key),
    )
    .await
    .expect("talker connects");
    let (listener, mut listener_events) = Room::connect(
        &url,
        &token("listener", &room_name, true),
        room_options(cfg.listener_key),
    )
    .await
    .expect("listener connects");

    let opts = AudioSourceOptions {
        echo_cancellation: cfg.apm,
        noise_suppression: cfg.apm,
        auto_gain_control: cfg.agc.unwrap_or(cfg.apm),
    };
    let source = NativeAudioSource::new(opts, SAMPLE_RATE, CHANNELS, 1000);
    let track = LocalAudioTrack::create_audio_track("tone", RtcAudioSource::Native(source.clone()));
    talker
        .local_participant()
        .publish_track(
            LocalTrack::Audio(track),
            TrackPublishOptions {
                source: TrackSource::Microphone,
                red: cfg.red,
                dtx: cfg.dtx,
                audio_encoding: cfg
                    .max_bitrate
                    .map(|max_bitrate| livekit::options::AudioEncoding { max_bitrate }),
                ..Default::default()
            },
        )
        .await
        .expect("publish the tone");
    let feeder = spawn_tone(source, cfg.noise, cfg.amplitude, cfg.denoise);

    let ev = wait_for(&mut listener_events, "listener", |ev| {
        matches!(ev, RoomEvent::TrackSubscribed { .. })
    })
    .await;
    let RoomEvent::TrackSubscribed { track, .. } = ev else {
        unreachable!()
    };
    let RemoteTrack::Audio(audio) = track else {
        panic!("expected an audio track")
    };
    let mut stream = NativeAudioStream::new(audio.rtc_track(), SAMPLE_RATE as i32, CHANNELS as i32);

    const WARMUP: Duration = Duration::from_secs(1);
    const TOTAL: Duration = Duration::from_secs(5);
    let started = Instant::now();
    let mut received: Vec<f32> = Vec::new();
    let mut frames = 0usize;
    while started.elapsed() < TOTAL {
        let Ok(Some(f)) = tokio::time::timeout(Duration::from_secs(2), stream.next()).await else {
            break;
        };
        frames += 1;
        if started.elapsed() > WARMUP {
            received.extend(f.data.iter().map(|s| *s as f32 / i16::MAX as f32));
        }
    }
    let window = started.elapsed().saturating_sub(WARMUP).as_secs_f32();
    let applied = feeder.stop().await;

    let in_bytes = listener
        .get_stats()
        .await
        .unwrap()
        .publisher_stats
        .iter()
        .filter_map(|s| match s {
            livekit::webrtc::stats::RtcStats::InboundRtp(i) if i.stream.kind == "audio" => {
                Some(i.inbound.bytes_received)
            }
            _ => None,
        })
        .sum();

    let sent = tone_samples(received.len(), cfg.amplitude);
    let (r_in, r_out) = (rms(&sent), rms(&received));
    let m = Metrics {
        frames,
        samples: received.len(),
        rate: received.len() as f32 / CHANNELS as f32 / window,
        r_in,
        r_out,
        db: 20.0 * (r_out / r_in).log10(),
        purity_in: tone_purity(&sent, TONE_HZ),
        purity_out: tone_purity(&received, TONE_HZ),
        band_in: band_energy(&sent, TONE_HZ, 40.0),
        band_out: band_energy(&received, TONE_HZ, 40.0),
        in_bytes,
        h2: tone_purity(&received, TONE_HZ * 2.0),
        h3: tone_purity(&received, TONE_HZ * 3.0),
        applied_db: applied.mean_db(),
    };

    listener.close().await.ok();
    talker.close().await.ok();
    m
}

#[tokio::test]
#[ignore = "needs a running LiveKit server; see the module docs"]
async fn a_tone_survives_the_round_trip() {
    let m = measure_round_trip(Config::transport_only()).await;

    assert!(
        m.samples > SAMPLE_RATE as usize,
        "only {} samples in the steady-state window",
        m.samples
    );

    report("APM off (baseline)", &m);

    assert!(
        (m.rate - SAMPLE_RATE as f32).abs() < SAMPLE_RATE as f32 * 0.05,
        "effective rate {:.0} Hz is more than 5% off nominal",
        m.rate
    );
    assert!(
        m.db.abs() < 3.0,
        "level moved by {:+.2} dB end to end",
        m.db
    );
    assert!(
        m.band_out > 0.80,
        "only {:.1}% of the received energy is within 40 Hz of {TONE_HZ} — the \
         signal is not coming back as the tone that went in",
        m.band_out * 100.0
    );
    assert!(
        m.h2 < 0.02,
        "energy showed up at the second harmonic — something in the path is \
         distorting rather than merely coding"
    );
}

#[tokio::test]
#[ignore = "needs a running LiveKit server; see the module docs"]
async fn media_encryption_carries_audio_only_when_the_keys_agree() {
    let agreed = measure_round_trip(Config::encrypted(
        "a-shared-passphrase",
        "a-shared-passphrase",
    ))
    .await;
    report("E2EE, keys agree", &agreed);

    assert!(
        agreed.samples > SAMPLE_RATE as usize,
        "only {} samples came back with matching keys — encryption stopped the \
         audio rather than merely protecting it",
        agreed.samples
    );
    assert!(
        agreed.band_out > 0.80,
        "only {:.1}% of the received energy is the tone, with keys that match",
        agreed.band_out * 100.0
    );
    assert!(
        agreed.db.abs() < 3.0,
        "level moved by {:+.2} dB with encryption on",
        agreed.db
    );

    let split = measure_round_trip(Config::encrypted("one-passphrase", "another-passphrase")).await;
    report("E2EE, keys differ", &split);

    assert!(
        split.r_out < agreed.r_out * 0.01,
        "audio came through at {:.4} RMS with mismatched keys, against {:.4} \
         with matching ones — either the keys are not being applied or the \
         frames are not encrypted at all",
        split.r_out,
        agreed.r_out
    );
    assert!(
        split.band_out < 0.20,
        "{:.1}% of the received energy was still the tone with mismatched keys",
        split.band_out * 100.0
    );
}

/// #244: audio RED used to be synthesized by the SFU, which E2EE turns off, so
/// an encrypted guild call ran without redundancy while a DM call — and the
/// same call unencrypted — kept it. The publisher now sends RED itself, and the
/// SFU forwards it untouched; the encrypted wire must carry the extra bytes.
#[tokio::test]
#[ignore = "starts the bundled SFU; verifies RED survives E2EE"]
async fn audio_red_survives_end_to_end_encryption() {
    let creds = discordia_server::livekit_bundle::Credentials {
        key: env_or("LIVEKIT_API_KEY", "devkey"),
        secret: env_or(
            "LIVEKIT_API_SECRET",
            "secret-must-be-at-least-32-chars-long",
        ),
    };
    let data_dir = std::env::temp_dir().join(format!("discordia-red-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&data_dir).unwrap();
    let _sfu = discordia_server::livekit_bundle::spawn_livekit(
        discordia_server::livekit_bundle::Advertise::Mapped(std::net::IpAddr::V4(
            std::net::Ipv4Addr::LOCALHOST,
        )),
        &creds,
        &data_dir,
    )
    .await
    .expect("start the bundled SFU");

    let with_red = measure_round_trip(Config::encrypted(
        "a-shared-passphrase",
        "a-shared-passphrase",
    ))
    .await;
    let without = measure_round_trip(Config {
        red: false,
        ..Config::encrypted("a-shared-passphrase", "a-shared-passphrase")
    })
    .await;
    report("E2EE with RED", &with_red);
    report("E2EE without RED", &without);

    assert!(
        with_red.samples > SAMPLE_RATE as usize && with_red.band_out > 0.80,
        "the encrypted tone stopped decoding once RED was on: {} samples, band {:.4}",
        with_red.samples,
        with_red.band_out
    );
    assert!(
        without.samples > SAMPLE_RATE as usize,
        "the encrypted tone stopped decoding"
    );
    assert!(
        with_red.in_bytes > without.in_bytes * 3 / 2,
        "RED added no redundancy on the encrypted wire: {} vs {} inbound bytes",
        with_red.in_bytes,
        without.in_bytes
    );

    let split = measure_round_trip(Config::encrypted("one-passphrase", "another-passphrase")).await;
    assert!(
        split.r_out < with_red.r_out * 0.01 && split.band_out < 0.20,
        "RED leaked the tone across mismatched E2EE keys: {:.4} RMS against {:.4}",
        split.r_out,
        with_red.r_out
    );
}

#[tokio::test]
#[ignore = "needs a running LiveKit server; see the module docs"]
async fn agc_is_measured_against_the_assumption_the_gate_default_rests_on() {
    const QUIET: f32 = 0.04;

    let off = measure_round_trip(Config::quiet_with_agc(QUIET, false)).await;
    report("quiet tone, AGC off", &off);
    let on = measure_round_trip(Config::quiet_with_agc(QUIET, true)).await;
    report("quiet tone, AGC on", &on);

    println!("--- AGC ---");
    println!("level off / on     : {:+.2} dB / {:+.2} dB", off.db, on.db);
    println!("difference         : {:+.2} dB", on.db - off.db);

    assert!(
        off.samples > SAMPLE_RATE as usize && on.samples > SAMPLE_RATE as usize,
        "a run delivered too little to measure: {} off, {} on",
        off.samples,
        on.samples
    );
    assert!(
        off.band_out > 0.50 && on.band_out > 0.50,
        "the tone did not survive the trip at this level ({:.2} off, {:.2} on) — \
         measure the path before reading anything into the gain",
        off.band_out,
        on.band_out
    );

    let gain = on.db - off.db;
    assert!(
        gain.abs() < 1.0,
        "AGC moved the level by {gain:+.2} dB, having measured inert at ±0.03 dB. \
         If it now works, issue #169 is resting on a \
         different world than the one it was written in — read it before \
         widening this bound"
    );
}

fn report(label: &str, m: &Metrics) {
    println!("--- {label} ---");
    println!("frames decoded     : {}", m.frames);
    println!("inbound bytes      : {}", m.in_bytes);
    println!("samples analysed   : {}", m.samples);
    println!(
        "effective rate     : {:.0} Hz/ch (nominal {SAMPLE_RATE})",
        m.rate
    );
    println!(
        "RMS in / out       : {:.4} / {:.4}  ({:+.2} dB)",
        m.r_in, m.r_out, m.db
    );
    println!(
        "tone purity in/out : {:.4} / {:.4}",
        m.purity_in, m.purity_out
    );
    println!("energy in ±40 Hz   : {:.4} / {:.4}", m.band_in, m.band_out);
    println!(
        "harmonics out      : 880 Hz {:.4}, 1320 Hz {:.4}",
        m.h2, m.h3
    );
    if let Some(db) = m.applied_db {
        println!("RNNoise            : {db:+.2} dB applied per hop, mean");
    }
}

#[tokio::test]
#[ignore = "needs a running LiveKit server; see the module docs"]
async fn the_knobs_that_shape_voice_quality_are_measured() {
    let base = Config::transport_only();
    let rows: Vec<(&str, Config)> = vec![
        ("APM off (baseline)", base),
        ("APM on (mic-realistic)", Config { apm: true, ..base }),
        ("red off", Config { red: false, ..base }),
        ("dtx off", Config { dtx: false, ..base }),
        (
            "bitrate 16 kbps",
            Config {
                max_bitrate: Some(16_000),
                ..base
            },
        ),
        (
            "bitrate 64 kbps",
            Config {
                max_bitrate: Some(64_000),
                ..base
            },
        ),
        (
            "noise 0.15, APM off",
            Config {
                noise: 0.15,
                ..base
            },
        ),
        (
            "noise 0.15, APM on",
            Config {
                noise: 0.15,
                apm: true,
                ..base
            },
        ),
        (
            "noise 0.15, RNNoise 30 dB",
            Config {
                noise: 0.15,
                denoise: Some(30.0),
                ..base
            },
        ),
        (
            "noise 0.15, RNNoise 12 dB",
            Config {
                noise: 0.15,
                denoise: Some(12.0),
                ..base
            },
        ),
        (
            "noise 0.15, RNNoise 100 dB",
            Config {
                noise: 0.15,
                denoise: Some(100.0),
                ..base
            },
        ),
    ];

    let mut measured = Vec::new();
    for (label, cfg) in rows {
        let m = measure_round_trip(cfg).await;
        report(label, &m);
        assert!(
            m.samples > SAMPLE_RATE as usize,
            "{label}: only {} samples — this configuration stopped delivering \
             audio, which is not a quality trade-off but a broken path",
            m.samples
        );
        measured.push((label, m));
    }

    println!();
    println!(
        "{:<24} {:>9} {:>10} {:>10} {:>9} {:>11}",
        "configuration", "level dB", "band ±40", "purity", "h2", "RNNoise applied"
    );
    for (label, m) in &measured {
        let applied = match m.applied_db {
            Some(db) => format!("{db:+.2} dB"),
            None => "—".to_string(),
        };
        println!(
            "{label:<24} {:>+9.2} {:>10.4} {:>10.4} {:>9.4} {applied:>11}",
            m.db, m.band_out, m.purity_out, m.h2
        );
    }
}

/// What a moderator's disconnect, a kick or a dropped socket relies on when the
/// app itself does not hang up: the server removes every seat the person holds.
#[tokio::test]
#[ignore = "needs a running LiveKit server; see the module docs"]
async fn the_server_evicts_every_seat_a_person_holds_in_a_call() {
    let url = env_or("LIVEKIT_URL", "ws://127.0.0.1:7880");
    let channel = uuid::Uuid::new_v4();
    let who = format!("evictee-{}", uuid::Uuid::new_v4().simple());
    let voice_room = discordia_server::livekit::room_name(channel);
    let screen_room = discordia_server::livekit::screen_room_name(channel);
    let audio_identity = discordia_server::livekit::screen_audio_identity(&who);
    let video_identity = discordia_server::livekit::screen_video_identity(&who);
    let viewer_identity = discordia_server::livekit::screen_viewer_identity(&who);

    let mut seats = Vec::new();
    for (room, identity) in [
        (&voice_room, who.clone()),
        (&screen_room, who.clone()),
        (&screen_room, audio_identity),
        (&screen_room, video_identity),
        (&screen_room, viewer_identity),
    ] {
        let (joined, events) =
            Room::connect(&url, &token(&identity, room, true), RoomOptions::default())
                .await
                .unwrap_or_else(|e| panic!("{identity} could not join {room}: {e}"));
        seats.push((identity, joined, events));
    }

    let cfg = discordia_server::livekit::LiveKitConfig {
        explicit_url: Some(url.clone()),
        port: 7880,
        lan_host: None,
        public_host: None,
        alternate_hosts: Vec::new(),
        fallback: None,
        api_key: env_or("LIVEKIT_API_KEY", "devkey"),
        api_secret: env_or(
            "LIVEKIT_API_SECRET",
            "secret-must-be-at-least-32-chars-long",
        ),
        minter: None,
        ice_servers: Default::default(),
        local_sfu: Default::default(),
    };
    discordia_server::livekit::evict(&cfg, channel, &who).await;

    for (identity, _room, mut events) in seats {
        wait_for(&mut events, &identity, |ev| {
            matches!(
                ev,
                RoomEvent::Disconnected {
                    reason: livekit::DisconnectReason::ParticipantRemoved
                }
            )
        })
        .await;
    }
}

/// #466: after a member is removed, the call's lowest key mints a new key, sends it,
/// and switches to it at once (`mediakey::rekey_after_removal`); everyone else gets it
/// a round trip later and decrypts its frames as failures until then. Both ends here run
/// what `e2ee::apply_key` runs: the new key on shared index 0, then `set_enabled(true)`.
#[tokio::test]
#[ignore = "starts the bundled SFU; verifies a mid-call rekey is heard again once the listener has the key"]
async fn a_rekeyed_talker_is_heard_again_once_the_listener_has_the_key() {
    let creds = discordia_server::livekit_bundle::Credentials {
        key: env_or("LIVEKIT_API_KEY", "devkey"),
        secret: env_or(
            "LIVEKIT_API_SECRET",
            "secret-must-be-at-least-32-chars-long",
        ),
    };
    let data_dir = std::env::temp_dir().join(format!("discordia-rekey-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&data_dir).unwrap();
    let _sfu = discordia_server::livekit_bundle::spawn_livekit(
        discordia_server::livekit_bundle::Advertise::Mapped(std::net::IpAddr::V4(
            std::net::Ipv4Addr::LOCALHOST,
        )),
        &creds,
        &data_dir,
    )
    .await
    .expect("start the bundled SFU");

    // One round trip, and long enough to outlast any ratchet window.
    for delay in [Duration::from_millis(150), Duration::from_secs(3)] {
        let heard = rekey_round_trip(delay).await;
        println!(
            "rekey, listener {:>5} ms late: before {:.3}, during {:.3}, after {:.3} (band energy)",
            delay.as_millis(),
            heard.before,
            heard.during,
            heard.after
        );
        assert!(
            heard.before > 0.80,
            "the call never decoded: {:.3}",
            heard.before
        );
        assert!(
            heard.after > 0.80,
            "the talker stayed unheard after the listener took the new key ({} ms late): {:.3}",
            delay.as_millis(),
            heard.after
        );
    }
}

struct Heard {
    before: f32,
    during: f32,
    after: f32,
}

async fn rekey_round_trip(delay: Duration) -> Heard {
    use futures_util::StreamExt as _;
    use livekit::e2ee::key_provider::{KeyProvider, KeyProviderOptions};
    use livekit::webrtc::audio_stream::native::NativeAudioStream;

    const OLD: &[u8] = b"the-call-key-before-the-removal";
    const NEW: &[u8] = b"the-key-the-rekey-minted-after";
    let url = env_or("LIVEKIT_URL", "ws://127.0.0.1:7880");
    let room_name = format!("voice-{}", uuid::Uuid::new_v4());
    let options = |provider: &KeyProvider| {
        let mut opts = RoomOptions::default();
        opts.encryption = Some(livekit::e2ee::E2eeOptions {
            encryption_type: livekit::e2ee::EncryptionType::Gcm,
            key_provider: provider.clone(),
        });
        opts
    };
    // `e2ee::key_options`. With the default 16-step window the listener stayed silent for
    // good even when the key came 150 ms late; it recovered only from a simultaneous switch.
    let key_options = || KeyProviderOptions {
        ratchet_window_size: 0,
        failure_tolerance: -1,
        ..KeyProviderOptions::default()
    };
    let talker_keys = KeyProvider::with_shared_key(key_options(), OLD.to_vec());
    let listener_keys = KeyProvider::with_shared_key(key_options(), OLD.to_vec());

    let (talker, _t_events) = Room::connect(
        &url,
        &token("talker", &room_name, true),
        options(&talker_keys),
    )
    .await
    .expect("talker connects");
    let (listener, mut listener_events) = Room::connect(
        &url,
        &token("listener", &room_name, true),
        options(&listener_keys),
    )
    .await
    .expect("listener connects");

    let source = NativeAudioSource::new(AudioSourceOptions::default(), SAMPLE_RATE, CHANNELS, 1000);
    let track = LocalAudioTrack::create_audio_track("tone", RtcAudioSource::Native(source.clone()));
    talker
        .local_participant()
        .publish_track(
            LocalTrack::Audio(track),
            TrackPublishOptions {
                source: TrackSource::Microphone,
                red: true,
                dtx: true,
                ..Default::default()
            },
        )
        .await
        .expect("publish the tone");
    let feeder = spawn_tone(source, 0.0, AMPLITUDE, None);

    let ev = wait_for(&mut listener_events, "listener", |ev| {
        matches!(ev, RoomEvent::TrackSubscribed { .. })
    })
    .await;
    let RoomEvent::TrackSubscribed { track, .. } = ev else {
        unreachable!()
    };
    let RemoteTrack::Audio(audio) = track else {
        panic!("expected an audio track")
    };
    let mut stream = NativeAudioStream::new(audio.rtc_track(), SAMPLE_RATE as i32, CHANNELS as i32);

    let mut listen = async |span: Duration| {
        let started = Instant::now();
        let mut got: Vec<f32> = Vec::new();
        while started.elapsed() < span {
            match tokio::time::timeout(Duration::from_millis(500), stream.next()).await {
                Ok(Some(f)) => got.extend(f.data.iter().map(|s| *s as f32 / i16::MAX as f32)),
                Ok(None) => break,
                Err(_) => {}
            }
        }
        if got.len() < SAMPLE_RATE as usize / 4 {
            0.0
        } else {
            band_energy(&got, TONE_HZ, 40.0)
        }
    };

    listen(Duration::from_secs(1)).await;
    let before = listen(Duration::from_secs(2)).await;

    talker_keys.set_shared_key(NEW.to_vec(), 0);
    talker.e2ee_manager().set_enabled(true);
    let during = listen(delay).await;

    listener_keys.set_shared_key(NEW.to_vec(), 0);
    listener.e2ee_manager().set_enabled(true);
    listen(Duration::from_secs(1)).await;
    let after = listen(Duration::from_secs(3)).await;

    feeder.stop().await;
    listener.close().await.ok();
    talker.close().await.ok();
    Heard {
        before,
        during,
        after,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "starts a bundled SFU and forces publisher reconnects"]
async fn encrypted_screen_media_survives_publisher_reconnects() {
    use discordia_server::livekit_bundle::{self, Advertise, Credentials};
    use futures_util::StreamExt;
    use livekit::SimulateScenario;
    use livekit::webrtc::audio_stream::native::NativeAudioStream;
    use livekit::webrtc::video_frame::{I420Buffer, VideoFrame, VideoRotation};
    use livekit::webrtc::video_source::{
        RtcVideoSource, VideoResolution, native::NativeVideoSource,
    };
    use livekit::webrtc::video_stream::native::NativeVideoStream;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let creds = Credentials::generate();
    let room_name = format!("screen-{}", uuid::Uuid::new_v4());
    let dir = std::env::temp_dir().join(&room_name);
    let sfu = livekit_bundle::spawn_livekit(Advertise::Local, &creds, &dir)
        .await
        .unwrap();
    let url = format!("ws://127.0.0.1:{}", livekit_bundle::ports().ws);
    let token = |identity: &str| {
        AccessToken::with_api_key(&creds.key, &creds.secret)
            .with_identity(identity)
            .with_grants(VideoGrants {
                room_join: true,
                room: room_name.clone(),
                can_publish: true,
                can_subscribe: true,
                ..Default::default()
            })
            .to_jwt()
            .unwrap()
    };
    let encrypted = || room_options(Some("0123456789abcdef0123456789abcdef"));
    let (video, mut ve) = Room::connect(&url, &token("alice#video"), encrypted())
        .await
        .unwrap();
    let (audio, mut ae) = Room::connect(&url, &token("alice"), encrypted())
        .await
        .unwrap();
    let mut options = encrypted();
    options.auto_subscribe = false;
    let (viewer, mut events) = Room::connect(&url, &token("viewer"), options)
        .await
        .unwrap();
    let counts = Arc::new([AtomicUsize::new(0), AtomicUsize::new(0)]);
    let seen = counts.clone();
    let decoder = tokio::spawn(async move {
        let watched = std::collections::HashSet::from(["alice".to_string()]);
        let mut readers = tokio::task::JoinSet::new();
        while let Some(event) = events.recv().await {
            let seen = seen.clone();
            match event {
                RoomEvent::TrackPublished {
                    publication,
                    participant,
                    ..
                } => {
                    let selected = publication.source() == TrackSource::Screenshare
                        || voice_subscriptions::wanted(
                            publication.source(),
                            &publication.name(),
                            &participant.identity().0,
                            "viewer",
                            true,
                            &watched,
                        );
                    publication.set_subscribed(selected);
                }
                RoomEvent::TrackSubscribed {
                    track: RemoteTrack::Video(v),
                    ..
                } => {
                    readers.spawn(async move {
                        let mut frames = NativeVideoStream::new(v.rtc_track());
                        while frames.next().await.is_some() {
                            seen[0].fetch_add(1, Ordering::Relaxed);
                        }
                    });
                }
                RoomEvent::TrackSubscribed {
                    track: RemoteTrack::Audio(a),
                    ..
                } => {
                    readers.spawn(async move {
                        let mut frames = NativeAudioStream::new(
                            a.rtc_track(),
                            SAMPLE_RATE as i32,
                            CHANNELS as i32,
                        );
                        while let Some(frame) = frames.next().await {
                            if frame.data.iter().any(|v| v.unsigned_abs() > 100) {
                                seen[1].fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    });
                }
                _ => {}
            }
        }
    });
    let screen = NativeVideoSource::new(
        VideoResolution {
            width: 640,
            height: 360,
        },
        true,
    );
    let vt = LocalVideoTrack::create_video_track("screen", RtcVideoSource::Native(screen.clone()));
    let sound = NativeAudioSource::new(AudioSourceOptions::default(), SAMPLE_RATE, CHANNELS, 1000);
    let at =
        LocalAudioTrack::create_audio_track("screen-audio", RtcAudioSource::Native(sound.clone()));
    video
        .local_participant()
        .publish_track(
            LocalTrack::Video(vt.clone()),
            TrackPublishOptions {
                source: TrackSource::Screenshare,
                simulcast: false,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    audio
        .local_participant()
        .publish_track(
            LocalTrack::Audio(at.clone()),
            TrackPublishOptions {
                source: TrackSource::ScreenshareAudio,
                dtx: false,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let tone = spawn_tone(sound, 0.0, 0.2, None);
    let pump = tokio::spawn(async move {
        for i in 0..3600 {
            let mut buffer = I420Buffer::new(640, 360);
            let (y, u, v) = buffer.data_mut();
            y.fill(16 + (i % 200) as u8);
            u.fill(128);
            v.fill(128);
            screen.capture_frame(&VideoFrame {
                rotation: VideoRotation::VideoRotation0,
                timestamp_us: 0,
                frame_metadata: None,
                buffer,
            });
            tokio::time::sleep(Duration::from_millis(33)).await;
        }
    });
    for scenario in [
        None,
        Some(SimulateScenario::SignalReconnect),
        Some(SimulateScenario::FullReconnect),
    ] {
        if let Some(scenario) = scenario {
            for (publisher, queue) in [(&video, &mut ve), (&audio, &mut ae)] {
                publisher.simulate_scenario(scenario).await.unwrap();
                wait_for(queue, "publisher", |e| matches!(e, RoomEvent::Reconnected)).await;
            }
        }
        let before = counts.each_ref().map(|n| n.load(Ordering::Relaxed));
        tokio::time::timeout(Duration::from_secs(20), async {
            while counts
                .iter()
                .zip(before)
                .any(|(n, old)| n.load(Ordering::Relaxed) < old + 20)
            {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("media stalled after {scenario:?}: {before:?} -> {counts:?}"));
        assert_eq!(viewer.remote_participants().len(), 2);
        for (publisher, sid) in [(&video, vt.sid()), (&audio, at.sid())] {
            let pubs = publisher.local_participant().track_publications();
            assert_eq!(pubs.len(), 1);
            assert_eq!(
                pubs[&sid].encryption_type(),
                livekit::e2ee::EncryptionType::Gcm
            );
        }
    }
    video
        .local_participant()
        .unpublish_track(&vt.sid())
        .await
        .unwrap();
    audio
        .local_participant()
        .unpublish_track(&at.sid())
        .await
        .unwrap();
    pump.abort();
    tone.stop().await;
    decoder.abort();
    viewer.close().await.unwrap();
    video.close().await.unwrap();
    audio.close().await.unwrap();
    drop(sfu);
    for attempt in 0..20 {
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => break,
            Err(e) if attempt == 19 => panic!("SFU cleanup failed: {e}"),
            Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
        }
    }
}
