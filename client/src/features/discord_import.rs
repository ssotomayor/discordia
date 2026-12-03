use dioxus::prelude::*;

pub use crate::discord_import_flow::*;
use crate::protocol::ChannelKind;
use crate::state::{use_app_state, use_gateway};

const INPUT: &str = "w-full bg-transparent border border-[var(--border)] focus:border-[var(--accent)] rounded px-2 py-1.5 text-xs font-mono text-[var(--text)] outline-none transition-colors";
const BUTTON: &str = "px-3 py-1.5 rounded text-[10px] uppercase tracking-wider text-[var(--accent)] border border-[var(--border)] hover:border-[var(--accent)] transition-colors disabled:opacity-30 disabled:cursor-not-allowed";
const QUIET: &str = "px-3 py-1.5 rounded text-[10px] uppercase tracking-wider text-[var(--text-dim)] hover:text-[var(--text-muted)] transition-colors";
const LABEL: &str = "text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]";

#[component]
pub fn DiscordImportPanel(on_close: EventHandler<()>, mut locked: Signal<bool>) -> Element {
    let state = use_app_state();
    let gateway = use_gateway();
    let step = use_signal(|| Step::Token);
    let mut token = use_signal(String::new);
    let error = use_signal(|| None::<String>);
    let busy = use_signal(|| false);
    let progress = use_signal(|| Progress::Idle);
    let panel = Panel {
        step,
        token,
        error,
        busy,
        progress,
    };

    use_effect(move || {
        locked.set(running(&step.read(), &progress.read()));
    });

    let find_servers = move || panel.find_servers(DISCORD);
    let pick = move |server: DcServer| panel.pick(DISCORD, server);

    let start = {
        let gateway = gateway.clone();
        move |plan: ImportPlan| {
            locked.set(true);
            panel.start(plan, gateway.clone(), state);
        }
    };

    rsx! {
        div { class: "space-y-4",
                    if let Some(e) = error() {
                        div { class: "text-xs text-[var(--danger)] border border-[var(--danger)]/40 rounded px-3 py-2", {crate::i18n::message(&(e).to_string())} }
                    }
                    match step() {
                        Step::Token => rsx! {
                            div { class: "space-y-2 text-xs text-[var(--text-muted)] leading-relaxed",
                                p { {crate::i18n::text("The shape of the server comes over: name, picture, banner, channels in order, roles, emojis. Members are invited, not moved; messages stay where they are.", &[])} }
                                ol { class: "list-decimal pl-4 space-y-1",
                                    li { {crate::i18n::text("Create a bot at discord.com/developers → New Application → Bot, and copy its token.", &[])} }
                                    li { {crate::i18n::text("Invite it to the server: OAuth2 → URL Generator, scope \"bot\", no permissions needed.", &[])} }
                                    li { {crate::i18n::text("Paste the token below. It stays on this computer and is forgotten when this closes.", &[])} }
                                }
                            }
                            form {
                                class: "space-y-2",
                                onsubmit: move |_| find_servers(),
                                label { class: LABEL, {crate::i18n::text("Bot token", &[])} }
                                input {
                                    class: INPUT,
                                    r#type: "password",
                                    autocomplete: "off",
                                    spellcheck: "false",
                                    value: "{token}",
                                    oninput: move |e| token.set(e.value()),
                                }
                                div { class: "flex justify-end gap-2",
                                    button { r#type: "button", class: QUIET, onclick: move |_| on_close.call(()), {crate::i18n::text("Cancel", &[])} }
                                    button {
                                        r#type: "submit",
                                        class: BUTTON,
                                        disabled: !can_find(busy(), &token()),
                                        if busy() { {crate::i18n::text("Asking Discord…", &[])} } else { {crate::i18n::text("Find servers", &[])} }
                                    }
                                }
                            }
                        },
                        Step::Pick(servers) => rsx! {
                            div { class: LABEL, {crate::i18n::text("Servers the bot is in", &[])} }
                            div { class: "space-y-1.5",
                                for s in servers.iter().cloned() {
                                    button {
                                        key: "{s.id}",
                                        class: "w-full text-left px-3 py-2 rounded border border-[var(--border)] hover:border-[var(--accent)] text-sm text-[var(--text)] transition-colors",
                                        onclick: move |_| pick(s.clone()),
                                        "{s.name}"
                                    }
                                }
                            }
                            div { class: "flex justify-start",
                                button { class: QUIET, onclick: move |_| panel.back(), {crate::i18n::text("← Back", &[])} }
                            }
                        },
                        Step::Reading(name) => rsx! {
                            div { class: "text-xs text-[var(--text-muted)] py-6 text-center",
                                {crate::i18n::text("Reading “{0}” and fetching its pictures…", std::slice::from_ref(&(name)))}
                            }
                        },
                        Step::Preview(plan) => {
                            let plan_for_start = plan.clone();
                            let mut start = start.clone();
                            rsx! {
                                div { class: "flex items-start gap-3",
                                    if let Some(icon) = plan.icon.clone() {
                                        img { class: "w-12 h-12 rounded-xl object-cover border border-[var(--border)]", src: "{icon}", alt: "" }
                                    }
                                    div { class: "min-w-0 flex-1",
                                        div { class: "text-sm font-medium text-[var(--text)] truncate", "{plan.name}" }
                                        if let Some(d) = plan.description.clone() {
                                            div { class: "text-xs text-[var(--text-muted)] line-clamp-2", "{d}" }
                                        }
                                    }
                                }
                                if let Some(banner) = plan.banner.clone() {
                                    img { class: "w-full h-20 rounded-lg object-cover border border-[var(--border)]", src: "{banner}", alt: "" }
                                }
                                div { class: "space-y-1",
                                    div { class: LABEL, {crate::i18n::text("{0} channels, in this order", &[(plan . channels . len ()).to_string()])} }
                                    div { class: "max-h-36 overflow-y-auto text-xs text-[var(--text-muted)] font-mono space-y-0.5 pr-1",
                                        for (i, c) in plan.channels.iter().enumerate() {
                                            div { key: "{i}", class: "flex gap-2",
                                                span { class: "text-[var(--text-dim)] w-3 shrink-0",
                                                    if c.kind == ChannelKind::Voice { "🔊" } else { "#" }
                                                }
                                                span { class: "truncate", "{c.name}" }
                                                if c.read_only { span { class: "text-[var(--text-dim)]", {crate::i18n::text("read-only", &[])} } }
                                                if c.slowmode_secs > 0 { span { class: "text-[var(--text-dim)]", {crate::i18n::text("slow {0}s", &[(c . slowmode_secs).to_string()])} } }
                                            }
                                        }
                                    }
                                }
                                div { class: "space-y-1",
                                    div { class: LABEL, {crate::i18n::plural("{0} role", "{0} roles", plan . roles . len ())} }
                                    div { class: "flex flex-wrap gap-1",
                                        for (i, r) in plan.roles.iter().enumerate() {
                                            span {
                                                key: "{i}",
                                                class: "px-2 py-0.5 rounded-full border border-[var(--border)] text-[11px]",
                                                style: if let Some(c) = &r.color { format!("color: {c};") } else { String::new() },
                                                "{r.name}"
                                            }
                                        }
                                    }
                                }
                                div { class: "space-y-1",
                                    div { class: LABEL, {crate::i18n::plural("{0} emoji", "{0} emojis", plan . emojis . len ())} }
                                    div { class: "flex flex-wrap gap-1",
                                        for e in plan.emojis.iter().take(24) {
                                            img { key: "{e.shortcode}", class: "w-6 h-6 object-contain", src: "{e.image}", title: ":{e.shortcode}:", alt: "" }
                                        }
                                        if plan.emojis.len() > 24 {
                                            span { class: "text-[11px] text-[var(--text-dim)] self-center", "+{plan.emojis.len() - 24}" }
                                        }
                                    }
                                }
                                if !plan.skipped.is_empty() {
                                    div { class: "space-y-1",
                                        div { class: LABEL, {crate::i18n::text("Not imported", &[])} }
                                        ul { class: "list-disc pl-4 text-xs text-[var(--text-muted)] space-y-0.5",
                                            for (i, s) in plan.skipped.iter().enumerate() {
                                                li { key: "{i}", "{s}" }
                                            }
                                        }
                                    }
                                }
                                p { class: "text-[11px] text-[var(--text-dim)] leading-relaxed",
                                    {crate::i18n::text("About {0} changes, sent one at a time so the server does not throttle them.", &[(plan . writes ()).to_string()])}
                                }
                                div { class: "flex justify-between",
                                    button { class: QUIET, onclick: move |_| panel.back(), {crate::i18n::text("← Back", &[])} }
                                    button { class: BUTTON, onclick: move |_| start(plan_for_start.clone()), {crate::i18n::text("Import", &[])} }
                                }
                            }
                        },
                        Step::Running => match progress() {
                            Progress::Working { stage, done, total } => {
                                let pct = percent(done, total);
                                rsx! {
                                    div { class: "space-y-2 py-4",
                                        div { class: "text-xs text-[var(--text-muted)]", "{stage}" }
                                        div { class: "h-1.5 w-full rounded-full bg-[var(--bg2)] overflow-hidden",
                                            div { class: "h-full bg-[var(--accent)] transition-all", style: "width: {pct}%;" }
                                        }
                                        div { class: "text-[10px] text-[var(--text-dim)]", {crate::i18n::text("{0} of {1}", &[(done).to_string(), (total).to_string()])} }
                                    }
                                }
                            }
                            Progress::Done { guild_id, summary } => rsx! {
                                div { class: "space-y-3 py-2",
                                    div { class: "text-sm text-[var(--text)]", {crate::i18n::text("Imported.", &[])} }
                                    div { class: "text-xs text-[var(--text-muted)]", "{summary}" }
                                    p { class: "text-[11px] text-[var(--text-dim)]",
                                        {crate::i18n::text("Anything the server refused showed as a toast while it ran. Share an invite to bring people over.", &[])}
                                    }
                                    div { class: "flex justify-end gap-2",
                                        button { class: QUIET, onclick: move |_| on_close.call(()), {crate::i18n::text("Close", &[])} }
                                        button {
                                            class: BUTTON,
                                            onclick: move |_| {
                                                open_guild(state, guild_id);
                                                on_close.call(());
                                            },
                                            {crate::i18n::text("Open guild", &[])}
                                        }
                                    }
                                }
                            },
                            Progress::Failed(e) => rsx! {
                                div { class: "space-y-3 py-2",
                                    div { class: "text-xs text-[var(--danger)]", {crate::i18n::message(&(e).to_string())} }
                                    div { class: "flex justify-end",
                                        button { class: QUIET, onclick: move |_| on_close.call(()), {crate::i18n::text("Close", &[])} }
                                    }
                                }
                            },
                            Progress::Idle => rsx! {
                                div { class: "text-xs text-[var(--text-muted)] py-6 text-center", {crate::i18n::text("Starting…", &[])} }
                            },
                        },
                    }
        }
    }
}
