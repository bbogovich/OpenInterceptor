//! Reading a save's records: one function for each kind of thing in the document, each
//! checking its indices against the loaded rules. [`super::read`] puts them together.

use super::super::capital::{Duty, ShipState};
use super::super::labs::Study;
use super::super::*;
use crate::content::schema::Get;
use crate::content::strategy::StrategyDef;
use crate::formats::yaml::Node;

use super::SECTIONS;

/// Refuses a save with a section of another version than this app reads.
pub(super) fn check_sections(g: Get) -> Result<(), String> {
    // Each subsystem's version must be the one this app reads (saves made before the
    // sections were versioned have none and load as before).
    if let Some(sec) = g.node("sections").map(Get) {
        for (name, version) in SECTIONS {
            if let Some(v) = sec.num(name) {
                if v as u32 != version {
                    return Err(format!("save: its {name} section is version {v}; this app reads version {version}"));
                }
            }
        }
    }
    Ok(())
}

/// The refusal of a save that names something the loaded rules do not have.
pub(super) fn bad(what: &str) -> String {
    format!("save: {what} does not match the loaded rules (was a mod changed?)")
}

/// The number at `k`, or 0 when it is missing or unreadable.
pub(super) fn field(g: Get, k: &str) -> f64 {
    g.str(k).and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0)
}

/// The index at `k`, refused unless it is below `len`.
fn index(g: Get, k: &str, len: usize, what: &str) -> Result<usize, String> {
    let i = field(g, k) as usize;
    if i < len {
        Ok(i)
    } else {
        Err(bad(what))
    }
}

/// The sequence at `key` (empty when there is none).
pub(super) fn list<'a>(g: Get<'a>, key: &str) -> &'a [Node] {
    g.node(key).and_then(|n| n.as_seq()).unwrap_or(&[])
}

/// The numbers of a sequence; what is not a number is left out.
pub(super) fn numbers(node: &Node) -> Vec<f64> {
    node.as_seq().unwrap_or(&[]).iter().filter_map(|x| x.as_str()?.parse().ok()).collect()
}

/// Map points from a flat list of coordinates.
pub(super) fn tempo(node: &Node, def: &StrategyDef) -> crate::campaign::tempo::Plan {
    let g = Get(node);
    let last = g.str("last");
    // (Hours are written in full: `num` would round them.)
    let hour = |k: &str| g.str(k).and_then(|t| t.parse::<f64>().ok());
    crate::campaign::tempo::Plan {
        month: g.num("month").map(|m| m as u32),
        due: g.node("due").map(super::numbers).unwrap_or_default(),
        climax: hour("climax"),
        last: def.raids.iter().position(|r| Some(r.id.as_str()) == last),
        alarm: hour("alarm"),
    }
}

/// Lane waypoints, `[x0, y0, x1, y1, …]`.
pub(super) fn waypoints(node: &Node) -> Vec<[f32; 2]> {
    numbers(node).chunks_exact(2).map(|p| [p[0] as f32, p[1] as f32]).collect()
}

/// What an ambushed craft was doing.
fn orders(node: &Node) -> crate::campaign::ambush::Orders {
    let g = Get(node);
    crate::campaign::ambush::Orders {
        target: g.num("target").map_or(u32::MAX, |v| v as u32),
        patrol: g.node("patrol").map(waypoints).and_then(|p| p.first().copied()),
        route: g.node("route").map(waypoints).unwrap_or_default(),
    }
}

/// The probes (saves from before 0.22.79 have none); one of a kind that is gone is left out.
pub(super) fn probes(node: &Node, def: &StrategyDef) -> super::super::probes::Probes {
    use super::super::probes::{Probe, Probes};
    let kinds = def.probes.as_ref().map_or(0, |p| p.kinds.len());
    let g = Get(node);
    let one = |x: &Node| {
        let x = Get(x);
        let at = |k: &str| x.node(k).map(waypoints).and_then(|p| p.first().copied());
        Some(Probe {
            name: x.str("name").unwrap_or("").to_string(),
            kind: Some(field(x, "kind") as usize).filter(|k| *k < kinds)?,
            pos: at("pos")?,
            dest: at("dest")?,
            corner: x.num("corner").map(|v| v as u32),
            caught: field(x, "caught") > 0.0,
            charted: field(x, "charted") as u32,
            // (Before 0.22.115 the launch was not kept: as if it had the longest life of its kind.)
            launched: x.num("launched").map_or_else(
                || {
                    let life = def
                        .probes
                        .as_ref()
                        .map_or(0.0, |p| p.kinds.get(field(x, "kind") as usize).map_or(0.0, |k| k.life[1]));
                    field(x, "expires") - life as f64
                },
                |v| v as f64,
            ),
            expires: field(x, "expires"),
        })
    };
    Probes { list: list(g, "list").iter().filter_map(one).collect(), sent: field(g, "sent") as u32 }
}

/// The visitors (saves from before 0.22.109 have none). When a kind of flight is new, the
/// campaign sets its first time itself, and so for all after it: they are kept in order.
pub(super) fn visitors(node: &Node, def: &StrategyDef) -> super::super::visitors::Visitors {
    use super::super::visitors::{Tour, Visitors};
    let g = Get(node);
    let next = g.map("next");
    let flights = def.visitors.iter().flat_map(|v| &v.flights);
    let hour = |raid: &str| next.iter().find(|(id, _)| id == raid)?.1.as_str()?.parse::<f64>().ok();
    let tour = |x: &Node| {
        let x = Get(x);
        Some(Tour {
            contact: field(x, "contact") as u32,
            stops: x.node("stops").map(waypoints).unwrap_or_default(),
            home: x.node("home").map(waypoints)?.first().copied()?,
            until: x.str("until").and_then(|t| t.parse().ok()),
            leaving: x.bool("leaving").unwrap_or(false),
        })
    };
    Visitors {
        next: flights.map_while(|f| hour(&def.raids[f.raid].id)).collect(),
        tours: list(g, "tours").iter().filter_map(tour).collect(),
    }
}

/// What the reports remember (saves from before `reports:` have nothing).
pub(super) fn reports(node: &Node, systems: usize) -> super::super::reports::ReportLog {
    let g = Get(node);
    let counts = |k: &str| -> Vec<(String, u32)> {
        list(g, k).iter().map(Get).filter_map(|x| Some((x.str("id")?.to_string(), field(x, "count") as u32))).collect()
    };
    let numbers_of = |k: &str| g.node(k).map(numbers).unwrap_or_default();
    let missions = numbers_of("missions");
    super::super::reports::ReportLog {
        week: field(g, "week") as u32,
        since_news: field(g, "since_news") as u32,
        told: counts("told"),
        last_tip: g.str("last_tip").map(str::to_string),
        story: g.str("story").map(str::to_string),
        printed: counts("printed"),
        missions: [0, 1, 2].map(|k| missions.get(k).copied().unwrap_or(0.0) as u32),
        paid: g.str("paid").and_then(|v| v.parse().ok()),
        outposts: numbers_of("outposts").iter().map(|x| *x as usize).filter(|x| *x < systems).collect(),
    }
}

/// The colony ships, the colonies and the prisoners (saves from before 0.22.77 have none).
pub(super) fn colonies(node: &Node, systems: usize) -> super::super::colony::Colonies {
    use super::super::colony::{Captives, Colonies, ColonyShip};
    let g = Get(node);
    let counts = g.node("counts").map(numbers).unwrap_or_default();
    let count = |k: usize| counts.get(k).copied().unwrap_or(0.0) as u32;
    let ship = |x: &Node| {
        let x = Get(x);
        Some(ColonyShip {
            name: x.str("name").unwrap_or("").to_string(),
            system: Some(field(x, "system") as usize).filter(|s| *s < systems)?,
            pos: x.node("pos").map(waypoints).and_then(|p| p.first().copied()).unwrap_or_default(),
            route: x.node("route").map(waypoints).unwrap_or_default(),
            attack: x.node("attack").map(pair).map(|[r, left]| (r as usize, left as f32)),
            held: x.bool("held").unwrap_or(false),
            condition: x.num("condition").unwrap_or(1.0),
            raider: x.num("raider").map(|r| r as u32),
        })
    };
    let captives = |x: &Node| {
        let x = Get(x);
        Captives {
            habitats: field(x, "habitats") as u32,
            report_at: field(x, "report_at"),
            contact: x.num("contact").map(|v| v as u32),
        }
    };
    Colonies {
        next_at: g.str("next_at").and_then(|t| t.parse().ok()),
        ships: list(g, "ships").iter().filter_map(ship).collect(),
        settled: g.node("settled").map(numbers).unwrap_or_default().iter().map(|v| *v as usize).collect(),
        captives: list(g, "captives").iter().map(captives).collect(),
        sent: count(0),
        lost: count(1),
        rescued: count(2),
    }
}

/// A product written as `item:3`, `hull:0` or `pilot:2`.
fn product(t: &str, def: &StrategyDef) -> Result<Product, String> {
    match t.split_once(':') {
        Some(("item", i)) => i.parse::<usize>().ok().filter(|i| *i < def.items.len()).map(Product::Item),
        Some(("hull", h)) => h.parse::<usize>().ok().filter(|h| *h < def.hulls.len()).map(Product::Hull),
        Some(("pilot", p)) => p.parse::<usize>().ok().map(Product::Pilot),
        _ => None,
    }
    .ok_or_else(|| bad("a product"))
}

/// The index at `k`, if there is one.
fn optional(g: Get, k: &str) -> Option<usize> {
    g.str(k).and_then(|t| t.parse::<usize>().ok())
}

/// A pilot or a recruit.
pub(super) fn pilot(p: &Node, def: &StrategyDef) -> Pilot {
    let p = Get(p);
    Pilot {
        name: p.str("name").unwrap_or("").to_string(),
        stats: {
            let saved = p.node("stats").map(numbers).unwrap_or_default();
            // A stat the save does not know (a mod added it) starts at its lowest.
            let all = def.pilots.as_ref().map_or(&[][..], |r| &r.stats);
            let mut v: Vec<f32> = saved.into_iter().map(|x| x as f32).collect();
            v.extend(all.iter().skip(v.len()).map(|(_, range)| range[0]));
            v
        },
        experience: field(p, "experience") as f32,
        kills: field(p, "kills") as u32,
        missions: field(p, "missions") as u32,
        state: match p.str("state").unwrap_or("ready") {
            "dead" => PilotState::Dead,
            "arriving" => PilotState::Arriving,
            t => match t.strip_prefix("injured:").and_then(|h| h.parse().ok()) {
                Some(h) => PilotState::Injured(h),
                None => PilotState::Ready,
            },
        },
        craft: optional(p, "craft"),
        // Saves from before 0.16.7 have no flag: not training.
        training: p.str("training") == Some("yes"),
        health: field(p, "health") as f32,
        max_health: field(p, "max_health") as f32,
        trained: field(p, "trained") as f32,
        points: p.str("points").and_then(|t| t.parse().ok()).unwrap_or_else(|| field(p, "kills") as f32),
        // (Saves before app 0.22.67 have no faces.)
        face: match p.num("face") {
            Some(k) => k as usize,
            None => super::face_of(p.str("name").unwrap_or(""), &[]),
        },
    }
}

/// A star system of the map.
pub(super) fn system(x: &Node) -> StarSystem {
    let x = Get(x);
    let p = x.node("pos").map(numbers).unwrap_or_default();
    StarSystem {
        id: x.str("id").unwrap_or("").into(),
        name: x.str("name").unwrap_or("").into(),
        pos: [p.first().copied().unwrap_or(0.0) as f32, p.get(1).copied().unwrap_or(0.0) as f32],
        class: x.str("class").unwrap_or("").into(),
        hidden: x.bool("hidden").unwrap_or(false),
        planets: x.num("planets").map_or(0, |n| n.clamp(0.0, 255.0) as u8),
    }
}

/// A base's modules, or the parts it has built for ships.
fn module_list(b: Get, key: &str, def: &StrategyDef) -> Result<Vec<ModuleInst>, String> {
    let mut out = Vec::new();
    for m in list(b, key) {
        let v = numbers(m);
        let module = v.first().copied().unwrap_or(f64::MAX) as usize;
        if module >= def.modules.len() {
            return Err(bad("a module"));
        }
        out.push(ModuleInst {
            module,
            ready_at: v.get(1).copied().unwrap_or(0.0),
            wrecked: v.get(2).is_some_and(|w| *w != 0.0),
            // (One past the points there are is placed anew: `BaseView::places`.)
            slot: v.get(3).filter(|s| **s >= 0.0).map(|s| *s as usize),
            upgrade: match (v.get(4), v.get(5)) {
                (Some(to), Some(at)) if (*to as usize) < def.modules.len() => Some((*to as usize, *at)),
                _ => None,
            },
        });
    }
    Ok(out)
}

/// A base with its modules, queue and store. `systems` is how many the map has.
pub(super) fn base(b: &Node, def: &StrategyDef, systems: usize) -> Result<Base, String> {
    let b = Get(b);
    let modules = module_list(b, "modules", def)?;
    // (Saves before app 0.22.77 have no parts and no ships.)
    let parts = module_list(b, "parts", def)?;
    let ship = b.node("ship").filter(|x| Get(x).node("pos").is_some()).map(Get).map(|x| {
        let p = x.node("pos").map(numbers).unwrap_or_default();
        ShipState {
            pos: [p.first().copied().unwrap_or(0.0) as f32, p.get(1).copied().unwrap_or(0.0) as f32],
            route: x.node("route").map(waypoints).unwrap_or_default(),
            duty: if x.str("duty") == Some("escort") { Duty::Escort } else { Duty::Station },
        }
    });
    let mut jobs = Vec::new();
    for j in b.node("jobs").and_then(|n| n.as_seq()).unwrap_or(&[]) {
        let j = Get(j);
        jobs.push(Job {
            product: product(j.str("product").unwrap_or(""), def)?,
            left: field(j, "left") as f32,
            count: field(j, "count") as u32,
            started: j.bool("started").unwrap_or(false),
            // (Older saves have none: the level new jobs start at.)
            priority: def
                .priorities
                .as_ref()
                .map_or(0, |p| j.num("priority").map_or(p.start, |v| v.max(0.0) as usize).min(p.levels.len() - 1)),
        });
        jobs.retain(|j| j.count > 0);
    }
    let mut stock = Vec::new();
    for st in b.node("stock").and_then(|n| n.as_seq()).unwrap_or(&[]) {
        let v = numbers(st);
        let item = v.first().copied().unwrap_or(f64::MAX) as usize;
        if item >= def.items.len() {
            return Err(bad("an item in store"));
        }
        stock.push((item, v.get(1).copied().unwrap_or(0.0) as u32));
    }
    let research = optional(b, "research");
    if research.is_some_and(|t| t >= def.research.len()) {
        return Err(bad("a research topic"));
    }
    // (Saves from before 0.22.150 have only the one topic; the laboratories are counted anew.)
    let mut studies = Vec::new();
    for s in b.node("studies").and_then(|n| n.as_seq()).unwrap_or(&[]) {
        let v = numbers(s);
        let topic = v.first().copied().unwrap_or(f64::MAX) as usize;
        if topic >= def.research.len() {
            return Err(bad("a research topic"));
        }
        studies.push(Study { topic, labs: v.get(1).copied().unwrap_or(0.0) as usize });
    }
    if studies.is_empty() {
        studies.extend(research.map(|topic| Study { topic, labs: 0 }));
    }
    // (Older saves have none; a topic the pack no longer has is put down.)
    let slot = |n: &Node| n.as_str().and_then(|x| x.parse::<usize>().ok()).filter(|&t| t < def.research.len());
    let slots = list(b, "slots").iter().map(slot).collect();
    Ok(Base {
        name: b.str("name").unwrap_or("").into(),
        base_type: index(b, "type", def.base_types.len(), "a base type")?,
        system: index(b, "system", systems, "a system")?,
        modules,
        parts,
        ship,
        studies,
        slots,
        jobs,
        stock,
        ready_at: field(b, "ready_at"),
        // The hub's hull (app NEXT; older saves: whole).
        hull: b.num("hull").unwrap_or_else(|| def.base_types.get(field(b, "type") as usize).map_or(0.0, |t| t.hull)),
    })
}

/// A fit, as [`super::fit_node`] writes it.
fn fit_of(k: Get, def: &StrategyDef) -> Result<Vec<(String, usize)>, String> {
    let mut fit = Vec::new();
    for x in k.node("fit").and_then(|n| n.as_seq()).unwrap_or(&[]) {
        let item = index(Get(x), "item", def.items.len(), "a fitted item")?;
        fit.push((Get(x).str("slot").unwrap_or("").to_string(), item));
    }
    Ok(fit)
}

/// A saved ship configuration.
pub(super) fn config(k: &Node, def: &StrategyDef) -> Result<ShipConfig, String> {
    let k = Get(k);
    let hull = index(k, "hull", def.hulls.len(), "a hull")?;
    Ok(ShipConfig { name: k.str("name").unwrap_or("").into(), hull, fit: fit_of(k, def)? })
}

/// A craft, based at one of the `bases` bases.
pub(super) fn craft(k: &Node, def: &StrategyDef, bases: usize) -> Result<Craft, String> {
    let k = Get(k);
    let fit = fit_of(k, def)?;
    let away = k.node("away").filter(|n| !n.is_null()).map(numbers).map(|v| {
        (
            v.first().copied().unwrap_or(0.0) as u32,
            [v.get(1).copied().unwrap_or(0.0) as f32, v.get(2).copied().unwrap_or(0.0) as f32],
        )
    });
    Ok(Craft {
        name: k.str("name").unwrap_or("").into(),
        hull: index(k, "hull", def.hulls.len(), "a hull")?,
        base: index(k, "base", bases, "a craft's base")?,
        fit,
        away,
        route: k.node("route").map(waypoints).unwrap_or_default(),
        short: list(k, "short")
            .iter()
            .filter_map(|x| {
                let item = def.item(Get(x).str("item")?)?;
                Some((item, Get(x).num("count")? as u32))
            })
            .collect(),
        bare: k.list("bare"),
        wear: list(k, "wear")
            .iter()
            .filter_map(|x| Some((Get(x).str("part")?.to_string(), Get(x).num("left")?)))
            .collect(),
        adrift: k.bool("adrift").unwrap_or(false),
        fuel: k.num("fuel"),
        leads: k.bool("leads").unwrap_or(false),
        resumes: k.node("resumes").filter(|n| !n.is_null()).map(orders),
        patrol: k
            .node("patrol")
            .filter(|n| !n.is_null())
            .map(numbers)
            .filter(|v| v.len() == 2)
            .map(|v| [v[0] as f32, v[1] as f32]),
        condition: k
            .node("condition")
            .filter(|n| !n.is_null())
            .map(numbers)
            .filter(|v| v.len() == 5)
            .map(|v| [v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32, v[4] as f32]),
    })
}

/// An enemy contact on the map.
pub(super) fn contact(k: &Node, def: &StrategyDef) -> Result<Contact, String> {
    let k = Get(k);
    let p = k.node("pos").map(numbers).unwrap_or_default();
    let d = k.node("dest").map(numbers).unwrap_or_default();
    Ok(Contact {
        id: field(k, "id") as u32,
        raid: index(k, "raid", def.raids.len(), "a raid")?,
        pos: [p.first().copied().unwrap_or(0.0) as f32, p.get(1).copied().unwrap_or(0.0) as f32],
        dest: [d.first().copied().unwrap_or(0.0) as f32, d.get(1).copied().unwrap_or(0.0) as f32],
        target_base: optional(k, "target_base"),
        detected: k.bool("detected").unwrap_or(false),
        route: k.node("route").map(waypoints).unwrap_or_default(),
        plan: optional(k, "plan").filter(|p| *p < def.story.plans.len()),
        piece: k
            .nums("piece")
            .filter(|v| v.len() == 2)
            .map(|v| (v[0] as usize, v[1] as usize))
            .filter(|(p, s)| def.story.plans.get(*p).is_some_and(|x| *s < x.stages.len())),
        leaves_at: k.str("leaves_at").and_then(|t| t.parse().ok()),
    })
}

/// A capital ship adrift (saves from before `hulks:` have none).
pub(super) fn hulk(x: &Node) -> super::super::hulks::Hulk {
    let g = Get(x);
    super::super::hulks::Hulk {
        contact: field(g, "contact") as u32,
        class: g.str("class").unwrap_or_default().to_string(),
        hull: field(g, "hull") as f32,
        own: g.bool("own").unwrap_or(false),
        company: super::super::hulks::Company::of(g.str("company").unwrap_or_default()),
    }
}

/// What is remembered of a raid that has been met (saves from before `pursuit:` have none).
pub(super) fn chase(x: &Node) -> super::super::pursuit::Chase {
    let g = Get(x);
    let hour = |k: &str| g.str(k).and_then(|t| t.parse::<f64>().ok());
    let one = |e: &Node| {
        let e = Get(e);
        (e.str("class").unwrap_or_default().to_string(), field(e, "hull") as f32)
    };
    super::super::pursuit::Chase {
        contact: field(g, "contact") as u32,
        speed: hour("speed").map(|v| v as f32),
        next_try: hour("next_try"),
        until: hour("until"),
        warned: g.bool("warned").unwrap_or(false),
        band: g.node("band").and_then(|b| b.as_seq()).map(|b| b.iter().map(one).collect()),
    }
}

/// A delivery on its way to one of the `bases` bases.
pub(super) fn delivery(d: &Node, def: &StrategyDef, bases: usize) -> Result<Delivery, String> {
    let d = Get(d);
    Ok(Delivery {
        product: product(d.str("product").unwrap_or(""), def)?,
        base: index(d, "base", bases, "a delivery's base")?,
        count: field(d, "count") as u32,
        arrive_at: field(d, "arrive_at"),
        held: d.bool("held").unwrap_or(false),
        from_parts: d.bool("from_parts").unwrap_or(false),
        // (Missing in saves from before app 0.22.89.)
        from: d.num("from").filter(|s| *s >= 0.0).map(|s| s as usize),
    })
}

/// A logged message.
pub(super) fn message(m: &Node) -> Message {
    let text = Get(m).str("text").unwrap_or("").to_string();
    let kind = super::MessageKind::of_save(Get(m).str("kind"), &text);
    Message { hour: field(Get(m), "hour"), text, kind }
}

/// One of the player's outposts; `systems` is how many the map has.
pub(super) fn outpost(o: &Node, systems: usize) -> super::super::outposts::Outpost {
    let g = Get(o);
    super::super::outposts::Outpost {
        system: (field(g, "system") as usize).min(systems.saturating_sub(1)),
        funding: field(g, "funding") as f32,
        founded: field(g, "founded"),
        freighter_free: field(g, "freighter_free"),
        down_until: field(g, "down_until"),
        platforms_down: g.node("platforms_down").map(numbers).unwrap_or_default(),
        opps: g
            .node("opps")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .filter_map(|p| match numbers(p).as_slice() {
                [k, r] => Some((*k as u8, *r as u8)),
                _ => None,
            })
            .collect(),
    }
}

/// One cell of the alien activity grid; a damaged entry is left out.
pub(super) fn activity(a: &Node) -> Option<ActivityCell> {
    match numbers(a).as_slice() {
        [m, cell, who, n] if (0.0..(ACTIVITY_GRID * ACTIVITY_GRID) as f64).contains(cell) => {
            Some(ActivityCell { month: *m as u32, cell: *cell as u16, who: *who as u8, count: *n as u32 })
        }
        _ => None,
    }
}

/// A pair of numbers; anything else reads as two zeros.
pub(super) fn pair(node: &Node) -> [f64; 2] {
    match numbers(node).as_slice() {
        [a, b] => [*a, *b],
        _ => [0.0, 0.0],
    }
}
