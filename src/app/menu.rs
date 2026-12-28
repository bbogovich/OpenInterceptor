//! # The main menu (Stage 6.2)
//!
//! A campaign with a strategy layer opens here rather than on the testbed launcher:
//! the campaign's title over a starfield, its showcase ship turning behind the menu,
//! and its music's `menu` state (else `strategy`). The look is pack data
//! ([`crate::content::front::MenuDef`]); the drawing goes through the campaign's skin.
//!
//! Two pages: the main items (continue, new campaign, battles & tools, options, credits,
//! quit) and the options (campaign, difficulty, physics, music and effects volume),
//! changed with Left/Right. The item lists and the volume step are pure, so they are
//! tested; the screen only reads input and draws.
//!
//! A pack can lay the menu and its options out as screens of its own
//! (`campaign.menu.screen`, `options_screen`, `load_screen`); they are drawn by [`super::pages`].

use super::launcher::{step_campaign, step_difficulty};
use super::pages::{Facts, Look, Page, Row};
use super::saves::{slot_of_row, Slots};
use super::{AppContext, Next};
use crate::content::screens::UiAction;
use crate::render::camera::SpaceCamera;
use glam::{Quat, Vec3};
use macroquad::prelude::*;

/// A main-page item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Continue,
    NewCampaign,
    /// The save slots (when any slot has a save).
    Load,
    /// The testbed launcher: scenarios, missions, the simulator, the viewers.
    Battles,
    /// The simulator's setup screen (a pack's own menu only).
    Simulator,
    /// The campaign's opening film or cutscene again (a pack's own menu only).
    Intro,
    Options,
    Credits,
    Quit,
}

/// An options-page row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Campaign,
    Difficulty,
    Physics,
    Music,
    Effects,
    Fullscreen,
    /// The campaign's own screens, or everything on one.
    Layout,
    /// The tablet console on or off, and (only to be read) its address and code.
    Tablet,
    TabletAddress,
    Controls,
    Back,
    /// The lists of mods and of packs ([`super::workshop`]).
    Mods,
    Packs,
}

/// The main page's items: Continue only when the automatic save exists, Load game
/// only when a chosen slot holds a save.
pub fn items(has_save: bool, has_slots: bool) -> Vec<Item> {
    let mut v = Vec::with_capacity(7);
    if has_save {
        v.push(Item::Continue);
    }
    v.push(Item::NewCampaign);
    if has_slots {
        v.push(Item::Load);
    }
    v.extend([Item::Battles, Item::Options, Item::Credits, Item::Quit]);
    v
}

/// The item a pack's menu button names (`title(<item>)`, checked at load).
pub fn item_named(name: &str) -> Item {
    match name {
        "continue" => Item::Continue,
        "new" => Item::NewCampaign,
        "load" => Item::Load,
        "battles" => Item::Battles,
        "simulator" => Item::Simulator,
        "options" => Item::Options,
        "intro" => Item::Intro,
        "credits" => Item::Credits,
        _ => Item::Quit,
    }
}

/// The options rows: the layout only when the campaign has screens of its own (`layouts`),
/// campaign only when there is more than one, `address` when the tablet
/// console has one (or a problem) to show, physics only when the
/// level allows Simple physics.
pub fn settings(campaigns: usize, simple_allowed: bool, layouts: bool, address: bool) -> Vec<Setting> {
    let mut v = Vec::with_capacity(SETTINGS_ROWS);
    if campaigns > 1 {
        v.push(Setting::Campaign);
    }
    v.push(Setting::Difficulty);
    if simple_allowed {
        v.push(Setting::Physics);
    }
    v.extend([Setting::Music, Setting::Effects, Setting::Fullscreen]);
    if layouts {
        v.push(Setting::Layout);
    }
    v.push(Setting::Tablet);
    if address {
        v.push(Setting::TabletAddress);
    }
    v.extend([Setting::Controls, Setting::Back, Setting::Mods, Setting::Packs]);
    v
}

/// The options rows for the game as it is now.
fn options_rows(ctx: &AppContext) -> Vec<Setting> {
    let address = ctx.console.is_some() || ctx.console_failed;
    let r = &ctx.content.rules;
    settings(ctx.content.campaigns.len(), r.simple_physics_allowed(), r.strategy_screen.is_some(), address)
}

/// A volume one quarter up or down, clamped to 0..=1.
pub fn step_volume(v: f32, up: bool) -> f32 {
    let q = (v * 4.0).round() + if up { 1.0 } else { -1.0 };
    (q / 4.0).clamp(0.0, 1.0)
}

/// The text size that fits a line `width` wide at `size` into `room` pixels: `size`
/// itself if it fits, else scaled down — but never below half, to stay legible.
pub fn fit_size(width: f32, size: f32, room: f32) -> f32 {
    if width <= room || width <= 0.0 {
        size
    } else {
        (size * room.max(0.0) / width).max(size * 0.5)
    }
}

/// The music switch: (volume, volume to come back to) after it is pressed.
fn switched(volume: f32, before: f32) -> (f32, f32) {
    match volume {
        v if v > 0.0 => (0.0, v),
        // Off since before the menu opened: the settings' own default.
        _ if before <= 0.0 => (0.7, 0.0),
        _ => (before, 0.0),
    }
}

/// Moves a selection by one, wrapping.
fn wrap_step(i: usize, n: usize, down: bool) -> usize {
    let n = n.max(1);
    if down {
        (i + 1) % n
    } else {
        (i + n - 1) % n
    }
}

/// The main menu screen.
pub struct MainMenu {
    items: Vec<Item>,
    selected: usize,
    /// `Some(row)` on the options page.
    options: Option<usize>,
    spin: f32,
    pub error: Option<String>,
    /// Full screen now (the settings' choice; toggled from the options).
    fullscreen: bool,
    /// The campaign is played on the single-screen layout.
    single_screen: bool,
    /// `Some(row)` on the load page.
    load: Option<usize>,
    /// What is in the slots, read when the load page opens (not every frame).
    slots: Slots,
    /// The campaign id (for its save slots).
    campaign: String,
    /// The pack's own layouts of the menu and of its options.
    page: Option<Page>,
    options_page: Option<Page>,
    load_page: Option<Page>,
    /// The music's volume before `music_on` switched it off.
    muted: f32,
    /// Where the rows or buttons were drawn last frame, in window pixels: what the mouse
    /// points at.
    hits: Vec<[f32; 4]>,
}

/// The item a button of a pack's menu stands for.
fn button_item(action: &UiAction) -> Option<Item> {
    match action {
        UiAction::Title(name) => Some(item_named(name)),
        _ => None,
    }
}

/// The options row that `option(<name>)` steps.
fn setting_named(name: &str) -> Option<Setting> {
    Some(match name {
        "campaign" => Setting::Campaign,
        "difficulty" => Setting::Difficulty,
        "physics" => Setting::Physics,
        "music" => Setting::Music,
        "effects" => Setting::Effects,
        "fullscreen" => Setting::Fullscreen,
        "layout" => Setting::Layout,
        "controls" => Setting::Controls,
        "tablet" => Setting::Tablet,
        _ => return None,
    })
}

/// What the menu tells the page it is drawn with ([`Facts`]). It borrows the menu and the
/// game's state for the length of one drawing.
struct MenuFacts<'a> {
    menu: &'a MainMenu,
    ctx: &'a AppContext,
    rows: &'a [Setting],
}

impl Facts for MenuFacts<'_> {
    fn look(&self, action: &UiAction) -> Look {
        match action {
            UiAction::Title(name) => {
                let item = item_named(name);
                // Not lit while the options or the load list are open over it.
                let front = self.menu.options.is_none() && self.menu.load.is_none();
                let on = front && self.menu.items.get(self.menu.selected) == Some(&item);
                Look { usable: self.menu.enabled(self.ctx, item), on }
            }
            // The music switch is no row of its own; the others can be used when shown.
            UiAction::Option(name, _) => Look {
                usable: name == "music_on" || setting_named(name).is_some_and(|s| self.rows.contains(&s)),
                on: false,
            },
            _ => Look { usable: true, on: false },
        }
    }

    fn value(&self, name: &str) -> Option<String> {
        if name == "tablet_address" {
            let (address, code) = tablet_address(self.ctx);
            return Some([address, code.unwrap_or_default()].join("   ").trim().to_string());
        }
        setting_named(name).map(|s| self.menu.setting_text(self.ctx, s).1.unwrap_or_default())
    }

    fn level(&self, name: &str) -> f32 {
        let r = &self.ctx.content.rules;
        match name {
            "music" => self.ctx.music.volume,
            "music_on" => f32::from(self.ctx.music.volume > 0.0),
            "effects" => self.ctx.sounds.effects_volume,
            "fullscreen" => f32::from(self.menu.fullscreen),
            "layout" => f32::from(self.menu.single_screen),
            "tablet" => f32::from(self.ctx.console.is_some()),
            "physics" => f32::from(!self.ctx.simple_physics),
            "difficulty" => r.difficulty as f32 / r.difficulty_levels.len().saturating_sub(1).max(1) as f32,
            _ => 0.0,
        }
    }
}

/// Where to point the tablet and the code to type there; without a console, why there is
/// none (nothing when it is just off).
fn tablet_address(ctx: &AppContext) -> Row {
    match &ctx.console {
        Some(s) => (s.url.clone(), Some(format!("Code {}", s.code))),
        None if ctx.console_failed => (format!("Port {} cannot be used", ctx.console_port), None),
        None => (String::new(), None),
    }
}

/// The current campaign's name.
fn campaign_name(ctx: &AppContext) -> &str {
    let c = &ctx.content;
    let found = c.campaigns.iter().find(|(id, _)| Some(id.as_str()) == c.campaign.as_deref());
    found.map_or("OpenInterceptor", |(_, n)| n.as_str())
}

/// The most rows the options page has (its `Setting` list).
const SETTINGS_ROWS: usize = 13;

/// How many of them, the last, are buttons across the foot of the list: Back, Mods, Packs.
const FOOT_ROWS: usize = 3;

/// The options row to show after a reload: the one the change was made on, held to the
/// page's rows; the first when there was none (#144).
pub fn kept_row(before: Option<usize>, rows: usize) -> usize {
    before.unwrap_or(0).min(rows.saturating_sub(1))
}

impl MainMenu {
    /// Opens the main menu in the campaign's look.
    pub fn new(ctx: &AppContext) -> MainMenu {
        let id = ctx.content.campaign.clone().unwrap_or_default();
        let slots = Slots::read(ctx, &id);
        let has_save = slots.has(0);
        let has_slots = slots.any_chosen();
        // A pack's own menu: its buttons in the order written, those that can do nothing
        // now (no save, no opening film) left dark.
        let rules = &ctx.content.rules;
        let page = Page::find(ctx, rules.menu.screen.as_deref());
        let options_page = Page::find(ctx, rules.menu.options_screen.as_deref());
        let load_page = Page::find(ctx, rules.menu.load_screen.as_deref());
        let items = match &page {
            Some(p) => p.actions().filter_map(button_item).collect(),
            None => items(has_save, has_slots),
        };
        let fullscreen = crate::cli::user_data_dir().is_some_and(|d| crate::settings::Settings::load(&d).fullscreen);
        MainMenu {
            selected: items.iter().position(|i| *i != Item::Continue || has_save).unwrap_or(0),
            items,
            options: None,
            spin: 0.0,
            error: None,
            fullscreen,
            single_screen: super::single_screen(ctx),
            load: None,
            slots,
            campaign: id,
            page,
            options_page,
            load_page,
            muted: 0.0,
            hits: Vec::new(),
        }
    }

    /// The options page with row `row` selected (kept across a content reload, #144).
    pub fn on_options_at(mut self, row: usize) -> MainMenu {
        self.options = Some(kept_row(Some(row), SETTINGS_ROWS));
        self
    }

    /// Opens on the page named `options` or `load` (`--screen`); any other name: the menu.
    pub fn on_page(mut self, page: &str) -> MainMenu {
        match page {
            "options" => self.options = Some(0),
            "load" => self.load = Some(0),
            _ => {}
        }
        self
    }

    /// Whether an item can be chosen now.
    fn enabled(&self, ctx: &AppContext, item: Item) -> bool {
        match item {
            Item::Continue => self.slots.has(0),
            Item::Load => self.slots.used.contains(&true),
            Item::Intro => ctx.content.rules.intro_video.is_some() || ctx.content.rules.intro.is_some(),
            _ => true,
        }
    }

    /// The options row selected, when the options page is open.
    pub fn options_row(&self) -> Option<usize> {
        self.options
    }

    /// The design size of the page shown: what `--click`'s points are measured in.
    pub fn design(&self) -> [f32; 2] {
        self.shown().map_or([1280.0, 720.0], |p| p.design())
    }

    /// The pack's page on top, if it has one: the load page's own, the options', the menu's.
    fn shown(&self) -> Option<&Page> {
        match (self.load, self.options) {
            (Some(_), _) => self.load_page.as_ref().or(self.page.as_ref()),
            (None, Some(_)) => self.options_page.as_ref(),
            (None, None) => self.page.as_ref(),
        }
    }

    /// One frame.
    pub fn frame(&mut self, ctx: &mut AppContext) -> Next {
        super::console_idle(ctx, "menu");
        let raw = ctx.devices.read(&mut ctx.bindings);
        let pressed = |k: &str| raw.pressed.contains(k);
        let pad = |b| raw.pad_pressed(b);
        use crate::input::gamepad::Button;
        let (up, down) = (pressed("up") || pad(Button::DpadUp), pressed("down") || pad(Button::DpadDown));
        let (left, right) = (pressed("left") || pad(Button::DpadLeft), pressed("right") || pad(Button::DpadRight));
        let mut enter = pressed("enter") || pressed("kpenter") || pad(Button::A) || pad(Button::Start);
        // The mouse: moving over a row selects it, a click chooses it (on the options page
        // the right button steps back, as Left does).
        let mouse = ctx.input.mouse;
        let over = self.hits.iter().position(|r| super::widgets::contains(*r, mouse));
        let left_click = ctx.input.clicked;
        let right_click = is_mouse_button_pressed(MouseButton::Right) && self.options.is_some();
        let mut left = left;
        // On a page laid out by the pack a click may be on one of its buttons.
        // (Without a page of its own the load list lies over the menu, whose buttons then rest.)
        let live = left_click && (self.load.is_none() || self.load_page.is_some());
        let button = self.shown().filter(|_| live).and_then(|p| p.at(mouse)).cloned();
        if let Some(k) = over.filter(|_| left_click || right_click || ctx.input.moved) {
            match (&mut self.load, &mut self.options) {
                (Some(row), _) | (None, Some(row)) => *row = k,
                (None, None) => self.selected = k,
            }
            enter |= left_click;
            left |= right_click;
        }
        let back = pressed("escape") || pad(Button::Back) || pad(Button::B);
        // Music: the set's `menu` state, else its `strategy` state.
        {
            let rules = &ctx.content.rules;
            let set = (!rules.music.is_empty()).then_some(0);
            let state = if rules.music.first().is_some_and(|m| m.states.iter().any(|(s, _)| s == "menu")) {
                "menu"
            } else {
                "strategy"
            };
            ctx.music.frame(&ctx.sounds, rules, set, state, get_time());
        }
        let rows = options_rows(ctx);
        if let Some(row) = self.load {
            // The load page: the automatic save and the slots; Enter loads one.
            let n = super::saves::SLOTS + 2; // the slots, the automatic save, then Back
            if up || down {
                self.load = Some(wrap_step(row, n, down));
            }
            if back || button == Some(UiAction::Back) || (enter && row == n - 1) {
                self.load = None;
            } else if enter && self.slots.used.get(row) == Some(&true) {
                return Next::LoadSlot { slot: slot_of_row(row) };
            }
            self.spin += get_frame_time() * 0.25;
            self.draw(ctx, &rows);
            return Next::Stay;
        }
        match button {
            Some(UiAction::Back) => {
                self.options = None;
                self.draw(ctx, &rows);
                return Next::Stay;
            }
            Some(UiAction::Option(name, forward)) => {
                if name == "music_on" {
                    self.switch_music(ctx);
                } else if let Some(next) = setting_named(&name).and_then(|s| self.change(ctx, s, forward)) {
                    return next;
                }
                self.draw(ctx, &rows);
                return Next::Stay;
            }
            _ => {}
        }
        match self.options {
            None => {
                if up || down {
                    // The next one that can be chosen (an unusable one is only dark).
                    for _ in 0..self.items.len() {
                        self.selected = wrap_step(self.selected, self.items.len(), down);
                        if self.enabled(ctx, self.items[self.selected]) {
                            break;
                        }
                    }
                }
                if back {
                    return Next::Quit;
                }
                if enter && self.items.get(self.selected).is_some_and(|i| self.enabled(ctx, *i)) {
                    match self.items[self.selected] {
                        Item::Continue => return Next::LoadCampaign,
                        Item::NewCampaign => return Next::NewCampaign,
                        Item::Load => {
                            self.slots = Slots::read(ctx, &self.campaign);
                            self.load = Some(0);
                        }
                        Item::Battles => return Next::Launcher,
                        Item::Simulator => return Next::Simulator,
                        Item::Intro => {
                            let r = &ctx.content.rules;
                            return match (&r.intro_video, &r.intro) {
                                (Some(v), _) => Next::Video { reference: v.clone() },
                                (None, Some(id)) => Next::Cutscene { id: id.clone() },
                                (None, None) => Next::Stay, // (not enabled)
                            };
                        }
                        Item::Options => self.options = Some(0),
                        Item::Credits => return Next::Credits,
                        Item::Quit => return Next::Quit,
                    }
                }
            }
            Some(row) => {
                let row = row.min(rows.len() - 1);
                if up || down {
                    let mut to = wrap_step(row, rows.len(), down);
                    if rows[to] == Setting::TabletAddress {
                        // Only to be read.
                        to = wrap_step(to, rows.len(), down);
                    }
                    self.options = Some(to);
                }
                if back || (enter && rows[row] == Setting::Back) {
                    self.options = None;
                } else if row + FOOT_ROWS >= rows.len() && !enter && (left || right) {
                    // The buttons at the foot lie side by side.
                    let first = rows.len() - FOOT_ROWS;
                    self.options = Some(first + wrap_step(row - first, FOOT_ROWS, right));
                } else if left || right || enter {
                    // Left steps back, right (and Enter) forward (#144).
                    if let Some(next) = self.change(ctx, rows[row], !left) {
                        return next;
                    }
                }
            }
        }
        self.spin += get_frame_time() * 0.25;
        self.draw(ctx, &rows);
        Next::Stay
    }

    /// Steps an options row on or back; `Some` when that leads to another screen.
    fn change(&mut self, ctx: &mut AppContext, setting: Setting, forward: bool) -> Option<Next> {
        match setting {
            Setting::Campaign => {
                let next = step_campaign(&ctx.content, forward)?;
                return Some(Next::Reload { campaign: Some(next), difficulty: None });
            }
            Setting::Difficulty => {
                let level = step_difficulty(&ctx.content, forward)?;
                return Some(Next::Reload { campaign: None, difficulty: Some(level) });
            }
            Setting::Physics => {
                ctx.simple_physics = !ctx.simple_physics;
                super::remember_physics(ctx.simple_physics);
            }
            Setting::Music => {
                ctx.music.volume = step_volume(ctx.music.volume, forward);
                super::remember_audio(ctx.music.volume, ctx.sounds.effects_volume);
            }
            Setting::Effects => {
                ctx.sounds.effects_volume = step_volume(ctx.sounds.effects_volume, forward);
                super::remember_audio(ctx.music.volume, ctx.sounds.effects_volume);
            }
            Setting::Fullscreen => {
                self.fullscreen = !self.fullscreen;
                set_fullscreen(self.fullscreen);
                super::remember_fullscreen(self.fullscreen);
            }
            Setting::Layout => {
                self.single_screen = !self.single_screen;
                super::remember_layout(ctx, self.single_screen);
            }
            Setting::Tablet => super::switch_console(ctx, ctx.console.is_none()),
            Setting::Controls => return Some(Next::Controls),
            Setting::Mods => return Some(Next::Workshop(super::workshop::Tab::Mods)),
            Setting::Packs => return Some(Next::Workshop(super::workshop::Tab::Packs)),
            Setting::TabletAddress | Setting::Back => {}
        }
        None
    }

    /// `option(music_on)`: the music off, or on again as loud as it was.
    fn switch_music(&mut self, ctx: &mut AppContext) {
        (ctx.music.volume, self.muted) = switched(ctx.music.volume, self.muted);
        super::remember_audio(ctx.music.volume, ctx.sounds.effects_volume);
    }

    /// Draws the page of the pack that is shown, with its rows. `false`: there is none.
    fn draw_page(&mut self, ctx: &AppContext, rows: &[Setting]) -> bool {
        let loading = self.load.is_some() && self.load_page.is_some();
        let own = self.options.is_some() && self.load.is_none() && self.options_page.is_some();
        // A load page that is a dialog lies over the menu.
        if loading && self.load_page.as_ref().is_some_and(Page::is_dialog) {
            if let Some(mut under) = self.page.take() {
                under.draw(ctx, &MenuFacts { menu: self, ctx, rows });
                self.page = Some(under);
            }
        }
        // Taken out while it is drawn, so that it can ask the menu (`self`) for its facts.
        let taken = match (loading, own) {
            (true, _) => self.load_page.take(),
            (_, true) => self.options_page.take(),
            _ => self.page.take(),
        };
        let Some(mut page) = taken else { return false };
        page.draw(ctx, &MenuFacts { menu: self, ctx, rows });
        self.hits.clear();
        if self.load.is_some() || self.options.is_some() {
            let labels = self.labels(ctx, rows);
            let selected = self.load.or(self.options).map_or(0, |r| r.min(labels.len() - 1));
            let drawn = page.list().and_then(|(wd, layout)| {
                if self.load.is_some() {
                    return super::pages::draw_rows(ctx, wd, &layout, &labels, selected);
                }
                // The options: the rows, and below them the buttons.
                let (rows, foot) = labels.split_at(labels.len() - FOOT_ROWS);
                let [x, y, w, h] = wd.rect;
                let above = crate::content::screens::WidgetDef {
                    rect: [x, y, w, h - super::pages::FOOTER - 4.0],
                    ..wd.clone()
                };
                let mut hits = super::pages::draw_rows(ctx, &above, &layout, rows, selected)?;
                let names: Vec<&str> = foot.iter().map(|(n, _)| n.as_str()).collect();
                let lit = selected.checked_sub(rows.len());
                hits.extend(super::pages::draw_footer(ctx, wd, &layout, &names, lit));
                Some(hits)
            });
            match drawn {
                Some(hits) => self.hits = hits,
                None => {
                    // (Without a rectangle for them: the middle of the screen.)
                    let [w, h] = page.design();
                    let rect = page.list().map_or([w * 0.25, h * 0.25, w * 0.5, h * 0.5], |(wd, _)| wd.rect);
                    let r = page.layout().rect(rect);
                    // Ten lines: the most rows a page has, with its margins and the hint.
                    let line = (r[3] / 9.6).max(12.0);
                    self.draw_list(ctx, rows, [r[0] + 16.0, r[1] + line * 0.3, r[2]], line);
                }
            }
        } else {
            self.hits = page.title_hits(&self.items, button_item);
        }
        if let Some(e) = &self.error {
            ctx.ui.text_in(e, 12.0, screen_height() - 12.0, 18.0, RED);
        }
        match (loading, own) {
            (true, _) => self.load_page = Some(page),
            (_, true) => self.options_page = Some(page),
            _ => self.page = Some(page),
        }
        true
    }

    fn draw(&mut self, ctx: &mut AppContext, rows: &[Setting]) {
        if self.draw_page(ctx, rows) {
            return;
        }
        let content = &ctx.content;
        let r = &content.rules;
        let (sw, sh) = (screen_width(), screen_height());
        clear_background(ctx.ui.colour("background"));
        // The starfield and the showcase ship (else the first playable one), turning.
        let sun = Vec3::new(-0.5, 0.6, 0.6);
        let class = r
            .menu
            .showcase
            .as_deref()
            .and_then(|s| r.ship_id(s))
            .or_else(|| r.playable_ships().into_iter().next())
            .map(|id| r.ship(id));
        let radius = class
            .and_then(|c| ctx.renderer.models.get(content, &c.model, c.model_pack, c.model_scale))
            .map_or(20.0, |m| m.radius);
        // Looking straight ahead, with the ship off to the right so the menu has the left.
        let cam = SpaceCamera::new(
            Vec3::new(0.0, radius * 0.4, radius * 4.4),
            Quat::from_rotation_x(-0.08),
            0.8,
            sw / sh.max(1.0),
        );
        let at = Vec3::new(radius * 0.95 * (sw / sh.max(1.0)) / 1.33, 0.0, 0.0);
        ctx.renderer.draw_sky(&cam, r.menu.starfield_seed, sun);
        if let Some(c) = class {
            if let Some(model) = ctx.renderer.models.get(content, &c.model, c.model_pack, c.model_scale) {
                ctx.renderer.begin_solid(&cam, sun);
                ctx.renderer.draw_model(&cam, &model, at, Quat::from_rotation_y(self.spin), Vec3::ZERO);
            }
        }
        gl_use_default_material();
        set_default_camera();
        // Title.
        let ui = &ctx.ui;
        let name = campaign_name(ctx);
        let title = r.menu.title.as_deref().unwrap_or(name);
        let size = (sh * 0.08).clamp(32.0, 84.0);
        ui.text_in(title, sw * 0.06, sh * 0.2, size, ui.colour("text"));
        if let Some(sub) = &r.menu.subtitle {
            ui.text_in(sub, sw * 0.06 + 4.0, sh * 0.2 + size * 0.7, size * 0.38, ui.colour("border"));
        }
        let line = (sh * 0.055).clamp(28.0, 52.0);
        self.draw_list(ctx, rows, [sw * 0.06, sh * 0.34, (sw * 0.36).max(320.0)], line);
    }

    /// An options row's name and value.
    fn setting_text(&self, ctx: &AppContext, s: Setting) -> Row {
        let r = &ctx.content.rules;
        let on = |b: bool| if b { "On" } else { "Off" }.to_string();
        let percent = |v: f32| format!("{:.0} %", v * 100.0);
        let (name, value) = match s {
            Setting::Campaign => ("Campaign", Some(campaign_name(ctx).to_string())),
            Setting::Difficulty => {
                ("Difficulty", r.difficulty_levels.get(r.difficulty).map(|l| crate::content::label(l)))
            }
            Setting::Physics => ("Physics", Some(if ctx.simple_physics { "Simple" } else { "Realistic" }.to_string())),
            Setting::Music => ("Music", Some(percent(ctx.music.volume))),
            Setting::Effects => ("Effects", Some(percent(ctx.sounds.effects_volume))),
            Setting::Fullscreen => ("Full screen", Some(on(self.fullscreen))),
            Setting::Layout => {
                let layout = if self.single_screen { "Single screen" } else { "Campaign's screens" };
                ("Strategy layout", Some(layout.to_string()))
            }
            Setting::Tablet => ("Tablet console", Some(on(ctx.console.is_some()))),
            Setting::TabletAddress => return tablet_address(ctx),
            Setting::Controls => ("Controls...", None),
            Setting::Back => ("Back", None),
            Setting::Mods => ("Mods", None),
            Setting::Packs => ("Packs", None),
        };
        (name.to_string(), value)
    }

    /// The rows of the page shown: the save slots, the options or the main items.
    fn labels(&self, ctx: &AppContext, rows: &[Setting]) -> Vec<Row> {
        if self.load.is_some() {
            let mut v = self.slots.rows.clone();
            v.push(("Back".into(), None));
            return v;
        }
        if self.options.is_some() {
            return rows.iter().map(|s| self.setting_text(ctx, *s)).collect();
        }
        let name = |i: &Item| match i {
            Item::Continue => "Continue",
            Item::NewCampaign => "New campaign",
            Item::Load => "Load game",
            Item::Battles => "Battles & tools",
            Item::Simulator => "Simulator",
            Item::Intro => "Introduction",
            Item::Options => "Options",
            Item::Credits => "Credits",
            Item::Quit => "Quit",
        };
        self.items.iter().map(|i| (name(i).to_string(), None)).collect()
    }

    /// Draws the rows of the page shown in a skin panel: `at` is its left, top and width,
    /// `line` a row's height.
    fn draw_list(&mut self, ctx: &AppContext, rows: &[Setting], at: [f32; 3], line: f32) {
        let ui = &ctx.ui;
        let labels = self.labels(ctx, rows);
        let selected = self.load.or(self.options).map_or(self.selected, |r| r.min(labels.len() - 1));
        let [px, py, pw] = at;
        self.hits.clear();
        let ph = line * labels.len() as f32 + line * 0.6;
        ui.panel(px - 16.0, py - line * 0.3, pw, ph);
        for (i, (label, value)) in labels.iter().enumerate() {
            let y = py + i as f32 * line;
            let on = i == selected;
            self.hits.push([px - 6.0, y, pw - 20.0, line * 0.9]);
            if on {
                draw_rectangle(px - 6.0, y, pw - 20.0, line * 0.9, ui.colour("highlight"));
            }
            let colour = if on { ui.colour("text") } else { ui.colour("dim") };
            ui.text_in(label, px + 6.0, y + line * 0.66, line * 0.6, colour);
            if let Some(v) = value {
                let v = if on { format!("<  {v}  >") } else { v.clone() };
                // Right-aligned after the label; a value too long for the space left (a
                // long campaign name) is drawn smaller rather than over the label.
                let room = pw - 40.0 - (px + 6.0 + ui.measure(label, line * 0.6) + 24.0 - px);
                let size = fit_size(ui.measure(&v, line * 0.5), line * 0.5, room);
                let w = ui.measure(&v, size);
                ui.text_in(&v, px + pw - 40.0 - w, y + line * 0.64, size, ui.colour("accent"));
            }
        }
        let hint = if self.load.is_some() {
            "Enter: load    Esc: back"
        } else if self.options.is_some() {
            "Left/Right: change    Esc: back"
        } else {
            "Enter: choose    Esc: quit"
        };
        ui.text_in(hint, px, py + ph + 10.0 * line / 40.0, line * 0.45, ui.colour("dim"));
        if let Some(e) = &self.error {
            ui.text_in(e, px, screen_height() - 30.0, 18.0, RED);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_offers_continue_only_with_a_save() {
        assert_eq!(items(false, false)[0], Item::NewCampaign);
        assert_eq!(items(true, false)[0], Item::Continue);
        assert_eq!(items(true, false).len(), 6);
        assert!(items(false, true).contains(&Item::Load), "Load game when a slot holds a save");
        assert!(!items(true, false).contains(&Item::Load));
        assert_eq!(*items(false, false).last().unwrap(), Item::Quit);
    }

    #[test]
    fn every_title_item_has_its_menu_item() {
        let all: Vec<Item> = crate::content::screens::TITLE_ITEMS.iter().map(|n| item_named(n)).collect();
        for (k, i) in all.iter().enumerate() {
            assert!(!all[..k].contains(i), "{i:?} twice: a name fell through to Quit");
        }
    }

    #[test]
    fn the_music_switch_comes_back_as_loud_as_it_was() {
        assert_eq!(switched(0.5, 0.0), (0.0, 0.5));
        assert_eq!(switched(0.0, 0.5), (0.5, 0.0));
        assert_eq!(switched(0.0, 0.0).0, 0.7, "off from the start");
    }

    #[test]
    fn options_show_only_what_can_change() {
        assert_eq!(
            settings(1, false, false, false),
            vec![
                Setting::Difficulty,
                Setting::Music,
                Setting::Effects,
                Setting::Fullscreen,
                Setting::Tablet,
                Setting::Controls,
                Setting::Back,
                Setting::Mods,
                Setting::Packs
            ]
        );
        let all = settings(2, true, true, true);
        assert_eq!(all.len(), SETTINGS_ROWS, "the longest list");
        let tablet = all.iter().position(|s| *s == Setting::Tablet).unwrap();
        assert_eq!(all[tablet + 1], Setting::TabletAddress, "the address right under its switch");
        assert_eq!(settings(2, true, false, false)[..3], [Setting::Campaign, Setting::Difficulty, Setting::Physics]);
    }

    #[test]
    fn volumes_step_in_quarters_and_stop_at_the_ends() {
        assert_eq!(step_volume(0.7, true), 1.0, "0.7 rounds to 0.75, one up is 1.0");
        assert_eq!(step_volume(1.0, true), 1.0);
        assert_eq!(step_volume(0.25, false), 0.0);
        assert_eq!(step_volume(0.0, false), 0.0);
        assert_eq!(wrap_step(0, 3, false), 2);
        assert_eq!(wrap_step(2, 3, true), 0);
        assert_eq!(fit_size(100.0, 20.0, 150.0), 20.0, "fits: unchanged");
        assert_eq!(fit_size(200.0, 20.0, 150.0), 15.0, "scaled to the room");
        assert_eq!(fit_size(1000.0, 20.0, 150.0), 10.0, "never below half");
    }

    #[test]
    fn a_reload_keeps_the_options_row() {
        assert_eq!(kept_row(Some(2), 8), 2, "the difficulty row stays selected");
        assert_eq!(kept_row(Some(20), 8), 7);
        assert_eq!(kept_row(None, 8), 0);
    }
}
