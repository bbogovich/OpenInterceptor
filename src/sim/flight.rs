//! # Flight model
//!
//! Turns a ship's [`Controls`] into motion, using the hull values from the rules (for the
//! original game they come straight from `GameSettings.ini`). Two models are available,
//! chosen per ruleset with `[flight] Model = …`:
//!
//! ## `newtonian` (the default)
//!
//! Space has no air: a ship keeps its velocity until something changes it.
//!
//! - **Throttle is thrust.** 0–100 % of the hull's `Acceleration` pushes along the nose.
//!   At zero throttle the ship *coasts* — it does not slow down.
//! - **Reverse** (`Z`) points the thrust backwards along the nose, to back up or slow.
//! - **Brake** (hold `B`) fires retro-thrusters against the direction of travel at full
//!   acceleration until the ship is stationary.
//! - **Speed limit.** The hull cannot exceed `MaxSpeed` (plus the afterburner `Boost`
//!   while burning); beyond it, thrust that would add speed is cancelled and any excess
//!   bleeds off at the hull's acceleration (e.g. after the afterburner stops).
//! - **Turning** changes where the nose points, not where the ship is going: a hard turn
//!   at speed makes the ship slide. VCT-equipped hulls can thrust sideways and up/down.
//! - **Speed hold** (match speed, and every AI pilot) is a flight computer: it uses the
//!   same thrusters, within the same limits, to hold a forward speed and cancel sideways
//!   drift. It cannot do anything a pilot could not.
//!
//! ## `assisted` (arcade, as many 1990s sims felt)
//!
//! Throttle sets a *target speed*; the ship accelerates or decelerates towards it, and
//! sideways drift is damped automatically. Kept as a ruleset option for mods.
//!
//! ## Turning (both models)
//!
//! | Rule key | Effect |
//! |---|---|
//! | `RollRate`, `PitchRate`, `YawRate` | °/s at zero speed |
//! | `LockSpeed` | speed at which pitch and yaw rates fall to zero (linear in between) |
//! | `AngularDamp` | 0 = turns respond instantly … 10 = sluggish |
//!
//! With `flight.turning` (the original's model, see [`Turning`]) the three rates are the
//! original's own numbers instead: a Lightning (Roll 200, Pitch/Yaw 100, AngularDamp 2)
//! rolls at 5 rad/s and pitches at 2.5 rad/s, settling with a 0.31 s time constant; AI
//! pilots turn at their class's fixed `ai_turn` rates.
//!
//! Quaternions represent orientation without the "gimbal lock" of yaw/pitch/roll angles;
//! multiplying `rotation * small_rotation` applies a turn in the ship's *own* frame.

use super::{Controls, Pilot, Ship};
use crate::content::equipment::SystemKind;
use crate::content::rules::{Drive, FlightModel, FlightRules, Ruleset, ShipClass, Turning};
use glam::{Quat, Vec3};

/// How much of the turn rate remains at `speed` (1 at rest, 0 at `lock_speed`).
pub fn turn_factor(speed: f32, lock_speed: f32) -> f32 {
    if lock_speed <= 0.0 {
        return 1.0;
    }
    (1.0 - speed.abs() / lock_speed).clamp(0.0, 1.0)
}

/// Time constant (seconds) for angular response from the original 0–10 damping value.
pub fn damping_time(angular_damp: f32) -> f32 {
    0.05 + angular_damp.max(0.0) * 0.06
}

/// Moves `current` towards `target` by at most `max_step`.
pub fn approach(current: f32, target: f32, max_step: f32) -> f32 {
    if current < target {
        (current + max_step).min(target)
    } else {
        (current - max_step).max(target)
    }
}

/// Moves vector `v` towards `target` by at most `max_step` (length of the change).
pub fn approach_vec(v: Vec3, target: Vec3, max_step: f32) -> Vec3 {
    let d = target - v;
    let len = d.length();
    if len <= max_step || len == 0.0 {
        target
    } else {
        v + d / len * max_step
    }
}

/// Applies throttle requests. Any manual throttle input cancels a speed hold.
pub fn update_throttle(ship: &mut Ship, controls: &Controls) {
    let manual =
        controls.toggle_reverse || controls.throttle_set.is_some() || controls.throttle_delta != 0.0 || controls.brake;
    if manual {
        ship.speed_hold = None;
    }
    if controls.toggle_reverse {
        ship.reverse = !ship.reverse;
    }
    if let Some(t) = controls.throttle_set {
        ship.throttle = t.clamp(0.0, 1.0);
    }
    ship.throttle = (ship.throttle + controls.throttle_delta).clamp(0.0, 1.0);
}

/// Advances one ship's flight by `dt` seconds.
pub fn step(ship: &mut Ship, class: &ShipClass, rules: &FlightRules, dt: f32) {
    let c = ship.controls;
    update_throttle(ship, &c);
    if class.max_speed <= 0.0 {
        // Static objects (stations) may still rotate slowly if given angular velocity.
        ship.rotation = (ship.rotation * Quat::from_scaled_axis(ship.angular_velocity * dt)).normalize();
        return;
    }
    if ship.adrift {
        drift(ship, dt);
        return;
    }
    turn(ship, class, rules, &c, dt);

    // --- Afterburner ---------------------------------------------------------------------
    let burn_cost = rules.afterburner_cost * dt;
    let engines = ship.thrust_factor();
    // Under `flight.drive` an AI ship never burns: the original's agents never run the
    // afterburner routine, and their thrust ignores it (D-20; it only drained energy).
    let ai_driven = rules.drive.is_some() && ship.drive_factor > 0.0 && matches!(ship.pilot, Pilot::Ai(_));
    ship.afterburning =
        c.afterburner && !ai_driven && !ship.reverse && !c.brake && ship.energy >= burn_cost && engines > 0.0;
    if ship.afterburning {
        ship.energy -= burn_cost;
    }
    ship.braking = c.brake;

    if let Some(wanted) = c.glide.filter(|_| class.glide) {
        // An engine nobody understands: any velocity, whichever way the nose points.
        let wanted = wanted.clamp_length_max(class.max_speed) * ship.thrust_factor();
        ship.velocity = approach_vec(ship.velocity, wanted, class.acceleration * ship.thrust_factor() * dt);
    } else if ship.simple_physics {
        // Without drift, but with the engines the campaign's rules give it.
        simple(ship, class, rules, &c, dt);
    } else if let Some(d) = &rules.drive {
        driven(ship, class, d, &c, dt);
    } else {
        match rules.model {
            FlightModel::Newtonian => newtonian(ship, class, rules, &c, dt),
            FlightModel::Assisted => assisted(ship, class, rules, &c, dt),
        }
    }
    if ship.dodge_push != Vec3::ZERO {
        // A dodge's side thrusters, on top of the engines (`dodge:`), dying away.
        ship.velocity += ship.dodge_push * dt;
        ship.dodge_push *= (-ship.dodge_fade * dt).exp();
        if ship.dodge_push.length_squared() < 1.0 {
            ship.dodge_push = Vec3::ZERO;
        }
    }
    ship.position += ship.velocity * dt;
}

/// How long a drifting craft's way and spin take to fall to about a third (1/e) under simple
/// physics, seconds.
const DRIFT_FADES: f32 = 8.0;

/// Nobody at the controls and no engines: the craft goes on as it was going, turning as it was
/// turning, until something pushes it. Under simple physics, where nothing else coasts for ever
/// either, both die away. (Over a planet the air and the ground see to that: `env`.)
fn drift(ship: &mut Ship, dt: f32) {
    (ship.afterburning, ship.braking) = (false, false);
    // From here on the fall is part of its velocity like any other motion.
    (ship.fall, ship.fall_applied, ship.dodge_push) = (0.0, 0.0, Vec3::ZERO);
    ship.tumble = (ship.tumble - dt).max(0.0);
    if ship.drift_fades {
        let keep = (-dt / DRIFT_FADES).exp();
        ship.velocity *= keep;
        ship.angular_velocity *= keep;
    }
    ship.rotation = (ship.rotation * Quat::from_scaled_axis(ship.angular_velocity * dt)).normalize();
    ship.position += ship.velocity * dt;
}

/// The turn rate (body axes, radians per second: pitch, yaw, roll) the stick asks for,
/// and the time constant the rate approaches it with, under the original's turn model
/// (see [`Turning`]). AI pilots get their class's fixed rates and no smoothing (a time
/// constant of 0).
pub fn original_turn(ship: &Ship, class: &ShipClass, t: &Turning, c: &Controls) -> (Vec3, f32) {
    let stick = Vec3::new(c.pitch.clamp(-1.0, 1.0), -c.yaw.clamp(-1.0, 1.0), -c.roll.clamp(-1.0, 1.0));
    if matches!(ship.pilot, Pilot::Ai(_)) {
        let [p, y, r] = class.ai_turn.unwrap_or(t.ai_rates);
        return (stick * Vec3::new(p, y, r), 0.0);
    }
    // Pitch and yaw fall to zero at LockSpeed; roll is not slowed by speed.
    let slow = turn_factor(ship.forward_speed(), class.lock_speed);
    let u = stick * Vec3::new(class.pitch_rate * slow, class.yaw_rate * slow, class.roll_rate) * t.gain;
    // Damaged controls (`q` < 1) respond more slowly; the original's floor is 1/40.
    let q = ship.efficiency(SystemKind::Manoeuvring).max(1.0 / 40.0);
    let k = t.k(class.angular_damp, q);
    (u / k, 1.0 / k)
}

/// Rotation from stick input, shared by both models.
fn turn(ship: &mut Ship, class: &ShipClass, rules: &FlightRules, c: &Controls, dt: f32) {
    // What the pilot's hands can still do after firing a gun that numbs them (`numbs:`).
    let hands = 1.0 - ship.numb;
    ship.numb = (ship.numb - ship.numb_fades * dt).max(0.0);
    if let Some(t) = &rules.turning {
        let (desired, tau) = original_turn(ship, class, t, c);
        let desired = desired * hands;
        // The same exact first-order step as below (ω ← ω·e^(−t/τ) + target·(1 − e^(−t/τ))),
        // which is what the original computes; τ = 0 jumps straight to the target.
        let (desired, tau) = if ship.tumble > 0.0 {
            ship.tumble = (ship.tumble - dt).max(0.0);
            (desired * 0.25, tau.max(0.05) * 6.0)
        } else {
            (desired, tau)
        };
        let blend = if tau > 0.0 { 1.0 - (-dt / tau).exp() } else { 1.0 };
        ship.angular_velocity += (desired - ship.angular_velocity) * blend;
        ship.rotation = (ship.rotation * Quat::from_scaled_axis(ship.angular_velocity * dt)).normalize();
        return;
    }
    // A damaged manoeuvring system turns at half rate; a knocked-out one not at all.
    let factor = turn_factor(ship.forward_speed(), class.lock_speed) * ship.efficiency(SystemKind::Manoeuvring);
    // Roll is not reduced by speed (the original data describes only pitch and yaw).
    let desired = Vec3::new(
        c.pitch.clamp(-1.0, 1.0) * class.pitch_rate.to_radians() * factor,
        -c.yaw.clamp(-1.0, 1.0) * class.yaw_rate.to_radians() * factor,
        -c.roll.clamp(-1.0, 1.0) * class.roll_rate.to_radians(),
    ) * hands;
    // A collision tumble (see `combat::ship_collisions`): the stick has a quarter of its
    // authority and the impact's spin dies away six times more slowly, so the craft
    // spins out of control for a moment, then recovers.
    let (desired, damping) = if ship.tumble > 0.0 {
        ship.tumble = (ship.tumble - dt).max(0.0);
        (desired * 0.25, damping_time(class.angular_damp) * 6.0)
    } else {
        (desired, damping_time(class.angular_damp))
    };
    // Exponential smoothing: frame-rate independent because it uses exp(-dt/τ).
    let blend = 1.0 - (-dt / damping).exp();
    ship.angular_velocity += (desired - ship.angular_velocity) * blend;
    ship.rotation = (ship.rotation * Quat::from_scaled_axis(ship.angular_velocity * dt)).normalize();
}

/// The newtonian model (see the module docs).
fn newtonian(ship: &mut Ship, class: &ShipClass, rules: &FlightRules, c: &Controls, dt: f32) {
    // Damaged engines give half thrust; knocked-out engines none (the ship coasts). The
    // speed limit's bleed-off still uses the full figure: it stands for drag-free
    // trimming by the flight computer, not for engine thrust.
    let accel = class.acceleration * ship.accel_factor * ship.thrust_factor();
    let bleed = class.acceleration;
    let top = top_speed(ship, class);
    let fwd = ship.forward();
    let cap = top + if ship.afterburning { rules.afterburner_boost } else { 0.0 };
    let hold = c.hold_speed.or(ship.speed_hold);
    let mut thrust = Vec3::ZERO;
    if c.brake {
        // Retro-thrust against the direction of travel, stopping exactly at zero.
        ship.velocity = approach_vec(ship.velocity, Vec3::ZERO, accel * dt);
    } else if let Some(target) = hold.filter(|_| !ship.afterburning) {
        // Flight computer: hold a forward speed and cancel sideways drift, using no more
        // than the hull's own acceleration.
        let target = target.clamp(-top * 0.5, top);
        ship.velocity = approach_vec(ship.velocity, fwd * target, accel * dt);
    } else {
        let power = if ship.afterburning { 2.0 } else { ship.throttle };
        let dir = if ship.reverse { -fwd } else { fwd };
        thrust += dir * accel * power;
    }
    if class.vct {
        let vct = ship.efficiency(SystemKind::Vct);
        thrust +=
            (ship.right() * c.slide.x + ship.up() * c.slide.y) * class.acceleration * rules.physics.vct_thrust * vct;
    }
    let before = ship.velocity.length();
    ship.velocity += thrust * dt;
    // Speed limit: thrust may not take the ship past the cap; excess bleeds off.
    let after = ship.velocity.length();
    if after > cap {
        let allowed = if before > cap { (before - bleed * dt).max(cap) } else { cap };
        ship.velocity *= allowed / after;
    }
}

/// Refreshes a ship's mass and engine power for [`driven`] (`flight.drive` only): the
/// hull, a fitted shield, the missiles still carried and the fitted systems; and the
/// engine power the beam and shield settings and switched-on systems leave.
pub fn update_drive(ship: &mut Ship, rules: &Ruleset) {
    let Some(d) = &rules.flight.drive else { return };
    let class = rules.ship(ship.class);
    let shield = if ship.shield_max > 0.0 { d.shield_mass } else { 0.0 };
    let missiles: f32 = ship.missiles.iter().map(|(m, n)| rules.missile(*m).mass * *n as f32).sum();
    let systems: f32 = ship.systems.iter().map(|s| rules.system(s.id).mass).sum();
    ship.mass = (class.mass + shield + missiles + systems).max(1.0);
    ship.engine_power = super::systems::engine_share(ship, rules);
}

/// Refreshes how fast the power left for the engines lets a ship fly (`power.engines`). Without
/// that rule both factors stay 1 and every craft flies as its class says.
pub fn update_engines(ship: &mut Ship, rules: &Ruleset) {
    let Some(e) = &rules.power.engines else { return };
    if !e.ai && matches!(ship.pilot, Pilot::Ai(_)) {
        return;
    }
    let left = f32::from(rules.power.budget) - super::systems::power_used(ship, rules) as f32;
    (ship.speed_factor, ship.accel_factor) = e.factors(left);
}

/// The top speed of `ship` as its engines are powered now, m/s (without the afterburner).
pub fn top_speed(ship: &Ship, class: &ShipClass) -> f32 {
    class.max_speed * ship.speed_factor
}

/// The original's motion model (see [`Drive`]): thrust along the nose and drag, stepped
/// exactly. The player's craft is held to `MaxSpeed`; AI ships are not.
fn driven(ship: &mut Ship, class: &ShipClass, d: &Drive, c: &Controls, dt: f32) {
    let fwd = ship.forward();
    let ai = matches!(ship.pilot, Pilot::Ai(_));
    let accel = if ai && ship.drive_factor > 0.0 {
        // AI: a speed request in m/s becomes the throttle whose terminal speed it is: with
        // `a = S × throttle` and `dv/dt = a − drag·v`, that is `v × drag / S` (the
        // original's `SetSpeed`). The throttle is held to −0.25..1.25: the original clamps
        // its setter to −0.25..1 but scales it by up to 1.25 (`0x585aec`; the sprint).
        let wanted = c.hold_speed.or(ship.speed_hold).map(|v| v * d.drag / ship.drive_factor);
        let throttle = wanted.unwrap_or(if ship.reverse { -ship.throttle } else { ship.throttle });
        // A disabled ship's thrust is zeroed (the original's `0x44d874`).
        ship.drive_factor * throttle.clamp(-0.25, 1.25) * if ship.disabled { 0.0 } else { 1.0 }
    } else {
        // Full forward push in m/s² at this power, engines and mass. A class with no
        // thrust figure uses its `acceleration` as that push instead.
        let push = if class.thrust > 0.0 { class.thrust * d.thrust_scale / ship.mass } else { class.acceleration };
        let full = push * ship.engine_power * ship.thrust_factor();
        let throttle = match c.hold_speed.or(ship.speed_hold) {
            // Match speed: the throttle whose terminal speed is the wanted speed.
            Some(v) if full > 0.0 => (v * d.drag / full).clamp(-d.reverse, 1.0),
            Some(_) => 0.0,
            None if c.brake => 0.0,
            None if ship.reverse => -ship.throttle * d.reverse,
            None => ship.throttle,
        };
        let boost = if ship.afterburning { push * d.afterburner * ship.thrust_factor() } else { 0.0 };
        full * throttle + boost
    };
    // dv/dt = a·fwd − drag·v has the exact solution v(t) = target + (v₀ − target)·e^(−drag·t),
    // with target = a·fwd / drag: frame-rate independent, and it never overshoots.
    if d.drag > 0.0 {
        let target = fwd * (accel / d.drag);
        ship.velocity = target + (ship.velocity - target) * (-d.drag * dt).exp();
    } else {
        ship.velocity += fwd * accel * dt;
    }
    if !ai {
        // The player's craft is scaled back to MaxSpeed, afterburner or not.
        let speed = ship.velocity.length();
        if speed > class.max_speed && speed > 0.0 {
            ship.velocity *= class.max_speed / speed;
        }
    }
}

/// The assisted (arcade) model: throttle is a target speed, drift is damped.
fn assisted(ship: &mut Ship, class: &ShipClass, rules: &FlightRules, c: &Controls, dt: f32) {
    let top = top_speed(ship, class);
    let mut target_forward = match c.hold_speed.or(ship.speed_hold) {
        Some(s) => s.clamp(-top * 0.5, top),
        None => ship.throttle * top * if ship.reverse { -0.5 } else { 1.0 },
    };
    if ship.afterburning {
        target_forward = top + rules.afterburner_boost;
    }
    if c.brake {
        target_forward = 0.0;
    }
    let inv = ship.rotation.inverse();
    let mut local = inv * ship.velocity; // x right, y up, -z forward
    let accel = class.acceleration * ship.accel_factor * ship.thrust_factor() * dt;
    local.z = approach(local.z, -target_forward, accel * if ship.afterburning { 2.0 } else { 1.0 });
    let slide = if class.vct {
        c.slide.clamp_length_max(1.0) * class.max_speed * rules.physics.vct_speed * ship.efficiency(SystemKind::Vct)
    } else {
        glam::Vec2::ZERO
    };
    local.x = approach(local.x, slide.x, accel);
    local.y = approach(local.y, slide.y, accel);
    ship.velocity = ship.rotation * local;
}

/// Simple physics (R-FLT-013): like a traditional space fighter game, the craft always
/// travels where its nose points. Forward speed approaches the throttle (or hold,
/// afterburner, brake) speed at the craft's acceleration, as in [`assisted`]; but the
/// sideways and vertical parts of the velocity are set outright to what the slide
/// thrusters ask for, so no drift survives a turn or a collision.
fn simple(ship: &mut Ship, class: &ShipClass, rules: &FlightRules, c: &Controls, dt: f32) {
    // Last tick's fall is not something the engines should fight (see `env::air`).
    ship.velocity.y += ship.fall_applied;
    match &rules.drive {
        // The original's engines: the power left for them decides the speed here too.
        Some(d) => driven(ship, class, d, c, dt),
        None => assisted(ship, class, rules, c, dt),
    }
    let slide = if class.vct {
        c.slide.clamp_length_max(1.0) * class.max_speed * rules.physics.vct_speed * ship.efficiency(SystemKind::Vct)
    } else {
        glam::Vec2::ZERO
    };
    // In body axes (x right, y up, −z forward): keep z, replace x and y.
    let mut local = ship.rotation.inverse() * ship.velocity;
    local.x = slide.x;
    local.y = slide.y;
    ship.velocity = ship.rotation * local;
    ship.velocity.y -= ship.fall;
    ship.fall_applied = ship.fall;
}

/// Keeps a ship inside the arena: at the boundary sphere it is placed on the surface
/// and its outward velocity is removed (it halts against the edge). Returns true if the
/// ship was held this tick.
pub fn hold_in_arena(ship: &mut Ship, radius: f32) -> bool {
    let d = ship.position.length();
    if radius <= 0.0 || d <= radius {
        return false;
    }
    let out = ship.position / d;
    ship.position = out * radius;
    let outward = ship.velocity.dot(out);
    if outward > 0.0 {
        ship.velocity -= out * outward;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::FactionId;
    use crate::sim::test_support::world;
    use crate::sim::{Pilot, TICK};

    fn fighter() -> (crate::sim::World, crate::sim::ShipId) {
        let mut w = world();
        let f = w.rules.ship_id("fighter").unwrap();
        let id = w.spawn(f, FactionId(0), "p", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        (w, id)
    }

    /// Runs `seconds` of flight with `controls` held (one-shot fields applied once).
    fn run(w: &mut crate::sim::World, id: crate::sim::ShipId, seconds: f32, controls: Controls) {
        let rules = w.rules.clone();
        let s = w.get_mut(id).unwrap();
        let mut c = controls;
        for _ in 0..(seconds / TICK).round() as usize {
            s.controls = c;
            update_engines(s, &rules);
            step(s, rules.ship(s.class), &rules.flight, TICK);
            c.throttle_set = None;
            c.throttle_delta = 0.0;
            c.toggle_reverse = false;
        }
    }

    fn assisted_world() -> (crate::sim::World, crate::sim::ShipId) {
        let (mut w, id) = fighter();
        let mut rules = (*w.rules).clone();
        rules.flight.model = FlightModel::Assisted;
        w.rules = std::sync::Arc::new(rules);
        (w, id)
    }

    #[test]
    fn numb_hands_turn_the_craft_slowly_and_recover() {
        // How far the nose comes round in half a second with the stick held over.
        let turned = |numb: f32| {
            let (mut w, id) = assisted_world();
            let s = w.get_mut(id).unwrap();
            (s.numb, s.numb_fades) = (numb, 0.25);
            run(&mut w, id, 0.5, Controls { yaw: 1.0, ..Default::default() });
            let s = w.get(id).unwrap();
            (s.rotation.angle_between(Quat::IDENTITY), s.numb)
        };
        let (free, _) = turned(0.0);
        let (slow, left) = turned(0.5);
        assert!(slow < free * 0.75 && slow > free * 0.3, "{slow} of {free}");
        assert!((left - 0.375).abs() < 0.01, "it wears off: {left}");
        let (mut w, id) = assisted_world();
        w.get_mut(id).unwrap().numb = 0.5;
        w.get_mut(id).unwrap().numb_fades = 0.25;
        run(&mut w, id, 2.1, Controls::default());
        assert_eq!(w.get(id).unwrap().numb, 0.0);
    }

    #[test]
    fn helpers() {
        assert_eq!(turn_factor(0.0, 1000.0), 1.0);
        assert_eq!(turn_factor(500.0, 1000.0), 0.5);
        assert_eq!(turn_factor(2000.0, 1000.0), 0.0);
        assert_eq!(turn_factor(5.0, 0.0), 1.0);
        assert!(damping_time(10.0) > damping_time(0.0));
        assert_eq!(approach(0.0, 10.0, 3.0), 3.0);
        assert_eq!(approach(9.0, 10.0, 3.0), 10.0);
        assert_eq!(approach(10.0, 0.0, 3.0), 7.0);
        assert_eq!(approach_vec(Vec3::ZERO, Vec3::X * 10.0, 4.0), Vec3::X * 4.0);
        assert_eq!(approach_vec(Vec3::X, Vec3::X * 2.0, 4.0), Vec3::X * 2.0);
    }

    #[test]
    fn newtonian_accelerates_to_the_cap_and_coasts() {
        let (mut w, id) = fighter();
        run(&mut w, id, 3.0, Controls { throttle_set: Some(1.0), ..Default::default() });
        assert!((w.get(id).unwrap().forward_speed() - 600.0).abs() < 0.5, "capped at MaxSpeed");
        // Cut the throttle: no slowing down in space.
        run(&mut w, id, 2.0, Controls { throttle_set: Some(0.0), ..Default::default() });
        let s = w.get(id).unwrap();
        assert!((s.forward_speed() - 600.0).abs() < 0.5, "coasts at {}", s.forward_speed());
        assert!(s.position.z < -2000.0, "moved forward (-Z)");
    }

    #[test]
    fn half_throttle_is_half_the_acceleration() {
        let (mut w, id) = fighter();
        run(&mut w, id, 1.0, Controls { throttle_set: Some(0.5), ..Default::default() });
        assert!((w.get(id).unwrap().forward_speed() - 150.0).abs() < 1.0, "300 m/s² × 0.5 × 1 s");
    }

    #[test]
    fn reverse_thrust_slows_and_then_backs_up() {
        let (mut w, id) = fighter();
        w.get_mut(id).unwrap().velocity = Vec3::NEG_Z * 300.0;
        run(&mut w, id, 0.5, Controls { toggle_reverse: true, throttle_set: Some(1.0), ..Default::default() });
        let s = w.get(id).unwrap();
        assert!(s.reverse);
        assert!((s.forward_speed() - 150.0).abs() < 1.0, "300 - 300×0.5");
        run(&mut w, id, 1.5, Controls::default());
        assert!(w.get(id).unwrap().forward_speed() < -100.0, "now moving backwards");
    }

    #[test]
    fn brake_stops_against_the_direction_of_travel() {
        let (mut w, id) = fighter();
        // Drifting sideways and forwards (after a hard turn): brake kills both.
        w.get_mut(id).unwrap().velocity = Vec3::new(200.0, 0.0, -200.0);
        run(&mut w, id, 0.5, Controls { brake: true, ..Default::default() });
        let v = w.get(id).unwrap().velocity.length();
        assert!((v - (282.84 - 150.0)).abs() < 1.0, "{v}");
        run(&mut w, id, 2.0, Controls { brake: true, ..Default::default() });
        assert_eq!(w.get(id).unwrap().velocity, Vec3::ZERO, "stops exactly, no overshoot");
        assert!(w.get(id).unwrap().braking);
    }

    #[test]
    fn turning_does_not_steer_the_velocity() {
        let (mut w, id) = fighter();
        w.get_mut(id).unwrap().velocity = Vec3::NEG_Z * 300.0;
        run(&mut w, id, 1.0, Controls { yaw: 1.0, ..Default::default() });
        let s = w.get(id).unwrap();
        assert!(s.forward().x > 0.3, "nose swung right");
        assert!((s.velocity - Vec3::NEG_Z * 300.0).length() < 1e-3, "still travelling the old way");
    }

    #[test]
    fn speed_hold_matches_speed_and_cancels_drift() {
        let (mut w, id) = fighter();
        w.get_mut(id).unwrap().velocity = Vec3::new(100.0, 0.0, -500.0);
        run(&mut w, id, 3.0, Controls { hold_speed: Some(250.0), ..Default::default() });
        let v = w.get(id).unwrap().velocity;
        assert!((v - Vec3::NEG_Z * 250.0).length() < 1e-3, "{v:?}");
        // Persistent hold (match speed) is cancelled by touching the throttle.
        let s = w.get_mut(id).unwrap();
        s.speed_hold = Some(100.0);
        run(&mut w, id, TICK, Controls { throttle_delta: 0.1, ..Default::default() });
        assert_eq!(w.get(id).unwrap().speed_hold, None);
    }

    #[test]
    fn afterburner_raises_the_cap_drains_energy_and_excess_bleeds_off() {
        let (mut w, id) = fighter();
        run(&mut w, id, 3.0, Controls { throttle_set: Some(1.0), afterburner: true, ..Default::default() });
        let s = w.get(id).unwrap();
        assert!((s.forward_speed() - 750.0).abs() < 0.5, "MaxSpeed + Boost");
        assert!(s.energy < 500.0 - 100.0);
        run(&mut w, id, 0.25, Controls::default());
        let sp = w.get(id).unwrap().forward_speed();
        assert!(sp < 750.0 && sp > 600.0, "bleeding off: {sp}");
        run(&mut w, id, 2.0, Controls::default());
        assert!((w.get(id).unwrap().forward_speed() - 600.0).abs() < 0.5);
        // With no energy the afterburner cuts out.
        w.get_mut(id).unwrap().energy = 0.0;
        run(&mut w, id, TICK, Controls { afterburner: true, ..Default::default() });
        assert!(!w.get(id).unwrap().afterburning);
    }

    #[test]
    fn vct_thrusts_sideways() {
        let (mut w, id) = fighter();
        run(&mut w, id, 1.0, Controls { slide: glam::Vec2::new(1.0, 0.0), ..Default::default() });
        assert!((w.get(id).unwrap().velocity.x - 150.0).abs() < 1.0, "half the main engine's acceleration");
    }

    #[test]
    fn pitching_up_raises_the_nose_and_rates_fall_with_speed() {
        let (mut w, id) = fighter();
        run(&mut w, id, 0.5, Controls { pitch: 1.0, ..Default::default() });
        let slow_up = w.get(id).unwrap().forward().y;
        assert!(slow_up > 0.3, "nose up: {slow_up}");
        let (mut w2, id2) = fighter();
        w2.get_mut(id2).unwrap().velocity = Vec3::NEG_Z * 600.0;
        run(&mut w2, id2, 0.5, Controls { pitch: 1.0, ..Default::default() });
        assert!(w2.get(id2).unwrap().forward().y < slow_up);
    }

    #[test]
    fn yaw_right_and_roll_right_turn_the_expected_way() {
        let (mut w, id) = fighter();
        run(&mut w, id, 0.3, Controls { yaw: 1.0, ..Default::default() });
        assert!(w.get(id).unwrap().forward().x > 0.1, "nose swings right (+X)");
        let (mut w, id) = fighter();
        run(&mut w, id, 0.3, Controls { roll: 1.0, ..Default::default() });
        assert!(w.get(id).unwrap().up().x > 0.1, "rolling right tips the top to the right");
    }

    #[test]
    fn assisted_model_holds_throttle_speed_and_damps_drift() {
        let (mut w, id) = assisted_world();
        run(&mut w, id, 3.0, Controls { throttle_set: Some(1.0), ..Default::default() });
        assert!((w.get(id).unwrap().forward_speed() - 600.0).abs() < 1e-2);
        run(&mut w, id, 3.0, Controls { throttle_set: Some(0.0), ..Default::default() });
        assert!(w.get(id).unwrap().forward_speed().abs() < 1e-2, "assisted: zero throttle stops");
        w.get_mut(id).unwrap().velocity = Vec3::new(50.0, 0.0, 0.0);
        run(&mut w, id, 1.0, Controls::default());
        assert!(w.get(id).unwrap().velocity.length() < 1e-3, "drift damped");
        run(&mut w, id, 2.0, Controls { slide: glam::Vec2::new(1.0, 0.0), ..Default::default() });
        assert!((w.get(id).unwrap().velocity.x - 150.0).abs() < 1.0);
        run(&mut w, id, 1.0, Controls { toggle_reverse: true, throttle_set: Some(1.0), ..Default::default() });
        run(&mut w, id, 1.0, Controls { brake: true, ..Default::default() });
        assert!(w.get(id).unwrap().forward_speed().abs() < 1e-2, "brake = stop");
        run(&mut w, id, 3.0, Controls { hold_speed: Some(200.0), ..Default::default() });
        assert!((w.get(id).unwrap().forward_speed() - 200.0).abs() < 1e-2);
        // Reverse is still engaged from above, which blocks the afterburner: disengage it.
        run(&mut w, id, 3.0, Controls { afterburner: true, toggle_reverse: true, ..Default::default() });
        assert!(w.get(id).unwrap().forward_speed() > 700.0);
    }

    #[test]
    fn simple_physics_has_no_drift() {
        let (mut w, id) = fighter(); // the campaign flies Newtonian
        w.get_mut(id).unwrap().simple_physics = true;
        run(&mut w, id, 3.0, Controls { throttle_set: Some(1.0), ..Default::default() });
        let s = w.get(id).unwrap();
        let speed = s.forward_speed();
        assert!(speed > 100.0, "throttle drives it forward");
        // Turn hard: the velocity turns with the nose, nothing is left sideways.
        run(&mut w, id, 1.0, Controls { yaw: 1.0, ..Default::default() });
        let s = w.get(id).unwrap();
        let v = s.body_velocity();
        assert!(v.x.abs() < 1e-2 && v.y.abs() < 1e-2, "no drift after a turn: {v:?}");
        // A knock sideways (a collision) is gone on the next tick.
        let knock = w.get(id).unwrap().rotation * Vec3::X * 80.0;
        w.get_mut(id).unwrap().velocity += knock;
        run(&mut w, id, TICK, Controls::default());
        assert!(w.get(id).unwrap().body_velocity().x.abs() < 1e-2);
        // The same turn under Realistic physics leaves drift.
        let (mut w, id) = fighter();
        run(&mut w, id, 3.0, Controls { throttle_set: Some(1.0), ..Default::default() });
        run(&mut w, id, 1.0, Controls { yaw: 1.0, ..Default::default() });
        assert!(w.get(id).unwrap().body_velocity().x.abs() > 1.0, "realistic: drift");
    }

    #[test]
    fn the_power_nobody_uses_drives_the_engines() {
        use crate::content::equipment::EnginePower;
        let speed_at = |beam: u8, shield: u8, simple: bool| {
            let (mut w, id) = assisted_world();
            let mut rules = (*w.rules).clone();
            rules.power.budget = 12;
            rules.power.engines = Some(EnginePower { rated: 8.0, speed: 0.6, thrust: 1.0, least: 0.25, ai: false });
            w.rules = std::sync::Arc::new(rules);
            let s = w.get_mut(id).unwrap();
            (s.power.beam, s.power.shield, s.simple_physics) = (beam, shield, simple);
            run(&mut w, id, 0.5, Controls { throttle_set: Some(1.0), ..Default::default() });
            let early = w.get(id).unwrap().forward_speed();
            run(&mut w, id, 8.0, Controls::default());
            (early, w.get(id).unwrap().forward_speed())
        };
        for simple in [false, true] {
            // Four steps in use, eight left: as the class says (600 m/s, 300 m/s²).
            let (early, top) = speed_at(2, 2, simple);
            assert!((early - 150.0).abs() < 1.0 && (top - 600.0).abs() < 0.1, "{early} {top}");
            // Nothing for guns and shields: half as much power again.
            let (early, top) = speed_at(0, 0, simple);
            assert!((early - 225.0).abs() < 1.0 && (top - 780.0).abs() < 0.1, "{early} {top}");
            // Everything on: half the power.
            let (early, top) = speed_at(4, 4, simple);
            assert!((early - 75.0).abs() < 1.0 && (top - 420.0).abs() < 0.1, "{early} {top}");
        }
        // It never falls below the floor, not even with nothing left.
        let e = EnginePower { rated: 8.0, speed: 1.0, thrust: 1.0, least: 0.25, ai: false };
        assert_eq!(e.factors(0.0), (0.25, 0.25));
    }

    #[test]
    fn simple_physics_only_on_the_first_three_levels() {
        let mut rules = (*crate::sim::test_support::rules()).clone();
        for (level, allowed) in [(0, true), (1, true), (2, true), (3, false), (4, false)] {
            rules.difficulty = level;
            assert_eq!(rules.simple_physics_allowed(), allowed, "level {level}");
        }
    }

    #[test]
    fn energy_and_shields_recharge_up_to_capacity() {
        let (mut w, id) = fighter();
        {
            let s = w.get_mut(id).unwrap();
            s.energy = 0.0;
            s.shield_fore = 0.0;
        }
        // Recharge lives in `sim::systems` and follows the power setting: the default
        // start level D gives 75% of the hull's EnergyRecharge (50/s).
        let recharge = |w: &mut crate::sim::World, seconds: f32| {
            let rules = w.rules.clone();
            let s = w.get_mut(id).unwrap();
            for _ in 0..(seconds / TICK).round() as usize {
                crate::sim::systems::recharge(s, rules.ship(s.class), &rules.power, TICK);
            }
        };
        recharge(&mut w, 1.0);
        let s = w.get(id).unwrap();
        assert!((s.energy - 37.5).abs() < 1.0, "{}", s.energy);
        assert!(s.shield_fore > 0.0);
        recharge(&mut w, 100.0);
        let s = w.get(id).unwrap();
        assert_eq!((s.energy, s.shield_fore), (500.0, 40.0));
        // With `shield_delay` a hit stops the shields' recharge for that long, not the energy's.
        let mut rules = (*w.rules).clone();
        let class = w.get(id).unwrap().class;
        rules.ships[class.0 as usize].shield_delay = 5.0;
        w.rules = std::sync::Arc::new(rules);
        let nose = w.get(id).unwrap().position + w.get(id).unwrap().forward() * 5.0;
        crate::sim::combat::apply_damage(&mut w, id, 10.0, nose);
        w.get_mut(id).unwrap().energy = 0.0;
        recharge(&mut w, 4.9);
        let s = w.get(id).unwrap();
        assert!(s.shield_fore == 30.0 && s.energy > 0.0, "{} {}", s.shield_fore, s.energy);
        recharge(&mut w, 1.0);
        assert!(w.get(id).unwrap().shield_fore > 30.0);
    }

    #[test]
    fn the_original_turn_model_matches_the_lightning() {
        let (mut w, id) = fighter();
        let mut rules = (*w.rules).clone();
        rules.flight.turning = Some(Turning { gain: 0.08, damping: 4.0, damp_step: 0.1, ai_rates: [2.0, 2.0, 3.0] });
        w.rules = std::sync::Arc::new(rules);
        let t = w.rules.flight.turning.clone().unwrap();
        // The test fighter has the Lightning's numbers: roll 200, pitch 100, AngularDamp 2.
        assert!((t.steady_rate(200.0, 2.0) - 5.0).abs() < 1e-4);
        assert!((1.0 / t.k(2.0, 1.0) - 0.3125).abs() < 1e-4, "time constant");
        // After one time constant the roll rate is 63 % of the way to 5 rad/s.
        run(&mut w, id, 0.3125, Controls { roll: 1.0, ..Default::default() });
        let roll = -w.get(id).unwrap().angular_velocity.z;
        assert!((roll - 5.0 * (1.0 - (-1.0f32).exp())).abs() < 0.05, "{roll}");
        run(&mut w, id, 3.0, Controls { roll: 1.0, ..Default::default() });
        assert!((-w.get(id).unwrap().angular_velocity.z - 5.0).abs() < 1e-3);
        // At half of LockSpeed pitch is halved; AI pilots use their fixed rates at once.
        let s = w.get_mut(id).unwrap();
        s.velocity = Vec3::NEG_Z * 500.0;
        let class = w.rules.ship(w.get(id).unwrap().class).clone();
        let (want, _) = original_turn(w.get(id).unwrap(), &class, &t, &Controls { pitch: 1.0, ..Default::default() });
        assert!((want.x - 1.25).abs() < 1e-4, "{want:?}");
        let mut ai = w.get(id).unwrap().clone();
        ai.pilot = Pilot::Ai(crate::sim::ai::AiState::new(crate::sim::ai::Behaviour::Wingman, None, Vec3::ZERO));
        let (want, tau) = original_turn(&ai, &class, &t, &Controls { pitch: 0.5, roll: 1.0, ..Default::default() });
        assert_eq!((want, tau), (Vec3::new(1.0, 0.0, -3.0), 0.0));
    }

    /// The test fighter as a Lightning under the original's drive: 75 kN, 8,300 kg as
    /// fitted, beams and shields at C (engine power 2/3).
    fn lightning_drive() -> (crate::sim::World, crate::sim::ShipId) {
        let (mut w, id) = fighter();
        let mut rules = (*w.rules).clone();
        rules.flight.drive = Some(Drive {
            drag: 2.0,
            thrust_scale: 100_000.0,
            power_cost: 1.0 / 12.0,
            reverse: 0.5,
            afterburner: 0.5,
            shield_mass: 0.0,
            ai_speed_range: [100.0, 500.0],
        });
        let f = rules.ship_id("fighter").unwrap();
        rules.ships[f.0 as usize].thrust = 75.0;
        rules.ships[f.0 as usize].mass = 8300.0;
        w.rules = std::sync::Arc::new(rules);
        let s = w.get_mut(id).unwrap();
        (s.power.beam, s.power.shield) = (2, 2);
        let rules = w.rules.clone();
        update_drive(w.get_mut(id).unwrap(), &rules);
        (w, id)
    }

    #[test]
    fn the_original_drive_settles_where_thrust_meets_drag() {
        let (mut w, id) = lightning_drive();
        let s = w.get(id).unwrap();
        assert!((s.engine_power - 2.0 / 3.0).abs() < 1e-5 && s.mass == 8300.0);
        // a = 75 kN × 100,000 × 2/3 × 50 % / 8,300 kg ≈ 301 m/s²; terminal a/2 ≈ 151 m/s.
        let terminal = 75.0 * 100_000.0 * (2.0 / 3.0) * 0.5 / 8300.0 / 2.0;
        run(&mut w, id, 6.0, Controls { throttle_set: Some(0.5), ..Default::default() });
        assert!((w.get(id).unwrap().forward_speed() - terminal).abs() < 0.5, "{}", w.get(id).unwrap().forward_speed());
        // Cut the throttle: drag brings the ship to rest (no coasting).
        run(&mut w, id, 6.0, Controls { throttle_set: Some(0.0), ..Default::default() });
        assert!(w.get(id).unwrap().forward_speed().abs() < 1.0);
        // Full throttle and the afterburner: held to MaxSpeed 600.
        run(&mut w, id, 6.0, Controls { throttle_set: Some(1.0), afterburner: true, ..Default::default() });
        assert!(w.get(id).unwrap().forward_speed() <= 600.0 + 1e-3);
        assert!(w.get(id).unwrap().forward_speed() > 2.0 * terminal);
        // Match speed picks the throttle that settles at the wanted speed.
        run(&mut w, id, 6.0, Controls { hold_speed: Some(100.0), ..Default::default() });
        assert!((w.get(id).unwrap().forward_speed() - 100.0).abs() < 0.5);
    }

    #[test]
    fn ai_ships_drive_by_their_factor_with_no_cap() {
        let (mut w, id) = lightning_drive();
        let s = w.get_mut(id).unwrap();
        s.pilot = Pilot::Ai(crate::sim::ai::AiState::new(crate::sim::ai::Behaviour::Wingman, None, Vec3::ZERO));
        s.drive_factor = 500.0;
        // D-19: a request in m/s is the throttle that settles there (200 × 2 / 500 = 0.8).
        run(&mut w, id, 6.0, Controls { hold_speed: Some(200.0), ..Default::default() });
        assert!((w.get(id).unwrap().forward_speed() - 200.0).abs() < 0.5, "{}", w.get(id).unwrap().forward_speed());
        // Full throttle is S / drag = 250 m/s; a request above that is held to throttle
        // 1.25 (the original's setter scale): 312.5 m/s, whatever the class's max_speed.
        run(&mut w, id, 6.0, Controls { hold_speed: Some(250.0), ..Default::default() });
        assert!((w.get(id).unwrap().forward_speed() - 250.0).abs() < 0.5);
        run(&mut w, id, 6.0, Controls { hold_speed: Some(600.0), ..Default::default() });
        assert!((w.get(id).unwrap().forward_speed() - 312.5).abs() < 0.5);
        // D-20: an AI ship under `flight.drive` never burns, so its energy is not drained.
        let e = w.get(id).unwrap().energy;
        run(&mut w, id, 5.0, Controls { hold_speed: Some(250.0), afterburner: true, ..Default::default() });
        let s = w.get(id).unwrap();
        assert!(!s.afterburning && s.energy >= e, "{} {}", s.energy, e);
        // Factors are rolled within the class's range plus the level, then held to 100..500.
        let s = crate::content::rules::AiSpeed { min: 350.0, max: 400.0, level_step: 40.0 };
        assert_eq!(s.pick(0, 0.0, [100.0, 500.0]), 350.0);
        assert_eq!(s.pick(4, 1.0, [100.0, 500.0]), 500.0);
    }

    #[test]
    fn static_objects_do_not_move() {
        let mut w = world();
        let b = w.rules.ship_id("base").unwrap();
        let id = w.spawn(b, FactionId(2), "b", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        w.get_mut(id).unwrap().angular_velocity = Vec3::new(0.0, 0.1, 0.0);
        run(&mut w, id, 1.0, Controls { throttle_set: Some(1.0), ..Default::default() });
        let s = w.get(id).unwrap();
        assert_eq!(s.position, Vec3::ZERO);
        assert!(s.forward().x.abs() > 0.05, "but they can spin");
    }

    #[test]
    fn the_arena_edge_halts_outward_motion() {
        let (mut w, id) = fighter();
        let s = w.get_mut(id).unwrap();
        s.position = Vec3::new(1010.0, 0.0, 0.0);
        s.velocity = Vec3::new(100.0, 50.0, 0.0);
        assert!(hold_in_arena(s, 1000.0));
        assert_eq!(s.position, Vec3::new(1000.0, 0.0, 0.0));
        assert_eq!(s.velocity, Vec3::new(0.0, 50.0, 0.0), "tangential motion kept");
        assert!(!hold_in_arena(s, 1000.0), "on the edge is inside");
        assert!(!hold_in_arena(s, 0.0), "radius 0 = unlimited");
    }

    #[test]
    fn a_disabled_craft_goes_on_as_it_was_going() {
        for simple in [false, true] {
            let (mut w, id) = fighter();
            std::sync::Arc::make_mut(&mut w.rules).flight.disabled = Some(Default::default());
            let s = w.get_mut(id).unwrap();
            (s.simple_physics, s.yielded, s.disabled) = (simple, true, true);
            (s.velocity, s.angular_velocity) = (Vec3::new(60.0, -80.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
            (0..60 * 5).for_each(|_| w.step());
            let s = w.get(id).unwrap();
            let way = s.velocity.normalize().dot(Vec3::new(0.6, -0.8, 0.0));
            assert!(way > 0.999, "sideways, whatever its nose does: {}", s.velocity);
            let (speed, spin) = (s.velocity.length(), s.angular_velocity.length());
            match simple {
                false => assert!(speed > 99.9 && spin > 0.99, "for ever: {speed} {spin}"),
                true => assert!((30.0..70.0).contains(&speed) && spin < 0.7, "dying away: {speed} {spin}"),
            }
        }
    }
}
