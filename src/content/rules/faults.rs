//! Which instrument fails when a system of the player's craft is struck (`flight:
//! {cockpit_faults: {…}}`), the way *X-COM: Interceptor* does it. Display only, like
//! [`super::hits`]; [`crate::hud::faults`] throws the dice and keeps the state.
//!
//! The other way to wear a cockpit down is `cockpits.<id>.breaks`, which follows the hull. A
//! pack may use either, or both.

use super::*;
use crate::content::equipment::SystemKind;

/// What a rule waits for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FaultOn {
    /// Every blow that reached the systems, whether or not it found one.
    Any,
    System(SystemKind),
    /// Any system but the five every craft has.
    Special,
}

/// One rule: after such a strike, perhaps one of these instruments suffers.
#[derive(Debug, Clone, PartialEq)]
pub struct FaultRule {
    pub on: FaultOn,
    /// For strikes that destroy the system (`Some(true)`), leave it standing (`Some(false)`), or both.
    pub destroyed: Option<bool>,
    /// Only while more than this share of the system is left after the strike.
    pub above: Option<f32>,
    /// Only for the strike that takes the system from above this share to it or below.
    pub crosses: Option<f32>,
    pub chance: f32,
    /// The instruments to choose from, with their weights. `none` is a throw that spares all.
    pub one_of: Vec<(String, f32)>,
    /// Broken at once, without the stage of interference.
    pub smash: bool,
}

/// All of `cockpit_faults`. The default has no rules: nothing ever fails this way.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FaultRules {
    pub rules: Vec<FaultRule>,
    /// Instruments whose interference ends when a system is whole again.
    pub mends: Vec<(String, SystemKind)>,
}

impl FaultRules {
    /// Reads `flight.cockpit_faults`.
    pub(super) fn parse(g: Get, errors: &mut Vec<String>) -> FaultRules {
        let mut out = FaultRules::default();
        for (i, node) in g.node("rules").and_then(crate::formats::yaml::Node::as_seq).unwrap_or(&[]).iter().enumerate()
        {
            match rule(Get(node)) {
                Ok(r) => out.rules.push(r),
                Err(e) => errors.push(format!("flight.cockpit_faults.rules, number {}: {e}", i + 1)),
            }
        }
        for (name, node) in g.map("mends") {
            match node.as_str().and_then(SystemKind::parse) {
                Some(kind) => out.mends.push((name.to_ascii_lowercase(), kind)),
                None => errors.push(format!("flight.cockpit_faults.mends.{name}: not a kind of system")),
            }
        }
        out
    }

    pub(crate) fn schema() -> Vec<crate::content::schema::Field> {
        use crate::content::schema::{f, Ty};
        let share = || Ty::Qty(Unit::Fraction);
        let rule = vec![
            f("on", Ty::Name, "any (every blow that reaches the systems), special, or a kind of system"),
            f("destroyed", Ty::Name, "yes: only when it is destroyed; no: only when it is left standing; both (no)"),
            f("above", share(), "only while more than this share of the system is left"),
            f("crosses", share(), "only for the strike that takes the system down past this share"),
            f("chance", share(), "how likely it is (100%)"),
            f("one_of", Ty::Dict(Box::new(Ty::Num)), "instrument name (or none): its weight; one of them is drawn"),
            f("smash", Ty::Bool, "it breaks at once instead of failing first (no)"),
        ];
        vec![
            f(
                "rules",
                Ty::List(Box::new(Ty::Struct(rule))),
                "what may fail when a system is struck: first interference, the second time broken",
            ),
            f(
                "mends",
                Ty::Dict(Box::new(Ty::Name)),
                "instrument name: the kind of system whose full repair ends its interference",
            ),
        ]
    }
}

fn rule(g: Get) -> Result<FaultRule, String> {
    let on = match g.str("on").unwrap_or("any").to_ascii_lowercase().as_str() {
        "any" => FaultOn::Any,
        "special" => FaultOn::Special,
        w => FaultOn::System(SystemKind::parse(w).ok_or_else(|| format!("'{w}' is not a kind of system"))?),
    };
    let destroyed = match (on, g.str("destroyed").unwrap_or("no")) {
        // A blow that found nothing has no system to ask about.
        (FaultOn::Any, _) | (_, "both") => None,
        (_, "yes" | "true") => Some(true),
        (_, "no" | "false") => Some(false),
        (_, w) => return Err(format!("destroyed is yes, no or both, not '{w}'")),
    };
    let one_of: Vec<(String, f32)> = g
        .map("one_of")
        .iter()
        .filter_map(|(k, v)| Some((k.to_ascii_lowercase(), v.as_str()?.parse::<f32>().ok().filter(|w| *w > 0.0)?)))
        .collect();
    if one_of.is_empty() || one_of.len() != g.map("one_of").len() {
        return Err("one_of needs instruments with a weight above 0, e.g. {speed: 1, mfd: 2}".into());
    }
    Ok(FaultRule {
        on,
        destroyed,
        above: g.qty("above", Unit::Fraction),
        crosses: g.qty("crosses", Unit::Fraction),
        chance: g.qty("chance", Unit::Fraction).unwrap_or(1.0).clamp(0.0, 1.0),
        one_of,
        smash: matches!(g.str("smash"), Some("yes" | "true")),
    })
}
