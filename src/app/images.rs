//! # Interface images: loaded once, drawn every frame
//!
//! The screens laid out by packs ([`crate::content::screens`]) name their pictures by
//! reference. [`Images`] turns a reference into a texture the first time it is drawn and
//! keeps it; an image that cannot be loaded is reported once and then left out, so a
//! missing picture never stops a screen.

use super::AppContext;
use macroquad::prelude::*;
use std::collections::HashMap;

/// The textures of one screen's pictures: by pack, keyed or not and feather (two packs may each have a
/// `textures/map.png`), then by reference. (`None`: it failed to load.) Two maps, so that a
/// look-up, which happens for every picture in every frame, needs no new `String`.
#[derive(Default)]
pub struct Images(HashMap<(usize, bool, u8), HashMap<String, Option<Texture2D>>>);

impl Images {
    /// The image `reference` of pack `pack`. `key` makes its corner colour transparent (the
    /// original's button sprites, such as the scroll arrows, carry their key colour in
    /// their corners).
    pub fn get(&mut self, ctx: &AppContext, reference: &str, pack: usize, key: bool) -> Option<Texture2D> {
        self.feathered(ctx, reference, pack, key, 0)
    }

    /// The same with its edge fading out over `feather` pixels.
    pub fn feathered(
        &mut self,
        ctx: &AppContext,
        reference: &str,
        pack: usize,
        key: bool,
        feather: u8,
    ) -> Option<Texture2D> {
        let known = self.0.entry((pack, key, feather)).or_default();
        if let Some(t) = known.get(reference) {
            return t.clone();
        }
        let t = match ctx.content.load_image(reference, pack, false) {
            Ok(mut i) => {
                if key {
                    crate::formats::tga::key_corner(&mut i);
                }
                if feather > 0 {
                    crate::formats::tga::feather(&mut i, feather);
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
        known.insert(reference.to_string(), t.clone());
        t
    }
}
