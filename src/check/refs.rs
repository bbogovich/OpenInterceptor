//! # Names and files referred to anywhere in a pack
//!
//! The loader and [`super::run`] check the references they know by their key. This sweep looks
//! at every value of every pack file instead, so that a new key cannot slip through unchecked:
//! an `@key` must have a text, a file name must be a file of one of the packs, and
//! `play_cutscene(x)` must have its cutscene. It also finds definitions nothing mentions.

use super::{Finding, SourceFile, Sources};
use crate::content::Content;
use crate::formats::yaml::{Node, Value};
use std::collections::HashSet;

/// File names that are assets of a pack.
const ASSETS: [&str; 10] = [".png", ".tga", ".obj", ".mtl", ".wav", ".ogg", ".mp3", ".smk", ".mid", ".ois"];

/// Sections whose definitions are only of use if something names them.
const NAMED: [&str; 9] =
    ["beams", "missiles", "behaviours", "effects", "debris", "cockpits", "environments", "terrains", "voices"];

/// Calls `f` for every scalar under `node` with its key path and line.
fn scalars<'a>(node: &'a Node, path: &mut Vec<String>, f: &mut impl FnMut(&[String], &'a str, u32)) {
    match &node.value {
        Value::Map(m) => {
            for (k, v) in m {
                path.push(k.clone());
                scalars(v, path, f);
                path.pop();
            }
        }
        Value::Seq(s) => {
            for (k, v) in s.iter().enumerate() {
                path.push(k.to_string());
                scalars(v, path, f);
                path.pop();
            }
        }
        _ => {
            if let Some(text) = node.as_str() {
                f(path, text, node.line);
            }
        }
    }
}

/// The `@key`s written in a value: the whole of it, or inside an action's brackets.
fn keys(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices('@').filter_map(move |(at, _)| {
        // `a@b.example` in prose is no key.
        if at > 0 && !text[..at].ends_with(['(', ' ', '|', ',']) {
            return None;
        }
        let rest = &text[at + 1..];
        let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || "_.-".contains(c))).unwrap_or(rest.len());
        let key = rest[..end].trim_end_matches('.');
        key.contains('.').then_some(key)
    })
}

/// What an action such as `play_cutscene(intro)` names.
fn argument<'a>(text: &'a str, action: &str) -> Option<&'a str> {
    let inner = text.trim().strip_prefix(action)?.trim().strip_prefix('(')?.strip_suffix(')')?;
    Some(inner.trim())
}

/// Sweeps the files; `known` are the findings so far, so that nothing is said twice.
pub(super) fn sweep(content: &Content, sources: &Sources, known: &[Finding]) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let said = |what: &str| known.iter().any(|f| f.message.contains(what) || f.path.contains(what));
    let exists = |path: &str| content.packs.iter().any(|p| p.dir.join(path).is_file());
    for file in &sources.files {
        let SourceFile { pack, name, folder, doc } = file;
        scalars(doc, &mut Vec::new(), &mut |path, text, line| {
            let mut wrong = |message: String| {
                let place = match (*folder, path) {
                    ("scenarios" | "cutscenes", _) => {
                        let id = doc.get("id").and_then(Node::as_str).unwrap_or_default();
                        [&[folder.to_string(), id.to_string()], path].concat().join(".")
                    }
                    _ => path.join("."),
                };
                let mut f = Finding::error(&place, message);
                f.pack = content.packs[*pack].id.clone();
                (f.file, f.line) = (name.clone(), line);
                out.push(f);
            };
            // (`@news.X` stands for a whole article: `news.X.headline` and `news.X.text`.)
            let has = |k: &str| content.text.get(k).is_some() || content.text.get(&format!("{k}.headline")).is_some();
            for key in keys(text).filter(|k| !has(k) && !said(k)) {
                wrong(format!("missing key '@{key}'"));
            }
            // A value that is one file name. (`{n}` stands for a number filled in later.)
            let file_name = !text.contains([' ', ':', '{', '(', '*']) && text.contains('/');
            let lower = text.to_ascii_lowercase();
            if file_name && ASSETS.iter().any(|e| lower.ends_with(e)) && !exists(text) && !said(text) {
                wrong(format!("no pack has the file '{text}'"));
            }
            let cutscene = argument(text, "play_cutscene");
            if let Some(c) = cutscene.filter(|c| !content.cutscenes.iter().any(|x| x.id == *c)) {
                wrong(format!("no cutscene '{c}' (cutscenes/<id>.yaml)"));
            }
        });
    }
    out
}

/// Definitions whose id no value anywhere mentions, as hints. (What the engine picks by a
/// fixed name may be listed too, which is why these are hints and not warnings.)
pub(super) fn unused(content: &Content, sources: &Sources) -> Vec<Finding> {
    let mut words: HashSet<String> = HashSet::new();
    let mut add = |text: &str| {
        let parts = text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'));
        words.extend(parts.filter(|w| !w.is_empty()).map(str::to_ascii_lowercase));
    };
    for file in &sources.files {
        scalars(&file.doc, &mut Vec::new(), &mut |_, text, _| add(text));
        // (A map's keys can name things too: `sounds: {beam.blaster: …}`, `fit: {blaster: 1}`.)
        keys_of(&file.doc, 0, &mut add);
    }
    for p in &content.packs {
        for entry in std::fs::read_dir(p.dir.join("scripts")).into_iter().flatten().flatten() {
            add(&std::fs::read_to_string(entry.path()).unwrap_or_default());
        }
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for file in &sources.files {
        for section in NAMED {
            for (id, _) in file.doc.get(section).and_then(Node::as_map).unwrap_or(&[]) {
                let id = id.to_ascii_lowercase();
                if !words.contains(&id) && seen.insert((section, id.clone())) {
                    let place = format!("{section}.{id}");
                    out.push(Finding::at(super::Severity::Hint, &place, "nothing mentions it"));
                }
            }
        }
    }
    out
}

/// The keys of maps below the definitions themselves (`depth` 2 and more).
fn keys_of(node: &Node, depth: usize, add: &mut impl FnMut(&str)) {
    for (k, v) in node.as_map().unwrap_or(&[]) {
        if depth >= 2 {
            add(k);
        }
        keys_of(v, depth + 1, add);
    }
    for v in node.as_seq().unwrap_or(&[]) {
        keys_of(v, depth + 1, add);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_arguments_are_found_in_values() {
        let found: Vec<&str> = keys("message(@a.b) @c.d, x@e.f @nodot").collect();
        assert_eq!(found, ["a.b", "c.d"]);
        assert_eq!(argument("play_cutscene(intro)", "play_cutscene"), Some("intro"));
        assert_eq!(argument("mission(x)", "play_cutscene"), None);
    }
}
