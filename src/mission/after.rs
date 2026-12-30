//! # After the result
//!
//! A mission's result can be in while enemies are still about: the convoy has made its jump,
//! but its attackers are here yet. With `flight.stay_for_enemies` the battle then goes on
//! until the last of them is destroyed or gone, or the player leaves - by a jump point, since
//! there is still somebody who would stop it anywhere else. What has been decided
//! stays decided; only the bookkeeping (kills, losses, the player's craft) keeps counting.

use super::{MissionRun, World};
use crate::content::rules::ShipKind;
use crate::content::scenario::AiRole;

impl MissionRun {
    /// How many enemies can still fight: armed craft with a pilot of their own. Not those shot
    /// helpless or given up, nor what never leaves its place (stations, turrets, mines), or a
    /// battle beside a hostile base would never end.
    pub fn enemies_left(&self, w: &World) -> usize {
        let me = w.ships[self.player.index as usize].faction;
        w.ships
            .iter()
            .enumerate()
            // (A stolen ship is somebody to stop, not somebody to fight.)
            .filter(|(i, _)| !self.is_stolen(w.id_of(*i)))
            .map(|(_, s)| s)
            .filter(|s| s.alive && !s.disabled && !s.yielded && s.mount.is_none())
            .filter(|s| w.rules.hostile(me, s.faction) && matches!(s.pilot, crate::sim::Pilot::Ai(_)))
            .filter(|s| {
                let fixed = matches!(
                    w.rules.ship(s.class).kind,
                    ShipKind::Station | ShipKind::Ground | ShipKind::Mine | ShipKind::Debris | ShipKind::Probe
                );
                !fixed && crate::sim::tactics::armed(w, s)
            })
            .count()
    }

    /// The enemy craft that come out of the battle, by class and with the hull they have left:
    /// those still flying or gone on their own. Not those shot helpless or given up, nor what
    /// never leaves its place.
    /// Those of its roles that had not entered yet are among them, whole.
    pub fn enemies_alive(&self, w: &World) -> Vec<(String, f32)> {
        let me = w.ships[self.player.index as usize].faction;
        let flies = |kind: ShipKind| {
            !matches!(kind, ShipKind::Station | ShipKind::Ground | ShipKind::Mine | ShipKind::Debris | ShipKind::Probe)
        };
        let out = |s: &&crate::sim::Ship| {
            let there = s.departed || (s.alive && !s.disabled && !s.yielded);
            let theirs = w.rules.hostile(me, s.faction) && matches!(s.pilot, crate::sim::Pilot::Ai(_));
            there && theirs && s.mount.is_none() && flies(w.rules.ship(s.class).kind)
        };
        let left = |s: &crate::sim::Ship| {
            let class = w.rules.ship(s.class);
            // (At least a little: with none it would not be here.)
            (class.id.clone(), (s.hull / class.hull.max(1.0)).clamp(0.02, 1.0))
        };
        let mut band: Vec<(String, f32)> = {
            let ours = |(i, _): &(usize, &crate::sim::Ship)| !self.is_stolen(w.id_of(*i));
            w.ships.iter().enumerate().filter(ours).map(|(_, s)| s).filter(out).map(left).collect()
        };
        for (role, run) in self.def.roles.iter().zip(&self.roles) {
            let theirs = role.ai == AiRole::Enemy && !role.protect && role.faction.is_none();
            let class = role.classes.first().and_then(|c| w.rules.ships.iter().find(|s| &s.id == c));
            if let Some(class) = class.filter(|c| theirs && !run.arrived && flies(c.kind)) {
                band.extend((0..role.count.0).map(|_| (class.id.clone(), 1.0)));
            }
        }
        band
    }

    /// How many enemies keep a battle going that is won or lost (`flight.stay_for_enemies`): 0
    /// once none is left, the player's craft is out of it, or the battle itself is over.
    pub fn enemies_holding(&self, w: &World) -> usize {
        let decided = self.debrief.is_some() || self.secured;
        let over = w.battle_over_at.is_some_and(|t| w.time >= t);
        if !w.rules.flight.stay_for_enemies || !decided || over || self.player_out(w) {
            return 0;
        }
        self.enemies_left(w)
    }

    /// The player leaves by the pause menu; with `gives_up` the craft stays behind. A battle that
    /// is won and goes on (`secured`) ends here, as won. One that is not decided does not: the
    /// caller reports a retreat.
    pub fn leave(&mut self, w: &mut World, gives_up: bool) {
        if self.secured && self.debrief.is_none() {
            self.leaving = true;
            self.update(w);
        }
        if let Some(d) = &mut self.debrief {
            d.player_lost |= gives_up;
        }
    }

    /// Whether the player's craft has left the battle or been destroyed.
    pub fn player_out(&self, w: &World) -> bool {
        w.get(self.player).is_none()
    }

    /// Whether the player has jumped out, which ends a decided battle at once.
    pub fn player_departed(&self, w: &World) -> bool {
        w.same_slot(self.player) && w.ships[self.player.index as usize].departed
    }

    /// One tick once the result is in: the count goes on, the result does not change.
    pub(super) fn aftermath(&mut self, w: &mut World) {
        self.hold_prizes(w);
        if !w.rules.flight.stay_for_enemies || self.debrief.as_ref().is_none_or(|d| d.result == "retreat") {
            return;
        }
        self.count(w);
        let me = &w.ships[self.player.index as usize];
        let killed =
            !w.same_slot(self.player) || (!me.departed && (!me.alive || me.pilot_health.is_some_and(|h| h < 0.0)));
        let ships = self.ship_reports(w);
        let destroyed = self.destroyed.iter().chain(&self.mines).cloned().collect();
        // (Taken out for the time being, so that `self` is free to be read.)
        let Some(mut d) = self.debrief.take() else { return };
        d.player_lost |= killed;
        (d.kills, d.losses) = (self.kills, self.losses);
        (d.destroyed, d.lost, d.ships) = (destroyed, self.lost.clone(), ships);
        self.debrief = Some(d);
    }
}
