//! # The month the reports are about (R-UI-035)
//!
//! `period(prev)` and `period(next)` walk through the campaign's months; past the running
//! month lies "to date", every month together, where the reports start. The choice is one
//! small value with its arithmetic here, tested without a window.

use crate::campaign::Campaign;
use crate::content::strategy::StrategyDef;

/// How far back from "to date" the reports look: 0 to date, 1 the running month, 2 the
/// month before it ...
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Period(usize);

impl Period {
    /// One month earlier (`by` < 0) or later, held between the first of `closed` + 1
    /// months and "to date".
    pub(super) fn step(self, by: i32, closed: usize) -> Period {
        let back = if by < 0 { self.0 + 1 } else { self.0.saturating_sub(1) };
        Period(back.min(closed + 1))
    }

    /// The month chosen, an index into the campaign's `history` (`closed`: the running
    /// month); `None`: to date.
    pub(super) fn month(self, closed: usize) -> Option<usize> {
        self.0.checked_sub(1).map(|back| closed.saturating_sub(back))
    }
}

/// How many of `months` values a graph `window` wide is given so that `chosen` shows: all
/// of them (it ends at the newest), or fewer when that would leave the chosen one out.
pub(super) fn window_end(months: usize, window: usize, chosen: Option<usize>) -> usize {
    match chosen {
        Some(m) if m + window < months => m + window,
        _ => months,
    }
}

/// Whether something that happened at `hour` belongs to `month` (`None`: to any). What is
/// written at the very end of a month, as its report is, belongs to that month.
pub(super) fn within(c: &Campaign, def: &StrategyDef, hour: f64, month: Option<usize>) -> bool {
    month.is_none_or(|m| c.month_index(def, (hour - 0.001).max(0.0)) == m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods_run_from_the_first_month_to_date() {
        // Two months closed, the third running.
        let mut p = Period::default();
        assert_eq!(p.month(2), None, "to date");
        let mut seen = Vec::new();
        for _ in 0..5 {
            p = p.step(-1, 2);
            seen.push(p.month(2));
        }
        assert_eq!(seen, [Some(2), Some(1), Some(0), Some(0), Some(0)], "it stops at the first");
        assert_eq!(p.step(1, 2).month(2), Some(1), "and turns back at once");
        assert_eq!(Period::default().step(1, 2), Period::default());
    }

    #[test]
    fn the_graph_shows_the_chosen_month() {
        assert_eq!(window_end(30, 22, None), 30);
        assert_eq!(window_end(30, 22, Some(8)), 30, "the oldest already in view");
        assert_eq!(window_end(30, 22, Some(3)), 25, "3 is the first of 22");
        assert_eq!(window_end(5, 22, Some(0)), 5);
    }

    #[test]
    fn events_fall_in_their_month() {
        let mut def = crate::content::strategy::tests::build(crate::content::strategy::tests::SAMPLE).0.unwrap();
        let c = Campaign::new(&def, 0, 1);
        let mut within = |calendar, hour, month| {
            def.clock.calendar_months = calendar;
            super::within(&c, &def, hour, month)
        };
        assert!(within(false, 0.0, Some(0)) && within(false, 720.0, Some(0)), "the month's report is its own");
        assert!(within(false, 721.0, Some(1)) && !within(false, 721.0, Some(0)) && within(false, 5000.0, None));
        // By the calendar the sample's first month has a 31st day.
        assert!(within(true, 744.0, Some(0)) && within(true, 745.0, Some(1)));
    }
}
