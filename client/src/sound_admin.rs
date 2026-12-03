//! `SoundSettings` and the soundboard's lists: what a file must be before it is
//! offered (trap 28), the batch upload's checks, and the per-sound writes.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;

use crate::protocol::{
    ClientMessage, GuildSound, Id, MAX_SOUND_BYTES, MAX_SOUND_NAME_LEN, MAX_SOUND_SECS,
};
use crate::settings::ClientSettings;
use crate::state::{AppState, GatewayTx};
use crate::store::{Store, prelude::*};

/// Under the gateway's thirty writes per ten seconds, with room for the
/// person's other commands.
pub(crate) const UPLOAD_SPACING: Duration = Duration::from_millis(400);

pub(crate) fn sound_groups(
    sounds: &[GuildSound],
    favorites: &BTreeSet<Id>,
    query: &str,
) -> [Vec<GuildSound>; 2] {
    let query = query.trim().to_lowercase();
    let (favorites, others) = sounds
        .iter()
        .filter(|sound| sound.name.to_lowercase().contains(&query))
        .cloned()
        .partition(|sound| favorites.contains(&sound.id));
    [favorites, others]
}

/// The star: favourites are this device's, kept with the settings.
pub(crate) fn toggle_favorite(mut settings: Store<ClientSettings>, id: Id) {
    let mut next = settings.peek().clone();
    if !next.soundboard_favorites.remove(&id) {
        next.soundboard_favorites.insert(id);
    }
    settings.set(next.clone());
    crate::settings::save(&next);
}

/// Everything the uploader must know about a file before offering it: its data
/// URL, its length in seconds and its samples for the preview.
pub(crate) fn checked(bytes: Vec<u8>) -> Result<(String, f32, Arc<[f32]>), String> {
    let max_kb = MAX_SOUND_BYTES / 1024;
    if bytes.len() > MAX_SOUND_BYTES {
        return Err(format!("over {max_kb} KB"));
    }
    let Some((mime, ext)) = crate::sound_decode::sniff(&bytes) else {
        return Err("not an MP3, OGG or WAV file".into());
    };
    let decoded = crate::sound_decode::decode(&bytes, Some(ext))
        .map_err(|e| format!("couldn't read it: {e}"))?;
    if decoded.truncated {
        return Err(format!("longer than {MAX_SOUND_SECS} seconds"));
    }
    let secs = decoded.pcm.len() as f32 / crate::features::voice::SAMPLE_RATE as f32;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok((
        format!("data:{mime};base64,{b64}"),
        secs,
        decoded.pcm.into(),
    ))
}

pub(crate) fn stem_of(file_name: &str) -> String {
    file_name
        .rsplit_once('.')
        .map_or(file_name, |(stem, _)| stem)
        .chars()
        .take(MAX_SOUND_NAME_LEN)
        .collect()
}

/// How many more fit: the guild's room less what is already waiting.
pub(crate) fn room_left(s: &AppState, guild_id: Id, waiting: usize) -> usize {
    crate::protocol::MAX_SOUNDS_PER_GUILD
        .saturating_sub(s.sounds_of(guild_id).len())
        .saturating_sub(waiting)
}

/// Add: every name valid and room for all, or nothing is sent. Each entry is
/// `(name, data URL, emoji)`; the answer is the `CreateGuildSound`s in order.
pub(crate) fn batch(
    guild_id: Id,
    room: usize,
    waiting: &[(String, String, Option<String>)],
) -> Result<Vec<ClientMessage>, String> {
    let mut sends = Vec::new();
    for (name, audio, emoji) in waiting {
        match crate::protocol::sound_name(name) {
            Ok(name) => sends.push(ClientMessage::CreateGuildSound {
                guild_id,
                name,
                audio: audio.clone(),
                emoji: emoji.clone(),
            }),
            Err(_) => {
                return Err(format!(
                    "Name every sound in 1-{MAX_SOUND_NAME_LEN} characters."
                ));
            }
        }
    }
    if sends.len() > room {
        return Err(format!("Only {room} more can be added here."));
    }
    Ok(sends)
}

/// Rename's Save: a name that would be refused is not sent; the emoji stays.
pub(crate) fn rename(gateway: &GatewayTx, sound: &GuildSound, raw: &str) -> bool {
    let Ok(name) = crate::protocol::sound_name(raw) else {
        return false;
    };
    gateway.send(ClientMessage::RenameGuildSound {
        guild_id: sound.guild_id,
        sound_id: sound.id,
        name,
        emoji: sound.emoji.clone(),
    });
    true
}

/// Shown at once; the server's list replaces it, and a server too old to store
/// an emoji takes it away again.
pub(crate) fn set_emoji(
    mut state: Store<AppState>,
    gateway: &GatewayTx,
    guild_id: Id,
    id: Id,
    name: String,
    emoji: Option<String>,
) {
    if let Some(list) = state.write().guild_sounds.get_mut(&guild_id)
        && let Some(entry) = list.iter_mut().find(|s| s.id == id)
    {
        entry.emoji = emoji.clone();
    }
    gateway.send(ClientMessage::RenameGuildSound {
        guild_id,
        sound_id: id,
        name,
        emoji,
    });
}

pub(crate) fn delete(gateway: &GatewayTx, guild_id: Id, sound_id: Id) {
    gateway.send(ClientMessage::DeleteGuildSound { guild_id, sound_id });
}

/// Only to this machine, through the app-sound output, at the soundboard
/// volume: what everyone else would hear, without telling the server.
pub(crate) fn preview(state: &AppState, pcm: Arc<[f32]>) {
    let gain = state.soundboard_volume.min(200) as f32 / 100.0;
    crate::native_sounds::play_clip(pcm, crate::features::voice::SAMPLE_RATE, gain);
}

/// A stored sound's Preview: its blob decoded off the thread, or a toast naming why not.
pub(crate) async fn preview_stored(mut state: Store<AppState>, sound: GuildSound) {
    let Some((address, data_url)) = crate::voice_controls::blob_of(&state.peek(), &sound) else {
        return;
    };
    let decoded =
        tokio::task::spawn_blocking(move || crate::sound_decode::decoded(&address, &data_url))
            .await;
    match decoded {
        Ok(Ok(pcm)) => preview(&state.peek(), pcm),
        Ok(Err(e)) => {
            state.write().error_toast = Some(format!("Couldn't play {}: {e}", sound.name));
        }
        Err(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(name: &str) -> GuildSound {
        GuildSound {
            id: Id::new_v4(),
            guild_id: Id::new_v4(),
            name: name.into(),
            audio: "media:test.wav".into(),
            added_by: String::new(),
            created_ms: 0,
            emoji: None,
        }
    }

    #[test]
    fn favorites_are_separate_and_search_covers_both_groups() {
        let sounds = vec![sound("Airhorn"), sound("Laugh"), sound("Air raid")];
        let favorites = [sounds[2].id, Id::new_v4()].into_iter().collect();
        let [pinned, other] = sound_groups(&sounds, &favorites, "");
        assert_eq!(pinned, vec![sounds[2].clone()]);
        assert_eq!(other, sounds[..2]);
        let [pinned, other] = sound_groups(&sounds, &favorites, " AIR ");
        assert_eq!(pinned, vec![sounds[2].clone()]);
        assert_eq!(other, vec![sounds[0].clone()]);
        assert!(
            sound_groups(&sounds, &favorites, "missing")
                .iter()
                .all(Vec::is_empty)
        );
    }

    #[test]
    fn favorites_follow_the_sound_id_across_renames() {
        let mut clip = sound("Old name");
        let favorites = [clip.id].into_iter().collect();
        clip.name = "New name".into();
        assert_eq!(
            sound_groups(&[clip.clone()], &favorites, "New")[0],
            vec![clip.clone()]
        );
        assert_eq!(
            sound_groups(&[clip.clone()], &Default::default(), "")[1],
            vec![clip]
        );
        assert!(sound_groups(&[], &favorites, "").iter().all(Vec::is_empty));
    }

    #[test]
    fn a_file_is_named_by_its_stem_within_the_limit() {
        assert_eq!(stem_of("airhorn.mp3"), "airhorn");
        assert_eq!(stem_of("no_extension"), "no_extension");
        assert_eq!(
            stem_of(&format!("{}.wav", "x".repeat(40))).len(),
            MAX_SOUND_NAME_LEN
        );
    }

    #[test]
    fn checked_rejects_what_the_server_would_store_blindly() {
        assert!(
            checked(vec![0; MAX_SOUND_BYTES + 1])
                .unwrap_err()
                .contains("KB")
        );
        assert!(
            checked(b"not audio at all".to_vec())
                .unwrap_err()
                .contains("MP3")
        );
    }

    #[test]
    fn a_batch_needs_every_name_and_room_for_all() {
        let guild = Id::new_v4();
        let one = |name: &str| (name.to_string(), "data:audio/wav;base64,".to_string(), None);
        assert_eq!(batch(guild, 2, &[one("a"), one("b")]).unwrap().len(), 2);
        assert!(
            batch(guild, 1, &[one("a"), one("b")])
                .unwrap_err()
                .starts_with("Only 1")
        );
        assert!(
            batch(guild, 2, &[one("  ")])
                .unwrap_err()
                .starts_with("Name every")
        );
        assert!(batch(guild, 2, &[]).unwrap().is_empty());
    }
}
