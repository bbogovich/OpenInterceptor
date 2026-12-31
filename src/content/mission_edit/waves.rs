//! # What the Waves page shows and changes
//!
//! A mission's `waves:` is a list: each entry sends more craft of a group when a condition
//! holds. This module puts every entry into words ([`summary`]), turns one into the rows of
//! the page's panel ([`fields`], [`set`]), adds, copies, moves and removes entries, and works
//! out the time line above the list ([`timeline`]). It draws nothing.
//!
//! **Nothing is flattened.** What the page cannot show in one box (a value per difficulty
//! level, the orders or path of a wave's own, `still:`) is named and left as it is. A change
//! writes the whole list again, but an entry that was not touched is the same tree as before,
//! so [`crate::formats::yaml_write`] copies its lines and comments.
//!
//! The time line shows only what the file itself fixes. A condition like `time > 70s` says
//! when; `gone(raiders)` depends on how the battle goes, so it is written in words.

use super::condition::{self, Simple, Term};
use super::groups::{self, Control, Count};
use super::map::{self, at, Target};
use super::{fields as spec, Change};
use crate::content::schema::{self, Ty, Unit};
use crate::formats::yaml::{Node, Value};

/// The entries of `waves:`, or `None` if it is written in some other form (per difficulty
/// level, say), which the page leaves alone. A mission without waves has none.
pub fn list(mission: &Node) -> Option<Vec<Node>> {
    match mission.get("waves").map(|n| &n.value) {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(Value::Seq(items)) if items.iter().all(|i| i.as_map().is_some()) => Some(items.clone()),
        Some(_) => None,
    }
}

/// The groups a wave can send: those the mission has (not ones a base has and this removed).
pub fn roles(mission: &Node) -> Vec<String> {
    map::roles(mission)
        .into_iter()
        .filter(|r| at(mission, &groups::key(mission, r, &[])).is_some_and(|n| !n.is_null()))
        .collect()
}

/// A scalar as the condition or name it is. It is quoted when it has characters that mean
/// something inside `{…}`, so that a one-line entry can stay on one line.
fn word(text: &str) -> Node {
    let quoted = text.contains([',', '{', '}', '[', ']', '#', ':', '!']);
    Node { value: Value::Scalar { text: text.to_string(), quoted }, line: 0 }
}

fn mapping(entries: Vec<(String, Node)>) -> Node {
    Node { value: Value::Map(entries), line: 0 }
}

/// `node` with `key` set to `value`, or without it. A new key goes to the end.
fn with(node: &Node, key: &str, value: Option<Node>) -> Node {
    let mut entries = node.as_map().map(<[_]>::to_vec).unwrap_or_default();
    let found = entries.iter().position(|(k, _)| k == key);
    match (found, value) {
        // The same words stay as they were written, with their quotes or without.
        (Some(i), Some(v)) if v.as_str().is_some() && v.as_str() == entries[i].1.as_str() => {}
        (Some(i), Some(v)) => entries[i].1 = v,
        (Some(i), None) => {
            entries.remove(i);
        }
        (None, Some(v)) => entries.push((key.to_string(), v)),
        (None, None) => {}
    }
    mapping(entries)
}

/// The changes that make `items` the mission's waves. `inherits`: the mission takes from a
/// parent, whose waves would come back if the key were merely left out.
pub fn write(items: Vec<Node>, inherits: bool) -> Vec<Change> {
    let value = (!items.is_empty() || inherits).then_some(Node { value: Value::Seq(items), line: 0 });
    // The list is now complete, so edits "on top of" a list must go.
    vec![(vec!["waves".into()], value), (vec!["waves+".into()], None), (vec!["waves-".into()], None)]
}

// --- Words ---------------------------------------------------------------------------------

/// One question in words. `own` is the wave's group.
fn term_words(t: &Term, own: &str) -> Option<String> {
    let group = t.groups.first().map(String::as_str).unwrap_or_default();
    let compare = t.compare.as_ref().map(|(op, v)| (op.as_str(), v.as_str()));
    let words = match (t.query.as_str(), compare) {
        ("gone", None) if group.eq_ignore_ascii_case(own) => "the wave before is beaten".to_string(),
        ("gone", None) => format!("{group} is beaten"),
        ("alive", None) => format!("{group} is still there"),
        ("arrived", None) => format!("{group} has come"),
        ("destroyed" | "destroyed_all", None) => format!("{group} is destroyed"),
        ("time", Some((">" | ">=", v))) => format!("{v} of battle have passed"),
        _ => return None,
    };
    // "not X is destroyed" reads badly; let such a question stay as it is written.
    (!t.not).then_some(words)
}

/// A condition in words where it has a simple shape and each question has a phrase, else as
/// it is written.
pub fn when_words(text: &str, own: &str, roles: &[String], levels: &[String]) -> String {
    let said = |s: &Simple| -> Option<String> {
        let words: Option<Vec<String>> = s.terms.iter().map(|t| term_words(t, own)).collect();
        Some(words?.join(if s.any { " or " } else { " and " }))
    };
    condition::split(text, roles, levels)
        .filter(|s| !s.terms.is_empty())
        .and_then(|s| said(&s))
        .unwrap_or_else(|| text.to_string())
}

/// A time or `[least, most]` as `45s` or `60s to 90s`; `None` if it has another form.
fn time_words(node: &Node) -> Option<String> {
    match &node.value {
        Value::Scalar { text, .. } => Some(text.clone()),
        Value::Seq(items) => match items.as_slice() {
            [a, b] => Some(format!("{} to {}", a.as_str()?, b.as_str()?)),
            _ => None,
        },
        _ => None,
    }
}

/// The count as written, or `None` if it has a form the page cannot take apart.
fn count_words(node: &Node) -> Option<String> {
    let text = spec::show(node)?;
    groups::read_range(&text).ok().map(groups::show_range)
}

/// The keys of a wave's `at:` that the page knows.
const AT_KEYS: [&str; 8] = ["hangar", "jump_point", "from", "each", "distance", "bearing", "spread", "clear"];

/// Whether `at:` can be shown: a map with no value per level and nothing unknown.
fn plain_at(node: &Node) -> bool {
    node.as_map().is_some_and(|m| m.iter().all(|(k, v)| AT_KEYS.contains(&k.as_str()) && spec::show(v).is_some()))
}

/// Where the wave comes from, in the words of the "Comes by" row; `None` without `at:`.
fn way(wave: &Node) -> Option<String> {
    let at = wave.get("at")?;
    let text = |k: &str| at.get(k).and_then(Node::as_str);
    Some(match (text("hangar"), text("jump_point")) {
        (Some(h), _) => format!("hangar of {h}"),
        (None, Some(p)) => format!("jump point: {p}"),
        _ => THERE.to_string(),
    })
}

const THERE: &str = "simply there";
const AS_GROUP: &str = "as the group";

/// One entry of the list, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub group: String,
    pub ships: String,
    pub when: String,
    pub after: String,
    pub times: String,
    pub from: String,
}

/// The number of ships of the group, which a wave without `count:` sends.
fn group_count(mission: &Node, role: &str) -> String {
    match groups::count(mission, role) {
        Some(Count::One(r)) => groups::show_range(r),
        Some(Count::Levels(_)) => "by level".to_string(),
        None => "?".to_string(),
    }
}

/// How often it may come.
fn times_words(wave: &Node) -> String {
    let times = wave.get("times").map(|n| n.as_str().unwrap_or("per level"));
    match (wave.get("every").map(|n| time_words(n).unwrap_or("per level".into())), times) {
        (Some(e), Some(n)) => format!("{n}, {e} apart"),
        (Some(e), None) => format!("every {e}"),
        (None, Some(n)) => n.to_string(),
        (None, None) => "1".to_string(),
    }
}

/// The entry `wave` of the mission in words.
pub fn summary(mission: &Node, wave: &Node, levels: &[String]) -> Summary {
    let names = groups::names(mission);
    let group = wave.get("role").and_then(Node::as_str).unwrap_or("?").to_string();
    let ships = match wave.get("count") {
        Some(n) => count_words(n).unwrap_or_else(|| "by level".into()),
        None => group_count(mission, &group),
    };
    let when = match wave.get("when") {
        Some(n) => n.as_str().map_or("per level".into(), |t| when_words(t, &group, &names, levels)),
        None => "never (no when:)".into(),
    };
    let after = wave.get("after").map_or("-".into(), |n| time_words(n).unwrap_or("per level".into()));
    let from = match way(wave) {
        Some(w) => w.strip_prefix("hangar of ").map_or(w.clone(), str::to_string),
        None => AS_GROUP.into(),
    };
    Summary { ships, when, after, times: times_words(wave), from, group }
}

/// What a wave has that the page does not show in a row: it is kept.
pub fn kept(wave: &Node) -> Vec<String> {
    const SHOWN: [&str; 7] = ["role", "when", "count", "at", "every", "after", "times"];
    let entries = wave.as_map().unwrap_or(&[]);
    entries
        .iter()
        .filter(|(k, _)| !SHOWN.contains(&k.as_str()))
        .map(|(k, v)| match (k.as_str(), v.as_seq()) {
            ("orders", Some(list)) => format!("its own orders ({} lines)", list.len()),
            ("orders", None) => "its own orders".into(),
            ("path", _) => "its own path".into(),
            ("still", _) => format!("still: {} (calls it off)", v.as_str().unwrap_or("per level")),
            _ => format!("{k}:"),
        })
        .collect()
}

/// Where else the mission changes its waves: `random:` choices and difficulty `variants:`,
/// which the page does not edit.
pub fn overlays(mission: &Node) -> Vec<String> {
    let touches = |piece: &Node| ["waves", "waves+", "waves-"].iter().any(|k| piece.get(k).is_some());
    let mut out = Vec::new();
    for (group, choices) in mission.get("random").and_then(Node::as_map).unwrap_or(&[]) {
        for (k, piece) in choices.as_seq().unwrap_or(&[]).iter().enumerate() {
            if touches(piece) {
                out.push(format!("random.{group}.{k}"));
            }
        }
    }
    for (level, piece) in mission.get("variants").and_then(Node::as_map).unwrap_or(&[]) {
        if touches(piece) {
            out.push(format!("variants.{level}"));
        }
    }
    out
}

// --- The rows of one wave -------------------------------------------------------------------

/// What a row of the panel is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Group,
    When,
    After,
    Every,
    Times,
    Count,
    /// Where it comes from: the group's own way, a place, a hangar or a jump point.
    Way,
    From,
    Distance,
    Bearing,
    Spread,
    Clear,
}

impl Key {
    pub fn label(self) -> &'static str {
        match self {
            Key::Group => "Group",
            Key::When => "Comes when",
            Key::After => "Then waits",
            Key::Every => "Again every",
            Key::Times => "At most (times)",
            Key::Count => "How many",
            Key::Way => "Comes by",
            Key::From => "Measured from",
            Key::Distance => "Distance",
            Key::Bearing => "Bearing",
            Key::Spread => "Spread",
            Key::Clear => "Kept clear",
        }
    }

    /// The key in the file: in the wave, or for the later ones in its `at:`.
    fn name(self) -> &'static str {
        match self {
            Key::Group => "role",
            Key::When => "when",
            Key::After => "after",
            Key::Every => "every",
            Key::Times => "times",
            Key::Count => "count",
            Key::Way => "at",
            Key::From => "from",
            Key::Distance => "distance",
            Key::Bearing => "bearing",
            Key::Spread => "spread",
            Key::Clear => "clear",
        }
    }

    fn in_at(self) -> bool {
        matches!(self, Key::From | Key::Distance | Key::Bearing | Key::Spread | Key::Clear)
    }
}

/// One row of the panel.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub key: Key,
    /// What is written; for something not written, what the game takes then.
    pub value: String,
    /// The mission does not say it.
    pub unset: bool,
    /// How it is changed ([`Control::Kept`]: not here).
    pub control: Control,
}

/// The type of a typed row.
fn ty(key: Key) -> Ty {
    match key {
        Key::Times => Ty::Num,
        Key::Distance | Key::Spread | Key::Clear => Ty::Qty(Unit::Distance),
        Key::Bearing => Ty::Either(Box::new(Ty::Enum(&["random"])), Box::new(Ty::Numbers(2))),
        _ => Ty::Qty(Unit::Time),
    }
}

/// The words of the "Comes by" row.
fn ways(mission: &Node, group: &str) -> Vec<String> {
    let mut out = vec![AS_GROUP.to_string(), THERE.to_string()];
    let others = roles(mission).into_iter().filter(|r| !r.eq_ignore_ascii_case(group));
    out.extend(others.map(|r| format!("hangar of {r}")));
    let own = mission.get("jump_points").and_then(Node::as_seq).map_or(0, <[Node]>::len);
    let points = ["random", "other", "nearest"].map(String::from).into_iter().chain((1..=own).map(|n| n.to_string()));
    out.extend(points.map(|p| format!("jump point: {p}")));
    out
}

/// The rows of entry `k`; none if there is no such entry.
pub fn fields(mission: &Node, k: usize) -> Vec<Field> {
    let Some(wave) = list(mission).and_then(|l| l.get(k).cloned()) else { return Vec::new() };
    let group = wave.get("role").and_then(Node::as_str).unwrap_or("?").to_string();
    let row = |key: Key, node: Option<&Node>, none: &str, control: Control| {
        // A value of a form the row cannot show is named and kept.
        let shown = node.map(|n| match key {
            Key::Count => count_words(n),
            Key::After => time_words(n),
            _ => spec::show(n),
        });
        let (value, control) = match shown {
            None => (none.to_string(), control),
            Some(Some(v)) => (v, control),
            Some(None) => ("per level or another form: kept".to_string(), Control::Kept),
        };
        Field { key, value, unset: node.is_none(), control }
    };
    let plain = |key: Key, none: &str, control: Control| row(key, wave.get(key.name()), none, control);
    let count = format!("as the group ({})", group_count(mission, &group));
    let every = if wave.get("every").is_some() { "no limit" } else { "1" };
    let mut out = vec![
        plain(Key::Group, "none", Control::Choice(roles(mission))),
        plain(Key::When, "never", Control::Condition),
        plain(Key::After, "not at all", Control::Typed(ty(Key::After))),
        plain(Key::Every, "not repeated", Control::Typed(ty(Key::Every))),
        plain(Key::Times, every, Control::Typed(ty(Key::Times))),
        plain(Key::Count, &count, Control::Typed(Ty::Name)),
    ];
    let at_node = wave.get("at");
    if at_node.is_some_and(|n| !plain_at(n)) {
        out.push(Field {
            key: Key::Way,
            value: "per level or another form: kept".into(),
            unset: false,
            control: Control::Kept,
        });
        return out;
    }
    let value = way(&wave);
    out.push(Field {
        key: Key::Way,
        unset: value.is_none(),
        value: value.unwrap_or_else(|| AS_GROUP.into()),
        control: Control::Choice(ways(mission, &group)),
    });
    // (A wave's `at:` replaces the group's whole, so these only mean something once it is
    // written.)
    let Some(at_node) = at_node else { return out };
    let from: Vec<String> = std::iter::once("player".to_string()).chain(roles(mission)).collect();
    for (key, none, control) in [
        (Key::From, "player", Control::Choice(from)),
        (Key::Distance, "0m", Control::Typed(ty(Key::Distance))),
        (Key::Bearing, "0, 0", Control::Typed(ty(Key::Bearing))),
        (Key::Spread, "120m", Control::Typed(ty(Key::Spread))),
        (Key::Clear, "a hull's radius", Control::Typed(ty(Key::Clear))),
    ] {
        out.push(row(key, at_node.get(key.name()), none, control));
    }
    out
}

/// The `at:` for a way of coming, from what the wave has, else what its group has.
fn at_for(mission: &Node, wave: &Node, way: &str) -> Option<Node> {
    if way == AS_GROUP {
        return None;
    }
    let group = wave.get("role").and_then(Node::as_str).unwrap_or_default();
    let start = wave
        .get("at")
        .or_else(|| at(mission, &groups::key(mission, group, &["at"])))
        .filter(|n| plain_at(n))
        .cloned()
        .unwrap_or_else(|| mapping(Vec::new()));
    let hangar = way.strip_prefix("hangar of ").map(word);
    let point = way.strip_prefix("jump point: ").map(word);
    let out = with(&with(&start, "hangar", hangar), "jump_point", point);
    // An empty `at:` would put them on top of the player.
    match out.as_map().is_some_and(<[_]>::is_empty) {
        true => Some(with(&out, "distance", Some(word("5km")))),
        false => Some(out),
    }
}

/// Entry `k` with what was typed or picked for `key`. An empty text takes the key away.
fn changed(mission: &Node, wave: &Node, key: Key, typed: &str, levels: &[String]) -> Result<Node, String> {
    let t = typed.trim();
    if key == Key::Way {
        return Ok(with(wave, "at", at_for(mission, wave, t)));
    }
    let value = match key {
        Key::Group => {
            let known = roles(mission).into_iter().find(|r| r.eq_ignore_ascii_case(t));
            Some(word(&known.ok_or(format!("there is no group '{t}'"))?))
        }
        Key::When => {
            if t.is_empty() {
                return Err("a wave needs a condition: remove the wave instead".into());
            }
            condition::check(t, &groups::names(mission), levels)?;
            Some(word(t))
        }
        Key::After => groups::read_delay(t)?,
        Key::Count if t.is_empty() => None,
        Key::Count => Some(match groups::read_range(t)? {
            (lo, hi) if lo == hi => word(&lo.to_string()),
            (lo, hi) => Node { value: Value::Seq(vec![word(&lo.to_string()), word(&hi.to_string())]), line: 0 },
        }),
        Key::Times if t.is_empty() => None,
        Key::Times => match t.parse::<u32>() {
            Ok(n) if n > 0 => Some(word(&n.to_string())),
            _ => return Err(format!("'{t}' is not a number of times, like 3")),
        },
        Key::From if t == "player" => None,
        Key::From => (!t.is_empty()).then(|| word(t)),
        _ => spec::read(&ty(key), t)?,
    };
    if !key.in_at() {
        return Ok(with(wave, key.name(), value));
    }
    let at = wave.get("at").ok_or("choose first how it comes")?;
    let at = with(at, key.name(), value);
    let empty = at.as_map().is_some_and(<[_]>::is_empty);
    Ok(with(wave, "at", (!empty).then_some(at)))
}

/// The changes for what was typed into, or picked for, a row of entry `k`. `None`: nothing
/// is different.
pub fn set(
    mission: &Node,
    k: usize,
    key: Key,
    typed: &str,
    levels: &[String],
    inherits: bool,
) -> Result<Option<Vec<Change>>, String> {
    let mut items = list(mission).ok_or("the waves are changed in the file")?;
    let wave = items.get(k).ok_or("there is no such wave")?;
    let new = changed(mission, wave, key, typed, levels)?;
    if crate::formats::yaml_write::same(wave, &new) {
        return Ok(None);
    }
    items[k] = new;
    Ok(Some(write(items, inherits)))
}

// --- The list itself -------------------------------------------------------------------------

/// A new wave of `group` at the end of the list: once, when the group is beaten. The changes
/// and its place in the list.
pub fn add(mission: &Node, group: &str, inherits: bool) -> Result<(Vec<Change>, usize), String> {
    let mut items = list(mission).ok_or("the waves are changed in the file")?;
    items.push(mapping(vec![("role".into(), word(group)), ("when".into(), word(&format!("gone({group})")))]));
    let k = items.len() - 1;
    Ok((write(items, inherits), k))
}

/// A second wave like entry `k`, after it.
pub fn copy(mission: &Node, k: usize, inherits: bool) -> Result<(Vec<Change>, usize), String> {
    let mut items = list(mission).ok_or("the waves are changed in the file")?;
    let wave = items.get(k).ok_or("there is no such wave")?.clone();
    items.insert(k + 1, wave);
    Ok((write(items, inherits), k + 1))
}

/// Entry `k` moved up (`down`: down) by one place. The order matters only to people.
pub fn shift(mission: &Node, k: usize, down: bool, inherits: bool) -> Result<(Vec<Change>, usize), String> {
    let mut items = list(mission).ok_or("the waves are changed in the file")?;
    let to = if down { Some(k + 1) } else { k.checked_sub(1) };
    let to = to.filter(|&to| k < items.len() && to < items.len()).ok_or("it cannot be moved further")?;
    items.swap(k, to);
    Ok((write(items, inherits), to))
}

/// The list without entry `k`.
pub fn remove(mission: &Node, k: usize, inherits: bool) -> Result<Vec<Change>, String> {
    let mut items = list(mission).ok_or("the waves are changed in the file")?;
    if k >= items.len() {
        return Err("there is no such wave".into());
    }
    items.remove(k);
    Ok(write(items, inherits))
}

// --- The time line ----------------------------------------------------------------------------

/// The longest the time line reaches, seconds.
const LONGEST: f32 = 3600.0;
/// How many comings of one repeating wave are marked at most.
const MOST_MARKS: u32 = 40;

/// Something the data fixes in time: between `from` and `to` seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub from: f32,
    pub to: f32,
    /// `x3-4`; a group that is there at the start says nothing.
    pub label: String,
    /// The wave's number in the list, `None` for the group's own arrival.
    pub wave: Option<usize>,
}

/// One group's line.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub group: String,
    pub marks: Vec<Mark>,
    /// What depends on the battle, in words.
    pub notes: Vec<String>,
}

/// The time line.
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    /// Groups with waves first, then those that come later, then those there from the start.
    pub tracks: Vec<Track>,
    /// Where the axis ends, seconds: whole minutes, at least five.
    pub end: f32,
}

/// The time a condition of the form `time > 70s` names. Anything else depends on the battle.
fn fixed(when: &str, roles: &[String], levels: &[String]) -> Option<f32> {
    let simple = condition::split(when, roles, levels)?;
    let [term] = simple.terms.as_slice() else { return None };
    match (term.query.as_str(), &term.compare, term.not) {
        ("time", Some((op, value)), false) if op == ">" || op == ">=" => {
            schema::quantity(value, Unit::Time).ok().filter(|v| v.is_finite())
        }
        _ => None,
    }
}

/// The least and most seconds of `after:` or `delay:`; `None` if written another way.
fn span(node: Option<&Node>) -> Option<(f32, f32)> {
    let one = |n: &Node| schema::quantity(n.as_str()?, Unit::Time).ok().map(|v| v.max(0.0));
    match node.map(|n| (n, &n.value)) {
        None => Some((0.0, 0.0)),
        Some((_, Value::Seq(items))) => match items.as_slice() {
            [a, b] => {
                let (a, b) = (one(a)?, one(b)?);
                Some((a.min(b), a.max(b)))
            }
            _ => None,
        },
        Some((n, _)) => one(n).map(|v| (v, v)),
    }
}

/// `x3-4`, or `by level` for a number that differs with the difficulty.
fn count_label(ships: &str) -> String {
    match ships {
        "by level" => ships.to_string(),
        _ => format!("x{ships}"),
    }
}

/// `wait`, made as long as the opening of a jump point takes (`notice` seconds) if that is
/// how the craft come: nobody comes out before it has been open that long.
fn opened(wait: (f32, f32), at: Option<&Node>, notice: f32) -> (f32, f32) {
    match at.and_then(|a| a.get("jump_point")) {
        Some(_) => (wait.0.max(notice), wait.1.max(notice)),
        None => wait,
    }
}

/// The comings of one wave, if the file fixes them. The engine lets it come again `every`
/// after it last came, and then waits `after` once more.
fn comings(
    mission: &Node,
    wave: &Node,
    k: usize,
    names: &[String],
    levels: &[String],
    notice: f32,
) -> Option<Vec<Mark>> {
    // `still:` can call it off, so then nothing is fixed.
    if wave.get("still").is_some() {
        return None;
    }
    let start = fixed(wave.get("when")?.as_str()?, names, levels)?;
    let every = match wave.get("every") {
        Some(n) => Some(span(Some(n))?.0).filter(|e| *e > 0.0),
        None => None,
    };
    let times = match wave.get("times") {
        Some(n) => n.as_str()?.parse::<f32>().ok()?.max(1.0) as u32,
        None if every.is_some() => u32::MAX,
        None => 1,
    };
    let group = wave.get("role")?.as_str()?;
    let place = wave.get("at").or_else(|| at(mission, &groups::key(mission, group, &["at"])));
    let (lo, hi) = opened(span(wave.get("after"))?, place, notice);
    let ships = match wave.get("count") {
        Some(n) => count_words(n).unwrap_or_else(|| "by level".into()),
        None => group_count(mission, group),
    };
    let gap = every.unwrap_or(0.0);
    let mut marks = Vec::new();
    for n in 0..times.min(MOST_MARKS) {
        let n = n as f32;
        let (from, to) = (start + lo + n * (gap + lo), start + hi + n * (gap + hi));
        if from > LONGEST {
            break;
        }
        marks.push(Mark { from, to, label: count_label(&ships), wave: Some(k) });
    }
    Some(marks)
}

/// The time line of the mission: only what its data says. `notice`: how long the campaign's
/// jump points are open before somebody comes out, in seconds.
pub fn timeline(mission: &Node, levels: &[String], notice: f32) -> Timeline {
    let names = groups::names(mission);
    let waves = list(mission).unwrap_or_default();
    let mut tracks = Vec::new();
    // The furthest fixed time of anything that ends by itself.
    let mut furthest: f32 = 0.0;
    for group in roles(mission) {
        let get = |k: &str| at(mission, &groups::key(mission, &group, &[k])).filter(|n| !n.is_null());
        let mut track = Track { group: group.clone(), marks: Vec::new(), notes: Vec::new() };
        match get("arrive") {
            None => track.marks.push(Mark { from: 0.0, to: 0.0, label: String::new(), wave: None }),
            Some(n) => {
                let when = n.as_str().and_then(|t| fixed(t, &names, levels));
                match (when, span(get("delay")).map(|s| opened(s, get("at"), notice))) {
                    (Some(t), Some((lo, hi))) => {
                        furthest = furthest.max(t + hi);
                        track.marks.push(Mark {
                            from: t + lo,
                            to: t + hi,
                            label: count_label(&group_count(mission, &group)),
                            wave: None,
                        });
                    }
                    _ => {
                        let text = n.as_str().map_or("per level".into(), |t| when_words(t, &group, &names, levels));
                        // (For a group's own arrival there is no "wave before".)
                        let text = text.replace("the wave before is beaten", &format!("{group} is beaten"));
                        track.notes.push(format!("comes when {text}"));
                    }
                }
            }
        }
        for (k, wave) in waves.iter().enumerate() {
            let role = wave.get("role").and_then(Node::as_str);
            if !role.is_some_and(|r| r.eq_ignore_ascii_case(&group)) {
                continue;
            }
            match comings(mission, wave, k, &names, levels, notice) {
                Some(marks) => {
                    // A wave without an end does not stretch the axis beyond its start.
                    let endless = wave.get("every").is_some() && wave.get("times").is_none();
                    let last = if endless { marks.first() } else { marks.last() };
                    furthest = last.map_or(furthest, |m| furthest.max(m.to));
                    track.marks.extend(marks);
                }
                None => {
                    let s = summary(mission, wave, levels);
                    track.notes.push(format!("{}: when {}", k + 1, s.when));
                }
            }
        }
        tracks.push(track);
    }
    let end = ((furthest.min(LONGEST) / 60.0).ceil() * 60.0).max(300.0);
    for track in &mut tracks {
        track.marks.retain(|m| m.from <= end);
    }
    // `sort_by_key` keeps the mission's order among equals.
    tracks.sort_by_key(|t| {
        let waved = waves
            .iter()
            .any(|w| w.get("role").and_then(Node::as_str).is_some_and(|r| r.eq_ignore_ascii_case(&t.group)));
        let later = at(mission, &map::path(mission, &Target::Role(t.group.clone()))).and_then(|n| n.get("arrive"));
        match (waved, later.is_some()) {
            (true, _) => 0,
            (false, true) => 1,
            (false, false) => 2,
        }
    });
    Timeline { tracks, end }
}

#[cfg(test)]
mod tests;
