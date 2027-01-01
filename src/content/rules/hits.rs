//! What a pilot notices when the craft is hit (`flight: {hit_feedback: {…}}`): the jolt, the
//! interference on the instruments and the flash at the side it came from. All of it is
//! display only; the simulation never reads it. [`crate::hud::trauma`] works it out.
//!
//! What a cockpit's instruments look like as the hull gives way is said by each cockpit
//! (`cockpits.<id>.breaks`), since it depends on which instruments it has.

use super::*;

/// The rules for a hit on the player's craft. The default is "nothing shows", so that a
/// campaign that says nothing looks as it always did.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HitRules {
    /// Damage points of a blow at full strength; weaker ones do less.
    pub full: f32,
    /// The share of that strength a hit the shields took has.
    pub shielded: f32,
    /// How far a full blow throws the view about, in degrees.
    pub shake: f32,
    /// Seconds until a full blow has died away.
    pub time: f32,
    /// How bad the interference on the instruments gets, 0 to 1.
    pub interference: f32,
    /// How bright the flash at the window's edge is, 0 to 1.
    pub flash: f32,
}

impl HitRules {
    /// Reads `flight.hit_feedback`. Named without further keys, it has these values.
    pub(super) fn parse(g: Get) -> HitRules {
        let share = |k: &str, d: f32| g.qty(k, Unit::Fraction).unwrap_or(d).clamp(0.0, 1.0);
        HitRules {
            full: g.num("full").unwrap_or(40.0).max(1.0),
            shielded: share("shielded", 0.4),
            shake: g.num("shake").unwrap_or(1.2).clamp(0.0, 10.0),
            time: g.qty("time", Unit::Time).unwrap_or(0.8).clamp(0.05, 10.0),
            interference: share("interference", 0.8),
            flash: share("flash", 0.8),
        }
    }

    pub(crate) fn schema() -> Vec<crate::content::schema::Field> {
        use crate::content::schema::{f, Ty};
        vec![
            f("full", Ty::Num, "damage points of a blow at full strength; weaker ones do less (40)"),
            f("shielded", Ty::Qty(Unit::Fraction), "how strong a hit is felt that the shields took (40%)"),
            f("shake", Ty::Num, "degrees a full blow throws the view about (1.2)"),
            f("time", Ty::Qty(Unit::Time), "how long until a full blow has died away (0.8s)"),
            f("interference", Ty::Qty(Unit::Fraction), "static on the screens, needles that jump (80%)"),
            f("flash", Ty::Qty(Unit::Fraction), "the light at the window's edge, on the side of the hit (80%)"),
        ]
    }
}
