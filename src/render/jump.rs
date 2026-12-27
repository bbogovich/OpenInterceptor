//! # The lightning inside a jump point
//!
//! A jump point ([`crate::sim::jump`]) cannot be seen from outside. From inside, the craft is
//! surrounded by shells of lightning: spheres with one tiling picture on them, which slides,
//! swirls and bends as time goes by. The inner shells are passed on the way out, so the
//! lightning goes by the canopy.
//!
//! The spheres are made anew each frame from a fixed grid of points. That is only a few hundred
//! of them, and only while the eye is inside, so it costs next to nothing.

use macroquad::prelude::{Mesh, Texture2D, Vec2, Vec3, Vec4, Vertex};

/// Points round and from pole to pole.
const ROUND: usize = 32;
const DOWN: usize = 16;
/// The shells: their size as a share of the jump point's, how the picture slides over them
/// (repeats a second), and how bright they are.
const SHELLS: [(f32, Vec2, f32); 3] =
    [(0.98, Vec2::new(0.05, 0.02), 0.75), (0.66, Vec2::new(-0.09, 0.05), 0.55), (0.36, Vec2::new(0.14, -0.08), 0.4)];

/// How strongly the lightning shows to an eye `depth` metres inside a jump point of `radius`:
/// it comes up over the outer eighth.
pub fn strength(depth: f32, radius: f32) -> f32 {
    let x = (depth / (radius * 0.12)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The shells round `middle` (relative to the eye), `time` seconds into the battle.
pub fn shells(middle: Vec3, radius: f32, color: [f32; 3], light: f32, time: f32, picture: &Texture2D) -> Vec<Mesh> {
    let one = |&(size, slide, bright): &(f32, Vec2, f32)| {
        let r = radius * size;
        let mut vertices = Vec::with_capacity((ROUND + 1) * (DOWN + 1));
        let mut indices: Vec<u16> = Vec::with_capacity(ROUND * DOWN * 6);
        // It flickers, each shell in its own time.
        let flicker = 0.75 + 0.25 * (time * (9.0 + 7.0 * size)).sin() * (time * 3.7 + size * 20.0).cos();
        for j in 0..=DOWN {
            let down = j as f32 / DOWN as f32;
            let lat = (down - 0.5) * std::f32::consts::PI;
            for i in 0..=ROUND {
                let round = i as f32 / ROUND as f32;
                let lon = round * std::f32::consts::TAU;
                let at = Vec3::new(lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin());
                // The picture 5 times round and 2 from pole to pole, sheared into a swirl and
                // bent by two slow waves. (`lon` in whole periods only, so that the seam fits.)
                let bend = 0.10 * (lon * 3.0 + time * 1.3).sin() + 0.07 * (lat * 5.0 - time * 1.9).cos();
                let uv = Vec2::new(round * 5.0 + down * 1.6 + bend, down * 2.0 + bend * 0.8) + slide * time;
                // It fades towards the poles, where the picture is squeezed together.
                let a = light * bright * flicker * lat.cos().max(0.0).sqrt();
                let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
                let color = [c(color[0]), c(color[1]), c(color[2]), c(a)];
                vertices.push(Vertex { position: middle + at * r, uv, color, normal: Vec4::ZERO });
            }
        }
        let row = ROUND as u16 + 1;
        for j in 0..DOWN as u16 {
            for i in 0..ROUND as u16 {
                let k = j * row + i;
                indices.extend_from_slice(&[k, k + 1, k + row, k + 1, k + row + 1, k + row]);
            }
        }
        // (A texture handle is only a number: cloning it copies no picture.)
        Mesh { vertices, indices, texture: Some(picture.clone()) }
    };
    SHELLS.iter().map(one).collect()
}

// Checked while compiling: a shell has to fit one draw call.
const _: () = assert!(ROUND * DOWN * 6 <= super::gpu::MAX_CHUNK_INDICES);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lightning_comes_up_inside_the_edge() {
        assert_eq!(strength(-10.0, 800.0), 0.0);
        assert_eq!(strength(0.0, 800.0), 0.0);
        assert!(strength(40.0, 800.0) > 0.1 && strength(40.0, 800.0) < 0.9);
        assert_eq!(strength(400.0, 800.0), 1.0);
    }
}
