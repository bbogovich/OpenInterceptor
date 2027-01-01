//! # Attacks that come over the map: warning, siege and relief
//!
//! With `logistics: {response: …}` an attack on a facility, a convoy, a survey ship or a colony
//! ship is not a battle on the spot. The raiders are a [`Contact`](super::Contact) like any
//! other: they are seen some hours before they arrive, and the player's craft must fly to
//! them. Whatever they reach is worn down hour by hour until help comes or nothing is left.
//!
//! What is attacked holds the contact's number (`raider`), not the other way round: facilities
//! and ships are kept in lists whose places move when one is removed, a contact's number
//! never changes. [`Campaign::prey_of`] looks the other way.
//!
//! Without the key (the original's rules) nothing here happens: see `logistics.rs`.

use super::*;
use crate::content::logistics::{LogisticsDef, Response, Role};

/// What a band of raiders is after: an index into the list that holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prey {
    Facility(usize),
    Convoy(usize),
    Survey(usize),
    Colony(usize),
}

/// How a facility stands, for the map and its card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FacilityState {
    /// Being built: how far, 0 to 1.
    Building(f32),
    /// Raiders are at it now.
    Attacked,
    /// Too damaged to work.
    Disabled,
    /// Working while its damage is mended.
    Repairing,
    /// A mine with nothing left to dig.
    Depleted,
    Working,
}

/// How what was attacked came out of a flown battle: set by whoever flew it, before
/// [`Campaign::battle_result`] takes it. `None`: not known (settled without a battle).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Relief {
    /// The share of a convoy's cargo still aboard.
    pub cargo: Option<f32>,
    /// The hull left, as a fraction.
    pub hull: Option<f32>,
}

fn response(def: &StrategyDef) -> Option<&Response> {
    def.logistics.as_ref()?.response.as_ref()
}

impl Campaign {
    /// What contact `id` is after, if it is a band of raiders with a target of its own.
    pub fn prey_of(&self, id: u32) -> Option<Prey> {
        let l = &self.logistics;
        let is = |r: Option<u32>| r == Some(id);
        (l.facilities.iter().position(|x| is(x.raider)).map(Prey::Facility))
            .or_else(|| l.convoys.iter().position(|x| is(x.raider)).map(Prey::Convoy))
            .or_else(|| l.surveys.iter().position(|x| is(x.raider)).map(Prey::Survey))
            .or_else(|| self.colonies.ships.iter().position(|x| is(x.raider)).map(Prey::Colony))
    }

    /// Where `prey` is, what is left of it (0 to 1) and who is after it.
    fn prey_now(&self, prey: Prey) -> ([f32; 2], f32, Option<u32>) {
        let l = &self.logistics;
        match prey {
            Prey::Facility(f) => {
                let x = &l.facilities[f];
                (self.systems[x.system].pos, x.condition, x.raider)
            }
            Prey::Convoy(v) => (l.convoys[v].pos, l.convoys[v].condition, l.convoys[v].raider),
            Prey::Survey(s) => (l.surveys[s].pos, l.surveys[s].condition, l.surveys[s].raider),
            Prey::Colony(k) => {
                let x = &self.colonies.ships[k];
                (x.pos, x.condition, x.raider)
            }
        }
    }

    /// What is left of `prey`, 0 to 1.
    pub fn prey_left(&self, prey: Prey) -> f32 {
        self.prey_now(prey).1
    }

    /// The fields of `prey` that change under attack: what is left of it, and its raiders.
    fn prey_mut(&mut self, prey: Prey) -> (&mut f32, &mut Option<u32>) {
        // (Two fields of one thing can be lent out together, once the thing itself is.)
        let l = &mut self.logistics;
        match prey {
            Prey::Facility(f) => {
                let x = &mut l.facilities[f];
                (&mut x.condition, &mut x.raider)
            }
            Prey::Convoy(v) => {
                let x = &mut l.convoys[v];
                (&mut x.condition, &mut x.raider)
            }
            Prey::Survey(s) => {
                let x = &mut l.surveys[s];
                (&mut x.condition, &mut x.raider)
            }
            Prey::Colony(k) => {
                let x = &mut self.colonies.ships[k];
                (&mut x.condition, &mut x.raider)
            }
        }
    }

    /// What the player calls `prey`.
    pub fn prey_name(&self, def: &StrategyDef, prey: Prey) -> String {
        let l = &self.logistics;
        match prey {
            Prey::Facility(f) => {
                let x = &l.facilities[f];
                let at = &self.systems[x.system].name;
                match (&def.logistics, &x.site) {
                    // (A corporation's name keeps its capitals.)
                    (Some(d), Some(_)) => format!("the {} at {at}", self.facility_title(d, f)),
                    (Some(d), None) => format!("the {} at {at}", d.facility_types[x.ftype].name.to_lowercase()),
                    (None, _) => format!("the facility at {at}"),
                }
            }
            Prey::Convoy(v) if matches!(l.convoys[v].errand, Some(super::science::Errand::Voyage { .. })) => {
                "the research ship of the scientists".into()
            }
            Prey::Convoy(v) => match (&def.logistics, l.convoys[v].owner) {
                (Some(d), Some(k)) => format!("the {} convoy", d.corporations[k].name),
                _ => match l.convoys[v].carrier {
                    Some(super::haulage::Carrier::Own(_)) => "our supply ship".into(),
                    Some(super::haulage::Carrier::Hired) => "the hired supply ship".into(),
                    None => "the supply convoy".into(),
                },
            },
            Prey::Survey(s) => {
                let v = &l.surveys[s];
                let star = &self.systems[v.system];
                match (v.returning, distance(v.pos, star.pos) < 1.0) {
                    (true, _) => format!("the survey ship coming home from {}", star.name),
                    (false, true) => format!("the survey ship at {}", star.name),
                    (false, false) => format!("the survey ship bound for {}", star.name),
                }
            }
            Prey::Colony(k) => format!("the colony ship {}", self.colonies.ships[k].name),
        }
    }

    /// Whether the raiders `id` have reached what they are after.
    pub fn besieging(&self, id: u32) -> bool {
        let Some(prey) = self.prey_of(id) else { return false };
        let at = self.prey_now(prey).0;
        self.contacts.iter().find(|c| c.id == id).is_some_and(|c| distance(c.pos, at) < 1.0)
    }

    /// The contact `id` falls on `prey`, which stops where it is. Returns that place.
    pub(super) fn take_prey(&mut self, prey: Prey, id: u32) -> [f32; 2] {
        *self.prey_mut(prey).1 = Some(id);
        match prey {
            Prey::Facility(_) => {}
            Prey::Convoy(v) => self.logistics.convoys[v].held = true,
            Prey::Survey(s) => self.logistics.surveys[s].held = true,
            Prey::Colony(k) => self.colonies.ships[k].held = true,
        }
        self.prey_now(prey).0
    }

    /// The raiders `id` and what they are after have reached the same point.
    pub(super) fn meet(&mut self, id: u32, at: [f32; 2]) {
        if let Some(c) = self.contacts.iter_mut().find(|c| c.id == id) {
            (c.pos, c.dest) = (at, at);
        }
    }

    /// The battle at `prey`: the mission flown when help arrives.
    pub(super) fn prey_mission(&self, def: &StrategyDef, prey: Prey) -> Option<String> {
        let l = def.logistics.as_ref()?;
        match prey {
            Prey::Facility(_) => l.strikes.as_ref()?.mission.clone(),
            Prey::Convoy(_) => l.ambush_mission.clone(),
            Prey::Survey(_) => l.survey_mission.clone(),
            Prey::Colony(k) => self.colony_mission(def, k),
        }
    }

    /// What stands in for the mission's protected role in the battle with the raiders `id`,
    /// with the damage it has by now. `None`: they have not reached it (an ordinary battle).
    pub fn prey_stand_in(&self, def: &StrategyDef, id: u32) -> Option<crate::content::mission::StandIn> {
        let prey = self.prey_of(id).filter(|_| self.besieging(id))?;
        let mut s = match prey {
            Prey::Facility(f) => self.strike_stand_in(def, f)?,
            Prey::Survey(_) => self.survey_stand_in(def),
            // As many freighters as fly along with a research ship.
            Prey::Convoy(v) if self.is_voyage(v) => crate::content::mission::StandIn {
                count: Some(1),
                freighters: Some(self.logistics.convoys[v].vessels),
                guards: Some(if self.logistics.convoys[v].escorted { self.logistics.science.rockets } else { 0 }),
                ..Default::default()
            },
            Prey::Convoy(_) | Prey::Colony(_) => Default::default(),
        };
        s.hull = Some(self.prey_now(prey).1.clamp(0.05, 1.0));
        Some(s)
    }

    /// Raiders set out for `prey`, to be at the point `at` in `hours`. They come from the far
    /// side, seen from the player's nearest base, and are on the radar from the start.
    pub(super) fn send_raiders(
        &mut self,
        def: &StrategyDef,
        prey: Prey,
        at: [f32; 2],
        hours: f32,
        events: &mut Vec<Event>,
    ) {
        let Some(r) = response(def) else { return };
        let veiled = def.raids.iter().any(|x| x.id == r.raid && self.veiled(def, &x.faction));
        let instead = def.veil.as_ref().and_then(|v| v.meanwhile.as_ref()).filter(|_| veiled);
        let Some(raid) = def.raids.iter().position(|x| x.id == *instead.unwrap_or(&r.raid)) else { return };
        self.send_band(def, raid, prey, at, hours, events);
    }

    /// [`Campaign::send_raiders`] with raiders of another kind (an index into the raids).
    pub(super) fn send_band(
        &mut self,
        def: &StrategyDef,
        raid: usize,
        prey: Prey,
        at: [f32; 2],
        hours: f32,
        events: &mut Vec<Event>,
    ) {
        let from = self.out_there(def, at, def.raids[raid].speed * hours.max(0.0));
        self.send_from(def, raid, prey, at, from, events);
    }

    /// A point `away` map units from `at`, on the far side from the player's nearest base. On a
    /// map with lanes it is on a lane, and as far off as one flies.
    pub(super) fn out_there(&mut self, def: &StrategyDef, at: [f32; 2], away: f32) -> [f32; 2] {
        let mut spots = self.lane_points(def, at, away);
        if !spots.is_empty() {
            let far =
                |p: &[f32; 2]| (0..self.bases.len()).map(|b| distance(self.base_pos(b), *p)).fold(f32::MAX, f32::min);
            // One of the half that is farther from the player.
            spots.sort_by(|a, b| far(b).total_cmp(&far(a)));
            let n = spots.len().div_ceil(2);
            return spots[((self.roll() * n as f32) as usize).min(n - 1)];
        }
        let bases = (0..self.bases.len()).map(|b| self.base_pos(b));
        let near = bases.min_by(|a, b| distance(*a, at).total_cmp(&distance(*b, at)));
        let out = near.filter(|b| distance(*b, at) > 1.0).map_or(0.0, |b| (at[1] - b[1]).atan2(at[0] - b[0]));
        // (A sixth of a turn to either side at most.)
        let angle = out + (self.roll() - 0.5) * std::f32::consts::TAU / 3.0;
        [at[0] + angle.cos() * away, at[1] + angle.sin() * away]
    }

    /// Raiders set out from `from` for `prey`, which is at `at`. Returns their contact's id.
    pub(super) fn send_from(
        &mut self,
        def: &StrategyDef,
        raid: usize,
        prey: Prey,
        at: [f32; 2],
        from: [f32; 2],
        events: &mut Vec<Event>,
    ) -> u32 {
        let route = self.rival_course(def, from, at);
        let way = super::lanes::length(from, route.iter().copied().chain([at]));
        let hours = way / def.raids[raid].speed.max(1.0);
        let id = self.next_contact;
        self.next_contact += 1;
        self.contacts.push(Contact {
            id,
            raid,
            pos: from,
            dest: at,
            target_base: None,
            detected: true,
            route,
            plan: None,
            piece: None,
            leaves_at: None,
        });
        *self.prey_mut(prey).1 = Some(id);
        if let Some(k) = self.prey_owner(prey) {
            self.logistics.firms.list[k].attacks += 1;
        }
        self.count_activity(def, at, 0);
        let known = self.contact(id).is_none_or(|c| self.course_known(def, c));
        let text = match known {
            true => format!(
                "Contact: {} making for {}, {:.0} hours away",
                def.raids[raid].name,
                self.prey_name(def, prey),
                hours.max(0.0).ceil()
            ),
            false => format!("Contact: {}, on a lane we have not charted", def.raids[raid].name),
        };
        events.push(Event::Sighted { contact: id });
        self.notice(text, NoticeKind::Contact, events);
        id
    }

    /// One slice of every attack: raiders shot down let go of their prey, those that have
    /// arrived wear it down, and what nobody attacks is mended.
    pub(super) fn step_threats(&mut self, def: &StrategyDef, dt: f32, events: &mut Vec<Event>) {
        let (Some(r), Some(l)) = (response(def), def.logistics.as_ref()) else { return };
        // From the back of each list: a loss moves only those already seen to. Facilities come
        // last, because one that is lost takes the convoys bound for it with it.
        let of = |n: usize, f: fn(usize) -> Prey| (0..n).rev().map(f);
        let all: Vec<Prey> = of(self.logistics.convoys.len(), Prey::Convoy)
            .chain(of(self.logistics.surveys.len(), Prey::Survey))
            .chain(of(self.colonies.ships.len(), Prey::Colony))
            .chain(of(self.logistics.facilities.len(), Prey::Facility))
            .collect();
        for prey in all {
            let (at, condition, raider) = self.prey_now(prey);
            let Some(id) = raider else {
                if let Prey::Facility(f) = prey {
                    self.mend_facility(l, r, f, dt);
                }
                continue;
            };
            let Some(contact) = self.contacts.iter().find(|c| c.id == id) else {
                self.let_go(prey);
                continue;
            };
            // On their way still, or busy with the player's craft.
            if distance(contact.pos, at) >= 1.0 || self.fighting(id) {
                continue;
            }
            let guard = match prey {
                Prey::Convoy(v) => logistics::hired_factor(l, self.logistics.convoys[v].escorted),
                Prey::Facility(f) => {
                    let (won, factor) = self.site_defends(def, f, dt);
                    if won {
                        self.contacts.retain(|c| c.id != id);
                        let text = format!("The fighters of {} have driven the raiders off", self.prey_name(def, prey));
                        self.notice(text, NoticeKind::Contact, events);
                        self.let_go(prey);
                        continue;
                    }
                    factor
                }
                _ => 1.0,
            };
            if let Prey::Convoy(v) = prey {
                if self.escorts_win(def, v, dt) {
                    self.contacts.retain(|c| c.id != id);
                    let text = format!("The rockets of {} have driven the raiders off", self.prey_name(def, prey));
                    self.notice(text, NoticeKind::Contact, events);
                    self.let_go(prey);
                    continue;
                }
            }
            let left = condition - r.wear * guard * self.unguarded(def, at) * dt;
            *self.prey_mut(prey).0 = left.max(0.0);
            // Nobody builds under fire.
            if let Prey::Facility(f) = prey {
                let x = &mut self.logistics.facilities[f];
                if x.ready_at > self.hours {
                    x.ready_at += dt as f64;
                }
            }
            if left <= 0.0 {
                let text = match prey {
                    Prey::Facility(f) if self.is_science(def, f) => self.overrun(def, f, id),
                    _ => self.destroy_prey(def, prey, true),
                };
                // (Raiders have what they came for. A visitor came for something else.)
                let stays = self.is_visitor(id);
                self.contacts.retain(|c| c.id != id || stays);
                if let Some(text) = text {
                    self.notice(text, NoticeKind::Damage, events);
                }
            }
        }
    }

    /// Mends facility `f` a little, for its share of the money.
    fn mend_facility(&mut self, l: &LogisticsDef, r: &Response, f: usize, dt: f32) {
        let x = &mut self.logistics.facilities[f];
        if x.condition >= 1.0 {
            return;
        }
        let done = (r.repair / 24.0 * dt).min(1.0 - x.condition);
        x.condition += done;
        let cost = (done * r.repair_cost * l.facility_types[x.ftype].cost) as f64;
        // Whoever owns it pays.
        if let Some(s) = &x.site {
            self.logistics.firms.list[s.owner].money -= cost;
            return;
        }
        self.money -= cost;
        self.this_month.spent += cost;
    }

    /// The raiders are gone: what they were after is free, and goes on with what it did.
    pub(super) fn let_go(&mut self, prey: Prey) {
        *self.prey_mut(prey).1 = None;
        match prey {
            Prey::Facility(_) => {}
            Prey::Convoy(v) => {
                let x = &mut self.logistics.convoys[v];
                (x.held, x.ambush_in) = (false, None);
            }
            Prey::Survey(s) => {
                let x = &mut self.logistics.surveys[s];
                (x.held, x.attacked, x.ambush_in) = (false, false, None);
            }
            Prey::Colony(k) => {
                let x = &mut self.colonies.ships[k];
                (x.held, x.attack) = (false, None);
            }
        }
    }

    /// `prey` is lost, `alone` when nobody fought for it. Returns what to tell the player,
    /// unless they have been told.
    fn destroy_prey(&mut self, def: &StrategyDef, prey: Prey, alone: bool) -> Option<String> {
        let name = self.prey_name(def, prey);
        let by = match self.prey_now(prey).2 {
            Some(id) if self.is_visitor(id) => "a craft of unknown make",
            _ => "raiders",
        };
        if let (Some(k), Some(l)) = (self.prey_owner(prey), &def.logistics) {
            self.move_corp(def, k, l.trade.lost);
        }
        match prey {
            // (The scientists rebuild theirs.)
            Prey::Facility(f) if self.is_science(def, f) => self.ruin_station(def, f),
            Prey::Facility(f) => self.remove_facility(f),
            Prey::Convoy(v) => {
                let gone = self.logistics.convoys.remove(v);
                self.carrier_lost(gone.carrier);
                self.logistics.stats.vessels_lost += gone.vessels;
                self.voyage_lost(&gone);
            }
            Prey::Survey(s) => {
                self.logistics.surveys.remove(s);
                self.logistics.stats.surveys_lost += 1;
            }
            Prey::Colony(k) => {
                self.settle_colony(def, k, Some(false), alone);
                return None;
            }
        }
        Some(format!("Lost: {name}, destroyed by {by}"))
    }

    /// A battle with the raiders `id` is over ([`Campaign::battle_result`] calls this before it
    /// takes the contact off the map).
    pub(super) fn relieve(&mut self, def: &StrategyDef, id: u32, result: &str) {
        let relief = std::mem::take(&mut self.relief);
        let Some(prey) = self.prey_of(id) else { return };
        if let ("win", Some(k), Some(l)) = (result, self.prey_owner(prey), &def.logistics) {
            self.move_corp(def, k, l.trade.defended);
        }
        // Met on the way: a win removes the contact, and the next slice lets the prey go.
        if !self.besieging(id) {
            return;
        }
        self.fought_for_science(def, prey);
        match result {
            "win" | "draw" => {
                if let Some(h) = relief.hull {
                    let c = self.prey_mut(prey).0;
                    *c = h.clamp(0.05, 1.0);
                }
                if let (Prey::Convoy(v), Some(share)) = (prey, relief.cargo) {
                    let cargo = &mut self.logistics.convoys[v].cargo;
                    cargo.iter_mut().for_each(|(_, a)| *a *= share.clamp(0.0, 1.0));
                }
                self.let_go(prey);
            }
            "lose" => {
                if let Some(text) = self.destroy_prey(def, prey, false) {
                    self.log(text.clone());
                    self.notices.push(text);
                }
                let stays = self.is_visitor(id);
                self.contacts.retain(|c| c.id != id || stays);
            }
            // Broken off: they go on with what they were doing.
            _ => {}
        }
    }

    /// Whether facility `f` can do its work: built, and not too damaged.
    pub fn facility_works(&self, l: &LogisticsDef, f: usize) -> bool {
        let x = &self.logistics.facilities[f];
        let least = l.response.as_ref().map_or(0.0, |r| r.disabled);
        x.ready_at <= self.hours && x.condition >= least
    }

    /// How facility `f` stands.
    pub fn facility_state(&self, l: &LogisticsDef, f: usize) -> FacilityState {
        let x = &self.logistics.facilities[f];
        if x.raider.is_some_and(|id| self.besieging(id)) {
            return FacilityState::Attacked;
        }
        if x.ready_at > self.hours {
            let time = (l.facility_types[x.ftype].time as f64).max(1e-6);
            return FacilityState::Building((1.0 - (x.ready_at - self.hours) / time).clamp(0.0, 1.0) as f32);
        }
        if !self.facility_works(l, f) {
            return FacilityState::Disabled;
        }
        let dug = self
            .logistics
            .reserves
            .get(x.system)
            .is_some_and(|r| !r.is_empty() && r.iter().all(|d| d.is_some_and(|v| v <= 0.0)));
        if l.facility_types[x.ftype].role == Role::Mining && dug {
            return FacilityState::Depleted;
        }
        match x.condition < 0.999 {
            true => FacilityState::Repairing,
            false => FacilityState::Working,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::logistics::Dest;
    use crate::content::strategy::tests::{build, SAMPLE};

    const MORE: &str = "
resources: {iron: {name: Iron}}
facility_types: {mine: {name: Mine, role: mining, cost: 1000, time: 10h}}
logistics: {ambush_chance: 0%, survey_attack_chance: 0%, response: {raid: band, warning: 4h, wear: 10%, disabled: 50%, repair: 24%, repair_cost: 50%}}
";

    /// A campaign with a finished mine at its second system, and the raid the attackers are.
    fn mine() -> (StrategyDef, Campaign) {
        let (d, errors) = build(&(SAMPLE.to_string() + MORE));
        assert!(errors.is_empty(), "{errors:?}");
        let mut d = d.unwrap();
        let mut band = d.raids[0].clone();
        (band.id, band.chance, band.speed) = ("band".into(), 0.0, 100.0);
        d.raids = vec![band];
        let mut c = Campaign::new(&d, 0, 5);
        c.logistics.surveyed[1] = true;
        c.logistics.facilities.push(super::super::logistics::Facility {
            system: 1,
            ..super::super::logistics::Facility::new(0, 1, 0.0, None)
        });
        (d, c)
    }

    fn attack(d: &StrategyDef, c: &mut Campaign) -> u32 {
        let at = c.systems[1].pos;
        c.send_raiders(d, Prey::Facility(0), at, 4.0, &mut Vec::new());
        c.logistics.facilities[0].raider.expect("under way")
    }

    fn run(c: &mut Campaign, d: &StrategyDef, hours: f64) {
        let end = c.hours + hours;
        while c.hours < end {
            c.advance(d, end - c.hours);
        }
    }

    #[test]
    fn raiders_are_seen_first_then_wear_down_what_they_reach() {
        let (d, mut c) = mine();
        let l = d.logistics.as_ref().unwrap();
        let id = attack(&d, &mut c);
        assert!(c.contacts.iter().any(|k| k.id == id && k.detected), "on the radar at once");
        assert_eq!(c.prey_of(id), Some(Prey::Facility(0)));
        run(&mut c, &d, 3.0);
        assert!(!c.besieging(id), "still on their way");
        assert_eq!((c.logistics.facilities[0].condition, c.facility_state(l, 0)), (1.0, FacilityState::Working));
        run(&mut c, &d, 5.0);
        let left = c.logistics.facilities[0].condition;
        assert!(c.besieging(id) && (0.4..0.95).contains(&left), "{left}");
        assert_eq!(c.facility_state(l, 0), FacilityState::Attacked);
        // Nobody comes: it is lost, and its raiders leave the map.
        run(&mut c, &d, 12.0);
        assert!(c.logistics.facilities.is_empty() && c.contacts.iter().all(|k| k.id != id));
    }

    /// With `attacks_per_day` a survey ship is caught between the stars, waits there while it is
    /// worn down, and flies on once its raiders are gone.
    #[test]
    fn a_survey_ship_is_caught_on_the_way_and_flies_on_when_relieved() {
        let more = MORE
            .replace("survey_attack_chance: 0%", "survey_attack_chance: 100%, attacks_per_day: yes, survey_speed: 5");
        let (d, errors) = build(&(SAMPLE.to_string() + &more));
        assert!(errors.is_empty(), "{errors:?}");
        let mut d = d.unwrap();
        let mut band = d.raids[0].clone();
        (band.id, band.chance, band.speed) = ("band".into(), 0.0, 100.0);
        d.raids = vec![band];
        let mut c = Campaign::new(&d, 0, 5);
        let (from, to) = (c.base_pos(0), c.systems[1].pos);
        c.logistics.surveys.clear();
        c.survey(&d, 0, 1).unwrap();
        let until = c.logistics.surveys[0].ambush_in.expect("caught on the way");
        assert!(until < distance(from, to), "before it is there");
        let mut hours = 0.0;
        while !c.logistics.surveys[0].held {
            run(&mut c, &d, 1.0);
            hours += 1.0;
            assert!(hours < 1000.0, "never caught");
        }
        let at = c.logistics.surveys[0].pos;
        assert!((distance(from, at) - until).abs() < 1.0 && distance(at, to) > 1.0, "between the stars: {at:?}");
        let id = c.logistics.surveys[0].raider.expect("by raiders seen on the map");
        assert!(c.besieging(id));
        assert_eq!(c.logistics.stats.surveys_attacked, 1);
        // Relief: the raiders are gone, and it goes on to its star and reports.
        c.contacts.retain(|k| k.id != id);
        run(&mut c, &d, 1.0);
        assert!(!c.logistics.surveys[0].held && !c.logistics.surveys[0].attacked);
        run(&mut c, &d, (distance(from, to) / 5.0) as f64 + 2.0);
        assert!(c.logistics.surveyed[1], "it did its work after all");
        assert_eq!(c.logistics.stats.surveys_attacked, 1, "and was attacked once");
    }

    /// A facility that is lost takes the convoys bound for it with it, in the same slice.
    #[test]
    fn a_facility_is_lost_while_convoys_are_on_their_way_to_it() {
        let (d, mut c) = mine();
        attack(&d, &mut c);
        run(&mut c, &d, 5.0);
        let far = [9.0e6, 0.0];
        for to in [Dest::Facility(0), Dest::Base(0), Dest::Facility(0)] {
            c.logistics.convoys.push(super::super::logistics::Convoy {
                cargo: vec![("iron".into(), 5.0)],
                to,
                pos: far,
                route: vec![[0.0, 0.0]],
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
        }
        run(&mut c, &d, 12.0);
        assert!(c.logistics.facilities.is_empty());
        assert_eq!(c.logistics.convoys.len(), 1, "the one for the base flies on");
    }

    #[test]
    fn help_that_wins_keeps_the_damage_and_it_is_mended_for_money() {
        let (d, mut c) = mine();
        let l = d.logistics.as_ref().unwrap();
        let id = attack(&d, &mut c);
        run(&mut c, &d, 6.0);
        let s = c.prey_stand_in(&d, id).map(|s| s.hull.unwrap());
        assert!(s.is_none_or(|h| h < 1.0), "it stands in the battle as damaged as it is");
        c.relief.hull = Some(0.3);
        c.battle_result(&d, id, "win", &[], 2);
        let f = &c.logistics.facilities[0];
        assert_eq!((f.condition, f.raider), (0.3, None));
        assert_eq!(c.facility_state(l, 0), FacilityState::Disabled);
        assert!(!c.facility_works(l, 0));
        let money = c.money;
        run(&mut c, &d, 25.0);
        assert_eq!(c.facility_state(l, 0), FacilityState::Repairing, "a day mends a quarter");
        assert!(c.money < money);
    }

    #[test]
    fn a_lost_battle_loses_it_and_a_broken_off_one_changes_nothing() {
        let (d, mut c) = mine();
        let id = attack(&d, &mut c);
        run(&mut c, &d, 6.0);
        c.battle_result(&d, id, "retreat", &[], 0);
        assert_eq!(c.prey_of(id), Some(Prey::Facility(0)), "the raiders go on");
        c.battle_result(&d, id, "lose", &[], 0);
        assert!(c.logistics.facilities.is_empty());
        assert!(c.contacts.iter().all(|k| k.id != id), "and have done what they came for");
    }

    #[test]
    fn raiders_beaten_on_their_way_never_touch_it() {
        let (d, mut c) = mine();
        let id = attack(&d, &mut c);
        run(&mut c, &d, 1.0);
        c.battle_result(&d, id, "win", &[], 2);
        run(&mut c, &d, 1.0);
        let f = &c.logistics.facilities[0];
        assert_eq!((f.condition, f.raider), (1.0, None));
    }

    #[test]
    fn damage_and_raiders_are_saved() {
        let (d, mut c) = mine();
        attack(&d, &mut c);
        run(&mut c, &d, 6.0);
        let text = crate::campaign::save::write(&c, &d, "sample", &[]);
        let r = crate::campaign::save::read(&text, &d, &[]).unwrap();
        let (a, b) = (&c.logistics.facilities[0], &r.logistics.facilities[0]);
        assert!((a.condition - b.condition).abs() < 1e-3 && a.raider == b.raider);
        // A map that has grown since the save gains its new stars at the end.
        let mut more = d.clone();
        let mut s = more.map.systems[0].clone();
        (s.id, s.pos) = ("far".into(), [9000.0, 9000.0]);
        more.map.systems.push(s);
        if let Some(l) = &mut more.logistics {
            l.systems.push(Default::default());
        }
        let r = crate::campaign::save::read(&text, &more, &[]).unwrap();
        assert_eq!(r.systems.len(), c.systems.len() + 1);
        assert!(!r.logistics.surveyed.last().unwrap());
    }
}
