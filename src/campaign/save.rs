//! # Saving and loading a campaign (Stage 4.11)
//!
//! A save is a YAML document: the campaign's identity (which campaign, which packs and
//! mods at which versions), then the whole [`Campaign`] state. Because the state holds
//! only numbers, text and indices (see the module docs of [`super`]), writing it is a
//! direct walk; reading it back checks every index against the loaded rules, so a save
//! from a different version of a mod is refused with a message rather than crashing.
//!
//! ```yaml
//! save: 1
//! campaign: default
//! packs: [{id: default, version: 0.6.7}]
//! hours: 1234.5
//! money: 2150000
//! …
//! ```
//!
//! Loading refuses a save whose packs are not all loaded (R-SAV-002): playing on
//! without a mod the campaign was started with would silently change the game.

use super::*;
use crate::content::schema::Get;
use crate::formats::yaml::{self, Node, Value as Y};
use records::{bad, field, list, numbers};

mod records;
mod tables;

/// The save format version.
pub const FORMAT: u32 = 1;

/// The save's subsystems and their versions (RQ-S-28, after the original's tagged chunks,
/// unknowns §12.6): written as `sections:`; a save whose section has another version is
/// refused with a message naming it, instead of being half read. Raise a section's version
/// when its layout changes in a way older readers would misread.
pub const SECTIONS: [(&str, u32); 10] = [
    ("player", 1),
    ("bases", 2),
    ("craft", 1),
    ("pilots", 1),
    ("contacts", 1),
    ("deliveries", 1),
    ("outposts", 1),
    ("history", 1),
    ("story", 2),
    ("aliens", 1),
];

/// A pack a save was made with.
#[derive(Debug, Clone, PartialEq)]
pub struct PackRef {
    pub id: String,
    pub version: String,
}

// Small builders for the YAML tree.
fn s(t: impl ToString) -> Node {
    Node { value: Y::Scalar { text: t.to_string(), quoted: true }, line: 0 }
}
fn n(v: f64) -> Node {
    Node::text(format!("{v}"), 0)
}
fn seq(items: Vec<Node>) -> Node {
    Node { value: Y::Seq(items), line: 0 }
}
fn map(entries: Vec<(&str, Node)>) -> Node {
    Node { value: Y::Map(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect()), line: 0 }
}
fn nums(v: &[f64]) -> Node {
    seq(v.iter().map(|x| n(*x)).collect())
}

/// Lane waypoints as a flat list `[x0, y0, x1, y1, …]`.
fn route(r: &[[f32; 2]]) -> Node {
    nums(&r.iter().flat_map(|p| [p[0] as f64, p[1] as f64]).collect::<Vec<_>>())
}

/// What an ambushed craft was doing. (Home is no contact, so it is left out.)
fn orders_node(o: &super::ambush::Orders) -> Node {
    let mut all = vec![("route", route(&o.route)), ("patrol", route(o.patrol.as_slice()))];
    if o.target != u32::MAX {
        all.push(("target", n(o.target as f64)));
    }
    map(all)
}

/// A store of goods as `{goods: amount}`.
fn store(st: &[(String, f32)]) -> Node {
    Node { value: Y::Map(st.iter().map(|(g, a)| (g.clone(), n(*a as f64))).collect()), line: 0 }
}

fn dest(d: &logistics::Dest) -> Node {
    match d {
        logistics::Dest::Base(b) => s(format!("base:{b}")),
        logistics::Dest::Facility(f) => s(format!("facility:{f}")),
    }
}

/// Whose ship a convoy is: `own:<id>` or `hired`.
fn carrier(k: &super::haulage::Carrier) -> Node {
    match k {
        super::haulage::Carrier::Own(id) => s(format!("own:{id}")),
        super::haulage::Carrier::Hired => s("hired"),
    }
}

fn read_carrier(t: &str) -> Option<super::haulage::Carrier> {
    match t.split_once(':') {
        Some(("own", id)) => id.parse().ok().map(super::haulage::Carrier::Own),
        _ => (t == "hired").then_some(super::haulage::Carrier::Hired),
    }
}

/// What a ship of the science stations is about.
fn errand(e: super::science::Errand) -> Node {
    use super::science::Errand;
    match e {
        Errand::Ore => s("ore"),
        Errand::Parts => s("parts"),
        Errand::Between => s("between"),
        // (-1: it has not got there yet.)
        Errand::Voyage { goal, until } => nums(&[goal as f64, until.unwrap_or(-1.0)]),
    }
}

/// Reads it back; `systems`: how many there are.
fn read_errand(n: &Node, systems: usize) -> Option<super::science::Errand> {
    use super::science::Errand;
    match n.as_str() {
        Some("ore") => Some(Errand::Ore),
        Some("parts") => Some(Errand::Parts),
        Some("between") => Some(Errand::Between),
        _ => {
            let x: Vec<f64> = n.as_seq()?.iter().filter_map(|x| x.as_str()?.parse().ok()).collect();
            let (goal, until) = (*x.first()? as usize, *x.get(1)?);
            (goal < systems).then_some(Errand::Voyage { goal, until: (until >= 0.0).then_some(until) })
        }
    }
}

/// The logistics state (facilities, orders, convoys, surveys, reserves, base stores).
fn write_logistics(l: &logistics::Logistics, def: &StrategyDef) -> Node {
    // Corporations and items are written by their ids, which outlive a change of the lists.
    let corp = |k: usize| def.logistics.as_ref().and_then(|d| d.corporations.get(k)).map_or("", |c| c.id.as_str());
    let item = |i: usize| def.items[i].id.as_str();
    // (Written only where they are used: other campaigns keep the save they had.)
    let carriers = def.logistics.as_ref().is_some_and(|d| d.carriers.is_some());
    let mut all = vec![
        (
            "facilities",
            seq(l
                .facilities
                .iter()
                .map(|f| {
                    map(vec![
                        ("type", n(f.ftype as f64)),
                        ("system", n(f.system as f64)),
                        ("ready_at", n(f.ready_at)),
                        ("store", store(&f.store)),
                        ("lines", seq(f.lines.iter().map(|x| nums(&[x.recipe as f64, x.hours_left as f64])).collect())),
                        ("project", f.project.map_or(Node::null(0), |(t, st)| nums(&[t as f64, st as u8 as f64]))),
                        ("attacks", n(f.attacks as f64)),
                        ("condition", n(f.condition as f64)),
                        ("raider", f.raider.map_or(Node::null(0), |r| n(r as f64))),
                        (
                            "site",
                            f.site.as_ref().map_or(Node::null(0), |x| {
                                let own =
                                    |(i, k): &(usize, u32)| map(vec![("item", s(item(*i))), ("count", n(*k as f64))]);
                                map(vec![
                                    ("owner", s(corp(x.owner))),
                                    ("stock", seq(x.stock.iter().map(own).collect())),
                                    (
                                        "making",
                                        x.making.map_or(Node::null(0), |(i, k, h)| {
                                            map(vec![
                                                ("item", s(item(i))),
                                                ("count", n(k as f64)),
                                                ("hours", n(h as f64)),
                                            ])
                                        }),
                                    ),
                                    (
                                        "imports",
                                        seq(x
                                            .imports
                                            .iter()
                                            .map(|(g, a, at)| {
                                                map(vec![("goods", s(g)), ("amount", n(*a as f64)), ("at", n(*at))])
                                            })
                                            .collect()),
                                    ),
                                    ("guards", n(x.guards as f64)),
                                    ("known", s(x.known)),
                                    ("boarded", n(x.boarded as f64)),
                                    ("turned", x.turned.map_or(Node::null(0), |c| n(c as f64))),
                                ])
                            }),
                        ),
                    ])
                })
                .collect()),
        ),
        (
            "orders",
            seq(l
                .orders
                .iter()
                .map(|o| {
                    let mut all = vec![
                        ("goods", s(&o.goods)),
                        ("amount", n(o.amount as f64)),
                        ("to", dest(&o.to)),
                        // (A facility is just its number, as it was before bases could be one.)
                        (
                            "source",
                            match o.source {
                                logistics::Dest::Facility(f) => n(f as f64),
                                logistics::Dest::Base(_) => dest(&o.source),
                            },
                        ),
                    ];
                    if carriers {
                        use super::haulage::Means;
                        all.extend([
                            ("since", n(o.since)),
                            ("by_hand", s(o.by_hand)),
                            ("packed", s(o.packed)),
                            ("ship", o.ship.map_or(Node::null(0), |i| n(i as f64))),
                            ("by", o.by.map_or(Node::null(0), |b| s(if b == Means::Own { "own" } else { "hired" }))),
                        ]);
                    }
                    map(all)
                })
                .collect()),
        ),
        (
            "convoys",
            seq(l
                .convoys
                .iter()
                .map(|v| {
                    let mut all = vec![
                        ("cargo", store(&v.cargo)),
                        ("to", dest(&v.to)),
                        ("pos", nums(&[v.pos[0] as f64, v.pos[1] as f64])),
                        ("route", route(&v.route)),
                        ("vessels", n(v.vessels as f64)),
                        ("ambush_in", v.ambush_in.map_or(Node::null(0), |a| n(a as f64))),
                        ("held", s(v.held)),
                        ("escorted", s(v.escorted)),
                        ("owner", v.owner.map_or(Node::null(0), |k| s(corp(k)))),
                        ("condition", n(v.condition as f64)),
                        ("raider", v.raider.map_or(Node::null(0), |r| n(r as f64))),
                        ("errand", v.errand.map_or(Node::null(0), errand)),
                    ];
                    if let Some(k) = &v.carrier {
                        all.push(("carrier", carrier(k)));
                    }
                    if let Some(t) = v.waits {
                        all.push(("waits", n(t)));
                    }
                    map(all)
                })
                .collect()),
        ),
        (
            "science",
            map(vec![
                ("begun", s(l.science.begun)),
                ("next", nums(&[l.science.next_voyage, l.science.next_freight, l.science.next_attack])),
                ("rockets", n(l.science.rockets as f64)),
                ("rocket_at", n(l.science.rocket_at)),
                ("ship_lost", s(l.science.ship_lost)),
                ("parts", nums(&l.science.parts.map(|p| p as f64))),
                ("loads", n(l.science.loads as f64)),
                ("fought", l.science.fought.map_or(Node::null(0), |x| n(x as f64))),
            ]),
        ),
        ("hire_escorts", s(l.hire_escorts)),
        (
            "firms",
            seq((l.firms.list.iter().enumerate())
                .map(|(k, x)| {
                    let mut all = vec![
                        ("id", s(corp(k))),
                        ("money", n(x.money)),
                        ("attacks", n(x.attacks as f64)),
                        ("defected", s(x.defected)),
                        (
                            "hangar",
                            x.hangar.as_ref().map_or(Node::null(0), |h| {
                                let id = |i: Option<u32>| i.map_or(Node::null(0), |i| n(i as f64));
                                let out =
                                    |(i, k): &(u32, u32)| map(vec![("contact", n(*i as f64)), ("craft", n(*k as f64))]);
                                map(vec![
                                    ("system", n(h.system as f64)),
                                    ("ready_at", n(h.ready_at)),
                                    ("craft", n(h.craft as f64)),
                                    ("contact", id(h.contact)),
                                    ("transfer", id(h.transfer)),
                                    ("next_transfer", n(h.next_transfer)),
                                    ("sorties", seq(h.sorties.iter().map(out).collect())),
                                ])
                            }),
                        ),
                    ];
                    // (Written only where it is so: other campaigns keep the save they had.)
                    if x.refusing {
                        all.push(("refusing", s(true)));
                    }
                    map(all)
                })
                .collect()),
        ),
        (
            "demand",
            seq((l.firms.demand.iter())
                .map(|(i, d)| map(vec![("item", s(item(*i))), ("demand", n(*d as f64))]))
                .collect()),
        ),
        (
            "glut",
            seq((l.firms.glut.iter()).map(|(i, g)| map(vec![("item", s(item(*i))), ("glut", n(*g as f64))])).collect()),
        ),
        ("materials", s(true)),
        ("parts", s(true)),
        (
            "exports",
            seq((l.exports.iter())
                .map(|x| {
                    map(vec![
                        ("owner", s(corp(x.owner))),
                        ("from", n(x.from as f64)),
                        ("item", s(item(x.item))),
                        ("count", n(x.count as f64)),
                        ("at", n(x.at)),
                    ])
                })
                .collect()),
        ),
        (
            "imports",
            seq((l.imports.iter())
                .map(|m| {
                    map(vec![
                        match m.to {
                            logistics::Dest::Base(b) => ("base", n(b as f64)),
                            logistics::Dest::Facility(_) => ("to", dest(&m.to)),
                        },
                        ("goods", s(&m.goods)),
                        ("amount", n(m.amount as f64)),
                        ("at", n(m.at)),
                    ])
                })
                .collect()),
        ),
        ("survey_ships", s(true)),
        (
            "surveys",
            seq(l
                .surveys
                .iter()
                .map(|v| {
                    map(vec![
                        ("system", n(v.system as f64)),
                        ("pos", nums(&[v.pos[0] as f64, v.pos[1] as f64])),
                        ("home", nums(&[v.home[0] as f64, v.home[1] as f64])),
                        ("route", route(&v.route)),
                        ("returning", s(v.returning)),
                        ("attacked", s(v.attacked)),
                        ("ambush_in", v.ambush_in.map_or(Node::null(0), |a| n(a as f64))),
                        ("held", s(v.held)),
                        ("condition", n(v.condition as f64)),
                        ("raider", v.raider.map_or(Node::null(0), |r| n(r as f64))),
                    ])
                })
                .collect()),
        ),
        ("surveyed", seq(l.surveyed.iter().map(s).collect())),
        (
            "reserves",
            seq(l
                .reserves
                .iter()
                .map(|r| seq(r.iter().map(|x| x.map_or(s("unlimited"), |v| n(v as f64))).collect()))
                .collect()),
        ),
        ("base_goods", seq(l.base_goods.iter().map(|g| store(g)).collect())),
        ("stats", {
            let t = &l.stats;
            nums(
                &[
                    t.convoys as f64,
                    t.shipped as f64,
                    t.delivered as f64,
                    t.ambushes as f64,
                    t.vessels_lost as f64,
                    t.surveys as f64,
                    t.surveys_attacked as f64,
                    t.surveys_lost as f64,
                ]
                .into_iter()
                .chain(
                    carriers
                        .then_some([t.trips_own as f64, t.trips_hired as f64, t.fuel as f64, t.hire, t.finished as f64])
                        .into_iter()
                        .flatten(),
                )
                .collect::<Vec<_>>(),
            )
        }),
    ];
    if carriers {
        let ship = |x: &super::haulage::SupplyShip| {
            map(vec![("id", n(x.id as f64)), ("home", dest(&x.home)), ("ready_at", n(x.ready_at))])
        };
        let barred = |x: &super::haulage::Barred| {
            map(vec![("goods", s(&x.goods)), ("source", dest(&x.source)), ("to", dest(&x.to)), ("until", n(x.until))])
        };
        all.extend([
            ("own_ships_only", s(l.own_ships_only)),
            ("next_ship", n(l.next_ship as f64)),
            ("ships", seq(l.ships.iter().map(ship).collect())),
            ("barred", seq(l.barred.iter().map(barred).collect())),
        ]);
    }
    map(all)
}

/// The story state: event counts, arcs, plans, standings, the rival's mood, the ending.
fn write_story(st: &story::StoryState, def: &StrategyDef) -> Node {
    // (Left out when there are none, so that a campaign without offers has the save it always had.)
    let offers = st.offers.iter().map(|o| {
        map(vec![("id", s(&o.id)), ("standing", s(o.standing.word())), ("at", n(o.at)), ("wins", n(o.wins as f64))])
    });
    let offers = (!st.offers.is_empty()).then(|| ("offers", seq(offers.collect())));
    let f = |v: &[f64]| nums(v);
    let mut all = vec![
        ("fired", f(&st.fired.iter().map(|x| *x as f64).collect::<Vec<_>>())),
        // (Never-fired events keep -inf, written as a very old hour.)
        ("last_fired", f(&st.last_fired.iter().map(|x| x.max(-1e12)).collect::<Vec<_>>())),
        ("arc_step", f(&st.arc_step.iter().map(|x| *x as f64).collect::<Vec<_>>())),
        ("plan_started", seq(st.plan_started.iter().map(s).collect())),
        ("plan_done", f(&st.plan_done.iter().map(|x| *x as f64).collect::<Vec<_>>())),
        ("plan_next", f(&st.plan_next)),
        ("plan_warned", f(&st.plan_warned.iter().map(|x| *x as f64).collect::<Vec<_>>())),
        ("standing", store(&st.standing)),
        ("aggression", n(st.aggression as f64)),
        ("battles_won", n(st.battles_won as f64)),
        ("month_wins", n(st.month_wins as f64)),
        ("battle_pending", s(st.battle_pending)),
        ("research_pending", s(st.research_pending)),
        ("ending", st.ending.map_or(Node::null(0), |e| n(e as f64))),
        // Delayed firings (-1: none), the next side-mission check and the aliens' economy.
        ("pending_at", f(&st.pending_at.iter().map(|p| p.unwrap_or(-1.0)).collect::<Vec<_>>())),
        ("side_next", n(st.side_next)),
        ("alien", f(&st.alien.to_nums())),
        ("assignments", seq(st.assignments.iter().map(s).collect())),
        // The event and the hour (-1: it has been offered again).
        (
            "retries",
            seq(st.retries.iter().map(|r| nums(&[r.event as f64, r.at.unwrap_or(-1.0), r.mission as f64])).collect()),
        ),
        // Chapters not settled: the event, and which of its missions (-1: its choice).
        ("open", seq(st.open.iter().map(|(e, m)| nums(&[*e as f64, m.map_or(-1.0, |m| m as f64)])).collect())),
    ];
    all.extend(offers);
    if st.raids != Default::default() {
        all.push(("raids", write_raids(&st.raids, def)));
    }
    // (Likewise; a save without it is one in which nothing was easy yet.)
    if !st.runs.is_empty() {
        let run = |r: &super::escalation::Run| {
            map(vec![("faction", s(&r.faction)), ("points", n(r.points as f64)), ("at", n(r.at))])
        };
        all.push(("easy_wins", seq(st.runs.iter().map(run).collect())));
    }
    map(all)
}

/// Invitations and joint raids; the victim by its id, a site by its facility type's and its
/// system's place, as the facilities themselves are written.
fn write_raids(r: &super::relations::Raids, def: &StrategyDef) -> Node {
    use super::relations::Target;
    let corps = def.logistics.iter().flat_map(|l| &l.corporations).collect::<Vec<_>>();
    let invitation = r.invitation.as_ref().map_or(Node::null(0), |i| {
        let mut all = vec![
            ("by", s(&i.by)),
            ("victim", s(corps.get(i.victim).map_or("", |c| c.id.as_str()))),
            ("until", n(i.until)),
        ];
        match &i.target {
            Target::Site { ftype, system } => all.push(("site", nums(&[*ftype as f64, *system as f64]))),
            Target::Freighter { cargo } => all.push(("cargo", store(cargo))),
        }
        map(all)
    });
    let flown = r.flown.iter().map(|(by, at)| map(vec![("by", s(by)), ("at", n(*at))]));
    map(vec![("invitation", invitation), ("last", r.last.map_or(Node::null(0), n)), ("flown", seq(flown.collect()))])
}

/// Reads [`write_raids`]. An invitation that no longer fits the rules is dropped: another comes.
fn read_raids(node: &Node, def: &StrategyDef) -> super::relations::Raids {
    use super::relations::{Invitation, Raids, Target};
    let g = Get(node);
    let hour = |g: Get, k: &str| g.str(k).and_then(|t| t.parse::<f64>().ok());
    let l = def.logistics.as_ref();
    let invitation = g.node("invitation").map(Get).and_then(|i| {
        let l = l?;
        let site = i.nums("site").filter(|v| v.len() == 2 && (v[0] as usize) < l.facility_types.len());
        let target = match site {
            Some(v) => Target::Site { ftype: v[0] as usize, system: v[1] as usize },
            None => {
                let cargo = i.map("cargo").iter().filter_map(|(g, n)| Some((g.clone(), n.as_str()?.parse().ok()?)));
                Target::Freighter { cargo: cargo.collect() }
            }
        };
        let victim = l.corporations.iter().position(|c| Some(c.id.as_str()) == i.str("victim"))?;
        Some(Invitation { by: i.str("by")?.to_string(), victim, target, until: hour(i, "until")? })
    });
    let flown =
        list(g, "flown").iter().filter_map(|x| Some((Get(x).str("by")?.to_string(), hour(Get(x), "at")?))).collect();
    Raids { invitation, last: hour(g, "last"), flown }
}

fn read_story(node: Option<&Node>, def: &StrategyDef) -> Result<story::StoryState, String> {
    let mut st = story::StoryState::new(def);
    let Some(node) = node.filter(|n| !n.is_null()) else { return Ok(st) };
    let g = Get(node);
    let nums_of = |k: &str| -> Vec<f64> {
        g.node(k).and_then(|n| n.as_seq()).unwrap_or(&[]).iter().filter_map(|x| x.as_str()?.parse().ok()).collect()
    };
    let bad = |what: &str| format!("save: the story's {what} do not match the loaded rules (was a mod changed?)");
    let (fired, last, arcs) = (nums_of("fired"), nums_of("last_fired"), nums_of("arc_step"));
    if fired.len() != st.fired.len() || last.len() != fired.len() || arcs.len() != st.arc_step.len() {
        return Err(bad("events or arcs"));
    }
    st.fired = fired.iter().map(|x| *x as u32).collect();
    st.last_fired = last.iter().map(|x| if *x <= -1e12 { f64::NEG_INFINITY } else { *x }).collect();
    st.arc_step = arcs.iter().map(|x| *x as usize).collect();
    st.open = list(g, "open")
        .iter()
        .map(numbers)
        .filter(|o| o.len() >= 2 && (o[0] as usize) < st.fired.len())
        .map(|o| (o[0] as usize, (o[1] >= 0.0).then_some(o[1] as usize)))
        .collect();
    st.offers = list(g, "offers")
        .iter()
        .filter_map(|o| {
            let o = Get(o);
            Some(super::offers::OfferState {
                id: o.str("id")?.to_string(),
                standing: super::offers::Standing::parse(o.str("standing")?)?,
                at: o.str("at")?.parse().ok()?,
                wins: o.num("wins").unwrap_or(0.0) as u32,
            })
        })
        .collect();
    if let Some(node) = g.node("raids") {
        st.raids = read_raids(node, def);
    }
    st.runs = list(g, "easy_wins")
        .iter()
        .filter_map(|r| {
            let r = Get(r);
            Some(super::escalation::Run {
                faction: r.str("faction")?.to_string(),
                points: r.num("points")?,
                at: r.str("at")?.parse().ok()?,
            })
        })
        .collect();
    st.retries = list(g, "retries")
        .iter()
        .map(numbers)
        .filter(|r| r.len() >= 2 && (r[0] as usize) < st.fired.len())
        .map(|r| super::story::Retry {
            event: r[0] as usize,
            at: (r[1] >= 0.0).then_some(r[1]),
            mission: r.get(2).map_or(0, |m| *m as usize),
        })
        .collect();
    let (done, next, warned) = (nums_of("plan_done"), nums_of("plan_next"), nums_of("plan_warned"));
    let started = g.node("plan_started").and_then(|n| n.as_seq()).map_or(0, |s| s.len());
    if [done.len(), next.len(), warned.len(), started].iter().any(|n| *n != st.plan_done.len()) {
        return Err(bad("plans"));
    }
    st.plan_started = g
        .node("plan_started")
        .and_then(|n| n.as_seq())
        .unwrap_or(&[])
        .iter()
        .map(|x| x.as_str() == Some("true"))
        .collect();
    st.plan_done = done.iter().map(|x| *x as u32).collect();
    st.plan_next = next;
    st.plan_warned = warned.iter().map(|x| *x as usize).collect();
    st.standing = g
        .node("standing")
        .and_then(|n| n.as_map())
        .unwrap_or(&[])
        .iter()
        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.parse().ok()?)))
        .collect();
    let num = |k: &str| g.str(k).and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0);
    st.aggression = num("aggression") as f32;
    st.battles_won = num("battles_won") as u32;
    st.month_wins = num("month_wins") as u32;
    st.battle_pending = g.bool("battle_pending").unwrap_or(false);
    // (Since app NEXT; older saves keep the new campaign's values.)
    let pending = nums_of("pending_at");
    if pending.len() == st.pending_at.len() {
        st.pending_at = pending.iter().map(|p| (*p >= 0.0).then_some(*p)).collect();
    }
    if g.node("side_next").is_some() {
        st.side_next = num("side_next");
    }
    st.alien = story::AlienState::from_nums(&nums_of("alien"), st.alien);
    st.assignments = g.list("assignments");
    st.research_pending = g.bool("research_pending").unwrap_or(false);
    st.ending = g.str("ending").and_then(|e| e.parse().ok()).filter(|e| *e < def.story.endings.len());
    Ok(st)
}

/// Reads the logistics state back (indices checked against the loaded rules).
fn read_logistics(
    node: Option<&Node>,
    def: &StrategyDef,
    bases: usize,
    systems: usize,
) -> Result<logistics::Logistics, String> {
    let Some(node) = node.filter(|n| !n.is_null()) else {
        return Ok(def.logistics.as_ref().map(|l| logistics::Logistics::new(l, systems)).unwrap_or_default());
    };
    let Some(l) = def.logistics.as_ref() else {
        // A campaign without logistics saves an empty block; anything in it is a mismatch.
        let empty = Get(node).node("facilities").and_then(|n| n.as_seq()).is_none_or(|s| s.is_empty());
        return if empty {
            Ok(Default::default())
        } else {
            Err("save: this save has logistics but the loaded campaign has none".into())
        };
    };
    let bad = |what: &str| format!("save: {what} does not match the loaded rules (was a mod changed?)");
    let g = Get(node);
    let list = |k: &str| g.node(k).and_then(|n| n.as_seq()).unwrap_or(&[]).to_vec();
    let num = |g: Get, k: &str| g.str(k).and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0);
    let nums_of =
        |n: &Node| -> Vec<f64> { n.as_seq().unwrap_or(&[]).iter().filter_map(|x| x.as_str()?.parse().ok()).collect() };
    let store_of = |n: Option<&Node>| -> Vec<(String, f32)> {
        n.and_then(|n| n.as_map())
            .unwrap_or(&[])
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.parse().ok()?)))
            .collect()
    };
    let dest_of = |t: &str| -> Result<logistics::Dest, String> {
        match t.split_once(':') {
            Some(("base", b)) => b.parse().ok().filter(|b| *b < bases).map(logistics::Dest::Base),
            Some(("facility", f)) => f.parse().ok().map(logistics::Dest::Facility),
            _ => None,
        }
        .ok_or_else(|| bad("a delivery destination"))
    };
    let corp_of = |id: &str| l.corporations.iter().position(|c| c.id == id);
    let site_of = |x: Get| -> Result<super::corporations::Site, String> {
        let many = |k: &str| x.node(k).and_then(|n| n.as_seq()).unwrap_or(&[]).to_vec();
        Ok(super::corporations::Site {
            owner: x.str("owner").and_then(corp_of).ok_or_else(|| bad("a corporation"))?,
            // (An item the rules have no more is gone from the shelves.)
            stock: (many("stock").iter().map(Get))
                .filter_map(|e| Some((def.item(e.str("item")?)?, num(e, "count") as u32)))
                .collect(),
            making: (x.node("making").filter(|n| !n.is_null()).map(Get))
                .and_then(|e| Some((def.item(e.str("item")?)?, num(e, "count") as u32, num(e, "hours") as f32))),
            imports: (many("imports").iter().map(Get))
                .map(|e| (e.str("goods").unwrap_or("").to_string(), num(e, "amount") as f32, num(e, "at")))
                .collect(),
            guards: num(x, "guards") as u32,
            known: x.bool("known").unwrap_or(false),
            boarded: num(x, "boarded") as u32,
            turned: x.num("turned").map(|c| c as u32),
        })
    };
    let mut out = logistics::Logistics::default();
    out.firms.list = vec![Default::default(); l.corporations.len()];
    for x in list("firms") {
        let x = Get(&x);
        if let Some(k) = x.str("id").and_then(corp_of) {
            out.firms.list[k] = super::corporations::Firm {
                founded: true,
                money: num(x, "money"),
                attacks: num(x, "attacks") as u32,
                defected: x.bool("defected").unwrap_or(false),
                refusing: x.bool("refusing").unwrap_or(false),
                hangar: x.node("hangar").filter(|n| !n.is_null()).map(Get).map(|h| super::corporations::Hangar {
                    system: num(h, "system") as usize,
                    ready_at: num(h, "ready_at"),
                    craft: num(h, "craft") as u32,
                    contact: h.num("contact").map(|i| i as u32),
                    transfer: h.num("transfer").map(|i| i as u32),
                    next_transfer: num(h, "next_transfer"),
                    sorties: (h.node("sorties").and_then(|n| n.as_seq()).unwrap_or(&[]).iter().map(Get))
                        .map(|e| (num(e, "contact") as u32, num(e, "craft") as u32))
                        .collect(),
                }),
            };
        }
    }
    out.firms.demand = (list("demand").iter().map(Get))
        .filter_map(|e| Some((def.item(e.str("item")?)?, num(e, "demand") as f32)))
        .collect();
    out.firms.glut = (list("glut").iter().map(Get))
        .filter_map(|e| Some((def.item(e.str("item")?)?, num(e, "glut") as f32)))
        .collect();
    for f in list("facilities") {
        let f = Get(&f);
        let ftype = num(f, "type") as usize;
        if ftype >= l.facility_types.len() {
            return Err(bad("a facility type"));
        }
        let lines = f
            .node("lines")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .map(|x| {
                let v = nums_of(x);
                logistics::Line {
                    recipe: v.first().copied().unwrap_or(0.0) as usize,
                    hours_left: v.get(1).copied().unwrap_or(0.0) as f32,
                }
            })
            .collect::<Vec<_>>();
        if lines.iter().any(|x| x.recipe >= l.recipes.len()) {
            return Err(bad("a recipe"));
        }
        let project = f
            .node("project")
            .filter(|n| !n.is_null())
            .map(nums_of)
            .and_then(|v| Some((*v.first()? as usize, v.get(1).copied().unwrap_or(0.0) > 0.5)));
        if project.is_some_and(|(t, _)| l.station_topics.get(t).is_none_or(|t| t.is_none())) {
            return Err(bad("a research station's project"));
        }
        out.facilities.push(logistics::Facility {
            ftype,
            system: num(f, "system") as usize,
            ready_at: num(f, "ready_at"),
            store: store_of(f.node("store")),
            lines,
            project,
            // Saves from before 0.16.3 have no count: none.
            attacks: f.num("attacks").unwrap_or(0.0) as u32,
            // (Before 0.22.103 nothing was damaged by degrees.)
            condition: f.num("condition").unwrap_or(1.0),
            raider: f.num("raider").map(|r| r as u32),
            site: f.node("site").filter(|n| !n.is_null()).map(|n| site_of(Get(n))).transpose()?,
        });
    }
    for o in list("orders") {
        let o = Get(&o);
        use super::haulage::Means;
        let goods = o.str("goods").unwrap_or("");
        let source = match o.str("source").filter(|t| t.contains(':')) {
            Some(t) => dest_of(t)?,
            None => logistics::Dest::Facility(num(o, "source") as usize),
        };
        out.orders.push(logistics::Order {
            // (An order from before there were carriers has waited long enough: hour 0.)
            since: num(o, "since"),
            by_hand: o.bool("by_hand").unwrap_or(false),
            packed: o.bool("packed").unwrap_or(false),
            item: def.item(goods).filter(|_| !l.is_goods(goods)),
            ship: o.num("ship").map(|i| i as u32),
            by: match o.str("by") {
                Some("own") => Some(Means::Own),
                Some("hired") => Some(Means::Hired),
                _ => None,
            },
            ..logistics::Order::new(goods, num(o, "amount") as f32, dest_of(o.str("to").unwrap_or(""))?, source)
        });
    }
    for v in list("convoys") {
        let v = Get(&v);
        let p = v.node("pos").map(nums_of).unwrap_or_default();
        out.convoys.push(logistics::Convoy {
            cargo: store_of(v.node("cargo")),
            to: dest_of(v.str("to").unwrap_or(""))?,
            pos: [p.first().copied().unwrap_or(0.0) as f32, p.get(1).copied().unwrap_or(0.0) as f32],
            route: v
                .node("route")
                .map(nums_of)
                .unwrap_or_default()
                .chunks_exact(2)
                .map(|q| [q[0] as f32, q[1] as f32])
                .collect(),
            vessels: num(v, "vessels") as u32,
            ambush_in: v.str("ambush_in").and_then(|a| a.parse().ok()),
            held: v.bool("held").unwrap_or(false),
            escorted: v.bool("escorted").unwrap_or(false),
            owner: v.str("owner").and_then(corp_of),
            condition: v.num("condition").unwrap_or(1.0),
            raider: v.num("raider").map(|r| r as u32),
            errand: v.node("errand").and_then(|n| read_errand(n, systems)),
            carrier: v.str("carrier").and_then(read_carrier),
            waits: v.str("waits").and_then(|t| t.parse().ok()),
        });
    }
    if let Some(x) = g.node("science").map(Get) {
        let of = |k: &str, i: usize| x.node(k).map(nums_of).and_then(|v| v.get(i).copied()).unwrap_or(0.0);
        out.science = super::science::Science {
            begun: x.bool("begun").unwrap_or(false),
            next_voyage: of("next", 0),
            next_freight: of("next", 1),
            next_attack: of("next", 2),
            rockets: num(x, "rockets") as u32,
            rocket_at: num(x, "rocket_at"),
            ship_lost: x.bool("ship_lost").unwrap_or(false),
            parts: [of("parts", 0) as u32, of("parts", 1) as u32],
            loads: num(x, "loads") as u32,
            fought: x.num("fought").map(|s| s as usize).filter(|s| *s < systems),
        };
    }
    for m in list("imports") {
        let m = Get(&m);
        out.imports.push(super::supplies::Import {
            to: match m.str("to") {
                Some(t) => dest_of(t)?,
                None => logistics::Dest::Base(num(m, "base") as usize),
            },
            goods: m.str("goods").unwrap_or("").to_string(),
            amount: num(m, "amount") as f32,
            at: num(m, "at"),
        });
    }
    out.imports.retain(|m| !matches!(m.to, logistics::Dest::Base(b) if b >= bases));
    for x in list("exports") {
        let x = Get(&x);
        // (One whose company or goods the packs no longer have is forgotten: it was paid for.)
        let known = (x.str("owner").and_then(corp_of), x.str("item").and_then(|i| def.item(i)));
        if let (Some(owner), Some(item)) = known {
            out.exports.push(super::supplies::Export {
                owner,
                item,
                from: num(x, "from") as usize,
                count: num(x, "count") as u32,
                at: num(x, "at"),
            });
        }
    }
    for v in list("surveys") {
        let v = Get(&v);
        let p = v.node("pos").map(nums_of).unwrap_or_default();
        let pos = [p.first().copied().unwrap_or(0.0) as f32, p.get(1).copied().unwrap_or(0.0) as f32];
        // (Before 0.22.109 they did not come home: the base nearest to where it is will do.)
        let home = v.node("home").map(nums_of).filter(|h| h.len() == 2);
        out.surveys.push(logistics::Survey {
            system: num(v, "system") as usize,
            pos,
            route: v.node("route").map(records::waypoints).unwrap_or_default(),
            home: home.map_or(pos, |h| [h[0] as f32, h[1] as f32]),
            returning: v.bool("returning").unwrap_or(false),
            attacked: v.bool("attacked").unwrap_or(false),
            ambush_in: v.num("ambush_in"),
            held: v.bool("held").unwrap_or(false),
            condition: v.num("condition").unwrap_or(1.0),
            raider: v.num("raider").map(|r| r as u32),
        });
    }
    out.surveyed = list("surveyed").iter().map(|x| x.as_str() == Some("true")).collect();
    out.reserves = list("reserves")
        .iter()
        .map(|r| r.as_seq().unwrap_or(&[]).iter().map(|x| x.as_str().and_then(|t| t.parse().ok())).collect())
        .collect();
    out.hire_escorts = g.bool("hire_escorts").unwrap_or(false);
    out.own_ships_only = g.bool("own_ships_only").unwrap_or(false);
    out.next_ship = num(g, "next_ship") as u32;
    for x in list("ships") {
        let x = Get(&x);
        let home = dest_of(x.str("home").unwrap_or(""))?;
        out.ships.push(super::haulage::SupplyShip { id: num(x, "id") as u32, home, ready_at: num(x, "ready_at") });
    }
    for x in list("barred") {
        let x = Get(&x);
        out.barred.push(super::haulage::Barred {
            goods: x.str("goods").unwrap_or("").to_string(),
            source: dest_of(x.str("source").unwrap_or(""))?,
            to: dest_of(x.str("to").unwrap_or(""))?,
            until: num(x, "until"),
        });
    }
    out.base_goods = list("base_goods").iter().map(|g| store_of(Some(g))).collect();
    // The supply totals, in a fixed order (saves from before 0.20.0 have none: zeros).
    let t = g.node("stats").map(nums_of).unwrap_or_default();
    let at = |i: usize| t.get(i).copied().unwrap_or(0.0);
    out.stats = logistics::LogisticsStats {
        convoys: at(0) as u32,
        shipped: at(1) as f32,
        delivered: at(2) as f32,
        ambushes: at(3) as u32,
        vessels_lost: at(4) as u32,
        surveys: at(5) as u32,
        surveys_attacked: at(6) as u32,
        surveys_lost: at(7) as u32,
        trips_own: at(8) as u32,
        trips_hired: at(9) as u32,
        fuel: at(10) as f32,
        hire: at(11),
        finished: at(12) as u32,
    };
    // (A map that has grown since: its new systems are not surveyed yet.)
    if out.surveyed.len() < systems {
        out.surveyed.resize(systems, false);
    }
    if out.surveyed.len() != systems || out.facilities.iter().any(|f| f.system >= systems) {
        return Err(bad("the map"));
    }
    // Everything that names a facility or a system by its place in a list.
    let facility_ok = |d: &logistics::Dest| !matches!(d, logistics::Dest::Facility(f) if *f >= out.facilities.len());
    if out.orders.iter().any(|o| !facility_ok(&o.source) || !facility_ok(&o.to))
        || out.ships.iter().any(|x| !facility_ok(&x.home))
        || out.barred.iter().any(|x| !facility_ok(&x.source) || !facility_ok(&x.to))
        || out.imports.iter().any(|m| !facility_ok(&m.to))
        || out.convoys.iter().any(|v| !facility_ok(&v.to))
        || out.surveys.iter().any(|v| v.system >= systems)
    {
        return Err(bad("a convoy, an order or a survey"));
    }
    // The deposits' reserves: those the loaded rules have and the save has not (a mod was
    // updated) start full.
    let fresh = logistics::Logistics::new(l, systems).reserves;
    let saved = std::mem::take(&mut out.reserves);
    out.reserves = fresh
        .into_iter()
        .enumerate()
        .map(|(s, full)| {
            let old = saved.get(s);
            full.into_iter().enumerate().map(|(k, r)| old.and_then(|o| o.get(k)).copied().unwrap_or(r)).collect()
        })
        .collect();
    out.base_goods.resize(bases, Vec::new());
    // Saves from before 0.22.100: the start's materials did not exist, and what now needs
    // them was made without. They are given once (`materials:` marks the save).
    if let (None, Some(first)) = (g.bool("materials"), out.base_goods.first_mut()) {
        for (goods, amount) in &def.start.materials {
            match first.iter_mut().find(|(g, _)| g == goods) {
                Some((_, n)) => *n += amount,
                None => first.push((goods.clone(), *amount)),
            }
        }
    }
    Ok(out)
}

/// Writes a campaign as a save document.
pub fn write(c: &Campaign, def: &StrategyDef, campaign_id: &str, packs: &[PackRef]) -> String {
    let product = |p: &Product| match p {
        Product::Item(i) => format!("item:{i}"),
        Product::Hull(h) => format!("hull:{h}"),
        Product::Pilot(p) => format!("pilot:{p}"),
        // (Only ever on an order form, which is not saved.)
        Product::Craft(k) => format!("craft:{k}"),
    };
    let pilot = |p: &Pilot| {
        let state = match p.state {
            PilotState::Ready => s("ready"),
            PilotState::Injured(h) => s(format!("injured:{h}")),
            PilotState::Dead => s("dead"),
            PilotState::Arriving => s("arriving"),
        };
        map(vec![
            ("name", s(&p.name)),
            ("stats", nums(&p.stats.iter().map(|x| *x as f64).collect::<Vec<_>>())),
            ("experience", n(p.experience as f64)),
            ("kills", n(p.kills as f64)),
            ("missions", n(p.missions as f64)),
            ("state", state),
            ("craft", p.craft.map_or(Node::null(0), |k| n(k as f64))),
            ("training", s(if p.training { "yes" } else { "no" })),
            ("health", s(p.health)),
            ("max_health", s(p.max_health)),
            ("trained", s(p.trained)),
            ("points", s(p.points)),
            ("face", n(p.face as f64)),
        ])
    };
    let doc = map(vec![
        ("save", n(FORMAT as f64)),
        ("sections", map(SECTIONS.iter().map(|(k, v)| (*k, n(*v as f64))).collect())),
        ("campaign", s(campaign_id)),
        ("packs", seq(packs.iter().map(|p| map(vec![("id", s(&p.id)), ("version", s(&p.version))])).collect())),
        // What the numbers below mean (see [`tables`]).
        ("tables", tables::node(def)),
        ("hours", n(c.hours)),
        ("money", n(c.money)),
        ("difficulty", n(c.difficulty as f64)),
        ("rng", s(c.rng)),
        (
            "systems",
            seq(c
                .systems
                .iter()
                .map(|x| {
                    map(vec![
                        ("id", s(&x.id)),
                        ("name", s(&x.name)),
                        ("pos", nums(&[x.pos[0] as f64, x.pos[1] as f64])),
                        ("class", s(&x.class)),
                        ("hidden", s(x.hidden)),
                        ("planets", s(x.planets)),
                    ])
                })
                .collect()),
        ),
        (
            "bases",
            seq(c
                .bases
                .iter()
                .map(|b| {
                    map(vec![
                        ("name", s(&b.name)),
                        ("type", n(b.base_type as f64)),
                        ("system", n(b.system as f64)),
                        ("ready_at", n(b.ready_at)),
                        ("hull", n(b.hull as f64)),
                        ("modules", module_list(&b.modules)),
                        ("parts", module_list(&b.parts)),
                        ("ship", b.ship.as_ref().map_or(Node::null(0), ship_node)),
                        // (`research` is what a version before 0.22.150 reads: the first topic.)
                        ("research", b.research().map_or(Node::null(0), |t| n(t as f64))),
                        (
                            "studies",
                            seq(b.studies.iter().map(|s| seq(vec![n(s.topic as f64), n(s.labs as f64)])).collect()),
                        ),
                        ("slots", seq(b.slots.iter().map(|t| t.map_or(Node::null(0), |t| n(t as f64))).collect())),
                        (
                            "jobs",
                            seq(b
                                .jobs
                                .iter()
                                .map(|j| {
                                    map(vec![
                                        ("product", s(product(&j.product))),
                                        ("left", n(j.left as f64)),
                                        ("count", n(j.count as f64)),
                                        ("started", s(j.started)),
                                        ("priority", n(j.priority as f64)),
                                    ])
                                })
                                .collect()),
                        ),
                        ("stock", seq(b.stock.iter().map(|(i, k)| nums(&[*i as f64, *k as f64])).collect())),
                    ])
                })
                .collect()),
        ),
        ("known", seq(c.known.iter().map(s).collect())),
        ("progress", nums(&c.progress.iter().map(|x| *x as f64).collect::<Vec<_>>())),
        (
            "craft",
            seq(c
                .craft
                .iter()
                .map(|k| {
                    map(vec![
                        ("name", s(&k.name)),
                        ("hull", n(k.hull as f64)),
                        ("base", n(k.base as f64)),
                        ("fit", fit_node(&k.fit)),
                        ("away", k.away.map_or(Node::null(0), |(id, p)| nums(&[id as f64, p[0] as f64, p[1] as f64]))),
                        ("route", route(&k.route)),
                        (
                            "short",
                            seq(k
                                .short
                                .iter()
                                .map(|(i, x)| map(vec![("item", s(&def.items[*i].id)), ("count", n(*x as f64))]))
                                .collect()),
                        ),
                        ("bare", seq(k.bare.iter().map(s).collect())),
                        (
                            "wear",
                            seq(k
                                .wear
                                .iter()
                                .map(|(id, x)| map(vec![("part", s(id)), ("left", n(*x as f64))]))
                                .collect()),
                        ),
                        ("adrift", s(k.adrift)),
                        ("fuel", k.fuel.map_or(Node::null(0), |h| n(h as f64))),
                        ("patrol", k.patrol.map_or(Node::null(0), |p| nums(&[p[0] as f64, p[1] as f64]))),
                        ("leads", s(k.leads)),
                        ("resumes", k.resumes.as_ref().map_or(Node::null(0), orders_node)),
                        (
                            "condition",
                            k.condition
                                .map_or(Node::null(0), |v| nums(&v.iter().map(|x| *x as f64).collect::<Vec<_>>())),
                        ),
                    ])
                })
                .collect()),
        ),
        (
            "configs",
            seq(c
                .configs
                .iter()
                .map(|k| map(vec![("name", s(&k.name)), ("hull", n(k.hull as f64)), ("fit", fit_node(&k.fit))]))
                .collect()),
        ),
        ("pilots", seq(c.pilots.iter().map(pilot).collect())),
        ("recruits", seq(c.recruits.iter().map(pilot).collect())),
        ("offscreen", seq(c.offscreen.iter().map(write_offscreen).collect())),
        ("aliens", write_aliens(&c.aliens)),
        (
            "contacts",
            seq(c
                .contacts
                .iter()
                .map(|k| {
                    map(vec![
                        ("id", n(k.id as f64)),
                        ("raid", n(k.raid as f64)),
                        ("pos", nums(&[k.pos[0] as f64, k.pos[1] as f64])),
                        ("dest", nums(&[k.dest[0] as f64, k.dest[1] as f64])),
                        ("target_base", k.target_base.map_or(Node::null(0), |b| n(b as f64))),
                        ("detected", s(k.detected)),
                        ("route", route(&k.route)),
                        ("plan", k.plan.map_or(Node::null(0), |p| n(p as f64))),
                        ("piece", k.piece.map_or(Node::null(0), |(p, s)| nums(&[p as f64, s as f64]))),
                        ("leaves_at", k.leaves_at.map_or(Node::null(0), n)),
                    ])
                })
                .collect()),
        ),
        ("guns", s(true)),
        ("housing", s(true)),
        ("sprung", c.sprung.map_or(Node::null(0), |id| n(id as f64))),
        ("ambushed_at", c.ambushed_at.map_or(Node::null(0), n)),
        ("hulks", seq(c.hulks.iter().map(hulk_node).collect())),
        ("chases", seq(c.chases.iter().map(chase_node).collect())),
        ("colonies", colonies_node(&c.colonies)),
        ("probes", probes_node(&c.probes)),
        // By their ends: a lane added to the map later moves the others.
        (
            "charted",
            seq(c.charted.iter().filter_map(|&l| def.map.lanes.get(l)).map(|(a, b)| s(format!("{a} {b}"))).collect()),
        ),
        ("lost_items", seq(c.lost_items.iter().map(|(i, n)| s(format!("{} {n}", def.items[*i].id))).collect())),
        ("visitors", visitors_node(c, def)),
        ("tempo", tempo_node(c, def)),
        ("reports", reports_node(&c.reports)),
        (
            "offers",
            seq(c
                .offers
                .iter()
                .map(|o| match o.next_at {
                    Some(t) => nums(&[o.count as f64, t]),
                    None => nums(&[o.count as f64]),
                })
                .collect()),
        ),
        (
            "deliveries",
            seq(c
                .deliveries
                .iter()
                .map(|d| {
                    map(vec![
                        ("product", s(product(&d.product))),
                        ("base", n(d.base as f64)),
                        ("count", n(d.count as f64)),
                        ("arrive_at", n(d.arrive_at)),
                        ("held", s(d.held)),
                        ("from_parts", s(d.from_parts)),
                        // (-1: not loaded by an outpost's freighter.)
                        ("from", n(d.from.map_or(-1.0, |s| s as f64))),
                    ])
                })
                .collect()),
        ),
        ("next_flow", nums(&c.next_flow)),
        ("next_raid", nums(&c.next_raid)),
        ("next_month", n(c.next_month)),
        ("score", n(c.score)),
        ("month_score", n(c.month_score)),
        ("flags", seq(c.flags.iter().map(s).collect())),
        // (That this save knows of `veiled:`. In one that does not, the secret is long out.)
        ("veil", s(true)),
        ("salvaged", seq(c.salvaged.iter().map(s).collect())),
        (
            "messages",
            seq(c
                .messages
                .iter()
                .map(|m| {
                    let kind =
                        super::MessageKind::NAMES.iter().find(|(_, k)| *k == m.kind).map_or("other", |(x, _)| *x);
                    map(vec![("hour", n(m.hour)), ("text", s(&m.text)), ("kind", s(kind))])
                })
                .collect()),
        ),
        ("next_contact", n(c.next_contact as f64)),
        ("tracked", nums(&c.tracked.iter().flat_map(|(id, lost)| [*id as f64, *lost as f64]).collect::<Vec<_>>())),
        ("career", map(c.career.iter().map(|(k, v)| (k.as_str(), n(*v as f64))).collect())),
        ("logistics", write_logistics(&c.logistics, def)),
        ("story", write_story(&c.story, def)),
        ("history", seq(c.history.iter().map(|m| nums(&m.to_nums())).collect())),
        ("this_month", nums(&c.this_month.to_nums())),
        ("standings", write_standings(&c.standings)),
        (
            "outposts",
            seq(c
                .outposts
                .iter()
                .map(|o| {
                    map(vec![
                        ("system", n(o.system as f64)),
                        ("funding", n(o.funding as f64)),
                        ("founded", n(o.founded)),
                        ("freighter_free", n(o.freighter_free)),
                        ("down_until", n(o.down_until)),
                        ("platforms_down", nums(&o.platforms_down)),
                        ("opps", seq(o.opps.iter().map(|(k, r)| nums(&[*k as f64, *r as f64])).collect())),
                    ])
                })
                .collect()),
        ),
        ("system_scores", seq(c.system_scores.iter().map(|s| nums(&[s[0], s[1]])).collect())),
        ("pool_scores", nums(&[c.pool_scores[0], c.pool_scores[1]])),
        ("raid_wins", nums(&c.raid_wins.iter().map(|n| *n as f64).collect::<Vec<_>>())),
        (
            "activity_grid",
            seq(c
                .activity
                .iter()
                .map(|a| nums(&[a.month as f64, a.cell as f64, a.who as f64, a.count as f64]))
                .collect()),
        ),
    ]);
    format!("# OpenInterceptor campaign save\n{}", doc.to_yaml())
}

/// Reads a save's header: the campaign id and the packs it was made with (to choose and
/// check what to load before reading the rest).
/// The difficulty level index a save was played at (its `difficulty`), read without
/// loading it: the content must be loaded at that level before [`read`], because
/// `per_level` values are resolved when the content loads.
pub fn difficulty_of(text: &str) -> Option<usize> {
    let doc = yaml::parse(text).ok()?;
    Get(&doc).num("difficulty").map(|d| d.max(0.0) as usize)
}

/// What a list of saves shows of one.
#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub hours: f64,
    pub money: f64,
    pub difficulty: usize,
}

/// A save's date, money and level. Only its outermost lines are looked at (those that do not
/// start with a space), because reading ten whole saves to list them would take a while.
pub fn summary(text: &str) -> Option<Summary> {
    let num = |key: &str| {
        let line = text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))?;
        line.trim().trim_matches('"').parse::<f64>().ok().filter(|v| v.is_finite())
    };
    let difficulty = num("difficulty").unwrap_or(0.0).max(0.0) as usize;
    Some(Summary { hours: num("hours")?, money: num("money")?, difficulty })
}

/// A save's campaign id and packs, without loading the rest.
pub fn header(text: &str) -> Result<(String, Vec<PackRef>), String> {
    let doc = yaml::parse(text).map_err(|e| format!("save: {e}"))?;
    let g = Get(&doc);
    if g.num("save").map(|v| v as u32) != Some(FORMAT) {
        return Err("not a campaign save this version can read".into());
    }
    let packs = g
        .node("packs")
        .and_then(|p| p.as_seq())
        .unwrap_or(&[])
        .iter()
        .map(|p| PackRef {
            id: Get(p).str("id").unwrap_or("").to_string(),
            version: Get(p).str("version").unwrap_or("").to_string(),
        })
        .collect();
    Ok((g.str("campaign").unwrap_or("").to_string(), packs))
}

/// Adds the systems a hand-made map has gained at its end since the save. (Everything names a
/// system by its place in the list, so a map changed in any other way is left as saved.)
fn add_new_systems(systems: &mut Vec<StarSystem>, def: &StrategyDef) {
    let now = &def.map.systems;
    let grown = def.map.kind == crate::content::strategy::MapKind::Fixed
        && systems.len() < now.len()
        && systems.iter().zip(now).all(|(a, b)| a.id == b.id);
    if grown {
        let more: Vec<StarSystem> = now[systems.len()..].iter().map(StarSystem::of).collect();
        systems.extend(more);
    }
    // A star of a hand-made map goes by the name it has there now.
    if def.map.kind == crate::content::strategy::MapKind::Fixed {
        for s in systems.iter_mut() {
            if let Some(d) = now.iter().find(|d| d.id == s.id) {
                s.name.clone_from(&d.name);
            }
        }
    }
}

/// Reads a save against the loaded strategy data. `loaded` are the packs loaded now;
/// a save naming a pack that is not loaded is refused.
pub fn read(text: &str, def: &StrategyDef, loaded: &[PackRef]) -> Result<Campaign, String> {
    let (_, packs) = header(text)?;
    let missing: Vec<&str> =
        packs.iter().filter(|p| !loaded.iter().any(|l| l.id == p.id)).map(|p| p.id.as_str()).collect();
    if !missing.is_empty() {
        return Err(format!("this save needs packs that are not loaded: {}", missing.join(", ")));
    }
    // A pack updated since the save still loads, with a notice: its rules may differ.
    let changed: Vec<String> = packs
        .iter()
        .filter_map(|p| {
            let now = loaded.iter().find(|l| l.id == p.id)?;
            (now.version != p.version).then(|| {
                format!("Pack {} is now version {} (this save was made with {})", p.id, now.version, p.version)
            })
        })
        .collect();
    let mut doc = yaml::parse(text).map_err(|e| format!("save: {e}"))?;
    tables::translate(&mut doc, def)?;
    let g = Get(&doc);
    records::check_sections(g)?;
    let mut systems: Vec<StarSystem> = list(g, "systems").iter().map(records::system).collect();
    add_new_systems(&mut systems, def);
    let systems_len = systems.len();
    let mut bases = Vec::new();
    for b in list(g, "bases") {
        bases.push(records::base(b, def, systems.len())?);
    }
    let known: Vec<bool> = list(g, "known").iter().map(|k| k.as_str() == Some("true")).collect();
    let progress: Vec<f32> =
        g.node("progress").map(numbers).unwrap_or_default().into_iter().map(|x| x as f32).collect();
    if known.len() != def.research.len() || progress.len() != def.research.len() {
        return Err(bad("the research list"));
    }
    // (Saves from before 0.22.61 have none.)
    let mut configs = Vec::new();
    for k in list(g, "configs") {
        configs.push(records::config(k, def)?);
    }
    let mut craft = Vec::new();
    for k in list(g, "craft") {
        craft.push(records::craft(k, def, bases.len())?);
    }
    let mut contacts = Vec::new();
    for k in list(g, "contacts") {
        contacts.push(records::contact(k, def)?);
    }
    let mut deliveries = Vec::new();
    for d in list(g, "deliveries") {
        deliveries.push(records::delivery(d, def, bases.len())?);
    }
    let strings =
        |key: &str| -> Vec<String> { list(g, key).iter().filter_map(|x| x.as_str().map(str::to_string)).collect() };
    let next_flow = g.node("next_flow").map(numbers).unwrap_or_default();
    let next_raid = g.node("next_raid").map(numbers).unwrap_or_default();
    if next_flow.len() != def.incomes.len() + def.expenses.len() || next_raid.len() != def.raids.len() {
        return Err(bad("the incomes, expenses or raids"));
    }
    let logistics = read_logistics(g.node("logistics"), def, bases.len(), systems.len())?;
    let (system_count, base_count) = (systems.len(), bases.len());
    let mut campaign = Campaign {
        tally: None,
        field_held: false,
        flight_noted: false,
        relief: Default::default(),
        enemies_left: None,
        captures: Vec::new(),
        hulks: list(g, "hulks").iter().map(records::hulk).collect(),
        chases: list(g, "chases").iter().map(records::chase).collect(),
        notices: changed,
        removed_craft: Vec::new(),
        removed_facilities: Vec::new(),
        logistics,
        story: read_story(g.node("story"), def)?,
        hours: field(g, "hours"),
        money: field(g, "money"),
        difficulty: field(g, "difficulty") as usize,
        rng: g.str("rng").and_then(|t| t.parse().ok()).unwrap_or(1),
        systems,
        bases,
        known,
        progress,
        craft,
        pilots: list(g, "pilots").iter().map(|p| records::pilot(p, def)).collect(),
        recruits: list(g, "recruits").iter().map(|p| records::pilot(p, def)).collect(),
        configs,
        contacts,
        offscreen: list(g, "offscreen").iter().map(read_offscreen).collect(),
        autoplay_capture: false,
        battle_rules: Default::default(),
        aliens: g.node("aliens").map(|n| read_aliens(n, system_count, base_count)).unwrap_or_default(),
        deliveries,
        offers: read_offers(g, def),
        probes: g.node("probes").map(|n| records::probes(n, def)).unwrap_or_default(),
        charted: strings("charted")
            .iter()
            .filter_map(|t| def.map.lanes.iter().position(|(a, b)| t.split_once(' ') == Some((a, b))))
            .collect(),
        lost_items: strings("lost_items")
            .iter()
            .filter_map(|t| t.split_once(' '))
            .filter_map(|(id, n)| Some((def.item(id)?, n.parse().ok()?)))
            .collect(),
        tempo: g.node("tempo").map(|n| records::tempo(n, def)).unwrap_or_default(),
        visitors: g.node("visitors").map(|n| records::visitors(n, def)).unwrap_or_default(),
        reports: g.node("reports").map(|n| records::reports(n, systems_len)).unwrap_or_default(),
        colonies: g.node("colonies").map(|n| records::colonies(n, systems_len)).unwrap_or_default(),
        next_flow,
        next_raid,
        next_month: field(g, "next_month"),
        score: field(g, "score"),
        month_score: field(g, "month_score"),
        flags: strings("flags"),
        salvaged: strings("salvaged"),
        sprung: g.node("sprung").and_then(|x| x.as_str()?.parse().ok()),
        ambushed_at: g.node("ambushed_at").and_then(|x| x.as_str()?.parse().ok()),
        messages: list(g, "messages").iter().map(records::message).collect(),
        next_contact: field(g, "next_contact") as u32,
        // (Older saves have neither.)
        tracked: g
            .node("tracked")
            .map(numbers)
            .unwrap_or_default()
            .chunks_exact(2)
            .map(|p| (p[0] as u32, p[1] as u32))
            .collect(),
        career: g
            .map("career")
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.parse::<f64>().ok()? as u32)))
            .collect(),
        // The reports' history (since app NEXT; older saves have none).
        history: list(g, "history").iter().map(|m| MonthRecord::from_nums(&numbers(m))).collect(),
        this_month: g.node("this_month").map(|m| MonthRecord::from_nums(&numbers(m))).unwrap_or_default(),
        // The diary of relations (app 0.22.152; an older save's begins now).
        standings: read_standings(g.node("standings")),
        // The outposts and the month's system scores (app NEXT; older saves have none).
        outposts: list(g, "outposts").iter().map(|o| records::outpost(o, systems_len)).collect(),
        system_scores: list(g, "system_scores").iter().map(records::pair).collect(),
        raid_wins: g.node("raid_wins").map_or(Vec::new(), |n| numbers(n).iter().map(|v| *v as u32).collect()),
        pool_scores: g.node("pool_scores").map_or([0.0, 0.0], records::pair),
        // The activity grid (app NEXT; 0.22.21's per-system `activity` is not read).
        activity: list(g, "activity_grid").iter().filter_map(records::activity).collect(),
    };
    // A chapter put into the story since the save was made is not passed over.
    for (a, arc) in def.story.arcs.iter().enumerate() {
        if let Some(new) = arc.steps.iter().position(|&e| campaign.story.fired.get(e) == Some(&0)) {
            campaign.story.arc_step[a] = campaign.story.arc_step[a].min(new);
        }
    }
    if g.node("logistics").is_some_and(|n| Get(n).bool("parts").is_none()) {
        campaign.stock_parts(def);
    }
    // Saves from before 0.22.119 did not note recovered items: those still in store count.
    let kept: Vec<usize> = campaign.bases.iter().flat_map(|b| b.stock.iter().map(|(i, _)| *i)).collect();
    for i in kept.into_iter().filter(|&i| def.items[i].kind == "artefact") {
        let id = &def.items[i].id;
        if !campaign.salvaged.contains(id) {
            campaign.salvaged.push(id.clone());
        }
    }
    campaign.name_the_nameless(def);
    if g.node("charted").is_none() {
        campaign.chart_old_save(def);
    }
    // Saves from before 0.22.109: survey ships were not counted. The start's is given once
    // (`survey_ships:` marks the save); one already under way comes home and is that ship.
    let counted = g.node("logistics").is_some_and(|n| Get(n).bool("survey_ships").is_some());
    let item = def.logistics.as_ref().and_then(|l| def.item(l.survey_item.as_ref()?));
    if let (false, Some(i), false, true) =
        (counted, item, campaign.bases.is_empty(), campaign.logistics.surveys.is_empty())
    {
        let n = def.start.stock.iter().filter(|(x, _)| def.item(x) == Some(i)).map(|(_, n)| n).sum();
        campaign.add_stock(0, i, n);
    }
    // Saves from before 0.22.114: every station had guns in a battle, built or not. A base
    // without any is given the one that new bases come with, once (`guns:` marks the save).
    for b in 0..if g.bool("guns").is_some() { 0 } else { campaign.bases.len() } {
        let bt = &def.base_types[campaign.bases[b].base_type];
        let Some(v) = bt.view.as_ref().filter(|v| v.fights) else { continue };
        let gun = |m: usize| v.defences.contains(&def.modules[m].group);
        if campaign.bases[b].modules.iter().any(|m| gun(m.module)) {
            continue;
        }
        if let Some(module) = campaign.template_modules(def, campaign.bases[b].base_type).into_iter().find(|&m| gun(m))
        {
            let ready_at = campaign.bases[b].ready_at;
            campaign.bases[b].modules.push(super::ModuleInst {
                module,
                ready_at,
                wrecked: false,
                slot: None,
                upgrade: None,
            });
        }
    }
    // Saves from before 0.22.135: pilots and stock were housed by the hub alone, with nothing on
    // the station to show for it. Where new bases now come with crew quarters or a depot besides
    // the hub's own room, an old one without any is given them, once (`housing:` marks the save).
    for b in 0..if g.bool("housing").is_some() { 0 } else { campaign.bases.len() } {
        let kind = campaign.bases[b].base_type;
        let bt = &def.base_types[kind];
        for module in campaign.template_modules(def, kind) {
            let md = &def.modules[module];
            let houses = |what: &str, hub: f32| hub > 0.0 && md.effects.iter().any(|(e, v)| e == what && *v > 0.0);
            let there = campaign.bases[b].modules.iter().any(|m| def.modules[m.module].group == md.group);
            if there || !(houses("quarters", bt.quarters) || houses("storage", bt.storage)) {
                continue;
            }
            let ready_at = campaign.bases[b].ready_at;
            campaign.bases[b].modules.push(super::ModuleInst {
                module,
                ready_at,
                wrecked: false,
                slot: None,
                upgrade: None,
            });
        }
    }
    // A save from before `veiled:`: whoever it hides now had been fighting all along. (And a chapter
    // offered twice under the old rules is not one that holds up the next.)
    if let (None, Some(v)) = (g.str("veil"), &def.veil) {
        if !campaign.flags.contains(&v.until) {
            campaign.flags.push(v.until.clone());
        }
        let story = &def.story.events;
        campaign.story.retries.retain(|r| story.get(r.event).and_then(|e| e.replayable) != Some(true));
    }
    campaign.restore_missed(def);
    // (Older versions gave the player's own faction a standing too.)
    if let Some(own) = def.story.relations.as_ref().and_then(|r| r.own.as_ref()) {
        campaign.story.standing.retain(|(f, _)| f != own);
    }
    // (Where the diary of relations has nothing yet, or is a week behind, it is written now.)
    campaign.record_standings(def);
    // (A save from before the corporations: they set up now.)
    campaign.found_corporations(def);
    // (The systems were read with the names of the map: the lost gate's has changed.)
    campaign.name_lost_gate(def);
    Ok(campaign)
}

/// Modules as `[module, ready_at]`, with a third number 1 for a wreck, and a fourth, its
/// attachment point, when it has one (-1: none). One being upgraded has two more: the new
/// module and the hour it is done.
fn module_list(modules: &[super::ModuleInst]) -> Node {
    let one = |m: &super::ModuleInst| match (m.wrecked, m.slot) {
        (w, s) if m.upgrade.is_some() => {
            let (to, at) = m.upgrade.unwrap_or_default();
            nums(&[m.module as f64, m.ready_at, w as u8 as f64, s.map_or(-1.0, |s| s as f64), to as f64, at])
        }
        (w, Some(s)) => nums(&[m.module as f64, m.ready_at, w as u8 as f64, s as f64]),
        (true, None) => nums(&[m.module as f64, m.ready_at, 1.0]),
        (false, None) => nums(&[m.module as f64, m.ready_at]),
    };
    seq(modules.iter().map(one).collect())
}

/// Where a capital ship is, and its duty.
fn ship_node(x: &super::capital::ShipState) -> Node {
    let duty = if x.duty == super::capital::Duty::Escort { "escort" } else { "station" };
    map(vec![("pos", nums(&[x.pos[0] as f64, x.pos[1] as f64])), ("route", route(&x.route)), ("duty", s(duty))])
}

/// The diary of relations: the ids once, then one line of text per sample, `hour month
/// monthly value…` with the values in the ids' order. (A line each keeps a long diary short;
/// and the save's writer cannot put a list of more than eight numbers inside a list.)
fn write_standings(st: &super::standings::Standings) -> Node {
    let one = |x: &super::standings::Sample| {
        let values: String = x.values.iter().map(|v| format!(" {v}")).collect();
        s(format!("{} {} {}{values}", x.hour, x.month, x.monthly as u8))
    };
    map(vec![("ids", seq(st.ids.iter().map(s).collect())), ("samples", seq(st.samples.iter().map(one).collect()))])
}

/// Reads [`write_standings`]; a line that does not say when it was taken is left out.
fn read_standings(node: Option<&Node>) -> super::standings::Standings {
    let Some(g) = node.map(Get) else { return Default::default() };
    let samples = g
        .list("samples")
        .iter()
        .filter_map(|line| {
            let mut words = line.split(' ');
            Some(super::standings::Sample {
                hour: words.next()?.parse().ok()?,
                month: words.next()?.parse().ok()?,
                monthly: words.next()? != "0",
                values: words.map(|v| v.parse().unwrap_or(0.0)).collect(),
            })
        })
        .collect();
    super::standings::Standings { ids: g.list("ids"), samples }
}

/// What the reports remember. The counts go by the ids of tips and stories, so a pack may
/// change its lists between saving and loading.
fn reports_node(r: &super::reports::ReportLog) -> Node {
    let counts =
        |l: &[(String, u32)]| seq(l.iter().map(|(id, k)| map(vec![("id", s(id)), ("count", n(*k as f64))])).collect());
    let name = |x: &Option<String>| x.as_ref().map_or(Node::null(0), s);
    map(vec![
        ("week", n(r.week as f64)),
        ("since_news", n(r.since_news as f64)),
        ("told", counts(&r.told)),
        ("last_tip", name(&r.last_tip)),
        ("story", name(&r.story)),
        ("printed", counts(&r.printed)),
        ("missions", nums(&r.missions.map(f64::from))),
        ("paid", r.paid.map_or(Node::null(0), n)),
        ("outposts", nums(&r.outposts.iter().map(|x| *x as f64).collect::<Vec<_>>())),
    ])
}

/// The probes on the map.
fn probes_node(c: &super::probes::Probes) -> Node {
    let one = |x: &super::probes::Probe| {
        let mut m = vec![
            ("name", s(&x.name)),
            ("kind", n(x.kind as f64)),
            ("pos", nums(&[x.pos[0] as f64, x.pos[1] as f64])),
            ("dest", nums(&[x.dest[0] as f64, x.dest[1] as f64])),
            ("launched", n(x.launched)),
            ("expires", n(x.expires)),
        ];
        if let Some(k) = x.corner {
            m.push(("corner", n(k as f64)));
        }
        if x.caught {
            m.push(("caught", n(1.0)));
        }
        if x.charted > 0 {
            m.push(("charted", n(x.charted as f64)));
        }
        map(m)
    };
    map(vec![("sent", n(c.sent as f64)), ("list", seq(c.list.iter().map(one).collect()))])
}

/// A capital ship adrift.
fn hulk_node(h: &super::hulks::Hulk) -> Node {
    map(vec![
        ("contact", n(h.contact as f64)),
        ("class", s(&h.class)),
        ("hull", n(h.hull as f64)),
        ("own", s(h.own)),
        ("company", s(h.company.id())),
    ])
}

/// The visitors: when each kind comes next, by its raid's id, and the tours under way.
fn chase_node(x: &super::pursuit::Chase) -> Node {
    let mut m = vec![("contact", n(x.contact as f64))];
    m.extend(x.speed.map(|v| ("speed", n(v as f64))));
    m.extend(x.next_try.map(|v| ("next_try", n(v))));
    m.extend(x.until.map(|v| ("until", n(v))));
    if x.warned {
        m.push(("warned", s(true)));
    }
    if let Some(band) = &x.band {
        let one = |(class, hull): &(String, f32)| map(vec![("class", s(class)), ("hull", n(*hull as f64))]);
        m.push(("band", seq(band.iter().map(one).collect())));
    }
    map(m)
}

fn tempo_node(c: &Campaign, def: &StrategyDef) -> Node {
    let t = &c.tempo;
    let some = |v: Option<f64>| v.map_or(Node::null(0), n);
    map(vec![
        ("month", some(t.month.map(f64::from))),
        ("due", nums(&t.due)),
        ("climax", some(t.climax)),
        ("last", t.last.and_then(|r| def.raids.get(r)).map_or(Node::null(0), |r| s(r.id.as_str()))),
        ("alarm", some(t.alarm)),
    ])
}

fn visitors_node(c: &Campaign, def: &StrategyDef) -> Node {
    let flights = def.visitors.iter().flat_map(|v| &v.flights);
    let next = flights.zip(&c.visitors.next).map(|(f, h)| (def.raids[f.raid].id.as_str(), n(*h))).collect();
    let tour = |t: &super::visitors::Tour| {
        let mut m = vec![
            ("contact", n(t.contact as f64)),
            ("stops", route(&t.stops)),
            ("home", route(&[t.home])),
            ("leaving", s(t.leaving)),
        ];
        m.extend(t.until.map(|h| ("until", n(h))));
        map(m)
    };
    map(vec![("next", map(next)), ("tours", seq(c.visitors.tours.iter().map(tour).collect()))])
}

/// The colony ships, the colonies and the prisoners.
fn colonies_node(c: &super::colony::Colonies) -> Node {
    let or_null = |v: Option<f64>| v.map_or(Node::null(0), n);
    let ship = |x: &super::colony::ColonyShip| {
        let mut m = vec![
            ("name", s(&x.name)),
            ("system", n(x.system as f64)),
            ("pos", nums(&[x.pos[0] as f64, x.pos[1] as f64])),
            ("route", route(&x.route)),
            ("held", s(x.held)),
            ("condition", n(x.condition as f64)),
            ("raider", or_null(x.raider.map(f64::from))),
        ];
        if let Some((raider, left)) = x.attack {
            m.push(("attack", nums(&[raider as f64, left as f64])));
        }
        map(m)
    };
    let captives = |x: &super::colony::Captives| {
        map(vec![
            ("habitats", n(x.habitats as f64)),
            ("report_at", n(x.report_at)),
            ("contact", or_null(x.contact.map(f64::from))),
        ])
    };
    map(vec![
        ("next_at", or_null(c.next_at)),
        ("ships", seq(c.ships.iter().map(ship).collect())),
        ("settled", nums(&c.settled.iter().map(|&x| x as f64).collect::<Vec<_>>())),
        ("captives", seq(c.captives.iter().map(captives).collect())),
        ("counts", nums(&[c.sent as f64, c.lost as f64, c.rescued as f64])),
    ])
}

/// What is on offer, one per base type: older saves have none, and a mod may have changed the
/// list, so whatever does not match starts afresh.
fn read_offers(g: Get, def: &StrategyDef) -> Vec<super::capital::Offer> {
    let mut out = Campaign::first_offers(def);
    for (offer, node) in out.iter_mut().zip(list(g, "offers")) {
        let v = numbers(node);
        offer.count = v.first().copied().unwrap_or(0.0) as u32;
        offer.next_at = v.get(1).copied();
    }
    out
}

/// A craft's fit, or a saved one: `[{slot, item}, …]`.
fn fit_node(fit: &[(String, usize)]) -> Node {
    seq(fit.iter().map(|(slot, i)| map(vec![("slot", s(slot)), ("item", n(*i as f64))])).collect())
}

/// An off-screen battle under way (`Campaign::offscreen`), as a mapping: its clock, its
/// units' numbers, the station and the outcomes still to apply.
fn write_offscreen(o: &super::autoresolve::Offscreen) -> Node {
    let unit = |u: &super::autoresolve::Unit| {
        map(vec![
            ("side", n(u.side as f64)),
            ("craft", u.craft.map_or(Node::null(0), |k| n(k as f64))),
            ("class", s(&u.class)),
            (
                "v",
                nums(
                    &[
                        u.hull_max,
                        u.hull,
                        u.shield_max,
                        u.shields[0],
                        u.shields[1],
                        u.armor_max,
                        u.armor[0],
                        u.armor[1],
                        u.beam,
                        u.missile,
                        u.rounds as f32,
                        u.offence,
                        u.attack,
                        if u.alive { 1.0 } else { 0.0 },
                    ]
                    .map(|x| x as f64),
                ),
            ),
        ])
    };
    let station = o.station.as_ref().map_or(Node::null(0), |st| {
        map(vec![
            ("base", n(st.base as f64)),
            (
                "v",
                nums(
                    &[
                        st.hull,
                        st.hull_max,
                        st.pool,
                        st.attack,
                        st.defence,
                        st.offence,
                        st.evasion,
                        st.return_fire[0],
                        st.return_fire[1],
                        st.stage as f32,
                        if st.alive { 1.0 } else { 0.0 },
                    ]
                    .map(|x| x as f64),
                ),
            ),
            ("modules", nums(&st.modules.iter().flat_map(|(m, hp)| [*m as f64, *hp as f64]).collect::<Vec<_>>())),
        ])
    });
    map(vec![
        ("contact", n(o.contact as f64)),
        ("began", n(o.began)),
        ("next_round", n(o.next_round)),
        ("last_round", n(o.last_round)),
        ("units", seq(o.units.iter().map(unit).collect())),
        ("station", station),
        ("destroyed", seq(o.destroyed.iter().map(s).collect())),
        ("wrecked", nums(&o.wrecked.iter().map(|m| *m as f64).collect::<Vec<_>>())),
        (
            "outcomes",
            seq(o
                .outcomes
                .iter()
                .map(|(r, a)| map(vec![("result", s(r)), ("actions", seq(a.iter().map(s).collect()))]))
                .collect()),
        ),
    ])
}

/// Reads [`write_offscreen`]'s mapping back.
fn read_offscreen(node: &Node) -> super::autoresolve::Offscreen {
    let g = Get(node);
    let v = |n: Option<&Node>| -> Vec<f32> {
        n.and_then(|n| n.as_seq()).unwrap_or(&[]).iter().filter_map(|x| x.as_str()?.parse().ok()).collect()
    };
    let at = |v: &[f32], k: usize| v.get(k).copied().unwrap_or(0.0);
    let units = g
        .node("units")
        .and_then(|n| n.as_seq())
        .unwrap_or(&[])
        .iter()
        .map(|u| {
            let u = Get(u);
            let x = v(u.node("v"));
            super::autoresolve::Unit {
                side: u.num("side").unwrap_or(0.0) as u8,
                craft: u.num("craft").map(|k| k as usize),
                class: u.str("class").unwrap_or("").into(),
                hull_max: at(&x, 0),
                hull: at(&x, 1),
                shield_max: at(&x, 2),
                shields: [at(&x, 3), at(&x, 4)],
                armor_max: at(&x, 5),
                armor: [at(&x, 6), at(&x, 7)],
                beam: at(&x, 8),
                missile: at(&x, 9),
                rounds: at(&x, 10) as u32,
                offence: at(&x, 11),
                attack: at(&x, 12),
                alive: at(&x, 13) > 0.5,
            }
        })
        .collect();
    let station = g.node("station").filter(|n| !n.is_null()).map(|n| {
        let st = Get(n);
        let x = v(st.node("v"));
        let m = v(st.node("modules"));
        super::autoresolve::Station {
            base: st.num("base").unwrap_or(0.0) as usize,
            hull: at(&x, 0),
            hull_max: at(&x, 1),
            pool: at(&x, 2),
            attack: at(&x, 3),
            defence: at(&x, 4),
            offence: at(&x, 5),
            evasion: at(&x, 6),
            return_fire: [at(&x, 7), at(&x, 8)],
            stage: at(&x, 9) as u32,
            alive: at(&x, 10) > 0.5,
            modules: m.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0] as usize, c[1])).collect(),
        }
    });
    let strings = |k: &str| -> Vec<String> {
        g.node(k)
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .filter_map(|x| x.as_str().map(str::to_string))
            .collect()
    };
    super::autoresolve::Offscreen {
        contact: g.num("contact").unwrap_or(0.0) as u32,
        units,
        station,
        began: g.num("began").map_or(0.0, |x| x as f64),
        next_round: g.num("next_round").map_or(0.0, |x| x as f64),
        last_round: g.num("last_round").map_or(0.0, |x| x as f64),
        destroyed: strings("destroyed"),
        wrecked: v(g.node("wrecked")).into_iter().map(|m| m as usize).collect(),
        outcomes: g
            .node("outcomes")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .map(|o| {
                let o = Get(o);
                let acts = o
                    .node("actions")
                    .and_then(|n| n.as_seq())
                    .unwrap_or(&[])
                    .iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect();
                (o.str("result").unwrap_or("").to_string(), acts)
            })
            .collect(),
    }
}

// --- The rival's bases and outposts (section `aliens`, #139) -----------------------------

/// The rival's places and clocks (`Campaign::aliens`).
fn write_aliens(a: &super::aliens::AlienState) -> Node {
    map(vec![
        ("started", s(a.started)),
        (
            "bases",
            seq(a
                .bases
                .iter()
                .map(|b| {
                    nums(&[
                        b.system as f64,
                        b.variant as f64,
                        b.queued as f64,
                        b.next_queue,
                        b.founded,
                        b.hangars as f64,
                        b.next_build,
                        b.next_scout,
                    ])
                })
                .collect()),
        ),
        ("outposts", seq(a.outposts.iter().map(|o| nums(&[o.system as f64, o.founded, o.opps as f64])).collect())),
        (
            "clocks",
            nums(&[
                a.next_expand,
                a.next_refound,
                a.next_growth,
                a.next_raid,
                a.next_harass,
                a.last_founded,
                a.piece_clock,
            ]),
        ),
        // Each base's queued classes, in the bases' order; and the flights that are not raids.
        ("queues", seq(a.bases.iter().map(|b| nums(&b.ships.iter().map(|x| *x as f64).collect::<Vec<_>>())).collect())),
        (
            "flights",
            seq(a
                .flights
                .iter()
                .map(|f| {
                    let job = super::fleets::Job::ALL.iter().position(|j| *j == f.job).unwrap_or(0);
                    let queued = f64::from(u8::from(f.queued));
                    nums(&[f.contact as f64, job as f64, f.since, f.next_look, queued])
                })
                .collect()),
        ),
        ("minor", nums(&[a.minor.last, a.minor.next_look])),
        ("orders", seq(a.orders.iter().map(|(p, at)| nums(&[f64::from(u8::from(*p)), at.max(-1.0e9)])).collect())),
        ("decoys", seq(a.decoys.iter().map(|((p, s), n)| nums(&[*p as f64, *s as f64, *n as f64])).collect())),
        ("pieces", seq(a.piece_work.iter().map(|(w, b)| nums(&[*w, *b as f64])).collect())),
        (
            "sizes",
            seq(a
                .sizes
                .iter()
                .map(|r| {
                    map(vec![
                        ("contact", n(r.contact as f64)),
                        ("ships", n(r.ships as f64)),
                        ("escort", r.escort.as_ref().map_or(Node::null(0), s)),
                        ("classes", seq(r.classes.iter().map(s).collect())),
                    ])
                })
                .collect()),
        ),
        (
            "assaults",
            seq(a
                .assaults
                .iter()
                .map(|x| nums(&[x.contact as f64, f64::from(u8::from(x.base)), x.system as f64]))
                .collect()),
        ),
        ("scouts", nums(&a.scouts.iter().map(|x| *x as f64).collect::<Vec<_>>())),
        ("found", nums(&a.found.iter().map(|x| *x as f64).collect::<Vec<_>>())),
        (
            "strikes",
            seq(a
                .strikes
                .iter()
                .map(|x| nums(&[x.contact as f64, x.system as f64, x.platform.map_or(-1.0, |k| k as f64)]))
                .collect()),
        ),
        (
            "hunts",
            seq(a
                .hunts
                .iter()
                .map(|h| {
                    nums(&[h.contact as f64, h.outpost as f64, h.base as f64, h.arrive, f64::from(u8::from(h.met))])
                })
                .collect()),
        ),
    ])
}

/// Reads [`write_aliens`] back; places in systems the map no longer has are dropped.
fn read_aliens(node: &Node, systems: usize, bases: usize) -> super::aliens::AlienState {
    let g = Get(node);
    let row =
        |n: &Node| -> Vec<f64> { n.as_seq().unwrap_or(&[]).iter().filter_map(|x| x.as_str()?.parse().ok()).collect() };
    let rows =
        |k: &str| -> Vec<Vec<f64>> { g.node(k).and_then(|n| n.as_seq()).unwrap_or(&[]).iter().map(row).collect() };
    let at = |v: &[f64], k: usize| v.get(k).copied().unwrap_or(0.0);
    let clocks = g.node("clocks").map(row).unwrap_or_default();
    let queues = rows("queues");
    let minor = g.node("minor").map(row).unwrap_or_default();
    super::aliens::AlienState {
        started: g.bool("started").unwrap_or(false),
        bases: rows("bases")
            .iter()
            .enumerate()
            .filter(|(_, v)| (at(v, 0) as usize) < systems)
            .map(|(k, v)| super::aliens::AlienBase {
                ships: queues.get(k).map(|q| q.iter().map(|x| *x as u8).collect()).unwrap_or_default(),
                system: at(v, 0) as usize,
                variant: at(v, 1) as u8,
                queued: at(v, 2) as u32,
                next_queue: at(v, 3),
                founded: at(v, 4),
                hangars: at(v, 5) as u32,
                next_build: v.get(6).copied().unwrap_or(f64::MAX),
                next_scout: v.get(7).copied().unwrap_or(f64::MAX),
            })
            .collect(),
        outposts: rows("outposts")
            .iter()
            .filter(|v| (at(v, 0) as usize) < systems)
            .map(|v| super::aliens::AlienOutpost {
                system: at(v, 0) as usize,
                founded: at(v, 1),
                opps: at(v, 2) as u32,
            })
            .collect(),
        next_expand: at(&clocks, 0),
        next_refound: at(&clocks, 1),
        next_growth: at(&clocks, 2),
        next_raid: at(&clocks, 3),
        next_harass: at(&clocks, 4),
        last_founded: at(&clocks, 5),
        piece_clock: at(&clocks, 6),
        sizes: g
            .node("sizes")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .map(|r| {
                let r = Get(r);
                super::aliens::RaidSize {
                    contact: r.num("contact").unwrap_or(0.0) as u32,
                    ships: r.num("ships").unwrap_or(1.0) as u32,
                    escort: r.str("escort").map(str::to_string),
                    classes: r.list("classes"),
                }
            })
            .collect(),
        assaults: rows("assaults")
            .iter()
            .filter(|v| (at(v, 2) as usize) < systems)
            .map(|v| super::aliens::Assault {
                contact: at(v, 0) as u32,
                base: at(v, 1) > 0.5,
                system: at(v, 2) as usize,
            })
            .collect(),
        scouts: g.node("scouts").map(row).unwrap_or_default().into_iter().map(|x| x as u32).collect(),
        found: g.node("found").map(row).unwrap_or_default().into_iter().map(|x| x as usize).collect(),
        strikes: rows("strikes")
            .iter()
            .map(|v| super::aliens::Strike {
                contact: at(v, 0) as u32,
                system: at(v, 1) as usize,
                platform: (at(v, 2) >= 0.0).then_some(at(v, 2) as usize),
            })
            .collect(),
        hunts: rows("hunts")
            .iter()
            .filter(|v| (at(v, 2) as usize) < bases)
            .map(|v| super::aliens::Hunt {
                contact: at(v, 0) as u32,
                outpost: at(v, 1) as usize,
                base: at(v, 2) as usize,
                arrive: at(v, 3),
                met: at(v, 4) > 0.5,
            })
            .collect(),
        flights: rows("flights")
            .iter()
            .filter_map(|v| {
                Some(super::fleets::Flight {
                    contact: at(v, 0) as u32,
                    job: *super::fleets::Job::ALL.get(at(v, 1) as usize)?,
                    since: at(v, 2),
                    next_look: at(v, 3),
                    queued: at(v, 4) > 0.5,
                })
            })
            .collect(),
        minor: super::fleets::MinorClock { last: at(&minor, 0), next_look: at(&minor, 1) },
        orders: rows("orders").iter().map(|v| (at(v, 0) > 0.5, at(v, 1))).collect(),
        decoys: rows("decoys").iter().map(|v| ((at(v, 0) as usize, at(v, 1) as usize), at(v, 2) as u32)).collect(),
        piece_work: rows("pieces").iter().map(|v| (at(v, 0), at(v, 1) as u32)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    #[test]
    fn a_list_of_saves_reads_only_their_outer_lines() {
        let (d, _) = build(SAMPLE);
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 7);
        (c.hours, c.money, c.difficulty) = (50.5, 1234567.0, 3);
        let s = summary(&write(&c, &d, "sample", &[])).expect("a whole save");
        assert_eq!((s.hours, s.money, s.difficulty), (50.5, 1234567.0, 3));
        assert_eq!(summary("save: 1\n  hours: 5\nmoney: 3"), None, "an inner 'hours' is not the campaign's");
        assert_eq!(summary("hours: soon\nmoney: 3"), None);
    }

    /// A save from before there were starting materials is given them, but only once.
    #[test]
    fn an_older_save_is_given_the_starting_materials_once() {
        let text = SAMPLE.replacen("start: {", "start: {materials: {iron: 7}, ", 1);
        let (d, errors) = build(
            &(text + "resources: {iron: {name: Iron}}\nfacility_types: {mine: {role: mining, cost: 1, time: 1h}}\n"),
        );
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 1, 7);
        c.logistics.base_goods[0].clear();
        let packs = [PackRef { id: "default".into(), version: "1".into() }];
        let new = write(&c, &d, "default", &packs);
        assert_eq!(read(&new, &d, &packs).unwrap().goods_at(&d, 0, "iron"), 0.0);
        let old = new.replace("  materials: true\n", "");
        assert_ne!(old, new);
        assert_eq!(read(&old, &d, &packs).unwrap().goods_at(&d, 0, "iron"), 7.0);
    }

    /// A save from before a base fought with its own guns is given the first one, but only once;
    /// and a chapter that is to be offered again is remembered.
    #[test]
    fn an_older_save_is_given_one_gun_and_retries_are_kept() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        });
        let rules = content.unwrap().rules;
        let d = rules.strategy.as_ref().unwrap();
        let mut c = Campaign::new(d, 1, 7);
        let guns = |c: &Campaign| c.bases[0].modules.iter().filter(|m| d.modules[m.module].group == "defence").count();
        assert_eq!(guns(&c), 1);
        c.bases[0].modules.retain(|m| d.modules[m.module].group != "defence");
        let retry = |event, at, mission| super::super::story::Retry { event, at, mission };
        c.story.retries = vec![retry(2, Some(99.5), 1), retry(3, None, 0)];
        let new = write(&c, d, "default", &[]);
        let back = read(&new, d, &[]).unwrap();
        assert_eq!((guns(&back), &back.story.retries), (0, &c.story.retries));
        let old = new.replace("guns: true\n", "");
        assert_ne!(old, new);
        assert_eq!(guns(&read(&old, d, &[]).unwrap()), 1);
    }

    /// The first base has crew quarters and a depot to be seen. A save from before that is given
    /// them, but only once, and what was built already is not doubled.
    #[test]
    fn an_older_save_is_given_quarters_and_a_depot_once() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        });
        let rules = content.unwrap().rules;
        let d = rules.strategy.as_ref().unwrap();
        let mut c = Campaign::new(d, 1, 7);
        let count = |c: &Campaign, id: &str| c.bases[0].modules.iter().filter(|m| d.modules[m.module].id == id).count();
        assert_eq!((count(&c, "quarters"), count(&c, "supply_depot")), (1, 1), "a new campaign has both");
        let all = c.bases[0].modules.len();
        // Dismantled by the player: a new save leaves it so.
        c.bases[0].modules.retain(|m| d.modules[m.module].id != "quarters");
        let new = write(&c, d, "default", &[]);
        assert_eq!(count(&read(&new, d, &[]).unwrap(), "quarters"), 0);
        // An old save: the quarters are put there, the depot it has is not doubled.
        let old = new.replace("housing: true\n", "");
        assert_ne!(old, new);
        let back = read(&old, d, &[]).unwrap();
        assert_eq!((count(&back, "quarters"), count(&back, "supply_depot")), (1, 1));
        assert_eq!(back.bases[0].modules.len(), all);
    }

    /// Damage of every kind a hand edit or a changed mod can do to a save: each number in
    /// turn is replaced by a huge, a negative or an unreadable one. Loading must answer with
    /// a campaign or an error, and a campaign that loads must be able to run on.
    #[test]
    fn a_damaged_save_is_refused_or_runs_but_never_crashes() {
        let (d, errors) = build(SAMPLE);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 1, 7);
        c.buy(&d, 0, Product::Item(0), 2).unwrap();
        c.manufacture(&d, 0, Product::Hull(0), 2).unwrap();
        let _ = c.survey(&d, 0, 1);
        for _ in 0..40 {
            c.advance(&d, 24.0);
        }
        let _ = c.manufacture(&d, 0, Product::Hull(0), 2);
        c.count_activity(&d, [100.0, 100.0], 1);
        let packs = [PackRef { id: "default".into(), version: "1".into() }];
        let text = write(&c, &d, "default", &packs);
        let bytes = text.as_bytes();
        let mut at = 0;
        let mut tried = 0;
        while at < bytes.len() {
            // A run of digits that is not part of a word.
            let word = at > 0 && (bytes[at - 1].is_ascii_alphanumeric() || b"_.".contains(&bytes[at - 1]));
            if !bytes[at].is_ascii_digit() || word {
                at += 1;
                continue;
            }
            let end =
                (at..bytes.len()).find(|&k| !(bytes[k].is_ascii_digit() || bytes[k] == b'.')).unwrap_or(bytes.len());
            for bad in ["999", "-1", "x"] {
                let broken = format!("{}{bad}{}", &text[..at], &text[end..]);
                tried += 1;
                let run = std::panic::catch_unwind(|| {
                    if let Ok(mut c) = read(&broken, &d, &packs) {
                        c.advance(&d, 30.0);
                    }
                });
                let line = text[..at].lines().count();
                assert!(run.is_ok(), "line {line}, {bad}: {}", text.lines().nth(line.max(1) - 1).unwrap_or(""));
            }
            at = end;
        }
        assert!(tried > 100, "{tried}");
    }

    #[test]
    fn messages_of_an_old_save_find_their_report_by_their_text() {
        use super::super::MessageKind as K;
        assert_eq!(K::of_save(None, "Monthly report: score +3"), K::Monthly);
        assert_eq!(K::of_save(None, "Raiders struck Home unopposed"), K::Raid);
        assert_eq!(K::of_save(None, "Home's defences drove the raid off"), K::Raid);
        assert_eq!(K::of_save(Some("other"), "Monthly report of a mod's own"), K::Other);
    }

    #[test]
    fn a_save_round_trips_and_refuses_missing_packs() {
        let (d, _) = build(SAMPLE);
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 1, 7);
        c.start_research(&d, 0, d.topic("plasma").unwrap()).unwrap();
        c.buy(&d, 0, Product::Item(0), 2).unwrap();
        c.manufacture(&d, 0, Product::Hull(0), 1).unwrap();
        c.flags.push("met_the_senate".into());
        c.story.assignments.push("m1".into());
        for _ in 0..40 {
            c.advance(&d, 24.0);
        }
        c.pilots[0].state = PilotState::Injured(c.hours + 10.5);
        // The reports' history and activity (app NEXT) are saved too.
        assert!(!c.history.is_empty(), "40 days close a month");
        c.count_activity(&d, [100.0, 100.0], 1);
        // A wreck and a delivery waiting for room (app 0.19.0) are saved too.
        c.bases[0].modules[0].wrecked = true;
        c.deliveries.push(Delivery {
            product: Product::Item(0),
            base: 0,
            count: 3,
            arrive_at: c.hours + 1.0,
            held: true,
            from_parts: false,
            from: Some(1),
        });
        let packs = [
            PackRef { id: "default".into(), version: "0.6.7".into() },
            PackRef { id: "mymod".into(), version: "1".into() },
        ];
        let text = write(&c, &d, "default", &packs);
        assert_eq!(header(&text).unwrap().0, "default");
        let back = read(&text, &d, &packs).unwrap();
        assert_eq!(back, c, "everything round-trips");
        // A section of another version is refused, naming it (RQ-S-28).
        let newer = text.replace("story: 2", "story: 3");
        assert!(read(&newer, &d, &packs).unwrap_err().contains("story section is version 3"));
        // And the game continues identically from the save.
        let (mut a, mut b) = (c.clone(), back);
        a.advance(&d, 300.0);
        b.advance(&d, 300.0);
        assert_eq!(a, b);
        let err = read(&text, &d, &packs[..1]).unwrap_err();
        assert!(err.contains("mymod"), "{err}");
        // A pack updated since: loads, with a notice.
        let mut newer = packs.to_vec();
        newer[0].version = "9.9.9".into();
        let updated = read(&text, &d, &newer).unwrap();
        assert!(updated.notices.iter().any(|n| n.contains("9.9.9")), "{:?}", updated.notices);
        // A save from other rules (an index out of range) is refused, not a crash.
        let broken = text.replacen("type: 0", "type: 9", 1);
        assert!(read(&broken, &d, &packs).unwrap_err().contains("loaded rules"));
    }
}
