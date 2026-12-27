//! # Jump points: where a craft can leave a battle
//!
//! Ordinary hyperdrives need a lane, and a lane opens into a battle only here and there. With
//! `flight.jump_points` a battle has one or more **jump points**: spheres in space, or
//! everything above a height over a planet. A craft can start its hyperdrive only inside one,
//! and has to stay there until the countdown is over.
//!
//! Three things are not bound to them: classes with `free_jump: true` (an engine that needs no
//! lanes), one side of a battle that is decided ([`World::jump_free`]), and every battle
//! without jump points, so a campaign that does not ask for them is played as before.

use super::{ShipId, World};
use crate::content::environment::Physics;
use crate::content::rules::JumpRules;
use glam::Vec3;

/// One way out of a battle in space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JumpPoint {
    pub at: Vec3,
    pub radius: f32,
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

    /// Adds a jump point, unless one is already there or nearly so.
    pub fn add_jump_point(&mut self, at: Vec3) {
        let Some(r) = &self.rules.flight.jump_points else { return };
        let radius = r.radius;
        // Not beyond the edge of the battlefield, where nobody could reach it.
        let arena = self.env.arena.unwrap_or(self.rules.flight.arena_radius);
        let at = at.clamp_length_max((arena - radius).max(0.0));
        if self.jump_points.iter().all(|j| j.at.distance(at) > radius) {
            self.jump_points.push(JumpPoint { at, radius });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::test_support::{rules, shapes};
    use crate::sim::{Pilot, SimEvent, TICK};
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
    fn jump_points_stay_apart_and_inside_the_arena() {
        let (mut w, _) = battle();
        w.add_jump_point(Vec3::new(0.0, 100.0, -5000.0));
        assert_eq!(w.jump_points.len(), 1);
        w.add_jump_point(Vec3::X * 1e9);
        assert!(w.jump_points[1].at.length() < w.rules.flight.arena_radius);
        assert!(!w.events.iter().any(|e| matches!(e, SimEvent::Departed { .. })));
    }
}
