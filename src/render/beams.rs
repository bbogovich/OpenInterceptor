//! # Drawing beam weapons' bolts
//!
//! Turns a bolt in flight and its weapon's [`BeamLook`] into triangles. The method is the
//! original game's (flight README §18): a flat ribbon turned to face the eye, textured
//! across and along, plus a round cap facing the eye at each end, all *added* to the
//! picture so that where ribbon and cap overlap the bolt's head glows hottest.
//!
//! ```text
//!        rim  v = 0   ________________________________
//!   tail (thin)  <  __________ core, v = 0.5 __________  >  head (thick)
//!        rim  v = 1
//!                     u repeats along the bolt ──▶
//! ```
//!
//! The picture keeps its scale from the thick end to the thin one: the thin end shows only
//! the rows nearest the rims, so the pale core runs to a point towards the tail.
//!
//! ## Batches
//!
//! Every weapon has its own texture (one per animation frame), and a draw call uses one
//! texture. So each weapon keeps a list of meshes, one per frame, that are emptied and
//! refilled each game frame. `Vec::clear` keeps the memory, so nothing is allocated once
//! the first bolts have flown.

use super::gpu::MAX_CHUNK_INDICES;
use crate::content::beam_look::{paint_profile, BeamLook, Trail, PROFILE_COLUMNS, PROFILE_ROWS};
use crate::content::rules::{BeamClass, BeamId};
use crate::content::Content;
use glam::{Vec2, Vec3, Vec4};
use macroquad::prelude::{draw_mesh, FilterMode, Mesh, Texture2D, Vertex};

/// Triangles in a cap: enough to look round.
const CAP_SIDES: usize = 12;
/// Indices one bolt adds: four ribbon triangles and two caps.
const BOLT_INDICES: usize = 4 * 3 + 2 * CAP_SIDES * 3;
/// Seconds per animation frame when neither the rules nor the texture say (15 a second).
const DEFAULT_FRAME_TIME: f32 = 0.067;
/// The original draws a bolt thinner than this at both ends as a plain line (pixels of
/// its 480-row screen).
pub const LINE_BELOW_PX: f32 = 2.0;

/// One weapon's bolts on the GPU.
struct Slot {
    /// The look it was built from: a content reload that changes it rebuilds the slot.
    look: BeamLook,
    /// One mesh per animation frame, each with that frame's texture.
    meshes: Vec<Mesh>,
    frame_time: f32,
    /// The texture's width over its height.
    aspect: f32,
}

/// Every weapon's bolt textures and this frame's bolts.
#[derive(Default)]
pub struct BeamBatches {
    /// By [`BeamId`]; `None` until that weapon first fires.
    slots: Vec<Option<Slot>>,
}

impl BeamBatches {
    /// Adds one bolt. `tail` and `head` are relative to the eye; `age` picks the animation
    /// frame. A texture that cannot be loaded is reported once in `errors` and replaced by
    /// the painted one.
    #[allow(clippy::too_many_arguments)]
    pub fn push(
        &mut self,
        content: &Content,
        errors: &mut Vec<String>,
        id: BeamId,
        class: &BeamClass,
        tail: Vec3,
        head: Vec3,
        age: f32,
    ) {
        let k = id.0 as usize;
        if self.slots.len() <= k {
            self.slots.resize_with(k + 1, || None);
        }
        // Rebuilding is rare, so the clone of the look inside costs nothing per frame.
        if self.slots[k].as_ref().is_none_or(|s| s.look != class.look) {
            self.slots[k] = Some(Slot::new(content, errors, class));
        }
        let Some(slot) = &mut self.slots[k] else { return };
        let frame = frame_at(age, slot.frame_time, slot.meshes.len());
        let mesh = &mut slot.meshes[frame];
        if mesh.indices.len() + BOLT_INDICES > MAX_CHUNK_INDICES {
            return; // more bolts than one draw call holds: leave the rest out
        }
        let look = &class.look;
        let color = [255, 255, 255, (look.brightness * 255.0) as u8];
        let half = [look.tail_width * 0.5, look.head_width * 0.5];
        push_bolt(&mut mesh.vertices, &mut mesh.indices, [tail, head], half, slot.aspect, color);
    }

    /// Draws all bolts added since the last call and empties the batches. The caller has
    /// set the glow material (adding light, no depth writing).
    pub fn draw(&mut self) {
        for mesh in self.slots.iter_mut().flatten().flat_map(|s| s.meshes.iter_mut()) {
            if !mesh.indices.is_empty() {
                draw_mesh(mesh);
                mesh.vertices.clear();
                mesh.indices.clear();
            }
        }
    }
}

impl Slot {
    fn new(content: &Content, errors: &mut Vec<String>, class: &BeamClass) -> Slot {
        let look = class.look.clone();
        let mut frame_time = DEFAULT_FRAME_TIME;
        let mut textures = Vec::new();
        let mut aspect = PROFILE_COLUMNS as f32 / PROFILE_ROWS as f32;
        if let Some(t) = &look.texture {
            match content.load_beam_texture(&t.reference, class.pack, t.frames) {
                Ok((frames, own_time)) => {
                    frame_time = t.frame_time.or(own_time).unwrap_or(DEFAULT_FRAME_TIME);
                    if let Some(f) = frames.first() {
                        aspect = f.width as f32 / f.height as f32;
                    }
                    textures.extend(frames.iter().map(|f| upload(f.width, f.height, &f.rgba)));
                }
                Err(e) => errors.push(format!("beams.{}.look: {e}", class.id)),
            }
        }
        if textures.is_empty() {
            let rgba = paint_profile(look.core, look.edge);
            textures.push(upload(PROFILE_COLUMNS as u32, PROFILE_ROWS as u32, &rgba));
        }
        let meshes = textures
            .into_iter()
            .map(|t| Mesh { vertices: Vec::new(), indices: Vec::new(), texture: Some(t) })
            .collect();
        Slot { look, meshes, frame_time, aspect }
    }
}

/// Sends one frame to the GPU, repeating along the bolt.
fn upload(width: u32, height: u32, rgba: &[u8]) -> Texture2D {
    let t = Texture2D::from_rgba8(width as u16, height as u16, rgba);
    t.set_filter(FilterMode::Linear);
    super::set_repeat(&t);
    t
}

/// The animation frame showing `age` seconds in, of `count` frames in a loop.
fn frame_at(age: f32, frame_time: f32, count: usize) -> usize {
    (age.max(0.0) / frame_time.max(0.001)) as usize % count.max(1)
}

/// Pushes a bolt from `ends[0]` (tail) to `ends[1]` (head), both relative to the eye, with
/// half-widths `half` in metres. `aspect` is the texture's width over its height: the
/// texture repeats along the bolt so that its pixels are as long as they are wide.
pub fn push_bolt(
    verts: &mut Vec<Vertex>,
    idx: &mut Vec<u16>,
    ends: [Vec3; 2],
    half: [f32; 2],
    aspect: f32,
    color: [u8; 4],
) {
    // Work from the thick end `a` to the thin end `b`.
    let [(a, ra), (b, rb)] = if half[1] >= half[0] {
        [(ends[1], half[1]), (ends[0], half[0])]
    } else {
        [(ends[0], half[0]), (ends[1], half[1])]
    };
    if verts.len() + 8 + 2 * (CAP_SIDES + 1) > u16::MAX as usize || ra <= 0.0 {
        return;
    }
    let along = b - a;
    // The row the thin end's centre line shows (0.5 = the core, as at the thick end).
    let thin_core = 0.5 * rb / ra;
    // Across the bolt and across the line of sight. Looking exactly along the bolt there
    // is no such direction and no ribbon to see, only the caps.
    let side = along.cross(a).normalize_or_zero();
    if side != Vec3::ZERO {
        let u = along.length() / (2.0 * ra * aspect.max(1e-3));
        let base = verts.len() as u16;
        // Two halves, because the core row differs between the two ends.
        for (p, uv) in [
            (a + side * ra, Vec2::new(0.0, 0.0)),
            (b + side * rb, Vec2::new(u, 0.0)),
            (b, Vec2::new(u, thin_core)),
            (a, Vec2::new(0.0, 0.5)),
            (a, Vec2::new(0.0, 0.5)),
            (b, Vec2::new(u, 1.0 - thin_core)),
            (b - side * rb, Vec2::new(u, 1.0)),
            (a - side * ra, Vec2::new(0.0, 1.0)),
        ] {
            verts.push(Vertex { position: p, uv, color, normal: Vec4::ZERO });
        }
        for q in [base, base + 4] {
            idx.extend_from_slice(&[q, q + 1, q + 2, q, q + 2, q + 3]);
        }
    }
    push_cap(verts, idx, a, ra, side, 0.5, aspect, color);
    push_cap(verts, idx, b, rb, side, thin_core, aspect, color);
}

/// Pushes a disc of radius `r` at `p` facing the eye: the rim row of the texture round its
/// edge, the row `core` at its centre.
#[allow(clippy::too_many_arguments)]
fn push_cap(
    verts: &mut Vec<Vertex>,
    idx: &mut Vec<u16>,
    p: Vec3,
    r: f32,
    side: Vec3,
    core: f32,
    aspect: f32,
    color: [u8; 4],
) {
    let view = p.normalize_or(Vec3::NEG_Z);
    let y = if side == Vec3::ZERO { view.any_orthonormal_vector() } else { side };
    let x = y.cross(view);
    // A square of the texture, half as wide as it is high, is folded round the disc.
    let u = 0.5 / aspect.max(1e-3);
    let base = verts.len() as u16;
    verts.push(Vertex { position: p, uv: Vec2::new(u * 0.5, core), color, normal: Vec4::ZERO });
    for k in 0..CAP_SIDES {
        let (s, c) = (k as f32 / CAP_SIDES as f32 * std::f32::consts::TAU).sin_cos();
        // Zigzag along u, so the picture meets itself without a seam.
        let uv = Vec2::new(if k % 2 == 0 { u } else { 0.0 }, 0.0);
        verts.push(Vertex { position: p + (y * c + x * s) * r, uv, color, normal: Vec4::ZERO });
    }
    let n = CAP_SIDES as u16;
    for k in 0..n {
        idx.extend_from_slice(&[base, base + 1 + k, base + 1 + (k + 1) % n]);
    }
}

/// The specks of a bolt's trail that are alive now: calls `each(position, t)` with `t`
/// from 0 (just shed) to 1 (gone).
///
/// Nothing is stored. Speck number `n` leaves the tail `n / rate` seconds after the shot,
/// and its place is worked out from the bolt's straight path and a hash of `n`, so the
/// same speck is found in the same place in every frame.
pub fn trail_specks(
    trail: &Trail,
    look: &BeamLook,
    bolt: &crate::sim::Bolt,
    back: Vec3,
    mut each: impl FnMut(Vec3, f32),
) {
    let first = ((bolt.age - trail.life).max(0.0) * trail.rate).ceil() as u32;
    let last = (bolt.age * trail.rate) as u32;
    for n in first..=last {
        let shed = n as f32 / trail.rate;
        let age = bolt.age - shed;
        if !(0.0..trail.life).contains(&age) {
            continue;
        }
        let head = bolt.position - bolt.velocity * age;
        let tail = head + back * look.length_at(shed, bolt.muzzle_speed);
        // Three values in -1..1 from the speck's number.
        let j = |axis: u32| {
            let h = (n * 3 + axis).wrapping_mul(2_654_435_761).rotate_left(13).wrapping_mul(1_597_334_677);
            (h >> 8) as f32 / (1u32 << 23) as f32 - 1.0
        };
        each(tail + Vec3::new(j(0), j(1), j(2)) * trail.spread, age / trail.life);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::beam_look::Fade;

    fn bolt(ends: [Vec3; 2], half: [f32; 2]) -> (Vec<Vertex>, Vec<u16>) {
        let (mut v, mut i) = (Vec::new(), Vec::new());
        push_bolt(&mut v, &mut i, ends, half, 0.5, [255; 4]);
        (v, i)
    }

    #[test]
    fn a_ribbon_faces_the_eye_and_keeps_the_textures_scale() {
        let (tail, head) = (Vec3::new(2.0, -1.0, -10.0), Vec3::new(2.0, -1.0, -110.0));
        let (v, i) = bolt([tail, head], [0.2, 0.5]);
        assert_eq!(i.len(), BOLT_INDICES);
        assert!(i.iter().all(|&k| (k as usize) < v.len()));
        // The thick end (the head) comes first: from rim to rim it is 1 m, square to both
        // the bolt and the line of sight.
        let across = v[0].position - v[7].position;
        assert!((across.length() - 1.0).abs() < 1e-4);
        assert!(across.dot(head - tail).abs() < 1e-2 && across.dot(head).abs() < 1e-2);
        assert!(((v[1].position - v[6].position).length() - 0.4).abs() < 1e-4, "the tail is 0.4 m");
        // One copy of a picture half as wide as high covers 0.5 m of a 1 m thick bolt.
        assert!((v[1].uv.x - 200.0).abs() < 1e-2);
        // The core row is at the head's centre; the tail's centre shows a row near the rim.
        assert_eq!((v[3].uv.y, v[2].uv.y, v[5].uv.y), (0.5, 0.2, 0.8));
    }

    #[test]
    fn caps_are_round_and_face_the_eye() {
        let head = Vec3::new(0.0, 3.0, -50.0);
        let (v, _) = bolt([Vec3::new(0.0, 0.0, -10.0), head], [0.2, 0.5]);
        let cap = &v[8..8 + CAP_SIDES + 1];
        assert_eq!((cap[0].position, cap[0].uv.y), (head, 0.5));
        for p in &cap[1..] {
            let d = p.position - head;
            assert!((d.length() - 0.5).abs() < 1e-4 && d.dot(head.normalize()).abs() < 1e-4);
            assert_eq!(p.uv.y, 0.0, "the rim row");
        }
    }

    #[test]
    fn a_bolt_seen_end_on_is_two_discs() {
        let (v, i) = bolt([Vec3::new(0.0, 0.0, -10.0), Vec3::new(0.0, 0.0, -50.0)], [0.2, 0.5]);
        assert_eq!(v.len(), 2 * (CAP_SIDES + 1));
        assert_eq!(i.len(), 2 * CAP_SIDES * 3);
        assert!(v.iter().all(|x| x.position.is_finite()));
        // At the eye itself nothing breaks either.
        let (v, _) = bolt([Vec3::ZERO, Vec3::ZERO], [0.2, 0.5]);
        assert!(v.iter().all(|x| x.position.is_finite()));
    }

    #[test]
    fn frames_loop() {
        assert_eq!([0.0, 0.05, 0.1, 0.15, 0.2].map(|t| frame_at(t + 0.001, 0.05, 3)), [0, 1, 2, 0, 1]);
        assert_eq!(frame_at(9.0, 0.05, 1), 0);
        assert_eq!(frame_at(-1.0, 0.0, 0), 0);
    }

    #[test]
    fn trail_specks_stay_where_they_were_shed() {
        let mut w = crate::sim::test_support::world();
        let f = w.rules.ship_id("fighter").unwrap();
        let me = w.spawn(
            f,
            crate::content::rules::FactionId(0),
            "x",
            Vec3::ZERO,
            glam::Quat::IDENTITY,
            crate::sim::Pilot::External,
        );
        w.get_mut(me).unwrap().controls.fire_beams = true;
        w.step();
        let mut b = w.bolts[0].clone();
        let look = w.rules.beam(b.beam).look.clone();
        let color = Fade { from: [1.0; 3], to: [0.0; 3] };
        let trail = Trail { rate: 100.0, life: 0.1, spread: 0.5, size: 0.2, color };
        let start = b.position - b.velocity * b.age;
        let at = |b: &crate::sim::Bolt| {
            let mut out = Vec::new();
            trail_specks(&trail, &look, b, -b.velocity.normalize(), |p, t| out.push((p, t)));
            out
        };
        b.age = 1.0;
        b.position = start + b.velocity;
        let now = at(&b);
        assert!((9..=11).contains(&now.len()), "a tenth of a second's worth: {}", now.len());
        b.age = 1.0 + 1.0 / 60.0;
        b.position = start + b.velocity * b.age;
        let later = at(&b);
        // Every speck still alive is where it was, and older.
        let kept = later.iter().filter(|(p, _)| now.iter().any(|(q, _)| p.distance(*q) < 0.01)).count();
        assert!(kept >= 7, "{kept} of {} specks stayed put", later.len());
        assert!(now.iter().all(|(_, t)| (0.0..1.0).contains(t)));
    }
}
