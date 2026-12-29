//! # A group's orders, read from and written to its entry in a mission
//!
//! The mission editor shows what a group does as a list of orders in words, whichever way
//! the file says it: the new `orders:` list, or the older `goal:`, `escort:`, `behaviour:`
//! and `change:`. [`read`] turns a group **as written** (the YAML of one role or wave) into
//! [`Line`]s, and [`write`] turns lines back into an entry with `orders:`. A page built on
//! the two needs to know nothing about behaviours.
//!
//! Nothing is rewritten behind the modder's back: an old group stays as it is in the file
//! until a page changes its orders and calls [`write`].
//!
//! Conditions stay the text the file has (`when:`); putting those into words is the page's
//! business.

use super::{has_tractor, resolve, Ask, Order};
use crate::content::behaviour::{BehaviourDef, Manoeuvre};
use crate::content::rules::{Ruleset, ShipClass};
use crate::formats::yaml::{Node, Value};

/// Settings of a line that the words do not cover, kept as written.
const MORE: [&str; 8] = ["point", "radius", "leash", "respond", "near_me", "chance", "attackers", "at_least"];

/// One order of a group, as a page shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// The condition as written; `None` = from the start.
    pub when: Option<String>,
    pub order: Order,
    /// The groups it is about.
    pub of: Vec<String>,
    pub to: Option<String>,
    /// Only where the line itself names one.
    pub behaviour: Option<String>,
    /// The line's other keys (distances, shares, a point).
    pub more: Vec<(String, Node)>,
    /// Nothing in the file says this: it is how the craft fly by themselves. Shown, but never
    /// written.
    pub own: bool,
}

impl Line {
    /// A plain line, for a page that adds one.
    pub fn new(order: Order) -> Line {
        Line { when: None, order, of: Vec::new(), to: None, behaviour: None, more: Vec::new(), own: false }
    }

    /// The line in words, without its condition: "Capture freighter, to carrier".
    pub fn words(&self) -> String {
        let of = self.of.join(" and ");
        let mut text = match (self.order, of.is_empty()) {
            (Order::Behaviour, _) => format!("Behaviour {}", self.behaviour.as_deref().unwrap_or("?")),
            (Order::StealCargo, true) => "Steal cargo".to_string(),
            (Order::Travel, false) => format!("Travel to {of}"),
            (order, true) => order.label().to_string(),
            (order, false) => format!("{} {of}", order.label()),
        };
        if self.order == Order::Behaviour && !of.is_empty() {
            text.push_str(&format!(" against {of}"));
        }
        if let Some(to) = &self.to {
            text.push_str(&format!(", to {to}"));
        }
        if let Some(b) = self.behaviour.as_ref().filter(|_| self.order != Order::Behaviour) {
            text.push_str(&format!(" (flown as {b})"));
        }
        text
    }
}

/// A single word or a list of words at `key`, in lower case (as group names are read).
fn names(node: &Node, key: &str) -> Vec<String> {
    let Some(v) = node.get(key) else { return Vec::new() };
    let items = v.as_seq().unwrap_or(std::slice::from_ref(v));
    items.iter().filter_map(Node::as_str).map(str::to_ascii_lowercase).collect()
}

fn text(node: &Node, key: &str) -> Option<String> {
    node.get(key).and_then(Node::as_str).map(str::to_string)
}

fn more(node: &Node) -> Vec<(String, Node)> {
    MORE.iter().filter_map(|&k| node.get(k).map(|v| (k.to_string(), v.clone()))).collect()
}

/// The lines of a group (or wave) that already has `orders:`.
fn read_list(list: &[Node]) -> Vec<Line> {
    list.iter()
        .map(|n| {
            // (A word that is no order is `--check`'s to report; it shows as a behaviour.)
            let order = text(n, "do").and_then(|w| Order::parse(&w)).unwrap_or(Order::Behaviour);
            Line {
                when: text(n, "when"),
                order,
                of: names(n, "of"),
                to: names(n, "to").into_iter().next(),
                behaviour: text(n, "behaviour"),
                more: more(n),
                own: false,
            }
        })
        .collect()
}

/// What an old `goal:` says.
#[derive(Clone)]
struct Aim {
    /// `attack`, `guard` or `take`.
    kind: &'static str,
    of: Vec<String>,
    to: Option<String>,
    more: Vec<(String, Node)>,
}

fn aim(goal: &Node) -> Option<Aim> {
    let kind = ["attack", "guard", "take"].into_iter().find(|k| goal.get(k).is_some())?;
    Some(Aim { kind, of: names(goal, kind), to: names(goal, "to").into_iter().next(), more: more(goal) })
}

/// What a behaviour mainly does: the manoeuvre it starts with.
fn main_way(b: Option<&BehaviourDef>) -> Option<Manoeuvre> {
    b.and_then(|b| b.states.get(b.start)).map(|s| s.manoeuvre)
}

/// The order that says best what a craft with this goal and way of flying does.
fn order_for(aim: Option<&Aim>, way: Option<Manoeuvre>, tug: bool) -> Order {
    use Manoeuvre as M;
    match aim.map(|a| (a.kind, a)) {
        Some(("take", _)) if tug => Order::Capture,
        Some(("take", _)) => Order::Disable,
        Some(("guard", _)) => match way {
            Some(M::Dock) => Order::Dock,
            Some(M::Escort) => Order::Escort,
            Some(M::Travel | M::Path) => Order::Travel,
            Some(M::Patrol) => Order::Patrol,
            _ => Order::Defend,
        },
        Some((_, a)) => {
            let has = |k: &str| a.more.iter().any(|(key, _)| key == k);
            match way {
                Some(M::Dock) => Order::Dock,
                Some(M::Tow) => Order::Capture,
                _ if has("at_least") && !has("chance") && !has("attackers") => Order::Destroy,
                _ => Order::Attack,
            }
        }
        None => match way {
            Some(M::Travel | M::Path) => Order::Travel,
            Some(M::Retreat) => Order::Escape,
            Some(M::Patrol) => Order::Patrol,
            Some(M::Hangar) => Order::Return,
            Some(M::StandOff) => Order::StandOff,
            Some(M::Hold | M::Idle) => Order::Hold,
            Some(M::Tow) => Order::StealCargo,
            Some(M::Attack | M::Turret) | None => Order::Attack,
            // Docking and escorting need somebody, and mine laying is not an order yet.
            Some(_) => Order::Behaviour,
        },
    }
}

/// One line for an old goal flown with `behaviour`; `named` is the behaviour to write on the
/// line if it has to be named there (`change:`).
fn old_line(
    rules: &Ruleset,
    aim: Option<&Aim>,
    behaviour: Option<&str>,
    class: Option<&ShipClass>,
    named: Option<String>,
) -> Line {
    let id = behaviour.and_then(|b| rules.behaviour_id(b)).or(class.and_then(|c| c.behaviour));
    let def = id.map(|id| rules.behaviour(id));
    let tug = class.is_some_and(|c| has_tractor(&rules.systems, c));
    let mut order = order_for(aim, main_way(def), tug);
    let mut named = named;
    // An order its behaviour cannot fly would be refused, and so would one that needs
    // somebody when the old keys name nobody (`behaviour: hunt` alone): say the behaviour
    // instead.
    let nobody = order.needs_target() && aim.is_none_or(|a| a.of.is_empty());
    if behaviour.is_some() && (nobody || def.is_some_and(|d| !order.fits(d, false) && !order.fits(d, true))) {
        order = Order::Behaviour;
    }
    if order == Order::Behaviour {
        named = named.or(behaviour.map(str::to_string));
    }
    let mut line = Line::new(order);
    line.behaviour = named;
    if let Some(a) = aim {
        line.of = a.of.clone();
        // (`goal.to` means something only to a tug; a line of orders: refuses it elsewhere.)
        line.to = a.to.clone().filter(|_| matches!(order, Order::Capture | Order::StealCargo | Order::Return));
        line.more = a.more.clone();
    }
    line
}

/// The class a group as written is made of (the first, if it names several).
pub fn class_of<'a>(rules: &'a Ruleset, group: &Node) -> Option<&'a ShipClass> {
    names(group, "class").first().and_then(|c| rules.ship_id(c)).map(|id| rules.ship(id))
}

/// What a role, as written in a mission file, is told to do. For a wave pass the wave's
/// entry if it has `orders:` or `path:` of its own, else its role's.
pub fn read(rules: &Ruleset, group: &Node) -> Vec<Line> {
    if let Some(list) = group.get("orders").and_then(Node::as_seq) {
        return read_list(list);
    }
    let class = class_of(rules, group);
    let behaviour = text(group, "behaviour");
    if group.get("path").is_some() {
        let mut line = Line::new(Order::Travel);
        line.own = true;
        return vec![line];
    }
    let goal = group.get("goal").and_then(aim);
    let escort = names(group, "escort").into_iter().next();
    let mut first = old_line(rules, goal.as_ref(), behaviour.as_deref(), class, None);
    if let Some(of) = escort {
        (first.order, first.of, first.behaviour) = (Order::Escort, vec![of], None);
    } else if goal.is_none() && behaviour.is_none() {
        first.own = true;
    }
    let mut out = vec![first];
    if let (Some(when), Some(a)) = (group.get("goal").and_then(|g| text(g, "destroy_when")), goal.as_ref()) {
        let mut line = Line::new(Order::Attack);
        (line.when, line.of) = (Some(when), a.of.clone());
        out.push(line);
    }
    if let Some(change) = group.get("change") {
        let new = text(change, "behaviour");
        // (As the battle does it: a new behaviour without a goal drops the old one.)
        let goal = change.get("goal").and_then(aim).or_else(|| goal.filter(|_| new.is_none()));
        let flown = new.as_deref().or(behaviour.as_deref());
        let mut line = old_line(rules, goal.as_ref(), flown, class, new.clone());
        line.when = text(change, "when");
        out.push(line);
    }
    out
}

/// The `orders:` entry for one line.
fn line_node(line: &Line) -> Node {
    let mut out: Vec<(String, Node)> = Vec::new();
    let mut put = |key: &str, value: Node| out.push((key.to_string(), value));
    if let Some(when) = &line.when {
        put("when", Node::text(when.clone(), 0));
    }
    if line.order != Order::Behaviour {
        put("do", Node::text(line.order.word(), 0));
    }
    match line.of.as_slice() {
        [] => {}
        [one] => put("of", Node::text(one.clone(), 0)),
        many => put("of", Node { value: Value::Seq(many.iter().map(|n| Node::text(n.clone(), 0)).collect()), line: 0 }),
    }
    if let Some(to) = &line.to {
        put("to", Node::text(to.clone(), 0));
    }
    if let Some(b) = &line.behaviour {
        put("behaviour", Node::text(b.clone(), 0));
    }
    out.extend(line.more.iter().cloned());
    Node { value: Value::Map(out), line: 0 }
}

/// The group's entry with `lines` as its `orders:`, in place of `goal:`, `escort:` and
/// `change:`. Lines that are the craft's own way ([`Line::own`]) are left unwritten, and
/// without any other the entry has no `orders:` at all.
pub fn write(group: &Node, lines: &[Line]) -> Node {
    let mut entries: Vec<(String, Node)> = group.as_map().unwrap_or(&[]).to_vec();
    entries.retain(|(k, _)| !["orders", "goal", "escort", "change"].contains(&k.as_str()));
    let list: Vec<Node> = lines.iter().filter(|l| !l.own).map(line_node).collect();
    if !list.is_empty() {
        entries.push(("orders".to_string(), Node { value: Value::Seq(list), line: group.line }));
    }
    Node { value: Value::Map(entries), line: group.line }
}

/// Whether craft of `class` can be given `order` (with the group's `behaviour:`), or why not:
/// for a page that offers orders to choose from. `board` also needs the mission's `boarding:`.
pub fn can(rules: &Ruleset, class: &ShipClass, order: Order, behaviour: Option<&str>) -> Result<(), String> {
    let ask = Ask { line: None, group: behaviour, going: order == Order::Travel };
    resolve(rules, order, ask, class).map(|_| ())
}

#[cfg(test)]
mod tests;
