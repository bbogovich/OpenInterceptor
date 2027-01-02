//! # Weapons, damage and collisions
//!
//! Per tick, [`step`] does, in order:
//!
//! 1. **Missile lock** — a ship's target must stay inside the lock cone
//!    (`[flight] LockAngleDegrees`) for the selected missile's `LockTime`.
//! 2. **Firing** — beams (respecting link mode, cooldowns and energy) and missiles.
//! 3. **Bolts** — move along their path; the *segment* travelled is tested against
//!    every ship's collision shape (see [`super::collision`]).
//! 4. **Missiles** — steer towards their locked target, then impact or proximity fuse.
//!
//! [`apply_damage`] implements the layered damage model: **shields** (fore or aft,
//! depending on which side was hit) → **armour** → **hull**. A ship dies when its hull
//! reaches zero.
//!
//! ## Borrowing pattern
//!
//! Firing needs to read one ship and push into `world.bolts` — two different fields of
//! the same `World`. Rust allows borrowing *different fields* mutably at the same time
//! (`&mut world.ships[i]` and `&mut world.bolts`), but not the whole `World` twice. So
//! the functions here borrow fields, or collect "what should happen" into a small list
//! first and apply it afterwards (see `hits` in [`move_bolts`]).

use super::collision::{inside_shape, segment_shape, segment_sphere};
use super::{Bolt, LinkMode, Missile, Ship, ShipId, SimEvent, World};
use crate::content::equipment::ArmorMode;
use crate::content::equipment::SystemKind;
use crate::content::rules::MissileId;
use crate::content::rules::{DamageMode, DamageModel, DestroyedWhen, Ruleset};
use glam::Vec3;

/// Fraction of the bounding radius used for fighter-to-fighter collisions.
pub const BODY_RADIUS_FRACTION: f32 = 0.6;

/// How fast a craft found inside a large hull is moved out of it, metres per second.
const ESCAPE_SPEED: f32 = 40.0;

/// Runs one tick of combat (see the module docs).
pub fn step(w: &mut World, dt: f32) {
    let rules = w.rules.clone();
    for i in 0..w.ships.len() {
        if !w.ships[i].alive {
            continue;
        }
        let id = w.id_of(i);
        update_lock(w, i, dt);
        fire_beams(w, i, id, dt);
        handle_missile_controls(w, i, id, dt);
        let s = &mut w.ships[i];
        if s.controls.cycle_beam {
            let class = rules.ship(s.class);
            if let Some(k) = next_beam_type(&class.beams, s.next_mount) {
                s.next_mount = k;
                let text = rules.beam(class.beams[k]).name.to_uppercase();
                w.events.push(SimEvent::Message { ship: id, text });
            }
        }
        let s = &mut w.ships[i];
        if s.controls.cycle_link {
            s.link_mode = match s.link_mode {
                LinkMode::Linked => LinkMode::Full,
                LinkMode::Full => LinkMode::Unlinked,
                LinkMode::Unlinked => LinkMode::Linked,
            };
            let text = format!("Weapons {:?}", s.link_mode).to_uppercase();
            w.events.push(SimEvent::Message { ship: id, text });
        }
    }
    point_defence(w, dt);
    move_bolts(w, dt);
    super::guidance::step(w, dt, &rules);
}

/// Point defence: each ship with `point_defence` fires at the nearest hostile missile
/// in range when its guns are ready and it has the energy. A shot destroys the missile
/// with the class's `chance` (rolled on the world's seeded generator, so a battle
/// replays identically). Decoys are fair game: the guns cannot tell them apart.
fn point_defence(w: &mut World, dt: f32) {
    let rules = w.rules.clone();
    for i in 0..w.ships.len() {
        let s = &mut w.ships[i];
        if !s.alive {
            continue;
        }
        // An object shown in a state (a station under construction) has no guns yet.
        let Some(pd) = rules.ship(s.class).point_defence.filter(|_| s.look_state.is_none()) else { continue };
        s.pd_cooldown = (s.pd_cooldown - dt).max(0.0);
        if s.pd_cooldown > 0.0 || s.energy < pd.energy {
            continue;
        }
        let (me, at) = (s.faction, s.position);
        let nearest = w
            .missiles
            .iter()
            .enumerate()
            .filter(|(_, m)| rules.hostile(me, m.faction))
            .map(|(k, m)| (k, m.position.distance(at)))
            .filter(|(_, d)| *d <= pd.range)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((k, _)) = nearest else { continue };
        let s = &mut w.ships[i];
        s.pd_cooldown = 1.0 / pd.rate;
        s.energy -= pd.energy;
        let hit = w.random() < pd.chance;
        let to = w.missiles[k].position;
        let id = w.id_of(i);
        w.events.push(SimEvent::PointDefence { ship: id, from: at, to, hit });
        if hit {
            let m = w.missiles.swap_remove(k);
            super::guidance::silence(w, &m);
            let effect = rules.missile(m.class).explosion;
            w.events.push(SimEvent::MissileExploded { position: m.position, effect });
        }
    }
}

/// What it takes to lock missile `mid`: the build-up time, the cone's half-angle in
/// degrees, and the range in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LockZone {
    pub time: f32,
    pub cone: f32,
    pub range: f32,
}

/// The lock values of `ship` for missile `mid`. A sensor with lock values sets the time,
/// cone and range (the original's SensorTargetingSystem1–3); otherwise the missile and
/// `flight.lock_angle` do. The head-up display's ring is drawn from the same numbers.
pub fn lock_zone(w: &World, ship: &Ship, mid: MissileId) -> LockZone {
    let m = w.rules.missile(mid);
    let sensor = ship.system(SystemKind::Sensors).map(|(_, s)| w.rules.system(s.id));
    let pick = |v: Option<f32>, fallback: f32| v.filter(|x| *x > 0.0).unwrap_or(fallback);
    LockZone {
        time: pick(sensor.map(|s| s.lock_time), m.lock_time),
        cone: pick(sensor.map(|s| s.lock_angle), w.rules.flight.lock_angle),
        range: pick(sensor.map(|s| s.lock_range), m.speed * m.duration),
    }
}

/// Updates missile-lock progress on the ship in slot `i`.
fn update_lock(w: &mut World, i: usize, dt: f32) {
    let ship = &w.ships[i];
    let target = ship.target.and_then(|t| w.get(t));
    let rack = ship.missiles.get(ship.selected_rack).filter(|(_, n)| *n > 0);
    let (Some(t), Some(&(mid, _))) = (target, rack) else {
        w.ships[i].lock = Default::default();
        return;
    };
    let fl = &w.rules.flight;
    let LockZone { time: lock_time, mut cone, range } = lock_zone(w, ship, mid);
    if ship.lock.locked {
        cone = (cone * fl.lock_hold).min(180.0);
    }
    let decay = fl.lock_decay;
    let to = t.position - ship.position;
    let in_range = to.length() <= range;
    let in_cone = to.normalize_or_zero().dot(ship.forward()) >= cone.to_radians().cos();
    // Damaged sensors lock more slowly (not at all when knocked out); a target running
    // ECM slows the rate by its `lock_factor`.
    let rate = ship.efficiency(SystemKind::Sensors)
        * t.system(SystemKind::Ecm).filter(|(_, e)| e.on).map_or(1.0, |(_, e)| w.rules.system(e.id).lock_factor)
        // A jamming probe nearby halves it again, and so does an ion storm.
        * if super::systems::jammed(w, ship) { 0.5 } else { 1.0 }
        * if w.hazards.ion_storm.is_some() { 0.5 } else { 1.0 };
    let id = w.id_of(i);
    let s = &mut w.ships[i];
    if in_range && in_cone && rate > 0.0 {
        // Built up to the lock time and no further (DERIVED: the original's timer is not
        // seen to stop, but a lock that outlasted its build-up by minutes is not played).
        s.lock.progress = (s.lock.progress + dt * rate).min(lock_time);
        if !s.lock.locked && s.lock.progress >= lock_time {
            s.lock.locked = true;
            w.events.push(SimEvent::LockAcquired { ship: id });
        }
    } else if decay && s.lock.progress > dt {
        // `flight.lock_decay`: the lock runs down as fast as it built up.
        s.lock.progress -= dt;
        s.lock.locked = false;
    } else {
        s.lock = Default::default();
    }
}

/// Where beam mount `k` of `n` sits on a ship of radius `r` (model space).
pub fn mount_offset(k: usize, n: usize, r: f32) -> Vec3 {
    let spread = if n > 1 { (k as f32 / (n - 1) as f32 - 0.5) * r * 0.6 } else { 0.0 };
    Vec3::new(spread, -0.1 * r, -0.5 * r)
}

/// The first mount after `from` (wrapping round) that carries another type of beam than
/// `from` does; `None` when every mount carries the same (the original's `0x4fff7b`).
pub fn next_beam_type(beams: &[crate::content::rules::BeamId], from: usize) -> Option<usize> {
    let n = beams.len();
    let from = from % n.max(1);
    (1..n).map(|step| (from + step) % n).find(|&k| beams[k] != beams[from])
}

/// The next mount after `from` (wrapping round) with the same type of beam, if any.
fn next_of_type(beams: &[crate::content::rules::BeamId], from: usize) -> Option<usize> {
    let n = beams.len();
    (1..n).map(|step| (from + step) % n).find(|&k| beams[k] == beams[from])
}

/// What these guns do to the pilot who has just fired them (`numbs:`): each shot takes a share of
/// the craft's turn rate, which [`super::flight`] gives back a little every tick.
fn numb_hands(s: &mut Ship, rules: &Ruleset, guns: impl Iterator<Item = crate::content::rules::BeamId>) {
    let faction = &rules.factions[s.faction.0 as usize].id;
    for gun in guns {
        let Some(n) = &rules.beam(gun).numbs else { continue };
        if n.spares.iter().any(|f| f.eq_ignore_ascii_case(faction)) {
            continue;
        }
        // (A gun with a lower `most` never makes it better.)
        s.numb = s.numb.max((s.numb + n.per_shot).min(n.most));
        s.numb_fades = n.most / n.recovers;
    }
}

fn fire_beams(w: &mut World, i: usize, id: ShipId, dt: f32) {
    let rules = w.rules.clone();
    let radius = w.shapes[w.ships[i].class.0 as usize].radius;
    let s = &mut w.ships[i];
    for c in &mut s.beam_cooldown {
        *c -= dt;
    }
    // An AI pilot's fire mode for this tick (`skill.fire_mode: pilot`).
    if let Some(mode) = s.controls.link {
        s.link_mode = mode;
    }
    let class = rules.ship(s.class);
    let n = class.beams.len();
    if let Some(k) = s.controls.select_beam.filter(|k| *k < n) {
        s.next_mount = k;
    }
    if !s.controls.fire_beams || n == 0 {
        return;
    }
    // The original: beams cannot fire while the tractor beam is on.
    if s.is_on(SystemKind::Tractor) {
        if s.beam_cooldown.iter().all(|c| *c <= 0.0) {
            s.beam_cooldown.iter_mut().for_each(|c| *c = 1.0);
            w.events.push(SimEvent::Message { ship: id, text: "BEAMS OFF-LINE: TRACTOR BEAM ON".into() });
        }
        return;
    }
    // Which mounts fire this tick depends on the link mode.
    let original = rules.flight.link_modes == crate::content::rules::LinkModes::Original;
    let selected = s.next_mount % n;
    let group: Vec<usize> = match s.link_mode {
        LinkMode::Full => (0..n).collect(),
        // The original: every mount of the selected mount's beam type (flight README §3).
        LinkMode::Linked if original => (0..n).filter(|&k| class.beams[k] == class.beams[selected]).collect(),
        LinkMode::Linked => {
            let start = s.next_mount % n;
            (start..(start + 2).min(n)).collect()
        }
        LinkMode::Unlinked => vec![selected],
    };
    // Damaged mounts (`damage.mounts`): at half health or less a mount fires at half
    // rate, at a quarter or less not at all (the original, flight README §3).
    let group: Vec<(usize, f32)> =
        group.into_iter().map(|k| (k, mount_rate(&rules, class, s, k))).filter(|&(_, r)| r > 0.0).collect();
    if group.is_empty() {
        // Every mount of this group is out: move on to the next one. (The original stays
        // with the type; its pilot chooses another.)
        s.next_mount =
            if original { next_of_type(&class.beams, selected).unwrap_or(selected) } else { (selected + 1) % n };
        return;
    }
    let free = s.controls.free_fire;
    // The original's mounts fire each on their own: those whose timer has run out, as
    // far as the energy pays for them one by one. The engine's group waits for all.
    let group: Vec<(usize, f32)> = if original && !free {
        let mut energy = s.energy;
        let ready: Vec<(usize, f32)> = group
            .into_iter()
            .filter(|&(k, _)| s.beam_cooldown[k] <= 0.0)
            .filter(|&(k, _)| {
                let cost = rules.beam(class.beams[k]).energy_cost;
                // `charge > EnergyCost` in the original; each shot then pays its own.
                let pays = energy > cost;
                if pays {
                    energy -= cost;
                }
                pays
            })
            .collect();
        if ready.is_empty() {
            return;
        }
        ready
    } else {
        group
    };
    if !free && !group.iter().all(|&(k, _)| s.beam_cooldown[k] <= 0.0) {
        return;
    }
    // A free-firing turret (the original's station turrets) pays no energy.
    let cost: f32 = if free { 0.0 } else { group.iter().map(|&(k, _)| rules.beam(class.beams[k]).energy_cost).sum() };
    if s.energy < cost {
        // Not enough energy: report it, and hold the mounts for half a second so the
        // warning is not repeated every tick while the trigger is held.
        for &(k, _) in &group {
            s.beam_cooldown[k] = 0.5;
        }
        w.events.push(SimEvent::NoEnergy { ship: id });
        return;
    }
    s.energy -= cost;
    numb_hands(s, &rules, group.iter().map(|&(k, _)| class.beams[k]));
    // The original keeps the type selected; one gun at a time, its guns take turns half a
    // firing period apart (0x4ff6fd, verified).
    let turn = (original && s.link_mode == LinkMode::Unlinked && !free)
        .then(|| next_of_type(&class.beams, selected))
        .flatten()
        .map(|k| (k, mount_rate(&rules, class, s, k)))
        .filter(|&(_, rate)| rate > 0.0);
    if !original {
        s.next_mount = (group.last().map(|g| g.0).unwrap_or(0) + 1) % n;
    }
    drop_cloak(s, id, &mut w.events);
    let (pos, rot, vel, faction) = (s.position, s.rotation, s.velocity, s.faction);
    // The ship's turn rate in world axes. `angular_velocity` is kept in the ship's own
    // (body) axes, so rotating it by the ship's orientation gives the world vector ω.
    let spin = rot * s.angular_velocity;
    let carry = match rules.flight.bolt_frame {
        crate::content::rules::BoltFrame::World => 0.0,
        crate::content::rules::BoltFrame::Ship => rules.flight.bolt_carry,
    };
    // Fixed guns fire along the nose; turrets along the requested aim, if it is within
    // their arc of the nose.
    let fwd = rot * Vec3::NEG_Z;
    let dir = match s.controls.aim {
        Some(a) if class.turret_arc > 0.0 && a.normalize_or(fwd).dot(fwd) >= class.turret_arc.to_radians().cos() => {
            a.normalize_or(fwd)
        }
        _ => fwd,
    };
    for &(k, rate) in &group {
        let beam = rules.beam(class.beams[k]);
        match turn {
            // The next gun waits; this one is ready again when its turn comes.
            Some((next, next_rate)) => {
                s.beam_cooldown[next] = 0.5 / (beam.rate_of_fire * next_rate);
                s.next_mount = next;
            }
            None => s.beam_cooldown[k] = 1.0 / (beam.rate_of_fire * rate),
        }
        // Hidden guns: the bolt simply appears at the skin, on the side of the target.
        let offset = if class.hidden_guns { dir * radius * 0.7 } else { rot * mount_offset(k, n, radius) };
        // A point on a turning body moves at ω × r, where r is its offset from the
        // centre: a gun on the right wing of a ship yawing left is swinging forwards.
        // The bolt keeps that speed when it leaves the gun (physics: it starts with
        // exactly the muzzle's velocity, plus its own muzzle speed along the barrel).
        // (`flight.bolt_inherit: false`: the original's bolts take the muzzle speed alone.)
        let carried = if rules.flight.bolt_inherit { vel + spin.cross(offset) } else { Vec3::ZERO };
        let velocity = carried + dir * beam.speed;
        w.bolts.push(Bolt {
            owner: id,
            faction,
            position: pos + offset,
            velocity,
            life: beam.range / beam.speed,
            age: 0.0,
            muzzle_speed: beam.speed,
            damage: beam.damage,
            shield_factor: beam.shield_factor,
            mode: beam.damage_mode,
            repair_slowdown: beam.repair_slowdown,
            knock: beam.knock,
            psi: beam.psi,
            beam: class.beams[k],
            carry,
            // `conjugate` undoes a rotation (for a unit quaternion it is the inverse):
            // world vectors become the ship's body axes.
            local_offset: rot.conjugate() * offset,
            local_velocity: rot.conjugate() * (dir * beam.speed),
        });
    }
    if let Some(s) = w.get_mut(id) {
        s.gunnery[0] += group.len() as u32;
    }
    w.events.push(SimEvent::BeamFired { ship: id, position: pos });
    // Its wingmen take their cue from what it fires.
    let disabling = group.iter().all(|&(k, _)| rules.beam(class.beams[k]).damage_mode == DamageMode::Systems);
    super::wing::note_shot(w, id, disabling);
}

/// How often beam mount `k` of `ship` fires: 1, 0.5 or 0 by its hit points
/// (`damage.mounts`); always 1 for a beam without `hit_points`.
pub fn mount_rate(
    rules: &crate::content::rules::Ruleset,
    class: &crate::content::rules::ShipClass,
    ship: &super::Ship,
    k: usize,
) -> f32 {
    let max = rules.damage.part_points(rules.beam(class.beams[k]).hit_points, class.hull);
    match ship.beam_hp.get(k) {
        Some(hp) if max > 0.0 => rules.damage.mounts.rate(hp / max),
        _ => 1.0,
    }
}

/// How often missile rack `k` of `ship` fires, like [`mount_rate`] (the original's
/// launcher fires above a quarter of its `HitPoints` and twice as slowly at half or less).
pub fn rack_rate(rules: &crate::content::rules::Ruleset, ship: &super::Ship, k: usize) -> f32 {
    let Some((m, _)) = ship.missiles.get(k) else { return 0.0 };
    let max = rules.damage.part_points(rules.missile(*m).launcher_hit_points, rules.ship(ship.class).hull);
    match ship.rack_hp.get(k) {
        Some(hp) if max > 0.0 => rules.damage.mounts.rate(hp / max),
        _ => 1.0,
    }
}

fn handle_missile_controls(w: &mut World, i: usize, id: ShipId, dt: f32) {
    let rules = w.rules.clone();
    let simple = w.simple_flight();
    let s = &mut w.ships[i];
    s.missile_cooldown -= dt;
    if s.controls.cycle_missile && !s.missiles.is_empty() {
        s.selected_rack = (s.selected_rack + 1) % s.missiles.len();
        s.lock = Default::default();
    }
    if let Some(r) = s.controls.select_rack.filter(|r| *r < s.missiles.len() && *r != s.selected_rack) {
        s.selected_rack = r;
        s.lock = Default::default();
    }
    // Skip empty (or wrecked) racks automatically.
    let usable = |s: &super::Ship, r: usize| s.missiles[r].1 > 0 && rack_rate(&rules, s, r) > 0.0;
    if s.selected_rack < s.missiles.len() && !usable(s, s.selected_rack) {
        // A Nova bomb is only ever selected on purpose, unless it is all there is.
        let plain = |r: &usize| usable(s, *r) && rules.missile(s.missiles[*r].0).fuse <= 0.0;
        if let Some(r) = (0..s.missiles.len()).find(plain).or((0..s.missiles.len()).find(|&r| usable(s, r))) {
            s.selected_rack = r;
        }
    }
    if !s.controls.fire_missile || s.missile_cooldown > 0.0 {
        return;
    }
    let rack_index = s.selected_rack;
    // A cloak with `no_missiles` (the original: a cloaked ship's lock time is 0) keeps them
    // in their racks.
    let cloak_blocks = s.system(SystemKind::Cloak).is_some_and(|(_, c)| c.on && rules.system(c.id).no_missiles);
    if cloak_blocks {
        s.missile_cooldown = 0.5;
        w.events.push(SimEvent::Message { ship: id, text: "NO MISSILES WHILE CLOAKED".into() });
        return;
    }
    if rack_index < s.missiles.len() && s.missiles[rack_index].1 > 0 && rack_rate(&rules, s, rack_index) <= 0.0 {
        // Held for half a second so the message is not repeated every tick.
        s.missile_cooldown = 0.5;
        w.events.push(SimEvent::Message { ship: id, text: "LAUNCHER INOPERATIVE".into() });
        return;
    }
    let rate = rack_rate(&rules, s, rack_index);
    let Some(rack) = s.missiles.get_mut(rack_index).filter(|(_, n)| *n > 0) else {
        w.events.push(SimEvent::Message { ship: id, text: "NO MISSILES".into() });
        return;
    };
    rack.1 -= 1;
    let class = rack.0;
    // The launcher's own rate (`launcher_rate`, shots per second), or the engine's fixed
    // refire; a launcher at half health or less reloads twice as slowly.
    let refire = match rules.missile(class).launcher_rate {
        r if r > 0.0 => 1.0 / r,
        _ => rules.flight.missiles.refire,
    };
    s.missile_cooldown = refire / rate.max(0.5);
    // Homing on a sensor lock, or on an AI pilot's own lock (`lock_cone`).
    let target = if s.lock.locked || s.controls.guide_missile { s.target } else { None };
    let mc = rules.missile(class);
    let duration = mc.duration;
    let radius = w.shapes[s.class.0 as usize].radius;
    let forward = s.forward();
    // What the missile keeps of its launcher's motion depends on the battle's physics
    // (`World::simple_flight`). Simple: the original's rule, only the launcher's speed along
    // its nose (at least 1 m/s). Realistic: all of its velocity, drift included, as anything
    // let go of a moving ship does. The missile's motor then takes over.
    let ship = if simple { forward * s.velocity.dot(forward).max(1.0) } else { s.velocity };
    // The engine's own missiles are also thrown out at half their speed.
    let velocity = if mc.original_flight { ship } else { ship + forward * mc.speed * 0.5 };
    let mut m = Missile::new(
        class,
        id,
        s.faction,
        target,
        s.position + s.rotation * Vec3::new(0.0, -0.3 * radius, -0.3 * radius),
        velocity,
        duration,
    );
    if mc.original_flight {
        // It points where its launcher does, wherever it is drifting.
        m.nose = forward;
        if mc.guidance == crate::content::rules::Guidance::CloakedWait {
            // The original's PassiveCloaking torpedo is pushed out below the launcher.
            m.nose = -s.up();
            m.velocity = if simple { m.nose } else { s.velocity + m.nose };
        } else if mc.drag <= 0.0 {
            // No drag to wear the drift off (the Permeator): its motor has to.
            m.drift = velocity - forward * velocity.dot(forward);
        }
    }
    let pos = s.position;
    s.lock = Default::default();
    drop_cloak(s, id, &mut w.events);
    super::guidance::launch(w, m);
    if let Some(s) = w.get_mut(id) {
        s.gunnery[2] += 1;
    }
    w.events.push(SimEvent::MissileLaunched { ship: id, position: pos });
    super::wing::note_shot(w, id, false);
}

/// Firing gives a cloaked ship away: the cloak switches off.
fn drop_cloak(s: &mut super::Ship, id: ShipId, events: &mut Vec<SimEvent>) {
    if let Some((k, _)) = s.system(SystemKind::Cloak).filter(|(_, c)| c.on) {
        s.systems[k].on = false;
        events.push(SimEvent::Message { ship: id, text: "CLOAK DROPPED".into() });
        events.push(SimEvent::Switched { ship: id, kind: SystemKind::Cloak, on: false });
    }
}

/// First ship (other than `owner`) hit by the segment `a → b`: `(slot, fraction)`.
///
/// A small craft is hit in a sphere round it, `flight.physics.hit_margin` larger than its
/// model: a fighter is a speck at the distance shots are fired from, and the margin is how a
/// campaign makes that forgiving, for the player and against the player alike. Large objects
/// are hit where their hull is.
pub fn first_hit(w: &World, a: Vec3, b: Vec3, owner: ShipId) -> Option<(usize, f32)> {
    (0..w.ships.len())
        .filter(|&j| w.ships[j].alive && w.id_of(j) != owner)
        .filter_map(|j| {
            let s = &w.ships[j];
            let shape = &w.shapes[s.class.0 as usize];
            match shape.mesh {
                None if s.mount.is_none() => {
                    segment_sphere(a, b, s.position, shape.radius + w.rules.flight.physics.hit_margin)
                }
                _ => segment_shape(a, b, shape, s.position, s.rotation),
            }
            .map(|t| (j, t))
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))
}

fn move_bolts(w: &mut World, dt: f32) {
    // Phase 1: move bolts and find hits (only reads ships).
    let rules_hit_missiles = w.rules.flight.beams_hit_missiles;
    // Bolts that met a missile: (missile index, damage).
    let mut missile_hits: Vec<(usize, f32)> = Vec::new();
    // (ship index, where, damage, the bolt)
    let mut hits: Vec<(usize, Vec3, f32, Bolt)> = Vec::new();
    let mut keep = Vec::with_capacity(w.bolts.len());
    for mut b in std::mem::take(&mut w.bolts) {
        // A bolt still carried in its owner's frame (`bolt_frame: ship`) is placed from
        // the owner each tick, so it turns with the nose; when the carry ends (or the
        // owner is gone) it keeps its last world velocity and flies straight.
        let carrier = if b.carry > 0.0 { w.get(b.owner).map(|o| (o.position, o.rotation)) } else { None };
        if let Some((op, orot)) = carrier {
            b.local_offset += b.local_velocity * dt;
            let target = op + orot * b.local_offset;
            b.carry -= dt;
            // Aim the move at the carried position, so the hit test below sweeps the
            // path the bolt actually takes this tick.
            b.velocity = (target - b.position) / dt;
        } else {
            b.carry = 0.0;
        }
        let next = b.position + b.velocity * dt;
        // `flight.beams_hit_missiles` (the original): a hostile missile on the bolt's path
        // before any ship takes the bolt (the chance is rolled in phase 2).
        let ship_hit = first_hit(w, b.position, next, b.owner);
        if let Some((_, radius)) = rules_hit_missiles {
            let before = ship_hit.map_or(1.0, |(_, t)| t);
            let seg = next - b.position;
            let len2 = seg.length_squared().max(1e-9);
            let missile = w
                .missiles
                .iter()
                .enumerate()
                .filter(|(_, m)| !m.decoy && m.faction != b.faction)
                .filter_map(|(k, m)| {
                    // The closest point of the segment to the missile, as a fraction.
                    let t = ((m.position - b.position).dot(seg) / len2).clamp(0.0, 1.0);
                    (m.position.distance(b.position + seg * t) <= radius && t < before).then_some((k, t))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((k, _)) = missile {
                let dmg = if w.harmless.contains(&b.owner) { 0.0 } else { b.damage };
                let m = &w.missiles[k];
                w.events.push(SimEvent::BoltStruck { beam: b.beam, position: m.position, velocity: m.velocity });
                missile_hits.push((k, dmg));
                continue;
            }
        }
        match ship_hit {
            // A harmless owner's bolt still hits (for the effect) but does no damage.
            Some((j, t)) => {
                let dmg = if w.harmless.contains(&b.owner) { 0.0 } else { b.damage };
                hits.push((j, b.position.lerp(next, t), dmg, b))
            }
            None if b.life > dt => keep.push(Bolt { position: next, life: b.life - dt, age: b.age + dt, ..b }),
            None => {}
        }
    }
    w.bolts = keep;
    // A bolt through a missile applies its damage with the rule's chance, unrolled; a
    // missile with fewer hit points than that is destroyed and goes off (flight README
    // §4.4, verified; the guidance step sets it off).
    if let Some((chance, _)) = rules_hit_missiles {
        for (k, dmg) in missile_hits {
            if w.random() < chance {
                let m = &mut w.missiles[k];
                m.hp = if dmg > m.hp { 0.0 } else { m.hp - dmg };
            }
        }
    }
    // Phase 2: apply damage (mutates ships).
    // Each hit rolls its damage (`damage.spread`) and takes the difficulty factors.
    for (j, pos, dmg, b) in hits {
        let id = w.id_of(j);
        let velocity = w.ships[j].velocity;
        if let Some(s) = w.get_mut(b.owner) {
            s.gunnery[1] += 1;
        }
        w.events.push(SimEvent::BoltStruck { beam: b.beam, position: pos, velocity });
        if let Some(rule) = b.psi {
            // Nothing touches the hull; the flash is drawn as a shield's.
            w.events.push(SimEvent::Hit { ship: id, position: pos, shield: true });
            if !w.harmless.contains(&b.owner) {
                super::psi::psi_hit(w, b.owner, id, &rule);
            }
            continue;
        }
        let dmg = roll_damage(w, dmg) * beam_factor(w, b.owner, id);
        w.striker = Some(b.owner);
        if b.mode == DamageMode::Systems {
            tachyon_hit(w, id, dmg, pos, b.repair_slowdown);
        } else {
            apply_hit(w, id, dmg, pos, b.mode, b.shield_factor);
        }
        w.striker = None;
        knock(w, id, pos, b.knock);
    }
}

/// Whether a blow moves ship `s` at all: not a station, nor what is mounted on a ship, nor a class
/// that is `steady:` for as long as it works.
fn budges(s: &Ship, rules: &crate::content::rules::Ruleset) -> bool {
    let class = rules.ship(s.class);
    !(class.kind.is_static() || s.mount.is_some() || class.steady && !super::systems::is_disabled(s, rules))
}

/// A hit at `at` shoves ship `id` straight away from there: `strength` m/s for a ship of
/// `flight.physics.knock_mass` (10 t), less for a heavier one (the original's `0x45127b`, flight README §16, verified).
/// The drive then brings the ship back to its course. Stations and what is mounted on a
/// ship stay put.
pub fn knock(w: &mut World, id: ShipId, at: Vec3, strength: f32) {
    let rules = w.rules.clone();
    let Some(s) = w.get_mut(id).filter(|_| strength > 0.0) else { return };
    if !budges(s, &rules) {
        return;
    }
    s.velocity += (s.position - at).normalize_or_zero() * strength * rules.flight.physics.knock_mass / s.mass.max(1.0);
}

/// The fastest a blow may leave a ship spinning, radians a second.
const MAX_SPIN: f32 = 6.0;

/// A warhead's blow at `at` sends craft `id` spinning, as a collision does: `strength` degrees
/// a second for a ship of `flight.physics.knock_mass`, less for a heavier one. `along` is the way
/// the missile flew; zero for a burst beside the craft.
///
/// The push goes the way the missile flew, or straight away from a burst beside the craft. The
/// spin comes from the **lever**, the line from the craft's centre to the burst: `lever × push`
/// is the axis such a push turns it about. A hit on the left wing from ahead swings the nose to
/// the left, one on the tail from the left does too, and one under the nose throws it up.
///
/// Homing missiles aim for the centre, where there is no lever. Such a blow from the side
/// swings the light nose the way it pushes (the rule of [`ship_collisions`]), and one from dead
/// ahead or astern still turns the craft at half strength about whatever lever there is.
pub fn spin_out(w: &mut World, id: ShipId, at: Vec3, along: Vec3, strength: f32) {
    let rules = w.rules.clone();
    let Some(radius) = w.get(id).map(|s| w.shapes[s.class.0 as usize].radius) else { return };
    let Some(s) = w.get_mut(id).filter(|_| strength > 0.0) else { return };
    if !budges(s, &rules) {
        return;
    }
    let from = at - s.position;
    let push = along.normalize_or(-from.normalize_or_zero());
    let lever = (from / radius.max(1.0)).clamp_length_max(1.0);
    let hard = (strength.to_radians() * rules.flight.physics.knock_mass / s.mass.max(1.0)).min(MAX_SPIN);
    let turn = lever.cross(push);
    let turn = turn + s.forward().cross(push) * (1.0 - turn.length()).max(0.0);
    // (With no lever at all the nose goes up: any axis would do, and this one is the same in
    // every replay.)
    let turn = turn.normalize_or(s.rotation * Vec3::X) * turn.length().clamp(0.5, 1.0);
    let spin = turn * hard;
    // World axes into the ship's own (see `Ship::angular_velocity`).
    let spin = s.rotation.conjugate() * spin;
    s.angular_velocity = (s.angular_velocity + spin).clamp_length_max(MAX_SPIN);
    if hard > 0.5 {
        s.tumble = s.tumble.max((hard * 0.8).min(rules.flight.collision.tumble));
    }
}

/// Knocks down the shield of ship `id` on the side of `at` until `share` of a full bank is gone
/// from what it was (`before`: fore and aft), and no more than there is.
fn drain_shield(w: &mut World, id: ShipId, at: Vec3, share: f32, before: (f32, f32)) {
    let rules = w.rules.clone();
    let Some(s) = w.get_mut(id).filter(|_| share > 0.0) else { return };
    let delay = rules.ship(s.class).shield_delay;
    let front = (at - s.position).dot(s.forward()) >= 0.0;
    let floor = s.shield_floor * s.shield_max;
    let left = if front { before.0 } else { before.1 } - s.shield_max * share;
    let left = if floor > 0.0 { left.max(floor) } else { left };
    let bank = if front { &mut s.shield_fore } else { &mut s.shield_aft };
    if *bank > left {
        *bank = left.max(0.0);
        s.shield_hold = delay;
    }
}

/// Rotates unit vector `from` towards unit vector `to` by at most `max_angle` radians.
pub fn rotate_towards(from: Vec3, to: Vec3, max_angle: f32) -> Vec3 {
    let angle = from.dot(to).clamp(-1.0, 1.0).acos();
    if angle <= max_angle || angle < 1e-6 {
        return to;
    }
    let axis = from.cross(to);
    // Exactly opposite: any perpendicular axis works.
    let axis = if axis.length_squared() < 1e-12 { from.any_orthonormal_vector() } else { axis.normalize() };
    glam::Quat::from_axis_angle(axis, max_angle) * from
}

/// Applies `amount` damage to `id`, hit at world position `at`. Shields (fore or aft)
/// absorb first, then armour, then hull; damage reaching the hull may also strike one of
/// the ship's systems ([`super::systems::damage_system`]). Emits `Hit` and possibly
/// `Destroyed`.
pub fn apply_damage(w: &mut World, id: ShipId, amount: f32, at: Vec3) {
    apply_damage_mode(w, id, amount, at, DamageMode::Normal);
}

/// [`apply_damage`] with a choice of how the damage lands (see [`DamageMode`]).
pub fn apply_damage_mode(w: &mut World, id: ShipId, amount: f32, at: Vec3, mode: DamageMode) {
    apply_hit(w, id, amount, at, mode, 1.0);
}

/// A weapon's damage for one hit: between `damage.spread` and all of `base`, rolled on
/// the world's seeded generator (so a battle replays identically).
pub fn roll_damage(w: &mut World, base: f32) -> f32 {
    let spread = w.rules.damage.spread;
    if spread >= 1.0 {
        return base;
    }
    base * (spread + (1.0 - spread) * w.random())
}

/// The difficulty factor on a beam hit from `owner` on `target`: the player's own hits
/// (`damage.difficulty.player_hits`) and hits on the player (`hits_on_player`). The
/// player's craft is the one flown from outside the sim ([`super::Pilot::External`]).
pub fn beam_factor(w: &World, owner: ShipId, target: ShipId) -> f32 {
    let Some(f) = &w.rules.damage.difficulty else { return 1.0 };
    // A station hub (`damage_model: station`) takes no difficulty factor (RQ-C-04),
    // including hits on a module that its pool takes for it.
    let taker = super::stations::hit_target(w, target);
    if w.get(taker).is_some_and(|s| w.rules.ship(s.class).damage_model == DamageModel::Station) {
        return 1.0;
    }
    use crate::content::equipment::DifficultyFactors;
    let level = w.rules.difficulty;
    let player = |id: ShipId| w.get(id).is_some_and(|s| s.is_player());
    let mut k = 1.0;
    if player(owner) {
        k *= DifficultyFactors::at(&f.player_hits, level);
    }
    if player(target) {
        k *= DifficultyFactors::at(&f.hits_on_player, level);
    }
    k
}

/// Notes that whoever is shooting has hit craft `id`, if the two sides have no quarrel
/// ([`World::trespasses`]).
fn trespass(w: &mut World, id: ShipId, amount: f32) {
    let Some(by) = w.striker.filter(|by| *by != id) else { return };
    let (Some(a), Some(b)) = (w.ships.get(by.index as usize), w.ships.get(id.index as usize)) else { return };
    if a.faction == b.faction || w.rules.hostile(a.faction, b.faction) {
        return;
    }
    match w.trespasses.iter_mut().find(|(s, v, _)| (*s, *v) == (by, id)) {
        Some((_, _, sum)) => *sum += amount,
        None => w.trespasses.push((by, id, amount)),
    }
}

/// The layered damage model. `shield_factor` is how many shield points each point of
/// damage costs (the original's Phase Cannon: 1.5): a shield bank that holds
/// `amount × shield_factor` stops the hit, and one that does not stops
/// `bank / shield_factor` of it before it falls.
pub fn apply_hit(w: &mut World, id: ShipId, amount: f32, at: Vec3, mode: DamageMode, shield_factor: f32) {
    // A module covered by its hub's shield pool passes the hit to the hub (RQ-C-03).
    let id = super::stations::hit_target(w, id);
    if mode != DamageMode::Systems {
        trespass(w, id, amount);
    }
    match mode {
        DamageMode::Normal => hit_chain(w, id, amount, at, None, true, true, shield_factor),
        DamageMode::BypassShields => hit_chain(w, id, amount, at, None, false, false, shield_factor),
        // Half on each facing's whole chain, whatever side was struck; no shield factor.
        DamageMode::Enveloping => {
            hit_chain(w, id, amount * 0.5, at, Some(true), true, false, 1.0);
            hit_chain(w, id, amount * 0.5, at, Some(false), true, false, 1.0);
        }
        // Half the normal chain on the struck side, half past the shield.
        DamageMode::Permeator => {
            hit_chain(w, id, amount * 0.5, at, None, true, false, 1.0);
            hit_chain(w, id, amount * 0.5, at, None, false, false, 1.0);
        }
        DamageMode::Systems => tachyon_hit(w, id, amount, at, 1.0),
    }
}

/// True while `s` is cloaked under a cloak whose `shields_off` makes hits skip its shields.
fn cloak_drops_shields(s: &super::Ship, rules: &crate::content::rules::Ruleset) -> bool {
    s.system(SystemKind::Cloak).is_some_and(|(_, c)| c.on && rules.system(c.id).shields_off)
}

/// A Tachyon Pulser hit (`effect: systems`; the original's `0x451b1e`, flight README §4.4,
/// verified): the struck shield bank absorbs it 1:1; what is left skips armour and hull
/// and strikes the ship's systems through `damage.tachyon_table` (or one random system),
/// and the ship repairs `slowdown` times more slowly until nothing is left to repair. It
/// affects ships only: a static object (a station) shrugs it off.
pub fn tachyon_hit(w: &mut World, id: ShipId, amount: f32, at: Vec3, slowdown: f32) {
    let id = super::stations::hit_target(w, id);
    trespass(w, id, amount);
    let rules = w.rules.clone();
    let Some(s) = w.get_mut(id) else { return };
    let class = rules.ship(s.class);
    if class.kind.is_static() {
        w.events.push(SimEvent::Hit { ship: id, position: at, shield: true });
        return;
    }
    let from_front = (at - s.position).dot(s.forward()) >= 0.0;
    let skip = cloak_drops_shields(s, &rules);
    let floor = s.shield_floor * s.shield_max;
    let bank = if from_front { &mut s.shield_fore } else { &mut s.shield_aft };
    let stopped = match (skip, floor > 0.0) {
        (true, _) => 0.0,
        // It holds out, and lets nothing through (`holds_out:`).
        (_, true) => amount,
        _ => amount.min(*bank),
    };
    *bank -= stopped.min((*bank - floor).max(0.0));
    let rest = amount - stopped;
    s.since_hit = 0.0;
    s.repair_slow = s.repair_slow.max(slowdown);
    w.events.push(SimEvent::Hit { ship: id, position: at, shield: rest <= 0.0 });
    if rest > 0.0 {
        if let Some(s) = w.get_mut(id) {
            s.ray_struck = true;
            // Stopped by a ray now, whatever stopped it before.
            s.broken_down = false;
        }
        match &rules.damage.tachyon_table {
            Some(t) => super::systems::damage_by_table(w, id, rest, t),
            None => super::systems::damage_system(w, id, rest),
        }
    }
}

/// One run of the damage chain (see [`apply_hit`]): the shield bank on the side `at` is
/// on — or the side `front` names (fore when `Some(true)`) — or the station's pool, when
/// `shields`; then armour, systems and hull. `direct`
/// marks the original's common path (beams and ordinary missiles): only such hits are
/// stopped whole by accumulator shields and strike `hits: direct` hard points.
#[allow(clippy::too_many_arguments)]
fn hit_chain(
    w: &mut World,
    id: ShipId,
    amount: f32,
    at: Vec3,
    front: Option<bool>,
    shields: bool,
    direct: bool,
    shield_factor: f32,
) {
    let radius = match w.get(id) {
        Some(s) => w.shapes[s.class.0 as usize].radius,
        None => return,
    };
    let rules = w.rules.clone();
    let hull_max = match w.get(id) {
        Some(s) => rules.ship(s.class).hull,
        None => return,
    };
    let m = shield_factor.max(0.01);
    let Some(s) = w.get_mut(id) else { return };
    let from_front = front.unwrap_or_else(|| (at - s.position).dot(s.forward()) >= 0.0);
    // A cloak with `shields_off`: hits skip a cloaked ship's shields (the original).
    let shields = shields && !cloak_drops_shields(s, &rules);
    // A ship that has to hold out (`holds_out:`): its banks give way down to here and then
    // stop everything.
    let floor = s.shield_floor * s.shield_max;
    // Stops what it can of `amount` with one shield bank; returns the damage it stopped.
    let stop = |shield: &mut f32, amount: f32| -> f32 {
        if floor > 0.0 {
            *shield = (*shield - amount * m).max(floor.min(*shield));
            amount
        } else if *shield >= amount * m {
            *shield -= amount * m;
            amount
        } else {
            let stopped = *shield / m;
            *shield = 0.0;
            stopped
        }
    };
    s.shield_hold = rules.ship(s.class).shield_delay;
    let mut absorbed = 0.0;
    let mut downed: Vec<&str> = Vec::new();
    let class = rules.ship(s.class);
    match shields {
        false => {}
        // A station's one pool takes the whole hit, from any side.
        true if class.shield_pool.is_some() => {
            let was_up = super::stations::pool_points(s) > 0.0;
            let spare = (super::stations::pool_points(s) - floor).max(0.0) / m;
            absorbed = match floor > 0.0 {
                true => {
                    super::stations::absorb(s, amount.min(spare), m);
                    amount
                }
                false => super::stations::absorb(s, amount, m),
            };
            if was_up && s.shield_fore <= 0.0 {
                downed.push("STATION SHIELDS DOWN");
            }
        }
        // Accumulator shields: an ordinary hit on a raised bank does no damage and adds a
        // quarter of itself to the bank (flight README §4, verified; held to the bank's
        // maximum, derived).
        true if direct
            && class.accumulator_shields
            && (if from_front { s.shield_fore } else { s.shield_aft }) > 0.0 =>
        {
            let max = s.shield_max;
            let shield = if from_front { &mut s.shield_fore } else { &mut s.shield_aft };
            *shield = (*shield + amount * 0.25).min(max.max(*shield));
            absorbed = amount;
        }
        true => {
            let shield = if from_front { &mut s.shield_fore } else { &mut s.shield_aft };
            let was_up = *shield > 0.0;
            absorbed = stop(shield, amount);
            if was_up && *shield <= 0.0 {
                downed.push(if from_front { "FORE SHIELD DOWN" } else { "AFT SHIELD DOWN" });
            }
        }
    }
    for text in downed {
        w.events.push(SimEvent::Message { ship: id, text: text.into() });
    }
    let Some(s) = w.get_mut(id) else { return };
    let mut rest = amount - absorbed;
    // A station hub (`damage_model: station`) takes what gets through straight on its
    // hull: no armour and no system hits (the original's `0x4205d9`; RQ-C-04).
    let station = rules.ship(s.class).damage_model == DamageModel::Station;
    // Armour: the one pool, or the bank on the side that was hit.
    let armor = match rules.damage.armor {
        ArmorMode::PerSide if !from_front => &mut s.armor_aft,
        _ => &mut s.armor,
    };
    let to_armor = if station { 0.0 } else { rest.min(*armor) };
    *armor -= to_armor;
    rest -= to_armor;
    // Nothing takes the hull below what has to hold out, and nothing behind it is hurt then.
    // (A blow that is to destroy it goes through `blow_up`, which asks nobody.)
    if s.hull_floor > 0.0 {
        rest = rest.min((s.hull - s.hull_floor * hull_max).max(0.0));
    }
    // Systems: while the hull is below `system_below`, `system_share` of what reaches it
    // strikes a system, instead of the hull (`system_divert`) or as well.
    let d = &rules.damage;
    let struck = !station && rest > 0.0 && (d.system_below >= 1.0 || s.hull < d.system_below * hull_max);
    let to_system = if struck { rest * d.system_share } else { 0.0 };
    if to_system > 0.0 {
        s.ray_struck = false;
    }
    if d.system_divert {
        rest -= to_system.min(rest);
    }
    // What gets past the shields and lands inside a standing hard point is taken by it,
    // whole: its hit points may go below 0 and nothing reaches the hull (flight README
    // §8.4, verified). A `direct` point (the connection point) takes only direct hits.
    let mut fallen: Option<usize> = None;
    if rest > 0.0 && !class.hard_points.is_empty() {
        let (pos, rot) = (s.position, s.rotation);
        let inside = |k: usize| {
            let h = &class.hard_points[k];
            s.hard_hp[k] > 0.0 && (direct || !h.direct_only) && at.distance(pos + rot * Vec3::from(h.at)) <= h.radius
        };
        if let Some(k) = (0..class.hard_points.len()).find(|&k| inside(k)) {
            s.hard_hp[k] -= rest;
            rest = 0.0;
            if s.hard_hp[k] <= 0.0 {
                fallen = Some(k);
            }
        }
    }
    let to_hull = rest;
    s.hull -= rest;
    s.since_hit = 0.0;
    let all_points_down = !s.hard_hp.is_empty() && s.hard_hp.iter().all(|h| *h <= 0.0);
    let s_rot = s.rotation;
    let destroyed = match class.destroyed_when {
        DestroyedWhen::Hull => s.hull <= 0.0,
        DestroyedWhen::HardPoints => all_points_down,
        DestroyedWhen::Either => s.hull <= 0.0 || all_points_down,
    };
    let pos = s.position;
    if destroyed {
        s.alive = false;
    }
    let had_pilot = s.pilot_health.is_some();
    if let Some(k) = fallen {
        let h = &class.hard_points[k];
        w.events.push(SimEvent::HardPointDestroyed {
            ship: id,
            name: h.name.clone(),
            text: h.message.clone(),
            position: pos + s_rot * Vec3::from(h.at),
            explosion: h.explosion,
        });
    }
    // The pilot of a destroyed ship gets out hurt (`pilot_injury.destroyed`). The slot keeps
    // the health, where the campaign reads it after the battle.
    if let Some(inj) = rules.damage.pilot_injury.as_ref().filter(|i| destroyed && had_pilot && i.destroyed[1] > 0.0) {
        let n = crate::content::behaviour::whole_in(inj.destroyed, w.random());
        let slot = &mut w.ships[id.index as usize];
        slot.pilot_health = slot.pilot_health.map(|h| if h > 0.0 { h - n } else { h });
    }
    // The pilot (`damage.pilot_injury`): a hit that reaches the hull hurts with a chance of
    // min(damage, 100) %; a split chain (Permeator, Enveloping) always does.
    if !destroyed && to_hull > 0.0 {
        if let Some(inj) = &rules.damage.pilot_injury {
            if !direct || w.random() * 100.0 < to_hull {
                let n = crate::content::behaviour::whole_in(inj.amount, w.random());
                hurt_pilot(w, id, n);
            }
        }
    }
    let shield_only = rest <= 0.0 && to_armor <= 0.0 && to_system <= 0.0 && fallen.is_none();
    w.events.push(SimEvent::Hit { ship: id, position: at, shield: shield_only });
    if destroyed {
        w.events.push(SimEvent::Destroyed { ship: id, position: pos, radius });
        w.credits.extend(w.striker.map(|by| (by, id)));
        forget_ship(w, id);
    } else if to_system > 0.0 {
        super::systems::damage_system(w, id, to_system);
    }
}

/// Destroys ship `id` at once, whatever it has left: it was never to be taken
/// (`self_destruct`). Whoever hit it last did it.
pub fn blow_up(w: &mut World, id: ShipId) {
    let Some(s) = w.get_mut(id) else { return };
    s.alive = false;
    s.hull = 0.0;
    let (position, class) = (s.position, s.class);
    let radius = w.shapes[class.0 as usize].radius;
    w.events.push(SimEvent::Destroyed { ship: id, position, radius });
    w.credits.extend(w.striker.map(|by| (by, id)));
    forget_ship(w, id);
}

/// Clears every reference to a ship that has left the battle (destroyed or jumped):
/// targets, locks and tractor beams.
pub fn forget_ship(w: &mut World, id: ShipId) {
    for other in &mut w.ships {
        if other.target == Some(id) {
            other.target = None;
            other.lock = Default::default();
        }
        if other.towing == Some(id) {
            other.towing = None;
            if let Some((k, _)) = other.system(SystemKind::Tractor) {
                other.systems[k].on = false;
            }
        }
    }
}

/// Collisions between ships, as an *impulse*: the instant push two bodies exchange when
/// they hit, which changes their velocities (not their positions) in one step.
///
/// For two bodies with inverse masses `1/ma`, `1/mb` meeting along the unit normal `n`
/// at approach speed `vn = (va − vb)·n < 0`, the impulse that leaves them separating at
/// `e × |vn|` (`e` = restitution) is `j = −(1 + e)·vn / (1/ma + 1/mb)`; each body's
/// velocity changes by `±j·n / m`. A ship's mass is taken as its radius cubed (volume),
/// and a station is immovable (inverse mass 0).
///
/// Impacts also *spin* ships, which is what makes a collision feel violent:
/// - **glancing:** the sideways (tangential) speed at the contact drags the hull round,
///   like friction: angular change = (r × f) / I, with `r` the lever from the ship's
///   centre to the contact point and `I` a sphere's moment of inertia, 0.4·m·r²;
/// - **angle of impact:** a blow from the side turns the nose about `forward × n`, more
///   for a lighter ship and a harder hit (`flight.collision.spin`).
///
/// A hard spin starts a *tumble* (`Ship::tumble`): the pilot's turn authority is cut for
/// a moment, so the craft spins out of control, then recovers. Damage and the impact
/// sound happen once per contact: pairs already touching last tick (`World::contacts`)
/// are only kept apart. A craft whose centre is already *inside* a large hull is eased out
/// ([`ESCAPE_SPEED`]) instead: bouncing it off the walls would hold it there for ever.
pub fn ship_collisions(w: &mut World) {
    let rules = w.rules.clone();
    let cr = rules.flight.collision;
    let n = w.ships.len();
    // Per ship struck: the damage, the share of a full shield it costs, and where.
    // (The last: what the crash itself does to a hull.)
    let mut damage: Vec<(usize, f32, f32, Vec3, f32)> = Vec::new();
    let mut touching: Vec<(u32, u32)> = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            if !w.ships[i].alive || !w.ships[j].alive {
                continue;
            }
            let (si, sj) =
                (rules.ship(w.ships[i].class).kind.is_static(), rules.ship(w.ships[j].class).kind.is_static());
            if si && sj {
                continue;
            }
            // A module and its hub, or two modules on the same hub, are one craft: their
            // overlapping hulls do not collide (a supply ship's cargo pods).
            let (mi, mj) = (w.ships[i].mount.map(|m| m.0), w.ships[j].mount.map(|m| m.0));
            let (idi, idj) = (w.id_of(i), w.id_of(j));
            if mi == Some(idj) || mj == Some(idi) || (mi.is_some() && mi == mj) {
                continue;
            }
            // Nor do two that are docked, or are just parting.
            if super::docking::joined(w, i, j) {
                continue;
            }
            // Order the pair so `m` is mobile; `o` may be mobile or static. Of two mobile ones
            // `o` is the one with a hull of its own shape.
            let mesh = |k: usize| w.shapes[w.ships[k].class.0 as usize].mesh.is_some();
            let (m, o) = if si || (!sj && mesh(i) && !mesh(j)) { (j, i) } else { (i, j) };
            let shape_o = &w.shapes[w.ships[o].class.0 as usize];
            let rm = w.shapes[w.ships[m].class.0 as usize].radius * BODY_RADIUS_FRACTION;
            let ro = shape_o.radius * BODY_RADIUS_FRACTION;
            let (pm, po) = (w.ships[m].position, w.ships[o].position);
            // Two big ships meet as two balls; a hull against a hull would need more than a line.
            let on_mesh = shape_o.mesh.is_some() && (si || sj || !mesh(m));
            let v_rel = w.ships[m].velocity - w.ships[o].velocity;
            let contact = if on_mesh {
                // Sweep the mobile ship's centre over its last tick of motion, as seen from `o`.
                let prev = pm - v_rel * super::TICK;
                let ahead = pm + (pm - prev).normalize_or_zero() * rm;
                segment_shape(prev, ahead, shape_o, po, w.ships[o].rotation).is_some()
            } else {
                pm.distance(po) < rm + ro
            };
            if !contact {
                continue;
            }
            touching.push((i as u32, j as u32));
            // (Where it was two ticks ago counts too: it may be passing the wall on its way
            // out. One tick ago it may have been exactly on the wall, neither in nor out.)
            let inside = |p: Vec3| inside_shape(p, shape_o, po, w.ships[o].rotation);
            if on_mesh && (inside(pm) || inside(pm - v_rel * super::TICK * 2.0)) {
                // Outward from the big ship's centre, and moving with it. Speed inward is
                // lost; speed outward is kept, so the pilot can fly out faster. No damage.
                let out = (pm - po).normalize_or(Vec3::Y);
                w.ships[m].position += out * ESCAPE_SPEED * super::TICK;
                w.ships[m].velocity -= out * v_rel.dot(out).min(0.0);
                continue;
            }
            let first = !w.contacts.contains(&(i as u32, j as u32));
            let o_static = si || sj;
            // Inverse masses: radius cubed stands in for mass; a station never moves.
            let inv = |r: f32| 1.0 / (r * r * r).max(1.0);
            let (im, io) = (inv(rm), if o_static { 0.0 } else { inv(ro) });
            // The contact normal, from `o` towards `m`. Against a mesh the surface normal
            // is unknown, so the reverse of the approach direction stands in for it.
            let normal = if on_mesh {
                (-v_rel).try_normalize().unwrap_or_else(|| (pm - po).normalize_or(Vec3::Y))
            } else {
                (pm - po).normalize_or(Vec3::Y)
            };
            // 1. Separate: out of the overlap, shared by inverse mass.
            // A wreck that has all but stopped on something that stands still lies there.
            if o_static && w.ships[m].adrift && v_rel.length() < super::env::REST_SPEED {
                w.ships[m].position -= v_rel * super::TICK;
                w.ships[m].velocity = w.ships[o].velocity;
                w.ships[m].angular_velocity *= 0.9;
                continue;
            }
            if on_mesh {
                w.ships[m].position -= v_rel * super::TICK * 2.0;
            } else {
                let overlap = (rm + ro - pm.distance(po)).max(0.0);
                let share = |a: f32| if im + io > 0.0 { a / (im + io) } else { 0.0 };
                w.ships[m].position += normal * overlap * share(im);
                w.ships[o].position -= normal * overlap * share(io);
            }
            // 2. Bounce, only while approaching (a pair pressed together exchanges no
            // further impulse, so it cannot keep re-spinning or re-damaging).
            let vn = v_rel.dot(normal);
            if vn >= 0.0 {
                continue;
            }
            let jn = -(1.0 + cr.restitution) * vn / (im + io);
            w.ships[m].velocity += normal * jn * im;
            w.ships[o].velocity -= normal * jn * io;
            // 3. Spin. Friction along the sliding direction, capped by the normal impulse.
            let tangent = v_rel - normal * vn;
            let jt = (0.3 * jn).min(tangent.length() / (im + io));
            let slide = tangent.normalize_or_zero();
            for (k, sign, inv_mass, radius) in [(m, 1.0, im, rm), (o, -1.0, io, ro)] {
                if inv_mass == 0.0 {
                    continue;
                }
                let s = &mut w.ships[k];
                let n_k = normal * sign; // the direction this ship is pushed
                let lever = -n_k * radius; // centre → contact point
                let friction = -slide * jt * sign;
                let inertia = 0.4 * radius * radius / inv_mass; // 0.4·m·r²
                let glancing = lever.cross(friction) / inertia.max(1e-3);
                let dv = jn * inv_mass; // this ship's change of speed
                let angled = s.forward().cross(n_k) * cr.spin * 0.5 * dv / radius.max(1.0);
                let spin = (glancing + angled).clamp_length_max(MAX_SPIN);
                // World-space spin into the ship's body axes (see `Ship::angular_velocity`).
                s.angular_velocity += s.rotation.conjugate() * spin;
                if spin.length() > 0.5 {
                    s.tumble = s.tumble.max((spin.length() * 0.8).min(cr.tumble));
                }
            }
            if first {
                let at = (pm + po) * 0.5;
                let dmg = cr.damage_at(-vn);
                // The whole share between craft of like size (down to an eighth of the mass:
                // half as long); less for a big ship struck by a small one. A station loses none.
                let share = if -vn > cr.damage_above { cr.shields } else { 0.0 };
                let shaken = |own: f32, other: f32| share * (8.0 * own / other).min(1.0);
                let (by_o, by_m) = if o_static { (share, 0.0) } else { (shaken(im, io), shaken(io, im)) };
                // (What is on a tractor beam does not crash into the craft that holds it, nor a
                // grappler into what it has come for, nor anybody into where they dock: their
                // crews know their trade.)
                let fetches = |a: usize, b: ShipId| {
                    let s = &w.ships[a];
                    let berth = s.hold.map(|h| h.by).or(match &s.pilot {
                        super::Pilot::Ai(p) => p.docking,
                        _ => None,
                    });
                    // (A berth in one part of a station: its hub is the same place.)
                    let hub = berth.and_then(|at| w.ships[at.index as usize].mount).map(|(hub, _, _)| hub);
                    if !s.adrift && (hub == Some(b) || super::ai::docking(w, s, b.index as usize)) {
                        return true;
                    }
                    s.towing == Some(b) || matches!(&s.pilot, super::Pilot::Ai(p) if p.fetch == Some(b))
                };
                let towed = fetches(m, w.id_of(o)) || fetches(o, w.id_of(m));
                let masses = (rm.powi(3).max(1.0), ro.powi(3).max(1.0));
                let [crash_m, crash_o] = match cr.crash > 0.0 && !towed {
                    true => crash_damage(w, (m, masses.0), (o, masses.1), -vn, at),
                    false => [0.0; 2],
                };
                damage.push((m, dmg, by_o, at, crash_m));
                damage.push((o, dmg, by_m, at, crash_o));
                // (A nudge makes no noise.)
                if cr.crash <= 0.0 || -vn > super::env::REST_SPEED {
                    let id = w.id_of(m);
                    heard(w, id, -vn, at);
                }
            }
        }
    }
    w.contacts = touching;
    for (k, dmg, share, at, crash) in damage {
        let id = w.id_of(k);
        let before = (w.ships[k].shield_fore, w.ships[k].shield_aft);
        if dmg > 0.0 {
            apply_damage(w, id, dmg, at);
        }
        // (The ordinary damage is part of that share, not on top of it.)
        drain_shield(w, id, at, share, before);
        if crash > 0.0 {
            let hull = w.ships[k].hull;
            apply_damage(w, id, crash, at);
            batter(w, id, hull);
        }
        if dmg > 0.0 {
            // A collision may shake the pilot too (`pilot_injury.collision`).
            if let Some(inj) = rules.damage.pilot_injury.as_ref().filter(|i| i.collision[1] > 0.0) {
                let n = crate::content::behaviour::whole_in(inj.collision, w.random());
                hurt_pilot(w, id, n);
            }
        }
    }
}

/// An impact of ship `id` at `speed` m/s, for the ears: unless it is one of a rattle of little
/// ones (a wreck that lies on a roof touches it again and again).
pub(super) fn heard(w: &mut World, id: ShipId, speed: f32, at: Vec3) {
    let (now, all) = (w.time, w.rules.flight.collision.crash <= 0.0);
    let Some(s) = w.get_mut(id) else { return };
    if !all && now - s.bumped.0 < 0.5 && speed < s.bumped.1 * 1.5 {
        return;
    }
    s.bumped = (now, speed);
    w.events.push(SimEvent::Collision { ship: id, position: at });
}

/// What a crash that cost a craft part of its hull does to what is inside (`flight.collision.
/// crash`): every system loses up to twice that share of its points.
pub(super) fn batter(w: &mut World, id: ShipId, hull_before: f32) {
    if w.rules.flight.collision.crash <= 0.0 {
        return;
    }
    let Some(s) = w.get(id) else { return };
    let share = (hull_before - s.hull) / w.rules.ship(s.class).hull.max(1.0);
    if share <= 0.0 {
        return;
    }
    for k in 0..s.systems.len() {
        let most = w.ships[id.index as usize].systems[k].max;
        let amount = 2.0 * share * most * w.random();
        super::systems::strike_system(w, id, k, amount);
    }
}

/// What the energy of an impact does to two craft (`flight.collision.crash`): the points each
/// takes, for the two masses (radius cubed) `mm`, `mo`. A shield that still holds the share every
/// impact costs (`shields`) cushions it, a weaker one in part; on a craft that nobody flies there
/// is nobody to brace it, and its shield only takes what it has.
fn crash_damage(w: &World, (m, mm): (usize, f32), (o, mo): (usize, f32), closing: f32, at: Vec3) -> [f32; 2] {
    let c = &w.rules.flight.collision;
    let bare = |k: usize| {
        let s = &w.ships[k];
        if s.adrift || s.shield_max <= 0.0 || c.shields <= 0.0 {
            return 1.0;
        }
        let bank = if (at - s.position).dot(s.forward()) >= 0.0 { s.shield_fore } else { s.shield_aft };
        1.0 - (bank / (s.shield_max * c.shields)).clamp(0.0, 1.0)
    };
    let (on_m, on_o) = (c.crash_at(closing, mm, mo) * bare(m), c.crash_at(closing, mo, mm) * bare(o));
    // What is much heavier is not shaken, but something has still gone into its wall: as much as
    // the lighter one was able to give before it broke. (Cushioned by its shield, that is nothing.)
    let gives = |light: f32, k: usize| light.min(w.rules.ship(w.ships[k].class).hull);
    let (on_m, on_o) = match mm / mo {
        r if r > 4.0 => (on_m.max(gives(on_o, o) * bare(m)), on_o),
        r if r < 0.25 => (on_m, on_o.max(gives(on_m, m) * bare(o))),
        _ => (on_m, on_o),
    };
    [on_m, on_o]
}

/// Takes `n` from the pilot's health (the original's `0x4516ae`): at 0 the pilot is
/// unconscious and the ship drifts; below 0 dead, and the ship tumbles away as a wreck
/// (its spin random, its speed 10 m/s along an axis); a mission counts the player's craft
/// lost then. A ship with no pilot health, or a pilot already dead, is unaffected.
pub fn hurt_pilot(w: &mut World, id: ShipId, n: f32) {
    let spin = Vec3::new(w.random() - 0.5, w.random() - 0.5, w.random() - 0.5) * 2.0;
    // A static class (a station a modder marked `crewed`) is anchored: its crew can fall,
    // but it never drifts or tumbles (#146).
    let anchored = w.get(id).is_some_and(|s| w.rules.ship(s.class).kind.is_static());
    let Some(s) = w.get_mut(id) else { return };
    let Some(h) = s.pilot_health.filter(|h| *h >= 0.0) else { return };
    let after = h - n;
    s.pilot_health = Some(after);
    if after > 0.0 {
        return;
    }
    s.disabled = true;
    s.controls = Default::default();
    let text = if after < 0.0 {
        if !anchored {
            s.angular_velocity = spin;
            s.tumble = 999.0;
            s.velocity = s.forward() * 10.0;
        }
        "PILOT KILLED"
    } else {
        "PILOT UNCONSCIOUS"
    };
    w.events.push(SimEvent::Message { ship: id, text: text.into() });
}

#[cfg(test)]
mod tests;
