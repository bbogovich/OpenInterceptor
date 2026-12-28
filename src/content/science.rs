//! # Science stations: a neutral party on the map (data)
//!
//! `science:` makes one of the `corporations:` something else than a trader: a body that keeps a
//! network of stations, sends its research ship from one to another, and has freight brought to
//! them. It buys without counting the money, takes no side, and is attacked all the time. The
//! runtime is [`crate::campaign::science`]; a campaign without `science:` has none of it.
//!
//! ```yaml
//! science:
//!   corporation: consortium            # its `start` sites are the network
//!   voyages: {every: 4d, stay: 30h, freighters: [0, 3]}
//!   freight: {every: 3d, goods: cosmium}
//!   escorts: {max: 2, time: 12d, repel: 5%}
//!   ship: {refinery: 5, factory: 5}    # deliveries a new research ship needs
//!   attacks: {every: 7d, chance: 60%, warning: 10h, ships: 35%, raids: [{raid: science_raid, boards: yes}]}
//!   fall: {chance: 10%, rebuild: 20d, boardings: 3, raid: turned_station}
//! ```

use super::schema::{f, Field, Get, Ty, Unit};
use crate::formats::yaml::Node;

/// `science:`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScienceDef {
    /// Index into the corporations.
    pub corporation: usize,
    /// Hours between two voyages of the research ship, and how long it works at its goal.
    pub voyage_every: f32,
    pub voyage_stay: f32,
    /// How many freighters go along: least and most.
    pub freighters: [u32; 2],
    /// Hours between two loads of freight, and the raw material it orders.
    pub freight_every: f32,
    pub goods: String,
    /// Rockets it keeps as escorts at most, the hours one takes to build, and the chance an hour
    /// that they drive off whoever attacks the research ship.
    pub escorts: u32,
    pub escort_time: f32,
    pub repel: f32,
    /// Deliveries a lost research ship needs to be built again: from mines and from factories.
    pub ship_parts: [u32; 2],
    /// Hours between rolls for an attack, its chance, how long before it is seen, and the part
    /// of them that goes for the ships.
    pub attack_every: f32,
    pub attack_chance: f32,
    pub warning: f32,
    pub on_ships: f32,
    pub raids: Vec<ScienceRaid>,
    /// The chance that an attack nobody answers destroys the station; hours to rebuild it.
    pub falls: f32,
    pub rebuild: f32,
    /// After so many attackers got aboard it changes sides, and is this raid's target from then on.
    pub boardings: u32,
    pub turned: String,
}

/// One kind of attack on it.
#[derive(Debug, Clone, PartialEq)]
pub struct ScienceRaid {
    /// Id in `raids:`; its `siege` is the battle.
    pub raid: String,
    /// It wants the people: getting away with it counts as a boarding.
    pub boards: bool,
    /// It goes for the ships, not for a station.
    pub ships: bool,
    pub weight: f32,
}

impl ScienceDef {
    /// Reads `science:`, if the campaign has it.
    pub fn parse(node: Option<&Node>, corporations: &[&str], errors: &mut Vec<String>) -> Option<ScienceDef> {
        let g = Get(node?);
        let empty = Node::null(0);
        let part = |k: &str| Get(g.node(k).unwrap_or(&empty));
        let hours = |g: Get, k: &str, d: f32| g.qty(k, Unit::Time).map_or(d, |s| s / 3600.0).max(1.0);
        let share = |g: Get, k: &str, d: f32| g.qty(k, Unit::Fraction).unwrap_or(d).clamp(0.0, 1.0);
        let count = |g: Get, k: &str, d: f32| g.num(k).unwrap_or(d).max(0.0) as u32;
        let who = g.str("corporation").unwrap_or("");
        let Some(corporation) = corporations.iter().position(|c| *c == who) else {
            errors.push(format!("science.corporation: unknown corporation '{who}'"));
            return None;
        };
        let (voyages, freight, escorts) = (part("voyages"), part("freight"), part("escorts"));
        let (ship, attacks, fall) = (part("ship"), part("attacks"), part("fall"));
        let along = voyages.nums("freighters").unwrap_or_default();
        let least = along.first().copied().unwrap_or(0.0).max(0.0) as u32;
        let raids = attacks.node("raids").and_then(|n| n.as_seq()).unwrap_or(&[]);
        Some(ScienceDef {
            corporation,
            voyage_every: hours(voyages, "every", 96.0),
            voyage_stay: hours(voyages, "stay", 30.0),
            freighters: [least, along.get(1).copied().unwrap_or(3.0).max(least as f32) as u32],
            freight_every: hours(freight, "every", 72.0),
            goods: freight.str("goods").unwrap_or("").to_string(),
            escorts: count(escorts, "max", 2.0),
            escort_time: hours(escorts, "time", 288.0),
            repel: share(escorts, "repel", 0.05),
            ship_parts: [count(ship, "refinery", 5.0), count(ship, "factory", 5.0)],
            attack_every: hours(attacks, "every", 168.0),
            attack_chance: share(attacks, "chance", 0.5),
            warning: hours(attacks, "warning", 10.0),
            on_ships: share(attacks, "ships", 0.35),
            raids: raids
                .iter()
                .map(Get)
                .map(|r| ScienceRaid {
                    raid: r.str("raid").unwrap_or("").to_string(),
                    boards: r.bool("boards").unwrap_or(false),
                    ships: r.bool("ships").unwrap_or(false),
                    weight: r.num("weight").unwrap_or(1.0).max(0.0),
                })
                .collect(),
            falls: share(fall, "chance", 0.1),
            rebuild: hours(fall, "rebuild", 480.0),
            boardings: count(fall, "boardings", 3.0).max(1),
            turned: fall.str("raid").unwrap_or("").to_string(),
        })
    }

    /// The raids it names, with where: for the check that they exist.
    pub fn raid_names(&self) -> impl Iterator<Item = (&'static str, &str)> {
        let turned = (!self.turned.is_empty()).then_some(("science.fall.raid", self.turned.as_str()));
        self.raids.iter().map(|r| ("science.attacks.raids", r.raid.as_str())).chain(turned)
    }
}

/// The schema of `science:`.
pub fn fields() -> Field {
    let time = || Ty::Qty(Unit::Time);
    let share = || Ty::Qty(Unit::Fraction);
    f(
        "science",
        Ty::Struct(vec![
            f("corporation", Ty::Name, "which of the corporations it is; its start sites are its stations"),
            f(
                "voyages",
                Ty::Struct(vec![
                    f("every", time(), "time between two voyages of the research ship (4d)"),
                    f("stay", time(), "how long it works in the system it was sent to (30h)"),
                    f("freighters", Ty::Numbers(2), "how many freighters go along, least and most (0, 3)"),
                ]),
                "one research ship at a time flies from a station to a system, then to another station",
            ),
            f(
                "freight",
                Ty::Struct(vec![
                    f("every", time(), "time between two loads: ore, parts, or from station to station (3d)"),
                    f("goods", Ty::Name, "the raw material it orders from the mines"),
                ]),
                "what is brought to its stations; it pays whatever it costs",
            ),
            f(
                "escorts",
                Ty::Struct(vec![
                    f("max", Ty::Num, "rockets it keeps to escort the research ship (2)"),
                    f("time", time(), "how long one takes to build (12d)"),
                    f("repel", share(), "chance an hour, for each, to drive attackers off (5 %)"),
                ]),
                "its own rockets",
            ),
            f(
                "ship",
                Ty::Struct(vec![
                    f("refinery", Ty::Num, "deliveries from mines (5)"),
                    f("factory", Ty::Num, "deliveries from factories (5)"),
                ]),
                "what a new research ship needs once the old one is lost",
            ),
            f(
                "attacks",
                Ty::Struct(vec![
                    f("every", time(), "time between rolls (7d)"),
                    f("chance", share(), "chance per roll (50 %)"),
                    f("warning", time(), "how long before they arrive they are seen (10h)"),
                    f("ships", share(), "the part of the attacks that goes for its ships (35 %)"),
                    f(
                        "raids",
                        Ty::List(Box::new(Ty::Struct(vec![
                            f("raid", Ty::Name, "a raid; its siege is the battle"),
                            f("boards", Ty::Bool, "it wants the people: unanswered, it counts as a boarding (no)"),
                            f("ships", Ty::Bool, "it goes for the ships, not a station (no)"),
                            f("weight", Ty::Num, "how often, against the others (1)"),
                        ]))),
                        "who comes",
                    ),
                ]),
                "raids on its stations and ships",
            ),
            f(
                "fall",
                Ty::Struct(vec![
                    f("chance", share(), "chance that an attack nobody answers destroys the station (10 %)"),
                    f("rebuild", time(), "time to rebuild one (20d)"),
                    f("boardings", Ty::Num, "boardings after which it changes sides (3)"),
                    f("raid", Ty::Name, "the raid that stands for a station that has: a target on the map"),
                ]),
                "what becomes of its stations",
            ),
        ]),
        "a neutral scientific body: stations, a research ship and freight between them",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    #[test]
    fn it_reads_its_numbers_and_refuses_an_unknown_corporation() {
        let text = "corporation: c\nvoyages: {every: 2d, freighters: [1, 2]}\nattacks: {raids: [{raid: r, boards: yes, weight: 2}]}\nfall: {chance: 25%, raid: t}\n";
        let doc = yaml::parse(text).unwrap();
        let mut errors = Vec::new();
        let s = ScienceDef::parse(Some(&doc), &["a", "c"], &mut errors).unwrap();
        assert!(errors.is_empty());
        assert_eq!((s.corporation, s.voyage_every, s.freighters, s.falls), (1, 48.0, [1, 2], 0.25));
        assert_eq!((s.ship_parts, s.boardings, s.escorts), ([5, 5], 3, 2), "the defaults");
        assert!(s.raids[0].boards && !s.raids[0].ships && s.raids[0].weight == 2.0);
        assert_eq!(s.raid_names().map(|(_, r)| r).collect::<Vec<_>>(), ["r", "t"]);
        assert!(ScienceDef::parse(Some(&doc), &["a"], &mut errors).is_none() && errors.len() == 1);
        assert!(ScienceDef::parse(None, &["c"], &mut errors).is_none());
    }
}
