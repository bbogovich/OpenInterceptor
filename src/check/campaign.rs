//! # The campaign as a whole
//!
//! What a campaign can never reach ([`crate::content::reach`]) as findings: research that goes
//! round in a circle, equipment nobody can have, chapters that block the story, parts that
//! nothing delivers.

use super::Finding;
pub(super) use crate::content::reach::{mission_actions, plain, Reach};
use crate::content::reach::{possible, wants_the_impossible};
use crate::content::rules::Ruleset;
use crate::content::strategy::{MapKind, StrategyDef};
use crate::script::campaign::id as query;
use crate::script::Expr;
use std::collections::HashSet;

impl Reach {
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
