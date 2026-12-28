//! `colony_ships:` and `prisoners:`: the settlers' ships, and what becomes of people the
//! enemy carries off.
//!
//! A **colony ship** belongs to nobody in the war. Now and then one comes from Earth to
//! settle a system that has been surveyed and where people can live. On its way it may be
//! attacked; each kind of attacker is one entry of `raiders:`, with a mission of its own,
//! because what they want differs (loot, or people).
//!
//! **Prisoners** are taken in any battle whose mission says `prisoners: true`. After a
//! while the campaign learns where they are held: one of the raids in `rescues:` is put on
//! the map, and it is there for as long as that raid `stays`.
//!
//! The running side of both is `campaign::colony`.

use crate::content::schema::{f, Get, Ty, Unit};
use crate::formats::yaml::Node;
use crate::script::action::{self, Action};

/// `colony_ships:`.
#[derive(Debug, Clone, PartialEq)]
pub struct ColonyShipsDef {
    /// The least and the most hours between two of them.
    pub every: [f32; 2],
    /// Map units an hour.
    pub speed: f32,
    /// The system they enter by; none: that of the player's first base.
    pub from: Option<String>,
    /// The chance that one is attacked on its way.
    pub attack: f32,
    pub raiders: Vec<ColonyRaider>,
    /// What a new colony brings.
    pub founded: Vec<Action>,
    /// Names of the ships, in order, then from the start again.
    pub names: Vec<String>,
}

/// One kind of attacker (`colony_ships.raiders`).
#[derive(Debug, Clone, PartialEq)]
pub struct ColonyRaider {
    pub mission: String,
    /// How likely against the others.
    pub weight: f32,
    /// The chance that the attack succeeds when nobody flies the defence.
    pub loss: f32,
    /// A successful attack destroys the ship; otherwise it goes on, poorer.
    pub fatal: bool,
    /// People taken by a successful attack that nobody flew, in habitats: least and most.
    pub prisoners: [u32; 2],
    /// What such an attack costs the player (a flown battle has its own outcome).
    pub lost: Vec<Action>,
}

/// `prisoners:`.
#[derive(Debug, Clone, PartialEq)]
pub struct PrisonersDef {
    /// The least and the most hours until the report of where they are held.
    pub report: [f32; 2],
    /// The raids that are rescues (each with a `stays:`); one is drawn.
    pub rescues: Vec<String>,
    /// What bringing them home, and what losing them, does.
    pub rescued: Vec<Action>,
    pub lost: Vec<Action>,
}

/// `[least, most]` hours, from a list of two times.
pub(super) fn hour_range(g: Get, key: &str, default: [f32; 2]) -> [f32; 2] {
    let v: Vec<f32> = g
        .list(key)
        .iter()
        .filter_map(|t| crate::content::schema::quantity(t, Unit::Time).ok())
        .map(|s| s / 3600.0)
        .collect();
    match v[..] {
        [lo, hi] => [lo.max(0.0), hi.max(lo).max(0.0)],
        _ => default,
    }
}

/// The campaign actions listed under `key`.
pub(super) fn actions(g: Get, at: &str, key: &str, errors: &mut Vec<String>) -> Vec<Action> {
    let mut out = Vec::new();
    for text in g.list(key) {
        match action::parse(&text, action::EVENT_ACTIONS) {
            Ok(a) => out.push(a),
            Err(e) => errors.push(format!("{at}.{key}: {e}")),
        }
    }
    out
}

impl ColonyShipsDef {
    /// Reads `colony_ships:`.
    pub(super) fn parse(node: Option<Node>, errors: &mut Vec<String>) -> Option<ColonyShipsDef> {
        let node = node?;
        let g = Get(&node);
        let raiders = g.node("raiders").and_then(|n| n.as_seq()).unwrap_or(&[]);
        let raiders = raiders.iter().enumerate().map(|(k, n)| {
            let r = Get(n);
            let people = r.nums("prisoners").unwrap_or_default();
            let least = people.first().copied().unwrap_or(0.0).max(0.0) as u32;
            ColonyRaider {
                mission: r.str("mission").unwrap_or("").to_string(),
                weight: r.num("weight").unwrap_or(1.0).max(0.0),
                loss: r.qty("loss", Unit::Fraction).unwrap_or(0.5).clamp(0.0, 1.0),
                fatal: r.bool("fatal").unwrap_or(true),
                prisoners: [least, people.get(1).map_or(least, |v| (*v as u32).max(least))],
                lost: actions(r, &format!("colony_ships.raiders[{k}]"), "lost", errors),
            }
        });
        let raiders = raiders.collect();
        Some(ColonyShipsDef {
            every: hour_range(g, "every", [2160.0, 4320.0]),
            speed: g.num("speed").unwrap_or(100.0).max(1.0),
            from: g.str("from").map(str::to_string),
            attack: g.qty("attack", Unit::Fraction).unwrap_or(0.5).clamp(0.0, 1.0),
            raiders,
            founded: actions(g, "colony_ships", "founded", errors),
            names: g.list("names"),
        })
    }

    /// Its keys.
    pub(super) fn schema() -> Ty {
        let time_pair = || Ty::List(Box::new(Ty::Qty(Unit::Time)));
        Ty::Struct(vec![
            f("every", time_pair(), "[least, most] time between two ([90d, 180d])"),
            f("speed", Ty::Num, "map units an hour (100)"),
            f("from", Ty::Name, "the system they enter by (that of the first base)"),
            f("attack", Ty::Qty(Unit::Fraction), "the chance that one is attacked on its way (0.5)"),
            f(
                "raiders",
                Ty::List(Box::new(Ty::Struct(vec![
                    f("mission", Ty::Name, "the mission of its defence"),
                    f("weight", Ty::Num, "how likely against the others (1)"),
                    f("loss", Ty::Qty(Unit::Fraction), "the chance it succeeds when nobody flies the defence (0.5)"),
                    f("fatal", Ty::Bool, "success destroys the ship; no: it goes on (yes)"),
                    f("prisoners", Ty::Numbers(2), "[least, most] habitats taken when nobody flew ([0, 0])"),
                    f("lost", action_list(), "what success costs when nobody flew"),
                ]))),
                "who attacks them",
            ),
            f("founded", action_list(), "what a new colony brings"),
            f("names", Ty::List(Box::new(Ty::Text)), "the ships' names, in order"),
        ])
    }
}

impl PrisonersDef {
    /// Reads `prisoners:`.
    pub(super) fn parse(node: Option<Node>, errors: &mut Vec<String>) -> Option<PrisonersDef> {
        let node = node?;
        let g = Get(&node);
        Some(PrisonersDef {
            report: hour_range(g, "report", [144.0, 336.0]),
            rescues: g.list("rescues"),
            rescued: actions(g, "prisoners", "rescued", errors),
            lost: actions(g, "prisoners", "lost", errors),
        })
    }

    /// Its keys.
    pub(super) fn schema() -> Ty {
        Ty::Struct(vec![
            f(
                "report",
                Ty::List(Box::new(Ty::Qty(Unit::Time))),
                "[least, most] time until it is known where they are held ([6d, 14d])",
            ),
            f("rescues", Ty::List(Box::new(Ty::Name)), "raids that are rescues, each with `stays:`; one is drawn"),
            f("rescued", action_list(), "what bringing them home does"),
            f("lost", action_list(), "what losing them does"),
        ])
    }
}

/// A list of campaign actions.
fn action_list() -> Ty {
    Ty::List(Box::new(Ty::Text))
}

impl super::StrategyDef {
    /// Whether people can live in the system `id` of star class `class`: the map says so,
    /// or the class does (the only way for a generated map).
    pub fn habitable(&self, id: &str, class: &str) -> bool {
        let system = self.map.systems.iter().find(|s| s.id == id).and_then(|s| s.habitable);
        system.unwrap_or_else(|| self.star_classes.iter().any(|c| c.id == class && c.habitable))
    }

    /// Names in `colony_ships:` and `prisoners:` that do not exist in the strategy layer.
    pub(super) fn check_colonies(&self, errors: &mut Vec<String>) {
        if let Some(from) = self.colony_ships.as_ref().and_then(|c| c.from.as_ref()) {
            if !self.map.systems.is_empty() && !self.map.systems.iter().any(|s| &s.id == from) {
                errors.push(format!("colony_ships.from: unknown system '{from}'"));
            }
        }
        for id in self.prisoners.iter().flat_map(|p| &p.rescues) {
            match self.raids.iter().find(|r| &r.id == id) {
                None => errors.push(format!("prisoners.rescues: unknown raid '{id}'")),
                Some(r) if r.stays.is_none() => {
                    errors.push(format!("prisoners.rescues: raid '{id}' needs `stays:` (how long they are held)"))
                }
                Some(_) => {}
            }
        }
    }
}
