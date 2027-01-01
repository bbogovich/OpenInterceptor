//! # What the star map has besides its stars
//!
//! The picture behind them, which slides less than they do; the lines about the chosen
//! object; and the ball that moves the view. What each looks like is the pack's
//! (`content::screens::starmap`); here is what they show and do.

use super::*;
use crate::content::screens::starmap::{Backdrop, Details};
use crate::content::screens::WidgetDef;
use crate::hud::Layout;

/// The picture behind the map this frame, and the part of it that shows.
pub(super) struct Sky {
    tex: Texture2D,
    part: [f32; 4],
}

impl StrategyScreen {
    /// The corner of the galaxy and its size, map units.
    fn galaxy(&self) -> (Vec2, Vec2) {
        let (mut lo, mut hi) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
        for s in &self.campaign.systems {
            let p = vec2(s.pos[0], s.pos[1]);
            (lo, hi) = (lo.min(p), hi.max(p));
        }
        // (A map of one star, or none, has no size: 1 keeps the divisions defined.)
        (if lo.is_finite() { lo } else { Vec2::ZERO }, (hi - lo).max(Vec2::ONE))
    }

    /// Chooses the part of the backdrop for a map in `r` that shows the point `middle`.
    pub(super) fn set_sky(
        &mut self,
        ctx: &AppContext,
        b: &Option<Backdrop>,
        r: [f32; 4],
        middle: Vec2,
        layout: &Layout,
        pack: usize,
    ) {
        self.sky = b.as_ref().and_then(|b| {
            let tex = self.image(ctx, &b.image, pack)?;
            let (lo, size) = self.galaxy();
            let place = (middle - lo) / size;
            let window = [r[2] / layout.scale, r[3] / layout.scale];
            let part = b.part(window, place.into(), [tex.width(), tex.height()], self.level);
            Some(Sky { tex, part })
        });
    }

    /// Draws the backdrop in the map's window: the rectangle, or the circle in it.
    pub(super) fn draw_sky(&self, r: [f32; 4], round: bool) {
        let Some(Sky { tex, part: [x, y, w, h] }) = &self.sky else { return };
        if !round {
            let params = DrawTextureParams {
                dest_size: Some(vec2(r[2], r[3])),
                source: Some(Rect::new(*x, *y, *w, *h)),
                ..Default::default()
            };
            draw_texture_ex(tex, r[0], r[1], WHITE, params);
            return;
        }
        // A round window: a fan of triangles from the middle, each corner carrying its own
        // place in the picture (0 to 1), so no mask is needed.
        const SIDES: u16 = 96;
        let corner = |v: Vec2| {
            let uv = vec2((x + (v.x * 0.5 + 0.5) * w) / tex.width(), (y + (v.y * 0.5 + 0.5) * h) / tex.height());
            let half = r[2].min(r[3]) * 0.5;
            let p = vec2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5) + v * half;
            Vertex::new(p.x, p.y, 0.0, uv.x, uv.y, WHITE)
        };
        let mut vertices = vec![corner(Vec2::ZERO)];
        vertices.extend(
            (0..SIDES).map(|k| corner(Vec2::from_angle(f32::from(k) / f32::from(SIDES) * std::f32::consts::TAU))),
        );
        let indices = (0..SIDES).flat_map(|k| [0, k + 1, (k + 1) % SIDES + 1]).collect();
        draw_mesh(&Mesh { vertices, indices, texture: Some(tex.clone()) });
    }

    /// Moves the view by `by` map units, kept over the galaxy.
    fn move_view(&mut self, by: Vec2) {
        let Some((at, ..)) = self.main_view else { return };
        let (lo, size) = self.galaxy();
        let at = vec2(at[0], at[1]);
        // Towards the edge at most; a view already outside may come back.
        let to = (at + by).clamp(lo.min(at), (lo + size).max(at));
        self.pan += to - at;
    }

    /// The ball that moves the map: held off its middle, it rolls and the view with it.
    pub(super) fn draw_pan(
        &mut self,
        ctx: &AppContext,
        wd: &WidgetDef,
        layout: &Layout,
        input: &Input,
        pack: usize,
        top: bool,
    ) {
        let Some(p) = &wd.pan else { return };
        let centre = match wd.place {
            Some(crate::content::screens::Place::Centre(c)) => c,
            _ => [wd.rect[0] + wd.rect[2] * 0.5, wd.rect[1] + wd.rect[3] * 0.5],
        };
        let m = [(input.mouse.x - layout.offset.x) / layout.scale, (input.mouse.y - layout.offset.y) / layout.scale];
        let on_ball = p.press(m[0] - centre[0], m[1] - centre[1]);
        if top && input.look_up && p.finder && on_ball.is_some() {
            self.open_finder(ctx, input.mouse);
        }
        let press = on_ball.filter(|_| input.down && top);
        if let Some((_, v)) = press {
            // A system's picture has nowhere to move to: back to the map around it.
            if self.inside_one() {
                self.level -= 1;
            }
            // Design pixels to map units: what one is worth on the map now.
            if let Some((_, half, _)) = self.main_view {
                let unit = half[0] / self.map_half.max(1.0);
                self.move_view(vec2(v[0], v[1]) * unit * get_frame_time());
            }
        }
        let img = crate::content::skin::DialogStyle::row(&p.frames, press.map_or(0, |(k, _)| k));
        if let Some(tex) = self.image_keyed(ctx, &img, pack, img.starts_with("original:")) {
            let (w, h) = (tex.width(), tex.height());
            // A pack's picture may be drawn finer than the design space: its rectangle says how big.
            let (w, h) = if wd.rect[2] > 0.0 { (wd.rect[2], wd.rect[3]) } else { (w, h) };
            let r = layout.rect([centre[0] - w / 2.0, centre[1] - h / 2.0, w, h]);
            let params = DrawTextureParams { dest_size: Some(vec2(r[2], r[3])), ..Default::default() };
            draw_texture_ex(&tex, r[0], r[1], WHITE, params);
        }
    }

    /// What `{object}`, `{class}` and `{owner}` are for the thing chosen on the map. Each is
    /// a kind of `details.names` (`Ok`) or a text as it is (`Err`).
    pub(super) fn describe(&self, def: &StrategyDef, sel: Sel) -> Option<[Result<&'static str, String>; 3]> {
        let c = &self.campaign;
        let kind = |k: &'static str| Ok(k);
        Some(match sel {
            Sel::System(i) => {
                let sys = c.systems.get(i)?;
                if c.bases.iter().any(|b| b.system == i && b.ship.is_none()) {
                    return Some([kind("installation"), kind("base"), kind("own")]);
                }
                let owned = def.outposts.as_ref().and_then(|o| o.owner(i));
                let owner = match c.outposts.iter().any(|o| o.system == i) {
                    // Whose outpost it is, is the system's for good.
                    true => owned.map_or_else(|| kind("settlers"), |o| Err(o.to_string())),
                    false if c.colonies.settled.contains(&i) => kind("settlers"),
                    false => kind("nobody"),
                };
                [kind("star"), Err(sys.class.replace('_', " ")), owner]
            }
            Sel::Contact(id) => {
                let k = c.contacts.iter().find(|k| k.id == id)?;
                match c.is_visitor(id) {
                    true => [kind("visitor"), Err(def.raids[k.raid].name.clone()), kind("unknown")],
                    false => {
                        let raid = &def.raids[k.raid];
                        // (A ship adrift is no strike force, and may be one of the player's.)
                        let what = match (c.hulk(id), raid.capital) {
                            (Some(_), _) => "ship",
                            (None, true) => "strike_force",
                            (None, false) => "rival_squadron",
                        };
                        let whose = if c.hulk(id).is_some_and(|h| h.own) { "own" } else { "rival" };
                        [kind(what), Err(raid.name.clone()), kind(whose)]
                    }
                }
            }
            Sel::Craft(k) => {
                let cr = c.craft.get(k)?;
                [kind("squadron"), Err(def.hulls[cr.hull].name.clone()), kind("own")]
            }
            Sel::Ship(b) => {
                let base = c.bases.get(b)?;
                [kind("ship"), Err(def.base_types[base.base_type].name.clone()), kind("own")]
            }
            Sel::Probe(i) => [kind("probe"), Err(c.probes.list.get(i)?.name.clone()), kind("own")],
            Sel::Convoy(_) | Sel::Flight(_) => {
                let owner = match sel {
                    Sel::Convoy(v) => c.logistics.convoys.get(v)?.owner,
                    Sel::Flight(n) => self.flights.get(n)?.owner,
                    _ => None,
                };
                let l = def.logistics.as_ref();
                let earth = matches!(sel, Sel::Flight(n) if self.flights.get(n).is_some_and(|f| f.earth));
                let gate = l.and_then(|l| l.trade.gate.as_ref()).filter(|_| earth).map(|g| g.carrier.clone());
                let whose = gate.or_else(|| owner.and_then(|k| l?.corporations.get(k)).map(|k| k.name.clone()));
                [kind("squadron"), kind("freighter"), whose.map_or(kind("own"), Err)]
            }
            Sel::Survey(_) => [kind("squadron"), kind("survey"), kind("own")],
            Sel::Facility(f) => {
                let state =
                    c.facility_state(def.logistics.as_ref()?, Some(f).filter(|f| *f < c.logistics.facilities.len())?);
                let x = &c.logistics.facilities[f];
                let l = def.logistics.as_ref()?;
                let whose = match c.owner_of(f) {
                    Some(k) => Err(l.corporations[k].name.clone()),
                    None => kind("own"),
                };
                [Err(l.facility_types[x.ftype].name.clone()), kind(super::places::state_kind(state)), whose]
            }
            Sel::Colony(i) => [kind("colony"), Err(c.colonies.ships.get(i)?.name.clone()), kind("settlers")],
            Sel::Alien(AlienPlace::Base(_)) => [kind("rival_installation"), kind("rival_base"), kind("rival")],
            Sel::Alien(AlienPlace::Outpost(_)) => [kind("rival_installation"), kind("rival_outpost"), kind("rival")],
        })
    }

    /// What the texts call the faction that sent a contact (`factions.<id>.called`). Nothing for a
    /// visitor: who they are is not known.
    fn sender(&self, on: &AppContext, def: &StrategyDef, sel: Sel) -> Option<String> {
        let Sel::Contact(id) = sel else { return None };
        let c = self.campaign.contacts.iter().find(|c| c.id == id && !self.campaign.is_visitor(id))?;
        let rules = &on.content.rules;
        rules.faction(rules.faction_id(&def.raids[c.raid].faction)?).called.clone()
    }

    /// The lines about the chosen object, on the half of the map away from it, a brighter
    /// letter running along each (the original's, 0x43ef74).
    pub(super) fn draw_details(
        &mut self,
        on: &AppContext,
        def: &StrategyDef,
        d: &Details,
        layout: &Layout,
        r: [f32; 4],
    ) {
        let Some(sel) = self.sel else { return };
        let Some(sheet) = d.font.as_deref().and_then(|f| on.ui.sheet(f)) else { return };
        let Some(what) = self.describe(def, sel) else { return };
        let say = |t: &str| on.content.text.resolve(t).unwrap_or_else(|k| k);
        let [object, class, mut owner] = what.map(|w| match w {
            Ok(kind) => say(d.name(kind)),
            Err(text) => say(&text),
        });
        // Not every raider is the rival's: it belongs to whoever sent it, where they have a name.
        if let Some(called) = self.sender(on, def, sel) {
            owner = called;
        }
        let (s, origin) = self.map_view(r);
        let mut at = None;
        self.each_object(def, |q, x, _| {
            if x == sel {
                at = Some(origin.y + q[1] * s);
            }
        });
        let centre = [
            (r[0] + r[2] * 0.5 - layout.offset.x) / layout.scale,
            (r[1] + r[3] * 0.5 - layout.offset.y) / layout.scale,
        ];
        let below = at.is_some_and(|y| y < r[1] + r[3] * 0.5);
        let y0 = if below { centre[1] + d.gap } else { centre[1] - d.gap - d.size[1] };
        let x0 = centre[0] - d.size[0] * 0.5 + 3.0;
        let colour = |c: [f32; 4]| Color::new(c[0], c[1], c[2], c[3]);
        let step = (get_time() * 30.0) as usize;
        for (k, line) in d.lines.iter().enumerate() {
            let mut line = say(line);
            // A text of the original's is only the heading: the answer goes after it.
            if !line.contains('{') {
                line += [" {object}", " {class}", " {owner}"].get(k).copied().unwrap_or("");
            }
            let line = fill(&fill(&fill(&line, "object", &object), "class", &class), "owner", &owner).to_uppercase();
            self.glyphs.clear();
            // On a plate of its own the line keeps inside its width; over the map it has room.
            let (x, y, line) = match d.places.get(k) {
                Some([x, y, w]) => (*x, *y, caption::ellipsize(&sheet.face(), &line, *w as i32)),
                None => (x0, y0 + (k as f32 + 1.0) * d.line_height, line),
            };
            text::draw_text(&sheet.face(), &line, x as i32, y as i32, text::Align::Left, false, &mut self.glyphs);
            on.ui.draw_glyphs(sheet, &self.glyphs, layout, colour(d.colour));
            if let Some(g) = self.glyphs.get(step % self.glyphs.len().max(1)) {
                on.ui.draw_glyphs(sheet, std::slice::from_ref(g), layout, colour(d.bright));
            }
        }
    }
}
