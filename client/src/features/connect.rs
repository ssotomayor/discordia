use dioxus::prelude::*;

use crate::identity::Identity;

const LABEL: &str = "text-[11px] uppercase tracking-[0.09em] text-[var(--text-dim)]";

#[component]
pub(crate) fn ConnectionErrorPanel(message: String) -> Element {
    let mut copy_result = use_signal(|| None::<(String, bool)>);
    let result = copy_result()
        .filter(|(copied, _)| copied == &message)
        .map(|(_, ok)| ok);
    let to_copy = message.clone();
    let (explanation, details) = message.split_once("\n\n").unwrap_or((&message, ""));
    rsx! {
        div { role: "alert", class: "text-[12.5px] text-[var(--danger)] border border-[var(--border)] rounded-[11px] px-4 py-3",
            p { style: "overflow-wrap: anywhere; user-select: text;", "{explanation}" }
            if !details.is_empty() {
                details { class: "mt-2 text-[var(--text-muted)]",
                    summary { {crate::i18n::text("Diagnostic details", &[])} }
                    div { style: "white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; max-height: 20rem; overflow-y: auto;", "{details}" }
                }
            }
            button {
                r#type: "button",
                class: "mt-3 text-xs px-3 py-2 rounded-lg border border-[var(--border)] text-[var(--text)] hover:bg-[var(--panel2)]",
                onclick: move |_| {
                    let ok = crate::clipboard::copy_text(&to_copy);
                    copy_result.set(Some((to_copy.clone(), ok)));
                },
                if result == Some(true) { {crate::i18n::text("Copied", &[])} } else { {crate::i18n::text("Copy diagnostics", &[])} }
            }
            if result == Some(false) {
                p { class: "mt-2 text-xs", {crate::i18n::text("Couldn't copy. Select the text above and copy it manually.", &[])} }
            }
        }
    }
}

/// Where saved emoji pictures go so a DM can link them. On the account card,
/// where DMs live, and in the profile editor beside the emoji it serves.
#[component]
pub(crate) fn BlobServerField() -> Element {
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let mut adding = use_signal(|| false);
    let mut draft = use_signal(String::new);
    let mut note = use_signal(|| None::<String>);
    let current = settings.read().emoji_blob_server.clone();
    let choices = settings.read().blob_server_choices();
    let removable = current
        .as_ref()
        .filter(|url| settings.read().blob_servers.contains(url))
        .cloned();
    let mut store = move |next: crate::settings::ClientSettings| {
        settings.set(next.clone());
        crate::settings::save(&next);
    };
    let mut add = move || {
        let mut next = settings.read().clone();
        if let Err(why) = crate::account_card::add_emoji_server(&mut next, &draft()) {
            note.set(Some(why));
            return;
        }
        store(next);
        draft.set(String::new());
        adding.set(false);
        note.set(None);
    };
    let summary = match &current {
        Some(url) => format!("Emoji in DMs — {}", blob_host(url)),
        None => "Emoji in DMs — off".to_string(),
    };
    rsx! {
        details { class: "text-[10px] text-[var(--text-dim)]",
            summary { class: "cursor-pointer hover:text-[var(--text-muted)] transition-colors", "{summary}" }
            div { class: "mt-1 text-[var(--text-muted)]",
                {crate::i18n::text("Your saved emoji's pictures upload here so a DM can link them. Off: only small pictures fit inside the message; large ones go as text.", &[])}
            }
            div { class: "flex items-center gap-1 mt-1.5",
                div { class: "flex-1 min-w-0",
                    select {
                        class: "w-full rounded border border-[var(--border)] bg-[var(--panel2)] text-[var(--text)] pl-2 py-1 font-mono text-[11px] focus:outline-none focus:border-[var(--accent)]",
                        onchange: move |e| {
                            let value = e.value();
                            let mut next = settings.read().clone();
                            crate::account_card::select_emoji_server(&mut next, (value != BLOB_OFF).then_some(value));
                            store(next);
                            note.set(None);
                        },
                        for url in choices {
                            option {
                                key: "{url}",
                                value: "{url}",
                                selected: current.as_deref() == Some(url.as_str()),
                                "{blob_host(&url)}"
                            }
                        }
                        option {
                            value: BLOB_OFF,
                            selected: current.is_none(),
                            {crate::i18n::text("Off — inside the message", &[])}
                        }
                    }
                }
                if let Some(url) = removable {
                    button {
                        r#type: "button",
                        class: "dxf-btn-quiet dxf-btn-sm",
                        title: crate::i18n::text("Remove this server from the list", &[]),
                        onclick: move |_| {
                            let mut next = settings.read().clone();
                            next.remove_blob_server(&url);
                            store(next);
                        },
                        {crate::i18n::text("Remove", &[])}
                    }
                }
                button {
                    r#type: "button",
                    class: "dxf-btn-quiet dxf-btn-sm",
                    onclick: move |_| { adding.toggle(); note.set(None); },
                    if adding() { {crate::i18n::text("Cancel", &[])} } else { {crate::i18n::text("+ Add", &[])} }
                }
            }
            if adding() {
                div { class: "flex gap-1 mt-1",
                    input {
                        class: "flex-1 min-w-0 bg-transparent border border-[var(--border)] rounded px-2 py-1 text-[11px] text-[var(--text)] font-mono focus:outline-none focus:border-[var(--accent)]",
                        placeholder: crate::i18n::text("https://blossom.example", &[]),
                        value: "{draft}",
                        autofocus: true,
                        oninput: move |e| draft.set(e.value()),
                        onkeydown: move |e| {
                            if e.key() == Key::Enter {
                                add();
                            } else if e.key() == Key::Escape {
                                adding.set(false);
                            }
                        },
                    }
                    button {
                        r#type: "button",
                        class: "dxf-cta dxf-btn-sm",
                        onclick: move |_| add(),
                        {crate::i18n::text("Save", &[])}
                    }
                }
            }
            if let Some(n) = note() {
                div { class: "mt-1 text-[var(--text-muted)]", "{n}" }
            }
        }
    }
}

/// Every name a host has launched under stays reserved until a day after its
/// last session, and a key holds only a few: this is where one is let go early.
#[component]
pub(crate) fn ReservedNames(
    rendezvous_url: ReadSignal<String>,
    identity: Identity,
    on_pick: EventHandler<String>,
) -> Element {
    let mut refresh = use_signal(|| 0u32);
    let mut releasing = use_signal(std::collections::HashSet::<String>::new);
    let mut note = use_signal(|| None::<String>);
    let lister = identity.clone();
    let names = use_resource(move || {
        let _ = refresh();
        let url = rendezvous_url().trim().to_string();
        let identity = lister.clone();
        async move {
            if url.is_empty() {
                return Ok(Vec::new());
            }
            crate::rendezvous::list_names(&url, &identity).await
        }
    });
    let listed = match &*names.read_unchecked() {
        Some(Ok(list)) => list.clone(),
        Some(Err(e)) => {
            return rsx! {
                div { class: "text-[10px] text-[var(--text-dim)]", {crate::i18n::text("Couldn't list your names here: {0}", std::slice::from_ref(e))} }
            };
        }
        None => return rsx! {},
    };
    if listed.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { class: "space-y-1",
            label { class: LABEL, {crate::i18n::text("Your names here", &[])} }
            for name in listed {
                {
                    let pending = releasing.read().contains(&name.code);
                    let code = name.code.clone();
                    let freed = name.code.clone();
                    let identity = identity.clone();
                    let status = match name.expires_in_secs {
                        None => crate::i18n::text("live now", &[]),
                        Some(s) if s >= 3600 => crate::i18n::text("free in {0}h", &[(s / 3600).to_string()]),
                        Some(s) => crate::i18n::text("free in {0}m", &[(s / 60).max(1).to_string()]),
                    };
                    rsx! {
                        div {
                            key: "{name.code}",
                            class: "flex items-center gap-2 text-[11px]",
                            style: if pending { "opacity: .5;" } else { "" },
                            button {
                                r#type: "button",
                                class: "font-mono text-[var(--text)] hover:text-[var(--accent-strong)] truncate transition-colors",
                                title: crate::i18n::text("Launch under this name again", &[]),
                                onclick: move |_| on_pick.call(code.clone()),
                                "{name.code}"
                            }
                            span { class: "flex-1 text-[var(--text-dim)] whitespace-nowrap", {crate::i18n::message(&(status).to_string())} }
                            if name.expires_in_secs.is_some() {
                                button {
                                    r#type: "button",
                                    class: "text-[10px] uppercase tracking-wider text-[var(--text-dim)] hover:text-[var(--danger)] transition-colors",
                                    title: crate::i18n::text("Free this name now, for anyone to take", &[]),
                                    disabled: pending,
                                    onclick: move |_| {
                                        let code = freed.clone();
                                        let identity = identity.clone();
                                        releasing.write().insert(code.clone());
                                        note.set(None);
                                        spawn(async move {
                                            let url = rendezvous_url().trim().to_string();
                                            let result = crate::rendezvous::release_name(&url, &identity, &code).await;
                                            // Kept dimmed on success until the refreshed list drops it.
                                            if let Err(e) = result {
                                                note.set(Some(format!("Couldn't release {code}: {e}")));
                                                releasing.write().remove(&code);
                                            }
                                            refresh += 1;
                                        });
                                    },
                                    if pending { {crate::i18n::text("Releasing…", &[])} } else { {crate::i18n::text("Release", &[])} }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(n) = note() {
                div { class: "text-[10px] text-[var(--danger)]", "{n}" }
            }
        }
    }
}

const BLOB_OFF: &str = "off";

fn blob_host(url: &str) -> &str {
    url.strip_prefix("https://").unwrap_or(url)
}

#[component]
pub fn IdentityCard(
    identity: Identity,
    on_rename: EventHandler<String>,
    on_sign_out: EventHandler<()>,
) -> Element {
    let tag = crate::identity::discriminator(&identity.pubkey).to_string();
    let file_path = identity.file_path_display();

    let mut editing = use_signal(|| false);
    let mut draft = use_signal(|| identity.display_name.clone());
    let signature = crate::identity::color_signature(&identity.pubkey, 16);
    let npub = identity.npub();
    let backup_identity = identity.clone();
    let secret_identity = identity.clone();

    rsx! {
        div { class: "rounded-2xl border border-[var(--edge)] bg-[var(--panel2)] p-4 space-y-3",
            div { class: "flex items-center gap-3 text-xs",
                super::profiles::Avatar {
                    pubkey: identity.pubkey.clone(),
                    name: identity.display_name.clone(),
                    size: "w-11 h-11",
                    text: "text-lg",
                }
                div { class: "flex flex-col flex-1 min-w-0",
                    if editing() {
                        input {
                            class: "w-full bg-transparent border border-[var(--border)] rounded px-2 py-0.5 text-sm text-[var(--text)] focus:outline-none focus:border-[var(--accent)] transition-colors",
                            r#type: "text",
                            value: "{draft}",
                            autofocus: true,
                            oninput: move |e| draft.set(crate::protocol::truncate_username(&e.value())),
                            onkeydown: move |e| {
                                let key = e.key().to_string();
                                if key == "Enter" {
                                    let n = draft().trim().to_string();
                                    if !n.is_empty() {
                                        on_rename.call(n);
                                    }
                                    editing.set(false);
                                } else if key == "Escape" {
                                    editing.set(false);
                                }
                            },
                        }
                    } else {
                        span {
                            class: "text-[var(--text)] truncate text-base font-semibold flex items-center gap-1.5",
                            title: "{identity.pubkey}",
                            "{identity.display_name}"
                            span { class: "text-[var(--text-dim)] font-mono text-xs font-normal",
                                "#{tag}"
                            }
                        }
                    }
                    span { class: "text-[var(--text-dim)] text-[11px] font-mono select-all truncate",
                        title: "{identity.pubkey}",
                        "{npub}"
                    }
                }
                if editing() {
                    button {
                        r#type: "button",
                        class: "dxf-cta dxf-btn-sm",
                        onclick: move |_| {
                            let n = draft().trim().to_string();
                            if !n.is_empty() {
                                on_rename.call(n);
                            }
                            editing.set(false);
                        },
                        {crate::i18n::text("save", &[])}
                    }
                } else {
                    button {
                        r#type: "button",
                        class: "text-[10px] text-[var(--text-muted)] hover:text-[var(--accent-strong)] uppercase tracking-wider border border-[var(--edge)] rounded-md px-2.5 py-1 transition-colors",
                        onclick: move |_| {
                            draft.set(identity.display_name.clone());
                            editing.set(true);
                        },
                        title: crate::i18n::text("Rename — your pubkey stays the same", &[]),
                        {crate::i18n::text("edit", &[])}
                    }
                }
                button {
                    r#type: "button",
                    class: "text-[10px] text-[var(--text-muted)] hover:text-[var(--danger)] uppercase tracking-wider border border-[var(--edge)] rounded-md px-2.5 py-1 transition-colors",
                    onclick: move |_| on_sign_out.call(()),
                    title: crate::i18n::text("Sign out. The key stays on this machine — the setup screen lists it again.", &[]),
                    {crate::i18n::text("sign out", &[])}
                }
            }
            div { class: "flex gap-1",
                for c in signature.iter() {
                    div { class: "h-2 flex-1 rounded-full", style: "background-color: {c};" }
                }
            }
            div { class: "text-[11px] text-[var(--text-dim)]",
                {crate::i18n::text("This color signature is derived from your public key. Nobody else has it.", &[])}
            }
            AccountSecret { identity: secret_identity }
            super::google_backup::GoogleBackup { identity: backup_identity }
            BlobServerField {}
            super::dm_images::FileServerField {}
            details { class: "text-[10px] text-[var(--text-dim)]",
                summary { class: "cursor-pointer hover:text-[var(--text-muted)] transition-colors",
                    {crate::i18n::text("Identity file location", &[])}
                }
                code { class: "block mt-1 text-[var(--text-muted)] font-mono break-all select-all",
                    "{file_path}"
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reveal {
    Hidden,
    Confirming,
    Checking,
    Shown,
}

const REVEAL_FOR: std::time::Duration = std::time::Duration::from_secs(60);

/// Either one is the whole account.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Secret {
    Phrase,
    Key,
}

impl Secret {
    fn label(self) -> &'static str {
        match self {
            Secret::Phrase => "Recovery phrase",
            Secret::Key => "Private key",
        }
    }
    fn hint(self) -> &'static str {
        match self {
            Secret::Phrase => "Twelve words that restore this identity on any device.",
            Secret::Key => {
                "Imported from a private key, so there is no recovery phrase. This key restores the identity on any device."
            }
        }
    }
    fn warning(self) -> &'static str {
        match self {
            Secret::Phrase => {
                "Anyone who sees these words owns this identity, and any wallet that shares the phrase. Make sure nobody is looking or recording."
            }
            Secret::Key => {
                "Anyone who sees this key owns this identity. Make sure nobody is looking or recording."
            }
        }
    }
    fn show(self) -> &'static str {
        match self {
            Secret::Phrase => "Show the phrase",
            Secret::Key => "Show the key",
        }
    }
    /// What the system prompt says the app is trying to do.
    fn reason(self) -> &'static str {
        match self {
            Secret::Phrase => "show your recovery phrase",
            Secret::Key => "show your private key",
        }
    }
}

#[component]
fn AccountSecret(identity: Identity) -> Element {
    match crate::account_card::recovery_phrase(&identity) {
        Some(phrase) => rsx! { RevealSecret { kind: Secret::Phrase, value: phrase } },
        None => rsx! { RevealSecret { kind: Secret::Key, value: identity.export_nsec() } },
    }
}

/// Two clicks and the computer's own login check, and it closes itself: the
/// card it sits in stays open as long as the window does.
#[component]
fn RevealSecret(kind: Secret, value: String) -> Element {
    let mut reveal = use_signal(|| Reveal::Hidden);
    let mut generation = use_signal(|| 0u32);
    let mut refused = use_signal(|| false);

    let mut show = move || {
        let current = generation() + 1;
        generation.set(current);
        reveal.set(Reveal::Shown);
        spawn(async move {
            tokio::time::sleep(REVEAL_FOR).await;
            if generation() == current {
                reveal.set(Reveal::Hidden);
            }
        });
    };
    // A system with no check of its own falls back to the two clicks alone.
    let check = move |_| {
        refused.set(false);
        reveal.set(Reveal::Checking);
        spawn(async move {
            let reason = crate::i18n::text(kind.reason(), &[]);
            let owner = crate::owner_check::confirm(&reason).await;
            // Cancelled while the system prompt was open.
            if reveal() != Reveal::Checking {
                return;
            }
            if owner == crate::owner_check::Owner::Refused {
                refused.set(true);
                reveal.set(Reveal::Confirming);
            } else {
                show();
            }
        });
    };

    rsx! {
        div { class: "space-y-1.5",
            div { class: "flex items-center gap-2",
                span { class: "text-[10px] uppercase tracking-wider text-[var(--text-dim)]",
                    {crate::i18n::text(kind.label(), &[])}
                }
                span { class: "flex-1" }
                match reveal() {
                    Reveal::Hidden => rsx! {
                        button {
                            r#type: "button",
                            class: "text-[10px] text-[var(--accent-strong)] hover:text-[var(--accent-strong)] uppercase tracking-wider",
                            onclick: move |_| {
                                refused.set(false);
                                reveal.set(Reveal::Confirming);
                            },
                            {crate::i18n::text("Reveal", &[])}
                        }
                    },
                    Reveal::Confirming | Reveal::Checking => rsx! {
                        button {
                            r#type: "button",
                            class: "text-[10px] text-[var(--text-muted)] hover:text-[var(--text)] uppercase tracking-wider",
                            onclick: move |_| reveal.set(Reveal::Hidden),
                            {crate::i18n::text("Cancel", &[])}
                        }
                    },
                    Reveal::Shown => rsx! {
                        button {
                            r#type: "button",
                            class: "text-[10px] text-[var(--accent-strong)] hover:text-[var(--accent-strong)] uppercase tracking-wider",
                            onclick: move |_| {
                                generation.set(generation() + 1);
                                reveal.set(Reveal::Hidden);
                            },
                            {crate::i18n::text("Hide", &[])}
                        }
                    },
                }
            }
            match reveal() {
                Reveal::Hidden => rsx! {
                    div { class: "text-[10px] text-[var(--text-dim)]",
                        {crate::i18n::text(kind.hint(), &[])}
                    }
                },
                Reveal::Confirming | Reveal::Checking => rsx! {
                    p { class: "text-[10px] text-[var(--warn)]",
                        {crate::i18n::text(kind.warning(), &[])}
                    }
                    if refused() {
                        p { class: "text-[10px] text-[var(--danger)]",
                            {crate::i18n::text("Not confirmed, so it stays hidden.", &[])}
                        }
                    }
                    button {
                        r#type: "button",
                        class: "w-full text-[10px] text-[var(--warn)] hover:text-[var(--text)] uppercase tracking-wider border border-[var(--warn)] rounded-md px-2.5 py-1 transition-colors disabled:opacity-50",
                        disabled: reveal() == Reveal::Checking,
                        onclick: check,
                        if reveal() == Reveal::Checking {
                            {crate::i18n::text("Waiting for your computer to confirm it's you…", &[])}
                        } else {
                            {crate::i18n::text(kind.show(), &[])}
                        }
                    }
                },
                Reveal::Shown => rsx! {
                    div { class: "text-sm font-mono text-[var(--text)] border border-[var(--edge)] rounded-xl p-3 leading-relaxed select-all break-all",
                        style: "background: var(--bg2);",
                        "{value}"
                    }
                    div { class: "text-[10px] text-[var(--text-dim)]",
                        {crate::i18n::text("Hides by itself after a minute.", &[])}
                    }
                },
            }
        }
    }
}
