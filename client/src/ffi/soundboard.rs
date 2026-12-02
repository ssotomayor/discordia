//! The soundboard popover's list: the sounds of the guild my call is in.

use super::*;

/// A guild sound as the popover draws it; `ready` once its blob is held (`blob_of`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SoundboardSound {
    pub id: String,
    pub name: String,
    /// A glyph, or `:code:` of the guild's own emoji.
    pub emoji: Option<String>,
    pub ready: bool,
    /// `ClientSettings::soundboard_favorites`.
    pub favorite: bool,
}

#[uniffi::export]
impl Core {
    /// Empty outside a guild call. Reading asks for blobs not yet held, as drawing the popover does.
    pub async fn soundboard(&self) -> Answer<Vec<SoundboardSound>> {
        self.read(Vec::new(), |s, settings| {
            soundboard(s, &settings.soundboard_favorites)
        })
        .await
    }

    pub async fn set_sound_favorite(&self, sound_id: String, favorite: bool) -> Answer<()> {
        let sound = id(&sound_id)?;
        self.change_settings(move |next| {
            if favorite {
                next.soundboard_favorites.insert(sound);
            } else {
                next.soundboard_favorites.remove(&sound);
            }
            Ok(())
        })
        .await
    }
}

pub(crate) fn soundboard(
    s: &AppState,
    favorites: &std::collections::BTreeSet<Id>,
) -> Vec<SoundboardSound> {
    let Some(guild) = s.voice_guild() else {
        return Vec::new();
    };
    s.sounds_of(guild)
        .iter()
        .map(|sound| SoundboardSound {
            id: sound.id.to_string(),
            name: sound.name.clone(),
            emoji: sound.emoji.clone(),
            ready: crate::voice_controls::blob_of(s, sound).is_some(),
            favorite: favorites.contains(&sound.id),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_the_call_guild_s_sounds_with_favourites_marked() {
        let (guild, channel) = (Id::new_v4(), Id::new_v4());
        let sound = |name: &str| crate::protocol::GuildSound {
            id: Id::new_v4(),
            guild_id: guild,
            name: name.into(),
            audio: format!("media:{}.mp3", "ab".repeat(32)),
            added_by: String::new(),
            created_ms: 0,
            emoji: Some("🎺".into()),
        };
        let mut s = AppState::empty();
        let sounds = vec![sound("Airhorn"), sound("Laugh")];
        s.guild_sounds.insert(guild, sounds.clone());
        let favorites = [sounds[1].id].into_iter().collect();
        assert!(soundboard(&s, &favorites).is_empty(), "not in a call");
        s.channels.push(crate::protocol::Channel {
            id: channel,
            guild_id: guild,
            name: "talk".into(),
            kind: crate::protocol::ChannelKind::Voice,
            topic: None,
            read_only: false,
            slowmode_secs: 0,
            position: 0,
            access: None,
            divider: Default::default(),
            markdown: false,
        });
        s.voice.force_channel(Some(channel));
        let listed = soundboard(&s, &favorites);
        let summary: Vec<_> = listed
            .iter()
            .map(|x| (x.name.as_str(), x.favorite, x.ready))
            .collect();
        assert_eq!(summary, [("Airhorn", false, false), ("Laugh", true, false)]);
        assert_eq!(listed[0].emoji.as_deref(), Some("🎺"));
    }
}
