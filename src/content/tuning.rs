//! # Tuning: the simulation's smaller numbers, as pack data
//!
//! Some values are not worth a rule of their own, yet a mod may want them different: how
//! long an evasive order lasts, how near a decoy must be to lure a missile. They are keys of
//! `flight:` in three groups, and every key has a default, so a pack names only what it
//! changes:
//!
//! ```yaml
//! flight:
//!   ai: {engage_radius: 4km, evasive_time: 6s}
//!   missiles: {lure_chance: 50%}
//!   physics: {landing_speed: 40}
//! ```
//!
//! # Rust: a macro that keeps four things in step
//!
//! Each value needs a field, a default, a line that reads it and a line in the schema. Four
//! lists of forty names would soon disagree, so `macro_rules!` writes all four from one
//! table. A macro works on source code before it is compiled: `$( … )*` repeats what is
//! inside once for every row that matched.

use super::schema::{f, Field, Get, Ty, Unit};

/// Reads one value: a plain number, or a quantity with a unit.
fn read(g: Get, key: &str, unit: Option<Unit>) -> Option<f32> {
    match unit {
        Some(u) => g.qty(key, u),
        None => g.num(key),
    }
}

macro_rules! tuning {
    ($(#[$meta:meta])* $name:ident { $($field:ident: $default:expr, $unit:expr, $doc:literal;)* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name { $(#[doc = $doc] pub $field: f32,)* }

        impl Default for $name {
            fn default() -> Self {
                $name { $($field: $default,)* }
            }
        }

        impl $name {
            /// Reads the group; a missing key, or a missing group, keeps its default. No value
            /// here has a meaning below zero.
            pub fn parse(g: Option<Get>) -> Self {
                let d = Self::default();
                let Some(g) = g else { return d };
                $name { $($field: read(g, stringify!($field), $unit).unwrap_or(d.$field).max(0.0),)* }
            }

            /// The group's keys, for the schema.
            pub fn schema() -> Vec<Field> {
                vec![$(f(stringify!($field), $unit.map_or(Ty::Num, Ty::Qty), $doc),)*]
            }
        }
    };
}

/// A plain number: speeds (m/s), accelerations (m/s²), factors.
const NUM: Option<Unit> = None;
const DIST: Option<Unit> = Some(Unit::Distance);
const TIME: Option<Unit> = Some(Unit::Time);
const ANGLE: Option<Unit> = Some(Unit::Angle);
const SHARE: Option<Unit> = Some(Unit::Fraction);

tuning! {
    /// `flight.ai`: AI pilots.
    AiTuning {
        engage_radius: 3000.0, DIST, "a wingman firing at will takes enemies this near its leader (3km)";
        hunt_radius: 8000.0, DIST, "how far an attacker looks for prey (8km)";
        evasive_time: 10.0, TIME, "how long the evasive order lasts (10s)";
        // The original's 0x5853b8: 1,500 m and 3,000 ms.
        gun_split: 1500.0, DIST, "skill.choose_guns: a beam's ai_near counts up to this range, ai_far beyond it (1500m)";
        gun_every: 3.0, TIME, "skill.choose_guns: how often a pilot thinks about which beam to use (3s)";
        avoid_ahead: 2.5, TIME, "how far ahead a pilot looks for collisions (2.5s)";
        max_aim_error: 8.0, ANGLE, "the largest aim error, at skill aim 0 (8)";
        // (0.5: every point of the disc is as likely, and most of a disc is near its rim.)
        aim_bias: 0.5, NUM, "how much the errors gather round the true aim: 0.5 not at all, 1 and more most of them are small (0.5)";
        // The original's 0.06.
        sluggish: 0.06, SHARE, "with skill.accuracy: turning on a frame that fails the roll, as a share of the usual (6%)";
        lead_speed: 0.8, SHARE, "a flight's leader flies at this share of its speed while others follow (80%)";
        tail_gain: 0.5, NUM, "close: tail - how strongly the distance is corrected, m/s per metre (0.5)";
        tail_slowest: 0.2, SHARE, "close: tail - the slowest speed, as a share of the top speed (20%)";
        // The original's 0x582c30: 500 to 850.
        cover_distance: 850.0, DIST, "how near a pilot covering a bomb's attacker keeps to it (850m)";
        dock_gap: 12.0, DIST, "how far off the other hull a docking ship stops (12m)";
        // The original's 5,000 m check.
        turret_sight: 5000.0, DIST, "how far a turret checks its line of fire (5km)";
        // The original's 1,750 ms.
        retarget_every: 1.75, TIME, "between two looks at whether a target has too many attackers (1.75s)";
        under_fire: 3.0, TIME, "how long after a hit a pilot counts as under attack (3s)";
        // The original's generator: 25 + rand % 75.
        bravery_min: 25.0, NUM, "the least bravery a pilot without a record rolls (25)";
        bravery_max: 100.0, NUM, "and the most (100)";
        // 10 % a frame in the original, taken at 30 frames a second (derived).
        panic_fire: 3.0, NUM, "how often a second a panicking pilot pulls the trigger (3)";
    }
}

tuning! {
    /// `flight.missiles`: launching, luring and the original's missile flight.
    MissileTuning {
        refire: 0.6, TIME, "between two launches, for missiles without launcher_rate (0.6s)";
        lure_range: 2500.0, DIST, "how near a decoy must be to lure a missile (2.5km)";
        lure_chance: 0.8, SHARE, "the chance per second that it does (80%)";
        // The original's 50 and 100.
        lead_min_speed: 50.0, NUM, "with lead_speed: slower targets get no lead, m/s (50)";
        lead_min_distance: 100.0, DIST, "with lead_speed: nearer targets get no lead (100m)";
        // Verified (flight README, sections 5.2 and 15).
        min_push: 250.0, NUM, "with original_flight and drag: the least push while steering, m/s2 (250)";
        eject_push: 75.0, NUM, "how hard a cloaking torpedo is pushed clear, m/s2 (75)";
        eject_time: 0.25, TIME, "and for how long (0.25s)";
    }
}

tuning! {
    /// `flight.physics`: how craft move and touch.
    PhysicsTuning {
        simple_levels: 3.0, NUM, "the player may choose Simple physics on this many of the first difficulty levels (3)";
        vct_speed: 0.25, SHARE, "sideways thrusters: top slide speed as a share of max_speed, assisted and Simple (25%)";
        vct_thrust: 0.5, SHARE, "sideways thrusters: push as a share of the engine's, newtonian (50%)";
        knock_mass: 10_000.0, NUM, "the ship's mass a weapon's knock is given for, kg (10000)";
        hit_margin: 0.0, DIST, "shots hit a craft without a hull mesh (fighters, drones) this far outside its sphere too (0m)";
        landing_speed: 25.0, NUM, "a faster touchdown than this is a crash, m/s (25)";
        black_hole_cap: 20.0, NUM, "a black hole's largest pull, as a multiple of its pull at 1 km (20)";
        hazard_clearance: 300.0, DIST, "rocks and mines are placed no nearer than this to a craft (300m)";
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    #[test]
    fn a_group_changes_only_what_it_names() {
        let doc = yaml::parse("engage_radius: 4km\nlead_speed: 50%\nretarget_every: -1s\n").unwrap();
        let t = AiTuning::parse(Some(Get(&doc)));
        assert_eq!((t.engage_radius, t.lead_speed), (4000.0, 0.5));
        assert_eq!(t.retarget_every, 0.0, "nothing here is below zero");
        assert_eq!(t.hunt_radius, AiTuning::default().hunt_radius);
        assert_eq!(MissileTuning::parse(None), MissileTuning::default());
    }

    #[test]
    fn every_value_is_in_the_schema() {
        let names: Vec<&str> = PhysicsTuning::schema().iter().map(|f| f.name).collect();
        assert!(names.contains(&"simple_levels") && names.len() == 8, "{names:?}");
    }
}
