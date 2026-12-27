//! `visitors:` — craft that belong to nobody on the map and only pass through.
//!
//! A raid has a target. A visitor has an itinerary: it comes in from the edge of the map,
//! stops at a few stars, and leaves by the way it came. It flies straight, whatever the map's
//! `travel:` says, and looks for no quarrel; but what it meets on its way it may fire on.
//!
//! Each flight names a raid (`raids.<id>`), which gives it its name, speed and battle, so the
//! rest of the campaign can treat it as a contact like any other. The running side is
//! `campaign::visitors`. A campaign without this section has no visitors.

use super::{colony::hour_range, Raid};
use crate::content::schema::{f, Get, Ty, Unit};
use crate::formats::yaml::Node;

/// `visitors:`.
#[derive(Debug, Clone, PartialEq)]
pub struct VisitorsDef {
    pub flights: Vec<VisitorFlight>,
    /// How near something must pass to be noticed, map units.
    pub notices: f32,
}

/// One kind of flight (`visitors.flights.<raid>`). Times are in hours.
#[derive(Debug, Clone, PartialEq)]
pub struct VisitorFlight {
    /// Index into the campaign's raids.
    pub raid: usize,
    /// None come before this hour of the campaign.
    pub first: f32,
    /// Between one and the next, at least and at most.
    pub every: [f32; 2],
    /// How many stars it visits.
    pub stars: [u32; 2],
    /// How long it stays at each.
    pub stay: [f32; 2],
    /// The most on the map at once.
    pub max: u32,
    /// The chance that it fires on something it meets, and for how long.
    pub engage: f32,
    pub siege: f32,
    /// The missions flown when it is caught attacking a convoy or a survey ship. (At a
    /// facility: the raid's `siege:`.)
    pub convoy: Option<String>,
    pub survey: Option<String>,
    /// The mission flown when another visitor is at the same place: one battle with both.
    pub together: Option<String>,
}

/// Two whole numbers, the least and the most.
fn counts(g: Get, key: &str, default: [u32; 2]) -> [u32; 2] {
    let v: Vec<u32> = g.list(key).iter().filter_map(|t| t.parse().ok()).collect();
    match v[..] {
        [lo, hi] => [lo, hi.max(lo)],
        _ => default,
    }
}

impl VisitorsDef {
    /// Reads `visitors:`.
    pub(super) fn parse(node: Option<Node>, raids: &[Raid], errors: &mut Vec<String>) -> Option<VisitorsDef> {
        let node = node?;
        let g = Get(&node);
        let mut flights = Vec::new();
        for (id, n) in g.map("flights") {
            let Some(raid) = raids.iter().position(|r| r.id == *id) else {
                errors.push(format!("visitors.flights: unknown raid '{id}'"));
                continue;
            };
            let k = Get(n);
            let hours = |key: &str, or: f32| super::hours(k, key).unwrap_or(or).max(0.0);
            flights.push(VisitorFlight {
                raid,
                first: hours("first", 0.0),
                every: hour_range(k, "every", [480.0, 960.0]),
                stars: counts(k, "stars", [1, 3]),
                stay: hour_range(k, "stay", [8.0, 16.0]),
                max: k.num("max").unwrap_or(1.0).max(0.0) as u32,
                engage: k.qty("engage", Unit::Fraction).unwrap_or(0.0).clamp(0.0, 1.0),
                siege: hours("siege", 6.0),
                convoy: k.str("convoy").map(str::to_string),
                survey: k.str("survey").map(str::to_string),
                together: k.str("together").map(str::to_string),
            });
        }
        Some(VisitorsDef { flights, notices: g.num("notices").unwrap_or(150.0).max(0.0) })
    }

    /// Every mission it names, with the key that names it.
    pub fn missions(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.flights.iter().flat_map(|x| {
            [("convoy", &x.convoy), ("survey", &x.survey), ("together", &x.together)]
                .into_iter()
                .filter_map(|(k, m)| Some((k, m.as_deref()?)))
        })
    }

    /// Its keys.
    pub(super) fn schema() -> Ty {
        let times = || Ty::List(Box::new(Ty::Qty(Unit::Time)));
        Ty::Struct(vec![
            f("notices", Ty::Num, "how near a ship must pass to be met, map units (150)"),
            f(
                "flights",
                Ty::Dict(Box::new(Ty::Struct(vec![
                    f("first", Ty::Qty(Unit::Time), "none come before this time of the campaign (0)"),
                    f("every", times(), "[least, most] time between one and the next ([20d, 40d])"),
                    f("stars", Ty::Numbers(2), "[least, most] stars it visits ([1, 3])"),
                    f("stay", times(), "[least, most] time at each ([8h, 16h])"),
                    f("max", Ty::Num, "the most on the map at once (1)"),
                    f("engage", Ty::Qty(Unit::Fraction), "chance that it fires on what it meets (0)"),
                    f("siege", Ty::Qty(Unit::Time), "for how long, before it goes on (6h)"),
                    f("convoy", Ty::Name, "mission when it is caught attacking a convoy (logistics.ambush_mission)"),
                    f(
                        "survey",
                        Ty::Name,
                        "mission when it is caught attacking a survey ship (logistics.survey_mission)",
                    ),
                    f("together", Ty::Name, "mission when another visitor is at the same place: both in one battle"),
                ]))),
                "the kinds of flight, by the raid (raids.<id>) that gives each its name, speed and battle",
            ),
        ])
    }
}
