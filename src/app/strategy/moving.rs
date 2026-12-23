//! # Controls that move: scroll arrows, films that play once, covers that open
//!
//! Three small things several screens share. [`StrategyScreen::scroll_arrow`] is a list's or
//! a text's arrow, which repeats while held. [`film_frame`] is the frame of an `anim` with
//! `once: true`, such as a door that opens when the screen does. [`Cover`] is a button with
//! `frames:`: a cover over it opens when the mouse first comes near, and stays open.

use super::*;
use crate::content::screens::{Arrow, WidgetDef};
use crate::hud::Layout;

/// The frame of a film of `n` frames, one every `interval` ticks, that began at tick `delay`:
/// it stays on its last, or goes on from `then[0]`, one every `then[1]` ticks.
pub fn film_frame(ticks: u64, delay: u32, interval: u32, n: usize, then: Option<[u32; 2]>) -> usize {
    let k = (ticks.saturating_sub(delay as u64) / interval.max(1) as u64) as usize;
    match then {
        _ if k < n => k,
        Some([from, every]) if (from as usize) < n => {
            let since = ticks - delay as u64 - n as u64 * interval.max(1) as u64;
            from as usize + (since / every.max(1) as u64) as usize % (n - from as usize)
        }
        _ => n.saturating_sub(1),
    }
}

/// Since when a button's cover opens, in ticks; `None`: it is shut.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Cover(Option<u64>);

impl Cover {
    /// The frame shown at `ticks`; `near` is whether the mouse is over it.
    pub fn frame(&mut self, near: bool, ticks: u64, interval: u32, n: usize) -> usize {
        if near && self.0.is_none() {
            self.0 = Some(ticks);
        }
        self.0.map_or(0, |t| film_frame(ticks.saturating_sub(t), 0, interval, n, None))
    }
}

impl StrategyScreen {
    /// Draws the scroll arrow `k` (0 up, 1 down) and says whether it scrolls now: once when it
    /// is pressed, then again and again while held (20 ticks, then every 5).
    #[allow(clippy::too_many_arguments)] // one arrow's whole situation; a struct would only rename it
    pub(super) fn scroll_arrow(
        &mut self,
        ctx: &AppContext,
        arrow: &Arrow,
        k: usize,
        enabled: bool,
        pack: usize,
        layout: &Layout,
        input: &Input,
    ) -> bool {
        // A `pos` arrow takes its size from its first image.
        let mut ar = arrow.rect;
        if ar[2] == 0.0 {
            if let Some(t) = arrow.images.first().and_then(|i| self.image_keyed(ctx, i, pack, true)) {
                (ar[2], ar[3]) = (t.width(), t.height());
            }
        }
        let sr = layout.rect(ar);
        let inside = widgets::contains(sr, input.mouse);
        let (pressed, held) = (enabled && input.clicked && inside, input.down && inside);
        let ticks = (get_time() * 60.0) as u64;
        let fire = self.arrows[k].update(ticks, pressed, held, 20, 5);
        if pressed {
            play_ui(ctx, None, ctx.ui.skin.sounds.arrow.as_deref());
        }
        let state = match (enabled, held) {
            (false, _) => 2,
            (_, true) => 1,
            _ => 0,
        };
        let img = arrow.images.get(state).or(if state == 2 { None } else { arrow.images.first() }).cloned();
        match img.and_then(|i| self.image_keyed(ctx, &i, pack, true)) {
            Some(tex) => {
                let size = DrawTextureParams { dest_size: Some(vec2(sr[2], sr[3])), ..Default::default() };
                draw_texture_ex(&tex, sr[0], sr[1], WHITE, size);
            }
            None if inside && enabled => {
                draw_rectangle_lines(sr[0], sr[1], sr[2], sr[3], 1.0, Color::new(1.0, 1.0, 0.6, 0.6))
            }
            None => {}
        }
        fire && enabled
    }

    /// A covered button's picture (`frames:`): the cover's, then `images.down` while pressed.
    pub(super) fn covered(
        &mut self,
        key: (usize, usize),
        wd: &WidgetDef,
        inside: bool,
        pressed: bool,
        ticks: u64,
    ) -> Option<String> {
        let k = self.covers.entry(key).or_default().frame(inside, ticks, wd.interval, wd.frames.len());
        let down = wd.images[1].as_ref().filter(|_| pressed && k + 1 == wd.frames.len());
        down.or(wd.frames.get(k)).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_waits_plays_once_and_stays_or_goes_on() {
        let at = |t, then| film_frame(t, 10, 2, 4, then);
        assert_eq!([0, 10, 12, 17, 18, 99].map(|t| at(t, None)), [0, 0, 1, 3, 3, 3]);
        // Frames 2 and 3 in turn, five ticks each, once the film is over at tick 18.
        assert_eq!([17, 18, 22, 23, 28].map(|t| at(t, Some([2, 5]))), [3, 2, 2, 3, 2]);
        assert_eq!((film_frame(5, 0, 1, 0, None), film_frame(50, 0, 1, 3, Some([7, 1]))), (0, 2));
    }

    #[test]
    fn a_cover_opens_once_and_stays_open() {
        let mut c = Cover::default();
        assert_eq!((c.frame(false, 50, 2, 3), c.frame(true, 60, 2, 3)), (0, 0));
        assert_eq!((c.frame(false, 63, 2, 3), c.frame(true, 90, 2, 3)), (1, 2));
    }
}
