//! # Drawing the map's views
//!
//! The flat views are lines and small symbols. The view in depth draws the game's own models
//! with the battle's renderer, then the same symbols and labels over them, so that something
//! too far off to be seen as a model is still there. All places come from the battlefield's
//! [`Plan`]; all arithmetic from [`super::view`].

use super::view::{self, Flat, Orbit, View};
use crate::app::widgets::Rect4;
use crate::app::workshop::Drawer;
use crate::app::AppContext;
use crate::content::mission_edit::map::Target;
use crate::content::rules::{FactionId, Ruleset};
use crate::content::Content;
use crate::mission::plan::{By, Plan, Stand};
use crate::render::gpu::ModelCache;
use glam::{vec2, Vec2, Vec3};
use macroquad::prelude::*;

/// The size of labels, in design units.
const LABEL: f32 = 12.0;

/// What a thing is drawn with.
pub(super) struct Look<'a> {
    pub ctx: &'a AppContext,
    pub rules: &'a Ruleset,
    pub plan: &'a Plan,
    pub selected: &'a Target,
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

fn faded(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

const PICKED: Color = Color::new(0.92, 0.75, 0.32, 1.0);

impl Look<'_> {
    /// Whether this is the chosen one. The way in and out belong to "Surroundings" in the
    /// list but are not marked with it.
    fn picked(&self, s: &Stand) -> bool {
        s.target == *self.selected && s.target != Target::Surroundings
    }

    fn player(&self) -> Option<FactionId> {
        self.plan.find(&Target::Start)?.faction
    }

    /// Own side green, enemies red, others blue; things by their kind.
    fn colour(&self, s: &Stand) -> Color {
        match &s.target {
            Target::Jump(_) | Target::Surroundings => rgb(176, 128, 240),
            Target::Field { mines: false, .. } => rgb(170, 155, 125),
            Target::Field { .. } => rgb(226, 100, 80),
            Target::Hole => rgb(200, 120, 220),
            _ => match (s.faction, self.player()) {
                (Some(f), Some(me)) if f == me => rgb(110, 210, 140),
                (Some(f), Some(me)) if self.rules.hostile(f, me) => rgb(230, 92, 70),
                (Some(_), _) => rgb(110, 178, 255),
                (None, _) => rgb(170, 155, 125),
            },
        }
    }

    /// Whether it is a station or another thing that does not fly.
    fn still(&self, s: &Stand) -> bool {
        s.craft.first().is_some_and(|c| self.rules.ship(c.class).max_speed <= 0.0)
    }
}

/// A dashed line between two points of the screen.
fn dashed(a: Vec2, b: Vec2, c: Color) {
    let length = a.distance(b);
    let way = (b - a) / length.max(1e-3);
    // (A line from far outside the picture would be thousands of dashes.)
    let (dash, gap) = if length > 3000.0 { (length, 0.0) } else { (5.0, 4.0) };
    let mut at = 0.0;
    while at < length {
        let (p, q) = (a + way * at, a + way * (at + dash).min(length));
        draw_line(p.x, p.y, q.x, q.y, 1.0, c);
        at += dash + gap;
    }
}

fn circle(at: Vec2, radius: f32, c: Color, broken: bool) {
    // As many pieces as keep it round at its size.
    let n = (radius * 0.6).clamp(24.0, 180.0) as usize;
    let point = |k: usize| at + Vec2::from_angle(k as f32 / n as f32 * std::f32::consts::TAU) * radius;
    for k in 0..n {
        if !broken || k % 2 == 0 {
            let (p, q) = (point(k), point(k + 1));
            draw_line(p.x, p.y, q.x, q.y, 1.0, c);
        }
    }
}

/// The symbol of a thing at `at` (screen pixels); `ahead` is the way a craft faces on the
/// screen, `k` the screen pixels of a design unit.
fn symbol(look: &Look, s: &Stand, at: Vec2, ahead: Vec2, k: f32) {
    let c = look.colour(s);
    // Hollow: it is not there at the start.
    let shape = |points: [Vec2; 3]| {
        if s.later {
            draw_triangle_lines(points[0], points[1], points[2], 1.5 * k, c);
        } else {
            draw_triangle(points[0], points[1], points[2], c);
        }
    };
    match &s.target {
        Target::Jump(_) | Target::Surroundings => {
            circle(at, 6.0 * k, c, false);
            circle(at, 2.5 * k, c, false);
        }
        Target::Hole => {
            draw_circle(at.x, at.y, 5.0 * k, BLACK);
            circle(at, 6.0 * k, c, false);
        }
        Target::Field { .. } => {
            draw_poly_lines(at.x, at.y, 5, 4.0 * k, 0.0, 1.2 * k, c);
        }
        Target::Object(_) => draw_rectangle_lines(at.x - 3.5 * k, at.y - 3.5 * k, 7.0 * k, 7.0 * k, 2.0 * k, c),
        _ if look.still(s) => {
            draw_rectangle_lines(at.x - 6.0 * k, at.y - 6.0 * k, 12.0 * k, 12.0 * k, 2.0 * k, c);
            if !s.later {
                draw_circle(at.x, at.y, 2.5 * k, c);
            }
        }
        _ => {
            let f = ahead.normalize_or(vec2(0.0, -1.0)) * k;
            let side = vec2(-f.y, f.x);
            shape([at + f * 7.0, at - f * 5.0 + side * 4.5, at - f * 5.0 - side * 4.5]);
        }
    }
}

/// Labels for the things at these screen places, none over another; the picked one first.
fn labels(look: &Look, d: &Drawer, r: Rect4, places: &[(usize, Vec2)]) {
    let screen = d.rect(r);
    let k = screen[2] / r[2];
    let area = [screen[0] + 2.0, screen[1] + 20.0 * k, screen[2] - 4.0, screen[3] - 22.0 * k];
    // The symbols themselves are not to be covered.
    let mut taken: Vec<Rect4> =
        places.iter().map(|(_, p)| [p.x - 5.0 * k, p.y - 5.0 * k, 10.0 * k, 10.0 * k]).collect();
    let mut order: Vec<&(usize, Vec2)> = places.iter().collect();
    order.sort_by_key(|(i, _)| !look.picked(&look.plan.things[*i]));
    for (i, p) in order {
        let s = &look.plan.things[*i];
        let size = vec2((d.measure(&s.label, LABEL) + 2.0) * k, LABEL * k);
        if let Some(at) = view::place_label(*p, size, area, &mut taken) {
            let c = if look.picked(s) { PICKED } else { look.colour(s) };
            look.ctx.ui.text_in(&s.label, at.x, at.y + LABEL * k * 0.82, LABEL * k, c);
        }
    }
}

/// The frame of a view, with its name and what its axes are.
fn frame(look: &Look, d: &Drawer, r: Rect4, name: &str, axes: &str, keys: bool) {
    let [x, y, w, h] = d.rect(r);
    let edge = if keys { look.ctx.ui.colour("accent") } else { look.ctx.ui.colour("border") };
    draw_rectangle_lines(x, y, w, h, 1.5, edge);
    d.text(name, r[0] + 8.0, r[1] + 15.0, 13.0, "accent");
    d.text(axes, r[0] + r[2] - d.measure(axes, 11.0) - 8.0, r[1] + 14.0, 11.0, "dim");
}

/// Where the things of the plan are in a flat view, in screen pixels.
fn flat_places(d: &Drawer, plan: &Plan, flat: &Flat, v: View, r: Rect4) -> Vec<(usize, Vec2)> {
    let screen = d.rect(r);
    let place = |p: Vec3| {
        let q = flat.screen_of(v, r, p);
        let [x, y, ..] = d.rect([q.x, q.y, 0.0, 0.0]);
        vec2(x, y)
    };
    plan.things
        .iter()
        .enumerate()
        .map(|(i, s)| (i, place(s.at)))
        .filter(|(_, p)| crate::app::widgets::contains(screen, *p))
        .collect()
}

pub(super) fn flat_view(look: &Look, d: &Drawer, flat: &Flat, v: View, r: Rect4) {
    let screen = d.rect(r);
    let [sx, sy, sw, sh] = screen;
    let k = sw / r[2];
    draw_rectangle(sx, sy, sw, sh, rgb(10, 12, 24));
    let place = |p: Vec3| {
        let q = flat.screen_of(v, r, p);
        let [x, y, ..] = d.rect([q.x, q.y, 0.0, 0.0]);
        vec2(x, y)
    };
    let per_metre = flat.scale * k;
    crate::render::clipped(screen, || {
        // The grid stands on the player's start.
        let step = view::grid_step(flat.scale);
        let origin = place(look.plan.start);
        let spacing = step * per_metre;
        let line = rgb(30, 36, 64);
        let mut x = sx + (origin.x - sx).rem_euclid(spacing);
        while x < sx + sw {
            draw_line(x, sy, x, sy + sh, 1.0, line);
            x += spacing;
        }
        let mut y = sy + (origin.y - sy).rem_euclid(spacing);
        while y < sy + sh {
            draw_line(sx, y, sx + sw, y, 1.0, line);
            y += spacing;
        }
        circle(place(Vec3::ZERO), look.plan.arena * per_metre, rgb(70, 70, 100), true);
        for s in &look.plan.things {
            let (c, picked) = (look.colour(s), look.picked(s));
            let at = place(s.at);
            if s.radius > 0.0 {
                let broken = matches!(s.target, Target::Field { .. });
                circle(at, s.radius * per_metre, faded(c, if picked { 1.0 } else { 0.45 }), broken);
            }
            if let Some((centre, distance)) = s.ring {
                let c = faded(c, if picked { 0.9 } else { 0.3 });
                // From above the whole circle; from the side the band of heights it covers.
                if v == View::Above {
                    circle(place(centre), distance * per_metre, c, true);
                } else {
                    let high = distance * 20f32.to_radians().sin();
                    for y in [high, -high] {
                        let end = |z: f32| place(centre + Vec3::new(0.0, y, z));
                        dashed(end(-distance), end(distance), c);
                    }
                }
            }
            if let Some(from) = s.from {
                dashed(place(from), at, faded(c, if picked { 0.9 } else { 0.35 }));
            }
            match &s.by {
                By::Jump(points) => {
                    for p in points {
                        dashed(place(*p), at, faded(c, if picked { 0.8 } else { 0.25 }));
                    }
                }
                By::Hangar(parent) => {
                    if let Some(p) = look.plan.find(&Target::Role(parent.clone())) {
                        dashed(place(p.at), at, faded(c, 0.6));
                    }
                }
                By::Place => {}
            }
        }
        let places = flat_places(d, look.plan, flat, v, r);
        for (i, at) in &places {
            let s = &look.plan.things[*i];
            // A group spread wide shows its members too.
            for craft in &s.craft {
                let p = place(craft.position);
                if p.distance(*at) > 9.0 * k {
                    draw_circle(p.x, p.y, 1.5 * k, faded(look.colour(s), 0.8));
                }
            }
            let forward = s.craft.first().map_or(Vec3::NEG_Z, |c| c.rotation * Vec3::NEG_Z);
            let ahead = place(look.plan.start + forward * 1000.0) - place(look.plan.start);
            symbol(look, s, *at, ahead, k);
            if look.picked(s) {
                circle(*at, 11.0 * k, PICKED, false);
            }
        }
        labels(look, d, r, &places);
        // The scale: one square of the grid.
        let (x, y) = (sx + 10.0 * k, sy + sh - 10.0 * k);
        draw_line(x, y, x + spacing, y, 2.0 * k, look.ctx.ui.colour("text"));
        let words = if step >= 1000.0 { format!("{} km", step / 1000.0) } else { format!("{step} m") };
        look.ctx.ui.text(&words, x + spacing + 6.0 * k, y + 4.0 * k, 11.0 * k, "text");
    });
    let (name, axes) = match v {
        View::Side => ("FROM THE SIDE", "ahead right, up"),
        _ => ("FROM ABOVE", "ahead up"),
    };
    frame(look, d, r, name, axes, false);
}

/// The stars of the view in depth: directions that are always the same, from `seed`.
pub(super) fn stars(seed: u64) -> Vec<Vec3> {
    crate::render::starfield::generate(seed, 500).iter().map(|s| s.direction).collect()
}

/// What the view in depth draws with besides [`Look`].
pub(super) struct Deep<'a> {
    pub content: &'a Content,
    pub models: &'a mut ModelCache,
    pub stars: &'a [Vec3],
    pub sun: Vec3,
    /// The view has the arrow keys.
    pub keys: bool,
}

/// A circle of `radius` metres round `centre`, in the plane of the two unit vectors.
fn circle_3d(centre: Vec3, radius: f32, across: Vec3, along: Vec3, c: Color) {
    const N: usize = 64;
    let point = |k: usize| {
        let a = k as f32 / N as f32 * std::f32::consts::TAU;
        centre + (across * a.cos() + along * a.sin()) * radius
    };
    for k in 0..N {
        draw_line_3d(point(k), point(k + 1), c);
    }
}

pub(super) fn depth_view(look: &Look, d: &Drawer, deep: &mut Deep, orbit: &Orbit, r: Rect4) {
    let screen = d.rect(r);
    let [sx, sy, sw, sh] = screen;
    let k = sw / r[2];
    draw_rectangle(sx, sy, sw, sh, rgb(7, 8, 16));
    let size = vec2(r[2], r[3]);
    // The camera draws into its part of the window; the GPU counts physical pixels from
    // the bottom left.
    let dpi = screen_dpi_scale();
    let px = |v: f32| (v * dpi).round() as i32;
    let camera = orbit.camera(size).with_viewport((px(sx), px(screen_height() - sy - sh), px(sw), px(sh)));
    let place = |p: Vec3| {
        orbit.screen_of(r, p).map(|q| {
            let [x, y, ..] = d.rect([q.x, q.y, 0.0, 0.0]);
            vec2(x, y)
        })
    };
    crate::render::clipped(screen, || {
        for way in deep.stars {
            if let Some(p) = place(camera.position + *way * 100_000.0) {
                draw_rectangle(p.x, p.y, 1.0 * k, 1.0 * k, rgb(120, 130, 160));
            }
        }
    });

    // Lines and models, camera-relative as the battle draws them.
    set_camera(&camera);
    let rel = |p: Vec3| p - camera.position;
    let level = look.plan.start.y;
    let flat = |p: Vec3| Vec3::new(p.x, level, p.z);
    // The grid at the level of the player's start, round what is looked at.
    let step = view::grid_step(orbit.scale_at(r, orbit.target));
    let mid = Vec3::new(
        ((orbit.target.x - look.plan.start.x) / step).round() * step + look.plan.start.x,
        level,
        ((orbit.target.z - look.plan.start.z) / step).round() * step + look.plan.start.z,
    );
    let half = step * 8.0;
    let grid = rgb(36, 44, 76);
    for i in -8..=8 {
        let o = i as f32 * step;
        draw_line_3d(rel(mid + Vec3::new(o, 0.0, -half)), rel(mid + Vec3::new(o, 0.0, half)), grid);
        draw_line_3d(rel(mid + Vec3::new(-half, 0.0, o)), rel(mid + Vec3::new(half, 0.0, o)), grid);
    }
    for s in &look.plan.things {
        let (c, picked) = (look.colour(s), look.picked(s));
        // Height is read from a line down (or up) to that level.
        draw_line_3d(rel(s.at), rel(flat(s.at)), faded(c, 0.6));
        circle_3d(rel(flat(s.at)), 6.0 / orbit.scale_at(r, s.at), Vec3::X, Vec3::Z, faded(c, 0.6));
        if s.radius > 0.0 && !matches!(s.target, Target::Jump(_) | Target::Surroundings) {
            let faint = faded(c, if picked { 0.9 } else { 0.4 });
            for (a, b) in [(Vec3::X, Vec3::Z), (Vec3::X, Vec3::Y), (Vec3::Z, Vec3::Y)] {
                circle_3d(rel(s.at), s.radius, a, b, faint);
            }
        }
        if let Some((centre, distance)) = s.ring {
            circle_3d(rel(centre), distance, Vec3::X, Vec3::Z, faded(c, if picked { 0.9 } else { 0.25 }));
        }
        if let Some(from) = s.from {
            draw_line_3d(rel(from), rel(s.at), faded(c, if picked { 0.8 } else { 0.3 }));
        }
        if let By::Jump(points) = &s.by {
            for p in points {
                draw_line_3d(rel(*p), rel(s.at), faded(c, if picked { 0.7 } else { 0.2 }));
            }
        }
    }
    look.ctx.renderer.begin_solid(&camera, deep.sun);
    for craft in look.plan.things.iter().flat_map(|s| &s.craft) {
        let class = look.rules.ship(craft.class);
        if let Some(model) = deep.models.get(deep.content, &class.model, class.model_pack, class.model_scale) {
            look.ctx.renderer.draw_model(&camera, &model, craft.position, craft.rotation, Vec3::ZERO);
        }
    }
    gl_use_default_material();
    set_default_camera();

    crate::render::clipped(screen, || {
        let places: Vec<(usize, Vec2)> = look
            .plan
            .things
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((i, place(s.at)?)))
            .filter(|(_, p)| crate::app::widgets::contains(screen, *p))
            .collect();
        for (i, at) in &places {
            let s = &look.plan.things[*i];
            let scale = orbit.scale_at(r, s.at) * k;
            if matches!(s.target, Target::Jump(_) | Target::Surroundings) {
                circle(*at, (s.radius * scale).max(6.0 * k), faded(look.colour(s), 0.6), false);
            }
            // A symbol where the model is too small to be seen.
            let model = s.craft.first().and_then(|c| {
                let class = look.rules.ship(c.class);
                let m = deep.models.get(deep.content, &class.model, class.model_pack, class.model_scale)?;
                Some(m.radius * scale)
            });
            if model.is_none_or(|m| m < 7.0 * k) {
                let forward = s.craft.first().map_or(Vec3::NEG_Z, |c| c.rotation * Vec3::NEG_Z);
                let ahead = place(s.at + forward * 100.0).map_or(vec2(0.0, -1.0), |p| p - *at);
                symbol(look, s, *at, ahead, k);
            }
            if look.picked(s) {
                circle(*at, model.unwrap_or(0.0).max(11.0 * k), PICKED, false);
            }
        }
        labels(look, d, r, &places);
    });
    // Which way is which.
    let corner = vec2(r[0] + 34.0, r[1] + r[3] - 24.0);
    let turn = orbit.rotation().inverse();
    for (way, name) in [(Vec3::X, "right"), (Vec3::Y, "up"), (Vec3::NEG_Z, "ahead")] {
        let v = turn * way;
        let end = corner + vec2(v.x, -v.y) * 20.0;
        let [ax, ay, ..] = d.rect([corner.x, corner.y, 0.0, 0.0]);
        let [bx, by, ..] = d.rect([end.x, end.y, 0.0, 0.0]);
        draw_line(ax, ay, bx, by, 1.0, look.ctx.ui.colour("text"));
        d.text(name, end.x - 6.0, end.y - 2.0, 10.0, "dim");
    }
    let turned = format!("turned {:.0}, from {:.0} above", orbit.yaw.to_degrees(), orbit.pitch.to_degrees());
    frame(look, d, r, "IN DEPTH", &turned, deep.keys);
}
