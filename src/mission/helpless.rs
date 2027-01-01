//! # Helpless craft: disabled enemies, and what the mission makes of them
//!
//! A disabled craft is not destroyed, but it does not fight either. With `flight.disabled:
//! {beaten: yes}` a mission takes that for a victory as soon as **no enemy that can fight is
//! left**: disabled enemies then count as destroyed for the win and for what waits for it (waves,
//! arrivals), and those that can be captured count as captured. Until then they may still get
//! their engines going again ([`crate::sim::systems`]).
//!
//! Three things a mission's roles do with helpless craft are here too: a cargo that blows itself
//! up rather than be taken (`scuttle:`), a tug that brings its catch to somebody (`goal: {take:,
//! to:}`), and pilots who change their errand (`destroy_when:`, `change:`).

use super::MissionRun;
use crate::content::equipment::SystemKind;
use crate::content::rules::ShipKind;
use crate::script::Expr;
use crate::sim::tactics::GoalKind;
use crate::sim::{Pilot, ShipId, World};

impl MissionRun {
    /// Whether `m` is an enemy craft that drifts helpless.
    pub(super) fn helpless(&self, w: &World, m: ShipId) -> bool {
        let me = w.ships[self.player.index as usize].faction;
        // (A stolen ship that has been stopped is no beaten enemy: it waits to be won back. Nor is
        // one that is raced for (`claim:`): it was helpless from the start.)
        w.get(m)
            .filter(|_| !self.is_stolen(m) && (self.def.claim.is_none() || self.hulk() != Some(m)))
            .is_some_and(|s| s.disabled && w.rules.hostile(me, s.faction) && !w.rules.ship(s.class).kind.is_static())
    }

    /// Whether `m`, once helpless, can be brought home.
    pub(super) fn can_be_taken(&self, w: &World, m: ShipId) -> bool {
        w.get(m).map(|s| w.rules.ship(s.class)).is_some_and(|c| c.capturable || c.towable)
    }

    /// Whether the rule applies now: there are helpless enemies, and no other that could fight,
    /// not even a station's guns.
    pub(super) fn only_helpless(&self, w: &World) -> bool {
        if !w.rules.flight.disabled.as_ref().is_some_and(|d| d.beaten) {
            return false;
        }
        let me = w.ships[self.player.index as usize].faction;
        let guns = |s: &crate::sim::Ship| {
            let kind = w.rules.ship(s.class).kind;
            kind.is_static() && kind != ShipKind::Mine && crate::sim::tactics::armed(w, s)
        };
        self.enemies_left(w) == 0
            && !w.ships.iter().any(|s| s.alive && w.rules.hostile(me, s.faction) && guns(s))
            && (0..w.ships.len()).any(|i| self.helpless(w, w.id_of(i)))
    }

    /// Whether `e` holds when helpless enemies count as destroyed, if they do.
    pub(super) fn holds_beaten(&mut self, w: &World, e: &Expr) -> bool {
        self.beaten = self.only_helpless(w);
        let ok = self.holds(w, e);
        self.beaten = false;
        ok
    }

    /// The enemy craft that fall to the winner although nobody has towed them out: helpless and
    /// worth taking, with nobody left to fight for them, as many as somebody can fetch
    /// ([`super::recovery`]).
    pub fn prizes(&self, w: &World) -> Vec<ShipId> {
        if self.debrief.as_ref().is_none_or(|d| d.result != "win") || !self.only_helpless(w) {
            return Vec::new();
        }
        let all = (0..w.ships.len()).map(|i| w.id_of(i));
        self.fetched(w, all.filter(|&m| self.helpless(w, m) && self.can_be_taken(w, m)).collect())
    }

    /// Those prizes do not come to life again.
    pub(super) fn hold_prizes(&self, w: &mut World) {
        self.try_wrecks(w);
        for m in self.prizes(w) {
            if let Some(s) = w.get_mut(m) {
                s.yielded = true;
            }
        }
    }

    /// `flight.disabled.flees_after`: a craft under orders does what they say instead of running.
    pub(super) fn stand_or_run(&self, w: &mut World) {
        for i in 0..w.ships.len() {
            if w.ships[i].fleeing && self.is_tasked(w.id_of(i)) {
                w.ships[i].fleeing = false;
            }
        }
    }

    /// `flight.disabled.surrender`: enemy craft that can neither fight nor get away give up, and
    /// are helpless from then on. Without this such a craft would keep the battle open for good.
    pub(super) fn surrender(&self, w: &mut World, lines: &mut Vec<String>) {
        let Some(line) = w.rules.flight.disabled.as_ref().and_then(|d| d.surrender.clone()) else { return };
        let me = w.ships[self.player.index as usize].faction;
        for i in 0..w.ships.len() {
            let s = &w.ships[i];
            if !s.alive || s.disabled || s.yielded || s.mount.is_some() || !w.rules.hostile(me, s.faction) {
                continue;
            }
            if self.is_stolen(w.id_of(i)) || self.hulk() == Some(w.id_of(i)) {
                continue;
            }
            let class = w.rules.ship(s.class);
            let Pilot::Ai(st) = &s.pilot else { continue };
            // (A tug's errand is to tow, with or without a gun.)
            if class.kind.is_static() || st.goal.as_ref().is_some_and(|g| g.kind == GoalKind::Take) {
                continue;
            }
            let harmless = crate::sim::ai::disarmed(w, s) && s.missiles.iter().all(|(_, n)| *n == 0);
            let runs = st
                .def
                .and_then(|d| w.rules.behaviour(d).states.get(st.state))
                .is_some_and(|x| x.manoeuvre == crate::content::behaviour::Manoeuvre::Retreat && x.params.jump);
            // (Without a hyperdrive at all only a hangar would take one in that has had enough.)
            let stranded = s.fleeing
                && s.efficiency(SystemKind::Hyperdrive) <= 0.0
                && crate::sim::ai::refuge(w, w.id_of(i)).is_none();
            let stuck = stranded
                || runs && s.system(SystemKind::Hyperdrive).is_some() && s.efficiency(SystemKind::Hyperdrive) <= 0.0;
            if harmless || stuck {
                lines.push(line.replace("{name}", &s.name));
                w.ships[i].yielded = true;
            }
        }
    }

    /// `scuttle:`: its disabled members blow themselves up while the condition holds.
    pub(super) fn scuttle(&mut self, w: &mut World) {
        let def = self.def.clone();
        for (i, role) in def.roles.iter().enumerate() {
            let Some(when) = &role.scuttle else { continue };
            let stopped: Vec<ShipId> =
                self.roles[i].members.iter().copied().filter(|m| w.get(*m).is_some_and(|s| s.disabled)).collect();
            if !stopped.is_empty() && self.holds_beaten(w, when) {
                stopped.into_iter().for_each(|m| crate::sim::combat::blow_up(w, m));
            }
        }
    }

    /// `falls:`: its time has come, whatever is left of it.
    pub(super) fn fall(&mut self, w: &mut World) {
        let def = self.def.clone();
        for (i, role) in def.roles.iter().enumerate() {
            let Some(when) = &role.falls else { continue };
            let there: Vec<ShipId> = self.roles[i].members.iter().copied().filter(|m| w.get(*m).is_some()).collect();
            if !there.is_empty() && self.holds(w, when) {
                // (Nobody's kill.)
                let before = w.striker.take();
                there.into_iter().for_each(|m| crate::sim::combat::blow_up(w, m));
                w.striker = before;
            }
        }
    }

    /// A tug that has brought its catch to the ship that waits for it hands it over: the catch is
    /// taken aboard and leaves the battle, and its passenger with it.
    pub(super) fn deliver(&mut self, w: &mut World) {
        for i in 0..self.roles.len() {
            let written = self.def.roles[i].goal.as_ref().and_then(|g| g.to.as_ref());
            let written = written.and_then(|to| self.def.roles.iter().position(|r| &r.name == to));
            for tug in self.roles[i].members.clone() {
                // A tug under orders is asked where its order sends it.
                let Some(home) = self.brings_to(w, tug).unwrap_or(written) else { continue };
                let Some((at, catch)) = w.get(tug).and_then(|s| Some((s.position, s.towing?))) else { continue };
                let size = |id: ShipId| w.shapes[w.ships[id.index as usize].class.0 as usize].radius;
                let near =
                    |h: &&ShipId| w.get(**h).is_some_and(|s| s.position.distance(at) <= size(**h) + size(tug) + 160.0);
                let Some(&host) = self.roles[home].members.iter().find(near) else { continue };
                if self.passenger.carrier == Some(catch) {
                    self.passenger.carrier = Some(host);
                }
                if let Some(s) = w.get_mut(tug) {
                    s.towing = None;
                    if let Some((k, _)) = s.system(SystemKind::Tractor) {
                        s.systems[k].on = false;
                    }
                }
                crate::sim::systems::depart(w, catch);
            }
        }
    }

    /// Remembers who has docked for as long as they had to: the pilot forgets it, and a lost craft's
    /// place may be taken by another.
    pub(super) fn note_docked(&mut self, w: &World) {
        for r in &mut self.roles {
            for m in &r.members {
                let done = w.get(*m).is_some_and(|s| matches!(&s.pilot, Pilot::Ai(a) if a.docked));
                if done && !r.docked.contains(m) {
                    r.docked.push(*m);
                }
            }
        }
    }

    /// Whether role `i` came to dock, never did, and never will: its last wave is beaten, or there
    /// is nothing left to dock with.
    pub(super) fn docking_failed(&self, w: &World, i: usize) -> bool {
        let Some(r) = self.roles.get(i) else { return false };
        if !r.arrived || !r.docked.is_empty() {
            return false;
        }
        let more = |(k, wave): (usize, &crate::content::mission::WaveDef)| {
            wave.role == i && (self.waves_done[k] < wave.times || self.waves_due[k].is_some())
        };
        let beaten = r.at_work(w) == 0 && !self.def.waves.iter().enumerate().any(more);
        beaten || self.dock_target_gone(w, i)
    }

    /// Whether what role `i` was to dock with has been there and is there no more.
    fn dock_target_gone(&self, w: &World, i: usize) -> bool {
        let left = |r: usize| self.roles[r].members.iter().any(|m| w.get(*m).is_some());
        let came = |r: usize| self.roles[r].arrived;
        if let Some(b) = self.def.boarding.as_ref().filter(|b| b.boarders.contains(&i)) {
            return b.ships.iter().all(|&r| came(r) && self.roles[r].boardable(w).is_empty());
        }
        // Under orders it is the line that counts now which says whom it was to dock with.
        let goal = match self.order_of(i) {
            Some(line) => line.goal.as_ref().filter(|_| line.order == crate::content::orders::Order::Dock),
            None => self.def.roles[i].goal.as_ref(),
        };
        let Some(goal) = goal else { return false };
        let roles = || goal.names.iter().filter_map(|n| self.def.roles.iter().position(|r| &r.name == n));
        roles().next().is_some() && roles().all(|r| came(r) && !left(r))
    }

    /// `spare:` and `turns:`: whom the wingmen leave alone, and who counts for another faction from
    /// now on.
    pub(super) fn turn_coats(&mut self, w: &mut World) {
        let def = self.def.clone();
        for (i, role) in def.roles.iter().enumerate() {
            if let Some(when) = &role.spare {
                let spared = self.holds(w, when);
                for m in &self.roles[i].members {
                    w.get_mut(*m).into_iter().for_each(|s| s.spared = spared);
                }
            }
            let Some((when, to)) = &role.turns else { continue };
            let Some(to) = w.rules.faction_id(to).filter(|_| self.holds(w, when)) else { continue };
            for m in self.roles[i].members.clone() {
                if w.get(m).is_some_and(|s| s.faction != to) {
                    super::boarding::change_side(w, m, to);
                }
            }
        }
    }

    /// Pilots whose errand changes: from taking to destroying (`goal: {destroy_when:}`), or to
    /// another behaviour altogether (`change:`).
    pub(super) fn change_errands(&mut self, w: &mut World) {
        let def = self.def.clone();
        for (i, role) in def.roles.iter().enumerate() {
            if role.destroy_when.as_ref().is_some_and(|c| self.holds(w, c)) {
                for m in &self.roles[i].members {
                    // (A wave with its own orders is left to them.)
                    let free = !self.is_tasked(*m);
                    if let Some(Pilot::Ai(st)) = w.get_mut(*m).map(|s| &mut s.pilot).filter(|_| free) {
                        if let Some(g) = st.goal.as_mut().filter(|g| g.kind == GoalKind::Take) {
                            g.kind = GoalKind::Attack;
                        }
                    }
                }
            }
            let Some(change) = role.change.as_ref().filter(|c| self.holds(w, &c.when)) else { continue };
            let new = change.behaviour.as_ref().and_then(|b| w.rules.behaviour_id(b));
            for (k, m) in self.roles[i].members.iter().enumerate() {
                // (Compared first: whoever has the new errand already is left to it.)
                let goal = change.goal.as_ref().and_then(|g| self.goal_for(g, k));
                let free = !self.is_tasked(*m);
                if let Some(Pilot::Ai(st)) = w.get_mut(*m).map(|s| &mut s.pilot).filter(|_| free) {
                    if new.is_some_and(|n| st.def != Some(n)) {
                        // (No such state: the pilot begins at the new behaviour's first.)
                        (st.def, st.state, st.goal, st.anchor, st.exit) = (new, usize::MAX, None, None, None);
                    }
                    if goal.is_some() && st.goal != goal {
                        st.goal = goal;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::mission::MissionDef;
    use crate::content::rules::DisabledRules;
    use crate::content::schema::Get;
    use crate::formats::yaml;
    use crate::sim::test_support::{rules, shapes};
    use glam::Vec3;
    use std::sync::Arc;

    fn mission(text: &str, beaten: bool) -> (World, MissionRun) {
        let mut r = (*rules()).clone();
        r.flight.disabled =
            Some(DisabledRules { recovers: None, recovers_to: 0.6, beaten, surrender: None, ..Default::default() });
        let r = Arc::new(r);
        let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
        let doc = yaml::parse(text).unwrap();
        let def = MissionDef::parse("t", Get(&doc), 0, &classes, &r.difficulty_levels).unwrap();
        let s = shapes(&r);
        MissionRun::start(&def, r, s, None).unwrap()
    }

    fn stop(w: &mut World, id: ShipId) {
        w.get_mut(id).unwrap().disabled = true;
    }

    const FOES: &str = "player: {class: fighter}\nroles:\n  foes: {class: raider, count: 2, ai: idle, at: {distance: 9km}}\nobjectives: {win: destroyed_all(foes)}\n";

    #[test]
    fn disabled_enemies_count_as_beaten_once_nobody_is_left_to_fight() {
        let (mut w, mut m) = mission(FOES, true);
        m.update(&mut w);
        let foes = m.roles[0].members.clone();
        stop(&mut w, foes[0]);
        m.update(&mut w);
        // The other one could still come to its help.
        assert!(m.debrief.is_none() && !m.only_helpless(&w));
        stop(&mut w, foes[1]);
        m.update(&mut w);
        assert_eq!(m.debrief.as_ref().map(|d| d.result.as_str()), Some("win"));
        // Those worth taking are ours, and stay as they are.
        let worth = foes.iter().filter(|f| m.can_be_taken(&w, **f)).count();
        assert_eq!(m.prizes(&w).len(), worth);
        m.update(&mut w);
        assert!(m.prizes(&w).iter().all(|p| w.get(*p).unwrap().yielded));
    }

    #[test]
    fn without_the_rule_a_disabled_enemy_has_to_be_destroyed() {
        let (mut w, mut m) = mission(FOES, false);
        m.update(&mut w);
        for f in m.roles[0].members.clone() {
            stop(&mut w, f);
        }
        m.update(&mut w);
        assert!(m.debrief.is_none() && m.prizes(&w).is_empty());
    }

    #[test]
    fn a_cargo_blows_itself_up_only_when_its_escort_is_beaten() {
        let text = "player: {class: fighter}\nroles:\n  guards: {class: raider, ai: idle, at: {distance: 9km}}\n  cargo: {class: raider, ai: idle, at: {distance: 8km}, scuttle: count(guards) == 0}\nobjectives: {win: time > 1h}\n";
        let (mut w, mut m) = mission(text, true);
        m.update(&mut w);
        let (guard, cargo) = (m.roles[0].members[0], m.roles[1].members[0]);
        stop(&mut w, cargo);
        m.update(&mut w);
        assert!(w.get(cargo).is_some());
        // A disabled escort is a beaten one.
        stop(&mut w, guard);
        m.update(&mut w);
        assert!(w.get(cargo).is_none() && w.get(guard).is_some());
    }

    #[test]
    fn a_tug_hands_its_catch_and_the_passenger_over_to_the_ship_it_works_for() {
        let text = "player: {class: fighter}\npassenger: {aboard: runaway, known: yes, stopped: yes, shuttles: [fetchers]}\nroles:\n  runaway: {class: raider, faction: friend, ai: idle, at: {distance: 8km}}\n  frigate: {class: raider, ai: idle, at: {distance: 5km}}\n  tugs: {class: raider, ai: idle, goal: {take: passenger, to: frigate}, at: {distance: 9km}}\n  fetchers: {class: raider, ai: idle, arrive: time > 1h, at: {distance: 9km}}\nobjectives: {lose: passenger_aboard(frigate)}\n";
        let text = text.replace("friend", &rules().faction(w_player_faction()).id);
        let (mut w, mut m) = mission(&text, true);
        m.update(&mut w);
        let (runaway, frigate, tug) = (m.roles[0].members[0], m.roles[1].members[0], m.roles[2].members[0]);
        assert_eq!(m.passenger.carrier, Some(runaway));
        w.get_mut(tug).unwrap().towing = Some(runaway);
        m.update(&mut w);
        assert_eq!(m.passenger.carrier, Some(runaway), "too far off yet");
        let home = w.get(frigate).unwrap().position;
        w.get_mut(tug).unwrap().position = home + Vec3::X * 60.0;
        m.update(&mut w);
        assert_eq!(m.passenger.carrier, Some(frigate));
        assert!(w.get(runaway).is_none() && w.get(tug).unwrap().towing.is_none());
        assert_eq!(m.debrief.as_ref().map(|d| d.result.as_str()), Some("lose"));
    }

    /// The faction the test fighter flies for.
    fn w_player_faction() -> crate::content::rules::FactionId {
        let r = rules();
        r.ship(r.ship_id("fighter").unwrap()).faction
    }

    #[test]
    fn raiders_shoot_to_kill_once_the_tugs_are_gone() {
        let text = "player: {class: fighter}\nroles:\n  prey: {class: raider, ai: idle, at: {distance: 8km}}\n  hunters: {class: raider, ai: enemy, goal: {take: prey, destroy_when: time > 0.5s}, at: {distance: 9km}}\nobjectives: {win: time > 1h}\n";
        let (mut w, mut m) = mission(text, true);
        m.update(&mut w);
        let kind = |w: &World, m: &MissionRun| match &w.get(m.roles[1].members[0]).unwrap().pilot {
            Pilot::Ai(st) => st.goal.as_ref().unwrap().kind,
            _ => panic!("no pilot"),
        };
        assert_eq!(kind(&w, &m), GoalKind::Take);
        w.time = 1.0;
        m.update(&mut w);
        m.update(&mut w);
        assert_eq!(kind(&w, &m), GoalKind::Attack);
    }
}
