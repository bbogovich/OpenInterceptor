//! # Writing YAML, and changing a file without losing what a person wrote
//!
//! The reader ([`super::yaml`]) keeps a file's values and forgets its comments and layout.
//! The mission editor must not: modders write their missions by hand too. So there are two
//! ways to write:
//!
//! - [`write()`] writes a tree afresh, in the style of the campaigns' own files: short lists and
//!   maps on one line (`player: {class: choose}`), longer ones in indented blocks;
//! - [`rewrite`] takes the file's old text and the new tree and changes **only what differs**.
//!   An entry whose value is the same is copied line for line, comments and all; an entry that
//!   changed keeps the comments above it, and only what is inside the changed part is written
//!   afresh.
//!
//! Both promise the same thing: what they write reads back as the tree they were given, with
//! the same texts and the same quoting ([`same`]). `rewrite` checks this itself and fails
//! rather than writing something else.
//!
//! The older [`Node::to_yaml`] stays as it is for saved games and settings, which have no
//! comments to keep.

use super::yaml::{self, Node, Value};

/// A line no longer than this may hold a whole list or map.
const WIDTH: usize = 110;

/// Whether two trees say the same: line numbers are not compared, but quoting is, for
/// `"yes"` is a text and `yes` may be a yes.
pub fn same(a: &Node, b: &Node) -> bool {
    match (&a.value, &b.value) {
        (Value::Null, Value::Null) => true,
        (Value::Scalar { text: a, quoted: qa }, Value::Scalar { text: b, quoted: qb }) => a == b && qa == qb,
        (Value::Seq(a), Value::Seq(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Value::Map(a), Value::Map(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|((ka, va), (kb, vb))| ka == kb && same(va, vb))
        }
        _ => false,
    }
}

// --- Scalars and keys ----------------------------------------------------------------------

/// `text` between double quotes, with escapes. `key`: a quote is written `\u0022`, because
/// the reader looks for a key's closing quote.
fn quoted(text: &str, key: bool) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' if key => out.push_str("\\u0022"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Whether `text` can stand without quotes. Rather than a list of rules that must agree with
/// the reader, the reader is asked: the text is put where it would stand, and must come back.
fn plain(text: &str, flow: bool) -> bool {
    if text.is_empty() || text.trim() != text || text.chars().any(char::is_control) {
        return false;
    }
    let is =
        |n: Option<&Node>| matches!(n.map(|n| &n.value), Some(Value::Scalar { text: t, quoted: false }) if t == text);
    let probe = |document: String, find: &dyn Fn(&Node) -> bool| yaml::parse(&document).is_ok_and(|d| find(&d));
    if flow {
        probe(format!("k: [{text}, 1]\nz: 1\n"), &|d| {
            let items = d.get("k").and_then(Node::as_seq);
            items.is_some_and(|s| s.len() == 2 && is(s.first()))
        }) && probe(format!("k: {{a: {text}, z: 1}}\n"), &|d| {
            let map = d.get("k").filter(|m| m.as_map().is_some_and(|m| m.len() == 2));
            is(map.and_then(|m| m.get("a")))
        })
    } else {
        probe(format!("k: {text}\nz: 1\n"), &|d| is(d.get("k")) && d.get("z").is_some())
            && probe(format!("- {text}\n- 1\n"), &|d| d.as_seq().is_some_and(|s| s.len() == 2 && is(s.first())))
    }
}

/// A key as it is written before its colon.
fn key_text(key: &str) -> String {
    let found = |d: &Node| d.as_map().is_some_and(|m| m.len() == 1 && m[0].0 == key);
    let fine = !key.is_empty()
        && !key.starts_with(['"', '\'', '-'])
        && !key.chars().any(char::is_control)
        && yaml::parse(&format!("{key}: 1\n")).is_ok_and(|d| found(&d))
        && yaml::parse(&format!("x: {{{key}: 1}}\n")).is_ok_and(|d| d.get("x").is_some_and(found));
    if fine {
        key.to_string()
    } else {
        quoted(key, true)
    }
}

/// A scalar on a line of its own (`key: …`, `- …`).
fn scalar_text(value: &Value) -> String {
    match value {
        Value::Scalar { text, quoted: false } if plain(text, false) => text.clone(),
        Value::Scalar { text, .. } => quoted(text, false),
        _ => "~".into(),
    }
}

/// A value on one line, inside brackets. `None` when that would change its quoting (a plain
/// text with a comma in it, say): it then goes into a block.
fn flow(node: &Node) -> Option<String> {
    Some(match &node.value {
        Value::Null => "~".into(),
        Value::Scalar { text, quoted: false } => plain(text, true).then(|| text.clone())?,
        Value::Scalar { text, .. } => quoted(text, false),
        Value::Seq(items) => format!("[{}]", items.iter().map(flow).collect::<Option<Vec<_>>>()?.join(", ")),
        Value::Map(entries) => {
            let parts = entries.iter().map(|(k, v)| Some(format!("{}: {}", key_text(k), flow(v)?)));
            format!("{{{}}}", parts.collect::<Option<Vec<_>>>()?.join(", "))
        }
    })
}

// --- Writing afresh ------------------------------------------------------------------------

/// Whether a collection should be on one line when written afresh, `depth` keys down.
fn wants_one_line(node: &Node, depth: usize) -> bool {
    match &node.value {
        Value::Seq(items) => items.iter().all(|i| !matches!(i.value, Value::Map(_) | Value::Seq(_))),
        // Sections and their definitions are always blocks; a map of conditions
        // (objectives) reads better as one too.
        Value::Map(entries) => {
            let short = |v: &Node| matches!(v.value, Value::Scalar { quoted: false, .. } | Value::Null);
            depth > 2 || depth == 2 && entries.iter().all(|(_, v)| short(v))
        }
        _ => true,
    }
}

/// Writes `key: value` at `indent`. `keep_line`: it was on one line before and stays so.
fn entry(out: &mut Vec<String>, indent: usize, key: &str, value: &Node, depth: usize, keep_line: bool) {
    let head = format!("{}{}:", " ".repeat(indent), key_text(key));
    let empty =
        matches!(&value.value, Value::Seq(s) if s.is_empty()) || matches!(&value.value, Value::Map(m) if m.is_empty());
    match &value.value {
        Value::Seq(_) | Value::Map(_) => {
            let line = flow(value).map(|f| format!("{head} {f}"));
            match line {
                Some(l) if empty || keep_line || wants_one_line(value, depth) && l.chars().count() <= WIDTH => {
                    out.push(l);
                }
                _ => {
                    out.push(head);
                    block(out, indent + 2, value, depth + 1);
                }
            }
        }
        v => out.push(format!("{head} {}", scalar_text(v))),
    }
}

/// Writes one item of a list at `indent`.
fn item(out: &mut Vec<String>, indent: usize, value: &Node, depth: usize, keep_line: bool) {
    let pad = " ".repeat(indent);
    match &value.value {
        Value::Seq(_) | Value::Map(_) => {
            let empty = matches!(&value.value, Value::Seq(s) if s.is_empty())
                || matches!(&value.value, Value::Map(m) if m.is_empty());
            match flow(value).map(|f| format!("{pad}- {f}")) {
                Some(l) if empty || keep_line || l.chars().count() <= WIDTH => out.push(l),
                _ => {
                    // The block, with the dash in place of its first two spaces.
                    let at = out.len();
                    block(out, indent + 2, value, depth + 1);
                    dash(&mut out[at..], indent);
                }
            }
        }
        v => out.push(format!("{pad}- {}", scalar_text(v))),
    }
}

/// Writes the entries or items of a collection, each at `indent`.
fn block(out: &mut Vec<String>, indent: usize, node: &Node, depth: usize) {
    match &node.value {
        Value::Map(entries) => entries.iter().for_each(|(k, v)| entry(out, indent, k, v, depth, false)),
        Value::Seq(items) => items.iter().for_each(|v| item(out, indent, v, depth, false)),
        v => out.push(format!("{}{}", " ".repeat(indent), scalar_text(v))),
    }
}

/// Puts a list's dash at `indent` into the first line that is not a comment.
fn dash(lines: &mut [String], indent: usize) {
    let content = |l: &String| !l.trim().is_empty() && !l.trim_start().starts_with('#');
    if let Some(l) = lines.iter_mut().find(|l| content(l)) {
        if l.get(indent..indent + 2) == Some("  ") {
            l.replace_range(indent..indent + 2, "- ");
        }
    }
}

/// A tree written afresh.
pub fn write(doc: &Node) -> String {
    let mut out = Vec::new();
    match &doc.value {
        Value::Map(m) if m.is_empty() => out.push("{}".into()),
        Value::Seq(s) if s.is_empty() => out.push("[]".into()),
        _ => block(&mut out, 0, doc, 0),
    }
    out.join("\n") + "\n"
}

// --- Changing a file -----------------------------------------------------------------------

/// What one line of a file is.
#[derive(Clone, Copy, PartialEq)]
enum Line {
    /// Empty, or a comment at this indentation.
    Aside(usize),
    /// Starts a value or key at this indentation.
    Content(usize),
    /// Belongs to the line above: inside brackets, or the text of a `|` block.
    Rest,
}

/// Sorts the lines as the reader does.
fn kinds(lines: &[&str]) -> Vec<Line> {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let mut out = Vec::with_capacity(lines.len());
    let (mut depth, mut text_below) = (0, None);
    for (i, l) in lines.iter().enumerate() {
        // (An empty line is part of a text only if the text goes on after it.)
        let more = |base| {
            let next = lines[i..].iter().find(|n| !n.trim().is_empty());
            next.is_some_and(|n| indent(n) > base)
        };
        if text_below.is_some_and(more) {
            out.push(Line::Rest);
            continue;
        }
        text_below = None;
        let content = yaml::strip_comment(l).trim();
        if depth > 0 {
            out.push(Line::Rest);
        } else if content.is_empty() {
            out.push(Line::Aside(indent(l)));
            continue;
        } else {
            out.push(Line::Content(indent(l)));
        }
        depth += yaml::bracket_depth(content);
        if depth <= 0 && yaml::block_scalar_head(content) {
            text_below = Some(indent(l));
        }
    }
    out
}

/// One entry of a map, or item of a list, as its file has it.
struct Chunk<'a> {
    /// The comments and empty lines above it.
    lead: &'a [&'a str],
    /// Its own lines.
    body: &'a [&'a str],
}

fn is_dash(line: &str) -> bool {
    let t = yaml::strip_comment(line).trim();
    t == "-" || t.starts_with("- ")
}

/// Cuts a block into its entries (`list`: items) at `indent`, and what follows the last.
fn chunks<'a>(lines: &'a [&'a str], indent: usize, list: bool) -> (Vec<Chunk<'a>>, &'a [&'a str]) {
    let kinds = kinds(lines);
    let starts: Vec<usize> =
        (0..lines.len()).filter(|&i| kinds[i] == Line::Content(indent) && is_dash(lines[i]) == list).collect();
    // Where the comments above line `i` begin: they go with what follows them.
    let lead = |i: usize| {
        let mut k = i;
        while k > 0 && matches!(kinds[k - 1], Line::Aside(at) if at <= indent || lines[k - 1].trim().is_empty()) {
            k -= 1;
        }
        k
    };
    let tail = lead(lines.len());
    let mut out = Vec::new();
    for (n, &at) in starts.iter().enumerate() {
        let end = starts.get(n + 1).map_or(tail, |&next| lead(next));
        out.push(Chunk { lead: &lines[lead(at)..at], body: &lines[at..end.max(at + 1)] });
    }
    (out, &lines[tail.max(starts.last().map_or(0, |s| s + 1))..])
}

fn own(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| l.to_string()).collect()
}

/// The indentation of the first line of a block that holds something.
fn first_indent(lines: &[&str]) -> Option<usize> {
    kinds(lines).iter().find_map(|k| match k {
        Line::Content(at) => Some(*at),
        _ => None,
    })
}

/// The key of the line that starts an entry, and what stands after its colon.
fn key_of(line: &str) -> Option<(String, String)> {
    yaml::split_key(yaml::strip_comment(line).trim(), 0).ok().flatten()
}

/// A block mapping with its changes. `None` when the text cannot be followed; the caller
/// then writes the whole value afresh.
fn patch_map(lines: &[&str], indent: usize, old: &Node, new: &Node, depth: usize) -> Option<Vec<String>> {
    let (old_entries, new_entries) = (old.as_map()?, new.as_map()?);
    let (found, tail) = chunks(lines, indent, false);
    let keys: Vec<String> = found.iter().map(|c| key_of(c.body[0]).map(|(k, _)| k)).collect::<Option<_>>()?;
    if !keys.iter().map(String::as_str).eq(old_entries.iter().map(|(k, _)| k.as_str())) {
        return None;
    }
    // What stands above the first entry, up to the last empty line, heads the block and
    // stays even if that entry goes.
    let first_lead = found.first().map_or(&[][..], |c| c.lead);
    let split = first_lead.iter().rposition(|l| l.trim().is_empty()).map_or(0, |i| i + 1);
    let mut out = own(&first_lead[..split]);
    // Whether entries are set apart by empty lines.
    let started = out.len();
    let apart = found.len() > 1 && found.iter().skip(1).all(|c| c.lead.iter().any(|l| l.trim().is_empty()));
    for (n, (key, value)) in new_entries.iter().enumerate() {
        match keys.iter().position(|k| k == key) {
            Some(i) => {
                let mut lead = if i == 0 { &found[i].lead[split..] } else { found[i].lead };
                // (What is now first needs no empty line above it.)
                if out.len() == started {
                    let blank = lead.iter().take_while(|l| l.trim().is_empty()).count();
                    lead = &lead[blank..];
                }
                out.extend(own(lead));
                if same(&old_entries[i].1, value) {
                    out.extend(own(found[i].body));
                } else {
                    out.extend(patch_entry(found[i].body, indent, key, &old_entries[i].1, value, depth));
                }
            }
            None => {
                if apart && n > 0 {
                    out.push(String::new());
                }
                entry(&mut out, indent, key, value, depth, false);
            }
        }
    }
    out.extend(own(tail));
    Some(out)
}

/// One entry whose value changed.
fn patch_entry(body: &[&str], indent: usize, key: &str, old: &Node, new: &Node, depth: usize) -> Vec<String> {
    let inline = key_of(body[0]).map(|(_, rest)| rest).unwrap_or_default();
    let rest = &body[1..];
    if inline.is_empty() {
        if let Some(child) = first_indent(rest) {
            let patched = match (&old.value, &new.value) {
                (Value::Map(_), Value::Map(m)) if !m.is_empty() => patch_map(rest, child, old, new, depth + 1),
                (Value::Seq(_), Value::Seq(s)) if !s.is_empty() => patch_list(rest, child, old, new, depth + 1),
                _ => None,
            };
            if let Some(patched) = patched {
                let mut out = vec![body[0].to_string()];
                out.extend(patched);
                return out;
            }
        }
    }
    let mut out = Vec::new();
    let was_one_line = inline.starts_with(['{', '[']);
    entry(&mut out, indent, key, new, depth, was_one_line);
    // A comment at the end of the line stays with it.
    let comment = &body[0][yaml::strip_comment(body[0]).len()..];
    if body.len() == 1 && !comment.is_empty() && out.len() == 1 {
        let gap = &body[0][body[0][..body[0].len() - comment.len()].trim_end().len()..body[0].len() - comment.len()];
        out[0] = format!("{}{gap}{comment}", out[0]);
    }
    out
}

/// A block list with its changes: items that are still there are copied, a changed item
/// keeps the comments above it.
fn patch_list(lines: &[&str], indent: usize, old: &Node, new: &Node, depth: usize) -> Option<Vec<String>> {
    let (old_items, new_items) = (old.as_seq()?, new.as_seq()?);
    let (found, tail) = chunks(lines, indent, true);
    if found.len() != old_items.len() {
        return None;
    }
    // Which old item each new one is: first those that did not change.
    let mut used = vec![false; old_items.len()];
    let mut from: Vec<Option<usize>> = new_items
        .iter()
        .map(|v| {
            let i = (0..old_items.len()).find(|&i| !used[i] && same(&old_items[i], v))?;
            used[i] = true;
            Some(i)
        })
        .collect();
    // Then, what changed in place.
    for (n, f) in from.iter_mut().enumerate() {
        if f.is_none() && used.get(n) == Some(&false) {
            (*f, used[n]) = (Some(n), true);
        }
    }
    let mut out = Vec::new();
    for (value, f) in new_items.iter().zip(from) {
        let Some(i) = f else {
            item(&mut out, indent, value, depth, false);
            continue;
        };
        out.extend(own(found[i].lead));
        let body = found[i].body;
        if same(&old_items[i], value) {
            out.extend(own(body));
            continue;
        }
        let after = yaml::strip_comment(body[0]).trim().trim_start_matches('-').trim_start();
        let one_line = after.starts_with(['{', '[']);
        if !one_line && value.as_map().is_some_and(|m| !m.is_empty()) && key_of(after).is_some() {
            // The item is a map in a block: without its dash it is patched like any other.
            let mut first = body[0].to_string();
            first.replace_range(indent..indent + 1, " ");
            let mut plain: Vec<&str> = vec![&first];
            plain.extend(&body[1..]);
            let child = first_indent(&plain)?;
            let mut patched = patch_map(&plain, child, &old_items[i], value, depth + 1)?;
            dash(&mut patched, indent);
            out.extend(patched);
        } else {
            let at = out.len();
            item(&mut out, indent, value, depth, one_line);
            // A comment at the end of a one-line item stays with it.
            let comment = &body[0][yaml::strip_comment(body[0]).len()..];
            if one_line && body.len() == 1 && !comment.is_empty() && out.len() == at + 1 {
                let before = &body[0][..body[0].len() - comment.len()];
                let gap = &before[before.trim_end().len()..];
                out[at] = format!("{}{gap}{comment}", out[at]);
            }
        }
    }
    out.extend(own(tail));
    Some(out)
}

/// The text of a file whose tree is now `doc`, keeping what was not changed (see the module
/// docs). Fails when the old text does not read, or if the result would not read back as
/// `doc` (nothing should be written then).
pub fn rewrite(original: &str, doc: &Node) -> Result<String, String> {
    let old = yaml::parse(original).map_err(|e| e.to_string())?;
    if same(&old, doc) {
        return Ok(original.to_string());
    }
    let lines: Vec<&str> = original.lines().map(|l| l.trim_end_matches('\r')).collect();
    let patched = first_indent(&lines).and_then(|indent| patch_map(&lines, indent, &old, doc, 0));
    let mut text = match patched {
        Some(p) => p.join("\n") + "\n",
        None => {
            // Not a block mapping: only the comments at the head can be kept.
            let head: String = lines
                .iter()
                .take_while(|l| l.trim().is_empty() || l.starts_with('#'))
                .map(|l| format!("{l}\n"))
                .collect();
            head + &write(doc)
        }
    };
    if original.contains("\r\n") {
        text = text.replace('\n', "\r\n");
    }
    let again = yaml::parse(&text).map_err(|e| format!("the new text does not read: {e}"))?;
    if same(&again, doc) {
        Ok(text)
    } else {
        Err("the file's layout cannot be kept; nothing was changed".into())
    }
}

/// `original` with one key given another name, its value and comments as they were. `path`
/// leads to the key (`["missions", "old"]`). `None` if it is not a key of a block there.
pub fn rename_key(original: &str, path: &[&str], new: &str) -> Option<String> {
    let lines: Vec<&str> = original.lines().map(|l| l.trim_end_matches('\r')).collect();
    let mut block: &[&str] = &lines;
    let mut at = None;
    for key in path {
        let (found, _) = chunks(block, first_indent(block)?, false);
        let c = found.iter().find(|c| key_of(c.body[0]).is_some_and(|(k, _)| k == *key))?;
        // (`body` borrows from `lines`, so its place in the file is the difference of the
        // two slices' starts.)
        at = Some(lines.iter().position(|l| std::ptr::eq(l.as_ptr(), c.body[0].as_ptr()))?);
        block = &c.body[1..];
    }
    let (at, old) = (at?, path.last()?);
    let line = lines[at];
    let start = line.len() - line.trim_start().len();
    // The colon that ends the key: the first after it (a quoted key may hold colons).
    let skip = if line[start..].starts_with(['"', '\'']) { old.len() } else { 0 };
    let colon = start + skip + line[start + skip..].find(':')?;
    let renamed = format!("{}{}{}", &line[..start], key_text(new), &line[colon..]);
    let mut out: Vec<&str> = lines.clone();
    out[at] = &renamed;
    let end = if original.contains("\r\n") { "\r\n" } else { "\n" };
    Some(out.join(end) + end)
}

#[cfg(test)]
mod tests;
