//! # UI drawing in the campaign's skin (Stage 6.1)
//!
//! [`Ui`] resolves the campaign's [`Skin`] once — its colours, its nine-slice panel
//! texture and its font — and gives the menu and strategy screens three small drawing
//! helpers: [`Ui::colour`], [`Ui::panel`] and [`Ui::text`]. A screen that draws through
//! these looks like its campaign without knowing anything about it.
//!
//! **Nine-slice.** A panel image is cut by `slice` pixels from each edge into nine
//! pieces: the four corners are drawn at their own size, the four edges stretch along
//! one axis, and the centre stretches both ways — so a frame with ornate corners fits
//! any rectangle ([`nine_slice`] computes the pieces; it is pure and tested).
//!
//! **Sheet fonts** (RQ-UI-03). The skin's `fonts:` are bitmap fonts in a grid sheet
//! (the original's SpritesDLL fonts, or a pack's PNG). Each is uploaded once as a
//! texture with nearest-neighbour filtering — a pixel font must not be smoothed — and
//! [`Ui::draw_glyphs`] copies glyphs out of it to the positions `app::text` computed.

use super::text::{Face, Placed};
use crate::content::skin::{SheetFontDef, Skin};
use crate::content::Content;
use crate::formats::sheetfont::SheetFont;
use crate::hud::glyphs;
use crate::hud::Layout;
use macroquad::prelude::*;

/// A loaded sheet font: its rules, metrics and texture.
pub struct SheetFace {
    pub def: SheetFontDef,
    pub font: SheetFont,
    tex: Texture2D,
}

impl SheetFace {
    /// The font with its placement rules, for `app::text`.
    pub fn face(&self) -> Face<'_> {
        Face {
            font: &self.font,
            // Default anchor: the line's middle (the original's 14 px fonts use 7).
            top: self.def.top.unwrap_or(self.font.line_height as i32 / 2),
            wrap_offset: self.def.wrap_offset,
            spacing: self.def.spacing,
            centre_raise: self.def.centre_raise,
        }
    }
}

/// The resolved skin.
pub struct Ui {
    pub skin: Skin,
    font: Option<Font>,
    panel: Option<Texture2D>,
    sheets: Vec<SheetFace>,
    /// The skin's other images by reference (its dialog's fill, capsules and frame).
    images: Vec<(String, Texture2D)>,
    /// The mouse pointer's pictures, in turn (empty: the system's pointer).
    pointer: Vec<Texture2D>,
    /// The keyboard's and gamepad's focus over the controls drawn with this skin.
    pub focus: super::focus::Focus,
    /// The button under the pointer whose caption runs: its rectangle, since when, and when
    /// it was last drawn. (A `Cell` can be changed through a shared `&Ui`.)
    running: std::cell::Cell<([f32; 4], f64, f64)>,
}

/// The pictures of a skin's mouse pointer. One that cannot be read leaves the system's
/// pointer, which always works.
fn load_pointer(content: &Content, skin: &Skin) -> Vec<Texture2D> {
    let Some(style) = &skin.pointer else { return Vec::new() };
    let load = |r: &String| {
        let mut i = content.load_image(r, skin.pack, false)?;
        // An original picture is keyed by its corner's colour: the last one, for the first is
        // the pointer's tip.
        if r.starts_with("original:") && i.rgba.len() >= 4 {
            let key: [u8; 4] = i.rgba[i.rgba.len() - 4..].try_into().unwrap_or_default();
            i.rgba.chunks_exact_mut(4).filter(|p| **p == key).for_each(|p| p[3] = 0);
        }
        Ok(i)
    };
    match style.images().iter().map(load).collect::<Result<Vec<_>, String>>() {
        Ok(images) => images
            .iter()
            .map(|i| {
                let t = Texture2D::from_rgba8(i.width as u16, i.height as u16, &i.rgba);
                // (Smoothing would blend a key colour into a fringe.)
                let sprite = style.image.starts_with("original:");
                t.set_filter(if sprite { FilterMode::Nearest } else { FilterMode::Linear });
                t
            })
            .collect(),
        Err(e) => {
            eprintln!("skin {}: pointer: {e}", skin.id);
            Vec::new()
        }
    }
}

/// One piece of a nine-slice draw: source rectangle in the image, destination on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub src: [f32; 4],
    pub dst: [f32; 4],
}

/// The nine pieces that draw an `iw × ih` image with corner size `s` (in image pixels,
/// drawn at `scale`) into the rectangle `r` (x, y, w, h). Corners shrink if the
/// rectangle is smaller than two of them.
pub fn nine_slice(iw: f32, ih: f32, s: f32, scale: f32, r: [f32; 4]) -> Vec<Piece> {
    let s = s.min(iw / 2.0).min(ih / 2.0);
    let d = (s * scale).min(r[2] / 2.0).min(r[3] / 2.0);
    let xs_src = [0.0, s, iw - s, iw];
    let ys_src = [0.0, s, ih - s, ih];
    let xs_dst = [r[0], r[0] + d, r[0] + r[2] - d, r[0] + r[2]];
    let ys_dst = [r[1], r[1] + d, r[1] + r[3] - d, r[1] + r[3]];
    let mut out = Vec::with_capacity(9);
    for j in 0..3 {
        for i in 0..3 {
            out.push(Piece {
                src: [xs_src[i], ys_src[j], xs_src[i + 1] - xs_src[i], ys_src[j + 1] - ys_src[j]],
                dst: [xs_dst[i], ys_dst[j], xs_dst[i + 1] - xs_dst[i], ys_dst[j + 1] - ys_dst[j]],
            });
        }
    }
    out
}

/// Draws an image as a frame of any size: its corners keep `slice` pixels, the rest stretches.
pub fn draw_nine_slice(t: &Texture2D, slice: f32, to: [f32; 4], tint: Color) {
    for p in nine_slice(t.width(), t.height(), slice, 1.0, to) {
        if p.dst[2] <= 0.0 || p.dst[3] <= 0.0 {
            continue;
        }
        let params = DrawTextureParams {
            dest_size: Some(vec2(p.dst[2], p.dst[3])),
            source: Some(Rect::new(p.src[0], p.src[1], p.src[2], p.src[3])),
            ..Default::default()
        };
        draw_texture_ex(t, p.dst[0], p.dst[1], tint, params);
    }
}

impl Ui {
    /// The campaign's skin, with its texture and font loaded (a missing one is reported
    /// on stderr and left out: the screens still draw with colours and the default font).
    pub fn load(content: &Content) -> Ui {
        let skin = content.rules.skins.first().cloned().unwrap_or_else(Skin::fallback);
        let panel = skin.panel.as_ref().and_then(|(image, _)| match content.load_image(image, skin.pack, false) {
            Ok(img) => {
                let t = Texture2D::from_rgba8(img.width as u16, img.height as u16, &img.rgba);
                t.set_filter(FilterMode::Linear);
                Some(t)
            }
            Err(e) => {
                eprintln!("skin {}: panel: {e}", skin.id);
                None
            }
        });
        let font = skin.font.as_ref().and_then(|f| {
            match content
                .read_pack_file(skin.pack, f)
                .and_then(|b| load_ttf_font_from_bytes(&b).map_err(|e| format!("{e:?}")))
            {
                Ok(font) => {
                    glyphs::warm_font(&font);
                    Some(font)
                }
                Err(e) => {
                    eprintln!("skin {}: font: {e}", skin.id);
                    None
                }
            }
        });
        let sheets = skin
            .fonts
            .iter()
            .filter_map(|def| match crate::content::skin::load_sheet(content, def, skin.pack) {
                Ok((font, img)) => {
                    let tex = Texture2D::from_rgba8(img.width as u16, img.height as u16, &img.rgba);
                    tex.set_filter(FilterMode::Nearest);
                    Some(SheetFace { def: def.clone(), font, tex })
                }
                Err(e) => {
                    eprintln!("skin {}: font {}: {e}", skin.id, def.name);
                    None
                }
            })
            .collect();
        let images = skin
            .dialog
            .as_ref()
            .map(|d| d.images())
            .unwrap_or_default()
            .into_iter()
            .chain(skin.focus.iter().map(|(image, _)| image.clone()))
            .chain(skin.text_button.iter().flat_map(|t| t.images.iter().flatten().cloned()))
            .filter_map(|r| match content.load_image(&r, skin.pack, false) {
                Ok(mut img) => {
                    let arrows = skin.dialog.as_ref().map(|d| d.rows.up.iter().chain(&d.rows.down));
                    if r.starts_with("original:") && arrows.into_iter().flatten().any(|a| *a == r) {
                        crate::formats::tga::clear_plate(&mut img);
                    }
                    let t = Texture2D::from_rgba8(img.width as u16, img.height as u16, &img.rgba);
                    // Interface art: pixel for pixel, no smoothing of keyed edges.
                    t.set_filter(FilterMode::Nearest);
                    Some((r, t))
                }
                Err(e) => {
                    eprintln!("skin {}: image {r}: {e}", skin.id);
                    None
                }
            })
            .collect();
        let pointer = load_pointer(content, &skin);
        Ui { skin, font, panel, sheets, images, pointer, focus: Default::default(), running: Default::default() }
    }

    /// Whether the skin draws the mouse pointer itself.
    pub fn has_pointer(&self) -> bool {
        !self.pointer.is_empty()
    }

    /// Draws the skin's mouse pointer at `at` (last of all in a frame, so it is on top).
    pub fn draw_pointer(&self, at: Vec2) {
        let (Some(style), false) = (&self.skin.pointer, self.pointer.is_empty()) else { return };
        let frame = (get_time() * f64::from(style.rate)) as usize % self.pointer.len();
        let k = (screen_height() / 480.0).max(1.0);
        let size = DrawTextureParams { dest_size: Some(vec2(style.size[0], style.size[1]) * k), ..Default::default() };
        let corner = at - vec2(style.hot[0], style.hot[1]) * k;
        draw_texture_ex(&self.pointer[frame], corner.x, corner.y, WHITE, size);
    }

    /// An image of the skin (loaded at start) by its reference.
    pub fn image(&self, reference: &str) -> Option<&Texture2D> {
        self.images.iter().find(|(r, _)| r == reference).map(|(_, t)| t)
    }

    /// The skin's own mark of the focus (`skins.<id>.focus`) and its corner size.
    pub fn focus_image(&self) -> Option<(&Texture2D, f32)> {
        let (image, slice) = self.skin.focus.as_ref()?;
        Some((self.image(image)?, *slice))
    }

    /// A sheet font of the skin by name.
    pub fn sheet(&self, name: &str) -> Option<&SheetFace> {
        self.sheets.iter().find(|s| s.def.name == name)
    }

    /// Draws glyphs placed in a design space (`app::text`) through its layout, tinted
    /// (white keeps the sheet's own colours, as the original draws them).
    pub fn draw_glyphs(&self, sheet: &SheetFace, glyphs: &[Placed], layout: &Layout, tint: Color) {
        let size = sheet.font.size as f32;
        for p in glyphs {
            let Some(g) = sheet.font.glyph(p.glyph) else { continue };
            if g.width == 0 {
                continue;
            }
            let r = layout.rect([p.x as f32, p.y as f32, g.width as f32, size]);
            draw_texture_ex(
                &sheet.tex,
                r[0],
                r[1],
                tint,
                DrawTextureParams {
                    dest_size: Some(vec2(r[2], r[3])),
                    source: Some(Rect::new(g.x as f32, g.y as f32, g.width as f32, size)),
                    ..Default::default()
                },
            );
        }
    }

    /// A colour of the skin by role (`background`, `panel`, `border`, `text`, `dim`,
    /// `accent`, `highlight`).
    pub fn colour(&self, role: &str) -> Color {
        let c = self.skin.colour(role);
        Color::new(c[0], c[1], c[2], c[3])
    }

    /// A panel: the skin's nine-slice frame, or its panel colour with a border line.
    pub fn panel(&self, x: f32, y: f32, w: f32, h: f32) {
        match (&self.panel, &self.skin.panel) {
            (Some(t), Some((_, s))) => {
                draw_nine_slice(t, *s, [x, y, w, h], WHITE);
            }
            _ => {
                draw_rectangle(x, y, w, h, self.colour("panel"));
                draw_rectangle_lines(x, y, w, h, 1.5, self.colour("border"));
            }
        }
    }

    /// Text in the skin's font (or the default one) in a colour role.
    pub fn text(&self, s: &str, x: f32, y: f32, size: f32, role: &str) {
        self.text_in(s, x, y, size, self.colour(role));
    }

    /// Text in the skin's font in any colour.
    pub fn text_in(&self, s: &str, x: f32, y: f32, size: f32, colour: Color) {
        match &self.font {
            Some(f) => {
                draw_text_ex(
                    s,
                    x,
                    y,
                    TextParams {
                        font: Some(f),
                        font_size: glyphs::snap(size) as u16,
                        color: colour,
                        ..Default::default()
                    },
                );
            }
            None => {
                glyphs::draw_text(s, x, y, size, colour);
            }
        }
    }

    /// A line of text centred in `r`; one too long for it is cut at its edges, and runs along
    /// while `under` (the pointer is on it) says so.
    pub fn text_fitted(&self, s: &str, r: [f32; 4], size: f32, colour: Color, under: bool) {
        let (tw, y) = (self.measure(s, size), r[1] + r[3] * 0.5 + size * 0.35);
        let inner = [r[0] + 4.0, r[1], (r[2] - 8.0).max(1.0), r[3]];
        if tw <= inner[2] {
            self.text_in(s, r[0] + (r[2] - tw) * 0.5, y, size, colour);
            return;
        }
        let x = inner[0] - self.run_along(inner, tw - inner[2], under);
        crate::render::clipped(inner, || self.text_in(s, x, y, size, colour));
    }

    /// How far the text in `r`, too long by `over` pixels, has run (`widgets::marquee`).
    pub fn run_along(&self, r: [f32; 4], over: f32, under: bool) -> f32 {
        if !under {
            return 0.0;
        }
        let now = get_time();
        let (at, since, last) = self.running.get();
        // Another button, or this one after the pointer was away: from the start.
        let since = if at == r && now - last < 0.25 { since } else { now };
        self.running.set((r, since, now));
        super::widgets::marquee(over, (now - since) as f32)
    }

    /// The width of a line of text.
    pub fn measure(&self, s: &str, size: f32) -> f32 {
        match &self.font {
            Some(f) => measure_text(s, Some(f), glyphs::snap(size) as u16, 1.0).width,
            None => glyphs::width(s, size),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nine_slices_keep_corners_and_stretch_the_rest() {
        let p = nine_slice(64.0, 64.0, 16.0, 1.0, [100.0, 50.0, 300.0, 200.0]);
        assert_eq!(p.len(), 9);
        assert_eq!(p[0].dst, [100.0, 50.0, 16.0, 16.0], "top-left corner at its own size");
        assert_eq!(p[0].src, [0.0, 0.0, 16.0, 16.0]);
        assert_eq!(p[4].dst, [116.0, 66.0, 268.0, 168.0], "the centre stretches");
        assert_eq!(p[8].dst, [384.0, 234.0, 16.0, 16.0], "bottom-right corner");
        // The pieces cover the rectangle exactly.
        let area: f32 = p.iter().map(|q| q.dst[2] * q.dst[3]).sum();
        assert!((area - 300.0 * 200.0).abs() < 1e-3);
        // A rectangle smaller than two corners: the corners shrink to fit.
        let small = nine_slice(64.0, 64.0, 16.0, 1.0, [0.0, 0.0, 20.0, 20.0]);
        assert_eq!(small[0].dst[2], 10.0);
    }
}
