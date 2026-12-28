//! # Single objects (`objects:`)
//!
//! A mission's *roles* are groups that arrive, take orders and are counted. Some things are
//! only there: one asteroid to hide behind, one mine, a cargo pod adrift, a wreck. `objects:`
//! names them one by one, each with its place:
//!
//! ```yaml
//! objects:
//!   - {class: cosmium_asteroid, position: [200, 0, -3000], scenery: yes, spin: 3}
//!   - {class: space_mine, position: [0, 0, -2000]}
//! ```
//!
//! They are placed once, when the battle begins ([`crate::mission`]), and no condition can
//! name them.

use crate::content::schema::{f, Field, Get, Ty};
use glam::Vec3;

/// One thing that is just there.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectDef {
    /// A ship or object class.
    pub class: String,
    /// Where, metres, from the battle's origin.
    pub position: Vec3,
    /// Which way it faces: yaw and pitch, degrees, as in `at.bearing`.
    pub heading: [f32; 2],
    /// Its faction; `None`: the class's own.
    pub faction: Option<String>,
    /// Part of the landscape, like a field's rocks: nobody's target.
    pub scenery: bool,
    /// How fast it tumbles, degrees per second.
    pub spin: f32,
}

impl ObjectDef {
    /// Reads the `objects:` list of the mission `g`; `classes` are the known class ids.
    pub fn parse_list(g: Get, classes: &[String]) -> Result<Vec<ObjectDef>, String> {
        let Some(list) = g.node("objects") else { return Ok(Vec::new()) };
        let list = list.as_seq().ok_or("objects: needs a list")?;
        list.iter()
            .enumerate()
            .map(|(k, n)| {
                let g = Get(n);
                let at = |m: &str| format!("objects[{k}]: {m}");
                let class = g.str("class").ok_or(at("needs a class"))?.to_string();
                if !classes.iter().any(|c| c.eq_ignore_ascii_case(&class)) {
                    return Err(at(&format!("unknown class '{class}'")));
                }
                let position = match g.nums("position") {
                    Some(v) if v.len() == 3 => Vec3::new(v[0], v[1], v[2]),
                    _ => return Err(at("needs position: [x, y, z]")),
                };
                let heading = match g.nums("heading") {
                    None => [0.0, 0.0],
                    Some(v) if v.len() == 2 => [v[0], v[1]],
                    Some(_) => return Err(at("heading: needs [yaw, pitch]")),
                };
                Ok(ObjectDef {
                    class,
                    position,
                    heading,
                    faction: g.str("faction").map(str::to_string),
                    scenery: g.bool("scenery").unwrap_or(false),
                    spin: g.num("spin").unwrap_or(0.0).max(0.0),
                })
            })
            .collect()
    }

    /// Its keys.
    pub fn schema() -> Vec<Field> {
        vec![
            f("class", Ty::Name, "a ship or object class"),
            f("position", Ty::Numbers(3), "where it is [x, y, z], metres"),
            f("heading", Ty::Numbers(2), "which way it faces [yaw, pitch], degrees ([0, 0])"),
            f("faction", Ty::Name, "its faction (default: the class's own)"),
            f("scenery", Ty::Bool, "part of the landscape, like a field's rocks: nobody's target (no)"),
            f("spin", Ty::Num, "how fast it tumbles, degrees per second (0)"),
        ]
    }
}
