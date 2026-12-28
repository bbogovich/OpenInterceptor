//! Every order flown in a small synthetic battle: the test rules of the simulation, a table
//! of orders, and one mission each.

use super::super::MissionRun;
use crate::content::mission::MissionDef;
use crate::content::rules::Ruleset;
use crate::content::schema::Get;
use crate::formats::yaml;
use crate::sim::ai::AiState;
use crate::sim::test_support::{rules_with, shapes};
use crate::sim::{Pilot, Ship, World};
use glam::Vec3;
use std::sync::Arc;

/// Craft for the orders, the behaviours that fly them and the table that names them.
const EXTRA: &str = "\
power: {budget: 30}
ships:
  runner: {inherit: raider, systems+: [hyperdrive]}
objects:
  pod: {model: m, faction: red, hit_points: 50, towable: true}
behaviours:
  o_follow: {states: {go: {do: escort, range: 0m}}}
  o_escort: {states: {go: {do: escort, range: 1km}}}
  o_dock: {states: {go: {do: dock, duration: 2s}}}
  o_board: {states: {go: {do: dock, duration: 2s, waits: yes}}}
  o_travel: {states: {go: {do: path, speed: 100%}}}
  o_patrol: {states: {go: {do: patrol, range: 600m, speed: 100%}}}
  o_escape: {states: {go: {do: retreat, jump: true}}}
  o_return: {states: {go: {do: hangar}}}
  o_stand: {states: {go: {do: stand_off, keep: 1km, range: 2km, speed: 100%}}}
  o_hold: {states: {go: {do: hold}}}
orders:
  follow: o_follow
  escort: o_escort
  dock: o_dock
  board: o_board
  travel: o_travel
  patrol: o_patrol
  circle: o_patrol
  escape: o_escape
  return: o_return
  stand_off: o_stand
  hold: o_hold
";

fn rules() -> Arc<Ruleset> {
    rules_with(EXTRA, &Default::default())
}

fn parse(r: &Ruleset, text: &str) -> Result<MissionDef, String> {
    let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
    let doc = yaml::parse(text).map_err(|e| e.to_string())?;
    MissionDef::parse("t", Get(&doc), 0, &classes, &r.difficulty_levels)
}

/// A battle: the player far off to one side, so that nobody bothers with it, and `rest`
/// (the roles and whatever else the mission has).
fn battle(rest: &str) -> (World, MissionRun) {
    let r = rules();
    let text = format!("player: {{class: fighter, position: [30000, 0, 0]}}\nobjectives: {{win: time > 1h}}\n{rest}");
    let def = parse(&r, &text).expect("the test mission is right");
    let s = shapes(&r);
    MissionRun::start(&def, r, s, None).expect("it starts")
}

/// Runs `seconds` of battle and returns what was said.
fn fly(w: &mut World, m: &mut MissionRun, seconds: u32) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..seconds * 60 {
        w.step();
        said.extend(m.update(w));
    }
    let errors: Vec<&String> = said.iter().filter(|l| l.contains("ERROR")).collect();
    assert!(errors.is_empty(), "{errors:?}");
    said
}

/// The first craft of role `i`.
fn ship<'a>(w: &'a World, m: &MissionRun, i: usize) -> &'a Ship {
    w.get(m.roles[i].members[0]).expect("still there")
}

fn pilot<'a>(w: &'a World, m: &MissionRun, i: usize) -> &'a AiState {
    match &ship(w, m, i).pilot {
        Pilot::Ai(a) => a,
        _ => panic!("flown by the computer"),
    }
}

fn apart(w: &World, m: &MissionRun) -> f32 {
    ship(w, m, 0).position.distance(ship(w, m, 1).position)
}

/// Role 0 idles 3 km off; role 1, of `class`, 5 km off, is given `orders`.
fn pair(class: &str, orders: &str) -> (World, MissionRun) {
    battle(&format!(
        "roles:\n  mark: {{class: raider, faction: blue, ai: idle, at: {{distance: 3km, bearing: [0, 0]}}}}\n  \
         hands: {{class: {class}, ai: enemy, orders: {orders}, at: {{distance: 5km, bearing: [0, 0]}}}}\n"
    ))
}

#[test]
fn attack_destroy_and_defend_give_the_pilot_its_goal() {
    use crate::sim::tactics::GoalKind;
    for (order, kind, at_least) in
        [("attack", GoalKind::Attack, 0), ("destroy", GoalKind::Attack, 1), ("disable", GoalKind::Take, 0)]
    {
        let (mut w, mut m) = pair("raider", &format!("[{{do: {order}, of: mark}}]"));
        fly(&mut w, &mut m, 2);
        let goal = pilot(&w, &m, 1).goal.expect("has a goal");
        assert_eq!((goal.kind, goal.group, goal.at_least), (kind, 0, at_least), "{order}");
        assert_eq!(ship(&w, &m, 1).target, Some(m.roles[0].members[0]), "{order}");
    }
    let (mut w, mut m) = pair("raider", "[{do: defend, of: mark}]");
    fly(&mut w, &mut m, 30);
    assert_eq!(pilot(&w, &m, 1).goal.map(|g| g.kind), Some(GoalKind::Guard));
    assert!(apart(&w, &m) < 1000.0, "{}", apart(&w, &m));
}

#[test]
fn follow_and_escort_fly_on_their_leader() {
    for order in ["follow", "escort"] {
        // (A ship of their own side: an escort fights what is hostile.)
        let (mut w, mut m) = battle(&format!(
            "roles:\n  mark: {{class: raider, ai: idle, at: {{distance: 3km, bearing: [0, 0]}}}}\n  \
             hands: {{class: raider, ai: enemy, orders: [{{do: {order}, of: mark}}], at: {{distance: 5km, bearing: [0, 0]}}}}\n"
        ));
        fly(&mut w, &mut m, 30);
        assert_eq!(pilot(&w, &m, 1).leader, Some(m.roles[0].members[0]), "{order}");
        assert!(apart(&w, &m) < 500.0, "{order}: {}", apart(&w, &m));
    }
}

#[test]
fn dock_goes_alongside_and_stays() {
    let (mut w, mut m) = pair("raider", "[{do: dock, of: mark}]");
    fly(&mut w, &mut m, 40);
    // (Its stay over, a docker goes home; the mission remembers that it came.)
    assert!(!m.roles[1].docked.is_empty());
}

#[test]
fn steal_cargo_takes_a_pod_at_once_and_capture_brings_a_disabled_craft() {
    let text = "roles:\n  \
        prey: {class: raider, faction: blue, ai: idle, at: {distance: 3km, bearing: [0, 0]}}\n  \
        boxes: {class: pod, faction: blue, ai: idle, at: {distance: 3500m, bearing: [0, 0]}}\n  \
        carrier: {class: raider, ai: idle, at: {distance: 6km, bearing: [0, 0]}}\n  \
        tugs: {class: tug, ai: enemy, orders: [{do: steal_cargo, of: prey}], at: {distance: 4km, bearing: [0, 0]}}\n";
    let (mut w, mut m) = battle(text);
    fly(&mut w, &mut m, 20);
    let pod = ship(&w, &m, 3).towing.expect("has a pod");
    assert!(w.get(pod).is_some_and(|s| s.class == w.rules.ship_id("pod").expect("a class")));
    assert!(!ship(&w, &m, 0).disabled, "it did not wait for that");

    // (Without the box, which it would take while it waits.)
    let text = text.replace("boxes: {class: pod, faction: blue, ai: idle, at: {distance: 3500m, bearing: [0, 0]}}", "");
    let text = text.replace(
        "class: raider, faction: blue,",
        "class: raider, faction: blue, destroyed_systems: [engines, manoeuvring],",
    );
    let (mut w, mut m) = battle(&text.replace("do: steal_cargo, of: prey", "do: capture, of: prey, to: carrier"));
    let prey = m.roles[0].members[0];
    fly(&mut w, &mut m, 240);
    assert!(w.get(prey).is_none(), "it was taken aboard the carrier");
}

#[test]
fn board_needs_the_missions_boarding_and_then_docks() {
    let r = rules();
    let roles = "roles:\n  \
        prize: {class: raider, faction: blue, ai: idle, at: {distance: 3km, bearing: [0, 0]}}\n  \
        crew: {class: raider, ai: enemy, orders: [{do: board, of: prize}], at: {distance: 4km, bearing: [0, 0]}}\n";
    let err = parse(&r, &format!("player: {{class: fighter}}\nobjectives: {{win: time > 1h}}\n{roles}"))
        .expect_err("no boarding:");
    assert!(err.contains("boarding:"), "{err}");
    let (mut w, mut m) = battle(&format!("{roles}boarding: {{ships: [prize], boarders: [crew], runs: o_escape}}\n"));
    fly(&mut w, &mut m, 40);
    assert!(!m.roles[0].stolen.is_empty(), "boarded and taken over");
}

#[test]
fn travel_patrol_and_circle_go_where_they_are_told() {
    let (mut w, mut m) = pair("raider", "[{do: travel, of: mark}]");
    fly(&mut w, &mut m, 30);
    assert!(apart(&w, &m) < 500.0, "{}", apart(&w, &m));

    let (mut w, mut m) = pair("raider", "[{do: travel, point: [30000, 0, -7000]}]");
    fly(&mut w, &mut m, 60);
    let there = Vec3::new(30000.0, 0.0, -7000.0);
    assert!(ship(&w, &m, 1).position.distance(there) < 100.0, "{}", ship(&w, &m, 1).position);

    for order in ["patrol", "circle"] {
        let (mut w, mut m) = pair("raider", &format!("[{{do: {order}, of: mark, radius: 400m}}]"));
        fly(&mut w, &mut m, 40);
        let (far, speed) = (apart(&w, &m), ship(&w, &m, 1).velocity.length());
        assert!(far > 100.0 && far < 900.0 && speed > 50.0, "{order}: {far} m, {speed} m/s");
    }
}

#[test]
fn a_path_is_flown_point_by_point_and_loops_or_stops() {
    let points = "[[30000, 0, -9000], [34000, 0, -9000]]";
    for (then, looping) in [("stop", false), ("loop", true)] {
        let text = format!(
            "roles:\n  rounds: {{class: raider, ai: enemy, at: {{distance: 5km, bearing: [0, 0]}}, \
             path: {{points: {points}, then: {then}}}}}\n"
        );
        let (mut w, mut m) = battle(&text);
        let (first, second) = (Vec3::new(30000.0, 0.0, -9000.0), Vec3::new(34000.0, 0.0, -9000.0));
        let mut seen = Vec::new();
        for _ in 0..60 * 60 {
            w.step();
            m.update(&mut w);
            let at = ship(&w, &m, 0).position;
            for (k, p) in [first, second].into_iter().enumerate() {
                if at.distance(p) < 600.0 && seen.last() != Some(&k) {
                    seen.push(k);
                }
            }
        }
        let still = ship(&w, &m, 0).velocity.length() < 5.0;
        match looping {
            true => assert!(seen.len() >= 3 && !still, "{seen:?}"),
            false => assert!(seen == [0, 1] && still, "{seen:?}"),
        }
    }
}

#[test]
fn escape_return_stand_off_and_hold() {
    let (mut w, mut m) = pair("runner", "[{do: escape}]");
    fly(&mut w, &mut m, 60);
    assert_eq!(m.roles[1].retreated, 1);

    let text = "roles:\n  \
        nest: {class: raider, ai: idle, at: {distance: 3km, bearing: [0, 0]}}\n  \
        flock: {class: raider, ai: enemy, orders: [{do: return, to: nest}], at: {distance: 5km, bearing: [0, 0]}}\n";
    let (mut w, mut m) = battle(text);
    fly(&mut w, &mut m, 2);
    assert_eq!(pilot(&w, &m, 1).port, Some(0));
    let before = apart(&w, &m);
    for _ in 0..30 * 60 {
        w.step();
        m.update(&mut w);
    }
    assert!(m.roles[1].members.iter().all(|&s| w.get(s).is_none()) || apart(&w, &m) < before);

    let (mut w, mut m) = pair("raider", "[{do: stand_off, of: mark}]");
    fly(&mut w, &mut m, 30);
    assert!(pilot(&w, &m, 1).def == w.rules.behaviour_id("o_stand"), "flown by the table's behaviour");

    let (mut w, mut m) = pair("raider", "[{do: hold}]");
    fly(&mut w, &mut m, 10);
    assert!(ship(&w, &m, 1).velocity.length() < 1.0);
}

#[test]
fn a_line_may_name_a_behaviour() {
    let (mut w, mut m) = pair("raider", "[{behaviour: sharp}]");
    fly(&mut w, &mut m, 1);
    assert_eq!(pilot(&w, &m, 1).def, w.rules.behaviour_id("sharp"));
}

#[test]
fn the_last_line_that_has_held_counts() {
    let orders =
        "[{do: hold}, {when: time > 2s, do: travel, of: mark}, {when: time > 4s, do: behaviour, behaviour: sharp}, \
                  {when: time > 1h, do: hold}]";
    let (mut w, mut m) = pair("raider", orders);
    let new = |w: &World, m: &MissionRun| pilot(w, m, 1).def.map(|b| w.rules.behaviour(b).id.clone());
    fly(&mut w, &mut m, 1);
    assert_eq!(new(&w, &m).as_deref(), Some("o_hold"));
    fly(&mut w, &mut m, 2);
    assert_eq!(new(&w, &m).as_deref(), Some("o_travel"));
    fly(&mut w, &mut m, 3);
    assert_eq!(new(&w, &m).as_deref(), Some("sharp"));
}

#[test]
fn a_wave_brings_its_own_orders() {
    let text = "roles:\n  \
        hands: {class: raider, ai: enemy, orders: [{do: hold}], at: {distance: 5km, bearing: [0, 0]}}\n\
        waves:\n  - {role: hands, when: time > 1s, path: [[30000, 0, -9000]]}\n  \
        - {role: hands, when: time > 1s, orders: [{do: behaviour, behaviour: sharp}]}\n";
    let (mut w, mut m) = battle(text);
    fly(&mut w, &mut m, 3);
    let flown: Vec<String> = m.roles[0]
        .members
        .iter()
        .filter_map(|&s| match &w.get(s)?.pilot {
            Pilot::Ai(a) => a.def.map(|b| w.rules.behaviour(b).id.clone()),
            _ => None,
        })
        .collect();
    // (The first wave only brings a path: it keeps the group's order to hold.)
    assert_eq!(flown, ["o_hold", "o_hold", "sharp"]);
}

#[test]
fn what_cannot_be_flown_is_said_once() {
    // A raider has no tractor beam.
    let (mut w, mut m) = pair("raider", "[{do: steal_cargo, of: mark}]");
    let mut said = Vec::new();
    for _ in 0..120 {
        w.step();
        said.extend(m.update(&mut w));
    }
    assert_eq!(said.iter().filter(|l| l.contains("no tractor beam")).count(), 1, "{said:?}");
}

#[test]
fn orders_are_checked_when_the_mission_is_read() {
    let r = rules();
    let role = |keys: &str| {
        format!("player: {{class: fighter}}\nobjectives: {{win: time > 1h}}\nroles:\n  a: {{class: raider, at: {{distance: 1km}}, {keys}}}\n")
    };
    for (keys, wanted) in [
        ("orders: [{do: dance}]", "not an order"),
        ("orders: [{do: lay_mines}]", "cannot lay mines"),
        ("orders: [{do: attack}]", "needs of:"),
        ("orders: [{do: attack, of: nobody}]", "no role"),
        ("orders: [{do: hold}, {do: hold}]", "needs when:"),
        ("orders: [{do: hold}], goal: {attack: a}", "together"),
        ("orders: [{do: return}]", "needs to:"),
        ("orders: [{do: hold}], ai: wingman", "computer flies"),
        ("path: []", "at least one point"),
    ] {
        let err = parse(&r, &role(keys)).expect_err(keys);
        assert!(err.contains(wanted), "{keys}: {err}");
    }
}

#[test]
fn the_same_orders_give_the_same_battle() {
    let run = || {
        let (mut w, mut m) = pair("raider", "[{do: attack, of: mark}, {when: time > 3s, do: patrol, of: mark}]");
        fly(&mut w, &mut m, 15);
        (ship(&w, &m, 0).position, ship(&w, &m, 1).position, ship(&w, &m, 1).velocity)
    };
    assert_eq!(run(), run());
}
