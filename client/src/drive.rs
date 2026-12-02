//! The Drive app folder over HTTP, with a token the front end obtained: the
//! identity backups kept there, listed, written and opened.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::RngCore;
use zeroize::Zeroizing;

use crate::identity::Identity;
use crate::identity_backup::{self, Summary};

const FILES: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
const TIMEOUT: Duration = Duration::from_secs(30);
const MAX_LISTED: usize = 100;
const MAX_BACKUPS: usize = 20;

pub(crate) fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|_| "Couldn't reach Google.".to_string())
}

pub struct Session {
    token: Zeroizing<String>,
    http: reqwest::Client,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub id: String,
    pub name: String,
}

impl Session {
    pub(crate) fn new(token: Zeroizing<String>, http: reqwest::Client) -> Self {
        Self { token, http }
    }
}

pub(crate) fn random_token(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

fn valid_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn drive_error(status: reqwest::StatusCode) -> String {
    match status.as_u16() {
        401 | 403 => "Google Drive refused the request. Sign in again.".into(),
        507 => "Your Google Drive is full.".into(),
        _ => "Couldn't reach Google Drive.".into(),
    }
}

impl Session {
    pub async fn list(&self) -> Result<Vec<Remote>, String> {
        let res = self
            .http
            .get(FILES)
            .bearer_auth(self.token.as_str())
            .query(&[
                ("spaces", "appDataFolder"),
                ("fields", "files(id,name)"),
                ("pageSize", "100"),
                ("q", "trashed = false"),
            ])
            .send()
            .await
            .map_err(|_| "Couldn't reach Google Drive.".to_string())?;
        if !res.status().is_success() {
            return Err(drive_error(res.status()));
        }
        let body: serde_json::Value = res
            .json()
            .await
            .map_err(|_| "Google Drive sent an unreadable answer.".to_string())?;
        Ok(body["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| {
                let id = f["id"].as_str().filter(|id| valid_id(id))?;
                Some(Remote {
                    id: id.to_owned(),
                    name: f["name"].as_str()?.to_owned(),
                })
            })
            .take(MAX_LISTED)
            .collect())
    }

    pub async fn download(&self, remote: &Remote, max_bytes: usize) -> Result<String, String> {
        let mut res = self
            .http
            .get(format!("{FILES}/{}", remote.id))
            .bearer_auth(self.token.as_str())
            .query(&[("alt", "media")])
            .send()
            .await
            .map_err(|_| "Couldn't reach Google Drive.".to_string())?;
        if !res.status().is_success() {
            return Err(drive_error(res.status()));
        }
        let mut body = Zeroizing::new(Vec::new());
        while let Some(chunk) = res
            .chunk()
            .await
            .map_err(|_| "Couldn't reach Google Drive.".to_string())?
        {
            if body.len() + chunk.len() > max_bytes {
                return Err("A file in Google Drive is too large to be a backup.".into());
            }
            body.extend_from_slice(&chunk);
        }
        String::from_utf8(body.to_vec())
            .map_err(|_| "A file in Google Drive is not a backup.".to_string())
    }

    /// Replaces the file named `name` if there is one, so a second backup of
    /// the same key leaves one copy, not two.
    pub async fn put(&self, name: &str, content: &str) -> Result<(), String> {
        let existing = self.list().await?.into_iter().find(|r| r.name == name);
        let request = match existing {
            Some(remote) => self
                .http
                .patch(format!("{UPLOAD}/{}", remote.id))
                .query(&[("uploadType", "media")])
                .header("content-type", "application/json")
                .body(content.to_owned()),
            None => {
                let boundary = format!("discordia-{}", random_token(12));
                let metadata = serde_json::json!({ "name": name, "parents": ["appDataFolder"] });
                let body = format!(
                    "--{boundary}\r\ncontent-type: application/json; charset=UTF-8\r\n\r\n{metadata}\r\n\
                     --{boundary}\r\ncontent-type: application/json\r\n\r\n{content}\r\n--{boundary}--\r\n"
                );
                self.http
                    .post(UPLOAD)
                    .query(&[("uploadType", "multipart")])
                    .header(
                        "content-type",
                        format!("multipart/related; boundary={boundary}"),
                    )
                    .body(body)
            }
        };
        let res = request
            .bearer_auth(self.token.as_str())
            .send()
            .await
            .map_err(|_| "Couldn't reach Google Drive.".to_string())?;
        if !res.status().is_success() {
            return Err(drive_error(res.status()));
        }
        Ok(())
    }
}

/// A backup found in the app folder, with what opening it needs.
#[derive(Clone)]
pub(crate) struct Found {
    pub summary: Summary,
    pub content: Zeroizing<String>,
}

/// Sealed off the async thread; `put` then replaces this key's earlier copy.
pub(crate) async fn sealed(
    identity: Identity,
    password: Option<Zeroizing<String>>,
) -> Result<(String, Zeroizing<String>), String> {
    let name = identity_backup::file_name(&identity.pubkey);
    let content = tokio::task::spawn_blocking(move || {
        identity_backup::seal(&identity, password.as_ref().map(|p| p.as_str()))
    })
    .await
    .map_err(|_| "Couldn't prepare the backup.".to_string())??;
    Ok((name, content))
}

/// Every readable backup in the folder, by name.
pub(crate) async fn fetch(session: &Session) -> Result<Vec<Found>, String> {
    let mut found = Vec::new();
    let remotes = session.list().await?;
    for remote in remotes
        .iter()
        .filter(|r| identity_backup::is_backup_name(&r.name))
        .take(MAX_BACKUPS)
    {
        let content = session
            .download(remote, identity_backup::MAX_BYTES)
            .await
            .map(Zeroizing::new);
        match content.and_then(|c| identity_backup::summary(&c).map(|s| (s, c))) {
            Ok((summary, content)) => found.push(Found { summary, content }),
            Err(error) => tracing::warn!(%error, "a file in the Drive app folder was skipped"),
        }
    }
    found.sort_by(|a, b| {
        a.summary
            .display_name
            .to_lowercase()
            .cmp(&b.summary.display_name.to_lowercase())
    });
    Ok(found)
}

/// Opens and saves the key; signing in with it is the caller's.
pub(crate) async fn open(
    found: Found,
    password: Option<Zeroizing<String>>,
) -> Result<Identity, String> {
    tokio::task::spawn_blocking(move || {
        let identity =
            identity_backup::open(&found.content, password.as_ref().map(|p| p.as_str()))?;
        identity.save()?;
        Ok(identity)
    })
    .await
    .map_err(|_| "Couldn't open the backup.".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_ids_go_into_a_path_only_when_plain() {
        assert!(valid_id("1aB-_9"));
        assert!(!valid_id("../x"));
        assert!(!valid_id("a?b"));
        assert!(!valid_id(""));
    }
}
