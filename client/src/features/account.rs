use dioxus::prelude::*;

use crate::identity::Identity;
use crate::protocol::Id;
use crate::session::SavedSession;
use crate::settings::ClientSettings;
use crate::state::{AppState, ServerSession, SessionParams};

#[derive(Clone, Copy)]
pub(super) struct RenameAccount(pub Callback<String, Result<(), String>>);

pub(super) fn use_account_state(settings: Signal<ClientSettings>) -> Signal<AppState> {
    // Social reads this from another VirtualDom; ROOT ownership avoids hoisting warnings.
    let state =
        use_hook(move || Signal::new_in_scope(initial_state(&settings.peek()), ScopeId::ROOT));
    use_drop(move || state.manually_drop());
    state
}

/// The push relay watches the same relays the Nostr service dials, or misses DMs.
pub(crate) fn dm_relays(saved: &ClientSettings) -> Vec<String> {
    if saved.dm_relays.is_empty() {
        crate::nostr::relay::DEFAULT_RELAYS
            .iter()
            .map(|url| (*url).to_string())
            .collect()
    } else {
        saved.dm_relays.clone()
    }
}

fn initial_state(saved: &ClientSettings) -> AppState {
    let mut s = AppState::empty();
    s.show_mobile_presence = saved.show_mobile_presence;
    s.last_text_channels = saved.last_text_channels.clone();
    s.dm_cleared_at = saved.dm_cleared_at.iter().cloned().collect();
    s.dm_read_at = saved.dm_read_at.iter().cloned().collect();
    s.channel_read_at = saved.channel_read_at.clone();
    s.dm_clock_offset = saved.dm_clock_offset.iter().cloned().collect();
    for (peer, choice) in crate::dm_standing::choices_from(&saved.dm_accepted, &saved.dm_ignored) {
        s.choose_dm(&peer, Some(choice));
    }
    s.dm_deleted_ids = saved.dm_deleted_ids.iter().cloned().collect();
    s.mutes = crate::nostr::nip51::MuteList::from_pubkeys(saved.dm_blocked.iter().cloned());
    s.saved_emoji = saved.saved_emoji.clone();
    s.muted_channels = saved.muted_channels.iter().copied().collect();
    s.muted_guilds = saved.muted_guilds.iter().copied().collect();
    s.mic_sensitivity = saved.mic_sensitivity.clamp(1, 1000);
    s.mic_volume = saved.mic_volume.min(200);
    s.mic_processing = saved.mic_processing;
    s.auto_gain_control = saved.auto_gain_control;
    s.noise_cancellation = saved.noise_cancellation;
    s.bypass_system_audio_processing =
        saved.bypass_system_audio_processing && crate::rawmic::supported();
    s.denoise_atten_lim_db = saved.denoise_atten_lim_db.clamp(
        crate::features::voice::DENOISE_ATTEN_LIM_DB_MIN,
        crate::features::voice::DENOISE_ATTEN_LIM_DB_MAX,
    );
    s.selected_input_device = saved.selected_input_device.clone();
    s.selected_output_device = saved.selected_output_device.clone();
    s.user_volumes = saved.user_volumes.iter().cloned().collect();
    s.user_muted = saved.user_muted.iter().cloned().collect();
    s.stream_volumes = saved.stream_volumes.iter().cloned().collect();
    s.stream_muted = saved.stream_muted.iter().cloned().collect();
    s.voice_bitrate_kbps = crate::settings::normalize_voice_bitrate(saved.voice_bitrate_kbps);
    s.soundboard_volume = saved.soundboard_volume.min(100) as u32;
    s
}

#[component]
pub fn AccountView(
    identity: Identity,
    session: Option<SessionParams>,
    error: Option<String>,
    last_session: Option<SavedSession>,
    on_connect: EventHandler<SessionParams>,
    on_disconnect: EventHandler<String>,
    on_rename: Callback<String, Result<(), String>>,
    on_sign_out: EventHandler<()>,
) -> Element {
    let settings = use_context::<Signal<ClientSettings>>();
    let mut state = use_account_state(settings);
    use_hook(|| {
        let owner = identity.pubkey.clone();
        if let Some(profile) = crate::profile::load(&owner) {
            state.write().note_account_profile(owner, profile);
        }
    });
    crate::profile::use_avatar_recovery(state, identity.pubkey.clone());
    crate::bookmarks::use_bookmarks(&identity, state);
    crate::voice_handoff::use_bridge();
    let quit_window = crate::platform::use_window();
    let window_id = quit_window.window.id();
    crate::platform::use_wry_event_handler(move |event, _| {
        use crate::platform::tao::event::{Event, WindowEvent};
        if let Event::WindowEvent {
            window_id: id,
            event: WindowEvent::CloseRequested,
            ..
        } = event
            && *id == window_id
        {
            let mut s = state.write();
            s.image_viewer = None;
            s.emoji_images.clear();
            s.evict_inactive_dm_images(None);
        }
    });
    let nostr = use_hook(|| {
        let relays = dm_relays(&settings.peek());
        crate::nostr::service::spawn_nostr(identity.clone(), relays, state, settings)
    });
    provide_context(state);
    let rename_owner = identity.pubkey.clone();
    let rename_nostr = nostr.clone();
    let rename = use_callback(move |name: String| {
        let name = crate::protocol::canonical_username(&name);
        let local =
            crate::profile::save_name(&rename_owner, &name, chrono::Utc::now().timestamp_millis())?;
        on_rename.call(name)?;
        rename_nostr.send(crate::nostr::service::NostrCmd::PublishProfile(local));
        Ok(())
    });
    provide_context(RenameAccount(rename));
    // Another device's newer rename lands in the synced profile. It goes
    // through the unstamped rename, so adopting it does not republish it as ours.
    let adopt_owner = identity.pubkey.clone();
    let synced_at = use_memo(move || state.read().profile_synced_at);
    use_effect(use_reactive((&identity.display_name,), move |(current,)| {
        synced_at();
        if let Some(name) = crate::profile::load(&adopt_owner).and_then(|p| p.name)
            && name != current
            && let Err(e) = on_rename.call(name)
        {
            tracing::warn!(error = %e, "synced account name not applied");
        }
    }));
    provide_context(nostr.clone());
    provide_context(crate::agents::use_agents(
        identity.pubkey.clone(),
        identity.display_name.clone(),
        state,
        settings,
    ));
    let name_nostr = nostr.clone();
    use_effect(use_reactive((&identity.display_name,), move |(name,)| {
        name_nostr.send(crate::nostr::service::NostrCmd::PublishName(name));
    }));
    provide_context(identity.clone());
    let (invite_connector, invite_receiver) = use_hook(|| {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        (
            super::voice_invite::VoiceInviteConnector(tx),
            std::rc::Rc::new(std::cell::RefCell::new(Some(rx))),
        )
    });
    provide_context(invite_connector);
    let invite_identity = use_memo(use_reactive((&identity,), |(identity,)| identity));
    use_future(move || {
        let receiver = invite_receiver.borrow_mut().take();
        async move {
            let Some(mut receiver) = receiver else { return };
            while let Some((server, invite)) = receiver.recv().await {
                if super::voice_invite::prepare_home_invite(&mut state.write(), invite) {
                    on_connect.call(SessionParams {
                        mode: server.mode,
                        identity: invite_identity.peek().clone(),
                    });
                } else {
                    state.write().error_toast = Some(crate::i18n::text(
                        "Could not start the server connection.",
                        &[],
                    ));
                }
            }
        }
    });
    #[cfg(any(target_os = "android", target_os = "windows"))]
    crate::dm_notifications::use_notifications(state, identity.pubkey.clone());
    #[cfg(target_os = "android")]
    crate::call_notifications::use_controls(state, nostr.clone());
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        crate::app_badge::use_foreground(state);
        crate::app_badge::use_badge(state);
    }
    let updates = try_consume_context::<crate::update::Updates>();
    let mut update_request = use_signal(|| {
        updates
            .map(|updates| *updates.open_request.peek())
            .unwrap_or(0)
    });
    use_drop(move || {
        if let Some(mut updates) = updates {
            updates.state.write().in_call = false;
        }
    });
    let quitting = try_consume_context::<crate::app::QuitRequest>();
    let quit_nostr = nostr.clone();
    use_effect(move || {
        if quitting.is_some_and(|request| request.requested()) && state.read().dm_call.is_some() {
            quit_nostr.send(crate::nostr::service::NostrCmd::Call(
                super::dm_call::Action::End,
            ));
        }
    });
    use_effect(move || {
        if let Some(mut updates) = updates {
            let current = state.read();
            let in_call = current.dm_call.is_some()
                || matches!(
                    current.voice.phase(),
                    crate::state::VoicePhase::Connecting | crate::state::VoicePhase::Connected
                );
            if updates.state.peek().in_call != in_call {
                updates.state.write().in_call = in_call;
            }
        }
    });
    use_effect(move || {
        if let Some(updates) = updates {
            let request = *updates.open_request.read();
            if request != *update_request.peek() {
                update_request.set(request);
                state.write().audio_settings = true;
            }
        }
    });
    crate::state::use_dm_read_persistence(state);
    crate::state::use_channel_read_persistence(state);
    let read_sync = use_memo(move || {
        let current = state.read();
        (
            current.read_marks_revision,
            current.app_foreground,
            quitting.is_some_and(|request| request.requested()),
        )
    });
    let read_nostr = nostr.clone();
    use_effect(move || {
        let (_, foreground, quitting) = read_sync();
        read_nostr.send(crate::nostr::service::NostrCmd::ReadMarksChanged {
            flush: !foreground || quitting,
        });
    });
    crate::channel_selection::use_persistence(state);
    crate::left_off::use_left_off(state, &identity);
    crate::state::use_dm_clock_persistence(state);
    crate::state::use_dm_standing_persistence(state);
    crate::push::peers::use_push_peers(state, identity.pubkey.clone());
    super::push::use_device(&identity, settings);
    super::push::use_desk(state);
    super::push::use_dm_attention(state, &identity);
    super::push::use_mention_taps(
        state,
        identity.pubkey.clone(),
        invite_identity,
        session.is_none(),
        on_connect,
    );
    crate::state::use_saved_emoji_persistence(state);
    crate::state::use_volume_persistence(state);
    let mut fallback = use_signal(|| None::<Fallback>);
    // Armed by a switch, disarmed once the new server lets us in: only a server
    // that never did is undone.
    let admitted = use_memo(move || state.read().server_session() == ServerSession::Live);
    use_effect(move || {
        if admitted() && fallback.peek().is_some() {
            fallback.set(None);
        }
    });
    rsx! {
        super::sounds::MessageSounds {}
        super::dm_call::CallAlert {}
        if let Some(params) = session {
            for params in std::iter::once(params) {
                super::workspace::WorkspaceView {
                    key: "{crate::app::session_key(&params)}",
                    params: params.clone(),
                    display_name: identity.display_name.clone(),
                    on_disconnect: move |reason: String| {
                        let got_in = fallback
                            .peek()
                            .as_ref()
                            .is_some_and(|back| state.peek().readies != back.readies);
                        state.write().clear_server_session();
                        if let Some(back) = undo_switch(fallback.take(), got_in, &reason) {
                            let why = reason.split("\n\n").next().unwrap_or(&reason).trim().to_string();
                            let mut s = state.write();
                            s.open_guild_on_ready = back.guild;
                            s.error_toast = Some(format!("Couldn't get into {}: {why}. You're back where you were.", back.target));
                            drop(s);
                            on_connect.call(back.params);
                            return;
                        }
                        state.write().mention_tap = None;
                        on_disconnect.call(reason);
                    },
                    on_switch: move |target: super::server_rail::Switch| {
                        let here = state.peek().selected_guild;
                        fallback.set(Some(Fallback {
                            params: params.clone(),
                            guild: here,
                            target: target.server.label(),
                            readies: state.peek().readies,
                        }));
                        state.write().prepare_server_switch(target.guild, target.voice_invite);
                        on_connect.call(SessionParams {
                            mode: target.server.mode,
                            identity: params.identity.clone(),
                        });
                    },
                }
            }
        } else {
            super::home::HomeView { identity: identity.clone(), error, last_session, on_connect,
                on_rename: move |name| {
                    if let Err(message) = rename.call(name) {
                        state.write().error_toast = Some(message);
                    }
                },
                on_sign_out: move |_| {
                    super::push::sign_out(identity.clone());
                    on_sign_out.call(());
                },
            }
        }
    }
}

/// Where a switch from the server rail came from, to go back to if the
/// server it went to never lets this client in.
struct Fallback {
    params: SessionParams,
    guild: Option<Id>,
    target: String,
    /// `AppState::readies` at the switch: only a Ready after it says the new server let us in.
    readies: u64,
}

/// Only a server that never let this client in is undone. An empty reason is
/// a leave someone asked for, which goes home like any other.
fn undo_switch<T>(back: Option<T>, got_in: bool, reason: &str) -> Option<T> {
    back.filter(|_| !got_in && !reason.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_check::Checked;
    use crate::state::ConnectionStatus;

    #[test]
    fn a_switch_is_undone_only_when_the_new_server_never_let_us_in() {
        assert_eq!(undo_switch(Some(()), false, "no answer"), Some(()));
        assert_eq!(undo_switch(Some(()), true, "connection closed"), None);
        assert_eq!(undo_switch(Some(()), false, ""), None);
        assert_eq!(undo_switch(None::<()>, false, "no answer"), None);
    }
    use crate::features::dm_call::{CallView, Phase};
    use crate::state::DmInfo;
    use std::{cell::RefCell, rc::Rc};

    /// What Accept, Ignore and Block leave in the settings file must hold
    /// before the relays replay, or the next launch reshuffles the lists.
    #[test]
    fn request_decisions_survive_a_restart() {
        let saved = ClientSettings {
            dm_accepted: vec!["accepted".into()],
            dm_ignored: vec!["ignored".into()],
            dm_blocked: vec!["blocked".into()],
            ..Default::default()
        };
        let state = initial_state(&saved);
        use crate::state::DmStanding::*;
        assert_eq!(state.dm_standing("accepted"), Inbox);
        assert_eq!(state.dm_standing("ignored"), Ignored);
        assert_eq!(state.dm_standing("blocked"), Blocked);
        assert_eq!(state.dm_standing("anyone"), Request);
    }

    #[test]
    fn preferences_are_restored_before_account_services_start() {
        let saved = ClientSettings {
            mic_volume: 160,
            mic_sensitivity: 42,
            selected_input_device: Some("Microphone".into()),
            user_volumes: vec![("peer".into(), 180)],
            dm_read_at: vec![("peer".into(), 123)],
            last_text_channels: vec![crate::channel_selection::RememberedTextChannel {
                server: "server".into(),
                guild_id: Id::new_v4(),
                channel_id: Id::new_v4(),
            }],
            ..Default::default()
        };
        let state = initial_state(&saved);
        assert_eq!(state.mic_volume, 160);
        assert_eq!(state.mic_sensitivity, 42);
        assert_eq!(state.selected_input_device, saved.selected_input_device);
        assert_eq!(state.user_volumes["peer"], 180);
        assert_eq!(state.dm_read_at["peer"], 123);
        assert_eq!(state.last_text_channels, saved.last_text_channels);
    }

    type Export = Rc<RefCell<Option<(Signal<AppState>, Signal<u8>)>>>;

    #[allow(non_snake_case)]
    fn Child() -> Element {
        let state = crate::state::use_app_state();
        assert!(state.read().dm_call.is_some());
        rsx! { div {} }
    }

    #[test]
    fn account_state_survives_keyed_view_changes_and_server_cleanup() {
        let exported: Export = Rc::new(RefCell::new(None));
        let mut dom = VirtualDom::new_with_props(
            |export: Export| {
                let settings = use_signal(ClientSettings::default);
                let mut state = use_account_state(settings);
                let stage = use_signal(|| 0u8);
                use_hook(|| {
                    let mut s = state.write();
                    s.dm_call = Some(CallView {
                        call_id: uuid::Uuid::new_v4(),
                        peer: "peer".into(),
                        phase: Phase::Connected,
                        microphone_error: None,
                    });
                    s.voice.force_mute(true, true);
                    s.mic_volume = 170;
                    let id = crate::protocol::Id::new_v4();
                    s.dms.push(DmInfo {
                        channel_id: id,
                        other_pubkey: "peer".into(),
                    });
                    s.selected_channel = Some(id);
                    s.messages.insert(id, Vec::new());
                });
                provide_context(state);
                *export.borrow_mut() = Some((state, stage));
                rsx! { for key in std::iter::once(stage()) { Child { key: "{key}" } } }
            },
            exported.clone(),
        );
        dom.rebuild_checked();
        let (mut state, mut stage) = exported.borrow().unwrap();
        for next in 1..=3 {
            state.write().status = ConnectionStatus::Ready;
            state
                .write()
                .messages
                .insert(crate::protocol::Id::new_v4(), Vec::new());
            state.write().clear_server_session();
            stage.set(next);
            dom.render_checked();
            assert!(exported.borrow().unwrap().0 == state);
            let s = state.read();
            assert_eq!(s.dm_call.as_ref().unwrap().phase, Phase::Connected);
            assert!(s.voice.muted() && s.voice.deafened());
            assert_eq!(s.mic_volume, 170);
            assert_eq!(s.messages.len(), 1);
            assert!(s.dm_mode);
            assert_eq!(s.status, ConnectionStatus::Disconnected);
        }
    }
}
