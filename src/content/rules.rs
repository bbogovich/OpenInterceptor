//! # Rulesets: the game's data model
//!
//! Every ship, weapon, missile and faction is defined in pack YAML files under `rules/`
//! (and the campaign ruleset under `campaign/`). This module merges those files from all
//! packs and turns them into typed Rust structs the simulation can use directly. The
//! file format is checked against [`super::files::rules`] first.
//!
//! ## Sections and definitions
//!
//! ```yaml
//! ships:                                  # a section: definitions by id
//!   lightning:
//!     inherit: original:GameSettings.ini/Ship_IntType1
//!     name: X-1A Lightning II
//!     model: original:INTTYPEA
//!     beams: [laser_cannon, laser_cannon]
//!     missiles: {xwinder: 5, sidestep: 4}
//! beams:
//!   laser_cannon:
//!     inherit: original:GameSettings.ini/LaserCannon
//! flight:                                 # a global section (no ids)
//!   model: newtonian
//! ```
//!
//! ## Merging, inheritance and edits
//!
//! - A later pack's definition with the same id **merges key by key** into the earlier
//!   one (mappings merge recursively; values and lists are replaced); `delete: true`
//!   removes it, and an empty value (`model:`) removes one key.
//! - `inherit: <id>` copies another definition of the same kind first;
//!   `inherit: original:<file>/<section>` copies a section of an original INI file,
//!   which is how the Interceptor pack reuses the real balance data instead of copying
//!   numbers. Original keys map to field names by spelling (`HitPoints` → `hit_points`).
//!   Chains are allowed; cycles are errors.
//! - `systems+: [ecm]` and `systems-: [vct]` add to or remove from an inherited list.
//!
//! ## Difficulty
//!
//! The campaign lists its difficulty levels (`campaign: {difficulty: [cadet, ranger,
//! captain, space_ace]}`) and the game is played at one of them. Two things then vary:
//!
//! - **Variants**: a definition's `variants: {<level>: {…}}` merges into it when the game
//!   is played at that level, so a variant only needs the keys that differ.
//! - **Per-level values**: any number may be written `{per_level: [80, 100, 120, 150]}`,
//!   one value per level in order; a shorter list repeats its last entry.
//!
//! ## Index handles instead of references
//!
//! A ship refers to its beams by [`BeamId`], a small *newtype* around an index into
//! `Ruleset::beams`. Plain indices avoid lifetimes and reference-counting entirely, are
//! `Copy`, and cost 2 bytes. The newtype wrapper stops us from accidentally passing a
//! beam index where a missile index is expected — the compiler catches it.

use super::behaviour::{BehaviourDef, BehaviourId};
use super::equipment::{DamageRules, PowerRules, SystemDef, SystemId, SystemKind};
use super::looks::{DebrisId, DebrisSet, EffectDef, EffectId, ModelSet, ModelSetId};
use super::schema::{quantity, Get, Unit};
use crate::formats::ini::Section;
use crate::formats::yaml::{Node, Value};
use std::collections::HashMap;

mod campaign;
mod catalog;
mod classes;
mod cockpits;
mod flight;
mod globals;
mod merge;
mod world;

use campaign::Battle;
use classes::ClassRefs;
#[cfg(test)]
use globals::cue_file; // the unit tests check it
use globals::{Globals, SoundCues};
pub use merge::{merge_into, snake_case};
use merge::{Entry, Resolved};

/// Index of a [`ShipClass`] in [`Ruleset::ships`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShipClassId(pub u16);
/// Index of a [`BeamClass`] in [`Ruleset::beams`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BeamId(pub u16);
/// Index of a [`MissileClass`] in [`Ruleset::missiles`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MissileId(pub u16);
/// Index of a [`Faction`] in [`Ruleset::factions`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FactionId(pub u16);

/// Point defence: automatic guns that fire at hostile missiles in range.
///
/// ```yaml
/// point_defence: {range: 800m, rate: 3, chance: 35%, energy: 4}
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointDefence {
    /// Reach, metres.
    pub range: f32,
    /// Shots per second.
    pub rate: f32,
    /// Chance that one shot destroys the missile, 0..1.
    pub chance: f32,
    /// Energy per shot.
    pub energy: f32,
}

impl PointDefence {
    fn parse(g: Get) -> PointDefence {
        PointDefence {
            range: g.qty("range", Unit::Distance).unwrap_or(800.0).max(0.0),
            rate: g.num("rate").unwrap_or(3.0).max(0.1),
            chance: g.qty("chance", Unit::Fraction).unwrap_or(0.35).clamp(0.0, 1.0),
            energy: g.num("energy").unwrap_or(4.0).max(0.0),
        }
    }
}

/// A probe's effects on the battle's sensors.
///
/// ```yaml
/// probe: {sensors: 8km, jamming: 0}
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeDef {
    /// Its side's radar shows every contact within this distance of the probe, metres.
    pub sensors: f32,
    /// Hostile ships within this distance are jammed: half radar range, slower locks.
    pub jamming: f32,
}

/// A station's single shield pool (`shield_pool:`), instead of a ship's fore and aft banks.
///
/// The original X-COM: Interceptor gives a station **one** pool with no facings, sized by
/// the generator module in its shield slot and recharged at 2 points per second
/// (flight README §8.2, verified). Both of the engine's banks then hold the same value,
/// so the HUD and the AI, which read `shield_fore` and `shield_aft`, keep working.
///
/// ```yaml
/// shield_pool: {recharge: 2, on_generator_lost: drop}
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShieldPool {
    /// Points per second added while a generator stands, up to the pool's maximum.
    pub recharge: f32,
    /// What happens to the pool's points when the last generator is destroyed.
    pub on_generator_lost: GeneratorLost,
}

impl ShieldPool {
    fn parse(g: Get) -> Result<ShieldPool, String> {
        let on_generator_lost = match g.str("on_generator_lost") {
            None | Some("drop") => GeneratorLost::Drop,
            Some("keep") => GeneratorLost::Keep,
            Some(other) => return Err(format!("shield_pool.on_generator_lost: '{other}' is not keep or drop")),
        };
        Ok(ShieldPool { recharge: g.num("recharge").unwrap_or(2.0).max(0.0), on_generator_lost })
    }
}

/// What a station's shield pool does when its last generator is destroyed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratorLost {
    /// The pool keeps its points but no longer recharges (an engine option).
    Keep,
    /// The pool empties at once ("STATION SHIELDS DOWN"): the original (`0x4244ff`,
    /// notes/re/unknowns-2026-11.md §8, verified), and what the engine's banks always did.
    Drop,
}

/// How a hit is taken once it gets past the shields (`damage_model:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DamageModel {
    /// Armour, then hull; system hits; the difficulty factors on beam hits.
    #[default]
    Ship,
    /// Straight to the hull: no armour, no difficulty factor and no system hits
    /// (the original's station hub, `0x4205d9`; flight README §8.3, verified).
    Station,
}

/// One `modules:` entry: a module class mounted on a station.
///
/// ```yaml
/// modules:
///   - {slot: '3', class: xcom_shield_generator}            # a model attachment point
///   - {at: [0, 188, 0], facing: [0, 1, 0], class: pirate_laser, chance: 75%}
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleSlot {
    /// The attachment point (an index for original meshes, a name for OBJ `slot_<name>`);
    /// empty when `at` places it.
    pub slot: String,
    /// Model-space position (engine axes, metres) instead of an attachment point.
    pub at: Option<[f32; 3]>,
    /// With `at`: the direction its front (−Z) faces, in model space.
    pub facing: [f32; 3],
    pub class: ShipClassId,
    /// The chance it is there at all when the station is placed (1 = always).
    pub chance: f32,
}

/// A weak point of a station (`hard_points:`; the original's alien base, flight README
/// §8.4, verified): a sphere in model space with hit points of its own. A *direct* hit
/// (beam or missile, not a shield-bypassing or enveloping one) that lands inside a
/// standing hard point while the station's shields are down damages the hard point
/// instead of the hull.
#[derive(Debug, Clone, PartialEq)]
pub struct HardPoint {
    pub name: String,
    pub hit_points: f32,
    /// Centre in model space (engine axes, metres).
    pub at: [f32; 3],
    pub radius: f32,
    /// Said when it is destroyed (a text, `@key` allowed).
    pub message: String,
    /// Takes only direct hits (`hits: direct`, the connection point) or any hit that
    /// reaches it (`hits: any`, a tendril).
    pub direct_only: bool,
    /// The radius of the explosion shown when it falls (`explosion: 100m`; 0 = none).
    pub explosion: f32,
}

/// What destroys a station (`destroyed_when:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DestroyedWhen {
    /// Its hull reaching 0 (every object).
    #[default]
    Hull,
    /// All its hard points at 0 (the hull alone does not).
    HardPoints,
    /// Whichever comes first (the original's alien base).
    Either,
}

/// One `minefields:` entry: `count` mines of class `mine`, evenly spaced on a ring of
/// `radius` around `center` (model space) in each of `rings` (each ring a rotation, yaw,
/// pitch and roll in degrees, of the horizontal circle), laid with `chance` when the
/// object is placed. `count` and `chance` may differ per difficulty level.
#[derive(Debug, Clone, PartialEq)]
pub struct Minefield {
    pub mine: ShipClassId,
    pub count: u32,
    pub radius: f32,
    pub center: [f32; 3],
    pub rings: Vec<[f32; 3]>,
    pub chance: f32,
}

/// What sort of object a ship class is. Affects defaults and how the HUD lists it./// What sort of object a ship class is. Affects defaults and how the HUD lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipKind {
    Fighter,
    Freighter,
    Capital,
    Drone,
    Station,
    Probe,
    Mine,
    Debris,
    /// A ground installation: static, and set down on the terrain where it is placed
    /// (colonies, outposts, anti-air batteries; R-MSN-008).
    Ground,
}

impl ShipKind {
    pub(crate) fn parse(s: &str) -> Option<ShipKind> {
        Some(match s.to_ascii_lowercase().as_str() {
            "fighter" => ShipKind::Fighter,
            "freighter" => ShipKind::Freighter,
            "capital" => ShipKind::Capital,
            "drone" => ShipKind::Drone,
            "station" => ShipKind::Station,
            "probe" => ShipKind::Probe,
            "mine" => ShipKind::Mine,
            "debris" => ShipKind::Debris,
            "ground" => ShipKind::Ground,
            _ => return None,
        })
    }

    /// True for objects that never move under their own power.
    pub fn is_static(self) -> bool {
        matches!(self, ShipKind::Station | ShipKind::Mine | ShipKind::Ground)
    }

    /// Whether a class of this kind has a pilot by default (`crewed:` overrides it): the
    /// original injures pilots only on ship objects (rt type 1; `notes/re/flight/README.md`
    /// §4.2, §8.3), never on stations, modules, outposts, mines or debris.
    pub fn crewed_by_default(self) -> bool {
        matches!(self, ShipKind::Fighter | ShipKind::Freighter | ShipKind::Capital | ShipKind::Drone)
    }
}

/// A craft or object definition.
#[derive(Debug, Clone, PartialEq)]
pub struct ShipClass {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: ShipKind,
    pub faction: FactionId,
    /// Asset reference of the model (see [`super::vfs::AssetRef`]).
    pub model: String,
    /// Index of the pack that defined `model` (pack-relative paths resolve there).
    pub model_pack: usize,
    /// Model units → metres.
    pub model_scale: f32,
    pub playable: bool,
    /// Cockpit id for the player's view, if this class can be flown from inside.
    pub cockpit: Option<String>,
    /// The craft seen from above for the ship status display (`silhouette: <image>`,
    /// white on transparent, nose up), with the pack it resolves in; drawn tinted by the
    /// hull when the cockpit art paints no craft of its own (#147).
    pub silhouette: Option<(String, usize)>,
    /// The radio voice set its pilot speaks with (`voice: <voices id>`; R-MSN-007).
    pub voice: Option<String>,
    // --- Durability ------------------------------------------------------------
    /// Hull points: when they reach zero the ship is destroyed.
    pub hull: f32,
    /// Armour points, absorbed after shields and before hull.
    pub armor: f32,
    /// Shield points per facing (fore and aft).
    pub shields: f32,
    /// Shield regeneration at the top shield level, points per second (per facing with
    /// `power.balance: shift`; shared by both with `share`).
    pub shield_recharge: f32,
    /// Multiplies the shields of every bank (`protection_scale: {shields: 3}`; the
    /// original's Patton class holds three times its shield's protection).
    pub shield_scale: f32,
    /// Multiplies the armour of every bank (`protection_scale: {armor: 4}`).
    pub armor_scale: f32,
    // --- Flight model ------------------------------------------------------------
    /// Top cruise speed, m/s.
    pub max_speed: f32,
    /// Forward acceleration, m/s².
    pub acceleration: f32,
    /// Turn rates at zero speed, degrees per second.
    pub roll_rate: f32,
    pub pitch_rate: f32,
    pub yaw_rate: f32,
    /// Angular damping, original 0 (tight) – 10 (loose).
    pub angular_damp: f32,
    /// Speed at which pitch and yaw rates fall to zero, m/s.
    pub lock_speed: f32,
    /// Has vector-control thrusters (can slide sideways and vertically).
    pub vct: bool,
    // --- Atmospheric flight (R-FLT-011) ----------------------------------------------
    /// Top speed in an atmosphere with air density 1 (drag balances thrust there).
    pub atmosphere_max_speed: f32,
    /// Forward speed at which the wings carry the craft's weight (0 = no wings).
    pub lift: f32,
    /// Hovers: vertical thrust cancels gravity (saucers).
    pub hover: bool,
    /// Can enter an atmosphere at all.
    pub atmospheric: bool,
    /// Hull mass, kilograms, before shields, missiles and systems (`flight.drive`).
    pub mass: f32,
    /// Has a pilot who can be hurt, knocked out or killed (`crewed:`; default by kind, see
    /// `ShipKind::crewed_by_default`). An uncrewed class never becomes a tumbling wreck.
    pub crewed: bool,
    /// Engine thrust, kN (`thrust:`, or `fitted: {engine: …}`; `flight.drive`).
    pub thrust: f32,
    /// The AI's drive factor S (`flight.drive`): an AI ship accelerates at
    /// `S × throttle` and so tops out at `S / drag`.
    pub ai_speed: Option<AiSpeed>,
    /// AI pilots of this class turn at these fixed rates, radians per second as
    /// `[pitch, yaw, roll]`, with no damping (`ai_turn: {pitch, yaw, roll}`; the
    /// original's per-class table). `None`: AI pilots turn like the player.
    pub ai_turn: Option<[f32; 3]>,
    // --- Power and weapons ----------------------------------------------------------
    /// The energy pool that beams, the afterburner and the cloak draw on.
    pub energy: f32,
    /// The pool's recharge at the top beam level, per second.
    pub energy_recharge: f32,
    /// One entry per beam mount.
    pub beams: Vec<BeamId>,
    /// Missile racks: type and count.
    pub missiles: Vec<(MissileId, u32)>,
    /// Fitted systems that can be damaged (and, for switchable ones, turned on).
    pub systems: Vec<SystemId>,
    /// Hit points per second repaired without a damage control computer.
    pub repair_rate: f32,
    /// A disabled ship of this class can be captured with a tractor beam.
    pub capturable: bool,
    /// Can be towed away even when not disabled (a cargo container); a mounted one is
    /// torn off its hub (`towable: true`).
    pub towable: bool,
    /// A cargo container, counted by the `cargo(role)` mission query (`cargo: true`).
    pub cargo: bool,
    /// The class's look: model, damage textures, states, debris, explosion.
    pub model_set: ModelSetId,
    /// The AI behaviour flown by AI pilots of this class (`behaviour: <id>`).
    pub behaviour: Option<BehaviourId>,
    /// Behaviours its AI pilots are drawn from, with weights (`personalities:`); empty =
    /// they all fly `behaviour`.
    pub personalities: Vec<(BehaviourId, f32)>,
    /// Beam mounts can aim this many degrees off the nose (turrets; 0 = fixed guns).
    pub turret_arc: f32,
    /// Stations: modules mounted at attachment points or at given positions.
    pub modules: Vec<ModuleSlot>,
    /// Weak points that take direct hits inside their sphere while the shields are down
    /// (`hard_points:`; the original's alien base).
    pub hard_points: Vec<HardPoint>,
    /// What destroys this object: its hull, its hard points, or either (`destroyed_when:`).
    pub destroyed_when: DestroyedWhen,
    /// Mines laid around the object when it is placed (`minefields:`).
    pub minefields: Vec<Minefield>,
    /// Modules: keeps its station's shields working while it survives.
    pub shield_generator: bool,
    /// Generator modules: the hub's pool maximum while this is its first standing
    /// generator (`shield_capacity:`; 0 = the hub's own `shields`). Generators do not add up.
    pub shield_capacity: f32,
    /// Stations: one shield pool instead of fore and aft banks (`shield_pool:`).
    pub shield_pool: Option<ShieldPool>,
    /// Modules: while the hub's pool holds points, hits on this module drain the pool
    /// instead, and what gets through strikes the hub's hull (`shielded_by_hub: true`).
    pub shielded_by_hub: bool,
    /// How hits past the shields are taken (`damage_model: ship | station`).
    pub damage_model: DamageModel,
    /// Guns that shoot down hostile missiles, if fitted.
    pub point_defence: Option<PointDefence>,
    /// Probes: what this object does for its side's sensors and to its enemies'.
    pub probe: Option<ProbeDef>,
    /// Model references for wreckage chunks.
    pub debris: Vec<String>,
    /// Engine glow colour (RGB 0..1).
    pub engine_color: [f32; 3],
    /// Its shields are accumulators (`accumulator_shields: true`; the original's
    /// ShieldType4): while the struck bank holds points, an ordinary hit does no damage
    /// and a quarter of it is added to that bank (flight README §4, verified).
    pub accumulator_shields: bool,
    /// Taken off the chance of a `psi:` beam working on its pilot, percentage points
    /// (`psi_guard: 50`; the original's ShieldType3).
    pub psi_guard: f32,
    /// The grade of the pilot an AI ship of this class carries (`pilot_grade:`), unless a
    /// scenario gives it a pilot of its own ([`crate::content::behaviour::PilotStats`]).
    pub pilot_grade: Option<u8>,
    /// A higher grade later in a campaign (`grade_rise:`; RQ-C-23).
    pub grade_rise: Option<GradeRise>,
    /// Its base attack `C` and defence `D` in an auto-resolved battle (`auto_resolve:`).
    pub auto_resolve: Option<super::autoresolve::Weights>,
    /// What each ship of the class really carries (`fits:`; empty: what the class says).
    pub fits: Vec<FitLayer>,
}

/// One layer of a class's `fits:`. When a battle starts, each ship of the class goes down
/// the list; every layer whose conditions hold and whose chance comes up replaces what it
/// names (weapons, protection) and leaves the rest as the layers before it left it. So a
/// campaign's enemies grow with the rival's technology, the difficulty and the calendar,
/// and two ships of one flight can differ (the original fits its aliens and pirates this
/// way, `notes/re/flight/README.md` §15).
///
/// ```yaml
/// fits:
///   - {beams: [ray_gun, ray_gun]}
///   - {tech: [2, 3], shields: 400}
///   - {tech: [3, 3], chance: 15%, per_month: 1%, beams: [heavy_ray, ray_gun]}
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct FitLayer {
    /// The rival's tech level, `[from, to]` (`strategist.economy`; 1 outside a campaign).
    pub tech: [u32; 2],
    /// The difficulty level's index, `[from, to]` (0 = the easiest).
    pub level: [u32; 2],
    /// Only once the player has researched this topic (campaigns only).
    pub topic: Option<String>,
    /// The chance it applies, plus `per_level` × the level's index and `per_month` × the
    /// campaign month.
    pub chance: f32,
    pub per_level: f32,
    pub per_month: f32,
    /// One per mount; `None` (`same`) leaves that mount's beam as it is.
    pub beams: Option<Vec<Option<BeamId>>>,
    pub missiles: Option<Vec<(MissileId, u32)>>,
    /// Shield points per facing, and armour points.
    pub shields: Option<f32>,
    pub armor: Option<f32>,
    pub accumulator_shields: Option<bool>,
    pub psi_guard: Option<f32>,
    /// The class's systems with these added.
    pub systems: Option<Vec<SystemId>>,
}

/// When and against whom a battle is fought, as [`FitLayer`]s see it.
#[derive(Debug, Clone, PartialEq)]
pub struct FitContext {
    /// The rival's tech level (1–3 in the original).
    pub tech: u32,
    /// The campaign month, 0 = the first.
    pub month: u32,
    /// The topics the player has researched.
    pub topics: Vec<String>,
}

impl Default for FitContext {
    fn default() -> Self {
        FitContext { tech: 1, month: 0, topics: Vec::new() }
    }
}

impl FitLayer {
    /// The chance (0–1) that the layer applies in this battle; 0 when a condition fails.
    pub fn odds(&self, cx: &FitContext, level: usize) -> f32 {
        let within = |r: [u32; 2], v: u32| (r[0]..=r[1]).contains(&v);
        let known = |t: &String| cx.topics.iter().any(|k| k.eq_ignore_ascii_case(t));
        if !within(self.tech, cx.tech) || !within(self.level, level as u32) || !self.topic.as_ref().is_none_or(known) {
            return 0.0;
        }
        (self.chance + self.per_level * level as f32 + self.per_month * cx.month as f32).clamp(0.0, 1.0)
    }
}

/// `grade_rise: {from_month: 2, chance: 50%, per_month: 2%, grade: 2}`: in a campaign
/// battle from that month on, an AI pilot of the class flies at `grade` with a chance of
/// `chance + per_month × month` (the original's AlienType1/2: 50 + 2m % from month 2,
/// `../notes/re/unknowns-2026-11.md` §5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradeRise {
    pub from_month: u32,
    pub chance: f32,
    pub per_month: f32,
    pub grade: u8,
}

/// A beam (energy) weapon.
#[derive(Debug, Clone, PartialEq)]
pub struct BeamClass {
    pub id: String,
    pub name: String,
    /// Damage per hit.
    pub damage: f32,
    /// Energy drawn per shot.
    pub energy_cost: f32,
    /// Shots per second.
    pub rate_of_fire: f32,
    /// Bolt speed, m/s.
    pub speed: f32,
    /// Maximum reach, metres.
    pub range: f32,
    /// Shields lose this many points per point of damage they stop (the original's
    /// Phase Cannon: 1.5).
    pub shield_factor: f32,
    /// A mount's hit points (`hit_points`; the original's beam `HitPoints`). 0: the
    /// mount cannot be damaged.
    pub hit_points: f32,
    pub color: [f32; 3],
    /// Sound asset reference, if any.
    pub sound: Option<String>,
    /// Pack that defined this beam (pack-relative sound paths resolve there).
    pub pack: usize,
    /// How its hits land (`effect: normal | systems`).
    pub damage_mode: DamageMode,
    /// `effect: systems` beams: a ship they hit repairs this many times more slowly until
    /// nothing is left to repair (`repair_slowdown: 10`, the Tachyon Pulser; 1 = no effect).
    pub repair_slowdown: f32,
    /// How hard a hit shoves the ship it strikes (`knock:`): the change of speed, m/s, of a
    /// 10-tonne ship; a heavier one moves less ([`crate::sim::combat::knock`]).
    pub knock: f32,
    /// Its hits strike the pilot's mind instead of the ship (`psi:`).
    pub psi: Option<PsiRule>,
}

/// A beam that attacks the pilot (`psi:`; the original's Psi Blaster, `0x452bd0`, flight
/// README §4.4 and §16, verified). It does no damage. It works when a roll of 0–99 is not above
/// `attacker's psionics + bonus − target's psionics − the target's psi_guard`; what the
/// pilot then does follows from `b = 100 − bravery`: above `control_above` they turn on
/// their own side, between `panic_above` and `control_above` they panic, below
/// `panic_above` they flee. It never takes the player's own craft.
///
/// ```yaml
/// psi: {bonus: 10, panic_above: 40, control_above: 80, lasts: [30s, 120s]}
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PsiRule {
    pub bonus: f32,
    pub panic_above: f32,
    pub control_above: f32,
    /// Shortest and longest effect, seconds.
    pub lasts: [f32; 2],
}

impl PsiRule {
    fn parse(g: Get) -> PsiRule {
        let times: Vec<f32> = g.list("lasts").iter().filter_map(|t| quantity(t, Unit::Time).ok()).collect();
        let lasts = match times[..] {
            [a, b] => [a.max(0.0), b.max(a.max(0.0))],
            _ => [30.0, 120.0],
        };
        PsiRule {
            bonus: g.num("bonus").unwrap_or(10.0),
            panic_above: g.num("panic_above").unwrap_or(40.0),
            control_above: g.num("control_above").unwrap_or(80.0),
            lasts,
        }
    }
}

/// A missile or torpedo.
#[derive(Debug, Clone, PartialEq)]
pub struct MissileClass {
    pub id: String,
    pub name: String,
    pub speed: f32,
    /// Flight time before self-destruct, seconds.
    pub duration: f32,
    pub impact_damage: f32,
    pub proximity_damage: f32,
    /// How hard its explosion shoves the ships it damages (`knock:`): m/s for a 10-tonne
    /// ship, per point of damage.
    pub knock: f32,
    /// Distance at which the proximity fuse triggers, metres.
    pub proximity_radius: f32,
    /// Kilograms each round adds to the carrying ship's mass (`flight.drive` only).
    pub mass: f32,
    /// Homing leads its target as if it flew at this speed along its heading, m/s (the
    /// original assumes 200); 0 = pure pursuit of the target's position.
    pub lead_speed: f32,
    /// A launcher's hit points (`launcher_hit_points`; the original's `*Launcher`
    /// `HitPoints`). 0: the launcher cannot be damaged.
    pub launcher_hit_points: f32,
    /// A Nova bomb (`fuse: 60s`): it does not go off on contact; it detonates this many
    /// seconds after launch (0 = an ordinary missile).
    pub fuse: f32,
    /// Shots per second from its launcher (`launcher_rate`; the original's launcher
    /// `RateOfFire`); 0 = the engine's fixed refire.
    pub launcher_rate: f32,
    /// The original's missile flight (`flight: original`, flight README §5.2): straight for
    /// 250 ms, then a throttle that falls in hard turns and recovers on target.
    pub original_flight: bool,
    /// Also detonate when this close to the target while more than 45° off it, passing
    /// (`pass_fuse: 25m`); 0 = the engine's proximity fuse.
    pub pass_fuse: f32,
    /// `blast: {impact, radius}`: the warhead hits every object within `impact` with its
    /// impact damage and every one out to `radius` with its proximity damage, with no
    /// falloff (the original); `None` = the struck ship (or the target) alone.
    pub blast: Option<(f32, f32)>,
    /// Running out of fuel leaves a dud: no explosion (`dud_on_expiry: true`).
    pub dud_on_expiry: bool,
    /// The lock is lost when the target is more than this many degrees off the nose
    /// (`lose_lock_beyond: 170`; 0 = never).
    pub lose_lock_beyond: f32,
    /// Hit points a beam bolt must beat to destroy it (`hit_points`, held to 10–500).
    pub hit_points: f32,
    /// Its flight time is held to this (`max_life: 10s`; 0 = its duration).
    pub max_life: f32,
    /// `images: {count, offset, after}`: decoy images beside it, `after` seconds out.
    pub images: Option<(u32, f32, f32)>,
    /// `retarget_every: [5s, 6s]`: while its decoy lives, hostile pilots chasing the
    /// launcher switch to the decoy at this interval (a Doppelganger).
    pub retarget_every: Option<[f32; 2]>,
    /// With `fuse`: the battle is over this many seconds after the detonation (the
    /// `battle_over` mission query; 0 = never).
    pub ends_battle_after: f32,
    /// With `fuse`: how many hostile AI craft go to shoot it down in flight, and how many
    /// more fly with them (`intercept: {ships: 2, escorts: 1}`; [`crate::sim::tactics`]).
    pub intercept: [usize; 2],
    /// With `fuse`: radio lines at these seconds after launch (`warnings: [{at, line,
    /// text}]`): a voice line of the launcher's wingmen and/or a text.
    pub warnings: Vec<(f32, Option<String>, String)>,
    /// Space drag on it (`drag: 2`, per second; the original's motion step, which it applies
    /// to ships and missiles alike): with `flight: original` it then settles at its commanded
    /// push divided by this, and its path lags its nose in a turn. 0 = none: it flies at the
    /// commanded speed itself, straight along its nose.
    pub drag: f32,
    /// A `sidestep` missile's thrusters: `(m/s² per degree, degrees)`: it pushes itself
    /// sideways towards a target further off the nose than the angle (`side_thrust:
    /// {per_degree, beyond}`). `None`: the engine's weave.
    pub side_thrust: Option<(f32, f32)>,
    /// Turn rate while homing, degrees per second.
    pub turn_rate: f32,
    /// Seconds the target must stay in the lock cone before launch locks on.
    pub lock_time: f32,
    pub color: [f32; 3],
    pub sound: Option<String>,
    pub pack: usize,
    /// How it steers (see `sim::guidance`).
    pub guidance: Guidance,
    /// How its warhead's damage is applied.
    pub damage_mode: DamageMode,
    /// Parallax: decoys released at launch.
    pub decoys: u32,
    /// Cluster: the submunition class and how many.
    pub cluster: Option<(MissileId, u32)>,
    /// Cluster: split when this close to the target, metres.
    pub split_range: f32,
    /// Cloaked wait: wake when a hostile comes this close, metres.
    pub trigger_range: f32,
    /// The effect drawn (and heard) when it detonates; the engine's default if none.
    pub explosion: Option<EffectId>,
}

/// How a missile steers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guidance {
    /// Turns towards its locked target (or flies straight without a lock).
    Homing,
    /// Never steers.
    Dumbfire,
    /// Homing, with its own thrusters: turns twice as hard and weaves near the target.
    Sidestep,
    /// Homing; releases decoys that lure enemy missiles away from the launcher.
    Parallax,
    /// Dropped behind the launcher; waits, cloaked, until a hostile comes near.
    CloakedWait,
    /// Homing; splits into submunitions near the target.
    Cluster,
    /// Not a missile at all: launches a decoy copy of the launcher's ship.
    Doppelganger,
}

impl Guidance {
    fn parse(s: &str) -> Option<Guidance> {
        Some(match s.to_ascii_lowercase().as_str() {
            "homing" => Guidance::Homing,
            "dumbfire" => Guidance::Dumbfire,
            "sidestep" => Guidance::Sidestep,
            "parallax" => Guidance::Parallax,
            "cloaked_wait" => Guidance::CloakedWait,
            "cluster" => Guidance::Cluster,
            "doppelganger" => Guidance::Doppelganger,
            _ => return None,
        })
    }
}

/// How damage is applied to a ship.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageMode {
    /// Shields (the facing hit), then armour, then hull.
    Normal,
    /// Straight through the shields to the armour.
    BypassShields,
    /// Spread over the whole ship: half runs the fore chain (fore shield, fore armour,
    /// hull) and half the aft chain, whatever side was hit (the Enveloping torpedo; flight
    /// README §5.2, verified). With one armour pool both halves meet the same armour.
    Enveloping,
    /// Half runs the struck side's normal chain, half skips the shield and goes armour →
    /// hull (the original's Permeator, flight README §5.2, verified).
    Permeator,
    /// The struck shield absorbs 1:1; whatever is left skips armour and hull and strikes
    /// the ship's systems (`damage.tachyon_table`, or one random system); the target's
    /// repair slows (the original's Tachyon Pulser, flight README §4.4, verified).
    Systems,
}

/// A side in the conflict.
#[derive(Debug, Clone, PartialEq)]
pub struct Faction {
    pub id: String,
    pub name: String,
    /// Colour used on radar and HUD.
    pub color: [f32; 3],
    /// Ids of factions this one fights.
    pub hostile: Vec<String>,
}

/// Which flight model the ruleset uses (see [`crate::sim::flight`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlightModel {
    /// Throttle is thrust; ships coast; reverse thrust and the brake slow them.
    Newtonian,
    /// Throttle is a target speed with automatic deceleration (arcade).
    Assisted,
}

/// Global flight and sensor settings.
#[derive(Debug, Clone, PartialEq)]
pub struct FlightRules {
    /// `[flight] Model = newtonian | assisted` (default newtonian).
    pub model: FlightModel,
    /// Radius of the playable arena around the origin, metres (0 = unlimited). Ships
    /// reaching it are halted against the edge.
    pub arena_radius: f32,
    /// Afterburner speed bonus, m/s.
    pub afterburner_boost: f32,
    /// Afterburner energy use, per second.
    pub afterburner_cost: f32,
    /// Missile lock cone half-angle, degrees.
    pub lock_angle: f32,
    /// Sensor range shown on radar, metres.
    pub radar_range: f32,
    /// Seconds of hyperdrive countdown before a ship jumps out of the battle.
    pub hyperspace_time: f32,
    /// The throttle every ship starts at (`start_throttle: 50%`; the original's power
    /// block starts at 50 %, flight README §2). Default 0.
    pub start_throttle: f32,
    /// Beam bolts can strike missiles (`beams_hit_missiles: {chance, radius}`; the
    /// original, flight README §4.4): `None` = bolts pass through them.
    pub beams_hit_missiles: Option<(f32, f32)>,
    /// Radar and target-marker colours by relation to the player:
    /// `flight: {radar_colors: {friendly: […], hostile: […], neutral: […]}}`.
    pub radar_colors: RadarColors,
    /// How a fired bolt moves: `flight: {bolt_frame: world | ship}` (see [`BoltFrame`]).
    pub bolt_frame: BoltFrame,
    /// With `bolt_frame: ship`, seconds a bolt stays in the firing ship's frame
    /// (`flight: {bolt_carry: 0.3s}`).
    pub bolt_carry: f32,
    /// True: a bolt leaves the gun with the firing ship's velocity plus its muzzle speed
    /// (physics); false: with its muzzle speed alone, as in the original
    /// (`flight: {bolt_inherit: false}`).
    pub bolt_inherit: bool,
    /// Off target, a part-built missile lock runs down as fast as it built up (the
    /// original) instead of being lost at once (`flight: {lock_decay: true}`).
    pub lock_decay: bool,
    /// Once locked, the lock cone is this many times wider (`flight: {lock_hold: 2}`).
    pub lock_hold: f32,
    /// Scene lighting: `flight: {lighting: {ambient, sun, rim, distant_dot}}`.
    pub lighting: Lighting,
    /// How collisions feel: `flight: {collision: {restitution, spin, tumble}}`.
    pub collision: CollisionRules,
    /// A wingman's formation slot is at least this many × the two ships' combined radii
    /// from its leader (`flight: {formation_gap: 3}`).
    pub formation_gap: f32,
    /// How many AI pilots go for one target at a time (`flight: {attackers: {player: 2,
    /// other: 3}}`); `None` = no limit.
    pub attackers: Option<Attackers>,
    /// The chance that an AI craft shot helpless is destroyed by its nearest mate, so that
    /// nobody salvages or captures it (`flight: {finish_own: 25%}`); 0 = never.
    pub finish_own: f32,
    /// The formation wingmen fly in when a role names none (`flight: {formation: vee}`).
    pub formation: String,
    /// Seconds the battle runs on after a mission's result before the debrief appears,
    /// so the last explosion can be watched (`flight: {debrief_delay: 30s}`).
    pub debrief_delay: f32,
    /// The original's motion model (`flight: {drive: {…}}`), if the campaign uses it.
    pub drive: Option<Drive>,
    /// AI pilots' grades (`flight: {pilot_grades: …}`): obstacle look-ahead and the long-range
    /// sprint, if the campaign uses them.
    pub pilot_grades: Option<PilotGrades>,
    /// How beam link modes group the mounts (`flight: {link_modes: engine | original}`).
    pub link_modes: LinkModes,
    /// The original's turn model (`flight: {turning: {…}}`), if the campaign uses it;
    /// otherwise turn rates are degrees per second, smoothed by `AngularDamp`.
    pub turning: Option<Turning>,
    /// The smaller numbers, in groups (see [`super::tuning`]).
    pub ai: super::tuning::AiTuning,
    pub missiles: super::tuning::MissileTuning,
    pub physics: super::tuning::PhysicsTuning,
}

/// The original Interceptor's motion model (`flight.drive`; Interceptor.exe and
/// xcgen.dll, verified). Every ship is slowed by drag, `dv/dt = a − drag × v`, so it
/// settles at `a / drag` and coasting ships come to rest.
///
/// - **Flown by the player:** `a = thrust (kN) × thrust_scale × power × throttle / mass`
///   along the nose, where `power = 1 − power_cost × (beam level + shield level +
///   switched-on system steps)`; reverse gives `reverse` of that; the afterburner adds
///   `afterburner × thrust × thrust_scale / mass` at any throttle. Speed is then held to
///   `MaxSpeed`.
/// - **AI pilots:** `a = S × throttle` (the class's `ai_speed`), with no mass and no
///   speed cap. Their speed requests are read as a share of the class's `max_speed`.
///
/// ```yaml
/// drive: {drag: 2, thrust_scale: 100000, power_cost: 8.333%, reverse: 50%, afterburner: 50%, shield_mass: 250}
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Drive {
    /// Drag, per second.
    pub drag: f32,
    /// Newtons of push per kN of thrust at full throttle (the original multiplies by its
    /// throttle percentage, so 100,000).
    pub thrust_scale: f32,
    /// Engine power lost per power level or system step in use.
    pub power_cost: f32,
    /// Reverse thrust as a share of forward thrust.
    pub reverse: f32,
    /// Afterburner thrust as a share of full thrust.
    pub afterburner: f32,
    /// Kilograms a fitted shield adds.
    pub shield_mass: f32,
    /// The range AI drive factors are held to.
    pub ai_speed_range: [f32; 2],
}

impl Drive {
    fn parse(g: Get) -> Drive {
        let range = g.nums("ai_speed_range").filter(|v| v.len() == 2).unwrap_or(vec![100.0, 500.0]);
        Drive {
            drag: g.num("drag").unwrap_or(2.0).max(0.0),
            thrust_scale: g.num("thrust_scale").unwrap_or(1000.0).max(0.0),
            power_cost: g.qty("power_cost", Unit::Fraction).unwrap_or(0.0).max(0.0),
            reverse: g.qty("reverse", Unit::Fraction).unwrap_or(0.5).max(0.0),
            afterburner: g.qty("afterburner", Unit::Fraction).unwrap_or(0.5).max(0.0),
            shield_mass: g.num("shield_mass").unwrap_or(0.0).max(0.0),
            ai_speed_range: [range[0].min(range[1]), range[0].max(range[1])],
        }
    }
}

/// An AI drive factor (`ai_speed: 250` or `ai_speed: {min: 350, max: 400, level_step: 40}`):
/// each ship rolls one between `min` and `max`, plus `level_step` per difficulty level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiSpeed {
    pub min: f32,
    pub max: f32,
    pub level_step: f32,
}

impl AiSpeed {
    fn parse(n: &Node) -> Result<AiSpeed, String> {
        if let Some(v) = n.as_str() {
            let v: f32 = v.parse().map_err(|_| format!("'{v}' is not a number"))?;
            return Ok(AiSpeed { min: v, max: v, level_step: 0.0 });
        }
        let g = Get(n);
        let min = g.num("min").ok_or("give a number or {min, max, level_step}")?;
        let max = g.num("max").unwrap_or(min).max(min);
        Ok(AiSpeed { min, max, level_step: g.num("level_step").unwrap_or(0.0) })
    }

    /// The factor for difficulty `level` and a roll `r` in 0..1, held to `range`.
    pub fn pick(&self, level: usize, r: f32, range: [f32; 2]) -> f32 {
        (self.min + (self.max - self.min) * r + self.level_step * level as f32).clamp(range[0], range[1])
    }
}

/// How the beam link modes pick the mounts that fire (`flight.link_modes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinkModes {
    /// The engine's: full = every mount, linked = the next two mounts, unlinked = the
    /// next mount; a group fires together once all its mounts are ready and its whole
    /// energy is there.
    #[default]
    Engine,
    /// The original's (flight README §3, verified): full = every mount, linked = every
    /// mount of the selected mount's beam type, unlinked = the selected mount; each mount
    /// fires on its own when its own timer has run out and the energy pays for its shot.
    Original,
}

/// `flight.attackers`: the most AI pilots on the player, and on any other ship. A pilot
/// that finds its target over the limit takes another, if there is one
/// ([`crate::sim::tactics`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attackers {
    pub player: usize,
    pub other: usize,
}

/// AI pilot grades (`flight.pilot_grades`; the original's pilot record +0x28, a grade
/// 0–4: X-COM 0, pirates 1, freighter crews 2, aliens 1–4; notes/re/unknowns-2026-11.md §5).
///
/// A grade sets how far ahead along its course an AI pilot looks for obstacles, and whether
/// it **sprints** when its target is far: with `sprint`, beyond `sprint_beyond` it flies at
/// `sprint_throttle` (the original's 1.0625 S) — so does every pilot from difficulty level
/// `sprint_from_level` on.
///
/// ```yaml
/// pilot_grades:
///   lookahead: 250m                     # no pilot, or a grade not listed
///   grades: [{lookahead: 225m, sprint: false}, {lookahead: 250m}, {lookahead: 100m}]
///   sprint: {beyond: 3km, throttle: 106.25%, from_level: 3}
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PilotGrades {
    /// Look-ahead in metres for a ship without a grade, or a grade beyond the list.
    pub lookahead: f32,
    /// Per grade, from 0: `(lookahead in metres, sprints)`.
    pub grades: Vec<(f32, bool)>,
    /// Per grade: the range a pilot without a full record rolls its psionics in
    /// (`psionics: [50, 80]`; `None`: 50).
    pub psionics: Vec<Option<[f32; 2]>>,
    pub sprint_beyond: f32,
    pub sprint_throttle: f32,
    /// Difficulty level index from which every pilot sprints (`usize::MAX` = never).
    pub sprint_from_level: usize,
}

impl PilotGrades {
    fn parse(g: Get) -> PilotGrades {
        let lookahead = g.qty("lookahead", Unit::Distance).unwrap_or(250.0).max(0.0);
        let grades = g
            .node("grades")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .map(|item| {
                let gr = Get(item);
                (gr.qty("lookahead", Unit::Distance).unwrap_or(lookahead).max(0.0), gr.bool("sprint").unwrap_or(true))
            })
            .collect();
        let psionics = g
            .node("grades")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .map(|item| Get(item).nums("psionics").filter(|v| v.len() == 2).map(|v| [v[0], v[1].max(v[0])]))
            .collect();
        let sp = g.node("sprint").map(Get);
        PilotGrades {
            lookahead,
            grades,
            psionics,
            sprint_beyond: sp.and_then(|s| s.qty("beyond", Unit::Distance)).unwrap_or(3000.0).max(0.0),
            sprint_throttle: sp.and_then(|s| s.qty("throttle", Unit::Fraction)).unwrap_or(1.0625).clamp(0.0, 1.25),
            sprint_from_level: sp.and_then(|s| s.num("from_level")).map(|l| l.max(0.0) as usize).unwrap_or(usize::MAX),
        }
    }

    /// `(look-ahead, sprints)` for a pilot of `grade` (`None`: no pilot record) at
    /// difficulty `level`.
    pub fn of(&self, grade: Option<u8>, level: usize) -> (f32, bool) {
        let (ahead, sprint) =
            grade.and_then(|k| self.grades.get(k as usize).copied()).unwrap_or((self.lookahead, true));
        (ahead, sprint || level >= self.sprint_from_level)
    }
}

/// The original Interceptor's turn model (`flight.turning`; Interceptor.exe, verified).
///
/// The hull's `RollRate`, `PitchRate` and `YawRate` are the original's own numbers, not
/// degrees. Per axis the stick asks for `u = rate × gain × stick` (pitch and yaw also
/// fall to zero at `LockSpeed`), and the turn rate approaches `u / k` with time constant
/// `1 / k`, where `k = damping × (1 − damp_step × AngularDamp) × q` and `q` is the
/// manoeuvring system's condition. AI pilots instead turn at their class's fixed
/// `ai_turn` rates (or `ai_rates`) with no smoothing.
///
/// ```yaml
/// turning: {gain: 0.08, damping: 4, damp_step: 0.1, ai_rates: {pitch: 2, yaw: 2, roll: 3}}
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Turning {
    pub gain: f32,
    pub damping: f32,
    pub damp_step: f32,
    /// AI turn rates, radians per second as `[pitch, yaw, roll]`, for classes without
    /// `ai_turn`.
    pub ai_rates: [f32; 3],
}

impl Turning {
    fn parse(g: Get) -> Turning {
        let r = g.node("ai_rates").map(Get);
        let rate = |k: &str, d: f32| r.as_ref().and_then(|r| r.num(k)).unwrap_or(d).max(0.0);
        Turning {
            gain: g.num("gain").unwrap_or(0.08).max(0.0),
            damping: g.num("damping").unwrap_or(4.0).max(0.01),
            damp_step: g.num("damp_step").unwrap_or(0.1).max(0.0),
            ai_rates: [rate("pitch", 2.0), rate("yaw", 2.0), rate("roll", 3.0)],
        }
    }

    /// The steady turn rate (radians per second) the stick at full deflection gives on
    /// one axis at rest, for a hull `rate` and `angular_damp`, undamaged.
    pub fn steady_rate(&self, rate: f32, angular_damp: f32) -> f32 {
        rate * self.gain / self.k(angular_damp, 1.0)
    }

    /// The response constant `k` (1/s) for `angular_damp` and controls condition `q`.
    pub fn k(&self, angular_damp: f32, q: f32) -> f32 {
        // A very loose hull (AngularDamp near 10) would reach k = 0 and never settle:
        // keep a small floor so the maths stays finite.
        (self.damping * (1.0 - self.damp_step * angular_damp) * q).max(0.05)
    }
}

/// How ships respond to hitting each other (see `sim::combat::ship_collisions`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionRules {
    /// Bounciness of an impact: 0 = the ships stop together, 1 = a perfect bounce.
    pub restitution: f32,
    /// How strongly the angle of impact sets a ship spinning (1 = the engine's default).
    pub spin: f32,
    /// Longest time (seconds) a hard hit leaves the pilot without full control.
    pub tumble: f32,
    /// Damage each ship takes per m/s of closing speed (`damage: 0.5`; the engine's 0.1).
    pub damage: f32,
    /// Slower impacts than this (m/s) do no damage (`damage_above: 20`).
    pub damage_above: f32,
    /// The most one impact can do (`damage_max: 60`; 0 = no limit).
    pub damage_max: f32,
}

impl CollisionRules {
    /// The damage an impact at `closing` m/s does to each ship.
    pub fn damage_at(&self, closing: f32) -> f32 {
        if closing <= self.damage_above {
            return 0.0;
        }
        let d = closing * self.damage;
        if self.damage_max > 0.0 {
            d.min(self.damage_max)
        } else {
            d
        }
    }
}

impl Default for CollisionRules {
    fn default() -> Self {
        CollisionRules { restitution: 0.5, spin: 1.0, tumble: 2.5, damage: 0.1, damage_above: 10.0, damage_max: 0.0 }
    }
}

/// How a bolt (beam-weapon shot) moves once fired.
///
/// - `World` (the default) is plain physics: a bolt leaves with the ship's velocity,
///   plus the extra sideways speed the muzzle has from the ship's turn (ω × r), plus
///   its muzzle speed along the gun. After that it flies straight, whatever the ship
///   does. Seen from a drifting ship it still moves straight ahead of the guns,
///   because it shares the ship's drift.
/// - `Ship` is an arcade option: for `bolt_carry` seconds the bolt moves in the ship's
///   own frame, so it turns with the nose; then it continues in a straight line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoltFrame {
    #[default]
    World,
    Ship,
}

/// How ships are lit: `ambient` + `sun` × (facing the sun) + `rim` × (edge-on to the
/// camera). A bright rim outlines dark hulls against black space. `distant_dot` (pixels)
/// draws a ship smaller than that on screen as a dot in its radar colour, so far-off
/// craft never vanish into the starfield (0 = off).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lighting {
    pub ambient: f32,
    pub sun: f32,
    pub rim: f32,
    pub distant_dot: f32,
}

impl Default for Lighting {
    fn default() -> Self {
        Lighting { ambient: 0.30, sun: 0.85, rim: 0.0, distant_dot: 4.0 }
    }
}

/// The colour names a console theme may set (CSS variables of the console page).
pub const CONSOLE_COLORS: [&str; 9] = ["bg", "panel", "line", "ink", "dim", "hot", "warn", "danger", "off"];

/// One layer of a console theme: colours by name (see [`CONSOLE_COLORS`]), a CSS font
/// list, and the panels' corner radius in pixels. Unset values fall through to the layer
/// below (the campaign's base theme, then the page's own defaults).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ThemeLayer {
    pub colors: Vec<(String, [f32; 3])>,
    pub font: Option<String>,
    pub corner: Option<f32>,
}

/// The console theme of a campaign: a base, and overrides per cockpit id, so the console
/// can follow the craft being flown (X-COM: the colours of that craft's cockpit).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConsoleTheme {
    pub base: ThemeLayer,
    pub cockpits: HashMap<String, ThemeLayer>,
}

impl ConsoleTheme {
    /// The theme for a craft with cockpit `cockpit`: the base with that cockpit's
    /// overrides applied on top.
    pub fn for_cockpit(&self, cockpit: Option<&str>) -> ThemeLayer {
        let mut t = self.base.clone();
        if let Some(o) = cockpit.and_then(|c| self.cockpits.get(&c.to_ascii_lowercase())) {
            for (k, v) in &o.colors {
                t.colors.retain(|(n, _)| n != k);
                t.colors.push((k.clone(), *v));
            }
            t.font = o.font.clone().or(t.font);
            t.corner = o.corner.or(t.corner);
        }
        t
    }
}

/// The radio lines a pilot's voice can say, with their clips (indices into
/// [`Ruleset::voice_clips`]). Lines: `acknowledge` (an order), `status` (a status
/// report), `down` (a wingman lost), `engaging`, `kill` (any others a mod adds are kept).
/// Two keys are not lines: `name`, the speaker shown on the comms panel, and `face`, a
/// picture or a looping Smacker clip shown there while the voice speaks (Stage 6.6).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VoiceSet {
    pub id: String,
    pub lines: Vec<(String, Vec<u32>)>,
    pub name: Option<String>,
    pub face: Option<String>,
    pub pack: usize,
}

impl VoiceSet {
    /// The clips for `line` (empty if this voice has none).
    pub fn clips(&self, line: &str) -> &[u32] {
        self.lines.iter().find(|(l, _)| l == line).map(|(_, c)| c.as_slice()).unwrap_or(&[])
    }
}

/// What a contact is to the player, for its radar colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// The player's own faction.
    Friendly,
    Hostile,
    Neutral,
}

/// Radar colours (RGB, 0..1) for each [`Relation`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadarColors {
    pub friendly: [f32; 3],
    pub hostile: [f32; 3],
    pub neutral: [f32; 3],
    /// Scenario objectives the player protects (`protect: true`).
    pub objective: [f32; 3],
}

impl Default for RadarColors {
    fn default() -> Self {
        RadarColors {
            friendly: [0.35, 1.0, 0.45],
            hostile: [1.0, 0.25, 0.2],
            neutral: [0.95, 0.85, 0.35],
            objective: [0.4, 0.85, 1.0],
        }
    }
}

impl RadarColors {
    /// The blip colour for relation `r`.
    pub fn of(&self, r: Relation) -> [f32; 3] {
        match r {
            Relation::Friendly => self.friendly,
            Relation::Hostile => self.hostile,
            Relation::Neutral => self.neutral,
        }
    }
}

/// A cockpit: 2D art, a 3D model, or both, plus where the instruments go.
///
/// ```yaml
/// cockpits:
///   a:
///     image: original:CockpitA.dll#12000   # or a pack image of any resolution, or none
///     design: [640, 480]                   # the instruments' coordinate space (default)
///     model: models/cockpit.obj            # optional 3D cockpit around the pilot's eye
///     model_offset: [0, -0.2, 0]           # metres from the eye (x right, y up, -z ahead)
///     instruments: {mfd: [246, 338, 156, 82]}
///     anchors:                             # 3D cockpits: instruments on the model's surface
///       mfd: {at: [0, -0.3, -0.8], normal: [0, 0.34, 0.94], size: [0.2, 0.15]}
/// ```
///
/// An HD repaint can simply *override* the original image file (same design space, any
/// pixel size); a widescreen redesign sets its own `design` and instrument rectangles.
#[derive(Debug, Clone, PartialEq)]
pub struct CockpitDef {
    pub id: String,
    /// Asset reference of the 2D cockpit art, if any.
    pub image: Option<String>,
    /// Pack whose rules defined this cockpit (pack-relative paths resolve there).
    pub image_pack: usize,
    /// Width and height of the design space the instruments are placed in.
    pub design: [f32; 2],
    /// Asset reference of a 3D cockpit model, if any.
    pub model: Option<String>,
    pub model_offset: [f32; 3],
    pub model_scale: f32,
    /// Instrument rectangles in design-space pixels: `(x, y, w, h)`.
    pub instruments: HashMap<String, [f32; 4]>,
    /// 3D cockpits: instruments drawn in perspective on the model's surface.
    pub anchors: HashMap<String, Anchor>,
    /// How the screen beside a narrower-than-the-screen cockpit is filled (R-HUD-013).
    pub wide: WideFill,
    /// How the `ship_status` instrument's shield bands sit on this cockpit's art.
    pub ship_status: ShipStatusLook,
}

/// The geometry of the `ship_status` instrument's shield bands, so they can lie exactly on
/// rings painted into the cockpit art: `cockpits: {a: {ship_status: {rings: [0.84, 0.59,
/// 0.33], width: 0.09, tilt: 6.5, arc: 140, craft: 0.28}}}`.
///
/// Lengths are fractions of the instrument's half-size (its rectangle sets the centre and
/// the scale), so the same look works at any screen resolution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShipStatusLook {
    /// Radius of each band's centre line, in the order the bands light up (the first is
    /// lit even at the lowest shield level).
    pub rings: [f32; 3],
    /// Band thickness.
    pub width: f32,
    /// Counter-clockwise rotation of the whole display in degrees, for art drawn at an
    /// angle (the fore/aft split then follows the painted divider).
    pub tilt: f32,
    /// How many degrees each half's arc spans (180 = no gap at the sides).
    pub arc: f32,
    /// Size of the craft silhouette in the middle.
    pub craft: f32,
    /// Where the cockpit art itself paints the craft in the middle of the rings, in
    /// design pixels of the art (`craft_art: [x, y, w, h]`): that region is redrawn
    /// tinted by the hull instead of a drawn silhouette (#147).
    pub craft_art: Option<[f32; 4]>,
}

impl Default for ShipStatusLook {
    /// The engine's own look, used when a cockpit says nothing: three bands just inside
    /// the instrument's edge.
    fn default() -> Self {
        ShipStatusLook {
            rings: [0.989, 0.8405, 0.692],
            width: 0.11,
            tilt: 0.0,
            arc: 140.0,
            craft: 0.42,
            craft_art: None,
        }
    }
}

/// The side bands beside a 2D cockpit on a screen wider than its design (a 4:3 cockpit
/// on 16:9): `cockpits: {a: {wide: {blackout: true, color: [0,0,0], from: 0, left, right}}}`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WideFill {
    /// Cover the bands, hiding the 3D view there (false: space shows through).
    pub blackout: bool,
    /// The bands' colour (RGB 0..1).
    pub color: [f32; 3],
    /// Design-space y where the bands start: 0 = full height; the dashboard's top
    /// covers only the sides of the dashboard.
    pub from: f32,
    /// Extension art stretched over each band below `from` (the pack's own images).
    pub left: Option<String>,
    pub right: Option<String>,
}

/// Where a 3D cockpit's instrument sits on the model: a rectangle on the surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    /// The rectangle's centre in cockpit model space, metres.
    pub at: [f32; 3],
    /// The surface's outward normal (towards the pilot).
    pub normal: [f32; 3],
    /// Width and height on the surface, metres.
    pub size: [f32; 2],
}

/// Everything the game knows about its content.
#[derive(Debug, Clone, PartialEq)]
pub struct Ruleset {
    pub ships: Vec<ShipClass>,
    pub beams: Vec<BeamClass>,
    pub missiles: Vec<MissileClass>,
    pub factions: Vec<Faction>,
    pub cockpits: Vec<CockpitDef>,
    /// Ship systems: the built-in kinds first (ids = kind names), then pack additions.
    pub systems: Vec<SystemDef>,
    pub flight: FlightRules,
    /// The tablet console's look (`console: {theme, cockpits}`; R-CON-020).
    pub console: ConsoleTheme,
    pub power: PowerRules,
    pub damage: DamageRules,
    pub behaviours: Vec<BehaviourDef>,
    /// Mission types (see [`super::mission`]).
    pub missions: Vec<super::mission::MissionDef>,
    /// Battle environments and terrains (Stage 3.3–3.5; see [`super::environment`]).
    pub environments: Vec<super::environment::EnvironmentDef>,
    /// The cutscene played before a new campaign (`campaign.intro`).
    pub intro: Option<String>,
    /// The first screen of the campaign's original-style strategy screens
    /// (`campaign.strategy_screen`); `None`: the testbed's single-screen layout.
    pub strategy_screen: Option<String>,
    /// The screens of the set shown before and after a campaign battle
    /// (`campaign.briefing_screen`, `campaign.debriefing_screen`).
    pub briefing_screen: Option<String>,
    pub debriefing_screen: Option<String>,
    /// The dialog that chooses which craft fly (`campaign.launch_screen`).
    pub launch_screen: Option<String>,
    /// A video played before a new campaign (`campaign.intro_video`).
    pub intro_video: Option<String>,
    /// The main menu and credits (`campaign.menu`, `campaign.credits`; Stage 6.2).
    pub menu: super::front::MenuDef,
    pub credits: super::front::CreditsDef,
    /// The screens shown while a battle is set up (`campaign.loading`).
    pub loading: super::front::LoadingDef,
    /// Skins for the menus and strategy screens (Stage 6.1; see [`super::skin`]): the
    /// campaign's (`campaign.skin`, else the first) is `skins[0]` after loading.
    pub skins: Vec<super::skin::Skin>,
    /// Screen layouts (`screens.<id>`, Stage 6.1): `starmap` always exists (the engine's
    /// layout under whatever a pack changed).
    pub screens: Vec<super::screens::ScreenLayout>,
    /// Interactive music sets (Stage 6.4; see [`super::music`]).
    pub music: Vec<super::music::MusicSet>,
    /// Formations (MD1; see [`super::formation`]).
    pub formations: Vec<super::formation::FormationDef>,
    /// The strategy layer (Stage 4; see [`super::strategy`]); `None` for a campaign
    /// that is battles only.
    pub strategy: Option<super::strategy::StrategyDef>,
    /// Radio voice sets (`voices: {<id>: {<line>: [clips]}}`) and every voice clip they
    /// and mission chatter use, by index (the audio layer loads them as `Voice(i)`).
    pub voices: Vec<VoiceSet>,
    pub voice_clips: Vec<(String, usize)>,
    pub terrains: Vec<super::environment::TerrainDef>,
    pub model_sets: Vec<ModelSet>,
    pub debris_sets: Vec<DebrisSet>,
    pub effects: Vec<EffectDef>,
    /// The campaign's difficulty level ids (`[campaign] Difficulty`), easiest first.
    pub difficulty_levels: Vec<String>,
    /// Index of the level being played.
    pub difficulty: usize,
    /// Named sound effects from the `[sounds]` section: event name (lower case) →
    /// (asset reference, pack index). Events the engine plays: `explosion`,
    /// `big_explosion`, `shield_hit`, `hull_hit`, `lock`, `missile_launch`,
    /// `afterburner`, `target`, `denied`, `collision`.
    pub sounds: HashMap<String, (String, usize)>,
}

impl Ruleset {
    /// The voice set a clip belongs to (who is speaking), if any — mission chatter that
    /// names a set's clip is that set's speaker too.
    pub fn voice_of_clip(&self, clip: u32) -> Option<usize> {
        self.voices.iter().position(|v| v.lines.iter().any(|(_, c)| c.contains(&clip)))
    }

    /// Finds a ship class by id.
    pub fn ship_id(&self, id: &str) -> Option<ShipClassId> {
        self.ships.iter().position(|s| s.id.eq_ignore_ascii_case(id)).map(|i| ShipClassId(i as u16))
    }
    /// The class behind a handle. Handles only come from this ruleset, so indexing is safe.
    pub fn ship(&self, id: ShipClassId) -> &ShipClass {
        &self.ships[id.0 as usize]
    }

    /// The shield pool maximum that generator module `generator` gives station `hub`:
    /// the module's `shield_capacity`, or the hub's own `shields` when it has none.
    pub fn pool_capacity(&self, hub: ShipClassId, generator: ShipClassId) -> f32 {
        let cap = self.ship(generator).shield_capacity;
        if cap > 0.0 {
            cap
        } else {
            self.ship(hub).shields
        }
    }

    /// The beam class of a handle.
    pub fn beam(&self, id: BeamId) -> &BeamClass {
        &self.beams[id.0 as usize]
    }
    /// The missile class of a handle.
    pub fn missile(&self, id: MissileId) -> &MissileClass {
        &self.missiles[id.0 as usize]
    }
    /// The faction of a handle.
    pub fn faction(&self, id: FactionId) -> &Faction {
        &self.factions[id.0 as usize]
    }
    /// The faction called `id` (any case).
    pub fn faction_id(&self, id: &str) -> Option<FactionId> {
        self.factions.iter().position(|f| f.id.eq_ignore_ascii_case(id)).map(|i| FactionId(i as u16))
    }
    /// The equipment of a handle.
    pub fn system(&self, id: SystemId) -> &SystemDef {
        &self.systems[id.0 as usize]
    }
    /// The equipment called `id` (any case).
    pub fn system_id(&self, id: &str) -> Option<SystemId> {
        self.systems.iter().position(|s| s.id.eq_ignore_ascii_case(id)).map(|i| SystemId(i as u16))
    }
    /// The model set of a handle.
    pub fn model_set(&self, id: ModelSetId) -> &ModelSet {
        &self.model_sets[id.0 as usize]
    }
    /// The debris set of a handle.
    pub fn debris_set(&self, id: DebrisId) -> &DebrisSet {
        &self.debris_sets[id.0 as usize]
    }
    /// The effect of a handle.
    pub fn effect(&self, id: EffectId) -> &EffectDef {
        &self.effects[id.0 as usize]
    }
    /// The effect called `id` (any case).
    pub fn effect_id(&self, id: &str) -> Option<EffectId> {
        self.effects.iter().position(|e| e.id.eq_ignore_ascii_case(id)).map(|i| EffectId(i as u16))
    }
    /// The behaviour of a handle.
    pub fn behaviour(&self, id: BehaviourId) -> &BehaviourDef {
        &self.behaviours[id.0 as usize]
    }
    /// The behaviour called `id` (any case).
    pub fn behaviour_id(&self, id: &str) -> Option<BehaviourId> {
        self.behaviours.iter().position(|b| b.id.eq_ignore_ascii_case(id)).map(|i| BehaviourId(i as u16))
    }
    /// The schema for object-context conditions, with this campaign's level names.
    pub fn object_schema(&self) -> crate::script::Schema {
        crate::script::object::schema(&self.difficulty_levels)
    }
    /// The cockpit called `id`.
    pub fn cockpit(&self, id: &str) -> Option<&CockpitDef> {
        self.cockpits.iter().find(|c| c.id.eq_ignore_ascii_case(id))
    }
    /// True when the player may choose Simple physics: only on the campaign's first
    /// `flight.physics.simple_levels` difficulty levels (R-FLT-013); higher levels always fly Realistic.
    pub fn simple_physics_allowed(&self) -> bool {
        (self.difficulty as f32) < self.flight.physics.simple_levels
    }

    /// What `other` is to `me`: its own side, an enemy or neutral.
    pub fn relation(&self, me: FactionId, other: FactionId) -> Relation {
        if me == other {
            Relation::Friendly
        } else if self.hostile(me, other) || self.hostile(other, me) {
            Relation::Hostile
        } else {
            Relation::Neutral
        }
    }

    /// Whether the two are enemies: either one listing the other is enough.
    pub fn hostile(&self, a: FactionId, b: FactionId) -> bool {
        let (fa, fb) = (self.faction(a), self.faction(b));
        fa.hostile.iter().any(|h| h.eq_ignore_ascii_case(&fb.id))
            || fb.hostile.iter().any(|h| h.eq_ignore_ascii_case(&fa.id))
    }
    /// Makes factions `a` and `b` hostile to each other, or not (in either list).
    /// Campaign battles use it to apply the player's relations (Stage 5.5).
    pub fn set_hostile(&mut self, a: &str, b: &str, hostile: bool) {
        for (x, y) in [(a, b), (b, a)] {
            if let Some(f) = self.factions.iter_mut().find(|f| f.id == x) {
                f.hostile.retain(|h| !h.eq_ignore_ascii_case(y));
                if hostile {
                    f.hostile.push(y.to_string());
                }
            }
        }
    }

    /// A formation by id; an unknown id (or a campaign with none) gets the built-in vee.
    pub fn formation(&self, id: Option<&str>) -> super::formation::FormationDef {
        let id = id.unwrap_or(&self.flight.formation);
        self.formations.iter().find(|f| f.id == id).cloned().unwrap_or_else(super::formation::FormationDef::fallback)
    }

    /// Classes a player can choose to fly, in definition order.
    pub fn playable_ships(&self) -> Vec<ShipClassId> {
        (0..self.ships.len()).filter(|&i| self.ships[i].playable).map(|i| ShipClassId(i as u16)).collect()
    }
}

/// One rules file from one pack, already parsed.
pub struct RulesSource {
    /// Index of the pack in load order.
    pub pack: usize,
    /// The file's name (pack-relative) for error messages.
    pub file: String,
    pub doc: Node,
}

/// Looks up a section of an original INI file, e.g. `("GameSettings.ini", "Ship_IntType1")`.
/// Supplied by the caller so this module does not need to know where files live.
pub type OriginalLookup<'a> = dyn Fn(&str, &str) -> Option<Section> + 'a;

/// Builds the ruleset from all packs' rules files (in load order).
///
/// Errors are collected rather than stopping at the first: a modder fixing a file wants
/// to see every problem at once. A definition with an error is skipped.
pub fn build(sources: &[RulesSource], original: &OriginalLookup) -> (Ruleset, Vec<String>) {
    build_at(sources, original, None)
}

/// [`build`] at a chosen difficulty level (by id; `None` = the campaign's
/// `default_difficulty`, else the middle level).
pub fn build_at(sources: &[RulesSource], original: &OriginalLookup, level: Option<&str>) -> (Ruleset, Vec<String>) {
    build_with(sources, &crate::script::stmt::Library::default(), original, level)
}

/// [`build_at`] with the packs' script files (`scripts/*.ois`), which behaviours'
/// `do: script` states and `script(...)` entries in action lists call. Each call is
/// compiled here, against its own context, so a script error is a rules error.
pub fn build_with(
    sources: &[RulesSource],
    scripts: &crate::script::stmt::Library,
    original: &OriginalLookup,
    level: Option<&str>,
) -> (Ruleset, Vec<String>) {
    let mut errors = Vec::new();
    // 1. Check every file against the rules schema.
    merge::check_schema(sources, &mut errors);
    // 2. Merge the files, later packs over earlier ones.
    let (defs, entries) = merge::merge_files(sources);
    // 3. The difficulty levels and the one being played.
    let campaign = entries.iter().find(|(s, _)| s == "campaign").map(|(_, e)| e.node.clone());
    let campaign = campaign.as_ref();
    let levels = merge::pick_difficulty(campaign, level, &mut errors);
    // 4. Resolve inheritance, difficulty variants and per-level values.
    let resolved = merge::resolve_all(&defs, original, &levels, &mut errors);
    let globals = Globals { entries, original, difficulty: levels.index };
    let mut cues = SoundCues::load(&globals, &mut errors);
    let flight_node = globals.get("flight", &mut errors);
    let console_node = globals.get("console", &mut errors);
    let power_node = globals.get("power", &mut errors);
    let damage_node = globals.get("damage", &mut errors);
    let sounds_node = globals.get("sounds", &mut errors);
    // The strategy layer's global sections (the strategy layer itself is built at the
    // end, but problems reading them are reported here).
    let mut strategy_globals = globals::strategy_globals(&globals, &mut errors);
    globals::level_values(&mut strategy_globals, levels.id.as_deref(), original, &mut errors);
    let difficulty = levels.index;
    let difficulty_levels = levels.levels;

    // 5. Typed definitions. Order matters: ships refer to factions, beams and missiles.
    let factions = catalog::factions(&resolved);
    let beams = catalog::beams(&resolved, &mut cues);
    let mut missiles = catalog::missiles(&resolved, &mut cues, &mut errors);
    let systems = catalog::systems(&resolved, &mut errors);
    let damage = DamageRules::parse(damage_node.as_ref().map(|(n, _)| Get(n)), &mut errors);
    let power = PowerRules::parse(power_node.as_ref().map(|(n, _)| Get(n))).unwrap_or_else(|msg| {
        errors.push(format!("power: {msg}"));
        PowerRules::default()
    });
    // Behaviours, with conditions checked against the object context and this
    // campaign's level names.
    let behaviours = catalog::behaviours(&resolved, &difficulty_levels, scripts, &mut errors);
    // Looks: effects, debris sets and model sets (ships refer to them).
    let effects = catalog::effects(&resolved);
    catalog::link_explosions(&resolved, &effects, &mut missiles, &mut errors);
    let mut debris_sets = catalog::debris_sets(&resolved);
    let mut model_sets = catalog::model_sets(&resolved, &debris_sets, &effects, &mut errors);
    let refs = ClassRefs {
        factions: &factions,
        beams: &beams,
        missiles: &missiles,
        systems: &systems,
        behaviours: &behaviours,
        power: &power,
    };
    let mut ships =
        classes::ship_classes(&resolved, &refs, &damage, &mut model_sets, &mut debris_sets, &effects, &mut errors);
    classes::station_modules(&resolved, &mut ships, &mut errors);
    classes::minefields(&resolved, &mut ships, &mut errors);
    let cockpits = cockpits::cockpits(&resolved, &mut errors);
    let flight = flight::flight_rules(flight_node.as_ref().map(|(n, _)| n), &mut errors);
    let console = flight::console_theme(console_node.as_ref().map(|(n, _)| n), &mut errors);
    let sounds = globals::sound_table(sounds_node, &mut cues);
    // Missions: roles name classes, conditions use the battle context.
    let mut missions = world::missions(&resolved, &ships, &difficulty_levels, scripts, &mut errors);
    // Voice sets and every voice clip (sets first, then mission chatter).
    let mut voice_clips: Vec<(String, usize)> = Vec::new();
    let voices = world::voice_sets(&resolved, &mut cues, &mut voice_clips);
    world::link_chatter(&mut missions, &voices, &mut cues, &mut voice_clips, &mut errors);
    world::check_ship_voices(&ships, &voices, &mut errors);
    let terrains = world::terrains(&resolved, &mut errors);
    let environments = world::environments(&resolved, &terrains, &mut errors);
    let skins = world::skins(&resolved, campaign, &mut errors);
    let screens = world::screens(&resolved, &mut errors);
    world::check_screen_names(&screens, campaign, &mut errors);
    let music = world::music(&resolved, &mut errors);
    let formations = world::formations(&resolved, &mut errors);
    world::check_formation_names(&formations, &flight.formation, &missions, &mut errors);
    let battle = Battle { factions: &factions, ships: &ships, missions: &missions, screens: &screens };
    let strategy =
        campaign::strategy_layer(&resolved, &strategy_globals, &battle, &difficulty_levels, scripts, &mut errors);
    errors.extend(cues.errors);
    (
        Ruleset {
            strategy,
            intro: campaign.and_then(|c| Get(c).str("intro")).map(str::to_string),
            strategy_screen: campaign.and_then(|c| Get(c).str("strategy_screen")).map(str::to_string),
            briefing_screen: campaign.and_then(|c| Get(c).str("briefing_screen")).map(str::to_string),
            launch_screen: campaign.and_then(|c| Get(c).str("launch_screen")).map(str::to_string),
            debriefing_screen: campaign.and_then(|c| Get(c).str("debriefing_screen")).map(str::to_string),
            intro_video: campaign.and_then(|c| Get(c).str("intro_video")).map(str::to_string),
            menu: crate::content::front::MenuDef::parse(campaign.and_then(|c| Get(c).node("menu")).map(Get)),
            loading: crate::content::front::LoadingDef::parse(campaign.and_then(|c| Get(c).node("loading")).map(Get)),
            credits: crate::content::front::CreditsDef::parse(campaign.and_then(|c| Get(c).node("credits")).map(Get)),
            skins,
            screens,
            music,
            formations,
            voices,
            voice_clips,
            missions,
            environments,
            terrains,
            ships,
            beams,
            missiles,
            factions,
            cockpits,
            systems,
            flight,
            console,
            power,
            damage,
            behaviours,
            model_sets,
            debris_sets,
            effects,
            difficulty_levels,
            difficulty,
            sounds,
        },
        errors,
    )
}

fn rgb(g: Get, key: &str, default: [f32; 3]) -> [f32; 3] {
    match g.nums(key) {
        Some(v) if v.len() == 3 => [v[0], v[1], v[2]],
        _ => default,
    }
}

fn rect(map: &Node, key: &str) -> Option<[f32; 4]> {
    let v = Get(map).nums(key)?;
    (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
}

#[cfg(test)]
mod tests;
