//! # The account of a battle: what was destroyed, lost and brought home, and its rating
//!
//! The battle hands the campaign a list of short reports (`destroyed(scout)`,
//! `lost(freighter)`, `score(convoy_defended)` …). [`tally`] counts them against the lines of
//! `debrief:` ([`DebriefDef`]); the sum of their points is what the battle adds to the
//! campaign's score, so the table on the debriefing screen and the score always agree.
//! [`Roll`] notes the pilots before a battle and tells afterwards what became of them.

use super::{Campaign, PilotState};
use crate::content::strategy::debrief::{DebriefDef, Rating};
use crate::content::strategy::StrategyDef;

/// One line of the account.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    pub name: String,
    /// Index into the definition's groups.
    pub group: usize,
    pub count: u32,
    /// Their points together.
    pub points: f32,
}

/// A battle's account.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tally {
    pub lines: Vec<Line>,
    pub score: f32,
    pub won: bool,
    /// The grade's word; `None` when the campaign does not rate battles.
    pub rating: Option<String>,
}

/// `station_defended` → `Station defended`, for an outcome without a line of its own.
fn spoken(key: &str) -> String {
    let words = key.replace('_', " ");
    let mut letters = words.chars();
    letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// Counts a battle: its `actions` as reported, and the items (indices into `def.items`)
/// `recovered` in it.
pub fn tally(def: &StrategyDef, won: bool, actions: &[String], recovered: &[usize]) -> Tally {
    let d = &def.debrief;
    let count = |on: &str| actions.iter().filter(|a| a.trim() == on).count() as u32;
    let scored = |on: &str| on.strip_prefix("score(").and_then(|r| r.strip_suffix(')')).map(|k| def.score(k.trim()));
    // How many of each row, for the rating too.
    let counts: Vec<u32> = d.rows.iter().map(|r| r.on.iter().map(|on| count(on)).sum()).collect();
    let mut lines = Vec::new();
    for (row, &n) in d.rows.iter().zip(&counts).filter(|(_, n)| **n > 0) {
        let each = row.points.or_else(|| row.on.iter().find_map(|on| scored(on))).unwrap_or(0.0);
        lines.push(Line { name: row.name.clone(), group: row.group, count: n, points: each * n as f32 });
    }
    // Outcomes nobody gave a line still count, under their own key's words.
    let mut seen: Vec<&str> = Vec::new();
    for a in actions.iter().map(|a| a.trim()) {
        let Some(points) = scored(a).filter(|_| !seen.contains(&a)) else { continue };
        if d.rows.iter().any(|r| r.on.iter().any(|on| on == a)) {
            continue;
        }
        seen.push(a);
        let n = count(a);
        let name = spoken(a.trim_start_matches("score(").trim_end_matches(')').trim());
        lines.push(Line { name, group: d.outcomes, count: n, points: points * n as f32 });
    }
    // The goods, those with points of their own first, in the pack's order.
    let rank = |i: usize| d.items.iter().position(|(id, _)| *id == def.items[i].id).unwrap_or(usize::MAX);
    let mut goods: Vec<usize> = recovered.iter().copied().filter(|&i| i < def.items.len()).collect();
    goods.sort_by_key(|&i| (rank(i), i));
    // (`chunk_by` cuts the sorted list into runs of the same item.)
    for run in goods.chunk_by(|a, b| a == b) {
        let each = d.items.get(rank(run[0])).map_or(d.item_points, |(_, p)| *p);
        lines.push(Line {
            name: def.items[run[0]].name.clone(),
            group: d.item_group,
            count: run.len() as u32,
            points: each * run.len() as f32,
        });
    }
    // Under their headings (a stable sort: the order within a group stays).
    lines.sort_by_key(|l| l.group);
    let score = lines.iter().map(|l| l.points).sum();
    let rating = d.rating.as_ref().and_then(|r| rate(r, d, &counts, won, score));
    Tally { lines, score, won, rating }
}

/// The grade's word: the changes added up, then the first grade whose bound they pass.
fn rate(r: &Rating, d: &DebriefDef, counts: &[u32], won: bool, score: f32) -> Option<String> {
    let mut sum = r.result[usize::from(!won)] + r.score[usize::from(score <= 0.0)];
    for c in &r.counts {
        let n: u32 = d.rows.iter().zip(counts).filter(|(row, _)| c.of.contains(&row.id)).map(|(_, n)| *n).sum();
        sum += c.steps.iter().rev().find(|s| n as f32 >= s[0]).map_or(0.0, |s| s[1]);
    }
    r.grades.iter().find(|(above, _)| sum > *above).map(|(_, name)| name.clone())
}

/// The pilots as they were before a battle: name, rank, and whether they were wounded.
pub struct Roll(Vec<(String, usize, bool)>);

/// `text` with its `%s`s replaced in turn.
fn say(text: &str, words: &[&str]) -> String {
    words.iter().fold(text.to_string(), |t, w| t.replacen("%s", w, 1))
}

impl Roll {
    /// Notes everyone who is alive.
    pub fn call(c: &Campaign, def: &StrategyDef) -> Roll {
        let alive = c.pilots.iter().filter(|p| p.state != PilotState::Dead);
        Roll(
            alive
                .map(|p| (p.name.clone(), Campaign::rank(def, p), matches!(p.state, PilotState::Injured(_))))
                .collect(),
        )
    }

    /// What has become of them: promotions, then wounds, then deaths.
    pub fn changes(&self, c: &Campaign, def: &StrategyDef) -> Vec<String> {
        let d = &def.debrief;
        let mut out = [Vec::new(), Vec::new(), Vec::new()];
        for (name, rank, hurt) in &self.0 {
            let now = c.pilots.iter().find(|p| &p.name == name).filter(|p| p.state != PilotState::Dead);
            let Some(p) = now else {
                out[2].push(say(&d.killed, &[name]));
                continue;
            };
            let new = Campaign::rank(def, p);
            if new > *rank {
                let title = def.pilots.as_ref().and_then(|r| r.ranks.get(new)).map_or("", |(t, _)| t.as_str());
                out[0].push(say(&d.promoted, &[name, title]));
            }
            if !hurt && matches!(p.state, PilotState::Injured(_)) {
                out[1].push(say(&d.injured, &[name]));
            }
        }
        out.concat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::Pilot;
    use crate::content::strategy::debrief::{Counted, RatingCount};

    fn row(id: &str, group: usize, points: Option<f32>, on: &[&str]) -> Counted {
        let on = on.iter().map(|s| s.to_string()).collect();
        Counted { id: id.into(), name: id.to_uppercase(), group, points, on }
    }

    /// The test campaign's rules with an account of its own.
    fn rules() -> StrategyDef {
        let (mut def, _) = crate::campaign::tests::sample();
        def.scores = vec![("held".into(), 60.0), ("left".into(), -20.0)];
        let grades = [(1.0, "fine"), (-1.0, "fair"), (f32::NEG_INFINITY, "bad")].map(|(a, n)| (a, n.to_string()));
        def.debrief = DebriefDef {
            groups: vec![("craft".into(), "Craft".into()), ("goods".into(), "Goods".into())],
            rows: vec![
                row("orbs", 0, Some(75.0), &["destroyed(orb)", "destroyed(big_orb)"]),
                row("tugs", 0, Some(-100.0), &["lost(tug)"]),
                row("held", 0, None, &["score(held)"]),
            ],
            item_group: 1,
            item_points: 2.0,
            items: vec![(def.items[1].id.clone(), 40.0)],
            rating: Some(Rating {
                result: [1.0, -1.0],
                score: [1.0, -1.0],
                counts: vec![RatingCount { of: vec!["orbs".into()], steps: vec![[0.0, -0.5], [1.0, 0.0], [3.0, 0.5]] }],
                grades: grades.into(),
            }),
            ..DebriefDef::default()
        };
        def
    }

    fn acts(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_battle_is_counted_line_by_line_and_the_sum_is_its_score() {
        let def = rules();
        let told =
            acts(&["score(held)", "destroyed(orb)", "destroyed(orb)", "destroyed(big_orb)", "lost(tug)", "salvage"]);
        let t = tally(&def, true, &told, &[0, 1, 0]);
        let got: Vec<(&str, u32, f32)> = t.lines.iter().map(|l| (l.name.as_str(), l.count, l.points)).collect();
        let (a, b) = (def.items[1].name.as_str(), def.items[0].name.as_str());
        assert_eq!(got, [("ORBS", 3, 225.0), ("TUGS", 1, -100.0), ("HELD", 1, 60.0), (a, 1, 40.0), (b, 2, 4.0)]);
        assert_eq!((t.score, t.rating.as_deref()), (229.0, Some("fine")));
    }

    #[test]
    fn an_outcome_without_a_line_is_listed_by_its_key() {
        let t = tally(&rules(), false, &acts(&["score(left)"]), &[]);
        assert_eq!((t.lines[0].name.as_str(), t.score, t.rating.as_deref()), ("Left", -20.0, Some("bad")));
    }

    #[test]
    fn the_roll_tells_who_died_was_hurt_or_rose() {
        let def = rules();
        let mut c = Campaign::new(&def, 1, 5);
        c.pilots = ["Ann", "Bo", "Cy"].map(|name| Pilot { name: name.into(), ..c.make_pilot(&def) }).into();
        let roll = Roll::call(&c, &def);
        c.pilots[0].state = PilotState::Injured(9.0);
        c.pilots.remove(1);
        c.pilots[1].state = PilotState::Dead;
        let mut def = def;
        (def.debrief.killed, def.debrief.injured) = ("%s fell".into(), "%s hurt".into());
        assert_eq!(roll.changes(&c, &def), ["Ann hurt", "Bo fell", "Cy fell"]);
        assert_eq!(say("%s is %s", &["Ann", "captain"]), "Ann is captain");
    }
}
