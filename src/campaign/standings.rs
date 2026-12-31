//! # The record of relations over time
//!
//! The reports' RELATIONS screen draws how every faction and corporation has felt about the
//! player, so the campaign keeps a diary of the **standings** (-100 … 100, the figures of
//! [`super::story::StoryState`]): one sample when the campaign begins, one at every change of
//! month and one a week after the last. Only campaigns with `relations: {dynamic: true}` keep
//! it; elsewhere nothing can change and nothing is recorded.
//!
//! The diary only *reads* the campaign. In particular it takes none of the campaign's random
//! numbers, so keeping it changes nothing else that happens.
//!
//! It is bounded ([`MAX_SAMPLES`]): in a very long campaign the oldest weekly samples are
//! dropped first, so the month-by-month picture stays complete for decades.

use super::Campaign;
use crate::content::strategy::StrategyDef;

/// The hours between two samples within a month.
pub const WEEK: f64 = 168.0;

/// The most samples kept: about ten years of weekly ones, or more than forty of monthly ones.
pub const MAX_SAMPLES: usize = 600;

/// The standings at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    /// The campaign hour it was taken.
    pub hour: f64,
    /// The month it was taken in (the length of the campaign's `history` then).
    pub month: u32,
    /// Whether it is the first of its month: what the list calls a month's beginning, and
    /// the last to be thinned away.
    pub monthly: bool,
    /// One standing for each of [`Standings::ids`]. An id met later than this sample has
    /// none here (the vector is shorter), which is why it is read with `get`.
    pub values: Vec<f32>,
}

/// The diary. The ids are stored once and the samples hold bare numbers, so that a long
/// campaign's save stays small.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Standings {
    /// Faction and corporation ids, in the order first recorded.
    pub ids: Vec<String>,
    /// Oldest first.
    pub samples: Vec<Sample>,
}

impl Standings {
    /// The standing of `id` in `sample`, if it was recorded then.
    pub fn value(&self, sample: &Sample, id: &str) -> Option<f32> {
        let k = self.ids.iter().position(|x| x == id)?;
        sample.values.get(k).copied()
    }

    /// Whether a sample is due at `hour`, in month `month`: none yet, a new month, or a week
    /// since the last.
    fn due(&self, hour: f64, month: u32) -> bool {
        self.samples.last().is_none_or(|s| month > s.month || hour - s.hour >= WEEK - 1e-6)
    }

    /// Adds the standings `now` (`(id, standing)`) as the newest sample, and keeps within
    /// the bound.
    pub fn push(&mut self, hour: f64, month: u32, now: &[(String, f32)]) {
        for (id, _) in now {
            if !self.ids.contains(id) {
                self.ids.push(id.clone());
            }
        }
        let values = self.ids.iter().map(|id| now.iter().find(|(x, _)| x == id).map_or(0.0, |(_, v)| *v)).collect();
        let monthly = self.samples.last().is_none_or(|s| month > s.month);
        self.samples.push(Sample { hour, month, monthly, values });
        self.thin();
    }

    /// Drops the oldest weekly sample (or, with only monthly ones left, the oldest) until the
    /// diary fits.
    fn thin(&mut self) {
        while self.samples.len() > MAX_SAMPLES {
            let k = self.samples.iter().position(|s| !s.monthly).unwrap_or(0);
            self.samples.remove(k);
        }
    }
}

impl Campaign {
    /// Everyone the player has relations with, and each one's standing now: the factions of
    /// `relations.start` (in its order), any met since, then the corporations. Empty where
    /// relations do not change.
    pub fn standings_now(&self, def: &StrategyDef) -> Vec<(String, f32)> {
        let Some(relations) = def.story.relations.as_ref().filter(|r| r.dynamic) else { return Vec::new() };
        let corporations = def.logistics.iter().flat_map(|l| &l.corporations).map(|c| &c.id);
        let mut ids: Vec<&String> = Vec::new();
        for id in relations.start.iter().chain(&self.story.standing).map(|(f, _)| f).chain(corporations) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids.into_iter().map(|id| (id.clone(), self.story.standing(id))).collect()
    }

    /// Writes the diary when a sample is due (see the module's text). Called when a campaign
    /// begins or is loaded, and after every step.
    pub(super) fn record_standings(&mut self, def: &StrategyDef) {
        let month = self.history.len() as u32;
        if !self.standings.due(self.hours, month) {
            return;
        }
        let now = self.standings_now(def);
        if !now.is_empty() {
            self.standings.push(self.hours, month, &now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(v: f32) -> Vec<(String, f32)> {
        vec![("a".to_string(), v)]
    }

    #[test]
    fn samples_are_due_each_week_and_each_month() {
        let mut s = Standings::default();
        assert!(s.due(0.0, 0));
        s.push(0.0, 0, &one(1.0));
        assert!(!s.due(167.0, 0) && s.due(168.0, 0) && s.due(1.0, 1));
        s.push(168.0, 0, &one(2.0));
        s.push(170.0, 1, &one(3.0));
        assert_eq!(s.samples.iter().map(|x| x.monthly).collect::<Vec<_>>(), [true, false, true]);
    }

    #[test]
    fn a_newcomer_has_no_past() {
        let mut s = Standings::default();
        s.push(0.0, 0, &one(1.0));
        s.push(168.0, 0, &[("a".into(), 2.0), ("b".into(), -5.0)]);
        assert_eq!(s.value(&s.samples[0], "b"), None);
        assert_eq!(s.value(&s.samples[1], "b"), Some(-5.0));
        assert_eq!(s.value(&s.samples[1], "nobody"), None);
    }

    #[test]
    fn a_long_diary_loses_its_old_weeks_first() {
        let mut s = Standings::default();
        // Four weekly samples a month, far past the bound.
        for k in 0..MAX_SAMPLES + 100 {
            s.push(k as f64 * WEEK, (k / 4) as u32, &one(k as f32));
        }
        assert_eq!(s.samples.len(), MAX_SAMPLES);
        assert_eq!(s.samples[0].hour, 0.0, "the first month's beginning stays");
        let months: Vec<u32> = s.samples.iter().filter(|x| x.monthly).map(|x| x.month).collect();
        assert_eq!(months.len(), (MAX_SAMPLES + 100) / 4, "every month is still there");
        // With nothing but months, the oldest goes.
        let mut s = Standings::default();
        for k in 0..MAX_SAMPLES + 2 {
            s.push(k as f64 * 720.0, k as u32, &one(0.0));
        }
        assert_eq!((s.samples.len(), s.samples[0].month), (MAX_SAMPLES, 2));
    }

    use crate::campaign::save::{self, PackRef};
    use crate::content::strategy::tests::{build, SAMPLE};

    fn def(dynamic: bool) -> StrategyDef {
        let text = format!(
            "{SAMPLE}\nrelations: {{dynamic: {dynamic}, start: {{senate: 40}}, drift: 0, stances: {{hostile: -40}}}}\n"
        );
        build(&text).0.expect("the sample builds")
    }

    fn packs() -> [PackRef; 1] {
        [PackRef { id: "default".into(), version: "1".into() }]
    }

    #[test]
    fn a_campaign_keeps_its_diary_and_saves_it() {
        let d = def(true);
        let mut c = Campaign::new(&d, 0, 7);
        assert_eq!(c.standings.samples.len(), 1, "one at the start");
        for _ in 0..40 {
            c.advance(&d, 24.0);
        }
        assert!(c.standings.samples.len() >= 6, "weeks and the new month");
        assert!(c.standings.samples.iter().any(|s| s.monthly && s.month == 1));
        let back = save::read(&save::write(&c, &d, "default", &packs()), &d, &packs()).expect("loads");
        assert_eq!(back.standings, c.standings);
    }

    #[test]
    fn an_older_saves_diary_begins_at_load() {
        let d = def(true);
        let mut c = Campaign::new(&d, 0, 7);
        for _ in 0..10 {
            c.advance(&d, 24.0);
        }
        c.standings = Default::default();
        // (A diary with nothing in it reads as one that is not there.)
        let back = save::read(&save::write(&c, &d, "default", &packs()), &d, &packs()).expect("loads");
        assert_eq!(back.standings.samples.len(), 1);
        assert_eq!(back.standings.samples[0].hour, c.hours);
        let text = save::write(&c, &d, "default", &packs());
        let older: String = text.replace("standings:", "standings_of_no_reader:");
        assert_eq!(save::read(&older, &d, &packs()).expect("loads").standings.samples.len(), 1);
    }

    #[test]
    fn it_takes_no_lot_and_fixed_relations_keep_none() {
        let d = def(true);
        let mut c = Campaign::new(&d, 0, 7);
        let rng = c.rng;
        c.hours += WEEK;
        c.record_standings(&d);
        assert_eq!((c.standings.samples.len(), c.rng), (2, rng));
        assert!(Campaign::new(&def(false), 0, 7).standings.samples.is_empty());
    }
}
