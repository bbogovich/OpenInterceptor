//! # What stands at a star, one by one
//!
//! On the original's map everything at a star lies on the same point, and a click there
//! takes whatever comes first. A map with `objects:` ([`MapLook`]) sets the things at a star
//! apart round it instead, each a target of its own, and shows how far the player's radar
//! and reach go as a veil over the rest. This module works out those places and draws the
//! facilities' marks and the veil; `strategy.rs` draws the rest of the map.

use super::*;
use crate::campaign::outposts::FreighterFlight;
use crate::campaign::threats::{FacilityState, Prey};
use crate::content::logistics::LogisticsDef;
use crate::content::screens::starmap::MapLook;

/// How near a star (screen pixels, times the design scale) something counts as at it.
const NEAR: f32 = 5.0;

/// The `details.names` kind of a facility's state, whose default is its plain name.
pub(super) fn state_kind(state: FacilityState) -> &'static str {
    match state {
        FacilityState::Building(_) => "building",
        FacilityState::Attacked => "attacked",
        FacilityState::Disabled => "disabled",
        FacilityState::Repairing => "repairing",
        FacilityState::Depleted => "depleted",
        FacilityState::Working => "working",
    }
}

/// The colour a facility is marked in.
fn state_colour(state: FacilityState) -> Color {
    match state {
        FacilityState::Building(_) => GRAY,
        FacilityState::Attacked => RED,
        FacilityState::Disabled => Color::new(0.75, 0.25, 0.2, 1.0),
        FacilityState::Repairing => YELLOW,
        FacilityState::Depleted => Color::new(0.55, 0.45, 0.35, 1.0),
        FacilityState::Working => ORANGE,
    }
}

/// Where the `n`th thing at a star stands from it: eight round it, the next eight farther out.
fn round_star(n: usize, apart: f32) -> Vec2 {
    let ring = 1.0 + (n / 8) as f32 * 0.7;
    // From the lower right, where facilities always stood, up and round: right below the star,
    // where an outpost has its mark, comes last.
    let angle = (1.0 - (n % 8) as f32) * std::f32::consts::FRAC_PI_4;
    Vec2::from_angle(angle) * apart * ring
}

/// Whether two places on the map are one (map units; a star map is thousands across).
fn same(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) < 0.5
}

/// The parts of `lo..hi` that none of `spans` covers. (`spans` is put in order.)
fn gaps(lo: f32, hi: f32, spans: &mut [(f32, f32)], mut each: impl FnMut(f32, f32)) {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut from = lo;
    for &(a, b) in spans.iter() {
        if a > from {
            each(from, a.min(hi));
        }
        from = from.max(b);
        if from >= hi {
            return;
        }
    }
    each(from, hi);
}

impl StrategyScreen {
    /// The map's own look, where things are to stand apart: not on the minimap or in the
    /// picture of one system.
    pub(super) fn apart(&self) -> Option<&MapLook> {
        self.look.as_ref().filter(|l| l.apart > 0.0 && !self.minimap && !self.inside_one())
    }

    /// The radius of a star, screen pixels; `k` is the design scale.
    pub(super) fn star_size(&self, k: f32) -> f32 {
        match &self.look {
            Some(l) => l.star * k * self.zoom.sqrt().clamp(0.8, 1.6),
            None => (5.0 * k * self.zoom.sqrt()).clamp(4.0, 12.0),
        }
    }

    /// Everything that can be chosen, as [`StrategyScreen::each_object`], and how far from its
    /// place it is drawn (screen pixels). `s` is the map's scale.
    pub(super) fn each_placed(&self, def: &StrategyDef, s: f32, mut consider: impl FnMut([f32; 2], Sel, f32, Vec2)) {
        let Some(apart) = self.apart().map(|l| l.apart * self.levels.1) else {
            return self.each_object(def, |q, sel, bias| consider(q, sel, bias, Vec2::ZERO));
        };
        let c = &self.campaign;
        let near = NEAR * self.levels.1 / s.max(1e-9);
        // How many stand at each star so far.
        let mut at = vec![0usize; c.systems.len()];
        self.each_object(def, |q, sel, bias| {
            // A squadron is one mark: its first craft stands for all.
            if matches!(sel, Sel::Craft(k) if c.squadron(k).first() != Some(&k)) {
                return;
            }
            let star = match sel {
                Sel::System(_) => None,
                _ if !self.at_rest(def, sel) => None,
                _ => c.systems.iter().position(|x| !x.hidden && (x.pos[0] - q[0]).hypot(x.pos[1] - q[1]) <= near),
            };
            let Some(i) = star else { return consider(q, sel, bias, Vec2::ZERO) };
            at[i] += 1;
            // Measured from the star itself: what is only near it would drift about.
            let star = c.systems[i].pos;
            consider(star, sel, 0.0, round_star(at[i] - 1, apart));
        });
    }

    /// Whether something stays where it is. What only passes a star keeps to its course: set
    /// beside the star for a moment, it and the line to it would jump.
    fn at_rest(&self, def: &StrategyDef, sel: Sel) -> bool {
        let c = &self.campaign;
        match sel {
            Sel::Craft(k) => c.craft[k].away.is_none_or(|(_, pos)| c.way_ahead(def, k).iter().all(|q| same(*q, pos))),
            Sel::Contact(id) => {
                c.contacts.iter().find(|x| x.id == id).is_none_or(|x| x.route.is_empty() && same(x.pos, x.dest))
            }
            Sel::Convoy(v) => c.logistics.convoys[v].route.is_empty(),
            Sel::Flight(_) => false,
            Sel::Survey(i) => {
                let s = &c.logistics.surveys[i];
                !s.returning && same(s.pos, c.systems[s.system].pos)
            }
            Sel::Colony(i) => c.colonies.ships[i].route.is_empty(),
            Sel::Probe(i) => same(c.probes.list[i].pos, c.probes.list[i].dest),
            // (Only ships under way are on the map by themselves.)
            Sel::Ship(_) => false,
            _ => true,
        }
    }

    /// The things drawn away from their place, and how far.
    pub(super) fn shifts(&self, def: &StrategyDef, s: f32) -> Vec<(Sel, Vec2)> {
        let mut out = Vec::new();
        if self.apart().is_some() {
            self.each_placed(def, s, |_, sel, _, by| {
                if by != Vec2::ZERO {
                    out.push((sel, by));
                }
            });
        }
        out
    }

    /// Darkens what the player's radar does not see, and again what no new base could reach,
    /// as strips of the map's window `r`.
    pub(super) fn draw_veil(&self, def: &StrategyDef, at: &dyn Fn([f32; 2]) -> Vec2, s: f32, r: [f32; 4]) {
        let Some(look) = &self.look else { return };
        let c = &self.campaign;
        let mut seen: Vec<(Vec2, f32)> =
            (0..c.bases.len()).map(|b| (at(c.base_pos(b)), c.sensor_range(def, b) * s)).collect();
        seen.extend((0..c.probes.list.len()).map(|p| (at(c.probes.list[p].pos), c.probe_range(def, p) * s)));
        let near: Vec<(Vec2, f32)> =
            c.base_discs(def).unwrap_or_default().into_iter().map(|(p, reach)| (at(p), reach * s)).collect();
        // (Where the radar is the limit, the first veil has shown it already.)
        let unreached = if def.map.base_in_radar { [0.0; 4] } else { look.unreached };
        for (circles, colour) in [(&seen, look.unseen), (&near, unreached)] {
            if colour[3] > 0.0 {
                self.veil_round(circles, Color::new(colour[0], colour[1], colour[2], colour[3]), r);
            }
        }
    }

    /// Fills the window `r` with `colour` outside all of `circles`.
    fn veil_round(&self, circles: &[(Vec2, f32)], colour: Color, r: [f32; 4]) {
        /// The height of a strip, pixels: fine enough for a smooth edge.
        const STRIP: f32 = 2.0;
        let (middle, half) = (vec2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5), r[2].min(r[3]) * 0.5);
        // Half the width of a circle at height `y`, if it reaches so far.
        let half_at = |c: Vec2, rad: f32, y: f32| {
            let d = rad * rad - (y - c.y) * (y - c.y);
            (d > 0.0).then(|| d.sqrt())
        };
        let mut spans = Vec::with_capacity(circles.len());
        for n in 0..(r[3] / STRIP).ceil() as u32 {
            let top = r[1] + n as f32 * STRIP;
            let y = top + STRIP * 0.5;
            let (lo, hi) = match self.map_round {
                true => match half_at(middle, half, y) {
                    Some(w) => (middle.x - w, middle.x + w),
                    None => continue,
                },
                false => (r[0], r[0] + r[2]),
            };
            spans.clear();
            spans.extend(circles.iter().filter_map(|(c, rad)| half_at(*c, *rad, y).map(|w| (c.x - w, c.x + w))));
            gaps(lo, hi, &mut spans, |a, b| draw_rectangle(a, top, b - a, STRIP, colour));
        }
    }

    /// Facility `f`'s mark at `p` (screen): a diamond in the colour of its state, filled as
    /// far as it is whole, with a ring when it is chosen.
    pub(super) fn draw_facility_mark(&self, l: &LogisticsDef, f: usize, p: Vec2, k: f32) {
        let c = &self.campaign;
        let state = c.facility_state(l, f);
        let colour = state_colour(state);
        let q = self.look.as_ref().map_or(3.5, |l| l.mark) * k;
        let left = match state {
            FacilityState::Building(done) => done,
            _ => c.logistics.facilities[f].condition.clamp(0.0, 1.0),
        };
        let ty = &l.facility_types[c.logistics.facilities[f].ftype];
        if let Some(icon) = self.mark_icon(&[&ty.id, ty.role.id()]) {
            // Dim while it is built or broken; it blinks while raiders are at it.
            if state != FacilityState::Attacked || (get_time() * 4.0) as u64 % 2 == 0 {
                self.draw_mark(icon, p, k, [colour.r, colour.g, colour.b]);
            }
            // How whole it is, or how far built, as a bar beneath: only while that is news.
            if left < 0.995 {
                let (w, y) = (q * 2.0, p.y + q + 0.6 * k);
                draw_rectangle(p.x - q, y, w, 0.7 * k, Color { a: 0.3, ..colour });
                draw_rectangle(p.x - q, y, w * left, 0.7 * k, colour);
            }
            if self.sel == Some(Sel::Facility(f)) {
                draw_circle_lines(p.x, p.y, q * 1.3 + k, 1.5, YELLOW);
            }
            return;
        }
        // (It blinks while raiders are at it.)
        if state != FacilityState::Attacked || (get_time() * 4.0) as u64 % 2 == 0 {
            draw_poly(p.x, p.y, 4, q * left, 0.0, Color { a: 0.75, ..colour });
        }
        draw_poly_lines(p.x, p.y, 4, q, 0.0, (0.4 * k).max(1.0), colour);
        if self.sel == Some(Sel::Facility(f)) {
            draw_circle_lines(p.x, p.y, q + 1.5 * k, 1.5, YELLOW);
        }
    }

    /// The first of `kinds` the map has a picture for.
    pub(super) fn mark_icon(&self, kinds: &[&str]) -> Option<&Texture2D> {
        kinds.iter().find_map(|k| self.mark_icons.iter().find(|(n, _)| n == k)).map(|(_, t)| t)
    }

    /// A mark's picture at `p` (screen), as wide as the look says at the design scale `k`.
    pub(super) fn draw_mark(&self, t: &Texture2D, p: Vec2, k: f32, tint: [f32; 3]) {
        let w = self.look.as_ref().map_or(3.5, |l| l.mark) * 2.0 * k;
        let h = w * t.height() / t.width();
        let params = DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() };
        draw_texture_ex(t, p.x - w * 0.5, p.y - h * 0.5, Color::new(tint[0], tint[1], tint[2], 1.0), params);
    }

    /// The length of a freighter's mark, where the map gives them one of their own.
    pub(super) fn freight_mark(&self) -> Option<f32> {
        self.look.as_ref().map(|l| l.ship).filter(|s| *s > 0.0)
    }

    /// A convoy or freighter at `p` on its way to `next` (screen): a hull with a dark edge, in
    /// the colour of whoever flies it, and a wake behind it.
    pub(super) fn draw_freighter(&self, [r, g, b]: [f32; 3], p: Vec2, next: Vec2, k: f32, chosen: bool) {
        let long = self.freight_mark().unwrap_or(4.0) * k * if self.minimap { 0.7 } else { 1.0 };
        let colour = Color::new(r, g, b, 1.0);
        let ahead = (next - p).normalize_or(Vec2::X);
        let side = ahead.perp();
        // Nose, shoulders and stern of the hull, `s` times its size.
        let hull = |s: f32, c: Color| {
            let at = |along: f32, out: f32| p + (ahead * along + side * out) * long * s;
            let (nose, l, r) = (at(0.6, 0.0), at(0.15, 0.28), at(0.15, -0.28));
            let (sl, sr) = (at(-0.5, 0.28), at(-0.5, -0.28));
            draw_triangle(nose, l, r, c);
            draw_triangle(l, r, sl, c);
            draw_triangle(r, sl, sr, c);
        };
        for n in 1..=3 {
            let at = p - ahead * long * (0.5 + 0.35 * n as f32);
            draw_circle(at.x, at.y, long * 0.09, Color { a: 0.7 - 0.18 * n as f32, ..colour });
        }
        hull(1.35, Color::new(0.02, 0.03, 0.08, 0.9));
        hull(1.0, colour);
        if chosen {
            draw_circle_lines(p.x, p.y, long * 0.9 + k, 2.0, YELLOW);
        }
    }

    /// What a convoy is called: by whoever flies it.
    pub(super) fn convoy_name(&self, def: &StrategyDef, owner: Option<usize>) -> String {
        match (owner, &def.logistics) {
            (Some(k), Some(l)) if k < l.corporations.len() => format!("{} freighter", l.corporations[k].name),
            _ => "Supply convoy".into(),
        }
    }

    /// What a convoy on the map is called: the research ship is not a freighter.
    pub(super) fn ship_name(&self, def: &StrategyDef, x: &crate::campaign::logistics::Convoy) -> String {
        use crate::campaign::science::Errand;
        match (x.errand, x.owner, &def.logistics) {
            (Some(Errand::Voyage { .. }), Some(k), Some(l)) if k < l.corporations.len() => {
                format!("{} research ship", l.corporations[k].name)
            }
            _ => self.convoy_name(def, x.owner),
        }
    }

    /// What a convoy carries, and where to.
    pub(super) fn convoy_text(&self, def: &StrategyDef, x: &crate::campaign::logistics::Convoy) -> String {
        use crate::campaign::logistics::Dest;
        let Some(l) = &def.logistics else { return String::new() };
        let what: Vec<String> = x.cargo.iter().map(|(g, n)| format!("{n:.0} {}", l.goods_name(g))).collect();
        let to = match x.to {
            Dest::Base(b) => self.campaign.bases.get(b).map(|b| b.name.clone()),
            Dest::Facility(f) => self.facility_name(def, f),
        };
        // (The ships of the science stations carry no goods the player counts.)
        if let Some(errand) = x.errand {
            use crate::campaign::science::Errand;
            let c = &self.campaign;
            let to = to.unwrap_or_else(|| "its station".into());
            return match errand {
                Errand::Ore => format!("Carrying {} to {to}.", what.join(", ")),
                Errand::Parts => format!("Carrying components to {to}."),
                Errand::Between => format!("Carrying supplies to {to}."),
                Errand::Voyage { goal, until } => {
                    let star = &c.systems[goal].name;
                    let company = match x.vessels {
                        0 => "It flies alone".to_string(),
                        1 => "A freighter flies with it".to_string(),
                        n => format!("{n} freighters fly with it"),
                    };
                    let guard = if x.escorted { ", with rockets of its own as escort" } else { "" };
                    match until {
                        Some(t) if t > c.hours => format!("At work at {star}. {company}{guard}."),
                        Some(_) => format!("On its way from {star} to {to}. {company}{guard}."),
                        None => format!("On its way to study {star}. {company}{guard}."),
                    }
                }
            };
        }
        format!("Carrying {} to {}.", what.join(", "), to.unwrap_or_else(|| "its destination".into()))
    }

    /// What a transport under way is called, and its colour: by whoever flies it.
    pub(super) fn flight_name(&self, def: &StrategyDef, f: &FreighterFlight) -> String {
        match def.logistics.as_ref().and_then(|l| l.trade.gate.as_ref()).filter(|_| f.earth) {
            Some(g) => format!("{} freighter", g.carrier),
            None => self.convoy_name(def, f.owner),
        }
    }

    pub(super) fn flight_colour(def: &StrategyDef, f: &FreighterFlight) -> [f32; 3] {
        let Some(l) = &def.logistics else { return [1.0; 3] };
        l.trade.gate.as_ref().filter(|_| f.earth).map_or_else(|| l.colour_of(f.owner), |g| g.color)
    }

    /// Where a transport comes from and goes to, and when it is there.
    pub(super) fn flight_text(&self, def: &StrategyDef, f: &FreighterFlight) -> String {
        let c = &self.campaign;
        let left = crate::campaign::traffic::span((f.arrive - c.hours).max(0.0));
        let from = if f.earth { "Earth" } else { c.systems[f.from].name.as_str() };
        if let Some(i) = f.sold {
            return format!("{} from {from}, sold to Earth: at the gate in {left}.", def.items[i].name);
        }
        match f.site {
            Some(s) => {
                let to = self.facility_name(def, s).unwrap_or_default();
                format!("Materials from {from}, for {to}: there in {left}.")
            }
            None => {
                let to = c.bases.get(f.base).map_or("a base", |b| b.name.as_str());
                format!("Our order from {from}, for {to}: there in {left}.")
            }
        }
    }

    /// What a facility is called.
    pub(super) fn facility_name(&self, def: &StrategyDef, f: usize) -> Option<String> {
        let l = def.logistics.as_ref()?;
        (f < self.campaign.logistics.facilities.len()).then(|| self.campaign.facility_title(l, f))
    }

    /// The box of facility `f`: how it stands, what it holds, and help when it is attacked.
    pub(super) fn facility_info(&self, def: &StrategyDef, f: usize) -> (String, String, Vec<(String, Act)>) {
        let c = &self.campaign;
        let (Some(l), Some(x), Some(name)) =
            (&def.logistics, c.logistics.facilities.get(f), self.facility_name(def, f))
        else {
            return ("Facility lost".into(), String::new(), Vec::new());
        };
        let state = c.facility_state(l, f);
        let word = crate::content::screens::starmap::detail_default(state_kind(state));
        let mut text = match state {
            FacilityState::Building(done) => {
                let days = (x.ready_at - c.hours) / 24.0;
                format!("{word}: {:.0} % done, {days:.1} days to go.", done * 100.0)
            }
            _ => format!("{word}."),
        };
        if x.condition < 0.999 {
            text += &format!(" Condition: {:.0} %.", x.condition * 100.0);
        }
        let stock: Vec<String> =
            (x.store.iter().filter(|(_, n)| *n >= 0.5)).map(|(g, n)| format!("{:.0} {}", n, l.goods_name(g))).collect();
        if !stock.is_empty() {
            text += &format!(" In store: {}.", stock.join(", "));
        }
        if l.facility_types[x.ftype].role == crate::content::logistics::Role::Mining {
            let left: Vec<String> = (l.systems[x.system].deposits.iter())
                .zip(&c.logistics.reserves[x.system])
                .map(|(d, r)| {
                    let much = r.map_or("plenty of".into(), |r| format!("{r:.0}"));
                    format!("{much} {}", l.goods_name(&d.resource))
                })
                .collect();
            if !left.is_empty() {
                text += &format!(" Left to dig: {}.", left.join(". Left to dig: "));
            }
        }
        if let Some(site) = &x.site {
            let stock: Vec<String> = site.stock.iter().map(|(i, n)| format!("{n} x {}", def.items[*i].name)).collect();
            if !stock.is_empty() {
                text += &format!(" For sale: {}.", stock.join(", "));
            }
            if let Some((i, n, h)) = site.making {
                text += &format!(" Making {n} x {}, {:.0} hours to go.", def.items[i].name, h.ceil());
            }
            if site.guards > 0 {
                text += &format!(" Fighters: {}.", site.guards);
            }
            text += &format!(" Reputation of the Guard: {:.0} of 100.", c.reputation(l, site.owner));
        }
        let (more, acts) = self.threat_info(x.raider, x.condition);
        (format!("{name}, {}", c.systems[x.system].name), text + &more, acts)
    }

    /// What to say of something raiders are after, and the order that sends help.
    pub(super) fn threat_info(&self, raider: Option<u32>, condition: f32) -> (String, Vec<(String, Act)>) {
        let Some(id) = raider.filter(|id| self.campaign.contacts.iter().any(|c| c.id == *id)) else {
            return (String::new(), Vec::new());
        };
        let text = match self.campaign.besieging(id) {
            true => format!(" Raiders are attacking it: {:.0} % is left.", condition * 100.0),
            false => " Raiders are on their way to it.".into(),
        };
        (text, vec![("Send help".into(), Act::Intercept(id))])
    }

    /// What raiders `id` are doing, for their own box; `None` for any other contact.
    pub(super) fn raider_info(&self, def: &StrategyDef, id: u32) -> Option<String> {
        let c = &self.campaign;
        let arrives = |k: &crate::campaign::Contact| c.hours_out(def, k).ceil();
        let k = c.contacts.iter().find(|k| k.id == id)?;
        let Some(prey) = c.prey_of(id) else {
            // Raiders after a base, a colony or a system.
            if let Some((b, left)) = c.siege_of(id) {
                return Some(format!("Attacking {}: they strike in {:.0} hours.", c.bases[b].name, left.ceil()));
            }
            if !c.course_known(def, k) {
                return Some("On a lane we have not charted: where to, we cannot tell.".into());
            }
            return c
                .on_its_way(def, id)
                .then(|| format!("Making for {}, there in {:.0} hours.", c.aim(def, id), arrives(k)));
        };
        if !c.course_known(def, k) && !c.besieging(id) {
            return Some("On a lane we have not charted: where to, we cannot tell.".into());
        }
        let name = c.prey_name(def, prey);
        let left = match prey {
            Prey::Facility(f) => c.logistics.facilities[f].condition,
            Prey::Convoy(v) => c.logistics.convoys[v].condition,
            Prey::Survey(s) => c.logistics.surveys[s].condition,
            Prey::Colony(k) => c.colonies.ships[k].condition,
        };
        Some(match c.besieging(id) {
            true => format!("Attacking {name}: {:.0} % is left.", left * 100.0),
            false => format!("Making for {name}, there in {:.0} hours.", arrives(k)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_no_circle_covers_is_left() {
        let rest = |spans: &[(f32, f32)]| {
            let mut out = Vec::new();
            gaps(0.0, 10.0, &mut spans.to_vec(), |a, b| out.push((a, b)));
            out
        };
        assert_eq!(rest(&[]), [(0.0, 10.0)]);
        assert_eq!(rest(&[(6.0, 8.0), (2.0, 4.0), (3.0, 5.0)]), [(0.0, 2.0), (5.0, 6.0), (8.0, 10.0)]);
        assert!(rest(&[(-1.0, 11.0)]).is_empty());
    }

    #[test]
    fn things_at_a_star_stand_apart() {
        let all: Vec<Vec2> = (0..12).map(|n| round_star(n, 10.0)).collect();
        for (k, a) in all.iter().enumerate() {
            assert!(a.length() > 9.9, "none on the star");
            assert!(all[..k].iter().all(|b| a.distance(*b) > 6.0), "{k} is on another");
        }
    }
}
