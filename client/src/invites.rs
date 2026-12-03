use crate::host::HostInfo;
use crate::protocol::{ClientMessage, Id};
use crate::state::{GatewayTx, SessionMode};

/// What a friend types into "Add a server" to reach this one, best first. A
/// loopback URL only works on the machine that dialled it, so it is never offered.
pub fn server_addresses(
    mode: &SessionMode,
    host: Option<&HostInfo>,
    resolved_share: Option<&str>,
) -> Vec<String> {
    match mode {
        SessionMode::Remote { server_url } => {
            let url = server_url.trim();
            (!is_loopback(url))
                .then(|| url.to_string())
                .into_iter()
                .collect()
        }
        SessionMode::ByCode { code, .. } => std::iter::once(code.trim().to_string())
            .chain(resolved_share.map(str::to_string))
            .collect(),
        SessionMode::SelfHost { .. } => host
            .map(|h| h.shortcode.iter().chain(h.share.iter()).cloned().collect())
            .unwrap_or_default(),
    }
}

/// The guild's standing code, as the invite dialog and guild settings ask on opening.
pub(crate) fn request(gateway: &GatewayTx, guild_id: Id) {
    gateway.send(ClientMessage::CreateInvite {
        guild_id,
        rotate: false,
        expires_in_secs: None,
        max_uses: None,
    });
}

/// The Access tab's Rotate: the old code stops working at once.
pub(crate) fn rotate(gateway: &GatewayTx, guild_id: Id) {
    gateway.send(ClientMessage::CreateInvite {
        guild_id,
        rotate: true,
        expires_in_secs: None,
        max_uses: None,
    });
}

/// "Copy invite message": both steps, once there is an address and a code.
pub(crate) fn message(
    name: &str,
    address: Option<&String>,
    code: Option<&String>,
) -> Option<String> {
    match (address, code) {
        (Some(address), Some(code)) => Some(crate::i18n::text(
            "Join {0} on Discordia:\n1. Add the server: {1}\n2. Join the guild with the invite code: {2}",
            &[name.to_string(), address.clone(), code.clone()],
        )),
        _ => None,
    }
}

fn is_loopback(url: &str) -> bool {
    let Some(host) = url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
    else {
        return false;
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote(url: &str) -> SessionMode {
        SessionMode::Remote {
            server_url: url.into(),
        }
    }

    #[test]
    fn a_remote_server_offers_the_address_it_was_dialled_at() {
        assert_eq!(
            server_addresses(&remote(" wss://app.discordia.world "), None, None),
            vec!["wss://app.discordia.world".to_string()]
        );
        assert_eq!(
            server_addresses(&remote("quic://abc@203.0.113.7:9001"), None, None),
            vec!["quic://abc@203.0.113.7:9001".to_string()]
        );
    }

    #[test]
    fn a_loopback_address_is_never_offered() {
        for url in [
            "ws://127.0.0.1:9000",
            "ws://localhost:9000",
            "ws://[::1]:9000",
        ] {
            assert!(
                server_addresses(&remote(url), None, None).is_empty(),
                "{url}"
            );
        }
    }

    #[test]
    fn a_code_is_offered_with_the_quic_address_it_resolved_to() {
        let mode = SessionMode::ByCode {
            rendezvous_url: "ws://rendezvous.discordia.world:7700".into(),
            code: "purple-fox-42".into(),
        };
        assert_eq!(
            server_addresses(&mode, None, None),
            vec!["purple-fox-42".to_string()]
        );
        assert_eq!(
            server_addresses(&mode, None, Some("quic://abc@203.0.113.7:9001")),
            vec![
                "purple-fox-42".to_string(),
                "quic://abc@203.0.113.7:9001".to_string()
            ]
        );
    }
}
