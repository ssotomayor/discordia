//! Anyone can send an app an install notice, so the address in it is an
//! attacker's choice until the host's Ready proves otherwise.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use crate::protocol::{self, QuicShare};

const MAX_ADDRESS: usize = 2048;
const MAX_QUIC_ADDRS: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Quic(QuicShare),
    Socket {
        url: String,
        host: String,
        port: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vetted {
    pub target: Target,
    /// What the host signs logins against, and what names it here: one
    /// server however its address is spelled.
    pub origin: String,
}

/// `quic://key@addrs` with the key, or `wss://` to a host name. Addresses a
/// stranger could aim at the app's own network are dropped unless
/// `allow_private`, and even then `ws://` only reaches loopback (trap 15).
pub fn vet(raw: &str, allow_private: bool) -> Result<Vetted, String> {
    let raw = raw.trim();
    if raw.len() > MAX_ADDRESS {
        return Err("the address is too long".into());
    }
    if let Some(share) = protocol::parse_quic_share(raw) {
        return vet_quic(share, allow_private);
    }
    let url = url::Url::parse(raw).map_err(|e| format!("not an address: {e}"))?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err("an address carries no credentials".into());
    }
    let host = url.host().ok_or("the address names no host")?;
    let tls = match url.scheme() {
        "wss" | "https" => true,
        "ws" | "http" => false,
        other => return Err(format!("{other}:// is not a way to reach a host")),
    };
    let port = url
        .port_or_known_default()
        .ok_or("the address has no port")?;
    let name = match host {
        url::Host::Domain(name) => {
            let name = name.to_ascii_lowercase();
            if !tls && !is_loopback_name(&name) {
                return Err("ws:// travels in the clear; only loopback may use it".into());
            }
            if !allow_private && !is_public_name(&name) {
                return Err(format!("{name} is not a public host name"));
            }
            name
        }
        url::Host::Ipv4(ip) => vet_literal(IpAddr::V4(ip), tls, allow_private)?,
        url::Host::Ipv6(ip) => vet_literal(IpAddr::V6(ip), tls, allow_private)?,
    };
    let scheme = if tls { "wss" } else { "ws" };
    let host_part = if name.contains(':') {
        format!("[{name}]")
    } else {
        name.clone()
    };
    let url = format!("{scheme}://{host_part}:{port}/gateway");
    let origin = protocol::dial_origin(&url).ok_or("the address names no host")?;
    Ok(Vetted {
        target: Target::Socket {
            url,
            host: name,
            port,
        },
        origin,
    })
}

fn vet_literal(ip: IpAddr, tls: bool, allow_private: bool) -> Result<String, String> {
    if !allow_private {
        return Err("a wss:// address must name a host, not an IP address".into());
    }
    if !tls && !ip.is_loopback() {
        return Err("ws:// travels in the clear; only loopback may use it".into());
    }
    if ip.is_unspecified() || ip.is_multicast() {
        return Err(format!("{ip} is not a host"));
    }
    Ok(ip.to_string())
}

fn vet_quic(share: QuicShare, allow_private: bool) -> Result<Vetted, String> {
    share
        .key
        .parse::<iroh::EndpointId>()
        .map_err(|e| format!("the share string's key is not a host key: {e}"))?;
    let addrs: Vec<String> = share
        .addrs
        .iter()
        .filter(|a| quic_addr_allowed(a, allow_private))
        .take(MAX_QUIC_ADDRS)
        .cloned()
        .collect();
    if addrs.is_empty() {
        return Err("the share string names no address the app may dial".into());
    }
    let origin = protocol::quic_origin(&share.key);
    Ok(Vetted {
        target: Target::Quic(QuicShare {
            key: share.key,
            addrs,
        }),
        origin,
    })
}

/// A socket address, or the https relay that introduces the host.
fn quic_addr_allowed(raw: &str, allow_private: bool) -> bool {
    if let Ok(sock) = raw.parse::<SocketAddr>() {
        let ip = sock.ip();
        return sock.port() != 0
            && !ip.is_unspecified()
            && !ip.is_multicast()
            && (allow_private || is_public(ip));
    }
    let Ok(url) = url::Url::parse(raw) else {
        return false;
    };
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    match url.host() {
        Some(url::Host::Domain(name)) => {
            allow_private || is_public_name(&name.to_ascii_lowercase())
        }
        Some(url::Host::Ipv4(ip)) => allow_private || is_public(IpAddr::V4(ip)),
        Some(url::Host::Ipv6(ip)) => allow_private || is_public(IpAddr::V6(ip)),
        None => false,
    }
}

fn is_loopback_name(name: &str) -> bool {
    name == "localhost" || name.ends_with(".localhost")
}

/// A name that could be on the public internet. What it resolves to is
/// checked again at dial time (`resolve`); this only stops the obvious.
fn is_public_name(name: &str) -> bool {
    const LOCAL: &[&str] = &[
        ".localhost",
        ".local",
        ".internal",
        ".lan",
        ".home.arpa",
        ".intranet",
    ];
    let name = name.trim_end_matches('.');
    name.contains('.')
        && !is_loopback_name(name)
        && !LOCAL.iter().any(|suffix| name.ends_with(suffix))
}

/// Global unicast: what a stranger may make the app dial.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_public_v4(v4);
            }
            let s = v6.segments();
            let embeds_v4 = (s[0] == 0x64 && s[1] == 0xff9b) || s[..6] == [0, 0, 0, 0, 0, 0];
            if embeds_v4 {
                let o = v6.octets();
                return is_public_v4(Ipv4Addr::new(o[12], o[13], o[14], o[15]));
            }
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00
                || (s[0] & 0xffc0) == 0xfe80
                || (s[0] & 0xffc0) == 0xfec0
                || (s[0] == 0x2001 && s[1] == 0x0db8)
                || (s[0] == 0x2001 && s[1] < 0x0200)
                || s[0] == 0x2002
                || v6 == Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1))
        }
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        || ip.is_multicast()
        || a == 0
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (18..20).contains(&b))
        || a >= 240)
}

/// Resolved once, here, and the socket goes to an address this returned: a
/// second lookup inside the connector could answer with a private one.
pub(crate) async fn resolve(
    host: &str,
    port: u16,
    allow_private: bool,
) -> Result<Vec<SocketAddr>, String> {
    let found: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|e| format!("{host}: {e}"))?
        .collect();
    if found.is_empty() {
        return Err(format!("{host} resolves to nothing"));
    }
    if !allow_private && let Some(bad) = found.iter().find(|a| !is_public(a.ip())) {
        return Err(format!(
            "{host} resolves to {}, not a public address",
            bad.ip()
        ));
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> String {
        iroh::SecretKey::generate().public().to_string()
    }

    #[test]
    fn a_wss_host_name_is_accepted_and_named_by_its_origin() {
        let v = vet("wss://Chat.Example.org", false).unwrap();
        assert_eq!(v.origin, "chat.example.org:443");
        assert_eq!(
            v.target,
            Target::Socket {
                url: "wss://chat.example.org:443/gateway".into(),
                host: "chat.example.org".into(),
                port: 443,
            }
        );
        assert_eq!(
            vet("https://chat.example.org:8443/x", false)
                .unwrap()
                .origin,
            "chat.example.org:8443"
        );
    }

    #[test]
    fn ws_off_loopback_is_never_dialed_even_when_private_is_allowed() {
        for allow in [false, true] {
            assert!(vet("ws://chat.example.org", allow).is_err());
            assert!(vet("ws://192.168.1.4:7777", allow).is_err());
            assert!(vet("http://10.0.0.2", allow).is_err());
        }
        assert!(vet("ws://127.0.0.1:7777", false).is_err());
        assert!(vet("ws://127.0.0.1:7777", true).is_ok());
        assert!(vet("ws://localhost:7777", true).is_ok());
    }

    #[test]
    fn ip_literals_and_local_names_need_the_operator_to_opt_in() {
        for raw in [
            "wss://10.1.2.3",
            "wss://192.168.0.1:8443",
            "wss://172.16.5.5",
            "wss://169.254.169.254",
            "wss://100.64.0.1",
            "wss://[::1]",
            "wss://[fe80::1]",
            "wss://[fd00::1]",
            "wss://[::ffff:10.0.0.1]",
            "wss://8.8.8.8",
            "wss://localhost",
            "wss://printer.local",
            "wss://intranet",
            "wss://db.internal",
            "wss://0x7f.1",
        ] {
            assert!(vet(raw, false).is_err(), "{raw} must be refused");
        }
        assert!(vet("wss://10.1.2.3", true).is_ok());
        assert!(vet("wss://0.0.0.0", true).is_err());
    }

    #[test]
    fn junk_is_refused() {
        for raw in [
            "",
            "chat.example.org",
            "ftp://chat.example.org",
            "wss://user:pw@chat.example.org",
            "file:///etc/passwd",
            &format!("wss://{}.org", "a".repeat(3000)),
            "quic://notakey@1.2.3.4:5",
        ] {
            assert!(vet(raw, false).is_err(), "{raw:?} must be refused");
        }
    }

    #[test]
    fn a_share_string_keeps_its_key_and_only_addresses_a_stranger_may_aim_it_at() {
        let k = key();
        let raw = format!(
            "quic://{k}@192.168.1.5:4433;10.0.0.1:1;[fe80::1]:9;203.0.113.9:7;198.51.100.0:0;\
             93.184.216.34:4433;https://relay.example.org/;https://127.0.0.1/;http://relay.example.org/;\
             https://localhost/;garbage"
        );
        let v = vet(&raw, false).unwrap();
        assert_eq!(v.origin, protocol::quic_origin(&k));
        let Target::Quic(share) = v.target else {
            panic!("not quic")
        };
        assert_eq!(
            share.addrs,
            ["93.184.216.34:4433", "https://relay.example.org/"]
        );

        let v = vet(&raw, true).unwrap();
        let Target::Quic(share) = v.target else {
            panic!("not quic")
        };
        assert!(share.addrs.contains(&"192.168.1.5:4433".to_string()));
        assert!(!share.addrs.iter().any(|a| a.starts_with("http://")));
    }

    #[test]
    fn a_share_string_with_only_private_addresses_is_refused() {
        let raw = format!("quic://{}@192.168.1.5:4433;127.0.0.1:4433", key());
        assert!(vet(&raw, false).is_err());
        assert!(vet(&raw, true).is_ok());
        assert!(vet(&format!("quic://{}", key()), true).is_err());
    }

    #[test]
    fn public_means_global_unicast() {
        for ip in [
            "93.184.216.34",
            "2606:2800:220:1:248:1893:25c8:1946",
            "1.1.1.1",
        ] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "169.254.1.1",
            "100.100.100.100",
            "0.1.2.3",
            "255.255.255.255",
            "224.0.0.1",
            "240.0.0.1",
            "192.0.0.8",
            "198.18.0.1",
            "::1",
            "::",
            "fc00::1",
            "fe80::1",
            "fec0::1",
            "2001:db8::1",
            "::ffff:192.168.0.1",
            "64:ff9b::a00:1",
            "ff02::1",
            "2002::1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[tokio::test]
    async fn a_name_that_resolves_privately_is_refused_at_dial_time() {
        assert!(resolve("localhost", 443, false).await.is_err());
        assert!(!resolve("localhost", 443, true).await.unwrap().is_empty());
    }
}
