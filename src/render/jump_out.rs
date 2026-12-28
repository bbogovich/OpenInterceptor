//! # A craft that jumps out
//!
//! While a craft's hyperdrive counts down (`flight: {jump_effect: {…}}`), shells of lightning
//! come out of its middle one after the other, each its own model that grows past it and
//! fades. Meanwhile the craft itself fades in and out, further out each time, until it is gone in
//! a flash as the countdown ends.
//!
//! Everything is worked out from one number: how long the drive has been running ([`clock`]). The
//! simulation knows nothing of the picture, and an aborted jump needs no tidying up.

use crate::content::rules::JumpEffect;

/// How long the drive has been running, seconds, as the picture counts it: it ends at `time`
/// together with the countdown, of which `left` seconds are left. A drive that takes longer (a
/// damaged one) shows nothing at first; one that is quicker starts in the middle.
pub fn clock(left: f32, time: f32) -> Option<f32> {
    let t = time - left;
    (t >= 0.0).then_some(t)
}

/// How much of the craft shows after `t` of `time` seconds, 1 to 0: waves that go deeper and
/// deeper. There are `n + ½` of them, so that the last one ends at the bottom, just in time.
pub fn shown(t: f32, time: f32, waves: f32) -> f32 {
    let x = (t / time.max(0.01)).clamp(0.0, 1.0);
    let depth = 0.35 + 0.65 * x;
    let wave = 0.5 - 0.5 * (x * (waves + 0.5) * std::f32::consts::TAU).cos();
    1.0 - depth * wave
}

/// The shell sent out at `from` seconds, `t` seconds after the drive was started: its size as a
/// share of the craft's, and its light, 0..1.
pub fn shell(e: &JumpEffect, from: f32, t: f32) -> Option<(f32, f32)> {
    let age = t - from;
    if age <= 0.0 || age >= e.grow + e.fade {
        return None;
    }
    let light = 1.0 - ((age - e.grow) / e.fade.max(0.01)).clamp(0.0, 1.0);
    Some(((age / e.grow.max(0.01)).min(1.0) * e.size, light))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn effect() -> JumpEffect {
        JumpEffect { shells: vec![0.0, 3.0, 6.0], grow: 4.0, fade: 1.0, size: 1.5, ..Default::default() }
    }

    #[test]
    fn a_shell_grows_and_then_fades() {
        let e = effect();
        assert_eq!(shell(&e, 3.0, 2.9), None, "not sent out yet");
        assert_eq!(shell(&e, 3.0, 5.0), Some((0.75, 1.0)));
        assert_eq!(shell(&e, 3.0, 7.0), Some((1.5, 1.0)), "full size after four seconds");
        assert_eq!(shell(&e, 3.0, 7.5), Some((1.5, 0.5)), "then it only fades");
        assert_eq!(shell(&e, 3.0, 8.0), None);
        // The last one is at its largest as the craft vanishes, and outlives it by its fading.
        assert_eq!(shell(&e, 6.0, 10.0), Some((1.5, 1.0)));
    }

    #[test]
    fn the_craft_fades_in_and_out_and_is_gone_at_the_end() {
        assert_eq!(shown(0.0, 10.0, 3.0), 1.0);
        assert!(shown(10.0, 10.0, 3.0) < 0.001);
        let seen: Vec<f32> = (0..=100).map(|i| shown(i as f32 * 0.1, 10.0, 3.0)).collect();
        let peaks = seen.windows(3).filter(|w| w[1] > w[0] && w[1] > w[2]).count();
        assert_eq!(peaks, 3, "it comes back three times");
    }

    #[test]
    fn the_picture_ends_with_the_countdown() {
        assert_eq!(clock(10.0, 10.0), Some(0.0));
        assert_eq!(clock(20.0, 10.0), None, "a damaged drive takes longer");
        assert_eq!(clock(3.0, 10.0), Some(7.0), "a quick one starts in the middle");
    }
}
