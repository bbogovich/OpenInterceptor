//! # Rendering
//!
//! Draws one frame of the 3D scene with macroquad. Everything here *reads* the
//! simulation; nothing writes to it.
//!
//! ## Frame structure
//!
//! ```text
//! clear ─▶ sky pass (stars, sun; no depth) ─▶ solid pass (ships, stations, debris;
//!          lit shader, depth test) ─▶ glow pass (engines, bolts, missiles, explosions;
//!          additive blending, depth test but no depth write)
//! ```
//!
//! The HUD is drawn afterwards in 2D by [`crate::hud`].
//!
//! ## Materials (shaders)
//!
//! A *material* is a shader program plus GPU state (blending, depth). We use three:
//!
//! - **lit** — textured, vertex-coloured, with one directional light (the sun) plus
//!   ambient. Normals come in through macroquad's spare `normal` vertex attribute, and
//!   its unused fourth component carries the face's *overlay layer* (see below).
//!   Back faces are culled: models are one-sided, as in the original game.
//! - **sky** — unlit, ignores and does not write depth, so stars sit behind everything.
//! - **glow** — additive (`src + dst`): overlapping glows brighten like real light.
//!
//! ## Overlay layers and the depth bias
//!
//! Two faces in exactly the same plane get the same depth values, so the depth test
//! picks a winner almost at random, pixel by pixel and frame by frame: "z-fighting",
//! seen as flicker. [`crate::model::assign_overlay_layers`] numbers the faces that lie
//! on top of others; the lit vertex shader moves each layer a fixed, tiny step towards
//! the camera *in depth only* (`gl_Position.z`), so the picture does not shift but the
//! decal reliably wins. The step ([`LAYER_DEPTH_BIAS`]) is about 32 steps of a 24-bit
//! depth buffer — the same idea as OpenGL's `glPolygonOffset`, done per vertex because
//! a whole model is drawn in one call.
//!
//! ## Texture addressing
//!
//! Original models use texture coordinates outside 0..1 to *tile* a texture across a
//! large face. Model textures are therefore set to repeat (wrap) rather than macroquad's
//! default clamp, which would smear the edge pixels across the face instead.
//!
//! ## Allocation discipline
//!
//! The glow and sky geometry is rebuilt every frame into `Vec`s owned by the renderer
//! and cleared with `clear()` — which keeps their capacity — so after the first frame
//! no memory is allocated for them.

pub mod arcs;
pub mod beams;
pub mod camera;
pub mod effects;
pub mod gpu;
pub mod jump;
pub mod jump_out;
pub mod portal;
pub mod starfield;
pub mod superweapon;
pub mod terrain;

use crate::content::Content;
use crate::sim::{ShipId, World};
use camera::SpaceCamera;
use effects::{explosion_curve, Effects};
use glam::{Quat, Vec2, Vec3};
use gpu::{GpuModel, ModelCache};
use macroquad::miniquad::{
    BlendFactor, BlendState, BlendValue, Comparison, CullFace, Equation, FrontFaceOrder, PipelineParams, TextureWrap,
    UniformType,
};
use macroquad::prelude::*;
use std::rc::Rc;
use std::sync::Arc;

const LIT_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying mediump vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec4 SunDirection;
// rgb = light added; w = how much of the model has faded away, 0..1.
uniform vec4 Tint;
varying mediump float gone;
// x = ambient, y = sun, z = rim, w = gamma (see `Lighting` and `Renderer::brightness`).
// Fog: x = the distance at which things have faded fully into the fog (0 = no fog). Only
// the vertex shader reads it: distances reach tens of kilometres, beyond what mediump
// (the fragment shader's precision) can hold, so the fade is computed here.
uniform vec4 FogDistance;
varying mediump float fog;
// A plane (from the eye): only what lies on its positive side is drawn. All zero: everything.
uniform vec4 Cut;
varying mediump float side;
// Declared `mediump` in both shaders: GLSL ES requires a uniform shared by the vertex
// and fragment shaders to have the same precision, or the program fails to link (the
// vertex shader's default is highp, the fragment shader's is set to mediump below).
uniform mediump vec4 Light;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    // Overlay layer (normal.w) pulls the face towards the camera in depth only.
    // Multiplying by w keeps the shift constant after the perspective divide.
    gl_Position.z -= normal.w * LAYER_BIAS * gl_Position.w;
    // w = 0 transforms a direction (rotation only, no translation).
    vec3 n = normalize((Model * vec4(normal.xyz, 0.0)).xyz);
    float diffuse = max(dot(n, SunDirection.xyz), 0.0);
    // Rim light: the Model matrix places the vertex relative to the camera, so its
    // position is also the view ray. Faces seen edge-on (normal across the ray) get
    // the most rim, which outlines a dark hull against black space.
    vec3 ray = normalize((Model * vec4(position, 1.0)).xyz);
    float edge = 1.0 - abs(dot(n, ray));
    float light = Light.x + Light.y * diffuse + Light.z * edge * edge * edge;
    color = vec4(color0.rgb / 255.0 * light + Tint.rgb, color0.a / 255.0);
    float d = length((Model * vec4(position, 1.0)).xyz);
    fog = FogDistance.x > 0.0 ? clamp(d / FogDistance.x, 0.0, 1.0) : 0.0;
    fog = fog * fog;
    uv = texcoord;
    gone = Tint.w;
    side = dot(Cut, Model * vec4(position, 1.0));
}"#;

const LIT_FRAGMENT: &str = r#"#version 100
precision mediump float;
varying mediump vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
uniform mediump vec4 Light;
// The fog's colour (fragment shader only; see FogDistance in the vertex shader).
uniform mediump vec4 FogColor;
varying mediump float fog;
varying mediump float gone;
varying mediump float side;
void main() {
    if (side < 0.0) discard;
    // Fading by leaving out dots in a fine pattern: unlike blending it needs no order of
    // drawing, and the far side of the model never shines through. Without fading nothing is
    // left out.
    // Each dot of a 4 by 4 square has a level of its own, 0..15, neighbours far apart.
    vec2 at = mod(floor(gl_FragCoord.xy), 4.0);
    vec2 mixed = mod(at * 2.0 + floor(at * 0.5), 4.0); // 0 1 2 3 becomes 0 2 1 3
    float level = 4.0 * mod(mixed.x + mixed.y, 4.0) + mixed.y;
    if (gone * 16.0 > level + 0.5) discard;
    vec4 c = color * texture2D(Texture, uv);
    c.rgb = mix(c.rgb, FogColor.rgb, fog);
    // Gamma (Light.w = 1 / brightness): below 1 lifts dark tones more than bright ones,
    // so shadowed hulls become visible without washing out lit faces.
    gl_FragColor = vec4(pow(c.rgb, vec3(Light.w)), c.a);
}"#;

const PLAIN_VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying highp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    color = color0 / 255.0;
    uv = texcoord;
}"#;

const PLAIN_FRAGMENT: &str = r#"#version 100
// A bolt's texture repeats hundreds of times along it, more than `lowp` (which holds only
// -2..2) or `mediump` can address finely; use the best this GPU's fragment shaders have.
#ifdef GL_FRAGMENT_PRECISION_HIGH
varying highp vec2 uv;
#else
varying mediump vec2 uv;
#endif
varying lowp vec4 color;
uniform sampler2D Texture;
void main() {
    gl_FragColor = color * texture2D(Texture, uv);
}"#;

/// Depth shift per overlay layer, in normalised device coordinates (NDC depth spans
/// −1..1, so one step of a 24-bit depth buffer is 2⁻²³; this is 2⁻¹⁸ = 32 steps).
pub const LAYER_DEPTH_BIAS: f32 = 3.814_697_3e-6;

/// The lit vertex shader with [`LAYER_DEPTH_BIAS`] filled in (GLSL has no way to read a
/// Rust constant, so the number is pasted into the source once at start-up).
fn lit_vertex_source() -> String {
    LIT_VERTEX.replace("LAYER_BIAS", &format!("{LAYER_DEPTH_BIAS:.10}"))
}

/// The sky of an atmospheric battle: a dome around the camera coloured from the zenith
/// to the horizon (and the horizon colour below it), drawn first, behind everything.
fn draw_sky_dome(sky: &crate::content::environment::Sky) {
    let to8 = |c: [f32; 3]| Color::new(c[0], c[1], c[2], 1.0);
    let (top, horizon) = (to8(sky.top), to8(sky.horizon));
    let r = SKY_DISTANCE * 0.9;
    let (rings, segs) = (8usize, 24usize);
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    // Elevation from −30° (below the horizon) to +90°; the colour blends up to the top.
    for i in 0..=rings {
        let e = (-30.0 + 120.0 * i as f32 / rings as f32).to_radians();
        let t = (e.sin().max(0.0)).sqrt();
        let c = Color::new(
            horizon.r + (top.r - horizon.r) * t,
            horizon.g + (top.g - horizon.g) * t,
            horizon.b + (top.b - horizon.b) * t,
            1.0,
        );
        for j in 0..=segs {
            let a = j as f32 / segs as f32 * std::f32::consts::TAU;
            let p = Vec3::new(e.cos() * a.cos(), e.sin(), e.cos() * a.sin()) * r;
            vertices.push(Vertex::new(p.x, p.y, p.z, 0.0, 0.0, c));
        }
    }
    for i in 0..rings {
        for j in 0..segs {
            let a = (i * (segs + 1) + j) as u16;
            let b = a + (segs + 1) as u16;
            indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// A nebula's sky sphere: a fine latitude/longitude grid around the eye, each vertex
/// coloured (and made more or less see-through) by the nebula's clouds in its direction.
/// Built once per nebula; the GPU blends the colours between vertices.
fn nebula_sphere(n: &crate::content::environment::Nebula) -> (Vec<Vertex>, Vec<u16>) {
    let r = SKY_DISTANCE * 0.85;
    let (rings, segs) = (24usize, 48usize);
    let mut vertices = Vec::with_capacity((rings + 1) * (segs + 1));
    let mut indices = Vec::with_capacity(rings * segs * 6);
    for i in 0..=rings {
        let e = (-90.0 + 180.0 * i as f32 / rings as f32).to_radians();
        for j in 0..=segs {
            let a = j as f32 / segs as f32 * std::f32::consts::TAU;
            let d = Vec3::new(e.cos() * a.cos(), e.sin(), e.cos() * a.sin());
            let c = n.color(d);
            let p = d * r;
            vertices.push(Vertex::new(p.x, p.y, p.z, 0.0, 0.0, Color::new(c[0], c[1], c[2], c[3])));
        }
    }
    for i in 0..rings {
        for j in 0..segs {
            let a = (i * (segs + 1) + j) as u16;
            let b = a + (segs + 1) as u16;
            indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    (vertices, indices)
}

/// A planet hanging in the sky (orbit): a disc lit from the sun's side, with a soft limb.
fn planet_disc(p: &crate::content::environment::Planet, sun: Vec3) -> (Vec<Vertex>, Vec<u16>) {
    let d = SKY_DISTANCE * 0.8;
    let centre = p.direction * d;
    let radius = d * (p.size.to_radians() * 0.5).tan();
    // A frame on the disc facing the camera: `fwd` points from the planet to the eye.
    let fwd = -p.direction;
    let right = fwd.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let up = right.cross(fwd);
    let (rings, segs) = (10usize, 40usize);
    let mut vertices = vec![];
    let mut indices = vec![];
    for i in 0..=rings {
        let rr = i as f32 / rings as f32;
        for j in 0..segs {
            let a = j as f32 / segs as f32 * std::f32::consts::TAU;
            let (x, y) = (rr * a.cos(), rr * a.sin());
            // The sphere's surface normal under this point of the disc.
            let z = (1.0 - (x * x + y * y)).max(0.0).sqrt();
            let n = right * x + up * y + fwd * z;
            let lit = (n.dot(sun).max(0.0) * 0.9 + 0.08).min(1.0) * (0.55 + 0.45 * z);
            let c = Color::new(p.color[0] * lit, p.color[1] * lit, p.color[2] * lit, 1.0);
            let pos = centre + (right * x + up * y) * radius;
            vertices.push(Vertex::new(pos.x, pos.y, pos.z, 0.0, 0.0, c));
        }
    }
    let centre_i = vertices.len() as u16;
    let c0 = vertices[0].color;
    vertices.push(Vertex::new(centre.x, centre.y, centre.z, 0.0, 0.0, Color::from_rgba(c0[0], c0[1], c0[2], 255)));
    for j in 0..segs {
        let k = (j + 1) % segs;
        indices.extend([centre_i, (segs + j) as u16, (segs + k) as u16]);
    }
    for i in 1..rings {
        for j in 0..segs {
            let k = (j + 1) % segs;
            let (a, b) = ((i * segs + j) as u16, (i * segs + k) as u16);
            let (c, d) = (((i + 1) * segs + j) as u16, ((i + 1) * segs + k) as u16);
            indices.extend([a, c, b, b, c, d]);
        }
    }
    (vertices, indices)
}

/// A planet and the direction its light comes from: what its picture depends on.
type Lit = (crate::content::environment::Planet, Vec3);

/// Distance at which sky objects are drawn (inside the far plane).
const SKY_DISTANCE: f32 = 150_000.0;

/// Owns GPU resources and draws scenes.
pub struct Renderer {
    lit: Material,
    sky: Material,
    glow: Material,
    /// A soft round spot, generated at start-up, used for every glow.
    glow_texture: Texture2D,
    /// The painted ribbon of a superweapon's beam, with the colours it was painted for.
    super_beam: Option<([f32; 3], [f32; 3], Texture2D)>,
    pub models: ModelCache,
    /// Draw faces flagged as overlays (on by default; the model viewer can hide them to
    /// show what lies underneath).
    pub show_overlays: bool,
    /// The campaign's lighting (`flight: {lighting: …}`); set by the screen drawing.
    pub lighting: crate::content::rules::Lighting,
    /// The player's brightness setting (`graphics: {brightness: …}`, 1 = as authored).
    pub brightness: f32,
    /// The battle's sky and planet (atmospheric and orbit environments); set by the
    /// flight screen before drawing and cleared after, so other screens draw space.
    pub env_sky: Option<crate::content::environment::Sky>,
    pub planet: Option<crate::content::environment::Planet>,
    /// The battle environment's nebula, if any (set per frame by the flight screen).
    pub nebula: Option<crate::content::environment::Nebula>,
    /// Its sky sphere, built once per nebula: (the nebula it was built for, vertices, indices).
    nebula_mesh: Option<(crate::content::environment::Nebula, Vec<Vertex>, Vec<u16>)>,
    /// The planet's disc in the same way, built once per planet and direction of the sun.
    planet_mesh: Option<(Lit, Vec<Vertex>, Vec<u16>)>,
    /// The terrain mesh of the current battle, with the height field it was built from: after
    /// a content reload the same id is another field.
    /// (Normal and X-mirrored meshes, for the mirror-image tiles to the horizon.)
    terrain: Option<(Arc<crate::content::environment::Heightfield>, [Rc<GpuModel>; 2])>,
    /// The terrain's scattered objects, baked once per terrain id and battle seed (the
    /// seed decides where they lie): one entry per `scatter` item.
    scatter: Option<(String, u64, Vec<ScatterDraw>)>,
    stars: Vec<starfield::Star>,
    star_seed: u64,
    // Reused per-frame buffers (see the module docs).
    beams: beams::BeamBatches,
    /// The larger copies of disabled craft ([`arcs`]), by model (its address: models stay
    /// loaded) and level of detail.
    shells: std::collections::HashMap<(usize, usize, ShellKind), arcs::Shell>,
    glow_vertices: Vec<Vertex>,
    glow_indices: Vec<u16>,
    sky_vertices: Vec<Vertex>,
    sky_indices: Vec<u16>,
}

/// One scatter entry ready to draw: its cells on the GPU, for the normal (`cells[0]`) and
/// the X-mirrored (`cells[1]`) tiles, each with its culling sphere (field space).
struct ScatterDraw {
    draw_distance: f32,
    cells: [Vec<(Vec3, f32, Rc<GpuModel>)>; 2],
}

/// Creates a radial-gradient texture: bright centre fading to transparent edge.
fn make_glow_texture() -> Texture2D {
    const N: u16 = 64;
    let mut rgba = Vec::with_capacity(N as usize * N as usize * 4);
    for y in 0..N {
        for x in 0..N {
            let dx = (x as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let dy = (y as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let d = (dx * dx + dy * dy).sqrt();
            let a = ((1.0 - d).max(0.0)).powf(1.8);
            let v = (a * 255.0) as u8;
            rgba.extend_from_slice(&[v, v, v, v]);
        }
    }
    let t = Texture2D::from_rgba8(N, N, &rgba);
    t.set_filter(FilterMode::Linear);
    t
}

/// Pushes a camera-facing square into vertex/index buffers. `center` is
/// camera-relative; `right`/`up` are the camera's axes.
pub fn push_billboard(
    verts: &mut Vec<Vertex>,
    idx: &mut Vec<u16>,
    center: Vec3,
    size: f32,
    right: Vec3,
    up: Vec3,
    color: [u8; 4],
) {
    if verts.len() + 4 > u16::MAX as usize {
        return; // buffer full this frame; skip rather than corrupt indices
    }
    let base = verts.len() as u16;
    let (r, u) = (right * size, up * size);
    for (p, uv) in [
        (center - r - u, Vec2::new(0.0, 1.0)),
        (center + r - u, Vec2::new(1.0, 1.0)),
        (center + r + u, Vec2::new(1.0, 0.0)),
        (center - r + u, Vec2::new(0.0, 0.0)),
    ] {
        verts.push(Vertex { position: p, uv, color, normal: Vec4::ZERO });
    }
    idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Pushes a beam segment from `a` to `b` (camera-relative) as a quad that faces the
/// camera: its width direction is perpendicular to both the beam and the line of sight.
pub fn push_streak(verts: &mut Vec<Vertex>, idx: &mut Vec<u16>, a: Vec3, b: Vec3, width: f32, color: [u8; 4]) {
    if verts.len() + 4 > u16::MAX as usize {
        return;
    }
    let along = b - a;
    let side = along.cross((a + b) * 0.5).normalize_or_zero() * width;
    let base = verts.len() as u16;
    for (p, uv) in [
        (a - side, Vec2::new(0.0, 0.5)),
        (a + side, Vec2::new(1.0, 0.5)),
        (b + side, Vec2::new(1.0, 0.5)),
        (b - side, Vec2::new(0.0, 0.5)),
    ] {
        verts.push(Vertex { position: p, uv: Vec2::new(0.5, uv.y), color, normal: Vec4::ZERO });
    }
    idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Beyond this many metres a bolt's trail is not drawn: its specks would be dust.
const TRAIL_BEYOND: f32 = 600.0;

/// Specks are left out once the glow batch holds this many indices, so that explosions,
/// pushed after them, always fit into the draw call ([`gpu::MAX_CHUNK_INDICES`]).
const SPECK_INDEX_LIMIT: usize = 20_000;

/// Pushes a spark or trail speck: a soft dot `size` metres across, held between 2 and 8
/// of the original's pixels (`px` = metres per pixel at 1 m) so that it neither vanishes
/// far off nor blots out the view close by. `axes` are the camera's right and up.
fn push_speck(
    verts: &mut Vec<Vertex>,
    idx: &mut Vec<u16>,
    p: Vec3,
    size: f32,
    px: f32,
    axes: [Vec3; 2],
    color: [u8; 4],
) {
    if idx.len() < SPECK_INDEX_LIMIT {
        let pixel = p.length() * px;
        push_billboard(verts, idx, p, size.clamp(2.0 * pixel, 8.0 * pixel) * 0.5, axes[0], axes[1], color);
    }
}

/// How much of a craft shows, 1 to 0: less and less while it jumps out ([`jump_out`]). A module
/// fades with its hub.
fn jump_shown(world: &World, s: &crate::sim::Ship) -> f32 {
    let Some(e) = &world.rules.flight.jump_effect else { return 1.0 };
    let left = match s.mount {
        Some((hub, _, _)) => world.get(hub).and_then(|h| h.hyperspace),
        None => s.hyperspace,
    };
    left.and_then(|l| jump_out::clock(l, e.time)).map_or(1.0, |t| jump_out::shown(t, e.time, e.blinks))
}

/// The plane above which a model of these points stands when the share `done` of its height is
/// built, from the top down: `dot(plane, (point, 1))` is positive for what is there.
fn built_plane(points: impl Iterator<Item = Vec3>, done: f32) -> Vec4 {
    let (low, high) = points.fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
    if low > high {
        return Vec4::ZERO; // no points: nothing to cut
    }
    // A hair beyond both ends, so that "nothing" and "all" do not depend on rounding.
    let margin = (high - low) * 0.001 + 1e-4;
    let level = (high + margin) + ((low - margin) - (high + margin)) * done.clamp(0.0, 1.0);
    Vec4::new(0.0, 1.0, 0.0, -level)
}

/// Adds a lens flare ([`jump::flare`]) at `at` (from the eye) to a mesh; `axes` = the camera's
/// right, up and forward.
fn push_flare(
    v: &mut Vec<Vertex>,
    i: &mut Vec<u16>,
    at: Vec3,
    axes: [Vec3; 3],
    radius: f32,
    color: [f32; 3],
    light: f32,
) {
    for (at, half, color, bright) in jump::flare(at, axes[2], radius, color, light) {
        push_billboard(v, i, at, 1.0, axes[0] * half.x, axes[1] * half.y, rgb8(color, bright));
    }
}

/// What the larger copy of a craft's model shows: each has its own picture, so its own copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ShellKind {
    Arcs,
    Fire,
    Jump,
}

/// Converts an RGB colour (0..1) and brightness to vertex bytes.
pub fn rgb8(c: [f32; 3], k: f32) -> [u8; 4] {
    let f = |x: f32| (x * k * 255.0).clamp(0.0, 255.0) as u8;
    [f(c[0]), f(c[1]), f(c[2]), 255]
}

impl Renderer {
    /// Drops every model on the graphics card, and what was made from them. The effects' copies
    /// go by the address of their model, which a new model may be given again.
    pub fn forget_models(&mut self) {
        self.models = Default::default();
        self.shells.clear();
    }

    /// Compiles shaders and creates GPU state. Fails only if the GPU rejects a shader.
    pub fn new() -> Result<Renderer, String> {
        let lit_vertex = lit_vertex_source();
        let lit = load_material(
            ShaderSource::Glsl { vertex: &lit_vertex, fragment: LIT_FRAGMENT },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_test: Comparison::LessOrEqual,
                    depth_write: true,
                    // Engine triangles wind counter-clockwise seen from the front.
                    cull_face: CullFace::Back,
                    front_face_order: FrontFaceOrder::CounterClockwise,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("SunDirection", UniformType::Float4),
                    UniformDesc::new("Tint", UniformType::Float4),
                    UniformDesc::new("Cut", UniformType::Float4),
                    UniformDesc::new("Light", UniformType::Float4),
                    UniformDesc::new("FogDistance", UniformType::Float4),
                    UniformDesc::new("FogColor", UniformType::Float4),
                ],
                ..Default::default()
            },
        )
        .map_err(|e| format!("lit shader: {e:?}"))?;
        let additive = BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::One);
        let sky = load_material(
            ShaderSource::Glsl { vertex: PLAIN_VERTEX, fragment: PLAIN_FRAGMENT },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_test: Comparison::Always,
                    depth_write: false,
                    color_blend: Some(additive),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .map_err(|e| format!("sky shader: {e:?}"))?;
        let glow = load_material(
            ShaderSource::Glsl { vertex: PLAIN_VERTEX, fragment: PLAIN_FRAGMENT },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_test: Comparison::LessOrEqual,
                    depth_write: false,
                    color_blend: Some(BlendState::new(
                        Equation::Add,
                        BlendFactor::Value(BlendValue::SourceAlpha),
                        BlendFactor::One,
                    )),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .map_err(|e| format!("glow shader: {e:?}"))?;
        Ok(Renderer {
            lit,
            sky,
            glow,
            glow_texture: make_glow_texture(),
            super_beam: None,
            models: ModelCache::default(),
            show_overlays: true,
            lighting: Default::default(),
            brightness: 1.0,
            env_sky: None,
            planet: None,
            nebula: None,
            nebula_mesh: None,
            planet_mesh: None,
            terrain: None,
            scatter: None,
            stars: Vec::new(),
            star_seed: u64::MAX,
            beams: beams::BeamBatches::default(),
            shells: Default::default(),
            glow_vertices: Vec::new(),
            glow_indices: Vec::new(),
            sky_vertices: Vec::new(),
            sky_indices: Vec::new(),
        })
    }

    /// The GPU model for a ship class (loaded on first use).
    pub fn ship_model(
        &mut self,
        content: &Content,
        world: &World,
        class: crate::content::rules::ShipClassId,
    ) -> Option<Rc<GpuModel>> {
        let c = world.rules.ship(class);
        self.models.get(content, &c.model, c.model_pack, c.model_scale)
    }

    /// The model for a ship as it looks now: its model set with the damage level its
    /// hull has reached (texture swaps).
    pub fn ship_look(&mut self, content: &Content, world: &World, ship: &crate::sim::Ship) -> Option<Rc<GpuModel>> {
        let c = world.rules.ship(ship.class);
        let set = world.rules.model_set(c.model_set);
        let hull = if c.hull > 0.0 { ship.hull / c.hull } else { 1.0 };
        // A construction stage (or any state with its own mesh) swaps the model.
        let state = ship.look_state.as_deref();
        let swaps = set.swaps_for(hull, state);
        self.models.get_variant(content, set.model_for(state), set.pack, set.scale, &swaps)
    }

    /// Draws a model with the lit material, choosing the LOD by distance. Call after
    /// `begin_solid`.
    pub fn draw_model(&self, cam: &SpaceCamera, model: &GpuModel, position: Vec3, rotation: Quat, tint: Vec3) {
        self.draw_model_lod(cam, model, position, rotation, tint, None);
    }

    /// Like [`Renderer::draw_model`], but `force_lod = Some(i)` draws LOD `i` whatever
    /// the distance (used by the model viewer).
    pub fn draw_model_lod(
        &self,
        cam: &SpaceCamera,
        model: &GpuModel,
        position: Vec3,
        rotation: Quat,
        tint: Vec3,
        force_lod: Option<usize>,
    ) {
        self.draw_model_faded(cam, model, position, rotation, tint, force_lod, 0.0);
    }

    /// Like [`Renderer::draw_model_lod`], with the share `gone` (0..1) of it faded away.
    // (Clippy counts arguments; these are what one draw needs, and only two places call it.)
    #[allow(clippy::too_many_arguments)]
    fn draw_model_faded(
        &self,
        cam: &SpaceCamera,
        model: &GpuModel,
        position: Vec3,
        rotation: Quat,
        tint: Vec3,
        force_lod: Option<usize>,
        gone: f32,
    ) {
        let lod = match force_lod.and_then(|i| model.lods.get(i)) {
            Some(l) => l,
            None => model.lod(position.distance(cam.position)),
        };
        self.lit.set_uniform("Tint", tint.extend(gone));
        let gl = unsafe_gl();
        gl.push_model_matrix(cam.model_matrix(position, rotation, 1.0));
        for (mesh, overlay) in lod.meshes.iter().zip(&lod.overlay) {
            if self.show_overlays || !overlay {
                draw_mesh(mesh);
            }
        }
        gl.pop_model_matrix();
    }

    /// Draws a model that is still being built ([`built_plane`]): the share `done` (0..1) of it
    /// that stands, from the top down. Call after `begin_solid`.
    #[allow(clippy::too_many_arguments)] // As `draw_model_faded`.
    pub fn draw_model_built(
        &self,
        cam: &SpaceCamera,
        model: &GpuModel,
        position: Vec3,
        rotation: Quat,
        tint: Vec3,
        done: f32,
    ) {
        let plane = built_plane(model.model.lods[0].vertices.iter().map(|v| rotation * v.position), done);
        // The shader has places from the eye, so the plane moves with it.
        let from_eye = plane.w + plane.y * (cam.position - position).y;
        self.lit.set_uniform("Cut", Vec4::new(plane.x, plane.y, plane.z, from_eye));
        self.draw_model_lod(cam, model, position, rotation, tint, Some(0));
        // A uniform keeps its value: without this everything drawn later would be cut too.
        self.lit.set_uniform("Cut", Vec4::ZERO);
    }

    /// Starts the solid pass: sets the camera and the lit material.
    pub fn begin_solid(&self, cam: &SpaceCamera, sun: Vec3) {
        set_camera(cam);
        gl_use_material(&self.lit);
        self.lit.set_uniform("SunDirection", sun.normalize_or(Vec3::Y).extend(0.0));
        let l = self.lighting;
        self.lit.set_uniform("Light", Vec4::new(l.ambient, l.sun, l.rim, 1.0 / self.brightness.clamp(0.25, 4.0)));
        let (fog_d, fog_c) = match self.env_sky {
            Some(s) => (s.fog_distance, Vec4::new(s.fog[0], s.fog[1], s.fog[2], 1.0)),
            None => (0.0, Vec4::ZERO),
        };
        self.lit.set_uniform("FogDistance", Vec4::new(fog_d, 0.0, 0.0, 0.0));
        self.lit.set_uniform("FogColor", fog_c);
    }

    /// Draws the stars and the sun.
    pub fn draw_sky(&mut self, cam: &SpaceCamera, seed: u64, sun: Vec3) {
        if seed != self.star_seed {
            self.stars = starfield::generate(seed, 2500);
            self.star_seed = seed;
        }
        set_camera(cam);
        if let Some(sky) = self.env_sky {
            draw_sky_dome(&sky);
        }
        // Stars dim behind a nebula's clouds.
        let star_light =
            self.env_sky.map(|s| s.stars).unwrap_or(1.0) * (1.0 - 0.6 * self.nebula.map_or(0.0, |n| n.density));
        self.sky_vertices.clear();
        self.sky_indices.clear();
        let right = cam.rotation * Vec3::X;
        let up = cam.rotation * Vec3::Y;
        // Star size scales with distance and field of view so a star covers ~1–2 pixels.
        let pixel = SKY_DISTANCE * (cam.fov_y * 0.5).tan() * 2.0 / screen_height().max(1.0);
        for s in &self.stars {
            push_billboard(
                &mut self.sky_vertices,
                &mut self.sky_indices,
                s.direction * SKY_DISTANCE,
                s.size * pixel,
                right,
                up,
                {
                    let k = |c: u8| (c as f32 * star_light) as u8;
                    [k(s.color[0]), k(s.color[1]), k(s.color[2]), s.color[3]]
                },
            );
        }
        let sun_dir = sun.normalize_or(Vec3::Y);
        push_billboard(
            &mut self.sky_vertices,
            &mut self.sky_indices,
            sun_dir * SKY_DISTANCE,
            SKY_DISTANCE * 0.06,
            right,
            up,
            [255, 240, 200, 255],
        );
        push_billboard(
            &mut self.sky_vertices,
            &mut self.sky_indices,
            sun_dir * SKY_DISTANCE,
            SKY_DISTANCE * 0.2,
            right,
            up,
            [90, 70, 40, 255],
        );
        gl_use_material(&self.sky);
        // `Mesh` owns its Vecs, so we *move* our buffers into it with `mem::take`
        // (leaving empty Vecs behind), draw — `draw_mesh` copies the data into
        // macroquad's batch — and then move them back, keeping their capacity.
        let mesh = Mesh {
            vertices: std::mem::take(&mut self.sky_vertices),
            indices: std::mem::take(&mut self.sky_indices),
            texture: Some(self.glow_texture.clone()),
        };
        draw_mesh(&mesh);
        self.sky_vertices = mesh.vertices;
        self.sky_indices = mesh.indices;
        gl_use_default_material();
        if let Some(p) = self.planet {
            if self.planet_mesh.as_ref().is_none_or(|(built, ..)| *built != (p, sun_dir)) {
                let (v, i) = planet_disc(&p, sun_dir);
                self.planet_mesh = Some(((p, sun_dir), v, i));
            }
            if let Some((key, vertices, indices)) = self.planet_mesh.take() {
                // Moved into a Mesh for drawing and back, as with the stars above.
                let mesh = Mesh { vertices, indices, texture: None };
                draw_mesh(&mesh);
                self.planet_mesh = Some((key, mesh.vertices, mesh.indices));
            }
        }
        if let Some(n) = self.nebula {
            if self.nebula_mesh.as_ref().is_none_or(|(built, ..)| *built != n) {
                let (v, i) = nebula_sphere(&n);
                self.nebula_mesh = Some((n, v, i));
            }
            if let Some((_, v, i)) = self.nebula_mesh.take() {
                // Moved into a Mesh for drawing and back, as with the stars above.
                let mesh = Mesh { vertices: v, indices: i, texture: None };
                draw_mesh(&mesh);
                self.nebula_mesh = Some((n, mesh.vertices, mesh.indices));
            }
        }
    }

    /// Draws every live ship (except `hide`, e.g. the player in cockpit view), debris.
    pub fn draw_world(
        &mut self,
        content: &Content,
        world: &World,
        effects: &Effects,
        cam: &SpaceCamera,
        sun: Vec3,
        hide: Option<ShipId>,
    ) {
        self.begin_solid(cam, sun);
        self.draw_terrain(content, world, cam);
        for i in 0..world.ships.len() {
            let s = &world.ships[i];
            if !s.alive || Some(world.id_of(i)) == hide {
                continue;
            }
            let Some(model) = self.ship_look(content, world, s) else { continue };
            // Cull objects that are entirely behind the camera.
            let rel = s.position - cam.position;
            if rel.dot(cam.rotation * Vec3::NEG_Z) < -model.radius {
                continue;
            }
            // Brief red flash when hit.
            let flash = (1.0 - s.since_hit / 0.15).max(0.0) * 0.5;
            let gone = 1.0 - jump_shown(world, s);
            let tint = Vec3::new(flash, flash * 0.3, 0.0);
            self.draw_model_faded(cam, &model, s.position, s.rotation, tint, None, gone);
        }
        // Destroyed station modules, still on their hubs.
        for wreck in &world.wrecks {
            let Some(hub) = world.get(wreck.hub) else { continue };
            let set = world.rules.model_set(world.rules.ship(wreck.class).model_set);
            let swaps = set.swaps_for(1.0, Some("destroyed"));
            if let Some(model) = self.models.get_variant(content, &set.intact, set.pack, set.scale, &swaps) {
                let (pos, rot) = (hub.position + hub.rotation * wreck.offset, hub.rotation * wreck.rotation);
                self.draw_model(cam, &model, pos, rot, Vec3::ZERO);
            }
        }
        for d in &effects.debris {
            if let Some(model) = self.models.get(content, &d.model, d.pack, d.scale) {
                // Wreckage darkens as it cools, over its last third.
                let fade = (3.0 * (1.0 - d.age / d.life)).min(1.0);
                self.draw_model(cam, &model, d.position, d.rotation, Vec3::splat((fade - 1.0) * 0.3));
            }
        }
        gl_use_default_material();
        // A black hole's core: a black sphere that hides the stars behind it (its glow
        // ring is drawn with the other glows).
        if let Some(b) = world.hazards.black_hole {
            draw_sphere(b.position - cam.position, b.radius, None, BLACK);
        }
    }

    /// The ground of an atmospheric battle and the objects scattered over it. Both are
    /// built once (per terrain, and for scatter per battle seed) and then only drawn:
    /// the field and its mirror-image tiles to the horizon, and each tile's scatter cells
    /// within their draw distance. Call inside the solid pass.
    fn draw_terrain(&mut self, content: &Content, world: &World, cam: &SpaceCamera) {
        let Some(field) = world.env.ground.clone() else { return };
        // The environment holds only the heights; find the terrain they belong to.
        let Some(def) = world.rules.terrains.iter().find(|t| t.field.as_ref().is_some_and(|f| Arc::ptr_eq(f, &field)))
        else {
            return;
        };
        if self.terrain.as_ref().is_none_or(|(built, _)| !Arc::ptr_eq(built, &field)) {
            self.scatter = None;
            // Detail textures first, so the mesh upload finds them cached with mipmaps.
            for t in def.detail.iter().chain(def.slope_detail.iter()) {
                self.models.prepare_detail_texture(content, t, def.pack);
            }
            let mut up =
                |mirror| self.models.upload_model(content, terrain::terrain_model(def, &field, mirror), def.pack);
            let meshes = [up(false), up(true)];
            self.terrain = Some((field.clone(), meshes));
        }
        if self.scatter.as_ref().is_none_or(|(id, seed, _)| id != &def.id || *seed != world.seed) {
            let draws = self.bake_scatter(content, def, &field, world.seed);
            self.scatter = Some((def.id.clone(), world.seed, draws));
        }
        let (Some((_, meshes)), Some((_, _, scatter))) = (&self.terrain, &self.scatter) else { return };
        let forward = cam.rotation * Vec3::NEG_Z;
        // Every tile within sight (the fog distance, else three fields), up to 7 × 7
        // around the one under the camera.
        let reach = self.env_sky.as_ref().map_or(field.size * 3.0, |s| s.fog_distance * 1.1);
        let n = ((reach / field.size).ceil() as i32 + 1).min(3);
        let ci = ((cam.position.x / field.size) + 0.5).floor() as i32;
        let cj = ((cam.position.z / field.size) + 0.5).floor() as i32;
        for i in ci - n..=ci + n {
            for j in cj - n..=cj + n {
                let (mirror, at, rot) = terrain::tile_placement(&field, i, j);
                let flat = Vec3::new(at.x - cam.position.x, 0.0, at.z - cam.position.z);
                if flat.length() - field.size * 0.75 > reach {
                    continue;
                }
                self.draw_model(cam, &meshes[mirror as usize], at, rot, Vec3::ZERO);
                for entry in scatter {
                    // A whole tile beyond the draw distance: none of its cells can show.
                    if flat.length() - field.size * 0.75 > entry.draw_distance {
                        continue;
                    }
                    for (centre, radius, model) in &entry.cells[mirror as usize] {
                        // Cull a cell beyond the entry's draw distance or behind the eye.
                        let rel = at + rot * *centre - cam.position;
                        if rel.length() - radius > entry.draw_distance || rel.dot(forward) < -radius {
                            continue;
                        }
                        self.draw_model(cam, model, at, rot, Vec3::ZERO);
                    }
                }
            }
        }
    }

    /// Places and bakes a terrain's scatter for one battle (see [`terrain::scatter_cells`]).
    /// A model that fails to load is reported in the cache's errors and skipped.
    fn bake_scatter(
        &mut self,
        content: &Content,
        def: &crate::content::environment::TerrainDef,
        field: &crate::content::environment::Heightfield,
        seed: u64,
    ) -> Vec<ScatterDraw> {
        let mut out = Vec::with_capacity(def.scatter.len());
        for s in &def.scatter {
            let piece = match content.load_model(&s.model, def.pack, 1.0) {
                Ok(m) => m,
                Err(e) => {
                    self.models.errors.push(format!("terrains.{}: scatter {}: {e}", def.id, s.model));
                    continue;
                }
            };
            let placed = crate::content::environment::scatter_placements(s, field, seed);
            // Normal and mirrored bakes, each cell uploaded once.
            let mut bake = |mirror| -> Vec<(Vec3, f32, Rc<GpuModel>)> {
                terrain::scatter_cells(&placed, &piece, field.size, mirror)
                    .into_iter()
                    .map(|c| (c.centre, c.radius, self.models.upload_draw_only(content, c.model, def.pack)))
                    .collect()
            };
            let cells = [bake(false), bake(true)];
            out.push(ScatterDraw { draw_distance: s.draw_distance, cells });
        }
        out
    }

    /// The lamps of the craft and objects near enough to see them (`modelsets.<id>.lights`).
    fn push_lamps(&mut self, world: &World, cam: &SpaceCamera, hide: Option<ShipId>) {
        let (right, up) = (cam.rotation * Vec3::X, cam.rotation * Vec3::Y);
        for i in 0..world.ships.len() {
            let s = &world.ships[i];
            let set = world.rules.model_set(world.rules.ship(s.class).model_set);
            if set.lights.is_empty() || !s.alive || Some(world.id_of(i)) == hide {
                continue;
            }
            for lamp in &set.lights {
                let at = s.position + s.rotation * (Vec3::from(lamp.at) * set.scale) - cam.position;
                // Drawn a little nearer to the eye, or the hull it is let into would cut the
                // glow in half. (A lamp on the far side stays hidden behind the hull.)
                let near = at - at.normalize_or_zero() * lamp.size * 0.5;
                // A disabled craft's lamps are almost out.
                let strength = lamp.strength(world.time) * if s.disabled { 0.25 } else { 1.0 };
                let color = rgb8(lamp.color, strength);
                // Twice: a wide halo, and the hot middle.
                for part in [1.0, 0.45] {
                    let (v, i) = (&mut self.glow_vertices, &mut self.glow_indices);
                    push_billboard(v, i, near, lamp.size * part, right, up, color);
                }
            }
        }
    }

    /// Draws engine glows, bolts, missiles, sparks and explosions.
    pub fn draw_glows(
        &mut self,
        content: &Content,
        world: &World,
        effects: &Effects,
        cam: &SpaceCamera,
        hide: Option<ShipId>,
        player: Option<ShipId>,
    ) {
        set_camera(cam);
        self.glow_vertices.clear();
        self.glow_indices.clear();
        let right = cam.rotation * Vec3::X;
        let up = cam.rotation * Vec3::Y;
        let rel = |p: Vec3| p - cam.position;
        // Metres covered by one pixel of the original's 480-row screen, at 1 m distance.
        // Sizes in these pixels look the same on any display.
        let px = 2.0 * (cam.fov_y * 0.5).tan() / 480.0;
        for i in 0..world.ships.len() {
            let s = &world.ships[i];
            if !s.alive || Some(world.id_of(i)) == hide {
                continue;
            }
            let class = world.rules.ship(s.class);
            if class.max_speed <= 0.0 {
                continue;
            }
            let Some(model) = self.ship_model(content, world, s.class) else { continue };
            let power = if s.afterburning { 1.6 } else { 0.35 + 0.65 * s.throttle };
            for p in &model.engines {
                let world_p = s.position + s.rotation * *p;
                let size = model.radius * 0.25 * power;
                push_billboard(
                    &mut self.glow_vertices,
                    &mut self.glow_indices,
                    rel(world_p),
                    size,
                    right,
                    up,
                    rgb8(class.engine_color, 0.9 * power.min(1.0)),
                );
            }
        }
        self.push_lamps(world, cam, hide);
        self.push_distant_dots(world, cam, hide, player);
        // A black hole's accretion disc: a ring of glows turning slowly around it.
        if let Some(b) = world.hazards.black_hole {
            let n = 48;
            for k in 0..n {
                let a = k as f32 / n as f32 * std::f32::consts::TAU + world.time as f32 * 0.15;
                let r = b.radius * (1.6 + 0.25 * ((k * 7 % 5) as f32 / 5.0));
                let p = b.position + Vec3::new(a.cos() * r, (a * 3.0).sin() * b.radius * 0.08, a.sin() * r);
                let heat = 0.6 + 0.4 * ((k * 13 % 7) as f32 / 7.0);
                push_billboard(
                    &mut self.glow_vertices,
                    &mut self.glow_indices,
                    rel(p),
                    b.radius * 0.7,
                    right,
                    up,
                    rgb8([1.0, 0.55 * heat, 0.2 * heat], 0.55),
                );
            }
        }
        for b in &world.bolts {
            let class = world.rules.beam(b.beam);
            let look = &class.look;
            // Drawn back along its path as the (moving) viewer sees it.
            let back = -(b.velocity - cam.velocity).normalize_or_zero();
            let (head, tail) = (rel(b.position), rel(b.position) + back * look.length_at(b.age, b.muzzle_speed));
            let (far, near) = (head.length() * px, tail.length() * px);
            if look.head_width < beams::LINE_BELOW_PX * far && look.tail_width < beams::LINE_BELOW_PX * near {
                // Too thin to show a texture: a plain line, one of the original's pixels wide.
                let half = 0.25 * (far + near);
                push_streak(&mut self.glow_vertices, &mut self.glow_indices, tail, head, half, rgb8(class.color, 1.0));
            } else {
                self.beams.push(content, &mut self.models.errors, b.beam, class, tail, head, b.age);
                if let Some(t) = look.tip {
                    let size = t.size * 0.5;
                    push_billboard(
                        &mut self.glow_vertices,
                        &mut self.glow_indices,
                        head,
                        size,
                        right,
                        up,
                        rgb8(t.color, 1.0),
                    );
                }
            }
            if let Some(t) = look.trail.filter(|_| near < TRAIL_BEYOND * px) {
                let (verts, idx) = (&mut self.glow_vertices, &mut self.glow_indices);
                beams::trail_specks(&t, look, b, back, |p, k| {
                    push_speck(verts, idx, rel(p), t.size, px, [right, up], rgb8(t.color.at(k), 1.0));
                });
            }
        }
        for s in &effects.particles {
            let c = rgb8(s.color.at(s.age / s.life), 1.0);
            push_speck(&mut self.glow_vertices, &mut self.glow_indices, rel(s.position), s.size, px, [right, up], c);
        }
        for m in &world.missiles {
            let c = world.rules.missile(m.class).color;
            let dist = rel(m.position).length();
            push_billboard(
                &mut self.glow_vertices,
                &mut self.glow_indices,
                rel(m.position),
                (dist * 0.006).max(2.5),
                right,
                up,
                rgb8(c, 1.0),
            );
            let tail = m.position - m.velocity.normalize_or_zero() * 30.0;
            push_streak(
                &mut self.glow_vertices,
                &mut self.glow_indices,
                rel(tail),
                rel(m.position),
                (dist * 0.002).max(0.5),
                rgb8(c, 0.4),
            );
        }
        // Point-defence tracers: thin, fading streaks from the gun to the missile.
        for t in &effects.tracers {
            let k = 1.0 - t.age / effects::TRACER_LIFE;
            push_streak(
                &mut self.glow_vertices,
                &mut self.glow_indices,
                rel(t.from),
                rel(t.to),
                1.2,
                rgb8([1.0, 0.95, 0.6], k),
            );
        }
        for s in &effects.sparks {
            let k = 1.0 - s.age / effects::SPARK_LIFE;
            let c = if s.shield { [0.4, 0.7, 1.0] } else { [1.0, 0.7, 0.3] };
            push_billboard(
                &mut self.glow_vertices,
                &mut self.glow_indices,
                rel(s.position),
                6.0 + 10.0 * k,
                right,
                up,
                rgb8(c, k),
            );
        }
        for x in &effects.explosions {
            let (size, bright) = explosion_curve(x.age / x.life);
            push_billboard(
                &mut self.glow_vertices,
                &mut self.glow_indices,
                rel(x.position),
                x.radius * size,
                right,
                up,
                rgb8(x.color, bright),
            );
            // Shock wave: a ring of glows racing outwards in the wreck's plane.
            if let Some(n) = x.shockwave {
                let t = x.age / x.life;
                let (a, b) = (n.any_orthonormal_vector(), n.cross(n.any_orthonormal_vector()));
                let ring = x.radius * (0.5 + 3.5 * t);
                for k in 0..48 {
                    let ang = k as f32 / 48.0 * std::f32::consts::TAU;
                    let p = x.position + (a * ang.cos() + b * ang.sin()) * ring;
                    push_billboard(
                        &mut self.glow_vertices,
                        &mut self.glow_indices,
                        rel(p),
                        x.radius * 0.25,
                        right,
                        up,
                        rgb8([0.7, 0.85, 1.0], (1.0 - t) * 0.6),
                    );
                }
            }
            push_billboard(
                &mut self.glow_vertices,
                &mut self.glow_indices,
                rel(x.position),
                x.radius * size * 0.5,
                right,
                up,
                rgb8([1.0, 0.95, 0.8], bright),
            );
        }
        gl_use_material(&self.glow);
        self.beams.draw();
        if !self.glow_indices.is_empty() {
            let mesh = Mesh {
                vertices: std::mem::take(&mut self.glow_vertices),
                indices: std::mem::take(&mut self.glow_indices),
                texture: Some(self.glow_texture.clone()),
            };
            draw_mesh(&mesh);
            // Hand the buffers back so their capacity is reused next frame.
            self.glow_vertices = mesh.vertices;
            self.glow_indices = mesh.indices;
        }
        gl_use_default_material();
    }

    /// The lightning round the eye while it is inside a jump point ([`jump`]).
    pub fn draw_jump_point(&mut self, content: &Content, world: &World, cam: &SpaceCamera) {
        let (Some(j), Some(rules)) = (world.jump_point_at(cam.position), world.jump_rules()) else { return };
        let Some(name) = &rules.texture else { return };
        let Some(picture) = self.models.texture(content, name, content.packs.len().saturating_sub(1)) else { return };
        let depth = j.radius - j.at.distance(cam.position);
        let light = jump::strength(depth, j.radius);
        set_camera(cam);
        gl_use_material(&self.glow);
        for mesh in jump::shells(j.at - cam.position, j.radius, rules.color, light, world.time as f32, &picture) {
            draw_mesh(&mesh);
        }
        gl_use_default_material();
    }

    /// The jump points somebody is about to come out of: a bubble of lightning that opens and
    /// closes, and its flashes ([`jump::flare`]).
    pub fn draw_open_jump_points(&mut self, content: &Content, world: &World, cam: &SpaceCamera) {
        let Some(rules) = world.jump_rules() else { return };
        // Usually none has ever opened, or long ago.
        let shows = |j: &&crate::sim::jump::JumpPoint| {
            j.size(world.time, rules.open_time) > 0.0 || j.flash(world.time, rules.open_time) > 0.0
        };
        let open: Vec<_> = world.jump_points.iter().filter(shows).collect();
        if open.is_empty() {
            return;
        }
        let name = rules.texture.as_ref();
        let picture = name.and_then(|n| self.models.texture(content, n, content.packs.len().saturating_sub(1)));
        let axes = [cam.rotation * Vec3::X, cam.rotation * Vec3::Y, cam.rotation * Vec3::NEG_Z];
        set_camera(cam);
        gl_use_material(&self.glow);
        for j in open {
            let rel = j.at - cam.position;
            let size = j.size(world.time, rules.open_time) * j.radius;
            // (From inside it is drawn already, by `draw_jump_point`.)
            if let Some(picture) = picture.as_ref().filter(|_| size > 1.0 && rel.length() > j.radius) {
                for mesh in jump::shells(rel, size, rules.color, 1.0, world.time as f32, picture) {
                    draw_mesh(&mesh);
                }
            }
            let (mut v, mut i) = (Vec::new(), Vec::new());
            if size > 1.0 {
                // A glow at its heart, so that it is seen as a light from far off.
                push_billboard(&mut v, &mut i, rel, size * 1.1, axes[0], axes[1], rgb8(rules.color, 0.35));
            }
            let light = j.flash(world.time, rules.open_time);
            push_flare(&mut v, &mut i, rel, axes, j.radius, rules.color, light);
            if !i.is_empty() {
                draw_mesh(&Mesh { vertices: v, indices: i, texture: Some(self.glow_texture.clone()) });
            }
        }
        gl_use_default_material();
    }

    /// The craft that are jumping out, and those just gone (`flight.jump_effect`, [`jump_out`]):
    /// their shells of lightning, and the flash they vanish in.
    pub fn draw_jump_outs(&mut self, content: &Content, world: &World, effects: &Effects, cam: &SpaceCamera) {
        let Some(e) = &world.rules.flight.jump_effect else { return };
        // Each with its place, the seconds since its drive was started, and since it was gone.
        // (Modules go with their hub and have no shells of their own.)
        let going = world.ships.iter().filter(|s| s.alive && s.mount.is_none());
        let going = going.filter_map(|s| Some((s, s.position, jump_out::clock(s.hyperspace?, e.time)?, None)));
        let gone = effects.vanished.iter().map(|v| (&*v.ship, v.position, e.time + v.age, Some(v.age)));
        let all: Vec<_> = going.chain(gone).collect();
        if all.is_empty() {
            return;
        }
        let picture = self.models.texture(content, &e.texture, content.packs.len().saturating_sub(1));
        let axes = [cam.rotation * Vec3::X, cam.rotation * Vec3::Y, cam.rotation * Vec3::NEG_Z];
        set_camera(cam);
        gl_use_material(&self.glow);
        for (s, position, t, gone) in all {
            let Some(model) = self.ship_look(content, world, s) else { continue };
            let rel = position - cam.position;
            let lod = model.lod_index(rel.length());
            let in_view = rel.dot(axes[2]) > -model.radius * e.size;
            if let Some(picture) = picture.as_ref().filter(|_| in_view) {
                let key = (Rc::as_ptr(&model) as usize, lod, ShellKind::Jump);
                let scale = e.repeat / model.radius.max(0.1);
                let copy = self.shells.entry(key).or_insert_with(|| arcs::Shell::new(&model.lods[lod], picture, scale));
                for (n, from) in e.shells.iter().enumerate() {
                    let Some((size, light)) = jump_out::shell(e, *from, t) else { continue };
                    let (at, flicker) = arcs::burn(t, n as u32 * 5 + 1);
                    let [r, g, b, _] = rgb8(e.color, 1.0);
                    copy.strike(at, [r, g, b, (light * flicker * 255.0) as u8]);
                    let gl = unsafe_gl();
                    gl.push_model_matrix(cam.model_matrix(position, s.rotation, size));
                    for mesh in &copy.meshes {
                        draw_mesh(mesh);
                    }
                    gl.pop_model_matrix();
                }
            }
            let Some(age) = gone else { continue };
            let light = crate::sim::jump::flash_light(age as f64);
            let (mut v, mut i) = (Vec::new(), Vec::new());
            // Several times the craft, so that it is a flash and not a spark.
            push_flare(&mut v, &mut i, rel, axes, model.radius * 5.0, e.color, light);
            if !i.is_empty() {
                draw_mesh(&Mesh { vertices: v, indices: i, texture: Some(self.glow_texture.clone()) });
            }
        }
        gl_use_default_material();
    }

    /// The electric arcs round disabled craft (`flight.disabled.effect`, [`arcs`]), and the fire
    /// over those with broken engines (`flight.breakdown.effect`).
    pub fn draw_arcs(&mut self, content: &Content, world: &World, cam: &SpaceCamera, hide: Option<ShipId>) {
        let flight = &world.rules.flight;
        let arcs = flight.disabled.as_ref().and_then(|d| d.effect.as_ref());
        let fire = flight.breakdown.as_ref().and_then(|d| d.effect.as_ref());
        if arcs.is_none() && fire.is_none() {
            return;
        }
        // Usually nobody is disabled: then this costs one look at each ship.
        let helpless = |i: &usize| world.ships[*i].alive && world.ships[*i].disabled && Some(world.id_of(*i)) != hide;
        let hit: Vec<usize> = (0..world.ships.len()).filter(helpless).collect();
        if hit.is_empty() {
            return;
        }
        set_camera(cam);
        gl_use_material(&self.glow);
        for i in hit {
            let s = &world.ships[i];
            let Some(look) = (if s.broken_down { fire } else { arcs }) else { continue };
            let pack = content.packs.len().saturating_sub(1);
            let Some(picture) = self.models.texture(content, &look.texture, pack) else { continue };
            let Some(model) = self.ship_look(content, world, s) else { continue };
            let rel = s.position - cam.position;
            if rel.dot(cam.rotation * Vec3::NEG_Z) < -model.radius {
                continue;
            }
            let lod = model.lod_index(rel.length());
            let kind = if s.broken_down { ShellKind::Fire } else { ShellKind::Arcs };
            let key = (Rc::as_ptr(&model) as usize, lod, kind);
            let scale = look.repeat / model.radius.max(0.1);
            let shell = self.shells.entry(key).or_insert_with(|| arcs::Shell::new(&model.lods[lod], &picture, scale));
            let strike = if s.broken_down { arcs::burn } else { arcs::strike };
            let (at, light) = strike(world.time as f32, i as u32);
            let [r, g, b, _] = rgb8(look.color, 1.0);
            shell.strike(at, [r, g, b, (light * 255.0) as u8]);
            let gl = unsafe_gl();
            gl.push_model_matrix(cam.model_matrix(s.position, s.rotation, look.size));
            for mesh in &shell.meshes {
                draw_mesh(mesh);
            }
            gl.pop_model_matrix();
        }
        gl_use_default_material();
    }

    /// The superweapons that charge or fire ([`superweapon`]): the disc in their mouth, the light
    /// that gathers in it, and the beam.
    pub fn draw_superweapons(&mut self, content: &Content, world: &World, cam: &SpaceCamera) {
        use crate::content::superweapon::StageLook;
        // Hardly any battle has one.
        if world.superweapons.iter().all(|c| c.spent) {
            return;
        }
        let axes = [cam.rotation * Vec3::X, cam.rotation * Vec3::Y, cam.rotation * Vec3::NEG_Z];
        let flight = &world.rules.flight;
        let pack = content.packs.len().saturating_sub(1);
        set_camera(cam);
        gl_use_material(&self.glow);
        for (n, c) in world.superweapons.iter().enumerate() {
            let Some(s) = world.get(c.firer) else { continue };
            let class = world.rules.ship(s.class);
            let Some(gun) = &class.superweapon else { continue };
            let radius = gun.disc.radius * class.model_scale;
            let at = s.position + s.rotation * (gun.disc.at * class.model_scale) - cam.position;
            let facing = s.rotation * gun.disc.facing;
            if let Some(shot) = &c.shot {
                self.draw_super_beam(&gun.beam, shot, &c.also, cam, axes, radius);
                continue;
            }
            // (One that holds its shot stays as it was at the end of the charging.)
            let clock = c.clock.min(gun.charge_time() - 0.001);
            let Some(glow) = superweapon::glow(gun, clock) else { continue };
            let sparks = glow.look == StageLook::Sparking;
            let usual = match sparks {
                true => flight.disabled.as_ref().and_then(|d| d.effect.as_ref()),
                false => flight.breakdown.as_ref().and_then(|d| d.effect.as_ref()),
            };
            let move_it = if sparks { arcs::strike } else { arcs::burn };
            let look = gun.stages[glow.stage].effect.as_ref().or(usual);
            if let Some(look) = look.filter(|_| glow.light > 0.0 && radius > 0.0) {
                // A veil of the same colour under the picture, so that the plane itself is seen.
                let veil = [look.color, look.color.map(|c| c * 0.5)][usize::from(glow.look == StageLook::Burning)];
                let [r, g, b, _] = rgb8(veil, 1.0);
                let veil = [r, g, b, (glow.light * 40.0) as u8];
                let (vertices, indices) = superweapon::disc(facing, radius, 1.0, Vec2::ZERO, veil);
                self.draw_at(at, vertices, indices, None);
                if let Some(picture) = self.models.texture(content, &look.texture, pack) {
                    // Twice, in two sizes that move apart, so that no pattern shows.
                    for (k, size) in [(0, 1.15), (1, 0.65)] {
                        let (shift, light) = move_it(world.time as f32, (n * 2 + k) as u32 + 7);
                        let [r, g, b, _] = rgb8(look.color, 1.0);
                        let color = [r, g, b, (light * glow.light * 255.0) as u8];
                        let (vertices, indices) = superweapon::disc(facing, radius, look.repeat * size, shift, color);
                        self.draw_at(at, vertices, indices, Some(picture.clone()));
                    }
                }
            }
            if glow.heart > 0.0 {
                let (mut v, mut i) = (Vec::new(), Vec::new());
                push_flare(&mut v, &mut i, at, axes, radius.max(20.0) * (0.3 + glow.heart), gun.beam.edge, glow.heart);
                draw_mesh(&Mesh { vertices: v, indices: i, texture: Some(self.glow_texture.clone()) });
            }
        }
        gl_use_default_material();
    }

    /// The hyperspace portals ([`portal`]): their funnel of light, and the flash of their collapse.
    pub fn draw_portals(&mut self, content: &Content, world: &World, cam: &SpaceCamera) {
        use crate::content::superweapon::StageLook;
        // Hardly any battle has one.
        if world.portals.is_empty() {
            return;
        }
        let axes = [cam.rotation * Vec3::X, cam.rotation * Vec3::Y, cam.rotation * Vec3::NEG_Z];
        let flight = &world.rules.flight;
        let pack = content.packs.len().saturating_sub(1);
        set_camera(cam);
        gl_use_material(&self.glow);
        for p in &world.portals {
            // (Its station may be gone, but its class is still written in its place.)
            let class = world.rules.ship(world.ships[p.hub.index as usize].class);
            let Some(rules) = &class.portal else { continue };
            let age = p.closed.map(|t| (world.time - t) as f32);
            let wide = age.map_or(1.0, portal::left);
            let look = rules.look(p.rings - p.standing.max(1));
            let effect = match look {
                StageLook::None => None,
                StageLook::Sparking => flight.disabled.as_ref().and_then(|d| d.effect.as_ref()),
                StageLook::Burning => flight.breakdown.as_ref().and_then(|d| d.effect.as_ref()),
            };
            let usual = flight.jump_points.as_ref().and_then(|j| j.texture.as_ref());
            let name = effect.map(|e| &e.texture).or(rules.texture.as_ref()).or(usual);
            let picture = name.and_then(|n| self.models.texture(content, n, pack));
            let color = effect.map_or(rules.color, |e| e.color);
            let scale = class.model_scale;
            if wide > 0.0 {
                let place = |v: &mut Vertex| v.position = p.rotation * (v.position * scale);
                for (k, (size, bright)) in portal::CONES.into_iter().enumerate() {
                    let (lay, light) = portal::lay(look, k, world.time as f32);
                    let [r, g, b, _] = rgb8(color, 1.0);
                    let tint = |share: f32| [r, g, b, (bright * light * share * 255.0) as u8];
                    // A veil of the same colour under the picture, so that the funnel has a body.
                    let veils = [(0.22, None), (1.0, picture.clone())];
                    for (share, texture) in veils.into_iter().filter(|(s, t)| *s < 1.0 || t.is_some()) {
                        let (mut vertices, indices) = portal::cone(rules, size * wide, lay, tint(share));
                        vertices.iter_mut().for_each(place);
                        self.draw_at(p.position - cam.position, vertices, indices, texture);
                    }
                }
            }
            let (mut v, mut i) = (Vec::new(), Vec::new());
            let tail = p.position + p.rotation * (rules.tail.0 * scale) - cam.position;
            if wide > 0.0 {
                // A light at the far end, whence it all comes.
                let size = rules.tail.1 * scale * 3.5 * wide;
                push_billboard(&mut v, &mut i, tail, size, axes[0], axes[1], rgb8(color, 0.8));
            }
            let light = age.map_or(0.0, |a| portal::flash(a, rules.time));
            let middle = p.position + p.rotation * (rules.mouth.0.lerp(rules.tail.0, 0.3) * scale) - cam.position;
            for (at, half, color, bright) in jump::flare_of(middle, axes[2], rules.flare / 3.0, rules.color, light) {
                push_billboard(&mut v, &mut i, at, 1.0, axes[0] * half.x, axes[1] * half.y, rgb8(color, bright));
            }
            if !i.is_empty() {
                draw_mesh(&Mesh { vertices: v, indices: i, texture: Some(self.glow_texture.clone()) });
            }
        }
        gl_use_default_material();
    }

    /// Draws a mesh made round the origin at `at` (relative to the eye) in the glow material.
    fn draw_at(&self, at: Vec3, mut vertices: Vec<Vertex>, indices: Vec<u16>, texture: Option<Texture2D>) {
        vertices.iter_mut().for_each(|v| v.position += at);
        draw_mesh(&Mesh { vertices, indices, texture });
    }

    /// One superweapon's beam, with a flash at each end. The glow material is set.
    fn draw_super_beam(
        &mut self,
        beam: &crate::content::superweapon::SuperBeam,
        shot: &crate::sim::superweapon::Shot,
        also: &[(ShipId, Vec3)],
        cam: &SpaceCamera,
        axes: [Vec3; 3],
        radius: f32,
    ) {
        use crate::content::beam_look::{paint_profile, PROFILE_COLUMNS, PROFILE_ROWS};
        if !self.super_beam.as_ref().is_some_and(|(c, e, _)| (*c, *e) == (beam.core, beam.edge)) {
            let picture = paint_profile(beam.core, beam.edge);
            let texture = Texture2D::from_rgba8(PROFILE_COLUMNS as u16, PROFILE_ROWS as u16, &picture);
            texture.set_filter(macroquad::prelude::FilterMode::Linear);
            set_repeat(&texture);
            self.super_beam = Some((beam.core, beam.edge, texture));
        }
        let (from, to) = (shot.from - cam.position, shot.to - cam.position);
        let (vertices, indices) = superweapon::beam(beam, from, to, shot.age);
        let texture = self.super_beam.as_ref().map(|(_, _, t)| t.clone());
        draw_mesh(&Mesh { vertices, indices, texture: texture.clone() });
        let light = superweapon::swell(beam, shot.age);
        let (mut v, mut i) = (Vec::new(), Vec::new());
        if let Some((reach, light)) = superweapon::fork(beam, shot.age).filter(|_| !also.is_empty()) {
            // Thinner beams from the target to everybody who is struck with it.
            let (mut fv, mut fi) = (Vec::new(), Vec::new());
            for (_, at) in also {
                let end = to.lerp(*at - cam.position, reach);
                superweapon::ribbons(&mut fv, &mut fi, [to, end], beam.width * 0.2 * light);
                push_flare(&mut v, &mut i, end, axes, beam.width * 2.0, beam.edge, light);
            }
            draw_mesh(&Mesh { vertices: fv, indices: fi, texture });
        }
        push_flare(&mut v, &mut i, from, axes, radius.max(beam.width) * 1.6, beam.edge, light);
        if shot.target.is_some() {
            push_flare(&mut v, &mut i, to, axes, beam.width * 5.0, beam.edge, light);
        }
        draw_mesh(&Mesh { vertices: v, indices: i, texture: Some(self.glow_texture.clone()) });
    }

    /// Draws a 3D cockpit around the pilot's eye (the camera), always in front of the
    /// world: the depth buffer is cleared first, and a near plane of 5 cm lets the
    /// geometry sit right in front of the eye. `offset` is in the eye's frame.
    pub fn draw_cockpit_model(&self, cam: &SpaceCamera, model: &GpuModel, offset: Vec3, turn: Quat, sun: Vec3) {
        let mut gl = unsafe_gl_context();
        // Everything batched so far must reach the GPU before the depth is cleared.
        gl.flush();
        gl.quad_context.clear(None, Some(1.0), None);
        let near = cam.with_near(0.05);
        self.begin_solid(&near, sun);
        let rotation = cam.rotation * turn;
        self.draw_model_lod(&near, model, cam.position + rotation * offset, rotation, Vec3::ZERO, Some(0));
        gl_use_default_material();
    }

    /// Ships too small on screen to see are drawn as a dot in their radar colour
    /// (`flight: {lighting: {distant_dot: px}}`), so far-off craft never vanish.
    fn push_distant_dots(&mut self, world: &World, cam: &SpaceCamera, hide: Option<ShipId>, player: Option<ShipId>) {
        let px = self.lighting.distant_dot;
        let (Some(viewer), true) = (player.and_then(|p| world.get(p)), px > 0.0) else { return };
        let me = viewer.faction;
        let (right, up) = (cam.rotation * Vec3::X, cam.rotation * Vec3::Y);
        // World metres covered by one pixel at distance 1: the screen height spans
        // 2·tan(fov/2) at unit distance.
        let per_px = 2.0 * (cam.fov_y * 0.5).tan() / screen_height().max(1.0);
        for i in 0..world.ships.len() {
            let s = &world.ships[i];
            if !s.alive || Some(world.id_of(i)) == hide || Some(world.id_of(i)) == player {
                continue;
            }
            // Only what the player's sensors show (cloaked ships stay hidden).
            if !crate::sim::systems::on_radar(world, viewer, s) {
                continue;
            }
            let rel = s.position - cam.position;
            let dist = rel.dot(cam.rotation * Vec3::NEG_Z);
            if dist <= 1.0 {
                continue;
            }
            let radius = world.shapes[s.class.0 as usize].radius;
            let size_px = 2.0 * radius / (dist * per_px);
            if size_px >= px {
                continue;
            }
            let colors = world.rules.flight.radar_colors;
            let color = match s.protected_by {
                Some(_) => colors.objective,
                None => colors.of(world.rules.relation(me, s.faction)),
            };
            // Fade in as the ship shrinks, so there is no pop at the threshold.
            let alpha = (1.0 - size_px / px).clamp(0.0, 1.0) * 0.9 + 0.1;
            push_billboard(
                &mut self.glow_vertices,
                &mut self.glow_indices,
                rel,
                px * per_px * dist,
                right,
                up,
                rgb8(color, alpha),
            );
        }
    }

    /// A small 3D marker (used by the model viewer for attachment points).
    pub fn draw_axes(&self, cam: &SpaceCamera, at: Vec3, rot: Quat, size: f32) {
        set_camera(cam);
        let o = at - cam.position;
        draw_line_3d(o, o + rot * Vec3::X * size, RED);
        draw_line_3d(o, o + rot * Vec3::Y * size, GREEN);
        draw_line_3d(o, o + rot * Vec3::NEG_Z * size, BLUE);
    }
}

/// Access to macroquad's low-level GL state for the model-matrix stack.
fn unsafe_gl() -> &'static mut macroquad::prelude::QuadGl {
    unsafe_gl_context().quad_gl
}

/// Access to macroquad's internal GL context (batcher + raw rendering backend).
///
/// This is the project's only non-FFI `unsafe`: `get_internal_gl` is marked unsafe
/// because the returned references must not be held across `next_frame().await`.
fn unsafe_gl_context() -> macroquad::window::InternalGlContext<'static> {
    // SAFETY: called during drawing on the main thread; callers use the references
    // immediately and never keep them past the current frame.
    unsafe { get_internal_gl() }
}

/// Draws with everything outside `r` (logical pixels) cut off.
pub fn clipped(r: [f32; 4], draw: impl FnOnce()) {
    // The GPU counts physical pixels: two for each logical one on a Retina display.
    let px = |v: f32| (v * screen_dpi_scale()).round() as i32;
    unsafe_gl().scissor(Some((px(r[0]), px(r[1]), px(r[2]), px(r[3]))));
    draw();
    unsafe_gl().scissor(None);
}

/// Makes a texture repeat (tile) outside 0..1 instead of clamping to its edge pixels.
fn set_repeat(texture: &Texture2D) {
    let gl = unsafe_gl_context();
    gl.quad_context.texture_set_wrap(texture.raw_miniquad_id(), TextureWrap::Repeat, TextureWrap::Repeat);
}

/// Gives a texture mipmaps and turns on trilinear filtering: the GPU then samples a
/// pre-shrunk copy that matches how small the texture appears on screen (blending
/// between the two nearest sizes), so a texture repeated many times into the distance
/// averages out smoothly instead of shimmering ("aliasing").
fn set_mipmapped(texture: &Texture2D) {
    let gl = unsafe_gl_context();
    let id = texture.raw_miniquad_id();
    gl.quad_context.texture_generate_mipmaps(id);
    gl.quad_context.texture_set_min_filter(
        id,
        macroquad::miniquad::FilterMode::Linear,
        macroquad::miniquad::MipmapFilterMode::Linear,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// GLSL ES links a program only if every uniform declared in both shaders has the
    /// same type *and precision*. A mismatch shows up only at start-up on a real GPU
    /// ("shader error"), so the declarations are compared here.
    #[test]
    fn what_is_built_stands_from_the_top_down() {
        let points = [Vec3::new(3.0, -2.0, 1.0), Vec3::new(0.0, 8.0, 0.0)];
        let there = |done: f32, y: f32| built_plane(points.into_iter(), done).dot(Vec4::new(5.0, y, 5.0, 1.0)) > 0.0;
        assert!(!there(0.0, 8.0) && !there(0.0, -2.0), "nothing yet");
        assert!(there(0.25, 6.0) && !there(0.25, 5.0), "the topmost quarter");
        assert!(there(1.0, 8.0) && there(1.0, -2.0), "all of it");
        assert_eq!(built_plane(std::iter::empty(), 0.5), Vec4::ZERO);
    }

    #[test]
    fn uniforms_shared_by_both_lit_shaders_match_exactly() {
        let uniforms = |src: &str| -> Vec<(String, String)> {
            src.lines()
                .map(str::trim)
                .filter(|l| l.starts_with("uniform "))
                .filter_map(|l| {
                    let decl = l.trim_end_matches(';').to_string();
                    let name = decl.split_whitespace().last()?.to_string();
                    Some((name, decl))
                })
                .collect()
        };
        let vertex = uniforms(&lit_vertex_source());
        let fragment = uniforms(LIT_FRAGMENT);
        let mut shared = 0;
        for (name, decl) in &fragment {
            if let Some((_, v)) = vertex.iter().find(|(n, _)| n == name) {
                shared += 1;
                assert_eq!(v, decl, "uniform {name} differs between the lit shaders");
                // No explicit precision means highp in a vertex shader but the
                // `precision` line's default in a fragment shader: they would differ.
                assert!(
                    decl.contains("mediump") || decl.contains("highp") || decl.contains("lowp"),
                    "{name}: state its precision"
                );
            }
        }
        assert!(shared >= 1, "Light is used by both");
    }

    #[test]
    fn layer_bias_reaches_the_shader() {
        let src = lit_vertex_source();
        assert!(!src.contains("LAYER_BIAS"), "placeholder replaced");
        assert!(src.contains("0.0000038147"));
    }

    #[test]
    fn billboards_and_streaks_build_two_triangles() {
        let (mut v, mut i) = (Vec::new(), Vec::new());
        push_billboard(&mut v, &mut i, Vec3::new(0.0, 0.0, -10.0), 2.0, Vec3::X, Vec3::Y, [255; 4]);
        assert_eq!((v.len(), i.len()), (4, 6));
        assert_eq!(v[2].position, Vec3::new(2.0, 2.0, -10.0));
        push_streak(&mut v, &mut i, Vec3::new(0.0, 0.0, -10.0), Vec3::new(0.0, 0.0, -20.0), 1.0, [255; 4]);
        assert_eq!(i[6..], [4, 5, 6, 4, 6, 7]);
        // A streak pointing straight away from the camera degenerates gracefully.
        assert!(v[4..].iter().all(|x| x.position.is_finite()));
        let side = v[5].position - v[4].position;
        assert!(side.z.abs() < 1e-6, "width is perpendicular to the beam");
    }

    #[test]
    fn specks_keep_a_visible_size_and_leave_room_for_explosions() {
        let (mut v, mut i) = (Vec::new(), Vec::new());
        let axes = [Vec3::X, Vec3::Y];
        let width = |v: &[Vertex]| v[v.len() - 3].position.x - v[v.len() - 4].position.x;
        for (dist, want) in [(1000.0, 4.0), (100.0, 0.5), (1.0, 0.016)] {
            push_speck(&mut v, &mut i, Vec3::new(0.0, 0.0, -dist), 0.5, 0.002, axes, [255; 4]);
            assert!((width(&v) - want).abs() < 1e-3, "{} at {dist} m", width(&v));
        }
        i.resize(SPECK_INDEX_LIMIT, 0);
        push_speck(&mut v, &mut i, Vec3::NEG_Z, 0.5, 0.002, axes, [255; 4]);
        assert_eq!(i.len(), SPECK_INDEX_LIMIT);
    }

    #[test]
    fn colour_helpers_clamp() {
        assert_eq!(rgb8([1.0, 0.5, 2.0], 1.0), [255, 127, 255, 255]);
        assert_eq!(rgb8([1.0, 1.0, 1.0], 0.0), [0, 0, 0, 255]);
    }
}
