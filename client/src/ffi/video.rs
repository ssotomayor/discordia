//! Cameras, screen shares and the video a media strip draws, through the voice bar's
//! functions. `attach_sink` is Rust only: a `Surface` cannot cross UniFFI.

use super::*;
use crate::video_viewer::{FrameSink, SinkId, Tile, Tiles, VideoKind as Kind};

const NOT_IN_VOICE: &str = "Not in a voice channel.";
const NO_SUCH_QUALITY: &str = "That screen share quality is not available here.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum VideoKind {
    Camera,
    Screen,
}

impl From<VideoKind> for Kind {
    fn from(kind: VideoKind) -> Self {
        match kind {
            VideoKind::Camera => Kind::Camera,
            VideoKind::Screen => Kind::Screen,
        }
    }
}

impl From<Kind> for VideoKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Camera => VideoKind::Camera,
            Kind::Screen => VideoKind::Screen,
        }
    }
}

/// One camera or screen of someone in my call.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct VideoTile {
    pub pubkey: String,
    pub name: String,
    pub kind: VideoKind,
    pub is_self: bool,
    /// Watching a screen or a camera, as `toggle_watch_screen`/`toggle_watch_camera` set it.
    pub watching: bool,
    /// The SFU is sending it to this device; frames reach a surface only while one is attached.
    pub has_track: bool,
    pub stalled: bool,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub frames: u64,
    /// `previewStats`' codes: `waiting-video`, `receiver-network`, `sender-encoder`, …
    pub health: Option<String>,
    /// `sender` or `receiver`: who lowered the layer this device receives.
    pub quality: Option<String>,
    /// A screen's watchers in its call, by name (`screen_viewer_names`); empty for a camera.
    pub viewers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CameraDevice {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ScreenQuality {
    pub id: String,
    pub label: String,
    pub hint: String,
}

/// What the media strip and its buttons show.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Video {
    pub tiles: Vec<VideoTile>,
    pub camera_on: bool,
    pub camera_starting: bool,
    pub camera_available: bool,
    pub camera_device: Option<String>,
    pub camera_height: u32,
    pub camera_fps: u32,
    pub sharing: bool,
    pub share_available: bool,
    pub share_quality: String,
    pub share_audio: bool,
    /// What the next or live share captures (`selected_capture_settings`).
    pub share_width: u32,
    pub share_height: u32,
    pub share_fps: u32,
    /// The last error the call's media reported, in the client's English.
    pub error: Option<String>,
}

#[uniffi::export]
impl Core {
    pub async fn video(&self) -> Answer<Video> {
        self.run(|inner| async move {
            let tiles = inner
                .session
                .borrow()
                .as_ref()
                .map(|live| live.viewer().tiles())
                .unwrap_or_default();
            let (Ok(state), Ok(settings)) = (inner.state(), inner.settings()) else {
                return Ok(video(
                    &AppState::empty(),
                    &ClientSettings::default(),
                    &tiles,
                ));
            };
            let settings = settings.read();
            Ok(video(&state.read(), &settings, &tiles))
        })
        .await
    }

    /// The voice bar's camera button: a camera on or starting stops, else it starts
    /// on the saved device and quality (the front end's setup screen sets them first).
    pub async fn toggle_camera(&self) -> Answer<()> {
        self.run(|inner| async move {
            let (state, settings, gateway) = (inner.state()?, inner.settings()?, inner.gateway()?);
            let (on, in_call) = {
                let s = state.peek();
                (
                    s.camera.is_on() || s.camera.is_starting(),
                    s.voice.channel_id().is_some(),
                )
            };
            if !on && !in_call {
                return Err(NOT_IN_VOICE.into());
            }
            crate::camera_control::toggle_camera(state, settings, &gateway, !on);
            Ok(())
        })
        .await
    }

    /// The settings' camera picker; an empty id is the system default.
    pub async fn set_camera_device(&self, id: String) -> Answer<()> {
        self.run(move |inner| async move {
            let (state, settings) = (inner.state()?, inner.settings()?);
            let gateway = inner.gateway_or_home();
            crate::camera_control::select_device(state, settings, &gateway, id);
            Ok(())
        })
        .await
    }

    /// 480, 720 or 1080 lines at 15, 30 or 60 FPS; anything else is the default.
    pub async fn set_camera_quality(&self, height: u32, fps: u32) -> Answer<()> {
        self.run(move |inner| async move {
            let mut settings = inner.settings()?;
            let mut next = settings.read().clone();
            next.camera_quality = crate::camera_quality::CameraQuality {
                height,
                fps,
                capture_width: None,
            }
            .normalized();
            crate::settings::save(&next);
            settings.set(next);
            Ok(())
        })
        .await
    }

    /// The cameras last found; asks again, and `changed()` follows when the list moves.
    pub async fn camera_devices(&self) -> Answer<Vec<CameraDevice>> {
        self.run(|inner| async move {
            let state = inner.state()?;
            crate::camera_control::refresh_cameras(state);
            Ok(camera_devices(&state.read()))
        })
        .await
    }

    /// The presets this platform offers (720, balanced and crisp on Android).
    pub async fn screen_qualities(&self) -> Answer<Vec<ScreenQuality>> {
        Ok(screen_qualities())
    }

    pub async fn set_screen_quality(&self, preset: String) -> Answer<()> {
        if !crate::features::screen_capture::screen_quality_supported(&preset)
            || !known_preset(&preset)
        {
            return Err(NO_SUCH_QUALITY.into());
        }
        self.run(move |inner| async move {
            crate::features::screen_capture::set_quality(inner.settings()?, preset);
            Ok(())
        })
        .await
    }

    /// The voice bar's share button, with the quality and sound the picker would save.
    pub async fn toggle_screen_share(&self, preset: String, with_audio: bool) -> Answer<()> {
        self.run(move |inner| async move {
            let (state, settings) = (inner.state()?, inner.settings()?);
            inner.gateway()?;
            let sharing = state.peek().screen_share.is_live();
            if !sharing {
                if state.peek().voice.channel_id().is_none() {
                    return Err(NOT_IN_VOICE.into());
                }
                if !crate::features::screen_capture::screen_quality_supported(&preset)
                    || !known_preset(&preset)
                {
                    return Err(NO_SUCH_QUALITY.into());
                }
                if settings.read().screenshare_quality != preset {
                    crate::features::screen_capture::set_quality(settings, preset);
                }
                if settings.read().screenshare_audio != with_audio {
                    crate::features::screen_capture::set_share_audio(settings, with_audio);
                }
            }
            crate::features::screen_capture::press_share(state, settings, sharing);
            Ok(())
        })
        .await
    }

    /// Whether the strip is on screen: hidden, nothing is decoded (`setMediaPanelVisibility`).
    pub async fn set_video_visible(&self, visible: bool) -> Answer<()> {
        self.run(move |inner| async move {
            if let Some(live) = inner.session.borrow().as_ref() {
                live.viewer().set_visible(visible);
            }
            Ok(())
        })
        .await
    }
}

/// For the JNI entry that wraps a Kotlin `Surface`. Posted to the core thread (trap 44)
/// and waited for, so never called from there; the sink then lives until `detach_sink`.
pub fn attach_sink(
    core: &Core,
    pubkey: String,
    kind: VideoKind,
    sink: Box<dyn FrameSink>,
) -> Answer<SinkId> {
    on_core(core, move |inner| {
        let session = inner.session.borrow();
        let live = session.as_ref().ok_or(NO_SESSION)?;
        Ok(live.viewer().sinks().attach(&pubkey, kind.into(), sink))
    })
}

/// Once it returns, the sink is never called again.
pub fn detach_sink(core: &Core, id: SinkId) -> Answer<bool> {
    on_core(core, move |inner| {
        Ok(inner
            .session
            .borrow()
            .as_ref()
            .is_some_and(|live| live.viewer().sinks().detach(id)))
    })
}

/// The surface's size in pixels: a camera is asked for the layer its largest surface needs.
pub fn resize_sink(core: &Core, id: SinkId, width: u32, height: u32) -> Answer<()> {
    on_core(core, move |inner| {
        if let Some(live) = inner.session.borrow().as_ref() {
            live.viewer().sinks().resize(id, width, height);
        }
        Ok(())
    })
}

fn on_core<R: Send + 'static>(
    core: &Core,
    work: impl FnOnce(&Inner) -> Answer<R> + Send + 'static,
) -> Answer<R> {
    let (answer, answered) = std::sync::mpsc::sync_channel(1);
    let job: Job = Box::new(move |inner| {
        let _ = answer.send(work(&inner));
    });
    let posted = locked(&core.jobs)
        .as_ref()
        .is_some_and(|jobs| jobs.send(job).is_ok());
    if !posted {
        return Err(STOPPED.into());
    }
    answered.recv().unwrap_or_else(|_| Err(STOPPED.into()))
}

fn known_preset(id: &str) -> bool {
    crate::features::screen_capture::QUALITY_PRESETS
        .iter()
        .any(|(preset, _, _)| *preset == id)
}

pub(crate) fn screen_qualities() -> Vec<ScreenQuality> {
    crate::features::screen_capture::QUALITY_PRESETS
        .iter()
        .filter(|(id, _, _)| crate::features::screen_capture::screen_quality_supported(id))
        .map(|(id, label, hint)| ScreenQuality {
            id: id.to_string(),
            label: label.to_string(),
            hint: hint.to_string(),
        })
        .collect()
}

pub(crate) fn camera_devices(s: &AppState) -> Vec<CameraDevice> {
    s.available_cameras
        .iter()
        .map(|d| CameraDevice {
            id: d.id.clone(),
            label: d.label.clone(),
        })
        .collect()
}

/// Every camera and screen in my call, each with what this device receives of it:
/// cameras of whoever has one on, screens of whoever shares, mine included.
pub(crate) fn video(s: &AppState, settings: &ClientSettings, tiles: &Tiles) -> Video {
    let me = s.self_user.as_ref().map(|u| u.pubkey.as_str());
    let channel = s.voice.channel_id();
    let watched = s.screen_viewing.sharers();
    let sharers = channel.and_then(|c| s.screen_shares.get(&c));
    let mut out = Vec::new();
    for v in s
        .voice_states
        .iter()
        .filter(|v| channel.is_some() && v.channel_id == channel)
    {
        let pubkey = v.user_pubkey.as_str();
        let is_self = me == Some(pubkey);
        let camera = if is_self {
            s.camera.is_on()
        } else {
            v.camera_on
        };
        let screen = if is_self {
            s.screen_share.is_live()
        } else {
            sharers.is_some_and(|list| list.iter().any(|p| p == pubkey))
        };
        for (kind, shown, watching) in [
            (Kind::Camera, camera, s.cameras_watching.contains(pubkey)),
            (Kind::Screen, screen, watched.contains(pubkey)),
        ] {
            if !shown {
                continue;
            }
            let tile = tiles
                .get(&(pubkey.to_string(), kind))
                .cloned()
                .unwrap_or_default();
            out.push(tile_of(s, pubkey, kind, is_self, watching, &tile));
        }
    }
    let quality =
        crate::features::screen_capture::quality_for_platform(&settings.screenshare_quality);
    let camera = settings.camera_quality.normalized();
    let selected = crate::features::screen_capture::selected_capture_settings(settings);
    Video {
        tiles: out,
        camera_on: s.camera.is_on(),
        camera_starting: s.camera.is_starting(),
        camera_available: s.camera_capture_available,
        camera_device: crate::camera_control::resolve_device(
            &s.available_cameras,
            settings.camera_device_id.as_deref(),
            settings.camera_device_label.as_deref(),
        ),
        camera_height: camera.height,
        camera_fps: camera.fps,
        sharing: s.screen_share.is_live(),
        share_available: s.screen_capture_available || crate::sysvideo::supported(),
        share_quality: quality.to_string(),
        share_audio: settings.screenshare_audio,
        share_width: selected.width,
        share_height: selected.height,
        share_fps: selected.fps,
        error: s.error_toast.clone(),
    }
}

fn tile_of(
    s: &AppState,
    pubkey: &str,
    kind: Kind,
    is_self: bool,
    watching: bool,
    tile: &Tile,
) -> VideoTile {
    let text = |t: &str| (!t.is_empty()).then(|| t.to_string());
    VideoTile {
        pubkey: pubkey.to_string(),
        name: s.display_name(pubkey),
        kind: kind.into(),
        is_self,
        watching,
        has_track: tile.subscribed,
        stalled: tile.stalled,
        width: tile.size.map(|(w, _)| w),
        height: tile.size.map(|(_, h)| h),
        fps: tile.fps,
        frames: tile.frames,
        health: text(tile.health_reason),
        quality: text(tile.quality_reason),
        viewers: match kind {
            Kind::Screen => s.screen_viewer_names(pubkey),
            Kind::Camera => Vec::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::VoiceState;

    fn in_call(pubkey: &str, channel: Id, camera: bool) -> VoiceState {
        VoiceState {
            user_pubkey: pubkey.into(),
            guild_id: Id::from_u128(1),
            channel_id: Some(channel),
            camera_on: camera,
            muted: false,
            deafened: false,
            speaking: false,
            screen_sharing: false,
            screen_watching: Vec::new(),
            camera_watching: Vec::new(),
        }
    }

    #[test]
    fn the_strip_lists_cameras_and_shares_in_my_call_with_what_this_device_receives() {
        let channel = Id::from_u128(7);
        let mut s = AppState::empty();
        s.self_user = Some(crate::protocol::User {
            pubkey: "me".into(),
            username: "Me".into(),
        });
        s.voice.force_channel(Some(channel));
        s.voice_states = vec![
            in_call("me", channel, false),
            in_call("alice", channel, true),
            in_call("bob", channel, false),
            in_call("elsewhere", Id::from_u128(8), true),
        ];
        s.screen_shares.insert(channel, vec!["bob".into()]);
        s.screen_viewing.watch("bob");
        s.cameras_watching.insert("alice".into());
        let mut tiles = Tiles::new();
        tiles.insert(
            ("alice".into(), Kind::Camera),
            Tile {
                subscribed: true,
                frames: 42,
                size: Some((640, 360)),
                fps: Some(30.0),
                ..Tile::default()
            },
        );
        tiles.insert(
            ("bob".into(), Kind::Screen),
            Tile {
                health_reason: "waiting-video",
                stalled: true,
                ..Tile::default()
            },
        );
        let v = video(&s, &ClientSettings::default(), &tiles);
        let summary: Vec<_> = v
            .tiles
            .iter()
            .map(|t| (t.pubkey.as_str(), t.kind, t.watching, t.has_track))
            .collect();
        assert_eq!(
            summary,
            [
                ("alice", VideoKind::Camera, true, true),
                ("bob", VideoKind::Screen, true, false),
            ]
        );
        assert_eq!(
            (v.tiles[0].width, v.tiles[0].height, v.tiles[0].frames),
            (Some(640), Some(360), 42)
        );
        assert!(v.tiles[1].stalled);
        assert_eq!(v.tiles[1].health.as_deref(), Some("waiting-video"));
        assert!(!v.camera_on && !v.sharing);

        let _ = s.camera.on(crate::state::CameraEvent::Started);
        let v = video(&s, &ClientSettings::default(), &tiles);
        assert!(v.camera_on);
        assert!(
            v.tiles
                .iter()
                .any(|t| t.is_self && t.kind == VideoKind::Camera),
            "my own camera is a tile, drawn through the SFU like anyone's"
        );
        s.voice.force_channel(None);
        assert!(
            video(&s, &ClientSettings::default(), &tiles)
                .tiles
                .is_empty()
        );
    }

    #[test]
    fn the_offered_screen_qualities_are_the_platforms() {
        let ids: Vec<_> = screen_qualities().into_iter().map(|q| q.id).collect();
        if cfg!(target_os = "android") {
            assert_eq!(ids, ["720", "balanced", "crisp"]);
        } else {
            assert_eq!(
                ids.len(),
                crate::features::screen_capture::QUALITY_PRESETS.len()
            );
        }
        assert!(!known_preset("8k"));
    }
}
