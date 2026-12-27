//! What wingmen do unasked, on the simulation's small test world.

use super::super::ai::{self, order_wingmen, AiState, Behaviour, WingOrder};
use super::super::test_support::{rules_with, shapes};
use super::super::{FactionId, Pilot, Ship, ShipId, World};
use super::*;
use glam::{Quat, Vec3};

/// Ships for these tests: `pulser` has a disabling beam beside its laser, `hulk` cannot
/// shoot, `crate` is cargo.
const EXTRA: &str = "\
beams:
  pulse: {damage: 20, energy_cost: 1, rate_of_fire: 4, speed: 2000, range: 2km, effect: systems}
missiles:
  torpedo: {speed: 400, duration: 9s, impact_damage: 900, proximity_damage: 300, proximity_radius: 200, lock_time: 1s, turn_rate: 30}
ships:
  pulser: {inherit: fighter, beams: [laser, pulse]}
  bomber: {inherit: fighter, missiles: {dart: 2, torpedo: 2}}
  hulk: {inherit: raider, beams: [], missiles: {dart: 0}}
  crate: {inherit: hulk, cargo: true}
  pod: {inherit: crate, capturable: false}
";

fn world() -> World {
    let r = rules_with(EXTRA, &Default::default());
    let s = shapes(&r);
    World::new(r, s, 7)
}

fn spawn(w: &mut World, class: &str, faction: u16, at: Vec3, pilot: Pilot) -> ShipId {
    let class = w.rules.ship_id(class).unwrap();
    w.spawn(class, FactionId(faction), "test", at, Quat::IDENTITY, pilot)
}

fn idle() -> Pilot {
    Pilot::Ai(AiState::new(Behaviour::Idle, None, Vec3::ZERO))
}

/// A player at the origin and one wingman of `class`, told to fire at will.
fn pair(w: &mut World, class: &str) -> (ShipId, ShipId) {
    let lead = spawn(w, "fighter", 0, Vec3::ZERO, Pilot::External);
    let at = Vec3::new(-60.0, 0.0, 30.0);
    let wing = spawn(w, class, 0, at, Pilot::Ai(AiState::new(Behaviour::Wingman, Some(lead), at)));
    order_wingmen(w, lead, WingOrder::FireAtWill, None);
    (lead, wing)
}

fn foe(w: &mut World, class: &str, at: Vec3) -> ShipId {
    spawn(w, class, 1, at, idle())
}

fn target(w: &World, id: ShipId) -> Option<ShipId> {
    w.get(id).unwrap().target
}

/// Forgets when the wingman last looked round, so that it does so at once.
fn look(w: &mut World, id: ShipId) {
    if let Pilot::Ai(s) = &mut w.get_mut(id).unwrap().pilot {
        s.retarget_clock = 0.0;
    }
    w.step();
}

fn ship(w: &World, id: ShipId) -> &Ship {
    w.get(id).unwrap()
}

#[test]
fn it_takes_what_can_shoot_and_leaves_the_leader_his_target() {
    let mut w = world();
    let (lead, wing) = pair(&mut w, "fighter");
    let hulk = foe(&mut w, "hulk", Vec3::new(0.0, 0.0, -600.0));
    foe(&mut w, "crate", Vec3::new(0.0, 0.0, -300.0));
    look(&mut w, wing);
    assert_eq!(target(&w, wing), Some(hulk), "never a container; an unarmed ship for want of a better one");
    let near = foe(&mut w, "raider", Vec3::new(0.0, 0.0, -1200.0));
    let far = foe(&mut w, "raider", Vec3::new(0.0, 0.0, -2000.0));
    look(&mut w, wing);
    assert_eq!(target(&w, wing), Some(near), "armed before unarmed, though further away");
    w.get_mut(lead).unwrap().target = Some(near);
    look(&mut w, wing);
    assert_eq!(target(&w, wing), Some(far), "the leader has that one");
    w.get_mut(far).unwrap().alive = false;
    look(&mut w, wing);
    assert_eq!(target(&w, wing), Some(near), "nothing else armed: join in");
}

#[test]
fn it_keeps_its_target_between_two_looks_and_wingmen_spread_out() {
    let mut w = world();
    let (lead, wing) = pair(&mut w, "fighter");
    let a = foe(&mut w, "raider", Vec3::new(0.0, 0.0, -1350.0));
    look(&mut w, wing);
    let b = foe(&mut w, "raider", Vec3::new(0.0, 0.0, -700.0));
    w.step();
    assert_eq!(target(&w, wing), Some(a), "no hopping from tick to tick");
    look(&mut w, wing);
    assert_eq!(target(&w, wing), Some(b), "much nearer: worth a change when it looks round");
    let at = Vec3::new(60.0, 0.0, 30.0);
    let mut st = AiState::new(Behaviour::Wingman, Some(lead), at);
    st.order = WingOrder::FireAtWill;
    let second = spawn(&mut w, "fighter", 0, at, Pilot::Ai(st));
    w.step();
    assert_eq!(target(&w, second), Some(a), "the first wingman is on the other");
}

#[test]
fn helpless_ships_are_spared_unless_the_leader_insists() {
    let mut w = world();
    let (lead, wing) = pair(&mut w, "fighter");
    let prey = foe(&mut w, "raider", Vec3::new(0.0, 0.0, -1000.0));
    w.get_mut(prey).unwrap().disabled = true;
    w.get_mut(lead).unwrap().target = Some(prey);
    let st = AiState::new(Behaviour::Wingman, Some(lead), Vec3::ZERO);
    assert!(spared(&w, &st, prey));
    let cleared = AiState { cleared: Some(prey), ..st };
    assert!(!spared(&w, &cleared, prey));
    let mut look = AiState::new(Behaviour::Wingman, Some(lead), Vec3::ZERO);
    assert_eq!(pick(&w, wing, Some(lead), &mut look, &[]), None);
    // The order given while it is helpless is what clears it.
    order_wingmen(&mut w, lead, WingOrder::AttackMyTarget, None);
    let Pilot::Ai(s) = &ship(&w, wing).pilot else { unreachable!() };
    assert_eq!(s.cleared, Some(prey));
}

#[test]
fn ignore_my_target_fights_the_others() {
    let mut w = world();
    let (lead, wing) = pair(&mut w, "fighter");
    let his = foe(&mut w, "raider", Vec3::new(0.0, 0.0, -800.0));
    w.get_mut(lead).unwrap().target = Some(his);
    look(&mut w, wing);
    assert_eq!(target(&w, wing), Some(his));
    order_wingmen(&mut w, lead, WingOrder::Ignore, None);
    w.step();
    assert_eq!(target(&w, wing), None, "left alone, though there is no other");
    let other = foe(&mut w, "raider", Vec3::new(0.0, 0.0, -1800.0));
    look(&mut w, wing);
    assert_eq!(target(&w, wing), Some(other));
    assert_eq!(ai::wing_status(&w, lead, None).len(), 1);
}

#[test]
fn a_disabling_shot_marks_the_target_until_it_is_shot_in_earnest() {
    let mut w = world();
    let (lead, _) = pair(&mut w, "fighter");
    let prey = foe(&mut w, "raider", Vec3::new(0.0, 0.0, -1000.0));
    w.get_mut(lead).unwrap().target = Some(prey);
    note_shot(&mut w, lead, false);
    assert_eq!(ship(&w, lead).disabling, None);
    note_shot(&mut w, lead, true);
    assert_eq!(ship(&w, lead).disabling, Some(prey));
    note_shot(&mut w, lead, false);
    assert_eq!(ship(&w, lead).disabling, Some(prey), "guns to strip the shields change nothing");
    let p = w.get_mut(prey).unwrap();
    (p.shield_fore, p.shield_aft) = (0.0, 0.0);
    note_shot(&mut w, lead, false);
    assert_eq!(ship(&w, lead).disabling, None, "guns on the bare hull: it is to be destroyed");
}

#[test]
fn wingmen_help_to_disable_with_what_they_have() {
    let mut w = world();
    let (lead, pulser) = pair(&mut w, "pulser");
    let at = Vec3::new(60.0, 0.0, 30.0);
    let plain = spawn(&mut w, "fighter", 0, at, Pilot::Ai(AiState::new(Behaviour::Wingman, Some(lead), at)));
    let prey = foe(&mut w, "raider", Vec3::new(0.0, 0.0, -1000.0));
    w.get_mut(lead).unwrap().target = Some(prey);
    assert_eq!(plan(&w, ship(&w, pulser), prey, Some(lead)), Plan::Destroy);
    note_shot(&mut w, lead, true);
    assert_eq!(plan(&w, ship(&w, pulser), prey, Some(lead)), Plan::Disable(1), "its own disabling beam");
    assert_eq!(plan(&w, ship(&w, plain), prey, Some(lead)), Plan::Strip, "it has none");
    let other = foe(&mut w, "raider", Vec3::new(500.0, 0.0, -1000.0));
    assert_eq!(plan(&w, ship(&w, plain), other, Some(lead)), Plan::Destroy, "another ship is another matter");

    let fire = || Controls { fire_beams: true, fire_missile: true, ..Default::default() };
    let mut st = AiState::new(Behaviour::Wingman, Some(lead), at);
    let mut c = fire();
    restrain(&w, ship(&w, plain), prey, &mut st, Plan::Strip, (0.0, 0.0), &mut c);
    assert!(!c.fire_beams, "40 points of shield are less than a salvo and the reserve");
    assert!(!c.fire_missile);
    let p = w.get_mut(prey).unwrap();
    (p.shield_fore, p.shield_aft, p.shield_max) = (400.0, 400.0, 400.0);
    let mut c = fire();
    restrain(&w, ship(&w, plain), prey, &mut st, Plan::Strip, (0.0, 0.0), &mut c);
    assert!(c.fire_beams && !c.fire_missile, "strong shields: shoot them down, with beams");
    let mut c = fire();
    restrain(&w, ship(&w, pulser), prey, &mut st, Plan::Disable(1), (0.0, 0.0), &mut c);
    assert_eq!((c.select_beam, c.link, c.fire_missile), (Some(1), Some(LinkMode::Unlinked), false));
}

/// The whole of it, flown: the player disables a raider that does not fight back; a wingman
/// with lasers and missiles is on the same target and must not destroy it.
#[test]
fn a_wingman_without_the_beam_does_not_destroy_the_prize() {
    for order in [WingOrder::FireAtWill, WingOrder::AttackMyTarget] {
        let mut w = world();
        let (lead, wing) = pair(&mut w, "fighter");
        let prey = foe(&mut w, "raider", Vec3::new(0.0, 0.0, -900.0));
        let p = w.get_mut(prey).unwrap();
        (p.shield_fore, p.shield_aft, p.shield_max) = (400.0, 400.0, 400.0);
        w.get_mut(lead).unwrap().target = Some(prey);
        w.get_mut(lead).unwrap().disabling = Some(prey);
        order_wingmen(&mut w, lead, order, None);
        let mut fired = 0;
        for _ in 0..60 * 60 {
            w.step();
            fired += w
                .events
                .iter()
                .filter(|e| matches!(e, super::super::SimEvent::BeamFired { ship, .. } if *ship == wing))
                .count();
        }
        let p = w.get(prey).expect("still there");
        assert_eq!(p.hull, w.rules.ship(p.class).hull, "not a scratch ({order:?})");
        assert!(fired > 3, "it did help with the shields ({order:?})");
        assert!(ship(&w, wing).missiles.iter().all(|(_, n)| *n == 2), "no missiles spent ({order:?})");
    }
}

#[test]
fn no_shot_through_a_friend_and_no_missile_onto_one() {
    let mut w = world();
    let (lead, wing) = pair(&mut w, "bomber");
    let prey = foe(&mut w, "raider", Vec3::new(-60.0, 0.0, -1500.0));
    let care = |w: &World| {
        let mut st = AiState::new(Behaviour::Wingman, Some(lead), Vec3::ZERO);
        let mut c = Controls { fire_beams: true, fire_missile: true, ..Default::default() };
        restrain(w, ship(w, wing), prey, &mut st, Plan::Destroy, (0.0, 0.0), &mut c);
        c
    };
    let c = care(&w);
    assert!(c.fire_beams && c.fire_missile);
    // The leader crosses the line of fire.
    w.get_mut(lead).unwrap().position = Vec3::new(-55.0, 0.0, -700.0);
    let c = care(&w);
    assert!(!c.fire_beams && c.fire_missile, "the missile flies round him");
    // He dogfights the target at close quarters: inside a torpedo's burst.
    w.get_mut(wing).unwrap().selected_rack = 1;
    w.get_mut(lead).unwrap().position = Vec3::new(40.0, 0.0, -1500.0);
    assert!(!care(&w).fire_missile);
    // Clear again, but the target is a hulk without guns by now.
    w.get_mut(lead).unwrap().position = Vec3::ZERO;
    assert!(care(&w).fire_missile);
    w.get_mut(prey).unwrap().disabled = true;
    assert!(!care(&w).fire_missile, "not on one that cannot fight");
}

#[test]
fn a_held_missile_is_not_counted_as_launched() {
    let mut w = world();
    let (lead, wing) = pair(&mut w, "fighter");
    let prey = foe(&mut w, "raider", Vec3::new(-60.0, 0.0, -1000.0));
    w.get_mut(prey).unwrap().disabled = true;
    let mut st = AiState::new(Behaviour::Wingman, Some(lead), Vec3::ZERO);
    (st.missile_timer, st.last_missile) = (10.0, 99.0); // as `attack` leaves them on a launch
    let mut c = Controls { fire_missile: true, ..Default::default() };
    restrain(&w, ship(&w, wing), prey, &mut st, Plan::Destroy, (0.0, 5.0), &mut c);
    assert!(!c.fire_missile);
    assert_eq!((st.missile_timer, st.last_missile), (0.5, 5.0), "it looks again shortly");
}

#[test]
fn heavy_warheads_are_kept_for_big_targets() {
    let mut w = world();
    let (_, wing) = pair(&mut w, "bomber");
    let craft = foe(&mut w, "raider", Vec3::new(0.0, 0.0, -1000.0));
    let fort = foe(&mut w, "fort", Vec3::new(0.0, 0.0, -3000.0));
    assert_eq!(rack_for(&w, ship(&w, wing), ship(&w, craft)), Some(0), "the nimble dart");
    let big = rack_for(&w, ship(&w, wing), ship(&w, fort));
    let is_big = w.rules.ship(ship(&w, fort).class).kind.is_static();
    assert_eq!(big, Some(if is_big { 1 } else { 0 }));
    w.get_mut(wing).unwrap().missiles[0].1 = 0;
    assert_eq!(rack_for(&w, ship(&w, wing), ship(&w, craft)), Some(1), "what is left");
}

#[test]
fn all_disabled_craft_are_spared_where_the_rule_says_so() {
    let mut w = world();
    let (_, wing) = pair(&mut w, "fighter");
    let prey = foe(&mut w, "pod", Vec3::new(0.0, 0.0, -1000.0));
    w.get_mut(prey).unwrap().disabled = true;
    let st = match &w.get(wing).unwrap().pilot {
        Pilot::Ai(s) => s.clone(),
        _ => unreachable!(),
    };
    use crate::content::rules::Spare;
    let mut spares = |rule: Spare| {
        std::sync::Arc::make_mut(&mut w.rules).flight.wing.spare_disabled = rule;
        spared(&w, &st, prey)
    };
    assert!(spares(Spare::All), "a cargo that cannot be captured too");
    assert!(!spares(Spare::Capturable) && !spares(Spare::Never));
}

#[test]
fn a_craft_under_power_again_is_stopped_again_until_it_shoots_at_a_wingman() {
    let mut w = world();
    let (lead, pulser) = pair(&mut w, "pulser");
    let prey = foe(&mut w, "raider", Vec3::new(0.0, 0.0, -1000.0));
    assert_eq!(plan(&w, ship(&w, pulser), prey, Some(lead)), Plan::Destroy);
    w.get_mut(prey).unwrap().wanted_whole = true;
    assert_eq!(plan(&w, ship(&w, pulser), prey, Some(lead)), Plan::Disable(1));
    // It shoots at the player: nothing changes. At the wingman: it is to be destroyed.
    w.get_mut(prey).unwrap().target = Some(lead);
    note_shot(&mut w, prey, false);
    assert_eq!(plan(&w, ship(&w, pulser), prey, Some(lead)), Plan::Disable(1));
    w.get_mut(prey).unwrap().target = Some(pulser);
    note_shot(&mut w, prey, false);
    assert_eq!(plan(&w, ship(&w, pulser), prey, Some(lead)), Plan::Destroy);
}
