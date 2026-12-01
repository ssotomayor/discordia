use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Incoming,
    Switching,
    Ringing,
    Connecting,
    Connected,
    Reconnecting,
}

impl Phase {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Incoming => "Incoming voice call",
            Self::Switching => "Leaving voice channel…",
            Self::Ringing => "Calling…",
            Self::Connecting => "Connecting…",
            Self::Connected => "Voice call connected",
            Self::Reconnecting => "Reconnecting…",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallView {
    pub call_id: Uuid,
    pub peer: String,
    pub phase: Phase,
    pub microphone_error: Option<String>,
}
