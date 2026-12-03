use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use tokio::sync::broadcast;

use super::event::Event;
use super::relay::{RelayEvent, RelayPool};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Pending,
    Accepted,
    Failed,
}

#[derive(Default)]
pub struct Routes(HashMap<String, (i64, String, Vec<String>)>);

impl Routes {
    pub fn note(&mut self, event: &Event) {
        if event.kind != super::nip17::KIND_DM_RELAYS {
            return;
        }
        let replace = self.0.get(&event.pubkey).is_none_or(|(ts, id, _)| {
            event.created_at > *ts || (event.created_at == *ts && event.id < *id)
        });
        if replace {
            let mut urls = super::nip17::parse_dm_relay_list(event);
            urls.retain(|url| valid_relay(url));
            urls.sort();
            urls.dedup();
            urls.truncate(8);
            self.0.insert(
                event.pubkey.clone(),
                (event.created_at, event.id.clone(), urls),
            );
        }
    }

    pub fn targets(&self, peer: &str, fallback: &[String]) -> Vec<String> {
        self.0
            .get(peer)
            .map(|(_, _, urls)| urls.clone())
            .unwrap_or_else(|| fallback.iter().take(8).cloned().collect())
    }

    pub fn ready_at(&self, peer: &str, now: Instant) -> Instant {
        // An unknown inbox needs time for the standing kind-10050 request to answer.
        if self.0.contains_key(peer) {
            now
        } else {
            now + Duration::from_secs(2)
        }
    }
}

fn valid_relay(raw: &str) -> bool {
    let Ok(url) = url::Url::parse(raw) else {
        return false;
    };
    url.scheme() == "wss"
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
}

/// How long one publish waits for a relay to answer before counting it out.
const ANSWER_DEADLINE: Duration = Duration::from_secs(15);

/// A relay's `OK` to something we published.
#[derive(Clone, Debug)]
struct Answer {
    relay: String,
    id: String,
    accepted: bool,
}

/// The connections to the relays recipients listen on, kept for the session.
///
/// One socket per relay, not one per message: dialling a relay afresh for
/// every DM and dropping it after one event is what relay.damus.io counted as
/// rate-limit violations before banning the address.
pub struct Senders {
    pools: HashMap<String, (RelayPool, Instant)>,
    answers: broadcast::Sender<Answer>,
}

impl Default for Senders {
    fn default() -> Self {
        Self::new()
    }
}

impl Senders {
    const CAP: usize = 32;

    pub fn new() -> Self {
        let (answers, _) = broadcast::channel(256);
        Self {
            pools: HashMap::new(),
            answers,
        }
    }

    fn pool(&mut self, url: &str) -> RelayPool {
        let now = Instant::now();
        if let Some((pool, used)) = self.pools.get_mut(url) {
            *used = now;
            return pool.clone();
        }
        if self.pools.len() >= Self::CAP
            && let Some(oldest) = self
                .pools
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(url, _)| url.clone())
        {
            self.pools.remove(&oldest);
        }
        let (pool, mut events) =
            RelayPool::connect_with_wakeups(vec![url.to_string()], super::wakeups());
        let answers = self.answers.clone();
        tokio::spawn(async move {
            while let Some(event) = events.recv().await {
                if let RelayEvent::Published {
                    relay,
                    id,
                    accepted,
                    message,
                } = event
                {
                    let accepted = accepted || message.starts_with("duplicate:");
                    if !accepted {
                        eprintln!("[nostr] {relay}: rejected event {id} ({message})");
                    }
                    let _ = answers.send(Answer {
                        relay,
                        id,
                        accepted,
                    });
                }
            }
        });
        self.pools.insert(url.to_string(), (pool.clone(), now));
        pool
    }

    /// Publish to every relay in `urls`; accepted as soon as one accepts.
    pub fn publish(
        &mut self,
        event: Event,
        urls: Vec<String>,
    ) -> impl Future<Output = Delivery> + use<> {
        let expected: HashSet<String> = urls.into_iter().collect();
        // Subscribed before the frames go out, or a fast relay's OK is missed.
        let answers = self.answers.subscribe();
        for url in &expected {
            self.pool(url).publish(event.clone());
        }
        await_answers(answers, event.id, expected, ANSWER_DEADLINE)
    }

    pub fn publish_dm(
        &mut self,
        event: Event,
        urls: Vec<String>,
    ) -> impl Future<Output = Delivery> + use<> {
        let expected: HashSet<String> = urls.into_iter().collect();
        let pools: Vec<_> = expected.iter().map(|url| self.pool(url)).collect();
        let has_targets = !pools.is_empty();
        let answers = self.answers.clone();
        retry_dm(
            move || {
                let receiver = answers.subscribe();
                for pool in &pools {
                    pool.publish(event.clone());
                }
                await_answers(
                    receiver,
                    event.id.clone(),
                    expected.clone(),
                    ANSWER_DEADLINE,
                )
            },
            has_targets,
        )
    }

    /// Publish a call signal to every relay, retrying each once, for as long
    /// as the signal has not expired.
    pub fn publish_call(
        &mut self,
        event: Event,
        urls: Vec<String>,
        expires_at: i64,
    ) -> impl Future<Output = Delivery> + use<> {
        let targets: HashSet<String> = urls.into_iter().collect();
        let attempts: Vec<_> = targets
            .into_iter()
            .map(|url| {
                let pool = self.pool(&url);
                let answers = self.answers.clone();
                let event = event.clone();
                async move {
                    for attempt in 0..2 {
                        let remaining = expires_at.saturating_sub(chrono::Utc::now().timestamp());
                        if remaining <= 0 {
                            break;
                        }
                        let deadline = Duration::from_secs(remaining as u64).min(ANSWER_DEADLINE);
                        let answers = answers.subscribe();
                        pool.publish(event.clone());
                        let expected = HashSet::from([url.clone()]);
                        if await_answers(answers, event.id.clone(), expected, deadline).await
                            == Delivery::Accepted
                        {
                            return Delivery::Accepted;
                        }
                        if attempt == 0 {
                            tokio::time::sleep(Duration::from_secs(2)).await;
                        }
                    }
                    Delivery::Failed
                }
            })
            .collect();
        async move {
            if futures_util::future::join_all(attempts)
                .await
                .contains(&Delivery::Accepted)
            {
                Delivery::Accepted
            } else {
                Delivery::Failed
            }
        }
    }
}

async fn retry_dm<F: Future<Output = Delivery>>(
    mut attempt: impl FnMut() -> F,
    has_targets: bool,
) -> Delivery {
    if !has_targets {
        return Delivery::Failed;
    }
    for delay in [0, 2, 6] {
        if delay != 0 {
            tokio::time::sleep(Duration::from_secs(delay)).await;
        }
        if attempt().await == Delivery::Accepted {
            return Delivery::Accepted;
        }
    }
    Delivery::Failed
}

async fn await_answers(
    mut answers: broadcast::Receiver<Answer>,
    id: String,
    expected: HashSet<String>,
    deadline: Duration,
) -> Delivery {
    if expected.is_empty() {
        return Delivery::Failed;
    }
    let mut rejected = HashSet::new();
    let deadline = tokio::time::sleep(deadline);
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            _ = &mut deadline => return Delivery::Failed,
            answer = answers.recv() => match answer {
                Ok(answer) if answer.id == id && expected.contains(&answer.relay) => {
                    if answer.accepted { return Delivery::Accepted; }
                    rejected.insert(answer.relay);
                    if rejected.len() == expected.len() { return Delivery::Failed; }
                }
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => return Delivery::Failed,
            }
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Stored {
    peer: String,
    theirs: Event,
    ours: Event,
}

fn path(pubkey: &str) -> std::path::PathBuf {
    path_in(&crate::identity::config_dir(), pubkey)
}

fn path_in(dir: &std::path::Path, pubkey: &str) -> std::path::PathBuf {
    dir.join(format!("dm-outbox-{pubkey}.json"))
}

/// Adds one message to the outbox the account's service sends at its next
/// start, from a process that has `dir` but no `config_dir` (trap 40).
pub fn queue_in(
    dir: &std::path::Path,
    pubkey: &str,
    peer: &str,
    theirs: &Event,
    ours: &Event,
) -> Result<(), String> {
    let path = path_in(dir, pubkey);
    let mut stored: Vec<Stored> = load_from(path.clone())
        .into_iter()
        .map(|(peer, theirs, ours)| Stored { peer, theirs, ours })
        .collect();
    if stored.len() >= 128 {
        return Err("too many messages await delivery".into());
    }
    stored.push(Stored {
        peer: peer.to_string(),
        theirs: theirs.clone(),
        ours: ours.clone(),
    });
    let raw = serde_json::to_string(&stored).map_err(|error| error.to_string())?;
    crate::identity::write_private(&path, &raw)
}

pub async fn load(pubkey: &str) -> Vec<(String, Event, Event)> {
    let path = path(pubkey);
    tokio::task::spawn_blocking(move || load_from(path))
        .await
        .unwrap_or_default()
}

fn load_from(path: std::path::PathBuf) -> Vec<(String, Event, Event)> {
    let Ok(meta) = std::fs::metadata(&path) else {
        return Vec::new();
    };
    if meta.len() > 4 * 1024 * 1024 {
        return Vec::new();
    }
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(records) = serde_json::from_str::<Vec<Stored>>(&raw) else {
        return Vec::new();
    };
    records
        .into_iter()
        .take(128)
        .filter(|record| record.ours.verify() && record.theirs.verify())
        .map(|record| (record.peer, record.theirs, record.ours))
        .collect()
}

pub async fn persist(pubkey: &str, outbox: &super::outbox::Outbox) -> Result<(), String> {
    let stored: Vec<_> = outbox
        .wrapped()
        .map(|entry| Stored {
            peer: entry.peer.clone(),
            theirs: entry.theirs.clone(),
            ours: entry.ours.clone(),
        })
        .collect();
    let raw = serde_json::to_string(&stored).map_err(|error| error.to_string())?;
    let path = path(pubkey);
    tokio::task::spawn_blocking(move || crate::identity::write_private(&path, &raw))
        .await
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::super::{event, nip17};
    use super::*;

    #[tokio::test]
    async fn dm_publication_retries_until_a_relay_accepts() {
        let mut attempts = [Delivery::Failed, Delivery::Accepted].into_iter();
        assert_eq!(
            retry_dm(|| std::future::ready(attempts.next().unwrap()), true).await,
            Delivery::Accepted
        );

        let mut attempts = 0;
        let result = retry_dm(
            || {
                attempts += 1;
                std::future::ready(Delivery::Failed)
            },
            true,
        )
        .await;
        assert_eq!(result, Delivery::Failed);
        assert_eq!(attempts, 3);
    }

    #[test]
    fn known_inboxes_publish_without_the_discovery_delay() {
        let secret = secp256k1::SecretKey::from_slice(&[7; 32]).unwrap();
        let peer = event::xonly_hex(&secret);
        let mut routes = Routes::default();
        let now = Instant::now();
        assert_eq!(routes.ready_at(&peer, now), now + Duration::from_secs(2));
        routes.note(&nip17::dm_relay_list(
            &secret,
            &["wss://inbox.example".into()],
            1,
        ));
        assert_eq!(routes.ready_at(&peer, now), now);
        routes.note(&nip17::dm_relay_list(&secret, &[], 2));
        assert_eq!(routes.ready_at(&peer, now), now);
        assert!(
            routes
                .targets(&peer, &["wss://fallback.example".into()])
                .is_empty()
        );
    }

    #[test]
    fn newest_signed_recipient_list_wins_and_empty_does_not_fall_back() {
        let secret = secp256k1::SecretKey::from_slice(&[7; 32]).unwrap();
        let peer = event::xonly_hex(&secret);
        let mut routes = Routes::default();
        let list = |urls: &[&str], ts| {
            nip17::dm_relay_list(
                &secret,
                &urls.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                ts,
            )
        };
        routes.note(&list(
            &[
                "wss://recipient.example",
                "file:///tmp/key",
                "wss://recipient.example",
            ],
            2,
        ));
        routes.note(&list(&["wss://stale.example"], 1));
        assert_eq!(
            routes.targets(&peer, &["wss://sender.example".into()]),
            ["wss://recipient.example"]
        );
        routes.note(&list(&[], 3));
        assert!(
            routes
                .targets(&peer, &["wss://sender.example".into()])
                .is_empty()
        );
    }

    async fn fake_relay(accepted: bool) -> (String, tokio::task::JoinHandle<()>) {
        fake_relay_delayed(accepted, Duration::ZERO).await
    }

    #[tokio::test]
    #[ignore = "manual local DM latency measurement"]
    async fn measure_encrypted_dm_publication_latency() {
        use futures_util::{SinkExt, StreamExt};
        let sender = secp256k1::SecretKey::from_slice(&[31; 32]).unwrap();
        let recipient = secp256k1::SecretKey::from_slice(&[32; 32]).unwrap();
        let author = event::xonly_hex(&sender);
        let peer = event::xonly_hex(&recipient);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let recipient_key = peer.clone();
        let relay = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
            for index in 0..12 {
                let raw = socket.next().await.unwrap().unwrap().into_text().unwrap();
                let frame: serde_json::Value = serde_json::from_str(&raw).unwrap();
                assert_eq!(frame[0], "EVENT");
                let gift: Event = serde_json::from_value(frame[1].clone()).unwrap();
                assert!(gift.verify());
                let message = nip17::open_chat(&recipient, &recipient_key, &gift).unwrap();
                assert_eq!(message.content, format!("latency probe {index}"));
                socket
                    .send(tokio_tungstenite::tungstenite::Message::Text(
                        serde_json::json!(["OK", gift.id, true, ""]).to_string(),
                    ))
                    .await
                    .unwrap();
            }
        });
        let mut routes = Routes::default();
        let mut senders = Senders::new();
        let mut tick = tokio::time::interval(Duration::from_millis(100));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        eprintln!(
            "Local encrypted DMs: crypto / scheduled wait / relay+recipient decrypt / total (ms); excludes UI, disk and Internet"
        );
        for index in 0..12 {
            if index == 1 {
                routes.note(&nip17::dm_relay_list(
                    &recipient,
                    &["wss://inbox.example".into()],
                    1,
                ));
            }
            let start = Instant::now();
            let ts = chrono::Utc::now().timestamp();
            let rumor = nip17::chat_rumor(
                &author,
                &peer,
                &format!("latency probe {index}"),
                None,
                &[],
                ts,
            );
            let (theirs, _) = nip17::wrap_both(&sender, &peer, &rumor, ts).unwrap();
            let encrypted = start.elapsed();
            let due = routes.ready_at(&peer, Instant::now());
            loop {
                tick.tick().await;
                if Instant::now() >= due {
                    break;
                }
            }
            let scheduled = start.elapsed();
            let result = tokio::time::timeout(
                Duration::from_secs(5),
                senders.publish(theirs, vec![url.clone()]),
            )
            .await
            .unwrap();
            assert_eq!(result, Delivery::Accepted);
            let total = start.elapsed();
            eprintln!(
                "{index:02} {}: {:.2} / {:.2} / {:.2} / {:.2}",
                if index == 0 { "unknown" } else { "known  " },
                encrypted.as_secs_f64() * 1000.,
                (scheduled - encrypted).as_secs_f64() * 1000.,
                (total - scheduled).as_secs_f64() * 1000.,
                total.as_secs_f64() * 1000.
            );
        }
        relay.await.unwrap();
    }

    async fn fake_relay_delayed(
        accepted: bool,
        delay: Duration,
    ) -> (String, tokio::task::JoinHandle<()>) {
        use futures_util::{SinkExt, StreamExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
            tokio::time::sleep(delay).await;
            while let Some(Ok(tokio_tungstenite::tungstenite::Message::Text(raw))) =
                socket.next().await
            {
                let frame: serde_json::Value = serde_json::from_str(&raw).unwrap();
                if frame[0] == "EVENT" {
                    let response =
                        serde_json::json!(["OK", frame[1]["id"], accepted, "test"]).to_string();
                    socket
                        .send(tokio_tungstenite::tungstenite::Message::Text(response))
                        .await
                        .unwrap();
                    break;
                }
            }
        });
        (url, task)
    }

    #[tokio::test]
    async fn call_signals_reach_slower_relays_after_the_first_acceptance() {
        let secret = secp256k1::SecretKey::from_slice(&[7; 32]).unwrap();
        let event = super::super::event::sign_with(&secret, 123, 1059, vec![], "call".into());
        let (fast, fast_task) = fake_relay(true).await;
        let (slow, slow_task) = fake_relay_delayed(true, Duration::from_millis(150)).await;
        let mut senders = Senders::new();
        assert_eq!(
            senders
                .publish_call(event, vec![fast, slow], chrono::Utc::now().timestamp() + 60)
                .await,
            Delivery::Accepted
        );
        fast_task.await.unwrap();
        slow_task.await.unwrap();
    }

    #[tokio::test]
    async fn call_publication_retries_the_same_event_after_rejection() {
        use futures_util::{SinkExt, StreamExt};
        let secret = secp256k1::SecretKey::from_slice(&[7; 32]).unwrap();
        let event = super::super::event::sign_with(&secret, 123, 1059, vec![], "cancel".into());
        let id = event.id.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            // One connection for both attempts: the retry rides the socket
            // the first attempt opened, never a second dial.
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
            for accepted in [false, true] {
                let raw = socket.next().await.unwrap().unwrap().into_text().unwrap();
                let frame: serde_json::Value = serde_json::from_str(&raw).unwrap();
                assert_eq!(frame[0], "EVENT");
                assert_eq!(frame[1]["id"], id);
                socket
                    .send(tokio_tungstenite::tungstenite::Message::Text(
                        serde_json::json!(["OK", id, accepted, "test"]).to_string(),
                    ))
                    .await
                    .unwrap();
            }
        });
        let mut senders = Senders::new();
        assert_eq!(
            senders
                .publish_call(event, vec![url], chrono::Utc::now().timestamp() + 60)
                .await,
            Delivery::Accepted
        );
        task.await.unwrap();
    }

    #[tokio::test]
    async fn recipient_acceptance_and_all_rejections_have_distinct_results() {
        let secret = secp256k1::SecretKey::from_slice(&[7; 32]).unwrap();
        let event = super::super::event::sign_with(&secret, 123, 1, vec![], "test".into());
        let (rejected, task1) = fake_relay(false).await;
        let (accepted, task2) = fake_relay(true).await;
        let mut senders = Senders::new();
        assert_eq!(
            senders
                .publish_dm(event.clone(), vec![rejected, accepted])
                .await,
            Delivery::Accepted
        );
        task1.await.unwrap();
        task2.await.unwrap();
        let (rejected, task) = fake_relay(false).await;
        assert_eq!(
            senders.publish(event, vec![rejected]).await,
            Delivery::Failed
        );
        task.await.unwrap();
        assert_eq!(
            senders
                .publish(
                    super::super::event::sign_with(&secret, 124, 1, vec![], "test".into()),
                    vec![]
                )
                .await,
            Delivery::Failed
        );
    }
    #[test]
    fn call_history_outbox_survives_reload_without_exposing_its_metadata() {
        use super::super::call_history::{self, Outcome, Record};
        let secret = secp256k1::SecretKey::from_slice(&[1; 32]).unwrap();
        let recipient = secp256k1::SecretKey::from_slice(&[2; 32]).unwrap();
        let record = Record {
            version: 1,
            call_id: uuid::Uuid::new_v4(),
            caller: event::xonly_hex(&secret),
            callee: event::xonly_hex(&recipient),
            started_at: 100,
            outcome: Outcome::Missed,
        };
        let rumor = call_history::rumor(&record.caller, &record, 145).unwrap();
        let (theirs, ours) = nip17::wrap_both(&secret, &record.callee, &rumor, 145).unwrap();
        let serialized = serde_json::to_string(&vec![Stored {
            peer: record.callee.clone(),
            theirs,
            ours,
        }])
        .unwrap();
        assert!(!serialized.contains(&record.call_id.to_string()));
        assert!(!serialized.contains("Missed"));
        let path = std::env::temp_dir().join(format!(
            "discordia-call-outbox-{}.json",
            uuid::Uuid::new_v4()
        ));
        crate::identity::write_private(&path, &serialized).unwrap();
        let reloaded = load_from(path.clone());
        std::fs::remove_file(path).unwrap();
        assert_eq!(reloaded.len(), 1);
        let (peer, theirs, ours) = &reloaded[0];
        assert_eq!(peer, &record.callee);
        for (account, key, wrapped) in [
            (&record.caller, &secret, ours),
            (&record.callee, &recipient, theirs),
        ] {
            let rumor = super::super::nip59::unwrap(key, wrapped).unwrap();
            assert_eq!(
                call_history::open(account, &rumor).unwrap(),
                Some(record.clone())
            );
        }
    }
}
