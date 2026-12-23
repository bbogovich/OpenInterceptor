//! # Boxes beside the star map
//!
//! Draws the boxes a skin places with `dialog.boxes` (`content::side_box`): a title, a
//! framed sentence, a list that scrolls, and buttons, on the frame kit of the skin's
//! prompts. The rest of the screen is not darkened, so that the map can be read (and, for
//! the choice of a new base's site, clicked) while the box is up.
//!
//! [`arrange`] is the arithmetic; it needs no window, so it is unit-tested.

use macroquad::prelude::*;

use super::caption::{self, IRect};
use super::text::{self, Align};
use super::ui::Ui;
use super::widgets::{self, Input};
use crate::content::side_box::BoxStyle;
use crate::hud::Layout;

/// One line of a box's list.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    /// In the headings' colour; in a list without a title a rule is drawn above it.
    pub head: bool,
}

impl Line {
    pub fn head(text: impl Into<String>) -> Line {
        Line { text: text.into(), head: true }
    }
    pub fn plain(text: impl Into<String>) -> Line {
        Line { text: text.into(), head: false }
    }
}

/// What a box says. Empty parts take no room.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Content {
    pub title: String,
    /// On a bar under the title (a squadron's name).
    pub heading: String,
    /// The text; `framed` draws a thin frame round it.
    pub text: String,
    pub framed: bool,
    /// The list's own title, on a bar, and its lines (`None`: no list).
    pub list: Option<(String, Vec<Line>)>,
    pub buttons: Vec<String>,
    /// Buttons in the frame's foot, side by side, where the skin's box has `capsules`
    /// (else under the others). They count after `buttons`.
    pub foot: Vec<String>,
}

impl Content {
    /// The captions of all the buttons, in the order they count.
    pub fn labels(&self) -> impl Iterator<Item = &str> {
        self.buttons.iter().chain(&self.foot).map(String::as_str)
    }
}

/// Where a box's parts go, design pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arranged {
    pub frame: IRect,
    pub title: IRect,
    pub heading: IRect,
    pub text: IRect,
    pub list_title: IRect,
    pub list: IRect,
    pub buttons: Vec<IRect>,
}

/// The spacing of stacked buttons, the height of one, and of a bar.
const STEP: i32 = 20;
const BUTTON: i32 = 16;
const BAR: i32 = 14;
/// The least height of a list, in lines.
const LIST_LINES: i32 = 4;

/// Lays a box out. `inset` is the frame's, `lh` a text line's height, `lines` the number of
/// lines the text takes. A box too low for its parts grows upwards, then down.
pub fn arrange(s: &BoxStyle, inset: IRect, c: &Content, lines: i32, lh: i32, screen_h: i32) -> Arranged {
    let [x, y, w, h] = s.rect;
    let left = x + inset[0];
    let width = w - inset[0] - inset[2];
    let bar = if s.title_bar.is_some() { s.title_bar_height + 8 } else { 0 };
    let heading = if c.heading.is_empty() { 0 } else { BAR + 8 };
    let text = if c.text.is_empty() { 0 } else { lines * lh + 12 };
    let list_title = c.list.as_ref().map_or(0, |(t, _)| if t.is_empty() { 0 } else { BAR });
    let list_min = if c.list.is_some() { LIST_LINES * lh + 8 } else { 0 };
    // The stacked ones, and those in the foot.
    let all = (c.buttons.len() + c.foot.len()) as i32;
    let feet = if s.capsules { c.foot.len() as i32 } else { 0 };
    let n = all - feet;
    let buttons = if n > 0 { n * STEP + 4 } else { 0 };
    let need = inset[1] + inset[3] + bar + heading + text + list_title + list_min + buttons;
    let grow = (need - h).max(0);
    let top = (y - grow).max(0);
    let bottom = (y + h).max(top + need).min(screen_h.max(top + need));
    let frame = [x, top, w, bottom - top];
    let inner = bottom - inset[3];
    let mut at = top + inset[1];
    let mut part = |height: i32, used: i32| {
        let r = [left, at, width, used];
        at += height;
        r
    };
    let title = part(bar, s.title_bar_height);
    let head_r = part(heading, BAR);
    // The room left over goes to the list, or else round the text.
    let spare = inner - buttons - (top + need - inset[3] - buttons);
    let text_h = if c.list.is_some() { text } else { text + spare };
    let text_r = part(text_h, if c.list.is_some() { (text - 6).max(0) } else { text_h });
    let list_title_r = part(list_title, BAR);
    let list_r = part(list_min + spare, if c.list.is_some() { list_min + spare - 4 } else { 0 });
    let mut buttons: Vec<IRect> = (0..n).map(|i| [left, inner - (n - i) * STEP + 2, width, BUTTON]).collect();
    let bw = (width / 4).min(width / feet.max(1) - 6);
    let row = bw * feet + 6 * (feet - 1);
    // (The original's row of capsules: 25 px above the box's lower edge.)
    buttons.extend((0..feet).map(|i| [left + (width - row) / 2 + i * (bw + 6), bottom - 25, bw, 14]));
    Arranged { frame, title, heading: head_r, text: text_r, list_title: list_title_r, list: list_r, buttons }
}

/// Draws box `name` if the skin places it (`None`: it does not, or lacks a font). Returns the
/// button chosen, by the mouse only. `first` is the list's scroll position.
pub fn show(ui: &Ui, input: &Input, name: &str, c: &Content, first: &mut usize) -> Option<Option<usize>> {
    let dialog = ui.skin.dialog.as_ref()?;
    let s = dialog.box_style(name)?;
    let body = dialog.body_font.as_deref().and_then(|f| ui.sheet(f))?;
    let title = s.title_font.as_deref().or(dialog.title_font.as_deref()).and_then(|f| ui.sheet(f))?;
    let layout = Layout::new(vec2(screen_width(), screen_height()), vec2(dialog.design[0], dialog.design[1]));
    let colour = |v: [f32; 4]| Color::new(v[0], v[1], v[2], v[3]);
    let face = body.face();
    let lh = s.line_height.unwrap_or(body.font.line_height as i32 * 4 / 3);
    let inset = s.inset.or_else(|| super::msgbox::insets(s.frame)).unwrap_or([16, 40, 16, 16]);
    let width = s.rect[2] - inset[0] - inset[2];
    let text_w = width - 8;
    let wrapped = text::wrap(&face, &c.text, text_w, false);
    let a = arrange(s, inset, c, wrapped.len() as i32, lh, dialog.design[1] as i32);
    let [x, y, _, h] = a.frame;
    // The fill reaches a little under the frame's inner edge.
    let window = [x + inset[0] - 6, y + inset[1] - 6, width + 12, h - inset[1] - inset[3] + 12];
    caption::dialog_frame(ui, a.frame, s.frame, &layout, Some(window));

    let fill = |r: IRect, col: [f32; 4]| {
        let p = layout.rect(r.map(|v| v as f32));
        draw_rectangle(p[0], p[1], p[2], p[3], colour(col));
    };
    let outline = |r: IRect| {
        let p = layout.rect(r.map(|v| v as f32));
        draw_rectangle_lines(p[0], p[1], p[2], p[3], (layout.scale * 2.0).max(2.0), colour(s.line));
    };
    let mut buf = Vec::new();
    let centre = a.frame[0] + inset[0] + width / 2;
    let mut say = |sheet, text: &str, at: [i32; 2], col: Color| {
        caption::caption(ui, sheet, &layout, text, at, Align::Centre, col, &mut buf);
    };
    // The title: on its own bar, or in the frame's window for it.
    match s.title_bar {
        Some(bar) => {
            fill(a.title, bar);
            outline(a.title);
            // (A tall font's letters hang lower than its middle.)
            let y = a.title[1] + a.title[3] / 2 - (title.font.size as i32 - body.font.size as i32) / 3;
            say(title, &c.title.to_uppercase(), [centre, y], colour(s.highlight));
        }
        None => say(title, &c.title.to_uppercase(), [centre, a.frame[1] + s.title_y], colour(s.highlight)),
    }
    let mut bar = |r: IRect, text: &str| {
        fill(r, s.bar);
        let y = r[1] + r[3] / 2;
        say(body, text, [centre, y], colour(s.highlight));
    };
    if !c.heading.is_empty() {
        bar(a.heading, &c.heading);
    }
    if let Some((t, _)) = c.list.as_ref().filter(|(t, _)| !t.is_empty()) {
        bar(a.list_title, t);
    }
    if !c.text.is_empty() {
        if c.framed {
            outline(a.text);
        }
        let top = a.text[1] + (a.text[3] - wrapped.len() as i32 * lh) / 2 + lh / 2;
        for (i, line) in wrapped.iter().enumerate() {
            say(body, line, [centre, top + i as i32 * lh], WHITE);
        }
    }
    if let Some((heading, lines)) = &c.list {
        outline(a.list);
        list(ui, input, s, body, &layout, a.list, lh, lines, heading.is_empty(), first);
    }
    let down = is_mouse_button_down(MouseButton::Left);
    let mut hit = None;
    let mut buf = Vec::new();
    let tb = ui.skin.text_button.clone().unwrap_or_default();
    for (i, (label, r)) in
        c.labels().map(|l| if s.capitals { l.to_uppercase() } else { l.to_string() }).zip(&a.buttons).enumerate()
    {
        let pressed = if s.capsules && i >= c.buttons.len() {
            caption::capsule_button(ui, dialog, &layout, *r, &label, input.mouse, down, input.clicked)
        } else {
            caption::draw_text_button(ui, &tb, &layout, *r, &label, input.mouse, input.clicked, down, &mut buf)
        };
        if let Some(col) = s.arrow.filter(|_| i < c.buttons.len()) {
            // An arrowhead at each end, pointing at the caption.
            let p = layout.rect(r.map(|v| v as f32));
            let (up, down) = (p[1] + p[3] * 0.2, p[1] + p[3] * 0.8);
            let long = p[3];
            for (base, tip) in [(p[0], p[0] + long), (p[0] + p[2], p[0] + p[2] - long)] {
                draw_triangle(vec2(base, up), vec2(base, down), vec2(tip, (up + down) * 0.5), colour(col));
            }
        }
        if pressed {
            hit = Some(i);
        }
    }
    Some(hit)
}

/// The rectangle the skin gives box `name`, screen pixels.
pub fn area(ui: &Ui, name: &str) -> Option<[f32; 4]> {
    let d = ui.skin.dialog.as_ref()?;
    let layout = Layout::new(vec2(screen_width(), screen_height()), vec2(d.design[0], d.design[1]));
    Some(layout.rect(d.box_style(name)?.rect.map(|v| v as f32)))
}

/// The list's lines, with an arrow at each end of its right edge when they do not all fit.
#[allow(clippy::too_many_arguments)]
fn list(
    ui: &Ui,
    input: &Input,
    s: &BoxStyle,
    sheet: &super::ui::SheetFace,
    layout: &Layout,
    r: IRect,
    lh: i32,
    lines: &[Line],
    ruled: bool,
    first: &mut usize,
) {
    let colour = |v: [f32; 4]| Color::new(v[0], v[1], v[2], v[3]);
    let visible = ((r[3] - 6) / lh).max(1) as usize;
    let more = lines.len() > visible;
    let last = lines.len().saturating_sub(visible);
    let bar = [r[0] + r[2] - 16, r[1], 16, r[3]];
    if more {
        let over = widgets::contains(layout.rect(r.map(|v| v as f32)), input.mouse);
        if over && input.wheel != 0.0 {
            *first = if input.wheel > 0.0 { first.saturating_sub(1) } else { *first + 1 };
        }
        for (k, y) in [(0, bar[1] + 4), (1, bar[1] + bar[3] - 16)] {
            let a = layout.rect([bar[0] as f32 + 2.0, y as f32, 12.0, 12.0]);
            ui.focus.spot(a);
            let usable = if k == 0 { *first > 0 } else { *first < last };
            let (tip, foot) = if k == 0 { (a[1], a[1] + a[3]) } else { (a[1] + a[3], a[1]) };
            let mut c = colour(s.line);
            c.a = if usable { 1.0 } else { 0.4 };
            draw_triangle(vec2(a[0] + a[2] * 0.5, tip), vec2(a[0], foot), vec2(a[0] + a[2], foot), c);
            if usable && input.clicked && widgets::contains(a, input.mouse) {
                *first = if k == 0 { *first - 1 } else { *first + 1 };
            }
        }
    }
    *first = (*first).min(last);
    let centre = r[0] + (r[2] - if more { 16 } else { 0 }) / 2;
    let wide = r[2] - if more { 16 } else { 0 };
    let mut buf = Vec::new();
    for (i, line) in lines.iter().skip(*first).take(visible).enumerate() {
        // (A text stands with its middle at its y.)
        let top = r[1] + 3 + i as i32 * lh;
        let y = top + lh / 2;
        if ruled && line.head {
            let p = layout.rect([r[0] as f32, top as f32 - 1.0, wide as f32, 1.0]);
            draw_rectangle(p[0], p[1], p[2], p[3].max(1.0), colour(s.line));
        }
        let c = if line.head { colour(s.highlight) } else { WHITE };
        let shown = caption::ellipsize(&sheet.face(), &line.text, wide - 8);
        // Under a title the lines stand at the left, a ship's facts a little further in.
        let (x, align) = match (ruled, line.head) {
            (true, _) => (centre, Align::Centre),
            (false, true) => (r[0] + 4, Align::Left),
            (false, false) => (r[0] + 12, Align::Left),
        };
        caption::caption(ui, sheet, layout, &shown, [x, y], align, c, &mut buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(rect: [i32; 4]) -> BoxStyle {
        BoxStyle { rect, ..Default::default() }
    }

    #[test]
    fn the_buttons_stand_at_the_foot_and_a_list_takes_the_room_left() {
        let c = Content {
            title: "Orders".into(),
            heading: "Fleet 1".into(),
            text: "Where to?".into(),
            framed: true,
            list: Some(("Ships".into(), vec![Line::head("One")])),
            buttons: vec!["A".into(), "B".into()],
            ..Default::default()
        };
        let inset = [28, 77, 55, 61];
        let a = arrange(&style([330, 12, 302, 408]), inset, &c, 2, 12, 480);
        assert_eq!(a.frame, [330, 12, 302, 408], "it fits, so it stays");
        let foot = 12 + 408 - 61;
        assert_eq!(a.buttons[1][1] + a.buttons[1][3], foot - 2);
        assert_eq!(a.buttons[1][1] - a.buttons[0][1], STEP);
        let parts = [a.heading, a.text, a.list_title, a.list, a.buttons[0]];
        for w in parts.windows(2) {
            assert!(w[0][1] + w[0][3] <= w[1][1], "{:?} above {:?}", w[0], w[1]);
        }
        assert!(a.list[3] > LIST_LINES * 12);
    }

    #[test]
    fn a_box_with_more_to_say_grows_upwards_and_stays_on_the_screen() {
        let c = Content { text: "x".into(), buttons: vec!["A".into(); 6], ..Default::default() };
        let a = arrange(&style([10, 200, 200, 120]), [10, 40, 10, 20], &c, 6, 12, 360);
        assert!(a.frame[1] < 200 && a.frame[1] + a.frame[3] >= 320);
        assert!(a.text[1] + a.text[3] <= a.buttons[0][1]);
        let high = arrange(&style([10, 5, 200, 60]), [10, 40, 10, 20], &c, 6, 12, 360);
        assert!(high.frame[1] == 0 && high.frame[3] > 60);
    }
}
