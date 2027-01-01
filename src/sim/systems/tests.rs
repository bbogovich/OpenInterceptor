//! Unit tests of `sim/systems.rs`.

use super::*;
use crate::content::rules::FactionId;
use crate::sim::test_support::world;
use crate::sim::{Pilot, TICK};
use glam::{Quat, Vec3};

fn rules5() -> PowerRules {
    PowerRules { budget: 6, ..PowerRules::default() }
}

#[test]
fn shared_recharge_fills_the_favoured_bank_first() {
    let mut w = world();
    let f = w.rules.ship_id("fighter").unwrap();
    let id = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    let s = w.get_mut(id).unwrap();
    // shield_max 40. Forward: 10 points go fore until it is full, the rest aft.
    (s.shield_fore, s.shield_aft) = (35.0, 0.0);
    s.power.balance = ShieldBalance::Forward;
    share_recharge(s, 10.0);
    assert_eq!((s.shield_fore, s.shield_aft), (40.0, 5.0));
    // Equal: half each; a full bank's half spills to the other.
    (s.shield_fore, s.shield_aft) = (39.0, 0.0);
    s.power.balance = ShieldBalance::Equal;
    share_recharge(s, 10.0);
    assert_eq!((s.shield_fore, s.shield_aft), (40.0, 9.0));
    s.power.balance = ShieldBalance::Aft;
    (s.shield_fore, s.shield_aft) = (0.0, 38.0);
    share_recharge(s, 10.0);
    assert_eq!((s.shield_fore, s.shield_aft), (8.0, 40.0));
    // Through `recharge`: the generator's rate is shared, not given to each bank.
    let mut p = w.rules.power.clone();
    p.balance = BalanceMode::Share;
    let class = w.rules.ship(f).clone();
    let s = w.get_mut(id).unwrap();
    (s.shield_fore, s.shield_aft) = (0.0, 0.0);
    s.power.balance = ShieldBalance::Equal;
    s.power.shield = p.levels() - 1;
    recharge(s, &class, &p, 1.0);
    assert!((s.shield_fore + s.shield_aft - class.shield_recharge).abs() < 1e-4);
}

#[test]
fn raising_takes_power_from_the_other_setting() {
    let r = rules5();
    let mut p = Power { beam: 3, shield: 3, balance: ShieldBalance::Equal };
    assert!(raise(&mut p, Setting::Beam, &r, 0));
    assert_eq!((p.beam, p.shield), (4, 2), "6-step budget: beam up, shield down");
    assert!(!raise(&mut p, Setting::Beam, &r, 0), "already at E");
    assert!(raise(&mut p, Setting::Shield, &r, 0));
    assert_eq!((p.beam, p.shield), (3, 3));
    // With 6 steps used by switched-on systems nothing can be raised.
    let before = p;
    assert!(!raise(&mut p, Setting::Shield, &r, 6));
    assert_eq!(p, before, "a refused change leaves the settings alone");
    let mut low = Power { beam: 0, shield: 0, balance: ShieldBalance::Equal };
    assert!(raise(&mut low, Setting::Shield, &r, 0), "spare budget: nothing else changes");
    assert_eq!((low.beam, low.shield), (0, 1));
}

#[test]
fn cycling_wraps_to_a() {
    let r = rules5();
    let mut p = Power { beam: 4, shield: 2, balance: ShieldBalance::Equal };
    assert!(cycle(&mut p, Setting::Beam, &r, 0));
    assert_eq!(p.beam, 0);
    for _ in 0..4 {
        assert!(cycle(&mut p, Setting::Beam, &r, 0));
    }
    assert_eq!((p.beam, p.shield), (4, 2));
}

#[test]
fn balance_caps_and_message() {
    assert_eq!(shield_caps(100.0, ShieldBalance::Equal, 0.5), (100.0, 100.0));
    assert_eq!(shield_caps(100.0, ShieldBalance::Forward, 0.5), (150.0, 50.0));
    assert_eq!(shield_caps(100.0, ShieldBalance::Aft, 0.5), (50.0, 150.0));
    let r = PowerRules { beam_recharge: vec![0.0, 7.0, 10.0, 15.0, 22.0], ..PowerRules::default() };
    let p = Power { beam: 2, shield: 4, balance: ShieldBalance::Equal };
    assert_eq!(power_message(&p, &r, None), "BEAMS C 45%  SHIELDS E 100%");
    assert_eq!(power_message(&p, &r, Some(0.5)), "BEAMS C 45%  SHIELDS E 100%  ENGINES 50%");
}

fn fighter(w: &mut World) -> ShipId {
    let f = w.rules.ship_id("fighter").unwrap();
    w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External)
}

fn press(w: &mut World, id: ShipId, r: Requests) {
    w.get_mut(id).unwrap().controls.requests = r;
    w.step();
}

fn messages(w: &World) -> Vec<String> {
    w.events
        .iter()
        .filter_map(|e| if let SimEvent::Message { text, .. } = e { Some(text.clone()) } else { None })
        .collect()
}

#[test]
fn requests_change_power_and_balance() {
    let mut w = world();
    let me = fighter(&mut w);
    press(&mut w, me, Requests { power_to_beams: true, shield_balance: true, ..Default::default() });
    let s = w.get(me).unwrap();
    assert_eq!((s.power.beam, s.power.shield, s.power.balance), (4, 2, ShieldBalance::Forward));
    assert!(messages(&w).iter().any(|m| m.starts_with("BEAMS E")), "{:?}", messages(&w));
}

#[test]
fn sliders_set_power_levels_and_balance_outright() {
    let mut w = crate::sim::test_support::world();
    let f = w.rules.ship_id("fighter").unwrap();
    let me = w.spawn(
        f,
        crate::content::rules::FactionId(0),
        "me",
        glam::Vec3::ZERO,
        glam::Quat::IDENTITY,
        crate::sim::Pilot::External,
    );
    let top = w.rules.power.levels() - 1;
    press(&mut w, me, Requests { set_beam: Some(top), set_balance: Some(ShieldBalance::Aft), ..Default::default() });
    let p = w.get(me).unwrap().power;
    assert_eq!((p.beam, p.balance), (top, ShieldBalance::Aft));
    assert!(power_used(w.get(me).unwrap(), &w.rules) <= w.rules.power.budget as u32, "shields gave way to the budget");
    press(&mut w, me, Requests { set_shield: Some(0), set_beam: Some(0), ..Default::default() });
    let p = w.get(me).unwrap().power;
    assert_eq!((p.beam, p.shield), (0, 0));
}

#[test]
fn shield_balance_moves_points_forward_and_recharge_follows_power() {
    let mut w = world();
    let me = fighter(&mut w);
    {
        let s = w.get_mut(me).unwrap();
        s.power.balance = ShieldBalance::Forward;
        s.shield_fore = 10.0;
        s.shield_aft = 40.0;
    }
    for _ in 0..600 {
        w.step();
    }
    let s = w.get(me).unwrap();
    // Test fighter: Shields = 40, so forward balance = 60 fore / 20 aft.
    assert!(
        (s.shield_fore - 60.0).abs() < 0.5 && (s.shield_aft - 20.0).abs() < 0.5,
        "{} {}",
        s.shield_fore,
        s.shield_aft
    );
    // Shield charge A: no recharge at all.
    let s = w.get_mut(me).unwrap();
    s.power.shield = 0;
    s.power.balance = ShieldBalance::Equal;
    s.shield_fore = 5.0;
    s.shield_aft = 5.0;
    s.energy = 0.0;
    s.power.beam = 0;
    w.step();
    let s = w.get(me).unwrap();
    assert_eq!((s.shield_fore, s.energy), (5.0, 0.0), "level A recharges nothing");
}

#[test]
fn damage_knocks_systems_out_and_repairs_bring_them_back() {
    let mut w = world();
    let me = fighter(&mut w);
    let engines = w.get(me).unwrap().system(SystemKind::Engines).unwrap().0;
    // Hit until the engines are out (systems are picked at random, so keep going).
    let mut tries = 0;
    while w.get(me).unwrap().efficiency(SystemKind::Engines) > 0.0 && tries < 500 {
        damage_system(&mut w, me, 40.0);
        tries += 1;
    }
    let s = w.get(me).unwrap();
    assert!(s.efficiency(SystemKind::Engines) == 0.0);
    let destroyed = s.systems[engines].destroyed;
    // Repair: the worst system first, at RepairRate hp/s.
    for _ in 0..(60 * 600) {
        w.step();
    }
    let s = w.get(me).unwrap();
    if !destroyed {
        assert_eq!(s.systems[engines].condition(), Condition::Ok, "repaired");
    }
    assert!(s.systems.iter().all(|x| x.destroyed || x.hp == x.max), "everything repairable was repaired");
}

#[test]
fn systems_can_be_destroyed_beyond_repair() {
    let mut w = world();
    let me = fighter(&mut w);
    {
        let s = w.get_mut(me).unwrap();
        let n = s.systems.len();
        s.systems.truncate(1); // only engines remain, so the random pick is certain
        assert!(n > 1);
    }
    damage_system(&mut w, me, 1000.0);
    let s = w.get(me).unwrap();
    assert_eq!(s.systems[0].condition(), Condition::Destroyed);
    assert!(w.events.iter().any(|e| matches!(e, SimEvent::SystemChanged { condition: Condition::Destroyed, .. })));
    for _ in 0..600 {
        w.step();
    }
    assert_eq!(w.get(me).unwrap().systems[0].condition(), Condition::Destroyed, "never repaired");
}

#[test]
fn disabled_when_engines_and_manoeuvring_are_out() {
    let mut w = world();
    let me = fighter(&mut w);
    let s = w.get_mut(me).unwrap();
    for sys in &mut s.systems {
        if matches!(sys.kind, SystemKind::Engines | SystemKind::Manoeuvring) {
            sys.set_hp(0.0);
        }
    }
    s.throttle = 1.0;
    w.step();
    assert!(w.events.iter().any(|e| matches!(e, SimEvent::Disabled { .. })));
    let s = w.get(me).unwrap();
    assert!(s.disabled);
    assert!(s.velocity.length() < 1e-3, "no thrust without engines");
}

/// The test world with the original's damage and repair rules (synthetic numbers in
/// the original's shape, flight README §4.1, §4.3, §5, §11): repair order, the system
/// table, step efficiencies, a floored flight control, 20-point beam mounts and
/// 25-point launchers. `change` may edit the rules further before anything spawns.
fn original_world(change: impl Fn(&mut Ruleset)) -> (World, ShipId) {
    use crate::content::equipment::{Efficiency, RepairItem as R, SystemRoll, SystemTable};
    let mut w = world();
    let mut r = (*w.rules).clone();
    r.damage.repair_order = Some(vec![
        R::System(SystemKind::Engines),
        R::Hull,
        R::System(SystemKind::Shields),
        R::System(SystemKind::Manoeuvring),
        R::System(SystemKind::Hyperdrive),
        R::System(SystemKind::Sensors),
        R::Beams,
        R::Launchers,
        R::Others,
    ]);
    r.damage.destroy_below = 0.0;
    r.damage.repair_rate = 2.0;
    let steps = |t: &[(f32, f32)]| {
        let mut steps = [(0.0, 0.0); Efficiency::MAX_STEPS];
        steps[..t.len()].copy_from_slice(t);
        Efficiency::Steps { steps, len: t.len() as u8 }
    };
    for d in &mut r.systems {
        match d.kind {
            SystemKind::Engines => {
                d.efficiency = steps(&[(0.5, 0.5), (0.25, 0.25), (0.15, 0.0)]);
                d.disables_below = 0.15;
            }
            SystemKind::Shields => d.efficiency = steps(&[(0.5, 0.5), (0.25, 0.0)]),
            SystemKind::Manoeuvring => {
                (d.hit_points, d.efficiency, d.min_hit_points) = (40.0, Efficiency::Linear, 1.0);
            }
            SystemKind::Sensors | SystemKind::Hyperdrive => d.efficiency = Efficiency::Ignore,
            _ => {}
        }
    }
    for b in &mut r.beams {
        b.hit_points = 20.0;
    }
    for m in &mut r.missiles {
        m.launcher_hit_points = 25.0;
    }
    r.damage.system_table =
        Some(SystemTable { tries: 5, rolls: vec![SystemRoll { chance: 1.0, hit: SystemHit::Beams, carry: false }] });
    change(&mut r);
    w.rules = std::sync::Arc::new(r);
    let me = fighter(&mut w);
    (w, me)
}

fn sys(w: &World, id: ShipId, kind: SystemKind) -> crate::sim::SystemState {
    *w.get(id).unwrap().system(kind).unwrap().1
}

#[test]
fn repair_follows_the_order_hull_included_at_two_a_second() {
    let (mut w, me) = original_world(|_| {});
    {
        let s = w.get_mut(me).unwrap();
        s.hull = 50.0;
        for x in &mut s.systems {
            if x.kind == SystemKind::Shields {
                x.set_hp(10.0);
            }
        }
    }
    for _ in 0..60 {
        w.step();
    }
    // D-02: the hull comes before the shield generator, 2 points a second.
    let s = w.get(me).unwrap();
    assert!((s.hull - 52.0).abs() < 1e-2, "{}", s.hull);
    assert_eq!(sys(&w, me, SystemKind::Shields).hp, 10.0, "waits for the hull");
    // A damage control computer doubles it: 4 a second (repair_rate 2 as a factor).
    let (mut w, me) = original_world(|r| {
        let id = r.system_id("damage_control").unwrap();
        r.systems[id.0 as usize].repair_rate = 2.0;
    });
    let dc = w.rules.system_id("damage_control").unwrap();
    let def = w.rules.system(dc).clone();
    w.get_mut(me).unwrap().systems.push(crate::sim::SystemState::from_def(dc, &def));
    w.get_mut(me).unwrap().hull = 50.0;
    for _ in 0..60 {
        w.step();
    }
    assert!((w.get(me).unwrap().hull - 54.0).abs() < 1e-2);
    // The engine comes first of all; a system at 0 is never repaired.
    let (mut w, me) = original_world(|_| {});
    {
        let s = w.get_mut(me).unwrap();
        s.hull = 50.0;
        s.systems.iter_mut().filter(|x| x.kind == SystemKind::Engines).for_each(|x| x.set_hp(90.0));
        s.systems.iter_mut().filter(|x| x.kind == SystemKind::Sensors).for_each(|x| x.set_hp(0.0));
    }
    for _ in 0..60 {
        w.step();
    }
    assert!((sys(&w, me, SystemKind::Engines).hp - 92.0).abs() < 1e-2);
    assert_eq!(w.get(me).unwrap().hull, 50.0);
    w.get_mut(me).unwrap().hull = 100.0;
    for _ in 0..600 {
        w.step();
    }
    assert_eq!(sys(&w, me, SystemKind::Sensors).hp, 0.0, "never repaired from 0");
}

#[test]
fn efficiency_steps_and_the_engine_failure_below_fifteen_percent() {
    let (mut w, me) = original_world(|_| {});
    let set = |w: &mut World, kind, hp| {
        let s = w.get_mut(me).unwrap();
        s.systems.iter_mut().filter(|x| x.kind == kind).for_each(|x| x.set_hp(hp));
    };
    // D-06: engine 100 hp → ×0.5 below 50, ×0.25 below 25, none below 15.
    for (hp, eff) in [(60.0, 1.0), (49.0, 0.5), (24.0, 0.25), (16.0, 0.25), (14.0, 0.0)] {
        set(&mut w, SystemKind::Engines, hp);
        assert_eq!(w.get(me).unwrap().efficiency(SystemKind::Engines), eff, "engine at {hp}");
    }
    // Flight control works in proportion (q = HP / 40).
    set(&mut w, SystemKind::Manoeuvring, 10.0);
    assert_eq!(w.get(me).unwrap().efficiency(SystemKind::Manoeuvring), 0.25);
    // RQ-C-16: at 16 % the ship still flies; at 14 % it is disabled, the cloak drops.
    set(&mut w, SystemKind::Engines, 16.0);
    w.step();
    assert!(!w.get(me).unwrap().disabled);
    let cloak = w.rules.system_id("cloak").unwrap();
    let def = w.rules.system(cloak).clone();
    let s = w.get_mut(me).unwrap();
    s.systems.push(crate::sim::SystemState { on: true, ..crate::sim::SystemState::from_def(cloak, &def) });
    (s.throttle, s.velocity, s.hull) = (1.0, Vec3::ZERO, 50.0);
    set(&mut w, SystemKind::Engines, 14.0);
    w.step();
    let s = w.get(me).unwrap();
    assert!(s.disabled && !s.cloaked() && !s.afterburning);
    assert!(w.events.iter().any(|e| matches!(e, SimEvent::Disabled { .. })));
    assert!(s.velocity.length() < 1e-3, "no thrust");
    // A disabled ship repairs its hull before the engine.
    let hull = s.hull;
    for _ in 0..60 {
        w.step();
    }
    assert!((w.get(me).unwrap().hull - hull - 2.0).abs() < 1e-2);
    assert_eq!(sys(&w, me, SystemKind::Engines).hp, 14.0);
}

#[test]
fn damaged_sensors_and_hyperdrives_change_nothing_when_set_to_ignore() {
    let (mut w, me) = original_world(|_| {});
    let s = w.get_mut(me).unwrap();
    for x in &mut s.systems {
        if matches!(x.kind, SystemKind::Sensors | SystemKind::Hyperdrive) {
            x.set_hp(x.max * 0.1);
        }
    }
    // RQ-C-17: full lock speed and a normal jump time at 10 %.
    assert_eq!((s.efficiency(SystemKind::Sensors), s.efficiency(SystemKind::Hyperdrive)), (1.0, 1.0));
    let rules = w.rules.clone();
    let msg = toggle_hyperspace(w.get_mut(me).unwrap(), &rules, JumpWay::Anywhere);
    assert!(msg.contains(&format!("{:.0}", w.rules.flight.hyperspace_time)), "{msg}");
}

#[test]
fn the_system_table_strikes_mounts_and_carries_over() {
    use crate::content::equipment::{SystemRoll, SystemTable};
    // Every roll hits beam mounts: 30 damage wrecks one 20-point mount; no carry.
    let (mut w, me) = original_world(|_| {});
    damage_system(&mut w, me, 30.0);
    let s = w.get(me).unwrap();
    assert_eq!(s.beam_hp.iter().filter(|h| **h == 0.0).count(), 1, "{:?}", s.beam_hp);
    assert_eq!(s.beam_hp.iter().filter(|h| **h == 20.0).count(), 1, "the rest is lost");
    // The wrecked mount no longer fires; the other fires alone.
    let k = s.beam_hp.iter().position(|h| *h == 0.0).unwrap();
    let class = w.rules.ship(s.class).clone();
    assert_eq!(crate::sim::combat::mount_rate(&w.rules, &class, s, k), 0.0);
    let s = w.get_mut(me).unwrap();
    s.beam_hp[k] = 8.0; // 40 %: half rate
    assert_eq!(crate::sim::combat::mount_rate(&w.rules, &class, w.get(me).unwrap(), k), 0.5);
    // A launcher destroyed loses its rounds.
    let (mut w, me) = original_world(|r| {
        r.damage.system_table = Some(SystemTable {
            tries: 5,
            rolls: vec![SystemRoll { chance: 1.0, hit: SystemHit::Launchers, carry: false }],
        });
    });
    damage_system(&mut w, me, 30.0);
    let s = w.get(me).unwrap();
    assert_eq!((s.rack_hp[0], s.missiles[0].1), (0.0, 0));
    // Shields carry: 70 on a 50-point generator → 0, and 20 goes on to the next roll
    // (the generator again, now at 0: a used-up try), so the shields end at 0 and
    // nothing else is touched.
    let (mut w, me) = original_world(|r| {
        r.damage.system_table = Some(SystemTable {
            tries: 5,
            rolls: vec![SystemRoll { chance: 1.0, hit: SystemHit::System(SystemKind::Shields), carry: true }],
        });
    });
    damage_system(&mut w, me, 70.0);
    let sh = sys(&w, me, SystemKind::Shields);
    assert!(sh.destroyed && sh.hp <= 0.0, "0 is final with destroy_below 0");
    // Flight control is floored at 1 hit point.
    let (mut w, me) = original_world(|r| {
        r.damage.system_table = Some(SystemTable {
            tries: 1,
            rolls: vec![SystemRoll { chance: 1.0, hit: SystemHit::System(SystemKind::Manoeuvring), carry: false }],
        });
    });
    damage_system(&mut w, me, 500.0);
    let m = sys(&w, me, SystemKind::Manoeuvring);
    assert_eq!((m.hp, m.destroyed), (1.0, false));
}

#[test]
fn the_system_table_rolls_follow_their_weights() {
    use crate::content::equipment::{SystemRoll, SystemTable};
    // 50 % engines, 30 % sensors, 20 % nothing: count where 10,000 rolls land.
    let (mut w, me) = original_world(|r| {
        r.damage.system_table = Some(SystemTable {
            tries: 1,
            rolls: vec![
                SystemRoll { chance: 0.5, hit: SystemHit::System(SystemKind::Engines), carry: false },
                SystemRoll { chance: 0.3, hit: SystemHit::System(SystemKind::Sensors), carry: false },
            ],
        });
    });
    let (mut e, mut se) = (0.0, 0.0);
    for _ in 0..10_000 {
        let s = w.get_mut(me).unwrap();
        s.systems.iter_mut().for_each(|x| x.hp = x.max);
        damage_system(&mut w, me, 1.0);
        e += f32::from(sys(&w, me, SystemKind::Engines).hp < 100.0);
        se += f32::from(sys(&w, me, SystemKind::Sensors).hp < 60.0);
    }
    assert!((e / 10_000.0 - 0.5).abs() < 0.03, "engines {e}");
    assert!((se / 10_000.0 - 0.3).abs() < 0.03, "sensors {se}");
}

#[test]
fn hyperspace_counts_down_aborts_and_departs() {
    let mut w = world();
    let me = fighter(&mut w);
    press(&mut w, me, Requests { hyperspace: true, ..Default::default() });
    assert!(w.get(me).unwrap().hyperspace.is_some());
    press(&mut w, me, Requests { hyperspace: true, ..Default::default() });
    assert!(w.get(me).unwrap().hyperspace.is_none());
    assert!(messages(&w).contains(&"HYPERJUMP ABORTED".to_string()));
    press(&mut w, me, Requests { hyperspace: true, ..Default::default() });
    let mut departed = false;
    for _ in 0..(60 * 11) {
        w.step();
        departed |= w.events.iter().any(|e| matches!(e, SimEvent::Departed { ship, .. } if *ship == me));
    }
    assert!(departed && w.get(me).is_none() && w.ships[me.index as usize].departed);
}

#[test]
fn tractor_holds_a_disabled_target_and_captures_it_on_jump() {
    let mut w = world();
    let me = fighter(&mut w);
    let r = w.rules.ship_id("raider").unwrap();
    let prize = w.spawn(r, FactionId(1), "prize", Vec3::new(0.0, 0.0, -200.0), Quat::IDENTITY, Pilot::External);
    {
        let tractor = w.rules.system_id("tractor").unwrap();
        let s = w.get_mut(me).unwrap();
        s.systems.push(crate::sim::SystemState {
            on: false,
            ..crate::sim::SystemState::new(tractor, SystemKind::Tractor, 250.0)
        });
        s.target = Some(prize);
        s.power.beam = 1;
        s.power.shield = 1;
    }
    {
        let p = w.get_mut(prize).unwrap();
        for sys in &mut p.systems {
            if matches!(sys.kind, SystemKind::Engines | SystemKind::Manoeuvring) {
                sys.hp = -1.0;
                sys.destroyed = true;
            }
        }
    }
    press(&mut w, me, Requests { tractor: true, ..Default::default() });
    assert_eq!(w.get(me).unwrap().towing, Some(prize), "{:?}", messages(&w));
    // Fly away: the prize follows.
    w.get_mut(me).unwrap().velocity = Vec3::new(0.0, 0.0, 100.0);
    for _ in 0..300 {
        w.step();
    }
    let gap = w.get(me).unwrap().position.distance(w.get(prize).unwrap().position);
    assert!(gap < 250.0, "held within range: {gap}");
    // Beams cannot fire while the tractor is on.
    w.get_mut(me).unwrap().controls.fire_beams = true;
    let energy = w.get(me).unwrap().energy;
    w.step();
    assert!(w.bolts.is_empty() && w.get(me).unwrap().energy >= energy);
    w.get_mut(me).unwrap().controls.fire_beams = false;
    press(&mut w, me, Requests { hyperspace: true, ..Default::default() });
    let mut captured = false;
    for _ in 0..(60 * 11) {
        w.step();
        captured |= w.events.iter().any(|e| matches!(e, SimEvent::Captured { prize: p, .. } if *p == prize));
    }
    assert!(captured);
    assert!(w.get(prize).is_none() && w.ships[prize.index as usize].departed);
}

#[test]
fn tractor_needs_power_a_fitting_and_a_target_in_range() {
    let mut w = world();
    let me = fighter(&mut w);
    press(&mut w, me, Requests { tractor: true, cloak: true, ..Default::default() });
    assert_eq!(messages(&w), vec!["NO TRACTOR BEAM FITTED", "NO CLOAKING DEVICE FITTED"]);
    let cloak = w.rules.system_id("cloak").unwrap();
    w.get_mut(me)
        .unwrap()
        .systems
        .push(crate::sim::SystemState { on: false, ..crate::sim::SystemState::new(cloak, SystemKind::Cloak, 100.0) });
    // Start settings D/D use the whole 6-step budget, so the cloak (3 steps) refuses.
    press(&mut w, me, Requests { cloak: true, ..Default::default() });
    assert_eq!(messages(&w), vec!["INSUFFICIENT POWER FOR CLOAKING DEVICE"]);
    let s = w.get_mut(me).unwrap();
    s.power.beam = 1;
    s.power.shield = 1;
    press(&mut w, me, Requests { cloak: true, ..Default::default() });
    assert!(w.get(me).unwrap().cloaked());
}

#[test]
fn cloaked_ships_vanish_from_enemy_sensors_beyond_range() {
    let mut w = world();
    let me = fighter(&mut w);
    let r = w.rules.ship_id("raider").unwrap();
    let foe = w.spawn(r, FactionId(1), "foe", Vec3::new(0.0, 0.0, -2000.0), Quat::IDENTITY, Pilot::External);
    let cloak = w.rules.system_id("cloak").unwrap();
    let s = w.get_mut(me).unwrap();
    s.systems
        .push(crate::sim::SystemState { on: true, ..crate::sim::SystemState::new(cloak, SystemKind::Cloak, 100.0) });
    w.get_mut(foe).unwrap().target = Some(me);
    w.step();
    assert_eq!(w.get(foe).unwrap().target, None, "lost at 2 km");
    assert!(!detectable(&w, w.get(foe).unwrap(), w.get(me).unwrap()));
    w.get_mut(foe).unwrap().position = Vec3::new(0.0, 0.0, -100.0);
    assert!(detectable(&w, w.get(foe).unwrap(), w.get(me).unwrap()), "seen up close");
}

#[test]
fn ecm_makes_incoming_missiles_lose_their_target() {
    let mut w = world();
    let me = fighter(&mut w);
    let ecm = w.rules.system_id("ecm").unwrap();
    w.get_mut(me)
        .unwrap()
        .systems
        .push(crate::sim::SystemState { on: true, ..crate::sim::SystemState::new(ecm, SystemKind::Ecm, 100.0) });
    let dart = crate::content::rules::MissileId(0);
    let mut lost = 0;
    for k in 0..200 {
        w.missiles.clear();
        let _ = k;
        w.missiles.push(crate::sim::Missile::new(
            dart,
            ShipId { index: 99, generation: 0 },
            FactionId(1),
            Some(me),
            Vec3::new(0.0, 100.0, -150.0),
            Vec3::ZERO,
            5.0,
        ));
        countermeasures(&mut w, 1.0);
        if w.missiles[0].target.is_none() {
            lost += 1;
        }
    }
    // 10% per second at full strength: about 20 of 200.
    assert!((8..=40).contains(&lost), "{lost}");
    let _ = TICK;
}

/// With `every`, one roll at each interval, for every missile in range, whoever it chases.
#[test]
fn interval_countermeasures_roll_once_each_interval() {
    for (kind, name) in [(SystemKind::Ecm, "ecm"), (SystemKind::Cloak, "cloak")] {
        let mut w = world();
        let me = fighter(&mut w);
        let mut r = (*w.rules).clone();
        let id = r.system_id(name).unwrap();
        let def = &mut r.systems[id.0 as usize];
        (def.every, def.strength, def.range) = (2.0, 100.0, 1000.0);
        w.rules = std::sync::Arc::new(r);
        let state = crate::sim::SystemState::new(id, kind, 100.0);
        w.get_mut(me).unwrap().systems.push(crate::sim::SystemState { on: true, ..state });
        let far = ShipId { index: 98, generation: 0 };
        for target in [me, far] {
            w.missiles.push(crate::sim::Missile::new(
                crate::content::rules::MissileId(0),
                ShipId { index: 99, generation: 0 },
                FactionId(1),
                Some(target),
                Vec3::new(0.0, 100.0, -150.0),
                Vec3::ZERO,
                5.0,
            ));
        }
        let roll = |w: &mut World, t: f32| {
            w.time = t as f64;
            w.missiles.iter_mut().for_each(|m| m.age = t);
            countermeasures(w, 0.5);
            (w.missiles[0].target.is_none(), w.missiles[1].target.is_none())
        };
        assert_eq!(roll(&mut w, 1.5), (false, false), "{name}: not due yet");
        // A cloak hides only its own ship; ECM jams everything round it.
        assert_eq!(roll(&mut w, 2.0), (true, kind == SystemKind::Ecm), "{name}");
    }
}

/// A raider with a crew, just shot helpless, in a world where such craft recover.
fn stopped_raider(beaten: bool) -> (World, ShipId) {
    use crate::content::rules::DisabledRules;
    let mut w = world();
    std::sync::Arc::make_mut(&mut w.rules).flight.disabled = Some(DisabledRules {
        recovers: Some([2.0, 3.0]),
        recovers_to: 0.6,
        beaten,
        surrender: None,
        ..Default::default()
    });
    let r = w.rules.ship_id("raider").unwrap();
    let crew = Pilot::Ai(crate::sim::ai::AiState::new(crate::sim::ai::Behaviour::Idle, None, Vec3::ZERO));
    let id = w.spawn(r, FactionId(1), "prey", Vec3::ZERO, Quat::IDENTITY, crew);
    for sys in &mut w.get_mut(id).unwrap().systems {
        if matches!(sys.kind, SystemKind::Engines | SystemKind::Manoeuvring) {
            sys.set_hp(0.0);
        }
    }
    w.step();
    assert!(w.get(id).unwrap().disabled);
    (w, id)
}

#[test]
fn a_disabled_craft_recovers_after_a_while() {
    let (mut w, id) = stopped_raider(true);
    let run = |w: &mut World, seconds: f32| {
        let mut recovered = 0;
        for _ in 0..(seconds / TICK) as usize {
            w.step();
            recovered += w.events.iter().filter(|e| matches!(e, SimEvent::Recovered { ship } if *ship == id)).count();
        }
        recovered
    };
    assert_eq!(run(&mut w, 1.5), 0, "not before two seconds");
    assert_eq!(run(&mut w, 2.0), 1);
    let s = w.get(id).unwrap();
    assert!(!s.disabled && s.wanted_whole, "wingmen would rather stop it again");
    let engines = s.systems.iter().find(|y| y.kind == SystemKind::Engines).unwrap();
    assert!((engines.hp / engines.max - 0.6).abs() < 0.05, "{} of {}", engines.hp, engines.max);
}

#[test]
fn a_disabled_craft_that_gave_up_or_is_held_does_not_recover() {
    for held in [false, true] {
        let (mut w, id) = stopped_raider(true);
        if held {
            let tug = fighter(&mut w);
            // (Set again each tick: this tug has no beam to hold on with.)
            for _ in 0..(4.0 / TICK) as usize {
                w.get_mut(tug).unwrap().towing = Some(id);
                w.step();
            }
        } else {
            w.get_mut(id).unwrap().yielded = true;
            (0..(4.0 / TICK) as usize).for_each(|_| w.step());
        }
        assert!(w.get(id).unwrap().disabled, "held: {held}");
    }
}

/// Rules of the campaign's kind: parts break below a quarter and grow with the hull.
fn breaking(r: &mut Ruleset) {
    r.damage.broken_below = 0.25;
    r.damage.hull_share = 0.25;
    r.damage.rays_destroy = false;
    r.flight.breakdown = Some(crate::content::rules::Breakdown::default());
}

#[test]
fn a_part_below_a_quarter_is_broken_and_works_again_once_mended() {
    let (w, me) = original_world(breaking);
    let mut generator = sys(&w, me, SystemKind::Shields);
    generator.set_hp(generator.max * 0.24);
    assert_eq!(generator.efficiency(), 0.0, "broken");
    assert!(!generator.destroyed, "but not lost");
    generator.set_hp(generator.max * 0.6);
    assert!(generator.efficiency() > 0.0);
}

#[test]
fn a_bigger_craft_has_tougher_parts_that_take_as_long_to_mend() {
    let (w, _) = original_world(breaking);
    let d = &w.rules.damage;
    assert_eq!((d.part_points(70.0, 100.0), d.part_points(70.0, 2400.0)), (70.0, 600.0));
    assert_eq!(d.part_points(0.0, 2400.0), 0.0, "what cannot be struck stays so");
    assert_eq!((d.mending(100.0, 100.0), d.mending(100.0, 2400.0), d.mending(0.0, 2400.0)), (1.0, 6.0, 1.0));
}

#[test]
fn broken_engines_and_disabling_rays_are_told_apart() {
    for by_ray in [false, true] {
        let (mut w, me) = original_world(breaking);
        let s = w.get_mut(me).unwrap();
        s.ray_struck = by_ray;
        s.systems.iter_mut().filter(|x| x.kind == SystemKind::Engines).for_each(|x| x.set_hp(x.max * 0.05));
        w.step();
        let s = w.get(me).unwrap();
        assert!(s.disabled);
        assert_eq!(s.broken_down, !by_ray);
    }
}

#[test]
fn a_craft_that_must_stay_stopped_never_recovers() {
    let (mut w, _) = original_world(breaking);
    let r = std::sync::Arc::make_mut(&mut w.rules);
    r.flight.disabled = Some(crate::content::rules::DisabledRules {
        recovers: Some([1.0, 1.0]),
        recovers_to: 0.6,
        beaten: true,
        surrender: None,
        ..Default::default()
    });
    let mut stopped = |stays: bool| {
        let id = fighter(&mut w);
        let s = w.get_mut(id).unwrap();
        // (A crew of the computer's: the player's own craft is mended like any other.)
        s.pilot = Pilot::Ai(crate::sim::ai::AiState::new(crate::sim::ai::Behaviour::Idle, None, Vec3::ZERO));
        s.stays_disabled = stays;
        s.systems.iter_mut().filter(|x| x.kind == SystemKind::Engines).for_each(|x| x.set_hp(x.max * 0.05));
        for _ in 0..180 {
            w.step();
        }
        w.get(id).unwrap().disabled
    };
    assert!(stopped(true));
    assert!(!stopped(false), "another one is under way after its second");
}

#[test]
fn shield_points_are_paid_for_in_energy() {
    let (mut w, me) = original_world(|r| r.power.shield_energy = 2.0);
    let (rules, class) = (w.rules.clone(), w.get(me).unwrap().class);
    let class = rules.ship(class);
    let s = w.get_mut(me).unwrap();
    // (At setting A the pool itself gets nothing.)
    s.power.beam = 0;
    (s.shield_fore, s.shield_aft, s.energy) = (0.0, 0.0, 0.0);
    recharge(s, class, &rules.power, 1.0);
    let empty = s.shield_fore + s.shield_aft;
    s.energy = 1000.0;
    (s.shield_fore, s.shield_aft) = (0.0, 0.0);
    recharge(s, class, &rules.power, 1.0);
    let gained = s.shield_fore + s.shield_aft;
    assert!(gained > empty, "without energy the shields hardly charge: {empty} against {gained}");
}

#[test]
fn stopped_often_enough_a_craft_runs_or_blows_itself_up() {
    for (destructs, stands) in [(0, false), (0, true), (3, false)] {
        let (mut w, id) = stopped_raider(true);
        let r = std::sync::Arc::make_mut(&mut w.rules);
        r.flight.disabled.as_mut().unwrap().flees_after = 2;
        r.ships.iter_mut().for_each(|c| c.self_destruct_after = destructs);
        let s = w.get_mut(id).unwrap();
        s.stands = stands;
        if let Pilot::Ai(a) = &mut s.pilot {
            a.behaviour = crate::sim::ai::Behaviour::Enemy;
        }
        let recover = |w: &mut World| (0..(3.5 / TICK) as usize).for_each(|_| w.step());
        recover(&mut w);
        let s = w.get(id).unwrap();
        assert_eq!((s.times_disabled, s.fleeing, s.disabled), (1, false, false));
        let stop = |w: &mut World| {
            for x in &mut w.get_mut(id).unwrap().systems {
                if matches!(x.kind, SystemKind::Engines | SystemKind::Manoeuvring) {
                    x.set_hp(0.0);
                }
            }
            w.step();
        };
        stop(&mut w);
        recover(&mut w);
        assert_eq!(w.get(id).map(|s| s.fleeing), Some(!stands));
        stop(&mut w);
        assert_eq!(w.get(id).is_none(), destructs == 3, "the third time");
    }
}
