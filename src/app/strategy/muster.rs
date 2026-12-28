//! # The briefing's display: every ship in its place, written up letter by letter
//!
//! The original shows a mission as a chart on a green grid: our ships at the left, theirs at
//! the right, what is at stake in the middle, each with a word above or below it. The chart
//! is not simply there: the mission's name is typed, the ships light up one after another,
//! then their words are typed, and a line runs from the chosen ship to a box about its pilot.
//!
//! The module has three parts. [`place`] finds the places (and never lets two captions
//! overlap), [`Script`] says what is visible at a moment, and `draw_muster` draws it. The first
//! two are plain functions of numbers, so they are tested without a window. How it is laid
//! out and how fast it goes is the pack's `muster:` ([`crate::content::screens::battle::Muster`]).

use super::battle::Side;
use super::*;
use crate::content::screens::battle::{Muster, Rows};
use crate::content::screens::WidgetDef;
use crate::hud::Layout;

/// A ship's place on the display.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// Its middle, and the size its picture is drawn at.
    pub at: [f32; 2],
    pub size: [f32; 2],
    /// The middle of its caption, and whether that is below it; `None`: there is no room.
    pub caption: Option<([f32; 2], bool)>,
}

/// What [`place`] needs to know of a ship: its side, its picture's size and its caption's width.
pub type Shape = (Side, [f32; 2], f32);

/// The middles of ships of these `sizes` in the rows `r`, everything `k` times as large.
fn fill(r: &Rows, sizes: &[[f32; 2]], k: f32) -> Vec<[f32; 2]> {
    let (mut x, mut row) = (r.from[0], 0);
    let mut out = Vec::with_capacity(sizes.len());
    for (n, size) in sizes.iter().enumerate() {
        if x > r.limit && n > 0 {
            row += 1;
            x = r.back + if row % 2 == 1 { r.shift } else { 0.0 };
        }
        out.push([x, r.from[1] + row as f32 * r.step * k]);
        x += (size[0] + r.gap) * k;
    }
    out
}

/// Whether two rectangles (left, top, right, bottom) touch.
fn meet(a: &[f32; 4], b: &[f32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// The rectangle of size `size` round `at`.
fn round(at: [f32; 2], size: [f32; 2]) -> [f32; 4] {
    [at[0] - size[0] * 0.5, at[1] - size[1] * 0.5, at[0] + size[0] * 0.5, at[1] + size[1] * 0.5]
}

/// Places the `ships` inside `area` (x, y, w, h). `line` is the captions' height and `title` the
/// width of the mission's name.
///
/// Each side fills its rows; a side with more rows than there is room for is drawn smaller.
/// Captions stand above and below in turn, beginning above in each row, so that neighbours'
/// have room; one that would touch a picture or another caption goes to the other side of its
/// ship, and when that is taken too it is left out.
pub fn place(m: &Muster, area: [f32; 4], ships: &[Shape], line: f32, title: f32) -> Vec<Spot> {
    const RISE: f32 = 8.0;
    let nil = Spot { at: [0.0; 2], size: [0.0; 2], caption: None };
    let mut out = vec![nil; ships.len()];
    let mut below_first = vec![false; ships.len()];
    let floor = area[1] + area[3];
    for side in [Side::Ours, Side::Ward, Side::Theirs] {
        let mine: Vec<usize> = (0..ships.len()).filter(|&i| ships[i].0 == side).collect();
        let sizes: Vec<[f32; 2]> = mine.iter().map(|&i| ships[i].1).collect();
        let rows = match side {
            Side::Ours => m.ours,
            Side::Theirs => m.theirs,
            Side::Ward if mine.len() == 1 => Rows { from: m.ward, ..m.wards },
            Side::Ward => m.wards,
        };
        // The box is under the right half: only our side may go beside it.
        let foot = match (&m.pilot, side) {
            (Some(b), Side::Theirs | Side::Ward) => b.rect[1].min(floor),
            _ => floor,
        } - 2.0;
        let deep = |k: f32| fill(&rows, &sizes, k).iter().zip(&sizes).all(|(at, s)| at[1] + s[1] * k * 0.5 <= foot);
        // In tenths: 1.0, 0.9 … 0.3.
        let k = (3..=10).rev().map(|t| t as f32 / 10.0).find(|k| deep(*k)).unwrap_or(0.3);
        let mut height = f32::NAN;
        let mut in_row = 0;
        for ((&i, at), s) in mine.iter().zip(fill(&rows, &sizes, k)).zip(&sizes) {
            in_row = if at[1] == height { in_row + 1 } else { 0 };
            height = at[1];
            out[i] = Spot { at, size: [s[0] * k, s[1] * k], caption: None };
            below_first[i] = side == Side::Ward || in_row % 2 == 1;
        }
    }
    let mut taken: Vec<[f32; 4]> = out.iter().map(|s| round(s.at, s.size)).collect();
    taken.extend(m.title.map(|at| round(at, [title, line])));
    // (With the line over it: "you fly this craft".)
    taken.extend(m.pilot.as_ref().map(|b| {
        let over = if b.yours.is_some() || b.take.is_some() { line + 7.0 } else { 0.0 };
        [b.rect[0], b.rect[1] - over, b.rect[0] + b.rect[2], b.rect[1] + b.rect[3]]
    }));
    for i in 0..out.len() {
        let Spot { at, size, .. } = out[i];
        let width = ships[i].2;
        let (left, right) = (area[0] + width * 0.5 + 2.0, area[0] + area[2] - width * 0.5 - 2.0);
        if width <= 0.0 || left > right {
            continue;
        }
        let places = [below_first[i], !below_first[i]].map(|below| {
            let far = size[1] * 0.5 + RISE;
            ([at[0].clamp(left, right), if below { at[1] + far } else { at[1] - far }], below)
        });
        out[i].caption = places.into_iter().find(|(c, _)| {
            // (Two pixels between two words of a row.)
            let r = round(*c, [width + 4.0, line]);
            let inside = r[1] >= area[1] && r[3] <= floor;
            let free = inside && !taken.iter().any(|t| meet(&r, t));
            if free {
                taken.push(r);
            }
            free
        });
    }
    out
}

/// How much of a text is written, and its letter in the fresh colour.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Written {
    pub letters: usize,
    pub fresh: Option<usize>,
}

/// The steps the line down, the line across, the box's first half and its second half take.
const DRAWN: [f32; 4] = [4.0, 8.0, 8.0, 8.0];

/// The display's course in time, seconds since it opened: its texts' lengths in letters and
/// the pack's speeds.
#[derive(Debug, Clone, Default)]
pub struct Script {
    pub delay: f32,
    pub letter: f32,
    pub pause: f32,
    pub ship: f32,
    pub draw: f32,
    pub rest: f32,
    pub title: usize,
    /// One entry per ship; 0 for a ship without a caption.
    pub captions: Vec<usize>,
    /// The box's longest line; `None`: nobody is chosen.
    pub lines: Option<usize>,
    /// When the ship was chosen by hand: its line and box start then.
    pub chosen_at: f32,
}

impl Script {
    /// The script of a display laid out by `m`.
    pub fn new(m: &Muster, title: usize, captions: Vec<usize>, lines: Option<usize>) -> Script {
        let (delay, pause, ship, draw, rest) = (m.delay, m.pause, m.ship, m.draw, m.rest);
        // (Never 0: it is divided by.)
        let letter = m.letter.max(0.001);
        Script { delay, letter, pause, ship, draw: draw.max(0.001), rest, title, captions, lines, chosen_at: 0.0 }
    }

    /// How long the captions before number `n` take.
    fn before(&self, n: usize) -> f32 {
        let one = |len: &usize| if *len == 0 { 0.0 } else { *len as f32 * self.letter + self.pause };
        self.captions[..n].iter().map(one).sum()
    }

    /// When the ships begin to light up, the captions, the line, the box's texts, and the rest.
    fn starts(&self) -> [f32; 5] {
        let ships = self.delay + self.title as f32 * self.letter;
        let captions = ships + self.captions.len() as f32 * self.ship;
        // (Chosen by hand: at once, whatever is still being written.)
        let line = match self.chosen_at > 0.0 {
            true => self.chosen_at,
            false => captions + self.before(self.captions.len()),
        };
        let (text, rest) = match self.lines {
            Some(n) => {
                let text = line + DRAWN.iter().sum::<f32>() * self.draw;
                (text, text + n as f32 * self.letter)
            }
            None => (line, line),
        };
        [ships, captions, line, text, rest]
    }

    /// A text of `len` letters begun at `start`, which is written over again `after` seconds
    /// into every repeat.
    fn written(&self, now: f32, start: f32, len: usize, after: f32) -> Written {
        if now < start {
            return Written::default();
        }
        let k = ((now - start) / self.letter) as usize;
        if k < len {
            return Written { letters: k + 1, fresh: Some(k) };
        }
        let rest = self.starts()[4];
        let again =
            self.rest + (self.title + self.lines.unwrap_or(0)) as f32 * self.letter + self.before(self.captions.len());
        let into = (now - rest).max(0.0) % again - self.rest - after;
        let k = (into / self.letter) as usize;
        Written { letters: len, fresh: (now > rest && into >= 0.0 && k < len).then_some(k) }
    }

    /// The mission's name.
    pub fn title(&self, now: f32) -> Written {
        self.written(now, self.delay, self.title, 0.0)
    }

    /// How many ships are lit.
    pub fn ships(&self, now: f32) -> usize {
        let since = now - self.starts()[0];
        match since >= 0.0 {
            true => ((since / self.ship.max(0.001)) as usize + 1).min(self.captions.len()),
            false => 0,
        }
    }

    /// Ship `n`'s caption.
    pub fn caption(&self, now: f32, n: usize) -> Written {
        let after = self.title as f32 * self.letter + self.before(n);
        self.written(now, self.starts()[1] + self.before(n), self.captions[n], after)
    }

    /// How far the line down, the line across and the box's halves are drawn, 0 to 1.
    pub fn drawn(&self, now: f32) -> [f32; 4] {
        let mut steps = ((now - self.starts()[2]) / self.draw).floor().max(0.0);
        DRAWN.map(|n| {
            let part = (steps / n).min(1.0);
            steps = (steps - n).max(0.0);
            if self.lines.is_some() {
                part
            } else {
                0.0
            }
        })
    }

    /// A line of `len` letters in the box (all are written at once).
    pub fn line(&self, now: f32, len: usize) -> Written {
        let after = self.title as f32 * self.letter + self.before(self.captions.len());
        self.written(now, self.starts()[3], len, after)
    }
}

/// The equipment cards of the box: weapons on the first ones, the rest after them, at most
/// `rows` lines on each. `lists`: names and counts.
fn equipment_cards(lists: &[Vec<(String, u32)>], rows: usize) -> Vec<Vec<String>> {
    let line = |(name, n): &(String, u32)| match n {
        1 => name.to_uppercase(),
        _ => format!("{n} x {name}").to_uppercase(),
    };
    lists.iter().flat_map(|l| l.chunks(rows.max(1))).map(|c| c.iter().map(line).collect()).collect()
}

/// The width of the strip at the box's right side that holds its arrows.
const ARROWS: f32 = 16.0;

/// The arrows of the box `r`, design units: forward above, back below.
fn arrows(r: [f32; 4]) -> [[f32; 4]; 2] {
    let (x, h) = (r[0] + r[2] - ARROWS, r[3] * 0.5);
    [[x, r[1], ARROWS, h], [x, r[1] + h, ARROWS, h]]
}

/// `text` with its number places (`%d`, or `% d` as the original writes one) filled in turn.
pub fn numbers_in(text: &str, numbers: &[u32]) -> String {
    let mut out = String::new();
    let mut numbers = numbers.iter();
    let mut rest = text;
    while let Some(at) = rest.find('%') {
        let after = rest[at + 1..].trim_start_matches(' ');
        out.push_str(&rest[..at]);
        match after.strip_prefix('d') {
            Some(tail) => {
                out.push_str(&numbers.next().map(u32::to_string).unwrap_or_default());
                rest = tail;
            }
            None => {
                out.push('%');
                rest = &rest[at + 1..];
            }
        }
    }
    out + rest
}

impl StrategyScreen {
    /// The lines of the box about craft `k`'s pilot; none when nobody flies it.
    fn pilot_lines(&self, ctx: &AppContext, def: &StrategyDef, m: &Muster, k: usize) -> Vec<String> {
        let c = &self.campaign;
        let (Some(b), Some(p)) = (&m.pilot, c.pilots.iter().find(|p| p.craft == Some(k))) else { return Vec::new() };
        let rank = def.pilots.as_ref().and_then(|r| r.ranks.get(Campaign::rank(def, p))).map_or("", |(t, _)| t);
        let ship = c.craft.get(k).map_or("", |x| x.name.as_str());
        let class = c.craft.get(k).map_or("", |x| def.hulls[x.hull].name.as_str());
        // A craft's name ends with its number ("Comet-3"), unless somebody renamed it.
        let number = &ship[ship.trim_end_matches(|c: char| c.is_ascii_digit()).len()..];
        let words = [
            ("{rank}", rank),
            ("{pilot}", p.name.as_str()),
            ("{ship}", ship),
            ("{class}", class),
            ("{number}", number),
        ];
        b.lines
            .iter()
            .map(|l| {
                let l = ctx.content.text.resolve(l).unwrap_or_else(|k| k);
                let l = numbers_in(&l, &[p.missions, p.kills]);
                words.iter().fold(l, |t, (key, w)| t.replace(key, w)).to_uppercase()
            })
            .collect()
    }

    /// The width of a line in the widget's font, design units.
    fn line_width(ui: &Ui, wd: &WidgetDef, s: &str, layout: &Layout) -> f32 {
        match wd.font.as_deref().and_then(|f| ui.sheet(f)) {
            Some(sheet) => text::width(&sheet.face(), s, false) as f32,
            None => ui.measure(s, wd.size * layout.scale) / layout.scale,
        }
    }

    /// One line from the design point `at` on, in the widget's font.
    pub(super) fn line_at(&mut self, ui: &Ui, wd: &WidgetDef, s: &str, at: [f32; 2], colour: Color, layout: &Layout) {
        if let Some(sheet) = wd.font.as_deref().and_then(|f| ui.sheet(f)) {
            self.glyphs.clear();
            let (x, y) = (at[0].round() as i32, at[1].round() as i32);
            text::draw_text(&sheet.face(), s, x, y, text::Align::Left, false, &mut self.glyphs);
            ui.draw_glyphs(sheet, &self.glyphs, layout, colour);
        } else {
            let size = wd.size * layout.scale;
            let p = layout.rect([at[0], at[1], 0.0, 0.0]);
            ui.text_in(s, p[0], p[1] + size * 0.35, size, colour);
        }
    }

    /// The part of `s` that is written, its fresh letter in the display's other colour.
    fn write(&mut self, on: &Pen, s: &str, at: [f32; 2], w: Written) {
        let Pen { ui, wd, layout, colour, fresh } = *on;
        // Byte positions of the letters' starts (a letter may be several bytes long).
        let byte = |n: usize| s.char_indices().nth(n).map_or(s.len(), |(i, _)| i);
        let end = byte(w.letters);
        let Some(k) = w.fresh.filter(|_| fresh.is_some()) else {
            return self.line_at(ui, wd, &s[..end], at, colour, layout);
        };
        let (a, b) = (byte(k), byte(k + 1));
        let mut x = at[0];
        for (part, tint) in [(&s[..a], colour), (&s[a..b], fresh.unwrap_or(colour)), (&s[b..end.max(b)], colour)] {
            self.line_at(ui, wd, part, [x, at[1]], tint, layout);
            x += Self::line_width(ui, wd, part, layout);
        }
    }

    /// The briefing's battle display (`kind: map, source: battle`). A click on one of our own
    /// ships shows it in the box; the button there gives it to the player.
    pub(super) fn draw_muster(
        &mut self,
        ctx: &AppContext,
        def: &StrategyDef,
        wd: &WidgetDef,
        layout: &Layout,
        pack: usize,
        input: Option<&Input>,
    ) {
        // Taken out while it is drawn, so that `self` is free for the images and the glyphs.
        let Some(mut b) = self.briefing.take() else { return };
        let plain;
        let m = match &wd.muster {
            Some(m) => m,
            None => {
                plain = Muster::plain(wd.rect);
                &plain
            }
        };
        let ui = &ctx.ui;
        let line = wd.font.as_deref().and_then(|f| ui.sheet(f)).map_or(wd.size, |s| s.font.line_height as f32);
        let image = |s: &mut Self, name: &str| s.image_keyed(ctx, name, pack, name.starts_with("original:"));
        let title = b.title.to_uppercase();
        if b.spots.is_empty() {
            let mut sized = Vec::new();
            for ship in &mut b.ships {
                if let Some(w) = Muster::named(&m.words, &ship.class, &ship.faction).filter(|_| !ship.own_name) {
                    ship.caption = ctx.content.text.resolve(w).unwrap_or_else(|k| k);
                }
                ship.caption = ship.caption.to_uppercase();
                let picture = wd.markers.iter().find(|(c, _)| *c == ship.class);
                let tex = picture.and_then(|(_, i)| image(self, i));
                let size = tex.map_or(m.cell, |t| [t.width(), t.height()]);
                sized.push((ship.side, size, Self::line_width(ui, wd, &ship.caption, layout)));
            }
            b.spots = place(m, wd.rect, &sized, line, Self::line_width(ui, wd, &title, layout));
            b.opened = get_time();
        }
        let now = (get_time() - b.opened) as f32;
        // The cards of the box: the pilot, then what the craft carries.
        let cards = |s: &Self, k: usize| {
            let rows = m.pilot.as_ref().map_or(1, |p| p.lines.len());
            let named = |l: Vec<(usize, u32)>| l.into_iter().map(|(i, n)| (def.items[i].name.clone(), n)).collect();
            let mut all = vec![s.pilot_lines(ctx, def, m, k)];
            all.extend(equipment_cards(&s.campaign.carried(def, k).map(named), rows));
            all
        };
        let boxed = m.pilot.as_ref().filter(|p| !p.lines.is_empty());
        let mut deck = b.chosen.map(|k| cards(self, k)).unwrap_or_default();
        let mut turned = false;
        if let (Some(p), Some(i), true) = (boxed, input, deck.len() > 1) {
            for (n, a) in arrows(p.rect).into_iter().enumerate() {
                let r = layout.rect(a);
                ui.focus.spot(r);
                if i.released && widgets::contains(r, i.mouse) {
                    // Round and round: after the last card comes the first.
                    b.card = (b.card.min(deck.len() - 1) + if n == 0 { 1 } else { deck.len() - 1 }) % deck.len();
                    // The box stands already: only its text is written anew.
                    // (Over 0, which stands for "not by hand".)
                    b.chosen_at = (now - DRAWN.iter().sum::<f32>() * m.draw).max(0.001);
                    turned = true;
                    play_ui(ctx, None, ui.skin.sounds.arrow.as_deref());
                }
            }
        }
        // Over the box: that this is the player's craft, or the button that makes it so.
        let mut heading = None;
        if let (Some(p), Some(k)) = (boxed, b.chosen) {
            let mine = b.flown == Some(k);
            if let Some(t) = if mine { &p.yours } else { &p.take } {
                let t = ctx.content.text.resolve(t).unwrap_or_else(|k| k);
                let w = Self::line_width(ui, wd, &t, layout) + 10.0;
                let r = [p.rect[0], p.rect[1] - line - 7.0, w, line + 4.0];
                let sr = layout.rect(r);
                if let Some(i) = input.filter(|_| !mine) {
                    ui.focus.spot(sr);
                    if i.released && widgets::contains(sr, i.mouse) {
                        turned = true;
                        let needs = ctx.content.rules.missions.iter().find(|m| m.id == b.mission);
                        let needs = needs.and_then(|m| m.needs.as_ref());
                        let missiles = self.campaign.loadout(def, k).missiles;
                        match needs.filter(|(id, _)| !missiles.iter().any(|(m, n)| m == id && *n > 0)) {
                            Some(_) => self.say("It does not carry what this mission needs"),
                            None => self.take_over(def, &mut b, k),
                        }
                        play_ui(ctx, wd.sound.as_deref(), ui.skin.sounds.button.as_deref());
                    }
                }
                heading = Some((t, r, sr, mine));
            }
        }
        // A click on one of ours: the box tells about it.
        if input.is_some() && boxed.is_some() {
            for (s, _) in b.spots.iter().zip(&b.ships).filter(|(_, ship)| ship.craft.is_some()) {
                let [w, h] = s.size;
                ui.focus.spot(layout.rect([s.at[0] - w * 0.5, s.at[1] - h * 0.5, w, h]));
            }
        }
        if let Some(i) = input.filter(|i| i.released && !turned) {
            let hit = (0..b.ships.len().min(b.spots.len())).find(|&n| {
                let s = &b.spots[n];
                let r = layout.rect([s.at[0] - s.size[0] * 0.5, s.at[1] - s.size[1] * 0.5, s.size[0], s.size[1]]);
                widgets::contains(r, i.mouse)
            });
            if let Some(k) = hit.and_then(|n| b.ships[n].craft).filter(|k| b.chosen != Some(*k)) {
                b.chosen = Some(k);
                b.chosen_at = now;
                deck = cards(self, k);
                play_ui(ctx, wd.sound.as_deref(), ui.skin.sounds.button.as_deref());
            }
        }
        // The same card of the next ship, so that two can be compared; a shorter deck ends sooner.
        let turns = deck.len() > 1;
        let mut lines = match deck.len() {
            0 => Vec::new(),
            n => deck.swap_remove(b.card.min(n - 1)),
        };
        if let Some(p) = &m.pilot {
            let room = p.rect[2] - p.first[0] - if turns { ARROWS + 2.0 } else { 2.0 };
            for l in &mut lines {
                while Self::line_width(ui, wd, l, layout) > room && l.pop().is_some() {}
            }
        }
        let letters = |s: &str| s.chars().count();
        let captions = b.ships.iter().zip(&b.spots).map(|(s, p)| p.caption.map_or(0, |_| letters(&s.caption)));
        let longest = lines.iter().map(|l| letters(l)).max();
        let mut script = Script::new(m, m.title.map_or(0, |_| letters(&title)), captions.collect(), longest);
        script.chosen_at = b.chosen_at;

        let own = |c: [f32; 4]| Color::new(c[0], c[1], c[2], c[3]);
        let colour = wd.colour.map_or(ui.colour("text"), own);
        let pen = Pen { ui, wd, layout, colour, fresh: m.fresh.map(|[r, g, b]| Color::new(r, g, b, 1.0)) };
        let centred = |s: &str, at: [f32; 2]| {
            // (A sheet font's centred lines sit a little higher: the original's own rule.)
            let raise = wd.font.as_deref().and_then(|f| ui.sheet(f)).map_or(0, |s| s.face().centre_raise);
            [at[0] - (Self::line_width(ui, wd, s, layout) * 0.5).floor(), at[1] - raise as f32]
        };
        if let Some(at) = m.title {
            self.write(&pen, &title, centred(&title, at), script.title(now));
        }
        for (n, (ship, spot)) in b.ships.iter().zip(&b.spots).enumerate().take(script.ships(now)) {
            let [w, h] = spot.size;
            let r = layout.rect([spot.at[0] - w * 0.5, spot.at[1] - h * 0.5, w, h]);
            // A glow behind the player's own: rings of light, one on another, that breathe.
            if ship.craft.is_some() && ship.craft == b.flown {
                let c = m.fresh.map_or(colour, |[r, g, b]| Color::new(r, g, b, 1.0));
                let breath = 0.75 + 0.25 * (get_time() * 3.0).sin() as f32;
                for step in 1..=14 {
                    let size = 0.2 + 0.045 * step as f32;
                    let (x, y) = (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
                    draw_circle(x, y, (r[2] + r[3]) * 0.5 * size, Color::new(c.r, c.g, c.b, 0.035 * breath));
                }
            }
            let picture = wd.markers.iter().find(|(c, _)| *c == ship.class).and_then(|(_, i)| image(self, i));
            let paint = |t: &Texture2D, r: [f32; 4]| {
                let to = DrawTextureParams { dest_size: Some(vec2(r[2], r[3])), ..Default::default() };
                draw_texture_ex(t, r[0], r[1], WHITE, to);
            };
            if let Some(t) = &picture {
                paint(t, r);
            } else if let (Some(_), Some(id)) = (input, ctx.content.rules.ship_id(&ship.class)) {
                let spin = (get_time() * wd.spin.to_radians() as f64) % std::f64::consts::TAU;
                self.views.push(view3d::View {
                    subject: view3d::Subject::Class(id),
                    zoom: wd.zoom,
                    rect: r,
                    yaw: spin as f32,
                    pitch: wd.pitch.to_radians(),
                });
            }
            let badge = Muster::named(&m.badges, &ship.class, &ship.faction).and_then(|i| image(self, i));
            if let Some(t) = badge {
                // As much smaller as the ship is.
                let k = picture.as_ref().map_or(w / m.cell[0], |p| w / p.width());
                let at = [spot.at[0] + m.badge_at[0] * k, spot.at[1] + m.badge_at[1] * k];
                let size = m.badge_size.unwrap_or([t.width(), t.height()]);
                paint(&t, layout.rect([at[0], at[1], size[0] * k, size[1] * k]));
            }
            if let Some((at, _)) = spot.caption {
                self.write(&pen, &ship.caption, centred(&ship.caption, at), script.caption(now, n));
            }
        }
        let from = b.chosen.and_then(|k| b.ships.iter().position(|s| s.craft == Some(k))).and_then(|n| b.spots.get(n));
        if let (Some(p), Some(s), Some(_)) = (&m.pilot, from, longest) {
            let [down, across, open, close] = script.drawn(now);
            let [x, y, w, h] = p.rect;
            // Past its caption, if that is below it; then to the middle of the box's side.
            let under = if s.caption.is_some_and(|(_, below)| below) { 8.0 + line * 0.7 } else { 0.0 };
            let top = [s.at[0], s.at[1] + s.size[1] * 0.5 + under];
            let level = y + h * 0.5;
            // (A line one design pixel thick, `part` of the way from `a` to `b`.)
            let stroke = |a: [f32; 2], b: [f32; 2], part: f32| {
                if part > 0.0 {
                    let to = [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part];
                    let (l, t) = (a[0].min(to[0]), a[1].min(to[1]));
                    let r = layout.rect([l, t, (a[0] - to[0]).abs() + 1.0, (a[1] - to[1]).abs() + 1.0]);
                    draw_rectangle(r[0], r[1], r[2], r[3], colour);
                }
            };
            stroke(top, [top[0], level], down);
            stroke([top[0], level], [x, level], across);
            stroke([x, y], [x + w, y], open);
            stroke([x, y], [x, y + h], open);
            stroke([x, y + h], [x + w, y + h], close);
            stroke([x + w, y], [x + w, y + h], close);
            if close >= 1.0 {
                if let Some((t, r, sr, mine)) = &heading {
                    let on = !mine && input.is_some_and(|i| widgets::contains(*sr, i.mouse));
                    let tint = if on { WHITE } else { colour };
                    if !mine {
                        draw_rectangle(sr[0], sr[1], sr[2], sr[3], Color::new(0.0, 0.0, 0.0, 0.6));
                        draw_rectangle_lines(sr[0], sr[1], sr[2], sr[3], layout.scale.max(1.0) * 2.0, tint);
                    }
                    let inset = if *mine { 0.0 } else { 5.0 };
                    // (Like `centred`: a sheet font's middle is a little lower than its own.)
                    let raise = wd.font.as_deref().and_then(|f| ui.sheet(f)).map_or(0, |s| s.face().centre_raise);
                    let at = [r[0] + inset, r[1] + r[3] * 0.5 - raise as f32];
                    self.line_at(ui, wd, t, at, tint, layout);
                }
                for (n, a) in arrows(p.rect).into_iter().enumerate().filter(|_| turns) {
                    let on = input.is_some_and(|i| widgets::contains(layout.rect(a), i.mouse));
                    let tint = if on { WHITE } else { colour };
                    // A triangle in the middle of its half, pointing right or left.
                    let (cx, cy) = (a[0] + a[2] * 0.5, a[1] + a[3] * 0.5);
                    let d = if n == 0 { 3.5 } else { -3.5 };
                    let at = |x: f32, y: f32| {
                        let q = layout.rect([x, y, 0.0, 0.0]);
                        vec2(q[0], q[1])
                    };
                    draw_triangle(at(cx + d, cy), at(cx - d, cy - 4.5), at(cx - d, cy + 4.5), tint);
                }
                if turns {
                    stroke([x + w - ARROWS, y], [x + w - ARROWS, y + h], 1.0);
                }
            }
            for (n, l) in lines.iter().enumerate() {
                let at = [x + p.first[0], y + p.first[1] + n as f32 * p.step];
                self.write(&pen, l, at, script.line(now, letters(l)));
            }
        }
        self.briefing = Some(b);
    }
}

/// What the display writes with.
struct Pen<'a> {
    ui: &'a Ui,
    wd: &'a WidgetDef,
    layout: &'a Layout,
    colour: Color,
    fresh: Option<Color>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::screens::battle::PilotBox;

    const AREA: [f32; 4] = [70.0, 30.0, 498.0, 252.0];

    /// A display laid out in rows to the left and right with a box at the lower right.
    fn muster() -> Muster {
        let row = |x: f32, y: f32, limit: f32, back: f32| Rows {
            from: [x, y],
            limit,
            back,
            shift: 12.0,
            step: 64.0,
            gap: 8.0,
        };
        Muster {
            ours: row(106.0, 152.0, 216.0, 96.0),
            theirs: row(380.0, 84.0, 547.0, 380.0),
            wards: Rows { step: 32.0, ..row(250.0, 122.0, 380.0, 250.0) },
            ward: [320.0, 142.0],
            title: Some([319.0, 38.0]),
            pilot: Some(PilotBox {
                yours: None,
                take: None,
                rect: [354.0, 243.0, 210.0, 35.0],
                first: [5.0, 5.0],
                step: 11.0,
                lines: Vec::new(),
            }),
            ..Muster::plain(AREA)
        }
    }

    #[test]
    fn the_equipment_is_dealt_onto_cards() {
        let l = |names: &[(&str, u32)]| names.iter().map(|(n, k)| (n.to_string(), *k)).collect::<Vec<_>>();
        let weapons = l(&[("Laser", 2), ("Ray", 1), ("Dart", 8), ("Torpedo", 1)]);
        let cards = equipment_cards(&[weapons, l(&[("Shield", 1)])], 3);
        assert_eq!(cards, [vec!["2 X LASER", "RAY", "8 X DART"], vec!["TORPEDO"], vec!["SHIELD"]]);
        assert!(equipment_cards(&[Vec::new(), Vec::new()], 3).is_empty());
    }

    #[test]
    fn rows_fill_from_their_start_and_every_second_one_is_shifted() {
        let ships: Vec<Shape> = vec![(Side::Theirs, [30.0, 20.0], 20.0); 9];
        let at: Vec<[f32; 2]> = place(&muster(), AREA, &ships, 6.0, 90.0).iter().map(|s| s.at).collect();
        assert_eq!((at[0], at[4], at[5]), ([380.0, 84.0], [532.0, 84.0], [392.0, 148.0]), "five to a row");
    }

    #[test]
    fn captions_alternate_and_a_single_ward_is_in_the_middle_with_its_own_below() {
        let mut ships: Vec<Shape> = vec![(Side::Ours, [40.0, 40.0], 50.0); 3];
        ships.push((Side::Ward, [73.0, 75.0], 55.0));
        let s = place(&muster(), AREA, &ships, 6.0, 90.0);
        let below: Vec<bool> = s.iter().map(|s| s.caption.unwrap().1).collect();
        assert_eq!(below, [false, true, false, true]);
        assert_eq!((s[0].caption.unwrap().0, s[3].at), ([106.0, 124.0], [320.0, 142.0]));
    }

    /// The one rule that must hold for any number of ships: nothing written over anything.
    #[test]
    fn captions_never_touch_each_other_or_a_ship_and_stay_on_the_display() {
        let line = 6.0;
        for m in [muster(), Muster::plain(AREA)] {
            for (ours, wards, theirs) in [(1, 0, 1), (3, 1, 9), (8, 2, 12), (12, 5, 30), (2, 1, 50)] {
                for width in [12.0, 48.0, 90.0, 170.0, 600.0] {
                    let mut ships: Vec<Shape> = vec![(Side::Ours, [40.0, 40.0], width); ours];
                    ships.extend(vec![(Side::Ward, [70.0, 60.0], width); wards]);
                    ships.extend(vec![(Side::Theirs, [38.0, 20.0], width); theirs]);
                    let s = place(&m, AREA, &ships, line, 120.0);
                    let words: Vec<[f32; 4]> =
                        s.iter().filter_map(|s| Some(round(s.caption?.0, [width, line]))).collect();
                    let mut others: Vec<[f32; 4]> = s.iter().map(|s| round(s.at, s.size)).collect();
                    others.extend(m.title.map(|at| round(at, [120.0, line])));
                    for (i, a) in words.iter().enumerate() {
                        assert!(a[0] >= AREA[0] && a[2] <= AREA[0] + AREA[2], "{a:?} leaves the display");
                        assert!(a[1] >= AREA[1] && a[3] <= AREA[1] + AREA[3], "{a:?} leaves the display");
                        assert!(!words[i + 1..].iter().chain(&others).any(|b| meet(a, b)), "{ours} {theirs} {width}");
                    }
                    assert!(width > 100.0 || s[0].caption.is_some(), "the first has room");
                }
            }
        }
    }

    #[test]
    fn a_crowd_is_drawn_smaller_until_it_fits_above_the_box() {
        let ships: Vec<Shape> = vec![(Side::Theirs, [40.0, 34.0], 20.0); 24];
        let s = place(&muster(), AREA, &ships, 6.0, 0.0);
        assert!(s.iter().all(|s| s.at[1] + s.size[1] * 0.5 <= 243.0 && s.size[0] < 40.0));
    }

    fn script() -> Script {
        let m = Muster { delay: 1.0, letter: 0.1, pause: 0.5, ship: 1.0, draw: 0.1, rest: 5.0, ..muster() };
        // The name 1-2 s, two ships 2-4 s, captions 4-4.3 and 4.8-5, line and box 5.5-8.3, texts to 8.7.
        Script::new(&m, 10, vec![3, 2], Some(4))
    }

    #[test]
    fn the_display_is_written_one_thing_after_another() {
        let s = script();
        assert_eq!(
            (s.title(0.9).letters, s.title(1.05), s.title(2.5).letters),
            (0, Written { letters: 1, fresh: Some(0) }, 10)
        );
        assert_eq!((s.ships(1.9), s.ships(2.5), s.ships(3.5), s.ships(99.0)), (0, 1, 2, 2));
        assert_eq!((s.caption(3.9, 0).letters, s.caption(4.15, 0).letters, s.caption(4.7, 1).letters), (0, 2, 0));
        assert_eq!(s.caption(4.85, 1), Written { letters: 1, fresh: Some(0) });
        assert_eq!(s.drawn(5.4), [0.0; 4]);
        assert_eq!(s.drawn(5.72), [0.5, 0.0, 0.0, 0.0]);
        assert_eq!(s.drawn(9.0), [1.0; 4]);
        assert_eq!((s.line(8.2, 4).letters, s.line(8.45, 4).letters, s.line(8.45, 1).letters), (0, 2, 1));
    }

    #[test]
    fn after_the_rest_a_bright_letter_runs_through_everything_again() {
        let s = script();
        assert_eq!(s.title(12.0), Written { letters: 10, fresh: None });
        assert_eq!(s.title(13.75).fresh, Some(0));
        assert_eq!((s.caption(13.75, 0).fresh, s.caption(14.75, 0).fresh), (None, Some(0)));
        assert_eq!(s.line(16.25, 4), Written { letters: 4, fresh: Some(0) });
    }

    #[test]
    fn choosing_a_ship_starts_its_line_again_and_nobody_chosen_has_none() {
        let s = Script { chosen_at: 20.0, ..script() };
        assert_eq!((s.drawn(20.0), s.drawn(30.0), s.title(20.1).letters), ([0.0; 4], [1.0; 4], 10));
        assert_eq!(Script { lines: None, ..script() }.drawn(30.0), [0.0; 4]);
    }

    #[test]
    fn numbers_go_where_the_text_wants_them() {
        assert_eq!(numbers_in("M: %d   K: % d 5%", &[2, 14]), "M: 2   K: 14 5%");
        assert_eq!(numbers_in("%d %d", &[1]), "1 ");
    }
}
