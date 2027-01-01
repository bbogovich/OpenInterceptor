//! # A disabled capital ship, and who gets it (`claim:`)
//!
//! A big ship drifts without engines. Its owners and their enemies each send **recovery craft**:
//! a rescue ship, which does all the work in one visit, or shuttles, of which the first takes the
//! ship over and the second repairs it, or tugs, which drag it out together. The next kind comes
//! only when the one before is lost. Whoever has the ship repaired flies it to a jump point, and
//! the others can stop it again on the way there.
//!
//! When its owners have nobody left to send, the crew does not hand the ship over: they take to
//! the pods and set it to blow up. Somebody quick enough can still dock and stop that.
//!
//! Like [boarding](super::boarding) this file keeps the books and tells the pilots whom to fly
//! to; flying, docking and towing are theirs ([`crate::sim`]).

use super::boarding::{change_side, set_course};
use super::{MissionRun, World};
use crate::content::equipment::SystemKind;
use crate::content::mission::ClaimDef;
use crate::content::rules::FactionId;
use crate::sim::tactics::{Goal, GoalKind};
use crate::sim::{Pilot, ShipId};

/// How many visits of shuttles it takes: one for the bridge, one for the engines.
const VISITS: u32 = 2;

/// The state of a mission's claim.
#[derive(Debug, Clone, Default)]
pub struct Claim {
    /// The group with the ship in it while there is something to dock with.
    group: usize,
    /// Whose it is: an index into `sides:`.
    holder: usize,
    /// What the holder has done of the repairs.
    visits: u32,
    /// The side whose tugs are dragging it, when there are enough of them.
    pulled_by: Option<usize>,
    /// When it blows up.
    fuse: Option<f64>,
    /// Its owners have given it up (and so it stays).
    abandoned: bool,
    /// The player's grapplers are busy with it.
    tugging: bool,
    /// It is over, and everybody has been sent home.
    settled: bool,
}

/// How the race for the ship stands when the battle ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimEnd {
    /// The player's side has it.
    Ours,
    /// Somebody else has it.
    Theirs,
    Destroyed,
    /// It drifts there still.
    Adrift,
}

/// What the campaign is told of it.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimReport {
    /// Its ship class.
    pub class: String,
    pub end: ClaimEnd,
    /// The hull it has left, 0 to 1.
    pub hull: f32,
}

impl MissionRun {
    /// The ship of the mission's `claim:`, once it is there.
    pub(super) fn hulk(&self) -> Option<ShipId> {
        self.def.claim.as_ref().and_then(|c| self.roles[c.ship].members.first().copied())
    }

    /// Whether role `i` is that ship's.
    pub(super) fn is_claimed(&self, i: usize) -> bool {
        self.def.claim.as_ref().is_some_and(|c| c.ship == i)
    }

    /// Whether `m` is one of its escape pods.
    pub(super) fn is_pod(&self, m: ShipId) -> bool {
        let pods = self.def.claim.as_ref().and_then(|c| c.pods);
        pods.is_some_and(|p| self.roles[p].members.contains(&m))
    }

    /// Whether the player's grapplers have no time for anything else.
    pub(super) fn tugs_claimed(&self) -> bool {
        self.claim.tugging
    }

    /// Makes room for its group. Called once, before anybody arrives.
    pub(super) fn prepare_claim(&mut self, w: &mut World) {
        if self.def.claim.is_some() {
            self.claim.group = w.groups.len().max(self.def.roles.len());
            w.groups.resize(self.claim.group + 1, Vec::new());
        }
    }

    /// The ship as it is found: no engines, no shields, and no power for its guns.
    pub(super) fn lay_hulk(&mut self, w: &mut World) {
        let run = self.def.clone();
        let (Some(def), Some(ship)) = (&run.claim, self.hulk()) else { return };
        let class = w.ships[ship.index as usize].class;
        let need = def.tugs_to_move(&w.rules.ship(class).id);
        let Some(s) = w.get_mut(ship) else { return };
        for sys in &mut s.systems {
            if matches!(sys.kind, SystemKind::Engines | SystemKind::Manoeuvring) {
                sys.set_hp(0.0);
            }
        }
        (s.shield_max, s.shield_fore, s.shield_aft) = (0.0, 0.0, 0.0);
        (s.stays_disabled, s.disabled, s.spared, s.unpowered) = (true, true, true, true);
        s.tugs_needed = need;
        (s.velocity, s.throttle) = (glam::Vec3::ZERO, 0.0);
    }

    /// One tick of the race.
    pub(super) fn race(&mut self, w: &mut World, lines: &mut Vec<String>) {
        let run = self.def.clone();
        let (Some(def), Some(ship)) = (&run.claim, self.hulk()) else { return };
        self.claim.tugging = false;
        let Some(helpless) = w.get(ship).map(|s| s.disabled) else {
            w.groups[self.claim.group].clear();
            if w.same_slot(ship) && w.ships[ship.index as usize].departed {
                // (Dragged out, it belongs to whoever did the dragging.)
                if let Some(side) = self.claim.pulled_by {
                    self.claim.holder = side;
                }
            }
            if !std::mem::replace(&mut self.claim.settled, true) {
                self.send_home(w, def);
            }
            return;
        };
        self.power_guns(w, ship, helpless);
        self.visits(w, def, ship, lines);
        // (It may be under way since a moment ago.)
        let helpless = helpless && w.get(ship).is_some_and(|s| s.disabled) && self.claim.visits < VISITS;
        w.groups[self.claim.group] = if helpless { vec![ship] } else { Vec::new() };
        if !helpless {
            (self.claim.pulled_by, self.claim.fuse) = (None, None);
            self.cast_off(w, def);
            keep_drive(w, ship);
            // Stopped again, it needs all the work again.
            let down = w.get(ship).is_some_and(|s| s.disabled);
            if down && self.claim.visits >= VISITS {
                self.claim.visits = 1;
            }
            return;
        }
        let waiting: Vec<bool> = (0..def.sides.len()).map(|k| self.call_crews(w, def, k, ship)).collect();
        self.claim.pulled_by = (0..def.sides.len()).find(|&k| {
            let side = w.rules.faction_id(&def.sides[k].faction);
            side.is_some_and(|f| crate::sim::systems::enough_tugs(w, ship, f))
        });
        self.burn_fuse(w, def, ship, &waiting, lines);
    }

    /// The ship is under way: whoever still lies alongside or has her in tow lets go of her.
    fn cast_off(&self, w: &mut World, def: &ClaimDef) {
        let ship = self.hulk();
        for s in w.ships.iter_mut().filter(|s| s.alive && s.towing.is_some() && s.towing == ship) {
            // (Only the tugs: what the player holds is up to the player.)
            if let Pilot::Ai(st) = &mut s.pilot {
                if !st.fetcher {
                    continue;
                }
                (st.fetch, s.towing) = (None, None);
                s.systems.iter_mut().filter(|x| x.kind == SystemKind::Tractor).for_each(|x| x.on = false);
            }
        }
        for m in def.sides.iter().flat_map(|s| s.crews()).flat_map(|r| self.roles[r].members.iter()) {
            if let Some(Pilot::Ai(st)) = w.get_mut(*m).map(|s| &mut s.pilot) {
                if !st.docked {
                    (st.docking, st.alongside, st.stops) = (None, 0.0, 0);
                }
            }
        }
    }

    /// Whoever has stayed alongside long enough has done its part.
    fn visits(&mut self, w: &mut World, def: &ClaimDef, ship: ShipId, lines: &mut Vec<String>) {
        for (k, side) in def.sides.iter().enumerate() {
            let Some(faction) = w.rules.faction_id(&side.faction) else { continue };
            let crews = [(side.rescue, VISITS), (side.shuttles, 1)];
            for (role, work) in crews.into_iter().filter_map(|(r, n)| Some((r?, n))) {
                for id in self.roles[role].members.clone() {
                    let Some(s) = w.get(id) else { continue };
                    let Pilot::Ai(st) = &s.pilot else { continue };
                    // (`docking` is emptied below, so that no visit counts twice.)
                    if !st.docked || st.docking != Some(ship) || s.disabled || s.yielded {
                        continue;
                    }
                    let open = self.claim.visits < VISITS && w.get(ship).is_some_and(|s| s.disabled);
                    if let Some(Pilot::Ai(st)) = w.get_mut(id).map(|s| &mut s.pilot) {
                        st.docking = None;
                        if !open {
                            // Somebody was quicker: it waits for another chance.
                            (st.docked, st.alongside, st.stops) = (false, 0.0, 0);
                            continue;
                        }
                    }
                    self.visited(w, def, k, faction, work, ship, lines);
                }
            }
        }
    }

    /// Side `k` has done `work` visits' worth aboard the ship.
    #[allow(clippy::too_many_arguments)] // one caller; a struct for it would only be unpacked again
    fn visited(
        &mut self,
        w: &mut World,
        def: &ClaimDef,
        k: usize,
        faction: FactionId,
        work: u32,
        ship: ShipId,
        lines: &mut Vec<String>,
    ) {
        let side = &def.sides[k];
        let name = w.ships[ship.index as usize].name.clone();
        let mut tell = |line: &Option<String>| lines.extend(line.iter().map(|l| l.replace("{name}", &name)));
        if self.claim.holder != k {
            (self.claim.holder, self.claim.visits) = (k, 0);
            change_side(w, ship, faction);
            tell(&side.taken);
        }
        // (Whoever is aboard stops the countdown.)
        self.claim.fuse = None;
        self.claim.visits += work;
        if self.claim.visits < VISITS {
            return;
        }
        let at = w.ships[ship.index as usize].position;
        let far = |p: &glam::Vec3| p.distance_squared(at);
        let way = w.jump_points.iter().map(|j| j.at).min_by(|a, b| far(a).total_cmp(&far(b)));
        let flees = w.rules.behaviour_id(&def.flees);
        let Some(s) = w.get_mut(ship) else { return };
        crate::sim::systems::restart(s, def.repair);
        // (At once, so that nobody counts it as helpless for the rest of this tick.)
        (s.disabled, s.spared, s.wanted_whole) = (false, false, true);
        set_course(s, flees, way);
        tell(&side.repaired);
        self.power_guns(w, ship, false);
    }

    /// Its guns run on the same power as its engines, which stays off until somebody has been
    /// aboard: no damage control brings it back.
    fn power_guns(&self, w: &mut World, ship: ShipId, helpless: bool) {
        for s in w.ships.iter_mut().filter(|s| s.mount.is_some_and(|(hub, _, _)| hub == ship)) {
            s.unpowered = helpless;
        }
        // While it drifts, everybody wants it whole.
        if let Some(s) = w.get_mut(ship) {
            (s.spared, s.unpowered) = (helpless, helpless);
        }
    }

    /// Calls the next of side `k`'s craft when it is their turn and tells those who are there
    /// where the ship is. False when the side has nobody left to send.
    fn call_crews(&mut self, w: &mut World, def: &ClaimDef, k: usize, ship: ShipId) -> bool {
        let side = &def.sides[k];
        let mut wait = side.first.unwrap_or(def.first);
        for role in side.crews() {
            if self.def.roles[role].count.1 == 0 {
                continue; // there is none of that kind
            }
            if !self.roles[role].arrived {
                if self.roles[role].due.is_none() {
                    let notice = Self::notice(w, &self.def.roles[role].at);
                    self.roles[role].due = Some(w.time + wait.max(notice) as f64);
                }
                return true;
            }
            wait = def.next;
            let busy: Vec<ShipId> = self.roles[role].members.iter().copied().filter(|m| at_work(w, *m)).collect();
            if busy.is_empty() {
                continue;
            }
            for m in busy {
                let Some(Pilot::Ai(st)) = w.get_mut(m).map(|s| &mut s.pilot) else { continue };
                if side.tugs == Some(role) {
                    (st.fetcher, st.fetch) = (true, Some(ship));
                } else {
                    st.goal = Some(alongside(self.claim.group));
                }
            }
            return true;
        }
        side.grapplers && self.call_grapplers(w, ship, wait)
    }

    /// The player's own grapplers, if there are enough of them for a ship of this size.
    fn call_grapplers(&mut self, w: &mut World, ship: ShipId, wait: f32) -> bool {
        let need = w.ships[ship.index as usize].tugs_needed as usize;
        let of_use = |m: ShipId| w.get(m).is_some_and(|s| !s.disabled && s.towing.is_none_or(|t| t == ship));
        let all = (0..self.def.roles.len()).filter(|&i| self.def.roles[i].grappler);
        let free = all.filter(|&i| self.roles[i].members.first().map_or(!self.roles[i].arrived, |m| of_use(*m)));
        let free: Vec<usize> = free.collect();
        if free.len() < need {
            return false;
        }
        self.claim.tugging = true;
        for i in free {
            match self.roles[i].members.first().copied() {
                Some(m) => {
                    if let Some(Pilot::Ai(st)) = w.get_mut(m).map(|s| &mut s.pilot) {
                        (st.fetcher, st.fetch) = (true, Some(ship));
                    }
                }
                None if self.roles[i].due.is_none() => {
                    let notice = Self::notice(w, &self.def.roles[i].at);
                    self.roles[i].due = Some(w.time + wait.max(notice) as f64);
                }
                None => {}
            }
        }
        true
    }

    /// The crew's last order: to the pods, and the fuse is lit.
    fn burn_fuse(&mut self, w: &mut World, def: &ClaimDef, ship: ShipId, waiting: &[bool], lines: &mut Vec<String>) {
        let c = &mut self.claim;
        // Those who have taken it do not blow it up while somebody can still bring it home.
        let given_up = !waiting[c.holder] && (c.holder == 0 || !waiting.contains(&true));
        if c.fuse.is_none() && given_up && c.pulled_by.is_none() {
            c.fuse = Some(w.time + def.fuse as f64);
            if !std::mem::replace(&mut c.abandoned, true) {
                let name = &w.ships[ship.index as usize].name;
                lines.extend(def.abandoned.iter().map(|l| l.replace("{name}", name)));
                if let Some(p) = def.pods.filter(|p| !self.roles[*p].arrived) {
                    self.roles[p].due = Some(w.time);
                }
            }
        }
        if self.claim.fuse.is_some_and(|t| w.time >= t) {
            // (Nobody's kill.)
            let before = w.striker.take();
            crate::sim::combat::blow_up(w, ship);
            w.striker = before;
        }
    }

    /// Nothing left to do here for any of the recovery craft.
    fn send_home(&mut self, w: &mut World, def: &ClaimDef) {
        let home = w.rules.behaviour_id(&def.leaves);
        for m in def.sides.iter().flat_map(|s| s.crews()).flat_map(|r| self.roles[r].members.clone()) {
            if let Some(s) = w.get_mut(m).filter(|s| matches!(&s.pilot, Pilot::Ai(a) if !a.docked)) {
                set_course(s, home, None);
                if let Pilot::Ai(st) = &mut s.pilot {
                    (st.fetcher, st.fetch) = (false, None);
                }
            }
        }
    }

    /// A pod that somebody has in tow gives up.
    pub(super) fn hold_pods(&self, w: &mut World) {
        let Some(pods) = self.def.claim.as_ref().and_then(|c| c.pods) else { return };
        for &m in &self.roles[pods].members {
            let theirs = w.ships[m.index as usize].faction;
            let held = w.ships.iter().any(|x| x.alive && x.towing == Some(m) && w.rules.hostile(x.faction, theirs));
            if let Some(s) = w.get_mut(m).filter(|_| held) {
                let drives = |k| matches!(k, SystemKind::Engines | SystemKind::Manoeuvring);
                s.systems.iter_mut().filter(|x| drives(x.kind)).for_each(|x| x.set_hp(0.0));
                (s.disabled, s.stays_disabled, s.yielded) = (true, true, true);
                // (A jump it had begun already is off.)
                s.hyperspace = None;
            }
        }
    }

    /// Whether the ship has left the battle, and then whether in the player's side's hands.
    pub(super) fn hulk_away(&self, w: &World) -> Option<bool> {
        let (def, ship) = (self.def.claim.as_ref()?, self.hulk()?);
        let away = w.same_slot(ship) && w.ships[ship.index as usize].departed;
        away.then(|| self.holds_hulk(w, def))
    }

    fn holds_hulk(&self, w: &World, def: &ClaimDef) -> bool {
        let side = self.claim.pulled_by.unwrap_or(self.claim.holder);
        w.rules.faction_id(&def.sides[side].faction) == Some(w.ships[self.player.index as usize].faction)
    }

    /// Whether the ship's owners have given it up.
    pub(super) fn hulk_abandoned(&self) -> bool {
        self.claim.abandoned
    }

    /// How it stands, for the campaign.
    pub fn claim_report(&self, w: &World) -> Option<ClaimReport> {
        let (def, ship) = (self.def.claim.as_ref()?, self.hulk()?);
        let s = &w.ships[ship.index as usize];
        let end = match w.same_slot(ship) && (s.alive || s.departed) {
            false => ClaimEnd::Destroyed,
            // (Repaired and on its way, it will get there.)
            true if s.departed || !s.disabled => match self.holds_hulk(w, def) {
                true => ClaimEnd::Ours,
                false => ClaimEnd::Theirs,
            },
            true => ClaimEnd::Adrift,
        };
        let class = w.rules.ship(s.class);
        Some(ClaimReport { class: class.id.clone(), end, hull: (s.hull / class.hull.max(1.0)).clamp(0.0, 1.0) })
    }
}

/// Only her engines stop a ship on her way out: with a hole in the hyperdrive instead she would
/// fly in circles at the jump point for ever.
fn keep_drive(w: &mut World, ship: ShipId) {
    let Some(s) = w.get_mut(ship) else { return };
    let drive = s.systems.iter_mut().find(|x| x.kind == SystemKind::Hyperdrive);
    if let Some(d) = drive.filter(|d| d.hp < d.max * 0.5) {
        (d.destroyed, d.offline) = (false, false);
        d.set_hp(d.max * 0.5);
    }
}

/// Whether `m` can still do its part: in the battle, able to fly, and not done yet.
fn at_work(w: &World, m: ShipId) -> bool {
    let done = |s: &crate::sim::Ship| matches!(&s.pilot, Pilot::Ai(a) if a.docked);
    w.get(m).is_some_and(|s| !s.disabled && !s.yielded && !done(s))
}

/// To the ship in `group`. (To guard is not to shoot at it.)
fn alongside(group: usize) -> Goal {
    let (leash, respond, near_me, share, to) = (None, None, None, None, None);
    Goal { kind: GoalKind::Guard, group, leash, respond, near_me, share, at_least: 0, to, cargo: false }
}
