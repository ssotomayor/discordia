use super::*;
use super::{Action, Event};
use crate::nostr::nip02::Contact;
use crate::render_check::Checked;
use dioxus::prelude::*;
use futures_util::StreamExt;
use libwebrtc::{
    audio_frame::AudioFrame,
    audio_source::{AudioSourceOptions, native::NativeAudioSource},
    audio_stream::native::NativeAudioStream,
    peer_connection_factory::native::PeerConnectionFactoryExt,
};

fn harness(
    test: impl FnOnce(&mut Actor, &mut tokio::sync::mpsc::UnboundedReceiver<(String, CallSignal)>),
) {
    let mut dom = VirtualDom::new(|| rsx! {});
    dom.rebuild_checked();
    dom.in_scope(ScopeId::ROOT, || {
        let mut initial = AppState::empty();
        initial.contacts.contacts.push(Contact {
            pubkey: "22".repeat(32),
            relay: None,
            petname: None,
        });
        let state = Signal::new(initial);
        let (outgoing, mut output) = unbounded_channel();
        let (tx, _rx) = unbounded_channel();
        let mut actor = Actor {
            our_key: "11".repeat(32),
            device: Uuid::new_v4(),
            state,
            outgoing,
            records: unbounded_channel().0,
            tx,
            handoff: Default::default(),
            session: None,
            finished: HashMap::new(),
        };
        test(&mut actor, &mut output);
    });
}

fn expire(actor: &mut Actor) {
    let session = actor.session.as_mut().unwrap();
    session.stage = match session.stage {
        Stage::Incoming { .. } => Stage::Incoming {
            deadline: Instant::now(),
        },
        Stage::Ringing { .. } => Stage::Ringing {
            deadline: Instant::now(),
        },
        Stage::Switching { handoff, .. } => Stage::Switching {
            deadline: Instant::now(),
            handoff,
        },
        Stage::Connecting { step, .. } => Stage::Connecting {
            deadline: Instant::now(),
            step,
        },
        Stage::Connected | Stage::Reconnecting { .. } => Stage::Reconnecting {
            deadline: Instant::now(),
        },
    };
}

fn incoming(id: Uuid, device: Uuid, body: Body) -> Incoming {
    Incoming {
        author: "22".repeat(32),
        signal: CallSignal {
            version: 1,
            call_id: id,
            device,
            target: None,
            sent_at: chrono::Utc::now().timestamp(),
            body,
        },
    }
}

#[test]
fn only_a_valid_new_call_or_incoming_accept_can_acquire_the_microphone_service() {
    harness(|actor, _| {
        let start = Action::Start("22".repeat(32));
        assert!(actor.needs_voice_start(&start));
        assert!(!actor.needs_voice_start(&Action::Start(actor.our_key.clone())));
        assert!(!actor.needs_voice_start(&Action::Start("invalid".into())));
        assert!(!actor.needs_voice_start(&Action::Accept));
        assert!(!actor.needs_voice_start(&Action::End));
        actor.action(Action::Start("22".repeat(32)));
        assert!(!actor.needs_voice_start(&start));
        assert!(!actor.needs_voice_start(&Action::Accept));
        actor.action(Action::End);
        actor.incoming(incoming(Uuid::new_v4(), Uuid::new_v4(), Body::Invite));
        assert!(actor.needs_voice_start(&Action::Accept));
        assert!(!actor.needs_voice_start(&start));
        actor
            .state
            .write()
            .voice
            .force_phase(VoicePhase::Connecting);
        assert!(!actor.needs_voice_start(&Action::Accept));
    });
}

#[test]
fn incoming_uses_learned_sender_clock_without_accepting_expired_calls() {
    for offset in [-94, 94] {
        harness(|actor, _| {
            let mut event = incoming(Uuid::new_v4(), Uuid::new_v4(), Body::Invite);
            actor.state.write().note_clock_offset(&event.author, offset);
            event.signal.sent_at += offset;
            actor.incoming(event);
            assert_eq!(
                actor.session.as_ref().unwrap().stage.phase(),
                Phase::Incoming
            );
        });
        harness(|actor, _| {
            let mut event = incoming(Uuid::new_v4(), Uuid::new_v4(), Body::Invite);
            actor.state.write().note_clock_offset(&event.author, offset);
            event.signal.sent_at += offset - crate::nostr::calls::TTL - 5;
            actor.incoming(event);
            assert!(actor.session.is_none());
        });
    }
}

#[test]
fn server_navigation_preserves_calls_but_guild_voice_is_exclusive() {
    harness(|actor, _| {
        actor.incoming(incoming(Uuid::new_v4(), Uuid::new_v4(), Body::Invite));
        let call_id = actor.session.as_ref().unwrap().id;
        for status in [
            crate::state::ConnectionStatus::Connecting,
            crate::state::ConnectionStatus::Ready,
        ] {
            actor.state.write().status = status;
            actor.tick();
            assert_eq!(actor.session.as_ref().unwrap().id, call_id);
        }
        actor.state.write().clear_server_session();
        actor.tick();
        assert_eq!(actor.session.as_ref().unwrap().id, call_id);
        actor.action(Action::Accept);
        actor
            .state
            .write()
            .voice
            .force_phase(VoicePhase::Connecting);
        actor.tick();
        assert!(actor.session.is_none());
        assert!(actor.state.peek().dm_call.is_none());
    });
}

#[test]
fn incoming_requires_consent_and_duplicate_invites_do_not_extend_deadline() {
    harness(|actor, output| {
        let id = Uuid::new_v4();
        let device = Uuid::new_v4();
        actor.incoming(incoming(id, device, Body::Invite));
        assert_eq!(
            actor.session.as_ref().unwrap().stage.phase(),
            Phase::Incoming
        );
        assert!(actor.session.as_ref().unwrap().media.is_none());
        assert!(output.try_recv().is_err());
        let deadline = actor.session.as_ref().unwrap().stage.deadline();
        actor.incoming(incoming(id, device, Body::Invite));
        assert_eq!(actor.session.as_ref().unwrap().stage.deadline(), deadline);
        actor.action(Action::Accept);
        assert_eq!(output.try_recv().unwrap().1.body, Body::Accept);
        assert!(actor.session.as_ref().unwrap().media.is_none());
    });
}

#[test]
fn hangup_before_invite_and_replayed_invites_cannot_ring_again() {
    harness(|actor, _| {
        let id = Uuid::new_v4();
        let device = Uuid::new_v4();
        actor.incoming(incoming(
            id,
            device,
            Body::End {
                reason: EndReason::Hangup,
            },
        ));
        actor.incoming(incoming(id, device, Body::Invite));
        assert!(actor.session.is_none());
        let id = Uuid::new_v4();
        actor.incoming(incoming(id, device, Body::Invite));
        actor.action(Action::End);
        actor.incoming(incoming(id, device, Body::Invite));
        assert!(actor.session.is_none());
    });
}

#[test]
fn strangers_and_wrong_devices_cannot_take_over_or_end_a_call() {
    harness(|actor, _| {
        let id = Uuid::new_v4();
        let device = Uuid::new_v4();
        let mut stranger = incoming(id, device, Body::Invite);
        stranger.author = "33".repeat(32);
        actor.incoming(stranger);
        assert!(actor.session.is_none());
        actor.incoming(incoming(id, device, Body::Invite));
        actor.incoming(incoming(
            id,
            Uuid::new_v4(),
            Body::End {
                reason: EndReason::Hangup,
            },
        ));
        assert!(actor.session.is_some());
        actor.incoming(incoming(
            id,
            device,
            Body::End {
                reason: EndReason::Hangup,
            },
        ));
        assert!(actor.session.is_none());
    });
}

#[test]
fn cancellation_and_decline_dismiss_both_peers_and_replayed_invites() {
    harness(|actor, output| {
        actor.action(Action::Start("22".repeat(32)));
        let invite = output.try_recv().unwrap().1;
        actor.action(Action::End);
        let cancel = output.try_recv().unwrap().1;
        assert_eq!(invite.call_id, cancel.call_id);
        assert_eq!(invite.device, cancel.device);
        assert_eq!(cancel.target, None);
        assert!(matches!(
            cancel.body,
            Body::End {
                reason: EndReason::Hangup
            }
        ));
        assert!(actor.state.peek().dm_call.is_none());
        let mut initial = AppState::empty();
        initial.contacts.contacts.push(Contact {
            pubkey: actor.our_key.clone(),
            relay: None,
            petname: None,
        });
        let (outgoing, mut recipient_output) = unbounded_channel();
        let mut recipient = Actor {
            our_key: "22".repeat(32),
            device: Uuid::new_v4(),
            state: Signal::new(initial),
            outgoing,
            records: unbounded_channel().0,
            tx: actor.tx.clone(),
            handoff: Default::default(),
            session: None,
            finished: HashMap::new(),
        };
        recipient.incoming(Incoming {
            author: actor.our_key.clone(),
            signal: invite.clone(),
        });
        assert_eq!(
            recipient.state.peek().dm_call.as_ref().unwrap().phase,
            Phase::Incoming
        );
        recipient.incoming(Incoming {
            author: actor.our_key.clone(),
            signal: cancel,
        });
        assert!(recipient.state.peek().dm_call.is_none());
        recipient.incoming(Incoming {
            author: actor.our_key.clone(),
            signal: invite,
        });
        assert!(recipient.session.is_none());
        actor.action(Action::Start("22".repeat(32)));
        let invite = output.try_recv().unwrap().1;
        recipient.incoming(Incoming {
            author: actor.our_key.clone(),
            signal: invite,
        });
        recipient.action(Action::End);
        let decline = recipient_output.try_recv().unwrap().1;
        assert_eq!(decline.target, Some(actor.device));
        assert!(matches!(
            decline.body,
            Body::End {
                reason: EndReason::Declined
            }
        ));
        actor.incoming(Incoming {
            author: recipient.our_key.clone(),
            signal: decline,
        });
        assert!(actor.state.peek().dm_call.is_none());
        assert!(recipient.state.peek().dm_call.is_none());
    });
    harness(|actor, _| {
        let id = Uuid::new_v4();
        let device = Uuid::new_v4();
        actor.incoming(incoming(id, device, Body::Invite));
        actor.incoming(incoming(
            id,
            device,
            Body::End {
                reason: EndReason::Hangup,
            },
        ));
        assert!(actor.state.peek().dm_call.is_none());
        actor.incoming(incoming(id, device, Body::Invite));
        assert!(actor.session.is_none());
    });
}

#[test]
fn cancellation_of_another_call_is_remembered_while_busy() {
    harness(|actor, _| {
        let current = Uuid::new_v4();
        let cancelled = Uuid::new_v4();
        let device = Uuid::new_v4();
        actor.incoming(incoming(current, device, Body::Invite));
        actor.incoming(incoming(
            cancelled,
            device,
            Body::End {
                reason: EndReason::Hangup,
            },
        ));
        assert_eq!(actor.session.as_ref().unwrap().id, current);
        actor.action(Action::End);
        actor.incoming(incoming(cancelled, device, Body::Invite));
        assert!(actor.state.peek().dm_call.is_none());
    });
}

#[test]
fn incoming_call_rings_while_in_guild_but_starting_outgoing_is_still_blocked() {
    harness(|actor, output| {
        actor.state.write().voice.force_phase(VoicePhase::Connected);
        actor.action(Action::Start("22".repeat(32)));
        assert!(actor.session.is_none());
        let id = Uuid::new_v4();
        actor.incoming(incoming(id, Uuid::new_v4(), Body::Invite));
        actor.tick();
        assert_eq!(
            actor.session.as_ref().unwrap().stage.phase(),
            Phase::Incoming
        );
        assert_eq!(actor.state.peek().voice.phase(), VoicePhase::Connected);
        assert!(output.try_recv().is_err());
        actor.action(Action::End);
        assert_eq!(actor.state.peek().voice.phase(), VoicePhase::Connected);
        assert_eq!(
            output.try_recv().unwrap().1.body,
            Body::End {
                reason: EndReason::Declined
            }
        );
        actor.state.write().voice.force_phase(VoicePhase::Idle);
        actor.action(Action::Start("22".repeat(32)));
        expire(actor);
        actor.tick();
        assert!(actor.session.is_none());
        assert!(actor.state.peek().dm_call.is_none());
    });
}

#[test]
fn accepting_waits_for_handoff_and_duplicate_accept_does_not_restart_it() {
    harness(|actor, output| {
        actor.state.write().voice.force_phase(VoicePhase::Connected);
        let id = Uuid::new_v4();
        actor.incoming(incoming(id, Uuid::new_v4(), Body::Invite));
        assert!(!actor.press_accept());
        let switching = actor.session.as_ref().unwrap().stage;
        assert!(switching.job().is_some());
        assert!(!actor.press_accept());
        assert_eq!(actor.session.as_ref().unwrap().stage, switching);
        actor.tick();
        assert_eq!(
            actor.session.as_ref().unwrap().stage.phase(),
            Phase::Switching
        );
        assert!(actor.session.as_ref().unwrap().media.is_none());
        assert!(output.try_recv().is_err());
        actor.state.write().end_voice_locally();
        assert!(actor.complete_handoff(id, Ok(())));
        actor.action(Action::Accept);
        assert_eq!(
            actor.session.as_ref().unwrap().stage.phase(),
            Phase::Connecting
        );
        assert_eq!(output.try_recv().unwrap().1.body, Body::Accept);
    });
}

#[test]
fn cancelled_replaced_failed_or_expired_handoffs_cannot_accept() {
    harness(|actor, output| {
        actor.state.write().voice.force_phase(VoicePhase::Connected);
        let id = Uuid::new_v4();
        let device = Uuid::new_v4();
        actor.incoming(incoming(id, device, Body::Invite));
        actor.press_accept();
        actor.incoming(incoming(
            id,
            device,
            Body::End {
                reason: EndReason::Hangup,
            },
        ));
        assert!(!actor.complete_handoff(id, Ok(())));
        let next = Uuid::new_v4();
        actor.incoming(incoming(next, device, Body::Invite));
        actor.press_accept();
        assert!(!actor.complete_handoff(id, Ok(())));
        assert_eq!(actor.session.as_ref().unwrap().id, next);
        assert!(output.try_recv().is_err());
        assert!(!actor.complete_handoff(next, Err("media stop failed".into())));
        assert_eq!(
            output.try_recv().unwrap().1.body,
            Body::End {
                reason: EndReason::Failed
            }
        );
        let expired = Uuid::new_v4();
        actor.incoming(incoming(expired, device, Body::Invite));
        actor.press_accept();
        expire(actor);
        assert!(!actor.complete_handoff(expired, Ok(())));
        assert_eq!(
            output.try_recv().unwrap().1.body,
            Body::End {
                reason: EndReason::Timeout
            }
        );
    });
}

#[test]
fn handoff_completion_refuses_a_still_active_guild_call() {
    harness(|actor, output| {
        actor.state.write().voice.force_phase(VoicePhase::Connected);
        let id = Uuid::new_v4();
        actor.incoming(incoming(id, Uuid::new_v4(), Body::Invite));
        actor.press_accept();
        assert!(!actor.complete_handoff(id, Ok(())));
        assert_eq!(
            output.try_recv().unwrap().1.body,
            Body::End {
                reason: EndReason::Failed
            }
        );
        assert_eq!(actor.state.peek().voice.phase(), VoicePhase::Connected);
    });
}

#[test]
fn answering_on_another_device_dismisses_the_other_incoming_panel() {
    harness(|actor, _| {
        let id = Uuid::new_v4();
        let device = Uuid::new_v4();
        actor.incoming(incoming(id, device, Body::Invite));
        let mut offer = incoming(
            id,
            device,
            Body::Offer {
                sdp: "v=0\r\nm=audio 9 RTP/SAVPF 111\r\na=fingerprint:sha-256 00\r\n".into(),
            },
        );
        offer.signal.target = Some(Uuid::new_v4());
        actor.incoming(offer);
        assert!(actor.session.is_none());
    });
}

struct TestPeer(PeerConnection);
impl Drop for TestPeer {
    fn drop(&mut self) {
        self.0.close();
    }
}

#[test]
fn simultaneous_calls_have_a_deterministic_winner() {
    harness(|actor, output| {
        actor.our_key = "33".repeat(32);
        actor.action(Action::Start("22".repeat(32)));
        let old_id = actor.session.as_ref().unwrap().id;
        let winning_id = Uuid::new_v4();
        actor.incoming(incoming(winning_id, Uuid::new_v4(), Body::Invite));
        assert_eq!(actor.session.as_ref().unwrap().id, winning_id);
        assert_eq!(
            actor.session.as_ref().unwrap().stage.phase(),
            Phase::Incoming
        );
        let messages: Vec<_> = std::iter::from_fn(|| output.try_recv().ok()).collect();
        assert!(
            messages.iter().any(|(_, message)| message.call_id == old_id
                && matches!(message.body, Body::End { .. }))
        );
    });
    harness(|actor, output| {
        actor.action(Action::Start("22".repeat(32)));
        let winning_id = actor.session.as_ref().unwrap().id;
        actor.incoming(incoming(Uuid::new_v4(), Uuid::new_v4(), Body::Invite));
        assert_eq!(actor.session.as_ref().unwrap().id, winning_id);
        assert_eq!(
            actor.session.as_ref().unwrap().stage.phase(),
            Phase::Ringing
        );
        assert_eq!(output.try_recv().unwrap().1.body, Body::Invite);
        assert_eq!(
            output.try_recv().unwrap().1.body,
            Body::End {
                reason: EndReason::Busy
            }
        );
    });
}

#[test]
fn turn_configuration_is_bounded_and_relay_only_requires_turn() {
    assert!(parse_ice_configuration("[]", true).is_err());
    assert!(parse_ice_configuration(r#"[{"urls":["https://example.org"]}]"#, false).is_err());
    assert!(parse_ice_configuration(r#"[{"urls":[]}]"#, false).is_err());
    let config = parse_ice_configuration(r#"[{"urls":["turns:turn.example.org:5349?transport=tcp"],"username":"alice","password":"secret"}]"#, true).unwrap();
    assert_eq!(config.ice_transport_type, IceTransportsType::Relay);
    assert_eq!(config.ice_servers[0].username, "alice");
    assert_eq!(config.ice_servers[0].password, "secret");
}

#[test]
fn repeated_terminal_signals_do_not_grow_memory_without_bound() {
    harness(|actor, _| {
        for _ in 0..300 {
            actor.incoming(incoming(
                Uuid::new_v4(),
                Uuid::new_v4(),
                Body::End {
                    reason: EndReason::Hangup,
                },
            ));
        }
        assert_eq!(actor.finished.len(), 256);
    });
}

#[tokio::test(flavor = "multi_thread")]
async fn native_peer_connections_deliver_encoded_audio_without_a_voice_server() {
    let mut config = RtcConfiguration::default();
    config.continual_gathering_policy = ContinualGatheringPolicy::GatherOnce;
    assert_native_peer_audio(config.clone(), config).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn unresponsive_stun_does_not_prevent_a_reachable_direct_call() {
    let socket = tokio::net::UdpSocket::bind(std::net::SocketAddr::new(
        local_ip_address::local_ip().unwrap(),
        0,
    ))
    .await
    .unwrap();
    let address = socket.local_addr().unwrap();
    let (seen, received) = tokio::sync::oneshot::channel();
    let sink = tokio::spawn(async move {
        let mut seen = Some(seen);
        let mut packet = [0; 2048];
        while socket.recv_from(&mut packet).await.is_ok() {
            if let Some(seen) = seen.take() {
                let _ = seen.send(());
            }
        }
    });
    let caller =
        parse_ice_configuration(&format!(r#"[{{"urls":["stun:{address}"]}}]"#), false).unwrap();
    let callee = parse_ice_configuration("[]", false).unwrap();
    assert_native_peer_audio(caller, callee).await;
    tokio::time::timeout(Duration::from_secs(1), received)
        .await
        .unwrap()
        .unwrap();
    sink.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn discovery_without_candidates_does_not_send_an_empty_description() {
    let factory = PeerConnectionFactory::default();
    let mut config = RtcConfiguration::default();
    config.ice_transport_type = IceTransportsType::Relay;
    let peer = TestPeer(factory.create_peer_connection(config).unwrap());
    let source = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 1, 100);
    peer.0
        .add_track(
            factory.create_audio_track("test", source).into(),
            &["voice"],
        )
        .unwrap();
    let result = tokio::time::timeout(Duration::from_secs(12), local_description(&peer.0, None))
        .await
        .unwrap();
    assert_eq!(
        result.unwrap_err(),
        "No network route was found for the voice call. Try another network."
    );
}

async fn assert_native_peer_audio(caller: RtcConfiguration, callee: RtcConfiguration) {
    let factory = PeerConnectionFactory::default();
    let alice = TestPeer(factory.create_peer_connection(caller).unwrap());
    let bob = TestPeer(factory.create_peer_connection(callee).unwrap());
    let source = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 1, 100);
    let alice_track = factory.create_audio_track("alice", source.clone());
    alice.0.add_track(alice_track.into(), &["voice"]).unwrap();
    let bob_source = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 1, 100);
    bob.0
        .add_track(
            factory.create_audio_track("bob", bob_source.clone()).into(),
            &["voice"],
        )
        .unwrap();
    let (tx, mut rx) = unbounded_channel();
    bob.0.on_track(Some(Box::new(move |event| {
        if let MediaStreamTrack::Audio(track) = event.track {
            tx.send(track).unwrap();
        }
    })));
    let (alice_tx, mut alice_rx) = unbounded_channel();
    alice.0.on_track(Some(Box::new(move |event| {
        if let MediaStreamTrack::Audio(track) = event.track {
            alice_tx.send(track).unwrap();
        }
    })));
    tokio::time::timeout(Duration::from_secs(15), async {
        let (_, offer) = local_description(&alice.0, None).await.unwrap();
        let (_, answer) = local_description(&bob.0, Some(offer)).await.unwrap();
        apply_description(&alice.0, &answer, SdpType::Answer)
            .await
            .unwrap();
        let remote = rx.recv().await.unwrap();
        let mut stream = NativeAudioStream::new(remote, 48_000, 1);
        let mut alice_stream = NativeAudioStream::new(alice_rx.recv().await.unwrap(), 48_000, 1);
        let mut samples = [0i16; 480];
        let mut phase = 0f32;
        let mut audible = false;
        let mut alice_audible = false;
        let mut decoded_levels = Vec::new();
        let mut alice_levels = Vec::new();
        for _ in 0..300 {
            for sample in &mut samples {
                *sample = (phase.sin() * 6_000.0) as i16;
                phase += std::f32::consts::TAU * 440.0 / 48_000.0;
            }
            source
                .capture_frame(&AudioFrame {
                    data: std::borrow::Cow::Borrowed(&samples),
                    sample_rate: 48_000,
                    num_channels: 1,
                    samples_per_channel: 480,
                })
                .await
                .unwrap();
            bob_source
                .capture_frame(&AudioFrame {
                    data: std::borrow::Cow::Borrowed(&samples),
                    sample_rate: 48_000,
                    num_channels: 1,
                    samples_per_channel: 480,
                })
                .await
                .unwrap();
            if let Ok(Some(frame)) =
                tokio::time::timeout(Duration::from_millis(10), stream.next()).await
                && frame.data.iter().any(|value| value.saturating_abs() > 500)
            {
                audible = true;
                decoded_levels.push(
                    frame
                        .data
                        .iter()
                        .map(|sample| (*sample as f64).powi(2))
                        .sum::<f64>()
                        / frame.data.len() as f64,
                );
            }
            if let Ok(Some(frame)) =
                tokio::time::timeout(Duration::from_millis(10), alice_stream.next()).await
                && frame.data.iter().any(|value| value.saturating_abs() > 500)
            {
                alice_audible = true;
                alice_levels.push(
                    frame
                        .data
                        .iter()
                        .map(|sample| (*sample as f64).powi(2))
                        .sum::<f64>()
                        / frame.data.len() as f64,
                );
            }
            if decoded_levels.len() >= 30 && alice_levels.len() >= 30 {
                break;
            }
        }
        assert!(
            audible,
            "The remote peer must decode actual audible Opus frames"
        );
        assert!(alice_audible, "The caller must also decode audible frames");
        for levels in [decoded_levels, alice_levels] {
            assert!(
                levels.len() >= 30,
                "Not enough decoded frames to measure settled volume"
            );
            let settled = &levels[levels.len() - 20..];
            let decoded_rms = (settled.iter().sum::<f64>() / settled.len() as f64).sqrt();
            let expected_rms = 6000.0 / 2.0_f64.sqrt();
            let difference_db = 20.0 * (decoded_rms / expected_rms).log10();
            eprintln!("DM decoded microphone level: {difference_db:.2} dB relative to input");
            assert!(
                difference_db.abs() < 2.0,
                "DM transport changed microphone volume by {difference_db:.2} dB"
            );
        }
        assert_eq!(alice.0.connection_state(), PeerConnectionState::Connected);
        assert_eq!(bob.0.connection_state(), PeerConnectionState::Connected);
        bob.0.on_track(None);
        alice.0.on_track(None);
    })
    .await
    .unwrap();
}

#[test]
fn unanswered_outgoing_call_emits_one_durable_missed_outcome() {
    use crate::nostr::call_history::Outcome;
    harness(|actor, signals| {
        let (records, mut output) = unbounded_channel();
        actor.records = records;
        actor.action(Action::Start("22".repeat(32)));
        let started = output.try_recv().unwrap();
        assert_eq!(started.outcome, Outcome::Started);
        assert_eq!(signals.try_recv().unwrap().1.sent_at, started.started_at);
        expire(actor);
        actor.tick();
        let missed = output.try_recv().unwrap();
        assert_eq!(missed.outcome, Outcome::Missed);
        assert_eq!(started.id(), missed.id());
        actor.tick();
        assert!(output.try_recv().is_err());
    });
}

#[test]
fn rejecting_or_accepting_an_incoming_call_is_never_published_as_missed() {
    use crate::nostr::call_history::Outcome;
    for accept in [false, true] {
        harness(|actor, _| {
            let (records, mut output) = unbounded_channel();
            actor.records = records;
            actor.incoming(incoming(Uuid::new_v4(), Uuid::new_v4(), Body::Invite));
            assert!(output.try_recv().is_err());
            actor.action(if accept { Action::Accept } else { Action::End });
            assert_eq!(
                output.try_recv().unwrap().outcome,
                if accept {
                    Outcome::Answered
                } else {
                    Outcome::Declined
                }
            );
            if accept {
                expire(actor);
                actor.tick();
                assert!(actor.session.is_none());
            }
            assert!(output.try_recv().is_err());
        });
    }
}

#[test]
fn failed_signaling_ends_with_a_failure_record_instead_of_a_missed_call() {
    use crate::nostr::call_history::Outcome;
    harness(|actor, _| {
        let (records, mut output) = unbounded_channel();
        actor.records = records;
        actor.action(Action::Start("22".repeat(32)));
        assert_eq!(output.try_recv().unwrap().outcome, Outcome::Started);
        actor.handle(Event::Unpublished);
        assert_eq!(output.try_recv().unwrap().outcome, Outcome::Failed);
        assert!(output.try_recv().is_err());
    });
}

#[test]
fn unanswered_incoming_call_keeps_the_existing_voice_channel() {
    harness(|actor, output| {
        actor.state.write().voice.force_phase(VoicePhase::Connected);
        actor.incoming(incoming(Uuid::new_v4(), Uuid::new_v4(), Body::Invite));
        expire(actor);
        actor.tick();
        assert!(actor.session.is_none());
        assert_eq!(actor.state.peek().voice.phase(), VoicePhase::Connected);
        assert_eq!(
            output.try_recv().unwrap().1.body,
            Body::End {
                reason: EndReason::Timeout
            }
        );
    });
}

#[test]
fn ending_private_call_during_handoff_does_not_rejoin_or_accept_it_later() {
    harness(|actor, output| {
        actor.state.write().voice.force_phase(VoicePhase::Connected);
        let id = Uuid::new_v4();
        actor.incoming(incoming(id, Uuid::new_v4(), Body::Invite));
        assert!(!actor.press_accept());
        assert_eq!(
            actor.session.as_ref().unwrap().stage.phase(),
            Phase::Switching
        );
        actor.state.write().end_voice_locally();
        actor.action(Action::End);
        assert!(actor.session.is_none());
        assert_eq!(actor.state.peek().voice.phase(), VoicePhase::Idle);
        assert_eq!(
            output.try_recv().unwrap().1.body,
            Body::End {
                reason: EndReason::Hangup
            }
        );
        assert!(!actor.complete_handoff(id, Ok(())));
        assert!(output.try_recv().is_err());
    });
}
