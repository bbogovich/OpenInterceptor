//! The Battle of Gateway with the default campaign's own data: its clock, what cannot be
//! prevented, what follows the shot, and how it is told afterwards.
//!
//! These tests hold the promises the mission makes to whoever plays it; the numbers they check
//! are those of `missions/chapters.yaml` and `rules/gateway.yaml`.

use super::tests::{battle, content, hold_fire, members, says};
use super::*;
use crate::mission::MissionRun;
use crate::sim::{combat, ShipId};

const BATTLE: &str = "battle_of_gateway";
/// Everybody the Dominion sends, but for the ring.
const DOMINION: [&str; 10] =
    ["wardens", "carrier", "frigates", "dreadnought", "scholar", "train", "raiders", "robots", "catchers", "grapplers"];

/// The battle at `level`, with the player's craft out of it and hard to kill.
fn start(level: &str) -> (Content, World, MissionRun) {
    let c = content(level);
    let (mut w, run) = battle(&c, BATTLE);
    w.get_mut(run.player).unwrap().hull = 1e9;
    (c, w, run)
}

/// Plays on until `time`, nobody shooting; `each` sees every tick after it.
fn quiet(w: &mut World, run: &mut MissionRun, time: f64, mut each: impl FnMut(&mut World, &MissionRun)) {
    while w.time < time && run.debrief.is_none() {
        hold_fire(w);
        w.step();
        run.update(w);
        each(w, run);
    }
}

fn remove(w: &mut World, ids: Vec<ShipId>, departed: bool) {
    for id in ids {
        if let Some(s) = w.get_mut(id) {
            (s.alive, s.departed) = (false, departed);
        }
    }
}

/// The share of its full hull ship `id` has left.
fn hull(w: &World, id: ShipId) -> f32 {
    let s = w.get(id).unwrap();
    s.hull / w.rules.ship(s.class).hull
}

/// The developer's timetable, in seconds of the battle.
#[test]
fn everything_happens_at_its_time() {
    let (_, mut w, mut run) = start("ranger");
    let mut seen: Vec<(String, f64)> = Vec::new();
    let mut looks = Vec::new();
    quiet(&mut w, &mut run, 235.0, |w, run| {
        let mut note = |what: &str, holds: bool| {
            if holds && !seen.iter().any(|(s, _)| s == what) {
                seen.push((what.into(), w.time));
            }
        };
        let early = ["carrier", "frigates", "scholar", "raiders", "robots", "shuttles", "ring", "wardens"];
        for r in
            early.into_iter().chain(["patrols", "rods", "pirate_frigates", "boats", "senate_escort", "senate_carrier"])
        {
            note(r, !members(run, r).is_empty());
        }
        if w.time < 61.0 && !members(run, "ring").is_empty() {
            let at = w.get(members(run, "ring")[0]).unwrap().position;
            assert!(w.jump_point_at(at).is_some(), "it comes by a jump point");
        }
        note("shot", w.superweapons.iter().any(|c| c.shot.is_some()));
        for ring in ["outer", "middle", "inner"] {
            let id = members(run, &format!("coil_{ring}"))[0];
            note(&format!("{ring} ring gone"), w.get(id).is_none());
        }
        note("gate closed", w.portals[0].closed.is_some());
        note("station gone", w.get(members(run, "station")[0]).is_none());
        note("broken", members(run, "ring").iter().any(|r| w.get(*r).is_some_and(|s| s.burnt_out)));
        for c in &w.superweapons {
            let gun = w.rules.ship(w.get(c.firer).unwrap().class).superweapon.as_ref().unwrap();
            if let Some((stage, _)) = gun.stage_at(c.clock) {
                if looks.last().is_none_or(|(l, _)| *l != stage.look) {
                    looks.push((stage.look, w.time));
                }
            }
        }
    });
    let at = |what: &str| seen.iter().find(|(s, _)| s == what).unwrap_or_else(|| panic!("{what}: never")).1;
    let near =
        |what: &str, time: f64| assert!((at(what) - time).abs() < 0.6, "{what} at {:.1} s, not {time}", at(what));
    for r in ["carrier", "frigates", "scholar", "raiders", "robots"] {
        near(r, 15.0);
    }
    near("shuttles", 20.0);
    near("ring", 60.0);
    near("wardens", 60.0);
    near("patrols", 180.0);
    near("senate_escort", 176.0);
    near("senate_carrier", 180.0);
    // The pirates come 20 s after the ring, into a fight that is well under way.
    near("rods", 80.0);
    near("pirate_frigates", 80.0);
    near("boats", 88.0);
    // Nobody has shot at the gate's rings: the hum brings them down, each at its latest.
    near("outer ring gone", 130.0);
    near("middle ring gone", 180.0);
    near("inner ring gone", 225.0);
    near("gate closed", 225.0);
    near("shot", 225.0);
    near("station gone", 226.5);
    near("broken", 229.0);
    use crate::content::superweapon::StageLook::{Burning, None as Dark, Sparking};
    let times: Vec<_> = looks.iter().map(|(l, t)| (*l, t.round())).collect();
    assert_eq!(times, [(Dark, 60.0), (Burning, 70.0), (Sparking, 120.0)]);
    assert_eq!(members(&run, "frigates").len(), 3);
    // One of each of the pirates' craft, of the saucers and of the Senate's rockets.
    let flown = |role: &str| {
        let of = |m: &ShipId| w.rules.ship(w.ships[m.index as usize].class).id.as_str();
        members(&run, role).iter().map(of).collect::<std::collections::BTreeSet<_>>().len()
    };
    assert_eq!(["rods", "boats", "raiders", "robots", "patrols", "train"].map(flown), [5, 3, 4, 2, 3, 3]);
    assert_eq!(members(&run, "shuttles").len(), 10);
    // The ring has come to within a mile of the station, and faces it with its mouth.
    let ring = w.get(members(&run, "ring")[0]).unwrap();
    let station = w.ships[members(&run, "station")[0].index as usize].position;
    let gap = station.distance(ring.position);
    assert!((gap - 1500.0).abs() < 20.0, "{gap}");
    assert!(ring.forward().dot((station - ring.position).normalize()) > 0.99);
}

/// Whatever is fired at them, by however many: before the shot neither falls. What the ring loses
/// shows, and afterwards nothing protects it any more.
#[test]
fn neither_station_nor_ring_can_be_destroyed_before_the_shot() {
    use crate::content::rules::DamageMode::{BypassShields, Enveloping, Normal, Permeator};
    for level in ["cadet", "space_ace"] {
        let (_, mut w, mut run) = start(level);
        let station = members(&run, "station")[0];
        let mut lowest: f32 = 1.0;
        quiet(&mut w, &mut run, 209.9, |w, run| {
            for id in members(run, "ring").into_iter().chain([station]) {
                let at = w.get(id).expect("still there").position + glam::Vec3::X * 300.0;
                for mode in [Normal, BypassShields, Permeator, Enveloping] {
                    combat::apply_hit(w, id, 5000.0, at, mode, 1.0);
                }
                if id != station {
                    lowest = lowest.min(w.get(id).unwrap().shield_fore);
                }
            }
        });
        let ring = members(&run, "ring")[0];
        let left = (hull(&w, ring), hull(&w, station));
        assert!((left.0 - 0.8).abs() < 1e-3 && (left.1 - 0.25).abs() < 1e-3, "{left:?}");
        assert!(lowest < 100.0, "its shields can be shot away: {lowest}");
        assert!(run.debrief.is_none() && !w.get(ring).unwrap().disabled);
        quiet(&mut w, &mut run, 231.0, |_, _| {});
        assert!(w.get(station).is_none(), "the beam destroys it");
        let at = w.get(ring).unwrap().position + glam::Vec3::X * 300.0;
        combat::apply_hit(&mut w, ring, 1.0e6, at, Normal, 1.0);
        assert!(w.get(ring).is_none(), "now it can be destroyed");
    }
}

/// No missile leaves a robot standing, screen or not, and none of them outruns a Comet.
#[test]
fn any_missile_is_the_end_of_a_robot() {
    let (c, mut w, _) = start("space_ace");
    let comet = c.rules.ship(c.rules.ship_id("comet").unwrap()).max_speed;
    for class in ["robot_sentinel", "screened_sentinel", "gateway_sentinel", "gateway_screened"] {
        let id = c.rules.ship_id(class).unwrap();
        let (faction, speed) = (c.rules.ship(id).faction, c.rules.ship(id).max_speed);
        assert!(speed < comet, "{class}: {speed}");
        let far = glam::Vec3::X * 60_000.0;
        let robot = w.spawn(id, faction, "robot", far, glam::Quat::IDENTITY, Pilot::External);
        // The weakest blast there is: a near miss of a small warhead.
        crate::sim::guidance::area_blast(&mut w, far + glam::Vec3::X * 90.0, 100.0, 40.0, None);
        assert!(w.get(robot).is_none(), "{class}");
    }
}

/// The fleet goes for the gate's rings first. However hard they are hit, they fall one after the
/// other and not before their times; the portal shows how many are left, and the big ring, charged
/// by then, fires the moment the last of them is gone.
#[test]
fn the_gate_fails_ring_by_ring_and_the_shot_follows() {
    use crate::content::superweapon::StageLook::{Burning, None as Whole, Sparking};
    let (_, mut w, mut run) = start("ranger");
    quiet(&mut w, &mut run, 16.0, |_, _| {});
    let coils = members(&run, "coils");
    assert_eq!(coils.len(), 3);
    let aims = |w: &World, run: &MissionRun, role: &str| {
        let goal = |m: ShipId| match &w.get(m).unwrap().pilot {
            Pilot::Ai(a) => a.goal.and_then(|g| crate::sim::tactics::objective(w, m, &g)),
            _ => None,
        };
        members(run, role).into_iter().filter_map(goal).collect::<Vec<_>>()
    };
    for role in ["carrier", "frigates", "dreadnought", "raiders", "robots"] {
        let all = aims(&w, &run, role);
        assert!(!all.is_empty() && all.iter().all(|t| coils.contains(t)), "{role}");
    }
    let station = members(&run, "station")[0];
    let portal = w.rules.ship(w.get(station).unwrap().class).portal.clone().unwrap();
    let (mut looks, mut fired) = (vec![(Whole, 0.0)], None);
    let hull: Vec<ShipId> = [members(&run, "station"), members(&run, "base")].concat();
    let mut turned = false;
    quiet(&mut w, &mut run, 220.0, |w, run| {
        // With two rings down the big ships go for the hoop and the base.
        if !turned && w.time > 165.0 {
            turned = true;
            let big = [aims(w, run, "carrier"), aims(w, run, "frigates")].concat();
            assert!(big.len() >= 3 && big.iter().all(|t| hull.contains(t)), "{big:?} {hull:?}");
        }
        for id in &coils {
            let Some(at) = w.mark(*id, glam::Vec3::ZERO) else { continue };
            combat::apply_hit(w, *id, 5000.0, at, crate::content::rules::DamageMode::Normal, 1.0);
        }
        let p = &w.portals[0];
        let look = portal.look(p.rings - p.standing);
        if p.closed.is_none() && looks.last().is_some_and(|l| l.0 != look) {
            looks.push((look, w.time.round()));
        }
        if fired.is_none() && w.superweapons.iter().any(|c| c.shot.is_some()) {
            fired = Some((w.time, p.closed.expect("the gate is closed")));
        }
    });
    assert_eq!(looks, [(Whole, 0.0), (Sparking, 100.0), (Burning, 155.0)]);
    let (shot, closed) = fired.expect("it fires");
    assert!((210.0..211.0).contains(&closed) && shot - closed < 0.1, "{closed} {shot}");
}

/// The big ring is far too heavy for a rocket to turn while it works; broken, it spins, and goes on
/// spinning.
#[test]
fn rockets_spin_the_ring_only_once_it_is_broken() {
    let (_, mut w, mut run) = start("ranger");
    let mut steady = None;
    let hit = |w: &mut World, ring: ShipId| {
        let at = w.get(ring).unwrap().position + glam::Vec3::X * 200.0;
        combat::spin_out(w, ring, at, glam::Vec3::Z, 216.0);
        w.get(ring).unwrap().angular_velocity.length().to_degrees()
    };
    quiet(&mut w, &mut run, 231.0, |w, run| {
        if steady.is_none() && w.time > 70.0 {
            steady = Some(hit(w, members(run, "ring")[0]));
        }
    });
    assert_eq!(steady, Some(0.0));
    let ring = members(&run, "ring")[0];
    let spin = hit(&mut w, ring);
    assert!((5.0..40.0).contains(&spin), "{spin} degrees a second");
    let until = w.time + 5.0;
    quiet(&mut w, &mut run, until, |_, _| {});
    let left = w.get(ring).unwrap().angular_velocity.length().to_degrees();
    assert!(left > spin * 0.6, "{left} of {spin}");
}

/// Shots fly through the portal, and through the middle of its rings; whoever aims at a ring aims
/// at its steel and hits it.
#[test]
fn the_gate_is_hollow() {
    use crate::sim::collision::segment_shape;
    let (_, w, run) = start("ranger");
    let hit = |w: &World, id: ShipId, a: glam::Vec3, b: glam::Vec3| {
        let s = w.get(id).unwrap();
        segment_shape(a, b, &w.shapes[s.class.0 as usize], s.position, s.rotation).is_some()
    };
    let station = members(&run, "station")[0];
    let (at, along) = (w.get(station).unwrap().position, w.get(station).unwrap().forward());
    let all: Vec<ShipId> = members(&run, "coils").into_iter().chain([station]).collect();
    for id in all {
        assert!(!hit(&w, id, at + along * 2000.0, at - along * 2000.0), "through the middle");
        for from in [along * 2000.0, glam::Vec3::new(900.0, 700.0, 1500.0), -along * 1500.0 + glam::Vec3::Y * 90.0] {
            let mark = w.mark(id, at + from).unwrap();
            let on = (mark - (at + from)).normalize() * 60.0;
            assert!(hit(&w, id, at + from, mark + on), "from {from}");
        }
    }
}

/// The shot burns the ring out for good, and a Comet with two wingmen has it down in about
/// half a minute of steady fire (`cover` and hull against what three pairs of blasters do).
#[test]
fn the_shot_breaks_the_ring_for_good() {
    let (_, mut w, mut run) = start("ranger");
    quiet(&mut w, &mut run, 231.0, |_, _| {});
    let ring = members(&run, "ring")[0];
    assert_eq!(says(&run, &w, "fired(ring)"), "true");
    quiet(&mut w, &mut run, 500.0, |w, _| {
        let s = w.get(ring).unwrap();
        assert!(s.burnt_out && s.disabled && s.shield_fore + s.shield_aft == 0.0 && s.velocity.length() < 1.0);
    });
    let class = w.rules.ship(w.get(ring).unwrap().class);
    let comet = w.rules.ship(w.rules.ship_id("comet").unwrap());
    let volley: f32 = comet.beams.iter().map(|b| w.rules.beam(*b)).map(|b| b.damage * b.rate_of_fire).sum::<f32>();
    let seconds = (class.hull + class.armor * 2.0) / (3.0 * volley);
    assert!((15.0..40.0).contains(&seconds), "{seconds} s if every shot hit");
}

/// At half its hull the Dominion gives the ring up: everybody makes for a jump point and is gone.
/// The battle is over once the ring is, too, and it is lost all the same.
#[test]
fn at_half_its_hull_the_fleet_goes_home() {
    let (_, mut w, mut run) = start("cadet");
    quiet(&mut w, &mut run, 235.0, |_, _| {});
    let ring = members(&run, "ring")[0];
    let away = |w: &World, run: &MissionRun| {
        let all = DOMINION.iter().flat_map(|r| members(run, r));
        all.filter(|m| w.get(*m).is_some()).count()
    };
    let set = |w: &mut World, share: f32| {
        let whole = w.rules.ship(w.get(ring).unwrap().class).hull;
        w.get_mut(ring).unwrap().hull = whole * share;
    };
    set(&mut w, 0.52);
    quiet(&mut w, &mut run, 245.0, |_, _| {});
    let carrier = members(&run, "carrier")[0];
    let goes = |w: &World| matches!(&w.get(carrier).unwrap().pilot, Pilot::Ai(a) if a.goal.is_none());
    assert!(away(&w, &run) >= 8 && !goes(&w), "they fight on");
    set(&mut w, 0.49);
    quiet(&mut w, &mut run, 246.0, |_, _| {});
    assert!(goes(&w));
    quiet(&mut w, &mut run, 415.0, |_, _| {});
    let who: Vec<&str> =
        DOMINION.into_iter().filter(|r| members(&run, r).iter().any(|m| w.get(*m).is_some())).collect();
    let at = |m: ShipId| w.get(m).map(|s| (s.position, s.velocity, s.forward(), s.disabled, s.hyperspace.is_some()));
    assert_eq!(
        away(&w, &run),
        0,
        "all have jumped but {who:?} {:?} {:?}",
        at(carrier),
        members(&run, "robots").into_iter().map(at).collect::<Vec<_>>()
    );
    assert!(w.ships[carrier.index as usize].departed, "not destroyed");
    assert!(run.debrief.is_none(), "the ring is still there");
    remove(&mut w, vec![ring], false);
    quiet(&mut w, &mut run, 420.0, |_, _| {});
    let d = run.debrief.as_ref().expect("over");
    assert_eq!(d.result, "lose");
    assert!(d.text.contains("cloud of scrap"), "{}", d.text);
}

/// How it ends in each case, and what it pays. There is no way to win it.
#[test]
fn every_ending_has_its_own_words() {
    let c = content("cadet");
    let def = c.rules.missions.iter().find(|m| m.id == BATTLE).unwrap();
    assert!(def.win.is_none() && def.debrief.iter().all(|(r, _)| r != "win"));
    let has = |d: &crate::mission::Debrief, a: &str| d.campaign.iter().filter(|x| x.contains(a)).count();
    // (time, the ring destroyed, how the player leaves) and the words that tell of it.
    let cases = [
        (150.0, false, "jump", "retreat", "still in one piece"),
        (240.0, false, "jump", "retreat", "in tow"),
        (240.0, true, "jump", "retreat", "cloud of scrap"),
        (150.0, false, "down", "killed", "gone home with the fleet"),
        (240.0, true, "down", "killed", "scrap before you were"),
        (240.0, true, "stays", "lose", "cloud of scrap"),
        (240.0, false, "stays", "lose", "in tow"),
    ];
    for (time, ring_down, how, result, words) in cases {
        let (_, mut w, mut run) = start("cadet");
        quiet(&mut w, &mut run, time, |_, _| {});
        if ring_down {
            let ring = members(&run, "ring");
            remove(&mut w, ring, false);
            quiet(&mut w, &mut run, time + 1.0, |_, _| {});
        }
        match how {
            "jump" => remove(&mut w, vec![run.player], true),
            "down" => remove(&mut w, vec![run.player], false),
            _ => {}
        }
        quiet(&mut w, &mut run, 610.0, |_, _| {});
        let d = run.debrief.as_ref().expect("over");
        assert_eq!(d.result, result, "{how} at {time}, ring down: {ring_down}");
        assert!(d.text.contains(words), "{how} at {time}: {}", d.text);
        let paid = usize::from(ring_down);
        assert_eq!((has(d, "ring_destroyed"), has(d, "money(500000)")), (paid * 2, paid), "{:?}", d.campaign);
    }
}

/// The people of Gateway: a shuttle that gets away is paid for, one that is dragged off is not.
#[test]
fn shuttles_are_counted_one_by_one() {
    let (_, mut w, mut run) = start("cadet");
    // With nobody shooting all of them get through.
    let mut robbed = false;
    quiet(&mut w, &mut run, 250.0, |w, run| {
        // One of the second pair is stopped, and the grapplers find it.
        let third = members(run, "shuttles").get(2).copied().filter(|_| !robbed && w.time > 75.0);
        if let Some(s) = third.and_then(|m| w.get_mut(m)) {
            robbed = true;
            super::tests::break_engine(s);
        }
    });
    assert!(robbed);
    let away: f32 = says(&run, &w, "escaped(shuttles)").parse().unwrap();
    assert_eq!(away, 9.0);
    assert_eq!(says(&run, &w, "captured_any(shuttles)"), "true", "a grappler has the tenth");
    remove(&mut w, vec![run.player], true);
    quiet(&mut w, &mut run, 252.0, |_, _| {});
    let d = run.debrief.as_ref().unwrap();
    assert_eq!(d.campaign.iter().filter(|a| a.contains("money(25000)")).count(), 9);
    assert!(d.optional.iter().any(|(t, met)| *met && t.ends_with("(9 of 10)")), "{:?}", d.optional);
}

/// The Senate and the pirates come as friends, whatever the campaign thinks of pirates, and shoot
/// at the big ships; the ring they leave to the Guard.
#[test]
fn senate_and_pirates_attack_the_big_ships() {
    let (_, mut w, mut run) = start("ranger");
    quiet(&mut w, &mut run, 181.0, |_, _| {});
    let me = w.get(run.player).unwrap().faction;
    let big: Vec<ShipId> = ["carrier", "frigates"].iter().flat_map(|r| members(&run, r)).collect();
    let mut hits = [0; 2];
    while w.time < 260.0 {
        w.get_mut(run.player).unwrap().hull = 1e9;
        w.step();
        run.update(&mut w);
        for r in ["patrols", "rods"] {
            for s in members(&run, r).into_iter().filter_map(|m| w.get(m)) {
                assert!(!w.rules.hostile(me, s.faction), "{r}");
                let Some(t) = s.target else { continue };
                let hub = w.get(t).and_then(|t| t.mount).map_or(t, |(h, _, _)| h);
                hits[0] += usize::from(big.contains(&hub));
                hits[1] += usize::from(members(&run, "ring").contains(&hub));
            }
        }
    }
    assert!(hits[0] > 1000, "{hits:?}");
    assert!(hits[1] * 20 < hits[0], "{hits:?}");
}

/// The story puts the battle between the test beam and the summit, once: losing it, as one must,
/// does not bring it round again, and the next chapter does not come before it.
#[test]
fn the_story_offers_it_once_between_the_beam_and_the_summit() {
    use crate::campaign::{Campaign, Event};
    let c = content("cadet");
    let def = c.rules.strategy.as_ref().expect("the default campaign");
    let event = |id: &str| def.story.event(id).unwrap();
    let steps = &def.story.arcs[0].steps;
    let place = |id: &str| steps.iter().position(|&e| e == event(id)).unwrap();
    assert_eq!((place("ch11") + 1, place("gateway") + 1), (place("gateway"), place("summit")));
    let mut game = Campaign::new(def, 0, 5);
    // Everything up to the test beam has been told, and all the finale asks for but its place.
    for &e in &steps[..place("gateway")] {
        game.story.fired[e] = 1;
    }
    game.story.arc_step[0] = place("gateway");
    // How often the battle is offered in the next `days`.
    let offered = |game: &mut Campaign, days: usize| {
        let mut n = 0;
        for _ in 0..days * 24 {
            for e in game.advance(def, 1.0) {
                n += matches!(&e, Event::Mission { mission } if mission == BATTLE) as usize;
            }
        }
        n
    };
    assert_eq!(offered(&mut game, 2), 0, "some days pass first");
    assert_eq!(offered(&mut game, 12), 1);
    assert_eq!(game.story.arc_step[0], place("summit"), "the summit is next");
    assert!(game.earth_open(def), "the station stands until the battle has been fought");
    let title = def.story.events[event("gateway")].card_title().unwrap();
    game.chapter_flown(def, title, BATTLE, "no craft");
    assert!(game.earth_open(def), "and while the chapter waits for a craft");
    assert_eq!(offered(&mut game, 3), 1, "it comes as soon as one is ready");
    game.chapter_flown(def, title, BATTLE, "lose");
    assert!(!game.earth_open(def) && game.gate(def).is_none());
    assert!(game.systems.iter().any(|s| s.id == "coppersmith" && s.name == "Gateway Wreck"));
    assert_eq!(offered(&mut game, 20), 0, "it cannot be won, so it is not offered again");
}

/// After the fall the frontier lives on what it makes itself: every company has a site here before
/// long, and everything they make can be bought again, though Earth sends nothing.
#[test]
fn after_the_fall_the_region_makes_what_it_needs() {
    use crate::campaign::Campaign;
    let c = content("cadet");
    let def = c.rules.strategy.as_ref().expect("the default campaign");
    let l = def.logistics.as_ref().unwrap();
    let mut game = Campaign::new(def, 0, 5);
    game.known.iter_mut().for_each(|k| *k = true);
    game.flags.push("gateway_fallen".into());
    let made: Vec<usize> = l.corporations.iter().flat_map(|k| k.makes.iter().map(|(i, _)| *i)).collect();
    let mut seen = std::collections::BTreeSet::new();
    // (`advance` comes back whenever something happens, not only when its time is over.)
    for _ in 0..20_000 {
        if game.hours >= 300.0 * 24.0 {
            break;
        }
        game.advance(def, 24.0);
        for &i in &made {
            let plan = game.buy_plan(def, 0, i, 1).unwrap();
            assert!(plan.iter().all(|o| o.site.is_some()), "nothing from Earth");
            if !plan.is_empty() {
                seen.insert(i);
            }
        }
    }
    assert!(game.hours >= 300.0 * 24.0, "the clock ran all the time: {}", game.hours);
    let never: Vec<&str> = made.iter().filter(|i| !seen.contains(i)).map(|&i| def.items[i].id.as_str()).collect();
    assert!(never.is_empty(), "never on sale: {never:?}");
    assert!(game.logistics.imports.is_empty() && game.colonies.ships.is_empty());
}
