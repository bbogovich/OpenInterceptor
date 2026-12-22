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
//!    at start-up, before any other texture exists — the only growth happens then.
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

/// Every font size the app draws text at, smallest first. Fixed sizes used by menus
/// are on the ladder; fitted HUD text is snapped down to it. 64 is the reference size
/// [`crate::hud::draw`] measures text widths at.
pub const SIZES: [u16; 22] = [8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 26, 28, 30, 32, 36, 40, 48, 56, 64];

/// The largest size in [`SIZES`] not above `size` (the smallest if `size` is below all).
pub fn snap(size: f32) -> f32 {
    SIZES.iter().rev().map(|&s| s as f32).find(|&s| s <= size).unwrap_or(SIZES[0] as f32)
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
    // Drawing makes the atlas upload its (now final-size) image as a new texture.
    // Off-screen and transparent: nothing appears.
    draw_text(".", -1000.0, -1000.0, SIZES[0] as f32, BLANK);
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
    fn the_first_glyph_is_as_wide_on_every_screen() {
        for dpi in [1.0, 1.5, 2.0, 3.0] {
            // 32 points wide at size 64, so half its size.
            let pixels = wide_size(32.0, dpi) as f32 * 0.5 * dpi;
            assert!((2048.0..4090.0).contains(&pixels), "{pixels} at {dpi}");
        }
        assert!(wide_size(0.0, 0.0) > 0, "no division by zero");
    }
}
