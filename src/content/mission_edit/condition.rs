//! # Conditions as a builder shows them
//!
//! A condition in a mission file is a line of text (`destroyed_all(raiders) or not
//! player_alive`, see [`crate::script`]). The editor's condition builder works on a simpler
//! shape: questions, each perhaps turned round with `not`, all joined by `and` or all by `or`.
//! This module takes text apart into that shape ([`split`]), writes the shape back as text
//! ([`Simple::text`]) and checks text with the game's own parser ([`check`]).
//!
//! **Two kinds of condition.** A mission's `when:` asks about the battle; a campaign's
//! `requires:` (which `offer:` has) asks about the campaign. Both are the same language with
//! different questions and names, so a [`Vocabulary`] says which one is meant.
//!
//! **What does not fit stays text.** Brackets, `and` mixed with `or`, arithmetic and the
//! `member_…` questions have no simple shape. [`split`] then answers `None`, and the builder
//! shows the text as it is. Nothing is ever rewritten into something else: a shape is only
//! offered if the game's parser reads it as the very same tree as the original.

use crate::script::{self, battle, campaign, QueryDef, Schema, Type};

/// What a question is asked about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    /// `player_alive`, `time`.
    Nothing,
    /// `destroyed_all(raiders)`.
    Group,
    /// `near(raiders, 2km)`.
    GroupAndAmount,
    /// `distance(envoy, host)`.
    TwoGroups,
    /// `random(0.3)`.
    Amount,
}

/// The questions that take nothing, and those that are not simply one group.
const NOTHING: [&str; 12] = [
    "time",
    "player_alive",
    "player_hull",
    "player_retreated",
    "difficulty",
    "nova_time",
    "battle_over",
    "jumped",
    "nova_bombs",
    "passenger_found",
    "passenger_spotted",
    "passenger_lost",
];

/// How the builder asks a battle's `query`; `None` for one it does not offer (it needs a
/// member's number).
pub fn takes(query: &str) -> Option<Takes> {
    let q = battle::QUERIES.iter().find(|q| q.name == query)?;
    Some(match (query, q.args.len()) {
        ("random", _) => Takes::Amount,
        ("near" | "hurt", _) => Takes::GroupAndAmount,
        ("distance", _) => Takes::TwoGroups,
        (_, 0) if NOTHING.contains(&query) => Takes::Nothing,
        (_, 1) => Takes::Group,
        _ => return None,
    })
}

/// Whether a battle's answer is a number, which has to be compared with something.
pub fn counts(query: &str) -> bool {
    battle::QUERIES.iter().any(|q| q.name == query && q.result == Type::Num)
}

/// The questions the builder offers about a battle, with their help, in the engine's order.
pub fn questions() -> Vec<(&'static str, &'static str)> {
    battle::QUERIES.iter().filter(|q| takes(q.name).is_some()).map(|q| (q.name, q.doc)).collect()
}

/// The kinds of name a campaign's question can ask about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    Topic,
    Item,
    Module,
    Hull,
    Arc,
    Plan,
    Faction,
    Event,
    Resource,
    Feature,
    Site,
    System,
    BaseType,
    /// Anything the campaign defines (flags, tips, star classes).
    Any,
}

/// What the name arguments of a campaign's `query` are about, in order.
fn named(query: &str) -> &'static [Named] {
    match query {
        "research" | "researching" => &[Named::Topic],
        "has" | "salvaged" | "fitted" | "lost" => &[Named::Item],
        "module_count" => &[Named::Module],
        "arc" => &[Named::Arc],
        "plan" => &[Named::Plan],
        "relation" | "encounters" | "rating" => &[Named::Faction],
        "fired" => &[Named::Event],
        "deposit" => &[Named::System, Named::Resource],
        "feature" => &[Named::System, Named::Feature],
        "research_site" => &[Named::System, Named::Site],
        "lane_distance" => &[Named::System, Named::System],
        "fleet" => &[Named::BaseType],
        "survey_known"
        | "owned"
        | "facility_progress"
        | "construction_attacks"
        | "base_distance"
        | "centre_distance" => &[Named::System],
        _ => &[Named::Any],
    }
}

/// Which questions and names a condition is made of.
#[derive(Debug, Clone, Default)]
pub struct Vocabulary {
    /// A campaign's condition (else a battle's).
    pub campaign: bool,
    /// The names a question may ask about: a mission's groups, or every name the campaign's
    /// data defines.
    pub names: Vec<String>,
    /// The difficulty levels, which numbers may be compared with.
    pub levels: Vec<String>,
    /// For a campaign, the names offered for each kind; a kind without a list offers all.
    pub kinds: Vec<(Named, Vec<String>)>,
}

impl Vocabulary {
    /// The questions of a mission whose groups are `roles`.
    pub fn battle(roles: &[String], levels: &[String]) -> Vocabulary {
        Vocabulary { campaign: false, names: roles.to_vec(), levels: levels.to_vec(), kinds: Vec::new() }
    }

    fn queries(&self) -> &'static [QueryDef] {
        if self.campaign {
            campaign::QUERIES
        } else {
            battle::QUERIES
        }
    }

    fn schema(&self) -> Schema {
        if self.campaign {
            campaign::schema(&self.names, &self.levels)
        } else {
            battle::schema(&self.names, &self.levels)
        }
    }

    /// How many names `query` asks about, and whether it takes a number as well; `None` for
    /// one the builder does not offer.
    pub fn arguments(&self, query: &str) -> Option<(usize, bool)> {
        if self.campaign {
            let q = campaign::QUERIES.iter().find(|q| q.name == query)?;
            // `random(0.3)` is the one whose argument is a number and no name.
            return Some(if query == "random" { (0, true) } else { (q.args.len(), false) });
        }
        Some(match takes(query)? {
            Takes::Nothing => (0, false),
            Takes::Group => (1, false),
            Takes::GroupAndAmount => (1, true),
            Takes::TwoGroups => (2, false),
            Takes::Amount => (0, true),
        })
    }

    /// Whether the answer is a number.
    pub fn counts(&self, query: &str) -> bool {
        self.queries().iter().any(|q| q.name == query && q.result == Type::Num)
    }

    /// The questions on offer, with their help.
    pub fn questions(&self) -> Vec<(&'static str, &'static str)> {
        self.queries().iter().filter(|q| self.arguments(q.name).is_some()).map(|q| (q.name, q.doc)).collect()
    }

    /// The names that may stand as argument `k` of `query`.
    pub fn choices(&self, query: &str, k: usize) -> Vec<String> {
        if !self.campaign {
            return self.names.clone();
        }
        let kind = named(query).get(k).copied().unwrap_or(Named::Any);
        match self.kinds.iter().find(|(n, _)| *n == kind) {
            Some((_, list)) if !list.is_empty() => list.clone(),
            _ => self.names.clone(),
        }
    }

    /// A new question, with plausible names and a plausible comparison.
    pub fn term(&self, query: &str) -> Term {
        let (names, amount) = self.arguments(query).unwrap_or((0, false));
        let groups = (0..names).map(|k| self.choices(query, k).first().cloned().unwrap_or_default()).collect();
        let amount = match (amount, query) {
            (false, _) => "",
            (true, "near") => "2km",
            (true, "hurt") => "90%",
            (true, _) => "50%",
        };
        let compare = self.counts(query).then(|| {
            let (op, value) = match query {
                "time" => (">", "60s"),
                "day" => (">", "10"),
                "month" => (">=", "1"),
                "hull" | "player_hull" | "cargo" => ("<", "50%"),
                "distance" => ("<", "2km"),
                _ => (">", "0"),
            };
            (op.to_string(), value.to_string())
        });
        Term { not: false, query: query.to_string(), groups, amount: amount.to_string(), compare }
    }

    /// Checks `text` as the game will when it loads it.
    pub fn check(&self, text: &str) -> Result<(), String> {
        script::parse_condition(text, &self.schema()).map(|_| ())
    }

    /// `text` in the builder's shape, if it has one. An empty text is an empty shape.
    pub fn split(&self, text: &str) -> Option<Simple> {
        if text.trim().is_empty() {
            return Some(Simple::default());
        }
        let schema = self.schema();
        let tree = script::parse_condition(text, &schema).ok()?;
        let (parts, any) = parts(text)?;
        let terms = parts.into_iter().map(|p| self.read_term(p)).collect::<Option<Vec<_>>>()?;
        // A name must be one there is (not a number or a difficulty level).
        let known = |g: &String| self.names.iter().any(|r| r.eq_ignore_ascii_case(g));
        if !terms.iter().flat_map(|t| &t.groups).all(known) {
            return None;
        }
        let simple = Simple { any, terms };
        // The safeguard: the shape must mean exactly what the text meant.
        (script::parse_condition(&simple.text(), &schema).ok()? == tree).then_some(simple)
    }
}

/// The ways to compare a number, as they are written.
pub const COMPARISONS: [&str; 6] = [">", ">=", "<", "<=", "==", "!="];

/// One question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub not: bool,
    pub query: String,
    /// The groups it asks about (none, one or two).
    pub groups: Vec<String>,
    /// The distance of `near`, the chance of `random`; as written.
    pub amount: String,
    /// For a number: how it is compared, and with what (as written: `2min`, `50%`).
    pub compare: Option<(String, String)>,
}

impl Term {
    /// A battle's question about `group`, with a plausible comparison if the answer is a
    /// number.
    pub fn new(query: &str, group: &str) -> Term {
        Vocabulary::battle(&[group.to_string()], &[]).term(query)
    }

    fn text(&self) -> String {
        let mut out = if self.not { "not ".to_string() } else { String::new() };
        out += &self.query;
        let mut args = self.groups.clone();
        if !self.amount.is_empty() {
            args.push(self.amount.clone());
        }
        if !args.is_empty() {
            out += &format!("({})", args.join(", "));
        }
        if let Some((op, value)) = &self.compare {
            out += &format!(" {op} {value}");
        }
        out
    }
}

/// A condition in the builder's shape.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Simple {
    /// The questions are joined by `or` (else by `and`).
    pub any: bool,
    pub terms: Vec<Term>,
}

impl Simple {
    /// The condition as it is written in a file; empty without questions.
    pub fn text(&self) -> String {
        let terms: Vec<String> = self.terms.iter().map(Term::text).collect();
        terms.join(if self.any { " or " } else { " and " })
    }
}

/// Checks `text` as the game will when it loads the mission, whose groups are `roles`.
pub fn check(text: &str, roles: &[String], levels: &[String]) -> Result<(), String> {
    Vocabulary::battle(roles, levels).check(text)
}

/// The parts of `text` between the `and`s and `or`s outside brackets, and whether they are
/// joined by `or`. `None` if both words are used.
fn parts(text: &str) -> Option<(Vec<&str>, bool)> {
    let (mut out, mut any) = (Vec::new(), None);
    let (mut depth, mut from) = (0i32, 0);
    let mut word = None;
    // One step past the end closes a last word.
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        if c.is_alphanumeric() || c == '_' {
            word.get_or_insert(at);
            continue;
        }
        if let Some(start) = word.take() {
            let joins = match &text[start..at] {
                w if w.eq_ignore_ascii_case("or") => Some(true),
                w if w.eq_ignore_ascii_case("and") => Some(false),
                _ => None,
            };
            if let Some(or) = joins.filter(|_| depth == 0) {
                if any.is_some_and(|a| a != or) {
                    return None;
                }
                any = Some(or);
                out.push(&text[from..start]);
                from = at;
            }
        }
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
    }
    out.push(&text[from..]);
    Some((out, any.unwrap_or(false)))
}

impl Vocabulary {
    /// One part as a question, if it is nothing but that.
    fn read_term(&self, part: &str) -> Option<Term> {
        let mut rest = part.trim();
        let name_end = |s: &str| s.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(s.len());
        let mut name = &rest[..name_end(rest)];
        let not = name.eq_ignore_ascii_case("not");
        if not {
            rest = rest[name.len()..].trim_start();
            name = &rest[..name_end(rest)];
        }
        let query = name.to_ascii_lowercase();
        let (names, has_amount) = self.arguments(&query)?;
        rest = rest[name.len()..].trim_start();
        let mut args = Vec::new();
        if let Some(open) = rest.strip_prefix('(') {
            let (inside, after) = open.split_once(')')?;
            if inside.contains('(') {
                return None;
            }
            args = inside.split(',').map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
            rest = after.trim_start();
        }
        let compare = if rest.is_empty() {
            None
        } else {
            // (`>=` before `>`: the longer word first.)
            let op = [">=", "<=", "==", "!=", ">", "<"].into_iter().find(|op| rest.starts_with(op))?;
            let value = rest[op.len()..].trim();
            let plain = |c: char| c.is_alphanumeric() || "_.%".contains(c);
            // (A standing may be below nothing: `relation(x) > -10`.)
            let digits = value.strip_prefix('-').unwrap_or(value);
            if digits.is_empty() || !digits.chars().all(plain) {
                return None;
            }
            Some((op.to_string(), value.to_string()))
        };
        if compare.is_some() != self.counts(&query) {
            return None;
        }
        if args.len() != names + usize::from(has_amount) {
            return None;
        }
        // (The number, where there is one, comes after the names.)
        let amount = if has_amount { args.pop()? } else { String::new() };
        Some(Term { not, query, groups: args, amount, compare })
    }
}

/// `text` in the builder's shape, if it has one. An empty text is an empty shape.
pub fn split(text: &str, roles: &[String], levels: &[String]) -> Option<Simple> {
    Vocabulary::battle(roles, levels).split(text)
}

/// `text` with the group `old` called `new`. Only words that stand for a group are changed:
/// a question of the same name (it has a bracket after it) is not.
pub fn rename(text: &str, old: &str, new: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let mut end = i + 1;
        if word(chars[i]) {
            // (A number swallows its point and unit, `1.5km`, so no unit is taken for a name.)
            let number = chars[i].is_ascii_digit();
            while end < chars.len() && (word(chars[end]) || number && chars[end] == '.') {
                end += 1;
            }
        }
        let piece: String = chars[i..end].iter().collect();
        let asks = chars[end..].iter().find(|c| !c.is_whitespace()) == Some(&'(');
        if piece.eq_ignore_ascii_case(old) && !asks {
            out += new;
        } else {
            out += &piece;
        }
        i = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn simple_conditions_go_to_the_builder_and_back_unchanged() {
        let (roles, levels) = (names(&["raiders", "base"]), names(&["cadet", "ace"]));
        for text in [
            "destroyed_all(raiders)",
            "destroyed_all(raiders) and not alive(base)",
            "time > 2min or hull(base) <= 50% or not player_alive",
            "near(raiders, 2km) and distance(raiders, base) < 1.5km",
            "difficulty >= ace and random(0.3)",
        ] {
            let s = split(text, &roles, &levels).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(s.text(), text);
        }
        assert_eq!(split("  ", &roles, &levels), Some(Simple::default()));
    }

    #[test]
    fn what_does_not_fit_stays_text() {
        let (roles, levels) = (names(&["raiders", "base"]), names(&["cadet"]));
        for text in [
            "alive(base) and alive(raiders) or player_alive",
            "not (alive(base) or alive(raiders))",
            "count(raiders) == disabled(raiders)",
            "time + 1 > 2",
            "member_alive(raiders, 0)",
            "alive(nobody)",
            "nonsense",
        ] {
            assert_eq!(split(text, &roles, &levels), None, "{text}");
        }
        assert!(check("alive(base)", &roles, &levels).is_ok());
        assert!(check("alive(nobody)", &roles, &levels).is_err());
        assert!(check("count(base)", &roles, &levels).is_err(), "a number is no condition");
    }

    #[test]
    fn every_offered_question_makes_a_condition_the_game_accepts() {
        let roles = names(&["raiders"]);
        let offered = questions();
        // All but the three that ask about one member.
        assert_eq!(offered.len(), battle::QUERIES.len() - 3);
        for (query, _) in offered {
            let s = Simple { any: false, terms: vec![Term::new(query, "raiders")] };
            assert_eq!(split(&s.text(), &roles, &[]), Some(s.clone()), "{}", s.text());
        }
    }

    #[test]
    fn a_campaigns_questions_go_to_the_builder_and_back() {
        let campaign = Vocabulary {
            campaign: true,
            names: names(&["ch01", "consortium", "heat_ray", "umbra"]),
            kinds: vec![(Named::Faction, names(&["consortium"])), (Named::System, names(&["umbra"]))],
            ..Default::default()
        };
        for text in [
            "fired(ch01) >= 1 and relation(consortium) > -10",
            "research(heat_ray) or lane_distance(umbra, umbra) < 3 or random(0.3)",
            "not owned(umbra) and day > 10",
        ] {
            let s = campaign.split(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(s.text(), text);
        }
        assert!(campaign.check("fired(nobody) > 0").is_err());
        assert!(campaign.check("player_alive").is_err(), "a battle's question");
        assert_eq!(campaign.choices("relation", 0), ["consortium"]);
        for (query, _) in campaign.questions() {
            let s = Simple { any: false, terms: vec![campaign.term(query)] };
            assert_eq!(campaign.split(&s.text()), Some(s.clone()), "{}", s.text());
        }
    }

    #[test]
    fn renaming_changes_groups_and_leaves_questions() {
        assert_eq!(
            rename("cargo(cargo) > 1.5 and alive(cargo_2) or gone( Cargo )", "cargo", "hold"),
            "cargo(hold) > 1.5 and alive(cargo_2) or gone( hold )"
        );
        assert_eq!(rename("time > 2m and alive(m)", "m", "x"), "time > 2m and alive(x)");
    }
}
