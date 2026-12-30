//! # The Map page of a mission
//!
//! The battlefield seen from above, from the side and in depth, with tools that put things
//! down, a list of what there is, and the numbers of the chosen one. This module holds the
//! page's state and reads the input; [`super::draw`] draws the views, [`super::view`] does
//! their arithmetic, [`crate::mission::plan`] says where everything stands and
//! [`crate::content::mission_edit::map`] what a change does to the mission.
//!
//! **The plan is kept**, and worked out anew only when the mission changes (or while
//! something is dragged, when it shows the mission as it would become).

use super::draw::{self, Deep, Look};
use super::textbox::{self, TextBox};
use super::view::{self, Arrangement, Flat, Orbit, View};
use crate::app::widgets::{contains, Rect4};
use crate::app::workshop::Drawer;
use crate::app::AppContext;
use crate::content::mission_edit::map::{self, Kind, Names, New, Prop, Stands, Target};
use crate::content::mission_edit::{Change, Doc, Library};
use crate::content::rules::{Ruleset, ShipKind};
use crate::content::Content;
use crate::mission::plan::{Plan, Stand};
use crate::render::gpu::ModelCache;
use crate::sim::collision::Shape;
use glam::{vec2, Vec2, Vec3};
use macroquad::prelude::{get_time, is_key_down, is_key_pressed, is_mouse_button_down, KeyCode, MouseButton};
use std::sync::Arc;

const LIST: Rect4 = [904.0, 142.0, 336.0, 188.0];
const PANEL: Rect4 = [904.0, 334.0, 336.0, 282.0];
/// How far text keeps from the edge of a panel: the skin's frames have wide corners.
const INSET: f32 = 18.0;
/// Where the three buttons of the view in depth are, at its lower right.
fn depth_buttons(r: Rect4) -> Rect4 {
    [r[0] + r[2] - 196.0, r[1] + r[3] - 28.0, 188.0, 22.0]
}

/// The height of a row of the list and of the numbers.
const ROW: f32 = 19.0;
const LINE: f32 = 21.0;
/// How near a press must be to take something, in design units.
const REACH: f32 = 9.0;

/// What the map needs of the game's content: the campaign with this mod, loaded once.
pub(super) struct Ground {
    content: Content,
    rules: Arc<Ruleset>,
    shapes: Arc<Vec<Shape>>,
    /// The map's own models: another content numbers its packs differently from the game's,
    /// so the renderer's cache must not be shared.
    models: ModelCache,
    names: Names,
}

impl Ground {
    pub(super) fn new(content: Content) -> Ground {
        let rules = Arc::new(content.rules.clone());
        let shapes = Arc::new(crate::soak::collision_shapes(&content));
        let mut names = Names {
            classes: rules.ships.iter().map(|c| c.id.clone()).collect(),
            factions: rules.factions.iter().map(|f| f.id.clone()).collect(),
            environments: rules.environments.iter().map(|e| e.id.clone()).collect(),
        };
        names.classes.sort();
        Ground { content, rules, shapes, models: ModelCache::default(), names }
    }

    /// The collision shape of every ship class, by class index.
    pub(super) fn shapes(&self) -> &[Shape] {
        &self.shapes
    }

    /// The rules of the content with this mod, which the other pages' lists are made from.
    pub(super) fn rules(&self) -> &Ruleset {
        &self.rules
    }

    /// The attachment points of a class's model: by name, or by number where it has none.
    pub(super) fn mounts(&self, class: &str) -> Vec<String> {
        let shape = self.rules.ship_id(class).and_then(|c| self.shapes.get(c.0 as usize));
        let mounts = shape.map_or(&[][..], |s| &s.mounts[..]);
        mounts.iter().enumerate().map(|(k, (name, ..))| name.clone().unwrap_or_else(|| k.to_string())).collect()
    }

    /// The classes a tool offers, the most usual first. What is usual is read from the
    /// missions there are, so that no campaign's names are written here.
    fn classes(&self, tool: Tool) -> Vec<String> {
        let rules = &self.rules;
        let fits = |id: &str| {
            let Some(class) = rules.ship_id(id).map(|c| rules.ship(c)) else { return false };
            let still = class.max_speed <= 0.0;
            match tool {
                Tool::Mine => class.kind == ShipKind::Mine,
                Tool::Rock => still && class.kind != ShipKind::Mine,
                // "Any other object": not a warship that flies, not a mine.
                Tool::Box => {
                    class.kind != ShipKind::Mine
                        && (still || !matches!(class.kind, ShipKind::Fighter | ShipKind::Capital))
                }
                _ => true,
            }
        };
        let mut used: std::collections::BTreeMap<String, usize> = Default::default();
        for m in &rules.missions {
            let fields = match tool {
                Tool::Rock => m.hazards.asteroids.iter().chain(&m.hazards.asteroid_fields).collect::<Vec<_>>(),
                Tool::Mine => m.hazards.minefield.iter().chain(&m.hazards.minefields).collect(),
                _ => Vec::new(),
            };
            for class in fields.iter().map(|f| &f.class) {
                *used.entry(class.clone()).or_default() += 1;
            }
            if tool == Tool::Group {
                for r in m.roles.iter().filter(|r| r.ai == crate::content::scenario::AiRole::Enemy && !r.protect) {
                    for class in &r.classes {
                        *used.entry(class.clone()).or_default() += 1;
                    }
                }
            }
        }
        let mut out: Vec<String> = self.names.classes.iter().filter(|c| fits(c)).cloned().collect();
        // (Stable: equally usual ones stay in the order of their names.)
        out.sort_by_key(|c| std::cmp::Reverse(used.get(c).copied().unwrap_or(0)));
        out
    }

    fn plan(&self, id: &str, node: &crate::formats::yaml::Node) -> Result<Plan, String> {
        let pack = self.content.packs.len().saturating_sub(1);
        let def = crate::content::rules::mission_as_flown(&self.rules, id, node, pack)?;
        Plan::new(&def, self.rules.clone(), self.shapes.clone())
    }
}

/// What a press on a view does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Tool {
    #[default]
    Pick,
    Start,
    Group,
    Jump,
    Rock,
    Mine,
    Hole,
    Storm,
    Box,
}

const TOOLS: [(Tool, &str); 9] = [
    (Tool::Pick, "Pick"),
    (Tool::Start, "Start"),
    (Tool::Group, "Group"),
    (Tool::Jump, "Jump"),
    (Tool::Rock, "Rock"),
    (Tool::Mine, "Mine"),
    (Tool::Hole, "Hole"),
    (Tool::Storm, "Storm"),
    (Tool::Box, "Box"),
];

/// What the next thing put down will be.
#[derive(Debug, Default)]
struct Brush {
    /// Places in the tool's lists of classes and factions (faction 0: the class's own).
    class: usize,
    faction: usize,
    /// Rock and Mine: one thing instead of a field.
    single: bool,
}

/// Something held by the pointer.
struct Drag {
    view: View,
    rect: Rect4,
    /// Where the press was, design units.
    from: Vec2,
    target: Target,
    stands: Stands,
    /// Where it was drawn when taken.
    at: Vec3,
    /// What letting go will do; empty until the pointer has moved.
    changes: Vec<Change>,
    moved: bool,
}

/// The state of the page.
#[derive(Default)]
pub(super) struct MapPage {
    arrangement: Arrangement,
    flat: Flat,
    orbit: Orbit,
    /// The views have been fitted to the battlefield once.
    fitted: bool,
    pub selected: Option<Target>,
    tool: Tool,
    brush: Brush,
    drag: Option<Drag>,
    /// Turning (`false`) or panning (`true`) a view, and where the pointer was.
    moving: Option<(View, Rect4, bool, Vec2)>,
    /// The view last pressed in: keys act on it.
    active: Option<View>,
    /// The last press on a thing, for a double click.
    pressed: Option<(Target, f64)>,
    plan: Option<Plan>,
    /// The revision and the dragged changes the plan was made for.
    built: Option<(u64, Vec<Change>)>,
    error: String,
    /// The number being typed: which property.
    typing: Option<(usize, TextBox)>,
    /// The first row of the list shown.
    first: usize,
    /// The row the list was last scrolled to show.
    seen: Option<usize>,
    stars: Vec<Vec3>,
}

impl MapPage {
    /// A tool other than Pick is out, which Esc puts away.
    pub(super) fn has_tool(&self) -> bool {
        self.tool != Tool::Pick
    }

    pub(super) fn typing(&self) -> bool {
        self.typing.is_some()
    }

    /// The view in depth was pressed in last, so the arrows turn it.
    pub(super) fn wants_arrows(&self) -> bool {
        self.active == Some(View::Depth)
    }

    fn rebuild(&mut self, doc: &Doc, library: &Library, ground: &Ground) {
        let changes = self.drag.as_ref().map(|d| d.changes.clone()).unwrap_or_default();
        let key = (doc.revision(), changes);
        if self.built.as_ref() == Some(&key) {
            return;
        }
        match ground.plan(&doc.id, &doc.tried(library, &key.1)) {
            Ok(plan) => {
                self.plan = Some(plan);
                self.error.clear();
            }
            // The last plan that could be made stays on the screen.
            Err(e) => self.error = e,
        }
        self.built = Some(key);
    }

    /// The views fitted to all there is.
    fn fit(&mut self) {
        let Some(plan) = &self.plan else { return };
        let points: Vec<Vec3> = plan.things.iter().map(|s| s.at).collect();
        let views = self.arrangement.views();
        if let Some((_, r)) = views.iter().find(|(v, _)| *v != View::Depth) {
            self.flat = Flat::fit(&points, *r);
        }
        let depth = views.iter().find(|(v, _)| *v == View::Depth).map_or(view::AREA, |(_, r)| *r);
        self.orbit.fit(&points, depth);
    }

    /// Puts the picked thing in the middle of the views.
    fn go_to_picked(&mut self) {
        let Some(s) = self.picked_stand() else { return };
        let at = s.at;
        self.flat.centre = at;
        self.orbit.target = at;
        self.orbit.distance = self.orbit.distance.min(2000.0);
    }

    fn picked_stand(&self) -> Option<&Stand> {
        // (The way in and out stand for no one row of the list.)
        let target = self.selected.as_ref().filter(|t| **t != Target::Surroundings)?;
        self.plan.as_ref()?.find(target)
    }

    fn selected(&self) -> Target {
        self.selected.clone().unwrap_or(Target::Start)
    }

    /// Makes `changes` and says if they were refused.
    fn apply(&mut self, doc: &mut Doc, library: &Library, changes: Result<Vec<Change>, String>, message: &mut String) {
        match changes {
            Ok(c) => {
                doc.set_all(library, &c);
                message.clear();
            }
            Err(e) => *message = e,
        }
    }

    fn put_down(&mut self, doc: &mut Doc, library: &Library, ground: &Ground, place: Vec3, message: &mut String) {
        let classes = ground.classes(self.tool);
        let class = classes.get(self.brush.class % classes.len().max(1)).cloned();
        let faction = self.brush.faction.checked_sub(1).and_then(|i| ground.names.factions.get(i).cloned());
        let need = || class.clone().ok_or("the pack has no class for this".to_string());
        let kind = |c: &str| ground.rules.ship_id(c).map(|id| ground.rules.ship(id));
        let new = match self.tool {
            Tool::Pick => return,
            Tool::Start => Ok(New::Start),
            Tool::Jump => Ok(New::Jump),
            Tool::Hole => Ok(New::Hole),
            Tool::Storm => Ok(New::Storm),
            Tool::Group => need().map(|class| {
                let still = kind(&class).is_some_and(|c| c.max_speed <= 0.0);
                New::Group { class, faction, still }
            }),
            Tool::Rock | Tool::Mine if !self.brush.single => {
                need().map(|class| New::Field { class, mines: self.tool == Tool::Mine })
            }
            Tool::Rock => need().map(|class| New::Object { class, faction, scenery: true }),
            Tool::Mine | Tool::Box => need().map(|class| New::Object { class, faction, scenery: false }),
        };
        let start = self.plan.as_ref().map_or(Vec3::ZERO, |p| p.start);
        match new.and_then(|n| map::add(&doc.effective(library), &n, start, place)) {
            Ok((changes, target)) => {
                doc.set_all(library, &changes);
                self.selected = Some(target);
                self.tool = Tool::Pick;
                message.clear();
            }
            Err(e) => *message = e,
        }
    }

    fn remove(&mut self, doc: &mut Doc, library: &Library, message: &mut String) {
        let target = self.selected();
        match map::remove(&doc.effective(library), &target) {
            Ok(changes) => {
                doc.set_all(library, &changes);
                self.selected = None;
                message.clear();
            }
            Err(e) => *message = e,
        }
    }

    /// One frame of the page. `message` is the line at the foot.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn frame(
        &mut self,
        ctx: &AppContext,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        ground: &mut Ground,
        message: &mut String,
    ) {
        self.rebuild(doc, library, ground);
        if !self.fitted && self.plan.is_some() {
            self.fit();
            self.fitted = true;
        }
        // Something that an undo took away is no longer picked.
        if let (Some(s), Some(plan)) = (&self.selected, &self.plan) {
            if *s != Target::Surroundings && plan.find(s).is_none() && self.error.is_empty() {
                self.selected = None;
            }
        }
        if !self.typing() {
            self.keys(d, doc, library, message);
        }
        self.tools(d, doc, library, ground, message);
        self.pointer(d, doc, library, ground, message);
        self.views(ctx, d, ground);
        self.list(ctx, d);
        self.panel(d, doc, library, ground, message);
        let hint = match (self.tool, self.active) {
            (Tool::Pick, Some(View::Depth)) => {
                "Drag: turn or move (Alt: up/down).  Right drag: pan.  Wheel: zoom.  Arrows: turn.  F: picked."
            }
            (Tool::Pick, _) => "Drag: move (Shift: 100 m).  Right drag: pan.  Wheel: zoom.  V: views.  Del: remove.",
            _ => "Press in a view to put it there.  Esc: back to Pick.",
        };
        d.text(hint, 252.0, 654.0, 14.0, "dim");
        if !self.error.is_empty() {
            let why = d.cut(&format!("The mission does not load: {}", self.error), view::AREA[2] - 20.0, 13.0);
            d.text(&why, view::AREA[0] + 8.0, view::AREA[1] + view::AREA[3] - 24.0, 13.0, "accent");
        }
    }

    fn keys(&mut self, d: &Drawer, doc: &mut Doc, library: &Library, message: &mut String) {
        if d.input.escape && self.tool != Tool::Pick {
            self.tool = Tool::Pick;
        }
        if is_key_pressed(KeyCode::V) {
            self.arrangement = self.arrangement.next();
            self.fit();
        }
        if is_key_pressed(KeyCode::F) {
            self.go_to_picked();
        }
        if is_key_pressed(KeyCode::Delete) || is_key_pressed(KeyCode::Backspace) {
            self.remove(doc, library, message);
        }
        let zoom = [(KeyCode::Equal, 1.3), (KeyCode::KpAdd, 1.3), (KeyCode::Minus, 0.77), (KeyCode::KpSubtract, 0.77)];
        for (key, factor) in zoom {
            if is_key_pressed(key) {
                match self.active {
                    Some(View::Depth) => self.orbit.zoom(factor),
                    _ => self.flat.scale *= factor,
                }
            }
        }
        if self.wants_arrows() {
            let held = |k| is_key_down(k) as i8 as f32;
            let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
            if !shift {
                let turn = vec2(held(KeyCode::Right) - held(KeyCode::Left), held(KeyCode::Down) - held(KeyCode::Up));
                self.orbit.turn(-turn * 3.0);
            }
        }
    }

    fn tools(&mut self, d: &Drawer, doc: &mut Doc, library: &Library, ground: &Ground, message: &mut String) {
        d.group();
        for (i, (tool, name)) in TOOLS.iter().enumerate() {
            let r = [40.0, 142.0 + i as f32 * 42.0, 64.0, 36.0];
            if d.button(r, name, true) {
                self.tool = *tool;
                self.brush = Brush::default();
                // A storm is everywhere: there is no place to press.
                if *tool == Tool::Storm {
                    self.put_down(doc, library, ground, Vec3::ZERO, message);
                }
            }
            if self.tool == *tool {
                d.mark(r);
            }
        }
        d.group();
        if d.button([40.0, 532.0, 64.0, 26.0], self.arrangement.label(), true) {
            self.arrangement = self.arrangement.next();
            self.fit();
        }
        if d.button([40.0, 562.0, 64.0, 26.0], "Fit all", true) {
            self.fit();
        }
    }

    /// The mouse, or the trackpad, over the views.
    fn pointer(&mut self, d: &Drawer, doc: &mut Doc, library: &Library, ground: &Ground, message: &mut String) {
        let mouse = d.design(d.input.mouse);
        let under = self.arrangement.views().into_iter().find(|(_, r)| contains(*r, mouse));
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        let right = is_mouse_button_down(MouseButton::Right);

        if let Some((view, r)) = under {
            // Zoom and pan: two fingers move, a pinch or the wheel zooms.
            let factor = match d.input.fingers {
                Some(f) => {
                    self.pan(view, r, f / d.scale());
                    1.0 + d.input.pinch
                }
                None if d.input.wheel != 0.0 => 1.18f32.powf(d.input.wheel.signum()),
                None => 1.0 + d.input.pinch,
            };
            if factor != 1.0 {
                match view {
                    View::Depth => self.orbit.zoom(factor),
                    _ => self.flat.zoom(view, r, mouse, factor),
                }
            }
            if d.input.look_up {
                self.moving = Some((view, r, true, mouse));
                self.active = Some(view);
            }
        }
        // Shift + arrows and the right stick.
        if d.input.pan != Vec2::ZERO {
            let view = self.active.unwrap_or(View::Above);
            if let Some((v, r)) = self.arrangement.views().into_iter().find(|(v, _)| *v == view) {
                self.pan(v, r, -d.input.pan);
            }
        }

        if d.input.clicked {
            // (The buttons lie on the view in depth; a press on them is not one on the view.)
            match under.filter(|(v, r)| *v != View::Depth || !contains(depth_buttons(*r), mouse)) {
                Some((view, r)) => self.press(doc, library, ground, (view, r), mouse, message),
                // A press elsewhere gives the arrows back to the focus.
                None => self.active = None,
            }
        }

        if let Some((view, r, pans, from)) = self.moving {
            if pans && right || !pans && d.input.down {
                let delta = mouse - from;
                if pans {
                    self.pan(view, r, delta);
                } else {
                    self.orbit.turn(delta);
                }
                self.moving = Some((view, r, pans, mouse));
            } else {
                self.moving = None;
            }
        }

        let Some(mut drag) = self.drag.take() else { return };
        if d.input.down || d.input.released {
            let moved = mouse - drag.from;
            drag.moved |= moved.length() > 3.0;
            if drag.moved {
                let delta = match drag.view {
                    View::Depth => {
                        let alt = is_key_down(KeyCode::LeftAlt) || is_key_down(KeyCode::RightAlt);
                        if alt {
                            Vec3::new(0.0, -moved.y / self.orbit.scale_at(drag.rect, drag.at), 0.0)
                        } else {
                            let on = |p| self.orbit.on_level(drag.rect, p, drag.at.y);
                            on(mouse).zip(on(drag.from)).map_or(Vec3::ZERO, |(a, b)| a - b)
                        }
                    }
                    view => self.flat.to_world(view, moved),
                };
                let step = if shift { 100.0 } else { 10.0 };
                match map::drag(&doc.effective(library), &drag.target, drag.stands, delta, step) {
                    Ok(changes) => drag.changes = changes,
                    Err(e) => *message = e,
                }
            }
        }
        if d.input.down && !d.input.released {
            self.drag = Some(drag);
        } else if !drag.changes.is_empty() {
            // One drag is one step to undo.
            doc.set_all(library, &drag.changes);
        }
    }

    fn pan(&mut self, view: View, r: Rect4, delta: Vec2) {
        match view {
            View::Depth => self.orbit.pan(r, delta),
            _ => self.flat.pan(view, delta),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn press(
        &mut self,
        doc: &mut Doc,
        library: &Library,
        ground: &Ground,
        (view, r): (View, Rect4),
        mouse: Vec2,
        message: &mut String,
    ) {
        self.active = Some(view);
        self.typing = None;
        let Some(plan) = &self.plan else { return };
        let start = plan.start;
        if self.tool != Tool::Pick {
            let place = match view {
                View::Depth => self.orbit.on_level(r, mouse, start.y),
                _ => Some(self.flat.point(view, r, mouse, start)),
            };
            if let Some(place) = place {
                self.put_down(doc, library, ground, place, message);
            }
            return;
        }
        let places: Vec<(Target, Vec2)> = plan
            .things
            .iter()
            .filter(|s| s.target != Target::Surroundings)
            .filter_map(|s| {
                let p = match view {
                    View::Depth => self.orbit.screen_of(r, s.at)?,
                    _ => self.flat.screen_of(view, r, s.at),
                };
                Some((s.target.clone(), p))
            })
            .collect();
        let Some(target) = view::hit(&places, mouse, REACH, self.selected.as_ref()) else {
            if view == View::Depth {
                self.moving = Some((view, r, false, mouse));
            }
            return;
        };
        let double = self.pressed.as_ref().is_some_and(|(t, at)| *t == target && get_time() - at < 0.4);
        self.pressed = Some((target.clone(), get_time()));
        self.selected = Some(target.clone());
        message.clear();
        if double && view == View::Depth {
            self.go_to_picked();
            return;
        }
        let Some(s) = self.picked_stand() else { return };
        match s.stands {
            Some(stands) => {
                let at = s.at;
                self.drag =
                    Some(Drag { view, rect: r, from: mouse, target, stands, at, changes: Vec::new(), moved: false });
            }
            None => *message = format!("It cannot be dragged: {}", s.fixed),
        }
    }

    fn views(&mut self, ctx: &AppContext, d: &Drawer, ground: &mut Ground) {
        let selected = self.selected();
        let Some(plan) = &self.plan else { return };
        let look = Look { ctx, rules: &ground.rules, plan, selected: &selected };
        if self.stars.is_empty() {
            self.stars = draw::stars(1);
        }
        for (v, r) in self.arrangement.views() {
            match v {
                View::Depth => {
                    let mut deep = Deep {
                        content: &ground.content,
                        models: &mut ground.models,
                        stars: &self.stars,
                        sun: Vec3::new(-0.4, 0.45, -0.8),
                        keys: self.active == Some(View::Depth),
                    };
                    draw::depth_view(&look, d, &mut deep, &self.orbit, r);
                    d.group();
                    let [x, y, ..] = depth_buttons(r);
                    if d.button([x, y, 60.0, 22.0], "Above", true) {
                        [self.orbit.yaw, self.orbit.pitch] = Orbit::ABOVE;
                    }
                    if d.button([x + 64.0, y, 60.0, 22.0], "Side", true) {
                        [self.orbit.yaw, self.orbit.pitch] = Orbit::SIDE;
                    }
                    if d.button([x + 128.0, y, 60.0, 22.0], "All", true) {
                        let points: Vec<Vec3> = plan.things.iter().map(|s| s.at).collect();
                        self.orbit.fit(&points, r);
                    }
                }
                _ => draw::flat_view(&look, d, &self.flat, v, r),
            }
        }
    }

    /// Everything there is, one row each.
    fn list(&mut self, ctx: &AppContext, d: &Drawer) {
        d.panel(LIST);
        let Some(plan) = &self.plan else { return };
        let mut rows: Vec<(Target, String, &str)> = plan
            .things
            .iter()
            .filter(|s| s.target != Target::Surroundings)
            .map(|s| {
                let note = match (&s.target, s.later, s.stands.is_some()) {
                    (Target::Jump(_), ..) => "jump point",
                    (Target::Object(_), ..) => "object",
                    (Target::Field { .. } | Target::Hole, ..) => "hazard",
                    (_, true, _) => "later",
                    (_, _, false) => "comes by",
                    _ => "",
                };
                (s.target.clone(), s.label.clone(), note)
            })
            .collect();
        // At the top, where it is found without scrolling.
        rows.insert(0, (Target::Surroundings, "surroundings".into(), "sun, sky"));
        let fit = ((LIST[3] - 2.0 * INSET) / ROW) as usize;
        let chosen = self.selected();
        let at = rows.iter().position(|(t, ..)| *t == chosen);
        // Shows the picked one when it changes; otherwise the wheel rules.
        if at != self.seen {
            if let Some(at) = at {
                self.first = self.first.clamp(at.saturating_sub(fit - 1), at);
            }
            self.seen = at;
        }
        let mouse = d.design(d.input.mouse);
        if d.input.wheel != 0.0 && contains(LIST, mouse) {
            self.first = if d.input.wheel > 0.0 { self.first.saturating_sub(1) } else { self.first + 1 };
        }
        self.first = self.first.min(rows.len().saturating_sub(fit));
        d.group();
        for (k, (target, label, note)) in rows.iter().enumerate().skip(self.first).take(fit) {
            let row = [
                LIST[0] + INSET - 6.0,
                LIST[1] + INSET + (k - self.first) as f32 * ROW,
                LIST[2] - 2.0 * INSET + 12.0,
                ROW,
            ];
            let more = [k == self.first && k > 0, k + 1 == self.first + fit && k + 1 < rows.len()];
            if ctx.ui.focus.row(d.rect(row), Some(k) == at, more) || d.input.clicked_in(d.rect(row)) {
                self.selected = Some(target.clone());
                self.typing = None;
                self.tool = Tool::Pick;
            }
            if Some(k) == at {
                let [x, y, w, h] = d.rect(row);
                macroquad::prelude::draw_rectangle(x, y, w, h, ctx.ui.colour("highlight"));
            }
            d.text(&d.cut(label, row[2] - 90.0, 13.0), row[0] + 6.0, row[1] + 14.0, 13.0, "text");
            d.text(note, row[0] + row[2] - d.measure(note, 11.0) - 6.0, row[1] + 14.0, 11.0, "dim");
        }
        if rows.len() > fit {
            let h = LIST[3] - 2.0 * INSET;
            let n = rows.len() as f32;
            let [x, y, w, tall] = d.rect([
                LIST[0] + LIST[2] - 10.0,
                LIST[1] + INSET + h * self.first as f32 / n,
                3.0,
                h * fit as f32 / n,
            ]);
            macroquad::prelude::draw_rectangle(x, y, w, tall, ctx.ui.colour("dim"));
        }
    }

    /// The numbers of the chosen one, or what the tool will put down.
    fn panel(&mut self, d: &Drawer, doc: &mut Doc, library: &Library, ground: &Ground, message: &mut String) {
        d.panel(PANEL);
        let x = PANEL[0] + INSET;
        let title_y = PANEL[1] + 28.0;
        if self.tool != Tool::Pick {
            self.brush_panel(d, ground);
            return;
        }
        let target = self.selected();
        let name = match &target {
            Target::Start => "Player's start".to_string(),
            Target::Role(n) => format!("Group {n}"),
            Target::Jump(k) => format!("Jump point {}", k + 1),
            Target::Object(k) => format!("Object {}", k + 1),
            Target::Field { mines: true, .. } => "Minefield".into(),
            Target::Field { .. } => "Asteroid field".into(),
            Target::Hole => "Black hole".into(),
            Target::Storm => "Ion storm".into(),
            Target::Surroundings => "Surroundings".into(),
        };
        d.text(&d.cut(&name, 220.0, 16.0), x, title_y, 16.0, "accent");
        d.group();
        let removable = !matches!(target, Target::Start | Target::Surroundings);
        if removable && d.button([PANEL[0] + PANEL[2] - INSET - 74.0, PANEL[1] + 13.0, 74.0, 20.0], "Remove", true) {
            self.remove(doc, library, message);
            return;
        }
        let mission = doc.effective(library);
        let mut props = map::properties(&mission, &target, &ground.names);
        // The storm is not on the map, so the list of the surroundings offers it.
        if target == Target::Surroundings && map::at(&mission, &map::path(&mission, &Target::Storm)).is_some() {
            props.extend(map::properties(&mission, &Target::Storm, &ground.names));
        }
        for (i, prop) in props.iter().enumerate() {
            let y = PANEL[1] + 38.0 + i as f32 * LINE;
            self.row(d, doc, library, i, prop, y, message);
        }
        let below = PANEL[1] + 42.0 + props.len() as f32 * LINE;
        let note = match self.picked_stand() {
            Some(s) if !s.fixed.is_empty() => s.fixed.clone(),
            Some(s) if s.ring.is_some() => "Its bearing is drawn by lot: anywhere on the ring.".into(),
            _ if target == Target::Surroundings => {
                let arena = self.plan.as_ref().map_or(0.0, |p| p.arena);
                format!("The edge of the battlefield is {} from its middle.", map::length(arena))
            }
            _ => String::new(),
        };
        let room = [PANEL[0] - 6.0, below - 8.0, PANEL[2] + 12.0, PANEL[1] + PANEL[3] - below + 12.0];
        if room[3] > 30.0 {
            d.paragraph(&note, room, 12.0);
        }
    }

    /// One property: its name, its value, and `< >` where there is a choice.
    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        d: &Drawer,
        doc: &mut Doc,
        library: &Library,
        i: usize,
        prop: &Prop,
        y: f32,
        message: &mut String,
    ) {
        let x = PANEL[0] + INSET;
        d.text(prop.label, x, y + 14.0, 12.0, "dim");
        let choice = matches!(prop.kind, Kind::Choice(_));
        let wide = if choice { 164.0 } else { 212.0 };
        let value = [PANEL[0] + 106.0, y + 1.0, wide, LINE - 3.0];
        let mut put = None;
        match self.typing.take() {
            Some((k, mut typed)) if k == i => {
                let act = typed.keys(false);
                typed.draw(d, value);
                if act == textbox::Act::Commit || d.input.clicked && !d.input.clicked_in(d.rect(value)) {
                    put = Some(typed.text());
                } else if act != textbox::Act::Cancel {
                    self.typing = Some((k, typed));
                }
            }
            other => {
                self.typing = other;
                let shown = prop.kind == Kind::Shown;
                if !shown {
                    d.box_of(value);
                }
                let colour = if prop.unset || shown { "dim" } else { "text" };
                d.text(&d.cut(&prop.value, wide - 8.0, 12.0), value[0] + 4.0, y + 14.0, 12.0, colour);
                d.group();
                if !shown && d.input.clicked_in(d.rect(value)) {
                    textbox::drain();
                    let now = if prop.unset { "" } else { prop.value.as_str() };
                    self.typing = Some((i, TextBox::new(now)));
                }
                if let Kind::Choice(words) = &prop.kind {
                    let at = words.iter().position(|w| w.eq_ignore_ascii_case(&prop.value));
                    let n = words.len().max(1);
                    let left = value[0] + wide + 4.0;
                    if d.button([left, value[1], 20.0, value[3]], "<", !words.is_empty()) {
                        put = words.get(at.map_or(n - 1, |a| (a + n - 1) % n)).cloned();
                    }
                    if d.button([left + 24.0, value[1], 20.0, value[3]], ">", !words.is_empty()) {
                        put = words.get(at.map_or(0, |a| (a + 1) % n)).cloned();
                    }
                }
            }
        }
        if let Some(typed) = put {
            let unchanged = typed == prop.value || prop.unset && typed.is_empty();
            if !unchanged {
                self.apply(doc, library, map::set(prop, &typed).map(|c| vec![c]), message);
            }
        }
    }

    fn brush_panel(&mut self, d: &Drawer, ground: &Ground) {
        let x = PANEL[0] + INSET;
        let name = TOOLS.iter().find(|(t, _)| *t == self.tool).map_or("", |(_, n)| *n);
        d.text(&format!("Put down: {name}"), x, PANEL[1] + 28.0, 16.0, "accent");
        let classes = ground.classes(self.tool);
        let mut y = PANEL[1] + 40.0;
        let stepper = |label: &str, value: &str, y: f32| -> i32 {
            d.text(label, x, y + 14.0, 12.0, "dim");
            let value_at = [PANEL[0] + 106.0, y + 1.0, 164.0, LINE - 3.0];
            d.box_of(value_at);
            d.text(&d.cut(value, 156.0, 12.0), value_at[0] + 4.0, y + 14.0, 12.0, "text");
            let back = d.button([value_at[0] + 168.0, value_at[1], 20.0, value_at[3]], "<", true);
            let on = d.button([value_at[0] + 192.0, value_at[1], 20.0, value_at[3]], ">", true);
            on as i32 - back as i32
        };
        d.group();
        let classed = matches!(self.tool, Tool::Group | Tool::Rock | Tool::Mine | Tool::Box);
        let fields = matches!(self.tool, Tool::Rock | Tool::Mine);
        if fields {
            let one = if self.brush.single { "one" } else { "a field" };
            if stepper("How", one, y) != 0 {
                self.brush.single = !self.brush.single;
            }
            y += LINE;
        }
        if classed {
            let n = classes.len().max(1);
            let at = self.brush.class % n;
            let value = classes.get(at).map_or("none in the pack", String::as_str);
            let step = stepper("Class", value, y);
            self.brush.class = (at as i32 + step).rem_euclid(n as i32) as usize;
            y += LINE;
        }
        if classed && (!fields || self.brush.single) {
            let n = ground.names.factions.len() + 1;
            let at = self.brush.faction % n;
            let value = at.checked_sub(1).map_or("class's own", |i| ground.names.factions[i].as_str());
            let step = stepper("Faction", value, y);
            self.brush.faction = (at as i32 + step).rem_euclid(n as i32) as usize;
            y += LINE;
        }
        let what = match self.tool {
            Tool::Start => "Press where the player begins. Groups placed from the start move with it.",
            Tool::Jump => "Press where ships can come and leave by jumping.",
            Tool::Hole => "Press where it is. A battle has one black hole.",
            _ => "Press in a view. From above it is put at the height of the player's start; from the side, straight ahead or behind.",
        };
        d.paragraph(what, [PANEL[0] - 6.0, y, PANEL[2] + 12.0, 100.0], 12.0);
    }
}
