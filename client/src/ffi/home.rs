//! Home: going to a server by code or address, the last session, why the last
//! one ended, the rendezvous list and its public directory (no gateway, trap 7).

use super::*;

const NOT_AN_ADDRESS: &str = "That isn't an address";

/// `session::SavedSession`, labelled as Home labels it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LastSession {
    pub label: String,
}

/// Self-declared and coarse (trap 25).
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct GeoPoint {
    pub lat: f64,
    pub lon: f64,
}

/// A host as one rendezvous lists it; `direct` when it listed an address of its
/// own, `fresh` while it answered recently enough to enter.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PublicHost {
    pub shortcode: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub idle_secs: u64,
    pub direct: bool,
    pub fresh: bool,
    pub location: Option<GeoPoint>,
}

/// One rendezvous's `/discover`: `hosts`, or the `error` it failed with.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DirectoryAnswer {
    pub rendezvous: String,
    pub label: String,
    pub hosts: Option<Vec<PublicHost>>,
    pub error: Option<String>,
}

/// `removable` is false for the last one: without a rendezvous there is no list and no code.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct RendezvousServer {
    pub url: String,
    pub label: String,
    pub removable: bool,
}

/// What a pasted address says explicitly; the add form keeps its own fields for the rest.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct RendezvousParts {
    pub secure: Option<bool>,
    pub host: String,
    pub port: Option<u16>,
}

#[uniffi::export]
impl Core {
    /// Through `rendezvous` when the host was picked from its directory; else the
    /// only one, or every one asked (`find_code`), whose miss is the error.
    pub async fn join_by_code(&self, code: String, rendezvous: Option<String>) -> Answer<()> {
        self.run(move |inner| async move {
            let typed = code.trim().to_string();
            let listed = inner.settings()?.peek().rendezvous_servers.clone();
            if typed.is_empty() || listed.is_empty() {
                return Ok(());
            }
            let known = rendezvous.or_else(|| crate::session_effects::only_rendezvous(&listed));
            let mode = match known {
                Some(r) => crate::session_effects::code_mode(r, typed),
                None => crate::session_effects::find_code_mode(&listed, typed).await?,
            };
            inner.connect_from_home(mode).await
        })
        .await
    }

    /// What this device last connected to, as Home offers to reconnect.
    pub async fn last_session(&self) -> Answer<Option<LastSession>> {
        self.run(|_| async move { Ok(last_session(crate::session::load()?.as_ref())) })
            .await
    }

    /// Home's Reconnect: the last session, as it was.
    pub async fn reconnect(&self) -> Answer<()> {
        self.run(|inner| async move {
            let Some(saved) = crate::session::load()? else {
                return Ok(());
            };
            inner.connect_from_home(saved.mode).await
        })
        .await
    }

    /// Why the last session ended, in the client's English; its first paragraph is
    /// the explanation and the rest diagnostics. The next connect clears it.
    pub async fn connect_error(&self) -> Answer<Option<String>> {
        self.run(|inner| async move { Ok(inner.connect_error.borrow().clone()) })
            .await
    }

    pub async fn rendezvous_servers(&self) -> Answer<Vec<RendezvousServer>> {
        self.read(Vec::new(), |_, settings| {
            rendezvous_servers(&settings.rendezvous_servers)
        })
        .await
    }

    /// The add form's address from its three fields; `None` is not an address.
    pub fn compose_rendezvous(&self, host: String, secure: bool, port: String) -> Option<String> {
        crate::settings::compose_rendezvous(&host, secure, &port)
    }

    pub fn split_rendezvous(&self, text: String) -> Option<RendezvousParts> {
        crate::settings::split_rendezvous(&text).map(|p| RendezvousParts {
            secure: p.secure,
            host: p.host,
            port: p.port,
        })
    }

    pub fn default_rendezvous_port(&self, secure: bool) -> u16 {
        crate::settings::default_rendezvous_port(secure)
    }

    /// An address `compose_rendezvous` made; one already listed is kept once.
    pub async fn add_rendezvous(&self, url: String) -> Answer<()> {
        self.change_settings(move |next| {
            next.add_rendezvous(&url)
                .map(drop)
                .ok_or_else(|| NOT_AN_ADDRESS.into())
        })
        .await
    }

    /// The last one stays.
    pub async fn remove_rendezvous(&self, url: String) -> Answer<()> {
        self.change_settings(move |next| {
            if next.rendezvous_servers.len() > 1 {
                next.remove_rendezvous(&url);
            }
            Ok(())
        })
        .await
    }

    /// Every rendezvous's `/discover`, in list order.
    pub async fn discover_servers(&self) -> Answer<Vec<DirectoryAnswer>> {
        self.run(|inner| async move {
            let listed = inner.settings()?.peek().rendezvous_servers.clone();
            let asks = listed
                .iter()
                .map(|r| async move { (r.clone(), crate::directory::discover(r).await) });
            let answers = futures_util::future::join_all(asks).await;
            Ok(answers
                .into_iter()
                .map(|(r, answer)| directory_answer(r, answer))
                .collect())
        })
        .await
    }
}

impl Core {
    /// As the Dioxus forms store a change: the whole settings set, then saved.
    pub(super) async fn change_settings<F>(&self, change: F) -> Answer<()>
    where
        F: FnOnce(&mut ClientSettings) -> Answer<()> + Send + 'static,
    {
        self.run(move |inner| async move {
            let mut settings = inner.settings()?;
            let mut next = settings.peek().clone();
            change(&mut next)?;
            settings.set(next.clone());
            crate::settings::save(&next);
            Ok(())
        })
        .await
    }
}

/// `on_disconnect`'s reason, which Home shows; an empty one is a plain leave.
pub(super) fn note_ended(inner: &Inner, reason: &str) {
    *inner.connect_error.borrow_mut() = (!reason.is_empty()).then(|| reason.to_string());
}

/// `App`'s start: a phone's live session goes back in once, held `RESUME_SETTLE` before it counts.
pub(super) fn resume_once(inner: &Rc<Inner>) {
    if inner.resume_tried.replace(true) || inner.session.borrow().is_some() {
        return;
    }
    let saved = crate::session::load().ok().flatten();
    let Some(mode) = crate::session::resume_at_start(saved, cfg!(target_os = "android")) else {
        return;
    };
    if let Err(error) = inner.start_session(mode) {
        tracing::warn!(%error, "could not resume the last session");
        return;
    }
    let generation = inner.generation.get();
    let weak = Rc::downgrade(inner);
    tokio::task::spawn_local(async move {
        tokio::time::sleep(crate::session::RESUME_SETTLE).await;
        let held = weak
            .upgrade()
            .is_some_and(|i| i.generation.get() == generation && i.session.borrow().is_some());
        if held {
            let _ = crate::session::set_live(true);
        }
    });
}

pub(crate) fn last_session(saved: Option<&crate::session::SavedSession>) -> Option<LastSession> {
    saved.map(|s| LastSession {
        label: crate::session::label(s),
    })
}

pub(crate) fn rendezvous_servers(listed: &[String]) -> Vec<RendezvousServer> {
    listed
        .iter()
        .map(|url| RendezvousServer {
            label: crate::settings::rendezvous_label(url),
            removable: listed.len() > 1,
            url: url.clone(),
        })
        .collect()
}

pub(crate) fn public_host(entry: &crate::protocol::rendezvous::DiscoverEntry) -> PublicHost {
    PublicHost {
        shortcode: entry.shortcode.clone(),
        name: entry.name.clone(),
        description: entry.description.clone(),
        idle_secs: entry.idle_secs,
        direct: crate::directory::direct(entry),
        fresh: crate::directory::freshness(entry.idle_secs).1,
        location: entry.location.map(|p| GeoPoint {
            lat: p.lat,
            lon: p.lon,
        }),
    }
}

pub(crate) fn directory_answer(
    rendezvous: String,
    answer: Result<Vec<crate::protocol::rendezvous::DiscoverEntry>, String>,
) -> DirectoryAnswer {
    let label = crate::settings::rendezvous_label(&rendezvous);
    match answer {
        Ok(entries) => DirectoryAnswer {
            rendezvous,
            label,
            hosts: Some(entries.iter().map(public_host).collect()),
            error: None,
        },
        Err(error) => DirectoryAnswer {
            rendezvous,
            label,
            hosts: None,
            error: Some(error),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::rendezvous::DiscoverEntry;

    fn entry(code: &str, idle_secs: u64, addrs: &[&str]) -> DiscoverEntry {
        DiscoverEntry {
            shortcode: code.into(),
            name: Some("Den".into()),
            description: None,
            idle_secs,
            transport_key: None,
            transport_addrs: addrs.iter().map(|a| a.to_string()).collect(),
            relay_url: None,
            location: Some(crate::protocol::rendezvous::GeoPoint {
                lat: 1.5,
                lon: -2.5,
            }),
        }
    }

    #[test]
    fn a_directory_row_says_how_it_is_reached_and_how_fresh_it_is() {
        let direct = public_host(&entry("fox", 3, &["203.0.113.4:7000", "relay"]));
        assert!(direct.direct && direct.fresh);
        assert_eq!(
            direct.location,
            Some(GeoPoint {
                lat: 1.5,
                lon: -2.5
            })
        );
        let relayed = public_host(&entry("owl", 600, &["not an address"]));
        assert!(!relayed.direct && !relayed.fresh);
    }

    #[test]
    fn each_rendezvous_answers_for_itself() {
        let up = directory_answer("ws://a:7700".into(), Ok(vec![entry("fox", 0, &[])]));
        assert_eq!(up.hosts.as_ref().map(Vec::len), Some(1));
        assert_eq!(up.error, None);
        let down = directory_answer("ws://b:7700".into(), Err("fetch: refused".into()));
        assert_eq!(
            (down.hosts, down.error.as_deref()),
            (None, Some("fetch: refused"))
        );
        assert_eq!(down.label, crate::settings::rendezvous_label("ws://b:7700"));
    }

    #[test]
    fn the_last_rendezvous_cannot_be_removed() {
        let one = rendezvous_servers(&["ws://a:7700".into()]);
        assert!(!one[0].removable);
        let two = rendezvous_servers(&["ws://a:7700".into(), "ws://b:7700".into()]);
        assert!(two.iter().all(|r| r.removable));
    }

    #[test]
    fn the_last_session_is_labelled_as_home_labels_it() {
        let saved = crate::session::SavedSession {
            mode: SessionMode::ByCode {
                rendezvous_url: "ws://a:7700".into(),
                code: "fox".into(),
            },
            live: false,
        };
        assert_eq!(
            last_session(Some(&saved)).map(|l| l.label),
            Some(crate::session::label(&saved))
        );
        assert_eq!(last_session(None), None);
    }
}
