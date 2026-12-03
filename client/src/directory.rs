//! The rendezvous directory: who is listed, and how a row reads it.

use crate::protocol::rendezvous::DiscoverEntry;

pub(crate) const HOST_STALE_AFTER_SECS: u64 = 45;

/// The rendezvous drops a host at 60s, so a listed entry can already be gone;
/// saying *when* it last answered lets the reader judge that themselves.
pub(crate) fn freshness(idle_secs: u64) -> (String, bool) {
    match idle_secs {
        0..=25 => ("active now".to_string(), true),
        s if s < HOST_STALE_AFTER_SECS => (format!("active {s}s ago"), true),
        s if s < 3600 => (format!("quiet {}m", s / 60), false),
        s => (format!("quiet {}h", s / 3600), false),
    }
}

pub(crate) async fn discover(rendezvous: &str) -> Result<Vec<DiscoverEntry>, String> {
    let url = format!("{}/discover", ws_to_http(rendezvous));
    reqwest::Client::new()
        .get(&url)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
        .map_err(|e| format!("fetch: {e}"))?
        .json::<Vec<DiscoverEntry>>()
        .await
        .map_err(|e| format!("decode: {e}"))
}

/// Every host is reached over encrypted QUIC; what differs is whether it
/// has an address of its own or only the relay to be introduced through.
pub(crate) fn direct(entry: &DiscoverEntry) -> bool {
    entry
        .transport_addrs
        .iter()
        .any(|a| a.parse::<std::net::SocketAddr>().is_ok())
}

fn ws_to_http(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("wss://") {
        format!("https://{rest}")
    } else if let Some(rest) = url.strip_prefix("ws://") {
        format!("http://{rest}")
    } else {
        url.to_string()
    }
}
