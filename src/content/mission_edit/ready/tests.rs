//! Tests of the proposals and the journey times, in the made-up war of the offers' tests.

use super::*;
use crate::content::offers::tests::sound;
use crate::formats::yaml;

/// What is proposed for a mission with these keys: `(key, value)` and the reasons.
fn proposed(more: &str) -> (Vec<(String, String)>, String) {
    let text = format!("missions:\n  x: {{name: X, briefing: B, player: {{class: choose}}, {more}}}\n");
    let (rules, _) = sound(&[&text]);
    let all = suggest(&rules, "x");
    let why = all.iter().map(|s| format!("{}\n", s.why)).collect();
    (all.into_iter().map(|s| (s.key, s.value)).collect(), why)
}

fn pair(key: &str, value: &str) -> (String, String) {
    (key.into(), value.into())
}

#[test]
fn the_gun_that_suits_the_toughest_enemy_to_be_beaten() {
    // 1600 points: 160 hits of the popgun, 40 of the ray, 18 of the beam.
    let (all, why) =
        proposed("roles: {foe: {class: saucer}, bait: {class: drone}}, objectives: {win: destroyed_all(foe)}");
    assert_eq!(all, [pair("research", "rays")]);
    // 1200 units of work at 10 an hour are 5 days.
    assert!(why.contains("falls to 40 hits") && why.contains("day 5 at the earliest"), "{why}");
    // What need not be beaten does not count, and a gun that is there from the start needs nothing.
    let (all, _) =
        proposed("roles: {foe: {class: saucer}, bait: {class: drone}}, objectives: {win: destroyed_all(bait)}");
    assert!(all.is_empty(), "{all:?}");
    let (all, _) = proposed("roles: {foe: {class: saucer}}, objectives: {win: time > 60s and not destroyed_all(foe)}");
    assert!(all.is_empty(), "{all:?}");
}

#[test]
fn a_gun_that_disables_where_something_is_to_be_stopped() {
    for goal in ["disabled(foe) >= 1", "captured_any(foe)", "inspected(foe) >= 1"] {
        let (all, why) = proposed(&format!(
            "roles: {{foe: {{class: drone, inspect: {{disabled: yes}}}}}}, objectives: {{win: '{goal}'}}"
        ));
        assert_eq!(all, [pair("research", "beams")], "{goal}");
        // Rays come first: 3600 units.
        assert!(why.contains("'foe' has to be disabled") && why.contains("day 15"), "{why}");
    }
    // Looking at it from outside needs no such gun, nor does one that gives up.
    let (all, _) =
        proposed("roles: {foe: {class: drone, inspect: {range: 400m}}}, objectives: {win: inspected(foe) >= 1}");
    assert!(all.is_empty(), "{all:?}");
}

#[test]
fn the_missile_it_needs_with_its_research() {
    let (all, why) = proposed(
        "needs: {missile: big_one, text: Bring it}, roles: {foe: {class: drone}}, objectives: {win: destroyed_all(foe)}",
    );
    assert_eq!(all, [pair("items", "big_one"), pair("research", "bombs")]);
    assert!(why.contains("somebody has to carry"), "{why}");
}

#[test]
fn an_unknown_mission_or_a_game_without_a_campaign_has_no_proposals() {
    let (mut rules, _) = sound(&[]);
    assert!(suggest(&rules, "nothing").is_empty());
    assert!(suggest(&rules, "old_battle").is_empty());
    rules.strategy = None;
    assert!(suggest(&rules, "old_battle").is_empty());
}

#[test]
fn how_long_the_enemy_and_the_fighters_take() {
    let (rules, _) = sound(&[]);
    let time = |text: &str| journey(&rules, &yaml::parse(text).unwrap());
    // The stars are 1000 apart. The darts fly 500 an hour; the tug is faster, but no fighter.
    let j = time("{to: base, from: e, speed: 200}").unwrap();
    assert_eq!((j.shortest, j.longest, j.fighters), (20.0, 20.0, Some([0.0, 0.0])));
    let j = time("{to: d, jumps: 2, speed: 100}").unwrap();
    assert_eq!((j.shortest, j.longest, j.fighters), (20.0, 20.0, Some([6.0, 6.0])), "from b");
    // Two lanes from c lie d's far side and f; home is a base.
    let j = time("{to: c, jumps: 2, speed: 100}").unwrap();
    assert_eq!((j.shortest, j.longest), (20.0, 20.0));
    // More lanes than there are: from the farthest.
    assert_eq!(time("{to: base, jumps: 9, speed: 100}").unwrap().shortest, 40.0);
    assert_eq!(time("{to: base, speed: 100}").unwrap().shortest, 40.0, "from far away");
    // A kind of place, a faction, and a star nobody gets to.
    assert_eq!(time("{to: science_station, from: saucers, speed: 100}").unwrap().shortest, 40.0);
    assert!(time("{to: lost, from: e}").is_none());
    let j = time("{to: system, from: e, speed: 100}").unwrap();
    assert_eq!((j.shortest, j.longest, j.fighters), (10.0, 40.0, Some([0.0, 8.0])));
}
