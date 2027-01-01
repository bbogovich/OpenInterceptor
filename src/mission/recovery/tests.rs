//! Tests of the recovery of disabled craft.

use super::*;
use crate::content::mission::MissionDef;
use crate::content::rules::{Breakdown, DisabledRules, JumpRules};
use crate::content::schema::Get;
use crate::formats::yaml;
use crate::sim::test_support::{rules, shapes};
use glam::Vec3;
use std::sync::Arc;

/// A mission with `tugs` grapplers outside (fighters here: the rules for tests have no tug), in
/// rules where one helpless craft comes home besides those somebody can fetch.
fn battle(text: &str, tugs: usize, explodes: f32) -> (World, MissionRun) {
    let mut r = (*rules()).clone();
    r.flight.disabled =
        Some(DisabledRules { recovers_to: 0.6, beaten: true, recovery_team: Some(1), ..Default::default() });
    r.flight.jump_points = Some(JumpRules::default());
    r.flight.breakdown = Some(Breakdown { effect: None, explodes });
    r.ships.iter_mut().filter(|c| c.id == "raider").for_each(|c| c.capturable = true);
    let r = Arc::new(r);
    let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
    let doc = yaml::parse(text).unwrap();
    let def = MissionDef::parse("t", Get(&doc), 0, &classes, &r.difficulty_levels).unwrap();
    let crews: Vec<_> = (0..tugs).map(|k| ("fighter".to_string(), format!("TUG-{k}"), 1.0)).collect();
    let s = shapes(&r);
    MissionRun::start(&def.with_grapplers(&crews), r, s, None).unwrap()
}

const FOES: &str = "player: {class: fighter}\nroles:\n  foes: {class: raider, count: 4, ai: idle, at: {distance: 9km}}\nobjectives: {win: destroyed_all(foes)}\n";

fn stop(w: &mut World, m: ShipId) {
    let s = w.get_mut(m).unwrap();
    (s.disabled, s.ray_struck) = (true, true);
}

/// Lets `seconds` of the mission's time pass without the simulation moving anybody.
fn wait(w: &mut World, m: &mut MissionRun, seconds: f64) {
    w.time += seconds;
    m.update(w);
}

/// How many of those at home the rules let the player's own beam add.
fn beams(w: &World, m: &MissionRun) -> usize {
    usize::from(w.ships[m.player.index as usize].efficiency(SystemKind::Tractor) > 0.0)
}

#[test]
fn grapplers_come_one_for_each_helpless_craft_by_the_way_the_player_came() {
    let (mut w, mut m) = battle(FOES, 2, 0.0);
    wait(&mut w, &mut m, 1.0);
    assert!(m.roles[1].members.is_empty() && m.roles[2].members.is_empty(), "nothing to fetch yet");
    let foes = m.roles[0].members.clone();
    stop(&mut w, foes[0]);
    wait(&mut w, &mut m, 0.1);
    wait(&mut w, &mut m, 60.0);
    wait(&mut w, &mut m, 0.1);
    let tug = m.roles[1].members[0];
    assert!(m.roles[2].members.is_empty(), "one craft, one grappler");
    let at = w.get(tug).unwrap().position;
    assert!(at.distance(m.def.player_position) < 1000.0, "{at}");
    let fetch = |w: &World| match &w.get(tug).unwrap().pilot {
        Pilot::Ai(a) => a.fetch,
        _ => None,
    };
    assert_eq!(fetch(&w), Some(foes[0]));
    // That one gets going again: on to the next.
    w.get_mut(foes[0]).unwrap().disabled = false;
    stop(&mut w, foes[1]);
    wait(&mut w, &mut m, 0.1);
    assert_eq!(fetch(&w), Some(foes[1]));
    assert!(m.roles[2].due.is_none(), "the first is free for it");
    // Taken out with it, a craft is as good as destroyed, and the grappler does not come back.
    w.events = vec![crate::sim::SimEvent::Captured { captor: tug, prize: foes[1] }];
    crate::sim::systems::depart(&mut w, foes[1]);
    crate::sim::systems::depart(&mut w, tug);
    m.update(&mut w);
    assert_eq!((m.taken.as_slice(), m.roles[0].beaten_off), (&[foes[1]][..], 1));
    assert_eq!(m.grapplers(&w), [Some(1.0), Some(1.0)]);
}

#[test]
fn after_a_win_only_so_many_come_home_and_the_most_valuable_first() {
    for tugs in [0, 2] {
        let (mut w, mut m) = battle(FOES, tugs, 0.0);
        m.update(&mut w);
        let foes = m.roles[0].members.clone();
        foes.iter().for_each(|f| stop(&mut w, *f));
        m.update(&mut w);
        assert_eq!(m.debrief.as_ref().map(|d| d.result.as_str()), Some("win"), "all of them drift");
        let most = (1 + tugs + beams(&w, &m)).min(4);
        assert_eq!(m.prizes(&w).len(), most, "{tugs} grapplers");
    }
}

#[test]
fn at_the_base_all_of_them_come_home_and_none_blows_up() {
    let (mut w, mut m) = battle(&format!("recovers_all: yes\n{FOES}"), 0, 1.0);
    m.update(&mut w);
    let foes = m.roles[0].members.clone();
    for f in &foes {
        stop(&mut w, *f);
        w.get_mut(*f).unwrap().broken_down = true;
    }
    m.update(&mut w);
    assert_eq!(m.debrief.as_ref().map(|d| d.result.as_str()), Some("win"));
    assert_eq!(m.prizes(&w).len(), foes.len(), "broken engines and all, without a grappler");
    assert!(foes.iter().all(|f| w.get(*f).unwrap().tow_tried), "nor would one in tow");
}

#[test]
fn a_lost_grappler_fetches_nothing_and_its_loss_is_told() {
    let (mut w, mut m) = battle(FOES, 1, 0.0);
    let i = 1;
    m.spawn_role(&mut w, i, None, None).unwrap();
    let before = m.hands(&w).unwrap();
    crate::sim::combat::blow_up(&mut w, m.roles[i].members[0]);
    assert_eq!(m.hands(&w), Some(before - 1));
    assert_eq!(m.grapplers(&w), [None]);
}

#[test]
fn what_the_mission_wants_comes_home_besides_and_never_blows_up() {
    let text = "player: {class: fighter}\nroles:\n  prize: {class: raider, ai: idle, stays_disabled: true, at: {distance: 8km}}\n  foes: {class: raider, count: 3, ai: idle, at: {distance: 9km}}\nobjectives: {win: captured_any(prize) and destroyed_all(foes)}\n";
    let (mut w, mut m) = battle(text, 1, 1.0);
    m.update(&mut w);
    let (prize, foes) = (m.roles[0].members[0], m.roles[1].members.clone());
    assert!(m.sought(prize) && !m.sought(foes[0]));
    // All with their engines shot to pieces, and wrecks that always blow up.
    for f in foes.iter().chain([&prize]) {
        let s = w.get_mut(*f).unwrap();
        (s.disabled, s.broken_down) = (true, true);
    }
    assert!(!m.adrift(&w).contains(&prize), "no grapplers for it");
    m.update(&mut w);
    m.update(&mut w);
    assert_eq!(m.debrief.as_ref().map(|d| d.result.as_str()), Some("win"));
    assert_eq!(m.prizes(&w), [prize], "the others blew up, one after the other");
}

#[test]
fn a_wreck_is_tried_once() {
    let (mut w, m) = battle(FOES, 0, 0.0);
    let f = m.roles[0].members[0];
    w.get_mut(f).unwrap().broken_down = true;
    crate::sim::systems::try_wreck(&mut w, f);
    assert!(w.get(f).unwrap().tow_tried);
    Arc::make_mut(&mut w.rules).flight.breakdown.as_mut().unwrap().explodes = 1.0;
    crate::sim::systems::try_wreck(&mut w, f);
    assert!(w.get(f).is_some(), "it has held once");
}

#[test]
fn a_craft_that_has_had_enough_gives_up_when_it_cannot_get_away() {
    let (mut w, mut m) = battle(FOES, 0, 0.0);
    Arc::make_mut(&mut w.rules).flight.disabled.as_mut().unwrap().surrender = Some("{name}".into());
    m.update(&mut w);
    let f = m.roles[0].members[0];
    let s = w.get_mut(f).unwrap();
    s.fleeing = true;
    s.position = Vec3::new(0.0, 0.0, -5000.0);
    s.systems.retain(|x| x.kind != SystemKind::Hyperdrive);
    m.update(&mut w);
    assert!(w.get(f).unwrap().yielded);
}
