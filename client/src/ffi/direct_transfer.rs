use std::path::PathBuf;
use tokio::fs::{self, File, OpenOptions};

use super::{Answer, Core, CoreError, id};
use crate::{
    dm_transfer::{self, Invitation, Offer},
    nostr::service::NostrCmd,
    protocol::Id,
};

fn file_error(error: std::io::Error) -> CoreError {
    error.to_string().into()
}

#[cfg(target_os = "android")]
fn duplicate_document(descriptor: u32) -> std::io::Result<File> {
    use std::os::fd::FromRawFd;
    // SAF grants access through the open descriptor. Reopening its procfs
    // link can fail even when the provider has granted read permission.
    // SAFETY: fcntl checks the fd. Kotlin owns the original and keeps it
    // open through this call. Only the newly allocated fd is adopted.
    let fd = unsafe { libc::fcntl(descriptor as i32, libc::F_DUPFD_CLOEXEC, 0) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: the successful duplication above returned a fresh owned fd.
    Ok(File::from_std(unsafe { std::fs::File::from_raw_fd(fd) }))
}

#[uniffi::export]
impl Core {
    pub async fn send_direct_file(
        &self,
        channel_id: String,
        descriptor: u32,
        name: String,
    ) -> Answer<()> {
        let channel = id(&channel_id)?;
        #[cfg(target_os = "android")]
        let mut file = duplicate_document(descriptor).map_err(file_error)?;
        self.run_request(true, move |inner| async move {
            let state = inner.state()?;
            let peer = {
                let snapshot = state.peek();
                if !crate::dm_image_view::allowed(&snapshot, channel) {
                    return Err("Accept the conversation first.".into());
                }
                snapshot
                    .dm_of(channel)
                    .ok_or(super::NOT_HERE)?
                    .other_pubkey
                    .clone()
            };
            let nostr = inner.account()?.nostr().clone();
            #[cfg(not(target_os = "android"))]
            let mut file = File::open(format!("/proc/self/fd/{descriptor}"))
                .await
                .map_err(file_error)?;
            let offer = Offer::from_file(Id::new_v4(), &file)
                .await
                .map_err(file_error)?;
            let endpoint = dm_transfer::endpoint().await.map_err(file_error)?;
            if tokio::time::timeout(std::time::Duration::from_secs(3), endpoint.online())
                .await
                .is_err()
            {
                tracing::debug!("file transfer relay not ready");
            }
            let invitation = Invitation {
                offer,
                name,
                endpoint: endpoint.addr(),
                legacy: false,
            };
            let text = invitation.to_message().map_err(file_error)?;
            if !crate::compose::dm_has_room(&state.peek())
                || !nostr.try_send(NostrCmd::Send {
                    peer,
                    text,
                    reply_to: None,
                    emoji: Vec::new(),
                    replaces: None,
                })
            {
                return Err("Could not queue the file transfer invitation.".into());
            }
            let result = dm_transfer::serve(&endpoint, offer, &mut file, |_| {}, || {}).await;
            endpoint.close().await;
            result.map_err(file_error)
        })
        .await
    }

    pub async fn receive_direct_file(
        &self,
        message_id: String,
        partial_dir: String,
    ) -> Answer<String> {
        let message = id(&message_id)?;
        self.run_request(true, move |inner| async move {
            let (channel, invitation) = inner.held(message, |row| {
                Invitation::from_message(&row.content)
                    .filter(|_| inner.pubkey().as_deref() != Some(row.author.pubkey.as_str()))
                    .map(|offer| (offer, blake3::hash(row.content.as_bytes())))
            })?;
            let (invitation, fingerprint) = invitation.ok_or(super::NOT_HERE)?;
            if !crate::dm_image_view::allowed(&inner.state()?.peek(), channel) {
                return Err("Accept the conversation first.".into());
            }
            let account = inner.pubkey().ok_or(super::NO_ACCOUNT)?;
            let dir = PathBuf::from(partial_dir).join(account);
            fs::create_dir_all(&dir).await.map_err(file_error)?;
            let partial = dir.join(format!("{message}-{fingerprint}.part"));
            let verified = partial.with_extension("verified");
            if fs::try_exists(&verified).await.map_err(file_error)? {
                return Ok(verified.to_string_lossy().into_owned());
            }
            let mut file = OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(&partial)
                .await
                .map_err(file_error)?;
            dm_transfer::receive_file(&invitation, &mut file, |_| {})
                .await
                .map_err(file_error)?;
            drop(file);
            fs::rename(&partial, &verified).await.map_err(file_error)?;
            Ok(verified.to_string_lossy().into_owned())
        })
        .await
    }
}
