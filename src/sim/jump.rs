//! # Jump points: where a craft can leave a battle
//!
//! Ordinary hyperdrives need a lane, and a lane opens into a battle only here and there. With
//! `flight.jump_points` a battle has one or more **jump points**: spheres in space, or
//! everything above a height over a planet. A craft can start its hyperdrive only inside one,
//! and has to stay there until the countdown is over (unless `stay: no`).
//!
//! Three things are not bound to them: classes with `free_jump: true` (an engine that needs no
//! lanes), one side of a battle that is decided ([`World::jump_free`]), and every battle
//! without jump points, so a campaign that does not ask for them is played as before.

use super::{ShipId, SimEvent, World};
use crate::content::environment::Physics;
use crate::content::rules::JumpRules;
use glam::Vec3;

/// One way out of a battle in space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JumpPoint {
    pub at: Vec3,
    pub radius: f32,
    /// The battle time it began to open for somebody on the way, and to close after them.
    pub opened: Option<f64>,
    pub closed: Option<f64>,
}

/// How long the flash of an opening or closing jump point lasts, seconds.
pub const FLASH: f64 = 1.2;

/// How bright a flash is `since` seconds after it began, 0 to 1.
pub fn flash_light(since: f64) -> f32 {
    if since < 0.0 {
        return 0.0;
    }
    let rise = (since / 0.08).clamp(0.0, 1.0);
    let fall = (1.0 - since / FLASH).clamp(0.0, 1.0);
    (rise * fall * fall) as f32
}

impl JumpPoint {
    /// Whether somebody is about to come out of it.
    pub fn open(&self) -> bool {
        self.opened.is_some() && self.closed.is_none()
    }

    /// How far it is open, 0 to 1, growing evenly over `open_time` seconds.
    fn share(&self, now: f64, open_time: f32) -> f64 {
        let Some(from) = self.opened else { return 0.0 };
        let grown = |t: f64| ((t - from) / open_time as f64).clamp(0.0, 1.0);
        match self.closed {
            Some(c) => (grown(c) - (now - c).max(0.0) / (open_time as f64 * 0.5)).max(0.0),
            None => grown(now),
        }
    }

    /// The size of its bubble as a share of the whole, 0 to 1: quick at first, then settling.
    pub fn size(&self, now: f64, open_time: f32) -> f32 {
        let x = self.share(now, open_time) as f32;
        1.0 - (1.0 - x) * (1.0 - x)
    }

    /// How bright its flash is, 0 to 1: one as it opens, and a stronger one as it is gone.
    pub fn flash(&self, now: f64, open_time: f32) -> f32 {
        let light = flash_light;
        let opening = self.opened.map_or(0.0, |t| 0.6 * light(now - t));
        let gone = self.closed.map_or(0.0, |c| light(now - c - self.share(c, open_time) * open_time as f64 * 0.5));
        opening.max(gone)
    }
}

impl World {
    /// The rules for jump points, if this battle has any.
    pub fn jump_rules(&self) -> Option<&JumpRules> {
        // `filter` keeps the value only if the test holds; `|_|` ignores the value itself.
        self.rules.flight.jump_points.as_ref().filter(|_| !self.jump_points.is_empty() || self.sky_exit().is_some())
    }

    /// Over a planet: the height above which the whole sky is the way out.
    pub fn sky_exit(&self) -> Option<f32> {
        self.rules.flight.jump_points.as_ref()?;
        self.env.ceiling.filter(|_| self.env.physics == Physics::Atmosphere)
    }

    /// The jump point `at` lies in.
    pub fn jump_point_at(&self, at: Vec3) -> Option<&JumpPoint> {
        self.jump_points.iter().find(|j| j.at.distance(at) <= j.radius)
    }

    /// Whether craft `id` has to be at a jump point to leave.
    pub fn jump_bound(&self, id: ShipId) -> bool {
        let Some(s) = self.get(id) else { return false };
        self.jump_rules().is_some() && self.jump_free != Some(s.faction) && !self.rules.ship(s.class).free_jump
    }

    /// Whether craft `id` could start its hyperdrive where it is now.
    pub fn may_jump(&self, id: ShipId) -> bool {
        let Some(s) = self.get(id) else { return false };
        !self.jump_bound(id)
            || match self.sky_exit() {
                Some(height) => s.position.y >= height,
                None => self.jump_point_at(s.position).is_some(),
            }
    }

    /// Where craft `id` has to go to leave: the jump point nearest to `near`, or up. `None`:
    /// it can leave from anywhere.
    pub fn way_out(&self, id: ShipId, near: Vec3) -> Option<Vec3> {
        if !self.jump_bound(id) {
            return None;
        }
        let s = self.get(id)?;
        if let Some(height) = self.sky_exit() {
            // Climbing at 45 degrees: rockets need speed to stay up.
            let ahead = Vec3::new(s.forward().x, 0.0, s.forward().z).normalize_or(Vec3::NEG_Z);
            let climb = (height + 300.0 - s.position.y).max(300.0);
            return Some(s.position + ahead * climb + Vec3::Y * climb);
        }
        let far = |j: &&JumpPoint| j.at.distance_squared(near);
        self.jump_points.iter().min_by(|a, b| far(a).total_cmp(&far(b))).map(|j| j.at)
    }

    /// Opens the jump point at `at` for somebody on the way. One that is open stays as it is; one
    /// that is closing opens again from the size it has.
    pub fn open_jump_point(&mut self, at: Vec3) {
        let Some(open_time) = self.rules.flight.jump_points.as_ref().map(|r| r.open_time) else { return };
        let now = self.time;
        if let Some(j) = self.jump_points.iter_mut().find(|j| j.at == at && !j.open()) {
            let share = j.share(now, open_time);
            (j.opened, j.closed) = (Some(now - share * open_time as f64), None);
            self.events.push(SimEvent::JumpPointOpening { position: at });
        }
    }

    /// Adds a jump point, unless one is already there or nearly so.
    pub fn add_jump_point(&mut self, at: Vec3) {
        let Some(r) = &self.rules.flight.jump_points else { return };
        let radius = r.radius;
        // Not beyond the edge of the battlefield, where nobody could reach it.
        let arena = self.env.arena.unwrap_or(self.rules.flight.arena_radius);
        let at = at.clamp_length_max((arena - radius).max(0.0));
        if self.jump_points.iter().all(|j| j.at.distance(at) > radius) {
            self.jump_points.push(JumpPoint { at, radius, opened: None, closed: None });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::test_support::{rules, shapes};
    use crate::sim::{Pilot, TICK};
    use glam::Quat;
    use std::sync::Arc;

    /// One player craft at the origin, 5 km from the only jump point.
    fn battle() -> (World, ShipId) {
        let mut r = (*rules()).clone();
        r.flight.jump_points = Some(JumpRules { radius: 500.0, time: 0.5, ..Default::default() });
        let class = r.ship_id("fighter").unwrap();
        let faction = r.ship(class).faction;
        let shapes = shapes(&r);
        let mut w = World::new(Arc::new(r), shapes, 1);
        let id = w.spawn(class, faction, "player", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        w.add_jump_point(Vec3::new(0.0, 0.0, -5000.0));
        (w, id)
    }

    fn press(w: &mut World, id: ShipId) {
        w.get_mut(id).unwrap().controls.requests.hyperspace = true;
        w.step();
        if let Some(s) = w.get_mut(id) {
            s.controls = Default::default();
        }
    }

    #[test]
    fn a_craft_leaves_only_from_a_jump_point() {
        let (mut w, id) = battle();
        assert!(w.jump_bound(id) && !w.may_jump(id));
        press(&mut w, id);
        assert!(w.get(id).unwrap().hyperspace.is_none(), "refused");
        assert_eq!(w.way_out(id, Vec3::ZERO), Some(Vec3::new(0.0, 0.0, -5000.0)));
        w.get_mut(id).unwrap().position.z = -4800.0;
        assert!(w.may_jump(id));
        press(&mut w, id);
        assert!(w.get(id).unwrap().hyperspace.is_some());
        // Carried out of it, the jump is broken off.
        w.get_mut(id).unwrap().position.z = 0.0;
        w.step();
        assert!(w.get(id).unwrap().hyperspace.is_none());
        w.get_mut(id).unwrap().position.z = -4800.0;
        press(&mut w, id);
        for _ in 0..(1.0 / TICK) as usize {
            w.step();
        }
        assert!(w.get(id).is_none() && w.ships[id.index as usize].departed);
    }

    #[test]
    fn with_stay_off_a_jump_only_has_to_begin_there() {
        let (mut w, id) = battle();
        Arc::make_mut(&mut w.rules).flight.jump_points.as_mut().unwrap().stay = false;
        w.get_mut(id).unwrap().position.z = -4800.0;
        press(&mut w, id);
        w.get_mut(id).unwrap().position.z = 0.0;
        let mut jumped = false;
        for _ in 0..(1.0 / TICK) as usize {
            w.step();
            // A craft that leaves by its own drive says so: the picture turns on it.
            jumped |= w.events.iter().any(|e| matches!(e, SimEvent::Departed { jumped: true, .. }));
        }
        assert!(jumped && w.get(id).is_none());
    }

    #[test]
    fn a_decided_battle_and_a_lane_free_engine_need_none() {
        let (mut w, id) = battle();
        w.jump_free = Some(w.get(id).unwrap().faction);
        assert!(w.may_jump(id) && w.way_out(id, Vec3::ZERO).is_none());
        w.jump_free = None;
        let class = w.get(id).unwrap().class;
        Arc::make_mut(&mut w.rules).ships[class.0 as usize].free_jump = true;
        assert!(w.may_jump(id));
        // And without jump points nothing is asked for.
        Arc::make_mut(&mut w.rules).ships[class.0 as usize].free_jump = false;
        w.jump_points.clear();
        assert!(w.may_jump(id));
    }

    #[test]
    fn over_a_planet_the_way_out_is_up() {
        let (mut w, id) = battle();
        w.env.physics = Physics::Atmosphere;
        w.env.ceiling = Some(5000.0);
        assert!(!w.may_jump(id));
        let way = w.way_out(id, Vec3::ZERO).unwrap();
        assert!(way.y > 5000.0);
        w.get_mut(id).unwrap().position.y = 5200.0;
        w.step();
        assert!(w.get(id).is_some(), "it is asked, not taken");
        assert!(w.may_jump(id));
    }

    #[test]
    fn a_jump_point_opens_stays_and_closes_with_flashes() {
        let (mut w, _) = battle();
        let at = w.jump_points[0].at;
        assert_eq!((w.jump_points[0].size(w.time, 2.0), w.jump_points[0].flash(w.time, 2.0)), (0.0, 0.0));
        w.time = 10.0;
        w.open_jump_point(at);
        let j = w.jump_points[0];
        assert!(j.open() && j.size(10.0, 2.0) == 0.0 && j.flash(10.1, 2.0) > 0.3);
        assert!(j.size(11.0, 2.0) > 0.5 && j.size(11.0, 2.0) < 1.0 && j.size(12.0, 2.0) == 1.0);
        // For a second craft an open one does not start again.
        w.time = 20.0;
        w.open_jump_point(at);
        assert_eq!(w.jump_points[0].size(20.0, 2.0), 1.0);
        // Closed in one second, and the flash comes when it is gone.
        w.jump_points[0].closed = Some(25.0);
        let j = w.jump_points[0];
        assert!(!j.open() && j.size(25.5, 2.0) < 1.0 && j.size(26.0, 2.0) == 0.0);
        assert!(j.flash(25.9, 2.0) == 0.0 && j.flash(26.1, 2.0) > 0.7 && j.flash(28.0, 2.0) == 0.0);
        // Opened again half way, it grows from there.
        w.time = 25.5;
        w.open_jump_point(at);
        assert!((w.jump_points[0].size(25.5, 2.0) - j.size(25.5, 2.0)).abs() < 0.01);
    }

    #[test]
    fn jump_points_stay_apart_and_inside_the_arena() {
        let (mut w, _) = battle();
        w.add_jump_point(Vec3::new(0.0, 100.0, -5000.0));
        assert_eq!(w.jump_points.len(), 1);
        w.add_jump_point(Vec3::X * 1e9);
        assert!(w.jump_points[1].at.length() < w.rules.flight.arena_radius);
        assert!(!w.events.iter().any(|e| matches!(e, SimEvent::Departed { .. })));
    }

    #[test]
    fn an_opening_jump_point_is_told_once() {
        let (mut w, _) = battle();
        let at = w.jump_points[0].at;
        let told = |w: &World| w.events.iter().filter(|e| matches!(e, SimEvent::JumpPointOpening { .. })).count();
        w.open_jump_point(at);
        w.open_jump_point(at);
        assert_eq!(told(&w), 1, "one that is open already says nothing");
        w.step();
        assert_eq!(told(&w), 0);
    }
}
