//! # The Waves page of a mission
//!
//! At the top the time line, below it the mission's waves as a list in words, and at the right
//! the chosen wave. What the words and rows are and what a change does to the mission is
//! worked out by [`crate::content::mission_edit::waves`]; this module draws them and holds
//! what is open over the page ([`Popup`]).
//!
//! As on the [Groups page](super::groups), a frame has two calls: [`WavesPage::page`] draws
//! the page, and [`WavesPage::popup`], after everything else is drawn, whatever lies over it.

use super::condition::{Built, ConditionBox};
use super::groups::value_box;
use super::map::Ground;
use super::pick::{Picked, Picker};
use super::textbox::{self, TextBox};
use crate::app::widgets::{Input, ListView};
use crate::app::workshop::Drawer;
use crate::app::AppContext;
use crate::content::mission_edit::groups::{self, Control};
use crate::content::mission_edit::waves::{self, Field, Key, Timeline};
use crate::content::mission_edit::{Change, Doc, Library};
use crate::formats::yaml::Node;
use macroquad::prelude::{draw_line, draw_rectangle, draw_rectangle_lines, Color};

const TIME: [f32; 4] = [40.0, 142.0, 1200.0, 150.0];
const LIST: [f32; 4] = [40.0, 298.0, 790.0, 284.0];
const CHOSEN: [f32; 4] = [840.0, 298.0, 400.0, 320.0];
/// The height of a row, and the size of its letters.
const LINE: f32 = 20.0;
const SIZE: f32 = 12.0;
/// The list's columns: heading, left edge and width.
const COLUMNS: [(&str, f32, f32); 6] = [
    ("Group", 56.0, 124.0),
    ("Ships", 186.0, 58.0),
    ("Comes when", 250.0, 276.0),
    ("After", 532.0, 86.0),
    ("Times", 624.0, 86.0),
    ("Out of", 716.0, 100.0),
];
/// Where the first row of the list starts, and how many fit.
const FIRST_ROW: f32 = 330.0;
const ROWS: usize = 12;
/// The time line: where its axis starts and ends across the page, and where the words about
/// what has no time stand.
const AXIS: [f32; 2] = [176.0, 770.0];
const NOTES: f32 = 800.0;
/// The groups the time line has room for, where the first stands and how far apart they are.
const TRACKS: usize = 7;
const FIRST_TRACK: f32 = 186.0;
const TRACK: f32 = 13.0;

/// What lies over the page.
enum Popup {
    /// A choice for a row of the wave with this number.
    Choose(usize, Key, Picker),
    Condition(usize, Box<ConditionBox>),
    /// The group of a new wave.
    Add(Picker),
}

/// The state of the page.
#[derive(Default)]
pub(super) struct WavesPage {
    selected: usize,
    list: ListView,
    /// A value being typed: the wave, the row and the box.
    typing: Option<(usize, Key, TextBox)>,
    popup: Option<Popup>,
    /// The popup was opened in this frame: the press that opened it is not for it.
    fresh: bool,
    /// The time line, and the revision of the mission it was worked out for.
    time: Option<(u64, Timeline)>,
}

/// Makes `changes` as one step, or says why not.
fn apply(doc: &mut Doc, library: &Library, changes: Result<Vec<Change>, String>, message: &mut String) -> bool {
    match changes {
        Ok(c) => {
            doc.set_all(library, &c);
            message.clear();
            true
        }
        Err(e) => {
            *message = e;
            false
        }
    }
}

/// Sets a row of wave `k`.
#[allow(clippy::too_many_arguments)]
fn set(
    doc: &mut Doc,
    library: &Library,
    levels: &[String],
    k: usize,
    key: Key,
    typed: &str,
    message: &mut String,
) -> bool {
    let inherits = doc.parent(library).is_some();
    match waves::set(&doc.effective(library), k, key, typed, levels, inherits) {
        Ok(Some(changes)) => apply(doc, library, Ok(changes), message),
        Ok(None) => {
            message.clear();
            true
        }
        Err(e) => {
            *message = e;
            false
        }
    }
}

/// `2:30`.
fn clock(seconds: f32) -> String {
    let s = seconds.round() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

impl WavesPage {
    /// Something lies over the page.
    pub(super) fn modal(&self) -> bool {
        self.popup.is_some()
    }

    pub(super) fn typing(&self) -> bool {
        self.typing.is_some() || matches!(&self.popup, Some(Popup::Condition(_, c)) if c.typing())
    }

    /// Chooses the wave with this number from 0 (*Go there* of the Check page).
    pub(super) fn choose(&mut self, wave: usize) {
        self.selected = wave;
        self.typing = None;
        self.list = ListView::at(wave);
    }

    fn open(&mut self, popup: Popup) {
        textbox::drain();
        self.popup = Some(popup);
        self.fresh = true;
    }

    /// The page itself.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn page(
        &mut self,
        ctx: &AppContext,
        d: &mut Drawer,
        doc: &mut Doc,
        library: &Library,
        ground: &Ground,
        message: &mut String,
    ) {
        let input = d.input;
        if self.modal() {
            d.input = Input::default();
        }
        let levels = &ground.rules().difficulty_levels;
        let mission = doc.effective(library);
        // Worked out again only when the mission has changed.
        if self.time.as_ref().is_none_or(|(r, _)| *r != doc.revision()) {
            let notice = ground.rules().flight.jump_points.as_ref().map_or(0.0, |j| j.notice);
            self.time = Some((doc.revision(), waves::timeline(&mission, levels, notice)));
        }
        let entries = waves::list(&mission);
        let n = entries.as_ref().map_or(0, Vec::len);
        // Something removed or undone is no longer chosen.
        self.selected = self.selected.min(n.saturating_sub(1));
        self.time_line(ctx, d);
        self.list_panel(ctx, d, &mission, entries.as_deref(), levels);
        self.chosen(ctx, d, doc, library, levels, message);
        // Read again: a press on a button also ends the typing, and what was typed may just
        // have changed the mission. The older copy would take that change back.
        let mission = doc.effective(library);
        self.buttons(d, doc, library, &mission, entries.is_some(), message);
        d.input = input;
    }

    fn time_line(&self, ctx: &AppContext, d: &Drawer) {
        d.panel(TIME);
        d.text("What the file fixes in time (not a promise of how a battle goes)", 70.0, 167.0, 13.0, "accent");
        let Some((_, line)) = &self.time else { return };
        let across = |t: f32| AXIS[0] + (AXIS[1] - AXIS[0]) * (t / line.end).clamp(0.0, 1.0);
        // A tick each minute, or each few, so that there are at most ten.
        let minutes = (line.end / 60.0).round() as u32;
        let step = minutes.div_ceil(10).max(1);
        let dim = ctx.ui.colour("border");
        let shown = line.tracks.len().min(if line.tracks.len() > TRACKS { TRACKS - 1 } else { TRACKS });
        let bottom = FIRST_TRACK + shown as f32 * TRACK;
        for m in (0..=minutes).step_by(step as usize) {
            let x = across(m as f32 * 60.0);
            d.text(&clock(m as f32 * 60.0), x - 10.0, 181.0, 11.0, "dim");
            let [x, top, ..] = d.rect([x, 184.0, 0.0, 0.0]);
            let [_, low, ..] = d.rect([0.0, bottom, 0.0, 0.0]);
            draw_line(x, top, x, low, 1.0, Color { a: 0.35, ..dim });
        }
        d.text("Depends on the battle", NOTES, 181.0, 11.0, "dim");
        for (i, track) in line.tracks.iter().take(shown).enumerate() {
            let y = FIRST_TRACK + i as f32 * TRACK;
            d.text(&d.cut(&track.group, 112.0, 11.0), 58.0, y + 11.0, 11.0, "text");
            // Where the last label ends: the next is left out rather than written over it.
            let mut clear_from = 0.0;
            for mark in &track.marks {
                let chosen = mark.wave == Some(self.selected);
                let colour = ctx.ui.colour(if chosen { "accent" } else { "text" });
                let x = across(mark.from);
                let wide = (across(mark.to) - x).max(4.0);
                let [rx, ry, rw, rh] = d.rect([x, y + 2.0, wide, 10.0]);
                draw_rectangle(rx, ry, rw, rh, Color { a: if chosen { 0.8 } else { 0.4 }, ..colour });
                draw_rectangle_lines(rx, ry, rw, rh, 1.0, colour);
                let at = x + wide + 3.0;
                if !mark.label.is_empty() && at >= clear_from {
                    d.text(&mark.label, at, y + 11.0, 10.0, if chosen { "accent" } else { "dim" });
                    clear_from = at + d.measure(&mark.label, 10.0) + 4.0;
                }
            }
            let notes = d.cut(&track.notes.join(";  "), TIME[0] + TIME[2] - NOTES - 14.0, 11.0);
            d.text(&notes, NOTES, y + 11.0, 11.0, "dim");
        }
        if line.tracks.len() > shown {
            let more = format!("and {} more groups", line.tracks.len() - shown);
            d.text(&more, 58.0, bottom + 11.0, 11.0, "dim");
        }
    }

    fn list_panel(
        &mut self,
        ctx: &AppContext,
        d: &Drawer,
        mission: &Node,
        entries: Option<&[Node]>,
        levels: &[String],
    ) {
        d.panel(LIST);
        for (name, x, _) in COLUMNS {
            d.text(name, x, FIRST_ROW - 5.0, 11.0, "dim");
        }
        let Some(entries) = entries else {
            let why = "The waves are written per difficulty level or in another form: change them in the file.";
            d.text(&d.cut(why, 750.0, SIZE), 56.0, FIRST_ROW + 16.0, SIZE, "text");
            return;
        };
        if entries.is_empty() {
            d.text("No waves. Add a wave sends more ships of a group.", 56.0, FIRST_ROW + 16.0, SIZE, "dim");
        }
        d.group();
        self.list.selected = self.selected;
        self.list.fit(entries.len(), ROWS);
        if d.input.wheel != 0.0 && crate::app::widgets::contains(d.rect(LIST), d.input.mouse) {
            self.list.scroll(if d.input.wheel > 0.0 { -1 } else { 1 }, entries.len(), ROWS);
        }
        let first = self.list.first;
        for (k, wave) in entries.iter().enumerate().skip(first).take(ROWS) {
            let r = [LIST[0] + 8.0, FIRST_ROW + (k - first) as f32 * LINE, LIST[2] - 16.0, LINE];
            // (The keyboard's focus selects the row it comes to.)
            let more = [k == first && k > 0, k + 1 == first + ROWS && k + 1 < entries.len()];
            if ctx.ui.focus.row(d.rect(r), self.selected == k, more) || d.input.clicked_in(d.rect(r)) {
                self.selected = k;
            }
            if self.selected == k {
                let [x, y, w, h] = d.rect(r);
                draw_rectangle(x, y, w, h, ctx.ui.colour("highlight"));
            }
            let s = waves::summary(mission, wave, levels);
            let cells = [s.group, s.ships, s.when, s.after, s.times, s.from];
            for (cell, (_, x, wide)) in cells.iter().zip(COLUMNS) {
                d.text(&d.cut(cell, wide, SIZE), x, r[1] + 14.0, SIZE, "text");
            }
        }
    }

    /// The panel of the chosen wave.
    fn chosen(
        &mut self,
        ctx: &AppContext,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        levels: &[String],
        message: &mut String,
    ) {
        d.panel(CHOSEN);
        let mission = doc.effective(library);
        let k = self.selected;
        let rows = waves::fields(&mission, k);
        let Some(wave) = waves::list(&mission).and_then(|l| l.get(k).cloned()) else { return };
        let group = wave.get("role").and_then(Node::as_str).unwrap_or("?");
        let title = d.cut(&format!("Wave {} of {group}", k + 1), CHOSEN[2] - 48.0, 16.0);
        d.text(&title, CHOSEN[0] + 26.0, CHOSEN[1] + 24.0, 16.0, "accent");
        d.group();
        let mut pressed = None;
        for (i, row) in rows.iter().enumerate() {
            let y = FIRST_ROW + i as f32 * LINE;
            d.text(row.key.label(), CHOSEN[0] + 18.0, y + 14.0, SIZE, "dim");
            let typing_here = self.typing.as_ref().is_some_and(|(at, key, _)| (*at, *key) == (k, row.key));
            let locked = row.control == Control::Kept;
            if !typing_here && value_box(ctx, d, value_at(i), &row.value, row.unset, locked) {
                pressed = Some(row.clone());
            }
        }
        let below = FIRST_ROW + rows.len() as f32 * LINE;
        let kept = waves::kept(&wave);
        let note = match (kept.is_empty(), wave.get("at").is_some()) {
            (false, _) => format!("Kept as written: {}.", kept.join(", ")),
            (true, true) => "Where it comes replaces all of the group's at: keys.".into(),
            (true, false) => "Beaten: destroyed, disabled or gone.".into(),
        };
        if below + 30.0 < CHOSEN[1] + CHOSEN[3] {
            d.paragraph(&note, [CHOSEN[0] + 2.0, below - 18.0, CHOSEN[2] - 4.0, 78.0], 11.0);
        }
        self.inline(d, doc, library, levels, message);
        if let Some(row) = pressed {
            self.edit(doc, library, levels, k, row, message);
        }
    }

    /// The box typed into, drawn over its row.
    fn inline(&mut self, d: &Drawer, doc: &mut Doc, library: &Library, levels: &[String], message: &mut String) {
        let Some((k, key, mut typed)) = self.typing.take() else { return };
        let rows = waves::fields(&doc.effective(library), k);
        // (An undo may have taken the row away.)
        let Some(i) = rows.iter().position(|r| r.key == key) else { return };
        let v = value_at(i);
        let place = [v[0], v[1] - 7.0, v[2], 32.0];
        let act = typed.keys(false);
        let [x, y, w, h] = d.rect(place);
        draw_rectangle(x, y, w, h, macroquad::prelude::BLACK);
        typed.draw(d, place);
        if act == textbox::Act::Commit || d.input.clicked && !d.input.clicked_in(d.rect(place)) {
            let text = typed.text();
            let row = &rows[i];
            let before = if row.unset { "" } else { row.value.as_str() };
            if text != before && !set(doc, library, levels, k, key, &text, message) {
                self.typing = Some((k, key, typed));
            }
        } else if act != textbox::Act::Cancel {
            self.typing = Some((k, key, typed));
        }
    }

    /// A row was pressed.
    fn edit(
        &mut self,
        doc: &mut Doc,
        library: &Library,
        levels: &[String],
        k: usize,
        row: Field,
        message: &mut String,
    ) {
        let now = if row.unset { "" } else { row.value.as_str() };
        match &row.control {
            Control::Choice(words) => {
                let picker = Picker::one(row.key.label(), words, &row.value);
                self.open(Popup::Choose(k, row.key, picker));
            }
            Control::Typed(_) => {
                textbox::drain();
                self.typing = Some((k, row.key, TextBox::new(now)));
            }
            Control::Condition => {
                let mission = doc.effective(library);
                let title = format!("Wave {}: comes when", k + 1);
                let boxed = ConditionBox::new(&title, now, groups::names(&mission), levels.to_vec());
                self.open(Popup::Condition(k, Box::new(boxed)));
            }
            _ => *message = format!("{} is changed in the file", row.key.label()),
        }
    }

    fn buttons(
        &mut self,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        mission: &Node,
        editable: bool,
        message: &mut String,
    ) {
        let n = waves::list(mission).map_or(0, |l| l.len());
        let inherits = doc.parent(library).is_some();
        let k = self.selected;
        d.group();
        if d.button([40.0, 588.0, 120.0, 30.0], "Add a wave", editable) {
            let roles = waves::roles(mission);
            let now = waves::list(mission)
                .and_then(|l| l.get(k).and_then(|w| w.get("role").and_then(Node::as_str).map(str::to_string)));
            self.open(Popup::Add(Picker::one("A wave of which group?", &roles, &now.unwrap_or_default())));
        }
        let mut moved = None;
        if d.button([168.0, 588.0, 90.0, 30.0], "Copy", n > 0) {
            moved = Some(waves::copy(mission, k, inherits));
        }
        if d.button([266.0, 588.0, 90.0, 30.0], "Remove", n > 0) {
            apply(doc, library, waves::remove(mission, k, inherits), message);
            // (Anything still typed was for the wave that is gone.)
            self.typing = None;
        }
        if d.button([364.0, 588.0, 70.0, 30.0], "Up", k > 0) {
            moved = Some(waves::shift(mission, k, false, inherits));
        }
        if d.button([442.0, 588.0, 70.0, 30.0], "Down", k + 1 < n) {
            moved = Some(waves::shift(mission, k, true, inherits));
        }
        match moved {
            Some(Ok((changes, to))) => {
                apply(doc, library, Ok(changes), message);
                self.selected = to;
                self.typing = None;
                self.show(to, n + 1);
            }
            Some(Err(e)) => *message = e,
            None => {}
        }
        let other = waves::overlays(mission);
        if !other.is_empty() {
            let note = format!("Also changed by {} (not shown).", other.join(", "));
            d.text(&d.cut(&note, 300.0, 11.0), 524.0, 608.0, 11.0, "dim");
        }
    }

    /// Scrolls the list so that entry `k` of `n` is in view.
    fn show(&mut self, k: usize, n: usize) {
        self.list.selected = self.list.selected.min(n.saturating_sub(1));
        let step = k as isize - self.list.selected as isize;
        self.list.step(step, n, ROWS);
    }

    /// Whatever lies over the page; drawn after everything else.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn popup(
        &mut self,
        ctx: &AppContext,
        d: &mut Drawer,
        doc: &mut Doc,
        library: &Library,
        ground: &Ground,
        message: &mut String,
    ) {
        let Some(open) = self.popup.take() else { return };
        let input = d.input;
        if std::mem::take(&mut self.fresh) {
            d.input = Input::default();
        }
        let levels = &ground.rules().difficulty_levels;
        // What stays open is put back.
        self.popup = match open {
            Popup::Choose(k, key, mut picker) => match picker.frame(ctx, d) {
                Picked::Open => Some(Popup::Choose(k, key, picker)),
                Picked::Cancel => None,
                Picked::Done(words) => {
                    if let Some(word) = words.first() {
                        set(doc, library, levels, k, key, word, message);
                    }
                    None
                }
            },
            Popup::Condition(k, mut boxed) => match boxed.frame(ctx, d) {
                Built::Open => Some(Popup::Condition(k, boxed)),
                Built::Cancel => None,
                Built::Done(text) => {
                    set(doc, library, levels, k, Key::When, &text, message);
                    None
                }
            },
            Popup::Add(mut picker) => match picker.frame(ctx, d) {
                Picked::Open => Some(Popup::Add(picker)),
                Picked::Cancel => None,
                Picked::Done(words) => {
                    let inherits = doc.parent(library).is_some();
                    let group = words.first().map_or("", String::as_str);
                    match waves::add(&doc.effective(library), group, inherits) {
                        Ok((changes, k)) => {
                            apply(doc, library, Ok(changes), message);
                            self.selected = k;
                            self.show(k, k + 1);
                        }
                        Err(e) => *message = e,
                    }
                    None
                }
            },
        };
        d.input = input;
    }
}

/// The value box of row `i` of the chosen wave.
fn value_at(i: usize) -> [f32; 4] {
    [CHOSEN[0] + 128.0, FIRST_ROW + i as f32 * LINE + 1.0, CHOSEN[2] - 146.0, LINE - 2.0]
}
