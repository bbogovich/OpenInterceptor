//! # Instruments that fail
//!
//! In *X-COM: Interceptor* a cockpit does not wear down with the hull: an instrument fails when a
//! **system** of the craft is struck. First it shows only interference; struck again, it breaks
//! for the rest of the battle. This module watches the craft's systems, throws the dice of the
//! pack's rules ([`FaultRules`]) and remembers what is wrong with each instrument;
//! [`super::draw`] paints it.
//!
//! It is display only. It therefore has a random generator of its own: a throw from the
//! simulation's would change every shot that comes after it, and with it the battle.

use crate::content::equipment::SystemKind;
use crate::content::rules::{FaultOn, FaultRule, FaultRules};
use std::collections::HashMap;

/// What is wrong with one instrument.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fault {
    /// When it broke; `None` while it only shows interference.
    pub smashed: Option<f64>,
    /// A number of its own, to choose among several pictures of a broken instrument.
    pub pick: u32,
}

/// The faults of one cockpit, for one battle.
#[derive(Debug, Clone)]
pub struct Faults {
    marks: HashMap<String, Fault>,
    /// Every system's share of its hit points at the last look.
    last: Vec<f32>,
    dice: u32,
    /// The centre screen's bad reception: which of its steps shows, and for how much longer.
    burst: (usize, f32),
    /// The five parts of the shield display at the last look, and when each was last struck.
    bands: Option<[f32; 5]>,
    struck: [f64; 5],
}

impl Default for Faults {
    fn default() -> Self {
        Faults {
            marks: HashMap::new(),
            last: Vec::new(),
            dice: 0x2545_f491,
            burst: (0, 0.0),
            bands: None,
            struck: [f64::MIN; 5],
        }
    }
}

/// One system as the rules see it.
#[derive(Debug, Clone, Copy)]
pub struct Seen {
    pub kind: SystemKind,
    /// Its share of its hit points, 0 to 1.
    pub left: f32,
    pub destroyed: bool,
}

/// The steps of a burst on the centre screen: at these the page itself shows for a moment, at the
/// others noise does (0x5b9cd2 in the original: 13 steps, noise for a thirtieth of a second each).
const PAGE_STEPS: [usize; 5] = [0, 5, 8, 11, 12];
const STEPS: usize = 13;
const NOISE_TIME: f32 = 0.033;

impl Faults {
    /// The faults a scenario begins with: instrument names, `true` for broken ones.
    pub fn starting(faults: &[(String, bool)]) -> Faults {
        let mut out = Faults::default();
        faults.iter().for_each(|(name, broken)| out.damage(name, *broken, 0.0));
        out
    }

    /// A random number from 0 up to 1 (xorshift: three shifts, enough for this).
    fn roll(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Looks at the craft after a tick of `dt` seconds. `blows` is how often something reached
    /// its systems in that tick.
    pub fn look(&mut self, rules: &FaultRules, systems: &[Seen], blows: usize, now: f64, dt: f32) {
        if rules.rules.is_empty() {
            return;
        }
        let before = std::mem::replace(&mut self.last, systems.iter().map(|s| s.left).collect());
        for (s, was) in systems.iter().zip(before) {
            if s.left < was {
                for rule in rules.rules.iter().filter(|r| concerns(r, s, was)) {
                    self.throw(rule, now);
                }
            } else if s.left >= 1.0 && was < 1.0 {
                // Whole again: the interference ends, but what is broken stays broken.
                for (name, _) in rules.mends.iter().filter(|(_, k)| *k == s.kind) {
                    if self.marks.get(name).is_some_and(|m| m.smashed.is_none()) {
                        self.marks.remove(name);
                    }
                }
            }
        }
        for _ in 0..blows {
            for rule in rules.rules.iter().filter(|r| r.on == FaultOn::Any) {
                self.throw(rule, now);
            }
        }
        self.receive(dt);
    }

    /// Throws the dice of one rule and marks the instrument they fall on.
    fn throw(&mut self, rule: &FaultRule, now: f64) {
        if self.roll() >= rule.chance {
            return;
        }
        let all: f32 = rule.one_of.iter().map(|(_, w)| w).sum();
        let mut at = self.roll() * all;
        let hit = rule.one_of.iter().find(|(_, w)| {
            at -= w;
            at < 0.0
        });
        if let Some((name, _)) = hit.filter(|(n, _)| n != "none") {
            self.damage(name, rule.smash, now);
        }
    }

    /// Interference the first time, broken the second (or at once with `smash`).
    pub fn damage(&mut self, name: &str, smash: bool, now: f64) {
        let pick = (self.roll() * 1000.0) as u32;
        match self.marks.get_mut(name) {
            Some(m) => m.smashed = m.smashed.or(Some(now)),
            None => {
                self.marks.insert(name.to_string(), Fault { smashed: smash.then_some(now), pick });
            }
        }
    }

    /// Moves the centre screen's bursts on.
    fn receive(&mut self, dt: f32) {
        self.burst.1 -= dt;
        if self.burst.1 <= 0.0 {
            self.burst.0 = (self.burst.0 + 1) % STEPS;
            let page = PAGE_STEPS.contains(&self.burst.0);
            self.burst.1 = if page { 0.067 + self.roll() + self.roll() } else { NOISE_TIME };
        }
    }

    /// Looks at the shields, the armour (fore and aft each) and the hull: a part that has lost
    /// something flashes. A hit during a flash does not start another.
    pub fn look_at_bands(&mut self, bands: [f32; 5], now: f64) {
        let before = self.bands.replace(bands).unwrap_or(bands);
        for i in 0..5 {
            if bands[i] < before[i] && self.flash(i, now).is_none() {
                self.struck[i] = now;
            }
        }
    }

    /// Which of the two pictures part `i` flashes with at `now`: the first, the second and the
    /// first again, each for a thirtieth of a second.
    pub fn flash(&self, i: usize, now: f64) -> Option<usize> {
        [0, 1, 0].get(((now - self.struck[i]).max(0.0) * 30.0).min(9.0) as usize).copied()
    }

    pub fn of(&self, name: &str) -> Option<Fault> {
        self.marks.get(name).copied()
    }

    /// The picture of noise on a failing centre screen, or `None` while its page can be read.
    pub fn noise_step(&self) -> Option<usize> {
        (!PAGE_STEPS.contains(&self.burst.0)).then_some(self.burst.0)
    }
}

/// Whether `rule` is about a strike that took system `s` down from `was`.
fn concerns(rule: &FaultRule, s: &Seen, was: f32) -> bool {
    use SystemKind::*;
    let meant = match rule.on {
        FaultOn::Any => false, // thrown once a blow, not once a system
        FaultOn::System(k) => k == s.kind,
        FaultOn::Special => !matches!(s.kind, Engines | Manoeuvring | Sensors | Shields | Hyperdrive),
    };
    meant
        && rule.destroyed.is_none_or(|d| d == s.destroyed)
        && rule.above.is_none_or(|a| s.left > a)
        && rule.crosses.is_none_or(|c| was > c && s.left <= c)
}

/// Where the needle of a failing dial stands at time `now`, 0 to 1: somewhere else eight times a
/// second. `k` tells several dials apart.
pub fn lost_needle(k: u32, now: f64) -> f32 {
    let h = ((now * 8.0) as u32).wrapping_mul(0x9e37_79b9) ^ k.wrapping_add(1).wrapping_mul(0x85eb_ca6b);
    let h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    ((h ^ (h >> 13)) & 0xffff) as f32 / 65535.0
}

/// Which picture of a broken instrument shows: one of them for good (`random`), or all in turn
/// from the moment it broke, ending on the last.
pub fn smashed_frame(count: usize, random: bool, pick: u32, rate: f32, since: f32) -> usize {
    match (count, random) {
        (0, _) => 0,
        (n, true) => pick as usize % n,
        (n, false) => ((since.max(0.0) * rate) as usize).min(n - 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(on: FaultOn) -> FaultRule {
        let one_of = vec![("speed".to_string(), 1.0)];
        FaultRule { on, destroyed: Some(false), above: None, crosses: None, chance: 1.0, one_of, smash: false }
    }

    fn engine(left: f32) -> [Seen; 1] {
        [Seen { kind: SystemKind::Engines, left, destroyed: left <= 0.0 }]
    }

    #[test]
    fn it_fails_first_and_breaks_the_second_time() {
        let rules = FaultRules { rules: vec![rule(FaultOn::System(SystemKind::Engines))], mends: vec![] };
        let mut f = Faults::default();
        f.look(&rules, &engine(1.0), 0, 0.0, 0.1);
        assert_eq!(f.of("speed"), None, "the first look is no strike");
        f.look(&rules, &engine(0.8), 0, 1.0, 0.1);
        assert_eq!(f.of("speed").unwrap().smashed, None);
        f.look(&rules, &engine(0.8), 0, 2.0, 0.1);
        assert_eq!(f.of("speed").unwrap().smashed, None, "nothing was struck");
        f.look(&rules, &engine(0.6), 0, 3.0, 0.1);
        f.look(&rules, &engine(0.4), 0, 4.0, 0.1);
        assert_eq!(f.of("speed").unwrap().smashed, Some(3.0), "it broke once");
    }

    #[test]
    fn a_full_repair_ends_interference_but_mends_no_glass() {
        let mends = vec![("speed".to_string(), SystemKind::Engines)];
        let rules = FaultRules { rules: vec![rule(FaultOn::System(SystemKind::Engines))], mends };
        let mut f = Faults::default();
        for left in [1.0, 0.5, 0.9] {
            f.look(&rules, &engine(left), 0, 0.0, 0.1);
        }
        assert!(f.of("speed").is_some(), "not whole yet");
        f.look(&rules, &engine(1.0), 0, 0.0, 0.1);
        assert_eq!(f.of("speed"), None);
        f.damage("speed", true, 5.0);
        f.look(&rules, &engine(0.5), 0, 6.0, 0.1);
        f.look(&rules, &engine(1.0), 0, 7.0, 0.1);
        assert_eq!(f.of("speed").unwrap().smashed, Some(5.0));
    }

    #[test]
    fn a_rule_can_ask_for_a_share_a_crossing_or_the_end() {
        let base = rule(FaultOn::System(SystemKind::Engines));
        let hit = |r: &FaultRule, was: f32, left: f32| concerns(r, &engine(left)[0], was);
        let above = FaultRule { above: Some(0.5), ..base.clone() };
        assert!(hit(&above, 1.0, 0.6) && !hit(&above, 0.6, 0.4));
        let crosses = FaultRule { crosses: Some(0.25), ..base.clone() };
        assert!(hit(&crosses, 0.4, 0.2) && !hit(&crosses, 0.2, 0.1) && !hit(&crosses, 0.9, 0.4));
        assert!(!hit(&base, 0.4, 0.0), "destroyed is another rule's business");
        assert!(hit(&FaultRule { destroyed: Some(true), ..base.clone() }, 0.4, 0.0));
        assert!(!hit(&rule(FaultOn::Special), 1.0, 0.5));
    }

    #[test]
    fn a_blow_that_finds_nothing_can_still_shake_something_loose() {
        let any = FaultRule {
            destroyed: None,
            chance: 0.5,
            one_of: vec![("mfd".into(), 1.0), ("none".into(), 3.0)],
            ..rule(FaultOn::Any)
        };
        let rules = FaultRules { rules: vec![any], mends: vec![] };
        // One in eight; over many battles about that share of them has a bad screen.
        let mut bad = 0;
        let mut f = Faults::default();
        for _ in 0..4000 {
            f.marks.clear();
            f.look(&rules, &[], 1, 0.0, 0.0);
            assert!(f.of("none").is_none());
            bad += usize::from(f.of("mfd").is_some());
        }
        assert!((420..580).contains(&bad), "{bad} of 4000");
    }

    #[test]
    fn a_failing_screen_can_be_read_now_and_then() {
        let rules = FaultRules { rules: vec![rule(FaultOn::Any)], mends: vec![] };
        let mut f = Faults::default();
        let noisy = (0..6000).filter(|i| {
            f.look(&rules, &[], 0, *i as f64 / 60.0, 1.0 / 60.0);
            f.noise_step().is_some()
        });
        let noisy = noisy.count();
        assert!((100..1500).contains(&noisy), "{noisy} of 6000 ticks");
    }

    #[test]
    fn only_the_part_that_was_hit_flashes() {
        let mut f = Faults::default();
        f.look_at_bands([50.0; 5], 1.0);
        assert!((0..5).all(|i| f.flash(i, 1.0).is_none()));
        f.look_at_bands([50.0, 40.0, 50.0, 50.0, 60.0], 2.0);
        assert_eq!([2.01, 2.05, 2.08, 2.2].map(|t| f.flash(1, t)), [Some(0), Some(1), Some(0), None]);
        assert!([0, 2, 3, 4].iter().all(|i| f.flash(*i, 2.01).is_none()));
    }

    #[test]
    fn pictures_and_needles() {
        assert_eq!([0.0, 0.05, 0.2, 9.0].map(|t| smashed_frame(4, false, 0, 30.0, t)), [0, 1, 3, 3]);
        assert_eq!(smashed_frame(5, true, 13, 30.0, 9.0), 3);
        assert_eq!(smashed_frame(0, true, 13, 30.0, 9.0), 0);
        let seen: std::collections::HashSet<u32> =
            (0..40).map(|i| (lost_needle(1, i as f64 / 8.0) * 8.0) as u32).collect();
        assert!(seen.len() > 5, "{seen:?}");
        assert!(lost_needle(1, 3.0) != lost_needle(2, 3.0));
    }
}
