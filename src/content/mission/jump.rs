//! `jump:` of a mission: a battle in two parts.
//!
//! The first part is an ordinary battle. When its `when` condition first holds, the player's
//! hyperdrive no longer leads home: it takes the player and everyone on the player's side to
//! the second part, in another place, with the hulls, pilots and weapons they have left.
//! What waits there are the roles with `arrive: jumped`.
//!
//! ```yaml
//! jump:
//!   when: destroyed_all(pickets)
//!   ready: The way is open. Engage your hyperdrive!
//!   environment: pocket
//!   at: [0, 0, 12000]
//!   repair: yes
//!   home: {role: carrier, within: 1km, line: Come closer to the carrier.}
//! ```

use super::{vec3, Expr};
use crate::content::schema::{f, Field, Get, Ty, Unit};
use glam::Vec3;

/// The second part of a mission.
#[derive(Debug, Clone, PartialEq)]
pub struct JumpDef {
    /// When the way there opens. It stays open.
    pub when: Expr,
    /// The line that says so.
    pub ready: String,
    /// Where it is (`environments.<id>`); `None`: open space.
    pub environment: Option<String>,
    /// Where the player comes out. The player's side stands beside, `spacing` metres apart.
    pub at: Vec3,
    pub spacing: f32,
    /// Hulls, shields, armour and systems are whole again.
    pub repair: bool,
    /// Missile racks are full again, except those of the missiles in `rearm_except`.
    /// Decided when the jump is made; `None`: never.
    pub rearm: Option<Expr>,
    pub rearm_except: Vec<String>,
    pub home: Option<HomeDef>,
}

/// The way home from the second part: only close to a ship of `role`.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeDef {
    pub role: usize,
    /// Metres.
    pub within: f32,
    /// Said when the player tries it from too far away.
    pub line: String,
}

impl JumpDef {
    /// Reads a mission's `jump:`. `roles` are its role names; `cond` parses a condition.
    pub(super) fn parse(
        g: Get,
        roles: &[String],
        cond: impl Fn(&str, &str) -> Result<Expr, String>,
    ) -> Result<Option<JumpDef>, String> {
        let Some(j) = g.node("jump").map(Get) else { return Ok(None) };
        let home = match j.node("home").map(Get) {
            None => None,
            Some(h) => {
                let name = h.str("role").ok_or("jump.home: needs role:")?;
                let role = roles.iter().position(|r| r.eq_ignore_ascii_case(name));
                Some(HomeDef {
                    role: role.ok_or(format!("jump.home: unknown role '{name}'"))?,
                    within: h.qty("within", Unit::Distance).unwrap_or(1000.0),
                    line: h.str("line").unwrap_or("Too far from the ship that takes you home").to_string(),
                })
            }
        };
        Ok(Some(JumpDef {
            when: cond(j.str("when").ok_or("jump: needs when:")?, "jump.when")?,
            ready: j.str("ready").unwrap_or("The way is open: engage the hyperdrive").to_string(),
            environment: j.str("environment").map(str::to_string),
            at: vec3(j, "at", Vec3::ZERO),
            spacing: j.qty("spacing", Unit::Distance).unwrap_or(125.0).max(0.0),
            repair: j.bool("repair").unwrap_or(false),
            // `yes`, or a condition (`difficulty <= veteran`). "Yes" is one that always holds.
            rearm: match (j.bool("rearm"), j.str("rearm")) {
                (Some(true), _) => Some(cond("time >= 0", "jump.rearm")?),
                (Some(false), _) | (None, None) => None,
                (None, Some(text)) => Some(cond(text, "jump.rearm")?),
            },
            rearm_except: j.list("rearm_except"),
            home,
        }))
    }

    /// Its keys.
    pub fn schema() -> Vec<Field> {
        let dist = || Ty::Qty(Unit::Distance);
        vec![
            f("when", Ty::Condition, "when the player's hyperdrive leads there instead of home; it stays so"),
            f("ready", Ty::Text, "the line that says so (a @key)"),
            f("environment", Ty::Name, "the second part's environment (environments.<id>; default open space)"),
            f("at", Ty::Numbers(3), "where the player comes out, facing -Z; bearings count from here afterwards"),
            f("spacing", dist(), "how far apart the player's side stands (125m)"),
            f("repair", Ty::Bool, "the player's side is whole again (no)"),
            f(
                "rearm",
                Ty::Either(Box::new(Ty::Bool), Box::new(Ty::Condition)),
                "the player's side's missile racks are full again: yes, or a condition (no)",
            ),
            f("rearm_except", Ty::List(Box::new(Ty::Name)), "missiles that are not replaced"),
            f(
                "home",
                Ty::Struct(vec![
                    f("role", Ty::Name, "the role whose ship takes the player home"),
                    f("within", dist(), "how near to it the player must be to jump (1km)"),
                    f("line", Ty::Text, "said when the player is farther away (a @key)"),
                ]),
                "the way home from the second part (default: from anywhere)",
            ),
        ]
    }
}
