//! Unit tests of `sim/ai.rs`.

use super::*;
use crate::content::rules::FactionId;
use crate::sim::test_support::world;
use crate::sim::World;
use glam::Quat;

fn spawn_ai(w: &mut World, class: &str, faction: u16, pos: Vec3, b: Behaviour, leader: Option<ShipId>) -> ShipId {
    let c = w.rules.ship_id(class).unwrap();
    w.spawn(
        c,
        FactionId(faction),
        class,
        pos,
        Quat::IDENTITY,
        Pilot::Ai(AiState::new(b, leader, Vec3::new(-60.0, 0.0, 30.0))),
    )
}

/// The test rules plus the original's AI keys (#118): turning rates, a drive, pilot
/// grades (225 / 250 / 100 m, grade 0 does not sprint, everyone from level 3), and an
/// `orig` behaviour with the original's steering, pilot accuracy and fire mode, the
/// 250 m break-off and the pilot's own 5° missile lock.
fn original_ai_world() -> World {
    let rules = crate::sim::test_support::rules_with(
            "flight:
  turning: {ai_rates: {pitch: 2, yaw: 2, roll: 3}}
  drive: {drag: 2}
  pilot_grades:
    lookahead: 250m
    grades: [{lookahead: 225m, sprint: false}, {lookahead: 250m}, {lookahead: 100m}]
    sprint: {beyond: 3km, throttle: 106.25%, from_level: 3}
ships:
  ace: {inherit: raider, ai_speed: 500, pilot_grade: 1, behaviour: orig}
behaviours:
  orig:
    states: {go: {do: attack, range: 2.5km, fire_cone: 2.5, burst: 1s, pause: 0s, missiles: 5s, missile_range: 1.25km, break_off: 250m, lock_cone: 5, missile_chance: 100%}}
    skill: {accuracy: pilot, pilot_clamp: {below_level: 2, own: [50, 100], others: [25, 50], per_level: 10}, steer: original, fire_mode: pilot, reaction: 0.1s}
",
            &Default::default(),
        );
    let shapes = crate::sim::test_support::shapes(&rules);
    World::new(rules, shapes, 7)
}

fn orig_skill(w: &World) -> Skill {
    w.rules.behaviours[w.rules.behaviour_id("orig").unwrap().0 as usize].skill
}

#[test]
fn the_original_steering_closes_a_small_error_within_two_ticks() {
    let mut w = original_ai_world();
    let me = spawn_ai(&mut w, "ace", 1, Vec3::ZERO, Behaviour::Idle, None);
    // A point 1° to the right of the nose.
    let point = Vec3::new(1000.0 * 1f32.to_radians().tan(), 0.0, -1000.0);
    let rules = w.rules.clone();
    for _ in 0..2 {
        let s = w.get(me).unwrap();
        let (pitch, yaw) = steer_original(&w, s, point, false);
        let s = w.get_mut(me).unwrap();
        s.controls = Controls { pitch, yaw, ..Default::default() };
        crate::sim::flight::step(s, rules.ship(s.class), &rules.flight, TICK);
    }
    let (_, yaw) = aim_errors(w.get(me).unwrap(), point);
    assert!(yaw.abs() < 0.01, "D-21: 1° closed within two ticks, {yaw}° left");
    // The engine's smooth law is far softer.
    let mut w = original_ai_world();
    let me = spawn_ai(&mut w, "ace", 1, Vec3::ZERO, Behaviour::Idle, None);
    for _ in 0..2 {
        let (pitch, yaw, _, _) = steer_towards(w.get(me).unwrap(), point);
        let s = w.get_mut(me).unwrap();
        s.controls = Controls { pitch, yaw, ..Default::default() };
        crate::sim::flight::step(s, rules.ship(s.class), &rules.flight, TICK);
    }
    assert!(aim_errors(w.get(me).unwrap(), point).1 > 0.5);
}

#[test]
fn pilot_records_set_accuracy_within_the_easy_level_bands() {
    let mut w = original_ai_world();
    let player =
        w.spawn(w.rules.ship_id("fighter").unwrap(), FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    let foe = spawn_ai(&mut w, "ace", 1, Vec3::new(0.0, 0.0, -2000.0), Behaviour::Enemy, None);
    let wing = spawn_ai(&mut w, "ace", 0, Vec3::new(50.0, 0.0, 0.0), Behaviour::Wingman, Some(player));
    let skill = orig_skill(&w);
    let acc = |w: &World, id: ShipId, pilot: Option<PilotStats>| {
        let s = w.get(id).unwrap();
        let Pilot::Ai(st) = &s.pilot else { unreachable!() };
        pilot_skill(w, s, &AiState { pilot, ..st.clone() }, &skill).accuracy.unwrap()
    };
    let ace = Some(PilotStats { accuracy: 90.0, ..PilotStats::NONE });
    assert_eq!(acc(&w, foe, None), 0.5, "no record: 50 %");
    // Beginner (level 0): own side 50–100, others 25–50.
    assert_eq!((acc(&w, wing, ace), acc(&w, foe, ace)), (0.9, 0.5));
    let mut r = (*w.rules).clone();
    r.difficulty = 1;
    w.rules = std::sync::Arc::new(r);
    assert!((acc(&w, foe, ace) - 0.6).abs() < 1e-6, "others 35–60 on level 1");
    let mut r = (*w.rules).clone();
    r.difficulty = 2;
    w.rules = std::sync::Arc::new(r);
    assert!((acc(&w, foe, ace) - 0.9).abs() < 1e-6, "the record itself from level 2");
}

#[test]
fn grades_set_the_look_ahead_and_the_sprint() {
    let w = original_ai_world();
    let g = w.rules.flight.pilot_grades.as_ref().unwrap();
    assert_eq!(
        (g.of(Some(0), 0), g.of(Some(1), 0), g.of(Some(2), 0), g.of(None, 0)),
        ((225.0, false), (250.0, true), (100.0, true), (250.0, true))
    );
    assert_eq!(g.of(Some(0), 3), (225.0, true), "everyone sprints from level 3");
    // An object 180 m ahead: grade 0 (225 m) slows to ¾ of top speed (beyond half the
    // look-ahead); grade 2 (100 m) does not see it.
    let mut w = original_ai_world();
    let me = spawn_ai(&mut w, "ace", 1, Vec3::ZERO, Behaviour::Idle, None);
    spawn_ai(&mut w, "ace", 2, Vec3::new(0.0, 0.0, -180.0), Behaviour::Idle, None);
    w.get_mut(me).unwrap().velocity = Vec3::new(0.0, 0.0, -100.0);
    let pilot = |w: &mut World, grade: u8| {
        if let Pilot::Ai(st) = &mut w.get_mut(me).unwrap().pilot {
            st.pilot = Some(PilotStats { grade: Some(grade), ..PilotStats::NONE });
        }
    };
    pilot(&mut w, 0);
    let top = top_speed(&w, w.get(me).unwrap());
    assert_eq!(top, w.get(me).unwrap().drive_factor / 2.0);
    let c = avoid(&w, me).expect("seen at 225 m");
    assert!((c.hold_speed.unwrap() - 0.75 * top).abs() < 1e-3);
    pilot(&mut w, 2);
    assert!(avoid(&w, me).is_none(), "100 m does not reach it");
    // Sprint: a grade-1 pilot far from its target asks for 106.25 % of top speed.
    let mut w = original_ai_world();
    let me = spawn_ai(&mut w, "ace", 1, Vec3::ZERO, Behaviour::Enemy, None);
    let t = spawn_ai(&mut w, "fighter", 0, Vec3::new(0.0, 0.0, -5000.0), Behaviour::Idle, None);
    let b = w.rules.behaviour_id("orig").unwrap();
    let def = &w.rules.behaviours[b.0 as usize];
    let (p, skill) = (def.states[0].params, def.skill);
    let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
    let c = attack(&w, me, t, &mut st, &p, &skill);
    let top = top_speed(&w, w.get(me).unwrap());
    assert!((c.hold_speed.unwrap() - 1.0625 * top).abs() < 1e-3);
    st.pilot = Some(PilotStats { grade: Some(0), ..PilotStats::NONE });
    let c = attack(&w, me, t, &mut st, &p, &skill);
    assert!((c.hold_speed.unwrap() - top).abs() < 1e-3, "grade 0 does not sprint on level 0");
}

#[test]
fn the_pilots_own_lock_fires_guided_missiles_in_its_window() {
    let mut w = original_ai_world();
    let me = spawn_ai(&mut w, "ace", 1, Vec3::ZERO, Behaviour::Enemy, None);
    let t = spawn_ai(&mut w, "fighter", 0, Vec3::new(0.0, 0.0, -1000.0), Behaviour::Idle, None);
    let b = w.rules.behaviour_id("orig").unwrap();
    let def = &w.rules.behaviours[b.0 as usize];
    let (p, skill) = (def.states[0].params, def.skill);
    let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
    st.pilot = Some(PilotStats { accuracy: 100.0, intelligence: 100.0, ..PilotStats::NONE });
    // On the nose at 1 km, inside the 1.25 km missile range: fires at once, guided.
    let c = attack(&w, me, t, &mut st, &p, &skill);
    assert!(c.fire_missile && c.guide_missile, "D-22: no full sensor lock needed");
    assert_eq!(c.link, Some(crate::sim::LinkMode::Full), "(100 + 100) / 2: every mount");
    // Not again within the 5 s interval.
    w.time += 1.0;
    assert!(!attack(&w, me, t, &mut st, &p, &skill).fire_missile);
    // After the interval, but past the sensor's lock time since the lock started
    // (1 s in the test sensor's missile): the window has closed.
    w.time += 5.0;
    assert!(!attack(&w, me, t, &mut st, &p, &skill).fire_missile);
    // The aim leaves the 5° cone: the timer is dropped; back on, a new window opens.
    st.seen = None;
    w.get_mut(t).unwrap().position = Vec3::new(1000.0, 0.0, -100.0);
    attack(&w, me, t, &mut st, &p, &skill);
    assert!(st.lock_start.is_none());
    w.get_mut(t).unwrap().position = Vec3::new(0.0, 0.0, -1000.0);
    st.seen = None;
    assert!(attack(&w, me, t, &mut st, &p, &skill).fire_missile);
    // Inside 250 m the pilot breaks off.
    w.get_mut(t).unwrap().position = Vec3::new(0.0, 0.0, -240.0);
    attack(&w, me, t, &mut st, &p, &skill);
    assert!(st.break_timer > 0.0);
}

/// Turrets for #115: a fixed one (85° arc, accuracy band [0, 0] or as given), a
/// gimballed one, and a missile turret with five darts; all fire every 0.5 s with no
/// energy; the beam flies at 1,000 m/s.
fn turret_world(fixed: &str) -> World {
    let rules = crate::sim::test_support::rules_with(
            &format!(
                "beams:
  slow: {{damage: 10, energy_cost: 50, rate_of_fire: 2, speed: 1000, range: 5km}}
objects:
  fixed_gun: {{model: m, faction: red, hit_points: 100, beams: [slow, slow], turret_arc: 85, behaviour: fixed_t}}
  gimbal_gun: {{model: m, faction: red, hit_points: 100, beams: [slow, slow], turret_arc: 180, behaviour: gimbal_t}}
  launcher: {{model: m, faction: red, hit_points: 100, missiles: {{dart: 5}}, turret_arc: 85, behaviour: missile_t}}
  wall: {{model: m, faction: red, hit_points: 1000}}
behaviours:
  fixed_t:
    states: {{guns: {{do: turret, aim: fixed, range: 5km, {fixed}, interval: 0.5s, free_fire: true, line_of_sight: true}}}}
  gimbal_t:
    states: {{guns: {{do: turret, aim: gimballed, range: 5km, interval: 0.5s, free_fire: true}}}}
  missile_t:
    states: {{guns: {{do: turret, aim: fixed, range: 5km, interval: 2s, lock_time: 2s}}}}
  bare_t:
    states: {{guns: {{do: turret, aim: fixed}}}}
"
            ),
            &Default::default(),
        );
    let shapes = crate::sim::test_support::shapes(&rules);
    World::new(rules, shapes, 3)
}

fn turret_params(w: &World, b: &str) -> Params {
    w.rules.behaviours[w.rules.behaviour_id(b).unwrap().0 as usize].states[0].params
}

#[test]
fn fixed_turrets_lead_fully_and_miss_sideways_on_a_failed_roll() {
    // Accuracy 99 % (the original's top) with no miss: the aim is the full lead.
    let mut w = turret_world("accuracy: 100, miss: 0m");
    let gun = spawn_ai(&mut w, "fixed_gun", 1, Vec3::ZERO, Behaviour::Enemy, None);
    let t = spawn_ai(&mut w, "fighter", 0, Vec3::new(0.0, 0.0, -1000.0), Behaviour::Idle, None);
    w.get_mut(t).unwrap().velocity = Vec3::new(100.0, 0.0, 0.0);
    let p = turret_params(&w, "fixed_t");
    let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
    let c = original_turret(&w, gun, t, &mut st, &p);
    let want = (Vec3::new(100.0, 0.0, -1000.0) - Vec3::ZERO).normalize(); // 1 s of flight
    assert!((c.aim.unwrap() - want).length() < 1e-4, "{:?}", c.aim);
    assert!(c.fire_beams && c.free_fire && c.link == Some(crate::sim::LinkMode::Unlinked));
    // Accuracy 0 % (held to 1 %): at 300 m every look misses by at most 20 m along one
    // of the target's axes; at 150 m it never misses.
    let mut w = turret_world("accuracy: [0, 0]");
    let gun = spawn_ai(&mut w, "fixed_gun", 1, Vec3::ZERO, Behaviour::Enemy, None);
    let t = spawn_ai(&mut w, "fighter", 0, Vec3::new(0.0, 0.0, -300.0), Behaviour::Idle, None);
    let p = turret_params(&w, "fixed_t");
    let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
    let mut missed = 0;
    for _ in 0..50 {
        let dir = original_turret(&w, gun, t, &mut st, &p).aim.unwrap();
        let off = (dir * 300.0 / -dir.z) - Vec3::new(0.0, 0.0, -300.0); // where the line crosses the target's plane
        assert!(off.x.abs() <= 20.0 + 1e-3 && off.y.abs() <= 20.0 + 1e-3 && (off.x == 0.0 || off.y.abs() < 1e-3));
        missed += usize::from(off.length() > 1e-3);
    }
    assert!(missed > 40, "a 1 % turret nearly always misses: {missed}");
    w.get_mut(t).unwrap().position = Vec3::new(0.0, 0.0, -150.0);
    let dir = original_turret(&w, gun, t, &mut st, &p).aim.unwrap();
    assert!((dir - Vec3::NEG_Z).length() < 1e-5, "no miss within 200 m");
    // Outside the 85° arc it does not fire.
    w.get_mut(t).unwrap().position = Vec3::new(0.0, 0.0, 300.0);
    assert!(!original_turret(&w, gun, t, &mut st, &p).fire_beams);
}

#[test]
fn turrets_fire_on_their_interval_for_free_and_need_a_clear_line() {
    let mut w = turret_world("accuracy: 100, miss: 0m");
    let gun = spawn_ai(&mut w, "fixed_gun", 1, Vec3::ZERO, Behaviour::Enemy, None);
    spawn_ai(&mut w, "fighter", 0, Vec3::new(0.0, 0.0, -2000.0), Behaviour::Idle, None);
    w.get_mut(gun).unwrap().energy = 0.0;
    let mut shots = 0;
    for _ in 0..(3 * 60) {
        w.step();
        shots += w.events.iter().filter(|e| matches!(e, SimEvent::BeamFired { ship, .. } if *ship == gun)).count();
    }
    assert_eq!(shots, 6, "one shot every 0.5 s for 3 s, with no energy at all");
    // A ship of its own side in the way: no shot.
    let mut w = turret_world("accuracy: 100, miss: 0m");
    let gun = spawn_ai(&mut w, "fixed_gun", 1, Vec3::ZERO, Behaviour::Enemy, None);
    let t = spawn_ai(&mut w, "fighter", 0, Vec3::new(0.0, 0.0, -2000.0), Behaviour::Idle, None);
    spawn_ai(&mut w, "wall", 1, Vec3::new(0.0, 0.0, -1000.0), Behaviour::Idle, None);
    let p = turret_params(&w, "fixed_t");
    let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
    assert!(!original_turret(&w, gun, t, &mut st, &p).fire_beams, "blocked by its own side");
}

#[test]
fn turret_defaults_and_pilot_accuracy_bands() {
    // The original's constructor defaults: 500 ms, 2,500 m.
    let w = turret_world("accuracy: 100");
    let p = turret_params(&w, "gimbal_t");
    assert_eq!((p.turret.interval, p.range), (0.5, 5000.0), "given values win");
    let w = turret_world("accuracy: pilot, accuracy_unpiloted: [50, 75], accuracy_minus: [5, 15]");
    let mut p = turret_params(&w, "fixed_t");
    p.turret.interval = 0.0;
    let bare = turret_params(&w, "bare_t");
    assert_eq!((bare.turret.interval, bare.range), (0.5, 2500.0));
    // No record: rand[50, 75) − rand[5, 15) lies in 35 … 70 %.
    let mut w = w;
    let gun = spawn_ai(&mut w, "fixed_gun", 1, Vec3::ZERO, Behaviour::Enemy, None);
    let t = spawn_ai(&mut w, "fighter", 0, Vec3::new(0.0, 0.0, -1000.0), Behaviour::Idle, None);
    for k in 0..20u64 {
        let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
        st.rng ^= k.wrapping_mul(0x9E37_79B9);
        original_turret(&w, gun, t, &mut st, &p);
        let a = st.turret_accuracy.unwrap();
        assert!((0.35..=0.70).contains(&a), "{a}");
    }
    // With a record of 80: 65 … 75 %.
    let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
    st.pilot = Some(PilotStats { accuracy: 80.0, ..PilotStats::NONE });
    original_turret(&w, gun, t, &mut st, &p);
    assert!((0.65..=0.75).contains(&st.turret_accuracy.unwrap()));
}

#[test]
fn gimballed_turrets_lead_at_two_thousand_with_no_error_in_front_only() {
    let mut w = turret_world("accuracy: 100");
    let gun = spawn_ai(&mut w, "gimbal_gun", 1, Vec3::ZERO, Behaviour::Enemy, None);
    let t = spawn_ai(&mut w, "fighter", 0, Vec3::new(0.0, 0.0, -2000.0), Behaviour::Idle, None);
    w.get_mut(t).unwrap().velocity = Vec3::new(100.0, 0.0, 0.0);
    let p = turret_params(&w, "gimbal_t");
    let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
    // 2,000 m at 2,000 m/s: one second of lead, though the beam flies at 1,000.
    let c = original_turret(&w, gun, t, &mut st, &p);
    assert!((c.aim.unwrap() - Vec3::new(100.0, 0.0, -2000.0).normalize()).length() < 1e-5 && c.fire_beams);
    w.get_mut(t).unwrap().position = Vec3::new(0.0, 0.0, 2000.0);
    assert!(!original_turret(&w, gun, t, &mut st, &p).fire_beams, "behind the mount");
}

#[test]
fn missile_turrets_launch_after_the_lock_time_then_every_interval() {
    let mut w = turret_world("accuracy: 100");
    let gun = spawn_ai(&mut w, "launcher", 1, Vec3::ZERO, Behaviour::Enemy, None);
    // A sturdy target (5,000 hull) that the five darts cannot destroy.
    spawn_ai(&mut w, "base", 0, Vec3::new(0.0, 0.0, -3000.0), Behaviour::Idle, None);
    let mut launches = Vec::new();
    for k in 0..(12 * 60) {
        w.step();
        if w.events.iter().any(|e| matches!(e, SimEvent::MissileLaunched { ship, .. } if *ship == gun)) {
            launches.push(k as f32 / 60.0);
        }
    }
    assert_eq!(launches.len(), 5, "until the rounds are spent: {launches:?}");
    assert!(launches[0] >= 2.0 - 0.05 && launches[0] < 2.2, "after the 2 s lock: {launches:?}");
    assert!(launches.windows(2).all(|p| p[1] - p[0] >= 2.0 - 0.02), "{launches:?}");
    // Outside its arc it never launches.
    let mut w = turret_world("accuracy: 100");
    let gun = spawn_ai(&mut w, "launcher", 1, Vec3::ZERO, Behaviour::Enemy, None);
    spawn_ai(&mut w, "fighter", 0, Vec3::new(0.0, 0.0, 3000.0), Behaviour::Idle, None);
    for _ in 0..(5 * 60) {
        w.step();
        assert!(!w.events.iter().any(|e| matches!(e, SimEvent::MissileLaunched { ship, .. } if *ship == gun)));
    }
}

#[test]
fn a_hit_ship_throws_itself_aside_and_keeps_its_aim() {
    let rules = crate::sim::test_support::rules_with(
        "ships: {dodger: {inherit: raider, behaviour: slippery}}
behaviours: {slippery: {states: {go: {do: idle}}, dodge: {chance: 100%, every: 1s, push: [300, 300], fade: 1.5}}}
",
        &Default::default(),
    );
    let shapes = crate::sim::test_support::shapes(&rules);
    let mut w = World::new(rules, shapes, 5);
    let me = spawn_ai(&mut w, "dodger", 1, Vec3::ZERO, Behaviour::Enemy, None);
    w.step();
    assert_eq!(w.get(me).unwrap().dodge_push, Vec3::ZERO, "not hit");
    w.get_mut(me).unwrap().since_hit = TICK;
    dodge(&mut w);
    let push = w.get(me).unwrap().dodge_push;
    assert!((push.length() - 300.0).abs() < 0.1 && push.z.abs() < 0.1, "across the nose: {push:?}");
    // Another hit at once does not start a second one.
    w.get_mut(me).unwrap().since_dodge = 0.5;
    dodge(&mut w);
    assert_eq!(w.get(me).unwrap().dodge_push, push);
    let facing = w.get(me).unwrap().forward();
    for _ in 0..30 {
        w.step();
    }
    let s = w.get(me).unwrap();
    assert!(s.position.dot(push) > 0.0, "it moved aside");
    assert!((s.forward() - facing).length() < 1e-3, "and still points the same way");
    assert!(s.dodge_push.length() < 200.0, "the push fades");
}

#[test]
fn disarmed_pilots_and_a_nova_send_ships_home() {
    // A rule that always succeeds (clamp [100, 100]), so the timing alone decides.
    let rules = crate::sim::test_support::rules_with(
        "beams:
  hard: {damage: 10, energy_cost: 1, rate_of_fire: 2, speed: 2000, range: 2km, hit_points: 20}
ships:
  gunboat: {inherit: raider, beams: [hard, hard], behaviour: skittish}
behaviours:
  skittish:
    states: {go: {do: attack}, flee: {do: retreat, jump: true}}
    retreat_when_disarmed: {to: flee, every: 5s, settle: 5s, rows: [{ranks: [0, 9], add: 100}], clamp: [100, 100]}
    retreat_on_nova: {to: flee, rows: [{ranks: [0, 9], add: 100}], clamp: [100, 100]}
",
        &Default::default(),
    );
    let shapes = crate::sim::test_support::shapes(&rules);
    let mut w = World::new(rules, shapes, 5);
    let me = spawn_ai(&mut w, "gunboat", 1, Vec3::ZERO, Behaviour::Enemy, None);
    spawn_ai(&mut w, "fighter", 0, Vec3::new(0.0, 0.0, -1500.0), Behaviour::Idle, None);
    if let Pilot::Ai(st) = &mut w.get_mut(me).unwrap().pilot {
        st.pilot = Some(PilotStats { rank: Some(0), ..PilotStats::NONE });
    }
    let state = |w: &World| match &w.get(me).unwrap().pilot {
        Pilot::Ai(st) => st.state,
        _ => unreachable!(),
    };
    // One mount still there: it never rolls.
    w.get_mut(me).unwrap().beam_hp[0] = 0.0;
    for _ in 0..(8 * 60) {
        think(&mut w);
        w.time += TICK as f64;
    }
    assert_eq!(state(&w), 0, "one mount left");
    // Both gone: it rolls (5 s after its last change of state) and runs.
    w.get_mut(me).unwrap().beam_hp[1] = 0.0;
    think(&mut w);
    assert_eq!(state(&w), 1, "disarmed: flee");
    // A fresh ship, armed: a Nova bomb going off sends it home, once.
    let other = spawn_ai(&mut w, "gunboat", 1, Vec3::new(100.0, 0.0, 0.0), Behaviour::Enemy, None);
    think(&mut w);
    let st_of = |w: &World| match &w.get(other).unwrap().pilot {
        Pilot::Ai(st) => (st.state, st.nova_rolled),
        _ => unreachable!(),
    };
    assert_eq!(st_of(&w), (0, false));
    w.nova_at = Some(w.time);
    think(&mut w);
    assert_eq!(st_of(&w), (1, true));
}

#[test]
fn the_original_break_off_ends_with_its_manoeuvre_by_range_or_chance() {
    let mut w = original_ai_world();
    let me = spawn_ai(&mut w, "ace", 1, Vec3::ZERO, Behaviour::Enemy, None);
    let t = spawn_ai(&mut w, "fighter", 0, Vec3::new(0.0, 0.0, -1500.0), Behaviour::Idle, None);
    let b = w.rules.behaviour_id("orig").unwrap();
    let mut p = w.rules.behaviours[b.0 as usize].states[0].params;
    let skill = w.rules.behaviours[b.0 as usize].skill;
    (p.reengage_beyond, p.reengage_chance, p.break_manoeuvre, p.break_time) = (1200.0, 0.25, 1.0, 5.0);
    p.break_call = Some(crate::content::behaviour::RadioCall {
        chance: 1.0,
        from_level: 0,
        line: Some(crate::content::behaviour::ShortName::new("radio_7")),
        text: None,
    });
    // In a break-off at 1,500 m: when the 1 s manoeuvre ends, it comes round at once.
    let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
    (st.break_timer, st.break_started) = (1.0, w.time);
    for _ in 0..70 {
        attack(&w, me, t, &mut st, &p, &skill);
        w.time += TICK as f64;
    }
    assert_eq!(st.break_timer, 0.0, "the target is beyond 1,200 m");
    // At 800 m it flies another manoeuvre until 5 s have passed, then rolls 25 % each.
    w.get_mut(t).unwrap().position = Vec3::new(0.0, 0.0, -800.0);
    let start = w.time;
    (st.break_timer, st.break_started) = (1.0, start);
    let mut ended = None;
    for k in 0..(60 * 60) {
        attack(&w, me, t, &mut st, &p, &skill);
        w.time += TICK as f64;
        if st.break_timer == 0.0 {
            ended = Some(k as f32 * TICK);
            break;
        }
    }
    let ended = ended.expect("a 25 % roll succeeds within a minute");
    assert!(ended > 5.0, "not before break_time: {ended}");
    // Breaking off at another ship (not the player) sends the call.
    w.get_mut(t).unwrap().position = Vec3::new(0.0, 0.0, -100.0);
    attack(&w, me, t, &mut st, &p, &skill);
    assert!(st.call.is_some() && st.break_timer > 0.0);
}

#[test]
fn steering_turns_towards_points() {
    let mut w = world();
    let me = spawn_ai(&mut w, "fighter", 0, Vec3::ZERO, Behaviour::Idle, None);
    let s = w.get(me).unwrap();
    let (_, yaw, roll, ahead) = steer_towards(s, Vec3::new(100.0, 0.0, -100.0));
    assert!(yaw > 0.0 && roll > 0.0 && ahead > 0.0);
    let (pitch, ..) = steer_towards(s, Vec3::new(0.0, 100.0, -100.0));
    assert!(pitch > 0.0);
    let (pitch, yaw, _, ahead) = steer_towards(s, Vec3::new(0.0, 0.0, 100.0));
    assert!(ahead < 0.0 && (pitch == 1.0 || yaw.abs() == 1.0), "hard turn when behind");
    let (_, yaw, _, _) = steer_towards(s, Vec3::new(50.0, 0.0, 100.0));
    assert_eq!(yaw, 1.0);
}

#[test]
fn the_accuracy_model_errs_in_lead_time_and_pursues_at_long_range() {
    let mut w = world();
    let f = w.rules.ship_id("fighter").unwrap();
    let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    let foe = w.spawn(f, FactionId(1), "foe", Vec3::new(0.0, 0.0, -1000.0), Quat::IDENTITY, Pilot::External);
    w.get_mut(foe).unwrap().velocity = Vec3::X * 100.0;
    let mut st = AiState::new(Behaviour::Wingman, None, Vec3::ZERO);
    let perfect = Skill { accuracy: Some(1.0), lead_range: 1750.0, ..Skill::default() };
    let ship = w.get(me).unwrap().clone();
    // Perfect accuracy: the full lead, 100 m/s × (1000 m / 2000 m/s) = 50 m.
    let p = aim_point(&w, &ship, foe, &mut st, &perfect, 2000.0);
    assert!((p - Vec3::new(50.0, 0.0, -1000.0)).length() < 1e-3, "{p:?}");
    // At 50 % the lead is half or one and a half times right, never in between.
    let half = Skill { accuracy: Some(0.5), ..perfect };
    for _ in 0..20 {
        st.reaction_clock = 0.0;
        let p = aim_point(&w, &ship, foe, &mut st, &half, 2000.0);
        assert!((p.x - 25.0).abs() < 1e-3 || (p.x - 75.0).abs() < 1e-3, "{p:?}");
    }
    // Beyond lead_range: straight at the target.
    w.get_mut(foe).unwrap().position = Vec3::new(0.0, 0.0, -2000.0);
    st.reaction_clock = 0.0;
    let p = aim_point(&w, &ship, foe, &mut st, &perfect, 2000.0);
    assert_eq!(p, Vec3::new(0.0, 0.0, -2000.0));
}

#[test]
fn lead_point_anticipates_motion() {
    let p = lead_point(Vec3::ZERO, Vec3::new(0.0, 0.0, -1000.0), Vec3::X * 100.0, 1000.0);
    assert_eq!(p, Vec3::new(100.0, 0.0, -1000.0));
}

#[test]
fn wingman_closes_on_its_slot() {
    let mut w = world();
    let leader =
        w.spawn(w.rules.ship_id("fighter").unwrap(), FactionId(0), "lead", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    let wing = spawn_ai(&mut w, "fighter", 0, Vec3::new(-1000.0, 0.0, 800.0), Behaviour::Wingman, Some(leader));
    let start = w.get(wing).unwrap().position.distance(Vec3::new(-60.0, 0.0, 30.0));
    for _ in 0..(20.0 / super::super::TICK) as usize {
        w.step();
    }
    let end = w.get(wing).unwrap().position.distance(Vec3::new(-60.0, 0.0, 30.0));
    assert!(end < start * 0.3, "from {start} to {end}");
}

#[test]
fn formation_slots_keep_a_gap_from_the_leader() {
    let mut w = world();
    let f = w.rules.ship_id("fighter").unwrap();
    let lead = w.spawn(f, FactionId(0), "lead", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    let wing = w.spawn(f, FactionId(0), "wing", Vec3::X * 100.0, Quat::IDENTITY, Pilot::External);
    let (l, m) = (w.get(lead).unwrap(), w.get(wing).unwrap());
    // Test shapes are 5 m spheres: gap 3 × (5 + 5) = 30 m.
    let tight = formation_slot(&w, m, l, Vec3::new(5.0, 0.0, 0.0));
    assert!((tight.length() - 30.0).abs() < 1e-3, "pushed out to the gap: {tight:?}");
    assert!(tight.x > 0.0, "along its own direction");
    let roomy = formation_slot(&w, m, l, Vec3::new(-60.0, 0.0, 30.0));
    assert_eq!(roomy, Vec3::new(-60.0, 0.0, 30.0), "a wide slot is kept");
    assert!(formation_slot(&w, m, l, Vec3::ZERO).length() >= 30.0);
}

#[test]
fn escorts_hold_formation_until_a_hostile_comes_close() {
    let mut w = world();
    let tug = spawn_ai(&mut w, "raider", 1, Vec3::ZERO, Behaviour::Idle, None);
    w.get_mut(tug).unwrap().velocity = Vec3::NEG_Z * 100.0;
    let me = spawn_ai(&mut w, "raider", 1, Vec3::new(-60.0, 0.0, 300.0), Behaviour::Enemy, Some(tug));
    let p = Params { range: 1500.0, ..Default::default() };
    let mut st = AiState::new(Behaviour::Enemy, Some(tug), Vec3::new(-60.0, 0.0, 60.0));
    let (_, target) = escort(&w, me, &mut st, &p, &Skill::default());
    assert_eq!(target, None, "no threat: formation");
    // A hostile 1 km from the tug: break off and attack it.
    let foe = w.spawn(
        w.rules.ship_id("fighter").unwrap(),
        FactionId(0),
        "foe",
        Vec3::new(0.0, 0.0, -1000.0),
        Quat::IDENTITY,
        Pilot::External,
    );
    let (_, target) = escort(&w, me, &mut st, &p, &Skill::default());
    assert_eq!(target, Some(foe));
    // Far away again: back to the tug.
    w.get_mut(foe).unwrap().position = Vec3::new(0.0, 0.0, -9000.0);
    assert_eq!(escort(&w, me, &mut st, &p, &Skill::default()).1, None);
}

#[test]
fn collision_avoidance_predicts_the_closest_approach() {
    let mut w = world();
    let f = w.rules.ship_id("fighter").unwrap();
    let me = spawn_ai(&mut w, "raider", 1, Vec3::ZERO, Behaviour::Enemy, None);
    w.get_mut(me).unwrap().velocity = Vec3::NEG_Z * 200.0;
    // Head-on, 400 m apart, closing at 400 m/s: one second to impact.
    let other = w.spawn(f, FactionId(0), "o", Vec3::new(0.0, 0.0, -400.0), Quat::IDENTITY, Pilot::External);
    w.get_mut(other).unwrap().velocity = Vec3::Z * 200.0;
    let c = avoid_collision(&w, me).expect("on a collision course");
    assert!(c.pitch.abs() + c.yaw.abs() > 0.3, "breaking away");
    assert_eq!(c.hold_speed, Some(0.0), "and slowing: the danger is ahead");
    // The same craft passing 300 m to the side: no danger.
    w.get_mut(other).unwrap().position.x = 300.0;
    assert!(avoid_collision(&w, me).is_none());
    // Far beyond the horizon: no danger yet.
    w.get_mut(other).unwrap().position = Vec3::new(0.0, 0.0, -5000.0);
    assert!(avoid_collision(&w, me).is_none());
}

#[test]
fn a_wingman_steers_clear_of_the_leader() {
    let mut w = world();
    let f = w.rules.ship_id("fighter").unwrap();
    let lead = w.spawn(f, FactionId(0), "lead", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    w.get_mut(lead).unwrap().velocity = Vec3::NEG_Z * 100.0;
    // Right behind the leader, its slot ahead of the leader: the direct path to it
    // goes straight through the leader, and the wingman is closing fast.
    let ai = AiState::new(Behaviour::Wingman, Some(lead), Vec3::new(0.0, 0.0, -10.0));
    let wing = w.spawn(f, FactionId(0), "wing", Vec3::new(0.0, 0.0, 45.0), Quat::IDENTITY, Pilot::Ai(ai));
    w.get_mut(wing).unwrap().velocity = Vec3::NEG_Z * 220.0;
    let mut closest = f32::MAX;
    let mut impacts = 0;
    for _ in 0..(5.0 / super::super::TICK) as usize {
        w.step();
        let (a, b) = (w.get(lead).unwrap().position, w.get(wing).unwrap().position);
        closest = closest.min(a.distance(b));
        impacts += w.events.iter().filter(|e| matches!(e, crate::sim::SimEvent::Collision { .. })).count();
    }
    assert_eq!(impacts, 0, "no collision (closest {closest:.1} m)");
    assert!(closest > 6.0, "kept clear: {closest:.1} m");
}

#[test]
fn enemy_hunts_and_damages_a_hostile() {
    let mut w = world();
    let victim =
        w.spawn(w.rules.ship_id("fighter").unwrap(), FactionId(0), "v", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    let hunter = spawn_ai(&mut w, "raider", 1, Vec3::new(300.0, 100.0, 1500.0), Behaviour::Enemy, None);
    for _ in 0..(30.0 / super::super::TICK) as usize {
        w.step();
        if w.get(victim).is_none() {
            break;
        }
    }
    if w.get(victim).is_some() {
        assert_eq!(w.get(hunter).unwrap().target, Some(victim), "the hunter locked onto the hostile");
    }
    let v = w.ships[victim.index as usize].clone();
    assert!(!v.alive || v.shield_fore + v.shield_aft + v.armor + v.hull < 40.0 + 40.0 + 50.0 + 100.0, "took damage");
}

#[test]
fn orders_switch_wingmen_to_attack() {
    let mut w = world();
    let lead =
        w.spawn(w.rules.ship_id("fighter").unwrap(), FactionId(0), "lead", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    let wing = spawn_ai(&mut w, "fighter", 0, Vec3::new(-60.0, 0.0, 30.0), Behaviour::Wingman, Some(lead));
    let foe = spawn_ai(&mut w, "raider", 1, Vec3::new(0.0, 0.0, -2000.0), Behaviour::Idle, None);
    assert_eq!(order_wingmen(&mut w, lead, WingOrder::FireAtWill, None), 1);
    w.step();
    assert_eq!(w.get(wing).unwrap().target, Some(foe));
    order_wingmen(&mut w, lead, WingOrder::Formation, None);
    w.step();
    assert_eq!(w.get(wing).unwrap().target, None);
    w.get_mut(lead).unwrap().target = Some(foe);
    order_wingmen(&mut w, lead, WingOrder::AttackMyTarget, None);
    w.step();
    assert_eq!(w.get(wing).unwrap().target, Some(foe));
    // Leader dies: the wingman engages on its own.
    w.get_mut(lead).unwrap().alive = false;
    w.step();
    assert_eq!(w.get(wing).unwrap().target, Some(foe));
}

#[test]
fn the_formation_order_cycles_the_campaigns_formations() {
    use crate::content::formation::{FormationDef, Shape};
    let mut w = world();
    let lead =
        w.spawn(w.rules.ship_id("fighter").unwrap(), FactionId(0), "lead", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    assert_eq!(next_formation(&mut w, lead), None, "no formations defined");
    // `make_mut` clones the shared ruleset (copy-on-write) so this test can change it.
    std::sync::Arc::make_mut(&mut w.rules).formations = vec![
        FormationDef { id: "vee".into(), shape: Shape::Vee, spacing: 50.0 },
        FormationDef { id: "line_abreast".into(), shape: Shape::LineAbreast, spacing: 50.0 },
    ];
    assert_eq!(next_formation(&mut w, lead), None, "no wingmen");
    let a = spawn_ai(&mut w, "fighter", 0, Vec3::new(-60.0, 0.0, 30.0), Behaviour::Wingman, Some(lead));
    let b = spawn_ai(&mut w, "fighter", 0, Vec3::new(60.0, 0.0, 30.0), Behaviour::Wingman, Some(lead));
    let offset = |w: &World, id| match &w.get(id).unwrap().pilot {
        Pilot::Ai(s) => s.offset,
        _ => unreachable!(),
    };
    assert_eq!(next_formation(&mut w, lead).as_deref(), Some("vee"));
    assert_eq!(offset(&w, b), Vec3::new(50.0, 0.0, 50.0));
    assert_eq!(next_formation(&mut w, lead).as_deref(), Some("line_abreast"));
    assert_eq!(offset(&w, a), Vec3::new(-50.0, 0.0, 0.0));
    assert_eq!(next_formation(&mut w, lead).as_deref(), Some("vee"), "wraps around");
}

#[test]
fn evasive_ends_and_retreat_jumps_out() {
    let mut w = world();
    let lead =
        w.spawn(w.rules.ship_id("fighter").unwrap(), FactionId(0), "lead", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    let wing = spawn_ai(&mut w, "fighter", 0, Vec3::new(-60.0, 0.0, 30.0), Behaviour::Wingman, Some(lead));
    std::sync::Arc::make_mut(&mut w.rules).flight.wing_order = crate::content::rules::WingStart::Formation;
    order_wingmen(&mut w, lead, WingOrder::Evasive, None);
    for _ in 0..((w.rules.flight.ai.evasive_time + 1.0) / super::super::TICK) as usize {
        w.step();
    }
    match &w.get(wing).unwrap().pilot {
        Pilot::Ai(s) => assert_eq!(s.order, WingOrder::Formation, "back in formation"),
        _ => unreachable!(),
    }
    let status = wing_status(&w, lead, None);
    assert_eq!(status.len(), 1);
    assert_eq!(status, vec!["FIGHTER: HULL 100% SHIELDS 100% IN FORMATION"]);
    order_wingmen(&mut w, lead, WingOrder::Retreat, None);
    let mut gone = false;
    for _ in 0..(15.0 / super::super::TICK) as usize {
        w.step();
        gone |= w.ships[wing.index as usize].departed;
    }
    assert!(gone, "the wingman jumped out");
    assert!(wing_status(&w, lead, None).is_empty());
}

/// Hits on a target crossing in front of a shooter flying behaviour `b`.
fn hits_in_20s(b: &str) -> usize {
    let mut w = world();
    let target = w.spawn(
        w.rules.ship_id("raider").unwrap(),
        FactionId(1),
        "t",
        Vec3::new(0.0, 0.0, -600.0),
        Quat::IDENTITY,
        Pilot::External,
    );
    {
        let t = w.get_mut(target).unwrap();
        t.hull = 1e9;
        t.velocity = Vec3::X * 60.0;
    }
    let shooter = spawn_ai(&mut w, "fighter", 0, Vec3::ZERO, Behaviour::Enemy, None);
    let def = w.rules.behaviour_id(b);
    if let Pilot::Ai(st) = &mut w.get_mut(shooter).unwrap().pilot {
        st.def = def;
    }
    let mut hits = 0;
    for _ in 0..(20.0 / TICK) as usize {
        w.step();
        // Keep the target cruising and its shields down so every hit counts the same.
        let t = w.get_mut(target).unwrap();
        t.shield_fore = 0.0;
        t.shield_aft = 0.0;
        hits +=
            w.events.iter().filter(|e| matches!(e, crate::sim::SimEvent::Hit { ship, .. } if *ship == target)).count();
    }
    hits
}

#[test]
fn aim_skill_decides_accuracy() {
    let (sharp, wild) = (hits_in_20s("sharp"), hits_in_20s("wild"));
    assert!(sharp >= 5, "a perfect pilot hits: {sharp} (wild {wild})");
    assert!(sharp as f32 > wild as f32 * 1.5, "skill matters: sharp {sharp}, wild {wild}");
}

#[test]
fn a_scripted_state_runs_its_script_every_interval() {
    use crate::script::stmt::Library;
    use crate::sim::test_support::{rules_with, shapes};
    let mut lib = Library::default();
    lib.add(
        "scripts/ace.ois",
        "test/scripts/ace.ois",
        "def duel() {\n  set_var(runs, var(runs) + 1)\n  if var(runs) == 1 { message(\"Engaging\") }\n  \
             if var(runs) >= 3 { goto(rage) }\n}\n",
    )
    .unwrap();
    let rules = rules_with(
        "behaviours:\n  ace:\n    vars: [runs]\n    states:\n      \
             duel: {do: script, call: 'scripts/ace.ois:duel', every: 0.5s, fly: evade}\n      rage: {do: attack}\n",
        &lib,
    );
    let make = || {
        let s = shapes(&rules);
        let mut w = World::new(rules.clone(), s, 42);
        let me = spawn_ai(&mut w, "raider", 1, Vec3::ZERO, Behaviour::Enemy, None);
        spawn_ai(&mut w, "fighter", 0, Vec3::new(0.0, 0.0, -2000.0), Behaviour::Idle, None);
        if let Pilot::Ai(st) = &mut w.get_mut(me).unwrap().pilot {
            st.def = rules.behaviour_id("ace");
        }
        (w, me)
    };
    let ai = |w: &World, me: ShipId| match &w.get(me).unwrap().pilot {
        Pilot::Ai(st) => (st.state, st.vars[0]),
        _ => unreachable!(),
    };
    let (mut w, me) = make();
    w.step();
    assert_eq!(ai(&w, me), (0, 1.0), "the script runs on the state's first tick");
    assert!(w
        .events
        .iter()
        .any(|e| matches!(e, SimEvent::Radio { ship, text, .. } if *ship == me && text == "Engaging")));
    w.step();
    assert_eq!(ai(&w, me), (0, 1.0), "and then only every 0.5 s");
    for _ in 0..(1.1 / TICK) as usize {
        w.step();
    }
    assert_eq!(ai(&w, me), (1, 3.0), "the third run switches to rage");
    // Same seed, same steps: the same result (the sim stays deterministic).
    let (mut w2, me2) = make();
    for _ in 0..(1.1 / TICK) as usize + 2 {
        w2.step();
    }
    assert_eq!(ai(&w2, me2), ai(&w, me));
    assert_eq!(w2.get(me2).unwrap().position, w.get(me).unwrap().position);
}

#[test]
fn a_runaway_script_is_stopped_and_reported_once() {
    use crate::script::stmt::Library;
    use crate::sim::test_support::{rules_with, shapes};
    let mut lib = Library::default();
    lib.add("scripts/loop.ois", "t", "def spin() {\n let n = 0\n repeat 1000 { repeat 1000 { n = n + 1 } }\n}\n")
        .unwrap();
    let rules = rules_with(
        "behaviours:\n  spinner:\n    states:\n      s: {do: script, call: 'scripts/loop.ois:spin', every: 1s}\n",
        &lib,
    );
    let s = shapes(&rules);
    let mut w = World::new(rules.clone(), s, 42);
    let me = spawn_ai(&mut w, "raider", 1, Vec3::ZERO, Behaviour::Enemy, None);
    if let Pilot::Ai(st) = &mut w.get_mut(me).unwrap().pilot {
        st.def = rules.behaviour_id("spinner");
    }
    let mut reports = 0;
    for _ in 0..(2.5 / TICK) as usize {
        w.step();
        reports += w.events.iter().filter(|e| matches!(e, SimEvent::ScriptStopped { .. })).count();
    }
    assert_eq!(reports, 1, "three runs, all stopped, reported once");
}

#[test]
fn transitions_switch_states_on_conditions() {
    let mut w = world();
    let me = spawn_ai(&mut w, "raider", 1, Vec3::ZERO, Behaviour::Enemy, None);
    let def = w.rules.behaviour_id("jumpy");
    if let Pilot::Ai(st) = &mut w.get_mut(me).unwrap().pilot {
        st.def = def;
    }
    let state = |w: &World| match &w.get(me).unwrap().pilot {
        Pilot::Ai(st) => st.state,
        _ => unreachable!(),
    };
    w.step();
    assert_eq!(state(&w), 0, "starts in engage");
    w.get_mut(me).unwrap().since_hit = 0.0;
    for _ in 0..20 {
        w.step();
    }
    assert_eq!(state(&w), 1, "hit: dodge");
    for _ in 0..(3.0 / TICK) as usize {
        w.step();
    }
    assert_eq!(state(&w), 0, "after 2 s back to engage");
}

#[test]
fn turrets_fire_off_the_nose() {
    let mut w = world();
    let gun = w.rules.ship_id("gun").unwrap();
    let g = w.spawn(
        gun,
        FactionId(1),
        "gun",
        Vec3::ZERO,
        Quat::IDENTITY,
        Pilot::Ai(AiState::new(Behaviour::Enemy, None, Vec3::ZERO)),
    );
    // The target is to the side, 90 degrees off the gun's nose.
    let t = w.spawn(
        w.rules.ship_id("fighter").unwrap(),
        FactionId(0),
        "t",
        Vec3::new(1000.0, 0.0, 0.0),
        Quat::IDENTITY,
        Pilot::External,
    );
    w.get_mut(t).unwrap().hull = 1e9;
    let mut hit = false;
    for _ in 0..120 {
        w.step();
        hit |= w.events.iter().any(|e| matches!(e, crate::sim::SimEvent::Hit { ship, .. } if *ship == t));
    }
    assert_eq!(w.get(g).unwrap().target, Some(t));
    assert!(hit, "the turret hit a target beside it");
}

#[test]
fn tugs_tow_disabled_enemies_away() {
    let mut w = world();
    let tug = spawn_ai(&mut w, "tug", 1, Vec3::new(0.0, 0.0, -1500.0), Behaviour::Enemy, None);
    let prize =
        w.spawn(w.rules.ship_id("fighter").unwrap(), FactionId(0), "p", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    {
        let p = w.get_mut(prize).unwrap();
        for s in &mut p.systems {
            if matches!(s.kind, SystemKind::Engines | SystemKind::Manoeuvring) {
                s.set_hp(0.0);
                s.destroyed = true;
            }
        }
    }
    let tug_ship = w.get_mut(tug).unwrap();
    tug_ship.power.beam = 1;
    tug_ship.power.shield = 1;
    let mut captured = false;
    // (It hauls the prize `escape` (2.5 km) clear at 20 % speed before jumping.)
    for _ in 0..(240.0 / TICK) as usize {
        w.step();
        captured |=
            w.events.iter().any(|e| matches!(e, crate::sim::SimEvent::Captured { prize: p, .. } if *p == prize));
        if captured {
            break;
        }
    }
    assert!(captured, "the tug tractored the disabled fighter and jumped out with it");
}

#[test]
fn mines_go_off_when_an_enemy_comes_near() {
    let mut w = world();
    let mine = w.spawn(
        w.rules.ship_id("mine").unwrap(),
        FactionId(1),
        "m",
        Vec3::ZERO,
        Quat::IDENTITY,
        Pilot::Ai(AiState::new(Behaviour::Enemy, None, Vec3::ZERO)),
    );
    let victim = w.spawn(
        w.rules.ship_id("fighter").unwrap(),
        FactionId(0),
        "v",
        Vec3::new(0.0, 0.0, -400.0),
        Quat::IDENTITY,
        Pilot::External,
    );
    for _ in 0..30 {
        w.step();
    }
    assert!(w.get(mine).is_some(), "400 m away: the mine waits");
    w.get_mut(victim).unwrap().position = Vec3::new(0.0, 0.0, -60.0);
    let shields = w.get(victim).unwrap().shield_fore + w.get(victim).unwrap().shield_aft;
    w.step();
    w.step();
    assert!(w.get(mine).is_none(), "the mine blew up");
    let v = w.get(victim).unwrap();
    assert!(v.shield_fore + v.shield_aft < shields, "and the blast hurt the fighter");
}

#[test]
fn disabled_ships_drift() {
    let mut w = world();
    let me = spawn_ai(&mut w, "raider", 1, Vec3::ZERO, Behaviour::Target, None);
    w.get_mut(me).unwrap().disabled = true;
    w.step();
    assert_eq!(w.get(me).unwrap().controls.hold_speed, None);
}

#[test]
fn target_drones_circle_and_idle_ships_sit() {
    let mut w = world();
    let t = spawn_ai(&mut w, "raider", 1, Vec3::ZERO, Behaviour::Target, None);
    let i = spawn_ai(&mut w, "raider", 1, Vec3::new(500.0, 0.0, 0.0), Behaviour::Idle, None);
    for _ in 0..120 {
        w.step();
    }
    assert!(w.get(t).unwrap().position.length() > 50.0);
    assert!(w.get(t).unwrap().forward().x.abs() > 0.01, "turning");
    assert_eq!(w.get(i).unwrap().position, Vec3::new(500.0, 0.0, 0.0));
}

#[test]
fn alien_grades_rise_with_the_campaign_month() {
    let mut w = world();
    let mut r = (*w.rules).clone();
    let raider = r.ship_id("raider").unwrap();
    r.ships[raider.0 as usize].grade_rise =
        Some(crate::content::rules::GradeRise { from_month: 2, chance: 0.5, per_month: 0.25, grade: 2 });
    w.rules = std::sync::Arc::new(r);
    let ids: Vec<ShipId> = (0..20)
        .map(|k| {
            let st = AiState::new(Behaviour::Idle, None, Vec3::ZERO);
            w.spawn(raider, FactionId(1), "r", Vec3::new(k as f32 * 100.0, 0.0, 0.0), Quat::IDENTITY, Pilot::Ai(st))
        })
        .collect();
    let grades = |w: &World| -> usize {
        ids.iter()
            .filter(|&&id| {
                let s = w.get(id).unwrap();
                matches!(&s.pilot, Pilot::Ai(st) if grade_of(w, s, st) == Some(2))
            })
            .count()
    };
    w.campaign_month(1);
    assert_eq!(grades(&w), 0, "before its month");
    w.campaign_month(2); // 50 % + 2 x 25 % = certain
    assert_eq!(grades(&w), 20);
}

/// The three closing styles, coming up from behind on a cruising target: how near each gets.
#[test]
fn closing_styles_pass_turn_away_or_stay_behind() {
    let nearest = |close: Close| {
        let mut w = world();
        let (c, r) = (w.rules.ship_id("raider").unwrap(), w.rules.faction_id("red").unwrap());
        let (f, b) = (w.rules.ship_id("fighter").unwrap(), w.rules.faction_id("blue").unwrap());
        // Flown from outside: the test itself hands over what `attack` decides.
        let me = w.spawn(c, r, "me", Vec3::new(0.0, 0.0, 2500.0), glam::Quat::IDENTITY, Pilot::External);
        let t = w.spawn(f, b, "t", Vec3::ZERO, glam::Quat::IDENTITY, Pilot::External);
        let p = Params { close, break_off: 400.0, keep: 300.0, missile_interval: 0.0, ..Params::default() };
        let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
        let mut best = f32::MAX;
        for _ in 0..60 * 40 {
            w.get_mut(me).unwrap().controls =
                Controls { fire_beams: false, ..attack(&w, me, t, &mut st, &p, &Skill::default()) };
            // The target cruises straight on, away from the pursuer.
            w.get_mut(t).unwrap().controls = Controls { hold_speed: Some(80.0), ..Default::default() };
            w.step();
            best = best.min(w.get(me).unwrap().position.distance(w.get(t).unwrap().position));
        }
        (best, w.get(me).unwrap().position.distance(w.get(t).unwrap().position))
    };
    let (pass, _) = nearest(Close::Pass);
    let (away, _) = nearest(Close::TurnAway);
    let (tail, end) = nearest(Close::Tail);
    assert!(away > 200.0 && away > pass + 100.0, "turned away at {away} m, passed at {pass} m");
    assert!(tail > 100.0 && (end - 300.0).abs() < 200.0, "tail: nearest {tail} m, at the end {end} m");
}

#[test]
fn a_clever_pilot_takes_the_gun_preferred_at_the_range() {
    use crate::content::rules::{BeamId, GunUse};
    let mut w = original_ai_world();
    let me = spawn_ai(&mut w, "ace", 1, Vec3::ZERO, Behaviour::Idle, None);
    let mut r = (*w.rules).clone();
    let gun = |ai_use| crate::content::rules::BeamClass { ai_use, ..r.beams[0].clone() };
    let guns = [gun([GunUse::Never, GunUse::Preferred]), gun([GunUse::Preferred, GunUse::Never])];
    let first = r.beams.len() as u16;
    r.beams.extend(guns);
    r.ships[w.get(me).unwrap().class.0 as usize].beams = vec![BeamId(first), BeamId(first + 1)];
    w.rules = std::sync::Arc::new(r);
    w.get_mut(me).unwrap().beam_hp = vec![0.0; 2];
    let mut st = AiState::new(Behaviour::Idle, None, Vec3::ZERO);
    let mut pick = |wits: f32, dist| {
        st.pilot = Some(PilotStats { intelligence: wits, flying: wits, ..PilotStats::NONE });
        st.gun_clock = 0.0;
        choose_gun(&w, w.get(me).unwrap(), &mut st, dist)
    };
    assert_eq!((pick(100.0, 1000.0), pick(100.0, 2000.0)), (Some(1), Some(0)));
    assert_eq!(pick(0.0, 1000.0), None, "a dull pilot keeps the gun in hand");
    // And it thinks about it only every three seconds.
    assert_eq!(choose_gun(&w, w.get(me).unwrap(), &mut st, 1000.0), None);
}

#[test]
fn covering_wingmen_go_for_whoever_is_after_the_leader() {
    let mut w = world();
    let lead =
        w.spawn(w.rules.ship_id("fighter").unwrap(), FactionId(0), "lead", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    let wing = spawn_ai(&mut w, "fighter", 0, Vec3::new(-60.0, 0.0, 30.0), Behaviour::Wingman, Some(lead));
    let near = spawn_ai(&mut w, "raider", 1, Vec3::new(0.0, 0.0, -700.0), Behaviour::Idle, None);
    let hunter = spawn_ai(&mut w, "raider", 1, Vec3::new(0.0, 0.0, 1500.0), Behaviour::Idle, None);
    order_wingmen(&mut w, lead, WingOrder::Cover, None);
    w.step();
    assert_eq!(w.get(wing).unwrap().target, None, "nobody is after the leader");
    // (Set again before each step: an idle pilot keeps no target of its own.)
    w.get_mut(hunter).unwrap().target = Some(lead);
    w.step();
    assert_eq!(w.get(wing).unwrap().target, Some(hunter), "not the nearer {near:?}");
}

/// The campaign says what wingmen do before anybody orders anything: with
/// `wing_order: fire_at_will` they engage at once and again after evading; an order still
/// holds until the next.
#[test]
fn wingmen_start_with_the_campaigns_standing_order() {
    let mut w = world();
    let mut r = (*w.rules).clone();
    r.flight.wing_order = crate::content::rules::WingStart::FireAtWill;
    w.rules = std::sync::Arc::new(r);
    let f = w.rules.ship_id("fighter").unwrap();
    let lead = w.spawn(f, FactionId(0), "lead", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
    let foe = spawn_ai(&mut w, "raider", 1, Vec3::new(0.0, 0.0, -2000.0), Behaviour::Idle, None);
    let p = crate::content::scenario::Placement {
        name: "wing".into(),
        class: "fighter".into(),
        position: Vec3::new(-60.0, 0.0, 30.0),
        ai: crate::content::scenario::AiRole::Wingman,
        faction: None,
        rotation: Vec3::ZERO,
        leader: None,
        offset: Vec3::ZERO,
        speed: 0.0,
        destroyed_systems: Vec::new(),
        broken_down: false,
        hull: 1.0,
        modules: None,
        protect: false,
        priority: false,
        state: None,
        behaviour: None,
        pilot: None,
        goal: None,
    };
    let wing = w.spawn_placement(&p, lead).unwrap();
    let Pilot::Ai(state) = &mut w.get_mut(wing).unwrap().pilot else { panic!("an AI pilot") };
    state.leader = Some(lead);
    w.step();
    assert_eq!(w.get(wing).unwrap().target, Some(foe), "nobody had to order it");
    order_wingmen(&mut w, lead, WingOrder::Formation, None);
    w.step();
    assert_eq!(w.get(wing).unwrap().target, None, "form up still calls it back");
    order_wingmen(&mut w, lead, WingOrder::Evasive, None);
    for _ in 0..((w.rules.flight.ai.evasive_time + 0.5) / super::super::TICK) as usize {
        w.step();
    }
    assert_eq!(w.get(wing).unwrap().target, Some(foe), "after evading, back to the standing order");
}
