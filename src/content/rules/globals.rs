//! The global sections (those without ids): reading one with its `inherit`, the sound
//! cue table, and the sections handed to the strategy layer.

use super::merge::{original_section, pick_levels, remove_key};
use super::*;

/// The merged global sections and what is needed to finish one when it is read.
pub(super) struct Globals<'a> {
    pub(super) entries: Vec<merge::Global>,
    pub(super) original: &'a OriginalLookup<'a>,
    /// Index of the difficulty level being played.
    pub(super) difficulty: usize,
}

impl Globals<'_> {
    /// The global section `name` with `inherit` and per-level values applied, and the
    /// pack that last wrote it.
    pub(super) fn get(&self, name: &str, errors: &mut Vec<String>) -> Option<(Node, usize)> {
        let (_, e) = self.entries.iter().find(|(s, _)| s == name)?;
        let mut node = match Get(&e.node).str("inherit") {
            Some(r) => match original_section(r, name, self.original) {
                Ok(mut parent) => {
                    let mut own = e.node.clone();
                    remove_key(&mut own, "inherit");
                    merge_into(&mut parent, &own);
                    parent
                }
                Err(msg) => {
                    errors.push(format!("{}: {name}: {msg}", e.origin));
                    e.node.clone()
                }
            },
            None => e.node.clone(),
        };
        pick_levels(&mut node, self.difficulty);
        Some((node, e.pack))
    }
}

/// The sound cue table (`cue:<Name>` in any sound reference names a cue) and the
/// problems found while resolving references against it. Those are kept in their own
/// list and added to the ruleset's errors at the end.
pub(super) struct SoundCues {
    cues: HashMap<String, String>,
    pub(super) errors: Vec<String>,
}

impl SoundCues {
    /// Reads the table named by `audio.cue_table`.
    pub(super) fn load(globals: &Globals, errors: &mut Vec<String>) -> SoundCues {
        let original = globals.original;
        let mut cue_errors = Vec::new();
        let cues: HashMap<String, String> = match globals
            .get("audio", errors)
            .and_then(|(n, _)| Get(&n).str("cue_table").map(str::to_string))
        {
            Some(table) => match table.strip_prefix("original:").and_then(|r| r.split_once('/')) {
                Some((file, section)) => match original(file.trim(), section.trim()) {
                    Some(sec) => {
                        sec.entries.iter().filter_map(|(k, v)| Some((k.to_ascii_lowercase(), cue_file(v)?))).collect()
                    }
                    None => {
                        cue_errors.push(format!("audio: cue table {table} not found"));
                        HashMap::new()
                    }
                },
                None => {
                    cue_errors.push(format!("audio: cue_table must be original:<file>/<section>, not '{table}'"));
                    HashMap::new()
                }
            },
            None => HashMap::new(),
        };
        SoundCues { cues, errors: cue_errors }
    }

    /// A sound reference with `cue:<Name>` replaced by the cue's file; `where_` names
    /// the key for the message.
    pub(super) fn sound_ref(&mut self, r: &str, where_: &str) -> String {
        match r.strip_prefix("cue:") {
            Some(name) => self.cues.get(&name.trim().to_ascii_lowercase()).cloned().unwrap_or_else(|| {
                self.errors.push(format!("{where_}: unknown sound cue '{name}'"));
                r.to_string()
            }),
            None => r.to_string(),
        }
    }
}

/// The `sounds:` section: event name to sound and the pack it comes from.
pub(super) fn sound_table(node: Option<(Node, usize)>, cues: &mut SoundCues) -> HashMap<String, (String, usize)> {
    node.map(|(n, pack)| {
        n.as_map()
            .unwrap_or(&[])
            .iter()
            .filter_map(|(k, v)| {
                // `none` switches a sound off that another pack names.
                let sound = v.as_str().filter(|s| *s != "none")?;
                Some((k.to_ascii_lowercase(), (cues.sound_ref(sound, &format!("sounds.{k}")), pack)))
            })
            .collect()
    })
    .unwrap_or_default()
}

/// The strategy layer's global sections that the packs set, by name.
pub(super) fn strategy_globals(globals: &Globals, errors: &mut Vec<String>) -> Vec<(&'static str, Node)> {
    [
        "start",
        "research_model",
        "outposts",
        "factory_fit",
        "salvage_fits",
        "capture_fits",
        "captures",
        "visitors",
        "manufacture",
        "production_priorities",
        "pursuit",
        "tempo",
        "ambushes",
        "hulks",
        "veiled",
        "science",
        "shipments",
        "speed_by_mass",
        "pilots",
        "auto_resolve",
        "craft_damage",
        "launch",
        "colony_ships",
        "probes",
        "reports",
        "prisoners",
        "alien_bases",
        "scores",
        "debrief",
        "evaluations",
        "economy",
        "clock",
        "words",
        "flags",
        "tech_ids",
        "logistics",
        "trade",
        "relations",
        "escalation",
        "strategist",
        "side_missions",
        "intelligence",
        "campaign_end",
    ]
    .into_iter()
    .filter_map(|s| globals.get(s, errors).map(|(n, _)| (s, n)))
    .collect()
}

/// `start.money_from` and `outposts.exchange_rate_from: original:<file>/<key>`: a value
/// from the section of the original's file named after the difficulty level (Veteran,
/// Genius, …), merged as `money` / `exchange_rate`.
pub(super) fn level_values(
    strategy_globals: &mut [(&str, Node)],
    level_id: Option<&str>,
    original: &OriginalLookup,
    errors: &mut Vec<String>,
) {
    for (s, node) in strategy_globals.iter_mut() {
        let (from_key, into) = match *s {
            "start" => ("money_from", "money"),
            "outposts" => ("exchange_rate_from", "exchange_rate"),
            _ => continue,
        };
        let Some(from) = Get(node).str(from_key).map(str::to_string) else {
            continue;
        };
        let level = level_id.unwrap_or_default();
        let section: String = level.chars().take(1).flat_map(char::to_uppercase).chain(level.chars().skip(1)).collect();
        let value = from.strip_prefix("original:").and_then(|r| r.split_once('/')).and_then(|(file, key)| {
            original(file, &section)?.entries.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.clone())
        });
        match value {
            Some(v) => match crate::formats::yaml::parse(&format!("{into}: {v}")) {
                Ok(n) => merge_into(node, &n),
                Err(e) => errors.push(format!("{s}.{from_key}: {e}")),
            },
            None => errors.push(format!("{s}.{from_key}: {from} not found for level {section}")),
        }
    }
}

/// A cue table entry's file, as an original asset reference: `"SoundFX\\Gadgets\\ok.wav" ;`
/// → `original:ok.wav` (sounds are found on the CD by file name).
pub(super) fn cue_file(value: &str) -> Option<String> {
    let v = value.split(';').next()?.trim().trim_matches('"').trim();
    let name = v.rsplit(['\\', '/']).next()?.trim();
    (!name.is_empty()).then(|| format!("original:{name}"))
}
