//! # The rest of the squadron
//!
//! A campaign mission can take several craft. The player flies the first; the others are
//! wingmen, each with the weapons, shields, damage and pilot it has in the campaign.
//! [`enter`] gives them those when the battle starts, and [`report`] says at the end what
//! became of each.
//!
//! Beams and protection belong to a ship *class* in the rules. Two craft of one class can be
//! fitted differently, so every mate gets a class of its own: a copy of its real one, added
//! to this battle's copy of the rules. The copy keeps the class's id, so everything that
//! names classes by id (the debrief, the campaign) still knows it.

use super::apply_loadout;
use crate::campaign::wear::Wear;
use crate::content::behaviour::PilotStats;
use crate::content::mission::squadron_role;
use crate::content::rules::ShipClassId;
use crate::mission::MissionRun;
use crate::sim::{Pilot, ShipId, World};
use std::sync::Arc;

/// A craft that flies with the player.
#[derive(Debug, Clone, PartialEq)]
pub struct Mate {
    /// The campaign's index of the craft.
    pub craft: usize,
    pub name: String,
    pub class: String,
    pub loadout: crate::campaign::Loadout,
    pub condition: Option<[f32; 5]>,
    pub pilot: Option<PilotStats>,
    /// The share of its usual missiles it fires (less in an ambush: `ambushes.missile_use`).
    pub missile_use: f32,
}

/// A grappler that waits outside the battle ([`crate::mission::recovery`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Tug {
    /// The campaign's index of the craft.
    pub craft: usize,
    pub name: String,
    pub class: String,
    /// What is left of its hull, 0 to 1.
    pub hull: f32,
}

/// What became of one.
#[derive(Debug, Clone, PartialEq)]
pub struct MateReport {
    pub craft: usize,
    /// `[hull, shield fore, aft, armour fore, aft]` as fractions; `None`: it was lost.
    pub condition: Option<[f32; 5]>,
    pub pilot_health: Option<f32>,
    /// The enemies its pilot shot down, and their kill points.
    pub kills: (u32, f32),
    /// How many of them were only mines.
    pub mines: u32,
    /// The missiles left in its racks, by id.
    pub missiles: Vec<(String, u32)>,
    /// Its parts that were destroyed ([`parts_lost`]).
    pub parts: Vec<String>,
    /// The state of the others.
    pub wear: Wear,
}

/// The missiles ship `id` has left, by id (racks of one kind together).
pub fn missiles_left(w: &World, id: ShipId) -> Vec<(String, u32)> {
    let mut left: Vec<(String, u32)> = Vec::new();
    for (m, n) in w.ships.get(id.index as usize).map(|s| s.missiles.as_slice()).unwrap_or_default() {
        let name = &w.rules.missile(*m).id;
        match left.iter_mut().find(|(x, _)| x == name) {
            Some((_, sum)) => *sum += n,
            None => left.push((name.clone(), *n)),
        }
    }
    left
}

/// What ship `id` lost for good: the id of each beam and launcher destroyed, and `shield` for
/// its generator.
pub fn parts_lost(w: &World, id: ShipId) -> Vec<String> {
    let Some(s) = w.ships.get(id.index as usize) else { return Vec::new() };
    let class = w.rules.ship(s.class);
    // (A mount without hit points of its own cannot be destroyed: it always reads 0.)
    let beams = class.beams.iter().zip(&s.beam_hp).map(|(b, hp)| (w.rules.beam(*b), *hp));
    let racks = s.missiles.iter().zip(&s.rack_hp).map(|((m, _), hp)| (w.rules.missile(*m), *hp));
    let mut out: Vec<String> =
        beams.filter(|(b, hp)| b.hit_points > 0.0 && *hp <= 0.0).map(|(b, _)| b.id.clone()).collect();
    out.extend(racks.filter(|(m, hp)| m.launcher_hit_points > 0.0 && *hp <= 0.0).map(|(m, _)| m.id.clone()));
    let shields = s.system(crate::content::equipment::SystemKind::Shields).is_some_and(|(_, g)| g.destroyed);
    out.extend(shields.then(|| "shield".to_string()));
    out
}

/// A captured craft as the campaign gets it: its class, and what is left (0..1) of each beam,
/// launcher and system aboard.
pub fn captured(w: &World, id: ShipId) -> crate::campaign::captives::Capture {
    let s = &w.ships[id.index as usize];
    let class = w.rules.ship(s.class);
    // (A part without hit points of its own cannot be damaged: whole.)
    let share = |hp: f32, max: f32| if max > 0.0 { (hp / max).clamp(0.0, 1.0) } else { 1.0 };
    let beams = class.beams.iter().zip(&s.beam_hp).map(|(b, hp)| {
        let b = w.rules.beam(*b);
        (b.id.clone(), share(*hp, b.hit_points))
    });
    let racks = s.missiles.iter().zip(&s.rack_hp).map(|((m, _), hp)| {
        let m = w.rules.missile(*m);
        (m.id.clone(), share(*hp, m.launcher_hit_points))
    });
    let systems =
        s.systems.iter().map(|x| (w.rules.system(x.id).id.clone(), if x.destroyed { 0.0 } else { share(x.hp, x.max) }));
    crate::campaign::captives::Capture { class: class.id.clone(), parts: beams.chain(racks).chain(systems).collect() }
}

/// What the battle left of ship `id`'s parts, as the campaign keeps it.
pub fn wear(w: &World, id: ShipId) -> Wear {
    use crate::content::equipment::SystemKind;
    let Some(s) = w.ships.get(id.index as usize) else { return Wear::default() };
    let mut parts = captured(w, id).parts;
    // A system that only stopped can be mended in the next battle: it must not read as gone.
    let systems = parts.len() - s.systems.len();
    for ((_, left), x) in parts[systems..].iter_mut().zip(&s.systems) {
        *left = if x.destroyed { 0.0 } else { left.max(0.01) };
    }
    parts.retain(|(_, left)| *left < 1.0);
    Wear { parts, adrift: s.system(SystemKind::Engines).is_some_and(|(_, e)| e.destroyed) }
}

/// Starts ship `id` with its parts as an earlier battle left them.
pub fn set_wear(w: &mut World, id: ShipId, wear: &[(String, f32)]) {
    if wear.is_empty() {
        return;
    }
    let rules = w.rules.clone();
    let Some(s) = w.get_mut(id) else { return };
    // Each entry goes to the first part of its name that has not had one yet.
    let mut todo: Vec<&(String, f32)> = wear.iter().collect();
    let mut left_of = |name: &str| todo.iter().position(|(id, _)| id == name).map(|k| todo.remove(k).1);
    for (b, hp) in rules.ship(s.class).beams.iter().zip(&mut s.beam_hp) {
        *hp *= left_of(&rules.beam(*b).id).unwrap_or(1.0);
    }
    for ((m, _), hp) in s.missiles.iter().zip(&mut s.rack_hp) {
        *hp *= left_of(&rules.missile(*m).id).unwrap_or(1.0);
    }
    for x in &mut s.systems {
        if let Some(left) = left_of(&rules.system(x.id).id) {
            x.destroyed = left <= 0.0;
            x.set_hp(x.max * left);
        }
    }
}

/// The enemies ship `id` shot down, and what they are worth (`kill_points`).
pub fn credit(w: &World, id: ShipId) -> (u32, f32) {
    let Some(me) = w.ships.get(id.index as usize).map(|s| s.faction) else { return (0, 0.0) };
    let mine = w.credits.iter().filter(|(by, _)| *by == id).filter_map(|(_, v)| w.ships.get(v.index as usize));
    mine.filter(|v| w.rules.hostile(me, v.faction))
        .fold((0, 0.0), |(n, points), v| (n + 1, points + w.rules.ship(v.class).kill_points))
}

/// How many of the enemies ship `id` shot down were mines: they have points, but a mission does
/// not count them as kills.
pub fn mines(w: &World, id: ShipId) -> u32 {
    use crate::content::rules::ShipKind;
    let Some(me) = w.ships.get(id.index as usize).map(|s| s.faction) else { return 0 };
    let mine = w.credits.iter().filter(|(by, _)| *by == id).filter_map(|(_, v)| w.ships.get(v.index as usize));
    mine.filter(|v| w.rules.hostile(me, v.faction) && w.rules.ship(v.class).kind == ShipKind::Mine).count() as u32
}

/// The classes of everything that has been in the battle, each once.
pub fn met(w: &World) -> Vec<String> {
    // (A set of names: sorted, so the report is the same in every run.)
    let ids: std::collections::BTreeSet<&str> = w.ships.iter().map(|s| w.rules.ship(s.class).id.as_str()).collect();
    ids.into_iter().map(str::to_string).collect()
}

/// The factions that were the player's enemies in the battle, each once.
pub fn foes(w: &World, player: ShipId) -> Vec<String> {
    let Some(me) = w.ships.get(player.index as usize).map(|s| s.faction) else { return Vec::new() };
    let theirs = w.ships.iter().map(|s| s.faction).filter(|f| w.rules.hostile(me, *f));
    let ids: std::collections::BTreeSet<&str> = theirs.map(|f| w.rules.faction(f).id.as_str()).collect();
    ids.into_iter().map(str::to_string).collect()
}

/// The enemy's capital ships that are helpless at the end of the battle: class, and the hull they
/// have left.
pub fn adrift(w: &World, player: ShipId) -> Vec<(String, f32)> {
    let Some(me) = w.ships.get(player.index as usize).map(|s| s.faction) else { return Vec::new() };
    let lies = |s: &&crate::sim::Ship| {
        let big = w.rules.ship(s.class).kind == crate::content::rules::ShipKind::Capital;
        big && s.alive && s.disabled && s.mount.is_none() && w.rules.hostile(me, s.faction)
    };
    let of = |s: &crate::sim::Ship| {
        let class = w.rules.ship(s.class);
        (class.id.clone(), (s.hull / class.hull.max(1.0)).clamp(0.0, 1.0))
    };
    w.ships.iter().filter(lies).map(of).collect()
}

/// The ship that mate `k` flies.
fn ship_of(run: &MissionRun, k: usize) -> Option<ShipId> {
    let name = squadron_role(k);
    // From the back: the squadron's roles are put after the mission's own, and a mission may have
    // given one of its groups the same name.
    let role = run.def.roles.iter().rposition(|r| r.name == name)?;
    run.roles[role].members.first().copied()
}

/// Which of the squadron's craft ship `id` is.
pub fn mate_in(run: &MissionRun, mates: &[Mate], id: ShipId) -> Option<usize> {
    (0..mates.len()).find(|k| ship_of(run, *k) == Some(id))
}

/// Gives each mate's ship its own fit, damage and pilot.
pub fn enter(w: &mut World, run: &MissionRun, mates: &[Mate]) {
    for (k, mate) in mates.iter().enumerate() {
        let Some((id, class)) = ship_of(run, k).and_then(|id| Some((id, w.get(id)?.class))) else { continue };
        let shape = w.shapes[class.0 as usize].clone();
        Arc::make_mut(&mut w.shapes).push(shape);
        let rules = Arc::make_mut(&mut w.rules);
        let own = rules.ship(class).clone();
        rules.ships.push(own);
        let own = ShipClassId((rules.ships.len() - 1) as u16);
        if let Some(s) = w.get_mut(id) {
            s.class = own;
            if let Pilot::Ai(a) = &mut s.pilot {
                a.missile_use = mate.missile_use;
            }
            if let Some(p) = &mate.pilot {
                if let Pilot::Ai(a) = &mut s.pilot {
                    a.pilot = Some(*p);
                }
                if let (Some(h), true) = (p.health, s.pilot_health.is_some()) {
                    s.pilot_health = Some(h);
                }
                s.mind = p.psionics.map(|n| crate::sim::psi::Mind { psionics: n, bravery: p.bravery });
            }
        }
        apply_loadout(w, id, &mate.loadout);
        if let Some(v) = mate.condition {
            set_condition(w, id, v);
        }
        // An AI pilot fires the selected rack: not the one with a Nova bomb.
        let rules = w.rules.clone();
        if let Some(s) = w.get_mut(id) {
            let plain = s.missiles.iter().position(|(m, _)| rules.missile(*m).fuse <= 0.0);
            s.selected_rack = plain.unwrap_or(0);
        }
    }
}

/// What became of each mate. One that jumped away on its own is as safe as one still there.
pub fn report(w: &World, run: &MissionRun, mates: &[Mate]) -> Vec<MateReport> {
    let one = |(k, mate): (usize, &Mate)| {
        let id = ship_of(run, k)?;
        let ship = w.same_slot(id).then(|| &w.ships[id.index as usize]);
        Some(MateReport {
            craft: mate.craft,
            condition: ship.filter(|s| s.alive || s.departed).map(|s| state_of(w, s)),
            pilot_health: ship.and_then(|s| s.pilot_health),
            kills: credit(w, id),
            mines: mines(w, id),
            missiles: missiles_left(w, id),
            parts: parts_lost(w, id),
            wear: wear(w, id),
        })
    };
    mates.iter().enumerate().filter_map(one).collect()
}

/// Starts ship `id` with battle damage: `[hull, shield fore, aft, armour fore, aft]` as
/// fractions of the maxima.
pub fn set_condition(w: &mut World, id: ShipId, v: [f32; 5]) {
    let hull = w.get(id).map(|s| w.rules.ship(s.class).hull).unwrap_or(0.0);
    if let Some(s) = w.get_mut(id) {
        s.hull = hull * v[0];
        (s.shield_fore, s.shield_aft) = (s.shield_max * v[1], s.shield_max * v[2]);
        // One armour pool (the aft bank empty) takes the fore fraction only.
        let per_side = s.armor_aft > 0.0;
        s.armor = s.armor_max * v[3];
        if per_side {
            s.armor_aft = s.armor_max * v[4];
        }
    }
}

/// The state of ship `id` now, as [`set_condition`] takes it (`None` once it is gone).
pub fn condition(w: &World, id: ShipId) -> Option<[f32; 5]> {
    w.get(id).map(|s| state_of(w, s))
}

fn state_of(w: &World, s: &crate::sim::Ship) -> [f32; 5] {
    let f = |v: f32, m: f32| if m > 0.0 { (v / m).clamp(0.0, 1.0) } else { 1.0 };
    // With one armour pool the aft bank is empty: it reads as the fore one.
    let aft = if s.armor_aft > 0.0 || s.armor <= 0.0 { s.armor_aft } else { s.armor };
    [
        f(s.hull, w.rules.ship(s.class).hull),
        f(s.shield_fore, s.shield_max),
        f(s.shield_aft, s.shield_max),
        f(s.armor, s.armor_max),
        f(aft, s.armor_max),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::mission::MissionDef;
    use crate::content::schema::Get;
    use crate::sim::test_support::{rules, shapes};

    fn mate(craft: usize, name: &str, beams: &[&str], condition: Option<[f32; 5]>) -> Mate {
        let loadout = crate::campaign::Loadout {
            beams: beams.iter().map(|b| b.to_string()).collect(),
            shields: Some(40.0 + craft as f32),
            ..Default::default()
        };
        Mate { craft, name: name.into(), class: "fighter".into(), loadout, missile_use: 1.0, condition, pilot: None }
    }

    #[test]
    fn each_mate_flies_its_own_fit_and_reports_its_own_damage() {
        let r = rules();
        let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
        let text = "player: {class: fighter}\nroles:\n  foe: {class: raider, ai: idle, at: {distance: 9km}}\n  squadron_1: {class: raider, arrive: \"time > 99s\"}\nobjectives: {win: destroyed_all(foe)}\n";
        let doc = crate::formats::yaml::parse(text).unwrap();
        // (`squadron_1`: a group of the mission's own that is called as the first mate's role is.)
        let def = MissionDef::parse("t", Get(&doc), 0, &classes, &r.difficulty_levels).unwrap();
        let beam = r.beams[0].id.clone();
        let mates = [mate(4, "Red Two", &[&beam], Some([0.5, 1.0, 1.0, 1.0, 1.0])), mate(7, "Red Three", &[], None)];
        let names: Vec<_> = mates.iter().map(|m| (m.class.clone(), m.name.clone())).collect();
        let s = shapes(&r);
        let (mut w, run) = MissionRun::start(&def.with_squadron(&names, 90.0), r.clone(), s, None).unwrap();
        enter(&mut w, &run, &mates);

        let (two, three) = (ship_of(&run, 0).unwrap(), ship_of(&run, 1).unwrap());
        let (a, b) = (w.get(two).unwrap(), w.get(three).unwrap());
        assert_eq!((a.name.as_str(), w.rules.ship(a.class).id.as_str()), ("Red Two", "fighter"));
        assert_eq!((w.rules.ship(a.class).shields, w.rules.ship(b.class).shields), (44.0, 47.0));
        assert_eq!(
            w.rules.ship(w.get(run.player).unwrap().class).shields,
            r.ship(r.ship_id("fighter").unwrap()).shields
        );
        assert!(matches!(&a.pilot, Pilot::Ai(s) if s.leader == Some(run.player)));

        w.get_mut(three).unwrap().alive = false;
        let out = report(&w, &run, &mates);
        assert_eq!((out[0].craft, out[0].condition.map(|c| c[0])), (4, Some(0.5)));
        assert_eq!((out[1].craft, out[1].condition), (7, None), "lost");
        for _ in 0..30 {
            w.step(); // and the battle runs with the added classes
        }
    }

    /// One fighter alone in space.
    fn duel() -> (World, ShipId) {
        let r = rules();
        let class = r.ships.iter().position(|c| !c.systems.is_empty()).expect("a class with systems");
        let s = shapes(&r);
        let mut w = World::new(r.clone(), s, 5);
        let id = w.spawn(
            ShipClassId(class as u16),
            r.ships[class].faction,
            "One",
            Default::default(),
            Default::default(),
            Pilot::External,
        );
        (w, id)
    }

    #[test]
    fn worn_parts_come_back_as_they_were() {
        let (mut w, me) = duel();
        assert_eq!(wear(&w, me), Wear::default(), "whole");
        let rules = w.rules.clone();
        let s = w.get_mut(me).unwrap();
        let engine = s.system(crate::content::equipment::SystemKind::Engines).expect("an engine").0;
        let name = rules.system(s.systems[engine].id).id.clone();
        let half = s.systems[engine].max * 0.5;
        s.systems[engine].set_hp(half);
        let hurt = wear(&w, me);
        assert_eq!((hurt.parts.clone(), hurt.adrift), (vec![(name.clone(), 0.5)], false));
        let (mut next, me) = duel();
        set_wear(&mut next, me, &hurt.parts);
        assert_eq!(wear(&next, me), hurt);
        // Destroyed is destroyed, and the craft drifts.
        next.get_mut(me).unwrap().systems[engine].destroyed = true;
        let gone = wear(&next, me);
        assert_eq!((gone.parts.clone(), gone.adrift), (vec![(name, 0.0)], true));
    }
}
