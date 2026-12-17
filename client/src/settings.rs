use serde::{Deserialize, Serialize};

use crate::identity::config_dir;

const FILE_VERSION: u32 = 1;

/// The rail's thickness in pixels, across a side dock or along a top/bottom one.
pub(crate) const RAIL_DEFAULT: u16 = 64;

fn default_rail_size() -> u16 {
    RAIL_DEFAULT
}

fn default_ui_size() -> u16 {
    100
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RememberedTextChannel {
    pub server: String,
    pub guild_id: crate::protocol::Id,
    pub channel_id: crate::protocol::Id,
}

/// A guild emoji the person chose to keep, under a name of their own, so a DM
/// can carry it. Its picture is copied to `emoji::saved_dir`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedEmoji {
    pub shortcode: String,
    pub image: String,
    pub guild_id: crate::protocol::Id,
    pub guild_name: String,
    /// Where a blob server holds the picture, once uploaded; the DM tag
    /// carries this instead of the bytes.
    #[serde(default)]
    pub blossom_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClientSettings {
    #[serde(default)]
    pub language: crate::i18n::Language,
    #[serde(default = "default_enabled")]
    pub show_mobile_presence: bool,
    pub theme: String,
    #[serde(default = "default_ui_size")]
    pub text_size_percent: u16,
    #[serde(default = "default_ui_size")]
    pub emoji_size_percent: u16,
    #[serde(default = "default_ui_size")]
    pub reaction_size_percent: u16,
    #[serde(default)]
    pub guild_order: Vec<crate::protocol::Id>,
    #[serde(default)]
    pub guild_lists_open: std::collections::BTreeMap<String, bool>,
    #[serde(default)]
    pub last_text_channels: Vec<RememberedTextChannel>,
    /// The guild rail's thickness in pixels, set by resizing it by hand.
    #[serde(default = "default_rail_size")]
    pub rail_size: u16,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default = "default_pattern")]
    pub pattern: String,
    pub background: Option<String>,
    pub background_dim: u8,
    /// Every one is browsed; a host publishes on `publish_rendezvous` alone.
    #[serde(default = "default_rendezvous_servers")]
    pub rendezvous_servers: Vec<String>,
    #[serde(default)]
    pub publish_rendezvous: Option<String>,

    #[serde(default)]
    pub dm_relays: Vec<String>,

    /// Peer pubkey → the second a conversation was last cleared. A watermark,
    /// not a tombstone: relays keep the events, so deleting can only mean
    /// "hide everything up to here", and a newer message reopens the chat.
    #[serde(default)]
    pub dm_cleared_at: Vec<(String, i64)>,

    /// Peer pubkey → the second of the newest message already read. Persisted
    /// because `AppState::dm_unread` is rebuilt from the relay replay on every
    /// launch, so a read that only lives in memory is undone by the next one.
    #[serde(default)]
    pub dm_read_at: Vec<(String, i64)>,

    /// Server origin → channel → ms of the newest message read there. Kept
    /// here and never on the server; Ready's `latest_messages` is compared
    /// against it.
    #[serde(default)]
    pub channel_read_at:
        std::collections::BTreeMap<String, std::collections::BTreeMap<crate::protocol::Id, i64>>,

    /// Author pubkey → seconds that author's clock runs ahead of ours.
    /// Persisted because the estimate is only measurable on a live message and
    /// the correction has to apply to the history the relays replay first.
    #[serde(default)]
    pub dm_clock_offset: Vec<(String, i64)>,

    #[serde(default)]
    pub dm_accepted: Vec<String>,
    #[serde(default)]
    pub dm_ignored: Vec<String>,
    /// The `p` entries of our kind 10000, so a blocked key stays out while the
    /// relays replay; the relay copy replaces it once it arrives.
    #[serde(default)]
    pub dm_blocked: Vec<String>,
    /// Nostr rumor IDs deleted by either participant. Persisted so replayed
    /// gift wraps do not resurrect messages that were deleted.
    #[serde(default)]
    pub dm_deleted_ids: Vec<String>,

    /// Chosen by right-click in a picker: what a DM, which has no guild and
    /// no gateway, may offer and send.
    #[serde(default)]
    pub saved_emoji: Vec<SavedEmoji>,
    /// Newest first: a unicode emoji, or `:code:` for a picture.
    #[serde(default)]
    pub recent_emoji: Vec<String>,
    /// The Blossom server saved emoji pictures go to, so a DM links them
    /// instead of carrying them. None: inline under budget. Not `blossom_server`:
    /// files saved that name as null, which would have hidden this default.
    #[serde(default = "default_emoji_blob_server")]
    pub emoji_blob_server: Option<String>,
    #[serde(default = "default_dm_blob_server")]
    pub dm_blob_server: Option<String>,
    /// Servers the person added beyond `blossom::PRESETS`.
    #[serde(default)]
    pub blob_servers: Vec<String>,

    /// Channels and whole guilds that should never ring. Personal and local:
    /// nothing about muting is sent to the server or seen by anyone else.
    #[serde(default)]
    pub muted_channels: Vec<crate::protocol::Id>,
    #[serde(default)]
    pub muted_guilds: Vec<crate::protocol::Id>,

    #[serde(default)]
    pub selected_input_device: Option<String>,
    #[serde(default)]
    pub selected_output_device: Option<String>,
    #[serde(default = "default_mic_sensitivity")]
    pub mic_sensitivity: u32,
    #[serde(default = "default_mic_volume")]
    pub mic_volume: u16,
    #[serde(default)]
    pub mic_processing: crate::mic_profile::Processing,
    #[serde(default)]
    pub mic_calibrations: Vec<crate::mic_profile::Calibration>,
    #[serde(default)]
    pub mic_custom_config: Option<crate::mic_profile::Config>,
    #[serde(default = "default_enabled")]
    pub auto_gain_control: bool,
    #[serde(default = "default_enabled")]
    pub noise_cancellation: bool,
    #[serde(default = "default_denoise_atten_lim_db")]
    pub denoise_atten_lim_db: u32,
    #[serde(default = "default_enabled")]
    pub bypass_system_audio_processing: bool,
    #[serde(default = "default_voice_bitrate_kbps")]
    pub voice_bitrate_kbps: u32,
    #[serde(default)]
    pub layout_cells: Vec<(String, [u32; 4])>,
    #[serde(default)]
    pub layout_free: Vec<(String, [f64; 4])>,
    #[serde(default)]
    pub stream_layout_cells: Vec<(String, [u32; 4])>,
    #[serde(default)]
    pub stream_layout_free: Vec<(String, [f64; 4])>,
    #[serde(default)]
    pub screen_preview_floating: bool,
    #[serde(default)]
    pub screen_preview_rect: Option<[f64; 4]>,
    #[serde(default = "default_screenshare_quality")]
    pub screenshare_quality: String,
    #[serde(default)]
    pub screenshare_fps: Option<u32>,
    #[serde(default)]
    pub screenshare_adaptive_quality: bool,
    #[serde(default)]
    pub screenshare_codec: crate::sysvideo::Codec,
    #[serde(default)]
    pub screenshare_encoder: crate::sysvideo::Encoder,
    #[serde(default = "default_enabled")]
    pub screenshare_gpu_preprocessing: bool,
    #[serde(default = "default_screenshare_audio")]
    pub screenshare_audio: bool,
    #[serde(default = "default_sfx_volume")]
    pub sfx_volume: u8,
    #[serde(default = "default_soundboard_volume")]
    pub soundboard_volume: u8,
    #[serde(default)]
    pub soundboard_favorites: std::collections::BTreeSet<crate::protocol::Id>,
    /// Person pubkey → playback percent, and who is muted for us. A key is the
    /// account, so what we chose for someone still applies next launch.
    #[serde(default)]
    pub user_volumes: Vec<(String, u32)>,
    #[serde(default)]
    pub user_muted: Vec<String>,
    #[serde(default)]
    pub stream_volumes: Vec<(String, u32)>,
    #[serde(default)]
    pub stream_muted: Vec<String>,
    #[serde(default)]
    pub camera_device_id: Option<String>,
    #[serde(default)]
    pub camera_device_label: Option<String>,
    #[serde(default)]
    pub camera_quality: crate::camera_quality::CameraQuality,

    /// Suppresses a guild's accent, which otherwise wins inside that guild
    /// because it is set on a descendant of the element yours is set on.
    /// Off by default: a guild's branding applying in its own rooms is the
    /// behaviour that existed, and this is the refusal, not the rule.
    #[serde(default)]
    pub keep_my_accent: bool,

    /// The Find a server page points at the Add server tile once; dismissing it or adding a server ends that.
    #[serde(default)]
    pub add_server_hint_done: bool,
    #[serde(default)]
    pub hide_channels_panel: bool,
    #[serde(default)]
    pub hide_members_panel: bool,
    #[serde(default)]
    pub hide_guild_banner: bool,

    /// A level that spans servers is a number only this machine can add up, so
    /// publishing it is how anyone else ever sees one. On by default because it
    /// carries no server names — see `nostr::xp`.
    #[serde(default = "default_publish_global_level")]
    pub publish_global_level: bool,

    #[serde(default = "default_enabled")]
    pub share_activity: bool,
    #[serde(default = "default_enabled")]
    pub detect_games: bool,
    /// Saved for platforms whose legacy Discord RPC integration is supported.
    #[serde(default = "default_discord_rpc")]
    pub discord_rpc_socket: bool,
    /// Executable to display name, for what the committed catalogue misses.
    #[serde(default)]
    pub detect_extra: Vec<(String, String)>,
    /// Opt-out for native tray toast alerts on platforms that run a tray icon.
    #[serde(default = "default_enabled")]
    pub tray_notifications: bool,
    /// Off: a DM alert names its sender only. Read from disk by the cold push path too.
    #[serde(default = "default_enabled")]
    pub dm_notification_text: bool,
}

fn default_publish_global_level() -> bool {
    true
}

pub fn default_screenshare_quality() -> String {
    if cfg!(target_os = "android") {
        "720"
    } else {
        "smooth"
    }
    .into()
}

fn default_screenshare_audio() -> bool {
    true
}

fn default_sfx_volume() -> u8 {
    70
}

pub const DEFAULT_SOUNDBOARD_VOLUME: u8 = 60;
/// Two rows of the emoji picker.
const RECENT_EMOJI: usize = 16;

fn default_soundboard_volume() -> u8 {
    DEFAULT_SOUNDBOARD_VOLUME
}

pub const DEFAULT_MIC_SENSITIVITY: u32 = 10;

fn default_mic_sensitivity() -> u32 {
    DEFAULT_MIC_SENSITIVITY
}

fn default_mic_volume() -> u16 {
    100
}

fn default_denoise_atten_lim_db() -> u32 {
    30
}

fn default_enabled() -> bool {
    true
}

fn default_discord_rpc() -> bool {
    crate::presence::ipc::discord_compatible_supported()
}

fn default_voice_bitrate_kbps() -> u32 {
    64
}

/// The bitrates a saved voice setting may resolve to. One place, so a value the
/// dialog offers cannot be clamped away by a loader keeping its own copy.
pub(crate) fn normalize_voice_bitrate(kbps: u32) -> u32 {
    match kbps {
        24 => 24,
        64 => 64,
        _ => 48,
    }
}

fn default_pattern() -> String {
    "dots".into()
}

pub fn default_rendezvous_url() -> String {
    crate::protocol::legacy::var("GROMI_RENDEZVOUS_URL")
        .unwrap_or_else(|_| "ws://rendezvous.discordia.world:7700".into())
}

fn default_emoji_blob_server() -> Option<String> {
    Some(crate::nostr::blossom::PRESETS[0].to_string())
}

/// The only preset that accepts encrypted blobs: the others answer 415 to
/// `application/octet-stream` (`measure_which_file_servers_take_encrypted_images`).
fn default_dm_blob_server() -> Option<String> {
    Some("https://blossom.yakihonne.com".into())
}

/// Servers that stopped answering, swapped for the default where a saved
/// setting still names one; otherwise every upload fails at connect.
const RETIRED_BLOB_SERVERS: [&str; 1] = ["https://nostr.download"];

fn retire_blob_servers(mut settings: ClientSettings) -> ClientSettings {
    let retired = |url: &Option<String>| {
        url.as_deref()
            .is_some_and(|url| RETIRED_BLOB_SERVERS.contains(&url))
    };
    settings
        .blob_servers
        .retain(|url| !RETIRED_BLOB_SERVERS.contains(&url.as_str()));
    if retired(&settings.emoji_blob_server) {
        settings.emoji_blob_server = default_emoji_blob_server();
    }
    if retired(&settings.dm_blob_server) {
        settings.dm_blob_server = default_dm_blob_server();
    }
    settings
}

/// A rendezvous serves plain `ws://` on 7700 (it must see real peer
/// addresses, so no TLS proxy); `wss://` is the exception, on 443.
pub const RENDEZVOUS_PORT: u16 = 7700;
pub const RENDEZVOUS_TLS_PORT: u16 = 443;

pub fn default_rendezvous_port(secure: bool) -> u16 {
    if secure {
        RENDEZVOUS_TLS_PORT
    } else {
        RENDEZVOUS_PORT
    }
}

/// How a rendezvous is shown: the host, and the port only when it is not the default,
/// so two rendezvous on one host still read differently.
pub fn rendezvous_label(url: &str) -> String {
    let Some(parts) = split_rendezvous(url) else {
        return url.to_string();
    };
    match parts.port {
        Some(port) if port != default_rendezvous_port(parts.secure.unwrap_or(false)) => {
            format!("{}:{port}", parts.host)
        }
        _ => parts.host,
    }
}

/// What someone typed or pasted, split into the parts they left out or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RendezvousParts {
    pub secure: Option<bool>,
    pub host: String,
    pub port: Option<u16>,
}

pub fn split_rendezvous(text: &str) -> Option<RendezvousParts> {
    let text = text.trim();
    let (secure, rest) = match text.split_once("://") {
        Some((scheme, rest)) => match scheme.to_ascii_lowercase().as_str() {
            "ws" | "http" => (Some(false), rest),
            "wss" | "https" => (Some(true), rest),
            _ => return None,
        },
        None => (None, text),
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
        let (addr, after) = v6.split_once(']')?;
        let port = match after.strip_prefix(':') {
            Some(p) => Some(p.parse().ok()?),
            None if after.is_empty() => None,
            None => return None,
        };
        (format!("[{addr}]"), port)
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) if !h.contains(':') => (h.to_string(), Some(p.parse().ok()?)),
            // A bare IPv6 address: every colon is the address's own.
            Some(_) => (format!("[{authority}]"), None),
            None => (authority.to_string(), None),
        }
    };
    let valid = !host.is_empty() && !host.contains(char::is_whitespace) && port != Some(0);
    valid.then_some(RendezvousParts { secure, host, port })
}

/// The one spelling of a rendezvous, so the same one is never browsed twice.
pub fn rendezvous_url(secure: bool, host: &str, port: u16) -> String {
    let scheme = if secure { "wss" } else { "ws" };
    let host = host.to_ascii_lowercase();
    if secure && port == RENDEZVOUS_TLS_PORT {
        format!("{scheme}://{host}")
    } else {
        format!("{scheme}://{host}:{port}")
    }
}

pub fn normalize_rendezvous(text: &str) -> Option<String> {
    let parts = split_rendezvous(text)?;
    let secure = parts.secure.unwrap_or(false);
    let port = parts.port.unwrap_or(default_rendezvous_port(secure));
    Some(rendezvous_url(secure, &parts.host, port))
}

/// Explicit parts of what was typed in the address box beat the other fields,
/// so a pasted `wss://…` is right even before it is split out.
pub(crate) fn compose_rendezvous(host: &str, secure: bool, port: &str) -> Option<String> {
    let parts = split_rendezvous(host)?;
    let secure = parts.secure.unwrap_or(secure);
    let port = match parts.port {
        Some(p) => p,
        None if port.trim().is_empty() => default_rendezvous_port(secure),
        None => port.trim().parse().ok().filter(|p| *p != 0)?,
    };
    Some(rendezvous_url(secure, &parts.host, port))
}

fn default_rendezvous_servers() -> Vec<String> {
    vec![default_rendezvous_url()]
}

impl Default for ClientSettings {
    fn default() -> Self {
        Self {
            language: crate::i18n::Language::System,
            show_mobile_presence: true,
            theme: "burrow".into(),
            text_size_percent: default_ui_size(),
            emoji_size_percent: default_ui_size(),
            reaction_size_percent: default_ui_size(),
            guild_order: Vec::new(),
            guild_lists_open: Default::default(),
            last_text_channels: Vec::new(),
            rail_size: default_rail_size(),
            channel_read_at: Default::default(),
            accent: None,
            pattern: default_pattern(),
            background: None,
            background_dim: 55,
            rendezvous_servers: default_rendezvous_servers(),
            publish_rendezvous: None,
            dm_relays: Vec::new(),
            dm_cleared_at: Vec::new(),
            dm_clock_offset: Vec::new(),
            dm_accepted: Vec::new(),
            dm_ignored: Vec::new(),
            dm_blocked: Vec::new(),
            dm_deleted_ids: Vec::new(),
            saved_emoji: Vec::new(),
            recent_emoji: Vec::new(),
            emoji_blob_server: default_emoji_blob_server(),
            dm_blob_server: default_dm_blob_server(),
            blob_servers: Vec::new(),
            dm_read_at: Vec::new(),
            muted_channels: Vec::new(),
            muted_guilds: Vec::new(),
            selected_input_device: None,
            selected_output_device: None,
            mic_sensitivity: default_mic_sensitivity(),
            mic_volume: default_mic_volume(),
            mic_processing: Default::default(),
            mic_calibrations: Vec::new(),
            mic_custom_config: None,
            auto_gain_control: default_enabled(),
            noise_cancellation: default_enabled(),
            bypass_system_audio_processing: default_enabled(),
            denoise_atten_lim_db: default_denoise_atten_lim_db(),
            voice_bitrate_kbps: default_voice_bitrate_kbps(),
            layout_cells: Vec::new(),
            layout_free: Vec::new(),
            stream_layout_cells: Vec::new(),
            stream_layout_free: Vec::new(),
            screen_preview_floating: false,
            screen_preview_rect: None,
            screenshare_quality: default_screenshare_quality(),
            screenshare_fps: None,
            screenshare_adaptive_quality: false,
            screenshare_codec: crate::sysvideo::Codec::default(),
            screenshare_encoder: crate::sysvideo::Encoder::default(),
            screenshare_gpu_preprocessing: default_enabled(),
            screenshare_audio: default_screenshare_audio(),
            sfx_volume: default_sfx_volume(),
            soundboard_volume: default_soundboard_volume(),
            soundboard_favorites: Default::default(),
            user_volumes: Vec::new(),
            user_muted: Vec::new(),
            stream_volumes: Vec::new(),
            stream_muted: Vec::new(),
            camera_device_id: None,
            camera_device_label: None,
            camera_quality: Default::default(),
            keep_my_accent: false,
            add_server_hint_done: false,
            hide_channels_panel: false,
            hide_members_panel: false,
            hide_guild_banner: false,
            publish_global_level: true,
            share_activity: default_enabled(),
            detect_games: default_enabled(),
            discord_rpc_socket: default_discord_rpc(),
            detect_extra: Vec::new(),
            tray_notifications: default_enabled(),
            dm_notification_text: default_enabled(),
        }
    }
}

impl ClientSettings {
    pub fn publish_rendezvous(&self) -> String {
        self.publish_rendezvous
            .as_ref()
            .filter(|url| self.rendezvous_servers.contains(url))
            .or(self.rendezvous_servers.first())
            .cloned()
            .unwrap_or_else(default_rendezvous_url)
    }

    /// The normalized address, or `None` when there is nothing to add.
    pub fn add_rendezvous(&mut self, url: &str) -> Option<String> {
        let url = normalize_rendezvous(url)?;
        if !self.rendezvous_servers.contains(&url) {
            self.rendezvous_servers.push(url.clone());
        }
        Some(url)
    }

    pub fn blob_server_choices(&self) -> Vec<String> {
        let mut out: Vec<String> = crate::nostr::blossom::PRESETS
            .iter()
            .map(|s| s.to_string())
            .collect();
        for url in self
            .blob_servers
            .iter()
            .chain(&self.emoji_blob_server)
            .chain(&self.dm_blob_server)
        {
            if !out.contains(url) {
                out.push(url.clone());
            }
        }
        out
    }

    /// `url` is already normalized; adding one selects it.
    pub fn add_blob_server(&mut self, url: String) {
        let preset = crate::nostr::blossom::PRESETS.contains(&url.as_str());
        if !preset && !self.blob_servers.contains(&url) {
            self.blob_servers.push(url.clone());
            self.blob_servers.truncate(8);
        }
        self.emoji_blob_server = Some(url);
    }

    pub fn remove_blob_server(&mut self, url: &str) {
        self.blob_servers.retain(|s| s != url);
        if self.emoji_blob_server.as_deref() == Some(url) {
            self.emoji_blob_server = default_emoji_blob_server();
        }
        if self.dm_blob_server.as_deref() == Some(url) {
            self.dm_blob_server = default_dm_blob_server();
        }
    }

    pub fn remove_rendezvous(&mut self, url: &str) {
        self.rendezvous_servers.retain(|s| s != url);
        if self.rendezvous_servers.is_empty() {
            self.rendezvous_servers.push(default_rendezvous_url());
        }
    }

    /// Clearing twice must keep the later mark, or the second delete would
    /// bring back everything the first one hid.
    pub fn clear_dm(&mut self, peer: &str, at: i64) {
        match self.dm_cleared_at.iter_mut().find(|(p, _)| p == peer) {
            Some(entry) => entry.1 = entry.1.max(at),
            None => self.dm_cleared_at.push((peer.to_string(), at)),
        }
    }

    pub fn delete_dm_message(&mut self, rumor_id: &str) {
        if !self.dm_deleted_ids.iter().any(|id| id == rumor_id) {
            self.dm_deleted_ids.push(rumor_id.to_string());
        }
    }

    /// Records an author's clock offset. Returns whether anything changed, so
    /// the caller can skip a file write for an estimate it already holds.
    pub fn set_clock_offset(&mut self, author: &str, offset: i64) -> bool {
        match self.dm_clock_offset.iter_mut().find(|(p, _)| p == author) {
            Some(entry) if entry.1 == offset => false,
            Some(entry) => {
                entry.1 = offset;
                true
            }
            None => {
                self.dm_clock_offset.push((author.to_string(), offset));
                true
            }
        }
    }

    pub fn note_emoji_used(&mut self, emoji: &str) {
        self.recent_emoji.retain(|e| e != emoji);
        self.recent_emoji.insert(0, emoji.to_string());
        self.recent_emoji.truncate(RECENT_EMOJI);
    }

    pub fn set_muted_channel(&mut self, channel_id: crate::protocol::Id, muted: bool) {
        set_membership(&mut self.muted_channels, channel_id, muted);
    }

    pub fn set_muted_guild(&mut self, guild_id: crate::protocol::Id, muted: bool) {
        set_membership(&mut self.muted_guilds, guild_id, muted);
    }

    /// Moves a read watermark forward. Returns whether anything changed, so the
    /// caller can skip a file write for the marks it already holds.
    pub fn mark_dm_read(&mut self, peer: &str, at: i64) -> bool {
        match self.dm_read_at.iter_mut().find(|(p, _)| p == peer) {
            Some(entry) if entry.1 >= at => false,
            Some(entry) => {
                entry.1 = at;
                true
            }
            None => {
                self.dm_read_at.push((peer.to_string(), at));
                true
            }
        }
    }
}

fn set_membership(list: &mut Vec<crate::protocol::Id>, id: crate::protocol::Id, present: bool) {
    match (present, list.iter().position(|x| *x == id)) {
        (true, None) => list.push(id),
        (false, Some(at)) => {
            list.remove(at);
        }
        _ => {}
    }
}

#[derive(Serialize, Deserialize)]
struct Stored {
    version: u32,
    settings: ClientSettings,
}

fn settings_path() -> std::path::PathBuf {
    config_dir().join("settings.json")
}

pub fn load_or_default() -> ClientSettings {
    let path = settings_path();
    let mut settings = match std::fs::read_to_string(&path) {
        Ok(content) => parse(&content).unwrap_or_else(|| {
            tracing::warn!(path = %path.display(), "settings file unreadable; starting from defaults");
            ClientSettings::default()
        }),
        Err(_) => ClientSettings::default(),
    };
    if let Some(theme) = retired_theme(&settings.theme) {
        tracing::info!(from = %settings.theme, to = theme, "saved theme was retired with the rename");
        settings.theme = theme.into();
        save(&settings);
    }
    settings
}

/// Discordia's themes and the Gromi ones that replaced them.
const RETIRED_THEMES: [(&str, &str); 2] = [("ember", "burrow"), ("daylight", "meadow")];

pub(crate) fn retired_theme(id: &str) -> Option<&'static str> {
    RETIRED_THEMES
        .iter()
        .find(|(old, _)| *old == id)
        .map(|(_, new)| *new)
}

/// One field that no longer parses costs that field, not the file: a whole-file
/// fallback reset every audio setting, and the next save wrote the defaults over them.
pub(crate) fn parse(content: &str) -> Option<ClientSettings> {
    use serde_json::Value;
    let stored: Value = serde_json::from_str(content).ok()?;
    if stored.get("version").and_then(Value::as_u64) != Some(u64::from(FILE_VERSION)) {
        return None;
    }
    let saved = stored.get("settings")?.as_object()?;
    if let Ok(settings) = serde_json::from_value::<ClientSettings>(Value::Object(saved.clone())) {
        return Some(retire_blob_servers(settings));
    }
    let mut merged = serde_json::to_value(ClientSettings::default())
        .ok()?
        .as_object()?
        .clone();
    for (field, value) in saved {
        let mut trial = merged.clone();
        trial.insert(field.clone(), value.clone());
        if serde_json::from_value::<ClientSettings>(Value::Object(trial.clone())).is_ok() {
            merged = trial;
        } else {
            tracing::warn!(%field, "a saved setting could not be read; it is back to its default");
        }
    }
    serde_json::from_value(Value::Object(merged))
        .ok()
        .map(retire_blob_servers)
}

/// The newest settings not yet written, per file. Every write takes from here
/// under one lock, so a background write can never land after a newer one.
static PENDING: std::sync::Mutex<
    Option<std::collections::HashMap<std::path::PathBuf, ClientSettings>>,
> = std::sync::Mutex::new(None);
static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn queue(path: &std::path::Path, settings: &ClientSettings) {
    PENDING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Default::default)
        .insert(path.to_path_buf(), settings.clone());
}

fn write_pending(path: &std::path::Path) {
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let next = PENDING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_mut()
        .and_then(|pending| pending.remove(path));
    if let Some(next) = next
        && let Err(e) = write_to(path, &next)
    {
        tracing::warn!(error = %e, "could not save settings");
    }
}

pub fn save(settings: &ClientSettings) {
    let path = settings_path();
    queue(&path, settings);
    write_pending(&path);
}

/// For a write a tap must not wait on: the file sync ran on the UI thread.
pub fn save_soon(settings: &ClientSettings) {
    let path = settings_path();
    queue(&path, settings);
    match tokio::runtime::Handle::try_current() {
        Ok(runtime) => {
            runtime.spawn_blocking(move || write_pending(&path));
        }
        Err(_) => write_pending(&path),
    }
}

/// For a process with no Activity, which has `dir` but no `config_dir` (trap 40).
pub fn save_in(dir: &std::path::Path, settings: &ClientSettings) -> Result<(), String> {
    write_to(&dir.join("settings.json"), settings)
}

fn write_to(path: &std::path::Path, settings: &ClientSettings) -> Result<(), String> {
    let stored = Stored {
        version: FILE_VERSION,
        settings: settings.clone(),
    };
    let content = serde_json::to_string_pretty(&stored).map_err(|e| e.to_string())?;
    crate::identity::write_private(path, &content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_retired_theme_is_mapped_and_saved_once() {
        let dir = crate::identity::test_config_dir();
        for (old, new) in RETIRED_THEMES {
            let saved = ClientSettings {
                theme: old.into(),
                ..ClientSettings::default()
            };
            save_in(&dir, &saved).unwrap();
            assert_eq!(load_or_default().theme, new);
            let on_disk = std::fs::read_to_string(dir.join("settings.json")).unwrap();
            assert_eq!(parse(&on_disk).unwrap().theme, new, "written back");
            assert_eq!(
                load_or_default().theme,
                new,
                "a second load changes nothing"
            );
            assert_eq!(
                std::fs::read_to_string(dir.join("settings.json")).unwrap(),
                on_disk
            );
        }
        assert_eq!(retired_theme("solarized"), None);
        assert_eq!(ClientSettings::default().theme, "burrow");
    }

    #[test]
    fn the_add_form_fills_in_what_was_left_out() {
        assert_eq!(
            compose_rendezvous("r.example", false, "7700").as_deref(),
            Some("ws://r.example:7700")
        );
        assert_eq!(
            compose_rendezvous("r.example", true, "").as_deref(),
            Some("wss://r.example")
        );
        assert_eq!(
            compose_rendezvous("wss://r.example:8443", false, "7700").as_deref(),
            Some("wss://r.example:8443")
        );
        assert_eq!(compose_rendezvous("r.example", false, "0"), None);
        assert_eq!(compose_rendezvous("", false, "7700"), None);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_background_write_never_lands_after_a_newer_one() {
        let _root = crate::identity::test_config_dir();
        for round in 0..20u16 {
            save_soon(&ClientSettings {
                mic_volume: round,
                ..Default::default()
            });
            save(&ClientSettings {
                mic_volume: 1000 + round,
                ..Default::default()
            });
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        assert_eq!(load_or_default().mic_volume, 1019);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn a_failed_atomic_replace_preserves_the_previous_settings() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = crate::identity::test_config_dir();
        let mut settings = ClientSettings {
            mic_volume: 45,
            ..Default::default()
        };
        save(&settings);
        let guard = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(3)
            .open(settings_path())
            .unwrap();
        settings.mic_volume = 95;
        save(&settings);
        assert_eq!(load_or_default().mic_volume, 45);
        drop(guard);
        save(&settings);
        assert_eq!(load_or_default().mic_volume, 95);
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        crate::identity::TEST_CONFIG_DIR.with(|dir| *dir.borrow_mut() = None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn recent_emoji_put_the_latest_first_without_repeats_and_stay_bounded() {
        let mut s = ClientSettings::default();
        for i in 0..20 {
            s.note_emoji_used(&format!(":e{i}:"));
        }
        s.note_emoji_used(":e10:");
        assert_eq!(s.recent_emoji.len(), RECENT_EMOJI);
        assert_eq!(s.recent_emoji[..2], [":e10:", ":e19:"]);
        assert_eq!(s.recent_emoji.iter().filter(|e| *e == ":e10:").count(), 1);
    }

    #[test]
    fn deleted_dm_messages_are_deduplicated() {
        let mut s = ClientSettings::default();
        s.delete_dm_message("rumor_123");
        s.delete_dm_message("rumor_123");
        assert_eq!(s.dm_deleted_ids, vec!["rumor_123"]);
    }

    #[test]
    fn legacy_sound_filters_are_ignored_without_resetting_volume() {
        let mut old = serde_json::to_value(ClientSettings::default()).unwrap();
        old["disabled_sound_categories"] = serde_json::json!(["messages", "stream_viewers"]);
        old["sfx_volume"] = serde_json::json!(37);
        let loaded: ClientSettings = serde_json::from_value(old).unwrap();
        assert_eq!(loaded.sfx_volume, 37);
        assert!(
            serde_json::to_value(loaded)
                .unwrap()
                .get("disabled_sound_categories")
                .is_none()
        );
    }

    #[test]
    fn a_rendezvous_is_listed_once_however_it_is_typed() {
        let mut s = ClientSettings {
            rendezvous_servers: vec!["ws://a.example:7700".into()],
            ..ClientSettings::default()
        };
        s.add_rendezvous(" http://A.example:7700/ ");
        s.add_rendezvous("a.example");
        s.add_rendezvous("https://b.example:443/discover");
        assert_eq!(s.add_rendezvous("  "), None);
        assert_eq!(
            s.rendezvous_servers,
            ["ws://a.example:7700", "wss://b.example"]
        );
    }

    #[test]
    fn a_bare_name_gets_the_rendezvous_defaults() {
        assert_eq!(
            normalize_rendezvous("192.168.0.61").as_deref(),
            Some("ws://192.168.0.61:7700")
        );
        assert_eq!(
            normalize_rendezvous("wss://r.example").as_deref(),
            Some("wss://r.example")
        );
        assert_eq!(
            normalize_rendezvous("wss://r.example:7700").as_deref(),
            Some("wss://r.example:7700")
        );
        assert_eq!(
            normalize_rendezvous("[::1]:9000").as_deref(),
            Some("ws://[::1]:9000")
        );
        assert_eq!(
            normalize_rendezvous("::1").as_deref(),
            Some("ws://[::1]:7700")
        );
    }

    #[test]
    fn nonsense_is_not_a_rendezvous() {
        for bad in [
            "",
            "ftp://x",
            "x:port",
            "x:0",
            "x:70000",
            "my server",
            "ws://",
        ] {
            assert_eq!(normalize_rendezvous(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_forgotten_publish_target_falls_back_to_the_first() {
        let mut s = ClientSettings {
            rendezvous_servers: vec!["ws://a".into(), "ws://b".into()],
            publish_rendezvous: Some("ws://b".into()),
            ..ClientSettings::default()
        };
        assert_eq!(s.publish_rendezvous(), "ws://b");
        s.remove_rendezvous("ws://b");
        assert_eq!(s.publish_rendezvous(), "ws://a");
    }

    #[test]
    fn emoji_go_to_a_blob_server_unless_turned_off() {
        let defaults = serde_json::to_value(ClientSettings::default()).unwrap();
        let mut old = defaults.clone();
        let fields = old.as_object_mut().unwrap();
        fields.remove("emoji_blob_server");
        fields.insert("blossom_server".into(), serde_json::Value::Null);
        assert_eq!(
            parse(&file(old)).unwrap().emoji_blob_server,
            default_emoji_blob_server()
        );
        let mut off = defaults;
        off["emoji_blob_server"] = serde_json::Value::Null;
        assert_eq!(parse(&file(off)).unwrap().emoji_blob_server, None);
    }

    #[test]
    fn a_saved_server_that_stopped_answering_falls_back_to_the_default() {
        let mut saved = serde_json::to_value(ClientSettings::default()).unwrap();
        saved["dm_blob_server"] = "https://nostr.download".into();
        saved["emoji_blob_server"] = "https://nostr.download".into();
        saved["blob_servers"] = serde_json::json!(["https://nostr.download", "https://b.example"]);
        let s = parse(&file(saved)).unwrap();
        assert_eq!(s.dm_blob_server, default_dm_blob_server());
        assert_eq!(s.emoji_blob_server, default_emoji_blob_server());
        assert_eq!(s.blob_servers, ["https://b.example"]);
    }

    #[test]
    fn an_added_blob_server_is_offered_selected_and_removable() {
        let mut s = ClientSettings::default();
        s.add_blob_server("https://blobs.example".into());
        assert_eq!(
            s.emoji_blob_server.as_deref(),
            Some("https://blobs.example")
        );
        assert_eq!(
            s.blob_server_choices().last().unwrap(),
            "https://blobs.example"
        );
        s.add_blob_server(crate::nostr::blossom::PRESETS[1].into());
        assert_eq!(s.blob_servers, ["https://blobs.example"]);
        s.add_blob_server("https://blobs.example".into());
        s.remove_blob_server("https://blobs.example");
        assert!(s.blob_servers.is_empty());
        assert_eq!(s.emoji_blob_server, default_emoji_blob_server());
    }

    #[test]
    fn microphone_defaults_and_legacy_settings_keep_unity_gain() {
        let defaults = ClientSettings::default();
        assert_eq!(defaults.mic_volume, 100);
        assert!(defaults.auto_gain_control);
        assert_eq!(defaults.mic_sensitivity, DEFAULT_MIC_SENSITIVITY);
        let mut old = serde_json::to_value(&defaults).unwrap();
        old.as_object_mut().unwrap().remove("mic_volume");
        assert_eq!(parse(&file(old)).unwrap().mic_volume, 100);
    }

    #[test]
    fn a_saved_voice_bitrate_survives_the_dialog_and_the_loader() {
        assert_eq!(normalize_voice_bitrate(24), 24);
        assert_eq!(normalize_voice_bitrate(48), 48);
        assert_eq!(normalize_voice_bitrate(64), 64);
        assert_eq!(normalize_voice_bitrate(96), 48);
    }

    #[test]
    fn microphone_processing_and_game_activity_defaults_preserve_saved_choices() {
        let fields = [
            "auto_gain_control",
            "noise_cancellation",
            "bypass_system_audio_processing",
            "share_activity",
            "show_mobile_presence",
            "detect_games",
        ];
        let defaults = serde_json::to_value(ClientSettings::default()).unwrap();
        let mut legacy = defaults.clone();
        let mut disabled = defaults.clone();
        for field in fields {
            assert_eq!(defaults[field], true);
            legacy.as_object_mut().unwrap().remove(field);
            disabled[field] = false.into();
        }
        let restored = serde_json::to_value(parse(&file(legacy)).unwrap()).unwrap();
        let saved = serde_json::to_value(parse(&file(disabled)).unwrap()).unwrap();
        for field in fields {
            assert_eq!(restored[field], true, "missing {field}");
            assert_eq!(saved[field], false, "saved {field}");
        }
    }

    #[test]
    fn discord_rpc_defaults_follow_platform_support_without_resetting_saved_preferences() {
        let defaults = serde_json::to_value(ClientSettings::default()).unwrap();
        assert_eq!(defaults["discord_rpc_socket"], default_discord_rpc());
        let mut legacy = defaults.clone();
        legacy.as_object_mut().unwrap().remove("discord_rpc_socket");
        assert_eq!(
            parse(&file(legacy)).unwrap().discord_rpc_socket,
            default_discord_rpc()
        );
        for enabled in [false, true] {
            let mut saved = defaults.clone();
            saved["discord_rpc_socket"] = enabled.into();
            assert_eq!(parse(&file(saved)).unwrap().discord_rpc_socket, enabled);
        }
    }

    fn file(settings: serde_json::Value) -> String {
        serde_json::json!({ "version": FILE_VERSION, "settings": settings }).to_string()
    }

    #[test]
    fn appearance_sizes_and_personal_guild_order_round_trip() {
        let settings = ClientSettings {
            text_size_percent: 120,
            emoji_size_percent: 200,
            reaction_size_percent: 70,
            guild_order: vec![uuid::Uuid::new_v4(), uuid::Uuid::new_v4()],
            guild_lists_open: [("remote:a".into(), false), ("remote:b".into(), true)].into(),
            ..ClientSettings::default()
        };
        let loaded = parse(&file(serde_json::to_value(&settings).unwrap())).unwrap();
        assert_eq!(loaded, settings);
    }

    #[test]
    fn soundboard_favorites_survive_reload_and_default_empty_for_old_settings() {
        let id = crate::protocol::Id::new_v4();
        let settings = ClientSettings {
            soundboard_favorites: [id].into_iter().collect(),
            ..Default::default()
        };
        let mut saved = serde_json::to_value(&settings).unwrap();
        assert_eq!(
            parse(&file(saved.clone())).unwrap().soundboard_favorites,
            settings.soundboard_favorites
        );
        saved
            .as_object_mut()
            .unwrap()
            .remove("soundboard_favorites");
        assert!(parse(&file(saved)).unwrap().soundboard_favorites.is_empty());
    }

    #[test]
    fn one_unreadable_field_does_not_cost_the_rest() {
        let mut good = serde_json::to_value(ClientSettings::default()).unwrap();
        good["noise_cancellation"] = true.into();
        good["mic_volume"] = 150.into();
        good["user_volumes"] = serde_json::json!([["abc", 40]]);
        // What serde_json writes for a NaN, and cannot read back as an f64.
        good["layout_free"] = serde_json::json!([["chat", [0.0, null, 1.0, 1.0]]]);
        let loaded = parse(&file(good)).expect("salvaged");
        assert!(loaded.noise_cancellation);
        assert_eq!(loaded.mic_volume, 150);
        assert_eq!(loaded.user_volumes, vec![("abc".to_string(), 40)]);
        assert!(
            loaded.layout_free.is_empty(),
            "only the broken field is dropped"
        );
    }

    #[test]
    fn a_file_written_before_a_field_existed_still_loads() {
        let mut old = serde_json::to_value(ClientSettings::default()).unwrap();
        for field in [
            "text_size_percent",
            "emoji_size_percent",
            "reaction_size_percent",
            "guild_order",
            "guild_lists_open",
        ] {
            old.as_object_mut().unwrap().remove(field);
        }
        old.as_object_mut().unwrap().remove("user_volumes");
        old.as_object_mut().unwrap().remove("screenshare_codec");
        old.as_object_mut().unwrap().remove("screenshare_encoder");
        old.as_object_mut()
            .unwrap()
            .remove("screenshare_gpu_preprocessing");
        old.as_object_mut()
            .unwrap()
            .remove("screenshare_adaptive_quality");
        old["auto_gain_control"] = false.into();
        let loaded = parse(&file(old)).expect("loads");
        assert_eq!(loaded.text_size_percent, 100);
        assert_eq!(loaded.emoji_size_percent, 100);
        assert_eq!(loaded.reaction_size_percent, 100);
        assert!(loaded.guild_order.is_empty());
        assert!(loaded.guild_lists_open.is_empty());
        assert!(!loaded.auto_gain_control);
        assert!(loaded.user_volumes.is_empty());
        assert_eq!(loaded.screenshare_codec, crate::sysvideo::Codec::Auto);
        assert_eq!(loaded.screenshare_encoder, crate::sysvideo::Encoder::Auto);
        assert!(loaded.screenshare_gpu_preprocessing);
        assert!(!loaded.screenshare_adaptive_quality);
    }

    #[test]
    fn screen_preparation_acceleration_persists_independently_of_the_video_encoder() {
        assert!(ClientSettings::default().screenshare_gpu_preprocessing);
        for encoder in [
            crate::sysvideo::Encoder::Auto,
            crate::sysvideo::Encoder::Gpu,
            crate::sysvideo::Encoder::Cpu,
        ] {
            for enabled in [true, false] {
                let settings = ClientSettings {
                    screenshare_encoder: encoder,
                    screenshare_gpu_preprocessing: enabled,
                    ..Default::default()
                };
                let loaded = parse(&file(serde_json::to_value(settings).unwrap())).unwrap();
                assert_eq!(loaded.screenshare_encoder, encoder);
                assert_eq!(loaded.screenshare_gpu_preprocessing, enabled);
            }
        }
    }

    #[test]
    fn a_rendezvous_reads_as_its_host_unless_its_port_is_unusual() {
        assert_eq!(
            rendezvous_label("ws://rendezvous.discordia.world:7700"),
            "rendezvous.discordia.world"
        );
        assert_eq!(rendezvous_label("wss://r.example"), "r.example");
        assert_eq!(rendezvous_label("wss://r.example:7700"), "r.example:7700");
        assert_eq!(
            rendezvous_label("ws://192.168.0.61:7800"),
            "192.168.0.61:7800"
        );
        assert_eq!(rendezvous_label("ws://[::1]:7700"), "[::1]");
    }
}
