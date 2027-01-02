//! # Painting the HUD
//!
//! macroquad 2D drawing of what the parent module computes. These functions need a
//! window, so they are verified by the manual test cases (docs site, *Testing → Manual
//! tests*) rather than unit tests; all the decisions they paint are tested in `hud`.

use super::art::{ArtTextures, Pictures};
use super::faults::{self, Fault, Faults};
use super::instruments::{self, gauge_values};
use super::received::{self, Inbox};
use super::trauma::{self, Trauma, Wear};
use super::tv::{self, Call};
use super::{
    gauge_angle, mfd_lines, power_readout, radar_point, status_flags, system_lamps, Lamp, Layout, MessageLog, MfdPage,
};
use crate::content::equipment::PowerRules;
use crate::content::rules::GaugeValue;
use crate::hud::glyphs::{self, draw_text};
use crate::render::camera::SpaceCamera;
use crate::sim::ShieldBalance;
use crate::sim::{ai, ShipId, World};
use glam::{Vec2, Vec3};
use macroquad::prelude::*;
use std::collections::HashMap;

/// Everything the HUD needs that is not in the world.
#[derive(Clone, Copy)]
pub struct HudFrame<'a> {
    pub world: &'a World,
    pub player: ShipId,
    pub camera: &'a SpaceCamera,
    pub layout: Layout,
    pub instruments: &'a HashMap<String, [f32; 4]>,
    pub mfd: MfdPage,
    pub nav: Option<(&'a str, Vec3)>,
    pub messages: &'a MessageLog,
    /// What was received on the radio.
    pub received: &'a Inbox,
    /// Who is talking: shown on the MFD in place of its page.
    pub talk: Option<Talk<'a>>,
    /// Messages show on the radio's screen (`flight.messages.tv`), and this is the one: the
    /// `message` instrument then has only the notices of the instruments.
    pub tv: bool,
    pub call: Option<Call<'a>>,
    pub now: f64,
    /// Glass instruments (no cockpit art): draw scope rings and gauge dials.
    pub glass: bool,
    /// Draw a dark panel behind each instrument (the plain glass HUD; a 3D cockpit's
    /// bezels already frame its instruments).
    pub backdrops: bool,
    /// Draw target brackets and the reticle (only when looking forward).
    pub forward_view: bool,
    /// Instruments drawn elsewhere (in perspective on a 3D cockpit): skipped here.
    pub anchored: &'a std::collections::HashSet<String>,
    /// Text size limit multiplier (instrument textures are drawn larger than the screen).
    pub text_scale: f32,
    /// Where the cockpit art paints the ship status display's rings (pack data).
    pub ship_status: crate::content::rules::ShipStatusLook,
    /// The craft picture in the middle of the ship status display: a texture and, when
    /// the picture is a region of it (the cockpit art's own craft, `craft_art`), that
    /// region in texture pixels. `None` draws the engine's simple outline.
    pub craft_image: Option<(&'a Texture2D, Option<Rect>)>,
    /// The cockpit's instrument pictures; `None`: every instrument is drawn.
    pub art: Option<&'a ArtTextures>,
    /// What `gauge1`–`gauge4` show.
    pub gauges: [GaugeValue; 4],
    /// Panels the cockpit does not want (`hide:`).
    pub hide: &'a [String],
    /// The cockpit's centre screen shows the target as a picture, not as text lines.
    pub screen_picture: bool,
    /// The 3D picture of the current target, drawn off screen for this frame.
    pub target_picture: Option<&'a Texture2D>,
    /// What hits do to the instruments; `None` on the plain glass HUD outside the cockpit.
    pub harm: Option<Harm<'a>>,
}

/// What the instruments suffer: a hit that is being felt, and the state of the hull.
#[derive(Clone, Copy)]
pub struct Harm<'a> {
    pub trauma: &'a Trauma,
    /// The cockpit's `breaks:`.
    pub breaks: &'a HashMap<String, Vec<f32>>,
    /// What struck systems have done to the instruments (`flight.cockpit_faults`).
    pub faults: &'a Faults,
    pub noise: &'a Texture2D,
}

/// Somebody talking on the radio, for the MFD (or the panel that stands in for it).
#[derive(Clone, Copy)]
pub struct Talk<'a> {
    /// The speaker's picture at this moment; `None` draws a signal graphic.
    pub face: Option<&'a Texture2D>,
    /// Grey noise to lay over it: the static of a bad connection.
    pub noise: &'a Texture2D,
    /// The colour of the speaker's messages, if they have one of their own.
    pub color: Option<Color>,
    pub name: &'a str,
    /// Seconds since the picture came up, and until it goes.
    pub since: f32,
    pub left: f32,
}

fn col(c: [f32; 4]) -> Color {
    Color::new(c[0], c[1], c[2], c[3])
}

const HUD_GREEN: Color = Color::new(0.35, 1.0, 0.45, 0.9);
const HUD_DIM: Color = Color::new(0.35, 1.0, 0.45, 0.35);
/// Instrument labels: dimmer than readings, bright enough to read.
const HUD_LABEL: Color = Color::new(0.35, 1.0, 0.45, 0.75);

/// Smallest text an instrument draws, in screen pixels: fitted text never shrinks
/// below this (it is clipped instead), or it would be unreadable.
const MIN_TEXT: f32 = 14.0;

/// `size` raised to the legible minimum (scaled for instrument textures).
fn legible(size: f32, f: &HudFrame) -> f32 {
    size.max(MIN_TEXT * f.text_scale)
}

/// `s` shortened (ending in "..") so it fits `w` pixels at `size`.
fn clip(s: &str, size: f32, w: f32) -> String {
    if width_per_px(s) * size <= w {
        return s.to_string();
    }
    let mut out: String = s.to_string();
    while !out.is_empty() && width_per_px(&format!("{out}..")) * size > w {
        out.pop();
    }
    format!("{out}..")
}

/// Draws text with its top-left at `(x, y)` at about `size` pixels: the size is
/// snapped down to the glyph-cache ladder (see [`super::glyphs`]).
fn text(s: &str, x: f32, y: f32, size: f32, color: Color) {
    let size = super::glyphs::snap(size);
    draw_text(s, x, y + size * 0.8, size, color);
}

/// Width of `s` per pixel of font size (text width scales linearly with size, so one
/// measurement at a reference size gives every size).
fn width_per_px(s: &str) -> f32 {
    glyphs::width(s, 64.0) / 64.0
}

/// The largest font size, at most `max`, at which `rows` lines (the widest being the
/// longest of `lines`) fit a `w` × `h` box with a little padding.
fn fit_size<S: AsRef<str>>(lines: &[S], rows: usize, w: f32, h: f32, max: f32) -> f32 {
    let widest = lines.iter().map(|l| width_per_px(l.as_ref())).fold(0.0f32, f32::max);
    let by_h = h * 0.92 / (rows.max(1) as f32 * 1.12);
    let by_w = if widest > 0.0 { w * 0.92 / widest } else { max };
    by_h.min(by_w).min(max).max(5.0)
}

/// Draws all instruments.
pub fn draw_instruments(f: &HudFrame) {
    let Some(me) = f.world.get(f.player) else { return };
    let skip = |name: &str| f.anchored.contains(name);
    let get = |name: &str| f.instruments.get(name).filter(|_| !skip(name)).map(|r| f.layout.rect(*r));
    if f.backdrops {
        for (name, r) in f.instruments.iter().filter(|(n, _)| !skip(n)) {
            let r = f.layout.rect(*r);
            let _ = name;
            draw_rectangle(r[0], r[1], r[2], r[3], Color::new(0.0, 0.05, 0.0, 0.45));
        }
    }
    for name in INSTRUMENTS {
        if matches!(name, "power" | "systems") || f.hide.iter().any(|h| h == name) {
            continue; // placed below, with a fallback
        }
        if let Some(r) = get(name) {
            // The top bar of a cockpit without painted art needs a backing of its own.
            if f.glass && !f.backdrops && matches!(name, "enemy_lock" | "missile" | "beam" | "beam_charge" | "link") {
                draw_rectangle(r[0], r[1], r[2], r[3], Color::new(0.0, 0.05, 0.0, 0.55));
            }
            draw_instrument(f, me, name, r);
        }
    }
    draw_message_rows(f);
    // Throttle and status line: in the cockpit's `status` rectangle (drawn with the
    // instruments above), else plain screen text at the top left.
    // Hidden (`hide: [status]`), it still shows the flags no instrument carries.
    let brief = f.hide.iter().any(|h| h == "status");
    if get("status").is_none() && !skip("status") {
        let status = if brief { status_flags(me).join("  ") } else { status_line(f, me) };
        // Sized by the window, not the cockpit's design space: it is plain screen text.
        let size = (screen_height() * 0.022).clamp(13.0, 26.0);
        text(&status, f.layout.offset.x + 8.0, (40.0 * f.layout.scale).max(size * 1.5), size, HUD_GREEN);
    }

    // Power and systems: in the cockpit's own rectangles, or a corner panel.
    // A cockpit without these rectangles gets small panels in the top-right corner of
    // its design space, below where cockpit art usually has its message bar.
    let corner = |top: f32, h: f32| {
        let d = f.layout.design;
        f.layout.rect([d.x - d.x * 0.125, d.y * 0.09 + top, d.x * 0.115, h])
    };
    let d = f.layout.design;
    for (name, fallback) in [("power", corner(0.0, d.y * 0.1)), ("systems", corner(d.y * 0.11, d.y * 0.14))] {
        if skip(name) || f.hide.iter().any(|h| h == name) {
            continue;
        }
        let r = get(name).unwrap_or(fallback);
        if !f.glass && get(name).is_none() {
            draw_rectangle(r[0], r[1], r[2], r[3], Color::new(0.0, 0.05, 0.0, 0.55));
        }
        draw_instrument(f, me, name, r);
    }
}

/// Every instrument the HUD knows how to draw.
pub const INSTRUMENTS: [&str; 28] = [
    "radar_front",
    "radar_rear",
    "gauge1",
    "gauge2",
    "gauge3",
    "gauge4",
    "mfd",
    "message",
    "power",
    "systems",
    "status",
    "ship_status",
    "speed",
    "enemy_lock",
    "missile",
    "beam",
    "link",
    "beam_charge",
    "comms",
    "jammer",
    "lock_warning",
    "burn",
    "incoming",
    "guns",
    // Small lamps of the painted dashboard. The engine draws nothing there until one breaks.
    "lamp1",
    "lamp2",
    "lamp3",
    "lamp4",
];

/// A strip (much wider than tall) gets the one-line form of an instrument.
fn is_strip(r: [f32; 4]) -> bool {
    r[2] > r[3] * 5.0
}

/// One line of text fitted to a strip: as large as the strip allows, clipped if long.
fn strip_text(f: &HudFrame, r: [f32; 4], s: &str, color: Color) {
    let size = legible(fit_size(&[s], 1, f32::INFINITY, r[3], 22.0 * f.text_scale), f).min(r[3] * 1.1);
    let pad = size * 0.3;
    text(&clip(s, size, r[2] - pad * 2.0), r[0] + pad, r[1] + (r[3] - size) * 0.5, size, color);
}

/// Message text: brighter than instrument green, readable on lit display bands.
const HUD_BRIGHT: Color = Color::new(0.95, 1.0, 0.95, 1.0);

/// The throttle and status line: throttle, speed, and the drive and system flags. What has a
/// lamp of its own in this cockpit is not said here again.
fn status_line(f: &HudFrame, me: &crate::sim::Ship) -> String {
    let (world, lamp) = (f.world, |name: &str| f.instruments.contains_key(name));
    let v = me.body_velocity();
    // (Adding zero turns the "-0" of a craft that hardly moves into "0".)
    let mut status = format!("THR {:>3.0}%  {:>4.0} m/s", me.throttle * 100.0, v.z.round() + 0.0);
    // Simple physics let no craft drift, so there is nothing to tell.
    if !me.simple_physics {
        status += "  ";
        status += &drift_text(v);
    }
    if me.reverse {
        status += "  REV";
    }
    if me.afterburning && !lamp("burn") {
        status += "  BURN";
    }
    if me.braking {
        status += "  BRAKE";
    }
    if let Some(h) = me.speed_hold {
        status += &format!("  HOLD {h:.0}");
    }
    // Over a ground (atmospheric battles): altitude above it and vertical speed.
    if let Some(alt) = altitude(world, me) {
        status += &format!("  ALT {alt:>4.0}  VS {:+.0}", me.velocity.y);
    }
    for flag in status_flags(me).into_iter().filter(|flag| flag != "ECM" || !lamp("jammer")) {
        status += "  ";
        status += &flag;
    }
    status
}

/// Height above the ground in an atmospheric battle (`None` in space).
pub fn altitude(world: &crate::sim::World, me: &crate::sim::Ship) -> Option<f32> {
    world.ground_height(me.position.x, me.position.z).map(|h| me.position.y - h)
}

/// The artificial horizon's pitch ladder: for each of the given pitch angles (degrees,
/// 0 = the horizon), the world-space direction of the ladder rung's centre, straight
/// ahead of the camera in its compass direction.
pub fn ladder_directions(camera_forward: Vec3, angles: &[f32]) -> Vec<(f32, Vec3)> {
    let flat = Vec3::new(camera_forward.x, 0.0, camera_forward.z).normalize_or(Vec3::NEG_Z);
    angles.iter().map(|&a| (a, (flat * a.to_radians().cos() + Vec3::Y * a.to_radians().sin()).normalize())).collect()
}

/// Sideways (X, + right) and vertical (Y, + up) drift in whole m/s, signed: "X+45 Y-12".
fn drift_text(body_velocity: Vec3) -> String {
    format!("X{:+.0} Y{:+.0}", body_velocity.x, body_velocity.y)
}

/// Draws one instrument into the rectangle `r` (pixels of whatever is being drawn to:
/// the screen, or an instrument texture for a 3D cockpit), with what hits have done to it.
pub fn draw_instrument(f: &HudFrame, me: &crate::sim::Ship, name: &str, r: [f32; 4]) {
    let Some(harm) = &f.harm else { return draw_reading(f, me, name, r) };
    let rules = &f.world.rules;
    let hull = me.hull / rules.ship(me.class).hull.max(1.0);
    let wear = harm.breaks.get(name).map(|steps| Wear::at(hull, steps)).unwrap_or_default();
    if name == "comms" {
        // It cracks, but it never goes dark: what is said can always be read.
        return draw_comms(f, me, r, wear.stage, harm.trauma.interference(&rules.flight.hits));
    }
    let px = f.instruments.get(name).map_or(f.layout.scale, |d| r[2] / d[2].max(1.0));
    if let Some(fault) = harm.faults.of(name) {
        return draw_fault(f, me, name, fault, r, px);
    }
    let broken = f.art.and_then(|a| a.broken.get(name));
    if !wear.dead() {
        draw_reading(f, me, name, r);
    }
    let round = is_round(name);
    // Interference while a hit is felt, on whatever shows a picture and still works. A damaged
    // screen has a little of it all the time.
    let screen = matches!(name, "radar_front" | "radar_rear" | "mfd" | "ship_status");
    if screen && !wear.dead() {
        let bad = harm.trauma.interference(&rules.flight.hits).max(if wear.stage > 0 { 0.12 } else { 0.0 });
        let sweep = f.art.and_then(|a| a.noise.as_ref()).filter(|_| name.starts_with("radar"));
        match sweep {
            Some(s) if bad > 0.15 => s.draw(instruments::sweep_frame(f.now, s.rate, s.frames.len()), centre_of(r), px),
            Some(_) => {}
            None => draw_static(harm.noise, r, round, bad, f.now),
        }
    }
    match (wear.stage, broken) {
        (0, _) => {}
        // One picture per step; with fewer pictures the last ones are left out.
        (n, Some(p)) => p.draw(n - 1, centre_of(r), px),
        (_, None) => draw_cracks(name, r, round, wear, f.text_scale, f.now),
    }
}

/// The radio's screen (`comms`) in a cockpit: whoever speaks, or what is wrong with the craft.
fn draw_comms(f: &HudFrame, me: &crate::sim::Ship, r: [f32; 4], stage: usize, hit: f32) {
    let report = if f.call.is_none() { tv::craft_report(f.world, me) } else { Vec::new() };
    let screen = tv::Screen {
        call: f.call,
        report: &report,
        stage,
        // A hit throws the picture about, but the words stay readable.
        bad: tv::bout(f.now, stage).max(hit * 0.8),
        // On a curved glass the picture ends short of the texture's edge.
        margin: if f.text_scale > 1.0 { 2.0 } else { 0.0 },
        scale: f.text_scale,
        now: f.now,
    };
    let noise = f.harm.map(|h| h.noise);
    tv::draw(r, &screen, &|r, bad| noise.into_iter().for_each(|n| draw_static(n, r, false, bad, f.now)));
}

/// The radio's screen as a flat panel, in views without a cockpit: only while somebody speaks.
pub fn draw_comms_panel(r: [f32; 4], call: Call, now: f64) {
    let screen = tv::Screen { call: Some(call), report: &[], stage: 0, bad: 0.0, margin: 0.0, scale: 1.0, now };
    tv::draw(r, &screen, &|r, bad| draw_static(call.talk.noise, r, false, bad, now));
    draw_rectangle_lines(r[0], r[1], r[2], r[3], 2.0, Color::new(0.6, 0.62, 0.66, 0.9));
}

/// Whether an instrument is round (as far as cracks and static go).
fn is_round(name: &str) -> bool {
    matches!(name, "radar_front" | "radar_rear" | "speed" | "ship_status")
        || name.starts_with("gauge")
        || name.starts_with("lamp")
}

/// An instrument that fails or is broken because a system was struck. With pictures it looks as
/// the pack says; without, the engine draws interference and cracks.
fn draw_fault(f: &HudFrame, me: &crate::sim::Ship, name: &str, fault: Fault, r: [f32; 4], px: f32) {
    let Some(harm) = &f.harm else { return };
    let on = f.instruments.get(name).copied().unwrap_or(r);
    let round = is_round(name);
    if let Some(since) = fault.smashed {
        match f.art.and_then(|a| a.smashed.get(name)) {
            Some(p) => {
                let past = (f.now - since) as f32;
                p.draw_over(faults::smashed_frame(p.frames.len(), p.random, fault.pick, p.rate, past), on, r, px)
            }
            None => draw_cracks(name, r, round, Wear { stage: 1, stages: 1 }, f.text_scale, f.now),
        }
        return;
    }
    let noise = f.art.and_then(|a| a.failing.get(name));
    match name {
        // The page comes through now and then.
        "mfd" => match (harm.faults.noise_step(), noise) {
            (None, _) => draw_reading(f, me, name, r),
            (Some(k), Some(p)) => p.draw_over(k, on, r, px),
            (Some(_), None) => draw_static(harm.noise, r, round, 1.0, f.now),
        },
        // Needles that have lost their reading.
        "gauge1" | "gauge2" | "gauge3" | "gauge4" => {
            let at = faults::lost_needle(fault.pick, f.now);
            match f.art.and_then(|a| a.gauges.as_ref()) {
                Some(dial) => dial.draw(instruments::level_frame(at, dial.frames.len()), centre_of(r), px),
                None => draw_needle(r, at),
            }
        }
        "speed" => {
            let at = faults::lost_needle(fault.pick, f.now);
            match f.art.and_then(|a| a.speed.as_ref()) {
                Some(dial) => dial.draw(instruments::level_frame(at, dial.frames.len()), centre_of(r), px),
                None => draw_needle(r, at),
            }
            let [fx, fy] = f.art.and_then(|a| a.speed_number_at).unwrap_or([0.5, 0.72]);
            let size = legible(r[3] * 0.22, f);
            text("-", r[0] + r[2] * fx - width_per_px("-") * size * 0.5, r[1] + r[3] * fy - size * 0.5, size, YELLOW);
        }
        // All five parts read as if there were nothing left.
        "ship_status" => match f.art.filter(|a| a.has_shields()) {
            Some(a) => {
                for p in [&a.shields_fore, &a.shields_aft, &a.armor_fore, &a.armor_aft, &a.hull].into_iter().flatten() {
                    draw_condition(p, 0.0, centre_of(r), px);
                }
            }
            None => draw_static(harm.noise, r, round, 0.8, f.now),
        },
        "radar_front" | "radar_rear" => match noise {
            Some(p) => p.draw_over(instruments::sweep_frame(f.now, p.rate, p.frames.len()), on, r, px),
            None => draw_static(harm.noise, r, round, 0.9, f.now),
        },
        // A failing lamp looks no different.
        n if n.starts_with("lamp") => {}
        _ => draw_reading(f, me, name, r),
    }
}

/// A bare needle at `at` (0 to 1), for dials without pictures.
fn draw_needle(r: [f32; 4], at: f32) {
    let (c, radius, a) = (centre_of(r), r[2].min(r[3]) * 0.45, gauge_angle(at));
    draw_line(c.x, c.y, c.x + a.cos() * radius, c.y + a.sin() * radius, (radius * 0.05).max(2.0), HUD_GREEN);
}

/// How far from the middle of a rectangle of half width 1 a round instrument reaches at height
/// `y` (-1 to 1): the half chord of a circle.
fn half_chord(y: f32) -> f32 {
    (1.0 - y * y).max(0.0).sqrt()
}

/// Bad reception over an instrument: rows of grey noise that come and go. `bad` is 0 to 1.
fn draw_static(noise: &Texture2D, r: [f32; 4], round: bool, bad: f32, now: f64) {
    const ROWS: u32 = 24;
    if bad <= 0.01 {
        return;
    }
    let beat = (now * 18.0) as u32;
    let h = r[3] / ROWS as f32;
    for i in 0..ROWS {
        // The same small hash as in `draw_talk`: a new throw for every row and beat.
        let dice = (beat.wrapping_mul(31).wrapping_add(i)).wrapping_mul(2_654_435_761) >> 8;
        let throw = (dice % 1000) as f32 / 1000.0;
        if throw > bad {
            continue;
        }
        let half = if round { half_chord((i as f32 + 0.5) / ROWS as f32 * 2.0 - 1.0) } else { 1.0 };
        let w = r[2] * half;
        let piece = Rect::new((dice % 79) as f32, (dice / 79 % 113) as f32, noise.width() * 0.5 * half.max(0.05), 2.0);
        let params = DrawTextureParams { dest_size: Some(vec2(w, h)), source: Some(piece), ..Default::default() };
        let light = Color::new(0.8, 1.0, 0.85, 0.35 + 0.6 * bad);
        draw_texture_ex(noise, r[0] + (r[2] - w) * 0.5, r[1] + i as f32 * h, light, params);
    }
}

/// The glass of an instrument as it breaks: more cracks with every step; at the last one it is
/// dark, and something behind it sparks now and then.
fn draw_cracks(name: &str, r: [f32; 4], round: bool, wear: Wear, scale: f32, now: f64) {
    let seed = name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    let (c, half) = (centre_of(r), Vec2::new(r[2], r[3]) * 0.5);
    let radius = half.min_element();
    if wear.dead() {
        let dark = Color::new(0.01, 0.015, 0.012, 0.93);
        if round {
            draw_circle(c.x, c.y, radius, dark);
        } else {
            draw_rectangle(r[0], r[1], r[2], r[3], dark);
        }
    }
    let place = |p: Vec2| {
        if round {
            c + p.clamp_length_max(1.0) * radius
        } else {
            c + p.clamp(Vec2::NEG_ONE, Vec2::ONE) * half
        }
    };
    let lines = if wear.dead() { 11 } else { 3 + 3 * wear.stage as u32 };
    let thick = (radius * 0.018).max(scale);
    for n in 0..lines {
        let points = trauma::crack(seed, n).map(place);
        for (a, b) in points.iter().zip(&points[1..]) {
            // A dark line beside a light one: an edge of glass that catches the light.
            draw_line(a.x + thick, a.y + thick, b.x + thick, b.y + thick, thick, Color::new(0.0, 0.0, 0.0, 0.6));
            draw_line(a.x, a.y, b.x, b.y, thick, Color::new(0.78, 0.9, 0.86, 0.6));
        }
    }
    // A short spark about once in two seconds, each instrument in its own time.
    let clock = now as f32 * 0.5 + (seed % 97) as f32 / 97.0;
    if wear.dead() && clock.fract() < 0.06 {
        let at = place(trauma::crack(seed, clock as u32 % 11)[2]);
        draw_circle(at.x, at.y, radius * 0.16, Color::new(1.0, 0.7, 0.25, 0.35));
        draw_circle(at.x, at.y, radius * 0.06, Color::new(1.0, 0.95, 0.75, 0.95));
    }
}

/// The light of a hit along the window's edges, brightest on the side it came from: blue where
/// the shields took it, red where they did not.
pub fn draw_flash(t: &Trauma, strength: f32, screen: Vec2) {
    let Some(flash) = t.flash().filter(|_| strength > 0.0) else { return };
    let [r, g, b] = if flash.shield { [0.35, 0.65, 1.0] } else { [1.0, 0.25, 0.1] };
    let s = flash.side;
    // From ahead or astern no side stands out: all of them light up a little.
    let all = (1.0 - s.length()).clamp(0.0, 1.0) * 0.6;
    let light = |towards: f32| Color::new(r, g, b, (towards.max(0.0) + all).min(1.0) * flash.light * strength);
    let (w, h) = (screen.x, screen.y);
    let (dx, dy) = (w * 0.16, h * 0.2);
    // Each edge is a strip that fades towards the middle: two corners lit, two clear.
    let strips = [
        ([[0.0, 0.0], [0.0, h], [dx, h], [dx, 0.0]], light(-s.x)),
        ([[w, 0.0], [w, h], [w - dx, h], [w - dx, 0.0]], light(s.x)),
        ([[0.0, 0.0], [w, 0.0], [w, dy], [0.0, dy]], light(s.y)),
        ([[0.0, h], [w, h], [w, h - dy], [0.0, h - dy]], light(-s.y)),
    ];
    for (corners, lit) in strips {
        let clear = Color::new(r, g, b, 0.0);
        let vertex = |i: usize| {
            let [x, y] = corners[i];
            macroquad::models::Vertex::new(x, y, 0.0, 0.0, 0.0, if i < 2 { lit } else { clear })
        };
        let vertices = (0..4).map(vertex).collect();
        draw_mesh(&macroquad::models::Mesh { vertices, indices: vec![0, 1, 2, 0, 2, 3], texture: None });
    }
}

/// Draws the reading of one instrument that works.
fn draw_reading(f: &HudFrame, me: &crate::sim::Ship, name: &str, r: [f32; 4]) {
    let rules = &f.world.rules;
    // Screen pixels per design pixel here: how large pictures are drawn. It comes from the
    // rectangle itself, so it is right on the screen and on a 3D cockpit's texture alike.
    let px = f.instruments.get(name).map_or(f.layout.scale, |d| r[2] / d[2].max(1.0));
    let centre = Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
    match name {
        "radar_front" | "radar_rear" => {
            let front = name == "radar_front";
            let c = Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
            let radius = r[2].min(r[3]) * 0.5;
            let sweep = f.art.and_then(|a| if front { a.radar_front.as_ref() } else { a.radar_rear.as_ref() });
            if let Some(s) = sweep {
                s.draw(instruments::sweep_frame(f.now, s.rate, s.frames.len()), c, px);
            }
            // Shield ring: the front scope shows the fore shield, the rear scope the aft,
            // as a coloured ring just inside the scope's edge. A cockpit with a picture for
            // the scope and a shield display of its own does without it, as the original.
            let p = power_readout(&f.world.rules, me);
            let blink = (f.now * 4.0) as i64 % 2 == 0;
            let shown_elsewhere = sweep.is_some() && f.instruments.contains_key("ship_status");
            let ring = shield_ring_color(if front { p.fore } else { p.aft }, blink);
            if let Some(ring) = ring.filter(|_| !shown_elsewhere) {
                let thick = (radius * 0.07).max(1.5 * f.text_scale);
                draw_circle_lines(c.x, c.y, radius - thick * 0.5, thick, ring);
            }
            // Cockpit art has its own scope rings; the engine adds rings only on the
            // plain glass HUD, so they never sit slightly off the painted ones.
            if f.glass {
                draw_circle_lines(c.x, c.y, radius, f.text_scale, HUD_DIM);
                draw_circle_lines(c.x, c.y, radius * 0.5, f.text_scale, HUD_DIM);
            }
            let blip = (radius * rules.flight.radar_blip).max(1.0 * f.text_scale);
            // Two rounds: stations and what is mounted on them first, craft on top, so that a
            // fighter in front of an outpost is not lost among its modules.
            for (craft, id) in
                [false, true].into_iter().flat_map(|c| f.world.live_ids().into_iter().map(move |i| (c, i)))
            {
                if id == f.player {
                    continue;
                }
                let s = &f.world.ships[id.index as usize];
                let fixed = s.mount.is_some() || rules.ship(s.class).kind.is_static();
                if fixed == craft || !crate::sim::systems::on_radar(f.world, me, s) {
                    continue;
                }
                let local = me.rotation.inverse() * (s.position - me.position);
                if let Some(p) = radar_point(local, front) {
                    let at = c + p * radius * 0.92;
                    let color = col(super::contact_color(rules, me.faction, s));
                    let size = match (s.mount.is_some(), fixed) {
                        (true, _) => blip * 0.7,
                        (false, true) => blip * 1.7,
                        _ => blip,
                    };
                    draw_rectangle(at.x - size, at.y - size, size * 2.0, size * 2.0, color);
                    // An objective to protect also gets a ring, so it reads without colour.
                    if s.protected_by == Some(me.faction) {
                        draw_circle_lines(at.x, at.y, size * 2.6, f.text_scale.max(1.0), color);
                    }
                    if Some(id) == me.target {
                        let b = size * 2.2;
                        draw_rectangle_lines(at.x - b, at.y - b, b * 2.0, b * 2.0, f.text_scale, WHITE);
                    }
                }
            }
            // What the mission turns on has two rings in its own colour, the outer one pulsing, so
            // that it is noticed when it arrives. Beyond the radar's range they stand alone.
            for id in crate::sim::targeting::priorities(f.world, f.player) {
                let s = &f.world.ships[id.index as usize];
                let Some(p) = radar_point(me.rotation.inverse() * (s.position - me.position), front) else { continue };
                let at = c + p * radius * 0.92;
                let size = if rules.ship(s.class).kind.is_static() { blip * 1.7 } else { blip };
                let color = col(super::contact_color(rules, me.faction, s));
                let thick = f.text_scale.max(1.0);
                draw_circle_lines(at.x, at.y, size * 2.6, thick, color);
                let pulse = (f.now * 1.5).fract() as f32;
                let outer = size * (2.6 + 2.6 * pulse);
                draw_circle_lines(at.x, at.y, outer, thick, Color::new(color.r, color.g, color.b, 1.0 - pulse * 0.8));
            }
            // The ways out: a spiral round a dot, whatever the radar's range.
            for j in &f.world.jump_points {
                let [jr, jg, jb] = f.world.jump_rules().map_or([1.0; 3], |r| r.color);
                let Some(p) = radar_point(me.rotation.inverse() * (j.at - me.position), front) else { continue };
                let (at, mut color) = (c + p * radius * 0.92, Color::new(jr, jg, jb, 1.0));
                // Somebody is about to come out of it: it flashes, in a ring that closes in.
                if j.open() {
                    let beat = (f.now * 2.0).fract() as f32; // twice a second, no faster
                    if beat < 0.5 {
                        color = WHITE;
                    }
                    let ring = (radius * 0.13).max(blip * 4.0) * (2.2 - beat);
                    draw_circle_lines(at.x, at.y, ring, f.text_scale.max(1.0) * 1.3, color);
                }
                draw_circle(at.x, at.y, (blip * 0.8).max(1.0), color);
                let arm = super::spiral((radius * 0.13).max(blip * 4.0), f.now as f32);
                for (a, b) in arm.iter().zip(&arm[1..]) {
                    draw_line(at.x + a.x, at.y + a.y, at.x + b.x, at.y + b.y, f.text_scale.max(1.0) * 1.3, color);
                }
            }
            // The marked craft has cross-hairs, where the target has a box, so that both can be
            // told apart, even on one craft. They show it beyond the radar's range too.
            let marked = crate::sim::targeting::marked(f.world, f.player).map(|id| &f.world.ships[id.index as usize]);
            if let Some((s, p)) =
                marked.and_then(|s| Some((s, radar_point(me.rotation.inverse() * (s.position - me.position), front)?)))
            {
                let at = c + p * radius * 0.92;
                let size = if rules.ship(s.class).kind.is_static() { blip * 1.7 } else { blip };
                cross_hairs(at, size * 1.3, (radius * 0.16).max(size * 3.2), f.text_scale.max(1.0), marked_color(f));
            }
            if instruments::sensors_work(me) {
                let [mr, mg, mb] = rules.flight.radar_colors.missile;
                for m in &f.world.missiles {
                    let offset = m.position - me.position;
                    if offset.length() > rules.flight.radar_range {
                        continue;
                    }
                    if let Some(p) = radar_point(me.rotation.inverse() * offset, front) {
                        let at = c + p * radius * 0.92;
                        let s = blip * 0.7;
                        draw_rectangle(at.x - s, at.y - s, s * 2.0, s * 2.0, Color::new(mr, mg, mb, 1.0));
                    }
                }
            }
            if f.glass {
                text(if front { "F" } else { "R" }, r[0], r[1], (r[3] * 0.12).min(14.0 * f.text_scale), HUD_DIM);
            }
        }
        "gauge1" | "gauge2" | "gauge3" | "gauge4" => {
            let k = name.as_bytes()[5] as usize - b'1' as usize;
            // A hit makes the needle jump.
            let jump = f.harm.map_or(0.0, |h| h.trauma.jump(&rules.flight.hits, k, f.now as f32));
            let v = (gauge_values(rules, me, f.gauges)[k] + jump).clamp(0.0, 1.0);
            if let Some(dial) = f.art.and_then(|a| a.gauges.as_ref()) {
                dial.draw(instruments::level_frame(v, dial.frames.len()), centre, px);
                return;
            }
            let label = instruments::gauge_label(f.gauges[k]);
            let c = centre;
            let radius = r[2].min(r[3]) * 0.45;
            let warns = matches!(f.gauges[k], GaugeValue::Energy | GaugeValue::Shields | GaugeValue::Hull);
            let color = if v < 0.25 && warns { RED } else { HUD_GREEN };
            let a = gauge_angle(v);
            let thick = (radius * 0.05).max(2.0);
            draw_line(c.x, c.y, c.x + a.cos() * radius, c.y + a.sin() * radius, thick, color);
            draw_circle(c.x, c.y, thick * 0.8, color);
            if f.glass {
                draw_circle_lines(c.x, c.y, radius, f.text_scale, HUD_DIM);
            }
            // The label goes on every drawn dial (there is no printed dial face).
            let size = legible(fit_size(&[label], 1, radius * 1.3, radius * 0.6, 24.0 * f.text_scale), f);
            let w = width_per_px(label) * size;
            text(label, c.x - w * 0.5, c.y + radius * 0.35, size, HUD_LABEL);
        }
        "speed" => draw_speed(f, me, r, px),
        "enemy_lock" => draw_left_slot(f, me, r, px),
        "missile" => {
            if let Some(label) = instruments::missile_label(rules, me) {
                strip_text(f, r, &label, HUD_GREEN);
            }
        }
        "beam" => draw_beam(f, me, r, px),
        "link" => draw_link(f, me, r, px),
        "beam_charge" => draw_beam_charge(f, me, r, px),
        "mfd" => draw_mfd(f, me, r, px),
        "message" => {
            draw_message_row(f, 0, r);
        }
        "power" => draw_power(f, me, r),
        "systems" => draw_systems(f, me, r),
        "status" => strip_text(f, r, &status_line(f, me), HUD_GREEN),
        "ship_status" => draw_ship_status(f, me, r),
        "comms" => draw_comms(f, me, r, 0, 0.0),
        "jammer" | "lock_warning" | "burn" => draw_named_lamp(f, name, r),
        "guns" => draw_guns(rules, me, r),
        "incoming" => draw_incoming(instruments::incoming_missile(f.world, f.player), f.now, r),
        _ => {}
    }
}

/// What shows in row `k` of the message display: a received message, or in the first free row
/// the newest notice of the instruments. With it, since when, and whether it was received.
fn message_row<'a>(f: &HudFrame<'a>, k: usize) -> Option<(&'a str, f64, bool)> {
    let flight = &f.world.rules.flight;
    if f.tv {
        let notice = f.messages.notice(f.now).filter(|_| k == 0);
        return notice.map(|(words, since)| (words, since, false));
    }
    if let Some((words, since)) = f.received.row(k) {
        return Some((words, since, true));
    }
    let waits = flight.calls_first && f.received.showing();
    if waits || f.received.free_row(&flight.messages) != Some(k) {
        return None;
    }
    f.messages.notice(f.now).map(|(words, since)| (words, since, false))
}

/// The colour of a voice set's messages (`voices.<id>.color`), if it has one of its own.
fn voice_color(world: &crate::sim::World, speaker: Option<usize>) -> Option<Color> {
    let [r, g, b] = world.rules.voices.get(speaker?)?.color?;
    Some(tv::letters(Color::new(r, g, b, 1.0)))
}

/// Row `k` of the message display in rectangle `r`. Words too long for it move past, so that
/// all of them can be read while they show.
fn draw_message_row(f: &HudFrame, k: usize, r: [f32; 4]) {
    let Some((words, since, received)) = message_row(f, k) else { return };
    let size = legible(fit_size(&[words], 1, r[2], r[3], 20.0 * f.text_scale), f).min(r[3] * 1.1);
    let size = glyphs::snap(size);
    let color = match received {
        true => voice_color(f.world, f.received.row_speaker(k)).unwrap_or(HUD_BRIGHT),
        false => HUD_GREEN,
    };
    let excess = glyphs::width(words, size) - r[2];
    let y = r[1] + (r[3] - size) * 0.5;
    if excess <= 0.0 {
        text(words, r[0] - excess * 0.5, y, size, color);
        return;
    }
    let rules = &f.world.rules.flight.messages;
    let time = if received { rules.text } else { super::NOTICE_TIME as f32 };
    let moved = received::scrolled(excess, (f.now - since) as f32, size * rules.log.scroll, rules.log.pause, time);
    let draw = || text(words, r[0] - moved, y, size, color);
    if f.text_scale > 1.0 {
        draw(); // the row is a texture of its own, which ends where the row does
    } else {
        crate::render::clipped([r[0], r[1] - size * 0.2, r[2], r[3] + size * 0.4], draw);
    }
}

/// The rows of the message display after the first, which is the `message` instrument itself:
/// beside it on the side where the window's middle is, over the view.
fn draw_message_rows(f: &HudFrame) {
    let shown = |name: &str| !f.hide.iter().any(|h| h == name);
    let Some(first) = f.instruments.get("message").filter(|_| shown("message")) else { return };
    let down = first[1] + first[3] * 0.5 < f.layout.design.y * 0.5;
    let first = f.layout.rect(*first);
    // Letters are never smaller than `MIN_TEXT`, so on a small window neither is a row.
    let height = first[3].max(MIN_TEXT * 1.15);
    let mut last = first;
    for k in 1..f.world.rules.flight.messages.rows {
        let others = f.instruments.iter().filter(|(n, _)| *n != "message" && shown(n)).map(|(_, r)| f.layout.rect(*r));
        last = next_row(last, height, down, others);
        if message_row(f, k).is_some() {
            draw_rectangle(last[0], last[1], last[2], last[3], Color::new(0.0, 0.05, 0.0, 0.55));
            draw_message_row(f, k, last);
        }
    }
}

/// The row of `height` after `row`, below it (`down`) or above, past every one of the `others`
/// that is in its way: a message must not cover the weapons' names.
fn next_row(row: [f32; 4], height: f32, down: bool, others: impl Iterator<Item = [f32; 4]> + Clone) -> [f32; 4] {
    const GAP: f32 = 2.0;
    let after = |r: [f32; 4]| if down { r[1] + r[3] + GAP } else { r[1] - height - GAP };
    let mut next = [row[0], after(row), row[2], height];
    let meets =
        |a: [f32; 4], b: [f32; 4]| a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3];
    // Each step passes one of them for good, so this ends.
    while let Some(o) = others.clone().find(|o| meets(next, *o)) {
        next[1] = after(o);
    }
    next
}

/// Somebody talking, in rectangle `r`: the picture under static, and the name below it (over
/// its lower edge where there is no room). `scale` is the density of the texture drawn to.
pub fn draw_talk(r: [f32; 4], t: &Talk, scale: f32) {
    let name = glyphs::snap((r[3] * 0.12).clamp(MIN_TEXT * scale, 22.0 * scale));
    let strip = name * 1.25;
    // As large as it fits, keeping its shape.
    let shape = t.face.map_or(r[2] / r[3].max(1.0), |p| p.width() / p.height().max(1.0));
    let w = r[2].min(r[3] * shape);
    let h = w / shape;
    let top = r[1] + ((r[3] - strip - h) * 0.5).max(0.0);
    let x = r[0] + (r[2] - w) * 0.5;
    let area = DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() };
    // A speaker with a colour has the whole screen in it.
    let (lit, letters) = (t.color.unwrap_or(HUD_GREEN), t.color.unwrap_or(SCREEN_NAME));
    let grain = |a: f32| match t.color {
        Some(c) => Color::new(0.5 + c.r * 0.5, 0.5 + c.g * 0.5, 0.5 + c.b * 0.5, a),
        None => Color::new(0.8, 1.0, 0.85, a),
    };
    draw_rectangle(x, r[1], w, r[3], Color::new(0.0, 0.03, 0.01, 0.9));
    match t.face {
        Some(p) => draw_texture_ex(p, x, top, WHITE, area.clone()),
        None => {
            let bars = received::signal_bars::<12>(t.since);
            let bw = w / bars.len() as f32;
            for (i, b) in bars.iter().enumerate() {
                let bh = (h - strip) * 0.8 * b;
                draw_rectangle(x + i as f32 * bw + bw * 0.15, top + (h - strip - bh) * 0.5, bw * 0.7, bh, lit);
            }
        }
    }
    // Another piece of the noise twenty times a second, mirrored at random: static.
    let beat = (t.since * 20.0) as u32;
    let dice = beat.wrapping_mul(2_654_435_761) >> 8;
    let (nw, nh) = (t.noise.width() * 0.5, t.noise.height() * 0.5);
    let piece = Rect::new((dice % 97) as f32 / 97.0 * nw, (dice / 97 % 89) as f32 / 89.0 * nh, nw, nh);
    let level = received::static_level(t.since, t.left);
    let noise = DrawTextureParams { source: Some(piece), flip_x: beat % 3 == 0, flip_y: beat % 5 < 2, ..area };
    draw_texture_ex(t.noise, x, top, grain(level), noise);
    // A bright band of bad reception wanders down the picture.
    let band = (t.since * 0.45).fract();
    draw_rectangle(x, top + h * band, w, (h * 0.03).max(1.0), grain(0.25));
    // The name, and beside it the voice as a few moving bars.
    let y = (top + h).min(r[1] + r[3] - strip);
    // Over the picture it keeps clear of the corners, which a cockpit's art may round off.
    let r = if y < top + h - 1.0 { [r[0] + r[2] * 0.08, r[1], r[2] * 0.84, r[3]] } else { r };
    draw_rectangle(r[0], y, r[2], strip, Color::new(0.0, 0.03, 0.01, 0.7));
    let meter = name * 1.2;
    // On a narrow screen the whole name matters more than the bars.
    let room = r[2] - name * 0.6;
    let bars = glyphs::width(t.name, name) + name * 0.4 <= room - meter;
    text(&clip(t.name, name, room), r[0] + name * 0.3, y + name * 0.1, name, letters);
    if !bars {
        return;
    }
    for (i, b) in received::signal_bars::<5>(t.since).iter().enumerate() {
        let bh = name * 0.9 * b;
        let bx = r[0] + r[2] - name * 0.3 - meter + i as f32 * meter / 5.0;
        draw_rectangle(bx, y + strip * 0.9 - bh, meter / 5.0 * 0.6, bh, lit);
    }
}

/// Where the list of received messages lies on a window of this size: its height depends on
/// its rows only, not on how many are filled.
pub fn log_rect(look: &crate::content::rules::LogLook, screen: Vec2) -> [f32; 4] {
    let [x, y, w] = look.place;
    let line = log_letters(look, screen) * LOG_LINE;
    [x * screen.x, y * screen.y, w * screen.x, line * (look.rows as f32 + 0.5)]
}

/// The height of a row of the list, in letter heights.
const LOG_LINE: f32 = 1.3;

/// The size of the list's letters on this window: still legible on a small one.
fn log_letters(look: &crate::content::rules::LogLook, screen: Vec2) -> f32 {
    glyphs::snap((screen.y * look.letters).max(12.0))
}

/// The list of received messages, newest first, each with the battle time it came. `now` is
/// the battle time, `since` how long this `page` of it has been open.
pub fn draw_log(
    rules: &crate::content::rules::Ruleset,
    inbox: &Inbox,
    page: usize,
    now: f64,
    since: f32,
    screen: Vec2,
) {
    let look = &rules.flight.messages.log;
    let r = log_rect(look, screen);
    let size = log_letters(look, screen);
    draw_rectangle(r[0], r[1], r[2], r[3], Color::new(0.0, 0.05, 0.02, look.opacity));
    draw_rectangle_lines(r[0], r[1], r[2], r[3], 1.5, HUD_DIM);
    let pad = size * 0.4;
    let mut y = r[1] + size * LOG_LINE * 0.25;
    if inbox.log().next().is_none() {
        text("No messages received", r[0] + pad, y + size * 0.15, size, HUD_LABEL);
    }
    // Which page this is, above the list's right corner, when there is more than one.
    let pages = inbox.pages(look.rows);
    if pages > 1 {
        let n = format!("{}/{pages}", page.min(pages - 1) + 1);
        text(&n, r[0] + r[2] - glyphs::width(&n, size) - pad, r[1] - size * 1.1, size, HUD_LABEL);
    }
    for m in inbox.log().skip(page * look.rows).take(look.rows) {
        let color = m.speaker.and_then(|v| rules.voices.get(v)?.color);
        let color = color.map_or(HUD_BRIGHT, |[r, g, b]| tv::letters(Color::new(r, g, b, 1.0)));
        let time = received::elapsed(m.at);
        // Room for the usual five characters, so that the words stand in a column.
        let column = glyphs::width(&time, size).max(glyphs::width("00:00", size)) + size * 0.6;
        text(&time, r[0] + pad, y + size * 0.15, size, HUD_LABEL);
        let (x, w) = (r[0] + pad + column, r[2] - pad * 2.0 - column);
        // A message that came while the list was open starts from its beginning.
        let seen = since.min((now - m.at) as f32);
        let excess = glyphs::width(&m.text, size) - w;
        let moved = received::scrolled(excess, seen, size * look.scroll, look.pause, look.time);
        let draw = || text(&m.text, x - moved, y + size * 0.15, size, color);
        if excess > 0.0 {
            crate::render::clipped([x, y, w, size * LOG_LINE], draw);
        } else {
            draw();
        }
        y += size * LOG_LINE;
    }
}

/// The `speed` instrument: the throttle on a needle (centred = zero, right = forward,
/// left = reverse) and the speed printed below it, red while moving backwards.
fn draw_speed(f: &HudFrame, me: &crate::sim::Ship, r: [f32; 4], px: f32) {
    let c = Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
    let art = f.art.and_then(|a| a.speed.as_ref());
    if let Some(dial) = art {
        dial.draw(instruments::needle_frame(me.throttle, me.reverse, dial.frames.len()), c, px);
    } else {
        // A half dial: the needle swings from the left (full reverse) over the top to the right.
        let signed = if me.reverse { -me.throttle } else { me.throttle };
        let a = std::f32::consts::PI * (1.5 + 0.5 * signed.clamp(-1.0, 1.0));
        let radius = r[2].min(r[3]) * 0.45;
        draw_line(c.x, c.y, c.x + a.cos() * radius, c.y + a.sin() * radius, (radius * 0.05).max(2.0), HUD_GREEN);
        draw_arc(c.x, c.y, 24, radius, 180.0, f.text_scale, 180.0, HUD_DIM);
    }
    let [fx, fy] = f.art.and_then(|a| a.speed_number_at).unwrap_or([0.5, 0.72]);
    let v = me.forward_speed();
    let number = format!("{:.0}", v.abs());
    let size = legible(r[3] * 0.22, f);
    let w = width_per_px(&number) * size;
    let color = if v < -0.5 { RED } else { YELLOW };
    text(&number, r[0] + r[2] * fx - w * 0.5, r[1] + r[3] * fy - size * 0.5, size, color);
}

/// The incoming-missile sign in a header slot, if the cockpit has one and a missile is
/// homing on the player. Returns whether the slot is taken by it (lit or in its dark half).
fn draw_warning(f: &HudFrame, r: [f32; 4], px: f32) -> bool {
    let Some(sign) = f.art.and_then(|a| a.missile_warning.as_ref()) else { return false };
    if !instruments::incoming_missile(f.world, f.player) {
        return false;
    }
    if instruments::blink_on(f.now, sign.rate) {
        sign.draw(0, centre_of(r), px);
    }
    true
}

/// The middle of a rectangle.
fn centre_of(r: [f32; 4]) -> Vec2 {
    Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)
}

/// The left header slot (`enemy_lock`). With pictures: the blinking incoming-missile sign,
/// else the ECM animation while it is on, else nothing. Without them: a drawn light,
/// flashing while an enemy locks on and steady once locked.
fn draw_left_slot(f: &HudFrame, me: &crate::sim::Ship, r: [f32; 4], px: f32) {
    if draw_warning(f, r, px) {
        return;
    }
    if instruments::ecm_on(me) {
        if let Some(waves) = f.art.and_then(|a| a.ecm.as_ref()) {
            let frame = instruments::sweep_frame(f.now, waves.rate, waves.frames.len());
            waves.draw(frame, centre_of(r), px);
            return;
        }
    }
    if f.art.is_some_and(|a| a.missile_warning.is_some()) {
        return;
    }
    let on = match instruments::enemy_lock(f.world, f.player) {
        Some(Lamp::Out) => true,
        Some(_) => (f.now * 6.0) as i64 % 2 == 0,
        None => false,
    };
    let inset = r[2].min(r[3]) * 0.12;
    let (x, y, w, h) = (r[0] + inset, r[1] + inset, r[2] - inset * 2.0, r[3] - inset * 2.0);
    if on {
        draw_rectangle(x, y, w, h, Color::new(1.0, 0.12, 0.08, 0.95));
    } else if f.glass {
        draw_rectangle_lines(x, y, w, h, f.text_scale, HUD_DIM);
    }
}

/// A lamp with its name across it, lit from behind: dark in its colour with black letters, and
/// bright with bold white ones while it is on.
fn draw_named_lamp(f: &HudFrame, name: &str, r: [f32; 4]) {
    let Some((label, [red, green, blue], lit)) = instruments::named_lamp(f.world, f.player, name, f.now) else {
        return;
    };
    let shade = |k: f32| Color::new(red * k, green * k, blue * k, 1.0);
    draw_rectangle(r[0], r[1], r[2], r[3], shade(if lit { 0.5 } else { 0.22 }));
    if lit {
        // The bulb behind the middle.
        draw_rectangle(r[0] + r[2] * 0.1, r[1] + r[3] * 0.14, r[2] * 0.8, r[3] * 0.72, shade(0.62));
    }
    let size = glyphs::snap(fit_size(&[label], 1, r[2] * 0.86, r[3] * 1.1, r[3] * 1.1));
    let (x, y) = (r[0] + (r[2] - width_per_px(label) * size) * 0.5, r[1] + (r[3] - size) * 0.5);
    if lit {
        // The built-in font has no bold: written twice, a little apart, its strokes are thicker.
        let apart = (size * 0.05).max(1.0);
        text(label, x - apart * 0.5, y, size, WHITE);
        text(label, x + apart * 0.5, y, size, WHITE);
    } else {
        text(label, x, y, size, BLACK);
    }
}

/// The guns side by side as they sit on the craft (`guns`), an upright arrow each: lit if it
/// fires with the next shot, dim if another has its turn or it is out of order.
fn draw_guns(rules: &crate::content::rules::Ruleset, me: &crate::sim::Ship, r: [f32; 4]) {
    // (Mounts are numbered from left to right: `sim::combat::mount_offset`.)
    let n = rules.ship(me.class).beams.len().min(8);
    let step = (r[2] * 0.27).min(r[2] * 0.9 / n.max(1) as f32);
    for k in 0..n {
        let lit = instruments::gun_fires_next(rules, me, k);
        let ink = if lit { Color::new(0.2, 0.66, 0.32, 1.0) } else { Color::new(0.06, 0.2, 0.1, 1.0) };
        let x = r[0] + r[2] * 0.5 + (k as f32 - (n - 1) as f32 * 0.5) * step;
        let y = |part: f32| r[1] + r[3] * part;
        draw_rectangle(x - step * 0.25, y(0.28), step * 0.5, r[3] * 0.62, ink);
        draw_triangle(
            Vec2::new(x, y(0.1)),
            Vec2::new(x - step * 0.42, y(0.3)),
            Vec2::new(x + step * 0.42, y(0.3)),
            ink,
        );
    }
}

/// The sign of a missile on its way (`incoming`): a missile with *MSL* under it, dim while there
/// is none and blinking brightly while one homes on the player.
fn draw_incoming(coming: bool, now: f64, r: [f32; 4]) {
    let lit = coming && instruments::blink_on(now, 3.0);
    let back = if lit { Color::new(0.62, 0.07, 0.05, 1.0) } else { Color::new(0.07, 0.015, 0.01, 1.0) };
    let ink = if lit { WHITE } else { Color::new(0.36, 0.09, 0.07, 1.0) };
    draw_rectangle(r[0], r[1], r[2], r[3], back);
    // The missile stands on its tail; `p` takes parts of the box to pixels.
    let p = |x: f32, y: f32| Vec2::new(r[0] + r[2] * x, r[1] + r[3] * y);
    let (a, b) = (p(0.43, 0.24), p(0.57, 0.6));
    draw_rectangle(a.x, a.y, b.x - a.x, b.y - a.y, ink);
    draw_triangle(p(0.5, 0.08), p(0.43, 0.25), p(0.57, 0.25), ink);
    for side in [-1.0, 1.0] {
        let at = |x: f32, y: f32| p(0.5 + side * x, y);
        draw_triangle(at(0.07, 0.44), at(0.07, 0.6), at(0.19, 0.64), ink);
        draw_triangle(at(0.07, 0.27), at(0.07, 0.35), at(0.13, 0.36), ink);
    }
    let label = "MSL";
    let size = glyphs::snap(fit_size(&[label], 1, r[2] * 0.8, r[3] * 0.34, r[3] * 0.34));
    text(label, r[0] + (r[2] - width_per_px(label) * size) * 0.5, r[1] + r[3] * 0.67, size, ink);
}

/// The active beam's name, then its charge as a dotted line: the longer, the more energy,
/// with the dots that remain last being red.
fn draw_beam(f: &HudFrame, me: &crate::sim::Ship, r: [f32; 4], px: f32) {
    let Some(name) = instruments::beam_label(&f.world.rules, me) else { return };
    // A cockpit with a charge-bar picture shows the charge there: the name stands alone,
    // sized like the missile's.
    if f.art.is_some_and(|a| a.beam_charge.is_some()) && f.instruments.contains_key("beam_charge") {
        strip_text(f, r, &name, HUD_GREEN);
        return;
    }
    let size = legible(r[3], f).min(r[3] * 1.3);
    let pad = size * 0.3;
    let name = clip(&name, size, r[2] * 0.6);
    text(&name, r[0] + pad, r[1] + (r[3] - size) * 0.5, size, HUD_GREEN);
    let start = r[0] + pad * 3.0 + width_per_px(&name) * size;
    let step = 5.0 * px;
    let max = ((r[0] + r[2] - pad - start) / step).max(0.0) as usize;
    let capacity = f.world.rules.ship(me.class).energy;
    for i in 0..instruments::charge_dots(me.energy, capacity, max) {
        let at = i as f32 / max.max(1) as f32;
        let color = if at < 0.25 {
            Color::new(1.0, 0.2, 0.1, 1.0)
        } else if at < 0.5 {
            Color::new(1.0, 0.75, 0.1, 1.0)
        } else {
            HUD_GREEN
        };
        draw_circle(start + step * i as f32, r[1] + r[3] * 0.5, step * 0.3, color);
    }
}

/// The charge bar (`beam_charge`): the picture for how full the beams' capacitor is.
fn draw_beam_charge(f: &HudFrame, me: &crate::sim::Ship, r: [f32; 4], px: f32) {
    let Some(bar) = f.art.and_then(|a| a.beam_charge.as_ref()) else { return };
    let rules = &f.world.rules;
    if instruments::beam_label(rules, me).is_none() {
        return;
    }
    let level = me.energy / rules.ship(me.class).energy.max(1.0);
    bar.draw(instruments::level_frame(level, bar.frames.len()), centre_of(r), px);
}

/// The right header slot (`link`): how many guns fire together, as a picture or else one
/// mark per gun with those lit. The incoming-missile sign takes its place while it shows.
fn draw_link(f: &HudFrame, me: &crate::sim::Ship, r: [f32; 4], px: f32) {
    if draw_warning(f, r, px) {
        return;
    }
    let mounts = f.world.rules.ship(me.class).beams.len().min(8);
    if mounts == 0 {
        return;
    }
    let lit = instruments::linked_guns(&f.world.rules, me).min(mounts);
    if let Some(pictures) = f.art.and_then(|a| a.link.as_ref()) {
        pictures.draw(lit.saturating_sub(1), centre_of(r), px);
        return;
    }
    let row = r[3] * 0.9 / mounts.max(4) as f32;
    let top = r[1] + (r[3] - row * mounts as f32) * 0.5;
    for i in 0..mounts {
        let color = if i < lit { HUD_GREEN } else { HUD_DIM };
        draw_rectangle(r[0] + r[2] * 0.3, top + row * i as f32 + row * 0.15, r[2] * 0.4, row * 0.6, color);
    }
}

/// Target-screen names, and readings of something damaged: the original's yellow.
const SCREEN_NAME: Color = Color::new(0.95, 0.85, 0.25, 1.0);

/// The centre screen: its grid picture (if the cockpit has one), then the current page —
/// the target as a turning picture with its readings, or lines of text.
fn draw_mfd(f: &HudFrame, me: &crate::sim::Ship, r: [f32; 4], px: f32) {
    let c = Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
    if let Some(grid) = f.art.and_then(|a| a.screen.as_ref()) {
        grid.draw(0, c, px);
    }
    if let Some(t) = &f.talk {
        draw_talk(r, t, f.text_scale);
        return;
    }
    if f.screen_picture && f.mfd == MfdPage::Target {
        draw_target_screen(f, me, r);
        return;
    }
    let lines = mfd_lines(f.world, f.player, f.mfd, f.nav);
    // One size for every page (fitted to the longest page the MFD can show), so the
    // text does not jump as pages change; long lines shrink it further.
    let pad = r[2] * 0.04;
    let (w, h) = (r[2] - pad * 2.0, r[3] - pad * 2.0);
    let size = legible(fit_size(&lines, lines.len().max(6), w, h, 22.0 * f.text_scale), f);
    // At the legible minimum a long line is clipped and extra lines are dropped.
    let rows = ((h / (size * 1.12)) as usize).max(1);
    for (i, l) in lines.iter().take(rows).enumerate() {
        text(&clip(l, size, w), r[0] + pad, r[1] + pad + i as f32 * size * 1.12, size, HUD_GREEN);
    }
}

/// The target page with a picture: faction and class at the top, the turning model, who
/// flies it, the shields (or armour) at the lower left and the distance at the lower
/// right. With no target, the screen shows its grid only.
fn draw_target_screen(f: &HudFrame, me: &crate::sim::Ship, r: [f32; 4]) {
    let Some(t) = me.target.and_then(|t| f.world.get(t)) else { return };
    let rules = &f.world.rules;
    let class = rules.ship(t.class);
    let size = legible(r[3] * 0.11, f);
    // Text centred at `x` (0..1 across the screen).
    let centred = |s: &str, y: f32| {
        let s = clip(s, size, r[2] * 0.9);
        text(&s, r[0] + (r[2] - width_per_px(&s) * size) * 0.5, y, size, SCREEN_NAME);
    };
    let (faction, name) = (rules.faction(t.faction).name.to_uppercase(), class.name.to_uppercase());
    let mut top = vec![format!("{faction} {name}")];
    // Too long for one line: the faction above the class.
    if width_per_px(&top[0]) * size > r[2] * 0.9 {
        top = vec![faction, name];
    }
    if t.protected_by == Some(me.faction) {
        top.push("PROTECT".into());
    }
    if let Some(state) = instruments::stopped(rules, t) {
        top.push(state.into());
    }
    for (i, line) in top.iter().enumerate() {
        centred(line, r[1] + r[3] * 0.04 + size * i as f32);
    }
    // A second or third line at the top moves the picture down out of its way.
    let lower = size * (top.len() - 1) as f32;
    if let Some(tex) = f.target_picture {
        // The picture is twice as wide as high (see `view3d::Portrait`).
        // As large as the screen's height allows, or its width on a squarer screen.
        let h = (r[3] * 0.68).min(r[2] * 0.45);
        // A render target comes out upside down.
        let params = DrawTextureParams { dest_size: Some(vec2(h * 2.0, h)), flip_y: true, ..Default::default() };
        draw_texture_ex(tex, r[0] + r[2] * 0.5 - h, r[1] + r[3] * 0.11 + lower, WHITE, params);
    }
    if let Some(crew) = &class.crew_label {
        centred(&crew.to_uppercase(), r[1] + r[3] * 0.69);
    }
    // The bottom row stays inside the screen's narrower lower edge.
    let y = r[1] + r[3] * 0.96 - size;
    let strength = match rules.flight.target_facing {
        true => instruments::target_facing(rules, t, me.position),
        false => instruments::target_strength(rules, t),
    };
    let distance = instruments::kilometres(t.position.distance(me.position));
    let (left, right) = (r[0] + r[2] * 0.1, r[0] + r[2] * 0.9);
    let (reading, hurt) = strength;
    let distance_w = width_per_px(&distance) * size;
    // Side by side when both fit, else the reading a line higher.
    let stacked = (width_per_px(&reading) + width_per_px(&distance) + 1.0) * size > right - left;
    let reading_y = if stacked { y - size } else { y };
    text(&reading, left, reading_y, size, if hurt { SCREEN_NAME } else { HUD_GREEN });
    text(&distance, right - distance_w, y, size, HUD_GREEN);
}

/// The `power` instrument: two level columns (beams, shields), a bar with what is left for the
/// engines where they fly on it (else the budget), and the fore/aft shield bars with the
/// balance marker.
fn draw_power(f: &HudFrame, me: &crate::sim::Ship, r: [f32; 4]) {
    let p = power_readout(&f.world.rules, me);
    if is_strip(r) {
        let line = format!(
            "B-{} S-{}{}  F{:.0} A{:.0}",
            PowerRules::letter(p.beam),
            PowerRules::letter(p.shield),
            p.engines.map(|e| format!(" E{:.0}%", e * 100.0)).unwrap_or_default(),
            p.fore * 100.0,
            p.aft * 100.0
        );
        let low = p.fore < 0.25 || p.aft < 0.25;
        strip_text(f, r, &line, if low { RED } else { HUD_GREEN });
        return;
    }
    // The engines' bar takes a column of its own, between the settings and the shields.
    let shields_at = if p.engines.is_some() { 3 } else { 2 };
    let col_w = r[2] / (shields_at + 2) as f32;
    let size = legible(fit_size(&["B-E"], 1, col_w * 0.95, r[3] * 0.2, 16.0 * f.text_scale), f);
    let label_h = size * 1.1;
    let bar_top = r[1] + label_h;
    let bar_h = r[3] - label_h - 2.0;
    let levels = p.levels.max(1) as f32;
    // Beam and shield charge columns: one cell per level, lit up to the setting.
    for (k, (level, label)) in [(p.beam, "B"), (p.shield, "S")].into_iter().enumerate() {
        let x = r[0] + col_w * k as f32 + col_w * 0.15;
        let w = col_w * 0.7;
        let cell = bar_h / levels;
        for l in 1..p.levels {
            let y = bar_top + bar_h - cell * l as f32;
            let lit = l <= level;
            let c = if lit { HUD_GREEN } else { HUD_DIM };
            draw_rectangle(x, y + 1.0, w, cell - 2.0, if lit { c } else { Color::new(c.r, c.g, c.b, 0.15) });
        }
        let t = format!("{}-{}", label, PowerRules::letter(level));
        text(&t, x, r[1], size, HUD_GREEN);
    }
    // Shield facings, with the favoured one marked.
    for (k, (v, label, favoured)) in
        [(p.fore, "F", p.balance == ShieldBalance::Forward), (p.aft, "A", p.balance == ShieldBalance::Aft)]
            .into_iter()
            .enumerate()
    {
        let x = r[0] + col_w * (shields_at + k) as f32 + col_w * 0.25;
        let w = col_w * 0.5;
        draw_rectangle_lines(x, bar_top, w, bar_h, f.text_scale, HUD_DIM);
        let c = if v < 0.25 { RED } else { SKYBLUE };
        draw_rectangle(x + 1.0, bar_top + bar_h * (1.0 - v), w - 2.0, bar_h * v, c);
        text(label, x, r[1], size, if favoured { WHITE } else { HUD_GREEN });
    }
    if let Some(e) = p.engines {
        let x = r[0] + col_w * 2.0 + col_w * 0.15;
        let w = col_w * 0.7;
        draw_rectangle_lines(x, bar_top, w, bar_h, f.text_scale, HUD_DIM);
        draw_rectangle(x + 1.0, bar_top + bar_h * (1.0 - e), w - 2.0, bar_h * e, ORANGE);
        text(&format!("E{:.0}", e * 100.0), x, r[1], size, HUD_GREEN);
    }
    // Fully used: show the count.
    if p.engines.is_none() && p.used >= p.budget {
        text(&format!("{}/{}", p.used, p.budget), r[0], r[1] + r[3] - size, size * 0.8, YELLOW);
    }
}

/// The `systems` instrument: a grid of labelled lamps.
fn draw_systems(f: &HudFrame, me: &crate::sim::Ship, r: [f32; 4]) {
    let lamps = system_lamps(me);
    if lamps.is_empty() {
        return;
    }
    if is_strip(r) {
        // One line: only the systems that are not plain OK, in their lamp colour.
        let odd: Vec<_> = lamps.iter().filter(|(_, l, _)| *l != Lamp::Ok).collect();
        if odd.is_empty() {
            strip_text(f, r, "SYSTEMS OK", HUD_GREEN);
            return;
        }
        let size = legible(fit_size(&["ENG"], 1, f32::INFINITY, r[3], 22.0 * f.text_scale), f).min(r[3] * 1.1);
        let mut x = r[0] + size * 0.3;
        for (label, lamp, _) in odd {
            let w = width_per_px(label) * size;
            if x + w > r[0] + r[2] {
                break;
            }
            text(label, x, r[1] + (r[3] - size) * 0.5, size, lamp_color(*lamp, false, false));
            x += w + size * 0.6;
        }
        return;
    }
    let (cols, rows) = lamp_grid(lamps.len(), r[2], r[3]);
    let (cw, ch) = (r[2] / cols as f32, r[3] / rows as f32);
    let d = (ch * 0.45).min(cw * 0.25);
    let size = legible(fit_size(&["ENG"], 1, cw - d * 1.9, ch * 0.8, 16.0 * f.text_scale), f);
    let blink = (f.now * 3.0) as i64 % 2 == 0;
    for (i, (label, lamp, repairing)) in lamps.iter().enumerate() {
        let (cx, cy) = (r[0] + cw * (i % cols) as f32, r[1] + ch * (i / cols) as f32);
        let color = lamp_color(*lamp, *repairing, blink);
        draw_circle(cx + d * 0.8, cy + ch * 0.5, d * 0.5, color);
        text(
            label,
            cx + d * 1.6,
            cy + (ch - size) * 0.5,
            size,
            if *lamp == Lamp::Destroyed { GRAY } else { HUD_GREEN },
        );
    }
}

/// The shield ring's colour for a facing at `frac` of its capacity: green when strong,
/// amber when weakened, red when low, and blinking red (`None` on the off beat) when the
/// shield is down.
/// How many of the three bands of a shield arc are lit for a shield at `frac` (0..1) of
/// full: X-Wing's display, where each band is a third of the shield.
pub fn shield_bands(frac: f32) -> usize {
    if frac <= 0.02 {
        0
    } else {
        ((frac * 3.0).ceil() as usize).min(3)
    }
}

/// The hull colour of the ship picture: green when whole, through amber, to red.
pub fn hull_color(frac: f32) -> Color {
    let f = frac.clamp(0.0, 1.0);
    if f > 0.5 {
        Color::new(0.2 + (1.0 - f) * 1.6, 0.9, 0.35, 0.9)
    } else {
        Color::new(1.0, 0.2 + f * 1.4, 0.1, 0.9)
    }
}

/// The ship status display (`ship_status`): your craft seen from above, tinted by its
/// hull, inside a fore arc (the top half) and an aft arc (the bottom half) of up to three
/// bands each, one per third of that shield — the way X-Wing shows shields. A shield
/// that is down blinks its first band. The bands' radii, width and tilt come from the
/// cockpit (`ShipStatusLook`) so they can lie on rings painted into the art.
fn draw_ship_status(f: &HudFrame, me: &crate::sim::Ship, r: [f32; 4]) {
    let look = f.ship_status;
    let c = Vec2::new(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
    let radius = r[2].min(r[3]) * 0.5;
    let p = power_readout(&f.world.rules, me);
    let blink = (f.now * 4.0) as i64 % 2 == 0;
    let band = (radius * look.width).max(1.5);
    let layers = instruments::protection(&f.world.rules, me);
    let px = f.instruments.get("ship_status").map_or(f.layout.scale, |d| r[2] / d[2].max(1.0));
    if let Some(art) = f.art.filter(|a| a.has_shields()) {
        // The original's pictures: each arc (and the craft) lies on the same square.
        let parts = [
            (&art.shields_fore, layers.shields[0]),
            (&art.shields_aft, layers.shields[1]),
            (&art.armor_fore, layers.armor[0]),
            (&art.armor_aft, layers.armor[1]),
            (&art.hull, layers.hull),
        ];
        for (i, (pictures, frac)) in parts.into_iter().enumerate() {
            // The part that was just hit flashes.
            let flash = f.harm.and_then(|h| Some((art.struck[i].as_ref()?, h.faults.flash(i, f.now)?)));
            if let Some((p, frame)) = flash {
                p.draw(frame, c, px);
            } else if let Some(p) = pictures.as_ref() {
                draw_condition(p, frac, c, px);
            }
        }
        return;
    }
    if look.layers {
        // Outer ring shields, middle armour, inner hull, each in a fore and an aft half.
        let halves = [layers.shields, layers.armor, [layers.hull; 2]];
        for (ring, values) in look.rings.iter().zip(halves) {
            for (frac, start) in values.into_iter().zip([0.0, 180.0]) {
                let (from, span) = band_arc(start, look.arc, look.tilt);
                draw_arc(c.x, c.y, 48, radius * ring - band * 0.5, from, band, span, condition_color(frac));
            }
        }
    }
    for (frac, start) in [(p.fore, 0.0), (p.aft, 180.0)] {
        if look.layers {
            break;
        }
        let lit = shield_bands(frac);
        let colour = shield_ring_color(frac, blink);
        for (k, ring) in look.rings.iter().enumerate() {
            let on = k < lit || (lit == 0 && k == 0);
            let col = match (on, colour) {
                (true, Some(c)) => c,
                _ => Color::new(0.2, 0.35, 0.25, 0.35),
            };
            // macroquad's `draw_arc` takes the inner radius (thickness grows outward), so
            // the band is centred on the ring by starting half a band inside it.
            let (from, span) = band_arc(start, look.arc, look.tilt);
            draw_arc(c.x, c.y, 48, radius * ring - band * 0.5, from, band, span, col);
        }
    }
    let class = f.world.rules.ship(me.class);
    let hull = if class.hull > 0.0 { me.hull / class.hull } else { 1.0 };
    let col = hull_color(hull);
    match (f.craft_image, look.craft_art) {
        // The art paints the craft itself (#147): that region again, tinted by the hull.
        // Black stays black under the tint, so only the painted craft changes colour.
        (Some((tex, Some(src))), Some(art)) => {
            let d = f.layout.rect(art);
            let params =
                DrawTextureParams { dest_size: Some(vec2(d[2], d[3])), source: Some(src), ..Default::default() };
            draw_texture_ex(tex, d[0], d[1], col, params);
            return glass_edge(f, c, radius);
        }
        // A silhouette image (white on transparent, nose up), `craft` of the half-size
        // across its longer side and turned with the display's tilt.
        (Some((tex, None)), _) => {
            let s = radius * look.craft * 2.0;
            let k = s / tex.width().max(tex.height()).max(1.0);
            let (w, h) = (tex.width() * k, tex.height() * k);
            let params = DrawTextureParams {
                dest_size: Some(vec2(w, h)),
                rotation: -look.tilt.to_radians(),
                ..Default::default()
            };
            draw_texture_ex(tex, c.x - w * 0.5, c.y - h * 0.5, col, params);
            return glass_edge(f, c, radius);
        }
        _ => {}
    }
    // No picture: the engine's own outline — a fuselage, wings and tail, nose up — turned
    // with the display's tilt. Screen y points down, so a counter-clockwise turn by `a` maps
    // (x, y) to (x cos a + y sin a, -x sin a + y cos a).
    let s = radius * look.craft;
    let (sin, cos) = look.tilt.to_radians().sin_cos();
    let pt = |x: f32, y: f32| Vec2::new(c.x + (x * cos + y * sin) * s, c.y + (-x * sin + y * cos) * s);
    draw_triangle(pt(0.0, -1.0), pt(-0.22, 0.5), pt(0.22, 0.5), col); // fuselage
    draw_triangle(pt(0.0, -0.1), pt(-0.95, 0.45), pt(0.95, 0.45), col); // wings
    draw_triangle(pt(0.0, 0.35), pt(-0.4, 0.85), pt(0.4, 0.85), col); // tail
    glass_edge(f, c, radius);
}

/// One part of the shield display at `frac` of its strength.
fn draw_condition(p: &Pictures, frac: f32, centre: Vec2, px: f32) {
    p.draw(instruments::condition_frame(frac, p.frames.len()), centre, px);
}

/// A drawn ring's colour for a part at `frac`: green, amber, red, and black once gone.
fn condition_color(frac: f32) -> Color {
    match frac {
        f if f > 0.66 => Color::new(0.2, 0.9, 0.35, 0.85),
        f if f > 0.33 => Color::new(1.0, 0.75, 0.1, 0.85),
        f if f > 0.02 => Color::new(1.0, 0.2, 0.1, 0.85),
        _ => Color::new(0.02, 0.02, 0.02, 0.9),
    }
}

/// The glass HUD's edge round the ship status display (cockpit art has its own bezel).
fn glass_edge(f: &HudFrame, c: Vec2, radius: f32) {
    if f.glass {
        draw_circle_lines(c.x, c.y, radius, f.text_scale, HUD_DIM);
    }
}

/// Where one half's arc starts and how far it runs, in macroquad's `draw_arc` degrees
/// (clockwise from +x on screen). `half` is 0 for the fore (top) half and 180 for the
/// aft; each half is centred on straight up or down, `span` wide, then turned
/// counter-clockwise by `tilt` (which on screen means subtracting it).
pub fn band_arc(half: f32, span: f32, tilt: f32) -> (f32, f32) {
    // The top half's middle is at 270° clockwise from +x (screen y points down).
    let middle = 270.0 + half;
    ((middle - span * 0.5 - tilt).rem_euclid(360.0), span)
}

fn shield_ring_color(frac: f32, blink: bool) -> Option<Color> {
    let a = 0.85;
    match frac {
        f if f > 0.66 => Some(Color::new(0.2, 0.9, 0.35, a)),
        f if f > 0.33 => Some(Color::new(1.0, 0.75, 0.1, a)),
        f if f > 0.02 => Some(Color::new(1.0, 0.2, 0.1, a)),
        _ => blink.then_some(Color::new(1.0, 0.1, 0.05, a)),
    }
}

/// A system lamp's colour; a system out of action and being repaired blinks dark.
fn lamp_color(lamp: Lamp, repairing: bool, blink: bool) -> Color {
    match lamp {
        Lamp::Ok => Color::new(0.2, 0.85, 0.3, 0.9),
        Lamp::On => Color::new(0.3, 0.95, 1.0, 1.0),
        Lamp::Damaged => Color::new(1.0, 0.7, 0.1, 1.0),
        Lamp::Out if repairing && blink => Color::new(0.45, 0.05, 0.05, 1.0),
        Lamp::Out => Color::new(1.0, 0.15, 0.1, 1.0),
        Lamp::Destroyed => Color::new(0.5, 0.5, 0.5, 1.0),
    }
}

/// Columns and rows for `n` lamps in a `w` × `h` panel: the arrangement that gives the
/// biggest label. A cell holds a lamp and a three-letter label, about four characters
/// wide (a ProggyClean character is ~0.55 of the font size wide), and one line high.
fn lamp_grid(n: usize, w: f32, h: f32) -> (usize, usize) {
    let label_size = |cols: usize| {
        let rows = n.div_ceil(cols);
        let (cw, ch) = (w / cols as f32, h / rows as f32);
        (cw / (4.0 * 0.55)).min(ch * 0.75)
    };
    let cols = (1..=n.max(1)).max_by(|&a, &b| label_size(a).total_cmp(&label_size(b))).unwrap_or(1);
    (cols, n.div_ceil(cols).max(1))
}

fn marked_color(f: &HudFrame) -> Color {
    let [r, g, b] = f.world.rules.flight.radar_colors.marked;
    Color::new(r, g, b, 1.0)
}

/// Four lines pointing at `at`, from `outer` to `inner` pixels away.
fn cross_hairs(at: Vec2, inner: f32, outer: f32, thick: f32, color: Color) {
    for d in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
        let (a, b) = (at + d * inner, at + d * outer);
        draw_line(a.x, a.y, b.x, b.y, thick, color);
    }
}

/// The marked craft in the view: cross-hairs with its distance, or off screen a hollow
/// arrow with it, inside the ring where the target's solid arrow runs.
fn draw_marked(f: &HudFrame, me: &crate::sim::Ship, centre: Vec2, screen: Vec2) {
    let Some(id) = crate::sim::targeting::marked(f.world, f.player) else { return };
    let s = &f.world.ships[id.index as usize];
    let color = marked_color(f);
    let scale = f.layout.scale.max(1.0);
    let away = super::format_distance(s.position.distance(me.position));
    match f.camera.project(s.position, screen) {
        Some(p) if p.x >= 0.0 && p.y >= 0.0 && p.x <= screen.x && p.y <= screen.y => {
            let dist = s.position.distance(f.camera.position).max(1.0);
            let radius = f.world.shapes[s.class.0 as usize].radius;
            let px = (radius / dist) / (f.camera.fov_y * 0.5).tan() * screen.y * 0.5;
            // Just outside the target's brackets, should it be the target as well; but a big ship
            // close by does not spread them over the whole view.
            let h = (px.max(7.0 * scale) * 1.15).min(32.0 * scale);
            cross_hairs(p, h, h + 7.0 * scale, 1.5, color);
            text(&away, p.x + h * 0.3 + 3.0 * scale, p.y - h - 10.0 * scale, 11.0 * scale, color);
        }
        // Off screen, the target's own arrow and instruments are enough if it is both.
        _ if me.target == Some(id) => {}
        _ => {
            let local = f.camera.local_direction(s.position);
            let dir = Vec2::new(local.x, -local.y).normalize_or(Vec2::Y);
            let tip = centre + dir * (screen.y * 0.3 - 18.0 * scale);
            let back = tip - dir * (9.0 * scale);
            let side = Vec2::new(-dir.y, dir.x) * (5.0 * scale);
            draw_triangle_lines(tip, back + side, back - side, 1.5, color);
            let at = tip - dir * (22.0 * scale);
            text(&away, at.x - 12.0 * scale, at.y - 5.0 * scale, 11.0 * scale, color);
        }
    }
}

/// Reticle, target brackets, lead indicator and off-screen arrow.
pub fn draw_targeting(f: &HudFrame) {
    if !f.forward_view {
        return;
    }
    let Some(me) = f.world.get(f.player) else { return };
    let screen = Vec2::new(screen_width(), screen_height());
    let centre = screen * 0.5;
    let s = 10.0 * f.layout.scale.max(1.0);
    let look = &f.world.rules.flight.sight;
    let on_target = look.on_target.filter(|_| crate::sim::targeting::would_hit(f.world, f.player));
    let [ar, ag, ab] = on_target.unwrap_or(look.aim);
    let aim = Color::new(ar, ag, ab, 0.95);
    draw_sight(centre, s, aim);
    draw_lock_ring(f, me, centre, screen);
    // Flight-path marker: where the ship is actually going. With no drift it sits on
    // the crosshair; sideways drift slides it off to the side.
    if me.velocity.length() > 5.0 {
        let ahead = f.camera.position + me.velocity.normalize() * 1000.0;
        // Within the sight it says nothing and only hides the aiming point.
        if let Some(p) = f.camera.project(ahead, screen).filter(|p| p.distance(centre) > s) {
            let r = s * 0.45;
            draw_circle_lines(p.x, p.y, r, 1.5, HUD_GREEN);
            draw_line(p.x - r * 2.2, p.y, p.x - r, p.y, 1.5, HUD_GREEN);
            draw_line(p.x + r, p.y, p.x + r * 2.2, p.y, 1.5, HUD_GREEN);
            draw_line(p.x, p.y - r, p.x, p.y - r * 2.0, 1.5, HUD_GREEN);
        }
    }
    // Artificial horizon (atmospheric battles): the horizon line and rungs every 10°.
    if altitude(f.world, me).is_some() {
        let fwd = f.camera.rotation * Vec3::NEG_Z;
        let right = f.camera.rotation * Vec3::X;
        let flat_right = Vec3::new(right.x, 0.0, right.z).normalize_or(Vec3::X);
        for (a, d) in ladder_directions(fwd, &[-20.0, -10.0, 0.0, 10.0, 20.0]) {
            let ahead = f.camera.position + d * 1000.0;
            let half = if a == 0.0 { 160.0 } else { 60.0 };
            let (l, r) = (ahead - flat_right * half, ahead + flat_right * half);
            if let (Some(p), Some(q)) = (f.camera.project(l, screen), f.camera.project(r, screen)) {
                let c = Color::new(HUD_GREEN.r, HUD_GREEN.g, HUD_GREEN.b, if a == 0.0 { 0.8 } else { 0.45 });
                draw_line(p.x, p.y, q.x, q.y, if a == 0.0 { 1.5 } else { 1.0 }, c);
                if a != 0.0 {
                    text(&format!("{a:+.0}"), q.x + 4.0, q.y + 4.0, 12.0, c);
                }
            }
        }
    }
    draw_marked(f, me, centre, screen);
    let Some(target) = me.target.and_then(|t| f.world.get(t)) else { return };
    let rules = &f.world.rules;
    let color = col(super::contact_color(rules, me.faction, target));
    let radius = f.world.shapes[target.class.0 as usize].radius;
    match f.camera.project(target.position, screen) {
        Some(p) if p.x >= 0.0 && p.y >= 0.0 && p.x <= screen.x && p.y <= screen.y => {
            // A square bracket from the target's angular size, with a small minimum.
            let dist = target.position.distance(f.camera.position).max(1.0);
            let px = (radius / dist) / (f.camera.fov_y * 0.5).tan() * screen.y * 0.5;
            let h = px.max(7.0 * f.layout.scale.max(1.0));
            let k = h * 0.4;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let corner = Vec2::new(p.x + sx * h, p.y + sy * h);
                draw_line(corner.x, corner.y, corner.x - sx * k, corner.y, 1.5, color);
                draw_line(corner.x, corner.y, corner.x, corner.y - sy * k, 1.5, color);
            }
            if target.protected_by == Some(me.faction) {
                text("PROTECT", p.x - h, p.y + h + 2.0, 11.0 * f.layout.scale.max(1.0), color);
            }
            // Lead indicator: where to aim the beams.
            let speed = rules.ship(me.class).beams.first().map(|b| rules.beam(*b).speed).unwrap_or(2000.0);
            // Relative velocity when shots carry the ship's own (`flight.bolt_inherit`).
            let rel = if rules.flight.bolt_inherit { target.velocity - me.velocity } else { target.velocity };
            let mark = me.target.and_then(|t| f.world.mark(t, me.position)).unwrap_or(target.position);
            let lead = ai::lead_point(me.position, mark, rel, speed);
            if let Some(l) = f.camera.project(lead, screen) {
                let d = 4.0 * f.layout.scale.max(1.0);
                draw_poly_lines(l.x, l.y, 4, d, 0.0, 1.5, aim);
                draw_circle(l.x, l.y, d * 0.25, aim);
            }
        }
        _ => {
            // Off screen: an arrow on a ring around the centre, pointing at the target.
            let local = f.camera.local_direction(target.position);
            let dir = Vec2::new(local.x, -local.y).normalize_or(Vec2::Y);
            let ring = screen.y * 0.3;
            let tip = centre + dir * ring;
            let back = centre + dir * (ring - 14.0);
            let side = Vec2::new(-dir.y, dir.x) * 7.0;
            draw_triangle(tip, back + side, back - side, color);
        }
    }
}

/// The sight: four small triangles round the aiming point, pointing at it, with a dot
/// between each pair.
fn draw_sight(centre: Vec2, s: f32, color: Color) {
    for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let dir = Vec2::new(x, y).normalize();
        let side = Vec2::new(-dir.y, dir.x) * (s * 0.3);
        let base = centre + dir * s;
        draw_triangle(centre + dir * (s * 0.4), base + side, base - side, color);
    }
    for (x, y) in [(0.0f32, -1.0f32), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)] {
        draw_circle(centre.x + x * s * 0.7, centre.y + y * s * 0.7, s * 0.09, color);
    }
}

/// Triangle `i` of `n` round the lock ring, clockwise from the top: its tip touches the
/// ring and points at the centre, its base lies just outside. Returns tip, then the base.
fn tick_points(centre: Vec2, radius: f32, i: u32, n: u32, scale: f32) -> [Vec2; 3] {
    let angle = std::f32::consts::TAU * i as f32 / n.max(1) as f32;
    // Screen y grows downwards, so "up" is -y and a positive angle turns clockwise.
    let out = Vec2::new(angle.sin(), -angle.cos());
    let side = Vec2::new(-out.y, out.x) * (5.5 * scale);
    let base = centre + out * (radius + 5.0 * scale);
    [centre + out * (radius - 1.0 * scale), base - side, base + side]
}

/// The lock ring's radius on screen for a cone that appears `cone` pixels wide (its radius),
/// kept between the look's smallest and largest radius (design pixels, times `scale`).
fn ring_radius(cone: f32, look: &crate::content::rules::SightLook, scale: f32) -> f32 {
    let most = if look.max_radius > 0.0 { look.max_radius.max(look.radius) } else { f32::INFINITY };
    cone.clamp(look.radius * scale, most * scale)
}

/// The missile-lock ring (the lock-on zone of the chosen missile) with a thin circle just
/// inside it. Its dashes light up round the circle as the lock builds; a full ring in the
/// "locked" colour is a lock. The target's distance stands at the lower right inside.
fn draw_lock_ring(f: &HudFrame, me: &crate::sim::Ship, centre: Vec2, screen: Vec2) {
    let look = f.world.rules.flight.sight;
    let rack = me.missiles.get(me.selected_rack).filter(|(_, n)| *n > 0);
    let scale = f.layout.scale;
    let mut radius = look.radius * scale;
    if let Some(&(mid, _)) = rack {
        let zone = crate::sim::combat::lock_zone(f.world, me, mid);
        // The cone as it appears on screen, never smaller than the pack's minimum.
        let cone = zone.cone.clamp(0.0, 60.0).to_radians().tan();
        // … nor larger than its maximum: a wide cone would cover the view and the console.
        radius = ring_radius(cone / (f.camera.fov_y * 0.5).tan() * screen.y * 0.5, &look, scale);
        let [cr, cg, cb] = if me.lock.locked { look.locked } else { look.color };
        let shade = |alpha: f32| Color::new(cr, cg, cb, alpha);
        let thick = (1.5 * scale).max(1.5);
        let lit = |parts: u32| instruments::lit_dashes(me.lock.progress, zone.time, me.lock.locked, parts);
        if look.dashes == 0 {
            let color = shade(if me.lock.locked { 1.0 } else { 0.8 });
            draw_arc(centre.x, centre.y, 72, radius - thick * 0.5, 0.0, thick, 360.0, color);
        } else {
            let step = 360.0 / look.dashes as f32;
            for i in 0..look.dashes {
                // Clockwise from the top (macroquad's degrees run clockwise from +x).
                let from = -90.0 + step * i as f32 + step * 0.2;
                let color = shade(if i < lit(look.dashes) { 1.0 } else { 0.25 });
                draw_arc(centre.x, centre.y, 4, radius, from, thick, step * 0.6, color);
            }
            draw_circle_lines(centre.x, centre.y, radius - 3.0 * scale, 1.0, HUD_DIM);
        }
        for i in 0..look.ticks {
            // A waiting tick is as dim as the ring; a lit one is full and brighter.
            let color = if i < lit(look.ticks) {
                Color::new((cr * 1.6).min(1.0), (cg * 1.6).min(1.0), (cb * 1.6).min(1.0), 1.0)
            } else {
                shade(0.85)
            };
            let [tip, left, right] = tick_points(centre, radius, i, look.ticks, scale);
            draw_triangle(tip, left, right, color);
        }
    }
    if let Some(t) = me.target.and_then(|t| f.world.get(t)) {
        let distance = instruments::kilometres(t.position.distance(me.position));
        let size = (9.0 * scale).max(MIN_TEXT);
        text(&distance, centre.x + radius * 0.2, centre.y + radius * 0.45, size, HUD_GREEN);
    }
}

/// Fills the side bands beside a cockpit narrower than the screen (R-HUD-013): a colour
/// (hiding the 3D view there) and/or the pack's extension art, from design height
/// `wide.from` down. Nothing to do when the cockpit asks for neither.
pub fn draw_side_bands(
    layout: Layout,
    wide: &crate::content::rules::WideFill,
    left: Option<&Texture2D>,
    right: Option<&Texture2D>,
) {
    let screen = Vec2::new(screen_width(), screen_height());
    for (band, art) in layout.side_bands(screen, wide.from).into_iter().zip([left, right]) {
        if band[2] < 0.5 || band[3] < 0.5 {
            continue;
        }
        if wide.blackout {
            let [r, g, b] = wide.color;
            draw_rectangle(band[0], band[1], band[2], band[3], Color::new(r, g, b, 1.0));
        }
        if let Some(tex) = art {
            draw_texture_ex(
                tex,
                band[0],
                band[1],
                WHITE,
                DrawTextureParams { dest_size: Some(Vec2::new(band[2], band[3])), ..Default::default() },
            );
        }
    }
}

/// Paints the cockpit art over the whole design space.
pub fn draw_cockpit(tex: &Texture2D, layout: Layout) {
    let r = layout.full();
    draw_texture_ex(
        tex,
        r[0],
        r[1],
        WHITE,
        DrawTextureParams { dest_size: Some(Vec2::new(r[2], r[3])), ..Default::default() },
    );
}

/// Small caption in a corner (view name, pause state, help).
pub fn draw_caption(s: &str, corner_right: bool) {
    let size = 16.0;
    let w = glyphs::width(s, size);
    let x = if corner_right { screen_width() - w - 10.0 } else { 10.0 };
    text(s, x, screen_height() - size - 8.0, size, Color::new(1.0, 1.0, 1.0, 0.7));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_message_covers_no_other_instrument() {
        let bar = [100.0, 10.0, 400.0, 12.0];
        let weapons = [[100.0, 24.0, 180.0, 10.0], [300.0, 30.0, 200.0, 10.0], [700.0, 24.0, 50.0, 200.0]];
        assert_eq!(next_row(bar, 14.0, true, weapons.into_iter()), [100.0, 42.0, 400.0, 14.0], "below both");
        assert_eq!(next_row(bar, 14.0, true, [].into_iter()), [100.0, 24.0, 400.0, 14.0]);
        assert_eq!(next_row([0.0, 474.0, 9.0, 26.0], 26.0, false, [].into_iter())[1], 446.0, "above");
    }

    #[test]
    fn the_message_list_keeps_its_height_and_its_side() {
        let look = crate::content::rules::LogLook::default();
        for screen in [Vec2::new(800.0, 600.0), Vec2::new(1280.0, 960.0), Vec2::new(2560.0, 1440.0)] {
            let r = log_rect(&look, screen);
            assert!(r[0] + r[2] < screen.x * 0.35, "clear of the sight: {r:?}");
            assert!(r[1] + r[3] < screen.y * 0.55, "clear of the scopes: {r:?}");
            assert!(r[3] >= 10.0 * log_letters(&look, screen), "ten rows fit");
        }
    }

    #[test]
    fn the_lock_ring_stays_between_its_smallest_and_largest_size() {
        let mut look = crate::content::rules::SightLook { radius: 45.0, max_radius: 0.0, ..Default::default() };
        assert_eq!(ring_radius(10.0, &look, 2.0), 90.0, "a narrow cone stays readable");
        assert_eq!(ring_radius(300.0, &look, 2.0), 300.0, "no limit set");
        look.max_radius = 48.0;
        assert_eq!(ring_radius(300.0, &look, 2.0), 96.0);
        look.max_radius = 20.0;
        assert_eq!(ring_radius(300.0, &look, 1.0), 45.0, "never below the smallest");
    }

    #[test]
    fn band_arcs_centre_each_half_and_follow_the_tilt() {
        // Untilted: the fore half runs 200°..340° (the top), the aft 20°..160°.
        assert_eq!(band_arc(0.0, 140.0, 0.0), (200.0, 140.0));
        assert_eq!(band_arc(180.0, 140.0, 0.0), (20.0, 140.0));
        // A counter-clockwise tilt moves both halves the other way in clockwise degrees.
        let (from, _) = band_arc(0.0, 140.0, 6.5);
        assert!((from - 193.5).abs() < 1e-4);
        let (from, _) = band_arc(180.0, 180.0, 10.0);
        assert!((from - 350.0).abs() < 1e-4, "wraps below zero: {from}");
    }

    #[test]
    fn lock_ring_ticks_point_inwards_clockwise_from_the_top() {
        let [tip, a, b] = tick_points(Vec2::ZERO, 50.0, 0, 8, 1.0);
        assert!((tip - Vec2::new(0.0, -49.0)).length() < 1e-3, "tip at the top of the ring: {tip}");
        assert!(a.y < tip.y && b.y < tip.y, "the base lies outside the ring");
        let [tip, ..] = tick_points(Vec2::ZERO, 50.0, 2, 8, 1.0);
        assert!((tip - Vec2::new(49.0, 0.0)).length() < 1e-3, "a quarter turn is to the right: {tip}");
    }

    #[test]
    fn ship_status_bands_follow_thirds_of_the_shield() {
        assert_eq!(shield_bands(1.0), 3);
        assert_eq!(shield_bands(0.67), 3);
        assert_eq!(shield_bands(0.5), 2);
        assert_eq!(shield_bands(0.2), 1);
        assert_eq!(shield_bands(0.0), 0);
        assert!(hull_color(1.0).g > 0.8 && hull_color(1.0).r < 0.3, "whole: green");
        assert!(hull_color(0.1).r > 0.9 && hull_color(0.1).g < 0.5, "nearly gone: red");
    }

    #[test]
    fn shield_rings_go_green_amber_red_then_blink() {
        let g = |f, b| shield_ring_color(f, b).map(|c| (c.r > 0.5, c.g > 0.5));
        assert_eq!(g(1.0, true), Some((false, true)), "green");
        assert_eq!(g(0.5, true), Some((true, true)), "amber");
        assert_eq!(g(0.1, true), Some((true, false)), "red");
        assert_eq!(g(0.0, true), Some((true, false)));
        assert_eq!(g(0.0, false), None, "down: blinks");
    }

    #[test]
    fn the_pitch_ladder_sits_ahead_at_its_angles() {
        let rungs = ladder_directions(Vec3::new(0.3, -0.5, -0.8), &[0.0, 10.0]);
        assert!(rungs[0].1.y.abs() < 1e-6, "the horizon is level whatever the camera's pitch");
        assert!((rungs[1].1.y - 10f32.to_radians().sin()).abs() < 1e-5);
        assert!(rungs[0].1.dot(Vec3::new(0.3, 0.0, -0.8).normalize()) > 0.999, "same compass heading");
    }

    #[test]
    fn drift_reads_signed_whole_metres_per_second() {
        assert_eq!(drift_text(Vec3::new(45.4, -12.0, 300.0)), "X+45 Y-12");
        assert_eq!(drift_text(Vec3::ZERO), "X+0 Y+0");
    }

    #[test]
    fn lamp_grids_follow_the_panel_shape() {
        assert_eq!(lamp_grid(10, 100.0, 300.0), (2, 5), "tall panel: two columns");
        let (cols, rows) = lamp_grid(10, 600.0, 60.0);
        assert!(cols >= 5 && rows <= 2, "wide, short panel: few rows ({cols}x{rows})");
        assert_eq!(lamp_grid(1, 50.0, 50.0), (1, 1));
    }
}
