//! # Somebody aboard: a passenger both sides are after (`passenger:`)
//!
//! One craft of a role carries a passenger, and nobody knows which. The player finds out by
//! inspecting the craft (`inspect:`); the enemy by keeping its *seekers* near them for a while.
//! Then *shuttles* come, dock with whoever has the passenger aboard, take them over and fly
//! away. A shuttle that has them can be robbed in its turn, but only once it is disabled.
//!
//! This file keeps the one fact everything hangs on, who the *carrier* is, and answers the
//! mission's questions about it (`passenger_found`, `passenger_aboard(role)`, …). The pilots
//! know nothing of passengers. They follow a *group* of ships like any other goal
//! ([`crate::sim::tactics::Goal`]), and this file puts into those groups what they should fly to.

use super::{next, MissionRun};
use crate::sim::tactics::{Goal, GoalKind};
use crate::sim::{Pilot, ShipId, SimEvent, World, TICK};

/// The state of a mission's passenger.
#[derive(Debug, Clone, Default)]
pub struct Passenger {
    /// The craft they are on, or were on last (`None`: that role has not arrived yet).
    pub carrier: Option<ShipId>,
    /// The player knows which craft it is; and so does the enemy.
    pub found: bool,
    pub spotted: bool,
    /// Their craft was destroyed.
    pub lost: bool,
    /// Their craft has left the battle.
    pub away: bool,
    /// The craft the seekers have looked at, and for how long they were near each so far.
    looked: Vec<ShipId>,
    looks: Vec<(ShipId, f32)>,
}

impl MissionRun {
    /// The groups of ships the shuttles and the seekers fly to: after those of the roles.
    pub(super) fn passenger_groups(&self) -> (usize, usize) {
        (self.def.roles.len(), self.def.roles.len() + 1)
    }

    /// Whether the passenger is aboard a craft of role `r`.
    pub(super) fn passenger_with(&self, r: usize) -> bool {
        let there = |id: ShipId| self.roles.get(r).is_some_and(|x| x.members.contains(&id));
        !self.passenger.lost && self.passenger.carrier.is_some_and(there)
    }

    /// One tick of it.
    pub(super) fn carry_passenger(&mut self, w: &mut World, lines: &mut Vec<String>) {
        let run = self.def.clone();
        let Some(def) = &run.passenger else { return };
        if self.passenger.carrier.is_none() {
            // Drawn by lot, once the craft are there.
            let there = &self.roles[def.aboard].members;
            if there.is_empty() {
                return;
            }
            let k = ((next(&mut self.rng) * there.len() as f32) as usize).min(there.len() - 1);
            self.passenger.carrier = Some(self.roles[def.aboard].members[k]);
            if def.known {
                (self.passenger.found, self.passenger.spotted) = (true, true);
            }
        }
        let Some(carrier) = self.passenger.carrier.filter(|_| !self.passenger.lost && !self.passenger.away) else {
            return;
        };
        let say = |line: &str, w: &World, id: ShipId| line.replace("{name}", &w.ships[id.index as usize].name);
        // What became of the craft. (`same_slot`: its place may hold another ship by now.)
        if w.get(carrier).is_none() {
            let gone = w.same_slot(carrier) && w.ships[carrier.index as usize].departed;
            // Towed out: they are where the tug takes them.
            let me = w.ships[self.player.index as usize].faction;
            let tug = w.events.iter().find_map(|e| match e {
                SimEvent::Captured { captor, prize } if *prize == carrier => Some(*captor),
                _ => None,
            });
            if let Some(t) = tug.filter(|t| w.rules.hostile(me, w.ships[t.index as usize].faction)) {
                self.passenger.carrier = Some(t);
            }
            (self.passenger.away, self.passenger.lost) = (gone, !gone);
            self.point_at(w, None, Vec::new());
            return;
        }
        // Found by the player.
        if !self.passenger.found && self.roles[def.aboard].inspected.contains(&carrier) {
            self.passenger.found = true;
            lines.push(say(&def.found, w, carrier));
        }
        // Looked for by the enemy: near one of the craft long enough, all in all.
        let craft = self.roles[def.aboard].members.clone();
        if let Some(seek) = &def.seekers {
            let seekers: Vec<ShipId> = self.roles[seek.role].members.clone();
            for &c in &craft {
                let Some(at) = w.get(c).map(|s| s.position).filter(|_| !self.passenger.looked.contains(&c)) else {
                    continue;
                };
                let near =
                    |id: &ShipId| w.get(*id).is_some_and(|s| !s.disabled && s.position.distance(at) <= seek.range);
                if !seekers.iter().any(near) {
                    continue;
                }
                let looks = &mut self.passenger.looks;
                let k = looks.iter().position(|(id, _)| *id == c).unwrap_or_else(|| {
                    looks.push((c, 0.0));
                    looks.len() - 1
                });
                looks[k].1 += TICK;
                if looks[k].1 >= seek.time {
                    self.passenger.looked.push(c);
                    if c == carrier {
                        self.passenger.spotted = true;
                        lines.push(say(&seek.line, w, c));
                    }
                }
            }
        }
        // A shuttle whose stay alongside is over has the passenger, if they were still there.
        let open = |w: &World, id: ShipId| {
            (craft.contains(&id) && !def.stopped) || w.get(id).is_some_and(|s| s.disabled || s.yielded)
        };
        let shuttles: Vec<ShipId> = def.shuttles.iter().flat_map(|&r| self.roles[r].members.clone()).collect();
        for &s in &shuttles {
            if self.passenger.carrier == Some(s) {
                continue;
            }
            let now = self.passenger.carrier.unwrap_or(carrier);
            let takes = open(w, now) && w.get(s).is_some_and(|x| !x.disabled && !x.yielded);
            let Some(Pilot::Ai(st)) = w.get_mut(s).map(|x| &mut x.pilot) else { continue };
            if !st.docked {
                continue;
            }
            if takes && st.docking == Some(now) {
                self.passenger.carrier = Some(s);
                lines.push(say(&def.taken, w, s));
            } else {
                // Somebody was quicker: it has to go and find them again.
                (st.docked, st.alongside, st.stops, st.docking) = (false, 0.0, 0, None);
            }
        }
        let carrier = self.passenger.carrier.unwrap_or(carrier);
        let known = self.passenger.found || self.passenger.spotted;
        // Once anybody knows, the radar rings the craft they are on.
        for &id in craft.iter().chain(&shuttles) {
            if let Some(s) = w.get_mut(id) {
                s.priority = known && id == carrier;
            }
        }
        // Where the pilots are to fly.
        let berth = (known && open(w, carrier)).then_some(carrier);
        let unseen = |id: &ShipId| !self.passenger.spotted && !self.passenger.looked.contains(id);
        let left: Vec<ShipId> = craft.iter().copied().filter(unseen).collect();
        self.point_at(w, berth, left);
    }

    /// Fills the two groups, and turns shuttles and seekers that have just arrived to them.
    fn point_at(&self, w: &mut World, berth: Option<ShipId>, left: Vec<ShipId>) {
        let Some(def) = &self.def.passenger else { return };
        let (carrier, unseen) = self.passenger_groups();
        w.groups[carrier] = berth.into_iter().collect();
        w.groups[unseen] = left;
        let aboard = self.passenger.carrier.filter(|id| self.passenger.spotted && w.get(*id).is_some());
        w.groups[unseen + 1] = aboard.into_iter().collect();
        let seekers = def.seekers.iter().map(|s| (s.role, unseen));
        for (role, group) in def.shuttles.iter().map(|&r| (r, carrier)).chain(seekers) {
            for &id in &self.roles[role].members {
                if let Some(Pilot::Ai(st)) = w.get_mut(id).map(|s| &mut s.pilot) {
                    // (To guard is not to shoot at it: the seekers look, the shuttles dock.)
                    st.goal.get_or_insert(Goal {
                        cargo: false,
                        kind: GoalKind::Guard,
                        group,
                        leash: None,
                        respond: None,
                        near_me: None,
                        share: None,
                        at_least: 0,
                        to: None,
                    });
                }
            }
        }
    }
}
