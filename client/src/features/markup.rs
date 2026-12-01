use dioxus::prelude::*;

use super::markup_parse::web;
pub use super::markup_parse::{Node, inline, markdown, plain};
use crate::protocol::Id;

#[component]
pub fn Markup(
    content: String,
    markdown: bool,
    guild_id: Option<Id>,
    extra: Vec<(String, String)>,
    mentions: Vec<String>,
) -> Element {
    let nodes = use_memo(use_reactive(
        (&content, &markdown),
        |(content, markdown)| {
            if markdown {
                self::markdown(&content)
            } else {
                inline(&content)
            }
        },
    ));
    if markdown {
        rsx! {
            div { class: "dxf-md", Nodes { nodes: nodes(), guild_id, extra, mentions } }
        }
    } else {
        rsx! { Nodes { nodes: nodes(), guild_id, extra, mentions } }
    }
}

#[component]
fn Nodes(
    nodes: Vec<Node>,
    guild_id: Option<Id>,
    extra: Vec<(String, String)>,
    mentions: Vec<String>,
) -> Element {
    rsx! {
        for node in nodes {
            match node {
                Node::Text(text) => rsx! { PlainRun { text, guild_id, extra: extra.clone(), mentions: mentions.clone() } },
                Node::Bold(c) => rsx! { strong { Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } } },
                Node::Italic(c) => rsx! { em { Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } } },
                Node::Underline(c) => rsx! { u { Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } } },
                Node::Strike(c) => rsx! { s { Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } } },
                Node::Spoiler(c) => rsx! { Spoiler { Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } } },
                Node::Code(text) => rsx! { code { "{text}" } },
                Node::Link(Some(href), c) => rsx! {
                    span {
                        class: "text-[var(--accent)] underline cursor-pointer hover:text-[var(--accent-strong)]",
                        title: "{href}",
                        onclick: move |_| crate::app::open_external(&href),
                        Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() }
                    }
                },
                Node::Link(None, c) => rsx! { Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } },
                Node::Paragraph(c) => rsx! { p { Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } } },
                Node::Heading(1, c) => rsx! { h1 { Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } } },
                Node::Heading(2, c) => rsx! { h2 { Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } } },
                Node::Heading(_, c) => rsx! { h3 { Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } } },
                Node::Quote(c) => rsx! { blockquote { Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } } },
                Node::List(Some(start), c) => rsx! { ol { start: "{start}", Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } } },
                Node::List(None, c) => rsx! { ul { Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } } },
                Node::Item(c) => rsx! { li { Nodes { nodes: c, guild_id, extra: extra.clone(), mentions: mentions.clone() } } },
                Node::CodeBlock(text) => rsx! { pre { code { "{text}" } } },
                Node::Rule => rsx! { hr {} },
            }
        }
    }
}

/// The inner span is what is hidden, so a link or a picture inside cannot be reached early.
#[component]
fn Spoiler(children: Element) -> Element {
    let mut shown = use_signal(|| false);
    rsx! {
        span {
            class: if shown() { "dxf-spoiler dxf-spoiler-shown" } else { "dxf-spoiler" },
            role: (!shown()).then_some("button"),
            tabindex: (!shown()).then_some("0"),
            aria_label: (!shown()).then(|| crate::i18n::text("Spoiler, press to show", &[])),
            onclick: move |event| {
                if !shown() {
                    event.stop_propagation();
                    shown.set(true);
                }
            },
            onkeydown: move |event| {
                if !shown() && matches!(event.key(), Key::Enter) {
                    event.prevent_default();
                    shown.set(true);
                }
            },
            span { aria_hidden: (!shown()).then_some("true"), {children} }
        }
    }
}

fn rich_word(word: &str) -> bool {
    word.starts_with("http://")
        || word.starts_with("https://")
        || (word.starts_with('@') && word.len() > 1)
        || crate::emoji::needs_rendering(word)
}

/// Splits on spaces, except inside a mention of one of `names`, whose
/// spaces would otherwise cut `@John Doe` down to `@John`.
fn words<'a>(line: &'a str, names: &[String]) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut rest = line;
    loop {
        let len = rest
            .strip_prefix('@')
            .and_then(|after| {
                names
                    .iter()
                    .filter_map(|n| crate::protocol::mention_len(after, n))
                    .max()
            })
            .map_or(0, |len| len + 1);
        match rest[len..].find(' ') {
            Some(i) => {
                out.push(&rest[..len + i]);
                rest = &rest[len + i + 1..];
            }
            None => {
                out.push(rest);
                return out;
            }
        }
    }
}

#[component]
fn PlainRun(
    text: String,
    guild_id: Option<Id>,
    extra: Vec<(String, String)>,
    mentions: Vec<String>,
) -> Element {
    let lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len().saturating_sub(1);
    rsx! {
        for (li, line) in lines.iter().enumerate() {
            {
                let rich = line.split(' ').any(rich_word);
                let words = if rich { words(line, &mentions) } else { Vec::new() };
                let lastw = words.len().saturating_sub(1);
                rsx! {
                    if !rich { "{line}" }
                    for (wi, word) in words.iter().enumerate() {
                        {
                            let w = word.to_string();
                            let trailing = if wi < lastw { " " } else { "" };
                            if web(&w).is_some() {
                                let href = w.clone();
                                rsx! {
                                    span {
                                        span {
                                            class: "text-[var(--accent)] underline cursor-pointer hover:text-[var(--accent-strong)]",
                                            onclick: move |_| crate::app::open_external(&href),
                                            "{w}"
                                        }
                                        "{trailing}"
                                    }
                                }
                            } else if w.starts_with('@') && w.len() > 1 {
                                rsx! {
                                    span {
                                        span { class: "text-[var(--accent)] bg-[var(--accent-soft)] rounded px-0.5", "{w}" }
                                        "{trailing}"
                                    }
                                }
                            } else if crate::emoji::needs_rendering(&w) {
                                rsx! { span { super::chat::EmojiText { text: w.clone(), guild_id, extra: extra.clone() } "{trailing}" } }
                            } else {
                                rsx! { span { "{w}{trailing}" } }
                            }
                        }
                    }
                    if li < last {
                        br {}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_mentions_and_emoji_keep_their_rich_rendering() {
        for word in [
            "http://example.com",
            "https://example.com",
            "@someone",
            ":fire:",
            "🔥",
        ] {
            assert!(rich_word(word), "{word}");
        }
        for word in ["ordinary", "chat", "text", "@", "someone@example.com", ""] {
            assert!(!rich_word(word), "{word}");
        }
    }

    #[test]
    fn a_mention_keeps_the_spaces_of_a_known_name() {
        let names = vec!["John Doe".to_string(), "John Doe Jr".to_string()];
        assert_eq!(
            words("hi @john doe, and @John Doe Jr! @John Smith", &names),
            ["hi", "@john doe,", "and", "@John Doe Jr!", "@John", "Smith"]
        );
        assert_eq!(words("@John Doer", &names), ["@John", "Doer"]);
        assert_eq!(words("a  b ", &names), ["a", "", "b", ""]);
    }

    #[test]
    fn ordinary_paragraphs_keep_a_bounded_dom_when_opening_a_chat() {
        let line = "ordinary chat text ".repeat(200);
        let started = std::time::Instant::now();
        let mut dom = VirtualDom::new_with_props(
            |text: String| rsx! { PlainRun { text, guild_id: None, extra: Vec::new(), mentions: Vec::new() } },
            format!("{line}\nsecond line"),
        );
        let edits = dom.rebuild_to_vec().edits;
        let templates = edits
            .iter()
            .filter(|edit| matches!(edit, dioxus::core::Mutation::LoadTemplate { .. }))
            .count();
        eprintln!(
            "ordinary paragraph: {templates} template instances, {:?}",
            started.elapsed()
        );
        let text: String = edits
            .iter()
            .filter_map(|edit| match edit {
                dioxus::core::Mutation::CreateTextNode { value, .. } => Some(value.as_str()),
                _ => None,
            })
            .collect();
        assert!(text.contains(&line));
        assert!(text.contains("second line"));
        assert!(
            templates < 8,
            "plain text must not create one element per word: {templates}"
        );
    }
}
