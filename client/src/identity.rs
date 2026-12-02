use std::path::{Path, PathBuf};

use bech32::{Bech32, Hrp};
use bip39::{Language, Mnemonic};
use hmac::{Hmac, Mac};
use secp256k1::{Keypair, Message, PublicKey, Scalar, Secp256k1, SecretKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha512};
use zeroize::Zeroizing;

const FILE_VERSION: u32 = 2;
const PLAINTEXT_FILE_VERSION: u32 = 1;
const ACTIVE_VERSION: u32 = 2;
const IDENTITIES_DIR_POINTER: &str = "identities-dir";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentitySource {
    Phrase(String),
    Nsec(String),
}

const MEDIA_KEY_DOMAIN: &[u8] = b"discordia/media-key/v1";

#[derive(Clone)]
pub struct Identity {
    pub pubkey: String,
    pub display_name: String,
    pub source: IdentitySource,
    secret: SecretKey,
}

impl PartialEq for Identity {
    fn eq(&self, other: &Self) -> bool {
        self.pubkey == other.pubkey && self.display_name == other.display_name
    }
}

impl Eq for Identity {}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Identity")
            .field("pubkey", &self.pubkey)
            .field("display_name", &self.display_name)
            .field("source", &"<redacted>")
            .finish()
    }
}

impl Identity {
    pub fn create(display_name: impl Into<String>) -> Result<Self, String> {
        use rand::RngCore;
        let mut entropy = [0u8; 16];
        rand::rngs::OsRng.fill_bytes(&mut entropy);
        let mnemonic = Mnemonic::from_entropy_in(Language::English, &entropy)
            .map_err(|e: bip39::Error| e.to_string())?;
        Self::from_mnemonic(mnemonic, display_name.into())
    }

    pub fn restore_from_phrase(
        seed_phrase: impl AsRef<str>,
        display_name: impl Into<String>,
    ) -> Result<Self, String> {
        let mnemonic =
            Mnemonic::parse_in_normalized(Language::English, seed_phrase.as_ref().trim())
                .map_err(|e: bip39::Error| format!("invalid recovery phrase: {e}"))?;
        Self::from_mnemonic(mnemonic, display_name.into())
    }

    pub fn restore_from_private_key(
        input: impl AsRef<str>,
        display_name: impl Into<String>,
    ) -> Result<Self, String> {
        let raw = input.as_ref().trim();
        let secret_bytes: [u8; 32] = if raw.starts_with("nsec") {
            let (hrp, data) = bech32::decode(raw).map_err(|e| format!("invalid nsec: {e}"))?;
            if hrp.as_str() != "nsec" {
                return Err(format!("expected an nsec key, got '{}'", hrp.as_str()));
            }
            data.try_into()
                .map_err(|_| "nsec is not 32 bytes".to_string())?
        } else {
            let bytes =
                hex::decode(raw).map_err(|e| format!("private key is not hex or nsec: {e}"))?;
            bytes
                .try_into()
                .map_err(|_| "hex private key must be 32 bytes (64 chars)".to_string())?
        };
        let secret =
            SecretKey::from_slice(&secret_bytes).map_err(|e| format!("invalid secret key: {e}"))?;
        let nsec = to_bech32("nsec", &secret_bytes);
        Ok(Self::from_secret(
            secret,
            display_name.into(),
            IdentitySource::Nsec(nsec),
        ))
    }

    fn from_mnemonic(mnemonic: Mnemonic, display_name: String) -> Result<Self, String> {
        let seed: [u8; 64] = mnemonic.to_seed("");
        let secret = derive_nip06(&seed)?;
        let phrase = mnemonic.to_string();
        Ok(Self::from_secret(
            secret,
            display_name,
            IdentitySource::Phrase(phrase),
        ))
    }

    fn from_secret(secret: SecretKey, display_name: String, source: IdentitySource) -> Self {
        let secp = Secp256k1::new();
        let (xonly, _parity) = secret.x_only_public_key(&secp);
        let pubkey = hex::encode(xonly.serialize());
        Self {
            pubkey,
            display_name,
            source,
            secret,
        }
    }

    pub fn secret_key(&self) -> secp256k1::SecretKey {
        self.secret
    }

    pub fn transport_seed(&self) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        // The project's old name, kept: a new domain moves every host's QUIC key.
        h.update(b"dioxusfun/quic-transport/v1");
        h.update(self.secret.secret_bytes());
        h.finalize().into()
    }

    pub fn shared_secret_with(&self, their_pubkey_hex: &str) -> Result<[u8; 32], String> {
        self.secret_with_domain(their_pubkey_hex, MEDIA_KEY_DOMAIN)
    }

    fn secret_with_domain(
        &self,
        their_pubkey_hex: &str,
        domain: &[u8],
    ) -> Result<[u8; 32], String> {
        use sha2::{Digest, Sha256};

        let their_bytes =
            hex::decode(their_pubkey_hex).map_err(|e| format!("pubkey not hex: {e}"))?;
        if their_bytes.len() != 32 {
            return Err("a nostr pubkey is 32 bytes".into());
        }
        let mut compressed = [0u8; 33];
        compressed[0] = 0x02;
        compressed[1..].copy_from_slice(&their_bytes);
        let point = PublicKey::from_slice(&compressed)
            .map_err(|e| format!("not a point on the curve: {e}"))?;

        let xy = secp256k1::ecdh::shared_secret_point(&point, &self.secret);
        let mut h = Sha256::new();
        h.update(domain);
        h.update(&xy[..32]);
        Ok(h.finalize().into())
    }

    pub fn sign_hex(&self, message: &[u8]) -> String {
        let secp = Secp256k1::new();
        let keypair = Keypair::from_secret_key(&secp, &self.secret);
        let digest: [u8; 32] = Sha256::digest(message).into();
        let msg = Message::from_digest(digest);
        let sig = secp.sign_schnorr_no_aux_rand(&msg, &keypair);
        hex::encode(sig.serialize())
    }

    pub fn npub(&self) -> String {
        npub_of(&self.pubkey)
    }

    #[allow(dead_code)]
    pub fn export_nsec(&self) -> String {
        to_bech32("nsec", &self.secret.secret_bytes())
    }

    /// Writes the key under its own pubkey and points `identity.json` at it,
    /// so signing in again is a choice rather than a re-import.
    pub fn save(&self) -> Result<(), String> {
        self.write_key_file()?;
        set_active(&self.pubkey)
    }

    /// The phrase goes to disk sealed under the same passphrase as the key: it
    /// is the key in another spelling, so it widens nothing, and it can be
    /// shown again.
    fn write_key_file(&self) -> Result<(), String> {
        let dir = identities_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("create identities dir: {e}"))?;
        let passphrase = crate::keyvault::passphrase()?;
        let ncryptsec = crate::keyvault::encrypt(
            &self.secret.secret_bytes(),
            &passphrase,
            crate::keyvault::LOG_N,
        )?;
        let entropy = match &self.source {
            IdentitySource::Phrase(phrase) => {
                let mnemonic = Mnemonic::parse_in_normalized(Language::English, phrase)
                    .map_err(|e| format!("recovery phrase: {e}"))?;
                let entropy = Zeroizing::new(mnemonic.to_entropy());
                Some(crate::keyvault::seal(
                    &entropy,
                    &passphrase,
                    crate::keyvault::LOG_N,
                )?)
            }
            IdentitySource::Nsec(_) => None,
        };
        let stored = Stored {
            version: FILE_VERSION,
            display_name: self.display_name.clone(),
            pubkey: self.pubkey.clone(),
            ncryptsec: Some(ncryptsec),
            entropy,
            seed_phrase: None,
            nsec: None,
        };
        let content = serde_json::to_string_pretty(&stored)
            .map_err(|e| format!("serialize identity: {e}"))?;
        write_private(&self.key_path(), &content)
    }

    pub fn load() -> Result<Option<Self>, String> {
        encrypt_plaintext_files();
        let path = active_path();
        if !path.exists() {
            return Ok(None);
        }
        let content = std::fs::read_to_string(&path).map_err(|e| format!("read identity: {e}"))?;
        // Before the folder existed the key itself lived here. Moving it out
        // on the first read is what keeps the pointer free of secrets.
        if let Ok(stored) = serde_json::from_str::<Stored>(&content) {
            let identity = Self::from_stored(stored)?;
            identity.save()?;
            return Ok(Some(identity));
        }
        let active: Active =
            serde_json::from_str(&content).map_err(|e| format!("parse identity: {e}"))?;
        if active.version != ACTIVE_VERSION {
            return Err(format!(
                "unknown identity file version {}; expected {}",
                active.version, ACTIVE_VERSION
            ));
        }
        // The filename only locates a candidate; its decrypted key must still match the pointer.
        if active.active.len() == 64 && active.active.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            // Asked here so a vault that cannot open reaches the person, rather than
            // every key below failing quietly and the pointer being dropped.
            let passphrase = crate::keyvault::passphrase()?;
            if let Ok(identity) = Self::from_file_with(
                &identities_dir().join(format!("{}.json", active.active)),
                Some(&passphrase),
            ) && identity.pubkey == active.active
            {
                return Ok(Some(identity));
            }
        }
        match detected().into_iter().find(|f| f.pubkey == active.active) {
            Some(found) => Self::from_file(&found.path).map(Some),
            // The key it named is gone, so the pointer is a dead end, not an
            // error to stop the app with.
            None => {
                let _ = std::fs::remove_file(&path);
                Ok(None)
            }
        }
    }

    /// Loads one of the keys `detected` found and makes it the active one,
    /// copying it into the folder if it was sitting loose beside it.
    pub fn sign_in(pubkey: &str) -> Result<Self, String> {
        let found = detected()
            .into_iter()
            .find(|f| f.pubkey == pubkey)
            .ok_or_else(|| "that identity is no longer on this machine".to_string())?;
        let identity = Self::from_file(&found.path)?;
        if identity.pubkey != pubkey {
            return Err("that identity's key changed; select it again".into());
        }
        identity.save()?;
        Ok(identity)
    }

    fn from_file(path: &Path) -> Result<Self, String> {
        Self::from_file_with(path, None)
    }

    fn from_file_with(path: &Path, passphrase: Option<&Zeroizing<String>>) -> Result<Self, String> {
        let content = std::fs::read_to_string(path).map_err(|e| format!("read identity: {e}"))?;
        let stored: Stored =
            serde_json::from_str(&content).map_err(|e| format!("parse identity: {e}"))?;
        Self::from_stored_with(stored, passphrase)
    }

    fn from_stored(stored: Stored) -> Result<Self, String> {
        Self::from_stored_with(stored, None)
    }

    fn from_stored_with(
        stored: Stored,
        passphrase: Option<&Zeroizing<String>>,
    ) -> Result<Self, String> {
        match stored.version {
            FILE_VERSION => {
                let ncryptsec = stored
                    .ncryptsec
                    .ok_or_else(|| "identity file has no ncryptsec".to_string())?;
                let passphrase = match passphrase {
                    Some(passphrase) => passphrase.clone(),
                    None => crate::keyvault::passphrase()?,
                };
                let bytes = crate::keyvault::decrypt(&ncryptsec, &passphrase)?;
                let mut identity = Self::restore_from_private_key(
                    hex::encode(bytes.as_ref()),
                    stored.display_name,
                )?;
                if let Some(sealed) = stored.entropy {
                    identity.source = recover_phrase(&sealed, &passphrase, &identity.pubkey)
                        .unwrap_or(identity.source);
                }
                Ok(identity)
            }
            PLAINTEXT_FILE_VERSION => {
                if let Some(phrase) = stored.seed_phrase {
                    Self::restore_from_phrase(&phrase, stored.display_name)
                } else if let Some(nsec) = stored.nsec {
                    Self::restore_from_private_key(&nsec, stored.display_name)
                } else {
                    Err("identity file has neither seed_phrase nor nsec".into())
                }
            }
            other => Err(format!(
                "unknown identity file version {other}; expected {FILE_VERSION}"
            )),
        }
    }

    fn key_path(&self) -> PathBuf {
        identities_dir().join(format!("{}.json", self.pubkey))
    }

    pub fn file_path_display(&self) -> String {
        self.key_path().display().to_string()
    }

    pub fn set_display_name(&mut self, name: impl Into<String>) -> Result<(), String> {
        self.display_name = name.into();
        self.save()
    }
}

/// Every key this machine can sign in with, newest name order, deduplicated by
/// pubkey — the folder wins over a copy left loose in the config directory.
pub fn detected() -> Vec<FoundIdentity> {
    let mut found = Vec::new();
    collect_from(&identities_dir(), &mut found, None);
    collect_from(&config_dir(), &mut found, None);
    found.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
            .then_with(|| a.pubkey.cmp(&b.pubkey))
    });
    found
}

/// Signing out leaves the key; this is the one that takes it away.
pub fn forget(pubkey: &str) -> Result<(), String> {
    for found in detected().into_iter().filter(|f| f.pubkey == pubkey) {
        std::fs::remove_file(&found.path).map_err(|e| format!("remove identity: {e}"))?;
    }
    if active_pubkey().as_deref() == Some(pubkey) {
        sign_out()?;
    }
    Ok(())
}

/// Drops the pointer, not the key — the machine forgets who you were, and the
/// setup screen lists you again.
pub fn sign_out() -> Result<(), String> {
    let path = active_path();
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| format!("remove identity: {e}"))?;
    }
    Ok(())
}

/// One key on disk without its secret: enough to draw a row, and to ask for
/// the rest by pubkey when somebody picks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundIdentity {
    pub pubkey: String,
    pub display_name: String,
    pub path: PathBuf,
}

fn collect_from(dir: &Path, out: &mut Vec<FoundIdentity>, version: Option<u32>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => {
            tracing::warn!(dir = %dir.display(), error = %e, "identities folder unreadable");
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(path = %path.display(), error = %e, "identity file unreadable");
                continue;
            }
        };
        let stored = match serde_json::from_str::<Stored>(&content) {
            Ok(s) => s,
            Err(e) => {
                if path.file_name().and_then(|n| n.to_str()) != Some("identity.json") {
                    tracing::debug!(path = %path.display(), error = %e, "not a key file");
                }
                continue;
            }
        };
        if version.is_some_and(|version| stored.version != version) {
            continue;
        }
        if let Some(reason) = stored.rejection() {
            tracing::warn!(path = %path.display(), reason, "key file skipped");
            continue;
        }
        let identity = match Identity::from_stored(stored) {
            Ok(identity) => identity,
            Err(e) => {
                tracing::warn!(path = %path.display(), error = %e, "identity key could not be opened");
                continue;
            }
        };
        if out.iter().any(|f| f.pubkey == identity.pubkey) {
            continue;
        }
        out.push(FoundIdentity {
            pubkey: identity.pubkey,
            display_name: identity.display_name,
            path,
        });
    }
}

/// A key file from before encryption is rewritten the first time the app
/// runs with it, so the plaintext stops existing without anyone signing in.
fn encrypt_plaintext_files() {
    let mut found = Vec::new();
    collect_from(&identities_dir(), &mut found, Some(PLAINTEXT_FILE_VERSION));
    for f in found {
        let Ok(content) = std::fs::read_to_string(&f.path) else {
            continue;
        };
        let Ok(stored) = serde_json::from_str::<Stored>(&content) else {
            continue;
        };
        if stored.version != PLAINTEXT_FILE_VERSION {
            continue;
        }
        match Identity::from_stored(stored).and_then(|id| id.write_key_file().map(|()| id)) {
            Ok(id) => {
                if f.path != id.key_path() {
                    let _ = std::fs::remove_file(&f.path);
                }
                tracing::info!(pubkey = %f.pubkey, "key file encrypted");
            }
            Err(e) => {
                tracing::warn!(path = %f.path.display(), error = %e, "key file left in plaintext")
            }
        }
    }
}

/// Whether any key file is locked under the vault passphrase. Read without
/// opening one: this is asked before the passphrase is known to exist.
#[cfg(not(target_os = "android"))]
pub(crate) fn encrypted_keys_exist() -> Result<bool, String> {
    for dir in [identities_dir(), config_dir()] {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("read {}: {e}", dir.display())),
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            if serde_json::from_str::<Stored>(&content)
                .is_ok_and(|stored| stored.version == FILE_VERSION && stored.ncryptsec.is_some())
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The pointer as a process woken without the app reads it: `dir` is handed
/// in, and nothing is migrated or rewritten, unlike `Identity::load`.
pub(crate) fn active_in(dir: &Path) -> Option<String> {
    let content = std::fs::read_to_string(dir.join("identity.json")).ok()?;
    let active: Active = serde_json::from_str(&content).ok()?;
    (active.version == ACTIVE_VERSION && crate::protocol::is_canonical_pubkey(&active.active))
        .then_some(active.active)
}

/// The locked key of a v2 file under `dir`, read only. Android has no
/// `identities-dir` override, so the folder is always the default one.
pub(crate) fn ncryptsec_in(dir: &Path, pubkey: &str) -> Option<String> {
    if !crate::protocol::is_canonical_pubkey(pubkey) {
        return None;
    }
    let path = dir.join("identities").join(format!("{pubkey}.json"));
    let stored: Stored = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    if stored.version == FILE_VERSION {
        stored.ncryptsec
    } else {
        None
    }
}

fn active_pubkey() -> Option<String> {
    let content = std::fs::read_to_string(active_path()).ok()?;
    serde_json::from_str::<Active>(&content)
        .ok()
        .map(|a| a.active)
}

fn set_active(pubkey: &str) -> Result<(), String> {
    let active = Active {
        version: ACTIVE_VERSION,
        active: pubkey.to_string(),
    };
    let content =
        serde_json::to_string_pretty(&active).map_err(|e| format!("serialize identity: {e}"))?;
    write_private(&active_path(), &content)
}

/// Readers see a complete file, with 0600 before any byte lands.
pub(crate) fn write_private(path: &Path, content: &str) -> Result<(), String> {
    write_private_bytes(path, content.as_bytes())
}

pub(crate) fn write_private_bytes(path: &Path, content: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "identity path has no parent".to_string())?;
    std::fs::create_dir_all(parent).map_err(|e| format!("create config dir: {e}"))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "identity path has no file name".to_string())?;
    let tmp = parent.join(format!(".{name}.{}.tmp", uuid::Uuid::new_v4()));
    {
        use std::io::Write;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts
            .open(&tmp)
            .map_err(|e| format!("write identity: {e}"))?;
        file.write_all(content)
            .and_then(|()| file.sync_all())
            .map_err(|e| format!("write identity: {e}"))?;
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("write identity: {e}")
    })
}

/// A phrase that does not derive the key it sits beside is a backup that
/// would restore someone else, so it is dropped rather than shown.
pub(crate) fn recover_phrase(
    sealed: &str,
    passphrase: &str,
    pubkey: &str,
) -> Option<IdentitySource> {
    let entropy = match crate::keyvault::unseal(sealed, passphrase) {
        Ok(entropy) => entropy,
        Err(e) => {
            tracing::warn!(error = %e, "sealed recovery phrase unreadable");
            return None;
        }
    };
    let mnemonic = Mnemonic::from_entropy_in(Language::English, &entropy).ok()?;
    let from_phrase = Identity::from_mnemonic(mnemonic, String::new()).ok()?;
    if from_phrase.pubkey != pubkey {
        tracing::warn!("sealed recovery phrase derives a different key; ignoring it");
        return None;
    }
    Some(from_phrase.source)
}

/// v2 carries `ncryptsec` and, for a key born from a phrase, its sealed
/// entropy; v1 carried the phrase or nsec in the clear and is still read so
/// it can be rewritten.
#[derive(Serialize, Deserialize)]
struct Stored {
    version: u32,
    display_name: String,
    pubkey: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ncryptsec: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    entropy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seed_phrase: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    nsec: Option<String>,
}

impl Stored {
    /// Why this is not an account: a profile, half a backup, the pointer's own
    /// successor all carry a name and a key and none carries a secret.
    fn rejection(&self) -> Option<&'static str> {
        if self.pubkey.len() != 64 || !self.pubkey.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some("pubkey is not 64 hex characters");
        }
        match self.version {
            FILE_VERSION if self.ncryptsec.is_none() => Some("v2 file without ncryptsec"),
            PLAINTEXT_FILE_VERSION if self.seed_phrase.is_none() && self.nsec.is_none() => {
                Some("v1 file without a secret")
            }
            FILE_VERSION | PLAINTEXT_FILE_VERSION => None,
            _ => Some("unknown file version"),
        }
    }
}

/// Which of the folder's keys is signed in. A separate shape from `Stored` so
/// a v1 file is told apart by parsing, not by trusting its version field.
#[derive(Serialize, Deserialize)]
struct Active {
    version: u32,
    active: String,
}

pub fn npub_of(pubkey: &str) -> String {
    let bytes = hex::decode(pubkey).unwrap_or_default();
    to_bech32("npub", &bytes)
}

fn to_bech32(hrp: &str, data: &[u8]) -> String {
    let hrp = Hrp::parse(hrp).expect("valid hrp");
    bech32::encode::<Bech32>(hrp, data).expect("bech32 encode")
}

/// Folders named for the whole process by a native front end (#566), or for one
/// test thread; either wins over the platform's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Dirs {
    pub config: PathBuf,
    pub cache: PathBuf,
}

static PROCESS_DIRS: std::sync::RwLock<Option<Dirs>> = std::sync::RwLock::new(None);

// Thread-local and not the env var, because `DISCORDIA_CONFIG_DIR` is
// process-global and another test in this binary sets and clears it.
#[cfg(test)]
thread_local! {
    pub(crate) static TEST_CONFIG_DIR: std::cell::RefCell<Option<Dirs>> =
        const { std::cell::RefCell::new(None) };
}

/// `None` gives the folders back to the platform.
#[cfg(feature = "ffi")]
pub(crate) fn set_process_dirs(dirs: Option<Dirs>) {
    *PROCESS_DIRS.write().unwrap_or_else(|e| e.into_inner()) = dirs;
}

// A test's core moved every other test's files while they ran (`dm_image`), so in
// tests only the core's threads and its driver see the process's folders.
#[cfg(all(test, feature = "ffi"))]
thread_local! {
    static SEES_PROCESS_DIRS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(all(test, feature = "ffi"))]
pub(crate) fn see_process_dirs() {
    SEES_PROCESS_DIRS.with(|sees| sees.set(true));
}

pub(crate) fn process_dirs() -> Option<Dirs> {
    #[cfg(all(test, feature = "ffi"))]
    if !SEES_PROCESS_DIRS.with(std::cell::Cell::get) {
        return None;
    }
    PROCESS_DIRS
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// Held by a test that reads the platform's folders while a core may set the process's.
#[cfg(test)]
pub(crate) static PROCESS_DIRS_IN_USE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn overridden() -> Option<Dirs> {
    #[cfg(test)]
    if let Some(dirs) = TEST_CONFIG_DIR.with(|d| d.borrow().clone()) {
        return Some(dirs);
    }
    process_dirs()
}

#[cfg(test)]
pub(crate) fn test_config_dir() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../target")
        .join(format!("test-config-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    TEST_CONFIG_DIR.with(|dir| {
        *dir.borrow_mut() = Some(Dirs {
            config: root.clone(),
            cache: root.clone(),
        })
    });
    root
}

pub fn config_dir() -> PathBuf {
    if let Some(dirs) = overridden() {
        return dirs.config;
    }
    #[cfg(target_os = "android")]
    {
        crate::android::config_dir()
    }
    #[cfg(not(target_os = "android"))]
    {
        if let Some(dir) = std::env::var_os("DISCORDIA_CONFIG_DIR") {
            return PathBuf::from(dir);
        }
        dirs::config_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("discordia")
    }
}

pub fn cache_dir() -> PathBuf {
    if let Some(dirs) = overridden() {
        return dirs.cache;
    }
    #[cfg(target_os = "android")]
    {
        crate::android::cache_dir()
    }
    #[cfg(not(target_os = "android"))]
    {
        config_dir()
    }
}

/// Before the rename the folder was `dioxusfun`; it holds the keys, so it moves
/// rather than starting a new account. Runs before anything opens the folder.
#[cfg(not(target_os = "android"))]
pub fn migrate_legacy_config_dir() {
    if std::env::var_os("DISCORDIA_CONFIG_DIR").is_some() {
        return;
    }
    let Some(base) = dirs::config_dir() else {
        return;
    };
    let (old, new) = (base.join("dioxusfun"), base.join("discordia"));
    if old.is_dir()
        && !new.exists()
        && let Err(e) = std::fs::rename(&old, &new)
    {
        eprintln!(
            "[discordia] could not move {} to {}: {e}",
            old.display(),
            new.display()
        );
    }
}

fn active_path() -> PathBuf {
    config_dir().join("identity.json")
}

pub fn default_identities_dir() -> PathBuf {
    config_dir().join("identities")
}

/// The folder keys live in: the default, unless `identities-dir` in the
/// config folder names another one.
pub fn identities_dir() -> PathBuf {
    identities_dir_override().unwrap_or_else(default_identities_dir)
}

pub fn identities_dir_override() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        None
    }
    #[cfg(not(target_os = "android"))]
    {
        let raw = std::fs::read_to_string(config_dir().join(IDENTITIES_DIR_POINTER)).ok()?;
        let trimmed = raw.trim();
        (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
    }
}

/// `None` returns to the default. The folder is created so the choice is
/// visible at once, and the pointer file stays out of it.
pub fn set_identities_dir(dir: Option<&Path>) -> Result<(), String> {
    if cfg!(target_os = "android") && dir.is_some() {
        return Err("Android identities must stay in the app's private storage.".into());
    }
    let pointer = config_dir().join(IDENTITIES_DIR_POINTER);
    match dir {
        None => match std::fs::remove_file(&pointer) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("reset identities folder: {e}")),
        },
        Some(dir) => {
            if !dir.is_absolute() {
                return Err("the identities folder must be an absolute path".into());
            }
            if dir == default_identities_dir() {
                return set_identities_dir(None);
            }
            std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
            write_private(&pointer, &dir.display().to_string())
        }
    }
}

pub fn truncate_pubkey(pubkey: &str) -> String {
    if pubkey.len() <= 12 {
        return pubkey.to_string();
    }
    format!("{}…{}", &pubkey[..8], &pubkey[pubkey.len() - 4..])
}

pub fn pubkey_from_input(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    if raw.starts_with("nsec") {
        return Err("that is a private key — you want the npub, not the nsec".into());
    }
    if let Some(rest) = raw.strip_prefix("npub") {
        let _ = rest;
        let (hrp, data) = bech32::decode(raw).map_err(|e| format!("not a valid npub: {e}"))?;
        if hrp.as_str() != "npub" {
            return Err(format!("expected an npub, got '{}'", hrp.as_str()));
        }
        if data.len() != 32 {
            return Err("an npub decodes to 32 bytes".into());
        }
        return Ok(hex::encode(data));
    }
    let bytes = hex::decode(raw).map_err(|_| "not an npub or a hex key".to_string())?;
    if bytes.len() != 32 {
        return Err("a nostr pubkey is 32 bytes (64 hex characters)".into());
    }
    Ok(hex::encode(bytes))
}

pub fn discriminator(pubkey: &str) -> &str {
    if pubkey.len() <= 4 {
        return pubkey;
    }
    &pubkey[pubkey.len() - 4..]
}

pub fn color_signature(pubkey: &str, n: usize) -> Vec<String> {
    let mut h: u32 = 0;
    for b in pubkey.bytes() {
        h = h.wrapping_mul(31).wrapping_add(b as u32);
    }
    (0..n)
        .map(|i| {
            h = h.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let hue = h % 360;
            let sat = 62 + (h >> 9) % 24;
            let light = 56 + (h >> 17) % 12;
            let _ = i;
            format!("hsl({hue}, {sat}%, {light}%)")
        })
        .collect()
}

pub fn signature_accent(pubkey: &str) -> String {
    color_signature(pubkey, 1)
        .into_iter()
        .next()
        .unwrap_or_else(|| "hsl(30, 70%, 60%)".into())
}

const HARDENED: u32 = 0x8000_0000;
const NIP06_PATH: [u32; 5] = [44 | HARDENED, 1237 | HARDENED, HARDENED, 0, 0];

fn derive_nip06(seed: &[u8]) -> Result<SecretKey, String> {
    let secp = Secp256k1::new();

    let mut mac = <Hmac<Sha512> as Mac>::new_from_slice(b"Bitcoin seed").expect("hmac key length");
    mac.update(seed);
    let master = mac.finalize().into_bytes();
    let mut key = SecretKey::from_slice(&master[..32]).map_err(|e| format!("master key: {e}"))?;
    let mut chain = [0u8; 32];
    chain.copy_from_slice(&master[32..]);

    for &index in &NIP06_PATH {
        let mut mac = <Hmac<Sha512> as Mac>::new_from_slice(&chain).expect("hmac key length");
        if index & HARDENED != 0 {
            mac.update(&[0u8]);
            mac.update(&key.secret_bytes());
        } else {
            let pk = PublicKey::from_secret_key(&secp, &key);
            mac.update(&pk.serialize());
        }
        mac.update(&index.to_be_bytes());
        let i = mac.finalize().into_bytes();
        let il: [u8; 32] = i[..32].try_into().unwrap();
        let tweak =
            Scalar::from_be_bytes(il).map_err(|_| "derived tweak out of range".to_string())?;
        key = key
            .add_tweak(&tweak)
            .map_err(|e| format!("child key: {e}"))?;
        chain.copy_from_slice(&i[32..]);
    }

    Ok(key)
}

#[cfg(test)]
mod store_tests {
    use super::*;

    #[test]
    fn active_key_opens_once_without_decrypting_other_saved_accounts() {
        sandbox("active-key-once");
        let active = Identity::restore_from_private_key("22".repeat(32), "active").unwrap();
        active.save().unwrap();
        Identity::restore_from_private_key("33".repeat(32), "other")
            .unwrap()
            .save()
            .unwrap();
        set_active(&active.pubkey).unwrap();
        let before = crate::keyvault::derivation_count();
        assert_eq!(Identity::load().unwrap().unwrap().pubkey, active.pubkey);
        assert_eq!(crate::keyvault::derivation_count() - before, 1);
    }

    #[test]
    fn active_filename_cannot_substitute_another_accounts_key() {
        sandbox("active-key-substitution");
        let active = Identity::restore_from_private_key("22".repeat(32), "active").unwrap();
        active.save().unwrap();
        let other = Identity::restore_from_private_key("33".repeat(32), "other").unwrap();
        other.save().unwrap();
        let mut stored: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(other.key_path()).unwrap()).unwrap();
        stored["pubkey"] = serde_json::json!(active.pubkey);
        std::fs::write(active.key_path(), stored.to_string()).unwrap();
        set_active(&active.pubkey).unwrap();
        assert!(Identity::load().unwrap().is_none());
    }

    #[test]
    fn detected_encrypted_keys_ignore_claimed_pubkeys_and_deduplicate_by_secret() {
        let root = sandbox("claimed-encrypted-key");
        let id = Identity::restore_from_private_key("22".repeat(32), "actual").unwrap();
        id.save().unwrap();
        sign_out().unwrap();
        let mut stored: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(id.key_path()).unwrap()).unwrap();
        stored["pubkey"] = serde_json::json!("ab".repeat(32));
        std::fs::write(id.key_path(), stored.to_string()).unwrap();
        stored["pubkey"] = serde_json::json!("cd".repeat(32));
        std::fs::write(root.join("backup.json"), stored.to_string()).unwrap();

        let found = detected();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].pubkey, id.pubkey);
        assert_eq!(found[0].path, id.key_path());
        assert!(Identity::sign_in(&"ab".repeat(32)).is_err());
        assert_eq!(
            Identity::sign_in(&found[0].pubkey).unwrap().pubkey,
            id.pubkey
        );
    }

    #[test]
    fn detected_plaintext_keys_derive_both_nsec_and_phrase_pubkeys() {
        let root = sandbox("claimed-plaintext-key");
        let key = Identity::restore_from_private_key("22".repeat(32), "key").unwrap();
        let phrase_id = Identity::create("phrase").unwrap();
        let IdentitySource::Phrase(phrase) = &phrase_id.source else {
            panic!("expected phrase")
        };
        for (name, secret) in [
            ("key", serde_json::json!({"nsec": "22".repeat(32)})),
            ("phrase", serde_json::json!({"seed_phrase": phrase})),
        ] {
            let mut stored = serde_json::json!({
                "version": 1, "display_name": name, "pubkey": "ab".repeat(32),
            });
            stored
                .as_object_mut()
                .unwrap()
                .extend(secret.as_object().unwrap().clone());
            std::fs::write(root.join(format!("{name}.json")), stored.to_string()).unwrap();
        }
        let found = detected();
        assert_eq!(found.len(), 2);
        assert!(found.iter().any(|f| f.pubkey == key.pubkey));
        assert!(found.iter().any(|f| f.pubkey == phrase_id.pubkey));
        for row in found {
            assert_eq!(Identity::sign_in(&row.pubkey).unwrap().pubkey, row.pubkey);
        }
    }

    #[test]
    fn unreadable_secrets_cannot_shadow_a_valid_identity() {
        let root = sandbox("unreadable-key");
        let id = Identity::restore_from_private_key("22".repeat(32), "valid").unwrap();
        id.save().unwrap();
        std::fs::write(
            root.join("identities/broken.json"),
            serde_json::json!({
                "version": 2, "display_name": "broken", "pubkey": id.pubkey,
                "ncryptsec": "ncryptsec1invalid",
            })
            .to_string(),
        )
        .unwrap();
        std::fs::write(
            root.join("invalid.json"),
            serde_json::json!({
                "version": 1, "display_name": "invalid", "pubkey": "ab".repeat(32),
                "nsec": "00".repeat(32),
            })
            .to_string(),
        )
        .unwrap();
        let found = detected();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].pubkey, id.pubkey);
        assert_eq!(found[0].display_name, "valid");
    }

    /// Every test gets its own config root on its own thread, so the folder
    /// scan sees only what the test put there.
    fn sandbox(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("discordia-identity-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("sandbox");
        TEST_CONFIG_DIR.with(|d| {
            *d.borrow_mut() = Some(Dirs {
                config: dir.clone(),
                cache: dir.clone(),
            })
        });
        dir
    }

    #[test]
    fn simultaneous_private_writes_use_separate_temporary_files() {
        let root = test_config_dir();
        let path = root.join("settings.json");
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(4));
        let writers: Vec<_> = (0..4)
            .map(|index| {
                let path = path.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    let content = serde_json::json!({
                        "writer": index,
                        "payload": "x".repeat(65_536),
                    })
                    .to_string();
                    barrier.wait();
                    write_private(&path, &content)
                })
            })
            .collect();
        for writer in writers {
            writer.join().unwrap().unwrap();
        }
        let value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(value["payload"].as_str().unwrap().len(), 65_536);
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        TEST_CONFIG_DIR.with(|dir| *dir.borrow_mut() = None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_created_phrase_is_read_back_and_an_imported_key_has_none() {
        sandbox("phrase-back");
        let id = Identity::create("maria").expect("identity");
        id.save().expect("save");
        let back = Identity::load().expect("load").expect("signed in");
        assert_eq!(back.source, id.source);
        assert!(matches!(back.source, IdentitySource::Phrase(_)));

        let imported = Identity::restore_from_private_key("22".repeat(32), "nsec").expect("import");
        imported.save().expect("save");
        let content = std::fs::read_to_string(imported.key_path()).expect("file");
        assert!(!content.contains("entropy"), "{content}");
        let back = Identity::sign_in(&imported.pubkey).expect("sign in");
        assert!(matches!(back.source, IdentitySource::Nsec(_)));
    }

    /// A file whose sealed phrase belongs to another key still opens, but the
    /// phrase is not offered as this key's backup.
    #[test]
    fn a_foreign_phrase_beside_a_key_is_dropped() {
        sandbox("foreign-phrase");
        let id = Identity::create("ana").expect("identity");
        id.save().expect("save");
        let other = Identity::create("other").expect("identity");
        let IdentitySource::Phrase(phrase) = &other.source else {
            panic!("expected a phrase")
        };
        let mnemonic = Mnemonic::parse_in_normalized(Language::English, phrase).unwrap();
        let passphrase = crate::keyvault::passphrase().unwrap();
        let sealed =
            crate::keyvault::seal(&mnemonic.to_entropy(), &passphrase, crate::keyvault::LOG_N)
                .unwrap();
        let path = id.key_path();
        let mut file: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        file["entropy"] = serde_json::Value::String(sealed);
        std::fs::write(&path, file.to_string()).unwrap();

        let back = Identity::load().expect("load").expect("signed in");
        assert_eq!(back.pubkey, id.pubkey);
        assert!(
            matches!(back.source, IdentitySource::Nsec(_)),
            "{:?}",
            back.source
        );
    }

    #[test]
    fn a_vault_that_cannot_open_is_an_error_and_keeps_the_pointer() {
        let root = sandbox("vault-missing");
        Identity::create("ana").unwrap().save().unwrap();
        std::fs::remove_file(root.join("vault.key")).unwrap();
        assert!(Identity::load().is_err());
        assert!(root.join("identity.json").exists());
    }

    /// Sign out has to leave something behind, or the list it feeds is always
    /// empty and the whole screen is decoration.
    #[test]
    fn signing_out_keeps_the_key_and_lists_it_again() {
        let root = sandbox("signout");
        let id = Identity::create("malvina").expect("identity");
        id.save().expect("save");
        assert!(
            root.join("identities")
                .join(format!("{}.json", id.pubkey))
                .exists()
        );

        sign_out().expect("sign out");
        assert!(
            Identity::load().expect("load").is_none(),
            "no longer signed in"
        );

        let found = detected();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].pubkey, id.pubkey);
        assert_eq!(found[0].display_name, "malvina");

        let back = Identity::sign_in(&id.pubkey).expect("sign in");
        assert_eq!(back.pubkey, id.pubkey);
        assert_eq!(
            Identity::load().expect("load").map(|i| i.pubkey),
            Some(id.pubkey),
            "picking one makes it the active one"
        );
    }

    /// Forgetting is the destructive half that sign out gave up.
    #[test]
    fn forgetting_removes_the_key_and_the_pointer() {
        let root = sandbox("forget");
        let id = Identity::create("jotace").expect("identity");
        id.save().expect("save");

        forget(&id.pubkey).expect("forget");
        assert!(detected().is_empty());
        assert!(!root.join("identity.json").exists(), "pointer went with it");
        assert!(Identity::load().expect("load").is_none());
    }

    /// Two keys are the point of a list; one must not shadow the other.
    #[test]
    fn both_keys_survive_each_other() {
        sandbox("two");
        let a = Identity::create("aa").expect("a");
        let b = Identity::create("bb").expect("b");
        a.save().expect("save a");
        b.save().expect("save b");

        let found = detected();
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(
            Identity::load().expect("load").map(|i| i.pubkey),
            Some(b.pubkey),
            "the last one saved is the active one"
        );
    }

    /// An install from before the folder existed keeps its key in the pointer
    /// file; the first read has to move it without losing the session.
    #[test]
    fn a_v1_file_migrates_into_the_folder() {
        let root = sandbox("v1");
        let id = Identity::create("legacy").expect("identity");
        let IdentitySource::Phrase(phrase) = &id.source else {
            panic!("expected a phrase")
        };
        let v1 = serde_json::json!({
            "version": 1,
            "display_name": "legacy",
            "pubkey": id.pubkey,
            "seed_phrase": phrase,
        });
        std::fs::write(root.join("identity.json"), v1.to_string()).expect("write v1");

        let loaded = Identity::load().expect("load").expect("still signed in");
        assert_eq!(loaded.pubkey, id.pubkey);
        assert!(
            root.join("identities")
                .join(format!("{}.json", id.pubkey))
                .exists(),
            "the key moved into the folder"
        );
        let pointer = std::fs::read_to_string(root.join("identity.json")).expect("pointer");
        assert!(
            !pointer.contains(phrase.as_str()),
            "the pointer must not keep the secret: {pointer}"
        );
        let key_file =
            std::fs::read_to_string(root.join("identities").join(format!("{}.json", id.pubkey)))
                .expect("key file");
        assert!(
            key_file.contains("ncryptsec1") && !key_file.contains(phrase.as_str()),
            "the key file is encrypted and phrase-free: {key_file}"
        );
        assert_eq!(detected().len(), 1, "and it is listed once, not twice");
    }

    /// A plaintext file that was already in the folder is rewritten on the
    /// first launch, whatever it was called, and the plaintext goes away.
    #[test]
    fn plaintext_files_in_the_folder_are_encrypted_on_load() {
        let root = sandbox("encrypt-on-load");
        let id = Identity::create("early").expect("identity");
        let IdentitySource::Phrase(phrase) = &id.source else {
            panic!("expected a phrase")
        };
        let folder = root.join("identities");
        std::fs::create_dir_all(&folder).expect("folder");
        std::fs::write(
            folder.join("early-backup.json"),
            serde_json::json!({
                "version": 1,
                "display_name": "early",
                "pubkey": id.pubkey,
                "seed_phrase": phrase,
            })
            .to_string(),
        )
        .expect("write v1");

        assert!(
            Identity::load().expect("load").is_none(),
            "nobody is signed in"
        );
        assert!(
            !folder.join("early-backup.json").exists(),
            "plaintext removed"
        );
        let key_file =
            std::fs::read_to_string(folder.join(format!("{}.json", id.pubkey))).expect("v2");
        assert!(key_file.contains("ncryptsec1") && !key_file.contains(phrase.as_str()));

        let back = Identity::sign_in(&id.pubkey).expect("sign in");
        assert_eq!(back.pubkey, id.pubkey, "and the encrypted copy still opens");
    }

    /// The folder can be somewhere else; what is in the default stops showing.
    #[test]
    fn the_identities_folder_can_move() {
        let root = sandbox("move");
        let home = Identity::create("home").expect("identity");
        home.save().expect("save");

        let elsewhere = root.join("elsewhere");
        set_identities_dir(Some(&elsewhere)).expect("set folder");
        assert_eq!(identities_dir(), elsewhere);
        assert!(detected().is_empty(), "the new folder starts empty");

        let away = Identity::create("away").expect("identity");
        away.save().expect("save");
        assert!(elsewhere.join(format!("{}.json", away.pubkey)).exists());
        assert_eq!(detected().len(), 1);

        set_identities_dir(None).expect("reset");
        assert_eq!(identities_dir(), default_identities_dir());
        let found = detected();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].pubkey, home.pubkey);

        assert!(set_identities_dir(Some(Path::new("relative/dir"))).is_err());
    }

    /// The name a write-in-progress carries is one the scan ignores.
    #[test]
    fn a_half_written_file_is_not_listed() {
        let root = sandbox("half");
        let folder = root.join("identities");
        std::fs::create_dir_all(&folder).expect("folder");
        std::fs::write(
            folder.join(".abc.json.4242.tmp"),
            r#"{"version":2,"display"#,
        )
        .expect("tmp");
        assert!(detected().is_empty());
    }

    /// The config folder is full of other json. None of it is an account.
    #[test]
    fn other_config_files_are_not_identities() {
        let root = sandbox("noise");
        std::fs::write(
            root.join("settings.json"),
            r#"{"version":1,"theme":"dark"}"#,
        )
        .expect("settings");
        // The shape of a key file minus the key — a half-written backup.
        std::fs::write(
            root.join("half.json"),
            r#"{"version":1,"display_name":"x","pubkey":"aa","seed_phrase":null}"#,
        )
        .expect("half");
        assert!(detected().is_empty());
    }

    /// Somebody who drops a backup into the folder means it to be an account.
    #[test]
    fn a_key_left_loose_beside_the_folder_is_detected() {
        let root = sandbox("loose");
        let id = Identity::create("dropped").expect("identity");
        let IdentitySource::Phrase(phrase) = &id.source else {
            panic!("expected a phrase")
        };
        std::fs::write(
            root.join("backup.json"),
            serde_json::json!({
                "version": 1,
                "display_name": "dropped",
                "pubkey": id.pubkey,
                "seed_phrase": phrase,
            })
            .to_string(),
        )
        .expect("write backup");

        let found = detected();
        assert_eq!(found.len(), 1, "{found:?}");

        Identity::sign_in(&id.pubkey).expect("sign in");
        assert!(
            root.join("identities")
                .join(format!("{}.json", id.pubkey))
                .exists(),
            "using it files it properly"
        );
        assert_eq!(detected().len(), 1, "and the copy does not double the row");
    }
}

#[cfg(test)]
mod pubkey_input_tests {
    use super::*;

    #[test]
    fn npub_and_hex_are_the_same_key() {
        let id = Identity::create("t").expect("identity");
        let from_hex = pubkey_from_input(&id.pubkey).expect("hex");
        let from_npub = pubkey_from_input(&id.npub()).expect("npub");
        assert_eq!(from_hex, id.pubkey);
        assert_eq!(from_npub, id.pubkey);
    }

    #[test]
    fn an_nsec_is_refused_by_name() {
        let id = Identity::create("t").expect("identity");
        let IdentitySource::Phrase(_) = &id.source else {
            panic!("expected a generated phrase identity")
        };
        let err = pubkey_from_input("nsec1qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqsuchhu")
            .expect_err("must refuse");
        assert!(err.contains("private key"), "unhelpful error: {err}");
    }

    #[test]
    fn nonsense_is_refused() {
        for bad in ["", "hello", "abcd", &"a".repeat(63), &"z".repeat(64)] {
            assert!(pubkey_from_input(bad).is_err(), "{bad:?} should be refused");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use secp256k1::XOnlyPublicKey;

    #[test]
    fn create_and_restore_phrase_yield_same_pubkey() {
        let original = Identity::create("alice").unwrap();
        let phrase = match &original.source {
            IdentitySource::Phrase(p) => p.clone(),
            _ => panic!("expected phrase source"),
        };
        let restored = Identity::restore_from_phrase(&phrase, "alice").unwrap();
        assert_eq!(original.pubkey, restored.pubkey);
    }

    #[test]
    fn import_nsec_round_trips() {
        let original = Identity::create("alice").unwrap();
        let nsec = original.export_nsec();
        let imported = Identity::restore_from_private_key(&nsec, "alice").unwrap();
        assert_eq!(original.pubkey, imported.pubkey);
        assert!(matches!(imported.source, IdentitySource::Nsec(_)));
    }

    #[test]
    fn import_hex_secret() {
        let original = Identity::create("alice").unwrap();
        let hex_secret = hex::encode(original.secret.secret_bytes());
        let imported = Identity::restore_from_private_key(&hex_secret, "alice").unwrap();
        assert_eq!(original.pubkey, imported.pubkey);
    }

    #[test]
    fn pubkey_is_64_hex_and_npub() {
        let id = Identity::create("alice").unwrap();
        assert_eq!(id.pubkey.len(), 64);
        assert!(id.pubkey.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(id.npub().starts_with("npub1"));
    }

    #[test]
    fn signing_round_trips() {
        let id = Identity::create("alice").unwrap();
        let msg = b"hello discordia";
        let sig_hex = id.sign_hex(msg);

        let secp = Secp256k1::new();
        let pk_bytes: [u8; 32] = hex::decode(&id.pubkey).unwrap().try_into().unwrap();
        let xonly = XOnlyPublicKey::from_slice(&pk_bytes).unwrap();
        let digest: [u8; 32] = Sha256::digest(msg).into();
        let m = Message::from_digest(digest);
        let sig_bytes: [u8; 64] = hex::decode(&sig_hex).unwrap().try_into().unwrap();
        let sig = secp256k1::schnorr::Signature::from_slice(&sig_bytes).unwrap();
        assert!(secp.verify_schnorr(&sig, &m, &xonly).is_ok());
    }

    #[test]
    fn discriminator_last_four() {
        let pk = "abcdef0123456789";
        assert_eq!(discriminator(pk), "6789");
        assert_eq!(discriminator("abc"), "abc");
    }
}
