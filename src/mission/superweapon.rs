//! # The mission's side of a superweapon
//!
//! The simulation runs the gun ([`crate::sim::superweapon`]); the mission says at whom it is
//! fired and from when (`roles.<id>.superweapon`), and which craft hold out until then
//! (`roles.<id>.holds_out`). Its conditions ask `fired(role)` and `time_to_fire(role)`, so that
//! everything round the shot, reinforcements and radio lines, follows its clock instead of
//! repeating its numbers.

use super::{MissionRun, RoleRun};
use crate::sim::{superweapon, World};

/// What `time_to_fire` answers while nobody charges anything.
pub(super) const NEVER: f32 = 1.0e9;

/// Whether a member of the role has fired its superweapon, and the beam has ended.
pub(super) fn fired(w: &World, r: &RoleRun) -> bool {
    w.superweapons.iter().any(|c| c.spent && r.members.contains(&c.firer))
}

/// Seconds until the next member of the role fires; 0 once one has.
pub(super) fn time_to_fire(w: &World, r: &RoleRun) -> f32 {
    let charging = |c: &&superweapon::Charge| r.members.contains(&c.firer) && (c.spent || w.get(c.firer).is_some());
    w.superweapons.iter().filter(charging).map(|c| superweapon::time_left(w, c)).fold(NEVER, f32::min)
}

impl MissionRun {
    /// Starts the guns whose time has come, and tells the craft that have to hold out so.
    pub(super) fn superweapons(&mut self, w: &mut World) {
        let def = self.def.clone();
        for (i, role) in def.roles.iter().enumerate() {
            if let Some(s) = &role.superweapon {
                if !self.roles[i].members.is_empty() && s.when.as_ref().is_none_or(|c| self.holds(w, c)) {
                    // (`arm` does nothing for one that is charging already.)
                    self.roles[i].members.iter().for_each(|m| superweapon::arm(w, *m, s.target));
                }
                if s.closes_to.is_some() {
                    let ours = &self.roles[i].members;
                    let own = w.superweapons.iter_mut().filter(|c| ours.contains(&c.firer));
                    own.for_each(|c| c.closes_to = s.closes_to);
                }
                if let Some(fires) = &s.fires {
                    let held = !self.holds(w, fires);
                    let ours = &self.roles[i].members;
                    w.superweapons.iter_mut().filter(|c| ours.contains(&c.firer)).for_each(|c| c.held = held);
                }
            }
            if let Some(h) = &role.holds_out {
                let holds = h.when.as_ref().is_none_or(|c| self.holds(w, c));
                let floors = if holds { (h.hull, h.shields) } else { (0.0, 0.0) };
                for m in &self.roles[i].members {
                    if let Some(s) = w.get_mut(*m) {
                        (s.hull_floor, s.shield_floor) = floors;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::content::mission::MissionDef;
    use crate::content::rules::{DamageMode, Ruleset};
    use crate::content::schema::Get;
    use crate::formats::yaml;
    use crate::mission::MissionRun;
    use crate::sim::test_support::{rules, shapes};
    use crate::sim::{combat, World};
    use std::sync::Arc;

    /// A battle whose `raider`s have a superweapon of two seconds.
    fn start(text: &str) -> Result<(World, MissionRun), String> {
        let mut r: Ruleset = (*rules()).clone();
        let k = r.ship_id("raider").unwrap().0 as usize;
        let gun = "stages: [{time: 2s}]\nbeam: {time: 0.5s}\nbreaks: [shields, engines]\n";
        r.ships[k].superweapon = Some(crate::content::superweapon::tests::weapon(gun).unwrap());
        let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
        let doc = yaml::parse(text).unwrap();
        let def = MissionDef::parse("t", Get(&doc), 0, &classes, &r.difficulty_levels)?;
        let r = Arc::new(r);
        MissionRun::start(&def, r.clone(), shapes(&r), None)
    }

    fn run(w: &mut World, m: &mut MissionRun, seconds: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for _ in 0..(seconds * 60.0) as usize {
            w.step();
            lines.extend(m.update(w));
        }
        lines
    }

    const GUN: &str = "roles:\n  prey: {class: fighter, ai: idle, at: {distance: 3km}, holds_out: {hull: 50%, while: not fired(ring)}}\n  ring: {class: raider, ai: idle, at: {distance: 9km}, superweapon: {target: prey, when: time > 1s}, holds_out: {hull: 100%, shields: 20%, while: not fired(ring)}}\n";

    #[test]
    fn the_battle_follows_the_guns_clock() {
        let text = format!(
            "{GUN}  help: {{class: fighter, arrive: time_to_fire(ring) <= 1s}}\nchatter:\n  - {{when: fired(ring), line: Done}}\nobjectives: {{lose: time > 1h}}\n"
        );
        let (mut w, mut m) = start(&text).unwrap();
        run(&mut w, &mut m, 0.9);
        assert!(w.superweapons.is_empty(), "not its time yet");
        assert_eq!(m.evaluate(&w, "time_to_fire(ring) > 1000s", &[]).unwrap(), "true");
        run(&mut w, &mut m, 0.9);
        assert!(w.superweapons.len() == 1 && !m.roles[2].arrived);
        run(&mut w, &mut m, 0.5);
        assert!(m.roles[2].arrived, "a second before the shot");
        let lines = run(&mut w, &mut m, 2.0);
        assert!(lines.contains(&"Done".to_string()));
        assert!(w.get(m.roles[0].members[0]).is_none(), "whatever it held out against");
        assert_eq!(m.evaluate(&w, "time_to_fire(ring)", &[]).unwrap(), "0");
    }

    #[test]
    fn it_comes_closer_while_it_charges() {
        let gun = GUN.replace("target: prey, when", "target: prey, closes_to: 1km, when");
        let (mut w, mut m) = start(&format!("{gun}objectives: {{lose: time > 1h}}\n")).unwrap();
        run(&mut w, &mut m, 0.5);
        let (prey, ring) = (m.roles[0].members[0], m.roles[1].members[0]);
        let gap = |w: &World| w.get(prey).unwrap().position.distance(w.get(ring).unwrap().position);
        let first = gap(&w);
        assert!(first > 5000.0, "{first}");
        run(&mut w, &mut m, 1.5); // it charges from 1 s on, for two
        assert!((gap(&w) - (first + 1000.0) * 0.5).abs() < 150.0, "half way: {}", gap(&w));
        run(&mut w, &mut m, 0.99);
        assert!((gap(&w) - 1000.0).abs() < 100.0, "there as it fires: {}", gap(&w));
    }

    #[test]
    fn what_holds_out_gives_way_only_so_far() {
        let (mut w, mut m) = start(&format!("{GUN}objectives: {{lose: time > 1h}}\n")).unwrap();
        run(&mut w, &mut m, 0.1);
        let (prey, ring) = (m.roles[0].members[0], m.roles[1].members[0]);
        let batter = |w: &mut World| {
            for mode in [DamageMode::Normal, DamageMode::BypassShields, DamageMode::Permeator, DamageMode::Enveloping] {
                for id in [prey, ring] {
                    let at = w.get(id).unwrap().position;
                    combat::apply_hit(w, id, 1.0e6, at, mode, 1.0);
                }
            }
        };
        batter(&mut w);
        let full = |w: &World, id| w.rules.ship(w.get(id).unwrap().class).hull;
        assert_eq!(w.get(prey).unwrap().hull, full(&w, prey) * 0.5, "it shows what it took");
        let s = w.get(ring).unwrap();
        assert_eq!(s.hull, full(&w, ring));
        assert!(s.shield_max > 0.0 && (s.shield_fore - s.shield_max * 0.2).abs() < 1e-3);
        // Once it has fired the promise is over.
        run(&mut w, &mut m, 4.0);
        let at = w.get(ring).unwrap().position;
        combat::apply_hit(&mut w, ring, 1.0e6, at, DamageMode::Normal, 1.0);
        assert!(w.get(ring).is_none());
    }

    #[test]
    fn a_counted_objective_pays_for_each_whatever_the_result() {
        let text = "roles:\n  prey: {class: fighter, count: 3, ai: idle, at: {distance: 3km}}\nobjectives: {lose: time > 1s}\nsecondary:\n  saved: {text: See them away, each: escaped(prey), of: members(prey), reward: [money(1000)]}\n  none: {hidden: yes, text: Lost, each: 3 - members(prey), reward: [money(5)]}\ndebrief: {lose: Plain, retreat: Gone}\ndebrief_if:\n  - {result: retreat, when: time >= 0, text: No}\n  - {result: lose, when: escaped(prey) >= 3, text: All}\n  - {result: lose, when: escaped(prey) >= 2, text: Two of {enemy}}\n";
        let text = text.replace("Two of {enemy}", "\"Two of {enemy}\"");
        let (mut w, mut m) = start(&text).unwrap();
        assert_eq!(m.closing_words(&w, "lose"), "Plain");
        for id in m.roles[0].members.iter().take(2) {
            w.leave(*id);
        }
        run(&mut w, &mut m, 1.2);
        let d = m.debrief.as_ref().unwrap();
        assert_eq!(d.campaign, ["money(1000)", "money(1000)"]);
        assert_eq!(d.optional, [("Secondary: See them away (2 of 3)".to_string(), true)]);
        assert_eq!(d.text, "Two of craft", "the first that fits, with its names");
        let bad = |task: &str| start(&text.replace("each: escaped(prey), of", task)).err().unwrap();
        assert!(bad("each: alive(prey), of").contains("not a number"));
        assert!(bad("when: alive(prey), each: escaped(prey), of").contains("leave out"));
    }

    #[test]
    fn a_truce_is_for_this_battle_only() {
        let text = |more: &str| format!("roles: {{a: {{class: raider}}}}\nobjectives: {{lose: time > 1h}}\n{more}");
        let foes = |w: &World, a: &str, b: &str| {
            let id = |f: &str| w.rules.faction_id(f).unwrap();
            w.rules.hostile(id(a), id(b))
        };
        let (w, m) = start(&text("friendly: [[red, blue]]\nhostile: [[grey, blue]]\n")).unwrap();
        assert!(!foes(&w, "blue", "red") && foes(&w, "blue", "grey"));
        assert_eq!((m.def.says_hostile("blue", "red"), m.def.says_hostile("blue", "grey")), (Some(false), Some(true)));
        assert_eq!(m.def.says_hostile("red", "grey"), None);
        let (w, _) = start(&text("")).unwrap();
        assert!(foes(&w, "blue", "red"));
        assert!(start(&text("friendly: [[red]]\n")).err().unwrap().contains("friendly"));
    }

    #[test]
    fn mistakes_are_named() {
        let end = "objectives: {lose: time > 1h}\n";
        let bad = |role: &str| start(&format!("roles:\n  a: {{class: raider, {role}}}\n{end}")).err().expect("refused");
        assert!(bad("superweapon: {when: time > 1s}").contains("target"));
        assert!(bad("superweapon: {target: nobody}").contains("nobody"));
        assert!(bad("holds_out: {while: time > 1s}").contains("hull"));
        assert!(bad("holds_out: {hull: 5%, while: maybe}").contains("holds_out.while"));
    }
}
