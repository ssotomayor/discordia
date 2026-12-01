//! Nostr, as this client speaks it.
//!
//! Identity has always been a Nostr keypair (`crate::identity`), but nothing
//! outside this module has ever talked to a *relay*. This is where that changes, so
//! direct messages can live on relays a friend can reach from any server
//! instead of in the database of whoever happens to be hosting.
//!
//! Built in slices, because each one is verifiable on its own:
//!
//! - `nip44` — the encryption. Pure, offline, and checked against the spec's
//!   own test vectors, which is what makes a hand-written crypto module a
//!   checked claim rather than an assurance.
//! - `event` — NIP-01 ids and signatures.
//! - `nip59` — the gift wrap. What hides the *sender* from a relay, not just
//!   the content: the outer layer is signed by a throwaway key.
//! - `nip17` — chat semantics over that wrap.
//! - `nip02` — the contact list. Public and replaceable, unlike the messages.
//! - `nip51` — the mute list, which is what blocking a stranger writes.
//! - `metadata` — kind 0, the name a key publishes for itself. The only name a
//!   peer you share no server with will ever have.
//! - `xp` — NIP-78 app data: a level that spans servers, self-asserted and
//!   labelled as such wherever it is drawn.
//! - `profile` — NIP-78 app data again: the profile, encrypted to ourselves,
//!   so a second device does not push a stale one to every server.
//! - `read_marks` — NIP-78 app data a third time: read marks, encrypted to
//!   ourselves, so a second device does not show read messages as new.
//! - `relay` — the relay client and pool.
//! - `service` — the task that owns the pool and feeds `AppState`, shaped like
//!   `net::spawn_gateway` deliberately.

pub mod blossom;
pub mod call_history;
pub mod calls;
pub mod delivery;
pub mod dm_image;
pub mod metadata;
pub mod nip02;
pub mod nip17;
pub mod nip51;
pub mod older;
pub mod outbox;
pub mod profile;
pub mod reactions;
pub mod read_marks;
pub mod replies;
pub mod service;
pub mod xp;

pub use discordia_nostr::{event, nip44, nip59, relay};

/// The push relay watches the same relays the Nostr service dials, or misses DMs.
pub(crate) fn dm_relays(saved: &crate::settings::ClientSettings) -> Vec<String> {
    if saved.dm_relays.is_empty() {
        relay::DEFAULT_RELAYS
            .iter()
            .map(|url| (*url).to_string())
            .collect()
    } else {
        saved.dm_relays.clone()
    }
}

/// Every pool takes these, so none keeps a dead socket after an Android resume.
pub(crate) fn wakeups() -> Option<tokio::sync::watch::Receiver<u64>> {
    #[cfg(target_os = "android")]
    {
        Some(crate::android::nostr_wakeups())
    }
    #[cfg(not(target_os = "android"))]
    {
        None
    }
}
