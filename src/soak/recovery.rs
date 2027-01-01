//! Disabled craft and the Guard's grapplers with the default campaign's own data: the whole way
//! from a saucer that drifts to one that is towed through the jump point.

use super::tests::{content, hold_fire, members};
use super::*;
use crate::content::equipment::SystemKind;
use crate::mission::MissionRun;
use crate::sim::ShipId;

/// The first mission's battle with `n` grapplers outside.
fn with_tugs(c: &Content, mission: &str, n: usize) -> (World, MissionRun) {
    let crews: Vec<_> = (0..n).map(|k| ("guard_grappler".to_string(), format!("Hook {}", k + 1), 1.0)).collect();
    let def = c.rules.missions.iter().find(|m| m.id == mission).unwrap().with_grapplers(&crews);
    let (w, run) =
        MissionRun::start(&def, Arc::new(c.rules.clone()), Arc::new(collision_shapes(c)), c.rules.ship_id("comet"))
            .unwrap();
    let (mut w, player) = (w, run.player);
    drive(&mut w, player, SoakPilot::Passive);
    (w, run)
}

/// Stops `id` with magnet rays.
fn stop(w: &mut World, id: ShipId) {
    let Some(s) = w.get_mut(id) else { return };
    for k in [SystemKind::Engines, SystemKind::Manoeuvring] {
        if let Some((i, _)) = s.system(k) {
            s.systems[i].set_hp(0.0);
        }
    }
    s.ray_struck = true;
}

#[test]
fn a_grappler_comes_in_and_tows_a_saucer_out() {
    let c = content("cadet");
    let (mut w, mut run) = with_tugs(&c, "intercept_raiders", 1);
    let foes: Vec<String> = run.def.roles.iter().filter(|r| !r.grappler).map(|r| r.name.clone()).collect();
    let mut prize = None;
    while w.time < 240.0 && run.taken.is_empty() {
        hold_fire(&mut w);
        w.get_mut(run.player).unwrap().hull = 1e9;
        if prize.is_none() {
            let me = w.ships[run.player.index as usize].faction;
            let all: Vec<ShipId> = foes.iter().flat_map(|r| members(&run, r)).collect();
            prize = all.into_iter().find(|m| {
                w.get(*m).is_some_and(|s| w.rules.hostile(me, s.faction) && w.rules.ship(s.class).capturable)
            });
            prize.into_iter().for_each(|m| stop(&mut w, m));
        }
        w.step();
        run.update(&mut w);
    }
    assert_eq!(run.taken.first(), prize.as_ref(), "towed out after {:.0} s", w.time);
    let tug = members(&run, "recovery_1")[0];
    assert!(w.ships[tug.index as usize].departed, "and it is gone with it");
    assert_eq!(run.grapplers(&w), [Some(1.0)]);
}

#[test]
fn saucers_are_stopped_for_minutes_and_blow_themselves_up_the_third_time() {
    let c = content("cadet");
    let d = c.rules.flight.disabled.as_ref().unwrap();
    assert!(d.recovers.unwrap()[0] >= 240.0 && d.flees_after == 2 && d.recovery_team == Some(1));
    for id in ["scout_saucer", "raider_saucer", "monocle_saucer", "marshal_saucer"] {
        assert_eq!(c.rules.ship(c.rules.ship_id(id).unwrap()).self_destruct_after, 3, "{id}");
    }
    assert_eq!(c.rules.flight.breakdown.as_ref().unwrap().explodes, 0.25);
    let def = c.rules.strategy.as_ref().unwrap();
    let hull = |id: &str| def.hulls.iter().find(|h| h.id == id).unwrap();
    assert!(hull("guard_grappler").cost > hull("comet").cost && hull("guard_grappler").grappler);
    assert_eq!(def.max_grapplers, 3);
}
