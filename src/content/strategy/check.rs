//! Cross-references inside the strategy layer: everything named must exist.

use super::*;

impl StrategyDef {
    /// Cross-references: everything named must exist.
    pub(super) fn check(&self, errors: &mut Vec<String>) {
        self.check_colonies(errors);
        self.check_probes(errors);
        // The intelligence actions of every event, choice and table.
        let events = self.story.events.iter().map(|e| (format!("events.{}", e.id), &e.actions));
        let choices = self
            .story
            .events
            .iter()
            .flat_map(|e| e.choices.iter().map(move |c| (format!("events.{}.choices", e.id), &c.actions)));
        let tables = self.story.intelligence.iter().flat_map(|(t, list)| {
            list.iter().enumerate().map(move |(k, e)| (format!("intelligence.{t}[{k}]"), &e.actions))
        });
        for (at, actions) in events.chain(choices).chain(tables) {
            errors.extend(actions.iter().filter_map(|a| self.unknown_name(a)).map(|e| format!("{at}.do: {e}")));
        }
        let mut bad = |at: String, what: &str, id: &str| errors.push(format!("{at}: unknown {what} '{id}'"));
        for (i, b) in self.start.bases.iter().enumerate() {
            if self.base_type(&b.base_type).is_none() {
                bad(format!("start.bases[{i}].type"), "base type", &b.base_type);
            }
            if let MapKind::Fixed = self.map.kind {
                if !self.map.systems.iter().any(|s| s.id == b.system) {
                    bad(format!("start.bases[{i}].system"), "system", &b.system);
                }
            }
            for m in &b.modules {
                if self.module(m).is_none() {
                    bad(format!("start.bases[{i}].modules"), "module", m);
                }
            }
        }
        for (i, c) in self.start.craft.iter().enumerate() {
            if self.hull(&c.hull).is_none() {
                bad(format!("start.craft[{i}].hull"), "hull", &c.hull);
            }
            if c.base >= self.start.bases.len() {
                bad(format!("start.craft[{i}].base"), "start base", &c.base.to_string());
            }
        }
        let mut bad = |at: String, what: &str, id: &str| errors.push(format!("{at}: unknown {what} '{id}'"));
        for t in &self.start.research {
            if self.topic(t).is_none() {
                bad("start.research".into(), "topic", t);
            }
        }
        for (k, _) in &self.start.stock {
            if self.item(k).is_none() {
                bad("start.stock".into(), "item", k);
            }
        }
        for b in &self.base_types {
            for m in &b.template {
                // A module id, or a module group (the best available of it).
                if self.module(m).is_none() && !self.modules.iter().any(|x| &x.group == m) {
                    bad(format!("base_types.{}.template", b.id), "module or module group", m);
                }
            }
            if let Some(of) = b.capital.as_ref().and_then(|c| c.price_of.as_ref()) {
                if self.base_type(of).is_none() {
                    bad(format!("base_types.{}.capital.price.of", b.id), "base type", of);
                }
            }
        }
        for e in &self.story.encyclopaedia {
            for u in &e.about {
                let ok = match u.split_once('.') {
                    Some(("items", x)) => self.item(x).is_some(),
                    Some(("hulls", x)) => self.hull(x).is_some(),
                    Some(("modules", x)) => self.module(x).is_some(),
                    // (The battle's own things: `rules::campaign` knows whether there are any.)
                    Some(("ships" | "beams" | "missiles", _)) => true,
                    _ => false,
                };
                if !ok {
                    bad(format!("encyclopaedia.{}.about", e.id), "item, hull or module", u);
                }
            }
        }
        for t in &self.research {
            for u in &t.unlocks {
                let ok = match u.split_once('.') {
                    Some(("items", x)) => self.item(x).is_some(),
                    Some(("hulls", x)) => self.hull(x).is_some(),
                    Some(("modules", x)) | Some(("base_modules", x)) => self.module(x).is_some(),
                    Some(("base_types", x)) => self.base_type(x).is_some(),
                    _ => false,
                };
                if !ok {
                    bad(format!("research.{}.unlocks", t.id), "item, hull, module or base type", u);
                }
            }
        }
    }
}
