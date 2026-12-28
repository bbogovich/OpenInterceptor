//! # Electric arcs round a disabled craft
//!
//! A disabled craft is drawn twice (`flight: {disabled: {effect: …}}`): once as it is, and once
//! more a little larger, with a picture of lightning on black over it that is *added* to what is
//! there. Black adds nothing, so only the arcs show. Many times a second the picture jumps to
//! another place and another brightness, so that arcs seem to break out here and there.
//!
//! The larger one is a picture only: the simulation knows nothing of it. Shots, collisions, the
//! radar and the map deal with the craft itself.
//!
//! The craft's own texture coordinates would not do, since many of its parts have none. So each
//! vertex gets coordinates from **where it is** on the craft, once ([`Shell::new`]); every frame
//! only shifts them ([`Shell::strike`]).

use super::gpu::GpuLod;
use glam::{Vec2, Vec3};
use macroquad::prelude::{Mesh, Texture2D};

/// How often the arcs change, times a second.
const STRIKES: f32 = 14.0;

/// Where on the lightning picture the point `at` of a craft lies: the craft seen at a slant, so
/// that neither its sides nor its top and bottom are smeared. `scale` = repeats a metre.
pub fn lay(at: Vec3, scale: f32) -> Vec2 {
    Vec2::new(at.x + at.y * 0.7, at.z + at.y * 0.5) * scale
}

/// A number from 0 to 1 that looks random, the same for the same `n` and `salt`.
fn noise(n: u32, salt: u32) -> f32 {
    // (Rust: `wrapping_mul` lets the product overflow on purpose; `*` would panic in debug.)
    let mut x = n.wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA77);
    x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
    (x ^ (x >> 12)) as f32 / u32::MAX as f32
}

/// What the arcs of craft number `ship` do at `time`: where on the picture they are, and how
/// bright, 0..1. Now and then all but nothing: it is the gaps that make it look like sparks.
pub fn strike(time: f32, ship: u32) -> (Vec2, f32) {
    let n = (time * STRIKES) as u32;
    let light = noise(n, ship * 4 + 3);
    let light = if light < 0.2 { 0.12 } else { 0.35 + 0.65 * light };
    (Vec2::new(noise(n, ship * 4 + 1), noise(n, ship * 4 + 2)), light)
}

/// What the fire over craft number `ship` does at `time`: it creeps along the hull without a
/// jump, and flickers between half and full light.
pub fn burn(time: f32, ship: u32) -> (Vec2, f32) {
    let start = Vec2::new(noise(1, ship), noise(2, ship));
    // Two slow waves of different length never look like a pattern.
    let own = ship as f32 * 1.7;
    let light = 0.75 + 0.15 * (time * 11.0 + own).sin() + 0.1 * (time * 27.0 + own).sin();
    (start + Vec2::new((time * 0.6 + own).sin() * 0.06, time * 0.32).fract(), light)
}

/// The larger copy of one level of detail of a model.
pub struct Shell {
    pub meshes: Vec<Mesh>,
    /// Each mesh's coordinates before they are shifted.
    laid: Vec<Vec<Vec2>>,
}

impl Shell {
    pub fn new(lod: &GpuLod, picture: &Texture2D, scale: f32) -> Shell {
        let mut out = Shell { meshes: Vec::new(), laid: Vec::new() };
        // Overlay faces (markings a hand's breadth above the hull) would only double the arcs.
        for (m, _) in lod.meshes.iter().zip(&lod.overlay).filter(|(_, overlay)| !**overlay) {
            out.laid.push(m.vertices.iter().map(|v| lay(v.position, scale)).collect());
            out.meshes.push(Mesh {
                vertices: m.vertices.clone(),
                indices: m.indices.clone(),
                texture: Some(picture.clone()),
            });
        }
        out
    }

    /// Shifts the picture to `at` and colours it.
    pub fn strike(&mut self, at: Vec2, color: [u8; 4]) {
        for (mesh, laid) in self.meshes.iter_mut().zip(&self.laid) {
            for (v, uv) in mesh.vertices.iter_mut().zip(laid) {
                v.uv = *uv + at;
                v.color = color;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arcs_jump_about_and_flicker() {
        let seen: Vec<(Vec2, f32)> = (0..40).map(|k| strike(k as f32 / STRIKES + 0.001, 3)).collect();
        assert!(seen.windows(2).filter(|w| w[0].0.distance(w[1].0) > 0.05).count() > 30);
        assert!(seen.iter().all(|(at, l)| (0.0..=1.0).contains(&at.x) && (0.1..=1.0).contains(l)));
        assert!(seen.iter().any(|(_, l)| *l < 0.2) && seen.iter().any(|(_, l)| *l > 0.7));
        // Between two strikes nothing changes, and two craft do not spark in step.
        assert_eq!(strike(1.001, 3), strike(1.002, 3));
        assert_ne!(strike(1.001, 3), strike(1.001, 4));
    }

    #[test]
    fn every_side_of_a_craft_gets_some_of_the_picture() {
        // Along each axis the coordinates change: no side shows one stretched pixel.
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            assert!(lay(axis, 1.0).distance(lay(Vec3::ZERO, 1.0)) > 0.5);
        }
    }
}
