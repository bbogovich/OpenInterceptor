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

use super::launcher::{step_campaign, step_difficulty};
use super::{AppContext, Next};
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
    Controls,
    Back,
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

/// How long ago a save was written, for the load page: "just now", "5 minutes ago",
/// "3 hours ago", "2 days ago".
pub fn age_text(secs: u64) -> String {
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} minutes ago", secs / 60),
        3600..=86399 => format!("{} hours ago", secs / 3600),
        _ => format!("{} days ago", secs / 86400),
    }
}

/// Each slot's age in seconds (`None`: empty), slot 0 the automatic save.
fn slot_ages(campaign: &str) -> Vec<Option<u64>> {
    (0..=super::strategy::SLOTS)
        .map(|s| {
            let path = super::strategy::slot_path(campaign, s)?;
            let modified = std::fs::metadata(path).ok()?.modified().ok()?;
            Some(modified.elapsed().map_or(0, |d| d.as_secs()))
        })
        .collect()
}

/// The options rows: campaign only when there is more than one, physics only when the
/// level allows Simple physics.
pub fn settings(campaigns: usize, simple_allowed: bool) -> Vec<Setting> {
    let mut v = Vec::with_capacity(6);
    if campaigns > 1 {
        v.push(Setting::Campaign);
    }
    v.push(Setting::Difficulty);
    if simple_allowed {
        v.push(Setting::Physics);
    }
    v.extend([Setting::Music, Setting::Effects, Setting::Fullscreen, Setting::Controls, Setting::Back]);
    v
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
    /// `Some(row)` on the load page.
    load: Option<usize>,
    /// The slots' ages, read when the load page opens (not every frame).
    ages: Vec<Option<u64>>,
    /// The campaign id (for its save slots).
    campaign: String,
    /// The pack's own layout (`campaign.menu.screen`), and its pictures.
    screen: Option<crate::content::screens::ScreenLayout>,
    images: super::images::Images,
    /// Where the rows or buttons were drawn last frame, in window pixels: what the mouse
    /// points at.
    hits: Vec<[f32; 4]>,
}

/// The item a button of a pack's menu stands for.
fn button_item(wd: &crate::content::screens::WidgetDef) -> Option<Item> {
    match &wd.action {
        Some(crate::content::screens::UiAction::Title(name)) => Some(item_named(name)),
        _ => None,
    }
}

/// The current campaign's name.
fn campaign_name(ctx: &AppContext) -> &str {
    let c = &ctx.content;
    let found = c.campaigns.iter().find(|(id, _)| Some(id.as_str()) == c.campaign.as_deref());
    found.map_or("OpenInterceptor", |(_, n)| n.as_str())
}

/// The most rows the options page has (its `Setting` list).
const SETTINGS_ROWS: usize = 8;

/// The options row to show after a reload: the one the change was made on, held to the
/// page's rows; the first when there was none (#144).
pub fn kept_row(before: Option<usize>, rows: usize) -> usize {
    before.unwrap_or(0).min(rows.saturating_sub(1))
}

impl MainMenu {
    pub fn new(ctx: &AppContext) -> MainMenu {
        let id = ctx.content.campaign.clone().unwrap_or_default();
        let ages = slot_ages(&id);
        let has_save = ages.first().is_some_and(Option::is_some);
        let has_slots = ages.iter().skip(1).any(Option::is_some);
        // A pack's own menu: its buttons in the order written, those that can do nothing
        // now (no save, no opening film) left dark.
        let rules = &ctx.content.rules;
        let screen = rules.menu.screen.as_ref().and_then(|id| rules.screens.iter().find(|s| &s.id == id)).cloned();
        let items = match &screen {
            Some(s) => s.items.iter().filter_map(button_item).collect(),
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
            load: None,
            ages,
            campaign: id,
            screen,
            images: Default::default(),
            hits: Vec::new(),
        }
    }

    /// Opens straight on the options page (after a reload made from it).
    pub fn on_options(self) -> MainMenu {
        self.on_options_at(0)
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
            Item::Continue => self.ages.first().is_some_and(Option::is_some),
            Item::Load => self.ages.iter().any(Option::is_some),
            Item::Intro => ctx.content.rules.intro_video.is_some() || ctx.content.rules.intro.is_some(),
            _ => true,
        }
    }

    /// The options row selected, when the options page is open.
    pub fn options_row(&self) -> Option<usize> {
        self.options
    }

    pub fn frame(&mut self, ctx: &mut AppContext) -> Next {
        super::console_idle(ctx, "menu");
        let raw = ctx.devices.read();
        let pressed = |k: &str| raw.pressed.contains(k);
        let pad = |b| raw.pad.is_some_and(|p| p.button(b) && !raw.pad_previous.unwrap_or_default().button(b));
        use crate::input::gamepad::Button;
        let (up, down) = (pressed("up") || pad(Button::DpadUp), pressed("down") || pad(Button::DpadDown));
        let (left, right) = (pressed("left") || pad(Button::DpadLeft), pressed("right") || pad(Button::DpadRight));
        let mut enter = pressed("enter") || pressed("kpenter") || pad(Button::A) || pad(Button::Start);
        // The mouse: moving over a row selects it, a click chooses it (on the options page
        // the right button steps back, as Left does).
        let mouse: Vec2 = mouse_position().into();
        let over = self.hits.iter().position(|r| super::widgets::contains(*r, mouse));
        let left_click = is_mouse_button_pressed(MouseButton::Left);
        let right_click = is_mouse_button_pressed(MouseButton::Right) && self.options.is_some();
        let mut left = left;
        if let Some(k) = over.filter(|_| left_click || right_click || mouse_delta_position() != Vec2::ZERO) {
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
        let r = &ctx.content.rules;
        let rows = settings(ctx.content.campaigns.len(), r.simple_physics_allowed());
        if let Some(row) = self.load {
            // The load page: the automatic save and the slots; Enter loads one.
            let n = super::strategy::SLOTS + 2; // slots 0..=SLOTS, then Back
            if up || down {
                self.load = Some(wrap_step(row, n, down));
            }
            if back || (enter && row == n - 1) {
                self.load = None;
            } else if enter && self.ages.get(row).is_some_and(Option::is_some) {
                return Next::LoadSlot { slot: row };
            }
            self.spin += get_frame_time() * 0.25;
            self.draw(ctx, &rows);
            return Next::Stay;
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
                            self.ages = slot_ages(&self.campaign);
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
                    self.options = Some(wrap_step(row, rows.len(), down));
                }
                if back || (enter && rows[row] == Setting::Back) {
                    self.options = None;
                } else if left || right || enter {
                    match rows[row] {
                        // Left steps back, right (and Enter) forward (#144).
                        Setting::Campaign => {
                            if let Some(next) = step_campaign(&ctx.content, !left) {
                                return Next::Reload { campaign: Some(next), difficulty: None };
                            }
                        }
                        Setting::Difficulty => {
                            if let Some(level) = step_difficulty(&ctx.content, !left) {
                                return Next::Reload { campaign: None, difficulty: Some(level) };
                            }
                        }
                        Setting::Physics => {
                            ctx.simple_physics = !ctx.simple_physics;
                            super::remember_physics(ctx.simple_physics);
                        }
                        Setting::Music => {
                            ctx.music.volume = step_volume(ctx.music.volume, !left);
                            super::remember_audio(ctx.music.volume, ctx.sounds.effects_volume);
                        }
                        Setting::Effects => {
                            ctx.sounds.effects_volume = step_volume(ctx.sounds.effects_volume, !left);
                            super::remember_audio(ctx.music.volume, ctx.sounds.effects_volume);
                        }
                        Setting::Fullscreen => {
                            self.fullscreen = !self.fullscreen;
                            set_fullscreen(self.fullscreen);
                            super::remember_fullscreen(self.fullscreen);
                        }
                        Setting::Controls => return Next::Controls,
                        Setting::Back => {}
                    }
                }
            }
        }
        self.spin += get_frame_time() * 0.25;
        self.draw(ctx, &rows);
        Next::Stay
    }

    fn draw(&mut self, ctx: &mut AppContext, rows: &[Setting]) {
        if self.screen.is_some() {
            return self.draw_screen(ctx, rows);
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

    /// The menu a pack lays out: its screen's pictures, its buttons with their captions,
    /// and the options or save slots as a list in its `info` rectangle.
    fn draw_screen(&mut self, ctx: &mut AppContext, rows: &[Setting]) {
        use crate::content::screens::WidgetKind;
        let Some(screen) = self.screen.take() else { return };
        clear_background(ctx.ui.colour("background"));
        let layout =
            crate::hud::Layout::new(vec2(screen_width(), screen_height()), vec2(screen.design[0], screen.design[1]));
        if let Some(t) = screen.background.as_ref().and_then(|b| self.images.get(ctx, b, screen.pack, false)) {
            let r = layout.full();
            let size = DrawTextureParams { dest_size: Some(vec2(r[2], r[3])), ..Default::default() };
            draw_texture_ex(&t, r[0], r[1], WHITE, size);
        }
        let paged = self.load.is_some() || self.options.is_some();
        let mouse: Vec2 = mouse_position().into();
        let ticks = (get_time() * 60.0) as usize;
        let mut glyphs = Vec::new();
        let mut page = None;
        self.hits.clear();
        for wd in &screen.items {
            // An original image at its own size is a sprite, keyed by its corner colour.
            let keyed = |i: &str| wd.place.is_some() && i.starts_with("original:");
            let r = layout.rect(wd.rect);
            let caption = |s: &str, tint: Color, glyphs: &mut Vec<super::text::Placed>| {
                let text = ctx.content.text.resolve(s).unwrap_or_else(|k| k);
                let coloured =
                    crate::content::screens::WidgetDef { colour: Some([tint.r, tint.g, tint.b, tint.a]), ..wd.clone() };
                if !super::strategy::sheet_text(&ctx.ui, &coloured, &text, &layout, glyphs) {
                    let size = wd.size * layout.scale;
                    let x = match wd.align.as_str() {
                        "right" => r[0] + r[2] - ctx.ui.measure(&text, size),
                        "centre" | "center" => r[0] + (r[2] - ctx.ui.measure(&text, size)) * 0.5,
                        _ => r[0],
                    };
                    ctx.ui.text_in(&text, x, r[1] + r[3] * 0.5 + size * 0.35, size, tint);
                }
            };
            let text_colour = wd.colour.map_or(ctx.ui.colour("text"), |c| Color::new(c[0], c[1], c[2], c[3]));
            match wd.kind {
                WidgetKind::Image | WidgetKind::Anim => {
                    let frame = match wd.frames.len() {
                        0 => wd.sprite.as_ref().or(wd.images[0].as_ref()),
                        n => wd.frames.get(ticks / wd.interval.max(1) as usize % n),
                    };
                    if let Some(t) = frame.and_then(|i| self.images.get(ctx, i, screen.pack, keyed(i))) {
                        super::strategy::draw_widget_image(&t, wd, &layout);
                    }
                }
                WidgetKind::Text => caption(wd.source.as_deref().unwrap_or(""), text_colour, &mut glyphs),
                WidgetKind::Info => page = Some(wd.rect),
                WidgetKind::Button => {
                    let Some(item) = button_item(wd) else { continue };
                    let k = self.hits.len();
                    let on = !paged && k == self.selected;
                    let held = on && is_mouse_button_down(MouseButton::Left) && super::widgets::contains(r, mouse);
                    let usable = self.enabled(ctx, item);
                    let [up, down, hover, disabled] = &wd.images;
                    let img = match (usable, held, on) {
                        (false, ..) => disabled.as_ref().or(up.as_ref()),
                        (_, true, _) => down.as_ref().or(hover.as_ref()).or(up.as_ref()),
                        (_, _, true) => hover.as_ref().or(up.as_ref()),
                        _ => up.as_ref(),
                    };
                    if let Some(t) = img.and_then(|i| self.images.get(ctx, i, screen.pack, keyed(i))) {
                        super::strategy::draw_widget_image(&t, wd, &layout);
                    }
                    let tint = match (usable, on) {
                        (false, _) => Color { a: text_colour.a * 0.35, ..text_colour },
                        (_, true) => ctx.ui.colour("accent"),
                        _ => text_colour,
                    };
                    if let Some(l) = &wd.label {
                        caption(l, tint, &mut glyphs);
                    }
                    self.hits.push(r);
                }
                _ => {}
            }
        }
        if paged {
            // (Without a rectangle for it: the middle of the screen.)
            let [w, h] = screen.design;
            let r = layout.rect(page.unwrap_or([w * 0.25, h * 0.25, w * 0.5, h * 0.5]));
            // Ten lines: the most rows a page has, with its margins and the hint.
            let line = (r[3] / 9.6).max(12.0);
            self.draw_list(ctx, rows, [r[0] + 16.0, r[1] + line * 0.3, r[2]], line);
        } else if let Some(e) = &self.error {
            ctx.ui.text_in(e, 12.0, screen_height() - 12.0, 18.0, RED);
        }
        self.screen = Some(screen);
    }

    /// The rows of the page shown (the main items, the options or the save slots) in a
    /// skin panel: `at` is its left, top and width, `line` a row's height.
    fn draw_list(&mut self, ctx: &AppContext, rows: &[Setting], at: [f32; 3], line: f32) {
        let r = &ctx.content.rules;
        let ui = &ctx.ui;
        let name = campaign_name(ctx);
        let labels: Vec<(String, Option<String>)> = if self.load.is_some() {
            let mut v: Vec<(String, Option<String>)> = self
                .ages
                .iter()
                .enumerate()
                .map(|(s, a)| {
                    let name = if s == 0 { "Automatic save".to_string() } else { format!("Slot {s}") };
                    (name, Some(a.map_or("empty".to_string(), age_text)))
                })
                .collect();
            v.push(("Back".into(), None));
            v
        } else {
            match self.options {
                None => self
                    .items
                    .iter()
                    .map(|i| {
                        let s = match i {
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
                        (s.to_string(), None)
                    })
                    .collect(),
                Some(_) => rows
                    .iter()
                    .map(|s| match s {
                        Setting::Campaign => ("Campaign".into(), Some(name.to_string())),
                        Setting::Difficulty => {
                            ("Difficulty".into(), r.difficulty_levels.get(r.difficulty).map(|l| l.replace('_', " ")))
                        }
                        Setting::Physics => {
                            ("Physics".into(), Some(if ctx.simple_physics { "Simple" } else { "Realistic" }.into()))
                        }
                        Setting::Music => ("Music".into(), Some(format!("{:.0} %", ctx.music.volume * 100.0))),
                        Setting::Effects => {
                            ("Effects".into(), Some(format!("{:.0} %", ctx.sounds.effects_volume * 100.0)))
                        }
                        Setting::Fullscreen => {
                            ("Full screen".into(), Some(if self.fullscreen { "On" } else { "Off" }.into()))
                        }
                        Setting::Controls => ("Controls...".into(), None),
                        Setting::Back => ("Back".into(), None),
                    })
                    .collect(),
            }
        };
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
        assert_eq!(age_text(30), "just now");
        assert_eq!(age_text(300), "5 minutes ago");
        assert_eq!(age_text(7300), "2 hours ago");
        assert_eq!(age_text(200000), "2 days ago");
    }

    #[test]
    fn every_title_item_has_its_menu_item() {
        let all: Vec<Item> = crate::content::screens::TITLE_ITEMS.iter().map(|n| item_named(n)).collect();
        for (k, i) in all.iter().enumerate() {
            assert!(!all[..k].contains(i), "{i:?} twice: a name fell through to Quit");
        }
    }

    #[test]
    fn options_show_only_what_can_change() {
        assert_eq!(
            settings(1, false),
            vec![
                Setting::Difficulty,
                Setting::Music,
                Setting::Effects,
                Setting::Fullscreen,
                Setting::Controls,
                Setting::Back
            ]
        );
        assert_eq!(settings(2, true)[..3], [Setting::Campaign, Setting::Difficulty, Setting::Physics]);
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
