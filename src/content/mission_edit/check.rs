//! # What does not fit
//!
//! The one place where the editor asks what is wrong with a mission. [`check`] takes what the
//! mod files' schema says of the mission ([`Doc::problems`]) and what the validator
//! (`crate::check`) says of the content loaded with the mission as it stands, and gives each
//! complaint the place in the mission it is about, so that the Check page can open it
//! ([`target`]).
//!
//! It writes no rules of its own. The validator sets up battles, so it belongs to a higher
//! layer than this one; the page therefore hands it in as a function ([`Validator`]).

use super::*;
use crate::content::{Content, ContentConfig};

/// How bad a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// The game leaves the mission out.
    Fault,
    /// Flies, but probably not as meant.
    Warning,
    Note,
}

impl Severity {
    /// The word the page shows.
    pub fn word(self) -> &'static str {
        match self {
            Severity::Fault => "fault",
            Severity::Warning => "warning",
            Severity::Note => "note",
        }
    }
}

/// One thing that does not fit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub severity: Severity,
    /// The keys from the mission down (`["roles", "wing", "class"]`); empty: the mission as a
    /// whole.
    pub path: Vec<String>,
    pub message: String,
}

/// Checks one mission, by its id, in loaded content.
pub type Validator<'a> = &'a dyn Fn(&Content, &str) -> Vec<Finding>;

/// The keys of a path as the validator writes it: `waves[2].when` as `["waves", "2", "when"]`.
pub fn keys(path: &str) -> Vec<String> {
    path.split(['.', '[', ']']).filter(|p| !p.is_empty()).map(str::to_string).collect()
}

/// The page, and the thing on it, that a finding is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Map,
    Group(String),
    Orders(String),
    /// A wave by its place in the list.
    Wave(usize),
    /// How the mission ends, its side objectives and what they bring.
    Goals,
    /// The briefing and the other texts; the path of the one meant.
    Text(Vec<String>),
    /// A field or another part, by its key.
    Key(String),
    /// Nothing to go to.
    Mission,
}

/// The keys of a mission a message may begin with.
const PARTS: [&str; 40] = [
    "name",
    "briefing",
    "briefing_names",
    "orders",
    "debrief",
    "debrief_names",
    "chatter",
    "roles",
    "waves",
    "objects",
    "jump_points",
    "hazards",
    "player",
    "environment",
    "objectives",
    "timer",
    "outcomes",
    "passenger",
    "boarding",
    "jump",
    "needs",
    "cargo",
    "guards",
    "flagship",
    "secondary",
    "tertiary",
    "sun",
    "order",
    "seed",
    "random",
    "inherit",
    "variants",
    "ambushed",
    "jump_only",
    "recovers_all",
    "offer",
    "hostile",
    "friendly",
    "debrief_if",
    "cutscene",
];

/// `waves[2].when` as `["waves", "2", "when"]`, if that is what it is.
fn key_path(text: &str) -> Option<Vec<String>> {
    if text.is_empty() || text.contains(char::is_whitespace) {
        return None;
    }
    let parts = keys(text);
    parts.first().is_some_and(|p| PARTS.contains(&p.as_str())).then_some(parts)
}

/// Splits `roles.a.class: unknown class 'x'` into the path and the rest.
fn split(message: &str) -> (Vec<String>, &str) {
    match message.split_once(": ").and_then(|(head, rest)| Some((key_path(head)?, rest))) {
        Some(found) => found,
        None => (Vec::new(), message),
    }
}

/// What a message of the loader says about mission `id`: the path and the words. `None` if it
/// is about something else.
fn parse(id: &str, message: &str) -> Option<(Vec<String>, String)> {
    let named = format!("missions.{id}");
    let after = message.match_indices(&named).find_map(|(at, _)| {
        let after = &message[at + named.len()..];
        (!after.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '-')).then_some(after)
    })?;
    // `missions.id.roles.a.turns: …` names the key in the same breath.
    if let Some(rest) = after.strip_prefix('.') {
        let (path, words) = split(rest);
        return Some((path, words.to_string()));
    }
    // `missions.id (random.g[1]): …` says which of its forms.
    let (form, rest) = match after.strip_prefix(' ').and_then(|a| a.split_once("): ")) {
        Some((form, rest)) => (format!(" {form})"), rest),
        None => (String::new(), after.trim_start_matches([':', ' '])),
    };
    let (path, words) = split(rest);
    Some((path, format!("{words}{form}")))
}

/// What the schema says of the mission (`problems`) and the validator's findings (`full`), the
/// worst first and none twice.
fn findings(id: &str, problems: &[String], full: Vec<Finding>) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let schema = problems.iter().filter_map(|message| {
        let (path, message) = parse(id, message)?;
        Some(Finding { severity: Severity::Fault, path, message })
    });
    for f in schema.chain(full) {
        if !out.iter().any(|x| x.path == f.path && x.message == f.message) {
            out.push(f);
        }
    }
    out.sort_by_key(|f| f.severity); // (a stable sort: equals keep their order)
    out
}

/// Checks the mission as it stands in the editor. `config`: how the game would load the
/// content with this mod, or why it cannot.
pub fn check(
    library: &Library,
    doc: &Doc,
    config: Result<ContentConfig, String>,
    validator: Validator,
) -> Vec<Finding> {
    let problems = doc.problems();
    let loaded = config.and_then(|mut config| {
        config.overlay = doc.files(library)?;
        Content::load(&config)
    });
    match loaded {
        Ok(content) => findings(&doc.id, &problems, validator(&content, &doc.id)),
        Err(e) => {
            let mut out = findings(&doc.id, &problems, Vec::new());
            let message = format!("the game could not be asked: {e}");
            out.push(Finding { severity: Severity::Warning, path: Vec::new(), message });
            out
        }
    }
}

/// Where a path of a finding leads.
pub fn target(path: &[String]) -> Target {
    let part = |k: usize| path.get(k).map(String::as_str);
    match part(0) {
        Some("roles") => match (part(1), part(2)) {
            (Some(role), Some("orders" | "goal" | "escort" | "behaviour" | "change" | "path")) => {
                Target::Orders(role.to_string())
            }
            (Some(role), _) => Target::Group(role.to_string()),
            _ => Target::Map,
        },
        Some("waves") => part(1).and_then(|k| k.parse().ok()).map_or(Target::Wave(0), Target::Wave),
        Some("objects" | "jump_points" | "hazards") => Target::Map,
        Some("objectives" | "timer" | "outcomes" | "secondary" | "tertiary") => Target::Goals,
        Some("name" | "briefing" | "orders" | "debrief" | "chatter") => Target::Text(path.to_vec()),
        Some(key) => Target::Key(if key == "player" { path.join(".") } else { key.to_string() }),
        None => Target::Mission,
    }
}

/// The place in words: `Groups, wing`, `Waves, 3`.
pub fn place(path: &[String]) -> String {
    let rest = |from: usize| path.get(from..).map_or(String::new(), |p| p.join("."));
    let with = |page: &str, tail: String| if tail.is_empty() { page.to_string() } else { format!("{page}, {tail}") };
    match target(path) {
        Target::Map => with("Map", rest(0)),
        Target::Group(role) => with("Groups", [role, rest(2)].join(" ").trim().to_string()),
        Target::Orders(role) => with("Orders", role),
        Target::Wave(k) => with("Waves", with(&(k + 1).to_string(), rest(2))),
        Target::Goals => with("Goals", rest(0)),
        Target::Text(_) => with("Texts", rest(0)),
        Target::Key(key) => with("Fields", key),
        Target::Mission => "the mission".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(text: &str) -> Vec<String> {
        text.split('.').map(str::to_string).collect()
    }

    #[test]
    fn what_the_schema_says_gets_its_place_and_other_missions_are_left_out() {
        let schema = [
            "m/missions/a.yaml: missions.raid: roles.wing.class: unknown class 'x'",
            "missions.raid.roles.wing.turns: unknown faction 'y'",
            "m/missions/a.yaml: missions.raid (random.where[1]): waves[2].when: unknown name 'z'",
            "m/missions/a.yaml: missions.raid: a mission needs roles: {…}",
            "missions.raid_2: roles.wing.class: not ours",
            "m/missions/a.yaml: missions.raid: roles.wing.class: unknown class 'x'",
        ]
        .map(String::from);
        // The validator reads the same file, so it may say the same; its warnings come last.
        let of = |severity, path: &str, message: &str| Finding { severity, path: keys(path), message: message.into() };
        let full = vec![
            of(Severity::Warning, "waves[0].when", "this wave can never come"),
            of(Severity::Fault, "order", "not a number"),
            of(Severity::Fault, "roles.wing.class", "unknown class 'x'"),
        ];
        let found = findings("raid", &schema, full);
        let places: Vec<String> = found.iter().map(|f| place(&f.path)).collect();
        assert_eq!(
            places,
            [
                "Groups, wing class",
                "Groups, wing turns",
                "Waves, 3, when",
                "the mission",
                "Fields, order",
                "Waves, 1, when"
            ]
        );
        assert_eq!(found[2].message, "unknown name 'z' (random.where[1])");
        assert_eq!(found[3].message, "a mission needs roles: {…}");
    }

    #[test]
    fn a_path_leads_to_its_page() {
        assert_eq!(target(&path("roles.wing.orders")), Target::Orders("wing".into()));
        assert_eq!(target(&path("roles.wing.count")), Target::Group("wing".into()));
        assert_eq!(target(&path("waves.1.count")), Target::Wave(1));
        assert_eq!(target(&path("jump_points.0")), Target::Map);
        assert_eq!(target(&path("debrief.win")), Target::Text(path("debrief.win")));
        assert_eq!(target(&path("player.class")), Target::Key("player.class".into()));
        assert_eq!(target(&path("secondary.nobody_lost.reward")), Target::Goals);
        assert_eq!(target(&[]), Target::Mission);
    }
}
