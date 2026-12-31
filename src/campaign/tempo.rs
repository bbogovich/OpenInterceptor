//! # Tempo: how the enemy's operations are spread over the months (`tempo:`)
//!
//! Without it every raid has dice of its own (`raids.<id>.every`, `chance`), and with many
//! kinds of raid there is no quiet week. With it the enemy *plans*: at the start of each month
//! it decides how many operations to fly (`months:`), spreads them over the days and picks what
//! each one is only when its hour comes. A month may end with a great attack (`climax:`).
//!
//! Between two alarms the player gets `gap:` hours of peace. An alarm is anything that asks for
//! fighters, so the other sources of trouble (ambushes, strikes on facilities, hired pirates,
//! side missions) ask [`Campaign::calm`] first and report with [`Campaign::alarmed`].

use super::{Campaign, MONTH};
use crate::content::strategy::StrategyDef;

/// What the enemy has planned.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    /// The month the plan is for (`None`: nothing planned yet).
    pub month: Option<u32>,
    /// The hours of its operations, the next one first.
    pub due: Vec<f64>,
    /// The hour of the great attack.
    pub climax: Option<f64>,
    /// The raid flown last, so that the next is something else.
    pub last: Option<usize>,
    /// The hour of the last alarm.
    pub alarm: Option<f64>,
}

impl Campaign {
    /// Whether the player is to be left alone just now.
    pub(super) fn calm(&self, def: &StrategyDef) -> bool {
        let Some(t) = &def.tempo else { return false };
        self.hours < t.first as f64 || self.tempo.alarm.is_some_and(|h| self.hours < h + t.gap as f64)
    }

    /// Something has happened that asks for fighters: peace for a while after it.
    pub(super) fn alarmed(&mut self) {
        self.tempo.alarm = Some(self.hours);
    }

    /// Plans the month and launches what is due.
    pub(super) fn follow_tempo(&mut self, def: &StrategyDef) {
        let Some(t) = &def.tempo else { return };
        let month = (self.hours / MONTH) as u32;
        if self.tempo.month != Some(month) {
            self.plan_month(def, month);
        }
        if self.bases.is_empty() || self.calm(def) {
            return;
        }
        // The great attack goes before whatever else is due.
        let great = self.tempo.climax.is_some_and(|h| h <= self.hours);
        if great {
            self.tempo.climax = None;
        } else if self.tempo.due.first().is_some_and(|h| *h <= self.hours) {
            self.tempo.due.remove(0);
        } else {
            return;
        }
        let list = t.climax.as_ref().filter(|_| great).map(|c| c.raids.as_slice());
        // (Without anything great to fly yet, it is an ordinary one.)
        if let Some(r) = self.pick_raid(def, list).or_else(|| self.pick_raid(def, None)) {
            self.tempo.last = Some(r);
            // Raiders who like the player leave some of theirs out: nobody else takes the place
            // of these, or a friend among the pirates would mean more attacks by the others.
            if self.called_off(def, &def.raids[r].faction, false) {
                return;
            }
            self.alarmed();
            self.launch(def, r);
        }
    }

    /// The hours of a month's operations: one in each of as many equal parts of the month.
    fn plan_month(&mut self, def: &StrategyDef, month: u32) {
        let Some(t) = &def.tempo else { return };
        let begin = month as f64 * MONTH;
        let from = self.hours.max(begin).max(t.first as f64);
        let mut until = begin + MONTH;
        self.tempo.climax = None;
        if let Some(c) = t.climax.as_ref().filter(|c| self.roll() < c.chance) {
            let day = c.days[0] + (c.days[1] - c.days[0]) * self.roll();
            let at = begin + day as f64 * 24.0;
            if at > from {
                self.tempo.climax = Some(at);
                until = at;
            }
        }
        // An angrier enemy flies more. What is left of a month already begun gets its share.
        let wanted = t.months.get(month as usize).or(t.months.last()).copied().unwrap_or(0.0) * self.story.aggression;
        let share = ((until - from) / MONTH).clamp(0.0, 1.0) as f32;
        let wanted = if from > begin + t.first as f64 + 24.0 { wanted * share } else { wanted };
        // (A part of an operation is the chance of one.)
        let n = wanted.floor() as usize + usize::from(self.roll() < wanted.fract());
        let part = (until - from) / n.max(1) as f64;
        self.tempo.due = (0..n).map(|k| from + (k as f64 + 0.15 + 0.7 * self.roll() as f64) * part).collect();
        self.tempo.month = Some(month);
    }

    /// Draws a raid that may be flown now, by the weight its `chance` gives it.
    fn pick_raid(&mut self, def: &StrategyDef, among: Option<&[String]>) -> Option<usize> {
        let mut open: Vec<usize> = (0..def.raids.len())
            .filter(|&r| {
                let x = &def.raids[r];
                x.chance > 0.0
                    && among.is_none_or(|a| a.contains(&x.id))
                    && self.raids_allowed(def, &x.faction)
                    && self.holds(def, x.requires.as_ref())
                    && self.may_come(&x.id, x.after.as_ref())
                    && self.has_a_target(def, x)
            })
            .collect();
        // Not the same thing twice running, if there is anything else.
        if open.len() > 1 {
            open.retain(|r| Some(*r) != self.tempo.last);
        }
        let all: f32 = open.iter().map(|&r| def.raids[r].chance).sum();
        let mut at = self.roll() * all;
        for &r in &open {
            at -= def.raids[r].chance;
            if at < 0.0 {
                return Some(r);
            }
        }
        open.last().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    fn planned(extra: &str) -> StrategyDef {
        let (d, errors) = build(&format!(
            "{}\ntempo: {{months: [3, 5], gap: 3d, first: 4d{extra}}}\n",
            SAMPLE.replace(", requires: flag(raids)", "")
        ));
        assert!(errors.is_empty(), "{errors:?}");
        d.unwrap()
    }

    #[test]
    fn a_month_has_its_number_of_operations_with_peace_between_them() {
        let d = planned("");
        for seed in 1..20 {
            let mut c = Campaign::new(&d, 0, seed);
            let (mut months, mut last) = ([0; 2], f64::NEG_INFINITY);
            while c.hours < 2.0 * MONTH {
                c.hours += 1.0;
                let before = c.next_contact;
                c.follow_tempo(&d);
                if c.next_contact > before {
                    assert_eq!(c.next_contact, before + 1, "one at a time");
                    assert!(c.hours >= 96.0 && c.hours - last >= 72.0, "{} after {last}", c.hours);
                    months[((c.hours - 0.5) / MONTH) as usize] += 1;
                    last = c.hours;
                }
            }
            assert_eq!(months, [3, 5], "seed {seed}");
        }
    }

    #[test]
    fn a_great_attack_ends_the_month_and_any_alarm_puts_the_rest_off() {
        let base = planned("");
        let id = base.raids[0].id.clone();
        let d = planned(&format!(", climax: {{chance: 100%, days: [22, 26], raids: [{id}]}}"));
        let mut c = Campaign::new(&d, 0, 5);
        c.hours = 1.0;
        c.follow_tempo(&d);
        let at = c.tempo.climax.expect("it is certain");
        assert!((22.0 * 24.0..=26.0 * 24.0).contains(&at));
        assert!(c.tempo.due.iter().all(|h| *h < at) && c.tempo.due.len() == 3);
        c.hours = c.tempo.due[0];
        c.alarmed();
        let before = c.next_contact;
        c.follow_tempo(&d);
        assert!(c.calm(&d) && c.next_contact == before, "put off");
        c.hours += 72.0;
        c.follow_tempo(&d);
        assert_eq!(c.next_contact, before + 1, "not called off");
        let text = crate::campaign::save::write(&c, &d, "test", &[]);
        assert_eq!(crate::campaign::save::read(&text, &d, &[]).unwrap().tempo, c.tempo);
    }
}
