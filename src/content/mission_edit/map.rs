//! # What the map changes
//!
//! The editor's map ([`crate::app::editor`]) picks things ([`Target`]), drags them, puts new
//! ones down and takes them away. What each of these does to the mission file is worked out
//! here, without drawing, as a list of [`Change`]s for [`super::Doc::set_all`].
//!
//! **How a place is written is kept.** A group given by distance and bearing from another
//! group stays so: dragging it changes the two numbers, and never turns them into a fixed
//! point. What a place is measured from, and where it comes to, is told by the battlefield's
//! plan ([`crate::mission::plan`]), which uses the battle's own arithmetic.

use super::{fields, Change};
use crate::content::mission::{bearing_dir, bearing_of};
use crate::content::schema::{Ty, Unit};
use crate::formats::yaml::{Node, Value};
use glam::Vec3;

/// Something on the map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The player's start.
    Start,
    /// A group of ships, by its role name.
    Role(String),
    /// One of the mission's `jump_points:`, counted from 0.
    Jump(usize),
    /// One of its `objects:`.
    Object(usize),
    /// A field of rocks or mines: the single `asteroids:`/`minefield:` (`None`), or one of the
    /// lists `asteroid_fields:`/`minefields:`.
    Field { mines: bool, index: Option<usize> },
    /// The black hole.
    Hole,
    /// The ion storm, which is everywhere.
    Storm,
    /// Not a thing: the environment, sun and stars.
    Surroundings,
}

/// What dragging needs to know of where something stands now ([`crate::mission::plan`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stands {
    /// What its distance and bearing are measured from.
    pub origin: Vec3,
    /// The place itself (for a group: the middle it arrives round).
    pub centre: Vec3,
    /// Its bearing is drawn by lot, so only the distance can be dragged.
    pub by_lot: bool,
}

/// A number node.
fn number(x: f32) -> Node {
    // (`+ 0.0` turns a "-0" into "0".)
    Node::text(format!("{}", (x * 100.0).round() / 100.0 + 0.0), 0)
}

/// `[x, y, z]`.
fn numbers(values: &[f32]) -> Node {
    Node { value: Value::Seq(values.iter().map(|v| number(*v)).collect()), line: 0 }
}

/// A word, unquoted.
fn word(text: &str) -> Node {
    Node::text(text, 0)
}

/// A mapping.
fn map(entries: Vec<(&str, Node)>) -> Node {
    Node { value: Value::Map(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect()), line: 0 }
}

/// `850m` or `1.25km`, as missions write distances.
pub fn length(metres: f32) -> String {
    let m = metres.max(0.0).round();
    if m >= 1000.0 {
        format!("{}km", (m / 10.0).round() / 100.0)
    } else {
        format!("{m}m")
    }
}

/// `x` to the nearest multiple of `step`.
pub fn snap(x: f32, step: f32) -> f32 {
    (x / step).round() * step + 0.0
}

fn snap3(p: Vec3, step: f32) -> Vec3 {
    Vec3::new(snap(p.x, step), snap(p.y, step), snap(p.z, step))
}

/// The path of the target's own mapping in the mission.
pub fn path(mission: &Node, target: &Target) -> Vec<String> {
    let parts = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    match target {
        Target::Start => parts(&["player"]),
        Target::Role(name) => {
            // Ids do not mind the case; the file's own spelling is used.
            let roles = mission.get("roles").and_then(Node::as_map).unwrap_or(&[]);
            let key = roles.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map_or(name.as_str(), |(k, _)| k);
            parts(&["roles", key])
        }
        Target::Jump(k) => parts(&["jump_points", &k.to_string()]),
        Target::Object(k) => parts(&["objects", &k.to_string()]),
        Target::Field { mines, index: None } => parts(&["hazards", if *mines { "minefield" } else { "asteroids" }]),
        Target::Field { mines, index: Some(k) } => {
            parts(&["hazards", if *mines { "minefields" } else { "asteroid_fields" }, &k.to_string()])
        }
        Target::Hole => parts(&["hazards", "black_hole"]),
        Target::Storm => parts(&["hazards", "ion_storm"]),
        Target::Surroundings => Vec::new(),
    }
}

/// The node at `path`; a number counts in a list.
pub fn at<'a>(node: &'a Node, path: &[String]) -> Option<&'a Node> {
    let parts: Vec<&str> = path.iter().map(String::as_str).collect();
    super::get(node, &parts).filter(|n| !n.is_null())
}

fn joined(path: &[String], more: &[&str]) -> Vec<String> {
    path.iter().cloned().chain(more.iter().map(|s| s.to_string())).collect()
}

/// A value the editor may overwrite: not one written per difficulty level.
fn plain(mission: &Node, path: &[String]) -> Result<(), String> {
    match at(mission, path) {
        Some(n) if n.get("per_level").is_some() => {
            Err(format!("{} is set per difficulty level: change it in the file", path.join(".")))
        }
        _ => Ok(()),
    }
}

/// `[x, y, z]` of a key, or zero.
fn point(mission: &Node, path: &[String]) -> Vec3 {
    let v: Vec<f32> = at(mission, path)
        .and_then(Node::as_seq)
        .unwrap_or(&[])
        .iter()
        .filter_map(|n| n.as_str()?.parse().ok())
        .collect();
    match v.as_slice() {
        [x, y, z] => Vec3::new(*x, *y, *z),
        _ => Vec3::ZERO,
    }
}

/// The changes that move `target` by `delta` metres, rounding to `step`.
pub fn drag(mission: &Node, target: &Target, stands: Stands, delta: Vec3, step: f32) -> Result<Vec<Change>, String> {
    let base = path(mission, target);
    // A point written out: move it and round it.
    let moved = |rel: &[&str]| -> Result<Vec<Change>, String> {
        let p = joined(&base, rel);
        plain(mission, &p)?;
        let new = snap3(point(mission, &p) + delta, step);
        Ok(vec![(p, Some(numbers(&new.to_array())))])
    };
    match target {
        Target::Start => moved(&["position"]),
        Target::Object(_) => moved(&["position"]),
        Target::Field { .. } => moved(&["center"]),
        Target::Hole => moved(&["position"]),
        Target::Storm | Target::Surroundings => Err("it has no place".into()),
        Target::Role(_) | Target::Jump(_) => {
            let at = if matches!(target, Target::Role(_)) { joined(&base, &["at"]) } else { base };
            plain(mission, &at)?;
            let (distance, bearing) = (joined(&at, &["distance"]), joined(&at, &["bearing"]));
            plain(mission, &distance)?;
            plain(mission, &bearing)?;
            let way = stands.centre + delta - stands.origin;
            let mut out = vec![(distance, Some(word(&length(snap(way.length(), step)))))];
            // A bearing drawn by lot stays so; on the spot itself there is no direction.
            if !stands.by_lot && way.length() >= step * 0.5 {
                let [yaw, pitch] = bearing_of(way.normalize_or(Vec3::NEG_Z));
                out.push((bearing, Some(numbers(&[snap(yaw, 0.1), snap(pitch, 0.1)]))));
            }
            Ok(out)
        }
    }
}

/// Where distance and bearing, as [`drag`] writes them, put something.
pub fn placed(origin: Vec3, distance: f32, bearing: [f32; 2]) -> Vec3 {
    origin + bearing_dir(bearing) * distance
}

/// How a property is changed.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Typed.
    Typed,
    /// Typed, or stepped through these.
    Choice(Vec<String>),
    /// Only shown.
    Shown,
}

/// One number or word of the chosen thing, as the panel shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Prop {
    pub label: &'static str,
    /// What is written; for something not written, what the game takes then.
    pub value: String,
    /// The key is not written.
    pub unset: bool,
    pub kind: Kind,
    /// Where it is in the mission.
    pub path: Vec<String>,
    /// What may be typed.
    pub ty: Ty,
    /// The word that stands for "not written".
    pub none: &'static str,
}

/// The names the choices are drawn from: what the pack and its bases have.
#[derive(Debug, Clone, Default)]
pub struct Names {
    pub classes: Vec<String>,
    pub factions: Vec<String>,
    pub environments: Vec<String>,
}

/// The roles of the mission, as written.
pub fn roles(mission: &Node) -> Vec<String> {
    mission.get("roles").and_then(Node::as_map).unwrap_or(&[]).iter().map(|(k, _)| k.clone()).collect()
}

/// The properties of `target`.
pub fn properties(mission: &Node, target: &Target, names: &Names) -> Vec<Prop> {
    let base = path(mission, target);
    let prop = |label, rel: &[&str], ty: Ty, none: &'static str, kind: Kind| {
        let p = joined(&base, rel);
        let node = at(mission, &p);
        let shown = node.map(fields::show);
        let kind = match shown {
            Some(None) => Kind::Shown, // per difficulty level
            _ => kind,
        };
        let value = match &shown {
            Some(Some(v)) => v.clone(),
            Some(None) => "per difficulty level".into(),
            None => none.to_string(),
        };
        Prop { label, value, unset: node.is_none(), kind, path: p, ty, none }
    };
    let typed = || Kind::Typed;
    let choice = |list: &[String], extra: &[&str]| {
        Kind::Choice(extra.iter().map(|s| s.to_string()).chain(list.iter().cloned()).collect())
    };
    let vec3 = Ty::Numbers(3);
    let distance = Ty::Qty(Unit::Distance);
    let count = Ty::Either(Box::new(Ty::Num), Box::new(Ty::Numbers(2)));
    let class = Ty::Either(Box::new(Ty::Name), Box::new(Ty::List(Box::new(Ty::Name))));
    let bearing = Ty::Either(Box::new(Ty::Enum(&["random"])), Box::new(Ty::Numbers(2)));
    // From where, how far and which way: the same for groups and jump points.
    let place = |rel: &[&str], own: Option<&str>| {
        let with = |k: &'static str| rel.iter().copied().chain([k]).collect::<Vec<_>>();
        let others: Vec<String> = roles(mission).into_iter().filter(|r| Some(r.as_str()) != own).collect();
        vec![
            prop("From", &with("from"), Ty::Name, "player", choice(&others, &["player"])),
            prop("Distance", &with("distance"), distance.clone(), "0m", typed()),
            prop("Bearing", &with("bearing"), bearing.clone(), "0, 0", typed()),
        ]
    };
    match target {
        Target::Start => vec![prop("Position", &["position"], vec3, "0, 0, 0", typed())],
        Target::Role(name) => {
            let faction = choice(&names.factions, &["class's own"]);
            let mut out = vec![
                prop("Class", &["class"], class, "", choice(&names.classes, &[])),
                prop("Faction", &["faction"], Ty::Name, "class's own", faction),
                prop("How many", &["count"], count, "1", typed()),
            ];
            out.extend(place(&["at"], Some(name)));
            let spread = prop("Spread", &["at", "spread"], distance, "120m", typed());
            let mut ways: Vec<String> = ["here", "random", "other", "nearest"].map(String::from).to_vec();
            let points = mission.get("jump_points").and_then(Node::as_seq).map_or(0, <[Node]>::len);
            ways.extend((1..=points).map(|n| n.to_string()));
            let hangar = prop("Hangar of", &["at", "hangar"], Ty::Name, "none", Kind::Shown);
            let by = prop("Jump point", &["at", "jump_point"], Ty::Name, "here", Kind::Choice(ways));
            out.extend([spread, if hangar.unset { by } else { hangar }]);
            out.push(prop("Heading", &["heading"], Ty::Numbers(2), "at the player", typed()));
            out
        }
        Target::Jump(_) => place(&[], None),
        Target::Object(_) => vec![
            prop("Class", &["class"], Ty::Name, "", choice(&names.classes, &[])),
            prop("Faction", &["faction"], Ty::Name, "class's own", choice(&names.factions, &["class's own"])),
            prop("Position", &["position"], vec3, "0, 0, 0", typed()),
            prop("Heading", &["heading"], Ty::Numbers(2), "0, 0", typed()),
            prop("Spin", &["spin"], Ty::Num, "0", typed()),
            prop("Scenery", &["scenery"], Ty::Bool, "no", choice(&[], &["yes", "no"])),
        ],
        Target::Field { mines, .. } => vec![
            prop("Class", &["class"], Ty::Name, "", choice(&names.classes, &[])),
            prop("How many", &["count"], Ty::Num, if *mines { "20" } else { "40" }, typed()),
            prop("Radius", &["radius"], distance, if *mines { "2km" } else { "5km" }, typed()),
            prop("Centre", &["center"], vec3, "0, 0, 0", typed()),
            prop("Spin", &["spin"], Ty::Num, "4", typed()),
            prop("Faction", &["faction"], Ty::Name, "class's own", choice(&names.factions, &["class's own"])),
            prop("Around each", &["around"], Ty::Name, "nobody", choice(&roles(mission), &["nobody"])),
        ],
        Target::Hole => vec![
            prop("Position", &["position"], vec3, "0, 0, 0", typed()),
            prop("Pull", &["pull"], Ty::Num, "15", typed()),
            prop("Radius", &["radius"], distance, "400m", typed()),
        ],
        Target::Storm => vec![prop("Radar range", &["sensors"], Ty::Qty(Unit::Fraction), "40%", typed())],
        Target::Surroundings => vec![
            prop("Around", &["environment"], Ty::Name, "open space", choice(&names.environments, &["open space"])),
            prop("Sun", &["sun"], vec3, "-0.4, 0.45, -0.8", typed()),
            prop("Star field", &["starfield_seed"], Ty::Num, "1", typed()),
        ],
    }
}

/// The change that puts what was typed (or picked) into a property.
pub fn set(prop: &Prop, typed: &str) -> Result<Change, String> {
    let t = typed.trim();
    if prop.kind == Kind::Shown {
        return Err(format!("{} is changed in the file", prop.label));
    }
    if t.is_empty() || t == prop.none && matches!(prop.kind, Kind::Choice(_)) {
        return Ok((prop.path.clone(), None));
    }
    Ok((prop.path.clone(), fields::read(&prop.ty, t)?))
}

/// The whole of a list with `item` at its end, and that item's place in it.
fn appended(mission: &Node, path: &[&str], item: Node) -> (Change, usize) {
    let mut items = super::get(mission, path).and_then(Node::as_seq).unwrap_or(&[]).to_vec();
    items.push(item);
    let at = items.len() - 1;
    let change = (path.iter().map(|s| s.to_string()).collect(), Some(Node { value: Value::Seq(items), line: 0 }));
    (change, at)
}

/// Distance and bearing of `place` from the player's start, to write.
fn from_start(start: Vec3, place: Vec3) -> Vec<(&'static str, Node)> {
    let way = place - start;
    let [yaw, pitch] = bearing_of(way.normalize_or(Vec3::NEG_Z));
    vec![
        ("distance", word(&length(snap(way.length(), 10.0)))),
        ("bearing", numbers(&[snap(yaw, 0.1), snap(pitch, 0.1)])),
    ]
}

/// What can be put down.
#[derive(Debug, Clone, PartialEq)]
pub enum New {
    /// The player's start (it is moved: there is only one).
    Start,
    /// A group of one ship or station. `still`: it never moves by itself.
    Group {
        class: String,
        faction: Option<String>,
        still: bool,
    },
    Jump,
    /// One thing by itself.
    Object {
        class: String,
        faction: Option<String>,
        scenery: bool,
    },
    /// A field of rocks or mines.
    Field {
        class: String,
        mines: bool,
    },
    Hole,
    Storm,
}

/// The changes that put `new` down at `place` (metres), and what is then picked. `start` is
/// the player's start.
pub fn add(mission: &Node, new: &New, start: Vec3, place: Vec3) -> Result<(Vec<Change>, Target), String> {
    let place = snap3(place, 10.0);
    let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let has = |p: &[&str]| super::get(mission, p).is_some_and(|n| !n.is_null());
    let owned = |mut entries: Vec<(&'static str, Node)>, faction: &Option<String>| {
        if let Some(f) = faction {
            entries.push(("faction", word(f)));
        }
        map(entries)
    };
    Ok(match new {
        New::Start => (vec![(path(&["player", "position"]), Some(numbers(&place.to_array())))], Target::Start),
        New::Group { class, faction, still } => {
            let taken = roles(mission);
            let name = (1..)
                .map(|n| format!("group_{n}"))
                .find(|n| !taken.iter().any(|t| t.eq_ignore_ascii_case(n)))
                .ok_or("no name left")?;
            let mut entries = vec![("class", word(class))];
            if *still {
                entries.push(("ai", word("idle")));
            }
            entries.push(("at", map(from_start(start, place))));
            (vec![(path(&["roles", &name]), Some(owned(entries, faction)))], Target::Role(name))
        }
        New::Jump => {
            let (change, k) = appended(mission, &["jump_points"], map(from_start(start, place)));
            (vec![change], Target::Jump(k))
        }
        New::Object { class, faction, scenery } => {
            let mut entries = vec![("class", word(class)), ("position", numbers(&place.to_array()))];
            if *scenery {
                entries.push(("scenery", word("yes")));
            }
            let (change, k) = appended(mission, &["objects"], owned(entries, faction));
            (vec![change], Target::Object(k))
        }
        New::Field { class, mines } => {
            let (single, list, count, radius) = match mines {
                true => ("minefield", "minefields", 20.0, "500m"),
                false => ("asteroids", "asteroid_fields", 30.0, "1km"),
            };
            let item = map(vec![
                ("class", word(class)),
                ("count", number(count)),
                ("radius", word(radius)),
                ("center", numbers(&place.to_array())),
            ]);
            if has(&["hazards", single]) {
                let (change, k) = appended(mission, &["hazards", list], item);
                (vec![change], Target::Field { mines: *mines, index: Some(k) })
            } else {
                (vec![(path(&["hazards", single]), Some(item))], Target::Field { mines: *mines, index: None })
            }
        }
        New::Hole => {
            if has(&["hazards", "black_hole"]) {
                return Err("there is a black hole already: a battle has one".into());
            }
            let item = map(vec![("position", numbers(&place.to_array()))]);
            (vec![(path(&["hazards", "black_hole"]), Some(item))], Target::Hole)
        }
        New::Storm => {
            if has(&["hazards", "ion_storm"]) {
                return Ok((Vec::new(), Target::Storm));
            }
            let item = map(vec![("sensors", word("40%"))]);
            (vec![(path(&["hazards", "ion_storm"]), Some(item))], Target::Storm)
        }
    })
}

/// Keys whose words are never names of groups.
const NOT_NAMES: [&str; 9] =
    ["class", "faction", "behaviour", "formation", "name", "environment", "hostile", "voice", "speaker"];

/// Whether `text` (a name, or a condition or action) speaks of the group `role`.
fn speaks_of(text: &str, role: &str) -> bool {
    // (Texts for the player, and relations between factions, only happen to use the word.)
    !text.starts_with('@')
        && !text.contains("relation(")
        && text.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w.eq_ignore_ascii_case(role))
}

/// Gathers the places below `node` that speak of `role`.
fn search(node: &Node, role: &str, path: &mut Vec<String>, out: &mut Vec<String>) {
    match &node.value {
        Value::Scalar { text, .. } => {
            // Radio lines and debriefings written inline are prose.
            let prose = path.first().is_some_and(|p| p == "debrief" || p == "briefing" || p == "orders")
                || path.last().is_some_and(|p| p == "line" || p == "text" || p == "found" || p == "taken");
            if !prose && speaks_of(text, role) {
                out.push(path.join("."));
            }
        }
        Value::Seq(items) => {
            for (i, item) in items.iter().enumerate() {
                path.push(i.to_string());
                search(item, role, path, out);
                path.pop();
            }
        }
        Value::Map(entries) => {
            for (key, value) in entries {
                if NOT_NAMES.contains(&key.as_str()) {
                    continue;
                }
                let own = path.len() == 1 && path[0] == "roles" && key.eq_ignore_ascii_case(role);
                if own {
                    continue; // the group itself
                }
                path.push(key.clone());
                // (A key may name a group too: `boarding: {ships: …}`, `random:` overrides.)
                if path.len() > 2 && key.eq_ignore_ascii_case(role) {
                    out.push(path.join("."));
                }
                search(value, role, path, out);
                path.pop();
            }
        }
        Value::Null => {}
    }
}

/// Where else the mission names the group `role`.
pub fn named_by(mission: &Node, role: &str) -> Vec<String> {
    let mut out = Vec::new();
    search(mission, role, &mut Vec::new(), &mut out);
    out
}

/// The `jump_point: n` keys below `node` with `n` at least `from`.
fn numbered(node: &Node, from: usize, path: &mut Vec<String>, out: &mut Vec<String>) {
    let mut into = |key: String, value: &Node, out: &mut Vec<String>| {
        path.push(key);
        let number = value.as_str().and_then(|t| t.parse::<usize>().ok());
        if path.last().is_some_and(|k| k == "jump_point") && number.is_some_and(|n| n >= from) {
            out.push(path.join("."));
        }
        numbered(value, from, path, out);
        path.pop();
    };
    match &node.value {
        Value::Seq(items) => items.iter().enumerate().for_each(|(i, v)| into(i.to_string(), v, out)),
        Value::Map(entries) => entries.iter().for_each(|(k, v)| into(k.clone(), v, out)),
        _ => {}
    }
}

/// The changes that take `target` away, or why it has to stay.
pub fn remove(mission: &Node, target: &Target) -> Result<Vec<Change>, String> {
    let whole = |p: &[String]| vec![(p.to_vec(), None)];
    let base = path(mission, target);
    // Takes one item out of the list at `base` without its last part.
    let from_list = |k: usize| {
        let list = &base[..base.len() - 1];
        let mut items = at(mission, list).and_then(Node::as_seq).unwrap_or(&[]).to_vec();
        if k < items.len() {
            items.remove(k);
        }
        let rest = (!items.is_empty()).then_some(Node { value: Value::Seq(items), line: 0 });
        vec![(list.to_vec(), rest)]
    };
    Ok(match target {
        Target::Start => return Err("a mission always has the player's start".into()),
        Target::Surroundings => return Err("there is nothing to remove".into()),
        Target::Role(name) => {
            if roles(mission).len() <= 1 {
                return Err("a mission needs at least one group".into());
            }
            let by = named_by(mission, name);
            if !by.is_empty() {
                return Err(format!("'{name}' is named by {}: change these first", by.join(", ")));
            }
            whole(&base)
        }
        Target::Jump(k) => {
            let mut by = Vec::new();
            numbered(mission, k + 1, &mut Vec::new(), &mut by);
            if !by.is_empty() {
                return Err(format!("jump point {} or a later one is named by {}", k + 1, by.join(", ")));
            }
            from_list(*k)
        }
        Target::Object(k) | Target::Field { index: Some(k), .. } => from_list(*k),
        Target::Field { index: None, .. } | Target::Hole | Target::Storm => whole(&base),
    })
}

#[cfg(test)]
mod tests;
