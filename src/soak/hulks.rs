//! The race for a disabled capital ship (`claim:`) with the default campaign's own data: every way
//! it can end, each from the first tick to the debriefing.

use super::tests::{content, hold_fire, members};
use super::*;
use crate::mission::{ClaimEnd, MissionRun};
use crate::sim::ShipId;

/// Battle `mission` with `tugs` grapplers outside, and none of the roles in `without`.
fn race(c: &Content, mission: &str, tugs: usize, without: &[&str]) -> (World, MissionRun) {
    let crews: Vec<_> = (0..tugs).map(|k| ("guard_grappler".to_string(), format!("Hook {}", k + 1), 1.0)).collect();
    let mut def = c.rules.missions.iter().find(|m| m.id == mission).unwrap().with_grapplers(&crews);
    for r in def.roles.iter_mut().filter(|r| without.contains(&r.name.as_str())) {
        r.count = (0, 0);
    }
    // (No mines: what they hit is chance, and not what is asked here.)
    def.hazards.minefields.clear();
    let (mut w, run) =
        MissionRun::start(&def, Arc::new(c.rules.clone()), Arc::new(collision_shapes(c)), c.rules.ship_id("meteor"))
            .unwrap();
    drive(&mut w, run.player, SoakPilot::Passive);
    (w, run)
}

/// Runs the battle without a shot fired until it is decided or `seconds` have gone by, `each`
/// seeing every tick. The player looks on.
fn watch(w: &mut World, run: &mut MissionRun, seconds: f64, mut each: impl FnMut(&mut World, &MissionRun)) {
    while w.time < seconds && run.debrief.is_none() {
        hold_fire(w);
        w.get_mut(run.player).unwrap().hull = 1e9;
        each(w, run);
        w.step();
        run.update(w);
    }
}

/// Shoots down whoever of `roles` is there.
fn shoot(w: &mut World, run: &MissionRun, roles: &[&str]) {
    for id in roles.iter().flat_map(|r| members(run, r)) {
        if w.get(id).is_some() {
            crate::sim::combat::blow_up(w, id);
        }
    }
}

fn hulk(run: &MissionRun) -> ShipId {
    members(run, "hulk")[0]
}

/// The result, and who has the ship.
fn end(run: &MissionRun) -> (String, ClaimEnd) {
    let d = run.debrief.as_ref().expect("the battle is not over");
    (d.result.clone(), d.claim.as_ref().unwrap().end)
}

const THEIRS: [&str; 3] = ["dominion_rescue", "dominion_shuttles", "dominion_tugs"];
/// Everybody who would chase the crews about.
const FIGHTERS: [&str; 3] = ["robots", "saucers", "comets"];

#[test]
fn one_visit_of_the_rescue_ship_brings_her_home() {
    let c = content("ranger");
    let (mut w, mut run) = race(&c, "hulk_frigate", 0, &FIGHTERS);
    let ours = w.ships[run.player.index as usize].faction;
    assert!(w.get(hulk(&run)).is_some_and(|s| s.disabled && s.faction != ours && s.shield_max == 0.0));
    let mut came = Vec::new();
    watch(&mut w, &mut run, 400.0, |w, run| {
        shoot(w, run, &THEIRS);
        // She is taken over and repaired in the same moment.
        let s = &w.ships[hulk(run).index as usize];
        assert!(!s.alive || (s.faction == ours) != s.disabled);
        came = members(run, "guard_shuttles");
    });
    assert_eq!(end(&run), ("win".into(), ClaimEnd::Ours));
    assert!(came.is_empty(), "no shuttles while there is a rescue ship");
    let report = run.debrief.as_ref().unwrap().claim.as_ref().unwrap();
    assert!(report.class == "dominion_frigate" && (0.3..0.5).contains(&report.hull), "{report:?}");
}

#[test]
fn without_a_rescue_ship_it_takes_two_shuttles() {
    let c = content("ranger");
    let without = ["robots", "saucers", "comets", "guard_rescue"];
    let (mut w, mut run) = race(&c, "hulk_carrier", 0, &without);
    let ours = w.ships[run.player.index as usize].faction;
    // (Nobody is in a hurry to blow her up.)
    Arc::make_mut(&mut run.def).claim.as_mut().unwrap().fuse = 600.0;
    let (mut held, mut docked) = (0, Vec::new());
    watch(&mut w, &mut run, 500.0, |w, run| {
        shoot(w, run, &THEIRS);
        // One after the other, so that the time between the two visits can be seen.
        if let Some(&second) = members(run, "guard_shuttles").get(1).filter(|_| held < 600) {
            let s = w.get_mut(second).unwrap();
            s.velocity = glam::Vec3::ZERO;
        }
        let third = members(run, "guard_shuttles").get(2).copied();
        third.into_iter().for_each(|m| crate::sim::combat::blow_up(w, m));
        let s = &w.ships[hulk(run).index as usize];
        held += usize::from(s.alive && s.faction == ours && s.disabled);
        let done = |m: &ShipId| matches!(&w.ships[m.index as usize].pilot, crate::sim::Pilot::Ai(a) if a.docked);
        docked = members(run, "guard_shuttles").into_iter().filter(|m| done(m)).collect();
    });
    assert_eq!(end(&run), ("win".into(), ClaimEnd::Ours));
    assert!(held >= 600, "the first visit only takes her over: {held}");
    assert_eq!(docked.len(), 2);
}

/// Nobody else is left: two grapplers for a frigate, three for a carrier, and one fewer is not
/// enough.
#[test]
fn grapplers_drag_her_out_together() {
    let c = content("ranger");
    let without = ["robots", "saucers", "comets", "guard_rescue", "guard_shuttles"];
    for (mission, need) in [("hulk_frigate", 2), ("hulk_carrier", 3)] {
        let (mut w, mut run) = race(&c, mission, need, &without);
        let mut at_once = 0;
        watch(&mut w, &mut run, 800.0, |w, run| {
            shoot(w, run, &THEIRS);
            let pulling = w.ships.iter().filter(|s| s.alive && s.towing == Some(hulk(run))).count();
            at_once = at_once.max(pulling);
        });
        assert_eq!((end(&run), at_once), (("win".into(), ClaimEnd::Ours), need), "{mission}");
        assert!(run.grapplers(&w).iter().all(|g| g.is_some()), "{mission}");

        let (mut w, mut run) = race(&c, mission, need - 1, &without);
        watch(&mut w, &mut run, 800.0, |w, run| shoot(w, run, &THEIRS));
        assert_eq!(end(&run), ("win".into(), ClaimEnd::Destroyed), "{mission} with one too few");
    }
}

#[test]
fn whoever_gets_her_flying_first_has_her() {
    let c = content("ranger");
    // Nobody stops the Dominion, or the Black Comet.
    for (mission, rest) in [("hulk_frigate", "comet_shuttles"), ("hulk_frigate_pirates", "dominion_shuttles")] {
        let none = [FIGHTERS[0], FIGHTERS[1], FIGHTERS[2], "guard_rescue", "guard_shuttles", rest, "dominion_tugs"];
        let (mut w, mut run) = race(&c, mission, 0, &none);
        // (With no crews of its own the Dominion would give her up at once.)
        if rest == "dominion_shuttles" {
            let i = run.def.roles.iter().position(|r| r.name == "dominion_tugs").unwrap();
            Arc::make_mut(&mut run.def).roles[i].count = (1, 1);
        }
        watch(&mut w, &mut run, 500.0, |_, _| {});
        assert_eq!(end(&run), ("lose".into(), ClaimEnd::Theirs), "{mission}");
    }
}

/// Once she flies for somebody else she can be stopped again, and then the race goes on.
#[test]
fn stopped_again_she_can_be_taken_back() {
    let c = content("ranger");
    let without = ["robots", "saucers", "comets", "guard_rescue"];
    let (mut w, mut run) = race(&c, "hulk_frigate", 0, &without);
    let theirs = w.ships[hulk(&run).index as usize].faction;
    let mut stopped = false;
    watch(&mut w, &mut run, 600.0, |w, run| {
        let id = hulk(run);
        let flies = w.get(id).is_some_and(|s| !s.disabled && s.faction == theirs);
        if flies && !stopped {
            let engines = w.get(id).unwrap().system(crate::content::equipment::SystemKind::Engines).unwrap().0;
            let s = w.get_mut(id).unwrap();
            s.systems[engines].set_hp(0.0);
            s.systems.iter_mut().for_each(|x| {
                if x.kind == crate::content::equipment::SystemKind::Manoeuvring {
                    x.set_hp(0.0);
                }
            });
            stopped = true;
        }
        // (The Guard's crews wait for that.)
        for m in members(run, "guard_shuttles") {
            if let Some(s) = w.get_mut(m).filter(|_| !stopped) {
                s.yielded = true;
                s.velocity = glam::Vec3::ZERO;
            } else if let Some(s) = w.get_mut(m) {
                s.yielded = false;
            }
        }
        if stopped {
            shoot(w, run, &THEIRS);
        }
    });
    assert!(stopped, "the Dominion never got her going");
    assert_eq!(end(&run), ("win".into(), ClaimEnd::Ours));
}

/// With nobody left to send her crew goes to the pods and she blows up; the player's grapplers
/// pick up one pod each, and nobody gets a kill for a pod.
#[test]
fn given_up_she_blows_up_and_her_pods_make_for_the_jump_point() {
    let c = content("ranger");
    let none = ["robots", "saucers", "comets", "guard_rescue", "guard_shuttles"];
    let (mut w, mut run) = race(&c, "hulk_carrier", 2, &none);
    let mut lost = false;
    watch(&mut w, &mut run, 800.0, |w, run| {
        shoot(w, run, &THEIRS);
        if let Some(&pod) = members(run, "pods").first().filter(|_| !lost) {
            crate::sim::combat::blow_up(w, pod);
            lost = true;
        }
    });
    let pods = members(&run, "pods");
    assert_eq!((end(&run), pods.len()), (("win".into(), ClaimEnd::Destroyed), 3));
    // (Out already, or in tow when the last one was away.)
    let caught = run.taken.iter().chain(&run.prizes(&w)).filter(|m| pods.contains(m)).count();
    let crews =
        THEIRS.iter().map(|r| members(&run, r).len() as u32).sum::<u32>() + members(&run, "minelayer").len() as u32;
    assert_eq!(caught, 2, "one for each grappler");
    assert!(run.kills() <= crews + 1, "the pod is nobody's kill: {} of {crews}", run.kills());
}

#[test]
fn our_own_ship_is_blown_up_rather_than_handed_over() {
    let c = content("ranger");
    let none = ["robots", "saucers", "comets", "dominion_rescue", "dominion_shuttles"];
    let (mut w, mut run) = race(&c, "hulk_own", 0, &none);
    watch(&mut w, &mut run, 800.0, |w, run| shoot(w, run, &["guard_rescue", "guard_shuttles", "dominion_tugs"]));
    assert_eq!(end(&run), ("lose".into(), ClaimEnd::Destroyed));
    let d = run.debrief.as_ref().unwrap();
    let told = d.optional.iter().find(|(t, _)| t.contains("4 of 4"));
    assert!(told.is_some_and(|(_, met)| *met), "every pod got away: {:?}", d.optional);
    assert!(d.campaign.iter().any(|a| a == "money(40000)"), "{:?}", d.campaign);
}

/// The pirates on our side, and the pirates on their own.
#[test]
fn the_black_comet_is_friend_or_rival() {
    let c = content("cadet");
    let hostile = |mission: &str| {
        let (mut w, mut run) = race(&c, mission, 0, &["robots", "saucers"]);
        while w.time < 90.0 {
            hold_fire(&mut w);
            w.get_mut(run.player).unwrap().hull = 1e9;
            w.step();
            run.update(&mut w);
        }
        let comet = members(&run, "comets")[0];
        w.rules.hostile(w.ships[run.player.index as usize].faction, w.ships[comet.index as usize].faction)
    };
    for ship in ["frigate", "carrier", "dreadnought", "own"] {
        assert!(hostile(&format!("hulk_{ship}_pirates")), "{ship}");
        assert!(!hostile(&format!("hulk_{ship}_helped")), "{ship}");
    }
}
