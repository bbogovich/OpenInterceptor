//! What every part of [`StrategyDef::build`] reads from: the resolved definitions, the
//! global sections and the expression language of this campaign.

use super::*;

/// One resolved definition: `(section, id, node)`.
pub(super) type Def<'a> = (&'a str, &'a str, &'a Node);

/// The original's prerequisite keys of research topics.
pub(super) const PREREQS: [&str; 3] = ["prereq1", "prereq2", "prereq3"];
/// The original's prerequisite keys of items, hulls and base modules.
pub(super) const TECH: [&str; 2] = ["tech_required", "tech_required2"];

/// The definitions of one section, as `(id, accessor)`. (A plain function rather than a
/// closure, so its signature can tie the iterator's lifetime to `defs`.)
pub(super) fn of<'a>(defs: &'a [Def<'a>], s: &'a str) -> impl Iterator<Item = (&'a str, Get<'a>)> + 'a {
    defs.iter().filter(move |(sec, _, _)| *sec == s).map(|(_, id, n)| (*id, Get(n)))
}

/// The display name of a definition: its `name`, else its id.
pub(super) fn name_of(g: Get, id: &str) -> String {
    g.str("name").unwrap_or(id).to_string()
}

/// A `{name: number}` mapping, in file order; entries that are not numbers are skipped.
pub(super) fn pairs(g: Get, key: &str) -> Vec<(String, f32)> {
    g.map(key).iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.trim().parse().ok()?))).collect()
}

/// The inputs of the build and what is needed to read its expressions.
pub(super) struct Source<'a> {
    /// The resolved definitions.
    pub(super) defs: &'a [Def<'a>],
    /// Reads a global section by name.
    pub(super) lookup: &'a dyn Fn(&str) -> Option<Node>,
    /// The campaign context of the condition language, with this campaign's names.
    pub(super) schema: script::Schema,
    /// The original's numeric tech ids (`Prereq1..3`, `TechRequired`, read from its own
    /// files by inheritance) become readable research ids through the mod's
    /// `tech_ids: {<number>: <research id>}` table. A topic's prerequisite
    /// that the table does not list (the original's 127: opened by an event) is left out of
    /// the condition; goods that ask for an unlisted topic can never be had, as in the
    /// original (its mines ask for placeholders in its topic list). Negative: no topic.
    tech_ids: Vec<(i64, String)>,
}

impl<'a> Source<'a> {
    /// Reads the `tech_ids` table.
    pub(super) fn new(
        defs: &'a [Def<'a>],
        lookup: &'a dyn Fn(&str) -> Option<Node>,
        schema: script::Schema,
    ) -> Source<'a> {
        let tech_ids = lookup("tech_ids")
            .map(|n| {
                n.as_map()
                    .unwrap_or(&[])
                    .iter()
                    .filter_map(|(k, v)| Some((k.trim().parse().ok()?, v.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        Source { defs, lookup, schema, tech_ids }
    }

    /// The global section `name`.
    pub(super) fn global(&self, name: &str) -> Option<Node> {
        (self.lookup)(name)
    }

    /// The original's numeric prerequisites as a condition.
    fn tech_req(&self, g: Get, keys: &[&str]) -> Option<String> {
        if self.tech_ids.is_empty() {
            return None;
        }
        let parts: Vec<String> = keys
            .iter()
            .filter_map(|k| g.str(k)?.trim().parse::<i64>().ok())
            .filter_map(|n| match self.tech_ids.iter().find(|(i, _)| *i == n) {
                Some((_, id)) => Some(format!("research({id})")),
                None => (n >= 0 && keys == TECH).then(|| "false".to_string()),
            })
            .collect();
        (!parts.is_empty()).then(|| parts.join(" and "))
    }

    /// `requires:` as written, else the original's prerequisites translated.
    /// `requires_any: [a, b]` is shorthand for `research(a) or research(b)`, joined
    /// to any `requires:` with `and`.
    /// `requires_all: [a, b]` adds `research(a) and research(b)` (Nova Bomb's five extra
    /// prerequisites, which the original's code adds to its INI ones).
    pub(super) fn req_text(&self, g: Get, keys: &[&str]) -> Option<String> {
        let own = g.str("requires").map(str::to_string).or_else(|| self.tech_req(g, keys));
        let any: Vec<String> = g.list("requires_any").iter().map(|t| format!("research({t})")).collect();
        let own = match (own, any.is_empty()) {
            (own, true) => own,
            (None, false) => Some(any.join(" or ")),
            (Some(o), false) => Some(format!("({o}) and ({})", any.join(" or "))),
        };
        let all: Vec<String> = g.list("requires_all").iter().map(|t| format!("research({t})")).collect();
        match (own, all.is_empty()) {
            (own, true) => own,
            (None, false) => Some(all.join(" and ")),
            (Some(o), false) => Some(format!("({o}) and {}", all.join(" and "))),
        }
    }

    /// Parses a condition; `at` names the key for the message.
    pub(super) fn cond(&self, text: Option<&str>, at: &str, errors: &mut Vec<String>) -> Option<Expr> {
        let t = text?;
        match script::parse_condition(t, &self.schema) {
            Ok(e) => Some(e),
            Err(e) => {
                errors.push(format!("{at}: {e}"));
                None
            }
        }
    }

    /// Parses a numeric expression; a missing or wrong one is 0.
    pub(super) fn num_expr(&self, text: Option<&str>, at: &str, errors: &mut Vec<String>) -> Expr {
        match text {
            None => Expr::Num(0.0),
            Some(t) => match script::parse(t, &self.schema) {
                Ok((e, script::Type::Num)) => e,
                Ok(_) => {
                    errors.push(format!("{at}: expected a number, not a condition"));
                    Expr::Num(0.0)
                }
                Err(e) => {
                    errors.push(format!("{at}: {e}"));
                    Expr::Num(0.0)
                }
            },
        }
    }
}
