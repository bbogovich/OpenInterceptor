//! # Colony ships and prisoners
//!
//! Two things that happen to people who are not soldiers (the rules are
//! `content::strategy`'s `colony_ships:` and `prisoners:`).
//!
//! **A colony ship** comes from Earth every few months, if there is a surveyed system where
//! people can live and nobody has settled yet. It flies there along the lanes. It may be
//! attacked on the way: it then waits (`held`) until the player has flown its defence or
//! let it be ([`Campaign::colony_result`]). One that arrives founds a colony.
//!
//! **Prisoners** ([`Captives`]) are the people carried off in a battle. After some days a
//! report names the place they are held in, which goes on the map as an ordinary contact:
//! a raid with a `stays:` time. Win its battle and they are home; lose it, or let the time
//! run out, and they are gone for good ([`Campaign::rescue_result`]).

use super::{travel, Campaign, Event, NoticeKind, Travel};
use crate::content::strategy::StrategyDef;
use crate::script::action::Action;

/// A colony ship on its way.
#[derive(Debug, Clone, PartialEq)]
pub struct ColonyShip {
    pub name: String,
    /// The system it is to settle.
    pub system: usize,
    pub pos: [f32; 2],
    /// The stops still ahead, the last being its system.
    pub route: Vec<[f32; 2]>,
    /// Who will attack it (an index into `colony_ships.raiders`), and in how many hours.
    pub attack: Option<(usize, f32)>,
    /// Under attack, waiting for the player's answer.
    pub held: bool,
    /// What is left of it, 0 to 1, and the contact after it (`logistics.response`).
    pub condition: f32,
    pub raider: Option<u32>,
}

/// People in the enemy's hands, from one battle.
#[derive(Debug, Clone, PartialEq)]
pub struct Captives {
    /// How many habitats full of them.
    pub habitats: u32,
    /// The hour it becomes known where they are.
    pub report_at: f64,
    /// The contact on the map that is their prison, once known.
    pub contact: Option<u32>,
}

/// The campaign's colony ships, colonies and prisoners.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Colonies {
    /// The hour the next ship comes (`None`: not rolled yet).
    pub next_at: Option<f64>,
    pub ships: Vec<ColonyShip>,
    /// The systems settled.
    pub settled: Vec<usize>,
    pub captives: Vec<Captives>,
    /// Ships that ever came, for their names.
    pub sent: u32,
    /// Habitats of people lost for good, and brought home.
    pub lost: u32,
    pub rescued: u32,
}

impl Colonies {
    /// Habitats of people in the enemy's hands now.
    pub fn held(&self) -> u32 {
        self.captives.iter().map(|c| c.habitats).sum()
    }
}

impl Campaign {
    /// Moves the colony ships, sends new ones and follows the prisoners.
    pub(super) fn step_colonies(&mut self, def: &StrategyDef, dt: f64, events: &mut Vec<Event>) {
        self.send_colony_ship(def, events);
        self.fly_colony_ships(def, dt as f32, events);
        self.follow_captives(def, events);
    }

    /// A random time between two, in hours.
    pub(super) fn between(&mut self, [least, most]: [f32; 2]) -> f64 {
        (least + (most - least) * self.roll()) as f64
    }

    /// Whether a colony ship could settle system `s`.
    pub fn can_settle(&self, def: &StrategyDef, s: usize) -> bool {
        let sys = &self.systems[s];
        // Without a supply chain there are no surveys: every charted system will do.
        let surveyed = def.logistics.is_none() || self.logistics.surveyed.get(s) == Some(&true);
        surveyed
            && !sys.hidden
            && def.habitable(&sys.id, &sys.class)
            && !self.colonies.settled.contains(&s)
            && !self.colonies.ships.iter().any(|c| c.system == s)
    }

    /// Sends the next colony ship when its time has come and there is somewhere to go.
    fn send_colony_ship(&mut self, def: &StrategyDef, events: &mut Vec<Event>) {
        let Some(cd) = def.colony_ships.as_ref() else { return };
        // (Settlers come by the gate to Earth, while there is one.)
        if !self.earth_open(def) {
            return;
        }
        let due = match self.colonies.next_at {
            Some(t) => t,
            None => {
                let t = self.hours + self.between(cd.every);
                self.colonies.next_at = Some(t);
                t
            }
        };
        if self.hours < due {
            return;
        }
        let entry = cd.from.as_ref().and_then(|id| self.systems.iter().position(|s| &s.id == id));
        let Some(from) = entry.or_else(|| self.bases.first().map(|b| b.system)) else { return };
        // Nowhere yet: it stays due, and comes once a survey finds a place.
        let open: Vec<usize> = (0..self.systems.len()).filter(|&s| s != from && self.can_settle(def, s)).collect();
        if open.is_empty() {
            return;
        }
        let system = open[((self.roll() * open.len() as f32) as usize).min(open.len() - 1)];
        let (pos, goal) = (self.systems[from].pos, self.systems[system].pos);
        let mut route = match def.map.travel {
            Travel::Lanes => self.own_route(def, from, system),
            Travel::Free => Vec::new(),
        };
        if route.last() != Some(&goal) {
            route.push(goal);
        }
        // The way, to place the attack somewhere along it.
        let (mut way, mut at) = (0.0, pos);
        for p in &route {
            way += super::distance(at, *p);
            at = *p;
        }
        let attack = if self.roll() < cd.attack { self.colony_raider(def) } else { None };
        let attack = attack.map(|r| (r, way / cd.speed * (0.2 + 0.7 * self.roll())));
        let n = self.colonies.sent as usize;
        let name = match cd.names.len() {
            0 => format!("Colony ship {}", n + 1),
            len => cd.names[n % len].clone(),
        };
        let text = format!("Colony ship {name} is on its way from Earth to settle {}", self.systems[system].name);
        self.colonies.sent += 1;
        self.colonies.next_at = Some(self.hours + self.between(cd.every));
        self.colonies.ships.push(ColonyShip {
            name,
            system,
            pos,
            route,
            attack,
            held: false,
            condition: 1.0,
            raider: None,
        });
        self.tell(text, NoticeKind::Transmission, events);
    }

    /// Draws one of the attackers by weight.
    fn colony_raider(&mut self, def: &StrategyDef) -> Option<usize> {
        let list = &def.colony_ships.as_ref()?.raiders;
        let mut left = self.roll() * list.iter().map(|r| r.weight).sum::<f32>();
        for (k, r) in list.iter().enumerate() {
            left -= r.weight;
            if left < 0.0 {
                return Some(k);
            }
        }
        list.len().checked_sub(1)
    }

    /// Flies the ships; attacks happen here, and arrivals.
    fn fly_colony_ships(&mut self, def: &StrategyDef, dt: f32, events: &mut Vec<Event>) {
        let Some(cd) = def.colony_ships.as_ref() else { return };
        let mut arrived = Vec::new();
        // Raiders on the radar before they strike.
        if let Some(warning) = def.logistics.as_ref().and_then(|l| l.response.as_ref()).map(|r| r.warning) {
            for k in 0..self.colonies.ships.len() {
                let ship = &self.colonies.ships[k];
                if let (Some((_, left)), None, false) = (ship.attack, ship.raider, ship.held) {
                    if left <= warning {
                        let at = super::logistics::point_ahead(ship.pos, &ship.route, left * cd.speed);
                        self.send_raiders(def, super::threats::Prey::Colony(k), at, left, events);
                    }
                }
            }
        }
        let mut met = Vec::new();
        for (k, ship) in self.colonies.ships.iter_mut().enumerate() {
            if ship.held {
                continue;
            }
            if let Some((_, left)) = &mut ship.attack {
                *left -= dt;
                if *left <= 0.0 {
                    ship.held = true;
                    if let Some(id) = ship.raider {
                        met.push((id, ship.pos));
                        continue;
                    }
                    events.push(Event::Colony { ship: k });
                    continue;
                }
            }
            if let Some(next) = ship.route.first().copied() {
                if travel(&mut ship.pos, next, cd.speed * dt) {
                    ship.route.remove(0);
                }
            }
            if ship.route.is_empty() {
                arrived.push(k);
            }
        }
        for (id, at) in met {
            self.meet(id, at);
        }
        for k in 0..self.colonies.ships.len() {
            if events.contains(&Event::Colony { ship: k }) {
                self.log(format!("Colony ship {} is under attack", self.colonies.ships[k].name));
            }
        }
        // From the back, so that the numbers of those before stay right.
        for k in arrived.into_iter().rev() {
            let ship = self.colonies.ships.remove(k);
            self.colonies.settled.push(ship.system);
            let place = self.systems[ship.system].name.clone();
            self.tell(format!("{} has landed: a new colony at {place}", ship.name), NoticeKind::Report, events);
            self.apply_actions(def, &cd.founded, events);
        }
    }

    /// The mission that defends colony ship `ship`.
    pub fn colony_mission(&self, def: &StrategyDef, ship: usize) -> Option<String> {
        let (raider, _) = self.colonies.ships.get(ship)?.attack?;
        def.colony_ships.as_ref()?.raiders.get(raider).map(|r| r.mission.clone())
    }

    /// Settles the attack on colony ship `ship`. `flown` says whether the player's battle
    /// saved it (its outcome and its prisoners are applied by the caller); `None`: nobody
    /// flew it, and chance decides.
    pub fn colony_result(&mut self, def: &StrategyDef, ship: usize, flown: Option<bool>) {
        self.settle_colony(def, ship, flown, flown.is_none());
    }

    /// [`Campaign::colony_result`], with `alone` saying whether nobody came to help.
    pub(super) fn settle_colony(&mut self, def: &StrategyDef, ship: usize, flown: Option<bool>, alone: bool) {
        let Some(cd) = def.colony_ships.as_ref() else { return };
        let Some(r) = self.colonies.ships.get(ship).and_then(|s| s.attack).and_then(|(r, _)| cd.raiders.get(r)) else {
            return;
        };
        let saved = flown.unwrap_or_else(|| self.roll() >= r.loss);
        let s = &mut self.colonies.ships[ship];
        (s.attack, s.held, s.raider) = (None, false, None);
        let name = s.name.clone();
        let text = match (saved, r.fatal) {
            (true, _) => format!("Colony ship {name} got away and goes on"),
            (false, true) => format!("Colony ship {name} is lost"),
            (false, false) => format!("Colony ship {name} was robbed, and goes on"),
        };
        if !saved && r.fatal {
            self.colonies.ships.remove(ship);
        }
        self.log(text.clone());
        self.notices.push(text);
        if !saved && alone {
            self.act_quietly(def, &r.lost);
            let [least, most] = r.prisoners;
            let n = least + (self.roll() * (most - least + 1) as f32) as u32;
            self.take_prisoners(def, n.min(most));
        }
    }

    /// The enemy has carried off `habitats` full of people.
    pub fn take_prisoners(&mut self, def: &StrategyDef, habitats: u32) {
        let Some(p) = def.prisoners.as_ref().filter(|_| habitats > 0) else { return };
        let report_at = self.hours + self.between(p.report);
        self.colonies.captives.push(Captives { habitats, report_at, contact: None });
        let text = format!("The enemy has taken prisoners: {habitats} habitats. Our agents are looking for them.");
        self.log(text.clone());
        self.notices.push(text);
    }

    /// Reports where prisoners are held; those whose prison has gone from the map are lost.
    fn follow_captives(&mut self, def: &StrategyDef, events: &mut Vec<Event>) {
        let Some(p) = def.prisoners.as_ref() else { return };
        let mut k = 0;
        while k < self.colonies.captives.len() {
            let c = self.colonies.captives[k].clone();
            match c.contact {
                None if self.hours >= c.report_at && !p.rescues.is_empty() && !self.bases.is_empty() => {
                    let r = ((self.roll() * p.rescues.len() as f32) as usize).min(p.rescues.len() - 1);
                    // (`track_raid` puts the contact last in the list, and tells the player.)
                    self.track_raid(def, &p.rescues[r], events);
                    self.colonies.captives[k].contact = self.contacts.last().map(|x| x.id);
                }
                Some(id) if !self.contacts.iter().any(|x| x.id == id) => {
                    self.lose_captives(def, k, events);
                    continue; // the next one has moved to `k`
                }
                _ => {}
            }
            k += 1;
        }
    }

    /// Whether contact `id` is where prisoners are held.
    pub fn is_prison(&self, id: u32) -> bool {
        self.colonies.captives.iter().any(|c| c.contact == Some(id))
    }

    /// Prisoners `k` are gone for good.
    fn lose_captives(&mut self, def: &StrategyDef, k: usize, events: &mut Vec<Event>) {
        let c = self.colonies.captives.remove(k);
        self.colonies.lost += c.habitats;
        self.tell(format!("The prisoners are lost: {} habitats of people", c.habitats), NoticeKind::Damage, events);
        if let Some(p) = def.prisoners.as_ref() {
            self.apply_actions(def, &p.lost, events);
        }
    }

    /// The battle for the prison `contact` is over: won, they are home; lost, they are gone.
    /// Broken off (or the player shot down), they are still there until their time is up.
    pub(super) fn rescue_result(&mut self, def: &StrategyDef, contact: u32, result: &str) {
        let Some(k) = self.colonies.captives.iter().position(|c| c.contact == Some(contact)) else { return };
        let mut events = Vec::new();
        match result {
            "win" => {
                let c = self.colonies.captives.remove(k);
                self.colonies.rescued += c.habitats;
                let text = format!("Prisoners brought home: {} habitats of people", c.habitats);
                self.tell(text, NoticeKind::Report, &mut events);
                if let Some(p) = def.prisoners.as_ref() {
                    self.apply_actions(def, &p.rescued, &mut events);
                }
            }
            "lose" => {
                self.contacts.retain(|c| c.id != contact);
                self.lose_captives(def, k, &mut events);
            }
            _ => {}
        }
        self.keep_notices(events);
    }

    /// Whether craft `k` is a transport: it has its own crew and is never the player's.
    pub fn is_transport(&self, def: &StrategyDef, k: usize) -> bool {
        self.craft.get(k).is_some_and(|c| def.hulls[c.hull].transport)
    }

    /// Whether craft `k` is a grappler ([`crate::content::strategy::Hull::grappler`]).
    pub fn is_grappler(&self, def: &StrategyDef, k: usize) -> bool {
        self.craft.get(k).is_some_and(|c| def.hulls[c.hull].grappler)
    }

    /// Whether craft `k` carries people: a transport that is no grappler.
    pub(super) fn carries_people(&self, def: &StrategyDef, k: usize) -> bool {
        self.is_transport(def, k) && !self.is_grappler(def, k)
    }

    /// The grapplers that reached a contact with the squadron, as many as one mission takes.
    pub fn grapplers_at(&self, def: &StrategyDef, contact: u32) -> Vec<usize> {
        self.sent_to(contact).into_iter().filter(|&k| self.is_grappler(def, k)).take(def.max_grapplers).collect()
    }

    /// Who flies craft `k`, for a list: its pilot, a transport's own crew, or `nobody`.
    pub fn flown_by(&self, def: &StrategyDef, k: usize, nobody: &str) -> String {
        match self.pilots.iter().find(|p| p.craft == Some(k)) {
            Some(p) => p.name.clone(),
            None if self.is_transport(def, k) => "own crew".into(),
            None => nobody.into(),
        }
    }

    /// Testbed (`--map-demo`): a colony, a colony ship halfway, and a prison on the map.
    pub fn stage_colonies(&mut self, def: &StrategyDef) {
        self.logistics.surveyed.iter_mut().for_each(|s| *s = true);
        let mut events = Vec::new();
        for _ in 0..2 {
            self.colonies.next_at = Some(self.hours);
            self.send_colony_ship(def, &mut events);
        }
        if self.colonies.ships.len() > 1 {
            self.colonies.settled.push(self.colonies.ships.remove(0).system);
        }
        for ship in &mut self.colonies.ships {
            ship.attack = None;
            if let Some(next) = ship.route.first() {
                ship.pos = std::array::from_fn(|i| (ship.pos[i] + next[i]) / 2.0);
            }
        }
        self.take_prisoners(def, 2);
        self.colonies.captives.iter_mut().for_each(|c| c.report_at = self.hours);
        self.follow_captives(def, &mut events);
        self.notices.clear();
    }

    /// A transport at home, for a rescue at `to`: one that can get there, if there is one.
    pub fn free_transport(&self, def: &StrategyDef, to: [f32; 2]) -> Option<usize> {
        let free = |k: &usize| self.carries_people(def, *k) && self.craft[*k].away.is_none();
        let all = || (0..self.craft.len()).filter(free);
        all().find(|&k| self.in_reach(def, &[k], to).is_ok()).or_else(|| all().next())
    }

    /// Takes out the transports a battle destroyed (`lost(<class>)` among its `actions`).
    pub(super) fn lose_transports(&mut self, def: &StrategyDef, contact: u32, actions: &[String]) {
        for class in actions.iter().filter_map(|a| a.strip_prefix("lost(")).filter_map(|a| a.strip_suffix(')')) {
            let gone = (0..self.craft.len()).find(|&k| {
                self.carries_people(def, k)
                    && def.hulls[self.craft[k].hull].id == class
                    && self.craft[k].away.is_some_and(|(id, _)| id == contact)
            });
            if let Some(k) = gone {
                self.log(format!("{} was lost with her crew", self.craft[k].name));
                self.remove_craft(k);
            }
        }
    }

    /// Runs campaign actions outside the clock's step: what they announce waits as notices.
    fn act_quietly(&mut self, def: &StrategyDef, actions: &[Action]) {
        let mut events = Vec::new();
        self.apply_actions(def, actions, &mut events);
        self.keep_notices(events);
    }

    /// Keeps the notices among `events` for the screen to show when it is back.
    fn keep_notices(&mut self, events: Vec<Event>) {
        for e in events {
            if let Event::Notice(t, _) = e {
                self.notices.push(t);
            }
        }
    }

    /// Logs `text` and hands it to the player.
    fn tell(&mut self, text: String, kind: NoticeKind, events: &mut Vec<Event>) {
        self.log(text.clone());
        events.push(Event::Notice(text, kind));
    }
}

#[cfg(test)]
mod tests {
    use super::super::PilotState;
    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    /// The sample campaign with settlers and prisoners; `attack` in per cent.
    fn campaign(attack: u32) -> (StrategyDef, Campaign) {
        let text = SAMPLE
            .replace(
                "raids:\n",
                "raids:\n  jail: {mission: m1, faction: enemy, chance: 0%, target: system, stays: 20d}\n",
            )
            .replace("hulls:\n", "hulls:\n  bus: {cost: 100, speed: 700, transport: yes}\n")
            + &format!(
                "star_classes: {{yellow: {{habitable: yes}}}}\n\
                 colony_ships:\n  every: [10d, 12d]\n  speed: 50\n  attack: {attack}%\n  names: [Hope, Dawn]\n  \
                 founded: [\"money(1000)\"]\n  raiders:\n    \
                 - {{mission: m1, loss: 100%, prisoners: [2, 2], lost: [\"money(-500)\"]}}\n\
                 prisoners: {{report: [2d, 3d], rescues: [jail], rescued: [\"money(70)\"], lost: [\"money(-90)\"]}}\n"
            );
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let c = Campaign::new(&d, 0, 5);
        (d, c)
    }

    /// Runs the campaign until `done` or `days` are over; every event on the way.
    fn run(c: &mut Campaign, d: &StrategyDef, days: u32, done: impl Fn(&Campaign) -> bool) -> Vec<Event> {
        let mut events = Vec::new();
        for _ in 0..24 * days {
            if done(c) {
                break;
            }
            events.extend(c.advance(d, 1.0));
        }
        events
    }

    #[test]
    fn a_ship_comes_after_its_time_and_founds_a_colony() {
        let (d, mut c) = campaign(0);
        run(&mut c, &d, 9, |_| false);
        assert!(c.colonies.ships.is_empty(), "not before the tenth day");
        run(&mut c, &d, 4, |c| !c.colonies.ships.is_empty());
        let ship = c.colonies.ships[0].clone();
        assert_eq!(ship.name, "Hope");
        assert!(!c.can_settle(&d, ship.system), "taken");
        let events = run(&mut c, &d, 400, |c| !c.colonies.settled.is_empty());
        assert_eq!(c.colonies.settled, [ship.system]);
        assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t.contains("new colony"))));
    }

    #[test]
    fn an_attacked_ship_waits_and_its_people_are_taken_when_nobody_flies() {
        let (d, mut c) = campaign(100);
        let events = run(&mut c, &d, 400, |c| c.colonies.ships.iter().any(|s| s.held));
        assert!(events.contains(&Event::Colony { ship: 0 }));
        assert_eq!(c.colony_mission(&d, 0).as_deref(), Some("m1"));
        let at = c.colonies.ships[0].pos;
        run(&mut c, &d, 1, |_| false);
        assert_eq!(c.colonies.ships[0].pos, at, "it waits for the answer");
        // The save keeps all of it.
        let text = super::super::save::write(&c, &d, "test", &[]);
        let back = super::super::save::read(&text, &d, &[]).unwrap();
        assert_eq!(back.colonies, c.colonies);
        let money = c.money;
        c.colony_result(&d, 0, None);
        assert!(c.colonies.ships.is_empty());
        assert_eq!((c.money, c.colonies.held()), (money - 500.0, 2));
    }

    #[test]
    fn a_defended_ship_goes_on() {
        let (d, mut c) = campaign(100);
        run(&mut c, &d, 400, |c| c.colonies.ships.iter().any(|s| s.held));
        c.colony_result(&d, 0, Some(true));
        run(&mut c, &d, 400, |c| !c.colonies.settled.is_empty());
        assert_eq!((c.colonies.settled.len(), c.colonies.held()), (1, 0));
    }

    /// A campaign whose prisoners' place is known.
    fn known_prison() -> (StrategyDef, Campaign, u32) {
        let (d, mut c) = campaign(0);
        c.take_prisoners(&d, 3);
        run(&mut c, &d, 4, |c| c.colonies.captives[0].contact.is_some());
        let id = c.colonies.captives[0].contact.expect("reported within three days");
        assert!(c.is_prison(id) && c.contacts.iter().any(|x| x.id == id && x.detected));
        (d, c, id)
    }

    #[test]
    fn prisoners_not_fetched_in_time_are_lost() {
        let (d, mut c, _) = known_prison();
        let events = run(&mut c, &d, 25, |c| c.colonies.captives.is_empty());
        assert_eq!((c.colonies.lost, c.colonies.held()), (3, 0));
        assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t.contains("prisoners are lost"))));
    }

    #[test]
    fn a_grappler_goes_along_without_a_pilot_but_never_alone_and_is_no_transport() {
        let (mut d, mut c, id) = known_prison();
        let fighter = (0..c.craft.len())
            .find(|&k| c.pilots.iter().any(|p| p.craft == Some(k) && p.state == PilotState::Ready))
            .expect("the sample starts with a crewed craft");
        let bus = d.hull("bus").unwrap();
        d.hulls[bus].grappler = true;
        let mut tug = c.craft[fighter].clone();
        (tug.hull, tug.name) = (bus, "Tug".into());
        c.craft.push(tug);
        let k = c.craft.len() - 1;
        assert!(c.is_grappler(&d, k) && !c.carries_people(&d, k));
        assert!(c.intercept(&d, id, &[fighter, k]).unwrap_err().contains("transport"), "it carries nobody");
        let other = c.contacts.iter().find(|x| x.id == id).cloned().map(|mut x| {
            (x.id, x.raid) = (id + 1000, 0);
            x
        });
        c.contacts.push(other.unwrap());
        assert!(c.intercept(&d, id + 1000, &[k]).is_err(), "not alone");
        // Named first, it still flies behind the fighter.
        c.intercept(&d, id + 1000, &[k, fighter]).unwrap();
        assert!(c.craft[k].away.is_some());
        assert_eq!(c.battle_party(&d, id + 1000), [fighter], "and is never the player's");
        assert_eq!(c.grapplers_at(&d, id + 1000), [k]);
        d.max_grapplers = 0;
        assert!(c.grapplers_at(&d, id + 1000).is_empty());
    }

    #[test]
    fn a_rescue_takes_a_transport_and_brings_them_home() {
        let (d, mut c, id) = known_prison();
        let fighter = (0..c.craft.len())
            .find(|&k| c.pilots.iter().any(|p| p.craft == Some(k) && p.state == PilotState::Ready))
            .expect("the sample starts with a crewed craft");
        assert!(c.intercept(&d, id, &[fighter]).unwrap_err().contains("transport"));
        let mut bus = c.craft[fighter].clone();
        bus.hull = d.hull("bus").unwrap();
        bus.name = "Bus".into();
        c.craft.push(bus);
        c.intercept(&d, id, &[fighter]).unwrap();
        let bus = c.craft.len() - 1;
        assert_eq!(c.craft[bus].away.map(|(x, _)| x), Some(id), "it goes along");
        assert_eq!(c.battle_party(&d, id), [fighter], "but is never the player's");
        // Broken off, they are still there.
        c.battle_result(&d, id, "retreat", &[], 0);
        assert!(c.is_prison(id));
        let money = c.money;
        c.battle_result(&d, id, "win", &[], 0);
        assert_eq!((c.colonies.rescued, c.colonies.held(), c.money), (3, 0, money + 70.0));
    }

    #[test]
    fn a_lost_transport_is_gone_and_so_are_the_prisoners() {
        let (d, mut c, id) = known_prison();
        let mut bus = c.craft[0].clone();
        (bus.hull, bus.away) = (d.hull("bus").unwrap(), Some((id, [0.0; 2])));
        c.craft.push(bus);
        let n = c.craft.len();
        c.battle_result(&d, id, "lose", &["lost(bus)".into()], 0);
        assert_eq!((c.craft.len(), c.colonies.lost), (n - 1, 3));
        assert!(!c.contacts.iter().any(|x| x.id == id));
    }

    #[test]
    fn names_and_times_are_checked() {
        let bad = SAMPLE.to_string()
            + "colony_ships: {from: nowhere, founded: [\"dance()\"]}\nprisoners: {rescues: [nope]}\n";
        let (_, errors) = build(&bad);
        for word in ["nowhere", "dance", "nope"] {
            assert!(errors.iter().any(|e| e.contains(word)), "{word}: {errors:?}");
        }
        // An id that would hide a query of the same name.
        let (_, errors) = build(&SAMPLE.replace("station_lost:", "prisoners_lost:"));
        assert!(errors.iter().any(|e| e.contains("hides the campaign query")), "{errors:?}");
    }
}
