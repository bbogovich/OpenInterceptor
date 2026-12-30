//! # Orders in a battle
//!
//! Gives a group's `orders:` ([`crate::content::mission::OrderDef`]) to its pilots. An order
//! is nothing new to fly: it sets what a pilot already has, its behaviour, goal, leader and
//! so on ([`crate::sim::ai::AiState`]), when the line begins to count and when a craft comes
//! into the battle. In between the pilot is left to its behaviour.
//!
//! Everything here runs in the simulation's fixed ticks, and a mission without `orders:`
//! does none of it: no dice are thrown, so it is flown exactly as before.

use super::*;
use crate::content::behaviour::BehaviourId;
use crate::content::mission::OrderDef;
use crate::content::orders::{resolve, Ask, Order};
use crate::sim::tactics::Goal;

/// One craft that is under orders.
#[derive(Debug, Clone)]
pub(super) struct Tasked {
    ship: ShipId,
    role: usize,
    /// The list it follows: a role's index, or the number of roles plus a wave's.
    list: usize,
    /// Its place among those who came with it, for goals that name several roles.
    k: usize,
    /// The path it flies, an index into [`World::paths`].
    path: Option<u32>,
    /// The behaviour it came with (`None`: its class's), which it goes back to.
    born: Option<BehaviourId>,
}

/// The orders of a battle: which line of each list counts, and who follows which.
#[derive(Debug, Clone, Default)]
pub(super) struct Orders {
    /// Per list (the roles, then the waves) the line that counts; `None` = none yet.
    active: Vec<Option<usize>>,
    /// Per list its path, an index into [`World::paths`].
    paths: Vec<Option<u32>>,
    tasked: Vec<Tasked>,
    /// The wave that the craft being spawned belong to.
    pub(super) from_wave: Option<usize>,
    /// What went wrong, said once; `told` counts how many have been passed on.
    errors: Vec<String>,
    told: usize,
}

/// The lines of list `n`.
fn lines(def: &MissionDef, n: usize) -> &[OrderDef] {
    match n.checked_sub(def.roles.len()) {
        None => &def.roles[n].orders,
        Some(k) => &def.waves[k].orders,
    }
}

impl Orders {
    /// Lays out the lists and puts the mission's paths into the world.
    pub(super) fn set_up(def: &MissionDef, w: &mut World) -> Orders {
        let mut out = Orders::default();
        let paths = def.roles.iter().map(|r| &r.path).chain(def.waves.iter().map(|k| &k.path));
        for path in paths {
            out.paths.push(path.as_ref().map(|p| {
                w.paths.push(p.clone());
                (w.paths.len() - 1) as u32
            }));
        }
        out.active =
            (0..out.paths.len()).map(|n| lines(def, n).first().filter(|l| l.when.is_none()).map(|_| 0)).collect();
        out
    }
}

impl MissionRun {
    /// The line that counts now for role `i`, if it is under orders.
    pub(super) fn order_of(&self, i: usize) -> Option<&OrderDef> {
        let k = (*self.orders.active.get(i)?)?;
        self.def.roles[i].orders.get(k)
    }

    /// The line that counts now for one craft under orders (a wave's craft may follow a list
    /// of their own).
    pub(super) fn order_now(&self, ship: ShipId) -> Option<&OrderDef> {
        let list = self.orders.tasked.iter().find(|t| t.ship == ship)?.list;
        lines(&self.def, list).get((*self.orders.active.get(list)?)?)
    }

    /// Whether the craft is under orders, which then speak for it instead of its role's
    /// `goal:` and `change:`.
    pub(super) fn is_tasked(&self, ship: ShipId) -> bool {
        self.orders.tasked.iter().any(|t| t.ship == ship)
    }

    /// Where `tug` was ordered to bring its catch to, as a role. The outer `None` says that it
    /// is under no orders, the inner one that its order names nowhere.
    pub(super) fn brings_to(&self, w: &World, tug: ShipId) -> Option<Option<usize>> {
        self.is_tasked(tug).then(|| match w.get(tug).map(|s| &s.pilot) {
            Some(Pilot::Ai(a)) => a.goal.and_then(|g| g.to),
            _ => None,
        })
    }

    /// A craft of role `i` has just come into the battle: puts it under its orders, if it has
    /// any, and says whether it has.
    pub(super) fn enlist(&mut self, w: &mut World, ship: ShipId, i: usize, k: usize) -> bool {
        let wave = self.orders.from_wave;
        let roles = self.def.roles.len();
        let list = wave.filter(|&n| !self.def.waves[n].orders.is_empty()).map_or(i, |n| roles + n);
        if lines(&self.def, list).is_empty() {
            return false;
        }
        let path = wave.and_then(|n| self.orders.paths[roles + n]).or(self.orders.paths[i]);
        let born = match w.get(ship).map(|s| &s.pilot) {
            Some(Pilot::Ai(a)) => a.def,
            _ => return false,
        };
        let tasked = Tasked { ship, role: i, list, k, path, born };
        self.orders.tasked.push(tasked.clone());
        if let Some(n) = self.orders.active[list] {
            let def = self.def.clone();
            self.give(w, &tasked, &lines(&def, list)[n]);
        }
        true
    }

    /// Sets a pilot to one line.
    fn give(&mut self, w: &mut World, t: &Tasked, line: &OrderDef) {
        let def = self.def.clone();
        let role = &def.roles[t.role];
        let Some((class, position)) = w.get(t.ship).map(|s| (s.class, s.position)) else { return };
        let rules = w.rules.clone();
        let goal = line.goal.as_ref().and_then(|g| self.goal_for(g, t.k));
        let goal = goal.map(|g| Goal { cargo: line.cargo, ..g });
        // Whom it is about, as a role: for leaders and places.
        let about = goal.map(|g| g.group);
        let going = line.goal.is_some() || line.point.is_some() || t.path.is_some();
        let ask = Ask { line: line.behaviour.as_deref(), group: role.behaviour.as_deref(), going };
        let new = match resolve(&rules, line.order, ask, rules.ship(class)) {
            Ok(b) => b.or(t.born),
            Err(e) => {
                let e = format!("roles.{}: {e}", role.name);
                if !self.orders.errors.contains(&e) {
                    self.orders.errors.push(e);
                }
                return;
            }
        };
        let leads = matches!(line.order, Order::Follow | Order::Escort);
        let leader = leads.then(|| self.newest_of(w, about, t.ship)).flatten();
        let formation = w.rules.formation(role.formation.as_deref()).clone();
        let around = matches!(line.order, Order::Patrol | Order::Circle).then(|| line.point.unwrap_or(position));
        let port = line.to.as_ref().and_then(|n| def.roles.iter().position(|r| &r.name == n)).or(role.home);
        let Some(Pilot::Ai(a)) = w.get_mut(t.ship).map(|s| &mut s.pilot) else { return };
        // A new order begins afresh: nothing of the last one is left over.
        (a.def, a.state, a.anchor, a.exit) = (new, usize::MAX, None, None);
        (a.docking, a.alongside, a.stay, a.docked, a.stops, a.housed) = (None, 0.0, None, false, 0, false);
        a.leader = leader;
        a.around = around.or(line.point);
        a.radius = line.radius;
        let flies_path = match line.order {
            Order::Travel => line.goal.is_none() && line.point.is_none(),
            Order::Behaviour => true,
            _ => false,
        };
        a.path = t.path.filter(|_| flies_path);
        a.path_at = 0;
        // Boarders are pointed by the mission's `boarding:` itself.
        if line.order != Order::Board {
            a.goal = goal;
        }
        if line.order == Order::Return {
            a.port = port;
        }
        // Each keeps its own place: behind the leader, on a charge, or beside a path.
        let slot = if leads || line.order == Order::Defend { Some(t.k) } else { t.k.checked_sub(1) };
        a.offset = slot.map_or(Vec3::ZERO, |k| formation.slot(k));
    }

    /// The newest craft of role `r` that is there, `me` not counted.
    fn newest_of(&self, w: &World, r: Option<usize>, me: ShipId) -> Option<ShipId> {
        let members = &self.roles.get(r?)?.members;
        members.iter().rev().copied().find(|&m| m != me && w.get(m).is_some())
    }

    /// One tick: lines that have come true begin to count, and those that lean on somebody
    /// look where they are.
    pub(super) fn follow_orders(&mut self, w: &mut World, out: &mut Vec<String>) {
        let def = self.def.clone();
        for n in 0..self.orders.active.len() {
            let list = lines(&def, n);
            let now = self.orders.active[n];
            let mut next = now;
            // Only later lines can change anything; the last that holds counts.
            for (k, line) in list.iter().enumerate().skip(now.map_or(0, |k| k + 1)) {
                if line.when.as_ref().is_none_or(|c| self.holds(w, c)) {
                    next = Some(k);
                }
            }
            let Some(k) = next.filter(|_| next != now) else { continue };
            self.orders.active[n] = next;
            for t in self.orders.tasked.clone().iter().filter(|t| t.list == n) {
                // (Who is in enemy hands takes no orders.)
                if !self.roles[t.role].stolen.contains(&t.ship) {
                    self.give(w, t, &list[k]);
                    // One sent off by a jump may need a jump point at the end of its way.
                    if matches!(list[k].order, Order::Travel | Order::Escape) {
                        self.mark_way_out(w, t.role);
                    }
                }
            }
        }
        for t in &self.orders.tasked {
            let Some(line) = self.orders.active[t.list].map(|k| &lines(&def, t.list)[k]) else { continue };
            let Some(Pilot::Ai(a)) = w.get(t.ship).map(|s| &s.pilot) else { continue };
            match line.order {
                // The one followed is gone, or had not come yet: take another of them.
                Order::Follow | Order::Escort if a.leader.is_none_or(|l| w.get(l).is_none()) => {
                    let about = line.goal.as_ref().and_then(|g| self.goal_for(g, t.k)).map(|g| g.group);
                    let leader = self.newest_of(w, about, t.ship);
                    if let Some(Pilot::Ai(a)) = w.get_mut(t.ship).map(|s| &mut s.pilot) {
                        a.leader = leader;
                    }
                }
                // Round a ship: the middle of the circle goes where it goes.
                Order::Patrol | Order::Circle => {
                    let at = a.goal.and_then(|g| crate::sim::tactics::objective(w, t.ship, &g));
                    let Some(at) = at.and_then(|o| w.get(o)).map(|o| o.position) else { continue };
                    if let Some(Pilot::Ai(a)) = w.get_mut(t.ship).map(|s| &mut s.pilot) {
                        a.around = Some(at);
                    }
                }
                _ => {}
            }
        }
        for e in &self.orders.errors[self.orders.told..] {
            out.push(format!("MISSION ERROR: {e}"));
        }
        self.orders.told = self.orders.errors.len();
    }
}

#[cfg(test)]
mod tests;
