//! # One star system, seen from close by (`map: {system: {…}}`)
//!
//! A map's closest zoom level shows a single star with what goes round it: planets, belts of
//! asteroids, and the installations near them. This module holds
//!
//! * [`SystemView`]: how a pack wants that picture to look and what a system can have;
//! * [`Bodies`]: what one system has, worked out from the star's place on the map.
//!
//! The bodies are only looked at, so the campaign neither rolls dice for them nor saves them:
//! the same star gives the same bodies whenever it is opened ([`Bodies::of`]). A hand-made map
//! can name them instead (`maps.<id>.systems.<id>.bodies`).
//!
//! Everything here is plain arithmetic in design pixels, measured from the star; the drawing is
//! in `app::strategy::system`.

use crate::content::schema::{f, Field, Get, Ty};
use std::f32::consts::TAU;

/// A line of text at a set height of the picture (`name:`, `owner:`, `nobody:`).
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub font: Option<String>,
    pub colour: [f32; 4],
    /// Pixels from the map's upper edge, or from its lower one when negative.
    pub y: f32,
    /// What it says, where the pack has a say in it (text or `@key`).
    pub text: String,
}

/// The planets' pictures and the dice for them (`planets:`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Planets {
    /// The first frame of each kind of planet.
    pub images: Vec<String>,
    pub frames: u32,
    /// Ticks (60 a second) each frame shows.
    pub ticks: u32,
    /// The sizes there are, design pixels, and how often each is drawn (weights).
    pub sizes: Vec<f32>,
    pub weights: Vec<f32>,
}

/// The belts of asteroids (`belts:`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Belts {
    /// The first frame of the asteroid.
    pub image: Option<String>,
    pub frames: u32,
    pub ticks: u32,
    /// The asteroids' sizes, design pixels, taken in turn round the belt.
    pub sizes: Vec<f32>,
    /// How many asteroids a belt is drawn with.
    pub count: u32,
    /// Seconds a belt takes to go round once (0: it stands still).
    pub turn: f32,
    /// Per orbit from the star out: the chance that what is there is a belt.
    pub chances: Vec<f32>,
}

/// What stands near the bodies (`installations:`): the pictures and where they go.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Installations {
    pub outpost: Option<String>,
    pub rival: Option<String>,
    pub platform: Option<String>,
    /// The width of an outpost's picture and of a platform's (`None`: the picture's own).
    pub sizes: [Option<f32>; 2],
    /// Design pixels from the middle of their planet.
    pub distance: f32,
    /// How many platforms a belt takes; a planet takes one.
    pub per_belt: usize,
    /// What a platform is called under the cursor (`%d` or `{n}`: its number).
    pub label: String,
    /// How far below its body a squadron or a contact is drawn.
    pub fleet: f32,
}

/// The rings round a base's picture (`base:`): `[half width, half height, distance]` each.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BaseRings {
    pub rings: Vec<[f32; 3]>,
    /// What a ring says (`%d` or `{n}`: its distance).
    pub label: String,
}

/// How the closest zoom level of a map looks.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemView {
    /// The star's width, design pixels (`None`: its picture's own), how far below the middle
    /// it stands and the ticks each of its frames shows.
    pub star: Option<f32>,
    pub star_drop: f32,
    pub star_ticks: u32,
    /// Half width and half height of each orbit, from the star out.
    pub orbits: Vec<[f32; 2]>,
    /// The orbit's line where its planet is; it fades away from there.
    pub orbit_colour: [f32; 4],
    /// The number over each orbit (`None`: no font, no numbers), and its gap.
    pub number_font: Option<String>,
    pub number_gap: f32,
    pub planets: Planets,
    pub belts: Belts,
    /// How far a planet moves: `[least, most]`, in turns of 1/65535 per orbit number and
    /// minute of game time (the original's unit).
    pub speed: [f32; 2],
    pub installations: Installations,
    pub base: BaseRings,
    /// The system's name, the name of its outpost, and what stands there without one.
    pub name: Line,
    pub owner: Line,
    pub nobody: Line,
    /// A map that zooms freely opens the chosen star's picture when it is this close.
    pub open_at: f32,
}

/// `Some([r, g, b])` as an opaque colour, else `d`.
fn rgb(g: &Get, key: &str, d: [f32; 3]) -> [f32; 4] {
    let c = match g.nums(key).as_deref() {
        Some([r, gg, b]) => [*r, *gg, *b],
        _ => d,
    };
    [c[0], c[1], c[2], 1.0]
}

/// A sub-table of `g` that may be missing: `with` reads it, else the default stands.
fn part<T: Default>(g: &Get, key: &str, with: impl FnOnce(Get) -> T) -> T {
    g.node(key).map_or_else(T::default, |n| with(Get(n)))
}

fn whole(g: &Get, key: &str, d: u32) -> u32 {
    g.num(key).map_or(d, |v| v.max(1.0) as u32)
}

impl SystemView {
    pub(super) fn parse(g: Get) -> Result<SystemView, String> {
        let table = |key: &str, n: usize| -> Result<Vec<Vec<f32>>, String> {
            let rows = g.node(key).and_then(|n| n.as_seq()).unwrap_or(&[]);
            rows.iter()
                .map(|r| {
                    let v = super::numbers(r).filter(|v| v.len() == n && v.iter().all(|x| *x > 0.0));
                    v.ok_or_else(|| format!("system: {key}: each needs {n} numbers above 0"))
                })
                .collect()
        };
        let orbits: Vec<[f32; 2]> = table("orbits", 2)?.iter().map(|v| [v[0], v[1]]).collect();
        if orbits.is_empty() {
            return Err("system: orbits is required: [half width, half height] of each".into());
        }
        let line = |key: &str, y: f32| {
            let n = g.node(key).map(Get);
            Line {
                font: n.and_then(|n| n.str("font").map(str::to_string)),
                colour: n.map_or([1.0; 4], |n| rgb(&n, "colour", [1.0; 3])),
                y: n.and_then(|n| n.num("y")).unwrap_or(y),
                text: n.and_then(|n| n.str("text").map(str::to_string)).unwrap_or_default(),
            }
        };
        let base = part(&g, "base", |b| BaseRings {
            rings: Vec::new(),
            label: b.str("label").unwrap_or_default().to_string(),
        });
        let rings = g.node("base").and_then(|b| Get(b).node("rings")).and_then(|n| n.as_seq()).unwrap_or(&[]);
        let rings = rings
            .iter()
            .map(|r| match super::numbers(r).as_deref() {
                Some([w, h, d]) if *w > 0.0 && *h > 0.0 => Ok([*w, *h, *d]),
                _ => Err("system: base: rings: each needs a half width, a half height and a distance".to_string()),
            })
            .collect::<Result<_, _>>()?;
        Ok(SystemView {
            star: g.num("star").filter(|v| *v > 0.0),
            star_drop: g.num("star_drop").unwrap_or(0.0),
            star_ticks: whole(&g, "star_ticks", 7),
            orbits,
            orbit_colour: rgb(&g, "orbit_colour", [0.78, 0.78, 0.0]),
            number_font: g.str("number_font").map(str::to_string),
            number_gap: g.num("number_gap").unwrap_or(3.0),
            planets: part(&g, "planets", |p| Planets {
                images: p.list("images"),
                frames: whole(&p, "frames", 1),
                ticks: whole(&p, "ticks", 28),
                sizes: p.nums("sizes").unwrap_or_default(),
                weights: p.nums("weights").unwrap_or_default(),
            }),
            belts: part(&g, "belts", |b| Belts {
                image: b.str("image").map(str::to_string),
                frames: whole(&b, "frames", 1),
                ticks: whole(&b, "ticks", 7),
                sizes: b.nums("sizes").unwrap_or_default(),
                count: whole(&b, "count", 54).min(400),
                turn: b.num("turn").unwrap_or(0.0),
                chances: b.nums("chances").unwrap_or_default(),
            }),
            speed: match g.nums("speed").as_deref() {
                Some([lo, hi]) => [lo.min(*hi), hi.max(*lo)],
                _ => [2.0, 9.0],
            },
            installations: part(&g, "installations", |i| Installations {
                outpost: i.str("outpost").map(str::to_string),
                rival: i.str("rival").map(str::to_string),
                platform: i.str("platform").map(str::to_string),
                sizes: match i.nums("sizes").as_deref() {
                    Some([a, b]) => [Some(*a), Some(*b)],
                    _ => [None; 2],
                },
                distance: i.num("distance").unwrap_or(10.0),
                per_belt: whole(&i, "per_belt", 4) as usize,
                label: i.str("label").unwrap_or_default().to_string(),
                fleet: i.num("fleet").unwrap_or(11.0),
            }),
            base: BaseRings { rings, ..base },
            name: line("name", 20.0),
            owner: line("owner", -35.0),
            nobody: line("nobody", -20.0),
            open_at: g.num("open_at").filter(|v| *v > 0.0).unwrap_or(4.0),
        })
    }

    /// The YAML keys of `system:`.
    pub(super) fn schema() -> Vec<Field> {
        let numbers = || Ty::List(Box::new(Ty::Num));
        let line = |what: &'static str| {
            Ty::Struct(vec![
                f("font", Ty::Name, "a sheet font of the skin"),
                f("colour", Ty::Numbers(3), "RGB (white)"),
                f("y", Ty::Num, "px from the map's upper edge; negative: from its lower one"),
                f("text", Ty::Text, what),
            ])
        };
        vec![
            f("star", Ty::Num, "the star's width, px (default: its portrait's own)"),
            f("star_drop", Ty::Num, "px the star or base stands below the middle"),
            f("star_ticks", Ty::Num, "ticks of 1/60 s per frame of the star or base (7)"),
            f(
                "orbits",
                Ty::List(Box::new(Ty::Numbers(2))),
                "half width and half height of each orbit, px, from the star out",
            ),
            f("orbit_colour", Ty::Numbers(3), "an orbit's line at its planet; it fades away from there"),
            f("number_font", Ty::Name, "the font of the numbers over the orbits (none: no numbers)"),
            f("number_gap", Ty::Num, "px between a number and its orbit (3)"),
            f(
                "speed",
                Ty::Numbers(2),
                "slowest and fastest planet: 1/65535 turns per game minute, divided by the orbit's number",
            ),
            f(
                "planets",
                Ty::Struct(vec![
                    f("images", Ty::List(Box::new(Ty::Asset)), "the first frame of each kind of planet"),
                    f("frames", Ty::Num, "frames of each"),
                    f("ticks", Ty::Num, "ticks per frame (28)"),
                    f("sizes", numbers(), "the widths there are, px"),
                    f("weights", numbers(), "how often each size is drawn"),
                ]),
                "the planets",
            ),
            f(
                "belts",
                Ty::Struct(vec![
                    f("image", Ty::Asset, "the first frame of an asteroid"),
                    f("frames", Ty::Num, "its frames"),
                    f("ticks", Ty::Num, "ticks per frame (7)"),
                    f("sizes", numbers(), "widths, px, in turn round the belt"),
                    f("count", Ty::Num, "asteroids drawn in a belt (54)"),
                    f("turn", Ty::Num, "seconds for one turn of a belt (0: still)"),
                    f("chances", numbers(), "per orbit, the chance (0 to 1) of a belt instead of a planet"),
                ]),
                "the asteroid belts",
            ),
            f(
                "installations",
                Ty::Struct(vec![
                    f("outpost", Ty::Asset, "an outpost of the player's side"),
                    f("rival", Ty::Asset, "a known outpost of the rival"),
                    f("platform", Ty::Asset, "one of an outpost's platforms"),
                    f(
                        "sizes",
                        Ty::Numbers(2),
                        "the widths of an outpost's picture and a platform's, px (default: their own)",
                    ),
                    f("distance", Ty::Num, "px from the middle of their planet (10)"),
                    f("per_belt", Ty::Num, "platforms a belt takes; a planet takes one (4)"),
                    f("label", Ty::Text, "a platform's name under the cursor, text or @key; %d or {n} is its number"),
                    f("fleet", Ty::Num, "px a squadron or contact stands below its body (11)"),
                ]),
                "what stands near the bodies",
            ),
            f(
                "base",
                Ty::Struct(vec![
                    f("rings", Ty::List(Box::new(Ty::Numbers(3))), "half width, half height (px) and distance of each"),
                    f("label", Ty::Text, "a ring's words, text or @key; %d or {n} is its distance"),
                ]),
                "the range rings round a base's picture",
            ),
            f("name", line("(the system's name)"), "the system's name"),
            f("owner", line("(the outpost's name)"), "the name of the outpost there"),
            f("nobody", line("the words, text or @key"), "what stands there without an outpost"),
            f("open_at", Ty::Num, "a map without zoom_levels opens the chosen star's picture at this zoom (4)"),
        ]
    }
}

/// `text` with a number put in: for `{n}`, or for the original's `%d`.
pub fn numbered(text: &str, n: u32) -> String {
    text.replacen("{n}", &n.to_string(), 1).replacen("%d", &n.to_string(), 1)
}

/// What is on one orbit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// A planet: which of the pack's pictures, and how wide it is.
    Planet {
        look: usize,
        size: f32,
    },
    Belt,
}

/// One orbit in use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    /// Index into [`SystemView::orbits`].
    pub orbit: usize,
    pub kind: Kind,
    /// Which way and how fast it goes round, and where it began (1/65535 turns).
    pub speed: f32,
    pub phase: f32,
}

impl Body {
    /// Its angle at campaign time `seconds`, radians, clockwise from the right: outer planets
    /// are slower (`0x5db399`: speed × time / (60 × orbit number) + phase, modulo 65535).
    pub fn angle(&self, seconds: f64) -> f32 {
        // f64: after years of game time the product is far beyond what an f32 counts exactly.
        let minutes = seconds / (60.0 * (self.orbit as f64 + 1.0));
        ((self.speed as f64 * minutes + self.phase as f64).rem_euclid(65535.0) / 65535.0) as f32 * TAU
    }
}

/// Where a platform or an outpost stands: a body, and which way from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// Index into [`Bodies::list`].
    pub body: usize,
    /// Quarter turns ahead of the body's own angle: a belt's platforms are spread round it.
    pub quarter: usize,
    /// How fast it circles its planet (1/65535 turns per 80 s of game time).
    pub spin: f32,
    /// Where on that circle it began (1/65535 turns).
    pub start: f32,
}

impl Place {
    /// Its direction from its planet at campaign time `seconds`, radians.
    pub fn angle(&self, seconds: f64) -> f32 {
        ((self.spin as f64 * seconds / 80.0 + self.start as f64).rem_euclid(65535.0) / 65535.0) as f32 * TAU
    }
}

/// What one system has.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bodies {
    /// From the star out.
    pub list: Vec<Body>,
    /// The planet an outpost here belongs to, if there is any planet.
    pub home: Option<Place>,
}

/// Dice of the picture's own: SplitMix64, started from a system's place. (The campaign's dice
/// must not be used: opening a picture would change what happens next.)
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 0 up to, not including, `n`.
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    /// From 0 up to 1.
    fn part(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// An index, each as likely as its weight (all alike without weights).
    fn weighted(&mut self, weights: &[f32], n: usize) -> usize {
        let w = |i: usize| weights.get(i).copied().unwrap_or(if weights.is_empty() { 1.0 } else { 0.0 }).max(0.0);
        let mut left = self.part() * (0..n).map(w).sum::<f32>();
        for i in 0..n {
            left -= w(i);
            if left < 0.0 {
                return i;
            }
        }
        0
    }
}

/// A number that stands for a system: its index and its place on the map.
pub fn seed(index: usize, pos: [f32; 2]) -> u64 {
    // The floats' bits, not their values: equal places give equal seeds, to the last digit.
    let place = u64::from(pos[0].to_bits()) << 32 | u64::from(pos[1].to_bits());
    Dice(place ^ (index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)).next()
}

impl Bodies {
    /// What the system `seed` has. `count` is how many orbits are in use (0: the dice say);
    /// `named` is a hand-made map's list, one word per orbit from the star out: `belt`, `none`,
    /// or a planet, whose number, if it has one, picks the picture (`planet 2`).
    pub fn of(view: &SystemView, seed: u64, count: usize, named: &[String]) -> Bodies {
        let mut dice = Dice(seed);
        let orbits = view.orbits.len();
        // 1. Which orbits are in use, and by a belt or not.
        let mut plan: Vec<Option<(bool, Option<usize>)>> = vec![None; orbits];
        if named.is_empty() {
            let count = match count {
                0 => 2 + dice.below(orbits.saturating_sub(1)),
                n => n,
            }
            .min(orbits);
            let mut free: Vec<usize> = (0..orbits).collect();
            let mut taken: Vec<usize> = (0..count).map(|_| free.remove(dice.below(free.len()))).collect();
            taken.sort_unstable();
            for &k in &taken {
                let chance = view.belts.chances.get(k).copied().unwrap_or(0.0);
                plan[k] = Some((dice.part() < chance, None));
            }
            // No system is without a planet: the outermost body becomes one.
            if let Some(&last) = taken.last() {
                if taken.iter().all(|&k| matches!(plan[k], Some((true, _)))) {
                    plan[last] = Some((false, None));
                }
            }
        } else {
            for (slot, word) in plan.iter_mut().zip(named) {
                let word = word.trim().to_lowercase();
                let look = word.rsplit(' ').next().and_then(|n| n.parse::<usize>().ok());
                *slot = match word.split(' ').next() {
                    Some("none" | "empty" | "") | None => None,
                    Some(w) => Some((w.starts_with("belt") || w.starts_with("asteroid"), look)),
                };
            }
        }
        // 2. The bodies themselves. All of a system go round the same way.
        let way = if dice.below(2) == 0 { -1.0 } else { 1.0 };
        let p = &view.planets;
        let mut list = Vec::new();
        for (orbit, slot) in plan.iter().enumerate() {
            let Some((belt, look)) = *slot else { continue };
            let size = p.sizes.get(dice.weighted(&p.weights, p.sizes.len())).copied().unwrap_or(10.0);
            let any = dice.below(p.images.len());
            let look = look.map_or(any, |n| n.saturating_sub(1) % p.images.len().max(1));
            let [lo, hi] = view.speed;
            list.push(Body {
                orbit,
                kind: if belt { Kind::Belt } else { Kind::Planet { look, size } },
                speed: way * (lo + dice.below((hi - lo) as usize + 1) as f32),
                phase: dice.below(65535) as f32,
            });
        }
        // 3. The planet an outpost would have.
        let planets: Vec<usize> = (0..list.len()).filter(|&k| list[k].kind != Kind::Belt).collect();
        let home = planets.get(dice.below(planets.len())).map(|&body| Place {
            body,
            quarter: 0,
            spin: spin(&mut dice),
            start: dice.below(65535) as f32,
        });
        Bodies { list, home }
    }

    /// Where `n` platforms stand, as the original places them (`0x4264d4`): from the star out,
    /// one at each planet but the outpost's own, `per_belt` in each belt. Any that are left
    /// share the outpost's planet.
    pub fn platforms(&self, n: usize, per_belt: usize) -> Vec<Place> {
        let home = self.home.map(|h| h.body);
        let mut out = Vec::new();
        for (body, b) in self.list.iter().enumerate().filter(|(k, _)| Some(*k) != home) {
            let room = if b.kind == Kind::Belt { per_belt } else { 1 };
            // A belt's have no planet to circle: they stand beside it.
            let mut dice = Dice(b.phase as u64);
            let (spin, start) = match b.kind {
                Kind::Belt => (0.0, 0.0),
                _ => (spin(&mut dice), dice.below(65535) as f32),
            };
            out.extend((0..room).map(|quarter| Place { body, quarter, spin, start }));
        }
        out.truncate(n);
        if let Some(h) = self.home {
            // Spread round it, so that they do not hide each other or the outpost.
            let left = n.saturating_sub(out.len());
            let apart = 65535.0 / (left as f32 + 1.0);
            out.extend((1..=left).map(|k| Place { start: h.start + apart * k as f32, ..h }));
        }
        out
    }
}

/// 1 or 2, either way round.
fn spin(dice: &mut Dice) -> f32 {
    [-2.0, -1.0, 1.0, 2.0][dice.below(4)]
}

/// The point of an orbit at `angle`, from the star (y down).
pub fn on_orbit(orbit: [f32; 2], angle: f32) -> [f32; 2] {
    [orbit[0] * angle.cos(), orbit[1] * angle.sin()]
}

/// How bright (0 to 1) an orbit's line is at `at` when its planet is at `planet`
/// (`0x5eb9f0`): full there, nothing on the far side.
pub fn glow(at: [f32; 2], planet: [f32; 2], half_width: f32) -> f32 {
    let d = ((at[0] - planet[0]).powi(2) + (at[1] - planet[1]).powi(2)).sqrt();
    (1.0 - d / (2.0 * half_width + 10.0)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    fn view(extra: &str) -> SystemView {
        let text = format!(
            "orbits: [[40, 35], [65, 55], [90, 75]]\nplanets: {{images: [a.png, b.png], sizes: [8, 10], weights: [1, 0]}}\n{extra}"
        );
        SystemView::parse(Get(&yaml::parse(&text).unwrap())).unwrap()
    }

    #[test]
    fn the_keys_are_read_and_bad_orbits_refused() {
        let v = view("belts: {image: r.png, chances: [0.5], turn: 30}\nowner: {y: -30, font: body}\nbase: {rings: [[50, 45, 10]], label: '%d km'}\n");
        assert_eq!((v.orbits.len(), v.belts.count, v.owner.y), (3, 54, -30.0));
        assert_eq!((v.base.rings[0], v.base.label.as_str()), ([50.0, 45.0, 10.0], "%d km"));
        for bad in
            ["star: 60\n", "orbits: [[40]]\n", "orbits: [[0, 5]]\n", "orbits: [[4, 5]]\nbase: {rings: [[1, 2]]}\n"]
        {
            assert!(SystemView::parse(Get(&yaml::parse(bad).unwrap())).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_star_always_has_the_same_bodies_and_its_count_of_them() {
        let v = view("belts: {chances: [0.5, 0.5, 0.5]}\n");
        let mut kinds = [0, 0];
        for k in 0..200 {
            let s = seed(k, [k as f32 * 10.0, 5.0]);
            let b = Bodies::of(&v, s, 2, &[]);
            assert_eq!(b, Bodies::of(&v, s, 2, &[]));
            assert_eq!(b.list.len(), 2);
            assert!(b.list[0].orbit < b.list[1].orbit, "from the star out");
            assert_eq!(b.list[0].speed.signum(), b.list[1].speed.signum(), "all go the same way");
            let home = b.home.expect("there is always a planet");
            assert!(matches!(b.list[home.body].kind, Kind::Planet { look: 0 | 1, size } if size == 8.0));
            b.list.iter().for_each(|x| kinds[usize::from(x.kind == Kind::Belt)] += 1);
            let free = Bodies::of(&v, s, 0, &[]).list.len();
            assert!((2..=3).contains(&free));
        }
        assert!(kinds.iter().all(|n| *n > 50), "{kinds:?}");
        assert_ne!(seed(1, [0.0, 0.0]), seed(2, [0.0, 0.0]));
        assert_eq!(Bodies::of(&v, 1, 99, &[]).list.len(), 3, "never more than there are orbits");
    }

    #[test]
    fn a_hand_made_map_names_its_bodies() {
        let words = ["planet 2", "none", "Belt"].map(String::from);
        let b = Bodies::of(&view(""), 7, 5, &words);
        assert_eq!(b.list.iter().map(|x| x.orbit).collect::<Vec<_>>(), [0, 2]);
        assert!(matches!(b.list[0].kind, Kind::Planet { look: 1, .. }));
        assert_eq!(b.list[1].kind, Kind::Belt);
        // Only belts: an outpost has no planet, and nothing breaks.
        let bare = Bodies::of(&view(""), 7, 0, &["belt".to_string()]);
        assert_eq!((bare.home, bare.platforms(9, 4).len()), (None, 4));
    }

    #[test]
    fn platforms_fill_the_orbits_from_the_star_out() {
        let words = ["belt", "planet", "planet"].map(String::from);
        let b = Bodies::of(&view(""), 3, 0, &words);
        let home = b.home.unwrap().body;
        let other = 3 - home;
        let p = b.platforms(5, 4);
        assert_eq!(
            p.iter().map(|p| (p.body, p.quarter)).collect::<Vec<_>>(),
            [(0, 0), (0, 1), (0, 2), (0, 3), (other, 0)]
        );
        assert_eq!(b.platforms(2, 4).len(), 2);
        let crowded = b.platforms(7, 4);
        assert_eq!((crowded.len(), crowded[6].body), (7, home), "the rest are at the outpost's planet");
        assert_ne!(crowded[5].start, crowded[6].start);
    }

    #[test]
    fn outer_planets_are_slower_and_orbits_fade_away_from_them() {
        let body = |orbit| Body { orbit, kind: Kind::Belt, speed: 5.0, phase: 0.0 };
        let (near, far) = (body(0).angle(60_000.0), body(1).angle(60_000.0));
        assert!((near - 2.0 * far).abs() < 1e-4 && near > 0.0);
        let back = Body { speed: -5.0, ..body(0) }.angle(60_000.0);
        assert!((back + near - TAU).abs() < 1e-4, "backwards");
        let p = on_orbit([40.0, 30.0], TAU / 4.0);
        assert!(p[0].abs() < 1e-3 && (p[1] - 30.0).abs() < 1e-3, "a quarter turn is straight down");
        assert_eq!(glow(p, p, 40.0), 1.0);
        assert!((glow([0.0, -30.0], [0.0, 60.0], 40.0)).abs() < 1e-6);
    }

    #[test]
    fn numbers_go_into_both_kinds_of_text() {
        assert_eq!((numbered("Rig {n}", 3), numbered("%d km", 20)), ("Rig 3".into(), "20 km".into()));
    }
}
