//! # What the rival's squadrons are made of, and where they go besides raiding
//!
//! [`aliens`](super::aliens) decides *when* the rival sends ships. This module knows *which*
//! ones (`alien_bases.queue.classes`) and flies those that are not raids:
//!
//! * a base's **queue** holds ships of real classes; the next one's depends on the rival's
//!   technology, the month and what already waits there ([`build_ship`]);
//! * a **flight** takes the classes its kind prefers ([`take`]), and those are the ships its
//!   battle has; whoever lives goes home and joins the queue again ([`after_battle`]);
//! * a **blockade** lies in wait near an outpost and goes after a freighter now and then;
//! * **scouts** fly on from system to system for a few days;
//! * **minor flights** pass near a base of the player's and go home.
//!
//! The numbers are the original's, read in its program (`notes/re/strategy/`). A campaign
//! without these keys keeps its queues as plain numbers, and nothing here runs or rolls a die.

use super::aliens::{AlienBase, Hunt, RaidSize};
use super::{distance, Campaign, Contact};
use crate::content::aliens::{AlienBasesDef, Blockade, Minor, Scouts};
use crate::content::strategy::StrategyDef;

/// What a flight that is not a raid is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// Waiting for freighters near an outpost.
    Blockade,
    /// Looking at one system after another.
    Scout,
    /// Passing near a base.
    Minor,
    /// On the way home.
    Home,
}

impl Job {
    /// The number a save knows it by, and back.
    pub const ALL: [Job; 4] = [Job::Blockade, Job::Scout, Job::Minor, Job::Home];
}

/// One such flight. Its ships are in [`RaidSize::classes`].
#[derive(Debug, Clone, PartialEq)]
pub struct Flight {
    pub contact: u32,
    pub job: Job,
    /// The hour it set out, and that of its next look round (a blockade).
    pub since: f64,
    pub next_look: f64,
    /// Its ships came out of a queue and go back into one.
    pub queued: bool,
}

/// The rival's clock of the minor flights.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MinorClock {
    /// The hour the last one set out.
    pub last: f64,
    pub next_look: f64,
}

/// Whether the rival's bases queue ships of real classes.
fn by_class(a: &AlienBasesDef) -> bool {
    !a.queue_classes.is_empty()
}

/// Gives every queued ship a class: a save from before there were classes, and the ships a
/// base starts with, have only their number.
pub(super) fn name_queues(c: &mut Campaign, a: &AlienBasesDef) {
    if by_class(a) {
        for b in &mut c.aliens.bases {
            b.ships.resize(b.queued as usize, 0);
        }
    }
}

/// Adds a ship to base `b`'s queue: its class by the first of `queue.picks` that applies
/// (`0x57e51e`), else the plainest.
pub(super) fn build_ship(c: &mut Campaign, a: &AlienBasesDef, tech_levels: Option<[f32; 2]>, month: f32, b: usize) {
    c.aliens.bases[b].queued += 1;
    if !by_class(a) {
        return;
    }
    let tech = c.story.alien.tech.max(1);
    // How far the rival has come to its next level: at the last there is nothing left to wait for.
    let progress = match tech_levels {
        Some(t) if tech < 3 => (c.story.alien.research as f32 / t[usize::from(tech) - 1].max(1.0)).clamp(0.0, 1.0),
        _ => 1.0,
    };
    let mut class = 0;
    for p in &a.queue_picks {
        let Some(k) = a.queue_classes.iter().position(|x| *x == p.class) else { continue };
        let ships = &c.aliens.bases[b].ships;
        let share = ships.iter().filter(|x| usize::from(**x) == k).count() as f32 / ships.len().max(1) as f32;
        let fits = p.tech.is_none_or(|t| t == tech) && month > p.after_month && share < p.below;
        // (The die is thrown last, and only for a rule that has one.)
        if fits && (!p.by_progress || c.roll() < progress) {
            class = k as u8;
            break;
        }
    }
    c.aliens.bases[b].ships.push(class);
}

/// Takes up to `n` ships for a flight of `kind` out of base `b`'s queue, the classes that
/// `raids.draw` names first before the others. Returns how many, and their classes (none when
/// the queue is only a number).
pub(super) fn take(c: &mut Campaign, a: &AlienBasesDef, b: usize, kind: &str, n: u32) -> (u32, Vec<String>) {
    let base = &mut c.aliens.bases[b];
    if !by_class(a) {
        let n = n.min(base.queued);
        base.queued -= n;
        return (n, Vec::new());
    }
    let any: Vec<String> = a.queue_classes.clone();
    let order = a.draw.iter().find(|(k, _)| k == kind).map_or(&any, |(_, o)| o);
    let mut out = Vec::new();
    for class in order {
        let Some(k) = a.queue_classes.iter().position(|x| x == class) else { continue };
        while (out.len() as u32) < n {
            let Some(at) = base.ships.iter().position(|x| usize::from(*x) == k) else { break };
            base.ships.remove(at);
            out.push(class.clone());
        }
    }
    base.queued = base.ships.len() as u32;
    (out.len() as u32, out)
}

/// Ships of these classes come back to base `b` (`0x57e31a`): each into a free place of the
/// queue, else into that of a plainer ship, else it is not counted any more.
fn rejoin(a: &AlienBasesDef, base: &mut AlienBase, classes: &[String]) {
    let places = a.growth.as_ref().map_or(a.queue_max, |g| g.max * g.queue_per_hangar) as usize;
    for class in classes {
        let Some(k) = a.queue_classes.iter().position(|x| x == class).map(|k| k as u8) else { continue };
        if base.ships.len() < places {
            base.ships.push(k);
        } else if let Some(x) = base.ships.iter_mut().find(|x| **x < k) {
            *x = k;
        }
    }
    base.queued = base.ships.len() as u32;
}

/// The rival's base nearest `at`.
fn nearest_base(c: &Campaign, at: [f32; 2]) -> Option<usize> {
    let far = |b: &AlienBase| distance(c.systems[b.system].pos, at);
    (0..c.aliens.bases.len()).min_by(|&x, &y| far(&c.aliens.bases[x]).total_cmp(&far(&c.aliens.bases[y])))
}

/// Puts a contact of raid `raid` on the map with the ships it has; returns its id.
pub(super) fn send(c: &mut Campaign, raid: usize, from: [f32; 2], to: [f32; 2], classes: Vec<String>) -> u32 {
    let id = c.next_contact;
    c.next_contact += 1;
    c.contacts.push(Contact {
        id,
        raid,
        pos: from,
        dest: to,
        target_base: None,
        detected: false,
        route: Vec::new(),
        plan: None,
        piece: None,
        leaves_at: None,
    });
    c.aliens.sizes.push(RaidSize { contact: id, ships: classes.len() as u32, escort: None, classes });
    id
}

/// Turns `contact` home: to the rival's nearest base, whose queue its ships join on arrival.
/// Without classes, or without a base, it is simply gone. Returns whether it flies.
pub(super) fn go_home(c: &mut Campaign, contact: u32) -> bool {
    let flight = c.aliens.flights.iter().position(|f| f.contact == contact);
    let queued = flight.is_none_or(|f| c.aliens.flights[f].queued);
    let ships = super::aliens::size_of(c, contact).is_some_and(|s| !s.classes.is_empty());
    let Some(k) = c.contacts.iter().position(|x| x.id == contact) else { return false };
    let home = nearest_base(c, c.contacts[k].pos).filter(|_| ships);
    c.aliens.hunts.retain(|h| h.contact != contact);
    c.aliens.strikes.retain(|s| s.contact != contact);
    c.aliens.flights.retain(|f| f.contact != contact);
    let Some(home) = home else {
        c.contacts.remove(k);
        return false;
    };
    let to = c.systems[c.aliens.bases[home].system].pos;
    let x = &mut c.contacts[k];
    (x.dest, x.target_base) = (to, None);
    x.route.clear();
    let now = c.hours;
    c.aliens.flights.push(Flight { contact, job: Job::Home, since: now, next_look: now, queued });
    true
}

/// What a battle left of `contact`'s ships: those shot down or captured are struck off. When
/// it ended without a winner the others turn home. Returns whether they do.
pub(super) fn after_battle(c: &mut Campaign, contact: u32, result: &str, actions: &[String]) -> bool {
    let Some(size) = c.aliens.sizes.iter_mut().find(|s| s.contact == contact && !s.classes.is_empty()) else {
        return false;
    };
    for a in actions {
        let gone = a.strip_prefix("destroyed(").or(a.strip_prefix("captured("));
        let Some(class) = gone.and_then(|x| x.strip_suffix(')')) else { continue };
        if let Some(k) = size.classes.iter().position(|x| x == class) {
            size.classes.remove(k);
        }
    }
    size.ships = size.classes.len() as u32;
    if size.classes.is_empty() {
        // (A lost battle can still have cost them everyone.)
        c.contacts.retain(|x| x.id != contact);
        return false;
    }
    // (Those of a place under attack stay at their place.)
    let place = c.aliens.assaults.iter().any(|x| x.contact == contact);
    result == "draw" && !place && go_home(c, contact)
}

/// The ships left of raid `contact` join the queue of the base nearest `at` at once.
pub(super) fn disband(c: &mut Campaign, def: &StrategyDef, contact: u32, at: [f32; 2], left: u32) {
    let classes = super::aliens::size_of(c, contact).map(|s| s.classes.clone()).unwrap_or_default();
    let Some(b) = nearest_base(c, at) else { return };
    match def.alien_bases.as_ref().filter(|a| by_class(a)) {
        Some(a) => rejoin(a, &mut c.aliens.bases[b], &classes),
        None => c.aliens.bases[b].queued += left,
    }
}

/// `contact` has reached the point it flew to: scouts pick another system, a minor flight
/// turns home, one that is home joins the queue. Returns whether it was such a flight.
pub(super) fn arrived(c: &mut Campaign, def: &StrategyDef, contact: u32) -> bool {
    let Some(f) = c.aliens.flights.iter().find(|f| f.contact == contact).cloned() else { return false };
    let Some(a) = def.alien_bases.as_ref() else { return false };
    let Some(pos) = c.contacts.iter().find(|x| x.id == contact).map(|x| x.pos) else { return false };
    match f.job {
        // It waits ([`step`] sends it home).
        Job::Blockade => {}
        Job::Minor => {
            go_home(c, contact);
        }
        Job::Scout => {
            let sc = a.scouts.as_ref().filter(|s| c.hours - f.since < s.out_for as f64);
            let next = sc.filter(|s| c.roll() < s.go_on).and_then(|s| scout_target(c, s, pos));
            match (next, c.contacts.iter_mut().find(|x| x.id == contact)) {
                (Some(to), Some(x)) => x.dest = to,
                _ => {
                    go_home(c, contact);
                }
            }
        }
        Job::Home => {
            if f.queued {
                disband(c, def, contact, pos, 0);
            }
            c.contacts.retain(|x| x.id != contact);
            c.aliens.flights.retain(|x| x.contact != contact);
        }
    }
    true
}

/// A random free system without an outpost, as far from `from` as scouts fly.
pub(super) fn scout_target(c: &mut Campaign, sc: &Scouts, from: [f32; 2]) -> Option<[f32; 2]> {
    let far = super::aliens::below(c, sc.range[0], sc.range[1]);
    let pool: Vec<usize> = super::aliens::free_systems(c)
        .into_iter()
        .filter(|&s| !c.outposts.iter().any(|o| o.system == s))
        .filter(|&s| distance(c.systems[s].pos, from) <= far && c.systems[s].pos != from)
        .collect();
    let k = c.pick(pool.len())?;
    Some(c.systems[pool[k]].pos)
}

/// A point `away` from `centre` in a random direction, kept inside `bounds`.
fn beside(c: &mut Campaign, centre: [f32; 2], away: f32, bounds: Option<[f32; 2]>) -> [f32; 2] {
    let angle = c.roll() * std::f32::consts::TAU;
    let keep = |v: f32| bounds.map_or(v, |[lo, hi]| v.clamp(lo, hi.max(lo)));
    [keep(centre[0] + away * angle.cos()), keep(centre[1] + away * angle.sin())]
}

/// Sends a squadron to lie in wait near a random outpost of the player's, if none does yet
/// (`0x5745e6`). `None`: there is no reason to; then the planner looks for another target.
/// `Some(false)`: there was, but no base has the ships.
pub(super) fn blockade(c: &mut Campaign, def: &StrategyDef, a: &AlienBasesDef, month: f32) -> Option<bool> {
    let b = a.blockade.as_ref()?;
    let raid = def.raids.iter().position(|r| r.id == b.raid)?;
    let out = c.aliens.flights.iter().any(|f| f.job == Job::Blockade);
    if out || month <= b.after_month {
        return None;
    }
    let standing: Vec<usize> = c.outposts.iter().filter(|o| o.stands(c.hours)).map(|o| o.system).collect();
    let k = c.pick(standing.len())?;
    let outpost = c.systems[standing[k]].pos;
    let sensors = def.outposts.as_ref().map_or(0.0, |r| r.sensors);
    let away = sensors + super::aliens::below(c, b.offset[0], b.offset[1]);
    let to = beside(c, outpost, away, b.bounds);
    let Some(id) = dispatch(c, a, raid, "blockade", month, to) else { return Some(false) };
    let now = c.hours;
    let flight = Flight { contact: id, job: Job::Blockade, since: now, next_look: now + b.every as f64, queued: true };
    c.aliens.flights.push(flight);
    Some(true)
}

/// Ships for a flight of `kind` to `to`, from the nearest base with enough of them, sized and
/// escorted as the planner's raids are. `None`: no base has them.
pub(super) fn dispatch(
    c: &mut Campaign,
    a: &AlienBasesDef,
    raid: usize,
    kind: &str,
    month: f32,
    to: [f32; 2],
) -> Option<u32> {
    let k = super::aliens::ready_base(c, a, to)?;
    let (ships, mut classes) = super::aliens::sized(c, a, k, kind, month);
    // (The queue may hold none of the classes that fly to such a target.)
    if ships == 0 {
        return None;
    }
    // (A blockade goes to an outpost, and takes an outpost raid's escort.)
    let escort = super::aliens::roll_escort(c, a, if kind == "blockade" { "outpost" } else { kind }, month);
    let from = c.systems[c.aliens.bases[k].system].pos;
    // With classes the escort is one of the squadron like the others.
    let alone = if classes.is_empty() {
        escort
    } else {
        classes.extend(escort);
        None
    };
    let n = if classes.is_empty() { ships } else { classes.len() as u32 };
    let id = send(c, raid, from, to, classes);
    if let Some(s) = c.aliens.sizes.last_mut() {
        (s.ships, s.escort) = (n, alone);
    }
    Some(id)
}

/// The flights' own time: blockades look for freighters and go home; minor flights set out.
pub(super) fn step(c: &mut Campaign, def: &StrategyDef, a: &AlienBasesDef) {
    // Flights that are over, or that turned on a base (`react_on_detect`), are raids now.
    let still: Vec<u32> = c.contacts.iter().filter(|x| x.target_base.is_none()).map(|x| x.id).collect();
    c.aliens.flights.retain(|f| still.contains(&f.contact));
    if let Some(b) = &a.blockade {
        watch(c, def, a, b);
    }
    if let Some(m) = &a.minor {
        minor(c, def, m);
    }
}

/// Blockades on station: after `stays` they go home; every `every` hours they may go after the
/// first freighter within reach (`0x577cd7`).
fn watch(c: &mut Campaign, def: &StrategyDef, a: &AlienBasesDef, b: &Blockade) {
    let now = c.hours;
    let waiting: Vec<Flight> = c.aliens.flights.iter().filter(|f| f.job == Job::Blockade).cloned().collect();
    for f in waiting {
        let Some(at) = c.contacts.iter().find(|x| x.id == f.contact).map(|x| (x.pos, x.dest)) else { continue };
        if distance(at.0, at.1) > 1.0 || c.fighting(f.contact) {
            continue;
        }
        if now - f.since >= b.stays as f64 {
            go_home(c, f.contact);
            continue;
        }
        if now < f.next_look {
            continue;
        }
        if let Some(x) = c.aliens.flights.iter_mut().find(|x| x.contact == f.contact) {
            x.next_look = now + b.every as f64;
        }
        if c.roll() >= b.chance[0] + b.chance[1] * c.difficulty as f32 {
            continue;
        }
        let prey = c.freighters_in_flight(def).into_iter().find(|p| {
            let hunted = c.aliens.hunts.iter().any(|h| Some(h.outpost) == p.outpost && h.arrive == p.arrive);
            p.outpost.is_some() && !hunted && distance(p.pos, at.0) <= b.reach
        });
        let raid = a.freighter_raid.as_deref().and_then(|id| def.raids.iter().position(|r| r.id == id));
        if let (Some(p), Some(raid)) = (prey, raid) {
            let hunt = Hunt {
                contact: f.contact,
                outpost: p.outpost.unwrap_or(0),
                base: p.base,
                arrive: p.arrive,
                met: false,
            };
            c.aliens.flights.retain(|x| x.contact != f.contact);
            c.aliens.hunts.push(hunt);
            if let Some(x) = c.contacts.iter_mut().find(|x| x.id == f.contact) {
                (x.raid, x.dest) = (raid, p.pos);
            }
        }
    }
}

/// Perhaps sends a minor flight (`0x57fbd3`, `0x57f0b5`).
fn minor(c: &mut Campaign, def: &StrategyDef, m: &Minor) {
    let now = c.hours;
    if now < c.aliens.minor.next_look || now - c.aliens.minor.last <= m.gap as f64 {
        return;
    }
    c.aliens.minor.next_look = now + m.look as f64;
    // Those that turned home still count until they are there.
    let raid = def.raids.iter().position(|r| r.id == m.raid);
    let out = c.contacts.iter().filter(|x| Some(x.raid) == raid).count() as u32;
    let Some(raid) = raid.filter(|_| c.roll() < m.chance && out < m.most) else { return };
    let Some(b) = c.pick(c.bases.len()) else { return };
    c.aliens.minor.last = now;
    let [least, end] = m.ships.get(c.difficulty).or(m.ships.last()).copied().unwrap_or([1.0, 7.0]);
    let mut classes = vec![m.class.clone(); super::aliens::below(c, least, end).max(1.0) as usize];
    if let Some(freighter) = &m.freighter {
        if c.roll() < m.freighter_chance {
            // It takes one ship's place, but never goes alone.
            if classes.len() > 1 {
                classes.pop();
            }
            classes.insert(0, freighter.clone());
        }
    }
    let away = c.sensor_range(def, b) + super::aliens::below(c, m.offset[0], m.offset[1]);
    let to = beside(c, c.base_pos(b), away, m.bounds);
    let Some(home) = nearest_base(c, to) else { return };
    let from = c.systems[c.aliens.bases[home].system].pos;
    let id = send(c, raid, from, to, classes);
    c.aliens.flights.push(Flight { contact: id, job: Job::Minor, since: now, next_look: now, queued: false });
}

/// The bodies a won battle yields: each destroyed craft's pilot by `bodies`, for the caller to
/// roll for like any salvage; a captured craft's goes into `found` at once. The rivals' pilots
/// change with the months.
pub(super) fn bodies(
    c: &mut Campaign,
    def: &StrategyDef,
    actions: &[String],
    found: &mut Vec<usize>,
) -> Vec<(String, String)> {
    let Some(a) = def.alien_bases.as_ref().filter(|a| !a.bodies.is_empty()) else { return Vec::new() };
    let month = c.month_index(def, c.hours) as f32;
    let mut out = Vec::new();
    for action in actions {
        let captured = action.strip_prefix("captured(");
        let Some(class) = captured.or(action.strip_prefix("destroyed(")).and_then(|x| x.strip_suffix(')')) else {
            continue;
        };
        let fits = |r: &&crate::content::aliens::Body| r.classes.iter().any(|x| x == class) && month < r.before_month;
        let Some(r) = a.bodies.iter().find(fits) else { continue };
        let chance = r.chance + r.per_month * month;
        let body = if chance >= 1.0 || c.roll() < chance { Some(&r.item) } else { r.other.as_ref() };
        let Some(body) = body else { continue };
        match captured {
            Some(_) => found.extend(def.items.iter().position(|i| i.id == *body)),
            None => out.push((body.clone(), a.body_goodies.clone())),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::aliens::{self, size_of, tests::rival};
    use super::*;
    use crate::campaign::save;

    /// A rival whose bases build two classes, with whatever else `extra` adds to its section.
    fn squadrons(queue: &str, raids: &str, rest: &str) -> (StrategyDef, Campaign) {
        let (d, mut c) = rival("");
        let text = format!(
            "alien_bases:\n  start: {{bases: 2, outposts: 2}}\n  base_distance: 3000\n  queue: {{every: 6h, max: 6, all: yes, classes: [plain, better, best]{queue}}}\n  raids: {{min_queued: 1{raids}}}\n{rest}"
        );
        let doc = crate::formats::yaml::parse(&text).unwrap();
        let mut d = d;
        let section = crate::content::schema::Get(&doc).node("alien_bases").unwrap();
        d.alien_bases = AlienBasesDef::parse(Some(crate::content::schema::Get(section)));
        aliens::step(&mut c, &d, &mut Vec::new());
        (d, c)
    }

    fn classes(c: &Campaign, id: u32) -> Vec<String> {
        size_of(c, id).map(|s| s.classes.clone()).unwrap_or_default()
    }

    #[test]
    fn a_base_builds_the_class_its_rules_pick() {
        let (d, mut c) =
            squadrons(", picks: [{class: best, tech: 2}, {class: better, after_month: 2, below: 50%}]", "", "");
        let a = d.alien_bases.as_ref().unwrap();
        c.aliens.bases[0].ships.clear();
        c.aliens.bases[0].queued = 0;
        build_ship(&mut c, a, None, 1.0, 0);
        build_ship(&mut c, a, None, 3.0, 0);
        build_ship(&mut c, a, None, 3.0, 0);
        assert_eq!(c.aliens.bases[0].ships, [0, 1, 0], "better ones up to half of the queue");
        c.story.alien.tech = 2;
        build_ship(&mut c, a, None, 1.0, 0);
        assert_eq!((c.aliens.bases[0].ships.last(), c.aliens.bases[0].queued), (Some(&2), 4));
    }

    #[test]
    fn a_flight_takes_its_classes_and_the_survivors_come_home() {
        let (d, mut c) = squadrons("", ", draw: {base: [best, better]}", "");
        let a = d.alien_bases.as_ref().unwrap();
        (c.aliens.bases[0].ships, c.aliens.bases[0].queued) = (vec![0, 1, 2, 0], 4);
        let (n, fleet) = take(&mut c, a, 0, "base", 3);
        assert_eq!((n, fleet.as_slice()), (2, ["best".to_string(), "better".to_string()].as_slice()));
        assert_eq!((c.aliens.bases[0].ships.as_slice(), c.aliens.bases[0].queued), ([0, 0].as_slice(), 2));
        // A battle without a winner: one is lost, the other flies home and queues again.
        let from = c.systems[c.aliens.bases[0].system].pos;
        let id = send(&mut c, 0, from, [0.0, 0.0], fleet);
        c.contacts[0].pos = [from[0] + 50.0, from[1]];
        c.battle_result(&d, id, "draw", &["destroyed(best)".to_string()], 1);
        assert_eq!(classes(&c, id), ["better"]);
        assert_eq!(c.aliens.flights.first().map(|f| f.job), Some(Job::Home));
        c.contacts[0].pos = from;
        assert!(arrived(&mut c, &d, id));
        assert!(c.contacts.is_empty() && c.aliens.flights.is_empty());
        assert_eq!(c.aliens.bases[0].ships, [0, 0, 1]);
        // A won battle leaves nobody.
        let id = send(&mut c, 0, from, [0.0, 0.0], vec!["plain".into()]);
        c.battle_result(&d, id, "win", &["destroyed(plain)".to_string()], 1);
        assert!(c.contacts.is_empty());
    }

    #[test]
    fn a_full_queue_changes_plain_ships_for_better_ones() {
        let (d, mut c) = squadrons("", "", "");
        let a = d.alien_bases.as_ref().unwrap();
        c.aliens.bases[0].ships = vec![0, 1, 0, 0, 1, 0];
        rejoin(a, &mut c.aliens.bases[0], &["best".into(), "plain".into()]);
        assert_eq!(c.aliens.bases[0].ships, [2, 1, 0, 0, 1, 0]);
    }

    #[test]
    fn a_blockade_waits_near_an_outpost_and_goes_home() {
        let (mut d, mut c) =
            squadrons("", ", blockade: {raid: raid, after_month: 0, stays: 3d, chance: 0%, offset: [100, 200]}", "");
        let a = d.alien_bases.clone().unwrap();
        assert_eq!(blockade(&mut c, &d, &a, 1.0), None, "there is no outpost to blockade");
        c.outposts
            .push(crate::campaign::outposts::Outpost { system: 3, ..c.outposts.first().cloned().unwrap_or_default() });
        assert_eq!(blockade(&mut c, &d, &a, 0.0), None, "and none in the first month");
        c.aliens.bases.iter_mut().for_each(|b| (b.ships, b.queued) = (vec![0; 6], 6));
        assert_eq!(blockade(&mut c, &d, &a, 1.0), Some(true));
        assert_eq!(blockade(&mut c, &d, &a, 1.0), None, "one at a time");
        let (to, outpost) = (c.contacts[0].dest, c.systems[3].pos);
        let away = distance(to, outpost);
        assert!((99.0..201.0).contains(&away), "{away}");
        // It stays there quietly, and flies home after three days.
        d.alien_bases = Some(a.clone());
        c.contacts[0].pos = to;
        let id = c.contacts[0].id;
        assert!(arrived(&mut c, &d, id));
        c.hours += 50.0;
        step(&mut c, &d, &a);
        assert_eq!((c.contacts[0].dest, c.aliens.flights[0].job), (to, Job::Blockade));
        c.hours += 30.0;
        step(&mut c, &d, &a);
        assert_eq!(c.aliens.flights[0].job, Job::Home);
        // All of it is in a save.
        let packs = [save::PackRef { id: "t".into(), version: "1".into() }];
        let back = save::read(&save::write(&c, &d, "t", &packs), &d, &packs).unwrap();
        assert_eq!(back.aliens, c.aliens);
        // One from before there were classes loads too, and its queue gets plain ships.
        let mut old = c.clone();
        (old.aliens.flights, old.aliens.sizes) = (Vec::new(), Vec::new());
        old.aliens.bases.iter_mut().for_each(|b| b.ships.clear());
        // (An unknown key is passed over, so a renamed one is as good as missing.)
        let mut text = save::write(&old, &d, "t", &packs);
        for key in ["queues:", "flights:", "minor:", "orders:"] {
            text = text.replace(key, &format!("x_{key}"));
        }
        let mut back = save::read(&text, &d, &packs).unwrap();
        name_queues(&mut back, &a);
        assert!(back.aliens.bases.iter().all(|b| b.ships.len() == b.queued as usize && b.queued > 0));
    }

    #[test]
    fn scouts_go_from_system_to_system_and_then_home() {
        let (d, mut c) =
            squadrons("", "", "  scouts: {every: 5d, raid: raid, range: [90000, 90001], go_on: 100%, out_for: 7d}\n");
        let from = c.systems[c.aliens.bases[0].system].pos;
        let id = send(&mut c, 0, from, from, vec!["plain".into()]);
        let now = c.hours;
        c.aliens.flights.push(Flight { contact: id, job: Job::Scout, since: now, next_look: now, queued: true });
        assert!(arrived(&mut c, &d, id));
        assert!(c.contacts[0].dest != from && c.aliens.flights[0].job == Job::Scout);
        c.contacts[0].pos = c.contacts[0].dest;
        c.hours += 169.0;
        assert!(arrived(&mut c, &d, id));
        assert_eq!(c.aliens.flights[0].job, Job::Home);
    }

    #[test]
    fn minor_flights_pass_and_are_not_counted_among_the_queued() {
        let (d, mut c) = squadrons(
            "",
            "",
            "  minor: {raid: raid, gap: 10h, chance: 100%, most: 1, ships: [[2, 3]], class: plain, offset: [100, 200]}\n",
        );
        let a = d.alien_bases.clone().unwrap();
        step(&mut c, &d, &a);
        assert!(c.contacts.is_empty(), "too soon");
        c.hours += 11.0;
        step(&mut c, &d, &a);
        assert_eq!(c.contacts.len(), 1);
        let id = c.contacts[0].id;
        assert_eq!(classes(&c, id), ["plain", "plain"]);
        c.hours += 11.0;
        step(&mut c, &d, &a);
        assert_eq!(c.contacts.len(), 1, "one at once");
        // At its point it turns home, and there it is gone without a place in the queue.
        c.contacts[0].pos = c.contacts[0].dest;
        assert!(arrived(&mut c, &d, id) && c.aliens.flights[0].job == Job::Home);
        let queued: Vec<u32> = c.aliens.bases.iter().map(|b| b.queued).collect();
        assert!(arrived(&mut c, &d, id) && c.contacts.is_empty());
        assert_eq!(c.aliens.bases.iter().map(|b| b.queued).collect::<Vec<_>>(), queued);
    }

    #[test]
    fn a_wreck_may_yield_its_pilot_and_a_captured_craft_does() {
        let (mut d, mut c) = squadrons(
            "",
            "",
            "  bodies: {goodies: always, rules: [{classes: [plain], before_month: 2, item: laser}, {classes: [plain, best], item: laser, chance: 0%, else: OTHER}]}\n",
        );
        // (The second item of the sample, whatever it is.)
        d.alien_bases.as_mut().unwrap().bodies[1].other = Some(d.items[1].id.clone());
        let act = |s: &str| vec![s.to_string()];
        let mut found = Vec::new();
        let roll = bodies(&mut c, &d, &act("destroyed(plain)"), &mut found);
        assert_eq!(roll, [("laser".to_string(), "always".to_string())]);
        assert!(bodies(&mut c, &d, &act("captured(best)"), &mut found).is_empty());
        assert_eq!(found, [1]);
        assert!(bodies(&mut c, &d, &act("destroyed(better)"), &mut found).is_empty(), "nobody was in it");
    }

    #[test]
    fn a_plans_piece_is_ordered_paid_for_and_flown_by_its_convoy() {
        let (d, mut c) = rival(
            "plans:\n  engine: {owner: enemy, rebuild: yes, container: hauler, order: {every: 1d, price: 500}, convoy: {ships: 3, escort: rocket}, stages: [{name: Core, count: 2, tech: 2}], every: 1d, raid: raid, work: 1200}\n",
        );
        c.advance(&d, 60.0);
        let shipped = |c: &Campaign| c.contacts.iter().find(|k| k.plan == Some(0)).map(|k| k.id);
        assert_eq!(shipped(&c), None, "neither the technology nor the money");
        (c.story.alien.tech, c.story.alien.doomsday) = (2, 700.0);
        c.advance(&d, 24.0 * 5.0);
        let id = shipped(&c).expect("ordered, made and sent");
        assert_eq!(classes(&c, id), ["hauler", "rocket", "rocket"]);
        assert_eq!(c.story.alien.doomsday, 200.0, "paid once");
    }
}
