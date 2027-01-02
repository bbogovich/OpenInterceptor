//! # How hard the player's enemies try, in play
//!
//! The runtime of [`crate::content::escalation`]. A faction's rating is worked out anew whenever
//! it is asked for, from the campaign as it stands: so a saved game from before this existed has
//! the right rating at once. The one part that the campaign has to remember is how its last
//! battles went ([`Run`]): an easy victory adds to it, a defeat takes away, and time wears it
//! off in both directions.
//!
//! [`Campaign::fit_context`] is what a battle gets to know of all this, whether it is flown
//! ([`crate::sim::World::fit_context`]) or only reckoned out ([`crate::balance::win_chance`]).

use super::{Campaign, Loadout, MONTH};
use crate::content::escalation::{Climb, Progress};
use crate::content::rules::{BeamId, FitContext, MissileId, Ruleset, ShipClass};
use crate::content::strategy::StrategyDef;

/// How the last battles with one faction went.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub faction: String,
    /// The points as they were at the hour `at`; they have faded since (`easy.fades`).
    pub points: f32,
    pub at: f64,
}

/// How a battle ended, as far as this is concerned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ended {
    /// Won, nobody lost, with this much of the squadron's hulls left on average (0 to 1).
    Won { hull: f32 },
    /// Won without flying it, at these odds.
    Reckoned { odds: f32 },
    /// Lost, or a craft was lost whatever the result.
    Badly,
}

impl Campaign {
    /// The points `faction` has from the last battles, as they stand now.
    fn easy_points(&self, climb: &Climb) -> f32 {
        let run = self.story.runs.iter().find(|r| r.faction == climb.faction);
        run.map_or(0.0, |r| climb.easy.faded(r.points, ((self.hours - r.at) / MONTH) as f32))
    }

    /// The chapters the player has behind them: the steps of the story's arcs that were told, but
    /// for those still open or waiting to come round again.
    fn chapters_done(&self, def: &StrategyDef) -> usize {
        let told: usize = (0..def.story.arcs.len()).map(|a| self.steps_told(def, a)).sum();
        told.saturating_sub(self.story.open.len() + self.story.retries.len())
    }

    /// How hard `faction` tries by now; `None`: the campaign has no rule for it.
    pub fn rating(&self, def: &StrategyDef, faction: &str) -> Option<f32> {
        let climb = def.escalation.of(faction)?;
        Some(climb.rating(Progress {
            months: (self.hours / MONTH) as f32,
            chapters: self.chapters_done(def) as f32,
            alien_tech: self.story.alien.tech.max(1) as f32,
            topics: &self.topics_known(def),
            easy: self.easy_points(climb),
        }))
    }

    /// The ids of the topics the player has researched.
    fn topics_known(&self, def: &StrategyDef) -> Vec<String> {
        def.research.iter().zip(&self.known).filter(|(_, k)| **k).map(|(t, _)| t.id.clone()).collect()
    }

    /// When and against whom a battle of this campaign is fought, for `fits:` and `better:`.
    /// `own` is the class of a craft of the player's, `stances` the relations the battle uses.
    pub fn fit_context(
        &self,
        def: &StrategyDef,
        rules: &Ruleset,
        own: Option<&str>,
        stances: Vec<(String, bool)>,
    ) -> FitContext {
        let ratings = def.escalation.factions.iter();
        // One of a kind is gone once it was shot down in a battle the player flew, or taken.
        let once = rules.ships.iter().flat_map(|c| &c.better).filter(|b| b.unique);
        let mut gone: Vec<String> = once
            .map(|b| rules.ship(b.class).id.clone())
            .filter(|id| self.career.contains_key(&format!("destroyed({id})")) || self.salvaged.contains(id))
            .collect();
        gone.sort_unstable();
        gone.dedup();
        FitContext {
            tech: self.story.alien.tech.max(1) as u32,
            month: self.month_index(def, self.hours) as u32,
            topics: self.topics_known(def),
            ratings: ratings.filter_map(|c| Some((c.faction.clone(), self.rating(def, &c.faction)?))).collect(),
            against: own.and_then(|c| rules.ship_id(c)).map(|c| rules.faction(rules.ship(c).faction).id.clone()),
            stances,
            lot: 0,
            gone,
            stand_ins: self.stand_ins(def),
        }
    }

    /// A battle with `foes` (faction ids) is over: those with a rating think about it.
    pub fn battle_told(&mut self, def: &StrategyDef, foes: &[String], ended: Ended) {
        for climb in def.escalation.factions.iter().filter(|c| foes.contains(&c.faction)) {
            let easy = &climb.easy;
            let add = match ended {
                Ended::Won { hull } if hull >= easy.hull => easy.win,
                Ended::Reckoned { odds } if odds >= easy.odds => easy.win,
                Ended::Badly => -easy.lose,
                _ => continue,
            };
            let points = (self.easy_points(climb) + add).clamp(easy.least, easy.most);
            self.story.runs.retain(|r| r.faction != climb.faction);
            if points != 0.0 {
                self.story.runs.push(Run { faction: climb.faction.clone(), points, at: self.hours });
            }
        }
    }
}

impl Loadout {
    /// The class of a craft that is fitted with this: what a battle that is only reckoned out
    /// needs to know of it. (A flown one does more, see `app::flight::apply_loadout`.)
    pub fn on(&self, rules: &Ruleset, class: &ShipClass) -> ShipClass {
        let mut c = class.clone();
        let bare = |kind: &str| self.bare.iter().any(|b| b == kind);
        let beam = |id: &String| rules.beams.iter().position(|b| &b.id == id).map(|k| BeamId(k as u16));
        let rack = |(id, n): &(String, u32)| {
            rules.missiles.iter().position(|m| &m.id == id).map(|k| (MissileId(k as u16), *n))
        };
        if !self.beams.is_empty() || bare("beam") {
            c.beams = self.beams.iter().filter_map(beam).collect();
        }
        if !self.missiles.is_empty() || bare("missile") {
            c.missiles = self.missiles.iter().filter_map(rack).collect();
        }
        c.shields = self.shields.unwrap_or(if bare("shield") { 0.0 } else { c.shields });
        c.armor = self.armor.unwrap_or(c.armor);
        c
    }

    /// What `class` carries, as a loadout: for the enemies of a battle that is reckoned out.
    pub fn of(rules: &Ruleset, class: &ShipClass) -> Loadout {
        Loadout {
            beams: class.beams.iter().map(|b| rules.beams[b.0 as usize].id.clone()).collect(),
            missiles: class.missiles.iter().map(|(m, n)| (rules.missile(*m).id.clone(), *n)).collect(),
            shields: Some(class.shields),
            armor: Some(class.armor),
            ..Default::default()
        }
    }
}

/// How a battle ended for a squadron whose craft came back with `hulls` (`None`: lost).
pub fn ended(result: &str, hulls: &[Option<f32>]) -> Option<Ended> {
    let left: Vec<f32> = hulls.iter().flatten().copied().collect();
    match result {
        "lose" | "killed" => Some(Ended::Badly),
        _ if left.len() < hulls.len() => Some(Ended::Badly),
        "win" if !left.is_empty() => Some(Ended::Won { hull: left.iter().sum::<f32>() / left.len() as f32 }),
        // Drawn, or left early without a loss: that says nothing.
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::save::{read, write};
    use crate::content::strategy::tests::{build, SAMPLE};

    /// The sample campaign with a rule for its `enemy`.
    fn campaign() -> (StrategyDef, Campaign) {
        let rule = "\nescalation:\n  enemy: {start: 1, months: {each: 1, most: 3}, topics: {basics: 2}, easy: {win: 1, lose: 1.5, most: 2, least: -1, fades: 0.5}}\n";
        let (d, mut errors) = build(&format!("{SAMPLE}{rule}"));
        // (This build knows no factions at all, so every name of one is a complaint.)
        errors.retain(|e| !e.contains("unknown faction"));
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 1);
        c.known.iter_mut().for_each(|k| *k = false);
        c.hours = 0.0;
        (d, c)
    }

    #[test]
    fn a_rating_follows_time_and_knowledge() {
        let (d, mut c) = campaign();
        assert_eq!(c.rating(&d, "enemy"), Some(1.0));
        assert_eq!(c.rating(&d, "nobody"), None);
        c.hours = MONTH * 2.0;
        assert_eq!(c.rating(&d, "enemy"), Some(3.0));
        c.known[d.topic("basics").unwrap()] = true;
        assert_eq!(c.rating(&d, "enemy"), Some(5.0));
        c.hours = MONTH * 20.0;
        assert_eq!(c.rating(&d, "enemy"), Some(6.0), "the months count only so far");
    }

    #[test]
    fn easy_wins_raise_it_defeats_lower_it_and_both_fade() {
        let (d, mut c) = campaign();
        let foes = ["enemy".to_string()];
        let points = |c: &Campaign| c.rating(&d, "enemy").unwrap() - 1.0;
        c.battle_told(&d, &foes, Ended::Won { hull: 0.7 });
        assert_eq!(points(&c), 0.0, "that was a fight");
        for _ in 0..5 {
            c.battle_told(&d, &foes, Ended::Won { hull: 0.95 });
        }
        assert_eq!(points(&c), 2.0, "no more than `most`");
        c.battle_told(&d, &["somebody".to_string()], Ended::Badly);
        assert_eq!(points(&c), 2.0, "not their battle");
        c.battle_told(&d, &foes, Ended::Badly);
        assert_eq!(points(&c), 0.5);
        // Two months later (the months themselves add two).
        c.battle_told(&d, &foes, Ended::Reckoned { odds: 0.9 });
        assert_eq!(points(&c), 1.5);
        c.hours = MONTH * 2.0;
        assert_eq!(points(&c), 0.5 + 2.0);
        c.hours = 0.0;
        c.battle_told(&d, &foes, Ended::Reckoned { odds: 0.5 });
        assert_eq!(points(&c), 1.5, "a near thing");
    }

    #[test]
    fn only_the_easy_wins_are_saved_and_only_when_there_are_any() {
        let (d, mut c) = campaign();
        let text = write(&c, &d, "x", &[]);
        assert!(!text.contains("easy_wins"));
        assert_eq!(read(&text, &d, &[]).unwrap().rating(&d, "enemy"), c.rating(&d, "enemy"));
        c.hours = 100.0;
        c.battle_told(&d, &["enemy".to_string()], Ended::Won { hull: 1.0 });
        let back = read(&write(&c, &d, "x", &[]), &d, &[]).unwrap();
        assert_eq!(back.story.runs, c.story.runs);
    }

    #[test]
    fn a_loadout_and_its_class_say_the_same() {
        let rules = crate::sim::test_support::rules();
        let class = rules.ship(rules.ship_id("fighter").unwrap());
        let own = Loadout::of(&rules, class);
        assert_eq!(&own.on(&rules, class), class);
        let more = Loadout { shields: Some(999.0), ..Default::default() }.on(&rules, class);
        assert_eq!((more.shields, &more.beams), (999.0, &class.beams), "what is not fitted is the class's");
        let shot = Loadout { bare: vec!["shield".into(), "beam".into()], ..Default::default() }.on(&rules, class);
        assert_eq!((shot.shields, shot.beams.len()), (0.0, 0));
    }

    #[test]
    fn how_a_battle_ended() {
        let ok = |h: f32| Some(h);
        assert_eq!(ended("win", &[ok(1.0), ok(0.5)]), Some(Ended::Won { hull: 0.75 }));
        assert_eq!(ended("win", &[ok(1.0), None]), Some(Ended::Badly));
        assert_eq!(ended("lose", &[ok(1.0)]), Some(Ended::Badly));
        assert_eq!((ended("draw", &[ok(1.0)]), ended("retreat", &[ok(0.4)]), ended("win", &[])), (None, None, None));
    }
}
