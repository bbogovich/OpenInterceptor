//! # One thing the validator found
//!
//! A [`Finding`] says how bad something is, *what* it is about (a mission, a ship, …), *where*
//! inside it, and in which file. The command line prints it, `--json` writes it, and the
//! mission editor's *Check* page uses `kind`, `id` and `path` to take the modder to the place.
//!
//! Most problems are first noticed while the content is loaded, where they are plain sentences
//! such as `mypack/rules/r.yaml:5: ships.z.speeed: unknown key`. [`Finding::read`] takes such a
//! sentence apart, so the loader did not have to change.

use std::fmt;

/// How bad a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Something is broken: `--check` exits with status 1.
    Error,
    /// It loads and plays, but probably not as meant.
    Warning,
    /// Worth knowing (an unused definition); shown only with `--hints`.
    Hint,
}

impl Severity {
    /// The word used in the output.
    pub fn word(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Hint => "hint",
        }
    }
}

/// One finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// How bad it is.
    pub severity: Severity,
    /// What kind of thing it is about (`mission`, `ship`, `research`, …); empty when the
    /// message names no definition (a file that is not YAML).
    pub kind: String,
    /// The id of that thing.
    pub id: String,
    /// The keys inside it, such as `roles.a.class` (empty: the whole definition).
    pub path: String,
    /// The pack whose file it is (empty when unknown).
    pub pack: String,
    /// The file, as `<pack>/<folder>/<name>` (empty when unknown).
    pub file: String,
    /// The line in that file (0 when unknown).
    pub line: u32,
    /// What is wrong.
    pub message: String,
}

/// The top-level sections of pack files, with the word for one entry of each. A message's
/// first words are taken to name a place only if they start with one of these.
const SECTIONS: &[(&str, &str)] = &[
    ("missions", "mission"),
    ("ships", "ship"),
    ("objects", "ship"),
    ("factions", "faction"),
    ("beams", "beam"),
    ("missiles", "missile"),
    ("cockpits", "cockpit"),
    ("systems", "system"),
    ("behaviours", "behaviour"),
    ("modelsets", "model set"),
    ("debris", "debris set"),
    ("effects", "effect"),
    ("terrains", "terrain"),
    ("environments", "environment"),
    ("voices", "voice"),
    ("skins", "skin"),
    ("screens", "screen"),
    ("music", "music"),
    ("formations", "formation"),
    ("scenarios", "scenario"),
    ("cutscenes", "cutscene"),
    ("research", "research"),
    ("items", "item"),
    ("hulls", "hull"),
    ("base_modules", "base module"),
    ("base_types", "base type"),
    ("facility_types", "facility type"),
    ("recipes", "recipe"),
    ("raids", "raid"),
    ("events", "event"),
    ("arcs", "arc"),
    ("plans", "plan"),
    ("endings", "ending"),
    ("encyclopaedia", "encyclopaedia"),
    ("maps", "map"),
    ("star_classes", "star class"),
    ("goodies", "goodies"),
    ("incomes", "income"),
    ("expenses", "expense"),
    ("sounds", "sound"),
    // Sections without ids: the whole of the section is the thing.
    ("campaign", ""),
    ("campaign_end", ""),
    ("clock", ""),
    ("start", ""),
    ("flight", ""),
    ("console", ""),
    ("power", ""),
    ("damage", ""),
    ("orders", ""),
    ("logistics", ""),
    ("economy", ""),
    ("visitors", ""),
    ("colony_ships", ""),
    ("prisoners", ""),
    ("probes", ""),
    ("reports", ""),
    ("evaluations", ""),
    ("intelligence", ""),
    ("side_missions", ""),
    ("strategist", ""),
    ("relations", ""),
];

/// The word for one entry of a section (`""` for a section without ids), if `name` is one.
pub fn kind_of(section: &str) -> Option<&'static str> {
    SECTIONS.iter().find(|(s, _)| *s == section).map(|(_, k)| *k)
}

/// Whether `text` looks like a key path: no spaces, only the characters ids and indexes use.
fn is_path(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || "_.-[]".contains(c))
}

impl Finding {
    /// A finding about the place `place` (`missions.patrol.roles.a`), with no file yet.
    pub fn at(severity: Severity, place: &str, message: impl Into<String>) -> Finding {
        let mut f = Finding {
            severity,
            kind: String::new(),
            id: String::new(),
            path: String::new(),
            pack: String::new(),
            file: String::new(),
            line: 0,
            message: message.into(),
        };
        f.set_place(place);
        f
    }

    /// An error about `place`.
    pub fn error(place: &str, message: impl Into<String>) -> Finding {
        Finding::at(Severity::Error, place, message)
    }

    /// A warning about `place`.
    pub fn warning(place: &str, message: impl Into<String>) -> Finding {
        Finding::at(Severity::Warning, place, message)
    }

    /// Splits a dotted place into kind, id and path.
    fn set_place(&mut self, place: &str) {
        // `evaluations[2].do`: the section's name ends at the first `.` or `[`.
        let end = place.find(['.', '[']).unwrap_or(place.len());
        let (section, rest) = place.split_at(end);
        match kind_of(section) {
            Some("") => {
                self.kind = section.to_string();
                self.path = rest.trim_start_matches('.').to_string();
            }
            Some(kind) => {
                self.kind = kind.to_string();
                let rest = rest.trim_start_matches('.');
                let (id, path) = rest.split_once('.').unwrap_or((rest, ""));
                self.id = id.to_string();
                self.path = path.to_string();
            }
            None => self.path = place.to_string(),
        }
    }

    /// The dotted place as written in messages (`ships.x.speed`).
    pub fn place(&self) -> String {
        let section = SECTIONS.iter().find(|(_, k)| !self.kind.is_empty() && *k == self.kind).map(|(s, _)| *s);
        let head = match section {
            Some(s) => s,
            None => self.kind.as_str(),
        };
        // (`objects` and `ships` share a kind; the first of the two is written.)
        [head, &self.id, &self.path].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(".")
    }

    /// Reads a message of the loader: `file:line: place: what`, any part but `what` optional.
    pub fn read(severity: Severity, text: &str) -> Finding {
        let mut rest = text.trim();
        let (mut file, mut line) = (String::new(), 0);
        if let Some((head, tail)) = rest.split_once(": ") {
            let (name, number) = head.rsplit_once(':').unwrap_or((head, ""));
            if name.contains('/') && !name.contains(' ') {
                (file, line, rest) = (name.to_string(), number.parse().unwrap_or(0), tail);
            }
        }
        let mut place = String::new();
        let mut message = rest.to_string();
        if let Some(inner) = rest.strip_prefix("text: ") {
            // `text: missing key '@k' (missions.x.name)`: the place is in the brackets.
            if let Some((what, at)) = inner.strip_suffix(')').and_then(|t| t.rsplit_once(" (")) {
                // A script's text: `events.x: scripts/a.ois:f`.
                place = at.split(':').next().unwrap_or(at).to_string();
                message = what.to_string();
            }
        } else if let Some((head, tail)) = rest.split_once(": ") {
            // `missions.x (random.group[1]): …`: which of the forms it is goes to the message.
            let (bare, form) = head.split_once(" (").map_or((head, ""), |(a, b)| (a, b));
            let section = bare.split(['.', '[']).next().unwrap_or("");
            if is_path(bare) && kind_of(section).is_some() {
                place = bare.to_string();
                message = tail.to_string();
                // `missions.x: roles.a.class: …`: the reader's own path inside it.
                if let Some((inner, what)) = tail.split_once(": ") {
                    if is_path(inner) {
                        place = format!("{place}.{inner}");
                        message = what.to_string();
                    }
                }
                if !form.is_empty() {
                    message = format!("{message} (in {form}");
                }
            }
        }
        let mut f = Finding::at(severity, &place, message);
        f.pack = file.split('/').next().unwrap_or("").to_string();
        (f.file, f.line) = (file, line);
        f
    }

    /// The finding as a JSON object.
    pub fn json(&self) -> String {
        format!(
            "{{\"severity\":{},\"kind\":{},\"id\":{},\"path\":{},\"pack\":{},\"file\":{},\"line\":{},\"message\":{}}}",
            quote(self.severity.word()),
            quote(&self.kind),
            quote(&self.id),
            quote(&self.path),
            quote(&self.pack),
            quote(&self.file),
            self.line,
            quote(&self.message)
        )
    }
}

/// `file:line: place: message`, leaving out what is not known.
impl fmt::Display for Finding {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.file.is_empty() {
            match self.line {
                0 => write!(out, "{}: ", self.file)?,
                n => write!(out, "{}:{n}: ", self.file)?,
            }
        }
        let place = self.place();
        if !place.is_empty() {
            write!(out, "{place}: ")?;
        }
        out.write_str(&self.message)
    }
}

/// A JSON string, quoted and escaped.
pub fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loader_messages_are_taken_apart() {
        let f = Finding::read(Severity::Error, "bad/rules/r.yaml:5: ships.z.speeed: unknown key");
        assert_eq!((f.kind.as_str(), f.id.as_str(), f.path.as_str()), ("ship", "z", "speeed"));
        assert_eq!((f.pack.as_str(), f.file.as_str(), f.line), ("bad", "bad/rules/r.yaml", 5));
        assert_eq!(f.to_string(), "bad/rules/r.yaml:5: ships.z.speeed: unknown key");

        let text = "m/missions/a.yaml:3: missions.x (random.g[1]): roles.a.class: unknown class 'y'";
        let f = Finding::read(Severity::Error, text);
        assert_eq!((f.kind.as_str(), f.id.as_str(), f.path.as_str()), ("mission", "x", "roles.a.class"));
        assert_eq!(f.message, "unknown class 'y' (in random.g[1])");

        let f = Finding::read(Severity::Error, "text: missing key '@a.b' (missions.x.debrief.win)");
        assert_eq!((f.id.as_str(), f.path.as_str()), ("x", "debrief.win"));
        assert_eq!(f.message, "missing key '@a.b'");

        let f = Finding::read(Severity::Warning, "pack 'interceptor' skipped: it needs the data");
        assert_eq!((f.kind.as_str(), f.file.as_str()), ("", ""));
        assert_eq!(f.to_string(), "pack 'interceptor' skipped: it needs the data");

        let f = Finding::read(Severity::Error, "bad/scenarios/t.yaml:2: unbalanced brackets");
        assert_eq!((f.line, f.message.as_str()), (2, "unbalanced brackets"));
    }

    #[test]
    fn json_escapes_quotes_and_control_characters() {
        assert_eq!(quote("a \"b\" \\ \n\u{1}"), "\"a \\\"b\\\" \\\\ \\n\\u0001\"");
        let j = Finding::error("missions.x.roles", "no").json();
        assert!(j.contains("\"kind\":\"mission\",\"id\":\"x\",\"path\":\"roles\""), "{j}");
    }
}
