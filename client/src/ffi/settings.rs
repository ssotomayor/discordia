//! The settings Android shows (`settings_dialog.rs`, `settings_mobile.rs`): General,
//! Audio, App and Appearance. Each setter changes what the Dioxus control changes.

use super::*;
use crate::mic_profile::{Config, Profile};
use crate::service_task::Owner;
use crate::voice_cmd::{VoiceCmd, VoiceTx};

const NOT_A_COLOUR: &str = "That isn't a colour: use six hex digits, like #e0a06a.";
const UNKNOWN_THEME: &str = "That theme is not one of the app's.";
const UNKNOWN_PATTERN: &str = "That background is not one of the app's.";
const TOO_LARGE: &str = "Image too large (max 4 MB).";
const UNREADABLE: &str = "Couldn't read that file.";

/// `settings_dialog`'s General tab as Android shows it: mobile presence, the
/// notification toggles (the OS permission is the front end's) and the level.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GeneralSettings {
    pub show_mobile_presence: bool,
    /// This server applies a change only at the next connect.
    pub mobile_presence_next_connect: bool,
    pub notify_dms: bool,
    pub notify_mentions: bool,
    /// `dm_notification_text`: off, an alert says only who wrote.
    pub notification_text: bool,
    pub publish_global_level: bool,
    /// My cross-server total as published, self-reported (trap 20).
    pub global: Option<GlobalXp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MicProfile {
    Natural,
    Balanced,
    Noisy,
    Custom,
}

/// `mic_profile::Config`: `threshold` is the gate's peak, which `sensitivity_percent` shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct MicConfig {
    pub profile: MicProfile,
    pub echo: bool,
    pub high_pass: bool,
    pub gate: bool,
    pub voice_detection: bool,
    pub headphones: bool,
    pub threshold: u32,
    pub volume: u32,
    pub agc: bool,
    pub denoise: bool,
    pub suppression: u32,
}

/// A profile button, its label and description in the client's English.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MicProfileChoice {
    pub profile: MicProfile,
    pub label: String,
    pub description: String,
}

/// Audio → Microphone and Sound. Device lists fill once a voice service has
/// listed them (`refresh_audio_devices`); `disabled` while a call is dialling.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AudioSettings {
    pub mic: MicConfig,
    pub profiles: Vec<MicProfileChoice>,
    pub sensitivity_percent: u32,
    pub sensitivity_label: String,
    /// Echo cancellation on for speakers: the hint to use headphones shows.
    pub echo_hint: bool,
    pub inputs: Vec<String>,
    pub selected_input: Option<String>,
    pub outputs: Vec<String>,
    pub selected_output: Option<String>,
    pub active: bool,
    pub input_in_use: Option<String>,
    pub output_in_use: Option<String>,
    pub fallback_input: Option<String>,
    pub disabled: bool,
    /// Noise cancellation paused because no filter ran smoothly; `retry_noise_cancellation`.
    pub denoise_paused: bool,
    pub bypass_supported: bool,
    pub bypass: bool,
    pub bypass_error: Option<String>,
    pub voice_bitrate_kbps: u32,
    pub sfx_volume: u32,
    pub soundboard_volume: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct SizeBounds {
    pub min: u32,
    pub max: u32,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ThemeChoice {
    pub id: String,
    pub label: String,
    /// `#rrggbb`.
    pub swatch: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PatternChoice {
    pub id: String,
    pub label: String,
}

/// The appearance panel. A custom image hides the pattern; `background_image` has its bytes.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Appearance {
    pub theme: String,
    pub themes: Vec<ThemeChoice>,
    /// `#rrggbb`, or `None` for the theme's own.
    pub accent: Option<String>,
    pub keep_my_accent: bool,
    pub pattern: String,
    pub patterns: Vec<PatternChoice>,
    pub has_background: bool,
    /// 0 to 90 percent of black over the image.
    pub background_dim: u32,
    pub text_size: u32,
    pub emoji_size: u32,
    pub reaction_size: u32,
    pub text_bounds: SizeBounds,
    pub emoji_bounds: SizeBounds,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Diagnostics {
    pub version: String,
    pub log_path: String,
    /// Where calls are being recorded, while they are; never saved (a restart stops it).
    pub recording: Option<String>,
}

/// How protected a leg is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Seal {
    EndToEnd,
    InTransit,
    Local,
}

/// One row of "Where your data goes"; every string is the client's English.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ConnectionLeg {
    pub what: String,
    pub node: String,
    pub where_to: String,
    pub seal: Seal,
    pub note: String,
    pub holds_db: bool,
    pub travels: bool,
    pub via: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct YourConnection {
    pub you: String,
    pub database: String,
    pub legs: Vec<ConnectionLeg>,
    /// How the gateway is reached (`state::Transport`).
    pub transport: ConnectionTransport,
    /// In a call whose media key is held: voice is end-to-end encrypted.
    pub voice_sealed: bool,
    /// Self-hosting and listed in the rendezvous's public directory.
    pub listed_public: bool,
}

/// `state::Transport`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ConnectionTransport {
    /// A plain WebSocket to this machine.
    Loopback,
    /// QUIC straight to the host, keyed to it.
    Quic,
    /// QUIC carried by the rendezvous relay.
    QuicRelayed,
    /// TLS to a proxy in front of the gateway.
    Proxied,
}

#[uniffi::export]
impl Core {
    pub async fn general_settings(&self) -> Answer<GeneralSettings> {
        self.run(|inner| async move {
            let prefs = crate::push::device::preferences();
            let (Ok(state), Ok(settings)) = (inner.state(), inner.settings()) else {
                return Ok(general(
                    &AppState::empty(),
                    &ClientSettings::default(),
                    prefs,
                ));
            };
            let settings = settings.read();
            Ok(general(&state.read(), &settings, prefs))
        })
        .await
    }

    /// The session's effect sends it where the server takes it live.
    pub async fn set_show_mobile_presence(&self, on: bool) -> Answer<()> {
        self.change_settings(move |next| {
            next.show_mobile_presence = on;
            Ok(())
        })
        .await
    }

    /// The device re-registers with the relay; a failure is its English.
    pub async fn set_notify_dms(&self, on: bool) -> Answer<()> {
        self.run(move |_| async move { Ok(crate::push::device::set_dms(on).await?) })
            .await
    }

    pub async fn set_notify_mentions(&self, on: bool) -> Answer<()> {
        self.run(move |_| async move { Ok(crate::push::device::set_mentions(on).await?) })
            .await
    }

    pub async fn set_dm_notification_text(&self, on: bool) -> Answer<()> {
        self.change_settings(move |next| {
            next.dm_notification_text = on;
            Ok(())
        })
        .await
    }

    pub async fn set_publish_global_level(&self, on: bool) -> Answer<()> {
        self.change_settings(move |next| {
            next.publish_global_level = on;
            Ok(())
        })
        .await
    }

    pub async fn audio_settings(&self) -> Answer<AudioSettings> {
        self.read(audio(&AppState::empty(), &ClientSettings::default()), audio)
            .await
    }

    /// Asks the voice service for the devices; at Home one is started for settings.
    pub async fn refresh_audio_devices(&self) -> Answer<()> {
        self.run(|inner| async move {
            inner.settings_voice()?.send(VoiceCmd::ListDevices);
            Ok(())
        })
        .await
    }

    /// A profile button: its preset, or what calibration saved for this setup.
    pub async fn select_mic_profile(&self, profile: MicProfile) -> Answer<()> {
        self.run(move |inner| async move {
            let (state, settings, voice) =
                (inner.state()?, inner.settings()?, inner.settings_voice()?);
            let next = crate::audio_settings::chosen_profile(
                &state.peek(),
                &settings.peek(),
                mic_profile(profile),
            );
            crate::audio_settings::apply(state, settings, &voice, next, true);
            Ok(())
        })
        .await
    }

    /// Any control but the profile buttons and the listening select: the profile
    /// becomes Custom. A slider passes `settled` once released, which saves.
    pub async fn set_mic_config(&self, config: MicConfig, settled: bool) -> Answer<()> {
        self.run(move |inner| async move {
            let (state, settings, voice) =
                (inner.state()?, inner.settings()?, inner.settings_voice()?);
            let mut next = mic_config(config);
            next.processing.profile = Profile::Custom;
            crate::audio_settings::apply(state, settings, &voice, next, settled);
            Ok(())
        })
        .await
    }

    /// Listening with headphones turns echo cancellation off, speakers on; the profile stays.
    pub async fn set_mic_headphones(&self, headphones: bool) -> Answer<()> {
        self.run(move |inner| async move {
            let (state, settings, voice) =
                (inner.state()?, inner.settings()?, inner.settings_voice()?);
            let mut next = Config::from_state(&state.peek());
            next.processing.headphones = headphones;
            next.processing.echo = !headphones;
            crate::audio_settings::apply(state, settings, &voice, next, true);
            Ok(())
        })
        .await
    }

    /// The gate's peak a sensitivity slider position stands for.
    pub fn mic_threshold_for_percent(&self, percent: u32) -> u32 {
        crate::features::voice::meter_pct_to_peak(percent)
    }

    /// `None` is the system default.
    pub async fn select_input_device(&self, name: Option<String>) -> Answer<()> {
        self.run(move |inner| async move {
            let voice = inner.settings_voice()?;
            let input = name.filter(|n| !n.is_empty());
            crate::audio_settings::select_input(inner.state()?, inner.settings()?, &voice, input);
            Ok(())
        })
        .await
    }

    pub async fn select_output_device(&self, name: Option<String>) -> Answer<()> {
        self.run(move |inner| async move {
            let voice = inner.settings_voice()?;
            let output = name.filter(|n| !n.is_empty());
            crate::audio_settings::select_output(inner.state()?, inner.settings()?, &voice, output);
            Ok(())
        })
        .await
    }

    /// 24, 48 or 64; anything else is the nearest the panel offers.
    pub async fn set_voice_bitrate_kbps(&self, kbps: u32) -> Answer<()> {
        self.run(move |inner| async move {
            let voice = inner.settings_voice()?;
            crate::audio_settings::set_bitrate(inner.state()?, inner.settings()?, &voice, kbps);
            Ok(())
        })
        .await
    }

    /// Messages, calls and interface sounds, 0 to 100; saved once `settled`.
    pub async fn set_sfx_volume(&self, percent: u32, settled: bool) -> Answer<()> {
        self.run(move |inner| async move {
            let mut settings = inner.settings()?;
            let mut next = settings.read().clone();
            next.sfx_volume = percent.min(100) as u8;
            settings.set(next);
            if settled {
                crate::settings::save(&settings.read());
            }
            Ok(())
        })
        .await
    }

    /// Only what I hear, 0 to 100; saved once `settled`.
    pub async fn set_soundboard_volume(&self, percent: u32, settled: bool) -> Answer<()> {
        self.run(move |inner| async move {
            let (state, settings, voice) =
                (inner.state()?, inner.settings()?, inner.settings_voice()?);
            crate::audio_settings::set_soundboard_volume(state, settings, &voice, percent);
            if settled {
                crate::settings::save(&settings.read());
            }
            Ok(())
        })
        .await
    }

    /// "Test app sound": the saved volume, on the chosen output.
    pub async fn preview_app_sound(&self) -> Answer<()> {
        self.run(|inner| async move {
            let settings = inner.settings()?;
            let saved = settings.read();
            crate::native_sounds::configure(saved.sfx_volume, saved.selected_output_device.clone());
            crate::native_sounds::preview("call-connected");
            Ok(())
        })
        .await
    }

    pub async fn retry_noise_cancellation(&self) -> Answer<()> {
        self.run(|inner| async move {
            let voice = inner.settings_voice()?;
            crate::audio_settings::retry_denoise(inner.state()?, &voice);
            Ok(())
        })
        .await
    }

    pub async fn set_bypass_system_audio_processing(&self, on: bool) -> Answer<()> {
        self.run(move |inner| async move {
            let voice = inner.settings_voice()?;
            crate::audio_settings::set_bypass(inner.state()?, inner.settings()?, &voice, on);
            Ok(())
        })
        .await
    }

    pub async fn appearance(&self) -> Answer<Appearance> {
        self.read(appearance(&ClientSettings::default()), |_, settings| {
            appearance(settings)
        })
        .await
    }

    pub async fn set_theme(&self, id: String) -> Answer<()> {
        self.change_settings(move |next| {
            if !crate::themes::THEMES.iter().any(|t| t.id == id) {
                return Err(UNKNOWN_THEME.into());
            }
            next.theme = id;
            Ok(())
        })
        .await
    }

    /// `#rrggbb`, as the colour picker gives it; `None` is the theme's own.
    pub async fn set_accent(&self, hex: Option<String>) -> Answer<()> {
        let accent = hex.map(|h| accent(&h)).transpose()?;
        self.change_settings(move |next| {
            next.accent = accent;
            Ok(())
        })
        .await
    }

    /// Guilds that set their own accent are ignored (trap 21).
    pub async fn set_keep_my_accent(&self, on: bool) -> Answer<()> {
        self.change_settings(move |next| {
            next.keep_my_accent = on;
            Ok(())
        })
        .await
    }

    /// A tile also drops a custom image.
    pub async fn set_pattern(&self, id: String) -> Answer<()> {
        self.change_settings(move |next| {
            if !crate::appearance_settings::BACKGROUND_TILES
                .iter()
                .any(|(tile, _, _)| *tile == id)
            {
                return Err(UNKNOWN_PATTERN.into());
            }
            next.pattern = id;
            next.background = None;
            Ok(())
        })
        .await
    }

    /// A picture file the front end picked, at most 4 MB, kept as the panel keeps it.
    pub async fn set_background_image(&self, path: String) -> Answer<()> {
        self.run(move |inner| async move {
            let read = tokio::task::spawn_blocking(move || std::fs::read(path))
                .await
                .map_err(|_| CoreError::from(UNREADABLE))?;
            let background = background_data_url(&read.map_err(|_| UNREADABLE)?)?;
            let mut settings = inner.settings()?;
            let mut next = settings.read().clone();
            next.background = Some(background);
            settings.set(next.clone());
            crate::settings::save(&next);
            Ok(())
        })
        .await
    }

    pub async fn background_image(&self) -> Answer<Option<Vec<u8>>> {
        self.read(None, |_, settings| {
            settings
                .background
                .as_deref()
                .and_then(|data| crate::chat_image::data_url_bytes(data).ok())
        })
        .await
    }

    pub async fn remove_background(&self) -> Answer<()> {
        self.change_settings(|next| {
            next.background = None;
            Ok(())
        })
        .await
    }

    pub async fn set_background_dim(&self, percent: u32) -> Answer<()> {
        self.change_settings(move |next| {
            next.background_dim = percent.min(90) as u8;
            Ok(())
        })
        .await
    }

    pub async fn set_text_size_percent(&self, percent: u32) -> Answer<()> {
        self.size(crate::appearance_settings::SizeKind::Text, percent)
            .await
    }

    pub async fn set_emoji_size_percent(&self, percent: u32) -> Answer<()> {
        self.size(crate::appearance_settings::SizeKind::Emoji, percent)
            .await
    }

    pub async fn set_reaction_size_percent(&self, percent: u32) -> Answer<()> {
        self.size(crate::appearance_settings::SizeKind::Reaction, percent)
            .await
    }

    pub async fn reset_sizes(&self) -> Answer<()> {
        self.change_settings(|s| {
            s.text_size_percent = 100;
            s.emoji_size_percent = 100;
            s.reaction_size_percent = 100;
            Ok(())
        })
        .await
    }

    pub fn diagnostics(&self) -> Diagnostics {
        Diagnostics {
            version: crate::version::VERSION.to_string(),
            log_path: crate::devlog::path().display().to_string(),
            recording: crate::voice_record::folder().map(|d| d.display().to_string()),
        }
    }

    /// Until stopped or the app quits; returns the folder. Tell the people in the call.
    pub fn start_call_recording(&self) -> Answer<String> {
        Ok(crate::voice_record::start(None)?.display().to_string())
    }

    pub fn stop_call_recording(&self) {
        crate::voice_record::stop();
    }

    /// "Where your data goes", for the session in use; `None` at Home.
    pub async fn your_connection(&self) -> Answer<Option<YourConnection>> {
        self.run(|inner| async move {
            if inner.session.borrow().is_none() {
                return Ok(None);
            }
            Ok(Some(your_connection(&inner.state()?.read())))
        })
        .await
    }
}

impl Core {
    async fn size(&self, kind: crate::appearance_settings::SizeKind, percent: u32) -> Answer<()> {
        let value = percent.min(u32::from(u16::MAX)) as u16;
        self.change_settings(move |next| {
            kind.set(next, value);
            Ok(())
        })
        .await
    }
}

/// A voice service for the settings at Home, as `HomeView` keeps one; a session brings its own.
pub(super) type HomeVoice = RefCell<Option<(Owner, VoiceTx)>>;

impl Inner {
    pub(super) fn settings_voice(&self) -> Answer<VoiceTx> {
        if let Ok((_, voice)) = self.route() {
            return Ok(voice);
        }
        if let Some((_, voice)) = self.home_voice.borrow().as_ref() {
            return Ok(voice.clone());
        }
        let state = self.state()?;
        let owner = Owner::new();
        let voice = crate::service_task::owned_by(owner, || {
            VoiceTx(crate::features::voice::start_voice_service(state).0)
        });
        voice.send(VoiceCmd::ListDevices);
        *self.home_voice.borrow_mut() = Some((owner, voice.clone()));
        Ok(voice)
    }

    /// Before a session opens the devices.
    pub(super) fn cancel_home_voice(&self) -> Option<Owner> {
        let (owner, _) = self.home_voice.borrow_mut().take()?;
        crate::service_task::cancel_owned(owner);
        Some(owner)
    }

    /// When the account goes: its tasks end before the stores they write.
    pub(super) async fn stop_home_voice(&self) {
        let Some(owner) = self.cancel_home_voice() else {
            return;
        };
        let gone = async {
            while crate::service_task::running_owned(owner) > 0 {
                tokio::task::yield_now().await;
            }
        };
        let _ = tokio::time::timeout(Duration::from_secs(5), gone).await;
    }
}

pub(crate) fn general(
    s: &AppState,
    settings: &ClientSettings,
    prefs: crate::push::device::Preferences,
) -> GeneralSettings {
    let me = s.self_user.as_ref().map(|u| u.pubkey.as_str());
    GeneralSettings {
        show_mobile_presence: settings.show_mobile_presence,
        mobile_presence_next_connect: s.server_session() == ServerSession::Live
            && !s.server_mobile_presence_updates,
        notify_dms: prefs.dms,
        notify_mentions: prefs.mentions,
        notification_text: settings.dm_notification_text,
        publish_global_level: settings.publish_global_level,
        global: me.and_then(|me| s.global_xp.get(me)).map(|g| GlobalXp {
            xp: g.xp,
            servers: g.servers,
        }),
    }
}

pub(super) fn profile_of(p: Profile) -> MicProfile {
    match p {
        Profile::Natural => MicProfile::Natural,
        Profile::Balanced => MicProfile::Balanced,
        Profile::Noisy => MicProfile::Noisy,
        Profile::Custom => MicProfile::Custom,
    }
}

fn mic_profile(p: MicProfile) -> Profile {
    match p {
        MicProfile::Natural => Profile::Natural,
        MicProfile::Balanced => Profile::Balanced,
        MicProfile::Noisy => Profile::Noisy,
        MicProfile::Custom => Profile::Custom,
    }
}

pub(crate) fn mic_record(c: Config) -> MicConfig {
    MicConfig {
        profile: profile_of(c.processing.profile),
        echo: c.processing.echo,
        high_pass: c.processing.high_pass,
        gate: c.processing.gate,
        voice_detection: c.processing.voice_detection,
        headphones: c.processing.headphones,
        threshold: c.threshold,
        volume: u32::from(c.volume),
        agc: c.agc,
        denoise: c.denoise,
        suppression: c.suppression,
    }
}

pub(crate) fn mic_config(c: MicConfig) -> Config {
    Config {
        processing: crate::mic_profile::Processing {
            profile: mic_profile(c.profile),
            echo: c.echo,
            high_pass: c.high_pass,
            gate: c.gate,
            voice_detection: c.voice_detection,
            headphones: c.headphones,
        },
        threshold: c.threshold,
        volume: c.volume.min(u32::from(u16::MAX)) as u16,
        agc: c.agc,
        denoise: c.denoise,
        suppression: c.suppression,
    }
    .normalized()
}

pub(crate) fn audio(s: &AppState, settings: &ClientSettings) -> AudioSettings {
    let config = Config::from_state(s);
    let used = crate::audio_settings::in_use(s);
    AudioSettings {
        mic: mic_record(config),
        profiles: Profile::ALL
            .iter()
            .map(|p| MicProfileChoice {
                profile: profile_of(*p),
                label: p.label().to_string(),
                description: p.description().to_string(),
            })
            .collect(),
        sensitivity_percent: crate::features::voice::peak_to_meter_pct(config.threshold),
        sensitivity_label: crate::features::voice::peak_to_db_label(config.threshold),
        echo_hint: !config.processing.headphones && config.processing.echo,
        inputs: s.available_input_devices.clone(),
        selected_input: s.selected_input_device.clone(),
        outputs: s.available_output_devices.clone(),
        selected_output: s.selected_output_device.clone(),
        active: used.active,
        input_in_use: used.input,
        output_in_use: used.output,
        fallback_input: used.fallback,
        disabled: crate::audio_settings::reconnecting(s),
        denoise_paused: s.denoise_fallback.is_some(),
        bypass_supported: crate::rawmic::supported(),
        bypass: s.bypass_system_audio_processing,
        bypass_error: s.mic_bypass_error.clone(),
        voice_bitrate_kbps: s.voice_bitrate_kbps,
        sfx_volume: u32::from(settings.sfx_volume),
        soundboard_volume: s.soundboard_volume,
    }
}

pub(crate) fn appearance(settings: &ClientSettings) -> Appearance {
    use crate::appearance_settings::SizeKind;
    let bounds = |kind: SizeKind| {
        let (min, max) = kind.bounds();
        SizeBounds {
            min: u32::from(min),
            max: u32::from(max),
        }
    };
    Appearance {
        theme: settings.theme.clone(),
        themes: crate::themes::THEMES
            .iter()
            .map(|t| ThemeChoice {
                id: t.id.to_string(),
                label: t.label.to_string(),
                swatch: t.swatch.to_string(),
            })
            .collect(),
        accent: settings.accent.clone(),
        keep_my_accent: settings.keep_my_accent,
        pattern: settings.pattern.clone(),
        patterns: crate::appearance_settings::BACKGROUND_TILES
            .iter()
            .map(|(id, label, _)| PatternChoice {
                id: id.to_string(),
                label: label.to_string(),
            })
            .collect(),
        has_background: settings.background.is_some(),
        background_dim: u32::from(settings.background_dim),
        text_size: u32::from(SizeKind::Text.get(settings)),
        emoji_size: u32::from(SizeKind::Emoji.get(settings)),
        reaction_size: u32::from(SizeKind::Reaction.get(settings)),
        text_bounds: bounds(SizeKind::Text),
        emoji_bounds: bounds(SizeKind::Emoji),
    }
}

/// The accent picker's value, checked as the guild palette checks one.
pub(crate) fn accent(hex: &str) -> Answer<String> {
    let hex = hex.trim().to_ascii_lowercase();
    crate::accent_color::Color::parse(&hex)
        .map(|_| hex)
        .ok_or_else(|| NOT_A_COLOUR.into())
}

/// The bytes as the panel keeps them: a data URL under its 4 MB limit.
pub(crate) fn background_data_url(bytes: &[u8]) -> Answer<String> {
    if bytes.len() > crate::appearance_settings::MAX_BACKGROUND_BYTES {
        return Err(TOO_LARGE.into());
    }
    let mime = image::guess_format(bytes)
        .map(|f| f.to_mime_type())
        .unwrap_or("image/png");
    Ok(crate::chat_image::data_url(mime, bytes))
}

pub(crate) fn your_connection(s: &AppState) -> YourConnection {
    use crate::topology_legs::Seal as S;
    let t = crate::topology_legs::topology(s);
    YourConnection {
        you: t.you.to_string(),
        database: t.db_line.to_string(),
        legs: t
            .legs
            .into_iter()
            .map(|leg| ConnectionLeg {
                what: leg.what.to_string(),
                node: leg.node.to_string(),
                where_to: leg.where_to,
                seal: match leg.seal {
                    S::EndToEnd => Seal::EndToEnd,
                    S::InTransit => Seal::InTransit,
                    S::Local => Seal::Local,
                },
                note: leg.note,
                holds_db: leg.holds_db,
                travels: leg.travels,
                via: leg.via,
            })
            .collect(),
        transport: match s.transport {
            crate::state::Transport::Loopback => ConnectionTransport::Loopback,
            crate::state::Transport::Quic => ConnectionTransport::Quic,
            crate::state::Transport::QuicRelayed => ConnectionTransport::QuicRelayed,
            crate::state::Transport::Proxied => ConnectionTransport::Proxied,
        },
        voice_sealed: crate::topology_legs::voice_sealed(s),
        listed_public: crate::topology_legs::listed_public(s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mic_config_survives_the_trip_and_is_held_in_bounds() {
        let c = Config::from_settings(&ClientSettings::default());
        assert_eq!(mic_config(mic_record(c)), c);
        let mut wild = mic_record(c);
        wild.volume = 900;
        wild.suppression = 1;
        let held = mic_config(wild);
        assert_eq!((held.volume, held.suppression), (200, 6));
    }

    #[test]
    fn the_audio_panel_reads_the_state_the_voice_service_keeps() {
        let mut s = AppState::empty();
        s.available_input_devices = vec!["Mic A".into()];
        s.selected_input_device = Some("Mic B".into());
        s.voice_bitrate_kbps = 64;
        let read = audio(&s, &ClientSettings::default());
        assert_eq!(read.inputs, ["Mic A"]);
        assert_eq!(read.selected_input.as_deref(), Some("Mic B"));
        assert_eq!(read.voice_bitrate_kbps, 64);
        assert_eq!(read.profiles.len(), 4);
        assert!(!read.active && !read.disabled);
        assert_eq!(
            read.sensitivity_percent,
            crate::features::voice::peak_to_meter_pct(read.mic.threshold)
        );
    }

    #[test]
    fn an_accent_is_six_hex_digits() {
        assert_eq!(accent(" #E0A06A ").unwrap(), "#e0a06a");
        for bad in ["", "#fff", "e0a06a", "#e0a06a; color:red"] {
            assert!(accent(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_appearance_panel_offers_the_apps_themes_and_tiles() {
        let mut settings = ClientSettings::default();
        crate::appearance_settings::SizeKind::Text.set(&mut settings, 500);
        let read = appearance(&settings);
        assert_eq!(read.themes.len(), crate::themes::THEMES.len());
        assert!(read.patterns.iter().any(|p| p.id == "none"));
        assert_eq!(read.text_size, read.text_bounds.max);
        assert!(!read.has_background);
    }

    #[test]
    fn a_background_is_kept_under_its_limit_with_its_type() {
        let png = crate::chat_image::data_url_bytes(
            "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==",
        )
        .unwrap();
        assert!(
            background_data_url(&png)
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        let huge = vec![0u8; crate::appearance_settings::MAX_BACKGROUND_BYTES + 1];
        assert!(
            matches!(background_data_url(&huge), Err(CoreError::Failed { detail }) if detail == TOO_LARGE)
        );
    }

    #[test]
    fn the_connection_names_every_leg_with_its_seal() {
        let s = AppState::empty();
        let read = your_connection(&s);
        assert!(
            read.legs
                .iter()
                .any(|l| l.node == "Nostr relays" && l.seal == Seal::EndToEnd)
        );
        assert!(
            read.legs
                .iter()
                .any(|l| !l.travels && l.seal == Seal::Local)
        );
        assert!(!read.voice_sealed && !read.listed_public);
        let mut relayed = AppState::empty();
        relayed.transport = crate::state::Transport::QuicRelayed;
        assert_eq!(
            your_connection(&relayed).transport,
            ConnectionTransport::QuicRelayed
        );
    }

    #[test]
    fn general_reads_my_own_published_level_only() {
        let mut s = AppState::empty();
        s.self_user = Some(crate::protocol::User {
            pubkey: "me".into(),
            username: "me".into(),
        });
        s.global_xp.insert(
            "me".into(),
            crate::nostr::xp::GlobalXp {
                xp: 1200,
                servers: 3,
            },
        );
        s.global_xp.insert(
            "pat".into(),
            crate::nostr::xp::GlobalXp { xp: 9, servers: 1 },
        );
        let prefs = crate::push::device::Preferences {
            dms: true,
            mentions: false,
        };
        let read = general(&s, &ClientSettings::default(), prefs);
        assert_eq!(
            read.global,
            Some(GlobalXp {
                xp: 1200,
                servers: 3
            })
        );
        assert!(read.notify_dms && !read.notify_mentions);
    }
}
