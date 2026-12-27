//! `probes:` — unmanned watchers the player sends to a point on the map.
//!
//! A probe is an **item** in a base's stores until it is launched. From then on it is a
//! small moving sensor: it flies to the point the player chose, stays there (or circles the
//! point, with a `patrol:`), and what comes within its `sensors` is seen as if a base were
//! there. It lasts a while and is then lost.
//!
//! The running side is `campaign::probes`.

use crate::content::schema::{f, Get, Ty, Unit};
use crate::formats::yaml::Node;

/// `probes:`.
#[derive(Debug, Clone, PartialEq)]
pub struct ProbesDef {
    /// The group of the module a base needs to launch one (none: any base can).
    pub module: Option<String>,
    /// The most in flight at once (0: no limit).
    pub max: u32,
    /// How far from the middle of the map one can be sent, map units.
    pub within: Option<f32>,
    /// How far from its base one can be sent, map units.
    pub reach: Option<f32>,
    /// Star classes that draw in a probe whose journey ends near them, from how far (map
    /// units), and how fast it then drifts there (map units an hour).
    pub hazards: Vec<String>,
    pub hazard_radius: f32,
    pub hazard_pull: f32,
    /// Whether the player can have one destroy itself, to make room for another.
    pub retire: bool,
    /// On an `uncharted` map: the share of its life after which one at a star has charted the
    /// lanes that meet there.
    pub charts_after: f32,
    /// How many lanes one probe charts in its life; `None`: all of them.
    pub charts: Option<u32>,
    pub kinds: Vec<ProbeKind>,
}

/// One kind of probe (`probes.kinds.<item>`).
#[derive(Debug, Clone, PartialEq)]
pub struct ProbeKind {
    /// The item it is while in store.
    pub item: String,
    /// How far it sees, map units.
    pub sensors: f32,
    /// The least and the most hours it lasts.
    pub life: [f32; 2],
    /// Map units an hour.
    pub speed: f32,
    /// The most of this kind in flight at once (0: no limit of its own).
    pub max: u32,
    pub patrol: Option<Patrol>,
}

/// How a probe circles the point it was sent to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patrol {
    pub radius: f32,
    /// Corners of the circle it flies.
    pub points: u32,
    /// Map units an hour while circling.
    pub speed: f32,
}

impl ProbesDef {
    /// Reads `probes:`.
    pub(super) fn parse(node: Option<Node>) -> Option<ProbesDef> {
        let node = node?;
        let g = Get(&node);
        let kinds = g.node("kinds").and_then(|n| n.as_map()).unwrap_or(&[]);
        let kinds = kinds.iter().map(|(item, n)| {
            let k = Get(n);
            let patrol = k.node("patrol").map(Get).map(|p| Patrol {
                radius: p.num("radius").unwrap_or(1000.0).max(0.0),
                points: p.num("points").unwrap_or(8.0).clamp(3.0, 64.0) as u32,
                speed: p.num("speed").unwrap_or(50.0).max(0.0),
            });
            ProbeKind {
                item: item.to_string(),
                sensors: k.num("sensors").unwrap_or(1000.0).max(0.0),
                life: super::colony::hour_range(k, "life", [504.0, 840.0]),
                speed: k.num("speed").unwrap_or(1000.0).max(1.0),
                max: k.num("max").unwrap_or(0.0).max(0.0) as u32,
                patrol,
            }
        });
        let kinds = kinds.collect();
        Some(ProbesDef {
            module: g.str("module").map(str::to_string),
            max: g.num("max").unwrap_or(0.0).max(0.0) as u32,
            within: g.num("within"),
            reach: g.num("reach"),
            hazards: g.list("hazards"),
            hazard_radius: g.num("hazard_radius").unwrap_or(0.0).max(0.0),
            hazard_pull: g.num("hazard_pull").unwrap_or(50.0).max(0.1),
            retire: g.bool("retire").unwrap_or(false),
            charts: g.num("charts").map(|n| n.max(0.0) as u32),
            charts_after: g.qty("charts_after", Unit::Fraction).unwrap_or(0.5).clamp(0.0, 1.0),
            kinds,
        })
    }

    /// Its keys.
    pub(super) fn schema() -> Ty {
        Ty::Struct(vec![
            f("module", Ty::Name, "group of the module a base needs to launch one (none: any base can)"),
            f("max", Ty::Num, "the most in flight at once (0: no limit)"),
            f("within", Ty::Num, "how far from the middle of the map one can be sent, map units (anywhere)"),
            f("reach", Ty::Num, "how far from its base one can be sent, map units (anywhere)"),
            f(
                "hazards",
                Ty::List(Box::new(Ty::Name)),
                "star classes that draw in a probe sent near them, and swallow it",
            ),
            f("hazard_radius", Ty::Num, "how near, map units (0)"),
            f("hazard_pull", Ty::Num, "how fast it drifts in, map units an hour (50)"),
            f(
                "charts_after",
                Ty::Qty(Unit::Fraction),
                "the share of its life after which a probe has charted the lanes of the stars it watches, on an uncharted map (50 %)",
            ),
            f("charts", Ty::Num, "how many lanes one probe charts, on an uncharted map (all that meet at the stars it watches)"),
            f("retire", Ty::Bool, "whether the player can have one destroy itself, which makes room for another (no)"),
            f(
                "kinds",
                Ty::Dict(Box::new(Ty::Struct(vec![
                    f("sensors", Ty::Num, "how far it sees, map units (1000)"),
                    f("life", Ty::List(Box::new(Ty::Qty(Unit::Time))), "[least, most] time it lasts ([21d, 35d])"),
                    f("speed", Ty::Num, "map units an hour (1000)"),
                    f("max", Ty::Num, "the most of this kind in flight at once (0: no limit)"),
                    f(
                        "patrol",
                        Ty::Struct(vec![
                            f("radius", Ty::Num, "map units from the point it was sent to (1000)"),
                            f("points", Ty::Num, "corners of its circle (8)"),
                            f("speed", Ty::Num, "map units an hour while circling (50)"),
                        ]),
                        "it circles the point it was sent to; without this it stays there",
                    ),
                ]))),
                "the kinds, by the item each is while in store",
            ),
        ])
    }
}

impl super::StrategyDef {
    /// Names in `probes:` that do not exist in the strategy layer.
    pub(super) fn check_probes(&self, errors: &mut Vec<String>) {
        let Some(p) = self.probes.as_ref() else { return };
        if let Some(m) = p.module.as_ref().filter(|m| !self.modules.iter().any(|x| &x.group == *m)) {
            errors.push(format!("probes.module: no module is of the group '{m}'"));
        }
        for h in p.hazards.iter().filter(|h| !self.star_classes.iter().any(|c| &c.id == *h)) {
            errors.push(format!("probes.hazards: unknown star class '{h}'"));
        }
        for k in p.kinds.iter().filter(|k| self.item(&k.item).is_none()) {
            errors.push(format!("probes.kinds: unknown item '{}'", k.item));
        }
    }
}
