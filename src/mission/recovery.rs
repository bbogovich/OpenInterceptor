//! # Recovery: who brings disabled enemies home
//!
//! A disabled craft is worth having, but somebody has to fetch it. During the battle that is
//! the work of **grapplers**: tugs of the player's side that wait outside
//! ([`crate::content::mission::MissionDef::with_grapplers`]). When an enemy craft drifts
//! helpless, one of them comes in by the jump point the player came by, takes it in tow and jumps
//! out with it. Each comes once and takes one craft. If its craft is destroyed, or gets going
//! again, it turns to the next.
//!
//! After a battle won, the rest are fetched, but only as many as there is somebody for
//! (`flight.disabled.recovery_team`): one for each grappler and each tractor beam left, and a
//! few more. The most valuable go first. What the mission itself wanted stopped or taken
//! ([`MissionRun::sought`]) always comes home and does not count.
//!
//! A craft whose engines were shot to pieces may blow up when it is pulled at
//! (`flight.breakdown.explodes`), once it is tried; never one that the mission wants.

use super::{MissionRun, World};
use crate::content::equipment::SystemKind;
use crate::content::rules::ShipKind;
use crate::script::battle::id;
use crate::script::Expr;
use crate::sim::{Pilot, ShipId};

/// Whether `e` asks for a craft of role `role` to be disabled, taken or inspected.
fn asks_for(e: &Expr, role: usize) -> bool {
    match e {
        Expr::Query(q, args) => {
            let wanted = matches!(*q, id::DISABLED | id::CAPTURED_ANY | id::INSPECTED | id::ACTIVE);
            (wanted && matches!(args.first(), Some(Expr::Num(n)) if *n as usize == role))
                || args.iter().any(|a| asks_for(a, role))
        }
        Expr::Not(a) | Expr::Neg(a) => asks_for(a, role),
        Expr::Binary(_, a, b) => asks_for(a, role) || asks_for(b, role),
        _ => false,
    }
}

impl MissionRun {
    /// Whether stopping or taking `m` is what the mission is about.
    pub(super) fn sought(&self, m: ShipId) -> bool {
        let Some(i) = self.roles.iter().position(|r| r.members.contains(&m)) else { return false };
        let goals = [&self.def.win, &self.def.secured];
        self.def.roles[i].stays_disabled || goals.into_iter().flatten().any(|e| asks_for(e, i))
    }

    /// The roles of the player's grapplers.
    fn tugs(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.def.roles.len()).filter(|&i| self.def.roles[i].grappler)
    }

    /// The enemies a grappler may be sent for: small craft that drift helpless, with nobody
    /// holding them, and not what the mission is about.
    fn adrift(&self, w: &World) -> Vec<ShipId> {
        let small = |m: ShipId| {
            w.get(m).is_some_and(|s| {
                let c = w.rules.ship(s.class);
                c.capturable && matches!(c.kind, ShipKind::Fighter | ShipKind::Freighter | ShipKind::Drone)
            })
        };
        let held = |m: ShipId| w.ships.iter().any(|x| x.alive && x.towing == Some(m));
        let all = (0..w.ships.len()).map(|i| w.id_of(i));
        // (The pods of a ship that was given up fly, but nobody in them can do anything about it.)
        let me = w.ships[self.player.index as usize].faction;
        let pod = |m: ShipId| self.is_pod(m) && w.get(m).is_some_and(|s| w.rules.hostile(me, s.faction));
        all.filter(|&m| (self.helpless(w, m) || pod(m)) && small(m) && !held(m) && !self.sought(m)).collect()
    }

    /// Calls in a grappler for each helpless craft that has none yet, and tells each in the
    /// battle which one is its own.
    pub(super) fn send_grapplers(&mut self, w: &mut World) {
        if self.def.recovers_all {
            // The base's own people see to them: none blows up, in a grappler's tow either.
            let ours = w.ships[self.player.index as usize].faction;
            w.ships.iter_mut().filter(|s| s.disabled && s.faction != ours).for_each(|s| s.tow_tried = true);
        }
        // (With a big ship to drag out they have no time for small ones.)
        if self.tugs().next().is_none() || self.tugs_claimed() {
            return;
        }
        let mut free = self.adrift(w);
        let mut idle: Vec<ShipId> = Vec::new();
        let mut working = 0;
        for i in self.tugs() {
            let r = &self.roles[i];
            working += usize::from(!r.arrived && r.due.is_some()); // on its way
            let here = r.members.first().copied().filter(|m| w.get(*m).is_some_and(|s| s.towing.is_none()));
            let Some(tug) = here else { continue };
            let Some(Pilot::Ai(a)) = w.get(tug).map(|s| &s.pilot) else { continue };
            // It keeps to the one it has, as long as that one drifts.
            match a.fetch.and_then(|m| free.iter().position(|f| *f == m)) {
                Some(k) => drop(free.swap_remove(k)),
                None => idle.push(tug),
            }
        }
        for tug in idle {
            let at = w.ships[tug.index as usize].position;
            let far = |m: &ShipId| w.ships[m.index as usize].position.distance_squared(at);
            let next = (0..free.len()).min_by(|a, b| far(&free[*a]).total_cmp(&far(&free[*b])));
            let next = next.map(|k| free.swap_remove(k));
            if let Some(Pilot::Ai(a)) = w.get_mut(tug).map(|s| &mut s.pilot) {
                (a.fetcher, a.fetch) = (true, next);
            }
        }
        // The ordinary arrivals do the rest, once the time is set: the jump point opens, and it
        // comes out.
        let waiting: Vec<usize> =
            self.tugs().filter(|&i| !self.roles[i].arrived && self.roles[i].due.is_none()).collect();
        for i in waiting.into_iter().take(free.len().saturating_sub(working)) {
            self.roles[i].due = Some(w.time + Self::notice(w, &self.def.roles[i].at).max(3.0) as f64);
        }
    }

    /// How each of the player's grapplers came through, in the order they were given: the hull
    /// it has left (0 to 1), or `None` if it was lost.
    pub fn grapplers(&self, w: &World) -> Vec<Option<f32>> {
        let one = |i: usize| match self.roles[i].members.first() {
            None => Some(self.def.roles[i].hull), // never called in
            Some(&m) => {
                let s = w.same_slot(m).then(|| &w.ships[m.index as usize]).filter(|s| s.alive || s.departed)?;
                Some((s.hull / w.rules.ship(s.class).hull.max(1.0)).clamp(0.01, 1.0))
            }
        };
        self.tugs().map(one).collect()
    }

    /// How many helpless enemies can still be fetched after the battle (`None`: all).
    fn hands(&self, w: &World) -> Option<usize> {
        if self.def.recovers_all {
            return None;
        }
        let more = w.rules.flight.disabled.as_ref()?.recovery_team? as usize;
        let tugs = self.grapplers(w).iter().flatten().count();
        // The player and the wingmen, those who have jumped out too.
        let mine = |id: ShipId, s: &crate::sim::Ship| {
            id == self.player || matches!(&s.pilot, Pilot::Ai(a) if a.leader == Some(self.player) && !a.fetcher)
        };
        let beams = (0..w.ships.len()).filter(|&i| {
            let s = &w.ships[i];
            (s.alive || s.departed) && mine(w.id_of(i), s) && s.efficiency(SystemKind::Tractor) > 0.0
        });
        let had = self.taken.iter().filter(|m| !self.sought(**m) && self.is_craft(w, **m)).count();
        Some((tugs + beams.count() + more).saturating_sub(had))
    }

    /// Not a container.
    fn is_craft(&self, w: &World, m: ShipId) -> bool {
        !w.rules.ship(w.ships[m.index as usize].class).towable
    }

    /// What `m` would fetch: what the campaign makes of its parts and its crew, else its
    /// kill points.
    fn worth(&self, w: &World, m: ShipId) -> f32 {
        let s = &w.ships[m.index as usize];
        let class = w.rules.ship(s.class);
        let Some(def) = &w.rules.strategy else { return class.kill_points };
        let price = |id: &str| def.items.iter().find(|i| i.id == id).map_or(0.0, |i| i.cost.max(i.sell_price));
        let found = def.captures.as_ref().and_then(|c| Some((c, c.craft.iter().find(|(id, ..)| *id == class.id)?)));
        let Some((captures, (_, list, crew))) = found else { return class.kill_points };
        let parts = list.as_ref().and_then(|l| captures.parts.iter().find(|(n, _)| n == l)).map_or(&[][..], |(_, p)| p);
        let of = |id: &str| parts.iter().find(|(part, _)| part == id).map_or(0.0, |(_, item)| price(item));
        let whole = |hp: f32, max: f32| max <= 0.0 || hp / max > captures.above;
        let beams = class.beams.iter().zip(&s.beam_hp).map(|(b, hp)| {
            let b = w.rules.beam(*b);
            if whole(*hp, b.hit_points) {
                of(&b.id)
            } else {
                0.0
            }
        });
        let systems = s.systems.iter().filter(|x| !x.destroyed && whole(x.hp, x.max));
        beams.sum::<f32>()
            + systems.map(|x| of(&w.rules.system(x.id).id)).sum::<f32>()
            + crew.as_deref().map_or(0.0, price)
            + class.kill_points
    }

    /// Of `found`, those there is somebody for: what the mission wanted, and then the most
    /// valuable of the others.
    pub(super) fn fetched(&self, w: &World, found: Vec<ShipId>) -> Vec<ShipId> {
        let Some(hands) = self.hands(w) else { return found };
        let (mut home, mut rest): (Vec<_>, Vec<_>) =
            found.into_iter().partition(|m| self.sought(*m) || !self.is_craft(w, *m));
        // (What somebody has in tow already is as good as home.)
        let held = |m: &ShipId| w.ships.iter().any(|x| x.alive && x.towing == Some(*m));
        rest.sort_by(|a, b| held(b).cmp(&held(a)).then(self.worth(w, *b).total_cmp(&self.worth(w, *a))));
        home.extend(rest.into_iter().take(hands));
        home
    }

    /// The team goes for what is left after the battle: one with broken engines may blow up when
    /// it is tried, and the next one takes its place.
    pub(super) fn try_wrecks(&self, w: &mut World) {
        if self.def.recovers_all {
            return;
        }
        let untried = |w: &World, m: &ShipId| w.get(*m).is_some_and(|s| s.broken_down && !s.tow_tried);
        while let Some(m) = self.prizes(w).into_iter().find(|m| !self.sought(*m) && untried(w, m)) {
            crate::sim::systems::try_wreck(w, m);
        }
    }
}

#[cfg(test)]
mod tests;
