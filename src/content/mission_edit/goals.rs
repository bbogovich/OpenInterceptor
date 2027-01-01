//! # What the Goals page shows and changes
//!
//! How a mission ends (`objectives:`, `timer:`, `orders:`), its side objectives
//! (`secondary:`, `tertiary:`) and what every result and side objective brings (`outcomes:`
//! and `reward:`). This module puts them into rows and plain words and turns an edit back
//! into [`Change`]s. It draws nothing.
//!
//! A list of rewards is a list of action calls, `money(5000)`. One of them may be a
//! `one_of(…)`, a lot drawn among choices which hold actions themselves; so the page sees a
//! list as *lines*, each found by an [`At`]. What the page does not know (a script, a value
//! per difficulty level) is shown as text and kept.

use super::groups;
use super::map::{self, at};
use super::Change;
use crate::content::mission::Tier;
use crate::content::rules::Ruleset;
use crate::content::schema::{self, Unit};
use crate::formats::yaml::{Node, Value};
use crate::formats::yaml_write;
use crate::script::action::{self, Choice};

// --- Names -----------------------------------------------------------------------------------

/// What kind of thing a value names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Of {
    Score,
    Faction,
    Item,
    Craft,
    Capital,
    Topic,
    Page,
    Table,
    Raid,
    System,
    /// A facility or base the player can lose.
    Asset,
    Corporation,
    Flag,
}

/// The names the pack knows, each with what it is called (the id where it has no name).
#[derive(Debug, Clone, Default)]
pub struct Known {
    lists: Vec<(Of, Vec<(String, String)>)>,
}

impl Known {
    /// The names of the campaign's rules; empty lists where there is no campaign.
    pub fn from(rules: &Ruleset) -> Known {
        let mut known = Known::default();
        known.put(Of::Faction, rules.factions.iter().map(|f| (f.id.clone(), f.name.clone())));
        let Some(s) = &rules.strategy else { return known };
        let same = |id: &String| (id.clone(), id.clone());
        known.put(Of::Score, s.scores.iter().map(|(k, _)| same(k)));
        known.put(Of::Item, s.items.iter().map(|x| (x.id.clone(), x.name.clone())));
        known.put(Of::Craft, s.hulls.iter().map(|x| (x.id.clone(), x.name.clone())));
        let capital = s.base_types.iter().filter(|x| x.capital.is_some());
        known.put(Of::Capital, capital.map(|x| (x.id.clone(), x.name.clone())));
        known.put(Of::Topic, s.research.iter().map(|x| (x.id.clone(), x.name.clone())));
        known.put(Of::Page, s.story.encyclopaedia.iter().map(|x| (x.id.clone(), x.title.clone())));
        known.put(Of::Table, s.story.intelligence.iter().map(|(t, _)| same(t)));
        known.put(Of::Raid, s.raids.iter().map(|x| (x.id.clone(), x.name.clone())));
        known.put(Of::System, s.map.systems.iter().map(|x| same(&x.id)));
        if let Some(l) = &s.logistics {
            known.put(Of::Asset, l.facility_types.iter().map(|x| (x.id.clone(), x.name.clone())));
            known.put(Of::Corporation, l.corporations.iter().map(|x| (x.id.clone(), x.name.clone())));
        }
        known
    }

    /// Sets the names of a kind.
    pub fn put(&mut self, of: Of, names: impl Iterator<Item = (String, String)>) {
        self.lists.retain(|(o, _)| *o != of);
        self.lists.push((of, names.collect()));
    }

    /// The ids of a kind, with their names.
    pub fn list(&self, of: Of) -> &[(String, String)] {
        self.lists.iter().find(|(o, _)| *o == of).map_or(&[], |(_, l)| l.as_slice())
    }

    /// What `id` is called.
    fn name<'a>(&'a self, of: Of, id: &'a str) -> &'a str {
        let found = self.list(of).iter().find(|(i, _)| i.eq_ignore_ascii_case(id));
        found.map_or(id, |(_, n)| n.as_str())
    }
}

// --- The kinds of reward ---------------------------------------------------------------------

/// What one value of a reward is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    Number,
    Words,
    Name(Of),
}

/// A kind of reward the page offers: the action, what it is called, and its values.
#[derive(Debug, Clone, Copy)]
pub struct Reward {
    pub name: &'static str,
    pub label: &'static str,
    /// Each value: what it is called, what it is, and what a new one starts as.
    pub values: &'static [(&'static str, Takes, &'static str)],
}

impl Reward {
    /// The engine's help text for the action.
    pub fn help(&self) -> &'static str {
        action::MISSION_ACTIONS.iter().find(|a| a.name == self.name).map_or("", |a| a.doc)
    }
}

/// Every action a mission may list, but `script(…)`, which only the file can write.
pub const REWARDS: [Reward; 23] = [
    Reward { name: "money", label: "money", values: &[("Amount", Takes::Number, "10000")] },
    Reward { name: "score", label: "score", values: &[("Entry", Takes::Name(Of::Score), "")] },
    Reward {
        name: "relation",
        label: "standing with a faction",
        values: &[("Faction", Takes::Name(Of::Faction), ""), ("Change", Takes::Number, "+5")],
    },
    Reward { name: "salvage", label: "salvage of the wrecks", values: &[] },
    Reward { name: "capture", label: "captured craft are kept", values: &[] },
    Reward {
        name: "recover",
        label: "goods",
        values: &[("Item", Takes::Name(Of::Item), ""), ("How many", Takes::Number, "1")],
    },
    Reward { name: "craft", label: "a craft", values: &[("Class", Takes::Name(Of::Craft), "")] },
    Reward { name: "deliver", label: "a capital ship", values: &[("Type", Takes::Name(Of::Capital), "")] },
    Reward { name: "research", label: "a research topic, finished", values: &[("Topic", Takes::Name(Of::Topic), "")] },
    Reward { name: "discover", label: "a hidden topic, discovered", values: &[("Topic", Takes::Name(Of::Topic), "")] },
    Reward {
        name: "advance",
        label: "notes on a topic",
        values: &[("Topic", Takes::Name(Of::Topic), ""), ("Share (0-1)", Takes::Number, "0.3")],
    },
    Reward { name: "finish_research", label: "research under way is finished", values: &[] },
    Reward { name: "page", label: "a page of the Archive", values: &[("Page", Takes::Name(Of::Page), "")] },
    Reward { name: "intel", label: "intelligence", values: &[("Table", Takes::Name(Of::Table), "")] },
    Reward { name: "reveal", label: "a hidden system on the map", values: &[("System", Takes::Name(Of::System), "")] },
    Reward { name: "track", label: "an enemy flight tracked", values: &[("Raid", Takes::Name(Of::Raid), "")] },
    Reward { name: "set_flag", label: "a flag is set", values: &[("Flag", Takes::Name(Of::Flag), "")] },
    Reward { name: "lose", label: "the player loses", values: &[("What", Takes::Name(Of::Asset), "")] },
    Reward {
        name: "wreck",
        label: "a station is wrecked",
        values: &[("Corporation", Takes::Name(Of::Corporation), "")],
    },
    Reward { name: "cargo_lost", label: "the cargo never arrives", values: &[] },
    Reward { name: "cargo_captured", label: "the enemy takes the cargo", values: &[] },
    Reward { name: "message", label: "a message in the battle", values: &[("Words", Takes::Words, "Well done")] },
    Reward { name: "one_of", label: "one of several, drawn by lot", values: &[] },
];

/// The kind of the action `name`.
pub fn reward(name: &str) -> Option<&'static Reward> {
    REWARDS.iter().find(|r| r.name == name)
}

/// The kinds a line may be changed to; inside a lot, no message and no further lot.
pub fn kinds(in_lot: bool) -> Vec<&'static Reward> {
    REWARDS.iter().filter(|r| !in_lot || !matches!(r.name, "message" | "one_of")).collect()
}

/// A call taken apart into its kind and values; `None` for what the page does not know.
pub fn split(text: &str) -> Option<(&'static Reward, Vec<String>)> {
    let a = action::parse(text, action::MISSION_ACTIONS).ok()?;
    let r = reward(a.name)?;
    // (A lot's one argument is its choices, which have lines of their own.)
    Some((r, a.args))
}

/// The call of kind `name` with these values, if the game would take it.
pub fn compose(name: &str, values: &[String]) -> Result<String, String> {
    let values: Vec<&str> = values.iter().map(|v| v.trim()).collect();
    let r = reward(name).ok_or_else(|| format!("'{name}' is not a reward"))?;
    for ((label, takes, _), value) in r.values.iter().zip(&values) {
        if value.is_empty() {
            return Err(format!("{label}: nothing is chosen"));
        }
        // A comma or a bracket would be read as the end of the value.
        if *takes != Takes::Words && value.contains([',', '(', ')', '|', '&']) {
            return Err(format!("{label}: '{value}' is not one value"));
        }
    }
    let text = if name == "one_of" {
        "one_of(1: nothing | 1: nothing)".to_string()
    } else if values.is_empty() {
        name.to_string()
    } else {
        format!("{name}({})", values.join(", "))
    };
    action::parse(&text, action::MISSION_ACTIONS)?;
    Ok(text)
}

/// A new call of kind `name`, with the first name of each list; a name that is not known
/// is left empty, to be typed.
pub fn blank(name: &str, known: &Known) -> Vec<String> {
    let Some(r) = reward(name) else { return Vec::new() };
    let first = |of| known.list(of).first().map(|(id, _)| id.clone()).unwrap_or_default();
    r.values
        .iter()
        .map(|(_, takes, start)| match takes {
            Takes::Name(of) if start.is_empty() => first(*of),
            _ => start.to_string(),
        })
        .collect()
}

// --- Words -----------------------------------------------------------------------------------

/// `+8`, `-3`.
fn signed(n: &str) -> String {
    if n.starts_with(['+', '-']) {
        n.to_string()
    } else {
        format!("+{n}")
    }
}

/// A call in plain words. What the page does not know is shown as it is written.
pub fn words(text: &str, known: &Known) -> String {
    let Some((r, a)) = split(text) else {
        return match text.trim().strip_prefix("script(") {
            Some(rest) => format!("runs a script: {}", rest.trim_end_matches(')')),
            None => text.to_string(),
        };
    };
    let v = |i: usize| a.get(i).map(String::as_str).unwrap_or("");
    let named = |i: usize, of: Of| known.name(of, v(i)).to_string();
    match r.name {
        "money" => format!("money {}", signed(v(0))),
        "score" => format!("score: {}", v(0)),
        "relation" => format!("standing with {} {}", named(0, Of::Faction), signed(v(1))),
        "recover" => format!("goods: {} x {}", v(1), named(0, Of::Item)),
        "craft" => format!("a craft: {}", named(0, Of::Craft)),
        "deliver" => format!("a capital ship: {}", named(0, Of::Capital)),
        "research" => format!("research done: {}", named(0, Of::Topic)),
        "discover" => format!("discovers: {}", named(0, Of::Topic)),
        "advance" => {
            let share = v(1).parse::<f32>().map_or_else(|_| v(1).to_string(), |s| format!("{:.0}%", s * 100.0));
            format!("{share} notes on {}", named(0, Of::Topic))
        }
        "page" => format!("page: {}", named(0, Of::Page)),
        "intel" => format!("intelligence: {}", v(0)),
        "reveal" => format!("shows the system {}", v(0)),
        "track" => format!("tracks: {}", named(0, Of::Raid)),
        "set_flag" => format!("flag {}", v(0)),
        "lose" => format!("you lose: {}", named(0, Of::Asset)),
        "wreck" => format!("wrecks the station of {} here", v(0)),
        "message" => format!("message: {}", v(0)),
        "one_of" => "one of several, drawn by lot:".to_string(),
        _ => r.label.to_string(),
    }
}

/// A whole list on one line.
pub fn summary(list: &[Node], known: &Known) -> String {
    let each = list.iter().map(|n| match n.as_str() {
        Some(t) => match action::one_of_arg(t).and_then(|a| action::choices(a).ok()) {
            Some(c) => format!("one of {} by lot", c.len()),
            None => words(t, known),
        },
        None => "(written by hand)".to_string(),
    });
    let all = each.collect::<Vec<_>>().join(", ");
    if all.is_empty() {
        "-".to_string()
    } else {
        all
    }
}

// --- The lines of a list ---------------------------------------------------------------------

/// Where a line stands in a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// An entry of the list.
    Action(usize),
    /// A choice of the lot that is entry `.0`.
    Choice(usize, usize),
    /// An action of a choice.
    Sub(usize, usize, usize),
}

/// One line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub at: At,
    pub words: String,
    /// The page can change it (else it is kept as it is, but may be moved or removed).
    pub editable: bool,
}

/// The choices of an entry that is a lot.
fn lot(node: &Node) -> Option<Vec<Choice>> {
    action::choices(action::one_of_arg(node.as_str()?)?).ok()
}

/// The lines of a list, a lot's choices and their actions under it.
pub fn lines(list: &[Node], known: &Known) -> Vec<Line> {
    let mut out = Vec::new();
    for (i, node) in list.iter().enumerate() {
        let Some(text) = node.as_str() else {
            out.push(Line { at: At::Action(i), words: "(written by hand)".into(), editable: false });
            continue;
        };
        let choices = lot(node);
        let editable =
            choices.is_none() && split(text).is_some_and(|(r, _)| !r.values.is_empty() || r.name != "one_of");
        out.push(Line { at: At::Action(i), words: words(text, known), editable });
        let Some(choices) = choices else { continue };
        let total: f32 = choices.iter().map(|c| c.weight).sum();
        for (k, c) in choices.iter().enumerate() {
            let share = c.weight / total * 100.0;
            let nothing = if c.actions.is_empty() { ": nothing" } else { "" };
            let head = format!("    weight {} ({share:.0}%){nothing}", c.weight);
            out.push(Line { at: At::Choice(i, k), words: head, editable: true });
            for (j, a) in c.actions.iter().enumerate() {
                let under = format!("        {}", words(a, known));
                out.push(Line { at: At::Sub(i, k, j), words: under, editable: split(a).is_some() });
            }
        }
    }
    out
}

/// The call a line holds; the weight for a choice.
pub fn call(list: &[Node], at: At) -> Option<String> {
    match at {
        At::Action(i) => list.get(i)?.as_str().map(str::to_string),
        At::Choice(i, k) => lot(list.get(i)?)?.get(k).map(|c| c.weight.to_string()),
        At::Sub(i, k, j) => lot(list.get(i)?)?.get(k)?.actions.get(j).cloned(),
    }
}

/// A scalar as it goes into a list; quoted when it has characters that mean something there.
fn scalar(text: &str) -> Node {
    let quoted = text.contains([',', '{', '}', '[', ']', '#', ':', '!', '&', '|']);
    Node { value: Value::Scalar { text: text.to_string(), quoted }, line: 0 }
}

/// Changes the choices of the lot at entry `i`; a lot without any choice is taken out.
fn edit_lot(list: &mut Vec<Node>, i: usize, change: impl FnOnce(&mut Vec<Choice>)) -> Result<(), String> {
    let mut choices = list.get(i).and_then(lot).ok_or("there is no lot there")?;
    change(&mut choices);
    if choices.is_empty() {
        list.remove(i);
    } else {
        list[i] = scalar(&format!("one_of({})", action::write_choices(&choices)));
    }
    Ok(())
}

/// The list with `text` at `at` (a weight for a choice).
pub fn replace(list: &[Node], at: At, text: &str) -> Result<Vec<Node>, String> {
    let mut out = list.to_vec();
    match at {
        At::Action(i) => {
            let slot = out.get_mut(i).ok_or("there is no such line")?;
            if slot.as_str() != Some(text) {
                *slot = scalar(text);
            }
        }
        At::Choice(i, k) => {
            let weight: f32 = text.trim().parse().map_err(|_| format!("'{text}' is not a number"))?;
            if !(weight.is_finite() && weight > 0.0) {
                return Err("a weight must be more than 0".into());
            }
            edit_lot(&mut out, i, |c| {
                if let Some(c) = c.get_mut(k) {
                    c.weight = weight;
                }
            })?;
        }
        At::Sub(i, k, j) => edit_lot(&mut out, i, |c| {
            if let Some(a) = c.get_mut(k).and_then(|c| c.actions.get_mut(j)) {
                *a = text.to_string();
            }
        })?,
    }
    Ok(out)
}

/// The list with `text` added: into the choice that the line `at` is of, else at the end.
pub fn add(list: &[Node], at: Option<At>, text: &str) -> Result<(Vec<Node>, At), String> {
    let mut out = list.to_vec();
    match at {
        Some(At::Choice(i, k) | At::Sub(i, k, _)) => {
            if split(text).is_some_and(|(r, _)| matches!(r.name, "message" | "one_of")) {
                return Err("a choice of a lot cannot hold that".into());
            }
            let mut j = 0;
            edit_lot(&mut out, i, |c| {
                if let Some(c) = c.get_mut(k) {
                    c.actions.push(text.to_string());
                    j = c.actions.len() - 1;
                }
            })?;
            Ok((out, At::Sub(i, k, j)))
        }
        _ => {
            out.push(scalar(text));
            let i = out.len() - 1;
            Ok((out, At::Action(i)))
        }
    }
}

/// The list with another choice (weight 1, nothing) in the lot of line `at`.
pub fn add_choice(list: &[Node], at: At) -> Result<(Vec<Node>, At), String> {
    let (At::Action(i) | At::Choice(i, _) | At::Sub(i, ..)) = at;
    let mut out = list.to_vec();
    let mut k = 0;
    edit_lot(&mut out, i, |c| {
        c.push(Choice { weight: 1.0, actions: Vec::new() });
        k = c.len() - 1;
    })?;
    Ok((out, At::Choice(i, k)))
}

/// The list without the line `at`.
pub fn remove(list: &[Node], at: At) -> Result<Vec<Node>, String> {
    let mut out = list.to_vec();
    match at {
        At::Action(i) if i < out.len() => {
            out.remove(i);
        }
        At::Action(_) => return Err("there is no such line".into()),
        At::Choice(i, k) => edit_lot(&mut out, i, |c| {
            if k < c.len() {
                c.remove(k);
            }
        })?,
        At::Sub(i, k, j) => edit_lot(&mut out, i, |c| {
            if let Some(c) = c.get_mut(k).filter(|c| j < c.actions.len()) {
                c.actions.remove(j);
            }
        })?,
    }
    Ok(out)
}

/// Swaps item `i` of `items` with its neighbour; the item's new place.
fn swap<T>(items: &mut [T], i: usize, down: bool) -> Option<usize> {
    let to = if down { i + 1 } else { i.checked_sub(1)? };
    (i < items.len() && to < items.len()).then(|| {
        items.swap(i, to);
        to
    })
}

/// The list with the line `at` moved up or down among its neighbours, and where it is then.
pub fn shift(list: &[Node], at: At, down: bool) -> Option<(Vec<Node>, At)> {
    let mut out = list.to_vec();
    let to = match at {
        At::Action(i) => At::Action(swap(&mut out, i, down)?),
        At::Choice(i, k) => {
            let mut to = None;
            edit_lot(&mut out, i, |c| to = swap(c, k, down)).ok()?;
            At::Choice(i, to?)
        }
        At::Sub(i, k, j) => {
            let mut to = None;
            edit_lot(&mut out, i, |c| to = c.get_mut(k).and_then(|c| swap(&mut c.actions, j, down))).ok()?;
            At::Sub(i, k, to?)
        }
    };
    Some((out, to))
}

// --- Whose list ------------------------------------------------------------------------------

/// The results, as the file names them and as the page does.
pub const RESULTS: [(&str, &str); 5] =
    [("win", "won"), ("lose", "lost"), ("draw", "draw"), ("retreat", "left early"), ("killed", "shot down")];

/// The key of a tier.
pub fn tier_key(tier: Tier) -> &'static str {
    match tier {
        Tier::Secondary => "secondary",
        Tier::Tertiary => "tertiary",
    }
}

/// What has a list of rewards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    /// A result, by its place in [`RESULTS`].
    Result(usize),
    Task(Tier, String),
}

/// The list of rewards of `owner`; `None` if it is written in a form the page leaves alone.
pub fn list(mission: &Node, owner: &Owner) -> Option<Vec<Node>> {
    let node = match owner {
        Owner::Result(k) => mission.get("outcomes").and_then(|o| {
            if o.as_map().is_none() && !o.is_null() {
                return Some(o); // some other form: caught below
            }
            o.get(RESULTS.get(*k)?.0)
        }),
        Owner::Task(tier, id) => mission.get(tier_key(*tier)).and_then(|t| t.get(id)).and_then(|t| t.get("reward")),
    };
    match node.map(|n| &n.value) {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(Value::Seq(items)) => Some(items.clone()),
        Some(_) => None,
    }
}

fn path(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

/// The changes that make `items` the rewards of `owner`.
pub fn write(mission: &Node, owner: &Owner, items: Vec<Node>) -> Vec<Change> {
    // The same list is left as the file (or the base) has it.
    let same = |a: &Node, b: &Node| yaml_write::same(a, b);
    let now = list(mission, owner);
    if now.is_some_and(|now| now.len() == items.len() && now.iter().zip(&items).all(|(a, b)| same(a, b))) {
        return Vec::new();
    }
    let value = (!items.is_empty()).then_some(Node { value: Value::Seq(items), line: 0 });
    match owner {
        Owner::Result(k) => {
            let Some((r, _)) = RESULTS.get(*k) else { return Vec::new() };
            // The list is now complete, so edits "on top of" a list must go.
            let (plus, minus) = (format!("{r}+"), format!("{r}-"));
            vec![
                (path(&["outcomes", r]), value),
                (path(&["outcomes", &plus]), None),
                (path(&["outcomes", &minus]), None),
            ]
        }
        Owner::Task(tier, id) => set_task(mission, *tier, id, "reward", value),
    }
}

// --- Side objectives -------------------------------------------------------------------------

/// A side objective as the page shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub tier: Tier,
    pub id: String,
    /// The condition that meets it once it has held.
    pub when: String,
    /// The condition that must hold at the end.
    pub keep: String,
    /// Its `text:` as written (a `@key` or words); empty: the id is what it is called.
    pub text: String,
    pub hidden: bool,
    pub about: String,
    /// Written so that the page can change it.
    pub plain: bool,
}

/// The side objectives, the secondary ones first.
pub fn tasks(mission: &Node) -> Vec<Task> {
    let mut out = Vec::new();
    for tier in [Tier::Secondary, Tier::Tertiary] {
        let entries = mission.get(tier_key(tier)).and_then(Node::as_map).unwrap_or(&[]);
        for (id, node) in entries.iter().filter(|(_, n)| !n.is_null()) {
            let text = |k: &str| node.get(k).and_then(Node::as_str).unwrap_or("").to_string();
            // `id: <condition>` for short.
            let short = node.as_str();
            let flat = |k: &str| node.get(k).is_none_or(|n| n.is_null() || n.as_str().is_some());
            let plain = short.is_some()
                || node.as_map().is_some()
                    && ["when", "keep", "text", "hidden"].iter().all(|k| flat(k))
                    && node.get("each").is_none();
            out.push(Task {
                tier,
                id: id.clone(),
                when: short.map_or_else(|| text("when"), str::to_string),
                keep: text("keep"),
                text: text("text"),
                hidden: node.get("hidden").and_then(Node::as_str).and_then(schema::boolean).unwrap_or(false),
                about: text("about"),
                plain,
            });
        }
    }
    out
}

/// Sets `key` of a side objective (or takes it away). One written `id: <condition>` is
/// first written out.
pub fn set_task(mission: &Node, tier: Tier, id: &str, key: &str, value: Option<Node>) -> Vec<Change> {
    let tier = tier_key(tier);
    let entry = mission.get(tier).and_then(|t| t.get(id));
    match entry.and_then(Node::as_str) {
        Some(when) => {
            let mut all = vec![("when".to_string(), scalar(when))];
            all.retain(|(k, _)| k != key);
            all.extend(value.map(|v| (key.to_string(), v)));
            vec![(path(&[tier, id]), Some(Node { value: Value::Map(all), line: 0 }))]
        }
        None => vec![(path(&[tier, id, key]), value)],
    }
}

/// Sets one of the two conditions; a side objective keeps at least one.
pub fn set_condition(mission: &Node, task: &Task, key: &str, text: &str) -> Result<Vec<Change>, String> {
    let text = text.trim();
    let other = if key == "when" { &task.keep } else { &task.when };
    if text.is_empty() && other.is_empty() {
        return Err("a side objective needs a condition".into());
    }
    let now = if key == "when" { &task.when } else { &task.keep };
    if text == now {
        return Ok(Vec::new());
    }
    Ok(set_task(mission, task.tier, &task.id, key, (!text.is_empty()).then(|| scalar(text))))
}

/// The yes or no of `hidden:`.
pub fn set_hidden(mission: &Node, task: &Task, hidden: bool) -> Vec<Change> {
    let value = hidden.then(|| Node::text("true", 0));
    set_task(mission, task.tier, &task.id, "hidden", value)
}

/// The role it is about; empty for none.
pub fn set_about(mission: &Node, task: &Task, role: &str) -> Vec<Change> {
    set_task(mission, task.tier, &task.id, "about", (!role.is_empty()).then(|| scalar(role)))
}

/// A new side objective: the changes and its id.
pub fn new_task(mission: &Node, tier: Tier) -> Result<(Vec<Change>, String), String> {
    // (The ids of both tiers and of `optional:` must differ, or the debriefing mixes them.)
    let taken = |id: &str| {
        ["secondary", "tertiary", "optional"].iter().any(|t| mission.get(t).and_then(|m| m.get(id)).is_some())
    };
    let id = (1..1000).map(|n| format!("objective_{n}")).find(|i| !taken(i)).ok_or("no name left")?;
    let entry = Node { value: Value::Map(vec![("keep".into(), scalar("player_alive"))]), line: 0 };
    Ok((vec![(path(&[tier_key(tier), &id]), Some(entry))], id))
}

/// Takes a side objective away.
pub fn remove_task(task: &Task) -> Vec<Change> {
    vec![(path(&[tier_key(task.tier), &task.id]), None)]
}

/// Makes it secondary or tertiary.
pub fn set_tier(mission: &Node, task: &Task, tier: Tier) -> Result<Vec<Change>, String> {
    if tier == task.tier {
        return Ok(Vec::new());
    }
    if mission.get(tier_key(tier)).and_then(|t| t.get(&task.id)).is_some_and(|n| !n.is_null()) {
        return Err(format!("there is already a {} objective '{}'", tier_key(tier), task.id));
    }
    let node = mission.get(tier_key(task.tier)).and_then(|t| t.get(&task.id)).ok_or("there is no such objective")?;
    let mut changes = remove_task(task);
    changes.push((path(&[tier_key(tier), &task.id]), Some(node.clone())));
    Ok(changes)
}

/// Moves a side objective up or down among those of its tier.
pub fn shift_task(mission: &Node, task: &Task, down: bool) -> Option<Vec<Change>> {
    let key = tier_key(task.tier);
    let mut entries = mission.get(key)?.as_map()?.to_vec();
    entries.retain(|(_, n)| !n.is_null());
    let at = entries.iter().position(|(k, _)| *k == task.id)?;
    swap(&mut entries, at, down)?;
    Some(vec![(path(&[key]), Some(Node { value: Value::Map(entries), line: 0 }))])
}

// --- How it ends -----------------------------------------------------------------------------

/// A row of *How it ends*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Win,
    Lose,
    Draw,
    Secured,
    Over,
    /// `timer.after`.
    Limit,
    /// `timer.then`.
    Then,
    /// The primary goals in words (`orders:`), for the briefing.
    Goals,
}

/// What a time limit may end in.
pub const THEN: [&str; 4] = ["draw", "win", "lose", "retreat"];

impl End {
    pub const ALL: [End; 8] =
        [End::Win, End::Lose, End::Draw, End::Secured, End::Over, End::Limit, End::Then, End::Goals];

    pub fn label(self) -> &'static str {
        match self {
            End::Win => "Won when",
            End::Lose => "Lost when",
            End::Draw => "Draw when",
            End::Secured => "Secured when",
            End::Over => "Then over when",
            End::Limit => "Time limit",
            End::Then => "At its end",
            End::Goals => "Goals, briefed",
        }
    }

    /// What it means, for the page's help line.
    pub fn help(self) -> &'static str {
        match self {
            End::Win => "The player wins when this holds.",
            End::Lose => "The player loses when this holds; asked before the others.",
            End::Draw => "Neither side wins when this holds.",
            End::Secured => "Won from here on, but the battle goes on until the player leaves or is lost.",
            End::Over => "With Secured: the battle ends when this holds, and no sooner by itself.",
            End::Limit => "Battle time after which it ends, such as 20min. Empty: none.",
            End::Then => "The result when the time runs out; draw if not said.",
            End::Goals => "The primary goals in a few words, as the briefing names them.",
        }
    }

    pub fn path(self) -> &'static [&'static str] {
        match self {
            End::Win => &["objectives", "win"],
            End::Lose => &["objectives", "lose"],
            End::Draw => &["objectives", "draw"],
            End::Secured => &["objectives", "secured"],
            End::Over => &["objectives", "over"],
            End::Limit => &["timer", "after"],
            End::Then => &["timer", "then"],
            End::Goals => &["orders"],
        }
    }

    /// Whether the value is a condition.
    pub fn is_condition(self) -> bool {
        matches!(self, End::Win | End::Lose | End::Draw | End::Secured | End::Over)
    }
}

/// What is written for a row: `Some("")` for nothing, `None` for a form the page leaves alone
/// (a value per difficulty level, say).
pub fn value(mission: &Node, end: End) -> Option<String> {
    match at(mission, &path(end.path())) {
        None => Some(String::new()),
        Some(n) => n.as_str().map(str::to_string),
    }
}

/// The changes for `typed` in a row ([`End::Goals`] is a text and changed as one).
pub fn set_end(mission: &Node, end: End, typed: &str) -> Result<Vec<Change>, String> {
    let typed = typed.trim();
    let now = value(mission, end).ok_or(format!("{} is changed in the file", end.label()))?;
    if typed == now || end == End::Goals {
        return Ok(Vec::new());
    }
    let new = (!typed.is_empty()).then(|| scalar(typed));
    match end {
        // Without a time there is nothing for `then:` to say.
        End::Limit if new.is_none() => Ok(vec![(path(&["timer"]), None)]),
        End::Limit => {
            let seconds = schema::quantity(typed, Unit::Time).map_err(|_| format!("'{typed}' is not a time"))?;
            if seconds <= 0.0 {
                return Err("a time limit must be more than 0".into());
            }
            Ok(vec![(path(end.path()), new)])
        }
        End::Then if value(mission, End::Limit).as_deref() == Some("") => Err("set the time limit first".into()),
        _ => Ok(vec![(path(end.path()), new)]),
    }
}

/// What is wrong with how the mission ends.
pub fn warning(mission: &Node) -> Option<&'static str> {
    let has = |e: End| value(mission, e) != Some(String::new());
    let timer = at(mission, &path(&["timer"])).is_some();
    if !(has(End::Win) || has(End::Lose) || has(End::Secured) || timer) {
        return Some("This mission cannot end: it needs won, lost, secured or a time limit.");
    }
    let by_time = value(mission, End::Then).as_deref() == Some("win");
    (!(has(End::Win) || has(End::Secured) || by_time)).then_some("This mission cannot be won.")
}

/// The groups a side objective can be about.
pub fn roles(mission: &Node) -> Vec<String> {
    let all = map::roles(mission);
    all.into_iter().filter(|r| at(mission, &groups::key(mission, r, &[])).is_some()).collect()
}

#[cfg(test)]
mod tests;
