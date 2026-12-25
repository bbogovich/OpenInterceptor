//! # The focus: the campaign's screens without a mouse (R-UI-014)
//!
//! Every control of the strategy screens is worked by one pointer, `ctx.input`. So the
//! keyboard and the gamepad do not need a second path through each control: while a screen
//! draws, its controls report where they are (their *spots*), and at the start of the next
//! frame [`Focus::step`] moves a mark between those spots and puts the pointer on the marked
//! one. Enter or A is then a press of the button there, and hover pictures and help appear
//! as they do under a mouse.
//!
//! ```text
//! frame n:   screens draw ──> ui.focus.spot(rect) …           (what can be worked)
//! frame n+1: keys, pad ──> Nav ──> Focus::step ──> ctx.input  (pointer on the mark)
//! ```
//!
//! Only the topmost layer counts: each screen and prompt starts with [`Focus::layer`], which
//! forgets the spots of what it covers. Moving the mouse hides the mark, and the next key
//! shows it again where it was.
//!
//! **Rust concept: interior mutability.** Drawing code holds the skin as `&Ui`, a shared
//! reference, which normally cannot change anything. `RefCell` moves the borrow check to run
//! time: `borrow_mut()` gives a mutable view for as long as the returned guard lives. Every
//! borrow here ends inside the method that takes it, so two can never overlap.

use super::widgets::{contains, Input, Rect4};
use crate::input::{Bindings, RawInput};
use macroquad::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;

/// A direction to move the focus in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// One control of the screen on top, in window pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub rect: Rect4,
    /// Where the pointer goes: the middle, or a list row's left end (its middle may be
    /// under a stepper).
    pub point: Vec2,
    /// The widget it belongs to: Tab goes from widget to widget, not from row to row.
    pub group: usize,
    /// The widget's place in the screen's own `focus` order, if the pack wrote one.
    pub order: Option<usize>,
    /// The focus starts here if it was not on this screen before (the selected row).
    pub prefer: bool,
    /// For a list's row: whether the list goes on above and below the visible part, when
    /// this is the first or last visible row.
    pub more: [bool; 2],
    /// A list's row: a press acts on it at once. (A stepper inside the row is a spot of its
    /// own, and a press there must not also buy what the row offers.)
    pub row: bool,
}

/// What the player asked of the focus this frame, from any device.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Nav {
    pub dir: Option<Dir>,
    /// Next (1) or previous (-1) widget.
    pub cycle: i32,
    /// The Enter key or button A: went down, is down.
    pub press: bool,
    pub hold: bool,
    /// Close or go back (Esc, B or Back), and leave the campaign from its first screen
    /// (Esc or Back only: B is pressed too easily).
    pub back: bool,
    pub leave: bool,
    /// Moves the map or turns a model, in pixels.
    pub pan: Vec2,
    /// A step closer (1) or away (-1) on the map.
    pub zoom: f32,
    /// Shows or hides the supply routes on the map.
    pub traffic: bool,
    /// Opens the encyclopaedia at the thing in the frame.
    pub look_up: bool,
    /// `--keys` is playing: a hand on the real mouse does not disturb it.
    pub played: bool,
}

/// Repeats a held direction: at once, after a wait, then steadily.
#[derive(Debug, Clone, Copy)]
struct Hold<T> {
    what: Option<T>,
    next: f64,
}

// (Written out: `derive(Default)` would ask for `T: Default` too, and a direction has none.)
impl<T> Default for Hold<T> {
    fn default() -> Self {
        Hold { what: None, next: 0.0 }
    }
}

impl<T: PartialEq + Copy> Hold<T> {
    const WAIT: f64 = 0.35;
    const EVERY: f64 = 0.09;

    fn step(&mut self, now: f64, held: Option<T>) -> Option<T> {
        if held != self.what {
            (self.what, self.next) = (held, now + Self::WAIT);
            return held;
        }
        if held.is_some() && now >= self.next {
            self.next = now + Self::EVERY;
            return held;
        }
        None
    }
}

/// Turns the devices' state into a [`Nav`], and plays the keys of `--keys`.
#[derive(Debug, Default)]
pub struct Keys {
    dir: Hold<Dir>,
    zoom: Hold<i8>,
    script: Vec<String>,
    frame: usize,
}

impl Keys {
    /// Frames before the first played key, and for each: long enough for a screen to open.
    const LEAD: usize = 10;
    const EACH: usize = 12;

    /// Key presses to replay, one name per press (`--keys`); empty = the real keyboard.
    pub fn new(script: Vec<String>) -> Keys {
        Keys { script, ..Default::default() }
    }

    /// This frame's request at time `now` (seconds), by the player's keys and buttons for
    /// these screens (`bindings`; the sticks are fixed).
    pub fn read(&mut self, raw: &RawInput, bindings: &Bindings, now: f64) -> Nav {
        // Played keys come alone, so that a run gives the same picture every time.
        let none = RawInput::default();
        let raw = if self.script.is_empty() { raw } else { &none };
        let ask = bindings.screens(raw);
        let pad = raw.pad.unwrap_or_default();
        // Half of the stick's way counts as pushed; the longer axis wins.
        let (lx, ly) = (pad.lx as f32 / 32768.0, pad.ly as f32 / 32768.0);
        let (sx, sy) = if lx.abs() > ly.abs() { (lx, 0.0) } else { (0.0, ly) };
        let stick = [sy > 0.5, sy < -0.5, sx < -0.5, sx > 0.5];
        let dir = (0..4).find(|&k| ask.dirs[k] || stick[k]).map(|k| [Dir::Up, Dir::Down, Dir::Left, Dir::Right][k]);
        let zoom = ask.closer as i8 - ask.farther as i8;
        let axis = |v: i16| Some(v as f32 / 32768.0).filter(|v| v.abs() > 0.25).unwrap_or(0.0);
        let [up, down, left, right] = ask.pan.map(|on| on as i8 as f32 * 8.0);
        let pan = vec2(axis(pad.rx), -axis(pad.ry)) * 12.0 + vec2(right - left, down - up);
        let mut nav = Nav {
            dir: self.dir.step(now, dir),
            cycle: ask.next as i32 - ask.prev as i32,
            press: ask.press,
            hold: ask.hold,
            back: ask.back || ask.leave,
            leave: ask.leave,
            pan,
            zoom: self.zoom.step(now, (zoom != 0).then_some(zoom)).unwrap_or(0) as f32,
            traffic: ask.traffic,
            look_up: ask.look_up,
            played: !self.script.is_empty(),
        };
        self.play(&mut nav);
        nav
    }

    /// Adds the next frame of `--keys`.
    fn play(&mut self, nav: &mut Nav) {
        let Some(t) = self.frame.checked_sub(Self::LEAD) else {
            self.frame += 1;
            return;
        };
        let Some(key) = self.script.get(t / Self::EACH) else { return };
        self.frame += 1;
        let k = t % Self::EACH;
        if key == "enter" {
            // Pressed as a finger does: down for a few frames.
            (nav.press, nav.hold) = (k == 2, (2..5).contains(&k));
        } else if k == 2 {
            match key.as_str() {
                "up" => nav.dir = Some(Dir::Up),
                "down" => nav.dir = Some(Dir::Down),
                "left" => nav.dir = Some(Dir::Left),
                "right" => nav.dir = Some(Dir::Right),
                "tab" => nav.cycle = 1,
                "backtab" => nav.cycle = -1,
                "pageup" => nav.zoom = 1.0,
                "pagedown" => nav.zoom = -1.0,
                "traffic" => nav.traffic = true,
                "lookup" => nav.look_up = true,
                "escape" => (nav.back, nav.leave) = (true, true),
                _ => {}
            }
        }
    }

    /// The names `--keys` knows.
    pub const NAMES: [&'static str; 12] =
        ["up", "down", "left", "right", "tab", "backtab", "enter", "escape", "pageup", "pagedown", "traffic", "lookup"];
}

/// The focus and the spots it moves between; part of `Ui`, which every control can reach.
#[derive(Debug, Default)]
pub struct Focus(RefCell<State>);

#[derive(Debug, Default)]
struct State {
    /// The spots reported so far in this frame, by the layer on top.
    spots: Vec<Spot>,
    layer: u64,
    group: usize,
    order: Option<usize>,
    /// The layer the focus is on, the marked rectangle, and whether the mark is shown.
    on: u64,
    at: Option<Rect4>,
    showing: bool,
    /// The mark came to its place in this frame.
    entered: bool,
    /// The button on the mark is still down from before.
    held: bool,
    /// Where the focus was on other layers: going back finds it again.
    left: HashMap<u64, Rect4>,
}

impl Focus {
    /// Starts a screen or prompt over whatever was drawn so far; `name` tells layers apart.
    pub fn layer(&self, name: &str) {
        // FNV-1a: a short, well-known hash, so that no string is allocated each frame.
        let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325, |h: u64, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        let s = &mut *self.0.borrow_mut();
        s.spots.clear();
        (s.layer, s.group, s.order) = (hash, 0, None);
    }

    /// Starts the next widget; `order` is its place in the screen's `focus` list, if any.
    pub fn group(&self, order: Option<usize>) {
        let s = &mut *self.0.borrow_mut();
        s.group += 1;
        s.order = order;
    }

    /// Reports a control that a click at its middle works.
    pub fn spot(&self, rect: Rect4) {
        self.spot_at(rect, false);
    }

    /// [`Focus::spot`]; with `prefer`, the focus starts there.
    pub fn spot_at(&self, rect: Rect4, prefer: bool) {
        let point = vec2(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
        self.add(Spot { rect, point, group: 0, order: None, prefer, more: [false; 2], row: false });
    }

    /// Reports a list's row. Returns whether the focus has just come to it: the list then
    /// selects it.
    pub fn row(&self, rect: Rect4, selected: bool, more: [bool; 2]) -> bool {
        let point = vec2(rect[0] + rect[2].min(6.0) * 0.5, rect[1] + rect[3] * 0.5);
        self.add(Spot { rect, point, group: 0, order: None, prefer: selected, more, row: true });
        let s = self.0.borrow();
        s.entered && s.on == s.layer && s.at.is_some_and(|a| near(a, rect) < 1.0)
    }

    /// Adds a spot to the current widget.
    fn add(&self, spot: Spot) {
        let s = &mut *self.0.borrow_mut();
        // (A button drawn by a shared helper reports itself again.)
        if spot.rect[2] > 0.0 && spot.rect[3] > 0.0 && !s.spots.iter().any(|o| o.rect == spot.rect) {
            s.spots.push(Spot { group: s.group, order: s.order, ..spot });
        }
    }

    /// Whether the mark is shown: the keyboard or the pad is in use.
    pub fn showing(&self) -> bool {
        self.0.borrow().showing
    }

    /// Moves the focus over the spots of the last frame and, while the mark is shown, puts
    /// the pointer on it.
    pub fn step(&self, nav: &Nav, input: &mut Input) {
        let s = &mut *self.0.borrow_mut();
        let spots = std::mem::take(&mut s.spots);
        s.entered = false;
        (input.escape, input.leave) = (input.escape || nav.back, input.leave || nav.leave);
        (input.pan, input.traffic) = (nav.pan, nav.traffic);
        // A zoom step is a step of the wheel, under the mouse or under the mark.
        if nav.zoom != 0.0 {
            input.wheel = nav.zoom;
        }
        if s.on != s.layer {
            if let Some(at) = s.at.take() {
                s.left.insert(s.on, at);
            }
            s.on = s.layer;
            s.at = s.left.get(&s.on).copied();
            // The press that opened this layer is not a press on it.
            s.held = false;
        }
        if (input.moved || input.clicked) && !nav.played {
            // The mouse takes over; a click moves the focus, a mere movement does not.
            s.showing = false;
            if let Some(o) = spots.iter().rev().find(|o| input.clicked && contains(o.rect, input.mouse)) {
                s.at = Some(o.rect);
            }
            return;
        }
        if spots.is_empty() {
            return;
        }
        let asked = nav.dir.is_some() || nav.cycle != 0;
        if !s.showing && !asked {
            return;
        }
        let start = spots.iter().position(|o| o.prefer).unwrap_or(0);
        let (mut now, stayed) = s.at.and_then(|at| closest(&spots, at)).unwrap_or((start, false));
        s.entered = !stayed;
        let mut wheel = 0.0;
        // The first key only shows where the focus is.
        if s.showing {
            if nav.cycle != 0 {
                now = cycle(&spots, now, nav.cycle);
                s.entered = true;
            }
            match nav.dir {
                // At the edge of a longer list the list moves, not the focus.
                Some(Dir::Up) if spots[now].more[0] => (wheel, s.entered) = (0.5, true),
                Some(Dir::Down) if spots[now].more[1] => (wheel, s.entered) = (-0.5, true),
                Some(d) => {
                    if let Some(to) = ordered(&spots, now, d).or_else(|| nearest(&spots, now, d)) {
                        (now, s.entered) = (to, true);
                    }
                }
                None => {}
            }
        }
        s.showing = true;
        s.at = Some(spots[now].rect);
        let was = s.held;
        s.held = nav.press || was && nav.hold;
        input.mouse = spots[now].point;
        (input.down, input.released) = (s.held, was && !s.held);
        (input.clicked, input.acts) = (nav.press, nav.press && spots[now].row);
        (input.enter, input.moved) = (false, s.entered);
        if wheel != 0.0 {
            input.wheel = wheel;
        }
    }

    /// Draws the mark over the finished screen: the skin's `focus` image as a frame (its
    /// corners `slice` pixels), else an outline in `colour`.
    pub fn draw(&self, colour: Color, image: Option<(&Texture2D, f32)>) {
        let s = self.0.borrow();
        let (true, Some([x, y, w, h])) = (s.showing && s.on == s.layer, s.at) else { return };
        let glow = 0.7 + 0.3 * (get_time() * 5.0).sin() as f32;
        if let Some((t, slice)) = image {
            let around = [x - 4.0, y - 4.0, w + 8.0, h + 8.0];
            super::ui::draw_nine_slice(t, slice, around, Color::new(1.0, 1.0, 1.0, glow));
            return;
        }
        // A dark line under a bright, breathing one shows on any art.
        draw_rectangle_lines(x - 3.0, y - 3.0, w + 6.0, h + 6.0, 8.0, Color::new(0.0, 0.0, 0.0, 0.7));
        draw_rectangle_lines(x - 2.0, y - 2.0, w + 4.0, h + 4.0, 4.0, Color { a: glow, ..colour });
    }
}

/// How far apart two rectangles' corners are.
fn near(a: Rect4, b: Rect4) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

/// The spot closest to `at`, and whether it is still the same one (a map may have moved a
/// little under it; a button that is gone leaves the focus to its neighbour).
fn closest(spots: &[Spot], at: Rect4) -> Option<(usize, bool)> {
    let best = (0..spots.len()).min_by(|&a, &b| near(spots[a].rect, at).total_cmp(&near(spots[b].rect, at)))?;
    Some((best, near(spots[best].rect, at) <= at[2].min(at[3])))
}

/// The next (`by` 1) or previous (-1) widget: its preferred spot, or its first.
fn cycle(spots: &[Spot], from: usize, by: i32) -> usize {
    // Spots are reported widget by widget, so equal groups stand together.
    let mut groups: Vec<usize> = spots.iter().map(|s| s.group).collect();
    groups.dedup();
    // A pack's `focus` list goes first, in its order; the sort keeps the rest as drawn.
    groups.sort_by_key(|g| spots.iter().find(|s| s.group == *g).and_then(|s| s.order).unwrap_or(usize::MAX));
    let i = groups.iter().position(|g| *g == spots[from].group).unwrap_or(0) as i32;
    let to = groups[(i + by).rem_euclid(groups.len() as i32) as usize];
    let of = |p: &dyn Fn(&Spot) -> bool| spots.iter().position(|s| s.group == to && p(s));
    of(&|s| s.prefer).or_else(|| of(&|_| true)).unwrap_or(from)
}

/// The next spot in a direction along the screen's own `focus` order: down and right go on in
/// it, up and left go back. `None` leaves the choice to [`nearest`]: outside the order, at its
/// ends, and inside a widget with several spots (a list's rows).
fn ordered(spots: &[Spot], from: usize, dir: Dir) -> Option<usize> {
    let here = spots[from].order?;
    let forward = matches!(dir, Dir::Down | Dir::Right);
    // (The rows of one list have its order between them.)
    let inside = nearest(spots, from, dir).is_some_and(|to| spots[to].group == spots[from].group);
    if inside {
        return None;
    }
    let others = spots.iter().filter_map(|s| s.order);
    let to = if forward { others.filter(|o| *o > here).min() } else { others.filter(|o| *o < here).max() }?;
    let of = |p: &dyn Fn(&Spot) -> bool| spots.iter().position(|s| s.order == Some(to) && p(s));
    of(&|s| s.prefer).or_else(|| of(&|_| true))
}

/// The nearest spot in a direction. Being off to the side counts three times, so that a
/// row or column is followed before a closer neighbour of the next one is taken.
pub fn nearest(spots: &[Spot], from: usize, dir: Dir) -> Option<usize> {
    // Every direction is turned into "to the right": (start, end) along and across it.
    let turned = |r: Rect4| {
        let (x, y) = ((r[0], r[0] + r[2]), (r[1], r[1] + r[3]));
        match dir {
            Dir::Right => (x, y),
            Dir::Left => ((-x.1, -x.0), y),
            Dir::Down => (y, x),
            Dir::Up => ((-y.1, -y.0), x),
        }
    };
    let mid = |s: (f32, f32)| (s.0 + s.1) * 0.5;
    let (al, ac) = turned(spots[from].rect);
    let score = |r: Rect4| {
        let (bl, bc) = turned(r);
        let ahead = mid(bl) - mid(al);
        if ahead <= 1.0 {
            return None;
        }
        let gap = (bl.0 - al.1).max(0.0);
        let side = (bc.0 - ac.1).max(ac.0 - bc.1).max(0.0);
        // Something beside the spot is only "down" of it when it starts below it: a tall
        // picture next to a list is not.
        if side > 0.0 && bl.0 < al.1 - 1.0 {
            return None;
        }
        // The middles only decide between spots that are otherwise alike.
        Some(gap + side * 3.0 + (ahead + (mid(bc) - mid(ac)).abs()) * 0.1)
    };
    (0..spots.len())
        .filter(|i| *i != from)
        .filter_map(|i| score(spots[i].rect).map(|s| (i, s)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::gamepad::Button;

    /// Two rows of three buttons, 10 apart, each its own widget.
    fn board(f: &Focus) {
        f.layer("board");
        for k in 0..6 {
            f.group(None);
            f.spot([(k % 3) as f32 * 50.0, (k / 3) as f32 * 30.0, 40.0, 20.0]);
        }
    }

    fn go(f: &Focus, nav: Nav) -> Input {
        let mut input = Input::default();
        f.step(&nav, &mut input);
        input
    }

    fn dir(d: Dir) -> Nav {
        Nav { dir: Some(d), ..Default::default() }
    }

    #[test]
    fn arrows_follow_rows_and_columns_and_the_first_key_only_shows() {
        let f = Focus::default();
        let mut seen = Vec::new();
        for d in [Dir::Right, Dir::Right, Dir::Down, Dir::Left, Dir::Up, Dir::Up] {
            board(&f);
            let m = go(&f, dir(d)).mouse;
            seen.push((m.x, m.y));
        }
        assert_eq!(seen, [(20.0, 10.0), (70.0, 10.0), (70.0, 40.0), (20.0, 40.0), (20.0, 10.0), (20.0, 10.0)]);
    }

    #[test]
    fn enter_presses_holds_and_releases_once() {
        let f = Focus::default();
        board(&f);
        go(&f, dir(Dir::Down));
        board(&f);
        let down = go(&f, Nav { press: true, hold: true, ..Default::default() });
        assert!(down.clicked && down.down && !down.released);
        board(&f);
        let held = go(&f, Nav { hold: true, ..Default::default() });
        assert!(!held.clicked && held.down);
        board(&f);
        assert!(go(&f, Nav::default()).released);
        board(&f);
        assert!(!go(&f, Nav::default()).released);
    }

    #[test]
    fn a_prompt_has_its_own_focus_and_gives_the_old_one_back() {
        let f = Focus::default();
        board(&f);
        go(&f, dir(Dir::Down));
        board(&f);
        go(&f, dir(Dir::Right));
        // The prompt covers the board: only its button can be reached.
        board(&f);
        f.layer("prompt");
        f.spot([200.0, 200.0, 40.0, 20.0]);
        assert_eq!(go(&f, Nav::default()).mouse, vec2(220.0, 210.0));
        board(&f);
        assert_eq!(go(&f, Nav::default()).mouse, vec2(70.0, 10.0));
    }

    #[test]
    fn a_press_held_from_a_covered_screen_does_not_work_the_prompt() {
        let f = Focus::default();
        board(&f);
        go(&f, dir(Dir::Down));
        board(&f);
        go(&f, Nav { press: true, hold: true, ..Default::default() });
        f.layer("prompt");
        f.spot([200.0, 200.0, 40.0, 20.0]);
        let i = go(&f, Nav { hold: true, ..Default::default() });
        assert!(!i.down && !i.clicked && !i.released);
    }

    #[test]
    fn the_mouse_hides_the_mark_and_a_click_moves_it() {
        let f = Focus::default();
        board(&f);
        go(&f, dir(Dir::Down));
        board(&f);
        let mut mouse = Input { mouse: vec2(110.0, 40.0), moved: true, clicked: true, ..Default::default() };
        f.step(&Nav::default(), &mut mouse);
        assert!(!f.showing() && mouse.clicked);
        board(&f);
        assert_eq!(go(&f, dir(Dir::Left)).mouse, vec2(120.0, 40.0));
    }

    #[test]
    fn a_long_list_scrolls_at_its_edge_and_tab_leaves_it() {
        let f = Focus::default();
        let list = |f: &Focus| {
            f.layer("list");
            f.group(None);
            let a = f.row([0.0, 0.0, 100.0, 10.0], false, [false; 2]);
            let b = f.row([0.0, 10.0, 100.0, 10.0], true, [false, true]);
            f.group(None);
            f.spot([0.0, 50.0, 100.0, 10.0]);
            (a, b)
        };
        list(&f);
        assert_eq!(go(&f, dir(Dir::Down)).mouse, vec2(3.0, 15.0), "starts on the selected row");
        assert_eq!(list(&f), (false, true));
        assert_eq!(go(&f, dir(Dir::Down)).wheel, -0.5);
        assert_eq!(list(&f), (false, true));
        assert_eq!(go(&f, Nav { cycle: 1, ..Default::default() }).mouse.y, 55.0);
    }

    #[test]
    fn a_press_acts_on_a_row_but_not_through_the_stepper_on_it() {
        let f = Focus::default();
        let order = |f: &Focus| {
            f.layer("order");
            f.row([0.0, 0.0, 100.0, 10.0], true, [false; 2]);
            f.spot([80.0, 0.0, 10.0, 10.0]);
        };
        let press = Nav { press: true, hold: true, ..Default::default() };
        order(&f);
        go(&f, dir(Dir::Down));
        order(&f);
        assert!(go(&f, press).acts);
        order(&f);
        go(&f, dir(Dir::Right));
        order(&f);
        let i = go(&f, press);
        assert!(i.clicked && !i.acts && i.mouse.x == 85.0);
    }

    #[test]
    fn down_from_a_list_passes_a_tall_picture_beside_it() {
        let at =
            |rect| Spot { rect, point: Vec2::ZERO, group: 0, order: None, prefer: false, more: [false; 2], row: false };
        let (row, picture, below) =
            (at([200.0, 40.0, 100.0, 10.0]), at([0.0, 0.0, 180.0, 120.0]), at([310.0, 200.0, 10.0, 10.0]));
        let all = [row, picture, below];
        assert_eq!(nearest(&all, 0, Dir::Down), Some(2));
        assert_eq!(nearest(&all, 0, Dir::Left), Some(1));
    }

    #[test]
    fn a_packs_own_order_leads_from_widget_to_widget() {
        let f = Focus::default();
        // Three buttons in a row; the pack goes last, first and leaves the middle one out.
        let row = |f: &Focus| {
            f.layer("row");
            for (k, order) in [Some(1), None, Some(0)].into_iter().enumerate() {
                f.group(order);
                f.spot([k as f32 * 50.0, 0.0, 40.0, 20.0]);
            }
        };
        let mut seen = Vec::new();
        let tab = Nav { cycle: 1, ..Default::default() };
        // (The first key only shows the focus, on the first button.)
        for nav in [dir(Dir::Left), dir(Dir::Left), dir(Dir::Right), tab, tab] {
            row(&f);
            seen.push(go(&f, nav).mouse.x);
        }
        assert_eq!(seen, [20.0, 120.0, 20.0, 70.0, 120.0]);
    }

    #[test]
    fn a_zoom_step_is_the_wheel_with_or_without_the_mark() {
        let f = Focus::default();
        board(&f);
        let zoom = Nav { zoom: 1.0, ..Default::default() };
        assert_eq!(go(&f, zoom).wheel, 1.0);
        board(&f);
        go(&f, dir(Dir::Down));
        board(&f);
        assert_eq!(go(&f, zoom).wheel, 1.0);
    }

    #[test]
    fn a_held_key_repeats_after_a_wait() {
        let mut h = Hold::default();
        let fired: Vec<bool> = [0.0, 0.1, 0.36, 0.40, 0.46].map(|t| h.step(t, Some(Dir::Up)).is_some()).to_vec();
        assert_eq!(fired, [true, false, true, false, true]);
        assert_eq!(h.step(0.5, None), None);
        assert_eq!(h.step(0.5, Some(Dir::Up)), Some(Dir::Up));
    }

    #[test]
    fn keys_and_pad_say_the_same() {
        let mut raw = RawInput::default();
        raw.held.insert("down".into());
        raw.pressed.insert("enter".into());
        let n = Keys::default().read(&raw, &Bindings::default(), 0.0);
        assert_eq!((n.dir, n.press), (Some(Dir::Down), true));
        let mut pad = crate::input::gamepad::PadState::default();
        pad.set(Button::A, true);
        pad.set(Button::B, true);
        pad.ly = -30000;
        let raw = RawInput { pad: Some(pad), ..Default::default() };
        let n = Keys::default().read(&raw, &Bindings::default(), 0.0);
        assert_eq!((n.dir, n.press, n.back, n.leave), (Some(Dir::Down), true, true, false));
    }
}
