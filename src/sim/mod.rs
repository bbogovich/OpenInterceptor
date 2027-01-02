//! # The simulation
//!
//! Everything that *happens* in space — flight, weapons, damage, AI — lives here, and
//! nothing here draws, plays sound or reads the keyboard. The rest of the program talks
//! to the simulation through three narrow channels:
//!
//! ```text
//!  input/AI ──Controls──▶ World::step(dt) ──SimEvent list──▶ audio, effects, HUD messages
//!                              │
//!                              └── read-only state (ships, bolts, missiles) ──▶ renderer, HUD
//! ```
//!
//! ## Why a fixed timestep
//!
//! [`World::step`] always advances by exactly [`TICK`] seconds (1/60 s). The app runs as
//! many ticks as real time requires each frame. A fixed step makes the physics
//! *deterministic* — the same inputs always give the same result, whatever the frame rate
//! — which is what makes it unit-testable and, later, replayable and network-friendly.
//!
//! ## Handles, not references
//!
//! Ships refer to each other (targets, formation leaders) through [`ShipId`]: an index
//! plus a *generation* counter. When a ship is destroyed and its slot reused, the
//! generation changes, so a stale `ShipId` simply fails to resolve instead of silently
//! pointing at the wrong ship. This "generational index" pattern is the usual Rust
//! answer to graphs of objects, where references (`&Ship`) would fight the borrow checker.

pub mod ai;
pub mod collision;
pub mod combat;
pub mod docking;
pub mod env;
pub mod flight;
pub mod guidance;
pub mod hazards;
pub mod jump;
pub mod portal;
pub mod psi;
pub mod radio;
pub mod stations;
pub mod superweapon;
pub mod systems;
pub mod tactics;
pub mod targeting;
pub mod wing;

use crate::content::equipment::{Efficiency, SystemId, SystemKind};
use crate::content::rules::{FactionId, MissileId, Ruleset, ShipClassId};
use crate::content::scenario::{AiRole, Scenario};
use collision::Shape;
use glam::{EulerRot, Quat, Vec2, Vec3};
use std::sync::Arc;

/// Length of one simulation tick, seconds.
pub const TICK: f32 = 1.0 / 60.0;

/// A generational handle to a ship (see the module docs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShipId {
    pub index: u32,
    pub generation: u32,
}

/// What a pilot (human or AI) wants the ship to do this tick.
///
/// Axes are −1..=1. Both the keyboard/gamepad code and the AI fill in this same struct,
/// so AI ships obey exactly the same flight model as the player.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Controls {
    /// +1 = nose up.
    pub pitch: f32,
    /// +1 = nose right.
    pub yaw: f32,
    /// +1 = roll right (clockwise as seen by the pilot).
    pub roll: f32,
    /// Vector-control-thruster slide: x = right, y = up. Needs VCT.
    pub slide: Vec2,
    /// Set the throttle to this value (0..=1) this tick.
    pub throttle_set: Option<f32>,
    /// Change the throttle by this much this tick.
    pub throttle_delta: f32,
    /// Toggle reverse thrust (edge-triggered).
    pub toggle_reverse: bool,
    /// Match the target's speed (edge-triggered).
    pub match_speed: bool,
    pub afterburner: bool,
    /// Hold to brake: retro-thrust against the direction of travel.
    pub brake: bool,
    /// Fly at this forward speed (m/s) this tick, using the flight computer. AI pilots
    /// steer their speed this way; it obeys the same thrust limits as the pilot.
    pub hold_speed: Option<f32>,
    /// Hold to fire beams.
    pub fire_beams: bool,
    /// Fire one missile (edge-triggered).
    pub fire_missile: bool,
    /// Cycle beam link mode (edge-triggered).
    pub cycle_link: bool,
    /// Select the next type of beam (edge-triggered).
    pub cycle_beam: bool,
    /// AI pilots: select this beam mount (`skill.choose_guns`).
    pub select_beam: Option<usize>,
    /// Wingmen: change to this missile rack (`flight.wing.match_missiles`).
    pub select_rack: Option<usize>,
    /// Select the next missile type (edge-triggered).
    pub cycle_missile: bool,
    /// Power and equipment switches (all edge-triggered).
    pub requests: Requests,
    /// Turrets: the world direction to fire beams along, if the class's `TurretArc`
    /// allows it (stations and gun platforms aim without turning the hull).
    pub aim: Option<Vec3>,
    /// Classes with `glide`: the velocity wanted, m/s in world axes, whichever way the nose
    /// points.
    pub glide: Option<Vec3>,
    /// AI pilots: how this tick's beams fire (`skill.fire_mode: pilot`); `None` keeps the
    /// ship's link mode.
    pub link: Option<LinkMode>,
    /// AI pilots with their own lock (`lock_cone`): a missile fired this tick homes on the
    /// target although the sensor has not locked.
    pub guide_missile: bool,
    /// Turrets with `free_fire`: this tick's shot draws no energy and ignores the mounts'
    /// cooldown (the turret's own interval decides when it fires).
    pub free_fire: bool,
}

/// One-press requests to the ship's power and equipment, as pilots make them from the
/// cockpit. They are edge-triggered: one press, one change.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Requests {
    /// Step the beam charge setting up one level (wrapping from the top to A).
    pub beam_charge: bool,
    /// Step the shield charge setting up one level (wrapping).
    pub shield_charge: bool,
    /// Raise shield charge one level, taking power from beams if needed.
    pub power_to_shields: bool,
    /// Raise beam charge one level, taking power from shields if needed.
    pub power_to_beams: bool,
    /// Cycle shield balance: equal → forward → aft.
    pub shield_balance: bool,
    /// Set the beam charge to this level (0 = A), as from a slider; the shield charge
    /// gives way if the budget needs it.
    pub set_beam: Option<u8>,
    /// Set the shield charge to this level; the beam charge gives way if needed.
    pub set_shield: Option<u8>,
    /// Set the shield balance outright.
    pub set_balance: Option<ShieldBalance>,
    pub tractor: bool,
    pub cloak: bool,
    pub ecm: bool,
    /// Start the hyperdrive countdown, or abort it.
    pub hyperspace: bool,
    /// Mines: blow up now.
    pub detonate: bool,
}

impl Requests {
    /// Both sets of presses together (used to carry presses between frames).
    pub fn merge(self, o: Requests) -> Requests {
        Requests {
            beam_charge: self.beam_charge || o.beam_charge,
            shield_charge: self.shield_charge || o.shield_charge,
            power_to_shields: self.power_to_shields || o.power_to_shields,
            power_to_beams: self.power_to_beams || o.power_to_beams,
            shield_balance: self.shield_balance || o.shield_balance,
            tractor: self.tractor || o.tractor,
            cloak: self.cloak || o.cloak,
            ecm: self.ecm || o.ecm,
            hyperspace: self.hyperspace || o.hyperspace,
            detonate: self.detonate || o.detonate,
            // A later setting wins over an earlier one.
            set_beam: o.set_beam.or(self.set_beam),
            set_shield: o.set_shield.or(self.set_shield),
            set_balance: o.set_balance.or(self.set_balance),
        }
    }
}

impl Controls {
    /// Combines this frame's input with one-shot requests from earlier frames that no
    /// tick has consumed yet.
    ///
    /// Frames and ticks are not in lock-step: on a 120 Hz display half the frames run no
    /// tick at all. A key *press* (throttle step, missile launch) seen in such a frame
    /// must not be overwritten by the next frame's input, so it is carried forward
    /// until [`World::step`] consumes it (and clears it). Held inputs (axes, triggers)
    /// simply take the newest value.
    pub fn carry_unconsumed(self, pending: &Controls) -> Controls {
        Controls {
            throttle_set: self.throttle_set.or(pending.throttle_set),
            throttle_delta: self.throttle_delta + pending.throttle_delta,
            toggle_reverse: self.toggle_reverse ^ pending.toggle_reverse,
            match_speed: self.match_speed || pending.match_speed,
            fire_missile: self.fire_missile || pending.fire_missile,
            cycle_link: self.cycle_link || pending.cycle_link,
            cycle_beam: self.cycle_beam || pending.cycle_beam,
            cycle_missile: self.cycle_missile || pending.cycle_missile,
            requests: self.requests.merge(pending.requests),
            ..self
        }
    }
}

/// How beam mounts fire together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkMode {
    /// Mounts fire in pairs.
    Linked,
    /// Every mount fires at once.
    Full,
    /// Mounts fire one at a time, alternating.
    Unlinked,
}

/// Who flies a ship, and their memory between ticks.
// Clippy warns that `Ai` is much bigger than `External` (an enum is as big as its
// largest variant, so the player's ship carries unused bytes). Boxing `AiState` would
// shrink the enum, but nearly every ship is AI-flown: it would add a heap allocation per
// ship and a pointer hop on every AI read, to save a few hundred bytes on one ship.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Pilot {
    /// Controlled from outside (the human player): `World::step` uses `ship.controls`
    /// as given.
    External,
    Ai(ai::AiState),
}

/// How the shield generator shares capacity between the fore and aft shields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldBalance {
    Equal,
    Forward,
    Aft,
}

/// A ship's power settings (see [`crate::content::equipment::PowerRules`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Power {
    /// Beam charge level index (0 = A).
    pub beam: u8,
    /// Shield charge level index (0 = A).
    pub shield: u8,
    pub balance: ShieldBalance,
}

/// How well a damaged system still works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Condition {
    /// Above half its hit points: full effect.
    Ok,
    /// Half its hit points or less: half effect.
    Damaged,
    /// No hit points left: no effect until repaired.
    Inoperative,
    /// Damaged beyond repair for the rest of the battle.
    Destroyed,
}

impl Condition {
    /// The fraction of its normal effect a system in this condition delivers.
    pub fn efficiency(self) -> f32 {
        match self {
            Condition::Ok => 1.0,
            Condition::Damaged => 0.5,
            Condition::Inoperative | Condition::Destroyed => 0.0,
        }
    }
}

/// One fitted system on one ship.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemState {
    pub id: SystemId,
    pub kind: SystemKind,
    /// Current hit points; may go negative down to the destruction threshold.
    pub hp: f32,
    /// Hit points when undamaged.
    pub max: f32,
    pub destroyed: bool,
    /// Knocked out (hit points reached zero) and not yet repaired back to
    /// `online_at`. Remembered separately so that the first moments of
    /// repair do not bring a wrecked system straight back.
    pub offline: bool,
    /// Switched on (tractor, cloak, ECM).
    pub on: bool,
    /// How it works when damaged, copied from its definition (`efficiency:`). A copy per
    /// ship keeps [`SystemState::efficiency`] free of any lookup into the rules.
    pub curve: Efficiency,
    /// Hits never take it below this (`min_hit_points:`).
    pub min_hp: f32,
    /// The share of its hit points at which it works again (`online_at:`).
    pub online_at: f32,
    /// The share below which it is broken (`damage.broken_below`).
    pub broken_below: f32,
}

impl SystemState {
    /// An undamaged, switched-off system with the engine's standard damage table.
    pub fn new(id: SystemId, kind: SystemKind, max: f32) -> SystemState {
        SystemState {
            id,
            kind,
            hp: max,
            max,
            destroyed: false,
            offline: false,
            on: false,
            curve: Efficiency::Standard,
            min_hp: 0.0,
            online_at: 0.25,
            broken_below: 0.0,
        }
    }

    /// An undamaged system built from its definition.
    pub fn from_def(id: SystemId, d: &crate::content::equipment::SystemDef) -> SystemState {
        SystemState {
            curve: d.efficiency,
            min_hp: d.min_hit_points.min(d.hit_points),
            online_at: d.online_at,
            ..SystemState::new(id, d.kind, d.hit_points)
        }
    }

    /// An undamaged system as craft of `class` carry it: bigger craft have tougher ones
    /// (`damage.hull_share`).
    pub fn fitted(id: SystemId, rules: &Ruleset, class: &crate::content::rules::ShipClass) -> SystemState {
        let mut s = SystemState::from_def(id, rules.system(id));
        s.max = rules.damage.part_points(s.max, class.hull);
        s.hp = s.max;
        s.broken_below = rules.damage.broken_below;
        s
    }

    /// Whether it is too badly damaged to work, though it may be repaired.
    fn broken(&self) -> bool {
        self.hp <= 0.0 || self.hp < self.max * self.broken_below
    }

    /// The fraction of its normal effect it delivers now: its `efficiency` table at its
    /// share of hit points. The standard table also honours the knocked-out state.
    pub fn efficiency(&self) -> f32 {
        match self.curve {
            Efficiency::Ignore => 1.0,
            Efficiency::Standard => self.condition().efficiency(),
            _ if self.destroyed || self.broken() => 0.0,
            curve => curve.factor(self.hp / self.max.max(1e-6)),
        }
    }

    /// Sets the hit points (never below `min_hp`) and updates the knocked-out flag.
    pub fn set_hp(&mut self, hp: f32) {
        // Without a floor the hit points may go negative, down to the destruction
        // threshold (`damage.destroy_below`).
        let floored = if self.min_hp > 0.0 { hp.max(self.min_hp) } else { hp };
        self.hp = floored.min(self.max);
        if self.broken() {
            self.offline = true;
        } else if self.hp >= self.max * self.online_at {
            self.offline = false;
        }
    }

    /// How damaged the system is, in words.
    pub fn condition(&self) -> Condition {
        if self.destroyed {
            Condition::Destroyed
        } else if self.offline || self.broken() {
            Condition::Inoperative
        } else if self.hp <= self.max * 0.5 {
            Condition::Damaged
        } else {
            Condition::Ok
        }
    }
}

/// Missile-lock progress against the current target.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Lock {
    /// Seconds the target has been inside the lock cone.
    pub progress: f32,
    pub locked: bool,
}

/// A ship (or station, or any object built from a ship class) in the world.
#[derive(Debug, Clone, PartialEq)]
pub struct Ship {
    pub class: ShipClassId,
    pub faction: FactionId,
    /// Name from the scenario (`wing1`, `base`, …).
    pub name: String,
    pub position: Vec3,
    pub rotation: Quat,
    /// World-space velocity, m/s.
    pub velocity: Vec3,
    /// Body-space angular velocity, radians/s: x = pitch, y = yaw, z = roll.
    pub angular_velocity: Vec3,
    /// The pilot's radio voice set (index into `Ruleset::voices`), from the class.
    pub voice: Option<u16>,
    /// Scenery placed by a hazard (asteroids): shown on radar only within range, like a
    /// moving craft, rather than always as stations are (40 rocks would fill the scope).
    pub scenery: bool,
    /// Simple (no-drift) physics for this ship: its velocity always follows its nose
    /// (the player's choice on the easy levels; see `flight::simple`).
    pub simple_physics: bool,
    /// How fast it is falling, m/s, under simple physics in an atmosphere: the part of its
    /// velocity that the nose does not decide (`env::air`). Always 0 elsewhere.
    pub fall: f32,
    /// How much of `velocity` is that fall, so that the next tick can take it out again.
    pub fall_applied: f32,
    /// Nobody has it under control: it is disabled, under rules that say what becomes of such
    /// craft (`flight.disabled`). It keeps its way and its spin (`flight::drift`).
    pub adrift: bool,
    /// And they die away (simple physics), instead of lasting for ever.
    pub drift_fades: bool,
    /// Its last impact that was heard: when, and how hard (m/s).
    pub bumped: (f64, f32),
    /// Seconds until the shields recharge again after the last hit (`shield_delay`).
    pub shield_hold: f32,
    /// Seconds left of a collision tumble: while above zero the pilot's turn authority
    /// is reduced and the impact's spin dies away slowly (see `flight::turn`).
    pub tumble: f32,
    /// How clumsy its own guns have made the pilot: the share of the turn rate that is gone
    /// (`beams.<id>.numbs`), and how much of it comes back each second.
    pub numb: f32,
    pub numb_fades: f32,
    /// 0..=1 fraction of max speed (negative when reversing).
    pub throttle: f32,
    pub reverse: bool,
    pub afterburning: bool,
    /// True while the brake is held (for the HUD).
    pub braking: bool,
    /// A persistent speed hold set by "match speed"; cleared by any throttle input.
    pub speed_hold: Option<f32>,
    pub hull: f32,
    /// Armour: the one pool, or the fore bank with `damage.armor: per_side`.
    pub armor: f32,
    /// The aft armour bank (`damage.armor: per_side`; always 0 with one pool).
    pub armor_aft: f32,
    pub shield_fore: f32,
    pub shield_aft: f32,
    /// Its shooting so far: bolts fired, bolts that hit a ship, missiles fired, missiles
    /// that hit (the player's record).
    pub gunnery: [u32; 4],
    /// The most one shield bank holds: the class's shields after its scale and the
    /// difficulty factors (see [`protection_max`]).
    pub shield_max: f32,
    /// The most one armour bank holds.
    pub armor_max: f32,
    /// Stations with a `shield_pool`: false once no shield generator stands, so the pool
    /// no longer recharges (see [`stations`]). Always true for everything else.
    pub pool_powered: bool,
    /// Mass in kg and the share of engine power left after the power settings
    /// (`flight.drive`; refreshed every tick by [`flight::update_drive`]).
    pub mass: f32,
    pub engine_power: f32,
    /// Top speed and acceleration as shares of the class's, from the power left for the
    /// engines (`power.engines`; [`flight::update_engines`]); 1 without that rule.
    pub speed_factor: f32,
    pub accel_factor: f32,
    /// The AI drive factor S this ship rolled (`flight.drive` and the class's
    /// `ai_speed`); 0 when it has none.
    pub drive_factor: f32,
    pub energy: f32,
    pub controls: Controls,
    pub pilot: Pilot,
    pub target: Option<ShipId>,
    /// The hostile it is putting out of action with disabling beams (`effect: systems`), for
    /// its wingmen to join in ([`wing::note_shot`]).
    pub disabling: Option<ShipId>,
    pub link_mode: LinkMode,
    /// Seconds until each beam mount may fire again.
    pub beam_cooldown: Vec<f32>,
    /// Next mount to fire in unlinked mode.
    pub next_mount: usize,
    /// Hit points of each beam mount (the class's beam `hit_points`; struck only by
    /// `damage.system_table`).
    pub beam_hp: Vec<f32>,
    /// Remaining missiles per rack.
    pub missiles: Vec<(MissileId, u32)>,
    /// Hit points left on each of the class's `hard_points`.
    pub hard_hp: Vec<f32>,
    /// Hit points of each missile launcher (rack), in `missiles` order.
    pub rack_hp: Vec<f32>,
    pub selected_rack: usize,
    pub missile_cooldown: f32,
    pub lock: Lock,
    /// Seconds since this ship was last hit (for HUD flashes).
    pub since_hit: f32,
    /// The push of its dodge now (`dodge:`), m/s² in the world's axes, how fast it fades (per
    /// second), and the seconds since it last dodged.
    pub dodge_push: Vec3,
    pub dodge_fade: f32,
    pub since_dodge: f32,
    /// Its class's `fits:` have been applied (or it has none).
    pub fitted: bool,
    pub alive: bool,
    /// Power settings: beam and shield charge, shield balance.
    pub power: Power,
    /// Fitted systems, in the class's order.
    pub systems: Vec<SystemState>,
    /// Index into `systems` of the system being repaired.
    pub repairing: Option<usize>,
    /// Repair runs this many times more slowly (a Tachyon Pulser hit) until nothing is
    /// left to repair; 1 = normal.
    pub repair_slow: f32,
    /// The ship held by this ship's tractor beam.
    pub towing: Option<ShipId>,
    /// Seconds left in the hyperdrive countdown, while one is running.
    pub hyperspace: Option<f32>,
    /// Engines and manoeuvring both knocked out: the ship drifts helplessly.
    pub disabled: bool,
    /// Seconds until its crew has the engines going again (`flight.disabled.recovers`), while
    /// it is disabled; endless for a class that never recovers.
    pub recovers_in: Option<f32>,
    /// It has been disabled before, so it is wanted whole: wingmen stop it again rather than
    /// destroy it, until it fires at one of them (`flight.disabled`).
    pub wanted_whole: bool,
    /// How often it has been disabled in this battle.
    pub times_disabled: u32,
    /// Its pilot has had enough and only wants to get away (`flight.disabled.flees_after`).
    pub fleeing: bool,
    /// Somebody has tried to fetch it with its engines broken, and it held (`try_wreck`).
    pub tow_tried: bool,
    /// Its mission says what it does to the end: it never flees of its own accord.
    pub stands: bool,
    /// Its mission wants it left alone from now on: wingmen do not shoot at it or its modules
    /// of their own accord (a mission role's `spare:`).
    pub spared: bool,
    /// Its engines were broken by ordinary damage (`flight.breakdown`), not stopped by a ray:
    /// it drifts like a disabled craft, but burns instead of sparking.
    pub broken_down: bool,
    /// The last blow to its systems came from a weapon made for that (`effect: systems`).
    pub ray_struck: bool,
    /// Once disabled it stays so (a mission role's `stays_disabled:`).
    pub stays_disabled: bool,
    /// It takes this many tugs of one side together to drag it away; 0: any one can.
    pub tugs_needed: u32,
    /// What gave it power is gone (a mission role's `powers:`): it is disabled for good.
    pub unpowered: bool,
    /// The one that runs on this one's power (a mission role's `powers:`).
    pub powers: Option<ShipId>,
    /// It has given up (a mission role's `yields:`): disabled for good, whatever is repaired.
    pub yielded: bool,
    /// Its own superweapon has burnt out its engines ([`superweapon`]): it is broken, and
    /// disabled for good.
    pub burnt_out: bool,
    /// Shares of its full hull and shield banks that no shot takes it below for now (a mission
    /// role's `holds_out:`); 0 = none.
    pub hull_floor: f32,
    pub shield_floor: f32,
    /// The pilot's health with `damage.pilot_injury` (`None`: pilots are never hurt). At
    /// 0 the pilot is unconscious and the ship drifts (`disabled`); below 0 dead.
    pub pilot_health: Option<f32>,
    /// The pilot's psionics and bravery, once a psi attack has asked ([`psi::mind_of`]) or
    /// the campaign has said.
    pub mind: Option<psi::Mind>,
    /// Left the battle by hyperspace (no longer `alive`, but not destroyed).
    pub departed: bool,
    /// Decoys (doppelgangers): seconds until it vanishes.
    pub expires: Option<f32>,
    /// Point defence: seconds until the guns can fire again.
    pub pd_cooldown: f32,
    /// The model-set state it is drawn in (`build_25` for a station under construction),
    /// from the scenario's `state:`; `None` = intact.
    pub look_state: Option<String>,
    /// Its pilot's targeting passes over station modules (the original's `I` key).
    pub skip_modules: bool,
    /// The craft its pilot marked, to keep in sight while the target changes: the convoy to
    /// guard, say. It is only shown (radar, view); nothing in the battle depends on it.
    pub marked: Option<ShipId>,
    /// Station modules: the hub it is mounted on, and where (in the hub's frame).
    pub mount: Option<(ShipId, Vec3, Quat)>,
    /// Docked at another craft, or just leaving one ([`docking`]).
    pub hold: Option<docking::Hold>,
    /// A scenario objective protected by this faction (the player's): its pilots never
    /// pick it as the nearest enemy, and the HUD marks it.
    pub protected_by: Option<FactionId>,
    /// What the mission turns on (`priority: true`): the radar rings it. Only shown.
    pub priority: bool,
}

impl Ship {
    /// Unit vector the nose points along (world space). Engine convention: −Z forward.
    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }
    /// True for the craft flown from outside the simulation. A rock of an asteroid field has
    /// no pilot of its own either, but it is scenery.
    pub fn is_player(&self) -> bool {
        self.pilot == Pilot::External && !self.scenery
    }

    /// The ship's up direction in the world.
    pub fn up(&self) -> Vec3 {
        self.rotation * Vec3::Y
    }
    /// The ship's right direction in the world.
    pub fn right(&self) -> Vec3 {
        self.rotation * Vec3::X
    }
    /// Speed along the nose, m/s.
    pub fn forward_speed(&self) -> f32 {
        self.velocity.dot(self.forward())
    }

    /// The velocity in the ship's own axes: `x` sideways drift (+ right), `y` vertical
    /// drift (+ up), `z` forward speed (+ ahead). A Newtonian ship keeps drifting after
    /// it turns, so `x` and `y` show how far its motion is off the nose.
    pub fn body_velocity(&self) -> Vec3 {
        // Rotating by the inverse (conjugate) orientation turns a world vector into
        // body axes. The engine's "forward" is -Z, so z is negated to read forward +.
        let v = self.rotation.conjugate() * self.velocity;
        Vec3::new(v.x, v.y, -v.z)
    }

    /// The first fitted system of `kind`, with its index.
    pub fn system(&self, kind: SystemKind) -> Option<(usize, &SystemState)> {
        self.systems.iter().enumerate().find(|(_, s)| s.kind == kind)
    }

    /// How well the ship's `kind` system works, 0..=1. A craft without engines,
    /// manoeuvring thrusters or sensors in its list is assumed to have working ones that
    /// are simply not modelled; any other missing system does not work at all.
    pub fn efficiency(&self, kind: SystemKind) -> f32 {
        match self.system(kind) {
            Some((_, s)) => s.efficiency(),
            None if matches!(kind, SystemKind::Engines | SystemKind::Manoeuvring | SystemKind::Sensors) => 1.0,
            None => 0.0,
        }
    }

    /// The share of engine thrust the ship has: none while it is disabled, otherwise its
    /// engines' efficiency.
    pub fn thrust_factor(&self) -> f32 {
        if self.disabled {
            0.0
        } else {
            self.efficiency(SystemKind::Engines)
        }
    }

    /// True while a switchable system of `kind` is on.
    pub fn is_on(&self, kind: SystemKind) -> bool {
        self.system(kind).is_some_and(|(_, s)| s.on)
    }

    /// True while the ship is cloaked.
    pub fn cloaked(&self) -> bool {
        self.is_on(SystemKind::Cloak)
    }
}

/// A beam bolt in flight.
#[derive(Debug, Clone, PartialEq)]
pub struct Bolt {
    pub owner: ShipId,
    pub faction: FactionId,
    pub position: Vec3,
    pub velocity: Vec3,
    /// Seconds left before it fades out.
    pub life: f32,
    /// Seconds since it was fired.
    pub age: f32,
    /// Speed relative to the ship that fired it (m/s), i.e. the weapon's muzzle speed.
    pub muzzle_speed: f32,
    pub damage: f32,
    /// Shield points lost per point of damage the shields stop (the beam's `shield_factor`).
    pub shield_factor: f32,
    /// How its hit lands (`effect: systems` for the Tachyon Pulser).
    pub mode: crate::content::rules::DamageMode,
    /// With `effect: systems`: the struck ship's repair slowdown.
    pub repair_slowdown: f32,
    /// How hard it shoves what it hits (the beam's `knock`).
    pub knock: f32,
    /// It strikes the pilot, not the ship (the beam's `psi`).
    pub psi: Option<crate::content::rules::PsiRule>,
    /// The weapon that fired it: the renderer looks up how it is drawn.
    pub beam: crate::content::rules::BeamId,
    /// Seconds the bolt still moves in its owner's frame (`flight: {bolt_frame: ship}`);
    /// 0 for an ordinary bolt that flies in a straight line.
    pub carry: f32,
    /// While `carry > 0`: the bolt's offset from, and velocity relative to, its owner,
    /// both in the owner's body axes, so they turn when the owner turns.
    pub local_offset: Vec3,
    pub local_velocity: Vec3,
}

/// A missile in flight.
#[derive(Debug, Clone, PartialEq)]
pub struct Missile {
    pub class: MissileId,
    pub owner: ShipId,
    pub faction: FactionId,
    pub target: Option<ShipId>,
    pub position: Vec3,
    pub velocity: Vec3,
    pub life: f32,
    /// A decoy: harmless, but enemy missiles may chase it.
    pub decoy: bool,
    /// Lured by the decoys of this ship (it chases them instead of its target).
    pub lured_by: Option<ShipId>,
    /// Cloaked-wait torpedoes: woken by a nearby hostile.
    pub armed: bool,
    /// Hit points left against beam bolts (`beams_hit_missiles`); set at launch.
    pub hp: f32,
    /// Where its nose points. It is the direction of `velocity` except with `drag`, when
    /// the missile slides on while it turns.
    pub nose: Vec3,
    /// What is left of its launcher's sideways drift, part of `velocity` (`flight: original`
    /// without `drag`, realistic physics): its motor cancels it.
    pub drift: Vec3,
    /// The original's flight (`flight: original`): its throttle (0..1) and its age, s.
    pub throttle: f32,
    pub age: f32,
    /// Its decoy images (`images`) have been put out.
    pub images_done: bool,
}

impl Missile {
    /// A missile in flight (not a decoy, not lured, armed).
    pub fn new(
        class: MissileId,
        owner: ShipId,
        faction: FactionId,
        target: Option<ShipId>,
        position: Vec3,
        velocity: Vec3,
        life: f32,
    ) -> Missile {
        Missile {
            class,
            owner,
            faction,
            target,
            position,
            velocity,
            life,
            decoy: false,
            lured_by: None,
            armed: true,
            hp: 10.0,
            nose: velocity.normalize_or(Vec3::NEG_Z),
            drift: Vec3::ZERO,
            throttle: 1.0,
            age: 0.0,
            images_done: false,
        }
    }
}

/// Something that happened during a tick, for presentation layers to react to.
#[derive(Debug, Clone, PartialEq)]
pub enum SimEvent {
    BeamFired {
        ship: ShipId,
        position: Vec3,
    },
    MissileLaunched {
        ship: ShipId,
        position: Vec3,
    },
    /// `shield` is true when the hit was absorbed by shields.
    Hit {
        ship: ShipId,
        position: Vec3,
        shield: bool,
    },
    /// A bolt struck something (a ship, or a missile it met): the effects throw the
    /// weapon's sparks there. Comes with, not instead of, a ship's `Hit`.
    BoltStruck {
        beam: crate::content::rules::BeamId,
        position: Vec3,
        /// Velocity of what it struck, which the sparks share.
        velocity: Vec3,
    },
    Destroyed {
        ship: ShipId,
        position: Vec3,
        radius: f32,
    },
    MissileExploded {
        position: Vec3,
        /// The detonation effect (the missile's `explosion`); `None` = the default.
        effect: Option<crate::content::looks::EffectId>,
    },
    /// Point defence fired from `from` at a missile at `to`; `hit` if it was destroyed.
    PointDefence {
        ship: ShipId,
        from: Vec3,
        to: Vec3,
        hit: bool,
    },
    LockAcquired {
        ship: ShipId,
    },
    /// `ship`'s superweapon fires: its beam starts at `position` ([`superweapon`]).
    SuperweaponFired {
        ship: ShipId,
        position: Vec3,
    },
    /// The portal held open by `ship` collapses ([`portal`]).
    PortalClosed {
        ship: ShipId,
        position: Vec3,
    },
    /// A jump point has begun to open: somebody will come out of it.
    JumpPointOpening {
        position: Vec3,
    },
    Collision {
        ship: ShipId,
        position: Vec3,
    },
    /// A message for the pilot's message line (from `ship`'s point of view).
    Message {
        ship: ShipId,
        text: String,
    },
    NoEnergy {
        ship: ShipId,
    },
    /// Something reached a ship's systems, whether or not it found one to damage.
    SystemsStruck {
        ship: ShipId,
    },
    /// A system changed condition (damaged, knocked out, destroyed or repaired).
    SystemChanged {
        ship: ShipId,
        /// Index into the ship's `systems`.
        system: usize,
        condition: Condition,
        /// True when the change came from a repair rather than damage.
        repaired: bool,
    },
    /// Engines and manoeuvring are both out: the ship is helpless (capturable).
    Disabled {
        ship: ShipId,
    },
    /// The crew of a disabled ship has its engines going again.
    Recovered {
        ship: ShipId,
    },
    /// The countdown of the ship in [`World::jump_held`] has ended.
    JumpHeld {
        ship: ShipId,
    },
    /// A ship left the battle: by its own hyperdrive (`jumped`), or docked, towed or climbed out.
    Departed {
        ship: ShipId,
        position: Vec3,
        jumped: bool,
    },
    /// `prize` was taken out of the battle in `captor`'s tractor beam.
    Captured {
        captor: ShipId,
        prize: ShipId,
    },
    /// A switchable system was turned on or off (`on`), for sounds.
    Switched {
        ship: ShipId,
        kind: SystemKind,
        on: bool,
    },
    /// A radio line from `ship` (a behaviour script's `message`), for everyone's
    /// message display.
    Radio {
        ship: ShipId,
        text: String,
        /// One of `ship`'s wingmen says it, not `ship` itself.
        wingmen: bool,
    },
    /// `ship`'s behaviour script `call` used its whole operation budget and was stopped
    /// (reported once per ship, for modders).
    ScriptStopped {
        ship: ShipId,
        call: String,
    },
    /// A voice line on the radio: `ship`'s own voice set says `line` — or, with `wingmen`,
    /// one of the player's wingmen does (the original's wingman radio messages).
    RadioLine {
        ship: ShipId,
        line: String,
        wingmen: bool,
    },
    /// A Nova bomb (`fuse`) launched by `ship` went off at `position`.
    NovaDetonated {
        ship: ShipId,
        position: Vec3,
    },
    /// One of `ship`'s hard points (`hard_points:`) was destroyed at `position`; `text` is
    /// its message and `explosion` the radius of the blast shown (0 = none).
    HardPointDestroyed {
        ship: ShipId,
        name: String,
        text: String,
        position: Vec3,
        explosion: f32,
    },
}

/// A destroyed module left on its station.
#[derive(Debug, Clone, PartialEq)]
pub struct Wreck {
    pub class: ShipClassId,
    pub hub: ShipId,
    pub offset: Vec3,
    pub rotation: Quat,
}

/// The most a ship of `class` flying for `faction` holds in each shield and armour bank:
/// the class's protection times its `protection_scale` and, when the campaign has
/// `damage.difficulty`, the factor for the current level and the ship's side.
pub fn protection_max(rules: &Ruleset, class: ShipClassId, faction: FactionId) -> (f32, f32) {
    let c = rules.ship(class);
    let (mut shields, mut armor) = (c.shields * c.shield_scale, c.armor * c.armor_scale);
    if let Some(f) = &rules.damage.difficulty {
        use crate::content::equipment::DifficultyFactors;
        let own = rules.factions.get(faction.0 as usize).is_some_and(|x| x.id == f.side);
        let (s, a) = if own { (&f.own_shields, &f.own_armor) } else { (&f.other_shields, &f.other_armor) };
        shields *= DifficultyFactors::at(s, rules.difficulty);
        armor *= DifficultyFactors::at(a, rules.difficulty);
    }
    (shields, armor)
}

/// The hit points of each beam mount of an undamaged craft of `class`.
pub fn beam_points(rules: &Ruleset, class: &crate::content::rules::ShipClass) -> Vec<f32> {
    class.beams.iter().map(|b| rules.damage.part_points(rules.beam(*b).hit_points, class.hull)).collect()
}

/// The hit points of the launchers of `racks` on an undamaged craft of `class`.
pub fn rack_points(
    rules: &Ruleset,
    class: &crate::content::rules::ShipClass,
    racks: &[(crate::content::rules::MissileId, u32)],
) -> Vec<f32> {
    let points = |m: &crate::content::rules::MissileId| rules.missile(*m).launcher_hit_points;
    racks.iter().map(|(m, _)| rules.damage.part_points(points(m), class.hull)).collect()
}

/// Sets a ship's bank maxima from its class and side and fills every bank (both shields;
/// one armour pool, or both armour banks with `damage.armor: per_side`). A station with a
/// `shield_pool` gets its pool, held in both shield banks (see [`stations`]).
pub fn fill_protection(ship: &mut Ship, rules: &Ruleset) {
    let (mut shields, armor) = protection_max(rules, ship.class, ship.faction);
    // A station's single pool is sized by its generator, with no scale or difficulty
    // factor (the original hard-codes it by generator type; flight README §8.2).
    if rules.ship(ship.class).shield_pool.is_some() {
        shields = stations::initial_capacity(rules, ship.class);
        ship.pool_powered = true;
    }
    ship.shield_max = shields;
    ship.armor_max = armor;
    (ship.shield_fore, ship.shield_aft) = (shields, shields);
    ship.armor = armor;
    ship.armor_aft = match rules.damage.armor {
        crate::content::equipment::ArmorMode::PerSide => armor,
        crate::content::equipment::ArmorMode::Pool => 0.0,
    };
}

/// The whole simulated space arena.
pub struct World {
    /// Shared, read-only game rules. `Arc` = *atomically reference-counted* pointer: many
    /// owners can share one ruleset without copying it.
    pub rules: Arc<Ruleset>,
    /// Collision shape per ship class (same indexing as `rules.ships`).
    pub shapes: Arc<Vec<Shape>>,
    /// Ship slots. A destroyed or departed ship stays in its slot (`alive = false`): a mission
    /// reads there what became of it. Only short-lived ships' slots are used again.
    pub ships: Vec<Ship>,
    generations: Vec<u32>,
    pub bolts: Vec<Bolt>,
    pub missiles: Vec<Missile>,
    /// Destroyed station modules still attached to their hub (drawn in their model
    /// set's `destroyed` state): `(module class, hub, position and rotation in the hub's
    /// frame)`.
    pub wrecks: Vec<Wreck>,
    /// Events from the most recent `step`; cleared at the start of each step.
    pub events: Vec<SimEvent>,
    /// What classes with `fits:` go by; the campaign sets it before the first tick.
    pub fit_context: crate::content::rules::FitContext,
    /// The fits made so far: (the class as it was, the layers applied, the fitted class).
    fits_made: Vec<(ShipClassId, Vec<usize>, ShipClassId)>,
    /// Simulated seconds since the start.
    pub time: f64,
    /// Pairs of ship slots touching at the end of the last tick, so a collision that
    /// persists (one ship pushing against another) counts as one impact, not one per
    /// tick. Each pair is `(lower slot, higher slot)`.
    pub contacts: Vec<(u32, u32)>,
    /// Field hazards acting every tick: a black hole, an ion storm (see [`hazards`]).
    pub hazards: hazards::ActiveHazards,
    /// The formation the player's wingmen were last ordered into (an id in
    /// `rules.formations`; `None` = the mission's own).
    pub wing_formation: Option<String>,
    /// Groups of ships that goals and flights name by index ([`tactics`]): a mission's
    /// roles, in its order, or whatever a scenario's `goal:` keys name.
    pub groups: Vec<Vec<ShipId>>,
    /// The mission's paths (`path:`), which pilots name by their index ([`ai::AiState`]).
    pub paths: Vec<crate::content::mission::PathDef>,
    /// Where the battle is: open space, or an atmosphere over a ground (see [`env`]).
    pub env: env::Env,
    /// Deterministic random-number state (xorshift), for AI variety.
    rng: u64,
    /// The seed the battle was created with (unchanged while it runs, unlike `rng`):
    /// things fixed for the whole battle, such as where terrain scatter lies, use it.
    pub seed: u64,
    /// Ships whose bolts and missiles do no damage (a cutscene's `harmless` entities: a
    /// show of fire). Hits still land, so the effects and sounds play.
    pub harmless: Vec<ShipId>,
    /// Whose shot is landing right now, so that a ship it destroys is theirs.
    pub striker: Option<ShipId>,
    /// Every ship shot down, and by whom: `(the shooter, the ship)`.
    pub credits: Vec<(ShipId, ShipId)>,
    /// Harm done to craft the shooter has no quarrel with: `(the shooter, the craft, how much)`, one
    /// entry for each pair. Missions ask for it (`player_damage`).
    pub trespasses: Vec<(ShipId, ShipId, f32)>,
    /// When a Nova bomb went off (world time), if one has (`fuse` missiles).
    pub nova_at: Option<f64>,
    /// When the battle is over (a Nova's `ends_battle_after`); the `battle_over` mission
    /// query turns true then.
    pub battle_over_at: Option<f64>,
    /// The ship whose hyperdrive does not take it out of the battle: when its countdown ends
    /// it stays, and [`SimEvent::JumpHeld`] tells the mission.
    pub jump_held: Option<ShipId>,
    /// The ways out of this battle ([`jump`]); none: craft leave from anywhere.
    pub jump_points: Vec<jump::JumpPoint>,
    /// The side that may leave from anywhere all the same: the battle is decided for it.
    pub jump_free: Option<FactionId>,
    /// Radio lines due at a world time: a Nova's `warnings`, a taunt and its answer.
    pub timed_lines: Vec<radio::TimedLine>,
    /// When an enemy last had an answer to a taunt on its way (see [`radio::taunt`]).
    pub taunt_answered: f64,
    /// Doppelganger decoys that keep drawing hostile pilots (`retarget_every`):
    /// `(launcher, decoy, next retarget time, interval band)`.
    pub decoy_pulls: Vec<(ShipId, ShipId, f64, [f32; 2])>,
    /// The guns that charge for minutes, and those that have fired ([`superweapon`]).
    pub superweapons: Vec<superweapon::Charge>,
    /// The hyperspace portals held open by stations, and those that have collapsed ([`portal`]).
    pub portals: Vec<portal::Portal>,
}

impl World {
    /// Takes a ship and its modules out of the battle as if it had jumped.
    pub fn leave(&mut self, id: ShipId) {
        systems::depart(self, id);
    }

    /// Takes everything that is not a ship out of the battle: shots, wrecks, hazards and what
    /// was still to come of them. The clock and the ships stay.
    pub fn clear_battlefield(&mut self) {
        self.bolts.clear();
        self.missiles.clear();
        self.wrecks.clear();
        self.contacts.clear();
        self.timed_lines.clear();
        self.decoy_pulls.clear();
        self.superweapons.clear();
        self.portals.clear();
        self.hazards = Default::default();
        (self.nova_at, self.battle_over_at) = (None, None);
    }

    /// An empty world.
    pub fn new(rules: Arc<Ruleset>, shapes: Arc<Vec<Shape>>, seed: u64) -> World {
        World {
            rules,
            shapes,
            harmless: Vec::new(),
            striker: None,
            credits: Vec::new(),
            trespasses: Vec::new(),
            nova_at: None,
            battle_over_at: None,
            jump_held: None,
            jump_points: Vec::new(),
            jump_free: None,
            timed_lines: Vec::new(),
            taunt_answered: f64::NEG_INFINITY,
            decoy_pulls: Vec::new(),
            superweapons: Vec::new(),
            portals: Vec::new(),
            ships: Vec::new(),
            generations: Vec::new(),
            bolts: Vec::new(),
            missiles: Vec::new(),
            wrecks: Vec::new(),
            events: Vec::new(),
            time: 0.0,
            contacts: Vec::new(),
            hazards: Default::default(),
            wing_formation: None,
            groups: Vec::new(),
            paths: Vec::new(),
            env: Default::default(),
            fit_context: Default::default(),
            fits_made: Vec::new(),
            rng: seed.max(1),
            seed,
        }
    }

    /// Another run of the same battle: its random numbers start from `seed` (`None`: as they
    /// were).
    pub fn reseed(&mut self, seed: Option<u64>) {
        if let Some(s) = seed {
            // Neighbouring seeds must not give similar runs, so the bits are spread first
            // (the multiplier is 2^64 / the golden ratio); the generator cannot start at 0.
            self.rng = s.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15).max(1);
        }
    }

    /// True when this battle is flown under Simple physics: the player's choice
    /// ([`Ship::simple_physics`]) decides for every ship in it.
    pub fn simple_flight(&self) -> bool {
        self.ships.iter().any(|s| s.alive && s.simple_physics && s.is_player())
    }

    /// A deterministic pseudo-random number in 0..1 (xorshift64).
    pub fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A campaign battle in campaign month `month` (0 = the first): AI pilots of classes
    /// with `grade_rise` roll for their higher grade (a pilot with its own grade keeps it).
    pub fn campaign_month(&mut self, month: u32) {
        let rules = self.rules.clone();
        for k in 0..self.ships.len() {
            let Some(rise) = rules.ship(self.ships[k].class).grade_rise.filter(|r| month >= r.from_month) else {
                continue;
            };
            let roll = self.random();
            if let Pilot::Ai(st) = &mut self.ships[k].pilot {
                let own = st.pilot.and_then(|p| p.grade).is_some();
                if !own && roll < rise.chance + rise.per_month * month as f32 {
                    let p = st.pilot.unwrap_or(crate::content::behaviour::PilotStats::NONE);
                    st.pilot = Some(crate::content::behaviour::PilotStats { grade: Some(rise.grade), ..p });
                }
            }
        }
    }

    /// Fits every ship of a class with `fits:` that has not been fitted yet, for a battle
    /// fought in [`World::fit_context`] ([`crate::content::rules::FitLayer`]); the player's
    /// craft keeps its own. Runs at the start of every tick, so a battle's first ships are
    /// fitted on its first tick (after the campaign has set the context) and reinforcements
    /// when they arrive.
    ///
    /// A ship's weapons belong to its *class*, so each distinct fit becomes a copy of the
    /// class, with the same id, at the end of this battle's own rules: `Arc::make_mut`
    /// copies the shared rules the first time they change, and everything that looks a
    /// ship's class up by its index finds the fitted one.
    fn fit_ships(&mut self) {
        let level = self.rules.difficulty;
        for i in 0..self.ships.len() {
            if self.ships[i].fitted {
                continue;
            }
            self.ships[i].fitted = true;
            let class = self.ships[i].class;
            let own = self.ships[i].is_player();
            if !self.ships[i].alive || own || self.rules.ship(class).fits.is_empty() {
                continue;
            }
            let rating = self.fit_context.rating(&self.rules.faction(self.ships[i].faction).id).unwrap_or(0.0);
            let fits = self.rules.ship(class).fits.iter();
            let odds: Vec<f32> = fits.map(|l| l.odds(&self.fit_context, level, rating)).collect();
            // Only an uncertain layer draws a number.
            let applied: Vec<usize> =
                (0..odds.len()).filter(|&k| odds[k] >= 1.0 || (odds[k] > 0.0 && self.random() < odds[k])).collect();
            if applied.is_empty() {
                continue;
            }
            let fitted = match self.fits_made.iter().find(|(c, a, _)| *c == class && *a == applied) {
                Some((_, _, f)) => *f,
                None => {
                    let mut c = self.rules.ship(class).clone();
                    for &k in &applied {
                        let layer = c.fits[k].clone();
                        c.fit(&layer);
                    }
                    let shape = self.shapes[class.0 as usize].clone();
                    Arc::make_mut(&mut self.shapes).push(shape);
                    let rules = Arc::make_mut(&mut self.rules);
                    rules.ships.push(c);
                    let f = ShipClassId((rules.ships.len() - 1) as u16);
                    self.fits_made.push((class, applied, f));
                    f
                }
            };
            let rules = self.rules.clone();
            let c = rules.ship(fitted);
            let s = &mut self.ships[i];
            s.class = fitted;
            s.beam_cooldown = vec![0.0; c.beams.len()];
            s.beam_hp = beam_points(&rules, c);
            s.next_mount = 0;
            s.missiles = c.missiles.clone();
            s.rack_hp = rack_points(&rules, c, &s.missiles);
            s.selected_rack = 0;
            // Equipment the mission had already wrecked (`destroyed_systems`) stays wrecked.
            let old = std::mem::take(&mut s.systems);
            s.systems = c.systems.iter().map(|&k| SystemState::fitted(k, &rules, c)).collect();
            for new in &mut s.systems {
                if let Some(o) = old.iter().find(|o| o.id == new.id && o.destroyed) {
                    *new = *o;
                }
            }
            fill_protection(s, &rules);
        }
    }

    /// Adds a ship of `class` and returns its handle. Reuses the slot of a dead short-lived
    /// ship (a missile's double, `expires`) if there is one: those come and go by the dozen.
    pub fn spawn(
        &mut self,
        class: ShipClassId,
        faction: FactionId,
        name: &str,
        position: Vec3,
        rotation: Quat,
        pilot: Pilot,
    ) -> ShipId {
        // Every AI pilot gets its own random sequence (from the world generator and how many
        // ships came before), so pilots of one flight do not all decide alike.
        let mut pilot = pilot;
        if let Pilot::Ai(state) = &mut pilot {
            let salt = (self.ships.len() as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            state.rng = (state.rng ^ salt ^ self.rng.wrapping_mul(0xBF58_476D_1CE4_E5B9)) | 1;
        }
        let c = self.rules.ship(class);
        let systems = c.systems.iter().map(|&sid| SystemState::fitted(sid, &self.rules, c)).collect();
        let p = &self.rules.power;
        // The original starts a pilot's guns unlinked (0x4d0f7f); the AI sets its own.
        let link_mode = match self.rules.flight.link_modes {
            crate::content::rules::LinkModes::Original if matches!(pilot, Pilot::External) => LinkMode::Unlinked,
            _ => LinkMode::Linked,
        };
        let ship = Ship {
            class,
            faction,
            name: name.to_string(),
            position,
            rotation,
            velocity: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            tumble: 0.0,
            numb: 0.0,
            numb_fades: 0.0,
            simple_physics: false,
            fall: 0.0,
            fall_applied: 0.0,
            adrift: false,
            drift_fades: false,
            bumped: (-1e9, 0.0),
            shield_hold: 0.0,
            scenery: false,
            voice: {
                // Several voices: one after the other, so a flight does not sound like one pilot.
                let list = &self.rules.ship(class).voices;
                let v = (!list.is_empty()).then(|| &list[self.ships.len() % list.len()]);
                v.and_then(|v| self.rules.voices.iter().position(|s| s.id == *v)).map(|i| i as u16)
            },
            // The original's power block starts at half throttle (`flight.start_throttle`).
            throttle: self.rules.flight.start_throttle,
            reverse: false,
            afterburning: false,
            braking: false,
            speed_hold: None,
            hull: c.hull,
            armor: 0.0,
            armor_aft: 0.0,
            shield_fore: 0.0,
            shield_aft: 0.0,
            gunnery: [0; 4],
            shield_max: 0.0,
            armor_max: 0.0,
            pool_powered: true,
            drive_factor: 0.0,
            mass: c.mass,
            engine_power: 1.0,
            speed_factor: 1.0,
            accel_factor: 1.0,
            energy: c.energy,
            controls: Controls::default(),
            pilot,
            target: None,
            link_mode,
            disabling: None,
            beam_cooldown: vec![0.0; c.beams.len()],
            next_mount: 0,
            beam_hp: beam_points(&self.rules, c),
            missiles: c.missiles.clone(),
            hard_hp: c.hard_points.iter().map(|h| h.hit_points).collect(),
            rack_hp: rack_points(&self.rules, c, &c.missiles),
            selected_rack: 0,
            missile_cooldown: 0.0,
            lock: Lock::default(),
            since_hit: 999.0,
            alive: true,
            power: Power { beam: p.start_beam, shield: p.start_shield, balance: ShieldBalance::Equal },
            systems,
            repairing: None,
            repair_slow: 1.0,
            towing: None,
            hold: None,
            hyperspace: None,
            disabled: false,
            broken_down: false,
            ray_struck: false,
            stays_disabled: false,
            tugs_needed: 0,
            unpowered: false,
            powers: None,
            yielded: false,
            burnt_out: false,
            hull_floor: 0.0,
            shield_floor: 0.0,
            recovers_in: None,
            wanted_whole: false,
            times_disabled: 0,
            fleeing: false,
            stands: false,
            tow_tried: false,
            spared: false,
            pilot_health: None,
            mind: None,
            departed: false,
            expires: None,
            skip_modules: false,
            marked: None,
            pd_cooldown: 0.0,
            look_state: None,
            mount: None,
            protected_by: None,
            priority: false,
            dodge_push: Vec3::ZERO,
            dodge_fade: 0.0,
            since_dodge: 999.0,
            fitted: false,
        };
        let mut ship = ship;
        fill_protection(&mut ship, &self.rules);
        // An AI drive factor is rolled per ship (only when the class has one, so worlds
        // without `flight.drive` draw the same random numbers as before).
        if let (Some(d), Some(s)) = (&self.rules.flight.drive, c.ai_speed) {
            let range = d.ai_speed_range;
            let level = self.rules.difficulty;
            ship.drive_factor = s.pick(level, self.random(), range);
        }
        // `damage.pilot_injury`: the pilot's record gives the health, else it is rolled as
        // the original's generator does (rank from a 1–100 roll, then the health).
        // Only crewed classes have a pilot (`crewed:`): a station has none to kill (#146).
        let crewed = self.rules.ship(class).crewed;
        if let Some(inj) = self.rules.damage.pilot_injury.clone().filter(|_| crewed) {
            let given = match &ship.pilot {
                Pilot::Ai(a) => a.pilot.and_then(|p| p.health),
                Pilot::External => None,
            };
            ship.pilot_health = Some(match given {
                Some(h) => h,
                None => {
                    let rank = inj.health.rank(self.random());
                    inj.health.health(rank, self.random(), self.random())
                }
            });
        }
        let index = match self.ships.iter().position(|s| !s.alive && s.expires.is_some()) {
            Some(i) => {
                self.generations[i] += 1;
                self.ships[i] = ship;
                i
            }
            None => {
                self.ships.push(ship);
                self.generations.push(0);
                self.ships.len() - 1
            }
        };
        // Over a ground: an installation sits on the terrain, whatever height it was
        // placed at; a craft placed below 300 m above it (a role placed "from" something
        // on the ground) is lifted to 300 m, so it does not start inside a hill.
        let p = self.ships[index].position;
        if let Some(h) = self.ground_height(p.x, p.z) {
            let kind = self.rules.ship(class).kind;
            if kind == crate::content::rules::ShipKind::Ground {
                self.ships[index].position.y = h + self.shapes[class.0 as usize].radius * 0.25;
            } else if !kind.is_static() && p.y < h + 300.0 {
                self.ships[index].position.y = h + 300.0;
            } else if kind.is_static() {
                // A station or other static object floats clear of the ground under it.
                let r = self.shapes[class.0 as usize].radius;
                if p.y < h + r {
                    self.ships[index].position.y = h + r;
                }
            }
        }
        ShipId { index: index as u32, generation: self.generations[index] }
    }

    /// Mounts the class's modules on station `hub` at its attachment points or given
    /// positions (and their modules on them, and so on); a module with a `chance` below 1
    /// is there only if a roll on the world's generator says so. Returns an error for a
    /// slot the model does not have.
    pub fn spawn_modules(&mut self, hub: ShipId, depth: usize) -> Result<(), String> {
        let Some(h) = self.get(hub) else { return Ok(()) };
        let (class, faction, name) = (h.class, h.faction, h.name.clone());
        let modules = self.rules.ship(class).modules.clone();
        self.mount_modules(hub, (faction, &name), modules, depth)
    }

    /// Mounts a list of modules on `hub`, whose side and name are `of`.
    fn mount_modules(
        &mut self,
        hub: ShipId,
        of: (FactionId, &str),
        modules: Vec<crate::content::rules::ModuleSlot>,
        depth: usize,
    ) -> Result<(), String> {
        let (faction, name) = of;
        let Some(class) = self.get(hub).map(|h| h.class) else { return Ok(()) };
        for (k, m) in modules.into_iter().enumerate() {
            // Only an uncertain module draws a number, so stations without chances keep
            // the generator's sequence (and so every seeded battle) as it was.
            if m.chance < 1.0 && self.random() >= m.chance {
                continue;
            }
            let module = m.class;
            let (at, facing) = match m.at {
                Some(p) => (Vec3::from(p), Vec3::from(m.facing)),
                None => {
                    let mounts = &self.shapes[class.0 as usize].mounts;
                    let slot = &m.slot;
                    let found = match slot.parse::<usize>() {
                        Ok(i) => mounts.get(i),
                        Err(_) => mounts.iter().find(|(n, _, _)| n.as_deref() == Some(slot.as_str())),
                    };
                    let Some((_, at, facing)) = found.cloned() else {
                        return Err(format!("{name}: the model has no attachment point '{slot}'"));
                    };
                    (at, facing)
                }
            };
            let local = Quat::from_rotation_arc(Vec3::NEG_Z, facing.normalize_or(Vec3::NEG_Z));
            let behaviour =
                if self.rules.ship(module).behaviour.is_some() { ai::Behaviour::Enemy } else { ai::Behaviour::Idle };
            let h = self.get(hub).expect("checked above");
            let (pos, rot) = (h.position + h.rotation * at, h.rotation * local);
            let id = self.spawn(
                module,
                faction,
                &format!("{name}.{k}"),
                pos,
                rot,
                Pilot::Ai(ai::AiState::new(behaviour, None, Vec3::ZERO)),
            );
            if let Some(m) = self.get_mut(id) {
                m.mount = Some((hub, at, local));
            }
            if depth < 4 {
                self.spawn_modules(id, depth + 1)?;
            }
        }
        Ok(())
    }

    /// Lays the class's `minefields` around `hub`: for each field that its `chance`
    /// allows, and each ring, `count` mines — mine k at the unit X vector turned by yaw
    /// 2πk/count, then by the ring's yaw, pitch and roll, times `radius`, plus `center`
    /// (the original's `0x4d12fe`, verified) — with the hub's faction. Returns how many
    /// mines were laid.
    pub fn spawn_minefields(&mut self, hub: ShipId) -> usize {
        let Some(h) = self.get(hub) else { return 0 };
        let (class, faction, name, pos, rot) = (h.class, h.faction, h.name.clone(), h.position, h.rotation);
        let fields = self.rules.ship(class).minefields.clone();
        let mut laid = 0;
        for f in fields {
            if f.count == 0 || f.rings.is_empty() || (f.chance < 1.0 && self.random() >= f.chance) {
                continue;
            }
            for ring in &f.rings {
                let turn = euler(Vec3::from(*ring));
                for k in 0..f.count {
                    // Mine k: the unit X vector yawed by 2πk/count, then turned by the ring.
                    let angle = std::f32::consts::TAU * k as f32 / f.count as f32;
                    let local = Vec3::from(f.center) + turn * (Quat::from_rotation_y(angle) * Vec3::X) * f.radius;
                    let idle = Pilot::Ai(ai::AiState::new(ai::Behaviour::Enemy, None, Vec3::ZERO));
                    self.spawn(f.mine, faction, &format!("{name}.mine{laid}"), pos + rot * local, rot, idle);
                    laid += 1;
                }
            }
        }
        laid
    }

    /// Keeps modules on their hubs, destroys the modules of destroyed hubs, and matches
    /// each station's shields to its standing shield generators ([`stations`]).
    fn update_modules(&mut self) {
        for i in 0..self.ships.len() {
            let Some((hub, at, local)) = self.ships[i].mount.filter(|_| self.ships[i].alive) else { continue };
            match self.get(hub).map(|h| (h.position, h.rotation, h.velocity)) {
                Some((p, r, v)) => {
                    let s = &mut self.ships[i];
                    s.position = p + r * at;
                    s.rotation = r * local;
                    // (Who aims at it has to lead it as much as its ship.)
                    s.velocity = v;
                }
                None => {
                    let id = self.id_of(i);
                    let pos = self.ships[i].position;
                    self.ships[i].alive = false;
                    let radius = self.shapes[self.ships[i].class.0 as usize].radius;
                    self.events.push(SimEvent::Destroyed { ship: id, position: pos, radius });
                    combat::forget_ship(self, id);
                }
            }
        }
        // Wrecks of modules go with their hub.
        let alive: Vec<ShipId> = self.wrecks.iter().map(|w| w.hub).filter(|h| self.get(*h).is_some()).collect();
        self.wrecks.retain(|w| alive.contains(&w.hub));
        // Shield generators: a station's banks or pool follow its standing generators.
        stations::update_shields(self);
    }

    /// Resolves a handle to a live ship.
    /// Whether `id`'s slot still holds the ship it was issued for (alive or not): the
    /// slot has not been reused for a newer ship.
    pub fn same_slot(&self, id: ShipId) -> bool {
        self.generations.get(id.index as usize) == Some(&id.generation)
    }

    /// The live ship `id`; `None` once it is destroyed or gone.
    pub fn get(&self, id: ShipId) -> Option<&Ship> {
        let i = id.index as usize;
        (self.generations.get(i) == Some(&id.generation)).then(|| &self.ships[i]).filter(|s| s.alive)
    }

    /// Where somebody at `from` aims at ship `id`: at its middle, or for a hollow one
    /// (`aim_ring:`) at the nearest point of its rim. `None` once it is gone.
    pub fn mark(&self, id: ShipId, from: Vec3) -> Option<Vec3> {
        let s = self.get(id)?;
        let ring = self.rules.ship(s.class).aim_ring;
        if ring <= 0.0 {
            return Some(s.position);
        }
        let here = s.rotation.inverse() * (from - s.position);
        let out = Vec2::new(here.x, here.y).normalize_or(Vec2::Y) * ring;
        Some(s.position + s.rotation * out.extend(0.0))
    }

    /// Mutable version of [`World::get`].
    pub fn get_mut(&mut self, id: ShipId) -> Option<&mut Ship> {
        let i = id.index as usize;
        if self.generations.get(i) == Some(&id.generation) && self.ships[i].alive {
            Some(&mut self.ships[i])
        } else {
            None
        }
    }

    /// The handle of the ship in slot `index` (whether alive or not).
    pub fn id_of(&self, index: usize) -> ShipId {
        ShipId { index: index as u32, generation: self.generations[index] }
    }

    /// Handles of all live ships.
    pub fn live_ids(&self) -> Vec<ShipId> {
        (0..self.ships.len()).filter(|&i| self.ships[i].alive).map(|i| self.id_of(i)).collect()
    }

    /// Advances the world by one tick. Order matters and is documented on the site:
    /// AI decides → power and equipment switches → flight moves ships → weapons fire →
    /// projectiles move and hit → collisions → systems (recharge, repair, tractor,
    /// countermeasures, hyperdrive) → bookkeeping.
    pub fn step(&mut self) {
        self.events.clear();
        self.fit_ships();
        ai::think(self);
        ai::dodge(self);
        tactics::finish_crippled(self);
        systems::handle_requests(self);
        // Cloning an `Arc` only bumps a reference count — no data is copied. Holding our
        // own handle to the rules lets us borrow a ship class while also mutably
        // borrowing `self.ships`, which the borrow checker would otherwise refuse
        // (both borrows would go through `self`).
        let rules = self.rules.clone();
        // Match speed needs the *target's* speed, which the per-ship flight step cannot
        // see, so it is resolved here first: it sets a speed hold that the flight
        // computer then flies (newtonian) or the throttle (assisted).
        for i in 0..self.ships.len() {
            if !(self.ships[i].alive && self.ships[i].controls.match_speed) {
                continue;
            }
            let target_speed = self.ships[i].target.and_then(|t| self.get(t)).map(|t| t.forward_speed());
            let max = rules.ship(self.ships[i].class).max_speed;
            if let (Some(speed), true) = (target_speed, max > 0.0) {
                let s = &mut self.ships[i];
                s.speed_hold = Some(speed.clamp(0.0, max));
                s.throttle = (speed / max).clamp(0.0, 1.0);
            }
        }
        let ids: Vec<ShipId> = self.live_ids();
        let fades = self.simple_flight() && self.env.physics != crate::content::environment::Physics::Atmosphere;
        for id in ids {
            let ship = &mut self.ships[id.index as usize];
            ship.adrift = ship.disabled && rules.flight.disabled.is_some();
            ship.drift_fades = fades;
            env::air(ship, rules.ship(ship.class), &self.env, TICK);
            flight::update_drive(ship, &rules);
            flight::update_engines(ship, &rules);
            flight::step(ship, rules.ship(ship.class), &rules.flight, TICK);
            // The arena edge: ships are halted against it (an environment may set it).
            let arena = self.env.arena.unwrap_or(rules.flight.arena_radius);
            let was_inside = (ship.position - ship.velocity * TICK).length() <= arena;
            if flight::hold_in_arena(ship, arena) && was_inside {
                self.events.push(SimEvent::Message { ship: id, text: "ARENA BOUNDARY".into() });
            }
        }
        env::ground_and_ceiling(self);
        hazards::step(self, TICK);
        combat::step(self, TICK);
        combat::ship_collisions(self);
        superweapon::step(self, TICK);
        systems::step(self, TICK);
        // A destroyed module with a "destroyed" look stays on its station as a wreck.
        for e in &self.events {
            if let SimEvent::Destroyed { ship, .. } = e {
                let s = &self.ships[ship.index as usize];
                let has_wreck = self
                    .rules
                    .model_set(self.rules.ship(s.class).model_set)
                    .states
                    .iter()
                    .any(|(n, _)| n == "destroyed");
                if let (Some((hub, at, local)), true) = (s.mount, has_wreck) {
                    self.wrecks.push(Wreck { class: s.class, hub, offset: at, rotation: local });
                }
            }
        }
        docking::step(self);
        self.update_modules();
        portal::step(self);
        // Radio lines whose time has come (a Nova bomb's warnings).
        if !self.timed_lines.is_empty() {
            let now = self.time;
            let (due, later): (Vec<_>, Vec<_>) =
                std::mem::take(&mut self.timed_lines).into_iter().partition(|l| l.at <= now);
            self.timed_lines = later;
            for radio::TimedLine { ship, line, text, wingmen, .. } in due {
                if let Some(line) = line {
                    self.events.push(SimEvent::RadioLine { ship, line, wingmen });
                }
                if !text.is_empty() {
                    self.events.push(SimEvent::Radio { ship, text, wingmen });
                }
            }
        }
        // Decoys that have run their time vanish in a puff.
        for i in 0..self.ships.len() {
            let Some(left) = self.ships[i].expires.filter(|_| self.ships[i].alive) else { continue };
            if left > TICK {
                self.ships[i].expires = Some(left - TICK);
            } else {
                let id = self.id_of(i);
                let s = &mut self.ships[i];
                s.alive = false;
                let position = s.position;
                self.events.push(SimEvent::Destroyed { ship: id, position, radius: 2.0 });
                combat::forget_ship(self, id);
            }
        }
        // Edge-triggered controls only act once.
        for s in &mut self.ships {
            s.controls.fire_missile = false;
            s.controls.cycle_link = false;
            s.controls.cycle_beam = false;
            s.controls.cycle_missile = false;
            s.controls.toggle_reverse = false;
            s.controls.match_speed = false;
            s.controls.throttle_set = None;
            s.controls.throttle_delta = 0.0;
            s.controls.requests = Requests::default();
            s.since_hit += TICK;
            s.since_dodge += TICK;
        }
        self.time += TICK as f64;
    }

    /// Spawns one placed object (a scenario object, or a mission role member): its
    /// class, faction, pilot, modules, starting damage and speed. `player` is the
    /// player's ship (whose faction a protected object belongs to). Leaders are resolved
    /// by the caller.
    pub fn spawn_placement(
        &mut self,
        p: &crate::content::scenario::Placement,
        player: ShipId,
    ) -> Result<ShipId, String> {
        let rules = self.rules.clone();
        let class = rules.ship_id(&p.class).ok_or(format!("object {}: unknown class '{}'", p.name, p.class))?;
        let faction = match &p.faction {
            Some(f) => rules.faction_id(f).ok_or(format!("object {}: unknown faction '{f}'", p.name))?,
            None => rules.ship(class).faction,
        };
        let rot = euler(p.rotation);
        let pilot = match p.ai {
            AiRole::Player | AiRole::Idle => Pilot::Ai(ai::AiState::new(ai::Behaviour::Idle, None, Vec3::ZERO)),
            AiRole::Wingman => Pilot::Ai(ai::AiState::new(ai::Behaviour::Wingman, None, p.offset)),
            AiRole::Enemy => Pilot::Ai(ai::AiState::new(ai::Behaviour::Enemy, None, Vec3::ZERO)),
            AiRole::Target => Pilot::Ai(ai::AiState::new(ai::Behaviour::Target, None, Vec3::ZERO)),
        };
        let mut pilot = pilot;
        if let (Some(b), Pilot::Ai(state)) = (&p.behaviour, &mut pilot) {
            state.def = Some(rules.behaviour_id(b).ok_or(format!("object {}: unknown behaviour '{b}'", p.name))?);
        }
        // Without a behaviour of its own, a pilot of a class with `personalities:` draws one.
        let drawn = rules.ship(class).personalities.as_slice();
        if p.behaviour.is_none() && p.ai == AiRole::Enemy && !drawn.is_empty() {
            let roll = self.random();
            if let Pilot::Ai(state) = &mut pilot {
                state.def = crate::content::scenario::pick(drawn, roll).copied();
            }
        }
        if let Pilot::Ai(state) = &mut pilot {
            state.pilot = p.pilot;
            // The order wingmen start with is the campaign's to say.
            state.order = rules.flight.wing_order.into();
        }
        // Checked before anything enters: an error must not leave half a placement behind.
        for name in &p.destroyed_systems {
            let kind = crate::content::equipment::SystemKind::parse(name);
            let has = |k: &SystemId| Some(*k) == rules.system_id(name) || Some(rules.system(*k).kind) == kind;
            if !rules.ship(class).systems.iter().any(has) {
                return Err(format!("object {}: has no system '{name}'", p.name));
            }
        }
        let id = self.spawn(class, faction, &p.name, p.position, rot, pilot);
        // A station shown in a state (under construction) has no modules yet.
        if p.state.is_none() {
            match &p.modules {
                Some(own) => {
                    let mut mounts = Vec::new();
                    for (slot, m) in own {
                        let class = rules.ship_id(m).ok_or(format!("object {}: unknown class '{m}'", p.name))?;
                        mounts.push(crate::content::rules::ModuleSlot::on(slot, class));
                    }
                    self.mount_modules(id, (faction, &p.name), mounts, 0)
                }
                None => self.spawn_modules(id, 0),
            }
            .map_err(|e| format!("object {e}"))?;
            self.spawn_minefields(id);
            portal::open(self, id);
        }
        if p.protect {
            let mine = self.get(player).map(|s| s.faction);
            self.get_mut(id).expect("just spawned").protected_by = mine;
        }
        self.get_mut(id).expect("just spawned").priority = p.priority;
        self.get_mut(id).expect("just spawned").look_state = p.state.clone();
        for name in &p.destroyed_systems {
            let kind = crate::content::equipment::SystemKind::parse(name);
            let sid = rules.system_id(name);
            let s = self.get_mut(id).expect("just spawned");
            for x in s.systems.iter_mut().filter(|x| Some(x.kind) == kind || Some(x.id) == sid) {
                x.set_hp(0.0);
                x.destroyed = true;
            }
        }
        if let Some(s) = self.get_mut(id) {
            s.velocity = s.forward() * p.speed;
            let max = rules.ship(class).max_speed;
            s.throttle = if max > 0.0 { (p.speed / max).clamp(0.0, 1.0) } else { 0.0 };
            s.hull *= p.hull;
            s.disabled = s.efficiency(SystemKind::Engines) <= 0.0 && s.efficiency(SystemKind::Manoeuvring) <= 0.0;
            s.broken_down = s.disabled && p.broken_down;
        }
        Ok(id)
    }

    /// Builds a world from a scenario. `player_class` is the launcher's choice when the
    /// scenario says `player = choose`. Returns the world and the player's handle.
    pub fn from_scenario(
        scenario: &Scenario,
        rules: Arc<Ruleset>,
        shapes: Arc<Vec<Shape>>,
        player_class: Option<ShipClassId>,
    ) -> Result<(World, ShipId), String> {
        let mut w = World::new(rules.clone(), shapes, scenario.starfield_seed);
        // The environment first: ground installations are set down on its terrain.
        if let Some(e) = &scenario.environment {
            w.set_environment(e)?;
        }
        let pc = match (&scenario.player_class, player_class) {
            (_, Some(c)) => c,
            (Some(id), None) => rules.ship_id(id).ok_or(format!("unknown player ship '{id}'"))?,
            (None, None) => *rules.playable_ships().first().ok_or("no playable ship defined")?,
        };
        let player = w.spawn(
            pc,
            rules.ship(pc).faction,
            "player",
            scenario.player_position,
            euler(scenario.player_rotation),
            Pilot::External,
        );
        w.ships[player.index as usize].hull *= scenario.player_hull;
        let mut named: Vec<(String, ShipId)> = vec![("player".into(), player)];
        for p in &scenario.objects {
            let id = w.spawn_placement(p, player)?;
            named.push((p.name.clone(), id));
        }
        // Second pass: resolve leaders now that every object has a handle.
        for p in &scenario.objects {
            if let Some(leader) = &p.leader {
                let lid = named
                    .iter()
                    .find(|(n, _)| n == leader)
                    .map(|(_, id)| *id)
                    .ok_or(format!("object {}: unknown leader '{leader}'", p.name))?;
                let me = named
                    .iter()
                    .find(|(n, _)| n == &p.name)
                    .map(|(_, id)| *id)
                    .expect("every placement was named above");
                if let Some(Ship { pilot: Pilot::Ai(state), .. }) = w.get_mut(me) {
                    state.leader = Some(lid);
                }
            }
        }
        // Goals the same way: each names its ships, which become a group of the world.
        for (p, (_, me)) in scenario.objects.iter().zip(&named[1..]) {
            let Some(g) = &p.goal else { continue };
            let mut group = Vec::new();
            for n in &g.names {
                let found = named.iter().find(|(x, _)| x.eq_ignore_ascii_case(n));
                group.push(found.ok_or(format!("object {}: goal: no object '{n}'", p.name))?.1);
            }
            let kind = match (g.guard, g.take) {
                (true, _) => tactics::GoalKind::Guard,
                (_, true) => tactics::GoalKind::Take,
                _ => tactics::GoalKind::Attack,
            };
            let goal = tactics::Goal {
                cargo: false,
                kind,
                group: w.groups.len(),
                leash: g.leash,
                respond: g.respond,
                near_me: g.near_me,
                share: g.share,
                at_least: g.at_least,
                to: None,
            };
            w.groups.push(group);
            if let Some(Ship { pilot: Pilot::Ai(state), .. }) = w.get_mut(*me) {
                state.goal = Some(goal);
            }
        }
        w.apply_hazards(&scenario.hazards)?;
        Ok((w, player))
    }
}

/// Converts yaw/pitch/roll degrees to a rotation. Yaw turns left for positive values
/// (a right-handed rotation about +Y).
pub fn euler(deg: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YXZ, deg.x.to_radians(), deg.y.to_radians(), deg.z.to_radians())
}

#[cfg(test)]
pub(crate) mod test_support {
    //! A tiny ruleset and world for the simulation tests.
    use super::*;
    use crate::content::rules;
    use crate::formats::yaml;

    /// The test ruleset (YAML, like a pack's rules file).
    pub const RULES: &str = "\
factions: {blue: {hostile: [red]}, red: {}, grey: {}}
beams:
  laser: {damage: 30, energy_cost: 10, rate_of_fire: 2, speed: 2000, range: 2km}
missiles:
  dart: {speed: 800, duration: 5s, impact_damage: 300, proximity_damage: 100, lock_time: 1s, turn_rate: 180}
ships:
  fighter:
    model: m
    faction: blue
    playable: true
    hit_points: 100
    armor: 50
    shields: 40
    max_speed: 600
    acceleration: 300
    roll_rate: 200
    pitch_rate: 100
    yaw_rate: 100
    angular_damp: 2
    lock_speed: 1000
    energy: 500
    energy_recharge: 50
    beams: [laser, laser]
    missiles: {dart: 2}
    vct: true
  raider: {inherit: fighter, faction: red, playable: false}
  tug: {inherit: raider, systems+: [tractor], behaviour: tug}
  sneak: {inherit: raider, systems+: [cloak, ecm], behaviour: sneaky}
objects:
  base: {model: m, faction: grey, hit_points: 5000}
  outpost: {model: m, faction: grey, hit_points: 800, kind: ground}
  gun: {model: m, faction: red, hit_points: 5000, beams: [laser], turret_arc: 180, behaviour: gunner}
  mine: {model: m, faction: red, kind: mine, hit_points: 10, missiles: {dart: 1}, behaviour: mine}
  fort:
    model: m
    faction: red
    hit_points: 3000
    shields: 500
    modules: [{slot: '0', class: gun}, {slot: gen, class: generator}]
  generator: {model: m, faction: red, hit_points: 50, shield_generator: true}
behaviours:
  sharp:
    states: {go: {do: attack, fire_cone: 1, burst: 1s, pause: 0s, missiles: 0}}
    skill: {aim: 1, reaction: 0.1s}
  wild:
    states: {go: {do: attack, fire_cone: 1, burst: 1s, pause: 0s, missiles: 0}}
    skill: {aim: 0, reaction: 0.4s}
  jumpy:
    states: {engage: {do: attack}, dodge: {do: evade, duration: 2s}}
    transitions:
      - {from: engage, to: dodge, when: hit_recently(1s)}
      - {from: dodge, to: engage, when: time_in_state > 2s}
  gunner:
    states: {guns: {do: turret, range: 3km, burst: 1s, pause: 0s}}
    skill: {aim: 1, reaction: 0.1s}
  tug:
    states: {work: {do: tow, range: 5km}}
  mine:
    states: {wait: {do: mine, range: 150m}}
  sneaky:
    states: {wait: {do: idle}}
    systems: {cloak: threats(5km) > 0, ecm: missiles_incoming(3km) > 0, shields_first: hit_recently(5s)}
";

    pub fn rules() -> Arc<Ruleset> {
        let doc = yaml::parse(RULES).expect("the test rules are valid YAML");
        let src = rules::RulesSource { pack: 0, file: "test.yaml".into(), doc };
        let (r, errors) = rules::build(&[src], &|_: &str, _: &str| None);
        assert!(errors.is_empty(), "{errors:?}");
        Arc::new(r)
    }

    /// The test rules plus one more rules file (`extra`), with script files.
    pub fn rules_with(extra: &str, scripts: &crate::script::stmt::Library) -> Arc<Ruleset> {
        let base = rules::RulesSource { pack: 0, file: "test.yaml".into(), doc: yaml::parse(RULES).unwrap() };
        let more = rules::RulesSource { pack: 0, file: "extra.yaml".into(), doc: yaml::parse(extra).unwrap() };
        let (r, errors) = rules::build_with(&[base, more], scripts, &|_: &str, _: &str| None, None);
        assert!(errors.is_empty(), "{errors:?}");
        Arc::new(r)
    }

    pub fn shapes(rules: &Ruleset) -> Arc<Vec<Shape>> {
        Arc::new(rules.ships.iter().map(|_| Shape::sphere(5.0)).collect())
    }

    pub fn world() -> World {
        let r = rules();
        let s = shapes(&r);
        World::new(r, s, 42)
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    #[test]
    fn body_velocity_reads_drift_in_the_ships_own_axes() {
        let mut w = world();
        let fighter = w.rules.ship_id("fighter").unwrap();
        let me = w.spawn(fighter, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let s = w.get_mut(me).unwrap();
        s.velocity = Vec3::new(40.0, -10.0, -300.0);
        assert_eq!(s.body_velocity(), Vec3::new(40.0, -10.0, 300.0), "right 40, down 10, ahead 300");
        // Yawed 90 degrees left, the nose points along -X (world); the same world motion is
        // now mostly sideways: 300 m/s to the ship's right, 40 m/s backwards.
        s.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let v = s.body_velocity();
        assert!((v - Vec3::new(300.0, -10.0, -40.0)).length() < 1e-3, "{v:?}");
    }

    #[test]
    fn ships_are_fitted_for_the_battle_they_are_in() {
        let extra = "ships: {ace: {inherit: raider, fits: [\
            {beams: [laser]}, \
            {tech: [2, 3], shields: 90, systems: [cloak]}, \
            {topic: rays, chance: 0%, per_month: 50%, beams: [same, laser, laser]}, \
            {level: [9, 9], armor: 1}]}}";
        let r = rules_with(extra, &Default::default());
        let ace = r.ship_id("ace").unwrap();
        let fly = |cx: crate::content::rules::FitContext| {
            let mut w = World::new(r.clone(), shapes(&r), 5);
            let me = w.spawn(ace, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
            let ai = || Pilot::Ai(ai::AiState::new(ai::Behaviour::Idle, None, Vec3::ZERO));
            let a = w.spawn(ace, FactionId(1), "a", Vec3::X * 9000.0, Quat::IDENTITY, ai());
            let b = w.spawn(ace, FactionId(1), "b", Vec3::X * -9000.0, Quat::IDENTITY, ai());
            w.fit_context = cx;
            w.step();
            assert_eq!(w.get(me).unwrap().class, ace, "the player's craft keeps its own");
            assert_eq!(w.get(a).unwrap().class, w.get(b).unwrap().class, "equal fits share a class");
            let s = w.get(a).unwrap().clone();
            let c = w.rules.ship(s.class).clone();
            assert_eq!((c.id.as_str(), s.beam_hp.len()), ("ace", c.beams.len()));
            assert_eq!(w.shapes.len(), w.rules.ships.len());
            (c.beams.len(), s.shield_max, c.armor, s.system(SystemKind::Cloak).is_some())
        };
        assert_eq!(fly(Default::default()), (1, 40.0, 50.0, false), "outside a campaign: tech 1, no topics");
        let late =
            crate::content::rules::FitContext { tech: 3, month: 2, topics: vec!["rays".into()], ..Default::default() };
        assert_eq!(fly(late), (3, 90.0, 50.0, true));
    }

    #[test]
    fn generational_handles_detect_reuse() {
        let mut w = world();
        let fighter = w.rules.ship_id("fighter").unwrap();
        let blue = w.rules.faction_id("blue").unwrap();
        let a = w.spawn(fighter, blue, "a", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        assert_eq!(w.get(a).unwrap().name, "a");
        w.get_mut(a).unwrap().expires = Some(1.0); // short-lived: only such a slot is used again
        w.get_mut(a).unwrap().alive = false;
        assert!(w.get(a).is_none(), "dead ships do not resolve");
        let b = w.spawn(fighter, blue, "b", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        assert_eq!(b.index, a.index, "slot reused");
        assert!(w.get(a).is_none(), "old handle is stale");
        assert_eq!(w.get(b).unwrap().name, "b");
        assert_eq!(w.live_ids(), vec![b]);
        assert!(w.get(ShipId { index: 99, generation: 0 }).is_none());
    }

    #[test]
    fn random_is_deterministic_and_in_range() {
        let (mut a, mut b) = (world(), world());
        for _ in 0..100 {
            let x = a.random();
            assert_eq!(x, b.random());
            assert!((0.0..1.0).contains(&x));
        }
    }

    #[test]
    fn scenario_spawns_player_objects_and_leaders() {
        let r = rules();
        let s = Scenario::parse(
            "id: t\nplayer: choose\nobjects:\n  base: {class: base, position: [0, 0, -3000]}\n  \
             w1: {class: fighter, ai: wingman, leader: player}\n  bad: {class: raider, ai: enemy, speed: 300}\n  \
             t: {class: raider, ai: target, faction: grey}\n  \
             wreck: {class: raider, destroyed_systems: [engines, manoeuvring], hull: 0.5}\n",
            0,
        )
        .unwrap();
        let (w, player) = World::from_scenario(&s, r.clone(), shapes(&r), None).unwrap();
        assert_eq!(w.live_ids().len(), 6);
        let wreck = w.ships.iter().find(|s| s.name == "wreck").unwrap();
        assert!(wreck.disabled && wreck.hull == 50.0, "starts disabled at half hull");
        assert_eq!(w.get(player).unwrap().pilot, Pilot::External);
        let wing = w.ships.iter().find(|s| s.name == "w1").unwrap();
        match &wing.pilot {
            Pilot::Ai(st) => assert_eq!(st.leader, Some(player)),
            _ => panic!("wingman should have an AI pilot"),
        }
        let bad = w.ships.iter().find(|s| s.name == "bad").unwrap();
        assert!((bad.forward_speed() - 300.0).abs() < 1e-3);
        assert!((bad.throttle - 0.5).abs() < 1e-6);
        let t = w.ships.iter().find(|s| s.name == "t").unwrap();
        assert_eq!(r.faction(t.faction).id, "grey", "faction override");
    }

    #[test]
    fn scenario_errors_are_reported() {
        let r = rules();
        for text in [
            "id: t\nplayer: nope\n",
            "id: t\nobjects: {a: {class: ghost}}\n",
            "id: t\nobjects: {a: {class: fighter, faction: nobody}}\n",
            "id: t\nobjects: {a: {class: fighter, ai: wingman, leader: nobody}}\n",
            "id: t\nobjects: {a: {class: fighter, destroyed_systems: [tractor]}}\n",
            "id: t\nobjects: {a: {class: fighter, ai: enemy, behaviour: nope}}\n",
        ] {
            let s = Scenario::parse(text, 0).unwrap();
            assert!(World::from_scenario(&s, r.clone(), shapes(&r), None).is_err(), "{text}");
        }
    }

    #[test]
    fn preferences_pull_the_ai_past_a_nearer_target() {
        use crate::content::behaviour::Selector;
        let mut w = world();
        let fighter = w.rules.ship_id("fighter").unwrap();
        let (blue, red) = (w.rules.faction_id("blue").unwrap(), w.rules.faction_id("red").unwrap());
        let ai = || Pilot::Ai(ai::AiState::new(ai::Behaviour::Target, None, Vec3::ZERO));
        let me = w.spawn(fighter, red, "me", Vec3::ZERO, Quat::IDENTITY, ai());
        let wing = w.spawn(fighter, blue, "wing", Vec3::new(0.0, 0.0, -300.0), Quat::IDENTITY, ai());
        let player = w.spawn(fighter, blue, "player", Vec3::new(0.0, 0.0, -500.0), Quat::IDENTITY, Pilot::External);
        assert_eq!(targeting::preferred_hostile(&w, me, &[]).map(|t| t.0), Some(wing));
        let pick = targeting::preferred_hostile(&w, me, &[(Selector::Player, 2.0)]);
        assert_eq!(pick, Some((player, 500.0)), "500 m / 2 beats 300 m; the true distance is returned");
    }

    #[test]
    fn protected_objectives_are_not_picked_as_the_nearest_enemy() {
        let mut w = world();
        let fighter = w.rules.ship_id("fighter").unwrap();
        let (blue, red) = (w.rules.faction_id("blue").unwrap(), w.rules.faction_id("red").unwrap());
        let me = w.spawn(fighter, blue, "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let prize = w.spawn(fighter, red, "prize", Vec3::new(0.0, 0.0, -200.0), Quat::IDENTITY, Pilot::External);
        let foe = w.spawn(fighter, red, "foe", Vec3::new(0.0, 0.0, -900.0), Quat::IDENTITY, Pilot::External);
        assert_eq!(targeting::nearest_hostile(&w, me), Some(prize));
        w.get_mut(prize).unwrap().protected_by = Some(blue);
        assert_eq!(targeting::nearest_hostile(&w, me), Some(foe), "the protected prize is skipped");
        assert_eq!(targeting::preferred_hostile(&w, me, &[]).map(|t| t.0), Some(foe));
        let cycled: Vec<_> = (0..2)
            .scan(None, |cur, _| {
                *cur = targeting::cycle(&w, me, *cur, true);
                Some(*cur)
            })
            .collect();
        assert!(cycled.contains(&Some(prize)), "T still reaches it");
    }

    #[test]
    fn probes_extend_radar_and_jam_their_enemies() {
        use crate::content::rules::ProbeDef;
        let mut rules = (*rules()).clone();
        let fighter = rules.ship_id("fighter").unwrap();
        let raider = rules.ship_id("raider").unwrap();
        // In this test the "raider" class is a probe.
        rules.ships[raider.0 as usize].probe = Some(ProbeDef { sensors: 3000.0, jamming: 0.0 });
        rules.flight.radar_range = 6000.0;
        let rules = Arc::new(rules);
        let mut w = World::new(rules.clone(), shapes(&rules), 1);
        let (blue, red) = (rules.faction_id("blue").unwrap(), rules.faction_id("red").unwrap());
        let me = w.spawn(fighter, blue, "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let far = w.spawn(fighter, red, "far", Vec3::new(0.0, 0.0, -10_000.0), Quat::IDENTITY, Pilot::External);
        let seen = |w: &World| systems::on_radar(w, w.get(me).unwrap(), w.get(far).unwrap());
        assert!(!seen(&w), "beyond radar range");
        let probe = w.spawn(raider, blue, "probe", Vec3::new(0.0, 0.0, -8000.0), Quat::IDENTITY, Pilot::External);
        assert!(seen(&w), "inside our probe's sensor range");
        w.get_mut(probe).unwrap().alive = false;
        assert!(!seen(&w), "gone with the probe");
        // A hostile jamming probe halves our radar range: 4 km away is no longer seen.
        let mut r2 = (*rules).clone();
        r2.ships[raider.0 as usize].probe = Some(ProbeDef { sensors: 0.0, jamming: 1000.0 });
        w.rules = Arc::new(r2);
        w.get_mut(far).unwrap().position = Vec3::new(0.0, 0.0, -4000.0);
        assert!(seen(&w));
        w.spawn(raider, red, "jammer", Vec3::new(0.0, 0.0, -500.0), Quat::IDENTITY, Pilot::External);
        assert!(systems::jammed(&w, w.get(me).unwrap()));
        assert!(!seen(&w), "jammed: half range");
    }

    #[test]
    fn ai_pilots_switch_cloak_ecm_and_power_by_condition() {
        let mut w = world();
        let sneak = w.rules.ship_id("sneak").unwrap();
        let fighter = w.rules.ship_id("fighter").unwrap();
        let (blue, red) = (w.rules.faction_id("blue").unwrap(), w.rules.faction_id("red").unwrap());
        let ai = Pilot::Ai(ai::AiState::new(ai::Behaviour::Enemy, None, Vec3::ZERO));
        let me = w.spawn(sneak, red, "sneak", Vec3::ZERO, Quat::IDENTITY, ai);
        // Both settings at A leave power for the cloak (the budget is shared).
        let p = &mut w.get_mut(me).unwrap().power;
        (p.beam, p.shield) = (0, 0);
        let run = |w: &mut World, secs: f32| (0..(secs / TICK) as usize).for_each(|_| w.step());
        run(&mut w, 0.5);
        assert!(!w.get(me).unwrap().is_on(SystemKind::Cloak), "no threats: no cloak");
        // A missile homing on it, fired from beyond 5 km: ECM on, no cloak yet.
        let foe = w.spawn(fighter, blue, "foe", Vec3::new(0.0, 0.0, -8000.0), Quat::IDENTITY, Pilot::External);
        w.missiles.push(Missile::new(
            MissileId(0),
            foe,
            blue,
            Some(me),
            Vec3::new(0.0, 0.0, -1000.0),
            Vec3::ZERO,
            30.0,
        ));
        run(&mut w, 0.5);
        assert!(w.get(me).unwrap().is_on(SystemKind::Ecm), "missile incoming: ECM on");
        assert!(!w.get(me).unwrap().is_on(SystemKind::Cloak));
        // The attacker closes to 2 km: cloak on.
        w.missiles.clear();
        w.get_mut(foe).unwrap().position = Vec3::new(0.0, 0.0, -2000.0);
        run(&mut w, 0.5);
        assert!(w.get(me).unwrap().is_on(SystemKind::Cloak), "a threat within 5 km: cloaked");
        // Hit: power moves to shields.
        let before = w.get(me).unwrap().power.shield;
        w.get_mut(me).unwrap().since_hit = 0.0;
        run(&mut w, 0.3);
        assert!(w.get(me).unwrap().power.shield > before, "hit: power to shields");
        // The foe leaves: cloak and ECM go off again.
        w.get_mut(foe).unwrap().alive = false;
        w.missiles.clear();
        run(&mut w, 0.5);
        let s = w.get(me).unwrap();
        assert!(!s.is_on(SystemKind::Cloak) && !s.is_on(SystemKind::Ecm));
    }

    /// A fort whose two modules are towable cargo containers, on a moving hub.
    fn cargo_fort() -> (World, ShipId) {
        let mut r = (*rules()).clone();
        for id in ["gun", "generator"] {
            let k = r.ship_id(id).unwrap().0 as usize;
            (r.ships[k].cargo, r.ships[k].towable, r.ships[k].behaviour) = (true, true, None);
        }
        let r = Arc::new(r);
        let mut shapes: Vec<Shape> = r.ships.iter().map(|_| Shape::sphere(5.0)).collect();
        let fort = r.ship_id("fort").unwrap();
        shapes[fort.0 as usize].mounts =
            vec![(None, Vec3::new(0.0, 50.0, 0.0), Vec3::Y), (Some("gen".into()), Vec3::new(30.0, 0.0, 0.0), Vec3::X)];
        let mut w = World::new(r, Arc::new(shapes), 1);
        let hub = w.spawn(fort, FactionId(1), "fort", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        w.spawn_modules(hub, 0).unwrap();
        (w, hub)
    }

    #[test]
    fn cargo_modules_count_until_torn_off_destroyed_or_jumped_away_with_the_hub() {
        let (mut w, hub) = cargo_fort();
        let role = crate::mission::RoleRun { members: vec![hub], arrived: true, ..Default::default() };
        assert_eq!(crate::mission::cargo_share(&w, &role), 1.0);
        // The hub moving does not drag on its own modules (no hub-module collisions).
        w.get_mut(hub).unwrap().velocity = Vec3::new(0.0, 0.0, -40.0);
        for _ in 0..60 {
            w.step();
        }
        assert!((w.get(hub).unwrap().velocity.length() - 40.0).abs() < 1.0, "still at 40 m/s");
        // One container torn off (by a tractor): half the cargo left.
        let pod = w.ships.iter().position(|s| s.name == "fort.0").unwrap();
        w.ships[pod].mount = None;
        assert_eq!(crate::mission::cargo_share(&w, &role), 0.5);
        // The hub jumps out: the container still aboard goes with it and still counts.
        super::systems::depart_for_test(&mut w, hub);
        let gen = w.ships.iter().find(|s| s.name == "fort.1").unwrap();
        assert!(gen.departed && !gen.alive);
        assert_eq!(crate::mission::cargo_share(&w, &role), 0.5);
    }

    #[test]
    fn a_tug_tears_a_container_off_and_prefers_a_disabled_ship() {
        let (mut w, hub) = cargo_fort();
        let tug_class = w.rules.ship_id("tug").unwrap();
        // Any faction hostile to the fort's.
        let enemy = (0..w.rules.factions.len() as u16)
            .map(FactionId)
            .find(|f| w.rules.hostile(*f, FactionId(1)))
            .expect("the test rules have a faction hostile to red");
        let tug = w.spawn(tug_class, enemy, "tug", Vec3::new(0.0, 80.0, 0.0), Quat::IDENTITY, Pilot::External);
        let pod = w.ships.iter().position(|s| s.name == "fort.0").map(|i| w.id_of(i)).unwrap();
        // The nearest prize is a container (the hub is not disabled).
        assert_eq!(ai::nearest_prize(&w, tug, 5000.0), Some(pod));
        // A disabled hub is the bigger prize, even if farther.
        w.get_mut(hub).unwrap().disabled = true;
        // (the fort is not capturable in these rules: make it so)
        std::sync::Arc::make_mut(&mut w.rules).ships[w.ships[hub.index as usize].class.0 as usize].capturable = true;
        assert_eq!(ai::nearest_prize(&w, tug, 5000.0), Some(hub));
        // Tractoring a mounted container tears it off its hub.
        let s = w.get_mut(tug).unwrap();
        s.towing = Some(pod);
        let k = s.system(crate::content::equipment::SystemKind::Tractor).unwrap().0;
        s.systems[k].on = true;
        w.step();
        assert!(w.get(pod).unwrap().mount.is_none(), "torn off");
        assert!(w.events.iter().any(|e| matches!(e, SimEvent::Message { text, .. } if text.contains("TORN AWAY"))));
    }

    #[test]
    fn station_modules_mount_follow_and_fall_with_their_hub() {
        let r = rules();
        let mut shapes: Vec<Shape> = r.ships.iter().map(|_| Shape::sphere(5.0)).collect();
        let fort = r.ship_id("fort").unwrap();
        shapes[fort.0 as usize].mounts =
            vec![(None, Vec3::new(0.0, 50.0, 0.0), Vec3::Y), (Some("gen".into()), Vec3::new(30.0, 0.0, 0.0), Vec3::X)];
        let mut w = World::new(r.clone(), Arc::new(shapes), 1);
        let hub = w.spawn(fort, FactionId(1), "fort", Vec3::new(0.0, 0.0, -500.0), Quat::IDENTITY, Pilot::External);
        w.spawn_modules(hub, 0).unwrap();
        assert_eq!(w.live_ids().len(), 3, "hub, turret and generator");
        let gun = w.ships.iter().find(|s| s.name == "fort.0").unwrap();
        assert!((gun.position - Vec3::new(0.0, 50.0, -500.0)).length() < 1e-4, "at its attachment point");
        assert!((gun.forward() - Vec3::Y).length() < 1e-4, "facing along the attachment");
        // The hub moves: modules follow.
        w.get_mut(hub).unwrap().position = Vec3::new(10.0, 0.0, -500.0);
        w.step();
        let gun = w.ships.iter().find(|s| s.name == "fort.0").unwrap();
        assert!((gun.position.x - 10.0).abs() < 1e-3);
        // The shield generator goes: the station's shields drop.
        let gen = w.live_ids().into_iter().find(|id| w.get(*id).unwrap().name == "fort.1").unwrap();
        w.get_mut(gen).unwrap().alive = false;
        w.step();
        assert_eq!(w.get(hub).unwrap().shield_fore, 0.0);
        // The hub goes: every module goes with it.
        crate::sim::combat::apply_damage(&mut w, hub, 1e9, Vec3::ZERO);
        w.step();
        assert!(w.live_ids().is_empty());
        // A missing slot is an error.
        let mut w = World::new(r.clone(), Arc::new(r.ships.iter().map(|_| Shape::sphere(5.0)).collect()), 1);
        let hub = w.spawn(fort, FactionId(1), "fort", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        assert!(w.spawn_modules(hub, 0).unwrap_err().contains("no attachment point '0'"));
    }

    #[test]
    fn ship_axes_follow_the_engine_convention() {
        let mut w = world();
        let f = w.rules.ship_id("fighter").unwrap();
        let id = w.spawn(f, FactionId(0), "x", Vec3::ZERO, euler(Vec3::new(90.0, 0.0, 0.0)), Pilot::External);
        let s = w.get(id).unwrap();
        // Yaw +90° (left) turns the nose from -Z to -X.
        assert!((s.forward() - Vec3::NEG_X).length() < 1e-5);
        assert!((s.up() - Vec3::Y).length() < 1e-5);
        assert!((s.right() - Vec3::NEG_Z).length() < 1e-5);
    }

    #[test]
    fn unconsumed_presses_carry_over_held_inputs_do_not() {
        let pending =
            Controls { throttle_delta: 0.1, fire_missile: true, fire_beams: true, pitch: 1.0, ..Default::default() };
        let now = Controls { throttle_delta: 0.1, throttle_set: Some(1.0), ..Default::default() };
        let c = now.carry_unconsumed(&pending);
        assert!((c.throttle_delta - 0.2).abs() < 1e-6, "two presses = two steps");
        assert_eq!(c.throttle_set, Some(1.0));
        assert!(c.fire_missile, "press carried");
        assert!(!c.fire_beams && c.pitch == 0.0, "held inputs take the newest value");
        let r = Controls { toggle_reverse: true, ..Default::default() };
        assert!(!r.carry_unconsumed(&r).toggle_reverse, "two toggles cancel");
    }

    #[test]
    fn match_speed_copies_the_targets_speed() {
        let mut w = world();
        let f = w.rules.ship_id("fighter").unwrap();
        let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let other = w.spawn(f, FactionId(0), "o", Vec3::new(0.0, 0.0, -500.0), Quat::IDENTITY, Pilot::External);
        w.get_mut(other).unwrap().velocity = Vec3::NEG_Z * 300.0;
        let s = w.get_mut(me).unwrap();
        s.target = Some(other);
        s.controls.match_speed = true;
        w.step();
        let s = w.get(me).unwrap();
        assert!((s.throttle - 0.5).abs() < 0.01);
        assert_eq!(s.speed_hold, Some(300.0), "the flight computer holds the target's speed");
    }

    #[test]
    fn step_advances_time_and_clears_edge_controls() {
        let mut w = world();
        let f = w.rules.ship_id("fighter").unwrap();
        let id = w.spawn(f, FactionId(0), "x", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let s = w.get_mut(id).unwrap();
        s.controls.fire_missile = true;
        s.controls.throttle_delta = 0.1;
        w.step();
        w.step();
        assert!((w.time - 2.0 * TICK as f64).abs() < 1e-9);
        let s = w.get(id).unwrap();
        assert!(!s.controls.fire_missile);
        assert!((s.throttle - 0.1).abs() < 1e-6, "one key press = one 10% step, however many ticks run");
    }
}
