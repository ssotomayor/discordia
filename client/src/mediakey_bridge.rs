use dioxus::prelude::*;

use super::*;
use crate::state::{use_app_state, use_gateway};

#[component]
pub fn MediaKeyBridge() -> Element {
    let state = use_app_state();
    let gateway = use_gateway();

    let rekey_gateway = gateway.clone();
    use_effect(move || rekey_if_pending(state, &rekey_gateway));

    let roster = use_memo(move || roster(&state.read()));

    let send = gateway.clone();
    use_effect(move || distribute(state, roster(), &send));

    rsx! { Fragment {} }
}
