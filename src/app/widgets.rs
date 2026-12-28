//! # Widgets for the strategy and menu screens (Stage 6.1)
//!
//! Small *immediate-mode* widgets: a screen calls [`button`] every frame with where the
//! button is and what it says, and gets back whether it was clicked this frame — no
//! widget objects are kept between frames, so there is nothing to keep in sync with
//! the game's own state. The few things that must persist (a list's scroll position and
//! selection) live in a plain struct the screen owns ([`ListView`]).
//!
//! Everything that is arithmetic — word wrapping, list scrolling, hit tests — is a pure
//! function, unit-tested; the drawing goes through the campaign's skin ([`Ui`]).

use super::ui::Ui;
use macroquad::prelude::*;

/// A rectangle: x, y, width, height (screen pixels unless said otherwise).
pub type Rect4 = [f32; 4];

/// Whether `p` is inside `r`.
pub fn contains(r: Rect4, p: Vec2) -> bool {
    p.x >= r[0] && p.y >= r[1] && p.x < r[0] + r[2] && p.y < r[1] + r[3]
}

/// The mouse and keys a screen reads once per frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Input {
    pub mouse: Vec2,
    /// The left button went down this frame.
    pub clicked: bool,
    /// The left button came up this frame, and whether it is down.
    pub released: bool,
    pub down: bool,
    /// Wheel movement this frame (positive: away from the user).
    pub wheel: f32,
    /// Two fingers moving on a trackpad, in pixels (`wheel` is then made of their movement,
    /// for the lists). `None`: no trackpad in use this frame.
    pub fingers: Option<Vec2>,
    /// Their spread this frame: 0.1 = a tenth larger.
    pub pinch: f32,
    pub enter: bool,
    pub escape: bool,
    /// The mouse was moved this frame.
    pub moved: bool,
    /// Esc alone leaves the campaign from its first screen; `escape` is also the pad's B.
    pub leave: bool,
    /// The click is the focus's (`app::focus`): on a list's row it acts at once, as a double
    /// click does, because the focus has selected the row already.
    pub acts: bool,
    /// Moves the map or turns a model (right stick, Shift + arrows), in pixels.
    pub pan: Vec2,
    /// Shows or hides the supply routes on the map.
    pub traffic: bool,
    /// The right button went down (or the key for it was pressed): what is under the pointer
    /// is to be looked up in the encyclopaedia.
    pub look_up: bool,
}

impl Input {
    /// This frame's input.
    pub fn read() -> Input {
        let (mx, my) = mouse_position();
        Input {
            mouse: vec2(mx, my),
            clicked: is_mouse_button_pressed(MouseButton::Left),
            released: is_mouse_button_released(MouseButton::Left),
            down: is_mouse_button_down(MouseButton::Left),
            wheel: mouse_wheel().1,
            enter: is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter),
            escape: is_key_pressed(KeyCode::Escape),
            leave: is_key_pressed(KeyCode::Escape),
            moved: mouse_delta_position() != Vec2::ZERO,
            look_up: is_mouse_button_pressed(MouseButton::Right),
            ..Default::default()
        }
    }

    /// A click inside `r`.
    pub fn clicked_in(&self, r: Rect4) -> bool {
        self.clicked && contains(r, self.mouse)
    }

    /// What is in `r` is to be looked up.
    pub fn looked_up_in(&self, r: Rect4) -> bool {
        self.look_up && contains(r, self.mouse)
    }
}

/// Turns a trackpad's fine movements into what the screens know: whole steps of the wheel.
/// Without this every frame of a movement would count as a step, some sixty a second.
#[derive(Debug, Clone, Default)]
pub struct Trackpad {
    /// Movement not yet spent on a step, in pixels.
    left: f32,
}

impl Trackpad {
    /// Pixels of movement for one step of a list.
    const STEP: f32 = 24.0;

    /// Puts this frame's use of the trackpad into `input`.
    pub fn apply(&mut self, input: &mut Input, touch: Option<crate::platform::Touch>) {
        let Some(t) = touch else { return };
        input.fingers = Some(Vec2::from(t.fingers));
        input.pinch = t.pinch;
        // Turning round starts afresh; a long flick is not remembered for more than a moment.
        if self.left * t.fingers[1] < 0.0 {
            self.left = 0.0;
        }
        self.left = (self.left + t.fingers[1]).clamp(-4.0 * Self::STEP, 4.0 * Self::STEP);
        input.wheel = 0.0;
        if self.left.abs() >= Self::STEP {
            input.wheel = self.left.signum();
            self.left -= input.wheel * Self::STEP;
        }
    }
}

/// How far a caption too long for its button by `over` pixels has moved after `t` seconds
/// under the pointer: it waits, runs to its end, waits there and starts again.
pub fn marquee(over: f32, t: f32) -> f32 {
    const WAIT: f32 = 0.6;
    const SPEED: f32 = 50.0;
    let run = over.max(0.0) / SPEED;
    let t = t.max(0.0) % (run + 2.0 * WAIT);
    ((t - WAIT) * SPEED).clamp(0.0, over.max(0.0))
}

/// Clicks played by themselves, one after another (`--click`): to try a screen's controls
/// without a hand on the mouse, and to take screenshots of what they open.
#[derive(Debug, Clone, Default)]
pub struct Clicks {
    /// Where, in the design space of the screens.
    pub at: Vec<[f32; 2]>,
    /// Frames played so far.
    frame: usize,
}

impl Clicks {
    /// Frames before the first click (the screen loads its pictures), and for each click.
    const LEAD: usize = 10;
    const EACH: usize = 12;

    /// Clicks to replay, in order (`--click`); empty = the real mouse.
    pub fn new(at: Vec<[f32; 2]>) -> Clicks {
        Clicks { at, frame: 0 }
    }

    /// Puts the next frame in place of the player's mouse, for a screen with this design
    /// size. Does nothing when there are no clicks to play.
    pub fn play(&mut self, input: &mut Input, design: [f32; 2]) {
        if let Some((at, clicked, down, released)) = self.step() {
            let l = crate::hud::Layout::new(vec2(screen_width(), screen_height()), vec2(design[0], design[1]));
            input.mouse = l.offset + vec2(at[0], at[1]) * l.scale;
            (input.clicked, input.down, input.released) = (clicked, down, released);
            input.moved = true;
        }
    }

    /// The next frame: where the cursor is, and whether the button goes down, is down and
    /// comes up. The cursor arrives before the press and stays after the release, as a
    /// hand's would. `None` when there are no clicks to play.
    pub fn step(&mut self) -> Option<([f32; 2], bool, bool, bool)> {
        let last = *self.at.last()?;
        let frame = self.frame;
        self.frame += 1;
        let Some(t) = frame.checked_sub(Self::LEAD) else { return Some((self.at[0], false, false, false)) };
        Some(match self.at.get(t / Self::EACH) {
            Some(at) => {
                let k = t % Self::EACH;
                (*at, k == 2, (2..5).contains(&k), k == 5)
            }
            None => (last, false, false, false),
        })
    }
}

/// Splits `text` into lines no wider than `width`, breaking between words (a word wider
/// than the line is cut). `measure` gives a string's width. Explicit newlines are kept.
pub fn wrap(text: &str, width: f32, measure: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if measure(&candidate) <= width || line.is_empty() && measure(word) <= width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            // A single word too wide for a line: cut it to fit.
            let mut w = String::new();
            for ch in word.chars() {
                w.push(ch);
                if measure(&w) > width && w.chars().count() > 1 {
                    w.pop();
                    out.push(std::mem::take(&mut w));
                    w.push(ch);
                }
            }
            line = w;
        }
        out.push(line);
    }
    out
}

/// A scrolling list's position: the first row shown and the selected row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ListView {
    pub first: usize,
    pub selected: usize,
    /// The selection the view was last moved to show. The view follows the selection only when
    /// it changes: otherwise every scroll would be undone by the next frame.
    shown: Option<usize>,
}

impl ListView {
    /// A list with its row `selected` chosen (brought into view when it is first drawn).
    pub fn at(selected: usize) -> ListView {
        ListView { selected, ..Default::default() }
    }

    /// Keeps the selection inside `n` rows and, when it has changed, brings it into the view of
    /// `visible` rows. Called every frame.
    pub fn fit(&mut self, n: usize, visible: usize) {
        let visible = visible.max(1);
        self.selected = self.selected.min(n.saturating_sub(1));
        if self.shown != Some(self.selected) {
            self.shown = Some(self.selected);
            if self.selected < self.first {
                self.first = self.selected;
            }
            if self.selected >= self.first + visible {
                self.first = self.selected + 1 - visible;
            }
        }
        self.first = self.first.min(n.saturating_sub(visible));
    }

    /// Scrolls the view by `rows` (negative: up) without moving the selection.
    pub fn scroll(&mut self, rows: isize, n: usize, visible: usize) {
        let max = n.saturating_sub(visible.max(1));
        self.first = (self.first as isize + rows).clamp(0, max as isize) as usize;
    }

    /// Moves the selection by `by` rows and brings it into view.
    pub fn step(&mut self, by: isize, n: usize, visible: usize) {
        if n == 0 {
            return;
        }
        self.selected = (self.selected as isize + by).clamp(0, n as isize - 1) as usize;
        // A key press shows the selection even if it could not move.
        self.shown = None;
        self.fit(n, visible);
    }
}

/// A push button: drawn in the skin, highlighted under the mouse, dimmed when disabled.
/// Returns whether it was clicked this frame.
pub fn button(ui: &Ui, input: &Input, r: Rect4, label: &str, enabled: bool) -> bool {
    let hover = enabled && contains(r, input.mouse);
    let fill = if hover { ui.colour("highlight") } else { ui.colour("panel") };
    draw_rectangle(r[0], r[1], r[2], r[3], fill);
    draw_rectangle_lines(r[0], r[1], r[2], r[3], 1.5, if enabled { ui.colour("border") } else { ui.colour("dim") });
    let size = (r[3] * 0.55).clamp(11.0, 22.0);
    let colour = if enabled { ui.colour("text") } else { ui.colour("dim") };
    ui.text_fitted(label, r, size, colour, contains(r, input.mouse));
    if enabled {
        ui.focus.spot(r);
    }
    enabled && input.clicked_in(r)
}

/// A row of buttons filling `r` from the left, each `w` wide with `gap` between; returns
/// the index clicked. Buttons that do not fit are left out (the caller sizes the row).
pub fn button_row(ui: &Ui, input: &Input, r: Rect4, labels: &[(&str, bool)], w: f32, gap: f32) -> Option<usize> {
    let mut hit = None;
    for (i, (label, enabled)) in labels.iter().enumerate() {
        let x = r[0] + i as f32 * (w + gap);
        if x + w > r[0] + r[2] + 0.5 {
            break;
        }
        if button(ui, input, [x, r[1], w, r[3]], label, *enabled) {
            hit = Some(i);
        }
    }
    hit
}

/// The rectangles of `n` buttons laid out in a grid of `cols` columns inside `r`.
pub fn grid(r: Rect4, n: usize, cols: usize, gap: f32) -> Vec<Rect4> {
    let cols = cols.max(1);
    let rows = n.div_ceil(cols).max(1);
    let w = (r[2] - gap * (cols - 1) as f32) / cols as f32;
    let h = (r[3] - gap * (rows - 1) as f32) / rows as f32;
    (0..n).map(|i| [r[0] + (i % cols) as f32 * (w + gap), r[1] + (i / cols) as f32 * (h + gap), w, h]).collect()
}

/// At the end of a prompt's text: the player is typing there, so a blinking bar stands after
/// the last letter. (A control character, which no name can contain.)
pub const CARET: char = '\u{2}';

/// A prompt's text without its [`CARET`] and the spaces before that; with one, how many
/// spaces there were (the text layout leaves them out, but the bar stands behind them).
pub(super) fn split_caret(body: &str) -> (&str, Option<usize>) {
    match body.strip_suffix(CARET) {
        Some(text) => {
            let shown = text.trim_end_matches(' ');
            (shown, Some(text.len() - shown.len()))
        }
        None => (body, None),
    }
}

/// Draws the bar of a text cursor on the screen rectangle `r`: on for the greater part of
/// each second.
pub(super) fn draw_caret(r: Rect4) {
    if get_time().fract() < 0.6 {
        draw_rectangle(r[0], r[1], r[2].max(2.0), r[3], WHITE);
    }
}

/// A modal prompt over the whole screen: a title, wrapped text and a row of buttons.
/// Returns the button clicked; Enter chooses the first, Esc the last. `kind` is the kind of
/// prompt (`default`, `interception`, a notice kind such as `report` …),
/// which picks the skin's message-box style for it (`dialog.styles`). A `body` that ends
/// with [`CARET`] shows a text cursor there.
pub fn modal_kind(ui: &Ui, input: &Input, kind: &str, title: &str, body: &str, buttons: &[&str]) -> Option<usize> {
    ui.focus.layer(kind);
    // A skin with a `dialog` style draws the original's message box instead (RQ-UI-06).
    let styled = ui
        .skin
        .dialog
        .as_ref()
        .and_then(|d| super::caption::dialog(ui, d, input.mouse, input.clicked, kind, title, body, buttons));
    if let Some(clicked) = styled {
        return clicked.or_else(|| keys(input, buttons));
    }
    // (`~` makes a button of the original's box as wide as the box.)
    let buttons: Vec<&str> = buttons.iter().map(|b| b.trim_start_matches('~')).collect();
    let buttons = buttons.as_slice();
    let (sw, sh) = (screen_width(), screen_height());
    draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
    let w = (sw * 0.5).clamp(360.0, 760.0);
    let size = (sh * 0.026).clamp(15.0, 24.0);
    let (body, caret) = split_caret(body);
    let lines = wrap(body, w - 48.0, &|s| ui.measure(s, size));
    let bh = (size * 1.8).max(30.0);
    let h = 70.0 + lines.len() as f32 * size * 1.3 + bh + 30.0;
    let (x, y) = ((sw - w) * 0.5, (sh - h) * 0.45);
    ui.panel(x, y, w, h);
    ui.text_in(title, x + 24.0, y + 38.0, size * 1.25, ui.colour("border"));
    for (i, l) in lines.iter().enumerate() {
        ui.text_in(l, x + 24.0, y + 70.0 + i as f32 * size * 1.3, size, ui.colour("text"));
    }
    if let (Some(spaces), Some(last)) = (caret, lines.last()) {
        let end = ui.measure(last, size) + spaces as f32 * size * 0.3;
        let base = y + 70.0 + (lines.len() - 1) as f32 * size * 1.3;
        draw_caret([x + 26.0 + end, base - size * 0.8, size * 0.1, size]);
    }
    let n = buttons.len().max(1) as f32;
    let bw = ((w - 48.0 - 12.0 * (n - 1.0)) / n).min(220.0);
    let row = [x + w - 24.0 - (bw * n + 12.0 * (n - 1.0)), y + h - bh - 20.0, bw * n + 12.0 * (n - 1.0), bh];
    let labels: Vec<(&str, bool)> = buttons.iter().map(|b| (*b, true)).collect();
    let clicked = button_row(ui, input, row, &labels, bw, 12.0);
    if clicked.is_some() {
        return clicked;
    }
    keys(input, buttons)
}

/// A prompt's keys: Enter chooses the first button, Esc the last.
pub(super) fn keys(input: &Input, buttons: &[&str]) -> Option<usize> {
    if input.enter && !buttons.is_empty() {
        return Some(0);
    }
    if input.escape && !buttons.is_empty() {
        return Some(buttons.len() - 1);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character 10 pixels wide.
    fn m(s: &str) -> f32 {
        s.chars().count() as f32 * 10.0
    }

    #[test]
    fn a_trackpad_makes_a_step_of_the_wheel_every_so_far() {
        let touch = |y: f32| Some(crate::platform::Touch { fingers: [0.0, y], pinch: 0.0 });
        let mut t = Trackpad::default();
        let mut go = |y: f32| {
            let mut i = Input { wheel: 7.0, ..Default::default() };
            t.apply(&mut i, touch(y));
            i.wheel
        };
        assert_eq!([go(10.0), go(10.0), go(10.0)], [0.0, 0.0, 1.0], "a step for 24 pixels");
        assert_eq!([go(-20.0), go(-5.0)], [0.0, -1.0], "turned round");
        // A mouse's wheel stays as it is.
        let mut i = Input { wheel: 7.0, ..Default::default() };
        t.apply(&mut i, None);
        assert_eq!((i.wheel, i.fingers), (7.0, None));
    }

    #[test]
    fn a_prompt_that_is_typed_into_ends_with_a_caret() {
        assert_eq!(split_caret("Sure?  "), ("Sure?  ", None));
        assert_eq!(split_caret(&format!("Name: Ace  {CARET}")), ("Name: Ace", Some(2)));
        assert_eq!(split_caret(&format!("{CARET}")), ("", Some(0)));
    }

    #[test]
    fn a_long_caption_runs_to_its_end_and_starts_again() {
        assert_eq!(marquee(100.0, 0.3), 0.0, "it waits first");
        assert!((marquee(100.0, 1.6) - 50.0).abs() < 1e-3);
        assert_eq!(marquee(100.0, 3.0), 100.0, "and at its end");
        assert_eq!(marquee(100.0, 3.3), 0.0, "again");
        assert_eq!(marquee(-5.0, 1.0), 0.0, "one that fits stays");
    }

    #[test]
    fn scripted_clicks_press_and_release_in_turn() {
        assert!(Clicks::default().step().is_none(), "nothing to play");
        let mut c = Clicks::new(vec![[1.0, 2.0], [3.0, 4.0]]);
        let played: Vec<_> = (0..60).map(|_| c.step().unwrap()).collect();
        let pressed: Vec<[f32; 2]> = played.iter().filter(|p| p.1).map(|p| p.0).collect();
        let released: Vec<[f32; 2]> = played.iter().filter(|p| p.3).map(|p| p.0).collect();
        assert_eq!(pressed, [[1.0, 2.0], [3.0, 4.0]]);
        assert_eq!(released, pressed);
        assert!(!played[59].1 && !played[59].2, "then the button stays up");
    }

    #[test]
    fn text_wraps_between_words_and_cuts_only_giant_words() {
        assert_eq!(wrap("one two three", 80.0, &m), vec!["one two", "three"]);
        assert_eq!(wrap("a\nb", 80.0, &m), vec!["a", "b"], "newlines kept");
        assert_eq!(wrap("abcdefghijkl", 50.0, &m), vec!["abcde", "fghij", "kl"], "a giant word is cut");
        assert_eq!(wrap("", 50.0, &m), vec![""]);
    }

    #[test]
    fn a_scrolled_list_stays_scrolled_until_the_selection_moves() {
        // Six rows, three in view, the first selected; `fit` runs every frame.
        let mut v = ListView::default();
        v.fit(6, 3);
        v.scroll(2, 6, 3);
        v.fit(6, 3);
        assert_eq!((v.first, v.selected), (2, 0), "not pulled back");
        v.step(1, 6, 3);
        assert_eq!((v.first, v.selected), (1, 1), "a key brings the selection back into view");
        v.scroll(9, 6, 3);
        v.selected = 0;
        v.fit(6, 3);
        assert_eq!(v.first, 0, "so does choosing another row");
        v.scroll(3, 6, 3);
        v.fit(4, 3);
        assert_eq!(v.first, 1, "never past the end");
    }

    #[test]
    fn lists_keep_the_selection_in_view() {
        let mut v = ListView::default();
        v.step(7, 20, 5);
        assert_eq!((v.selected, v.first), (7, 3), "scrolled just enough to show row 7");
        v.step(-6, 20, 5);
        assert_eq!((v.selected, v.first), (1, 1));
        v.scroll(100, 20, 5);
        assert_eq!(v.first, 15, "no further than the last screenful");
        v.selected = 50;
        v.fit(10, 5);
        assert_eq!((v.selected, v.first), (9, 5), "a shrinking list pulls the selection in");
        v.step(1, 0, 5);
        assert_eq!(v.selected, 9, "an empty list does nothing");
    }

    #[test]
    fn grids_and_hits() {
        let g = grid([0.0, 0.0, 300.0, 60.0], 6, 3, 10.0);
        assert_eq!(g.len(), 6);
        assert_eq!(g[0], [0.0, 0.0, 280.0 / 3.0, 25.0]);
        assert_eq!(g[4][1], 35.0, "second row");
        assert!(contains([10.0, 10.0, 5.0, 5.0], vec2(12.0, 14.0)));
        assert!(!contains([10.0, 10.0, 5.0, 5.0], vec2(15.0, 12.0)), "the far edge is outside");
    }
}
