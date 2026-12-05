use std::net::IpAddr;

pub use discordia_gateway_common::host::{GatewayRoute, HostConnection};

#[derive(Clone)]
pub(crate) enum RouteSource {
    Socket(Option<IpAddr>),
    Quic(iroh::endpoint::Connection),
}

impl RouteSource {
    pub(crate) fn current(&self) -> GatewayRoute {
        match self {
            Self::Socket(Some(ip)) if ip.is_loopback() => GatewayRoute::Local,
            Self::Socket(Some(_)) => GatewayRoute::Unknown,
            Self::Socket(None) => GatewayRoute::Unknown,
            Self::Quic(conn) => conn.paths().iter().find(|path| path.is_selected()).map_or(
                GatewayRoute::Unknown,
                |path| match path.remote_addr() {
                    iroh::TransportAddr::Ip(addr) if addr.ip().to_canonical().is_ipv4() => {
                        GatewayRoute::Ipv4
                    }
                    iroh::TransportAddr::Ip(_) => GatewayRoute::Ipv6,
                    iroh::TransportAddr::Relay(_) => GatewayRoute::Relay,
                    _ => GatewayRoute::Unknown,
                },
            ),
        }
    }
}
