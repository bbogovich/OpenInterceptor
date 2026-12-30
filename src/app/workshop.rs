//! # The options' Mods and Packs pages
//!
//! Two lists with the same controls. *Mods* (addons and libraries) are switched on and off;
//! of the *packs* (campaigns) one is played. On both a new one can be made, and things taken
//! into it from its base: missions, rules, art, sounds. What that means on disk is
//! [`crate::content::workshop`]'s business; this module only shows it and reads the input.
//!
//! A mod or pack of the player's also opens in the mission editor ([`super::editor`]).
//!
//! The page is the engine's own, drawn with the campaign's skin, so that every campaign has it.
//! Leaving it reloads the content if anything was changed.

use super::editor::Editor;
use super::widgets::{button, contains, wrap, Input, ListView, Rect4};
use super::{AppContext, Next};
use crate::content::pack::{self, PackInfo, PackKind};
use crate::content::workshop::{self, New, Piece};
use macroquad::prelude::*;
use std::path::PathBuf;

/// The page's design size: all places below are in it.
pub const DESIGN: [f32; 2] = [1280.0, 720.0];
/// The most letters in a mod's name.
const LETTERS: usize = 40;
const ROW: f32 = 32.0;
const LIST: Rect4 = [40.0, 96.0, 700.0, 512.0];
const FACTS: Rect4 = [760.0, 96.0, 480.0, 512.0];
const FOOT: Rect4 = [40.0, 628.0, 1200.0, 42.0];

/// Which of the two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Mods,
    Packs,
}

impl Tab {
    /// What a new one of the list is.
    fn kind(self) -> PackKind {
        match self {
            Tab::Mods => PackKind::Addon,
            Tab::Packs => PackKind::Campaign,
        }
    }

    /// Whether a pack is in the list.
    fn lists(self, p: &PackInfo) -> bool {
        (p.kind == PackKind::Campaign) == (self == Tab::Packs)
    }
}

/// What the page shows.
enum View {
    List,
    /// A new one is being named; `base` counts the campaigns.
    New {
        name: String,
        base: usize,
    },
    /// What the base of the mod in `dir` offers.
    Pieces(Box<Pieces>),
    /// The missions of a mod or pack.
    Editor(Box<Editor>),
}

struct Pieces {
    title: String,
    dir: PathBuf,
    all: Vec<Piece>,
    groups: Vec<String>,
    /// The list of groups; its selected row is the group shown.
    group: ListView,
    list: ListView,
    /// The selected definition's text, and which piece (of `all`) it belongs to.
    text: (usize, String),
}

impl Pieces {
    /// The pieces of the group shown, as places in `all`.
    fn shown(&self) -> Vec<usize> {
        let group = self.groups.get(self.group.selected);
        (0..self.all.len()).filter(|i| Some(&self.all[*i].group) == group).collect()
    }
}

pub struct Workshop {
    tab: Tab,
    packs: Vec<PackInfo>,
    /// Packs that could not be read, and why.
    broken: Vec<String>,
    disabled: Vec<String>,
    list: ListView,
    view: View,
    message: String,
    /// The content must be loaded again when the page closes.
    changed: bool,
}

/// `id` switched on or off in the list of those that are off.
fn switch(disabled: &mut Vec<String>, id: &str) {
    let before = disabled.len();
    disabled.retain(|d| !d.eq_ignore_ascii_case(id));
    if disabled.len() == before {
        disabled.push(id.to_string());
    }
}

/// The campaign a mod or pack builds on: what things are taken from.
fn base_of(p: &PackInfo, playing: Option<&str>) -> Option<String> {
    let named = match p.kind {
        PackKind::Campaign => p.parent.as_deref(),
        _ => p.targets.first().map(String::as_str).filter(|t| *t != "*").or(playing),
    };
    named.map(str::to_string)
}

/// Shows a folder in the system's file browser.
fn show_folder(dir: &std::path::Path) -> Result<(), String> {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program).arg(dir).spawn().map(|_| ()).map_err(|e| format!("{program}: {e}"))
}

impl Workshop {
    pub fn new(ctx: &AppContext, tab: Tab) -> Workshop {
        let mut w = Workshop {
            tab,
            packs: Vec::new(),
            broken: Vec::new(),
            disabled: crate::cli::user_data_dir()
                .map(|d| crate::settings::Settings::load(&d).disabled_packs)
                .unwrap_or_default(),
            list: ListView::default(),
            view: View::List,
            message: String::new(),
            changed: false,
        };
        w.read(ctx);
        w
    }

    /// `--screen mods-new`, `packs-new`, `mods-take`: opened on that part (testbed).
    pub fn on(mut self, ctx: &AppContext, part: &str) -> Workshop {
        match part {
            "new" => self.view = self.blank(ctx),
            "take" => self.open_pieces(ctx),
            "edit" => {
                let own = |i: &usize| Self::own(ctx, &self.packs[*i]);
                self.list.selected = self.listed().iter().position(own).unwrap_or(0);
                self.open_editor(ctx);
            }
            _ => {}
        }
        self
    }

    /// Something went wrong while the content was loaded again.
    pub fn failed(&mut self, why: String) {
        match &mut self.view {
            View::Editor(e) => e.say(why),
            _ => self.message = why,
        }
    }

    /// Looks for the packs on disk.
    fn read(&mut self, ctx: &AppContext) {
        self.packs.clear();
        self.broken.clear();
        for dir in ctx.content.pack_dirs.iter().chain(&ctx.content.mods_dir) {
            for p in pack::discover(dir) {
                match p {
                    Ok(p) => self.packs.push(p),
                    Err(e) => self.broken.push(e),
                }
            }
        }
    }

    /// The packs of the list shown, as places in `packs`.
    fn listed(&self) -> Vec<usize> {
        (0..self.packs.len()).filter(|i| self.tab.lists(&self.packs[*i])).collect()
    }

    fn selected(&self) -> Option<&PackInfo> {
        self.listed().get(self.list.selected).map(|i| &self.packs[*i])
    }

    fn off(&self, p: &PackInfo) -> bool {
        self.disabled.iter().any(|d| d.eq_ignore_ascii_case(&p.id))
    }

    /// The pack lies in the player's own folder: only those are changed.
    fn own(ctx: &AppContext, p: &PackInfo) -> bool {
        ctx.content.mods_dir.as_ref().is_some_and(|m| p.dir.parent() == Some(m.as_path()))
    }

    fn campaigns(&self) -> Vec<&PackInfo> {
        pack::campaigns(&self.packs)
    }

    /// An empty form, its base the campaign being played.
    fn blank(&self, ctx: &AppContext) -> View {
        while get_char_pressed().is_some() {} // (typed before the form opened)
        let base = self.campaigns().iter().position(|p| Some(&p.id) == ctx.content.campaign.as_ref());
        View::New { name: String::new(), base: base.unwrap_or(0) }
    }

    fn open_pieces(&mut self, ctx: &AppContext) {
        let Some(p) = self.selected().filter(|p| Self::own(ctx, p)).cloned() else { return };
        let Some(base) = base_of(&p, ctx.content.campaign.as_deref()) else {
            self.message = format!("{} builds on no other campaign", p.name);
            return;
        };
        let chain = match pack::chain(&self.packs, &base) {
            Ok(c) => c,
            Err(e) => {
                self.message = e;
                return;
            }
        };
        let from: Vec<&PackInfo> = chain.iter().filter_map(|id| self.packs.iter().find(|p| &p.id == id)).collect();
        let all = workshop::find(&from);
        let mut groups: Vec<String> = all.iter().map(|p| p.group.clone()).collect();
        groups.dedup(); // (`find` sorts by group)
        let group = groups.iter().position(|g| g == "missions").unwrap_or(0);
        let title = format!("{} - from {base}", p.name);
        self.view = View::Pieces(Box::new(Pieces {
            title,
            dir: p.dir,
            all,
            groups,
            group: ListView::at(group),
            list: ListView::default(),
            text: (usize::MAX, String::new()),
        }));
    }

    fn open_editor(&mut self, ctx: &AppContext) {
        let Some(p) = self.selected().filter(|p| Self::own(ctx, p)).cloned() else { return };
        // A campaign of its own builds on nothing.
        let base = match base_of(&p, ctx.content.campaign.as_deref()) {
            Some(base) => match pack::chain(&self.packs, &base) {
                Ok(chain) => chain,
                Err(e) => {
                    self.message = e;
                    return;
                }
            },
            None => Vec::new(),
        };
        let base: Vec<PackInfo> =
            base.iter().filter_map(|id| self.packs.iter().find(|p| &p.id == id)).cloned().collect();
        match Editor::new(ctx, &p, &base) {
            Ok(editor) => {
                self.message.clear();
                self.view = View::Editor(Box::new(editor));
            }
            Err(e) => self.message = e,
        }
    }

    /// Whether the mission editor is shown: it is worked by the keyboard's focus too.
    pub fn editing(&self) -> bool {
        matches!(self.view, View::Editor(_))
    }

    /// Whether the mission editor's view in depth takes the arrow keys.
    pub fn wants_arrows(&self) -> bool {
        matches!(&self.view, View::Editor(e) if e.wants_arrows())
    }

    /// Whether the keys are being typed as text.
    pub fn typing(&self) -> bool {
        matches!(&self.view, View::Editor(e) if e.typing())
    }

    /// Switches the selected mod on or off, and remembers it.
    fn toggle(&mut self) {
        let Some(id) = self.selected().map(|p| p.id.clone()) else { return };
        let before = self.disabled.clone();
        switch(&mut self.disabled, &id);
        let Some(dir) = crate::cli::user_data_dir() else { return };
        let mut s = crate::settings::Settings::load(&dir);
        s.disabled_packs = self.disabled.clone();
        match s.save(&dir) {
            Ok(()) => self.changed = true,
            Err(e) => {
                self.disabled = before;
                self.message = e.to_string();
            }
        }
    }

    /// Makes what the form says, and shows it in the list.
    fn make(&mut self, ctx: &AppContext, name: &str, base: usize) -> bool {
        let Some(mods) = ctx.content.mods_dir.clone() else {
            self.message = "There is no folder for mods on this computer".into();
            return false;
        };
        let Some(b) = self.campaigns().get(base).copied() else { return false };
        let requires_original = b.requires_original;
        let new = New { name: name.to_string(), kind: self.tab.kind(), base: b.id.clone(), requires_original };
        let taken: Vec<String> = self.packs.iter().map(|p| p.id.clone()).collect();
        match workshop::create(&mods, &new, &taken) {
            Ok(dir) => {
                self.message = format!("Made {}", dir.display());
                self.changed = true;
                self.read(ctx);
                let at = self.listed().iter().position(|i| self.packs[*i].dir == dir);
                self.list.selected = at.unwrap_or(0);
                true
            }
            Err(e) => {
                self.message = e;
                false
            }
        }
    }

    /// One frame.
    pub fn frame(&mut self, ctx: &mut AppContext) -> Next {
        use crate::input::gamepad::Button;
        super::console_idle(ctx, "menu");
        clear_background(ctx.ui.colour("background"));
        if let View::Editor(editor) = &mut self.view {
            let mut d = Drawer::new(ctx);
            let left = editor.frame(ctx, &mut d);
            self.changed |= editor.changed;
            let flight = editor.take_flight();
            if left {
                self.view = View::List;
            }
            return flight.map_or(Next::Stay, Next::TestFlight);
        }
        let raw = ctx.devices.read(&mut ctx.bindings);
        let key = |k: &str, b: Button| raw.pressed.contains(k) || raw.pad_pressed(b);
        let up_down = key("down", Button::DpadDown) as isize - key("up", Button::DpadUp) as isize;
        let left_right = key("right", Button::DpadRight) as isize - key("left", Button::DpadLeft) as isize;
        let enter = key("enter", Button::A) || raw.pressed.contains("kpenter");
        let back = key("escape", Button::B);
        let title = match self.tab {
            Tab::Mods => "MODS",
            Tab::Packs => "PACKS",
        };
        let d = Drawer::new(ctx);
        d.text(title, 40.0, 60.0, 38.0, "accent");
        d.text(&d.cut(&self.message, 1200.0, 17.0), 40.0, 700.0, 17.0, "accent");
        // Taken out while it is worked on, so that `self` is free.
        let view = std::mem::replace(&mut self.view, View::List);
        let (view, next) = match view {
            View::List => self.frame_list(ctx, &d, [up_down, left_right], enter, back),
            View::New { name, base } => (self.frame_new(ctx, &d, name, base, left_right, enter, back), Next::Stay),
            View::Pieces(p) => (self.frame_pieces(&d, p, [up_down, left_right], enter, back), Next::Stay),
            View::Editor(e) => (View::Editor(e), Next::Stay), // (drawn above)
        };
        self.view = view;
        next
    }

    /// The list of mods or packs.
    fn frame_list(&mut self, ctx: &AppContext, d: &Drawer, step: [isize; 2], enter: bool, back: bool) -> (View, Next) {
        let other = match self.tab {
            Tab::Mods => (Tab::Packs, "Packs"),
            Tab::Packs => (Tab::Mods, "Mods"),
        };
        if d.button([1080.0, 30.0, 160.0, 38.0], other.1, true) || step[1] != 0 {
            (self.tab, self.list) = (other.0, ListView::default());
            self.message.clear();
        }
        let listed = self.listed();
        let playing = ctx.content.campaign.clone();
        let rows: Vec<(String, String, &str)> = listed
            .iter()
            .map(|i| {
                let p = &self.packs[*i];
                let (mark, colour) = match self.tab {
                    Tab::Mods if self.off(p) => ("[  ]", "dim"),
                    Tab::Mods => ("[x]", "text"),
                    Tab::Packs if playing.as_ref() == Some(&p.id) => ("(o)", "text"),
                    Tab::Packs => ("(  )", "text"),
                };
                (format!("{mark}  {}", p.name), p.version.clone(), colour)
            })
            .collect();
        let double = d.list(LIST, &rows, &mut self.list, step[0]);
        if rows.is_empty() {
            d.text("None yet.", LIST[0] + 18.0, LIST[1] + 34.0, 19.0, "dim");
        }
        let chosen = self.selected().cloned();
        let own = chosen.as_ref().is_some_and(|p| Self::own(ctx, p));
        d.panel(FACTS);
        let mut facts = String::new();
        if let Some(p) = &chosen {
            let names = |ids: &[String]| if ids.is_empty() { "every campaign".to_string() } else { ids.join(", ") };
            facts = format!("{}\n\nId: {}\n", p.name, p.id);
            facts += &match (&p.parent, p.kind) {
                (Some(b), _) => format!("Extends: {b}\n"),
                (None, PackKind::Campaign) => "A campaign of its own\n".into(),
                (None, PackKind::Library) => "A library: loaded when a mod needs it\n".into(),
                (None, PackKind::Addon) => format!("For: {}\n", names(&p.targets)),
            };
            if !p.depends.is_empty() {
                facts += &format!("Needs: {}\n", p.depends.join(", "));
            }
            if p.requires_original {
                facts += "Needs the original game's data\n";
            }
            facts += &format!("\n{}\n\n{}", p.description, p.dir.display());
            if !own {
                facts +=
                    "\n\nIt came with the game, so it is not changed here. Make one of your own that builds on it.";
            }
        }
        for b in &self.broken {
            facts += &format!("\n\nCannot be read: {b}");
        }
        d.paragraph(&facts, FACTS, 18.0);
        let can_play = chosen.as_ref().is_some_and(|p| !p.requires_original || ctx.content.original.is_some());
        let (act, new) = match self.tab {
            Tab::Mods => ("On / Off", "New mod"),
            Tab::Packs => ("Play this", "New pack"),
        };
        let can_act = chosen.is_some() && (self.tab == Tab::Mods || can_play);
        let has_folder = chosen.is_some();
        let hit = d.buttons(&[
            ("Back", true),
            (act, can_act),
            (new, !self.campaigns().is_empty()),
            ("Take from base", own),
            ("Show folder", has_folder),
            ("Edit missions", own),
        ]);
        if back || hit == Some(0) {
            // Loaded again at the level it was played at.
            let r = &ctx.content.rules;
            let next = if self.changed {
                Next::Reload { campaign: playing, difficulty: r.difficulty_levels.get(r.difficulty).cloned() }
            } else {
                Next::Menu
            };
            return (View::List, next);
        }
        if can_act && (hit == Some(1) || enter || double) {
            match (self.tab, chosen) {
                (Tab::Packs, Some(p)) => {
                    return (View::List, Next::Reload { campaign: Some(p.id), difficulty: None });
                }
                _ => self.toggle(),
            }
        } else if hit == Some(2) {
            self.message.clear();
            return (self.blank(ctx), Next::Stay);
        } else if hit == Some(3) {
            self.message.clear();
            self.open_pieces(ctx);
            return (std::mem::replace(&mut self.view, View::List), Next::Stay);
        } else if hit == Some(5) {
            self.open_editor(ctx);
            return (std::mem::replace(&mut self.view, View::List), Next::Stay);
        } else if hit == Some(4) {
            if let Some(Err(e)) = chosen.map(|p| show_folder(&p.dir)) {
                self.message = e;
            }
        }
        (View::List, Next::Stay)
    }

    /// The form for a new one.
    #[allow(clippy::too_many_arguments)] // (a frame's input, spelled out)
    fn frame_new(
        &mut self,
        ctx: &AppContext,
        d: &Drawer,
        mut name: String,
        mut base: usize,
        step: isize,
        enter: bool,
        back: bool,
    ) -> View {
        while let Some(ch) = get_char_pressed() {
            if !ch.is_control() && name.chars().count() < LETTERS {
                name.push(ch);
            }
        }
        if is_key_pressed(KeyCode::Backspace) {
            name.pop();
        }
        let r = [240.0, 150.0, 800.0, 400.0];
        d.panel(r);
        let what = if self.tab == Tab::Mods { "New mod" } else { "New pack" };
        d.text(what, 270.0, 200.0, 28.0, "accent");
        d.text("Name", 270.0, 262.0, 19.0, "dim");
        let caret = if get_time().fract() < 0.6 { "|" } else { "" };
        d.box_of([430.0, 236.0, 570.0, 38.0]);
        d.text(&format!("{name}{caret}"), 442.0, 262.0, 20.0, "text");
        d.text("Folder", 270.0, 316.0, 19.0, "dim");
        let id = workshop::id_from(&name);
        d.text(if id.is_empty() { "-" } else { &id }, 442.0, 316.0, 20.0, "text");
        d.text(if self.tab == Tab::Mods { "Changes" } else { "Extends" }, 270.0, 370.0, 19.0, "dim");
        let bases: Vec<(String, bool)> =
            self.campaigns().iter().map(|p| (p.name.clone(), p.requires_original)).collect();
        let n = bases.len().max(1);
        if d.button([430.0, 346.0, 38.0, 36.0], "<", n > 1) || step < 0 {
            base = (base + n - 1) % n;
        }
        if d.button([962.0, 346.0, 38.0, 36.0], ">", n > 1) || step > 0 {
            base = (base + 1) % n;
        }
        if let Some((b, original)) = bases.get(base) {
            d.text(b, 484.0, 370.0, 20.0, "text");
            let about = match (self.tab, original) {
                (Tab::Mods, _) => {
                    "A mod changes a campaign: new missions, other weapons, other art. Several can be on."
                }
                (Tab::Packs, false) => {
                    "A pack is a campaign of its own. It starts as a copy of this one and changes it."
                }
                (Tab::Packs, true) => {
                    "A pack is a campaign of its own. This one needs the original game's data to play."
                }
            };
            d.paragraph(about, [262.0, 400.0, 740.0, 100.0], 18.0);
        }
        let made = d.button([600.0, 490.0, 190.0, 40.0], "Create", !id.is_empty()) || (enter && !id.is_empty());
        if made && self.make(ctx, &name, base) {
            return View::List;
        }
        if d.button([810.0, 490.0, 190.0, 40.0], "Cancel", true) || back {
            return View::List;
        }
        View::New { name, base }
    }

    /// What the base offers.
    fn frame_pieces(&mut self, d: &Drawer, mut p: Box<Pieces>, step: [isize; 2], enter: bool, back: bool) -> View {
        d.text(&p.title, 220.0, 60.0, 22.0, "text");
        // The groups at the left: left and right step through them.
        let before = p.group.selected;
        let rows: Vec<(String, String, &str)> = p
            .groups
            .iter()
            .map(|g| {
                let n = p.all.iter().filter(|x| &x.group == g).count();
                (g.replace('_', " "), n.to_string(), "text")
            })
            .collect();
        let left = [40.0, 96.0, 270.0, 512.0];
        d.list(left, &rows, &mut p.group, step[1]);
        if p.group.selected != before {
            p.list = ListView::default();
        }
        let shown = p.shown();
        let rows: Vec<(String, String, &str)> = shown
            .iter()
            .map(|i| {
                let has = workshop::has(&p.dir, &p.all[*i]);
                let name = p.all[*i].name.split_once('/').map_or(p.all[*i].name.as_str(), |(_, n)| n);
                (name.to_string(), if has { "in the mod" } else { "" }.to_string(), if has { "accent" } else { "text" })
            })
            .collect();
        let double = d.list([324.0, 96.0, 420.0, 512.0], &rows, &mut p.list, step[0]);
        let chosen = shown.get(p.list.selected).copied();
        if let Some(i) = chosen.filter(|i| *i != p.text.0) {
            p.text = (i, workshop::text_of(&p.all[i]));
        }
        d.panel(FACTS);
        d.lines(&p.text.1, FACTS, 14.0);
        let can = chosen.is_some_and(|i| !workshop::has(&p.dir, &p.all[i]));
        let hit = d.buttons(&[("Back", true), ("Take it", can), ("Show folder", true)]);
        if back || hit == Some(0) {
            return View::List;
        }
        if let Some(i) = chosen.filter(|_| can && (hit == Some(1) || enter || double)) {
            match workshop::take(&p.dir, &p.all[i]) {
                Ok(files) => {
                    self.message = format!("Taken: {}", files.join(", "));
                    self.changed = true;
                }
                Err(e) => self.message = e,
            }
        }
        if hit == Some(2) {
            if let Err(e) = show_folder(&p.dir) {
                self.message = e;
            }
        }
        View::Pieces(p)
    }
}

/// Draws in the page's design units.
pub(super) struct Drawer<'a> {
    ctx: &'a AppContext,
    /// The mouse and keys its controls answer to. (A page under a question has none.)
    pub input: Input,
    origin: Vec2,
    scale: f32,
}

impl<'a> Drawer<'a> {
    pub(super) fn new(ctx: &'a AppContext) -> Drawer<'a> {
        let (w, h) = (screen_width(), screen_height());
        let scale = (w / DESIGN[0]).min(h / DESIGN[1]);
        let origin = vec2((w - DESIGN[0] * scale) * 0.5, (h - DESIGN[1] * scale) * 0.5);
        Drawer { ctx, input: ctx.input, origin, scale }
    }

    pub(super) fn rect(&self, r: Rect4) -> Rect4 {
        let s = self.scale;
        [self.origin.x + r[0] * s, self.origin.y + r[1] * s, r[2] * s, r[3] * s]
    }

    /// A point of the window in the page's units.
    pub(super) fn design(&self, p: Vec2) -> glam::Vec2 {
        let d = (p - self.origin) / self.scale;
        glam::vec2(d.x, d.y)
    }

    /// Window pixels per unit of the page.
    pub(super) fn scale(&self) -> f32 {
        self.scale
    }

    pub(super) fn panel(&self, r: Rect4) {
        let [x, y, w, h] = self.rect(r);
        self.ctx.ui.panel(x, y, w, h);
    }

    /// An outlined field.
    pub(super) fn box_of(&self, r: Rect4) {
        let [x, y, w, h] = self.rect(r);
        draw_rectangle_lines(x, y, w, h, 1.5, self.ctx.ui.colour("border"));
    }

    pub(super) fn text(&self, s: &str, x: f32, y: f32, size: f32, role: &str) {
        let [x, y, ..] = self.rect([x, y, 0.0, 0.0]);
        self.ctx.ui.text(s, x, y, size * self.scale, role);
    }

    /// `s` cut to `width`.
    pub(super) fn cut(&self, s: &str, width: f32, size: f32) -> String {
        cut(s, width, &|t| self.ctx.ui.measure(t, size * self.scale) / self.scale)
    }

    pub(super) fn button(&self, r: Rect4, label: &str, enabled: bool) -> bool {
        button(&self.ctx.ui, &self.input, self.rect(r), label, enabled)
    }

    /// The row of buttons at the foot; which was clicked.
    pub(super) fn buttons(&self, labels: &[(&str, bool)]) -> Option<usize> {
        // Up to five have the width of five.
        let each = (FOOT[2] + 10.0) / labels.len().max(5) as f32;
        let place = |i: usize| [FOOT[0] + i as f32 * each, FOOT[1], each - 10.0, FOOT[3]];
        let mut hit = None;
        for (i, (label, enabled)) in labels.iter().enumerate() {
            if self.button(place(i), label, *enabled) {
                hit = Some(i);
            }
        }
        hit
    }

    /// The width of `s` in the page's units.
    pub(super) fn measure(&self, s: &str, size: f32) -> f32 {
        self.ctx.ui.measure(s, size * self.scale) / self.scale
    }

    /// Starts the next group of controls, which Tab goes to.
    pub(super) fn group(&self) {
        self.ctx.ui.focus.group(None);
    }

    /// A line under the chosen one of a row of tabs.
    pub(super) fn mark(&self, r: Rect4) {
        let [x, y, w, h] = self.rect([r[0], r[1] + r[3] - 4.0, r[2], 4.0]);
        draw_rectangle(x, y, w, h, self.ctx.ui.colour("accent"));
    }

    /// Wrapped text inside `r`.
    pub(super) fn paragraph(&self, s: &str, r: Rect4, size: f32) {
        let measure = |t: &str| self.ctx.ui.measure(t, size * self.scale) / self.scale;
        let lines: Vec<String> = s.lines().flat_map(|l| wrap(l, r[2] - 36.0, &measure)).collect();
        self.put(&lines, r, size);
    }

    /// Lines as they are, cut at the edge.
    fn lines(&self, s: &str, r: Rect4, size: f32) {
        let lines: Vec<String> = s.lines().map(|l| self.cut(l, r[2] - 36.0, size)).collect();
        self.put(&lines, r, size);
    }

    fn put(&self, lines: &[String], r: Rect4, size: f32) {
        let step = size * 1.35;
        for (i, l) in lines.iter().take(((r[3] - 40.0) / step) as usize).enumerate() {
            self.text(l, r[0] + 18.0, r[1] + 20.0 + size + i as f32 * step, size, "text");
        }
    }

    /// A scrolling list: `(name, value at the right, colour)`. The mouse, its wheel and `step`
    /// move the selection. Returns whether the selected row was clicked again.
    pub(super) fn list(&self, r: Rect4, rows: &[(String, String, &str)], view: &mut ListView, step: isize) -> bool {
        self.panel(r);
        let fit = ((r[3] - 36.0) / ROW) as usize;
        let input = &self.input;
        view.fit(rows.len(), fit);
        if step != 0 {
            view.step(step, rows.len(), fit);
        }
        if input.wheel != 0.0 && contains(self.rect(r), input.mouse) {
            view.scroll(if input.wheel > 0.0 { -1 } else { 1 }, rows.len(), fit);
        }
        let mut again = false;
        for (k, (name, value, role)) in rows.iter().enumerate().skip(view.first).take(fit) {
            let at = [r[0] + 10.0, r[1] + 20.0 + (k - view.first) as f32 * ROW, r[2] - 20.0, ROW];
            // (The keyboard's focus selects the row it comes to; see `super::focus`.)
            let more = [k == view.first && k > 0, k + 1 == view.first + fit && k + 1 < rows.len()];
            if self.ctx.ui.focus.row(self.rect(at), view.selected == k, more) {
                view.selected = k;
            }
            if input.clicked_in(self.rect(at)) {
                again = view.selected == k;
                view.selected = k;
            }
            if view.selected == k {
                let [x, y, w, h] = self.rect(at);
                draw_rectangle(x, y, w, h, self.ctx.ui.colour("highlight"));
            }
            let wide = self.ctx.ui.measure(value, 15.0 * self.scale) / self.scale;
            let name = self.cut(name, at[2] - wide - 30.0, 18.0);
            self.text(&name, at[0] + 10.0, at[1] + 22.0, 18.0, role);
            self.text(value, at[0] + at[2] - wide - 10.0, at[1] + 21.0, 15.0, "dim");
        }
        if rows.len() > fit {
            // Where in the list it is.
            let (n, h) = (rows.len() as f32, r[3] - 36.0);
            let y = r[1] + 20.0 + h * view.first as f32 / n;
            let [x, y, w, h] = self.rect([r[0] + r[2] - 7.0, y, 3.0, h * fit as f32 / n]);
            draw_rectangle(x, y, w, h, self.ctx.ui.colour("border"));
        }
        again
    }
}

/// `s`, or as much of it as fits `width` with `..` after it.
fn cut(s: &str, width: f32, measure: &dyn Fn(&str) -> f32) -> String {
    if measure(s) <= width {
        return s.to_string();
    }
    let mut out = s.to_string();
    while !out.is_empty() && measure(&format!("{out}..")) > width {
        out.pop();
    }
    out + ".."
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(text: &str) -> PackInfo {
        PackInfo::parse(text, std::path::Path::new("/x")).unwrap()
    }

    #[test]
    fn a_mod_is_switched_off_and_on_again() {
        let mut off = vec!["Other".to_string()];
        switch(&mut off, "darts");
        assert_eq!(off, ["Other", "darts"]);
        switch(&mut off, "DARTS");
        assert_eq!(off, ["Other"], "ids do not mind the case");
    }

    #[test]
    fn a_mod_takes_from_what_it_changes_and_a_pack_from_its_parent() {
        assert_eq!(base_of(&info("id: a\ntargets: [war]\n"), Some("default")).as_deref(), Some("war"));
        assert_eq!(base_of(&info("id: a\ntargets: ['*']\n"), Some("default")).as_deref(), Some("default"));
        assert_eq!(base_of(&info("id: a\n"), Some("default")).as_deref(), Some("default"));
        assert_eq!(base_of(&info("id: a\nkind: campaign\nparent: war\n"), None).as_deref(), Some("war"));
        assert_eq!(base_of(&info("id: a\nkind: campaign\n"), Some("default")), None);
        assert!(Tab::Mods.lists(&info("id: a\nkind: library\n")) && !Tab::Packs.lists(&info("id: a\n")));
    }

    #[test]
    fn long_text_is_cut_to_its_place() {
        let width = |s: &str| s.chars().count() as f32;
        assert_eq!(cut("abc", 3.0, &width), "abc");
        assert_eq!(cut("abcdefgh", 5.0, &width), "abc..");
    }
}
