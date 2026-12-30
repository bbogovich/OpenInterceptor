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
//! Two errands go before all of these: shooting down a bomb in flight ([`intercept`]) and
//! destroying a mate that has been shot helpless ([`finish_crippled`]).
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

/// What a pilot was sent to do. The ships are named by a *group*, an index into
/// [`World::groups`], not listed here: more of them may arrive during the battle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Goal {
    pub kind: GoalKind,
    pub group: usize,
    /// The mission's own distances (`goal: {leash:, respond:}`); `None` = the behaviour's.
    pub leash: Option<f32>,
    pub respond: Option<f32>,
    /// Guards: enemies nearer to the guard than this come first, then the one nearest to
    /// its charge.
    pub near_me: Option<f32>,
    /// Only part of the group goes for it ([`share_of`]); `None` = all of them, on a leash.
    pub share: Option<Share>,
    /// How many stay on the goal while the others turn on a defender ([`keeps_at_it`]).
    pub at_least: usize,
    /// Where a tug brings what it takes: a group like `group` (`goal: {take: …, to: frigate}`).
    pub to: Option<usize>,
    /// A tug takes what it can of the group at once, without waiting for it to be disabled
    /// (the order `steal_cargo`).
    pub cargo: bool,
}

/// The two kinds of goal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalKind {
    /// Destroy (or cripple) the group's ships.
    Attack,
    /// Keep the group's ships from harm.
    Guard,
    /// Disable the group's ships, and leave them alone once they are: a tug fetches them.
    Take,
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

/// The `n`th ship of the goal's group still in the battle, counted round and round.
pub fn in_turn(w: &World, goal: &Goal, n: usize) -> Option<ShipId> {
    let here = || w.groups.get(goal.group).into_iter().flatten().copied().filter(|id| w.get(*id).is_some());
    here().nth(n % here().count().max(1))
}

/// How many AI pilots hostile to `target` have it as their target, `me` not counted.
pub fn attackers_on(w: &World, target: ShipId, me: Option<ShipId>) -> usize {
    count_attackers(w, target, me, true)
}

/// [`attackers_on`]; without `guns` only those that fly count, not turrets, batteries and mines.
fn count_attackers(w: &World, target: ShipId, me: Option<ShipId>, guns: bool) -> usize {
    let Some(t) = w.get(target) else { return 0 };
    // A pilot shooting off a ship's modules is on that ship.
    let after = |s: &super::Ship| {
        matches!(&s.pilot, super::Pilot::Ai(a) if a.stripping == Some(target)) || s.target == Some(target)
    };
    w.ships
        .iter()
        .enumerate()
        .filter(|(i, s)| {
            s.alive
                && after(s)
                && (guns || (s.mount.is_none() && w.rules.ship(s.class).max_speed > 1.0))
                && me.is_none_or(|m| m.index as usize != *i)
                && matches!(s.pilot, super::Pilot::Ai(_))
                && w.rules.hostile(s.faction, t.faction)
        })
        .count()
}

/// True when a ship (or a module) can shoot.
pub fn armed(w: &World, s: &super::Ship) -> bool {
    !w.rules.ship(s.class).beams.is_empty() || s.missiles.iter().any(|(_, n)| *n > 0)
}

/// How many armed modules stand on `hub`.
pub fn guns_on(w: &World, hub: ShipId) -> usize {
    let on = |s: &&super::Ship| s.alive && s.mount.is_some_and(|(h, _, _)| h == hub);
    w.ships.iter().filter(on).filter(|s| armed(w, s)).count()
}

/// `tactics.modules_first`: what `me` shoots at when it is after the capital ship `target`: the nearest armed
/// module on it, else the nearest other one, else the ship itself. Containers are left to
/// those who want them whole.
pub fn part_of(w: &World, me: ShipId, target: ShipId) -> ShipId {
    let Some(at) = w.get(me).map(|s| s.position) else { return target };
    if w.get(target).is_none_or(|t| w.rules.ship(t.class).kind != crate::content::rules::ShipKind::Capital) {
        return target;
    }
    let on = |(_, s): &(usize, &super::Ship)| {
        s.alive && s.mount.is_some_and(|(h, _, _)| h == target) && !w.rules.ship(s.class).cargo
    };
    let nearest = w.ships.iter().enumerate().filter(on).min_by(|(_, a), (_, b)| {
        // `false` sorts before `true`: armed ones first.
        (!armed(w, a))
            .cmp(&!armed(w, b))
            .then(a.position.distance_squared(at).total_cmp(&b.position.distance_squared(at)))
    });
    nearest.map_or(target, |(i, _)| w.id_of(i))
}

/// Whom `me` is after: the ship whose modules it is shooting off, or its target.
fn present(w: &World, me: ShipId, st: &AiState) -> Option<ShipId> {
    st.stripping.filter(|t| w.get(*t).is_some()).or(w.get(me)?.target)
}

/// True when `target` already has as many attackers as `flight.attackers` allows.
fn crowded(w: &World, me: ShipId, target: ShipId) -> bool {
    let Some(limit) = &w.rules.flight.attackers else { return false };
    let player = w.get(target).is_some_and(|t| t.is_player());
    count_attackers(w, target, Some(me), limit.guns) >= if player { limit.player } else { limit.other }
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
        // Stopped: it is the tug's now, and the others keep the defenders off.
        if goal.kind == GoalKind::Take && w.get(object).is_some_and(|s| s.disabled) {
            let group = w.groups.get(goal.group);
            return fight(w, me, st, prefer, f32::MAX, |t| !group.is_some_and(|g| g.contains(&t)));
        }
        return match goal.share {
            Some(share) => share_of(w, me, st, &goal, share, object, prefer),
            None if keeps_at_it(w, me, st, &goal) => Some(object),
            None => with_goal(w, me, st, &goal, object, tactics),
        };
    }
    fight(w, me, st, prefer, within, |_| true)
}

/// Whether `me` is one of those who stay on the goal (`goal: {attack: …, at_least: 1}`)
/// whoever comes for them: without it a single defender could draw a whole raid away.
fn keeps_at_it(w: &World, me: ShipId, st: &AiState, goal: &Goal) -> bool {
    if goal.kind == GoalKind::Guard || goal.at_least == 0 {
        return false;
    }
    let Some(group) = w.groups.get(goal.group) else { return false };
    let others: usize = group.iter().map(|&t| attackers_on(w, t, Some(me))).sum();
    let on_it = present(w, me, st).is_some_and(|t| group.contains(&t));
    // Pilots decide all at once, so they come and go in turns (see `share_of`).
    (others < goal.at_least && (on_it || my_turn(w, me))) || (on_it && others == goal.at_least && !my_turn(w, me))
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
    let current = present(w, me, st).filter(|&t| valid(w, me, t));
    // Whoever is on the goal stays on it.
    if current.is_some_and(|t| group.contains(&t)) {
        return current;
    }
    // A pilot rolls when it has to choose: with no target, or one that others crowd.
    // All pilots decide at once ([`super::ai::think`]), so they choose in turns: otherwise
    // several would find a place free in the same tick and all take it.
    let on_it: usize = group.iter().map(|&t| attackers_on(w, t, Some(me))).sum();
    let mine = my_turn(w, me);
    if current.is_none() && !mine {
        return None;
    }
    if mine && on_it < share.at_least.min(share.attackers) {
        return Some(object);
    }
    if mine
        && current.is_none_or(|t| crowded(w, me, t))
        && on_it < share.attackers
        && super::ai::next_random(&mut st.rng) < share.chance
    {
        return Some(object);
    }
    // The others leave the goal alone while there is anyone else to fight, however far off:
    // otherwise a distant defender would send them all to it.
    fight(w, me, st, prefer, f32::MAX, |t| !group.contains(&t)).or((share.attackers > 0).then_some(object))
}

/// Whether it is `me`'s turn to choose: each ship has one tick in as many as there are ships.
fn my_turn(w: &World, me: ShipId) -> bool {
    let tick = (w.time / TICK as f64).round() as usize;
    tick % w.ships.len().max(1) == me.index as usize
}

/// A pilot's part in stopping a bomb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BombDuty {
    /// Shoot it down.
    Shoot,
    /// Fly with whoever does.
    Cover,
}

/// Whether `me` is to go for a hostile bomb in flight (a missile with `intercept:`), and
/// the place and velocity of what it then flies at: the bomb, or the mate it covers.
///
/// The nearest free craft of the side goes, one each tick until there are enough. Those
/// sent keep at it until the bomb is gone (the original's `0x582e91`, flight README §17.1).
pub fn intercept(w: &World, me: ShipId, st: &mut AiState) -> Option<(BombDuty, glam::Vec3, glam::Vec3)> {
    let ship = w.get(me)?;
    let bomb = w
        .missiles
        .iter()
        .filter(|m| !m.decoy && m.hp > 0.0 && w.rules.hostile(ship.faction, m.faction))
        .filter(|m| w.rules.missiles[m.class.0 as usize].intercept[0] > 0)
        .min_by(|a, b| {
            a.position.distance_squared(ship.position).total_cmp(&b.position.distance_squared(ship.position))
        });
    let Some(bomb) = bomb else {
        st.bomb = None;
        return None;
    };
    let [ships, escorts] = w.rules.missiles[bomb.class.0 as usize].intercept;
    // The mates that could go, with what each does now and how far it is.
    let mates = || {
        w.ships.iter().enumerate().filter_map(|(i, s)| match &s.pilot {
            super::Pilot::Ai(a) if s.alive && s.faction == ship.faction && i != me.index as usize => {
                let flies = is_craft(w, w.id_of(i)) && a.behaviour == super::ai::Behaviour::Enemy;
                flies.then_some((i, s, a.bomb))
            }
            _ => None,
        })
    };
    if st.bomb.is_none() {
        let on = |duty: BombDuty| mates().filter(|(_, _, b)| *b == Some(duty)).count();
        let shooting = on(BombDuty::Shoot);
        let duty = if shooting < ships {
            BombDuty::Shoot
        } else if on(BombDuty::Cover) < escorts {
            BombDuty::Cover
        } else {
            return None;
        };
        let rank = |i: usize, s: &super::Ship| (s.position.distance(bomb.position), i);
        let mine = rank(me.index as usize, ship);
        if mates().any(|(i, s, b)| b.is_none() && rank(i, s) < mine) {
            return None;
        }
        st.bomb = Some(duty);
    }
    match st.bomb? {
        BombDuty::Shoot => Some((BombDuty::Shoot, bomb.position, bomb.velocity)),
        BombDuty::Cover => {
            let lead = mates()
                .filter(|(_, _, b)| *b == Some(BombDuty::Shoot))
                .min_by(|a, b| {
                    let d = |s: &super::Ship| s.position.distance_squared(ship.position);
                    d(a.1).total_cmp(&d(b.1))
                })
                .map(|(_, s, _)| (BombDuty::Cover, s.position, s.velocity));
            // Nobody left to cover: free to take the shooter's place next tick.
            if lead.is_none() {
                st.bomb = None;
            }
            lead
        }
    }
}

/// `flight.finish_own`: when an AI craft has been shot helpless, its nearest mate may be
/// sent to destroy it, so that nobody salvages or captures it. (The original: a crippled
/// ship leaves its side's roster and joins the enemy list, `0x5840c9`, flight README §17.4.)
/// Decided once each time a craft is crippled by a hit.
pub fn finish_crippled(w: &mut World) {
    let chance = w.rules.flight.finish_own;
    let under_fire = w.rules.flight.ai.under_fire;
    if chance <= 0.0 {
        return;
    }
    for i in 0..w.ships.len() {
        let s = &mut w.ships[i];
        let (alive, disabled, hit) = (s.alive, s.disabled, s.since_hit < under_fire);
        let (at, faction) = (s.position, s.faction);
        let super::Pilot::Ai(a) = &mut s.pilot else { continue };
        if !disabled {
            a.given_up = false; // repaired: it may be crippled again
            continue;
        }
        if !alive || a.given_up || a.behaviour != super::ai::Behaviour::Enemy {
            continue;
        }
        a.given_up = true;
        if !hit || w.random() >= chance {
            continue;
        }
        let id = w.id_of(i);
        let near = (0..w.ships.len())
            .filter(|&k| k != i && w.ships[k].alive && w.ships[k].faction == faction)
            .filter(|&k| is_craft(w, w.id_of(k)))
            .filter(|&k| matches!(&w.ships[k].pilot, super::Pilot::Ai(a) if a.behaviour == super::ai::Behaviour::Enemy))
            .min_by(|&a, &b| {
                let d = |k: usize| w.ships[k].position.distance_squared(at);
                d(a).total_cmp(&d(b))
            });
        if let Some(super::Pilot::Ai(a)) = near.map(|k| &mut w.ships[k].pilot) {
            a.finish = Some(id);
        }
    }
}

/// The crippled mate this pilot is still to destroy.
pub fn to_finish(w: &World, st: &mut AiState) -> Option<ShipId> {
    st.finish = st.finish.filter(|&id| w.get(id).is_some_and(|s| s.disabled));
    st.finish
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
    let current = present(w, me, st).filter(|&t| valid(w, me, t) && allow(t));
    st.retarget_clock -= TICK;
    if let Some(t) = current {
        if st.retarget_clock > 0.0 || !crowded(w, me, t) {
            return Some(t);
        }
    }
    // Pilots look at different moments, so two of them do not both leave a target that has
    // only one attacker too many.
    st.retarget_clock = w.rules.flight.ai.retarget_every * (0.8 + 0.4 * ((me.index % 5) as f32 / 4.0));
    let free =
        targeting::preferred_among(w, me, prefer, |t| allow(t) && !crowded(w, me, t)).filter(|(_, d)| *d < within);
    // Nobody free: stay, or join the crowd (the original does the same).
    free.map(|(t, _)| t)
        .or(current)
        .or_else(|| targeting::preferred_among(w, me, prefer, &allow).filter(|(_, d)| *d < within).map(|(t, _)| t))
}

/// [`choose`] for a pilot with a goal whose `object` is still there.
fn with_goal(w: &World, me: ShipId, st: &AiState, goal: &Goal, object: ShipId, tactics: &Tactics) -> Option<ShipId> {
    let ship = w.get(me)?;
    let centre = w.get(object)?.position;
    let leash = goal.leash.unwrap_or(tactics.leash);
    let respond = goal.respond.unwrap_or(tactics.respond);
    let in_group = |t: ShipId| w.groups.get(goal.group).is_some_and(|g| g.contains(&t));
    let from_centre = |t: ShipId| w.get(t).map_or(f32::MAX, |s| s.position.distance(centre));
    let near_enough = ship.position.distance(centre) < leash;
    // A fight already going on lasts as long as both are inside the leash.
    let fighting = present(w, me, st).filter(|&t| !in_group(t) && valid(w, me, t) && is_craft(w, t));
    if let Some(t) = fighting.filter(|&t| near_enough && from_centre(t) < leash) {
        return Some(t);
    }
    // The original's escorts: whoever is near the guard and has nobody on it, else whoever
    // is nearest to the charge, however many are on that one.
    if let (GoalKind::Guard, Some(near)) = (goal.kind, goal.near_me) {
        let open = |t: ShipId| !in_group(t) && is_craft(w, t) && from_centre(t) < leash;
        let own = targeting::preferred_among(w, me, &[], |t| open(t) && attackers_on(w, t, Some(me)) == 0);
        return own.filter(|(_, d)| *d < near).map(|(t, _)| t).or_else(|| {
            let all = w.live_ids().into_iter().filter(|&t| valid(w, me, t) && open(t));
            all.min_by(|&a, &b| from_centre(a).total_cmp(&from_centre(b)))
        });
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
                    GoalKind::Attack | GoalKind::Take => {
                        let after_me = o.target == Some(me) || ship.since_hit < w.rules.flight.ai.under_fire;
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
    threat.or((goal.kind != GoalKind::Guard).then_some(object))
}

/// True when `me` wants `t` whole: its goal is to take it.
pub fn takes(w: &World, st: &AiState, t: ShipId) -> bool {
    let mine = st.goal.filter(|g| g.kind == GoalKind::Take);
    mine.and_then(|g| w.groups.get(g.group)).is_some_and(|g| g.contains(&t))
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
    let hit = mates.iter().any(|&id| w.get(id).is_some_and(|s| s.since_hit < w.rules.flight.ai.under_fire));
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
        Goal {
            cargo: false,
            kind: GoalKind::Attack,
            group,
            leash: Some(3000.0),
            respond: Some(2000.0),
            near_me: None,
            share: None,
            at_least: 0,
            to: None,
        }
    }

    /// A raider's choice with `goal`, remembering it as the ship's target as `think` does.
    fn look(w: &mut World, me: ShipId, goal: Goal) -> Option<ShipId> {
        let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
        st.goal = Some(goal);
        // Its turn to choose (`my_turn`).
        w.time = me.index as f64 * TICK as f64;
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
    fn some_stay_on_the_goal_whoever_comes_for_them() {
        let mut w = world();
        let base = add(&mut w, false, Vec3::ZERO);
        let raiders: Vec<ShipId> = (0..3).map(|i| add(&mut w, true, Vec3::new(i as f32 * 60.0, 0.0, 1000.0))).collect();
        w.groups = vec![vec![base]];
        let on_base = |w: &mut World, goal: Goal| {
            for _ in 0..3 {
                for &r in &raiders {
                    look(w, r, goal);
                }
            }
            attackers_on(w, base, None)
        };
        let goal = |at_least| Goal { at_least, ..attack_goal(0) };
        assert_eq!(on_base(&mut w, goal(1)), 3, "all of them, while nobody comes");
        for &r in &raiders {
            let d = add(&mut w, false, Vec3::new(0.0, 0.0, 1300.0));
            w.get_mut(d).unwrap().target = Some(r);
        }
        assert_eq!(on_base(&mut w, goal(1)), 1);
        assert_eq!(on_base(&mut w, goal(0)), 0, "each has a defender of its own");
        assert_eq!(on_base(&mut w, goal(2)), 2, "and back to it");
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
        let with = |chance: f32, attackers: usize| Goal {
            share: Some(Share { chance, attackers, at_least: 0 }),
            ..attack_goal(0)
        };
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
    fn pilots_deciding_in_the_same_tick_keep_to_the_limit() {
        // The whole step: every pilot thinks before any of their choices is seen.
        let mut w = world();
        let base = add(&mut w, false, Vec3::ZERO);
        add(&mut w, false, Vec3::new(0.0, 0.0, 6000.0));
        let raiders: Vec<ShipId> = (0..5).map(|i| add(&mut w, true, Vec3::new(i as f32 * 90.0, 0.0, 3000.0))).collect();
        w.groups = vec![vec![base]];
        let share = Some(Share { chance: 0.0, attackers: 2, at_least: 1 });
        let goal = Goal { share, ..attack_goal(0) };
        for &r in &raiders {
            if let Pilot::Ai(st) = &mut w.get_mut(r).unwrap().pilot {
                st.goal = Some(goal);
            }
        }
        for _ in 0..30 {
            w.step();
            assert!(attackers_on(&w, base, None) <= 2);
        }
        assert_eq!(attackers_on(&w, base, None), 1, "nobody rolls it, and one goes all the same");
    }

    #[test]
    fn an_escort_with_nobody_near_goes_for_whoever_is_nearest_its_charge() {
        let mut w = world();
        let ward = add(&mut w, true, Vec3::ZERO);
        let me = add(&mut w, true, Vec3::new(6000.0, 0.0, 0.0));
        let close = add(&mut w, false, Vec3::new(9000.0, 0.0, 0.0));
        let at_ward = add(&mut w, false, Vec3::new(-1000.0, 0.0, 0.0));
        w.groups = vec![vec![ward]];
        let goal = Goal { kind: GoalKind::Guard, near_me: Some(3500.0), leash: Some(40_000.0), ..attack_goal(0) };
        assert_eq!(look(&mut w, me, goal), Some(close), "3 km from the escort");
        w.get_mut(me).unwrap().target = None;
        w.get_mut(close).unwrap().position.x = 10_000.0;
        assert_eq!(look(&mut w, me, goal), Some(at_ward), "4 km: now the freighter's nearest enemy counts");
    }

    #[test]
    fn a_crippled_ship_is_finished_by_its_nearest_mate_once() {
        let mut w = world();
        let mut r = (*w.rules).clone();
        r.flight.finish_own = 1.0;
        w.rules = Arc::new(r);
        let hurt = add(&mut w, true, Vec3::ZERO);
        let near = add(&mut w, true, Vec3::new(500.0, 0.0, 0.0));
        let far = add(&mut w, true, Vec3::new(900.0, 0.0, 0.0));
        let order = |w: &mut World, id: ShipId| match &mut w.get_mut(id).unwrap().pilot {
            Pilot::Ai(st) => st.finish.take(),
            _ => None,
        };
        finish_crippled(&mut w);
        assert_eq!(order(&mut w, near), None, "nobody is crippled");
        w.get_mut(hurt).unwrap().disabled = true;
        w.get_mut(hurt).unwrap().since_hit = 0.0;
        finish_crippled(&mut w);
        assert_eq!((order(&mut w, near), order(&mut w, far)), (Some(hurt), None));
        finish_crippled(&mut w);
        assert_eq!(order(&mut w, near), None, "decided once");
        // One that came crippled, not shot so in this fight, is left alone.
        let wreck = add(&mut w, true, Vec3::new(400.0, 0.0, 0.0));
        w.get_mut(wreck).unwrap().disabled = true;
        finish_crippled(&mut w);
        assert_eq!(order(&mut w, near), None);
        // The errand ends when the mate is repaired or gone.
        let mut st = AiState::new(Behaviour::Enemy, None, Vec3::ZERO);
        st.finish = Some(hurt);
        assert_eq!(to_finish(&w, &mut st), Some(hurt));
        w.get_mut(hurt).unwrap().disabled = false;
        assert_eq!((to_finish(&w, &mut st), st.finish), (None, None));
    }

    #[test]
    fn the_nearest_ships_go_for_a_bomb_and_the_rest_fight_on() {
        let mut w = world();
        let mut r = (*w.rules).clone();
        let mut bomb = r.missiles[0].clone();
        (bomb.id, bomb.fuse, bomb.speed, bomb.hit_points, bomb.intercept) = ("bomb".into(), 60.0, 100.0, 10.0, [1, 1]);
        r.missiles.push(bomb);
        r.flight.beams_hit_missiles = Some((1.0, 6.0));
        let class = crate::content::rules::MissileId(r.missiles.len() as u16 - 1);
        w.rules = Arc::new(r);
        let player = add(&mut w, false, Vec3::new(0.0, 0.0, -4000.0));
        let raiders: Vec<ShipId> =
            (0..4).map(|i| add(&mut w, true, Vec3::new(i as f32 * 150.0, 0.0, 1500.0))).collect();
        let faction = w.get(player).unwrap().faction;
        w.missiles.push(crate::sim::Missile::new(class, player, faction, None, Vec3::ZERO, Vec3::Z * -100.0, 60.0));
        w.missiles[0].hp = 10.0;
        let duty = |w: &World, id: ShipId| match &w.get(id).unwrap().pilot {
            Pilot::Ai(st) => st.bomb,
            _ => None,
        };
        for _ in 0..5 {
            w.step();
        }
        let duties: Vec<_> = raiders.iter().map(|&r| duty(&w, r)).collect();
        assert_eq!(duties, [Some(BombDuty::Shoot), Some(BombDuty::Cover), None, None]);
        // It is shot down long before its fuse, does not count as gone off, and all are free.
        let mut ticks = 0;
        while !w.missiles.is_empty() && ticks < 40 * 60 {
            w.step();
            ticks += 1;
        }
        assert!(w.missiles.is_empty() && w.nova_at.is_none(), "after {ticks} ticks");
        w.step();
        assert!(raiders.iter().all(|&r| w.get(r).is_none() || duty(&w, r).is_none()));
    }

    #[test]
    fn a_crowded_target_sends_the_next_pilot_to_another() {
        let mut w = world();
        let mut r = (*w.rules).clone();
        r.flight.attackers = Some(Attackers { player: 1, other: 1, guns: true });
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
