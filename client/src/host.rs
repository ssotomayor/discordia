use std::net::{IpAddr, Ipv4Addr, SocketAddr};

#[cfg(feature = "selfhost")]
mod run;
#[cfg(feature = "selfhost")]
pub use run::{HostHandle, start_self_host};
/// What a self-host session watches for the connections its server holds.
#[cfg(feature = "selfhost")]
pub type HostMonitor = discordia_server::GatewayShutdown;
#[cfg(not(feature = "selfhost"))]
pub use no_host::{HostHandle, HostMonitor};

/// A build without `selfhost` never holds a server, so these cannot be made;
/// the session code keeps one shape either way (#450).
#[cfg(not(feature = "selfhost"))]
mod no_host {
    use discordia_gateway_common::host::{HostConnection, HostUpdate};

    pub enum HostHandle {}

    impl HostHandle {
        pub fn connection_monitor(&self) -> Option<HostMonitor> {
            match *self {}
        }

        pub fn take_updates(&mut self) -> Option<tokio::sync::mpsc::UnboundedReceiver<HostUpdate>> {
            match *self {}
        }
    }

    #[derive(Clone)]
    pub enum HostMonitor {}

    impl HostMonitor {
        pub fn connections(&self) -> Vec<HostConnection> {
            match *self {}
        }
    }
}

use crate::portmap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reachability {
    LoopbackOnly,
    LanOnly {
        reason: String,
    },
    Direct {
        method: &'static str,
        media: bool,
        note: Option<&'static str>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostInfo {
    pub offered_routes: Vec<discordia_gateway_common::host::GatewayRoute>,
    pub connections: Vec<discordia_gateway_common::host::HostConnection>,
    pub gateway_addr: SocketAddr,
    pub livekit_url: String,
    /// Plain WebSocket, loopback only: what this machine's own client dials.
    pub local_url: String,
    /// `quic://key@addrs` — what a friend types. Absent when nobody but this
    /// machine may connect.
    pub share: Option<String>,
    pub voice_bundled: bool,
    pub voice_reason: String,
    pub shortcode: Option<String>,
    pub publish_error: Option<String>,
    pub listed_public: bool,
    pub reachability: Reachability,
}

/// Where a session's calls go. One per session, not per caller: a room lives
/// on one SFU, so everyone in a channel must be handed the same one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SfuPlan {
    Bundled,
    Shared(String),
}

/// This machine pays for its own calls whenever friends can reach its media
/// ports, directly or through a TURN relay the rendezvous offers; the
/// rendezvous's SFU is for the host nobody outside can reach any other way.
pub fn sfu_plan(reachability: &Reachability, shared_offer: Option<&str>, relay: bool) -> SfuPlan {
    match (reachability, shared_offer, relay) {
        (_, None, _) => SfuPlan::Bundled,
        (Reachability::Direct { media: true, .. }, Some(_), _) => SfuPlan::Bundled,
        (_, Some(_), true) => SfuPlan::Bundled,
        (_, Some(url), false) => SfuPlan::Shared(url.to_string()),
    }
}

/// `turn:host:port?transport=udp` → `host:port`: a TURN server answers STUN
/// too, so the relay doubles as the SFU's address discovery.
pub fn stun_target(turn_urls: &[String]) -> Option<String> {
    turn_urls.iter().find_map(|url| {
        let rest = url
            .strip_prefix("turn:")
            .or_else(|| url.strip_prefix("stun:"))?;
        let rest = rest.split('?').next()?;
        (!rest.is_empty()).then(|| rest.to_string())
    })
}

fn apply_manual_mapping(
    mapped: &mut Option<portmap::Mapped>,
    reachability: &mut Reachability,
    manual: Option<portmap::Mapped>,
) {
    if let Some(manual) = manual
        && mapped
            .as_ref()
            .is_none_or(|m| !m.quic && !m.media.available())
    {
        *reachability = Reachability::Direct {
            method: "manual forwarding",
            media: manual.media.available(),
            note: manual.media_note,
        };
        *mapped = Some(manual);
    }
}

pub fn public_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            !crate::protocol::is_private_ip(ip.into())
                && !ip.is_unspecified()
                && !ip.is_multicast()
                && !ip.is_broadcast()
        }
        IpAddr::V6(ip) => (ip.segments()[0] & 0xe000) == 0x2000,
    }
}

fn local_ipv4() -> Option<Ipv4Addr> {
    match local_ip_address::local_ip().ok()? {
        IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_unspecified() => Some(v4),
        _ => None,
    }
}

/// The relay this client registers at, so a phone on its own host is reachable.
/// A URL the server refuses turns push off rather than the server.
#[cfg(test)]
mod sfu_tests {
    use super::*;

    fn automatic_mapping(quic: bool, media: bool, hairpin: bool) -> portmap::Mapped {
        portmap::Mapped {
            method: "UPnP-IGD",
            public_ip: "203.0.113.5".parse().unwrap(),
            media: portmap::MediaMapping {
                signaling: media,
                udp: media,
                tcp: media,
            },
            quic,
            quic_port: 19001,
            quic_ip: "203.0.113.5".parse().unwrap(),
            hairpin,
            media_note: Some("no hairpin NAT"),
        }
    }

    fn unverified_manual_mapping() -> portmap::Mapped {
        portmap::Mapped {
            method: "manual forwarding",
            public_ip: "198.51.100.9".parse().unwrap(),
            media: portmap::MediaMapping {
                signaling: true,
                udp: true,
                tcp: true,
            },
            quic: true,
            quic_port: 9001,
            quic_ip: "198.51.100.9".parse().unwrap(),
            hairpin: false,
            media_note: Some("manual signaling probe failed"),
        }
    }

    #[test]
    fn a_stale_manual_address_cannot_replace_a_router_granted_chat_endpoint() {
        for media in [false, true] {
            let automatic = automatic_mapping(true, media, false);
            let mut mapped = Some(automatic.clone());
            let mut reach = Reachability::Direct {
                method: automatic.method,
                media: false,
                note: automatic.media_note,
            };
            apply_manual_mapping(&mut mapped, &mut reach, Some(unverified_manual_mapping()));
            let selected = mapped.unwrap();
            assert_eq!(selected.public_ip, automatic.public_ip);
            assert_eq!(selected.quic_port, 19001);
            assert!(matches!(
                reach,
                Reachability::Direct {
                    method: "UPnP-IGD",
                    media: false,
                    ..
                }
            ));
        }
    }

    #[test]
    fn manual_address_remains_available_when_automatic_mapping_is_unusable() {
        for automatic in [None, Some(automatic_mapping(false, false, false))] {
            let mut mapped = automatic;
            let mut reach = Reachability::LanOnly {
                reason: "automatic failed".into(),
            };
            let manual = unverified_manual_mapping();
            apply_manual_mapping(&mut mapped, &mut reach, Some(manual.clone()));
            let selected = mapped.unwrap();
            assert_eq!(selected.public_ip, manual.public_ip);
            assert_eq!(selected.quic_port, 9001);
            assert!(matches!(
                reach,
                Reachability::Direct {
                    method: "manual forwarding",
                    media: true,
                    ..
                }
            ));
        }
    }

    #[test]
    fn ipv6_candidates_exclude_local_only_and_multicast_addresses() {
        for ip in [
            "::",
            "::1",
            "fe80::1",
            "fd00::1",
            "ff02::1",
            "::ffff:192.168.0.1",
        ] {
            assert!(!public_address(ip.parse().unwrap()), "{ip}");
        }
        assert!(public_address("2800:810::123".parse().unwrap()));
    }

    #[test]
    fn the_host_carries_calls_whenever_friends_can_reach_it() {
        let direct = Reachability::Direct {
            method: "UPnP",
            media: true,
            note: None,
        };
        assert_eq!(
            sfu_plan(&direct, Some("ws://shared"), false),
            SfuPlan::Bundled
        );
        assert_eq!(
            sfu_plan(&Reachability::LoopbackOnly, None, false),
            SfuPlan::Bundled
        );
        let lan = Reachability::LanOnly {
            reason: "no mapping".into(),
        };
        assert_eq!(sfu_plan(&lan, None, false), SfuPlan::Bundled);
    }

    #[test]
    fn a_relay_keeps_the_calls_on_this_machine_without_a_port_map() {
        let lan = Reachability::LanOnly {
            reason: "no mapping".into(),
        };
        assert_eq!(sfu_plan(&lan, Some("ws://shared"), true), SfuPlan::Bundled);
        let chat_only = Reachability::Direct {
            method: "UPnP",
            media: false,
            note: None,
        };
        assert_eq!(
            sfu_plan(&chat_only, Some("ws://shared"), true),
            SfuPlan::Bundled
        );
        assert_eq!(
            stun_target(&["turn:relay.example:7702?transport=udp".into()]),
            Some("relay.example:7702".into())
        );
        assert_eq!(stun_target(&["wss://not-a-relay".into()]), None);
    }

    #[test]
    fn the_shared_sfu_is_only_for_a_host_nobody_outside_can_reach() {
        let shared = SfuPlan::Shared("ws://shared".into());
        let lan = Reachability::LanOnly {
            reason: "no mapping".into(),
        };
        assert_eq!(sfu_plan(&lan, Some("ws://shared"), false), shared);
        let chat_only = Reachability::Direct {
            method: "UPnP",
            media: false,
            note: None,
        };
        assert_eq!(sfu_plan(&chat_only, Some("ws://shared"), false), shared);
        assert_eq!(
            sfu_plan(&Reachability::LoopbackOnly, Some("ws://shared"), false),
            shared
        );
    }
}
