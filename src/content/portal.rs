//! # Hyperspace portals (`portal:` of a ship or object class)
//!
//! A station can hold a hyperspace portal open: a funnel of swirling light in its mouth, kept in
//! shape by rings that are modules of the station. Each ring that is lost makes the portal worse,
//! and with the last one, or with the station itself, it collapses in a flash. This module only
//! *describes* one, as plain data. [`crate::sim::portal`] watches over its rings and
//! [`crate::render::portal`] draws it.
//!
//! ```yaml
//! objects:
//!   gate:
//!     modules: [{slot: coil1, class: gate_ring}, {slot: coil2, class: gate_ring}]
//!     portal:
//!       rings: [gate_ring]                       # the classes of modules that hold it open
//!       mouth: {at: [0, 0, 0], radius: 300m}     # a cone from here …
//!       tail: {at: [0, 0, 400], radius: 20m}     # … to here, in the model's own space
//!       failing: [sparking, burning]             # how it looks with one ring lost, with two, …
//!       collapse: {time: 3s, flare: 60%, sound: boom}
//! ```
//!
//! It is light only: shots and craft pass through it as if it were not there.

use super::schema::{f, Field, Get, Ty, Unit};
use super::superweapon::StageLook;
use glam::Vec3;

/// A class's portal.
#[derive(Debug, Clone, PartialEq)]
pub struct Portal {
    /// Ids of the module classes that hold it open.
    pub rings: Vec<String>,
    /// The wide and the narrow end of the funnel: where, in the model's space, and how large.
    pub mouth: (Vec3, f32),
    pub tail: (Vec3, f32),
    pub color: [f32; 3],
    /// Its picture while it is whole; `None`: that of the jump points.
    pub texture: Option<String>,
    /// What it shows with one ring lost, with two, and so on (the last for all further ones).
    pub failing: Vec<StageLook>,
    /// How long the flash of its collapse lasts, seconds.
    pub time: f32,
    /// How much of the view that flash fills at its brightest, 0..1.
    pub flare: f32,
    /// A name of the rules' `sounds:` section, heard all over the battle.
    pub sound: Option<String>,
}

impl Portal {
    /// What it shows with `lost` of its rings gone; [`StageLook::None`]: it is whole.
    pub fn look(&self, lost: usize) -> StageLook {
        match lost {
            0 => StageLook::None,
            n => self.failing.get(n - 1).or(self.failing.last()).copied().unwrap_or(StageLook::None),
        }
    }

    /// Reads a class's `portal:`.
    pub fn parse(g: Get) -> Result<Portal, String> {
        let rings = g.list("rings");
        if rings.is_empty() {
            return Err("portal: needs rings: [the classes of the modules that hold it open]".into());
        }
        // An empty value, so that every read below gives its default.
        let empty = crate::formats::yaml::Node::null(0);
        let part = |key: &str| Get(g.node(key).unwrap_or(&empty));
        let end = |key: &str| -> Result<(Vec3, f32), String> {
            let e = part(key);
            let radius = e.qty("radius", Unit::Distance).filter(|r| *r > 0.0);
            let radius = radius.ok_or(format!("portal.{key}: needs radius: (more than 0)"))?;
            let at = match e.nums("at").as_deref() {
                Some([x, y, z]) => Vec3::new(*x, *y, *z),
                _ => Vec3::ZERO,
            };
            Ok((at, radius))
        };
        let (mouth, tail) = (end("mouth")?, end("tail")?);
        if mouth.0.distance(tail.0) < 1.0 {
            return Err("portal: mouth and tail must be at least 1 m apart".into());
        }
        let look = |t: &String| match StageLook::parse(t) {
            Some(l) => Ok(l),
            None => Err(format!("portal.failing: '{t}' is not none, burning or sparking")),
        };
        let collapse = part("collapse");
        Ok(Portal {
            rings,
            mouth,
            tail,
            color: match g.nums("color").as_deref() {
                Some([r, gr, b]) => [*r, *gr, *b],
                _ => [0.72, 0.35, 1.0],
            },
            texture: g.str("texture").map(str::to_string),
            failing: g.list("failing").iter().map(look).collect::<Result<_, _>>()?,
            time: collapse.qty("time", Unit::Time).unwrap_or(3.0).max(0.1),
            flare: collapse.qty("flare", Unit::Fraction).unwrap_or(0.5).clamp(0.0, 1.0),
            sound: collapse.str("sound").map(str::to_string),
        })
    }

    /// Its keys.
    pub fn schema() -> Field {
        let end = || {
            Ty::Struct(vec![
                f("at", Ty::Numbers(3), "the middle of this end, in the model's own space ([0, 0, 0])"),
                f("radius", Ty::Qty(Unit::Distance), "how large this end is, in the model's own metres"),
            ])
        };
        f(
            "portal",
            Ty::Struct(vec![
                f("rings", Ty::List(Box::new(Ty::Name)), "the classes of this station's modules that hold it open"),
                f("mouth", end(), "the wide end of the funnel"),
                f("tail", end(), "its narrow end"),
                f("color", Ty::Numbers(3), "its colour while it is whole, [r, g, b], 0..1 (violet)"),
                f("texture", Ty::Asset, "its picture while it is whole (that of flight.jump_points)"),
                f(
                    "failing",
                    Ty::List(Box::new(Ty::Enum(&["none", "burning", "sparking"]))),
                    "what it shows with one ring lost, with two, …: the arcs of a disabled craft, or the fire of a broken one",
                ),
                f(
                    "collapse",
                    Ty::Struct(vec![
                        f("time", Ty::Qty(Unit::Time), "how long the flash of its end lasts (3s)"),
                        f("flare", Ty::Qty(Unit::Fraction), "how much of the view the lens flare fills at its brightest (50%)"),
                        f("sound", Ty::Name, "a name of sounds:, heard all over the battle"),
                    ]),
                    "what is seen and heard when the last ring is lost, or the station",
                ),
            ]),
            "a hyperspace portal in its mouth, held open by modules of its own; light only, nothing collides with it",
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::formats::yaml;

    pub(crate) fn portal(text: &str) -> Result<Portal, String> {
        Portal::parse(Get(&yaml::parse(text).unwrap()))
    }

    #[test]
    fn a_portal_gets_worse_ring_by_ring() {
        let p = portal(
            "rings: [hoop]\nmouth: {radius: 300m}\ntail: {at: [0, 0, 400], radius: 20m}\nfailing: [sparking, burning]\n",
        )
        .unwrap();
        let looks: Vec<StageLook> = (0..5).map(|lost| p.look(lost)).collect();
        use StageLook::{Burning, None, Sparking};
        assert_eq!(looks, [None, Sparking, Burning, Burning, Burning]);
        assert_eq!((p.mouth.1, p.tail.0), (300.0, Vec3::Z * 400.0));
        assert!(p.sound.is_none() && p.texture.is_none());
    }

    #[test]
    fn mistakes_are_named() {
        let ends = "mouth: {radius: 9m}\ntail: {at: [0, 0, 9], radius: 1m}\n";
        assert!(portal(ends).unwrap_err().contains("rings"));
        assert!(portal("rings: [a]\nmouth: {radius: 9m}\n").unwrap_err().contains("tail"));
        assert!(portal("rings: [a]\nmouth: {radius: 9m}\ntail: {radius: 9m}\n").unwrap_err().contains("apart"));
        assert!(portal(&format!("rings: [a]\n{ends}failing: [sad]\n")).unwrap_err().contains("sad"));
    }
}
