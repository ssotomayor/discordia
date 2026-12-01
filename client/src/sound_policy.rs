use std::sync::atomic::{AtomicU32, Ordering};

pub(crate) const NAMES: [&str; 27] = [
    "disconnect",
    "watch-start",
    "watch-stop",
    "notify",
    "dm",
    "connect",
    "server-disconnect",
    "peer-join",
    "peer-leave",
    "stream-start",
    "stream-stop",
    "peer-stream-start",
    "peer-stream-stop",
    "mute",
    "unmute",
    "call-incoming",
    "call-outgoing",
    "call-connected",
    "call-ended",
    "deafen",
    "undeafen",
    "viewer-join",
    "viewer-leave",
    "camera-watch-start",
    "camera-watch-stop",
    "camera-viewer-join",
    "camera-viewer-leave",
];

pub(crate) const DND: u32 = 1 << 31;
pub(crate) static SOUND_POLICY: AtomicU32 = AtomicU32::new(0);
pub(crate) static SOUND_VOLUME: AtomicU32 = AtomicU32::new(70);

pub fn configure_policy(dnd: bool) {
    SOUND_POLICY.store(if dnd { DND } else { 0 }, Ordering::Relaxed);
}

pub fn sound_enabled(name: &str) -> bool {
    if SOUND_VOLUME.load(Ordering::Relaxed) == 0 {
        return false;
    }
    NAMES
        .iter()
        .position(|candidate| *candidate == name)
        .is_some_and(|index| Sound(index).allowed(SOUND_POLICY.load(Ordering::Relaxed)))
}

#[derive(Clone, Copy)]
pub(crate) struct Sound(pub(crate) usize);

impl Sound {
    pub(crate) fn allowed(self, policy: u32) -> bool {
        let passive = matches!(
            NAMES.get(self.0).copied(),
            Some(
                "notify"
                    | "dm"
                    | "peer-join"
                    | "peer-leave"
                    | "peer-stream-start"
                    | "peer-stream-stop"
                    | "call-incoming"
                    | "viewer-join"
                    | "viewer-leave"
                    | "camera-viewer-join"
                    | "camera-viewer-leave"
            )
        );
        !(passive && policy & DND != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_volume_policy_keeps_all_events_and_dnd_keeps_local_feedback() {
        for index in 0..NAMES.len() {
            assert!(Sound(index).allowed(0));
        }
        for name in [
            "notify",
            "dm",
            "call-incoming",
            "peer-join",
            "peer-leave",
            "viewer-join",
            "viewer-leave",
            "peer-stream-start",
        ] {
            let index = NAMES
                .iter()
                .position(|candidate| *candidate == name)
                .unwrap();
            assert!(!Sound(index).allowed(DND), "{name}");
        }
        for name in [
            "mute",
            "unmute",
            "deafen",
            "undeafen",
            "call-outgoing",
            "call-connected",
            "call-ended",
            "watch-start",
            "stream-start",
            "disconnect",
        ] {
            let index = NAMES
                .iter()
                .position(|candidate| *candidate == name)
                .unwrap();
            assert!(Sound(index).allowed(DND), "{name}");
        }
    }
}
