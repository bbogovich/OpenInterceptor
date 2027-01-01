//! # The campaign context: what strategy-layer expressions can ask (Stage 4)
//!
//! Research prerequisites, income and expense amounts, research rates, raid conditions and
//! funding formulas are written in the same condition language as battles, but they ask
//! about the *campaign*: what has been researched, how many modules of a kind are working,
//! how much money there is, what day it is. The campaign layer answers
//! (`campaign::Campaign` implements [`super::Context`]).
//!
//! Names of things (research topics, items, hulls, modules, factions, flags) are passed as
//! bare words: `research(tri_titanium)`, `module_count(downlink)`. Every id the campaign's
//! data defines is a constant here — its index in one shared name table — so a misspelt
//! name is reported when the rules load.
//!
//! ```text
//! research(tri_titanium) and not research(graviton_pulse)
//! module_count(downlink) * 30 + module_count(hyper_downlink) * 35
//! 50000 + 25000 * bases + month_score * 10
//! ```

use super::{Arg, QueryDef, Schema, Type};

/// Query ids, so the campaign's `match` reads by name rather than by number.
pub mod id {
    pub const RESEARCH: u16 = 0;
    pub const RESEARCHING: u16 = 1;
    pub const HAS: u16 = 2;
    pub const MODULE_COUNT: u16 = 3;
    pub const BASES: u16 = 4;
    pub const MONEY: u16 = 5;
    pub const DAY: u16 = 6;
    pub const MONTH: u16 = 7;
    pub const DIFFICULTY: u16 = 8;
    pub const PILOTS: u16 = 9;
    pub const SCORE: u16 = 10;
    pub const MONTH_SCORE: u16 = 11;
    pub const RANDOM: u16 = 12;
    pub const FLAG: u16 = 13;
    pub const SALVAGED: u16 = 14;
    pub const CRAFT: u16 = 15;
    pub const ARC: u16 = 16;
    pub const PLAN: u16 = 17;
    pub const RELATION: u16 = 18;
    pub const FIRED: u16 = 19;
    pub const BATTLES_WON: u16 = 20;
    pub const DEPOSIT: u16 = 21;
    pub const FEATURE: u16 = 22;
    pub const RESEARCH_SITE: u16 = 23;
    pub const SURVEY_KNOWN: u16 = 24;
    pub const OWNED: u16 = 25;
    pub const LANE_DISTANCE: u16 = 26;
    pub const FACILITY_PROGRESS: u16 = 27;
    pub const CONSTRUCTION_ATTACKS: u16 = 28;
    pub const BASE_DISTANCE: u16 = 29;
    pub const CENTRE_DISTANCE: u16 = 30;
    pub const ALIEN_TECH: u16 = 31;
    pub const ALIEN_BASES: u16 = 32;
    pub const ALIEN_OUTPOSTS: u16 = 33;
    pub const CAPITAL_SHIPS: u16 = 34;
    pub const SYSTEMS_HELD: u16 = 35;
    pub const SEES: u16 = 48;
    pub const COLONIES: u16 = 36;
    pub const PRISONERS_HELD: u16 = 37;
    pub const PRISONERS_LOST: u16 = 38;
    pub const PRISONERS_RESCUED: u16 = 39;
    pub const FLEET: u16 = 40;
    pub const TOLD: u16 = 41;
    pub const PROBES_OUT: u16 = 42;
    pub const ALIEN_BASES_KNOWN: u16 = 43;
    pub const ALIEN_OUTPOSTS_KNOWN: u16 = 44;
    pub const BASES_RESEARCHING: u16 = 45;
    pub const FITTED: u16 = 46;
    pub const LOST: u16 = 47;
    pub const ENCOUNTERS: u16 = 49;
    pub const FIGHTERS_OWNED: u16 = 50;
    pub const JOINT_RAIDS: u16 = 51;
    pub const MET: u16 = 52;
    pub const RATING: u16 = 53;
}

/// Names with a meaning of their own as a system query's argument: in a `placement:`
/// condition `system` is the candidate system and `nearest_base` the system of the
/// player's base fewest lanes from it; `any` stands for any resource
/// (`deposit(system, any)`: the richest deposit's rate) or any site
/// (`research_site(system, any)`). They are in every campaign's name table.
pub const RESERVED: &[&str] = &["system", "nearest_base", "any"];

/// The campaign context's queries (index = id above).
pub const QUERIES: &[QueryDef] = &[
    QueryDef { name: "research", args: &[Arg::Num], result: Type::Bool, doc: "the topic has been researched" },
    QueryDef { name: "researching", args: &[Arg::Num], result: Type::Bool, doc: "a base is working on the topic" },
    QueryDef { name: "has", args: &[Arg::Num], result: Type::Num, doc: "items of this id in stock, all bases" },
    QueryDef {
        name: "module_count",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "working modules of this id (at the base being evaluated, else at all bases)",
    },
    QueryDef { name: "bases", args: &[], result: Type::Num, doc: "the player's bases (capital ships not counted)" },
    QueryDef { name: "money", args: &[], result: Type::Num, doc: "the player's money" },
    QueryDef { name: "day", args: &[], result: Type::Num, doc: "days since the campaign began" },
    QueryDef { name: "month", args: &[], result: Type::Num, doc: "whole months (30 days) since the campaign began" },
    QueryDef {
        name: "difficulty",
        args: &[],
        result: Type::Num,
        doc: "the difficulty level (compare with level names)",
    },
    QueryDef { name: "pilots", args: &[], result: Type::Num, doc: "pilots on the roster" },
    QueryDef { name: "score", args: &[], result: Type::Num, doc: "the campaign score so far" },
    QueryDef { name: "month_score", args: &[], result: Type::Num, doc: "score gained since the last monthly report" },
    QueryDef { name: "random", args: &[Arg::Num], result: Type::Bool, doc: "true with this probability (0..1)" },
    QueryDef { name: "flag", args: &[Arg::Num], result: Type::Bool, doc: "a campaign flag is set (set_flag)" },
    QueryDef {
        name: "salvaged",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "this item or craft class has been salvaged or captured",
    },
    QueryDef { name: "craft", args: &[], result: Type::Num, doc: "the player's craft, all bases" },
    QueryDef { name: "arc", args: &[Arg::Num], result: Type::Num, doc: "steps of the arc done so far" },
    QueryDef { name: "plan", args: &[Arg::Num], result: Type::Num, doc: "a rival plan's progress, 0..1" },
    QueryDef {
        name: "relation",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "a faction's standing with the player (-100..100)",
    },
    QueryDef { name: "fired", args: &[Arg::Num], result: Type::Num, doc: "times an event has fired" },
    QueryDef { name: "battles_won", args: &[], result: Type::Num, doc: "battles the player has won" },
    // Logistics (R-MOD-014): systems are named by their map id.
    QueryDef {
        name: "deposit",
        args: &[Arg::Num, Arg::Num],
        result: Type::Num,
        doc: "deposit(system, resource): its daily rate there, once surveyed (else 0)",
    },
    QueryDef {
        name: "feature",
        args: &[Arg::Num, Arg::Num],
        result: Type::Bool,
        doc: "feature(system, tag): the system has it",
    },
    QueryDef {
        name: "research_site",
        args: &[Arg::Num, Arg::Num],
        result: Type::Bool,
        doc: "research_site(system, site): the system meets the site's features",
    },
    QueryDef { name: "survey_known", args: &[Arg::Num], result: Type::Bool, doc: "the system has been surveyed" },
    QueryDef {
        name: "owned",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "the player has a base or a facility in the system",
    },
    QueryDef {
        name: "lane_distance",
        args: &[Arg::Num, Arg::Num],
        result: Type::Num,
        doc: "lane_distance(a, b): jumps along lanes between two systems (-1: no route)",
    },
    QueryDef {
        name: "facility_progress",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "the construction progress (0..1) of the system's least finished facility; 1 when none is building",
    },
    QueryDef {
        name: "construction_attacks",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "strikes against facilities built in the system while under construction",
    },
    QueryDef {
        name: "base_distance",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "map units from the system to the player's nearest base (1e9 with no base)",
    },
    QueryDef {
        name: "centre_distance",
        args: &[Arg::Num],
        result: Type::Num,
        doc:
            "map units from the system to the map's centre (a generated map's middle, else the systems' bounding box's)",
    },
    QueryDef {
        name: "alien_tech",
        args: &[],
        result: Type::Num,
        doc: "the aliens' tech level, 1 - 3 (strategist.economy)",
    },
    QueryDef { name: "alien_bases", args: &[], result: Type::Num, doc: "the rival's bases on the map (alien_bases)" },
    QueryDef {
        name: "alien_outposts",
        args: &[],
        result: Type::Num,
        doc: "the rival's outposts on the map (alien_bases)",
    },
    QueryDef { name: "capital_ships", args: &[], result: Type::Num, doc: "the player's capital ships" },
    QueryDef {
        name: "systems_held",
        args: &[],
        result: Type::Num,
        doc: "systems the player holds with a base, or with a capital ship that claims the one it lies in",
    },
    QueryDef { name: "colonies", args: &[], result: Type::Num, doc: "systems settled by colony ships" },
    QueryDef { name: "prisoners_held", args: &[], result: Type::Num, doc: "habitats of people in enemy hands" },
    QueryDef { name: "prisoners_lost", args: &[], result: Type::Num, doc: "habitats of people never brought home" },
    QueryDef { name: "prisoners_rescued", args: &[], result: Type::Num, doc: "habitats of people brought home" },
    QueryDef {
        name: "fleet",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "the player's capital ships of a base type: fleet(carrier)",
    },
    QueryDef {
        name: "told",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how often the weekly report has given this tip (reports.advice.tips)",
    },
    QueryDef { name: "probes_out", args: &[], result: Type::Num, doc: "the player's probes on the map" },
    QueryDef {
        name: "alien_bases_known",
        args: &[],
        result: Type::Num,
        doc: "the rival's bases the player's sensors have in range",
    },
    QueryDef {
        name: "alien_outposts_known",
        args: &[],
        result: Type::Num,
        doc: "the rival's outposts the player's sensors have in range",
    },
    QueryDef {
        name: "bases_researching",
        args: &[],
        result: Type::Num,
        doc: "the player's bases with a research topic under way",
    },
    QueryDef {
        name: "fitted",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of this item the player's craft carry",
    },
    QueryDef {
        name: "lost",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how many of this item were lost with craft so far",
    },
    QueryDef {
        name: "sees",
        args: &[Arg::Num],
        result: Type::Bool,
        doc: "whether a base or probe sees the map's first system of a star class: sees(black_hole)",
    },
    QueryDef {
        name: "encounters",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "battles the player's craft have fought against this faction, whatever came of them",
    },
    QueryDef {
        name: "fighters_owned",
        args: &[],
        result: Type::Num,
        doc: "the player's craft without transports, at home or out",
    },
    QueryDef {
        name: "joint_raids",
        args: &[],
        result: Type::Num,
        doc:
            "raids flown together with somebody who invited the player, each fading to 0 with time (relations.invites)",
    },
    QueryDef {
        name: "met",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "battles the player flew in which there was a craft of this class",
    },
    QueryDef {
        name: "rating",
        args: &[Arg::Num],
        result: Type::Num,
        doc: "how hard this faction tries by now (escalation:; 0 without a rule for it)",
    },
];

/// The campaign schema: every id in `names` is a constant (its index), then the
/// difficulty level names (their level index, so `difficulty >= veteran` reads naturally).
/// A name that is both an id and a level keeps the id meaning.
pub fn schema(names: &[String], levels: &[String]) -> Schema {
    let mut constants: Vec<(String, f32)> = names.iter().enumerate().map(|(i, n)| (n.clone(), i as f32)).collect();
    for (i, l) in levels.iter().enumerate() {
        if !names.contains(l) {
            constants.push((l.clone(), i as f32));
        }
    }
    Schema { queries: QUERIES, constants, each: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_match_and_names_are_checked() {
        let names = [
            (id::RESEARCH, "research"),
            (id::RESEARCHING, "researching"),
            (id::HAS, "has"),
            (id::MODULE_COUNT, "module_count"),
            (id::BASES, "bases"),
            (id::MONEY, "money"),
            (id::DAY, "day"),
            (id::MONTH, "month"),
            (id::DIFFICULTY, "difficulty"),
            (id::PILOTS, "pilots"),
            (id::SCORE, "score"),
            (id::MONTH_SCORE, "month_score"),
            (id::RANDOM, "random"),
            (id::FLAG, "flag"),
            (id::SALVAGED, "salvaged"),
            (id::CRAFT, "craft"),
            (id::ARC, "arc"),
            (id::PLAN, "plan"),
            (id::RELATION, "relation"),
            (id::FIRED, "fired"),
            (id::BATTLES_WON, "battles_won"),
            (id::DEPOSIT, "deposit"),
            (id::FEATURE, "feature"),
            (id::RESEARCH_SITE, "research_site"),
            (id::SURVEY_KNOWN, "survey_known"),
            (id::OWNED, "owned"),
            (id::LANE_DISTANCE, "lane_distance"),
            (id::FACILITY_PROGRESS, "facility_progress"),
            (id::CONSTRUCTION_ATTACKS, "construction_attacks"),
            (id::BASE_DISTANCE, "base_distance"),
            (id::CENTRE_DISTANCE, "centre_distance"),
            (id::ALIEN_TECH, "alien_tech"),
            (id::ALIEN_BASES, "alien_bases"),
            (id::ALIEN_OUTPOSTS, "alien_outposts"),
            (id::CAPITAL_SHIPS, "capital_ships"),
            (id::SYSTEMS_HELD, "systems_held"),
            (id::COLONIES, "colonies"),
            (id::PRISONERS_HELD, "prisoners_held"),
            (id::PRISONERS_LOST, "prisoners_lost"),
            (id::PRISONERS_RESCUED, "prisoners_rescued"),
            (id::FLEET, "fleet"),
            (id::TOLD, "told"),
            (id::PROBES_OUT, "probes_out"),
            (id::ALIEN_BASES_KNOWN, "alien_bases_known"),
            (id::ALIEN_OUTPOSTS_KNOWN, "alien_outposts_known"),
            (id::BASES_RESEARCHING, "bases_researching"),
            (id::FITTED, "fitted"),
            (id::LOST, "lost"),
            (id::SEES, "sees"),
            (id::ENCOUNTERS, "encounters"),
            (id::MET, "met"),
            (id::RATING, "rating"),
            (id::FIGHTERS_OWNED, "fighters_owned"),
            (id::JOINT_RAIDS, "joint_raids"),
        ];
        assert_eq!(names.len(), QUERIES.len());
        for (i, n) in names {
            assert_eq!(QUERIES[i as usize].name, n);
        }
        let s = schema(&["lasers".into(), "downlink".into()], &["cadet".into(), "ranger".into()]);
        assert!(super::super::parse_condition("research(lasers) and difficulty >= ranger", &s).is_ok());
        assert!(super::super::parse("module_count(downlink) * 30", &s).is_ok());
        assert!(super::super::parse_condition("research(lazers)", &s).unwrap_err().contains("lazers"));
    }
}
