//! # Interface images: loaded once, drawn every frame
//!
//! The screens laid out by packs ([`crate::content::screens`]) name their pictures by
//! reference. [`Images`] turns a reference into a texture the first time it is drawn and
//! keeps it; an image that cannot be loaded is reported once and then left out, so a
//! missing picture never stops a screen.

use super::AppContext;
use macroquad::prelude::*;
use std::collections::HashMap;

/// The textures of one screen's pictures, by reference. (`None`: it failed to load.)
#[derive(Default)]
pub struct Images(HashMap<String, Option<Texture2D>>);

impl Images {
    /// The image `reference` of pack `pack`. `key` makes its corner colour transparent (the
    /// original's button sprites, such as the scroll arrows, carry their key colour in
    /// their corners).
    pub fn get(&mut self, ctx: &AppContext, reference: &str, pack: usize, key: bool) -> Option<Texture2D> {
        // The keyed and plain versions are different textures: cache them apart.
        let cache = if key { format!("keyed:{reference}") } else { reference.to_string() };
        if let Some(t) = self.0.get(&cache) {
            return t.clone();
        }
        let t = match ctx.content.load_image(reference, pack, false) {
            Ok(mut i) => {
                if key {
                    crate::formats::tga::key_corner(&mut i);
                }
                let t = Texture2D::from_rgba8(i.width as u16, i.height as u16, &i.rgba);
                // A keyed sprite is sampled pixel by pixel: smoothing would blend its
                // (transparent) key colour into a visible fringe.
                let sprite = key || reference.contains("sprite#");
                t.set_filter(if sprite { FilterMode::Nearest } else { FilterMode::Linear });
                Some(t)
            }
            Err(e) => {
                eprintln!("screen image {reference}: {e}");
                None
            }
        };
        self.0.insert(cache, t.clone());
        t
    }
}
