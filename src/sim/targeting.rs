//! # Target selection
//!
//! The original game's targeting keys, as pure functions over the world:
//!
//! | Key | Function |
//! |---|---|
//! | `T` / `Y` | [`cycle`] forwards / backwards through every object |
//! | `R` | [`nearest_hostile`] |
//! | `G` | [`in_sights`] — the object closest to the centre of view |
//!
//! They take `&World` (a shared borrow) because choosing a target only *reads* the
//! world; the caller stores the result in `ship.target`.

use super::collision::{segment_shape, segment_sphere};
use super::{ShipId, World};
use crate::content::behaviour::Selector;
use crate::content::rules::FactionId;
use glam::Vec3;

/// Every live ship except `me` that `me`'s sensors can see (cloaked enemies beyond
/// their cloak's range are invisible), as `(id, distance)`.
fn others(w: &World, me: ShipId) -> Vec<(ShipId, f32)> {
    let Some(ship) = w.get(me) else { return Vec::new() };
    w.live_ids()
        .into_iter()
        .filter(|&id| !(ship.skip_modules && w.ships[id.index as usize].mount.is_some()))
        .filter(|&id| id != me && super::systems::detectable(w, ship, &w.ships[id.index as usize]))
        .map(|id| (id, w.ships[id.index as usize].position.distance(ship.position)))
        .collect()
}

/// The next (or previous) target after `current`, in slot order, wrapping around.
pub fn cycle(w: &World, me: ShipId, current: Option<ShipId>, forwards: bool) -> Option<ShipId> {
    let mut ids: Vec<ShipId> = others(w, me).into_iter().map(|(id, _)| id).collect();
    if ids.is_empty() {
        return None;
    }
    if !forwards {
        ids.reverse();
    }
    match current.and_then(|c| ids.iter().position(|&id| id == c)) {
        Some(i) => Some(ids[(i + 1) % ids.len()]),
        None => Some(ids[0]),
    }
}

/// The closest ship whose faction is hostile to `me`.
pub fn nearest_hostile(w: &World, me: ShipId) -> Option<ShipId> {
    let my_faction = w.get(me)?.faction;
    others(w, me)
        .into_iter()
        .filter(|(id, _)| fair_game(w, my_faction, &w.ships[id.index as usize]))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// The closest hostile that has `me` as its target: who is on my tail (X-Wing's E key).
pub fn nearest_attacker(w: &World, me: ShipId) -> Option<ShipId> {
    preferred_among(w, me, &[], |id| w.get(id).is_some_and(|s| s.target == Some(me))).map(|(id, _)| id)
}

/// The hostile an AI pilot would pick: the nearest, with each candidate's distance
/// divided by the weights of the preferences it matches (see
/// [`crate::content::behaviour::BehaviourDef::prefer`]). With no preferences this is
/// [`nearest_hostile`]. Returns the ship and its *true* distance.
pub fn preferred_hostile(w: &World, me: ShipId, prefer: &[(Selector, f32)]) -> Option<(ShipId, f32)> {
    preferred_among(w, me, prefer, |_| true)
}

/// [`preferred_hostile`] among the hostiles `allow` accepts.
pub fn preferred_among(
    w: &World,
    me: ShipId,
    prefer: &[(Selector, f32)],
    allow: impl Fn(ShipId) -> bool,
) -> Option<(ShipId, f32)> {
    let my_faction = w.get(me)?.faction;
    others(w, me)
        .into_iter()
        .filter(|(id, _)| fair_game(w, my_faction, &w.ships[id.index as usize]) && allow(*id))
        .map(|(id, d)| {
            let s = &w.ships[id.index as usize];
            let weight: f32 = prefer.iter().filter(|(sel, _)| matches(w, s, sel)).map(|(_, k)| k).product();
            (id, d, d / weight)
        })
        // (A weight of 0: left alone, unless somebody orders otherwise.)
        .filter(|(_, _, d)| d.is_finite())
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(id, d, _)| (id, d))
}

/// Every hostile `me` may pick by itself, with its distance divided by the weights of the
/// preferences it matches.
pub(super) fn weighted_hostiles(w: &World, me: ShipId, prefer: &[(Selector, f32)]) -> Vec<(ShipId, f32)> {
    let Some(my_faction) = w.get(me).map(|s| s.faction) else { return Vec::new() };
    others(w, me)
        .into_iter()
        .filter(|(id, _)| fair_game(w, my_faction, &w.ships[id.index as usize]))
        .map(|(id, d)| {
            let s = &w.ships[id.index as usize];
            let weight: f32 = prefer.iter().filter(|(sel, _)| matches(w, s, sel)).map(|(_, k)| k).product();
            (id, d / weight)
        })
        .filter(|(_, d)| d.is_finite())
        .collect()
}

/// A hostile that faction `me` may pick automatically: not an objective `me` protects.
/// (Cycling with T still reaches it, so the player can select it deliberately.)
fn fair_game(w: &World, me: FactionId, s: &super::Ship) -> bool {
    // Part of the landscape (an asteroid, a wreck on the ground): nobody's target.
    if s.scenery {
        return false;
    }
    // A disabled ship that several sides want to drag home is no use to anybody in pieces.
    let wanted = |s: &super::Ship| s.tugs_needed > 0 && s.disabled;
    if wanted(s) || s.mount.and_then(|(hub, _, _)| w.get(hub)).is_some_and(wanted) {
        return false;
    }
    w.rules.hostile(me, s.faction) && s.protected_by != Some(me)
}

/// Whether ship `s` matches a target-preference selector.
fn matches(w: &World, s: &super::Ship, sel: &Selector) -> bool {
    match sel {
        Selector::Player => s.is_player(),
        Selector::Kind(k) => w.rules.ship(s.class).kind == *k,
        Selector::Class(c) => w.rules.ship(s.class).id == *c,
        Selector::Faction(f) => w.rules.factions.get(s.faction.0 as usize).is_some_and(|x| x.id == *f),
    }
}

/// The ship nearest the centre of `me`'s view, within `max_angle_deg` of the nose.
pub fn in_sights(w: &World, me: ShipId, max_angle_deg: f32) -> Option<ShipId> {
    let ship = w.get(me)?;
    let fwd = ship.forward();
    let min_cos = max_angle_deg.to_radians().cos();
    others(w, me)
        .into_iter()
        .filter_map(|(id, d)| {
            let to = (w.ships[id.index as usize].position - ship.position) / d.max(1e-3);
            let c = to.dot(fwd);
            (c >= min_cos).then_some((id, c))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// Whether a beam `me` fired now would hit an enemy that keeps its course: what turns the
/// sight red (`flight.sight.on_target`). It asks for the mounts that would fire next, so a
/// long gun and a short one answer for themselves.
pub fn would_hit(w: &World, me: ShipId) -> bool {
    let Some(s) = w.get(me) else { return false };
    let rules = &w.rules;
    let class = rules.ship(s.class);
    let n = class.beams.len();
    if n == 0 {
        return false;
    }
    let forward = s.forward();
    let radius = w.shapes[s.class.0 as usize].radius;
    // One gun, or all of them: whichever fire, one hit is enough.
    let mounts = match s.link_mode {
        crate::sim::LinkMode::Unlinked => s.next_mount % n..s.next_mount % n + 1,
        _ => 0..n,
    };
    let foes = || w.ships.iter().filter(|o| o.alive && rules.hostile(s.faction, o.faction));
    mounts.into_iter().any(|k| {
        let beam = rules.beam(class.beams[k]);
        let muzzle = s.position + s.rotation * super::combat::mount_offset(k, n, radius);
        let carried = if rules.flight.bolt_inherit { s.velocity } else { Vec3::ZERO };
        let life = beam.range / beam.speed.max(1.0);
        foes().any(|o| {
            // Seen from the target, the bolt flies a straight line.
            let end = muzzle + (carried + forward * beam.speed - o.velocity) * life;
            let shape = &w.shapes[o.class.0 as usize];
            match shape.mesh {
                None if o.mount.is_none() => {
                    let r = shape.radius + rules.flight.physics.hit_margin;
                    segment_sphere(muzzle, end, o.position, r).is_some()
                }
                _ => segment_shape(muzzle, end, shape, o.position, o.rotation).is_some(),
            }
        })
    })
}

/// The ship `me` has marked, while it lives and may be shown. One of ours, or one that is no
/// enemy, is known wherever it is; an enemy only while the radar has it.
pub fn marked(w: &World, me: ShipId) -> Option<ShipId> {
    let ship = w.get(me)?;
    let id = ship.marked?;
    let other = w.get(id)?;
    let known = match w.rules.hostile(ship.faction, other.faction) {
        true => super::systems::on_radar(w, ship, other),
        false => super::systems::detectable(w, ship, other),
    };
    known.then_some(id)
}

/// The craft the mission turns on (`priority`) that `me` can be told about, wherever they
/// are: they are announced when they come, so only a cloak hides them.
pub fn priorities(w: &World, me: ShipId) -> Vec<ShipId> {
    let Some(ship) = w.get(me) else { return Vec::new() };
    let mut ids = w.live_ids();
    ids.retain(|&id| {
        let s = &w.ships[id.index as usize];
        s.priority && id != me && super::systems::detectable(w, ship, s)
    });
    ids
}

/// Angle in degrees between `me`'s nose and the direction to `other`.
pub fn off_nose_angle(w: &World, me: ShipId, other: ShipId) -> Option<f32> {
    let a = w.get(me)?;
    let b = w.get(other)?;
    let to = (b.position - a.position).normalize_or_zero();
    Some(to.dot(a.forward()).clamp(-1.0, 1.0).acos().to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pilot_can_pass_over_station_modules() {
        let mut w = crate::sim::test_support::world();
        let f = w.rules.ship_id("fighter").unwrap();
        let mut at = |z: f32| w.spawn(f, FactionId(0), "x", Vec3::new(0.0, 0.0, z), Quat::IDENTITY, Pilot::External);
        let (me, hub, module) = (at(0.0), at(-500.0), at(-400.0));
        w.get_mut(module).unwrap().mount = Some((hub, Vec3::ZERO, Quat::IDENTITY));
        assert_eq!(cycle(&w, me, Some(hub), true), Some(module));
        w.get_mut(me).unwrap().skip_modules = true;
        assert_eq!(cycle(&w, me, Some(hub), true), Some(hub), "only the hub is left");
    }
    use crate::sim::test_support::world;
    use crate::sim::Pilot;
    use glam::{Quat, Vec3};

    fn setup() -> (World, ShipId, ShipId, ShipId, ShipId) {
        let mut w = world();
        let f = w.rules.ship_id("fighter").unwrap();
        let r = w.rules.ship_id("raider").unwrap();
        let blue = w.rules.faction_id("blue").unwrap();
        let red = w.rules.faction_id("red").unwrap();
        let me = w.spawn(f, blue, "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let friend = w.spawn(f, blue, "friend", Vec3::new(0.0, 0.0, -50.0), Quat::IDENTITY, Pilot::External);
        let far_enemy = w.spawn(r, red, "far", Vec3::new(0.0, 0.0, -1000.0), Quat::IDENTITY, Pilot::External);
        let near_enemy = w.spawn(r, red, "near", Vec3::new(400.0, 0.0, 0.0), Quat::IDENTITY, Pilot::External);
        (w, me, friend, far_enemy, near_enemy)
    }

    #[test]
    fn cycles_forwards_and_backwards_with_wraparound() {
        let (w, me, friend, far, near) = setup();
        assert_eq!(cycle(&w, me, None, true), Some(friend));
        assert_eq!(cycle(&w, me, Some(friend), true), Some(far));
        assert_eq!(cycle(&w, me, Some(near), true), Some(friend), "wraps");
        assert_eq!(cycle(&w, me, Some(friend), false), Some(near));
        assert_eq!(cycle(&w, me, None, false), Some(near));
    }

    #[test]
    fn a_marked_friend_shows_at_any_range_and_an_enemy_only_on_the_radar() {
        let (mut w, me, friend, far, _) = setup();
        assert_eq!(marked(&w, me), None);
        let away = Vec3::X * w.rules.flight.radar_range * 3.0;
        for (id, seen_far_away) in [(friend, Some(friend)), (far, None)] {
            w.get_mut(me).unwrap().marked = Some(id);
            assert_eq!(marked(&w, me), Some(id));
            w.get_mut(id).unwrap().position = away;
            assert_eq!(marked(&w, me), seen_far_away);
        }
        w.get_mut(me).unwrap().marked = Some(friend);
        w.get_mut(friend).unwrap().alive = false;
        assert_eq!(marked(&w, me), None, "gone with its ship");
    }

    #[test]
    fn the_sight_knows_when_a_shot_would_hit() {
        let (mut w, me, _, far, near) = setup();
        let ahead = w.get(me).unwrap().position + w.get(me).unwrap().forward() * 200.0;
        for id in [far, near] {
            w.get_mut(id).unwrap().position = Vec3::splat(1.0e6);
        }
        assert!(!would_hit(&w, me), "nobody there");
        w.get_mut(near).unwrap().position = ahead;
        w.get_mut(near).unwrap().velocity = Vec3::ZERO;
        assert!(would_hit(&w, me));
        // One that crosses fast is gone before the bolt arrives.
        w.get_mut(near).unwrap().velocity = Vec3::X * 2000.0;
        assert!(!would_hit(&w, me));
    }

    #[test]
    fn nearest_hostile_ignores_friends() {
        let (w, me, _, _, near) = setup();
        assert_eq!(nearest_hostile(&w, me), Some(near));
    }

    #[test]
    fn nearest_attacker_is_the_one_after_me() {
        let (mut w, me, _, far, _) = setup();
        assert_eq!(nearest_attacker(&w, me), None);
        w.get_mut(far).unwrap().target = Some(me);
        assert_eq!(nearest_attacker(&w, me), Some(far), "not the nearer one, which is after nobody");
    }

    #[test]
    fn in_sights_picks_the_most_central() {
        let (mut w, me, friend, far, near) = setup();
        // Move the friend 5° off the nose; the far enemy stays dead ahead.
        w.get_mut(friend).unwrap().position = Vec3::new(50.0 * 5f32.to_radians().tan(), 0.0, -50.0);
        assert_eq!(in_sights(&w, me, 10.0), Some(far), "the most central wins, not the nearest");
        assert_eq!(off_nose_angle(&w, me, near).map(|a| a.round()), Some(90.0));
        assert_eq!(off_nose_angle(&w, me, friend).map(|a| a.round()), Some(5.0));
        // With a 2° cone only the far enemy qualifies; with nothing ahead, none.
        assert_eq!(in_sights(&w, me, 2.0), Some(far));
        w.get_mut(far).unwrap().alive = false;
        assert_eq!(in_sights(&w, me, 2.0), None);
    }

    #[test]
    fn nothing_to_target() {
        let mut w = world();
        let f = w.rules.ship_id("fighter").unwrap();
        let me = w.spawn(f, crate::content::rules::FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        assert_eq!(cycle(&w, me, None, true), None);
        assert_eq!(nearest_hostile(&w, me), None);
        assert_eq!(in_sights(&w, me, 30.0), None);
    }
}
