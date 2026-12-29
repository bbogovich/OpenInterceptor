//! # What the Orders page shows and changes
//!
//! The page lists what one group (or one wave) is told to do, line by line. The lines come
//! from [`words::read`], which reads the new `orders:` list and the older `goal:`,
//! `escort:`, `behaviour:` and `change:` alike. This module adds what a page needs around
//! them: which groups and waves there are ([`subjects`], [`group`]), which orders their
//! craft can carry out ([`possible`]), how a line is changed ([`with_order`], [`new_line`],
//! [`move_line`], [`set_setting`]) and the [`Change`]s that write the result
//! ([`changes`]). It draws nothing, so all of it is tested on small missions written in the
//! tests.
//!
//! **Nothing is written that the game would refuse.** The lines are checked here by the same
//! rules as the loader's, and only what the change itself would break stops it, so that a
//! mission with a fault already can still be mended line by line.

use super::map::{self, at};
use super::{fields, groups, Change};
use crate::content::orders::{words, Order};
use crate::content::rules::Ruleset;
use crate::content::schema::{Ty, Unit};
use crate::formats::yaml::{Node, Value};
use words::Line;

/// Whose orders: a group (role), or a wave by its place in `waves:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Role(String),
    Wave(usize),
}

/// A group or wave as the page knows it.
#[derive(Debug, Clone)]
pub struct Group {
    pub subject: Subject,
    /// The group; for a wave the group it sends.
    pub role: String,
    /// Its classes: every ship draws one.
    pub classes: Vec<String>,
    /// The entry whose keys are written: the role's, or the wave's.
    pub node: Node,
    /// The role's `behaviour:`, which lines use if it can fly them.
    pub behaviour: Option<String>,
    pub lines: Vec<Line>,
    /// A wave without orders of its own: the lines are its group's.
    pub follows: bool,
    /// What it flies through (`path:`), in words.
    pub path: Option<String>,
    /// Written with `goal:`, `escort:`, `change:` or `behaviour:`: the first change rewrites
    /// them as `orders:`, which does not fly quite the same.
    pub old_style: bool,
    /// Why it cannot be changed here.
    pub locked: Option<String>,
}

/// The mission's waves, as written.
fn waves(mission: &Node) -> &[Node] {
    mission.get("waves").and_then(Node::as_seq).unwrap_or(&[])
}

/// The groups that are there (an emptied one, `name: ~`, is not) and then the waves.
pub fn subjects(mission: &Node) -> Vec<Subject> {
    let roles = map::roles(mission).into_iter();
    let roles = roles.filter(|r| at(mission, &groups::key(mission, r, &[])).is_some_and(|n| !n.is_null()));
    roles.map(Subject::Role).chain((0..waves(mission).len()).map(Subject::Wave)).collect()
}

/// A list of numbers as the page writes a path.
fn path_words(node: &Node) -> String {
    let points = node.as_seq().or_else(|| node.get("points").and_then(Node::as_seq)).map_or(0, <[Node]>::len);
    let loops = node.get("then").and_then(Node::as_str).is_some_and(|t| t.eq_ignore_ascii_case("loop"));
    let s = if points == 1 { "" } else { "s" };
    format!("{points} point{s}, {}", if loops { "round and round" } else { "then stops" })
}

/// Whether something below `node` is written per difficulty level where the lines could not
/// keep it. (The settings of [`words`]' `more` are carried over as they are.)
fn per_level(node: &Node) -> bool {
    const KEPT: [&str; 8] = ["point", "radius", "leash", "respond", "near_me", "chance", "attackers", "at_least"];
    match &node.value {
        Value::Seq(items) => items.iter().any(per_level),
        Value::Map(entries) => {
            entries.iter().any(|(k, v)| k == "per_level" || !KEPT.contains(&k.as_str()) && per_level(v))
        }
        _ => false,
    }
}

/// Why the lines of an entry cannot be taken apart and put together again.
fn unreadable(node: &Node) -> Option<String> {
    let keys = ["orders", "goal", "escort", "change", "behaviour", "class"];
    if keys.iter().any(|k| node.get(k).is_some_and(per_level)) {
        return Some("Written per difficulty level: change it in the file.".into());
    }
    let lines = node.get("orders").and_then(Node::as_seq).unwrap_or(&[]);
    let unknown = lines.iter().filter_map(|l| l.get("do").and_then(Node::as_str)).find(|w| Order::parse(w).is_none());
    unknown.map(|w| format!("'{w}' is not an order: mend it in the file."))
}

/// The group or wave `subject` names, or `None` if the mission no longer has it.
pub fn group(rules: &Ruleset, mission: &Node, subject: &Subject) -> Option<Group> {
    let (role, wave) = match subject {
        Subject::Role(r) => (r.clone(), None),
        Subject::Wave(k) => {
            let wave = waves(mission).get(*k)?;
            (wave.get("role").and_then(Node::as_str).unwrap_or_default().to_string(), Some(wave))
        }
    };
    let role_node = at(mission, &groups::key(mission, &role, &[]))?;
    let has = |n: &Node, k: &str| n.get(k).is_some_and(|v| !v.is_null());
    // As the loader does: a wave's `path:` alone is an order to travel it only if the group
    // has no orders of its own; else the group's lines fly the wave's path.
    let own =
        wave.is_none_or(|w| has(w, "orders") || has(w, "path") && !has(role_node, "orders") && !has(role_node, "path"));
    let node = wave.filter(|_| own).unwrap_or(role_node);
    let classes = groups::words_at(mission, &groups::key(mission, &role, &["class"]));
    // (A wave has no `class:`; the words are read with its group's.)
    let mut read_as = node.clone();
    if let (Value::Map(m), Some(class), None) = (&mut read_as.value, role_node.get("class"), node.get("class")) {
        m.push(("class".into(), class.clone()));
    }
    let ai = role_node.get("ai").and_then(Node::as_str).unwrap_or("enemy").to_ascii_lowercase();
    // Craft the computer does not fly by orders have no lines to show.
    let lines = if ai == "enemy" { words::read(rules, &read_as) } else { Vec::new() };
    let path = wave.and_then(|w| w.get("path")).or_else(|| role_node.get("path"));
    let locked = match ai.as_str() {
        "enemy" => unreadable(node).or_else(|| unreadable(role_node).filter(|_| !own)),
        "wingman" => Some(
            "The player's wingmen: the player's orders take precedence, and a mission cannot give them orders: of its own."
                .into(),
        ),
        other => Some(format!("Not flown by the computer's orders (ai: {other}): see 'Flown as' on the Groups page.")),
    };
    Some(Group {
        subject: subject.clone(),
        behaviour: role_node.get("behaviour").and_then(Node::as_str).map(str::to_string),
        old_style: own
            && !has(node, "orders")
            && ["goal", "escort", "change", "behaviour"].iter().any(|k| has(node, k)),
        follows: !own,
        path: path.filter(|p| !p.is_null()).map(path_words),
        node: node.clone(),
        role,
        classes,
        lines,
        locked,
    })
}

/// Whether the craft of the group can be given `order`, or why not. `of_behaviour` is a
/// behaviour named on the line.
pub fn possible(rules: &Ruleset, mission: &Node, group: &Group, order: Order) -> Result<(), String> {
    if let Some(why) = order.not_yet() {
        return Err(why.replace('…', "..."));
    }
    if order == Order::Board {
        let named = |key: &str| groups::words_at(mission, &["boarding".to_string(), key.to_string()]);
        if !named("boarders").iter().chain(&named("rescue")).any(|r| r.eq_ignore_ascii_case(&group.role)) {
            return Err("only for a group the mission's boarding: names".into());
        }
    }
    if order == Order::Behaviour {
        return Ok(());
    }
    let mut classes = group.classes.iter().filter_map(|c| rules.ship_id(c)).map(|id| rules.ship(id));
    classes.try_for_each(|class| {
        words::can(rules, class, order, group.behaviour.as_deref()).map_err(|why| {
            // The loader's message is long and repeats the order's word; the page is short.
            match why.contains("rules do not say how") {
                true => format!("the rules do not say how {} flies it", class.id),
                // (The game's fonts have no ellipsis.)
                false => why.split_once(": ").map_or(why.as_str(), |(_, rest)| rest).replace('…', "..."),
            }
        })
    })
}

/// The orders the page offers, in its order: all the engine has, then those it has not yet.
pub fn offered() -> Vec<Order> {
    Order::all().chain([Order::Scan, Order::LayMines]).collect()
}

/// Why the orders that cannot be given cannot: each reason once, with the orders it holds
/// for.
pub fn reasons(rules: &Ruleset, mission: &Node, group: &Group) -> Vec<String> {
    let mut all: Vec<(String, Vec<&str>)> = Vec::new();
    for order in offered() {
        let Err(why) = possible(rules, mission, group, order) else { continue };
        let name = order.label().trim_end_matches(" of");
        match all.iter_mut().find(|(w, _)| *w == why) {
            Some((_, names)) => names.push(name),
            None => all.push((why, vec![name])),
        }
    }
    all.into_iter().map(|(why, names)| format!("{}: {why}", names.join(", "))).collect()
}

/// The behaviours of the pack that can fly `order`.
pub fn behaviours(rules: &Ruleset, order: Order) -> Vec<String> {
    let fit = rules.behaviours.iter().filter(|b| order.fits(b, false) || order.fits(b, true));
    fit.map(|b| b.id.clone()).collect()
}

/// The settings an order has a use for, besides whom it is about.
fn settings_of(order: Order) -> &'static [&'static str] {
    match order {
        Order::Attack | Order::Destroy | Order::Behaviour => &["leash", "respond", "chance", "attackers", "at_least"],
        Order::Disable => &["leash", "respond", "at_least"],
        Order::Defend => &["leash", "respond", "near_me"],
        Order::Capture => &["leash", "respond"],
        Order::Travel => &["point"],
        Order::Patrol | Order::Circle => &["point", "radius"],
        _ => &[],
    }
}

/// Whether the order takes `to:`.
pub fn takes_to(order: Order) -> bool {
    matches!(order, Order::Capture | Order::StealCargo | Order::Return)
}

/// `line` with another order: what the new one has no use for goes.
pub fn with_order(rules: &Ruleset, line: &Line, order: Order) -> Line {
    let mut out = line.clone();
    (out.order, out.own) = (order, false);
    if !takes_to(order) {
        out.to = None;
    }
    out.more.retain(|(k, _)| settings_of(order).contains(&k.as_str()));
    let flies =
        |b: &String| rules.behaviour_id(b).is_some_and(|id| behaviours(rules, order).contains(&rules.behaviour(id).id));
    out.behaviour = out.behaviour.filter(flies);
    out
}

/// A line to add, from `when` on: a copy of the last one, or if that is the craft's own way,
/// the first quiet order they can carry out.
pub fn new_line(rules: &Ruleset, mission: &Node, group: &Group, when: Option<String>) -> Result<Line, String> {
    let written = group.lines.iter().rev().find(|l| !l.own);
    let mut line = match written {
        Some(last) => last.clone(),
        None => {
            let can = |o: &Order| possible(rules, mission, group, *o).is_ok();
            let quiet = [Order::Hold, Order::Escape, Order::Travel, Order::Patrol];
            match quiet.into_iter().find(can) {
                Some(order) => Line::new(order),
                None => {
                    let other = map::roles(mission).into_iter().find(|r| *r != group.role);
                    let order = [Order::Attack, Order::Defend].into_iter().find(can);
                    let mut line = Line::new(order.ok_or("these craft can be given no order")?);
                    line.of = vec![other.ok_or("there is no other group to attack")?];
                    line
                }
            }
        }
    };
    line.when = when;
    Ok(line)
}

/// The lines with line `k` one place up or down.
pub fn move_line(lines: &[Line], k: usize, up: bool) -> Result<Vec<Line>, String> {
    let other = if up { k.checked_sub(1) } else { Some(k + 1) };
    let other = other.filter(|&o| o < lines.len() && k < lines.len()).ok_or("it cannot go further")?;
    let mut out = lines.to_vec();
    out.swap(k, other);
    let first = out.first().map(|l| l.own || l.when.is_none());
    if out.iter().skip(1).any(|l| l.when.is_none()) || first.is_none() {
        return Err("only the first line may do without a condition: give it one first".into());
    }
    Ok(out)
}

/// What the loader would refuse in the lines that would be written.
fn problems(rules: &Ruleset, mission: &Node, group: &Group, lines: &[Line]) -> Vec<String> {
    let mut out = Vec::new();
    let known = |name: &String| {
        name.eq_ignore_ascii_case("passenger") || groups::names(mission).iter().any(|r| r.eq_ignore_ascii_case(name))
    };
    let home = at(mission, &groups::key(mission, &group.role, &["home"])).is_some();
    for (k, line) in lines.iter().filter(|l| !l.own).enumerate() {
        let what = line.order.label().trim_end_matches(" of");
        if k > 0 && line.when.is_none() {
            out.push("only the first line may do without a condition".to_string());
        }
        if line.order.needs_target() && line.of.is_empty() {
            out.push(format!("{what} needs a group it is about"));
        }
        if let Some(name) = line.of.iter().chain(&line.to).find(|n| !known(n)) {
            out.push(format!("there is no group '{name}'"));
        }
        if line.order == Order::Return && line.to.is_none() && !home {
            out.push("Return to mothership needs a ship to go to ('to')".to_string());
        }
        match &line.behaviour {
            Some(b)
                if !rules.behaviour_id(b).is_some_and(|id| {
                    let b = rules.behaviour(id);
                    line.order.fits(b, false) || line.order.fits(b, true)
                }) =>
            {
                out.push(format!("behaviour '{b}' cannot {}", what.to_lowercase()));
            }
            Some(_) => {}
            None if line.order == Order::Behaviour => out.push("Behaviour needs the name of one".to_string()),
            None => {
                if let Err(why) = possible(rules, mission, group, line.order) {
                    out.push(format!("{what}: {why}"));
                }
            }
        }
    }
    out
}

/// The changes that make `lines` the group's orders, or why they would not load. No change
/// if they are what the group has already.
pub fn changes(rules: &Ruleset, mission: &Node, group: &Group, lines: &[Line]) -> Result<Vec<Change>, String> {
    if let Some(why) = &group.locked {
        return Err(why.clone());
    }
    // A wave that follows its group gets its own orders even if they say the same.
    if lines == group.lines && !group.follows {
        return Ok(Vec::new());
    }
    let mut lines = lines.to_vec();
    // With a `path:`, travelling it is only implied while there are no `orders:`: once there
    // are, it has to be a line of them.
    if group.path.is_some() {
        lines.iter_mut().filter(|l| l.order == Order::Travel).for_each(|l| l.own = false);
    }
    let before = problems(rules, mission, group, &group.lines);
    if let Some(new) = problems(rules, mission, group, &lines).into_iter().find(|p| !before.contains(p)) {
        return Err(new);
    }
    let entry = match group.follows {
        // A wave's own entry: `role:`, `when:` and the rest, not its group's keys.
        true => match &group.subject {
            Subject::Wave(k) => waves(mission).get(*k).cloned().ok_or("the wave is gone")?,
            Subject::Role(_) => group.node.clone(),
        },
        false => group.node.clone(),
    };
    let mut written = words::write(&entry, &lines);
    keep(rules, &entry, &mut written);
    let base: Vec<String> = match &group.subject {
        Subject::Role(r) => groups::key(mission, r, &[]),
        Subject::Wave(k) => vec!["waves".into(), k.to_string()],
    };
    let mut out = Vec::new();
    for key in ["orders", "goal", "escort", "change"] {
        let (old, new) = (entry.get(key), written.get(key));
        if old.is_none() && new.is_none() {
            continue;
        }
        let mut path = base.clone();
        path.push(key.to_string());
        out.push((path, new.cloned()));
    }
    Ok(out)
}

/// Puts back the file's own wording of every line that says what it said, so that names are
/// not respelt and comments stay with their lines.
fn keep(rules: &Ruleset, old: &Node, new: &mut Node) {
    let Some(old) = old.get("orders").and_then(Node::as_seq) else { return };
    let one = |item: &Node| {
        let list = Node { value: Value::Seq(vec![item.clone()]), line: 0 };
        words::read(rules, &Node { value: Value::Map(vec![("orders".into(), list)]), line: 0 }).pop()
    };
    let Value::Map(entries) = &mut new.value else { return };
    let Some((_, list)) = entries.iter_mut().find(|(k, _)| k == "orders") else { return };
    let Value::Seq(items) = &mut list.value else { return };
    for item in items {
        let line = one(item);
        if let Some(was) = old.iter().find(|o| one(o) == line) {
            *item = was.clone();
        }
    }
}

/// One setting of a line, as a row of the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    pub key: &'static str,
    pub label: &'static str,
    /// What is written, or what the game takes without it.
    pub value: String,
    pub unset: bool,
    /// What may be typed.
    pub ty: Ty,
}

/// The label, what the game takes without it, and the type of a setting.
fn setting_kind(key: &str) -> Option<(&'static str, &'static str, &'static str, Ty)> {
    let distance = Ty::Qty(Unit::Distance);
    Some(match key {
        "point" => ("point", "Place x, y, z", "none", Ty::Numbers(3)),
        "radius" => ("radius", "How far round", "the behaviour's", distance),
        "leash" => ("leash", "Fights within", "the behaviour's", distance),
        "respond" => ("respond", "Answers within", "the behaviour's", distance),
        "near_me" => ("near_me", "Near itself first", "off", distance),
        "chance" => ("chance", "Chance of taking it", "always", Ty::Qty(Unit::Fraction)),
        "attackers" => ("attackers", "At most on it", "any number", Ty::Num),
        "at_least" => ("at_least", "Always on it", "none", Ty::Num),
        _ => return None,
    })
}

/// The settings of a line: those its order has a use for, and any others it has written.
pub fn settings(line: &Line) -> Vec<Setting> {
    let written = line.more.iter().map(|(k, _)| k.as_str());
    let extra = written.filter(|k| !settings_of(line.order).contains(k));
    let keys = settings_of(line.order).iter().copied().chain(extra);
    keys.filter_map(setting_kind)
        .map(|(key, label, none, ty)| {
            let node = line.more.iter().find(|(k, _)| k == key).map(|(_, v)| v);
            let value = match node {
                Some(n) => fields::show(n).unwrap_or_else(|| "per level".into()),
                None => none.to_string(),
            };
            Setting { key, label, value, unset: node.is_none(), ty }
        })
        .collect()
}

/// The line with a setting typed in; an empty text takes it away.
pub fn set_setting(line: &Line, setting: &Setting, typed: &str) -> Result<Line, String> {
    let value = fields::read(&setting.ty, typed)?;
    let mut out = line.clone();
    out.own = false;
    let place = out.more.iter().position(|(k, _)| k == setting.key);
    match (place, value) {
        (Some(i), Some(v)) => out.more[i].1 = v,
        (Some(i), None) => {
            out.more.remove(i);
        }
        (None, Some(v)) => out.more.push((setting.key.to_string(), v)),
        (None, None) => return Ok(line.clone()),
    }
    Ok(out)
}

/// The "when" column.
pub fn when_words(line: &Line) -> String {
    match (&line.when, line.own) {
        (Some(c), _) => c.clone(),
        (None, true) => "at first (the craft's own way)".into(),
        (None, false) => "at first".into(),
    }
}

/// The "order" column.
pub fn order_words(line: &Line) -> String {
    match line.order {
        Order::Behaviour => "Behaviour".into(),
        o => o.label().trim_end_matches(" of").into(),
    }
}

/// The "how" column: where the catch goes, the behaviour, and the settings.
pub fn how_words(line: &Line) -> String {
    let mut out = Vec::new();
    if let Some(to) = &line.to {
        out.push(format!("to {to}"));
    }
    if let Some(b) = &line.behaviour {
        out.push(format!("flown as {b}"));
    }
    for s in settings(line).into_iter().filter(|s| !s.unset) {
        out.push(format!("{} {}", s.label.to_lowercase(), s.value));
    }
    out.join(", ")
}

/// The short word for the list of groups: the first line's order. Nothing for a wave that
/// follows its group, whose name needs the room.
pub fn summary(group: &Group) -> String {
    if group.follows {
        return String::new();
    }
    let first = group.lines.first().map_or("none".into(), |l| match l.own {
        true => "-".into(),
        false => order_words(l).to_lowercase(),
    });
    match group.lines.len() {
        0 | 1 => first,
        n => format!("{first} +{}", n - 1),
    }
}

#[cfg(test)]
mod tests;
