//! # What a campaign can ever reach
//!
//! Research topics need other topics, items need topics, and chapters of the story need both.
//! A mod that removes one link can leave something that never happens. This module follows the
//! links from what a new campaign starts with: a topic is *reachable* if it could be learnt
//! after enough play, and so on. It never runs a campaign, and where it cannot tell (money,
//! dates, salvage) it assumes the best, so what it reports certainly never happens.

use super::Finding;
use crate::content::mission::{MissionDef, Tier};
use crate::content::rules::Ruleset;
use crate::content::strategy::{MapKind, StrategyDef};
use crate::script::action::{self, Action};
use crate::script::campaign::id as query;
use crate::script::{Expr, Op};
use std::collections::HashSet;

/// The research a campaign can reach, one flag a topic (empty without a strategy layer).
pub(super) struct Reach {
    topics: Vec<bool>,
}

/// Whether `e` can ever hold, when only the topics in `known` are ever learnt.
fn possible(rules: &Ruleset, def: &StrategyDef, e: &Expr, known: &[bool]) -> bool {
    match e {
        Expr::Query(query::SALVAGED, args) => match args.first() {
            Some(Expr::Num(n)) => def.names.get(*n as usize).is_none_or(|name| salvageable(rules, def, name)),
            _ => true,
        },
        Expr::Bool(b) => *b,
        Expr::Num(n) => *n != 0.0,
        Expr::Query(query::RESEARCH, args) => match args.first() {
            // The argument is the name's place in the campaign's table of names.
            Some(Expr::Num(n)) => def.names.get(*n as usize).and_then(|name| def.topic(name)).is_some_and(|t| known[t]),
            _ => true,
        },
        Expr::Binary(Op::And, a, b) => possible(rules, def, a, known) && possible(rules, def, b, known),
        Expr::Binary(Op::Or, a, b) => possible(rules, def, a, known) || possible(rules, def, b, known),
        // (`not x`, comparisons, money, dates: maybe.)
        _ => true,
    }
}

/// Whether `salvaged(name)` can ever hold. The name of a craft that cannot be taken in tow is
/// the one case that is certain not to, unless an item or a raid has the same name.
fn salvageable(rules: &Ruleset, def: &StrategyDef, name: &str) -> bool {
    let known_otherwise = def.item(name).is_some() || def.raids.iter().any(|r| r.id == name);
    known_otherwise || rules.ship_id(name).is_none_or(|c| rules.ship(c).capturable)
}

/// Whether `e` names a prize that nobody can take (see `salvageable`).
fn wants_the_impossible(rules: &Ruleset, def: &StrategyDef, e: &Expr) -> bool {
    match e {
        Expr::Query(query::SALVAGED, _) => !possible(rules, def, e, &[]),
        Expr::Binary(_, a, b) => wants_the_impossible(rules, def, a) || wants_the_impossible(rules, def, b),
        _ => false,
    }
}

/// The actions a mission runs, with the key each stands under: its outcomes and the rewards of
/// its side objectives.
pub(super) fn mission_actions(m: &MissionDef) -> impl Iterator<Item = (String, &Action)> {
    let ends = m.outcomes.iter().flat_map(|(r, list)| list.iter().map(move |a| (format!("outcomes.{r}"), a)));
    let tasks = m.tasks.iter().flat_map(|t| {
        let key = match t.tier {
            Tier::Secondary => "secondary",
            Tier::Tertiary => "tertiary",
        };
        t.reward.iter().map(move |a| (format!("{key}.{}.reward", t.id), a))
    });
    ends.chain(tasks)
}

/// `a` itself, or every action its lot may fall on (`one_of(…)`).
pub(super) fn plain(a: &Action) -> Vec<Action> {
    if a.name != "one_of" {
        return vec![a.clone()];
    }
    let choices = a.args.first().and_then(|c| action::choices(c).ok()).unwrap_or_default();
    let read = |text: &String| {
        // (Missions and events know different actions; the loader has checked which is right.)
        action::parse(text, action::MISSION_ACTIONS).or_else(|_| action::parse(text, action::EVENT_ACTIONS)).ok()
    };
    choices.iter().flat_map(|c| &c.actions).filter_map(read).collect()
}

/// Every action list of the campaign and its missions.
fn all_actions<'a>(rules: &'a Ruleset, def: &'a StrategyDef) -> impl Iterator<Item = &'a Action> {
    let story = &def.story;
    let events = story.events.iter().flat_map(|e| e.actions.iter().chain(e.choices.iter().flat_map(|c| &c.actions)));
    let tables = story.intelligence.iter().flat_map(|(_, list)| list.iter().flat_map(|e| &e.actions));
    let plans = story.plans.iter().flat_map(|p| p.warnings.iter().flat_map(|(_, a)| a).chain(&p.complete));
    let months = def.evaluations.iter().flat_map(|e| &e.actions);
    let topics = def.research.iter().flat_map(|t| &t.actions);
    let battles = rules.missions.iter().flat_map(|m| m.choices()).flat_map(mission_actions).map(|(_, a)| a);
    events.chain(tables).chain(plans).chain(months).chain(topics).chain(battles)
}

/// The topics named by actions of these kinds, in lists and in the scripts they call.
fn named(rules: &Ruleset, def: &StrategyDef, actions: &[&str]) -> HashSet<String> {
    let mut out = HashSet::new();
    for a in all_actions(rules, def).flat_map(plain) {
        if actions.contains(&a.name) {
            out.extend(a.args.first().cloned());
        }
        if let Some(p) = &a.program {
            actions.iter().for_each(|name| out.extend(p.action_words(name)));
        }
    }
    out
}

impl Reach {
    /// Follows the links of a campaign's research.
    pub(super) fn of(rules: &Ruleset) -> Reach {
        let Some(def) = &rules.strategy else { return Reach { topics: Vec::new() } };
        // Topics the story hands over without their prerequisites.
        let mut given = named(rules, def, &["research", "advance"]);
        given.extend(def.start.research.iter().cloned());
        // Hidden topics somebody discovers: by an action, or by capturing a plan's piece.
        let mut found = named(rules, def, &["discover"]);
        found.extend(def.story.plans.iter().flat_map(|p| p.stages.iter().filter_map(|s| s.topic.clone())));
        let mut known = vec![false; def.research.len()];
        // Each round adds what the last one opened, until nothing more comes.
        loop {
            let mut added = false;
            for (k, t) in def.research.iter().enumerate() {
                let open = !t.hidden || found.contains(&t.id);
                let holds = || t.requires.as_ref().is_none_or(|e| possible(rules, def, e, &known));
                let can = given.contains(&t.id)
                    || !t.complete_on.is_empty()
                    || (open && (!t.opened_by_item.is_empty() || holds()));
                if !known[k] && can {
                    known[k] = true;
                    added = true;
                }
            }
            if !added {
                return Reach { topics: known };
            }
        }
    }

    /// Why the campaign never gives the player the missile `id`; `None` if it can.
    pub(super) fn missile_missing(&self, rules: &Ruleset, def: &StrategyDef, id: &str) -> Option<String> {
        // Handed out at the start, or found on the enemy.
        let start = def.start.stock.iter().any(|(i, n)| i == id && *n > 0);
        let fitted = def.factory_fit.iter().any(|(_, list)| list.iter().any(|&i| def.items[i].id == id));
        let salvaged = def.raids.iter().any(|r| r.salvage_items.iter().any(|(i, _)| i == id))
            || def.salvage_fits.iter().chain(&def.capture_fits).any(|(_, l)| l.iter().any(|(i, _)| i == id))
            || named(rules, def, &["recover"]).iter().any(|a| a.split(',').next().map(str::trim) == Some(id));
        if start || fitted || salvaged {
            return None;
        }
        let Some(k) = def.item(id) else {
            // Some craft carry it without any item: their class has it.
            let carried = def
                .hulls
                .iter()
                .filter_map(|h| rules.ship_id(&h.id))
                .any(|c| rules.ship(c).missiles.iter().any(|(m, _)| rules.missile(*m).id == id));
            return (!carried).then(|| "no item of the campaign provides".to_string());
        };
        self.item_missing(rules, def, k)
    }

    /// Why item `k` can never be had; `None` if it can.
    fn item_missing(&self, rules: &Ruleset, def: &StrategyDef, k: usize) -> Option<String> {
        let item = &def.items[k];
        if let Some(t) = def.unlocked_by(&format!("items.{}", item.id)).filter(|&t| !self.topics[t]) {
            return Some(format!("only research '{}' unlocks, which can never be finished", def.research[t].id));
        }
        let holds = item.requires.as_ref().is_none_or(|e| possible(rules, def, e, &self.topics));
        (!holds).then(|| "has a requires: that can never hold".to_string())
    }

    /// Faults of the campaign's research, production and story.
    pub(super) fn findings(&self, rules: &Ruleset) -> Vec<Finding> {
        let mut out = Vec::new();
        let Some(def) = &rules.strategy else { return out };
        // A condition that is false even with everything researched (`requires: "false"`, or a
        // prerequisite number the pack's table leaves out) is the pack's way to say "not in
        // this campaign": nothing to report. A prize that cannot be taken is no such sign.
        let all = vec![true; def.research.len()];
        let retired = |e: &Option<Expr>| {
            e.as_ref().is_some_and(|e| !possible(rules, def, e, &all) && !wants_the_impossible(rules, def, e))
        };
        for (k, t) in def.research.iter().enumerate().filter(|(k, t)| !self.topics[*k] && !retired(&t.requires)) {
            let message = match self.circle(def, k) {
                Some(round) => format!("can never be researched: its prerequisites go round in a circle ({round})"),
                None if t.hidden => "can never be researched: it is hidden and nothing discovers it".to_string(),
                None => "can never be researched: its prerequisites can never be met".to_string(),
            };
            out.push(Finding::warning(&format!("research.{}.requires", t.id), message));
        }
        let requires = |place: String, e: &Option<Expr>, out: &mut Vec<Finding>| {
            if !retired(e) && e.as_ref().is_some_and(|e| !possible(rules, def, e, &self.topics)) {
                out.push(Finding::warning(&place, "can never be had: this can never hold"));
            }
        };
        def.items.iter().for_each(|x| requires(format!("items.{}.requires", x.id), &x.requires, &mut out));
        def.hulls.iter().for_each(|x| requires(format!("hulls.{}.requires", x.id), &x.requires, &mut out));
        def.modules.iter().for_each(|x| requires(format!("base_modules.{}.requires", x.id), &x.requires, &mut out));
        self.story(rules, def, &mut out);
        production(def, &mut out);
        out
    }

    /// Chapters that can never come up: their arc waits for them for good.
    fn story(&self, rules: &Ruleset, def: &StrategyDef, out: &mut Vec<Finding>) {
        for e in def.story.events.iter().filter(|e| e.arc.is_some()) {
            // A raid that arrives fires it, whatever its `when:` says.
            if def.raids.iter().any(|r| r.fires.as_ref() == Some(&e.id)) {
                continue;
            }
            let can = |x: &Option<Expr>| x.as_ref().is_some_and(|x| possible(rules, def, x, &self.topics));
            if e.when.is_some() && !can(&e.when) && !can(&e.latest) {
                let message = "the chapter can never come up, so it blocks the story: its when: can never hold";
                out.push(Finding::error(&format!("events.{}.when", e.id), message));
            }
        }
    }

    /// A circle of prerequisites through topic `from`, as `a -> b -> a`.
    fn circle(&self, def: &StrategyDef, from: usize) -> Option<String> {
        // The unreachable topics each one asks for.
        fn asked(def: &StrategyDef, e: &Expr, out: &mut Vec<usize>) {
            match e {
                Expr::Query(query::RESEARCH, args) => {
                    if let Some(Expr::Num(n)) = args.first() {
                        out.extend(def.names.get(*n as usize).and_then(|name| def.topic(name)));
                    }
                }
                Expr::Binary(_, a, b) => {
                    asked(def, a, out);
                    asked(def, b, out);
                }
                _ => {}
            }
        }
        // A search for a way back to `from`, depth first.
        let mut seen = HashSet::new();
        let mut ways = vec![vec![from]];
        while let Some(way) = ways.pop() {
            let mut next = Vec::new();
            let last = *way.last()?;
            def.research[last].requires.iter().for_each(|e| asked(def, e, &mut next));
            for t in next.into_iter().filter(|&t| !self.topics[t]) {
                if t == from {
                    let names = way.iter().chain([&from]).map(|&t| def.research[t].id.as_str());
                    return Some(names.collect::<Vec<_>>().join(" -> "));
                }
                if seen.insert(t) {
                    ways.push(way.iter().copied().chain([t]).collect());
                }
            }
        }
        None
    }
}

/// Parts that nothing delivers: a component no recipe can make, a raw resource no system has.
fn production(def: &StrategyDef, out: &mut Vec<Finding>) {
    let Some(l) = &def.logistics else { return };
    // Raw resources come from deposits, the start's store, or a corporation's market. A
    // generated map places its deposits by chance, so there every resource counts.
    let dug = |id: &str| {
        !matches!(def.map.kind, MapKind::Fixed)
            || !l.corporations.is_empty()
            || l.systems.iter().any(|s| s.deposits.iter().any(|d| d.resource == id))
            || def.start.materials.iter().any(|(m, _)| m == id)
    };
    let mut goods: HashSet<&str> = l.resources.iter().map(|r| r.0.as_str()).filter(|id| dug(id)).collect();
    loop {
        let mut added = false;
        for r in &l.recipes {
            if r.inputs.iter().all(|(i, _)| goods.contains(i.as_str())) {
                added |= goods.insert(&r.component);
            }
        }
        if !added {
            break;
        }
    }
    let had =
        |id: &str| goods.contains(id) || !l.corporations.is_empty() || def.start.materials.iter().any(|(m, _)| m == id);
    for r in &l.recipes {
        for (input, _) in r.inputs.iter().filter(|(i, _)| !had(i)) {
            let message = format!("'{input}' is never there: no system has it and no recipe can make it");
            out.push(Finding::warning(&format!("recipes.{}.inputs", r.id), message));
        }
    }
    let hulls = def.hulls.iter().zip(&l.hull_components).map(|(h, c)| (format!("hulls.{}", h.id), c));
    let items = def.items.iter().zip(&l.item_components).map(|(i, c)| (format!("items.{}", i.id), c));
    for (place, parts) in hulls.chain(items) {
        for (part, _) in parts.iter().filter(|(p, _)| !had(p)) {
            let message = format!("needs '{part}', which can never be made");
            out.push(Finding::warning(&format!("{place}.components"), message));
        }
    }
}
