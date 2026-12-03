//! A received track's WebRTC statistics in the shapes `SCREEN_JS` gives them:
//! `previewStats`' sample and `pollRemoteScreenStats`' `screen-stats-in` message.

use livekit::webrtc::stats::{InboundRtpStats, RtcStats};
use serde_json::{Value, json};

use super::health::Sample;

/// The video inbound-rtp entry, and the codec it names.
pub(crate) fn inbound_video(stats: &[RtcStats]) -> Option<(&InboundRtpStats, Option<String>)> {
    let inbound = stats.iter().rev().find_map(|s| match s {
        RtcStats::InboundRtp(rtp) if rtp.stream.kind == "video" => Some(rtp),
        _ => None,
    })?;
    let codec = stats.iter().find_map(|s| match s {
        RtcStats::Codec(c) if c.rtc.id == inbound.stream.codec_id => {
            Some(c.codec.mime_type.clone())
        }
        _ => None,
    });
    Some((inbound, codec))
}

/// What a surface presented since the track came: frames handed to sinks.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Presented {
    pub playback_id: Option<String>,
    pub frames: Option<u64>,
}

/// `Object.assign({}, entry, playbackSample(track))` as `inboundHealth` reads it.
/// `at_ms` is when the reading was taken: the report's own clock has no fixed unit here.
pub(crate) fn sample(inbound: &InboundRtpStats, presented: &Presented, at_ms: f64) -> Sample {
    let i = &inbound.inbound;
    Sample {
        id: inbound.rtc.id.clone(),
        timestamp: at_ms,
        frame_width: f64::from(i.frame_width),
        frame_height: f64::from(i.frame_height),
        frames_per_second: i.frames_per_second,
        packets_received: inbound.received.packets_received as f64,
        packets_lost: inbound.received.packets_lost as f64,
        frames_decoded: f64::from(i.frames_decoded),
        frames_dropped: f64::from(i.frames_dropped),
        total_decode_time: i.total_decode_time,
        freeze_count: f64::from(i.freeze_count),
        total_freezes_duration: i.total_freeze_duration,
        playback_id: presented.playback_id.clone(),
        render_frames: presented.frames.map_or(f64::NAN, |f| f as f64),
        render_dropped: f64::NAN,
    }
}

/// `previewStats`' `{ width, height, fps }`: `null` where the decoder reports nothing.
pub(crate) fn received(inbound: &InboundRtpStats) -> (Option<u32>, Option<u32>, Option<f64>) {
    let i = &inbound.inbound;
    (
        (i.frame_width > 0).then_some(i.frame_width),
        (i.frame_height > 0).then_some(i.frame_height),
        i.frames_per_second
            .is_finite()
            .then_some(i.frames_per_second),
    )
}

/// `pollRemoteScreenStats`' message, for `screen_stats::WebViewStats::update`.
pub(crate) fn diagnostic(
    sid: &str,
    sample_key: &str,
    inbound: &InboundRtpStats,
    codec: Option<String>,
    presented: &Presented,
    at_ms: f64,
) -> Value {
    let i = &inbound.inbound;
    let finite = |v: f64| v.is_finite().then_some(v);
    json!({
        "__dxf": "screen-stats-in",
        "active": true,
        "trackSid": sid,
        "freezeCount": i.freeze_count,
        "freezeDurationSeconds": finite(i.total_freeze_duration),
        "framesDropped": i.frames_dropped,
        "nackCount": i.nack_count,
        "pliCount": i.pli_count,
        "keyFramesDecoded": i.key_frames_decoded,
        "totalDecodeTime": i.total_decode_time,
        "playbackId": presented.playback_id,
        "renderFrames": presented.frames,
        "renderDropped": Value::Null,
        "jitterBufferDelay": i.jitter_buffer_delay,
        "jitterBufferEmittedCount": i.jitter_buffer_emitted_count,
        "totalAssemblyTime": i.total_assembly_time,
        "framesAssembledFromMultiplePackets": i.frames_assembled_from_multiple_packets,
        "encodedWidth": (i.frame_width > 0).then_some(i.frame_width),
        "encodedHeight": (i.frame_height > 0).then_some(i.frame_height),
        "encodedFps": finite(i.frames_per_second),
        "sampleKey": sample_key,
        "timestampMs": at_ms,
        "bytes": i.bytes_received,
        "codec": codec,
        "codecImplementation": (!i.decoder_implementation.is_empty()).then(|| i.decoder_implementation.clone()),
        "powerEfficient": i.power_efficient_decoder,
        "frames": i.frames_decoded,
        "packets": inbound.received.packets_received,
        "packetsLost": inbound.received.packets_lost,
        "jitterSeconds": inbound.received.jitter,
    })
}

/// `post('screen-stats-in', ...)` without a measurement.
pub(crate) fn waiting(sid: &str) -> Value {
    json!({"__dxf": "screen-stats-in", "active": true, "trackSid": sid,
        "error": "Video is subscribed; waiting for receiver statistics."})
}

pub(crate) fn inactive() -> Value {
    json!({"__dxf": "screen-stats-in", "active": false})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inbound() -> InboundRtpStats {
        let mut s = InboundRtpStats::default();
        s.rtc.id = "in".into();
        s.rtc.timestamp = 2000;
        s.stream.kind = "video".into();
        s.stream.codec_id = "codec".into();
        s.inbound.frames_decoded = 100;
        s.inbound.total_decode_time = 0.8;
        s.inbound.frames_dropped = 2;
        s.inbound.freeze_count = 1;
        s.inbound.total_freeze_duration = 0.3;
        s.inbound.jitter_buffer_delay = 0.5;
        s.inbound.jitter_buffer_emitted_count = 100;
        s.inbound.total_assembly_time = 0.2;
        s.inbound.frames_assembled_from_multiple_packets = 100;
        s.inbound.frame_width = 2560;
        s.inbound.frame_height = 1440;
        s.inbound.frames_per_second = 60.0;
        s.inbound.bytes_received = 1_000_000;
        s
    }

    /// `test-stream-quality.mjs`: "receiver diagnostics forward decoding, rendering and
    /// freeze counters from the active track", read back through the same parser.
    #[test]
    fn poll_remote_screen_stats_forwards_the_counters_the_parser_reads() {
        let presented = Presented {
            playback_id: Some("tile".into()),
            frames: Some(100),
        };
        let mut stats = vec![RtcStats::InboundRtp(inbound())];
        let mut codec = livekit::webrtc::stats::CodecStats::default();
        codec.rtc.id = "codec".into();
        codec.codec.mime_type = "video/H264".into();
        stats.push(RtcStats::Codec(codec));
        let (rtp, mime) = inbound_video(&stats).expect("video inbound");
        let msg = diagnostic(
            "current-screen",
            "track/1/in",
            rtp,
            mime,
            &presented,
            2000.0,
        );
        assert_eq!(msg["totalDecodeTime"], 0.8);
        assert_eq!(msg["freezeDurationSeconds"], 0.3);
        assert_eq!(msg["jitterBufferDelay"], 0.5);
        assert_eq!(msg["totalAssemblyTime"], 0.2);
        assert_eq!(msg["renderFrames"], 100);
        assert_eq!(msg["codec"], "video/H264");
        assert_eq!(msg["trackSid"], "current-screen");
        let parsed = crate::features::screen_stats::WebViewStats::default()
            .update(&msg, false)
            .expect("an active sample");
        assert_eq!(parsed.encoded_width, Some(2560));
        assert_eq!(parsed.encoded_fps, Some(60.0));
        assert_eq!(parsed.frames, Some(100));
        assert!(
            crate::features::screen_stats::WebViewStats::default()
                .update(&inactive(), false)
                .is_none()
        );
        let pending = crate::features::screen_stats::WebViewStats::default()
            .update(&waiting("pending"), false);
        assert!(
            pending.is_some_and(|p| p.error.is_some_and(|e| e.contains("receiver statistics")))
        );
    }

    #[test]
    fn audio_inbound_is_not_the_video_sample_and_zero_sizes_are_null() {
        let mut audio = inbound();
        audio.stream.kind = "audio".into();
        assert!(inbound_video(&[RtcStats::InboundRtp(audio)]).is_none());
        let mut blank = inbound();
        blank.inbound.frame_width = 0;
        blank.inbound.frame_height = 0;
        blank.inbound.frames_per_second = f64::NAN;
        assert_eq!(received(&blank), (None, None, None));
        assert_eq!(received(&inbound()), (Some(2560), Some(1440), Some(60.0)));
    }
}
