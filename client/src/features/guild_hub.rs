use dioxus::prelude::*;

use crate::guild_hub_flow::{self as flow, Action, Outcome, Pending};
use crate::state::{ServerSession, use_app_state, use_gateway};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Create,
    Explore,
    Discord,
}

#[component]
pub fn AddGuildDialog(on_close: EventHandler<()>) -> Element {
    let state = use_app_state();
    let gateway = use_gateway();
    let mut tab = use_signal(|| Tab::Create);
    let mut name = use_signal(String::new);
    let mut invite = use_signal(String::new);
    let mut filter = use_signal(String::new);
    let import_locked = use_signal(|| false);
    let mut pending = use_signal(|| None::<Pending>);
    let mut serial = use_signal(|| 0_u64);
    let mut error = use_signal(|| None::<String>);
    let mut catalog_loading = use_signal(|| None::<(u64, u64)>);
    let mut catalog_loaded = use_signal(|| false);

    let observations = use_memo(move || flow::seen(&state.read()));
    use_effect(move || {
        let seen = observations();
        if let Some(request) = pending() {
            match flow::outcome(&request, &seen, invite.peek().trim()) {
                Outcome::Done | Outcome::Rules => {
                    pending.set(None);
                    on_close.call(());
                }
                Outcome::Failed(message) => {
                    error.set(Some(message));
                    pending.set(None);
                }
                Outcome::Waiting => {}
            }
        }
        if let Some((_, before)) = catalog_loading() {
            match flow::catalog_outcome(before, &seen) {
                Outcome::Done | Outcome::Rules => {
                    catalog_loading.set(None);
                    catalog_loaded.set(true);
                }
                Outcome::Failed(message) => {
                    catalog_loading.set(None);
                    error.set(Some(message));
                }
                Outcome::Waiting => {}
            }
        }
    });

    let begin = move |action: Action| {
        if pending.peek().is_some() || *import_locked.peek() {
            return false;
        }
        let next = serial().wrapping_add(1);
        let request = match flow::begin(state, next, action) {
            Ok(request) => request,
            Err(message) => {
                error.set(Some(message.into()));
                return false;
            }
        };
        serial.set(next);
        error.set(None);
        pending.set(Some(request));
        spawn(async move {
            tokio::time::sleep(flow::PATIENCE).await;
            if pending.peek().as_ref().is_some_and(|p| p.serial == next) {
                pending.set(None);
                error.set(Some(flow::UNCONFIRMED.into()));
            }
        });
        true
    };

    let fetch_catalog = {
        let gateway = gateway.clone();
        move |offset: u32| {
            if catalog_loading.peek().is_some() {
                return;
            }
            let revision = match flow::fetch_catalog(state, &gateway, offset) {
                Ok(revision) => revision,
                Err(message) => {
                    error.set(Some(message.into()));
                    return;
                }
            };
            let next = serial().wrapping_add(1);
            serial.set(next);
            catalog_loading.set(Some((next, revision)));
            error.set(None);
            spawn(async move {
                tokio::time::sleep(flow::CATALOG_PATIENCE).await;
                if *catalog_loading.peek() == Some((next, revision)) {
                    catalog_loading.set(None);
                    error.set(Some(flow::CATALOG_FAILED.into()));
                }
            });
        }
    };
    let close = move |_| {
        if !*import_locked.peek() && pending.peek().is_none() {
            on_close.call(());
        }
    };
    let locked = import_locked() || pending().is_some();
    let ready = state.read().server_session() == ServerSession::Live;
    let may_create = flow::may_create(&state.read());
    let operator_only = flow::creates_as_operator(&state.read());
    let available = flow::available(&state.read(), &filter());
    let catalog_len = state.read().catalog.len();
    let catalog_total = state.read().catalog_total as usize;

    rsx! {
        div {
            class: "dxf-backdrop-in guild-hub-backdrop",
            onclick: close,
            onkeydown: move |e| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    if !*import_locked.peek() && pending.peek().is_none() { on_close.call(()); }
                }
            },
            div {
                class: "dxf-modal-in guild-hub",
                "data-dxf-steady": "true",
                role: "dialog",
                aria_modal: "true",
                aria_labelledby: "guild-hub-title",
                onclick: move |e| e.stop_propagation(),
                header { class: "guild-hub-header",
                    div {
                        h3 { id: "guild-hub-title", {crate::i18n::text("Add guild", &[])} }
                        p { {crate::i18n::text("Create a home, join one here, or bring yours from Discord.", &[])} }
                    }
                    button { class: "guild-hub-close", title: crate::i18n::text("Close", &[]), aria_label: crate::i18n::text("Close", &[]), disabled: locked, onclick: close, "×" }
                }
                div { class: "guild-hub-tabs", role: "tablist", aria_label: crate::i18n::text("Add guild options", &[]),
                    for (choice, label, suffix) in [(Tab::Create, "Create", "create"), (Tab::Explore, "Explore", "explore"), (Tab::Discord, "Discord", "discord")] {
                        button {
                            key: "{suffix}",
                            id: "guild-tab-{suffix}",
                            role: "tab",
                            aria_selected: tab() == choice,
                            aria_controls: "guild-panel-{suffix}",
                            disabled: locked,
                            onclick: {
                                let mut fetch_catalog = fetch_catalog.clone();
                                move |_| {
                                    tab.set(choice);
                                    error.set(None);
                                    if choice == Tab::Explore && !catalog_loaded() { fetch_catalog(0); }
                                }
                            },
                            {crate::i18n::label(label)}
                        }
                    }
                }
                div { class: "guild-hub-content",
                    if let Some(message) = error() { div { class: "guild-hub-error", role: "alert", {crate::i18n::message(&(message).to_string())} } }
                    div { id: "guild-panel-create", role: "tabpanel", aria_labelledby: "guild-tab-create", hidden: tab() != Tab::Create,
                        h4 { {crate::i18n::text("Your own guild", &[])} }
                        p { class: "guild-hub-description", {crate::i18n::text("Create a new space on this server. You can set its picture, channels and permissions afterwards.", &[])} }
                        if !may_create {
                            p { class: "guild-hub-description", role: "note", {crate::i18n::text("Only this server's operator creates guilds here.", &[])} }
                        }
                        form { class: "guild-hub-form", hidden: !may_create,
                            onsubmit: {
                                let gateway = gateway.clone();
                                let mut begin = begin;
                                move |_| {
                                    let value = match flow::create_name(&name()) {
                                        Ok(value) => value,
                                        Err(message) => { error.set(Some(message)); return; }
                                    };
                                    if begin(Action::Create(value.clone())) {
                                        flow::create(&gateway, value);
                                    }
                                }
                            },
                            label { r#for: "guild-hub-name", {crate::i18n::text("Guild name", &[])} }
                            input { id: "guild-hub-name", autofocus: true, maxlength: 64, placeholder: crate::i18n::text("Give your guild a name", &[]), value: "{name}", disabled: locked, oninput: move |e| name.set(e.value()) }
                            div { class: "guild-hub-actions", button { class: if operator_only { "guild-hub-primary dxf-only" } else { "guild-hub-primary" }, r#type: "submit", disabled: locked || !ready || name().trim().is_empty(),
                                if pending().is_some() { {crate::i18n::text("Creating…", &[])} } else { {crate::i18n::text("Create guild", &[])} }
                                if operator_only { super::owner_badge::OnlyBadge { only: super::owner_badge::Only::ServerOwner, corner: true } }
                            } }
                        }
                    }
                    div { id: "guild-panel-explore", role: "tabpanel", aria_labelledby: "guild-tab-explore", hidden: tab() != Tab::Explore,
                        h4 { {crate::i18n::text("Find your next guild", &[])} }
                        p { class: "guild-hub-description", {crate::i18n::text("Browse public guilds on this host, or join with an invite code.", &[])} }
                        div { class: "guild-hub-catalog-tools",
                            input { aria_label: crate::i18n::text("Search guilds", &[]), placeholder: crate::i18n::text("Search guilds…", &[]), value: "{filter}", oninput: move |e| filter.set(e.value()) }
                            button { disabled: locked || catalog_loading().is_some() || !ready, onclick: { let mut fetch_catalog = fetch_catalog.clone(); move |_| fetch_catalog(0) }, {crate::i18n::text("Refresh", &[])} }
                        }
                        div { class: "guild-hub-catalog", aria_busy: catalog_loading().is_some(),
                            if catalog_loading().is_some() { p { class: "guild-hub-description", role: "status", {crate::i18n::text("Loading guilds…", &[])} } }
                            if catalog_loaded() && available.is_empty() && catalog_loading().is_none() {
                                p { class: "guild-hub-description", if filter().trim().is_empty() { {crate::i18n::text("No more public guilds here. Try an invite or create your own.", &[])} } else { {crate::i18n::text("No guilds match your search.", &[])} } }
                            }
                            for g in available {
                                {
                                    let gateway = gateway.clone();
                                    let mut begin = begin;
                                    let gid = g.id;
                                    let label = g.icon.clone().unwrap_or_else(|| g.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into()));
                                    rsx! {
                                        div { key: "{gid}", class: "guild-hub-guild",
                                            span { class: "guild-hub-icon", "{label}" }
                                            div { class: "guild-hub-guild-info", strong { "{g.name}" } span { {crate::i18n::plural("{0} member", "{0} members", (g . member_count) as usize)} } }
                                            button { disabled: locked || !ready, onclick: move |_| {
                                                if begin(Action::Join(gid)) { flow::join(&gateway, gid); }
                                            }, {crate::i18n::text("Join", &[])} }
                                        }
                                    }
                                }
                            }
                            if catalog_len < catalog_total { button { disabled: locked || catalog_loading().is_some() || !ready, onclick: { let mut fetch_catalog = fetch_catalog.clone(); move |_| fetch_catalog(catalog_len as u32) }, {crate::i18n::text("Load more", &[])} } }
                        }
                        form { class: "guild-hub-invite",
                            onsubmit: {
                                let gateway = gateway.clone();
                                let mut begin = begin;
                                move |_| {
                                    let code = invite().trim().to_string();
                                    if !code.is_empty() && begin(Action::Invite) { flow::join_by_invite(&gateway, code); }
                                }
                            },
                            label { r#for: "guild-hub-invite", {crate::i18n::text("Have an invite code?", &[])} }
                            div { class: "guild-hub-catalog-tools",
                                input { id: "guild-hub-invite", placeholder: crate::i18n::text("Paste an invite code", &[]), value: "{invite}", disabled: locked, oninput: move |e| invite.set(e.value()) }
                                button { class: "guild-hub-primary", r#type: "submit", disabled: locked || !ready || invite().trim().is_empty(), {crate::i18n::text("Join", &[])} }
                            }
                        }
                        if pending().is_some() { p { class: "guild-hub-description", role: "status", {crate::i18n::text("Waiting for the server…", &[])} } }
                    }
                    div { id: "guild-panel-discord", role: "tabpanel", aria_labelledby: "guild-tab-discord", hidden: tab() != Tab::Discord,
                        h4 { {crate::i18n::text("Bring your guild from Discord", &[])} }
                        super::discord_import::DiscordImportPanel { locked: import_locked, on_close }
                    }
                }
            }
        }
    }
}
