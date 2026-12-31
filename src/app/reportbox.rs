//! # The box of a report: a title, a sentence and rows that scroll
//!
//! Draws a [`ReportBox`] of the skin (`dialog.report_boxes`) with the words of a report in it, on the
//! same frame kits and buttons as every other prompt ([`super::caption`]). The layout work —
//! cutting long texts into lines, the furthest a list scrolls, where a row stands — is in
//! pure functions, tested below without a window.
//!
//! ```text
//! campaign::reports::Row ──> lines() ──> Line, one per printed row ──> draw() from `first`
//! ```

use super::caption::{self, IRect};
use super::listbox::Repeat;
use super::text::{self, Align, Face, Placed};
use super::ui::{SheetFace, Ui};
use super::widgets::{contains, Input};
use crate::campaign::reports::Row;
use crate::content::skin::{DialogStyle, Pane, ReportBox};
use crate::hud::Layout;
use macroquad::prelude::*;

/// What stands in a box.
pub struct Words<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    pub text: &'a str,
    pub rows: &'a [Row],
    /// The captions of the capsule buttons and of the text buttons over them.
    pub buttons: &'a [&'a str],
    pub links: &'a [&'a str],
}

/// What the player pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    Button(usize),
    Link(usize),
}

/// How far the rows are scrolled, and the arrows held.
#[derive(Debug, Clone, Default)]
pub struct Scroll {
    pub first: usize,
    held: [Repeat; 2],
}

/// One printed row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Centred(String, bool),
    Columns(String, String, bool),
    Rule,
    Blank,
}

/// A report's rows as printed rows: a text wider than `width` takes several.
pub fn lines(face: &Face, rows: &[Row], width: i32) -> Vec<Line> {
    let mut out = Vec::new();
    for r in rows {
        match r {
            Row::Text(t) | Row::Strong(t) => {
                let strong = matches!(r, Row::Strong(_));
                // (Wrapping makes one space of several, so a text that fits stays as it is.)
                let fits = text::width(face, t, false) <= width && !t.contains('\n');
                let cut = if fits { vec![t.clone()] } else { text::wrap(face, t, width, false) };
                out.extend(cut.into_iter().map(|l| Line::Centred(l, strong)));
            }
            Row::Pair { left, right, strong } => out.push(Line::Columns(left.clone(), right.clone(), *strong)),
            Row::Rule => out.push(Line::Rule),
            Row::Blank => out.push(Line::Blank),
        }
    }
    // Nothing to scroll down to below the last words.
    while out.last() == Some(&Line::Blank) {
        out.pop();
    }
    out
}

/// A list's row pitch and the middle of its first row below its top.
fn pitch(p: &Pane, line_height: i32) -> (i32, i32) {
    let step = p.step.unwrap_or(line_height + line_height / 3).max(1);
    (step, p.pad.unwrap_or(step / 2 + 2))
}

/// How many rows fit in a pane `h` high.
pub fn fitting(h: i32, step: i32, pad: i32) -> usize {
    // The last row's middle needs half a row below it.
    ((h - pad - step / 2).max(0) / step.max(1) + 1) as usize
}

/// The scroll position moved by `by` rows, within what there is.
pub fn scrolled(first: usize, by: i32, rows: usize, fit: usize) -> usize {
    first.saturating_add_signed(by as isize).min(rows.saturating_sub(fit))
}

fn colour(c: [f32; 4]) -> Color {
    Color::new(c[0], c[1], c[2], c[3])
}

/// The width of the column with the scroll arrows.
const SCROLL: i32 = 24;
/// Rows a turn of the wheel scrolls.
const WHEEL: i32 = 3;

/// Draws one box and works its buttons and its list. `None` when the skin has no `dialog` with
/// fonts to write with (the caller then asks in a plain prompt); else what was pressed.
pub fn draw(ui: &Ui, b: &ReportBox, words: &Words, input: &Input, scroll: &mut Scroll) -> Option<Option<Pressed>> {
    let style = ui.skin.dialog.as_ref()?;
    let title_sheet = style.title_font.as_deref().and_then(|f| ui.sheet(f))?;
    let body_sheet = style.body_font.as_deref().and_then(|f| ui.sheet(f))?;
    let (sw, sh) = (screen_width(), screen_height());
    let layout = Layout::new(vec2(sw, sh), Vec2::from(b.design.unwrap_or(style.design)));
    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, b.dim));
    // What the fill covers: the kit's opening and the inner side of its edges.
    let window = super::msgbox::insets(b.frame).map(|[l, t, r, u]| {
        let [x, y, w, h] = b.rect;
        [x + l - 6, y + t - 6, w - l - r + 12, h - t - u + 12]
    });
    caption::dialog_frame(ui, b.rect, b.frame, &layout, window);
    let mut buf = Vec::new();
    // The panes with one text each.
    let single = [
        (&b.title, words.title, title_sheet, true),
        (&b.subtitle, words.subtitle, body_sheet, false),
        (&b.text, words.text, body_sheet, false),
    ];
    for (pane, words, usual, is_title) in single {
        if let Some(p) = pane.as_ref().filter(|_| !words.is_empty()) {
            paint(p, &layout);
            if !(is_title && write_narrow(ui, p, usual, words, &layout, &mut buf)) {
                write(ui, p, usual, words, &layout, &mut buf);
            }
        }
    }
    if let Some(p) = b.list.as_ref().filter(|_| !words.rows.is_empty()) {
        list(ui, style, b, p, body_sheet, words.rows, &layout, input, scroll, &mut buf);
    }
    // The text buttons, then the capsules.
    let mut pressed = None;
    let tb = ui.skin.text_button.clone().unwrap_or_default();
    for (i, (label, r)) in words.links.iter().zip(&b.links).enumerate() {
        if caption::draw_text_button(ui, &tb, &layout, *r, label, input.mouse, input.clicked, input.down, &mut buf) {
            pressed = Some(Pressed::Link(i));
        }
    }
    for (i, (label, r)) in words.buttons.iter().zip(&b.buttons).enumerate() {
        // (Without the capsule's pictures it draws a text button.)
        let hit = caption::capsule_button(ui, style, &layout, *r, label, input.mouse, input.down, input.clicked);
        if hit {
            pressed = Some(Pressed::Button(i));
        }
    }
    Some(pressed)
}

/// A pane's shadow, fill and outline.
fn paint(p: &Pane, layout: &Layout) {
    let [x, y, w, h] = p.rect;
    let bar = |r: IRect, c: [f32; 4]| {
        let r = layout.rect(r.map(|v| v as f32));
        draw_rectangle(r[0], r[1], r[2], r[3], colour(c));
    };
    if p.shadow > 0 {
        let dark = [0.0, 0.0, 0.0, 0.5];
        bar([x + w, y + p.shadow, p.shadow, h], dark);
        bar([x + p.shadow, y + h, w - p.shadow, p.shadow], dark);
    }
    if let Some(c) = p.fill {
        bar(p.rect, c);
    }
    if let Some(c) = p.line {
        // Four bars rather than an outline: they stay one design pixel wide at any size.
        for r in [[x, y, w, 1], [x, y + h - 1, w, 1], [x, y, 1, h], [x + w - 1, y, 1, h]] {
            bar(r, c);
        }
    }
}

/// How much smaller a title `width` wide and `line` tall on `lines` lines is written to stay in
/// a pane of `room`; `None`: it fits, or would be too small to read.
fn narrowed(width: i32, lines: i32, line: i32, room: [i32; 2]) -> Option<f32> {
    let k = room[0] as f32 / width.max(1) as f32;
    (lines > 1 && lines * line > room[1] && (0.55..1.0).contains(&k)).then_some(k)
}

/// Writes a title that does not fit its pane on one line, a little smaller. `false`: it was not
/// needed, and nothing is written.
fn write_narrow(ui: &Ui, p: &Pane, usual: &SheetFace, words: &str, layout: &Layout, buf: &mut Vec<Placed>) -> bool {
    let sheet = p.font.as_deref().and_then(|f| ui.sheet(f)).unwrap_or(usual);
    let face = sheet.face();
    let [x, y, w, h] = p.rect;
    let lines = text::wrap(&face, words, w - 10, false).len() as i32;
    let line = sheet.font.line_height as i32;
    let Some(k) = narrowed(text::width(&face, words, false), lines, line, [w - 10, h]) else { return false };
    // Drawn about the origin of a layout of its own, which lies in the pane's middle.
    let [cx, cy] = [(x + w / 2) as f32, (y + h / 2 - p.raise) as f32];
    let middle = layout.rect([cx, cy, 0.0, 0.0]);
    let small = Layout { scale: layout.scale * k, offset: vec2(middle[0], middle[1]), design: layout.design };
    buf.clear();
    text::draw_text(&face, words, 0, 0, Align::Centre, false, buf);
    ui.draw_glyphs(sheet, buf, &small, p.colour.map_or(WHITE, colour));
    true
}

/// Writes a text centred in its pane, on as many lines as it takes.
fn write(ui: &Ui, p: &Pane, usual: &SheetFace, words: &str, layout: &Layout, buf: &mut Vec<Placed>) {
    let sheet = p.font.as_deref().and_then(|f| ui.sheet(f)).unwrap_or(usual);
    let face = sheet.face();
    let [x, y, w, h] = p.rect;
    let lines = text::wrap(&face, words, w - 10, false);
    let (step, _) = pitch(p, sheet.font.line_height as i32);
    let mut at = y + h / 2 - step * (lines.len() as i32 - 1) / 2 - p.raise;
    buf.clear();
    for l in &lines {
        text::draw_text(&face, l, x + w / 2, at, Align::Centre, false, buf);
        at += step;
    }
    ui.draw_glyphs(sheet, buf, layout, p.colour.map_or(WHITE, colour));
}

/// The rows in their pane, with the arrows that scroll them.
#[allow(clippy::too_many_arguments)]
fn list(
    ui: &Ui,
    style: &DialogStyle,
    b: &ReportBox,
    p: &Pane,
    usual: &SheetFace,
    rows: &[Row],
    layout: &Layout,
    input: &Input,
    scroll: &mut Scroll,
    buf: &mut Vec<Placed>,
) {
    let sheet = p.font.as_deref().and_then(|f| ui.sheet(f)).unwrap_or(usual);
    let strong_sheet = style.rows.font.as_deref().and_then(|f| ui.sheet(f)).unwrap_or(sheet);
    let strong_tint = style.rows.colour.map_or(WHITE, colour);
    let tint = p.colour.map_or(WHITE, colour);
    let face = sheet.face();
    let [x, y, w, h] = p.rect;
    let inner = w - SCROLL;
    let (step, pad) = pitch(p, sheet.font.line_height as i32);
    let lines = lines(&face, rows, inner - 6);
    let fit = fitting(h, step, pad);
    paint(p, layout);
    // The column at the right with an arrow at each end.
    let bar = layout.rect([(x + inner) as f32, (y + 1) as f32, (SCROLL - 1) as f32, (h - 2) as f32]);
    draw_rectangle(bar[0], bar[1], bar[2], bar[3], colour(b.scroll));
    if let Some(c) = p.line {
        let l = layout.rect([(x + inner - 1) as f32, y as f32, 1.0, h as f32]);
        draw_rectangle(l[0], l[1], l[2], l[3], colour(c));
    }
    let now = (get_time() * 60.0) as u64;
    let mut by = if contains(layout.rect(p.rect.map(|v| v as f32)), input.mouse) || input.wheel != 0.0 {
        -(input.wheel.signum() as i32) * if input.wheel == 0.0 { 0 } else { WHEEL }
    } else {
        0
    };
    by += is_key_pressed(KeyCode::PageDown) as i32 * fit as i32 - is_key_pressed(KeyCode::PageUp) as i32 * fit as i32;
    for (k, (images, dir)) in [(&style.rows.up, -1), (&style.rows.down, 1)].into_iter().enumerate() {
        let Some(first) = images.first().and_then(|i| ui.image(i)) else { continue };
        let own = (first.width() as i32, first.height() as i32);
        let (iw, ih) = style.rows.size.map_or(own, |s| (s, s));
        let cy = if k == 0 { y + 14 } else { y + h - 14 };
        let r = layout.rect([(x + inner + SCROLL / 2 - iw / 2) as f32, (cy - ih / 2) as f32, iw as f32, ih as f32]);
        let inside = contains(r, input.mouse);
        if lines.len() > fit {
            ui.focus.spot(r);
        }
        let state = usize::from(inside) + usize::from(inside && input.down);
        // (The pressed picture is the last there is.)
        let picture = images.get(state.min(images.len() - 1)).and_then(|i| ui.image(i)).unwrap_or(first);
        let size = DrawTextureParams { dest_size: Some(vec2(r[2], r[3])), ..Default::default() };
        draw_texture_ex(picture, r[0], r[1], WHITE, size);
        if scroll.held[k].update(now, inside && input.clicked, inside && input.down, 20, 5) {
            by += dir;
        }
    }
    scroll.first = scrolled(scroll.first, by, lines.len(), fit);
    for (k, line) in lines.iter().skip(scroll.first).take(fit).enumerate() {
        let at = y + pad + k as i32 * step;
        let mut put = |s: &str, x: i32, align: Align, strong: bool| {
            let (sheet, tint) = if strong { (strong_sheet, strong_tint) } else { (sheet, tint) };
            caption::caption(ui, sheet, layout, s, [x, at - p.raise], align, tint, buf);
        };
        match line {
            Line::Centred(s, strong) => put(s, x + inner / 2, Align::Centre, *strong),
            Line::Columns(left, right, strong) => {
                put(left, x + b.columns[0], Align::Left, *strong);
                put(right, x + b.columns[1], Align::Left, *strong);
            }
            Line::Rule => {
                let r = layout.rect([(x + 1) as f32, at as f32, (inner - 2) as f32, 1.0]);
                draw_rectangle(r[0], r[1], r[2], r[3], colour(b.rule));
            }
            Line::Blank => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::sheetfont::{tests::synthetic_sheet, SheetFont};

    #[test]
    fn a_title_too_wide_for_its_pane_is_written_smaller() {
        assert_eq!(narrowed(300, 2, 20, [250, 26]), Some(250.0 / 300.0));
        assert_eq!(narrowed(200, 1, 20, [250, 26]), None, "it fits");
        assert_eq!(narrowed(300, 2, 20, [250, 50]), None, "there is room for two lines");
        assert_eq!(narrowed(900, 4, 20, [250, 26]), None, "too small to read");
    }

    #[test]
    fn long_texts_take_several_rows_and_the_end_is_not_blank() {
        // Every glyph 5 px wide.
        let (w, h, img) = synthetic_sheet(10, 26, 154, |_| 5, |_| 7);
        let f = SheetFont::parse(w, h, &img).unwrap();
        let face = Face { font: &f, top: 3, wrap_offset: 0, spacing: 0, centre_raise: 0 };
        let rows = [
            Row::Rule,
            Row::Strong("HEAD".into()),
            Row::Text("A   B".into()),
            Row::Text("ONE TWO THREE".into()),
            Row::Pair { left: "A".into(), right: "1".into(), strong: true },
            Row::Blank,
            Row::Blank,
        ];
        let got = lines(&face, &rows, 40);
        let want = [
            Line::Rule,
            Line::Centred("HEAD".into(), true),
            Line::Centred("A   B".into(), false),
            Line::Centred("ONE TWO".into(), false),
            Line::Centred("THREE".into(), false),
            Line::Columns("A".into(), "1".into(), true),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn rows_fit_and_scroll_no_further_than_the_last() {
        // The original's weekly list: 300 high, a row every 13, the first 10 down.
        assert_eq!(fitting(300, 13, 10), 22);
        assert_eq!(fitting(5, 13, 10), 1, "never none");
        assert_eq!(scrolled(0, 3, 30, 22), 3);
        assert_eq!(scrolled(3, 90, 30, 22), 8);
        assert_eq!(scrolled(3, -90, 30, 22), 0);
        assert_eq!(scrolled(5, 0, 10, 22), 0, "a shorter list starts at its top");
    }
}
