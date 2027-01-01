//! Drawing the campaign's original-style screens: [`StrategyScreen::draw_set`] goes through
//! the open screen and its dialogs and hands each widget to the method for its kind.
//! Whatever a button asks for is carried out after everything is drawn.

use super::*;
use crate::content::screens::{CraftOp, ListOp, ScreenLayout, UiAction, WidgetDef, WidgetKind};

/// What every widget of the screen being drawn needs. All of it is borrowed or small and
/// `Copy`, so a method can take the whole and pick the fields it uses with `let Shown {..}`.
#[derive(Clone, Copy)]
struct Shown<'a> {
    ctx: &'a AppContext,
    def: &'a StrategyDef,
    screen: &'a ScreenLayout,
    /// The screen's index in the rules: with a widget's index, the key of its state.
    si: usize,
    layout: crate::hud::Layout,
    /// The input as this screen sees it (none for a screen under a dialog).
    input: Input,
    top: bool,
    /// Sixtieths of a second since the app started.
    ticks: u64,
}

/// What the mouse did to a button this frame.
#[derive(Clone, Copy)]
struct ButtonPress {
    fire: bool,
    inside: bool,
    pressed_inside: bool,
}

/// A widget's text colour: its own, or the skin's.
fn widget_colour(ui: &Ui, wd: &WidgetDef) -> Color {
    wd.colour.map_or(ui.colour("text"), |c| Color::new(c[0], c[1], c[2], c[3]))
}

/// One line of text in a widget's rect, aligned as the widget says.
fn place_text(ui: &Ui, wd: &WidgetDef, layout: &crate::hud::Layout, s: &str) {
    let r = layout.rect(wd.rect);
    let size = wd.size * layout.scale;
    let tw = ui.measure(s, size);
    let x = match wd.align.as_str() {
        "right" => r[0] + r[2] - tw,
        "centre" | "center" => r[0] + (r[2] - tw) * 0.5,
        _ => r[0],
    };
    ui.text_in(s, x, r[1] + r[3] * 0.5 + size * 0.35, size, widget_colour(ui, wd));
}

/// The picture for a button's state: down, lit (latched), hovered, disabled or up.
fn button_picture(wd: &WidgetDef, inside: bool, pressed_inside: bool, lit: bool) -> Option<String> {
    let has_disabled = wd.images[3].is_some();
    let states = if wd.sprite.is_some() { wd.states } else { 2 };
    match button::look(true, pressed_inside, lit, states, has_disabled) {
        button::Look::Nothing => None,
        button::Look::Disabled => wd.images[3].clone(),
        button::Look::State(k) => match &wd.sprite {
            Some(s) if k > 0 => Some(format!("{s}+{k}")),
            Some(s) => Some(s.clone()),
            // Plain images: up, down, and hover when a pack gives one
            // (the original has none).
            None if k > 0 => wd.images[1].clone().or_else(|| wd.images[0].clone()),
            None if inside && wd.images[2].is_some() => wd.images[2].clone(),
            None => wd.images[0].clone(),
        },
    }
}

/// Whether input `i` only scrolls a text of widget `wd`: a press on one of the text's arrows,
/// or the wheel over the text beside a list.
fn reads(wd: &WidgetDef, i: &Input, layout: &crate::hud::Layout) -> bool {
    match wd.action {
        Some(UiAction::List(ListOp::TextUp | ListOp::TextDown)) => true,
        _ => {
            let text = wd.list.detail.filter(|_| wd.kind == WidgetKind::List);
            !i.clicked && !i.down && text.is_some_and(|d| widgets::contains(layout.rect(d), i.mouse))
        }
    }
}

impl StrategyScreen {
    /// The campaign's original-style screens (Stage 6.9): the open screen and any
    /// dialogs over it, each a background and widgets in its design space, scaled to
    /// the window keeping its shape (as cockpits are). Only the top screen takes input.
    /// The map's rectangle (if a screen shows one), the text scale and a request.
    pub(super) fn draw_set(
        &mut self,
        ctx: &AppContext,
        def: &StrategyDef,
        live: &Input,
    ) -> ([f32; 4], f32, Option<Next>) {
        let rules = &ctx.content.rules;
        let history = self.history.get_or_insert_with(|| {
            let first = rules.strategy_screen.clone().unwrap_or_default();
            History::new(&first, history_limit(rules, &first))
        });
        self.art = true;
        if self.launch_screen != rules.launch_screen {
            self.launch_screen = rules.launch_screen.clone();
        }
        // What the leader of a story mission must carry.
        self.must_carry = match self.launching {
            Some(Act::Assignment(i)) => {
                let id = self.campaign.story.assignments.get(i);
                let m = id.and_then(|id| rules.missions.iter().find(|m| m.id == *id));
                m.and_then(|m| m.needs.as_ref()).map(|(missile, _)| missile.clone())
            }
            _ => None,
        };
        self.views.clear();
        // The current screen and the dialogs over it, bottom first.
        let open: Vec<String> = history.shown().map(str::to_string).collect();
        // The top screen decides whether the campaign clock runs (the original runs it on
        // the CSD only, RQ-UI-16; a screen without `clock:` lets it run).
        self.screen_holds_clock =
            rules.screens.iter().find(|s| s.id == history.top()).is_some_and(|s| s.clock_runs == Some(false));
        let mut map_rect = [0.0f32; 4];
        let mut k = 1.0;
        let mut action: Option<UiAction> = None;
        let ticks = (get_time() * 60.0) as u64;
        // Films that play once, and covers, begin again with each screen (not with a dialog
        // over it).
        if open.first() != Some(&self.entered.0) {
            self.entered = (open.first().cloned().unwrap_or_default(), ticks);
            self.covers.clear();
            self.lab = Default::default();
        }
        for (depth, id) in open.iter().enumerate() {
            let Some(si) = rules.screens.iter().position(|s| &s.id == id) else { continue };
            let screen = &rules.screens[si];
            if !self.seen_screens.contains(&si) {
                self.seen_screens.push(si);
                self.hidden_panels.extend(screen.hidden.iter().cloned());
            }
            let layout = crate::hud::Layout::new(
                vec2(screen_width(), screen_height()),
                vec2(screen.design[0], screen.design[1]),
            );
            k = layout.scale;
            let top = depth + 1 == open.len();
            // An open drop-down takes the mouse from everything under it.
            let input = if top && self.dropdown.is_none() { *live } else { Input::default() };
            if screen.items.iter().any(|w| w.kind == WidgetKind::Stations) {
                self.update_lab(def);
            }
            if top {
                let offers = |w: &WidgetDef| w.kind == WidgetKind::List && w.source.as_deref() == Some("construct");
                self.placing_module =
                    screen.items.iter().any(|w| offers(w) && w.panel.as_deref().is_none_or(|p| self.panel_shown(p)));
            }
            self.covered = !top || self.dropdown.is_some();
            self.draw_backdrop(ctx, screen, &layout);
            ctx.ui.focus.layer(id);
            let opened_now = self.dropdown.is_none();
            let on = Shown { ctx, def, screen, si, layout, input, top, ticks };
            // The control under the cursor that has hover help (screen, widget, rect).
            let mut hovered_tip: Option<(usize, usize, [f32; 4])> = None;
            for (wi, wd) in screen.items.iter().enumerate() {
                // A hidden panel's widgets are neither drawn nor clicked.
                if wd.panel.as_ref().is_some_and(|p| !self.panel_shown(p)) {
                    continue;
                }
                // Under a report that opened this screen, its text can still be read on.
                let reader = self.reading.filter(|i| top && reads(wd, i, &layout));
                let on = Shown { input: reader.unwrap_or(on.input), ..on };
                self.draw_widget(&on, wi, wd, &mut map_rect, &mut action, &mut hovered_tip);
            }
            if top {
                self.hover_help(&on, hovered_tip);
            }
            // The open drop-down's list, over the rest.
            if let Some((_, w)) = self.dropdown.filter(|(s, _)| top && *s == si) {
                if let Some(wd) = screen.items.get(w) {
                    // (`live`: the click that opened it is over by the next frame.)
                    if !opened_now {
                        self.draw_dropdown(ctx, def, wd, &layout, live);
                    }
                }
            }
        }
        let next = self.apply_action(ctx, def, action);
        (map_rect, k, next)
    }

    /// Draws one widget of a screen and takes its input. A button or check that fires
    /// leaves its action in `action`.
    fn draw_widget(
        &mut self,
        on: &Shown,
        wi: usize,
        wd: &WidgetDef,
        map_rect: &mut [f32; 4],
        action: &mut Option<UiAction>,
        hovered_tip: &mut Option<(usize, usize, [f32; 4])>,
    ) {
        let Shown { ctx, def, screen, layout, input, si, top, .. } = *on;
        ctx.ui.focus.group(screen.focus.iter().position(|n| *n == wd.name));
        let r = layout.rect(wd.rect);
        // Hover help on any other widget (buttons register theirs with their
        // placed rect below).
        if wd.tip.is_some() && wd.kind != WidgetKind::Button && widgets::contains(layout.rect(wd.rect), input.mouse) {
            *hovered_tip = Some((si, wi, wd.rect));
        }
        let mut fired = false;
        match wd.kind {
            WidgetKind::Model => self.model_widget(on, wi, wd, r),
            WidgetKind::Dropdown => self.dropdown_widget(on, wi, wd, r),
            WidgetKind::Graph => self.draw_graph(ctx, def, wd, &layout),
            WidgetKind::Facts => self.draw_facts(ctx, def, wd, &layout),
            WidgetKind::Stats => self.draw_stats(ctx, def, wd, screen.pack, &layout),
            WidgetKind::Stations => {
                if let Some(at) = self.stations_widget(ctx, def, wd, (screen.pack, on.ticks), &layout, &input) {
                    *hovered_tip = Some((si, wi, at));
                }
            }
            WidgetKind::Pan => self.draw_pan(ctx, wd, &layout, &input, screen.pack, top),
            WidgetKind::Knob => self.draw_knob(ctx, def, wd, &layout, &input, screen.pack),
            WidgetKind::Image => self.image_widget(on, wd),
            WidgetKind::Button => fired = self.button_widget(on, wi, wd, hovered_tip),
            // (Gauges are the menus': `app::pages`.)
            WidgetKind::Gauge => {}
            WidgetKind::Anim => self.anim_widget(on, wd),
            WidgetKind::Check => fired = self.check_widget(on, wi, wd),
            WidgetKind::Value => {
                let mut v = self.value(def, wd.source.as_deref().unwrap_or(""));
                if let Some(f) = &wd.format {
                    // (Money comes with its sign; the words may have one too.)
                    let words = ctx.content.text.resolve(f).unwrap_or_else(|k| k);
                    let bare = if words.contains("$%s") { v.trim_start_matches('$') } else { &v };
                    v = words.replace("%s", bare);
                }
                // An object, or a topic in a slot, can have a long name: it keeps inside its readout.
                let source = wd.source.as_deref().unwrap_or("");
                let long = matches!(source, "selection" | "hover") || source.starts_with("slot_");
                if let (true, Some(sheet)) = (long, wd.font.as_deref().and_then(|f| ctx.ui.sheet(f))) {
                    v = caption::ellipsize(&sheet.face(), &v, wd.rect[2] as i32);
                }
                let ink = |c: [f32; 4]| Color::new(c[0], c[1], c[2], c[3]);
                if let Some(c) = wd.fill {
                    draw_rectangle(r[0], r[1], r[2], r[3], ink(c));
                }
                if let Some(c) = wd.line {
                    draw_rectangle_lines(r[0], r[1], r[2], r[3], (2.0 * layout.scale).max(2.0), ink(c));
                }
                if !sheet_text(&ctx.ui, wd, &v, &layout, &mut self.glyphs) {
                    place_text(&ctx.ui, wd, &layout, &v);
                }
            }
            WidgetKind::Text if wd.live => {
                let source = wd.source.as_deref().unwrap_or("");
                let v = match source {
                    // (The only value that needs the battle's rules.)
                    "craft_power" => self.power_report(&ctx.content.rules, def),
                    _ => self.value(def, source),
                };
                self.draw_live_text(ctx, screen.pack, wd, &v, &layout, &input);
            }
            WidgetKind::Text => self.text_widget(on, wd, r),
            WidgetKind::Map if wd.source.as_deref().is_some_and(|s| s.starts_with("activity_")) => {
                self.draw_activity_map(ctx, def, wd, r, &layout);
            }
            WidgetKind::Map if wd.source.as_deref() == Some("battle") => {
                self.draw_muster(ctx, def, wd, &layout, screen.pack, top.then_some(&input));
            }
            WidgetKind::Map if wd.source.as_deref() == Some("minimap") => self.minimap_widget(on, wd, r),
            WidgetKind::Map => {
                *map_rect = r;
                self.map_widget(on, wd, r);
            }
            WidgetKind::Info => {
                if let Some(a) = self.draw_info(&ctx.ui, def, r, &input, layout.scale) {
                    self.act(def, a);
                }
            }
            WidgetKind::List if wd.source.as_deref() == Some("debriefing") => {
                self.draw_ledger(ctx, def, wd, &layout, screen.pack, &input);
            }
            WidgetKind::List => self.list_widget(on, wi, wd, r),
        }
        if fired {
            *action = wd.action.clone();
        }
    }

    /// The module about to be placed: the one chosen on a screen that offers them.
    pub(super) fn module_placed<'a>(&self, def: &'a StrategyDef) -> Option<&'a crate::content::strategy::ModuleDef> {
        match self.focus {
            Some(Act::Build(m)) if self.placing_module => def.modules.get(m),
            _ => None,
        }
    }

    /// Whether the module about to be placed takes an older one's place.
    pub(super) fn placing_upgrade(&self, def: &StrategyDef) -> bool {
        matches!(self.focus, Some(Act::Build(m)) if self.campaign.module_to_upgrade(def, self.base, m).is_some())
    }

    /// A click on the base's view: builds the chosen module on the attachment point there,
    /// or, with none being placed, asks whether to dismantle the module that stands there.
    fn click_base(&mut self, def: &StrategyDef, at: Vec2, reach: f32) {
        let Some(slot) = view3d::spot_at(&self.spots, at.into(), reach) else { return };
        if let (Some(Act::Build(m)), true) = (self.focus, self.placing_module) {
            self.act(def, Act::BuildAt(m, slot));
            return;
        }
        let there = self.campaign.module_places(def, self.base).iter().position(|p| *p == Some(slot));
        if let Some(m) = there {
            let name = &def.modules[self.campaign.bases[self.base].modules[m].module].name;
            let back = money(self.campaign.module_refund(def, self.base, m));
            self.confirm = Some((format!("Dismantle {name}? It brings {back}."), Act::Dismantle(m)));
        }
    }

    /// A 3D view of what the widget's source names, turned by hand or by its spin.
    fn model_widget(&mut self, on: &Shown, wi: usize, wd: &WidgetDef, r: [f32; 4]) {
        let Shown { ctx, def, input, si, top, .. } = *on;
        let rules = &ctx.content.rules;
        if let Some(subject) = self.view_subject(rules, def, wd.source.as_deref().unwrap_or("")) {
            // Turned by dragging it with the left button, or, with the focus on
            // it, by the right stick or Shift and the arrows.
            let key = (si, wi);
            ctx.ui.focus.spot(r);
            // It spins until something turns it, and then stands as it was left.
            let own = wd.pitch.to_radians();
            let spin = (get_time() * wd.spin.to_radians() as f64) % std::f64::consts::TAU;
            let fresh = Turn { yaw: spin as f32, pitch: 0.0, zoom: 1.0 };
            let tilt = |v: f32| v.clamp(-1.5 - own, 1.5 - own);
            // It holds still while a module is placed, so its points can be aimed at.
            if self.placing_module && wd.source.as_deref() == Some("base") {
                self.turns.entry(key).or_insert(fresh);
            }
            if input.pan != Vec2::ZERO && widgets::contains(r, input.mouse) {
                let t = self.turns.entry(key).or_insert(fresh);
                (t.yaw, t.pitch) = (t.yaw - input.pan.x * 0.005, tilt(t.pitch + input.pan.y * 0.005));
            }
            if let (Some(pose), true) = (self.pose.take(), top) {
                let t = self.turns.entry(key).or_insert(fresh);
                match pose {
                    UiAction::View([yaw, pitch]) => {
                        (t.yaw, t.pitch) = ((yaw as f32).to_radians(), tilt((pitch as f32).to_radians() - own));
                    }
                    UiAction::Turn([yaw, pitch]) => {
                        (t.yaw, t.pitch) = (t.yaw + yaw as f32 * 0.12, tilt(t.pitch + pitch as f32 * 0.12));
                    }
                    UiAction::Zoom(by) => t.zoom = (t.zoom * 1.15_f32.powi(by)).clamp(0.5, 3.0),
                    _ => {}
                }
            }
            if input.clicked_in(r) {
                self.turning = Some((key, input.mouse));
                self.view_press = Some(input.mouse);
            }
            // The button came up where it went down: a click, not a turn.
            if !input.down {
                let press = self.view_press.take().filter(|p| p.distance(input.mouse) < 4.0);
                if let (Some(at), Some("base"), true) = (press, wd.source.as_deref(), top) {
                    self.click_base(def, at, r[3] / 20.0);
                }
            }
            if let Some((k, last)) = self.turning.filter(|(k, _)| *k == key) {
                if input.down {
                    let d = (input.mouse - last) * 0.01;
                    if d != Vec2::ZERO {
                        let t = self.turns.entry(key).or_insert(fresh);
                        (t.yaw, t.pitch) = (t.yaw - d.x, tilt(t.pitch + d.y));
                    }
                    self.turning = Some((k, input.mouse));
                } else {
                    self.turning = None;
                }
            }
            let stands = self.turns.get(&key).copied().unwrap_or(fresh);
            // Only the top screen's: a view would cover a dialog's art.
            if top {
                self.views.push(view3d::View {
                    subject,
                    zoom: wd.zoom * stands.zoom,
                    rect: r,
                    yaw: stands.yaw,
                    pitch: (stands.pitch + own).clamp(-1.5, 1.5),
                });
            }
        }
    }

    /// The closed drop-down of the bases; a click opens its list.
    fn dropdown_widget(&mut self, on: &Shown, wi: usize, wd: &WidgetDef, r: [f32; 4]) {
        let Shown { ctx, def, layout, input, si, .. } = *on;
        let v = self.value(def, "base");
        if !sheet_text(&ctx.ui, wd, &v, &layout, &mut self.glyphs) {
            place_text(&ctx.ui, wd, &layout, &v);
        }
        ctx.ui.focus.spot(r);
        if input.clicked_in(r) {
            self.dropdown = Some((si, wi));
            play_ui(ctx, wd.sound.as_deref(), ctx.ui.skin.sounds.button.as_deref());
        }
    }

    /// A picture: fixed, or the one the screen's list has selected.
    fn image_widget(&mut self, on: &Shown, wd: &WidgetDef) {
        let Shown { ctx, screen, layout, .. } = *on;
        let img = match wd.source.as_deref() {
            Some("selected") => self.picture.clone(),
            Some("topic") => self.topic_picture(on.def),
            _ => wd.sprite.clone().or_else(|| wd.images[0].clone()),
        };
        // An original image drawn at its own size is a sprite: its corner
        // colour is its key.
        let keyed = |i: &str| wd.place.is_some() && i.starts_with("original:");
        if let Some(tex) = img.and_then(|i| self.image_keyed(ctx, &i, screen.pack, keyed(&i))) {
            draw_widget_image(&tex, wd, &layout);
        }
    }

    /// A button: the press and its sound, the latch, the picture of its state. Returns whether
    /// it fired; `tip` takes its placed rect when the cursor is on it and it has help.
    fn button_widget(
        &mut self,
        on: &Shown,
        wi: usize,
        wd: &WidgetDef,
        tip: &mut Option<(usize, usize, [f32; 4])>,
    ) -> bool {
        let Shown { screen, layout, si, .. } = *on;
        let (dr, press) = self.button_press(on, wi, wd, tip);
        let ButtonPress { fire, inside, pressed_inside } = press;
        let r = layout.rect(dr);
        // A radio group's member stays latched once chosen; a speed button
        // stays lit while its speed is the clock's (the dial's hole lamps).
        let speed_lit = matches!(&wd.action, Some(UiAction::Speed(n)) if *n == self.speed);
        let traffic_lit = self.traffic && wd.action == Some(UiAction::Traffic);
        // The base view's mode is one for every screen, however it was chosen.
        let mode_lit = matches!(wd.action, Some(UiAction::Overlay(k)) if k == self.overlay as u8);
        let latched = speed_lit
            || mode_lit
            || traffic_lit
            || match &wd.group {
                Some(g) => {
                    let members: Vec<(&str, bool)> = screen
                        .items
                        .iter()
                        .filter(|w| w.group.as_ref() == Some(g))
                        .map(|w| (w.name.as_str(), w.selected))
                        .collect();
                    let chosen = self.radios.get(&(si, g.clone())).map(String::as_str);
                    button::latch(chosen, &members) == Some(wd.name.as_str())
                }
                None => false,
            };
        // A tab that opens another screen is not latched here: that screen
        // shows its own tab, and this one its own when it comes back.
        let leaves = matches!(
            &wd.action,
            Some(UiAction::Open(_) | UiAction::MenuOpen(_) | UiAction::Replace(_) | UiAction::NewBase)
        );
        if fire && !leaves {
            if let Some(g) = &wd.group {
                self.radios.insert((si, g.clone()), wd.name.clone());
            }
        }
        let chosen_image = match wd.frames.is_empty() {
            true => button_picture(wd, inside, pressed_inside, latched || (fire && wd.group.is_some())),
            false => self.covered((si, wi), wd, inside, pressed_inside, on.ticks),
        };
        // The chosen one's caption may have a font of its own.
        match &wd.font_lit {
            Some(f) if latched => {
                let lit = WidgetDef { font: Some(f.clone()), ..wd.clone() };
                self.button_face(on, &lit, chosen_image, r, press);
            }
            _ => self.button_face(on, wd, chosen_image, r, press),
        }
        fire
    }

    /// Follows the mouse on a button: whether it fires this frame (with auto-repeat), and
    /// the press's sound. Also returns its rect in design space.
    fn button_press(
        &mut self,
        on: &Shown,
        wi: usize,
        wd: &WidgetDef,
        tip: &mut Option<(usize, usize, [f32; 4])>,
    ) -> ([f32; 4], ButtonPress) {
        let Shown { ctx, screen, layout, input, si, top, ticks, .. } = *on;
        // The rect: placed sprites take their size from their up image.
        let base = wd.sprite.clone().or_else(|| wd.images[0].clone()).or_else(|| wd.frames.first().cloned());
        let base_tex = base.and_then(|i| self.image(ctx, &i, screen.pack));
        let dr = widget_rect(wd, base_tex.as_ref());
        let r = layout.rect(wd.hot.unwrap_or(dr));
        ctx.ui.focus.spot(r);
        let inside = widgets::contains(r, input.mouse);
        let key = (si, wi);
        let (press, repeat) = self.presses.entry(key).or_default();
        let went_down = input.clicked;
        let went_up = top && input.released;
        let mut fire = press.update(inside, went_down, went_up, wd.fire_on_press);
        if let Some([delay, interval]) = wd.repeat {
            // Auto-repeat while held inside (its own first firing is the press).
            let held = press.held && inside;
            fire |= repeat.update(ticks, went_down && inside, held, delay as u64, interval as u64)
                && !(went_down && inside);
        }
        let pressed_inside = press.held && inside;
        // The press plays the control's sound (the exe plays it on press,
        // before the release fires the action).
        if went_down && inside && top {
            let default = if wd.label.is_some() && wd.sprite.is_none() && wd.images[0].is_none() {
                ctx.ui.skin.sounds.text_button.as_deref()
            } else {
                ctx.ui.skin.sounds.button.as_deref()
            };
            play_ui(ctx, wd.sound.as_deref(), default);
        }
        if inside && wd.tip.is_some() {
            *tip = Some((si, wi, dr));
        }
        (dr, ButtonPress { fire, inside, pressed_inside })
    }

    /// Draws a button: its picture with the caption, else the skin's text button, else only
    /// an outline under the cursor.
    fn button_face(&mut self, on: &Shown, wd: &WidgetDef, image: Option<String>, r: [f32; 4], press: ButtonPress) {
        let Shown { ctx, screen, layout, input, .. } = *on;
        let ButtonPress { inside, pressed_inside, .. } = press;
        let has_images = wd.sprite.is_some() || wd.images.iter().any(Option::is_some) || !wd.frames.is_empty();
        // (A cover's frames are sprites: their corner colour is see-through.)
        let key = |i: &str| !wd.frames.is_empty() && i.starts_with("original:");
        let arrow = matches!(wd.action, Some(UiAction::List(ListOp::TextUp | ListOp::TextDown)));
        let tex = image.and_then(|i| match arrow {
            true => self.images.arrow(ctx, &i, screen.pack),
            false => self.image_keyed(ctx, &i, screen.pack, key(&i)),
        });
        match tex {
            Some(tex) => {
                draw_widget_image(&tex, wd, &layout);
                // A caption over its picture: centred in the widget's font.
                if let Some(label) = &wd.label {
                    let text = ctx.content.text.resolve(label).unwrap_or_else(|k| k);
                    let [x, y, w, h] = wd.rect;
                    let at = wd.at.unwrap_or([x + w * 0.5, y + h * 0.5]);
                    self.caption(&ctx.ui, wd, &text, at, &layout);
                }
            }
            // Drawn only while it is pressed or chosen, or told by its caption's font: the
            // caption stays.
            None if has_images || wd.font_lit.is_some() => {
                if let Some(label) = wd.label.as_ref().filter(|_| wd.font.is_some()) {
                    let text = ctx.content.text.resolve(label).unwrap_or_else(|k| k);
                    let [x, y, w, h] = wd.rect;
                    let at = wd.at.unwrap_or([x + w * 0.5, y + h * 0.5]);
                    self.caption(&ctx.ui, wd, &text, at, &layout);
                }
            }
            None if wd.label.is_some() => {
                let label = wd.label.clone().unwrap_or_default();
                let label = ctx.content.text.resolve(&label).unwrap_or(label);
                let label = label.as_str();
                match &ctx.ui.skin.text_button {
                    // The original's TextButton: its caption is placed from
                    // its own rect (RQ-UI-06).
                    Some(style) => {
                        caption::draw_text_button(
                            &ctx.ui,
                            style,
                            &layout,
                            wd.rect.map(|v| v as i32),
                            label,
                            input.mouse,
                            false,
                            pressed_inside,
                            &mut self.glyphs,
                        );
                    }
                    None => {
                        widgets::button(&ctx.ui, &Input::default(), r, label, true);
                    }
                }
            }
            // An invisible hot spot over the art (the art draws the button).
            None if inside => draw_rectangle_lines(r[0], r[1], r[2], r[3], 1.0, Color::new(1.0, 1.0, 0.6, 0.6)),
            None => {}
        }
    }

    /// A lamp or an animation.
    fn anim_widget(&mut self, on: &Shown, wd: &WidgetDef) {
        let Shown { ctx, screen, layout, ticks, .. } = *on;
        let frames = if self.lab.alarm && !wd.alarm.is_empty() { &wd.alarm } else { &wd.frames };
        // A lamp or animation: frame (ticks / interval) mod n; `with_clock`
        // ones only move while the campaign clock runs.
        let t = if wd.with_clock { (self.clock_seconds * 60.0) as u64 } else { ticks };
        // One with `source: overlay` shows the base view's mode instead: a switch.
        let k = match wd.source.as_deref() {
            Some("overlay") => (self.overlay as usize).min(frames.len().saturating_sub(1)),
            _ if wd.once => {
                let since = ticks.saturating_sub(self.entered.1);
                moving::film_frame(since, wd.delay, wd.interval, frames.len(), wd.then)
            }
            _ => floater::anim_frame(t, wd.interval, frames.len()),
        };
        if let Some(f) = frames.get(k).cloned() {
            // The original's art is keyed by its corner colour.
            let key = f.starts_with("original:");
            if let Some(tex) = self.image_keyed(ctx, &f, screen.pack, key) {
                draw_widget_image(&tex, wd, &layout);
            }
        }
    }

    /// A check row: a lamp that toggles, with its label. Returns whether it fired.
    fn check_widget(&mut self, shown: &Shown, wi: usize, wd: &WidgetDef) -> bool {
        let Shown { ctx, screen, layout, input, si, top, .. } = *shown;
        // A check row: a lamp that toggles (latched = on), its label 20 px to
        // the right in the caption font (the original's TextButton2).
        let r = layout.rect(wd.rect);
        ctx.ui.focus.spot(r);
        let inside = widgets::contains(r, input.mouse);
        let went_up = top && input.released;
        let (press, _) = self.presses.entry((si, wi)).or_default();
        let fire = press.update(inside, input.clicked, went_up, wd.fire_on_press);
        if input.clicked && inside && top {
            play_ui(ctx, wd.sound.as_deref(), ctx.ui.skin.sounds.button.as_deref());
        }
        let on = self.checks.entry((si, wi)).or_insert(wd.selected);
        if fire {
            *on = !*on;
        }
        let on = *on;
        let lamp = match (&wd.sprite, on) {
            (Some(s), true) => Some(format!("{s}+{}", wd.states.max(2) - 1)),
            (Some(s), false) => Some(s.clone()),
            (None, true) => wd.images[1].clone(),
            (None, false) => wd.images[0].clone(),
        };
        let ir = wd.rect.map(|v| v as i32);
        if let Some(tex) = lamp.and_then(|i| self.image(ctx, &i, screen.pack)) {
            // The lamp at the left of the row, centred on its line.
            let ly = ir[1] + (ir[3] - tex.height() as i32) / 2;
            let lr = layout.rect([ir[0] as f32, ly as f32, tex.width(), tex.height()]);
            draw_texture_ex(
                &tex,
                lr[0],
                lr[1],
                WHITE,
                DrawTextureParams { dest_size: Some(vec2(lr[2], lr[3])), ..Default::default() },
            );
        }
        self.check_label(shown, wd, r);
        fire
    }

    /// The caption of a check row, to the right of its lamp. `r` is the row on the window.
    fn check_label(&mut self, on: &Shown, wd: &WidgetDef, r: [f32; 4]) {
        let Shown { ctx, layout, .. } = *on;
        let ir = wd.rect.map(|v| v as i32);
        let label = wd.label.clone().unwrap_or_default();
        let label = ctx.content.text.resolve(&label).unwrap_or(label);
        let label = label.as_str();
        let tb = ctx.ui.skin.text_button.clone().unwrap_or_default();
        let tint = wd.colour.map_or(Color::new(tb.colour[0], tb.colour[1], tb.colour[2], tb.colour[3]), |c| {
            Color::new(c[0], c[1], c[2], c[3])
        });
        match tb.font.as_deref().and_then(|f| ctx.ui.sheet(f)) {
            Some(sheet) => caption::caption(
                &ctx.ui,
                sheet,
                &layout,
                label,
                caption::check_label(ir),
                text::Align::Left,
                tint,
                &mut self.glyphs,
            ),
            None => {
                let size = (r[3] * 0.6).max(8.0);
                ctx.ui.text_in(label, r[0] + 20.0 * layout.scale, r[1] + r[3] * 0.5 + size * 0.35, size, tint);
            }
        }
    }

    /// Fixed text, in the sheet font or wrapped in the widget's rect.
    fn text_widget(&mut self, on: &Shown, wd: &WidgetDef, r: [f32; 4]) {
        let Shown { ctx, layout, .. } = *on;
        let size = wd.size * layout.scale;
        let colour = widget_colour(&ctx.ui, wd);
        let text = wd.source.clone().unwrap_or_default();
        let text = ctx.content.text.resolve(&text).unwrap_or(text);
        if sheet_text(&ctx.ui, wd, &text, &layout, &mut self.glyphs) {
            return;
        }
        let ui = &ctx.ui;
        for (i, l) in widgets::wrap(&text, r[2], &|s| ui.measure(s, size)).iter().enumerate() {
            ui.text_in(l, r[0], r[1] + size * (1.0 + i as f32 * 1.3), size, colour);
        }
    }

    /// The whole map, small: a click on it centres the map there, and a drag moves it along.
    fn minimap_widget(&mut self, on: &Shown, wd: &WidgetDef, r: [f32; 4]) {
        let Shown { ctx, def, layout, input, .. } = *on;
        // Where on the map a click on the minimap points, in map units.
        let mut centre_on: Option<[f32; 2]> = None;
        // The whole map, small, in its own (round) window: the view's
        // zoom and pan are set aside while it draws.
        let (zoom, pan) = (self.zoom, self.pan);
        (self.zoom, self.pan) = (1.0, Vec2::ZERO);
        // The whole map: the fixed levels are set aside too.
        let levels = std::mem::take(&mut self.levels.0);
        self.map_round = wd.round;
        self.minimap = true;
        let (s, origin) = self.map_view(r);
        // A click centres the map there (R-UI-010); fixed levels leave a
        // system's picture for the closest map.
        if input.clicked_in(r) {
            self.minimap_held = true;
        }
        self.minimap_held &= input.down || input.clicked;
        if self.minimap_held {
            let at = (input.mouse - origin) / s;
            centre_on = Some([at.x, at.y]);
        }
        self.map_labels = None;
        let icons = self.star_icons(ctx, def);
        self.campaign.freighters_in_flight_into(def, &mut self.flights);
        self.draw_map(&ctx.ui, def, r, s, origin, layout.scale * 0.6, &icons);
        self.minimap = false;
        self.mark_view(wd.colour.map_or(ctx.ui.colour("accent"), |c| Color::new(c[0], c[1], c[2], c[3])), r, s, origin);
        self.levels.0 = levels;
        (self.zoom, self.pan) = (zoom, pan);
        if let Some(at) = centre_on.take() {
            self.centre_map(at);
        }
    }

    /// Marks on the minimap (window `r`, scale `s`) what the main map shows (R-UI-010).
    fn mark_view(&self, colour: Color, r: [f32; 4], s: f32, origin: Vec2) {
        let Some((at, half, round)) = self.main_view else { return };
        let c = origin + vec2(at[0], at[1]) * s;
        let (w, h) = (half[0] * s, half[1] * s);
        // As a chain of short lines, each kept inside the minimap's own window.
        let corners: Vec<Vec2> = if round {
            (0..=48).map(|k| c + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 48.0) * w.min(h)).collect()
        } else {
            [(-w, -h), (w, -h), (w, h), (-w, h), (-w, -h)].iter().map(|(x, y)| c + vec2(*x, *y)).collect()
        };
        // Cross-hairs from the mark out to the window's edge.
        let far = r[2].max(r[3]);
        let (w, h) = if round { (w.min(h), w.min(h)) } else { (w, h) };
        for (near, d) in [(w, vec2(1.0, 0.0)), (w, vec2(-1.0, 0.0)), (h, vec2(0.0, 1.0)), (h, vec2(0.0, -1.0))] {
            if let Some((p, q)) = clip_segment(c + d * near, c + d * far, r, self.map_round) {
                draw_line(p.x, p.y, q.x, q.y, 1.5, colour);
            }
        }
        for pair in corners.windows(2) {
            if let Some((p, q)) = clip_segment(pair[0], pair[1], r, self.map_round) {
                draw_line(p.x, p.y, q.x, q.y, 1.5, colour);
            }
        }
    }

    /// The star map (or, at its closest level, the chosen system's picture).
    fn map_widget(&mut self, on: &Shown, wd: &WidgetDef, r: [f32; 4]) {
        let Shown { ctx, def, screen, layout, .. } = *on;
        self.map_round = wd.round;
        self.levels = (wd.zoom_levels.clone(), layout.scale);
        self.base_pics = (wd.base_portraits.clone(), wd.base_portrait_frames);
        self.outpost_tex =
            wd.outpost_marker.clone().and_then(|m| self.image_keyed(ctx, &m, screen.pack, m.starts_with("original:")));
        for (k, kind) in MARKER_KINDS.iter().enumerate() {
            let img = wd.markers.iter().find(|(n, _)| n == kind).map(|(_, v)| v.clone());
            self.marker_tex[k] = img.and_then(|m| self.image_keyed(ctx, &m, screen.pack, m.starts_with("original:")));
        }
        self.look.clone_from(&wd.objects);
        let icons = self.look.as_ref().map(|l| l.icons.clone()).unwrap_or_default();
        self.mark_icons = icons
            .into_iter()
            .filter_map(|(k, image)| Some((k, self.image_keyed(ctx, &image, screen.pack, false)?)))
            .collect();
        // The first time it is shown, near enough to read, about the first base.
        if let Some(look) = self.look.as_ref().filter(|_| !self.framed) {
            self.zoom = look.zoom;
            if let Some(b) = self.campaign.bases.first().filter(|_| look.zoom > 1.0) {
                self.centre_map(self.campaign.systems[b.system].pos);
            }
        }
        self.framed = true;
        self.open_at = wd.system.as_ref().map(|v| v.open_at);
        let closest = self.picture_level();
        if closest.is_none_or(|n| self.level > n) {
            // (`--map-level 2` on a map that zooms freely means its one level.)
            self.level = closest.filter(|_| wd.zoom_levels.is_empty()).unwrap_or(0);
        }
        // The closest level: the selected system instead of the map.
        self.main_view = None;
        if self.inside_one() {
            self.draw_system(ctx, def, wd, r, &layout, screen.pack);
            // Lines on a plate of their own are in nobody's way here; over the map they would be.
            if let Some(d) = wd.details.as_ref().filter(|d| !d.places.is_empty()) {
                self.draw_details(ctx, def, d, &layout, r);
            }
            for (_, p) in &self.facility_spots {
                let half = 7.0 * layout.scale;
                ctx.ui.focus.spot([p.x - half, p.y - half, half * 2.0, half * 2.0]);
            }
            // (The system is in the middle of the map under its picture.)
            ctx.ui.focus.spot_at([r[0] + r[2] * 0.3, r[1] + r[3] * 0.3, r[2] * 0.4, r[3] * 0.4], true);
            return;
        }
        let (s, origin) = self.map_view(r);
        let middle = (vec2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5) - origin) / s;
        self.main_view = Some(([middle.x, middle.y], [r[2] * 0.5 / s, r[3] * 0.5 / s], wd.round));
        self.map_half = wd.rect[2] * 0.5;
        self.set_sky(ctx, &wd.backdrop, r, middle, &layout, screen.pack);
        // Labels need their font; without it the map names every star.
        self.map_labels = wd
            .labels
            .clone()
            .filter(|l| l.font.as_deref().and_then(|f| ctx.ui.sheet(f)).is_some())
            .map(|l| (l, layout));
        let icons = self.star_icons(ctx, def);
        self.campaign.freighters_in_flight_into(def, &mut self.flights);
        self.draw_map(&ctx.ui, def, r, s, origin, layout.scale, &icons);
        if let Some(d) = &wd.details {
            self.draw_details(ctx, def, d, &layout, r);
        }
        self.map_spots(&ctx.ui, def, r, s, origin, layout.scale);
    }

    /// The list of the widget's tab, drawn as the original's or as a panel.
    fn list_widget(&mut self, on: &Shown, wi: usize, wd: &WidgetDef, r: [f32; 4]) {
        let Shown { ctx, def, screen, layout, input, si, .. } = *on;
        if let Some(tab) = wd.source.as_deref().and_then(tab_of) {
            self.enter_list((si, wi), tab, &wd.list.kinds, wd.list.socket_layout.as_deref());
            if self.groups != wd.list.groups {
                self.groups = wd.list.groups.clone();
            }
            let art = wd.font.as_deref().and_then(|f| ctx.ui.sheet(f)).is_some();
            let hit = if art {
                self.draw_list_art(ctx, def, wd, screen.pack, &layout, &input)
            } else {
                self.draw_panel(&ctx.ui, def, r, &input, layout.scale)
            };
            if let Some(a) = hit {
                self.act(def, a);
            }
        }
    }

    /// Whether a panel's widgets are shown; `!<panel>`: while that one is not.
    fn panel_shown(&self, panel: &str) -> bool {
        if let Some((one, others)) = panel.split_once(',') {
            return self.panel_shown(one.trim()) && self.panel_shown(others.trim());
        }
        match panel.strip_prefix('!') {
            Some(p) => !self.panel_shown(p),
            // One the screen shows by itself: while one of the player's probes is selected.
            None if panel == "own_probe" => self.chosen_probe().is_some(),
            None => !self.hidden_panels.iter().any(|x| x == panel),
        }
    }

    /// The dimmed dialog box, if the screen is one, and its background picture.
    fn draw_backdrop(&mut self, ctx: &AppContext, screen: &ScreenLayout, layout: &crate::hud::Layout) {
        let (w, h) = (screen_width(), screen_height());
        if let Some(f) = screen.frame {
            // A dialog's box: what is under it is dimmed.
            draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.45));
            caption::dialog_frame(&ctx.ui, f.map(|v| v as i32), screen.frame_style, layout, None);
        }
        if let Some(img) = &screen.background {
            if let Some(tex) = self.image(ctx, img, screen.pack) {
                let r = layout.full();
                draw_texture_ex(
                    &tex,
                    r[0],
                    r[1],
                    WHITE,
                    DrawTextureParams { dest_size: Some(vec2(r[2], r[3])), ..Default::default() },
                );
            }
        }
    }

    /// Hover help on the top screen: a floating box once the cursor rests (RQ-UI-10).
    fn hover_help(&mut self, on: &Shown, hovered_tip: Option<(usize, usize, [f32; 4])>) {
        let Shown { ctx, layout, input, .. } = *on;
        let rules = &ctx.content.rules;
        let cursor =
            [(input.mouse.x - layout.offset.x) / layout.scale, (input.mouse.y - layout.offset.y) / layout.scale];
        let held = input.down || is_mouse_button_down(MouseButton::Right);
        let hovered = hovered_tip.map(|(s, w, _)| (s, w));
        if let Some((s, w)) = self.floater.update(hovered, [cursor[0] as i32, cursor[1] as i32], held) {
            if let (Some((_, _, rect)), Some(wd)) = (hovered_tip, rules.screens.get(s).and_then(|sc| sc.items.get(w))) {
                let tip = if wd.kind == WidgetKind::Stations { self.lab.tip.as_deref() } else { None };
                draw_floater(
                    ctx,
                    tip.or(wd.tip.as_deref()).unwrap_or(""),
                    rect,
                    cursor[0] as i32,
                    &layout,
                    &mut self.glyphs,
                );
            }
        }
    }

    /// Carries out what a fired widget asks for. Returns what the app is to do next.
    fn apply_action(&mut self, ctx: &AppContext, def: &StrategyDef, action: Option<UiAction>) -> Option<Next> {
        let action = self.leave_form(def, action);
        let rules = &ctx.content.rules;
        let mut next = None;
        match action {
            Some(UiAction::Open(to)) | Some(UiAction::MenuOpen(to)) | Some(UiAction::Replace(to))
                if rules.screens.iter().any(|s| s.id == to && s.dialog) =>
            {
                if let Some(h) = self.history.as_mut() {
                    h.open_dialog(&to);
                }
            }
            Some(UiAction::Open(to)) => {
                if let Some(h) = self.history.as_mut() {
                    h.push(&to);
                }
            }
            Some(UiAction::MenuOpen(to)) => {
                if let Some(h) = self.history.as_mut() {
                    h.menu(&to);
                }
            }
            Some(UiAction::Replace(to)) => {
                if let Some(h) = self.history.as_mut() {
                    h.replace(&to);
                }
            }
            Some(UiAction::Battle(true)) => next = self.launch(),
            Some(UiAction::Mission(true)) => self.launch_mission(def),
            // (The launch dialog left by its Back button sends nobody.)
            Some(UiAction::Mission(false) | UiAction::Back) if self.cancel_mission() => {}
            Some(UiAction::Mission(false)) => {}
            // (A briefing left by its Back button is an abort.)
            Some(UiAction::Battle(false) | UiAction::Back) if self.abort() => {}
            // (The main menu's items mean nothing inside a campaign.)
            Some(UiAction::Battle(false) | UiAction::Title(_) | UiAction::Option(..)) => {}
            Some(UiAction::Back) => {
                // On the first screen there is nothing to go back to: the game menu.
                if self.history.as_mut().is_some_and(|h| !h.back()) {
                    self.game_menu = true;
                }
            }
            Some(UiAction::Speed(n)) => self.speed = n.min(def.clock.speeds.len().saturating_sub(1)),
            Some(UiAction::Save) => self.saving = Some(Default::default()),
            Some(UiAction::GameMenu) => self.game_menu = true,
            Some(UiAction::Menu) => {
                let _ = self.save(ctx);
                next = Some(Next::Menu);
            }
            Some(UiAction::Testbed) => self.testbed = true,
            Some(UiAction::Traffic) => self.traffic = !self.traffic,
            Some(UiAction::Hide(p)) => {
                if !self.hidden_panels.contains(&p) {
                    self.hidden_panels.push(p);
                }
            }
            Some(UiAction::Show(p)) => self.hidden_panels.retain(|x| *x != p),
            Some(UiAction::Toggle(p)) => {
                if self.panel_shown(&p) {
                    self.hidden_panels.push(p);
                } else {
                    self.hidden_panels.retain(|x| *x != p);
                }
            }
            Some(UiAction::MissionChoose) => self.choose_mission(),
            Some(UiAction::MissionLead) => self.next_leader(def),
            Some(UiAction::ProbeRetire) => {
                if let Some(Sel::Probe(p)) = self.sel {
                    self.act(def, Act::RetireProbe(p));
                }
            }
            Some(pose @ (UiAction::View(_) | UiAction::Turn(_) | UiAction::Zoom(_))) => self.pose = Some(pose),
            Some(UiAction::OverlayNext) => {
                self.overlay = match self.overlay {
                    facts::Overlay::Normal => facts::Overlay::Defences,
                    facts::Overlay::Defences => facts::Overlay::Damage,
                    facts::Overlay::Damage => facts::Overlay::Normal,
                };
            }
            Some(UiAction::Order(crate::content::screens::OrderOp::Submit)) => self.submit_order(def),
            Some(UiAction::Order(crate::content::screens::OrderOp::Cancel)) => self.cancel_order(),
            Some(UiAction::Base(by)) => {
                let next = self.campaign.next_workplace(def, self.base, by);
                if next == self.base {
                    self.say("There is no other base to show");
                }
                self.base = next;
            }
            Some(UiAction::BaseName) => self.ask_name(naming::Naming::Base(self.base)),
            Some(UiAction::BaseGone) => {
                if let Some(b) = self.campaign.bases.get(self.base) {
                    let ask = &def.words.ask_dismantle_base;
                    let ask = if ask.is_empty() { "Dismantle %s?" } else { ask };
                    self.confirm = Some((ask.replace("%s", &b.name), Act::DismantleBase));
                }
            }
            Some(UiAction::Craft(op)) => self.craft_op(def, op),
            Some(UiAction::Overlay(k)) => {
                self.overlay =
                    [facts::Overlay::Normal, facts::Overlay::Defences, facts::Overlay::Damage][k as usize % 3];
            }
            Some(UiAction::Period(by)) => self.period = self.period.step(by, self.campaign.history.len()),
            Some(UiAction::Category(by)) => {
                let n = self.categories(def).len().max(1) as i32;
                self.category = (self.category as i32 + by).rem_euclid(n) as usize;
                self.list = ListView::default();
            }
            Some(UiAction::Heading(n, screen)) => {
                if let (Some(to), Some(h)) = (screen, self.history.as_mut()) {
                    h.push(&to);
                }
                // (Counted over all headings of the entries, known or not.)
                let mut all: Vec<&str> = Vec::new();
                for e in &def.story.encyclopaedia {
                    let h = e.category.as_deref().unwrap_or(facts::GENERAL);
                    if !all.contains(&h) {
                        all.push(h);
                    }
                }
                self.heading = all.get(n).map(|h| h.to_string());
                let shown = self.categories(def);
                self.category = shown.iter().position(|h| Some(h) == self.heading.as_ref()).unwrap_or(0);
                self.list.selected = 0;
            }
            Some(UiAction::NewBase) => {
                (self.placing, self.site_why) = (true, None);
                self.level = 0;
                self.history = None;
                self.say("Click the system to build the new base in");
            }
            Some(UiAction::Topic(op)) => self.topic_op(def, op),
            Some(op @ (UiAction::Origin | UiAction::Swap | UiAction::Carrier)) => self.shipping_op(def, &op),
            Some(UiAction::Destination) if crate::campaign::haulage::carriers(def).is_some() => {
                self.shipping_op(def, &UiAction::Destination)
            }
            Some(UiAction::Destination) => self.next_destination(def),
            Some(UiAction::List(op)) => self.list_op(def, op),
            None => {}
        }
        next
    }

    /// A button of the fitting screen, on the craft chosen in its list.
    fn craft_op(&mut self, def: &StrategyDef, op: CraftOp) {
        match (op, self.chosen_craft()) {
            (_, None) => self.say("Choose a craft first"),
            (CraftOp::Best, Some(k)) => self.act(def, Act::FitBest(k)),
            (CraftOp::Clear, Some(k)) => self.act(def, Act::ClearFit(k)),
            (CraftOp::Remove, Some(_)) => self.act(def, Act::Unfit),
            (CraftOp::Rename, Some(k)) => self.ask_name(naming::Naming::Craft(k)),
            (CraftOp::Save, Some(k)) => self.ask_name(naming::Naming::Config(k)),
            (CraftOp::Delete, Some(_)) => {
                let rows = self.config_rows(def);
                let chosen = rows.get(self.config).and_then(Row::default_act);
                match chosen {
                    Some(Act::ApplyConfig(i)) => self.act(def, Act::DeleteConfig(i)),
                    _ => self.say("Choose a saved configuration first"),
                }
            }
        }
    }

    /// A button that steps through, pages or acts on the list.
    fn list_op(&mut self, def: &StrategyDef, op: ListOp) {
        let rows = self.rows(def);
        match op {
            // The list's own fit brings the new selection into view next frame.
            ListOp::Prev => self.list.step(-1, rows.len(), usize::MAX),
            ListOp::Next => self.list.step(1, rows.len(), usize::MAX),
            ListOp::TextUp => self.text_line = self.text_line.saturating_sub(1),
            // (Drawing the text keeps it from scrolling past its end.)
            ListOp::TextDown => self.text_line += 1,
            // A page keeps the selection in the same cell of the next one.
            ListOp::PageUp => {
                self.list.first = self.list.first.saturating_sub(self.page);
                self.list.selected = self.list.selected.saturating_sub(self.page);
            }
            ListOp::PageDown => {
                if self.list.first + self.page < rows.len() {
                    self.list.first += self.page;
                    self.list.selected = (self.list.selected + self.page).min(rows.len() - 1);
                }
            }
            ListOp::Act(n) => {
                if let Some(a) = rows.get(self.list.selected).and_then(|r| r.acts.get(n)).map(|(_, a)| *a) {
                    self.act(def, a);
                }
            }
        }
    }
}
