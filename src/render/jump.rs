//! # The lightning inside a jump point
//!
//! A jump point ([`crate::sim::jump`]) cannot be seen from outside. From inside, the craft is
//! surrounded by shells of lightning: spheres with one tiling picture on them, which slides,
//! swirls and bends as time goes by. The inner shells are passed on the way out, so the
//! lightning goes by the canopy.
//!
//! When somebody is about to come out of it, it opens for all to see: the same shells from outside,
//! growing and shrinking with the jump point's own size, and a lens flare as it opens and as it is
//! gone ([`flare`]).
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

/// One spot of light of a lens flare: where (relative to the eye), its half size across and
/// upwards, its colour and brightness.
pub type Spot = (Vec3, Vec2, [f32; 3], f32);

/// How large a flare of something `radius` metres large looks at `depth` metres, as a share of that
/// distance: smaller and smaller the farther off it is, but never less than a small star, and
/// not so large close by that it blinds.
pub fn flare_share(radius: f32, depth: f32) -> f32 {
    (0.01 + radius * 0.9 / depth).min(0.09)
}

/// The lens flare of a flash `light` strong at `at`, for an eye that looks along `forward`: the
/// flash itself, a streak across it, and ghosts on the line through the middle of the picture,
/// as in a camera's lenses. Nothing behind the eye.
pub fn flare(at: Vec3, forward: Vec3, radius: f32, color: [f32; 3], light: f32) -> Vec<Spot> {
    flare_of(at, forward, flare_share(radius, at.dot(forward).max(1.0)), color, light)
}

/// [`flare`] with the size of the flash itself given, as a share of its distance.
pub fn flare_of(at: Vec3, forward: Vec3, share: f32, color: [f32; 3], light: f32) -> Vec<Spot> {
    let depth = at.dot(forward);
    if light <= 0.0 || depth <= 1.0 {
        return Vec::new();
    }
    let middle = forward * depth;
    let warm = color.map(|c| 0.5 + 0.5 * c);
    let size = depth * share * (0.5 + 0.5 * light);
    let ghost = |along: f32, share: f32, tint: [f32; 3], bright: f32| {
        (at + (middle - at) * along, Vec2::splat(depth * share), tint, bright * light)
    };
    vec![
        (at, Vec2::splat(size * 3.0), color, light),
        (at, Vec2::splat(size * 1.2), [1.0; 3], light),
        (at, Vec2::new(size * 9.0, size * 0.22), warm, light),
        (at, Vec2::new(size * 0.16, size * 3.0), warm, light * 0.7),
        ghost(0.55, 0.025, [0.5, 0.8, 1.0], 0.35),
        ghost(1.25, 0.045, color, 0.25),
        ghost(1.6, 0.02, [1.0, 0.8, 0.5], 0.35),
        ghost(2.0, 0.075, [0.6, 0.5, 1.0], 0.18),
    ]
}

// Checked while compiling: a shell has to fit one draw call.
const _: () = assert!(ROUND * DOWN * 6 <= super::gpu::MAX_CHUNK_INDICES);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flare_lies_on_the_line_through_the_middle() {
        let (at, forward) = (Vec3::new(300.0, 0.0, -1000.0), Vec3::NEG_Z);
        let spots = flare(at, forward, 800.0, [0.7, 0.3, 1.0], 1.0);
        assert!(spots.iter().all(|s| s.0.y == 0.0 && (s.0.z + 1000.0).abs() < 0.01));
        assert!(spots.last().unwrap().0.x < -299.0, "the last ghost is on the other side");
        assert!(flare(at, Vec3::Z, 800.0, [1.0; 3], 1.0).is_empty(), "behind the eye");
        assert!(flare(at, forward, 800.0, [1.0; 3], 0.0).is_empty());
    }

    #[test]
    fn the_lightning_comes_up_inside_the_edge() {
        assert_eq!(strength(-10.0, 800.0), 0.0);
        assert_eq!(strength(0.0, 800.0), 0.0);
        assert!(strength(40.0, 800.0) > 0.1 && strength(40.0, 800.0) < 0.9);
        assert_eq!(strength(400.0, 800.0), 1.0);
    }

    #[test]
    fn a_flare_shrinks_with_distance_but_never_vanishes() {
        let sizes: Vec<f32> = [500.0, 1000.0, 3000.0, 10_000.0, 30_000.0].map(|d| flare_share(40.0, d)).to_vec();
        assert!(sizes.windows(2).all(|w| w[1] < w[0]), "{sizes:?}");
        assert!(sizes[4] > 0.01, "still a small star at the edge of the arena");
        assert_eq!(flare_share(40.0, 20.0), 0.09);
    }
}
