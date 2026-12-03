//! What a view of an encrypted DM picture does: asks for a size, runs the load
//! that falls to it, retries, and opens a view-once picture.

use std::future::Future;

use crate::nostr::dm_image::{Descriptor, Status, finish_load};
use crate::nostr::service::{NostrCmd, NostrTx};
use crate::protocol::Id;
use crate::state::{AppState, DmStanding};
use crate::store::Store;
use crate::store::prelude::*;

/// Only an accepted conversation's pictures load.
pub(crate) fn allowed(s: &AppState, channel: Id) -> bool {
    s.dm_of(channel)
        .is_some_and(|dm| s.dm_standing(&dm.other_pubkey) == DmStanding::Inbox)
}

/// A view says which size it wants; held bytes of the other size go back to waiting.
pub(crate) fn see(mut state: Store<AppState>, message: Id, viewer: uuid::Uuid, original: bool) {
    let changed = state
        .read()
        .dm_images
        .get(&message)
        .is_some_and(|image| image.wants(viewer) != Some(original));
    if changed && let Some(image) = state.write().dm_images.get_mut(&message) {
        image.see(viewer, original);
    }
}

/// The load that falls to `viewer` now, if one is due; the caller spawns it where
/// the view's unmount cancels it.
pub(crate) fn due_load(
    mut state: Store<AppState>,
    owner: String,
    channel: Id,
    message: Id,
    viewer: uuid::Uuid,
) -> Option<impl Future<Output = ()> + 'static> {
    let due = {
        let s = state.read();
        allowed(&s, channel)
            && s.dm_images
                .get(&message)
                .is_some_and(|image| *image.status() == Status::Waiting)
    };
    if !due {
        return None;
    }
    let started = state
        .write()
        .dm_images
        .get_mut(&message)
        .and_then(|image| Some((image.start(viewer)?, image.descriptor.clone())));
    let ((token, original), descriptor) = started?;
    Some(async move {
        let result = if original {
            crate::nostr::dm_image::load_original(&owner, &descriptor).await
        } else {
            crate::nostr::dm_image::receive(&owner, &descriptor).await
        };
        let mut s = state.write();
        let allowed = allowed(&s, channel);
        finish_load(&mut s.dm_images, message, token, allowed, result);
    })
}

/// An upload goes out again through the service; a download is asked for again.
pub(crate) fn retry(s: &mut AppState, nostr: &NostrTx, message: Id) {
    let Some(image) = s.dm_images.get_mut(&message) else {
        return;
    };
    if image.is_upload() {
        nostr.send(NostrCmd::Retry {
            message_id: message,
        });
    } else {
        image.retry();
    }
}

/// Whether a view-once picture is mine, and whether its conversation lets it open.
pub(crate) fn view_once_standing(s: &AppState, me: &str, channel: Id, message: Id) -> (bool, bool) {
    let mine = s.messages.get(&channel).is_some_and(|messages| {
        messages
            .iter()
            .any(|m| m.id == message && m.author.pubkey == me)
    });
    (mine, allowed(s, channel))
}

/// Opening is what spends it: `show` gets the only copy left, then the message is
/// deleted. A failure is also the toast.
pub(crate) async fn open_view_once(
    mut state: Store<AppState>,
    nostr: NostrTx,
    channel: Id,
    message: Id,
    descriptor: Descriptor,
    show: impl FnOnce(String),
) -> Result<(), String> {
    match crate::nostr::dm_image::open_once(&descriptor).await {
        Ok(data) => {
            show(data);
            nostr.send(NostrCmd::Delete {
                channel_id: channel,
                message_id: message,
            });
            Ok(())
        }
        Err(error) => {
            state.write().error_toast = Some(error.clone());
            Err(error)
        }
    }
}
