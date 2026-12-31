//! # What a campaign can ever reach
//!
//! Research topics need other topics, items need topics, and chapters of the story need both.
//! A mod that removes one link can leave something that never happens. This module follows the
//! links from what a new campaign starts with: a topic is *reachable* if it could be learnt
//! after enough play, and so on. It never runs a campaign, and where it cannot tell (money,
//! dates, salvage) it assumes the best, so what it reports certainly never happens.
//!
//! The content check ([`crate::check`]) reports what it finds. The loader asks it too: a mission
//! whose `offer: {ready: …}` can never be met is left out ([`super::offers::shut_hopeless`]).

use super::mission::{MissionDef, Tier};
use super::offers::OfferDef;
use super::rules::Ruleset;
use super::strategy::StrategyDef;
use crate::script::action::{self, Action};
use crate::script::campaign::id as query;
use crate::script::{Expr, Op};
use std::collections::HashSet;

/// The research a campaign can reach, one flag a topic (empty without a strategy layer).
pub(crate) struct Reach {
    pub(crate) topics: Vec<bool>,
}

/// Whether `e` can ever hold, when only the topics in `known` are ever learnt.
pub(crate) fn possible(rules: &Ruleset, def: &StrategyDef, e: &Expr, known: &[bool]) -> bool {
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
pub(crate) fn wants_the_impossible(rules: &Ruleset, def: &StrategyDef, e: &Expr) -> bool {
    match e {
        Expr::Query(query::SALVAGED, _) => !possible(rules, def, e, &[]),
        Expr::Binary(_, a, b) => wants_the_impossible(rules, def, a) || wants_the_impossible(rules, def, b),
        _ => false,
    }
}

/// The actions a mission runs, with the key each stands under: its outcomes and the rewards of
/// its side objectives.
pub(crate) fn mission_actions(m: &MissionDef) -> impl Iterator<Item = (String, &Action)> {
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
pub(crate) fn plain(a: &Action) -> Vec<Action> {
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
    pub(crate) fn of(rules: &Ruleset) -> Reach {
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
    pub(crate) fn missile_missing(&self, rules: &Ruleset, def: &StrategyDef, id: &str) -> Option<String> {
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
    pub(crate) fn item_missing(&self, rules: &Ruleset, def: &StrategyDef, k: usize) -> Option<String> {
        let item = &def.items[k];
        if let Some(t) = def.unlocked_by(&format!("items.{}", item.id)).filter(|&t| !self.topics[t]) {
            return Some(format!("only research '{}' unlocks, which can never be finished", def.research[t].id));
        }
        let holds = item.requires.as_ref().is_none_or(|e| possible(rules, def, e, &self.topics));
        (!holds).then(|| "has a requires: that can never hold".to_string())
    }

    /// Why the player can never have what offer `o` asks for: the key inside `offer:` and the
    /// reason; `None` if they can, or if it cannot be told.
    pub(crate) fn never_ready(&self, rules: &Ruleset, def: &StrategyDef, o: &OfferDef) -> Option<(String, String)> {
        let at = |key: &str, why: String| Some((format!("ready.{key}"), why));
        for t in &o.ready.research {
            if def.topic(t).is_some_and(|k| !self.topics[k]) {
                return at("research", format!("'{t}' can never be researched"));
            }
        }
        for i in &o.ready.items {
            if let Some(why) = self.missile_missing(rules, def, i) {
                return at("items", format!("the player can never have '{i}', which {why}"));
            }
        }
        // (Without an economy of the enemy's its level stays at 1.)
        let most = if def.story.alien_economy.is_some() { 3 } else { 1 };
        if o.ready.tech > most {
            return at("tech", format!("the enemy's level of technology never passes {most} in this campaign"));
        }
        let e = def.story.event(&o.id).and_then(|e| def.story.events[e].when.as_ref());
        let condition = def.raids.iter().find(|r| r.id == o.id).and_then(|r| r.requires.as_ref()).or(e);
        let never = condition.is_some_and(|e| !possible(rules, def, e, &self.topics));
        never.then(|| ("requires".to_string(), "this can never hold".to_string()))
    }
}
