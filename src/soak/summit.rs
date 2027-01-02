//! The Summit with the default campaign's own data: the delegates' five minutes, who fights
//! whom, and the guests nobody asked, who take no side unless the player makes them.

use super::tests::{battle, content, hold_fire, members};
use super::*;
use crate::mission::MissionRun;
use crate::sim::ShipId;

const PARTIES: [&str; 3] = ["senators", "directors", "captains"];
const VISITORS: [&str; 3] = ["great_wedge", "triangle", "wedge"];
const DOMINION: [&str; 8] =
    ["carrier", "frigates", "dreadnought", "saucers", "catchers", "senate_tugs", "company_tugs", "pirate_tugs"];

fn start(level: &str) -> (Content, World, MissionRun) {
    let c = content(level);
    let (w, run) = battle(&c, "the_summit");
    (c, w, run)
}

/// Plays on until `time` with the player kept alive; nobody shoots if `quiet`.
fn play(w: &mut World, run: &mut MissionRun, time: f64, quiet: bool, mut each: impl FnMut(&mut World, &MissionRun)) {
    while w.time < time && run.debrief.is_none() {
        if quiet {
            hold_fire(w);
        }
        if let Some(p) = w.get_mut(run.player) {
            p.hull = 1e9;
        }
        w.step();
        run.update(w);
        each(w, run);
    }
}

/// All the delegates' shuttles.
fn shuttles(run: &MissionRun) -> Vec<ShipId> {
    PARTIES.iter().flat_map(|r| members(run, r)).collect()
}

/// Removes ships from the battle: shot down, or `departed`.
fn remove(w: &mut World, ids: &[ShipId], departed: bool) {
    for id in ids {
        if let Some(s) = w.get_mut(*id) {
            (s.alive, s.departed) = (false, departed);
        }
    }
}

#[test]
fn everything_happens_at_its_time() {
    let (_, mut w, mut run) = start("ranger");
    let station = members(&run, "station")[0];
    let boats = shuttles(&run);
    assert_eq!(boats.len(), 6, "two of each party");
    let berths: Vec<_> = boats.iter().map(|b| w.get(*b).unwrap().position).collect();
    assert!(boats.iter().all(|b| w.get(*b).unwrap().hold.is_some_and(|h| h.by == station)));
    // Nobody lies in anybody's berth.
    for (i, a) in berths.iter().enumerate() {
        assert!(berths[i + 1..].iter().all(|b| a.distance(*b) > 60.0));
    }
    let mut seen: Vec<(&str, f64)> = Vec::new();
    let mut left = Vec::new();
    play(&mut w, &mut run, 420.0, true, |w, run| {
        for r in DOMINION.iter().chain(&VISITORS) {
            if !seen.iter().any(|(s, _)| s == r) && !members(run, r).is_empty() {
                seen.push((r, w.time));
            }
        }
        for (b, at) in boats.iter().zip(&berths) {
            // (Cast off: more than a ship's length from the berth.)
            let away = w.get(*b).is_none_or(|s| s.position.distance(*at) > 60.0);
            if away && !left.iter().any(|(x, _)| x == b) {
                left.push((*b, w.time));
            }
        }
    });
    let at = |r: &str| seen.iter().find(|(s, _)| *s == r).unwrap_or_else(|| panic!("{r} never came: {seen:?}")).1;
    for r in ["carrier", "frigates", "dreadnought", "saucers"] {
        assert!((44.0..47.0).contains(&at(r)), "{r} {}", at(r));
    }
    for r in VISITORS {
        assert!((179.0..182.0).contains(&at(r)), "{r} {}", at(r));
    }
    for r in ["senate_tugs", "company_tugs", "pirate_tugs"] {
        assert!((290.0..320.0).contains(&at(r)), "{r} {}", at(r));
        assert_eq!(members(&run, r).len(), 2, "one for each shuttle");
    }
    assert_eq!(left.len(), 6, "{left:?}");
    assert!(left.iter().all(|(_, t)| (299.0..325.0).contains(t)), "{left:?}");
    assert_eq!([members(&run, "frigates").len(), members(&run, "senate_frigates").len()], [2, 2]);
}

/// Left alone they look, come no nearer than they must, and go: slowly, and then altogether.
#[test]
fn the_visitors_look_in_and_go_again() {
    let (_, mut w, mut run) = start("ranger");
    let station = members(&run, "station")[0];
    let at = w.get(station).unwrap().position;
    let (mut nearest, mut last) = (f32::MAX, 0.0);
    // The way they go between leaving and jumping, in metres, and how many ticks that takes.
    let (mut way, mut ticks) = (0.0, 0);
    play(&mut w, &mut run, 420.0, true, |w, run| {
        let me = w.get(run.player).unwrap().faction;
        for v in VISITORS.iter().flat_map(|r| members(run, r)) {
            let Some(s) = w.get(v) else { continue };
            assert!(!w.rules.hostile(me, s.faction) && s.target.is_none(), "they are nobody's enemy");
            nearest = nearest.min(s.position.distance(at));
            last = w.time;
            if (236.0..295.0).contains(&w.time) {
                way += s.velocity.length() * crate::sim::TICK;
                ticks += 1;
            }
        }
    });
    assert!((700.0..2000.0).contains(&nearest), "{nearest}");
    assert!((300.0..360.0).contains(&last), "gone at {last}");
    let speed = way / (ticks as f32 * crate::sim::TICK);
    assert!((30.0..120.0).contains(&speed), "{speed}: no hurry");
}

/// They mind the player's shots only. The Dominion, whose gunners are not perfect either, and the
/// player's own wingmen may graze them.
#[test]
fn whoever_shoots_at_the_visitors_finds_out() {
    for guilty in [false, true] {
        let (_, mut w, mut run) = start("cadet");
        play(&mut w, &mut run, 200.0, true, |_, _| {});
        let prey = members(&run, "great_wedge")[0];
        let by = if guilty { run.player } else { members(&run, "wing")[0] };
        w.trespasses.push((by, prey, 200.0));
        play(&mut w, &mut run, 203.0, true, |_, _| {});
        let me = w.get(run.player).unwrap().faction;
        for v in VISITORS.iter().flat_map(|r| members(&run, r)) {
            let s = w.get(v).unwrap();
            assert_eq!(w.rules.hostile(s.faction, me), guilty);
            // The Guard's quarrel is not the Senate's.
            let senate = w.get(members(&run, "senate_carrier")[0]).unwrap().faction;
            assert!(!w.rules.hostile(s.faction, senate));
        }
    }
}

/// The big ships keep to each other, and the pirates go for the dreadnought.
#[test]
fn everybody_knows_whom_to_fight() {
    let (_, mut w, mut run) = start("ranger");
    let mut aims: std::collections::BTreeMap<(&str, &str), usize> = Default::default();
    play(&mut w, &mut run, 180.0, false, |w, run| {
        for r in ["senate_carrier", "senate_frigates", "rods"] {
            // (The big ships' guns aim for themselves: each is a craft of its own, mounted on her.)
            let crew = members(run, r);
            let aboard = |s: &crate::sim::Ship| s.mount.is_some_and(|(h, _, _)| crew.contains(&h));
            let guns = w.ships.iter().filter(|s| s.alive && aboard(s));
            for s in crew.iter().filter_map(|m| w.get(*m)).chain(guns) {
                let Some(t) = s.target else { continue };
                let hub = w.get(t).and_then(|t| t.mount).map_or(t, |(h, _, _)| h);
                let of = DOMINION.iter().find(|d| members(run, d).contains(&hub)).copied().unwrap_or("else");
                *aims.entry((r, of)).or_default() += 1;
            }
        }
    });
    // (The guns shoot at saucers too, whenever no ship of their own size is in reach.)
    let big = |of: &str| of != "saucers" && of != "else";
    let most =
        |r: &str| aims.iter().filter(|((a, of), _)| *a == r && big(of)).max_by_key(|(_, n)| **n).map(|((_, d), _)| *d);
    assert_eq!(most("senate_carrier"), Some("carrier"), "{aims:?}");
    assert_eq!(most("senate_frigates"), Some("frigates"), "{aims:?}");
    assert_eq!(most("rods"), Some("dreadnought"), "{aims:?}");
}

/// A treaty needs the signatures of all three.
#[test]
fn one_shuttle_of_each_party_makes_a_treaty() {
    // Everybody away but one of each party: won. A whole party lost, or the station: not.
    for (lost, station, result) in [(vec![0, 2, 4], false, "win"), (vec![4, 5], false, "lose"), (vec![], true, "lose")]
    {
        let (_, mut w, mut run) = start("cadet");
        play(&mut w, &mut run, 10.0, true, |_, _| {});
        let boats = shuttles(&run);
        let dead: Vec<_> = lost.iter().map(|&i| boats[i]).collect();
        remove(&mut w, &dead, false);
        if station {
            remove(&mut w, &members(&run, "station"), false);
        } else {
            let home: Vec<_> = boats.iter().filter(|b| !dead.contains(b)).copied().collect();
            remove(&mut w, &home, true);
        }
        play(&mut w, &mut run, 12.0, true, |_, _| {});
        assert_eq!(run.debrief.as_ref().map(|d| d.result.as_str()), Some(result), "{lost:?}");
    }
}

/// Lost, it is offered once more; won, the treaty pays and the finale comes next.
#[test]
fn the_story_puts_it_between_gateway_and_the_finale() {
    let c = content("cadet");
    let def = c.rules.strategy.as_ref().unwrap();
    let steps: Vec<_> = def.story.arcs[0].steps.iter().map(|&e| def.story.events[e].id.as_str()).collect();
    assert_eq!(steps[steps.len() - 4..], ["gateway", "summit", "all_in", "ch12"]);
    // Concordia is on the map from the first day, on the orbit of the fourth planet.
    let gate = def.map.systems.iter().find(|s| s.id == "coppersmith").unwrap();
    let mark = &gate.landmarks[0];
    assert!(mark.name.starts_with("Concordia") && mark.orbit == 4);
}
