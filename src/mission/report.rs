//! # A battle as it stands, in words
//!
//! What the mission editor shows of a battle it tries: which waves have come, who is left and
//! what each group is doing now. Reading only: nothing here changes the battle.

use super::*;
use crate::sim::tactics::GoalKind;

/// One group of the mission now.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupNow {
    pub name: String,
    /// Whether any of it has come.
    pub arrived: bool,
    /// Craft still there, and how many have entered.
    pub left: usize,
    pub entered: usize,
    /// What its craft are doing, in words; empty if nobody is there.
    pub doing: String,
    /// Metres from the player to the nearest of them.
    pub nearest: Option<f32>,
}

/// One wave of the mission now.
#[derive(Debug, Clone, PartialEq)]
pub struct WaveNow {
    /// Its place in `waves:`, from 1.
    pub number: usize,
    pub group: String,
    /// How often it has come.
    pub come: u32,
}

impl MissionRun {
    /// The mission's waves and how often each has come.
    pub fn waves_now(&self) -> Vec<WaveNow> {
        let name = |role: usize| self.def.roles.get(role).map_or(String::new(), |r| r.name.clone());
        let waves = self.def.waves.iter().zip(&self.waves_done).enumerate();
        waves.map(|(k, (wave, &come))| WaveNow { number: k + 1, group: name(wave.role), come }).collect()
    }

    /// The groups of the mission: who is left and what they are doing.
    pub fn groups_now(&self, w: &World) -> Vec<GroupNow> {
        let me = w.get(self.player).map(|s| s.position);
        self.def
            .roles
            .iter()
            .enumerate()
            .zip(&self.roles)
            .map(|((i, def), run)| {
                let live: Vec<ShipId> = run.members.iter().copied().filter(|&m| w.get(m).is_some()).collect();
                let distance = |m: &ShipId| Some(w.get(*m)?.position.distance(me?));
                let nearest = live.iter().filter_map(distance).reduce(f32::min);
                let doing = live.first().map_or(String::new(), |&first| self.doing(w, i, first));
                GroupNow {
                    name: def.name.clone(),
                    arrived: run.arrived,
                    left: live.len(),
                    entered: run.members.len(),
                    doing,
                    nearest,
                }
            })
            .collect()
    }

    /// What the craft `ship` of group `role` is doing: its line of orders if it is under any,
    /// else what its pilot is after.
    fn doing(&self, w: &World, role: usize, ship: ShipId) -> String {
        if w.get(ship).is_some_and(|s| s.disabled) {
            return "disabled".into();
        }
        if self.is_tasked(ship) {
            if let Some(line) = self.order_now(ship) {
                let names = line.goal.as_ref().map_or(String::new(), |g| g.names.join(", "));
                return format!("{} {names}", line.order.word().replace('_', " ")).trim().to_string();
            }
        }
        let Some(Pilot::Ai(pilot)) = w.get(ship).map(|s| &s.pilot) else { return String::new() };
        let after = pilot.goal.and_then(|g| {
            let verb = match g.kind {
                GoalKind::Guard => "guard",
                GoalKind::Take => "take",
                GoalKind::Attack => "attack",
            };
            Some(format!("{verb} {}", self.def.roles.get(g.group)?.name))
        });
        let behaviour = pilot.def.and_then(|b| w.rules.behaviours.get(b.0 as usize)).map(|b| b.id.replace('_', " "));
        let escort = self.def.roles[role].escort.as_ref().map(|e| format!("escort {e}"));
        after.or(escort).or(behaviour).unwrap_or_default()
    }
}
