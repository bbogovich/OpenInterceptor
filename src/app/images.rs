//! # Interface images: loaded once, drawn every frame
//!
//! The screens laid out by packs ([`crate::content::screens`]) name their pictures by
//! reference. [`Images`] turns a reference into a texture the first time it is drawn and
//! keeps it; an image that cannot be loaded is reported once and then left out, so a
//! missing picture never stops a screen.

use super::AppContext;
use macroquad::prelude::*;
use std::collections::HashMap;

/// What of a picture is made transparent when it is loaded.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Cut {
    Nothing,
    /// Its corner's colour.
    Corner,
    /// That, and the black plate round a scroll arrow.
    Plate,
}

/// The textures of one screen's pictures: by pack, cut and feather (two packs may each have a
/// `textures/map.png`), then by reference. (`None`: it failed to load.) Two maps, so that a
/// look-up, which happens for every picture in every frame, needs no new `String`.
#[derive(Default)]
pub struct Images(HashMap<(usize, Cut, u8), HashMap<String, Option<Texture2D>>>);

impl Images {
    /// The image `reference` of pack `pack`. `key` makes its corner colour transparent (the
    /// original's button sprites, such as the scroll arrows, carry their key colour in
    /// their corners).
    pub fn get(&mut self, ctx: &AppContext, reference: &str, pack: usize, key: bool) -> Option<Texture2D> {
        self.feathered(ctx, reference, pack, key, 0)
    }

    /// The picture of a scroll arrow: an original one without the black plate it is painted on.
    pub fn arrow(&mut self, ctx: &AppContext, reference: &str, pack: usize) -> Option<Texture2D> {
        let cut = if reference.starts_with("original:") { Cut::Plate } else { Cut::Corner };
        self.load(ctx, reference, pack, cut, 0)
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
        self.load(ctx, reference, pack, if key { Cut::Corner } else { Cut::Nothing }, feather)
    }

    /// The texture as it was made before, or made now.
    fn load(&mut self, ctx: &AppContext, reference: &str, pack: usize, cut: Cut, feather: u8) -> Option<Texture2D> {
        let known = self.0.entry((pack, cut, feather)).or_default();
        if let Some(t) = known.get(reference) {
            return t.clone();
        }
        let t = match ctx.content.load_image(reference, pack, false) {
            Ok(mut i) => {
                if cut != Cut::Nothing {
                    crate::formats::tga::key_corner(&mut i);
                }
                if cut == Cut::Plate {
                    crate::formats::tga::clear_plate(&mut i);
                }
                if feather > 0 {
                    crate::formats::tga::feather(&mut i, feather);
                }
                let t = Texture2D::from_rgba8(i.width as u16, i.height as u16, &i.rgba);
                // A keyed sprite is sampled pixel by pixel: smoothing would blend its
                // (transparent) key colour into a visible fringe.
                let sprite = cut != Cut::Nothing || reference.contains("sprite#");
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
