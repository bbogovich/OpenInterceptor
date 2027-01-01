//! # 3D views on the strategy screens (`kind: model`)
//!
//! A screen can show a turning model in one of its rectangles: the current base with the
//! modules built on it, or whatever the screen's list has selected (a craft, a hull for
//! sale, a research topic). The strategy screen decides *what* to show and *where*; this
//! module turns that into parts (a model, a place, a turn, a tint) and draws them.
//!
//! The view is drawn straight into the window through a **viewport**: OpenGL maps the
//! camera's picture onto a part of the window instead of all of it, so no extra texture is
//! needed. The screens draw their 2D art first, the views next, and prompts last.
//!
//! Everything that decides something (the viewport's pixels, the camera's distance, which
//! module sits where) is a plain function without a window, and is tested here.

use super::strategy::Overlay;
use super::viewer::{near_plane, Orbit};
use crate::campaign::ModuleInst;
use crate::content::looks::ModelSetId;
use crate::content::rules::{ModuleSlot, Ruleset, ShipClass, ShipClassId};
use crate::content::strategy::{BaseType, ModuleDef};
use crate::content::Content;
use crate::render::camera::SpaceCamera;
use crate::render::gpu::GpuModel;
use crate::render::Renderer;
use crate::sim::collision::segment_triangle;
use glam::{Quat, Vec3};
use macroquad::camera::Camera;
use macroquad::prelude::{
    clear_background, draw_affine_parallelepiped, draw_circle_lines, draw_line_3d, gl_use_default_material,
    render_target_ex, set_camera, set_default_camera, Color, RenderTarget, RenderTargetParams, Texture2D,
};
use macroquad::texture::{FilterMode, RenderPass};

/// The views' vertical field of view, radians: narrow, so models look like models on a
/// stand rather than objects passing close by.
const FOV: f32 = 0.6;

/// The colours of the boxes on a base.
const RED: [f32; 3] = [1.0, 0.1, 0.05];
const YELLOW: [f32; 3] = [1.0, 0.9, 0.1];

/// Half the side of such a box, as a share of the hub's radius. (The original's are smaller,
/// 1/80, and easily missed.)
const BOX: f32 = 0.022;

/// What a view shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Subject {
    /// One ship or object class.
    Class(ShipClassId),
    /// A model set that no class uses: a gun, a rocket, a station module (`shows:`).
    Model(ModelSetId),
    /// A base: its hub, and what stands on it.
    /// `spots`: the attachment points to look for, each with the light it is marked in
    /// (`None`: found, so that it can be clicked, but not marked).
    /// `done`: the share of the hub that is built (1: all of it); `wire`: the colour of the frame
    /// that shows the rest, of the hub and of its modules.
    Base {
        hub: ShipClassId,
        modules: Vec<Mounted>,
        spots: Vec<(usize, String, Option<[f32; 3]>)>,
        done: f32,
        wire: Option<[f32; 3]>,
    },
}

impl Subject {
    /// What `shows:` names: a ship or object class, else a model set.
    pub fn named(rules: &Ruleset, id: &str) -> Option<Subject> {
        // A gate is nothing without the rings in its mouth, so it is shown with its modules.
        let whole = |hub: ShipClassId| {
            let class = rules.ship(hub);
            if class.portal.is_none() {
                return Subject::Class(hub);
            }
            let part = |m: &ModuleSlot| {
                let slot = m.slot.trim_start_matches("slot_").to_string();
                Mounted { slot, class: m.class, tint: [0.0; 3], mark: None, ring: None, done: 1.0 }
            };
            let modules = class.modules.iter().map(part).collect();
            Subject::Base { hub, modules, spots: Vec::new(), done: 1.0, wire: None }
        };
        rules.ship_id(id).map(whole).or_else(|| rules.model_set_id(id).map(Subject::Model))
    }
}

/// A module as a view shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Mounted {
    /// The hub's attachment point it stands on.
    pub slot: String,
    pub class: ShipClassId,
    /// Light added to it: one still being built, or wrecked, is amber.
    pub tint: [f32; 3],
    /// The colour of the box that points it out, if the view does.
    pub mark: Option<[f32; 3]>,
    /// The colour of the ring round the module chosen in a list, if the view rings it.
    pub ring: Option<[f32; 3]>,
    /// The share of it that is built, 0..1.
    pub done: f32,
}

/// The share of something built by hour `now`, when it takes `time` hours and is ready at
/// `ready_at`. Waiting for its turn, it is at nothing.
fn share_built(ready_at: f64, time: f32, now: f64) -> f32 {
    let left = ready_at - now;
    if left <= 0.0 {
        return 1.0;
    }
    (1.0 - left / f64::from(time).max(left.min(1.0))).clamp(0.0, 1.0) as f32
}

/// An attachment point as a view shows it: which (an index into the base type's
/// `view.slots`), and where in the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub slot: usize,
    pub at: [f32; 2],
}

/// The spot nearest to `to`, no further than `reach` pixels from it.
pub fn spot_at(spots: &[Spot], to: [f32; 2], reach: f32) -> Option<usize> {
    let d = |s: &Spot| (s.at[0] - to[0]).hypot(s.at[1] - to[1]);
    spots.iter().filter(|s| d(s) <= reach).min_by(|a, b| d(a).total_cmp(&d(b))).map(|s| s.slot)
}

/// One view to draw this frame.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub subject: Subject,
    /// Window rectangle, logical pixels (x, y, w, h from the top left).
    pub rect: [f32; 4],
    /// Where the camera stands around the subject, radians.
    pub yaw: f32,
    pub pitch: f32,
    /// How much larger than "the whole model always fits" it is drawn (1: just fits).
    pub zoom: f32,
}

/// A window rectangle as an OpenGL viewport: physical pixels, counted from the window's
/// **bottom** left. `dpi` is physical pixels per logical pixel (2 on a Retina display).
pub fn gl_viewport(rect: [f32; 4], window_h: f32, dpi: f32) -> (i32, i32, i32, i32) {
    let px = |v: f32| (v * dpi).round() as i32;
    (px(rect[0]), px(window_h - rect[1] - rect[3]), px(rect[2]).max(1), px(rect[3]).max(1))
}

/// How far the camera must stand for a sphere of `radius` to fit a view of this shape: the
/// sphere touches the narrower of the vertical and horizontal fields of view.
pub fn fit_distance(radius: f32, fov_y: f32, aspect: f32) -> f32 {
    let half = (fov_y * 0.5).tan();
    let narrow = (half * aspect.min(1.0)).atan();
    radius / narrow.sin()
}

/// Where in the window a point in front of the camera is seen: `eye` is the point as the
/// camera has it (looking along -Z), `rect` the view's rectangle. `None`: outside it.
fn project(eye: Vec3, fov_y: f32, rect: [f32; 4]) -> Option<[f32; 2]> {
    let depth = -eye.z;
    if depth <= 0.0 {
        return None;
    }
    // Half the view's height at that depth; the width has the same scale.
    let half = depth * (fov_y * 0.5).tan();
    let to_pixels = rect[3] * 0.5 / half;
    let at = [rect[0] + rect[2] * 0.5 + eye.x * to_pixels, rect[1] + rect[3] * 0.5 - eye.y * to_pixels];
    let inside = (0..2).all(|i| at[i] >= rect[i] && at[i] <= rect[i] + rect[i + 2]);
    inside.then_some(at)
}

/// How far inside the hull an attachment point may lie and still count as on its surface,
/// as a share of the model's radius.
const SUNK: f32 = 0.02;

/// Whether the hull hides `point` from a camera at `eye`: one of its triangles lies between
/// them, more than `sunk` metres before the point.
///
/// The point's own facing cannot tell: it says how a module is turned, and on the original's
/// station some points of the same ring face the hub and others face away from it.
fn hidden(mut hull: impl Iterator<Item = [Vec3; 3]>, eye: Vec3, point: Vec3, sunk: f32) -> bool {
    // Stopping short of the point leaves out the surface it stands on.
    let end = point + (eye - point).normalize_or_zero() * sunk;
    hull.any(|t| segment_triangle(eye, end, &t).is_some())
}

/// The box that points a module out: in the defences view the working defences, each in its
/// group's colour (`defence`; `None`: no defence); in the damage view what is sound in green,
/// what is wrecked in red and what is still being built in yellow.
fn mark_of(overlay: Overlay, m: &ModuleInst, now: f64, defence: Option<[f32; 3]>) -> Option<[f32; 3]> {
    match overlay {
        Overlay::Normal => None,
        Overlay::Defences => defence.filter(|_| m.working(now)),
        Overlay::Damage if m.wrecked => Some(RED),
        Overlay::Damage if m.working(now) => Some([0.1, 0.9, 0.15]),
        Overlay::Damage => Some(YELLOW),
    }
}

/// The base as its view shows it: each module's class on its attachment point
/// ([`crate::content::strategy::BaseView::places`]). While a module is being `placed`, the points free for
/// it are marked in yellow and those in use in red. The module `chosen` in a list is ringed, if
/// the view has a colour for that. The base itself is finished at hour `ready_at`.
/// `None`: the base type has no `view:`.
#[allow(clippy::too_many_arguments)] // Each is one thing the picture depends on.
pub fn base_subject(
    rules: &Ruleset,
    base_type: &BaseType,
    defs: &[ModuleDef],
    modules: &[ModuleInst],
    now: f64,
    overlay: Overlay,
    placed: Option<&ModuleDef>,
    chosen: Option<usize>,
    ready_at: f64,
) -> Option<Subject> {
    let view = base_type.view.as_ref()?;
    let hub = rules.ship_id(&view.class)?;
    let places = view.places(defs, modules);
    let hub_done = share_built(ready_at, base_type.build_time, now);
    let shown = modules.iter().zip(&places).enumerate().filter_map(|(k, (m, place))| {
        let def = &defs[m.module];
        let class = rules.ship_id(view.class_of(def)?)?;
        let defence = view.defence_mark(&def.group).map(|c| c.unwrap_or(RED));
        Some(Mounted {
            slot: view.slots.get((*place)?)?.clone(),
            class,
            // (A frame says by itself that it is not finished.)
            tint: match m.working(now) || (view.wire.is_some() && !m.wrecked) {
                true => [0.0; 3],
                false => [0.35, 0.18, 0.0],
            },
            mark: mark_of(overlay, m, now, defence),
            ring: view.chosen.filter(|_| chosen == Some(k)),
            // What comes with a new base is built together with it.
            done: if m.ready_at <= ready_at { hub_done } else { share_built(m.ready_at, def.build_time, now) },
        })
    });
    // What is part of the hub is there whatever has been built.
    let fixed = view.fixed.iter().filter_map(|(slot, class)| {
        let class = rules.ship_id(class)?;
        Some(Mounted { slot: slot.clone(), class, tint: [0.0; 3], mark: None, ring: None, done: hub_done })
    });
    let modules = shown.chain(fixed).collect();
    let spots = view.slots.iter().enumerate().filter_map(|(i, name)| {
        let used = places.contains(&Some(i));
        let mark = match placed {
            Some(_) if used => Some(RED),
            Some(m) if view.takes(i, m) => Some(YELLOW),
            _ if used => None,
            _ => return None,
        };
        Some((i, name.clone(), mark))
    });
    Some(Subject::Base { hub, modules, spots: spots.collect(), done: hub_done, wire: view.wire })
}

/// A turning picture of one class in a texture of its own, for the cockpit's target
/// screen. The render target (colour and depth) is made once and drawn into again every
/// frame, so no GPU object is created while flying.
pub struct Portrait {
    target: RenderTarget,
}

/// The portrait's size in texels: twice as wide as high.
const PORTRAIT: (u32, u32) = (512, 256);

/// A [`SpaceCamera`] that draws into a render target instead of the window.
struct Offscreen {
    camera: SpaceCamera,
    pass: RenderPass,
}

impl Camera for Offscreen {
    fn matrix(&self) -> glam::Mat4 {
        self.camera.view_projection()
    }
    fn depth_enabled(&self) -> bool {
        true
    }
    fn render_pass(&self) -> Option<RenderPass> {
        Some(self.pass.clone())
    }
    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        Some((0, 0, PORTRAIT.0 as i32, PORTRAIT.1 as i32))
    }
}

impl Portrait {
    /// Makes the render target.
    pub fn create() -> Portrait {
        let params = RenderTargetParams { sample_count: 1, depth: true };
        let target = render_target_ex(PORTRAIT.0, PORTRAIT.1, params);
        target.texture.set_filter(FilterMode::Linear);
        Portrait { target }
    }

    /// Draws `class` seen from `yaw` radians round it, on a transparent background, and
    /// returns the picture (upside down, as render targets are). Leaves the 2D camera active.
    ///
    /// The class is given itself, not as an id: a battle's rules may hold classes the
    /// content's do not (made for one mission), so an id is only good in its own ruleset.
    pub fn draw(&self, renderer: &mut Renderer, content: &Content, class: &ShipClass, yaw: f32) -> Option<&Texture2D> {
        let model = renderer.models.get(content, &class.model, class.model_pack, class.model_scale)?;
        let aspect = PORTRAIT.0 as f32 / PORTRAIT.1 as f32;
        // A little closer than "the whole sphere fits": most craft are long and flat.
        let distance = fit_distance(model.radius, FOV, aspect) * 0.65;
        let (pos, rot) = Orbit { yaw, pitch: 0.35, distance }.pose();
        let camera = SpaceCamera::new(pos, rot, FOV, aspect).with_near(near_plane(distance, model.radius));
        renderer.begin_solid(&camera, rot * Vec3::new(-0.5, 0.6, 0.8));
        set_camera(&Offscreen { camera, pass: self.target.render_pass.clone() });
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        renderer.draw_model_lod(&camera, &model, Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, Some(0));
        gl_use_default_material();
        set_default_camera();
        Some(&self.target.texture)
    }
}

/// Draws the views, and returns where the base's attachment points are seen (those the hub
/// does not hide). Leaves macroquad's own camera and material set.
pub fn draw(renderer: &mut Renderer, content: &Content, views: &[View], window_h: f32, dpi: f32) -> Vec<Spot> {
    let mut seen = Vec::new();
    // Rings round the places of modules pointed out behind the hub, drawn on top of the view.
    let mut rings: Vec<([f32; 2], [f32; 3])> = Vec::new();
    // The ring round the module chosen in the list, and whether the hub hides that module.
    let mut chosen: Vec<([f32; 2], [f32; 3], bool)> = Vec::new();
    for v in views {
        let model = match &v.subject {
            Subject::Class(c) | Subject::Base { hub: c, .. } => class_model(renderer, content, *c),
            Subject::Model(id) => {
                let set = content.rules.model_set(*id);
                renderer.models.get(content, &set.intact, set.pack, set.scale)
            }
        };
        let Some(model) = model else { continue };
        let aspect = v.rect[2] / v.rect[3].max(1.0);
        // Something large may hang far out from its hub: then stand back until it is in the picture.
        let mut reach = model.radius;
        if let Subject::Base { modules, .. } = &v.subject {
            for m in modules {
                let points = &model.model.attachments;
                let Some(at) = points.iter().find(|a| a.name.as_deref() == Some(&m.slot)) else { continue };
                let Some(part) = class_model(renderer, content, m.class) else { continue };
                let out = at.position.length() + part.radius * 0.8;
                reach = if out > model.radius * 1.5 { reach.max(out) } else { reach };
            }
        }
        let distance = fit_distance(reach, FOV, aspect) / v.zoom.max(0.1);
        let (pos, rot) = Orbit { yaw: v.yaw, pitch: v.pitch, distance }.pose();
        let cam = SpaceCamera::new(pos, rot, FOV, aspect)
            .with_near(near_plane(distance, model.radius))
            .with_viewport(gl_viewport(v.rect, window_h, dpi));
        // The light comes from over the viewer's left shoulder and turns with the camera,
        // so the side being looked at is never dark.
        renderer.begin_solid(&cam, rot * Vec3::new(-0.5, 0.6, 0.8));
        // What is only partly built, drawn as wire once everything solid stands.
        let mut frames: Vec<(std::rc::Rc<GpuModel>, Vec3, Quat)> = Vec::new();
        let (hub_done, wire) = match &v.subject {
            Subject::Base { done, wire, .. } => (*done, *wire),
            _ => (1.0, None),
        };
        if wire.is_some() && hub_done < 1.0 {
            renderer.draw_model_built(&cam, &model, Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, hub_done);
            frames.push((model.clone(), Vec3::ZERO, Quat::IDENTITY));
        } else {
            renderer.draw_model_lod(&cam, &model, Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, Some(0));
        }
        // A module is a speck on a big station, or half sunk into it: a box points it out.
        let mut boxes: Vec<(Vec3, Quat, [f32; 3])> = Vec::new();
        if let Subject::Base { modules, spots, .. } = &v.subject {
            let points = &model.model.attachments;
            let find = |slot: &str| match slot.parse::<usize>() {
                Ok(i) => points.get(i),
                Err(_) => points.iter().find(|a| a.name.as_deref() == Some(slot)),
            };
            let behind = |p: Vec3| hidden(model.model.lods[0].triangles(), pos, p, model.radius * SUNK);
            for (slot, name, mark) in spots {
                let Some(p) = find(name) else { continue };
                let Some(at) = project(rot.inverse() * (p.position - pos), FOV, v.rect) else { continue };
                // One behind the hub cannot be reached: the player turns the base to it.
                if behind(p.position) {
                    continue;
                }
                seen.push(Spot { slot: *slot, at });
                boxes.extend(mark.map(|c| (p.position, p.turn(), c)));
            }
            for module in modules {
                let Some(point) = find(&module.slot) else { continue };
                let turn = point.turn();
                if let Some(c) = module.ring {
                    let at = project(rot.inverse() * (point.position - pos), FOV, v.rect);
                    chosen.extend(at.map(|at| (at, c, behind(point.position))));
                }
                match module.mark {
                    Some(c) if behind(point.position) => {
                        let at = project(rot.inverse() * (point.position - pos), FOV, v.rect);
                        rings.extend(at.map(|at| (at, c)));
                    }
                    Some(c) => boxes.push((point.position, turn, c)),
                    None => {}
                }
                let Some(m) = class_model(renderer, content, module.class) else { continue };
                if wire.is_some() && module.done < 1.0 {
                    renderer.draw_model_built(&cam, &m, point.position, turn, module.tint.into(), module.done);
                    frames.push((m, point.position, turn));
                } else {
                    renderer.draw_model_lod(&cam, &m, point.position, turn, module.tint.into(), Some(0));
                }
            }
        }
        gl_use_default_material();
        if !boxes.is_empty() || !frames.is_empty() {
            set_camera(&cam);
            for (m, at, turn) in &frames {
                draw_wire(m, *at - pos, *turn, wire.unwrap_or_default());
            }
            boxes.iter().for_each(|(at, turn, c)| draw_box(*at - pos, *turn, model.radius * BOX, *c));
        }
    }
    if !views.is_empty() {
        set_default_camera();
    }
    for ([x, y], [r, g, b]) in rings {
        let size = window_h / 110.0;
        draw_circle_lines(x, y, size, size * 0.4, Color::new(r, g, b, 0.75));
    }
    for ([x, y], [r, g, b], behind) in chosen {
        // Bold where the module is seen; thin and faint where it is on the far side, so that
        // the two are told apart while the base turns.
        let (thick, alpha) = if behind { (0.16, 0.8) } else { (0.3, 1.0) };
        let size = window_h / 45.0;
        // A dark line outside keeps the ring readable on a pale hull.
        draw_circle_lines(x, y, size * 1.12, size * thick * 0.6, Color::new(0.0, 0.0, 0.0, alpha * 0.7));
        draw_circle_lines(x, y, size, size * thick, Color::new(r, g, b, alpha));
    }
    seen
}

/// How large the wire frame is beside the thing itself: a little smaller, so that the part that
/// stands covers it.
const WIRE_SIZE: f32 = 0.985;

/// The wire frame of a model, `at` counted from the camera as in [`draw_box`].
fn draw_wire(model: &GpuModel, at: Vec3, turn: Quat, [r, g, b]: [f32; 3]) {
    // It shrinks towards its own middle, not towards the point it stands on.
    let middle = (model.model.bounds_min + model.model.bounds_max) * 0.5;
    let place = |p: Vec3| at + turn * (middle + (p - middle) * WIRE_SIZE);
    let colour = Color::new(r, g, b, 0.8);
    for [a, b] in model.edges() {
        draw_line_3d(place(*a), place(*b), colour);
    }
}

/// A solid box of one colour with light edges, `half` a side from its middle to a face. `at` is
/// counted from the camera, as the renderer's matrices want it.
fn draw_box(at: Vec3, turn: Quat, half: f32, [r, g, b]: [f32; 3]) {
    let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|a| turn * a * half);
    let corner = |k: usize| (0..3).fold(at, |p, i| if k >> i & 1 == 1 { p + axes[i] } else { p - axes[i] });
    let [x, y, z] = axes.map(|a| a * 2.0);
    draw_affine_parallelepiped(corner(0), x, y, z, None, Color::new(r, g, b, 1.0));
    let edge = Color::new(0.5 + r * 0.5, 0.5 + g * 0.5, 0.5 + b * 0.5, 1.0);
    // Two corners share an edge when their numbers differ in one bit.
    for k in 0..8 {
        for bit in (0..3).map(|i| 1 << i).filter(|b| k & b == 0) {
            draw_line_3d(corner(k), corner(k | bit), edge);
        }
    }
}

/// The undamaged model of a class.
fn class_model(renderer: &mut Renderer, content: &Content, class: ShipClassId) -> Option<std::rc::Rc<GpuModel>> {
    let c = content.rules.ship(class);
    renderer.models.get(content, &c.model, c.model_pack, c.model_scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_viewport_counts_physical_pixels_from_the_bottom() {
        // 100 x 50 at (10, 20) in a 400 px high window: its bottom edge is 330 px up.
        assert_eq!(gl_viewport([10.0, 20.0, 100.0, 50.0], 400.0, 1.0), (10, 330, 100, 50));
        assert_eq!(gl_viewport([10.0, 20.0, 100.0, 50.0], 400.0, 2.0), (20, 660, 200, 100));
        // Never empty: OpenGL refuses a viewport without pixels.
        assert_eq!(gl_viewport([0.0, 0.0, 0.0, 0.0], 10.0, 1.0), (0, 10, 1, 1));
    }

    #[test]
    fn an_overlay_marks_what_it_points_out() {
        let m = |ready_at: f64, wrecked: bool| ModuleInst { module: 0, ready_at, wrecked, slot: None, upgrade: None };
        let (done, building, wreck) = (m(0.0, false), m(20.0, false), m(0.0, true));
        let blue = Some([0.0, 0.0, 1.0]);
        let mark = |o, m: &ModuleInst| mark_of(o, m, 10.0, blue);
        assert_eq!(mark(Overlay::Normal, &done), None);
        assert_eq!(mark(Overlay::Defences, &done), blue, "in the colour of its group");
        assert_eq!(mark_of(Overlay::Defences, &done, 10.0, None), None, "no defence");
        assert_eq!(mark(Overlay::Defences, &wreck), None, "a wreck defends nothing");
        assert_eq!(mark(Overlay::Defences, &building), None);
        let damage = [&done, &building, &wreck].map(|m| mark(Overlay::Damage, m).unwrap());
        assert!(damage[0] != damage[1] && damage[1] != damage[2] && damage[0] != damage[2]);
    }

    /// The default campaign's content and strategy rules.
    fn default_campaign() -> crate::content::Content {
        crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        })
        .unwrap()
    }

    #[test]
    fn the_default_archive_has_a_picture_for_every_entry() {
        let content = default_campaign();
        let def = content.rules.strategy.as_ref().unwrap();
        for e in &def.story.encyclopaedia {
            let shown = e.shows.as_ref().and_then(|c| Subject::named(&content.rules, c));
            assert!(shown.is_some() || e.picture.is_some(), "{} has neither a model nor a picture", e.id);
        }
        // A topic without an entry has a page of its own once it is known.
        for t in &def.research {
            let hull = t.unlocks.iter().find_map(|u| u.strip_prefix("hulls."));
            let shown = t.shows.as_deref().or(hull).and_then(|c| Subject::named(&content.rules, c));
            assert!(shown.is_some() && !t.description.is_empty(), "topic {} has no model or no text", t.id);
        }
        // A class goes before a model set of the same name.
        assert!(matches!(Subject::named(&content.rules, "comet"), Some(Subject::Class(_))));
        let gate = Subject::named(&content.rules, "gateway_station");
        assert!(matches!(gate, Some(Subject::Base { modules, .. }) if modules.len() == 10), "with its rings");
        assert!(matches!(Subject::named(&content.rules, "item_blaster"), Some(Subject::Model(_))));
        assert_eq!(Subject::named(&content.rules, "nothing"), None);
    }

    #[test]
    fn the_chosen_module_is_ringed_and_a_full_base_has_a_place_for_each() {
        let content = default_campaign();
        let def = content.rules.strategy.as_ref().unwrap();
        let base = def.base_types.iter().find(|b| b.id == "guard_base").unwrap();
        // As many modules as the base type's limits allow.
        let full: Vec<ModuleInst> = (base.limits.iter())
            .flat_map(|(group, n)| {
                let module = def.modules.iter().position(|m| m.group == *group || m.id == *group).unwrap();
                vec![ModuleInst { module, ready_at: 0.0, wrecked: false, slot: None, upgrade: None }; *n as usize]
            })
            .collect();
        let subject = |chosen| {
            base_subject(&content.rules, base, &def.modules, &full, 1.0, Overlay::Normal, None, chosen, 0.0).unwrap()
        };
        let Subject::Base { modules, .. } = subject(None) else { panic!("a base") };
        let fixed = base.view.as_ref().unwrap().fixed.len();
        assert_eq!(modules.len(), full.len() + fixed, "none is left without a place");
        assert!(modules.iter().all(|m| m.ring.is_none()));
        for (k, m) in full.iter().enumerate() {
            let Subject::Base { modules, .. } = subject(Some(k)) else { panic!("a base") };
            let ringed: Vec<usize> = (0..modules.len()).filter(|&i| modules[i].ring.is_some()).collect();
            assert_eq!(ringed, [k]);
            let gun = def.modules[m.module].group == "defence";
            assert_eq!(modules[k].slot.starts_with("turret"), gun, "the turrets' points are for guns alone");
            let hangar = def.modules[m.module].group == "hangar";
            assert_eq!(modules[k].slot.starts_with("bay"), hangar, "and the pods are for hangars");
        }
        // Every point named exists on the model.
        let view = base.view.as_ref().unwrap();
        let hub = content.rules.ship(content.rules.ship_id(&view.class).unwrap());
        let model = content.load_model(&hub.model, hub.model_pack, hub.model_scale).unwrap();
        for slot in &view.slots {
            assert!(model.attachments.iter().any(|a| a.name.as_deref() == Some(slot)), "no point {slot}");
        }
    }

    #[test]
    fn what_is_being_built_stands_in_part() {
        assert_eq!(share_built(10.0, 40.0, 12.0), 1.0);
        assert_eq!(share_built(30.0, 40.0, 0.0), 0.25);
        assert_eq!(share_built(90.0, 40.0, 0.0), 0.0, "waiting for the base itself");
        assert_eq!(share_built(5.0, 0.0, 0.0), 0.0, "no time given");
        let content = default_campaign();
        let def = content.rules.strategy.as_ref().unwrap();
        let base = def.base_types.iter().find(|b| b.id == "guard_base").unwrap();
        let radar = def.modules.iter().position(|m| m.id == "radar").unwrap();
        let m = |ready_at| ModuleInst { module: radar, ready_at, wrecked: false, slot: None, upgrade: None };
        let time = def.modules[radar].build_time as f64;
        let ready = base.build_time as f64;
        let at = |modules: &[ModuleInst], now, ready_at| {
            let s =
                base_subject(&content.rules, base, &def.modules, modules, now, Overlay::Normal, None, None, ready_at);
            let Some(Subject::Base { modules, done, wire, .. }) = s else { panic!("a base") };
            assert!(wire.is_some() && modules.iter().all(|m| m.tint == [0.0; 3]), "a frame, not amber");
            (done, modules)
        };
        // A new base: the hub, what comes with it and its fixed parts grow together.
        let (done, parts) = at(&[m(ready)], ready * 0.5, ready);
        assert!((done - 0.5).abs() < 1e-4 && parts.iter().all(|p| p.done == done));
        // One ordered later, on a base that stands.
        let (done, parts) = at(&[m(ready), m(ready + time)], ready + time * 0.75, ready);
        assert!(done == 1.0 && parts[0].done == 1.0 && (parts[1].done - 0.75).abs() < 1e-3);
    }

    #[test]
    fn a_click_finds_the_nearest_spot_in_reach() {
        let spots = [Spot { slot: 4, at: [10.0, 10.0] }, Spot { slot: 7, at: [20.0, 10.0] }];
        assert_eq!(spot_at(&spots, [16.0, 10.0], 8.0), Some(7));
        assert_eq!(spot_at(&spots, [11.0, 12.0], 8.0), Some(4));
        assert_eq!(spot_at(&spots, [60.0, 10.0], 8.0), None);
    }

    #[test]
    fn the_hull_hides_the_points_behind_it() {
        // A wall across the Z axis, one metre in front of the origin.
        let wall = [[Vec3::new(-9.0, -9.0, 1.0), Vec3::new(9.0, -9.0, 1.0), Vec3::new(0.0, 9.0, 1.0)]];
        let seen = |eye: Vec3, point: Vec3, sunk| !hidden(wall.iter().copied(), eye, point, sunk);
        assert!(!seen(Vec3::Z * 50.0, Vec3::ZERO, 0.1), "behind the wall");
        assert!(seen(Vec3::Z * -50.0, Vec3::ZERO, 0.1), "from the other side nothing is between");
        assert!(seen(Vec3::Z * 50.0, Vec3::Z, 0.1), "a point on the wall is not hidden by it");
        assert!(seen(Vec3::Z * 50.0, Vec3::ZERO, 2.0), "nor is one sunk a little into it");
        assert!(seen(Vec3::Z * 50.0, Vec3::new(30.0, 0.0, 0.0), 0.1), "beside the wall");
    }

    #[test]
    fn a_point_is_seen_where_the_camera_has_it() {
        let rect = [100.0, 50.0, 200.0, 100.0];
        assert_eq!(project(Vec3::new(0.0, 0.0, -10.0), 1.0, rect), Some([200.0, 100.0]), "ahead: the middle");
        let top = 10.0 * 0.5_f32.tan();
        let [x, y] = project(Vec3::new(top, top * 0.999, -10.0), 1.0, rect).unwrap();
        assert!((x - 250.0).abs() < 0.1 && (y - 50.0).abs() < 0.1, "the upper edge: {x} {y}");
        assert_eq!(project(Vec3::new(0.0, top * 1.1, -10.0), 1.0, rect), None);
        assert_eq!(project(Vec3::Z, 1.0, rect), None, "behind");
    }

    #[test]
    fn the_whole_sphere_fits_the_narrower_side() {
        let square = fit_distance(10.0, FOV, 1.0);
        // At that distance the sphere's edge is seen at exactly half the field of view.
        assert!(((10.0 / square).asin() - FOV * 0.5).abs() < 1e-5);
        assert_eq!(fit_distance(10.0, FOV, 2.0), square, "a wide view is limited by its height");
        assert!(fit_distance(10.0, FOV, 0.5) > square, "a tall view by its width");
    }
}
