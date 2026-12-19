//! `SCREEN_JS`'s `inboundHealth`, `healthNotice` and `playbackStalled`. A JS `null`
//! counter is `None` (zero in a comparison), an `undefined` one `NaN`.

use super::policy::SenderStatus;

/// One inbound-rtp reading, with what the surface presented (`playbackSample`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sample {
    pub id: String,
    pub timestamp: f64,
    pub frame_width: f64,
    pub frame_height: f64,
    pub frames_per_second: f64,
    pub packets_received: f64,
    pub packets_lost: f64,
    pub frames_decoded: f64,
    pub frames_dropped: f64,
    pub total_decode_time: f64,
    pub freeze_count: f64,
    pub total_freezes_duration: f64,
    pub playback_id: Option<String>,
    pub render_frames: f64,
    pub render_dropped: f64,
}

impl Default for Sample {
    fn default() -> Self {
        Self {
            id: String::new(),
            timestamp: f64::NAN,
            frame_width: f64::NAN,
            frame_height: f64::NAN,
            frames_per_second: f64::NAN,
            packets_received: f64::NAN,
            packets_lost: f64::NAN,
            frames_decoded: f64::NAN,
            frames_dropped: f64::NAN,
            total_decode_time: f64::NAN,
            freeze_count: f64::NAN,
            total_freezes_duration: f64::NAN,
            playback_id: None,
            render_frames: f64::NAN,
            render_dropped: f64::NAN,
        }
    }
}

/// One screen's observation (`healthReports`' value).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Health {
    pub started: u64,
    pub at: u64,
    pub sample: Sample,
    pub pending: &'static str,
    pub since: u64,
    pub shown: &'static str,
    pub stalled_since: Option<u64>,
    pub recover: bool,
}

/// `healthDelta`.
fn delta(current: f64, previous: f64) -> Option<f64> {
    (current.is_finite() && previous.is_finite() && current >= previous)
        .then_some(current - previous)
}

fn went_back(current: f64, previous: f64) -> bool {
    current.is_finite() && previous.is_finite() && current < previous
}

/// `healthState`: a new track, a counter reset or a gap in polling starts afresh.
pub(crate) fn health_state<'a>(
    slot: &'a mut Option<Health>,
    sample: &Sample,
    now: u64,
) -> &'a mut Health {
    let stale = match slot.as_ref() {
        None => true,
        Some(state) => {
            let old = &state.sample;
            now < state.at
                || now - state.at > 3000
                || sample.id != old.id
                || sample.playback_id != old.playback_id
                || went_back(sample.frames_decoded, old.frames_decoded)
                || went_back(sample.packets_received, old.packets_received)
                || went_back(sample.total_decode_time, old.total_decode_time)
                || went_back(sample.freeze_count, old.freeze_count)
                || went_back(sample.render_frames, old.render_frames)
                || went_back(sample.timestamp, old.timestamp)
        }
    };
    if stale {
        *slot = Some(Health {
            started: now,
            at: now,
            sample: sample.clone(),
            pending: "",
            since: now,
            shown: "",
            stalled_since: None,
            recover: false,
        });
    }
    slot.as_mut().expect("just filled")
}

/// `healthNotice`: a reason shows after four seconds of watching and three of holding.
pub(crate) fn health_notice(state: &mut Health, reason: &'static str, now: u64) -> &'static str {
    if state.pending != reason {
        state.pending = reason;
        state.since = now;
    }
    if now - state.started >= 4000 && now - state.since >= 3000 {
        state.shown = reason;
    }
    state.at = now;
    state.shown
}

/// `playbackStalled`: no frame for twelve seconds while packets arrive or the
/// sender says it is producing, or frames decoded and none presented.
pub(crate) fn playback_stalled(
    state: &mut Health,
    sample: &Sample,
    previous: &Sample,
    status: Option<&SenderStatus>,
    now: u64,
) -> bool {
    let frames = delta(sample.frames_decoded, previous.frames_decoded);
    let packets = delta(sample.packets_received, previous.packets_received);
    let rendered = delta(sample.render_frames, previous.render_frames);
    let dropped = delta(sample.render_dropped, previous.render_dropped);
    let presented = match (rendered, dropped) {
        (Some(r), Some(d)) => Some(r - d),
        _ => rendered,
    };
    let seconds = (sample.timestamp - previous.timestamp) / 1000.0;
    let expected = status.is_some_and(|s| s.primary_fps >= 5.0 && s.output_slow != Some(true));
    let stalled = seconds > 0.0
        && seconds <= 3.0
        && ((frames == Some(0.0) && (packets.unwrap_or(0.0) >= 100.0 || expected))
            || (frames.unwrap_or(0.0) >= 5.0 * seconds
                && presented == Some(0.0)
                && sample
                    .playback_id
                    .as_deref()
                    .is_some_and(|id| !id.is_empty())));
    if !stalled {
        state.stalled_since = None;
        state.recover = false;
        return false;
    }
    let since = *state.stalled_since.get_or_insert(now);
    state.recover = now - since >= 12_000;
    state.recover
}

/// `inboundHealth`: the reason a received screen looks bad, once it has held.
pub(crate) fn inbound_health(
    slot: &mut Option<Health>,
    sample: &Sample,
    status: Option<&SenderStatus>,
    now: u64,
) -> &'static str {
    let state = health_state(slot, sample, now);
    let previous = state.sample.clone();
    playback_stalled(state, sample, &previous, status, now);
    let seconds = (sample.timestamp - previous.timestamp) / 1000.0;
    if !(seconds > 0.0 && seconds <= 3.0) {
        state.sample = sample.clone();
        return health_notice(state, "", now);
    }
    let d = |a: f64, b: f64| delta(a, b);
    let packets = d(sample.packets_received, previous.packets_received);
    let lost = d(sample.packets_lost, previous.packets_lost);
    let frames = d(sample.frames_decoded, previous.frames_decoded);
    let dropped = d(sample.frames_dropped, previous.frames_dropped);
    let decode = d(sample.total_decode_time, previous.total_decode_time);
    let freezes = d(sample.freeze_count, previous.freeze_count);
    let frozen = d(
        sample.total_freezes_duration,
        previous.total_freezes_duration,
    );
    let rendered = d(sample.render_frames, previous.render_frames);
    let render_dropped = d(sample.render_dropped, previous.render_dropped);
    let n = |v: Option<f64>| v.unwrap_or(0.0);
    let render_drop_rate = match (rendered, render_dropped) {
        (Some(r), Some(dr)) if r > 0.0 => Some(dr / r),
        _ => None,
    };
    let loss = match (packets, lost) {
        (Some(p), Some(l)) if p + l > 0.0 => Some(l / (p + l)),
        _ => None,
    };
    let drop_rate = match (frames, dropped) {
        (Some(f), Some(dr)) if f + dr > 0.0 => Some(dr / (f + dr)),
        _ => None,
    };
    let same_layer = status.filter(|s| {
        sample.frame_height >= s.primary_height * 0.9 && sample.frame_width >= s.primary_width * 0.9
    });
    let low_fps = same_layer.is_some_and(|s| {
        s.primary_fps > 10.0
            && sample.frames_per_second.is_finite()
            && sample.frames_per_second < s.primary_fps * 0.75
    });
    let stalled = frames == Some(0.0) && n(packets) >= 100.0;
    let prolonged = n(frozen) / seconds > 0.15;
    let interrupted = n(freezes) > 0.0 || prolonged || stalled;
    // Some receivers count brief gaps but provide no duration.
    let unmeasured =
        n(freezes) > 0.0 && n(frozen) == 0.0 && n(rendered.or(frames)) < 24.0 * seconds;
    let struggling = interrupted || low_fps || n(drop_rate) >= 0.05;
    let is = |flag: Option<bool>| flag == Some(true);
    let decode_budget = {
        let layer_fps = same_layer
            .map(|s| s.primary_fps)
            .filter(|f| *f != 0.0 && !f.is_nan());
        let fps = layer_fps
            .or(Some(sample.frames_per_second).filter(|f| *f != 0.0 && !f.is_nan()))
            .unwrap_or(n(frames) / seconds);
        0.8 / fps.max(10.0)
    };
    let reason = if n(loss) >= 0.03 && struggling {
        "receiver-network"
    } else if status.is_some_and(|s| is(s.voice_limited)) {
        "sender-voice"
    } else if status.is_some_and(|s| is(s.bandwidth)) {
        "sender-network"
    } else if status.is_some_and(|s| is(s.capture_slow)) {
        "sender-capture"
    } else if status
        .is_some_and(|s| is(s.cpu) || (is(s.capture_limited) && s.capture_slow == Some(false)))
    {
        "sender-encoder"
    } else if status.is_some_and(|s| is(s.output_slow)) {
        "sender-output"
    } else if status.is_some_and(|s| is(s.cpu) || is(s.capture_limited)) {
        "sender-device"
    } else if (loss.is_some_and(|l| l < 0.01)
        && n(frames) > 0.0
        && decode.is_some()
        && (interrupted || n(drop_rate) >= 0.05 || (low_fps && n(frames) >= 5.0 * seconds))
        && n(decode) / n(frames) >= decode_budget)
        || (loss.is_some_and(|l| l < 0.01)
            && n(frames) >= 5.0 * seconds
            && n(render_drop_rate) >= 0.05)
    {
        "receiver-device"
    } else if low_fps
        && sample.frames_per_second <= 5.0
        && frames.is_some_and(|f| f <= 5.0 * seconds)
        && n(packets) >= 100.0
    {
        "receiver-output"
    } else if prolonged || stalled || unmeasured {
        "unstable"
    } else if status.is_some_and(|s| is(s.low_bitrate)) {
        "sender-bitrate"
    } else {
        ""
    };
    state.sample = sample.clone();
    health_notice(state, reason, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> SenderStatus {
        SenderStatus {
            sid: "screen".into(),
            width: 2560.0,
            height: 1440.0,
            primary_width: 2560.0,
            primary_height: 1440.0,
            capture_fps: 60.0,
            primary_fps: 60.0,
            bandwidth: Some(false),
            cpu: None,
            capture_limited: None,
            capture_slow: None,
            output_slow: None,
            low_bitrate: None,
            voice_limited: None,
            adaptive: Some(true),
        }
    }

    fn first() -> Sample {
        Sample {
            id: "inbound".into(),
            timestamp: 0.0,
            frame_width: 2560.0,
            frame_height: 1440.0,
            frames_per_second: 60.0,
            packets_received: 0.0,
            packets_lost: 0.0,
            frames_decoded: 0.0,
            frames_dropped: 0.0,
            total_decode_time: 0.0,
            freeze_count: 0.0,
            total_freezes_duration: 0.0,
            ..Sample::default()
        }
    }

    /// `healthSequence` in `test-stream-quality.mjs`: one reading per second, each
    /// adding a thousand packets, sixty frames and sixty milliseconds of decoding.
    struct Sequence {
        slot: Option<Health>,
        sample: Sample,
        status: Option<SenderStatus>,
    }

    impl Sequence {
        fn new(status: SenderStatus) -> Self {
            let mut slot = None;
            let sample = first();
            inbound_health(&mut slot, &sample, Some(&status), 0);
            Self {
                slot,
                sample,
                status: Some(status),
            }
        }

        fn tick(&mut self, change: impl FnOnce(&mut Sample)) -> &'static str {
            self.tick_with(change, true)
        }

        fn tick_with(&mut self, change: impl FnOnce(&mut Sample), report: bool) -> &'static str {
            let mut next = self.sample.clone();
            next.timestamp += 1000.0;
            next.packets_received += 1000.0;
            next.frames_decoded += 60.0;
            next.total_decode_time += 0.06;
            change(&mut next);
            self.sample = next;
            let status = if report { self.status.as_ref() } else { None };
            inbound_health(
                &mut self.slot,
                &self.sample,
                status,
                self.sample.timestamp as u64,
            )
        }
    }

    #[test]
    fn fifty_six_fps_jitter_and_an_isolated_loss_do_not_blame_the_network() {
        let mut seq = Sequence::new(full());
        for _ in 0..12 {
            assert_eq!(
                seq.tick(|s| {
                    s.frames_per_second = 56.0;
                    s.packets_lost = 1.0;
                }),
                ""
            );
        }
    }

    #[test]
    fn sustained_loss_with_interrupted_playback_warns_then_needs_stable_recovery() {
        let mut seq = Sequence::new(full());
        for i in 1..=3 {
            assert_eq!(
                seq.tick(|s| {
                    s.packets_lost = f64::from(i * 60);
                    s.frames_per_second = 30.0;
                }),
                ""
            );
        }
        assert_eq!(
            seq.tick(|s| {
                s.packets_lost = 240.0;
                s.frames_per_second = 30.0;
            }),
            "receiver-network"
        );
        for _ in 0..3 {
            assert_eq!(seq.tick(|s| s.frames_per_second = 60.0), "receiver-network");
        }
        assert_eq!(seq.tick(|s| s.frames_per_second = 60.0), "");
    }

    #[test]
    fn decoder_attribution_needs_cost_symptoms_and_measured_low_loss() {
        let mut seq = Sequence::new(full());
        let mut result = "";
        for i in 1..=5 {
            result = seq.tick(|s| {
                s.frames_per_second = 30.0;
                s.total_decode_time = f64::from(i) * 1.2;
            });
        }
        assert_eq!(result, "receiver-device");
        let mut unknown = Sequence::new(full());
        for i in 1..=5 {
            result = unknown.tick(|s| {
                s.frames_per_second = 30.0;
                s.total_decode_time = f64::from(i) * 1.2;
                s.packets_lost = f64::NAN;
            });
        }
        assert_eq!(
            result, "",
            "missing loss counters are not proof of a healthy network"
        );
    }

    #[test]
    fn simulcast_at_720p30_is_not_a_1440p60_playback_failure() {
        let mut seq = Sequence::new(full());
        for i in 1..=6 {
            assert_eq!(
                seq.tick(|s| {
                    s.frame_width = 1280.0;
                    s.frame_height = 720.0;
                    s.frames_per_second = 30.0;
                    s.total_decode_time = f64::from(i) * 1.5;
                }),
                ""
            );
        }
    }

    #[test]
    fn one_fps_with_incoming_data_warns_without_inventing_a_cause() {
        let mut seq = Sequence::new(full());
        let mut result = "";
        for i in 1..=6 {
            result = seq.tick(|s| {
                s.frames_decoded = f64::from(i);
                s.frames_per_second = 1.0;
                s.total_decode_time = f64::from(i) * 0.001;
            });
        }
        assert_eq!(result, "receiver-output");
    }

    #[test]
    fn display_drops_with_healthy_decoding_identify_the_receiving_device() {
        let mut seq = Sequence::new(full());
        let mut result = "";
        for i in 1..=6 {
            result = seq.tick(|s| {
                s.playback_id = Some("visible-video".into());
                s.render_frames = f64::from(i * 60);
                s.render_dropped = f64::from(i * 10);
            });
        }
        assert_eq!(result, "receiver-device");
        assert_eq!(
            seq.tick(|s| {
                s.playback_id = None;
                s.render_frames = f64::NAN;
                s.render_dropped = f64::NAN;
            }),
            ""
        );
    }

    #[test]
    fn low_bitrate_is_measurable_without_masking_playback_failures() {
        let low = SenderStatus {
            low_bitrate: Some(true),
            ..full()
        };
        let mut seq = Sequence::new(low.clone());
        let mut result = "";
        for i in 1..=6 {
            result = seq.tick(|s| {
                s.playback_id = Some("visible-video".into());
                s.render_frames = f64::from(i * 60);
                s.render_dropped = f64::from(i * 10);
            });
        }
        assert_eq!(result, "receiver-device");
        let mut healthy = Sequence::new(low);
        for _ in 1..=6 {
            result = healthy.tick(|_| {});
        }
        assert_eq!(result, "sender-bitrate");
    }

    #[test]
    fn brief_gaps_during_smooth_playback_do_not_raise_a_warning() {
        let mut seq = Sequence::new(full());
        for i in 1..=8 {
            let reason = seq.tick(|s| {
                s.frames_per_second = 36.0;
                s.frames_decoded = f64::from(i * 36);
                s.freeze_count = f64::from(i);
                s.total_freezes_duration = f64::from(i) * 0.08;
            });
            assert_eq!(reason, "");
        }
    }

    #[test]
    fn without_duration_use_presented_frames_then_decoded_frames() {
        let mut seq = Sequence::new(full());
        let mut result = "";
        for i in 1..=12 {
            result = seq.tick(|s| {
                s.freeze_count = f64::from(i);
                s.frames_decoded = f64::from(i * 36);
                if i > 5 {
                    s.render_frames = f64::from(i * 8);
                }
            });
            if i <= 5 {
                assert_eq!(result, "");
            }
        }
        assert_eq!(result, "unstable");
    }

    #[test]
    fn repeated_freezes_get_a_generic_warning_and_static_content_does_not() {
        let mut seq = Sequence::new(full());
        let mut result = "";
        for i in 1..=5 {
            result = seq.tick(|s| {
                s.freeze_count = f64::from(i);
                s.total_freezes_duration = f64::from(i) * 0.25;
            });
        }
        assert_eq!(result, "unstable");
        let mut still = Sequence::new(full());
        for i in 1..=6 {
            assert_eq!(
                still.tick(|s| {
                    s.frames_per_second = 1.0;
                    s.frames_decoded = f64::from(i);
                    s.packets_received = f64::from(i * 2);
                }),
                ""
            );
        }
    }

    #[test]
    fn fresh_sender_reports_name_the_limitation_and_expire_without_one() {
        let cases: [(SenderStatus, &str); 8] = [
            (
                SenderStatus {
                    bandwidth: Some(true),
                    ..full()
                },
                "sender-network",
            ),
            (
                SenderStatus {
                    cpu: Some(true),
                    ..full()
                },
                "sender-encoder",
            ),
            (
                SenderStatus {
                    capture_limited: Some(true),
                    ..full()
                },
                "sender-device",
            ),
            (
                SenderStatus {
                    capture_limited: Some(true),
                    capture_slow: Some(true),
                    ..full()
                },
                "sender-capture",
            ),
            (
                SenderStatus {
                    capture_limited: Some(true),
                    capture_slow: Some(false),
                    ..full()
                },
                "sender-encoder",
            ),
            (
                SenderStatus {
                    output_slow: Some(true),
                    ..full()
                },
                "sender-output",
            ),
            (
                SenderStatus {
                    low_bitrate: Some(true),
                    ..full()
                },
                "sender-bitrate",
            ),
            (
                SenderStatus {
                    low_bitrate: Some(true),
                    voice_limited: Some(true),
                    bandwidth: Some(true),
                    ..full()
                },
                "sender-voice",
            ),
        ];
        for (status, expected) in cases {
            let mut seq = Sequence::new(status);
            let mut result = "";
            for _ in 0..5 {
                result = seq.tick(|_| {});
            }
            assert_eq!(result, expected);
            for _ in 0..4 {
                result = seq.tick_with(|_| {}, false);
            }
            assert_eq!(
                result, "",
                "expired metadata cannot keep attributing a sender limitation"
            );
        }
    }

    #[test]
    fn replacement_reset_or_a_gap_cannot_inherit_a_warning() {
        let mut seq = Sequence::new(full());
        for i in 1..=5 {
            seq.tick(|s| {
                s.freeze_count = f64::from(i);
                s.total_freezes_duration = f64::from(i) * 0.25;
            });
        }
        assert_eq!(seq.slot.as_ref().map(|s| s.shown), Some("unstable"));
        assert_eq!(
            seq.tick(|s| {
                s.id = "replacement".into();
                s.timestamp = 0.0;
                s.freeze_count = 0.0;
            }),
            ""
        );
        let mut reset = Sequence::new(full());
        for i in 1..=5 {
            reset.tick(|s| {
                s.freeze_count = f64::from(i);
                s.total_freezes_duration = f64::from(i) * 0.25;
            });
        }
        assert_eq!(reset.slot.as_ref().map(|s| s.shown), Some("unstable"));
        assert_eq!(
            reset.tick(|s| {
                s.frames_decoded = 0.0;
                s.freeze_count = 0.0;
            }),
            "",
            "counter rollback begins a fresh observation"
        );
        let mut slot = None;
        let at = |t: f64| Sample {
            id: "track".into(),
            timestamp: t,
            ..Sample::default()
        };
        inbound_health(&mut slot, &at(1000.0), Some(&full()), 1000);
        slot.as_mut().unwrap().shown = "receiver-network";
        assert_eq!(
            inbound_health(&mut slot, &at(5000.0), Some(&full()), 5000),
            ""
        );
    }

    /// `test-stream-quality.mjs`: "ongoing playback recovery needs sustained evidence
    /// and ignores static content and missing samples".
    #[test]
    fn playback_stalled_needs_twelve_seconds_of_evidence() {
        let status = full();
        let initial = Sample {
            timestamp: 0.0,
            frames_decoded: 10.0,
            packets_received: 1000.0,
            ..Sample::default()
        };
        let mut state = Health {
            started: 0,
            at: 0,
            sample: initial.clone(),
            pending: "",
            since: 0,
            shown: "",
            stalled_since: None,
            recover: false,
        };
        let mut old = initial;
        for second in 1..=13u64 {
            let sample = Sample {
                timestamp: (second * 1000) as f64,
                packets_received: old.packets_received + 200.0,
                ..old.clone()
            };
            assert_eq!(
                playback_stalled(&mut state, &sample, &old, Some(&status), second * 1000),
                second >= 13
            );
            old = sample;
        }
        let recovered = Sample {
            timestamp: 14_000.0,
            frames_decoded: 70.0,
            ..old.clone()
        };
        assert!(!playback_stalled(
            &mut state,
            &recovered,
            &old,
            Some(&status),
            14_000
        ));
        assert_eq!(state.stalled_since, None);
        let idle = SenderStatus {
            primary_fps: 0.0,
            ..full()
        };
        for second in 15..=35u64 {
            let still = Sample {
                timestamp: (second * 1000) as f64,
                ..recovered.clone()
            };
            let before = Sample {
                timestamp: still.timestamp - 1000.0,
                ..still.clone()
            };
            assert!(!playback_stalled(
                &mut state,
                &still,
                &before,
                Some(&idle),
                second * 1000
            ));
        }
        let gap = Sample {
            timestamp: 40_000.0,
            ..old.clone()
        };
        assert!(
            !playback_stalled(&mut state, &gap, &old, Some(&status), 40_000),
            "a gap in polling cannot accumulate a stall while hidden"
        );
        let reset = Sample {
            timestamp: 14_000.0,
            frames_decoded: 0.0,
            ..old.clone()
        };
        let mut fresh = state.clone();
        fresh.stalled_since = None;
        assert!(
            !playback_stalled(&mut fresh, &reset, &old, Some(&status), 14_000),
            "decoder counter resets are not freezes"
        );
    }

    /// `test-stream-quality.mjs`: "ongoing playback watches presentation and can detect
    /// no packets when a fresh sender is producing frames".
    #[test]
    fn playback_stalled_watches_presentation_and_a_producing_sender() {
        for mode in ["no-packets", "no-presentation", "all-dropped"] {
            let mut old = Sample {
                timestamp: 0.0,
                frames_decoded: 10.0,
                packets_received: 1000.0,
                playback_id: Some("tile".into()),
                render_frames: 10.0,
                render_dropped: 0.0,
                ..Sample::default()
            };
            let mut state = Health {
                started: 0,
                at: 0,
                sample: old.clone(),
                pending: "",
                since: 0,
                shown: "",
                stalled_since: None,
                recover: false,
            };
            for second in 1..=13u64 {
                let decoded = if mode != "no-packets" { 60.0 } else { 0.0 };
                let shown = if mode == "all-dropped" { 60.0 } else { 0.0 };
                let sample = Sample {
                    timestamp: (second * 1000) as f64,
                    frames_decoded: old.frames_decoded + decoded,
                    render_frames: old.render_frames + shown,
                    render_dropped: old.render_dropped + shown,
                    ..old.clone()
                };
                assert_eq!(
                    playback_stalled(&mut state, &sample, &old, Some(&full()), second * 1000),
                    second >= 13,
                    "{mode} at {second}"
                );
                old = sample;
            }
        }
    }
}
