use std::sync::Arc;

use tokio::sync::mpsc::UnboundedSender;

use crate::protocol::{ClientMessage, IceServer};
use crate::voice_session::VoiceCall;

pub enum VoiceCmd {
    ApplyMicrophone {
        config: crate::mic_profile::Config,
    },
    RetryNoiseCancellation,
    Connect {
        livekit_url: String,
        alternate_urls: Vec<String>,
        call: VoiceCall,
        report_tx: UnboundedSender<ClientMessage>,
        token: String,
        ice_servers: Vec<IceServer>,
    },
    /// `done` fires once the rooms are closed and the capture is stopped, so a
    /// caller that is about to drop this service can wait for it.
    Disconnect {
        done: Option<tokio::sync::oneshot::Sender<()>>,
    },
    ListDevices,
    SetDevices {
        input: Option<String>,
        output: Option<String>,
    },
    SetMute {
        muted: bool,
    },
    SetDeafen {
        deafened: bool,
    },
    SetBypassSystemProcessing {
        enabled: bool,
    },
    SetVoiceBitrate {
        kbps: u32,
    },
    SetStatsPolling {
        enabled: bool,
    },
    SetSystemAudio {
        enabled: bool,
        target: Option<crate::sysvideo::Target>,
    },
    SetScreenAudio {
        room: Option<(String, String)>,
    },
    SetScreenVideo {
        room: Option<(String, String)>,
        target: crate::sysvideo::Target,
        settings: crate::sysvideo::Settings,
    },
    #[cfg(any(target_os = "android", target_os = "windows"))]
    SetCamera {
        room: Option<(String, String)>,
        device: Option<String>,
        settings: crate::store::Store<crate::settings::ClientSettings>,
        gateway: crate::state::GatewayTx,
    },
    SetStreamVolume {
        pubkey: String,
        gain: f32,
    },
    SyncStreamWatches,
    SetUserVolume {
        pubkey: String,
        gain: f32,
    },
    SetSoundboardVolume {
        percent: u32,
    },
    PlaySound {
        pcm: Arc<[f32]>,
    },
}

#[derive(Clone)]
pub struct VoiceTx(pub UnboundedSender<VoiceCmd>);

impl VoiceTx {
    pub fn send(&self, cmd: VoiceCmd) {
        let _ = self.0.send(cmd);
    }
}
