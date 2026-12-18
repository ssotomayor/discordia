use std::sync::Arc;

use gromi_gateway_common::watchdog::{ArmWatch, op_of, watchdog};

use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio_tungstenite::tungstenite::Message as WsMessage;
use url::Url;

#[cfg(any(target_os = "android", test))]
mod background_socket;
mod link;
mod sent;
pub(crate) mod wake;

#[cfg(target_os = "android")]
pub(crate) use background_socket::say_goodbye;

use link::{Event, Link};

use crate::host::HostHandle;
#[cfg(feature = "selfhost")]
use crate::host::start_self_host;
use crate::protocol::{ClientMessage, Id, ServerMessage};
use crate::state::{
    AppState, ConnectionStatus, GatewayTx, MuteChange, SessionMode, SessionParams, Transport,
    VoiceEvent, VoicePhase,
};
use crate::store::{Store, prelude::*};
use crate::voice_cmd::VoiceCmd;

fn gateway_diagnostic(detail: std::fmt::Arguments<'_>) {
    if option_env!("GROMI_GATEWAY_DIAGNOSTICS") == Some("1") {
        eprintln!("[gateway-diag] {detail}");
    }
}

fn solve_pow(challenge: &str, bits: u32) -> String {
    use sha2::{Digest, Sha256};
    let mut n: u64 = 0;
    loop {
        let nonce = n.to_string();
        let mut h = Sha256::new();
        h.update(challenge.as_bytes());
        h.update(nonce.as_bytes());
        let digest = h.finalize();
        let mut seen = 0u32;
        for byte in digest {
            if byte == 0 {
                seen += 8;
                continue;
            }
            seen += byte.leading_zeros();
            break;
        }
        if seen >= bits {
            return nonce;
        }
        n += 1;
    }
}

fn normalize_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("server URL is required".into());
    }
    let with_scheme = if trimmed.starts_with("ws://") || trimmed.starts_with("wss://") {
        trimmed.to_string()
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        format!("ws://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("https://") {
        format!("wss://{rest}")
    } else {
        format!("ws://{trimmed}")
    };
    let mut url = Url::parse(&with_scheme).map_err(|e| format!("invalid URL: {e}"))?;
    url.set_path("/gateway");
    Ok(url.to_string())
}

pub fn spawn_gateway(
    params: SessionParams,
    mut state: Store<AppState>,
    voice_tx: UnboundedSender<VoiceCmd>,
    on_disconnect: impl FnOnce(String) + 'static,
) -> (GatewayTx, GatewayShutdown) {
    let (tx, rx) = unbounded_channel::<ClientMessage>();
    let gateway_tx = GatewayTx(tx.clone());
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let (done_tx, done_rx) = tokio::sync::watch::channel(false);
    // Before the task runs, so the first render already shows a connection under way.
    publish(&mut state, Link::Resolving);

    crate::service_task::spawn(async move {
        let reason = match run(params, &tx, rx, state, &voice_tx, shutdown_rx).await {
            Ok(()) => "connection closed".to_string(),
            Err(e) => e,
        };
        tracing::warn!(%reason, transport = ?state.peek().transport, "gateway session ended");
        publish(&mut state, Link::Ended);
        let _ = voice_tx.send(VoiceCmd::Disconnect { done: None });
        let report = {
            let s = state.peek();
            gateway_failure_report(&reason, s.server_origin.as_ref().map(|_| s.transport))
        };
        on_disconnect(report);
        done_tx.send_replace(true);
    });

    (
        gateway_tx,
        GatewayShutdown {
            request: shutdown_tx,
            done: done_rx,
        },
    )
}

#[derive(Clone)]
pub struct GatewayShutdown {
    request: tokio::sync::watch::Sender<bool>,
    done: tokio::sync::watch::Receiver<bool>,
}

impl GatewayShutdown {
    pub async fn close(&self) {
        self.request.send_replace(true);
        let mut done = self.done.clone();
        if done.wait_for(|closed| *closed).await.is_err() {
            tracing::debug!("gateway task already gone");
        }
    }
}

/// Off this machine every connection is QUIC — encrypted end to end and
/// authenticated by the key in the share string or the directory entry. A
/// plain socket is allowed only to loopback, or over TLS through a proxy.
#[derive(Debug)]
enum Dial {
    Socket {
        url: String,
        origin: String,
        transport: Transport,
    },
    Quic {
        key: String,
        addrs: Vec<String>,
    },
}

fn origin_of(url: &str) -> Result<String, String> {
    crate::protocol::dial_origin(url).ok_or_else(|| format!("{url} has no host"))
}

/// `ws://` off loopback is refused rather than dialed: every hop on the path
/// could read it, and the host has a share string to give instead.
fn parse_target(raw: &str) -> Result<Dial, String> {
    if let Some(share) = crate::protocol::parse_quic_share(raw) {
        return Ok(Dial::Quic {
            key: share.key,
            addrs: share.addrs,
        });
    }
    let url = normalize_url(raw)?;
    let parsed = Url::parse(&url).map_err(|e| format!("invalid URL: {e}"))?;
    let loopback = match parsed.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        Some(url::Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
        None => false,
    };
    let transport = match (parsed.scheme(), loopback) {
        ("ws", true) => Transport::Loopback,
        ("wss", _) => Transport::Proxied,
        ("ws", false) => {
            return Err(format!(
                "{} would travel in the clear, readable by everyone on the way. Ask the host \
                 for their quic:// address, or use wss:// through a TLS proxy.",
                raw.trim()
            ));
        }
        (other, _) => return Err(format!("unsupported scheme {other}://")),
    };
    let origin = origin_of(&url)?;
    Ok(Dial::Socket {
        url,
        origin,
        transport,
    })
}

async fn resolve_session(
    mode: SessionMode,
    identity: crate::identity::Identity,
    state: &mut Store<AppState>,
) -> Result<(Dial, Option<HostHandle>), String> {
    match mode {
        SessionMode::Remote { server_url } => Ok((parse_target(&server_url)?, None)),
        #[cfg(not(feature = "selfhost"))]
        SessionMode::SelfHost { .. } => {
            let _ = identity;
            Err("This build cannot host a server.".into())
        }
        #[cfg(feature = "selfhost")]
        SessionMode::SelfHost {
            allow_lan,
            manual_ip,
            rendezvous_url,
            publish_name,
            description,
            publish_public,
            location,
        } => {
            let publish = crate::rendezvous::PublishOptions {
                publish_name,
                description,
                publish_public,
                location,
            };
            state.write().rendezvous_url = rendezvous_url.clone();
            let handle =
                start_self_host(allow_lan, manual_ip, rendezvous_url, publish, identity).await?;
            let url = normalize_url(&handle.info.local_url)?;
            let origin = origin_of(&url)?;
            state.write().host_info = Some(handle.info.clone());
            Ok((
                Dial::Socket {
                    url,
                    origin,
                    transport: Transport::Loopback,
                },
                Some(handle),
            ))
        }
        SessionMode::ByCode {
            rendezvous_url,
            code,
        } => {
            let base = rendezvous_url.trim().trim_end_matches('/');
            if base.is_empty() {
                return Err("Signpost URL required".into());
            }
            let with_scheme = ws_scheme(base);
            state.write().rendezvous_url = Some(base.to_string());
            let code = code.trim();
            let typed = crate::protocol::rendezvous::join_code(code);
            let Some(entry) = resolve_host(&with_scheme, typed.as_deref().unwrap_or(code)).await
            else {
                return Err(format!("no host answers to '{code}' at {base}"));
            };
            let Some(key) = entry.transport_key else {
                return Err("that host offers no encrypted path; it needs a newer Gromi".into());
            };
            let mut addrs = entry.transport_addrs;
            if let Some(relay) = entry.relay_url
                && !addrs.contains(&relay)
            {
                addrs.push(relay);
            }
            state.write().resolved_share = Some(crate::protocol::format_quic_share(&key, &addrs));
            Ok((Dial::Quic { key, addrs }, None))
        }
    }
}

fn ws_scheme(base: &str) -> String {
    if base.starts_with("ws://") || base.starts_with("wss://") {
        base.to_string()
    } else if let Some(rest) = base.strip_prefix("http://") {
        format!("ws://{rest}")
    } else if let Some(rest) = base.strip_prefix("https://") {
        format!("wss://{rest}")
    } else {
        format!("ws://{base}")
    }
}

/// What the server rail shows for a server it is not connected to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Reach {
    /// `name` is what its rendezvous lists it as, when it went through one.
    Up {
        name: Option<String>,
    },
    Down(String),
    /// Runs on this machine, so there is nothing to ask until it is launched.
    Local,
}

/// Long enough for a relayed QUIC handshake, short enough to click on.
const PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Reaches the server without signing in: the rendezvous listing for a code,
/// a QUIC handshake for a share string, a TCP connect for `wss://`.
pub(crate) async fn probe(mode: &SessionMode) -> Reach {
    match mode {
        SessionMode::SelfHost { .. } => Reach::Local,
        SessionMode::ByCode {
            rendezvous_url,
            code,
        } => {
            let base = rendezvous_url.trim().trim_end_matches('/');
            let typed = crate::protocol::rendezvous::join_code(code);
            match resolve_host(&ws_scheme(base), typed.as_deref().unwrap_or(code.trim())).await {
                None => Reach::Down(format!("{base} does not list {code} right now")),
                Some(entry) if entry.transport_key.is_none() => {
                    Reach::Down("it needs a newer Gromi".into())
                }
                Some(entry) => Reach::Up { name: entry.name },
            }
        }
        SessionMode::Remote { server_url } => {
            let reached = match parse_target(server_url) {
                Err(e) => Err(e),
                Ok(Dial::Quic { key, addrs }) => {
                    tokio::time::timeout(PROBE_TIMEOUT, probe_quic(&key, &addrs))
                        .await
                        .unwrap_or_else(|_| Err("no answer".into()))
                }
                Ok(Dial::Socket { url, .. }) => {
                    tokio::time::timeout(PROBE_TIMEOUT, probe_tcp(&url))
                        .await
                        .unwrap_or_else(|_| Err("no answer".into()))
                }
            };
            match reached {
                Ok(()) => Reach::Up { name: None },
                Err(e) => Reach::Down(e),
            }
        }
    }
}

async fn probe_quic(key: &str, addrs: &[String]) -> Result<(), String> {
    let endpoint_id = crate::quic::parse_endpoint_id(key)?;
    let addrs: Vec<_> = addrs
        .iter()
        .filter_map(|a| crate::quic::parse_transport_addr(a))
        .collect();
    let coordination = crate::quic::coordination_from(&addrs);
    let (_, guard) = crate::quic::dial(endpoint_id, &addrs, &coordination).await?;
    let _ = tokio::time::timeout(std::time::Duration::from_secs(1), guard.shutdown()).await;
    Ok(())
}

async fn probe_tcp(url: &str) -> Result<(), String> {
    let parsed = Url::parse(url).map_err(|e| format!("invalid URL: {e}"))?;
    let host = parsed.host_str().ok_or("no host")?;
    let port = parsed.port_or_known_default().ok_or("no port")?;
    tokio::net::TcpStream::connect((host.trim_matches(['[', ']']), port))
        .await
        .map(drop)
        .map_err(|e| e.to_string())
}

/// The first rendezvous to answer for `code`. A code is unique only within
/// one, so a clash goes to whichever replies first.
#[cfg(feature = "ffi")]
pub(crate) async fn find_code(rendezvous: &[String], code: &str) -> Option<String> {
    use futures_util::StreamExt;
    let code = code.trim();
    let typed = crate::protocol::rendezvous::join_code(code);
    let code = typed.as_deref().unwrap_or(code);
    let mut asks: futures_util::stream::FuturesUnordered<_> = rendezvous
        .iter()
        .map(|base| async move {
            let base = base.trim().trim_end_matches('/');
            resolve_host(&ws_scheme(base), code)
                .await
                .map(|_| base.to_string())
        })
        .collect();
    while let Some(answer) = asks.next().await {
        if answer.is_some() {
            return answer;
        }
    }
    None
}

/// One rendezvous's answer for a code, telling a host it does not list from one it could not ask.
#[cfg(feature = "ui")]
pub(crate) async fn lookup_code(base: &str, code: &str) -> crate::server_lookup::Answer {
    use crate::server_lookup::Answer;
    let base = base.trim().trim_end_matches('/');
    let ws = ws_scheme(base);
    let http = if let Some(rest) = ws.strip_prefix("wss://") {
        format!("https://{rest}")
    } else if let Some(rest) = ws.strip_prefix("ws://") {
        format!("http://{rest}")
    } else {
        ws
    };
    let sent = reqwest::Client::new()
        .get(format!("{http}/resolve/{code}"))
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await;
    match sent {
        Err(e) => Answer::Unreachable(e.to_string()),
        Ok(r) if r.status() == reqwest::StatusCode::NOT_FOUND => Answer::Missing,
        Ok(r) => match r.error_for_status() {
            Err(e) => Answer::Unreachable(e.to_string()),
            Ok(r) => match r.json::<crate::protocol::rendezvous::DiscoverEntry>().await {
                Ok(entry) => Answer::Found(entry),
                Err(_) => Answer::Missing,
            },
        },
    }
}

async fn resolve_host(
    ws_base: &str,
    code: &str,
) -> Option<crate::protocol::rendezvous::DiscoverEntry> {
    let http_base = if let Some(rest) = ws_base.strip_prefix("wss://") {
        format!("https://{rest}")
    } else if let Some(rest) = ws_base.strip_prefix("ws://") {
        format!("http://{rest}")
    } else {
        ws_base.to_string()
    };
    reqwest::Client::new()
        .get(format!("{http_base}/resolve/{code}"))
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json::<crate::protocol::rendezvous::DiscoverEntry>()
        .await
        .ok()
}

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// Long enough for a hole punch through a relay; a LAN answer takes a moment.
const QUIC_ATTEMPT: std::time::Duration = std::time::Duration::from_secs(15);

const QUIC_HANDSHAKE_URL: &str = "ws://127.0.0.1/gateway";

async fn dial_quic(key: &str, addrs: &[String]) -> Result<(Socket, bool), String> {
    let endpoint_id = crate::quic::parse_endpoint_id(key)?;
    let addrs: Vec<_> = addrs
        .iter()
        .filter_map(|a| crate::quic::parse_transport_addr(a))
        .collect();
    let coordination = crate::quic::coordination_from(&addrs);
    let (io, guard) = crate::quic::dial(endpoint_id, &addrs, &coordination).await?;
    let (ws, _) = tokio_tungstenite::client_async(QUIC_HANDSHAKE_URL, io)
        .await
        .map_err(|e| format!("websocket over quic: {e}"))?;
    let relayed = guard.relayed();
    Ok((Socket::Quic(Box::new(ws), guard), relayed))
}

async fn run(
    params: SessionParams,
    tx: &UnboundedSender<ClientMessage>,
    mut rx: UnboundedReceiver<ClientMessage>,
    mut state: Store<AppState>,
    voice_tx: &UnboundedSender<VoiceCmd>,
    mut shutdown: tokio::sync::watch::Receiver<bool>,
) -> Result<(), String> {
    let (dial, mut host_handle) =
        resolve_session(params.mode.clone(), params.identity.clone(), &mut state).await?;
    let mut host_updates = host_handle.as_mut().and_then(HostHandle::take_updates);
    let host_monitor = host_handle
        .as_ref()
        .and_then(HostHandle::connection_monitor);
    let mut link = Link::Resolving.step(Event::Resolved);
    let mut resumes = wake::Resumes::subscribe();
    loop {
        publish(&mut state, link);
        let connected = 'dial: loop {
            let began = wake::now();
            let attempt = connect_gateway(&dial);
            tokio::pin!(attempt);
            loop {
                tokio::select! {
                    _ = shutdown.wait_for(|requested| *requested) => return Ok(()),
                    connected = &mut attempt => break 'dial connected,
                    // An attempt the phone slept through is waiting on a handshake nobody remembers.
                    _ = resumes.next() => if wake::overdue(wake::now, began, QUIC_ATTEMPT) {
                        tracing::info!("gateway dial outlived its deadline asleep; dialing again");
                        continue 'dial;
                    },
                }
            }
        };
        let outcome = match connected {
            Ok((socket, transport, origin)) => {
                link = link.step(Event::Connected);
                {
                    let mut s = state.write();
                    s.transport = transport;
                    s.gateway_route = None;
                    s.server_origin = Some(origin.clone());
                }
                let links = Links {
                    link: &mut link,
                    host_monitor: host_monitor.clone(),
                    tx,
                    rx: &mut rx,
                    voice_tx,
                    host_updates: &mut host_updates,
                    shutdown: shutdown.clone(),
                };
                match socket {
                    Socket::Tcp(ws) => {
                        if let Dial::Socket { url, .. } = &dial {
                            state.write().sfu_tunnel_url = Some(crate::sfu_tunnel::direct_url(url));
                        }
                        let outcome = run_session(*ws, params.clone(), origin, state, links).await;
                        state.write().sfu_tunnel_url = None;
                        outcome
                    }
                    Socket::Quic(ws, guard) => {
                        let route_task = guard.watch_route(state);
                        let tunnel = match crate::sfu_tunnel::SfuTunnel::open(
                            crate::sfu_tunnel::quic_opener(guard.connection()),
                        )
                        .await
                        {
                            Ok(tunnel) => {
                                tracing::info!(url = %tunnel.url(), "voice route: signaling tunnel ready");
                                state.write().sfu_tunnel_url = Some(tunnel.url().to_string());
                                Some(tunnel)
                            }
                            Err(error) => {
                                tracing::warn!(%error, "voice route: no signaling tunnel this session");
                                None
                            }
                        };
                        let outcome = run_session(*ws, params.clone(), origin, state, links).await;
                        if let Some(tunnel) = tunnel {
                            tunnel.close().await;
                        }
                        state.write().sfu_tunnel_url = None;
                        route_task.cancel();
                        if outcome.is_err() {
                            tracing::warn!(close_reason = ?guard.close_reason(), relayed = guard.relayed(), "gateway QUIC session failed");
                        }
                        let outcome = outcome.map_err(|error| {
                            format!(
                                "{error}\nQUIC close: {}\nRelayed: {}",
                                guard
                                    .close_reason()
                                    .map(|reason| reason.to_string())
                                    .unwrap_or_else(|| "not received".into()),
                                guard.relayed()
                            )
                        });
                        if tokio::time::timeout(std::time::Duration::from_secs(1), guard.shutdown())
                            .await
                            .is_err()
                        {
                            tracing::warn!("gateway QUIC endpoint shutdown timed out");
                        }
                        outcome
                    }
                }
            }
            Err(error) => Err(error),
        };
        let reason = outcome.err().unwrap_or_else(|| "connection closed".into());
        let was_live = link == Link::Live;
        link = link.step(if *shutdown.borrow() {
            Event::Shutdown
        } else {
            Event::Failed(link::refusal(&reason))
        });
        let retry = match link {
            Link::Backoff(retry) => retry,
            Link::Closing => return Ok(()),
            _ => return Err(reason),
        };
        {
            let mut s = state.write();
            record_gateway_interruption(&mut s, &reason, was_live);
        }
        publish(&mut state, link);
        tracing::warn!(%reason, "gateway lost; reconnecting in place");
        let until = tokio::time::Instant::now() + reconnect_delay(retry);
        loop {
            tokio::select! {
                _ = shutdown.wait_for(|requested| *requested) => return Ok(()),
                _ = tokio::time::sleep_until(until) => break,
                // Someone is looking at the screen again: the wait has no one left to spare.
                _ = resumes.next() => break,
                command = rx.recv() => {
                    let Some(command) = command else { return Ok(()); };
                    if matches!(command, ClientMessage::SendMessage { .. }) {
                        state.write().error_toast = Some("Not sent: the server is reconnecting. Please try again.".into());
                    }
                }
                update = async {
                    match host_updates.as_mut() {
                        Some(updates) => updates.recv().await,
                        None => std::future::pending().await,
                    }
                } => match update {
                    Some(update) => apply_host_update(&mut state.write(), update),
                    None => host_updates = None,
                }
            }
        }
        while rx.try_recv().is_ok() {}
        link = link.step(Event::Waited);
    }
}

/// The gateway task is the only writer of `status` while it runs.
fn publish(state: &mut Store<AppState>, link: Link) {
    if let Some(status) = link.status()
        && state.peek().status != status
    {
        state.write().status = status;
    }
}

fn reconnect_delay(failures: u32) -> std::time::Duration {
    std::time::Duration::from_secs((1u64 << failures.min(4)).min(15))
}

async fn connect_gateway(dial: &Dial) -> Result<(Socket, Transport, String), String> {
    match dial {
        Dial::Socket {
            url,
            origin,
            transport,
        } => {
            let (ws, _) = tokio::time::timeout(QUIC_ATTEMPT, tokio_tungstenite::connect_async(url))
                .await
                .map_err(|_| "gateway connection timed out".to_string())?
                .map_err(|e| format!("connect failed: {e}"))?;
            Ok((Socket::Tcp(Box::new(ws)), *transport, origin.clone()))
        }
        Dial::Quic { key, addrs } => {
            let (socket, relayed) = tokio::time::timeout(QUIC_ATTEMPT, dial_quic(key, addrs))
                .await
                .map_err(|_| format!("no answer from the host within {QUIC_ATTEMPT:?}"))??;
            Ok((
                socket,
                if relayed {
                    Transport::QuicRelayed
                } else {
                    Transport::Quic
                },
                crate::protocol::quic_origin(key),
            ))
        }
    }
}

fn apply_host_update(s: &mut AppState, update: gromi_gateway_common::host::HostUpdate) {
    use gromi_gateway_common::host::HostUpdate;
    let Some(info) = s.host_info.as_mut() else {
        return;
    };
    match update {
        HostUpdate::Lost { error } => {
            info.publish_error = Some(format!("rendezvous link lost, retrying: {error}"));
        }
        HostUpdate::Restored { shortcode } => {
            info.publish_error = None;
            info.shortcode = Some(shortcode);
        }
        HostUpdate::Superseded => {
            info.publish_error =
                Some("your key is publishing this name from another session now".into());
            info.shortcode = None;
        }
    }
}

enum Socket {
    Tcp(Box<Ws>),
    Quic(
        Box<tokio_tungstenite::WebSocketStream<crate::quic::GatewayIo>>,
        crate::quic::ConnectionGuard,
    ),
}

/// The channels a session talks over, apart from the socket itself.
struct Links<'a> {
    link: &'a mut Link,
    host_monitor: Option<crate::host::HostMonitor>,
    tx: &'a UnboundedSender<ClientMessage>,
    rx: &'a mut UnboundedReceiver<ClientMessage>,
    voice_tx: &'a UnboundedSender<VoiceCmd>,
    host_updates: &'a mut Option<UnboundedReceiver<gromi_gateway_common::host::HostUpdate>>,
    shutdown: tokio::sync::watch::Receiver<bool>,
}

struct SessionWatchdog(tokio::task::JoinHandle<()>);

impl Drop for SessionWatchdog {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn run_session<S>(
    ws_stream: tokio_tungstenite::WebSocketStream<S>,
    params: SessionParams,
    origin: String,
    mut state: Store<AppState>,
    links: Links<'_>,
) -> Result<(), String>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let Links {
        link,
        host_monitor,
        tx,
        rx,
        voice_tx,
        host_updates,
        mut shutdown,
    } = links;
    state.write().identity = Some(params.identity.clone());
    let (mut ws_tx, mut ws_rx) = ws_stream.split();

    let nonce = tokio::select! {
        _ = shutdown.wait_for(|requested| *requested) => {
            close_gateway_socket(&mut ws_tx, &mut ws_rx).await;
            return Ok(());
        }
        nonce = tokio::time::timeout(crate::protocol::GATEWAY_HEARTBEAT_TIMEOUT, async {
        loop {
            let Some(frame) = ws_rx.next().await else {
                return Err("server closed before Hello".into());
            };
            let frame = frame.map_err(|e| format!("recv: {e}"))?;
            let text = match frame {
                WsMessage::Text(t) => t.to_string(),
                WsMessage::Close(_) => return Err("server closed before Hello".into()),
                _ => continue,
            };
            let parsed: ServerMessage = serde_json::from_str(&text)
                .map_err(|e| format!("bad server frame before Hello: {e}"))?;
            match parsed {
                ServerMessage::Hello { nonce, gromi } => break Ok::<_, String>((nonce, gromi)),
                ServerMessage::Error { message } => return Err(format!("gateway admission: {message}")),
                other => return Err(format!("expected Hello, got {other:?}")),
            }
        }
        }) => nonce.map_err(|_| "server did not send Hello before the deadline".to_string())??,
    };
    *link = link.step(Event::Hello);

    let username = crate::protocol::canonical_username(&params.identity.display_name);
    let pubkey = params.identity.pubkey.clone();
    let (nonce, gromi_gateway) = nonce;
    let to_sign =
        crate::protocol::identify_payload_for(gromi_gateway, &nonce, &origin, &pubkey, &username);
    let signature = params.identity.sign_hex(&to_sign);

    let identify = ClientMessage::Identify {
        username,
        pubkey,
        signature,
        origin,
        bot: false,
        client_version: crate::version::VERSION.to_string(),
        progressive_image_uploads: true,
        mobile: cfg!(target_os = "android") && state.peek().show_mobile_presence,
    };
    let json = serde_json::to_string(&identify).map_err(|e| e.to_string())?;
    gateway_send(&mut ws_tx, &mut ws_rx, WsMessage::Text(json), "identify").await?;

    // Read an admission refusal before another write can hide it behind QUIC STOP_SENDING.
    let admitted = tokio::select! {
        _ = shutdown.wait_for(|requested| *requested) => {
            close_gateway_socket(&mut ws_tx, &mut ws_rx).await;
            return Ok(());
        }
        admitted = gateway_ready(&mut ws_rx) => admitted?,
    };
    while rx.try_recv().is_ok() {}
    state.write().gateway_failure = None;
    gateway_diagnostic(format_args!("admission accepted; applying Ready"));
    let recovering = link.recovering();
    *link = link.step(Event::Ready);
    apply_ready(&mut state.write(), admitted, recovering, tx, voice_tx);
    gateway_diagnostic(format_args!("Ready applied"));

    #[cfg(target_os = "android")]
    let (mut ws_tx, mut ws_rx, _transport) = background_socket::start(ws_tx, ws_rx);

    let profile = crate::profile::load(&params.identity.pubkey)
        .filter(|local| local != &crate::profile::LocalProfile::default())
        .map(|local| {
            let snapshot = state.peek();
            local.set_profile_message(snapshot.profile_of(&params.identity.pubkey))
        });
    if let Some(profile) = profile
        && let Ok(json) = serde_json::to_string(&profile)
    {
        gateway_send(
            &mut ws_tx,
            &mut ws_rx,
            WsMessage::Text(json),
            "profile sync",
        )
        .await?;
    }

    gateway_diagnostic(format_args!("entering session loop"));
    let watch = Arc::new(ArmWatch::default());
    let _dog = SessionWatchdog(watchdog(watch.clone(), "session".into()));
    let mut media_tick = tokio::time::interval(MEDIA_TICK);
    let mut heartbeat = tokio::time::interval(crate::protocol::GATEWAY_HEARTBEAT_INTERVAL);
    let mut host_route_tick = tokio::time::interval(std::time::Duration::from_secs(5));
    let mut last_received = tokio::time::Instant::now();
    let mut sent = sent::SentLately::default();
    let media_updates = state.peek().emoji_images.updates();
    loop {
        watch.finish("session");
        tokio::select! {
            _ = host_route_tick.tick(), if host_monitor.is_some() => {
                if let Some(monitor) = &host_monitor {
                    let connections = monitor.connections().into_iter()
                        .filter(|connection| connection.pubkey != params.identity.pubkey
                            || connection.route != gromi_gateway_common::host::GatewayRoute::Local).collect::<Vec<_>>();
                    let changed = state.peek().host_info.as_ref().is_some_and(|info| info.connections != connections);
                    if changed && let Some(info) = state.write().host_info.as_mut() {
                        info.connections = connections;
                    }
                }
            }
            _ = shutdown.wait_for(|requested| *requested) => {
                close_gateway_socket(&mut ws_tx, &mut ws_rx).await;
                break;
            }
            _ = heartbeat.tick(), if !cfg!(target_os = "android") => {
                if last_received.elapsed() >= crate::protocol::GATEWAY_HEARTBEAT_TIMEOUT {
                    return Err("the host stopped answering heartbeat probes".into());
                }
                gateway_send(&mut ws_tx, &mut ws_rx, WsMessage::Ping(Vec::new()), "heartbeat").await?;
            }
            update = async {
                match host_updates.as_mut() {
                    Some(rx) => rx.recv().await,
                    None => std::future::pending().await,
                }
            } => {
                watch.begin("host update");
                match update {
                    Some(u) => apply_host_update(&mut state.write(), u),
                    None => *host_updates = None,
                }
            }
            outbound = rx.recv() => {
                let Some(msg) = outbound else { break };
                let json = serde_json::to_string(&msg).map_err(|e| e.to_string())?;
                match &msg {
                    ClientMessage::JoinVoice { channel_id, .. } => {
                        state.write().voice_event(VoiceEvent::JoinSent(*channel_id));
                    }
                    ClientMessage::LeaveVoice => {
                        state.write().voice_event(VoiceEvent::LeaveSent);
                    }
                    _ => {}
                }
                tracing::debug!(op = op_of(&json), "→ gateway");
                gateway_diagnostic(format_args!("outbound op={} bytes={}", op_of(&json), json.len()));
                watch.begin(format!("send {}", op_of(&json)));
                let operation = op_of(&json).to_string();
                sent.note(&operation, std::time::Instant::now());
                gateway_send(&mut ws_tx, &mut ws_rx, WsMessage::Text(json), &operation).await?;
            }
            _ = media_tick.tick() => {
                watch.begin("media tick");
                if state.peek().emoji_images.has_work()
                    || state.peek().emoji_requested.values().any(|asked| asked.elapsed() >= MEDIA_RETRY_AFTER)
                {
                    resolve_media(&mut state.write(), tx);
                }
            }
            _ = media_updates.ready.notified() => {
                watch.begin("media requested");
                if state.peek().emoji_images.has_work() {
                    resolve_media(&mut state.write(), tx);
                }
            }
            inbound = ws_rx.next() => {
                let Some(frame) = inbound else { break };
                let frame = frame.map_err(|e| format!("recv: {e}"))?;
                last_received = tokio::time::Instant::now();
                let text = match frame {
                    WsMessage::Text(t) => t.to_string(),
                    WsMessage::Ping(payload) => {
                        gateway_send(&mut ws_tx, &mut ws_rx, WsMessage::Pong(payload), "pong").await?;
                        continue;
                    }
                    // A host that stops on purpose says so in the close frame;
                    // "connection closed" would be true and useless.
                    WsMessage::Close(Some(f)) if !f.reason.is_empty() => {
                        return Err(f.reason.to_string());
                    }
                    WsMessage::Close(_) => break,
                    _ => continue,
                };
                tracing::debug!(op = op_of(&text), "← gateway");
                gateway_diagnostic(format_args!("inbound op={} bytes={}", op_of(&text), text.len()));
                watch.begin(format!("recv {}", op_of(&text)));
                let parsed: ServerMessage = match serde_json::from_str(&text) {
                    Ok(m) => m,
                    Err(e) => {
                        gateway_diagnostic(format_args!("invalid server frame category={:?} line={} column={}", e.classify(), e.line(), e.column()));
                        tracing::warn!(err = %e, "bad server frame");
                        continue;
                    }
                };
                let parsed = match parsed {
                    ServerMessage::Error { message } => {
                        let mut lately = sent.summary(std::time::Instant::now());
                        if !lately.is_empty() {
                            let s = state.peek();
                            // A count that climbs between two refusals is a session that keeps being lost.
                            lately = format!("{lately}; ready ×{}", s.readies);
                            // Every blob request comes from the media cache, so its state says why.
                            if lately.contains("Fetch") {
                                lately = format!("{lately}; {}, {} awaited", s.emoji_images.report(), s.emoji_requested.len());
                            }
                        }
                        if message.starts_with("rate limited") {
                            tracing::warn!(%message, sent = %lately, "the server refused this session for rate");
                        }
                        ServerMessage::Error { message: sent::explain(message, &lately) }
                    }
                    other => other,
                };
                apply(&mut state, parsed, tx, voice_tx);
            }
        }
    }
    watch.finish("session");
    tracing::info!("session loop ended");

    Ok(())
}

async fn gateway_ready<R>(rx: &mut R) -> Result<ServerMessage, String>
where
    R: futures_util::Stream<Item = Result<WsMessage, tokio_tungstenite::tungstenite::Error>>
        + Unpin,
{
    tokio::time::timeout(crate::protocol::GATEWAY_HEARTBEAT_TIMEOUT, async {
        while let Some(frame) = rx.next().await {
            match frame.map_err(|e| format!("recv: {e}"))? {
                WsMessage::Text(text) => {
                    let message: ServerMessage = serde_json::from_str(&text)
                        .map_err(|e| format!("bad server frame before Ready: {e}"))?;
                    match message {
                        ready @ ServerMessage::Ready { .. } => return Ok(ready),
                        ServerMessage::Error { message } => {
                            return Err(format!("gateway admission: {message}"));
                        }
                        other => return Err(format!("expected Ready, got {other:?}")),
                    }
                }
                WsMessage::Close(Some(frame)) if !frame.reason.is_empty() => {
                    return Err(format!("gateway admission: {}", frame.reason));
                }
                WsMessage::Close(_) => break,
                _ => {}
            }
        }
        Err("the host closed the connection before accepting the session".into())
    })
    .await
    .map_err(|_| "the host did not accept the session before the deadline".to_string())?
}

async fn close_gateway_socket<T, R>(tx: &mut T, rx: &mut R)
where
    T: futures_util::Sink<WsMessage> + Unpin,
    T::Error: std::fmt::Display,
    R: futures_util::Stream<Item = Result<WsMessage, tokio_tungstenite::tungstenite::Error>>
        + Unpin,
{
    let close = async {
        if let Err(error) = tx.send(WsMessage::Close(None)).await {
            tracing::debug!(%error, "gateway already closed during teardown");
            return;
        }
        while let Some(Ok(frame)) = rx.next().await {
            if matches!(frame, WsMessage::Close(_)) {
                break;
            }
        }
    };
    if tokio::time::timeout(std::time::Duration::from_secs(2), close)
        .await
        .is_err()
    {
        tracing::warn!("gateway close handshake timed out");
    }
}

#[cfg(all(test, feature = "ui"))]
mod graceful_shutdown_tests {
    use super::*;
    use crate::render_check::Checked;
    use dioxus::prelude::*;
    use tokio_tungstenite::{WebSocketStream, tungstenite::protocol::Role};

    #[test]
    fn stopped_and_unreachable_hosts_do_not_show_reconnect_diagnostics() {
        let stopped = crate::protocol::gateway::HOST_STOPPED;
        for transport in [
            Transport::Loopback,
            Transport::Proxied,
            Transport::Quic,
            Transport::QuicRelayed,
        ] {
            for reason in [
                stopped.to_owned(),
                format!("{stopped}\nQUIC close: closed by peer\nRelayed: true"),
                format!("gateway send: sending stopped by peer: error 0\nServer reason: {stopped}"),
                "connection closed".into(),
                "connection closed\nQUIC close: connection lost".into(),
                "recv: IO error: connection reset by peer".into(),
                "recv: WebSocket protocol error: Connection reset without closing handshake".into(),
                "gateway send: IO error: sending stopped by peer: error 0\nServer reason: not received".into(),
                "gateway send timed out".into(),
                "the host stopped answering heartbeat probes".into(),
                "connect failed: connection refused".into(),
                "gateway connection timed out".into(),
                "no answer from the host within 15s".into(),
            ] {
                assert!(reconnect_failure_report(&reason, transport).is_none(), "{reason}");
            }
        }
    }

    #[test]
    fn actionable_refusals_still_have_reconnect_diagnostics() {
        for reason in [
            "gateway admission: identify rejected: wrong origin",
            "gateway send: sending stopped by peer\nOperation: SendMessage\nServer reason: message too large",
            "bad server frame before Ready: invalid JSON",
        ] {
            let report = reconnect_failure_report(reason, Transport::Quic).unwrap();
            assert!(report.contains(reason));
            assert!(report.contains("Time (UTC):"));
        }
    }

    #[test]
    fn retry_errors_cannot_replace_a_suppressed_disconnect_report() {
        let mut dom = VirtualDom::new(|| rsx! {});
        dom.rebuild_checked();
        dom.in_scope(ScopeId::ROOT, || {
            let mut state = AppState::empty();
            record_gateway_interruption(&mut state, crate::protocol::gateway::HOST_STOPPED, true);
            assert!(state.gateway_failure.is_none());
            record_gateway_interruption(&mut state, "server closed before Hello", false);
            assert!(state.gateway_failure.is_none());

            record_gateway_interruption(
                &mut state,
                "gateway send: stopped\nServer reason: message too large",
                true,
            );
            let original = state.gateway_failure.clone();
            assert!(original.is_some());
            record_gateway_interruption(&mut state, "connect failed: connection refused", false);
            assert_eq!(state.gateway_failure, original);

            record_gateway_interruption(&mut state, "recv: connection reset by peer", true);
            assert!(state.gateway_failure.is_none());
        });
    }

    #[test]
    fn a_retry_refused_by_the_server_shows_its_current_reason() {
        let mut dom = VirtualDom::new(|| rsx! {});
        dom.rebuild_checked();
        dom.in_scope(ScopeId::ROOT, || {
            let mut state = AppState::empty();
            record_gateway_interruption(&mut state, "recv: connection reset by peer", true);
            assert!(state.gateway_failure.is_none());
            let busy = "gateway admission: this key already has 8 open sessions";
            record_gateway_interruption(&mut state, busy, false);
            assert!(state.gateway_failure.as_ref().unwrap().contains(busy));
            let full = "gateway admission: this server is full";
            record_gateway_interruption(&mut state, full, false);
            assert!(state.gateway_failure.as_ref().unwrap().contains(full));
            record_gateway_interruption(&mut state, "connect failed: refused", false);
            assert!(state.gateway_failure.as_ref().unwrap().contains(full));
        });
    }

    #[tokio::test]
    async fn gateway_admission_preserves_the_rejection_before_peer_shutdown() {
        let (client, server) = tokio::io::duplex(4096);
        let mut client = WebSocketStream::from_raw_socket(client, Role::Client, None).await;
        let mut server = WebSocketStream::from_raw_socket(server, Role::Server, None).await;
        let refusal = ServerMessage::Error {
            message: "identify rejected: wrong origin".into(),
        };
        server
            .send(WsMessage::Text(serde_json::to_string(&refusal).unwrap()))
            .await
            .unwrap();
        server.send(WsMessage::Close(None)).await.unwrap();
        drop(server);
        assert_eq!(
            gateway_ready(&mut client).await.unwrap_err(),
            "gateway admission: identify rejected: wrong origin"
        );
    }

    #[tokio::test]
    async fn gateway_admission_requires_ready_and_reports_early_disconnect() {
        let ready: ServerMessage = serde_json::from_value(serde_json::json!({
            "op": "ready", "d": { "user": {"pubkey": "alice", "username": "Alice"},
                "guilds": [], "channels": [], "members": [], "voice_states": [] }
        }))
        .unwrap();
        let mut frames = futures_util::stream::iter([Ok(WsMessage::Text(
            serde_json::to_string(&ready).unwrap(),
        ))]);
        assert!(matches!(
            gateway_ready(&mut frames).await.unwrap(),
            ServerMessage::Ready { .. }
        ));
        let mut frames = futures_util::stream::empty();
        assert_eq!(
            gateway_ready(&mut frames).await.unwrap_err(),
            "the host closed the connection before accepting the session"
        );
    }

    #[tokio::test]
    async fn failed_gateway_send_keeps_peer_reasons_and_payload_metadata() {
        let refusal = ServerMessage::Error {
            message: "avatar: invalid image".into(),
        };
        let frames = [
            WsMessage::Text(serde_json::to_string(&refusal).unwrap()),
            WsMessage::Close(Some(tokio_tungstenite::tungstenite::protocol::CloseFrame {
                code: tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode::Policy,
                reason: "server restarting".into(),
            })),
        ];
        for (frame, expected) in frames
            .into_iter()
            .zip(["avatar: invalid image", "server restarting"])
        {
            let mut sink = Box::pin(futures_util::sink::unfold((), |(), _: WsMessage| async {
                Err::<(), _>("IO error: sending stopped by peer: error 0")
            }));
            let mut inbound = futures_util::stream::iter([Ok(frame)]);
            let error = gateway_send(
                &mut sink,
                &mut inbound,
                WsMessage::Text("private-image-data".into()),
                "profile sync",
            )
            .await
            .unwrap_err();
            assert!(error.contains(expected));
            assert!(error.contains("Operation: profile sync"));
            assert!(error.contains("Message size: 18 bytes"));
            assert!(!error.contains("private-image-data"));
            let report = gateway_failure_report(&error, Some(Transport::Quic));
            assert!(report.contains(&format!("Reason reported by the server: {expected}")));
            assert!(report.contains(crate::version::VERSION));
            assert!(report.contains("Time (UTC):"));
            assert!(report.contains("Transport: Quic"));
        }
    }

    #[tokio::test]
    async fn failed_gateway_send_bounds_waiting_for_an_unknown_peer_reason() {
        let mut sink = Box::pin(futures_util::sink::unfold((), |(), _: WsMessage| async {
            Err::<(), _>("IO error: sending stopped by peer: error 0")
        }));
        let mut inbound = futures_util::stream::pending();
        let error = tokio::time::timeout(
            std::time::Duration::from_secs(1),
            gateway_send(
                &mut sink,
                &mut inbound,
                WsMessage::Ping(Vec::new()),
                "heartbeat",
            ),
        )
        .await
        .expect("peer cannot stall reporting")
        .unwrap_err();
        assert!(error.contains("Server reason: not received"));
        assert!(error.contains("Operation: heartbeat"));
        let report = gateway_failure_report(&error, Some(Transport::Quic));
        assert!(report.contains("does not explain why"));
        assert!(report.contains("No readable server reason was received"));
    }

    /// Accepts one session, admits it, then drops it.
    async fn admit_once_then_drop(listener: tokio::net::TcpListener) {
        let (socket, _) = listener.accept().await.expect("accept");
        let mut ws = tokio_tungstenite::accept_async(socket)
            .await
            .expect("upgrade");
        let hello = ServerMessage::Hello {
            nonce: "nonce".into(),
            gromi: true,
        };
        ws.send(WsMessage::Text(serde_json::to_string(&hello).unwrap()))
            .await
            .expect("hello");
        let _identify = ws.next().await;
        let ready = serde_json::json!({
            "op": "ready", "d": { "user": {"pubkey": "11".repeat(32), "username": "Alice"},
                "guilds": [], "channels": [], "members": [], "voice_states": [] }
        });
        ws.send(WsMessage::Text(ready.to_string()))
            .await
            .expect("ready");
    }

    #[derive(Clone, Copy, Debug)]
    enum Peer {
        Silent,
        Absent,
        AdmitsThenDrops,
    }

    /// Runs a session against `peer`, asking it to stop after `quit_after`.
    async fn run_against(
        peer: Peer,
        quit_after: Option<std::time::Duration>,
    ) -> (Result<(), String>, ConnectionStatus) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("listen");
        let address = listener.local_addr().expect("address");
        let _held = match peer {
            Peer::Silent => Some(listener),
            Peer::Absent => {
                drop(listener);
                None
            }
            Peer::AdmitsThenDrops => {
                tokio::spawn(admit_once_then_drop(listener));
                None
            }
        };
        let mut dom = VirtualDom::new(|| rsx! {});
        dom.rebuild_checked();
        let state = dom.in_scope(ScopeId::ROOT, || Signal::new(AppState::empty()));
        let params = SessionParams {
            mode: SessionMode::Remote {
                server_url: format!("ws://{address}"),
            },
            identity: crate::identity::Identity::restore_from_private_key("11".repeat(32), "Alice")
                .expect("identity"),
        };
        let (tx, rx) = unbounded_channel();
        let (voice_tx, _voice_rx) = unbounded_channel();
        let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let mut running = Box::pin(run(params, &tx, rx, state, &voice_tx, shutdown_rx));
        let session =
            std::future::poll_fn(|cx| dom.in_scope(ScopeId::ROOT, || running.as_mut().poll(cx)));
        let quit = async {
            if let Some(after) = quit_after {
                tokio::time::sleep(after).await;
                shutdown_tx.send_replace(true);
            }
        };
        // Windows takes about two seconds to refuse a closed loopback port.
        let limit = if quit_after.is_some() { 1 } else { 15 };
        let (outcome, ()) = tokio::time::timeout(std::time::Duration::from_secs(limit), async {
            tokio::join!(session, quit)
        })
        .await
        .unwrap_or_else(|_| panic!("{peer:?}: the session did not end within {limit} s"));
        let status = dom.in_scope(ScopeId::ROOT, || state.peek().status);
        (outcome, status)
    }

    #[tokio::test]
    async fn quitting_cancels_both_a_pending_connection_and_reconnect_backoff() {
        let quit = Some(std::time::Duration::from_millis(300));
        let (outcome, status) = run_against(Peer::Silent, quit).await;
        assert!(outcome.is_ok());
        assert_eq!(status, ConnectionStatus::Connecting);

        let (outcome, status) = run_against(Peer::AdmitsThenDrops, quit).await;
        assert!(outcome.is_ok());
        assert_eq!(status, ConnectionStatus::Reconnecting);
    }

    #[tokio::test]
    async fn a_session_that_never_got_in_ends_on_its_first_failure() {
        let (outcome, status) = run_against(Peer::Absent, None).await;
        assert!(outcome.unwrap_err().starts_with("connect failed"));
        assert_eq!(status, ConnectionStatus::Connecting);
    }

    #[tokio::test]
    async fn closing_gateway_sends_a_close_frame_and_waits_for_the_peer() {
        let (client, server) = tokio::io::duplex(4096);
        let client = WebSocketStream::from_raw_socket(client, Role::Client, None).await;
        let mut server = WebSocketStream::from_raw_socket(server, Role::Server, None).await;
        let (mut tx, mut rx) = client.split();
        let peer = async {
            assert!(matches!(
                server.next().await,
                Some(Ok(WsMessage::Close(None)))
            ));
            server.flush().await.expect("close acknowledgement");
        };
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            tokio::join!(close_gateway_socket(&mut tx, &mut rx), peer);
        })
        .await
        .expect("close handshake completes");
    }

    #[tokio::test]
    async fn an_unresponsive_gateway_cannot_block_exit_forever() {
        let (client, _server) = tokio::io::duplex(4096);
        let client = WebSocketStream::from_raw_socket(client, Role::Client, None).await;
        let (mut tx, mut rx) = client.split();
        tokio::time::timeout(
            std::time::Duration::from_secs(3),
            close_gateway_socket(&mut tx, &mut rx),
        )
        .await
        .expect("exit is bounded");
    }
}

async fn gateway_send<S, R>(
    sink: &mut S,
    rx: &mut R,
    frame: WsMessage,
    operation: &str,
) -> Result<(), String>
where
    S: futures_util::Sink<WsMessage> + Unpin,
    S::Error: std::fmt::Display,
    R: futures_util::Stream<Item = Result<WsMessage, tokio_tungstenite::tungstenite::Error>>
        + Unpin,
{
    let bytes = frame.len();
    let started = std::time::Instant::now();
    gateway_diagnostic(format_args!("send begin op={operation} bytes={bytes}"));
    let result = tokio::time::timeout(
        crate::protocol::GATEWAY_HEARTBEAT_INTERVAL,
        sink.send(frame),
    )
    .await;
    let result = match result {
        Ok(sent) => sent.map_err(|error| format!("gateway send: {error}")),
        Err(_) => Err("gateway send timed out".into()),
    };
    gateway_diagnostic(format_args!(
        "send complete op={operation} ok={} elapsed_ms={}",
        result.is_ok(),
        started.elapsed().as_millis()
    ));
    if let Err(error) = result {
        // A peer may have sent its refusal just before stopping our writes.
        let peer_reason = tokio::time::timeout(std::time::Duration::from_millis(300), async {
            while let Some(Ok(frame)) = rx.next().await {
                match frame {
                    WsMessage::Text(text) => {
                        if let Ok(ServerMessage::Error { message }) = serde_json::from_str(&text) {
                            return Some(message);
                        }
                    }
                    WsMessage::Close(Some(frame)) if !frame.reason.is_empty() => {
                        return Some(frame.reason.to_string());
                    }
                    WsMessage::Close(_) => break,
                    _ => {}
                }
            }
            None
        })
        .await
        .ok()
        .flatten();
        return Err(format!(
            "{error}\nOperation: {operation}\nMessage size: {bytes} bytes\nServer reason: {}",
            peer_reason.as_deref().unwrap_or("not received")
        ));
    }
    Ok(())
}

fn gateway_failure_report(reason: &str, transport: Option<Transport>) -> String {
    let server_reason = reason
        .lines()
        .find_map(|line| line.strip_prefix("Server reason: "))
        .filter(|reason| *reason != "not received");
    let explanation = if let Some(server_reason) = server_reason {
        format!("The server ended the connection. Reason reported by the server: {server_reason}")
    } else if let Some(admission) = reason.strip_prefix("gateway admission:") {
        format!(
            "The server did not accept the session: {}",
            admission.lines().next().unwrap_or(admission).trim()
        )
    } else if reason.contains("sending stopped by peer") {
        "The server stopped accepting data and the connection ended. Error 0 is a transport code; it does not explain why. No readable server reason was received. The server owner can check their logs at the time shown below.".into()
    } else {
        format!(
            "The connection to the server ended: {}",
            reason.lines().next().unwrap_or(reason)
        )
    };
    let transport = transport
        .map(|transport| format!("{transport:?}"))
        .unwrap_or_else(|| "not established".into());
    format!(
        "{explanation}\n\nCopy these details and send them to the server owner:\nError: {reason}\nGromi: {}\nPlatform: {} / {}\nTransport: {transport}\nTime (UTC): {}",
        crate::version::VERSION,
        std::env::consts::OS,
        std::env::consts::ARCH,
        chrono::Utc::now().to_rfc3339()
    )
}

fn reconnect_failure_report(reason: &str, transport: Transport) -> Option<String> {
    let first = reason.lines().next().unwrap_or(reason);
    let server_reason = reason
        .lines()
        .find_map(|line| line.strip_prefix("Server reason: "))
        .filter(|reason| *reason != "not received");
    let stopped = crate::protocol::gateway::HOST_STOPPED;
    if first == stopped || server_reason == Some(stopped) {
        return None;
    }
    let interruption = first == "connection closed"
        || reason.starts_with("recv:")
        || reason.starts_with("gateway send")
        || reason.starts_with("the host stopped answering heartbeat probes")
        || reason.starts_with("connect failed:")
        || reason.starts_with("gateway connection timed out")
        || reason.starts_with("no answer from the host");
    if interruption && server_reason.is_none() {
        return None;
    }
    Some(gateway_failure_report(reason, Some(transport)))
}

/// Retries keep the report of the loss that started them, so a stopped host's
/// redial noise stays hidden; only the server's own words replace it.
fn record_gateway_interruption(state: &mut AppState, reason: &str, was_live: bool) {
    let report = reconnect_failure_report(reason, state.transport);
    if was_live || (report.is_some() && link::server_words(reason).is_some()) {
        state.gateway_failure = report;
    }
}

/// Stable, so roles written before positions were kept apart stay in the
/// order the server sent them.
fn by_position(mut roles: Vec<crate::protocol::Role>) -> Vec<crate::protocol::Role> {
    roles.sort_by_key(|r| r.position);
    roles
}

fn emoji_addresses(s: &AppState) -> Vec<String> {
    s.guild_emojis
        .values()
        .flatten()
        .map(|e| e.image.clone())
        .collect()
}

/// Only the open board's guild: a library can be dozens of files, and a
/// listener never needs them — what they hear arrives over the SFU.
fn sound_addresses(s: &AppState) -> Vec<String> {
    let Some(guild) = s.voice_guild().filter(|_| s.soundboard_open) else {
        return Vec::new();
    };
    s.sounds_of(guild)
        .iter()
        .filter_map(|sound| media_address(&sound.audio))
        .collect()
}

fn media_address(raw: &str) -> Option<String> {
    raw.strip_prefix("media:").map(str::to_string)
}

/// A guild emoji's picture as the bare blob name every cache and `FetchEmoji` key on.
/// Older servers stored some as the `media:` sentinel, which cached the blob twice.
fn bare_emoji(mut emojis: Vec<crate::protocol::GuildEmoji>) -> Vec<crate::protocol::GuildEmoji> {
    for e in &mut emojis {
        if let Some(name) = e.image.strip_prefix("media:") {
            e.image = name.to_string();
        }
    }
    emojis
}

/// Asked-for and not yet answered counts as in flight for this long; after
/// it the address is asked for again. Covers a throttled request, an answer
/// the server cut for size, and a frame lost to a reconnect.
const MEDIA_RETRY_AFTER: std::time::Duration = std::time::Duration::from_secs(8);
const MEDIA_TICK: std::time::Duration = std::time::Duration::from_secs(3);

pub(crate) fn resolve_media(s: &mut AppState, tx: &UnboundedSender<ClientMessage>) {
    let now = std::time::Instant::now();
    // Android can leave the guild rail hidden for the entire server session.
    for image in s
        .guilds
        .iter()
        .filter_map(|guild| guild.icon_image.as_deref())
    {
        if let Some(address) = image.strip_prefix("media:") {
            s.emoji_images.get(address);
        }
    }
    for dm in &s.dms {
        if let Some(address) = s
            .profiles
            .get(&dm.other_pubkey)
            .and_then(|profile| profile.avatar.as_deref())
            .and_then(|image| image.strip_prefix("media:"))
        {
            s.emoji_images.get(address);
        }
    }
    let (loaded, mut wanted) = s.emoji_images.take_work();
    for (address, data) in loaded {
        s.emoji_requested.remove(&address);
        s.emoji_images.insert(address, data);
    }
    wanted.extend(
        s.emoji_requested
            .iter()
            .filter(|(_, asked)| now.duration_since(**asked) >= MEDIA_RETRY_AFTER)
            .map(|(address, _)| address.clone()),
    );
    wanted.sort_unstable();
    wanted.dedup();
    wanted.retain(|address| {
        (!address.starts_with("preview-v2:") || s.server_image_previews)
            && !s.emoji_images.contains_key(address)
            && !s
                .emoji_requested
                .get(address)
                .is_some_and(|asked| now.duration_since(*asked) < MEDIA_RETRY_AFTER)
    });
    for address in &wanted {
        s.emoji_requested.insert(address.clone(), now);
    }
    let (previews, wanted): (Vec<_>, Vec<_>) = wanted
        .into_iter()
        .partition(|address| address.starts_with("preview-v2:"));
    for chunk in previews.chunks(8) {
        let images = chunk
            .iter()
            .filter_map(|s| s.strip_prefix("preview-v2:").map(str::to_owned))
            .collect();
        if tx
            .send(ClientMessage::FetchImagePreviews { images })
            .is_err()
        {
            tracing::debug!("preview session closed");
        }
    }
    for chunk in wanted.chunks(8) {
        crate::media_cache::load(chunk.to_vec(), tx, &s.emoji_images);
    }
}

/// A Ready that `recovering` restores keeps what was selected in the session
/// it restores; the first one of a session starts from the server's defaults,
/// unless a notification tap opened the DM in view (`dm_opened_by_tap`).
fn apply_ready(
    s: &mut AppState,
    ready: ServerMessage,
    recovering: bool,
    tx: &UnboundedSender<ClientMessage>,
    voice_tx: &UnboundedSender<VoiceCmd>,
) {
    let ServerMessage::Ready {
        chat_tools,
        polls,
        events,
        image_previews,
        progressive_image_uploads,
        media_token_refresh,
        mobile_presence_updates,
        user,
        guilds,
        channels,
        members,
        voice_states,
        catalog,
        catalog_total,
        profiles,
        roles,
        emojis,
        sounds,
        activities,
        bot_commands,
        operator,
        default_guild,
        server,
        latest_messages,
    } = ready
    else {
        return;
    };
    s.pending_edits.clear();
    let selected_guild = s.selected_guild;
    let selected_channel = s.selected_channel;
    let tapped = s.dm_opened_by_tap.take();
    let selected_dm = (recovering || tapped.is_some_and(|id| selected_channel == Some(id)))
        && s.dm_mode
        && selected_channel.is_some_and(|id| s.dm_of(id).is_some());
    let local_channel = s.voice.channel_id();
    s.readies = s.readies.wrapping_add(1);
    s.self_user = Some(user);
    s.is_operator = operator;
    s.default_guild = default_guild;
    s.server_info = server;
    s.server_chat_tools = chat_tools;
    s.server_polls = polls;
    s.server_events = events;
    s.server_image_previews = image_previews;
    s.server_progressive_image_uploads = progressive_image_uploads;
    s.server_media_token_refresh = media_token_refresh;
    s.server_mobile_presence_updates = mobile_presence_updates;
    s.guilds = guilds;
    s.channels = channels;
    s.members = members;
    s.voice_states = voice_states;
    if !recovering && !selected_dm {
        s.dm_mode = false;
    }
    s.catalog_total = catalog_total.unwrap_or(catalog.len() as u32);
    s.catalog = catalog;
    s.activity_instances.clear();
    s.profiles = profiles
        .into_iter()
        .map(|p| (p.pubkey.clone(), p))
        .collect();
    crate::media_cache::store_avatars(
        s.profiles
            .values()
            .map(|profile| {
                (
                    profile.pubkey.clone(),
                    profile.avatar.clone(),
                    profile.updated_at,
                )
            })
            .collect(),
    );
    s.activities = activities
        .into_iter()
        .filter_map(|u| u.activity.map(|a| (u.pubkey, a)))
        .collect();
    s.roles = {
        let mut map: std::collections::HashMap<Id, Vec<crate::protocol::Role>> =
            std::collections::HashMap::new();
        for role in roles {
            map.entry(role.guild_id).or_default().push(role);
        }
        for list in map.values_mut() {
            list.sort_by_key(|r| r.position);
        }
        map
    };
    s.guild_emojis = {
        let mut map: std::collections::HashMap<Id, Vec<crate::protocol::GuildEmoji>> =
            std::collections::HashMap::new();
        for e in bare_emoji(emojis) {
            map.entry(e.guild_id).or_default().push(e);
        }
        map
    };
    s.guild_sounds = {
        let mut map: std::collections::HashMap<Id, Vec<crate::protocol::GuildSound>> =
            std::collections::HashMap::new();
        for sound in sounds {
            map.entry(sound.guild_id).or_default().push(sound);
        }
        map
    };
    s.bot_commands = bot_commands
        .into_iter()
        .map(|set| (set.bot_pubkey, set.commands))
        .collect();
    s.command_notes.clear();
    let dm_channels: std::collections::HashSet<_> = s.dms.iter().map(|dm| dm.channel_id).collect();
    s.messages.retain(|id, _| dm_channels.contains(id));
    s.history_loaded.clear();
    // The cache also suppresses duplicate reads, even after the old session's retries stop.
    s.emoji_requested.clear();
    s.emoji_images.forget_in_flight();
    resolve_media(s, tx);
    let mut shares = std::collections::HashMap::<Id, Vec<String>>::new();
    for vs in &s.voice_states {
        if vs.screen_sharing
            && let Some(channel) = vs.channel_id
        {
            shares
                .entry(channel)
                .or_default()
                .push(vs.user_pubkey.clone());
        }
    }
    s.screen_shares = shares;
    if !recovering {
        s.screen_viewing.clear();
    }
    let server_channel = s.server_voice_channel();
    if recovering
        && let Some(channel) = local_channel
        && server_channel != Some(channel)
    {
        let guild = s
            .channels
            .iter()
            .find(|c| c.id == channel)
            .map(|c| c.guild_id);
        let _ = voice_tx.send(VoiceCmd::Disconnect { done: None });
        s.end_voice_locally();
        if guild.is_some() && server_channel.is_none() {
            let _ = tx.send(s.voice.join_message(channel));
        }
    }
    s.status = ConnectionStatus::Ready;
    if recovering && let Some(channel) = local_channel.filter(|c| server_channel == Some(*c)) {
        s.resync_media_key(channel);
    }

    let asked = s.open_guild_on_ready.take();
    let chosen = selected_guild
        .filter(|id| recovering && s.guilds.iter().any(|g| g.id == *id))
        .or_else(|| asked.filter(|id| s.guilds.iter().any(|g| g.id == *id)))
        .or_else(|| default_guild.filter(|id| s.guilds.iter().any(|g| g.id == *id)))
        .or_else(|| s.guilds.first().map(|g| g.id));
    if selected_dm {
        s.selected_guild = chosen;
        s.selected_channel = selected_channel;
    } else if let Some(first) = chosen {
        s.selected_guild = Some(first);
        let chan = selected_channel
            .filter(|id| {
                recovering
                    && s.channels
                        .iter()
                        .any(|c| c.id == *id && c.guild_id == first)
            })
            .or_else(|| s.default_channel_of(first));
        s.selected_channel = chan;
        if let Some(channel_id) = chan {
            let _ = tx.send(ClientMessage::FetchMessages {
                channel_id,
                limit: 50,
                before_ms: None,
            });
        }
    }
    s.prune_read_marks();
    s.note_latest_messages(latest_messages);
    if let Some(join_msg) = s.resume_voice_invite(None) {
        let _ = tx.send(join_msg);
    }
    if let Some(join_msg) = s.rejoin_left_call(chrono::Utc::now().timestamp_millis()) {
        let _ = tx.send(join_msg);
    }
}

pub(crate) fn apply(
    state: &mut Store<AppState>,
    msg: ServerMessage,
    tx: &UnboundedSender<ClientMessage>,
    voice_tx: &UnboundedSender<VoiceCmd>,
) {
    let mut s = state.write();
    match msg {
        // Inside a live session a Ready has nothing to restore over, so it keeps the selection.
        ready @ ServerMessage::Ready { .. } => apply_ready(&mut s, ready, true, tx, voice_tx),
        ServerMessage::MessageHistory {
            channel_id,
            messages,
        } => {
            s.merge_history(channel_id, messages);
            resolve_media(&mut s, tx);
        }
        ServerMessage::FileUploadResult { request_id, error } => {
            s.file_upload_result = Some((request_id, error));
        }
        ServerMessage::MessageSearchResults {
            channel_id,
            request_id,
            messages,
        } => {
            s.message_search = Some((channel_id, request_id, messages));
        }
        ServerMessage::GuildStickers { guild_id, stickers } => {
            s.guild_stickers.insert(guild_id, stickers);
        }
        ServerMessage::MessagePin {
            channel_id,
            message_id,
            pinned,
        } => {
            if let Some(messages) = s.messages.get_mut(&channel_id) {
                for message in messages.iter_mut().filter(|m| m.id == message_id) {
                    message.pinned = pinned;
                }
            }
            if let Some((cid, _, messages)) = &mut s.message_search
                && *cid == channel_id
            {
                for message in messages.iter_mut().filter(|m| m.id == message_id) {
                    message.pinned = pinned;
                }
            }
        }
        ServerMessage::MessageCreate(m) => {
            if s.complete_pending_image(&m) {
                return;
            }
            let cid = m.channel_id;
            let is_dm = !s.channels.iter().any(|c| c.id == cid);
            if is_dm && s.dm_of(cid).is_none() {
                s.dms.push(crate::state::DmInfo {
                    channel_id: cid,
                    other_pubkey: m.author.pubkey.clone(),
                });
            }
            let author_is_self = s
                .self_user
                .as_ref()
                .map(|u| u.pubkey == m.author.pubkey)
                .unwrap_or(false);
            let viewing = if is_dm {
                s.watched_dm() == Some(cid)
            } else {
                s.selected_channel == Some(cid) && !s.dm_mode
            };
            if let Some(set) = s.typing.get_mut(&cid) {
                set.remove(&m.author.pubkey);
            }
            let has_image = m.image.is_some();
            if !s.insert_message(cid, m) {
                return;
            }
            if is_dm && !author_is_self && !viewing {
                s.change_dm_unread(cid, crate::state::UnreadChange::Arrived);
            }
            if s.should_ring(cid, author_is_self, viewing) {
                if is_dm {
                    s.dm_notify_tick = s.dm_notify_tick.wrapping_add(1);
                } else {
                    s.notify_tick = s.notify_tick.wrapping_add(1);
                }
            }
            if has_image {
                resolve_media(&mut s, tx);
            }
        }
        ServerMessage::GuildJoined {
            guild,
            channels,
            members,
            roles,
            emojis,
            sounds,
            voice_states,
            latest_messages,
        } => {
            let gid = guild.id;
            let revision = s
                .guild_join_confirmation
                .map_or(0, |(revision, _)| revision)
                .wrapping_add(1);
            s.guild_join_confirmation = Some((revision, gid));
            if !s.guilds.iter().any(|g| g.id == gid) {
                s.guilds.push(guild);
            }
            s.roles.insert(gid, by_position(roles));
            s.guild_emojis.insert(gid, bare_emoji(emojis));
            s.guild_sounds.insert(gid, sounds);
            resolve_media(&mut s, tx);
            s.voice_states.retain(|v| v.guild_id != gid);
            s.voice_states.extend(voice_states);
            for ch in channels {
                if !s.channels.iter().any(|c| c.id == ch.id) {
                    s.channels.push(ch);
                }
            }
            for m in members {
                let existing = s
                    .members
                    .iter_mut()
                    .find(|x| x.guild_id == m.guild_id && x.user.pubkey == m.user.pubkey);
                match existing {
                    Some(slot) => *slot = m,
                    None => s.members.push(m),
                }
            }
            s.dm_mode = false;
            s.selected_guild = Some(gid);
            let first_text = s.default_channel_of(gid);
            s.selected_channel = first_text;
            if let Some(channel_id) = first_text
                && !s.history_loaded.contains(&channel_id)
            {
                let _ = tx.send(ClientMessage::FetchMessages {
                    channel_id,
                    limit: 50,
                    before_ms: None,
                });
            }
            s.note_latest_messages(latest_messages);
            if let Some(join_msg) = s.resume_voice_invite(Some(gid)) {
                let _ = tx.send(join_msg);
            }
        }
        ServerMessage::GuildCatalog {
            guilds,
            offset,
            total,
        } => {
            if offset == 0 {
                s.catalog = guilds;
            } else {
                s.catalog.extend(guilds);
            }
            s.catalog_total = total;
            s.catalog_revision = s.catalog_revision.wrapping_add(1);
        }
        ServerMessage::GuildDelete { guild_id } => {
            s.guilds.retain(|g| g.id != guild_id);
            let removed: Vec<Id> = s
                .channels
                .iter()
                .filter(|c| c.guild_id == guild_id)
                .map(|c| c.id)
                .collect();
            s.channels.retain(|c| c.guild_id != guild_id);
            s.members.retain(|m| m.guild_id != guild_id);
            s.roles.remove(&guild_id);
            s.bans.remove(&guild_id);
            s.ban_next.remove(&guild_id);
            s.invites.remove(&guild_id);
            s.integrations.remove(&guild_id);
            for cid in &removed {
                s.messages.remove(cid);
                s.history_loaded.remove(cid);
                s.channel_unread.remove(cid);
                s.channel_mentions.remove(cid);
            }
            if s.selected_guild == Some(guild_id) {
                let next = s.guilds.first().map(|g| g.id);
                s.selected_guild = next;
                s.selected_channel = next.and_then(|gid| s.default_channel_of(gid));
                if let Some(channel_id) = s.selected_channel
                    && !s.history_loaded.contains(&channel_id)
                {
                    let _ = tx.send(ClientMessage::FetchMessages {
                        channel_id,
                        limit: 50,
                        before_ms: None,
                    });
                }
            }
        }
        ServerMessage::ProfileUpdate(profile) => {
            crate::dlog!(
                "[profile] ProfileUpdate pubkey={} avatar={} banner={}",
                &profile.pubkey[..profile.pubkey.len().min(8)],
                profile.avatar.is_some(),
                profile.banner.is_some()
            );
            crate::media_cache::store_avatars(vec![(
                profile.pubkey.clone(),
                profile.avatar.clone(),
                profile.updated_at,
            )]);
            s.profiles.insert(profile.pubkey.clone(), profile);
            resolve_media(&mut s, tx);
        }
        ServerMessage::ActivityUpdate(update) => match update.activity {
            Some(activity) => {
                s.activities.insert(update.pubkey, activity);
            }
            None => {
                s.activities.remove(&update.pubkey);
            }
        },
        ServerMessage::ReactionUpdate {
            channel_id,
            message_id,
            emoji,
            user_pubkey,
            added,
        } => {
            if let Some(msgs) = s.messages.get_mut(&channel_id)
                && let Some(msg) = msgs.iter_mut().find(|m| m.id == message_id)
            {
                crate::protocol::apply_reaction(&mut msg.reactions, &emoji, &user_pubkey, added);
            }
        }
        ServerMessage::GuildEvents { guild_id, events } => {
            s.guild_events.insert(guild_id, events);
        }
        ServerMessage::PollUpdate {
            channel_id,
            message_id,
            counts,
            voters,
            closed_at,
            mine,
        } => {
            if let Some(poll) = s
                .messages
                .get_mut(&channel_id)
                .and_then(|msgs| msgs.iter_mut().find(|m| m.id == message_id))
                .and_then(|m| m.poll.as_mut())
            {
                poll.counts = counts;
                poll.voters = voters;
                poll.closed_at = closed_at;
                // Only the voter's own copy carries it; everyone else keeps theirs.
                if let Some(mine) = mine {
                    poll.mine = mine;
                }
            }
        }
        ServerMessage::TypingUpdate {
            channel_id,
            user_pubkey,
            username,
        } => {
            s.typing
                .entry(channel_id)
                .or_default()
                .insert(user_pubkey, (username, std::time::Instant::now()));
        }
        ServerMessage::DefaultGuild { guild_id } => {
            s.default_guild = guild_id;
        }
        ServerMessage::ServerInfo(info) => {
            s.server_info = info;
        }
        ServerMessage::ServerSettings { view } => {
            s.server_settings = Some(view);
        }
        ServerMessage::GuildUpdate(guild) => {
            if let Some(slot) = s.guilds.iter_mut().find(|g| g.id == guild.id) {
                *slot = guild;
            }
            resolve_media(&mut s, tx);
        }
        ServerMessage::GuildIntegrations { guild_id, bots } => {
            s.integrations.insert(guild_id, bots);
        }
        ServerMessage::ServerAgents { agents } => {
            s.server_agents = agents;
        }
        ServerMessage::ServerApps {
            policy,
            approved,
            banned,
            installs,
        } => {
            s.server_apps = Some(crate::state::ServerApps {
                policy,
                approved,
                banned,
                installs,
            });
        }
        ServerMessage::OfferedAgents { agents } => {
            s.offered_agents = agents;
        }
        // Sent only to an app's bot.
        ServerMessage::BundleWanted { .. } | ServerMessage::AppUninstalled { .. } => {}
        ServerMessage::AppManifestEvent { bot_pubkey, event } => {
            s.app_manifest_events.insert(bot_pubkey, event);
        }
        ServerMessage::GuildActivities {
            guild_id,
            activities,
        } => {
            s.guild_activities.insert(guild_id, activities);
        }
        ServerMessage::GuildBlocklists {
            guild_id,
            curators,
            lists,
        } => {
            s.guild_blocklists.insert(guild_id, (curators, lists));
        }
        ServerMessage::ActivityInstances {
            channel_id,
            instances,
        } => {
            s.activity_instances.insert(channel_id, instances);
        }
        ServerMessage::GuildActivityInstances {
            guild_id,
            instances,
        } => {
            let guild_channels: Vec<Id> = s
                .channels
                .iter()
                .filter(|c| c.guild_id == guild_id)
                .map(|c| c.id)
                .collect();
            for channel_id in guild_channels {
                s.activity_instances.remove(&channel_id);
            }
            for instance in instances {
                s.activity_instances
                    .entry(instance.channel_id)
                    .or_default()
                    .push(instance);
            }
        }
        ServerMessage::ActivityStarted { instance } => {
            s.activity_instances
                .entry(instance.channel_id)
                .or_default()
                .retain(|i| i.id != instance.id);
            s.activity_instances
                .entry(instance.channel_id)
                .or_default()
                .push(instance.clone());
            crate::ports::activity(crate::ports::Inbound::Started(instance));
        }
        ServerMessage::ActivityEvent {
            instance_id,
            from,
            data,
        } => {
            crate::ports::activity(crate::ports::Inbound::Event {
                instance_id,
                from,
                data,
            });
        }
        ServerMessage::BotCommands(set) => {
            s.bot_commands.insert(set.bot_pubkey, set.commands);
        }
        ServerMessage::CommandResponse {
            invocation_id,
            bot_pubkey,
            channel_id,
            content,
            ..
        } => {
            s.command_notes.push(crate::state::CommandNote {
                invocation_id,
                bot_pubkey,
                channel_id,
                content,
            });
            let over = s
                .command_notes
                .len()
                .saturating_sub(crate::state::MAX_COMMAND_NOTES);
            s.command_notes.drain(..over);
        }
        ServerMessage::CommandInvoked(_) => {
            tracing::warn!("ignoring a bot invocation sent to a person");
        }
        ServerMessage::GuildRoles { guild_id, roles } => {
            s.roles.insert(guild_id, by_position(roles));
        }
        ServerMessage::GuildEmojis { guild_id, emojis } => {
            s.guild_emojis.insert(guild_id, bare_emoji(emojis));
            resolve_media(&mut s, tx);
        }
        ServerMessage::GuildSounds { guild_id, sounds } => {
            s.guild_sounds.insert(guild_id, sounds);
            resolve_media(&mut s, tx);
        }
        ServerMessage::SoundPlayed {
            channel_id,
            user_pubkey,
            sound_id,
        } => {
            let name = s
                .channels
                .iter()
                .find(|c| c.id == channel_id)
                .and_then(|c| s.guild_sounds.get(&c.guild_id))
                .and_then(|list| list.iter().find(|x| x.id == sound_id))
                .map(|x| x.name.clone());
            if let Some(name) = name {
                s.recent_sounds
                    .insert(user_pubkey, (name, std::time::Instant::now()));
            }
        }
        ServerMessage::ImagePreviews { blobs } => {
            for blob in blobs {
                let key = format!("preview-v2:{}", blob.image);
                s.emoji_requested.remove(&key);
                s.emoji_images.insert_preview(
                    key,
                    std::sync::Arc::new(blob.data_url),
                    blob.original,
                );
            }
        }
        ServerMessage::EmojiBlobs { blobs } => {
            // A disconnected community has no gateway to reload its icon.
            let mut shared = emoji_addresses(&s);
            shared.extend(sound_addresses(&s));
            shared.extend(
                s.guilds
                    .iter()
                    .filter_map(|guild| guild.icon_image.as_deref().and_then(media_address)),
            );
            shared.extend(
                s.profiles
                    .values()
                    .filter_map(|profile| profile.avatar.as_deref().and_then(media_address)),
            );
            for blob in blobs {
                let data = std::sync::Arc::new(blob.data_url);
                if !data.is_empty() && shared.contains(&blob.image) {
                    crate::media_cache::store(&blob.image, data.clone());
                }
                s.emoji_requested.remove(&blob.image);
                s.emoji_images.insert_shared(blob.image, data);
            }
        }
        ServerMessage::MemberUpdate(member) => {
            if !member.bot
                && let Some(user) = s
                    .self_user
                    .as_mut()
                    .filter(|u| u.pubkey == member.user.pubkey)
            {
                user.username.clone_from(&member.user.username);
            }
            let existing = s
                .members
                .iter_mut()
                .find(|x| x.guild_id == member.guild_id && x.user.pubkey == member.user.pubkey);
            match existing {
                Some(slot) => *slot = member,
                None => s.members.push(member),
            }
        }
        ServerMessage::MemberRemove {
            guild_id,
            user_pubkey,
        } => {
            if s.removal_holds_key(guild_id, &user_pubkey) {
                s.pending_rekey = true;
            }
            s.members
                .retain(|m| !(m.guild_id == guild_id && m.user.pubkey == user_pubkey));
        }
        ServerMessage::GuildInvite { guild_id, code, .. } => {
            s.invites.insert(guild_id, code);
        }
        ServerMessage::GuildBans {
            guild_id,
            users,
            after,
            next,
        } => {
            let list = s.bans.entry(guild_id).or_default();
            if after.is_none() {
                list.clear();
            }
            list.extend(users);
            list.sort_by(|a, b| a.pubkey.cmp(&b.pubkey));
            list.dedup_by(|a, b| a.pubkey == b.pubkey);
            s.ban_next.remove(&guild_id);
            if let Some(cursor) = next.filter(|c| after.as_ref().is_none_or(|a| c > a)) {
                #[cfg(feature = "ui")]
                s.ban_next.insert(guild_id, cursor);
                #[cfg(not(feature = "ui"))]
                if tx
                    .send(ClientMessage::FetchBans {
                        guild_id,
                        after: Some(cursor),
                        limit: Some(200),
                    })
                    .is_err()
                {
                    tracing::debug!("session closed while paging bans");
                }
            }
        }
        ServerMessage::GuildBanUpdate {
            guild_id,
            user,
            banned,
        } => {
            if let Some(list) = s.bans.get_mut(&guild_id) {
                list.retain(|u| u.pubkey != user.pubkey);
                if banned {
                    list.push(user);
                }
            }
        }
        ServerMessage::AuditLog { guild_id, entries } => {
            s.audit_logs.insert(guild_id, entries);
        }
        ServerMessage::JoinChallenge {
            guild_id,
            guild_name,
            gate,
            rules,
            pow_challenge,
            pow_difficulty,
            invite_code,
        } => {
            use crate::protocol::JoinGate;
            let tx = tx.clone();
            let pending_code = invite_code.clone();
            let resend = move |accept: bool, pow_nonce: Option<String>| {
                let msg = match &invite_code {
                    Some(code) => ClientMessage::JoinByInvite {
                        code: code.clone(),
                        accept,
                        pow_nonce,
                    },
                    None => ClientMessage::JoinGuild {
                        guild_id,
                        accept,
                        pow_nonce,
                    },
                };
                let _ = tx.send(msg);
            };
            match gate {
                JoinGate::Open => resend(false, None),
                JoinGate::Rules => {
                    s.rules_prompt = Some(crate::state::RulesPrompt {
                        guild_id,
                        guild_name: guild_name.or_else(|| {
                            s.catalog
                                .iter()
                                .find(|g| g.id == guild_id)
                                .map(|g| g.name.clone())
                        }),
                        rules: rules.unwrap_or_default(),
                        invite_code: pending_code,
                    });
                }
                JoinGate::Pow => {
                    if let (Some(challenge), Some(bits)) = (pow_challenge, pow_difficulty) {
                        crate::service_task::spawn(async move {
                            let nonce = solve_pow(&challenge, bits);
                            resend(false, Some(nonce));
                        });
                    }
                }
            }
        }
        ServerMessage::ChannelCreate(ch) => {
            if !s.channels.iter().any(|c| c.id == ch.id) {
                s.channels.push(ch);
            }
        }
        ServerMessage::ChannelUpdate(ch) => {
            if let Some(slot) = s.channels.iter_mut().find(|c| c.id == ch.id) {
                *slot = ch;
            }
        }
        ServerMessage::ChannelDelete {
            guild_id,
            channel_id,
        } => {
            s.channels.retain(|c| c.id != channel_id);
            s.channel_unread.remove(&channel_id);
            s.channel_mentions.remove(&channel_id);
            s.messages.remove(&channel_id);
            s.history_loaded.remove(&channel_id);
            s.typing.remove(&channel_id);
            s.screen_shares.remove(&channel_id);
            if s.selected_channel == Some(channel_id) {
                let next = s.default_channel_of(guild_id);
                s.selected_channel = next;
                if let Some(cid) = next
                    && !s.history_loaded.contains(&cid)
                {
                    let _ = tx.send(ClientMessage::FetchMessages {
                        channel_id: cid,
                        limit: 50,
                        before_ms: None,
                    });
                }
            }
        }
        ServerMessage::MessageUpdate {
            channel_id,
            message_id,
            content,
            edited_at,
        } => s.apply_message_edit(channel_id, message_id, content, edited_at),
        ServerMessage::MessageDelete {
            channel_id,
            message_id,
        } => s.delete_message_locally(channel_id, message_id),
        ServerMessage::ScreenShareState {
            channel_id,
            sharers,
        } => {
            if sharers.is_empty() {
                s.screen_shares.remove(&channel_id);
            } else {
                s.screen_shares.insert(channel_id, sharers);
            }
            let active: std::collections::HashSet<String> =
                s.screen_shares.values().flatten().cloned().collect();
            s.screen_viewing.retain(|pk| active.contains(pk));
        }
        ServerMessage::MemberJoin(member) => {
            let exists = s
                .members
                .iter_mut()
                .find(|m| m.guild_id == member.guild_id && m.user.pubkey == member.user.pubkey);
            match exists {
                Some(existing) => *existing = member,
                None => s.members.push(member),
            }
        }
        ServerMessage::MemberLeave {
            guild_id,
            user_pubkey,
        } => {
            if let Some(m) = s
                .members
                .iter_mut()
                .find(|m| m.guild_id == guild_id && m.user.pubkey == user_pubkey)
            {
                m.online = false;
                m.mobile = false;
            }
        }
        ServerMessage::MediaKey {
            channel_id,
            from,
            epoch,
            blob,
        } => {
            let Some(identity) = s.identity.clone() else {
                return;
            };
            // The call the server has us in, not the one we are still leaving:
            // the key in use is global, so a late one for another call replaces ours.
            if s.key_channel() != Some(channel_id) {
                tracing::debug!(%from, epoch, "ignoring a media key for a call we are not in");
                return;
            }
            let key = match crate::mediakey::open(&blob, &from, epoch, &identity) {
                Ok(key) => key,
                Err(e) => {
                    tracing::warn!(%from, epoch, error = %e, "could not open a media key");
                    return;
                }
            };
            let held = s.media_key.held_for(channel_id);
            match crate::mediakey::judge(held, (epoch, key)) {
                crate::mediakey::Verdict::Keep => {
                    tracing::trace!(%from, epoch, "already running this key");
                }
                crate::mediakey::Verdict::Adopt => {
                    tracing::info!(%from, epoch, "media key accepted");
                    s.adopt_media_key(channel_id, (epoch, key));
                    s.media_undecryptable = false;
                }
                crate::mediakey::Verdict::Answer => {
                    let Some(ours) = held.filter(|_| s.shares_keys_for(channel_id)) else {
                        return;
                    };
                    tracing::info!(%from, epoch, ours = ours.0, "answering a losing media key with ours");
                    match crate::mediakey::seal(&ours.1, &from, ours.0, &identity) {
                        Ok(blob) => {
                            let _ = tx.send(ClientMessage::ShareMediaKey {
                                channel_id,
                                to: from.clone(),
                                epoch: ours.0,
                                blob,
                            });
                            crate::mediakey::note_sent(channel_id, &from, ours);
                        }
                        Err(e) => tracing::warn!(%from, error = %e, "could not seal our media key"),
                    }
                }
            }
        }
        ServerMessage::VoiceStateUpdate(vs) => {
            if vs.channel_id.is_none() {
                s.peer_routes.remove(&vs.user_pubkey);
                crate::mediakey::forget_member(&vs.user_pubkey);
                s.voice_turnover = s.voice_turnover.wrapping_add(1);
            }
            let mut vs = vs;
            let self_pubkey = s.self_user.as_ref().map(|u| u.pubkey.clone());
            let is_self = self_pubkey.as_deref() == Some(vs.user_pubkey.as_str());
            let previous_channel = s
                .voice_states
                .iter()
                .find(|previous| previous.user_pubkey == vs.user_pubkey)
                .and_then(|previous| previous.channel_id);
            if should_play_peer_join(
                previous_channel,
                vs.channel_id,
                is_self,
                [
                    s.voice.channel_id(),
                    s.voice.joining_channel_id(),
                    s.server_voice_channel(),
                ],
            ) {
                crate::native_sounds::play("peer-join");
            }
            if is_self {
                crate::dlog!(
                    "[net] VoiceStateUpdate(self) channel={:?} muted={} deafened={} speaking={} phase={:?}",
                    vs.channel_id,
                    vs.muted,
                    vs.deafened,
                    vs.speaking,
                    s.voice.phase()
                );
            }

            if is_self
                && let Some(channel) = vs.channel_id
                && s.voice_event(VoiceEvent::Placed(channel))
            {
                let (muted, deafened) = (s.voice.muted(), s.voice.deafened());
                // Older hosts ignore join preferences; their initial echo must not open the mic.
                if vs.muted != muted || vs.deafened != deafened {
                    let _ = tx.send(ClientMessage::SetVoiceMute { muted, deafened });
                    vs.muted = muted;
                    vs.deafened = deafened;
                }
            }

            let existing_idx = s
                .voice_states
                .iter()
                .position(|v| v.user_pubkey == vs.user_pubkey);
            match existing_idx {
                Some(i) => {
                    if vs.channel_id.is_some() {
                        s.voice_states[i] = vs.clone();
                    } else {
                        s.voice_states.remove(i);
                    }
                }
                None => {
                    if vs.channel_id.is_some() {
                        s.voice_states.push(vs.clone());
                    }
                }
            }

            if !vs.screen_sharing || vs.channel_id.is_none() {
                s.screen_viewing.unwatch(&vs.user_pubkey);
            }

            if is_self {
                if vs.channel_id.is_some()
                    && let Some(followup) = s.voice.change_mute(MuteChange::Server {
                        muted: vs.muted,
                        deafened: vs.deafened,
                    })
                {
                    for command in followup.audio() {
                        let _ = voice_tx.send(command);
                    }
                }
                if vs.channel_id.is_none() && s.voice.phase() != VoicePhase::Idle {
                    eprintln!("[net] server says we're out of voice — forcing Idle");
                    let _ = voice_tx.send(VoiceCmd::Disconnect { done: None });
                    s.end_voice_locally();
                }
                // A call left before its token never reached `end_voice_locally`.
                if s.media_key_is_stale() && vs.channel_id.is_none() {
                    s.drop_media_key();
                }
            }
        }
        ServerMessage::VoiceToken {
            channel_id,
            voice_location,
            livekit_url,
            alternate_urls,
            route_revision,
            token,
            ice_servers,
        } => {
            eprintln!("[net] VoiceToken channel={channel_id} url={livekit_url}");
            let call = crate::voice_session::VoiceCall {
                channel: channel_id,
                route: route_revision,
            };
            let stale = call.grant_is_stale(s.voice_call());
            // Last, after every address the host offered: direct media beats a
            // tunnel, and the gateway serves /sfu only for its own SFU.
            let mut alternate_urls = alternate_urls;
            if voice_location.as_deref() == Some("host")
                && let Some(tunnel) = s.sfu_tunnel_url.clone()
                && tunnel != livekit_url
                && !alternate_urls.contains(&tunnel)
            {
                alternate_urls.push(tunnel);
            }
            tracing::info!(
                %channel_id,
                location = ?voice_location,
                url = %livekit_url,
                alternates = ?alternate_urls,
                revision = route_revision,
                ice_urls = ?crate::protocol::ice_urls(&ice_servers),
                ignored = stale,
                "voice route: grant received"
            );
            if stale {
                return;
            }
            s.voice_route_revision = route_revision;
            if call.on_shared_sfu()
                && let Some(host) = &mut s.host_info
            {
                host.voice_bundled = false;
                host.livekit_url = livekit_url.clone();
                host.voice_reason =
                    "Local voice endpoints failed; this session now uses Signpost voice.".into();
            }
            s.voice_event(VoiceEvent::Granted(channel_id));
            s.voice_endpoint = None;
            s.ice_servers = ice_servers.clone();
            s.voice_location = voice_location;
            s.voice_send_route = None;
            s.voice_receive_route = None;
            let _ = voice_tx.send(VoiceCmd::Connect {
                livekit_url,
                alternate_urls,
                call,
                report_tx: tx.clone(),
                token,
                ice_servers,
            });
        }
        ServerMessage::MediaToken {
            channel_id,
            route_revision,
            kind,
            request_id,
            token,
            ice_servers,
        } => {
            crate::media_tokens::accept(
                &mut s,
                channel_id,
                route_revision,
                kind,
                request_id,
                token,
                ice_servers,
            );
        }
        ServerMessage::ScreenToken {
            channel_id,
            route_revision,
            livekit_url,
            token,
            audio_token,
            video_token,
            viewer_token,
            ice_servers,
            ..
        } => {
            let call = crate::voice_session::VoiceCall {
                channel: channel_id,
                route: route_revision,
            };
            if call.grant_is_stale(s.voice_call()) {
                return;
            }
            let livekit_url = s.voice_endpoint.clone().unwrap_or(livekit_url);
            s.ice_servers = ice_servers;
            s.screen_token = Some((livekit_url.clone(), token));
            s.screen_audio_token =
                (!audio_token.is_empty()).then_some((livekit_url.clone(), audio_token));
            s.screen_video_token =
                (!video_token.is_empty()).then_some((livekit_url.clone(), video_token));
            s.screen_viewer_token =
                (!viewer_token.is_empty()).then_some((livekit_url, viewer_token));
        }
        ServerMessage::VoiceRouteChanged {
            livekit_url,
            reason,
        } => {
            tracing::warn!(url = %livekit_url, %reason, "voice route: server moved the session");
            s.voice_route_revision = crate::voice_session::SHARED_SFU_ROUTE;
            if let Some(host) = &mut s.host_info {
                host.voice_bundled = false;
                host.livekit_url = livekit_url;
                host.voice_reason = reason;
            }
        }
        ServerMessage::ConnectionRouteUpdate {
            channel_id,
            user_pubkey,
            gateway,
            voice_send,
            voice_receive,
        } => {
            if s.server_voice_channel() == Some(channel_id) {
                s.peer_routes.insert(
                    user_pubkey,
                    crate::state::PeerRoutes {
                        gateway,
                        sent: voice_send,
                        received: voice_receive,
                    },
                );
            }
        }
        ServerMessage::Error { message } => {
            s.voice_event(VoiceEvent::JoinRefused);
            tracing::warn!(server_error = %message);
            s.error_toast = Some(message);
        }
        ServerMessage::Hello { .. } => {
            tracing::warn!("ignoring late Hello frame from server");
        }
    }
}

/// `ours` is the room dialled, the join pending and the server's placement: between
/// our own placement and its grant the first two are both empty.
fn should_play_peer_join(
    previous: Option<Id>,
    next: Option<Id>,
    is_self: bool,
    ours: [Option<Id>; 3],
) -> bool {
    !is_self && next.is_some() && previous != next && ours.contains(&next)
}

#[cfg(all(test, feature = "ui"))]
mod tests {
    use super::*;

    #[test]
    fn a_guild_emoji_is_keyed_by_its_bare_blob_name() {
        let name = format!("{}.png", "a".repeat(64));
        let emoji = |image: String| crate::protocol::GuildEmoji {
            id: Id::new_v4(),
            guild_id: Id::new_v4(),
            shortcode: "wave".into(),
            image,
            added_by: String::new(),
            created_ms: 0,
        };
        let bare = bare_emoji(vec![emoji(format!("media:{name}")), emoji(name.clone())]);
        assert!(
            bare.iter().all(|e| e.image == name),
            "one key per blob: {bare:?}"
        );
    }
    use crate::render_check::Checked;
    use dioxus::prelude::*;

    #[tokio::test]
    async fn hidden_guild_logos_and_known_dm_avatars_are_requested_once() {
        let root = crate::identity::test_config_dir();
        let mut state = AppState::empty();
        let logo = format!("{}.png", "a".repeat(64));
        let avatar = format!("{}.png", "b".repeat(64));
        let peer = "cd".repeat(32);
        state.guilds.push(
            serde_json::from_value(serde_json::json!({
                "id": Id::new_v4(), "name": "Community", "owner_pubkey": "",
                "icon_image": format!("media:{logo}")
            }))
            .unwrap(),
        );
        state.dms.push(crate::state::DmInfo {
            channel_id: Id::new_v4(),
            other_pubkey: peer.clone(),
        });
        state.profiles.insert(
            peer.clone(),
            crate::protocol::Profile {
                pubkey: peer,
                avatar: Some(format!("media:{avatar}")),
                ..Default::default()
            },
        );
        let (tx, mut rx) = unbounded_channel();
        resolve_media(&mut state, &tx);
        let Some(ClientMessage::FetchEmoji { mut images }) =
            tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv())
                .await
                .unwrap()
        else {
            panic!("missing image request")
        };
        images.sort();
        assert_eq!(images, [logo, avatar]);
        resolve_media(&mut state, &tx);
        assert!(rx.try_recv().is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn community_logo_is_saved_before_the_session_cache_is_cleared() {
        let root = crate::identity::test_config_dir();
        let address = format!("{}.png", "c".repeat(64));
        const DATA: &str = "data:image/png;base64,logo";
        let mut dom = dioxus::prelude::VirtualDom::new_with_props(
            |address: String| {
                let mut state = use_signal(AppState::empty);
                use_hook(move || {
                    state.write().guilds.push(
                        serde_json::from_value(serde_json::json!({
                            "id": Id::new_v4(), "name": "Community", "owner_pubkey": "",
                            "icon_image": format!("media:{address}")
                        }))
                        .unwrap(),
                    );
                    let (tx, _) = unbounded_channel();
                    let (voice_tx, _) = unbounded_channel();
                    apply(
                        &mut state,
                        ServerMessage::EmojiBlobs {
                            blobs: vec![crate::protocol::EmojiBlob {
                                image: address.clone(),
                                data_url: DATA.into(),
                            }],
                        },
                        &tx,
                        &voice_tx,
                    );
                    assert!(state.peek().emoji_images.contains_key(&address));
                    state.write().clear_server_session();
                    assert!(!state.peek().emoji_images.contains_key(&address));
                });
                rsx! {}
            },
            address.clone(),
        );
        dom.rebuild_checked();
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                if crate::emoji::load_cached(&address).as_deref() == Some(DATA) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the disconnected community's logo must remain on disk");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn peer_join_sound_tracks_voice_events_during_entry_and_live_calls_only() {
        let channel = Id::new_v4();
        let other = Id::new_v4();
        let dialled = [Some(channel), None, None];
        let pending = [None, Some(channel), None];
        let placed = [None, None, Some(channel)];

        assert!(should_play_peer_join(None, Some(channel), false, pending));
        assert!(should_play_peer_join(None, Some(channel), false, dialled));
        assert!(should_play_peer_join(None, Some(channel), false, placed));
        assert!(should_play_peer_join(
            Some(other),
            Some(channel),
            false,
            dialled
        ));
        assert!(!should_play_peer_join(
            Some(channel),
            Some(channel),
            false,
            dialled
        ));
        assert!(!should_play_peer_join(
            None,
            Some(channel),
            false,
            [None; 3]
        ));
        assert!(!should_play_peer_join(
            None,
            Some(channel),
            false,
            [Some(other), None, Some(other)]
        ));
        assert!(!should_play_peer_join(None, Some(channel), true, dialled));
        assert!(!should_play_peer_join(Some(channel), None, false, dialled));
    }

    #[test]
    fn rules_prompts_use_the_challenge_name_without_a_catalog_and_fall_back_for_old_hosts() {
        fn harness() -> Element {
            let mut state = use_signal(AppState::empty);
            use_hook(move || {
                let guild_id = Id::new_v4();
                let (tx, _messages) = unbounded_channel();
                let (voice_tx, _native) = unbounded_channel();
                let challenge = |guild_name| ServerMessage::JoinChallenge {
                    guild_id,
                    guild_name,
                    gate: crate::protocol::JoinGate::Rules,
                    rules: Some("Be nice.".into()),
                    invite_code: Some("private-invite".into()),
                    pow_challenge: None,
                    pow_difficulty: None,
                };
                apply(
                    &mut state,
                    challenge(Some("Private community".into())),
                    &tx,
                    &voice_tx,
                );
                {
                    let s = state.read();
                    assert!(s.catalog.is_empty());
                    let prompt = s.rules_prompt.as_ref().unwrap();
                    assert_eq!(prompt.guild_name.as_deref(), Some("Private community"));
                    assert_eq!(prompt.invite_code.as_deref(), Some("private-invite"));
                    assert_eq!(prompt.rules, "Be nice.");
                }
                apply(&mut state, challenge(None), &tx, &voice_tx);
                assert!(
                    state
                        .read()
                        .rules_prompt
                        .as_ref()
                        .unwrap()
                        .guild_name
                        .is_none()
                );
                state.write().catalog.push(crate::protocol::GuildSummary {
                    id: guild_id,
                    name: "Catalog name".into(),
                    icon: None,
                    member_count: 0,
                });
                apply(&mut state, challenge(None), &tx, &voice_tx);
                assert_eq!(
                    state
                        .read()
                        .rules_prompt
                        .as_ref()
                        .unwrap()
                        .guild_name
                        .as_deref(),
                    Some("Catalog name")
                );
                apply(
                    &mut state,
                    challenge(Some("Updated name".into())),
                    &tx,
                    &voice_tx,
                );
                assert_eq!(
                    state
                        .read()
                        .rules_prompt
                        .as_ref()
                        .unwrap()
                        .guild_name
                        .as_deref(),
                    Some("Updated name")
                );
            });
            rsx! {}
        }
        VirtualDom::new(harness).rebuild_checked();
    }

    /// Two devices of one account read the same voice state, and the server relays
    /// keys only for the one holding the call: the other's sends reach nobody.
    #[test]
    fn only_the_device_in_the_call_answers_a_key_and_a_leave_makes_it_owed_again() {
        fn harness() -> Element {
            let mut state = use_signal(AppState::empty);
            use_hook(move || {
                let (channel, guild) = (Id::new_v4(), Id::new_v4());
                let me = crate::identity::Identity::restore_from_private_key("11".repeat(32), "me")
                    .expect("identity");
                let peer =
                    crate::identity::Identity::restore_from_private_key("22".repeat(32), "peer")
                        .expect("identity");
                let in_call = |pubkey: &str, channel_id| crate::protocol::VoiceState {
                    user_pubkey: pubkey.to_string(),
                    guild_id: guild,
                    channel_id,
                    muted: false,
                    deafened: false,
                    speaking: false,
                    camera_on: false,
                    screen_sharing: false,
                    screen_watching: Vec::new(),
                    camera_watching: Vec::new(),
                };
                let ours = (2, [1; crate::mediakey::KEY_LEN]);
                {
                    let mut s = state.write();
                    s.self_user = Some(crate::protocol::User {
                        pubkey: me.pubkey.clone(),
                        username: "me".into(),
                    });
                    s.identity = Some(me.clone());
                    s.voice_states = vec![
                        in_call(&me.pubkey, Some(channel)),
                        in_call(&peer.pubkey, Some(channel)),
                    ];
                    s.media_key = crate::mediakey::CallKey::force(channel, ours);
                }
                let (tx, mut sent) = unbounded_channel();
                let (voice_tx, _native) = unbounded_channel();
                let losing = || ServerMessage::MediaKey {
                    channel_id: channel,
                    from: peer.pubkey.clone(),
                    epoch: 1,
                    blob: crate::mediakey::seal(&[9; 32], &me.pubkey, 1, &peer).unwrap(),
                };

                assert_eq!(state.peek().key_channel(), Some(channel));
                apply(&mut state, losing(), &tx, &voice_tx);
                assert!(
                    sent.try_recv().is_err(),
                    "the account's other device holds the call"
                );
                assert!(crate::mediakey::owes(channel, &peer.pubkey, ours));

                state
                    .write()
                    .voice
                    .force(crate::voice_session::CallState::Connected(channel));
                apply(&mut state, losing(), &tx, &voice_tx);
                assert!(matches!(
                    sent.try_recv().unwrap(),
                    ClientMessage::ShareMediaKey { to, epoch: 2, .. } if to == peer.pubkey
                ));
                assert!(!crate::mediakey::owes(channel, &peer.pubkey, ours));

                // Their leave and return can be applied before anyone looks at the roster.
                let update =
                    |channel_id| ServerMessage::VoiceStateUpdate(in_call(&peer.pubkey, channel_id));
                apply(&mut state, update(None), &tx, &voice_tx);
                apply(&mut state, update(Some(channel)), &tx, &voice_tx);
                assert!(crate::mediakey::owes(channel, &peer.pubkey, ours));
                assert_eq!(state.peek().voice_turnover, 1);
            });
            rsx! {}
        }
        VirtualDom::new(harness).rebuild_checked();
    }

    #[test]
    fn late_local_tokens_cannot_restore_an_old_route_and_screen_follows_the_selected_address() {
        fn harness() -> Element {
            let mut state = use_signal(AppState::empty);
            use_hook(move || {
                let channel = Id::new_v4();
                let pubkey = "ab".repeat(32);
                state.write().self_user = Some(crate::protocol::User {
                    pubkey: pubkey.clone(),
                    username: "Host".into(),
                });
                state
                    .write()
                    .voice_states
                    .push(crate::protocol::VoiceState {
                        user_pubkey: pubkey,
                        guild_id: Id::new_v4(),
                        channel_id: Some(channel),
                        muted: false,
                        deafened: false,
                        speaking: false,
                        camera_on: false,
                        screen_sharing: false,
                        screen_watching: Vec::new(),
                        camera_watching: Vec::new(),
                    });
                let (tx, _messages) = unbounded_channel();
                let (voice_tx, mut native) = unbounded_channel();
                apply(
                    &mut state,
                    ServerMessage::VoiceRouteChanged {
                        livekit_url: "wss://shared".into(),
                        reason: "local failed".into(),
                    },
                    &tx,
                    &voice_tx,
                );
                let token = |revision| ServerMessage::VoiceToken {
                    channel_id: channel,
                    voice_location: Some("host".into()),
                    livekit_url: "ws://primary".into(),
                    alternate_urls: Vec::new(),
                    route_revision: revision,
                    token: "voice".into(),
                    ice_servers: Vec::new(),
                };
                apply(&mut state, token(0), &tx, &voice_tx);
                assert!(native.try_recv().is_err());
                apply(&mut state, token(1), &tx, &voice_tx);
                assert!(matches!(
                    native.try_recv().unwrap(),
                    VoiceCmd::Connect { call, .. } if call.on_shared_sfu()
                ));
                state
                    .write()
                    .set_voice_endpoint("ws://[2800:810::1]:7880".into());
                let screen = |revision| ServerMessage::ScreenToken {
                    channel_id: channel,
                    livekit_url: "ws://primary".into(),
                    route_revision: revision,
                    token: "screen".into(),
                    audio_token: "audio".into(),
                    video_token: "video".into(),
                    viewer_token: "viewer".into(),
                    ice_servers: Vec::new(),
                };
                apply(&mut state, screen(0), &tx, &voice_tx);
                assert!(state.peek().screen_token.is_none());
                apply(&mut state, screen(1), &tx, &voice_tx);
                for token in [
                    &state.peek().screen_token,
                    &state.peek().screen_audio_token,
                    &state.peek().screen_video_token,
                    &state.peek().screen_viewer_token,
                ] {
                    assert_eq!(token.as_ref().unwrap().0, "ws://[2800:810::1]:7880");
                }
            });
            rsx! {}
        }
        let mut dom = VirtualDom::new(harness);
        dom.rebuild_checked();
    }

    #[tokio::test]
    async fn legacy_join_echo_cannot_clear_local_mute_or_deafen_and_leave_keeps_choices() {
        fn harness() -> Element {
            let mut state = use_signal(AppState::empty);
            use_hook(move || {
                for (muted, deafened) in [(true, false), (true, true), (false, false)] {
                    let channel = Id::new_v4();
                    let pubkey = "ab".repeat(32);
                    {
                        let mut s = state.write();
                        s.self_user = Some(crate::protocol::User {
                            pubkey: pubkey.clone(),
                            username: "Alice".into(),
                        });
                        s.voice.force_mute(muted, deafened);
                        s.voice.on(VoiceEvent::JoinSent(channel));
                    }
                    let (tx, mut messages) = unbounded_channel();
                    let (voice_tx, mut native) = unbounded_channel();
                    let vs = crate::protocol::VoiceState {
                        user_pubkey: pubkey,
                        guild_id: Id::new_v4(),
                        channel_id: Some(channel),
                        muted: false,
                        deafened: false,
                        speaking: false,
                        camera_on: false,
                        screen_sharing: false,
                        screen_watching: Vec::new(),
                        camera_watching: Vec::new(),
                    };
                    apply(
                        &mut state,
                        ServerMessage::VoiceStateUpdate(vs.clone()),
                        &tx,
                        &voice_tx,
                    );
                    assert_eq!(state.peek().voice.muted(), muted);
                    assert_eq!(state.peek().voice.deafened(), deafened);
                    assert!(
                        native.try_recv().is_err(),
                        "join must not send an unmute command"
                    );
                    if muted || deafened {
                        assert!(
                            matches!(messages.try_recv().unwrap(), ClientMessage::SetVoiceMute { muted: true, deafened: d } if d == deafened)
                        );
                    } else {
                        assert!(messages.try_recv().is_err());
                    }
                    apply(
                        &mut state,
                        ServerMessage::VoiceStateUpdate(crate::protocol::VoiceState {
                            channel_id: None,
                            ..vs
                        }),
                        &tx,
                        &voice_tx,
                    );
                    assert_eq!(state.peek().voice.muted(), muted);
                    assert_eq!(state.peek().voice.deafened(), deafened);
                }
            });
            rsx! {}
        }
        let mut dom = VirtualDom::new(harness);
        dom.rebuild_checked();
    }

    #[test]
    fn reconnect_wait_is_bounded_and_starts_with_a_short_retry() {
        assert_eq!(reconnect_delay(0).as_secs(), 1);
        assert_eq!(reconnect_delay(1).as_secs(), 2);
        assert_eq!(reconnect_delay(2).as_secs(), 4);
        assert_eq!(reconnect_delay(3).as_secs(), 8);
        assert_eq!(reconnect_delay(4).as_secs(), 15);
        assert_eq!(reconnect_delay(u32::MAX).as_secs(), 15);
    }

    #[test]
    fn guild_hub_observes_empty_catalogs_and_repeated_join_confirmations() {
        fn harness() -> Element {
            let mut state = use_signal(AppState::empty);
            use_hook(move || {
                let (tx, _) = unbounded_channel();
                let (voice_tx, _) = unbounded_channel();
                for revision in 1..=2 {
                    apply(
                        &mut state,
                        ServerMessage::GuildCatalog {
                            guilds: vec![],
                            offset: 0,
                            total: 0,
                        },
                        &tx,
                        &voice_tx,
                    );
                    assert_eq!(state.peek().catalog_revision, revision);
                }
                let id = Id::new_v4();
                let guild: crate::protocol::Guild = serde_json::from_value(serde_json::json!({
                    "id": id, "name": "Home", "icon": null,
                }))
                .unwrap();
                for revision in 1..=2 {
                    apply(
                        &mut state,
                        ServerMessage::GuildJoined {
                            guild: guild.clone(),
                            channels: vec![],
                            members: vec![],
                            roles: vec![],
                            emojis: vec![],
                            sounds: vec![],
                            voice_states: vec![],
                            latest_messages: Default::default(),
                        },
                        &tx,
                        &voice_tx,
                    );
                    assert_eq!(state.peek().guild_join_confirmation, Some((revision, id)));
                    assert_eq!(state.peek().guilds.len(), 1);
                }
            });
            rsx! {}
        }
        let mut dom = VirtualDom::new(harness);
        dom.rebuild_checked();
    }

    #[tokio::test]
    async fn ready_after_reconnect_preserves_selected_dm_history_and_delivery_state() {
        fn harness() -> Element {
            let mut state = use_signal(AppState::empty);
            use_hook(move || {
                let channel = Id::new_v4();
                let message_id = Id::new_v4();
                let user = crate::protocol::User {
                    pubkey: "ab".repeat(32),
                    username: "Alice".into(),
                };
                {
                    let mut s = state.write();
                    s.server_chat_tools = true;
                    s.dm_mode = true;
                    s.selected_channel = Some(channel);
                    s.dms.push(crate::state::DmInfo {
                        channel_id: channel,
                        other_pubkey: "cd".repeat(32),
                    });
                    s.messages.insert(
                        channel,
                        vec![crate::protocol::Message {
                            event_notice: None,
                            level_up: None,
                            poll: None,
                            author_bot: false,
                            edited_at: None,
                            image_metadata: None,
                            attachment: None,
                            pinned: false,
                            id: message_id,
                            channel_id: channel,
                            author: user.clone(),
                            content: "Keep this message".into(),
                            image: None,
                            reactions: vec![],
                            reply_to: None,
                            created_at: chrono::Utc::now(),
                        }],
                    );
                    s.dm_delivery
                        .insert(message_id, crate::nostr::delivery::Delivery::Pending);
                }
                let (tx, mut commands) = unbounded_channel();
                let (voice_tx, _voice_rx) = unbounded_channel();
                let ready = ServerMessage::Ready {
                    chat_tools: false,
                    polls: false,
                    events: false,
                    image_previews: false,
                    progressive_image_uploads: false,
                    media_token_refresh: false,
                    mobile_presence_updates: false,
                    user,
                    guilds: vec![],
                    channels: vec![],
                    members: vec![],
                    voice_states: vec![],
                    catalog: vec![],
                    catalog_total: None,
                    profiles: vec![],
                    roles: vec![],
                    emojis: vec![],
                    sounds: vec![],
                    activities: vec![],
                    bot_commands: vec![],
                    operator: false,
                    default_guild: None,
                    server: Default::default(),
                    latest_messages: Default::default(),
                };
                apply_ready(&mut state.write(), ready.clone(), true, &tx, &voice_tx);
                let s = state.peek();
                assert_eq!(s.status, ConnectionStatus::Ready);
                assert!(!s.server_chat_tools);
                assert!(s.dm_mode);
                assert_eq!(s.selected_channel, Some(channel));
                assert_eq!(s.messages[&channel][0].id, message_id);
                assert_eq!(
                    s.dm_delivery[&message_id],
                    crate::nostr::delivery::Delivery::Pending
                );
                assert!(commands.try_recv().is_err());
                drop(s);
                {
                    let mut s = state.write();
                    s.dm_mode = true;
                    s.selected_channel = Some(channel);
                    s.dm_opened_by_tap = Some(channel);
                }
                apply_ready(&mut state.write(), ready.clone(), false, &tx, &voice_tx);
                assert!(
                    state.peek().dm_mode,
                    "a notification's DM outlasts the first Ready"
                );
                assert_eq!(state.peek().selected_channel, Some(channel));
                apply_ready(&mut state.write(), ready, false, &tx, &voice_tx);
                assert!(!state.peek().dm_mode, "a first Ready opens the server");
            });
            rsx! {}
        }
        let mut dom = VirtualDom::new(harness);
        dom.rebuild_checked();
    }

    #[test]
    fn ready_after_reconnect_reoffers_keys_without_rejoining_the_call() {
        let channel = Id::new_v4();
        let guild = Id::new_v4();
        let user = crate::protocol::User {
            pubkey: "ab".repeat(32),
            username: "Alice".into(),
        };
        let peer = "cd".repeat(32);
        let in_call = |pubkey: String| crate::protocol::VoiceState {
            user_pubkey: pubkey,
            guild_id: guild,
            channel_id: Some(channel),
            muted: false,
            deafened: false,
            speaking: false,
            camera_on: false,
            screen_sharing: false,
            screen_watching: vec![],
            camera_watching: vec![],
        };
        let roster = vec![in_call(user.pubkey.clone()), in_call(peer.clone())];
        let ready = ServerMessage::Ready {
            chat_tools: false,
            polls: false,
            events: false,
            image_previews: false,
            progressive_image_uploads: false,
            media_token_refresh: false,
            mobile_presence_updates: false,
            user: user.clone(),
            guilds: vec![],
            channels: vec![],
            members: vec![],
            voice_states: roster.clone(),
            catalog: vec![],
            catalog_total: None,
            profiles: vec![],
            roles: vec![],
            emojis: vec![],
            sounds: vec![],
            activities: vec![],
            bot_commands: vec![],
            operator: false,
            default_guild: None,
            server: Default::default(),
            latest_messages: Default::default(),
        };
        let held = (4, [7; crate::mediakey::KEY_LEN]);
        let mut state = AppState::empty();
        state.self_user = Some(user);
        state.voice_states = roster.clone();
        state
            .voice
            .force(crate::voice_session::CallState::Connected(channel));
        state.media_key = crate::mediakey::CallKey::force(channel, held);
        state.status = ConnectionStatus::Reconnecting;
        crate::mediakey::note_sent(channel, &peer, held);
        assert!(!crate::mediakey::owes(channel, &peer, held));
        let (tx, mut commands) = unbounded_channel();
        let (voice_tx, mut native) = unbounded_channel();

        apply_ready(&mut state, ready, true, &tx, &voice_tx);

        assert!(crate::mediakey::owes(channel, &peer, held));
        assert_eq!(state.voice_turnover, 1);
        assert_eq!(state.media_key.held_for(channel), Some(held));
        assert_eq!(state.voice_states, roster);
        assert_eq!(state.voice.connected_channel(), Some(channel));
        assert!(commands.try_recv().is_err());
        assert!(native.try_recv().is_err());
    }

    #[test]
    fn the_first_ready_after_a_restart_rejoins_the_call_it_cut() {
        let voice = crate::protocol::Channel {
            id: Id::new_v4(),
            guild_id: Id::new_v4(),
            name: "voice".into(),
            kind: crate::protocol::ChannelKind::Voice,
            topic: None,
            read_only: false,
            user_limit: 0,
            slowmode_secs: 0,
            position: 0,
            access: None,
            divider: Default::default(),
            markdown: false,
        };
        let ready = ServerMessage::Ready {
            chat_tools: false,
            polls: false,
            events: false,
            image_previews: false,
            progressive_image_uploads: false,
            media_token_refresh: false,
            mobile_presence_updates: false,
            user: crate::protocol::User {
                pubkey: "ab".repeat(32),
                username: "Alice".into(),
            },
            guilds: vec![],
            channels: vec![voice.clone()],
            members: vec![],
            voice_states: vec![],
            catalog: vec![],
            catalog_total: None,
            profiles: vec![],
            roles: vec![],
            emojis: vec![],
            sounds: vec![],
            activities: vec![],
            bot_commands: vec![],
            operator: false,
            default_guild: None,
            server: Default::default(),
            latest_messages: Default::default(),
        };
        let mut state = AppState::empty();
        state.rejoin_voice_on_ready = Some(crate::left_off::Rejoin {
            call: crate::left_off::Call {
                channel: voice.id,
                muted: false,
                deafened: true,
            },
            left_at_ms: chrono::Utc::now().timestamp_millis(),
        });
        let (tx, mut commands) = unbounded_channel();
        let (voice_tx, _voice_rx) = unbounded_channel();
        apply_ready(&mut state, ready.clone(), false, &tx, &voice_tx);
        assert!(
            matches!(commands.try_recv(), Ok(ClientMessage::JoinVoice { channel_id, preferences: Some(p) }) if channel_id == voice.id && p.deafened)
        );
        apply_ready(&mut state, ready, true, &tx, &voice_tx);
        assert!(commands.try_recv().is_err(), "a later Ready asks nothing");
    }

    fn share(addrs: &str) -> String {
        format!("quic://{}@{addrs}", "ab".repeat(32))
    }

    #[test]
    fn a_share_string_dials_the_key_it_names() {
        match parse_target(&share("192.168.1.5:4433;https://relay.example/")) {
            Ok(Dial::Quic { key, addrs }) => {
                assert_eq!(key, "ab".repeat(32));
                assert_eq!(addrs, ["192.168.1.5:4433", "https://relay.example/"]);
            }
            _ => panic!("a share string must dial QUIC"),
        }
    }

    #[test]
    fn plaintext_is_for_this_machine_only() {
        for local in [
            "ws://127.0.0.1:9000",
            "localhost:9000",
            "http://[::1]:9000/",
        ] {
            match parse_target(local) {
                Ok(Dial::Socket {
                    transport, origin, ..
                }) => {
                    assert_eq!(transport, Transport::Loopback, "{local}");
                    assert!(origin.ends_with(":9000"), "{origin}");
                }
                _ => panic!("{local} is loopback and must be allowed"),
            }
        }
        let refused = parse_target("ws://192.168.1.5:9000").expect_err("plaintext off loopback");
        assert!(refused.contains("in the clear"), "{refused}");
        assert!(
            parse_target("box.example:9000").is_err(),
            "a bare host means ws://"
        );
    }

    #[tokio::test]
    async fn a_picture_the_server_never_answered_is_asked_for_again() {
        let (tx, mut rx) = unbounded_channel::<ClientMessage>();
        let mut s = AppState::empty();
        let channel = Id::new_v4();
        s.messages.insert(
            channel,
            vec![crate::protocol::Message {
                event_notice: None,
                level_up: None,
                poll: None,
                author_bot: false,
                edited_at: None,
                image_metadata: None,
                attachment: None,
                pinned: false,
                id: Id::new_v4(),
                channel_id: channel,
                author: crate::protocol::User {
                    pubkey: "a".repeat(64),
                    username: "a".into(),
                },
                content: String::new(),
                image: Some(format!("media:{}.png", "b".repeat(64))),
                reactions: Vec::new(),
                reply_to: None,
                created_at: chrono::Utc::now(),
            }],
        );
        let address = format!("{}.png", "b".repeat(64));

        resolve_media(&mut s, &tx);
        assert!(
            rx.try_recv().is_err(),
            "unviewed pictures should not be fetched"
        );
        assert!(s.media_src(&format!("media:{address}")).is_none());
        resolve_media(&mut s, &tx);
        match tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv()).await {
            Ok(Some(ClientMessage::FetchEmoji { images })) => {
                assert_eq!(images, std::slice::from_ref(&address))
            }
            other => panic!("expected one fetch, got {other:?}"),
        }
        resolve_media(&mut s, &tx);
        assert!(rx.try_recv().is_err(), "still in flight, not asked twice");

        s.emoji_requested.insert(
            address.clone(),
            std::time::Instant::now() - MEDIA_RETRY_AFTER * 2,
        );
        resolve_media(&mut s, &tx);
        assert!(
            matches!(
                tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv()).await,
                Ok(Some(ClientMessage::FetchEmoji { .. }))
            ),
            "an old unanswered request is repeated"
        );

        s.emoji_requested.remove(&address);
        s.emoji_images
            .insert(address.clone(), "data:image/png;base64,AA==".into());
        resolve_media(&mut s, &tx);
        assert!(
            rx.try_recv().is_err(),
            "an answered picture is never asked for again"
        );
        assert_eq!(
            s.media_src(&format!("media:{address}")),
            Some("data:image/png;base64,AA==")
        );
    }

    #[tokio::test]
    async fn previews_use_a_separate_demand_and_do_not_fetch_originals() {
        let (tx, mut rx) = unbounded_channel();
        let mut state = AppState::empty();
        state.server_image_previews = true;
        let address = format!("{}.jpg", "c".repeat(64));
        let key = format!("preview-v2:{address}");
        assert!(state.emoji_images.get_shared(&key).is_none());
        resolve_media(&mut state, &tx);
        assert!(
            matches!(rx.try_recv(),Ok(ClientMessage::FetchImagePreviews {images}) if images==[address.clone()])
        );
        assert!(!state.emoji_images.contains_key(&address));
        resolve_media(&mut state, &tx);
        assert!(rx.try_recv().is_err());
        state.emoji_images.insert_preview(
            key.clone(),
            std::sync::Arc::new("preview".into()),
            false,
        );
        assert!(!state.emoji_images.is_original(&key));
        resolve_media(&mut state, &tx);
        assert!(rx.try_recv().is_err());
        let mut legacy = AppState::empty();
        legacy.emoji_images.get_shared(&key);
        resolve_media(&mut legacy, &tx);
        assert!(
            rx.try_recv().is_err(),
            "legacy hosts never receive preview requests"
        );
    }

    #[test]
    fn tls_through_a_proxy_is_allowed_anywhere() {
        match parse_target("wss://chat.example.com") {
            Ok(Dial::Socket {
                transport, origin, ..
            }) => {
                assert_eq!(transport, Transport::Proxied);
                assert_eq!(origin, "chat.example.com:443");
            }
            _ => panic!("wss:// must be allowed"),
        }
    }
}
