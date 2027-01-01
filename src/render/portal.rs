//! # How a hyperspace portal looks
//!
//! A portal ([`crate::sim::portal`]) is a funnel of light that runs through the rings holding it:
//! two cones, one inside the other, with a tiling picture that swirls round them and is drawn
//! towards the narrow end. With a ring lost the picture is that of a disabled craft's arcs, with
//! two that of a broken one's fire ([`super::arcs`]): what the player has learnt to read on a ship
//! is read here too. When it collapses it is sucked into its narrow end within half a second, under
//! a lens flare that fills much of the view.
//!
//! This module holds the shapes and the numbers; [`super::Renderer::draw_portals`] draws. Like all
//! light here it is *added* to what is behind it, is seen from inside and outside, and stops nothing.

use crate::content::portal::Portal;
use crate::content::superweapon::StageLook;
use glam::{Vec2, Vec3, Vec4};
use macroquad::models::Vertex;

/// Points round the cone and from end to end.
const ROUND: usize = 48;
const ALONG: usize = 14;

/// How long the funnel takes to vanish once it collapses, seconds.
const SUCKED_IN: f32 = 0.5;

/// The cones: their size as a share of the funnel's, and how bright they are.
pub const CONES: [(f32, f32); 2] = [(1.0, 0.9), (0.72, 0.6)];

/// How the picture lies on a cone: how often it repeats round it and along it, how far it is
/// twisted from one end to the other (in whole repeats round), and how it has moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lay {
    pub round: f32,
    pub along: f32,
    pub twist: f32,
    pub shift: Vec2,
}

/// How the picture of `look` lies on cone number `k` at `time`, and how bright it is, 0..1.
pub fn lay(look: StageLook, k: usize, time: f32) -> (Lay, f32) {
    // The inner cone turns faster, so that the two never show one pattern.
    let fast = 1.0 + 0.6 * k as f32;
    match look {
        StageLook::None => {
            let breath = 0.85 + 0.15 * (time * 1.7 + k as f32 * 2.0).sin();
            (Lay { round: 6.0, along: 2.0, twist: 2.5, shift: Vec2::new(0.10, -0.35) * time * fast }, breath)
        }
        StageLook::Sparking => {
            let (shift, light) = super::arcs::strike(time, 31 + k as u32);
            (Lay { round: 5.0, along: 2.0, twist: 1.0, shift }, light)
        }
        StageLook::Burning => {
            let (shift, light) = super::arcs::burn(time, 31 + k as u32);
            (Lay { round: 5.0, along: 2.0, twist: 0.5, shift }, light)
        }
    }
}

/// One cone of portal `p`, `size` of its full width, in the model's own space. It fades in at the
/// mouth, so that it has no hard edge there, and grows brighter towards the narrow end.
pub fn cone(p: &Portal, size: f32, lay: Lay, color: [u8; 4]) -> (Vec<Vertex>, Vec<u16>) {
    let axis = (p.tail.0 - p.mouth.0).normalize_or(Vec3::Z);
    let (x, y) = axis.any_orthonormal_pair();
    let mut vertices = Vec::with_capacity((ROUND + 1) * (ALONG + 1));
    for j in 0..=ALONG {
        let t = j as f32 / ALONG as f32;
        let middle = p.mouth.0.lerp(p.tail.0, t);
        let radius = (p.mouth.1 + (p.tail.1 - p.mouth.1) * t) * size;
        let light = (t * 5.0).min(1.0) * (0.55 + 0.45 * t);
        for i in 0..=ROUND {
            let round = i as f32 / ROUND as f32;
            let out = Vec2::from_angle(round * std::f32::consts::TAU);
            vertices.push(Vertex {
                position: middle + (x * out.x + y * out.y) * radius,
                uv: Vec2::new(round * lay.round + t * lay.twist, t * lay.along) + lay.shift,
                color: [color[0], color[1], color[2], (color[3] as f32 * light) as u8],
                normal: Vec4::ZERO,
            });
        }
    }
    let row = ROUND as u16 + 1;
    let mut indices = Vec::with_capacity(ROUND * ALONG * 6);
    for j in 0..ALONG as u16 {
        for i in 0..ROUND as u16 {
            let k = j * row + i;
            indices.extend([k, k + 1, k + row, k + 1, k + row + 1, k + row]);
        }
    }
    (vertices, indices)
}

/// How wide the funnel still is `age` seconds after it has collapsed, 1..0.
pub fn left(age: f32) -> f32 {
    let t = (age / SUCKED_IN).clamp(0.0, 1.0);
    1.0 - t * t
}

/// How bright the flash is `age` seconds after the collapse, when it lasts `time`: it bursts out at
/// once, stands for a moment and sinks away.
pub fn flash(age: f32, time: f32) -> f32 {
    if !(0.0..time).contains(&age) {
        return 0.0;
    }
    let rise = (age / (time * 0.05)).min(1.0);
    let sink = ((time - age) / (time * 0.75)).min(1.0);
    rise * sink * sink
}

// Checked while compiling: a cone has to fit one draw call.
const _: () = assert!(ROUND * ALONG * 6 <= super::gpu::MAX_CHUNK_INDICES);

#[cfg(test)]
mod tests {
    use super::*;

    fn portal() -> Portal {
        let text = "rings: [r]\nmouth: {radius: 300m}\ntail: {at: [0, 0, 400], radius: 20m}\n";
        crate::content::portal::tests::portal(text).unwrap()
    }

    #[test]
    fn the_cone_runs_from_mouth_to_tail() {
        let (v, i) = cone(&portal(), 1.0, lay(StageLook::None, 0, 0.0).0, [255; 4]);
        let wide = |v: &Vertex| Vec2::new(v.position.x, v.position.y).length();
        let (first, last) = (&v[0], &v[v.len() - 1]);
        assert!((wide(first) - 300.0).abs() < 0.01 && first.position.z == 0.0);
        assert!((wide(last) - 20.0).abs() < 0.01 && (last.position.z - 400.0).abs() < 0.01);
        assert!(first.color[3] == 0 && last.color[3] == 255, "it fades in at the mouth");
        assert!(i.iter().all(|k| (*k as usize) < v.len()));
    }

    #[test]
    fn the_picture_meets_itself_at_the_seam() {
        for look in [StageLook::None, StageLook::Sparking, StageLook::Burning] {
            let (l, light) = lay(look, 1, 12.3);
            assert!(l.round.fract() == 0.0 && (0.0..=1.0).contains(&light), "{look:?}");
        }
    }

    #[test]
    fn the_collapse_flashes_and_is_over() {
        assert!((left(0.0), left(0.5)) == (1.0, 0.0) && left(0.25) > 0.5);
        assert!(flash(0.3, 3.0) > 0.95 && flash(0.0, 3.0) == 0.0);
        assert!(flash(2.0, 3.0) < 0.3 && flash(3.0, 3.0) == 0.0 && flash(-1.0, 3.0) == 0.0);
    }
}
