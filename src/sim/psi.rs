//! # Attacks on the pilot
//!
//! A beam with a `psi:` rule ([`PsiRule`]; the original's Psi Blaster) does no damage: it
//! strikes the *pilot*. This module decides whether an attack works ([`psi_hit`]) and
//! flies the ship while it lasts ([`fly`], called by [`super::ai::think`] in place of the
//! pilot's own behaviour):
//!
//! | Effect | What the pilot does (flight README §16, verified in the original) |
//! |---|---|
//! | [`Effect::Controlled`] | attacks the nearest ship of its own side, looking again every 10–25 s |
//! | [`Effect::Panicked`] | every 5–10 s picks the nearest friend or the nearest enemy, evens; fires at random |
//! | [`Effect::Fleeing`] | runs from the nearest threat, without jumping out |
//!
//! Only an AI pilot can be taken: the player keeps their own controls and is told of the
//! attack. A pilot's psionics and bravery come from its record; one without a record rolls
//! them once, when first needed ([`mind_of`]), so battles with no psi weapon draw exactly
//! the random numbers they always did.

use super::ai::AiState;
use super::{Controls, Pilot, ShipId, SimEvent, World};
use crate::content::behaviour::{Manoeuvre, PilotStats};
use crate::content::rules::PsiRule;

/// What a psi attack made of a pilot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Controlled,
    Panicked,
    Fleeing,
}

/// A psi attack at work on an AI pilot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spell {
    pub effect: Effect,
    /// World time it wears off.
    pub until: f64,
    /// World time the pilot next picks somebody to attack.
    pub next_pick: f64,
    pub target: Option<ShipId>,
}

/// The two stats a psi attack weighs, 0–100.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mind {
    pub psionics: f32,
    pub bravery: f32,
}

/// The bravery a pilot without a record rolls (the original's generator: 25 + rand % 75).
const ROLLED_BRAVERY: [f32; 2] = [25.0, 100.0];

/// Chance per tick that a panicking pilot pulls the trigger: 10 % a frame in the original,
/// taken at 30 frames a second (derived), so 5 % at the simulation's 60 ticks.
const PANIC_FIRE: f32 = 0.05;

/// The psionics and bravery of the pilot of `id`: a station module's or turret's are its
/// carrier's. `None` when nobody is aboard to have any.
pub fn mind_of(w: &mut World, id: ShipId) -> Option<Mind> {
    let id = w.get(id)?.mount.map_or(id, |m| m.0);
    let s = w.get(id)?;
    let class = w.rules.ship(s.class);
    if !class.crewed || s.pilot_health.is_some_and(|h| h <= 0.0) {
        return None;
    }
    if let Some(m) = s.mind {
        return Some(m);
    }
    let (record, grade) = match &s.pilot {
        Pilot::Ai(st) => (st.pilot, super::ai::grade_of(w, s, st)),
        Pilot::External => (None, class.pilot_grade),
    };
    // A record that says nothing but a grade (`grade_rise` makes those) is no record here.
    let record = record.filter(|r| PilotStats { grade: None, ..*r } != PilotStats::NONE);
    let grades = w.rules.flight.pilot_grades.as_ref();
    let range = grades.and_then(|g| g.psionics.get(grade? as usize).copied().flatten()).unwrap_or([50.0, 50.0]);
    let mut roll = |[lo, hi]: [f32; 2]| lo + (hi - lo) * w.random();
    let mind = Mind {
        psionics: record.and_then(|r| r.psionics).unwrap_or_else(|| roll(range)),
        bravery: record.map(|r| r.bravery).unwrap_or_else(|| roll(ROLLED_BRAVERY)),
    };
    w.get_mut(id)?.mind = Some(mind);
    Some(mind)
}

/// What a successful attack does to a pilot of this `bravery`. Exactly on a limit nothing
/// happens (a quirk of the original, kept).
pub fn effect_on(bravery: f32, r: &PsiRule) -> Option<Effect> {
    let b = 100.0 - bravery;
    if b > r.control_above {
        Some(Effect::Controlled)
    } else if b > r.panic_above && b < r.control_above {
        Some(Effect::Panicked)
    } else if b < r.panic_above {
        Some(Effect::Fleeing)
    } else {
        None
    }
}

/// A psi beam fired by `from` strikes `id`.
pub fn psi_hit(w: &mut World, from: ShipId, id: ShipId, rule: &PsiRule) {
    // Stations and the modules on them have no agent to take in the original.
    let Some(s) = w.get(id) else { return };
    let class = w.rules.ship(s.class);
    if class.kind.is_static() || s.mount.is_some() {
        return;
    }
    let guard = class.psi_guard;
    let own = s.pilot == Pilot::External;
    let (Some(a), Some(d)) = (mind_of(w, from), mind_of(w, id)) else { return };
    let chance = a.psionics + rule.bonus - d.psionics - guard;
    let works = (w.random() * 100.0).floor() <= chance;
    let effect = effect_on(d.bravery, rule).filter(|_| works);
    if own {
        w.events.push(SimEvent::Message { ship: id, text: "PSI ATTACK".into() });
        return;
    }
    let text = match effect {
        None => "PSI ATTACK RESISTED",
        Some(Effect::Controlled) => "PSI: PILOT CONTROLLED",
        Some(Effect::Panicked) => "PSI: PILOT PANICKED",
        Some(Effect::Fleeing) => "PSI: PILOT FLEEING",
    };
    w.events.push(SimEvent::Message { ship: from, text: text.into() });
    let Some(effect) = effect else { return };
    let lasts = rule.lasts[0] + (rule.lasts[1] - rule.lasts[0]) * w.random();
    let until = w.time + lasts as f64;
    if let Some(Pilot::Ai(st)) = w.get_mut(id).map(|s| &mut s.pilot) {
        st.spell = Some(Spell { effect, until, next_pick: 0.0, target: None });
    }
}

/// The nearest live ship of `me`'s own side (`friend`) or of any other it may fight.
fn nearest(w: &World, me: ShipId, friend: bool) -> Option<ShipId> {
    let s = w.get(me)?;
    if !friend {
        return super::targeting::nearest_hostile(w, me);
    }
    (0..w.ships.len())
        .filter(|&k| {
            let o = &w.ships[k];
            let ship = !w.rules.ship(o.class).kind.is_static() && o.mount.is_none();
            o.alive && ship && w.id_of(k) != me && o.faction == s.faction
        })
        .min_by(|&a, &b| {
            let d = |k: usize| w.ships[k].position.distance_squared(s.position);
            d(a).total_cmp(&d(b))
        })
        .map(|k| w.id_of(k))
}

/// One tick under a psi attack; `None` when there is none (or it has just worn off).
pub fn fly(w: &World, me: ShipId, st: &mut AiState) -> Option<(Controls, Option<ShipId>)> {
    let mut spell = st.spell?;
    if w.time >= spell.until {
        // It wears off: the pilot forgets who it was after and breaks away to look round.
        st.spell = None;
        st.lock_start = None;
        st.break_timer = 2.0;
        st.break_started = w.time;
        return None;
    }
    let ship = w.get(me)?;
    if spell.effect == Effect::Fleeing {
        return Some((super::ai::retreat(w, me, false), None));
    }
    if w.time >= spell.next_pick {
        let (wait, friend) = match spell.effect {
            Effect::Controlled => ([10.0, 25.0], true),
            _ => ([5.0, 10.0], super::ai::next_random(&mut st.rng) < 0.5),
        };
        spell.next_pick = w.time + (wait[0] + (wait[1] - wait[0]) * super::ai::next_random(&mut st.rng)) as f64;
        spell.target = nearest(w, me, friend);
        st.lock_start = None;
    }
    spell.target = spell.target.filter(|t| w.get(*t).is_some());
    st.spell = Some(spell);
    // The pilot attacks as it always does (its behaviour's `attack` state), only not whom
    // it should; one that never attacks just wanders.
    let def = st.def.or(w.rules.ship(ship.class).behaviour).map(|d| &w.rules.behaviours[d.0 as usize]);
    let state = def.and_then(|d| Some((d, d.state_with(Manoeuvre::Attack)?)));
    let mut c = match (spell.target, state) {
        (Some(t), Some((d, s))) => super::ai::attack(w, me, t, st, &s.params, &d.skill),
        _ => Controls { yaw: 0.3, hold_speed: Some(0.5 * super::ai::top_speed(w, ship)), ..Default::default() },
    };
    if spell.effect == Effect::Panicked && super::ai::next_random(&mut st.rng) < PANIC_FIRE {
        c.fire_beams = true;
    }
    Some((c, spell.target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::FactionId;
    use crate::sim::ai::Behaviour;
    use crate::sim::test_support::world;
    use glam::{Quat, Vec3};

    const RULE: PsiRule = PsiRule { bonus: 10.0, panic_above: 40.0, control_above: 80.0, lasts: [30.0, 120.0] };

    /// A psionic attacker, and a red pilot with a friend 500 m off, `bravery` as given.
    fn scene(bravery: f32) -> (World, ShipId, ShipId, ShipId) {
        let mut w = world();
        let (blue, red) = (w.rules.ship_id("fighter").unwrap(), w.rules.ship_id("raider").unwrap());
        let me = w.spawn(blue, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let ai = || Pilot::Ai(AiState::new(Behaviour::Enemy, None, Vec3::ZERO));
        let foe = w.spawn(red, FactionId(1), "foe", Vec3::NEG_Z * 900.0, Quat::IDENTITY, ai());
        let pal = w.spawn(red, FactionId(1), "pal", Vec3::new(500.0, 0.0, -900.0), Quat::IDENTITY, ai());
        w.get_mut(me).unwrap().mind = Some(Mind { psionics: 100.0, bravery: 50.0 });
        w.get_mut(foe).unwrap().mind = Some(Mind { psionics: 0.0, bravery });
        (w, me, foe, pal)
    }

    fn spell(w: &World, id: ShipId) -> Option<Spell> {
        match &w.get(id).unwrap().pilot {
            Pilot::Ai(st) => st.spell,
            Pilot::External => None,
        }
    }

    #[test]
    fn bravery_decides_the_effect_and_the_limits_do_nothing() {
        let at = |b| effect_on(b, &RULE);
        assert_eq!(
            (at(10.0), at(50.0), at(90.0)),
            (Some(Effect::Controlled), Some(Effect::Panicked), Some(Effect::Fleeing))
        );
        assert_eq!((at(20.0), at(60.0)), (None, None), "exactly on a limit: nothing");
    }

    #[test]
    fn a_controlled_pilot_attacks_its_friend_until_it_wears_off() {
        let (mut w, me, foe, pal) = scene(10.0);
        psi_hit(&mut w, me, foe, &RULE);
        let s = spell(&w, foe).expect("100 + 10 - 0 always works");
        assert_eq!(s.effect, Effect::Controlled);
        assert!((30.0..=120.0).contains(&(s.until - w.time)), "{}", s.until);
        w.step();
        assert_eq!(w.get(foe).unwrap().target, Some(pal), "its own side");
        assert_eq!(w.get(pal).unwrap().target, Some(me), "the friend fights on as before");
        w.time = s.until + 0.1;
        w.step();
        assert_eq!(spell(&w, foe), None);
        assert_ne!(w.get(foe).unwrap().target, Some(pal), "itself again");
    }

    #[test]
    fn panic_picks_either_side_and_flight_runs_without_jumping() {
        let (mut w, me, foe, pal) = scene(50.0);
        psi_hit(&mut w, me, foe, &RULE);
        assert_eq!(spell(&w, foe).unwrap().effect, Effect::Panicked);
        let mut seen = [false; 2];
        for _ in 0..60 {
            if let Some(Pilot::Ai(st)) = w.get_mut(foe).map(|s| &mut s.pilot) {
                st.spell.as_mut().unwrap().next_pick = 0.0;
            }
            crate::sim::ai::think(&mut w);
            let t = w.get(foe).unwrap().target;
            seen[0] |= t == Some(me);
            seen[1] |= t == Some(pal);
        }
        assert_eq!(seen, [true, true]);
        let (mut w, me, foe, _) = scene(95.0);
        psi_hit(&mut w, me, foe, &RULE);
        crate::sim::ai::think(&mut w);
        let c = &w.get(foe).unwrap().controls;
        assert!(!c.fire_beams && !c.requests.hyperspace && c.hold_speed.is_some());
    }

    #[test]
    fn psionics_and_the_guard_resist_and_the_player_is_never_taken() {
        let (mut w, me, foe, _) = scene(10.0);
        w.get_mut(foe).unwrap().mind = Some(Mind { psionics: 100.0, bravery: 10.0 });
        w.get_mut(me).unwrap().mind = Some(Mind { psionics: 80.0, bravery: 50.0 });
        for _ in 0..50 {
            psi_hit(&mut w, me, foe, &RULE);
        }
        assert_eq!(spell(&w, foe), None, "80 + 10 - 100 is below any roll");
        let (mut w, me, foe, _) = scene(10.0);
        let class = w.get(foe).unwrap().class.0 as usize;
        std::sync::Arc::make_mut(&mut w.rules).ships[class].psi_guard = 120.0;
        for _ in 0..50 {
            psi_hit(&mut w, me, foe, &RULE);
        }
        assert_eq!(spell(&w, foe), None, "guarded");
        w.events.clear();
        psi_hit(&mut w, foe, me, &RULE);
        assert_eq!(w.events, [SimEvent::Message { ship: me, text: "PSI ATTACK".into() }]);
        assert_eq!(w.get(me).unwrap().pilot, Pilot::External);
    }

    #[test]
    fn a_psi_bolt_hurts_nobody_and_reaches_the_pilot() {
        let (mut w, me, foe, _) = scene(10.0);
        let r = std::sync::Arc::make_mut(&mut w.rules);
        for b in &mut r.beams {
            b.psi = Some(RULE);
        }
        // Point blank, so that it cannot fly out of the line of fire first.
        w.get_mut(foe).unwrap().position = Vec3::NEG_Z * 60.0;
        let hull = |w: &World| w.get(foe).map(|s| (s.hull, s.shield_fore, s.shield_aft));
        let before = hull(&w);
        w.get_mut(me).unwrap().controls.fire_beams = true;
        for _ in 0..90 {
            w.step();
            w.get_mut(me).unwrap().controls.fire_beams = true;
            if spell(&w, foe).is_some() {
                break;
            }
        }
        assert!(spell(&w, foe).is_some());
        assert_eq!(hull(&w), before);
    }

    #[test]
    fn unrecorded_pilots_roll_by_their_grade_once() {
        let (mut w, _, foe, _) = scene(50.0);
        w.get_mut(foe).unwrap().mind = None;
        let m = mind_of(&mut w, foe).unwrap();
        assert_eq!(m.psionics, 50.0, "no grades in these rules");
        assert!((25.0..100.0).contains(&m.bravery));
        assert_eq!(mind_of(&mut w, foe), Some(m), "kept");
    }
}
