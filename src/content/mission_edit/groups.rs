//! # What the Groups page shows and changes
//!
//! A *group* is what the mission format calls a role. This module turns one role of a
//! mission into the rows of the editor's page ([`rows`]) and turns what is typed or picked
//! there into [`Change`]s for [`super::Doc::set_all`]. It draws nothing, so all of it is
//! tested on small missions written in the tests.
//!
//! **Nothing is flattened.** A value the page cannot show in one box (one written per
//! difficulty level, say) becomes a [`Control::Kept`] row: it is shown and left alone. The
//! number of ships is the exception, having an editor of its own for each level ([`Count`]).

use super::map::{self, at, path, Target};
use super::{condition, fields, Change};
use crate::content::schema::{Ty, Unit};
use crate::formats::yaml::{Node, Value};

/// The names the page's lists offer: what the pack and its bases define.
#[derive(Debug, Clone, Default)]
pub struct Lists {
    pub classes: Vec<String>,
    pub factions: Vec<String>,
    pub formations: Vec<String>,
    /// Classes that something carries on an attachment point.
    pub modules: Vec<String>,
    pub systems: Vec<String>,
    /// The difficulty levels, easiest first.
    pub levels: Vec<String>,
}

/// Which of the page's panels a row stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The ships themselves.
    Ships,
    /// How they come in.
    Arrival,
    /// Whether the player can scan them.
    Scan,
}

/// How a row is changed.
#[derive(Debug, Clone, PartialEq)]
pub enum Control {
    /// Typed, and checked as this type.
    Typed(Ty),
    /// Stepped through these words; the first stands for "not written".
    Choice(Vec<String>),
    /// Yes or no.
    Flag(bool),
    /// Opens the condition builder.
    Condition,
    /// Opens the editor of the number of ships.
    Count,
    /// Opens a list in which several can be marked.
    Classes,
    Systems,
    /// Opens the attachment points.
    Modules,
    /// A text for the player (inline or a `@key`), typed.
    Words,
    /// Shown only; changed in the file.
    Kept,
}

/// One line of the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub part: Part,
    pub label: &'static str,
    /// What is written; for something not written, what the game takes then.
    pub value: String,
    /// The mission does not say it.
    pub unset: bool,
    pub control: Control,
    /// Where it is in the mission.
    pub path: Vec<String>,
}

/// How many ships: the least and the most.
pub type Range = (u32, u32);

/// The number of ships of a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Count {
    /// The same at every difficulty.
    One(Range),
    /// One for each difficulty level, easiest first.
    Levels(Vec<Range>),
}

fn word(text: &str) -> Node {
    Node::text(text, 0)
}

fn seq(items: Vec<Node>) -> Node {
    Node { value: Value::Seq(items), line: 0 }
}

fn mapping(entries: Vec<(&str, Node)>) -> Node {
    Node { value: Value::Map(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect()), line: 0 }
}

/// `3` or `2-4`.
pub fn show_range((lo, hi): Range) -> String {
    if lo == hi {
        lo.to_string()
    } else {
        format!("{lo}-{hi}")
    }
}

/// `3`, `2-4`, `2 to 4` or `2, 4`, at most 999.
pub fn read_range(typed: &str) -> Result<Range, String> {
    let parts: Vec<&str> =
        typed.split([' ', ',', '-']).filter(|p| !p.is_empty() && !p.eq_ignore_ascii_case("to")).collect();
    let numbers: Option<Vec<u32>> = parts.iter().map(|p| p.parse().ok().filter(|n| *n <= 999)).collect();
    match numbers.as_deref() {
        Some([n]) => Ok((*n, *n)),
        Some([a, b]) => Ok((*a.min(b), *a.max(b))),
        _ => Err(format!("'{}' is not a number like 3, or a range like 2-4", typed.trim())),
    }
}

/// A range as a mission writes it: `3` or `[2, 4]`.
fn range_node((lo, hi): Range) -> Node {
    if lo == hi {
        word(&lo.to_string())
    } else {
        seq(vec![word(&lo.to_string()), word(&hi.to_string())])
    }
}

fn node_range(node: &Node) -> Option<Range> {
    let one = |n: &Node| n.as_str()?.parse::<f32>().ok().map(|v| v.max(0.0) as u32);
    match &node.value {
        Value::Seq(items) => match items.as_slice() {
            [a, b] => Some((one(a)?, one(b)?)),
            _ => None,
        },
        _ => one(node).map(|n| (n, n)),
    }
}

/// The group's number of ships, `None` if it is written in a way the editor cannot take
/// apart.
pub fn count(mission: &Node, role: &str) -> Option<Count> {
    let Some(node) = at(mission, &key(mission, role, &["count"])) else { return Some(Count::One((1, 1))) };
    match node.get("per_level") {
        Some(list) => list.as_seq()?.iter().map(node_range).collect::<Option<Vec<_>>>().map(Count::Levels),
        None => node_range(node).map(Count::One),
    }
}

/// The count on one line.
pub fn show_count(count: &Count) -> String {
    match count {
        Count::One(r) => show_range(*r),
        Count::Levels(all) => all.iter().map(|r| show_range(*r)).collect::<Vec<_>>().join(", "),
    }
}

/// The change that writes a number of ships.
pub fn set_count(mission: &Node, role: &str, count: &Count) -> Change {
    let node = match count {
        Count::One(r) => range_node(*r),
        Count::Levels(all) => mapping(vec![("per_level", seq(all.iter().map(|r| range_node(*r)).collect()))]),
    };
    (key(mission, role, &["count"]), Some(node))
}

/// The path of a key of a group.
pub fn key(mission: &Node, role: &str, rest: &[&str]) -> Vec<String> {
    let mut out = path(mission, &Target::Role(role.to_string()));
    out.extend(rest.iter().map(|s| s.to_string()));
    out
}

/// A list of words at a key: a single word counts as a list of one.
pub fn words_at(mission: &Node, p: &[String]) -> Vec<String> {
    match at(mission, p).map(|n| &n.value) {
        Some(Value::Scalar { text, .. }) => vec![text.clone()],
        Some(Value::Seq(items)) => items.iter().filter_map(|i| i.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

/// The change that writes a group's classes: one as a word, several as a list, of which
/// every ship draws one.
pub fn set_classes(mission: &Node, role: &str, classes: &[String]) -> Result<Change, String> {
    let node = match classes {
        [] => return Err("a group needs at least one class".into()),
        [one] => word(one),
        several => seq(several.iter().map(|c| word(c)).collect()),
    };
    Ok((key(mission, role, &["class"]), Some(node)))
}

/// The change that writes which systems start destroyed.
pub fn set_systems(mission: &Node, role: &str, systems: &[String]) -> Change {
    let node = (!systems.is_empty()).then(|| seq(systems.iter().map(|s| word(s)).collect()));
    (key(mission, role, &["destroyed_systems"]), node)
}

/// What is mounted on each attachment point: the group's own `modules:`, else the class's
/// `defaults`.
pub fn modules(mission: &Node, role: &str, defaults: &[(String, String)]) -> Vec<(String, String)> {
    match at(mission, &key(mission, role, &["modules"])).and_then(Node::as_map) {
        Some(own) => own.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect(),
        None => defaults.to_vec(),
    }
}

/// The changes that mount `class` on `slot` (`None`: nothing there). The group's `modules:`
/// replaces the class's whole, so the first change writes out all of them.
pub fn set_module(
    mission: &Node,
    role: &str,
    defaults: &[(String, String)],
    slot: &str,
    class: Option<&str>,
) -> Vec<Change> {
    let base = key(mission, role, &["modules"]);
    let now = modules(mission, role, defaults);
    let spelled = now.iter().find(|(s, _)| s.eq_ignore_ascii_case(slot)).map_or(slot, |(s, _)| s).to_string();
    let empties = class.is_none() && now.iter().all(|(s, _)| *s == spelled);
    if at(mission, &base).is_some() && !empties {
        let mut p = base;
        p.push(spelled);
        return vec![(p, class.map(word))];
    }
    let mut all: Vec<(String, Node)> =
        now.iter().filter(|(s, _)| *s != spelled).map(|(s, c)| (s.clone(), word(c))).collect();
    if let Some(class) = class {
        all.push((spelled, word(class)));
    }
    vec![(base, Some(Node { value: Value::Map(all), line: 0 }))]
}

/// `20s`, or `20s to 40s`, `10s-40s`, `10s, 40s`, as a mission's `delay:`.
pub fn read_delay(typed: &str) -> Result<Option<Node>, String> {
    let parts: Vec<&str> =
        typed.split([' ', ',', '-']).filter(|p| !p.is_empty() && !p.eq_ignore_ascii_case("to")).collect();
    let one = |t: &str| match crate::content::schema::quantity(t, Unit::Time) {
        Ok(v) if v >= 0.0 && v.is_finite() => Ok(word(t)),
        _ => Err(format!("'{t}' is not a time like 20s or 2min")),
    };
    match parts.as_slice() {
        [] => Ok(None),
        [t] => one(t).map(Some),
        [a, b] => Ok(Some(seq(vec![one(a)?, one(b)?]))),
        _ => Err("a time, or the least and the most: 10s to 40s".into()),
    }
}

/// `bold 3, cautious 1` as `{bold: 3, cautious: 1}`; a name without a number weighs 1.
pub fn read_characters(typed: &str) -> Result<Option<Node>, String> {
    let mut all = Vec::new();
    for part in typed.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let mut words = part.split([' ', ':']).filter(|w| !w.is_empty());
        let (name, weight) = (words.next().unwrap_or_default(), words.next().unwrap_or("1"));
        if !crate::content::schema::is_id(name) || weight.parse::<f32>().is_err() || words.next().is_some() {
            return Err(format!("'{part}' is not a behaviour and a weight, like bold 3"));
        }
        all.push((name.to_string(), word(weight)));
    }
    Ok((!all.is_empty()).then_some(Node { value: Value::Map(all), line: 0 }))
}

fn show_characters(node: &Node) -> Option<String> {
    let all: Option<Vec<String>> = node.as_map()?.iter().map(|(k, v)| Some(format!("{k} {}", v.as_str()?))).collect();
    all.map(|a| a.join(", "))
}

/// Where the ships come from, as the `Comes by` row words it.
const THERE: &str = "simply there";

/// The words of the `Comes by` row.
fn ways(mission: &Node, role: &str) -> Vec<String> {
    let mut out = vec![THERE.to_string()];
    out.extend(map::roles(mission).iter().filter(|r| !r.eq_ignore_ascii_case(role)).map(|r| format!("hangar of {r}")));
    let own = mission.get("jump_points").and_then(Node::as_seq).map_or(0, <[Node]>::len);
    let numbers = (1..=own).map(|n| n.to_string());
    out.extend(["random", "other", "nearest"].map(String::from).into_iter().chain(numbers).map(jump));
    out
}

fn jump(which: String) -> String {
    format!("jump point: {which}")
}

/// The changes for a word of the `Comes by` row: the other way is taken out.
pub fn set_way(mission: &Node, role: &str, way: &str) -> Vec<Change> {
    let hangar = way.strip_prefix("hangar of ").map(word);
    let point = way.strip_prefix("jump point: ").map(word);
    let changes = [("hangar", hangar), ("jump_point", point)];
    changes
        .into_iter()
        .filter(|(k, v)| v.is_some() || at(mission, &key(mission, role, &["at", k])).is_some())
        .map(|(k, v)| (key(mission, role, &["at", k]), v))
        .collect()
}

/// Where else the mission defines something about a group: `random:` choices and difficulty
/// `variants:`, which the page does not edit.
pub fn overlays(mission: &Node, role: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut look = |piece: &Node, name: String| {
        let roles = piece.get("roles").and_then(Node::as_map).unwrap_or(&[]);
        if roles.iter().any(|(k, _)| k.eq_ignore_ascii_case(role)) {
            out.push(name);
        }
    };
    for (group, list) in mission.get("random").and_then(Node::as_map).unwrap_or(&[]) {
        for (k, piece) in list.as_seq().unwrap_or(&[]).iter().enumerate() {
            look(piece, format!("random.{group}.{k}"));
        }
    }
    for (level, piece) in mission.get("variants").and_then(Node::as_map).unwrap_or(&[]) {
        look(piece, format!("variants.{level}"));
    }
    out
}

/// Groups that only a `random:` choice or a variant defines.
pub fn elsewhere(mission: &Node) -> Vec<String> {
    let have = map::roles(mission);
    let pieces = mission
        .get("random")
        .and_then(Node::as_map)
        .unwrap_or(&[])
        .iter()
        .flat_map(|(_, list)| list.as_seq().unwrap_or(&[]))
        .chain(mission.get("variants").and_then(Node::as_map).unwrap_or(&[]).iter().map(|(_, v)| v));
    let mut out: Vec<String> = Vec::new();
    for name in pieces.flat_map(map::roles) {
        if !have.iter().chain(&out).any(|r| r.eq_ignore_ascii_case(&name)) {
            out.push(name);
        }
    }
    out
}

/// One row: `none` is shown for a key that is not written.
fn push_row(
    out: &mut Vec<Row>,
    mission: &Node,
    part: Part,
    label: &'static str,
    p: Vec<String>,
    none: &str,
    control: Control,
) {
    // A per-level value anywhere on the way (`at: {per_level: …}`) cannot be taken apart.
    // (`3`: past `roles.<name>`.)
    let levelled = (3..=p.len()).any(|n| at(mission, &p[..n]).is_some_and(|x| x.get("per_level").is_some()));
    let node = at(mission, &p);
    let shown = node.and_then(|n| match &control {
        Control::Modules => {
            n.as_map().map(|m| if m.is_empty() { "nothing".into() } else { format!("{} mounted", m.len()) })
        }
        _ if label == "Characters" => show_characters(n),
        _ if label == "Waits" => fields::show(n).map(|s| s.replace(", ", " to ")),
        _ => fields::show(n),
    });
    let (value, control) = match (levelled, node, shown) {
        (false, None, _) => (none.to_string(), control),
        (false, Some(_), Some(s)) => (s, control),
        _ => ("per level or another form: kept".to_string(), Control::Kept),
    };
    out.push(Row { part, label, value, unset: node.is_none(), control, path: p });
}

/// Whether a yes/no key of a group says yes.
fn yes(mission: &Node, p: &[String]) -> bool {
    at(mission, p).and_then(Node::as_str).and_then(crate::content::schema::boolean) == Some(true)
}

/// The rows of one group.
pub fn rows(mission: &Node, role: &str, lists: &Lists) -> Vec<Row> {
    let mut out = Vec::new();
    let choice = |none: &str, list: &[String]| {
        Control::Choice([none.to_string()].into_iter().chain(list.iter().cloned()).collect())
    };
    let typed = Control::Typed;
    let number = || typed(Ty::Num);
    let part = |unit| typed(Ty::Qty(unit));
    let flag = |k: &str| Control::Flag(yes(mission, &key(mission, role, &[k])));
    let row = |out: &mut Vec<Row>, part, label, rel: &[&str], none: &str, control| {
        push_row(out, mission, part, label, key(mission, role, rel), none, control)
    };
    use Part::{Arrival, Scan, Ships};

    row(&mut out, Ships, "Class", &["class"], "none", Control::Classes);
    row(&mut out, Ships, "Faction", &["faction"], "class's own", choice("class's own", &lists.factions));
    row(
        &mut out,
        Ships,
        "Flown as",
        &["ai"],
        "enemy",
        choice("enemy", &["wingman", "target", "idle"].map(String::from)),
    );
    row(&mut out, Ships, "How many", &["count"], "1", Control::Count);
    // (The count's own editor understands a value per level.)
    if let Some(last) = out.last_mut() {
        match count(mission, role) {
            Some(c) => {
                (last.value, last.control) = (show_count(&c), Control::Count);
                if matches!(c, Count::Levels(_)) {
                    last.value += "  (per level)";
                }
            }
            None => last.control = Control::Kept,
        }
    }
    row(&mut out, Ships, "Characters", &["personalities"], "the class's", typed(Ty::Dict(Box::new(Ty::Num))));
    row(&mut out, Ships, "Formation", &["formation"], "usual", choice("usual", &lists.formations));
    row(&mut out, Ships, "Aim", &["aim"], "behaviour's", part(Unit::Fraction));
    row(&mut out, Ships, "Hull", &["hull"], "100%", part(Unit::Fraction));
    row(&mut out, Ships, "Speed", &["speed"], "0", number());
    row(&mut out, Ships, "Model state", &["state"], "whole", typed(Ty::Name));
    row(&mut out, Ships, "Broken parts", &["destroyed_systems"], "none", Control::Systems);
    row(&mut out, Ships, "Modules", &["modules"], "the class's", Control::Modules);
    for (label, k) in [
        ("Must survive", "protect"),
        ("Ring on radar", "priority"),
        ("Formation until near", "flight"),
        ("Not in briefing", "surprise"),
        ("Never recovers", "stays_disabled"),
        ("Never in better craft", "as_written"),
        ("Classes in turn", "in_turn"),
    ] {
        row(&mut out, Ships, label, &[k], "no", flag(k));
    }
    row(&mut out, Ships, "Powers", &["powers"], "nothing", choice("nothing", &map::roles(mission)));
    row(
        &mut out,
        Ships,
        "Modules of",
        &["part_of"],
        "a group of its own",
        choice("a group of its own", &map::roles(mission)),
    );
    row(&mut out, Ships, "Wingmen spare it", &["spare"], "never", Control::Condition);
    // (`yields:` with only a line gives up at half the hull.)
    let gives_up = if at(mission, &key(mission, role, &["yields"])).is_some() { "50%" } else { "never" };
    row(&mut out, Ships, "Gives up at", &["yields", "hull"], gives_up, part(Unit::Fraction));
    if at(mission, &key(mission, role, &["yields"])).is_some() {
        row(&mut out, Ships, "  and says", &["yields", "line"], "the usual line", Control::Words);
    }
    row(&mut out, Ships, "Scuttles when", &["scuttle"], "never", Control::Condition);
    row(&mut out, Ships, "Falls when", &["falls"], "never", Control::Condition);
    let written = |k: &str| at(mission, &key(mission, role, &[k])).is_some();
    let targets = choice("nobody", &map::roles(mission));
    row(&mut out, Ships, "Superweapon at", &["superweapon", "target"], "nobody", targets);
    if written("superweapon") {
        row(&mut out, Ships, "  charges when", &["superweapon", "when"], "at once", Control::Condition);
        row(&mut out, Ships, "  fires when", &["superweapon", "fires"], "charged", Control::Condition);
    }
    row(&mut out, Ships, "Hull holds at", &["holds_out", "hull"], "0%", part(Unit::Fraction));
    if written("holds_out") {
        row(&mut out, Ships, "  shields at", &["holds_out", "shields"], "0%", part(Unit::Fraction));
        row(&mut out, Ships, "  as long as", &["holds_out", "while"], "always", Control::Condition);
    }
    row(&mut out, Ships, "Changes side", &["turns", "when"], "never", Control::Condition);
    if at(mission, &key(mission, role, &["turns"])).is_some() {
        row(&mut out, Ships, "  to faction", &["turns", "faction"], "", Control::Choice(lists.factions.clone()));
    }

    row(&mut out, Arrival, "When", &["arrive"], "at the start", Control::Condition);
    row(&mut out, Arrival, "Waits", &["delay"], "not at all", typed(Ty::Qty(Unit::Time)));
    // `at: {hangar: …}` and `at: {jump_point: …}` are one choice on the page.
    let ways = ways(mission, role);
    let hangar = at(mission, &key(mission, role, &["at", "hangar"])).and_then(Node::as_str);
    let point = at(mission, &key(mission, role, &["at", "jump_point"])).and_then(Node::as_str);
    let way = match (hangar, point) {
        (Some(h), _) => format!("hangar of {h}"),
        (None, Some(p)) => jump(p.to_string()),
        _ => THERE.to_string(),
    };
    row(&mut out, Arrival, "Comes by", &["at"], THERE, Control::Choice(ways.clone()));
    if let Some(last) = out.last_mut() {
        // `at:` itself is only kept when it is written per level.
        if !at(mission, &key(mission, role, &["at"])).is_some_and(|n| n.get("per_level").is_some()) {
            (last.value, last.unset) = (way, hangar.is_none() && point.is_none());
            last.control = Control::Choice(ways);
        }
    }
    let others: Vec<String> = map::roles(mission).into_iter().filter(|r| !r.eq_ignore_ascii_case(role)).collect();
    row(&mut out, Arrival, "Measured from", &["at", "from"], "player", choice("player", &others));
    row(&mut out, Arrival, "One by each", &["at", "each"], "no", Control::Choice(vec!["no".into(), "yes".into()]));
    row(&mut out, Arrival, "Distance", &["at", "distance"], "0m", part(Unit::Distance));
    let bearing = Ty::Either(Box::new(Ty::Enum(&["random"])), Box::new(Ty::Numbers(2)));
    row(&mut out, Arrival, "Bearing", &["at", "bearing"], "0, 0", typed(bearing));
    row(&mut out, Arrival, "Spread", &["at", "spread"], "120m", part(Unit::Distance));
    row(&mut out, Arrival, "Kept clear", &["at", "clear"], "a hull's radius", part(Unit::Distance));
    row(&mut out, Arrival, "Heading", &["heading"], "at the player", typed(Ty::Numbers(2)));
    row(&mut out, Arrival, "Goes home to", &["home"], "nowhere", choice("nowhere", &map::roles(mission)));

    let scanned = at(mission, &key(mission, role, &["inspect"])).is_some();
    let p = key(mission, role, &["inspect"]);
    out.push(Row {
        part: Scan,
        label: "Can be scanned",
        value: String::new(),
        unset: !scanned,
        control: Control::Flag(scanned),
        path: p,
    });
    if scanned {
        let mut row = |label, k: &str, none: &str, control| {
            push_row(&mut out, mission, Scan, label, key(mission, role, &["inspect", k]), none, control)
        };
        row("Within", "range", "400m", part(Unit::Distance));
        row("For", "time", "2s", part(Unit::Time));
        let disabled = yes(mission, &key(mission, role, &["inspect", "disabled"]));
        row("Only when disabled", "disabled", "no", Control::Flag(disabled));
        row("Message", "line", "Inspected: {name}", Control::Words);
    }
    out
}

/// The changes for what was typed into, or picked for, a row. An empty text takes the key
/// away. (The rows with editors of their own — count, classes … — have functions of their
/// own.)
pub fn set(mission: &Node, role: &str, row: &Row, typed: &str, lists: &Lists) -> Result<Vec<Change>, String> {
    let t = typed.trim();
    let one = |v: Option<Node>| Ok(vec![(row.path.clone(), v)]);
    let last = row.path.last().map(String::as_str).unwrap_or_default();
    match &row.control {
        Control::Kept => Err(format!("{} is changed in the file", row.label)),
        Control::Choice(words) => {
            if row.label == "Comes by" {
                return Ok(set_way(mission, role, t));
            }
            // The first word stands for "not written", except where one must be given.
            let none = last != "faction" || row.label == "Faction";
            one((!t.is_empty() && !(none && words.first().is_some_and(|w| w == t))).then(|| word(t)))
        }
        Control::Flag(_) => {
            let on = crate::content::schema::boolean(t) == Some(true);
            match last {
                "inspect" => one(on.then(|| mapping(vec![("range", word("400m")), ("time", word("2s"))]))),
                _ => one(on.then(|| word("yes"))),
            }
        }
        Control::Condition => {
            if !t.is_empty() {
                condition::check(t, &names(mission), &lists.levels)?;
            }
            let value = (!t.is_empty()).then(|| word(t));
            if row.label != "Changes side" {
                return one(value);
            }
            // `turns:` needs both its keys, or neither.
            let faction = key(mission, role, &["turns", "faction"]);
            match value {
                None => Ok(vec![(key(mission, role, &["turns"]), None)]),
                Some(v) if at(mission, &faction).is_some() => one(Some(v)),
                Some(v) => {
                    let first = lists.factions.first().ok_or("the pack has no factions")?;
                    Ok(vec![(row.path.clone(), Some(v)), (faction, Some(word(first)))])
                }
            }
        }
        Control::Typed(ty) => {
            if row.label == "Characters" {
                return one(read_characters(t)?);
            }
            if row.label == "Waits" {
                return one(read_delay(t)?);
            }
            let value = fields::read(ty, t)?;
            // `yields:` is nothing without its hull, or its line.
            if row.label == "Gives up at" && value.is_none() {
                return Ok(vec![(key(mission, role, &["yields"]), None)]);
            }
            one(value)
        }
        Control::Words => one((!t.is_empty()).then(|| word(t))),
        Control::Count | Control::Classes | Control::Systems | Control::Modules => {
            Err(format!("{} has its own editor", row.label))
        }
    }
}

/// Every group a condition of this mission may name, also those only a `random:` choice or a
/// variant brings.
pub fn names(mission: &Node) -> Vec<String> {
    map::roles(mission).into_iter().chain(elsewhere(mission)).collect()
}

/// Whether `name` can be given to a group (a group `old` is being renamed, if it is).
pub fn check_name(mission: &Node, old: Option<&str>, name: &str, levels: &[String]) -> Result<(), String> {
    if !crate::content::schema::is_id(name)
        || name.contains(['.', '-'])
        || name.starts_with(|c: char| c.is_ascii_digit())
    {
        return Err(format!("'{name}' is not a group's name: letters a-z, digits and _"));
    }
    // A condition would read these as something else.
    let taken = ["player", "passenger", "and", "or", "not", "true", "false"].contains(&name)
        || crate::script::battle::QUERIES.iter().any(|q| q.name == name)
        || levels.iter().any(|l| l.eq_ignore_ascii_case(name));
    if taken {
        return Err(format!("'{name}' has a meaning of its own in conditions"));
    }
    let same = |r: &String| r.eq_ignore_ascii_case(name) && old.is_none_or(|o| !o.eq_ignore_ascii_case(name));
    if map::roles(mission).iter().chain(&elsewhere(mission)).any(same) {
        return Err(format!("there is a group '{name}' already"));
    }
    Ok(())
}

/// Keys whose values are names of groups.
const NAME_KEYS: [&str; 25] = [
    "part_of", "of", "from", "portal", "docked", "hangar", "home", "powers", "escort", "attack", "guard", "take", "to",
    "role", "cargo", "guards", "aboard", "shuttles", "ships", "boarders", "rescue", "avengers", "about", "around",
    "target",
];
/// Keys whose values are conditions.
const CONDITION_KEYS: [&str; 18] = [
    "falls",
    "fires",
    "arrive",
    "scuttle",
    "spare",
    "when",
    "still",
    "destroy_when",
    "win",
    "lose",
    "draw",
    "secured",
    "over",
    "keep",
    "rearm",
    "while",
    "each",
    "of",
];
/// Parts that hold prose, or the names of the campaign's things.
const LEFT_ALONE: [&str; 6] = ["briefing", "debrief", "orders", "outcomes", "reward", "chatter.line"];

fn renamed_at(node: &Node, keys: &mut Vec<String>, old: &str, new: &str) -> Node {
    let last = keys.last().cloned().unwrap_or_default();
    let last = last.as_str();
    let parent = keys.iter().rev().nth(1).cloned().unwrap_or_default();
    let parent = parent.as_str();
    let value = match &node.value {
        Value::Scalar { text, quoted } => {
            let text = if NAME_KEYS.contains(&last) && text.eq_ignore_ascii_case(old) {
                new.to_string()
            } else if CONDITION_KEYS.contains(&last) || last == "optional" || parent == "optional" {
                condition::rename(text, old, new)
            } else if matches!(parent, "secondary" | "tertiary") {
                // `id: <condition>` for short.
                condition::rename(text, old, new)
            } else {
                text.clone()
            };
            Value::Scalar { text, quoted: *quoted }
        }
        // A list's items are under the list's key.
        Value::Seq(items) => Value::Seq(items.iter().map(|i| renamed_at(i, keys, old, new)).collect()),
        Value::Map(entries) => Value::Map(
            entries
                .iter()
                .map(|(k, v)| {
                    // (A mission's `orders:` is a text for the briefing; a group's or a wave's is a
                    // list of lines, which name groups.)
                    let lines = k == "orders" && v.as_seq().is_some();
                    if LEFT_ALONE.contains(&k.as_str()) && !lines {
                        return (k.clone(), v.clone());
                    }
                    let is_group = last == "roles" && k.eq_ignore_ascii_case(old);
                    // `{per_level: …}` stands for the key above it.
                    let pushed = k != "per_level";
                    if pushed {
                        keys.push(k.clone());
                    }
                    let value = renamed_at(v, keys, old, new);
                    if pushed {
                        keys.pop();
                    }
                    (if is_group { new.to_string() } else { k.clone() }, value)
                })
                .collect(),
        ),
        Value::Null => Value::Null,
    };
    Node { value, line: node.line }
}

/// The places [`map::named_by`] lists, short enough to be read in a box: the keys of each
/// group together, `escorts (goal, at); waves; objectives`.
pub fn summary(places: &[String]) -> String {
    let mut all: Vec<(&str, Vec<&str>)> = Vec::new();
    for place in places {
        let mut parts = place.split('.');
        let mut owner = parts.next().unwrap_or_default();
        let mut key = None;
        if owner == "roles" {
            (owner, key) = (parts.next().unwrap_or_default(), parts.next());
        }
        let at = all.iter().position(|(o, _)| *o == owner).unwrap_or_else(|| {
            all.push((owner, Vec::new()));
            all.len() - 1
        });
        if let Some(key) = key.filter(|k| !all[at].1.contains(k)) {
            all[at].1.push(key);
        }
    }
    let shown = all.iter().map(|(owner, keys)| match keys.is_empty() {
        true => owner.to_string(),
        false => format!("{owner} ({})", keys.join(", ")),
    });
    shown.collect::<Vec<_>>().join("; ")
}

/// The mission (or any piece of one) with the group `old` called `new` in every place the
/// format names a group: keys of `roles:`, names and conditions. Words for the player and the
/// campaign's `outcomes:` are left.
pub fn renamed(mission: &Node, old: &str, new: &str) -> Node {
    renamed_at(mission, &mut Vec::new(), old, new)
}

/// A new group of one ship 4 km ahead of the player: the changes and its name.
pub fn add(mission: &Node, class: &str, still: bool) -> Result<(Vec<Change>, String), String> {
    let new = map::New::Group { class: class.to_string(), faction: None, still };
    let start = glam::Vec3::ZERO;
    match map::add(mission, &new, start, glam::Vec3::new(0.0, 0.0, -4000.0))? {
        (changes, Target::Role(name)) => Ok((changes, name)),
        _ => Err("no group was made".into()),
    }
}

/// A copy of a group under the next free name: the changes and the name.
pub fn copy(mission: &Node, role: &str) -> Result<(Vec<Change>, String), String> {
    let node = at(mission, &key(mission, role, &[])).ok_or("there is no such group")?;
    let taken: Vec<String> = map::roles(mission).into_iter().chain(elsewhere(mission)).collect();
    let name = (2..)
        .map(|n| format!("{role}_{n}"))
        .find(|n| !taken.iter().any(|t| t.eq_ignore_ascii_case(n)))
        .ok_or("no name left")?;
    Ok((vec![(vec!["roles".into(), name.clone()], Some(node.clone()))], name))
}

#[cfg(test)]
mod tests;
