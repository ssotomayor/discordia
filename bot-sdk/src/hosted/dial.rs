use std::time::Duration;

use futures_util::StreamExt;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

use super::address::{self, Target};
use crate::{Bot, BotError, BotIdentity, quic};

/// A host is a stranger until its Ready says otherwise; no frame from it
/// may cost more memory than this.
const MAX_FRAME: usize = 32 * 1024 * 1024;
const TCP_ATTEMPT: Duration = Duration::from_secs(10);

fn config() -> WebSocketConfig {
    WebSocketConfig {
        max_message_size: Some(MAX_FRAME),
        max_frame_size: Some(MAX_FRAME),
        ..Default::default()
    }
}

pub(super) async fn connect(
    target: &Target,
    identity: &BotIdentity,
    username: &str,
    allow_private: bool,
) -> Result<Bot, BotError> {
    match target {
        Target::Quic(share) => {
            let (io, link) = quic::dial(share).await?;
            let (ws, _) = tokio_tungstenite::client_async_with_config(
                quic::HANDSHAKE_URL,
                io,
                Some(config()),
            )
            .await
            .map_err(|e| BotError::Ws(format!("websocket over quic: {e}")))?;
            let (write, read) = ws.split();
            let origin = crate::protocol::quic_origin(&share.key);
            Bot::handshake(
                Box::pin(write),
                Box::pin(read),
                Some(link),
                origin,
                identity,
                username,
                true,
            )
            .await
        }
        Target::Socket { url, host, port } => {
            let addrs = address::resolve(host, *port, allow_private)
                .await
                .map_err(BotError::Url)?;
            let mut last = String::from("no address answered");
            for addr in addrs {
                let stream =
                    match tokio::time::timeout(TCP_ATTEMPT, tokio::net::TcpStream::connect(addr))
                        .await
                    {
                        Ok(Ok(stream)) => stream,
                        Ok(Err(e)) => {
                            last = format!("{addr}: {e}");
                            continue;
                        }
                        Err(_) => {
                            last = format!("{addr}: no answer");
                            continue;
                        }
                    };
                let _ = stream.set_nodelay(true);
                let (ws, _) = tokio_tungstenite::client_async_tls_with_config(
                    url.as_str(),
                    stream,
                    Some(config()),
                    None,
                )
                .await
                .map_err(|e| BotError::Ws(format!("connect failed: {e}")))?;
                let (write, read) = ws.split();
                let origin = crate::protocol::dial_origin(url)
                    .ok_or_else(|| BotError::Url("the address names no host".into()))?;
                return Bot::handshake(
                    Box::pin(write),
                    Box::pin(read),
                    None,
                    origin,
                    identity,
                    username,
                    true,
                )
                .await;
            }
            Err(BotError::Ws(last))
        }
    }
}
