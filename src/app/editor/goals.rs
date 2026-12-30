//! # The Goals page of a mission
//!
//! At the top left how the mission ends, at the top right the side objectives, and below what
//! each result and side objective brings. What the rows say and what a change does to the
//! mission is worked out by [`crate::content::mission_edit::goals`]; this module draws them
//! and holds what is open over the page ([`Popup`]).
//!
//! As on the [Waves page](super::waves), a frame has two calls: [`GoalsPage::page`] draws the
//! page, and [`GoalsPage::popup`], after everything else is drawn, whatever lies over it.

use super::condition::{Built, ConditionBox};
use super::groups::value_box;
use super::map::Ground;
use super::pick::{popup, Entry, Picked, Picker};
use super::textbox::{self, TextBox};
use crate::app::widgets::{contains, Input, ListView};
use crate::app::workshop::Drawer;
use crate::app::AppContext;
use crate::content::mission::Tier;
use crate::content::mission_edit::goals::{self, At, End, Known, Owner, Takes, Task, RESULTS, THEN};
use crate::content::mission_edit::{groups, Change, Doc, Library};
use crate::formats::yaml::Node;
use macroquad::prelude::draw_rectangle;

const ENDS: [f32; 4] = [40.0, 142.0, 600.0, 250.0];
const TASKS: [f32; 4] = [650.0, 142.0, 590.0, 250.0];
const BRINGS: [f32; 4] = [40.0, 398.0, 1200.0, 224.0];
/// The height of a row, and the size of its letters.
const LINE: f32 = 20.0;
const SIZE: f32 = 12.0;
/// How many side objectives, results with objectives, and reward lines fit.
const TASK_ROWS: usize = 3;
const OWNER_ROWS: usize = 8;
const REWARD_ROWS: usize = 7;
/// The action editor.
const EDIT: [f32; 4] = [340.0, 190.0, 600.0, 340.0];

/// A field of the chosen side objective.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Tier,
    Name,
    When,
    Keep,
    Hidden,
    About,
}

const FIELDS: [(Field, &str); 6] = [
    (Field::Tier, "Kind"),
    (Field::Name, "Name"),
    (Field::When, "Met once"),
    (Field::Keep, "Holds at end"),
    (Field::Hidden, "Hidden"),
    (Field::About, "About group"),
];

/// What a typed value or a condition is for: a row of *How it ends*, or the chosen side
/// objective.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Typed {
    End(End),
    /// The name when typed; one of the two conditions when built.
    Task,
}

/// The box in which one reward is put together.
struct Editing {
    /// The line that is changed; `None` adds one.
    at: Option<At>,
    /// The line the new one is put by.
    near: Option<At>,
    /// The action (empty: the weight of a lot's choice).
    kind: &'static str,
    values: Vec<String>,
    /// The value being typed.
    typing: Option<(usize, TextBox)>,
    /// The list open over the box: for the kind (`None`) or a value.
    pick: Option<(Option<usize>, Picker)>,
    error: String,
}

/// A list of rewards after a button, and the line to choose in it.
type Edited = (Vec<Node>, Option<At>);

/// What lies over the page.
enum Popup {
    Condition(Typed, Field, Box<ConditionBox>),
    Then(Picker),
    Tier(Picker),
    About(Picker),
    Reward(Box<Editing>),
}

/// The state of the page.
#[derive(Default)]
pub(super) struct GoalsPage {
    /// The chosen side objective.
    task: usize,
    tasks: ListView,
    /// Whose rewards are shown, by its place in the list of results and objectives.
    owner: usize,
    owners: ListView,
    /// The chosen reward line.
    line: usize,
    rewards: ListView,
    typing: Option<(Typed, TextBox)>,
    popup: Option<Popup>,
    /// The popup was opened in this frame: the press that opened it is not for it.
    fresh: bool,
    /// The pack's names, gathered once.
    known: Option<Known>,
}

/// Makes `changes` as one step, or says why not.
fn apply(doc: &mut Doc, library: &Library, changes: Result<Vec<Change>, String>, message: &mut String) {
    match changes {
        Ok(c) => {
            doc.set_all(library, &c);
            message.clear();
        }
        Err(e) => *message = e,
    }
}

/// The owners of rewards: the five results, then the side objectives.
fn owners(tasks: &[Task]) -> Vec<(Owner, String)> {
    let results = RESULTS.iter().enumerate().map(|(k, (_, name))| (Owner::Result(k), name.to_string()));
    let own = tasks.iter().enumerate();
    results.chain(own.map(|(i, t)| (Owner::Task(t.tier, t.id.clone()), format!("objective {}", i + 1)))).collect()
}

/// What a side objective is called: its text, or else its id.
fn task_name(doc: &Doc, library: &Library, task: &Task) -> String {
    let words = doc.text(library, &[goals::tier_key(task.tier), &task.id, "text"]).words;
    if words.is_empty() {
        task.id.replace('_', " ")
    } else {
        words
    }
}

/// Where the rows of a list start, and one row's rectangle.
fn row_at(panel_x: f32, width: f32, top: f32, i: usize) -> [f32; 4] {
    [panel_x, top + i as f32 * LINE, width, LINE]
}

/// A list's rows: which row was chosen in this frame. The highlight is drawn here, the words
/// by the caller.
fn rows(
    ctx: &AppContext,
    d: &Drawer,
    view: &mut ListView,
    selected: usize,
    (n, visible): (usize, usize),
    [x, top, width]: [f32; 3],
) -> Option<usize> {
    view.selected = selected;
    view.fit(n, visible);
    let area = d.rect([x, top, width, visible as f32 * LINE]);
    if d.input.wheel != 0.0 && contains(area, d.input.mouse) {
        view.scroll(if d.input.wheel > 0.0 { -1 } else { 1 }, n, visible);
    }
    let first = view.first;
    let mut chosen = None;
    for k in (first..n).take(visible) {
        let r = row_at(x, width, top, k - first);
        let more = [k == first && k > 0, k + 1 == first + visible && k + 1 < n];
        // (The keyboard's focus selects the row it comes to.)
        if ctx.ui.focus.row(d.rect(r), selected == k, more) || d.input.clicked_in(d.rect(r)) {
            chosen = Some(k);
        }
        if chosen.unwrap_or(selected) == k {
            let [x, y, w, h] = d.rect(r);
            draw_rectangle(x, y, w, h, ctx.ui.colour("highlight"));
        }
    }
    chosen
}

/// The value box of row `i` of *How it ends*.
fn end_box(i: usize) -> [f32; 4] {
    [ENDS[0] + 128.0, ENDS[1] + 36.0 + i as f32 * LINE + 1.0, ENDS[2] - 144.0, LINE - 2.0]
}

/// The value box of field `i` of the chosen side objective.
fn field_box(i: usize) -> [f32; 4] {
    [TASKS[0] + 118.0, 234.0 + i as f32 * 19.0, TASKS[2] - 134.0, 17.0]
}

impl GoalsPage {
    /// Something lies over the page.
    pub(super) fn modal(&self) -> bool {
        self.popup.is_some()
    }

    pub(super) fn typing(&self) -> bool {
        self.typing.is_some()
            || match &self.popup {
                Some(Popup::Condition(_, _, c)) => c.typing(),
                Some(Popup::Reward(e)) => e.typing.is_some(),
                _ => false,
            }
    }

    fn open(&mut self, popup: Popup) {
        textbox::drain();
        self.popup = Some(popup);
        self.fresh = true;
    }

    /// The page itself.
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
        let known = self.known.take().unwrap_or_else(|| Known::from(ground.rules()));
        // What was typed takes effect before anything else is pressed.
        self.commit(d, doc, library, message);
        self.ends(ctx, d, doc, library, ground);
        self.tasks_panel(ctx, d, doc, library, ground, message);
        self.brings(ctx, d, doc, library, &known, message);
        self.draw_typed(d, doc, library);
        self.known = Some(known);
        d.input = input;
    }

    /// Where the box of what is typed stands.
    fn typed_at(what: Typed) -> [f32; 4] {
        let v = match what {
            Typed::End(end) => end_box(End::ALL.iter().position(|e| *e == end).unwrap_or(0)),
            Typed::Task => field_box(1),
        };
        [v[0], v[1] - 6.0, v[2], 30.0]
    }

    fn commit(&mut self, d: &Drawer, doc: &mut Doc, library: &Library, message: &mut String) {
        let Some((what, mut typed)) = self.typing.take() else { return };
        let act = typed.keys(false);
        let place = Self::typed_at(what);
        if act == textbox::Act::Cancel {
            return;
        }
        if act != textbox::Act::Commit && !(d.input.clicked && !d.input.clicked_in(d.rect(place))) {
            self.typing = Some((what, typed));
            return;
        }
        let text = typed.text();
        let mission = doc.effective(library);
        match what {
            Typed::End(End::Goals) => doc.set_text(library, &["orders"], text.trim()),
            Typed::End(end) => match goals::set_end(&mission, end, &text) {
                Ok(c) => apply(doc, library, Ok(c), message),
                Err(e) => {
                    *message = e;
                    self.typing = Some((what, typed));
                }
            },
            Typed::Task => {
                let Some(task) = goals::tasks(&mission).into_iter().nth(self.task) else { return };
                let tier = goals::tier_key(task.tier);
                let words = text.trim();
                if words != task_name(doc, library, &task) {
                    // A one-line entry is written out first; both are one step.
                    let written = goals::set_task(&mission, task.tier, &task.id, "when", None);
                    let short = written.first().is_some_and(|(p, _)| p.len() == 2);
                    doc.together(|doc| {
                        if short {
                            let when = Node::text(&task.when, 0);
                            let c = goals::set_task(&mission, task.tier, &task.id, "when", Some(when));
                            doc.set_all(library, &c);
                        }
                        doc.set_text(library, &[tier, &task.id, "text"], words);
                    });
                }
            }
        }
    }

    fn draw_typed(&mut self, d: &Drawer, doc: &Doc, library: &Library) {
        // (An undo may have taken the objective away.)
        if matches!(self.typing, Some((Typed::Task, _))) && goals::tasks(&doc.effective(library)).len() <= self.task {
            self.typing = None;
        }
        let Some((what, typed)) = &mut self.typing else { return };
        let place = Self::typed_at(*what);
        let [x, y, w, h] = d.rect(place);
        draw_rectangle(x, y, w, h, macroquad::prelude::BLACK);
        typed.draw(d, place);
    }

    fn type_in(&mut self, what: Typed, now: &str) {
        textbox::drain();
        self.typing = Some((what, TextBox::new(now)));
    }

    fn condition(&mut self, ground: &Ground, mission: &Node, what: Typed, field: Field, title: &str, now: &str) {
        let levels = ground.rules().difficulty_levels.clone();
        let boxed = ConditionBox::new(title, now, groups::names(mission), levels);
        self.open(Popup::Condition(what, field, Box::new(boxed)));
    }

    /// *How it ends*.
    fn ends(&mut self, ctx: &AppContext, d: &Drawer, doc: &Doc, library: &Library, ground: &Ground) {
        d.panel(ENDS);
        d.text("How it ends", ENDS[0] + 24.0, ENDS[1] + 24.0, 16.0, "accent");
        let mission = doc.effective(library);
        d.group();
        let mut help = None;
        let mut pressed = None;
        for (i, end) in End::ALL.into_iter().enumerate() {
            let v = end_box(i);
            d.text(end.label(), ENDS[0] + 16.0, v[1] + 13.0, SIZE, "dim");
            let written = goals::value(&mission, end);
            let shown = match (&written, end) {
                (_, End::Goals) => doc.text(library, &["orders"]).words,
                (Some(t), _) => t.clone(),
                (None, _) => "per difficulty level: change it in the file".into(),
            };
            let empty = shown.is_empty();
            let shown = match (empty, end) {
                (false, _) => shown,
                (true, End::Limit) => "none".into(),
                (true, End::Then) => "draw".into(),
                (true, End::Goals) => "not said".into(),
                (true, _) => "never".into(),
            };
            let locked = written.is_none() && end != End::Goals;
            if value_box(ctx, d, v, &shown, empty, locked) && self.typing.is_none() {
                pressed = Some((end, if empty { String::new() } else { shown }));
            }
            if contains(d.rect([ENDS[0], v[1], ENDS[2], LINE]), d.input.mouse) {
                help = Some(end.help());
            }
        }
        let y = ENDS[1] + 36.0 + 8.0 * LINE + 14.0;
        let wide = ENDS[2] - 32.0;
        match goals::warning(&mission) {
            Some(warning) => d.text(&d.cut(warning, wide, SIZE), ENDS[0] + 16.0, y, SIZE, "accent"),
            None => d.text("", ENDS[0] + 16.0, y, SIZE, "dim"),
        }
        let help = help.unwrap_or("Secured: won, while the battle goes on until the player leaves.");
        d.text(&d.cut(help, wide, 11.0), ENDS[0] + 16.0, y + 18.0, 11.0, "dim");
        let Some((end, now)) = pressed else { return };
        if end.is_condition() {
            let field = Field::When;
            self.condition(ground, &mission, Typed::End(end), field, end.label(), &now);
        } else if end == End::Then {
            let words = THEN.map(String::from);
            self.open(Popup::Then(Picker::one("The result when the time runs out", &words, &now)));
        } else {
            self.type_in(Typed::End(end), &now);
        }
    }

    /// The side objectives and the chosen one's fields.
    fn tasks_panel(
        &mut self,
        ctx: &AppContext,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        ground: &Ground,
        message: &mut String,
    ) {
        d.panel(TASKS);
        d.text("Side objectives", TASKS[0] + 24.0, TASKS[1] + 24.0, 16.0, "accent");
        let mission = doc.effective(library);
        let all = goals::tasks(&mission);
        self.task = self.task.min(all.len().saturating_sub(1));
        let x = TASKS[0] + 10.0;
        d.group();
        let top = 170.0;
        let size = (all.len(), TASK_ROWS);
        if let Some(k) = rows(ctx, d, &mut self.tasks, self.task, size, [x, top, TASKS[2] - 20.0]) {
            self.task = k;
            // Its rewards are shown below.
            self.owner = RESULTS.len() + k;
            self.line = 0;
        }
        for (k, t) in all.iter().enumerate().skip(self.tasks.first).take(TASK_ROWS) {
            let y = top + (k - self.tasks.first) as f32 * LINE + 14.0;
            let kind = if t.hidden { "hidden" } else { goals::tier_key(t.tier) };
            d.text(&format!("{} {kind}", k + 1), x + 8.0, y, SIZE, if t.hidden { "dim" } else { "text" });
            d.text(&d.cut(&task_name(doc, library, t), 430.0, SIZE), x + 108.0, y, SIZE, "text");
        }
        if all.is_empty() {
            d.text("None. A side objective is not needed to win.", x + 8.0, top + 14.0, SIZE, "dim");
        }
        let chosen = all.get(self.task).cloned();
        let mut pressed = None;
        d.group();
        if let Some(t) = &chosen {
            for (i, (field, label)) in FIELDS.into_iter().enumerate() {
                let v = field_box(i);
                d.text(label, TASKS[0] + 16.0, v[1] + 12.0, SIZE, "dim");
                let (value, empty) = match field {
                    Field::Tier => (goals::tier_key(t.tier).to_string(), false),
                    Field::Name => (task_name(doc, library, t), t.text.is_empty()),
                    Field::When => (t.when.clone(), t.when.is_empty()),
                    Field::Keep => (t.keep.clone(), t.keep.is_empty()),
                    Field::Hidden => (if t.hidden { "yes" } else { "no" }.to_string(), false),
                    Field::About => (t.about.clone(), t.about.is_empty()),
                };
                let shown = match field {
                    Field::When | Field::Keep if empty => "-".to_string(),
                    Field::About if empty => "no group".to_string(),
                    _ => value.clone(),
                };
                if value_box(ctx, d, v, &shown, empty, !t.plain) && self.typing.is_none() {
                    pressed = Some((field, value));
                }
            }
        }
        let y = 356.0;
        d.group();
        if d.button([x + 6.0, y, 130.0, 22.0], "Add objective", true) {
            match goals::new_task(&mission, Tier::Secondary) {
                Ok((changes, id)) => {
                    apply(doc, library, Ok(changes), message);
                    let now = goals::tasks(&doc.effective(library));
                    self.task = now.iter().position(|t| t.id == id).unwrap_or(0);
                    self.tasks.step(self.task as isize - self.tasks.selected as isize, now.len(), TASK_ROWS);
                    self.owner = RESULTS.len() + self.task;
                }
                Err(e) => *message = e,
            }
        }
        if d.button([x + 142.0, y, 90.0, 22.0], "Remove", chosen.is_some()) {
            if let Some(t) = &chosen {
                apply(doc, library, Ok(goals::remove_task(t)), message);
                self.typing = None;
            }
        }
        for (label, down, bx) in [("Up", false, 238.0), ("Down", true, 314.0)] {
            if d.button([x + bx, y, 70.0, 22.0], label, chosen.is_some()) {
                let Some(t) = &chosen else { continue };
                let Some(changes) = goals::shift_task(&mission, t, down) else { continue };
                // The order of a base's objectives is the base's own.
                let tried = goals::tasks(&doc.tried(library, &changes));
                if tried == all {
                    *message = "The order of these comes from the campaign's mission and cannot be changed here".into();
                    continue;
                }
                apply(doc, library, Ok(changes), message);
                self.task = tried.iter().position(|x| x.id == t.id && x.tier == t.tier).unwrap_or(self.task);
                self.owner = RESULTS.len() + self.task;
            }
        }
        let (Some((field, now)), Some(t)) = (pressed, chosen) else { return };
        match field {
            Field::Tier => {
                let words = ["secondary", "tertiary"].map(String::from);
                self.open(Popup::Tier(Picker::one("A bonus, or for the intelligence service", &words, &now)));
            }
            Field::Name => self.type_in(Typed::Task, &now),
            Field::When => {
                self.condition(ground, &mission, Typed::Task, field, "Met once this has held", &now);
            }
            Field::Keep => {
                let title = "Met if this holds when the battle is won";
                self.condition(ground, &mission, Typed::Task, field, title, &now);
            }
            Field::Hidden => apply(doc, library, Ok(goals::set_hidden(&mission, &t, !t.hidden)), message),
            Field::About => {
                let mut words = vec!["no group".to_string()];
                words.extend(goals::roles(&mission));
                self.open(Popup::About(Picker::one("Dropped when the campaign sends none of", &words, &now)));
            }
        }
    }

    /// *What it brings*.
    fn brings(
        &mut self,
        ctx: &AppContext,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        known: &Known,
        message: &mut String,
    ) {
        d.panel(BRINGS);
        d.text("What it brings", BRINGS[0] + 24.0, BRINGS[1] + 24.0, 16.0, "accent");
        let mission = doc.effective(library);
        let all = goals::tasks(&mission);
        let owners = owners(&all);
        self.owner = self.owner.min(owners.len() - 1);
        let top = BRINGS[1] + 36.0;
        d.group();
        let size = (owners.len(), OWNER_ROWS);
        if let Some(k) = rows(ctx, d, &mut self.owners, self.owner, size, [50.0, top, 480.0]) {
            if k != self.owner {
                (self.owner, self.line) = (k, 0);
                self.rewards = ListView::default();
            }
        }
        for (k, (owner, name)) in owners.iter().enumerate().skip(self.owners.first).take(OWNER_ROWS) {
            let y = top + (k - self.owners.first) as f32 * LINE + 14.0;
            d.text(name, 58.0, y, SIZE, if matches!(owner, Owner::Task(..)) { "accent" } else { "text" });
            let said = match goals::list(&mission, owner) {
                Some(items) => goals::summary(&items, known),
                None => "(written in another form)".into(),
            };
            d.text(&d.cut(&said, 390.0, SIZE), 140.0, y, SIZE, "text");
        }
        let (owner, name) = owners[self.owner].clone();
        let items = goals::list(&mission, &owner);
        let lines = items.as_deref().map(|l| goals::lines(l, known)).unwrap_or_default();
        self.line = self.line.min(lines.len().saturating_sub(1));
        d.group();
        let size = (lines.len(), REWARD_ROWS);
        if let Some(k) = rows(ctx, d, &mut self.rewards, self.line, size, [550.0, top, 678.0]) {
            self.line = k;
        }
        // Where the list is longer than its room, say which part is shown.
        let part = match lines.len() > REWARD_ROWS {
            true => {
                let first = self.rewards.first;
                format!(" (lines {}-{} of {})", first + 1, first + REWARD_ROWS, lines.len())
            }
            false => String::new(),
        };
        d.text(&format!("Of {name}{part}:"), 560.0, BRINGS[1] + 24.0, SIZE, "dim");
        for (k, line) in lines.iter().enumerate().skip(self.rewards.first).take(REWARD_ROWS) {
            let y = top + (k - self.rewards.first) as f32 * LINE + 14.0;
            // The leading spaces of a lot's lines are turned into room on the left.
            let indent = (line.words.len() - line.words.trim_start().len()) as f32 * 5.0;
            let words = d.cut(line.words.trim_start(), 650.0 - indent, SIZE);
            d.text(&words, 558.0 + indent, y, SIZE, "text");
        }
        if lines.is_empty() {
            let why = if items.is_some() {
                "Nothing. None is needed."
            } else {
                "Written in another form: change it in the file."
            };
            d.text(why, 558.0, top + 14.0, SIZE, "dim");
        }
        let chosen = lines.get(self.line).cloned();
        let at = chosen.as_ref().map(|l| l.at);
        let y = BRINGS[1] + BRINGS[3] - 36.0;
        d.group();
        let open = items.is_some();
        if d.button([550.0, y, 90.0, 22.0], "Add", open) {
            self.edit_new(at, known);
        }
        if d.button([646.0, y, 90.0, 22.0], "Change", chosen.as_ref().is_some_and(|l| l.editable)) {
            if let (Some(items), Some(at)) = (&items, at) {
                self.edit_line(items, at);
            }
        }
        let mut edited: Option<Result<Edited, String>> = None;
        if d.button([742.0, y, 90.0, 22.0], "Remove", at.is_some()) {
            if let (Some(items), Some(at)) = (&items, at) {
                edited = Some(goals::remove(items, at).map(|l| (l, None)));
            }
        }
        for (label, down, x) in [("Up", false, 838.0), ("Down", true, 914.0)] {
            if d.button([x, y, 70.0, 22.0], label, at.is_some()) {
                if let (Some(items), Some(at)) = (&items, at) {
                    edited = goals::shift(items, at, down).map(|(l, a)| Ok((l, Some(a))));
                }
            }
        }
        // A choice is added to the lot the chosen line belongs to.
        let in_lot = at.is_some_and(|a| match a {
            At::Action(i) => lines.iter().any(|l| matches!(l.at, At::Choice(k, _) if k == i)),
            _ => true,
        });
        if d.button([990.0, y, 140.0, 22.0], "Add a choice", in_lot) {
            if let (Some(items), Some(at)) = (&items, at) {
                edited = Some(goals::add_choice(items, at).map(|(l, a)| (l, Some(a))));
            }
        }
        match edited {
            Some(Ok((list, to))) => {
                apply(doc, library, Ok(goals::write(&mission, &owner, list)), message);
                if let Some(to) = to {
                    self.show_line(doc, library, &owner, to, known);
                }
            }
            Some(Err(e)) => *message = e,
            None => {}
        }
    }

    /// Chooses the line at `at` and scrolls to it.
    fn show_line(&mut self, doc: &Doc, library: &Library, owner: &Owner, at: At, known: &Known) {
        let Some(items) = goals::list(&doc.effective(library), owner) else { return };
        let lines = goals::lines(&items, known);
        let Some(k) = lines.iter().position(|l| l.at == at) else { return };
        self.line = k;
        self.rewards.selected = self.rewards.selected.min(lines.len().saturating_sub(1));
        self.rewards.step(k as isize - self.rewards.selected as isize, lines.len(), REWARD_ROWS);
    }

    fn editor(at: Option<At>, near: Option<At>, kind: &'static str, values: Vec<String>) -> Popup {
        Popup::Reward(Box::new(Editing { at, near, kind, values, typing: None, pick: None, error: String::new() }))
    }

    fn edit_new(&mut self, near: Option<At>, known: &Known) {
        self.open(Self::editor(None, near, "money", goals::blank("money", known)));
    }

    fn edit_line(&mut self, items: &[Node], at: At) {
        let Some(now) = goals::call(items, at) else { return };
        if matches!(at, At::Choice(..)) {
            self.open(Self::editor(Some(at), None, "", vec![now]));
        } else if let Some((r, values)) = goals::split(&now) {
            self.open(Self::editor(Some(at), None, r.name, values));
        }
    }

    /// Whatever lies over the page; drawn after everything else.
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
        let mission = doc.effective(library);
        let task = goals::tasks(&mission).into_iter().nth(self.task);
        // What stays open is put back.
        self.popup = match open {
            Popup::Condition(what, field, mut boxed) => match boxed.frame(ctx, d) {
                Built::Open => Some(Popup::Condition(what, field, boxed)),
                Built::Cancel => None,
                Built::Done(text) => {
                    let changes = match (what, &task) {
                        (Typed::End(end), _) => goals::set_end(&mission, end, &text),
                        (Typed::Task, Some(t)) => {
                            let key = if field == Field::When { "when" } else { "keep" };
                            goals::set_condition(&mission, t, key, &text)
                        }
                        (Typed::Task, None) => Ok(Vec::new()),
                    };
                    apply(doc, library, changes, message);
                    None
                }
            },
            Popup::Then(mut picker) => match picker.frame(ctx, d) {
                Picked::Open => Some(Popup::Then(picker)),
                Picked::Cancel => None,
                Picked::Done(words) => {
                    if let Some(word) = words.first() {
                        apply(doc, library, goals::set_end(&mission, End::Then, word), message);
                    }
                    None
                }
            },
            Popup::Tier(mut picker) => match picker.frame(ctx, d) {
                Picked::Open => Some(Popup::Tier(picker)),
                Picked::Cancel => None,
                Picked::Done(words) => {
                    if let Some(t) = &task {
                        let tier = if words.first().is_some_and(|w| w == "tertiary") {
                            Tier::Tertiary
                        } else {
                            Tier::Secondary
                        };
                        apply(doc, library, goals::set_tier(&mission, t, tier), message);
                        let now = goals::tasks(&doc.effective(library));
                        self.task = now.iter().position(|x| x.id == t.id && x.tier == tier).unwrap_or(0);
                        self.owner = RESULTS.len() + self.task;
                    }
                    None
                }
            },
            Popup::About(mut picker) => match picker.frame(ctx, d) {
                Picked::Open => Some(Popup::About(picker)),
                Picked::Cancel => None,
                Picked::Done(words) => {
                    if let (Some(t), Some(word)) = (&task, words.first()) {
                        let role = if word == "no group" { "" } else { word };
                        apply(doc, library, Ok(goals::set_about(&mission, t, role)), message);
                    }
                    None
                }
            },
            Popup::Reward(mut editing) => {
                let known = self.known.take().unwrap_or_else(|| Known::from(ground.rules()));
                let open = self.reward_box(ctx, d, doc, library, &known, &mut editing, message);
                self.known = Some(known);
                open.then_some(Popup::Reward(editing))
            }
        };
        d.input = input;
    }

    /// The box a reward is put together in. Returns whether it stays open.
    #[allow(clippy::too_many_arguments)]
    fn reward_box(
        &mut self,
        ctx: &AppContext,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        known: &Known,
        e: &mut Editing,
        message: &mut String,
    ) -> bool {
        // A list open over the box has the screen to itself.
        if let Some((which, mut picker)) = e.pick.take() {
            match picker.frame(ctx, d) {
                Picked::Open => e.pick = Some((which, picker)),
                Picked::Cancel => {}
                Picked::Done(words) => {
                    let word = words.first().cloned().unwrap_or_default();
                    match which {
                        None => {
                            if let Some(r) = goals::REWARDS.iter().find(|r| r.label == word) {
                                e.kind = r.name;
                                e.values = goals::blank(r.name, known);
                                e.error.clear();
                            }
                        }
                        Some(i) => {
                            if let Some(v) = e.values.get_mut(i) {
                                *v = word;
                            }
                        }
                    }
                }
            }
            return true;
        }
        let weight = e.kind.is_empty();
        let title = match (weight, e.at) {
            (true, _) => "The weight of this choice",
            (false, Some(_)) => "Change a reward",
            (false, None) => "Add a reward",
        };
        ctx.ui.focus.layer("editor-reward");
        popup(d, EDIT, title);
        // What is typed is taken before a button acts.
        let mut escape = d.input.escape;
        if let Some((i, mut typed)) = e.typing.take() {
            let act = typed.keys(false);
            let place = d.rect(value_at(i));
            escape = false;
            if act == textbox::Act::Commit || d.input.clicked && !d.input.clicked_in(place) {
                if let Some(v) = e.values.get_mut(i) {
                    *v = typed.text().trim().to_string();
                }
            } else if act != textbox::Act::Cancel {
                e.typing = Some((i, typed));
            }
        }
        d.group();
        let info = goals::reward(e.kind);
        let mut top = EDIT[1] + 60.0;
        if let Some(r) = info {
            d.text("What", EDIT[0] + 24.0, top + 16.0, 13.0, "dim");
            if value_box(ctx, d, [EDIT[0] + 150.0, top, 420.0, 22.0], r.label, false, false) && e.typing.is_none() {
                let in_lot = matches!(e.at.or(e.near), Some(At::Sub(..) | At::Choice(..)));
                let entries = goals::kinds(in_lot)
                    .into_iter()
                    .map(|k| Entry { value: k.label.to_string(), help: k.help().to_string() })
                    .collect();
                e.pick = Some((None, Picker::described("What is given", entries, r.label)));
                textbox::drain();
            }
            d.text(&d.cut(r.help(), EDIT[2] - 48.0, 12.0), EDIT[0] + 24.0, top + 46.0, 12.0, "dim");
            top += 68.0;
        }
        let weight_row = [("Weight", Takes::Number, "1")];
        let fields: &[(&str, Takes, &str)] = info.map_or(&weight_row, |r| r.values);
        for (i, (label, takes, _)) in fields.iter().enumerate() {
            let v = value_at(i);
            d.text(label, EDIT[0] + 24.0, top.max(v[1]) + 16.0, 13.0, "dim");
            let value = e.values.get(i).cloned().unwrap_or_default();
            let names = match takes {
                Takes::Name(of) => known.list(*of),
                _ => &[],
            };
            if e.typing.as_ref().is_some_and(|(at, _)| *at == i) {
                continue;
            }
            // A name the pack knows is picked; anything else is typed.
            let wide = if names.is_empty() { v[2] } else { v[2] - 70.0 };
            let shown = if value.is_empty() { "not chosen" } else { value.as_str() };
            let pressed = value_box(ctx, d, [v[0], v[1], wide, v[3]], shown, value.is_empty(), false);
            let type_it = !names.is_empty() && d.button([v[0] + wide + 6.0, v[1], 64.0, v[3]], "Type", true);
            if e.typing.is_some() {
                continue;
            }
            if pressed && !names.is_empty() {
                let entries = names.iter().map(|(id, name)| Entry { value: id.clone(), help: name.clone() }).collect();
                e.pick = Some((Some(i), Picker::described(label, entries, &value)));
                textbox::drain();
            } else if pressed || type_it {
                textbox::drain();
                e.typing = Some((i, TextBox::new(&value)));
            }
        }
        if let Some((i, typed)) = &mut e.typing {
            typed.draw(d, value_at(*i));
        }
        d.text(&d.cut(&e.error, EDIT[2] - 48.0, 12.0), EDIT[0] + 24.0, EDIT[1] + 280.0, 12.0, "accent");
        d.group();
        let ok = d.button([EDIT[0] + 24.0, EDIT[1] + 292.0, 170.0, 34.0], "OK", e.typing.is_none());
        let cancel = d.button([EDIT[0] + 204.0, EDIT[1] + 292.0, 170.0, 34.0], "Cancel", true) || escape;
        if cancel {
            return false;
        }
        if !ok {
            return true;
        }
        let mission = doc.effective(library);
        let Some((owner, _)) = owners(&goals::tasks(&mission)).into_iter().nth(self.owner) else { return false };
        let Some(items) = goals::list(&mission, &owner) else { return false };
        // A lot that is only being changed in kind keeps nothing of the old values.
        let text =
            if weight { Ok(e.values.first().cloned().unwrap_or_default()) } else { goals::compose(e.kind, &e.values) };
        let edited = text.and_then(|text| match e.at {
            Some(at) => goals::replace(&items, at, &text).map(|l| (l, at)),
            None => goals::add(&items, e.near, &text),
        });
        match edited {
            Ok((list, at)) => {
                apply(doc, library, Ok(goals::write(&mission, &owner, list)), message);
                self.show_line(doc, library, &owner, at, known);
                false
            }
            Err(error) => {
                e.error = error;
                true
            }
        }
    }
}

/// The value box of value `i` in the action editor.
fn value_at(i: usize) -> [f32; 4] {
    [EDIT[0] + 150.0, EDIT[1] + 140.0 + i as f32 * 34.0, 420.0, 26.0]
}
