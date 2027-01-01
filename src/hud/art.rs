//! # Instrument pictures
//!
//! The textures behind a cockpit's `art:` mapping ([`CockpitArt`]), loaded **once** when
//! a battle starts and kept for its length. A picture that cannot be loaded is reported
//! and left out; its instrument is then drawn by the engine, so bad or missing art never
//! stops a battle.

use crate::content::rules::{ArtPiece, CockpitArt};
use crate::content::Content;
use crate::formats::tga;
use macroquad::prelude::*;

/// One instrument's loaded pictures.
pub struct Pictures {
    pub frames: Vec<Texture2D>,
    /// Size in design pixels, when the pack says it.
    size: Option<[f32; 2]>,
    pub rate: f32,
}

impl Pictures {
    /// Draws picture `frame` centred on `centre`, at `scale` screen pixels per design pixel.
    pub fn draw(&self, frame: usize, centre: Vec2, scale: f32) {
        let Some(tex) = self.frames.get(frame.min(self.frames.len().saturating_sub(1))) else { return };
        let [w, h] = self.size.unwrap_or([tex.width(), tex.height()]);
        let dest = vec2(w, h) * scale;
        let params = DrawTextureParams { dest_size: Some(dest), ..Default::default() };
        draw_texture_ex(tex, centre.x - dest.x * 0.5, centre.y - dest.y * 0.5, WHITE, params);
    }
}

/// The pictures of one cockpit's instruments. `Default` is "none": everything drawn.
#[derive(Default)]
pub struct ArtTextures {
    pub radar_front: Option<Pictures>,
    pub radar_rear: Option<Pictures>,
    pub gauges: Option<Pictures>,
    pub speed: Option<Pictures>,
    pub speed_number_at: Option<[f32; 2]>,
    pub shields_fore: Option<Pictures>,
    pub shields_aft: Option<Pictures>,
    pub armor_fore: Option<Pictures>,
    pub armor_aft: Option<Pictures>,
    pub hull: Option<Pictures>,
    /// Behind every MFD page.
    pub screen: Option<Pictures>,
    pub missile_warning: Option<Pictures>,
    pub ecm: Option<Pictures>,
    pub link: Option<Pictures>,
    pub beam_charge: Option<Pictures>,
    /// Interference on the scopes, and each instrument's pictures as it breaks.
    pub noise: Option<Pictures>,
    pub broken: std::collections::HashMap<String, Pictures>,
}

/// Loads one picture. The original's instrument pictures are cut out by their corner
/// colour; a pack's own picture uses its alpha channel.
pub fn load_picture(content: &Content, reference: &str, pack: usize) -> Result<Texture2D, String> {
    let mut img = content.load_image(reference, pack, false)?;
    if reference.starts_with("original:") && img.rgba.get(3).is_some_and(|a| *a != 0) {
        tga::key_corner(&mut img);
        // Black under the holes: filtering would bleed the key colour round the edges.
        for p in img.rgba.chunks_exact_mut(4).filter(|p| p[3] == 0) {
            p[..3].fill(0);
        }
    }
    let tex = Texture2D::from_rgba8(img.width as u16, img.height as u16, &img.rgba);
    tex.set_filter(FilterMode::Linear);
    Ok(tex)
}

impl ArtTextures {
    /// Loads everything `art` names; `pack` is where the cockpit was defined.
    pub fn load(content: &Content, art: &CockpitArt, pack: usize) -> ArtTextures {
        let load = |piece: &Option<ArtPiece>| {
            let p = piece.as_ref()?;
            let frames: Result<Vec<_>, String> = p.frames.iter().map(|r| load_picture(content, r, pack)).collect();
            // All or nothing: with a frame missing, every reading after it would be wrong.
            let frames = frames.map_err(|e| eprintln!("cockpit art: {e}")).ok()?;
            Some(Pictures { frames, size: p.size, rate: p.rate })
        };
        ArtTextures {
            radar_front: load(&art.radar_front),
            radar_rear: load(&art.radar_rear),
            gauges: load(&art.gauges),
            speed: load(&art.speed),
            speed_number_at: art.speed_number_at,
            shields_fore: load(&art.shields.shields_fore),
            shields_aft: load(&art.shields.shields_aft),
            armor_fore: load(&art.shields.armor_fore),
            armor_aft: load(&art.shields.armor_aft),
            hull: load(&art.shields.hull),
            screen: art.screen.as_ref().and_then(|s| load(&s.image)),
            missile_warning: load(&art.missile_warning),
            ecm: load(&art.ecm),
            link: load(&art.link),
            beam_charge: load(&art.beam_charge),
            noise: load(&art.noise),
            broken: art.broken.iter().filter_map(|(k, p)| Some((k.clone(), load(&Some(p.clone()))?))).collect(),
        }
    }

    /// Whether any picture of the shield display was loaded.
    pub fn has_shields(&self) -> bool {
        [&self.shields_fore, &self.shields_aft, &self.armor_fore, &self.armor_aft, &self.hull]
            .iter()
            .any(|p| p.is_some())
    }
}
