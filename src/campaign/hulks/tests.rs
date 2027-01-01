//! Tests of the ships adrift, with the default campaign's own data.

use super::*;
use crate::campaign::{save, PilotState};
use crate::content::{Content, ContentConfig};
use crate::mission::ShipReport;

fn content() -> Content {
    let pack_dirs = crate::content::checkout_dirs();
    Content::load(&ContentConfig { pack_dirs, no_original: true, ..Default::default() }).unwrap()
}

/// A new campaign in the middle of nowhere in particular, rich enough for anything.
fn start(c: &Content) -> (&StrategyDef, Campaign) {
    let def = c.rules.strategy.as_ref().expect("the default campaign");
    let mut game = Campaign::new(def, 0, 3);
    game.money = 1e8;
    (def, game)
}

fn frigate(game: &mut Campaign, def: &StrategyDef, rival: f32) -> u32 {
    game.story.standing.retain(|(f, _)| f != "raiders");
    game.story.standing.push(("raiders".into(), rival));
    let at = game.systems[2].pos;
    game.leave_hulks(def, at, &[("dominion_frigate".into(), 0.4), ("scout_saucer".into(), 1.0)], &[]);
    game.hulks.last().expect("she lies there").contact
}

fn claim(end: ClaimEnd) -> ClaimReport {
    ClaimReport { class: "dominion_frigate".into(), end, hull: 0.35 }
}

/// An own frigate in commission; its index among the bases.
fn own(game: &mut Campaign, def: &StrategyDef) -> usize {
    let t = def.base_type("frigate").unwrap();
    game.commission(def, t, game.bases[0].system, 0.0);
    game.bases.len() - 1
}

#[test]
fn every_kind_of_ship_has_its_raid_and_missions_that_race() {
    let c = content();
    let (def, _) = start(&c);
    let d = def.hulks.as_ref().unwrap();
    let all = d.classes.iter().map(|(_, k)| k).chain(&d.own);
    let named = all.flat_map(|k| [Some(def.raids[k.raid].mission.clone()), k.rivals.clone(), k.helped.clone()]);
    let named: Vec<String> = named.flatten().collect();
    assert_eq!(named.len(), 12);
    for id in named {
        let m = c.rules.missions.iter().find(|m| m.id == id).unwrap();
        assert!(m.claim.is_some(), "{id}");
    }
    assert!(d.classes.iter().all(|(_, k)| k.joins.is_some()));
}

#[test]
fn who_else_comes_depends_on_how_the_rival_likes_the_player() {
    let c = content();
    let (def, mut game) = start(&c);
    let id = frigate(&mut game, def, 75.0);
    assert_eq!(game.hulks.len(), 1, "only ships of the list can be won");
    assert_eq!(game.battle_mission(def, id).as_deref(), Some("hulk_frigate_helped"));
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..40 {
        let id = frigate(&mut game, def, 0.0);
        seen.insert(game.battle_mission(def, id).unwrap());
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), ["hulk_frigate", "hulk_frigate_pirates"]);
}

#[test]
fn won_she_joins_the_fleet_with_her_own_guns_under_our_colours() {
    let c = content();
    let (def, mut game) = start(&c);
    let (id, before) = (frigate(&mut game, def, 0.0), game.bases.len());
    game.battle_result(def, id, "win", &[], 1);
    assert!(game.contacts.iter().any(|c| c.id == id), "only the race says what becomes of her");
    game.hulk_result(def, id, Some(&claim(ClaimEnd::Ours)), "win");
    assert!(game.hulks.is_empty() && game.contacts.iter().all(|c| c.id != id));
    assert_eq!(game.bases.len(), before + 1);
    let ship = game.ship_in_battle(def, before).unwrap();
    assert!(ship.as_built && ship.class == "dominion_frigate" && ship.faction.as_deref() == Some("guard"));
    assert!((ship.hull - 0.35).abs() < 1e-3, "{ship:?}");
    // In a battle she is on our side, and so are her guns.
    let m = c.rules.missions.iter().find(|m| m.id == "defend_capital").unwrap();
    let m = m.with_ships(Some(&ship), &[], None).unwrap();
    let shapes = std::sync::Arc::new(crate::soak::collision_shapes(&c));
    let (w, run) = crate::mission::MissionRun::start(&m, std::sync::Arc::new(c.rules.clone()), shapes, None).unwrap();
    let hers: Vec<_> = w.ships.iter().filter(|s| w.rules.ship(s.class).id.starts_with("dominion_")).collect();
    let me = w.ships[run.player.index as usize].faction;
    assert!(hers.len() > 1 && hers.iter().all(|s| s.faction == me), "{}", hers.len());
}

#[test]
fn undecided_she_lies_there_still_and_lost_she_is_gone() {
    let c = content();
    let (def, mut game) = start(&c);
    for (end, result, left) in [
        (Some(ClaimEnd::Adrift), "draw", 1),
        (None, "retreat", 1),
        (Some(ClaimEnd::Theirs), "lose", 0),
        (Some(ClaimEnd::Destroyed), "win", 0),
    ] {
        let (id, bases) = (frigate(&mut game, def, 0.0), game.bases.len());
        game.battle_result(def, id, result, &[], 0);
        game.hulk_result(def, id, end.map(claim).as_ref(), result);
        let there = game.contacts.iter().filter(|c| c.id == id).count();
        assert_eq!((there, game.hulks.len(), game.bases.len()), (left, left, bases), "{result}");
        if let Some(h) = game.hulk(id).filter(|_| end.is_some()) {
            assert!((h.hull - 0.35).abs() < 1e-3);
        }
        game.hulks.clear();
        game.contacts.clear();
    }
}

#[test]
fn an_own_ship_adrift_stays_put_until_she_is_fetched_or_lost() {
    let c = content();
    let (def, mut game) = start(&c);
    let b = own(&mut game, def);
    let (name, other) = (game.bases[b].name.clone(), (0..game.systems.len()).find(|&s| !game.systems[s].hidden));
    let report = ShipReport { base: b, lost: false, hull: 0.3, disabled: true, wrecked: Vec::new() };
    game.ships_result(def, std::slice::from_ref(&report));
    game.leave_hulks(def, game.base_pos(b), &[], std::slice::from_ref(&name));
    game.leave_hulks(def, game.base_pos(b), &[], std::slice::from_ref(&name));
    assert_eq!(game.hulks.len(), 1, "she is there once");
    let id = game.hulks[0].contact;
    assert!(game.is_adrift(b) && game.sail(def, b, other.unwrap()).unwrap_err().contains("engines"));
    assert!(game.battle_mission(def, id).unwrap().starts_with("hulk_own"));
    let info = game.hulk_info(def, id).unwrap();
    assert!(info.contains(&name) && info.contains("30%") && info.contains("4 days"), "{info}");
    // A save keeps her, and one from before there were any has none.
    let text = save::write(&game, def, "x", &[]);
    let back = save::read(&text, def, &[]).unwrap();
    assert_eq!(back.hulks, game.hulks);
    // Brought home, she sails again.
    let mut won = back;
    won.hulk_result(def, id, Some(&claim(ClaimEnd::Ours)), "win");
    assert!(!won.is_adrift(b) && won.bases.len() == game.bases.len() && won.contacts.iter().all(|c| c.id != id));
    // Lost, `ships_result` has struck her off already.
    let mut lost = save::read(&text, def, &[]).unwrap();
    lost.ships_result(def, &[ShipReport { lost: true, ..report }]);
    lost.hulk_result(def, id, Some(&claim(ClaimEnd::Theirs)), "lose");
    assert_eq!((lost.bases.len(), lost.hulks.len()), (game.bases.len() - 1, 0));
    // Nobody comes.
    let until = game.hours + 5.0 * 24.0;
    while game.hours < until {
        game.advance(def, until - game.hours);
    }
    assert!(game.hulks.is_empty() && game.bases.iter().all(|x| x.name != name), "the Dominion has fetched her");
}

#[test]
fn a_rescue_transport_goes_along_if_there_is_one() {
    let c = content();
    let (def, mut game) = start(&c);
    let at = game.base_pos(0);
    game.leave_hulks(def, at, &[("dominion_frigate".into(), 0.4)], &[]);
    let id = game.hulks[0].contact;
    let fighter = game.ready_craft().expect("a new campaign has a craft ready");
    assert!(game.pilots.iter().any(|p| p.craft == Some(fighter) && p.state == PilotState::Ready));
    let mut with = save::read(&save::write(&game, def, "x", &[]), def, &[]).unwrap();
    game.craft.retain(|k| !def.hulls[k.hull].transport);
    game.intercept(def, id, &[fighter]).unwrap();
    assert!(!game.brings_rescue(def, id), "without one the squadron flies all the same");
    let hull = def.hulls.iter().position(|h| h.transport && !h.grappler).unwrap();
    let mut transport = with.craft[fighter].clone();
    (transport.hull, transport.name) = (hull, "Good Samaritan".into());
    with.craft.push(transport);
    with.intercept(def, id, &[fighter]).unwrap();
    assert!(with.brings_rescue(def, id));
    // The battle then has the rescue ship or not, and the hull she was left with.
    let m = c.rules.missions.iter().find(|m| m.id == "hulk_frigate").unwrap();
    let count = |rescue| {
        let m = m.with_hulk(Some(0.2), rescue);
        let claim = m.claim.as_ref().unwrap();
        let guard = claim.sides.iter().find(|s| s.faction == "guard").unwrap();
        (m.roles[guard.rescue.unwrap()].count, m.roles[claim.ship].hull)
    };
    assert_eq!((count(true), count(false)), (((1, 1), 0.2), ((0, 0), 0.2)));
}
