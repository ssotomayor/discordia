//! The rest of the settings screens: connection stats, the share toggles, saved
//! emoji and what the crop editor needs to know of a picture.

use super::*;

/// `state::TrackStats`, one per voice in the call, under its resolved name.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum TrackStats {
    Unavailable {
        name: String,
    },
    Inbound {
        name: String,
        loss_pct: f64,
        recent_loss_pct: Option<f64>,
        discarded_packets: Option<u64>,
        concealed_pct: Option<f64>,
        jitter_ms: f64,
        buffer_ms: f64,
        concealment_events: u64,
    },
    Outbound {
        name: String,
        bitrate_kbps: Option<u32>,
        packets_per_sec: Option<u32>,
        target_kbps: u32,
        loss_pct: Option<f64>,
    },
}

/// `state::VideoReceptionStats`.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ScreenReception {
    pub decode_ms: Option<f64>,
    pub dropped_pct: Option<f64>,
    pub render_dropped_pct: Option<f64>,
    pub loss_pct: Option<f64>,
    pub freezes: Option<f64>,
    pub frozen_ms: Option<f64>,
    pub buffer_ms: Option<f64>,
    pub assembly_ms: Option<f64>,
}

/// `state::ScreenShareStats`: a share I send (`outbound`) or one I watch.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ScreenStats {
    pub outbound: bool,
    pub capture_width: Option<u32>,
    pub capture_height: Option<u32>,
    pub capture_fps: Option<f64>,
    pub encoded_width: Option<u32>,
    pub encoded_height: Option<u32>,
    pub encoded_fps: Option<f64>,
    pub codec: Option<String>,
    pub codec_implementation: Option<String>,
    pub power_efficient: Option<bool>,
    pub quality_limitation_reason: Option<String>,
    pub frames: Option<u64>,
    pub packets: Option<u64>,
    pub packets_lost: Option<i64>,
    pub bitrate_kbps: Option<u32>,
    pub target_bitrate_kbps: Option<u32>,
    pub jitter_ms: Option<f64>,
    pub capture_processing_ms: Option<f64>,
    pub capture_conversion_ms: Option<f64>,
    pub capture_copy_ms: Option<f64>,
    pub encode_ms: Option<f64>,
    pub capture_callbacks_fps: Option<f64>,
    pub capture_paced_out: Option<u64>,
    pub adapter_dropped_frames: Option<u64>,
    pub reception: Option<ScreenReception>,
    pub error: Option<String>,
}

/// What the connection-stats panel reads while `set_stats_polling(true)`.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MediaStats {
    pub voice: Vec<TrackStats>,
    pub screen_out: Option<ScreenStats>,
    pub screen_in: Option<ScreenStats>,
    /// My share is live through the native capture.
    pub native_screen_share: bool,
}

/// A picture the crop editor will frame: its upright size, and whether it moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct CropSource {
    pub width: u32,
    pub height: u32,
    pub animated: bool,
}

#[uniffi::export]
impl Core {
    /// On while the connection stats are shown, as the panel's mount and unmount.
    pub async fn set_stats_polling(&self, enabled: bool) -> Answer<()> {
        self.run(move |inner| async move {
            let (_, voice) = inner.route()?;
            crate::voice_controls::show_stats(inner.state()?, &voice, enabled);
            Ok(())
        })
        .await
    }

    pub async fn media_stats(&self) -> Answer<MediaStats> {
        self.read(media_stats(&AppState::empty()), |s, _| media_stats(s))
            .await
    }

    /// Applies to the next share.
    pub async fn set_screen_share_audio(&self, on: bool) -> Answer<()> {
        self.run(move |inner| async move {
            crate::features::screen_capture::set_share_audio(inner.settings()?, on);
            Ok(())
        })
        .await
    }

    /// Adaptive quality for viewers; applies to the next share.
    pub async fn set_screen_adaptive_quality(&self, on: bool) -> Answer<()> {
        self.run(move |inner| async move {
            crate::features::screen_capture::set_adaptive_quality(inner.settings()?, on);
            Ok(())
        })
        .await
    }

    pub async fn screen_adaptive_quality(&self) -> Answer<bool> {
        self.read(false, |_, settings| settings.screenshare_adaptive_quality)
            .await
    }

    /// The guild emoji I keep, with where each came from (the profile editor's list).
    pub async fn saved_emoji(&self) -> Answer<Vec<CustomEmoji>> {
        self.read(Vec::new(), |s, _| saved_emoji(s)).await
    }

    /// Decodes `path` under `shape`'s input limit, as the crop editor does on opening it.
    pub async fn crop_source(&self, path: String, shape: CropShape) -> Answer<CropSource> {
        self.blocking(move || {
            let limit = profile::shape_of(shape).input_limit();
            let src = crate::chat_image::attach_file(std::path::Path::new(&path), limit)?;
            let image = crate::image_edit::decode(&src, limit)?;
            Ok(CropSource {
                width: image.pixels.width(),
                height: image.pixels.height(),
                animated: image.is_animated(),
            })
        })
        .await
    }
}

fn f(v: f32) -> f64 {
    f64::from(v)
}

pub(crate) fn track_stats(name: String, stats: crate::state::TrackStats) -> TrackStats {
    use crate::state::TrackStats as T;
    match stats {
        T::Unavailable => TrackStats::Unavailable { name },
        T::Inbound {
            loss_pct,
            recent_loss_pct,
            discarded_packets,
            concealed_pct,
            jitter_ms,
            buffer_ms,
            concealment_events,
        } => TrackStats::Inbound {
            name,
            loss_pct: f(loss_pct),
            recent_loss_pct: recent_loss_pct.map(f),
            discarded_packets,
            concealed_pct: concealed_pct.map(f),
            jitter_ms: f(jitter_ms),
            buffer_ms: f(buffer_ms),
            concealment_events,
        },
        T::Outbound {
            bitrate_kbps,
            packets_per_sec,
            target_kbps,
            loss_pct,
        } => TrackStats::Outbound {
            name,
            bitrate_kbps,
            packets_per_sec,
            target_kbps,
            loss_pct: loss_pct.map(f),
        },
    }
}

fn screen_stats(s: &crate::state::ScreenShareStats) -> ScreenStats {
    ScreenStats {
        outbound: s.outbound,
        capture_width: s.capture_width,
        capture_height: s.capture_height,
        capture_fps: s.capture_fps,
        encoded_width: s.encoded_width,
        encoded_height: s.encoded_height,
        encoded_fps: s.encoded_fps,
        codec: s.codec.clone(),
        codec_implementation: s.codec_implementation.clone(),
        power_efficient: s.power_efficient,
        quality_limitation_reason: s.quality_limitation_reason.clone(),
        frames: s.frames,
        packets: s.packets,
        packets_lost: s.packets_lost,
        bitrate_kbps: s.bitrate_kbps,
        target_bitrate_kbps: s.target_bitrate_kbps,
        jitter_ms: s.jitter_ms,
        capture_processing_ms: s.capture_processing_ms,
        capture_conversion_ms: s.capture_conversion_ms,
        capture_copy_ms: s.capture_copy_ms,
        encode_ms: s.encode_ms,
        capture_callbacks_fps: s.capture_callbacks_fps,
        capture_paced_out: s.capture_paced_out,
        adapter_dropped_frames: s.adapter_dropped_frames,
        reception: s.reception.as_ref().map(|r| ScreenReception {
            decode_ms: r.decode_ms,
            dropped_pct: r.dropped_pct,
            render_dropped_pct: r.render_dropped_pct,
            loss_pct: r.loss_pct,
            freezes: r.freezes,
            frozen_ms: r.frozen_ms,
            buffer_ms: r.buffer_ms,
            assembly_ms: r.assembly_ms,
        }),
        error: s.error.clone(),
    }
}

pub(crate) fn media_stats(s: &AppState) -> MediaStats {
    MediaStats {
        voice: crate::voice_controls::stats_rows(s)
            .into_iter()
            .map(|(name, stats)| track_stats(name, stats))
            .collect(),
        screen_out: s.screen_share_stats.as_ref().map(screen_stats),
        screen_in: s.screen_share_in_stats.as_ref().map(screen_stats),
        native_screen_share: s.screen_share.is_live() && crate::sysvideo::supported(),
    }
}

pub(crate) fn saved_emoji(s: &AppState) -> Vec<CustomEmoji> {
    s.saved_emoji
        .iter()
        .map(|e| CustomEmoji {
            shortcode: e.shortcode.clone(),
            media: project::sentinel(&e.image),
            guild_id: Some(e.guild_id.to_string()),
            guild_name: e.guild_name.clone(),
            saved_as: Some(e.shortcode.clone()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_are_listed_by_name_and_saved_emoji_say_where_they_came_from() {
        let mut s = AppState::empty();
        s.voice_stats
            .insert("bb".into(), crate::state::TrackStats::Unavailable);
        s.voice_stats.insert(
            "aa".into(),
            crate::state::TrackStats::Outbound {
                bitrate_kbps: Some(40),
                packets_per_sec: None,
                target_kbps: 64,
                loss_pct: Some(0.5),
            },
        );
        let read = media_stats(&s);
        assert_eq!(read.voice.len(), 2);
        assert!(matches!(
            &read.voice[0],
            TrackStats::Outbound {
                target_kbps: 64,
                ..
            }
        ));
        assert!(read.screen_out.is_none() && !read.native_screen_share);
        let guild = Id::new_v4();
        s.saved_emoji.push(crate::settings::SavedEmoji {
            shortcode: "wave".into(),
            image: "abc.png".into(),
            guild_id: guild,
            guild_name: "Den".into(),
            blossom_url: None,
        });
        let saved = saved_emoji(&s);
        assert_eq!(saved[0].media, "media:abc.png");
        assert_eq!(saved[0].guild_name, "Den");
    }
}
