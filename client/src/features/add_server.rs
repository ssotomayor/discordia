//! Add a server: one dialog for the three ways in. A code, a name or an
//! address (`Code`), the public list and its globe (`Browse`), and hosting one
//! (`Host`). The Find a server page opens the same views.

use dioxus::prelude::*;

use crate::directory::{HOST_STALE_AFTER_SECS, discover, freshness};
use crate::features::globe::{Globe, GlobePin, describe};
use crate::features::icons;
use crate::identity::Identity;
use crate::known_servers::KnownServer;
use crate::protocol::rendezvous::{DiscoverEntry, GeoPoint};
use crate::server_lookup::{self, Answer, Match, Outcome, Typed};
use crate::settings::compose_rendezvous;
use crate::state::SessionMode;

const DIALOG_ID: &str = "dxf-add-server";
const CODE_INPUT_ID: &str = "dxf-add-code";
/// Long enough not to ask a rendezvous on every keystroke.
const LOOKUP_PAUSE: std::time::Duration = std::time::Duration::from_millis(350);
const OPS_GUIDE: &str =
    "https://github.com/ssotomayor/discordia/blob/master/docs/OPS.md#setting-up-a-box";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AddView {
    Code,
    Browse,
    Host,
}

/// Whether the dialog is open and on which view. Provided by both shells.
#[derive(Clone, Copy)]
pub struct AddServer {
    view: Signal<Option<AddView>>,
    /// Browse opens with its rendezvous list unfolded when a lookup found nothing.
    rendezvous_open: Signal<bool>,
    rendezvous: Memo<Vec<String>>,
    /// Nothing is asked of a rendezvous until a view that lists shows.
    wanted: Signal<bool>,
    refresh: Signal<u32>,
    listings: Memo<Option<Listings>>,
}

impl AddServer {
    pub fn open(mut self, view: AddView) {
        self.want();
        if self.view.peek().is_none() {
            super::focus::remember_opener();
        }
        self.rendezvous_open.set(false);
        self.view.set(Some(view));
    }

    pub fn close(mut self) {
        if self.view.peek().is_some() {
            self.view.set(None);
            super::focus::restore_opener();
        }
    }

    pub fn is_open(&self) -> bool {
        self.view.read().is_some()
    }

    fn show(mut self, view: AddView) {
        self.view.set(Some(view));
    }

    pub fn want(mut self) {
        if !*self.wanted.peek() {
            self.wanted.set(true);
        }
    }

    fn listed(&self) -> Vec<(String, DiscoverEntry)> {
        self.listings
            .read()
            .as_ref()
            .map(listed)
            .unwrap_or_default()
    }

    /// How many public servers the rendezvous list holds; `None` while asking.
    pub fn listed_count(&self) -> Option<usize> {
        self.listings.read().as_ref().map(|l| listed(l).len())
    }
}

pub fn use_add_server() -> AddServer {
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let view = use_signal(|| None);
    let rendezvous_open = use_signal(|| false);
    let rendezvous = use_memo(move || settings.read().rendezvous_servers.clone());
    let wanted = use_signal(|| false);
    let refresh = use_signal(|| 0u32);
    let answers = use_resource(move || {
        let _ = refresh();
        let want = wanted();
        let all = rendezvous();
        async move {
            if want {
                Some(fetch_listings(all).await)
            } else {
                None
            }
        }
    });
    let listings = use_memo(move || answers.read().clone().flatten());
    use_context_provider(|| AddServer {
        view,
        rendezvous_open,
        rendezvous,
        wanted,
        refresh,
        listings,
    })
}

type Listings = Vec<(String, Result<Vec<DiscoverEntry>, String>)>;

async fn fetch_listings(rendezvous: Vec<String>) -> Listings {
    let asks = rendezvous
        .iter()
        .map(|r| async move { (r.clone(), discover(r).await) });
    futures_util::future::join_all(asks).await
}

fn listed(listings: &Listings) -> Vec<(String, DiscoverEntry)> {
    listings
        .iter()
        .filter_map(|(r, answer)| answer.as_ref().ok().map(|entries| (r, entries)))
        .flat_map(|(r, entries)| entries.iter().map(move |e| (r.clone(), e.clone())))
        .collect()
}

fn initials(name: &str) -> String {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

fn route_meta(entry: &DiscoverEntry) -> String {
    let route = if crate::directory::direct(entry) {
        crate::i18n::text("Direct", &[])
    } else {
        crate::i18n::text("Relayed", &[])
    };
    let (fresh, _) = freshness(entry.idle_secs);
    let mut meta = format!("{route} · {}", crate::i18n::message(&fresh));
    if let Some(p) = entry.location {
        meta.push_str(" · ");
        meta.push_str(&describe(p));
    }
    meta
}

/// The dialog, mounted by the shell; draws nothing while closed.
#[component]
pub fn AddServerDialog(
    identity: Identity,
    known: ReadSignal<Vec<KnownServer>>,
    on_add: EventHandler<SessionMode>,
    on_go: EventHandler<SessionMode>,
) -> Element {
    let add = use_context::<AddServer>();
    if !add.is_open() {
        return rsx! {};
    }
    rsx! { DialogBody { identity, known, on_add, on_go } }
}

#[component]
fn DialogBody(
    identity: Identity,
    known: ReadSignal<Vec<KnownServer>>,
    on_add: EventHandler<SessionMode>,
    on_go: EventHandler<SessionMode>,
) -> Element {
    let add = use_context::<AddServer>();
    let known_keys = use_memo(move || {
        known
            .read()
            .iter()
            .map(KnownServer::key)
            .collect::<Vec<_>>()
    });
    let view = (add.view)().unwrap_or(AddView::Code);
    let width = match view {
        AddView::Code => "560px",
        AddView::Browse => "1000px",
        AddView::Host => "680px",
    };
    let go = move |mode: SessionMode| {
        add.close();
        on_go.call(mode);
    };
    let labelled = match view {
        AddView::Code => "dxf-add-title-code",
        AddView::Browse => "dxf-add-title-browse",
        AddView::Host => "dxf-add-title-host",
    };

    rsx! {
        div {
            class: "dxf-dialog-backdrop dxf-backdrop-in",
            onclick: move |_| add.close(),
            section {
                id: DIALOG_ID,
                class: "dxf-dialog dxf-modal-in",
                "data-dxf-steady": "{labelled}",
                style: "--dialog-w: {width};",
                role: "dialog",
                aria_modal: "true",
                aria_labelledby: labelled,
                onclick: move |e| e.stop_propagation(),
                onkeydown: move |e| {
                    if super::focus::trap(&e, DIALOG_ID) {
                        add.close();
                    }
                },
                match view {
                    AddView::Code => rsx! {
                        CodeView { on_add: move |mode| { add.close(); on_add.call(mode); }, on_go: go }
                    },
                    AddView::Browse => rsx! {
                        BrowseView { known_keys, on_go: go }
                    },
                    AddView::Host => rsx! {
                        HostView { identity: identity.clone(), on_go: go }
                    },
                }
            }
        }
    }
}

#[derive(Clone, PartialEq)]
enum Look {
    Idle,
    Looking(String),
    Address(String),
    Done { code: String, outcome: Outcome },
}

#[component]
fn DialogHead(
    #[props(into)] id: String,
    #[props(into)] title: String,
    #[props(into)] sub: String,
    #[props(default)] on_back: Option<EventHandler<()>>,
    #[props(default = VNode::empty())] tools: Element,
) -> Element {
    let add = use_context::<AddServer>();
    rsx! {
        header { class: "dxf-dialog-head",
            if let Some(back) = on_back {
                button {
                    r#type: "button",
                    class: "dxf-icon-btn",
                    aria_label: crate::i18n::text("Back", &[]),
                    onclick: move |_| back.call(()),
                    span { class: "dxf-ico", dangerous_inner_html: icons::ARROW_LEFT }
                }
            }
            div { class: "dxf-dialog-head-text",
                h2 { id: "{id}", class: "dxf-dialog-title", "{title}" }
                p { class: "dxf-dialog-sub", "{sub}" }
            }
            div { class: "dxf-dialog-tools",
                {tools}
                button {
                    r#type: "button",
                    class: "dxf-icon-btn",
                    aria_label: crate::i18n::text("Close", &[]),
                    onclick: move |_| add.close(),
                    span { class: "dxf-ico", dangerous_inner_html: icons::CLOSE }
                }
            }
        }
    }
}

/// The dialog's first view (1b): the code field, then the other two ways in.
#[component]
fn CodeView(on_add: EventHandler<SessionMode>, on_go: EventHandler<SessionMode>) -> Element {
    let add = use_context::<AddServer>();
    let listed_now = add.listed_count().unwrap_or(0);
    rsx! {
        DialogHead {
            id: "dxf-add-title-code",
            title: crate::i18n::text("Add a server", &[]),
            sub: crate::i18n::text("It's added to your rail, under the servers you already have.", &[]),
        }
        div { class: "dxf-dialog-body",
            CodeLookup { on_add, on_go, hint: crate::i18n::text("A quic:// address works here too.", &[]) }
            div { class: "dxf-or", {crate::i18n::text("or", &[])} }
            RouteRows { listed_now }
        }
    }
}

#[component]
fn RouteRows(listed_now: usize) -> Element {
    let add = use_context::<AddServer>();
    rsx! {
        button {
            r#type: "button",
            class: "dxf-route",
            onclick: move |_| add.show(AddView::Browse),
            span { class: "dxf-route-icon", dangerous_inner_html: icons::GLOBE }
            span { class: "dxf-grow",
                span { class: "dxf-route-title", {crate::i18n::text("Browse public servers", &[])} }
                span { class: "dxf-route-sub", {crate::i18n::text("{0} listed right now · list and globe", &[listed_now.to_string()])} }
            }
            span { class: "dxf-route-end dxf-ico", dangerous_inner_html: icons::CHEVRON_RIGHT }
        }
        button {
            r#type: "button",
            class: "dxf-route",
            onclick: move |_| add.show(AddView::Host),
            span { class: "dxf-route-icon", dangerous_inner_html: icons::SERVER }
            span { class: "dxf-grow",
                span { class: "dxf-route-title", {crate::i18n::text("Host your own", &[])} }
                span { class: "dxf-route-sub", {crate::i18n::text("On this computer, or an always-on machine", &[])} }
            }
            span { class: "dxf-route-end dxf-ico", dangerous_inner_html: icons::CHEVRON_RIGHT }
        }
    }
}

/// The code field: looked up as it is typed, so Enter acts on what was found.
/// The Find a server page shows the same one.
#[component]
pub fn CodeLookup(
    on_add: EventHandler<SessionMode>,
    on_go: EventHandler<SessionMode>,
    #[props(into)] hint: String,
) -> Element {
    let add = use_context::<AddServer>();
    use_hook(move || add.want());
    let rendezvous = add.rendezvous;
    let mut draft = use_signal(String::new);
    let mut look = use_signal(|| Look::Idle);
    let mut selected = use_signal(|| 0usize);
    let mut generation = use_signal(|| 0u64);
    // Enter while the answer is still coming acts on it when it lands.
    let mut go_when_found = use_signal(|| false);

    let matches = match look() {
        Look::Done {
            outcome: Outcome::Found { matches, .. },
            ..
        } => matches,
        _ => Vec::new(),
    };
    let chosen = matches
        .get(selected().min(matches.len().saturating_sub(1)))
        .cloned();
    let mut ask = move |typed: String, pause: bool| {
        generation += 1;
        let asked = generation();
        selected.set(0);
        let code = match server_lookup::classify(&typed) {
            Typed::Empty => {
                look.set(Look::Idle);
                return;
            }
            Typed::Address(address) => {
                look.set(Look::Address(address));
                return;
            }
            Typed::Code(code) => code,
        };
        look.set(Look::Looking(typed.trim().to_string()));
        let all = rendezvous();
        spawn(async move {
            if pause {
                tokio::time::sleep(LOOKUP_PAUSE).await;
                if generation() != asked {
                    return;
                }
            }
            let asks = all.iter().map(|r| {
                let code = code.clone();
                async move { (r.clone(), crate::net::lookup_code(r, &code).await) }
            });
            let answers: Vec<(String, Answer)> = futures_util::future::join_all(asks).await;
            if generation() != asked {
                return;
            }
            let outcome = server_lookup::outcome(&code, &typed, &answers, &add.listed());
            if *go_when_found.peek() {
                go_when_found.set(false);
                if let Outcome::Found { matches, .. } = &outcome
                    && let Some(first) = matches.first()
                {
                    on_go.call(first.mode());
                    return;
                }
            }
            look.set(Look::Done { code, outcome });
        });
    };
    let mut submit = move || match look() {
        Look::Address(address) => on_go.call(crate::session_effects::remote_mode(&address)),
        Look::Done {
            outcome: Outcome::Found { matches, .. },
            ..
        } => {
            if let Some(m) = matches.get(selected()) {
                on_go.call(m.mode());
            }
        }
        Look::Looking(_) => go_when_found.set(true),
        Look::Idle | Look::Done { .. } => {}
    };
    let can_go = matches!(look(), Look::Address(_) | Look::Looking(_)) || chosen.is_some();
    let active = chosen
        .as_ref()
        .map(|_| format!("dxf-match-{}", selected()))
        .unwrap_or_default();

    let listed = add.listed();
    rsx! {
        div {
            label { class: "dxf-label dxf-field-label", r#for: CODE_INPUT_ID, {crate::i18n::text("Join with a code", &[])} }
            div { class: "dxf-codefield",
                span { class: "dxf-ico", dangerous_inner_html: icons::KEY }
                input {
                    id: CODE_INPUT_ID,
                    r#type: "text",
                    role: "combobox",
                    aria_expanded: (!matches.is_empty()).to_string(),
                    aria_controls: "dxf-add-matches",
                    aria_activedescendant: "{active}",
                    autocomplete: "off",
                    spellcheck: "false",
                    placeholder: crate::i18n::text("purple-fox-42, a server name, or quic://…", &[]),
                    value: "{draft}",
                    onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                    oninput: move |e| {
                        go_when_found.set(false);
                        draft.set(e.value());
                        ask(e.value(), true);
                    },
                    onkeydown: move |e| match e.key() {
                        Key::ArrowDown | Key::ArrowUp => {
                            e.prevent_default();
                            let len = matches.len();
                            selected.set(server_lookup::step(selected(), len, e.key() == Key::ArrowDown));
                        }
                        Key::Enter => {
                            e.prevent_default();
                            if matches!(look(), Look::Idle) && !draft().trim().is_empty() {
                                go_when_found.set(true);
                                ask(draft(), false);
                            } else {
                                submit();
                            }
                        }
                        _ => {}
                    },
                }
                button {
                    r#type: "button",
                    class: "dxf-go",
                    disabled: !can_go,
                    aria_label: crate::i18n::text("Add and connect", &[]),
                    onclick: move |_| submit(),
                    span { class: "dxf-ico", dangerous_inner_html: icons::ARROW_RIGHT }
                }
            }
            p { class: "dxf-hint", "{hint}" }

            div { aria_live: "polite",
                match look() {
                    Look::Idle => rsx! {},
                    Look::Looking(typed) => rsx! {
                        div { class: "dxf-status", {crate::i18n::text("Looking up {0}…", &[typed])} }
                    },
                    Look::Address(address) => rsx! {
                        div { class: "dxf-status",
                            span { class: "dxf-grow", {crate::i18n::text("A direct address", &[])} }
                            span { class: "dxf-kbd", "Enter" }
                            span { {crate::i18n::text("connect", &[])} }
                        }
                        div { class: "dxf-match", aria_selected: "true",
                            span { class: "dxf-tile", span { class: "dxf-ico", dangerous_inner_html: icons::GLOBE } }
                            span { class: "dxf-grow",
                                span { class: "dxf-match-name dxf-mono", "{address}" }
                            }
                            button {
                                r#type: "button",
                                class: "dxf-btn-quiet dxf-btn-sm",
                                title: crate::i18n::text("Put it on your rail without connecting", &[]),
                                onclick: move |_| on_add.call(crate::session_effects::remote_mode(&address)),
                                {crate::i18n::text("Add only", &[])}
                            }
                        }
                    },
                    Look::Done { code, outcome } => match outcome {
                        Outcome::Found { on, of, matches } => rsx! {
                            div { class: "dxf-status",
                                span { class: "dxf-grow",
                                    if on > 0 {
                                        {crate::i18n::text("Found on {0} of {1} rendezvous servers", &[on.to_string(), of.to_string()])}
                                    } else {
                                        {crate::i18n::text("Similar names on your rendezvous servers", &[])}
                                    }
                                }
                                span { class: "dxf-kbd", "Enter" }
                                span { {crate::i18n::text("add & connect", &[])} }
                            }
                            div { id: "dxf-add-matches", role: "listbox", aria_label: crate::i18n::text("Servers found", &[]),
                                for (i, m) in matches.into_iter().enumerate() {
                                    MatchRow {
                                        key: "{m.key()}",
                                        index: i,
                                        selected: i == selected(),
                                        public: listed.iter().any(|(r, e)| *r == m.rendezvous && e.shortcode == m.entry.shortcode),
                                        found: m,
                                        on_select: move |i| selected.set(i),
                                        on_add,
                                        on_go,
                                    }
                                }
                            }
                        },
                        Outcome::NoMatch { .. } => rsx! {
                            div { class: "dxf-status dxf-warn",
                                span { {crate::i18n::text("Nothing on your rendezvous servers matches {0}", &[code])} }
                                RendezvousLink {}
                            }
                        },
                        Outcome::Unreachable { .. } => rsx! {
                            div { class: "dxf-status dxf-warn",
                                span { {crate::i18n::text("None of your rendezvous servers answered.", &[])} }
                                RendezvousLink {}
                            }
                        },
                    },
                }
            }
        }
    }
}

#[component]
fn RendezvousLink() -> Element {
    let mut add = use_context::<AddServer>();
    rsx! {
        button {
            r#type: "button",
            class: "dxf-link",
            onclick: move |_| {
                add.open(AddView::Browse);
                add.rendezvous_open.set(true);
            },
            {crate::i18n::text("Browse › Rendezvous servers", &[])}
        }
    }
}

#[component]
fn MatchRow(
    found: Match,
    index: usize,
    selected: bool,
    public: bool,
    on_select: EventHandler<usize>,
    on_add: EventHandler<SessionMode>,
    on_go: EventHandler<SessionMode>,
) -> Element {
    let name = found.name().to_string();
    let mode = found.mode();
    let add_mode = mode.clone();
    let via = crate::settings::rendezvous_label(&found.rendezvous);
    rsx! {
        div {
            id: "dxf-match-{index}",
            class: "dxf-match",
            role: "option",
            aria_selected: selected.to_string(),
            onclick: move |_| on_select.call(index),
            ondoubleclick: move |_| on_go.call(mode.clone()),
            span { class: "dxf-tile", "{initials(&name)}" }
            span { class: "dxf-grow",
                span { class: "dxf-match-name", "{name}" }
                span { class: "dxf-meta", title: crate::i18n::text("Listed by {0}", std::slice::from_ref(&via)), "{route_meta(&found.entry)} · {via}" }
            }
            if public {
                span { class: "dxf-tag", {crate::i18n::text("Public", &[])} }
            }
            if selected {
                button {
                    r#type: "button",
                    class: "dxf-btn-quiet dxf-btn-sm",
                    title: crate::i18n::text("Put it on your rail without connecting", &[]),
                    onclick: move |e| {
                        e.stop_propagation();
                        on_add.call(add_mode.clone());
                    },
                    {crate::i18n::text("Add only", &[])}
                }
            }
        }
    }
}

/// The public list beside its globe (1c). The rendezvous servers it is gathered from fold open under it.
#[component]
fn BrowseView(known_keys: Memo<Vec<String>>, on_go: EventHandler<SessionMode>) -> Element {
    let add = use_context::<AddServer>();
    let (rendezvous, listings, mut refresh) = (add.rendezvous, add.listings, add.refresh);
    let mut filter = use_signal(String::new);
    let mut picked = use_signal(|| None::<String>);
    let all = listings().as_ref().map(listed).unwrap_or_default();
    let shown: Vec<(String, DiscoverEntry)> = server_lookup::filtered(&all, &filter())
        .into_iter()
        .cloned()
        .collect();
    let key_of = |r: &str, e: &DiscoverEntry| format!("{r} {}", e.shortcode);
    let chosen = picked().and_then(|k| all.iter().find(|(r, e)| key_of(r, e) == k).cloned());
    let pins: Vec<GlobePin> = shown
        .iter()
        .filter_map(|(r, e)| {
            let p = e.location?;
            Some(GlobePin {
                code: key_of(r, e),
                label: format!(
                    "{} · {}",
                    e.name.as_ref().unwrap_or(&e.shortcode),
                    crate::settings::rendezvous_label(r)
                ),
                lat: p.lat,
                lon: p.lon,
                fresh: e.idle_secs < HOST_STALE_AFTER_SECS,
            })
        })
        .collect();
    let reachable = listings()
        .as_ref()
        .map(|l| l.iter().filter(|(_, a)| a.is_ok()).count());
    let status: Vec<(String, Option<Result<usize, String>>)> = rendezvous()
        .into_iter()
        .map(|r| {
            let answer = listings().as_ref().and_then(|l| {
                l.iter()
                    .find(|(u, _)| *u == r)
                    .map(|(_, a)| a.as_ref().map(Vec::len).map_err(Clone::clone))
            });
            (r, answer)
        })
        .collect();
    let total = rendezvous().len();
    let go_mode = chosen.as_ref().map(|(r, e)| SessionMode::ByCode {
        rendezvous_url: r.clone(),
        code: e.shortcode.clone(),
    });
    let loading = listings().is_none();
    let chosen_added = go_mode
        .as_ref()
        .is_some_and(|m| known_keys().contains(&crate::known_servers::server_key(m)));

    rsx! {
        DialogHead {
            id: "dxf-add-title-browse",
            title: crate::i18n::text("Public servers", &[]),
            sub: if loading {
                crate::i18n::text("Asking your rendezvous servers…", &[])
            } else {
                crate::i18n::text("{0} listed, gathered from your {1} rendezvous servers", &[all.len().to_string(), total.to_string()])
            },
            on_back: move |_| add.show(AddView::Code),
            tools: rsx! {
                label { class: "dxf-filter",
                    span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::SEARCH }
                    input {
                        r#type: "search",
                        aria_label: crate::i18n::text("Filter servers", &[]),
                        placeholder: crate::i18n::text("Filter servers", &[]),
                        value: "{filter}",
                        oninput: move |e| filter.set(e.value()),
                    }
                }
                button {
                    r#type: "button",
                    class: "dxf-icon-btn",
                    aria_label: crate::i18n::text("Refresh", &[]),
                    onclick: move |_| refresh += 1,
                    span { class: "dxf-ico", dangerous_inner_html: icons::REFRESH }
                }
            },
        }
        div { class: "dxf-dialog-body",
            div { class: "dxf-browse",
                div { class: "dxf-browse-list",
                    if loading {
                        div { class: "dxf-status", {crate::i18n::text("Loading…", &[])} }
                    } else if all.is_empty() && reachable == Some(0) && total > 0 {
                        div { class: "dxf-note",
                            {crate::i18n::text("Couldn't reach any server directory. A code from a friend still works, or host your own.", &[])}
                        }
                    } else if all.is_empty() {
                        div { class: "dxf-note",
                            {crate::i18n::text("Nothing listed yet. A code from a friend works without one, or host your own.", &[])}
                        }
                    } else if shown.is_empty() {
                        div { class: "dxf-note", {crate::i18n::text("No listed server matches the filter.", &[])} }
                    }
                    div { role: "listbox", aria_label: crate::i18n::text("Public servers", &[]),
                        for (r, entry) in shown.iter().cloned() {
                            {
                                let key = key_of(&r, &entry);
                                let mode = SessionMode::ByCode { rendezvous_url: r.clone(), code: entry.shortcode.clone() };
                                let added = known_keys().contains(&crate::known_servers::server_key(&mode));
                                let is_selected = picked().as_deref() == Some(key.as_str());
                                let pick_key = key.clone();
                                let enter_key = key.clone();
                                let enter_mode = mode.clone();
                                let reserved = entry.name.is_some();
                                let via = crate::settings::rendezvous_label(&r);
                                let name = entry.name.clone().unwrap_or_else(|| entry.shortcode.clone());
                                rsx! {
                                    button {
                                        key: "{key}",
                                        id: "dxf-host-{key}",
                                        r#type: "button",
                                        class: "dxf-match",
                                        role: "option",
                                        aria_selected: is_selected.to_string(),
                                        onclick: move |_| picked.set(Some(pick_key.clone())),
                                        ondoubleclick: move |_| on_go.call(mode.clone()),
                                        // Enter on the selected row goes there, as the footer button does.
                                        onkeydown: move |e| {
                                            if e.key() == Key::Enter && picked.peek().as_deref() == Some(enter_key.as_str()) {
                                                e.prevent_default();
                                                on_go.call(enter_mode.clone());
                                            }
                                        },
                                        span { class: "dxf-tile", "{initials(&name)}" }
                                        span { class: "dxf-grow",
                                            span { class: "flex items-center gap-1.5 min-w-0",
                                                span { class: "dxf-match-name", "{name}" }
                                                if reserved {
                                                    span {
                                                        class: "dxf-ico dxf-ico-sm",
                                                        style: "color: var(--text-dim);",
                                                        role: "img",
                                                        title: crate::i18n::text("A reserved name, proved with the host's key", &[]),
                                                        aria_label: crate::i18n::text("A reserved name, proved with the host's key", &[]),
                                                        dangerous_inner_html: icons::KEY,
                                                    }
                                                }
                                            }
                                            if let Some(d) = entry.description.clone() {
                                                span { class: "dxf-match-desc", "{d}" }
                                            }
                                            span { class: "dxf-meta", title: crate::i18n::text("Listed by {0}", std::slice::from_ref(&r)), "{route_meta(&entry)} · {via}" }
                                        }
                                        if added {
                                            span { class: "dxf-tag dxf-tag-accent", {crate::i18n::text("added", &[])} }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    RendezvousServers { status, reachable, total, on_change: move |_| refresh += 1 }
                }
                div { class: "dxf-browse-globe",
                    Globe {
                        pins,
                        selected: picked(),
                        pick: false,
                        place: None::<GeoPoint>,
                        height: 320,
                        on_pick: move |key: String| {
                            let id = serde_json::to_string(&format!("dxf-host-{key}")).unwrap_or_default();
                            picked.set(Some(key));
                            document::eval(&format!("document.getElementById({id})?.scrollIntoView({{block:'nearest'}});"));
                        },
                        on_place: move |_| {},
                    }
                    div { class: "dxf-browse-caption",
                        if let Some((_, e)) = chosen.as_ref() {
                            strong { "{e.name.clone().unwrap_or_else(|| e.shortcode.clone())}" }
                            br {}
                        }
                        {crate::i18n::text("Drag to spin · click a pin to select", &[])}
                    }
                }
            }
        }
        footer { class: "dxf-dialog-foot",
            span { class: "dxf-grow dxf-small",
                match chosen.as_ref() {
                    Some((_, e)) => rsx! {
                        {crate::i18n::text("Selected:", &[])}
                        " "
                        strong { class: "text-[var(--text)]", "{e.name.clone().unwrap_or_else(|| e.shortcode.clone())}" }
                    },
                    None => rsx! { {crate::i18n::text("Pick a server from the list or the globe.", &[])} },
                }
            }
            button { r#type: "button", class: "dxf-btn-quiet", onclick: move |_| add.close(), {crate::i18n::text("Cancel", &[])} }
            button {
                r#type: "button",
                class: "dxf-cta",
                disabled: go_mode.is_none(),
                onclick: move |_| {
                    if let Some(mode) = go_mode.clone() {
                        on_go.call(mode);
                    }
                },
                if chosen_added {
                    {crate::i18n::text("Open", &[])}
                } else {
                    {crate::i18n::text("Add & connect", &[])}
                }
                span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::ARROW_RIGHT }
            }
        }
    }
}

/// Where the public list comes from, folded by default: status per host, remove, and add one.
#[component]
fn RendezvousServers(
    status: Vec<(String, Option<Result<usize, String>>)>,
    reachable: Option<usize>,
    total: usize,
    on_change: EventHandler<()>,
) -> Element {
    let add = use_context::<AddServer>();
    let mut open = add.rendezvous_open;
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let mut host = use_signal(String::new);
    let mut port = use_signal(|| crate::settings::RENDEZVOUS_PORT.to_string());
    let mut secure = use_signal(|| false);
    let servers: Vec<String> = status.iter().map(|(u, _)| u.clone()).collect();
    let removable = servers.len() > 1;
    let candidate = compose_rendezvous(&host(), secure(), &port());
    let known = candidate.as_ref().is_some_and(|url| servers.contains(url));
    let addable = candidate.clone().filter(|_| !known);
    let mut store = move |next: crate::settings::ClientSettings| {
        settings.set(next.clone());
        crate::settings::save(&next);
        on_change.call(());
    };
    let mut commit = move || {
        let Some(url) = compose_rendezvous(&host(), secure(), &port()) else {
            return;
        };
        let mut next = settings.read().clone();
        if next.add_rendezvous(&url).is_some() {
            store(next);
            host.set(String::new());
            port.set(crate::settings::RENDEZVOUS_PORT.to_string());
            secure.set(false);
        }
    };
    let count = match reachable {
        Some(n) => format!("{n}/{total}"),
        None => format!("…/{total}"),
    };

    rsx! {
        div { class: "dxf-disclose",
            button {
                r#type: "button",
                class: "w-full flex items-center gap-2.5 px-3.5 py-3 text-left",
                aria_expanded: open().to_string(),
                aria_controls: "dxf-rdv-body",
                onclick: move |_| open.toggle(),
                span { class: "dxf-ico", style: "color: var(--accent);", dangerous_inner_html: icons::HUB }
                span { class: "dxf-grow",
                    span { class: "dxf-route-title", {crate::i18n::text("Rendezvous servers", &[])} }
                    span { class: "dxf-route-sub", {crate::i18n::text("{0} reachable", &[count])} }
                }
                span { class: "dxf-ico dxf-disclose-chev", dangerous_inner_html: if open() { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN } }
            }
            if open() {
                div { id: "dxf-rdv-body", class: "dxf-disclose-body",
                    p { class: "dxf-small", {crate::i18n::text("Where this list comes from. Codes are looked up on all of them.", &[])} }
                    for (url, answer) in status.iter().cloned() {
                        {
                            let forget = url.clone();
                            rsx! {
                                div { key: "{url}", class: "dxf-rdv-row",
                                    span { class: "dxf-grow",
                                        span { class: "dxf-match-name dxf-mono", title: "{url}", {crate::settings::rendezvous_label(&url)} }
                                        match answer {
                                            None => rsx! { span { class: "dxf-meta", {crate::i18n::text("Checking…", &[])} } },
                                            Some(Ok(n)) => rsx! { span { class: "dxf-meta", {crate::i18n::text("{0} listed", &[n.to_string()])} } },
                                            Some(Err(e)) => rsx! { span { class: "dxf-meta", style: "color: var(--danger);", title: "{e}", {crate::i18n::text("unreachable", &[])} } },
                                        }
                                    }
                                    // The last one stays: without a rendezvous there is no list and no code.
                                    if removable {
                                        button {
                                            r#type: "button",
                                            class: "dxf-icon-btn dxf-icon-btn-sm dxf-icon-btn-quiet",
                                            aria_label: crate::i18n::text("Forget {0}", &[crate::settings::rendezvous_label(&url)]),
                                            title: crate::i18n::text("Forget this rendezvous", &[]),
                                            onclick: move |_| {
                                                let mut next = settings.read().clone();
                                                next.remove_rendezvous(&forget);
                                                store(next);
                                            },
                                            span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::CLOSE }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "flex gap-2 items-end flex-wrap",
                        label { class: "flex-1 min-w-[10rem]",
                            span { class: "dxf-label dxf-field-label", {crate::i18n::text("Add a rendezvous server", &[])} }
                            input {
                                class: "dxf-input dxf-mono",
                                r#type: "text",
                                placeholder: crate::i18n::text("rendezvous.example.com or quic://…", &[]),
                                value: "{host}",
                                oninput: move |e| host.set(e.value()),
                                // A pasted full address fills the other fields, once typing is done.
                                onchange: move |e| {
                                    if let Some(parts) = crate::settings::split_rendezvous(&e.value()) {
                                        if let Some(s) = parts.secure { secure.set(s); }
                                        if let Some(p) = parts.port { port.set(p.to_string()); }
                                        host.set(parts.host);
                                    }
                                },
                                onkeydown: move |e| {
                                    if e.key() == Key::Enter {
                                        e.prevent_default();
                                        commit();
                                    }
                                },
                            }
                        }
                        label { class: "shrink-0",
                            span { class: "dxf-label dxf-field-label", {crate::i18n::text("Port", &[])} }
                            input {
                                class: "dxf-input dxf-mono",
                                style: "width: 6.5em;",
                                r#type: "text",
                                inputmode: "numeric",
                                maxlength: 5,
                                placeholder: "{crate::settings::default_rendezvous_port(secure())}",
                                value: "{port}",
                                oninput: move |e| port.set(e.value().chars().filter(char::is_ascii_digit).collect()),
                                onkeydown: move |e| {
                                    if e.key() == Key::Enter {
                                        e.prevent_default();
                                        commit();
                                    }
                                },
                            }
                        }
                        button {
                            r#type: "button",
                            class: "dxf-cta",
                            disabled: addable.is_none(),
                            onclick: move |_| commit(),
                            span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::PLUS }
                            {crate::i18n::text("Add", &[])}
                        }
                    }
                    label {
                        class: "dxf-toggle-row",
                        title: crate::i18n::text("Only for a rendezvous behind a TLS proxy. Most are not, so leave this off unless its owner says otherwise.", &[]),
                        input {
                            r#type: "checkbox",
                            checked: secure(),
                            oninput: move |e| {
                                let on = e.value() == "true";
                                let was = crate::settings::default_rendezvous_port(secure()).to_string();
                                if port().is_empty() || port() == was {
                                    port.set(crate::settings::default_rendezvous_port(on).to_string());
                                }
                                secure.set(on);
                            },
                        }
                        {crate::i18n::text("Secure connection (wss://)", &[])}
                    }
                    div { class: "dxf-small dxf-mono", style: "overflow-wrap: anywhere;",
                        match (candidate, known) {
                            (Some(url), true) => rsx! { {crate::i18n::text("{0} is already in the list", std::slice::from_ref(&url))} },
                            (Some(url), false) => rsx! { {crate::i18n::text("Adds {0}", std::slice::from_ref(&url))} },
                            (None, _) if host().trim().is_empty() => rsx! { {crate::i18n::text("Just the name or IP is enough; the port is filled in.", &[])} },
                            (None, _) => rsx! { {crate::i18n::text("That isn't an address", &[])} },
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RunsOn {
    ThisComputer,
    AlwaysOn,
}

/// Hosting (1d): this computer is the Create mode, `SessionMode::SelfHost`.
#[component]
fn HostView(identity: Identity, on_go: EventHandler<SessionMode>) -> Element {
    let add = use_context::<AddServer>();
    let form = use_host_form();
    let mut runs_on = use_signal(|| {
        if cfg!(feature = "selfhost") {
            RunsOn::ThisComputer
        } else {
            RunsOn::AlwaysOn
        }
    });
    rsx! {
        DialogHead {
            id: "dxf-add-title-host",
            title: crate::i18n::text("Host your own server", &[]),
            sub: crate::i18n::text("You'll be its owner. List it publicly, or let people in by code only.", &[]),
            on_back: move |_| add.show(AddView::Code),
        }
        div { class: "dxf-dialog-body",
            fieldset { class: "dxf-section",
                legend { class: "dxf-label dxf-field-label", {crate::i18n::text("Where will it run?", &[])} }
                div { class: "dxf-radio-cards",
                    if cfg!(feature = "selfhost") {
                        label { class: "dxf-radio-card",
                            input {
                                r#type: "radio",
                                name: "dxf-runs-on",
                                checked: runs_on() == RunsOn::ThisComputer,
                                onchange: move |_| runs_on.set(RunsOn::ThisComputer),
                            }
                            span { class: "dxf-ico dxf-ico-lg", dangerous_inner_html: icons::COMPUTER }
                            span { class: "dxf-grow",
                                span { class: "dxf-route-title", {crate::i18n::text("On this computer", &[])} }
                                span { class: "dxf-route-sub", {crate::i18n::text("Runs while Discordia is open. Good for a small group or trying it out.", &[])} }
                            }
                        }
                    }
                    label { class: "dxf-radio-card",
                        input {
                            r#type: "radio",
                            name: "dxf-runs-on",
                            checked: runs_on() == RunsOn::AlwaysOn,
                            onchange: move |_| runs_on.set(RunsOn::AlwaysOn),
                        }
                        span { class: "dxf-ico dxf-ico-lg", dangerous_inner_html: icons::CLOUD }
                        span { class: "dxf-grow",
                            span { class: "dxf-route-title", {crate::i18n::text("On an always-on machine", &[])} }
                            span { class: "dxf-route-sub", {crate::i18n::text("A home server, VPS or Raspberry Pi. Stays up when your computer sleeps.", &[])} }
                        }
                    }
                }
            }
            if runs_on() == RunsOn::AlwaysOn {
                AlwaysOnSteps {}
            } else {
                HostHereFields { identity, form }
            }
        }
        if runs_on() == RunsOn::ThisComputer {
            HostHereFoot { form, on_go }
        } else {
            footer { class: "dxf-dialog-foot",
                span { class: "dxf-grow" }
                button { r#type: "button", class: "dxf-btn-quiet", onclick: move |_| add.close(), {crate::i18n::text("Cancel", &[])} }
                button {
                    r#type: "button",
                    class: "dxf-cta",
                    onclick: move |_| add.show(AddView::Code),
                    {crate::i18n::text("I've started it", &[])}
                }
            }
        }
    }
}

/// The short version of `docs/OPS.md` › Setting up a box.
#[component]
fn AlwaysOnSteps() -> Element {
    rsx! {
        div { class: "dxf-section",
            ol { class: "dxf-steps",
                li { {crate::i18n::text("On a Linux x86_64 machine, run the installer. It checks the download's signature and sets the server up as a service.", &[])} }
                li { pre { class: "dxf-pre", "curl -fsSL https://discordia.world/install.sh | sh" } }
                li { {crate::i18n::text("Setup asks for the public address, who owns it, and which rendezvous to publish its name on.", &[])} }
                li { {crate::i18n::text("At the end it prints the server's code and its quic:// address. Bring either one back here.", &[])} }
            }
            p { class: "dxf-hint",
                button {
                    r#type: "button",
                    class: "dxf-link",
                    onclick: move |_| crate::app::open_external(OPS_GUIDE),
                    {crate::i18n::text("The full guide: Setting up a box", &[])}
                    span { class: "dxf-ico dxf-ico-sm", style: "display: inline-flex; vertical-align: middle; margin-left: 2px;", dangerous_inner_html: icons::ARROW_UP_RIGHT }
                }
            }
        }
    }
}

#[cfg(not(feature = "selfhost"))]
#[derive(Clone, Copy, PartialEq)]
struct HostForm;

#[cfg(not(feature = "selfhost"))]
fn use_host_form() -> HostForm {
    HostForm
}

#[cfg(not(feature = "selfhost"))]
#[component]
fn HostHereFields(identity: Identity, form: HostForm) -> Element {
    let _ = (identity, form);
    rsx! {}
}

#[cfg(not(feature = "selfhost"))]
#[component]
fn HostHereFoot(form: HostForm, on_go: EventHandler<SessionMode>) -> Element {
    let _ = (form, on_go);
    rsx! {}
}

/// "On this computer": held by `HostView`, so its fields share the one scrolling body
/// with the choice above them and its footer stays outside it.
#[cfg(feature = "selfhost")]
#[derive(Clone, Copy, PartialEq)]
struct HostForm {
    name: Signal<String>,
    description: Signal<String>,
    public: Signal<bool>,
    publish: Signal<bool>,
    allow_lan: Signal<bool>,
    manual_ip: Signal<String>,
    guessed: Option<GeoPoint>,
    location: Signal<Option<GeoPoint>>,
    copied: Signal<bool>,
}

#[cfg(feature = "selfhost")]
fn use_host_form() -> HostForm {
    let guessed = use_hook(crate::tzgeo::guess);
    HostForm {
        name: use_signal(String::new),
        description: use_signal(String::new),
        public: use_signal(|| false),
        publish: use_signal(|| true),
        allow_lan: use_signal(|| true),
        manual_ip: use_signal(String::new),
        guessed,
        location: use_signal(|| guessed),
        copied: use_signal(|| false),
    }
}

#[cfg(feature = "selfhost")]
impl HostForm {
    fn code(&self) -> Option<String> {
        crate::protocol::rendezvous::join_code(&(self.name)())
    }

    fn bad_name(&self) -> bool {
        (self.publish)() && !(self.name)().trim().is_empty() && self.code().is_none()
    }

    fn bad_ip(&self) -> bool {
        let typed = (self.manual_ip)();
        (self.allow_lan)()
            && !typed.trim().is_empty()
            && typed
                .trim()
                .parse::<std::net::IpAddr>()
                .ok()
                .is_none_or(|ip| !ip.is_ipv4() || !crate::host::public_address(ip))
    }
}

#[cfg(feature = "selfhost")]
#[component]
fn HostHereFoot(form: HostForm, on_go: EventHandler<SessionMode>) -> Element {
    let add = use_context::<AddServer>();
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let HostForm {
        name,
        description,
        public,
        publish,
        allow_lan,
        manual_ip,
        location,
        ..
    } = form;
    let start = move |_| {
        let pn = name().trim().to_string();
        let desc = description().trim().to_string();
        let listed = publish() && public();
        on_go.call(SessionMode::SelfHost {
            allow_lan: allow_lan(),
            manual_ip: if allow_lan() {
                manual_ip().trim().parse().ok()
            } else {
                None
            },
            rendezvous_url: publish().then(|| settings.peek().publish_rendezvous()),
            publish_name: (!pn.is_empty()).then_some(pn),
            description: (!desc.is_empty()).then_some(desc),
            publish_public: listed,
            location: location().filter(|_| listed),
        });
    };
    rsx! {
        footer { class: "dxf-dialog-foot",
            span { class: "dxf-grow dxf-small", {crate::i18n::text("You can change all of this later in Server settings.", &[])} }
            button { r#type: "button", class: "dxf-btn-quiet", onclick: move |_| add.close(), {crate::i18n::text("Cancel", &[])} }
            button {
                r#type: "button",
                class: "dxf-cta",
                disabled: form.bad_ip() || form.bad_name(),
                aria_label: crate::i18n::text("Start server", &[]),
                onclick: start,
                span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::PLAY }
                {crate::i18n::text("Start server", &[])}
            }
        }
    }
}

#[cfg(feature = "selfhost")]
#[component]
fn HostHereFields(identity: Identity, form: HostForm) -> Element {
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let rendezvous = settings.read().rendezvous_servers.clone();
    let publish_target = settings.read().publish_rendezvous();
    let media = discordia_server::livekit_bundle::ports();
    let HostForm {
        mut name,
        mut description,
        mut public,
        mut publish,
        mut allow_lan,
        mut manual_ip,
        guessed,
        mut location,
        mut copied,
    } = form;
    let code = form.code();
    let bad_name = form.bad_name();
    let bad_ip = form.bad_ip();
    let route = if allow_lan() {
        crate::i18n::text("Direct when it can be", &[])
    } else {
        crate::i18n::text("Relayed only", &[])
    };

    rsx! {
            div { class: "dxf-section",
                label { class: "dxf-label dxf-field-label", r#for: "dxf-host-name", {crate::i18n::text("Server name", &[])} }
                input {
                    id: "dxf-host-name",
                    class: "dxf-input",
                    r#type: "text",
                    placeholder: crate::i18n::text("Friday Game Night", &[]),
                    maxlength: crate::protocol::rendezvous::MAX_NAME_CHARS as i64,
                    value: "{name}",
                    aria_invalid: bad_name.to_string(),
                    oninput: move |e| { copied.set(false); name.set(e.value()); },
                }
                if bad_name {
                    p { class: "dxf-hint", style: "color: var(--warn);",
                        {crate::i18n::text("The join code is made from the letters a–z and digits in the name, and this one has none.", &[])}
                    }
                }
            }
            div { class: "dxf-section",
                label { class: "dxf-label dxf-field-label", r#for: "dxf-host-desc", {crate::i18n::text("Description (optional)", &[])} }
                input {
                    id: "dxf-host-desc",
                    class: "dxf-input",
                    r#type: "text",
                    placeholder: crate::i18n::text("Friends-only chat", &[]),
                    value: "{description}",
                    oninput: move |e| description.set(e.value()),
                }
            }
            fieldset { class: "dxf-section", disabled: !publish(),
                legend { class: "dxf-label dxf-field-label", {crate::i18n::text("Who can find it", &[])} }
                div { class: "dxf-radio-cards",
                    label { class: "dxf-radio-card",
                        input { r#type: "radio", name: "dxf-who", checked: !public(), onchange: move |_| public.set(false) }
                        span { class: "dxf-ico", dangerous_inner_html: icons::KEY }
                        span { class: "dxf-grow",
                            span { class: "dxf-route-title", {crate::i18n::text("Code only", &[])} }
                            span { class: "dxf-route-sub", {crate::i18n::text("People join with the code you give them.", &[])} }
                        }
                    }
                    label { class: "dxf-radio-card",
                        input { r#type: "radio", name: "dxf-who", checked: public(), onchange: move |_| public.set(true) }
                        span { class: "dxf-ico", dangerous_inner_html: icons::GLOBE }
                        span { class: "dxf-grow",
                            span { class: "dxf-route-title", {crate::i18n::text("Public list & globe", &[])} }
                            span { class: "dxf-route-sub", {crate::i18n::text("Strangers can find it by name.", &[])} }
                        }
                    }
                }
                if public() && publish() {
                    div { class: "mt-3 rounded-[14px] border border-[var(--edge-strong)] bg-[var(--panel)] overflow-hidden",
                        Globe {
                            pins: Vec::<GlobePin>::new(),
                            selected: None::<String>,
                            pick: true,
                            place: location(),
                            height: 190,
                            on_pick: move |_| {},
                            on_place: move |p: GeoPoint| location.set(Some(p)),
                        }
                    }
                    div { class: "dxf-hint flex items-center gap-2",
                        match location() {
                            Some(p) => rsx! {
                                span { class: "dxf-grow",
                                    if Some(p) == guessed {
                                        {crate::i18n::text("Guessed from this machine's timezone: {0}. Click the globe to move it. Everyone browsing sees this spot.", &[describe(p)])}
                                    } else {
                                        {crate::i18n::text("Pinned at {0}. Everyone browsing sees this spot.", &[describe(p)])}
                                    }
                                }
                                button { r#type: "button", class: "dxf-link", onclick: move |_| location.set(None), {crate::i18n::text("Remove", &[])} }
                            },
                            None => rsx! {
                                span { {crate::i18n::text("Click roughly where it lives. Kept to about a town, and shown to anyone browsing.", &[])} }
                            },
                        }
                    }
                }
            }
            if publish() {
                div { class: "dxf-section",
                    span { class: "dxf-label dxf-field-label", {crate::i18n::text("Your code will be", &[])} }
                    div { class: "dxf-code-preview",
                        match code.clone() {
                            Some(c) => rsx! {
                                code { class: "dxf-grow dxf-mono", "{c}" }
                                button {
                                    r#type: "button",
                                    class: "dxf-btn-quiet dxf-btn-sm",
                                    onclick: move |_| copied.set(crate::clipboard::copy_text(&c)),
                                    span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::COPY }
                                    if copied() { {crate::i18n::text("Copied", &[])} } else { {crate::i18n::text("Copy", &[])} }
                                }
                            },
                            None => rsx! {
                                span { class: "dxf-grow dxf-small", {crate::i18n::text("A random code, until you give it a name. The name is reserved to your key.", &[])} }
                            },
                        }
                    }
                }
            }
            details { class: "dxf-disclose dxf-section",
                summary {
                    span { class: "dxf-ico", style: "color: var(--accent);", dangerous_inner_html: icons::TOWER }
                    span { class: "dxf-grow", {crate::i18n::text("Publishing", &[])} }
                    span { class: "dxf-meta", "{route}" }
                    span { class: "dxf-ico dxf-disclose-chev", dangerous_inner_html: icons::CHEVRON_DOWN }
                }
                div { class: "dxf-disclose-body",
                    fieldset {
                        legend { class: "dxf-label dxf-field-label", {crate::i18n::text("Publish the code on", &[])} }
                        for url in rendezvous.iter().cloned() {
                            {
                                let chosen = publish() && url == publish_target;
                                let pick = url.clone();
                                rsx! {
                                    label { key: "{url}", class: "dxf-toggle-row py-1",
                                        input {
                                            r#type: "radio",
                                            name: "dxf-publish-on",
                                            checked: chosen,
                                            onchange: move |_| {
                                                publish.set(true);
                                                let mut next = settings.read().clone();
                                                next.publish_rendezvous = Some(pick.clone());
                                                settings.set(next.clone());
                                                crate::settings::save(&next);
                                            },
                                        }
                                        span { class: "dxf-mono", {crate::settings::rendezvous_label(&url)} }
                                    }
                                }
                            }
                        }
                        label { class: "dxf-toggle-row py-1",
                            input { r#type: "radio", name: "dxf-publish-on", checked: !publish(), onchange: move |_| publish.set(false) }
                            span { {crate::i18n::text("Nowhere: people need the quic:// address", &[])} }
                        }
                    }
                    if publish() {
                        super::connect::ReservedNames {
                            rendezvous_url: publish_target.clone(),
                            identity: identity.clone(),
                            on_pick: move |code: String| name.set(code),
                        }
                    }
                    div {
                        span { class: "dxf-label dxf-field-label", {crate::i18n::text("Address people reach", &[])} }
                        label {
                            class: "dxf-toggle-row",
                            title: crate::i18n::text("Offers IPv4 and IPv6 addresses and asks your router (UPnP / NAT-PMP / PCP) to let friends in. Your home IP becomes visible to anyone who joins directly.", &[]),
                            input { r#type: "checkbox", checked: allow_lan(), oninput: move |e| allow_lan.set(e.value() == "true") }
                            {crate::i18n::text("Accept direct connections", &[])}
                        }
                        if allow_lan() {
                            label { class: "block mt-2",
                                span { class: "dxf-small", {crate::i18n::text("Public IPv4 address (optional)", &[])} }
                                input {
                                    class: "dxf-input dxf-mono mt-1",
                                    placeholder: crate::i18n::text("Detected when the server starts", &[]),
                                    value: "{manual_ip}",
                                    aria_invalid: bad_ip.to_string(),
                                    oninput: move |e| manual_ip.set(e.value()),
                                }
                            }
                            if bad_ip {
                                p { class: "dxf-hint", style: "color: var(--warn);",
                                    {crate::i18n::text("Enter a public IPv4 address, or leave this empty to try automatic detection.", &[])}
                                }
                            }
                        }
                    }
                    div {
                        span { class: "dxf-label dxf-field-label", {crate::i18n::text("Port", &[])} }
                        p { class: "dxf-small",
                            {crate::i18n::text("Forward UDP 9001 for joining, TCP {0} for voice connections, TCP {1} and UDP {2} for media to this PC. IPv6 is tried automatically.", &[media.ws.to_string(), media.tcp.to_string(), media.udp.to_string()])}
                        }
                    }
                    p { class: "dxf-small",
                        {crate::i18n::text("Detected automatically. If people can't reach you directly, they're relayed through the rendezvous server.", &[])}
                    }
                }
            }
            p { class: "dxf-hint dxf-section",
                if cfg!(target_os = "windows") {
                    {crate::i18n::text("Closing the window keeps it running from the tray icon; Exit there stops it.", &[])}
                } else if cfg!(target_os = "macos") {
                    {crate::i18n::text("Closing the window keeps it running from the Dock; Quit stops it.", &[])}
                } else {
                    {crate::i18n::text("It runs while Discordia is open.", &[])}
                }
            }
    }
}

#[cfg(all(test, feature = "selfhost"))]
mod tests {
    use super::*;
    use crate::render_check::Checked;
    use dioxus::core::{AttributeValue, Mutation};
    use std::{any::Any, cell::RefCell, rc::Rc};

    #[tokio::test]
    async fn starting_a_server_here_hosts_it() {
        dioxus::html::set_event_converter(Box::new(dioxus::html::SerializedHtmlEventConverter));
        let captured = Rc::new(RefCell::new(None::<SessionMode>));
        let mut dom = VirtualDom::new_with_props(
            |captured: Rc<RefCell<Option<SessionMode>>>| {
                // No rendezvous: the test must not reach the network.
                use_context_provider(|| {
                    Signal::new(crate::settings::ClientSettings {
                        rendezvous_servers: Vec::new(),
                        ..Default::default()
                    })
                });
                let mut add = use_add_server();
                use_hook(move || add.view.set(Some(AddView::Host)));
                let known = use_signal(Vec::<KnownServer>::new);
                rsx! {
                    AddServerDialog {
                        identity: Identity::restore_from_private_key("01".repeat(32), "Test").unwrap(),
                        known,
                        on_add: |_| {},
                        on_go: move |mode| { captured.replace(Some(mode)); },
                    }
                }
            },
            captured.clone(),
        );
        let mut edits = dom.rebuild_to_vec().edits;
        edits.extend(dom.render_checked().edits);
        let start = edits
            .iter()
            .find_map(|edit| match edit {
                Mutation::SetAttribute {
                    name: "aria-label",
                    value: AttributeValue::Text(label),
                    id,
                    ..
                } if label == "Start server" => Some(*id),
                _ => None,
            })
            .expect("Host your own must offer Start server by name");
        let click: Rc<dyn Any> = Rc::new(dioxus::html::PlatformEventData::new(Box::new(
            dioxus::html::SerializedMouseData::default(),
        )));
        dom.runtime()
            .handle_event("click", Event::new(click, true), start);
        assert!(matches!(
            captured.borrow().as_ref(),
            Some(SessionMode::SelfHost {
                publish_public: false,
                ..
            })
        ));
    }
}
