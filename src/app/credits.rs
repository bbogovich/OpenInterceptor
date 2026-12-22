//! # The credits roll (Stage 6.2)
//!
//! The campaign's credit lines (`campaign.credits.lines`) and then the engine's scroll
//! up over a starfield, headings (lines starting `#`) in the skin's accent colour. It
//! ends when the last line has scrolled off, or on Esc/Enter. A campaign that names a
//! credits film (`credits.video`) plays that instead (the menu sends it to the video
//! player); the roll then only stands in for a film that cannot be played.
//!
//! With `credits.screen` the lines roll through the `info` widget of a pack's own screen,
//! fading in at its foot and out at its top.

use super::pages::{caption, Facts, Look, Page};
use super::AppContext;
use crate::content::screens::{UiAction, WidgetDef};
use crate::render::camera::SpaceCamera;
use glam::{Quat, Vec3};
use macroquad::prelude::*;

/// Scroll speed, in screen heights per second.
const SPEED: f32 = 0.06;

/// The credits screen.
pub struct Credits {
    lines: Vec<String>,
    time: f32,
    /// The pack's own screen, if it has one with an `info` widget.
    page: Option<Page>,
}

/// The credits have nothing to tell their page: any button leaves.
struct NoFacts;

impl Facts for NoFacts {
    fn look(&self, _: &UiAction) -> Look {
        Look { usable: true, on: false }
    }
    fn value(&self, _: &str) -> Option<String> {
        None
    }
    fn level(&self, _: &str) -> f32 {
        0.0
    }
}

/// Where line `i` of `n` is (its baseline, pixels from the top) after `t` seconds on a
/// screen `h` high with lines `line` apart: the roll starts just below the screen and
/// moves up. Pure, so it is tested.
pub fn line_y(i: usize, t: f32, h: f32, line: f32) -> f32 {
    h + line + i as f32 * line - t * SPEED * h
}

/// Whether the roll is over: its last line has passed the top.
pub fn finished(n: usize, t: f32, h: f32, line: f32) -> bool {
    line_y(n.saturating_sub(1), t, h, line) < -line
}

/// How solid a line of height `line` with its middle at `y` is in a window from `top` to
/// `foot`: 0 at the edges (it is never drawn across them), 1 from a line and a half inside.
pub fn solidity(y: f32, top: f32, foot: f32, line: f32) -> f32 {
    let inside = (y - top).min(foot - y) - line * 0.5;
    (inside / line).clamp(0.0, 1.0)
}

impl Credits {
    /// Builds the credits from the loaded packs.
    pub fn new(ctx: &AppContext) -> Credits {
        let credits = &ctx.content.rules.credits;
        let page = Page::find(ctx, credits.screen.as_deref()).filter(|p| p.list().is_some());
        Credits { lines: credits.roll(), time: 0.0, page }
    }

    /// One frame; `true` when over.
    pub fn frame(&mut self, ctx: &mut AppContext) -> bool {
        if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Enter) || ctx.input.clicked || {
            use crate::input::gamepad::Button;
            let raw = ctx.devices.read();
            let before = raw.pad_previous.unwrap_or_default();
            let hit = |b| raw.pad.is_some_and(|p| p.button(b) && !before.button(b));
            hit(Button::A) || hit(Button::B) || hit(Button::Back) || hit(Button::Start)
        } {
            return true;
        }
        self.time += get_frame_time().min(0.1);
        if self.page.is_some() {
            return self.roll_on_page(ctx);
        }
        let (sw, sh) = (screen_width(), screen_height());
        let line = (sh * 0.05).clamp(24.0, 48.0);
        clear_background(ctx.ui.colour("background"));
        let cam = SpaceCamera::new(Vec3::ZERO, Quat::from_rotation_x(self.time * 0.004), 1.0, sw / sh.max(1.0));
        ctx.renderer.draw_sky(&cam, ctx.content.rules.menu.starfield_seed, Vec3::new(-0.5, 0.6, 0.6));
        gl_use_default_material();
        set_default_camera();
        let ui = &ctx.ui;
        for (i, l) in self.lines.iter().enumerate() {
            let y = line_y(i, self.time, sh, line);
            if y < -line || y > sh + line {
                continue;
            }
            let (text, size, colour) = match l.strip_prefix('#') {
                Some(h) => (h.trim(), line * 0.75, ui.colour("accent")),
                None => (l.as_str(), line * 0.6, ui.colour("text")),
            };
            let w = ui.measure(text, size);
            ui.text_in(text, (sw - w) * 0.5, y, size, colour);
        }
        finished(self.lines.len(), self.time, sh, line)
    }

    /// The roll through the `info` widget of the pack's screen, in its design units.
    fn roll_on_page(&mut self, ctx: &AppContext) -> bool {
        let Some(page) = &mut self.page else { return true };
        page.draw(ctx, &NoFacts);
        // (`new` keeps only a page that has the widget.)
        let Some((wd, layout)) = page.list() else { return true };
        let [x, top, w, h] = wd.rect;
        let line = wd.list.row_height.unwrap_or(16.0);
        let mut glyphs = Vec::new();
        for (i, l) in self.lines.iter().enumerate() {
            let y = top + line_y(i, self.time, h, line);
            let alpha = solidity(y, top, top + h, line);
            if alpha <= 0.0 {
                continue;
            }
            let (text, colour) = match l.strip_prefix('#') {
                Some(h) => (h.trim(), ctx.ui.colour("accent")),
                None => (l.as_str(), wd.colour.map_or(ctx.ui.colour("text"), |c| Color::new(c[0], c[1], c[2], c[3]))),
            };
            let at = WidgetDef {
                rect: [x, y - line * 0.5, w, line],
                at: Some([x + w * 0.5, y]),
                align: "centre".into(),
                ..wd.clone()
            };
            caption(ctx, &at, text, Color { a: colour.a * alpha, ..colour }, &layout, &mut glyphs);
        }
        finished(self.lines.len(), self.time, h, line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_fades_before_it_would_cross_the_edge() {
        // A window from 100 to 200 with lines 10 high.
        assert_eq!(solidity(105.0, 100.0, 200.0, 10.0), 0.0, "touching the top");
        assert_eq!(solidity(195.0, 100.0, 200.0, 10.0), 0.0, "touching the foot");
        assert_eq!(solidity(110.0, 100.0, 200.0, 10.0), 0.5);
        assert_eq!(solidity(150.0, 100.0, 200.0, 10.0), 1.0);
        assert_eq!(solidity(300.0, 100.0, 200.0, 10.0), 0.0, "outside");
    }

    #[test]
    fn the_roll_rises_from_below_and_ends_off_the_top() {
        assert!(line_y(0, 0.0, 600.0, 30.0) > 600.0, "starts below the screen");
        assert!(line_y(0, 10.0, 600.0, 30.0) < line_y(0, 5.0, 600.0, 30.0), "and moves up");
        assert!(!finished(10, 1.0, 600.0, 30.0));
        // Ten lines: the last starts 630 + 270 below the top, and leaves after
        // (900 + 30) / (0.06 × 600) ≈ 25.8 s.
        assert!(!finished(10, 25.0, 600.0, 30.0));
        assert!(finished(10, 26.5, 600.0, 30.0));
    }
}
