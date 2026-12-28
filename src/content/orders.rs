//! # Orders: what a group is told to do
//!
//! A mission can say what a group does in plain words (`orders: [{do: dock, of: station}]`)
//! instead of naming behaviours. This module is the meaning of those words:
//!
//! - [`Order`] is the list of words;
//! - [`OrderTable`] is the rules' `orders:` section, which says **which behaviour flies** an
//!   order for a craft class or a kind of craft. It is data, so a mod's craft can fly the
//!   same orders in its own way;
//! - [`resolve`] puts the two together for one craft, and says clearly why when there is no
//!   way to fly an order.
//!
//! The goal an order carries (whom to attack, whom to guard) is part of the word itself
//! and is not in the table; see [`crate::content::mission::OrderDef`]. [`words`] turns
//! groups as written into these words and back, for the mission editor.
//!
//! ## Layers
//!
//! Only rules data here: no world, no drawing. [`crate::mission`] gives the orders to the
//! pilots during a battle.

use super::behaviour::{BehaviourDef, BehaviourId, Manoeuvre};
use super::equipment::{SystemDef, SystemKind};
use super::rules::{Ruleset, ShipClass, ShipKind};
use super::schema::{f, Field, Get, Ty};

pub mod words;

/// The behaviour the engine brings for flying a mission's `path:` in a pack that has no
/// `orders:` table.
pub const BUILTIN_PATH: &str = "builtin_path";

/// What a group can be told to do. `Copy` because it is only a tag, like a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Attack,
    Destroy,
    Disable,
    Defend,
    Follow,
    Escort,
    Dock,
    StealCargo,
    Capture,
    Board,
    Travel,
    Patrol,
    Circle,
    Escape,
    Return,
    StandOff,
    LayMines,
    Hold,
    /// Any behaviour of the pack, by name (`behaviour:`).
    Behaviour,
    /// In the design, but not in the engine yet.
    Scan,
}

/// Every order with its word in the files and its name on a page.
const WORDS: [(Order, &str, &str); 20] = [
    (Order::Attack, "attack", "Attack"),
    (Order::Destroy, "destroy", "Destroy"),
    (Order::Disable, "disable", "Disable"),
    (Order::Defend, "defend", "Defend"),
    (Order::Follow, "follow", "Follow"),
    (Order::Escort, "escort", "Escort"),
    (Order::Dock, "dock", "Dock"),
    (Order::StealCargo, "steal_cargo", "Steal cargo of"),
    (Order::Capture, "capture", "Capture"),
    (Order::Board, "board", "Board"),
    (Order::Travel, "travel", "Travel"),
    (Order::Patrol, "patrol", "Patrol"),
    (Order::Circle, "circle", "Circle"),
    (Order::Escape, "escape", "Escape"),
    (Order::Return, "return", "Return to mothership"),
    (Order::StandOff, "stand_off", "Stand off"),
    (Order::LayMines, "lay_mines", "Lay mines"),
    (Order::Hold, "hold", "Hold"),
    (Order::Behaviour, "behaviour", "Behaviour"),
    (Order::Scan, "scan", "Scan"),
];

impl Order {
    /// Every order the engine can carry out, in the order a list on a page shows them.
    pub fn all() -> impl Iterator<Item = Order> {
        WORDS.iter().map(|w| w.0).filter(|o| o.not_yet().is_none())
    }

    /// The word in the files (`do: steal_cargo`).
    pub fn word(self) -> &'static str {
        // (Every variant is in the table: `every_order_has_words` proves it.)
        WORDS.iter().find(|w| w.0 == self).map_or("", |w| w.1)
    }

    /// The name on a page.
    pub fn label(self) -> &'static str {
        WORDS.iter().find(|w| w.0 == self).map_or("", |w| w.2)
    }

    /// The order with this word, in any case.
    pub fn parse(word: &str) -> Option<Order> {
        WORDS.iter().find(|w| w.1.eq_ignore_ascii_case(word.trim())).map(|w| w.0)
    }

    /// Why the engine cannot carry this order out yet; `None` = it can.
    pub fn not_yet(self) -> Option<&'static str> {
        match self {
            Order::LayMines => Some("the engine cannot lay mines yet"),
            Order::Scan => Some("only the passenger's seekers can scan yet (passenger: {seekers: …})"),
            _ => None,
        }
    }

    /// Whether the order means nothing without saying of whom (`of:`).
    pub fn needs_target(self) -> bool {
        matches!(
            self,
            Order::Attack
                | Order::Destroy
                | Order::Disable
                | Order::Defend
                | Order::Follow
                | Order::Escort
                | Order::Dock
                | Order::Capture
        )
    }

    /// The manoeuvres of which a behaviour needs one to carry the order out. `going` says
    /// that a travelling group has somewhere to go (a role, a point or a path) rather than
    /// just straight on. Empty = any behaviour will do.
    pub fn manoeuvres(self, going: bool) -> &'static [Manoeuvre] {
        use Manoeuvre as M;
        match self {
            Order::Attack | Order::Destroy | Order::Disable | Order::Defend => &[M::Attack, M::Turret, M::StandOff],
            Order::Follow | Order::Escort => &[M::Escort],
            Order::Dock | Order::Board => &[M::Dock],
            Order::StealCargo | Order::Capture => &[M::Tow],
            Order::Travel if going => &[M::Path],
            Order::Travel => &[M::Travel, M::Path],
            Order::Patrol | Order::Circle => &[M::Patrol],
            Order::Escape => &[M::Retreat, M::Travel],
            Order::Return => &[M::Hangar],
            Order::StandOff => &[M::StandOff],
            Order::Hold => &[M::Hold, M::Idle],
            Order::Behaviour | Order::LayMines | Order::Scan => &[],
        }
    }

    /// Whether `behaviour` can carry the order out.
    pub fn fits(self, behaviour: &BehaviourDef, going: bool) -> bool {
        let wanted = self.manoeuvres(going);
        wanted.is_empty() || behaviour.states.iter().any(|s| wanted.contains(&s.manoeuvre))
    }

    /// Orders whose goal does the work, so that a pilot's own way of flying serves.
    fn flown_as_one_likes(self) -> bool {
        matches!(self, Order::Attack | Order::Destroy | Order::Disable | Order::Defend)
    }
}

/// The words a mission's `do:` may be: [`Order::all`], as a fixed list for the schema.
pub const DO_WORDS: [&str; 18] = [
    "attack",
    "destroy",
    "disable",
    "defend",
    "follow",
    "escort",
    "dock",
    "steal_cargo",
    "capture",
    "board",
    "travel",
    "patrol",
    "circle",
    "escape",
    "return",
    "stand_off",
    "hold",
    "behaviour",
];

/// What the table says about one order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// The behaviour for any class.
    pub behaviour: Option<BehaviourId>,
    /// Per kind of craft, which goes before `behaviour`.
    pub kinds: Vec<(ShipKind, BehaviourId)>,
    /// Per class id (lower case), which goes before `kinds`.
    pub classes: Vec<(String, BehaviourId)>,
}

impl Entry {
    /// The behaviour for a craft of `class`, if the entry names one.
    pub fn for_class(&self, class: &ShipClass) -> Option<BehaviourId> {
        let by_class = self.classes.iter().find(|(c, _)| class.id.eq_ignore_ascii_case(c));
        let by_kind = || self.kinds.iter().find(|(k, _)| *k == class.kind).map(|(_, b)| *b);
        by_class.map(|(_, b)| *b).or_else(by_kind).or(self.behaviour)
    }
}

/// The rules' `orders:` section.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OrderTable {
    entries: Vec<(Order, Entry)>,
}

impl OrderTable {
    /// What the table says about `order`.
    pub fn get(&self, order: Order) -> Option<&Entry> {
        self.entries.iter().find(|(o, _)| *o == order).map(|(_, e)| e)
    }

    /// Reads the section. `order: behaviour` is short for `order: {behaviour: …}`. Problems
    /// are added to `errors`; what is right is kept.
    pub fn parse(
        node: &crate::formats::yaml::Node,
        behaviours: &[BehaviourDef],
        classes: &[ShipClass],
        errors: &mut Vec<String>,
    ) -> OrderTable {
        let mut table = OrderTable::default();
        for (word, value) in node.as_map().unwrap_or(&[]) {
            let at = format!("orders.{word}");
            let order = match Order::parse(word) {
                Some(Order::Behaviour) | None => {
                    errors.push(format!("{at}: not an order"));
                    continue;
                }
                Some(o) => match o.not_yet() {
                    Some(why) => {
                        errors.push(format!("{at}: {why}"));
                        continue;
                    }
                    None => o,
                },
            };
            let mut behaviour = |name: &str, at: String| {
                let found = behaviours.iter().position(|b| b.id.eq_ignore_ascii_case(name));
                let Some(k) = found else {
                    errors.push(format!("{at}: unknown behaviour '{name}'"));
                    return None;
                };
                // (A travel entry serves both ways of travelling.)
                if !order.fits(&behaviours[k], false) && !order.fits(&behaviours[k], true) {
                    errors.push(format!("{at}: behaviour '{name}' has no state that can {}", order.word()));
                    return None;
                }
                Some(BehaviourId(k as u16))
            };
            let mut entry = Entry::default();
            if let Some(name) = value.as_str() {
                entry.behaviour = behaviour(name, at.clone());
            }
            let g = Get(value);
            if let Some(name) = g.str("behaviour") {
                entry.behaviour = behaviour(name, format!("{at}.behaviour"));
            }
            let mut unknown = Vec::new();
            for (kind, name) in g.map("kinds") {
                let at = format!("{at}.kinds.{kind}");
                let id = behaviour(name.as_str().unwrap_or(""), at.clone());
                match ShipKind::parse(kind) {
                    Some(k) => entry.kinds.extend(id.map(|b| (k, b))),
                    None => unknown.push(format!("{at}: not a kind of craft")),
                }
            }
            for (class, name) in g.map("classes") {
                let at = format!("{at}.classes.{class}");
                let id = behaviour(name.as_str().unwrap_or(""), at.clone());
                if !classes.iter().any(|c| c.id.eq_ignore_ascii_case(class)) {
                    unknown.push(format!("{at}: unknown class"));
                }
                entry.classes.extend(id.map(|b| (class.to_ascii_lowercase(), b)));
            }
            errors.append(&mut unknown);
            table.entries.push((order, entry));
        }
        table
    }
}

/// The rules section, for the schema.
pub fn schema() -> Vec<Field> {
    let name = || Ty::Name;
    let entry = Ty::Def(vec![
        f("behaviour", name(), "the behaviour that flies the order, for any class"),
        f("kinds", Ty::Dict(Box::new(name())), "per kind of craft (fighter, capital, …): a behaviour"),
        f("classes", Ty::Dict(Box::new(name())), "per class id: a behaviour"),
    ]);
    Order::all()
        .filter(|o| *o != Order::Behaviour)
        .map(|o| f(o.word(), Ty::Either(Box::new(name()), Box::new(entry.clone())), "who flies this order"))
        .collect()
}

/// What [`resolve`] is asked.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ask<'a> {
    /// The order line's own `behaviour:`.
    pub line: Option<&'a str>,
    /// The group's `behaviour:`.
    pub group: Option<&'a str>,
    /// A travelling group has somewhere to go.
    pub going: bool,
}

/// Which behaviour a craft of `class` flies `order` with. `Ok(None)`: its own, as it came
/// into the battle. The line's own `behaviour:` counts first, then the group's if it can do
/// this, then the rules' table, then the class's.
pub fn resolve(rules: &Ruleset, order: Order, ask: Ask, class: &ShipClass) -> Result<Option<BehaviourId>, String> {
    if let Some(why) = order.not_yet() {
        return Err(format!("{}: {why}", order.word()));
    }
    if matches!(order, Order::StealCargo | Order::Capture) && !has_tractor(&rules.systems, class) {
        return Err(format!("{}: {} has no tractor beam", order.word(), class.id));
    }
    if let Some(name) = ask.line {
        let id = rules.behaviour_id(name).ok_or(format!("unknown behaviour '{name}'"))?;
        return match order.fits(rules.behaviour(id), ask.going) {
            true => Ok(Some(id)),
            false => Err(format!("behaviour '{name}' has no state that can {}", order.word())),
        };
    }
    let fits = |id: &BehaviourId| order.fits(rules.behaviour(*id), ask.going);
    if let Some(id) = ask.group.and_then(|g| rules.behaviour_id(g)).filter(fits) {
        return Ok(Some(id));
    }
    if let Some(id) = rules.orders.get(order).and_then(|e| e.for_class(class)).filter(fits) {
        return Ok(Some(id));
    }
    // The class's own way of flying, or the engine's plain attack for one that names none.
    let own = class.behaviour.map(|b| rules.behaviour(b));
    if own.map_or(order.flown_as_one_likes(), |b| order.fits(b, ask.going)) {
        return Ok(None);
    }
    if order == Order::Travel && ask.going {
        if let Some(id) = rules.behaviour_id(BUILTIN_PATH) {
            return Ok(Some(id));
        }
    }
    Err(format!(
        "{}: the rules do not say how {} flies this (write it in the rules' orders.{} table, or give the line a behaviour:)",
        order.word(),
        class.id,
        order.word()
    ))
}

/// Whether one of the class's systems is a tractor beam.
fn has_tractor(systems: &[SystemDef], class: &ShipClass) -> bool {
    class.systems.iter().any(|s| systems.get(s.0 as usize).is_some_and(|s| s.kind == SystemKind::Tractor))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_order_has_words() {
        for (order, word, label) in WORDS {
            assert_eq!(Order::parse(word), Some(order));
            assert_eq!((order.word(), order.label()), (word, label));
        }
        assert_eq!(Order::all().map(Order::word).collect::<Vec<_>>(), DO_WORDS);
        assert!(Order::parse("dance").is_none());
    }
}
