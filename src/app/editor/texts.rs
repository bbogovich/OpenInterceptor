//! # The briefing and texts tab
//!
//! Name, order, briefing, debriefings and radio lines. A text is usually a key in the mod's
//! `text/<language>/` folder; which key, and whether a new one is needed, is decided by
//! [`Doc::set_text`].

use super::mission::{Item, Kind};
use crate::content::mission_edit::{Doc, Library};
use crate::formats::yaml::Node;

/// The results a mission can end with, which may each have a debriefing.
const RESULTS: [&str; 5] = ["win", "lose", "draw", "retreat", "killed"];

/// One text.
fn item(doc: &Doc, library: &Library, path: Vec<String>, label: String, help: &str, long: bool) -> Item {
    let parts: Vec<&str> = path.iter().map(String::as_str).collect();
    let text = doc.text(library, &parts);
    let note = match &text.key {
        Some(k) if text.words.is_empty() => format!("text key @{k}: no words"),
        Some(k) => format!("text key @{k}"),
        None if text.words.is_empty() => "not set".into(),
        None => "written in the mission".into(),
    };
    Item { label, shown: text.words, note, help: help.into(), kind: Kind::Text { path, long } }
}

pub(super) fn items(doc: &Doc, library: &Library) -> Vec<Item> {
    let at = |parts: &[&str]| parts.iter().map(|p| p.to_string()).collect::<Vec<_>>();
    let mut out = vec![
        item(doc, library, at(&["name"]), "Name".into(), "Shown in lists and on the launcher.", false),
        item(doc, library, at(&["orders"]), "Order".into(), "The primary objective in a few words.", false),
        item(
            doc,
            library,
            at(&["briefing"]),
            "Briefing".into(),
            "Read before the flight. {system}, {base}, {enemy} and {raid} are filled in for each battle.",
            true,
        ),
    ];
    for result in RESULTS {
        let help = "Read after a battle with this result. {system}, {base}, {corporation} and others are filled in.";
        out.push(item(doc, library, at(&["debrief", result]), format!("Debriefing: {result}"), help, true));
    }
    let chatter = doc.get(library, &["chatter"]);
    for (i, line) in chatter.as_ref().and_then(Node::as_seq).unwrap_or(&[]).iter().enumerate() {
        let when = line.get("when").and_then(Node::as_str).unwrap_or("?");
        let help = format!("A radio line, said when: {when}\n\nWhen it is said cannot be changed here yet.");
        let n = i.to_string();
        out.push(item(doc, library, at(&["chatter", &n, "line"]), format!("Radio line {}", i + 1), &help, true));
    }
    out
}
