//! # Supply traffic
//!
//! What the map's supply view shows: every ship carrying goods for the player, where it is,
//! the way it still has to go and when it arrives. There are two kinds, and a campaign may use
//! either or both: the outposts' freighters ([`super::outposts`]) and the convoys of the supply
//! chain ([`super::logistics`]). Nothing here changes the campaign; the screen asks each frame
//! while the view is on.

use super::outposts::FreighterFlight;
use super::{distance, Campaign};
use crate::content::strategy::StrategyDef;

/// One supply ship (or convoy) under way.
#[derive(Debug, Clone, PartialEq)]
pub struct SupplyRun {
    /// Where it set out from, when that is known (a convoy only knows what lies ahead).
    pub from: Option<[f32; 2]>,
    pub pos: [f32; 2],
    /// The points it still passes, the last one its destination.
    pub ahead: Vec<[f32; 2]>,
    /// Hours until it arrives.
    pub hours: f64,
    /// Stopped by an attack that waits for the player's decision.
    pub held: bool,
}

impl Campaign {
    /// The player's supply ships under way; `flights` are this moment's freighters
    /// ([`Campaign::freighters_in_flight_into`]).
    pub fn supply_traffic(&self, def: &StrategyDef, flights: &[FreighterFlight]) -> Vec<SupplyRun> {
        let mut runs: Vec<SupplyRun> = flights
            .iter()
            .filter(|f| f.site.is_none() && f.sold.is_none())
            .map(|f| SupplyRun {
                from: Some(self.systems[f.from].pos),
                pos: f.pos,
                ahead: f.ahead.clone(),
                hours: (f.arrive - self.hours).max(0.0),
                held: false,
            })
            .collect();
        let Some(l) = &def.logistics else { return runs };
        // (What the corporations carry for themselves is not the player's.)
        for c in self.logistics.convoys.iter().filter(|c| c.owner.is_none()) {
            let mut way = 0.0;
            let mut last = c.pos;
            for p in &c.route {
                way += distance(last, *p);
                last = *p;
            }
            let hours = (way / l.convoy_speed) as f64;
            runs.push(SupplyRun { from: None, pos: c.pos, ahead: c.route.clone(), hours, held: c.held });
        }
        runs
    }
}

/// The view's one line of text: how many are under way, and when the next one arrives.
pub fn summary(runs: &[SupplyRun]) -> String {
    let held = runs.iter().filter(|r| r.held).count();
    let next = runs.iter().filter(|r| !r.held).map(|r| r.hours).min_by(f64::total_cmp);
    let mut s = match runs.len() {
        0 => return "No supply ships under way".into(),
        1 => "1 supply run".to_string(),
        n => format!("{n} supply runs"),
    };
    if let Some(h) = next {
        s += &format!(", next in {}", span(h));
    }
    if held > 0 {
        s += &format!(", {held} under attack");
    }
    s
}

/// A length of time in the largest unit that says enough: `40 min`, `5 h`, `3 days`.
pub fn span(hours: f64) -> String {
    match hours {
        h if h < 1.0 => format!("{:.0} min", (h * 60.0).max(1.0)),
        h if h < 48.0 => format!("{h:.0} h"),
        h => format!("{:.0} days", h / 24.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(hours: f64, held: bool) -> SupplyRun {
        SupplyRun { from: None, pos: [0.0; 2], ahead: vec![[1.0, 0.0]], hours, held }
    }

    #[test]
    fn the_summary_names_the_next_arrival_and_the_attacked() {
        assert_eq!(summary(&[]), "No supply ships under way");
        assert_eq!(summary(&[run(0.5, false)]), "1 supply run, next in 30 min");
        assert_eq!(summary(&[run(70.0, false), run(5.2, false)]), "2 supply runs, next in 5 h");
        assert_eq!(summary(&[run(1.0, true)]), "1 supply run, 1 under attack", "a held one does not arrive");
        assert_eq!(span(72.0), "3 days");
    }
}
