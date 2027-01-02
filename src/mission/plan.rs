//! # The plan of a battlefield
//!
//! Where everything of a mission stands, for the editor's map: the player, the groups that are
//! there at the start and those that come later, the jump points, single objects, hazards and
//! the edge of the arena.
//!
//! **It is not a second version of the battle's arithmetic.** [`Plan::new`] really sets the
//! battle up, with the same functions as [`MissionRun::start`], and reads off where the craft
//! are. Only the lots are not drawn: each group gets its largest number and its first class,
//! and a bearing drawn by lot is taken as straight ahead and reported as a ring
//! ([`Stand::ring`]), on which the group may come anywhere. Groups that come later are then
//! brought in one by one, each as if it were the only one that had come.

use super::MissionRun;
use crate::content::mission::{Arrival, JumpWay, MissionDef};
use crate::content::mission_edit::map::{Stands, Target};
use crate::content::rules::{Ruleset, ShipClassId};
use crate::sim::{collision::Shape, World};
use glam::{Quat, Vec3};
use std::sync::Arc;

/// One craft as the battle would place it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Craft {
    pub class: ShipClassId,
    pub position: Vec3,
    pub rotation: Quat,
}

/// How something gets there.
#[derive(Debug, Clone, PartialEq)]
pub enum By {
    /// It is put at its place.
    Place,
    /// It comes out of one of these jump points (more than one: drawn by lot).
    Jump(Vec<Vec3>),
    /// It comes out of the hangar of this group.
    Hangar(String),
}

/// One thing on the map.
#[derive(Debug, Clone)]
pub struct Stand {
    pub target: Target,
    /// What the map writes beside it.
    pub label: String,
    /// Where it is drawn and picked.
    pub at: Vec3,
    /// Its craft (none for jump points and hazards).
    pub craft: Vec<Craft>,
    /// The faction whose colour it has; `None`: not anybody's.
    pub faction: Option<crate::content::rules::FactionId>,
    /// It is not there at the start.
    pub later: bool,
    /// The size of a field, jump point or black hole, metres; 0 for craft.
    pub radius: f32,
    /// `(centre, distance)`: it is anywhere on a circle of that radius (its bearing is drawn
    /// by lot, or that of what it is placed from).
    pub ring: Option<(Vec3, f32)>,
    /// What it is placed from, to draw a line to; `None`: the player's start.
    pub from: Option<Vec3>,
    pub by: By,
    /// For dragging; `None`: it cannot be moved on the map, and [`Stand::fixed`] says why.
    pub stands: Option<Stands>,
    pub fixed: String,
}

/// The battlefield.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub things: Vec<Stand>,
    /// The player's start: the level everything is read against.
    pub start: Vec3,
    /// Craft are held within this distance of the origin.
    pub arena: f32,
}

/// What the plan takes where the battle would draw lots: for a role (by index), the classes
/// of its members, one each. Roles not given get their largest number of the first class.
pub type Assumed = Vec<Option<Vec<String>>>;

/// A stand with nothing particular about it.
fn stand(target: Target, label: String, at: Vec3) -> Stand {
    Stand {
        target,
        label,
        at,
        craft: Vec::new(),
        faction: None,
        later: false,
        radius: 0.0,
        ring: None,
        from: None,
        by: By::Place,
        stands: None,
        fixed: String::new(),
    }
}

/// How many roles role `i` is placed through: 0 for one placed from the player's start. (The
/// count stops after every role, in case two are placed from each other.)
pub fn depth(def: &MissionDef, i: usize) -> usize {
    let mut at = i;
    for n in 0..def.roles.len() {
        match def.roles[at].at.hangar.or(def.roles[at].at.from) {
            Some(parent) => at = parent,
            None => return n,
        }
    }
    def.roles.len()
}

fn middle(points: impl Iterator<Item = Vec3>) -> Option<Vec3> {
    let (sum, n) = points.fold((Vec3::ZERO, 0), |(s, n), p| (s + p, n + 1));
    (n > 0).then(|| sum / n as f32)
}

impl MissionRun {
    /// The craft of role `i` as they are in `w`.
    fn planned(&self, w: &World, i: usize) -> Vec<Craft> {
        let craft = self.roles[i].members.iter().filter_map(|m| w.get(*m));
        craft.map(|s| Craft { class: s.class, position: s.position, rotation: s.rotation }).collect()
    }

    /// Brings role `i` in for the plan and tells what became of it.
    fn plan_role(&mut self, w: &mut World, i: usize, by_lot: &[bool]) -> Result<Stand, String> {
        let def = self.def.clone();
        let role = &def.roles[i];
        let at = &role.at;
        let origin = self.origin_of(w, at.from);
        // Out of which jump points it may come, and which of them is taken for the plan.
        let points: Vec<Vec3> = w.jump_points.iter().map(|j| j.at).collect();
        let start = def.player_position;
        let near = |p: &Vec3, q: &Vec3| p.distance_squared(start).total_cmp(&q.distance_squared(start));
        let own = points.iter().copied().min_by(near);
        let jumps: Vec<Vec3> = match at.jump_point.filter(|_| !points.is_empty() && at.hangar.is_none()) {
            None => Vec::new(),
            Some(JumpWay::Random) => points.clone(),
            Some(JumpWay::Other) => {
                let others: Vec<Vec3> = points.iter().copied().filter(|p| Some(*p) != own).collect();
                if others.is_empty() {
                    points.clone()
                } else {
                    others
                }
            }
            Some(_) => Vec::new(), // one point, which the battle's own code finds
        };
        // (A settled gate is where the battle's code takes them from.)
        self.gate = jumps.first().copied();
        let by_one = at.jump_point.is_some() && !points.is_empty() && at.hangar.is_none();
        let centre = match (at.hangar, by_one) {
            (Some(r), _) => self.port_of(w, r, at.portal).map_or(origin, |(_, mouth, _)| mouth),
            _ => {
                let centre = self.arrival_point(w, at);
                self.gate = jumps.first().copied();
                centre
            }
        };
        self.spawn_role(w, i, None, None)?;
        self.gate = None;
        let craft = self.planned(w, i);
        let marker = middle(craft.iter().map(|c| c.position)).unwrap_or(centre);
        let count = if craft.len() > 1 { format!(" x{}", craft.len()) } else { String::new() };
        let mut s = stand(Target::Role(role.name.clone()), format!("{}{count}", role.name), marker);
        s.faction = craft.first().and_then(|_| self.roles[i].members.iter().find_map(|m| w.get(*m))).map(|s| s.faction);
        s.craft = craft;
        s.later = role.arrive.is_some();
        s.from = at.from.map(|_| origin);
        let stands = Stands { origin, centre, by_lot: by_lot[i] };
        if let Some(r) = at.hangar {
            let parent = def.roles[r].name.clone();
            s.fixed = format!("it comes out of the {} of {parent}", if at.portal { "portal" } else { "hangar" });
            s.by = By::Hangar(parent);
        } else if by_one {
            s.fixed = "it comes by a jump point: move that, or set Jump point to here".into();
            s.by = By::Jump(if jumps.is_empty() { vec![centre] } else { jumps });
        } else {
            s.stands = Some(stands);
            let parent_by_lot = at.from.is_some_and(|r| by_lot[r]);
            if by_lot[i] || parent_by_lot {
                s.ring = Some((origin, at.distance));
            }
        }
        Ok(s)
    }
}

impl Plan {
    /// The plan of `def`. Errors are those the battle itself would give when it starts.
    pub fn new(def: &MissionDef, rules: Arc<Ruleset>, shapes: Arc<Vec<Shape>>) -> Result<Plan, String> {
        Plan::assuming(def, rules, shapes, &Vec::new())
    }

    /// [`Plan::new`] with the lots already drawn for some roles.
    pub fn assuming(
        def: &MissionDef,
        rules: Arc<Ruleset>,
        shapes: Arc<Vec<Shape>>,
        assumed: &Assumed,
    ) -> Result<Plan, String> {
        // A copy of the mission with nothing left to chance.
        let mut settled = def.clone();
        let mut by_lot = vec![false; def.roles.len()];
        for (i, role) in settled.roles.iter_mut().enumerate() {
            let classes = assumed.get(i).cloned().flatten().unwrap_or_else(|| {
                let class = |k: usize| role.classes.get(if role.in_turn { k % role.classes.len().max(1) } else { 0 });
                (0..role.count.1 as usize).map(|k| class(k).cloned().unwrap_or_default()).collect()
            });
            let n = classes.len() as u32;
            (role.count, role.settled) = ((n, n), n > 0);
            if n > 0 {
                role.classes = classes;
            }
            by_lot[i] = role.at.bearing.is_none();
            role.at.bearing = role.at.bearing.or(Some([0.0, 0.0]));
        }
        let ring_of = |a: &mut Arrival| {
            let random = a.bearing.is_none();
            a.bearing = a.bearing.or(Some([0.0, 0.0]));
            random
        };
        let point_by_lot: Vec<bool> = settled.jump_points.iter_mut().map(ring_of).collect();
        settled.hazards = Default::default(); // drawn as spheres, below
        let count_of: Vec<(u32, u32)> = def.roles.iter().map(|r| r.count).collect();
        let (mut w, mut run) = MissionRun::set_up(&settled, rules.clone(), shapes, None)?;
        let start = def.player_position;
        let mut things = Vec::new();
        let player = w.ships[run.player.index as usize].clone();
        let mut me = stand(Target::Start, "start".into(), player.position);
        me.craft = vec![Craft { class: player.class, position: player.position, rotation: player.rotation }];
        me.faction = Some(player.faction);
        me.stands = Some(Stands { origin: start, centre: start, by_lot: false });
        things.push(me);

        // Those there at the start, in the battle's order.
        for (i, role) in def.roles.iter().enumerate() {
            if role.arrive.is_none() {
                things.push(run.plan_role(&mut w, i, &by_lot)?);
            }
        }
        run.jump_points(&mut w);
        let jump_rules = w.rules.flight.jump_points.clone();
        let reach = jump_rules.as_ref().map_or(500.0, |j| j.radius);
        for (k, at) in settled.jump_points.iter().enumerate() {
            let origin = run.origin_of(&w, at.from);
            let at_now = match run.own_points.get(k) {
                Some(p) => *p,
                None => run.arrival_point(&w, at),
            };
            let mut s = stand(Target::Jump(k), format!("jump {}", k + 1), at_now);
            (s.radius, s.from) = (reach, at.from.map(|_| origin));
            let centre = crate::content::mission_edit::map::placed(origin, at.distance, at.bearing.unwrap_or_default());
            s.stands = Some(Stands { origin, centre, by_lot: point_by_lot[k] });
            if point_by_lot[k] || at.from.is_some_and(|r| by_lot[r]) {
                s.ring = Some((origin, at.distance));
            }
            things.push(s);
        }
        // Jump points nobody wrote: the player's way in, and where travellers leave.
        for (k, j) in w.jump_points.iter().enumerate() {
            if !run.own_points.contains(&j.at) {
                let label = if k == 0 { "way in" } else { "way out" };
                let mut s = stand(Target::Surroundings, label.into(), j.at);
                s.radius = j.radius;
                s.fixed = "it is made by the game".into();
                things.push(s);
            }
        }
        run.place_objects(&mut w)?;
        for (k, id) in run.objects.clone().into_iter().enumerate() {
            let Some(o) = w.get(id) else { continue };
            let mut s = stand(Target::Object(k), def.objects[k].class.clone(), o.position);
            s.craft = vec![Craft { class: o.class, position: o.position, rotation: o.rotation }];
            s.faction = (!o.scenery).then_some(o.faction);
            s.stands = Some(Stands { origin: start, centre: def.objects[k].position, by_lot: false });
            things.push(s);
        }

        // Those who come later, each alone: the others that came later are taken out of the
        // world, except the ones it is placed from or comes out of.
        // Parents before those placed from them, so that a child is shown beside its parent.
        let mut later: Vec<usize> = (0..def.roles.len()).filter(|i| def.roles[*i].arrive.is_some()).collect();
        later.sort_by_key(|i| depth(def, *i));
        let present = |w: &mut World, run: &MissionRun, roles: &[usize], alive: bool| {
            for r in roles {
                for m in &run.roles[*r].members {
                    w.ships[m.index as usize].alive = alive;
                }
            }
        };
        for &i in &later {
            let at = &def.roles[i].at;
            let needed: Vec<usize> = [at.from, at.hangar].into_iter().flatten().filter(|r| later.contains(r)).collect();
            present(&mut w, &run, &needed, true);
            let s = run.plan_role(&mut w, i, &by_lot)?;
            things.push(s);
            present(&mut w, &run, &needed, false);
            present(&mut w, &run, &[i], false);
        }
        // Ranges of numbers, which the settled copy no longer has.
        for s in &mut things {
            let Target::Role(name) = &s.target else { continue };
            if let Some(i) = def.roles.iter().position(|r| &r.name == name) {
                let (lo, hi) = count_of[i];
                if lo != hi {
                    s.label = format!("{name} x{lo}-{hi}");
                }
            }
        }

        let h = &def.hazards;
        let fields = |list: &[crate::content::hazards::Scatter], single: bool, mines: bool| {
            let what = if mines { "mines" } else { "rocks" };
            list.iter()
                .enumerate()
                .map(|(k, f)| {
                    let target = Target::Field { mines, index: (!single).then_some(k) };
                    // One that lies around a role is drawn round its first member.
                    let host = f.around.as_ref().and_then(|r| run.places_of(&w, r).next());
                    let centre = host.unwrap_or(Vec3::ZERO) + f.center;
                    let mut s = stand(target, format!("{what} x{}", f.count), centre);
                    s.radius = f.radius;
                    s.stands = Some(Stands { origin: start, centre, by_lot: false });
                    s
                })
                .collect::<Vec<_>>()
        };
        things.extend(fields(h.asteroids.as_slice(), true, false));
        things.extend(fields(&h.asteroid_fields, false, false));
        things.extend(fields(h.minefield.as_slice(), true, true));
        things.extend(fields(&h.minefields, false, true));
        if let Some(b) = h.black_hole {
            let mut s = stand(Target::Hole, "black hole".into(), b.position);
            s.radius = b.radius;
            s.stands = Some(Stands { origin: start, centre: b.position, by_lot: false });
            things.push(s);
        }
        let arena = w.env.arena.unwrap_or(rules.flight.arena_radius);
        Ok(Plan { things, start, arena })
    }

    /// The thing with this target.
    pub fn find(&self, target: &Target) -> Option<&Stand> {
        self.things.iter().find(|s| &s.target == target)
    }
}

#[cfg(test)]
mod tests;
