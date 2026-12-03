//! What a call panel adjusts for this device: how loud I am, and whom I hear.

use super::*;

#[uniffi::export]
impl Core {
    /// 0 to 200 percent: how loud others hear me.
    pub async fn mic_volume(&self) -> Answer<u32> {
        self.read(100, |s, _| u32::from(s.mic_volume)).await
    }

    pub async fn set_mic_volume(&self, percent: u32) -> Answer<()> {
        self.run(move |inner| async move {
            let (mut state, mut settings) = (inner.state()?, inner.settings()?);
            let volume = percent.min(200) as u16;
            crate::voice_controls::set_mic_volume(
                &mut state.write(),
                &mut settings.write(),
                volume,
            );
            crate::settings::save(&settings.peek());
            Ok(())
        })
        .await
    }

    /// I stop hearing them; they are not told. A guild call's mixer is told at once.
    pub async fn set_user_muted(&self, pubkey: String, muted: bool) -> Answer<()> {
        self.run(move |inner| async move {
            let state = inner.state()?;
            let voice = inner.route().ok().map(|(_, voice)| voice);
            crate::voice_controls::set_user_muted(state, voice.as_ref(), &pubkey, muted);
            Ok(())
        })
        .await
    }
}
