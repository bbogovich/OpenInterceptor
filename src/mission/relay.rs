//! # Going on in a wingman's craft
//!
//! When the player's craft is lost the battle need not be over: with `flight.take_over` the
//! player has the next craft of the squadron a few seconds later. The pilot of that craft keeps
//! the seat as far as the campaign is concerned; only the hands on the stick are the player's.
//!
//! ```text
//! craft lost ──▶ wait (`take_over` seconds) ──▶ hand_over ──▶ MissionRun::player is the other craft
//!       └ no wingman able to fly: the battle is lost, as without the rule
//! ```
//!
//! The simulation knows the player's craft only by its pilot, [`Pilot::External`]: whoever steers
//! from outside. So changing craft means changing the pilot of one ship, and telling the other
//! wingmen whom to follow.

use super::MissionRun;
use crate::content::scenario::AiRole;
use crate::sim::{Pilot, Ship, ShipId, World};

impl MissionRun {
    /// The wingman whose craft the player would get: the first of the squadron that can still fly.
    fn successor(&self, w: &World) -> Option<ShipId> {
        let able = |s: &Ship| {
            let follows = matches!(&s.pilot, Pilot::Ai(a) if a.leader == Some(self.player) && !a.fetcher);
            follows && !s.disabled && !s.yielded && s.pilot_health.is_none_or(|h| h > 0.0)
        };
        let wing = self.def.roles.iter().zip(&self.roles).filter(|(d, _)| d.ai == AiRole::Wingman);
        wing.flat_map(|(_, r)| &r.members).copied().find(|m| w.get(*m).is_some_and(able))
    }

    /// The player's craft is lost. Whether the battle goes on for the player all the same: there
    /// is another craft to take over, and when the wait is over this does it.
    pub(super) fn relay(&mut self, w: &mut World) -> bool {
        let Some(wait) = self.take_over else { return false };
        let Some(next) = self.successor(w) else { return false };
        let since = *self.lost_at.get_or_insert(w.time);
        if w.time - since >= f64::from(wait) {
            self.hand_over(w, next);
            self.lost_at = None;
        }
        true
    }

    /// Whether the player is between two craft.
    pub fn between_craft(&self) -> bool {
        self.lost_at.is_some() && self.debrief.is_none()
    }

    fn hand_over(&mut self, w: &mut World, next: ShipId) {
        let old = self.player;
        // A dead pilot's craft can still be there: nobody steers it any more.
        if let Some(s) = w.get_mut(old) {
            s.controls = Default::default();
        }
        for s in &mut w.ships {
            if let Pilot::Ai(a) = &mut s.pilot {
                if a.leader == Some(old) {
                    a.leader = Some(next);
                }
            }
        }
        // The throttle is where the player left it: this craft has never had one set, because its
        // pilot asks for a speed. (The slot of a lost craft keeps its last values.)
        let (throttle, reverse) = w.ships.get(old.index as usize).map_or((0.0, false), |s| (s.throttle, s.reverse));
        if let Some(s) = w.get_mut(next) {
            (s.throttle, s.reverse) = (throttle, reverse);
            s.pilot = Pilot::External;
            s.controls = Default::default();
        }
        if let Some(g) = self.player_group.and_then(|g| w.groups.get_mut(g)) {
            *g = vec![next];
        }
        if w.jump_held == Some(old) {
            w.jump_held = Some(next);
        }
        self.player = next;
    }
}

#[cfg(test)]
mod tests {
    use crate::mission::tests::mission;
    use crate::mission::MissionRun;
    use crate::sim::{combat, Pilot, World};

    const WING: &str = "player: {class: fighter}\nroles:\n  wing: {class: fighter, ai: wingman, count: 2}\n  foe: {class: raider, ai: idle, at: {distance: 40km}}\n  hunter: {class: raider, ai: enemy, arrive: time > 1h, goal: {attack: player}}\nobjectives: {win: destroyed_all(foe)}\n";

    fn run(w: &mut World, m: &mut MissionRun, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            w.step();
            m.update(w);
        }
    }

    #[test]
    fn the_player_goes_on_in_the_next_craft_until_there_is_none() {
        let (mut w, mut m) = mission(WING);
        m.take_over = Some(2.0);
        let (lead, wing) = (m.player, m.roles[0].members.clone());
        run(&mut w, &mut m, 0.1);
        w.get_mut(lead).unwrap().throttle = 0.7;
        combat::blow_up(&mut w, lead);
        run(&mut w, &mut m, 1.5);
        assert!(m.between_craft() && m.player == lead && m.debrief.is_none());
        run(&mut w, &mut m, 1.0);
        assert!(!m.between_craft() && m.player == wing[0]);
        assert_eq!(w.get(wing[0]).unwrap().throttle, 0.7, "at the speed the player had set");
        assert!(matches!(w.get(wing[0]).unwrap().pilot, Pilot::External));
        assert!(matches!(&w.get(wing[1]).unwrap().pilot, Pilot::Ai(a) if a.leader == Some(wing[0])), "and is followed");
        assert_eq!(w.groups[m.player_group.unwrap()], [wing[0]], "who hunts the player hunts this craft");
        // The next one in line is lost while the player waits for it: the other is there.
        combat::blow_up(&mut w, wing[0]);
        run(&mut w, &mut m, 2.5);
        assert!(m.player == wing[1] && m.debrief.is_none());
        combat::blow_up(&mut w, wing[1]);
        run(&mut w, &mut m, 0.1);
        let d = m.debrief.as_ref().unwrap();
        assert!(d.result == "killed" && d.player_lost);
    }

    #[test]
    fn a_wingman_who_cannot_fly_is_no_help_and_without_the_rule_it_is_over() {
        let (mut w, mut m) = mission(WING);
        m.take_over = Some(2.0);
        let (lead, wing) = (m.player, m.roles[0].members.clone());
        run(&mut w, &mut m, 0.1);
        w.get_mut(wing[0]).unwrap().yielded = true;
        combat::blow_up(&mut w, lead);
        run(&mut w, &mut m, 2.5);
        assert_eq!(m.player, wing[1]);
        let (mut w, mut m) = mission(WING);
        run(&mut w, &mut m, 0.1);
        combat::blow_up(&mut w, m.player);
        run(&mut w, &mut m, 0.1);
        assert_eq!(m.debrief.as_ref().unwrap().result, "killed");
    }
}
