use crate::protocol::AppInstallNotice;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingNotice {
    pub app: String,
    pub relays: Vec<String>,
    pub notice: AppInstallNotice,
    pub asked_at: i64,
}
