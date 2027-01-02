//! # Superweapons in a battle
//!
//! Runs the clock of every gun described by a class's `superweapon:`
//! ([`crate::content::superweapon`]): it charges stage by stage, fires one beam at one target,
//! and breaks what the shot costs its owner. The mission says at whom and from when
//! ([`arm`]); until then the gun is a part of the hull like any other.
//!
//! ```text
//! arm ─▶ charging (clock runs) ─▶ shot (the beam stands; the target is struck) ─▶ spent
//!            │ stands still while                                                  │
//!            └ its owner is disabled                    its systems break ◀────────┘
//! ```
//!
//! A battle without one has an empty list and does nothing here: no die is thrown, so it is
//! fought exactly as before.

use super::{combat, ShipId, SimEvent, World};
use crate::content::equipment::SystemKind;
use crate::content::rules::DamageMode;
use crate::content::superweapon::{SuperDamage, Superweapon};
use glam::Vec3;

/// How far a shot reaches that has nothing left to strike, metres: out of everybody's sight.
const INTO_THE_VOID: f32 = 30_000.0;

/// One superweapon that charges, fires or has fired.
#[derive(Debug, Clone, PartialEq)]
pub struct Charge {
    /// Whose it is.
    pub firer: ShipId,
    /// The group ([`World::groups`]) it is fired at: the member nearest to it.
    pub group: usize,
    /// Seconds charged.
    pub clock: f32,
    /// It is not to fire yet, even when it is charged (the mission's `superweapon.fires:`).
    pub held: bool,
    /// It moves towards its target while it charges, so as to be this far from it, metres, when
    /// it is charged (the mission's `superweapon.closes_to:`).
    pub closes_to: Option<f32>,
    /// Craft that are struck in the same moment as the target, and where each is or was: the
    /// beam forks from the target to them. A cutscene names them; in a mission there are none.
    pub also: Vec<(ShipId, Vec3)>,
    pub shot: Option<Shot>,
    /// The beam has ended and the firer has paid for it. The entry stays: the mission asks.
    pub spent: bool,
}

/// The beam while it stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    /// Seconds since it started.
    pub age: f32,
    pub target: Option<ShipId>,
    /// Its two ends in the world.
    pub from: Vec3,
    pub to: Vec3,
    /// The target has been struck.
    pub struck: bool,
}

/// The superweapon of ship `id`, by its class.
fn gun(w: &World, id: ShipId) -> Option<&Superweapon> {
    w.rules.ship(w.get(id)?.class).superweapon.as_ref()
}

/// Ship `id` begins to charge its superweapon, for group `group`. Nothing happens if its class
/// has none, or if it is charging already.
pub fn arm(w: &mut World, id: ShipId, group: usize) {
    if gun(w, id).is_some() && !w.superweapons.iter().any(|c| c.firer == id) {
        w.superweapons.push(Charge {
            firer: id,
            group,
            clock: 0.0,
            held: false,
            closes_to: None,
            also: Vec::new(),
            shot: None,
            spent: false,
        });
    }
}

/// Seconds until `c` is charged: 0 once it is, also while it holds its shot.
pub fn time_left(w: &World, c: &Charge) -> f32 {
    match gun(w, c.firer) {
        Some(g) if c.shot.is_none() && !c.spent => (g.charge_time() - c.clock).max(0.0),
        _ => 0.0,
    }
}

/// Where the beam of a gun of `firer` starts now: the middle of its disc.
fn muzzle(w: &World, firer: ShipId, g: &Superweapon) -> (Vec3, Vec3) {
    let s = &w.ships[firer.index as usize];
    let scale = w.rules.ship(s.class).model_scale;
    (s.position + s.rotation * (g.disc.at * scale), s.rotation * g.disc.facing)
}

/// Runs one tick of every superweapon.
pub fn step(w: &mut World, dt: f32) {
    if w.superweapons.is_empty() {
        return;
    }
    // (Rust: the list is taken out of the world while it is worked on, so that the world itself
    // can be changed by what a shot does; at the end it goes back.)
    let mut list = std::mem::take(&mut w.superweapons);
    for c in list.iter_mut().filter(|c| !c.spent) {
        let Some(g) = gun(w, c.firer).cloned() else {
            // Shot down before it could fire: the threat is over.
            c.shot = None;
            continue;
        };
        match &mut c.shot {
            None => {
                if !w.ships[c.firer.index as usize].disabled {
                    if let Some(near) = c.closes_to {
                        approach(w, c, near, g.charge_time() - c.clock, dt);
                    }
                    c.clock += dt;
                }
                if c.clock >= g.charge_time() && !c.held {
                    c.shot = Some(fire(w, c.firer, c.group, &g));
                }
            }
            Some(shot) => {
                shot.age += dt;
                hold(w, c.firer, shot, &mut c.also, &g);
                if shot.age >= g.beam.time {
                    (c.shot, c.spent) = (None, true);
                    break_systems(w, c.firer, &g.breaks);
                }
            }
        }
    }
    w.superweapons = list;
}

/// Moves the firer towards its target, just fast enough to be `near` metres from it in `left`
/// seconds. It is far too large for engines and steering: it comes on in a straight line, and
/// nothing that shoots at it changes its pace.
fn approach(w: &mut World, c: &Charge, near: f32, left: f32, dt: f32) {
    let from = w.ships[c.firer.index as usize].position;
    let there = w.groups.get(c.group).map_or(&[][..], |m| m.as_slice());
    let places = there.iter().filter_map(|m| Some(w.get(*m)?.position));
    let Some(to) = places.min_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from))) else { return };
    let way = from.distance(to) - near;
    if way > 0.0 {
        // (In the last tick all that is left of the way, never beyond.)
        let step = way * (dt / left.max(dt)).min(1.0);
        w.ships[c.firer.index as usize].position += (to - from).normalize_or_zero() * step;
    }
}

/// The beam starts: at the nearest member of the group, or straight ahead with none left.
fn fire(w: &mut World, firer: ShipId, group: usize, g: &Superweapon) -> Shot {
    let (from, ahead) = muzzle(w, firer, g);
    let there = w.groups.get(group).map_or(&[][..], |m| m.as_slice());
    let there = there.iter().filter_map(|m| Some((*m, w.get(*m)?.position)));
    let far = |p: &Vec3| p.distance_squared(from);
    let nearest = there.min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)));
    w.events.push(SimEvent::SuperweaponFired { ship: firer, position: from });
    let to = nearest.map_or(from + ahead * INTO_THE_VOID, |(_, p)| p);
    Shot { age: 0.0, target: nearest.map(|(m, _)| m), from, to, struck: false }
}

/// Keeps the ends of the beam where they belong, and strikes the target, and those in `also`
/// with it, when it is time.
fn hold(w: &mut World, firer: ShipId, shot: &mut Shot, also: &mut [(ShipId, Vec3)], g: &Superweapon) {
    shot.from = muzzle(w, firer, g).0;
    // (Once the target is gone the beam goes on to where it was.)
    let target = shot.target.filter(|t| w.get(*t).is_some());
    if let Some(t) = target {
        shot.to = w.ships[t.index as usize].position;
    }
    for (id, at) in also.iter_mut() {
        *at = w.get(*id).map_or(*at, |s| s.position);
    }
    if shot.struck || shot.age < g.beam.hits_after {
        return;
    }
    // All of them in this one tick.
    for target in target.into_iter().chain(also.iter().map(|(id, _)| *id)) {
        shot.struck = true;
        // Whatever shots landed earlier in this tick: this one is nobody's but the firer's.
        let before = w.striker.replace(firer);
        match g.damage {
            SuperDamage::Destroy => combat::blow_up(w, target),
            SuperDamage::Points(n) => combat::apply_hit(w, target, n, shot.from, DamageMode::Normal, 1.0),
        }
        w.striker = before;
    }
}

/// Destroys the `kinds` of systems of ship `id` for good: nothing repairs them.
fn break_systems(w: &mut World, id: ShipId, kinds: &[SystemKind]) {
    let Some(s) = w.get_mut(id) else { return };
    let mut gone = Vec::new();
    for (k, sys) in s.systems.iter_mut().enumerate().filter(|(_, sys)| kinds.contains(&sys.kind)) {
        sys.set_hp(0.0);
        (sys.destroyed, sys.offline, sys.on) = (true, true, false);
        gone.push(k);
    }
    if kinds.contains(&SystemKind::Shields) {
        // No generator, no banks to fill: the bare hull is left.
        (s.shield_max, s.shield_fore, s.shield_aft) = (0.0, 0.0, 0.0);
    }
    s.burnt_out |= kinds.contains(&SystemKind::Engines);
    for system in gone {
        let condition = super::Condition::Destroyed;
        w.events.push(SimEvent::SystemChanged { ship: id, system, condition, repaired: false });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::Ruleset;
    use crate::sim::test_support::{rules, shapes};
    use crate::sim::{ai, Pilot, TICK};
    use glam::Quat;
    use std::sync::Arc;

    /// A world with a gun of `text` on the class `raider`, 1 km from a group of two `fighter`s.
    fn battle(text: &str) -> (World, ShipId, [ShipId; 2]) {
        let mut r: Ruleset = (*rules()).clone();
        let owner = r.ship_id("raider").unwrap();
        r.ships[owner.0 as usize].superweapon = Some(crate::content::superweapon::tests::weapon(text).unwrap());
        let prey = r.ship_id("fighter").unwrap();
        let (r, mut ids) = (Arc::new(r), Vec::new());
        let mut w = World::new(r.clone(), shapes(&r), 1);
        for (class, at) in [(owner, Vec3::ZERO), (prey, Vec3::Z * 3000.0), (prey, Vec3::X * 1000.0)] {
            let idle = Pilot::Ai(ai::AiState::new(ai::Behaviour::Idle, None, Vec3::ZERO));
            let faction = r.ship(class).faction;
            ids.push(w.spawn(class, faction, "x", at, Quat::IDENTITY, idle));
        }
        w.groups.push(vec![ids[1], ids[2]]);
        (w, ids[0], [ids[1], ids[2]])
    }

    fn run(w: &mut World, seconds: f32) -> Vec<SimEvent> {
        let mut seen = Vec::new();
        for _ in 0..(seconds / TICK).round() as usize {
            w.step();
            seen.extend(w.events.iter().cloned());
        }
        seen
    }

    const GUN: &str = "stages: [{time: 1s}, {time: 1s, look: burning}]\nbeam: {time: 1s, hits_after: 0.5s}\nbreaks: [shields, engines]\n";

    #[test]
    fn it_charges_fires_once_and_breaks() {
        let (mut w, ring, [far, near]) = battle(GUN);
        run(&mut w, 3.0);
        assert!(w.superweapons.is_empty(), "nobody has given it a target");
        arm(&mut w, ring, 0);
        arm(&mut w, ring, 0);
        assert_eq!(w.superweapons.len(), 1);
        run(&mut w, 1.9);
        assert!(w.superweapons[0].shot.is_none() && time_left(&w, &w.superweapons[0]) < 0.2);
        let seen = run(&mut w, 0.4);
        assert!(seen.iter().any(|e| matches!(e, SimEvent::SuperweaponFired { ship, .. } if *ship == ring)));
        assert!(w.get(near).is_some(), "the beam has only just started");
        run(&mut w, 0.5);
        assert!(w.get(near).is_none() && w.get(far).is_some(), "the nearest one, and only that");
        assert!(w.credits.contains(&(ring, near)));
        assert!(!w.get(ring).unwrap().disabled, "the beam still stands");
        run(&mut w, 1.0);
        let s = w.get(ring).unwrap();
        assert!(w.superweapons[0].spent && s.burnt_out && s.disabled && !s.broken_down);
        assert_eq!((s.shield_max, s.shield_fore, s.shield_aft), (0.0, 0.0, 0.0));
        // For good, and never another shot.
        let seen = run(&mut w, 400.0);
        let s = w.get(ring).unwrap();
        assert!(s.disabled && s.shield_fore == 0.0);
        assert!(!seen.iter().any(|e| matches!(e, SimEvent::SuperweaponFired { .. } | SimEvent::Recovered { .. })));
        assert!(w.get(far).is_some());
    }

    #[test]
    fn those_named_with_the_target_are_struck_in_the_same_tick() {
        let (mut w, ring, [far, near]) = battle(GUN);
        arm(&mut w, ring, 0);
        w.superweapons[0].also = vec![(far, Vec3::ZERO)];
        let mut lost = Vec::new();
        for _ in 0..180 {
            w.step();
            let n = w.events.iter().filter(|e| matches!(e, SimEvent::Destroyed { .. })).count();
            lost.extend((n > 0).then_some(n));
        }
        assert_eq!(lost, [2], "one tick, both of them");
        assert!(w.get(near).is_none() && w.get(far).is_none());
    }

    #[test]
    fn a_stopped_firer_does_not_charge_and_a_dead_one_never_fires() {
        let (mut w, ring, [_, near]) = battle(GUN);
        arm(&mut w, ring, 0);
        w.get_mut(ring).unwrap().unpowered = true;
        run(&mut w, 5.0);
        assert!(w.superweapons[0].clock < 0.1);
        w.get_mut(ring).unwrap().unpowered = false;
        run(&mut w, 1.0);
        assert!(w.superweapons[0].clock > 0.8);
        combat::blow_up(&mut w, ring);
        run(&mut w, 5.0);
        assert!(w.get(near).is_some() && !w.superweapons[0].spent);
    }

    #[test]
    fn without_a_target_it_fires_into_the_void_and_still_breaks() {
        let (mut w, ring, prey) = battle(GUN);
        arm(&mut w, ring, 0);
        prey.iter().for_each(|p| combat::blow_up(&mut w, *p));
        run(&mut w, 2.5);
        let shot = w.superweapons[0].shot.unwrap();
        assert!(shot.target.is_none() && shot.to.z < -20_000.0, "straight ahead");
        run(&mut w, 1.0);
        assert!(w.get(ring).unwrap().burnt_out);
    }

    #[test]
    fn points_of_damage_go_the_usual_way() {
        let (mut w, ring, [_, near]) = battle("stages: [{time: 0.1s}]\ndamage: 5\nbeam: {time: 0.2s}\n");
        let whole = |w: &World| w.get(near).map(|s| s.hull + s.armor + s.shield_fore + s.shield_aft).unwrap();
        let before = whole(&w);
        arm(&mut w, ring, 0);
        run(&mut w, 0.3);
        assert!(whole(&w) < before);
        run(&mut w, 0.5);
        assert!(!w.get(ring).unwrap().burnt_out, "it breaks nothing here");
    }
}
