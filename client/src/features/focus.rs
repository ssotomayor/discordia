//! Keyboard focus for dialogs and menus: kept inside while open, handed back
//! to whatever opened them when they close.

use dioxus::prelude::*;

/// Called before a dialog or menu takes focus; a stack, because a menu can open a dialog.
pub(crate) fn remember_opener() {
    document::eval(
        "(window.__dxfOpeners = window.__dxfOpeners || []).push(document.activeElement);",
    );
}

pub(crate) fn restore_opener() {
    document::eval(
        "const o = (window.__dxfOpeners || []).pop(); if (o && o.isConnected && o.focus) o.focus();",
    );
}

const FOCUSABLE: &str = "button:not(:disabled),input:not(:disabled),select:not(:disabled),textarea:not(:disabled),a[href],summary,[tabindex]:not([tabindex=\"-1\"])";

/// Moves focus to the next (or previous) focusable inside `id`, wrapping.
pub(crate) fn cycle(id: &str, back: bool) {
    cycle_matching(id, back, FOCUSABLE);
}

/// Arrow keys in a menu walk its items only.
pub(crate) fn cycle_items(id: &str, back: bool) {
    cycle_matching(id, back, ".dxf-menu-item:not(:disabled),.dxf-swatch");
}

fn cycle_matching(id: &str, back: bool, selector: &str) {
    let id = serde_json::to_string(id).unwrap_or_default();
    let selector = serde_json::to_string(selector).unwrap_or_default();
    let step = if back { -1 } else { 1 };
    document::eval(&format!(
        "const p=document.getElementById({id});if(p){{const a=[...p.querySelectorAll({selector})].filter(e=>e.offsetParent!==null);if(a.length){{const i=a.indexOf(document.activeElement);a[i<0?({step}<0?a.length-1:0):(i+{step}+a.length)%a.length].focus();}}}}"
    ));
}

pub(crate) fn focus_first(id: &str) {
    let id = serde_json::to_string(id).unwrap_or_default();
    let selector = serde_json::to_string(FOCUSABLE).unwrap_or_default();
    document::eval(&format!(
        "requestAnimationFrame(()=>{{const p=document.getElementById({id});const e=p&&p.querySelector({selector});if(e)e.focus();}});"
    ));
}

/// Tab stays inside `id`. Answers whether the key was Escape, which the caller closes on.
pub(crate) fn trap(event: &KeyboardEvent, id: &str) -> bool {
    match event.key() {
        Key::Escape => {
            event.prevent_default();
            event.stop_propagation();
            true
        }
        Key::Tab => {
            event.prevent_default();
            event.stop_propagation();
            cycle(id, event.modifiers().shift());
            false
        }
        _ => false,
    }
}

/// A menu: Tab and the arrow keys walk its items, Escape closes it.
pub(crate) fn menu_keys(event: &KeyboardEvent, id: &str) -> bool {
    match event.key() {
        Key::ArrowDown | Key::ArrowUp => {
            event.prevent_default();
            cycle_items(id, event.key() == Key::ArrowUp);
            false
        }
        _ => trap(event, id),
    }
}
