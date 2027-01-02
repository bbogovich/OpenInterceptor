//! # The radio's screen
//!
//! A wide screen like an old television's, over the pilot's view: what somebody says stands on
//! it in several lines, in the speaker's colour, with a small picture of them to the left. While
//! nobody speaks it reports what is wrong with the craft, and otherwise it is dark.
//!
//! In a 3D cockpit it is the instrument `comms`, drawn into a texture and mapped onto the glass
//! ([`super::layout::Patch::bulged`] gives it its curve). In the other views it is a flat panel
//! that shows only while somebody speaks (`flight.messages.tv`).
//!
//! The screen cracks with the hull, but it never goes dark: interference is drawn *behind* the
//! words, and cracks are thin enough to read past. The first half of this file decides what
//! shows and is unit-tested; the second half paints it.

use super::draw::Talk;
use super::{glyphs, stopped_word, Lamp};
use crate::sim::{Condition, Ship, World};
use glam::{Vec2, Vec3};
use macroquad::prelude::{draw_line, draw_rectangle, draw_texture_ex, draw_triangle, vec2, Color, DrawTextureParams};

/// A message on the screen.
#[derive(Clone, Copy)]
pub struct Call<'a> {
    pub words: &'a str,
    /// Who says it: picture, name and colour. `talk.since` counts from when the words came up.
    pub talk: Talk<'a>,
    /// Seconds within which all of it must have shown.
    pub within: f32,
}

/// How a colour looks as letters on a dark screen: as bright as its strongest part allows, then
/// two fifths of the way to white, and further for colours that the eye sees as dark. A deep
/// purple or a plain blue is as easy to read as an amber then, and still itself.
pub fn letters(c: Color) -> Color {
    let top = c.r.max(c.g).max(c.b).max(0.01);
    let mix = |white: f32| {
        let light = |v: f32| v / top * (1.0 - white) + white;
        Color::new(light(c.r), light(c.g), light(c.b), 1.0)
    };
    // How bright the eye sees it: green counts most, blue hardly at all.
    let seen = |c: Color| c.r * 0.21 + c.g * 0.72 + c.b * 0.07;
    let mut steps = (8..20).map(|k| mix(k as f32 * 0.05));
    steps.find(|c| seen(*c) >= 0.68).unwrap_or(Color::new(1.0, 1.0, 1.0, 1.0))
}

/// The dark of the lit screen behind them: a trace of the same colour.
pub fn glass(c: Color) -> Color {
    Color::new(0.01 + c.r * 0.1, 0.01 + c.g * 0.1, 0.01 + c.b * 0.1, 1.0)
}

/// `words` in lines no wider than `w`, broken between words. `width` measures a text. A single
/// word that is too wide has a line of its own.
pub fn wrap<'a>(words: &'a str, w: f32, width: &dyn Fn(&str) -> f32) -> Vec<&'a str> {
    let (mut lines, mut start, mut end) = (Vec::new(), None, 0);
    for word in words.split_whitespace() {
        // Where the word is in `words`: both point into the same text.
        let at = word.as_ptr() as usize - words.as_ptr() as usize;
        match start {
            Some(s) if width(&words[s..at + word.len()]) > w => {
                lines.push(&words[s..end]);
                start = Some(at);
            }
            None => start = Some(at),
            _ => {}
        }
        end = at + word.len();
    }
    lines.extend(start.map(|s| &words[s..end]));
    lines
}

/// From one line to the next, in letter heights.
const LINE: f32 = 1.15;

/// The largest of `sizes` (smallest first) from `least` to `most` at which `words` fit a box of
/// `w` × `h`, and the lines. If none does it is `least`, and the lines take several pages.
/// `width` measures a text at a size.
pub fn fit<'a>(
    words: &'a str,
    (w, h): (f32, f32),
    (least, most): (f32, f32),
    sizes: &[u16],
    width: &dyn Fn(&str, f32) -> f32,
) -> (f32, Vec<&'a str>) {
    for size in sizes.iter().rev().map(|s| f32::from(*s)).filter(|s| *s <= most && *s > least) {
        let lines = wrap(words, w, &|s| width(s, size));
        if lines.len() as f32 * size * LINE <= h && lines.iter().all(|l| width(l, size) <= w) {
            return (size, lines);
        }
    }
    (least, wrap(words, w, &|s| width(s, least)))
}

/// Which of `pages` pages shows `since` seconds after the message came: each has an equal part
/// of `within`, and the last one stays.
pub fn page(pages: usize, since: f32, within: f32) -> usize {
    let each = within.max(0.1) / pages.max(1) as f32;
    ((since.max(0.0) / each) as usize).min(pages.saturating_sub(1))
}

/// What the pilot should know about the craft, the worst first: a stopped craft, shields that
/// are down, systems that do not work, and then what is switched on.
pub fn craft_report(world: &World, me: &Ship) -> Vec<(String, Lamp)> {
    use crate::content::equipment::SystemKind as K;
    let class = world.rules.ship(me.class);
    let mut out = Vec::new();
    if me.disabled {
        out.push((stopped_word(me).to_string(), Lamp::Out));
    }
    if let Some(t) = me.hyperspace {
        out.push((format!("HYPERSPACE IN {:.0}", t.ceil()), Lamp::On));
    }
    let hull = me.hull / class.hull.max(1.0);
    if hull < 0.3 {
        out.push((format!("HULL {:.0}%", (hull * 100.0).max(1.0)), Lamp::Out));
    }
    if class.shields > 0.0 {
        let p = super::power_readout(&world.rules, me);
        for (left, name) in [(p.fore, "FORE"), (p.aft, "AFT")] {
            if left <= 0.01 {
                out.push((format!("{name} SHIELD DOWN"), Lamp::Out));
            }
        }
    }
    let state = |c| match c {
        Condition::Ok => None,
        Condition::Damaged => Some(("DAMAGED", Lamp::Damaged, 2)),
        Condition::Inoperative => Some(("OUT", Lamp::Out, 1)),
        Condition::Destroyed => Some(("DESTROYED", Lamp::Destroyed, 0)),
    };
    let mut bad: Vec<_> =
        me.systems.iter().enumerate().filter_map(|(i, s)| Some((state(s.condition())?, s.kind, i))).collect();
    bad.sort_by_key(|((_, _, order), ..)| *order);
    for ((word, lamp, _), kind, i) in bad {
        let repair = if me.repairing == Some(i) { ", IN REPAIR" } else { "" };
        out.push((format!("{} {word}{repair}", system_word(kind)), lamp));
    }
    for (on, word) in
        [(me.is_on(K::Tractor), "TRACTOR BEAM ON"), (me.is_on(K::Ecm), "JAMMER ON"), (me.cloaked(), "CLOAKED")]
    {
        if on {
            out.push((word.to_string(), Lamp::On));
        }
    }
    out
}

/// A system's name in full (the lamps have [`super::system_abbrev`]).
fn system_word(kind: crate::content::equipment::SystemKind) -> &'static str {
    use crate::content::equipment::SystemKind as K;
    match kind {
        K::Engines => "ENGINES",
        K::Manoeuvring => "STEERING",
        K::Sensors => "SENSORS",
        K::Shields => "SHIELD GENERATOR",
        K::Hyperdrive => "HYPERDRIVE",
        K::Vct => "SIDE THRUSTERS",
        K::Tractor => "TRACTOR BEAM",
        K::Cloak => "CLOAK",
        K::Ecm => "JAMMER",
        K::DamageControl => "DAMAGE CONTROL",
    }
}

/// Seconds a damaged screen's bout of interference lasts.
const BOUT: f64 = 0.5;

/// Bouts of interference on a damaged screen: how strong (0..1) at time `now`, after `stage`
/// steps of damage. One bout about every eight seconds at first, and oftener with each step.
pub fn bout(now: f64, stage: usize) -> f32 {
    if stage == 0 {
        return 0.0;
    }
    let every = 8.0 / stage.min(4) as f64;
    let n = (now / every).floor();
    // A different moment in every stretch of time, so that it does not tick like a clock.
    let dice = ((n as u32).wrapping_mul(2_654_435_761) >> 16 & 0xff) as f64 / 255.0;
    let since = now - n * every - dice * (every - BOUT);
    let strong = 0.4 + 0.1 * stage.min(4) as f32;
    if (0.0..BOUT).contains(&since) {
        strong
    } else {
        0.0
    }
}

/// Cracks as in the glass of a broken telephone: from each of `hits` places where it was struck,
/// lines run outwards, and rings of short pieces join them. Lengths are in half heights of the
/// screen, whose half width is `wide`. Calls `line(from, to, outwards)` for every piece and
/// `shard(a, b, c)` for some of the splinters between them.
pub fn shatter(
    seed: u32,
    hits: usize,
    wide: f32,
    mut line: impl FnMut(Vec2, Vec2, bool),
    mut shard: impl FnMut(Vec2, Vec2, Vec2),
) {
    const RAYS: usize = 11;
    const RINGS: [f32; 4] = [0.16, 0.42, 0.85, 1.9];
    let edge = Vec2::new(wide, 1.0);
    for hit in 0..hits as u32 {
        // A small hash in place of a random generator: the same cracks in every frame.
        let dice = |salt: u32| {
            let mut h = seed ^ hit.wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
            h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
            h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
            ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
        };
        // First one corner, then the other end, then between: never all in one place.
        let side = [0.75, -0.8, 0.15, -0.35][hit as usize % 4];
        let centre = Vec2::new(side * wide, if hit % 2 == 0 { -0.55 } else { 0.5 } + dice(1) * 0.2);
        let size = 1.3 - 0.15 * hit.min(3) as f32;
        let at = |ray: usize, ring: usize| {
            let salt = 10 + (ray % RAYS * RINGS.len() + ring) as u32;
            let turn = ((ray % RAYS) as f32 + 0.55 * (dice(salt) - 0.5)) / RAYS as f32 * std::f32::consts::TAU;
            (centre + Vec2::from_angle(turn) * RINGS[ring] * size * (0.75 + 0.5 * dice(salt + 100))).clamp(-edge, edge)
        };
        for ray in 0..RAYS {
            let mut from = centre;
            // A few of the lines go on to the last ring, the others stop at the one before.
            let rings = if dice(200 + ray as u32) < 0.55 { RINGS.len() } else { RINGS.len() - 1 };
            for ring in 0..rings {
                let to = at(ray, ring);
                line(from, to, true);
                // The rings have gaps, or they would look drawn with compasses.
                if ring < RINGS.len() - 1 && dice(300 + (ray * 4 + ring) as u32) < 0.7 {
                    line(to, at(ray + 1, ring), false);
                    if dice(400 + (ray * 4 + ring) as u32) < 0.25 {
                        shard(from, to, at(ray + 1, ring));
                    }
                }
                from = to;
            }
        }
    }
}

/// How far the console over the view is tipped up, radians: on a window squarer than `design`
/// there is more to see above the design's top edge, and it rises into that, `rise` design
/// pixels at the most. (`aspect` is the window's width over its height.)
pub fn console_tilt(design: Vec2, aspect: f32, rise: f32) -> f32 {
    let half = design.y * 0.5;
    // Distance of the screen from the eye, in design pixels, at the engine's 60 degrees.
    let focal = half / 30f32.to_radians().tan();
    let above = ((design.x / aspect.max(0.1) - design.y) * 0.5).clamp(0.0, rise.max(0.0));
    ((half + above) / focal).atan() - (half / focal).atan()
}

/// How far it is tipped up with its top `tuck` design pixels out of sight, radians: what is that
/// far below the design's top edge is then at the window's.
pub fn tucked_tilt(design: Vec2, aspect: f32, tuck: f32) -> f32 {
    let half = design.y * 0.5;
    let focal = half / 30f32.to_radians().tan();
    let above = ((design.x / aspect.max(0.1) - design.y) * 0.5).max(0.0);
    ((half + above) / focal).atan() - ((half - tuck) / focal).atan()
}

/// The next place of something that slides between 0 (up) and 1 (down): from `place` towards
/// where it is `wanted`, `dt` seconds later, all the way in `slide` seconds.
pub fn slid(place: f32, wanted: bool, dt: f32, slide: f32) -> f32 {
    let step = if slide > 0.0 { dt.max(0.0) / slide } else { 1.0 };
    (if wanted { place + step } else { place - step }).clamp(0.0, 1.0)
}

/// `v` tipped up by `tilt` about the eye.
pub fn tipped(v: Vec3, tilt: f32) -> Vec3 {
    glam::Quat::from_rotation_x(tilt) * v
}

// --- Painting ------------------------------------------------------------------------------

/// Everything the screen shows in this frame.
pub struct Screen<'a> {
    pub call: Option<Call<'a>>,
    pub report: &'a [(String, Lamp)],
    /// Steps of damage to its glass.
    pub stage: usize,
    /// Interference, 0..1, behind the words.
    pub bad: f32,
    /// The glass shows only within this many pixels of the edge (a curved one needs a margin).
    pub margin: f32,
    /// Pixels drawn per pixel on the screen.
    pub scale: f32,
    pub now: f64,
}

/// The colour of the report's screen, and of speakers without one.
const GREEN: Color = Color::new(0.35, 1.0, 0.45, 1.0);

/// Text with its top left corner at `(x, y)`, with a faint glow as of a tube.
fn glowing(s: &str, x: f32, y: f32, size: f32, color: Color, scale: f32) {
    let halo = Color::new(color.r, color.g, color.b, 0.16);
    let base = y + size * 0.8;
    for d in [-scale, scale] {
        glyphs::draw_text(s, x + d, base, size, halo);
    }
    glyphs::draw_text(s, x, base, size, color);
}

/// Paints the screen into rectangle `r`. `noise` is the grey noise, `interference` paints it in
/// rows over a rectangle at a strength (the one the other instruments have).
pub fn draw(r: [f32; 4], s: &Screen, interference: &dyn Fn([f32; 4], f32)) {
    let r = [r[0] + s.margin, r[1] + s.margin, r[2] - s.margin * 2.0, r[3] - s.margin * 2.0];
    let lit = s.call.is_some() || !s.report.is_empty();
    let color = s.call.and_then(|c| c.talk.color).unwrap_or(GREEN);
    let back = glass(color);
    let dim = if lit { 1.0 } else { 0.45 };
    // A tube is brightest in its middle.
    draw_rectangle(r[0], r[1], r[2], r[3], Color::new(back.r * dim, back.g * dim, back.b * dim, 1.0));
    for k in 1..4 {
        let (x, y) = (r[2] * 0.09 * k as f32, r[3] * 0.1 * k as f32);
        let glow = Color::new(color.r, color.g, color.b, 0.022 * dim);
        draw_rectangle(r[0] + x, r[1] + y, r[2] - x * 2.0, r[3] - y * 2.0, glow);
    }
    interference(r, s.bad);
    let pad = r[3] * 0.09;
    let inner = [r[0] + pad * 1.6, r[1] + pad * 0.7, r[2] - pad * 3.2, r[3] - pad * 1.4];
    match &s.call {
        Some(call) => {
            draw_call(inner, call, letters(color), s.scale);
            // It comes up out of static.
            let start = 0.8 - call.talk.since / 0.5;
            if start > 0.0 {
                interference(r, start);
            }
        }
        None => draw_report(inner, s),
    }
    // The lines of an old tube, and a pale band that wanders down it.
    let step = (r[3] / 36.0).max(2.0);
    for k in 0..(r[3] / step) as usize {
        draw_rectangle(r[0], r[1] + k as f32 * step, r[2], step * 0.42, Color::new(0.0, 0.0, 0.0, 0.16));
    }
    let band = (s.now * 0.16).fract() as f32;
    let h = r[3] * 0.16;
    let top = r[1] + (r[3] + h) * band - h;
    let (from, to) = (top.max(r[1]), (top + h).min(r[1] + r[3]));
    draw_rectangle(r[0], from, r[2], (to - from).max(0.0), Color::new(color.r, color.g, color.b, 0.045 * dim));
    draw_cracks(r, s.stage, s.scale);
}

/// The speaker's small picture with the name under it, and the words beside it.
fn draw_call(r: [f32; 4], call: &Call, ink: Color, scale: f32) {
    let t = &call.talk;
    let (column, caption) = (r[3] * 1.28, r[3] * 0.19);
    let room = r[3] - caption;
    let shape = t.face.map_or(1.25, |p| p.width() / p.height().max(1.0));
    let h = room.min(column / shape);
    let w = h * shape;
    let (x, y) = (r[0] + (column - w) * 0.5, r[1] + (room - h) * 0.5);
    let area = DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() };
    match t.face {
        Some(p) => draw_texture_ex(p, x, y, macroquad::color::WHITE, area),
        None => {
            let bars = super::received::signal_bars::<9>(t.since);
            let bw = w / bars.len() as f32;
            for (i, b) in bars.iter().enumerate() {
                let bh = h * 0.7 * b;
                draw_rectangle(x + (i as f32 + 0.15) * bw, y + (h - bh) * 0.5, bw * 0.7, bh, ink);
            }
        }
    }
    let edge = Color::new(ink.r, ink.g, ink.b, 0.35);
    macroquad::prelude::draw_rectangle_lines(x, y, w, h, scale * 2.0, edge);
    // The name as large as it fits under the picture.
    let name_width = |size: f32| glyphs::width(t.name, size);
    let size = glyphs::SIZES.iter().rev().map(|s| f32::from(*s));
    let size = size.filter(|s| *s <= caption).find(|s| name_width(*s) <= column).unwrap_or(9.0);
    let left = r[0] + ((column - name_width(size)) * 0.5).max(0.0);
    glyphs::draw_text(t.name, left, r[1] + r[3] - caption + (caption - size) * 0.5 + size * 0.85, size, ink);

    let x = r[0] + column + r[3] * 0.14;
    let space = (r[0] + r[2] - x, r[3]);
    let most = r[3] * 0.34;
    let least = glyphs::snap((11.0 * scale).min(most));
    let (size, lines) = fit(call.words, space, (least, most), &glyphs::SIZES, &glyphs::width);
    let rows = ((r[3] / (size * LINE)) as usize).max(1);
    let pages = lines.len().div_ceil(rows);
    let shown = page(pages, t.since, call.within);
    let count = lines.len().saturating_sub(shown * rows).min(rows);
    let top = r[1] + (r[3] - count as f32 * size * LINE) * 0.5;
    for (k, line) in lines.iter().skip(shown * rows).take(rows).enumerate() {
        glowing(line, x, top + k as f32 * size * LINE, size, ink, scale);
    }
}

/// What is wrong with the craft, in two columns of up to three lines.
fn draw_report(r: [f32; 4], s: &Screen) {
    const ROWS: usize = 3;
    let size = glyphs::snap(r[3] * 0.25);
    for (k, (words, lamp)) in s.report.iter().take(ROWS * 2).enumerate() {
        let color = match lamp {
            Lamp::Ok | Lamp::On => GREEN,
            Lamp::Damaged => Color::new(1.0, 0.72, 0.2, 1.0),
            Lamp::Out => Color::new(1.0, 0.42, 0.34, 1.0),
            Lamp::Destroyed => Color::new(0.72, 0.72, 0.72, 1.0),
        };
        let (x, y) = (r[0] + (k / ROWS) as f32 * r[2] * 0.5, r[1] + (k % ROWS) as f32 * r[3] / ROWS as f32);
        glowing(words, x, y + (r[3] / ROWS as f32 - size) * 0.5, size, color, s.scale);
    }
}

/// The cracks in the glass: a light edge beside a dark one, and splinters that catch the light.
fn draw_cracks(r: [f32; 4], stage: usize, scale: f32) {
    if stage == 0 {
        return;
    }
    let half = r[3] * 0.5;
    let c = Vec2::new(r[0] + r[2] * 0.5, r[1] + half);
    let at = |p: Vec2| c + p * half;
    shatter(
        0x7e1e,
        stage,
        r[2] / r[3],
        |a, b, outwards| {
            let (a, b) = (at(a), at(b));
            let thick = if outwards { 1.3 } else { 0.8 } * scale;
            draw_line(a.x + thick, a.y + thick, b.x + thick, b.y + thick, thick, Color::new(0.0, 0.0, 0.0, 0.35));
            draw_line(a.x, a.y, b.x, b.y, thick, Color::new(0.85, 0.93, 0.95, 0.45));
        },
        |a, b, c| {
            let v = |p: Vec2| vec2(at(p).x, at(p).y);
            draw_triangle(v(a), v(b), v(c), Color::new(0.85, 0.95, 1.0, 0.09));
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character half as wide as it is high, as nearly in the built-in font.
    fn half(s: &str, size: f32) -> f32 {
        s.chars().count() as f32 * size * 0.5
    }

    /// The contrast of two colours as the web's accessibility guideline counts it, 1 to 21.
    fn contrast(a: Color, b: Color) -> f32 {
        let light = |c: Color| {
            let part = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b)
        };
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_speaker_of_the_default_campaign_can_be_read() {
        let config = crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        };
        let content = crate::content::Content::load(&config).unwrap();
        let colors = content.rules.voices.iter().filter_map(|v| v.color);
        let mut seen = 0;
        for [r, g, b] in colors.chain([[0.0, 0.0, 1.0], [0.3, 0.0, 0.0]]) {
            let c = Color::new(r, g, b, 1.0);
            assert!(contrast(letters(c), glass(c)) > 7.0, "{r} {g} {b}: {}", contrast(letters(c), glass(c)));
            seen += 1;
        }
        assert!(seen >= 5, "the factions have colours of their own");
    }

    #[test]
    fn words_wrap_between_words_and_keep_their_order() {
        let width = |s: &str| s.len() as f32;
        assert_eq!(wrap("one two  three four", 9.0, &width), ["one two", "three", "four"]);
        assert_eq!(wrap("one two", 7.0, &width), ["one two"], "just fits");
        assert_eq!(wrap("a incomprehensibly b", 5.0, &width), ["a", "incomprehensibly", "b"]);
        assert!(wrap("  ", 5.0, &width).is_empty());
    }

    #[test]
    fn letters_are_as_large_as_the_words_allow() {
        let sizes = [10, 12, 16, 20];
        let (size, lines) = fit("short", (200.0, 50.0), (10.0, 20.0), &sizes, &half);
        assert_eq!((size, lines.len()), (20.0, 1));
        // 60 letters: at 16 two lines of 25 letters are too few and three too high.
        let words = "aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk llll";
        let (size, lines) = fit(words, (200.0, 50.0), (10.0, 20.0), &sizes, &half);
        assert_eq!((size, lines.len()), (12.0, 2));
        // Far too long: the smallest letters, and pages.
        let long = words.repeat(5);
        let (size, lines) = fit(&long, (200.0, 50.0), (10.0, 20.0), &sizes, &half);
        assert!(size == 10.0 && lines.len() > 4, "{size} {}", lines.len());
    }

    #[test]
    fn all_pages_show_in_time_and_the_last_one_stays() {
        assert_eq!([0.0, 2.9, 3.1, 9.0].map(|t| page(2, t, 6.0)), [0, 0, 1, 1]);
        assert_eq!((page(1, 5.0, 6.0), page(0, 5.0, 6.0)), (0, 0));
    }

    #[test]
    fn interference_comes_and_goes_and_oftener_with_damage() {
        let share = |stage| (0..60_000).filter(|k| bout(f64::from(*k) / 100.0, stage) > 0.0).count() as f32 / 60_000.0;
        assert_eq!(share(0), 0.0);
        let (one, three) = (share(1), share(3));
        assert!((0.04..0.09).contains(&one), "about half a second in eight: {one}");
        assert!(three > one * 2.0 && three < 0.3, "{three}");
        assert!((0..9999).all(|k| bout(f64::from(k) / 9.0, 9) < 0.9));
    }

    #[test]
    fn cracks_stay_on_the_glass_and_grow_with_damage() {
        let count = |hits| {
            let (mut n, mut inside) = (0, true);
            shatter(
                1,
                hits,
                7.0,
                |a, b, _| {
                    n += 1;
                    inside &= [a, b].iter().all(|p| p.x.abs() <= 7.0 && p.y.abs() <= 1.0);
                },
                |_, _, _| {},
            );
            assert!(inside);
            n
        };
        assert_eq!(count(0), 0);
        assert!(count(1) > 30 && count(2) > count(1) && count(3) > count(2));
    }

    #[test]
    fn the_console_rises_into_a_taller_window_only() {
        let design = Vec2::new(1280.0, 720.0);
        assert_eq!(console_tilt(design, 16.0 / 9.0, 74.0), 0.0);
        assert_eq!(console_tilt(design, 21.0 / 9.0, 74.0), 0.0);
        let (three_two, four_three) = (console_tilt(design, 1.5, 74.0), console_tilt(design, 4.0 / 3.0, 74.0));
        assert!(three_two > 0.05 && four_three > three_two);
        assert_eq!(console_tilt(design, 1.0, 74.0), four_three, "no higher than the hoop");
        // What was at the design's top edge is then that much higher.
        let p = tipped(Vec3::new(0.0, 30f32.to_radians().tan(), -1.0), four_three);
        let px = p.y / -p.z * 360.0 / 30f32.to_radians().tan();
        assert!((px - 434.0).abs() < 0.1, "{px}");
    }

    #[test]
    fn a_silent_radio_is_out_of_sight_and_comes_down_for_a_call() {
        let design = Vec2::new(1280.0, 720.0);
        let focal = 360.0 / 30f32.to_radians().tan();
        // What is 84 pixels below the design's top is at the window's top edge, on any window.
        for aspect in [21.0 / 9.0, 16.0 / 9.0, 1.5, 4.0 / 3.0] {
            let p = tipped(Vec3::new(0.3, (360.0 - 84.0) / focal, -1.0), tucked_tilt(design, aspect, 84.0));
            let top = (1280.0 / aspect / 2.0).max(360.0);
            assert!((p.y / -p.z * focal - top).abs() < 0.1, "{aspect}");
        }
        // It takes its time down and up, and stops at both ends.
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-5, "{a} {b}");
        near(slid(0.0, true, 0.1, 0.4), 0.25);
        near(slid(0.9, true, 0.1, 0.4), 1.0);
        near(slid(1.0, false, 0.2, 0.4), 0.5);
        near(slid(0.1, false, 5.0, 0.4), 0.0);
        // Without a time it is there at once; a paused battle leaves it where it is.
        near(slid(0.0, true, 0.0, 0.0), 1.0);
        near(slid(0.3, false, 0.0, 0.4), 0.3);
    }
}
