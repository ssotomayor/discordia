use dioxus::prelude::*;

use super::workspace::MobileTab;
use crate::state::use_app_state;

type Selection = (bool, Option<crate::protocol::Id>);

/// Whether a new selection turns the phone to the chat. Not on entry, where preselecting
/// a DM must leave the list showing, and not for the channel a guild pick brought with it.
fn opens_chat(
    previous: Selection,
    current: Selection,
    rail_pick: Option<crate::protocol::Id>,
) -> bool {
    previous.1.is_some() && previous.0 == current.0 && current.1.is_some() && rail_pick != current.1
}

#[component]
fn MobilePanel(active: bool, name: &'static str, children: Element) -> Element {
    // Retaining layout keeps the chat virtualizer's viewport and scroll anchor valid.
    // The chat scroller sets visibility:visible itself, overriding inherited visibility.
    let style = if active {
        ""
    } else {
        "visibility:hidden;opacity:0;pointer-events:none"
    };
    rsx! {
        div {
            class: "absolute inset-0 min-w-0 min-h-0 overflow-hidden",
            style,
            "data-mobile-panel": name,
            "inert": (!active).then_some(""),
            aria_hidden: "{!active}",
            {children}
        }
    }
}

fn tab_index(tab: MobileTab) -> u8 {
    match tab {
        MobileTab::Channels => 0,
        MobileTab::Chat => 1,
        MobileTab::Members => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_check::Checked;
    use dioxus::core::{AttributeValue, Mutation};
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    #[derive(Default, PartialEq)]
    struct Counts {
        mounts: Cell<usize>,
        drops: Cell<usize>,
    }

    type Export<T> = Rc<RefCell<Option<Signal<T>>>>;

    #[test]
    fn a_channel_picked_opens_the_chat_and_a_guild_picked_shows_its_channels() {
        let (a, b) = (crate::protocol::Id::new_v4(), crate::protocol::Id::new_v4());
        let guild = |channel| (false, channel);
        let dm = |channel| (true, channel);
        let table = [
            (guild(Some(a)), guild(Some(b)), None, true),
            (guild(Some(a)), guild(Some(b)), Some(b), false),
            // A pick that changed nothing must not swallow a later selection from elsewhere.
            (guild(Some(a)), guild(Some(b)), Some(a), true),
            (guild(None), guild(Some(a)), None, false),
            (guild(Some(a)), guild(None), None, false),
            (guild(Some(a)), dm(Some(b)), None, false),
            (dm(Some(a)), dm(Some(b)), None, true),
        ];
        for (previous, current, pick, expected) in table {
            assert_eq!(
                opens_chat(previous, current, pick),
                expected,
                "{previous:?} -> {current:?} with {pick:?}"
            );
        }
    }

    #[component]
    fn DraftEditor(counts: Rc<Counts>, export: Export<String>) -> Element {
        let draft = use_signal(|| String::from("unsent draft"));
        *export.borrow_mut() = Some(draft);
        use_hook({
            let counts = counts.clone();
            move || counts.mounts.set(counts.mounts.get() + 1)
        });
        use_drop(move || counts.drops.set(counts.drops.get() + 1));
        rsx! { div { "{draft}" } }
    }

    fn panel_fixture(
        (active_export, draft_export, counts): (Export<bool>, Export<String>, Rc<Counts>),
    ) -> Element {
        let active = use_signal(|| true);
        *active_export.borrow_mut() = Some(active);
        rsx! { MobilePanel { active: active(), name: "chat",
            DraftEditor { counts, export: draft_export }
        } }
    }

    #[test]
    fn tab_switches_retain_editor_state_and_disable_the_hidden_panel() {
        let active_export = Export::default();
        let draft_export = Export::default();
        let counts = Rc::new(Counts::default());
        let mut dom = VirtualDom::new_with_props(
            panel_fixture,
            (active_export.clone(), draft_export.clone(), counts.clone()),
        );
        dom.rebuild_checked();
        let mut active = active_export.borrow().unwrap();
        let mut draft = draft_export.borrow().unwrap();
        draft.set("keep this draft".into());
        dom.render_checked();
        for _ in 0..10 {
            active.set(false);
            let hidden = dom.render_checked();
            assert!(hidden.edits.iter().any(|edit| matches!(edit,
                Mutation::SetAttribute { name: "style", value: AttributeValue::Text(value), .. } if value.contains("opacity:0")
            )));
            assert!(hidden.edits.iter().any(|edit| matches!(edit,
                Mutation::SetAttribute { name: "inert", value: AttributeValue::Text(value), .. } if value.is_empty()
            )));
            active.set(true);
            dom.render_checked();
            assert_eq!(counts.mounts.get(), 1);
            assert_eq!(counts.drops.get(), 0);
            assert_eq!(&*draft.read(), "keep this draft");
        }
        drop(dom);
        assert_eq!(counts.drops.get(), 1);
    }
}

#[component]
pub(super) fn MobileWorkspace(mut activities_open: Signal<bool>) -> Element {
    let state = use_app_state();
    let mut tab = use_signal(|| MobileTab::Channels);
    let browsing = use_memo(move || state.read().browsing_server.clone());
    use_effect(move || {
        if browsing().is_some() {
            tab.set(MobileTab::Chat);
        }
    });
    use_context_provider(move || tab);
    let mut rail_pick = use_signal(|| None::<crate::protocol::Id>);
    use_context_provider(move || super::workspace::RailPick(rail_pick));
    let selected_channel = use_memo(move || {
        let state = state.read();
        (state.dm_mode, state.selected_channel)
    });
    let mut previous_channel = use_signal(|| *selected_channel.peek());
    use_effect(move || {
        let current = selected_channel();
        if current != *previous_channel.peek() {
            let open_chat = opens_chat(*previous_channel.peek(), current, *rail_pick.peek());
            previous_channel.set(current);
            if rail_pick.peek().is_some() {
                rail_pick.set(None);
            }
            if open_chat {
                tab.set(MobileTab::Chat);
            }
        }
    });
    let current = tab();
    rsx! {
        div { class: "dxf-mobile-workspace flex-1 min-h-0 min-w-0 flex flex-col h-full w-full overflow-hidden",
            div { class: "flex-1 min-h-0 w-full overflow-hidden relative",
                "data-mobile-tab": "{tab_index(current)}",
                "data-mobile-dm": "{state.read().dm_mode}",
                MobilePanel { active: current == MobileTab::Channels, name: "channels",
                    div { class: "flex h-full w-full overflow-hidden bg-[var(--bg)]",
                        div { class: "dxf-mobile-server-column w-16 shrink-0 h-full border-r border-[var(--border)] overflow-y-auto flex flex-col items-center py-2",
                            super::guilds::GuildsSidebar {}
                        }
                        div { class: "flex-1 min-w-0 h-full overflow-hidden bg-[var(--panel-solid)]",
                            super::channels::ChannelsColumn {}
                        }
                    }
                }
                MobilePanel { active: current == MobileTab::Chat, name: "chat",
                    div { class: "flex flex-col h-full w-full overflow-hidden bg-[var(--bg)]",
                        if current == MobileTab::Chat {
                            super::screenshare::ScreenWatchWindow {}
                        }
                        div { class: "flex-1 min-h-0 h-full flex flex-col overflow-hidden",
                            super::connections::ChatPanel {}
                        }
                    }
                }
                MobilePanel { active: current == MobileTab::Members, name: "members",
                    if current == MobileTab::Members {
                    div { class: "h-full flex flex-col overflow-hidden bg-[var(--panel-solid)]",
                        div { class: "h-11 px-3 flex items-center border-b border-[var(--border)] shrink-0",
                            button { class: "text-xs text-[var(--accent-strong)] dxf-touch-target",
                                onclick: move |_| tab.set(MobileTab::Chat),
                                "← ", {crate::i18n::text("Back to chat", &[])}
                            }
                        }
                        div { class: "flex-1 min-h-0 overflow-y-auto", super::members::MembersPanel {} }
                    }
                    }
                }
            }
            div {
                class: "dxf-mobile-nav shrink-0 flex items-stretch justify-around border-t border-[var(--border)] bg-[var(--panel2)] z-30 select-none",
                style: "padding-bottom: var(--safe-bottom); height: calc(56px + var(--safe-bottom));",
                for (next, icon, label) in [(MobileTab::Channels, super::icons::CHANNEL_LIST, "Channels"), (MobileTab::Chat, super::icons::CHAT, "Chat"), (MobileTab::Members, super::icons::USERS, if state.read().dm_mode { "Profile" } else { "Members" })] {
                    button {
                        key: "{next:?}",
                        class: if current == next {
                            "flex-1 flex flex-col items-center justify-center text-xs text-[var(--accent-strong)] font-semibold"
                        } else {
                            "flex-1 flex flex-col items-center justify-center text-xs text-[var(--text-muted)]"
                        },
                        aria_pressed: "{current == next}",
                        onclick: move |_| {
                            if *tab.peek() != next { tab.set(next); }
                        },
                        span { class: "dxf-mobile-nav-icon", aria_hidden: "true", dangerous_inner_html: icon }
                        span { class: "text-[10px] tracking-tight", {crate::i18n::text(label, &[])} }
                    }
                }
                button {
                    class: "flex-1 flex flex-col items-center justify-center text-xs text-[var(--text-muted)]",
                    onclick: move |_| activities_open.set(true),
                    aria_expanded: activities_open(),
                    span { class: "dxf-mobile-nav-icon", aria_hidden: "true", dangerous_inner_html: super::icons::DICES }
                    span { class: "text-[10px] tracking-tight", {crate::i18n::text("Activities", &[])} }
                }
            }
        }
    }
}
