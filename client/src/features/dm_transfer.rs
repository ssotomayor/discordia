use std::{collections::HashSet, io, time::Duration};

use dioxus::prelude::*;
use tokio::fs::{self, File, OpenOptions};

use crate::{
    dm_transfer::{self, Invitation, Offer},
    nostr::service::{NostrCmd, NostrTx},
    protocol::Id,
    service_task::Task,
    state::{AppState, DmStanding, use_app_state},
};

#[derive(Clone, Copy)]
pub(super) struct Transfers {
    current: Signal<Option<Transfer>>,
    downloaded: Signal<HashSet<(Id, Id)>>,
}

const TRANSFER_BUSY: &str = "Finish or cancel the active transfer first.";

#[derive(Clone)]
struct Transfer {
    id: Id,
    channel: Id,
    name: String,
    total: u64,
    bytes: u64,
    task: Option<Task>,
    status: &'static str,
    error: Option<String>,
}

pub(super) fn provide() {
    let transfers = use_hook(|| Transfers {
        current: Signal::new_in_scope(None, ScopeId::ROOT),
        downloaded: Signal::new_in_scope(HashSet::new(), ScopeId::ROOT),
    });
    use_drop(move || {
        if let Some(task) = transfers
            .current
            .peek()
            .as_ref()
            .and_then(|entry| entry.task)
        {
            task.cancel();
        }
        transfers.current.manually_drop();
        transfers.downloaded.manually_drop();
    });
    provide_context(transfers);
}

impl Transfers {
    fn active(self) -> bool {
        self.current
            .peek()
            .as_ref()
            .is_some_and(|entry| entry.task.is_some())
    }

    fn update(mut self, id: Id, op: impl FnOnce(&mut Transfer)) {
        if let Some(entry) = self.current.write().as_mut().filter(|entry| entry.id == id) {
            op(entry);
        }
    }

    fn start(
        mut self,
        id: Id,
        channel: Id,
        name: String,
        total: u64,
        status: &'static str,
        run: impl std::future::Future<Output = Result<(), String>> + 'static,
    ) -> Result<(), &'static str> {
        if self.active() {
            return Err(TRANSFER_BUSY);
        }
        self.current.set(Some(Transfer {
            id,
            channel,
            name,
            total,
            bytes: 0,
            task: None,
            status,
            error: None,
        }));
        let task = crate::service_task::spawn_forever(async move {
            let result = run.await;
            self.update(id, |entry| {
                entry.task = None;
                entry.status = if result.is_ok() {
                    "Transfer complete"
                } else {
                    "Transfer interrupted"
                };
                entry.error = result.err();
            });
        });
        self.update(id, |entry| entry.task = Some(task));
        Ok(())
    }

    /// A canceled transfer has nothing left to say, so it leaves at once.
    fn cancel(mut self, id: Id) {
        let task = self
            .current
            .write()
            .as_mut()
            .filter(|entry| entry.id == id)
            .and_then(|entry| entry.task.take());
        if let Some(task) = task {
            task.cancel();
        }
        self.dismiss(id);
    }

    fn dismiss(mut self, id: Id) {
        let finished = self
            .current
            .peek()
            .as_ref()
            .is_some_and(|entry| entry.id == id && entry.task.is_none());
        if finished {
            self.current.set(None);
        }
    }

    fn progress(self, id: Id, bytes: u64) {
        let changed = self.current.peek().as_ref().is_some_and(|entry| {
            entry.status != "Transferring file…"
                || bytes >= entry.bytes.saturating_add(1024 * 1024)
                || bytes == entry.total
        });
        if changed {
            self.update(id, |entry| {
                entry.bytes = bytes;
                entry.status = "Transferring file…";
            });
        }
    }
}

fn safe_name(name: &std::ffi::OsStr) -> String {
    let mut result = String::new();
    for c in name.to_string_lossy().chars() {
        let c = if c.is_control() || "/\\:*?\"<>|".contains(c) {
            '_'
        } else {
            c
        };
        if result.len() + c.len_utf8() > 255 {
            break;
        }
        result.push(c);
    }
    let result = result.trim_end_matches([' ', '.']);
    if result.is_empty() {
        "attachment".into()
    } else {
        result.into()
    }
}

pub(super) fn pick(transfers: Transfers, channel: Id, nostr: NostrTx, mut state: Signal<AppState>) {
    let peer = state
        .peek()
        .dm_of(channel)
        .map(|dm| dm.other_pubkey.clone());
    let Some(peer) = peer.filter(|peer| state.peek().dm_standing(peer) == DmStanding::Inbox) else {
        return;
    };
    if transfers.active() {
        state.write().error_toast = Some(TRANSFER_BUSY.into());
        return;
    }
    spawn(async move {
        let path = match crate::file_dialog::pick_file(&[]).await {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => {
                state.write().error_toast = Some(error);
                return;
            }
        };
        let name = path
            .file_name()
            .map(safe_name)
            .unwrap_or_else(|| "attachment".into());
        let id = Id::new_v4();
        let started = transfers.start(
            id,
            channel,
            name.clone(),
            0,
            "Preparing transfer…",
            async move {
                let mut source = File::open(&*path).await.map_err(|e| e.to_string())?;
                let offer = Offer::from_file(id, &source)
                    .await
                    .map_err(|e| e.to_string())?;
                let endpoint = dm_transfer::endpoint().await.map_err(|e| e.to_string())?;
                if tokio::time::timeout(Duration::from_secs(3), endpoint.online())
                    .await
                    .is_err()
                {
                    tracing::debug!("file transfer relay not ready");
                }
                let invite = Invitation {
                    offer,
                    name,
                    endpoint: endpoint.addr(),
                    legacy: false,
                };
                let text = invite.to_message().map_err(|e| e.to_string())?;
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
                transfers.update(id, |entry| {
                    entry.total = offer.bytes;
                    entry.status = "Waiting for recipient…";
                });
                let result = dm_transfer::serve(
                    &endpoint,
                    offer,
                    &mut source,
                    |bytes| transfers.progress(offer.id, bytes),
                    || transfers.update(offer.id, |entry| entry.status = "Waiting for recipient…"),
                )
                .await;
                endpoint.close().await;
                result.map_err(|e| e.to_string())
            },
        );
        if let Err(error) = started {
            state.write().error_toast = Some(error.into());
        }
    });
}

#[component]
pub(super) fn TransferStatus(channel: Id) -> Element {
    let Some(transfers) = try_use_context::<Transfers>() else {
        return rsx! {};
    };
    let entry = transfers.current.read().clone();
    let Some(entry) = entry.filter(|entry| entry.channel == channel) else {
        return rsx! {};
    };
    let percent = if entry.total == 0 {
        0
    } else {
        (u128::from(entry.bytes) * 100 / u128::from(entry.total)) as u64
    };
    rsx! {
        div { class: "dxf-file-card", role: "status",
            div { class: "dxf-file-info",
                div { class: "dxf-file-name", "{entry.name}" }
                div { class: "dxf-file-meta",
                    {crate::i18n::message(entry.status)}
                    if entry.bytes != 0 { " · {percent}%" }
                }
                if let Some(error) = entry.error { div { role: "alert", {crate::i18n::message(&error)} } }
            }
            if entry.task.is_some() {
                button { r#type: "button", onclick: move |_| transfers.cancel(entry.id), {crate::i18n::text("Cancel", &[])} }
            } else {
                button { r#type: "button", onclick: move |_| transfers.dismiss(entry.id), {crate::i18n::text("Dismiss", &[])} }
            }
        }
    }
}

#[component]
pub(super) fn TransferOffer(channel: Id, content: String, mine: bool) -> Element {
    let state = use_app_state();
    let Some(invite) = Invitation::from_message(&content) else {
        return rsx! {};
    };
    let Some(transfers) = try_use_context::<Transfers>() else {
        return rsx! {};
    };
    let allowed = crate::dm_image_view::allowed(&state.read(), channel);
    let current = transfers.current.read();
    let busy = current.as_ref().is_some_and(|entry| entry.task.is_some());
    let download_key = (channel, invite.offer.id);
    let complete = !mine && transfers.downloaded.read().contains(&download_key);
    let name = invite.name.clone();
    let size = invite.offer.bytes.div_ceil(1024);
    rsx! {
        div { class: "dxf-file-card",
            div { class: "dxf-file-info",
                div { class: "dxf-file-name", "{name}" }
                div { class: "dxf-file-meta", "{size} KiB · " {crate::i18n::text("Direct file transfer", &[])} }
            }
            if complete {
                span { class: "dxf-file-meta", {crate::i18n::text("Transfer complete", &[])} }
            } else if !mine && allowed {
                button { r#type: "button", disabled: busy,
                    onclick: move |_| {
                        let invite = invite.clone();
                        let mut transfers = transfers;
                        let mut state = state;
                        spawn(async move {
                            match crate::file_dialog::save_file(&invite.name).await {
                                Ok(Some(path)) if crate::dm_image_view::allowed(&state.peek(), channel)
                                    && !transfers.downloaded.peek().contains(&download_key) => {
                                    let offer = invite.offer;
                                    if let Err(error) = transfers.start(offer.id, channel, invite.name.clone(), offer.bytes, "Connecting…", async move {
                                        download(&invite, path, transfers).await.map_err(|e| e.to_string())?;
                                        transfers.downloaded.write().insert(download_key);
                                        Ok(())
                                    }) {
                                        state.write().error_toast = Some(error.into());
                                    }
                                }
                                Ok(_) => {}
                                Err(error) => state.write().error_toast = Some(error),
                            }
                        });
                    },
                    {crate::i18n::text("Accept", &[])}
                }
            }
        }
    }
}

async fn download(
    invite: &Invitation,
    target: std::path::PathBuf,
    transfers: Transfers,
) -> io::Result<()> {
    if fs::try_exists(&target).await? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Choose a new destination for this file.",
        ));
    }
    let mut part_name = target.as_os_str().to_owned();
    part_name.push(format!(".{}.part", invite.offer.id));
    let part = std::path::PathBuf::from(part_name);
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&part)
        .await?;
    dm_transfer::receive_file(invite, &mut file, |bytes| {
        transfers.progress(invite.offer.id, bytes);
    })
    .await?;
    drop(file);
    #[cfg(target_os = "windows")]
    {
        let path = part.clone();
        tokio::task::spawn_blocking(move || super::chat_tools::mark_download(&path))
            .await
            .map_err(io::Error::other)??;
    }
    fs::hard_link(&part, &target).await?;
    fs::remove_file(part).await
}
