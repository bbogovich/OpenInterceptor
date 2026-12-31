//! # Craft under way: endurance, patrols, and what they see
//!
//! The rules are `content::strategy`'s `launch:`. A squadron leaves with fuel for so many
//! hours, watches the space around it as it flies, and can be told to patrol a point instead
//! of flying against a contact. When its time is up it turns for home, slower.
//!
//! A patrol has no contact to fly to, so its craft share a number of their own: a fresh one
//! from the contacts' counter, which no contact will ever bear. Everything that asks "who
//! flies together?" by that number works for patrols too.

use super::{distance, Campaign, Event, NoticeKind, PilotState};
use crate::content::strategy::{StrategyDef, Travel};

impl Campaign {
    /// How long craft `k` can fly, in hours: the best of what it carries, else the
    /// campaign's `launch.endurance` (`None`: for ever).
    pub fn endurance(&self, def: &StrategyDef, k: usize) -> Option<f32> {
        let least = def.flights.endurance?.max(def.hulls[self.craft[k].hull].endurance);
        let fitted = self.craft[k].fit.iter().map(|(_, i)| def.items[*i].endurance);
        Some(fitted.fold(least, f32::max))
    }

    /// How many systems from its base craft `k` can be sent: the best of what it carries, else
    /// the campaign's `launch.range` (`None`: anywhere). Only a map with lanes counts systems.
    pub fn reach(&self, def: &StrategyDef, k: usize) -> Option<u32> {
        let own = def.hulls[self.craft[k].hull].range;
        let least = def.flights.range.filter(|_| def.map.travel == Travel::Lanes)?.max(own);
        let fitted = self.craft[k].fit.iter().map(|(_, i)| def.items[*i].range);
        Some(fitted.fold(least, u32::max))
    }

    /// How many systems craft `k`'s base is from the one nearest `to`, along the lanes.
    fn systems_to(&self, def: &StrategyDef, k: usize, to: [f32; 2]) -> u32 {
        let home = self.nearest_system(self.base_pos(self.craft[k].base));
        self.own_route(def, home, self.nearest_system(to)).len() as u32
    }

    /// The hours craft `k` needs from the point `from` to `to`, with fuel to burn.
    fn hours_between(&self, def: &StrategyDef, k: usize, from: [f32; 2], to: [f32; 2]) -> f32 {
        self.way_between(def, self.needs_no_lanes(def, k), from, to) / self.craft_speed(def, k).max(1.0)
    }

    /// Whether craft `k` has the fuel to fly to `to` and then home (`launch.round_trip`).
    fn there_and_back(&self, def: &StrategyDef, k: usize, to: [f32; 2]) -> Result<(), String> {
        if !def.flights.round_trip {
            return Ok(());
        }
        let c = &self.craft[k];
        let home = self.base_pos(c.base);
        // One that is out has what it has left; one in its hangar leaves with full tanks.
        let (from, fuel) = match c.away {
            Some((_, pos)) => (pos, c.fuel),
            None => (home, self.endurance(def, k)),
        };
        let Some(fuel) = fuel else { return Ok(()) };
        let need = self.hours_between(def, k, from, to) + self.hours_between(def, k, to, home);
        if need <= fuel {
            return Ok(());
        }
        Err(format!("too far: {need:.0} hours there and back, and {} has fuel for {fuel:.0}", c.name))
    }

    /// Whether every craft of `squad` can be sent to `to`; if not, why the first cannot.
    pub(super) fn in_reach(&self, def: &StrategyDef, squad: &[usize], to: [f32; 2]) -> Result<(), String> {
        let straight = self.flies_straight(def, squad);
        for &k in squad {
            let from = self.craft[k].away.map_or(self.base_pos(self.craft[k].base), |(_, pos)| pos);
            if !straight {
                self.can_reach(def, from, to)?;
            }
            self.there_and_back(def, k, to)?;
            let Some(reach) = self.reach(def, k).filter(|_| !straight) else { continue };
            let far = self.systems_to(def, k, to);
            if far > reach {
                let name = &self.craft[k].name;
                return Err(format!("too far: {far} systems from base, and {name}'s engine reaches {reach}"));
            }
        }
        Ok(())
    }

    /// How far craft `k` sees while it is out.
    pub fn craft_range(&self, def: &StrategyDef, k: usize) -> f32 {
        self.craft[k].fit.iter().map(|(_, i)| def.items[*i].sensors).fold(def.flights.sensors, f32::max)
    }

    /// The squadrons that are out: their craft, leader first, and where they are.
    pub fn squadrons_out(&self) -> Vec<(Vec<usize>, [f32; 2])> {
        let mut out: Vec<(Vec<usize>, [f32; 2])> = Vec::new();
        for (k, cr) in self.craft.iter().enumerate() {
            let Some((id, pos)) = cr.away else { continue };
            // Together are those from one base, on one errand, at one place.
            let same = |(list, at): &&mut (Vec<usize>, [f32; 2])| {
                let lead = &self.craft[list[0]];
                *at == pos && lead.base == cr.base && lead.away.is_some_and(|(other, _)| other == id)
            };
            match out.iter_mut().find(same) {
                Some((list, _)) => list.push(k),
                None => out.push((vec![k], pos)),
            }
        }
        out
    }

    /// The points craft `k` still flies through: the systems on its lanes, then its target
    /// (the contact, the post it watches, or home). Empty in its hangar.
    pub fn way_ahead(&self, def: &StrategyDef, k: usize) -> Vec<[f32; 2]> {
        let Some((cr, (id, pos))) = self.craft.get(k).and_then(|c| Some((c, c.away?))) else { return Vec::new() };
        let contact = self.contacts.iter().find(|x| x.id == id);
        // (No line leads to one that is out of sight.)
        if contact.is_some_and(|x| self.out_of_sight(def, x)) {
            return cr.route.clone();
        }
        let contact = contact.map(|x| x.pos);
        // What is after a contact that is on no lane before it goes only as far as its last star.
        let last = cr.route.last().copied().unwrap_or(pos);
        let straight = || self.flies_straight(def, &self.squadron(k));
        if contact.is_some_and(|at| !self.straight_on(def, last, at) && !straight()) {
            return cr.route.clone();
        }
        let end = match cr.patrol.filter(|_| id != u32::MAX) {
            Some(post) => post,
            None => contact.unwrap_or_else(|| self.base_pos(cr.base)),
        };
        cr.route.iter().copied().chain(std::iter::once(end)).collect()
    }

    /// Whether a craft that is out sees the point `at`.
    pub(super) fn craft_see(&self, def: &StrategyDef, at: [f32; 2]) -> bool {
        (0..self.craft.len())
            .any(|k| self.craft[k].away.is_some_and(|(_, pos)| distance(pos, at) <= self.craft_range(def, k)))
    }

    /// Fills the squadron flying as `id`: it stays together, so all have the time of the craft
    /// that has least.
    pub(super) fn fuel_up(&mut self, def: &StrategyDef, id: u32) {
        let squad = self.sent_to(id);
        // (`reduce` keeps `None`, no limit, only when the campaign has none at all.)
        let fuel = squad.iter().filter_map(|&k| self.endurance(def, k)).reduce(f32::min);
        for k in squad {
            self.craft[k].fuel = fuel;
        }
    }

    /// The share of its speed craft `k` has: less with empty tanks.
    pub(super) fn fuel_factor(&self, def: &StrategyDef, k: usize) -> f32 {
        match self.craft[k].fuel {
            Some(h) if h <= 0.0 => def.flights.empty_speed,
            _ => 1.0,
        }
    }

    /// Takes `dt` hours of fuel from the squadrons on their way out or on patrol, and sends
    /// home those that have none left. One that is in battle, or about to be, burns nothing.
    pub(super) fn burn_fuel(&mut self, def: &StrategyDef, dt: f64, events: &mut Vec<Event>) {
        let mut empty: Vec<usize> = Vec::new();
        // Of those: the ones their contact has led too far.
        let mut led: Vec<usize> = Vec::new();
        for k in 0..self.craft.len() {
            let Some((id, _)) = self.craft[k].away else { continue };
            if id == u32::MAX || self.fighting(id) || events.contains(&Event::Battle { contact: id }) {
                continue;
            }
            // What it follows may lead it on: one system past its reach it gives up the chase.
            // (Measured to where it is sent: raiders are met at their target, however far off they
            // still are.)
            let prey = self.contacts.iter().find(|x| x.id == id).map(|x| self.meeting_point(def, x));
            let led_off =
                prey.is_some_and(|at| self.reach(def, k).is_some_and(|r| self.systems_to(def, k, at) > r + 1));
            if led_off {
                led.push(k);
                empty.push(k);
                continue;
            }
            let Some(left) = self.craft[k].fuel.as_mut() else { continue };
            *left = (*left - dt as f32).max(0.0);
            let left = *left;
            // With `round_trip` it turns while it still has enough for the way home.
            let pos = self.craft[k].away.map_or([0.0; 2], |(_, pos)| pos);
            let keep = match def.flights.round_trip {
                true => self.hours_between(def, k, pos, self.base_pos(self.craft[k].base)),
                false => 0.0,
            };
            if left <= keep {
                empty.push(k);
            }
        }
        for k in empty {
            // (An earlier one of its squadron may have turned it already.)
            let Some((id, _)) = self.craft[k].away.filter(|(id, _)| *id != u32::MAX) else { continue };
            let name = self.craft[k].name.clone();
            let squad = self.squadron(k);
            let others = squad.len() - 1;
            let dry = self.craft[k].fuel.is_some_and(|h| h <= 0.0);
            let low = def.flights.round_trip && !led.contains(&k);
            for j in squad {
                let home = self.base_pos(self.craft[j].base);
                if dry {
                    self.craft[j].fuel = Some(0.0);
                }
                self.turn(def, j, u32::MAX, home);
            }
            self.drop_empty_assault(id);
            let who = if others == 0 { name } else { format!("{name} and {others} more") };
            let why = match (dry, low) {
                (true, _) => "out of fuel",
                (_, true) => "fuel for the way home and no more",
                _ => "the contact is out of range",
            };
            self.notice(format!("{who}: {why}, returning to base"), NoticeKind::Report, events);
        }
    }

    /// Whether craft `k` can be given orders in flight: it has fuel, and its base can reach it.
    pub fn can_order(&self, def: &StrategyDef, k: usize) -> Result<(), String> {
        let c = self.craft.get(k).ok_or("no such craft")?;
        if c.adrift {
            return Err("it has no engine and is being towed home".into());
        }
        if c.fuel.is_some_and(|h| h <= 0.0) {
            return Err("it is out of fuel and must return to base".into());
        }
        let Some(group) = &def.flights.orders_need else { return Ok(()) };
        let base = &self.bases[c.base];
        if base.modules.iter().any(|m| &def.modules[m.module].group == group && m.working(self.hours)) {
            return Ok(());
        }
        let name = def.modules.iter().find(|m| &m.group == group).map_or(group.as_str(), |m| m.name.as_str());
        Err(format!("{} needs a working {name} module to reach it", base.name))
    }

    /// Sends craft from their bases to patrol the point `to`.
    pub fn patrol(&mut self, def: &StrategyDef, craft: &[usize], to: [f32; 2]) -> Result<(), String> {
        let ready = |k: &usize| {
            self.craft.get(*k).is_some_and(|c| c.away.is_none() && !c.adrift)
                && self.pilots.iter().any(|p| p.craft == Some(*k) && p.state == PilotState::Ready)
        };
        let squad: Vec<usize> = craft.iter().copied().filter(ready).collect();
        let first = *squad.first().ok_or("no ready craft with a pilot")?;
        let straight = self.flies_straight(def, &squad);
        let to = self.post(def, straight, to);
        self.in_reach(def, &squad, to)?;
        self.count_activity(def, self.base_pos(self.craft[first].base), 1);
        let id = self.new_flight();
        for &k in &squad {
            let home = self.base_pos(self.craft[k].base);
            self.craft[k].away = Some((id, home));
            self.craft[k].patrol = Some(to);
            self.craft[k].leads = k == first;
            // On a lane map, by the stars on the way.
            self.craft[k].route = self.course(def, straight, home, to);
        }
        self.fuel_up(def, id);
        Ok(())
    }

    /// Orders craft `k`'s squadron to patrol the point `to` (`None`: where it is now).
    pub fn patrol_from_here(&mut self, def: &StrategyDef, k: usize, to: Option<[f32; 2]>) -> Result<(), String> {
        let (squad, old) = self.at_large(k)?;
        self.can_order(def, k)?;
        let to = to.map(|p| self.post(def, self.flies_straight(def, &squad), p));
        if let Some(to) = to {
            self.in_reach(def, &squad, to)?;
        }
        let id = self.new_flight();
        for j in squad {
            let Some((_, pos)) = self.craft[j].away else { continue };
            let post = to.unwrap_or(pos);
            self.turn(def, j, id, post);
            if to.is_none() {
                self.craft[j].route.clear();
            }
            self.craft[j].patrol = Some(post);
        }
        self.drop_empty_assault(old);
        Ok(())
    }

    /// A number for a squadron that flies against no contact.
    pub(super) fn new_flight(&mut self) -> u32 {
        let id = self.next_contact;
        self.next_contact += 1;
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    /// The sample campaign with ten hours of fuel and craft that see 300 units.
    fn flying(extra: &str) -> (StrategyDef, Campaign) {
        let (d, errors) =
            build(&format!("{SAMPLE}\nlaunch: {{endurance: 10h, empty_speed: 50%, sensors: 300{extra}}}\n"));
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 1);
        c.contacts.clear();
        let free = c.pilots.iter().position(|p| p.state == PilotState::Ready).expect("a pilot");
        c.assign(free, Some(0));
        (d, c)
    }

    #[test]
    fn a_patrol_goes_out_watches_and_turns_back_when_its_fuel_is_gone() {
        let (d, mut c) = flying("");
        let home = c.base_pos(c.craft[0].base);
        let post = [home[0] + 100.0, home[1]];
        c.patrol(&d, &[0], post).unwrap();
        assert!(c.patrol(&d, &[0], post).is_err(), "it is out already");
        assert_eq!(c.craft[0].fuel, Some(10.0));
        let mut said = Vec::new();
        for _ in 0..9 {
            c.step(&d, 1.0, &mut said);
        }
        assert_eq!(c.craft[0].away.map(|(_, p)| p), Some(post), "on station");
        assert!(c.craft_see(&d, [post[0] + 299.0, post[1]]) && !c.craft_see(&d, [post[0] + 301.0, post[1]]));
        c.step(&d, 1.0, &mut said);
        assert_eq!(c.craft[0].away.map(|(id, _)| id), Some(u32::MAX), "homeward");
        assert!(said.iter().any(|e| matches!(e, Event::Notice(t, _) if t.contains("out of fuel"))));
        assert!(c.can_order(&d, 0).unwrap_err().contains("fuel"));
        assert_eq!(c.fuel_factor(&d, 0), 0.5);
        for _ in 0..24 {
            c.step(&d, 1.0, &mut said);
        }
        assert_eq!((c.craft[0].away, c.craft[0].patrol), (None, None), "home");
        c.patrol(&d, &[0], post).unwrap();
        assert_eq!(c.craft[0].fuel, Some(10.0), "refuelled");
    }

    /// The default campaign: a craft goes where its fuel takes it there and back, a better
    /// engine takes it farther, and it turns home in time.
    #[test]
    fn fuel_decides_how_far_a_craft_can_be_sent() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        });
        let rules = content.unwrap().rules;
        let d = rules.strategy.as_ref().unwrap();
        let mut c = Campaign::new(d, 0, 1);
        c.charted = (0..d.map.lanes.len()).collect();
        c.contacts.clear();
        let home = c.base_pos(0);
        let tank = |c: &Campaign, k: usize| c.endurance(d, k).unwrap();
        let trip = |c: &Campaign, s: usize| 2.0 * c.hours_between(d, 0, home, c.systems[s].pos);
        assert_eq!(c.craft_speed(d, 0), c.craft_speed(d, 1), "two of a kind");
        c.craft[1].fit.push(("engine".into(), d.item("cosmium_motor").unwrap()));
        assert!(tank(&c, 1) > tank(&c, 0));
        let find = |c: &Campaign, lo: f32, hi: f32| {
            let fits = |&s: &usize| !c.systems[s].hidden && trip(c, s) > lo && trip(c, s) <= hi;
            c.systems[(0..c.systems.len()).find(fits).expect("the map is wide enough")].pos
        };
        let (near, beyond) = (find(&c, 1.0, tank(&c, 0)), find(&c, tank(&c, 0), tank(&c, 1)));
        let why = c.patrol(d, &[0], beyond).unwrap_err();
        assert!(why.contains("there and back") && why.contains("fuel for 18"), "{why}");
        assert!(c.craft[0].away.is_none(), "it stays in its hangar");
        assert!(c.patrol(d, &[0, 1], beyond).is_err(), "the squadron goes no farther than its shortest legs");
        c.patrol(d, &[1], beyond).unwrap();
        c.patrol(d, &[0], near).unwrap();
        // It watches its point as long as it can, and is home before the tanks are dry.
        let (mut said, mut reached) = (Vec::new(), false);
        while c.craft[0].away.is_some() {
            c.step(d, 0.25, &mut said);
            c.contacts.clear();
            reached |= c.craft[0].away.is_some_and(|(_, p)| p == near);
            assert!(c.craft[0].fuel.is_none_or(|f| f > 0.0), "never dry");
            assert!(c.hours < 40.0, "it comes home");
        }
        assert!(reached && c.hours <= tank(&c, 0) as f64 + 0.5, "{}", c.hours);
    }

    /// Craft are sent to where the raiders are going, so it does not matter how far off those
    /// still are: a squadron must not turn round at once because of it.
    #[test]
    fn a_squadron_sent_to_meet_raiders_flies_on_while_they_are_far_off() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        });
        let rules = content.unwrap().rules;
        let d = rules.strategy.as_ref().unwrap();
        let mut c = Campaign::new(d, 0, 1);
        let home = c.nearest_system(c.base_pos(0));
        let steps = |c: &Campaign, s: usize| c.lane_route(d, home, s).len();
        let near = (0..c.logistics.facilities.len())
            .find(|&f| (1..=3).contains(&steps(&c, c.logistics.facilities[f].system)))
            .expect("a site in reach");
        let at = c.systems[c.logistics.facilities[near].system].pos;
        c.send_raiders(d, crate::campaign::threats::Prey::Facility(near), at, 40.0, &mut Vec::new());
        let id = c.logistics.facilities[near].raider.unwrap();
        let far = (0..c.systems.len()).find(|&s| steps(&c, s) >= 6).expect("the map is wide enough");
        let pos = c.systems[far].pos;
        c.contacts.iter_mut().find(|x| x.id == id).unwrap().pos = pos;
        c.intercept(d, id, &[0]).unwrap();
        c.burn_fuel(d, 0.5, &mut Vec::new());
        assert_eq!(c.craft[0].away.map(|(to, _)| to), Some(id), "still on its way");
    }

    #[test]
    fn a_save_keeps_the_patrol_and_its_fuel() {
        let (d, mut c) = flying("");
        let home = c.base_pos(c.craft[0].base);
        c.patrol(&d, &[0], [home[0] + 5000.0, home[1]]).unwrap();
        c.step(&d, 3.0, &mut Vec::new());
        let text = crate::campaign::save::write(&c, &d, "test", &[]);
        let back = crate::campaign::save::read(&text, &d, &[]).unwrap();
        assert_eq!(back.craft[0].fuel, Some(7.0));
        assert_eq!(back.craft, c.craft);
    }

    #[test]
    fn the_first_craft_chosen_leads_the_squadron() {
        let (d, mut c) = flying("");
        let home = c.base_pos(c.craft[0].base);
        c.patrol(&d, &[1, 0], [home[0] + 5000.0, home[1]]).unwrap();
        let party = |c: &Campaign| c.battle_party(&d, c.craft[1].away.unwrap().0);
        assert_eq!(party(&c), [1, 0], "as chosen, not in the campaign's order");
        c.patrol_from_here(&d, 0, None).unwrap();
        assert_eq!(party(&c), [1, 0], "a new order does not change it");
        let text = crate::campaign::save::write(&c, &d, "test", &[]);
        assert_eq!(party(&crate::campaign::save::read(&text, &d, &[]).unwrap()), [1, 0], "nor does a save");
    }

    #[test]
    fn what_a_craft_carries_is_what_it_flies_with() {
        let (d, c) = flying("");
        let [weapons, rest] = c.carried(&d, 0);
        let l = c.loadout(&d, 0);
        let beams: u32 = weapons.iter().filter(|(i, _)| d.items[*i].kind == "beam").map(|(_, n)| n).sum();
        assert_eq!(beams as usize, l.beams.len());
        for (id, rounds) in &l.missiles {
            assert!(weapons.iter().any(|(i, n)| d.items[*i].id == *id && n == rounds), "{id}");
        }
        assert!(rest.iter().all(|(i, _)| !["beam", "missile"].contains(&d.items[*i].kind.as_str())));
    }

    #[test]
    fn a_patrol_can_be_moved_and_recalled_but_not_without_the_module() {
        let (d, mut c) = flying("");
        let home = c.base_pos(c.craft[0].base);
        c.patrol(&d, &[0], [home[0] + 5000.0, home[1]]).unwrap();
        c.step(&d, 1.0, &mut Vec::new());
        let at = c.craft[0].away.unwrap().1;
        c.patrol_from_here(&d, 0, None).unwrap();
        c.step(&d, 1.0, &mut Vec::new());
        assert_eq!(c.craft[0].away.unwrap().1, at, "it stays where the order found it");
        c.recall(&d, 0).unwrap();
        assert_eq!(c.craft[0].patrol, None);
        let (d, mut c) = flying(", orders_need: nothing_like_it");
        c.patrol(&d, &[0], [home[0] + 5000.0, home[1]]).unwrap();
        assert!(c.recall(&d, 0).unwrap_err().contains("needs a working"));
    }

    /// What the map draws: craft on one errand are one squadron with one way ahead, to its
    /// post and, once ordered home, to its base.
    #[test]
    fn a_squadron_is_one_mark_with_its_way_ahead() {
        let (d, mut c) = flying("");
        assert!(c.squadrons_out().is_empty() && c.way_ahead(&d, 0).is_empty(), "all in their hangar");
        let home = c.base_pos(c.craft[0].base);
        let post = [home[0] + 2000.0, home[1]];
        c.patrol(&d, &[0, 1], post).unwrap();
        assert_eq!(c.squadrons_out(), [(vec![0, 1], home)], "still over the base");
        assert_eq!(c.way_ahead(&d, 0).last(), Some(&post));
        for cr in &mut c.craft[..2] {
            cr.away = Some((u32::MAX, post));
            cr.route.clear();
        }
        assert_eq!(c.way_ahead(&d, 0), [home], "homeward");
    }
}
