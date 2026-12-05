use std::io::{self, SeekFrom};
use std::time::Duration;

#[cfg(any(
    test,
    any(
        feature = "ffi",
        all(feature = "ui", not(any(target_os = "android", target_os = "ios")))
    )
))]
use iroh::{Endpoint, RelayMode, endpoint::presets};
use iroh::{EndpointAddr, EndpointId, TransportAddr, endpoint::Connection};
use serde::{Deserialize, Serialize};
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
};

use crate::protocol::Id;
#[cfg(any(
    feature = "ffi",
    all(feature = "ui", not(any(target_os = "android", target_os = "ios")))
))]
use crate::quic::ClosingEndpoint;

const LEGACY_ALPN: &[u8] = b"discordia/dm-file/1";
const ALPN: &[u8] = b"discordia/dm-file/2";
pub const INVITATION_LABEL: &str = "Direct file transfer";
const BLOCK_BYTES: usize = 1024 * 1024;
const LEGACY_INVITE_PREFIX: &str = "discordia-file-transfer/v1:";
const INVITE_PREFIX: &str = "discordia-file-transfer/v2:";
const MAX_INVITE_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub id: Id,
    pub bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<[u8; 32]>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invitation {
    pub offer: Offer,
    pub name: String,
    pub endpoint: EndpointAddr,
}

impl Invitation {
    pub fn display_text(message: &str) -> &str {
        if Self::from_message(message).is_some() {
            INVITATION_LABEL
        } else {
            message
        }
    }

    pub fn to_message(&self) -> io::Result<String> {
        let json = serde_json::to_string(self).map_err(io::Error::other)?;
        let prefix = if self.offer.hash.is_some() {
            LEGACY_INVITE_PREFIX
        } else {
            INVITE_PREFIX
        };
        let message = format!("{prefix}{json}");
        if Self::from_message(&message).is_none() {
            return Err(invalid("invalid file transfer invitation"));
        }
        Ok(message)
    }

    pub fn from_message(message: &str) -> Option<Self> {
        if message.len() > MAX_INVITE_BYTES {
            return None;
        }
        let (json, legacy) = match message.strip_prefix(INVITE_PREFIX) {
            Some(json) => (json, false),
            None => (message.strip_prefix(LEGACY_INVITE_PREFIX)?, true),
        };
        let mut invitation: Self = serde_json::from_str(json).ok()?;
        if legacy != invitation.offer.hash.is_some()
            || invitation.offer.id.is_nil()
            || invitation.name.is_empty()
            || invitation.name.len() > 255
            || matches!(invitation.name.as_str(), "." | "..")
            || invitation.name.ends_with([' ', '.'])
            || invitation
                .name
                .chars()
                .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
            || invitation.endpoint.addrs.len() > 16
        {
            return None;
        }
        let relays = iroh::defaults::prod::default_relay_map();
        invitation.endpoint.addrs.retain(|addr| match addr {
            TransportAddr::Relay(url) => relays.contains(url),
            TransportAddr::Ip(addr) => {
                let ip = addr.ip().to_canonical();
                addr.port() != 0 && !ip.is_unspecified() && !ip.is_multicast() && !ip.is_loopback()
            }
            _ => false,
        });
        (!invitation.endpoint.addrs.is_empty()).then_some(invitation)
    }
}

impl Offer {
    pub fn alpn(self) -> &'static [u8] {
        if self.hash.is_some() {
            LEGACY_ALPN
        } else {
            ALPN
        }
    }

    pub async fn from_file(id: Id, file: &File) -> io::Result<Self> {
        let metadata = file.metadata().await?;
        if !metadata.is_file() {
            return Err(invalid("the selected item is not a regular file"));
        }
        Ok(Self {
            id,
            bytes: metadata.len(),
            hash: None,
        })
    }

    pub async fn for_legacy_client(mut self, file: &mut File) -> io::Result<Self> {
        let mut block = vec![0; BLOCK_BYTES];
        self.hash = Some(
            *hash_prefix(file, self.bytes, &mut block)
                .await?
                .finalize()
                .as_bytes(),
        );
        Ok(self)
    }
}

#[cfg(any(
    feature = "ffi",
    all(feature = "ui", not(any(target_os = "android", target_os = "ios")))
))]
pub(crate) async fn endpoint(alpn: &[u8]) -> io::Result<ClosingEndpoint> {
    Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Default)
        .alpns(vec![alpn.to_vec()])
        .bind()
        .await
        .map(ClosingEndpoint::new)
        .map_err(io::Error::other)
}

#[cfg(any(
    feature = "ffi",
    all(feature = "ui", not(any(target_os = "android", target_os = "ios")))
))]
pub(crate) async fn serve(
    endpoint: &Endpoint,
    offer: Offer,
    source: &mut File,
    mut progress: impl FnMut(u64),
    mut waiting: impl FnMut(),
) -> io::Result<()> {
    let mut deadline = tokio::time::Instant::now() + Duration::from_secs(600);
    loop {
        let incoming = tokio::time::timeout_at(deadline, endpoint.accept())
            .await?
            .ok_or_else(|| io::Error::other("file transfer endpoint closed"))?;
        let connection = match tokio::time::timeout_at(deadline, incoming).await? {
            Ok(connection) => connection,
            Err(error) => {
                tracing::debug!(%error, "file transfer connection failed");
                continue;
            }
        };
        let mut authorized = false;
        let result = send(&connection, offer, source, |bytes| {
            authorized = true;
            progress(bytes);
        })
        .await;
        if authorized {
            deadline = tokio::time::Instant::now() + Duration::from_secs(600);
        }
        match result {
            Ok(()) => return Ok(()),
            Err(error) if tokio::time::Instant::now() < deadline => {
                waiting();
                tracing::debug!(%error, "file transfer may be resumed");
            }
            Err(error) => return Err(error),
        }
    }
}

#[cfg(any(
    feature = "ffi",
    all(feature = "ui", not(any(target_os = "android", target_os = "ios")))
))]
pub(crate) async fn receive_file(
    invite: &Invitation,
    file: &mut File,
    progress: impl FnMut(u64),
) -> io::Result<()> {
    let length = file.metadata().await?.len();
    let block = BLOCK_BYTES as u64;
    if length < invite.offer.bytes && !length.is_multiple_of(block) {
        file.set_len(length - length % block).await?;
    }
    let endpoint = endpoint(invite.offer.alpn()).await?;
    let connection = tokio::time::timeout(
        Duration::from_secs(20),
        endpoint.connect(invite.endpoint.clone(), invite.offer.alpn()),
    )
    .await?
    .map_err(io::Error::other)?;
    let result = receive(
        &connection,
        invite.endpoint.id,
        invite.offer,
        file,
        progress,
    )
    .await;
    endpoint.close().await;
    result
}

pub async fn send(
    connection: &Connection,
    offer: Offer,
    source: &mut File,
    progress: impl FnMut(u64),
) -> io::Result<()> {
    check_protocol(connection, offer)?;
    let (send, recv) = tokio::time::timeout(Duration::from_secs(15), connection.accept_bi())
        .await?
        .map_err(io::Error::other)?;
    send_stream(&mut tokio::io::join(recv, send), offer, source, progress).await
}

pub async fn receive(
    connection: &Connection,
    sender: EndpointId,
    offer: Offer,
    partial: &mut File,
    progress: impl FnMut(u64),
) -> io::Result<()> {
    check_protocol(connection, offer)?;
    if connection.remote_id() != sender {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "connection does not match the file transfer sender",
        ));
    }
    let (send, recv) = connection.open_bi().await.map_err(io::Error::other)?;
    receive_stream(&mut tokio::io::join(recv, send), offer, partial, progress).await
}

fn check_protocol(connection: &Connection, offer: Offer) -> io::Result<()> {
    if connection.alpn() != offer.alpn() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "connection does not use the file transfer protocol",
        ));
    }
    Ok(())
}

async fn send_stream(
    stream: &mut (impl AsyncReadExt + AsyncWriteExt + Unpin),
    offer: Offer,
    source: &mut File,
    mut progress: impl FnMut(u64),
) -> io::Result<()> {
    let mut id = [0; 16];
    let mut prefix = [0; 32];
    let offset = tokio::time::timeout(Duration::from_secs(15), async {
        stream.read_exact(&mut id).await?;
        let offset = stream.read_u64().await?;
        stream.read_exact(&mut prefix).await?;
        Ok::<_, io::Error>(offset)
    })
    .await??;
    // The recipient's endpoint is ephemeral; only someone with the encrypted offer has this ID.
    let metadata = source.metadata().await?;
    if id != *offer.id.as_bytes() || offset > offer.bytes || metadata.len() != offer.bytes {
        return Err(invalid(
            "the file or the resume request does not match the offer",
        ));
    }

    let mut block = vec![0; BLOCK_BYTES];
    let mut hash = hash_prefix(source, offset, &mut block).await?;
    if hash.finalize().as_bytes() != &prefix {
        return Err(invalid("the partial file does not match the sender's copy"));
    }
    stream.write_u8(1).await?;
    progress(offset);
    let mut remaining = offer.bytes - offset;
    let mut next = vec![0; BLOCK_BYTES];
    let mut count = read_block(source, remaining, &mut block).await?;
    while count != 0 {
        remaining -= count as u64;
        let current = &block[..count];
        hash.update(current);
        (count, ()) = tokio::try_join!(
            read_block(source, remaining, &mut next),
            write_block(stream, current)
        )?;
        progress(offer.bytes - remaining);
        std::mem::swap(&mut block, &mut next);
    }
    let digest = *hash.finalize().as_bytes();
    if let Some(expected) = offer.hash {
        if digest != expected {
            return Err(invalid("the source file changed after the offer"));
        }
    } else {
        let after = source.metadata().await?;
        if after.len() != metadata.len() || after.modified()? != metadata.modified()? {
            return Err(invalid("the source file changed during the transfer"));
        }
        stream.write_all(&digest).await?;
    }
    if stream.read_u8().await? != 1 {
        return Err(invalid("the receiver did not verify the file"));
    }
    stream.shutdown().await
}

async fn receive_stream(
    stream: &mut (impl AsyncReadExt + AsyncWriteExt + Unpin),
    offer: Offer,
    partial: &mut File,
    mut progress: impl FnMut(u64),
) -> io::Result<()> {
    let offset = partial.metadata().await?.len();
    if offset > offer.bytes {
        return Err(invalid("the partial file is larger than the offer"));
    }
    let mut block = vec![0; BLOCK_BYTES];
    let mut hash = hash_prefix(partial, offset, &mut block).await?;
    stream.write_all(offer.id.as_bytes()).await?;
    stream.write_u64(offset).await?;
    stream.write_all(hash.finalize().as_bytes()).await?;
    if stream.read_u8().await? != 1 {
        return Err(invalid("the sender refused the resume request"));
    }
    progress(offset);

    let mut remaining = offer.bytes - offset;
    let mut next = vec![0; BLOCK_BYTES];
    let mut count = read_verified_block(stream, remaining, &mut block).await?;
    while count != 0 {
        remaining -= count as u64;
        let current = &block[..count];
        hash.update(current);
        // Keep writing the verified block if the next network read is interrupted.
        let (read, ()) = tokio::try_join!(
            async { Ok::<_, io::Error>(read_verified_block(stream, remaining, &mut next).await) },
            partial.write_all(current)
        )?;
        progress(offer.bytes - remaining);
        match read {
            Ok(count_read) => count = count_read,
            Err(error) => {
                partial.flush().await?;
                return Err(error);
            }
        }
        std::mem::swap(&mut block, &mut next);
    }
    let expected = match offer.hash {
        Some(hash) => hash,
        None => {
            let mut digest = [0; 32];
            if let Err(error) = stream.read_exact(&mut digest).await {
                partial.flush().await?;
                return Err(error);
            }
            digest
        }
    };
    if hash.finalize().as_bytes() != &expected {
        partial.set_len(offset).await?;
        return Err(invalid("the downloaded file does not match the offer"));
    }
    partial.sync_all().await?;
    stream.write_u8(1).await?;
    stream.shutdown().await
}

async fn write_block(writer: &mut (impl AsyncWriteExt + Unpin), bytes: &[u8]) -> io::Result<()> {
    writer.write_all(blake3::hash(bytes).as_bytes()).await?;
    writer.write_all(bytes).await
}

async fn read_verified_block(
    reader: &mut (impl AsyncReadExt + Unpin),
    remaining: u64,
    block: &mut [u8],
) -> io::Result<usize> {
    if remaining == 0 {
        return Ok(0);
    }
    let mut expected = [0; 32];
    reader.read_exact(&mut expected).await?;
    let count = read_block(reader, remaining, block).await?;
    if blake3::hash(&block[..count]).as_bytes() != &expected {
        return Err(invalid("a received block failed verification"));
    }
    Ok(count)
}

async fn hash_prefix(
    file: &mut File,
    mut remaining: u64,
    block: &mut [u8],
) -> io::Result<blake3::Hasher> {
    file.seek(SeekFrom::Start(0)).await?;
    let mut hash = blake3::Hasher::new();
    while remaining != 0 {
        let count = read_block(file, remaining, block).await?;
        hash.update(&block[..count]);
        remaining -= count as u64;
    }
    Ok(hash)
}

async fn read_block(
    reader: &mut (impl AsyncReadExt + Unpin),
    remaining: u64,
    block: &mut [u8],
) -> io::Result<usize> {
    let count = remaining.min(block.len() as u64) as usize;
    reader.read_exact(&mut block[..count]).await?;
    Ok(count)
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::fs::{self, OpenOptions};

    #[test]
    fn invitation_checks_names_and_removes_localhost_routes() {
        let endpoint = EndpointAddr::new(iroh::SecretKey::generate().public())
            .with_ip_addr("192.0.2.1:12000".parse().unwrap())
            .with_ip_addr("127.0.0.1:12000".parse().unwrap());
        let mut invite = Invitation {
            offer: Offer {
                id: Id::new_v4(),
                bytes: 123,
                hash: Some([5; 32]),
            },
            name: "report.pdf".into(),
            endpoint,
        };
        for hash in [Some([5; 32]), None] {
            invite.offer.hash = hash;
            let message = invite.to_message().unwrap();
            let received = Invitation::from_message(&message).unwrap();
            assert_eq!(Invitation::display_text(&message), INVITATION_LABEL);
            assert_eq!(received.offer, invite.offer);
            assert_eq!(received.endpoint.addrs.len(), 1);
            let wrong_version = if hash.is_some() {
                message.replacen(LEGACY_INVITE_PREFIX, INVITE_PREFIX, 1)
            } else {
                message.replacen(INVITE_PREFIX, LEGACY_INVITE_PREFIX, 1)
            };
            assert!(Invitation::from_message(&wrong_version).is_none());
        }
        assert_eq!(Invitation::display_text("ordinary DM"), "ordinary DM");
        invite.name = "../report.pdf".into();
        assert!(invite.to_message().is_err());
    }

    #[tokio::test]
    async fn resumes_a_partial_file_over_iroh() {
        resume_over_iroh(false).await;
    }

    #[tokio::test]
    async fn resumes_a_legacy_partial_file_over_iroh() {
        resume_over_iroh(true).await;
    }

    async fn resume_over_iroh(legacy: bool) {
        tokio::time::timeout(std::time::Duration::from_secs(15), async {
            let dir = tempfile::tempdir().unwrap();
            let mut payload = vec![0x5a; BLOCK_BYTES];
            if !legacy && std::env::var_os("DISCORDIA_DM_TRANSFER_BENCH").is_some() {
                payload.resize(128 * BLOCK_BYTES, 0x7c);
            }
            payload.extend(0..73);
            let original = dir.path().join("original");
            let partial_path = dir.path().join("download.part");
            fs::write(&original, &payload).await.unwrap();
            fs::write(&partial_path, &payload[..BLOCK_BYTES])
                .await
                .unwrap();
            let mut source = File::open(original).await.unwrap();
            let mut partial = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&partial_path)
                .await
                .unwrap();
            let mut offer = Offer::from_file(Id::new_v4(), &source).await.unwrap();
            if legacy {
                offer.hash = Some(*blake3::hash(&payload).as_bytes());
            }
            let alpn = offer.alpn();
            let sender = Endpoint::builder(presets::Minimal)
                .relay_mode(RelayMode::Disabled)
                .alpns(vec![alpn.to_vec()])
                .bind()
                .await
                .unwrap();
            let receiver = Endpoint::builder(presets::Minimal)
                .relay_mode(RelayMode::Disabled)
                .bind()
                .await
                .unwrap();
            let (incoming, outgoing) = tokio::join!(
                async { sender.accept().await.unwrap().await.unwrap() },
                receiver.connect(sender.addr(), alpn)
            );
            let outgoing = outgoing.unwrap();
            assert_eq!(
                receive(&outgoing, receiver.id(), offer, &mut partial, |_| {})
                    .await
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::PermissionDenied
            );
            let started = std::time::Instant::now();
            let mut progress = Vec::new();
            let (sent, received) = tokio::join!(
                send(&incoming, offer, &mut source, |_| {}),
                receive(&outgoing, sender.id(), offer, &mut partial, |bytes| {
                    progress.push(bytes)
                })
            );
            sent.unwrap();
            received.unwrap();
            assert_eq!(progress.first(), Some(&(BLOCK_BYTES as u64)));
            assert_eq!(progress.last(), Some(&offer.bytes));
            eprintln!(
                "Transfer: {:.1} MiB/s",
                (payload.len() - BLOCK_BYTES) as f64
                    / BLOCK_BYTES as f64
                    / started.elapsed().as_secs_f64()
            );
            assert_eq!(fs::read(partial_path).await.unwrap(), payload);
            tokio::join!(sender.close(), receiver.close());
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn a_cut_mid_block_leaves_only_the_verified_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("partial");
        let mut partial = OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&path)
            .await
            .unwrap();
        let block = vec![0x23; BLOCK_BYTES];
        let offer = Offer {
            id: Id::new_v4(),
            bytes: BLOCK_BYTES as u64 + 3,
            hash: None,
        };
        let (mut sender, mut receiver) = tokio::io::duplex(4096);
        let (_, result) = tokio::join!(
            async {
                let mut request = [0; 56];
                sender.read_exact(&mut request).await.unwrap();
                sender.write_u8(1).await.unwrap();
                sender
                    .write_all(blake3::hash(&block).as_bytes())
                    .await
                    .unwrap();
                sender.write_all(&block).await.unwrap();
                sender
                    .write_all(blake3::hash(b"end").as_bytes())
                    .await
                    .unwrap();
                sender.write_all(b"en").await.unwrap();
                sender.shutdown().await.unwrap();
            },
            receive_stream(&mut receiver, offer, &mut partial, |_| {})
        );
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
        let saved = fs::read(path).await.unwrap();
        assert_eq!(saved.len(), block.len());
        assert!(
            saved == block,
            "the saved prefix must match the verified block"
        );
    }
}
