//! # Tactics: whom a pilot goes for, and when it lets go
//!
//! [`super::ai`] knows how to *fly* at something; this module decides **what** an AI pilot
//! flies at. Three rules keep a battle in one place and give it a purpose:
//!
//! - **A goal** ([`Goal`]). Raiders sent against a freighter attack the freighter. When a
//!   defender comes for them they turn and fight it, but only within the *leash*: once the
//!   fight has drifted farther than that from the freighter, they go back to it. Guards do
//!   the reverse: they stay with their charge, meet what threatens it, and return.
//! - **A flight** ([`flight_leader`]). Craft that arrive together fly in formation behind
//!   the first of them, break when an enemy is near (or one of them is hit), and form up
//!   again when the sky is clear.
//! - **A limit on attackers** (`flight.attackers`). When enough ships are on one target,
//!   the next pilot takes another.
//!
//! A goal can also be **shared** ([`Share`]): each pilot that needs a target takes the goal
//! with some chance, up to a limit, and the rest fight whoever is near. This is the
//! original's own rule for raids on bases and outposts (flight README §17.2).
//!
//! The original has all three in its team controller (`0x5849d1`, flight README §17): at
//! most `level / 2 + 1` ships on the player, mission objects that draw the attackers, and
//! escorts that leave their charge when an enemy comes within 1,000 m. The two-distance
//! leash is FreeSpace's `guard` order.
//!
//! Like the rest of the AI these functions only *read* the world (`&World`); what a pilot
//! remembers is in its own [`AiState`], which the caller owns while it thinks.

use super::ai::AiState;
use super::{targeting, ShipId, World, TICK};
use crate::content::behaviour::{Selector, Tactics};
use crate::content::scenario::Share;

/// Seconds between two looks at whether a target has too many attackers (the original's
/// 1,750 ms).
pub const RETARGET_EVERY: f32 = 1.75;

/// How long after a hit a pilot counts as under attack, seconds.
const UNDER_FIRE: f32 = 3.0;

/// What a pilot was sent to do. The ships are named by a *group*, an index into
/// [`World::groups`], not listed here: more of them may arrive during the battle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Goal {
    pub kind: GoalKind,
    pub group: usize,
    /// The mission's own distances (`goal: {leash:, respond:}`); `None` = the behaviour's.
    pub leash: Option<f32>,
    pub respond: Option<f32>,
    /// Only part of the group goes for it ([`share_of`]); `None` = all of them, on a leash.
    pub share: Option<Share>,
}

/// The two kinds of goal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalKind {
    /// Destroy (or cripple) the group's ships.
    Attack,
    /// Keep the group's ships from harm.
    Guard,
}

/// The nearest ship of the goal's group still in the battle.
pub fn objective(w: &World, me: ShipId, goal: &Goal) -> Option<ShipId> {
    let at = w.get(me)?.position;
    w.groups
        .get(goal.group)?
        .iter()
        .copied()
        .filter_map(|id| w.get(id).map(|s| (id, s.position.distance_squared(at))))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// How many AI pilots hostile to `target` have it as their target, `me` not counted.
pub fn attackers_on(w: &World, target: ShipId, me: Option<ShipId>) -> usize {
    let Some(t) = w.get(target) else { return 0 };
    w.ships
        .iter()
        .enumerate()
        .filter(|(i, s)| {
            s.alive
                && s.target == Some(target)
                && me.is_none_or(|m| m.index as usize != *i)
                && matches!(s.pilot, super::Pilot::Ai(_))
                && w.rules.hostile(s.faction, t.faction)
        })
        .count()
}

/// True when `target` already has as many attackers as `flight.attackers` allows.
fn crowded(w: &World, me: ShipId, target: ShipId) -> bool {
    let Some(limit) = &w.rules.flight.attackers else { return false };
    let player = w.get(target).is_some_and(|t| t.pilot == super::Pilot::External);
    attackers_on(w, target, Some(me)) >= if player { limit.player } else { limit.other }
}

/// A craft that can fight back or run: not a station, a mine or a drifting wreck.
fn is_craft(w: &World, id: ShipId) -> bool {
    w.get(id).is_some_and(|s| !s.disabled && w.rules.ship(s.class).max_speed > 1.0)
}

/// A target worth keeping: in the battle, hostile and not hidden from `me`.
fn valid(w: &World, me: ShipId, t: ShipId) -> bool {
    let (Some(a), Some(b)) = (w.get(me), w.get(t)) else { return false };
    super::systems::detectable(w, a, b) && w.rules.hostile(a.faction, b.faction)
}

/// Whom `me` attacks now, within `within` metres; `None` = nobody (a guard then keeps
/// station on its charge).
pub fn choose(
    w: &World,
    me: ShipId,
    st: &mut AiState,
    tactics: &Tactics,
    prefer: &[(Selector, f32)],
    within: f32,
) -> Option<ShipId> {
    if let Some((goal, object)) = st.goal.and_then(|g| objective(w, me, &g).map(|o| (g, o))) {
        return match goal.share {
            Some(share) => share_of(w, me, st, &goal, share, object, prefer),
            None => with_goal(w, me, &goal, object, tactics),
        };
    }
    fight(w, me, st, prefer, within, |_| true)
}

/// [`choose`] for a pilot whose goal draws only part of its group.
fn share_of(
    w: &World,
    me: ShipId,
    st: &mut AiState,
    goal: &Goal,
    share: Share,
    object: ShipId,
    prefer: &[(Selector, f32)],
) -> Option<ShipId> {
    let group = w.groups.get(goal.group)?;
    let current = w.get(me)?.target.filter(|&t| valid(w, me, t));
    // Whoever is on the goal stays on it.
    if current.is_some_and(|t| group.contains(&t)) {
        return current;
    }
    // A pilot rolls when it has to choose: with no target, or one that others crowd.
    if current.is_none_or(|t| st.retarget_clock <= TICK && crowded(w, me, t)) {
        let on_it: usize = group.iter().map(|&t| attackers_on(w, t, Some(me))).sum();
        if on_it < share.attackers && super::ai::next_random(&mut st.rng) < share.chance {
            return Some(object);
        }
    }
    // The others leave the goal alone while there is anyone else to fight, however far off:
    // otherwise a distant defender would send them all to it.
    fight(w, me, st, prefer, f32::MAX, |t| !group.contains(&t)).or((share.attackers > 0).then_some(object))
}

/// Fights whoever is near among those `allow` accepts: the present target while it is not
/// crowded, else the best free one, else the crowd.
fn fight(
    w: &World,
    me: ShipId,
    st: &mut AiState,
    prefer: &[(Selector, f32)],
    within: f32,
    allow: impl Fn(ShipId) -> bool,
) -> Option<ShipId> {
    let current = w.get(me)?.target.filter(|&t| valid(w, me, t));
    st.retarget_clock -= TICK;
    if let Some(t) = current {
        if st.retarget_clock > 0.0 || !crowded(w, me, t) {
            return Some(t);
        }
    }
    // Pilots look at different moments, so two of them do not both leave a target that has
    // only one attacker too many.
    st.retarget_clock = RETARGET_EVERY * (0.8 + 0.4 * ((me.index % 5) as f32 / 4.0));
    let free =
        targeting::preferred_among(w, me, prefer, |t| allow(t) && !crowded(w, me, t)).filter(|(_, d)| *d < within);
    // Nobody free: stay, or join the crowd (the original does the same).
    free.map(|(t, _)| t)
        .or(current)
        .or_else(|| targeting::preferred_among(w, me, prefer, &allow).filter(|(_, d)| *d < within).map(|(t, _)| t))
}

/// [`choose`] for a pilot with a goal whose `object` is still there.
fn with_goal(w: &World, me: ShipId, goal: &Goal, object: ShipId, tactics: &Tactics) -> Option<ShipId> {
    let ship = w.get(me)?;
    let centre = w.get(object)?.position;
    let leash = goal.leash.unwrap_or(tactics.leash);
    let respond = goal.respond.unwrap_or(tactics.respond);
    let in_group = |t: ShipId| w.groups.get(goal.group).is_some_and(|g| g.contains(&t));
    let from_centre = |t: ShipId| w.get(t).map_or(f32::MAX, |s| s.position.distance(centre));
    let near_enough = ship.position.distance(centre) < leash;
    // A fight already going on lasts as long as both are inside the leash.
    let fighting = ship.target.filter(|&t| !in_group(t) && valid(w, me, t) && is_craft(w, t));
    if let Some(t) = fighting.filter(|&t| near_enough && from_centre(t) < leash) {
        return Some(t);
    }
    // Is there someone to turn on? A little inside the leash, so that a fight that has just
    // been given up at its edge does not start again at once.
    let threat = near_enough
        .then(|| {
            targeting::preferred_among(w, me, &[], |t| {
                if in_group(t) || !is_craft(w, t) || from_centre(t) > leash * 0.8 || crowded(w, me, t) {
                    return false;
                }
                let o = &w.ships[t.index as usize];
                match goal.kind {
                    // Raiders turn on whoever comes for them.
                    GoalKind::Attack => {
                        let after_me = o.target == Some(me) || ship.since_hit < UNDER_FIRE;
                        after_me && o.position.distance(ship.position) < respond
                    }
                    // Guards meet what is near their charge or near them, or has it in its sights.
                    GoalKind::Guard => {
                        from_centre(t) < respond
                            || o.position.distance(ship.position) < respond
                            || o.target.is_some_and(in_group)
                    }
                }
            })
        })
        .flatten()
        .map(|(t, _)| t);
    threat.or((goal.kind == GoalKind::Attack).then_some(object))
}

/// The craft `me` flies in formation behind now, if its flight is formed up: the first of
/// the flight still in the battle. `None` = `me` leads, flies alone, or has broken off.
///
/// Breaking and rejoining use two distances (`break_at` < `rejoin_at`), so a pilot on the
/// edge of one does not flicker between the two; [`AiState::loose`] remembers which side
/// of them it is on.
pub fn flight_leader(w: &World, me: ShipId, st: &mut AiState, tactics: &Tactics) -> Option<ShipId> {
    let ship = w.get(me)?;
    let mates = w.groups.get(st.flight?)?;
    let leader = mates.iter().copied().find(|&id| is_craft(w, id))?;
    if leader == me {
        return None;
    }
    let near = targeting::nearest_hostile(w, me)
        .map_or(f32::MAX, |t| w.ships[t.index as usize].position.distance(ship.position));
    let hit = mates.iter().any(|&id| w.get(id).is_some_and(|s| s.since_hit < UNDER_FIRE));
    if near < tactics.break_at || hit {
        st.loose = true;
    } else if near > tactics.rejoin_at {
        st.loose = false;
    }
    (!st.loose).then_some(leader)
}

/// True when `me` leads a flight with another member still formed up on it: it then flies
/// a little slower, so that they can keep their places.
pub fn has_followers(w: &World, me: ShipId, st: &AiState) -> bool {
    let Some(mates) = st.flight.and_then(|f| w.groups.get(f)) else { return false };
    mates.iter().any(|&id| {
        id != me
            && is_craft(w, id)
            && w.get(id).is_some_and(|s| matches!(&s.pilot, super::Pilot::Ai(a) if !a.loose && a.flight.is_some()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::Attackers;
    use crate::sim::ai::Behaviour;
    use crate::sim::test_support::world;
    use crate::sim::Pilot;
    use glam::{Quat, Vec3};
    use std::sync::Arc;

    /// Adds a ship; red ones are AI attackers, blue ones are flown from outside.
    fn add(w: &mut World, red: bool, at: Vec3) -> ShipId {
        let (class, faction) = if red { ("raider", "red") } else { ("fighter", "blue") };
        let (c, f) = (w.rules.ship_id(class).unwrap(), w.rules.faction_id(faction).unwrap());
        let pilot = if red { Pilot::Ai(AiState::new(Behaviour::Enemy, None, Vec3::ZERO)) } else { Pilot::External };
        w.spawn(c, f, "s", at, Quat::IDENTITY, pilot)
    }

    fn attack_goal(group: usize) -> Goal {
        Goal { kind: GoalKind::Attack, group, leash: Some(3000.0), respond: Some(2000.0), share: None }
    }

    /// A raider's choice with `goal`, remembering it as the ship's target as `think` does.
    fn look(w: &mut World, me: ShipId, goal: Goal) -> Option<ShipId> {
        let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
        st.goal = Some(goal);
        let t = choose(w, me, &mut st, &Tactics::default(), &[], 8000.0);
        w.get_mut(me).unwrap().target = t;
        t
    }

    #[test]
    fn a_raider_turns_on_a_defender_and_goes_back_when_drawn_too_far() {
        let mut w = world();
        let freighter = add(&mut w, false, Vec3::ZERO);
        let defender = add(&mut w, false, Vec3::new(0.0, 0.0, 900.0));
        let me = add(&mut w, true, Vec3::new(0.0, 0.0, 1000.0));
        w.groups = vec![vec![freighter]];
        let goal = attack_goal(0);
        // The defender is nearer, but has not come for it yet.
        assert_eq!(look(&mut w, me, goal), Some(freighter));
        w.get_mut(defender).unwrap().target = Some(me);
        assert_eq!(look(&mut w, me, goal), Some(defender), "targeted: it turns to fight");
        // The fight goes on up to the leash, although the defender looks elsewhere now...
        w.get_mut(defender).unwrap().target = None;
        w.get_mut(defender).unwrap().position.z = 2900.0;
        w.get_mut(me).unwrap().position.z = 2800.0;
        assert_eq!(look(&mut w, me, goal), Some(defender));
        // ...and no farther.
        w.get_mut(defender).unwrap().position.z = 3100.0;
        w.get_mut(defender).unwrap().target = Some(me);
        assert_eq!(look(&mut w, me, goal), Some(freighter), "back to the freighter");
        // Just inside the leash is not yet near enough to start again.
        w.get_mut(defender).unwrap().position.z = 2700.0;
        assert_eq!(look(&mut w, me, goal), Some(freighter));
        w.get_mut(defender).unwrap().position.z = 2300.0;
        w.get_mut(me).unwrap().position.z = 1500.0;
        assert_eq!(look(&mut w, me, goal), Some(defender), "the defenders are back at an appropriate distance");
    }

    #[test]
    fn a_goal_that_is_gone_leaves_an_ordinary_fighter() {
        let mut w = world();
        let freighter = add(&mut w, false, Vec3::ZERO);
        let other = add(&mut w, false, Vec3::new(500.0, 0.0, 0.0));
        let me = add(&mut w, true, Vec3::new(0.0, 0.0, 1000.0));
        w.groups = vec![vec![freighter]];
        assert_eq!(look(&mut w, me, attack_goal(0)), Some(freighter));
        w.get_mut(freighter).unwrap().alive = false;
        assert_eq!(look(&mut w, me, attack_goal(0)), Some(other));
    }

    #[test]
    fn a_guard_meets_what_comes_near_its_charge_and_lets_it_go() {
        let mut w = world();
        let ward = add(&mut w, true, Vec3::ZERO);
        let me = add(&mut w, true, Vec3::new(100.0, 0.0, 0.0));
        let foe = add(&mut w, false, Vec3::new(0.0, 0.0, 5000.0));
        w.groups = vec![vec![ward]];
        let goal = Goal { kind: GoalKind::Guard, ..attack_goal(0) };
        assert_eq!(look(&mut w, me, goal), None, "too far off: it stays in formation");
        w.get_mut(foe).unwrap().position.z = 1500.0;
        assert_eq!(look(&mut w, me, goal), Some(foe));
        w.get_mut(foe).unwrap().position.z = 3500.0;
        assert_eq!(look(&mut w, me, goal), None, "beyond the leash");
    }

    #[test]
    fn a_shared_goal_draws_no_more_than_its_limit() {
        let mut w = world();
        let base = add(&mut w, false, Vec3::ZERO);
        let foe = add(&mut w, false, Vec3::new(0.0, 0.0, 5000.0));
        let raiders: Vec<ShipId> = (0..4).map(|i| add(&mut w, true, Vec3::new(i as f32 * 50.0, 0.0, 1000.0))).collect();
        w.groups = vec![vec![base]];
        let with = |chance: f32, attackers: usize| Goal { share: Some(Share { chance, attackers }), ..attack_goal(0) };
        // Each looks in turn; the base is much nearer than the fighter.
        let mut on_base = |goal: Goal| {
            raiders.iter().for_each(|&r| w.get_mut(r).unwrap().target = None);
            let picks: Vec<_> = raiders.iter().map(|&r| look(&mut w, r, goal)).collect();
            assert!(picks.iter().all(|t| *t == Some(base) || *t == Some(foe)));
            // A second look changes nobody's mind.
            let again: Vec<_> = raiders.iter().map(|&r| look(&mut w, r, goal)).collect();
            assert_eq!(picks, again);
            picks.iter().filter(|t| **t == Some(base)).count()
        };
        assert_eq!(on_base(with(1.0, 2)), 2);
        assert_eq!(on_base(with(1.0, 9)), 4);
        assert_eq!(on_base(with(0.0, 9)), 0, "never chosen: they fight the farther ship");
        assert_eq!(on_base(with(1.0, 0)), 0, "a limit of none");
        // With nobody else left the goal is still theirs, unless nobody may attack it.
        w.get_mut(foe).unwrap().alive = false;
        w.get_mut(raiders[0]).unwrap().target = None;
        assert_eq!(look(&mut w, raiders[0], with(0.0, 9)), Some(base));
        w.get_mut(raiders[0]).unwrap().target = None;
        assert_eq!(look(&mut w, raiders[0], with(1.0, 0)), None);
    }

    #[test]
    fn a_crowded_target_sends_the_next_pilot_to_another() {
        let mut w = world();
        let mut r = (*w.rules).clone();
        r.flight.attackers = Some(Attackers { player: 1, other: 1 });
        w.rules = Arc::new(r);
        let near = add(&mut w, false, Vec3::ZERO);
        let far = add(&mut w, false, Vec3::new(0.0, 0.0, -2000.0));
        let first = add(&mut w, true, Vec3::new(0.0, 0.0, 900.0));
        let me = add(&mut w, true, Vec3::new(0.0, 0.0, 1000.0));
        w.get_mut(first).unwrap().target = Some(near);
        assert_eq!(attackers_on(&w, near, None), 1);
        let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
        let pick = |w: &World, st: &mut AiState| choose(w, me, st, &Tactics::default(), &[], 8000.0);
        assert_eq!(pick(&w, &mut st), Some(far));
        // With no other target it joins in rather than doing nothing.
        w.get_mut(far).unwrap().alive = false;
        assert_eq!(pick(&w, &mut st), Some(near));
    }

    #[test]
    fn a_flight_breaks_near_the_enemy_and_forms_up_again() {
        let mut w = world();
        let lead = add(&mut w, true, Vec3::ZERO);
        let me = add(&mut w, true, Vec3::new(80.0, 0.0, 0.0));
        let foe = add(&mut w, false, Vec3::new(0.0, 0.0, 6000.0));
        w.groups = vec![vec![lead, me]];
        // Newly made ships have never been hit.
        let t = Tactics { break_at: 2000.0, rejoin_at: 4000.0, ..Tactics::default() };
        let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
        st.flight = Some(0);
        assert_eq!(flight_leader(&w, me, &mut st, &t), Some(lead));
        w.get_mut(foe).unwrap().position.z = 1900.0;
        assert_eq!(flight_leader(&w, me, &mut st, &t), None);
        w.get_mut(foe).unwrap().position.z = 3000.0;
        assert_eq!(flight_leader(&w, me, &mut st, &t), None, "between the two distances it stays loose");
        w.get_mut(foe).unwrap().position.z = 5000.0;
        assert_eq!(flight_leader(&w, me, &mut st, &t), Some(lead));
        // A hit on any of them breaks it, and the next in line leads when the leader is lost.
        w.get_mut(lead).unwrap().since_hit = 0.5;
        assert_eq!(flight_leader(&w, me, &mut st, &t), None);
        w.get_mut(lead).unwrap().alive = false;
        st.loose = false;
        assert_eq!(flight_leader(&w, me, &mut st, &t), None, "now it leads itself");
    }
}
