//! # The battle's environment: atmosphere, ground and ceiling (Stage 3.3–3.4)
//!
//! In open space nothing here applies. In an atmosphere (`physics: atmosphere`, see
//! [`crate::content::environment`]):
//!
//! | Force | Rule | Effect |
//! |---|---|---|
//! | **Drag** | `a = −k·ρ·|v|·v`, with `k = acceleration / atmosphere_max_speed²` | Thrust balances drag at `atmosphere_max_speed` (in air of density 1); without thrust a craft slows down |
//! | **Gravity** | `gravity` along −Y, except for hovering craft with working engines | A craft must hold altitude with lift or thrust; one without power falls and crashes |
//! | **Lift** | `g · ρ · (forward speed / lift)²`, along the craft's up, capped at 2g | At the `lift` speed the wings carry the weight; bank to turn |
//! | **Ground** | the terrain's height under the craft | A gentle touch lands; a hard one crashes (damage). A wreck comes down as it likes, and lies still once it is slow |
//! | **Ceiling** | climbing above it | The craft leaves the battle, as by hyperspace |
//!
//! Craft in Simple physics (R-FLT-013) keep their arcade handling: their velocity is set
//! along the nose each tick. Only the fall is kept apart ([`Ship::fall`]): what neither wings
//! nor engines carry pulls them down, faster and faster, until they fly fast enough again.

use super::{Ship, SimEvent, World};
use crate::content::environment::{Heightfield, Physics};
use crate::content::rules::ShipClass;
use std::sync::Arc;

/// The environment a battle runs in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Env {
    /// The environment's id (`None`: open space).
    pub id: Option<String>,
    pub physics: Physics,
    pub gravity: f32,
    pub air_density: f32,
    pub ceiling: Option<f32>,
    /// The ground, for an atmospheric battle.
    pub ground: Option<Arc<Heightfield>>,
    /// The arena radius, if the environment overrides the campaign's.
    pub arena: Option<f32>,
}

impl World {
    /// Sets the battle's environment from the rules (`environments.<id>`).
    pub fn set_environment(&mut self, id: &str) -> Result<(), String> {
        let def = self.rules.environments.iter().find(|e| e.id == id).ok_or(format!("unknown environment '{id}'"))?;
        let ground = match &def.terrain {
            Some(t) => {
                let t = self.rules.terrains.iter().find(|x| &x.id == t).ok_or(format!("unknown terrain '{t}'"))?;
                Some(
                    t.field
                        .clone()
                        .ok_or(format!("terrain '{}' has no heights (its heightmap failed to load)", t.id))?,
                )
            }
            None => None,
        };
        self.env = Env {
            id: Some(def.id.clone()),
            physics: def.physics,
            gravity: def.gravity,
            air_density: def.air_density,
            ceiling: def.ceiling,
            ground,
            arena: def.arena,
        };
        Ok(())
    }

    /// [`World::set_environment`], or open space for `None`.
    pub fn set_place(&mut self, id: Option<&str>) -> Result<(), String> {
        match id {
            Some(id) => self.set_environment(id),
            None => {
                self.env = Env::default();
                Ok(())
            }
        }
    }

    /// The ground height under `(x, z)`, if the battle has a ground.
    pub fn ground_height(&self, x: f32, z: f32) -> Option<f32> {
        self.env.ground.as_ref().map(|g| g.height_at(x, z))
    }
}

/// Slower than this (m/s) nothing is hurt, and a craft comes to rest.
pub const REST_SPEED: f32 = 4.0;
/// How much of its speed along the ground tells when a craft that nobody flies hits it.
const SCRAPE: f32 = 0.4;

/// The atmospheric forces on one craft for `dt` seconds (drag, gravity, lift).
pub fn air(ship: &mut Ship, class: &ShipClass, env: &Env, dt: f32) {
    if env.physics != Physics::Atmosphere || class.max_speed <= 0.0 {
        return;
    }
    let rho = env.air_density;
    let v = ship.velocity;
    let speed = v.length();
    // Drag, as a fraction of the velocity removed this tick (never more than all of it).
    let k = class.acceleration / class.atmosphere_max_speed.powi(2) * rho;
    ship.velocity -= v * (k * speed * dt).min(1.0);
    // Without power nothing hovers, and a craft out of control gets no lift from its wings.
    let powered = ship.thrust_factor() > 0.0;
    let hovers = class.hover && powered;
    let mut lift = 0.0;
    if class.lift > 0.0 && rho > 0.0 && powered {
        let forward = ship.velocity.dot(ship.forward()).max(0.0);
        lift = (env.gravity * rho * (forward / class.lift).powi(2)).min(2.0 * env.gravity);
    }
    if ship.simple_physics && !ship.adrift {
        // What carries it: the wings, and the engines as far as they push upwards.
        let push =
            class.acceleration * ship.accel_factor * ship.thrust_factor() * ship.throttle * ship.forward().y.max(0.0);
        let carried = if hovers { 2.0 * env.gravity } else { (lift * ship.up().y).max(0.0) + push };
        let drag = k * ship.fall * ship.fall;
        ship.fall = (ship.fall + (env.gravity - carried - drag) * dt).max(0.0);
        return;
    }
    if !hovers {
        ship.velocity.y -= env.gravity * dt;
    }
    ship.velocity += ship.up() * lift * dt;
}

/// Ground contact and the ceiling, after the craft have moved. A craft below the ground
/// is put back on it; coming down faster than [`LANDING_SPEED`] (or not upright) is a
/// crash, with damage growing with the square of the impact speed. A craft that nobody flies
/// ([`Ship::adrift`]) has no wheels to put down: it is hurt by any knock above [`REST_SPEED`],
/// whichever way up, also by what it loses scraping along; slower than that it comes to rest.
/// A craft above the ceiling leaves.
pub fn ground_and_ceiling(w: &mut World) {
    if w.env.physics != Physics::Atmosphere {
        return;
    }
    let mut crashes = Vec::new();
    let mut leaving = Vec::new();
    for i in 0..w.ships.len() {
        let s = &w.ships[i];
        if !s.alive || w.rules.ship(s.class).max_speed <= 0.0 {
            continue;
        }
        // (With jump points it is asked: up there it *may* leave, see `sim::jump`.)
        if w.env.ceiling.is_some_and(|c| s.position.y > c) && w.sky_exit().is_none() {
            leaving.push(i);
            continue;
        }
        let Some(ground) = w.env.ground.clone() else { continue };
        let clearance = w.shapes[s.class.0 as usize].radius * super::combat::BODY_RADIUS_FRACTION;
        let h = ground.height_at(s.position.x, s.position.z);
        if s.position.y >= h + clearance {
            continue;
        }
        let n = ground.normal_at(s.position.x, s.position.z);
        // The hardest touchdown that is a landing rather than a crash.
        let hardest = w.rules.flight.physics.landing_speed;
        let s = &mut w.ships[i];
        s.position.y = h + clearance;
        let into = -s.velocity.dot(n);
        if into > 0.0 {
            let slide = (s.velocity + n * into).length();
            let (crash, force) = match s.adrift {
                // (Gravity alone brings it "into" the ground a little in every tick: without a
                // least speed it would crash sixty times a second, as long as it lay there.)
                true => (into.max(slide * SCRAPE) > REST_SPEED, into.hypot(slide * SCRAPE)),
                false => (into > hardest || (s.up().dot(n) <= 0.7 && into > REST_SPEED), into),
            };
            if crash {
                crashes.push((i, force));
                if s.adrift {
                    // It goes over and over.
                    let over = n.cross(s.velocity).normalize_or_zero() * (force / clearance.max(1.0)).min(5.0);
                    s.angular_velocity = s.rotation.conjugate() * over;
                }
                // Bounce off, losing most of the speed.
                s.velocity += n * into * 1.3;
                s.velocity *= 0.5;
                (s.fall, s.fall_applied) = (0.0, 0.0);
            } else {
                // Landed: no more motion into the ground, and the ground slows a slide.
                s.velocity += n * into;
                s.velocity *= 0.97;
                if s.adrift {
                    s.angular_velocity *= 0.9;
                }
                (s.fall, s.fall_applied) = (0.0, 0.0);
            }
        }
    }
    for (i, speed) in crashes {
        let id = w.id_of(i);
        let at = w.ships[i].position;
        super::combat::heard(w, id, speed, at);
        let before = w.ships[i].hull;
        super::combat::apply_damage(w, id, speed * speed * 0.5, at);
        super::combat::batter(w, id, before);
    }
    for i in leaving {
        let id = w.id_of(i);
        let s = &mut w.ships[i];
        s.alive = false;
        s.departed = true;
        let position = s.position;
        w.events.push(SimEvent::Departed { ship: id, position, jumped: false });
        w.events.push(SimEvent::Message { ship: id, text: "LEFT THE ATMOSPHERE".into() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::FactionId;
    use crate::sim::test_support::world;
    use crate::sim::{Pilot, TICK};
    use glam::{Quat, Vec3};

    fn atmosphere(ground_height: f32) -> Env {
        Env {
            id: None,
            physics: Physics::Atmosphere,
            gravity: 9.8,
            air_density: 1.0,
            ceiling: Some(5000.0),
            ground: Some(Arc::new(Heightfield { n: 2, size: 100_000.0, heights: vec![ground_height; 4] })),
            arena: None,
        }
    }

    #[test]
    fn drag_gravity_and_lift_act_in_air_and_not_in_space() {
        let mut w = world();
        let f = w.rules.ship_id("fighter").unwrap();
        let me = w.spawn(f, FactionId(0), "me", Vec3::new(0.0, 1000.0, 0.0), Quat::IDENTITY, Pilot::External);
        let class = w.rules.ship(w.get(me).unwrap().class).clone();
        let mut s = w.get(me).unwrap().clone();
        // Space: nothing changes.
        s.velocity = Vec3::new(0.0, 0.0, -100.0);
        air(&mut s, &class, &Env::default(), TICK);
        assert_eq!(s.velocity, Vec3::new(0.0, 0.0, -100.0));
        // Air, slow: gravity wins (falling), drag slows the craft.
        let env = atmosphere(0.0);
        s.velocity = Vec3::new(0.0, 0.0, -20.0);
        for _ in 0..60 {
            air(&mut s, &class, &env, TICK);
        }
        assert!(s.velocity.y < -5.0 && s.velocity.z > -20.0, "falls and slows: {:?}", s.velocity);
        // Air, at twice the lift speed: the wings carry more than the weight.
        let mut fast = w.get(me).unwrap().clone();
        fast.velocity = Vec3::new(0.0, 0.0, -2.0 * class.lift);
        air(&mut fast, &class, &env, TICK);
        assert!(fast.velocity.y > 0.0, "climbs: {:?}", fast.velocity);
    }

    #[test]
    fn a_craft_without_power_falls_and_crashes_however_it_flew() {
        for (class, simple) in [("fighter", false), ("fighter", true), ("saucer", false)] {
            let mut w = world();
            let r = std::sync::Arc::make_mut(&mut w.rules);
            let mut saucer = r.ship(r.ship_id("fighter").unwrap()).clone();
            (saucer.id, saucer.hover, saucer.lift) = ("saucer".into(), true, 0.0);
            r.ships.push(saucer);
            let shape = w.shapes[0].clone();
            Arc::make_mut(&mut w.shapes).push(shape);
            w.env = atmosphere(0.0);
            let f = w.rules.ship_id(class).unwrap();
            let id = w.spawn(f, FactionId(0), "me", Vec3::new(0.0, 1500.0, 0.0), Quat::IDENTITY, Pilot::External);
            {
                let s = w.get_mut(id).unwrap();
                (s.simple_physics, s.yielded, s.throttle) = (simple, true, 0.0);
                s.velocity = Vec3::new(0.0, 0.0, -150.0);
            }
            let mut crashed = false;
            for _ in 0..60 * 40 {
                w.step();
                crashed |= w.events.iter().any(|e| matches!(e, SimEvent::Collision { ship, .. } if *ship == id));
            }
            assert!(crashed, "{class}, simple {simple}: it came down hard");
        }
    }

    #[test]
    fn simple_physics_needs_flying_speed_too() {
        let mut w = world();
        w.env = atmosphere(0.0);
        let f = w.rules.ship_id("fighter").unwrap();
        let class = w.rules.ship(f).clone();
        let mut at = |x: f32, speed: f32| {
            let id = w.spawn(f, FactionId(0), "me", Vec3::new(x, 2000.0, 0.0), Quat::IDENTITY, Pilot::External);
            let s = w.get_mut(id).unwrap();
            (s.simple_physics, s.throttle) = (true, speed / class.max_speed);
            s.velocity = Vec3::new(0.0, 0.0, -speed);
            for _ in 0..60 * 5 {
                w.step();
            }
            w.get(id).unwrap().position.y
        };
        assert!(at(0.0, 0.2 * class.lift) < 1950.0, "too slow: it sinks");
        assert!(at(5000.0, 1.3 * class.lift) > 1999.0, "fast enough: the wings carry it, and no more than that");
    }

    #[test]
    fn craft_spawned_low_over_a_ground_are_lifted_clear_of_it() {
        let mut w = world();
        w.env = atmosphere(240.0);
        let f = w.rules.ship_id("fighter").unwrap();
        let id = w.spawn(f, FactionId(0), "low", Vec3::new(0.0, 100.0, 0.0), Quat::IDENTITY, Pilot::External);
        assert_eq!(w.get(id).unwrap().position.y, 540.0, "300 m above the ground");
        let high = w.spawn(f, FactionId(0), "high", Vec3::new(0.0, 2000.0, 0.0), Quat::IDENTITY, Pilot::External);
        assert_eq!(w.get(high).unwrap().position.y, 2000.0, "high enough already");
        // A station (static, not a ground installation) floats clear of the ground.
        let base = w.rules.ship_id("base").unwrap();
        let st = w.spawn(base, FactionId(0), "st", Vec3::new(0.0, 0.0, 0.0), Quat::IDENTITY, Pilot::External);
        let r = w.shapes[base.0 as usize].radius;
        assert!((w.get(st).unwrap().position.y - (240.0 + r)).abs() < 1e-3, "one radius above the ground");
    }

    #[test]
    fn ground_installations_are_set_down_on_the_terrain() {
        let mut w = world();
        w.env = atmosphere(240.0);
        let outpost = w.rules.ship_id("outpost").unwrap();
        let id =
            w.spawn(outpost, FactionId(2), "outpost", Vec3::new(100.0, 5000.0, 0.0), Quat::IDENTITY, Pilot::External);
        let y = w.get(id).unwrap().position.y;
        assert!((y - 240.0).abs() < 5.0, "on the ground, not in the air: {y}");
        assert!(w.rules.ship(outpost).kind.is_static(), "and it never moves");
    }

    #[test]
    fn ai_pilots_pull_up_near_the_ground() {
        let mut w = world();
        let f = w.rules.ship_id("fighter").unwrap();
        w.env = atmosphere(100.0);
        let low = w.spawn(f, FactionId(0), "low", Vec3::new(0.0, 180.0, 0.0), Quat::IDENTITY, Pilot::External);
        w.get_mut(low).unwrap().position.y = 180.0; // below the 300 m spawn lift
        w.get_mut(low).unwrap().velocity = Vec3::new(0.0, -40.0, -150.0);
        let c = crate::sim::ai::avoid_ground(&w, w.get(low).unwrap()).expect("diving at the ground");
        assert!(c.pitch.abs() > 0.1 && c.hold_speed.is_some());
        let high = w.spawn(f, FactionId(0), "high", Vec3::new(500.0, 3000.0, 0.0), Quat::IDENTITY, Pilot::External);
        assert!(crate::sim::ai::avoid_ground(&w, w.get(high).unwrap()).is_none());
    }

    #[test]
    fn gentle_touchdowns_land_hard_ones_crash_and_the_ceiling_is_an_exit() {
        let mut w = world();
        let f = w.rules.ship_id("fighter").unwrap();
        w.env = atmosphere(100.0);
        let lander = w.spawn(f, FactionId(0), "lander", Vec3::new(0.0, 101.0, 0.0), Quat::IDENTITY, Pilot::External);
        let crasher =
            w.spawn(f, FactionId(0), "crasher", Vec3::new(500.0, 101.0, 0.0), Quat::IDENTITY, Pilot::External);
        let leaver =
            w.spawn(f, FactionId(0), "leaver", Vec3::new(-500.0, 5100.0, 0.0), Quat::IDENTITY, Pilot::External);
        // Spawning lifts craft to 300 m over a ground; put these just above it.
        w.get_mut(lander).unwrap().position.y = 101.0;
        w.get_mut(crasher).unwrap().position.y = 101.0;
        w.get_mut(lander).unwrap().velocity = Vec3::new(10.0, -5.0, 0.0);
        w.get_mut(crasher).unwrap().velocity = Vec3::new(0.0, -120.0, 0.0);
        let hull = w.get(crasher).unwrap().hull;
        ground_and_ceiling(&mut w);
        let l = w.get(lander).unwrap();
        assert!(l.position.y >= 100.0 && l.velocity.y >= -1e-3, "landed: {:?}", l.velocity);
        let c = &w.ships[crasher.index as usize];
        assert!(!c.alive || c.hull < hull, "crashed: damaged");
        assert!(w.events.iter().any(|e| matches!(e, SimEvent::Collision { .. })));
        assert!(w.get(leaver).is_none() && w.ships[leaver.index as usize].departed, "left above the ceiling");
        assert_eq!(w.ground_height(0.0, 0.0), Some(100.0));
    }

    /// A disabled craft let go at `v`, `height` m over the ground: how often it was heard to hit,
    /// and what is left of it after `seconds`.
    fn wreck(v: Vec3, height: f32, seconds: f32) -> (usize, World, crate::sim::ShipId) {
        let mut w = world();
        let r = Arc::make_mut(&mut w.rules);
        r.flight.disabled = Some(Default::default());
        r.flight.collision.crash = 0.25;
        w.env = atmosphere(0.0);
        let f = w.rules.ship_id("fighter").unwrap();
        let id = w.spawn(f, FactionId(0), "w", Vec3::new(0.0, 900.0, 0.0), Quat::from_rotation_z(3.0), Pilot::External);
        let s = w.get_mut(id).unwrap();
        s.position.y = height;
        (s.velocity, s.yielded, s.shield_fore, s.shield_aft) = (v, true, 0.0, 0.0);
        let mut hits = 0;
        for _ in 0..(seconds / TICK) as usize {
            w.step();
            hits += w.events.iter().filter(|e| matches!(e, SimEvent::Collision { .. })).count();
        }
        (hits, w, id)
    }

    #[test]
    fn a_wreck_that_comes_down_slowly_is_hurt_and_lies_still() {
        // (Two metres down: some 6 m/s, upside down.)
        let (hits, w, id) = wreck(Vec3::new(3.0, 0.0, 0.0), 5.0, 20.0);
        let s = w.get(id).expect("it survives");
        assert!((1..=4).contains(&hits), "no hammering: {hits} impacts");
        assert!(
            s.velocity.length() < 1.0 && s.angular_velocity.length() < 0.1,
            "{} {}",
            s.velocity,
            s.angular_velocity
        );
    }

    #[test]
    fn a_wreck_that_comes_down_fast_is_destroyed() {
        for v in [Vec3::new(0.0, -90.0, 0.0), Vec3::new(0.0, -10.0, -250.0)] {
            let (_, w, id) = wreck(v, 60.0, 20.0);
            assert!(w.get(id).is_none(), "{v}");
        }
    }
}
