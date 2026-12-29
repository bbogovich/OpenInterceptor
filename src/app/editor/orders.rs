//! # The Orders page of a mission
//!
//! The groups and waves at the left; at the right the chosen one's orders, line by line, and
//! under them the chosen line: which order it is and how it is carried out. What the lines
//! are, what may be chosen and what a change writes is worked out by
//! [`crate::content::mission_edit::orders`]; this module draws them and holds what is open
//! over the page ([`Popup`]).
//!
//! Like the [Groups page](super::groups) a frame has two calls: [`OrdersPage::page`] draws
//! the page, and [`OrdersPage::popup`], after everything else is drawn, whatever lies over
//! it. While something lies over the page ([`OrdersPage::modal`]) nothing under it takes the
//! mouse or keys.

use super::condition::{Built, ConditionBox};
use super::map::Ground;
use super::pick::{popup, Picked, Picker};
use super::textbox::{self, TextBox};
use crate::app::widgets::{Input, ListView};
use crate::app::workshop::Drawer;
use crate::app::AppContext;
use crate::content::mission_edit::orders::{self, Group, Setting, Subject};
use crate::content::mission_edit::{groups, Doc, Library};
use crate::content::orders::words::Line;
use crate::content::orders::Order;
use crate::content::rules::Ruleset;
use crate::formats::yaml::Node;
use macroquad::prelude::draw_rectangle;

const LIST: [f32; 4] = [40.0, 142.0, 232.0, 300.0];
const LINES: [f32; 4] = [282.0, 142.0, 958.0, 242.0];
const ORDERS: [f32; 4] = [282.0, 392.0, 478.0, 224.0];
const HOW: [f32; 4] = [770.0, 392.0, 470.0, 224.0];
/// Where the columns of the lines begin, and how wide each is.
const COLUMNS: [(&str, f32, f32); 4] =
    [("When", 300.0, 330.0), ("Order", 640.0, 150.0), ("About", 800.0, 160.0), ("How", 970.0, 256.0)];
/// The height of a row of the lines and of the settings, and the size of their letters.
const ROW: f32 = 22.0;
const LINE: f32 = 20.0;
const SIZE: f32 = 12.0;
/// How many lines are shown at once.
const SHOWN: usize = 7;
/// The word in a list that stands for "not written".
const NONE: &str = "(none)";

/// What a list that is open fills in.
#[derive(Clone, Copy)]
enum Fills {
    Of,
    To,
    Behaviour,
}

/// What lies over the page.
enum Popup {
    /// A choice for line `.1`, which is filled into the line as it would become.
    Choose(Fills, usize, Box<Line>, Picker),
    /// The condition of line `k`, or with `None` of a new one.
    Condition(Option<usize>, Box<ConditionBox>),
    /// The first change of a group written the old way: these lines, then this one chosen.
    Confirm(Vec<Line>, usize),
}

/// A setting of the chosen line, as the right panel lists it.
#[derive(Clone, PartialEq)]
enum Field {
    When,
    Of,
    To,
    Behaviour,
    Setting(Setting),
}

/// The state of the page.
#[derive(Default)]
pub(super) struct OrdersPage {
    selected: Option<Subject>,
    list: ListView,
    /// The chosen line, and the first one shown.
    line: usize,
    first: usize,
    /// A setting being typed in its row.
    typing: Option<(Setting, TextBox)>,
    popup: Option<Popup>,
    /// The popup was opened in this frame: the press that opened it is not for it.
    fresh: bool,
}

/// The name of a group or wave in the list.
fn name(subject: &Subject, group: &Group) -> String {
    match subject {
        Subject::Role(r) => r.clone(),
        Subject::Wave(k) => format!("wave {}: {}", k + 1, group.role),
    }
}

/// The label of an order's button: short enough to fit it.
fn label(order: Order) -> &'static str {
    match order {
        Order::StealCargo => "Steal cargo",
        Order::Return => "Go home",
        Order::LayMines => "Mine",
        other => other.label(),
    }
}

/// What a line is about, on one line.
fn about(line: &Line) -> String {
    match line.of.is_empty() {
        true => "-".into(),
        false => line.of.join(", "),
    }
}

/// What is said below the list about the chosen group.
fn notes(mission: &Node, group: &Group) -> String {
    let mut out = Vec::new();
    if let Some(why) = &group.locked {
        out.push(why.clone());
    }
    if group.follows {
        out.push("This wave follows its group's orders. A change here gives it orders of its own.".into());
    }
    if group.old_style && group.locked.is_none() {
        out.push(
            "Written with goal:, change: or behaviour:. The first change rewrites them as orders:, which does not \
             fly quite the same."
                .into(),
        );
    }
    if let Some(path) = &group.path {
        out.push(format!(
            "Path: {path}. A Travel line about nobody and with no place flies it; other lines do what they say. It \
             is kept."
        ));
    }
    if let Some(b) = &group.behaviour {
        out.push(format!("The group's behaviour {b} flies the lines it can."));
    }
    let overlays = groups::overlays(mission, &group.role);
    if !overlays.is_empty() {
        out.push(format!("Also changed by {} (not shown here).", overlays.join(", ")));
    }
    out.join("\n")
}

impl OrdersPage {
    /// Something lies over the page.
    pub(super) fn modal(&self) -> bool {
        self.popup.is_some()
    }

    pub(super) fn typing(&self) -> bool {
        self.typing.is_some() || matches!(&self.popup, Some(Popup::Condition(_, c)) if c.typing())
    }

    /// Chooses the orders of the group `role` (the Groups page's way here).
    pub(super) fn show(&mut self, role: &str) {
        self.selected = Some(Subject::Role(role.to_string()));
        (self.line, self.first, self.typing) = (0, 0, None);
    }

    fn open(&mut self, popup: Popup) {
        textbox::drain();
        self.popup = Some(popup);
        self.fresh = true;
    }

    /// The group or wave that is chosen, as the mission has it now.
    fn chosen(&self, rules: &Ruleset, mission: &Node) -> Option<Group> {
        orders::group(rules, mission, self.selected.as_ref()?)
    }

    /// Writes `lines` as one step and chooses line `then`, or says why not.
    fn write(
        &mut self,
        doc: &mut Doc,
        library: &Library,
        rules: &Ruleset,
        lines: &[Line],
        then: usize,
        message: &mut String,
    ) {
        let mission = doc.effective(library);
        let Some(group) = self.chosen(rules, &mission) else { return };
        match orders::changes(rules, &mission, &group, lines) {
            Ok(changes) => {
                doc.set_all(library, &changes);
                self.line = then;
                message.clear();
            }
            Err(e) => *message = e,
        }
    }

    /// As [`OrdersPage::write`], but the first change of an old-style group is asked about
    /// first, and lines that say what they said are not written.
    fn commit(
        &mut self,
        doc: &mut Doc,
        library: &Library,
        rules: &Ruleset,
        lines: Vec<Line>,
        then: usize,
        message: &mut String,
    ) {
        let mission = doc.effective(library);
        let Some(group) = self.chosen(rules, &mission) else { return };
        if lines == group.lines {
            self.line = then;
            return;
        }
        // (A refusal is said at once, not after the question.)
        match orders::changes(rules, &mission, &group, &lines) {
            Ok(_) if group.old_style => self.open(Popup::Confirm(lines, then)),
            _ => self.write(doc, library, rules, &lines, then, message),
        }
    }

    /// Line `k` is to become `line`.
    #[allow(clippy::too_many_arguments)]
    fn replace(
        &mut self,
        doc: &mut Doc,
        library: &Library,
        rules: &Ruleset,
        k: usize,
        line: Line,
        message: &mut String,
    ) {
        let mission = doc.effective(library);
        let Some(mut group) = self.chosen(rules, &mission) else { return };
        if let Some(at) = group.lines.get_mut(k) {
            *at = line;
            self.commit(doc, library, rules, group.lines, k, message);
        }
    }

    /// Opens the list that fills `what` into line `k`, which is to become `line`.
    fn choose(&mut self, rules: &Ruleset, mission: &Node, what: Fills, k: usize, line: Line) {
        let mut roles = groups::names(mission);
        if mission.get("passenger").is_some() {
            roles.push("passenger".into());
        }
        let picker = match what {
            Fills::Of => Picker::several("Which groups is it about?", &roles, line.of.clone()),
            Fills::To => {
                let words: Vec<String> = [NONE.to_string()].into_iter().chain(roles).collect();
                let title = match line.order {
                    Order::Return => "Into whose hangar?",
                    _ => "Bring the catch to whom?",
                };
                Picker::one(title, &words, line.to.as_deref().unwrap_or(NONE))
            }
            Fills::Behaviour => {
                let mut words = orders::behaviours(rules, line.order);
                if line.order != Order::Behaviour {
                    words.insert(0, NONE.into());
                }
                Picker::one("Flown with which behaviour?", &words, line.behaviour.as_deref().unwrap_or(NONE))
            }
        };
        self.open(Popup::Choose(what, k, Box::new(line), picker));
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
        let rules = ground.rules();
        // Before anything else takes the press: it may choose or move a line, and the typed
        // setting belongs to the line as it stands now.
        if self.typing.is_some() && d.input.clicked && !self.end_typing(d, doc, library, rules, message) {
            d.input = Input::default();
        }
        let mission = doc.effective(library);
        let groups: Vec<Group> =
            orders::subjects(&mission).iter().filter_map(|s| orders::group(rules, &mission, s)).collect();
        // Something renamed, removed or undone is no longer chosen.
        if !groups.iter().any(|g| Some(&g.subject) == self.selected.as_ref()) {
            self.selected =
                groups.get(self.list.selected.min(groups.len().saturating_sub(1))).map(|g| g.subject.clone());
        }
        if let Some(at) = groups.iter().position(|g| Some(&g.subject) == self.selected.as_ref()) {
            self.list.selected = at;
        }
        let rows: Vec<(String, String, &str)> =
            groups.iter().map(|g| (name(&g.subject, g), orders::summary(g), "text")).collect();
        d.group();
        d.list(LIST, &rows, &mut self.list, 0);
        d.panel(LINES);
        d.panel(ORDERS);
        d.panel(HOW);
        if let Some(group) = groups.get(self.list.selected) {
            if Some(&group.subject) != self.selected.as_ref() {
                self.selected = Some(group.subject.clone());
                (self.line, self.first, self.typing) = (0, 0, None);
            }
            self.line = self.line.min(group.lines.len().saturating_sub(1));
            d.paragraph(&notes(&mission, group), [LIST[0] - 12.0, 440.0, LIST[2] + 36.0, 190.0], 11.0);
            self.lines(ctx, d, doc, library, rules, group, message);
            self.order_buttons(d, doc, library, rules, &mission, group, message);
            self.how(ctx, d, doc, library, rules, &mission, group, message);
        }
        d.input = input;
    }

    /// A press outside the box typed into puts what was typed into the chosen line. `false`:
    /// the press is used up, because the text was refused or a question came up.
    fn end_typing(
        &mut self,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        rules: &Ruleset,
        message: &mut String,
    ) -> bool {
        let k = self.line;
        let group = self.chosen(rules, &doc.effective(library));
        let Some(line) = group.as_ref().and_then(|g| g.lines.get(k)) else { return true };
        let Some((setting, typed)) = self.typing.take() else { return true };
        let row = Self::fields(line).iter().position(|f| matches!(&f.1, Field::Setting(s) if s.key == setting.key));
        let Some(row) = row else { return true };
        if d.input.clicked_in(d.rect(typed_at(row))) {
            self.typing = Some((setting, typed));
            return true;
        }
        self.take_typed(doc, library, rules, line, setting, typed, message);
        !self.modal() && self.typing.is_none()
    }

    /// Puts what was typed into the chosen line, `line`; the box stays if it is refused.
    #[allow(clippy::too_many_arguments)]
    fn take_typed(
        &mut self,
        doc: &mut Doc,
        library: &Library,
        rules: &Ruleset,
        line: &Line,
        setting: Setting,
        typed: TextBox,
        message: &mut String,
    ) {
        let text = typed.text();
        let before = if setting.unset { "" } else { setting.value.as_str() };
        if text == before {
            return;
        }
        match orders::set_setting(line, &setting, &text) {
            Ok(new) => self.replace(doc, library, rules, self.line, new, message),
            Err(e) => {
                *message = e;
                self.typing = Some((setting, typed));
            }
        }
    }

    /// The table of lines and the buttons under it.
    #[allow(clippy::too_many_arguments)]
    fn lines(
        &mut self,
        ctx: &AppContext,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        rules: &Ruleset,
        group: &Group,
        message: &mut String,
    ) {
        let title = name(&group.subject, group);
        d.text(&d.cut(&title, 900.0, 16.0), LINES[0] + 26.0, LINES[1] + 28.0, 16.0, "accent");
        for (head, x, _) in COLUMNS {
            d.text(head, x, LINES[1] + 44.0, 11.0, "dim");
        }
        let count = group.lines.len();
        // The chosen line stays in sight.
        self.first = self.first.min(self.line).max((self.line + 1).saturating_sub(SHOWN));
        d.group();
        for (k, line) in group.lines.iter().enumerate().skip(self.first).take(SHOWN) {
            let y = LINES[1] + 50.0 + (k - self.first) as f32 * ROW;
            let row = [LINES[0] + 12.0, y, LINES[2] - 24.0, ROW];
            ctx.ui.focus.spot(d.rect(row));
            if d.input.clicked_in(d.rect(row)) {
                (self.line, self.typing) = (k, None);
            }
            if self.line == k {
                let [x, y, w, h] = d.rect(row);
                draw_rectangle(x, y, w, h, ctx.ui.colour("highlight"));
            }
            let when = match (line.own, &group.path, line.order) {
                (true, Some(_), Order::Travel) => "at first (its path)".into(),
                _ => orders::when_words(line),
            };
            let cells = [when, orders::order_words(line), about(line), orders::how_words(line)];
            for (cell, (_, x, wide)) in cells.iter().zip(COLUMNS) {
                let colour = if line.own || group.follows { "dim" } else { "text" };
                d.text(&d.cut(cell, wide, SIZE), x, y + 15.0, SIZE, colour);
            }
        }
        if count > SHOWN {
            let shown = format!("lines {}-{} of {count}", self.first + 1, (self.first + SHOWN).min(count));
            d.text(&shown, LINES[0] + 830.0, LINES[1] + 26.0, 11.0, "dim");
        }

        let open = group.locked.is_none();
        let y = LINES[1] + 202.0;
        let k = self.line;
        let written = group.lines.get(k).is_some_and(|l| !l.own);
        d.group();
        if d.button([304.0, y, 150.0, 26.0], "Add a change", open) {
            let mission = doc.effective(library);
            let title = format!("{title}: from when does the new order count?");
            let boxed = ConditionBox::new(&title, "", groups::names(&mission), rules.difficulty_levels.clone());
            self.open(Popup::Condition(None, Box::new(boxed)));
        }
        for (x, label, up) in [(462.0, "Up", true), (562.0, "Down", false)] {
            let can = open && written && if up { k > 0 } else { k + 1 < count };
            if d.button([x, y, 92.0, 26.0], label, can) {
                match orders::move_line(&group.lines, k, up) {
                    Ok(lines) => {
                        let to = if up { k - 1 } else { k + 1 };
                        self.commit(doc, library, rules, lines, to, message);
                    }
                    Err(e) => *message = e,
                }
            }
        }
        if d.button([662.0, y, 92.0, 26.0], "Remove", open && written) {
            let mut lines = group.lines.clone();
            if k < lines.len() {
                lines.remove(k);
                self.commit(doc, library, rules, lines, k.saturating_sub(1), message);
            }
        }
        d.text("The last line whose condition has come true counts.", 770.0, y + 18.0, 11.0, "dim");
    }

    /// The grid of orders: the chosen line's is marked, those the craft cannot fly are grey.
    #[allow(clippy::too_many_arguments)]
    fn order_buttons(
        &mut self,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        rules: &Ruleset,
        mission: &Node,
        group: &Group,
        message: &mut String,
    ) {
        d.text("Order", ORDERS[0] + 26.0, ORDERS[1] + 24.0, 16.0, "accent");
        let line = group.lines.get(self.line);
        d.group();
        for (i, order) in orders::offered().into_iter().enumerate() {
            let r = [ORDERS[0] + 16.0 + (i % 4) as f32 * 112.0, ORDERS[1] + 32.0 + (i / 4) as f32 * 24.0, 108.0, 22.0];
            let can = orders::possible(rules, mission, group, order);
            let open = group.locked.is_none() && line.is_some();
            let pressed = d.button(r, label(order), open && can.is_ok());
            if line.is_some_and(|l| l.order == order && !l.own) {
                d.mark(r);
            }
            if let Err(why) = &can {
                if d.input.clicked_in(d.rect(r)) {
                    *message = format!("{}: {why}", label(order));
                }
            }
            let Some(line) = line.filter(|_| pressed) else { continue };
            let new = orders::with_order(rules, line, order);
            let k = self.line;
            // What the order cannot do without is asked for before anything is written.
            if order.needs_target() && new.of.is_empty() {
                self.choose(rules, mission, Fills::Of, k, new);
            } else if order == Order::Behaviour && new.behaviour.is_none() {
                self.choose(rules, mission, Fills::Behaviour, k, new);
            } else if order == Order::Return && new.to.is_none() && !has_home(mission, &group.role) {
                self.choose(rules, mission, Fills::To, k, new);
            } else {
                self.replace(doc, library, rules, k, new, message);
            }
        }
        let why = match &group.locked {
            Some(_) => String::new(),
            None => orders::reasons(rules, mission, group).join("\n"),
        };
        d.paragraph(&why, [ORDERS[0] + 4.0, ORDERS[1] + 130.0, ORDERS[2] + 10.0, 100.0], 10.0);
    }

    /// The rows of the right panel for a line.
    fn fields(line: &Line) -> Vec<(&'static str, Field, String, bool)> {
        let when = line.when.clone();
        let mut out = vec![
            ("When", Field::When, when.clone().unwrap_or_else(|| "at first".into()), when.is_none()),
            ("About", Field::Of, about(line), line.of.is_empty()),
        ];
        if orders::takes_to(line.order) {
            let (label, none) = match line.order {
                Order::Return => ("Into the hangar of", "its home"),
                _ => ("Bring it to", "nobody: leave with it"),
            };
            out.push((label, Field::To, line.to.clone().unwrap_or_else(|| none.into()), line.to.is_none()));
        }
        let flown = line.behaviour.clone().unwrap_or_else(|| "the usual way".into());
        out.push(("Flown as", Field::Behaviour, flown, line.behaviour.is_none()));
        out.extend(orders::settings(line).into_iter().map(|s| (s.label, Field::Setting(s.clone()), s.value, s.unset)));
        out
    }

    /// The right panel: how the chosen line is carried out.
    #[allow(clippy::too_many_arguments)]
    fn how(
        &mut self,
        ctx: &AppContext,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        rules: &Ruleset,
        mission: &Node,
        group: &Group,
        message: &mut String,
    ) {
        let k = self.line;
        let Some(line) = group.lines.get(k) else { return };
        let title = format!("{}: how", orders::order_words(line));
        d.text(&d.cut(&title, 430.0, 16.0), HOW[0] + 26.0, HOW[1] + 24.0, 16.0, "accent");
        let open = group.locked.is_none();
        let fields = Self::fields(line);
        let mut pressed = None;
        d.group();
        for (i, (label, field, value, unset)) in fields.iter().enumerate() {
            let r = place(i);
            d.text(label, HOW[0] + 18.0, r[1] + 13.0, SIZE, "dim");
            let typing = matches!((field, &self.typing), (Field::Setting(s), Some((t, _))) if s.key == t.key);
            if typing {
                continue;
            }
            if open {
                d.box_of(r);
                ctx.ui.focus.spot(d.rect(r));
            }
            let colour = if *unset || !open { "dim" } else { "text" };
            d.text(&d.cut(value, r[2] - 10.0, SIZE), r[0] + 5.0, r[1] + 13.0, SIZE, colour);
            if open && d.input.clicked_in(d.rect(r)) {
                pressed = Some((field.clone(), value.clone(), *unset));
            }
        }

        // The box typed into, over its row.
        if let Some((setting, mut typed)) = self.typing.take() {
            let at = fields.iter().position(|f| matches!(&f.1, Field::Setting(s) if s.key == setting.key));
            // (An undo or another order may have taken the row away.)
            if let Some(i) = at {
                let r = typed_at(i);
                let act = typed.keys(false);
                let [x, y, w, h] = d.rect(r);
                draw_rectangle(x, y, w, h, macroquad::prelude::BLACK);
                typed.draw(d, r);
                // (A press elsewhere was dealt with before the page was drawn.)
                if act == textbox::Act::Commit {
                    self.take_typed(doc, library, rules, line, setting, typed, message);
                } else if act != textbox::Act::Cancel {
                    self.typing = Some((setting, typed));
                }
            }
        }

        let Some((field, value, unset)) = pressed else { return };
        match field {
            Field::When => {
                let title = format!("{}: from when does this order count?", name(&group.subject, group));
                let text = line.when.as_deref().unwrap_or("");
                let roles = groups::names(mission);
                let boxed = ConditionBox::new(&title, text, roles, rules.difficulty_levels.clone());
                self.open(Popup::Condition(Some(k), Box::new(boxed)));
            }
            Field::Of => self.choose(rules, mission, Fills::Of, k, line.clone()),
            Field::To => self.choose(rules, mission, Fills::To, k, line.clone()),
            Field::Behaviour => self.choose(rules, mission, Fills::Behaviour, k, line.clone()),
            Field::Setting(setting) => {
                textbox::drain();
                let text = TextBox::new(if unset { "" } else { &value });
                self.typing = Some((setting, text));
            }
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
        let rules = ground.rules();
        match open {
            Popup::Choose(what, k, mut line, mut picker) => match picker.frame(ctx, d) {
                Picked::Open => self.popup = Some(Popup::Choose(what, k, line, picker)),
                Picked::Cancel => {}
                Picked::Done(words) => {
                    let one = words.first().filter(|w| *w != NONE).cloned();
                    match what {
                        Fills::Of => line.of = words,
                        Fills::To => line.to = one,
                        Fills::Behaviour => line.behaviour = one,
                    }
                    // Something chosen makes the craft's own way a line of the file.
                    line.own = false;
                    self.replace(doc, library, rules, k, *line, message);
                }
            },
            Popup::Condition(k, mut boxed) => match boxed.frame(ctx, d) {
                Built::Open => self.popup = Some(Popup::Condition(k, boxed)),
                Built::Cancel => {}
                Built::Done(text) => self.condition(doc, library, rules, k, text, message),
            },
            Popup::Confirm(lines, then) => {
                ctx.ui.focus.layer("editor-orders-old");
                popup(d, [360.0, 220.0, 560.0, 270.0], "Rewrite these orders?");
                let why = "This group is written with goal:, escort:, change: or behaviour:. A change here writes \
                           them as orders: instead. Its battle is close to what it was, but not the same: each \
                           craft gets a place of its own in formation. Undo brings the old keys back.";
                d.paragraph(why, [366.0, 250.0, 548.0, 170.0], 14.0);
                let yes = d.button([384.0, 432.0, 240.0, 36.0], "Rewrite", true);
                let no = d.button([656.0, 432.0, 240.0, 36.0], "Cancel", true) || d.input.escape;
                if yes {
                    self.write(doc, library, rules, &lines, then, message);
                } else if !no {
                    self.popup = Some(Popup::Confirm(lines, then));
                }
            }
        }
        d.input = input;
        // The line at the foot lies under the dimmed page: say a refusal here too.
        if self.popup.is_some() && !message.is_empty() {
            d.text(&d.cut(message, 1200.0, 16.0), 40.0, 702.0, 16.0, "accent");
        }
    }

    /// The condition builder gave `text` for line `k`, or for a new line.
    fn condition(
        &mut self,
        doc: &mut Doc,
        library: &Library,
        rules: &Ruleset,
        k: Option<usize>,
        text: String,
        message: &mut String,
    ) {
        let mission = doc.effective(library);
        let Some(group) = self.chosen(rules, &mission) else { return };
        let when = Some(text).filter(|t| !t.is_empty());
        match k {
            Some(k) => {
                if let Some(mut line) = group.lines.get(k).cloned() {
                    if line.when != when {
                        (line.when, line.own) = (when, false);
                        self.replace(doc, library, rules, k, line, message);
                    }
                }
            }
            None if when.is_none() => *message = "A change needs a condition: when does it happen?".into(),
            None => match orders::new_line(rules, &mission, &group, when) {
                Ok(line) => {
                    let mut lines = group.lines;
                    lines.push(line);
                    let last = lines.len() - 1;
                    self.commit(doc, library, rules, lines, last, message);
                }
                Err(e) => *message = e,
            },
        }
    }
}

/// The value box of row `i` of the right panel.
fn place(i: usize) -> [f32; 4] {
    [HOW[0] + 150.0, HOW[1] + 31.0 + i as f32 * LINE, HOW[2] - 168.0, LINE - 2.0]
}

/// The box typed into, over row `i`.
fn typed_at(i: usize) -> [f32; 4] {
    let r = place(i);
    [r[0], r[1] - 6.0, r[2], 30.0]
}

/// Whether the group says whose hangar it goes home to.
fn has_home(mission: &Node, role: &str) -> bool {
    !groups::words_at(mission, &groups::key(mission, role, &["home"])).is_empty()
}
