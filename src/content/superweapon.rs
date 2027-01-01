//! # Superweapons (`superweapon:` of a ship or object class)
//!
//! A superweapon is a gun so large that firing it is an event of the battle: it charges for
//! minutes, everybody sees that it does, and then a single beam strikes one target. This module
//! only *describes* one, as plain data read from a pack's rules. [`crate::sim::superweapon`]
//! runs its clock and [`crate::render`] draws it.
//!
//! ```yaml
//! objects:
//!   doomsday_ring:
//!     superweapon:
//!       stages:                       # one after the other; together they are the charging time
//!         - {time: 30s}               # nothing to be seen yet
//!         - {time: 60s, look: burning}
//!         - {time: 120s, look: sparking}
//!       disc: {radius: 62m}           # the flat plane the stages are seen on
//!       beam: {core: [1, 1, 1], edge: [0.6, 0.3, 1], width: 40m, time: 3s, hits_after: 0.5s}
//!       damage: destroy               # or a number of points
//!       breaks: [shields, engines]    # what the shot costs the one that fires it
//! ```
//!
//! Which craft it is fired at, and from when it charges, is the mission's business (a role's
//! `superweapon: {target: …, when: …}`): the same gun can threaten a station in one battle and a
//! fleet in another.

use super::equipment::SystemKind;
use super::rules::DisabledEffect;
use super::schema::{f, Field, Get, Ty, Unit};
use glam::Vec3;

/// What is seen on the disc during one stage of the charging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageLook {
    /// Nothing.
    None,
    /// The creeping fire of a craft with broken engines (`flight.breakdown.effect`).
    Burning,
    /// The jumping arcs of a disabled craft (`flight.disabled.effect`).
    Sparking,
}

impl StageLook {
    /// By its name in a file.
    pub fn parse(text: &str) -> Option<StageLook> {
        match text {
            "none" => Some(StageLook::None),
            "burning" => Some(StageLook::Burning),
            "sparking" => Some(StageLook::Sparking),
            _ => None,
        }
    }
}

/// One stage of the charging.
#[derive(Debug, Clone, PartialEq)]
pub struct Stage {
    /// Seconds.
    pub time: f32,
    pub look: StageLook,
    /// Its own picture and colour; `None`: those of the look.
    pub effect: Option<DisabledEffect>,
}

/// The flat plane the charging is seen on, in the model's own space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Disc {
    /// Metres. 0 = no disc.
    pub radius: f32,
    /// Its centre, which is also where the beam starts.
    pub at: Vec3,
    /// The direction it faces.
    pub facing: Vec3,
}

/// The beam of the one shot.
#[derive(Debug, Clone, PartialEq)]
pub struct SuperBeam {
    /// Colour of its middle and of its rim.
    pub core: [f32; 3],
    pub edge: [f32; 3],
    /// Metres across.
    pub width: f32,
    /// How long it stands, seconds.
    pub time: f32,
    /// How long after it starts the target is struck, seconds (never later than it ends).
    pub hits_after: f32,
    /// A name of the rules' `sounds:` section, heard all over the battle.
    pub sound: Option<String>,
}

/// What the beam does to its target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SuperDamage {
    /// It is gone, whatever it had left.
    Destroy,
    /// So many points of ordinary damage: shields, armour and hull as usual.
    Points(f32),
}

/// A class's superweapon.
#[derive(Debug, Clone, PartialEq)]
pub struct Superweapon {
    pub stages: Vec<Stage>,
    pub disc: Disc,
    pub beam: SuperBeam,
    pub damage: SuperDamage,
    /// Systems of the firer that are destroyed for good when the beam ends. Without engines a
    /// craft is disabled and never recovers, also one that has no engines to begin with (a ring
    /// that only hangs there): it is then marked as broken.
    pub breaks: Vec<SystemKind>,
}

impl Superweapon {
    /// Seconds from the start of the charging to the shot.
    pub fn charge_time(&self) -> f32 {
        self.stages.iter().map(|s| s.time).sum()
    }

    /// The stage that runs `clock` seconds into the charging, and how much of it has passed
    /// (0..1); `None` once it is charged.
    pub fn stage_at(&self, clock: f32) -> Option<(&Stage, f32)> {
        let mut start = 0.0;
        for s in &self.stages {
            if clock < start + s.time {
                return Some((s, (clock - start) / s.time));
            }
            start += s.time;
        }
        None
    }

    /// Reads a class's `superweapon:`.
    pub fn parse(g: Get) -> Result<Superweapon, String> {
        let mut stages = Vec::new();
        for (k, n) in g.node("stages").and_then(|n| n.as_seq()).unwrap_or(&[]).iter().enumerate() {
            let s = Get(n);
            let time = s.qty("time", Unit::Time).filter(|t| *t > 0.0);
            let time = time.ok_or(format!("superweapon.stages[{k}]: needs time: (more than 0)"))?;
            let look = s.str("look").unwrap_or("none");
            let look = StageLook::parse(look)
                .ok_or(format!("superweapon.stages[{k}].look: '{look}' is not none, burning or sparking"))?;
            let effect = s.node("effect").map(Get).and_then(|e| DisabledEffect::parse(e, [1.0; 3]));
            stages.push(Stage { time, look, effect });
        }
        if stages.is_empty() {
            return Err("superweapon: needs stages: [{time: …, look: …}]".into());
        }
        // An empty value, so that every read below gives its default.
        let empty = crate::formats::yaml::Node::null(0);
        let part = |key: &str| Get(g.node(key).unwrap_or(&empty));
        let point = |g: Get, key: &str, d: Vec3| match g.nums(key).as_deref() {
            Some([x, y, z]) => Vec3::new(*x, *y, *z),
            _ => d,
        };
        let colour = |g: Get, key: &str, d: [f32; 3]| match g.nums(key).as_deref() {
            Some([r, gr, b]) => [*r, *gr, *b],
            _ => d,
        };
        let (disc, beam) = (part("disc"), part("beam"));
        let time = beam.qty("time", Unit::Time).unwrap_or(2.0).max(0.1);
        let damage = match g.str("damage") {
            None | Some("destroy") => SuperDamage::Destroy,
            Some(t) => {
                let points = t.parse::<f32>().ok().filter(|p| *p >= 0.0);
                SuperDamage::Points(points.ok_or(format!("superweapon.damage: '{t}' is not destroy or a number"))?)
            }
        };
        let breaks = g.list("breaks");
        let kind = |k: &String| SystemKind::parse(k).ok_or(format!("superweapon.breaks: unknown system '{k}'"));
        Ok(Superweapon {
            stages,
            disc: Disc {
                radius: disc.qty("radius", Unit::Distance).unwrap_or(0.0).max(0.0),
                at: point(disc, "at", Vec3::ZERO),
                facing: point(disc, "facing", Vec3::NEG_Z).normalize_or(Vec3::NEG_Z),
            },
            beam: SuperBeam {
                core: colour(beam, "core", [1.0; 3]),
                edge: colour(beam, "edge", [0.6, 0.8, 1.0]),
                width: beam.qty("width", Unit::Distance).unwrap_or(20.0).max(0.1),
                time,
                hits_after: beam.qty("hits_after", Unit::Time).unwrap_or(0.0).clamp(0.0, time),
                sound: beam.str("sound").map(str::to_string),
            },
            damage,
            // (`collect` into a `Result` stops at the first one that is wrong.)
            breaks: breaks.iter().map(kind).collect::<Result<_, _>>()?,
        })
    }

    /// Its keys.
    pub fn schema() -> Field {
        let stage = Ty::Struct(vec![
            f("time", Ty::Qty(Unit::Time), "how long it lasts"),
            f(
                "look",
                Ty::Enum(&["none", "burning", "sparking"]),
                "what the disc shows: nothing (default), the fire of flight.breakdown.effect or the arcs of flight.disabled.effect",
            ),
            f("effect", Ty::Struct(DisabledEffect::schema()), "a picture and colour of its own for that look"),
        ]);
        f(
            "superweapon",
            Ty::Struct(vec![
                f("stages", Ty::List(Box::new(stage)), "the charging, stage by stage; then it fires"),
                f(
                    "disc",
                    Ty::Struct(vec![
                        f("radius", Ty::Qty(Unit::Distance), "in the model's own metres (0 = no disc)"),
                        f("at", Ty::Numbers(3), "its centre in model space, where the beam starts too ([0, 0, 0])"),
                        f("facing", Ty::Numbers(3), "the direction it faces in model space ([0, 0, -1], ahead)"),
                    ]),
                    "the flat, see-through plane the stages are seen on; craft fly through it",
                ),
                f(
                    "beam",
                    Ty::Struct(vec![
                        f("core", Ty::Numbers(3), "colour of its middle, [r, g, b], 0..1 (white)"),
                        f("edge", Ty::Numbers(3), "colour of its rim (pale blue)"),
                        f("width", Ty::Qty(Unit::Distance), "how thick it is (20m)"),
                        f("time", Ty::Qty(Unit::Time), "how long it stands (2s)"),
                        f("hits_after", Ty::Qty(Unit::Time), "how long after it starts the target is struck (at once)"),
                        f("sound", Ty::Name, "a name of sounds:, heard all over the battle"),
                    ]),
                    "the one shot",
                ),
                f(
                    "damage",
                    Ty::Either(Box::new(Ty::Enum(&["destroy"])), Box::new(Ty::Num)),
                    "destroy: the target is gone, whatever it had left (default); or points of ordinary damage",
                ),
                f(
                    "breaks",
                    Ty::List(Box::new(Ty::Name)),
                    "systems of its own that the shot destroys for good: [shields, engines]; without engines it is broken and drifts",
                ),
            ]),
            "a gun that charges for a long time and fires once, at whom the mission says (roles.<id>.superweapon)",
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::formats::yaml;

    pub(crate) fn weapon(text: &str) -> Result<Superweapon, String> {
        Superweapon::parse(Get(&yaml::parse(text).unwrap()))
    }

    #[test]
    fn it_is_read_with_its_defaults() {
        let w = weapon("stages: [{time: 5s}, {time: 1min, look: burning}, {time: 10s, look: sparking}]\n").unwrap();
        assert_eq!(w.charge_time(), 75.0);
        assert_eq!((w.damage, w.breaks.len(), w.disc.radius), (SuperDamage::Destroy, 0, 0.0));
        assert_eq!(w.disc.facing, Vec3::NEG_Z);
        let w = weapon(
            "stages: [{time: 5s}]\ndamage: 500\nbreaks: [shields, engines]\ndisc: {radius: 62m, at: [0, 1, 0]}\nbeam: {time: 2s, hits_after: 9s, sound: boom}\n",
        )
        .unwrap();
        assert_eq!(w.damage, SuperDamage::Points(500.0));
        assert_eq!(w.breaks, [SystemKind::Shields, SystemKind::Engines]);
        assert_eq!(w.beam.hits_after, 2.0, "never after the beam has ended");
        assert_eq!((w.beam.sound.as_deref(), w.disc.at.y), (Some("boom"), 1.0));
    }

    #[test]
    fn mistakes_are_named() {
        assert!(weapon("damage: destroy\n").unwrap_err().contains("stages"));
        assert!(weapon("stages: [{look: burning}]\n").unwrap_err().contains("stages[0]"));
        assert!(weapon("stages: [{time: 1s, look: pretty}]\n").unwrap_err().contains("pretty"));
        assert!(weapon("stages: [{time: 1s}]\ndamage: lots\n").unwrap_err().contains("lots"));
        assert!(weapon("stages: [{time: 1s}]\nbreaks: [teapot]\n").unwrap_err().contains("teapot"));
    }

    #[test]
    fn stages_follow_each_other() {
        let w = weapon("stages: [{time: 10s}, {time: 20s, look: burning}]\n").unwrap();
        let look = |t: f32| w.stage_at(t).map(|(s, part)| (s.look, part));
        assert_eq!(look(0.0), Some((StageLook::None, 0.0)));
        assert_eq!(look(20.0), Some((StageLook::Burning, 0.5)));
        assert_eq!(look(30.0), None, "charged");
    }
}
