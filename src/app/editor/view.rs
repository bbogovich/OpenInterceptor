//! # The map's view arithmetic
//!
//! How the battlefield comes to the screen and back: the two flat views, the camera of the
//! view in depth, what is under the pointer, and where a label finds room. Nothing here draws
//! or reads input, so all of it is tested without a window. Places are in the page's design
//! units ([`crate::app::workshop::DESIGN`]).

use crate::app::widgets::{contains, Rect4};
use crate::render::camera::SpaceCamera;
use glam::{vec2, Quat, Vec2, Vec3};

/// Which of the views are shown (the **V** key steps through them).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Arrangement {
    #[default]
    Three,
    Flat,
    Above,
    Side,
    Depth,
}

/// One of the views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// Looking down: left and right, ahead (up the screen) and back.
    Above,
    /// Looking from the side: ahead (to the right) and back, up and down.
    Side,
    /// The view in depth.
    Depth,
}

/// The space the views share.
pub const AREA: Rect4 = [112.0, 142.0, 780.0, 474.0];
/// The space between two views.
const GAP: f32 = 4.0;

impl Arrangement {
    /// The next one.
    pub fn next(self) -> Arrangement {
        match self {
            Arrangement::Three => Arrangement::Flat,
            Arrangement::Flat => Arrangement::Above,
            Arrangement::Above => Arrangement::Side,
            Arrangement::Side => Arrangement::Depth,
            Arrangement::Depth => Arrangement::Three,
        }
    }

    /// What the button says.
    pub fn label(self) -> &'static str {
        match self {
            Arrangement::Three => "3 views",
            Arrangement::Flat => "2 flat",
            Arrangement::Above => "Above",
            Arrangement::Side => "Side",
            Arrangement::Depth => "Depth",
        }
    }

    /// The views shown and where.
    pub fn views(self) -> Vec<(View, Rect4)> {
        let [x, y, w, h] = AREA;
        let half = (w - GAP) * 0.5;
        let flat = |h: f32| [(View::Above, [x, y, half, h]), (View::Side, [x + half + GAP, y, half, h])];
        match self {
            Arrangement::Three => {
                let top = (h - GAP) * 0.5;
                let mut v = flat(top).to_vec();
                v.push((View::Depth, [x, y + top + GAP, w, h - top - GAP]));
                v
            }
            Arrangement::Flat => flat(h).to_vec(),
            Arrangement::Above => vec![(View::Above, AREA)],
            Arrangement::Side => vec![(View::Side, AREA)],
            Arrangement::Depth => vec![(View::Depth, AREA)],
        }
    }
}

/// What the flat views show: the point in their middle and how large things are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flat {
    pub centre: Vec3,
    /// Design units per metre.
    pub scale: f32,
}

impl Default for Flat {
    fn default() -> Self {
        Flat { centre: Vec3::ZERO, scale: 0.05 }
    }
}

/// The least and most a flat view is scaled.
const SCALES: [f32; 2] = [0.002, 2.0];

impl Flat {
    /// A difference in the world as a difference on the screen (`View::Depth` is not flat,
    /// and is read as [`View::Above`]).
    fn across(view: View, d: Vec3) -> Vec2 {
        match view {
            View::Side => vec2(-d.z, -d.y),
            _ => vec2(d.x, d.z),
        }
    }

    /// Where a point of the world is in a view drawn in `r`.
    pub fn screen_of(&self, view: View, r: Rect4, p: Vec3) -> Vec2 {
        vec2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5) + Flat::across(view, p - self.centre) * self.scale
    }

    /// A movement on the screen as one in the world. The third axis, towards the eye, is 0.
    pub fn to_world(self, view: View, d: Vec2) -> Vec3 {
        let d = d / self.scale;
        match view {
            View::Side => Vec3::new(0.0, -d.y, -d.x),
            _ => Vec3::new(d.x, 0.0, d.y),
        }
    }

    /// The point of the world under `at`, at the depth of `level` along the axis the view
    /// looks down.
    pub fn point(&self, view: View, r: Rect4, at: Vec2, level: Vec3) -> Vec3 {
        let mid = vec2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        let p = self.centre + self.to_world(view, at - mid);
        match view {
            View::Side => Vec3::new(level.x, p.y, p.z),
            _ => Vec3::new(p.x, level.y, p.z),
        }
    }

    /// Larger or smaller by `factor`, keeping what is under `at` where it is.
    pub fn zoom(&mut self, view: View, r: Rect4, at: Vec2, factor: f32) {
        let mid = vec2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        let before = self.to_world(view, at - mid);
        self.scale = (self.scale * factor).clamp(SCALES[0], SCALES[1]);
        self.centre += before - self.to_world(view, at - mid);
    }

    /// Moves the picture by `d` on the screen.
    pub fn pan(&mut self, view: View, d: Vec2) {
        self.centre -= self.to_world(view, d);
    }

    /// Shows all of `points` in views of the size of `r`.
    pub fn fit(points: &[Vec3], r: Rect4) -> Flat {
        let Some((low, high)) = bounds(points) else { return Flat::default() };
        let size = (high - low).max(Vec3::splat(1.0));
        // Room round the outermost for its symbol and label.
        let (w, h) = (r[2] - 100.0, r[3] - 60.0);
        let scale = (w / size.x.max(size.z)).min(h / size.z.max(size.y));
        Flat { centre: (low + high) * 0.5, scale: scale.clamp(SCALES[0], SCALES[1]) }
    }
}

fn bounds(points: &[Vec3]) -> Option<(Vec3, Vec3)> {
    let first = *points.first()?;
    Some(points.iter().fold((first, first), |(l, h), p| (l.min(*p), h.max(*p))))
}

/// The grid's spacing in metres: 1, 2, 5, 10 … km, the first that is not too fine.
pub fn grid_step(scale: f32) -> f32 {
    let steps = [100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0, 50_000.0];
    steps.into_iter().find(|s| s * scale >= 36.0).unwrap_or(100_000.0)
}

/// The camera of the view in depth: it looks at `target` from `distance` away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    pub target: Vec3,
    /// Turned round the vertical, radians; 0 looks ahead (−Z), positive towards −X.
    pub yaw: f32,
    /// Looking down from above by this, radians.
    pub pitch: f32,
    pub distance: f32,
}

/// The vertical field of view of the view in depth.
pub const FOV: f32 = 0.8;

impl Default for Orbit {
    fn default() -> Self {
        Orbit { target: Vec3::ZERO, yaw: 0.45, pitch: 0.5, distance: 10_000.0 }
    }
}

impl Orbit {
    /// Looking straight down (not quite: the picture would roll).
    pub const ABOVE: [f32; 2] = [0.0, 1.55];
    /// From the side, ahead to the right, as the flat side view.
    pub const SIDE: [f32; 2] = [std::f32::consts::FRAC_PI_2, 0.0];

    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch)
    }

    /// The camera for a view of `size` design units.
    pub fn camera(&self, size: Vec2) -> SpaceCamera {
        let rotation = self.rotation();
        let position = self.target + rotation * Vec3::new(0.0, 0.0, self.distance);
        SpaceCamera::new(position, rotation, FOV, size.x / size.y.max(1.0)).with_near((self.distance * 0.01).max(1.0))
    }

    /// Where a point of the world is in a view drawn in `r`; `None` behind the eye.
    pub fn screen_of(&self, r: Rect4, p: Vec3) -> Option<Vec2> {
        let size = vec2(r[2], r[3]);
        self.camera(size).project(p, size).map(|q| q + vec2(r[0], r[1]))
    }

    /// Design units that a metre at `p` takes up.
    pub fn scale_at(&self, r: Rect4, p: Vec3) -> f32 {
        let camera = self.camera(vec2(r[2], r[3]));
        let depth = (self.rotation().inverse() * (p - camera.position)).z.abs().max(1.0);
        r[3] * 0.5 / ((FOV * 0.5).tan() * depth)
    }

    /// The point at height `height` under `at`, if the eye's ray meets that level.
    pub fn on_level(&self, r: Rect4, at: Vec2, height: f32) -> Option<Vec3> {
        let camera = self.camera(vec2(r[2], r[3]));
        let t = (FOV * 0.5).tan();
        let x = (at.x - r[0]) / r[2] * 2.0 - 1.0;
        let y = 1.0 - (at.y - r[1]) / r[3] * 2.0;
        let way = self.rotation() * Vec3::new(x * t * camera.aspect, y * t, -1.0);
        let k = (height - camera.position.y) / way.y;
        (way.y.abs() > 1e-4 && k > 0.0).then(|| camera.position + way * k)
    }

    /// Turns by a movement on the screen.
    pub fn turn(&mut self, d: Vec2) {
        self.yaw -= d.x * 0.008;
        self.pitch = (self.pitch + d.y * 0.008).clamp(-1.55, 1.55);
    }

    /// Moves the target so that the picture follows a movement `d` on the screen.
    pub fn pan(&mut self, r: Rect4, d: Vec2) {
        let per = 1.0 / self.scale_at(r, self.target);
        self.target += self.rotation() * Vec3::new(-d.x * per, d.y * per, 0.0);
    }

    pub fn zoom(&mut self, factor: f32) {
        self.distance = (self.distance / factor).clamp(50.0, 150_000.0);
    }

    /// Looks at all of `points`, keeping the angles.
    pub fn fit(&mut self, points: &[Vec3], r: Rect4) {
        let Some((low, high)) = bounds(points) else { return };
        self.target = (low + high) * 0.5;
        // Each point says how far back the eye must be for it to fall inside the picture:
        // at least as far as its own depth, and then far enough for its offset. (The 0.74
        // leaves a margin for the labels and the buttons at the foot.)
        let t = (FOV * 0.5).tan() * 0.74;
        let aspect = r[2] / r[3].max(1.0);
        let back = self.rotation().inverse();
        let distance = points.iter().fold(200.0, |d: f32, p| {
            let q = back * (*p - self.target);
            d.max(q.z + (q.y.abs() / t).max(q.x.abs() / (t * aspect)))
        });
        self.distance = distance.clamp(50.0, 150_000.0);
    }
}

/// Of the places on the screen, the one within `reach` of `at` that is nearest; `held`, if it
/// is among them, is kept, so that what is picked can be dragged out of a crowd.
pub fn hit<T: PartialEq + Clone>(places: &[(T, Vec2)], at: Vec2, reach: f32, held: Option<&T>) -> Option<T> {
    let near = places.iter().filter(|(_, p)| p.distance(at) <= reach);
    if let Some(h) = held.filter(|h| near.clone().any(|(t, _)| t == *h)) {
        return Some(h.clone());
    }
    near.min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at))).map(|(t, _)| t.clone())
}

fn overlap(a: Rect4, b: Rect4) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// A place for a label of `size` beside the symbol at `at`, inside `r` and clear of all in
/// `taken`; it is added there. `None`: there is no room, and the label is left out.
pub fn place_label(at: Vec2, size: Vec2, r: Rect4, taken: &mut Vec<Rect4>) -> Option<Vec2> {
    let (w, h) = (size.x, size.y);
    let tries = [
        vec2(8.0, -h * 0.5),
        vec2(-w - 8.0, -h * 0.5),
        vec2(-w * 0.5, 8.0),
        vec2(-w * 0.5, -h - 8.0),
        vec2(8.0, 6.0),
        vec2(8.0, -h - 6.0),
        vec2(-w - 8.0, 6.0),
        vec2(-w - 8.0, -h - 6.0),
    ];
    let found = tries.into_iter().map(|d| at + d).find(|p| {
        let inside = contains(r, *p) && contains(r, *p + vec2(w, h));
        inside && !taken.iter().any(|t| overlap(*t, [p.x, p.y, w, h]))
    })?;
    taken.push([found.x, found.y, w, h]);
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Rect4 = [100.0, 100.0, 400.0, 300.0];

    #[test]
    fn flat_views_map_both_ways() {
        let f = Flat { centre: Vec3::new(10.0, 20.0, 30.0), scale: 0.1 };
        let p = f.centre + Vec3::new(500.0, 200.0, -1000.0);
        let above = f.screen_of(View::Above, R, p);
        assert!((above - vec2(350.0, 150.0)).length() < 1e-3, "right and up: {above}");
        let side = f.screen_of(View::Side, R, p);
        assert!((side - vec2(400.0, 230.0)).length() < 1e-3, "ahead to the right, up: {side}");
        for view in [View::Above, View::Side] {
            let back = f.point(view, R, f.screen_of(view, R, p), p);
            assert!(back.distance(p) < 0.01, "{view:?} {back}");
        }
        // A drag moves only along the view's two axes.
        assert_eq!(f.to_world(View::Above, vec2(10.0, -20.0)), Vec3::new(100.0, 0.0, -200.0));
        assert_eq!(f.to_world(View::Side, vec2(10.0, -20.0)), Vec3::new(0.0, 200.0, -100.0));
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer_and_fit_shows_all() {
        let mut f = Flat::default();
        let at = vec2(420.0, 130.0);
        let before = f.point(View::Above, R, at, Vec3::ZERO);
        f.zoom(View::Above, R, at, 2.0);
        assert!(f.point(View::Above, R, at, Vec3::ZERO).distance(before) < 0.1);
        let points = [Vec3::new(-4000.0, -100.0, 0.0), Vec3::new(3000.0, 900.0, -9000.0)];
        let f = Flat::fit(&points, R);
        for p in points {
            for view in [View::Above, View::Side] {
                assert!(contains(R, f.screen_of(view, R, p)), "{view:?} {p}");
            }
        }
        assert_eq!((grid_step(0.05), grid_step(0.005)), (1000.0, 10_000.0));
    }

    #[test]
    fn the_depth_camera_looks_at_its_target_and_finds_the_level() {
        let mut o = Orbit { target: Vec3::new(100.0, 50.0, -200.0), ..Default::default() };
        let mid = o.screen_of(R, o.target).unwrap();
        assert!((mid - vec2(300.0, 250.0)).length() < 0.1);
        let p = Vec3::new(900.0, 0.0, -1500.0);
        let on = o.on_level(R, o.screen_of(R, p).unwrap(), 0.0).unwrap();
        assert!(on.distance(p) < 1.0, "{on}");
        [o.yaw, o.pitch] = Orbit::SIDE;
        let ahead = o.screen_of(R, o.target + Vec3::NEG_Z * 1000.0).unwrap();
        assert!(ahead.x > mid.x + 20.0, "ahead is to the right from the side: {ahead}");
        o.pan(R, vec2(30.0, 0.0));
        let moved = o.screen_of(R, Vec3::new(100.0, 50.0, -200.0)).unwrap();
        assert!((moved - vec2(330.0, 250.0)).length() < 0.5, "{moved}");
        let points = [Vec3::ZERO, Vec3::new(0.0, 0.0, -8000.0), Vec3::new(3000.0, 0.0, 0.0)];
        o.fit(&points, R);
        assert!(points.iter().all(|p| contains(R, o.screen_of(R, *p).unwrap())));
    }

    #[test]
    fn hits_prefer_what_is_held_and_labels_do_not_overlap() {
        let places = [("a", vec2(10.0, 10.0)), ("b", vec2(14.0, 10.0))];
        assert_eq!(hit(&places, vec2(10.0, 10.0), 8.0, None), Some("a"));
        assert_eq!(hit(&places, vec2(10.0, 10.0), 8.0, Some(&"b")), Some("b"));
        assert_eq!(hit(&places, vec2(90.0, 10.0), 8.0, Some(&"b")), None);
        let mut taken = Vec::new();
        let size = vec2(60.0, 12.0);
        let spots: Vec<Vec2> = (0..4).filter_map(|_| place_label(vec2(300.0, 200.0), size, R, &mut taken)).collect();
        assert_eq!(spots.len(), 4);
        for (i, a) in taken.iter().enumerate() {
            assert!(taken[i + 1..].iter().all(|b| !overlap(*a, *b)));
        }
        assert_eq!(place_label(vec2(105.0, 105.0), vec2(900.0, 12.0), R, &mut taken), None);
    }

    #[test]
    fn the_arrangements_go_round() {
        let mut a = Arrangement::Three;
        for _ in 0..5 {
            for (_, r) in a.views() {
                assert!(r[0] >= AREA[0] && r[0] + r[2] <= AREA[0] + AREA[2] + 0.1 && r[3] > 100.0);
            }
            a = a.next();
        }
        assert_eq!(a, Arrangement::Three);
    }
}
