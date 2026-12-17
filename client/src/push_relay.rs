use crate::protocol::push::DEFAULT_PUSH_RELAY;

pub const RELAY_URL_ENV: &str = "GROMI_PUSH_RELAY_URL";

/// Build-time default, overridable at run time like `GIPHY_API_KEY`.
pub fn relay_url() -> String {
    crate::protocol::legacy::var(RELAY_URL_ENV)
        .ok()
        .or_else(|| option_env!("GROMI_PUSH_RELAY_URL").map(str::to_owned))
        .map(|url| url.trim().trim_end_matches('/').to_owned())
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| DEFAULT_PUSH_RELAY.to_owned())
}
