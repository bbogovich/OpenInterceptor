//! # Menu pages laid out by a pack
//!
//! The main menu, its options and load pages, the simulator's setup, the credits and the
//! endings can each be drawn with a screen of the campaign's packs (`campaign.menu.screen`,
//! `options_screen`, `load_screen`, `simulator_screen`, `campaign.credits.screen`,
//! `endings.<id>.screen`), as the strategy screens are. A [`Page`] is such a screen: it draws the pictures, texts,
//! gauges and buttons, and says which button the mouse is over.
//!
//! What the widgets *mean* belongs to the menu that owns the page, so drawing asks it
//! through the trait [`Facts`]. (A trait is a list of functions a type promises to have;
//! `&dyn Facts` is "some value that has them", whichever menu it is.)

use super::images::Images;
use super::strategy::{draw_widget_image, sheet_text};
use super::ui::Ui;
use super::{text, AppContext};
use crate::content::screens::{ListOp, ScreenLayout, UiAction, WidgetDef, WidgetKind};
use crate::hud::Layout;
use macroquad::prelude::*;

/// How a button looks now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    pub usable: bool,
    /// Chosen with the keys (or lit because what it opens is open).
    pub on: bool,
}

/// What a menu tells the page it is drawn with.
pub trait Facts {
    /// How the button with this action looks.
    fn look(&self, action: &UiAction) -> Look;
    /// The text of a `value` widget; `None` when the menu has no such value.
    fn value(&self, name: &str) -> Option<String>;
    /// Where a `gauge` stands, 0 to 1.
    fn level(&self, name: &str) -> f32;
}

/// A menu page's screen.
pub struct Page {
    screen: ScreenLayout,
    images: Images,
    /// The buttons drawn last frame, in window pixels: what the mouse points at.
    buttons: Vec<(UiAction, [f32; 4])>,
    /// The scrolled text shown (a `text` widget with a `value:`) and its first line shown.
    text: String,
    line: usize,
}

/// Which of `frames` pictures shows a gauge at `level` (0 to 1): the first and the last at
/// the ends, the others spread evenly between.
pub fn frame_of(level: f32, frames: usize) -> usize {
    (level.clamp(0.0, 1.0) * frames.saturating_sub(1) as f32).round() as usize
}

impl Page {
    /// The page for screen `id`; `None` without an id or when no pack has that screen.
    pub fn find(ctx: &AppContext, id: Option<&str>) -> Option<Page> {
        let screen = ctx.content.rules.screens.iter().find(|s| Some(s.id.as_str()) == id)?.clone();
        Some(Page { screen, images: Images::default(), buttons: Vec::new(), text: String::new(), line: 0 })
    }

    /// The buttons' actions, in the order written.
    pub fn actions(&self) -> impl Iterator<Item = &UiAction> {
        self.screen.items.iter().filter(|w| w.kind == WidgetKind::Button).filter_map(|w| w.action.as_ref())
    }

    /// `list(text_up)`, `list(text_down)`: scrolls the page's text. Whether `action` was one.
    pub fn scroll(&mut self, action: &UiAction) -> bool {
        match action {
            UiAction::List(ListOp::TextUp) => self.line = self.line.saturating_sub(1),
            // (Held to the text's end when it is drawn.)
            UiAction::List(ListOp::TextDown) => self.line += 1,
            _ => return false,
        }
        true
    }

    /// The action of the button at `mouse` (as last drawn; the topmost if two overlap).
    pub fn at(&self, mouse: Vec2) -> Option<&UiAction> {
        self.buttons.iter().rev().find(|(_, r)| super::widgets::contains(*r, mouse)).map(|(a, _)| a)
    }

    /// Where the buttons of the menu's `items` were drawn, in their order. One that cannot
    /// be used now has an empty rectangle, so the places still match the items.
    pub fn title_hits<T: PartialEq>(&self, items: &[T], item_of: fn(&UiAction) -> Option<T>) -> Vec<[f32; 4]> {
        let place = |i: &T| self.buttons.iter().find(|(a, _)| item_of(a).as_ref() == Some(i)).map(|(_, r)| *r);
        items.iter().map(|i| place(i).unwrap_or([0.0; 4])).collect()
    }

    /// The `info` widget, where the menu's rows go, and the space it is written in.
    pub fn list(&self) -> Option<(&WidgetDef, Layout)> {
        self.screen.items.iter().find(|w| w.kind == WidgetKind::Info).map(|w| (w, self.layout()))
    }

    /// The design space scaled into the window.
    pub fn layout(&self) -> Layout {
        let [w, h] = self.screen.design;
        Layout::new(vec2(screen_width(), screen_height()), vec2(w, h))
    }

    /// Whether the screen is a dialog: a box over whatever was drawn before it.
    pub fn is_dialog(&self) -> bool {
        self.screen.dialog
    }

    /// The screen's id.
    pub fn id(&self) -> &str {
        &self.screen.id
    }

    /// The usable buttons as last drawn: what each does and where it is, in window pixels.
    pub fn places(&self) -> impl Iterator<Item = &(UiAction, [f32; 4])> {
        self.buttons.iter()
    }

    /// The screen's design size.
    pub fn design(&self) -> [f32; 2] {
        self.screen.design
    }

    /// Draws the screen (all but the rows of its `info` widget).
    pub fn draw(&mut self, ctx: &AppContext, facts: &dyn Facts) {
        if !self.screen.dialog {
            clear_background(ctx.ui.colour("background"));
        }
        let layout = self.layout();
        let pack = self.screen.pack;
        if let Some(f) = self.screen.frame {
            super::caption::dialog_frame(&ctx.ui, f.map(|v| v as i32), self.screen.frame_style, &layout, None);
        }
        if let Some(t) = self.screen.background.as_ref().and_then(|b| self.images.get(ctx, b, pack, false)) {
            let r = layout.full();
            let size = DrawTextureParams { dest_size: Some(vec2(r[2], r[3])), ..Default::default() };
            draw_texture_ex(&t, r[0], r[1], WHITE, size);
        }
        let mouse = ctx.input.mouse;
        let ticks = (get_time() * 60.0) as usize;
        let mut glyphs = Vec::new();
        self.buttons.clear();
        for wd in &self.screen.items {
            // An original image at its own size is a sprite, keyed by its corner colour.
            let keyed = |i: &str| wd.place.is_some() && i.starts_with("original:");
            let r = layout.rect(wd.rect);
            let resolve = |s: &str| ctx.content.text.resolve(s).unwrap_or_else(|k| k);
            let text_colour = wd.colour.map_or(ctx.ui.colour("text"), |c| Color::new(c[0], c[1], c[2], c[3]));
            let source = wd.source.as_deref().unwrap_or("");
            match wd.kind {
                WidgetKind::Image | WidgetKind::Anim => {
                    let frame = match wd.frames.len() {
                        0 => wd.sprite.as_ref().or(wd.images[0].as_ref()),
                        n => wd.frames.get(ticks / wd.interval.max(1) as usize % n),
                    };
                    if let Some(t) = frame.and_then(|i| self.images.get(ctx, i, pack, keyed(i))) {
                        draw_widget_image(&t, wd, &layout);
                    }
                }
                WidgetKind::Gauge => {
                    let level = facts.level(source).clamp(0.0, 1.0);
                    let frame = wd.frames.get(frame_of(level, wd.frames.len())).or(wd.images[0].as_ref());
                    if let Some(t) = frame.and_then(|i| self.images.get(ctx, i, pack, keyed(i))) {
                        // A slider's picture moves along its travel.
                        let [dx, dy] = wd.travel.map(|v| v * level);
                        draw_widget_image(&t, &wd.moved(dx, dy), &layout);
                    }
                }
                WidgetKind::Text if wd.live => {
                    let s = facts.value(source).unwrap_or_else(|| format!("?{source}"));
                    if self.text != s {
                        self.text = s;
                        self.line = 0;
                    }
                    let wheel = ctx.input.wheel;
                    if wheel != 0.0 && super::widgets::contains(r, mouse) {
                        self.line = if wheel > 0.0 { self.line.saturating_sub(1) } else { self.line + 1 };
                    }
                    let (lines, fit) = text_from(&ctx.ui, wd, &self.text, &layout, self.line, &mut glyphs);
                    self.line = self.line.min(lines.saturating_sub(fit));
                }
                WidgetKind::Text | WidgetKind::Value => {
                    let s = if wd.kind == WidgetKind::Value {
                        facts.value(source).unwrap_or_else(|| format!("?{source}"))
                    } else {
                        resolve(source)
                    };
                    caption(ctx, wd, &s, text_colour, &layout, &mut glyphs);
                }
                WidgetKind::Button => {
                    let Some(action) = &wd.action else { continue };
                    let Look { usable, on } = facts.look(action);
                    let over = super::widgets::contains(r, mouse);
                    let held = over && ctx.input.down;
                    let [up, down, hover, disabled] = &wd.images;
                    let img = match (usable, held, on || over) {
                        (false, ..) => disabled.as_ref().or(up.as_ref()),
                        (_, true, _) => down.as_ref().or(hover.as_ref()).or(up.as_ref()),
                        (_, _, true) => hover.as_ref().or(up.as_ref()),
                        _ => up.as_ref(),
                    };
                    let arrow = matches!(action, UiAction::List(ListOp::TextUp | ListOp::TextDown));
                    let picture = img.and_then(|i| match arrow {
                        true => self.images.arrow(ctx, i, pack),
                        false => self.images.get(ctx, i, pack, keyed(i)),
                    });
                    if let Some(t) = picture {
                        draw_widget_image(&t, wd, &layout);
                    }
                    if let Some(l) = &wd.label {
                        let tint = match (usable, on || over) {
                            (false, _) => Color { a: text_colour.a * 0.35, ..text_colour },
                            (_, true) => WHITE,
                            _ => text_colour,
                        };
                        caption(ctx, wd, &resolve(l), tint, &layout, &mut glyphs);
                    }
                    if usable {
                        self.buttons.push((action.clone(), r));
                    }
                }
                _ => {}
            }
        }
    }
}

/// Draws the lines of a wrapped text that fit in the widget's rectangle, from line `first`
/// on. Returns how many lines the text has, and how many fit.
pub fn text_from(
    ui: &Ui,
    wd: &WidgetDef,
    s: &str,
    layout: &Layout,
    first: usize,
    glyphs: &mut Vec<text::Placed>,
) -> (usize, usize) {
    let colour = wd.colour.map(|c| Color::new(c[0], c[1], c[2], c[3]));
    if let Some(sheet) = wd.font.as_deref().and_then(|f| ui.sheet(f)) {
        glyphs.clear();
        let size = text::draw_text_from(
            &sheet.face(),
            s,
            wd.rect.map(|v| v as i32),
            first,
            wd.leading.map(|v| v as i32),
            glyphs,
        );
        ui.draw_glyphs(sheet, glyphs, layout, colour.unwrap_or(WHITE));
        return size;
    }
    let r = layout.rect(wd.rect);
    let size = wd.size * layout.scale;
    let step = wd.leading.map_or(size * 1.3, |v| v * layout.scale);
    let fit = (r[3] / step) as usize;
    let lines = super::widgets::wrap(s, r[2], &|t| ui.measure(t, size));
    for (i, l) in lines.iter().skip(first).take(fit).enumerate() {
        ui.text_in(l, r[0], r[1] + size + i as f32 * step, size, colour.unwrap_or(ui.colour("text")));
    }
    (lines.len(), fit)
}

/// Draws a widget's text in its sheet font, or in the skin's font at its `size`.
pub fn caption(
    ctx: &AppContext,
    wd: &WidgetDef,
    s: &str,
    tint: Color,
    layout: &Layout,
    glyphs: &mut Vec<text::Placed>,
) {
    let coloured = WidgetDef { colour: Some([tint.r, tint.g, tint.b, tint.a]), ..wd.clone() };
    if sheet_text(&ctx.ui, &coloured, s, layout, glyphs) {
        return;
    }
    let r = layout.rect(wd.rect);
    let size = wd.size * layout.scale;
    let x = match wd.align.as_str() {
        "right" => r[0] + r[2] - ctx.ui.measure(s, size),
        "centre" | "center" => r[0] + (r[2] - ctx.ui.measure(s, size)) * 0.5,
        _ => r[0],
    };
    ctx.ui.text_in(s, x, r[1] + r[3] * 0.5 + size * 0.35, size, tint);
}

/// A menu's row: its name, and the value it can be stepped through.
pub type Row = (String, Option<String>);

/// Draws rows in the `info` widget's sheet font: the name at the left, the value at the
/// right, a bar behind the selected one. Returns where each row is, in window pixels, or
/// `None` when the widget has no sheet font (the caller then draws them its own way).
pub fn draw_rows(
    ctx: &AppContext,
    wd: &WidgetDef,
    layout: &Layout,
    rows: &[Row],
    selected: usize,
) -> Option<Vec<[f32; 4]>> {
    ctx.ui.sheet(wd.font.as_deref()?)?;
    let [x, y, w, h] = wd.rect;
    // As tall as asked for, but never past the rectangle's foot.
    let pitch = wd.list.row_height.unwrap_or(16.0).min(h / rows.len().max(1) as f32);
    let bar = wd.list.bar.map_or(ctx.ui.colour("highlight"), |c| Color::new(c[0], c[1], c[2], 0.55));
    let mut glyphs = Vec::new();
    let mut hits = Vec::with_capacity(rows.len());
    for (i, (name, value)) in rows.iter().enumerate() {
        let r = [x, y + i as f32 * pitch, w, pitch];
        let d = layout.rect(r);
        if i == selected {
            draw_rectangle(d[0], d[1], d[2], d[3], bar);
        }
        let tint = if i == selected { WHITE } else { ctx.ui.colour("text") };
        let mid = r[1] + pitch * 0.5;
        let mut put = |s: &str, x: f32, align: &str| {
            let at = WidgetDef { at: Some([x, mid]), align: align.to_string(), ..wd.clone() };
            caption(ctx, &at, s, tint, layout, &mut glyphs);
        };
        put(name, x + 4.0, "left");
        if let Some(v) = value {
            put(v, x + w - 4.0, "right");
        }
        hits.push(d);
    }
    Some(hits)
}

/// Buttons side by side across the foot of the `info` widget: where they are, in design units.
pub fn footer(rect: [f32; 4], n: usize) -> Vec<[f32; 4]> {
    let ([x, y, w, h], gap) = (rect, 6.0);
    let each = (w - gap * (n.max(1) - 1) as f32) / n.max(1) as f32;
    (0..n).map(|i| [x + i as f32 * (each + gap), y + h - FOOTER, each, FOOTER]).collect()
}

/// The height of a [`footer`]'s buttons.
pub const FOOTER: f32 = 22.0;

/// Draws the buttons of a [`footer`] in the widget's sheet font; where they are in the window.
pub fn draw_footer(
    ctx: &AppContext,
    wd: &WidgetDef,
    layout: &Layout,
    names: &[&str],
    lit: Option<usize>,
) -> Vec<[f32; 4]> {
    let mut glyphs = Vec::new();
    let mut hits = Vec::with_capacity(names.len());
    for (i, r) in footer(wd.rect, names.len()).into_iter().enumerate() {
        let d = layout.rect(r);
        let on = lit == Some(i);
        draw_rectangle(d[0], d[1], d[2], d[3], ctx.ui.colour(if on { "highlight" } else { "panel" }));
        draw_rectangle_lines(d[0], d[1], d[2], d[3], 1.5, ctx.ui.colour("border"));
        let at = Some([r[0] + r[2] * 0.5, r[1] + r[3] * 0.5]);
        let label = WidgetDef { rect: r, at, align: "centre".into(), ..wd.clone() };
        caption(ctx, &label, names[i], if on { WHITE } else { ctx.ui.colour("text") }, layout, &mut glyphs);
        hits.push(d);
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gauge_shows_its_ends_exactly_and_spreads_the_rest() {
        assert_eq!((frame_of(0.0, 11), frame_of(1.0, 11), frame_of(0.5, 11)), (0, 10, 5));
        // Five difficulty levels over a ten-frame knob.
        let five: Vec<usize> = (0..5).map(|k| frame_of(k as f32 / 4.0, 10)).collect();
        assert_eq!(five, [0, 2, 5, 7, 9]);
        assert_eq!((frame_of(7.0, 8), frame_of(-1.0, 8), frame_of(0.5, 0)), (7, 0, 0), "held to what there is");
    }
}
