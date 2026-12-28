//! # A group's orders and path, as a mission writes them
//!
//! ```yaml
//! roles:
//!   grapplers:
//!     class: grappler
//!     orders:
//!       - {do: steal_cargo, of: lamplighter, to: carrier}
//!       - {when: destroyed(carrier), do: escape}
//!   patrol:
//!     class: scout_saucer
//!     path: {points: [[0, 0, -2000], [800, 100, -3000]], then: loop}
//! ```
//!
//! Each line is an [`OrderDef`]. **The last line in the list whose `when:` has once held
//! counts**; the first line may have no `when:` and counts from the start. What the words
//! mean is in [`crate::content::orders`]; [`crate::mission`] gives the orders to the pilots.

use crate::content::orders::{Order, DO_WORDS};
use crate::content::scenario::GoalDef;
use crate::content::schema::{f, Field, Get, Ty, Unit};
use crate::formats::yaml::{Node, Value};
use crate::script::Expr;
use glam::Vec3;

/// One line of a list of orders.
#[derive(Debug, Clone, PartialEq)]
pub struct OrderDef {
    /// From when it counts; `None` = from the start.
    pub when: Option<Expr>,
    pub order: Order,
    /// Whom it is about, as the pilots' goal: `of:` and, for a tug, `to:`, with the goal's
    /// distances and shares. `None` = about nobody.
    pub goal: Option<GoalDef>,
    /// A tug takes what it can from the target at once, without waiting for it to be
    /// disabled (`steal_cargo`).
    pub cargo: bool,
    /// The role whose hangar `return` goes back to (`to:`; default the group's `home:`).
    pub to: Option<String>,
    /// The behaviour named on the line.
    pub behaviour: Option<String>,
    /// `travel`, `patrol`, `circle`: a place instead of a role.
    pub point: Option<Vec3>,
    /// `patrol`, `circle`: how far round, metres.
    pub radius: Option<f32>,
}

/// Points a group flies through (`path:`).
#[derive(Debug, Clone, PartialEq)]
pub struct PathDef {
    /// In the mission's coordinates, as `player.position`: −Z is straight ahead.
    pub points: Vec<Vec3>,
    /// From the last point back to the first (`then: loop`), else it stops there.
    pub loops: bool,
}

/// A point `[x, y, z]`.
fn point(node: &Node) -> Option<Vec3> {
    let n: Vec<f32> = node.as_seq()?.iter().filter_map(|v| v.as_str()?.trim().parse().ok()).collect();
    (n.len() == 3 && n.iter().all(|v| v.is_finite())).then(|| Vec3::new(n[0], n[1], n[2]))
}

impl PathDef {
    /// Reads `path: [[x, y, z], …]` or `path: {points: [[…]], then: loop}`.
    pub fn parse(node: &Node) -> Result<PathDef, String> {
        let g = Get(node);
        let list = node.as_seq().or_else(|| g.node("points")?.as_seq()).ok_or("path: needs points: [[x, y, z], …]")?;
        let points = list
            .iter()
            .map(|p| point(p).ok_or("path: each point is [x, y, z], metres"))
            .collect::<Result<Vec<_>, _>>()?;
        if points.is_empty() {
            return Err("path: needs at least one point".into());
        }
        let loops = match g.str("then").map(str::to_ascii_lowercase).as_deref() {
            None | Some("stop") => false,
            Some("loop") => true,
            Some(other) => return Err(format!("path.then: '{other}' is not loop or stop")),
        };
        Ok(PathDef { points, loops })
    }
}

/// The goal the order gives the pilots, built the way `goal:` itself is read, so that its
/// distances and shares mean the same.
fn goal(order: Order, line: &Node, of: &[String]) -> Result<Option<GoalDef>, String> {
    if of.is_empty() {
        return Ok(None);
    }
    // What a tug or a fighter is to do with them.
    let kind = match order {
        Order::Attack | Order::Destroy | Order::Behaviour => "attack",
        Order::Disable | Order::Capture | Order::StealCargo => "take",
        // Everything else only needs to know where they are.
        _ => "guard",
    };
    let text = |s: &str| Node::text(s, 0);
    let mut entries =
        vec![(kind.to_string(), Node { value: Value::Seq(of.iter().map(|n| text(n)).collect()), line: 0 })];
    let tuning: &[&str] = match order {
        Order::Attack | Order::Destroy | Order::Behaviour => &["leash", "respond", "chance", "attackers", "at_least"],
        Order::Disable => &["leash", "respond", "at_least"],
        Order::Defend => &["leash", "respond", "near_me"],
        Order::Capture => &["to", "leash", "respond"],
        Order::StealCargo => &["to"],
        _ => &[],
    };
    let g = Get(line);
    for &key in tuning {
        entries.extend(g.node(key).map(|v| (key.to_string(), v.clone())));
    }
    let wrapped =
        Node { value: Value::Map(vec![("goal".to_string(), Node { value: Value::Map(entries), line: 0 })]), line: 0 };
    let mut goal = GoalDef::parse(Get(&wrapped))?;
    // `destroy` is `attack` with somebody who always stays on it.
    if let Some(g) = goal.as_mut().filter(|g| order == Order::Destroy && g.share.is_none()) {
        g.at_least = g.at_least.max(1);
    }
    Ok(goal)
}

/// Reads an `orders:` list. `roles` are the mission's role names; `cond` compiles a
/// condition of the battle.
pub fn parse_list(
    node: &Node,
    roles: &[String],
    cond: &dyn Fn(&str, &str) -> Result<Expr, String>,
) -> Result<Vec<OrderDef>, String> {
    let lines = node.as_seq().filter(|l| !l.is_empty()).ok_or("orders: a list of lines {when, do, of, …}")?;
    let mut out = Vec::new();
    for (k, line) in lines.iter().enumerate() {
        let at = |m: String| format!("orders[{k}]: {m}");
        let g = Get(line);
        if let Some((key, _)) = line.as_map().and_then(|m| m.iter().find(|(key, _)| !KEYS.contains(&key.as_str()))) {
            return Err(at(format!("unknown key '{key}'")));
        }
        let behaviour = g.str("behaviour").map(str::to_string);
        let order = match g.str("do") {
            Some(word) => Order::parse(word).ok_or(at(format!("do: '{word}' is not an order")))?,
            None if behaviour.is_some() => Order::Behaviour,
            None => return Err(at("needs do: (an order) or behaviour:".into())),
        };
        if let Some(why) = order.not_yet() {
            return Err(at(format!("do: {}: {why}", order.word())));
        }
        if order == Order::Behaviour && behaviour.is_none() {
            return Err(at("do: behaviour needs behaviour:".into()));
        }
        let when = match g.str("when") {
            Some(t) => Some(cond(t, &at("when".into()))?),
            None if k > 0 => return Err(at("needs when:, as every line but the first".into())),
            None => None,
        };
        let names = |key: &str| -> Result<Vec<String>, String> {
            let list = match g.str(key) {
                Some(one) => vec![one.to_ascii_lowercase()],
                None => g.list(key).iter().map(|x| x.to_ascii_lowercase()).collect(),
            };
            match list.iter().find(|n| !roles.contains(n) && *n != super::PASSENGER) {
                Some(unknown) => Err(at(format!("{key}: no role '{unknown}'"))),
                None => Ok(list),
            }
        };
        let of = names("of")?;
        let to = names("to")?.into_iter().next();
        if of.is_empty() && order.needs_target() {
            return Err(at(format!("do: {} needs of: (a role)", order.word())));
        }
        if to.is_some() && !matches!(order, Order::Capture | Order::StealCargo | Order::Return) {
            return Err(at("to: goes with capture, steal_cargo and return".into()));
        }
        let place = match g.node("point") {
            Some(n) => Some(point(n).ok_or(at("point: [x, y, z], metres".into()))?),
            None => None,
        };
        if place.is_some() && !matches!(order, Order::Travel | Order::Patrol | Order::Circle) {
            return Err(at("point: goes with travel, patrol and circle".into()));
        }
        out.push(OrderDef {
            when,
            order,
            goal: goal(order, line, &of).map_err(at)?,
            cargo: order == Order::StealCargo,
            to,
            behaviour,
            point: place,
            radius: g.qty("radius", Unit::Distance).map(|r| r.max(10.0)),
        });
    }
    Ok(out)
}

/// A group (or wave) with a `path:` and no orders travels it.
pub fn travel_only() -> OrderDef {
    OrderDef {
        when: None,
        order: Order::Travel,
        goal: None,
        cargo: false,
        to: None,
        behaviour: None,
        point: None,
        radius: None,
    }
}

/// The keys a line may have.
const KEYS: [&str; 13] = [
    "when",
    "do",
    "of",
    "to",
    "behaviour",
    "point",
    "radius",
    "leash",
    "respond",
    "near_me",
    "chance",
    "attackers",
    "at_least",
];

/// The `orders:` key of a group or wave, for the schema.
pub fn orders_field() -> Field {
    let name = || Ty::Name;
    let names = || Ty::Either(Box::new(Ty::Name), Box::new(Ty::List(Box::new(Ty::Name))));
    let distance = || Ty::Qty(Unit::Distance);
    let line = Ty::Struct(vec![
        f("when", Ty::Condition, "from when it counts; only the first line may leave it out (from the start)"),
        f("do", Ty::Enum(&DO_WORDS), "the order"),
        f("of", names(), "the role, or roles, it is about"),
        f("to", name(), "capture, steal_cargo: the role the catch is brought to; return: whose hangar"),
        f("behaviour", name(), "a behaviour to fly it with, instead of the table's"),
        f("point", Ty::Numbers(3), "travel, patrol, circle: a place [x, y, z] instead of a role"),
        f("radius", distance(), "patrol, circle: how far round"),
        f("leash", distance(), "as goal.leash"),
        f("respond", distance(), "as goal.respond"),
        f("near_me", distance(), "defend: as goal.near_me"),
        f("chance", Ty::Qty(Unit::Fraction), "attack, destroy: as goal.chance"),
        f("attackers", Ty::Num, "attack, destroy: as goal.attackers"),
        f("at_least", Ty::Num, "as goal.at_least (destroy: at least 1)"),
    ]);
    f("orders", Ty::List(Box::new(line)), "what they are told to do: the last line whose when: has held counts")
}

/// The `path:` key of a group or wave, for the schema.
pub fn path_field() -> Field {
    let points = || Ty::List(Box::new(Ty::Numbers(3)));
    let full = Ty::Struct(vec![
        f("points", points(), "the points, [x, y, z] in metres"),
        f("then", Ty::Enum(&["stop", "loop"]), "after the last one: stop there (default) or loop"),
    ]);
    f(
        "path",
        Ty::Either(Box::new(points()), Box::new(full)),
        "points they fly through (travel; with no orders they do so from the start)",
    )
}
