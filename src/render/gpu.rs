//! # Preparing models for the GPU
//!
//! A [`Model`](crate::model::Model) stores each LOD as one vertex list shared by all of
//! its material groups, with `u32` indices. macroquad's `Mesh` wants something slightly
//! different: **one mesh per texture**, **`u16` indices** (so at most 65 536 vertices),
//! and no more vertices than one draw-call buffer holds.
//!
//! [`split_lod`] does that conversion once, at load time — a pure function, tested
//! below. [`ModelCache`] then uploads the result (textures included) and keeps it, so
//! each model and texture is loaded once per session however many ships use it.

use crate::content::Content;
use crate::model::{Model, ModelLod, ModelVertex};
use macroquad::prelude::{Mesh, Texture2D, Vertex};
use std::collections::HashMap;
use std::rc::Rc;

/// Largest chunk sent in one draw (must fit the window's draw-call capacity).
pub const MAX_CHUNK_VERTICES: usize = 16_000;

/// Most indices sent in one draw. The window's index capacity is 30 000 (`main.rs`), and
/// macroquad silently *drops* whatever is beyond it. A mesh whose triangles share
/// vertices (a terrain grid: about six indices per vertex) reaches this limit long
/// before the vertex limit, so both are checked.
pub const MAX_CHUNK_INDICES: usize = 28_000;

/// A CPU-side chunk ready to become a `Mesh`.
#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    pub texture: Option<String>,
    /// From [`MaterialGroup::overlay`](crate::model::MaterialGroup::overlay).
    pub overlay: bool,
    pub vertices: Vec<ModelVertex>,
    pub indices: Vec<u16>,
}

/// Splits one LOD into per-texture chunks with local `u16` indices.
pub fn split_lod(lod: &ModelLod) -> Vec<Chunk> {
    let mut out = Vec::new();
    for group in &lod.groups {
        let empty = || Chunk {
            texture: group.texture.clone(),
            overlay: group.overlay,
            vertices: Vec::new(),
            indices: Vec::new(),
        };
        let mut chunk = empty();
        // Maps a LOD-wide vertex index to its index inside the current chunk.
        let mut remap: HashMap<u32, u16> = HashMap::new();
        for tri in group.indices.chunks_exact(3) {
            // Start a new chunk if this triangle might not fit.
            if chunk.vertices.len() + 3 > MAX_CHUNK_VERTICES || chunk.indices.len() + 3 > MAX_CHUNK_INDICES {
                out.push(std::mem::replace(&mut chunk, empty()));
                remap.clear();
            }
            for &v in tri {
                let local = *remap.entry(v).or_insert_with(|| {
                    chunk.vertices.push(lod.vertices[v as usize]);
                    (chunk.vertices.len() - 1) as u16
                });
                chunk.indices.push(local);
            }
        }
        if !chunk.indices.is_empty() {
            out.push(chunk);
        }
    }
    out
}

/// One LOD on the GPU.
pub struct GpuLod {
    pub switch_distance: f32,
    pub meshes: Vec<Mesh>,
    /// `overlay[i]` is true if `meshes[i]` holds flagged overlay faces.
    pub overlay: Vec<bool>,
}

/// A model on the GPU.
pub struct GpuModel {
    pub radius: f32,
    pub lods: Vec<GpuLod>,
    /// Engine glow points (model space), computed once at load so drawing glows each
    /// frame allocates nothing: rear-facing attachments, else the back centre.
    pub engines: Vec<glam::Vec3>,
    /// The CPU model is kept for collision shapes and the model viewer's statistics.
    pub model: Model,
    /// The lines of its wire picture ([`GpuModel::edges`]), worked out when first asked for.
    edges: std::cell::OnceCell<Vec<[glam::Vec3; 2]>>,
}

/// The edges that make out a shape: each once, and not those between two triangles that lie in
/// one plane (the diagonal of a square says nothing about the thing).
fn outline_edges(triangles: impl Iterator<Item = [glam::Vec3; 3]>) -> Vec<[glam::Vec3; 2]> {
    // Corners are compared by place, to a millimetre: a model repeats a corner for each texture.
    let key = |p: glam::Vec3| (p * 1000.0).round().as_ivec3().to_array();
    // Edge → its ends, the normal of the first triangle on it, and whether it shows.
    let mut edges: std::collections::BTreeMap<[[i32; 3]; 2], ([glam::Vec3; 2], glam::Vec3, bool)> = Default::default();
    for t in triangles {
        let normal = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (ka, kb) = (key(a), key(b));
            if ka == kb {
                continue;
            }
            let k = if ka < kb { [ka, kb] } else { [kb, ka] };
            // Seen from one triangle only, it is a rim and shows; a second one in the same
            // plane hides it again.
            edges.entry(k).and_modify(|e| e.2 = e.1.dot(normal) < 0.995).or_insert(([a, b], normal, true));
        }
    }
    edges.into_values().filter(|e| e.2).map(|e| e.0).collect()
}

impl GpuModel {
    /// The lines of its wire picture, in model space.
    pub fn edges(&self) -> &[[glam::Vec3; 2]] {
        self.edges.get_or_init(|| self.model.lods.first().map_or(vec![], |l| outline_edges(l.triangles())))
    }

    /// The LOD to draw at `distance` metres.
    pub fn lod(&self, distance: f32) -> &GpuLod {
        &self.lods[self.lod_index(distance)]
    }

    /// Index of the LOD to draw at `distance` metres (the last one beyond every switch
    /// distance). `GpuModel::lods` and `model.lods` share indices.
    pub fn lod_index(&self, distance: f32) -> usize {
        self.lods.iter().position(|l| distance < l.switch_distance).unwrap_or(self.lods.len().saturating_sub(1))
    }
}

/// Where engine glows go: attachments facing backwards (+Z), or the back centre.
pub fn engine_points(model: &Model) -> Vec<glam::Vec3> {
    let rear: Vec<glam::Vec3> = model.attachments.iter().filter(|a| a.forward.z > 0.5).map(|a| a.position).collect();
    if rear.is_empty() {
        vec![glam::Vec3::new(0.0, 0.0, model.bounds_max.z * 0.95)]
    } else {
        rear
    }
}

/// Converts an engine vertex to macroquad's layout.
fn to_vertex(v: &ModelVertex) -> Vertex {
    // The normal's spare w component carries the overlay layer to the shader.
    Vertex { position: v.position, uv: v.uv, color: v.color, normal: v.normal.extend(v.layer as f32) }
}

/// Loads and caches GPU models and textures.
///
/// `Rc` (*reference counted*) lets several ships hold the same `GpuModel` cheaply. It
/// is the single-threaded cousin of `Arc`; rendering happens on one thread, so the
/// cheaper `Rc` is the right choice.
#[derive(Default)]
pub struct ModelCache {
    models: HashMap<(String, usize), Option<Rc<GpuModel>>>,
    textures: HashMap<(String, usize), Option<Texture2D>>,
    /// Problems met while loading (shown in the developer overlay and logged).
    pub errors: Vec<String>,
}

impl ModelCache {
    /// Gets (loading on first use) the model behind an asset reference.
    pub fn get(&mut self, content: &Content, reference: &str, pack: usize, scale: f32) -> Option<Rc<GpuModel>> {
        let key = (format!("{reference}@{scale}"), pack);
        if let Some(m) = self.models.get(&key) {
            return m.clone();
        }
        let loaded = match content.load_model(reference, pack, scale) {
            Ok(model) => Some(Rc::new(self.upload(content, model, pack))),
            Err(e) => {
                self.errors.push(format!("{reference}: {e}"));
                None
            }
        };
        self.models.insert(key, loaded.clone());
        loaded
    }

    /// Like [`ModelCache::get`], with some textures replaced (a model set's damage level
    /// or state). Each distinct set of swaps is loaded and cached once.
    pub fn get_variant(
        &mut self,
        content: &Content,
        reference: &str,
        pack: usize,
        scale: f32,
        swaps: &crate::content::looks::Swaps,
    ) -> Option<Rc<GpuModel>> {
        if swaps.is_empty() {
            return self.get(content, reference, pack, scale);
        }
        let tag: Vec<String> = swaps.iter().map(|(a, b)| format!("{a}>{b}")).collect();
        let key = (format!("{reference}@{scale}#{}", tag.join(",")), pack);
        if let Some(m) = self.models.get(&key) {
            return m.clone();
        }
        let loaded = match content.load_model(reference, pack, scale) {
            Ok(mut model) => {
                for lod in &mut model.lods {
                    for g in &mut lod.groups {
                        let Some(t) = &g.texture else { continue };
                        let k = crate::content::looks::texture_key(t);
                        if let Some((_, new)) = swaps.iter().find(|(name, _)| *name == k) {
                            g.texture = Some(new.clone());
                        }
                    }
                }
                Some(Rc::new(self.upload(content, model, pack)))
            }
            Err(e) => {
                self.errors.push(format!("{reference}: {e}"));
                None
            }
        };
        self.models.insert(key, loaded.clone());
        loaded
    }

    pub fn texture(&mut self, content: &Content, name: &str, pack: usize) -> Option<Texture2D> {
        let key = (name.to_ascii_lowercase(), pack);
        if let Some(t) = self.textures.get(&key) {
            return t.clone();
        }
        let tex = match content.load_texture(name, pack) {
            Ok(img) => {
                let t = Texture2D::from_rgba8(img.width as u16, img.height as u16, &img.rgba);
                t.set_filter(macroquad::prelude::FilterMode::Linear);
                super::set_repeat(&t);
                Some(t)
            }
            Err(e) => {
                self.errors.push(format!("texture {name}: {e}"));
                None
            }
        };
        self.textures.insert(key, tex.clone());
        tex
    }

    /// Prepares a terrain detail texture: loads it (once, into the same cache the meshes
    /// use, so the terrain mesh then finds it there) and gives it mipmaps, so its many
    /// repeats in the distance average out instead of shimmering. Mipmaps need sides that
    /// are powers of two on older GPUs (OpenGL ES 2, WebGL 1); other sizes are left
    /// without them and reported.
    pub fn prepare_detail_texture(&mut self, content: &Content, name: &str, pack: usize) {
        let Some(t) = self.texture(content, name, pack) else { return };
        // `u32::is_power_of_two`: exactly one bit set (1, 2, 4, 8…).
        if (t.width() as u32).is_power_of_two() && (t.height() as u32).is_power_of_two() {
            super::set_mipmapped(&t);
        } else {
            self.errors.push(format!(
                "texture {name}: {}x{} is not a power of two; it will shimmer in the distance",
                t.width(),
                t.height()
            ));
        }
    }

    /// Uploads a model built in code (a terrain mesh) rather than loaded from a pack.
    pub fn upload_model(&mut self, content: &Content, model: Model, pack: usize) -> Rc<GpuModel> {
        Rc::new(self.upload(content, model, pack))
    }

    /// Like [`ModelCache::upload_model`], for a big mesh that is only ever drawn (baked
    /// terrain scatter): the CPU copy of its vertices and triangles is dropped after the
    /// upload instead of being kept for collision, halving its memory. `GpuModel::model`
    /// then keeps only the name, radius and bounds.
    pub fn upload_draw_only(&mut self, content: &Content, model: Model, pack: usize) -> Rc<GpuModel> {
        let mut gpu = self.upload(content, model, pack);
        for lod in &mut gpu.model.lods {
            // `Vec::new()` does not allocate: assigning it frees the old buffers.
            lod.vertices = Vec::new();
            lod.groups = Vec::new();
            lod.faces = Vec::new();
        }
        Rc::new(gpu)
    }

    fn upload(&mut self, content: &Content, model: Model, pack: usize) -> GpuModel {
        let mut lods = Vec::with_capacity(model.lods.len());
        for lod in &model.lods {
            let chunks = split_lod(lod);
            let overlay = chunks.iter().map(|c| c.overlay).collect();
            let meshes = chunks
                .into_iter()
                .map(|c| Mesh {
                    vertices: c.vertices.iter().map(to_vertex).collect(),
                    indices: c.indices,
                    texture: c.texture.as_deref().and_then(|t| self.texture(content, t, pack)),
                })
                .collect();
            lods.push(GpuLod { switch_distance: lod.switch_distance, meshes, overlay });
        }
        GpuModel { radius: model.radius, lods, engines: engine_points(&model), model, edges: Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MaterialGroup;
    use glam::{Vec2, Vec3};

    fn vertex(i: u32) -> ModelVertex {
        ModelVertex { position: Vec3::splat(i as f32), normal: Vec3::Y, uv: Vec2::ZERO, color: [255; 4], layer: 0 }
    }

    #[test]
    fn a_wire_picture_has_each_edge_once_and_no_diagonals() {
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        // A square of two triangles, and a third one standing up from its right side.
        let [a, b, c, d, e] = [p(0., 0., 0.), p(1., 0., 0.), p(1., 1., 0.), p(0., 1., 0.), p(1., 0., 1.)];
        let edges = outline_edges([[a, b, c], [a, c, d], [b, e, c]].into_iter());
        assert_eq!(edges.len(), 6, "four sides and two more, without the diagonal: {edges:?}");
        assert!(!edges.contains(&[a, c]) && !edges.contains(&[c, a]));
    }

    #[test]
    fn groups_become_chunks_with_local_indices() {
        let lod = ModelLod {
            switch_distance: 10.0,
            vertices: (0..6).map(vertex).collect(),
            groups: vec![
                MaterialGroup { texture: Some("a".into()), indices: vec![0, 1, 2, 2, 1, 3], overlay: false },
                MaterialGroup { texture: None, indices: vec![3, 4, 5], overlay: true },
            ],
            faces: vec![],
        };
        let chunks = split_lod(&lod);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].vertices.len(), 4, "shared vertices are not duplicated");
        assert_eq!(chunks[0].indices, vec![0, 1, 2, 2, 1, 3]);
        assert_eq!(chunks[1].indices, vec![0, 1, 2], "indices restart in each chunk");
        assert_eq!(chunks[1].vertices[0].position, Vec3::splat(3.0));
        assert_eq!(chunks[1].texture, None);
        assert!(!chunks[0].overlay && chunks[1].overlay, "the overlay flag follows the group");
    }

    #[test]
    fn engines_use_rear_attachments_or_the_back_centre() {
        use crate::model::Attachment;
        let mut m = Model {
            name: "m".into(),
            radius: 5.0,
            bounds_min: Vec3::splat(-1.0),
            bounds_max: Vec3::new(1.0, 1.0, 4.0),
            lods: vec![],
            attachments: vec![Attachment { name: None, position: Vec3::X, forward: Vec3::NEG_Z, up: None }],
            instruments: Vec::new(),
        };
        assert_eq!(engine_points(&m), vec![Vec3::new(0.0, 0.0, 3.8)], "front-facing attachment ignored");
        m.attachments.push(Attachment { name: None, position: Vec3::new(0.0, 0.0, 4.0), forward: Vec3::Z, up: None });
        assert_eq!(engine_points(&m), vec![Vec3::new(0.0, 0.0, 4.0)]);
    }

    #[test]
    fn huge_groups_are_split() {
        let n = MAX_CHUNK_VERTICES as u32 + 300;
        let lod = ModelLod {
            switch_distance: 1.0,
            vertices: (0..n).map(vertex).collect(),
            groups: vec![MaterialGroup { texture: None, indices: (0..n - n % 3).collect(), overlay: false }],
            faces: vec![],
        };
        let chunks = split_lod(&lod);
        assert_eq!(chunks.len(), 2);
        assert!(chunks.iter().all(|c| c.vertices.len() <= MAX_CHUNK_VERTICES));
        let total: usize = chunks.iter().map(|c| c.indices.len()).sum();
        assert_eq!(total as u32, n - n % 3);
    }

    #[test]
    fn shared_vertex_grids_are_split_by_index_count() {
        // A 100 × 100 grid: 10 000 shared vertices but 58 806 indices, about twice what one
        // draw takes; every index must still be drawn, in chunks small enough.
        let n = 100u32;
        let indices: Vec<u32> = (0..n - 1)
            .flat_map(|r| {
                (0..n - 1).flat_map(move |c| {
                    let a = r * n + c;
                    [a, a + n, a + 1, a + 1, a + n, a + n + 1]
                })
            })
            .collect();
        let lod = ModelLod {
            switch_distance: 1.0,
            vertices: (0..n * n).map(vertex).collect(),
            groups: vec![MaterialGroup { texture: None, indices: indices.clone(), overlay: false }],
            faces: vec![],
        };
        let chunks = split_lod(&lod);
        assert!(chunks.len() >= 3, "{} chunks", chunks.len());
        assert!(chunks.iter().all(|c| c.indices.len() <= MAX_CHUNK_INDICES && c.vertices.len() <= MAX_CHUNK_VERTICES));
        assert_eq!(chunks.iter().map(|c| c.indices.len()).sum::<usize>(), indices.len());
    }
}
