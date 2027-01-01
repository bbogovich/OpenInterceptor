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
    /// Its top left corner on the cockpit picture, when the pack says it.
    pub at: Option<[f32; 2]>,
    pub random: bool,
}

impl Pictures {
    /// Draws picture `frame` over the instrument whose rectangle is `on` on the cockpit picture
    /// and `r` here: where the pack puts it, else centred.
    pub fn draw_over(&self, frame: usize, on: [f32; 4], r: [f32; 4], scale: f32) {
        let Some(tex) = self.frames.get(frame.min(self.frames.len().saturating_sub(1))) else { return };
        let [w, h] = self.size.unwrap_or([tex.width(), tex.height()]);
        let centre = match self.at {
            Some([x, y]) => vec2(r[0], r[1]) + (vec2(x + w * 0.5, y + h * 0.5) - vec2(on[0], on[1])) * scale,
            None => vec2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5),
        };
        self.draw(frame, centre, scale);
    }

    /// Draws picture `frame` centred on `centre`, at `scale` screen pixels per design pixel.
    pub fn draw(&self, frame: usize, centre: Vec2, scale: f32) {
        let Some(tex) = self.frames.get(frame.min(self.frames.len().saturating_sub(1))) else { return };
        let [w, h] = self.size.unwrap_or([tex.width(), tex.height()]);
        let dest = vec2(w, h) * scale;
        let params = DrawTextureParams { dest_size: Some(dest), ..Default::default() };
        draw_texture_ex(tex, centre.x - dest.x * 0.5, centre.y - dest.y * 0.5, WHITE, params);
    }
}

/// For every row of a picture, the columns inside the outline of what is painted on it: the
/// tightest shape without dents round all of its opaque pixels. A screen's picture may be no more
/// than a grid of lines with nothing between them; this finds the glass.
fn outline(img: &tga::Image) -> Vec<Option<(f32, f32)>> {
    let w = img.width as usize;
    let painted = |y: usize, x: &usize| img.rgba[(y * w + x) * 4 + 3] > 0;
    let rows: Vec<(f32, f32, f32)> = (0..img.height as usize)
        .filter_map(|y| {
            let first = (0..w).find(|x| painted(y, x))?;
            let last = (0..w).rev().find(|x| painted(y, x))?;
            Some((y as f32, first as f32, last as f32))
        })
        .collect();
    // Between any two painted rows the straight lines that join their ends lie inside, too.
    (0..img.height as usize)
        .map(|y| {
            let y = y as f32;
            let mut widest: Option<(f32, f32)> = None;
            for a in rows.iter().filter(|a| a.0 <= y) {
                for b in rows.iter().filter(|b| b.0 >= y) {
                    let t = if b.0 > a.0 { (y - a.0) / (b.0 - a.0) } else { 0.0 };
                    let (l, r) = (a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t);
                    widest = Some(widest.map_or((l, r), |(wl, wr)| (wl.min(l), wr.max(r))));
                }
            }
            widest
        })
        .collect()
}

/// Noise the shape of a screen: `tile` side by side inside the [`outline`] of `screen`. The
/// original's noise has empty edges, which would show as a grid; they are cut off.
fn noise_on(screen: &tga::Image, tile: &tga::Image) -> tga::Image {
    let (tw, th) = (tile.width as usize, tile.height as usize);
    let dark = |x: usize, y: usize| {
        let p = &tile.rgba[(y * tw + x) * 4..][..4];
        p[3] == 0 || p[..3].iter().all(|c| *c < 12)
    };
    // From the first to the last row or column that is not almost empty all along.
    let lit = |n: usize, m: usize, at: &dyn Fn(usize, usize) -> bool| {
        let line = |i: &usize| (0..m).filter(|k| at(*i, *k)).count() * 10 < m * 9;
        let first = (0..n).find(line).unwrap_or(0);
        first..(0..n).rev().find(line).map_or(n, |l| l + 1)
    };
    let columns = lit(tw, th, &|x, y| dark(x, y));
    let rows = lit(th, tw, &|y, x| dark(x, y));
    let width = screen.width as usize;
    let mut out = tga::Image { width: screen.width, height: screen.height, rgba: vec![0; screen.rgba.len()] };
    for (y, inside) in outline(screen).into_iter().enumerate() {
        let Some((l, r)) = inside else { continue };
        for x in l.round() as usize..=(r.round() as usize).min(width - 1) {
            let from = ((rows.start + y % rows.len()) * tw + columns.start + x % columns.len()) * 4;
            let to = (y * width + x) * 4;
            out.rgba[to..to + 3].copy_from_slice(&tile.rgba[from..from + 3]);
            out.rgba[to + 3] = 255;
        }
    }
    out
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
    /// Each instrument while it fails, and when it is broken (`flight.cockpit_faults`).
    pub failing: std::collections::HashMap<String, Pictures>,
    pub smashed: std::collections::HashMap<String, Pictures>,
    /// What the five parts of the shield display flash with when hit.
    pub struck: [Option<Pictures>; 5],
}

/// Loads one picture's pixels. The original's instrument pictures are cut out by their corner
/// colour; a pack's own picture uses its alpha channel.
fn load_cut_out(content: &Content, reference: &str, pack: usize) -> Result<tga::Image, String> {
    let mut img = content.load_image(reference, pack, false)?;
    if reference.starts_with("original:") && img.rgba.get(3).is_some_and(|a| *a != 0) {
        tga::key_corner(&mut img);
        // Black under the holes: filtering would bleed the key colour round the edges.
        for p in img.rgba.chunks_exact_mut(4).filter(|p| p[3] == 0) {
            p[..3].fill(0);
        }
    }
    Ok(img)
}

fn texture(img: &tga::Image) -> Texture2D {
    let tex = Texture2D::from_rgba8(img.width as u16, img.height as u16, &img.rgba);
    tex.set_filter(FilterMode::Linear);
    tex
}

/// Loads one picture onto the graphics card (see [`load_cut_out`]).
pub fn load_picture(content: &Content, reference: &str, pack: usize) -> Result<Texture2D, String> {
    Ok(texture(&load_cut_out(content, reference, pack)?))
}

impl ArtTextures {
    /// Loads everything `art` names; `pack` is where the cockpit was defined.
    pub fn load(content: &Content, art: &CockpitArt, pack: usize) -> ArtTextures {
        let load = |piece: &Option<ArtPiece>| {
            let p = piece.as_ref()?;
            let frames: Result<Vec<_>, String> = p.frames.iter().map(|r| load_picture(content, r, pack)).collect();
            // All or nothing: with a frame missing, every reading after it would be wrong.
            let frames = frames.map_err(|e| eprintln!("cockpit art: {e}")).ok()?;
            Some(Pictures { frames, size: p.size, rate: p.rate, at: p.at, random: p.random })
        };
        let all = |by_name: &std::collections::HashMap<String, ArtPiece>| {
            by_name.iter().filter_map(|(k, p)| Some((k.clone(), load(&Some(p.clone()))?))).collect()
        };
        let mut failing: std::collections::HashMap<String, Pictures> = all(&art.failing);
        // A failing centre screen: its noise is cut to the shape of the screen.
        let screen = art.screen.as_ref().and_then(|s| s.image.as_ref()).and_then(|i| i.frames.first());
        if let (Some(screen), Some(noise)) = (screen, art.failing.get("mfd")) {
            let shapes = load_cut_out(content, screen, pack).and_then(|shape| {
                let tiles: Result<Vec<tga::Image>, String> =
                    noise.frames.iter().map(|r| load_cut_out(content, r, pack)).collect();
                Ok(tiles?.iter().map(|t| texture(&noise_on(&shape, t))).collect::<Vec<_>>())
            });
            if let (Ok(frames), Some(p)) = (shapes, failing.get_mut("mfd")) {
                p.frames = frames;
            }
        }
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
            broken: all(&art.broken),
            failing,
            smashed: all(&art.smashed),
            struck: std::array::from_fn(|i| load(&art.shields.struck[i])),
        }
    }

    /// Whether any picture of the shield display was loaded.
    pub fn has_shields(&self) -> bool {
        [&self.shields_fore, &self.shields_aft, &self.armor_fore, &self.armor_aft, &self.hull]
            .iter()
            .any(|p| p.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_fills_the_screens_glass_without_a_grid() {
        // A 3 x 3 tile whose first column and last row are empty.
        let grey = |v: u8| [v, v, v, if v == 0 { 0 } else { 255 }];
        let tile = [[0, 90, 91], [0, 92, 93], [0, 0, 0]].concat().into_iter().flat_map(grey).collect();
        let tile = tga::Image { width: 3, height: 3, rgba: tile };
        // A screen of 5 x 3 with three painted dots: the ends of its top row, the middle of its last.
        let mut screen = tga::Image { width: 5, height: 3, rgba: vec![0; 60] };
        for (x, y) in [(0, 0), (4, 0), (2, 2)] {
            screen.rgba[(y * 5 + x) * 4 + 3] = 255;
        }
        let out = noise_on(&screen, &tile);
        let row = |y: usize| (0..5).map(|x| out.rgba[(y * 5 + x) * 4]).collect::<Vec<_>>();
        assert_eq!([row(0), row(1), row(2)], [vec![90, 91, 90, 91, 90], vec![0, 93, 92, 93, 0], vec![0, 0, 90, 0, 0]]);
        assert!(out.rgba.chunks(4).all(|p| (p[3] == 255) == (p[0] > 0)), "nothing shows outside the glass");
    }
}
