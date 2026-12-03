//! Whether the person is at this computer, from how long ago the OS last saw
//! input. This, not window focus, is what keeps their phone quiet.

use std::time::Duration;

/// Long enough to read a page without touching anything. What arrives inside
/// it after they walked off rings only here.
pub const AWAY_AFTER: Duration = Duration::from_secs(5 * 60);
/// How soon a return is noticed.
pub const RETURN_POLL: Duration = Duration::from_secs(5);
const SOONEST: Duration = Duration::from_secs(1);

/// Whether they are here, and how long until that is worth asking again.
/// Keeps `AppState::at_desk` to what the OS says; ends at once where it says nothing.
pub(crate) async fn keep(mut state: crate::store::Store<crate::state::AppState>) {
    use crate::store::prelude::*;
    while let Some(idle) = idle() {
        let (here, next) = read(idle);
        if state.peek().at_desk != Some(here) {
            state.write().at_desk = Some(here);
        }
        tokio::time::sleep(next).await;
    }
}

pub fn read(idle: Duration) -> (bool, Duration) {
    match AWAY_AFTER.checked_sub(idle) {
        Some(left) if !left.is_zero() => (true, left.max(SOONEST)),
        _ => (false, RETURN_POLL),
    }
}

/// `None` where the OS gives no answer, and focus stands in (`AppState::attending`).
#[cfg(target_os = "macos")]
pub fn idle() -> Option<Duration> {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: i32, event: u32) -> f64;
    }
    const COMBINED_SESSION: i32 = 0;
    const ANY_INPUT: u32 = !0;
    let seconds = unsafe { CGEventSourceSecondsSinceLastEventType(COMBINED_SESSION, ANY_INPUT) };
    Duration::try_from_secs_f64(seconds).ok()
}

#[cfg(target_os = "windows")]
pub fn idle() -> Option<Duration> {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    if !unsafe { GetLastInputInfo(&mut last) }.as_bool() {
        return None;
    }
    // Both read the same 32-bit tick counter, so the difference survives its wrap.
    let ticks = unsafe { GetTickCount() }.wrapping_sub(last.dwTime);
    Some(Duration::from_millis(ticks.into()))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn idle() -> Option<Duration> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_here_until_the_input_has_been_quiet_long_enough() {
        let secs = Duration::from_secs;
        for (idle, expected) in [
            (secs(0), (true, AWAY_AFTER)),
            (secs(60), (true, AWAY_AFTER - secs(60))),
            (AWAY_AFTER - Duration::from_millis(1), (true, SOONEST)),
            (AWAY_AFTER, (false, RETURN_POLL)),
            (secs(8 * 60 * 60), (false, RETURN_POLL)),
        ] {
            assert_eq!(read(idle), expected, "idle for {idle:?}");
        }
    }
}
