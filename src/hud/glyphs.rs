//! # Text sizes and the glyph cache
//!
//! macroquad draws text from a *glyph atlas*: one texture holding every character it
//! has drawn so far, at every size. A character at a size it has not seen yet is
//! rasterised into the atlas on first use, and when the atlas is full it doubles in
//! size — which means deleting its GPU texture and creating a bigger one.
//!
//! That rebuild is the problem this module exists for. In miniquad 0.4.8 deleting a
//! texture does not clear the backend's record of which texture is bound
//! (`delete_texture` has `clear_texture_bindings` commented out). If the atlas grows in
//! the middle of a frame, after other textures have been bound, the backend can be left
//! believing the atlas is bound when the GPU holds a deleted texture: every glyph then
//! samples nothing and text draws as dark boxes, for the rest of the run.
//!
//! The cure is to never let the atlas grow mid-frame:
//!
//! 1. Text is drawn only at the sizes in [`SIZES`] ([`snap`] rounds down to one), so
//!    the set of glyphs is bounded instead of one set per fractional fitted size.
//! 2. [`warm`] puts every printable ASCII character at every size into the atlas once,
//!    at start-up, before any other texture exists — the only growth happens then. The
//!    accented letters of western Europe go in at the fewer sizes of [`ACCENT_SIZES`].
//! 3. All text of the built-in font goes through [`draw_text`] and [`width`] here, which keep
//!    to those sizes and characters. macroquad's own functions of the same purpose would add
//!    a glyph for whatever they are given: until app 0.22.136 the menus and the mission editor
//!    did, at sizes that follow the window's, and could end the program (see below).
//!
//! Growing has a second fault, so it is kept to the moment the atlas is still empty. In
//! macroquad 0.4.14 a glyph that ends exactly one pixel before a row's end is put in the row and then
//! found to be out of bounds, and the atlas doubles though it is far from full. Every
//! doubling packs all glyphs again in the random order of a `HashMap`, which can meet the
//! same case again: most starts wasted some memory, and about one in seventy doubled up to
//! 32768 × 32768 pixels, more than a texture may have, and ended the program. So [`warm`]
//! first adds one very wide, flat glyph: the empty atlas grows to its final size at once,
//! and the rest go in without packing anything again.
//!
//! The rest go in in the same order at every start, so whether one of them meets that pixel
//! depends only on the first glyph's width. [`WIDE`] was chosen by replaying the packing with
//! the same font and rasteriser: with it none does at screen scales of 1, 1.25, 1.5, 1.75, 2,
//! 2.25, 2.5 and 3. Changing [`SIZES`], [`WIDE`] or macroquad needs the replay again (the
//! docs site's debugging page has the steps).

use macroquad::prelude::*;
use std::borrow::Cow;

/// Every font size the app draws text at, smallest first. Fixed sizes used by menus
/// are on the ladder; fitted HUD text is snapped down to it. 64 is the reference size
/// [`crate::hud::draw`] measures text widths at.
pub const SIZES: [u16; 22] = [8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 26, 28, 30, 32, 36, 40, 48, 56, 64];

/// The sizes of [`SIZES`] that also hold the accented letters: all of them at every size do
/// not fit without a growth on some screen scale. A text with such a letter keeps to these.
const ACCENT_SIZES: [u16; 8] = [10, 13, 16, 20, 26, 32, 48, 64];

/// The largest size in [`SIZES`] not above `size` (the smallest if `size` is below all).
pub fn snap(size: f32) -> f32 {
    snap_to(&SIZES, size)
}

/// The largest of `sizes` (smallest first) not above `size`, or the smallest.
fn snap_to(sizes: &[u16], size: f32) -> f32 {
    sizes.iter().rev().map(|&s| f32::from(s)).find(|&s| s <= size).unwrap_or(f32::from(sizes[0]))
}

/// Whether [`warm`] put this character in the atlas: `Some(false)` as plain ASCII,
/// `Some(true)` as an accented letter or sign (Latin-1), `None` not at all.
fn held(c: char) -> Option<bool> {
    match c {
        ' '..='~' => Some(false),
        '\u{a1}'..='\u{ff}' => Some(true),
        _ => None,
    }
}

/// What to draw for `s` at about `size` with glyphs the atlas already has: the text (a character
/// it lacks becomes `?`), the glyphs' size, and the scale that makes up for a size above the
/// largest. `Cow` ("clone on write") borrows `s` as it is in the usual case and holds a new
/// `String` only when something had to be replaced, so ordinary text costs no allocation.
fn fit(s: &str, size: f32) -> (Cow<'_, str>, u16, f32) {
    let text = if s.chars().all(|c| held(c).is_some()) {
        Cow::Borrowed(s)
    } else {
        Cow::Owned(s.chars().map(|c| if held(c).is_some() { c } else { '?' }).collect())
    };
    let accents = text.chars().any(|c| held(c) == Some(true));
    let glyph = snap_to(if accents { &ACCENT_SIZES } else { &SIZES }, size);
    let largest = f32::from(SIZES[SIZES.len() - 1]);
    (text, glyph as u16, (size / largest).max(1.0))
}

/// Draws `s` in the built-in font, its baseline starting at `(x, y)`, at `size` rounded down
/// to a size of the atlas. Use this in place of macroquad's function of the same name.
pub fn draw_text(s: &str, x: f32, y: f32, size: f32, color: Color) {
    let (text, font_size, font_scale) = fit(s, size);
    draw_text_ex(&text, x, y, TextParams { font_size, font_scale, color, ..Default::default() });
}

/// The width [`draw_text`] gives `s` at `size`. Use this in place of macroquad's `measure_text`.
pub fn width(s: &str, size: f32) -> f32 {
    let (text, font_size, font_scale) = fit(s, size);
    measure_text(&text, None, font_size, font_scale).width
}

/// The printable ASCII characters (space to tilde): everything the app's text uses.
fn printable() -> String {
    (' '..='~').collect()
}

/// The width in pixels of the glyph that sets the atlas's size: over half of 4096, so the
/// atlas doubles from its 512 to 4096, which holds every size of [`SIZES`] on a 3× screen.
/// The exact value matters: see the module's text.
const WIDE: f32 = 2877.0;

/// The font size at which a glyph `width` wide at size 64 is [`WIDE`] pixels on a screen
/// with `dpi` pixels per point.
fn wide_size(width: f32, dpi: f32) -> u16 {
    // (A width or scale of nothing would divide by zero; the font has neither.)
    (64.0 * WIDE / (width.max(1.0) * dpi.max(0.5))) as u16
}

/// Fills the glyph atlas with every printable character at every size in [`SIZES`] and
/// lets it rebuild its texture once. Call at start-up, before any other texture is
/// created or bound.
pub fn warm() {
    let all = printable();
    // The underscore: as wide as any letter and low, so it costs little of the height.
    let one = measure_text("_", None, 64, 1.0).width;
    measure_text("_", None, wide_size(one, screen_dpi_scale()), 1.0);
    for &size in &SIZES {
        // Measuring rasterises the glyphs into the atlas image (no GPU work yet).
        measure_text(&all, None, size, 1.0);
    }
    let accents: String = ('\u{a1}'..='\u{ff}').collect();
    for &size in &ACCENT_SIZES {
        measure_text(&accents, None, size, 1.0);
    }
    // Drawing makes the atlas upload its (now final-size) image as a new texture.
    // Off-screen and transparent: nothing appears.
    draw_text(".", -1000.0, -1000.0, SIZES[0] as f32, BLANK);
}

/// Fills a skin's own font the same way when it is loaded, so that it does not grow while a
/// frame is drawn. (Its glyphs are not ours to replay, so a growth here cannot be ruled out.)
pub fn warm_font(font: &Font) {
    let one = measure_text("_", Some(font), 64, 1.0).width;
    measure_text("_", Some(font), wide_size(one, screen_dpi_scale()), 1.0);
    let all = printable();
    for &size in &SIZES {
        measure_text(&all, Some(font), size, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_snap_down_onto_the_ladder() {
        assert_eq!(snap(20.0), 20.0);
        assert_eq!(snap(21.7), 20.0);
        assert_eq!(snap(3.0), 8.0, "below the ladder: the smallest size");
        assert_eq!(snap(500.0), 64.0);
        assert!(SIZES.windows(2).all(|w| w[0] < w[1]), "ascending");
        assert_eq!(printable().len(), 95);
    }

    #[test]
    fn text_keeps_to_glyphs_the_atlas_has() {
        // Whatever a window's height makes of a size, only sizes of the ladder are asked for.
        for tenth in 0..2000 {
            let size = tenth as f32 / 10.0;
            assert!(SIZES.contains(&fit("Orders", size).1), "{size}");
            assert!(ACCENT_SIZES.contains(&fit("Ordres à suivre", size).1), "{size}");
        }
        assert!(ACCENT_SIZES.iter().all(|s| SIZES.contains(s)));
        assert!(matches!(fit("Orders", 17.0), (Cow::Borrowed("Orders"), 16, 1.0)), "plain text is not copied");
        assert_eq!(fit("5 → 6\n", 20.0).0, "5 ? 6?", "a character it lacks");
        let (_, glyph, scale) = fit("TITLE", 84.0);
        assert_eq!(glyph as f32 * scale, 84.0, "above the largest size: scaled up");
    }

    /// macroquad's own text functions add glyphs for any size they are given; only this module
    /// (and `app::ui`, for a skin's font file) may call them.
    #[test]
    fn no_other_module_draws_text_past_the_atlas() {
        fn walk(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).expect("the crate's sources").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("hud/glyphs.rs") {
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    let skin = path.ends_with("app/ui.rs");
                    let own = text.contains("glyphs::draw_text") || text.contains("glyphs::{self, draw_text");
                    for (n, line) in text.lines().enumerate() {
                        let bare = line.contains("draw_text(")
                            && !line.contains("text::draw_text(")
                            && !line.contains("fn draw_text(");
                        // `app::text` has a function of this name for the skins' bitmap fonts.
                        let bare = bare && !own && !path.ends_with("app/text.rs");
                        let past = line.contains("measure_text(") || line.contains("draw_text_ex(");
                        if bare || (past && !skin) {
                            found.push(format!("{}:{}", path.display(), n + 1));
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
        assert!(found.is_empty(), "use hud::glyphs::draw_text and width: {found:?}");
    }

    #[test]
    fn the_first_glyph_is_as_wide_on_every_screen() {
        for dpi in [1.0, 1.5, 2.0, 3.0] {
            // 32 points wide at size 64, so half its size.
            let pixels = wide_size(32.0, dpi) as f32 * 0.5 * dpi;
            assert!((2048.0..4090.0).contains(&pixels), "{pixels} at {dpi}");
        }
        assert!(wide_size(0.0, 0.0) > 0, "no division by zero");
    }
}
