//! Unit tests of `sim/combat.rs`.

use super::*;
use crate::content::rules::FactionId;
use crate::sim::collision::{Shape, TriMesh};
use crate::sim::test_support::{rules, world};
use crate::sim::{Pilot, TICK};
use glam::Quat;
use std::sync::Arc;

fn duel() -> (World, ShipId, ShipId) {
    let mut w = world();
    let f = w.rules.ship_id("fighter").unwrap();
    let r = w.rules.ship_id("raider").unwrap();
    let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    let foe = w.spawn(r, FactionId(1), "foe", Vec3::new(0.0, 0.0, -300.0), Quat::IDENTITY, Pilot::External);
    (w, me, foe)
}

/// The foe's front (−Z) and back, as impact points.
fn ahead_of(w: &World, id: ShipId) -> Vec3 {
    let s = w.get(id).unwrap();
    s.position + s.forward() * 5.0
}
fn behind(w: &World, id: ShipId) -> Vec3 {
    let s = w.get(id).unwrap();
    s.position - s.forward() * 5.0
}

#[test]
fn accumulator_shields_turn_ordinary_hits_into_shield() {
    let (mut w, _, foe) = duel();
    let front = ahead_of(&w, foe);
    let mut r = (*w.rules).clone();
    r.ships[w.get(foe).unwrap().class.0 as usize].accumulator_shields = true;
    w.rules = Arc::new(r);
    w.get_mut(foe).unwrap().shield_fore = 20.0;
    // D-03: a 40-point hit on the raised bank does no damage and adds 10 (a quarter).
    apply_damage(&mut w, foe, 40.0, front);
    let s = w.get(foe).unwrap();
    assert_eq!((s.shield_fore, s.armor, s.hull), (30.0, 50.0, 100.0));
    // Never above the bank's maximum (40).
    apply_damage(&mut w, foe, 400.0, front);
    assert_eq!(w.get(foe).unwrap().shield_fore, 40.0);
    // A bank at 0 takes the hit as usual; a Permeator's halves are not ordinary hits.
    w.get_mut(foe).unwrap().shield_fore = 0.0;
    apply_damage(&mut w, foe, 30.0, front);
    assert_eq!(w.get(foe).unwrap().armor, 20.0);
    w.get_mut(foe).unwrap().shield_fore = 40.0;
    apply_damage_mode(&mut w, foe, 20.0, front, DamageMode::Permeator);
    let s = w.get(foe).unwrap();
    assert_eq!((s.shield_fore, s.armor), (30.0, 10.0), "10 to the shield, 10 past it to the armour");
}

#[test]
fn permeator_and_enveloping_split_their_damage_as_the_original() {
    // Per-side armour: a fore and an aft bank of 50 each.
    let (mut w, _, foe) = duel_with(|d| d.armor = ArmorMode::PerSide);
    let (front, back) = (ahead_of(&w, foe), behind(&w, foe));
    // D-07 Permeator from ahead, 60: 30 into the fore shield (40 → 10), 30 past it into
    // the fore armour (50 → 20).
    apply_damage_mode(&mut w, foe, 60.0, front, DamageMode::Permeator);
    let s = w.get(foe).unwrap();
    assert_eq!((s.shield_fore, s.armor, s.shield_aft, s.armor_aft, s.hull), (10.0, 20.0, 40.0, 50.0, 100.0));
    // Enveloping from behind, 120: 60 runs the fore chain (shield 10, armour 20, hull 30)
    // and 60 the aft chain (shield 40, armour 20), whatever side was struck.
    apply_damage_mode(&mut w, foe, 120.0, back, DamageMode::Enveloping);
    let s = w.get(foe).unwrap();
    assert_eq!((s.shield_fore, s.armor, s.shield_aft, s.armor_aft, s.hull), (0.0, 0.0, 0.0, 30.0, 70.0));
}

#[test]
fn tachyon_hits_skip_armour_and_hull_and_slow_the_repair() {
    use crate::content::equipment::{SystemHit, SystemRoll, SystemTable};
    let (mut w, _, foe) = duel_with(|d| {
        d.tachyon_table = Some(SystemTable {
            tries: 5,
            rolls: vec![SystemRoll { chance: 1.0, hit: SystemHit::System(SystemKind::Engines), carry: false }],
        })
    });
    let front = ahead_of(&w, foe);
    let engine = |w: &World| w.get(foe).unwrap().system(SystemKind::Engines).unwrap().1.hp;
    // D-04: 50 at a 40-point bank: the bank stops 40 (1:1), the 10 left strike the
    // engine; armour and hull are untouched.
    tachyon_hit(&mut w, foe, 50.0, front, 10.0);
    let s = w.get(foe).unwrap();
    assert_eq!((s.shield_fore, s.armor, s.hull, s.repair_slow), (0.0, 50.0, 100.0, 10.0));
    assert_eq!(engine(&w), 90.0);
    // Repair runs ten times more slowly while there is anything to repair, then the
    // slowdown wears off.
    let rules = w.rules.clone();
    let class = rules.ship(w.get(foe).unwrap().class).clone();
    crate::sim::systems::repair(w.get_mut(foe).unwrap(), &class, &rules, 1.0);
    assert!((engine(&w) - (90.0 + class.repair_rate / 10.0)).abs() < 1e-4);
    for _ in 0..200 {
        crate::sim::systems::repair(w.get_mut(foe).unwrap(), &class, &rules, 1.0);
    }
    assert_eq!((engine(&w), w.get(foe).unwrap().repair_slow), (100.0, 1.0));
    // A beam with `effect: systems` fires them; stations shrug them off.
    let mut r = (*w.rules).clone();
    r.beams[0].damage_mode = DamageMode::Systems;
    w.rules = Arc::new(r);
    let base = w.spawn(
        w.rules.ship_id("base").unwrap(),
        FactionId(1),
        "b",
        Vec3::new(0.0, 0.0, -900.0),
        Quat::IDENTITY,
        Pilot::External,
    );
    tachyon_hit(&mut w, base, 500.0, Vec3::new(0.0, 0.0, -890.0), 10.0);
    assert_eq!(w.get(base).unwrap().hull, 5000.0);
}

#[test]
fn original_link_modes_fire_by_type_and_each_mount_on_its_own() {
    let (mut w, me, _) = duel();
    let mut r = (*w.rules).clone();
    r.flight.link_modes = crate::content::rules::LinkModes::Original;
    // A mixed fit: laser, heavy, laser (the heavy costs 40 a shot).
    let mut heavy = r.beams[0].clone();
    heavy.id = "heavy".into();
    heavy.energy_cost = 40.0;
    r.beams.push(heavy);
    let h = crate::content::rules::BeamId(r.beams.len() as u16 - 1);
    let c = w.get(me).unwrap().class.0 as usize;
    r.ships[c].beams = vec![r.ships[c].beams[0], h, r.ships[c].beams[0]];
    w.rules = Arc::new(r);
    let s = w.get_mut(me).unwrap();
    s.beam_cooldown = vec![0.0; 3];
    s.beam_hp = vec![0.0; 3];
    let fire = |w: &mut World, mode: LinkMode| {
        let s = w.get_mut(me).unwrap();
        (s.link_mode, s.controls.fire_beams, s.next_mount) = (mode, true, 0);
        s.beam_cooldown.iter_mut().for_each(|c| *c = 0.0);
        let before = w.bolts.len();
        step(w, TICK);
        w.get_mut(me).unwrap().controls.fire_beams = false;
        w.bolts.len() - before
    };
    // D-14: linked fires every mount of the selected mount's type (the two lasers).
    assert_eq!(fire(&mut w, LinkMode::Linked), 2);
    // Full with energy for 60: each mount pays for itself in order — laser 10, heavy
    // 40 — and the second laser's 10 is still there (60 > 50 + 10 is not; it waits).
    w.get_mut(me).unwrap().energy = 60.0;
    assert_eq!(fire(&mut w, LinkMode::Full), 2, "the group does not wait for its whole energy");
    // The engine's rule fires nothing at all with too little for the whole group.
    let mut r = (*w.rules).clone();
    r.flight.link_modes = crate::content::rules::LinkModes::Engine;
    w.rules = Arc::new(r);
    w.get_mut(me).unwrap().energy = 55.0;
    assert_eq!(fire(&mut w, LinkMode::Full), 0);
}

#[test]
fn energy_recharges_through_the_afterburner_when_the_rules_say_so() {
    let (mut w, me, _) = duel();
    let rules = w.rules.clone();
    let class = rules.ship(w.get(me).unwrap().class).clone();
    let s = w.get_mut(me).unwrap();
    (s.energy, s.afterburning) = (0.0, true);
    crate::sim::systems::recharge(s, &class, &rules.power, 1.0);
    assert_eq!(w.get(me).unwrap().energy, 0.0, "the engine's default: no recharge while burning");
    let mut p = rules.power.clone();
    p.recharge_while_burning = true;
    crate::sim::systems::recharge(w.get_mut(me).unwrap(), &class, &p, 1.0);
    assert!(w.get(me).unwrap().energy > 0.0, "D-11: the original keeps recharging");
}

#[test]
fn bolts_shoot_down_missiles_and_cloaks_cost_energy_shields_and_missiles() {
    // D-09: a 30-damage bolt through a 20-point missile destroys it 90 % of the time.
    let mut destroyed = 0;
    for seed in 0..100u64 {
        let (mut w, me, foe) = duel();
        let mut r = (*w.rules).clone();
        r.flight.beams_hit_missiles = Some((0.9, 3.0));
        r.missiles[0].hit_points = 20.0;
        w.rules = Arc::new(r);
        w.rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let m = crate::sim::Missile::new(
            crate::content::rules::MissileId(0),
            foe,
            FactionId(1),
            Some(me),
            Vec3::new(0.0, 0.0, -60.0),
            Vec3::ZERO,
            5.0,
        );
        crate::sim::guidance::launch(&mut w, m);
        w.get_mut(me).unwrap().controls.fire_beams = true;
        for _ in 0..3 {
            step(&mut w, TICK);
        }
        destroyed += usize::from(w.missiles.is_empty());
    }
    assert!((80..=97).contains(&destroyed), "{destroyed} of 100");
    // D-10: a cloak with drain 50, shields_off and no_missiles.
    let (mut w, _, foe) = duel();
    let mut r = (*w.rules).clone();
    let cloak = r.system_id("cloak").unwrap();
    let d = &mut r.systems[cloak.0 as usize];
    (d.drain, d.shields_off, d.no_missiles) = (50.0, true, true);
    w.rules = Arc::new(r);
    let def = w.rules.system(cloak).clone();
    let s = w.get_mut(foe).unwrap();
    s.systems.push(crate::sim::SystemState { on: true, ..crate::sim::SystemState::from_def(cloak, &def) });
    s.energy = 100.0;
    // A hit skips the shields while cloaked.
    apply_damage(&mut w, foe, 30.0, Vec3::new(0.0, 0.0, -310.0));
    let s = w.get(foe).unwrap();
    assert_eq!((s.shield_fore, s.armor), (40.0, 20.0));
    // No missiles while cloaked.
    w.get_mut(foe).unwrap().controls.fire_missile = true;
    step(&mut w, TICK);
    assert!(w.missiles.is_empty());
    // The drain: −50 a second (plus the beam recharge), the shields do not recharge,
    // and at 0 the cloak drops.
    let s = w.get_mut(foe).unwrap();
    (s.shield_fore, s.power.beam) = (10.0, 0); // no beam recharge: −50 a second net
    for _ in 0..(1.0 / TICK) as usize {
        crate::sim::systems::step(&mut w, TICK);
    }
    let s = w.get(foe).unwrap();
    assert_eq!(s.shield_fore, 10.0, "no shield recharge while cloaked");
    assert!(s.cloaked() && (s.energy - 50.0).abs() < 1.5, "{}", s.energy);
    for _ in 0..(1.5 / TICK) as usize {
        crate::sim::systems::step(&mut w, TICK);
    }
    assert!(!w.get(foe).unwrap().cloaked(), "dropped when the energy ran out");
}

#[test]
fn launcher_rate_and_start_throttle_come_from_the_rules() {
    let (mut w, me, foe) = duel();
    let mut r = (*w.rules).clone();
    r.missiles[0].launcher_rate = 4.0;
    r.flight.start_throttle = 0.5;
    w.rules = Arc::new(r);
    let f = w.rules.ship_id("fighter").unwrap();
    let new = w.spawn(f, FactionId(0), "n", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    assert_eq!(w.get(new).unwrap().throttle, 0.5, "D-15: half throttle at the start");
    let s = w.get_mut(me).unwrap();
    (s.target, s.controls.fire_missile) = (Some(foe), true);
    step(&mut w, TICK);
    assert!((w.get(me).unwrap().missile_cooldown - 0.25).abs() < 1e-6, "D-13: 4 shots a second");
}

#[test]
fn hull_hits_and_collisions_hurt_the_pilot_until_out_cold_or_dead() {
    use crate::content::behaviour::HealthRoll;
    use crate::content::equipment::PilotInjury;
    let (mut w, me, foe) = duel();
    let mut r = (*w.rules).clone();
    r.damage.pilot_injury = Some(PilotInjury {
        amount: [1.0, 3.0],
        collision: [5.0, 10.0],
        destroyed: [0.0, 0.0],
        health: HealthRoll { base: [5.0, 15.0], per_rank: [0.0, 0.0], rank_roll: Vec::new() },
    });
    w.rules = Arc::new(r);
    let bare = |w: &mut World| {
        let s = w.get_mut(foe).unwrap();
        (s.shield_fore, s.shield_aft, s.armor, s.hull) = (0.0, 0.0, 0.0, 1e6);
    };
    bare(&mut w);
    w.get_mut(foe).unwrap().pilot_health = Some(20.0);
    let at = w.get(foe).unwrap().position;
    // 100 damage on the hull: the min(damage, 100) % roll always succeeds, 1-3 lost.
    apply_damage(&mut w, foe, 100.0, at);
    let h = w.get(foe).unwrap().pilot_health.unwrap();
    assert!((17.0..=19.0).contains(&h), "{h}");
    // A split chain always hurts, whatever the damage: Enveloping runs two.
    apply_damage_mode(&mut w, foe, 0.2, at, DamageMode::Enveloping);
    let h2 = w.get(foe).unwrap().pilot_health.unwrap();
    assert!(h - h2 >= 2.0 && h - h2 <= 6.0, "{h} -> {h2}");
    // A hit stopped by the shields does not.
    w.get_mut(foe).unwrap().shield_fore = 1e6;
    w.get_mut(foe).unwrap().shield_aft = 1e6;
    apply_damage(&mut w, foe, 100.0, at);
    assert_eq!(w.get(foe).unwrap().pilot_health, Some(h2));
    // To 0: out cold, the ship drifts; below 0: dead and tumbling.
    hurt_pilot(&mut w, foe, h2);
    let s = w.get(foe).unwrap();
    assert!(s.disabled && s.pilot_health == Some(0.0));
    assert!(w.events.iter().any(|e| matches!(e, SimEvent::Message { text, .. } if text == "PILOT UNCONSCIOUS")));
    hurt_pilot(&mut w, foe, 1.0);
    let s = w.get(foe).unwrap();
    assert!(s.alive && s.disabled && s.pilot_health == Some(-1.0) && s.angular_velocity.length() > 0.0);
    hurt_pilot(&mut w, foe, 5.0);
    assert_eq!(w.get(foe).unwrap().pilot_health, Some(-1.0), "the dead are not hurt again");
    // The systems step keeps an out-cold pilot's ship disabled.
    crate::sim::systems::step(&mut w, TICK);
    assert!(w.get(foe).unwrap().disabled);
    // A collision costs 5-10.
    w.get_mut(me).unwrap().pilot_health = Some(30.0);
    let p = w.get(me).unwrap().position;
    let f = w.rules.ship_id("fighter").unwrap();
    let rock = w.spawn(f, FactionId(1), "rock", p + Vec3::new(0.0, 0.0, -1.0), Quat::IDENTITY, Pilot::External);
    w.get_mut(me).unwrap().velocity = Vec3::NEG_Z * 200.0;
    w.get_mut(rock).unwrap().velocity = Vec3::Z * 200.0;
    ship_collisions(&mut w);
    let h = w.get(me).unwrap().pilot_health.unwrap();
    assert!((20.0..=25.0).contains(&h), "{h}");
    // Spawned without a record: health rolled from 5-15.
    let n = w.spawn(f, FactionId(0), "n", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    assert!((5.0..=15.0).contains(&w.get(n).unwrap().pilot_health.unwrap()));
}

#[test]
fn a_harmless_ships_bolts_hit_but_do_no_damage() {
    let (mut w, me, foe) = duel();
    w.harmless.push(me);
    let before = w.get(foe).unwrap().clone();
    w.get_mut(me).unwrap().controls.fire_beams = true;
    step(&mut w, TICK);
    w.get_mut(me).unwrap().controls.fire_beams = false;
    for _ in 0..30 {
        step(&mut w, TICK);
    }
    let after = w.get(foe).unwrap();
    assert!(w.bolts.is_empty(), "the bolts landed");
    assert_eq!((after.shield_aft, after.armor, after.hull), (before.shield_aft, before.armor, before.hull));
}

#[test]
fn beams_fire_cost_energy_respect_cooldown_and_hit() {
    let (mut w, me, foe) = duel();
    w.get_mut(me).unwrap().controls.fire_beams = true;
    step(&mut w, TICK);
    assert_eq!(w.bolts.len(), 2, "linked: both mounts");
    assert_eq!(w.get(me).unwrap().energy, 480.0);
    assert!(w.events.iter().any(|e| matches!(e, SimEvent::BeamFired { .. })));
    step(&mut w, TICK);
    assert_eq!(w.get(me).unwrap().energy, 480.0, "cooldown: no second shot yet");
    w.get_mut(me).unwrap().controls.fire_beams = false;
    for _ in 0..30 {
        step(&mut w, TICK);
    }
    let foe_ship = w.get(foe).unwrap();
    // The foe faces away (-Z), so bolts from behind hit its aft shield.
    assert_eq!((foe_ship.shield_aft, foe_ship.shield_fore), (0.0, 40.0), "40 aft shield absorbed first");
    assert_eq!(foe_ship.armor, 30.0, "then 20 of 50 armour");
    assert_eq!(foe_ship.hull, 100.0);
    assert!(w.bolts.is_empty());
}

#[test]
fn a_new_bolt_streak_never_reaches_behind_the_muzzle() {
    let (mut w, me, _) = duel();
    let s = w.get_mut(me).unwrap();
    s.velocity = Vec3::new(0.0, 0.0, -200.0); // flying forward fast
    s.controls.fire_beams = true;
    step(&mut w, TICK);
    let ship = w.get(me).unwrap().position;
    for b in &w.bolts {
        let tail = b.position - b.velocity.normalize() * w.rules.beam(b.beam).look.length_at(b.age, b.muzzle_speed);
        // Forward is -Z: the tail must still be ahead of the ship's centre.
        assert!(tail.z < ship.z, "tail {tail:?} behind ship {ship:?}");
    }
}

#[test]
fn a_bolt_leaves_with_the_muzzles_velocity_then_flies_straight() {
    let (mut w, me, _) = duel();
    let s = w.get_mut(me).unwrap();
    s.velocity = Vec3::new(30.0, 0.0, -100.0); // drifting right while flying ahead
    s.angular_velocity = Vec3::new(0.0, 1.0, 0.0); // yawing left at 1 rad/s
    s.controls.fire_beams = true;
    step(&mut w, TICK);
    let s = w.get(me).unwrap().clone();
    let speed = w.rules.beam(w.rules.ship(s.class).beams[0]).speed;
    for b in &w.bolts {
        // Physics: ship velocity + ω × r at the muzzle + muzzle speed along the nose.
        let r = b.position - b.velocity * TICK - s.position;
        let expected = s.velocity + (s.rotation * s.angular_velocity).cross(r) + s.forward() * speed;
        assert!((b.velocity - expected).length() < 1e-3, "{:?} vs {expected:?}", b.velocity);
        // Relative to the ship it moves straight out along the nose, despite the drift.
        let rel = b.velocity - s.velocity - (s.rotation * s.angular_velocity).cross(r);
        assert!(rel.normalize().dot(s.forward()) > 0.9999);
    }
    // Once fired, a bolt ignores the ship: turning the ship does not bend it.
    let before: Vec<Vec3> = w.bolts.iter().map(|b| b.velocity).collect();
    w.get_mut(me).unwrap().controls.fire_beams = false;
    w.get_mut(me).unwrap().rotation = Quat::from_rotation_y(1.0);
    step(&mut w, TICK);
    let after: Vec<Vec3> = w.bolts.iter().map(|b| b.velocity).collect();
    assert_eq!(before, after);
}

#[test]
fn with_bolt_frame_ship_a_bolt_turns_with_the_nose_while_carried() {
    let (mut w, me, _) = duel();
    let mut rules = (*w.rules).clone();
    rules.flight.bolt_frame = crate::content::rules::BoltFrame::Ship;
    rules.flight.bolt_carry = 0.5;
    w.rules = std::sync::Arc::new(rules);
    w.get_mut(me).unwrap().controls.fire_beams = true;
    step(&mut w, TICK);
    w.get_mut(me).unwrap().controls.fire_beams = false;
    // Turn the ship 90 degrees left: carried bolts now sit along the new nose.
    let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    w.get_mut(me).unwrap().rotation = turn;
    step(&mut w, TICK);
    let nose = turn * Vec3::NEG_Z;
    for b in &w.bolts {
        let dir = (b.position - w.get(me).unwrap().position).normalize();
        assert!(dir.dot(nose) > 0.95, "bolt {dir:?} follows the nose {nose:?}");
        assert!(b.carry > 0.0);
    }
    // After the carry it flies straight on, whatever the ship does.
    for _ in 0..40 {
        step(&mut w, TICK);
    }
    let v: Vec<Vec3> = w.bolts.iter().map(|b| b.velocity).collect();
    w.get_mut(me).unwrap().rotation = Quat::IDENTITY;
    step(&mut w, TICK);
    assert!(!w.bolts.is_empty());
    assert!(w.bolts.iter().all(|b| b.carry == 0.0));
    assert_eq!(v, w.bolts.iter().map(|b| b.velocity).collect::<Vec<_>>());
}

#[test]
fn link_modes_cycle_and_change_how_many_fire() {
    let (mut w, me, _) = duel();
    w.get_mut(me).unwrap().controls.cycle_link = true;
    step(&mut w, TICK);
    assert_eq!(w.get(me).unwrap().link_mode, LinkMode::Full);
    assert!(w.events.iter().any(|e| matches!(e, SimEvent::Message { text, .. } if text == "WEAPONS FULL")));
    let s = w.get_mut(me).unwrap();
    s.controls.cycle_link = true;
    step(&mut w, TICK);
    assert_eq!(w.get(me).unwrap().link_mode, LinkMode::Unlinked);
    let s = w.get_mut(me).unwrap();
    s.controls.cycle_link = false;
    s.controls.fire_beams = true;
    step(&mut w, TICK);
    assert_eq!(w.bolts.len(), 1, "unlinked fires one mount");
    assert_eq!(w.get(me).unwrap().next_mount, 1);
    w.get_mut(me).unwrap().controls.cycle_link = true;
    step(&mut w, TICK);
    assert_eq!(w.get(me).unwrap().link_mode, LinkMode::Linked);
}

#[test]
fn beams_need_energy() {
    let (mut w, me, _) = duel();
    let s = w.get_mut(me).unwrap();
    s.energy = 5.0;
    s.controls.fire_beams = true;
    s.beam_cooldown = vec![-1.0, -1.0];
    step(&mut w, TICK);
    assert!(w.bolts.is_empty());
    assert!(w.events.iter().any(|e| matches!(e, SimEvent::NoEnergy { .. })));
}

#[test]
fn lock_builds_in_the_cone_and_missile_homes_in() {
    let (mut w, me, foe) = duel();
    // Put the foe off to the side: the missile must turn to hit it.
    w.get_mut(foe).unwrap().position = Vec3::new(20.0, 0.0, -400.0);
    w.get_mut(me).unwrap().target = Some(foe);
    for _ in 0..30 {
        step(&mut w, TICK);
    }
    assert!(!w.get(me).unwrap().lock.locked, "half the lock time");
    for _ in 0..31 {
        step(&mut w, TICK);
    }
    assert!(w.get(me).unwrap().lock.locked);
    w.get_mut(me).unwrap().controls.fire_missile = true;
    step(&mut w, TICK);
    assert_eq!(w.missiles.len(), 1);
    assert_eq!(w.missiles[0].target, Some(foe));
    assert_eq!(w.get(me).unwrap().missiles[0].1, 1);
    w.get_mut(me).unwrap().controls.fire_missile = false;
    for _ in 0..120 {
        step(&mut w, TICK);
    }
    assert!(w.missiles.is_empty());
    assert!(w.get(foe).is_none(), "300 impact damage destroys the raider (40+50+100)");
    assert_eq!(w.get(me).unwrap().target, None, "target cleared on death");
}

#[test]
fn a_sensor_sets_the_lock_which_decays_and_widens_once_held() {
    let (mut w, me, foe) = duel();
    let mut r = (*w.rules).clone();
    let sid = w.get(me).unwrap().system(SystemKind::Sensors).unwrap().1.id;
    let sensor = &mut r.systems[sid.0 as usize];
    (sensor.lock_time, sensor.lock_angle, sensor.lock_range) = (0.5, 2.5, 3000.0);
    (r.flight.lock_decay, r.flight.lock_hold) = (true, 2.0);
    w.rules = Arc::new(r);
    // 4° off the nose: outside the 2.5° cone, no lock.
    let off = |deg: f32| Vec3::new((deg.to_radians()).tan() * 400.0, 0.0, -400.0);
    w.get_mut(foe).unwrap().position = off(4.0);
    w.get_mut(me).unwrap().target = Some(foe);
    for _ in 0..40 {
        step(&mut w, TICK);
    }
    assert_eq!(w.get(me).unwrap().lock.progress, 0.0);
    // Dead ahead: locked after the sensor's 0.5 s (not the missile's 1 s).
    w.get_mut(foe).unwrap().position = off(0.0);
    for _ in 0..31 {
        step(&mut w, TICK);
    }
    assert!(w.get(me).unwrap().lock.locked);
    // Once held, the cone doubles: 4° off still holds the lock.
    w.get_mut(foe).unwrap().position = off(4.0);
    step(&mut w, TICK);
    assert!(w.get(me).unwrap().lock.locked);
    // Off target, the lock runs down instead of vanishing.
    w.get_mut(foe).unwrap().position = off(20.0);
    for _ in 0..6 {
        step(&mut w, TICK);
    }
    let l = w.get(me).unwrap().lock;
    assert!(!l.locked && (l.progress - 0.4).abs() < 0.02, "{l:?}");
    // Beyond the sensor's range nothing locks.
    w.get_mut(foe).unwrap().position = Vec3::new(0.0, 0.0, -3500.0);
    for _ in 0..60 {
        step(&mut w, TICK);
    }
    assert!(!w.get(me).unwrap().lock.locked);
}

#[test]
fn without_bolt_inherit_shots_take_the_muzzle_speed_alone() {
    let (mut w, me, _) = duel();
    let mut r = (*w.rules).clone();
    r.flight.bolt_inherit = false;
    w.rules = Arc::new(r);
    let s = w.get_mut(me).unwrap();
    s.velocity = Vec3::new(100.0, 0.0, -300.0);
    s.controls.fire_beams = true;
    step(&mut w, TICK);
    assert!(!w.bolts.is_empty());
    for b in &w.bolts {
        assert!((b.velocity - Vec3::NEG_Z * 2000.0).length() < 1e-2, "{:?}", b.velocity);
    }
}

/// The original's missiles leave along the nose at the launcher's own forward speed.
#[test]
fn a_missile_keeps_the_launchers_motion_as_the_physics_mode_says() {
    // The ship points along −Z but drifts to the right as well.
    let drift = Vec3::new(50.0, 0.0, -120.0);
    for (simple, original, drag, expect) in [
        (true, true, 2.0, Vec3::NEG_Z * 120.0), // the original: only the speed along the nose
        (false, true, 2.0, drift),              // realistic: all of it
        (false, true, 0.0, drift),
        (true, false, 0.0, Vec3::NEG_Z * 520.0), // the engine's own: plus half of 800 m/s
        (false, false, 0.0, drift + Vec3::NEG_Z * 400.0),
    ] {
        let (mut w, me, _) = duel();
        let mut r = (*w.rules).clone();
        (r.missiles[0].original_flight, r.missiles[0].drag) = (original, drag);
        w.rules = Arc::new(r);
        let s = w.get_mut(me).unwrap();
        (s.pilot, s.simple_physics, s.velocity) = (Pilot::External, simple, drift);
        s.controls.fire_missile = true;
        handle_missile_controls(&mut w, me.index as usize, me, TICK);
        let m = &w.missiles[0];
        assert!((m.velocity - expect).length() < 1e-3, "{simple} {original} {drag}: {:?}", m.velocity);
        if original {
            assert!((m.nose - Vec3::NEG_Z).length() < 1e-5, "it points where the ship does");
        }
    }
}

#[test]
fn a_missile_without_drag_kills_its_launchers_drift_with_its_motor() {
    let (mut w, me, _) = duel();
    let mut r = (*w.rules).clone();
    (r.missiles[0].original_flight, r.missiles[0].drag) = (true, 0.0);
    w.rules = Arc::new(r);
    w.get_mut(me).unwrap().velocity = Vec3::new(50.0, 0.0, -120.0);
    w.get_mut(me).unwrap().controls.fire_missile = true;
    handle_missile_controls(&mut w, me.index as usize, me, TICK);
    let rules = w.rules.clone();
    crate::sim::guidance::step(&mut w, TICK, &rules);
    assert!(w.missiles[0].velocity.x > 20.0, "still drifting");
    for _ in 0..20 {
        crate::sim::guidance::step(&mut w, TICK, &rules);
    }
    let v = w.missiles[0].velocity;
    assert!(v.x.abs() < 1e-3 && v.z < -300.0, "straight along its nose: {v:?}");
}

#[test]
fn lock_is_lost_outside_the_cone_and_dumbfire_works() {
    let (mut w, me, foe) = duel();
    w.get_mut(foe).unwrap().position = Vec3::new(300.0, 0.0, 0.0);
    w.get_mut(me).unwrap().target = Some(foe);
    for _ in 0..120 {
        step(&mut w, TICK);
    }
    assert_eq!(w.get(me).unwrap().lock.progress, 0.0);
    let s = w.get_mut(me).unwrap();
    s.controls.fire_missile = true;
    step(&mut w, TICK);
    assert_eq!(w.missiles[0].target, None, "fired without lock flies straight");
    // Missiles expire after their duration.
    for _ in 0..(6.0 / TICK) as usize {
        step(&mut w, TICK);
    }
    assert!(w.missiles.is_empty());
}

#[test]
fn point_defence_shoots_down_hostile_missiles() {
    use crate::content::rules::PointDefence;
    for (chance, survives) in [(1.0, false), (0.0, true)] {
        let (mut w, me, foe) = duel();
        // The foe carries point defence; my missile is 500 m out, inside its 800 m reach.
        let mut rules = (*w.rules).clone();
        let foe_class = w.get(foe).unwrap().class;
        rules.ships[foe_class.0 as usize].point_defence =
            Some(PointDefence { range: 800.0, rate: 5.0, chance, energy: 4.0 });
        w.rules = Arc::new(rules);
        let at = w.get(foe).unwrap().position + Vec3::new(0.0, 0.0, 500.0);
        let my_faction = w.get(me).unwrap().faction;
        w.missiles.push(Missile::new(crate::content::rules::MissileId(0), me, my_faction, None, at, Vec3::ZERO, 5.0));
        let energy = w.get(foe).unwrap().energy;
        point_defence(&mut w, TICK);
        assert_eq!(w.missiles.is_empty(), !survives, "chance {chance}");
        assert_eq!(w.get(foe).unwrap().energy, energy - 4.0, "a shot costs energy");
        assert!(w.events.iter().any(|e| matches!(e, SimEvent::PointDefence { hit, .. } if *hit == !survives)));
        // Guns cool down: no second shot on the next tick.
        let before = w.events.len();
        point_defence(&mut w, TICK);
        assert_eq!(w.events.len(), before, "cooling down");
    }
}

#[test]
fn proximity_fuse_fires_on_a_near_miss() {
    let (mut w, me, foe) = duel();
    // A missile that will pass 15 m beside the foe: no direct hit, but inside 25 m.
    w.missiles.push(Missile::new(
        crate::content::rules::MissileId(0),
        me,
        FactionId(0),
        Some(foe),
        Vec3::new(15.0, 0.0, -250.0),
        Vec3::NEG_Z * 800.0,
        5.0,
    ));
    // Turn rate 0 so it cannot steer into the target.
    let mut rules = (*w.rules).clone();
    rules.missiles[0].turn_rate = 0.0;
    w.rules = Arc::new(rules);
    for _ in 0..10 {
        step(&mut w, TICK);
    }
    assert!(w.missiles.is_empty());
    let s = w.get(foe).unwrap();
    // It detonates just past the foe's nose: 100 = 40 fore shield + 50 armour + 10 hull.
    assert_eq!((s.shield_fore, s.shield_aft, s.armor, s.hull), (0.0, 40.0, 0.0, 90.0));
}

#[test]
fn empty_racks_report_and_cycle() {
    let (mut w, me, _) = duel();
    let s = w.get_mut(me).unwrap();
    s.missiles[0].1 = 0;
    s.controls.fire_missile = true;
    s.controls.cycle_missile = true;
    step(&mut w, TICK);
    assert!(w.missiles.is_empty());
    assert!(w.events.iter().any(|e| matches!(e, SimEvent::Message { text, .. } if text == "NO MISSILES")));
}

#[test]
fn damage_layers_and_aft_shield() {
    let (mut w, _, foe) = duel();
    // Hit from behind (+Z side of a ship facing -Z).
    apply_damage(&mut w, foe, 30.0, Vec3::new(0.0, 0.0, -290.0));
    let s = w.get(foe).unwrap();
    assert_eq!((s.shield_aft, s.shield_fore), (10.0, 40.0));
    apply_damage(&mut w, foe, 200.0, Vec3::new(0.0, 0.0, -310.0));
    assert!(w.get(foe).is_none());
    assert!(w.events.iter().any(|e| matches!(e, SimEvent::Destroyed { .. })));
    apply_damage(&mut w, foe, 10.0, Vec3::ZERO); // dead ships ignore damage
}

/// A duel under changed damage rules (both ships refilled under them).
fn duel_with(change: impl Fn(&mut crate::content::equipment::DamageRules)) -> (World, ShipId, ShipId) {
    let (mut w, me, foe) = duel();
    let mut r = (*w.rules).clone();
    change(&mut r.damage);
    w.rules = Arc::new(r);
    let rules = w.rules.clone();
    for id in [me, foe] {
        crate::sim::fill_protection(w.get_mut(id).unwrap(), &rules);
    }
    (w, me, foe)
}

#[test]
fn per_side_armour_has_a_full_bank_on_each_facing() {
    let (mut w, _, foe) = duel_with(|d| d.armor = ArmorMode::PerSide);
    let s = w.get(foe).unwrap();
    assert_eq!((s.armor, s.armor_aft, s.armor_max), (50.0, 50.0, 50.0));
    // From behind: aft shield 40, then 20 of the aft armour; the fore bank is untouched.
    apply_damage(&mut w, foe, 60.0, Vec3::new(0.0, 0.0, -290.0));
    let s = w.get(foe).unwrap();
    assert_eq!((s.shield_aft, s.armor_aft, s.armor, s.hull), (0.0, 30.0, 50.0, 100.0));
    // With one pool (the default) there is no aft bank.
    let (w, _, foe) = duel();
    assert_eq!(w.get(foe).unwrap().armor_aft, 0.0);
}

#[test]
fn a_shield_factor_drains_shields_faster() {
    let (mut w, _, foe) = duel();
    let behind = Vec3::new(0.0, 0.0, -290.0);
    // 20 damage × 1.5 = 30 shield points; the bank holds.
    apply_hit(&mut w, foe, 20.0, behind, DamageMode::Normal, 1.5);
    assert_eq!(w.get(foe).unwrap().shield_aft, 10.0);
    // 20 more: 10 points stop 10/1.5 of it; the rest (13.33) goes to the armour.
    apply_hit(&mut w, foe, 20.0, behind, DamageMode::Normal, 1.5);
    let s = w.get(foe).unwrap();
    assert_eq!(s.shield_aft, 0.0);
    assert!((s.armor - (50.0 - (20.0 - 10.0 / 1.5))).abs() < 1e-3, "{}", s.armor);
}

#[test]
fn hull_damage_feeds_systems_only_below_the_threshold() {
    let (mut w, _, foe) = duel_with(|d| {
        d.system_share = 0.3;
        d.system_below = 0.75;
        d.system_divert = true;
    });
    let behind = Vec3::new(0.0, 0.0, -290.0);
    let s = w.get_mut(foe).unwrap();
    (s.shield_aft, s.armor) = (0.0, 0.0);
    let systems_hp = |w: &World| w.get(foe).unwrap().systems.iter().map(|x| x.hp).sum::<f32>();
    let full = systems_hp(&w);
    // Hull 100 of 100: all 20 goes to the hull.
    apply_damage(&mut w, foe, 20.0, behind);
    assert_eq!((w.get(foe).unwrap().hull, systems_hp(&w)), (80.0, full));
    // Hull 70 %: 30 % of the hit goes to a system instead.
    w.get_mut(foe).unwrap().hull = 70.0;
    apply_damage(&mut w, foe, 10.0, behind);
    assert!((w.get(foe).unwrap().hull - 63.0).abs() < 1e-4);
    assert!((full - systems_hp(&w) - 3.0).abs() < 1e-4);
}

#[test]
fn hits_vary_within_the_spread_and_follow_difficulty() {
    let (mut w, me, foe) = duel_with(|d| {
        d.spread = 0.75;
        d.difficulty = Some(crate::content::equipment::DifficultyFactors {
            side: "blue".into(),
            own_shields: vec![1.5],
            other_shields: vec![0.5],
            other_armor: vec![0.4],
            player_hits: vec![1.15],
            ..Default::default()
        });
    });
    // Beginner (level 0): blue's shields × 1.5, red's × 0.5 and armour × 0.4.
    assert_eq!(w.get(me).unwrap().shield_max, 60.0);
    let f = w.get(foe).unwrap();
    assert_eq!((f.shield_max, f.shield_fore, f.armor), (20.0, 20.0, 20.0));
    for _ in 0..200 {
        let d = roll_damage(&mut w, 40.0);
        assert!((30.0..=40.0).contains(&d), "{d}");
    }
    // The player's own beams hit harder; the AI-flown foe's do not.
    assert_eq!(beam_factor(&w, me, foe), 1.15);
    let ai = crate::sim::ai::AiState::new(crate::sim::ai::Behaviour::Wingman, None, Vec3::ZERO);
    w.get_mut(me).unwrap().pilot = Pilot::Ai(ai);
    assert_eq!(beam_factor(&w, me, foe), 1.0);
    // On the next level both tables are short: every factor is 1.
    let mut r = (*w.rules).clone();
    r.difficulty = 1;
    assert_eq!(crate::sim::protection_max(&r, w.get(foe).unwrap().class, FactionId(1)), (40.0, 50.0));
}

#[test]
fn rotate_towards_limits_the_turn() {
    let r = rotate_towards(Vec3::NEG_Z, Vec3::X, 0.1);
    assert!((r.dot(Vec3::NEG_Z) - 0.1f32.cos()).abs() < 1e-5);
    assert_eq!(rotate_towards(Vec3::NEG_Z, Vec3::NEG_Z, 0.1), Vec3::NEG_Z);
    let back = rotate_towards(Vec3::NEG_Z, Vec3::Z, 0.1);
    assert!((back.length() - 1.0).abs() < 1e-5);
    assert_eq!(mount_offset(0, 1, 10.0).x, 0.0);
    assert!(mount_offset(0, 2, 10.0).x < 0.0 && mount_offset(1, 2, 10.0).x > 0.0);
}

#[test]
fn fighters_bounce_off_each_other_and_stations() {
    let (mut w, me, foe) = duel();
    w.get_mut(foe).unwrap().position = Vec3::new(0.0, 0.0, -2.0);
    w.get_mut(me).unwrap().velocity = Vec3::NEG_Z * 100.0;
    ship_collisions(&mut w);
    assert!(w.get(me).unwrap().position.distance(w.get(foe).unwrap().position) >= 5.9);
    assert!(w.events.iter().any(|e| matches!(e, SimEvent::Collision { .. })));
    // A station with a wall mesh across the fighter's path.
    let r = rules();
    let mut shapes: Vec<Shape> = r.ships.iter().map(|_| Shape::sphere(5.0)).collect();
    let base = r.ship_id("base").unwrap();
    shapes[base.0 as usize] = Shape {
        radius: 100.0,
        mesh: Some(TriMesh {
            triangles: vec![[Vec3::new(-50.0, -50.0, 0.0), Vec3::new(50.0, -50.0, 0.0), Vec3::new(0.0, 50.0, 0.0)]],
        }),
        ..Default::default()
    };
    let mut w = World::new(r.clone(), Arc::new(shapes), 1);
    let f = r.ship_id("fighter").unwrap();
    let st = w.spawn(base, FactionId(2), "base", Vec3::new(0.0, 0.0, -100.0), Quat::IDENTITY, Pilot::External);
    let me = w.spawn(f, FactionId(0), "me", Vec3::new(0.0, 0.0, -99.0), Quat::IDENTITY, Pilot::External);
    w.get_mut(me).unwrap().velocity = Vec3::NEG_Z * 120.0;
    ship_collisions(&mut w);
    let s = w.get(me).unwrap();
    assert!(s.velocity.z > 0.0, "bounced back");
    assert!(w.get(st).is_some());
}

/// A craft that finds itself inside a large hull must come out, unhurt, whichever way its
/// pilot pushes.
#[test]
fn a_craft_inside_a_large_hull_is_eased_out() {
    let r = rules();
    let mut shapes: Vec<Shape> = r.ships.iter().map(|_| Shape::sphere(5.0)).collect();
    let (base, f) = (r.ship_id("base").unwrap(), r.ship_id("fighter").unwrap());
    let half = Vec3::new(10.0, 10.0, 40.0);
    let triangles = crate::sim::collision::tests::a_box(Vec3::ZERO, half);
    shapes[base.0 as usize] = Shape { radius: 45.0, mesh: Some(TriMesh { triangles }), ..Default::default() };
    let shapes = Arc::new(shapes);
    for push in [Vec3::NEG_Z, Vec3::Z, Vec3::X, Vec3::NEG_Y] {
        let mut w = World::new(r.clone(), shapes.clone(), 1);
        w.spawn(base, FactionId(2), "base", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let before = w.get(me).unwrap().hull;
        for _ in 0..180 {
            // Only the pushing and the collisions: three seconds of them.
            let s = w.get_mut(me).unwrap();
            s.velocity = push * 30.0;
            s.position += s.velocity * TICK;
            ship_collisions(&mut w);
        }
        let s = w.get(me).unwrap();
        assert!(s.position.abs().cmpgt(half).any(), "pushing {push}: still inside at {}", s.position);
        assert_eq!((s.hull, s.tumble), (before, 0.0), "pushing {push}");
    }
}

#[test]
fn a_hit_shoves_a_light_ship_more_than_a_heavy_one() {
    let (mut w, _, foe) = duel();
    let at = w.get(foe).unwrap().position + Vec3::X * 5.0;
    for (mass, expect) in [(5_000.0, 4.0), (20_000.0, 1.0)] {
        let s = w.get_mut(foe).unwrap();
        (s.mass, s.velocity) = (mass, Vec3::ZERO);
        knock(&mut w, foe, at, 2.0);
        let v = w.get(foe).unwrap().velocity;
        assert!((v - Vec3::NEG_X * expect).length() < 1e-4, "{v}");
    }
    knock(&mut w, foe, at, 0.0);
    assert!((w.get(foe).unwrap().velocity.x + 1.0).abs() < 1e-4, "no knock, no shove");
}

/// A warhead turns a craft about the line from its centre to the hit, and the pilot loses the
/// stick for a moment; a heavy ship turns less and a station not at all.
#[test]
fn a_warhead_spins_a_craft_by_where_it_struck() {
    let nose_after = |at: Vec3, along: Vec3, mass: f32| {
        let (mut w, _, foe) = duel();
        w.get_mut(foe).unwrap().mass = mass;
        let at = w.get(foe).unwrap().position + at;
        spin_out(&mut w, foe, at, along, 90.0);
        let s = w.get(foe).unwrap();
        assert!(s.angular_velocity.is_finite() && s.angular_velocity.length() <= MAX_SPIN + 1e-4);
        // Which way the nose moves at first: ω × forward.
        ((s.rotation * s.angular_velocity).cross(s.forward()), s.tumble)
    };
    let (left, right, up) = (Vec3::NEG_X * 5.0, Vec3::X * 5.0, Vec3::Y * 5.0);
    // On a wing from ahead: that wing goes back and the nose follows it.
    assert!(nose_after(left, Vec3::Z * 900.0, 1e4).0.x < -0.5);
    assert!(nose_after(right, Vec3::Z * 900.0, 1e4).0.x > 0.5);
    // On top from ahead the nose goes up; on the tail from the left the tail goes right.
    assert!(nose_after(up, Vec3::Z * 900.0, 1e4).0.y > 0.5);
    assert!(nose_after(Vec3::Z * 5.0, Vec3::X * 900.0, 1e4).0.x < -0.5);
    // Through the centre from the left, flying or bursting beside it: the nose goes right.
    assert!(nose_after(left, Vec3::X * 900.0, 1e4).0.x > 0.5);
    assert!(nose_after(left, Vec3::ZERO, 1e4).0.x > 0.5);
    // Dead astern, with no lever: still half a spin, and the stick is lost.
    let (nose, tumble) = nose_after(Vec3::Z * 5.0, Vec3::NEG_Z * 900.0, 1e4);
    assert!(nose.length() > 0.5 && tumble > 0.5);
    // Ten times the mass, a tenth of the spin, and no loss of control.
    let (heavy, tumble) = nose_after(left, Vec3::Z * 900.0, 1e5);
    assert!(heavy.length() < 0.2 && tumble == 0.0);
}

/// A `steady:` class takes blows without moving until it is disabled.
#[test]
fn what_is_steady_moves_only_once_it_is_disabled() {
    let (mut w, _, foe) = duel();
    let mut r = (*w.rules).clone();
    r.ships[w.get(foe).unwrap().class.0 as usize].steady = true;
    w.rules = std::sync::Arc::new(r);
    let (at, before) = (w.get(foe).unwrap().position + Vec3::X * 5.0, w.get(foe).unwrap().velocity);
    for stopped in [false, true] {
        w.get_mut(foe).unwrap().burnt_out = stopped;
        knock(&mut w, foe, at, 2.0);
        spin_out(&mut w, foe, at, Vec3::Z, 90.0);
        let s = w.get(foe).unwrap();
        assert_eq!((s.velocity != before, s.angular_velocity != Vec3::ZERO), (stopped, stopped));
    }
}

#[test]
fn a_collision_takes_a_share_of_the_struck_shield() {
    // (the fore bank left, the aft bank left) as shares of a full one, after a bump at 30 m/s.
    let bump = |share: f32, had: f32| {
        let (mut w, me, foe) = duel();
        let mut r = (*w.rules).clone();
        r.flight.collision.shields = share;
        w.rules = Arc::new(r);
        w.get_mut(foe).unwrap().position = Vec3::new(0.0, 0.0, -4.0);
        let s = w.get_mut(me).unwrap();
        s.shield_max = 1000.0;
        (s.shield_fore, s.shield_aft) = (had * 1000.0, 1000.0);
        s.velocity = Vec3::NEG_Z * 30.0;
        let hull = s.hull;
        // A second tick in contact costs nothing more.
        ship_collisions(&mut w);
        ship_collisions(&mut w);
        let s = w.get(me).unwrap();
        assert_eq!(s.hull, hull, "the shields took it");
        (s.shield_fore / 1000.0, s.shield_aft / 1000.0)
    };
    assert_eq!(bump(0.2, 1.0), (0.8, 1.0), "a fifth, the ordinary damage included");
    assert_eq!(bump(0.2, 0.1), (0.0, 1.0), "never below nothing");
    assert_eq!(bump(0.0, 1.0), (0.997, 1.0), "without the rule: 0.1 a m/s");
}

#[test]
fn collision_damage_has_a_threshold_a_rate_and_a_limit() {
    let c = crate::content::rules::CollisionRules {
        damage: 0.5,
        damage_above: 20.0,
        damage_max: 60.0,
        ..Default::default()
    };
    assert_eq!([20.0, 30.0, 100.0, 500.0].map(|v| c.damage_at(v)), [0.0, 15.0, 50.0, 60.0]);
}

#[test]
fn the_pilot_of_a_destroyed_ship_gets_out_hurt() {
    use crate::content::behaviour::HealthRoll;
    use crate::content::equipment::PilotInjury;
    let mut r = (*rules()).clone();
    r.damage.pilot_injury = Some(PilotInjury {
        amount: [0.0, 0.0],
        collision: [0.0, 0.0],
        destroyed: [5.0, 10.0],
        health: HealthRoll { base: [5.0, 15.0], per_rank: [0.0, 0.0], rank_roll: Vec::new() },
    });
    let f = r.ship_id("fighter").unwrap();
    let shapes = r.ships.iter().map(|_| Shape::sphere(5.0)).collect();
    let mut w = World::new(Arc::new(r), Arc::new(shapes), 7);
    let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    w.get_mut(me).unwrap().pilot_health = Some(80.0);
    apply_damage(&mut w, me, 10_000.0, Vec3::NEG_Z * 5.0);
    assert!(w.get(me).is_none(), "gone");
    let h = w.ships[me.index as usize].pilot_health.unwrap();
    assert!((70.0..=75.0).contains(&h), "{h}");
}

/// #146: fighter-scale impacts never spin a station, and barely spin a capital ship
/// or a freighter. A station has no pilot to kill (only crewed classes do), is
/// immovable in a collision, and a heavy hull takes a fighter's knock in its stride.
#[test]
fn fighter_impacts_leave_stations_and_heavy_hulls_steady() {
    use crate::content::behaviour::HealthRoll;
    use crate::content::equipment::PilotInjury;
    use crate::content::rules::{ShipClassId, ShipKind};
    let mut r = (*rules()).clone();
    r.damage.pilot_injury = Some(PilotInjury {
        amount: [1.0, 3.0],
        collision: [5.0, 10.0],
        destroyed: [0.0, 0.0],
        health: HealthRoll { base: [5.0, 15.0], per_rank: [0.0, 0.0], rank_roll: Vec::new() },
    });
    let base = r.ship_id("base").unwrap();
    let f = r.ship_id("fighter").unwrap();
    assert!(!r.ship(base).crewed && r.ship(f).crewed, "crewed by kind by default");
    // A heavy hull: a capital ship and a freighter, five times a fighter's radius.
    let mut heavy = Vec::new();
    for kind in [ShipKind::Capital, ShipKind::Freighter] {
        let mut c = r.ship(f).clone();
        c.id = format!("{kind:?}");
        c.kind = kind;
        r.ships.push(c);
        heavy.push(ShipClassId((r.ships.len() - 1) as u16));
    }
    let mut shapes: Vec<Shape> = r.ships.iter().map(|_| Shape::sphere(5.0)).collect();
    for h in &heavy {
        shapes[h.0 as usize] = Shape::sphere(25.0);
    }
    let r = Arc::new(r);
    let mut w = World::new(r.clone(), Arc::new(shapes), 7);
    // The station: rammed head-on and glancing, 40 times, then shot to pieces' edge.
    let st = w.spawn(base, FactionId(2), "base", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    assert_eq!(w.get(st).unwrap().pilot_health, None, "a station has no pilot");
    let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    for k in 0..40 {
        let side = if k % 2 == 0 { 0.0 } else { 3.0 };
        let s = w.get_mut(me).unwrap();
        (s.position, s.velocity) = (Vec3::new(side, 0.0, 9.0), Vec3::new(-40.0 * side, 0.0, -150.0));
        w.contacts.clear();
        ship_collisions(&mut w);
    }
    for _ in 0..50 {
        let at = w.get(st).unwrap().position;
        apply_damage(&mut w, st, 50.0, at);
    }
    let s = w.get(st).unwrap();
    assert!(s.angular_velocity.length() < 1e-6 && s.velocity.length() < 1e-6, "{s:?}");
    assert_eq!(s.tumble, 0.0);
    // Even a station a modder marks crewed is anchored when its crew falls.
    let mut w2 = World::new(r.clone(), Arc::new(r.ships.iter().map(|_| Shape::sphere(5.0)).collect()), 7);
    let st2 = w2.spawn(base, FactionId(2), "base", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    w2.get_mut(st2).unwrap().pilot_health = Some(1.0);
    hurt_pilot(&mut w2, st2, 5.0);
    let s = w2.get(st2).unwrap();
    assert!(s.angular_velocity.length() < 1e-6 && s.velocity.length() < 1e-6);
    // A fighter glancing off a capital ship and a freighter: the fighter bounces and
    // spins, the heavy hull's spin stays tiny (radius cubed: 125 times the mass).
    for h in heavy {
        let hv = w.spawn(h, FactionId(2), "heavy", Vec3::new(0.0, 500.0, 0.0), Quat::IDENTITY, Pilot::External);
        let s = w.get_mut(me).unwrap();
        (s.position, s.velocity, s.angular_velocity) = (
            Vec3::new(0.0, 500.0, 0.0) + Vec3::new(0.3, 0.0, 0.95).normalize() * (30.0 * BODY_RADIUS_FRACTION * 0.9),
            Vec3::new(-60.0, 0.0, -150.0),
            Vec3::ZERO,
        );
        w.contacts.clear();
        ship_collisions(&mut w);
        let (big, small) = (w.get(hv).unwrap(), w.get(me).unwrap());
        assert!(small.angular_velocity.length() > 0.5, "the fighter tumbles: {:?}", small.angular_velocity);
        assert!(big.angular_velocity.length() < 0.05, "{:?}: {:?}", big.class, big.angular_velocity);
        assert!(big.velocity.length() < 3.0, "and is barely pushed: {:?}", big.velocity);
        assert_eq!(big.tumble, 0.0);
        w.get_mut(hv).unwrap().alive = false;
    }
}

#[test]
fn a_glancing_hit_sends_a_fighter_tumbling() {
    let (mut w, me, foe) = duel();
    // The foe sits just off my right side; I slide into it sideways while flying ahead.
    w.get_mut(foe).unwrap().position = Vec3::new(5.5, 0.0, 0.0);
    w.get_mut(me).unwrap().velocity = Vec3::new(60.0, 0.0, -150.0);
    ship_collisions(&mut w);
    let s = w.get(me).unwrap();
    assert!(s.velocity.x < 60.0, "pushed back off the foe: {:?}", s.velocity);
    assert!(s.angular_velocity.length() > 0.5, "the side impact spins the craft: {:?}", s.angular_velocity);
    assert!(s.tumble > 0.0, "and starts a tumble");
    let foe_s = w.get(foe).unwrap();
    assert!(foe_s.velocity.x > 0.0 && foe_s.tumble > 0.0, "the foe is knocked away and spun too");
    // During the tumble the stick barely turns the ship; afterwards control returns.
    let class = w.rules.ship(s.class).clone();
    let flight = w.rules.flight.clone();
    let mut ship = s.clone();
    ship.controls = crate::sim::Controls { yaw: 1.0, ..Default::default() };
    let spin_before = ship.angular_velocity;
    crate::sim::flight::step(&mut ship, &class, &flight, TICK);
    assert!((ship.angular_velocity - spin_before).length() < 0.2, "spin persists, control is weak");
    for _ in 0..(4.0 / TICK) as usize {
        crate::sim::flight::step(&mut ship, &class, &flight, TICK);
    }
    assert_eq!(ship.tumble, 0.0, "recovered");
}

#[test]
fn pressed_together_ships_make_one_impact() {
    let (mut w, me, foe) = duel();
    w.get_mut(foe).unwrap().position = Vec3::new(0.0, 0.0, -5.5);
    let mut impacts = 0;
    for _ in 0..30 {
        // A wingman that keeps pushing: velocity into the other ship every tick.
        w.get_mut(me).unwrap().velocity = Vec3::NEG_Z * 40.0;
        let p = w.get(me).unwrap().position;
        w.get_mut(me).unwrap().position = p + Vec3::NEG_Z * 40.0 * TICK;
        w.events.clear();
        ship_collisions(&mut w);
        impacts += w.events.iter().filter(|e| matches!(e, SimEvent::Collision { .. })).count();
    }
    assert_eq!(impacts, 1, "one impact sound for one continuous contact");
    // Parting and touching again is a new impact.
    w.get_mut(me).unwrap().position = Vec3::new(0.0, 0.0, 50.0);
    w.events.clear();
    ship_collisions(&mut w);
    assert!(w.contacts.is_empty());
    w.get_mut(foe).unwrap().velocity = Vec3::ZERO; // the pushes left it drifting away
    let foe_at = w.get(foe).unwrap().position; // and shoved along
    let s = w.get_mut(me).unwrap();
    s.position = foe_at + Vec3::Z * 5.5;
    s.velocity = Vec3::NEG_Z * 40.0; // closing again
    ship_collisions(&mut w);
    assert_eq!(w.events.iter().filter(|e| matches!(e, SimEvent::Collision { .. })).count(), 1);
}

/// A duel by the original's link modes, my fighter carrying laser, heavy, laser.
fn mixed_guns() -> (World, ShipId) {
    let (mut w, me, _) = duel();
    let mut r = (*w.rules).clone();
    r.flight.link_modes = crate::content::rules::LinkModes::Original;
    let mut heavy = r.beams[0].clone();
    (heavy.id, heavy.name) = ("heavy".into(), "Heavy".into());
    r.beams.push(heavy);
    let h = crate::content::rules::BeamId(r.beams.len() as u16 - 1);
    let c = w.get(me).unwrap().class.0 as usize;
    let laser = r.ships[c].beams[0];
    r.beams[laser.0 as usize].rate_of_fire = 2.0;
    r.ships[c].beams = vec![laser, h, laser];
    w.rules = Arc::new(r);
    let s = w.get_mut(me).unwrap();
    (s.beam_cooldown, s.beam_hp) = (vec![0.0; 3], vec![0.0; 3]);
    (s.link_mode, s.energy) = (LinkMode::Unlinked, 1000.0);
    (w, me)
}

#[test]
fn unlinked_guns_of_one_type_take_turns_half_a_period_apart() {
    let (mut w, me) = mixed_guns();
    // Two shots a second each: the two lasers together fire every quarter second, and the
    // heavy gun between them never does.
    let mut shots = Vec::new();
    for tick in 0..60 {
        w.get_mut(me).unwrap().controls.fire_beams = true;
        let before = w.bolts.len();
        step(&mut w, TICK);
        if w.bolts.len() > before {
            shots.push(tick);
        }
        assert_ne!(w.get(me).unwrap().next_mount, 1);
    }
    assert!((4..=5).contains(&shots.len()), "{shots:?}");
    assert!(shots.windows(2).all(|p| (14..=17).contains(&(p[1] - p[0]))), "{shots:?}");
}

#[test]
fn the_beam_key_selects_the_next_type_and_passes_over_guns_of_the_same() {
    let (mut w, me) = mixed_guns();
    let press = |w: &mut World| {
        w.get_mut(me).unwrap().controls.cycle_beam = true;
        step(w, TICK);
        w.get_mut(me).unwrap().controls.cycle_beam = false;
        w.get(me).unwrap().next_mount
    };
    assert_eq!(press(&mut w), 1);
    assert!(w.events.iter().any(|e| matches!(e, SimEvent::Message { text, .. } if text == "HEAVY")));
    assert_eq!(press(&mut w), 2, "back to a laser");
    assert_eq!(press(&mut w), 1);
    let l = crate::content::rules::BeamId(0);
    assert_eq!(next_beam_type(&[l, l], 0), None, "only one type");
    assert_eq!(next_beam_type(&[], 0), None);
}

/// A campaign's `hit_margin` widens the sphere a small craft is hit in: a shot 7 m off a 5 m
/// craft misses, and hits with a margin of 3 m.
#[test]
fn a_hit_margin_makes_near_misses_hit() {
    let (mut w, me, foe) = duel();
    let (a, b) = (Vec3::new(7.0, 0.0, 0.0), Vec3::new(7.0, 0.0, -400.0));
    assert_eq!(first_hit(&w, a, b, me), None);
    let mut r = (*w.rules).clone();
    r.flight.physics.hit_margin = 3.0;
    w.rules = Arc::new(r);
    assert_eq!(first_hit(&w, a, b, me).map(|(j, _)| w.id_of(j)), Some(foe));
    // Nine metres off is still a miss.
    assert_eq!(first_hit(&w, a + Vec3::X * 2.0, b + Vec3::X * 2.0, me), None);
}

/// `me` runs into `foe` at `speed` with `shield` left (of 100) under `crash` rules; what is left
/// of both hulls, as shares.
fn crash(speed: f32, shield: f32) -> (f32, f32, World, ShipId) {
    let (mut w, me, foe) = duel();
    let r = Arc::make_mut(&mut w.rules);
    (r.flight.collision.shields, r.flight.collision.crash) = (0.2, 0.25);
    w.get_mut(foe).unwrap().position = Vec3::new(0.0, 0.0, -4.0);
    for id in [me, foe] {
        let s = w.get_mut(id).unwrap();
        (s.shield_max, s.shield_fore, s.shield_aft, s.armor) = (100.0, shield, shield, 0.0);
    }
    w.get_mut(me).unwrap().velocity = Vec3::NEG_Z * speed;
    ship_collisions(&mut w);
    let left = |id: ShipId| {
        let s = &w.ships[id.index as usize];
        s.hull.max(0.0) / w.rules.ship(s.class).hull
    };
    let (a, b) = (left(me), left(foe));
    (a, b, w, me)
}

#[test]
fn without_shields_a_collision_is_a_crash() {
    let (cushioned, ..) = crash(40.0, 100.0);
    let (slow, other, ..) = crash(12.0, 0.0);
    let (fast, ..) = crash(24.0, 0.0);
    let (ram, _, w, me) = crash(400.0, 0.0);
    assert_eq!(cushioned, 1.0, "the shield takes it");
    assert!(slow < 1.0 && other < 1.0, "both are hurt: {slow} {other}");
    assert!((1.0 - fast) > 2.5 * (1.0 - slow), "by the square of the speed: {slow} {fast}");
    assert!(ram <= 0.0 && w.get(me).is_none(), "destroyed");
    assert!(w.events.iter().any(|e| matches!(e, SimEvent::Destroyed { ship, .. } if *ship == me)));
}

#[test]
fn the_lighter_one_takes_most_of_a_crash() {
    let c = crate::content::rules::CollisionRules { crash: 0.25, ..Default::default() };
    assert_eq!(c.crash_at(8.0, 1.0, 1.0), 0.0, "a nudge");
    assert_eq!(c.crash_at(20.0, 1.0, 1.0), 50.0);
    assert!(c.crash_at(20.0, 1.0, 1000.0) > 99.0 && c.crash_at(20.0, 1000.0, 1.0) < 0.2);
}

#[test]
fn a_rattle_of_little_impacts_is_heard_once() {
    let (mut w, me, _) = duel();
    Arc::make_mut(&mut w.rules).flight.collision.crash = 0.25;
    for _ in 0..30 {
        heard(&mut w, me, 5.0, Vec3::ZERO);
        w.time += 0.016;
    }
    assert_eq!(w.events.len(), 1);
    heard(&mut w, me, 50.0, Vec3::ZERO);
    assert_eq!(w.events.len(), 2, "a harder one is");
}
