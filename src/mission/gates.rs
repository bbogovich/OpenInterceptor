//! Who is about to come by which jump point, and the bubble that says so beforehand.
//!
//! With `flight.jump_points.notice` a jump point opens some seconds before a role or a wave
//! comes out of it: the player sees where, on the radar and outside. So the point has to be
//! chosen when it opens, not when the craft arrive, and is remembered until then. Once nobody
//! is on the way there any more, it closes again. How an open jump point looks is worked out
//! from its times alone ([`crate::sim::jump::JumpPoint`]).

use super::{MissionRun, World};
use crate::content::mission::Arrival;
use glam::Vec3;

impl MissionRun {
    /// How long before somebody comes by `at` its jump point opens, seconds; 0: it does not.
    pub(super) fn notice(w: &World, at: &Arrival) -> f32 {
        match &w.rules.flight.jump_points {
            Some(j) if at.jump_point.is_some() && !w.jump_points.is_empty() => j.notice,
            _ => 0.0,
        }
    }

    /// Opens the jump point for craft due at `due`, once it is time to. `gate` is the one opened
    /// before; the answer is what to remember.
    pub(super) fn announce(&mut self, w: &mut World, at: &Arrival, due: f64, gate: Option<Vec3>) -> Option<Vec3> {
        let notice = Self::notice(w, at) as f64;
        if gate.is_some() || notice <= 0.0 || w.time < due - notice {
            return gate;
        }
        let place = self.arrival_point(w, at);
        w.open_jump_point(place);
        Some(place)
    }

    /// Closes the jump points nobody is on the way to any more.
    pub(super) fn close_gates(&mut self, w: &mut World) {
        let over = self.debrief.is_some(); // nobody comes any more
        let mut awaited: Vec<Vec3> = Vec::new();
        if !over {
            awaited.extend(self.roles.iter().filter(|r| !r.arrived).filter_map(|r| r.gate));
            awaited.extend(self.waves_gate.iter().flatten());
        }
        let now = w.time;
        for j in w.jump_points.iter_mut().filter(|j| j.open()) {
            if !awaited.contains(&j.at) {
                j.closed = Some(now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::mission::MissionDef;
    use crate::content::rules::JumpRules;
    use crate::content::schema::Get;
    use crate::sim::test_support::{rules, shapes};
    use std::sync::Arc;

    const TEXT: &str = "player: {class: fighter}
jump_points: [{distance: 9km, bearing: [40, 0]}]
roles:
  late: {class: raider, ai: idle, arrive: time > 1s, at: {jump_point: other}}
waves:
  - {role: late, when: arrived(late), after: 5s}
objectives: {win: time > 500s}
";

    #[test]
    fn a_jump_point_opens_before_somebody_comes_and_closes_after_the_last() {
        let mut r = (*rules()).clone();
        r.flight.jump_points = Some(JumpRules { notice: 15.0, open_time: 2.0, ..Default::default() });
        let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
        let doc = crate::formats::yaml::parse(TEXT).unwrap();
        let def = MissionDef::parse("t", Get(&doc), 0, &classes, &r.difficulty_levels).unwrap();
        let s = shapes(&r);
        let (mut w, mut m) = MissionRun::start(&def, Arc::new(r), s, None).unwrap();
        // Opened, first craft, second craft, closed: the times.
        let (mut opened, mut came, mut closed) = (None, Vec::new(), None);
        for _ in 0..(45.0 / crate::sim::TICK) as usize {
            w.step();
            m.update(&mut w);
            let open: Vec<Vec3> = w.jump_points.iter().filter(|j| j.open()).map(|j| j.at).collect();
            if let Some(at) = open.first() {
                opened.get_or_insert(w.time);
                assert!(at.length() > 8000.0, "not the one the player came by: {at}");
            } else if opened.is_some() {
                closed.get_or_insert(w.time);
            }
            if m.roles[0].members.len() > came.len() {
                came.push(w.time);
                let there = w.get(m.roles[0].members[0]).unwrap().position;
                assert!(there.distance(w.jump_points[1].at) < 500.0, "{there}");
            }
        }
        let opened = opened.expect("it opens");
        assert_eq!(came.len(), 2);
        assert!((came[0] - opened - 15.0).abs() < 0.1, "15 s before the first: {opened} {came:?}");
        // The second is announced as the first comes: it stays open for both.
        assert!((came[1] - came[0] - 15.0).abs() < 0.1, "{came:?}");
        assert!((closed.expect("it closes") - came[1]).abs() < 0.1);
    }
    #[test]
    fn a_role_can_name_one_of_the_missions_own_jump_points() {
        let mut r = (*rules()).clone();
        r.flight.jump_points = Some(JumpRules::default());
        let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
        let text = TEXT
            .replace("[{distance: 9km, bearing: [40, 0]}]", "[{distance: 9km}, {distance: 7km, bearing: [90, 0]}]")
            .replace("jump_point: other", "jump_point: 2");
        let read = |t: &str| {
            let doc = crate::formats::yaml::parse(t).unwrap();
            MissionDef::parse("t", Get(&doc), 0, &classes, &r.difficulty_levels)
        };
        let def = read(&text).unwrap();
        assert!(read(&text.replace("jump_point: 2", "jump_point: 0")).is_err(), "they count from 1");
        let s = shapes(&r);
        let (mut w, mut m) = MissionRun::start(&def, Arc::new(r.clone()), s, None).unwrap();
        for _ in 0..(2.0 / crate::sim::TICK) as usize {
            w.step();
            m.update(&mut w);
        }
        let there = w.get(m.roles[0].members[0]).unwrap().position;
        assert!((there.length() - 7000.0).abs() < 500.0, "{there}");
    }
}
