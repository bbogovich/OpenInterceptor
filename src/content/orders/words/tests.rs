//! Groups as written, in words and back.

use super::*;
use crate::content::mission::MissionDef;
use crate::content::schema::Get;
use crate::formats::yaml;
use crate::sim::test_support::rules_with;
use std::sync::Arc;

const EXTRA: &str = "\
behaviours:
  visit: {states: {go: {do: dock}}}
  run: {states: {go: {do: travel}}}
  hunt: {states: {go: {do: attack}}}
";

fn rules() -> Arc<Ruleset> {
    rules_with(EXTRA, &Default::default())
}

fn words(group: &str) -> Vec<(Option<String>, String)> {
    let r = rules();
    let node = yaml::parse(group).expect("valid");
    read(&r, &node).into_iter().map(|l| (l.when.clone(), l.words())).collect()
}

#[test]
fn old_keys_read_as_orders() {
    let one = |group: &str| words(group).into_iter().map(|w| w.1).collect::<Vec<_>>();
    assert_eq!(one("{class: raider, goal: {attack: base}}"), ["Attack base"]);
    assert_eq!(one("{class: raider, goal: {attack: base, at_least: 2}}"), ["Destroy base"]);
    assert_eq!(one("{class: raider, goal: {guard: base}}"), ["Defend base"]);
    assert_eq!(one("{class: raider, goal: {take: base}}"), ["Disable base"]);
    assert_eq!(one("{class: tug, goal: {take: base, to: ship}}"), ["Capture base, to ship"]);
    assert_eq!(one("{class: raider, escort: tugs}"), ["Escort tugs"]);
    assert_eq!(one("{class: raider, behaviour: run}"), ["Travel"]);
    assert_eq!(one("{class: raider, behaviour: visit, goal: {guard: base}}"), ["Dock base"]);
    // A dock with nobody named is nothing but its behaviour.
    assert_eq!(one("{class: raider, behaviour: visit}"), ["Behaviour visit"]);
    // `attack` needs somebody: with nobody named it is the behaviour that is said.
    assert_eq!(one("{class: raider, behaviour: hunt}"), ["Behaviour hunt"]);
    assert_eq!(one("{class: raider, goal: {take: base, to: ship}}"), ["Disable base"]);
    assert_eq!(one("{class: tug}"), ["Steal cargo"]);
    assert_eq!(one("{class: raider, path: [[0, 0, 0]]}"), ["Travel"]);
}

#[test]
fn changes_become_further_lines() {
    let group =
        "{class: raider, goal: {take: base, destroy_when: time > 9s}, change: {when: time > 1min, behaviour: run}}";
    assert_eq!(
        words(group),
        [
            (None, "Disable base".to_string()),
            (Some("time > 9s".into()), "Attack base".into()),
            (Some("time > 1min".into()), "Travel (flown as run)".into()),
        ]
    );
}

#[test]
fn what_is_written_back_is_read_the_same_and_by_the_engine() {
    let r = rules();
    let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
    for group in [
        "{class: raider, at: {distance: 1km}, goal: {attack: base, leash: 2km}}",
        "{class: raider, at: {distance: 1km}, goal: {guard: base}, change: {when: time > 5s, behaviour: hunt, goal: {attack: base}}}",
        "{class: tug, at: {distance: 1km}, goal: {take: base, to: base}}",
        "{class: raider, at: {distance: 1km}, behaviour: visit}",
        "{class: raider, at: {distance: 1km}, escort: base}",
        "{class: raider, at: {distance: 1km}}",
        "{class: raider, at: {distance: 1km}, change: {when: time > 5s, behaviour: run}}",
    ] {
        let node = yaml::parse(group).expect("valid");
        let lines = read(&r, &node);
        let back = write(&node, &lines);
        assert!(["goal", "escort", "change"].iter().all(|k| back.get(k).is_none()), "{group}");
        let written: Vec<&Line> = lines.iter().filter(|l| !l.own).collect();
        match written.is_empty() {
            true => assert!(back.get("orders").is_none(), "{group}"),
            false => assert_eq!(read(&r, &back).iter().collect::<Vec<_>>(), written, "{group}"),
        }
        let entry = back.to_yaml().trim_end().replace('\n', "\n    ");
        let doc = yaml::parse(&format!(
            "player: {{class: fighter}}\nobjectives: {{win: time > 1h}}\nroles:\n  \
             base: {{class: raider, at: {{distance: 2km}}}}\n  a:\n    {entry}\n"
        ))
        .unwrap_or_else(|e| panic!("{e}: {entry}"));
        MissionDef::parse("t", Get(&doc), 0, &classes, &r.difficulty_levels).unwrap_or_else(|e| panic!("{group}: {e}"));
    }
}

#[test]
fn a_page_can_ask_which_orders_a_craft_flies() {
    let r = rules();
    let raider = r.ship(r.ship_id("raider").expect("a class"));
    let tug = r.ship(r.ship_id("tug").expect("a class"));
    assert!(can(&r, raider, Order::Attack, None).is_ok());
    assert!(can(&r, raider, Order::StealCargo, None).expect_err("no tractor").contains("tractor"));
    assert!(can(&r, tug, Order::StealCargo, None).is_ok());
    // These test rules have no table, so only a behaviour of one's own docks.
    assert!(can(&r, raider, Order::Dock, None).is_err());
    assert!(can(&r, raider, Order::Dock, Some("visit")).is_ok());
}

#[test]
fn a_line_added_by_a_page_is_written_plainly() {
    let node = yaml::parse("{class: raider}").expect("valid");
    let mut line = Line::new(Order::Dock);
    line.of = vec!["base".into()];
    let back = write(&node, &[line]);
    let orders = back.get("orders").and_then(Node::as_seq).expect("written");
    assert_eq!(orders[0].get("do").and_then(Node::as_str), Some("dock"));
    assert_eq!(orders[0].get("of").and_then(Node::as_str), Some("base"));
}
