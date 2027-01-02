//! What a mission says about a superweapon among its craft (`roles.<id>.superweapon`), and
//! about craft that must not fall before their time (`roles.<id>.holds_out`).
//!
//! ```yaml
//! roles:
//!   station: {class: guard_station, holds_out: {hull: 25%, while: not fired(ring)}}
//!   ring:
//!     class: doomsday_ring                # a class with a superweapon:
//!     superweapon: {target: station}      # it charges as soon as it is there
//!     holds_out: {hull: 100%, shields: 20%, while: not fired(ring)}
//! ```

use crate::content::schema::{f, Get, Ty, Unit};
use crate::script::Expr;

/// How a role uses the superweapon of its class.
#[derive(Debug, Clone, PartialEq)]
pub struct SuperweaponDef {
    /// The role it is fired at: the member nearest to it.
    pub target: usize,
    /// When it begins to charge; `None`: as soon as it is in the battle.
    pub when: Option<Expr>,
    /// Once charged it holds its shot until this is true; `None`: it fires at once.
    pub fires: Option<Expr>,
    /// While it charges it moves towards the target, to be this far from it once it is charged,
    /// metres; `None`: it stays where it is.
    pub closes_to: Option<f32>,
}

/// A role whose members no shot destroys for now.
#[derive(Debug, Clone, PartialEq)]
pub struct HoldsOutDef {
    /// The least hull and the least shields they keep, as shares (0 = no such promise). What
    /// keeps its hull is not disabled by shots either, or its superweapon could be held up.
    pub hull: f32,
    pub shields: f32,
    /// For as long as this holds; `None`: to the end of the battle.
    pub when: Option<Expr>,
}

/// A mission's way to read a condition: the text, and where it stands.
type Cond<'a> = dyn Fn(&str, &str) -> Result<Expr, String> + 'a;

impl SuperweaponDef {
    pub(super) fn parse(g: Get, roles: &[String], cond: &Cond) -> Result<SuperweaponDef, String> {
        let target = g.str("target").ok_or("superweapon: needs target: (a role)")?;
        let there = roles.iter().position(|r| r.eq_ignore_ascii_case(target));
        Ok(SuperweaponDef {
            target: there.ok_or(format!("superweapon.target: unknown role '{target}'"))?,
            when: g.str("when").map(|t| cond(t, "superweapon.when")).transpose()?,
            fires: g.str("fires").map(|t| cond(t, "superweapon.fires")).transpose()?,
            closes_to: g.qty("closes_to", Unit::Distance).map(|d| d.max(0.0)),
        })
    }

    pub fn schema() -> Ty {
        Ty::Struct(vec![
            f("target", Ty::Name, "the role it is fired at: the member nearest to it"),
            f("when", Ty::Condition, "when it begins to charge (default: as soon as it is there)"),
            f(
                "closes_to",
                Ty::Qty(Unit::Distance),
                "while it charges it moves to this distance from the target (it stays where it is)",
            ),
            f("fires", Ty::Condition, "once charged it holds its shot until this is true (default: it fires at once)"),
        ])
    }
}

impl HoldsOutDef {
    pub(super) fn parse(g: Get, cond: &Cond) -> Result<HoldsOutDef, String> {
        let share = |key: &str| g.qty(key, Unit::Fraction).unwrap_or(0.0).clamp(0.0, 1.0);
        let (hull, shields) = (share("hull"), share("shields"));
        if hull <= 0.0 && shields <= 0.0 {
            return Err("holds_out: needs hull: or shields: (a share)".into());
        }
        let when = g.str("while").map(|t| cond(t, "holds_out.while")).transpose()?;
        Ok(HoldsOutDef { hull, shields, when })
    }

    pub fn schema() -> Ty {
        Ty::Struct(vec![
            f("hull", Ty::Qty(Unit::Fraction), "no shot takes the hull below this share, or disables it"),
            f(
                "shields",
                Ty::Qty(Unit::Fraction),
                "no shot takes a shield bank below this share of a full one, and what is left stops everything",
            ),
            f("while", Ty::Condition, "for as long as this holds (default: to the end)"),
        ])
    }
}
