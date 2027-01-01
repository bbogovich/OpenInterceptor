//! # Visitors: craft that pass through on business of their own
//!
//! The runtime of `content::strategy`'s `visitors:`. A visitor is a [`Contact`] like any
//! raider, so sensors, interceptions and battles need to know nothing new. What is different
//! is where it goes: a [`Tour`] holds the stars it has still to see and the point at the edge
//! of the map to which it returns. While a contact has a tour, this module moves it, not
//! `step::move_contacts`: straight from star to star, lanes or none.
//!
//! It attacks nobody it does not meet. What it does meet (a facility at a star it visits, a
//! convoy, a survey ship or a patrol that passes near) it may fire on for a while. That is an
//! ordinary siege of [`super::threats`]; when its time is up it lets go and flies on.

use super::threats::Prey;
use super::{distance, travel, Campaign, Contact, Event, NoticeKind};
use crate::content::strategy::{StrategyDef, VisitorFlight, VisitorsDef};

/// Where one visitor is in its journey.
#[derive(Debug, Clone, PartialEq)]
pub struct Tour {
    /// Its contact's number.
    pub contact: u32,
    /// The stars after the one it is making for.
    pub stops: Vec<[f32; 2]>,
    /// Where it came from, and goes in the end.
    pub home: [f32; 2],
    /// The hour it leaves the place it is at (`None`: under way).
    pub until: Option<f64>,
    /// It has seen what it came for and is on its way home.
    pub leaving: bool,
}

/// The visitors of a campaign.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Visitors {
    /// Per flight of the rules: the hour the next one comes.
    pub next: Vec<f64>,
    pub tours: Vec<Tour>,
}

/// Something a visitor can meet.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Met {
    Prey(Prey),
    /// A squadron on patrol, by one of its craft.
    Patrol(usize),
}

impl Campaign {
    /// Whether contact `id` is a visitor.
    pub fn is_visitor(&self, id: u32) -> bool {
        self.visitors.tours.iter().any(|t| t.contact == id)
    }

    /// The rules of visitor `id`.
    fn visitor_flight<'a>(&self, def: &'a StrategyDef, id: u32) -> Option<&'a VisitorFlight> {
        if !self.is_visitor(id) {
            return None;
        }
        let raid = self.contacts.iter().find(|c| c.id == id)?.raid;
        def.visitors.as_ref()?.flights.iter().find(|f| f.raid == raid)
    }

    /// Another visitor at the same place as `id`: they are fought together.
    pub fn visitor_with(&self, id: u32) -> Option<u32> {
        if !self.is_visitor(id) {
            return None;
        }
        let at = self.contacts.iter().find(|c| c.id == id)?.pos;
        let here = |c: &&Contact| c.id != id && self.is_visitor(c.id) && distance(c.pos, at) < 1.0;
        self.contacts.iter().find(here).map(|c| c.id)
    }

    /// The mission of a battle with visitor `id`, where it is not its raid's own.
    pub(super) fn visitor_mission(&self, def: &StrategyDef, id: u32) -> Option<String> {
        let own = self.visitor_flight(def, id)?;
        if self.besieging(id) {
            return match self.prey_of(id)? {
                Prey::Convoy(_) => own.convoy.clone(),
                Prey::Survey(_) => own.survey.clone(),
                Prey::Facility(_) | Prey::Colony(_) => None,
            };
        }
        let other = self.visitor_flight(def, self.visitor_with(id)?)?;
        own.together.clone().or_else(|| other.together.clone())
    }

    /// What the player's radar says of visitor `id`.
    pub fn visitor_info(&self, id: u32) -> Option<String> {
        let t = self.visitors.tours.iter().find(|t| t.contact == id)?;
        let c = self.contacts.iter().find(|c| c.id == id)?;
        let star = |at: [f32; 2]| self.systems[self.nearest_system(at)].name.clone();
        let mut text = match (t.until, t.leaving) {
            (Some(_), _) => format!("Holding at {}.", star(c.pos)),
            (None, false) => format!("On a straight course for {}.", star(c.dest)),
            (None, true) => "On a straight course out of the sector.".to_string(),
        };
        if self.visitor_with(id).is_some() {
            text += " There is another one with it.";
        }
        Some(text)
    }

    /// Brings a visitor of `flight` in from the edge of the map.
    pub(crate) fn launch_visitor(&mut self, def: &StrategyDef, flight: &VisitorFlight) {
        let stands = |c: &Campaign, s: usize| !c.systems[s].hidden && !c.bases.iter().any(|b| b.system == s);
        // Stars the player may have something at; on a map without any, all the others.
        let mut stars: Vec<usize> =
            (0..self.systems.len()).filter(|&s| stands(self, s) && self.on_frontier(def, s, 1.0)).collect();
        if stars.is_empty() {
            stars = (0..self.systems.len()).filter(|&s| stands(self, s)).collect();
        }
        let [least, most] = flight.stars;
        let n = least + (self.roll() * (most - least + 1) as f32) as u32;
        let mut stops = Vec::new();
        for _ in 0..n.clamp(1, most.max(1)) {
            if stars.is_empty() {
                break;
            }
            let k = ((self.roll() * stars.len() as f32) as usize).min(stars.len() - 1);
            stops.push(self.systems[stars.swap_remove(k)].pos);
        }
        if stops.is_empty() {
            return;
        }
        let home = self.outer_point();
        let id = self.next_contact;
        self.next_contact += 1;
        self.contacts.push(Contact {
            id,
            raid: flight.raid,
            pos: home,
            dest: stops.remove(0),
            target_base: None,
            detected: false,
            route: Vec::new(),
            plan: None,
            piece: None,
            leaves_at: None,
        });
        self.visitors.tours.push(Tour { contact: id, stops, home, until: None, leaving: false });
    }

    /// What there is within `near` of `at` that a visitor could fire on.
    fn met_at(&self, def: &StrategyDef, at: [f32; 2], near: f32) -> Vec<Met> {
        let l = &self.logistics;
        let mut out = Vec::new();
        // Sieges are the rule of `logistics.response`; without it there is nothing to stay for.
        if def.logistics.as_ref().is_some_and(|l| l.response.is_some()) {
            let free =
                |x: &super::logistics::Facility| x.raider.is_none() && distance(self.systems[x.system].pos, at) < 1.0;
            out.extend(
                (0..l.facilities.len()).filter(|&f| free(&l.facilities[f])).map(|f| Met::Prey(Prey::Facility(f))),
            );
            let free = |held: bool, raider: Option<u32>, pos| !held && raider.is_none() && distance(pos, at) <= near;
            out.extend(
                (0..l.convoys.len())
                    .filter(|&v| free(l.convoys[v].held, l.convoys[v].raider, l.convoys[v].pos))
                    .map(|v| Met::Prey(Prey::Convoy(v))),
            );
            out.extend(
                (0..l.surveys.len())
                    .filter(|&s| free(l.surveys[s].held, l.surveys[s].raider, l.surveys[s].pos))
                    .map(|s| Met::Prey(Prey::Survey(s))),
            );
        }
        let waits = |c: &super::Craft| {
            c.leads
                && c.route.is_empty()
                && matches!((c.away, c.patrol), (Some((id, pos)), Some(post))
                if id != u32::MAX && pos == post && distance(pos, at) <= near)
        };
        out.extend((0..self.craft.len()).filter(|&k| waits(&self.craft[k])).map(Met::Patrol));
        out
    }

    /// Visitor `id` opens fire on `what`.
    fn visitor_attacks(&mut self, def: &StrategyDef, id: u32, what: Met, events: &mut Vec<Event>) {
        let Some(k) = self.contacts.iter().position(|c| c.id == id) else { return };
        self.contacts[k].detected = true;
        let name = def.raids[self.contacts[k].raid].name.clone();
        let text = match what {
            Met::Prey(prey) => {
                let at = self.take_prey(prey, id);
                self.contacts[k].pos = at;
                format!("{name}: it has opened fire on {}", self.prey_name(def, prey))
            }
            Met::Patrol(lead) => {
                // The patrol turns on it: their meeting is a battle like any interception.
                for j in self.squadron(lead) {
                    self.craft[j].patrol = None;
                    if let Some(away) = self.craft[j].away.as_mut() {
                        away.0 = id;
                    }
                }
                format!("{name}: it has opened fire on {} on patrol", self.craft[lead].name)
            }
        };
        events.push(Event::Sighted { contact: id });
        self.notice(text, NoticeKind::Contact, events);
    }

    /// Moves one visitor on by `dt` hours. False when it has left the map.
    fn fly_visitor(
        &mut self,
        def: &StrategyDef,
        v: &VisitorsDef,
        t: &mut Tour,
        dt: f64,
        events: &mut Vec<Event>,
    ) -> bool {
        let Some(k) = self.contacts.iter().position(|c| c.id == t.contact) else { return false };
        if self.fighting(t.contact) {
            return true;
        }
        let Some(flight) = v.flights.iter().find(|f| f.raid == self.contacts[k].raid) else { return false };
        if let Some(until) = t.until {
            if self.hours < until {
                return true;
            }
            // Its business here is done, whatever it was.
            if let Some(prey) = self.prey_of(t.contact) {
                self.let_go(prey);
                let text = format!("{} has broken off its attack", def.raids[flight.raid].name);
                self.notice(text, NoticeKind::Contact, events);
            }
            t.until = None;
            // (Stopped on its way by something it met, it still has a star to see.)
            let c = &mut self.contacts[k];
            if distance(c.pos, c.dest) < 1.0 {
                t.leaving = t.stops.is_empty();
                c.dest = if t.leaving { t.home } else { t.stops.remove(0) };
            }
            return true;
        }
        let step = def.raids[flight.raid].speed * dt as f32;
        let before = self.contacts[k].pos;
        let arrived = {
            let c = &mut self.contacts[k];
            travel(&mut c.pos, c.dest, step)
        };
        if arrived && t.leaving {
            let c = self.contacts.remove(k);
            if c.detected {
                self.log(format!("{} has left the sector", def.raids[flight.raid].name));
            }
            return false;
        }
        if arrived {
            t.until = Some(self.hours + self.between(flight.stay));
        }
        // What it had not met yet a moment ago.
        let mut met = self.met_at(def, self.contacts[k].pos, v.notices);
        if !arrived {
            let old = self.met_at(def, before, v.notices);
            met.retain(|m| !old.contains(m));
        }
        if !met.is_empty() && self.roll() < flight.engage {
            let which = ((self.roll() * met.len() as f32) as usize).min(met.len() - 1);
            self.visitor_attacks(def, t.contact, met[which], events);
            t.until = Some(self.hours + flight.siege as f64);
        }
        true
    }
}

/// One slice of the visitors' time (from `Campaign::step`).
pub(super) fn step(c: &mut Campaign, def: &StrategyDef, dt: f64, events: &mut Vec<Event>) {
    let Some(v) = &def.visitors else { return };
    // A new campaign, or a save from before there were any.
    while c.visitors.next.len() < v.flights.len() {
        let flight = &v.flights[c.visitors.next.len()];
        let wait = (flight.every[0] * c.roll()) as f64;
        c.visitors.next.push(c.hours.max(flight.first as f64) + wait);
    }
    for (k, flight) in v.flights.iter().enumerate() {
        if c.hours < c.visitors.next[k] {
            continue;
        }
        c.visitors.next[k] = c.hours + c.between(flight.every).max(1.0);
        let out = c.contacts.iter().filter(|x| x.raid == flight.raid && c.is_visitor(x.id)).count();
        if out < flight.max as usize {
            c.launch_visitor(def, flight);
        }
    }
    // The list is taken out while each tour is flown, since flying one changes the campaign.
    // It goes back entry by entry, so that `is_visitor` stays true of those still to come.
    let mut k = 0;
    while k < c.visitors.tours.len() {
        let mut tour = c.visitors.tours[k].clone();
        if c.fly_visitor(def, v, &mut tour, dt, events) {
            c.visitors.tours[k] = tour;
            k += 1;
        } else {
            c.visitors.tours.remove(k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    const MORE: &str = "
resources: {iron: {name: Iron}}
facility_types: {mine: {name: Mine, role: mining, cost: 1000, time: 10h}}
logistics: {ambush_chance: 0%, survey_attack_chance: 0%, response: {raid: ship, warning: 4h, wear: 5%, disabled: 50%, repair: 24%, repair_cost: 50%}}
visitors:
  notices: 100
  flights:
    ship: {first: 10h, every: [20h, 20h], stars: [1, 1], stay: [6h, 6h], engage: 100%, siege: 4h, convoy: m_convoy, survey: m_survey}
    buoy: {first: 5000h, every: [20h, 20h], stars: [1, 1], stay: [50h, 50h], together: m_both}
";

    fn setup() -> (StrategyDef, Campaign) {
        let text = SAMPLE.replace(
            "raids:\n",
            "raids:\n  ship: {name: Stranger, mission: m1, faction: enemy, chance: 0%, target: system, speed: 200, strikes: false}\n  \
             buoy: {name: Eye, mission: m2, faction: enemy, chance: 0%, target: system, speed: 100, strikes: false}\n",
        );
        let (d, errors) = build(&(text + MORE));
        assert!(errors.is_empty(), "{errors:?}");
        let mut d = d.unwrap();
        // Only the visitors fly.
        d.raids.iter_mut().for_each(|r| r.chance = 0.0);
        let c = Campaign::new(&d, 0, 5);
        (d, c)
    }

    fn run(c: &mut Campaign, d: &StrategyDef, hours: f64) {
        let end = c.hours + hours;
        while c.hours < end {
            c.advance(d, end - c.hours);
        }
    }

    /// Runs until the test holds; the campaign must get there.
    fn until(c: &mut Campaign, d: &StrategyDef, what: impl Fn(&Campaign) -> bool) {
        for _ in 0..4000 {
            if what(c) {
                return;
            }
            c.advance(d, 1.0);
        }
        panic!("never happened");
    }

    #[test]
    fn a_visitor_comes_from_the_edge_sees_a_star_and_goes_back() {
        let (d, mut c) = setup();
        until(&mut c, &d, |c| !c.visitors.tours.is_empty());
        assert!(c.hours >= 10.0);
        let t = c.visitors.tours[0].clone();
        let ship = c.contacts[0].clone();
        let star = c.systems.iter().find(|s| s.pos == ship.dest).expect("it makes for a star");
        assert!(!c.bases.iter().any(|b| c.systems[b.system].pos == star.pos), "not for a base");
        assert!(ship.route.is_empty(), "by no lane");
        until(&mut c, &d, |c| c.visitors.tours[0].until.is_some());
        assert_eq!(c.contacts[0].pos, ship.dest);
        until(&mut c, &d, |c| c.visitors.tours[0].leaving);
        assert_eq!(c.contacts[0].dest, t.home, "back by the way it came");
        until(&mut c, &d, |c| !c.is_visitor(t.contact));
        assert!(c.contacts.iter().all(|k| k.id != t.contact));
        // It struck nothing on the way.
        assert!(!c.messages.iter().any(|m| m.text.contains("struck")), "{:?}", c.messages);
    }

    #[test]
    fn it_fires_on_a_facility_it_finds_for_a_while_and_flies_on() {
        let (d, mut c) = setup();
        for s in 0..c.systems.len() {
            if !c.bases.iter().any(|b| b.system == s) {
                let new = super::super::logistics::Facility::new(0, s, 0.0, None);
                c.logistics.facilities.push(new);
            }
        }
        until(&mut c, &d, |c| c.contacts.iter().any(|k| c.besieging(k.id)));
        let id = c.contacts[0].id;
        let Some(Prey::Facility(f)) = c.prey_of(id) else { panic!("{:?}", c.prey_of(id)) };
        run(&mut c, &d, 6.0);
        assert_eq!(c.prey_of(id), None, "it has let go");
        let left = c.logistics.facilities[f].condition;
        assert!(left < 0.95 && left > 0.5, "{left}");
        assert!(c.is_visitor(id), "and goes on its way");
    }

    #[test]
    fn a_destroyed_prey_does_not_take_the_visitor_with_it() {
        let (d, mut c) = setup();
        c.launch_visitor(&d, &d.visitors.as_ref().unwrap().flights[0].clone());
        let id = c.contacts[0].id;
        let s = c.nearest_system(c.contacts[0].dest);
        let mut mine = super::super::logistics::Facility::new(0, s, 0.0, None);
        mine.condition = 0.02;
        c.logistics.facilities.push(mine);
        until(&mut c, &d, |c| c.logistics.facilities.is_empty());
        assert!(c.is_visitor(id) && c.contacts.iter().any(|k| k.id == id));
    }

    #[test]
    fn it_stops_a_convoy_that_passes_and_that_battle_is_its_own() {
        let (d, mut c) = setup();
        let flight = d.visitors.as_ref().unwrap().flights[0].clone();
        c.launch_visitor(&d, &flight);
        let id = c.contacts[0].id;
        c.logistics.convoys.push(super::super::logistics::Convoy {
            cargo: Vec::new(),
            to: super::super::logistics::Dest::Base(0),
            pos: [500.0, 500.0],
            route: Vec::new(),
            vessels: 2,
            ambush_in: None,
            held: false,
            escorted: false,
            condition: 1.0,
            raider: None,
            owner: None,
            errand: None,
            carrier: None,
            waits: None,
        });
        c.visitor_attacks(&d, id, Met::Prey(Prey::Convoy(0)), &mut Vec::new());
        assert!(c.logistics.convoys[0].held && c.besieging(id));
        assert_eq!(c.battle_mission(&d, id).as_deref(), Some("m_convoy"));
        // Won: the convoy goes on, the visitor is gone.
        c.battle_result(&d, id, "win", &[], 1);
        run(&mut c, &d, 1.0);
        assert!(!c.is_visitor(id) && c.contacts.iter().all(|k| k.id != id));
    }

    #[test]
    fn two_at_one_place_are_one_battle() {
        let (d, mut c) = setup();
        let flights = d.visitors.as_ref().unwrap().flights.clone();
        c.launch_visitor(&d, &flights[1]);
        c.launch_visitor(&d, &flights[0]);
        let (eye, ship) = (c.contacts[0].id, c.contacts[1].id);
        assert_eq!(c.battle_mission(&d, eye).as_deref(), Some("m2"), "alone");
        c.contacts[1].pos = c.contacts[0].pos;
        assert_eq!(c.visitor_with(eye), Some(ship));
        assert_eq!(c.battle_mission(&d, eye).as_deref(), Some("m_both"));
        assert_eq!(c.battle_mission(&d, ship).as_deref(), Some("m_both"), "from either side");
        c.battle_result(&d, ship, "win", &[], 2);
        assert!(c.contacts.is_empty(), "both are settled");
    }

    #[test]
    fn a_save_keeps_the_tour() {
        let (d, mut c) = setup();
        c.launch_visitor(&d, &d.visitors.as_ref().unwrap().flights[0].clone());
        run(&mut c, &d, 1.0);
        c.visitors.tours[0].until = Some(77.0);
        let text = super::super::save::write(&c, &d, "t", &[]);
        assert_eq!(super::super::save::read(&text, &d, &[]).unwrap().visitors, c.visitors);
    }
}
