//! # The Check page of a mission
//!
//! Three things to do before a mission is given to others: read **what does not fit**
//! ([`crate::content::mission_edit::check`]) and go to the place, let the computer fly **trial
//! runs** ([`super::trial`]), and fly it oneself (a **test flight**,
//! [`crate::app::test_flight`]). *Show YAML* lies over the page and compares what will be saved
//! with what is there ([`crate::content::mission_edit::yaml_view`]).
//!
//! Level, craft and wingmen are chosen once and count for trial runs and test flight alike.

use super::map::Ground;
use super::pick::popup;
use super::trial::{self, Trial};
use crate::app::test_flight::Request;
use crate::app::widgets::{contains, wrap, ListView};
use crate::app::workshop::Drawer;
use crate::app::AppContext;
use crate::content::mission_edit::check::{self, Finding, Severity, Target};
use crate::content::mission_edit::yaml_view::{self, Compared};
use crate::content::mission_edit::{Doc, Library};
use crate::content::{Content, ContentConfig};
use macroquad::prelude::draw_rectangle;

const FOUND: [f32; 4] = [40.0, 166.0, 690.0, 166.0];
const TRIALS: [f32; 4] = [750.0, 166.0, 490.0, 452.0];
/// How many battles a trial may have.
const RUNS: [usize; 4] = [1, 5, 10, 20];
/// The most craft that can be taken along.
const WINGMEN: usize = 4;
/// Size and line height of the trial's report.
const SMALL: f32 = 12.0;
const LINE: f32 = 16.0;
/// Lines of the report on screen.
const REPORT: usize = 21;
const YAML: [f32; 4] = [24.0, 20.0, 1232.0, 680.0];
/// Rows of a file on screen.
const ROWS: usize = 34;

/// What the page asks the editor to do.
pub(super) enum Ask {
    /// *Go there*.
    Go(Vec<String>, Target),
    /// Fly it now.
    Fly(Box<Request>),
}

/// The files of *Show YAML*.
struct Shown {
    files: Vec<Compared>,
    file: usize,
    /// The first row on screen.
    first: usize,
}

/// The state of the page.
pub(super) struct CheckPage {
    found: Vec<Finding>,
    /// The revision of the mission that `found` is about.
    checked: Option<u64>,
    list: ListView,
    /// The level chosen; `None` = the campaign's.
    level: Option<usize>,
    craft: usize,
    wingmen: usize,
    runs: usize,
    orders: bool,
    trial: Option<Trial>,
    /// The first line of the report on screen.
    scroll: usize,
    yaml: Option<Shown>,
    /// The popup was opened in this frame: the press that opened it is not for it.
    fresh: bool,
}

impl Default for CheckPage {
    fn default() -> Self {
        CheckPage {
            found: Vec::new(),
            checked: None,
            list: ListView::default(),
            level: None,
            craft: 0,
            wingmen: 0,
            runs: 1,
            orders: true,
            trial: None,
            scroll: 0,
            yaml: None,
            fresh: false,
        }
    }
}

/// A row of a choice: its name, `<`, the chosen word, `>`. Returns the step pressed.
fn stepper(d: &Drawer, y: f32, label: &str, value: &str, enabled: bool) -> isize {
    d.text(label, 56.0, y + 20.0, 14.0, "dim");
    let back = d.button([160.0, y, 34.0, 28.0], "<", enabled);
    d.box_of([200.0, y, 300.0, 28.0]);
    d.text(&d.cut(value, 284.0, 14.0), 208.0, y + 19.0, 14.0, if enabled { "text" } else { "dim" });
    let on = d.button([506.0, y, 34.0, 28.0], ">", enabled);
    on as isize - back as isize
}

/// A finding of the validator as the page shows it.
fn finding(f: crate::check::Finding) -> Finding {
    let severity = match f.severity {
        crate::check::Severity::Error => Severity::Fault,
        crate::check::Severity::Warning => Severity::Warning,
        crate::check::Severity::Hint => Severity::Note,
    };
    Finding { severity, path: check::keys(&f.path), message: f.message }
}

/// `value` stepped round a list of `n`.
fn round(value: usize, step: isize, n: usize) -> usize {
    (value as isize + step).rem_euclid(n.max(1) as isize) as usize
}

impl CheckPage {
    /// Something lies over the page.
    pub(super) fn modal(&self) -> bool {
        self.yaml.is_some()
    }

    /// The page itself. `config`: how the content with this mod is loaded.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn page(
        &mut self,
        d: &mut Drawer,
        doc: &Doc,
        library: &Library,
        ground: &Ground,
        config: &dyn Fn() -> Result<ContentConfig, String>,
        message: &mut String,
    ) -> Option<Ask> {
        let mut ask = None;
        if let Some(t) = &mut self.trial {
            t.poll();
        }
        d.text("What does not fit", 40.0, 158.0, 18.0, "accent");
        let again = d.button([590.0, 396.0, 140.0, 34.0], "Check again", true);
        if again || self.checked != Some(doc.revision()) {
            // (This loads the content once, which takes a moment.)
            // (A mission changes no ship class, so the map's shapes fit the new content too.)
            let validator = |content: &Content, id: &str| {
                let found = crate::check::check_mission(content, id, ground.shapes());
                found.into_iter().map(finding).collect()
            };
            self.found = check::check(library, doc, config(), &validator);
            self.checked = Some(doc.revision());
        }
        self.faults(d, &mut ask);

        // --- The choices for trial runs and test flight ------------------------------
        let rules = ground.rules();
        d.text("Test flight and trial runs", 40.0, 452.0, 18.0, "accent");
        d.panel([40.0, 458.0, 690.0, 160.0]);
        d.group();
        let levels = &rules.difficulty_levels;
        let level = self.level.unwrap_or(rules.difficulty).min(levels.len().saturating_sub(1));
        let level_name = levels.get(level).map_or("the only one".into(), |l| crate::content::label(l));
        let step = stepper(d, 470.0, "Level", &level_name, levels.len() > 1);
        if step != 0 {
            self.level = Some(round(level, step, levels.len()));
        }
        let ships = rules.playable_ships();
        self.craft = self.craft.min(ships.len().saturating_sub(1));
        let fixed = doc.get(library, &["player", "class"]).and_then(|n| n.as_str().map(str::to_string));
        let fixed = fixed.filter(|c| !c.eq_ignore_ascii_case("choose"));
        let chosen = ships.get(self.craft).map(|c| rules.ship(*c));
        let craft = match &fixed {
            Some(c) => {
                format!("the mission's own: {}", rules.ship_id(c).map_or(c.clone(), |i| rules.ship(i).name.clone()))
            }
            None => chosen.map_or("none".into(), |c| c.name.clone()),
        };
        let step = stepper(d, 502.0, "Craft", &craft, fixed.is_none() && ships.len() > 1);
        self.craft = round(self.craft, step, ships.len());
        let wing = match self.wingmen {
            0 => "as the mission has them".to_string(),
            n => format!("{n} of your craft"),
        };
        let step = stepper(d, 534.0, "Wingmen", &wing, true);
        self.wingmen = round(self.wingmen, step, WINGMEN + 1);
        let mark = if self.orders { "[x]  Show orders and waves" } else { "[ ]  Show orders and waves" };
        if d.button([56.0, 574.0, 260.0, 32.0], mark, true) {
            self.orders = !self.orders;
        }
        let order = |config: ContentConfig| -> Result<ContentConfig, String> {
            let mut config = config;
            config.overlay = doc.files(library)?;
            config.difficulty = levels.get(level).cloned();
            Ok(config)
        };
        let ship = chosen.filter(|_| fixed.is_none()).map(|c| c.id.clone());
        if d.button([560.0, 470.0, 150.0, 92.0], "Fly it now", true) {
            match config().and_then(order) {
                Ok(config) => {
                    ask = Some(Ask::Fly(Box::new(Request {
                        config,
                        id: doc.id.clone(),
                        ship: ship.clone(),
                        wingmen: self.wingmen,
                        orders: self.orders,
                    })));
                }
                Err(e) => *message = e,
            }
        }

        // --- Trial runs --------------------------------------------------------------
        d.text("Trial runs", TRIALS[0], 158.0, 18.0, "accent");
        d.panel(TRIALS);
        d.group();
        let running = self.trial.as_ref().is_some_and(|t| !t.over);
        let runs = RUNS[self.runs];
        if d.button([766.0, 180.0, 34.0, 32.0], "<", !running) {
            self.runs = round(self.runs, -1, RUNS.len());
        }
        if d.button([806.0, 180.0, 34.0, 32.0], ">", !running) {
            self.runs = round(self.runs, 1, RUNS.len());
        }
        let fly = if runs == 1 { "Fly 1 battle".to_string() } else { format!("Fly {runs} battles") };
        if d.button([848.0, 180.0, 190.0, 32.0], &fly, !running) {
            match config().and_then(order) {
                Ok(config) => {
                    let id = doc.id.clone();
                    let order = trial::Order { config, id, ship, wingmen: self.wingmen, runs };
                    self.trial = Some(Trial::start(order));
                    self.scroll = 0;
                }
                Err(e) => *message = e,
            }
        }
        if d.button([1048.0, 180.0, 100.0, 32.0], "Stop", running) {
            if let Some(t) = &mut self.trial {
                t.stop();
            }
        }
        self.report(d);

        // Drawn by the page, at the foot beside Back.
        d.group();
        if d.button([1070.0, 628.0, 170.0, 42.0], "Show YAML", true) {
            match yaml_view::files(library, doc) {
                Ok(files) => {
                    // Opened at the first change.
                    let first = files.first().and_then(|f| f.rows.iter().position(|r| r.changed));
                    let first = first.map_or(0, |at| at.saturating_sub(3));
                    self.yaml = Some(Shown { files, file: 0, first });
                    self.fresh = true;
                }
                Err(e) => *message = e,
            }
        }
        ask
    }

    /// The list of findings, the chosen one in full and *Go there*.
    fn faults(&mut self, d: &Drawer, ask: &mut Option<Ask>) {
        let rows: Vec<(String, String, &str)> = self
            .found
            .iter()
            .map(|f| {
                let colour = if f.severity == Severity::Note { "dim" } else { "text" };
                let what = d.cut(&f.message, 400.0, 15.0);
                (format!("{}  {}", f.severity.word(), check::place(&f.path)), what, colour)
            })
            .collect();
        d.group();
        let again = d.list(FOUND, &rows, &mut self.list, 0);
        if rows.is_empty() {
            d.text("Nothing: the mission passes every check.", FOUND[0] + 18.0, FOUND[1] + 34.0, 15.0, "text");
        }
        let chosen = self.found.get(self.list.selected);
        if let Some(f) = chosen {
            let full = format!("{}: {}", check::place(&f.path), f.message);
            d.paragraph(&full, [FOUND[0], 328.0, FOUND[2], 68.0], 13.0);
        }
        let there = chosen.map(|f| (f.path.clone(), check::target(&f.path))).filter(|(_, t)| *t != Target::Mission);
        d.group();
        let go = d.button([440.0, 396.0, 140.0, 34.0], "Go there", there.is_some());
        if let Some((path, target)) = there.filter(|_| go || again) {
            *ask = Some(Ask::Go(path, target));
        }
    }

    /// What the trial runs found.
    fn report(&mut self, d: &Drawer) {
        let measure = |t: &str| d.measure(t, SMALL);
        let mut lines: Vec<(String, &str)> = Vec::new();
        let mut add = |text: &str, colour: &'static str| {
            lines.extend(wrap(text, 450.0, &measure).into_iter().map(|l| (l, colour)));
        };
        add("Flown by the computer's pilot. They find a mission that hangs and what never comes.", "dim");
        add("They are a poor guide to how hard a mission feels.", "dim");
        if let Some(t) = &self.trial {
            let now = match (t.over, t.stopped) {
                (false, _) => format!("Flying run {} of {} ...", t.runs.len() + 1, t.wanted),
                (true, true) => format!("Stopped after {} of {}.", t.runs.len(), t.wanted),
                (true, false) => String::new(),
            };
            add(&now, "accent");
            add(&trial::summary(&t.runs), "accent");
            add(" ", "dim");
            if let Some(e) = &t.error {
                add(e, "accent");
            }
            for run in &t.runs {
                add(&run.words(), "text");
            }
        }
        let max = lines.len().saturating_sub(REPORT);
        if d.input.wheel != 0.0 && contains(d.rect(TRIALS), d.input.mouse) {
            self.scroll = self.scroll.saturating_add_signed(if d.input.wheel > 0.0 { -3 } else { 3 });
        }
        if d.button([1156.0, 180.0, 34.0, 32.0], "^", self.scroll > 0) {
            self.scroll = self.scroll.saturating_sub(REPORT / 2);
        }
        if d.button([1194.0, 180.0, 34.0, 32.0], "v", self.scroll < max) {
            self.scroll += REPORT / 2;
        }
        self.scroll = self.scroll.min(max);
        for (k, (line, colour)) in lines.iter().skip(self.scroll).take(REPORT).enumerate() {
            d.text(line, TRIALS[0] + 16.0, 238.0 + k as f32 * LINE, SMALL, colour);
        }
    }

    /// What lies over the page: the files as they will be saved.
    pub(super) fn popup(&mut self, ctx: &AppContext, d: &Drawer) {
        let Some(mut shown) = self.yaml.take() else { return };
        if std::mem::take(&mut self.fresh) {
            self.yaml = Some(shown);
            return;
        }
        ctx.ui.focus.layer("editor-yaml");
        let Some(file) = shown.files.get(shown.file) else { return };
        popup(d, YAML, &format!("{}  ({} of {})", file.name, shown.file + 1, shown.files.len()));
        d.text(&d.cut(&format!("Left: {}", file.was), 590.0, 13.0), 48.0, 74.0, 13.0, "dim");
        let changes = file.rows.iter().filter(|r| r.changed).count();
        let right = match changes {
            0 => "Right: nothing to save".to_string(),
            1 => "Right: as it will be saved, 1 line marked".to_string(),
            n => format!("Right: as it will be saved, {n} lines marked"),
        };
        d.text(&right, 648.0, 74.0, 13.0, "dim");
        // Long lines are wrapped, so that nothing is cut off; a row is as tall as its taller side.
        let measure = |t: &str| d.measure(t, SMALL);
        let side = |s: &Option<(usize, String)>| -> Vec<String> {
            s.as_ref().map_or(Vec::new(), |(_, text)| pieces(text, 540.0, &measure))
        };
        let mut y = 0;
        let mut end = shown.first;
        for row in file.rows.iter().skip(shown.first) {
            let (old, new) = (side(&row.old), side(&row.new));
            let tall = old.len().max(new.len()).max(1);
            if y + tall > ROWS {
                break;
            }
            let top = 82.0 + y as f32 * LINE;
            for (x, lines, line) in [(48.0, &old, &row.old), (648.0, &new, &row.new)] {
                if row.changed && line.is_some() {
                    let [rx, ry, rw, rh] = d.rect([x - 6.0, top, 594.0, tall as f32 * LINE]);
                    draw_rectangle(rx, ry, rw, rh, ctx.ui.colour("highlight"));
                }
                if let Some((number, _)) = line {
                    let mark = if row.changed { "*" } else { "" };
                    d.text(&format!("{mark}{number}"), x - 4.0, top + 12.0, 10.0, "dim");
                }
                for (k, text) in lines.iter().enumerate() {
                    d.text(text, x + 32.0, top + 12.0 + k as f32 * LINE, SMALL, "text");
                }
            }
            (y, end) = (y + tall, end + 1);
        }
        let rows = file.rows.len();
        let wheel = if d.input.wheel == 0.0 {
            0
        } else if d.input.wheel > 0.0 {
            -3
        } else {
            3
        };
        let next_change = file.rows.iter().enumerate().skip(end).find(|(_, r)| r.changed).map(|(k, _)| k);
        let count = shown.files.len();
        d.group();
        let up = d.button([48.0, 650.0, 120.0, 36.0], "Up", shown.first > 0);
        let down = d.button([176.0, 650.0, 120.0, 36.0], "Down", end < rows);
        let jump = d.button([304.0, 650.0, 170.0, 36.0], "Next change", next_change.is_some());
        let other = d.button([482.0, 650.0, 170.0, 36.0], "Next file", count > 1);
        let close = d.button([1070.0, 650.0, 160.0, 36.0], "Close", true) || d.input.escape;
        let step = if up {
            -(ROWS as isize) / 2
        } else if down {
            ROWS as isize / 2
        } else {
            wheel
        };
        shown.first = shown.first.saturating_add_signed(step).min(rows.saturating_sub(1));
        if let Some(k) = next_change.filter(|_| jump) {
            shown.first = k.saturating_sub(3);
        }
        if other {
            (shown.file, shown.first) = (round(shown.file, 1, count), 0);
        }
        if !close {
            self.yaml = Some(shown);
        }
    }
}

/// `text` in pieces no wider than `width`, its spaces kept (indentation matters in YAML).
fn pieces(text: &str, width: f32, measure: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut out = vec![String::new()];
    for c in text.chars() {
        let last = out.len() - 1;
        out[last].push(c);
        if measure(&out[last]) > width && out[last].chars().count() > 1 {
            out[last].pop();
            // Broken after the last space, if the line has one past its indentation.
            let cut = out[last].rfind(' ').filter(|&at| !out[last][..at].trim().is_empty());
            let mut next = cut.map_or(String::new(), |at| out[last].split_off(at + 1));
            next.push(c);
            out.push(next);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_break_at_spaces_and_keep_every_letter() {
        let ten = |t: &str| t.chars().count() as f32;
        assert_eq!(pieces("  key: short", 20.0, &ten), ["  key: short"]);
        let broken = pieces("  key: one two three", 10.0, &ten);
        assert_eq!(broken.concat(), "  key: one two three");
        assert!(broken.iter().all(|l| l.chars().count() <= 10), "{broken:?}");
        assert_eq!(pieces("abcdefghij", 4.0, &ten), ["abcd", "efgh", "ij"]);
        assert_eq!(round(0, -1, 4), 3);
    }
}
