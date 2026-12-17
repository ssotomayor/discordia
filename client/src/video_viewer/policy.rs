//! `SCREEN_JS`'s receiver decisions as plain functions, each citing the JS it mirrors:
//! whose a track is, what is subscribed, which layer is asked for, when to repair.

use std::collections::{BTreeSet, HashMap, HashSet};

use livekit::track::TrackSource;
use serde_json::Value;

/// Whose camera or screen a track is; a native publisher's two share one identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VideoKind {
    Camera,
    Screen,
}

/// `baseIdentity`: a native publisher (`#video`) and audio subscriber (`#audio`)
/// are the same person as the bare identity (trap 10).
pub(crate) fn base_identity(id: &str) -> &str {
    id.strip_suffix("#video")
        .or_else(|| id.strip_suffix("#audio"))
        .unwrap_or(id)
}

/// `kindOf`: anything that is not a camera is drawn as a screen.
pub(crate) fn kind_of(source: TrackSource) -> VideoKind {
    if source == TrackSource::Camera {
        VideoKind::Camera
    } else {
        VideoKind::Screen
    }
}

/// What `applyViewerSubscription` reads, with no detached viewer; my own screen is the
/// capture path's preview, never the SFU's (Android's `setSelfPreview(me, false)`).
pub(crate) struct Wants<'a> {
    pub me: &'a str,
    /// `viewerVisible && mediaPanelVisible`.
    pub visible: bool,
    /// The inline watched screens (`setInlineScreens`).
    pub watched: &'a HashSet<String>,
    /// What the front end draws: a tile with no surface decodes nothing.
    pub drawn: &'a BTreeSet<(String, VideoKind)>,
}

/// `applyViewerSubscription`: a camera follows visibility, a screen also needs watching.
pub(crate) fn wanted(kind: VideoKind, identity: &str, wants: &Wants<'_>) -> bool {
    let base = base_identity(identity);
    if !wants.visible || !wants.drawn.contains(&(base.to_string(), kind)) {
        return false;
    }
    match kind {
        VideoKind::Camera => true,
        VideoKind::Screen => base != wants.me && wants.watched.contains(base),
    }
}

/// `requestCameraDimensions`: the largest view of a camera, at least one pixel.
pub(crate) fn camera_dimensions(views: impl IntoIterator<Item = (u32, u32)>) -> (u32, u32) {
    let (width, height) = views
        .into_iter()
        .fold((0, 0), |(w, h), (vw, vh)| (w.max(vw), h.max(vh)));
    (width.max(1), height.max(1))
}

/// One `gromi.screen-quality.v1` status from a publisher. Numbers a JS
/// `undefined` would leave out are `NaN`, so every comparison with them is false.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SenderStatus {
    pub sid: String,
    pub width: f64,
    pub height: f64,
    pub primary_width: f64,
    pub primary_height: f64,
    pub capture_fps: f64,
    pub primary_fps: f64,
    pub bandwidth: Option<bool>,
    pub cpu: Option<bool>,
    pub capture_limited: Option<bool>,
    pub capture_slow: Option<bool>,
    pub output_slow: Option<bool>,
    pub low_bitrate: Option<bool>,
    pub voice_limited: Option<bool>,
    pub adaptive: Option<bool>,
}

pub(crate) const QUALITY_TOPIC: &str = "gromi.screen-quality.v1";
/// A Discordia publisher's, still read while a call mixes both.
pub(crate) const LEGACY_QUALITY_TOPIC: &str = "discordia.screen-quality.v1";

/// The `DataReceived` handler's checks: anything malformed is dropped whole.
pub(crate) fn parse_status(topic: Option<&str>, bytes: &[u8]) -> Option<SenderStatus> {
    if !matches!(topic, Some(QUALITY_TOPIC | LEGACY_QUALITY_TOPIC)) || bytes.len() > 2048 {
        return None;
    }
    let status: Value = serde_json::from_slice(bytes).ok()?;
    let field = |name: &str| status.get(name).filter(|v| !v.is_null());
    let dimension = |name: &str| {
        let v = status.get(name)?;
        let n = v.as_f64()?;
        (n.fract() == 0.0 && (0.0..=16384.0).contains(&n)).then_some(n)
    };
    let width = dimension("width")?;
    let height = dimension("height")?;
    let primary_width = dimension("primaryWidth")?;
    let primary_height = dimension("primaryHeight")?;
    let flag = |name: &str| -> Result<Option<bool>, ()> {
        match status.get(name) {
            None => Ok(None),
            Some(Value::Bool(b)) => Ok(Some(*b)),
            Some(_) => Err(()),
        }
    };
    let flags = [
        "cpu",
        "captureLimited",
        "captureSlow",
        "outputSlow",
        "lowBitrate",
        "voiceLimited",
        "bandwidth",
        "adaptive",
    ]
    .map(flag);
    if flags.iter().any(Result::is_err) {
        return None;
    }
    let [
        cpu,
        capture_limited,
        capture_slow,
        output_slow,
        low_bitrate,
        voice_limited,
        bandwidth,
        adaptive,
    ] = flags.map(|f| f.unwrap_or(None));
    let fps = |name: &str| -> Result<f64, ()> {
        match status.get(name) {
            None => Ok(f64::NAN),
            Some(v) => v
                .as_f64()
                .filter(|n| n.is_finite() && (0.0..=240.0).contains(n))
                .ok_or(()),
        }
    };
    let (Ok(capture_fps), Ok(primary_fps)) = (fps("captureFps"), fps("primaryFps")) else {
        return None;
    };
    let rates = [
        "bitrateBps",
        "targetBitrateBps",
        "configuredBitrateBps",
        "uplinkEstimateBps",
        "transportRttMs",
        "encodeMs",
        "captureProcessingMs",
    ];
    if rates.iter().any(|name| {
        field(name).is_some_and(|v| {
            !v.as_f64()
                .is_some_and(|n| n.is_finite() && (0.0..=1_000_000_000.0).contains(&n))
        })
    }) {
        return None;
    }
    if field("version").is_some_and(|v| v.as_f64() != Some(1.0) && v.as_f64() != Some(2.0)) {
        return None;
    }
    Some(SenderStatus {
        sid: status.get("sid")?.as_str()?.to_string(),
        width,
        height,
        primary_width,
        primary_height,
        capture_fps,
        primary_fps,
        bandwidth,
        cpu,
        capture_limited,
        capture_slow,
        output_slow,
        low_bitrate,
        voice_limited,
        adaptive,
    })
}

/// A publisher's last status, with how long the reason drawn from it has held.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Report {
    pub status: SenderStatus,
    pub at: u64,
    pub reason: &'static str,
    pub since: u64,
}

pub(crate) const REPORT_FRESH_MS: u64 = 10_000;

/// `qualityReports.set`: a fresh report keeps the warning timer of the one before.
pub(crate) fn record_status(reports: &mut HashMap<String, Report>, status: SenderStatus, now: u64) {
    let previous = reports
        .get(&status.sid)
        .filter(|p| now.saturating_sub(p.at) < REPORT_FRESH_MS);
    let (reason, since) = previous.map_or(("", now), |p| (p.reason, p.since));
    reports.insert(
        status.sid.clone(),
        Report {
            status,
            at: now,
            reason,
            since,
        },
    );
}

/// `screenQualityReason`: who lowered the layer this viewer receives.
pub(crate) fn quality_reason(status: &SenderStatus, width: f64, height: f64) -> &'static str {
    let s = status;
    let sender_reduced = s.primary_height > 0.0
        && (s.primary_height < s.height * 0.9
            || s.primary_width < s.width * 0.9
            || (s.capture_fps > 10.0 && s.primary_fps < s.capture_fps * 0.75));
    if sender_reduced && s.bandwidth == Some(true) {
        return "sender";
    }
    let below_primary = s.primary_height > 0.0
        && (height < s.primary_height * 0.9 || width < s.primary_width * 0.9);
    let lower_layer = height < s.height * 0.9 || width < s.width * 0.9;
    if lower_layer && s.adaptive == Some(true) && (!sender_reduced || below_primary) {
        "receiver"
    } else {
        ""
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layer {
    Medium,
    High,
}

/// `qualityPolicy`'s entry for one screen track.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct QualityPolicy {
    pub fails: u32,
    pub probe_at: Option<u64>,
    pub probing_since: Option<u64>,
}

/// `qualityHoldMs`: a stable lower layer beats a pixelated high one, so each
/// failed probe doubles the wait before the next.
pub(crate) fn quality_hold_ms(fails: u32) -> u64 {
    30_000u64.saturating_mul(1u64 << fails.min(20)).min(120_000)
}

/// `requestInitialQuality`: High, unless the policy is holding a layer or the
/// publisher's connection is Poor.
pub(crate) fn initial_quality(
    own: bool,
    poor: bool,
    policy: Option<&QualityPolicy>,
) -> Option<Layer> {
    if own || poor {
        return None;
    }
    if policy.is_some_and(|p| p.probe_at.is_some() || p.probing_since.is_some()) {
        return None;
    }
    Some(Layer::High)
}

/// The quality part of `previewStats`, once a received sample exists: the reason
/// shown, and the layer to ask the SFU for.
pub(crate) fn quality_step(
    report: Option<&mut Report>,
    policies: &mut HashMap<String, QualityPolicy>,
    sid: &str,
    received: (f64, f64),
    poor: bool,
    now: u64,
) -> (Option<&'static str>, Vec<Layer>) {
    let mut requests = Vec::new();
    let mut shown = None;
    match report.filter(|r| now.saturating_sub(r.at) < REPORT_FRESH_MS) {
        Some(sample) => {
            let reason = quality_reason(&sample.status, received.0, received.1);
            if sample.reason != reason {
                sample.reason = reason;
                sample.since = now;
            }
            let sustained = now.saturating_sub(sample.since);
            if !reason.is_empty() && sustained >= 2500 {
                shown = Some(reason);
            }
            let policy = policies.entry(sid.to_string()).or_default();
            let probe_failed = policy
                .probing_since
                .is_some_and(|since| now.saturating_sub(since) >= 12_000);
            if reason == "receiver"
                && sustained >= 2500
                && (policy.probe_at.is_none() || probe_failed)
            {
                if policy.probing_since.is_some() {
                    policy.fails += 1;
                }
                policy.probing_since = None;
                requests.push(Layer::Medium);
                policy.probe_at = Some(now + quality_hold_ms(policy.fails));
            }
            if reason.is_empty()
                && policy
                    .probing_since
                    .is_some_and(|since| now.saturating_sub(since) >= 12_000)
            {
                *policy = QualityPolicy::default();
            }
            // Pinning Medium keeps received dimensions low even after the connection recovers.
            if (reason.is_empty() || (reason == "receiver" && sustained >= 2500))
                && policy.probing_since.is_none()
                && policy.probe_at.is_some_and(|at| now >= at)
                && !poor
            {
                requests.push(Layer::High);
                policy.probing_since = Some(now);
            }
        }
        // A lost publisher status packet must not leave a receiver pinned to Medium forever.
        None => {
            if let Some(policy) = policies.get_mut(sid)
                && policy.probing_since.is_none()
                && policy.probe_at.is_some_and(|at| now >= at)
                && !poor
            {
                requests.push(Layer::High);
                policy.probing_since = Some(now);
            }
        }
    }
    (shown, requests)
}

pub(crate) const RECOVERY_COOLDOWN_MS: u64 = 20_000;
pub(crate) const RECOVERY_ATTEMPTS: u32 = 3;
pub(crate) const RESUBSCRIBE_AFTER_MS: u64 = 300;
pub(crate) const FIRST_FRAME_MS: u64 = 12_000;
pub(crate) const RECOVERY_FORGOTTEN_MS: u64 = 30_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Recovery {
    pub attempts: u32,
    pub at: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Repair {
    /// Inside the cooldown, or the room is still reconnecting on its own.
    Wait,
    /// Unsubscribe now, subscribe again after `RESUBSCRIBE_AFTER_MS`.
    Resubscribe,
    /// Three repairs did not help, or the publication is gone: the room is redialled.
    Redial,
}

/// `recoverScreen`, after its room and watching checks: at most three
/// resubscribes, twenty seconds apart, then the video room is redialled.
pub(crate) fn recover(
    recoveries: &mut HashMap<String, Recovery>,
    identity: &str,
    has_publication: bool,
    now: u64,
) -> Repair {
    let policy = recoveries.entry(identity.to_string()).or_default();
    if policy
        .at
        .is_some_and(|at| now.saturating_sub(at) < RECOVERY_COOLDOWN_MS)
    {
        return Repair::Wait;
    }
    if !has_publication || policy.attempts >= RECOVERY_ATTEMPTS {
        return Repair::Redial;
    }
    policy.at = Some(now);
    policy.attempts += 1;
    Repair::Resubscribe
}

/// `awaitFirstFrame` and `startupHealth`: a watched screen whose first frame has
/// not come in twelve seconds is repaired, and shows as waiting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FirstFrame {
    pub waiting_since: u64,
    pub arrived: bool,
    pub next_check: u64,
}

impl FirstFrame {
    pub(crate) fn new(now: u64) -> Self {
        Self {
            waiting_since: now,
            arrived: false,
            next_check: now + FIRST_FRAME_MS,
        }
    }

    /// Whether the startup timer fired now; it re-arms itself as `awaitFirstFrame` does.
    pub(crate) fn due(&mut self, now: u64) -> bool {
        if self.arrived || now < self.next_check {
            return false;
        }
        self.next_check = now + FIRST_FRAME_MS;
        true
    }

    pub(crate) fn waiting(&self, now: u64) -> bool {
        !self.arrived && now.saturating_sub(self.waiting_since) >= FIRST_FRAME_MS
    }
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

    #[test]
    fn base_identity_strips_the_native_suffixes_like_base_identity_js() {
        assert_eq!(base_identity("alice#video"), "alice");
        assert_eq!(base_identity("alice#audio"), "alice");
        assert_eq!(base_identity("alice"), "alice");
        assert_eq!(base_identity("alice#viewer"), "alice#viewer");
    }

    #[test]
    fn only_a_camera_source_is_a_camera_like_kind_of_js() {
        assert_eq!(kind_of(TrackSource::Camera), VideoKind::Camera);
        for source in [TrackSource::Screenshare, TrackSource::Unknown] {
            assert_eq!(kind_of(source), VideoKind::Screen);
        }
    }

    /// Cases from `screenshare_bridge.cjs` and `test-stream-quality.mjs`'s
    /// "hidden viewers pause video while only inline-watched screens subscribe".
    #[test]
    fn apply_viewer_subscription_follows_watching_visibility_and_drawing() {
        let watched: HashSet<String> = ["other".to_string(), "bob".to_string()].into();
        let mut drawn: BTreeSet<(String, VideoKind)> = [
            ("other".to_string(), VideoKind::Screen),
            ("bob".to_string(), VideoKind::Screen),
            ("unwatched".to_string(), VideoKind::Screen),
            ("camera".to_string(), VideoKind::Camera),
            ("me".to_string(), VideoKind::Camera),
            ("me".to_string(), VideoKind::Screen),
        ]
        .into();
        let mut wants = Wants {
            me: "me",
            visible: true,
            watched: &watched,
            drawn: &drawn,
        };
        assert!(
            wanted(VideoKind::Screen, "other#video", &wants),
            "an inline-watched screen subscribes"
        );
        assert!(wanted(VideoKind::Screen, "bob", &wants));
        assert!(
            !wanted(VideoKind::Screen, "unwatched", &wants),
            "a screen nobody watches stays paused"
        );
        assert!(
            wanted(VideoKind::Camera, "camera#video", &wants),
            "a shown camera subscribes"
        );
        assert!(
            wanted(VideoKind::Camera, "me#video", &wants),
            "my own camera comes through the SFU"
        );
        assert!(
            !wanted(VideoKind::Screen, "me#video", &wants),
            "my own screen is the capture path's preview"
        );
        wants.visible = false;
        for (kind, who) in [(VideoKind::Screen, "other"), (VideoKind::Camera, "camera")] {
            assert!(!wanted(kind, who, &wants), "hidden video does not decode");
        }
        drawn.remove(&("camera".to_string(), VideoKind::Camera));
        let wants = Wants {
            me: "me",
            visible: true,
            watched: &watched,
            drawn: &drawn,
        };
        assert!(
            !wanted(VideoKind::Camera, "camera", &wants),
            "no surface, no decoding"
        );
    }

    /// `test-stream-quality.mjs`: "camera requests follow their largest rendered view".
    #[test]
    fn request_camera_dimensions_takes_the_largest_view() {
        assert_eq!(camera_dimensions([(160, 90), (640, 360)]), (640, 360));
        assert_eq!(camera_dimensions([]), (1, 1));
    }

    /// `test-stream-quality.mjs`: "lower layer indicates receiver connection adaptation" and the two after it.
    #[test]
    fn screen_quality_reason_tells_sender_from_receiver() {
        let full = full();
        assert_eq!(quality_reason(&full, 1280.0, 720.0), "receiver");
        assert_eq!(quality_reason(&full, 2560.0, 1440.0), "");
        let unknown_primary = SenderStatus {
            primary_width: 0.0,
            primary_height: 0.0,
            ..full.clone()
        };
        assert_eq!(quality_reason(&unknown_primary, 1280.0, 720.0), "receiver");
        let limited = SenderStatus {
            primary_width: 1280.0,
            primary_height: 720.0,
            ..full.clone()
        };
        let limited_bandwidth = SenderStatus {
            bandwidth: Some(true),
            ..limited.clone()
        };
        assert_eq!(quality_reason(&limited_bandwidth, 1280.0, 720.0), "sender");
        assert_eq!(quality_reason(&limited, 1280.0, 720.0), "");
        let fixed = SenderStatus {
            adaptive: Some(false),
            ..full.clone()
        };
        assert_eq!(quality_reason(&fixed, 1280.0, 720.0), "");
        let slow = SenderStatus {
            primary_fps: 30.0,
            ..full.clone()
        };
        let slow_bandwidth = SenderStatus {
            bandwidth: Some(true),
            ..slow.clone()
        };
        assert_eq!(quality_reason(&slow_bandwidth, 2560.0, 1440.0), "sender");
        assert_eq!(quality_reason(&slow, 2560.0, 1440.0), "");
    }

    fn packet(extra: Value) -> Vec<u8> {
        let mut base = serde_json::json!({"sid": "screen", "width": 2560, "height": 1440,
            "primaryWidth": 2560, "primaryHeight": 1440, "captureFps": 60, "primaryFps": 60,
            "adaptive": true, "bandwidth": false});
        for (k, v) in extra.as_object().unwrap() {
            base[k] = v.clone();
        }
        serde_json::to_vec(&base).unwrap()
    }

    /// `test-stream-quality.mjs`: "quality reports must belong to the sending participant
    /// and preserve the warning timer"; the participant check is the room's.
    #[test]
    fn data_received_keeps_only_well_formed_reports_and_their_warning_timer() {
        let topic = Some(QUALITY_TOPIC);
        assert!(parse_status(Some("unrelated"), &packet(serde_json::json!({}))).is_none());
        assert!(parse_status(topic, &packet(serde_json::json!({"cpu": "true"}))).is_none());
        assert!(parse_status(topic, &packet(serde_json::json!({"width": 1.5}))).is_none());
        assert!(parse_status(topic, &packet(serde_json::json!({"height": 20000}))).is_none());
        assert!(parse_status(topic, &packet(serde_json::json!({"primaryFps": 500}))).is_none());
        assert!(parse_status(topic, &packet(serde_json::json!({"captureFps": null}))).is_none());
        assert!(parse_status(topic, &packet(serde_json::json!({"bitrateBps": -1}))).is_none());
        assert!(parse_status(topic, &packet(serde_json::json!({"bitrateBps": null}))).is_some());
        assert!(parse_status(topic, &packet(serde_json::json!({"version": 3}))).is_none());
        assert!(parse_status(topic, &packet(serde_json::json!({"version": 2}))).is_some());
        assert!(parse_status(topic, &vec![b' '; 2049]).is_none());
        let status = parse_status(topic, &packet(serde_json::json!({}))).unwrap();
        assert_eq!(status, full());

        let mut reports = HashMap::new();
        let mut now = 1000;
        record_status(&mut reports, status.clone(), now);
        reports.get_mut("screen").unwrap().reason = "receiver";
        let since = reports["screen"].since;
        now += 3000;
        record_status(&mut reports, status.clone(), now);
        assert_eq!(reports["screen"].since, since);
        assert_eq!(reports["screen"].reason, "receiver");
        now += 11_000;
        record_status(&mut reports, status, now);
        assert_eq!(reports["screen"].reason, "");
        assert_eq!(reports["screen"].since, now);
        assert_eq!(reports["screen"].at, now);
    }

    /// `test-stream-quality.mjs`: "first-frame quality recovery respects receiver
    /// backoff and the matching publication".
    #[test]
    fn request_initial_quality_respects_backoff_poor_and_self() {
        assert_eq!(initial_quality(false, false, None), Some(Layer::High));
        let holding = QualityPolicy {
            probe_at: Some(31_000),
            ..Default::default()
        };
        let probing = QualityPolicy {
            probing_since: Some(1000),
            ..Default::default()
        };
        assert_eq!(initial_quality(false, false, Some(&holding)), None);
        assert_eq!(initial_quality(false, false, Some(&probing)), None);
        assert_eq!(initial_quality(false, true, None), None);
        assert_eq!(initial_quality(true, false, None), None);
    }

    fn report(status: SenderStatus, at: u64, reason: &'static str, since: u64) -> Report {
        Report {
            status,
            at,
            reason,
            since,
        }
    }

    /// `test-stream-quality.mjs`: "notice waits for sustained reduction, clears on
    /// recovery and expires without status".
    #[test]
    fn preview_stats_shows_a_quality_reason_only_once_sustained() {
        let mut policies = HashMap::new();
        let mut now = 1000;
        let mut sample = report(full(), now, "", now);
        let reduced = (1280.0, 720.0);
        assert_eq!(
            quality_step(
                Some(&mut sample),
                &mut policies,
                "screen",
                reduced,
                false,
                now
            )
            .0,
            None
        );
        now += 4001;
        sample.at = now - 4001;
        assert_eq!(
            quality_step(
                Some(&mut sample),
                &mut policies,
                "screen",
                reduced,
                false,
                now
            )
            .0,
            Some("receiver")
        );
        assert_eq!(
            quality_step(
                Some(&mut sample),
                &mut policies,
                "screen",
                (2560.0, 1440.0),
                false,
                now
            )
            .0,
            None
        );
        now += 11_000;
        assert_eq!(
            quality_step(
                Some(&mut sample),
                &mut policies,
                "screen",
                reduced,
                false,
                now
            )
            .0,
            None
        );
    }

    /// `test-stream-quality.mjs`: "receiver limitation pins the stable layer and
    /// only probes High after a backed-off wait".
    #[test]
    fn receiver_limitation_pins_medium_and_probes_high_after_a_doubling_hold() {
        let mut policies = HashMap::new();
        let reduced = (1280.0, 720.0);
        let mut now = 1000;
        let mut step = |reason: &'static str, since: u64, received: (f64, f64), now: u64| {
            let mut sample = report(full(), now, reason, since);
            quality_step(
                Some(&mut sample),
                &mut policies,
                "screen",
                received,
                false,
                now,
            )
            .1
        };
        assert_eq!(
            step("receiver", now, reduced, now),
            vec![],
            "not until the reduction is sustained"
        );
        now += 3000;
        assert_eq!(
            step("receiver", now - 3000, reduced, now),
            vec![Layer::Medium],
            "pins the stable lower layer"
        );
        now += 10_000;
        assert_eq!(
            step("receiver", now - 10_000, reduced, now),
            vec![],
            "polling must not re-pin Medium"
        );
        assert_eq!(
            step("receiver", now - 10_000, reduced, now),
            vec![],
            "no probe before the hold"
        );
        now += 20_001;
        assert_eq!(
            step("receiver", now - 30_001, reduced, now),
            vec![Layer::High],
            "probes High after the hold"
        );
        now += 3000;
        assert_eq!(
            step("receiver", now - 3000, reduced, now),
            vec![],
            "time for the High layer to arrive"
        );
        now += 9001;
        assert_eq!(
            step("receiver", now - 12_001, reduced, now),
            vec![Layer::Medium],
            "re-pins Medium after a failed probe"
        );
        assert_eq!(step("receiver", now - 12_001, reduced, now), vec![]);
        now += 30_001;
        assert_eq!(
            step("receiver", now - 42_002, reduced, now),
            vec![],
            "still inside the doubled hold"
        );
        now += 30_000;
        assert_eq!(
            step("receiver", now - 72_002, reduced, now),
            vec![Layer::High],
            "probes again after the doubled hold"
        );
        now += 1000;
        step("", now, (2560.0, 1440.0), now);
        now += 12_001;
        step("", now - 12_001, (2560.0, 1440.0), now);
        assert_eq!(
            policies["screen"],
            QualityPolicy::default(),
            "successful recovery clears the backoff"
        );
    }

    /// `test-stream-quality.mjs`: "a Poor participant blocks the High probe" and
    /// "a stale or missing publisher report cannot permanently pin the receiver".
    #[test]
    fn poor_publishers_and_missing_reports_steer_the_probe() {
        let mut policies = HashMap::new();
        let reduced = (1280.0, 720.0);
        let mut now = 10_000;
        let mut sample = report(full(), now, "receiver", now - 3000);
        assert_eq!(
            quality_step(
                Some(&mut sample),
                &mut policies,
                "screen",
                reduced,
                false,
                now
            )
            .1,
            vec![Layer::Medium]
        );
        now += 30_001;
        let mut sample = report(full(), now, "receiver", now - 33_001);
        assert_eq!(
            quality_step(
                Some(&mut sample),
                &mut policies,
                "screen",
                reduced,
                true,
                now
            )
            .1,
            vec![],
            "no probe while Poor"
        );
        now += 1000;
        let mut sample = report(full(), now, "receiver", now - 34_001);
        assert_eq!(
            quality_step(
                Some(&mut sample),
                &mut policies,
                "screen",
                reduced,
                false,
                now
            )
            .1,
            vec![Layer::High]
        );

        for missing in [false, true] {
            let mut policies = HashMap::new();
            now += 50_000;
            let mut sample = report(full(), now, "receiver", now - 3000);
            assert_eq!(
                quality_step(
                    Some(&mut sample),
                    &mut policies,
                    "screen",
                    reduced,
                    false,
                    now
                )
                .1,
                vec![Layer::Medium]
            );
            now += 30_001;
            let requests = if missing {
                quality_step(None, &mut policies, "screen", reduced, false, now).1
            } else {
                quality_step(
                    Some(&mut sample),
                    &mut policies,
                    "screen",
                    reduced,
                    false,
                    now,
                )
                .1
            };
            assert_eq!(
                requests,
                vec![Layer::High],
                "probe High even without fresh publisher metadata"
            );
            assert_eq!(
                quality_step(None, &mut policies, "screen", reduced, false, now).1,
                vec![],
                "no repeated requests"
            );
        }
    }

    #[test]
    fn quality_hold_doubles_up_to_two_minutes() {
        assert_eq!(quality_hold_ms(0), 30_000);
        assert_eq!(quality_hold_ms(1), 60_000);
        assert_eq!(quality_hold_ms(2), 120_000);
        assert_eq!(quality_hold_ms(9), 120_000);
    }

    /// `client/tests/stream_recovery.cjs`: cooldown, escalation and the room guard
    /// (the room's connection and generation checks are the caller's).
    #[test]
    fn recover_screen_resubscribes_three_times_then_redials() {
        let mut recoveries = HashMap::new();
        let mut now = 1000;
        assert_eq!(
            recover(&mut recoveries, "user", true, now),
            Repair::Resubscribe
        );
        assert_eq!(
            recover(&mut recoveries, "user", true, now),
            Repair::Wait,
            "a continuing freeze cannot storm"
        );
        for _ in 0..2 {
            now += 20_000;
            assert_eq!(
                recover(&mut recoveries, "user", true, now),
                Repair::Resubscribe
            );
        }
        now += 20_000;
        assert_eq!(
            recover(&mut recoveries, "user", true, now),
            Repair::Redial,
            "three repairs escalate to the room"
        );
        recoveries.clear();
        assert_eq!(
            recover(&mut recoveries, "user", false, now),
            Repair::Redial,
            "a vanished publication redials"
        );
    }

    /// `test-stream-quality.mjs`: "startup warning waits for playable video and clears
    /// when the first frame arrives"; `awaitFirstFrame` re-arms every twelve seconds.
    #[test]
    fn first_frame_waits_twelve_seconds_and_re_arms() {
        let mut first = FirstFrame::new(0);
        assert!(!first.waiting(11_999));
        assert!(!first.due(11_999));
        assert!(first.waiting(12_000));
        assert!(first.due(12_000));
        assert!(!first.due(12_001), "re-armed");
        assert!(first.due(24_000));
        first.arrived = true;
        assert!(!first.waiting(40_000));
        assert!(!first.due(40_000));
    }
}
