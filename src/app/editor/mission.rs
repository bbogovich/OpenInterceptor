//! # One mission
//!
//! Ten tabs. The [map](super::map), the [groups](super::groups), their
//! [orders](super::orders), the [waves](super::waves), the [goals](super::goals), the
//! [campaign](super::campaign) and the [check](super::check) have pages of their own; the others
//! are laid out alike: a list of what there is at the left, the chosen entry at the right
//! with its value and help. Undo, redo and save are at the top.

use super::textbox::{self, TextBox};
use super::{campaign, check, fields, goals, groups, map, orders, texts, waves, Editor, Prompt};
use crate::app::workshop::Drawer;
use crate::app::AppContext;
use crate::content::mission_edit::check::Target;
use crate::content::mission_edit::{fields as spec, Doc, Library};
use crate::content::workshop;
use crate::formats::yaml::Node;
use macroquad::prelude::*;
use std::collections::BTreeMap;

const LIST: [f32; 4] = [40.0, 142.0, 600.0, 466.0];
const CHOSEN: [f32; 4] = [660.0, 142.0, 580.0, 466.0];
const TABS: [&str; 10] =
    ["Map", "Groups", "Orders", "Waves", "Goals", "Campaign", "Texts", "Fields", "Other parts", "Check"];
/// The tabs with pages of their own, and the lists of texts and fields, by their place in
/// [`TABS`].
const MAP: usize = 0;
const GROUPS: usize = 1;
const ORDERS: usize = 2;
const WAVES: usize = 3;
const GOALS: usize = 4;
const CAMPAIGN: usize = 5;
const TEXTS: usize = 6;
const FIELDS: usize = 7;
const OTHER: usize = 8;
const CHECK: usize = 9;

/// What can be done with an entry of the list.
pub(super) enum Kind {
    /// A text, by its place in the mission; `long` ones may have several lines.
    Text { path: Vec<String>, long: bool },
    /// A field made from the schema.
    Field(spec::Spec),
    /// Shown, but changed by hand or by a later version.
    Locked,
}

/// One entry of a tab's list.
pub(super) struct Item {
    pub label: String,
    /// The value on one line.
    pub shown: String,
    /// Said beside the value: where it comes from, or why it cannot be edited.
    pub note: String,
    pub help: String,
    pub kind: Kind,
}

/// The mission that is open.
pub(super) struct Open {
    pub doc: Doc,
    tab: usize,
    lists: [crate::app::widgets::ListView; TABS.len()],
    map: map::MapPage,
    groups: groups::GroupsPage,
    orders: orders::OrdersPage,
    waves: waves::WavesPage,
    check: check::CheckPage,
    goals: goals::GoalsPage,
    campaign: campaign::CampaignPage,
    /// What is being typed for the chosen entry.
    typed: Option<TextBox>,
    /// The names a field of this kind may take, by field.
    choices: BTreeMap<String, Vec<String>>,
    /// The fields, read from the schema once: it is built anew at every asking.
    fields: Vec<spec::Spec>,
    later: Vec<(&'static str, &'static str)>,
}

/// The names that the pack and its bases define in a section (`ships`, `environments` …).
fn defined(library: &Library, section: &str) -> Vec<String> {
    let found = workshop::find(&library.packs());
    found.into_iter().filter(|p| p.group == section).map(|p| p.name).collect()
}

impl Open {
    pub(super) fn new(library: &Library, id: &str) -> Result<Open, String> {
        let doc = Doc::open(library, id)?;
        let roles = doc.get(library, &["roles"]);
        let roles: Vec<String> =
            roles.as_ref().and_then(Node::as_map).unwrap_or(&[]).iter().map(|(k, _)| k.clone()).collect();
        let mut ships = defined(library, "ships");
        ships.insert(0, "choose".into());
        let choices = [
            ("player.class", ships),
            ("environment", defined(library, "environments")),
            ("flagship", defined(library, "base_types")),
            ("needs.missile", defined(library, "missiles")),
            ("cargo", roles.clone()),
            ("guards", roles),
        ]
        .into_iter()
        .filter(|(_, names)| !names.is_empty())
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let (fields, mut later) = (spec::simple(), spec::later());
        // These are edited on the map and the Groups, Waves and Goals pages now.
        let paged = ["hazards", "objects", "jump_points", "roles", "waves", "offer"];
        let goals = ["objectives", "secondary", "tertiary", "outcomes"];
        later.retain(|(name, _)| !paged.contains(name) && !goals.contains(name));
        Ok(Open {
            doc,
            tab: 0,
            lists: Default::default(),
            map: Default::default(),
            groups: Default::default(),
            orders: Default::default(),
            waves: Default::default(),
            check: Default::default(),
            goals: Default::default(),
            campaign: Default::default(),
            typed: None,
            choices,
            fields,
            later,
        })
    }

    pub(super) fn typing(&self) -> bool {
        self.typed.is_some()
            || self.map.typing()
            || self.groups.typing()
            || self.orders.typing()
            || self.waves.typing()
            || self.goals.typing()
            || self.campaign.typing()
    }

    pub(super) fn wants_arrows(&self) -> bool {
        self.tab == MAP && self.map.wants_arrows()
    }

    /// Something lies over the page of the chosen tab.
    fn modal(&self) -> bool {
        match self.tab {
            GROUPS => self.groups.modal(),
            ORDERS => self.orders.modal(),
            WAVES => self.waves.modal(),
            CHECK => self.check.modal(),
            GOALS => self.goals.modal(),
            CAMPAIGN => self.campaign.modal(),
            _ => false,
        }
    }

    fn items(&self, library: &Library) -> Vec<Item> {
        match self.tab {
            MAP | GROUPS | ORDERS | WAVES | GOALS | CAMPAIGN | CHECK => Vec::new(), // these draw their own pages
            TEXTS => texts::items(&self.doc, library),
            FIELDS => fields::items(&self.doc, library, &self.fields),
            _ => fields::later(&self.doc, library, &self.later),
        }
    }

    /// *Go there*: opens the page and chooses the thing a finding is about.
    fn go(&mut self, library: &Library, path: &[String], target: Target) {
        self.tab = match target {
            // (The block of the Campaign page, whatever kind of key it is.)
            _ if path.first().is_some_and(|k| k == "offer") => CAMPAIGN,
            Target::Map => MAP,
            Target::Group(role) => {
                self.groups.show(&role);
                GROUPS
            }
            Target::Orders(role) => {
                self.orders.show(&role);
                ORDERS
            }
            Target::Wave(k) => {
                self.waves.choose(k);
                WAVES
            }
            Target::Goals => GOALS,
            Target::Text(_) => TEXTS,
            Target::Key(_) if self.fields.iter().any(|s| path.join(".").starts_with(&s.label())) => FIELDS,
            Target::Key(_) => OTHER,
            Target::Mission => return,
        };
        if [TEXTS, FIELDS, OTHER].contains(&self.tab) {
            let wanted = path.join(".");
            let items = self.items(library);
            let at = items.iter().position(|i| match &i.kind {
                Kind::Text { path: p, .. } => path.starts_with(p),
                _ => wanted == i.label || wanted.starts_with(&format!("{}.", i.label)),
            });
            if let Some(at) = at {
                self.lists[self.tab] = crate::app::widgets::ListView::at(at);
            }
        }
    }

    /// The words that `< >` steps through for an entry.
    fn words(&self, kind: &Kind) -> Option<Vec<String>> {
        let Kind::Field(s) = kind else { return None };
        spec::words(&s.ty).or_else(|| self.choices.get(&s.label()).cloned())
    }
}

/// The path of a text as the model takes it.
fn path(parts: &[String]) -> Vec<&str> {
    parts.iter().map(String::as_str).collect()
}

/// Puts what was typed into the mission. An error leaves it being typed.
fn commit(open: &mut Open, library: &Library, item: &Item, typed: &str) -> Result<(), String> {
    match &item.kind {
        Kind::Text { path: p, .. } => open.doc.set_text(library, &path(p), typed),
        Kind::Field(s) => open.doc.set(library, &s.path, spec::read(&s.ty, typed)?),
        Kind::Locked => {}
    }
    Ok(())
}

impl Editor {
    pub(super) fn mission_page(&mut self, ctx: &AppContext, d: &mut Drawer) {
        let Some(mut open) = self.open.take() else { return };
        let typing = open.typing();
        // While something lies over a page only that is worked.
        let over = open.modal();
        // While something is typed only the text box and its two buttons are worked.
        let input = d.input;
        if typing || over {
            d.input = Default::default();
        }
        let command = is_key_down(KeyCode::LeftSuper)
            || is_key_down(KeyCode::RightSuper)
            || is_key_down(KeyCode::LeftControl)
            || is_key_down(KeyCode::RightControl);
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        let shortcut = |k: KeyCode| command && !typing && !over && is_key_pressed(k);

        let title = open.doc.text(&self.library, &["name"]).words;
        let title = if title.is_empty() { open.doc.id.clone() } else { title };
        d.text(&d.cut(&format!("MISSION  {title}"), 820.0, 28.0), 40.0, 52.0, 28.0, "accent");
        let file = self.library.file_of(&open.doc.id).unwrap_or_else(|| "not in the mod yet".into());
        let mut about = format!("{} / {}  -  id {}", self.library.pack().id, file, open.doc.id);
        if let Some(parent) = open.doc.parent(&self.library) {
            about += &format!("  -  inherits from {parent}");
        }
        if open.doc.dirty() {
            about += "  -  not saved";
        }
        d.text(&d.cut(&about, 1200.0, 15.0), 40.0, 80.0, 15.0, "dim");
        d.group();
        if d.button([900.0, 24.0, 104.0, 36.0], "Undo", open.doc.can_undo()) || shortcut(KeyCode::Z) && !shift {
            open.doc.undo();
        }
        if d.button([1012.0, 24.0, 104.0, 36.0], "Redo", open.doc.can_redo())
            || shortcut(KeyCode::Y)
            || shortcut(KeyCode::Z) && shift
        {
            open.doc.redo();
        }
        let save = d.button([1124.0, 24.0, 116.0, 36.0], "Save", open.doc.dirty()) || shortcut(KeyCode::S);
        d.group();
        // The tabs share the page's width, however many there are.
        let step = 1208.0 / TABS.len() as f32;
        for (k, name) in TABS.iter().enumerate() {
            let r = [40.0 + k as f32 * step, 96.0, step - 8.0, 34.0];
            if d.button(r, name, true) {
                open.tab = k;
            }
            if open.tab == k {
                d.mark(r);
            }
        }

        let tool_out = open.map.has_tool();
        if open.tab == MAP {
            d.input = input;
            match self.ground.as_mut() {
                Some(Ok(ground)) => {
                    open.map.frame(ctx, d, &mut open.doc, &self.library, ground, &mut self.message);
                }
                Some(Err(e)) => {
                    let why = format!("The map cannot be shown: {e}");
                    d.paragraph(&why, [LIST[0], LIST[1], 1200.0, 200.0], 17.0);
                }
                None => {}
            }
        } else if open.tab == GROUPS {
            // (The page itself keeps still under its popups.)
            if !over {
                d.input = input;
            }
            match self.ground.as_ref() {
                Some(Ok(ground)) => {
                    open.groups.page(ctx, d, &mut open.doc, &self.library, ground, &mut self.message);
                }
                Some(Err(e)) => {
                    let why = format!("The groups cannot be shown: {e}");
                    d.paragraph(&why, [LIST[0], LIST[1], 1200.0, 200.0], 17.0);
                }
                None => {}
            }
            // (The page's button to the orders of its group.)
            if let Some(role) = open.groups.take_orders_of() {
                open.orders.show(&role);
                open.tab = ORDERS;
            }
        } else if open.tab == ORDERS {
            if !over {
                d.input = input;
            }
            match self.ground.as_ref() {
                Some(Ok(ground)) => {
                    open.orders.page(ctx, d, &mut open.doc, &self.library, ground, &mut self.message);
                }
                Some(Err(e)) => {
                    let why = format!("The orders cannot be shown: {e}");
                    d.paragraph(&why, [LIST[0], LIST[1], 1200.0, 200.0], 17.0);
                }
                None => {}
            }
        } else if open.tab == WAVES {
            if !over {
                d.input = input;
            }
            match self.ground.as_ref() {
                Some(Ok(ground)) => {
                    open.waves.page(ctx, d, &mut open.doc, &self.library, ground, &mut self.message);
                }
                Some(Err(e)) => {
                    let why = format!("The waves cannot be shown: {e}");
                    d.paragraph(&why, [LIST[0], LIST[1], 1200.0, 200.0], 17.0);
                }
                None => {}
            }
        } else if open.tab == CHECK {
            if !over {
                d.input = input;
            }
            let mut ask = None;
            // (A line of its own: `config` reads the whole editor while the page runs.)
            let mut said = std::mem::take(&mut self.message);
            match self.ground.as_ref() {
                Some(Ok(ground)) => {
                    let config = || self.config(ctx);
                    ask = open.check.page(d, &open.doc, &self.library, ground, &config, &mut said);
                }
                Some(Err(e)) => {
                    let why = format!("The mission cannot be checked: {e}");
                    d.paragraph(&why, [LIST[0], LIST[1], 1200.0, 200.0], 17.0);
                }
                None => {}
            }
            self.message = said;
            match ask {
                Some(check::Ask::Go(path, target)) => open.go(&self.library, &path, target),
                Some(check::Ask::Fly(request)) => self.flight = Some(request),
                None => {}
            }
        } else if open.tab == CAMPAIGN {
            if !over {
                d.input = input;
            }
            match self.ground.as_ref() {
                Some(Ok(ground)) => {
                    open.campaign.page(ctx, d, &mut open.doc, &self.library, ground, &mut self.message);
                }
                Some(Err(e)) => {
                    let why = format!("The campaign's settings cannot be shown: {e}");
                    d.paragraph(&why, [LIST[0], LIST[1], 1200.0, 200.0], 17.0);
                }
                None => {}
            }
        } else if open.tab == GOALS {
            if !over {
                d.input = input;
            }
            match self.ground.as_ref() {
                Some(Ok(ground)) => {
                    open.goals.page(ctx, d, &mut open.doc, &self.library, ground, &mut self.message);
                }
                Some(Err(e)) => {
                    let why = format!("The goals cannot be shown: {e}");
                    d.paragraph(&why, [LIST[0], LIST[1], 1200.0, 200.0], 17.0);
                }
                None => {}
            }
        } else {
            self.entries(&mut open, d, input);
        }

        d.group();
        let escape = d.input.escape && !(open.tab == MAP && tool_out);
        let modal = open.modal();
        let back = d.button([40.0, 628.0, 200.0, 42.0], "Back", !typing) || !typing && !modal && !over && escape;
        // Over everything, the Back button too.
        if open.tab == CHECK && over {
            d.input = input;
            open.check.popup(ctx, d);
        }
        if let Some(Ok(ground)) = self.ground.as_ref() {
            let (doc, message) = (&mut open.doc, &mut self.message);
            if [GROUPS, ORDERS, WAVES, GOALS, CAMPAIGN].contains(&open.tab) {
                d.input = input;
            }
            match open.tab {
                GROUPS => open.groups.popup(ctx, d, doc, &self.library, ground, message),
                ORDERS => open.orders.popup(ctx, d, doc, &self.library, ground, message),
                WAVES => open.waves.popup(ctx, d, doc, &self.library, ground, message),
                GOALS => open.goals.popup(ctx, d, doc, &self.library, ground, message),
                CAMPAIGN => open.campaign.popup(ctx, d, doc, &self.library, ground, message),
                _ => {}
            }
        }
        self.open = Some(open);
        if save && !typing {
            self.save(ctx);
        }
        if back {
            if self.open.as_ref().is_some_and(|o| o.doc.dirty()) {
                self.prompt = Some(Prompt::Leave);
            } else {
                self.close_mission();
            }
        }
    }

    /// The pages made of a list and the chosen entry.
    fn entries(&mut self, open: &mut Open, d: &mut Drawer, input: crate::app::widgets::Input) {
        let items = open.items(&self.library);
        let rows: Vec<(String, String, &str)> = items
            .iter()
            .map(|i| {
                let locked = matches!(i.kind, Kind::Locked);
                let value = if i.shown.is_empty() { &i.note } else { &i.shown };
                let value = d.cut(&value.replace('\n', " "), 320.0, 15.0);
                (i.label.clone(), value, if locked { "dim" } else { "text" })
            })
            .collect();
        d.group();
        let tab = open.tab;
        let again = d.list(LIST, &rows, &mut open.lists[tab], 0);
        d.panel(CHOSEN);
        d.input = input;
        if let Some(item) = items.get(open.lists[tab].selected) {
            self.chosen(open, d, item, again);
        }
    }

    /// The right half: the chosen entry, its value and what can be done with it.
    fn chosen(&mut self, open: &mut Open, d: &Drawer, item: &Item, again: bool) {
        let x = CHOSEN[0] + 20.0;
        let wide = CHOSEN[2] - 40.0;
        d.text(&d.cut(&item.label, wide, 22.0), x, 178.0, 22.0, "accent");
        d.text(&d.cut(&item.note, wide, 15.0), x, 202.0, 15.0, "dim");
        let long = matches!(item.kind, Kind::Text { long: true, .. });
        let tall = if long { 236.0 } else { 40.0 };
        let value = [x, 214.0, wide, tall];
        let below = value[1] + tall + 12.0;
        let locked = matches!(item.kind, Kind::Locked);
        let value_now = match &item.kind {
            Kind::Text { path: p, .. } => open.doc.text(&self.library, &path(p)).words,
            _ => item.shown.clone(),
        };

        if let Some(mut typed) = open.typed.take() {
            d.group();
            let act = typed.keys(long);
            typed.draw(d, value);
            let done = d.button([x, below, 130.0, 36.0], "Done", true) || act == textbox::Act::Commit;
            let cancel = d.button([x + 140.0, below, 130.0, 36.0], "Cancel", true) || act == textbox::Act::Cancel;
            let how =
                if long { "Enter: done.  Shift+Enter: new line.  Esc: cancel." } else { "Enter: done.  Esc: cancel." };
            d.text(how, x, below + 56.0, 14.0, "dim");
            if done {
                match commit(open, &self.library, item, &typed.text()) {
                    Ok(()) => self.message.clear(),
                    Err(e) => {
                        self.message = e;
                        open.typed = Some(typed);
                    }
                }
            } else if cancel {
                self.message.clear();
            } else {
                open.typed = Some(typed);
            }
        } else {
            let words = open.words(&item.kind);
            d.group();
            if !locked {
                d.box_of(value);
                textbox::show(d, value, &value_now);
            }
            let mut edit = again && !locked;
            if !locked {
                let edit_at = [x, below, 130.0, 36.0];
                edit |= d.button(edit_at, "Edit", true) || d.input.clicked_in(d.rect(value));
            }
            if let (Kind::Field(s), Some(words)) = (&item.kind, &words) {
                let at = words.iter().position(|w| w.eq_ignore_ascii_case(&value_now));
                let n = words.len();
                let mut pick = None;
                if d.button([x + 140.0, below, 44.0, 36.0], "<", true) {
                    pick = Some(at.map_or(n - 1, |i| (i + n - 1) % n));
                }
                if d.button([x + 190.0, below, 44.0, 36.0], ">", true) {
                    pick = Some(at.map_or(0, |i| (i + 1) % n));
                }
                // (Enter on the list's row steps a yes/no or a choice on.)
                if again && matches!(s.ty, crate::content::schema::Ty::Bool | crate::content::schema::Ty::Enum(_)) {
                    (pick, edit) = (Some(at.map_or(0, |i| (i + 1) % n)), false);
                }
                if let Some(i) = pick {
                    match spec::read(&s.ty, &words[i]) {
                        Ok(v) => open.doc.set(&self.library, &s.path, v),
                        Err(e) => self.message = e,
                    }
                }
            }
            if let Kind::Field(s) = &item.kind {
                // Takes the key away: the engine's default, or nothing over the base's.
                let set = open.doc.get(&self.library, &s.path).is_some();
                if d.button([x + wide - 150.0, below, 150.0, 36.0], "Use default", set) {
                    open.doc.set(&self.library, &s.path, None);
                }
            }
            if edit {
                textbox::drain();
                open.typed = Some(TextBox::new(&value_now));
            }
        }
        let help_top = if locked { 214.0 } else { below + 48.0 };
        let help = [CHOSEN[0] + 2.0, help_top, CHOSEN[2] - 4.0, CHOSEN[1] + CHOSEN[3] - help_top];
        d.paragraph(&item.help, help, 16.0);
    }
}
