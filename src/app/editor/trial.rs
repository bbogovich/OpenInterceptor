//! # Trial runs
//!
//! The computer's pilot flies the mission a number of times ([`crate::soak`]), without
//! pictures, and each run is told in plain words: how it ended and when, what never came and
//! who was left.
//!
//! **A thread of its own.** A run takes seconds, so they are flown beside the page, which
//! stays usable. The thread *owns* everything it needs (the [`ContentConfig`], from which it
//! loads the content for itself, and a few names), so no data is shared with the game and Rust
//! needs no locks for it. It reports each finished run through a *channel* (a queue with a
//! sending and a receiving end), and it is told to stop through an [`AtomicBool`], a flag that
//! two threads may read and write safely.

use crate::content::mission::MissionDef;
use crate::content::{Content, ContentConfig};
use crate::mission::{GroupNow, WaveNow};
use crate::soak::{run_def_watched, SoakPilot};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

/// A run that is not decided by then is stopped, in seconds of the battle.
pub(super) const LIMIT: f32 = 600.0;

/// What one run was like.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Run {
    /// From 1.
    pub number: usize,
    /// The mission's result (`win`, `lose` …); `None`: not decided within [`LIMIT`].
    pub result: Option<String>,
    pub seconds: f32,
    pub groups: Vec<GroupNow>,
    pub waves: Vec<WaveNow>,
}

/// `2:05`.
fn clock(seconds: f32) -> String {
    let s = seconds.round() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// What of a run's groups and waves never came.
fn missing(run: &Run) -> Vec<String> {
    let groups = run.groups.iter().filter(|g| !g.arrived).map(|g| g.name.clone());
    let waves = run.waves.iter().filter(|w| w.come == 0).map(|w| format!("wave {} ({})", w.number, w.group));
    groups.chain(waves).collect()
}

/// The word for a result.
fn ending(result: &str) -> &str {
    match result {
        "win" => "won",
        "lose" => "lost",
        "draw" => "a draw",
        "retreat" => "left the battle",
        "killed" => "shot down",
        other => other,
    }
}

impl Run {
    /// The run in words.
    pub(super) fn words(&self) -> String {
        let how = match &self.result {
            Some(r) => format!("{} after {}", ending(r), clock(self.seconds)),
            None => format!("not decided after {}, stopped", clock(self.seconds)),
        };
        let mut out = format!("Run {}: {how}.", self.number);
        let left: Vec<String> = self
            .groups
            .iter()
            .filter(|g| g.arrived)
            .map(|g| format!("{} {} of {}", g.name, g.left, g.entered))
            .collect();
        if !left.is_empty() {
            out += &format!(" Left: {}.", left.join(", "));
        }
        let never = missing(self);
        if !never.is_empty() {
            out += &format!(" Never came: {}.", never.join(", "));
        }
        out
    }
}

/// All the runs in a few words.
pub(super) fn summary(runs: &[Run]) -> String {
    let Some(first) = runs.first() else { return String::new() };
    let mut tally: Vec<(&str, usize)> = Vec::new();
    for r in runs {
        let word = r.result.as_deref().map_or("not decided", ending);
        match tally.iter_mut().find(|(w, _)| *w == word) {
            Some((_, n)) => *n += 1,
            None => tally.push((word, 1)),
        }
    }
    let tally: Vec<String> = tally.iter().map(|(w, n)| format!("{n} {w}")).collect();
    let mean = runs.iter().map(|r| r.seconds).sum::<f32>() / runs.len() as f32;
    let s = if runs.len() == 1 { "" } else { "s" };
    let mut out = format!("{} run{s}: {}. About {} each.", runs.len(), tally.join(", "), clock(mean));
    let mut never = missing(first);
    never.retain(|m| runs.iter().all(|r| missing(r).contains(m)));
    if !never.is_empty() {
        out += &format!(" Came in no run: {}.", never.join(", "));
    }
    out
}

/// What to fly.
#[derive(Debug, Clone)]
pub(super) struct Order {
    /// With the unsaved mission in its `overlay`.
    pub config: ContentConfig,
    pub id: String,
    /// The player's craft, where the mission lets one choose.
    pub ship: Option<String>,
    pub wingmen: usize,
    pub runs: usize,
}

/// The ship class the player flies in `def`: the mission's own, else the one chosen.
pub(super) fn craft<'a>(def: &'a MissionDef, chosen: Option<&'a str>) -> Option<&'a str> {
    match def.player_class {
        Some(_) => None,
        None => chosen,
    }
}

/// One run.
fn fly(content: &Content, order: &Order, number: usize, stop: &AtomicBool) -> Result<Run, String> {
    let def = content.rules.missions.iter().find(|m| m.id == order.id);
    let def = def.ok_or("the game leaves this mission out: see What does not fit")?;
    // (The number is the seed: the same trial gives the same runs.)
    let def = &def.pick(number as u64);
    let mut groups = Vec::new();
    let mut waves = Vec::new();
    let mut tick = 0u32;
    let (report, result) = run_def_watched(
        content,
        def,
        craft(def, order.ship.as_deref()),
        LIMIT,
        SoakPilot::Lead,
        Some(number as u64),
        None,
        order.wingmen,
        &|_, _| {},
        &[],
        &mut |world, run| {
            tick += 1;
            // Once a second is often enough; the last look is the one that is told.
            if tick % 60 == 1 || run.debrief.is_some() || tick as f32 * crate::sim::TICK >= LIMIT - 1.0 {
                (groups, waves) = (run.groups_now(world), run.waves_now());
            }
            !stop.load(Ordering::Relaxed)
        },
    )?;
    // The squadron's craft are groups of their own to the battle, not to the reader.
    groups.retain(|g| !g.name.starts_with("squadron"));
    Ok(Run { number, result, seconds: report.seconds, groups, waves })
}

/// Trial runs going on, or done.
pub(super) struct Trial {
    from: Receiver<Result<Run, String>>,
    stop: Arc<AtomicBool>,
    pub runs: Vec<Run>,
    /// How many were asked for.
    pub wanted: usize,
    /// The thread has ended.
    pub over: bool,
    pub stopped: bool,
    pub error: Option<String>,
}

impl Trial {
    /// Starts flying.
    pub(super) fn start(order: Order) -> Trial {
        let (to, from) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let wanted = order.runs;
        std::thread::spawn(move || {
            let content = match Content::load(&order.config) {
                Ok(c) => c,
                Err(e) => return drop(to.send(Err(e))),
            };
            for number in 1..=order.runs {
                let run = fly(&content, &order, number, &flag);
                // A stopped run is not told; a closed channel means the page is gone.
                if flag.load(Ordering::Relaxed) {
                    return;
                }
                let failed = run.is_err();
                if to.send(run).is_err() || failed {
                    return;
                }
            }
        });
        Trial { from, stop, runs: Vec::new(), wanted, over: false, stopped: false, error: None }
    }

    /// Takes in what has arrived; never waits.
    pub(super) fn poll(&mut self) {
        while !self.over {
            match self.from.try_recv() {
                Ok(Ok(run)) => self.runs.push(run),
                Ok(Err(e)) => self.error = Some(e),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.over = true,
            }
        }
    }

    /// Asks the thread to stop; what was flown stays.
    pub(super) fn stop(&mut self) {
        self.poll();
        self.stop.store(true, Ordering::Relaxed);
        (self.over, self.stopped) = (true, true);
    }
}

/// A page that is closed leaves no thread flying.
impl Drop for Trial {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: &str, arrived: bool, left: usize, entered: usize) -> GroupNow {
        GroupNow { name: name.into(), arrived, left, entered, doing: String::new(), nearest: None }
    }

    fn run(number: usize, result: Option<&str>, seconds: f32, boat: bool) -> Run {
        Run {
            number,
            result: result.map(str::to_string),
            seconds,
            groups: vec![group("raiders", true, 0, 3), group("boat", boat, 0, 0)],
            waves: vec![WaveNow { number: 1, group: "raiders".into(), come: 0 }],
        }
    }

    #[test]
    fn a_run_says_how_it_ended_who_was_left_and_what_never_came() {
        assert_eq!(
            run(2, Some("win"), 125.0, false).words(),
            "Run 2: won after 2:05. Left: raiders 0 of 3. Never came: boat, wave 1 (raiders)."
        );
        assert!(run(1, None, 600.0, true).words().starts_with("Run 1: not decided after 10:00, stopped."));
    }

    #[test]
    fn the_summary_counts_the_endings_and_names_what_came_in_no_run() {
        let runs = [run(1, Some("win"), 100.0, false), run(2, Some("win"), 140.0, true), run(3, None, 600.0, false)];
        assert_eq!(summary(&runs), "3 runs: 2 won, 1 not decided. About 4:40 each. Came in no run: wave 1 (raiders).");
        assert_eq!(summary(&[]), "");
    }
}
