//! # The science stations in play
//!
//! The runtime of [`crate::content::science`]. The body behind the stations is an ordinary
//! corporation as far as the map is concerned: its stations are facilities with a
//! [`Site`](super::corporations::Site), its ships are [`Convoy`]s with an [`Errand`]. So sieges,
//! damage, battles, saving and drawing need nothing special. What is its own is here:
//!
//! 1. The **research ship** flies from one station to a system, works there, and goes on to
//!    another station. There is one at a time; lost, it is built again out of deliveries.
//! 2. **Freight** comes from the mines and factories of the corporations, and goes from station
//!    to station: something is always on its way.
//! 3. **Attacks** on both ([`Campaign::overrun`] when nobody comes to help).
//! 4. A station boarded too often **changes sides**: it becomes a target on the map.
//! 5. The player sees a station only once its system has been probed or surveyed, or once it
//!    calls for help.
//!
//! State: [`Science`] inside [`super::logistics::Logistics`], and three fields of each `Site`.

use super::logistics::{Convoy, Dest};
use super::threats::Prey;
use super::{distance, Campaign, Event};
use crate::content::logistics::{LogisticsDef, Role};
use crate::content::science::ScienceDef;
use crate::content::strategy::StrategyDef;

/// The flag by which a battle says that the attackers got aboard the station.
const BOARDED: &str = "station_boarded";

/// What a ship of the science stations is about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Errand {
    /// Raw material from a mine, parts from a factory, or goods between two stations.
    Ore,
    Parts,
    Between,
    /// The research ship, bound for the system `goal`; at work there until `until`, once it has
    /// arrived. `Convoy::vessels` are the freighters that fly along.
    Voyage {
        goal: usize,
        until: Option<f64>,
    },
}

/// Its affairs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Science {
    /// It has been set up in this campaign.
    pub begun: bool,
    pub next_voyage: f64,
    pub next_freight: f64,
    pub next_attack: f64,
    /// Rockets it has, and when the next is finished.
    pub rockets: u32,
    pub rocket_at: f64,
    /// Its research ship is lost, and so much has been delivered for a new one.
    pub ship_lost: bool,
    pub parts: [u32; 2],
    /// Loads sent so far (what the next one is follows from it).
    pub loads: u32,
    /// The system of the station the player last fought for.
    pub fought: Option<usize>,
}

fn rules(def: &StrategyDef) -> Option<(&LogisticsDef, &ScienceDef)> {
    let l = def.logistics.as_ref()?;
    Some((l, l.science.as_ref()?))
}

impl Campaign {
    /// Whether facility `f` is one of the science stations.
    pub fn is_science(&self, def: &StrategyDef, f: usize) -> bool {
        rules(def).is_some_and(|(_, r)| self.owner_of(f) == Some(r.corporation))
    }

    /// Whether the player knows of facility `f`. (Only science stations are ever hidden.)
    pub fn facility_known(&self, def: &StrategyDef, f: usize) -> bool {
        !self.is_science(def, f) || self.logistics.facilities[f].site.as_ref().is_some_and(|s| s.known)
    }

    /// Whether convoy `v` is the research ship and what flies with it.
    pub fn is_voyage(&self, v: usize) -> bool {
        matches!(self.logistics.convoys.get(v).and_then(|x| x.errand), Some(Errand::Voyage { .. }))
    }

    /// Whether facility `f` is a science station in enemy hands.
    pub fn has_turned(&self, f: usize) -> bool {
        self.logistics.facilities.get(f).and_then(|x| x.site.as_ref()).is_some_and(|s| s.turned.is_some())
    }

    /// `wreck(system)`: the science station there is destroyed, and rebuilding begins.
    pub(super) fn wreck_sites(&mut self, def: &StrategyDef, system: &str) {
        for f in 0..self.logistics.facilities.len() {
            if self.is_science(def, f) && self.systems[self.logistics.facilities[f].system].id == system {
                self.ruin_station(def, f);
            }
        }
    }

    /// Station `f` is destroyed. Its place on the map stays: it is a building site now.
    pub(super) fn ruin_station(&mut self, def: &StrategyDef, f: usize) {
        let Some((_, r)) = rules(def) else { return };
        let ready_at = self.hours + r.rebuild as f64;
        let x = &mut self.logistics.facilities[f];
        (x.ready_at, x.condition, x.raider) = (ready_at, 1.0, None);
        let contact = x.site.as_mut().and_then(|s| {
            s.boarded = 0;
            s.turned.take()
        });
        self.contacts.retain(|c| Some(c.id) != contact);
        let at = self.systems[self.logistics.facilities[f].system].name.clone();
        self.log(format!("The science station at {at} was destroyed. Rebuilding has begun"));
    }

    /// Raiders have had station `f` to themselves for long enough. Returns what to tell the player.
    pub(super) fn overrun(&mut self, def: &StrategyDef, f: usize, id: u32) -> Option<String> {
        let (_, r) = rules(def)?;
        let at = self.systems[self.logistics.facilities[f].system].name.clone();
        if self.roll() < r.falls {
            self.ruin_station(def, f);
            return Some(format!("Lost: the science station at {at}, destroyed. The scientists will rebuild it"));
        }
        let raid = self.contacts.iter().find(|c| c.id == id).map(|c| def.raids[c.raid].id.clone());
        let boards = r.raids.iter().any(|x| x.boards && Some(&x.raid) == raid.as_ref());
        // Shot up, but standing.
        let least = def.logistics.as_ref().and_then(|l| l.response.as_ref()).map_or(0.5, |r| r.disabled);
        let x = &mut self.logistics.facilities[f];
        (x.condition, x.raider) = (least * 0.6, None);
        if boards {
            self.board_station(def, f);
            return Some(format!("The raiders have left the science station at {at}, and people are missing"));
        }
        Some(format!("The raiders have left the science station at {at} badly damaged"))
    }

    /// Attackers have been aboard station `f` and got away; once too often, and it is theirs.
    fn board_station(&mut self, def: &StrategyDef, f: usize) {
        let Some((_, r)) = rules(def) else { return };
        let system = self.logistics.facilities[f].system;
        let pos = self.systems[system].pos;
        let Some(site) = self.logistics.facilities[f].site.as_mut() else { return };
        site.boarded += 1;
        if site.boarded < r.boardings || site.turned.is_some() {
            return;
        }
        let Some(raid) = def.raids.iter().position(|x| x.id == r.turned) else { return };
        // Beside its star, so that both can be picked.
        let at = [pos[0] + 45.0, pos[1] - 45.0];
        let id = self.put_contact(def, raid, at, at, None, Some(self.hours + 1.0e6));
        if let Some(site) = self.logistics.facilities[f].site.as_mut() {
            site.turned = Some(id);
        }
        let text = format!(
            "The science station at {} answers nobody any more, and has turned its guns on us",
            self.systems[system].name
        );
        self.log(text.clone());
        self.notices.push(text);
    }

    /// The player has fought the contact `id`. If it was a station in enemy hands it is free, or, if
    /// it is no longer `standing`, a building site.
    pub(super) fn freed_station(&mut self, def: &StrategyDef, id: u32, standing: bool) {
        let mine = |s: &super::corporations::Site| s.turned == Some(id);
        let Some(f) = self.logistics.facilities.iter().position(|x| x.site.as_ref().is_some_and(mine)) else { return };
        if !standing {
            return self.ruin_station(def, f);
        }
        let least = def.logistics.as_ref().and_then(|l| l.response.as_ref()).map_or(0.5, |r| r.disabled);
        let x = &mut self.logistics.facilities[f];
        x.condition = least;
        if let Some(s) = &mut x.site {
            (s.boarded, s.turned) = (0, None);
        }
        let text = format!("The science station at {} is free again", self.systems[x.system].name);
        self.log(text.clone());
        self.notices.push(text);
    }

    /// The battle at which the ships and stations of the scientists were defended has begun with
    /// the raiders `id`: remembered, for its result comes as a flag.
    pub(super) fn fought_for_science(&mut self, def: &StrategyDef, prey: Prey) {
        if let Prey::Facility(f) = prey {
            if self.is_science(def, f) {
                self.logistics.science.fought = Some(self.logistics.facilities[f].system);
            }
        }
    }

    /// The research ship's convoy `v` is lost.
    pub(super) fn voyage_lost(&mut self, v: &Convoy) {
        if let Some(Errand::Voyage { .. }) = v.errand {
            let s = &mut self.logistics.science;
            (s.ship_lost, s.parts) = (true, [0, 0]);
            if v.escorted {
                s.rockets = 0;
            }
        }
    }

    /// One slice of an attack on the research ship: its rockets may drive the raiders off.
    pub(super) fn escorts_win(&mut self, def: &StrategyDef, v: usize, dt: f32) -> bool {
        let Some((_, r)) = rules(def) else { return false };
        let voyage = self.is_voyage(v);
        let rockets = self.logistics.science.rockets as f32;
        voyage && self.logistics.convoys[v].escorted && self.roll() < r.repel * rockets * dt
    }
}

/// One slice of its time (from [`super::logistics::step`]).
pub(super) fn step(c: &mut Campaign, def: &StrategyDef, events: &mut Vec<Event>) {
    let Some((l, r)) = rules(def) else { return };
    let now = c.hours;
    if !c.logistics.science.begun {
        let first = |every: f32, part: f32| now + (every * part) as f64;
        c.logistics.science = Science {
            begun: true,
            next_voyage: first(r.voyage_every, 0.3),
            next_freight: first(r.freight_every, 0.2),
            next_attack: first(r.attack_every, 1.0),
            rocket_at: first(r.escort_time, 1.0),
            ..Default::default()
        };
    }
    find_stations(c, def);
    settle_battle(c, def);
    build(c, r, now);
    let stations: Vec<usize> = (0..c.logistics.facilities.len())
        .filter(|&f| c.is_science(def, f) && c.facility_works(l, f) && !c.has_turned(f))
        .collect();
    if now >= c.logistics.science.next_voyage {
        c.logistics.science.next_voyage = now + (r.voyage_every * (0.7 + 0.6 * c.roll())) as f64;
        set_out(c, def, r, &stations);
    }
    if now >= c.logistics.science.next_freight {
        // (Everything it can get goes into the new ship.)
        let every = r.freight_every * (0.7 + 0.6 * c.roll());
        c.logistics.science.next_freight = now + every as f64;
        send_freight(c, def, l, r, &stations);
    }
    if now >= c.logistics.science.next_attack {
        c.logistics.science.next_attack = now + (r.attack_every * (0.7 + 0.6 * c.roll())) as f64;
        if c.roll() < r.attack_chance && !c.bases.is_empty() {
            attack(c, def, r, &stations, events);
        }
    }
}

/// Puts on the map the stations of every system that has been looked at.
fn find_stations(c: &mut Campaign, def: &StrategyDef) {
    for f in 0..c.logistics.facilities.len() {
        if !c.is_science(def, f) || c.facility_known(def, f) {
            continue;
        }
        let s = c.logistics.facilities[f].system;
        let pos = c.systems[s].pos;
        let probed = c.probes.list.iter().any(|p| distance(p.pos, pos) < 1.0 || p.corner.is_some() && p.dest == pos);
        let seen = c.logistics.surveyed.get(s) == Some(&true) || probed || c.bases.iter().any(|b| b.system == s);
        let calls = c.logistics.facilities[f].raider.is_some();
        if seen || calls {
            if let Some(site) = &mut c.logistics.facilities[f].site {
                site.known = true;
            }
            if seen {
                c.log(format!("There is a science station at {}", c.systems[s].name));
            }
        }
    }
}

/// A battle over a station is over, and the attackers got away with somebody.
fn settle_battle(c: &mut Campaign, def: &StrategyDef) {
    let Some(s) = c.logistics.science.fought.take() else { return };
    if !c.flags.iter().any(|x| x == BOARDED) {
        return;
    }
    c.flags.retain(|x| x != BOARDED);
    let at = |f: &usize| c.is_science(def, *f) && c.logistics.facilities[*f].system == s;
    if let Some(f) = (0..c.logistics.facilities.len()).find(at) {
        c.board_station(def, f);
    }
}

/// Rockets, and a new research ship once enough has been delivered.
fn build(c: &mut Campaign, r: &ScienceDef, now: f64) {
    let s = &mut c.logistics.science;
    if s.rockets >= r.escorts {
        s.rocket_at = now + r.escort_time as f64;
    } else if now >= s.rocket_at {
        s.rockets += 1;
        s.rocket_at = now + r.escort_time as f64;
    }
    if s.ship_lost && s.parts[0] >= r.ship_parts[0] && s.parts[1] >= r.ship_parts[1] {
        (s.ship_lost, s.parts) = (false, [0, 0]);
        c.log("The scientists have built a new research ship".to_string());
    }
}

/// One of `list`, by the dice.
fn pick(c: &mut Campaign, list: &[usize]) -> Option<usize> {
    let k = (c.roll() * list.len() as f32) as usize;
    list.get(k.min(list.len().saturating_sub(1))).copied()
}

/// The way from system `a` over `b`, for a ship that keeps to the lanes; empty: there is none.
fn way(c: &Campaign, def: &StrategyDef, a: usize, b: usize) -> Vec<[f32; 2]> {
    if a == b {
        return Vec::new();
    }
    c.lane_route(def, a, b)
}

/// A convoy of its own.
fn ship(r: &ScienceDef, pos: [f32; 2], route: Vec<[f32; 2]>, to: usize, errand: Errand) -> Convoy {
    Convoy {
        cargo: Vec::new(),
        to: Dest::Facility(to),
        pos,
        route,
        vessels: 0,
        ambush_in: None,
        held: false,
        escorted: false,
        condition: 1.0,
        raider: None,
        owner: Some(r.corporation),
        errand: Some(errand),
        carrier: None,
        waits: None,
    }
}

/// The research ship leaves for a system it has picked, if it is at home.
fn set_out(c: &mut Campaign, def: &StrategyDef, r: &ScienceDef, stations: &[usize]) {
    let out = c.logistics.convoys.iter().any(|v| matches!(v.errand, Some(Errand::Voyage { .. })));
    if out || c.logistics.science.ship_lost || stations.len() < 2 {
        return;
    }
    let Some(from) = pick(c, stations) else { return };
    let others: Vec<usize> = stations.iter().copied().filter(|&f| f != from).collect();
    let Some(to) = pick(c, &others) else { return };
    let (a, b) = (c.logistics.facilities[from].system, c.logistics.facilities[to].system);
    let goals: Vec<usize> = (0..c.systems.len())
        .filter(|&s| s != a && s != b && !c.systems[s].hidden && !c.bases.iter().any(|x| x.system == s))
        .filter(|&s| !way(c, def, a, s).is_empty() && !way(c, def, s, b).is_empty())
        .collect();
    let Some(goal) = pick(c, &goals) else { return };
    let mut route = way(c, def, a, goal);
    route.extend(way(c, def, goal, b));
    let mut v = ship(r, c.systems[a].pos, route, to, Errand::Voyage { goal, until: None });
    let [least, most] = r.freighters;
    v.vessels = least + ((c.roll() * (most - least + 1) as f32) as u32).min(most - least);
    v.escorted = c.logistics.science.rockets > 0;
    c.logistics.convoys.push(v);
}

/// The next load: ore, parts, or something from one station to another, in turn. While a new
/// research ship is wanted, only the first two.
fn send_freight(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, r: &ScienceDef, stations: &[usize]) {
    let kinds = if c.logistics.science.ship_lost { 2 } else { 3 };
    let turn = c.logistics.science.loads % kinds;
    c.logistics.science.loads += 1;
    let Some(to) = pick(c, stations) else { return };
    let (errand, role) = match turn {
        0 => (Errand::Ore, Some(Role::Mining)),
        1 => (Errand::Parts, Some(Role::Manufacturing)),
        _ => (Errand::Between, None),
    };
    // From the companies that still trade; when there are none, from Earth.
    let from: Vec<usize> = match role {
        Some(role) => (0..c.logistics.facilities.len())
            .filter(|&f| l.facility_types[c.logistics.facilities[f].ftype].role == role)
            .filter(|&f| c.owner_of(f).is_some_and(|k| k != r.corporation && !c.logistics.firms.list[k].defected))
            .filter(|&f| c.facility_works(l, f) && (role != Role::Mining || c.digs(l, f, &r.goods)))
            .collect(),
        None => stations.iter().copied().filter(|&f| f != to).collect(),
    };
    let start = match pick(c, &from) {
        Some(f) => {
            // A factory sends what it has most of.
            if let (Some(Role::Manufacturing), Some(site)) = (role, &mut c.logistics.facilities[f].site) {
                if let Some(best) = site.stock.iter_mut().filter(|(_, n)| *n > 1).max_by_key(|(_, n)| *n) {
                    best.1 -= 1;
                }
            }
            c.logistics.facilities[f].system
        }
        None => match c.gate(def) {
            Some(gate) => gate,
            None => return,
        },
    };
    let end = c.logistics.facilities[to].system;
    let route = way(c, def, start, end);
    if route.is_empty() {
        return;
    }
    let mut v = ship(r, c.systems[start].pos, route, to, errand);
    v.vessels = l.vessels;
    if errand == Errand::Ore {
        v.cargo.push((r.goods.clone(), 10.0));
    }
    c.logistics.convoys.push(v);
}

/// Somebody comes for a station, or for the research ship.
fn attack(c: &mut Campaign, def: &StrategyDef, r: &ScienceDef, stations: &[usize], events: &mut Vec<Event>) {
    let busy = |x: &Convoy| x.raider.is_some() || x.route.is_empty();
    let voyage = (0..c.logistics.convoys.len()).find(|&v| {
        matches!(c.logistics.convoys[v].errand, Some(Errand::Voyage { .. })) && !busy(&c.logistics.convoys[v])
    });
    let voyage = voyage.filter(|_| c.roll() < r.on_ships);
    let open: Vec<(usize, f32)> = (r.raids.iter())
        .filter(|x| x.ships == voyage.is_some())
        .filter_map(|x| Some((def.raids.iter().position(|d| d.id == x.raid)?, x.weight)))
        .filter(|(d, _)| c.raids_allowed(def, &def.raids[*d].faction) && c.holds(def, def.raids[*d].requires.as_ref()))
        .collect();
    let all: f32 = open.iter().map(|(_, w)| w).sum();
    let mut at = c.roll() * all;
    let picked = open.iter().find(|(_, w)| {
        at -= w;
        at < 0.0
    });
    let Some(raid) = picked.or(open.last()).map(|(d, _)| *d) else { return };
    if c.called_off(def, &def.raids[raid].faction, false) {
        return;
    }
    match voyage {
        Some(v) => {
            let speed = def.logistics.as_ref().map_or(200.0, |l| l.speed_of(&Some(r.corporation)));
            let x = &c.logistics.convoys[v];
            // Working at its goal, it stays there until they come. Under way, they meet it where it
            // will be by then, or at the goal if that is nearer.
            let Some(Errand::Voyage { goal, until: None }) = x.errand else {
                return c.send_band(def, raid, Prey::Convoy(v), x.pos, r.warning, events);
            };
            let ends = x.route.iter().position(|p| *p == c.systems[goal].pos).unwrap_or(x.route.len() - 1);
            let to_goal = super::lanes::length(x.pos, x.route[..=ends].iter().copied());
            let left = (r.warning * speed).min(to_goal).max(1.0);
            let at = super::logistics::point_ahead(x.pos, &x.route, left);
            c.logistics.convoys[v].ambush_in = Some(left);
            c.send_band(def, raid, Prey::Convoy(v), at, left / speed, events);
        }
        None => {
            let free: Vec<usize> =
                stations.iter().copied().filter(|&f| c.logistics.facilities[f].raider.is_none()).collect();
            let Some(f) = pick(c, &free) else { return };
            // It calls for help: now the player knows of it.
            if let Some(site) = &mut c.logistics.facilities[f].site {
                site.known = true;
            }
            let at = c.systems[c.logistics.facilities[f].system].pos;
            c.send_band(def, raid, Prey::Facility(f), at, r.warning, events);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::save::{read, write, PackRef};
    use crate::content::rules::Ruleset;

    fn default_rules() -> Ruleset {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        });
        content.unwrap().rules
    }

    fn packs() -> [PackRef; 1] {
        [PackRef { id: "default".into(), version: "1".into() }]
    }

    /// The first science station, and the campaign with everything that rolls dice put off.
    fn quiet(d: &StrategyDef) -> (Campaign, usize) {
        let mut c = Campaign::new(d, 1, 5);
        c.flags.push("dominion_returned".into());
        c.advance(d, 1.0);
        let s = &mut c.logistics.science;
        (s.next_voyage, s.next_freight, s.next_attack) = (1.0e9, 1.0e9, 1.0e9);
        let f = (0..c.logistics.facilities.len()).find(|&f| c.is_science(d, f)).unwrap();
        (c, f)
    }

    #[test]
    fn stations_stand_two_jumps_away_and_are_unknown_until_somebody_looks() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let (mut c, f) = quiet(d);
        let s = c.logistics.facilities[f].system;
        assert_eq!(c.systems[s].id, "vesta_reach");
        assert_eq!(c.lane_route(d, c.bases[0].system, s).len(), 2, "two jumps from the first base");
        assert!(!c.facility_known(d, f));
        assert!((0..c.logistics.facilities.len()).filter(|&f| c.is_science(d, f)).count() >= 5);
        // Nobody else can order one.
        let t = c.logistics.facilities[f].ftype;
        assert!(c.facility_allowed(d, t, c.bases[0].system).is_err());
        c.logistics.surveyed[s] = true;
        c.advance(d, 1.0);
        assert!(c.facility_known(d, f));
    }

    #[test]
    fn the_research_ship_works_at_its_goal_and_ends_at_another_station() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let (mut c, _) = quiet(d);
        c.logistics.science.next_voyage = 0.0;
        c.advance(d, 1.0);
        let of = |c: &Campaign| {
            c.logistics.convoys.iter().find(|v| matches!(v.errand, Some(Errand::Voyage { .. }))).cloned()
        };
        let v = of(&c).expect("it has set out");
        assert!(v.vessels <= 3);
        let Some(Errand::Voyage { goal, until: None }) = v.errand else { panic!("still on its way") };
        // Saved on its way, it is still on its way.
        let back = read(&write(&c, d, "t", &packs()), d, &packs()).unwrap();
        assert_eq!(back.logistics, c.logistics);
        let (mut worked, mut hours) = (false, 0);
        while of(&c).is_some() && hours < 2000 {
            c.logistics.science.next_voyage = 1.0e9;
            c.advance(d, 1.0);
            hours += 1;
            if let Some(Errand::Voyage { until: Some(_), .. }) = of(&c).and_then(|v| v.errand) {
                worked |= of(&c).unwrap().pos == c.systems[goal].pos;
            }
        }
        assert!(worked && of(&c).is_none(), "it has worked there and gone home ({hours} h)");
        assert!(!c.logistics.science.ship_lost);
    }

    #[test]
    fn a_lost_ship_is_built_again_from_five_loads_of_ore_and_five_of_parts() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let (mut c, _) = quiet(d);
        let mut v = ship(rules_of(d), [0.0; 2], vec![[1.0, 1.0]], 0, Errand::Voyage { goal: 0, until: None });
        v.escorted = true;
        c.logistics.science.rockets = 2;
        c.voyage_lost(&v);
        assert!(c.logistics.science.ship_lost && c.logistics.science.rockets == 0);
        c.logistics.science.parts = [5, 4];
        c.advance(d, 1.0);
        assert!(c.logistics.science.ship_lost);
        c.logistics.science.next_voyage = 0.0;
        c.advance(d, 1.0);
        assert!(
            !c.logistics.convoys.iter().any(|v| matches!(v.errand, Some(Errand::Voyage { .. }))),
            "no ship to send"
        );
        c.logistics.science.parts = [5, 5];
        c.advance(d, 1.0);
        assert!(!c.logistics.science.ship_lost && c.logistics.science.parts == [0, 0]);
    }

    fn rules_of(d: &StrategyDef) -> &ScienceDef {
        rules(d).unwrap().1
    }

    #[test]
    fn three_boardings_turn_a_station_and_a_won_battle_frees_it() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let (mut c, f) = quiet(d);
        c.board_station(d, f);
        c.board_station(d, f);
        assert!(!c.has_turned(f));
        // The third comes as a battle's result: the attackers got away with somebody.
        c.fought_for_science(d, Prey::Facility(f));
        c.flags.push(BOARDED.into());
        c.advance(d, 1.0);
        assert!(c.has_turned(f) && !c.flags.iter().any(|x| x == BOARDED));
        let id = c.logistics.facilities[f].site.as_ref().unwrap().turned.unwrap();
        assert_eq!(c.battle_mission(d, id).as_deref(), Some("station_turned"));
        let back = read(&write(&c, d, "t", &packs()), d, &packs()).unwrap();
        assert!(back.has_turned(f));
        let mut wreck = c.clone();
        c.battle_result(d, id, "win", &[], 0);
        assert!(!c.has_turned(f) && !c.contacts.iter().any(|k| k.id == id));
        // Shot to pieces, it is a building site.
        wreck.battle_result(d, id, "draw", &[], 0);
        assert!(!wreck.has_turned(f) && wreck.logistics.facilities[f].ready_at > wreck.hours);
    }

    #[test]
    fn an_attack_nobody_answers_leaves_a_wreck_one_time_in_ten() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let (c, f) = quiet(d);
        let raid = d.raids.iter().position(|r| r.id == "science_strike").unwrap();
        let (mut wrecks, runs, mut dice) = (0, 1000, c.rng);
        for _ in 0..runs {
            let mut c = c.clone();
            c.rng = dice;
            let at = c.systems[c.logistics.facilities[f].system].pos;
            let id = c.put_contact(d, raid, at, at, None, None);
            let n = c.logistics.facilities.len();
            c.overrun(d, f, id).unwrap();
            dice = c.rng;
            assert_eq!(c.logistics.facilities.len(), n, "its place stays on the map");
            wrecks += u32::from(c.logistics.facilities[f].ready_at > c.hours);
        }
        assert!((60..=140).contains(&wrecks), "{wrecks} of {runs}");
    }

    #[test]
    fn the_dominion_is_a_secret_until_chapter_one_is_won_and_then_its_carrier_brings_chapter_two() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let mut c = Campaign::new(d, 1, 8);
        let ours = |c: &Campaign| c.contacts.iter().any(|k| d.raids[k.raid].faction == "dominion");
        let (one, two) = (d.story.event("ch01").unwrap(), d.story.event("ch02").unwrap());
        let title = d.story.events[one].card_title().unwrap();
        let mut offers = 0;
        // (The Guard has had its three fights with the pirates.)
        (0..3).for_each(|_| c.encountered("raiders"));
        // Lost again and again, it comes round again, and nothing else of the story happens.
        for _ in 0..40 {
            for e in c.advance(d, 24.0) {
                if matches!(&e, Event::Mission { mission } if mission == "shadow_falls") {
                    offers += 1;
                    c.chapter_flown(d, title, "shadow_falls", "lose");
                }
            }
            assert!(!ours(&c), "nobody has seen them");
        }
        assert!(offers >= 5, "{offers}");
        assert_eq!(c.story.fired[two], 0);
        c.chapter_flown(d, title, "shadow_falls", "win");
        assert!(c.story.retries.is_empty());
        c.mission_result(d, "win", &["set_flag(dominion_returned)".into()], 3);
        let mut seen = false;
        for _ in 0..240 {
            let done =
                c.advance(d, 1.0).iter().any(|e| matches!(e, Event::Mission { mission } if mission == "empty_chairs"));
            let carrier = c.contacts.iter().find(|k| d.raids[k.raid].id == "carrier_strike").map(|k| k.id);
            if let Some(id) = carrier.filter(|_| !seen) {
                seen = true;
                assert!(c.intercept(d, id, &[0]).is_err(), "nobody can stop it");
            }
            if done {
                break;
            }
        }
        assert!(seen && c.story.fired[two] == 1, "it crossed the map, and chapter 2 began");
        assert!(!c.contacts.iter().any(|k| d.raids[k.raid].id == "carrier_strike"));
    }

    #[test]
    fn a_save_from_before_the_secret_keeps_its_enemies() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let c = Campaign::new(d, 1, 8);
        let text = write(&c, d, "t", &packs());
        assert!(read(&text, d, &packs()).unwrap().veiled(d, "dominion"));
        let old: String = text.lines().filter(|l| !l.starts_with("veil:")).map(|l| format!("{l}\n")).collect();
        assert_ne!(old, text);
        assert!(!read(&old, d, &packs()).unwrap().veiled(d, "dominion"));
    }
}
