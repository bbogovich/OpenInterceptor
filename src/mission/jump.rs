//! The change from a mission's first part to its second ([`JumpDef`]).
//!
//! The simulation only knows that one ship's hyperdrive is *held* ([`World::jump_held`]):
//! when its countdown ends, the ship stays and an event says so. What happens then is
//! decided here: the player's side is set down in the new place, everything else is left
//! behind, and the roles that wait for `jumped` arrive like any others.

use super::{MissionRun, World};
use crate::content::mission::JumpDef;
use crate::content::rules::Ruleset;
use crate::sim::{fill_protection, Ship, ShipId, SimEvent, SystemState};
use glam::{Quat, Vec3};

impl MissionRun {
    /// One tick of `jump:`: opens the way, makes the jump, and guards the way home.
    pub(super) fn second_part(&mut self, w: &mut World, lines: &mut Vec<String>) {
        // A second handle on the definition (not a copy), so that `self` is free to be changed.
        let def = self.def.clone();
        let Some(j) = &def.jump else { return };
        if self.jumped {
            self.guard_way_home(w, j, lines);
        } else {
            if !self.jump_ready && self.holds(w, &j.when) {
                self.jump_ready = true;
                w.jump_held = Some(self.player);
                lines.push(j.ready.clone());
            }
            if w.events.iter().any(|e| matches!(e, SimEvent::JumpHeld { ship } if *ship == self.player)) {
                self.make_jump(w, j, lines);
            }
        }
    }

    /// Too far from the ship that takes the player home, the countdown is broken off.
    fn guard_way_home(&self, w: &mut World, j: &JumpDef, lines: &mut Vec<String>) {
        let Some(home) = &j.home else { return };
        let Some(me) = w.get(self.player).filter(|p| p.hyperspace.is_some()).map(|p| p.position) else { return };
        let near = |m: &ShipId| w.get(*m).is_some_and(|s| s.position.distance(me) <= home.within);
        if !self.roles[home.role].members.iter().any(near) {
            if let Some(p) = w.get_mut(self.player) {
                p.hyperspace = None;
            }
            lines.push(home.line.clone());
        }
    }

    fn make_jump(&mut self, w: &mut World, j: &JumpDef, lines: &mut Vec<String>) {
        self.jumped = true;
        w.jump_held = None;
        let me = w.ships[self.player.index as usize].faction;
        // A module goes where its ship goes, whichever side it counts for.
        let hub_of = |w: &World, id: ShipId| w.get(id).and_then(|s| s.mount).map_or(id, |(hub, _, _)| hub);
        for id in w.live_ids() {
            let hub = hub_of(w, id);
            if w.get(hub).is_none_or(|s| s.faction != me) {
                w.leave(id);
            }
        }
        w.clear_battlefield();
        if let Err(e) = w.set_place(j.environment.as_deref()) {
            lines.push(format!("MISSION ERROR: {e}"));
        }
        std::sync::Arc::make_mut(&mut self.def).player_position = j.at;
        // The jump points of the first part are left behind; here is the one it comes out of.
        w.jump_points.clear();
        let mut speed = 0.0;
        if w.sky_exit().is_none() {
            w.add_jump_point(j.at);
            speed = w.rules.flight.jump_points.as_ref().map_or(0.0, |r| r.arrival_speed);
        }

        // The player in the middle, the others alternately to the right and the left. Big
        // ships need more room than the spacing gives.
        let radius = |w: &World, id: ShipId| w.get(id).map_or(0.0, |s| w.shapes[s.class.0 as usize].radius);
        let mut side: Vec<ShipId> =
            w.live_ids().into_iter().filter(|id| w.get(*id).is_some_and(|s| s.mount.is_none())).collect();
        side.sort_by_key(|id| *id != self.player);
        // The outermost ship so far on either side: its distance from the player, and its size.
        let mut outer = [(0.0, side.first().map_or(0.0, |id| radius(w, *id))); 2];
        for (k, &id) in side.iter().enumerate() {
            let mut x = 0.0;
            if k > 0 {
                let (r, (at, size)) = (radius(w, id), outer[k % 2]);
                let out = at + j.spacing.max(size + r + 20.0);
                outer[k % 2] = (out, r);
                x = if k % 2 == 0 { -out } else { out };
            }
            if let Some(s) = w.get_mut(id) {
                s.position = j.at + Vec3::X * x;
                s.rotation = Quat::IDENTITY;
                (s.velocity, s.angular_velocity) = (Vec3::NEG_Z * speed, Vec3::ZERO);
                (s.hyperspace, s.target, s.lock) = (None, None, Default::default());
            }
        }
        let rearms = j.rearm.as_ref().is_some_and(|c| self.holds(w, c));
        let rules = w.rules.clone();
        for id in w.live_ids() {
            let Some(s) = w.get_mut(id) else { continue };
            if j.repair {
                repair(s, &rules);
            }
            if rearms {
                rearm(s, &rules, &j.rearm_except);
            }
        }
        lines.push("HYPERJUMP COMPLETE".into());
    }
}

/// Makes a ship whole: hull, shields, armour, energy, launchers and systems.
fn repair(s: &mut Ship, rules: &Ruleset) {
    let class = rules.ship(s.class);
    (s.hull, s.energy, s.disabled) = (class.hull, class.energy, false);
    fill_protection(s, rules);
    s.systems = class.systems.iter().map(|&k| SystemState::from_def(k, rules.system(k))).collect();
    s.beam_hp = class.beams.iter().map(|b| rules.beam(*b).hit_points).collect();
    s.rack_hp = class.missiles.iter().map(|(m, _)| rules.missile(*m).launcher_hit_points).collect();
    s.repairing = None;
}

/// Fills a ship's racks, except those of the missiles `except` names.
fn rearm(s: &mut Ship, rules: &Ruleset, except: &[String]) {
    for (rack, full) in s.missiles.iter_mut().zip(&rules.ship(s.class).missiles) {
        if !except.contains(&rules.missile(rack.0).id) {
            rack.1 = rack.1.max(full.1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::equipment::SystemKind;
    use crate::content::mission::MissionDef;
    use crate::content::schema::Get;
    use crate::sim::test_support::{rules, shapes};

    const TEXT: &str = "player: {class: fighter}
roles:
  picket: {class: raider, ai: idle, at: {distance: 5km}}
  tender: {class: fighter, ai: idle, faction: FACTION, at: {distance: 900m, bearing: [90, 0]}}
  bystander: {class: raider, ai: idle, arrive: time > 1000s}
  keep: {class: base, ai: idle, faction: FOE, arrive: jumped, at: {distance: 6km}}
jump:
  when: destroyed_all(picket)
  ready: The way is open
  at: [0, 0, 6000]
  spacing: 200m
  repair: yes
  rearm: yes
  home: {role: tender, within: 1km, line: Come closer}
objectives: {win: destroyed(keep), secured: jumped and time > 20s, lose: destroyed(tender) and not jumped}
";

    fn start() -> (World, MissionRun) {
        let r = rules();
        let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
        let of = |class: &str| r.factions[r.ship(r.ship_id(class).unwrap()).faction.0 as usize].id.clone();
        let text = TEXT.replace("FACTION", &of("fighter")).replace("FOE", &of("raider"));
        let doc = crate::formats::yaml::parse(&text).unwrap();
        let def = MissionDef::parse("t", Get(&doc), 0, &classes, &r.difficulty_levels).unwrap();
        let s = shapes(&r);
        MissionRun::start(&def, r, s, None).unwrap()
    }

    /// Runs until `done` or `secs` have passed; returns the lines said.
    fn run(w: &mut World, m: &mut MissionRun, secs: f32, done: impl Fn(&MissionRun) -> bool) -> Vec<String> {
        let mut out = Vec::new();
        for _ in 0..(secs / crate::sim::TICK) as usize {
            w.step();
            out.extend(m.update(w));
            if done(m) {
                break;
            }
        }
        out
    }

    /// The test's fighter may have no hyperdrive: a countdown is all that matters here.
    fn count_down(w: &mut World, m: &MissionRun) {
        let p = w.get_mut(m.player).unwrap();
        if p.system(SystemKind::Hyperdrive).is_none() {
            let mut s = p.systems[0];
            s.kind = SystemKind::Hyperdrive;
            p.systems.push(s);
        }
        p.hyperspace = Some(0.05);
    }

    #[test]
    fn the_second_part_takes_the_players_side_along_and_leaves_the_rest() {
        let (mut w, mut m) = start();
        let (picket, tender) = (m.roles[0].members[0], m.roles[1].members[0]);
        assert!(!m.roles[3].arrived);
        w.ships[picket.index as usize].alive = false;
        let lines = run(&mut w, &mut m, 0.1, |_| false);
        assert!(lines.iter().any(|l| l == "The way is open"), "{lines:?}");

        w.get_mut(m.player).unwrap().hull = 1.0;
        let full = w.rules.ship(w.ships[m.player.index as usize].class).missiles.clone();
        w.get_mut(m.player).unwrap().missiles.iter_mut().for_each(|r| r.1 = 0);
        count_down(&mut w, &m);
        run(&mut w, &mut m, 1.0, |m| m.jumped);
        assert!(m.jumped && m.debrief.is_none(), "it is not a retreat");
        let p = w.get(m.player).unwrap();
        assert_eq!((p.position, p.hull), (Vec3::new(0.0, 0.0, 6000.0), w.rules.ship(p.class).hull));
        assert_eq!(p.missiles, full, "racks full again");
        let beside = w.get(tender).expect("came along").position;
        assert!((beside - p.position).length() >= 200.0, "{beside}");
        run(&mut w, &mut m, 0.1, |_| false);
        let keep = w.get(m.roles[3].members[0]).expect("waits there");
        assert!(keep.position.length() < 1.0, "bearings count from the new place: {}", keep.position);
    }

    #[test]
    fn the_way_home_is_near_its_ship_and_a_secured_battle_ends_as_won() {
        let (mut w, mut m) = start();
        w.ships[m.roles[0].members[0].index as usize].alive = false;
        run(&mut w, &mut m, 0.1, |_| false);
        count_down(&mut w, &m);
        run(&mut w, &mut m, 1.0, |m| m.jumped);
        run(&mut w, &mut m, 25.0, |m| m.secured);
        assert!(m.secured && m.debrief.is_none(), "won, and it goes on");

        w.get_mut(m.player).unwrap().position += Vec3::Z * 5000.0;
        count_down(&mut w, &m);
        let lines = run(&mut w, &mut m, 0.03, |_| false);
        assert!(lines.contains(&"Come closer".to_string()), "{lines:?}");
        assert!(w.get(m.player).unwrap().hyperspace.is_none());

        let tender = w.get(m.roles[1].members[0]).unwrap().position;
        w.get_mut(m.player).unwrap().position = tender + Vec3::Z * 300.0;
        count_down(&mut w, &m);
        run(&mut w, &mut m, 1.0, |m| m.debrief.is_some());
        let d = m.debrief.as_ref().unwrap();
        assert_eq!((d.result.as_str(), d.player_lost), ("win", false));
    }

    #[test]
    fn a_secured_battle_is_won_even_when_the_player_is_lost() {
        let (mut w, mut m) = start();
        m.secured = true;
        w.ships[m.player.index as usize].alive = false;
        m.update(&mut w);
        let d = m.debrief.as_ref().unwrap();
        assert_eq!((d.result.as_str(), d.player_lost), ("win", true));
    }

    #[test]
    fn a_jump_names_a_role_that_exists() {
        let r = rules();
        let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
        let text =
            TEXT.replace("FACTION", "x").replace("FOE", "y").replace("home: {role: tender", "home: {role: tendr");
        let doc = crate::formats::yaml::parse(&text).unwrap();
        let e = MissionDef::parse("t", Get(&doc), 0, &classes, &r.difficulty_levels).unwrap_err();
        assert!(e.contains("tendr"), "{e}");
    }
}
