//! # The Groups page of a mission
//!
//! The groups at the left, the chosen one's ships in the middle, and at the right how it
//! comes in and whether it can be scanned. What the rows are and what a change does to the
//! mission is worked out by [`crate::content::mission_edit::groups`]; this module draws them
//! and holds what is open over the page ([`Popup`]).
//!
//! A frame has two calls: [`GroupsPage::page`] draws the page, and [`GroupsPage::popup`],
//! after everything else is drawn, whatever lies over it. While something lies over the page
//! ([`GroupsPage::modal`]) nothing under it takes the mouse or keys.

use super::condition::{Built, ConditionBox};
use super::map::Ground;
use super::pick::{popup, Picked, Picker};
use super::textbox::{self, TextBox};
use crate::app::widgets::{Input, ListView};
use crate::app::workshop::Drawer;
use crate::app::AppContext;
use crate::content::mission_edit::groups::{self, Control, Count, Lists, Part, Row};
use crate::content::mission_edit::map::{self, Target};
use crate::content::mission_edit::{Change, Doc, Library};
use crate::formats::yaml::Node;
use macroquad::prelude::draw_rectangle;

const LIST: [f32; 4] = [40.0, 142.0, 232.0, 412.0];
const SHIPS: [f32; 4] = [282.0, 142.0, 478.0, 474.0];
const ARRIVAL: [f32; 4] = [770.0, 142.0, 470.0, 474.0];
/// The height of a row of the settings, and the size of its letters.
const LINE: f32 = 20.0;
const SIZE: f32 = 12.0;

/// What lies over the page.
enum Popup {
    /// A choice for a row.
    Choose(Row, Picker),
    /// The class of a new group.
    New(Picker),
    Condition(Row, Box<ConditionBox>),
    Count(CountBox),
    Modules(ModulesBox),
    /// A text for the player.
    Words(Row, TextBox),
    Rename {
        old: String,
        name: TextBox,
    },
}

/// The number of ships, being edited.
struct CountBox {
    /// One number for each difficulty level, or one for all.
    per_level: bool,
    values: Vec<String>,
    typing: Option<(usize, TextBox)>,
    error: String,
}

/// The attachment points of the group's class, being edited.
struct ModulesBox {
    list: ListView,
    pick: Option<(String, Picker)>,
}

/// The state of the page.
#[derive(Default)]
pub(super) struct GroupsPage {
    selected: Option<String>,
    list: ListView,
    /// A value being typed in its row.
    typing: Option<(Row, TextBox)>,
    popup: Option<Popup>,
    /// The popup was opened in this frame: the press that opened it is not for it.
    fresh: bool,
    /// What the lists offer, read from the content once.
    lists: Option<Lists>,
    /// The button to a group's orders was pressed: for the mission's tabs to follow.
    orders_of: Option<String>,
}

/// What the pack and its bases define.
fn lists(ground: &Ground) -> Lists {
    let rules = ground.rules();
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v.dedup();
        v
    };
    let classes = sorted(rules.ships.iter().map(|c| c.id.clone()).collect());
    // Modules are whatever some class or mission mounts.
    let mounted = rules.ships.iter().flat_map(|c| &c.modules).map(|m| rules.ship(m.class).id.clone());
    let in_missions = rules.missions.iter().flat_map(|m| &m.roles).flat_map(|r| r.modules.iter().flatten());
    Lists {
        modules: sorted(mounted.chain(in_missions.map(|(_, class)| class.to_ascii_lowercase())).collect()),
        classes,
        factions: sorted(rules.factions.iter().map(|f| f.id.clone()).collect()),
        formations: sorted(rules.formations.iter().map(|f| f.id.clone()).collect()),
        systems: rules.systems.iter().map(|s| s.id.clone()).collect(),
        levels: rules.difficulty_levels.clone(),
    }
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

/// The first of the group's classes, its modules that sit on attachment points, and how many
/// sit at a position of their own.
fn class_modules(mission: &Node, role: &str, ground: &Ground) -> (String, Vec<(String, String)>, usize) {
    let class = groups::words_at(mission, &groups::key(mission, role, &["class"])).into_iter().next();
    let class = class.unwrap_or_default();
    let rules = ground.rules();
    let slots = rules.ship_id(&class).map_or(&[][..], |id| &rules.ship(id).modules[..]);
    let on = slots.iter().filter(|m| m.at.is_none()).map(|m| (m.slot.clone(), rules.ship(m.class).id.clone()));
    let placed = slots.iter().filter(|m| m.at.is_some()).count();
    (class, on.collect(), placed)
}

/// A value box that can be pressed, by mouse or keys.
pub(super) fn value_box(ctx: &AppContext, d: &Drawer, r: [f32; 4], value: &str, dim: bool, locked: bool) -> bool {
    if !locked {
        d.box_of(r);
        ctx.ui.focus.spot(d.rect(r));
    }
    let colour = if dim || locked { "dim" } else { "text" };
    d.text(&d.cut(value, r[2] - 10.0, SIZE), r[0] + 5.0, r[1] + 13.0, SIZE, colour);
    !locked && d.input.clicked_in(d.rect(r))
}

impl GroupsPage {
    /// Chooses the group `role` (*Go there* of the Check page).
    pub(super) fn show(&mut self, role: &str) {
        self.selected = Some(role.to_string());
        self.typing = None;
    }

    /// Something lies over the page.
    pub(super) fn modal(&self) -> bool {
        self.popup.is_some()
    }

    pub(super) fn typing(&self) -> bool {
        self.typing.is_some()
            || match &self.popup {
                Some(Popup::Words(..) | Popup::Rename { .. }) => true,
                Some(Popup::Condition(_, c)) => c.typing(),
                Some(Popup::Count(c)) => c.typing.is_some(),
                _ => false,
            }
    }

    /// The group whose orders are to be shown, once.
    pub(super) fn take_orders_of(&mut self) -> Option<String> {
        self.orders_of.take()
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
        if self.lists.is_none() {
            self.lists = Some(lists(ground));
        }
        let input = d.input;
        if self.modal() {
            d.input = Input::default();
        }
        let mission = doc.effective(library);
        // (An emptied role, `name: ~`, is one a base has and this mission does not.)
        let roles: Vec<String> = map::roles(&mission)
            .into_iter()
            .filter(|r| map::at(&mission, &groups::key(&mission, r, &[])).is_some())
            .collect();
        // Something renamed, removed or undone is no longer chosen.
        if !self.selected.as_ref().is_some_and(|s| roles.contains(s)) {
            self.selected = roles.get(self.list.selected.min(roles.len().saturating_sub(1))).cloned();
        }
        if let Some(at) = self.selected.as_ref().and_then(|s| roles.iter().position(|r| r == s)) {
            self.list.selected = at;
        }
        let rows: Vec<(String, String, &str)> = roles
            .iter()
            .map(|r| {
                let count = groups::count(&mission, r).map_or("?".into(), |c| match c {
                    Count::One(range) => groups::show_range(range),
                    Count::Levels(_) => "by level".into(),
                });
                (r.clone(), count, "text")
            })
            .collect();
        d.group();
        d.list(LIST, &rows, &mut self.list, 0);
        // (A press on the list first ends the typing, in the group it was typed for.)
        let chosen_now = roles.get(self.list.selected).cloned();
        self.settings(ctx, d, doc, library, ground, message);
        if chosen_now != self.selected {
            self.selected = chosen_now;
            self.typing = None;
        }
        self.list_buttons(d, doc, library, &mission, message);
        d.input = input;
    }

    fn list_buttons(&mut self, d: &Drawer, doc: &mut Doc, library: &Library, mission: &Node, message: &mut String) {
        d.group();
        if d.button([40.0, 560.0, 112.0, 30.0], "New", true) {
            let lists = self.lists.clone().unwrap_or_default();
            self.open(Popup::New(Picker::one("A new group of which class?", &lists.classes, "")));
        }
        let Some(role) = self.selected.clone() else { return };
        if d.button([160.0, 560.0, 112.0, 30.0], "Copy", true) {
            match groups::copy(mission, &role) {
                Ok((changes, name)) => {
                    doc.set_all(library, &changes);
                    self.selected = Some(name);
                    message.clear();
                }
                Err(e) => *message = e,
            }
        }
        if d.button([40.0, 594.0, 112.0, 30.0], "Rename", true) {
            let mut name = TextBox::new(&role);
            name.limit = 40;
            self.open(Popup::Rename { old: role.clone(), name });
        }
        if d.button([160.0, 594.0, 112.0, 30.0], "Remove", true) {
            // Refused while something names it, with the places that do.
            let by = map::named_by(mission, &role);
            let changes = match by.is_empty() {
                true => map::remove(mission, &Target::Role(role)),
                false => Err(format!("'{role}' is named by {}: change these first", groups::summary(&by))),
            };
            if apply(doc, library, changes, message) {
                self.selected = None;
            }
        }
    }

    /// The two panels of the chosen group.
    fn settings(
        &mut self,
        ctx: &AppContext,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        ground: &Ground,
        message: &mut String,
    ) {
        d.panel(SHIPS);
        d.panel(ARRIVAL);
        let Some(role) = self.selected.clone() else { return };
        let lists = self.lists.clone().unwrap_or_default();
        let mission = doc.effective(library);
        let mut rows = groups::rows(&mission, &role, &lists);
        for row in &mut rows {
            match row.control {
                // A text key is shown as the words it stands for.
                Control::Words if !row.unset => {
                    let path: Vec<&str> = row.path.iter().map(String::as_str).collect();
                    row.value = doc.text(library, &path).words;
                }
                Control::Modules if ground.mounts(&class_modules(&mission, &role, ground).0).is_empty() => {
                    (row.value, row.control) = ("no attachment points".into(), Control::Kept);
                }
                _ => {}
            }
        }
        let title = |d: &Drawer, r: [f32; 4], y: f32, text: &str| d.text(text, r[0] + 18.0, y, 16.0, "accent");
        title(d, SHIPS, SHIPS[1] + 28.0, &d.cut(&role, 440.0, 16.0));
        title(d, ARRIVAL, ARRIVAL[1] + 28.0, "How it comes in");

        d.group();
        // Where the next row goes, in each panel. Yes/no rows of the ships stand two abreast.
        let mut y = [SHIPS[1] + 38.0, ARRIVAL[1] + 38.0];
        let mut left_flag = true;
        let mut editing = None;
        for row in &rows {
            let (panel, at) = match row.part {
                Part::Ships => (SHIPS, 0),
                Part::Arrival | Part::Scan => (ARRIVAL, 1),
            };
            if row.label == "Can be scanned" {
                title(d, ARRIVAL, y[1] + 22.0, "Scanning");
                y[1] += 32.0;
            }
            let x = panel[0] + 18.0;
            if let (Part::Ships, Control::Flag(on)) = (row.part, &row.control) {
                let x = if left_flag { x } else { x + 222.0 };
                if value_box(ctx, d, [x, y[at] + 1.0, 17.0, 17.0], if *on { "x" } else { "" }, false, false) {
                    editing = Some((row.clone(), [0.0; 4]));
                }
                d.text(row.label, x + 24.0, y[at] + 14.0, SIZE, "text");
                if !left_flag {
                    y[at] += LINE;
                }
                left_flag = !left_flag;
                continue;
            }
            if row.part == Part::Ships && !left_flag {
                (y[at], left_flag) = (y[at] + LINE, true);
            }
            d.text(row.label, x, y[at] + 14.0, SIZE, "dim");
            let value = [panel[0] + 148.0, y[at] + 1.0, panel[2] - 166.0, LINE - 2.0];
            let typing_here = self.typing.as_ref().is_some_and(|(r, _)| r.path == row.path);
            let locked = row.control == Control::Kept;
            let shown = match &row.control {
                Control::Flag(on) => {
                    if *on {
                        "yes"
                    } else {
                        "no"
                    }
                }
                _ => &row.value,
            };
            if !typing_here && value_box(ctx, d, value, shown, row.unset, locked) {
                editing = Some((row.clone(), value));
            }
            y[at] += LINE;
        }

        // What else there is to know of this group, and the way to its orders.
        let mut note = Vec::new();
        let overlays = groups::overlays(&mission, &role);
        if !overlays.is_empty() {
            note.push(format!("Also changed by {} (not shown here).", overlays.join(", ")));
        }
        let elsewhere = groups::elsewhere(&mission);
        if !elsewhere.is_empty() {
            note.push(format!("Only in random: or variants: {}.", elsewhere.join(", ")));
        }
        let room = [ARRIVAL[0], y[1] - 6.0, ARRIVAL[2], ARRIVAL[1] + ARRIVAL[3] - y[1] - 42.0];
        d.paragraph(&note.join("\n"), room, SIZE);
        d.group();
        if d.button([ARRIVAL[0] + 26.0, ARRIVAL[1] + ARRIVAL[3] - 44.0, 200.0, 26.0], "Its orders", true) {
            self.orders_of = Some(role.clone());
        }

        self.inline(d, doc, library, &role, &rows, &lists, message);
        if let Some((row, _)) = editing {
            self.edit(doc, library, ground, &role, row, &lists, message);
        }
    }

    /// The box typed into, drawn over its row.
    #[allow(clippy::too_many_arguments)]
    fn inline(
        &mut self,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        role: &str,
        rows: &[Row],
        lists: &Lists,
        message: &mut String,
    ) {
        let Some((row, mut typed)) = self.typing.take() else { return };
        // Its place: the rows are counted as they were drawn.
        let mut y = [SHIPS[1] + 38.0, ARRIVAL[1] + 38.0];
        let mut left = true;
        let mut place = None;
        for r in rows {
            let at = usize::from(r.part != Part::Ships);
            if r.label == "Can be scanned" {
                y[1] += 32.0;
            }
            if r.part == Part::Ships && matches!(r.control, Control::Flag(_)) {
                if !left {
                    y[0] += LINE;
                }
                left = !left;
                continue;
            }
            if r.part == Part::Ships && !left {
                (y[0], left) = (y[0] + LINE, true);
            }
            if r.path == row.path {
                let panel = if at == 0 { SHIPS } else { ARRIVAL };
                place = Some([panel[0] + 148.0, y[at] - 6.0, panel[2] - 166.0, 32.0]);
            }
            y[at] += LINE;
        }
        // (An undo may have taken the row away.)
        let Some(place) = place else { return };
        let act = typed.keys(false);
        let [x, top, w, h] = d.rect(place);
        draw_rectangle(x, top, w, h, macroquad::prelude::BLACK);
        typed.draw(d, place);
        if act == textbox::Act::Commit || d.input.clicked && !d.input.clicked_in(d.rect(place)) {
            let text = typed.text();
            let before = if row.unset { "" } else { row.value.as_str() };
            if text != before {
                let mission = doc.effective(library);
                if !apply(doc, library, groups::set(&mission, role, &row, &text, lists), message) {
                    self.typing = Some((row, typed));
                }
            }
        } else if act != textbox::Act::Cancel {
            self.typing = Some((row, typed));
        }
    }

    /// A row was pressed.
    #[allow(clippy::too_many_arguments)]
    fn edit(
        &mut self,
        doc: &mut Doc,
        library: &Library,
        ground: &Ground,
        role: &str,
        row: Row,
        lists: &Lists,
        message: &mut String,
    ) {
        let mission = doc.effective(library);
        let now = if row.unset { "" } else { row.value.as_str() };
        match &row.control {
            Control::Kept => {}
            Control::Flag(on) => {
                let to = if *on { "no" } else { "yes" };
                apply(doc, library, groups::set(&mission, role, &row, to, lists), message);
            }
            Control::Choice(words) => {
                let picker = Picker::one(row.label.trim(), words, &row.value);
                self.open(Popup::Choose(row, picker));
            }
            Control::Classes => {
                let marked = groups::words_at(&mission, &row.path);
                let picker = Picker::several("Classes: each ship draws one", &lists.classes, marked);
                self.open(Popup::Choose(row, picker));
            }
            Control::Systems => {
                let marked = groups::words_at(&mission, &row.path);
                let picker = Picker::several("Systems that start destroyed", &lists.systems, marked);
                self.open(Popup::Choose(row, picker));
            }
            Control::Typed(_) => {
                textbox::drain();
                let text = TextBox::new(now);
                self.typing = Some((row, text));
            }
            Control::Words => {
                let text = TextBox::new(now);
                self.open(Popup::Words(row, text));
            }
            Control::Condition => {
                let title = format!("{}: {}", role, row.label.trim());
                let boxed = ConditionBox::new(&title, now, groups::names(&mission), lists.levels.clone());
                self.open(Popup::Condition(row, Box::new(boxed)));
            }
            Control::Count => {
                let count = groups::count(&mission, role).unwrap_or(Count::One((1, 1)));
                let (per_level, values) = match count {
                    Count::One(r) => (false, vec![groups::show_range(r); lists.levels.len().max(1)]),
                    Count::Levels(all) => {
                        // A list shorter than the levels repeats its last.
                        let at = |i: usize| all.get(i).or(all.last()).copied().unwrap_or((1, 1));
                        (true, (0..lists.levels.len().max(all.len())).map(|i| groups::show_range(at(i))).collect())
                    }
                };
                self.open(Popup::Count(CountBox { per_level, values, typing: None, error: String::new() }));
            }
            Control::Modules => {
                if class_modules(&mission, role, ground).2 > 0 {
                    *message = "This class places modules by position, which a group's own list would drop: \
                                change them in the file"
                        .into();
                } else {
                    self.open(Popup::Modules(ModulesBox { list: ListView::default(), pick: None }));
                }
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
        let role = self.selected.clone().unwrap_or_default();
        let lists = self.lists.clone().unwrap_or_default();
        let mission = doc.effective(library);
        // What stays open is put back.
        self.popup = match open {
            Popup::Choose(row, mut picker) => match picker.frame(ctx, d) {
                Picked::Open => Some(Popup::Choose(row, picker)),
                Picked::Cancel => None,
                Picked::Done(words) => {
                    let one = words.first().map_or("", String::as_str);
                    let changes = match row.control {
                        Control::Classes => groups::set_classes(&mission, &role, &words).map(|c| vec![c]),
                        Control::Systems => Ok(vec![groups::set_systems(&mission, &role, &words)]),
                        _ => groups::set(&mission, &role, &row, one, &lists),
                    };
                    apply(doc, library, changes, message);
                    None
                }
            },
            Popup::New(mut picker) => match picker.frame(ctx, d) {
                Picked::Open => Some(Popup::New(picker)),
                Picked::Cancel => None,
                Picked::Done(words) => {
                    let class = words.first().map_or("", String::as_str);
                    let rules = ground.rules();
                    let still = rules.ship_id(class).is_some_and(|c| rules.ship(c).max_speed <= 0.0);
                    match groups::add(&mission, class, still) {
                        Ok((changes, name)) => {
                            doc.set_all(library, &changes);
                            self.selected = Some(name);
                            message.clear();
                        }
                        Err(e) => *message = e,
                    }
                    None
                }
            },
            Popup::Condition(row, mut boxed) => match boxed.frame(ctx, d) {
                Built::Open => Some(Popup::Condition(row, boxed)),
                Built::Cancel => None,
                Built::Done(text) => {
                    let before = if row.unset { "" } else { row.value.as_str() };
                    if text != before {
                        apply(doc, library, groups::set(&mission, &role, &row, &text, &lists), message);
                    }
                    None
                }
            },
            Popup::Count(mut boxed) => match boxed.frame(ctx, d, &role, &lists) {
                None => Some(Popup::Count(boxed)),
                Some(None) => None,
                Some(Some(count)) => {
                    if groups::count(&mission, &role).as_ref() != Some(&count) {
                        doc.set_all(library, &[groups::set_count(&mission, &role, &count)]);
                    }
                    None
                }
            },
            Popup::Modules(mut boxed) => {
                let (class, defaults, _) = class_modules(&mission, &role, ground);
                let mounts = ground.mounts(&class);
                boxed.frame(ctx, d, doc, library, &role, &defaults, &mounts, &lists).then_some(Popup::Modules(boxed))
            }
            Popup::Words(row, mut typed) => {
                ctx.ui.focus.layer("editor-words");
                let act = typed.keys(true);
                let r = [320.0, 180.0, 640.0, 330.0];
                popup(d, r, row.label.trim());
                d.text("{name} stands for the craft. Shift+Enter: new line.", 344.0, 240.0, 13.0, "dim");
                typed.draw(d, [344.0, 252.0, 592.0, 190.0]);
                let ok = d.button([344.0, 458.0, 170.0, 36.0], "OK", true) || act == textbox::Act::Commit;
                let cancel = d.button([524.0, 458.0, 170.0, 36.0], "Cancel", true) || act == textbox::Act::Cancel;
                if ok {
                    let path: Vec<&str> = row.path.iter().map(String::as_str).collect();
                    match typed.text().trim() {
                        "" => doc.set(library, &path, None),
                        words => doc.set_text(library, &path, words),
                    }
                    None
                } else {
                    (!cancel).then_some(Popup::Words(row, typed))
                }
            }
            Popup::Rename { old, mut name } => {
                ctx.ui.focus.layer("editor-rename-group");
                let act = name.keys(false);
                let r = [360.0, 180.0, 560.0, 340.0];
                popup(d, r, &format!("Rename the group '{old}'"));
                d.text("Letters a-z, digits and _ only.", 384.0, 238.0, 14.0, "dim");
                name.draw(d, [384.0, 248.0, 512.0, 36.0]);
                let by = map::named_by(&mission, &old);
                let named = match by.is_empty() {
                    true => "Nothing else names it.".to_string(),
                    false => {
                        format!(
                            "It is named in {} places, all renamed with it in one step to undo:\n{}",
                            by.len(),
                            groups::summary(&by)
                        )
                    }
                };
                d.paragraph(&named, [366.0, 290.0, 548.0, 160.0], 13.0);
                let yes = d.button([384.0, 462.0, 240.0, 36.0], "Rename", true) || act == textbox::Act::Commit;
                let no = d.button([656.0, 462.0, 240.0, 36.0], "Cancel", true) || act == textbox::Act::Cancel;
                let new = name.text();
                if yes && new != old {
                    match groups::check_name(&mission, Some(&old), &new, &lists.levels) {
                        Ok(()) => {
                            doc.rename_role(library, &old, &new);
                            self.selected = Some(new);
                            message.clear();
                            None
                        }
                        Err(e) => {
                            *message = e;
                            Some(Popup::Rename { old, name })
                        }
                    }
                } else {
                    (!yes && !no).then_some(Popup::Rename { old, name })
                }
            }
        };
        d.input = input;
        // The line at the foot lies under the dimmed page: say a refusal here too.
        if self.popup.is_some() && !message.is_empty() {
            d.text(&d.cut(message, 1200.0, 16.0), 40.0, 702.0, 16.0, "accent");
        }
    }
}

impl CountBox {
    /// One frame: `None` while open, `Some(None)` cancelled, else the number to write.
    fn frame(&mut self, ctx: &AppContext, d: &Drawer, role: &str, lists: &Lists) -> Option<Option<Count>> {
        ctx.ui.focus.layer("editor-count");
        let was_typing = self.typing.is_some();
        popup(d, [400.0, 130.0, 480.0, 440.0], &format!("How many in '{role}'?"));
        d.text("A number (3), or the least and the most (2-4).", 424.0, 190.0, 13.0, "dim");
        d.group();
        let by_level = if self.per_level { "By difficulty level" } else { "The same at every level" };
        if d.button([424.0, 202.0, 300.0, 30.0], by_level, lists.levels.len() > 1) {
            self.per_level = !self.per_level;
            self.typing = None;
        }
        let n = if self.per_level { self.values.len() } else { 1 };
        for i in 0..n {
            let y = 248.0 + i as f32 * 34.0;
            let label = match self.per_level {
                true => lists.levels.get(i).map_or("", String::as_str),
                false => "Ships",
            };
            d.text(label, 424.0, y + 18.0, 14.0, "dim");
            let r = [580.0, y, 270.0, 28.0];
            match self.typing.take() {
                Some((k, mut typed)) if k == i => {
                    let act = typed.keys(false);
                    typed.draw(d, r);
                    if act == textbox::Act::Commit || d.input.clicked && !d.input.clicked_in(d.rect(r)) {
                        self.values[i] = typed.text();
                    } else if act != textbox::Act::Cancel {
                        self.typing = Some((i, typed));
                    }
                }
                other => {
                    self.typing = other;
                    d.box_of(r);
                    d.text(&self.values[i], r[0] + 8.0, y + 19.0, 14.0, "text");
                    ctx.ui.focus.spot(d.rect(r));
                    if d.input.clicked_in(d.rect(r)) {
                        textbox::drain();
                        self.typing = Some((i, TextBox::new(&self.values[i])));
                    }
                }
            }
        }
        d.text(&d.cut(&self.error, 440.0, 13.0), 424.0, 500.0, 13.0, "accent");
        d.group();
        let ok = d.button([424.0, 516.0, 170.0, 36.0], "OK", self.typing.is_none());
        let cancel = d.button([604.0, 516.0, 170.0, 36.0], "Cancel", true) || !was_typing && d.input.escape;
        if cancel {
            return Some(None);
        }
        if !ok {
            return None;
        }
        let read: Result<Vec<_>, String> = self.values.iter().take(n).map(|v| groups::read_range(v)).collect();
        match read {
            Ok(all) if self.per_level => Some(Some(Count::Levels(all))),
            Ok(all) => Some(all.first().map(|r| Count::One(*r))),
            Err(e) => {
                self.error = e;
                None
            }
        }
    }
}

impl ModulesBox {
    /// One frame; whether the box stays open.
    #[allow(clippy::too_many_arguments)]
    fn frame(
        &mut self,
        ctx: &AppContext,
        d: &mut Drawer,
        doc: &mut Doc,
        library: &Library,
        role: &str,
        defaults: &[(String, String)],
        mounts: &[String],
        lists: &Lists,
    ) -> bool {
        const NOTHING: &str = "(nothing)";
        let mission = doc.effective(library);
        let now = groups::modules(&mission, role, defaults);
        // The points the class or the group names, then the model's others. (A point may be
        // named by number although the model also has a name for it.)
        let mut slots: Vec<String> = defaults.iter().chain(&now).map(|(s, _)| s.clone()).collect();
        for (k, mount) in mounts.iter().enumerate() {
            if !slots.iter().any(|s| s.eq_ignore_ascii_case(mount) || *s == k.to_string()) {
                slots.push(mount.clone());
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        slots.retain(|s| seen.insert(s.to_ascii_lowercase()));

        let input = d.input;
        let picking = self.pick.is_some();
        if picking {
            d.input = Input::default();
        }
        ctx.ui.focus.layer("editor-modules");
        popup(d, [340.0, 80.0, 600.0, 560.0], &format!("Modules of '{role}'"));
        let rows: Vec<(String, String, &str)> = slots
            .iter()
            .map(|s| {
                let on = now.iter().find(|(x, _)| x.eq_ignore_ascii_case(s)).map_or(NOTHING, |(_, c)| c);
                (format!("point {s}"), on.to_string(), "text")
            })
            .collect();
        d.group();
        let again = d.list([360.0, 128.0, 560.0, 440.0], &rows, &mut self.list, 0);
        d.group();
        let change = d.button([364.0, 588.0, 170.0, 36.0], "Change", !slots.is_empty()) || again;
        let own = map::at(&mission, &groups::key(&mission, role, &["modules"])).is_some();
        if d.button([544.0, 588.0, 190.0, 36.0], "As the class", own) {
            doc.set_all(library, &[(groups::key(&mission, role, &["modules"]), None)]);
        }
        let close = d.button([744.0, 588.0, 170.0, 36.0], "Close", true) || d.input.escape;
        d.input = input;
        if picking {
            if let Some((slot, mut picker)) = self.pick.take() {
                match picker.frame(ctx, d) {
                    Picked::Open => self.pick = Some((slot, picker)),
                    Picked::Cancel => {}
                    Picked::Done(words) => {
                        let class = words.first().map(String::as_str).filter(|c| *c != NOTHING);
                        let changes = groups::set_module(&mission, role, defaults, &slot, class);
                        doc.set_all(library, &changes);
                    }
                }
            }
            return true;
        }
        if let Some(slot) = slots.get(self.list.selected).filter(|_| change) {
            let mut words = vec![NOTHING.to_string()];
            words.extend(lists.modules.iter().cloned());
            let on = now.iter().find(|(x, _)| x.eq_ignore_ascii_case(slot)).map_or(NOTHING, |(_, c)| c);
            self.pick = Some((slot.clone(), Picker::one(&format!("On point {slot}"), &words, on)));
        }
        !close
    }
}
