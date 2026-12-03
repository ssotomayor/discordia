use std::sync::Arc;

use dioxus::prelude::*;

use super::{Merge, ScanWorker, Source, ipc};
use crate::protocol::{Activity, ClientMessage};
use crate::state::use_gateway;

/// The settings the service actually acts on, lifted out of `ClientSettings` so
/// the task holds a plain value rather than reaching back into a `Signal`.
#[derive(Clone, PartialEq, Eq)]
struct Config {
    share: bool,
    detect: bool,
    discord_socket: bool,
    extra: Vec<(String, String)>,
}

/// Mounted inside a session: an activity has nowhere to go without a gateway.
/// Windows uses our private RPC names; the partial protocol cannot serve games' Discord SDKs.
#[component]
pub fn PresenceService() -> Element {
    let gateway = use_gateway();
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();

    let config = Config {
        share: settings.read().share_activity,
        detect: settings.read().detect_games,
        discord_socket: settings.read().discord_rpc_socket,
        extra: settings.read().detect_extra.clone(),
    };

    // `use_future` runs once on mount and never again, so the toggles reach the
    // task through a channel rather than by it re-reading the signal.
    let config_tx = use_hook(|| {
        let (tx, rx) = tokio::sync::watch::channel(config.clone());
        (Arc::new(tx), rx)
    });
    let (tx_handle, config_rx) = config_tx;
    {
        let tx_handle = tx_handle.clone();
        use_effect(move || {
            let next = Config {
                share: settings.read().share_activity,
                detect: settings.read().detect_games,
                discord_socket: settings.read().discord_rpc_socket,
                extra: settings.read().detect_extra.clone(),
            };
            tx_handle.send_if_modified(|held| {
                let changed = *held != next;
                if changed {
                    *held = next;
                }
                changed
            });
        });
    }

    use_future(move || {
        let gateway = gateway.clone();
        let mut config_rx = config_rx.clone();
        async move {
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(Source, Option<Activity>)>();
            let mut merge = Merge::default();
            let mut published: Option<Activity> = None;
            let mut scanning: Option<ScanWorker> = None;
            let mut rpc_tasks = tokio::task::JoinSet::new();
            let mut listening = false;

            loop {
                let cfg = config_rx.borrow().clone();

                if cfg.share && cfg.detect && scanning.is_none() {
                    scanning = Some(ScanWorker::start(tx.clone(), cfg.extra.clone()));
                }
                if let Some(worker) = &scanning {
                    let mut extra = worker.extra.lock();
                    if *extra != cfg.extra {
                        extra.clone_from(&cfg.extra);
                    }
                }
                if !(cfg.share && cfg.detect) {
                    scanning = None;
                }

                // Bound once and kept: releasing the socket name mid-session
                // would hand it to whatever asks next, which is the thing the
                // person turning this off is trying to avoid.
                if cfg.share && !listening {
                    listening = true;
                    let (rpc_tx, mut rpc_rx) = tokio::sync::mpsc::unbounded_channel();
                    rpc_tasks.spawn(ipc::listen(ipc::socket_names(cfg.discord_socket), rpc_tx));
                    let tx = tx.clone();
                    rpc_tasks.spawn(async move {
                        while let Some(update) = rpc_rx.recv().await {
                            if tx.send((Source::Rpc, update.activity)).is_err() {
                                return;
                            }
                        }
                    });
                }

                let now = cfg.share.then(|| merge.current().cloned()).flatten();
                if now != published {
                    published = now.clone();
                    gateway.send(ClientMessage::SetActivity { activity: now });
                }

                tokio::select! {
                    got = rx.recv() => match got {
                        Some((source, activity)) => merge.apply(source, activity),
                        None => return,
                    },
                    changed = config_rx.changed() => {
                        if changed.is_err() {
                            return;
                        }
                    }
                }
            }
        }
    });

    rsx! { Fragment {} }
}
