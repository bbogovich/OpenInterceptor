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
use crate::content::rules::{Ruleset, ShipClass, ShipClassId};
use crate::content::strategy::{BaseType, ModuleDef};
use crate::content::Content;
use crate::render::camera::SpaceCamera;
use crate::render::gpu::GpuModel;
use crate::render::Renderer;
use crate::sim::collision::segment_triangle;
use glam::{Quat, Vec3};
use macroquad::camera::Camera;
use macroquad::prelude::{
    clear_background, draw_circle, draw_circle_lines, gl_use_default_material, render_target_ex, set_camera,
    set_default_camera, Color, RenderTarget, RenderTargetParams, Texture2D,
};
use macroquad::texture::{FilterMode, RenderPass};

/// The views' vertical field of view, radians: narrow, so models look like models on a
/// stand rather than objects passing close by.
const FOV: f32 = 0.6;

/// What a view shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Subject {
    /// One ship or object class.
    Class(ShipClassId),
    /// A base: its hub, and modules as `(attachment point, class, tint)`.
    /// `dim`: the hub is darkened, so that the tinted modules stand out.
    /// `spots`: the attachment points to look for, each with the light it is marked in
    /// (`None`: found, so that it can be clicked, but not marked).
    Base {
        hub: ShipClassId,
        modules: Vec<(String, ShipClassId, [f32; 3])>,
        dim: bool,
        spots: Vec<(usize, String, Option<[f32; 3]>)>,
    },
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

/// The light added to a module, by what the view points out: normally only one still being
/// built (or wrecked) is amber; the defences in red; with the damage, what is sound in green and
/// what is wrecked in red (as the original's manual has it).
fn tint_of(overlay: Overlay, m: &ModuleInst, now: f64, defends: bool) -> [f32; 3] {
    const AMBER: [f32; 3] = [0.35, 0.18, 0.0];
    match overlay {
        Overlay::Defences if defends && m.working(now) => [0.55, 0.0, 0.0],
        Overlay::Defences => [0.0; 3],
        Overlay::Damage if m.wrecked => [0.55, 0.0, 0.0],
        Overlay::Damage if m.working(now) => [0.0, 0.4, 0.05],
        _ if m.working(now) => [0.0; 3],
        _ => AMBER,
    }
}

/// The base as its view shows it: each module's class on its attachment point
/// ([`crate::content::strategy::BaseView::places`]). While a module is being `placed`, the points free for
/// it are marked in yellow and those in use in red. `None`: the base type has no `view:`.
pub fn base_subject(
    rules: &Ruleset,
    base_type: &BaseType,
    defs: &[ModuleDef],
    modules: &[ModuleInst],
    now: f64,
    overlay: Overlay,
    placed: Option<&ModuleDef>,
) -> Option<Subject> {
    let view = base_type.view.as_ref()?;
    let hub = rules.ship_id(&view.class)?;
    let places = view.places(defs, modules);
    let shown = modules.iter().zip(&places).filter_map(|(m, place)| {
        let def = &defs[m.module];
        let class = rules.ship_id(view.class_of(def)?)?;
        let tint = tint_of(overlay, m, now, view.defences.contains(&def.group));
        Some((view.slots.get((*place)?)?.clone(), class, tint))
    });
    let modules = shown.collect();
    let spots = view.slots.iter().enumerate().filter_map(|(i, name)| {
        let used = places.contains(&Some(i));
        let mark = match placed {
            Some(_) if used => Some([1.0, 0.1, 0.05]),
            Some(m) if view.takes(i, m) => Some([1.0, 0.9, 0.1]),
            _ if used => None,
            _ => return None,
        };
        Some((i, name.clone(), mark))
    });
    Some(Subject::Base { hub, modules, dim: overlay != Overlay::Normal, spots: spots.collect() })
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
    // A module is a speck on a big station, or half sunk into it: what a mode points out also
    // gets a dot on top of the view.
    let mut marks: Vec<([f32; 2], Vec3)> = Vec::new();
    for v in views {
        let hub = match &v.subject {
            Subject::Class(c) | Subject::Base { hub: c, .. } => *c,
        };
        let Some(model) = class_model(renderer, content, hub) else { continue };
        let aspect = v.rect[2] / v.rect[3].max(1.0);
        let distance = fit_distance(model.radius, FOV, aspect) / v.zoom.max(0.1);
        let (pos, rot) = Orbit { yaw: v.yaw, pitch: v.pitch, distance }.pose();
        let cam = SpaceCamera::new(pos, rot, FOV, aspect)
            .with_near(near_plane(distance, model.radius))
            .with_viewport(gl_viewport(v.rect, window_h, dpi));
        // The light comes from over the viewer's left shoulder and turns with the camera,
        // so the side being looked at is never dark.
        renderer.begin_solid(&cam, rot * Vec3::new(-0.5, 0.6, 0.8));
        let dim = matches!(v.subject, Subject::Base { dim: true, .. });
        let shade = if dim { Vec3::splat(-0.3) } else { Vec3::ZERO };
        renderer.draw_model_lod(&cam, &model, Vec3::ZERO, Quat::IDENTITY, shade, Some(0));
        if let Subject::Base { modules, spots, .. } = &v.subject {
            let points = &model.model.attachments;
            let find = |slot: &str| match slot.parse::<usize>() {
                Ok(i) => points.get(i),
                Err(_) => points.iter().find(|a| a.name.as_deref() == Some(slot)),
            };
            for (slot, name, mark) in spots {
                let Some(p) = find(name) else { continue };
                let Some(at) = project(rot.inverse() * (p.position - pos), FOV, v.rect) else { continue };
                // One behind the hub cannot be reached: the player turns the base to it.
                if hidden(model.model.lods[0].triangles(), pos, p.position, model.radius * SUNK) {
                    continue;
                }
                seen.push(Spot { slot: *slot, at });
                marks.extend(mark.map(|c| (at, Vec3::from(c))));
            }
            for (slot, class, tint) in modules {
                let Some(point) = find(slot) else { continue };
                let Some(m) = class_model(renderer, content, *class) else { continue };
                let turn = point.turn();
                let tint = Vec3::from(*tint);
                if dim && tint != Vec3::ZERO {
                    let eye = rot.inverse() * (point.position - pos);
                    marks.extend(project(eye, FOV, v.rect).map(|at| (at, tint)));
                }
                let tint = if tint == Vec3::ZERO { shade } else { tint };
                renderer.draw_model_lod(&cam, &m, point.position, turn, tint, Some(0));
            }
        }
        gl_use_default_material();
    }
    if !views.is_empty() {
        set_default_camera();
    }
    for ([x, y], tint) in marks {
        let c = tint / tint.max_element().max(0.01);
        let r = window_h / 160.0;
        draw_circle(x, y, r, Color::new(c.x, c.y, c.z, 0.9));
        draw_circle_lines(x, y, r + 1.0, 1.5, Color::new(0.0, 0.0, 0.0, 0.8));
    }
    seen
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
    fn an_overlay_tints_what_it_points_out() {
        let m = |ready_at: f64, wrecked: bool| ModuleInst { module: 0, ready_at, wrecked, slot: None };
        let lit = |o, m: &ModuleInst, d| tint_of(o, m, 10.0, d) != [0.0; 3];
        let (done, building, wreck) = (m(0.0, false), m(20.0, false), m(0.0, true));
        assert!(!lit(Overlay::Normal, &done, true) && lit(Overlay::Normal, &building, false));
        assert!(lit(Overlay::Defences, &done, true) && !lit(Overlay::Defences, &done, false));
        assert!(!lit(Overlay::Defences, &wreck, true), "a wreck defends nothing");
        assert!(lit(Overlay::Damage, &wreck, false) && lit(Overlay::Damage, &done, false));
        assert_ne!(tint_of(Overlay::Damage, &wreck, 10.0, false), tint_of(Overlay::Damage, &done, 10.0, false));
        assert_ne!(tint_of(Overlay::Damage, &wreck, 10.0, false), tint_of(Overlay::Damage, &building, 10.0, false));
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
