//! # Missile guidance
//!
//! Each missile class names a [`Guidance`] (rules: `guidance:`). Per tick, [`step`]
//! steers every missile, moves it, and detonates it on impact, on a near miss (the
//! proximity fuse) or when its fuel runs out:
//!
//! | Guidance | Behaviour |
//! |---|---|
//! | `homing` | turns towards its locked target at `turn_rate` |
//! | `dumbfire` | never steers |
//! | `sidestep` | its own thrusters: pushes itself sideways towards the target (`side_thrust`), or turns twice as hard inside 600 m and weaves |
//! | `parallax` | homing; at launch releases `decoys` that enemy missiles may chase instead of the launcher |
//! | `cloaked_wait` | dropped behind the launcher; drifts to a stop and waits, hidden, until a hostile comes within `trigger_range`, then strikes |
//! | `cluster` | homing; near the target it splits into submunitions (`cluster: {missile, count, at}`) |
//! | `doppelganger` | launches a decoy copy of the launcher's ship that enemies may chase |
//!
//! Warheads land with a [`DamageMode`]: normally on the shield facing that was hit, or
//! `bypass_shields` (the Permeator), or `enveloping` (spread over both facings).
//!
//! ## Decoys
//!
//! A decoy is a harmless missile flying straight away from its launcher. An enemy
//! missile homing on the launcher, within 2.5 km of one of its decoys, may become *lured*
//! (a chance each second) and from then on chases the nearest decoy instead; when the
//! decoys are gone it returns to its target.

use super::combat::{apply_damage_mode, first_hit, knock, roll_damage, rotate_towards, spin_out};
use super::{ai, Missile, Pilot, ShipId, SimEvent, World};
use crate::content::rules::{DamageMode, Guidance, MissileClass, Ruleset};
use crate::content::tuning::MissileTuning;
use glam::Vec3;

/// Drops the countdown lines of a bomb that was stopped in flight.
pub(super) fn silence(w: &mut World, m: &Missile) {
    if w.rules.missile(m.class).fuse > 0.0 {
        w.timed_lines.retain(|l| l.ship != m.owner || !l.wingmen);
    }
}

/// Puts a launched missile into the world, doing what its guidance needs at launch.
pub fn launch(w: &mut World, mut m: Missile) {
    let class = w.rules.missile(m.class).clone();
    m.hp = class.hit_points;
    // `max_life`: the original's PassiveCloaking expires after min(Duration, 10 s).
    if class.max_life > 0.0 {
        m.life = m.life.min(class.max_life);
    }
    match class.guidance {
        Guidance::CloakedWait => {
            // Dropped, not fired: it keeps only a little of the launcher's way (the
            // original's has none, and a life of its own: `max_life`).
            if !class.original_flight {
                m.velocity *= 0.2;
            }
            m.armed = false;
            m.target = None;
            if class.max_life <= 0.0 {
                m.life = class.duration * 4.0;
            }
            w.missiles.push(m);
        }
        Guidance::Parallax => {
            let fwd = m.velocity.normalize_or(Vec3::NEG_Z);
            let side = fwd.any_orthonormal_vector();
            for k in 0..class.decoys {
                // Decoys fan out sideways and backwards from the launcher.
                let angle = (k as f32 + 0.5) / class.decoys.max(1) as f32 * std::f32::consts::TAU;
                let dir = (side * angle.cos() + fwd.cross(side) * angle.sin() - fwd * 0.5).normalize_or(-fwd);
                let mut d = m.clone();
                d.decoy = true;
                d.target = None;
                d.velocity = m.velocity * 0.3 + dir * class.speed * 0.4;
                d.life = class.duration * 0.6;
                w.missiles.push(d);
            }
            w.missiles.push(m);
        }
        Guidance::Doppelganger => {
            if let Some(decoy) = launch_doppelganger(w, &m, class.duration) {
                if let Some(band) = class.retarget_every {
                    let next = w.time + (band[0] + (band[1] - band[0]) * w.random()) as f64;
                    w.decoy_pulls.push((m.owner, decoy, next, band));
                }
            }
        }
        _ if class.fuse > 0.0 => {
            // A Nova bomb: its life is its fuse, and its warnings are scheduled now.
            m.life = class.fuse;
            let now = w.time;
            for (at, line, text) in &class.warnings {
                w.timed_lines.push(super::radio::TimedLine {
                    at: now + *at as f64,
                    ship: m.owner,
                    line: line.clone(),
                    text: text.clone(),
                    wingmen: true,
                });
            }
            w.missiles.push(m);
        }
        _ => w.missiles.push(m),
    }
}

/// A decoy copy of the launcher's ship: flies straight on, steals some of the enemies'
/// attention, and vanishes after `life` seconds.
fn launch_doppelganger(w: &mut World, m: &Missile, life: f32) -> Option<ShipId> {
    let owner = w.get(m.owner)?;
    let (class, faction, rotation) = (owner.class, owner.faction, owner.rotation);
    let decoy = w.spawn(
        class,
        faction,
        "doppelganger",
        m.position,
        rotation,
        Pilot::Ai(ai::AiState::new(ai::Behaviour::Idle, None, Vec3::ZERO)),
    );
    if let Some(d) = w.get_mut(decoy) {
        d.velocity = m.velocity;
        d.expires = Some(life);
        d.hull = d.hull.min(30.0);
    }
    // Half of the enemies chasing the launcher (ships and missiles) switch to the copy.
    for i in 0..w.ships.len() {
        if w.ships[i].alive
            && w.ships[i].target == Some(m.owner)
            && w.rules.hostile(w.ships[i].faction, faction)
            && w.random() < 0.5
        {
            w.ships[i].target = Some(decoy);
            w.ships[i].lock = Default::default();
        }
    }
    for k in 0..w.missiles.len() {
        if w.missiles[k].target == Some(m.owner) && w.random() < 0.5 {
            w.missiles[k].target = Some(decoy);
        }
    }
    Some(decoy)
}

/// Doppelganger decoys with `retarget_every` (the original's `0x5965b0`, flight README
/// §12): while the launcher and its decoy both live, every interval the hostile AI pilots
/// chasing the launcher switch to the decoy (derived: what `0x586691` does); when either
/// is gone, the decoy goes too.
fn decoy_pulls(w: &mut World) {
    let pulls = std::mem::take(&mut w.decoy_pulls);
    for (launcher, decoy, next, band) in pulls {
        match (w.get(launcher).map(|s| s.faction), w.get(decoy).is_some()) {
            (Some(faction), true) => {
                let mut next = next;
                if w.time >= next {
                    for i in 0..w.ships.len() {
                        let s = &w.ships[i];
                        if s.alive
                            && s.target == Some(launcher)
                            && matches!(s.pilot, Pilot::Ai(_))
                            && w.rules.hostile(s.faction, faction)
                        {
                            w.ships[i].target = Some(decoy);
                            w.ships[i].lock = Default::default();
                        }
                    }
                    next = w.time + (band[0] + (band[1] - band[0]) * w.random()) as f64;
                }
                w.decoy_pulls.push((launcher, decoy, next, band));
            }
            (_, true) => {
                // The launcher is gone: so is its decoy.
                if let Some(d) = w.get_mut(decoy) {
                    d.expires = Some(0.0);
                }
            }
            _ => {}
        }
    }
}

/// A warhead going off: `(ship hit, if any; where; damage; how it lands; its effect)`.
type Blast = (Option<usize>, Vec3, f32, DamageMode, Burst);
/// What an explosion looks like, and what it does to the motion of a craft it damages.
#[derive(Clone, Copy)]
struct Burst {
    effect: Option<crate::content::looks::EffectId>,
    /// The missile class's `knock` and `spin`, each per point of damage.
    knock: f32,
    spin: f32,
    /// The way the missile was flying when it struck; zero for one that went off nearby.
    along: Vec3,
    /// Who fired it.
    owner: Option<ShipId>,
}

impl Burst {
    fn of(class: &MissileClass, along: Vec3) -> Burst {
        Burst { effect: class.explosion, knock: class.knock, spin: class.spin, along, owner: None }
    }

    /// Shoves and spins ship `id`, which took `dmg` from this burst at `at`.
    fn shake(&self, w: &mut World, id: ShipId, at: Vec3, dmg: f32) {
        knock(w, id, at, dmg * self.knock);
        spin_out(w, id, at, self.along, dmg * self.spin);
    }
}

/// One step of motion under acceleration `a` and drag `k` per second: the exact solution of
/// `dv/dt = a − k·v`, so the result does not depend on the length of the step.
pub fn dragged(v: Vec3, a: Vec3, k: f32, dt: f32) -> Vec3 {
    let keep = (-k * dt).exp();
    v * keep + a / k * (1.0 - keep)
}

/// The original's missile lead: the target's position plus its heading times
/// `lead_speed × distance / missile speed`.
pub fn lead_aim(target: Vec3, target_velocity: Vec3, distance: f32, lead_speed: f32, missile_speed: f32) -> Vec3 {
    target + target_velocity.normalize_or_zero() * lead_speed * distance / missile_speed.max(1.0)
}

/// Moves, steers and detonates every missile for one tick (see the module docs).
pub fn step(w: &mut World, dt: f32, rules: &Ruleset) {
    if !w.decoy_pulls.is_empty() {
        decoy_pulls(w);
    }
    let mut out = Outcome {
        keep: Vec::with_capacity(w.missiles.len()),
        spawned: Vec::new(),
        blasts: Vec::new(),
        areas: Vec::new(),
    };
    // The decoys in flight, for luring: (launcher, position).
    let decoys: Vec<(ShipId, Vec3)> = w.missiles.iter().filter(|m| m.decoy).map(|m| (m.owner, m.position)).collect();
    // `take` the list so the loop can use `w` (for targets and its random numbers) freely.
    for m in std::mem::take(&mut w.missiles) {
        let (owner, blasts, areas) = (Some(m.owner), out.blasts.len(), out.areas.len());
        advance(w, m, dt, rules, &decoys, &mut out);
        // Whatever went off in this step was this missile.
        out.blasts[blasts..].iter_mut().for_each(|b| b.4.owner = owner);
        out.areas[areas..].iter_mut().for_each(|a| a.burst.owner = owner);
    }
    out.keep.extend(out.spawned);
    w.missiles = out.keep;
    burst_areas(w, out.areas);
    burst(w, out.blasts);
}

/// What one tick's flying leaves behind: the missiles still in flight and the warheads
/// that went off. They are applied to the world only after every missile has moved.
struct Outcome {
    /// Missiles that fly on.
    keep: Vec<Missile>,
    /// Missiles put out this tick (decoy images, submunitions); added after `keep`.
    spawned: Vec<Missile>,
    /// Warheads that strike one ship or nothing.
    blasts: Vec<Blast>,
    /// Warheads with `blast:`, which damage everything round them.
    areas: Vec<Area>,
}

/// A warhead with `blast:` going off.
struct Area {
    at: Vec3,
    /// Within this distance a ship takes `impact` damage.
    impact_radius: f32,
    /// Within this distance a ship takes `proximity` damage.
    radius: f32,
    impact: f32,
    proximity: f32,
    mode: DamageMode,
    burst: Burst,
}

/// The area warhead of `class` going off at `at`; `radii` is its `blast:` pair and
/// `scale` is 0 for a harmless owner's missile.
fn area_warhead(class: &MissileClass, at: Vec3, radii: (f32, f32), scale: f32) -> Area {
    Area {
        at,
        impact_radius: radii.0,
        radius: radii.1,
        impact: class.impact_damage * scale,
        proximity: class.proximity_damage * scale,
        mode: class.damage_mode,
        burst: Burst::of(class, Vec3::ZERO),
    }
}

/// An explosion at `at` that damages nothing.
fn harmless_blast(class: &MissileClass, at: Vec3) -> Blast {
    (None, at, 0.0, DamageMode::Normal, Burst::of(class, Vec3::ZERO))
}

/// One missile's tick. It ends up in `out`: still flying, or as a warhead going off (or
/// in neither, when it just vanishes).
fn advance(w: &mut World, mut m: Missile, dt: f32, rules: &Ruleset, decoys: &[(ShipId, Vec3)], out: &mut Outcome) {
    let tune = &rules.flight.missiles;
    let class = rules.missile(m.class);
    m.life -= dt;
    m.age += dt;
    // A harmless owner's missile explodes but does no damage.
    let scale = if w.harmless.contains(&m.owner) { 0.0 } else { 1.0 };
    // Shot down by a beam bolt (`beams_hit_missiles`): it goes off where it is.
    if m.hp <= 0.0 && !m.decoy {
        // A bomb stopped in flight: its countdown is not read out any more.
        silence(w, &m);
        match class.blast {
            Some(radii) => out.areas.push(area_warhead(class, m.position, radii, scale)),
            None => out.blasts.push(harmless_blast(class, m.position)),
        }
        return;
    }
    put_out_images(&mut m, class, &mut out.spawned);
    if m.decoy {
        m.position += m.velocity * dt;
        if m.life > 0.0 {
            out.keep.push(m);
        }
        return;
    }
    let lure = lured_towards(w, &mut m, tune, decoys, dt);
    if class.guidance == Guidance::CloakedWait && !m.armed {
        lie_in_wait(w, m, class, rules, dt, &mut out.keep);
        return;
    }
    let target_pos = lure.or_else(|| m.target.and_then(|t| w.mark(t, m.position)));
    if split_cluster(w, &m, class, rules, target_pos, &mut out.spawned) {
        return;
    }
    let off = steer_and_drive(w, &mut m, class, tune, target_pos, lure.is_some(), dt);
    let next = m.position + m.velocity * dt;
    if class.fuse > 0.0 {
        burn_fuse(w, m, class, next, out);
        return;
    }
    let approach = Approach { next, target_pos, lured: lure.is_some(), off, scale };
    impact_or_fly_on(w, m, class, approach, out);
}

/// Decoy images (`images`, the original's Parallax): put out once, beside it.
fn put_out_images(m: &mut Missile, class: &MissileClass, spawned: &mut Vec<Missile>) {
    let (Some((count, offset, after)), false) = (class.images, m.images_done) else { return };
    if m.age >= after && !m.decoy {
        m.images_done = true;
        let fwd = m.velocity.normalize_or(Vec3::NEG_Z);
        let side = fwd.any_orthonormal_vector();
        for k in 0..count {
            let mut d = m.clone();
            let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
            d.position = m.position + side * offset * sign * (1 + k / 2) as f32;
            d.decoy = true;
            d.target = None;
            spawned.push(d);
        }
    }
}

/// Luring: a missile chasing a ship whose decoys are near may chase them instead.
/// Returns the position of the decoy it chases this tick, if any.
fn lured_towards(
    w: &mut World,
    m: &mut Missile,
    tune: &MissileTuning,
    decoys: &[(ShipId, Vec3)],
    dt: f32,
) -> Option<Vec3> {
    if m.lured_by.is_none() {
        if let Some(t) = m.target {
            let near = decoys.iter().any(|(o, p)| *o == t && p.distance(m.position) < tune.lure_range);
            if near && w.random() < tune.lure_chance * dt {
                m.lured_by = Some(t);
            }
        }
    }
    let lure = m.lured_by.and_then(|o| {
        decoys
            .iter()
            .filter(|(owner, _)| *owner == o)
            .map(|(_, p)| *p)
            .min_by(|a, b| a.distance(m.position).total_cmp(&b.distance(m.position)))
    });
    if m.lured_by.is_some() && lure.is_none() {
        m.lured_by = None; // the decoys are gone: back to the target
    }
    lure
}

/// Cloaked wait: drift to a stop, then wake for the first hostile that comes close.
fn lie_in_wait(w: &World, mut m: Missile, class: &MissileClass, rules: &Ruleset, dt: f32, keep: &mut Vec<Missile>) {
    let tune = &rules.flight.missiles;
    if class.original_flight && class.drag > 0.0 && m.age < tune.eject_time {
        m.velocity = dragged(m.velocity, m.nose * tune.eject_push, class.drag, dt);
    } else {
        m.velocity *= (-dt * 0.8).exp();
    }
    m.position += m.velocity * dt;
    let prey = (0..w.ships.len())
        .filter(|&i| w.ships[i].alive && rules.hostile(m.faction, w.ships[i].faction))
        .map(|i| (i, w.ships[i].position.distance(m.position)))
        .filter(|(_, d)| *d < class.trigger_range)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((i, _)) = prey {
        m.armed = true;
        m.target = Some(w.id_of(i));
        m.nose = (w.ships[i].position - m.position).normalize_or(m.nose);
        if class.max_life <= 0.0 {
            m.life = class.duration;
        }
    }
    if m.life > 0.0 {
        keep.push(m);
    }
}

/// Cluster: split near the target (or half-way through its fuel). True if it split; the
/// submunitions are then in `spawned` and the missile itself is gone.
fn split_cluster(
    w: &mut World,
    m: &Missile,
    class: &MissileClass,
    rules: &Ruleset,
    target_pos: Option<Vec3>,
    spawned: &mut Vec<Missile>,
) -> bool {
    let (Guidance::Cluster, Some((sub, count))) = (class.guidance, class.cluster) else { return false };
    let close = target_pos.is_some_and(|p| p.distance(m.position) < class.split_range);
    if !(close || m.life < class.duration * 0.5) {
        return false;
    }
    let fwd = m.velocity.normalize_or(Vec3::NEG_Z);
    let side = fwd.any_orthonormal_vector();
    for k in 0..count {
        let a = k as f32 / count as f32 * std::f32::consts::TAU;
        let spread = (side * a.cos() + fwd.cross(side) * a.sin()) * 0.25;
        let sub_class = rules.missile(sub);
        let mut s = Missile::new(
            sub,
            m.owner,
            m.faction,
            m.target,
            m.position,
            (fwd + spread).normalize() * m.velocity.length(),
            sub_class.duration,
        );
        s.lured_by = m.lured_by;
        s.hp = sub_class.hit_points;
        if sub_class.max_life > 0.0 {
            s.life = s.life.min(sub_class.max_life);
        }
        spawned.push(s);
    }
    w.events.push(SimEvent::MissileExploded { position: m.position, effect: class.explosion });
    true
}

/// Turns the missile towards its aim and sets its velocity for this tick. Returns how
/// far the aim point was off the nose, degrees (0 without one).
fn steer_and_drive(
    w: &World,
    m: &mut Missile,
    class: &MissileClass,
    tune: &MissileTuning,
    target_pos: Option<Vec3>,
    lured: bool,
    dt: f32,
) -> f32 {
    // With drag the nose leads and the path follows; otherwise they are one.
    let dir = if class.original_flight { m.nose } else { m.velocity.normalize_or(m.nose) };
    let (mut aim, turn) = aim_point(w, m, class, tune, target_pos, lured, dir);
    // How far the aim point is off the nose, degrees.
    let off = aim.map(|p| dir.angle_between((p - m.position).normalize_or(dir)).to_degrees()).unwrap_or(0.0);
    // `lose_lock_beyond`: a target this far behind the nose is lost (the original: 170°).
    if class.lose_lock_beyond > 0.0 && off > class.lose_lock_beyond && !lured {
        m.target = None;
        aim = None;
    }
    // The original's flight: straight for 250 ms.
    let steer = !(class.original_flight && m.age < 0.25);
    let new_dir = match (class.guidance, aim) {
        (Guidance::Dumbfire, _) | (_, None) => dir,
        _ if !steer => dir,
        (_, Some(p)) => rotate_towards(dir, (p - m.position).normalize_or(dir), turn * dt),
    };
    let speed = commanded_speed(m, class, target_pos, off, dt);
    m.nose = new_dir;
    let slides = class.original_flight && class.drag > 0.0;
    m.velocity = if slides {
        // The original's motion (flight README §5.2 and §15, verified): it pushes along
        // its nose at max(throttle × Speed, 250) m/s², or flat out while it flies straight
        // or has lost its target, and space drags on it as on any ship. It settles at
        // push / drag, and slides through its turns.
        let push = if steer && aim.is_some() { (m.throttle * class.speed).max(tune.min_push) } else { class.speed };
        let mut a = new_dir * push;
        if let (Some((per_degree, beyond)), Some(p), true) = (class.side_thrust, aim, off > 0.0) {
            if off > beyond {
                // Straight across the nose, towards the target.
                let to = p - m.position;
                a += (to - new_dir * to.dot(new_dir)).normalize_or_zero() * per_degree * off;
            }
        }
        dragged(m.velocity, a, class.drag, dt)
    } else {
        new_dir * speed + m.drift
    };
    off
}

/// The point the missile steers for (none without a target) and its turn rate for this
/// tick, radians per second. `dir` is where it heads now.
fn aim_point(
    w: &World,
    m: &Missile,
    class: &MissileClass,
    tune: &MissileTuning,
    target_pos: Option<Vec3>,
    lured: bool,
    dir: Vec3,
) -> (Option<Vec3>, f32) {
    let mut turn = class.turn_rate.to_radians();
    let mut aim = target_pos;
    // `lead_speed`: the original's lead, which assumes the target flies at a fixed speed
    // along its heading (not its real speed); none for slow or very close targets.
    if let (Some(p), true, false) = (aim, class.lead_speed > 0.0, lured) {
        let tv = m.target.and_then(|t| w.get(t)).map(|t| t.velocity).unwrap_or(Vec3::ZERO);
        let d = p.distance(m.position);
        if tv.length() >= tune.lead_min_speed && d >= tune.lead_min_distance {
            aim = Some(lead_aim(p, tv, d, class.lead_speed, class.speed));
        }
    }
    if class.guidance == Guidance::Sidestep && class.side_thrust.is_none() {
        if let Some(p) = target_pos {
            let d = p.distance(m.position);
            if d < 600.0 {
                turn *= 2.0;
                // Weave across the line of sight: hard to dodge, and it still arrives.
                let side = dir.any_orthonormal_vector();
                aim = Some(p + side * (m.life * 9.0).sin() * d * 0.15);
            }
        }
    }
    (aim, turn)
}

/// The speed the motor gives this tick (used by every missile that does not slide);
/// the original's flight also moves its throttle and wears down its drift here.
fn commanded_speed(m: &mut Missile, class: &MissileClass, target_pos: Option<Vec3>, off: f32, dt: f32) -> f32 {
    if !class.original_flight {
        return (m.velocity.length() + class.speed * dt).min(class.speed);
    }
    // The throttle falls in hard turns (within 7.5 km) and recovers on target
    // (flight README §5.2, verified per frame; here per tick at the same 60 Hz).
    let d = target_pos.map_or(f32::MAX, |p| p.distance(m.position));
    if off > 5.0 && d < 7500.0 && m.throttle > 0.2 {
        m.throttle -= if off > 15.0 {
            0.1
        } else if off > 10.0 {
            0.05
        } else {
            0.025
        };
    } else if off <= 2.0 && m.throttle <= 0.9 {
        m.throttle += 0.05;
    }
    m.throttle = m.throttle.clamp(0.0, 1.0);
    // Without `drag` it flies at the commanded speed, pushing at max(throttle ×
    // Speed, 250) m/s² towards it.
    let want = m.throttle * class.speed;
    let push = (m.throttle * class.speed).max(250.0) * dt;
    // (Its speed along its nose; a launcher's drift is worn down below.)
    let v = (m.velocity - m.drift).length();
    m.drift -= m.drift.clamp_length_max(push);
    if v < want {
        (v + push).min(want)
    } else {
        (v - push).max(want)
    }
}

/// A Nova bomb (`fuse`) ignores contact and its proximity fuse: it flies on until its
/// fuse runs out, then goes off — the battle's end is counted from then (the original's
/// `0x596dea`, flight README §12, verified). What its blast does to the ships round it is
/// not traced: here it damages nothing.
fn burn_fuse(w: &mut World, mut m: Missile, class: &MissileClass, next: Vec3, out: &mut Outcome) {
    m.position = next;
    if m.life > 0.0 {
        out.keep.push(m);
    } else {
        let now = w.time;
        w.nova_at.get_or_insert(now);
        if class.ends_battle_after > 0.0 {
            w.battle_over_at.get_or_insert(now + class.ends_battle_after as f64);
        }
        w.events.push(SimEvent::NovaDetonated { ship: m.owner, position: m.position });
        out.blasts.push(harmless_blast(class, m.position));
    }
}

/// What a missile's move this tick is judged by.
struct Approach {
    /// Where it would be at the end of the tick.
    next: Vec3,
    /// Where its target (or the decoy it chases) is.
    target_pos: Option<Vec3>,
    /// It is chasing a decoy.
    lured: bool,
    /// How far the aim point is off the nose, degrees.
    off: f32,
    /// Damage factor: 0 for a harmless owner's missile.
    scale: f32,
}

/// Impact and the fuses: detonates the missile on a hit or a near miss, else moves it and
/// keeps it while it has fuel.
fn impact_or_fly_on(w: &World, mut m: Missile, class: &MissileClass, a: Approach, out: &mut Outcome) {
    let Approach { next, target_pos, lured, off, scale } = a;
    if let Some((j, t)) = first_hit(w, m.position, next, m.owner) {
        if let Some(radii) = class.blast {
            let at = m.position.lerp(next, t);
            out.areas.push(area_warhead(class, at, radii, scale));
            return;
        }
        out.blasts.push((
            Some(j),
            m.position.lerp(next, t),
            class.impact_damage * scale,
            class.damage_mode,
            Burst::of(class, m.velocity),
        ));
        return;
    }
    // The original's passing fuse: within `pass_fuse` of the target and more than 45°
    // off it (flight README §5.2, verified).
    if class.pass_fuse > 0.0 && target_pos.is_some_and(|p| p.distance(m.position) < class.pass_fuse && off > 45.0) {
        match class.blast {
            Some(radii) => out.areas.push(area_warhead(class, m.position, radii, scale)),
            None => out.blasts.push((
                // (One that passes a decoy goes off there, and hurts nobody.)
                m.target.filter(|_| !lured).map(|t| t.index as usize),
                m.position,
                class.proximity_damage * scale,
                class.damage_mode,
                Burst::of(class, Vec3::ZERO),
            )),
        }
        return;
    }
    // Proximity fuse: detonate on a near *miss* — inside the fuse radius and starting
    // to move away from the target (a direct hit was handled just above).
    if let (Some(tid), Some(tp), true) = (m.target.filter(|_| !lured), target_pos, class.pass_fuse <= 0.0) {
        let (now, then) = (m.position.distance(tp), next.distance(tp));
        if now < class.proximity_radius && then > now {
            out.blasts.push((
                Some(tid.index as usize),
                m.position,
                class.proximity_damage * scale,
                class.damage_mode,
                Burst::of(class, Vec3::ZERO),
            ));
            return;
        }
    }
    m.position = next;
    if m.life > 0.0 {
        out.keep.push(m);
    } else if !class.dud_on_expiry {
        out.blasts.push(harmless_blast(class, m.position));
    }
    // (`dud_on_expiry`: out of fuel it simply vanishes, the original's dud.)
}

/// `blast:` warheads (the original's `0x455dfa`, verified): impact damage to every
/// object within the impact radius, proximity damage out to the radius, no falloff and
/// no side filter; a station's modules take no proximity damage.
fn burst_areas(w: &mut World, areas: Vec<Area>) {
    for Area { at, impact_radius, radius, impact, proximity, mode, burst } in areas {
        w.events.push(SimEvent::MissileExploded { position: at, effect: burst.effect });
        let hits: Vec<(ShipId, f32)> = (0..w.ships.len())
            .filter(|&i| w.ships[i].alive)
            .filter_map(|i| {
                let s = &w.ships[i];
                // Measured to the ship's centre, as the original does; what the warhead
                // touches counts as struck however large it is.
                let centre = s.position.distance(at);
                let touching = centre - w.shapes[s.class.0 as usize].radius < 1.0;
                let d = if touching { 0.0 } else { centre };
                if d < impact_radius {
                    Some((w.id_of(i), impact))
                } else if d < radius && s.mount.is_none() {
                    Some((w.id_of(i), proximity))
                } else {
                    None
                }
            })
            .collect();
        // (One hit, however many ships it caught.)
        if hits.iter().any(|(id, _)| Some(*id) != burst.owner) {
            score_hit(w, burst.owner);
        }
        for (id, dmg) in hits {
            let dmg = roll_damage(w, dmg);
            w.striker = burst.owner;
            strike(w, id, dmg, at, mode);
            w.striker = None;
            burst.shake(w, id, at, dmg);
        }
    }
}

/// A warhead does its `damage` to craft `id`. One of a flimsy class (`missiles_kill:`) does not
/// survive any, unless the mission says that it holds out.
fn strike(w: &mut World, id: ShipId, damage: f32, at: Vec3, mode: crate::content::rules::DamageMode) {
    let flimsy = w.get(id).is_some_and(|s| s.hull_floor <= 0.0 && w.rules.ship(s.class).missiles_kill);
    if flimsy && damage > 0.0 {
        super::combat::blow_up(w, id);
    } else {
        apply_damage_mode(w, id, damage, at, mode);
    }
}

/// A missile that struck something counts for whoever fired it (`Ship::gunnery`).
fn score_hit(w: &mut World, owner: Option<ShipId>) {
    if let Some(s) = owner.and_then(|o| w.get_mut(o)) {
        s.gunnery[3] += 1;
    }
}

/// Explodes the other warheads, damaging the ship each one struck.
fn burst(w: &mut World, blasts: Vec<Blast>) {
    for (slot, pos, dmg, mode, burst) in blasts {
        w.events.push(SimEvent::MissileExploded { position: pos, effect: burst.effect });
        if let Some(j) = slot {
            let id = w.id_of(j);
            score_hit(w, burst.owner);
            // Missile damage varies like beam damage (`damage.spread`).
            let dmg = roll_damage(w, dmg);
            w.striker = burst.owner;
            strike(w, id, dmg, pos, mode);
            w.striker = None;
            burst.shake(w, id, pos, dmg);
        }
    }
}

/// A blast that damages every ship within `radius` of `at` (except `except`), falling off
/// linearly with distance — mines, and later station self-destructs.
pub fn area_blast(w: &mut World, at: Vec3, radius: f32, damage: f32, except: Option<ShipId>) {
    let hits: Vec<(ShipId, f32)> = (0..w.ships.len())
        .filter(|&i| w.ships[i].alive && Some(w.id_of(i)) != except)
        .map(|i| (w.id_of(i), w.ships[i].position.distance(at)))
        .filter(|(_, d)| *d < radius)
        .collect();
    w.events.push(SimEvent::MissileExploded { position: at, effect: None });
    for (id, d) in hits {
        strike(w, id, damage * (1.0 - d / radius.max(1.0)), at, DamageMode::Enveloping);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::{FactionId, MissileId};
    use crate::sim::test_support::world;
    use crate::sim::{Pilot, TICK};
    use glam::Quat;

    /// A world with a launcher, a target ahead, and the test missile retyped as `g`.
    fn setup(g: Guidance) -> (World, ShipId, ShipId) {
        let mut w = world();
        let mut rules = (*w.rules).clone();
        rules.missiles[0].guidance = g;
        w.rules = std::sync::Arc::new(rules);
        let f = w.rules.ship_id("fighter").unwrap();
        let r = w.rules.ship_id("raider").unwrap();
        let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let foe = w.spawn(r, FactionId(1), "foe", Vec3::new(300.0, 0.0, -1500.0), Quat::IDENTITY, Pilot::External);
        w.get_mut(foe).unwrap().hull = 1e6;
        (w, me, foe)
    }

    fn fire(w: &mut World, me: ShipId, foe: ShipId) {
        let m = Missile::new(
            MissileId(0),
            me,
            FactionId(0),
            Some(foe),
            Vec3::new(0.0, 0.0, -10.0),
            Vec3::NEG_Z * 400.0,
            5.0,
        );
        launch(w, m);
    }

    fn hit_within(w: &mut World, foe: ShipId, seconds: f32) -> bool {
        for _ in 0..(seconds / TICK) as usize {
            w.step();
            if w.events.iter().any(|e| matches!(e, SimEvent::Hit { ship, .. } if *ship == foe)) {
                return true;
            }
        }
        false
    }

    #[test]
    fn homing_hits_and_dumbfire_misses_an_offset_target() {
        let (mut w, me, foe) = setup(Guidance::Homing);
        fire(&mut w, me, foe);
        assert!(hit_within(&mut w, foe, 5.0));
        let (mut w, me, foe) = setup(Guidance::Dumbfire);
        fire(&mut w, me, foe);
        assert!(!hit_within(&mut w, foe, 5.0), "straight ahead, the target is 300 m to the side");
    }

    #[test]
    fn sidestep_still_arrives() {
        let (mut w, me, foe) = setup(Guidance::Sidestep);
        fire(&mut w, me, foe);
        assert!(hit_within(&mut w, foe, 5.0));
    }

    #[test]
    fn parallax_decoys_lure_enemy_missiles() {
        let (mut w, me, foe) = setup(Guidance::Parallax);
        // The foe's missile chases me; my parallax launch releases two decoys.
        fire(&mut w, me, foe);
        assert_eq!(w.missiles.iter().filter(|m| m.decoy).count(), 2);
        let theirs =
            Missile::new(MissileId(0), foe, FactionId(1), Some(me), Vec3::new(0.0, 0.0, -800.0), Vec3::Z * 300.0, 5.0);
        w.missiles.push(theirs);
        let mut lured = false;
        for _ in 0..120 {
            w.step();
            lured |= w.missiles.iter().any(|m| m.owner == foe && m.lured_by == Some(me));
        }
        assert!(lured, "a decoy drew the enemy missile");
    }

    #[test]
    fn cloaked_wait_sleeps_until_prey_comes_near() {
        let (mut w, me, foe) = setup(Guidance::CloakedWait);
        fire(&mut w, me, foe);
        for _ in 0..60 {
            w.step();
        }
        assert!(!w.missiles[0].armed, "the foe is 1.5 km away: still waiting");
        w.get_mut(foe).unwrap().position = w.missiles[0].position + Vec3::new(0.0, 0.0, -300.0);
        w.step();
        assert!(w.missiles[0].armed && w.missiles[0].target == Some(foe));
        assert!(hit_within(&mut w, foe, 5.0));
    }

    #[test]
    fn cluster_splits_into_submunitions() {
        let (mut w, me, foe) = setup(Guidance::Cluster);
        let mut rules = (*w.rules).clone();
        rules.missiles[0].cluster = Some((MissileId(0), 4));
        rules.missiles[0].split_range = 2000.0;
        w.rules = std::sync::Arc::new(rules);
        fire(&mut w, me, foe);
        w.step();
        assert_eq!(w.missiles.len(), 4, "split at once (the target is inside the split range)");
    }

    #[test]
    fn doppelganger_launches_a_decoy_ship_that_expires() {
        let (mut w, me, foe) = setup(Guidance::Doppelganger);
        w.get_mut(foe).unwrap().target = Some(me);
        let ships = w.live_ids().len();
        fire(&mut w, me, foe);
        assert_eq!(w.live_ids().len(), ships + 1, "a copy of my ship");
        assert!(w.missiles.is_empty());
        for _ in 0..(6.0 / TICK) as usize {
            w.step();
        }
        assert_eq!(w.live_ids().len(), ships, "gone after its life (5 s)");
    }

    #[test]
    fn the_original_lead_assumes_a_fixed_target_speed() {
        // Target 1 km away heading +X at any speed: lead 200 × 1000 / 800 = 250 m ahead.
        let p = lead_aim(Vec3::new(0.0, 0.0, -1000.0), Vec3::X * 37.0, 1000.0, 200.0, 800.0);
        assert!((p - Vec3::new(250.0, 0.0, -1000.0)).length() < 1e-3, "{p:?}");
    }

    #[test]
    fn damage_modes() {
        let (mut w, _, foe) = setup(Guidance::Homing);
        let f = w.get(foe).unwrap().clone();
        let at = f.position + f.forward() * 10.0;
        apply_damage_mode(&mut w, foe, 30.0, at, DamageMode::BypassShields);
        let s = w.get(foe).unwrap();
        assert_eq!((s.shield_fore, s.armor), (40.0, 20.0), "straight through to the armour");
        apply_damage_mode(&mut w, foe, 60.0, at, DamageMode::Enveloping);
        let s = w.get(foe).unwrap();
        assert_eq!((s.shield_fore, s.shield_aft), (10.0, 10.0), "both facings share the blast");
        area_blast(&mut w, f.position + Vec3::X * 50.0, 100.0, 100.0, None);
        assert!(w.get(foe).unwrap().shield_fore < 10.0);
    }

    #[test]
    fn a_nova_bomb_goes_off_on_its_fuse_and_ends_the_battle_a_minute_later() {
        let mut w = world();
        let mut r = (*w.rules).clone();
        let mut nova = r.missiles[0].clone();
        (nova.id, nova.fuse, nova.ends_battle_after, nova.speed) = ("nova".into(), 60.0, 60.0, 175.0);
        nova.warnings = vec![(30.0, Some("wave33".into()), "ARMED".into()), (88.0, None, "32 S".into())];
        r.missiles.push(nova);
        w.rules = std::sync::Arc::new(r);
        let class = MissileId(w.rules.missiles.len() as u16 - 1);
        let f = w.rules.ship_id("fighter").unwrap();
        let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        // Launched straight at a ship it would hit within a second: it does not go off.
        let foe = w.spawn(f, FactionId(1), "foe", Vec3::new(0.0, 0.0, -100.0), Quat::IDENTITY, Pilot::External);
        let m = Missile::new(
            class,
            me,
            FactionId(0),
            Some(foe),
            Vec3::new(0.0, 0.0, -10.0),
            Vec3::new(0.0, 0.0, -175.0),
            0.0,
        );
        launch(&mut w, m);
        let (mut went, mut lines, mut voices) = (None, Vec::new(), Vec::new());
        for k in 1..=(125 * 60) {
            w.step();
            let t = k as f32 / 60.0;
            for e in &w.events {
                match e {
                    SimEvent::NovaDetonated { .. } => went = Some(t),
                    SimEvent::Radio { text, .. } => lines.push((t, text.clone())),
                    SimEvent::RadioLine { line, wingmen: true, .. } => voices.push((t, line.clone())),
                    _ => {}
                }
            }
            if (59.0..59.02).contains(&t) {
                assert!(went.is_none() && w.nova_at.is_none(), "not yet at 59 s");
            }
        }
        let went = went.expect("it went off");
        assert!((went - 60.0).abs() < 0.05, "at 60 s: {went}");
        assert_eq!(w.get(foe).unwrap().hull, 100.0, "no contact detonation, no blast damage");
        assert!((w.battle_over_at.unwrap() - w.nova_at.unwrap() - 60.0).abs() < 1e-6);
        assert_eq!(lines.iter().map(|l| l.1.as_str()).collect::<Vec<_>>(), ["ARMED", "32 S"]);
        assert!((lines[0].0 - 30.0).abs() < 0.05 && (lines[1].0 - 88.0).abs() < 0.05);
        assert_eq!(voices.iter().map(|v| v.1.as_str()).collect::<Vec<_>>(), ["wave33"], "a wingman's voice line");
    }

    /// The test world with the original's missile keys on the test missile (`dart`).
    fn original_missile(change: impl Fn(&mut crate::content::rules::MissileClass)) -> (World, ShipId, ShipId) {
        let (mut w, me, foe) = setup(Guidance::Homing);
        let mut r = (*w.rules).clone();
        let m = &mut r.missiles[0];
        (m.original_flight, m.pass_fuse, m.blast, m.dud_on_expiry, m.lose_lock_beyond) =
            (true, 25.0, Some((15.0, 200.0)), true, 170.0);
        change(m);
        w.rules = std::sync::Arc::new(r);
        (w, me, foe)
    }

    #[test]
    fn original_missiles_fly_straight_first_and_slow_in_hard_turns() {
        // The foe is 11° off the nose: for 250 ms the missile does not turn at all.
        let (mut w, me, foe) = original_missile(|_| {});
        fire(&mut w, me, foe);
        for _ in 0..14 {
            w.step();
        }
        let m = &w.missiles[0];
        assert!((m.velocity.normalize() - Vec3::NEG_Z).length() < 1e-4, "straight for 250 ms");
        // Then the error (> 10°) costs throttle: it slows as it turns.
        for _ in 0..6 {
            w.step();
        }
        let m = &w.missiles[0];
        assert!(m.throttle < 1.0 && m.velocity.length() < 800.0, "{} {}", m.throttle, m.velocity.length());
    }

    #[test]
    fn a_dragged_missile_settles_at_half_its_push_and_slides_through_its_turn() {
        let (mut w, me, foe) = original_missile(|m| (m.drag, m.duration, m.speed) = (2.0, 60.0, 800.0));
        w.get_mut(foe).unwrap().position = Vec3::new(0.0, 0.0, -50_000.0);
        fire(&mut w, me, foe);
        for _ in 0..240 {
            w.step();
        }
        let v = w.missiles[0].velocity.length();
        assert!((v - 400.0).abs() < 5.0, "800 / 2: {v}");
        // The target jumps to the side: the nose leads, the path follows.
        let at = w.missiles[0].position;
        w.get_mut(foe).unwrap().position = at + Vec3::new(20_000.0, 0.0, -20_000.0);
        for _ in 0..15 {
            w.step();
        }
        let m = &w.missiles[0];
        assert!(m.nose.x > m.velocity.normalize().x + 0.05, "{:?} {:?}", m.nose, m.velocity);
    }

    #[test]
    fn side_thrust_pushes_towards_the_target() {
        // The same shot with and without: the thrusters move it further to the target's side.
        let x = |thrust| {
            let (mut w, me, foe) = original_missile(|m| {
                (m.guidance, m.drag, m.side_thrust) = (Guidance::Sidestep, 2.0, thrust);
            });
            w.get_mut(foe).unwrap().position = Vec3::new(3000.0, 0.0, -3000.0);
            fire(&mut w, me, foe);
            for _ in 0..24 {
                w.step();
            }
            w.missiles[0].position.x
        };
        assert!(x(Some((2.5, 10.0))) > x(Some((0.0, 10.0))));
    }

    #[test]
    fn drag_does_not_depend_on_the_step() {
        let (v, a) = (Vec3::X * 100.0, Vec3::Z * 800.0);
        let once = dragged(v, a, 2.0, 0.5);
        let twice = dragged(dragged(v, a, 2.0, 0.25), a, 2.0, 0.25);
        assert!((once - twice).length() < 1e-2);
    }

    #[test]
    fn original_blasts_hit_everything_round_them_without_falloff() {
        // Impact 300 within 15 m, proximity 100 out to 200 m, every ship, either side.
        let (mut w, me, foe) = original_missile(|_| {});
        // The target straight ahead; a friend 100 m beside it, another 400 m away.
        w.get_mut(foe).unwrap().position = Vec3::new(0.0, 0.0, -1500.0);
        let f = w.rules.ship_id("fighter").unwrap();
        let near = w.spawn(f, FactionId(0), "near", Vec3::new(100.0, 0.0, -1500.0), Quat::IDENTITY, Pilot::External);
        let far = w.spawn(f, FactionId(0), "far", Vec3::new(400.0, 0.0, -1500.0), Quat::IDENTITY, Pilot::External);
        let mut r = (*w.rules).clone();
        r.damage.spread = 1.0;
        w.rules = std::sync::Arc::new(r);
        let total = |w: &World, id: ShipId| {
            let s = w.get(id).unwrap();
            s.shield_fore + s.shield_aft + s.armor + s.hull
        };
        let (n0, f0, foe0) = (total(&w, near), total(&w, far), total(&w, foe));
        fire(&mut w, me, foe);
        // Stop at the blast (the shields would start recharging afterwards).
        for _ in 0..(6.0 / TICK) as usize {
            w.step();
            if w.events.iter().any(|e| matches!(e, SimEvent::MissileExploded { .. })) {
                break;
            }
        }
        assert!(foe0 - total(&w, foe) >= 299.0, "the target took the impact damage");
        assert!((n0 - total(&w, near) - 100.0).abs() < 0.5, "a friend 100 m off took the full proximity damage");
        assert_eq!(total(&w, far), f0, "beyond 200 m: nothing");
    }

    #[test]
    fn original_fuses_duds_and_lost_locks() {
        // Expiry: a dud, no explosion.
        let (mut w, me, foe) = original_missile(|_| {});
        let m = Missile::new(
            MissileId(0),
            me,
            FactionId(0),
            None,
            Vec3::new(0.0, 0.0, -10.0),
            Vec3::new(0.0, 0.0, 400.0),
            0.5,
        );
        launch(&mut w, m);
        let mut exploded = false;
        for _ in 0..60 {
            w.step();
            exploded |= w.events.iter().any(|e| matches!(e, SimEvent::MissileExploded { .. }));
        }
        assert!(w.missiles.is_empty() && !exploded, "gone without a blast");
        // A target behind it (180°): the lock is lost.
        let m = Missile::new(
            MissileId(0),
            me,
            FactionId(0),
            Some(foe),
            Vec3::new(300.0, 0.0, -1600.0),
            Vec3::new(0.0, 0.0, -400.0),
            5.0,
        );
        launch(&mut w, m);
        for _ in 0..20 {
            w.step();
        }
        assert_eq!(w.missiles[0].target, None);
        // Passing within 25 m more than 45° off: it goes off.
        let (mut w, me, foe) = original_missile(|_| {});
        let at = w.get(foe).unwrap().position + Vec3::new(20.0, 0.0, 0.0);
        let mut m = Missile::new(MissileId(0), me, FactionId(0), Some(foe), at, Vec3::new(0.0, 0.0, -400.0), 5.0);
        m.age = 1.0;
        launch(&mut w, m);
        w.step();
        assert!(w.missiles.is_empty() && w.events.iter().any(|e| matches!(e, SimEvent::MissileExploded { .. })));
    }

    #[test]
    fn a_missile_that_passes_a_decoy_spares_the_ship_behind_it() {
        // No `blast:`, so the passing fuse damages one ship: its target, if that is what it passed.
        for lured in [false, true] {
            let (mut w, me, foe) = original_missile(|c| c.blast = None);
            let total = |w: &World| {
                let s = w.get(foe).unwrap();
                s.hull + s.armor + s.armor_aft + s.shield_fore + s.shield_aft
            };
            let ship = w.get(foe).unwrap().position;
            // The decoy, too far from the ship to lure what chases that.
            let lure = ship + Vec3::new(4000.0, 0.0, 0.0);
            let mut d = Missile::new(MissileId(0), foe, FactionId(1), None, lure, Vec3::ZERO, 5.0);
            d.decoy = true;
            w.missiles.push(d);
            let at = if lured { lure } else { ship } + Vec3::new(20.0, 0.0, 0.0);
            let mut m = Missile::new(MissileId(0), me, FactionId(0), Some(foe), at, Vec3::new(0.0, 0.0, -400.0), 5.0);
            m.age = 1.0;
            m.lured_by = lured.then_some(foe);
            launch(&mut w, m);
            let before = total(&w);
            w.step();
            assert!(!w.missiles.iter().any(|m| m.owner == me), "it goes off either way");
            assert_eq!(total(&w) < before, !lured, "lured: {lured}");
        }
    }

    #[test]
    fn decoy_images_life_caps_and_doppelganger_pulls() {
        // Parallax: two images 1 s out, 40 m apart.
        let (mut w, me, foe) = original_missile(|m| m.images = Some((2, 20.0, 1.0)));
        fire(&mut w, me, foe);
        for _ in 0..61 {
            w.step();
        }
        let imgs: Vec<Vec3> = w.missiles.iter().filter(|m| m.decoy).map(|m| m.position).collect();
        assert_eq!(imgs.len(), 2);
        assert!((imgs[0].distance(imgs[1]) - 40.0).abs() < 0.5, "{}", imgs[0].distance(imgs[1]));
        // PassiveCloaking: Duration 30 s, held to 10 s.
        let (mut w, me, foe) = original_missile(|m| m.max_life = 10.0);
        let m = Missile::new(MissileId(0), me, FactionId(0), Some(foe), Vec3::ZERO, Vec3::NEG_Z, 30.0);
        launch(&mut w, m);
        assert_eq!(w.missiles[0].life, 10.0);
        // Doppelganger: the foe's AI chasing the launcher switches to the decoy within 6 s.
        let (mut w, me, foe) = setup(Guidance::Doppelganger);
        let mut r = (*w.rules).clone();
        r.missiles[0].retarget_every = Some([5.0, 6.0]);
        r.missiles[0].duration = 30.0;
        w.rules = std::sync::Arc::new(r);
        w.get_mut(foe).unwrap().pilot =
            Pilot::Ai(crate::sim::ai::AiState::new(crate::sim::ai::Behaviour::Idle, None, Vec3::ZERO));
        fire(&mut w, me, foe);
        assert_eq!(w.decoy_pulls.len(), 1);
        let decoy = w.decoy_pulls[0].1;
        w.get_mut(foe).unwrap().target = Some(me);
        for _ in 0..(6.1 / TICK) as usize {
            let rules = w.rules.clone();
            step(&mut w, TICK, &rules);
            w.time += TICK as f64;
        }
        assert_eq!(w.get(foe).unwrap().target, Some(decoy));
    }
}
