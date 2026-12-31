//! Stages 1 to 4 of building a ruleset: check every file against the schema, merge the
//! files of all packs, choose the difficulty level, and resolve inheritance, variants
//! and per-level values. What comes out is one plain tree per definition, which the other
//! child modules of [`super`] turn into typed structs.

use super::*;

/// The sections whose entries are definitions by id (the rest are global settings).
const DEF_SECTIONS: [&str; 19] = [
    "skins",
    "screens",
    "music",
    "formations",
    "voices",
    "environments",
    "terrains",
    "missions",
    "factions",
    "beams",
    "missiles",
    "ships",
    "objects",
    "systems",
    "cockpits",
    "behaviours",
    "modelsets",
    "debris",
    "effects",
];

/// The single-screen layout's own key.
const TESTBED_LAYOUT: &str = "testbed_layout";

/// What still works but is written in an old way, for `--check`: `screens.starmap`, which was
/// the single-screen layout's place before it had a key of its own (R-UI-018).
pub(super) fn old_ways(sources: &[RulesSource]) -> Vec<String> {
    let old = |src: &RulesSource| {
        let n = src.doc.get("screens")?.get("starmap")?;
        Some(format!("{}:{}: screens.starmap: write it as {TESTBED_LAYOUT}, at the top level", src.file, n.line))
    };
    sources.iter().filter_map(old).collect()
}

/// A definition (or global section) while merging: its tree, the pack that last wrote it
/// and where (for messages).
#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub(super) node: Node,
    pub(super) pack: usize,
    pub(super) origin: String,
}

/// One definition by id: `(section, id, entry)`.
pub(super) type Def = (String, String, Entry);

/// One global section (no ids): `(section, entry)`.
pub(super) type Global = (String, Entry);

/// Checks every file against the rules schema, collecting all problems.
pub(super) fn check_schema(sources: &[RulesSource], errors: &mut Vec<String>) {
    let schema = crate::content::files::rules();
    for src in sources {
        let mut problems = Vec::new();
        crate::content::schema::validate(&src.doc, &schema, "", &mut problems);
        for p in problems {
            errors.push(format!("{}:{}: {}: {}", src.file, p.line, p.path, p.message));
        }
    }
}

/// Merges the files, later packs over earlier ones, keeping definitions by id apart from
/// global sections.
pub(super) fn merge_files(sources: &[RulesSource]) -> (Vec<Def>, Vec<Global>) {
    let mut defs: Vec<(String, String, Entry)> = Vec::new(); // (section, id, entry)
    let mut globals: Vec<(String, Entry)> = Vec::new();
    for src in sources {
        for (section, body) in src.doc.as_map().unwrap_or(&[]) {
            let origin = |n: &Node| format!("{}:{}", src.file, n.line);
            // The single-screen layout is kept with the screens, by its older name.
            if section == TESTBED_LAYOUT {
                let old = defs.iter_mut().find(|(s, i, _)| s == "screens" && i == "starmap");
                match old {
                    Some((_, _, e)) => {
                        merge_into(&mut e.node, body);
                        (e.pack, e.origin) = (src.pack, origin(body));
                    }
                    None => defs.push((
                        "screens".into(),
                        "starmap".into(),
                        Entry { node: body.clone(), pack: src.pack, origin: origin(body) },
                    )),
                }
                continue;
            }
            if DEF_SECTIONS.contains(&section.as_str())
                || crate::content::strategy::DEF_SECTIONS.contains(&section.as_str())
                || crate::content::logistics::DEF_SECTIONS.contains(&section.as_str())
                || crate::content::story::DEF_SECTIONS.contains(&section.as_str())
            {
                for (id, def) in body.as_map().unwrap_or(&[]) {
                    let id = id.to_ascii_lowercase();
                    match defs.iter_mut().find(|(s, i, _)| s == section && *i == id) {
                        // (An empty one adds nothing: `delete: true` is what removes.)
                        Some(_) if def.is_null() => {}
                        Some((_, _, e)) => {
                            merge_into(&mut e.node, def);
                            e.pack = src.pack;
                            e.origin = origin(def);
                        }
                        None => defs.push((
                            section.clone(),
                            id,
                            Entry { node: def.clone(), pack: src.pack, origin: origin(def) },
                        )),
                    }
                }
            } else {
                match globals.iter_mut().find(|(s, _)| s == section) {
                    // A heading with nothing (left) under it must not wipe what is there.
                    Some(_) if body.is_null() => {}
                    Some((_, e)) => {
                        merge_into(&mut e.node, body);
                        e.pack = src.pack;
                    }
                    None => globals
                        .push((section.clone(), Entry { node: body.clone(), pack: src.pack, origin: origin(body) })),
                }
            }
        }
    }
    (defs, globals)
}

/// The campaign's difficulty levels and the one being played.
pub(super) struct Difficulty {
    /// Level ids, lower case, in the campaign's order.
    pub(super) levels: Vec<String>,
    /// Index of the level being played.
    pub(super) index: usize,
    /// Its id (`None` when the campaign lists no levels).
    pub(super) id: Option<String>,
}

/// Picks `level`, else the campaign's `default_difficulty`, else the middle level.
pub(super) fn pick_difficulty(campaign: Option<&Node>, level: Option<&str>, errors: &mut Vec<String>) -> Difficulty {
    let difficulty_levels: Vec<String> = campaign
        .map(|c| Get(c).list("difficulty").iter().map(|l| l.to_ascii_lowercase()).collect())
        .unwrap_or_default();
    let wanted = level
        .map(str::to_ascii_lowercase)
        .or_else(|| campaign.and_then(|c| Get(c).str("default_difficulty")).map(str::to_ascii_lowercase));
    let difficulty = match wanted {
        Some(w) => difficulty_levels.iter().position(|l| *l == w).unwrap_or_else(|| {
            if !difficulty_levels.is_empty() {
                errors.push(format!("campaign: unknown difficulty '{w}'"));
            }
            difficulty_levels.len() / 2
        }),
        None => difficulty_levels.len() / 2,
    };
    let level_id = difficulty_levels.get(difficulty).cloned();
    Difficulty { levels: difficulty_levels, index: difficulty, id: level_id }
}

/// The definitions after inheritance, variants and per-level values, in merge order.
pub(super) struct Resolved(Vec<Def>);

impl Resolved {
    /// The resolved definitions of one section. The lifetime `'a` ties the returned
    /// iterator to both inputs: it borrows the list and compares against `section`.
    pub(super) fn of<'a>(&'a self, section: &'a str) -> impl Iterator<Item = &'a Def> + 'a {
        self.0.iter().filter(move |(s, _, _)| s == section)
    }

    /// Every resolved definition, whatever its section.
    pub(super) fn all(&self) -> impl Iterator<Item = &Def> {
        self.0.iter()
    }
}

/// Resolves every definition; those with `delete: true` or an error are left out.
pub(super) fn resolve_all(
    defs: &[Def],
    original: &OriginalLookup,
    levels: &Difficulty,
    errors: &mut Vec<String>,
) -> Resolved {
    let mut resolved: Vec<(String, String, Entry)> = Vec::new();
    for (section, id, e) in defs {
        match resolve(defs, section, id, original, 0) {
            Ok(node) => {
                let mut node = node;
                apply_variant(&mut node, levels.id.as_deref(), &levels.levels, errors, &e.origin);
                pick_levels(&mut node, levels.index);
                if !Get(&node).bool("delete").unwrap_or(false) {
                    resolved.push((
                        section.clone(),
                        id.clone(),
                        Entry { node, pack: e.pack, origin: e.origin.clone() },
                    ));
                }
            }
            Err(msg) => errors.push(format!("{}: {section}.{id}: {msg}", e.origin)),
        }
    }
    Resolved(resolved)
}

/// Merges `over` into `base`, key by key (see the module docs): mappings merge
/// recursively, an empty value removes a key, `key+`/`key-` edit a list, anything else
/// replaces.
pub fn merge_into(base: &mut Node, over: &Node) {
    let (Value::Map(b), Some(o)) = (&mut base.value, over.as_map()) else {
        *base = over.clone();
        return;
    };
    for (k, v) in o {
        if let Some(name) = k.strip_suffix('+').or(k.strip_suffix('-')) {
            let adding = k.ends_with('+');
            let items: Vec<Node> = v.as_seq().map(<[Node]>::to_vec).unwrap_or_default();
            match b.iter_mut().find(|(bk, _)| bk == name) {
                Some((_, Node { value: Value::Seq(list), .. })) => {
                    if adding {
                        list.extend(items);
                    } else {
                        // Compared as text, so that whole mappings can be named too.
                        let gone: Vec<String> = items.iter().map(Node::to_yaml).collect();
                        list.retain(|x| !gone.contains(&x.to_yaml()));
                    }
                }
                // No list to edit yet: keep the edit (merging with an earlier one) so it
                // applies to an inherited list or the engine's default later.
                _ => match b.iter_mut().find(|(bk, _)| bk == k) {
                    Some((_, Node { value: Value::Seq(list), .. })) => list.extend(items),
                    _ => b.push((k.clone(), v.clone())),
                },
            }
            continue;
        }
        match b.iter_mut().position(|(bk, _)| bk == k) {
            Some(i) if v.is_null() => {
                b.remove(i);
            }
            Some(i) if v.as_map().is_some() && b[i].1.as_map().is_some() => merge_into(&mut b[i].1, v),
            Some(i) => b[i].1 = v.clone(),
            None if v.is_null() => {}
            None => b.push((k.clone(), v.clone())),
        }
    }
}

/// Removes `key` from a mapping (anything else is left alone).
pub(super) fn remove_key(node: &mut Node, key: &str) {
    if let Value::Map(m) = &mut node.value {
        m.retain(|(k, _)| k != key);
    }
}

/// A definition with its `inherit` chain applied.
fn resolve(
    defs: &[(String, String, Entry)],
    section: &str,
    id: &str,
    original: &OriginalLookup,
    depth: usize,
) -> Result<Node, String> {
    if depth > 16 {
        return Err("inherit chain too long (is there a cycle?)".into());
    }
    let own = &defs.iter().find(|(s, i, _)| s == section && i == id).ok_or(format!("unknown {section} '{id}'"))?.2.node;
    let Some(parent_ref) = Get(own).str("inherit") else {
        let mut node = own.clone();
        apply_fitted(&mut node, section, original)?;
        return Ok(node);
    };
    let mut parent = if parent_ref.starts_with("original:") {
        original_section(parent_ref, section, original)?
    } else {
        // `inherit: meteor`, or `inherit: ships.meteor` for another section.
        // (An id may have a dot of its own, so one of this section comes first.)
        let whole = parent_ref.to_ascii_lowercase();
        let here = defs.iter().any(|(s, i, _)| s == section && *i == whole);
        let (psec, pid) = parent_ref.split_once('.').filter(|_| !here).unwrap_or((section, parent_ref));
        let mut p = resolve(defs, psec, &pid.to_ascii_lowercase(), original, depth + 1).map_err(|e| {
            if e.starts_with("unknown") {
                format!("inherits from {e}")
            } else {
                e
            }
        })?;
        // `delete` and `variants` belong to the parent alone, and so does a mission's `offer`: a
        // mission made after another is not offered at the same moments.
        for key in ["delete", "variants"].into_iter().chain((section == "missions").then_some("offer")) {
            remove_key(&mut p, key);
        }
        p
    };
    let mut child = own.clone();
    remove_key(&mut child, "inherit");
    merge_into(&mut parent, &child);
    apply_fitted(&mut parent, section, original)?;
    Ok(parent)
}

/// `fitted: {shield: <ref>, armor: <ref>, engine: <ref>}` on a ship class: the
/// protection (and an engine's thrust) of the equipment it carries by default, read from that equipment's definition (an
/// `original:` section, by [`crate::content::strategy::protection_of`]) — so a pack names the
/// original's shield instead of copying its value. A class's own `shields:` or
/// `armor:` wins.
fn apply_fitted(node: &mut Node, section: &str, original: &OriginalLookup) -> Result<(), String> {
    // A class's fit layers name equipment the same way.
    if section == "ships" {
        if let Value::Map(entries) = &mut node.value {
            if let Some((_, Node { value: Value::Seq(layers), .. })) = entries.iter_mut().find(|(k, _)| k == "fits") {
                for layer in layers {
                    apply_fitted(layer, "fits", original)?;
                }
            }
        }
    }
    let fitted: Vec<(String, String)> = Get(node)
        .node("fitted")
        .and_then(|n| n.as_map())
        .unwrap_or(&[])
        .iter()
        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
        .collect();
    for (slot, reference) in fitted {
        let key = match slot.as_str() {
            "shield" => "shields",
            "armor" => "armor",
            "engine" => "thrust",
            other => return Err(format!("fitted.{other}: only shield, armor and engine are read")),
        };
        if Get(node).node(key).is_some() {
            continue;
        }
        let item = original_section(&reference, section, original)?;
        let value = if slot == "engine" {
            // An engine's `Special` is its thrust in kN (the original's own comment says so).
            Get(&item).num("special").ok_or(format!("fitted.engine: {reference} gives no thrust (special)"))?
        } else {
            crate::content::strategy::protection_of(&slot, Get(&item))
                .ok_or(format!("fitted.{slot}: {reference} gives no protection value"))?
        };
        let add = crate::formats::yaml::parse(&format!("{key}: {value}")).map_err(|e| e.to_string())?;
        merge_into(node, &add);
    }
    Ok(())
}

/// Reads `original:<file>/<section>` as a definition tree. Original keys become field
/// names by spelling (`HitPoints` → `hit_points`), with the few that differ mapped
/// explicitly.
pub(super) fn original_section(reference: &str, section: &str, original: &OriginalLookup) -> Result<Node, String> {
    let rest = reference.strip_prefix("original:").ok_or("expected original:<file>/<section>")?;
    let (file, name) = rest.split_once('/').ok_or("original inherit must be original:<file>/<section>")?;
    let s = original(file.trim(), name.trim()).ok_or(format!("original section {rest} not found"))?;
    let mut entries: Vec<(String, Node)> = Vec::new();
    for (k, v) in &s.entries {
        let (key, value) = match (section, k.as_str()) {
            (_, "Side") => ("faction".to_string(), v.to_ascii_lowercase()),
            // The original beam Range is in kilometres (derived; see Deviations).
            ("beams", "Range") => ("range".to_string(), format!("{v}km")),
            ("flight", "LockAngleDegrees") => ("lock_angle".to_string(), v.clone()),
            _ => (snake_case(k), v.clone()),
        };
        if !entries.iter().any(|(e, _)| *e == key) {
            entries.push((key, Node::text(value, 0)));
        }
    }
    Ok(Node { value: Value::Map(entries), line: 0 })
}

/// `HitPoints` → `hit_points`, `RateOfFire` → `rate_of_fire`.
pub fn snake_case(s: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() && i > 0 && (chars[i - 1].is_ascii_lowercase() || chars[i - 1].is_ascii_digit()) {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// Applies the `variants` entry for the level being played, then removes `variants`.
pub(super) fn apply_variant(
    node: &mut Node,
    level: Option<&str>,
    levels: &[String],
    errors: &mut Vec<String>,
    origin: &str,
) {
    let Some(variants) = Get(node).node("variants").cloned() else { return };
    remove_key(node, "variants");
    for (l, body) in variants.as_map().unwrap_or(&[]) {
        if !levels.iter().any(|x| x.eq_ignore_ascii_case(l)) {
            errors.push(format!("{origin}: variants: unknown difficulty level '{l}'"));
        } else if Some(l.to_ascii_lowercase().as_str()) == level {
            merge_into(node, body);
        }
    }
}

/// Replaces every `{per_level: [...]}` with the entry for level `index` (a shorter list
/// repeats its last value).
pub(super) fn pick_levels(node: &mut Node, index: usize) {
    if let Some(list) = node.get("per_level").and_then(|l| l.as_seq()).filter(|l| !l.is_empty()) {
        if node.as_map().is_some_and(|m| m.len() == 1) {
            *node = list[index.min(list.len() - 1)].clone();
            return;
        }
    }
    match &mut node.value {
        Value::Map(m) => m.iter_mut().for_each(|(_, v)| pick_levels(v, index)),
        Value::Seq(s) => s.iter_mut().for_each(|v| pick_levels(v, index)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml::parse;

    #[test]
    fn a_minus_list_takes_out_only_what_it_names() {
        let mut base = parse("waves: [{role: a}, {role: b}, [1, 2], c]").unwrap();
        merge_into(&mut base, &parse("waves-: [{role: a}, c]").unwrap());
        let left = base.get("waves").unwrap().as_seq().unwrap();
        assert_eq!(left.len(), 2, "{left:?}");
        assert_eq!(left[0].get("role").unwrap().as_str(), Some("b"));
    }
}
