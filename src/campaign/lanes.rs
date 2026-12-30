//! # Charted lanes: which ways between the stars the player knows
//!
//! On a map with `travel: lanes` ships fly from star to star along its lanes. When the map is
//! also `uncharted:`, the player starts with only some of them on the chart:
//!
//! - those that meet at a base or a finished facility, the companies' facilities included:
//!   whoever lives at a star knows the ways out of it;
//! - those a probe finds: it has to stand at a star until a share of its life
//!   (`probes.charts_after`) is over.
//!
//! The player's own ships fly only by charted lanes ([`Campaign::own_route`]). Raiders and the
//! companies have charts of their own and use every lane ([`Campaign::lane_route`]). A lane that
//! is `secret:` is the rival's alone: nobody else ever flies it or learns of it. Nor does the map
//! give it away: a contact on such a lane is out of sight ([`Campaign::in_sight`]), and the line
//! ahead of one ends where its secret way begins ([`Campaign::way_shown`]).
//!
//! Whoever flies by lanes stays on them all the way, also when what it is after is itself on
//! the move: [`Campaign::course`] leads from one point of the map to another by the stars
//! between them, and [`Campaign::pursue`] says how a squadron goes on after a contact. A craft
//! whose engine needs no lanes (`items.<id>.off_lanes`) simply flies straight.

use super::{distance, Campaign, Contact, Event, NoticeKind};
use crate::content::strategy::{StrategyDef, Travel};

/// The length of the way from `from` through `stops`, map units.
pub(super) fn length(from: [f32; 2], stops: impl IntoIterator<Item = [f32; 2]>) -> f32 {
    let mut at = from;
    // (`replace` puts the next stop into `at` and hands back the one before it.)
    stops.into_iter().map(|p| distance(std::mem::replace(&mut at, p), p)).sum()
}

/// How near a point must be to a lane, or to a star, to count as on it, map units. (Points on
/// the way are rounded a little at every step.)
const ON: f32 = 3.0;

/// The distance from `p` to the straight line between `a` and `b`.
fn off_line(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let along = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-6);
    let t = along.clamp(0.0, 1.0);
    distance(p, [a[0] + dx * t, a[1] + dy * t])
}

/// How a squadron goes on after its contact.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Pursuit {
    /// Straight at it: they are on one lane, or at one star.
    Straight,
    /// By these stars first.
    By(Vec<[f32; 2]>),
    /// It cannot be reached now: stay here.
    Wait,
}

impl Campaign {
    /// Whether anything on this map keeps to lanes.
    pub(super) fn by_lanes(def: &StrategyDef) -> bool {
        def.map.travel == Travel::Lanes
    }

    /// Whether lane `l` is one that others than the rival may fly.
    fn lane_public(def: &StrategyDef, l: usize) -> bool {
        !def.map.secret_lanes.contains(&l)
    }

    /// Whether no lane leads to system `s`, as far as anyone but the rival knows.
    pub fn off_the_lanes(&self, def: &StrategyDef, s: usize) -> bool {
        Self::by_lanes(def)
            && !def.map.lanes.is_empty()
            && !(0..def.map.lanes.len())
                .any(|l| Self::lane_public(def, l) && self.lane_ends(def, l).is_some_and(|(a, b)| a == s || b == s))
    }

    /// Whether craft `k` flies without lanes: something it carries lets it (`off_lanes`).
    pub fn needs_no_lanes(&self, def: &StrategyDef, k: usize) -> bool {
        self.craft.get(k).is_some_and(|c| c.fit.iter().any(|(_, i)| def.items[*i].off_lanes))
    }

    /// Whether `squad` flies straight: on a map without lanes, or when every craft of it can. (It
    /// stays together, so one that needs lanes keeps the others on them.)
    pub(super) fn flies_straight(&self, def: &StrategyDef, squad: &[usize]) -> bool {
        !Self::by_lanes(def) || (!squad.is_empty() && squad.iter().all(|&k| self.needs_no_lanes(def, k)))
    }

    /// The stars from which the point `p` is reached by the lanes `open` allows, and how far it
    /// is from each: a star itself, or both ends of the lane it is on. Empty in open space.
    fn ends(&self, def: &StrategyDef, p: [f32; 2], open: &dyn Fn(usize) -> bool) -> Vec<(usize, f32)> {
        let near = self.nearest_system(p);
        if self.systems.get(near).is_some_and(|s| distance(s.pos, p) <= ON) {
            return vec![(near, 0.0)];
        }
        let off = |l: usize| {
            let (a, b) = self.lane_ends(def, l)?;
            let d = off_line(p, self.systems[a].pos, self.systems[b].pos);
            (d <= ON).then_some((a, b, d))
        };
        let on = (0..def.map.lanes.len()).filter(|&l| open(l)).filter_map(off).min_by(|x, y| x.2.total_cmp(&y.2));
        on.map_or(Vec::new(), |(a, b, _)| [a, b].map(|s| (s, distance(self.systems[s].pos, p))).to_vec())
    }

    /// Whether the points `p` and `q` are at one star or on one lane that `open` allows.
    fn one_lane(&self, def: &StrategyDef, p: [f32; 2], q: [f32; 2], open: &dyn Fn(usize) -> bool) -> bool {
        distance(p, q) <= ON
            || (0..def.map.lanes.len()).filter(|&l| open(l)).filter_map(|l| self.lane_ends(def, l)).any(|(a, b)| {
                let (a, b) = (self.systems[a].pos, self.systems[b].pos);
                off_line(p, a, b) <= ON && off_line(q, a, b) <= ON
            })
    }

    /// The stars to pass on the shortest way from point to point by the lanes `open` allows
    /// (`to` itself is not one of them). `None`: there is no such way.
    fn way_by(
        &self,
        def: &StrategyDef,
        from: [f32; 2],
        to: [f32; 2],
        open: &dyn Fn(usize) -> bool,
    ) -> Option<Vec<[f32; 2]>> {
        if self.one_lane(def, from, to, open) {
            return Some(Vec::new());
        }
        let (starts, goals) = (self.ends(def, from, open), self.ends(def, to, open));
        let mut best: Option<(f32, Vec<[f32; 2]>)> = None;
        for &(a, before) in &starts {
            for &(b, after) in &goals {
                let Some(between) = self.route_by(def, a, b, open) else { continue };
                let start = self.systems[a].pos;
                let far = before + length(start, between.iter().copied()) + after;
                if best.as_ref().is_some_and(|(d, _)| *d <= far) {
                    continue;
                }
                let mut stops = Vec::new();
                if before > ON {
                    stops.push(start);
                }
                stops.extend(between);
                if after <= ON {
                    stops.pop(); // that is `to`
                }
                best = Some((far, stops));
            }
        }
        best.map(|(_, stops)| stops)
    }

    /// The way of the player's ships from point to point: the stars before `to`. From or to a
    /// place in open space it leads by the nearest star; where the chart has no way, by whatever
    /// lanes there are.
    pub(super) fn course(&self, def: &StrategyDef, straight: bool, from: [f32; 2], to: [f32; 2]) -> Vec<[f32; 2]> {
        if straight {
            return Vec::new();
        }
        if let Some(way) = self.way_by(def, from, to, &|l| self.lane_known(def, l)) {
            return way;
        }
        let (a, b) = (self.nearest_system(from), self.nearest_system(to));
        if a == b {
            return Vec::new();
        }
        let mut way = vec![self.systems[a].pos];
        way.extend(self.own_route(def, a, b));
        way.retain(|p| distance(*p, from) > ON && distance(*p, to) > ON);
        way
    }

    /// The way of the rival's flights from point to point, by any lane: the stars before `to`.
    pub(super) fn rival_course(&self, def: &StrategyDef, from: [f32; 2], to: [f32; 2]) -> Vec<[f32; 2]> {
        if !Self::by_lanes(def) {
            return Vec::new();
        }
        self.way_by(def, from, to, &|_| true).unwrap_or_else(|| self.course(def, false, from, to))
    }

    /// Whether the rival can fly from system `from` to `to`.
    pub(super) fn rival_reaches(&self, def: &StrategyDef, from: usize, to: usize) -> bool {
        self.route_by(def, from, to, |_| true).is_some()
    }

    /// How a squadron at `pos`, without stars left to pass, goes on after the contact `c`.
    pub(super) fn pursue(&self, def: &StrategyDef, straight: bool, pos: [f32; 2], c: &Contact) -> Pursuit {
        let known = |l: usize| self.lane_known(def, l);
        // Out of sight, nobody can fly at it: finish the leg, then wait for it to come out.
        let hidden = self.out_of_sight(def, c);
        if straight && hidden {
            return Pursuit::Wait;
        }
        if straight || (!hidden && self.one_lane(def, pos, c.pos, &known)) {
            return Pursuit::Straight;
        }
        if let Some(way) = self.way_by(def, pos, c.pos, &known).filter(|w| !w.is_empty()) {
            return Pursuit::By(way);
        }
        // (On a map whose lanes are all known, a star without one is a straight hop away.)
        if !def.map.uncharted && self.off_the_lanes(def, self.nearest_system(c.pos)) {
            return Pursuit::Straight;
        }
        let near = self.nearest_system(c.pos);
        let star = self.systems[near].pos;
        // Something that lies still in open space: by way of the nearest star, then over to it.
        let lies = c.leaves_at.is_some() && self.ends(def, c.pos, &|_| true).is_empty();
        if lies && self.one_lane(def, pos, star, &known) {
            return if distance(pos, star) <= ON { Pursuit::Straight } else { Pursuit::By(vec![star]) };
        }
        if let Some(mut way) = self.way_by(def, pos, star, &known).filter(|_| lies) {
            way.push(star);
            return Pursuit::By(way);
        }
        // Not left hanging between two stars.
        let ends = self.ends(def, pos, &|_| true);
        match ends.iter().min_by(|a, b| a.1.total_cmp(&b.1)) {
            Some(&(s, far)) if far > ON => Pursuit::By(vec![self.systems[s].pos]),
            _ => Pursuit::Wait,
        }
    }

    /// Whether the straight way from `p` to `q` is a secret lane, or part of one.
    fn secret_way(&self, def: &StrategyDef, p: [f32; 2], q: [f32; 2]) -> bool {
        distance(p, q) > ON
            && self.one_lane(def, p, q, &|l| !Self::lane_public(def, l))
            && !self.one_lane(def, p, q, &|l| Self::lane_public(def, l))
    }

    /// Whether contact `c` is where the player may not learn that anybody can be: under way on a
    /// secret lane, or at a star that is still hidden. It is known by the leg it is flying, so
    /// one that crosses an ordinary lane there does not flash up.
    pub(super) fn out_of_sight(&self, def: &StrategyDef, c: &Contact) -> bool {
        // Without lanes there are no secrets: a contact at a star the player has not found yet (a
        // black hole of the `interceptor` map) is detected like any other.
        if !Self::by_lanes(def) {
            return false;
        }
        let near = self.nearest_system(c.pos);
        match self.systems.get(near) {
            Some(s) if distance(s.pos, c.pos) <= ON => s.hidden,
            _ => self.secret_way(def, c.pos, c.route.first().copied().unwrap_or(c.dest)),
        }
    }

    /// Whether the player sees contact `c` on the map now: the sensors have found it, and it is
    /// not on a secret lane. It shows again when it comes out at a star.
    pub fn in_sight(&self, def: &StrategyDef, c: &Contact) -> bool {
        c.detected && !self.out_of_sight(def, c)
    }

    /// The way ahead of contact `c` as the map may show it: up to where a secret lane begins.
    pub fn way_shown(&self, def: &StrategyDef, c: &Contact) -> Vec<[f32; 2]> {
        let mut at = c.pos;
        let stops = c.route.iter().copied().chain(std::iter::once(c.dest));
        stops
            .take_while(|&p| {
                // Nor does the map tell where a lane goes that the player has not found. (What
                // needs no lane, as the visitors, has no such secret.)
                let found = |l: usize| self.lane_known(def, l);
                let known = self.one_lane(def, at, p, &found)
                    || !self.one_lane(def, at, p, &|l| Self::lane_public(def, l) && !found(l));
                let shown = known && !self.secret_way(def, at, p);
                at = p;
                shown
            })
            .collect()
    }

    /// Whether a squadron at `pos` would now fly straight at the point `at`, for the line drawn
    /// ahead of it.
    pub(super) fn straight_on(&self, def: &StrategyDef, pos: [f32; 2], at: [f32; 2]) -> bool {
        !Self::by_lanes(def) || self.one_lane(def, pos, at, &|l| self.lane_known(def, l))
    }

    /// Where a squadron that is to watch the point `to` can stand: on a map with lanes, on one of
    /// them or at the nearest star.
    pub(super) fn post(&self, def: &StrategyDef, straight: bool, to: [f32; 2]) -> [f32; 2] {
        if straight || self.systems.is_empty() || !self.ends(def, to, &|l| self.lane_known(def, l)).is_empty() {
            return to;
        }
        self.systems[self.nearest_system(to)].pos
    }

    /// The points of the lanes that are `away` map units from `at` by lane, or the farthest stars
    /// when none is that far. Empty when `at` is on no lane.
    pub(super) fn lane_points(&self, def: &StrategyDef, at: [f32; 2], away: f32) -> Vec<[f32; 2]> {
        let public = |l: usize| Self::lane_public(def, l);
        let starts = self.ends(def, at, &public);
        if !Self::by_lanes(def) || starts.is_empty() || away <= ON {
            return Vec::new();
        }
        let far = |s: usize| {
            let by = |&(a, d): &(usize, f32)| Some(d + length(self.systems[a].pos, self.route_by(def, a, s, public)?));
            starts.iter().filter_map(by).min_by(f32::total_cmp)
        };
        let dist: Vec<Option<f32>> = (0..self.systems.len()).map(far).collect();
        let mut out = Vec::new();
        for (u, v) in (0..def.map.lanes.len()).filter(|&l| public(l)).filter_map(|l| self.lane_ends(def, l)) {
            let (Some(du), Some(dv)) = (dist[u], dist[v]) else { continue };
            let (a, b) = (self.systems[u].pos, self.systems[v].pos);
            let len = distance(a, b).max(1e-6);
            // (The place `at` is on has its two halves: counted from the stars, they do not hold.)
            if off_line(at, a, b) <= ON && starts.len() > 1 {
                continue;
            }
            for (d, p, q) in [(du, a, b), (dv, b, a)] {
                let t = (away - d) / len;
                // Past the middle of the way round the other end is nearer.
                if (0.0..=1.0).contains(&t) && away <= (du + dv + len) / 2.0 + 1.0 {
                    out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
                }
            }
        }
        if starts.len() > 1 {
            for &(s, d) in starts.iter().filter(|(_, d)| *d >= away) {
                let (p, t) = (self.systems[s].pos, away / d.max(1e-6));
                out.push([at[0] + (p[0] - at[0]) * t, at[1] + (p[1] - at[1]) * t]);
            }
        }
        if out.is_empty() {
            let end = (0..dist.len()).filter_map(|s| Some((s, dist[s]?))).max_by(|x, y| x.1.total_cmp(&y.1));
            out.extend(end.map(|(s, _)| self.systems[s].pos));
        }
        out
    }

    /// The map's lane `l` as the two systems it joins (`None`: one of them is not on this map).
    pub fn lane_ends(&self, def: &StrategyDef, l: usize) -> Option<(usize, usize)> {
        let (a, b) = def.map.lanes.get(l)?;
        let index = |id: &str| self.systems.iter().position(|s| s.id == id);
        Some((index(a)?, index(b)?))
    }

    /// Whether the player knows lane `l`.
    pub fn lane_known(&self, def: &StrategyDef, l: usize) -> bool {
        Self::lane_public(def, l) && (!def.map.uncharted || self.charted.contains(&l))
    }

    /// Whether a lane the player does not know leads from system `s`, as far as anyone can
    /// tell: hidden stars give nothing away.
    pub fn has_uncharted(&self, def: &StrategyDef, s: usize) -> bool {
        (0..def.map.lanes.len()).filter(|&l| Self::lane_public(def, l)).any(|l| {
            let ends = self.lane_ends(def, l).filter(|&(a, b)| a == s || b == s);
            ends.is_some_and(|(a, b)| !self.lane_known(def, l) && !self.systems[a].hidden && !self.systems[b].hidden)
        })
    }

    /// Puts the lanes that meet at system `s` on the chart; returns how many the player can
    /// see are new.
    pub(super) fn chart(&mut self, def: &StrategyDef, s: usize) -> usize {
        let mut new = 0;
        for l in (0..def.map.lanes.len()).filter(|&l| Self::lane_public(def, l)) {
            let Some((a, b)) = self.lane_ends(def, l).filter(|&(a, b)| a == s || b == s) else { continue };
            let seen = !self.systems[a].hidden && !self.systems[b].hidden;
            if self.charted.insert(l) && seen {
                new += 1;
            }
        }
        new
    }

    /// Puts one lane of system `s` on the chart that the player can see is new; returns the
    /// system it leads to.
    fn chart_one(&mut self, def: &StrategyDef, s: usize) -> Option<usize> {
        let mut found = Vec::new();
        for l in (0..def.map.lanes.len()).filter(|&l| !self.lane_known(def, l) && Self::lane_public(def, l)) {
            let Some((a, b)) = self.lane_ends(def, l).filter(|&(a, b)| a == s || b == s) else { continue };
            if !self.systems[a].hidden && !self.systems[b].hidden {
                found.push((l, if a == s { b } else { a }));
            }
        }
        // (`min` because a roll of exactly 1 would point past the end.)
        let pick = ((self.roll() * found.len() as f32) as usize).min(found.len().checked_sub(1)?);
        self.charted.insert(found[pick].0);
        Some(found[pick].1)
    }

    /// A survey ship has been all over system `s`: every lane there goes on the chart
    /// (`logistics.survey_charts`). Returns how many are new.
    pub(super) fn survey_lanes(&mut self, def: &StrategyDef, s: usize) -> usize {
        let charts = def.logistics.as_ref().is_some_and(|l| l.survey_charts);
        if charts && def.map.uncharted {
            self.chart(def, s)
        } else {
            0
        }
    }

    /// Whether the player can tell where contact `c` is going: every lane it still flies is on
    /// their chart.
    pub fn course_known(&self, def: &StrategyDef, c: &Contact) -> bool {
        if !Self::by_lanes(def) || !def.map.uncharted {
            return true;
        }
        let ahead = c.route.iter().copied().chain(std::iter::once(c.dest));
        self.way_shown(def, c).len() == ahead.count()
    }

    /// Brings the chart up to date: what the bases, the facilities and the probes know.
    pub(super) fn chart_lanes(&mut self, def: &StrategyDef, events: &mut Vec<Event>) {
        if !def.map.uncharted {
            return;
        }
        let bases = self.bases.iter().filter(|b| b.ship.is_none() && b.ready_at <= self.hours).map(|b| b.system);
        // (The scientists do not share their charts.)
        let science = def.logistics.as_ref().and_then(|l| l.science.as_ref()).map(|s| s.corporation);
        let ours = |f: &&super::logistics::Facility| {
            f.ready_at <= self.hours && (science.is_none() || f.site.as_ref().map(|s| s.owner) != science)
        };
        let sites = self.logistics.facilities.iter().filter(ours).map(|f| f.system);
        let homes: Vec<usize> = bases.chain(sites).collect();
        for s in homes {
            self.chart(def, s);
        }
        // The way the ships from Earth take to the first base is on every chart.
        if let (Some(gate), Some(home)) = (self.gate(def), self.bases.first().map(|b| b.system)) {
            let mut at = self.systems[gate].pos;
            for next in self.lane_route(def, gate, home) {
                let joins = |&l: &usize| {
                    self.lane_ends(def, l).is_some_and(|(a, b)| {
                        let (a, b) = (self.systems[a].pos, self.systems[b].pos);
                        (a, b) == (at, next) || (b, a) == (at, next)
                    })
                };
                if let Some(l) = (0..def.map.lanes.len()).find(joins) {
                    self.charted.insert(l);
                }
                at = next;
            }
        }
        let Some(rules) = def.probes.as_ref() else { return };
        for p in 0..self.probes.list.len() {
            let x = &self.probes.list[p];
            let there = x.corner.is_some() || x.pos == x.dest;
            if !there || x.caught || self.hours < x.charts_at(rules.charts_after) {
                continue;
            }
            let (near, dest, name, done) = (self.probe_range(def, p), x.dest, x.name.clone(), x.charted);
            let stars: Vec<usize> =
                (0..self.systems.len()).filter(|&s| distance(self.systems[s].pos, dest) <= near).collect();
            if let Some(most) = rules.charts {
                // It can follow only so many: from the star it was sent to first, then the others.
                let mut stars = stars;
                stars.sort_by(|&a, &b| {
                    distance(self.systems[a].pos, dest).total_cmp(&distance(self.systems[b].pos, dest))
                });
                for _ in done..most {
                    let Some((s, to)) = stars.iter().find_map(|&s| Some((s, self.chart_one(def, s)?))) else { break };
                    self.probes.list[p].charted += 1;
                    let (from, to) = (&self.systems[s].name, &self.systems[to].name);
                    let text = format!("{name} has charted a hyperspace lane from {from} to {to}");
                    self.notice(text, NoticeKind::Other, events);
                }
                continue;
            }
            for s in stars {
                let new = self.chart(def, s);
                if new > 0 {
                    let what =
                        if new == 1 { "a new hyperspace lane".into() } else { format!("{new} new hyperspace lanes") };
                    let text = format!("{name} has charted {what} at {}", self.systems[s].name);
                    self.notice(text, NoticeKind::Other, events);
                }
            }
        }
    }

    /// Whether a probe out there will still chart lanes: the hour it does, if so.
    pub fn probe_charts_at(&self, def: &StrategyDef, p: usize) -> Option<f64> {
        let rules = def.probes.as_ref().filter(|_| def.map.uncharted)?;
        let x = self.probes.list.get(p)?;
        let at = x.charts_at(rules.charts_after);
        let near = self.probe_range(def, p);
        let fresh = |s: usize| {
            distance(self.systems[s].pos, x.dest) <= near && !self.systems[s].hidden && self.has_uncharted(def, s)
        };
        let more = rules.charts.is_none_or(|most| x.charted < most);
        (more && !x.caught && at > self.hours && (0..self.systems.len()).any(fresh)).then_some(at)
    }

    /// The player's way from system `from` to `to` by charted lanes (`None`: there is none).
    pub fn charted_route(&self, def: &StrategyDef, from: usize, to: usize) -> Option<Vec<[f32; 2]>> {
        self.route_by(def, from, to, |l| self.lane_known(def, l))
    }

    /// The way the player's own ships fly from system `from` to `to`: by charted lanes. (One
    /// that is somehow beyond them comes back by whatever lanes there are.)
    pub fn own_route(&self, def: &StrategyDef, from: usize, to: usize) -> Vec<[f32; 2]> {
        self.charted_route(def, from, to).unwrap_or_else(|| self.lane_route(def, from, to))
    }

    /// Whether the player's ships can get from system `from` to `to`; if not, why not.
    pub(super) fn can_travel(&self, def: &StrategyDef, from: usize, to: usize) -> Result<(), String> {
        if !Self::by_lanes(def) || !def.map.uncharted || self.charted_route(def, from, to).is_some() {
            return Ok(());
        }
        let name = &self.systems[to].name;
        Err(match self.off_the_lanes(def, to) {
            true => format!("no hyperspace lane leads to {name}: only an engine that needs none gets there"),
            false => format!("no charted lane leads to {name}: a probe there can find one"),
        })
    }

    /// Whether a squadron at the point `from` can get to the point `to` by the lanes on the
    /// chart; if not, why not.
    pub(super) fn can_reach(&self, def: &StrategyDef, from: [f32; 2], to: [f32; 2]) -> Result<(), String> {
        if !Self::by_lanes(def)
            || !def.map.uncharted
            || self.way_by(def, from, to, &|l| self.lane_known(def, l)).is_some()
        {
            return Ok(());
        }
        let near = self.nearest_system(to);
        self.can_travel(def, self.nearest_system(from), near)?;
        // The star is known, but not the lane this is on.
        match self.ends(def, to, &|_| true).len() {
            0 | 1 => Ok(()),
            _ => Err("no charted lane leads there: a probe at the star next to it can find one".into()),
        }
    }

    /// Whether any base of the player's has a charted way to system `s`.
    pub(super) fn on_the_chart(&self, def: &StrategyDef, s: usize) -> Result<(), String> {
        let homes: Vec<usize> = self.bases.iter().filter(|b| b.ship.is_none()).map(|b| b.system).collect();
        if homes.is_empty() || homes.iter().any(|&h| self.can_travel(def, h, s).is_ok()) {
            return Ok(());
        }
        self.can_travel(def, homes[0], s)
    }

    /// How far a craft flies from the point `from` to the point `to`, map units; `straight`: it
    /// needs no lanes.
    pub(super) fn way_between(&self, def: &StrategyDef, straight: bool, from: [f32; 2], to: [f32; 2]) -> f32 {
        length(from, self.course(def, straight, from, to).into_iter().chain(std::iter::once(to)))
    }

    /// A save from before lanes were charted: the player keeps the ways to all that is theirs,
    /// besides what bases, facilities and probes know.
    pub(super) fn chart_old_save(&mut self, def: &StrategyDef) {
        if !def.map.uncharted {
            return;
        }
        let Some(home) = self.bases.iter().find(|b| b.ship.is_none()).map(|b| b.system) else { return };
        let bases = self.bases.iter().map(|b| b.system);
        let sites = self.logistics.facilities.iter().filter(|f| f.site.is_none()).map(|f| f.system);
        for s in bases.chain(sites).collect::<Vec<_>>() {
            let mut at = home;
            for p in self.lane_route(def, home, s) {
                let next = self.nearest_system(p);
                let joins = |&l: &usize| self.lane_ends(def, l).is_some_and(|e| e == (at, next) || e == (next, at));
                if let Some(l) = (0..def.map.lanes.len()).find(joins) {
                    self.charted.insert(l);
                }
                at = next;
            }
        }
        self.chart_lanes(def, &mut Vec::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::Ruleset;

    /// The rules of the default campaign.
    fn default_rules() -> Ruleset {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        });
        content.unwrap().rules
    }

    fn at(c: &Campaign, id: &str) -> usize {
        c.systems.iter().position(|s| s.id == id).unwrap()
    }

    #[test]
    fn the_start_knows_the_lanes_of_the_base_and_of_the_companies() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let c = Campaign::new(d, 0, 1);
        assert!(d.map.uncharted);
        // (The scientists keep theirs to themselves.)
        let sites = (0..c.logistics.facilities.len()).filter(|&f| !c.is_science(d, f));
        let homes: Vec<usize> =
            c.bases.iter().map(|b| b.system).chain(sites.map(|f| c.logistics.facilities[f].system)).collect();
        for l in 0..d.map.lanes.len() {
            let (a, b) = c.lane_ends(d, l).unwrap();
            // (And the way from Earth's gate.)
            let gate = c.lane_route(d, c.gate(d).unwrap(), homes[0]);
            let on_it = [a, b].iter().all(|s| *s == c.gate(d).unwrap() || gate.contains(&c.systems[*s].pos));
            assert_eq!(c.lane_known(d, l), homes.contains(&a) || homes.contains(&b) || on_it, "lane {l}");
        }
        assert!(!c.charted.is_empty() && c.charted.len() < d.map.lanes.len());
        // Others use them all; the player's ships cannot.
        let (home, far) = (homes[0], at(&c, "nebula_haven"));
        assert!(!c.lane_route(d, home, far).is_empty() && c.charted_route(d, home, far).is_none());
        assert!(c.can_travel(d, home, far).unwrap_err().contains("no charted lane"));
    }

    #[test]
    fn a_probe_charts_one_lane_when_half_its_life_is_over_and_a_survey_all_of_them() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let mut c = Campaign::new(d, 0, 1);
        let s = (0..c.systems.len())
            .find(|&s| !c.systems[s].hidden && c.has_uncharted(d, s) && c.on_the_chart(d, s).is_ok())
            .expect("a star at the edge of the chart");
        let kind = 0;
        c.add_stock(0, d.item(&d.probes.as_ref().unwrap().kinds[kind].item).unwrap(), 1);
        c.launch_probe(d, 0, kind, c.systems[s].pos).unwrap();
        let (from, until) = (c.probes.list[0].launched, c.probes.list[0].expires);
        c.probes.list[0].pos = c.systems[s].pos;
        c.hours = from + (until - from) * 0.49;
        let mut said = Vec::new();
        c.chart_lanes(d, &mut said);
        assert!(c.has_uncharted(d, s) && said.is_empty() && c.probe_charts_at(d, 0).is_some());
        // On its way it charts nothing, however old it is.
        c.hours = from + (until - from) * 0.51;
        c.probes.list[0].pos = c.base_pos(0);
        c.chart_lanes(d, &mut said);
        assert!(c.has_uncharted(d, s));
        c.probes.list[0].pos = c.systems[s].pos;
        c.chart_lanes(d, &mut said);
        assert!(c.probe_charts_at(d, 0).is_none(), "one is all it finds");
        assert!(matches!(&said[..], [Event::Notice(t, _)] if t.contains("charted a hyperspace lane")), "{said:?}");
        let known = c.charted.len();
        c.chart_lanes(d, &mut said);
        assert_eq!((c.charted.len(), said.len()), (known, 1), "and no second one later");
        // A survey ship looks at all of them.
        c.survey_lanes(d, s);
        assert!(!c.has_uncharted(d, s));
        // Known once and for all, also in a save.
        c.probes.list.clear();
        let back = crate::campaign::save::read(&crate::campaign::save::write(&c, d, "test", &[]), d, &[]).unwrap();
        assert_eq!(back.charted, c.charted);
        assert!(!back.has_uncharted(d, s));
    }

    #[test]
    fn the_way_from_the_gate_is_charted_and_strange_courses_are_not_told() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let mut c = Campaign::new(d, 0, 1);
        c.advance(d, 1.0);
        let gate = c.gate(d).expect("the default campaign has one");
        assert_eq!(c.systems[gate].name, "Gateway Station");
        let home = c.bases[0].system;
        assert!(!c.own_route(d, gate, home).is_empty());
        assert_eq!(c.own_route(d, gate, home), c.lane_route(d, gate, home));
        // One of somebody else's on a lane nobody charted: seen, but not where it is going.
        let l = (0..d.map.lanes.len()).find(|&l| Campaign::lane_public(d, l) && !c.lane_known(d, l)).unwrap();
        let (a, b) = c.lane_ends(d, l).unwrap();
        let (a, b) = (c.systems[a].pos, c.systems[b].pos);
        let k = Contact {
            id: 9000,
            raid: 0,
            pos: a,
            dest: b,
            target_base: None,
            detected: true,
            route: Vec::new(),
            plan: None,
            piece: None,
            leaves_at: None,
        };
        assert!(c.way_shown(d, &k).is_empty() && !c.course_known(d, &k));
        c.charted.insert(l);
        assert!(c.course_known(d, &k));
    }

    #[test]
    fn a_save_from_before_charts_keeps_the_ways_to_what_is_the_players() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let mut c = Campaign::new(d, 0, 1);
        let far = at(&c, "nebula_haven");
        c.logistics.facilities.push(super::super::logistics::Facility::new(0, far, 0.0, None));
        let text = crate::campaign::save::write(&c, d, "test", &[]);
        // (The list may run over several lines, each an entry with a dash.)
        let mut skip = false;
        let mut old = String::new();
        for line in text.lines() {
            skip = line.starts_with("charted:") || (skip && line.trim_start().starts_with('-'));
            if !skip {
                old += &format!("{line}\n");
            }
        }
        assert_ne!(old, text, "the line is there to take out");
        let back = crate::campaign::save::read(&old, d, &[]).unwrap();
        let home = back.bases[0].system;
        assert!(back.charted_route(d, home, far).is_some(), "not cut off");
        assert!(back.charted.len() < d.map.lanes.len(), "and the rest is to be found");
    }

    /// A squadron after raiders on the move never leaves the lanes: at every moment it is at a
    /// star or on a lane it knows.
    #[test]
    fn interceptors_keep_to_the_lanes_all_the_way() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        for seed in 1..6 {
            let mut c = Campaign::new(d, 0, seed);
            c.charted = (0..d.map.lanes.len()).collect();
            let home = c.bases[0].system;
            // Raiders flying from one neighbour of the base's neighbour to another.
            let next = at(&c, "cinder");
            let far = at(&c, "nebula_haven");
            let from = c.systems[far].pos;
            let raid = d.raids.iter().position(|r| r.speed > 0.0 && r.stays.is_none()).unwrap();
            c.craft[0].fit.push(("engine".into(), d.item("hum_drive").unwrap()));
            let to = c.systems[next].pos;
            let route = c.rival_course(d, from, to);
            assert!(!route.is_empty());
            let id = c.next_contact;
            c.next_contact += 1;
            c.contacts.push(Contact {
                id,
                raid,
                pos: from,
                dest: to,
                target_base: None,
                detected: true,
                route,
                plan: None,
                piece: None,
                leaves_at: Some(1.0e6),
            });
            c.intercept(d, id, &[0]).unwrap();
            assert_eq!(c.craft[0].away.unwrap().1, c.systems[home].pos);
            let mut met = false;
            for _ in 0..600 {
                c.advance(d, 0.25);
                let Some((_, pos)) = c.craft.first().and_then(|x| x.away) else { break };
                assert!(!c.ends(d, pos, &|l| c.lane_known(d, l)).is_empty(), "seed {seed}: {pos:?} is in open space");
                if let Some(k) = c.contacts.iter().find(|k| k.id == id) {
                    assert!(!c.ends(d, k.pos, &|_| true).is_empty(), "seed {seed}: raiders at {:?}", k.pos);
                    met |= distance(k.pos, pos) < 1.0;
                }
            }
            assert!(met, "seed {seed}: they never met");
        }
    }

    /// After a battle, won or lost, a squadron goes home by the lanes; and so do craft that an old
    /// save has flying straight home.
    #[test]
    fn a_squadron_goes_home_by_the_lanes_after_a_battle() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        for result in ["win", "retreat", "old save"] {
            let mut c = Campaign::new(d, 0, 1);
            c.charted = (0..d.map.lanes.len()).collect();
            let (home, far) = (c.bases[0].system, at(&c, "nebula_haven"));
            let (start, end) = (c.systems[far].pos, c.systems[home].pos);
            assert!(!c.one_lane(d, start, end, &|_| true), "more than one lane away");
            let id = c.next_contact;
            c.next_contact += 1;
            let raid = d.raids.iter().position(|r| r.speed > 0.0 && r.stays.is_none()).unwrap();
            c.contacts.push(Contact {
                id,
                raid,
                pos: start,
                dest: start,
                target_base: None,
                detected: true,
                route: Vec::new(),
                plan: None,
                piece: None,
                leaves_at: Some(1.0e6),
            });
            c.craft[0].away = Some((id, start));
            if result == "old save" {
                c.contacts.clear();
                c.craft[0].away = Some((u32::MAX, start));
            } else {
                c.battle_result(d, id, result, &[], 0);
                assert!(!c.craft[0].route.is_empty(), "{result}: the map shows the way at once");
            }
            let mut back = false;
            for _ in 0..600 {
                c.advance(d, 0.25);
                let Some((_, pos)) = c.craft[0].away else {
                    back = true;
                    break;
                };
                assert!(!c.ends(d, pos, &|_| true).is_empty(), "{result}: {pos:?} is in open space");
            }
            assert!(back, "{result}: it never got home");
        }
    }

    /// On a secret lane the rival's craft are not on the map, are found by no sensor and cannot
    /// be flown at; the line ahead of them ends where that lane begins. They show again at its end.
    #[test]
    fn a_secret_lane_does_not_show_who_flies_it() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let mut c = Campaign::new(d, 0, 2);
        c.contacts.clear();
        c.charted = (0..d.map.lanes.len()).collect();
        let [umbra, haven, dark] = ["umbra", "far_harbour", "dark_moon"].map(|s| at(&c, s));
        let (from, to) = (c.systems[umbra].pos, c.systems[haven].pos);
        assert!(c.systems[umbra].hidden && c.systems[dark].hidden && !c.systems[haven].hidden);
        let raid = d.raids.iter().position(|r| r.speed > 0.0 && r.stays.is_none()).unwrap();
        let mid = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
        let contact = |pos, dest| Contact {
            id: 900,
            raid,
            pos,
            dest,
            target_base: None,
            detected: true,
            route: Vec::new(),
            plan: None,
            piece: None,
            leaves_at: None,
        };
        // Either way along it, and at the hidden star itself; not at the star everybody knows.
        assert!(!c.in_sight(d, &contact(mid, to)) && !c.in_sight(d, &contact(mid, from)));
        assert!(!c.in_sight(d, &contact(from, to)));
        assert!(c.in_sight(d, &contact(to, from)) && c.way_shown(d, &contact(to, from)).is_empty());
        // Nothing to order and no line to it, not even for engines that need no lanes.
        c.contacts.push(contact(mid, to));
        assert!(c.intercept(d, 900, &[0]).is_err());
        assert_eq!(c.pursue(d, true, c.base_pos(0), &c.contacts[0]), Pursuit::Wait);
        c.craft[0].away = Some((900, c.base_pos(0)));
        assert!(c.way_ahead(d, 0).is_empty());
        // No sensor finds it there, however near.
        c.craft[0].away = Some((900, mid));
        c.contacts[0].detected = false;
        c.advance(d, 0.01);
        assert!(!c.contacts[0].detected);
        // Out at the star it is found.
        c.contacts[0].pos = to;
        c.craft[0].away = Some((900, to));
        assert!(!c.out_of_sight(d, &c.contacts[0]));
        // A star the player has learned of hides nobody.
        c.systems[umbra].hidden = false;
        assert!(c.in_sight(d, &contact(from, from)));
    }

    /// Raiders sent at something come by lane, and take as long as their warning says.
    #[test]
    fn strike_forces_start_on_a_lane_at_the_right_distance() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let mut c = Campaign::new(d, 0, 3);
        let to = c.systems[at(&c, "ajax")].pos;
        for away in [100.0, 900.0, 2500.0] {
            for p in c.lane_points(d, to, away) {
                let way = c.rival_course(d, p, to);
                let far = length(p, way.into_iter().chain([to]));
                assert!((far - away).abs() < 10.0, "{away}: {far} from {p:?}");
            }
            let p = c.out_there(d, to, away);
            assert!(!c.ends(d, p, &|_| true).is_empty(), "{p:?} is in open space");
        }
    }

    #[test]
    fn a_star_without_lanes_is_only_for_engines_that_need_none() {
        let rules = default_rules();
        let mut d = rules.strategy.clone().unwrap();
        // A star of the map loses its lanes; one more is the rival's own.
        let gone = "nebula_haven";
        d.map.lanes.retain(|(a, b)| a != gone && b != gone);
        d.map.lanes.push(("cinder".into(), gone.into()));
        d.map.secret_lanes = vec![d.map.lanes.len() - 1];
        let mut c = Campaign::new(&d, 0, 1);
        c.charted = (0..d.map.lanes.len()).collect();
        let (home, far) = (c.bases[0].system, at(&c, gone));
        let (from, to) = (c.systems[home].pos, c.systems[far].pos);
        assert!(c.off_the_lanes(&d, far) && !c.lane_known(&d, d.map.lanes.len() - 1));
        assert!(!c.has_uncharted(&d, far), "a probe there has nothing to find");
        assert!(c.can_reach(&d, from, to).unwrap_err().contains("no hyperspace lane"));
        assert!(c.rival_reaches(&d, home, far), "the rival has its own way");
        // The engine that needs none.
        let i = d.item("hum_drive").unwrap();
        d.items[i].off_lanes = true;
        assert!(!c.flies_straight(&d, &[0]));
        c.craft[0].fit.push(("engine".into(), i));
        assert!(c.flies_straight(&d, &[0]) && !c.flies_straight(&d, &[0, 1]), "together, or not at all");
        assert!(c.course(&d, true, from, to).is_empty());
    }
}
