use std::net::SocketAddr;

use crate::protocol::{GATEWAY_ALPN, LEGACY_GATEWAY_ALPN};
pub use gromi_gateway_common::Coordination;
use iroh::endpoint::presets;
use iroh::{Endpoint, EndpointAddr, EndpointId, SecretKey, TransportAddr};

#[cfg(any(target_os = "android", test))]
mod network_monitor;

pub type GatewayIo = tokio::io::Join<iroh::endpoint::RecvStream, iroh::endpoint::SendStream>;

pub(crate) struct ClosingEndpoint {
    endpoint: Endpoint,
    runtime: tokio::runtime::Handle,
    closed: std::sync::atomic::AtomicBool,
}

impl ClosingEndpoint {
    pub(crate) fn new(endpoint: Endpoint) -> Self {
        Self {
            endpoint,
            runtime: tokio::runtime::Handle::current(),
            closed: std::sync::atomic::AtomicBool::new(false),
        }
    }

    pub(crate) async fn close(&self) {
        self.endpoint.close().await;
        self.closed
            .store(true, std::sync::atomic::Ordering::Release);
    }
}

impl std::ops::Deref for ClosingEndpoint {
    type Target = Endpoint;

    fn deref(&self) -> &Endpoint {
        &self.endpoint
    }
}

impl Drop for ClosingEndpoint {
    fn drop(&mut self) {
        // Losing route attempts are cancelled before they can run explicit shutdown.
        if !self.closed.load(std::sync::atomic::Ordering::Acquire) {
            let endpoint = self.endpoint.clone();
            self.runtime.spawn(async move { endpoint.close().await });
        }
    }
}

pub struct ConnectionGuard {
    _endpoint: ClosingEndpoint,
    conn: iroh::endpoint::Connection,
    #[cfg(target_os = "android")]
    _network_monitor: network_monitor::NetworkMonitor,
}

impl ConnectionGuard {
    pub fn watch_route(
        &self,
        mut state: crate::store::Store<crate::state::AppState>,
    ) -> crate::service_task::Task {
        use crate::store::prelude::*;
        let conn = self.conn.clone();
        crate::service_task::spawn(async move {
            loop {
                let selected =
                    conn.paths()
                        .iter()
                        .find(|p| p.is_selected())
                        .map(|p| match p.remote_addr() {
                            TransportAddr::Ip(addr) => (
                                crate::state::Transport::Quic,
                                format!(
                                    "direct · {}",
                                    if addr.ip().to_canonical().is_ipv6() {
                                        "IPv6"
                                    } else {
                                        "IPv4"
                                    }
                                ),
                            ),
                            TransportAddr::Relay(_) => {
                                (crate::state::Transport::QuicRelayed, "relay".into())
                            }
                            _ => (crate::state::Transport::Quic, "route unknown".into()),
                        });
                if let Some((transport, route)) = selected
                    && (state.peek().transport != transport
                        || state.peek().gateway_route.as_ref() != Some(&route))
                {
                    let mut s = state.write();
                    s.transport = transport;
                    s.gateway_route = Some(route);
                }
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
        })
    }

    pub fn connection(&self) -> iroh::endpoint::Connection {
        self.conn.clone()
    }

    pub async fn shutdown(&self) {
        self.conn.close(0_u32.into(), b"client leaving");
        self._endpoint.close().await;
    }

    pub fn close_reason(&self) -> Option<iroh::endpoint::ConnectionError> {
        self.conn.close_reason()
    }

    /// True while the coordinator's relay carries the packets. It forwards
    /// ciphertext and sees only the two keys, so this is a matter of latency
    /// and of which party learns an address, not of who can read.
    pub fn relayed(&self) -> bool {
        self.conn
            .paths()
            .iter()
            .any(|p| p.is_selected() && p.is_relay())
    }
}

pub fn parse_endpoint_id(raw: &str) -> Result<EndpointId, String> {
    raw.parse::<EndpointId>()
        .map_err(|e| format!("bad endpoint key: {e}"))
}

pub fn parse_transport_addr(raw: &str) -> Option<TransportAddr> {
    if let Ok(sock) = raw.parse::<SocketAddr>() {
        return Some(TransportAddr::Ip(sock));
    }
    raw.parse::<iroh::RelayUrl>().ok().map(TransportAddr::Relay)
}

/// The relay named in a share string or a directory entry is the one the host
/// is connected to, so it is the one that can introduce us.
pub fn coordination_from(addrs: &[TransportAddr]) -> Coordination {
    addrs
        .iter()
        .find_map(|a| match a {
            TransportAddr::Relay(url) => Some(Coordination::Relay(url.to_string())),
            _ => None,
        })
        .unwrap_or(Coordination::None)
}

pub async fn dial(
    endpoint_id: EndpointId,
    addrs: &[TransportAddr],
    coordination: &Coordination,
) -> Result<(GatewayIo, ConnectionGuard), String> {
    if addrs.is_empty() && !coordination.is_coordinated() {
        return Err("the host published a key but no address to reach it at".into());
    }
    #[cfg(target_os = "android")]
    let network_changes = crate::android::network_changes();
    let endpoint = Endpoint::builder(presets::Minimal)
        .relay_mode(coordination.relay_mode()?)
        .bind()
        .await
        .map_err(|e| format!("quic bind: {e}"))?;

    let endpoint = ClosingEndpoint::new(endpoint);

    #[cfg(target_os = "android")]
    let network_monitor = {
        let endpoint = endpoint.endpoint.clone();
        network_monitor::NetworkMonitor::start(network_changes, move || {
            let endpoint = endpoint.clone();
            async move {
                tracing::info!("Android network changed; refreshing QUIC routes");
                endpoint.network_change().await;
            }
        })
    };

    let addr = EndpointAddr::new(endpoint_id).with_addrs(addrs.iter().cloned());
    // A Discordia gateway knows only the old protocol name; the host picks one of the two.
    let options = iroh::endpoint::ConnectOptions::default()
        .with_additional_alpns(vec![LEGACY_GATEWAY_ALPN.to_vec()]);
    let conn = endpoint
        .connect_with_opts(addr, GATEWAY_ALPN, options)
        .await
        .map_err(|e| format!("quic connect: {e}"))?
        .await
        .map_err(|e| format!("quic connect: {e}"))?;

    let (send, recv) = conn
        .open_bi()
        .await
        .map_err(|e| format!("quic stream: {e}"))?;

    Ok((
        tokio::io::join(recv, send),
        ConnectionGuard {
            _endpoint: endpoint,
            conn,
            #[cfg(target_os = "android")]
            _network_monitor: network_monitor,
        },
    ))
}

pub fn secret_for(identity: &crate::identity::Identity) -> SecretKey {
    SecretKey::from_bytes(&identity.transport_seed())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cancelled_dial_closes_its_endpoint() {
        let endpoint = Endpoint::builder(presets::Minimal)
            .relay_mode(iroh::RelayMode::Disabled)
            .bind()
            .await
            .unwrap();
        let probe = endpoint.clone();
        let owner = ClosingEndpoint::new(endpoint);
        let (ready, started) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(async move {
            let _owner = owner;
            ready.send(()).unwrap();
            std::future::pending::<()>().await;
        });
        started.await.unwrap();
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        tokio::time::timeout(std::time::Duration::from_secs(5), probe.closed())
            .await
            .expect("cancelled dial must close its endpoint");
    }

    #[tokio::test]
    async fn a_discordia_host_is_reached_under_its_protocol_name() {
        let host = Endpoint::builder(presets::Minimal)
            .relay_mode(iroh::RelayMode::Disabled)
            .alpns(vec![LEGACY_GATEWAY_ALPN.to_vec()])
            .bind()
            .await
            .unwrap();
        let port = host.bound_sockets()[0].port();
        let addrs = [TransportAddr::Ip(SocketAddr::from(([127, 0, 0, 1], port)))];
        let accepted = tokio::spawn({
            let host = host.clone();
            async move { host.accept().await.unwrap().await.unwrap() }
        });
        let (_io, _guard) = dial(host.id(), &addrs, &coordination_from(&addrs))
            .await
            .expect("a host that offers only the old name still answers");
        assert_eq!(accepted.await.unwrap().alpn(), LEGACY_GATEWAY_ALPN);
        host.close().await;
    }

    #[tokio::test]
    async fn explicit_shutdown_closes_before_the_guard_is_dropped() {
        let endpoint = Endpoint::builder(presets::Minimal)
            .relay_mode(iroh::RelayMode::Disabled)
            .bind()
            .await
            .unwrap();
        let owner = ClosingEndpoint::new(endpoint);
        owner.close().await;
        assert!(owner.endpoint.is_closed());
        assert!(owner.closed.load(std::sync::atomic::Ordering::Acquire));
    }

    #[test]
    fn transport_keys_are_stable_and_distinct() {
        let a = crate::identity::Identity::restore_from_private_key("11".repeat(32), "a")
            .expect("identity a");
        let b = crate::identity::Identity::restore_from_private_key("22".repeat(32), "b")
            .expect("identity b");

        assert_eq!(secret_for(&a).public(), secret_for(&a).public());
        assert_ne!(secret_for(&a).public(), secret_for(&b).public());
    }

    #[test]
    fn the_transport_seed_is_not_the_identity_secret() {
        let id = crate::identity::Identity::restore_from_private_key("33".repeat(32), "c")
            .expect("identity");
        assert_ne!(id.transport_seed(), [0x33_u8; 32]);
    }

    #[test]
    fn a_relay_in_the_address_list_is_the_coordinator() {
        let addrs = vec![
            parse_transport_addr("192.168.1.5:4433").unwrap(),
            parse_transport_addr("https://relay.example/").unwrap(),
        ];
        assert_eq!(
            coordination_from(&addrs),
            Coordination::Relay("https://relay.example/".into())
        );
        assert_eq!(coordination_from(&addrs[..1]), Coordination::None);
    }
}
