use dioxus::prelude::*;

use super::*;
use crate::state::{use_app_state, use_gateway};

#[component]
pub fn MediaKeyBridge() -> Element {
    let mut state = use_app_state();
    let gateway = use_gateway();

    let rekey_gateway = gateway.clone();
    use_effect(move || {
        if !state.read().pending_rekey {
            return;
        }
        state.write().pending_rekey = false;
        rekey_after_removal(state, rekey_gateway.clone());
    });

    let roster = use_memo(move || {
        let s = state.read();
        let channel = s.key_channel()?;
        let mut present = present_in(&s, channel);
        present.sort();
        Some((
            channel,
            present,
            s.shares_keys_for(channel) && s.status == crate::state::ConnectionStatus::Ready,
            s.voice_turnover,
        ))
    });

    let send = gateway.clone();
    use_effect(move || {
        let Some((channel, present, can_send, _turnover)) = roster() else {
            forget_everyone();
            return;
        };
        // An offline offer is discarded on reconnect; another device's offer is not relayed.
        if !can_send {
            forget_everyone();
            return;
        }
        let (identity, me, held) = {
            let s = state.read();
            (
                s.identity.clone(),
                s.self_user.as_ref().map(|u| u.pubkey.clone()),
                s.media_key.held_for(channel),
            )
        };
        let (Some(identity), Some(me)) = (identity, me) else {
            return;
        };

        let left_behind = {
            let mut guard = SENT.lock().expect("media key ledger");
            forget_other_channels(guard.get_or_insert_with(Ledger::new), channel)
        };
        if left_behind > 0 {
            tracing::debug!(%channel, left_behind, "forgot the media key ledger of channels we left");
        }
        let forgotten = forget_absent_now(channel, &present);
        if forgotten > 0 {
            tracing::debug!(%channel, forgotten, "forgot the media key ledger for members who left");
        }

        match held {
            Some((epoch, key)) => {
                let others: Vec<&str> = present
                    .iter()
                    .map(String::as_str)
                    .filter(|p| *p != me)
                    .collect();
                if others.is_empty() {
                    tracing::debug!(%channel, epoch, "hold the key; nobody else here yet");
                    return;
                }
                for to in others {
                    if !needs_send(channel, to, (epoch, key)) {
                        continue;
                    }
                    match seal(&key, to, epoch, &identity) {
                        Ok(blob) => {
                            tracing::info!(%to, epoch, "sending the media key");
                            send.send(ClientMessage::ShareMediaKey {
                                channel_id: channel,
                                to: to.to_string(),
                                epoch,
                                blob,
                            });
                            note_sent(channel, to, (epoch, key));
                        }
                        Err(e) => {
                            tracing::warn!(%to, error = %e, "could not seal the media key")
                        }
                    }
                }
            }
            None => {
                let alone = present.iter().all(|p| p == &me);
                let mut state = state;
                let send = send.clone();
                let identity = identity.clone();
                spawn(async move {
                    if !alone {
                        tokio::time::sleep(KEY_WAIT).await;
                    }
                    let now = state.peek();
                    if now.media_key.held_for(channel).is_some()
                        || !now.shares_keys_for(channel)
                        || now.status != crate::state::ConnectionStatus::Ready
                    {
                        return;
                    }
                    drop(now);
                    let key = generate();
                    tracing::info!(
                        %channel,
                        alone,
                        "generating a media key — nobody else offered one"
                    );
                    if !state.write().adopt_media_key(channel, (1, key)) {
                        tracing::info!(%channel, "the call ended while waiting for its key");
                        return;
                    }
                    for to in present_in(&state.peek(), channel) {
                        if to == me || !needs_send(channel, &to, (1, key)) {
                            continue;
                        }
                        if let Ok(blob) = seal(&key, &to, 1, &identity) {
                            send.send(ClientMessage::ShareMediaKey {
                                channel_id: channel,
                                to: to.clone(),
                                epoch: 1,
                                blob,
                            });
                            note_sent(channel, &to, (1, key));
                        }
                    }
                });
            }
        }
    });

    rsx! { Fragment {} }
}
