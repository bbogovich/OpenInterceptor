//! # What the player needs for a mission, and when the enemy is there
//!
//! Two pure functions for the editor's *Campaign* page, which only draws what they answer:
//!
//! - [`suggest`] reads a mission and says what its `offer: {ready: …}` should ask for, each line
//!   with its reason in plain words;
//! - [`journey`] says how long the enemy of an `offer: {approach: …}` is under way, and how long
//!   fighters from the first base need to the same place.
//!
//! Both look at the rules only. They judge a campaign as it begins and by simple rules of thumb,
//! so what they say is a proposal, never a condition the game sets.

use crate::content::mission::MissionDef;
use crate::content::reach::Reach;
use crate::content::rules::{BeamClass, DamageMode, Ruleset, ShipClass};
use crate::content::schema::Get;
use crate::content::strategy::{lanes_from, MapKind, StrategyDef, Travel};
use crate::formats::yaml::Node;
use crate::script::battle::id as query;
use crate::script::Expr;

/// The most hits of one gun that are a fair fight with one enemy. (A rule of thumb for the
/// proposal: with two guns firing three times a second it is a quarter of a minute on target.)
const FAIR_HITS: f32 = 80.0;

/// One line of `ready:` that would suit a mission.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    /// The key inside `ready:` (`research`, `items`).
    pub key: String,
    /// What to put there: one topic or one item.
    pub value: String,
    /// The reason, for the person who reads it.
    pub why: String,
}

/// What `mission` asks of the player: the missile it needs, a gun that stops engines where
/// something is to be stopped, the weakest gun that is a match for the toughest enemy, and the
/// research that opens each. Empty for a campaign without a strategy layer.
pub fn suggest(rules: &Ruleset, mission: &str) -> Vec<Suggestion> {
    let mut out: Vec<Suggestion> = Vec::new();
    let Some(def) = &rules.strategy else { return out };
    let Some(m) = rules.missions.iter().find(|m| m.id.eq_ignore_ascii_case(mission)) else { return out };
    let mut add = |key: &str, value: &str, why: String| {
        if !out.iter().any(|s| s.key == key && s.value == value) {
            out.push(Suggestion { key: key.into(), value: value.into(), why });
        }
    };
    // 1. What the mission itself says it needs.
    if let Some(i) = m.needs.as_ref().and_then(|(missile, _)| def.item(missile)) {
        let name = &def.items[i].name;
        add("items", &def.items[i].id, format!("the mission needs it: somebody has to carry the {name}"));
        if let Some((topic, why)) = opened(def, i) {
            add("research", &topic, why);
        }
    }
    let guns = guns(rules, def);
    let day = |g: &Gun| def.earliest(&def.way_to_item(g.item)).unwrap_or(f32::MAX);
    // 2. A gun that stops a craft without destroying it.
    if let Some(role) = to_disable(m) {
        let stops = guns.iter().filter(|g| g.beam.damage_mode == DamageMode::Systems);
        if let Some(g) = stops.min_by(|a, b| day(a).total_cmp(&day(b))) {
            if let Some((topic, why)) = opened(def, g.item) {
                let name = &def.items[g.item].name;
                add("research", &topic, format!("'{role}' has to be disabled, and the {name} does that; {why}"));
            }
        }
    }
    // 3. The weakest gun that is a match for the toughest enemy that must be beaten.
    if let Some((role, class)) = toughest(rules, m) {
        let plain: Vec<&Gun> = guns.iter().filter(|g| g.beam.damage_mode != DamageMode::Systems).collect();
        let fair = plain.iter().filter(|g| hits(g.beam, class) <= FAIR_HITS);
        let weakest = fair.min_by(|a, b| a.beam.damage.total_cmp(&b.beam.damage));
        // (With none good enough, the best there is.)
        let best = weakest.or_else(|| plain.iter().max_by(|a, b| a.beam.damage.total_cmp(&b.beam.damage)));
        if let Some(g) = best {
            if let Some((topic, why)) = opened(def, g.item) {
                let (gun, n) = (&def.items[g.item].name, hits(g.beam, class).ceil());
                let foe = &class.name;
                add(
                    "research",
                    &topic,
                    format!("the toughest that must be beaten ('{role}', {foe}) falls to {n} hits of the {gun}; {why}"),
                );
            }
        }
    }
    out
}

/// A gun the player can get.
struct Gun<'a> {
    /// Index of its item.
    item: usize,
    beam: &'a BeamClass,
}

/// The guns that can be bought, made or are in store at the start. (One that is only found on
/// wrecks cannot be counted on.)
fn guns<'a>(rules: &'a Ruleset, def: &StrategyDef) -> Vec<Gun<'a>> {
    let reach = Reach::of(rules);
    let stocked = |id: &str| def.start.stock.iter().any(|(i, n)| i == id && *n > 0);
    (0..def.items.len())
        .filter(|&i| {
            let x = &def.items[i];
            x.kind == "beam"
                && (stocked(&x.id)
                    || ((x.cost > 0.0 || x.prod_time > 0.0) && reach.item_missing(rules, def, i).is_none()))
        })
        .filter_map(|i| {
            let beam = rules.beams.iter().find(|b| b.id.eq_ignore_ascii_case(&def.items[i].id))?;
            (beam.psi.is_none() && beam.damage > 0.0).then_some(Gun { item: i, beam })
        })
        .collect()
}

/// The topic that opens item `i`, and the words that say so with the earliest day; `None` for one
/// that is open from the start.
fn opened(def: &StrategyDef, i: usize) -> Option<(String, String)> {
    let item = &def.items[i];
    let t = def.unlocked_by(&format!("items.{}", item.id)).or_else(|| {
        // Its own `requires:` may name the topic instead: the last one on that way.
        let way = def.way_to(item.requires.as_ref()?);
        way.topics.into_iter().max_by_key(|&t| def.way_to_topic(t).topics.len())
    })?;
    let topic = &def.research[t];
    if def.start.research.contains(&topic.id) {
        return None;
    }
    let when = match def.earliest(&def.way_to_topic(t)) {
        Some(day) => format!(", finished on day {} at the earliest with the first base's laboratories", day.ceil()),
        None => String::new(),
    };
    Some((topic.id.clone(), format!("'{}' opens it{when}", topic.name)))
}

/// How many hits of `beam` one craft of `class` takes: shields, then armour and hull.
fn hits(beam: &BeamClass, class: &ShipClass) -> f32 {
    let on_shields = beam.damage * beam.shield_factor.max(0.01);
    class.shields.max(0.0) / on_shields + (class.armor.max(0.0) + class.hull.max(0.0)) / beam.damage
}

/// Calls `see` with every query of `e` that has to come true for it: not those under a `not`.
fn wanted(e: &Expr, see: &mut dyn FnMut(u16, &[Expr])) {
    match e {
        Expr::Query(id, args) => see(*id, args),
        Expr::Binary(_, a, b) => {
            wanted(a, see);
            wanted(b, see);
        }
        _ => {}
    }
}

/// The groups that the battle's goals ask one of `queries` about, with the query. `more`: also the
/// objectives that are not needed to win.
fn asked(m: &MissionDef, queries: &[u16], more: bool) -> Vec<(u16, usize)> {
    let mut out = Vec::new();
    let tasks = m.tasks.iter().filter(|_| more).flat_map(|t| [&t.when, &t.keep, &t.each]);
    for e in [&m.win, &m.secured].into_iter().chain(tasks).flatten() {
        wanted(e, &mut |id, args| {
            if let Some(Expr::Num(role)) = args.first().filter(|_| queries.contains(&id)) {
                out.push((id, *role as usize));
            }
        });
    }
    out
}

/// The first group that has to be stopped without being destroyed.
fn to_disable(m: &MissionDef) -> Option<&str> {
    let ask = asked(m, &[query::DISABLED, query::CAPTURED_ANY, query::BOARDABLE, query::INSPECTED], true);
    ask.into_iter().find_map(|(id, r)| {
        let role = m.roles.get(r)?;
        // An inspection needs it only of a craft that must lie still, and one that gives up by
        // itself can be stopped with any gun.
        let still = id != query::INSPECTED || role.inspect.as_ref().is_some_and(|i| i.disabled);
        (still && role.yields.is_none() && role.hull > 0.0).then_some(role.name.as_str())
    })
}

/// The craft with the most to shoot away among those that must be destroyed.
fn toughest<'a>(rules: &'a Ruleset, m: &'a MissionDef) -> Option<(&'a str, &'a ShipClass)> {
    let beaten = asked(m, &[query::DESTROYED_ALL, query::DESTROYED_ANY, query::DESTROYED, query::GONE], false);
    let roles = beaten.into_iter().filter_map(|(_, r)| m.roles.get(r));
    // (A mission that needs a missile of its own means it for its biggest target.)
    let small = |c: &&ShipClass| m.needs.is_none() || matches!(c.kind, crate::content::rules::ShipKind::Fighter);
    let classes = roles.flat_map(|r| r.classes.iter().map(move |c| (r.name.as_str(), c)));
    let known = classes.filter_map(|(role, c)| Some((role, rules.ship(rules.ship_id(c)?))));
    let mass = |c: &ShipClass| c.shields + c.armor + c.hull;
    known.filter(|(_, c)| small(c)).max_by(|a, b| mass(a.1).total_cmp(&mass(b.1)))
}

// --- The way -----------------------------------------------------------------------------

/// How long an enemy is under way, in hours. Shortest and longest differ where the start or the
/// target is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Journey {
    pub shortest: f32,
    pub longest: f32,
    /// What the campaign's first craft needs from the first base to the target that is nearest to
    /// it and the one farthest from it; `None`: no way leads to any.
    pub fighters: Option<[f32; 2]>,
}

/// The journey of an `approach:` block (`None` on a map that is drawn anew for every game, or
/// where the block names nothing that exists yet).
pub fn journey(rules: &Ruleset, approach: &Node) -> Option<Journey> {
    let def = rules.strategy.as_ref()?;
    let map = &def.map;
    if !matches!(map.kind, MapKind::Fixed) || map.systems.is_empty() {
        return None;
    }
    let a = Get(approach);
    let home = map.star(&def.start.bases.first()?.system)?;
    let bases: Vec<usize> = def.start.bases.iter().filter_map(|b| map.star(&b.system)).collect();
    let targets = match a.str("to").unwrap_or("base") {
        "base" => bases.clone(),
        "system" => (0..map.systems.len()).filter(|&s| !map.systems[s].hidden).collect(),
        id => map.star(id).map(|s| vec![s]).unwrap_or_else(|| kind_at_start(def, id)),
    };
    let speed = a.num("speed").unwrap_or(600.0).max(1.0);
    // The distance from every possible start to every possible target.
    let mut ways: Vec<f32> = Vec::new();
    for &to in &targets {
        let far = map.ways(to, true);
        let free = |s: &usize| *s != to && !bases.contains(s) && far[*s].is_some();
        let starts: Vec<usize> = match (a.str("from"), a.num("jumps")) {
            (Some(id), _) => map.star(id).map(|s| vec![s]).unwrap_or_else(|| homes(def, id)),
            (None, Some(n)) => {
                let lanes = lanes_from(map.systems.len(), &map.lane_pairs(true), to);
                let near = |s: &usize| lanes[*s].filter(|k| *k <= n.max(1.0) as u32);
                let most = (0..lanes.len()).filter(free).filter_map(|s| near(&s)).max();
                (0..lanes.len()).filter(free).filter(|s| most.is_some() && near(s) == most).collect()
            }
            // From far away: the farthest star on a map with lanes, else a ring round the map.
            (None, None) if map.travel == Travel::Lanes => {
                let direct = |s: &usize| {
                    let (p, q) = (map.systems[*s].pos, map.systems[to].pos);
                    (p[0] - q[0]).hypot(p[1] - q[1])
                };
                (0..far.len()).filter(free).max_by(|a, b| direct(a).total_cmp(&direct(b))).into_iter().collect()
            }
            (None, None) => {
                ways.extend(ring(def, to));
                continue;
            }
        };
        ways.extend(starts.into_iter().filter(|s| *s != to).filter_map(|s| far[s]));
    }
    let from_home = map.ways(home, false);
    let own = own_speed(def)?;
    let out: Vec<f32> = targets.iter().filter_map(|&t| from_home[t]).map(|d| d / own).collect();
    let ends = |v: &[f32]| Some([v.iter().copied().reduce(f32::min)?, v.iter().copied().reduce(f32::max)?]);
    let [shortest, longest] = ends(&ways)?.map(|d| d / speed);
    Some(Journey { shortest, longest, fighters: ends(&out) })
}

/// The nearest and the farthest a flight can start from when it comes from outside a map without
/// lanes (the ring of [`crate::campaign::Campaign`]'s far-off points).
fn ring(def: &StrategyDef, to: usize) -> [f32; 2] {
    let at = |k: usize, f: fn(f32, f32) -> f32| def.map.systems.iter().map(|s| s.pos[k]).reduce(f).unwrap_or(0.0);
    let (lo, hi) = ([at(0, f32::min), at(1, f32::min)], [at(0, f32::max), at(1, f32::max)]);
    let radius = (hi[0] - lo[0]).hypot(hi[1] - lo[1]).max(1000.0) * 0.6;
    let p = def.map.systems[to].pos;
    let off = (p[0] - (lo[0] + hi[0]) / 2.0).hypot(p[1] - (lo[1] + hi[1]) / 2.0);
    [(radius - off).abs(), radius + off]
}

/// The stars that have a facility of type `kind` when the campaign begins.
pub fn kind_at_start(def: &StrategyDef, kind: &str) -> Vec<usize> {
    let Some(l) = &def.logistics else { return Vec::new() };
    let sites = l.corporations.iter().flat_map(|c| &c.start).filter(|(t, _)| l.facility_types[*t].id == kind);
    sites.filter_map(|(_, star)| def.map.star(star)).collect()
}

/// The stars where `faction` is at home when the campaign begins, as far as the rules say.
pub fn homes(def: &StrategyDef, faction: &str) -> Vec<usize> {
    let corps = def.logistics.iter().flat_map(|l| &l.corporations).filter(|c| c.id == faction);
    let sites = corps.flat_map(|c| &c.start).map(|(_, star)| star);
    let raids = def.raids.iter().filter(|r| r.faction == faction).filter_map(|r| r.from.as_ref());
    let mut out: Vec<usize> = sites.chain(raids).filter_map(|star| def.map.star(star)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Map units an hour of the fastest craft the campaign begins with (of all it can have, if it
/// begins with none), without equipment.
fn own_speed(def: &StrategyDef) -> Option<f32> {
    let speed = |h: &crate::content::strategy::Hull| def.hull_speed(h, h.mass);
    let first = def.start.craft.iter().filter_map(|c| Some(&def.hulls[def.hull(&c.hull)?])).filter(|h| !h.transport);
    let first = first.map(speed).reduce(f32::max);
    first.or_else(|| def.hulls.iter().filter(|h| !h.transport).map(speed).reduce(f32::max)).filter(|s| *s > 0.0)
}

#[cfg(test)]
mod tests;
