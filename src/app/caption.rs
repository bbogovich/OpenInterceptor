//! # Captions that belong to their controls (RQ-UI-06)
//!
//! In the original every caption is placed **from its control's rectangle** by the
//! control's own paint routine — never as a separate piece of text at a fixed spot. This
//! module holds those rules as pure functions over design-space rectangles (`[x, y, w, h]`
//! in whole pixels; the right and bottom edges are `x + w` and `y + h`, exclusive, as in a
//! Win32 `RECT`), and the drawing of a **text button** in the skin's `text_button` style.
//!
//! | Control | Caption (Interceptor.exe, verified) |
//! |---|---|
//! | TextButton (paint 0x41932d) | the 6 px font, centred on the rect's centre (flag 1: y − 2) |
//! | Message-box capsule (0x41835a) | font 23010 at (centre x, centre y − 2); pressed (+1, +1) |
//! | Check row, TextButton2 (0x419997) | the 6 px font at left + 20, on the centre line |
//! | Dialog buttons (MsgBox.cpp) | TextButtons 20 px tall, width − 20, stacked up from bottom − 25 |
//!
//! The TextButton's frame: two horizontal lines along the rect inflated by (−5, +2) and,
//! while pressed, a translucent fill of the rect inflated by (0, −4). Its end-cap sprites
//! (151/154, 158/161) are drawn with the sprite work (plan M2, #125).

use super::text::{self, Align, Placed};
use super::ui::{SheetFace, Ui};
use crate::content::skin::{Anchor, DialogStyle, FramePiece, TextButtonStyle};
use crate::hud::Layout;
use macroquad::prelude::*;

/// A design-space rectangle in whole pixels: x, y, w, h.
pub type IRect = [i32; 4];

/// The centre of a rectangle, rounded down as the exe does (`(left + right) / 2`).
pub fn centre(r: IRect) -> [i32; 2] {
    [(2 * r[0] + r[2]) / 2, (2 * r[1] + r[3]) / 2]
}

/// Where a TextButton's parts go: the caption's anchor (DrawText-style, centred), the
/// two frame lines (`[x0, y, x1]`, `x1` exclusive) and the pressed fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextButtonParts {
    pub caption: [i32; 2],
    pub lines: [[i32; 3]; 2],
    pub fill: IRect,
}

/// The parts of a TextButton on rect `r`.
pub fn text_button(r: IRect) -> TextButtonParts {
    // InflateRect(-5, +2): 5 px in from each side, 2 px out above and below.
    let (x0, x1) = (r[0] + 5, r[0] + r[2] - 5);
    let (top, bottom) = (r[1] - 2, r[1] + r[3] + 2);
    TextButtonParts {
        // The label rect is the widget rect inflated by (0, −1): the same centre.
        caption: centre(r),
        lines: [[x0, top, x1], [x0, bottom - 1, x1]],
        // InflateRect(0, −4).
        fill: [r[0], r[1] + 4, r[2], r[3] - 8],
    }
}

/// A message-box capsule's caption anchor: (centre x, centre y − 2), pressed (+1, +1).
pub fn capsule_caption(r: IRect, pressed: bool) -> [i32; 2] {
    let [cx, cy] = centre(r);
    if pressed {
        [cx + 1, cy - 1]
    } else {
        [cx, cy - 2]
    }
}

/// A check row's label anchor: 20 px right of its left edge, on its centre line
/// (left-aligned).
pub fn check_label(r: IRect) -> [i32; 2] {
    [r[0] + 20, centre(r)[1]]
}

/// A dialog's text buttons: `n` buttons 20 px tall and `width − 20` wide, the last one's
/// top at `bottom − 25 − 20`, the others stacked above it `step` apart (the exe's
/// Interceptor Orders dialog; the step is **derived**: 22). First button on top.
pub fn stack_buttons(dialog: IRect, n: usize, step: i32) -> Vec<IRect> {
    let bottom = dialog[1] + dialog[3];
    let last_top = bottom - 25 - 20;
    (0..n)
        .map(|i| {
            let from_bottom = (n - 1 - i) as i32;
            [dialog[0] + 10, last_top - from_bottom * step, dialog[2] - 20, 20]
        })
        .collect()
}

/// `n` buttons in `r`: a row of equal buttons (at most `max_w` wide, `gap` apart) when
/// each would be at least `min_w` wide, else a column of 20 px buttons `gap` apart, closer
/// when they would not all fit. Buttons that still do not fit are left out.
pub fn button_block(r: IRect, n: usize, max_w: i32, min_w: i32, gap: i32) -> Vec<IRect> {
    if n == 0 {
        return Vec::new();
    }
    let k = n as i32;
    let w = ((r[2] - gap * (k - 1)) / k).min(max_w);
    if w >= min_w {
        let h = r[3].min(20);
        return (0..k).map(|i| [r[0] + i * (w + gap), r[1], w, h]).collect();
    }
    // The gap with which all of them just fit, when that is less than the one asked for.
    let tight = if k > 1 { (r[3] - 20 * k) / (k - 1) } else { gap };
    let gap = if tight >= 1 { gap.min(tight) } else { gap };
    let fit = ((r[3] + gap) / (20 + gap)).max(0) as usize;
    (0..n.min(fit)).map(|i| [r[0], r[1] + i as i32 * (20 + gap), r[2].min(max_w), 20]).collect()
}

/// How many rows `size` tall, one every `pitch`, fit in `h` (at least one).
pub fn rows_that_fit(h: i32, pitch: i32, size: i32) -> usize {
    if h < size || pitch <= 0 {
        return 1;
    }
    ((h - size) / pitch + 1) as usize
}

/// A row's text cut to `w` pixels with "..." (the list box truncates a cell that is wider
/// than its column, RQ-UI-13).
pub fn ellipsize(face: &text::Face, s: &str, w: i32) -> String {
    if text::width(face, s, false) <= w {
        return s.to_string();
    }
    let dots = text::width(face, "...", false);
    let mut out = String::new();
    for c in s.chars() {
        let mut next = out.clone();
        next.push(c);
        if text::width(face, &next, false) + dots > w {
            break;
        }
        out = next;
    }
    format!("{}...", out.trim_end())
}

/// A picture `size` drawn over `dst` with its ends in shape and its middle stretched: the
/// (destination, source) rectangles of the left end, the middle and the right end. `cap`
/// is an end's width in the picture's pixels (`None`: half its height).
fn three_slice(dst: [f32; 4], size: [f32; 2], cap: Option<f32>) -> [([f32; 4], [f32; 4]); 3] {
    let [x, y, w, h] = dst;
    let cap = cap.unwrap_or(size[1] * 0.5).min(size[0] * 0.5);
    // The picture is scaled to the button's height; the ends never pass its middle.
    let end = (cap * h / size[1].max(1.0)).min(w * 0.5);
    [
        ([x, y, end, h], [0.0, 0.0, cap, size[1]]),
        ([x + end, y, w - 2.0 * end, h], [cap, 0.0, size[0] - 2.0 * cap, size[1]]),
        ([x + w - end, y, end, h], [size[0] - cap, 0.0, cap, size[1]]),
    ]
}

/// Draws a text button in the skin's style at design rect `r` and returns whether it was
/// clicked this frame. `down` is whether the mouse button is held (for the pressed look).
#[allow(clippy::too_many_arguments)]
pub fn draw_text_button(
    ui: &Ui,
    style: &TextButtonStyle,
    layout: &Layout,
    r: IRect,
    label: &str,
    mouse: Vec2,
    clicked: bool,
    down: bool,
    buf: &mut Vec<Placed>,
) -> bool {
    let p = text_button(r);
    let screen = layout.rect(r.map(|v| v as f32));
    ui.focus.spot(screen);
    let inside = super::widgets::contains(screen, mouse);
    let c = |v: [f32; 4]| Color::new(v[0], v[1], v[2], v[3]);
    let [up, hover, pressed] = &style.images;
    let picture = match (inside, down) {
        (true, true) => pressed.as_ref().or(up.as_ref()),
        (true, false) => hover.as_ref().or(up.as_ref()),
        _ => up.as_ref(),
    };
    let picture = picture.and_then(|i| ui.image(i));
    if let Some(tex) = picture {
        for (dst, src) in three_slice(screen, [tex.width(), tex.height()], style.cap) {
            draw_part(tex, dst, src);
        }
    } else if inside && down {
        let f = layout.rect(p.fill.map(|v| v as f32));
        draw_rectangle(f[0], f[1], f[2], f[3], c(style.fill));
    }
    for [x0, y, x1] in p.lines.into_iter().filter(|_| picture.is_none()) {
        let l = layout.rect([x0 as f32, y as f32, (x1 - x0) as f32, 1.0]);
        draw_rectangle(l[0], l[1], l[2], l[3].max(1.0), c(style.line));
    }
    match style.font.as_deref().and_then(|f| ui.sheet(f)) {
        Some(sheet) => fitted(ui, sheet, layout, label, p.caption, r, c(style.colour), inside, buf),
        None => {
            // No sheet font: the skin's TrueType font, centred.
            let size = (screen[3] * 0.55).max(8.0);
            ui.text_fitted(label, screen, size, c(style.colour), inside);
        }
    }
    clicked && inside
}

/// Where a prompt's parts go in the dialog style's design space: the dialog rect, the
/// caption's anchor, the text's rect and the buttons. `n_lines` is the text wrapped to
/// `width − 20`; `lh` and `wrap_offset` are the body font's.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogLayout {
    pub rect: IRect,
    pub title: [i32; 2],
    pub body: IRect,
    pub buttons: Vec<IRect>,
}

/// Lays a prompt out: the text's box holds its lines as DrawTextRect places them (one
/// line centred in two line steps; more from `lh/2 + lh` down), the buttons stack up
/// from the bottom (see [`stack_buttons`]), and the whole is centred in the design space.
///
/// `capsule_h`: the buttons are one row of capsules this tall (else stacked text buttons).
pub fn dialog_layout(
    style: &DialogStyle,
    n_lines: usize,
    lh: i32,
    wrap_offset: i32,
    n_buttons: usize,
    capsule_h: Option<i32>,
) -> DialogLayout {
    let step = lh + lh / 3;
    let body_h = (n_lines.max(1) as i32 + 1) * step + wrap_offset;
    let nb = n_buttons as i32;
    let buttons_h = match capsule_h {
        Some(h) if nb > 0 => h,
        _ if nb > 0 => 20 + (nb - 1) * style.button_step,
        _ => 0,
    };
    let h = style.body_top + body_h + 6 + buttons_h + 25;
    let w = style.width;
    let (dw, dh) = (style.design[0] as i32, style.design[1] as i32);
    let rect = [(dw - w) / 2, (dh - h) / 2, w, h];
    DialogLayout {
        rect,
        title: [rect[0] + w / 2, rect[1] + style.title_y],
        body: [rect[0] + 10, rect[1] + style.body_top, w - 20, body_h],
        buttons: stack_buttons(rect, n_buttons, style.button_step),
    }
}

/// The rects a frame piece `w` × `h` covers on a dialog rect: one at its anchor, or a
/// row (column) of them along the side when tiled, inset by the offset at both ends. The
/// last tile is cut to fit (its rect is narrower than the image).
pub fn frame_piece(dialog: IRect, at: Anchor, offset: [i32; 2], tile: Option<char>, w: i32, h: i32) -> Vec<IRect> {
    let [l, t, dw, dh] = dialog;
    let (r, b) = (l + dw, t + dh);
    let (cx, cy) = (l + dw / 2, t + dh / 2);
    let (x, y) = match at {
        Anchor::TopLeft => (l, t),
        Anchor::Top => (cx - w / 2, t),
        Anchor::TopRight => (r - w, t),
        Anchor::Left => (l, cy - h / 2),
        Anchor::Right => (r - w, cy - h / 2),
        Anchor::BottomLeft => (l, b - h),
        Anchor::Bottom => (cx - w / 2, b - h),
        Anchor::BottomRight => (r - w, b - h),
    };
    let (x, y) = (x + offset[0], y + offset[1]);
    match tile {
        Some('x') if w > 0 => tiles(l + offset[0], r - offset[0], w).map(|(tx, tw)| [tx, y, tw, h]).collect(),
        Some('y') if h > 0 => tiles(t + offset[1], b - offset[1], h).map(|(ty, th)| [x, ty, w, th]).collect(),
        _ => vec![[x, y, w, h]],
    }
}

/// Tiles of size `step` from `from` to `to` (the last cut short): `(start, length)`.
fn tiles(from: i32, to: i32, step: i32) -> impl Iterator<Item = (i32, i32)> {
    (from..to).step_by(step.max(1) as usize).map(move |p| (p, step.min(to - p)))
}

/// A message-box capsule on rect `r` (sprite rows N, N+1, N+2; Interceptor.exe 0x41835a):
/// the left cap at its left, the right cap at its right, the middle tiled between.
pub fn capsule_parts(r: IRect, cap_w: i32, mid_w: i32) -> (IRect, Vec<IRect>, IRect) {
    let [x, y, w, h] = r;
    let left = [x, y, cap_w, h];
    let right = [x + w - cap_w, y, cap_w, h];
    let mids = tiles(x + cap_w, x + w - cap_w, mid_w).map(|(mx, mw)| [mx, y, mw, h]).collect();
    (left, mids, right)
}

/// A row of capsules of the given widths, `h` tall, centred on the dialog with `gap`
/// between, their bottom 25 px above the dialog's (DERIVED: the capsules' placement in
/// the original's boxes is not recovered).
pub fn capsule_row(dialog: IRect, widths: &[i32], h: i32, gap: i32) -> Vec<IRect> {
    let total: i32 = widths.iter().sum::<i32>() + gap * (widths.len() as i32 - 1).max(0);
    let mut x = dialog[0] + (dialog[2] - total) / 2;
    let y = dialog[1] + dialog[3] - 25 - h;
    widths
        .iter()
        .map(|w| {
            let r = [x, y, *w, h];
            x += w + gap;
            r
        })
        .collect()
}

/// The blinking bar behind the placed text of a prompt that is typed into (`caret`: the
/// spaces before it; `None`: no bar).
fn text_caret(sheet: &SheetFace, layout: &Layout, placed: &[text::Placed], caret: Option<usize>) {
    if let Some([x, y]) = caret.and_then(|spaces| text::end_of(&sheet.face(), placed, spaces)) {
        super::widgets::draw_caret(layout.rect([x as f32 + 1.0, y as f32, 2.0, sheet.font.size as f32]));
    }
}

/// A prompt in the skin's `dialog` style: dims the screen, draws a panel with the caption,
/// the text and stacked text buttons in the style's design space. `None` when the
/// style's fonts are not loaded (the caller draws its plain prompt); else the button
/// clicked this frame, if any.
#[allow(clippy::too_many_arguments)]
pub fn dialog(
    ui: &Ui,
    style: &DialogStyle,
    mouse: Vec2,
    clicked: bool,
    kind: &str,
    title: &str,
    body: &str,
    buttons: &[&str],
) -> Option<Option<usize>> {
    let title_sheet = style.title_font.as_deref().and_then(|f| ui.sheet(f))?;
    let body_sheet = style.body_font.as_deref().and_then(|f| ui.sheet(f))?;
    let (sw, sh) = (screen_width(), screen_height());
    let layout = Layout::new(vec2(sw, sh), vec2(style.design[0], style.design[1]));
    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
    if !style.kits.is_empty() {
        if let Some(hit) =
            kit_dialog(ui, style, &layout, title_sheet, body_sheet, mouse, clicked, kind, title, body, buttons)
        {
            return Some(hit);
        }
    }
    // (`~` makes a button of the original's box as wide as the box; here it is left out.)
    let buttons: Vec<&str> = buttons.iter().map(|b| super::msgbox::full_width(b).0).collect();
    let buttons = buttons.as_slice();
    let (body, caret) = super::widgets::split_caret(body);
    let bf = body_sheet.face();
    let lines = text::wrap(&bf, body, style.width - 20, false);
    // Capsule buttons when the style has them and their six sprites are loaded.
    let capsule: Option<Vec<&Texture2D>> = style
        .capsule
        .as_ref()
        .and_then(|c| (0..6).map(|k| ui.image(&if k == 0 { c.clone() } else { format!("{c}+{k}") })).collect());
    let cap_h = capsule.as_ref().map(|c| c[0].height() as i32);
    // A title too long for the box takes more lines, and what is under it moves down.
    let titles = text::wrap(&title_sheet.face(), title, style.width - 20, false);
    let title_step = title_sheet.font.line_height as i32;
    let taller = (titles.len() > 1).then(|| {
        let body_top = style.body_top + (titles.len() as i32 - 1) * title_step;
        DialogStyle { body_top, ..style.clone() }
    });
    let d = dialog_layout(
        taller.as_ref().unwrap_or(style),
        lines.len(),
        body_sheet.font.line_height as i32,
        bf.wrap_offset,
        buttons.len(),
        cap_h,
    );
    let pr = layout.rect(d.rect.map(|v| v as f32));
    // The body: the style's fill tiled over it, else the skin's panel.
    match style.fill.as_deref().and_then(|f| ui.image(f)) {
        Some(fill) => {
            let (fw, fh) = (fill.width() as i32, fill.height() as i32);
            for (ty, th) in tiles(d.rect[1], d.rect[1] + d.rect[3], fh) {
                for (tx, tw) in tiles(d.rect[0], d.rect[0] + d.rect[2], fw) {
                    draw_part(
                        fill,
                        layout.rect([tx as f32, ty as f32, tw as f32, th as f32]),
                        [0.0, 0.0, tw as f32, th as f32],
                    );
                }
            }
        }
        None => ui.panel(pr[0], pr[1], pr[2], pr[3]),
    }
    // The frame pieces around it.
    for piece in &style.frame {
        draw_frame_piece(ui, piece, d.rect, &layout);
    }
    let mut buf = Vec::new();
    for (n, line) in titles.iter().enumerate() {
        let at = [d.title[0], d.title[1] + n as i32 * title_step];
        caption(ui, title_sheet, &layout, line.trim_end(), at, Align::Centre, WHITE, &mut buf);
    }
    buf.clear();
    text::draw_text_rect(&bf, body, d.body, Align::Left, false, &mut buf);
    ui.draw_glyphs(body_sheet, &buf, &layout, WHITE);
    text_caret(body_sheet, &layout, &buf, caret);
    let down = is_mouse_button_down(MouseButton::Left);
    let mut hit = None;
    if let (Some(caps), Some(h)) = (&capsule, cap_h) {
        // Message-box capsules: caption in the title font (23010) at (cx, cy − 2), pressed
        // (+1, +1); each as wide as its caption plus the two caps (DERIVED).
        let (cap_w, mid_w) = (caps[0].width() as i32, caps[1].width() as i32);
        let tf = title_sheet.face();
        let widths: Vec<i32> =
            buttons.iter().map(|b| (text::width(&tf, b, false) + 2 * cap_w + 8).max(2 * cap_w + 2 * mid_w)).collect();
        for (i, (label, r)) in buttons.iter().zip(capsule_row(d.rect, &widths, h, 8)).enumerate() {
            let sr = layout.rect(r.map(|v| v as f32));
            ui.focus.spot(sr);
            let inside = super::widgets::contains(sr, mouse);
            let pressed = inside && down;
            let (l, mids, rt) = capsule_parts(r, cap_w, mid_w);
            let k = if pressed { 3 } else { 0 };
            draw_part(caps[k], layout.rect(l.map(|v| v as f32)), [0.0, 0.0, cap_w as f32, h as f32]);
            for m in mids {
                draw_part(caps[k + 1], layout.rect(m.map(|v| v as f32)), [0.0, 0.0, m[2] as f32, h as f32]);
            }
            draw_part(caps[k + 2], layout.rect(rt.map(|v| v as f32)), [0.0, 0.0, cap_w as f32, h as f32]);
            caption(ui, title_sheet, &layout, label, capsule_caption(r, pressed), Align::Centre, WHITE, &mut buf);
            if clicked && inside {
                hit = Some(i);
            }
        }
        return Some(hit);
    }
    let tb = ui.skin.text_button.clone().unwrap_or_default();
    for (i, (label, r)) in buttons.iter().zip(&d.buttons).enumerate() {
        if draw_text_button(ui, &tb, &layout, *r, label, mouse, clicked, down, &mut buf) {
            hit = Some(i);
        }
    }
    Some(hit)
}

/// The area a frame's fill covers: up to the middle of each edge, so that it neither shows
/// past the frame nor leaves a gap inside it.
fn under_edges([l, t, w, h]: IRect, kit: &super::msgbox::Kit) -> IRect {
    let (left, top) = (kit[2][0] / 2, kit[0][1] / 2);
    [l + left, t + top, w - left - kit[3][0] / 2, h - top - kit[1][1] / 2]
}

/// The box of a dialog screen (`frame:`), in the look of the skin's prompts: the fill and
/// the frame kit tiled around it, or the skin's panel and its frame pieces.
///
/// `window` is what the fill covers, for a kit whose edges are wider than its frame (the
/// original's third); `None`: up to the middle of the edges.
pub fn dialog_frame(ui: &Ui, rect: IRect, frame_style: u8, layout: &Layout, window: Option<IRect>) {
    let to_screen = |r: IRect| layout.rect(r.map(|v| v as f32));
    let style = ui.skin.dialog.as_ref();
    let kit_name = if frame_style == 0 { "rows2".to_string() } else { format!("style{frame_style}") };
    let base = style.and_then(|s| s.kit(&kit_name));
    let pieces: Option<Vec<&Texture2D>> =
        base.and_then(|b| (0..8).map(|i| ui.image(&DialogStyle::row(b, i))).collect::<Option<_>>());
    if let Some(pieces) = pieces {
        let mut kit: super::msgbox::Kit = [[0; 2]; 8];
        for (k, t) in kit.iter_mut().zip(&pieces) {
            *k = [t.width() as i32, t.height() as i32];
        }
        let inner = window.unwrap_or_else(|| under_edges(rect, &kit));
        if window.is_some() {
            // The fill's picture has holes; what is behind the box must not show through them.
            let r = to_screen(inner);
            draw_rectangle(r[0], r[1], r[2], r[3], Color::new(0.0, 0.01, 0.06, 1.0));
        }
        let fills = style.map(|s| [s.fill_large.as_deref(), s.fill.as_deref()]).unwrap_or_default();
        match fills.into_iter().flatten().find_map(|f| ui.image(f)) {
            Some(f) => {
                let (d, s) = super::msgbox::fill_rect(inner, inner, f.width() as i32, f.height() as i32);
                draw_part(f, to_screen(d), s.map(|v| v as f32));
            }
            None => {
                let r = to_screen(inner);
                draw_rectangle(r[0], r[1], r[2], r[3], ui.colour("panel"));
            }
        }
        for (i, r) in super::msgbox::kit_pieces(rect, &kit) {
            draw_part(pieces[i], to_screen(r), [0.0, 0.0, r[2] as f32, r[3] as f32]);
        }
        if let Some(style) = style.filter(|_| window.is_some()) {
            live_pieces(ui, style, frame_style, rect, &kit, layout);
        }
        return;
    }
    let r = to_screen(rect);
    ui.panel(r[0], r[1], r[2], r[3]);
    for piece in style.map(|s| s.frame.as_slice()).unwrap_or_default() {
        draw_frame_piece(ui, piece, rect, layout);
    }
}

/// The original's message box (`dialog.kits`, `app::msgbox`): its style from the
/// prompt's kind, sized and laid out as the exe does, the fill centred and clipped to
/// the box, the frame kit tiled around it, the style's live pieces, the caption, the text
/// centred in the text rect (inset 5 px) and capsule buttons on the exe's rows. `None`
/// when a needed kit's images are not loaded (the caller falls back to the plain box).
#[allow(clippy::too_many_arguments)]
fn kit_dialog(
    ui: &Ui,
    style: &DialogStyle,
    layout: &Layout,
    title_sheet: &SheetFace,
    body_sheet: &SheetFace,
    mouse: Vec2,
    clicked: bool,
    kind: &str,
    title: &str,
    body: &str,
    buttons: &[&str],
) -> Option<Option<usize>> {
    use super::msgbox::{self, KitChoice};
    let (body, caret) = super::widgets::split_caret(body);
    let frame_style = style.style_for(kind);
    let sizes = |name: &str| -> Option<(Vec<&Texture2D>, msgbox::Kit)> {
        let base = style.kit(name)?;
        let pieces: Vec<&Texture2D> = (0..8).map(|i| ui.image(&DialogStyle::row(base, i))).collect::<Option<_>>()?;
        let mut kit: msgbox::Kit = [[0; 2]; 8];
        for (k, t) in kit.iter_mut().zip(&pieces) {
            *k = [t.width() as i32, t.height() as i32];
        }
        Some((pieces, kit))
    };
    let two = sizes("rows2")?;
    let more = sizes("rows3").unwrap_or_else(|| two.clone());
    // Style 0 has no kit of its own: the two-row kit stands in.
    let own = if frame_style == 0 { two.clone() } else { sizes(&format!("style{frame_style}"))? };
    let (tf, bf) = (title_sheet.face(), body_sheet.face());
    // The exe draws the title upper-cased.
    let heading = title.to_uppercase();
    // A `~` before a label makes the button full-width (§4.9); it is not shown.
    let labels: Vec<(&str, bool)> = buttons.iter().map(|b| msgbox::full_width(b)).collect();
    let button_w: Vec<i32> = labels.iter().map(|(b, _)| text::width(&tf, b, false)).collect();
    let full: Vec<bool> = labels.iter().map(|(_, f)| *f).collect();
    let lh = body_sheet.font.line_height as i32;
    let (m, choice) = msgbox::layout(
        frame_style,
        &own.1,
        &two.1,
        &more.1,
        text::width(&tf, &heading, false),
        text::width(&bf, body, false),
        lh,
        &button_w,
        &full,
    );
    let (pieces, kit) = match choice {
        KitChoice::Own => &own,
        KitChoice::TwoRows => &two,
        KitChoice::MoreRows => &more,
    };
    let to_screen = |r: [i32; 4]| layout.rect(r.map(|v| v as f32));
    // The fill: row 430 when the box fits in it, else row 429 — centred on the text rect and
    // clipped to it, drawn before the frame (`ui-framework.md` §4.8, verified).
    let small = style.fill.as_deref().and_then(|f| ui.image(f));
    let large = style.fill_large.as_deref().and_then(|f| ui.image(f));
    let fill = match (small, large) {
        (Some(s), l) if m.frame[2] <= s.width() as i32 && m.frame[3] <= s.height() as i32 || l.is_none() => Some(s),
        (_, l) => l,
    };
    if let Some(f) = fill {
        // The kits for more button rows have an opening wider than the text rect: there the
        // fill reaches under the frame's edges, or the screen would show between the two.
        let area = if matches!(choice, KitChoice::Own) { m.client } else { under_edges(m.frame, kit) };
        let (d, s) = msgbox::fill_rect(area, area, f.width() as i32, f.height() as i32);
        draw_part(f, to_screen(d), s.map(|v| v as f32));
    }
    for (i, r) in msgbox::kit_pieces(m.frame, kit) {
        draw_part(pieces[i], to_screen(r), [0.0, 0.0, r[2] as f32, r[3] as f32]);
    }
    if matches!(choice, KitChoice::Own) {
        live_pieces(ui, style, frame_style, m.frame, kit, layout);
    }
    // The caption: only style 3 draws one, at (text centre, top + 54), centred (§4.3);
    // the other styles show the message text alone (the exe's "title" routine 0x519622
    // draws the message itself in the text rect — DERIVED reading).
    let mut buf = Vec::new();
    if frame_style == 3 {
        let cx = m.client[0] + m.client[2] / 2;
        caption(ui, title_sheet, layout, &heading, [cx, m.frame[1] + 54], Align::Centre, WHITE, &mut buf);
    }
    buf.clear();
    // The text: centred in the text rect inset 5 px each side; no clip, no growth (text
    // taller than the rect runs onto the frame art, as in the exe).
    let text_rect = [m.client[0] + 5, m.client[1], m.client[2] - 10, m.client[3]];
    text::draw_text_rect(&bf, body, text_rect, Align::Centre, false, &mut buf);
    ui.draw_glyphs(body_sheet, &buf, layout, WHITE);
    text_caret(body_sheet, layout, &buf, caret);
    // The buttons: capsules on the 14 px button rects (centred on them).
    let caps: Option<Vec<&Texture2D>> =
        style.capsule.as_ref().and_then(|c| (0..6).map(|k| ui.image(&DialogStyle::row(c, k))).collect());
    let down = is_mouse_button_down(MouseButton::Left);
    let mut hit = None;
    for (i, ((label, _), br)) in labels.iter().zip(&m.buttons).enumerate() {
        let inside = super::widgets::contains(to_screen(*br), mouse);
        let pressed = inside && down;
        match &caps {
            Some(caps) => {
                // (`draw_text_button` below reports its own place.)
                ui.focus.spot(to_screen(*br));
                let (cw, mw, chh) = (caps[0].width() as i32, caps[1].width() as i32, caps[0].height() as i32);
                let cr = [br[0], br[1] + (br[3] - chh) / 2, br[2], chh];
                let (lp, mids, rp) = capsule_parts(cr, cw, mw);
                let k = if pressed { 3 } else { 0 };
                draw_part(caps[k], to_screen(lp), [0.0, 0.0, cw as f32, chh as f32]);
                for mm in mids {
                    draw_part(caps[k + 1], to_screen(mm), [0.0, 0.0, mm[2] as f32, chh as f32]);
                }
                draw_part(caps[k + 2], to_screen(rp), [0.0, 0.0, cw as f32, chh as f32]);
                caption_at(ui, title_sheet, layout, label, capsule_caption(cr, pressed), &mut buf);
            }
            None => {
                let tb = ui.skin.text_button.clone().unwrap_or_default();
                draw_text_button(ui, &tb, layout, *br, label, mouse, false, down, &mut buf);
            }
        }
        if clicked && inside {
            hit = Some(i);
        }
    }
    Some(hit)
}

/// The moving pieces of a style's own kit on the box `frame`, on the dialog counter (every
/// 5 ticks).
pub fn live_pieces(
    ui: &Ui,
    style: &DialogStyle,
    frame_style: u8,
    frame: IRect,
    kit: &super::msgbox::Kit,
    layout: &Layout,
) {
    use super::msgbox;
    let to_screen = |r: IRect| layout.rect(r.map(|v| v as f32));
    let ticks = (get_time() * 60.0) as u64;
    let step = msgbox::step(ticks);
    let [l, t, w, h] = frame;
    let (r, b) = (l + w, t + h);
    let base = style.kit(&format!("style{frame_style}"));
    let row = |i: usize| base.and_then(|bs| ui.image(&DialogStyle::row(bs, i)));
    let put = |i: usize, x: i32, y: i32| {
        if let Some(tex) = row(i) {
            let (tw, th) = (tex.width(), tex.height());
            draw_part(tex, to_screen([x, y, tw as i32, th as i32]), [0.0, 0.0, tw, th]);
        }
    };
    match frame_style {
        // The knob in the top-right corner, back and forth.
        1 => {
            let kw = row(8).map_or(0, |t| t.width() as i32);
            put(8 + msgbox::knob_frame(step), r - kw, t);
        }
        // The ornament on the top edge; two sliders running along the sides.
        2 => {
            if let Some(o) = row(8) {
                put(8, l + (w - o.width() as i32) / 2, t + (kit[0][1] - o.height() as i32) / 2);
            }
            let sh = row(9).map_or(0, |t| t.height() as i32);
            let span = (h - kit[4][1] - kit[7][1] - sh).max(0);
            let y = t + kit[4][1] + msgbox::slider_offset(ticks, kit[2][1], span);
            put(9, l, y);
            let rw = row(10).map_or(0, |t| t.width() as i32);
            put(10, r - rw, y);
        }
        // The blinking ornament at (r − 47, b − 54).
        3 if msgbox::ornament_on(step) => put(8, r - 47, b - 54),
        _ => {}
    }
}

/// Draws a capsule button of the message boxes centred on `br` (or, without the capsule's
/// pictures, a text button) and returns whether it was clicked.
#[allow(clippy::too_many_arguments)]
pub fn capsule_button(
    ui: &Ui,
    style: &DialogStyle,
    layout: &Layout,
    br: IRect,
    label: &str,
    mouse: Vec2,
    down: bool,
    clicked: bool,
) -> bool {
    let mut buf = Vec::new();
    let caps: Option<Vec<&Texture2D>> =
        style.capsule.as_ref().and_then(|c| (0..6).map(|k| ui.image(&DialogStyle::row(c, k))).collect());
    let sheet = style.title_font.as_deref().and_then(|f| ui.sheet(f));
    let (Some(caps), Some(sheet)) = (caps, sheet) else {
        let tb = ui.skin.text_button.clone().unwrap_or_default();
        return draw_text_button(ui, &tb, layout, br, label, mouse, clicked, down, &mut buf);
    };
    let screen = layout.rect(br.map(|v| v as f32));
    ui.focus.spot(screen);
    let inside = super::widgets::contains(screen, mouse);
    let pressed = inside && down;
    let (cw, mw, chh) = (caps[0].width() as i32, caps[1].width() as i32, caps[0].height() as i32);
    let cr = [br[0], br[1] + (br[3] - chh) / 2, br[2], chh];
    let (lp, mids, rp) = capsule_parts(cr, cw, mw);
    let k = if pressed { 3 } else { 0 };
    let put = |t: &Texture2D, r: IRect, w: i32| {
        draw_part(t, layout.rect(r.map(|v| v as f32)), [0.0, 0.0, w as f32, chh as f32]);
    };
    put(caps[k], lp, cw);
    for m in mids {
        put(caps[k + 1], m, m[2]);
    }
    put(caps[k + 2], rp, cw);
    caption_at(ui, sheet, layout, label, capsule_caption(cr, pressed), &mut buf);
    clicked && inside
}

/// A caption centred at `at` on its button `r`. One too long for the button is cut at the
/// button's edges, and runs along while the pointer is on it (`under`).
#[allow(clippy::too_many_arguments)]
fn fitted(
    ui: &Ui,
    sheet: &SheetFace,
    layout: &Layout,
    s: &str,
    at: [i32; 2],
    r: IRect,
    tint: Color,
    under: bool,
    buf: &mut Vec<Placed>,
) {
    /// Kept free at both ends, for the button's own edge.
    const EDGE: i32 = 5;
    let w = text::width(&sheet.face(), s, false);
    // (One that only touches the edge still fits, as the original's own do.)
    if w <= r[2] {
        return caption(ui, sheet, layout, s, at, Align::Centre, tint, buf);
    }
    let inner = layout.rect([(r[0] + EDGE) as f32, r[1] as f32, (r[2] - 2 * EDGE).max(1) as f32, r[3] as f32]);
    let over = (w - (r[2] - 2 * EDGE)) as f32;
    let run = ui.run_along(inner, over, under).round() as i32;
    crate::render::clipped(inner, || {
        caption(ui, sheet, layout, s, [r[0] + EDGE - run, at[1]], Align::Left, tint, buf);
    });
}

/// A centred caption at an anchor.
fn caption_at(ui: &Ui, sheet: &SheetFace, layout: &Layout, s: &str, at: [i32; 2], buf: &mut Vec<Placed>) {
    caption(ui, sheet, layout, s, at, Align::Centre, WHITE, buf);
}

/// Draws the `src` part (x, y, w, h in the image) of an image into a screen rect.
fn draw_part(tex: &Texture2D, dst: [f32; 4], src: [f32; 4]) {
    draw_texture_ex(
        tex,
        dst[0],
        dst[1],
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(dst[2], dst[3])),
            source: Some(Rect::new(src[0], src[1], src[2], src[3])),
            ..Default::default()
        },
    );
}

/// Draws a frame piece (its image loaded by the skin) on a dialog rect.
fn draw_frame_piece(ui: &Ui, piece: &FramePiece, dialog: IRect, layout: &Layout) {
    let Some(tex) = ui.image(&piece.image) else { return };
    let (w, h) = (tex.width() as i32, tex.height() as i32);
    for r in frame_piece(dialog, piece.at, piece.offset, piece.tile, w, h) {
        draw_part(tex, layout.rect(r.map(|v| v as f32)), [0.0, 0.0, r[2] as f32, r[3] as f32]);
    }
}

/// A line of news in a strip across the foot of the window, in the skin's prompt font on
/// its panel. `false` when the skin has no such font.
pub fn strip(ui: &Ui, said: &str) -> bool {
    let Some(style) = &ui.skin.dialog else { return false };
    let Some(sheet) = style.body_font.as_deref().and_then(|f| ui.sheet(f)) else { return false };
    let layout = Layout::new(vec2(screen_width(), screen_height()), vec2(style.design[0], style.design[1]));
    let shown = ellipsize(&sheet.face(), said, style.design[0] as i32 - 60);
    let (w, h) = (text::width(&sheet.face(), &shown, false) + 24, sheet.font.line_height as i32 + 8);
    let r = [(style.design[0] as i32 - w) / 2, style.design[1] as i32 - h - 6, w, h];
    let s = layout.rect(r.map(|v| v as f32));
    ui.panel(s[0], s[1], s[2], s[3]);
    let mut buf = Vec::new();
    text::draw_text_rect(&sheet.face(), &shown, r, Align::Centre, false, &mut buf);
    ui.draw_glyphs(sheet, &buf, &layout, WHITE);
    true
}

/// Draws one line of text in a sheet font anchored at `at` (DrawText rules).
#[allow(clippy::too_many_arguments)]
pub fn caption(
    ui: &Ui,
    sheet: &SheetFace,
    layout: &Layout,
    s: &str,
    at: [i32; 2],
    align: Align,
    tint: Color,
    buf: &mut Vec<Placed>,
) {
    buf.clear();
    text::draw_text(&sheet.face(), s, at[0], at[1], align, false, buf);
    ui.draw_glyphs(sheet, buf, layout, tint);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::sheetfont::{tests::synthetic_sheet, SheetFont};

    #[test]
    fn a_fill_reaches_the_middle_of_the_frames_edges() {
        let mut kit: super::super::msgbox::Kit = [[0; 2]; 8];
        (kit[0], kit[1], kit[2], kit[3]) = ([5, 20], [5, 60], [30, 5], [40, 5]);
        assert_eq!(under_edges([100, 50, 400, 300], &kit), [115, 60, 365, 260]);
    }

    #[test]
    fn a_pictured_button_keeps_its_ends_and_stretches_its_middle() {
        // A 260 x 44 picture at half size, twice as long as it is.
        let [l, m, r] = three_slice([10.0, 5.0, 260.0, 22.0], [260.0, 44.0], Some(20.0));
        assert_eq!(l, ([10.0, 5.0, 10.0, 22.0], [0.0, 0.0, 20.0, 44.0]));
        assert_eq!(m, ([20.0, 5.0, 240.0, 22.0], [20.0, 0.0, 220.0, 44.0]));
        assert_eq!(r, ([260.0, 5.0, 10.0, 22.0], [240.0, 0.0, 20.0, 44.0]));
        // A button narrower than its two ends: they meet in the middle.
        let [l, m, _] = three_slice([0.0, 0.0, 8.0, 22.0], [260.0, 44.0], None);
        assert_eq!((l.0[2], m.0[2]), (4.0, 0.0));
    }

    #[test]
    fn a_text_buttons_parts_come_from_its_rect() {
        let p = text_button([100, 200, 150, 20]);
        assert_eq!(p.caption, [175, 210], "the centre of the rect");
        assert_eq!(p.lines, [[105, 198, 245], [105, 221, 245]], "inflated by (-5, +2)");
        assert_eq!(p.fill, [100, 204, 150, 12], "inflated by (0, -4)");
        // An odd size rounds down, as (left + right) / 2.
        assert_eq!(centre([0, 0, 5, 7]), [2, 3]);
    }

    #[test]
    fn capsule_and_check_row_captions() {
        assert_eq!(capsule_caption([10, 10, 80, 20], false), [50, 18]);
        assert_eq!(capsule_caption([10, 10, 80, 20], true), [51, 19], "pressed: one right, one down");
        assert_eq!(check_label([30, 40, 200, 16]), [50, 48]);
    }

    #[test]
    fn dialog_buttons_stack_up_from_the_bottom() {
        let b = stack_buttons([100, 100, 300, 200], 3, 22);
        assert_eq!(b[2], [110, 255, 280, 20], "the last: top at bottom - 25 - 20");
        assert_eq!((b[1][1], b[0][1]), (233, 211), "the others above it");
    }

    #[test]
    fn a_prompt_is_laid_out_from_its_text_and_buttons() {
        let style = DialogStyle { width: 300, title_y: 20, body_top: 32, button_step: 22, ..Default::default() };
        // Two lines of a 14 px font (step 18), two buttons.
        let d = dialog_layout(&style, 2, 14, 4, 2, None);
        let h = 32 + (3 * 18 + 4) + 6 + (20 + 22) + 25;
        assert_eq!(d.rect, [170, (480 - h) / 2, 300, h]);
        assert_eq!(d.title, [320, d.rect[1] + 20]);
        assert_eq!(d.body, [180, d.rect[1] + 32, 280, 58]);
        assert_eq!(d.buttons.len(), 2);
        assert!(d.body[1] + d.body[3] <= d.buttons[0][1], "the text ends above the first button");
        assert_eq!(d.buttons[1][1] + 20 + 25, d.rect[1] + d.rect[3], "the last button 25 px above the bottom");
    }

    #[test]
    fn frame_pieces_sit_at_their_anchors_and_tile_along_sides() {
        let d = [100, 50, 200, 100];
        assert_eq!(frame_piece(d, Anchor::TopLeft, [0, 0], None, 10, 10), vec![[100, 50, 10, 10]]);
        assert_eq!(frame_piece(d, Anchor::BottomRight, [0, 0], None, 10, 10), vec![[290, 140, 10, 10]]);
        // The original's style-3 ornament: at (centre − 54, top − 47) as a Top piece moved by
        // the offset from its centred place.
        assert_eq!(
            frame_piece(d, Anchor::Top, [-54 + 11, -47], None, 23, 48),
            vec![[146, 3, 23, 48]],
            "x = centre (200) - 54"
        );
        // Tiled along the top between insets of 10: 180 px in tiles of 50, the last cut to 30.
        let t = frame_piece(d, Anchor::Top, [10, -4], Some('x'), 50, 4);
        assert_eq!(
            t.iter().map(|r| (r[0], r[2])).collect::<Vec<_>>(),
            vec![(110, 50), (160, 50), (210, 50), (260, 30)]
        );
        assert!(t.iter().all(|r| r[1] == 46));
        let c = frame_piece(d, Anchor::Left, [0, 0], Some('y'), 4, 40);
        assert_eq!(c.len(), 3);
    }

    #[test]
    fn capsules_have_caps_and_a_tiled_middle_and_sit_in_a_centred_row() {
        let (l, mids, r) = capsule_parts([10, 20, 80, 23], 24, 11);
        assert_eq!((l, r), ([10, 20, 24, 23], [66, 20, 24, 23]));
        assert_eq!(mids.iter().map(|m| (m[0], m[2])).collect::<Vec<_>>(), vec![(34, 11), (45, 11), (56, 10)]);
        let row = capsule_row([100, 100, 300, 200], &[80, 100], 23, 8);
        assert_eq!(row, vec![[156, 252, 80, 23], [244, 252, 100, 23]]);
        let dl = dialog_layout(&DialogStyle::default(), 1, 14, 0, 2, Some(23));
        assert_eq!(dl.rect[3], 32 + 2 * 18 + 6 + 23 + 25, "a capsule row instead of stacked buttons");
    }

    #[test]
    fn button_blocks_are_rows_or_columns() {
        let row = button_block([0, 0, 300, 20], 3, 150, 60, 6);
        assert_eq!(row, vec![[0, 0, 96, 20], [102, 0, 96, 20], [204, 0, 96, 20]]);
        let col = button_block([0, 0, 100, 60], 3, 150, 60, 4);
        assert_eq!(col.len(), 2, "only two 20 px buttons fit in 60 px with gaps");
        assert_eq!(col[1], [0, 24, 100, 20]);
        // Five need 100 px and four gaps: they move closer rather than lose the last.
        let close = button_block([0, 0, 100, 115], 5, 150, 60, 6);
        assert_eq!((close.len(), close[4]), (5, [0, 92, 100, 20]));
        assert!(button_block([0, 0, 10, 10], 0, 150, 60, 4).is_empty());
    }

    #[test]
    fn rows_fit_by_pitch_and_size() {
        assert_eq!(rows_that_fit(264, 34, 25), 8, "Research: 8 slots of 25 px every 34 px");
        assert_eq!(rows_that_fit(262, 34, 25), 7);
        assert_eq!(rows_that_fit(170, 16, 16), 10);
        assert_eq!(rows_that_fit(5, 16, 16), 1, "always one");
    }

    #[test]
    fn long_rows_are_cut_with_dots() {
        let (w, h, img) = synthetic_sheet(10, 26, 154, |_| 5, |_| 7);
        let f = SheetFont::parse(w, h, &img).unwrap();
        let face = text::Face { font: &f, top: 3, wrap_offset: 0, spacing: 0, centre_raise: 0 };
        assert_eq!(ellipsize(&face, "abc", 15), "abc");
        // Every glyph 5 px: "..." is 15, so 30 px leaves room for 3 letters.
        assert_eq!(ellipsize(&face, "abcdefgh", 30), "abc...");
    }
}
