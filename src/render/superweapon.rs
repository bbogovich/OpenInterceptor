//! # How a superweapon looks
//!
//! While one charges ([`crate::sim::superweapon`]) a flat disc is seen in its mouth: fire creeps
//! over it, later arcs jump about on it, and a light gathers in its middle just before the shot.
//! The disc is light only: it is *added* to what lies behind it, so the stars and the craft on
//! the other side shine through, it is seen from both sides, and it stops nobody.
//!
//! The pictures and their movement are those of a craft with broken engines and of a disabled
//! one ([`super::arcs`]): what the player has learnt to read on a ship is read here too.
//!
//! The beam is the ribbon of the ray guns' bolts ([`super::beams::push_bolt`]), only thicker,
//! inside a second, wider and weaker one.
//!
//! This module holds the shapes and the numbers; [`super::Renderer::draw_superweapons`] draws.

use super::beams::push_bolt;
use crate::content::beam_look::{PROFILE_COLUMNS, PROFILE_ROWS};
use crate::content::superweapon::{StageLook, SuperBeam, Superweapon};
use glam::{Vec2, Vec3, Vec4};
use macroquad::models::Vertex;

/// The disc is a wheel of this many slices and rings: enough that its rim looks round.
const SLICES: usize = 48;
const RINGS: usize = 3;

/// How long before the shot the light in the middle of the disc begins to grow, seconds.
const GATHER: f32 = 12.0;

/// How quickly the disc lights up at the start of a stage, seconds.
const FADE: f32 = 2.5;

/// What the disc shows `clock` seconds into the charging.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glow {
    pub look: StageLook,
    /// Which of the stages it is.
    pub stage: usize,
    /// How bright the pictures are, 0..1.
    pub light: f32,
    /// How bright the light in the middle is, 0..1.
    pub heart: f32,
}

/// See [`Glow`]; `None` once it is charged.
pub fn glow(g: &Superweapon, clock: f32) -> Option<Glow> {
    let (stage, part) = g.stage_at(clock)?;
    let k = g.stages.iter().position(|s| std::ptr::eq(s, stage)).unwrap_or(0);
    let since = part * stage.time;
    // Between two stages that both show something the disc does not go dark.
    let dark = k == 0 || g.stages[k - 1].look == StageLook::None;
    let risen = (since / FADE).clamp(if dark { 0.0 } else { 0.5 }, 1.0);
    let light = match stage.look {
        StageLook::None => 0.0,
        // It grows on: at the end of a stage it is half as bright again as at its start.
        _ => risen * (0.65 + 0.35 * part),
    };
    let left = g.charge_time() - clock;
    let near = (1.0 - left / GATHER.min(g.charge_time())).clamp(0.0, 1.0);
    Some(Glow { look: stage.look, stage: k, light, heart: near * near })
}

/// The disc round the origin, facing `facing`, `radius` metres large, with the picture laid flat
/// on it: `repeat` times along the radius, shifted by `shift`. It fades a little to the middle,
/// where the light of the beam will be.
pub fn disc(facing: Vec3, radius: f32, repeat: f32, shift: Vec2, color: [u8; 4]) -> (Vec<Vertex>, Vec<u16>) {
    let (x, y) = facing.any_orthonormal_pair();
    let mut verts = Vec::with_capacity(1 + SLICES * RINGS);
    let mut push = |at: Vec2, strength: f32| {
        verts.push(Vertex {
            position: (x * at.x + y * at.y) * radius,
            uv: at * repeat + shift,
            color: [color[0], color[1], color[2], (color[3] as f32 * strength) as u8],
            normal: Vec4::ZERO,
        });
    };
    push(Vec2::ZERO, 0.7);
    for ring in 1..=RINGS {
        let out = ring as f32 / RINGS as f32;
        for k in 0..SLICES {
            let turn = k as f32 / SLICES as f32 * std::f32::consts::TAU;
            push(Vec2::from_angle(turn) * out, 0.7 + 0.3 * out);
        }
    }
    // (Rust: `|ring, k|` is a closure; the `%` closes the wheel: after the last slice the first.)
    let at = |ring: usize, k: usize| (1 + (ring - 1) * SLICES + k % SLICES) as u16;
    let mut idx = Vec::with_capacity(SLICES * (3 + 6 * (RINGS - 1)));
    for k in 0..SLICES {
        idx.extend([0, at(1, k), at(1, k + 1)]);
        for ring in 1..RINGS {
            let quad = [at(ring, k), at(ring + 1, k), at(ring + 1, k + 1), at(ring, k + 1)];
            idx.extend([quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]]);
        }
    }
    (verts, idx)
}

/// How thick the beam is `age` seconds after it started, as a share of its full width: it bursts
/// out, throbs while it stands and thins away at the end.
pub fn swell(b: &SuperBeam, age: f32) -> f32 {
    let burst = (age / (b.time * 0.08)).clamp(0.0, 1.0);
    let end = ((b.time - age) / (b.time * 0.2)).clamp(0.0, 1.0);
    burst * end * (0.92 + 0.08 * (age * 40.0).sin())
}

/// How long before the strike the beam forks from the target to those who share its fate, seconds.
const LEAP: f32 = 0.4;

/// The forks `age` seconds after the beam started: how far they have come (0..1) and how strong
/// they are. They reach everybody in the moment of the strike, and fade soon after it.
pub fn fork(b: &SuperBeam, age: f32) -> Option<(f32, f32)> {
    let since = age - (b.hits_after - LEAP).max(0.0);
    let light = 1.0 - ((age - b.hits_after) / 0.7).clamp(0.0, 1.0);
    (since > 0.0 && light > 0.0).then(|| ((since / LEAP).min(1.0), light * swell(b, age).max(0.3)))
}

/// The beam from `from` to `to` (both relative to the eye): the wide pale one first, then the
/// bright one inside it.
pub fn beam(b: &SuperBeam, from: Vec3, to: Vec3, age: f32) -> (Vec<Vertex>, Vec<u16>) {
    let (mut v, mut i) = (Vec::new(), Vec::new());
    ribbons(&mut v, &mut i, [from, to], b.width * 0.5 * swell(b, age));
    (v, i)
}

/// Adds both ribbons of a beam between two points, the inner one `half` metres to each side.
pub fn ribbons(v: &mut Vec<Vertex>, i: &mut Vec<u16>, ends: [Vec3; 2], half: f32) {
    let aspect = PROFILE_COLUMNS as f32 / PROFILE_ROWS as f32;
    for (wide, light) in [(2.4, 80), (1.0, 255)] {
        push_bolt(v, i, ends, [half * wide; 2], aspect, [255, 255, 255, light]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::superweapon::tests::weapon;

    #[test]
    fn the_forks_arrive_with_the_strike_and_fade() {
        let b = weapon("stages: [{time: 1s}]\nbeam: {time: 3s, hits_after: 1s}\n").unwrap().beam;
        assert!(fork(&b, 0.5).is_none(), "not before the beam has reached its target");
        let (half, _) = fork(&b, 0.8).unwrap();
        assert!((half - 0.5).abs() < 0.01);
        let (reach, light) = fork(&b, 1.0).unwrap();
        assert!(reach > 0.999 && light > 0.9, "{reach} {light}");
        assert!(fork(&b, 1.4).unwrap().1 < light && fork(&b, 1.8).is_none());
    }

    #[test]
    fn the_disc_is_flat_round_and_whole() {
        let facing = Vec3::new(1.0, 2.0, -3.0).normalize();
        let (v, i) = disc(facing, 60.0, 2.0, Vec2::ZERO, [255, 200, 100, 200]);
        assert!(v.iter().all(|p| p.position.dot(facing).abs() < 1e-3 && p.position.length() < 60.01));
        assert!(i.iter().all(|k| (*k as usize) < v.len()));
        // The triangles together cover the circle, but for the slivers outside its straight edges.
        let area: f32 = i
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|k| v[k as usize].position);
                (b - a).cross(c - a).length() * 0.5
            })
            .sum();
        let circle = std::f32::consts::PI * 60.0 * 60.0;
        assert!((area / circle - 1.0).abs() < 0.01, "{area} of {circle}");
        assert_eq!(v[1 + SLICES * (RINGS - 1)].uv.length(), 2.0, "twice along the radius");
    }

    #[test]
    fn the_glow_follows_the_stages() {
        let g = weapon("stages: [{time: 30s}, {time: 60s, look: burning}, {time: 120s, look: sparking}]\n").unwrap();
        let at = |t: f32| glow(&g, t).unwrap();
        assert_eq!((at(10.0).look, at(10.0).light), (StageLook::None, 0.0));
        assert!(at(30.1).light < 0.1, "it comes up slowly");
        assert!(at(35.0).light > 0.6 && at(35.0).look == StageLook::Burning);
        assert!(at(89.0).light > at(35.0).light);
        assert!(at(90.1).light > 0.3 && at(90.1).look == StageLook::Sparking, "no dark moment between the two");
        assert_eq!((at(150.0).stage, at(150.0).heart), (2, 0.0));
        assert!(at(205.0).heart > 0.2 && at(209.0).heart > at(205.0).heart);
        assert!(glow(&g, 210.0).is_none());
    }

    #[test]
    fn the_beam_reaches_from_end_to_end_and_dies_away() {
        let g = weapon("stages: [{time: 1s}]\nbeam: {width: 40m, time: 3s}\n").unwrap();
        assert_eq!((swell(&g.beam, 0.0), swell(&g.beam, 3.0)), (0.0, 0.0));
        assert!(swell(&g.beam, 1.5) > 0.8);
        let (from, to) = (Vec3::new(-500.0, 0.0, -800.0), Vec3::new(4000.0, 0.0, -800.0));
        let (v, i) = beam(&g.beam, from, to, 1.5);
        let xs = |f: fn(f32, f32) -> f32, d: f32| v.iter().map(|p| p.position.x).fold(d, f);
        assert!(!i.is_empty() && xs(f32::min, 1e9) < -500.0 && xs(f32::max, -1e9) > 4000.0);
    }
}
