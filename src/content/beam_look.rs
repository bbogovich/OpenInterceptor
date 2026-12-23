//! # How a beam weapon's bolts look (`beams: {…: {look: …}}`)
//!
//! A bolt is drawn as a glowing ribbon that always faces the camera, thin at its tail and
//! thick at its head, with a round cap at each end. This module holds the *description* of
//! that ribbon as plain data, read from a pack's rules; [`crate::render::beams`] turns it
//! into triangles. Nothing here is read by the simulation: two beams that differ only in
//! `look:` fight exactly alike.
//!
//! ```yaml
//! beams:
//!   ray_gun:
//!     color: [1.0, 0.3, 0.2]             # the thin line a far-off bolt becomes
//!     look:
//!       core: [1, 1, 0.9]                # painted by the engine: centre and rim colours…
//!       edge: [1, 0.2, 0.1]
//!       texture: textures/beam_ray.png   # …or your own picture (then core/edge are unused)
//!       frames: 4                        # the picture holds 4 frames, stacked downwards
//!       frame_time: 0.06s
//!       width: [0.4, 1.0]                # metres, at the tail and at the head
//!       length: 150m
//!       start_length: 60m                # it grows from this…
//!       grow: 0.15s                      # …to `length` in this time
//!       brightness: 90%
//!       tip: {size: 2m, color: [1, 0.8, 0.6]}
//!       sparks: {count: 12, speed: 15, life: 0.8s, size: 0.3m, from: [1, 0.6, 0.3], to: [0.7, 0, 0]}
//!       trail: {rate: 500, life: 0.1s, spread: 0.5m, size: 0.2m, from: [1, 0.8, 0], to: [1, 0.7, 0]}
//! ```
//!
//! Every key is optional. A beam with no `look:` gets a bolt in its `color` with a pale
//! core, so a new weapon looks reasonable from its first shot.

use super::schema::{Get, Unit};

/// A ribbon's texture: which picture, and how its frames play.
#[derive(Debug, Clone, PartialEq)]
pub struct BeamTexture {
    /// Texture reference: a pack file (`textures/beam.png`) or `original:NAME`. The
    /// picture's rows run *across* the bolt (first and last row are its two rims, the
    /// middle its core); its columns repeat *along* it.
    pub reference: String,
    /// Frames stacked downwards in a pack's picture. An original animated texture knows
    /// its own number.
    pub frames: u32,
    /// Seconds per frame; `None` = as the original texture says, or 67 ms.
    pub frame_time: Option<f32>,
}

/// A colour that changes over a particle's life, from birth to death.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fade {
    pub from: [f32; 3],
    pub to: [f32; 3],
}

impl Fade {
    /// The colour at `t` (0 = just born, 1 = gone).
    pub fn at(&self, t: f32) -> [f32; 3] {
        let t = t.clamp(0.0, 1.0);
        // `from_fn` builds an array by calling the closure with each index.
        std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * t)
    }

    fn parse(g: Get, default: Fade) -> Fade {
        Fade { from: colour(g, "from", default.from), to: colour(g, "to", default.to) }
    }
}

/// Sparks thrown out where a bolt strikes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sparks {
    pub count: u32,
    /// How fast they fly apart, m/s.
    pub speed: f32,
    /// Seconds they last.
    pub life: f32,
    /// Diameter, metres.
    pub size: f32,
    pub color: Fade,
}

/// Specks a bolt sheds from its tail as it flies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trail {
    /// Specks per second.
    pub rate: f32,
    pub life: f32,
    /// How far from the bolt's path they appear, metres.
    pub spread: f32,
    pub size: f32,
    pub color: Fade,
}

/// A round glow on the bolt's head.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tip {
    /// Diameter, metres.
    pub size: f32,
    pub color: [f32; 3],
}

/// The whole look of a beam weapon's bolts (see the module docs).
#[derive(Debug, Clone, PartialEq)]
pub struct BeamLook {
    /// `None`: the engine paints one from `core` and `edge`.
    pub texture: Option<BeamTexture>,
    pub core: [f32; 3],
    pub edge: [f32; 3],
    /// Metres across at the tail.
    pub tail_width: f32,
    /// Metres across at the head.
    pub head_width: f32,
    /// Full length, metres.
    pub length: f32,
    /// Length as it leaves the gun, metres.
    pub start_length: f32,
    /// Seconds from `start_length` to `length`.
    pub grow: f32,
    /// How much of its light is added to what lies behind it (0..1).
    pub brightness: f32,
    pub tip: Option<Tip>,
    pub sparks: Option<Sparks>,
    pub trail: Option<Trail>,
}

/// The most sparks one hit may throw, and the most specks a second a bolt may shed: past
/// this nothing looks better, and a slip of the keyboard must not stop the game.
const MAX_SPARKS: f32 = 64.0;
const MAX_TRAIL_RATE: f32 = 1000.0;

impl BeamLook {
    /// Reads a beam's `look:` (`None` = the beam has none). `color` is the beam's own
    /// colour and `speed` its bolt speed in m/s: the defaults follow from them.
    pub fn parse(g: Option<Get>, color: [f32; 3], speed: f32) -> BeamLook {
        // An empty value, so that every read below gives its default.
        let empty = crate::formats::yaml::Node::null(0);
        let g = g.unwrap_or(Get(&empty));
        let positive = |key: &str, d: f32| g.qty(key, Unit::Distance).unwrap_or(d).max(0.0);
        let time = |g: Get, key: &str, d: f32| g.qty(key, Unit::Time).unwrap_or(d).max(0.001);
        let core = colour(g, "core", towards_white(color, 0.75));
        let edge = colour(g, "edge", color);
        // The original's proportions: a bolt is as long as 75 ms of its flight, 30 ms at
        // the start.
        let length = positive("length", (speed * 0.075).min(200.0));
        let (tail_width, head_width) = match g.nums("width").as_deref() {
            Some([both]) => (*both, *both),
            Some([tail, head]) => (*tail, *head),
            _ => (0.6, 1.4),
        };
        let fade = Fade { from: towards_white(color, 0.4), to: color.map(|c| c * 0.6) };
        BeamLook {
            texture: g.str("texture").map(|t| BeamTexture {
                reference: t.to_string(),
                frames: g.num("frames").unwrap_or(1.0).clamp(1.0, 256.0) as u32,
                frame_time: g.qty("frame_time", Unit::Time).map(|t| t.max(0.001)),
            }),
            core,
            edge,
            tail_width: tail_width.max(0.01),
            head_width: head_width.max(0.01),
            length,
            start_length: positive("start_length", length * 0.4).min(length),
            grow: g.qty("grow", Unit::Time).unwrap_or(0.15).max(0.0),
            brightness: g.qty("brightness", Unit::Fraction).unwrap_or(0.9).clamp(0.0, 1.0),
            tip: match g.node("tip").map(Get) {
                None => Some(Tip { size: head_width * 2.5, color: core }),
                // `size: 0` switches the glow off.
                Some(t) => Some(Tip {
                    size: t.qty("size", Unit::Distance).unwrap_or(head_width * 2.5),
                    color: colour(t, "color", core),
                }),
            }
            .filter(|t| t.size > 0.0),
            sparks: Some(match g.node("sparks").map(Get) {
                None => Sparks { count: 8, speed: 15.0, life: 0.6, size: 0.4, color: fade },
                Some(s) => Sparks {
                    count: s.num("count").unwrap_or(12.0).clamp(0.0, MAX_SPARKS) as u32,
                    speed: s.num("speed").unwrap_or(15.0).max(0.0),
                    life: time(s, "life", 0.8),
                    size: s.qty("size", Unit::Distance).unwrap_or(0.4).max(0.01),
                    color: Fade::parse(s, fade),
                },
            })
            .filter(|s| s.count > 0),
            trail: g
                .node("trail")
                .map(Get)
                .map(|t| Trail {
                    rate: t.num("rate").unwrap_or(200.0).clamp(0.0, MAX_TRAIL_RATE),
                    // A second at most, so one bolt never has more than `rate` specks.
                    life: time(t, "life", 0.1).min(1.0),
                    spread: t.qty("spread", Unit::Distance).unwrap_or(0.5).max(0.0),
                    size: t.qty("size", Unit::Distance).unwrap_or(0.3).max(0.01),
                    color: Fade::parse(t, fade),
                })
                .filter(|t| t.rate > 0.0),
        }
    }

    /// How long the bolt is drawn, `age` seconds after it left the gun at `speed` m/s. It
    /// is never longer than it has flown, or a fresh bolt would trail back past the
    /// muzzle and appear to come from behind the ship.
    pub fn length_at(&self, age: f32, speed: f32) -> f32 {
        let t = if self.grow > 0.0 { (age / self.grow).clamp(0.0, 1.0) } else { 1.0 };
        let grown = self.start_length + (self.length - self.start_length) * t;
        grown.min(speed * age).max(0.0)
    }
}

/// The picture the engine paints for a beam with no `texture:`: one column of colours
/// across the bolt, from black at the rims through `edge` to `core` in the middle. Black
/// adds no light, so the rims melt into the scene. Returns RGBA bytes, `ROWS` rows of
/// `COLUMNS` pixels.
pub fn paint_profile(core: [f32; 3], edge: [f32; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity(PROFILE_ROWS * PROFILE_COLUMNS * 4);
    for row in 0..PROFILE_ROWS {
        // 0 at either rim, 1 on the centre line.
        let d = 1.0 - ((row as f32 + 0.5) / PROFILE_ROWS as f32 * 2.0 - 1.0).abs();
        let rim = (d / 0.35).min(1.0);
        let heart = smooth((d - 0.35) / 0.5);
        let px: [u8; 3] = std::array::from_fn(|i| {
            (((edge[i] * (1.0 - heart) + core[i] * heart) * rim).clamp(0.0, 1.0) * 255.0) as u8
        });
        for _ in 0..PROFILE_COLUMNS {
            out.extend_from_slice(&[px[0], px[1], px[2], 255]);
        }
    }
    out
}

/// Size of [`paint_profile`]'s picture.
pub const PROFILE_ROWS: usize = 32;
pub const PROFILE_COLUMNS: usize = 4;

/// The classic "smoothstep": eases from 0 to 1 with no corner at either end.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `c` moved part of the way to white.
fn towards_white(c: [f32; 3], k: f32) -> [f32; 3] {
    c.map(|v| v + (1.0 - v) * k)
}

fn colour(g: Get, key: &str, default: [f32; 3]) -> [f32; 3] {
    match g.nums(key).as_deref() {
        Some([r, g, b]) => [*r, *g, *b],
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    const RED: [f32; 3] = [1.0, 0.0, 0.0];

    fn look(text: &str) -> BeamLook {
        let doc = yaml::parse(text).unwrap();
        BeamLook::parse(Some(Get(&doc)), RED, 2000.0)
    }

    #[test]
    fn a_beam_without_a_look_is_a_bolt_in_its_own_colour() {
        let l = BeamLook::parse(None, RED, 2000.0);
        assert_eq!((l.texture.clone(), l.edge, l.core), (None, RED, [1.0, 0.75, 0.75]));
        assert_eq!((l.length, l.start_length), (150.0, 60.0));
        assert!(l.tip.is_some() && l.sparks.is_some() && l.trail.is_none());
        assert!(l.head_width > l.tail_width);
    }

    #[test]
    fn every_key_is_read() {
        let l = look(
            "texture: textures/b.png\nframes: 4\nframe_time: 0.05s\ncore: [0, 1, 0]\nedge: [0, 0, 1]\n\
             width: [0.4, 1.0]\nlength: 100m\nstart_length: 20m\ngrow: 0.1s\nbrightness: 50%\n\
             tip: {size: 3m, color: [1, 1, 1]}\n\
             sparks: {count: 5, speed: 9, life: 2s, size: 1m, from: [1, 1, 1], to: [0, 0, 0]}\n\
             trail: {rate: 100, life: 0.2s, spread: 2m, size: 0.1m, from: [1, 0, 0], to: [0, 0, 1]}\n",
        );
        let t = l.texture.clone().unwrap();
        assert_eq!((t.reference.as_str(), t.frames, t.frame_time), ("textures/b.png", 4, Some(0.05)));
        assert_eq!((l.core, l.edge), ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]));
        assert_eq!((l.tail_width, l.head_width, l.length, l.start_length), (0.4, 1.0, 100.0, 20.0));
        assert_eq!((l.grow, l.brightness), (0.1, 0.5));
        assert_eq!(l.tip, Some(Tip { size: 3.0, color: [1.0; 3] }));
        let s = l.sparks.unwrap();
        assert_eq!((s.count, s.speed, s.life, s.size), (5, 9.0, 2.0, 1.0));
        assert_eq!(s.color.at(0.5), [0.5; 3]);
        let t = l.trail.unwrap();
        assert_eq!((t.rate, t.life, t.spread, t.size), (100.0, 0.2, 2.0, 0.1));
    }

    #[test]
    fn parts_can_be_switched_off_and_silly_numbers_are_held() {
        let l = look("tip: {size: 0}\nsparks: {count: 0}\ntrail: {rate: 0}\nwidth: [-1, 0]\nbrightness: 5\n");
        assert_eq!((l.tip, l.sparks, l.trail), (None, None, None));
        assert!(l.tail_width > 0.0 && l.head_width > 0.0);
        assert_eq!(l.brightness, 1.0);
        let l = look("sparks: {count: 100000}\ntrail: {rate: 1000000, life: 60s}\nstart_length: 9km\n");
        assert_eq!(l.sparks.unwrap().count, 64);
        assert_eq!((l.trail.unwrap().rate, l.trail.unwrap().life), (1000.0, 1.0));
        assert_eq!(l.start_length, l.length, "it never shrinks as it flies");
    }

    #[test]
    fn a_bolt_grows_but_never_reaches_behind_the_gun() {
        let l = look("length: 150m\nstart_length: 60m\ngrow: 0.1s\n");
        assert_eq!(l.length_at(0.0, 2000.0), 0.0);
        assert_eq!(l.length_at(0.01, 2000.0), 20.0, "only as far as it has flown");
        assert!((l.length_at(0.05, 2000.0) - 100.0).abs() < 1e-3, "half grown, but flown 100 m only");
        assert_eq!(l.length_at(0.1, 2000.0), 150.0);
        assert_eq!(l.length_at(5.0, 2000.0), 150.0);
        assert_eq!(look("length: 80m\ngrow: 0s\n").length_at(1.0, 2000.0), 80.0);
    }

    #[test]
    fn the_painted_profile_is_brightest_in_the_middle_and_even() {
        let p = paint_profile([1.0, 1.0, 1.0], RED);
        assert_eq!(p.len(), PROFILE_ROWS * PROFILE_COLUMNS * 4);
        let row = |r: usize| &p[r * PROFILE_COLUMNS * 4..][..4];
        assert_eq!(row(0), row(PROFILE_ROWS - 1), "both rims alike");
        assert!(row(0)[0] < 40, "the rim is nearly black");
        assert_eq!(row(PROFILE_ROWS / 2), &[255, 255, 255, 255]);
        let quarter = row(6);
        assert!(quarter[0] > 200 && quarter[1] < 60, "the edge colour lies between: {quarter:?}");
    }
}
