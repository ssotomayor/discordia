//! Pictures, GIFs, stickers, saved emoji and attachments: each reaches the server
//! or the relays the way the Dioxus composer and pickers send it.

use std::sync::Arc as Shared;

use super::*;

/// Data URLs a picker read, by the path it read them from, until sent or replaced.
#[derive(Default)]
pub(super) struct Drafts(RefCell<HashMap<String, (Option<String>, String)>>);

const STICKER_TOO_LARGE: &str =
    "That sticker is over this community's {0} KB limit. Zoom in or choose a smaller image.";
const NO_DM_FILES: &str = "Files cannot be sent in direct messages.";

#[uniffi::export]
impl Core {
    /// What a chat draws: the server's bounded preview when it keeps one, else
    /// the blob. A data URL is its own bytes. `None` when it cannot be had in time.
    pub async fn media(&self, sentinel: String) -> Answer<Option<Vec<u8>>> {
        self.picture(sentinel, |s, raw| {
            crate::chat_view::chat_picture(s, raw, None)
        })
        .await
    }

    /// The blob itself: the image viewer's original and a file's download.
    pub async fn original_media(&self, sentinel: String) -> Answer<Option<Vec<u8>>> {
        self.picture(sentinel, |s, raw| s.media_src_shared(raw))
            .await
    }

    /// This device's copy only: another server's tile is never fetched through this one.
    pub async fn cached_media(&self, sentinel: String) -> Answer<Option<Vec<u8>>> {
        let root = crate::identity::config_dir();
        let held = tokio::task::spawn_blocking(move || crate::rail::cached_icon(&root, &sentinel))
            .await
            .ok()
            .flatten();
        Ok(held.and_then(|data| crate::chat_image::data_url_bytes(&data).ok()))
    }

    /// Latest first: a glyph, or `:code:`.
    pub async fn recent_emoji(&self) -> Answer<Vec<String>> {
        self.read(Vec::new(), |_, settings| settings.recent_emoji.clone())
            .await
    }

    /// Keeps a guild emoji, named by its `media` sentinel, under my own `shortcode`.
    pub async fn save_emoji(
        &self,
        shortcode: String,
        media: String,
        guild_id: String,
    ) -> Answer<()> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let mut state = inner.state()?;
            let image = {
                let s = state.peek();
                s.emojis_of(guild)
                    .iter()
                    .find(|e| project::sentinel(&e.image) == media)
                    .map(|e| e.image.clone())
                    .unwrap_or(media)
            };
            // The copy is made from the picture as the picker holds it, by the emoji's own name.
            let mut changes = state.changes();
            let deadline = tokio::time::Instant::now() + MEDIA_PATIENCE;
            while state
                .read()
                .emoji_images
                .get(&image)
                .is_none_or(String::is_empty)
            {
                if tokio::time::timeout_at(deadline, changes.changed())
                    .await
                    .is_err()
                {
                    break;
                }
            }
            Ok(state.write().save_emoji(&shortcode, &image, guild)?)
        })
        .await
    }

    pub async fn remove_saved_emoji(&self, media: String) -> Answer<()> {
        self.run(move |inner| async move {
            let mut state = inner.state()?;
            let image = state
                .peek()
                .saved_emoji
                .iter()
                .find(|e| project::sentinel(&e.image) == media)
                .map(|e| e.image.clone())
                .unwrap_or(media);
            state.write().remove_saved_emoji(&image);
            Ok(())
        })
        .await
    }

    /// A blank query is the trending list.
    pub async fn search_gifs(&self, query: String) -> Answer<Vec<Gif>> {
        self.run(move |_| async move {
            let found = crate::giphy::search(&query).await?;
            Ok(found.into_iter().map(project::gif).collect())
        })
        .await
    }

    /// The GIF's link on its own, leaving the draft where it is.
    pub async fn send_gif(
        &self,
        channel_id: String,
        gif_id: String,
        reply_to: Option<String>,
    ) -> Answer<()> {
        let channel = id(&channel_id)?;
        let reply_to = reply_to.as_deref().map(id).transpose()?;
        self.run(move |inner| async move {
            let account = inner.account()?;
            let url = crate::giphy::link(&gif_id);
            account.owned(|| {
                crate::compose::send_gif(
                    account.state(),
                    &inner.gateway_or_home(),
                    account.nostr(),
                    channel,
                    url,
                    reply_to,
                )
            })?;
            Ok(())
        })
        .await
    }

    pub async fn stickers(&self) -> Answer<StickerShelf> {
        self.read(project::sticker_shelf(&AppState::empty()), |s, _| {
            project::sticker_shelf(s)
        })
        .await
    }

    /// Asks for the selected guild's stickers and file policy, as the picker does on opening.
    pub async fn refresh_stickers(&self) -> Answer<()> {
        self.run(|inner| async move {
            let guild = inner.state()?.peek().selected_guild;
            if let Some(guild_id) = guild {
                let gateway = inner.gateway()?;
                gateway.send(ClientMessage::FetchGuildStickers { guild_id });
                gateway.send(ClientMessage::FetchGuildFilePolicy { guild_id });
            }
            Ok(())
        })
        .await
    }

    pub async fn send_sticker(&self, channel_id: String, sticker_id: String) -> Answer<()> {
        let (channel_id, sticker_id) = (id(&channel_id)?, id(&sticker_id)?);
        self.send(ClientMessage::SendSticker {
            channel_id,
            sticker_id,
        })
        .await
    }

    pub async fn delete_sticker(&self, guild_id: String, sticker_id: String) -> Answer<()> {
        let (guild_id, sticker_id) = (id(&guild_id)?, id(&sticker_id)?);
        self.send(ClientMessage::DeleteGuildSticker {
            guild_id,
            sticker_id,
        })
        .await
    }

    /// The picked picture as it is: there is no crop editor here, so one over the
    /// guild's sticker limit is refused with the editor's words.
    pub async fn create_sticker(&self, guild_id: String, name: String, path: String) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        if name.trim().is_empty() {
            return Err(NAME_MISSING.into());
        }
        let image = tokio::task::spawn_blocking(move || {
            crate::chat_image::attach_file(
                std::path::Path::new(&path),
                crate::chat_image::MAX_BANNER_INPUT_BYTES,
            )
        })
        .await
        .map_err(|e| CoreError::from(e.to_string()))??;
        self.run(move |inner| async move {
            let limit = inner
                .state()?
                .peek()
                .file_policy(guild_id)
                .max_sticker_bytes as usize;
            if crate::chat_image::data_url_len(&image) > limit {
                return Err(
                    crate::i18n::text(STICKER_TOO_LARGE, &[(limit / 1000).to_string()]).into(),
                );
            }
            inner.gateway()?.send(ClientMessage::CreateGuildSticker {
                guild_id,
                name,
                image,
            });
            Ok(())
        })
        .await
    }

    /// Reads `path` as the attach menu does and checks it against this
    /// conversation's limit; `name` is `None` for a paste.
    pub async fn prepare_attachment(
        &self,
        channel_id: String,
        path: String,
        name: Option<String>,
        image: bool,
    ) -> Answer<AttachmentDraft> {
        let channel = id(&channel_id)?;
        let limit = self
            .read(0, move |s, _| crate::compose::upload_limit(s, channel))
            .await?;
        let file = path.clone();
        let read = tokio::task::spawn_blocking(move || {
            let at = std::path::Path::new(&file);
            if image {
                crate::chat_image::attach_file(at, limit).map(|data| (None, data))
            } else {
                crate::compose::read_file(at, limit).map(|(name, data)| (Some(name), data))
            }
        })
        .await
        .map_err(|e| CoreError::from(e.to_string()))??;
        let (read_name, data) = read;
        let name = name.or(read_name);
        let draft = AttachmentDraft {
            path: path.clone(),
            name: name.clone(),
            bytes: crate::chat_image::data_url_len(&data) as u64,
            image,
        };
        self.run(move |inner| async move {
            inner.attachments.0.borrow_mut().insert(path, (name, data));
            Ok(draft)
        })
        .await
    }

    /// Sends `text` with a prepared attachment. A guild picture's preview is made
    /// first; a file waits for the server's word; a DM picture for the outbox.
    pub async fn send_attachment(
        &self,
        channel_id: String,
        text: String,
        reply_to: Option<String>,
        attachment: AttachmentDraft,
        view_once: bool,
    ) -> Answer<()> {
        let channel = id(&channel_id)?;
        let reply_to = reply_to.as_deref().map(id).transpose()?;
        let held = self
            .run({
                let path = attachment.path.clone();
                move |inner| async move { Ok(inner.attachments.0.borrow_mut().remove(&path)) }
            })
            .await?;
        let (name, data) = match held {
            Some(held) => held,
            None => {
                let draft = self
                    .prepare_attachment(
                        channel_id.clone(),
                        attachment.path.clone(),
                        attachment.name.clone(),
                        attachment.image,
                    )
                    .await?;
                self.run(move |inner| async move {
                    inner
                        .attachments
                        .0
                        .borrow_mut()
                        .remove(&draft.path)
                        .ok_or_else(|| CoreError::from(NOT_HERE))
                })
                .await?
            }
        };
        let content = text.trim().to_string();
        let image = attachment.image;
        self.run(move |inner| async move {
            let state = inner.state()?;
            let peer = state.peek().dm_of(channel).map(|d| d.other_pubkey.clone());
            if let Some(peer) = peer {
                if !image {
                    return Err(NO_DM_FILES.into());
                }
                if !crate::compose::dm_has_room(&state.peek()) {
                    return Err(crate::compose::DM_OUTBOX_FULL.into());
                }
                let reply_event =
                    reply_to.and_then(|id| state.peek().nostr_event_ids.get(&id).cloned());
                let completion = {
                    let account = inner.account()?;
                    crate::compose::queue_dm_image(
                        &account.settings().peek(),
                        account.nostr(),
                        peer,
                        data,
                        name,
                        content,
                        reply_event,
                        view_once,
                    )?
                };
                return completion
                    .await
                    .unwrap_or_else(|_| Err(crate::compose::IMAGE_NOT_QUEUED.into()))
                    .map_err(CoreError::from);
            }
            let gateway = inner.gateway()?;
            if !crate::chat_view::server_takes_messages(&state.peek()) {
                return Err(crate::chat_view::RECONNECTING.into());
            }
            if !image {
                let request_id = uuid::Uuid::new_v4();
                gateway.send(ClientMessage::SendFile {
                    request_id,
                    channel_id: channel,
                    name: name.unwrap_or_default(),
                    data_url: data,
                    content,
                    reply_to,
                });
                return file_answer(state, request_id).await;
            }
            let preview = crate::compose::image_preview(data.clone()).await;
            if !crate::chat_view::server_takes_messages(&state.peek()) {
                return Err(crate::chat_view::RECONNECTING.into());
            }
            let progressive = state.peek().server_progressive_image_uploads;
            for message in crate::compose::guild_image(
                progressive,
                channel,
                content,
                data,
                preview,
                name,
                reply_to,
            ) {
                gateway.send(message);
            }
            Ok(())
        })
        .await
    }

    pub async fn toggle_soundboard(&self) -> Answer<()> {
        self.run(|inner| async move {
            crate::voice_controls::toggle_soundboard(&mut inner.state()?.write());
            Ok(())
        })
        .await
    }

    /// Who is watched only changes what this client asks the SFU for; drawing
    /// the stream is the front end's, and not exported yet.
    pub async fn toggle_watch_screen(&self, pubkey: String) -> Answer<()> {
        self.run(move |inner| async move {
            inner.state()?.write().screen_viewing.toggle(&pubkey);
            Ok(())
        })
        .await
    }

    pub async fn toggle_watch_camera(&self, pubkey: String) -> Answer<()> {
        self.run(move |inner| async move {
            crate::voice_controls::toggle_camera_watch(&mut inner.state()?.write(), &pubkey);
            Ok(())
        })
        .await
    }

    /// Everyone in every voice channel this client may see (trap 30).
    pub async fn all_voice_occupants(&self) -> Answer<Vec<VoiceOccupant>> {
        self.read(Vec::new(), |s, _| {
            project::all_voice_occupants(s, std::time::Instant::now())
        })
        .await
    }
}

/// The server's word on a file, or the composer's after its patience.
async fn file_answer(state: Store<AppState>, request_id: Id) -> Answer<()> {
    let mut changes = state.changes();
    let wait = async {
        loop {
            let answer = state
                .peek()
                .file_upload_result
                .clone()
                .filter(|(id, _)| *id == request_id);
            if let Some((_, why)) = answer {
                return why;
            }
            if changes.changed().await.is_err() {
                return Some(STOPPED.to_string());
            }
        }
    };
    match tokio::time::timeout(crate::compose::FILE_PATIENCE, wait).await {
        Ok(None) => Ok(()),
        Ok(Some(why)) => Err(why.into()),
        Err(_) => Err(crate::compose::NO_UPLOAD_CONFIRMATION.into()),
    }
}

impl Core {
    async fn picture(
        &self,
        sentinel: String,
        pick: fn(&AppState, &str) -> Option<Shared<String>>,
    ) -> Answer<Option<Vec<u8>>> {
        self.run(move |inner| async move {
            let state = inner.state()?;
            let mut changes = state.changes();
            let deadline = tokio::time::Instant::now() + MEDIA_PATIENCE;
            loop {
                let held = pick(&state.read(), &sentinel).filter(|data| !data.is_empty());
                if let Some(data) = held {
                    return Ok(crate::chat_image::data_url_bytes(&data).ok());
                }
                if inner.session.borrow().is_none() {
                    return Ok(None);
                }
                match tokio::time::timeout_at(deadline, changes.changed()).await {
                    Ok(Ok(())) => {}
                    _ => return Ok(None),
                }
            }
        })
        .await
    }
}
