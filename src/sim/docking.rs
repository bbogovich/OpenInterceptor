//! # Docking and hangars: craft that hold on to each other
//!
//! With `flight.docking` in the rules, a craft that docks (`do: dock`) really does so. Every
//! craft has a **dock point** on its back and one under its belly, unless its model places its
//! own (attachment points whose names begin with `dock`). The two craft are turned so that the
//! points meet; from then on the smaller one is *held* by the bigger one and moves with it,
//! until the stay is over, or one of them is destroyed, or the one that came is disabled.
//!
//! A **hangar** is an attachment point named `hangar` on a big ship. Craft come out of it
//! (a mission role's `at: {hangar: carrier}`) and go back into it (`do: hangar`), which takes
//! them out of the battle, safe at home.
//!
//! The pilots ([`super::ai`]) only fly there and count the seconds. This module does the
//! holding, after the ships have moved: the held craft's place is worked out from its holder's
//! every tick, as a station module's is, so it cannot drift off.
//!
//! Without `flight.docking` nothing here runs, and a docking craft just stays close by.

use super::collision::{segment_triangle, Shape};
use super::{Pilot, ShipId, World, TICK};
use glam::{Mat3, Quat, Vec3};

/// Seconds a craft takes to be drawn from where it stopped onto the dock point.
const SETTLE: f32 = 1.5;
/// How fast a craft is let go again, m/s.
const PUSH: f32 = 12.0;

/// How a craft is held by another, or has just been let go by it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hold {
    pub by: ShipId,
    /// Where it belongs in the holder's frame.
    at: Vec3,
    turn: Quat,
    /// Where it was when it was caught, in the same frame, and how far along it is (0..=1).
    from: (Vec3, Quat),
    settled: f32,
    /// Let go (or come out of a hangar): it flies again, but the two hulls do not touch until
    /// it is clear of the other.
    pub leaving: bool,
}

impl Hold {
    /// Coming out of `by`'s hangar.
    pub fn launched(by: ShipId) -> Hold {
        Hold {
            by,
            at: Vec3::ZERO,
            turn: Quat::IDENTITY,
            from: (Vec3::ZERO, Quat::IDENTITY),
            settled: 1.0,
            leaving: true,
        }
    }
}

/// The dock points of a shape, `(position, facing)` in model space: those its model names, else
/// the top and the bottom.
pub fn points(shape: &Shape) -> Vec<(Vec3, Vec3)> {
    let named = |(n, at, out): &(Option<String>, Vec3, Vec3)| {
        n.as_deref().filter(|n| n.starts_with("dock")).map(|_| (*at, out.normalize_or(Vec3::Y)))
    };
    let own: Vec<_> = shape.mounts.iter().filter_map(named).collect();
    if own.is_empty() {
        let [top, bottom] = shape.back_and_belly.unwrap_or([shape.radius * 0.5; 2]);
        vec![(Vec3::Y * top, Vec3::Y), (Vec3::NEG_Y * bottom, Vec3::NEG_Y)]
    } else {
        own
    }
}

/// How far above and below its origin a hull ends, measured along the vertical through it.
/// `None` when that line meets no hull (a ring).
pub fn back_and_belly(triangles: impl Iterator<Item = [Vec3; 3]>, radius: f32) -> Option<[f32; 2]> {
    let (a, b) = (Vec3::Y * radius * 1.1, Vec3::NEG_Y * radius * 1.1);
    let heights = triangles.filter_map(|t| segment_triangle(a, b, &t)).map(|t| a.y + (b.y - a.y) * t);
    // `fold` with a pair keeps the highest and the lowest in one pass.
    let (hi, lo) = heights.fold((f32::MIN, f32::MAX), |(hi, lo), y| (hi.max(y), lo.min(y)));
    (hi >= lo).then(|| [hi.max(0.0), (-lo).max(0.0)])
}

/// The hangar of a shape: where craft come out, and which way.
pub fn hangar(shape: &Shape) -> Option<(Vec3, Vec3)> {
    let found = shape.mounts.iter().find(|(n, _, _)| n.as_deref() == Some("hangar"));
    found.map(|(_, at, out)| (*at, out.normalize_or(Vec3::NEG_Z)))
}

/// The dock point of `to` that `me` should make for: `(point, facing)` in the world, the
/// nearest one that nobody else is at.
pub fn berth(w: &World, me: ShipId, to: ShipId) -> Option<(Vec3, Vec3)> {
    let (ship, o) = (w.get(me)?, w.get(to)?);
    let place = |(at, out): (Vec3, Vec3)| (o.position + o.rotation * at, o.rotation * out);
    let all: Vec<_> = points(&w.shapes[o.class.0 as usize]).into_iter().map(place).collect();
    let taken = |at: Vec3| {
        w.ships.iter().enumerate().any(|(i, s)| {
            let there = s.alive && w.id_of(i) != me && s.hold.is_some_and(|h| h.by == to && !h.leaving);
            there && s.position.distance(at) < w.shapes[s.class.0 as usize].radius * 1.5
        })
    };
    let near = |a: &&(Vec3, Vec3), b: &&(Vec3, Vec3)| {
        ship.position.distance_squared(a.0).total_cmp(&ship.position.distance_squared(b.0))
    };
    all.iter().filter(|b| !taken(b.0)).min_by(near).or(all.iter().min_by(near)).copied()
}

/// Whether two craft are held together, or are just parting: their hulls do not collide.
pub fn joined(w: &World, i: usize, j: usize) -> bool {
    let held = |a: usize, b: usize| w.ships[a].hold.is_some_and(|h| h.by == w.id_of(b));
    held(i, j) || held(j, i)
}

/// Of two docking craft, the one that is held: `true` when that is `a`.
fn smaller(w: &World, a: ShipId, b: ShipId) -> bool {
    let size = |id: ShipId| {
        let class = w.ships[id.index as usize].class;
        (w.rules.ship(class).kind.is_static(), w.shapes[class.0 as usize].radius)
    };
    let (a, b) = (size(a), size(b));
    // (A station holds whatever docks at it, however big.)
    (b.0 && !a.0) || (a.0 == b.0 && a.1 <= b.1)
}

/// Holds `small` to `big`, at the pair of dock points that are nearest to each other.
fn catch(w: &mut World, small: ShipId, big: ShipId) {
    let (Some(s), Some(b)) = (w.get(small), w.get(big)) else { return };
    let (sp, bp) = (points(&w.shapes[s.class.0 as usize]), points(&w.shapes[b.class.0 as usize]));
    let world = |x: &super::Ship, at: Vec3| x.position + x.rotation * at;
    let pairs = sp.iter().flat_map(|p| bp.iter().map(move |q| (*p, *q)));
    let gap = |(p, q): &((Vec3, Vec3), (Vec3, Vec3))| world(s, p.0).distance_squared(world(b, q.0));
    let Some(((at, out), (berth, up))) = pairs.min_by(|x, y| gap(x).total_cmp(&gap(y))) else { return };
    // In the holder's frame: turned so that the two facings are opposite, and otherwise as
    // little as possible from the heading it has.
    let back = b.rotation.conjugate();
    let now = (back * (s.position - b.position), back * s.rotation);
    let nose = now.1 * Vec3::NEG_Z;
    let nose = (nose - up * nose.dot(up)).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
    // Two right-handed frames, one on each craft; the turn takes the one onto the other.
    let frame = |y: Vec3, z: Vec3| Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z));
    let fore = (Vec3::NEG_Z - out * Vec3::NEG_Z.dot(out)).normalize_or(out.any_orthonormal_vector());
    let turn = frame(-up, nose) * frame(out, fore).conjugate();
    let hold = Hold { by: big, at: berth - turn * at, turn, from: now, settled: 0.0, leaving: false };
    if let Some(s) = w.get_mut(small) {
        s.hold = Some(hold);
    }
}

/// Moors `small` to a free dock point of `big` at once, as if it had docked a moment ago. Its pilot
/// counts the seconds from here on, in the `do: dock` state of its behaviour.
pub fn moor(w: &mut World, small: ShipId, big: ShipId) {
    // First beside the berth, so that the nearest pair of points is the right one.
    let Some((at, out)) = berth(w, small, big) else { return };
    let Some(reach) = w.get(small).map(|s| w.shapes[s.class.0 as usize].radius) else { return };
    if let Some(s) = w.get_mut(small) {
        s.position = at + out * reach;
        s.velocity = Vec3::ZERO;
    }
    if w.rules.flight.docking.is_none() {
        return;
    }
    catch(w, small, big);
    let holder = w.get(big).map(|b| (b.position, b.rotation, b.velocity));
    let (Some(s), Some((place, turn, velocity))) = (w.get_mut(small), holder) else { return };
    if let Some(h) = s.hold.as_mut() {
        h.settled = 1.0;
        h.from = (h.at, h.turn);
        (s.position, s.rotation, s.velocity) = (place + turn * h.at, (turn * h.turn).normalize(), velocity);
    }
    if let Pilot::Ai(a) = &mut s.pilot {
        (a.docking, a.alongside) = (Some(big), TICK);
    }
}

/// Lets go of `small`, pushing it away from its holder.
fn release(w: &mut World, small: ShipId) {
    let Some((hold, at)) = w.get(small).and_then(|s| Some((s.hold?, s.position))) else { return };
    let away = w.get(hold.by).map(|b| (at - b.position).normalize_or(Vec3::Y));
    let speed = w.get(hold.by).map_or(Vec3::ZERO, |b| b.velocity);
    if let Some(s) = w.get_mut(small) {
        s.hold = away.map(|_| Hold { leaving: true, ..hold });
        s.velocity = speed + away.unwrap_or(Vec3::ZERO) * PUSH;
    }
}

/// One tick: catches those who have come alongside, moves those who are held, lets go of those
/// who are done, and takes in those who have reached their hangar.
pub fn step(w: &mut World) {
    if w.rules.flight.docking.is_none() {
        return;
    }
    for id in w.live_ids() {
        let Some(s) = w.get(id) else { continue };
        // Home: into the hangar and out of the battle.
        if matches!(&s.pilot, Pilot::Ai(a) if a.housed) {
            w.leave(id);
            continue;
        }
        // Whom its pilot is docking with, while the stay lasts.
        let stays = |s: &super::Ship| match &s.pilot {
            Pilot::Ai(a) if a.alongside > 0.0 && !a.docked && !s.disabled && !s.yielded => a.docking,
            _ => None,
        };
        if let Some(to) = stays(s).filter(|to| w.get(*to).is_some()) {
            let (small, big) = if smaller(w, id, to) { (id, to) } else { (to, id) };
            let free = w.get(small).is_some_and(|x| x.hold.is_none_or(|h| h.leaving));
            // (Nobody is held by somebody who is held in turn: the two would chase each other.)
            if free && w.get(big).is_some_and(|x| x.hold.is_none_or(|h| h.leaving)) {
                catch(w, small, big);
            }
        }
        let Some(hold) = w.get(id).and_then(|s| s.hold) else { continue };
        let Some(b) = w.get(hold.by) else {
            w.ships[id.index as usize].hold = None;
            continue;
        };
        let (at, turn, velocity) = (b.position, b.rotation, b.velocity);
        let shape = |id: ShipId| w.shapes[w.ships[id.index as usize].class.0 as usize].radius;
        if hold.leaving {
            let clear = shape(id) + shape(hold.by) + 10.0;
            if w.ships[id.index as usize].position.distance(at) > clear {
                w.ships[id.index as usize].hold = None;
            }
            continue;
        }
        let me = &w.ships[id.index as usize];
        if stays(me) != Some(hold.by) && w.get(hold.by).and_then(stays) != Some(id) {
            release(w, id);
            continue;
        }
        let settled = (hold.settled + TICK / SETTLE).min(1.0);
        // Slow at both ends (the usual "smoothstep").
        let t = settled * settled * (3.0 - 2.0 * settled);
        let s = &mut w.ships[id.index as usize];
        s.position = at + turn * hold.from.0.lerp(hold.at, t);
        s.rotation = (turn * hold.from.1.slerp(hold.turn, t)).normalize();
        s.velocity = velocity;
        s.hold = Some(Hold { settled, ..hold });
    }
}
