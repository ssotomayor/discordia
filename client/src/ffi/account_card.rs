//! The account card on Home: the name, the recovery phrase, where the key lives,
//! the Blossom servers DMs use, and the Google Drive backup.

use zeroize::Zeroizing;

use super::*;

pub(super) const NOT_AT_HOME: &str =
    "The recovery phrase is shown only on Home, from the account card.";
const NOT_BACKED_UP: &str = "That identity is not in your Google Drive backups.";

/// The Blossom servers of the account card: `emoji` carries saved emoji into
/// DMs, `dm_files` encrypted DM pictures; `choices` is what both offer, and
/// `added` the person's own, which alone can be removed.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BlobServers {
    pub emoji: Option<String>,
    pub dm_files: Option<String>,
    pub choices: Vec<String>,
    pub added: Vec<String>,
}

/// A backup found in the Drive app folder.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BackupSummary {
    pub pubkey: String,
    pub display_name: String,
    pub protected: bool,
}

/// What the backup form allows: a password only when one is wanted, at least this long.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct BackupRules {
    pub min_password_chars: u32,
}

#[uniffi::export]
impl Core {
    /// The card's rename: the key stays, the name goes to the synced profile and Nostr.
    pub async fn rename(&self, display_name: String) -> Answer<()> {
        self.run(move |inner| async move {
            let typed = crate::protocol::truncate_username(&display_name);
            let name = crate::identity_flow::chosen_name(&typed).ok_or(NAME_MISSING)?;
            inner
                .account
                .borrow_mut()
                .as_mut()
                .ok_or(NO_ACCOUNT)?
                .rename(&name)?;
            inner.listener.changed();
            Ok(())
        })
        .await
    }

    /// Only at Home, where the account card is (trap 23): never inside a session.
    /// `None` when the key came without one, or its sealed phrase derives another key.
    pub async fn recovery_phrase(&self) -> Answer<Option<String>> {
        self.run(|inner| async move {
            if inner.session.borrow().is_some() {
                return Err(NOT_AT_HOME.into());
            }
            Ok(crate::account_card::recovery_phrase(
                inner.account()?.identity(),
            ))
        })
        .await
    }

    pub async fn identity_file_path(&self) -> Answer<Option<String>> {
        self.run(|inner| async move {
            Ok(inner
                .account()
                .ok()
                .map(|a| a.identity().file_path_display()))
        })
        .await
    }

    pub async fn blob_servers(&self) -> Answer<BlobServers> {
        let empty = blob_servers(&ClientSettings::default());
        self.read(empty, |_, settings| blob_servers(settings)).await
    }

    /// `None` is "Off — inside the message".
    pub async fn set_emoji_server(&self, url: Option<String>) -> Answer<()> {
        self.change_settings(move |next| {
            crate::account_card::select_emoji_server(next, url);
            Ok(())
        })
        .await
    }

    /// Checked, added and selected; a failure is the form's English.
    pub async fn add_emoji_server(&self, address: String) -> Answer<()> {
        self.change_settings(move |next| Ok(crate::account_card::add_emoji_server(next, &address)?))
            .await
    }

    /// One of the person's own; whatever selected it falls back to the default.
    pub async fn remove_blob_server(&self, url: String) -> Answer<()> {
        self.change_settings(move |next| {
            next.remove_blob_server(&url);
            Ok(())
        })
        .await
    }

    /// `None` turns encrypted DM pictures off.
    pub async fn set_dm_file_server(&self, url: Option<String>) -> Answer<()> {
        self.change_settings(move |next| {
            crate::account_card::select_dm_file_server(next, url);
            Ok(())
        })
        .await
    }

    /// Checked as a public HTTPS address, added and selected; a failure is its English.
    pub async fn add_dm_file_server(&self, address: String) -> Answer<()> {
        self.change_settings(move |next| {
            Ok(crate::account_card::add_dm_file_server(next, &address)?)
        })
        .await
    }

    pub fn backup_rules(&self) -> BackupRules {
        BackupRules {
            min_password_chars: crate::identity_backup::MIN_PASSWORD_CHARS as u32,
        }
    }

    /// Seals the signed-in key (with `password` when one protects it) into the
    /// Drive app folder. `access_token` is Google's, which the platform obtains.
    pub async fn back_up_to_google(
        &self,
        access_token: String,
        password: Option<String>,
    ) -> Answer<()> {
        let token = Zeroizing::new(access_token);
        let password = password.map(Zeroizing::new);
        self.run(move |inner| async move {
            if let Some(p) = &password
                && !crate::identity_backup::password_acceptable(p)
            {
                return Err(crate::i18n::text(
                    "At least {0} characters.",
                    &[crate::identity_backup::MIN_PASSWORD_CHARS.to_string()],
                )
                .into());
            }
            let identity = inner.account()?.identity().clone();
            let (name, content) = crate::drive::sealed(identity, password).await?;
            let session = drive_session(token)?;
            Ok(session.put(&name, &content).await?)
        })
        .await
    }

    /// The backups in the Drive app folder, by name; the next restore opens one of these.
    pub async fn google_backups(&self, access_token: String) -> Answer<Vec<BackupSummary>> {
        let token = Zeroizing::new(access_token);
        self.run(move |inner| async move {
            let found = crate::drive::fetch(&drive_session(token)?).await?;
            let listed = found.iter().map(|f| backup_summary(&f.summary)).collect();
            *inner.backups.borrow_mut() = found;
            Ok(listed)
        })
        .await
    }

    /// Opens one of `google_backups` (`password` for a protected one), saves it on
    /// this device and signs in with it.
    pub async fn restore_from_google(
        &self,
        access_token: String,
        pubkey: String,
        password: Option<String>,
    ) -> Answer<()> {
        let token = Zeroizing::new(access_token);
        let password = password.map(Zeroizing::new);
        self.run(move |inner| async move {
            let held = inner
                .backups
                .borrow()
                .iter()
                .find(|f| f.summary.pubkey == pubkey)
                .cloned();
            let found = match held {
                Some(found) => found,
                None => crate::drive::fetch(&drive_session(token)?)
                    .await?
                    .into_iter()
                    .find(|f| f.summary.pubkey == pubkey)
                    .ok_or(NOT_BACKED_UP)?,
            };
            let identity = crate::drive::open(found, password).await?;
            inner.backups.borrow_mut().clear();
            inner.sign_in(identity).await;
            Ok(())
        })
        .await
    }

    /// For a Google account `google_backups` found empty: a new identity, backed
    /// up there unprotected, saved on this device and signed in.
    pub async fn create_with_google_backup(&self, access_token: String) -> Answer<()> {
        let token = Zeroizing::new(access_token);
        self.run(move |inner| async move {
            let identity = crate::identity_flow::create_backed_up(&drive_session(token)?).await?;
            inner.backups.borrow_mut().clear();
            inner.sign_in(identity).await;
            Ok(())
        })
        .await
    }
}

fn drive_session(token: Zeroizing<String>) -> Answer<crate::drive::Session> {
    Ok(crate::drive::Session::new(token, crate::drive::client()?))
}

pub(crate) fn blob_servers(settings: &ClientSettings) -> BlobServers {
    BlobServers {
        emoji: settings.emoji_blob_server.clone(),
        dm_files: settings.dm_blob_server.clone(),
        choices: settings.blob_server_choices(),
        added: settings.blob_servers.clone(),
    }
}

pub(crate) fn backup_summary(s: &crate::identity_backup::Summary) -> BackupSummary {
    BackupSummary {
        pubkey: s.pubkey.clone(),
        display_name: s.display_name.clone(),
        protected: s.protected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_lists_both_servers_from_one_set_of_choices() {
        let mut settings = ClientSettings::default();
        crate::account_card::add_emoji_server(&mut settings, "https://mine.example").unwrap();
        let servers = blob_servers(&settings);
        assert_eq!(servers.emoji.as_deref(), Some("https://mine.example"));
        assert_eq!(servers.added, ["https://mine.example"]);
        assert!(
            servers
                .choices
                .contains(&"https://mine.example".to_string())
        );
        assert_eq!(servers.choices, settings.blob_server_choices());
    }
}
