//! All In with the default campaign's own data: the Regent leaves when the Citadel's shields fall
//! and not before, nothing stops him, and only then can the Citadel be destroyed.

use super::tests::{battle, content, hold_fire, members};
use super::*;
use crate::mission::MissionRun;
use crate::sim::ShipId;

const DEFENDERS: [&str; 4] = ["carrier", "frigates", "saucers", "sentinels"];

fn start(level: &str) -> (Content, World, MissionRun) {
    let c = content(level);
    let (w, run) = battle(&c, "all_in");
    (c, w, run)
}

/// Plays on for `seconds` with the player kept alive and nobody shooting.
fn quiet(w: &mut World, run: &mut MissionRun, seconds: f64, mut each: impl FnMut(&mut World, &MissionRun)) {
    let end = w.time + seconds;
    while w.time < end && run.debrief.is_none() {
        if let Some(p) = w.get_mut(run.player) {
            p.hull = 1e9;
        }
        hold_fire(w);
        w.step();
        run.update(w);
        each(w, run);
    }
}

fn drop_shields(w: &mut World, id: ShipId) {
    if let Some(s) = w.get_mut(id) {
        (s.shield_fore, s.shield_aft) = (0.0, 0.0);
    }
}

fn arrived(run: &MissionRun, role: &str) -> bool {
    !members(run, role).is_empty()
}

/// With the shields up he stays at home. They fall, his ship comes, the shuttle crosses over
/// whatever is thrown at it, and some ten seconds after it has docked both are gone.
#[test]
fn the_regent_leaves_when_the_shields_fall() {
    let (_, mut w, mut run) = start("ranger");
    quiet(&mut w, &mut run, 40.0, |_, _| {});
    assert!(!arrived(&run, "regent_ship"), "too early");
    let (citadel, shuttle) = (members(&run, "citadel")[0], members(&run, "regent_shuttle")[0]);
    assert_eq!(w.get(shuttle).unwrap().hold.map(|h| h.by), Some(citadel), "moored at the quay");

    let (fell, mut aboard, mut gone) = (w.time, None, None);
    let mut nearest_tug = f32::MAX;
    quiet(&mut w, &mut run, 150.0, |w, run| {
        drop_shields(w, citadel);
        if gone.is_some() {
            return;
        }
        // Everybody shoots at the shuttle and at the base as hard as can be.
        for id in [shuttle, citadel] {
            if w.get(id).is_some() {
                let at = w.get(id).unwrap().position + glam::Vec3::Z;
                crate::sim::combat::apply_damage(w, id, 400.0, at);
            }
        }
        let Some(&ship) = members(run, "regent_ship").first() else { return };
        if w.get(shuttle).is_some_and(|s| s.hold.is_some_and(|h| h.by == ship)) {
            aboard = aboard.or(Some(w.time));
        }
        if aboard.is_none() {
            let at = w.get(shuttle).expect("it cannot be stopped").position;
            let tugs =
                members(run, "pirate_tugs").into_iter().filter_map(|t| w.get(t)).map(|t| t.position.distance(at));
            nearest_tug = tugs.fold(nearest_tug, f32::min);
        }
        if w.get(ship).is_none() {
            gone = gone.or(Some(w.time));
        }
    });
    let (aboard, gone) = (aboard.expect("it docks"), gone.expect("they jump"));
    assert!(aboard - fell < 90.0, "{}", aboard - fell);
    assert!((9.0..14.0).contains(&(gone - aboard)), "{}", gone - aboard);
    assert!(nearest_tug > 2000.0, "the pirates are too far away: {nearest_tug}");
    let away = |id: ShipId| w.ships[id.index as usize].departed;
    assert!(away(shuttle), "the ship takes its shuttle along");
    assert!(w.get(citadel).is_some(), "the Citadel stood until he was away");
}

/// The Citadel alone does not win the battle, nor does its fleet: both have to go.
#[test]
fn the_citadel_and_its_defenders_have_to_go() {
    let (_, mut w, mut run) = start("cadet");
    let citadel = members(&run, "citadel")[0];
    quiet(&mut w, &mut run, 150.0, |w, _| drop_shields(w, citadel));
    w.get_mut(citadel).expect("still there").alive = false;
    quiet(&mut w, &mut run, 5.0, |_, _| {});
    assert!(run.debrief.is_none(), "its fleet is still there");
    for role in DEFENDERS {
        for id in members(&run, role) {
            if let Some(s) = w.get_mut(id) {
                s.alive = false;
            }
        }
    }
    quiet(&mut w, &mut run, 12.0, |_, _| {});
    assert_eq!(run.debrief.as_ref().map(|d| d.result.as_str()), Some("win"));
}

/// The allies fight the Dominion, and neither each other nor the Guard.
#[test]
fn three_fleets_on_one_side() {
    let (_, w, run) = start("ranger");
    let faction = |role: &str| w.get(members(&run, role)[0]).unwrap().faction;
    let guard = w.get(run.player).unwrap().faction;
    let allies = ["senate_carrier", "senate_frigates", "senate_wing", "pirate_frigates", "rods", "heavy_rods"];
    for a in allies {
        assert!(!w.rules.hostile(guard, faction(a)), "{a}");
        assert!(w.rules.hostile(faction(a), faction("carrier")), "{a}");
    }
    assert_eq!(members(&run, "senate_wing").len(), 2);
    assert_eq!((members(&run, "rods").len(), members(&run, "heavy_rods").len()), (3, 3));
    assert_eq!((members(&run, "senate_frigates").len(), members(&run, "pirate_frigates").len()), (2, 2));
}
