//! # What can be wrong with a mission that still loads
//!
//! The mission reader ([`crate::content::mission`]) already refuses unknown classes, roles,
//! words and conditions. This module looks for faults that only show in a battle: a group
//! that can never arrive, a battle that cannot end, craft inside each other, a behaviour
//! nobody defines, a chapter of the campaign that waits for something that never comes.
//!
//! [`check_mission`] checks one mission and is quick enough to run after every edit: it
//! loads no model and opens no window. The mission editor's *Check* page calls it.

use super::campaign::Reach;
use super::{Finding, Severity, Sources};
use crate::content::mission::{MissionDef, RoleDef};
use crate::content::rules::{Ruleset, ShipKind};
use crate::content::Content;
use crate::mission::MissionRun;
use crate::script::battle::id as query;
use crate::script::{Expr, Op};
use crate::sim::collision::{inside_shape, Shape};
use std::sync::Arc;

/// The radius taken for every craft when no shapes are given: small enough that only craft
/// put (nearly) on the same spot are reported.
const BLIND_RADIUS: f32 = 5.0;

/// Everything wrong with the mission `id`: what the loader said about it and what the checks
/// here find, each with its file and line.
///
/// `shapes` are the class shapes, by class index, if the caller has them (the editor's map
/// does). With none, overlaps are judged by positions alone.
pub fn check_mission(content: &Content, id: &str, shapes: &[Shape]) -> Vec<Finding> {
    let about = |f: &Finding| f.kind == "mission" && f.id.eq_ignore_ascii_case(id);
    let mut out: Vec<Finding> =
        content.errors.iter().map(|e| Finding::read(Severity::Error, e)).filter(about).collect();
    let rules = Arc::new(content.rules.clone());
    if let Some(m) = rules.missions.iter().find(|m| m.id.eq_ignore_ascii_case(id)) {
        let shapes = Arc::new(padded(&rules, shapes));
        let reach = Reach::of(&rules);
        out.extend(findings(&rules, &shapes, &reach, m));
    }
    super::locate(&mut out, &Sources::read(content));
    out
}

/// One shape a class: those given, and a small sphere for the rest.
fn padded(rules: &Ruleset, shapes: &[Shape]) -> Vec<Shape> {
    (0..rules.ships.len()).map(|k| shapes.get(k).cloned().unwrap_or_else(|| Shape::sphere(BLIND_RADIUS))).collect()
}

/// The findings of one mission (all its `random:` forms), each said once.
pub(super) fn findings(rules: &Arc<Ruleset>, shapes: &Arc<Vec<Shape>>, reach: &Reach, m: &MissionDef) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    for form in m.choices() {
        let mut one = Vec::new();
        names(rules, form, &mut one);
        orders(rules, form, &mut one);
        timing(form, &mut one);
        texts(form, &mut one);
        places(rules, shapes, form, &mut one);
        needs(rules, reach, form, &mut one);
        for f in one {
            if !out.contains(&f) {
                out.push(f);
            }
        }
    }
    if let Some(def) = &rules.strategy {
        super::offers::findings(def, &m.id, &mut out);
    }
    out
}

/// A finding about the key `path` of mission `m`.
fn about(severity: Severity, m: &MissionDef, path: &str, message: String) -> Finding {
    Finding::at(severity, &format!("missions.{}.{path}", m.id), message)
}

/// Names the reader takes as they come.
fn names(rules: &Ruleset, m: &MissionDef, out: &mut Vec<Finding>) {
    let mut wrong = |severity, path: String, message: String| out.push(about(severity, m, &path, message));
    if let Some(c) = m.player_class.as_ref().filter(|c| rules.ship_id(c).is_none()) {
        wrong(Severity::Error, "player.class".into(), format!("unknown class '{c}'"));
    }
    for r in &m.roles {
        let at = |key: &str| format!("roles.{}.{key}", r.name);
        if let Some(f) = r.faction.as_ref().filter(|f| rules.faction_id(f).is_none()) {
            wrong(Severity::Error, at("faction"), format!("unknown faction '{f}'"));
        }
        let behaviours = r.behaviour.iter().map(|b| ("behaviour", b));
        for (key, b) in behaviours.chain(r.personalities.iter().map(|(b, _)| ("personalities", b))) {
            if rules.behaviour_id(b).is_none() {
                wrong(Severity::Error, at(key), format!("unknown behaviour '{b}'"));
            }
        }
        for s in &r.destroyed_systems {
            let kind = crate::content::equipment::SystemKind::parse(s);
            if kind.is_none() && rules.system_id(s).is_none() {
                wrong(Severity::Error, at("destroyed_systems"), format!("unknown system '{s}'"));
            }
        }
        for c in classes_of(rules, r).filter(|_| r.superweapon.is_some()) {
            let class = rules.ship(c);
            match class.superweapon.as_ref().map(|g| g.beam.sound.as_ref()) {
                None => {
                    wrong(Severity::Error, at("superweapon"), format!("the class '{}' has no superweapon:", class.id));
                }
                Some(Some(s)) if !rules.sounds.contains_key(s) => {
                    let message = format!("the superweapon of '{}': sounds: has no '{s}'", class.id);
                    wrong(Severity::Warning, at("superweapon"), message);
                }
                _ => {}
            }
        }
        // Parts have to be modules of the ship they are said to be part of.
        for id in r.classes.iter().filter(|_| r.part_of.is_some()) {
            let whole = r.part_of.map(|p| &m.roles[p]);
            let fits = |c: &crate::content::rules::ShipClassId| {
                rules.ship(*c).modules.iter().any(|x| rules.ship(x.class).id.eq_ignore_ascii_case(id))
            };
            let own = |w: &&RoleDef| w.modules.iter().flatten().any(|(_, c)| c.eq_ignore_ascii_case(id));
            if let Some(w) = whole.filter(|w| !own(w) && !classes_of(rules, w).any(|c| fits(&c))) {
                wrong(Severity::Error, at("part_of"), format!("no craft of '{}' has a module '{id}'", w.name));
            }
        }
        if let Some(state) = r.state.as_ref().filter(|s| !classes_of(rules, r).any(|c| has_state(rules, c, s))) {
            wrong(Severity::Warning, at("state"), format!("no class of the group has a state '{state}'"));
        }
        for c in classes_of(rules, r) {
            let class = rules.ship(c);
            for (slot, _) in r.modules.iter().flatten() {
                // (A station's modules may sit at mounts of its model that the rules do not list.)
                if !class.modules.is_empty() && !class.modules.iter().any(|x| x.slot.eq_ignore_ascii_case(slot)) {
                    let message = format!("{} lists no module slot '{slot}'", class.id);
                    wrong(Severity::Warning, at("modules"), message);
                }
            }
        }
    }
    let factions = |f: &str| rules.faction_id(f).is_some();
    let scores = rules.strategy.as_ref().map(|s| &s.scores).filter(|s| !s.is_empty());
    let all = super::campaign::mission_actions(m);
    for (path, a) in all.flat_map(|(path, a)| super::campaign::plain(a).into_iter().map(move |a| (path.clone(), a))) {
        let Some(name) = a.args.first() else { continue };
        if a.name == "relation" && !factions(name) {
            wrong(Severity::Error, path, format!("relation: unknown faction '{name}'"));
        } else if a.name == "score" && scores.is_some_and(|s| !s.iter().any(|(k, _)| k == name)) {
            let message = format!("score({name}): the campaign's scores: has no '{name}', so it gives no points");
            wrong(Severity::Warning, path, message);
        }
    }
    let points = m.jump_points.len();
    let waves = m.waves.iter().enumerate().filter_map(|(k, w)| Some((format!("waves[{k}]"), w.at.as_ref()?)));
    for (at, arrival) in m.roles.iter().map(|r| (format!("roles.{}", r.name), &r.at)).chain(waves) {
        if let Some(crate::content::mission::JumpWay::Own(n)) = arrival.jump_point {
            if n >= points {
                let message = format!("jump point {}: the mission names {points} in jump_points:", n + 1);
                wrong(Severity::Error, format!("{at}.at.jump_point"), message);
            }
        }
    }
}

/// The classes a role may bring.
fn classes_of<'a>(rules: &'a Ruleset, r: &'a RoleDef) -> impl Iterator<Item = crate::content::rules::ShipClassId> + 'a {
    r.classes.iter().filter_map(|c| rules.ship_id(c))
}

/// Whether a class's looks have a state of this name (`build_60`).
fn has_state(rules: &Ruleset, class: crate::content::rules::ShipClassId, state: &str) -> bool {
    let set = rules.model_set(rules.ship(class).model_set);
    set.states.iter().any(|(s, _)| s == state) || set.state_models.iter().any(|(s, _)| s == state)
}

/// The lines of `orders:` no behaviour can fly for a class they are given to.
fn orders(rules: &Ruleset, m: &MissionDef, out: &mut Vec<Finding>) {
    for line in super::unflyable_orders(rules, m) {
        let (path, message) = line.split_once(": ").unwrap_or(("roles", line.as_str()));
        out.push(about(Severity::Error, m, path, message.to_string()));
    }
}

/// Whether `e` can ever be true, when only the roles in `here` ever arrive and the battle is
/// over at `limit` seconds. It errs towards "yes": only what certainly never holds is "no".
fn possible(e: &Expr, here: &[bool], limit: Option<f32>) -> bool {
    let arrives = |args: &[Expr]| match args.first() {
        Some(Expr::Num(k)) => here.get(*k as usize).copied().unwrap_or(true),
        _ => true,
    };
    match e {
        Expr::Bool(b) => *b,
        Expr::Num(n) => *n != 0.0,
        // These are false for a group that has not entered the battle.
        Expr::Query(
            query::ALIVE
            | query::DESTROYED
            | query::DESTROYED_ALL
            | query::DESTROYED_ANY
            | query::RETREATED_ALL
            | query::CAPTURED_ANY
            | query::ARRIVED,
            args,
        ) => arrives(args),
        Expr::Binary(Op::And, a, b) => possible(a, here, limit) && possible(b, here, limit),
        Expr::Binary(Op::Or, a, b) => possible(a, here, limit) || possible(b, here, limit),
        // `time > 20min` in a battle whose timer ends it after ten.
        Expr::Binary(Op::Gt | Op::Ge, a, b) => match (a.as_ref(), b.as_ref(), limit) {
            (Expr::Query(query::TIME, _), Expr::Num(t), Some(end)) => *t < end,
            _ => true,
        },
        _ => true,
    }
}

/// Groups and waves that never come, conditions that never hold, battles that cannot end.
fn timing(m: &MissionDef, out: &mut Vec<Finding>) {
    // The timer ends the battle, unless the mission goes on after it is decided.
    let limit = m.timer.as_ref().filter(|_| m.secured.is_none() && m.over.is_none()).map(|(t, _)| *t);
    let mut here: Vec<bool> = m.roles.iter().map(|r| r.arrive.is_none()).collect();
    // A group is brought by its own `arrive:` or by a wave, both of which may wait for another
    // group: go round until nothing more is added.
    loop {
        let mut added = false;
        for (k, r) in m.roles.iter().enumerate() {
            let waits_for = |way: Option<usize>| way.is_none_or(|x| here.get(x).copied().unwrap_or(false));
            let own = r.arrive.as_ref().is_some_and(|e| possible(e, &here, limit)) && waits_for(r.at.hangar);
            let wave = m.waves.iter().any(|w| {
                let hangar = w.at.as_ref().map_or(r.at.hangar, |a| a.hangar);
                w.role == k && possible(&w.when, &here, limit) && waits_for(hangar)
            });
            // Recovery craft and pods are sent out by the race for a disabled ship (`claim:`).
            let called = m
                .claim
                .as_ref()
                .is_some_and(|c| c.pods == Some(k) || c.sides.iter().any(|s| s.crews().any(|r| r == k)));
            if !here[k] && (own || wave || called) {
                here[k] = true;
                added = true;
            }
        }
        if !added {
            break;
        }
    }
    let mut wrong = |severity, path: String, message: &str| out.push(about(severity, m, &path, message.to_string()));
    for (r, _) in m.roles.iter().zip(&here).filter(|(_, here)| !**here) {
        wrong(Severity::Warning, format!("roles.{}.arrive", r.name), "this group can never arrive");
    }
    for (k, w) in m.waves.iter().enumerate() {
        if !possible(&w.when, &here, limit) {
            wrong(Severity::Warning, format!("waves[{k}].when"), "this wave can never come");
        }
    }
    for (k, c) in m.chatter.iter().enumerate() {
        if !possible(&c.when, &here, limit) {
            wrong(Severity::Warning, format!("chatter[{k}].when"), "this can never hold, so the line is never said");
        }
    }
    for r in &m.roles {
        for (k, line) in r.orders.iter().enumerate() {
            if line.when.as_ref().is_some_and(|e| !possible(e, &here, limit)) {
                let path = format!("roles.{}.orders[{k}].when", r.name);
                wrong(Severity::Warning, path, "this can never hold, so the order is never given");
            }
        }
    }
    let can = |e: &Option<Expr>| e.as_ref().is_some_and(|e| possible(e, &here, limit));
    let ends = [&m.win, &m.lose, &m.draw, &m.secured, &m.over];
    if m.timer.is_none() && !ends.iter().any(|e| can(e)) {
        wrong(Severity::Error, "objectives".into(), "the mission cannot end: no condition that ends it can ever hold");
    } else if (m.win.is_some() || m.secured.is_some())
        && !can(&m.win)
        && !can(&m.secured)
        && !m.timer.as_ref().is_some_and(|(_, then)| then == "win")
    {
        wrong(Severity::Error, "objectives.win".into(), "the mission cannot be won: its condition can never hold");
    }
}

/// Texts a mission should have. (A `@key` with no text is reported when the pack loads.)
fn texts(m: &MissionDef, out: &mut Vec<Finding>) {
    for (key, text) in [("name", &m.name), ("briefing", &m.briefing)] {
        if text.trim().is_empty() {
            out.push(about(Severity::Warning, m, key, format!("the mission has no {key}")));
        }
    }
}

/// Craft put inside each other or inside something solid at the start, and places written
/// under the ground.
fn places(rules: &Arc<Ruleset>, shapes: &Arc<Vec<Shape>>, m: &MissionDef, out: &mut Vec<Finding>) {
    let player = match &m.player_class {
        Some(c) => rules.ship_id(c),
        None => rules.playable_ships().first().copied(),
    };
    // The battle as it starts: the same code that flies it places everybody.
    let world = match MissionRun::start(m, rules.clone(), shapes.clone(), player) {
        Ok((world, _)) => world,
        Err(e) => {
            out.push(about(Severity::Error, m, "roles", format!("the battle cannot be set up: {e}")));
            return;
        }
    };
    let ships: Vec<_> = world
        .ships
        .iter()
        // Modules belong to their hub, and a field of mines is meant to be dense.
        .filter(|s| s.alive && s.mount.is_none() && world.rules.ship(s.class).kind != ShipKind::Mine)
        .collect();
    for (k, a) in ships.iter().enumerate() {
        for b in &ships[k + 1..] {
            let (small, big) =
                if shapes[a.class.0 as usize].radius <= shapes[b.class.0 as usize].radius { (a, b) } else { (b, a) };
            let (s, l) = (&shapes[small.class.0 as usize], &shapes[big.class.0 as usize]);
            let apart = small.position.distance(big.position);
            // Scenery is often heaped up on purpose (a wreck and its pieces).
            if small.scenery && big.scenery {
                continue;
            }
            let how = if l.mesh.is_some() {
                inside_shape(small.position, l, big.position, big.rotation).then_some("inside the solid")
            } else {
                // Round shapes: a centre well within both.
                (apart < (s.radius + l.radius) * 0.5).then_some("inside")
            };
            if let Some(how) = how {
                // `object.2` stands for `objects[1]`, `patrol.1` for `roles.patrol`.
                let group = small.name.split('.').next().unwrap_or_default();
                let path = match small.name.strip_prefix("object.").and_then(|n| n.parse::<usize>().ok()) {
                    Some(n) => format!("objects[{}]", n.saturating_sub(1)),
                    None if m.roles.iter().any(|r| r.name == group) => format!("roles.{group}.at"),
                    None => "roles".to_string(),
                };
                let message = format!("{} starts {how} {}", small.name, big.name);
                out.push(about(Severity::Warning, m, &path, message));
            }
        }
    }
    buried(&world, m, out);
}

/// Places written in the mission that lie under the terrain.
fn buried(world: &crate::sim::World, m: &MissionDef, out: &mut Vec<Finding>) {
    let under = |p: glam::Vec3| world.ground_height(p.x, p.z).is_some_and(|h| p.y < h);
    let mut wrong = |path: String| {
        let message = "this place is under the ground".to_string();
        out.push(about(Severity::Warning, m, &path, message));
    };
    if under(m.player_position) {
        wrong("player.position".into());
    }
    for (k, o) in m.objects.iter().enumerate() {
        // An installation is set down on the ground wherever its height is written.
        let fixed = world.rules.ship_id(&o.class).is_some_and(|c| world.rules.ship(c).kind.is_static());
        if !fixed && under(o.position) {
            wrong(format!("objects[{k}].position"));
        }
    }
    for r in &m.roles {
        if r.path.as_ref().is_some_and(|p| p.points.iter().any(|p| under(*p))) {
            wrong(format!("roles.{}.path", r.name));
        }
        for (k, line) in r.orders.iter().enumerate() {
            if line.point.is_some_and(under) {
                wrong(format!("roles.{}.orders[{k}]", r.name));
            }
        }
    }
}

/// `needs:` a missile that the campaign can never give the player.
fn needs(rules: &Ruleset, reach: &Reach, m: &MissionDef, out: &mut Vec<Finding>) {
    let Some((missile, _)) = &m.needs else { return };
    let Some(def) = &rules.strategy else { return };
    let Some(why) = reach.missile_missing(rules, def, missile) else { return };
    // A chapter waits for its mission; anything else is merely never flown.
    let chapter = def.story.events.iter().find(|e| e.arc.is_some() && e.missions().any(|x| x == m.id));
    let (severity, what) = match chapter {
        Some(e) => (Severity::Error, format!("the chapter '{}' blocks the story: ", e.id)),
        None => (Severity::Warning, String::new()),
    };
    let message = format!("{what}needs the missile '{missile}', which {why}");
    out.push(about(severity, m, "needs.missile", message));
}
