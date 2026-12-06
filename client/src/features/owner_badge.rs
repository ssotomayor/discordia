use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Only {
    ServerOwner,
    GuildOwner,
}

/// Marks a control only this server's operator, or only this guild's owner,
/// is shown. Its parent carries `dxf-only` so the badge has a corner to sit in.
#[component]
pub fn OnlyBadge(only: Only, #[props(default)] corner: bool) -> Element {
    let (icon, label) = match only {
        Only::ServerOwner => (super::icons::SCREEN, "Server owner only"),
        Only::GuildOwner => (super::icons::CROWN, "Guild owner only"),
    };
    let label = crate::i18n::text(label, &[]);
    rsx! {
        span {
            class: if corner { "dxf-only-badge dxf-only-corner" } else { "dxf-only-badge" },
            role: "img",
            aria_label: "{label}",
            "data-tip": "{label}",
            onclick: |e| {
                e.stop_propagation();
                e.prevent_default();
            },
            dangerous_inner_html: icon,
        }
    }
}
