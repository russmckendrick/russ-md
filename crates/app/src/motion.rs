//! How things move (the design document, section 9): for how long, and whether at all.
//!
//! Nothing else in the app asks macOS about Reduce Motion or decides how long a change
//! lasts on screen. With Reduce Motion on, slides, scales and drawn strokes become plain
//! fades of no more than [`FADE`] milliseconds.
//!
//! The test driver draws a frame only when it is asked for one, so a change that lasts a
//! tenth of a second is over before it can be looked at. A `driver` build therefore
//! takes two stand-ins, which a release build does not have:
//!
//! - `RUSSMD_DRIVER_SLOW_MOTION`, a whole number that every duration is multiplied by, so
//!   that the frames between the two ends of a change can be asked for.
//! - `RUSSMD_DRIVER_REDUCE_MOTION`, which makes the app move as it does with Reduce Motion
//!   on, without the system setting being touched.
//! - `RUSSMD_DRIVER_IN_FRONT`, which takes the driver's window, which is never in front,
//!   to be the one being used, so that images play in it.

use std::time::Duration;

use gpui_kit::Window;

use crate::system;

/// The longest a plain fade lasts with Reduce Motion on, in milliseconds.
pub const FADE: u64 = 80;

/// Whether movement is to be replaced by plain short fades: macOS Reduce Motion is on.
pub fn still() -> bool {
    stand_in::still() || system::reduce_motion()
}

/// Whether an image in this window may play: it is the window being used.
pub fn plays_in(window: &Window) -> bool {
    window.is_window_active() || stand_in::in_front()
}

/// How long a change the design gives `milliseconds` to lasts in this run.
pub fn lasting(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds.saturating_mul(stand_in::slowed()))
}

/// How long a change lasts: `moving` milliseconds, or [`FADE`] with Reduce Motion on.
pub fn moving(moving: u64) -> Duration {
    lasting(if still() { FADE.min(moving) } else { moving })
}

/// Traverse the same stroke backwards when reopening a task. This also
/// reverses the opacity of the whole tick with Reduce Motion.
pub fn tick_fraction(done: bool, progress: f32) -> f32 {
    if done { progress } else { 1. - progress }
}

/// The points of a tick that is `drawn` of the way to being whole, from 0 to 1, in a box
/// sixteen units on a side.
///
/// The whole tick is the one GPUI Kit's text view draws in a ticked task, so that the
/// drawn tick ends where the view's own stands: from (3.25, 8.25) down to (6.25, 11.25)
/// and up to (12.75, 4.25). It is drawn at an even pace along its length.
pub fn tick(drawn: f32) -> Vec<(f32, f32)> {
    const START: (f32, f32) = (3.25, 8.25);
    const CORNER: (f32, f32) = (6.25, 11.25);
    const END: (f32, f32) = (12.75, 4.25);
    let length = |from: (f32, f32), to: (f32, f32)| (to.0 - from.0).hypot(to.1 - from.1);
    let along = |from: (f32, f32), to: (f32, f32), part: f32| {
        (
            from.0 + (to.0 - from.0) * part,
            from.1 + (to.1 - from.1) * part,
        )
    };
    let (down, up) = (length(START, CORNER), length(CORNER, END));
    let reached = drawn.clamp(0., 1.) * (down + up);
    if reached <= down {
        vec![START, along(START, CORNER, reached / down)]
    } else {
        vec![START, CORNER, along(CORNER, END, (reached - down) / up)]
    }
}

#[cfg(feature = "driver")]
mod stand_in {
    use std::sync::OnceLock;

    pub fn still() -> bool {
        static STILL: OnceLock<bool> = OnceLock::new();
        *STILL.get_or_init(|| std::env::var_os("RUSSMD_DRIVER_REDUCE_MOTION").is_some())
    }

    pub fn in_front() -> bool {
        static IN_FRONT: OnceLock<bool> = OnceLock::new();
        *IN_FRONT.get_or_init(|| std::env::var_os("RUSSMD_DRIVER_IN_FRONT").is_some())
    }

    pub fn slowed() -> u64 {
        static SLOWED: OnceLock<u64> = OnceLock::new();
        *SLOWED.get_or_init(|| {
            std::env::var("RUSSMD_DRIVER_SLOW_MOTION")
                .ok()
                .and_then(|factor| factor.parse::<u64>().ok())
                .filter(|factor| (1..=1000).contains(factor))
                .unwrap_or(1)
        })
    }
}

#[cfg(not(feature = "driver"))]
mod stand_in {
    pub fn still() -> bool {
        false
    }

    pub fn in_front() -> bool {
        false
    }

    pub fn slowed() -> u64 {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 0.001 && (a.1 - b.1).abs() < 0.001
    }

    #[test]
    fn a_tick_starts_as_a_point_and_ends_as_the_whole_tick() {
        let start = tick(0.);
        assert_eq!(start.len(), 2);
        assert!(close(start[0], (3.25, 8.25)) && close(start[1], (3.25, 8.25)));

        let whole = tick(1.);
        assert_eq!(whole.len(), 3);
        assert!(close(whole[0], (3.25, 8.25)));
        assert!(close(whole[1], (6.25, 11.25)));
        assert!(close(whole[2], (12.75, 4.25)));

        // Out of range is the nearer end, not a tick drawn past its end.
        assert_eq!(tick(-1.), tick(0.));
        assert_eq!(tick(4.), tick(1.));
    }

    #[test]
    fn a_tick_is_drawn_down_its_short_stroke_first_and_then_up_its_long_one() {
        // The short stroke is a little under a third of the whole length.
        let early = tick(0.2);
        assert_eq!(early.len(), 2);
        assert!(early[1].0 > 3.25 && early[1].0 < 6.25);
        assert!(early[1].1 > 8.25 && early[1].1 < 11.25);

        let late = tick(0.8);
        assert_eq!(late.len(), 3);
        assert!(close(late[1], (6.25, 11.25)));
        assert!(late[2].0 > 6.25 && late[2].0 < 12.75);
        assert!(late[2].1 < 11.25 && late[2].1 > 4.25);

        // It never goes backwards.
        let mut last = 0.;
        for step in 0..=20 {
            let points = tick(step as f32 / 20.);
            let end = points[points.len() - 1];
            assert!(end.0 >= last);
            last = end.0;
        }
    }

    #[test]
    fn a_duration_is_the_design_s_own_unless_motion_is_reduced() {
        // No stand-in is set while the tests run, and they do not depend on how this
        // Mac is set: whichever it is, a fade is never longer than the change it replaces.
        assert_eq!(lasting(120), Duration::from_millis(120));
        assert!(moving(120) <= Duration::from_millis(120));
        assert!(moving(40) <= Duration::from_millis(40));
    }
}
