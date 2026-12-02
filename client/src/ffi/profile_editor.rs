//! The profile editor (`ProfileEditor`): my fields as it opens on them, the toggles
//! where it shows them, and its Save.

use super::*;
use crate::profile_editor::Draft;

const NO_PICTURE_SHAPE: &str = "A profile picture is square or a banner.";

/// The editor's fields; `avatar`/`banner` are a `media:` sentinel or a picture `profile_picture` made.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ProfileDraft {
    pub name: String,
    pub avatar: Option<String>,
    pub banner: Option<String>,
    pub bio: String,
    /// `online`, `away` or `dnd` (`ProfileEditing::statuses`).
    pub status: String,
    pub custom_status: String,
    /// Show a crown on guilds I own.
    pub show_crown: bool,
    /// Show that I run this server.
    pub show_operator: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct StatusChoice {
    pub id: String,
    pub label: String,
}

/// What the editor shows: the toggles only where they apply.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ProfileEditing {
    pub draft: ProfileDraft,
    pub can_rename: bool,
    pub owns_guild: bool,
    pub operator: bool,
    pub statuses: Vec<StatusChoice>,
    pub bio_max_chars: u32,
    pub custom_status_max_chars: u32,
    pub name_max_chars: u32,
    /// The editor's note on pictures, in the client's English.
    pub image_help: String,
}

#[uniffi::export]
impl Core {
    /// `None` without a session, where the editor is not offered.
    pub async fn profile_editing(&self) -> Answer<Option<ProfileEditing>> {
        self.run(|inner| async move {
            if inner.session.borrow().is_none() {
                return Ok(None);
            }
            let account = inner.account()?;
            let identity = account.identity();
            let state = account.state();
            let s = state.read();
            let draft = Draft {
                name: s.display_name_or(&identity.pubkey, &identity.display_name),
                ..crate::profile_editor::saved_fields(&s, || crate::profile::load(&identity.pubkey))
                    .unwrap_or_default()
            };
            Ok(Some(profile_editing(&s, &draft)))
        })
        .await
    }

    /// Renames when the name moved, saves this device's copy, publishes it and tells the server.
    pub async fn save_profile(&self, draft: ProfileDraft) -> Answer<()> {
        self.run(move |inner| async move {
            let gateway = inner.gateway()?;
            let (state, nostr, owner, original) = {
                let account = inner.account()?;
                let identity = account.identity();
                let original = account
                    .state()
                    .read()
                    .display_name_or(&identity.pubkey, &identity.display_name);
                (
                    account.state(),
                    account.nostr().clone(),
                    identity.pubkey.clone(),
                    original,
                )
            };
            let mut original = original;
            let rename = |name: String| -> Result<(), String> {
                inner
                    .account
                    .borrow_mut()
                    .as_mut()
                    .ok_or_else(|| NO_ACCOUNT.to_string())?
                    .rename(&name)
            };
            crate::profile_editor::save(
                state,
                &nostr,
                &gateway,
                &owner,
                &draft_of(draft),
                &mut original,
                Some(rename),
            )?;
            inner.listener.changed();
            Ok(())
        })
        .await
    }

    /// The editor's Apply for an avatar (`Square`) or a banner: the cropped picture,
    /// held to the 2 MiB a profile picture may be, as the value `ProfileDraft` takes.
    pub async fn profile_picture(
        &self,
        path: String,
        shape: CropShape,
        rect: CropRect,
    ) -> Answer<String> {
        if !matches!(shape, CropShape::Square | CropShape::Banner) {
            return Err(NO_PICTURE_SHAPE.into());
        }
        self.run(move |_| async move {
            let made = profile::cropped(path, profile::shape_of(shape), rect).await?;
            match crate::image_edit::embed_image(made) {
                (Some(value), _) => Ok(value),
                (None, note) => Err(note.unwrap_or_default().into()),
            }
        })
        .await
    }
}

fn draft_of(d: ProfileDraft) -> Draft {
    Draft {
        name: d.name,
        avatar: d.avatar,
        banner: d.banner,
        bio: d.bio,
        status: d.status,
        custom_status: d.custom_status,
        show_crown: d.show_crown,
        show_operator: d.show_operator,
    }
}

pub(crate) fn profile_editing(s: &AppState, d: &Draft) -> ProfileEditing {
    let (owns_guild, operator) = crate::profile_editor::visibility(s);
    ProfileEditing {
        draft: ProfileDraft {
            name: d.name.clone(),
            avatar: d.avatar.clone(),
            banner: d.banner.clone(),
            bio: d.bio.clone(),
            status: d.status.clone(),
            custom_status: d.custom_status.clone(),
            show_crown: d.show_crown,
            show_operator: d.show_operator,
        },
        can_rename: true,
        owns_guild,
        operator,
        statuses: crate::profile_editor::STATUSES
            .iter()
            .map(|(id, label)| StatusChoice {
                id: id.to_string(),
                label: label.to_string(),
            })
            .collect(),
        bio_max_chars: 280,
        custom_status_max_chars: 80,
        name_max_chars: crate::protocol::MAX_USERNAME_LEN as u32,
        image_help: crate::profile_editor::IMAGE_HELP.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_editor_shows_the_crown_only_to_an_owner() {
        let mut s = AppState::empty();
        let draft = Draft {
            name: "Ana".into(),
            ..Draft::default()
        };
        let editing = profile_editing(&s, &draft);
        assert!(!editing.owns_guild && !editing.operator);
        assert_eq!(editing.statuses.len(), 3);
        assert_eq!(editing.draft.status, "online");
        s.is_operator = true;
        assert!(profile_editing(&s, &draft).operator);
    }
}
