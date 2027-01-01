//! # Ships taken over by boarders (`boarding:`)
//!
//! Enemy *boarders* dock with the ships of some roles (`ships:`), and a ship they have docked
//! with is theirs: it changes sides and runs for a jump point. Shot until it stops, it can be won
//! back by a *rescue* shuttle of the player's side, which has to dock in its turn. After that it
//! goes on where it was going, and the enemy gives up taking it and tries to destroy it.
//!
//! Like the [passenger](super::passenger), this file only keeps the books: which ships are in
//! whose hands ([`RoleRun::stolen`], [`RoleRun::retaken`]). The pilots follow *groups* of ships
//! ([`crate::sim::tactics::Goal`]), and what is in those groups is decided here every tick.

use super::{MissionRun, RoleRun};
use crate::content::behaviour::BehaviourId;
use crate::content::mission::BoardingDef;
use crate::content::rules::FactionId;
use crate::sim::tactics::{Goal, GoalKind};
use crate::sim::{Pilot, Ship, ShipId, World};
use glam::Vec3;

/// What a stolen ship was before, to give it back.
#[derive(Debug, Clone)]
struct Before {
    ship: ShipId,
    faction: FactionId,
    shield_max: f32,
    protected_by: Option<FactionId>,
    behaviour: Option<BehaviourId>,
    exit: Option<Vec3>,
    /// Armour and hull at the moment it was taken.
    strength: f32,
}

/// The state of a mission's boarding.
#[derive(Debug, Clone, Default)]
pub struct Boarding {
    before: Vec<Before>,
    /// The first of its groups: one for each role of boarders, one for the rescue shuttles, one
    /// for those who destroy what was won back.
    first: usize,
    /// `destroy:` holds: they give up taking those ships.
    destroy: bool,
}

/// What a craft can still take: armour and hull.
fn strength(s: &Ship) -> f32 {
    s.hull.max(0.0) + s.armor.max(0.0) + s.armor_aft.max(0.0)
}

impl RoleRun {
    /// How many of its craft are in the battle and able to fly: not disabled, their engines not
    /// broken, and not given up.
    pub(super) fn at_work(&self, w: &World) -> usize {
        self.members.iter().filter(|m| w.get(**m).is_some_and(|s| !s.disabled && !s.yielded)).count()
    }

    /// How many of its craft got away in their own hands.
    pub(super) fn escaped(&self, w: &World) -> usize {
        let away = |m: &&ShipId| w.same_slot(**m) && w.ships[m.index as usize].departed && !self.stolen.contains(m);
        (self.members.iter().filter(away).count()).saturating_sub(self.captured as usize)
    }

    /// Those boarders can still take over.
    pub(super) fn boardable(&self, w: &World) -> Vec<ShipId> {
        let free = |m: &ShipId| w.get(*m).is_some() && !self.stolen.contains(m) && !self.retaken.contains(m);
        self.members.iter().copied().filter(free).collect()
    }

    /// Those in enemy hands that are stopped, waiting for somebody to win them back.
    pub(super) fn stranded(&self, w: &World) -> Vec<ShipId> {
        self.stolen.iter().copied().filter(|m| w.get(*m).is_some_and(|s| s.disabled)).collect()
    }
}

impl MissionRun {
    /// Whether `m` is a ship of the player's side in enemy hands.
    pub fn is_stolen(&self, m: ShipId) -> bool {
        self.roles.iter().any(|r| r.stolen.contains(&m))
    }

    /// Makes room for its groups. Called once, before anybody arrives.
    pub(super) fn prepare_boarding(&mut self, w: &mut World) {
        let Some(def) = &self.def.boarding else { return };
        self.boarding.first = w.groups.len().max(self.def.roles.len());
        w.groups.resize(self.boarding.first + def.boarders.len() + 2, Vec::new());
    }

    /// One tick of it.
    pub(super) fn board(&mut self, w: &mut World, lines: &mut Vec<String>) {
        let run = self.def.clone();
        let Some(def) = &run.boarding else { return };
        self.take_and_retake(w, def, lines);
        if let Some((_, when)) = &def.destroy {
            self.boarding.destroy = self.holds(w, when);
        }
        // A prize crew does not fight for the ship: shot up enough, it stops the engines.
        for b in &self.boarding.before {
            if let Some(s) = w.get_mut(b.ship).filter(|s| !s.yielded && strength(s) <= b.strength - def.stops_after) {
                if self.roles.iter().any(|r| r.stolen.contains(&b.ship)) {
                    s.yielded = true;
                    s.spared = true;
                    lines.push(def.stopped.replace("{name}", &s.name));
                }
            }
        }
    }

    /// Whoever has stayed alongside long enough has the ship.
    fn take_and_retake(&mut self, w: &mut World, def: &BoardingDef, lines: &mut Vec<String>) {
        let rescuers = def.rescue.iter().map(|&r| (r, true));
        for (role, ours) in def.boarders.iter().map(|&r| (r, false)).chain(rescuers) {
            for id in self.roles[role].members.clone() {
                let Some((faction, able)) = w.get(id).map(|s| (s.faction, !s.disabled && !s.yielded)) else { continue };
                let Some(Pilot::Ai(st)) = w.get(id).map(|s| &s.pilot) else { continue };
                // (`docking` is forgotten once it flies off, so nothing is taken twice.)
                let (true, Some(ship)) = (st.docked && able, st.docking) else { continue };
                let Some(of) = def.ships.iter().copied().find(|&r| self.roles[r].members.contains(&ship)) else {
                    continue;
                };
                let stolen = self.roles[of].stolen.contains(&ship);
                let free = match ours {
                    true => stolen && w.get(ship).is_some_and(|s| s.disabled),
                    false => !stolen && !self.roles[of].retaken.contains(&ship) && w.get(ship).is_some(),
                };
                if free {
                    let line = if ours { &def.retaken } else { &def.taken };
                    lines.push(line.replace("{name}", &w.ships[ship.index as usize].name));
                    match ours {
                        true => self.give_back(w, of, ship),
                        false => self.take(w, def, of, ship, faction),
                    }
                    if let Some(Pilot::Ai(st)) = w.get_mut(id).map(|s| &mut s.pilot) {
                        st.docking = None;
                    }
                } else if let Some(Pilot::Ai(st)) = w.get_mut(id).map(|s| &mut s.pilot) {
                    // Somebody was quicker.
                    (st.docked, st.alongside, st.stops, st.docking) = (false, 0.0, 0, None);
                }
            }
        }
    }

    fn take(&mut self, w: &mut World, def: &BoardingDef, of: usize, ship: ShipId, faction: FactionId) {
        self.roles[of].stolen.push(ship);
        let runs = w.rules.behaviour_id(&def.runs);
        // Not to the jump point it happens to be next to: there would be no time to stop it.
        let far = |j: &glam::Vec3| j.distance(w.ships[ship.index as usize].position);
        let ways = || w.jump_points.iter().map(|j| j.at);
        let nearest = ways().filter(|j| far(j) >= def.runs_at_least).min_by(|a, b| far(a).total_cmp(&far(b)));
        let way = nearest.or_else(|| ways().max_by(|a, b| far(a).total_cmp(&far(b))));
        let own = w.ships[ship.index as usize].faction;
        change_side(w, ship, faction);
        let Some(s) = w.get_mut(ship) else { return };
        let (behaviour, exit) = match &s.pilot {
            Pilot::Ai(a) => (a.def, a.exit),
            _ => (None, None),
        };
        self.boarding.before.retain(|b| b.ship != ship);
        self.boarding.before.push(Before {
            ship,
            faction: own,
            shield_max: s.shield_max,
            protected_by: s.protected_by,
            behaviour,
            exit,
            strength: strength(s),
        });
        // They came in through the airlocks, and nobody aboard shows them the shield switch.
        (s.shield_max, s.shield_fore, s.shield_aft) = (0.0, 0.0, 0.0);
        s.protected_by = None;
        s.priority = true;
        // Wingmen try to stop it, not to destroy it; and stopped it stays.
        s.wanted_whole = true;
        s.stays_disabled = true;
        set_course(s, runs, way);
    }

    fn give_back(&mut self, w: &mut World, of: usize, ship: ShipId) {
        let Some(k) = self.boarding.before.iter().position(|b| b.ship == ship) else { return };
        let b = self.boarding.before.remove(k);
        self.roles[of].stolen.retain(|m| *m != ship);
        self.roles[of].retaken.push(ship);
        change_side(w, ship, b.faction);
        let share = w.rules.flight.disabled.as_ref().map_or(1.0, |d| d.recovers_to);
        let Some(s) = w.get_mut(ship) else { return };
        s.shield_max = b.shield_max;
        s.protected_by = b.protected_by;
        (s.wanted_whole, s.stays_disabled, s.yielded, s.spared) = (false, false, false, false);
        crate::sim::systems::restart(s, share);
        set_course(s, b.behaviour, b.exit);
    }

    /// Fills the groups: whom each boarder, the rescuers and the avengers fly to.
    pub(super) fn point_boarders(&self, w: &mut World, def: &BoardingDef) {
        let first = self.boarding.first;
        let of = |f: &dyn Fn(&RoleRun) -> Vec<ShipId>| -> Vec<ShipId> {
            def.ships.iter().flat_map(|&r| f(&self.roles[r])).collect()
        };
        // The ships still to be had, in the order the mission names them.
        let open = of(&|r| r.boardable(w));
        let stranded = of(&|r| r.stranded(w));
        let retaken = of(&|r| r.retaken.iter().copied().filter(|m| w.get(*m).is_some()).collect());
        let given_up = def.destroy.iter().filter(|_| self.boarding.destroy).flat_map(|(ships, _)| ships);
        let given_up: Vec<ShipId> = given_up.flat_map(|&r| self.roles[r].boardable(w)).collect();
        let retaken: Vec<ShipId> = retaken.into_iter().chain(given_up).collect();
        let set = |w: &mut World, role: usize, group: usize, kind: GoalKind| {
            for &id in &self.roles[role].members {
                if let Some(Pilot::Ai(st)) = w.get_mut(id).map(|s| &mut s.pilot) {
                    if st.goal.is_none_or(|g| g.group != group) {
                        let at_least = usize::from(kind == GoalKind::Attack);
                        let (leash, respond, near_me, share, to) = (None, None, None, None, None);
                        st.goal =
                            Some(Goal { kind, group, leash, respond, near_me, share, at_least, to, cargo: false });
                    }
                }
            }
        };
        for (k, &role) in def.boarders.iter().enumerate() {
            // Each keeps to its ship while it can be had; else it takes one nobody is after.
            let mine = w.groups[first + k].first().copied().filter(|m| open.contains(m));
            let others: Vec<ShipId> = (0..def.boarders.len())
                .filter(|&j| j != k && self.roles[def.boarders[j]].at_work(w) > 0)
                .filter_map(|j| w.groups[first + j].first().copied())
                .collect();
            let next = mine.or(open.iter().copied().find(|m| !others.contains(m))).or(open.first().copied());
            if next != w.groups[first + k].first().copied() {
                for &id in &self.roles[role].members {
                    if let Some(Pilot::Ai(st)) = w.get_mut(id).map(|s| &mut s.pilot).filter(|_| mine.is_none()) {
                        if !st.docked {
                            st.alongside = 0.0;
                        }
                    }
                }
            }
            w.groups[first + k] = next.into_iter().collect();
            // (To guard is not to shoot at it.)
            set(w, role, first + k, GoalKind::Guard);
        }
        let rescue = first + def.boarders.len();
        w.groups[rescue] = stranded;
        def.rescue.iter().for_each(|&r| set(w, r, rescue, GoalKind::Guard));
        let hunted = !retaken.is_empty();
        w.groups[rescue + 1] = retaken;
        // What was won back, or could not be had, they do not want any more.
        def.avengers.iter().filter(|_| hunted).for_each(|&r| set(w, r, rescue + 1, GoalKind::Attack));
    }
}

/// The ship and all that is mounted on it count for `faction` from now on.
pub(super) fn change_side(w: &mut World, ship: ShipId, faction: FactionId) {
    for i in 0..w.ships.len() {
        if w.id_of(i) == ship || w.ships[i].mount.is_some_and(|(hub, _, _)| hub == ship) {
            w.ships[i].faction = faction;
            w.ships[i].target = None;
        }
    }
}

/// Another crew at the wheel: behaviour `def` from its first state on, towards `exit`.
pub(super) fn set_course(s: &mut Ship, def: Option<BehaviourId>, exit: Option<Vec3>) {
    if let Pilot::Ai(st) = &mut s.pilot {
        // (No such state: the pilot begins at the new behaviour's first.)
        (st.def, st.state, st.goal, st.anchor, st.exit) = (def, usize::MAX, None, None, exit);
    }
    s.hyperspace = None;
}
