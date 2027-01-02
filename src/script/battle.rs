//! # The battle context: what mission conditions can ask
//!
//! Mission objectives, waves, arrivals and radio chatter are conditions evaluated against
//! the battle as a whole (the [`super::object`] context answers for one ship instead):
//!
//! ```yaml
//! objectives:
//!   win: destroyed_all(attackers) or retreated_all(attackers)
//!   lose: destroyed(station) or not player_alive
//! waves:
//!   - {role: reinforcements, when: time > 2min and alive(station)}
//! ```
//!
//! A mission's **role names** are constants of this schema (like difficulty level names
//! in every schema), so `alive(attackers)` checks the name at load time — a misspelled
//! role is an error with the file and line — and passes the role's index to the query.
//! The mission runtime ([`crate::mission`]) implements the queries.
//!
//! A role is also a **collection** for scripts: `for each m of attackers { … }` loops
//! `m` over the members that have entered (0, 1, …, `members(attackers) - 1`), and the
//! `member_…(role, m)` queries ask about one of them.

use super::{Arg, QueryDef, Schema, Type};

/// Query ids, in [`QUERIES`] order.
pub mod id {
    pub const TIME: u16 = 0;
    pub const ALIVE: u16 = 1;
    pub const COUNT: u16 = 2;
    pub const DESTROYED_ALL: u16 = 3;
    pub const DESTROYED_ANY: u16 = 4;
    pub const RETREATED_ALL: u16 = 5;
    pub const CAPTURED_ANY: u16 = 6;
    pub const PLAYER_ALIVE: u16 = 7;
    pub const PLAYER_HULL: u16 = 8;
    pub const PLAYER_RETREATED: u16 = 9;
    pub const DIFFICULTY: u16 = 10;
    pub const RANDOM: u16 = 11;
    pub const HULL: u16 = 12;
    pub const NEAR: u16 = 13;
    pub const DESTROYED: u16 = 14;
    pub const ARRIVED: u16 = 15;
    pub const CARGO: u16 = 16;
    pub const MEMBERS: u16 = 17;
    pub const MEMBER_ALIVE: u16 = 18;
    pub const MEMBER_HULL: u16 = 19;
    pub const MEMBER_DISTANCE: u16 = 20;
    pub const NOVA_TIME: u16 = 21;
    pub const BATTLE_OVER: u16 = 22;
    pub const INSPECTED: u16 = 23;
    pub const DOCKED: u16 = 24;
    pub const MODULES_LOST: u16 = 25;
    pub const ARMED: u16 = 26;
    pub const TAKEN: u16 = 27;
    pub const JUMPED: u16 = 28;
    pub const NOVA_BOMBS: u16 = 29;
    pub const DOCKING: u16 = 30;
    pub const PASSENGER_FOUND: u16 = 31;
    pub const PASSENGER_SPOTTED: u16 = 32;
    pub const PASSENGER_ABOARD: u16 = 33;
    pub const PASSENGER_AWAY: u16 = 34;
    pub const PASSENGER_LOST: u16 = 35;
    pub const DISABLED: u16 = 36;
    pub const GONE: u16 = 37;
    pub const RETURNED: u16 = 38;
    pub const DELIVERED: u16 = 39;
    pub const ACTIVE: u16 = 40;
    pub const STOLEN: u16 = 41;
    pub const STRANDED: u16 = 42;
    pub const RETAKEN: u16 = 43;
    pub const ESCAPED: u16 = 44;
    pub const BOARDABLE: u16 = 45;
    pub const DOCKING_FAILED: u16 = 46;
    pub const DISTANCE: u16 = 47;
    pub const HURT: u16 = 48;
    pub const FIRED: u16 = 49;
    pub const TIME_TO_FIRE: u16 = 50;
    pub const SALVAGED: u16 = 51;
    pub const CARRIED_OFF: u16 = 52;
    pub const ABANDONED: u16 = 53;
    pub const PLAYER_DAMAGE: u16 = 54;
    pub const SHIELDS: u16 = 55;
}

/// The battle context's queries (index = id above).
pub static QUERIES: &[QueryDef] = &[
    QueryDef { name: "time", args: &[], result: Type::Num, doc: "seconds since the battle began" },
    QueryDef {
        name: "alive",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "any of the role is still in the battle: alive(station)",
    },
    QueryDef {
        name: "count",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of the role are still in the battle",
    },
    QueryDef {
        name: "destroyed_all",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "every member of the role (that has arrived) was destroyed",
    },
    QueryDef {
        name: "destroyed_any",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "at least one member of the role was destroyed",
    },
    QueryDef {
        name: "retreated_all",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "every member of the role has left the battle, none destroyed (hyperspace)",
    },
    QueryDef {
        name: "captured_any",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "a member of the role was captured (towed out by a tractor beam)",
    },
    QueryDef { name: "player_alive", args: &[], result: Type::Bool, doc: "the player's ship is still in the battle" },
    QueryDef { name: "player_hull", args: &[], result: Type::Num, doc: "the player's hull as a fraction" },
    QueryDef { name: "player_retreated", args: &[], result: Type::Bool, doc: "the player jumped out" },
    QueryDef {
        name: "difficulty",
        args: &[],
        result: Type::Num,
        doc: "the difficulty level index (compare with level names)",
    },
    QueryDef {
        name: "random",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "true with probability p per check (seeded)",
    },
    QueryDef {
        name: "hull",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "the lowest hull fraction among the role's survivors (1 if none)",
    },
    QueryDef {
        name: "near",
        args: &[Arg::Num, Arg::Num],
        result: Type::Bool,
        doc: "a member of the role is within a distance of the player: near(attackers, 2km)",
    },
    QueryDef {
        name: "destroyed",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "the same as destroyed_all (reads better for one object)",
    },
    QueryDef { name: "arrived", args: &[Arg::Num], result: Type::Bool, doc: "the role has entered the battle" },
    QueryDef {
        name: "cargo",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "the share (0..1) of the role's cargo containers still aboard: not destroyed, torn off or captured",
    },
    QueryDef {
        name: "members",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many craft have entered for the role, alive or not (what a script's for each loops over)",
    },
    QueryDef {
        name: "member_alive",
        args: &[Arg::Num, Arg::Num],
        result: Type::Bool,
        doc: "member_alive(role, m): the role's m-th member (from 0) is still in the battle",
    },
    QueryDef {
        name: "member_hull",
        args: &[Arg::Num, Arg::Num],
        result: Type::Num,
        doc: "member_hull(role, m): the m-th member's hull fraction (0 once it is gone)",
    },
    QueryDef {
        name: "member_distance",
        args: &[Arg::Num, Arg::Num],
        result: Type::Num,
        doc: "member_distance(role, m): the m-th member's distance from the player, m (very large once gone)",
    },
    QueryDef { name: "nova_time", args: &[], result: Type::Num, doc: "seconds since a Nova bomb went off (-1 before)" },
    QueryDef { name: "battle_over", args: &[], result: Type::Bool, doc: "a Nova bomb's ends_battle_after has run out" },
    QueryDef {
        name: "inspected",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of the role the player has inspected (roles.<id>.inspect), lost ones included",
    },
    QueryDef {
        name: "docked",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of the role have finished their stay alongside (do: dock)",
    },
    QueryDef {
        name: "modules_lost",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "modules shot or torn off the role's ships and stations",
    },
    QueryDef {
        name: "armed",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "modules with guns or missiles still standing on the role's ships and stations",
    },
    QueryDef {
        name: "taken",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "modules of the role an enemy has carried off (containers, habitats)",
    },
    QueryDef { name: "jumped", args: &[], result: Type::Bool, doc: "the battle is in its second part (jump:)" },
    QueryDef {
        name: "nova_bombs",
        args: &[],
        result: Type::Num,
        doc: "missiles with a fuse the player's side still has, aboard or in flight",
    },
    QueryDef {
        name: "docking",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of the role have come alongside (do: dock), their stay over or not",
    },
    QueryDef { name: "passenger_found", args: &[], result: Type::Bool, doc: "the player knows who has the passenger" },
    QueryDef { name: "passenger_spotted", args: &[], result: Type::Bool, doc: "the enemy knows who has the passenger" },
    QueryDef {
        name: "passenger_aboard",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "the passenger is, or left, aboard a craft of the role: passenger_aboard(shuttle)",
    },
    QueryDef {
        name: "passenger_away",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "a craft of the role has left the battle with the passenger aboard",
    },
    QueryDef {
        name: "passenger_lost",
        args: &[],
        result: Type::Bool,
        doc: "the craft with the passenger was destroyed",
    },
    QueryDef {
        name: "disabled",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of the role are disabled, adrift in the battle",
    },
    QueryDef {
        name: "gone",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "the role has come, and none of it is at work any more: destroyed, disabled or away",
    },
    QueryDef {
        name: "returned",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of the role are back in their ship's hangar",
    },
    QueryDef {
        name: "delivered",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of the role have docked and then left the battle safely",
    },
    QueryDef {
        name: "active",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of the role are in the battle and able to fly: count() less the disabled and those who gave up",
    },
    QueryDef {
        name: "stolen",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of the role are in the hands of boarders (boarding:), or have left in them",
    },
    QueryDef {
        name: "stranded",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of the stolen ones have been stopped and wait to be won back",
    },
    QueryDef {
        name: "retaken",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of the role have been won back from boarders",
    },
    QueryDef {
        name: "escaped",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of the role have left the battle safely and in their own hands",
    },
    QueryDef {
        name: "boardable",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of the role boarders can still take over: in the battle, never taken yet",
    },
    QueryDef {
        name: "docking_failed",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "none of the role has docked and none will: its last wave is beaten, or its target is gone",
    },
    QueryDef {
        name: "distance",
        args: &[Arg::Num, Arg::Num],
        result: Type::Num,
        doc: "between the nearest members of two roles, m (very large while either is not there): distance(envoy, host) < 5km",
    },
    QueryDef {
        name: "hurt",
        args: &[Arg::Num, Arg::Num],
        result: Type::Num,
        doc: "how many of the role have less than a share of their hull left, or are out of the fight (disabled, destroyed, away): hurt(haulers, 90%) >= 2",
    },
    QueryDef {
        name: "fired",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "one of the role has fired its superweapon, and the beam has ended (superweapon:)",
    },
    QueryDef {
        name: "time_to_fire",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "seconds until one of the role fires its superweapon (very large while none charges, 0 once one has)",
    },
    QueryDef {
        name: "salvaged",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "the ship of the mission's claim: (its role) has left the battle in the hands of the player's side",
    },
    QueryDef {
        name: "carried_off",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "the ship of the mission's claim: (its role) has left the battle in somebody else's hands",
    },
    QueryDef {
        name: "abandoned",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "the owners of the ship of the mission's claim: (its role) have given it up and taken to the pods",
    },
    QueryDef {
        name: "player_damage",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how much damage the player has done to members of the role while there was no quarrel with them: player_damage(watchers) > 60",
    },
    QueryDef {
        name: "shields",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "the lowest share of their shields the role's survivors have left (1 if none): shields(base) < 3%",
    },
];

/// The battle schema for a mission: its role names and the campaign's difficulty level
/// names as constants. Role `i` is constant `i`; level names follow them, so level
/// constants keep their usual meaning in `difficulty >= space_ace`.
pub fn schema(roles: &[String], levels: &[String]) -> Schema {
    let mut constants: Vec<(String, f32)> =
        roles.iter().enumerate().map(|(i, r)| (r.to_ascii_lowercase(), i as f32)).collect();
    constants.extend(levels.iter().enumerate().map(|(i, l)| (l.to_ascii_lowercase(), i as f32)));
    Schema { queries: QUERIES, constants, each: Some(id::MEMBERS) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_match_and_roles_are_checked_names() {
        let names = [
            (id::TIME, "time"),
            (id::ALIVE, "alive"),
            (id::COUNT, "count"),
            (id::DESTROYED_ALL, "destroyed_all"),
            (id::DESTROYED_ANY, "destroyed_any"),
            (id::RETREATED_ALL, "retreated_all"),
            (id::CAPTURED_ANY, "captured_any"),
            (id::PLAYER_ALIVE, "player_alive"),
            (id::PLAYER_HULL, "player_hull"),
            (id::PLAYER_RETREATED, "player_retreated"),
            (id::DIFFICULTY, "difficulty"),
            (id::RANDOM, "random"),
            (id::HULL, "hull"),
            (id::NEAR, "near"),
            (id::DESTROYED, "destroyed"),
            (id::ARRIVED, "arrived"),
            (id::CARGO, "cargo"),
            (id::MEMBERS, "members"),
            (id::MEMBER_ALIVE, "member_alive"),
            (id::MEMBER_HULL, "member_hull"),
            (id::MEMBER_DISTANCE, "member_distance"),
            (id::NOVA_TIME, "nova_time"),
            (id::BATTLE_OVER, "battle_over"),
            (id::INSPECTED, "inspected"),
            (id::DOCKED, "docked"),
            (id::MODULES_LOST, "modules_lost"),
            (id::ARMED, "armed"),
            (id::TAKEN, "taken"),
            (id::JUMPED, "jumped"),
            (id::NOVA_BOMBS, "nova_bombs"),
            (id::DOCKING, "docking"),
            (id::PASSENGER_FOUND, "passenger_found"),
            (id::PASSENGER_SPOTTED, "passenger_spotted"),
            (id::PASSENGER_ABOARD, "passenger_aboard"),
            (id::PASSENGER_AWAY, "passenger_away"),
            (id::PASSENGER_LOST, "passenger_lost"),
            (id::DISABLED, "disabled"),
            (id::GONE, "gone"),
            (id::RETURNED, "returned"),
            (id::DELIVERED, "delivered"),
            (id::ACTIVE, "active"),
            (id::STOLEN, "stolen"),
            (id::STRANDED, "stranded"),
            (id::RETAKEN, "retaken"),
            (id::ESCAPED, "escaped"),
            (id::BOARDABLE, "boardable"),
            (id::DOCKING_FAILED, "docking_failed"),
            (id::DISTANCE, "distance"),
            (id::HURT, "hurt"),
            (id::FIRED, "fired"),
            (id::TIME_TO_FIRE, "time_to_fire"),
            (id::SALVAGED, "salvaged"),
            (id::CARRIED_OFF, "carried_off"),
            (id::ABANDONED, "abandoned"),
            (id::PLAYER_DAMAGE, "player_damage"),
            (id::SHIELDS, "shields"),
        ];
        assert_eq!(names.len(), QUERIES.len());
        for (i, n) in names {
            assert_eq!(QUERIES[i as usize].name, n);
        }
        let s = schema(&["station".into(), "attackers".into()], &["cadet".into()]);
        assert!(super::super::parse_condition("destroyed_all(attackers) or not alive(station)", &s).is_ok());
        let e = super::super::parse_condition("alive(atackers)", &s).unwrap_err();
        assert!(e.contains("atackers"), "{e}");
    }
}
