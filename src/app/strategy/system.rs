//! # A star system from close by: the map's closest level
//!
//! The chosen star with its planets and belts of asteroids going round it, the outpost and its
//! platforms at theirs, and whoever is there now. How it looks is the pack's
//! (`map: {system: {…}}`, [`SystemView`]); which bodies a star has is worked out from its place
//! ([`Bodies`]). A system with a base shows the base's picture, with range rings, if the map
//! has one (`base_portraits`).
//!
//! The original draws this at 0x43d493 (a base: 0x43e995); `notes/re/unknowns-2026-11.md` §22.

use super::*;
use crate::content::screens::system::{glow, numbered, on_orbit, seed, Bodies, Kind, Line, Place, SystemView};
use crate::content::screens::WidgetDef;
use crate::content::skin::DialogStyle;
use crate::hud::Layout;

/// How many straight pieces an orbit is drawn with.
const PIECES: usize = 128;

fn colour(c: [f32; 4]) -> Color {
    Color::new(c[0], c[1], c[2], c[3])
}

/// The picture being drawn: what each part of it needs.
struct Scene<'a> {
    ctx: &'a AppContext,
    layout: Layout,
    pack: usize,
    /// The middle of the map, design pixels.
    middle: [f32; 2],
    /// How large the names are drawn (`labels.size`).
    text_size: f32,
    /// Sixtieths of a second since the app started: the pictures' clock.
    ticks: u64,
}

impl Scene<'_> {
    /// The frame of a moving picture that shows now, `ahead` frames early.
    fn frame(&self, frames: u32, ticks: u32, ahead: u64) -> usize {
        ((self.ticks / u64::from(ticks.max(1)) + ahead) % u64::from(frames.max(1))) as usize
    }

    /// From the star's place (design pixels) to the screen.
    fn at(&self, p: [f32; 2]) -> Vec2 {
        self.layout.offset + vec2(self.middle[0] + p[0], self.middle[1] + p[1]) * self.layout.scale
    }

    /// A line of text centred on the picture's middle column, `y` from its middle row, as
    /// large as the map's other labels.
    fn say(&self, glyphs: &mut Vec<text::Placed>, font: Option<&str>, c: [f32; 4], s: &str, y: f32) {
        let size = self.text_size;
        let Some(sheet) = font.and_then(|f| self.ctx.ui.sheet(f)) else { return };
        glyphs.clear();
        let (x, y) = ((self.middle[0] / size).round() as i32, ((self.middle[1] + y) / size).round() as i32);
        text::draw_text(&sheet.face(), s, x, y, text::Align::Centre, false, glyphs);
        self.ctx.ui.draw_glyphs(sheet, glyphs, &self.layout.resized(size), colour(c));
    }

    fn words(&self, t: &str) -> String {
        self.ctx.content.text.resolve(t).unwrap_or_else(|k| k)
    }

    /// An ellipse round the star, brightest at `bright` and fading away from there.
    fn ellipse(&self, orbit: [f32; 2], bright: [f32; 2], c: [f32; 4]) {
        let point = |k: usize| on_orbit(orbit, k as f32 / PIECES as f32 * std::f32::consts::TAU);
        for k in 0..PIECES {
            let (p, q) = (point(k), point(k + 1));
            let a = glow([(p[0] + q[0]) * 0.5, (p[1] + q[1]) * 0.5], bright, orbit[0]);
            let (p, q) = (self.at(p), self.at(q));
            draw_line(p.x, p.y, q.x, q.y, self.layout.scale.max(1.0), Color { a, ..colour(c) });
        }
    }
}

impl StrategyScreen {
    /// The map's level that shows one system, if this map has such a level.
    pub(super) fn picture_level(&self) -> Option<usize> {
        match self.levels.0.len() {
            // A map that zooms freely has that one level besides.
            0 => self.open_at.map(|_| 1),
            n => Some(n),
        }
    }

    /// Whether the map shows one system now.
    pub(super) fn inside_one(&self) -> bool {
        self.picture_level() == Some(self.level)
    }

    /// The wheel over a map that zooms freely, `mouse` over it in `map`: about the cursor, and
    /// from close enough into the star under it.
    pub(super) fn zoom_freely(&mut self, def: &StrategyDef, map: [f32; 4], mouse: Vec2, wheel: f32) {
        if self.inside_one() {
            if wheel < 0.0 {
                self.level = 0;
                self.zoom /= 1.2;
            }
            return;
        }
        self.zoom_by(def, map, mouse, if wheel > 0.0 { 1.2 } else { 1.0 / 1.2 });
    }

    /// Two fingers on a trackpad over the map: together they move it, a pinch zooms about the
    /// cursor. A map of fixed levels, and one showing a single system, take a step for
    /// every so much of a pinch.
    pub(super) fn touch_map(&mut self, def: &StrategyDef, map: [f32; 4], input: &super::Input) {
        /// The spread for one step.
        const STEP: f32 = 0.25;
        let Some(fingers) = input.fingers else { return };
        if !self.inside_one() {
            self.pan -= fingers / self.map_view(map).0;
        }
        if input.pinch == 0.0 {
            return;
        }
        if self.levels.0.is_empty() && !self.inside_one() {
            self.pinched = 0.0;
            self.zoom_by(def, map, input.mouse, (1.0 + input.pinch).clamp(0.5, 2.0));
            return;
        }
        // Turning round starts afresh.
        if self.pinched * input.pinch < 0.0 {
            self.pinched = 0.0;
        }
        self.pinched += input.pinch;
        if self.pinched.abs() >= STEP {
            let way = self.pinched.signum();
            self.pinched = 0.0;
            self.zoom_step(def, map, input.mouse, way);
        }
    }

    /// Zooms a free map by `by` about the cursor, into the star under it from close enough.
    fn zoom_by(&mut self, def: &StrategyDef, map: [f32; 4], mouse: Vec2, by: f32) {
        // The map point under the cursor stays under it.
        let (s, origin) = self.map_view(map);
        let before = (mouse - origin) / s;
        self.zoom = (self.zoom * by).clamp(0.5, 12.0);
        let (s, origin) = self.map_view(map);
        self.pan += before - (mouse - origin) / s;
        if by <= 1.0 || self.open_at.is_none_or(|z| self.zoom < z) {
            return;
        }
        let (s, origin) = self.map_view(map);
        let c = &self.campaign;
        let far = |i: usize| (origin + vec2(c.systems[i].pos[0], c.systems[i].pos[1]) * s).distance(mouse);
        let near = (0..c.systems.len())
            .filter(|&i| !c.systems[i].hidden && self.can_open(def, i))
            .min_by(|a, b| far(*a).total_cmp(&far(*b)));
        if let Some(i) = near.filter(|&i| far(i) < map[2].min(map[3]) * 0.15) {
            self.centre_map(c.systems[i].pos);
            (self.system, self.sel, self.level) = (Some(i), Some(Sel::System(i)), 1);
        }
    }

    /// The bodies of system `sys`, worked out when another one is opened.
    fn bodies_of(&mut self, def: &StrategyDef, view: &SystemView, sys: usize) -> Bodies {
        let s = &self.campaign.systems[sys];
        let key = seed(sys, s.pos);
        if self.bodies.as_ref().is_none_or(|(k, _)| *k != key) {
            let named = def.map.systems.iter().find(|d| d.id == s.id).map_or(&[][..], |d| &d.bodies);
            self.bodies = Some((key, Bodies::of(view, key, s.planets as usize, named)));
        }
        self.bodies.as_ref().map(|(_, b)| b.clone()).unwrap_or_default()
    }

    /// Draws a picture of the pack centred at `p` from the star, `wide` design pixels wide
    /// (its own size without).
    fn picture(&mut self, on: &Scene, img: &str, p: [f32; 2], wide: Option<f32>) {
        let Some(tex) = self.image_keyed(on.ctx, img, on.pack, img.starts_with("original:")) else { return };
        let k = wide.map_or(1.0, |w| w / tex.width().max(1.0)) * on.layout.scale;
        let (size, at) = (vec2(tex.width(), tex.height()) * k, on.at(p));
        let params = DrawTextureParams { dest_size: Some(size), ..Default::default() };
        draw_texture_ex(&tex, at.x - size.x / 2.0, at.y - size.y / 2.0, WHITE, params);
    }

    /// The closest level of the map in `r`: the chosen system.
    pub(super) fn draw_system(
        &mut self,
        ctx: &AppContext,
        def: &StrategyDef,
        wd: &WidgetDef,
        r: [f32; 4],
        layout: &Layout,
        pack: usize,
    ) {
        let Some(sys) = self.system.filter(|s| *s < self.campaign.systems.len()) else {
            self.level = 0;
            return;
        };
        self.facility_spots.clear();
        // Space, and the map's own picture of it, as at the other levels.
        let dark = Color::new(0.01, 0.02, 0.04, 1.0);
        let (c, rad) = (vec2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5), r[2].min(r[3]) * 0.5);
        match self.map_round {
            true => draw_poly(c.x, c.y, 96, rad, 0.0, dark),
            false => draw_rectangle(r[0], r[1], r[2], r[3], dark),
        }
        let pos = self.campaign.systems[sys].pos;
        self.set_sky(ctx, &wd.backdrop, r, pos.into(), layout, pack);
        self.draw_sky(r, self.map_round);

        let on = Scene {
            ctx,
            layout: *layout,
            pack,
            middle: [wd.rect[0] + wd.rect[2] * 0.5, wd.rect[1] + wd.rect[3] * 0.5],
            text_size: wd.labels.as_ref().map_or(1.0, |l| l.size),
            ticks: (get_time() * 60.0) as u64,
        };
        let Some(view) = &wd.system else {
            // Only the star's picture, or the base's.
            if let Some((img, frames)) = self.base_picture(def, sys).or_else(|| self.star_picture(def, sys)) {
                self.picture(&on, &DialogStyle::row(&img, on.frame(frames, 4, 0)), [0.0; 2], None);
            }
            return;
        };
        let half = wd.rect[3] * 0.5;
        // A line's height is counted from the upper edge, or up from the lower one.
        let from_middle = |l: &Line| if l.y < 0.0 { half + l.y } else { l.y - half };
        let mut glyphs = std::mem::take(&mut self.glyphs);
        if let Some((img, frames)) = self.base_picture(def, sys) {
            let name = self.base_name(def, wd, &on, sys);
            on.say(&mut glyphs, view.name.font.as_deref(), view.name.colour, &name, from_middle(&view.name));
            self.picture(
                &on,
                &DialogStyle::row(&img, on.frame(frames, view.star_ticks, 0)),
                [0.0, view.star_drop],
                None,
            );
            let label = on.words(&view.base.label);
            for [w, h, distance] in &view.base.rings {
                on.ellipse([*w, *h], [0.0, -h], view.orbit_colour);
                let s = numbered(&label, *distance as u32);
                on.say(&mut glyphs, view.number_font.as_deref(), view.orbit_colour, &s, -h - view.number_gap - 2.0);
            }
        } else {
            self.draw_bodies(&on, def, wd, view, sys, &mut glyphs);
            let name = self.campaign.systems[sys].name.clone();
            on.say(&mut glyphs, view.name.font.as_deref(), view.name.colour, &name, from_middle(&view.name));
            let (line, text) = match self.owner_name(def, wd, &on, sys) {
                Some(owner) => (&view.owner, owner),
                None => (&view.nobody, on.words(&view.nobody.text)),
            };
            on.say(&mut glyphs, line.font.as_deref(), line.colour, &text, from_middle(line));
        }
        self.glyphs = glyphs;
    }

    /// The first picture of the star's class and how many it has.
    fn star_picture(&self, def: &StrategyDef, sys: usize) -> Option<(String, u32)> {
        let class = &self.campaign.systems[sys].class;
        let sc = def.star_classes.iter().find(|c| c.id == *class)?;
        Some((sc.portrait.clone()?, sc.portrait_frames))
    }

    /// The player's base in system `sys`, or a known one of the rival's: `Ok` and `Err`.
    fn base_at(&self, def: &StrategyDef, sys: usize) -> Option<Result<usize, usize>> {
        let c = &self.campaign;
        let own = c.bases.iter().position(|b| b.system == sys && b.ship.is_none()).map(Ok);
        own.or_else(|| {
            let known = self.place_known(def, sys);
            c.aliens.bases.iter().position(|b| known && b.system == sys).map(Err)
        })
    }

    /// The picture of the base in system `sys` (§14.4), if it has one and the map shows it.
    fn base_picture(&self, def: &StrategyDef, sys: usize) -> Option<(String, u32)> {
        let which = usize::from(self.base_at(def, sys)?.is_err());
        Some((self.base_pics.0.get(which)?.clone(), self.base_pics.1))
    }

    /// The name over a base's picture.
    fn base_name(&self, def: &StrategyDef, wd: &WidgetDef, on: &Scene, sys: usize) -> String {
        match self.base_at(def, sys) {
            Some(Ok(b)) => self.campaign.bases[b].name.clone(),
            Some(Err(_)) => wd.details.as_ref().map(|d| on.words(d.name("rival_installation"))).unwrap_or_default(),
            None => String::new(),
        }
    }

    /// Whose the system is, for the line under the picture: the base there, the rival's
    /// outpost, or the name of the outpost or colony.
    fn owner_name(&self, def: &StrategyDef, wd: &WidgetDef, on: &Scene, sys: usize) -> Option<String> {
        if self.base_at(def, sys).is_some() {
            return Some(self.base_name(def, wd, on, sys));
        }
        let word = |kind: &str| wd.details.as_ref().map_or(String::new(), |d| on.words(d.name(kind)));
        if self.rival_outpost(def, sys) {
            return Some(word("rival_installation"));
        }
        match self.describe(def, Sel::System(sys))? {
            [_, _, Err(name)] => Some(on.words(&name)),
            [_, _, Ok("nobody")] => None,
            [_, _, Ok(kind)] => Some(word(kind)),
        }
    }

    /// Whether the player knows of an outpost of the rival's in system `sys`.
    fn rival_outpost(&self, def: &StrategyDef, sys: usize) -> bool {
        self.campaign.aliens.outposts.iter().any(|o| o.system == sys) && self.place_known(def, sys)
    }

    /// The star, its orbits and all that is on them.
    fn draw_bodies(
        &mut self,
        on: &Scene,
        def: &StrategyDef,
        wd: &WidgetDef,
        view: &SystemView,
        sys: usize,
        glyphs: &mut Vec<text::Placed>,
    ) {
        let bodies = self.bodies_of(def, view, sys);
        let seconds = self.campaign.hours * 3600.0;
        if let Some((img, frames)) = self.star_picture(def, sys) {
            let row = DialogStyle::row(&img, on.frame(frames, view.star_ticks, 0));
            self.picture(on, &row, [0.0, view.star_drop], view.star);
        }
        // The labels under the cursor: what, where, colour.
        let mut labels: Vec<(String, [f32; 2], [f32; 4])> = Vec::new();
        let name = self.campaign.systems[sys].name.clone();
        for b in &bodies.list {
            let orbit = view.orbits[b.orbit];
            let at = on_orbit(orbit, b.angle(seconds));
            let number = (b.orbit + 1).to_string();
            let y = -orbit[1] - view.number_gap;
            match b.kind {
                Kind::Planet { look, size } => {
                    on.ellipse(orbit, at, view.orbit_colour);
                    if let Some(img) = view.planets.images.get(look) {
                        let row = DialogStyle::row(img, on.frame(view.planets.frames, view.planets.ticks, 0));
                        self.picture(on, &row, at, Some(size));
                    }
                    labels.push((format!("{name} {number}"), at, [0.784, 0.784, 0.784, 1.0]));
                }
                Kind::Belt => self.draw_belt(on, view, orbit),
            }
            on.say(glyphs, view.number_font.as_deref(), view.orbit_colour, &number, y);
        }

        // --- The outpost or base, and its platforms -----------------------------------
        let place = |p: &Place, away: f32| {
            let b = &bodies.list[p.body];
            let turn = p.quarter as f32 * std::f32::consts::FRAC_PI_2;
            let at = on_orbit(view.orbits[b.orbit], b.angle(seconds) + turn);
            let near = on_orbit([away; 2], p.angle(seconds));
            [at[0] + near[0], at[1] + near[1]]
        };
        let known_rival = self.rival_outpost(def, sys) || matches!(self.base_at(def, sys), Some(Err(_)));
        let i = &view.installations;
        let teal = [0.0, 0.784, 0.784, 1.0];
        let platforms = self.campaign.outposts.iter().find(|o| o.system == sys).map_or(0, |o| o.opps.len());
        let ours: Vec<usize> = match self.look.is_some() {
            true => (0..self.campaign.logistics.facilities.len())
                .filter(|&f| self.campaign.logistics.facilities[f].system == sys)
                .filter(|&f| self.campaign.facility_known(def, f))
                .collect(),
            false => Vec::new(),
        };
        let all = bodies.platforms(platforms + ours.len(), i.per_belt);
        if let Some(img) = i.platform.as_deref().filter(|_| platforms > 0) {
            let label = on.words(&i.label);
            // (The first of the places; the facilities below take the rest.)
            for (k, p) in all.iter().take(platforms).enumerate() {
                let at = place(p, i.distance);
                self.picture(on, img, at, i.sizes[1]);
                labels.push((numbered(&label, k as u32 + 1), at, teal));
            }
        }
        // (A system of nothing but belts has no planet for it: it stands by the star.)
        let home = bodies.home.as_ref().map_or([i.distance * 2.0, 0.0], |h| place(h, i.distance));
        if let Some(owner) = self.owner_name(def, wd, on, sys) {
            if let Some(img) = if known_rival { &i.rival } else { &i.outpost } {
                self.picture(on, img, home, i.sizes[0]);
                labels.push((owner, home, teal));
            }
        }

        // --- The player's facilities, each at a planet or a belt of its own while there are enough
        if let Some(l) = &def.logistics {
            for (&f, p) in ours.iter().zip(all.iter().skip(platforms)) {
                let at = place(p, i.distance);
                self.draw_facility_mark(l, f, on.at(at), on.layout.scale * 1.4);
                self.facility_spots.push((f, on.at(at)));
                let word = wd
                    .details
                    .as_ref()
                    .map_or("", |d| d.name(super::places::state_kind(self.campaign.facility_state(l, f))));
                let name = self.facility_name(def, f).unwrap_or_default();
                labels.push((format!("{name}: {}", on.words(word)), at, teal));
            }
        }

        // --- The gate to Earth, out beyond the planets --------------------------------------
        if self.campaign.gate(def) == Some(sys) {
            let gate = def.logistics.as_ref().and_then(|l| l.trade.gate.as_ref());
            if let (Some(t), Some(g)) = (self.mark_icon(&["gate"]), gate) {
                let far = view.orbits.last().copied().unwrap_or([i.distance * 4.0; 2]);
                let at = on_orbit(far, -std::f32::consts::FRAC_PI_4);
                self.draw_mark(t, on.at(at), on.layout.scale * 5.0, g.color);
                labels.push(("Hyperspace gate".into(), at, teal));
            }
        }

        // --- Places to be seen, each beside its planet (or on its orbit, where there is none) -----
        let id = &self.campaign.systems[sys].id;
        for l in def.map.systems.iter().filter(|d| d.id == *id).flat_map(|d| &d.landmarks) {
            let Some(orbit) = view.orbits.get(l.orbit - 1).copied() else { continue };
            let body = bodies.list.iter().find(|b| b.orbit + 1 == l.orbit);
            let planet = body.map_or([0.0, orbit[1]], |b| on_orbit(orbit, b.angle(seconds)));
            let at = [planet[0] + i.distance, planet[1] - i.distance * 0.6];
            if let Some(t) = self.mark_icon(&[&l.icon]) {
                self.draw_mark(t, on.at(at), on.layout.scale * 1.4, l.color);
            }
            labels.push((l.name.clone(), at, [l.color[0], l.color[1], l.color[2], 1.0]));
        }

        // --- Whoever is there now ------------------------------------------------------
        let planet = bodies.home.as_ref().map_or([0.0, i.distance], |h| place(h, 0.0));
        self.draw_visitors(on, sys, [planet[0], planet[1] + i.fleet]);
        self.system_label(on, wd, &labels, glyphs);
    }

    /// A belt: its asteroids evenly round the orbit, in turn of each size.
    fn draw_belt(&mut self, on: &Scene, view: &SystemView, orbit: [f32; 2]) {
        let b = &view.belts;
        let Some(img) = b.image.as_deref().filter(|_| !b.sizes.is_empty()) else { return };
        let turned = if b.turn > 0.0 { (get_time() / f64::from(b.turn)).fract() as f32 } else { 0.0 };
        for k in 0..b.count {
            let angle = (turned + k as f32 / b.count as f32) * std::f32::consts::TAU;
            // Each is a frame ahead of the one before, so that they do not tumble in step.
            let row = DialogStyle::row(img, on.frame(b.frames, b.ticks, u64::from(k)));
            self.picture(on, &row, on_orbit(orbit, angle), Some(b.sizes[k as usize % b.sizes.len()]));
        }
    }

    /// The squadrons, contacts and ships that are at system `sys`, side by side from `p`.
    fn draw_visitors(&mut self, on: &Scene, sys: usize, p: [f32; 2]) {
        let c = &self.campaign;
        let here = c.systems[sys].pos;
        let is_here = |q: [f32; 2]| (q[0] - here[0]).abs() < 1.0 && (q[1] - here[1]).abs() < 1.0;
        // Ours first, then the rival's. (`marker_tex` holds the map's own icons.)
        let ours = c.craft.iter().filter_map(|k| k.away).filter(|(_, q)| is_here(*q)).count().min(1)
            + c.logistics.convoys.iter().filter(|v| is_here(v.pos)).count()
            + (0..c.bases.len()).filter(|&b| c.bases[b].ship.is_some() && is_here(c.base_pos(b))).count();
        let theirs = c.contacts.iter().filter(|k| k.detected && is_here(k.pos)).count();
        let k = on.layout.scale;
        let second = on.frame(2, 7, 0) == 1;
        for n in 0..(ours + theirs).min(8) {
            let at = on.at([p[0] + n as f32 * 9.0, p[1]]);
            let (icon, plain) = if n < ours {
                (&self.marker_tex[3], Color::new(0.3, 1.0, 0.4, 1.0))
            } else {
                (
                    self.marker_tex[6].as_ref().filter(|_| second).map_or(&self.marker_tex[4], |_| &self.marker_tex[6]),
                    RED,
                )
            };
            match icon {
                Some(t) => {
                    let size = vec2(t.width(), t.height()) * k;
                    let params = DrawTextureParams { dest_size: Some(size), ..Default::default() };
                    draw_texture_ex(t, at.x - size.x / 2.0, at.y - size.y / 2.0, WHITE, params);
                }
                None => draw_rectangle_lines(at.x - 3.0 * k, at.y - 3.0 * k, 6.0 * k, 6.0 * k, 2.0 * k, plain),
            }
        }
    }

    /// The name of what is under the cursor, the map's way (`labels:`): several take turns.
    fn system_label(
        &self,
        on: &Scene,
        wd: &WidgetDef,
        labels: &[(String, [f32; 2], [f32; 4])],
        glyphs: &mut Vec<text::Placed>,
    ) {
        let Some(cfg) = &wd.labels else { return };
        let Some(sheet) = cfg.font.as_deref().and_then(|f| on.ctx.ui.sheet(f)) else { return };
        // The cursor, or `--hover`'s point (for screenshots), from the star.
        let cursor = self.hover.unwrap_or_else(|| {
            let p = (Vec2::from(mouse_position()) - on.layout.offset) / on.layout.scale;
            [p.x, p.y]
        });
        let cursor = [cursor[0] - on.middle[0], cursor[1] - on.middle[1]];
        // The planets are close together: half the map's box.
        let near: Vec<_> =
            labels.iter().filter(|(_, p, _)| maplabel::in_box(*p, cursor, cfg.box_size as f32 * 0.5)).collect();
        let Some((s, p, c)) = near.get(maplabel::turn(near.len(), on.ticks, cfg.cycle)) else { return };
        let (face, s) = (sheet.face(), s.to_uppercase());
        // Measured in the text's own pixels (`labels.size`).
        let px = |v: f32| v / cfg.size;
        let (y, w) = (px(p[1] - cfg.rise as f32), text::width(&face, &s, false) as f32);
        let x = match wd.round {
            true => {
                maplabel::chord_x(px(p[0]), y, w, [0.0; 2], px(wd.rect[2].min(wd.rect[3]) * 0.5), px(cfg.margin as f32))
            }
            false => px(p[0]),
        };
        glyphs.clear();
        let at = ((x + px(on.middle[0])) as i32, (y + px(on.middle[1])) as i32);
        text::draw_text(&face, &s, at.0, at.1, text::Align::Centre, false, glyphs);
        on.ctx.ui.draw_glyphs(sheet, glyphs, &on.layout.resized(cfg.size), colour(*c));
    }
}
