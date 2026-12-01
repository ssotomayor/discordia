use crate::protocol::Id;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MentionTap {
    pub account: String,
    /// The server's dial origin, as `push.json` and `Alert::Mention` spell it.
    pub origin: String,
    pub guild: Id,
    pub channel: Id,
    pub message: Id,
}

/// Held by the account until it lands. `launched` once a connection or a
/// switch was started for it, so a failed one is not started again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTap {
    pub tap: MentionTap,
    pub launched: bool,
}
