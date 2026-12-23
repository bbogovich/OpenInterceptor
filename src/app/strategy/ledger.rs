//! # The debriefing's table: what counted, for how much, and the rating
//!
//! Draws a list with `source: debriefing`: the battle's account
//! ([`crate::campaign::debrief::Tally`]) under its headings with counts and points in columns,
//! then the pilots' fates, the result with the score, the time with the rating, and what else
//! the campaign noted. Its columns and words are the pack's `ledger:`
//! ([`crate::content::screens::battle::Ledger`]).

use super::battle::Debriefing;
use super::muster::numbers_in;
use super::*;
use crate::content::screens::battle::Ledger;
use crate::content::screens::WidgetDef;
use crate::hud::Layout;

/// One line of the table.
#[derive(Debug, Clone, PartialEq, Default)]
struct Row {
    /// Texts with where they start.
    cells: Vec<(f32, String)>,
    /// Extra space before it.
    gap: f32,
}

/// The table's lines. `wrap` breaks a long note into lines of the table's width.
fn rows(l: &Ledger, groups: &[(String, String)], d: &Debriefing, wrap: &dyn Fn(&str) -> Vec<String>) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    // Space before a line that begins a new part, but not over the first line of all.
    let gap = |out: &Vec<Row>| if out.is_empty() { 0.0 } else { l.gap };
    for (k, (_, title)) in groups.iter().enumerate() {
        let mut lines = d.tally.lines.iter().filter(|x| x.group == k).peekable();
        if lines.peek().is_none() {
            continue;
        }
        let mut space = gap(&out);
        if !title.is_empty() {
            out.push(Row { cells: vec![(l.left, title.clone())], gap: std::mem::take(&mut space) });
        }
        for x in lines {
            let cells = vec![
                (l.rows, x.name.clone()),
                (l.count, x.count.to_string()),
                (l.points, format!("{:.0}", x.points + 0.0)),
            ];
            out.push(Row { cells, gap: std::mem::take(&mut space) });
        }
    }
    let mut space = gap(&out);
    for line in d.people.iter().flat_map(|p| wrap(p)) {
        out.push(Row { cells: vec![(l.rows, line)], gap: std::mem::take(&mut space) });
    }
    let result = if d.tally.won { &l.won } else { &l.lost };
    let cells =
        vec![(l.rows, result.clone()), (l.count, l.score.clone()), (l.points, format!("{:.0}", d.tally.score + 0.0))];
    out.push(Row { cells, gap: gap(&out) });
    let s = d.seconds.max(0.0) as u32;
    let time = numbers_in(if s % 60 < 10 { &l.time_short } else { &l.time }, &[s / 60, s % 60]);
    let mut cells = vec![(l.rows, time)];
    if let Some(r) = &d.tally.rating {
        cells.extend([(l.count, l.rating.clone()), (l.points, r.clone())]);
    }
    // (A little farther from the line before, as the original has it.)
    out.push(Row { cells, gap: 2.0 });
    space = l.gap;
    for line in d.notes.iter().flat_map(|n| wrap(n)) {
        out.push(Row { cells: vec![(l.rows, line)], gap: std::mem::take(&mut space) });
    }
    out
}

/// How many rows from number `first` on fit into the height `room`.
fn fit(rows: &[Row], first: usize, step: f32, room: f32) -> usize {
    let mut y = 0.0;
    rows[first.min(rows.len())..]
        .iter()
        .enumerate()
        .take_while(|(k, r)| {
            y += if *k == 0 { 0.0 } else { step + r.gap };
            y + step * 0.5 <= room
        })
        .count()
}

/// The last row the table may begin with: the end is then in sight.
fn last_first(rows: &[Row], step: f32, room: f32) -> usize {
    (0..rows.len()).find(|&k| k + fit(rows, k, step, room) >= rows.len()).unwrap_or(0)
}

impl StrategyScreen {
    /// The table (`kind: list, source: debriefing`), scrolled a row at a time by its arrows and
    /// the wheel.
    pub(super) fn draw_ledger(
        &mut self,
        ctx: &AppContext,
        def: &StrategyDef,
        wd: &WidgetDef,
        layout: &Layout,
        pack: usize,
        input: &Input,
    ) {
        let Some(l) = &wd.ledger else { return };
        // Its words with their `@key`s replaced.
        let say = |t: &str| ctx.content.text.resolve(t).unwrap_or_else(|k| k);
        let [won, lost, time, time_short, score, rating] =
            [&l.won, &l.lost, &l.time, &l.time_short, &l.score, &l.rating].map(|t| say(t));
        let l = &Ledger { won, lost, time, time_short, score, rating, ..l.clone() };
        let ui = &ctx.ui;
        let widest = wd.rect[0] + wd.rect[2] - l.rows;
        let wrap = |s: &str| -> Vec<String> {
            match wd.font.as_deref().and_then(|f| ui.sheet(f)) {
                Some(sheet) => text::wrap(&sheet.face(), s, widest as i32, false),
                None => {
                    let size = wd.size * layout.scale;
                    widgets::wrap(s, widest * layout.scale, &|t| ui.measure(t, size))
                }
            }
        };
        let rows = rows(l, &def.debrief.groups, &self.debriefing, &wrap);
        let room = wd.rect[1] + wd.rect[3] - l.top;
        if input.wheel != 0.0 && widgets::contains(layout.rect(wd.rect), input.mouse) {
            let first = self.debriefing.first;
            self.debriefing.first = if input.wheel > 0.0 { first.saturating_sub(1) } else { first + 1 };
        }
        let last = last_first(&rows, l.step, room);
        let first = self.debriefing.first.min(last);
        self.debriefing.first = first;
        let colour = wd.colour.map_or(ui.colour("text"), |c| Color::new(c[0], c[1], c[2], c[3]));
        let colour = if wd.font.is_some() && wd.colour.is_none() { WHITE } else { colour };
        if let Some((title, at)) = &l.title {
            let title = say(title);
            self.caption(ui, wd, &title, *at, layout);
        }
        let mut y = l.top;
        for (k, row) in rows.iter().skip(first).take(fit(&rows, first, l.step, room)).enumerate() {
            y += if k == 0 { 0.0 } else { l.step + row.gap };
            for (x, s) in &row.cells {
                self.line_at(ui, wd, s, [*x, y], colour, layout);
            }
        }
        for (k, arrow) in [&wd.list.up, &wd.list.down].into_iter().enumerate() {
            let Some(arrow) = arrow else { continue };
            let enabled = if k == 0 { first > 0 } else { first < last };
            if self.scroll_arrow(ctx, arrow, k, enabled, pack, layout, input) {
                self.debriefing.first = if k == 0 { first - 1 } else { first + 1 };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::debrief::{Line, Tally};
    use crate::content::schema::Get;

    fn ledger() -> Ledger {
        let doc = crate::formats::yaml::parse(
            "{top: 40, step: 12, gap: 10, left: 76, rows: 84, count: 380, points: 460, time: \"Time: %d:%d\", time_short: \"Time: %d:0%d\"}",
        )
        .unwrap();
        Ledger::parse(Get(&doc), [70.0, 22.0, 500.0, 246.0]).unwrap()
    }

    fn told() -> Debriefing {
        let line = |name: &str, group, count, points| Line { name: name.into(), group, count, points };
        let lines = vec![line("Orbs destroyed", 0, 4, 300.0), line("Tug lost", 0, 1, -50.0), line("Gem", 1, 1, 2.0)];
        Debriefing {
            tally: Tally { lines, score: 252.0, won: true, rating: Some("Good".into()) },
            seconds: 125.0,
            people: vec!["Ann was wounded".into()],
            notes: vec!["one two".into()],
            ..Default::default()
        }
    }

    fn groups() -> Vec<(String, String)> {
        [("a", "Craft:"), ("b", "Items:"), ("c", "Nothing:")].map(|(a, b)| (a.into(), b.into())).into()
    }

    #[test]
    fn the_table_has_its_groups_then_the_result_with_score_time_and_rating() {
        let by_word = |s: &str| s.split(' ').map(str::to_string).collect();
        let r = rows(&ledger(), &groups(), &told(), &by_word);
        let text: Vec<String> =
            r.iter().map(|r| r.cells.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("|")).collect();
        let (rest, table) = (&text[6..], &text[..6]);
        assert_eq!(table, ["Craft:", "Orbs destroyed|4|300", "Tug lost|1|-50", "Items:", "Gem|1|2", "Ann"]);
        assert_eq!(
            rest,
            ["was", "wounded", "Mission accomplished|Score:|252", "Time: 2:05|Rating:|Good", "one", "two"]
        );
        let gaps: Vec<f32> = r.iter().map(|r| r.gap).collect();
        assert_eq!(gaps, [0.0, 0.0, 0.0, 10.0, 0.0, 10.0, 0.0, 0.0, 10.0, 2.0, 10.0, 0.0]);
        assert_eq!(r[1].cells.iter().map(|c| c.0).collect::<Vec<_>>(), [84.0, 380.0, 460.0]);
    }

    #[test]
    fn a_battle_nothing_counted_in_still_has_its_result() {
        let r = rows(&ledger(), &groups(), &Debriefing::default(), &|s| vec![s.into()]);
        assert_eq!((r.len(), r[0].gap, r[1].cells.len()), (2, 0.0, 1));
        assert_eq!(r[0].cells[0].1, "Mission failed");
    }

    #[test]
    fn the_table_scrolls_until_its_end_is_in_sight() {
        let row = |gap| Row { cells: Vec::new(), gap };
        let r = vec![row(0.0), row(0.0), row(10.0), row(0.0), row(0.0)];
        // Lines at 0, 12, 34, 46, 58, each needing 6 below its middle.
        assert_eq!((fit(&r, 0, 12.0, 64.0), fit(&r, 0, 12.0, 45.0), fit(&r, 1, 12.0, 45.0)), (5, 3, 3));
        assert_eq!((last_first(&r, 12.0, 64.0), last_first(&r, 12.0, 45.0), last_first(&[], 12.0, 45.0)), (0, 2, 0));
        assert_eq!(fit(&r, 9, 12.0, 64.0), 0);
    }
}
