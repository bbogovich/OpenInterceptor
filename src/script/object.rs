//! # The object context: what a behaviour's conditions can ask about its ship
//!
//! The schema below is the complete list of queries available in `[behaviour:]`
//! transitions. The simulation answers them (`sim::ai::ObjectContext`); the docs site's
//! reference page lists them from the `doc` strings. Fractions are 0..1 (write `25%` or
//! `0.25`), distances metres (`1.5km`), times seconds (`3s`).

use super::{Arg, QueryDef, Type};

/// System kind names, in `content::equipment::SystemKind::ALL` order (checked by a test).
pub const SYSTEM_NAMES: &[&str] =
    &["engines", "manoeuvring", "sensors", "shields", "hyperdrive", "vct", "tractor", "cloak", "ecm", "damage_control"];

/// Query ids, so the simulation's `match` reads by name rather than by number.
pub mod id {
    pub const HULL: u16 = 0;
    pub const SHIELDS: u16 = 1;
    pub const ENERGY: u16 = 2;
    pub const SPEED: u16 = 3;
    pub const HAS_TARGET: u16 = 4;
    pub const TARGET_DISTANCE: u16 = 5;
    pub const TARGET_HULL: u16 = 6;
    pub const TARGET_DISABLED: u16 = 7;
    pub const TIME_IN_STATE: u16 = 8;
    pub const HIT_RECENTLY: u16 = 9;
    pub const RANDOM: u16 = 10;
    pub const SYSTEM_DAMAGED: u16 = 11;
    pub const THREATS: u16 = 12;
    pub const ALLIES: u16 = 13;
    pub const MISSILES: u16 = 14;
    pub const DIFFICULTY: u16 = 15;
    pub const DISABLED: u16 = 16;
    pub const TOWING: u16 = 17;
    pub const PRIZE_NEAR: u16 = 18;
    pub const TARGET_IS_PLAYER: u16 = 19;
    pub const MISSILES_INCOMING: u16 = 20;
    pub const VAR: u16 = 21;
    pub const TARGET_SHIELDS: u16 = 22;
    pub const ATTACKERS: u16 = 23;
    pub const GOAL_DISTANCE: u16 = 24;
    pub const GOAL_ARMED: u16 = 25;
    pub const DOCKED: u16 = 26;
}

/// How many object variables a behaviour may declare (`vars: [phase, taunts]`). A fixed
/// number lets each AI pilot keep them in a plain array — no allocation when the
/// simulation copies the pilot's state every tick.
pub const MAX_VARS: usize = 8;

/// The object context's queries (index = id above).
pub const QUERIES: &[QueryDef] = &[
    QueryDef { name: "hull", args: &[], result: Type::Num, doc: "hull as a fraction of its maximum" },
    QueryDef { name: "shields", args: &[], result: Type::Num, doc: "fore + aft shields as a fraction of full" },
    QueryDef { name: "energy", args: &[], result: Type::Num, doc: "beam capacitor as a fraction of full" },
    QueryDef { name: "speed", args: &[], result: Type::Num, doc: "speed, m/s" },
    QueryDef { name: "has_target", args: &[], result: Type::Bool, doc: "the ship has a target" },
    QueryDef {
        name: "target_distance",
        args: &[],
        result: Type::Num,
        doc: "distance to the target, m (very large without one)",
    },
    QueryDef { name: "target_hull", args: &[], result: Type::Num, doc: "the target's hull fraction (1 without one)" },
    QueryDef { name: "target_disabled", args: &[], result: Type::Bool, doc: "the target is disabled" },
    QueryDef {
        name: "time_in_state",
        args: &[],
        result: Type::Num,
        doc: "seconds since the behaviour entered its state",
    },
    QueryDef {
        name: "hit_recently",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "hit within the last N seconds: hit_recently(2s)",
    },
    QueryDef {
        name: "random",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "true with probability p per check (seeded): random(0.3)",
    },
    QueryDef {
        name: "system_damaged",
        args: &[Arg::Name(SYSTEM_NAMES)],
        result: Type::Bool,
        doc: "the system is damaged, knocked out or destroyed: system_damaged(engines)",
    },
    QueryDef {
        name: "threats",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "hostile ships within a distance: threats(2km)",
    },
    QueryDef { name: "allies", args: &[Arg::Num], result: Type::Num, doc: "friendly ships within a distance" },
    QueryDef { name: "missiles", args: &[], result: Type::Num, doc: "missiles left in all racks" },
    QueryDef {
        name: "difficulty",
        args: &[],
        result: Type::Num,
        doc: "the difficulty level's index; compare with level names: difficulty >= captain",
    },
    QueryDef { name: "disabled", args: &[], result: Type::Bool, doc: "this ship is disabled" },
    QueryDef { name: "towing", args: &[], result: Type::Bool, doc: "this ship's tractor beam holds something" },
    QueryDef {
        name: "prize_near",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "a disabled, capturable hostile ship is within a distance",
    },
    QueryDef { name: "target_is_player", args: &[], result: Type::Bool, doc: "the target is flown by the player" },
    QueryDef {
        name: "missiles_incoming",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "hostile missiles homing on this ship within a distance: missiles_incoming(3km)",
    },
    QueryDef {
        name: "var",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "an object variable the behaviour declares (vars: [phase]) and a script sets (set_var): var(phase)",
    },
    QueryDef {
        name: "target_shields",
        args: &[],
        result: Type::Num,
        doc: "the target's shields, 0..1 (1 without a target)",
    },
    QueryDef { name: "attackers", args: &[], result: Type::Num, doc: "AI pilots that have this ship as their target" },
    QueryDef {
        name: "goal_distance",
        args: &[],
        result: Type::Num,
        doc: "metres to the ship its goal names (very far without a goal): goal_distance > 3km",
    },
    QueryDef {
        name: "goal_armed",
        args: &[],
        result: Type::Num,
        doc: "guns and launchers still standing on the ship its goal names (0 without a goal)",
    },
    QueryDef { name: "docked", args: &[], result: Type::Bool, doc: "its stay alongside is over (do: dock)" },
];

/// The object schema with the campaign's difficulty level names as constants.
pub fn schema(levels: &[String]) -> super::Schema {
    super::Schema {
        queries: QUERIES,
        constants: levels.iter().enumerate().map(|(i, l)| (l.to_ascii_lowercase(), i as f32)).collect(),
        each: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::equipment::SystemKind;

    #[test]
    fn ids_match_the_table_and_system_names_match_the_kinds() {
        let ids = [
            (id::HULL, "hull"),
            (id::SHIELDS, "shields"),
            (id::ENERGY, "energy"),
            (id::SPEED, "speed"),
            (id::HAS_TARGET, "has_target"),
            (id::TARGET_DISTANCE, "target_distance"),
            (id::TARGET_HULL, "target_hull"),
            (id::TARGET_DISABLED, "target_disabled"),
            (id::TIME_IN_STATE, "time_in_state"),
            (id::HIT_RECENTLY, "hit_recently"),
            (id::RANDOM, "random"),
            (id::SYSTEM_DAMAGED, "system_damaged"),
            (id::THREATS, "threats"),
            (id::ALLIES, "allies"),
            (id::MISSILES, "missiles"),
            (id::DIFFICULTY, "difficulty"),
            (id::DISABLED, "disabled"),
            (id::TOWING, "towing"),
            (id::PRIZE_NEAR, "prize_near"),
            (id::TARGET_IS_PLAYER, "target_is_player"),
            (id::MISSILES_INCOMING, "missiles_incoming"),
            (id::VAR, "var"),
            (id::TARGET_SHIELDS, "target_shields"),
            (id::ATTACKERS, "attackers"),
            (id::GOAL_DISTANCE, "goal_distance"),
            (id::GOAL_ARMED, "goal_armed"),
            (id::DOCKED, "docked"),
        ];
        assert_eq!(ids.len(), QUERIES.len());
        for (i, name) in ids {
            assert_eq!(QUERIES[i as usize].name, name);
        }
        let kinds: Vec<&str> = SystemKind::ALL.iter().map(|k| k.key()).collect();
        assert_eq!(kinds, SYSTEM_NAMES);
        let s = schema(&["cadet".into(), "Space_Ace".into()]);
        assert!(super::super::parse_condition("difficulty >= space_ace", &s).is_ok());
    }
}
