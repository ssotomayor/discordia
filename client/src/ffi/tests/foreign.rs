//! UniFFI's Kotlin side polls a Rust future from the coroutine's own thread
//! (`rust_future_poll`), and the waker only asks it to poll again: no Tokio there.

use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::Thread;

use super::*;

struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}

pub(super) fn block_on<F: Future>(future: F) -> F::Output {
    assert!(
        tokio::runtime::Handle::try_current().is_err(),
        "a foreign caller has no Tokio runtime"
    );
    let mut future = std::pin::pin!(future);
    let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    loop {
        if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
            return out;
        }
        std::thread::park();
    }
}

fn answers<T>(what: &str, answer: Answer<T>) {
    if let Err(CoreError::Failed { detail }) = answer {
        assert_ne!(detail, STOPPED, "{what} never reached the core");
    }
}

#[test]
fn every_file_of_the_surface_answers_a_caller_without_a_runtime() {
    let _one = locked(ONE_AT_A_TIME);
    let front = Front::start();
    let core = front.core.clone();
    let picture = picture_file(&front.dir, "pick.png", 40);
    std::thread::spawn(move || {
        answers("mod", block_on(core.guilds()));
        answers("account_card", block_on(core.blob_servers()));
        answers("agents", block_on(core.agents()));
        answers("apps", block_on(core.command_notes(Id::nil().to_string())));
        answers("calls", block_on(core.mic_volume()));
        answers("dms", block_on(core.dms()));
        answers("home", block_on(core.rendezvous_servers()));
        answers("media", block_on(core.stickers()));
        answers(
            "profile",
            block_on(core.crop_picture(
                picture.clone(),
                CropShape::Square,
                CropRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 1.0,
                },
            )),
        );
        answers("settings", block_on(core.general_settings()));
        answers("social", block_on(core.contacts()));
        answers("soundboard", block_on(core.soundboard()));
        answers("video", block_on(core.video()));
        answers("workspace", block_on(core.rail()));
        let nil = Id::nil().to_string();
        answers("bookmarks", block_on(core.bookmarks()));
        answers("chat_tools", block_on(core.file_limits(nil.clone())));
        answers("diagnostics", block_on(core.media_stats()));
        answers("discord_import", block_on(core.discord_import()));
        answers("events", block_on(core.guild_events(nil.clone())));
        answers("guild_settings", block_on(core.guild_settings(nil.clone())));
        answers("hub", block_on(core.guild_hub(String::new())));
        answers("jump", block_on(core.message_jump(nil.clone())));
        answers("streams", block_on(core.stream_audio()));
        answers("invites", block_on(core.guild_invite(nil.clone())));
        answers("mic", block_on(core.mic_test()));
        answers("polls", block_on(core.vote_poll(nil.clone(), 0)));
        answers("profile_editor", block_on(core.profile_editing()));
        answers("server_settings", block_on(core.server_settings()));
        answers("updates", block_on(core.updates()));
        // The three that once needed the caller's runtime.
        answers(
            "cached_media",
            block_on(core.cached_media("media:00.png".into())),
        );
        answers(
            "create_sticker",
            block_on(core.create_sticker(Id::nil().to_string(), "hi".into(), picture.clone())),
        );
        answers(
            "prepare_attachment",
            block_on(core.prepare_attachment(Id::nil().to_string(), picture, None, true)),
        );
        // Android's events: plain calls on its own threads, never waiting on the core.
        core.on_network_changed();
        core.on_app_visibility(true);
        on_app_visibility_changed(false);
        on_notification_settings_changed();
        on_dm_notification_opened("not a key".into(), "nor this".into());
        on_dm_action(DmAction {
            account: "not a key".into(),
            peer: "nor this".into(),
            reply: None,
        });
    })
    .join()
    .expect("a foreign caller's thread must not panic");
}
