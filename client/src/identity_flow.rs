//! What the identity setup screens do with what was typed, for every front end.

use crate::identity::Identity;

pub(crate) fn default_name() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 2];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let suffix = format!("{:02x}{:02x}", bytes[0], bytes[1]);
    format!("user-{suffix}")
}

/// `None` is a blank field, which keeps the screen's button disabled.
pub(crate) fn chosen_name(typed: &str) -> Option<String> {
    let name = typed.trim();
    (!name.is_empty()).then(|| name.to_string())
}

fn saved(id: Identity) -> Result<Identity, String> {
    id.save().map_err(|e| format!("save failed: {e}"))?;
    Ok(id)
}

/// A fresh key, held by the screen until a name is confirmed.
pub(crate) fn draft() -> Result<Identity, String> {
    Identity::create(default_name())
}

pub(crate) fn confirm(mut draft: Identity, name: String) -> Result<Identity, String> {
    draft.display_name = name;
    saved(draft)
}

pub(crate) fn restore_from_phrase(phrase: &str, name: &str) -> Result<Identity, String> {
    saved(Identity::restore_from_phrase(phrase.trim(), name.trim())?)
}

pub(crate) fn import_private_key(key: &str, name: &str) -> Result<Identity, String> {
    saved(Identity::restore_from_private_key(key.trim(), name.trim())?)
}
