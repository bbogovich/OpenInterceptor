//! `boarding:` of a mission: ships that enemy boarders can take over, and how they are won back
//! (what happens in the battle is in [`crate::mission`], `boarding.rs`).

use super::super::schema::{f, Field, Get, Ty, Unit};
use crate::script::Expr;

/// Who boards what. Roles are indices.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardingDef {
    /// The roles whose ships can be taken over, the most wanted first.
    pub ships: Vec<usize>,
    /// The enemy craft that dock with them (`do: dock` behaviours). Each role goes for a ship of
    /// its own while there are enough.
    pub boarders: Vec<usize>,
    /// The craft of the player's side that win back a stolen ship once it has been stopped.
    pub rescue: Option<usize>,
    /// Enemy craft that shoot at a ship that has been won back.
    pub avengers: Vec<usize>,
    /// Ships the avengers shoot at although they were never taken, once a condition holds.
    pub destroy: Option<(Vec<usize>, Expr)>,
    /// The behaviour that flies a stolen ship away.
    pub runs: String,
    /// It makes for the nearest jump point at least this far off, metres (else the farthest).
    pub runs_at_least: f32,
    /// Damage to armour and hull after which a prize crew stops the engines.
    pub stops_after: f32,
    /// The messages when a ship is taken over, stopped and won back; `{name}` is the ship.
    pub taken: String,
    pub stopped: String,
    pub retaken: String,
}

impl BoardingDef {
    pub(super) fn parse(
        g: Get,
        roles: &[String],
        cond: &dyn Fn(&str, &str) -> Result<Expr, String>,
    ) -> Result<BoardingDef, String> {
        let role = |key: &str, name: &str| {
            let at = roles.iter().position(|r| r.eq_ignore_ascii_case(name));
            at.ok_or(format!("boarding.{key}: unknown role '{name}'"))
        };
        let all = |key: &str| g.list(key).iter().map(|r| role(key, r)).collect::<Result<Vec<_>, _>>();
        let (ships, boarders) = (all("ships")?, all("boarders")?);
        if ships.is_empty() || boarders.is_empty() {
            return Err("boarding: needs ships: and boarders: (roles)".into());
        }
        let line = |key: &str, or: &str| g.str(key).unwrap_or(or).to_string();
        Ok(BoardingDef {
            ships,
            boarders,
            rescue: g.str("rescue").map(|r| role("rescue", r)).transpose()?,
            avengers: all("avengers")?,
            destroy: match g.node("destroy").map(Get) {
                Some(d) => {
                    let ships = d.list("ships").iter().map(|r| role("destroy.ships", r)).collect::<Result<_, _>>()?;
                    let when = d.str("when").ok_or("boarding.destroy: needs when: (a condition)")?;
                    Some((ships, cond(when, "boarding.destroy.when")?))
                }
                None => None,
            },
            runs: g.str("runs").ok_or("boarding: needs runs: (the behaviour of a stolen ship)")?.to_string(),
            runs_at_least: g.qty("runs_at_least", Unit::Distance).unwrap_or(0.0).max(0.0),
            stops_after: g.num("stops_after").unwrap_or(f32::INFINITY).max(0.0),
            taken: line("taken", "{name} has been boarded and taken over"),
            stopped: line("stopped", "{name} has stopped"),
            retaken: line("retaken", "{name} is ours again"),
        })
    }

    /// Its keys.
    pub fn schema() -> Vec<Field> {
        let roles = || Ty::List(Box::new(Ty::Name));
        vec![
            f("ships", roles(), "the roles whose ships can be taken over, the most wanted first"),
            f("boarders", roles(), "the enemy roles that dock with them; each goes for a ship of its own if it can"),
            f("rescue", Ty::Name, "the role of the player's side that docks with a stopped one and wins it back"),
            f("avengers", roles(), "enemy roles that shoot at what has been won back"),
            f(
                "destroy",
                Ty::Struct(vec![
                    f("ships", roles(), "the roles"),
                    f("when", Ty::Condition, "from when on: docking_failed(shuttles)"),
                ]),
                "ships the avengers shoot at although nobody could take them",
            ),
            f("runs", Ty::Name, "the behaviour (behaviours.<id>) that flies a stolen ship away"),
            f(
                "runs_at_least",
                Ty::Qty(Unit::Distance),
                "it makes for the nearest jump point that is at least this far off, or for the farthest (0)",
            ),
            f("stops_after", Ty::Num, "damage to armour and hull after which a stolen ship gives up (never)"),
            f("taken", Ty::Text, "the message when a ship is taken over; {name}: the ship"),
            f("stopped", Ty::Text, "the message when a stolen one gives up; {name}: the ship"),
            f("retaken", Ty::Text, "the message when it is won back; {name}: the ship"),
        ]
    }
}
