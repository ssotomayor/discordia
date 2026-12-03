//! Per-watched-stream audio (the stream bar's mute and slider): this device's only.

use super::*;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct StreamAudio {
    pub pubkey: String,
    pub name: String,
    /// 0–200 %, 100 until set.
    pub volume: u32,
    pub muted: bool,
    /// Its share carries audio (`stream_has_audio`): without it the slider has nothing to set.
    pub has_audio: bool,
    /// What playback applies now: 0 when not watched, muted or deafened.
    /// A stream with no gain plays silent (trap 28's receivers).
    pub gain: f32,
}

#[uniffi::export]
impl Core {
    /// Every stream shared or watched in this session, with its level.
    pub async fn stream_audio(&self) -> Answer<Vec<StreamAudio>> {
        self.read(Vec::new(), |s, _| stream_audio(s)).await
    }

    pub async fn set_stream_volume(&self, pubkey: String, percent: u32) -> Answer<()> {
        self.run(move |inner| async move {
            crate::stream_audio::set_volume(&mut inner.state()?.write(), &pubkey, percent);
            Ok(())
        })
        .await
    }

    pub async fn set_stream_muted(&self, pubkey: String, muted: bool) -> Answer<()> {
        self.run(move |inner| async move {
            crate::stream_audio::set_muted(&mut inner.state()?.write(), &pubkey, muted);
            Ok(())
        })
        .await
    }
}

pub(crate) fn stream_audio(s: &AppState) -> Vec<StreamAudio> {
    crate::stream_audio::playback_gains(s, &[])
        .into_iter()
        .map(|(pubkey, gain)| StreamAudio {
            name: s.display_name(&pubkey),
            volume: s.stream_volumes.get(&pubkey).copied().unwrap_or(100),
            muted: s.stream_muted.contains(&pubkey),
            has_audio: s.stream_has_audio.contains(&pubkey),
            gain,
            pubkey,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_watched_stream_plays_at_its_own_level_and_a_muted_one_is_silent() {
        let mut s = AppState::empty();
        s.screen_viewing.watch("alice");
        crate::stream_audio::set_volume(&mut s, "alice", 900);
        let read = stream_audio(&s);
        assert_eq!((read[0].volume, read[0].gain), (200, 2.0));
        assert!(!read[0].has_audio);
        s.stream_has_audio
            .set(crate::stream_audio::Source::Voice, "alice#audio", true);
        assert!(stream_audio(&s)[0].has_audio);
        crate::stream_audio::set_muted(&mut s, "alice", true);
        let read = stream_audio(&s);
        assert!(read[0].muted && read[0].gain == 0.0);
        s.screen_viewing.unwatch("alice");
        assert!(stream_audio(&s).iter().all(|a| a.gain == 0.0));
    }
}
