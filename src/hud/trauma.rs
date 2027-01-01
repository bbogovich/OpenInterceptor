//! # What the pilot feels of a hit
//!
//! The simulation says *that* the craft was hit; this module decides what the pilot notices of
//! it: how far the view is thrown about, how bad the static on the instruments is, how the
//! needles jump, and from which side a flash comes. It also says how far the hull's state has
//! broken each instrument. It is plain arithmetic without any drawing, so it can be tested;
//! [`super::draw`] and the flight screen paint what it says.
//!
//! The strength of a blow is kept as one number between 0 and 1 (games call it *trauma*): each
//! hit adds to it and it dies away steadily. Everything else is worked out from that number, so
//! ten small hits in a row feel like one long rough passage and never add up without end.

use crate::content::rules::HitRules;
use glam::{Quat, Vec2, Vec3};

/// The light of a hit at the window's edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flash {
    /// Where it came from as seen by the pilot: x to the right, y up; (0, 0) = dead astern or
    /// ahead, which lights every edge.
    pub side: Vec2,
    /// The shields took it.
    pub shield: bool,
    /// How bright it still is, 0 to 1.
    pub light: f32,
}

/// The state of one pilot's senses.
#[derive(Debug, Clone, Default)]
pub struct Trauma {
    level: f32,
    flash: Option<Flash>,
    /// Shields, armour and hull together after the last tick, to tell how much a hit took.
    last: Option<f32>,
}

/// Seconds a full flash takes to fade. With the wait for the last one, rapid fire gives no more
/// than about three flashes a second, the most that is held to be safe for sensitive eyes.
const FLASH_TIME: f32 = 0.6;

/// A wave that never quite repeats, between -1 and 1: three sines whose rates have no common
/// multiple. Cheaper than real noise, and the same in every replay.
fn wobble(t: f32, salt: f32) -> f32 {
    ((t * 37.0 + salt * 1.7).sin() + (t * 61.3 + salt * 4.1).sin() + (t * 23.9 + salt * 9.2).sin()) / 3.0
}

impl Trauma {
    /// Notes what is left of the craft (`total`: shields, armour and hull) and returns how much
    /// was lost since the last call. Shields that recharge lose nothing.
    pub fn lost(&mut self, total: f32) -> f32 {
        let before = self.last.replace(total).unwrap_or(total);
        (before - total).max(0.0)
    }

    /// A hit that took `damage` points, from `side` (see [`Flash::side`]).
    pub fn hit(&mut self, rules: &HitRules, damage: f32, shield: bool, side: Vec2) {
        if rules.full <= 0.0 {
            return; // no `hit_feedback:`: nothing shows
        }
        // Even the weakest hit is noticed.
        let strength = (damage / rules.full).clamp(0.15, 1.0) * if shield { rules.shielded } else { 1.0 };
        self.level = (self.level + strength).min(1.0);
        // Rapid fire must not turn into a strobe light: a new flash waits until the last one
        // has mostly gone, unless it says something worse (the hull, no longer the shield).
        let busy = self.flash.is_some_and(|f| f.light > 0.1 && (shield || !f.shield));
        if !busy {
            self.flash = Some(Flash { side, shield, light: strength.max(0.7) });
        }
    }

    /// Lets the blow die away.
    pub fn update(&mut self, rules: &HitRules, dt: f32) {
        self.level = (self.level - dt / rules.time.max(0.05)).max(0.0);
        self.flash = self.flash.map(|f| Flash { light: f.light - dt / FLASH_TIME, ..f }).filter(|f| f.light > 0.0);
    }

    /// How the view is turned at time `t`. The square makes small hits a tremble and large ones
    /// a real blow.
    pub fn shake(&self, rules: &HitRules, t: f32) -> Quat {
        let a = rules.shake.to_radians() * self.level * self.level;
        if a <= 0.0 {
            return Quat::IDENTITY;
        }
        Quat::from_euler(glam::EulerRot::YXZ, a * wobble(t, 1.0), a * wobble(t, 2.0), a * wobble(t, 3.0))
    }

    /// How bad the static on the screens is, 0 to 1.
    pub fn interference(&self, rules: &HitRules) -> f32 {
        self.level * rules.interference
    }

    /// How far needle `k` jumps from its reading at time `t`, as a share of the dial.
    pub fn jump(&self, rules: &HitRules, k: usize, t: f32) -> f32 {
        self.interference(rules) * 0.5 * wobble(t, 5.0 + k as f32 * 3.0)
    }

    pub fn flash(&self) -> Option<Flash> {
        self.flash
    }
}

/// Where a hit at `at` (from the craft's centre, in world axes) is seen by a pilot turned by
/// `rotation`: x to the right, y up, no longer than 1. From dead ahead or astern it is short.
pub fn side(rotation: Quat, at: Vec3) -> Vec2 {
    let local = (rotation.inverse() * at).normalize_or_zero();
    Vec2::new(local.x, local.y)
}

/// How broken an instrument is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Wear {
    /// Steps taken, 0 = whole.
    pub stage: usize,
    pub stages: usize,
}

impl Wear {
    /// The wear at `hull` (0..1 of the whole hull) of an instrument that takes one step at
    /// each of the hull shares in `steps`. It depends on nothing else, so it comes back with
    /// a damaged craft in its next battle and goes when the craft is repaired.
    pub fn at(hull: f32, steps: &[f32]) -> Wear {
        Wear { stage: steps.iter().filter(|s| hull < **s).count(), stages: steps.len() }
    }

    /// The last step: nothing can be read on it any more.
    pub fn dead(self) -> bool {
        self.stages > 0 && self.stage == self.stages
    }
}

/// Crack `n` of an instrument (`seed` from its name) in a square from -1 to 1: a crooked line
/// of points from where something struck it to its edge.
pub fn crack(seed: u32, n: u32) -> [Vec2; 5] {
    // A small hash in place of a random generator: the same crack in every frame.
    let dice = |salt: u32| {
        let mut h = seed ^ n.wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
        h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
        h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
        ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
    };
    // Every crack of one instrument starts at the same place.
    let start = {
        let h = seed.wrapping_mul(0x9e37_79b9);
        Vec2::new((h & 0xff) as f32 / 255.0 - 0.5, (h >> 8 & 0xff) as f32 / 255.0 - 0.5) * 0.7
    };
    // The golden angle spreads any number of cracks evenly round the place.
    let angle = n as f32 * 2.399_963 + dice(1) * 0.7;
    std::array::from_fn(|i| {
        let far = i as f32 / 4.0 * (0.8 + 0.7 * dice(2));
        let bend = if i == 0 { 0.0 } else { (dice(10 + i as u32) - 0.5) * 0.7 };
        start + Vec2::from_angle(angle + bend) * far
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> HitRules {
        HitRules { full: 40.0, shielded: 0.4, shake: 1.2, time: 0.8, interference: 0.8, flash: 0.5 }
    }

    #[test]
    fn a_blow_is_felt_and_dies_away() {
        let (r, mut t) = (rules(), Trauma::default());
        assert_eq!(t.shake(&r, 1.0), Quat::IDENTITY, "nothing before the first hit");
        t.hit(&r, 40.0, false, Vec2::X);
        assert!((t.interference(&r) - 0.8).abs() < 1e-6);
        assert!((0..50).any(|i| t.shake(&r, i as f32 * 0.02).to_axis_angle().1 > 0.002));
        assert!((0..50).all(|i| t.shake(&r, i as f32 * 0.02).to_axis_angle().1 < 0.05), "never a wild swing");
        t.update(&r, 0.9);
        assert_eq!((t.interference(&r), t.flash()), (0.0, None));
    }

    #[test]
    fn shields_soften_it_and_many_hits_do_not_add_up_without_end() {
        let r = rules();
        let felt = |shield| {
            let mut t = Trauma::default();
            t.hit(&r, 20.0, shield, Vec2::ZERO);
            t.interference(&r)
        };
        assert!(felt(true) > 0.0 && felt(true) < felt(false));
        let mut t = Trauma::default();
        (0..100).for_each(|_| t.hit(&r, 40.0, false, Vec2::ZERO));
        assert!(t.interference(&r) <= 0.8);
    }

    #[test]
    fn rapid_fire_is_no_strobe_light() {
        let (r, mut t) = (rules(), Trauma::default());
        let mut flashes = 0;
        // Twenty hits a second for three seconds.
        for _ in 0..60 {
            let before = t.flash().map_or(0.0, |f| f.light);
            t.hit(&r, 10.0, false, Vec2::X);
            flashes += usize::from(t.flash().unwrap().light > before);
            t.update(&r, 0.05);
        }
        assert!((3..=9).contains(&flashes), "{flashes} in three seconds");
    }

    #[test]
    fn a_campaign_without_the_rule_shows_nothing() {
        let (r, mut t) = (HitRules::default(), Trauma::default());
        t.hit(&r, 100.0, false, Vec2::X);
        assert_eq!((t.interference(&r), t.flash()), (0.0, None));
    }

    #[test]
    fn only_what_was_lost_counts() {
        let mut t = Trauma::default();
        assert_eq!(t.lost(100.0), 0.0, "the first look at the craft");
        assert_eq!(t.lost(70.0), 30.0);
        assert_eq!(t.lost(90.0), 0.0, "shields recharge");
    }

    #[test]
    fn the_flash_is_on_the_side_of_the_hit() {
        assert!(side(Quat::IDENTITY, Vec3::X * 9.0).x > 0.9);
        // Turned to face where it came from: neither left nor right.
        let facing = Quat::from_rotation_arc(Vec3::NEG_Z, Vec3::X);
        assert!(side(facing, Vec3::X * 9.0).length() < 1e-3);
    }

    #[test]
    fn instruments_break_step_by_step_and_mend_with_the_hull() {
        let steps = [0.75, 0.5, 0.25];
        let at = |h| Wear::at(h, &steps);
        assert_eq!([1.0, 0.7, 0.3, 0.1].map(|h| at(h).stage), [0, 1, 2, 3]);
        assert!(at(0.1).dead() && !at(0.3).dead());
        assert!(!Wear::at(0.0, &[]).dead(), "an instrument without steps never breaks");
    }

    #[test]
    fn cracks_stay_where_they_are_and_differ() {
        assert_eq!(crack(7, 2), crack(7, 2));
        assert_eq!(crack(7, 2)[0], crack(7, 3)[0], "all from one place");
        assert_ne!(crack(7, 2)[4], crack(7, 3)[4]);
        assert_ne!(crack(7, 2)[4], crack(8, 2)[4]);
    }
}
