//! # AI pilots
//!
//! AI ships are flown by the same flight model as the player: each tick an AI fills in
//! a [`Controls`] struct, exactly as the keyboard code does for the human. That keeps the
//! game fair (AI cannot do anything the player cannot) and means flight-model changes
//! affect everyone equally. AI pilots set their speed with [`Controls::hold_speed`] — the
//! same flight computer the player's "match speed" uses — so under newtonian physics
//! they still thrust, coast and brake within their hull's limits.
//!
//! ## Roles and behaviours
//!
//! The scenario gives each AI ship a **role**: `idle`, `target` (a practice drone),
//! `wingman` (formation and the leader's orders) or `enemy`. Enemies — and wingmen once
//! they engage — fly a **behaviour** from the rules ([`crate::content::behaviour`]): a
//! state machine of built-in manoeuvres whose transitions are conditions, checked
//! [`CHECKS_PER_SECOND`] times a second. A behaviour's **skill** sets how well the pilot
//! aims: every `reaction` seconds the pilot takes a fresh look at its target and picks a
//! new aim error of up to `(1 − aim) × 8°`, so poor pilots spray and lead where the target
//! *was* going. Fire discipline (`burst`, `pause`, `fire_cone`) stops them hosing a target
//! with every gun at once.
//!
//! | Manoeuvre | What it does |
//! |---|---|
//! | `idle` | nothing |
//! | `circle` | a slow circle; never shoots |
//! | `patrol` | circles its spawn point at `range` |
//! | `attack` | pursuit with lead, aim error, bursts, missiles, break-offs |
//! | `evade` | weaves for `duration` seconds |
//! | `retreat` | runs from the nearest threat; `jump: yes` starts the hyperdrive |
//! | `turret` | stays put; guns that can swivel (`TurretArc`) track targets in `range` |
//! | `tow` | finds a disabled enemy, tractors it and jumps out with it |
//! | `mine` | waits; detonates when a hostile comes within `range` |
//!
//! ## The original's pilots
//!
//! A campaign can opt into the original X-COM: Interceptor's AI rules, all data: a pilot
//! **record** ([`PilotStats`]: Accuracy, Intelligence, … and a grade) read by
//! `skill: {accuracy: pilot, fire_mode: pilot}`; the original's **steering law**
//! ([`steer_original`]); its own **missile lock** (`lock_cone`); and **grades**
//! (`flight.pilot_grades`) that set the obstacle look-ahead ([`avoid_ahead`]) and the
//! long-range sprint. Under `flight.drive`, speeds are m/s against [`top_speed`].
//!
//! A `do: script` state flies its `fly:` manoeuvre and, every `every` seconds, runs its
//! Tier 2 script in the object context ([`ObjectHost`]): the script reads the same
//! queries (plus the pilot's object variables, `var(name)`) and may switch state
//! (`goto`), set a variable (`set_var`) or say something on the radio (`message`).
//! Variables live in [`AiState::vars`], a fixed array, so they cost nothing to copy.
//!
//! ## Two-phase update
//!
//! [`think`] first *reads* the whole world to compute every AI's decision into a list,
//! and only then *writes* the results. Reading and writing in one pass would need a
//! mutable borrow of one ship while reading the others, which Rust forbids — and it
//! would also make the result depend on the order ships are processed.

use super::{targeting, Controls, Pilot, Ship, ShipId, SimEvent, World, TICK};
use crate::content::behaviour::{
    BehaviourDef, BehaviourId, Close, Manoeuvre, Params, PilotStats, Skill, StateScript, Steer, TurretAim,
};
use crate::content::equipment::SystemKind;
use crate::content::rules::GunUse;
use crate::script::action::Action;
use crate::script::object::MAX_VARS;
use crate::script::stmt::Host;
use crate::script::{object::id, Context, Value};
use glam::{Vec2, Vec3};
use std::cell::Cell;

/// The role a scenario gives an AI ship.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Behaviour {
    Idle,
    Target,
    Wingman,
    Enemy,
}

/// An order a leader gives its wingmen (the original's wingman menu).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WingOrder {
    /// Hold formation and shoot at nobody.
    Formation,
    /// Leave the leader's present target alone and fight the others (the original's "ignore
    /// my target"). It becomes [`WingOrder::FireAtWill`] with [`AiState::ignoring`] set.
    Ignore,
    /// Attack the leader's current target.
    AttackMyTarget,
    /// Engage hostiles near the leader ([`super::wing::pick`]).
    FireAtWill,
    /// Break formation and jink unpredictably near the leader for [`EVASIVE_TIME`]
    /// seconds, then form up again.
    Evasive,
    /// Attack whoever has the leader as its target ("cover me").
    Cover,
    /// Leave the battle: run from the nearest hostile and jump to hyperspace.
    Retreat,
    /// Take the leader's target in the tractor beam and hold it.
    Tractor,
}

/// The pack's standing order as an order of the simulation. (Rust: with `From` implemented,
/// `.into()` converts wherever the target type is known.)
impl From<crate::content::rules::WingStart> for WingOrder {
    fn from(s: crate::content::rules::WingStart) -> Self {
        use crate::content::rules::WingStart as W;
        match s {
            W::Formation => WingOrder::Formation,
            W::FireAtWill => WingOrder::FireAtWill,
            W::Cover => WingOrder::Cover,
            W::AttackMyTarget => WingOrder::AttackMyTarget,
        }
    }
}

/// How often behaviour transitions are checked.
pub const CHECKS_PER_SECOND: f32 = 4.0;
/// Per-ship AI memory.
#[derive(Debug, Clone, PartialEq)]
pub struct AiState {
    pub behaviour: Behaviour,
    /// The behaviour definition (`None` = the class's, else the built-in fallback).
    pub def: Option<BehaviourId>,
    pub leader: Option<ShipId>,
    /// Formation slot relative to the leader, in the leader's frame.
    pub offset: Vec3,
    pub order: WingOrder,
    /// Wingmen: the hostile to leave alone ("ignore my target").
    pub ignoring: Option<ShipId>,
    /// Wingmen: a helpless ship the leader has ordered destroyed all the same.
    pub cleared: Option<ShipId>,
    /// Wingmen: the one beam mount to fight with (a disabling beam, [`super::wing::plan`]).
    pub gun: Option<usize>,
    /// Seconds the current order has been in force.
    pub order_time: f32,
    /// Current state index in the behaviour, and seconds spent in it.
    pub state: usize,
    pub state_time: f32,
    /// Seconds until the next transition check.
    pub check_clock: f32,
    /// Seconds left in a break-off manoeuvre.
    pub break_timer: f32,
    /// Seconds until the next missile may be considered.
    pub missile_timer: f32,
    /// Seconds until the pilot next thinks about which beam to use (`skill.choose_guns`).
    pub gun_clock: f32,
    /// Fire-discipline clock (bursts and pauses).
    pub burst_clock: f32,
    /// Seconds until the pilot's next look at the target.
    pub reaction_clock: f32,
    /// What the pilot last saw: the target's position and velocity, and when.
    pub seen: Option<(ShipId, Vec3, Vec3, f64)>,
    /// Current aim error, radians (right, up).
    pub aim_error: Vec2,
    /// Where the ship started (patrols circle it).
    pub home: Option<Vec3>,
    /// This pilot's own random-number state, so decisions stay deterministic without
    /// touching the world's generator during the read-only phase.
    pub rng: u64,
    /// System switches decided at the last check, handed over on the next tick.
    pub pending: super::Requests,
    /// Tow: where the prize was grabbed (the tug jumps once it has hauled it far enough).
    pub anchor: Option<Vec3>,
    /// Object variables (the behaviour's `vars:`, by slot), kept by scripts.
    pub vars: [f32; MAX_VARS],
    /// Seconds until a scripted state's script runs again (0: on the next tick).
    pub script_clock: f32,
    /// A script of this pilot has run out of budget and been reported (once is enough).
    pub script_warned: bool,
    /// The pilot's record (`None`: no record; the original then uses 50 everywhere).
    pub pilot: Option<PilotStats>,
    /// The pilot's own missile lock (`lock_cone`): when the aim came within the cone.
    pub lock_start: Option<f64>,
    /// The share of its chances to fire a missile that this pilot takes (1: all of them).
    pub missile_use: f32,
    /// When this pilot last fired a missile (world time; −∞ = never).
    pub last_missile: f64,
    /// Turrets: the accuracy (0..1) this turret rolled when it first fired.
    pub turret_accuracy: Option<f32>,
    /// Turrets with an `interval`: the world time of the next allowed shot.
    pub next_shot: f64,
    /// When this pilot last rolled to retreat because it was disarmed (−∞ = never).
    pub last_retreat_roll: f64,
    /// This pilot has had its one roll to retreat from a Nova bomb.
    pub nova_rolled: bool,
    /// When the current break-off began (world time).
    pub break_started: f64,
    /// A radio call decided this tick (`break_call`), for `think` to send.
    pub call: Option<crate::content::behaviour::RadioCall>,
    /// A psi attack at work on this pilot ([`super::psi`]).
    pub spell: Option<super::psi::Spell>,
    /// What the pilot was sent to do ([`super::tactics`]); `None`: fight whoever is near.
    pub goal: Option<super::tactics::Goal>,
    /// The mission's path it flies (`path:`): an index into [`World::paths`], and the point it
    /// is making for.
    pub path: Option<u32>,
    pub path_at: u32,
    /// `patrol` and `circle` go round this instead of the place the pilot started from, at
    /// `radius` metres if that is given.
    pub around: Option<Vec3>,
    pub radius: Option<f32>,
    /// The flight it arrived with (a group of the world), and whether it has left the
    /// formation to fight.
    pub flight: Option<usize>,
    pub loose: bool,
    /// Seconds until it next looks whether its target has too many attackers.
    pub retarget_clock: f32,
    /// A crippled mate this pilot is to destroy ([`super::tactics::finish_crippled`]).
    pub finish: Option<ShipId>,
    /// This craft is crippled, and whether a mate finishes it has been decided.
    pub given_up: bool,
    /// Its part in stopping a bomb in flight ([`super::tactics::intercept`]).
    pub bomb: Option<super::tactics::BombDuty>,
    /// The ship whose modules it is shooting off (`tactics.modules_first`); its target is
    /// then one of them.
    pub stripping: Option<ShipId>,
    /// `do: dock`: the ship it comes alongside (not avoided), how long it has been there, and
    /// whether its stay is over.
    pub docking: Option<ShipId>,
    pub alongside: f32,
    /// How long it will stay there, once drawn (`duration: [3min, 5min]`).
    pub stay: Option<f32>,
    pub docked: bool,
    /// Stays that are over (`stops:`).
    pub stops: u32,
    /// `do: travel`: the jump point it makes for.
    pub exit: Option<Vec3>,
    /// `do: hangar`: the group of the world its own ship is in, and whether it has got there.
    pub port: Option<usize>,
    pub housed: bool,
    /// It brings home what its mission points out to it, and nothing else; and what that is now.
    pub fetcher: bool,
    pub fetch: Option<ShipId>,
    /// How well it shoots, instead of its behaviour's `skill.aim` (a mission role's `aim:`).
    pub aim: Option<f32>,
}

impl AiState {
    /// A pilot flying `behaviour`; a wingman keeps `offset` from `leader`.
    pub fn new(behaviour: Behaviour, leader: Option<ShipId>, offset: Vec3) -> AiState {
        AiState {
            behaviour,
            def: None,
            leader,
            offset,
            order: WingOrder::Formation,
            ignoring: None,
            cleared: None,
            gun: None,
            order_time: 0.0,
            state: usize::MAX, // "not started": the behaviour's Start state is entered first
            state_time: 0.0,
            check_clock: 0.0,
            break_timer: 0.0,
            missile_timer: f32::NAN, // set on the first attack tick (see `attack`)
            gun_clock: 0.0,
            burst_clock: 0.0,
            reaction_clock: 0.0,
            seen: None,
            aim_error: Vec2::ZERO,
            home: None,
            rng: 0x9E37_79B9_7F4A_7C15,
            pending: super::Requests::default(),
            anchor: None,
            vars: [0.0; MAX_VARS],
            script_clock: 0.0,
            script_warned: false,
            pilot: None,
            lock_start: None,
            missile_use: 1.0,
            last_missile: f64::NEG_INFINITY,
            turret_accuracy: None,
            next_shot: 0.0,
            last_retreat_roll: f64::NEG_INFINITY,
            nova_rolled: false,
            break_started: 0.0,
            call: None,
            spell: None,
            goal: None,
            path: None,
            path_at: 0,
            around: None,
            radius: None,
            flight: None,
            loose: false,
            retarget_clock: 0.0,
            finish: None,
            given_up: false,
            stripping: None,
            docking: None,
            alongside: 0.0,
            stay: None,
            docked: false,
            stops: 0,
            exit: None,
            port: None,
            housed: false,
            fetcher: false,
            fetch: None,
            aim: None,
            bomb: None,
        }
    }
}

/// xorshift64 step: a number in 0..1.
pub(super) fn next_random(state: &mut u64) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 40) as f32 / (1u64 << 24) as f32
}

/// The fastest this AI ship flies, m/s: under `flight.drive` its drive factor S over the
/// drag (the original's terminal speed S × throttle / 2 at full throttle), else its
/// class's `max_speed`. Every speed an AI manoeuvre asks for is in m/s against this top
/// (fixes D-19: a share of `max_speed` used to be read as the throttle).
pub fn top_speed(w: &World, ship: &Ship) -> f32 {
    match &w.rules.flight.drive {
        Some(d) if ship.drive_factor > 0.0 => ship.drive_factor / d.drag.max(1e-3),
        _ => super::flight::top_speed(ship, w.rules.ship(ship.class)),
    }
}

/// The least speed at which `ship` stays up on its wings with some to spare, m/s; `None` where
/// nothing pulls it down (in space), or when it hovers.
pub fn flying_speed(w: &World, ship: &Ship) -> Option<f32> {
    let class = w.rules.ship(ship.class);
    let air = w.env.physics == crate::content::environment::Physics::Atmosphere;
    (air && class.lift > 0.0 && !class.hover).then(|| (class.lift * 1.3).min(top_speed(w, ship) * 0.9))
}

/// Where to steer over a planet to get to `point`: there, or, while it lies behind, a point to the
/// side on the same height - a level turn, where [`steer_towards`] alone would pull a loop and
/// lose the speed that the wings need.
pub fn wide_turn(ship: &Ship, point: Vec3) -> Vec3 {
    let to = point - ship.position;
    if to.normalize_or_zero().dot(ship.forward()) > 0.2 {
        return point;
    }
    let ahead = Vec3::new(ship.forward().x, 0.0, ship.forward().z).normalize_or(Vec3::NEG_Z);
    let right = ahead.cross(Vec3::Y);
    let side = if to.dot(right) < 0.0 { -right } else { right };
    ship.position + (ahead * 0.3 + side) * 800.0
}

/// Stick inputs that turn `ship` towards world point `point`.
/// Returns `(pitch, yaw, roll, cos_angle_off_nose)`.
pub fn steer_towards(ship: &Ship, point: Vec3) -> (f32, f32, f32, f32) {
    let local = ship.rotation.inverse() * (point - ship.position);
    let dir = local.normalize_or(Vec3::NEG_Z);
    let ahead = -dir.z; // cosine of the angle off the nose
    let (mut pitch, mut yaw) = ((dir.y * 4.0).clamp(-1.0, 1.0), (dir.x * 4.0).clamp(-1.0, 1.0));
    if ahead < 0.0 {
        // Target behind: commit to a hard turn rather than dithering.
        if yaw.abs() < 0.3 && pitch.abs() < 0.3 {
            pitch = 1.0;
        } else {
            yaw = yaw.signum();
        }
    }
    // Bank gently into horizontal turns, as a pilot would.
    let roll = (dir.x * 1.5).clamp(-0.6, 0.6);
    (pitch, yaw, roll, ahead)
}

/// Lead-pursuit aim point: where `target` will be when a bolt at `bolt_speed` arrives.
pub fn lead_point(shooter: Vec3, target_pos: Vec3, target_vel: Vec3, bolt_speed: f32) -> Vec3 {
    let t = shooter.distance(target_pos) / bolt_speed.max(1.0);
    target_pos + target_vel * t
}

/// Answers a behaviour's condition queries about one ship (the object context).
pub struct ObjectContext<'a> {
    pub world: &'a World,
    pub me: ShipId,
    pub state_time: f32,
    /// Interior mutability: `Context::query` takes `&self`, but `random` must advance the
    /// pilot's generator. A `Cell` allows that for a plain `Copy` value without `&mut`.
    pub rng: Cell<u64>,
    /// The pilot's object variables, for `var(name)`.
    pub vars: [f32; MAX_VARS],
}

impl Context for ObjectContext<'_> {
    fn query(&self, q: u16, args: &[f32]) -> Value {
        let w = self.world;
        let Some(s) = w.get(self.me) else { return Value::Bool(false) };
        let class = w.rules.ship(s.class);
        let frac = |v: f32, max: f32| if max > 0.0 { (v / max).clamp(0.0, 1.0) } else { 0.0 };
        let target = s.target.and_then(|t| w.get(t));
        let count = |hostile: bool, within: f32| {
            w.ships
                .iter()
                .filter(|o| {
                    o.alive
                        && !std::ptr::eq(*o, s)
                        && w.rules.hostile(s.faction, o.faction) == hostile
                        && (hostile || o.faction == s.faction)
                        && o.position.distance(s.position) <= within
                })
                .count() as f32
        };
        let n = Value::Num;
        let b = Value::Bool;
        match q {
            id::HULL => n(frac(s.hull, class.hull)),
            id::SHIELDS => n(frac(s.shield_fore + s.shield_aft, 2.0 * s.shield_max)),
            id::ENERGY => n(frac(s.energy, class.energy)),
            id::SPEED => n(s.velocity.length()),
            id::HAS_TARGET => b(target.is_some()),
            id::TARGET_DISTANCE => n(target.map(|t| t.position.distance(s.position)).unwrap_or(1e9)),
            id::TARGET_HULL => n(target.map(|t| frac(t.hull, w.rules.ship(t.class).hull)).unwrap_or(1.0)),
            id::TARGET_DISABLED => b(target.is_some_and(|t| t.disabled)),
            id::TIME_IN_STATE => n(self.state_time),
            id::HIT_RECENTLY => b(s.since_hit <= args[0]),
            id::RANDOM => {
                let mut r = self.rng.get();
                let x = next_random(&mut r);
                self.rng.set(r);
                b(x < args[0])
            }
            id::SYSTEM_DAMAGED => {
                let kind = SystemKind::ALL[(args[0] as usize).min(SystemKind::ALL.len() - 1)];
                b(s.system(kind).is_some_and(|(_, st)| st.condition() != super::Condition::Ok))
            }
            id::THREATS => n(count(true, args[0])),
            id::ALLIES => n(count(false, args[0])),
            id::MISSILES => n(s.missiles.iter().map(|(_, k)| *k as f32).sum()),
            id::DIFFICULTY => n(w.rules.difficulty as f32),
            id::DISABLED => b(s.disabled),
            id::TOWING => b(s.towing.is_some()),
            // (One already in tow counts: it is far from the others by then.)
            id::PRIZE_NEAR => b(s.towing.is_some() || nearest_prize(w, self.me, args[0]).is_some()),
            id::TARGET_IS_PLAYER => b(target.is_some_and(|t| t.is_player())),
            id::MISSILES_INCOMING => n(w
                .missiles
                .iter()
                .filter(|m| {
                    m.target == Some(self.me)
                        && w.rules.hostile(m.faction, s.faction)
                        && m.position.distance(s.position) <= args[0]
                })
                .count() as f32),
            id::TARGET_SHIELDS => {
                n(target.map(|t| frac(t.shield_fore + t.shield_aft, 2.0 * t.shield_max)).unwrap_or(1.0))
            }
            id::ATTACKERS => n(super::tactics::attackers_on(w, self.me, None) as f32),
            id::GOAL_DISTANCE => n(match &s.pilot {
                Pilot::Ai(a) => a.goal.and_then(|g| super::tactics::objective(w, self.me, &g)),
                Pilot::External => None,
            }
            .and_then(|o| w.get(o))
            .map_or(1e9, |o| o.position.distance(s.position))),
            id::GOAL_ARMED => n(match &s.pilot {
                Pilot::Ai(a) => a.goal.and_then(|g| super::tactics::objective(w, self.me, &g)),
                Pilot::External => None,
            }
            .map_or(0.0, |o| super::tactics::guns_on(w, o) as f32)),
            id::DOCKED => b(matches!(&s.pilot, Pilot::Ai(a) if a.docked)),
            id::VAR => n(self.vars.get(args[0].max(0.0) as usize).copied().unwrap_or(0.0)),
            _ => b(false),
        }
    }
}

/// What a behaviour script runs against: the object context, and its three actions
/// recorded for the pilot to apply when the script returns.
pub struct ObjectHost<'a> {
    /// The ship's queries (its variables included, updated as the script sets them).
    pub cx: ObjectContext<'a>,
    /// The behaviour running the script (state and variable names).
    pub def: &'a BehaviourDef,
    /// The state a `goto` asked for (the last one wins).
    pub goto: Option<usize>,
    /// Radio lines said, as events for the end of the AI phase.
    pub said: Vec<SimEvent>,
}

impl Context for ObjectHost<'_> {
    fn query(&self, q: u16, args: &[f32]) -> Value {
        self.cx.query(q, args)
    }
}

impl Host for ObjectHost<'_> {
    fn act(&mut self, a: Action) {
        let arg = |i: usize| a.args.get(i).map(String::as_str).unwrap_or("");
        match a.name {
            // Names were checked against the behaviour's states and vars at load.
            "goto" => self.goto = self.def.states.iter().position(|s| s.name == arg(0)).or(self.goto),
            "set_var" => {
                if let Some(slot) = self.def.vars.iter().position(|v| v == arg(0)) {
                    // Written straight into the context, so the script's next `var` sees it.
                    self.cx.vars[slot] = arg(1).parse().unwrap_or(0.0);
                }
            }
            "message" => self.said.push(SimEvent::Radio { ship: self.cx.me, text: arg(0).to_string(), wingmen: false }),
            _ => {}
        }
    }
}

/// The behaviour an AI ship flies: its own, its class's, or the built-in fallback.
fn behaviour_of<'a>(w: &'a World, ship: &Ship, st: &AiState) -> Option<&'a BehaviourDef> {
    let id = st.def.or(w.rules.ship(ship.class).behaviour).or_else(|| w.rules.behaviour_id("builtin_attack"))?;
    Some(w.rules.behaviour(id))
}

/// The nearest disabled, capturable ship hostile to `me` within `within` metres.
pub fn nearest_prize(w: &World, me: ShipId, within: f32) -> Option<ShipId> {
    let s = w.get(me)?;
    w.live_ids()
        .into_iter()
        .filter(|&o| o != me)
        .map(|o| (o, &w.ships[o.index as usize]))
        .filter(|(_, o)| {
            let c = w.rules.ship(o.class);
            ((o.disabled && c.capturable) || c.towable) && w.rules.hostile(s.faction, o.faction)
        })
        // Not something another ship is already towing.
        .filter(|(o, _)| !w.ships.iter().any(|x| x.alive && x.towing == Some(*o)))
        .map(|(o, x)| (o, x.position.distance(s.position), !x.disabled))
        .filter(|(_, d, _)| *d <= within)
        // A disabled ship first (the big prize), else the nearest towable thing.
        .min_by(|a, b| a.2.cmp(&b.2).then(a.1.total_cmp(&b.1)))
        .map(|(o, _, _)| o)
}

/// Decides controls for every AI ship. See the module docs for the two-phase update.
pub fn think(w: &mut World) {
    let mut decisions: Vec<(usize, Controls, Option<ShipId>, AiState)> = Vec::new();
    // Events behaviour scripts raise (radio lines), added once the reading is done.
    let mut said: Vec<SimEvent> = Vec::new();
    for i in 0..w.ships.len() {
        let ship = &w.ships[i];
        let Pilot::Ai(state) = &ship.pilot else { continue };
        if !ship.alive {
            continue;
        }
        let mut state = state.clone();
        let id = w.id_of(i);
        if state.home.is_none() {
            state.home = Some(ship.position);
            // Each pilot gets its own generator stream, seeded from its slot.
            state.rng ^= (i as u64 + 1).wrapping_mul(0x2545_F491_4F6C_DD1D);
        }
        if ship.disabled {
            // Engines and thrusters are out: nothing to do but drift.
            decisions.push((i, Controls::default(), ship.target, state));
            continue;
        }
        // Under a psi attack the pilot is not itself.
        let spell = super::psi::fly(w, id, &mut state);
        let (controls, target) = match state.behaviour {
            _ if spell.is_some() => spell.unwrap_or_default(),
            Behaviour::Idle => (Controls::default(), ship.target),
            Behaviour::Target => (circle(w, ship), None),
            Behaviour::Wingman => wingman(w, id, &mut state),
            Behaviour::Enemy if ship.fleeing => (flee(w, id, &mut state), None),
            Behaviour::Enemy => match behaviour_of(w, ship, &state) {
                Some(def) => run_behaviour(w, id, &mut state, def, &mut said),
                None => (Controls::default(), None),
            },
        };
        // Whatever the behaviour wants, a pilot near a black hole first gets clear of it.
        let controls = match state.behaviour {
            Behaviour::Idle => controls,
            // Then the ground, then anything it is about to fly into (the controls keep
            // their fire buttons: avoiding does not stop a pilot shooting).
            _ => escape_black_hole(w, ship)
                .or_else(|| avoid_ground(w, ship))
                // (A gliding craft keeps clear without turning, see `glide`.)
                .or_else(|| {
                    avoid(w, id)
                        .filter(|_| controls.glide.is_none())
                        .map(|c| Controls { fire_beams: controls.fire_beams, ..c })
                })
                .unwrap_or(controls),
        };
        // On wings nobody slows down below the speed that carries them, whatever they are at -
        // except to land.
        let mut controls = controls;
        if let (Some(least), Some(v), None) = (flying_speed(w, ship), controls.hold_speed, state.docking) {
            controls.hold_speed = Some(v.max(least));
        }
        decisions.push((i, controls, target, state));
    }
    for (i, controls, target, state) in decisions {
        let s = &mut w.ships[i];
        s.controls = controls;
        s.target = target;
        s.pilot = Pilot::Ai(state);
    }
    w.events.extend(said);
}

/// One tick of a behaviour: maybe change state, run a scripted state's script when it
/// is due, then fly the state's manoeuvre. Events the script raises go to `said`.
fn run_behaviour(
    w: &World,
    me: ShipId,
    st: &mut AiState,
    def: &BehaviourDef,
    said: &mut Vec<SimEvent>,
) -> (Controls, Option<ShipId>) {
    if st.state >= def.states.len() {
        st.state = def.start;
        st.state_time = 0.0;
        st.script_clock = 0.0;
    }
    st.state_time += TICK;
    st.check_clock -= TICK;
    if st.check_clock <= 0.0 {
        st.check_clock = 1.0 / CHECKS_PER_SECOND;
        let cx = ObjectContext { world: w, me, state_time: st.state_time, rng: Cell::new(st.rng), vars: st.vars };
        let next = def
            .transitions
            .iter()
            .find(|t| t.to != st.state && t.from.is_none_or(|f| f == st.state) && t.when.test(&cx))
            .map(|t| t.to);
        // Ship systems: switch cloak and ECM to match their conditions, and step power
        // towards shields or beams while those conditions hold.
        st.pending = systems_requests(w, me, def, &cx);
        st.rng = cx.rng.get();
        if let Some(to) = next {
            st.state = to;
            st.state_time = 0.0;
            // A scripted state's script runs on its first tick.
            st.script_clock = 0.0;
        }
    }
    retreat_rolls(w, me, st, def);
    if let Some(hook) = &def.states[st.state].script {
        st.script_clock -= TICK;
        if st.script_clock <= 0.0 {
            st.script_clock = hook.every;
            run_script(w, me, st, def, hook, said);
        }
    }
    let state = &def.states[st.state];
    let (mut c, t) = fly(w, me, st, state.manoeuvre, &state.params, def);
    glide(w, me, st, state.manoeuvre, &state.params, t, &mut c);
    if let Some(call) = st.call.take() {
        if let Some(line) = call.line {
            said.push(SimEvent::RadioLine { ship: me, line: line.as_str().to_string(), wingmen: false });
        }
        if let Some(text) = call.text {
            said.push(SimEvent::Radio { ship: me, text: text.as_str().to_string(), wingmen: false });
        }
    }
    // Requests act once: hand them over on this tick only.
    c.requests = c.requests.merge(std::mem::take(&mut st.pending));
    (c, t)
}

/// True when `ship` has beam mounts and none of them is left (every mount that can be
/// damaged is at 0; a mount without hit points always counts as there).
pub fn disarmed(w: &World, ship: &Ship) -> bool {
    let class = w.rules.ship(ship.class);
    !class.beams.is_empty()
        && (0..class.beams.len())
            .all(|k| w.rules.beam(class.beams[k]).hit_points > 0.0 && ship.beam_hp.get(k).is_some_and(|h| *h <= 0.0))
}

/// Ships hit since the last tick may throw themselves aside (`dodge:`,
/// [`crate::content::behaviour::DodgeRule`]): the push is set here and flown by
/// [`super::flight::step`], so the pilot keeps its aim.
pub fn dodge(w: &mut World) {
    let rules = w.rules.clone();
    for k in 0..w.ships.len() {
        let s = &w.ships[k];
        // The hit was timed at 0 and the clock has moved one tick since.
        if !s.alive || s.disabled || s.since_hit > 1.5 * TICK {
            continue;
        }
        let Pilot::Ai(st) = &s.pilot else { continue };
        let Some(id) = st.def.or(rules.ship(s.class).behaviour) else { continue };
        let Some(d) = rules.behaviours[id.0 as usize].dodge.filter(|d| s.since_dodge >= d.every) else { continue };
        if w.random() >= d.chance + d.per_level * rules.difficulty as f32 {
            continue;
        }
        let size = d.push[0] + (d.push[1] - d.push[0]) * w.random();
        let size = if w.random() < 0.5 { -size } else { size };
        let upwards = w.random() < 0.5;
        let s = &mut w.ships[k];
        s.dodge_push = s.rotation * if upwards { Vec3::Y } else { Vec3::X } * size;
        s.dodge_fade = d.fade;
        s.since_dodge = 0.0;
    }
}

/// The original's retreat rolls (`0x587949`, flight README §9, verified): a disarmed pilot
/// rolls at most every `every` seconds and only `settle` seconds after its last change of
/// state; every pilot rolls once when a Nova bomb goes off. A success switches to the
/// rule's `to` state (a retreat that jumps out).
fn retreat_rolls(w: &World, me: ShipId, st: &mut AiState, def: &BehaviourDef) {
    let Some(ship) = w.get(me) else { return };
    let mut go = None;
    if let Some(r) = def.retreat_disarmed.as_ref().filter(|r| st.state != r.to) {
        if st.state_time >= r.settle && w.time - st.last_retreat_roll >= r.every as f64 && disarmed(w, ship) {
            st.last_retreat_roll = w.time;
            let roll = next_random(&mut st.rng);
            if next_random(&mut st.rng) < r.chance(st.pilot.as_ref(), roll) {
                go = Some(r.to);
            }
        }
    }
    if let Some(r) = def.retreat_nova.as_ref().filter(|_| w.nova_at.is_some() && !st.nova_rolled) {
        st.nova_rolled = true;
        let roll = next_random(&mut st.rng);
        if st.state != r.to && next_random(&mut st.rng) < r.chance(st.pilot.as_ref(), roll) {
            go = Some(r.to);
        }
    }
    if let Some(to) = go {
        st.state = to;
        st.state_time = 0.0;
        st.script_clock = 0.0;
    }
}

/// Runs a scripted state's script once and applies what it decided: variables, the
/// generator's new state, a state change, radio lines, and a one-time report if it ran
/// out of budget.
fn run_script(
    w: &World,
    me: ShipId,
    st: &mut AiState,
    def: &BehaviourDef,
    hook: &StateScript,
    said: &mut Vec<SimEvent>,
) {
    let cx = ObjectContext { world: w, me, state_time: st.state_time, rng: Cell::new(st.rng), vars: st.vars };
    let mut host = ObjectHost { cx, def, goto: None, said: Vec::new() };
    let stopped = hook.program.run(&mut host).is_err();
    st.rng = host.cx.rng.get();
    st.vars = host.cx.vars;
    said.append(&mut host.said);
    if stopped && !st.script_warned {
        st.script_warned = true;
        said.push(SimEvent::ScriptStopped { ship: me, call: hook.program.reference().to_string() });
    }
    if let Some(to) = host.goto.filter(|&to| to != st.state) {
        st.state = to;
        st.state_time = 0.0;
        st.script_clock = 0.0;
    }
}

/// The system switches a behaviour's `systems:` conditions ask for right now.
fn systems_requests(w: &World, me: ShipId, def: &BehaviourDef, cx: &ObjectContext) -> super::Requests {
    let mut r = super::Requests::default();
    let Some(ship) = w.get(me) else { return r };
    let u = &def.systems;
    let want = |cond: &Option<crate::script::Expr>| cond.as_ref().map(|e| e.test(cx));
    if let Some(on) = want(&u.cloak) {
        r.cloak = ship.system(SystemKind::Cloak).is_some() && on != ship.is_on(SystemKind::Cloak);
    }
    if let Some(on) = want(&u.ecm) {
        r.ecm = ship.system(SystemKind::Ecm).is_some() && on != ship.is_on(SystemKind::Ecm);
    }
    let top = w.rules.power.levels().saturating_sub(1);
    if want(&u.shields_first) == Some(true) && ship.power.shield < top {
        r.power_to_shields = true;
    } else if want(&u.beams_first) == Some(true) && ship.power.beam < top {
        r.power_to_beams = true;
    }
    r
}

/// Flies one manoeuvre for one tick.
fn fly(
    w: &World,
    me: ShipId,
    st: &mut AiState,
    m: Manoeuvre,
    p: &Params,
    def: &BehaviourDef,
) -> (Controls, Option<ShipId>) {
    let ship = w.get(me).expect("think only visits live ships");
    let (skill, prefer) = (&def.skill, &def.prefer[..]);
    let hunt = |within: f32| {
        ship.target
            .filter(|t| w.get(*t).is_some_and(|o| systems_ok_target(w, ship, o)))
            .or_else(|| targeting::preferred_hostile(w, me, prefer).filter(|(_, d)| *d < within).map(|(t, _)| t))
    };
    match m {
        Manoeuvre::Idle => (Controls::default(), ship.target),
        Manoeuvre::Circle => (circle(w, ship), None),
        Manoeuvre::Patrol => {
            let home = st.around.or(st.home).unwrap_or(ship.position);
            let r = st.radius.unwrap_or(p.range).max(100.0);
            let speed = top_speed(w, ship) * p.speed * 0.6;
            let angle = w.time as f32 * speed / r + me.index as f32;
            let point = home + Vec3::new(angle.cos() * r, 0.0, angle.sin() * r);
            let (pitch, yaw, roll, _) = steer_towards(ship, point);
            (Controls { pitch, yaw, roll, hold_speed: Some(speed), ..Default::default() }, None)
        }
        Manoeuvre::Attack => {
            // Two errands come before any fight: a bomb to stop, a crippled mate to finish.
            use super::tactics::BombDuty;
            match super::tactics::intercept(w, me, st) {
                Some((BombDuty::Shoot, at, velocity)) => return (shoot_at_point(w, ship, at, velocity, p), None),
                Some((BombDuty::Cover, at, _)) => {
                    let (pitch, yaw, roll, _) = steer_towards(ship, at);
                    let far = ship.position.distance(at) > w.rules.flight.ai.cover_distance;
                    let speed = top_speed(w, ship) * if far { 1.0 } else { 0.3 };
                    return (Controls { pitch, yaw, roll, hold_speed: Some(speed), ..Default::default() }, None);
                }
                None => {}
            }
            if let Some(mate) = super::tactics::to_finish(w, st) {
                return (attack(w, me, mate, st, p, skill), Some(mate));
            }
            // In formation until the enemy is near (`tactics:`), then every pilot for itself.
            if let Some((l, leader)) =
                super::tactics::flight_leader(w, me, st, &def.tactics).and_then(|l| w.get(l).map(|s| (l, s)))
            {
                debug_assert!(l != me, "a flight's leader does not follow itself");
                let slot = formation_slot(w, ship, leader, st.offset);
                return (fly_to_slot(w, ship, leader, slot), None);
            }
            if let Some(t) = super::tactics::choose(w, me, st, &def.tactics, prefer, w.rules.flight.ai.hunt_radius) {
                // Its guns first, then the rest of what is on it, then the ship.
                let hub = t;
                let t = if def.tactics.modules_first { super::tactics::part_of(w, me, hub) } else { hub };
                st.stripping = (t != hub).then_some(hub);
                // (Also just after such a goal: the guns are to go together again.)
                let mut c = if st.gun.is_some() || super::tactics::takes(w, st, hub) {
                    use super::wing::{restrain, to_disable, Plan};
                    let plan = if super::tactics::takes(w, st, hub) { to_disable(w, ship) } else { Plan::Destroy };
                    st.gun = if let Plan::Disable(k) = plan { Some(k) } else { None };
                    let held = (st.missile_timer, st.last_missile);
                    let mut c = attack(w, me, t, st, p, skill);
                    restrain(w, ship, t, st, plan, held, &mut c);
                    c
                } else {
                    attack(w, me, t, st, p, skill)
                };
                if super::tactics::has_followers(w, me, st) {
                    c.hold_speed = c.hold_speed.map(|v| v * w.rules.flight.ai.lead_speed);
                }
                return (c, Some(t));
            }
            st.stripping = None;
            // Nobody to attack here. A guard keeps station on its charge; anyone else makes
            // for the fight, however far off it is.
            if let Some(ward) = st.goal.and_then(|g| super::tactics::objective(w, me, &g)).and_then(|o| w.get(o)) {
                let slot = formation_slot(w, ship, ward, st.offset);
                return (fly_to_slot(w, ship, ward, slot), None);
            }
            match targeting::preferred_hostile(w, me, prefer) {
                Some((t, _)) => {
                    let (pitch, yaw, roll, _) = steer_towards(ship, w.ships[t.index as usize].position);
                    (Controls { pitch, yaw, roll, hold_speed: Some(top_speed(w, ship)), ..Default::default() }, None)
                }
                None => {
                    let speed = 0.5 * top_speed(w, ship);
                    (Controls { yaw: 0.05, hold_speed: Some(speed), ..Default::default() }, None)
                }
            }
        }
        Manoeuvre::Evade => (evade(w, me, ship.position), ship.target),
        Manoeuvre::Retreat => {
            // (Far enough from where it turned to run: with `jump_beyond` it may leave then.)
            let from = *st.anchor.get_or_insert(ship.position);
            let far = p.jump_beyond <= 0.0 || w.jump_bound(me) || ship.position.distance(from) >= p.jump_beyond;
            let mut c = retreat(w, me, p.jump && far);
            // `speed:` under 100 %: with dignity, that is without the afterburner.
            if p.speed < 1.0 {
                c.afterburner = false;
                c.hold_speed = c.hold_speed.map(|v| v.min(top_speed(w, ship) * p.speed));
            }
            // `fighting`: it shoots at whoever comes after it all the same.
            let after = targeting::nearest_hostile(w, me).filter(|_| p.fighting);
            if let Some(t) = after {
                let shots = attack(w, me, t, st, p, skill);
                (c.fire_beams, c.aim) = (shots.fire_beams, shots.aim);
            }
            (c, after)
        }
        Manoeuvre::Turret => {
            let target =
                if p.turret.aim == TurretAim::Engine { turret_target(w, me, st, p, prefer) } else { hunt(p.range) };
            let mut c = match target {
                Some(t) => turret(w, me, t, st, p, skill),
                None => Controls::default(),
            };
            // A gun platform with engines and a goal closes on it until its guns reach, and
            // stops there (without one it keeps the course and speed it came with).
            // With `closes` and no goal it makes for whoever it is after: out of the guns' reach
            // too, or it would sail on for ever with the enemy astern.
            let after = || target.or_else(|| targeting::preferred_hostile(w, me, prefer).map(|(t, _)| t));
            let object = st.goal.and_then(|g| super::tactics::objective(w, me, &g));
            let object = object.or_else(|| after().filter(|_| p.closes)).and_then(|o| w.get(o));
            if let Some(o) = object.filter(|_| top_speed(w, ship) > 1.0) {
                (c.pitch, c.yaw, c.roll, _) = steer_towards(ship, o.position);
                let gap = ship.position.distance(o.position) - p.range * 0.6;
                c.hold_speed = Some((gap * 0.2).clamp(0.0, top_speed(w, ship)));
            }
            (c, target)
        }
        Manoeuvre::Tow => tow(w, me, st, p),
        Manoeuvre::Escort => escort(w, me, st, p, skill),
        Manoeuvre::Travel => (travel(w, me, st, p), None),
        Manoeuvre::StandOff => (stand_off(w, me, st, p), None),
        Manoeuvre::Dock => (dock(w, me, st, p), None),
        Manoeuvre::Path => (fly_path(w, me, st, p), None),
        Manoeuvre::Hold => (Controls { hold_speed: Some(0.0), ..Default::default() }, ship.target),
        Manoeuvre::Hangar => (go_home(w, me, st, p), None),
        Manoeuvre::Mine => {
            // Detonate when a hostile is inside the trigger distance; `range: 0` means on
            // contact — the two hulls' radii touching (the original's mines, derived).
            let my_r = w.shapes[ship.class.0 as usize].radius;
            let close = targeting::nearest_hostile(w, me).is_some_and(|t| {
                let o = &w.ships[t.index as usize];
                let reach = if p.range > 0.0 { p.range } else { my_r + w.shapes[o.class.0 as usize].radius };
                o.position.distance(ship.position) < reach
            });
            let mut c = Controls::default();
            c.requests.detonate = close;
            (c, None)
        }
    }
}

/// Path: from point to point of the mission's `path:`, then round again or to a stop. Without a
/// path, to the order's ship or place; with neither, straight on.
fn fly_path(w: &World, me: ShipId, st: &mut AiState, p: &Params) -> Controls {
    let ship = w.get(me).expect("think only visits live ships");
    let class = w.rules.ship(ship.class);
    let top = top_speed(w, ship) * p.speed;
    let radius = w.shapes[ship.class.0 as usize].radius;
    // A point counts as passed within this: a slow turner would otherwise circle it for ever.
    let turn = top / class.yaw_rate.min(class.pitch_rate).to_radians().max(0.05);
    let reach = (radius * 2.0).max(1.5 * turn).max(100.0);
    // Each of a group keeps its own place beside the points, so that they do not all want one.
    let beside = Vec3::new(st.offset.x, st.offset.y, 0.0);
    let path = st.path.and_then(|k| w.paths.get(k as usize));
    let (there, last) = if let Some(path) = path {
        let n = path.points.len() as u32;
        let at = path.points[st.path_at.min(n - 1) as usize] + beside;
        let last = !path.loops && st.path_at + 1 >= n;
        if !last && ship.position.distance(at) <= reach {
            st.path_at = (st.path_at + 1) % n;
        }
        (at, last)
    } else if let Some(o) = st.goal.and_then(|g| super::tactics::objective(w, me, &g)).and_then(|o| w.get(o)) {
        let room = w.shapes[o.class.0 as usize].radius * 2.0 + radius + 150.0;
        let way = (ship.position - o.position).normalize_or(Vec3::Z);
        (o.position + way * room, true)
    } else if let Some(there) = st.around {
        (there + beside, true)
    } else {
        return Controls { hold_speed: Some(top), ..Default::default() };
    };
    let far = ship.position.distance(there);
    if last && far <= radius.max(30.0) {
        return Controls { hold_speed: Some(0.0), ..Default::default() };
    }
    let (pitch, yaw, roll, ahead) = steer_towards(ship, there);
    // It comes round first, and slows down for the place where it is to stop.
    let mut speed = if ahead < 0.8 { top * 0.4 } else { top };
    if last {
        speed = speed.min((far * 0.3).max(5.0));
    }
    Controls { pitch, yaw, roll, hold_speed: Some(speed), ..Default::default() }
}

/// Flies at a moving point and fires its beams at it: a bomb in flight, which is no ship
/// and so cannot be a target.
fn shoot_at_point(w: &World, ship: &Ship, at: Vec3, velocity: Vec3, p: &Params) -> Controls {
    let (speed, reach) = w
        .rules
        .ship(ship.class)
        .beams
        .first()
        .map_or((2000.0, 2000.0), |b| (w.rules.beam(*b).speed.max(1.0), w.rules.beam(*b).range));
    let dist = ship.position.distance(at);
    // Where it will be when the bolts arrive (they may carry the ship's own velocity).
    let rel = if w.rules.flight.bolt_inherit { velocity - ship.velocity } else { velocity };
    let (pitch, yaw, roll, ahead) = steer_towards(ship, at + rel * (dist / speed));
    // Close in fast, then keep its pace, so as not to shoot past it.
    let top = top_speed(w, ship);
    let hold = if dist > 600.0 { top } else { velocity.length().min(top) };
    let on_it = ahead >= p.fire_cone.max(1.0).to_radians().cos() && dist < p.range.min(reach * 0.95);
    Controls { pitch, yaw, roll, hold_speed: Some(hold), fire_beams: on_it, ..Default::default() }
}

/// A target an attacker keeps: alive and still visible to its sensors.
fn systems_ok_target(w: &World, me: &Ship, other: &Ship) -> bool {
    super::systems::detectable(w, me, other) && w.rules.hostile(me.faction, other.faction)
}

/// A slow circle (practice targets).
fn circle(w: &World, ship: &Ship) -> Controls {
    let speed = 0.35 * top_speed(w, ship);
    Controls { yaw: 0.12, hold_speed: Some(speed), ..Default::default() }
}

/// Formation flying and wingman orders.
fn wingman(w: &World, me: ShipId, state: &mut AiState) -> (Controls, Option<ShipId>) {
    let ship = w.get(me).expect("think only visits live ships");
    // Wingmen attack with their class behaviour's attack parameters and skill.
    let def = behaviour_of(w, ship, state);
    let params = def.and_then(|d| d.state_with(Manoeuvre::Attack)).map(|s| s.params).unwrap_or_default();
    let skill = def.map(|d| d.skill).unwrap_or_default();
    let prefer = def.map_or(&[][..], |d| &d.prefer[..]);
    let Some(leader) = state.leader.and_then(|l| w.get(l)) else {
        // Leader gone: fend for yourself.
        return match super::wing::pick(w, me, None, state, prefer) {
            Some(t) => (wing_attack(w, me, t, state, &params, &skill), Some(t)),
            None => (Controls::default(), None),
        };
    };
    state.order_time += TICK;
    match state.order {
        WingOrder::Retreat => return (retreat(w, me, true), None),
        WingOrder::Evasive if state.order_time < w.rules.flight.ai.evasive_time => {
            return (evade(w, me, leader.position), None)
        }
        WingOrder::Evasive => {
            state.order = w.rules.flight.wing_order.into();
            state.order_time = 0.0;
        }
        _ => {}
    }
    // Orders that turn the wingman into an attacker.
    let engage = match state.order {
        WingOrder::Formation | WingOrder::Ignore | WingOrder::Evasive | WingOrder::Retreat => None,
        WingOrder::Tractor => {
            if let Some(t) = ship.towing.or(leader.target).filter(|t| *t != me && w.get(*t).is_some()) {
                return (pull(w, ship, t), Some(t));
            }
            None
        }
        WingOrder::Cover => {
            state.leader.and_then(|l| targeting::nearest_attacker(w, l)).filter(|t| !super::wing::spared(w, state, *t))
        }
        WingOrder::AttackMyTarget => {
            let hostile = |t: &ShipId| w.get(*t).is_some_and(|s| w.rules.hostile(ship.faction, s.faction));
            let his = leader.target.filter(hostile).filter(|t| !super::wing::spared(w, state, *t));
            // With that one gone, back to what the campaign has wingmen do.
            let standing: WingOrder = w.rules.flight.wing_order.into();
            let own = his.is_none() && standing == WingOrder::FireAtWill;
            his.or_else(|| own.then(|| super::wing::pick(w, me, state.leader, state, prefer)).flatten())
        }
        WingOrder::FireAtWill => super::wing::pick(w, me, state.leader, state, prefer),
    };
    if let Some(t) = engage {
        return (wing_attack(w, me, t, state, &params, &skill), Some(t));
    }
    let slot = formation_slot(w, ship, leader, state.offset);
    // Something about to hit us (often the leader itself): get clear first.
    if let Some(c) = avoid(w, me) {
        return (c, None);
    }
    (fly_to_slot(w, ship, leader, slot), None)
}

/// [`attack`] with a wingman's judgement ([`super::wing`]): it helps to disable what its
/// leader is disabling, and minds its friends.
fn wing_attack(w: &World, me: ShipId, t: ShipId, st: &mut AiState, p: &Params, skill: &Skill) -> Controls {
    use super::wing::{plan, restrain, Plan};
    let ship = w.get(me).expect("think only visits live ships");
    let plan = plan(w, ship, t, st.leader);
    // The gun decides how far ahead to aim and from how far away to shoot.
    st.gun = if let Plan::Disable(k) = plan { Some(k) } else { None };
    let held = (st.missile_timer, st.last_missile);
    let mut c = attack(w, me, t, st, p, skill);
    restrain(w, ship, t, st, plan, held, &mut c);
    c
}

/// Controls that bring `ship` to `slot` in `leader`'s formation and hold it there:
/// straight for it when far, then flying parallel to the leader and trimming speed to
/// close the gap. Shared by wingmen and escorts.
pub fn fly_to_slot(w: &World, ship: &Ship, leader: &Ship, slot: Vec3) -> Controls {
    let class = w.rules.ship(ship.class);
    let to_slot = slot - ship.position;
    let dist = to_slot.length();
    let mut c = Controls::default();
    if let Some(least) = flying_speed(w, ship).filter(|least| leader.forward_speed() < *least) {
        // Over a planet behind a leader who flies slower than these wings can: past the slot it
        // goes on beside the leader's course for a while, then comes round in a wide turn.
        // (Turning back at once it would bob up and down on the spot.)
        let level = Vec3::new(leader.forward().x, 0.0, leader.forward().z).normalize_or(Vec3::NEG_Z);
        let past = to_slot.dot(level) < 0.0 && dist < 1200.0;
        let aim = if past { ship.position + level * 600.0 + Vec3::Y * to_slot.y.clamp(-100.0, 100.0) } else { slot };
        (c.pitch, c.yaw, c.roll, _) = steer_towards(ship, wide_turn(ship, aim));
        c.hold_speed = Some(least);
        return c;
    }
    if dist > 400.0 {
        // Far away: fly straight to the slot, burning if very far.
        let (p, y, r, _) = steer_towards(ship, slot);
        (c.pitch, c.yaw, c.roll) = (p, y, r);
        c.hold_speed = Some(top_speed(w, ship));
        c.afterburner = dist > 2000.0 && ship.energy > 0.3 * class.energy;
    } else {
        // Close: aim at a point ahead of the slot so we fly parallel to the leader, and
        // trim speed to close the remaining gap.
        let aim = slot + leader.forward() * 300.0;
        let (p, y, _, _) = steer_towards(ship, aim);
        (c.pitch, c.yaw) = (p, y);
        // Match the leader's roll by comparing "up" vectors.
        let local_leader_up = ship.rotation.inverse() * leader.up();
        c.roll = (local_leader_up.x * 2.0).clamp(-1.0, 1.0);
        let along = to_slot.dot(leader.forward());
        let wanted = leader.forward_speed() + along * 0.8;
        let max = top_speed(w, ship).max(1.0);
        c.hold_speed = Some(wanted.clamp(0.0, max));
        c.afterburner = wanted > max + 50.0 && leader.afterburning;
    }
    c
}

/// The world position of a wingman's formation slot: `offset` in the leader's frame, but
/// never closer to the leader than `flight.formation_gap` × the two ships' combined radii
/// (a slot from data that is too tight is pushed straight out along its own direction).
pub fn formation_slot(w: &World, me: &Ship, leader: &Ship, offset: Vec3) -> Vec3 {
    let radius = |s: &Ship| w.shapes[s.class.0 as usize].radius;
    let min = w.rules.flight.formation_gap * (radius(me) + radius(leader));
    let len = offset.length();
    let offset = if len >= min {
        offset
    } else if len > 1e-3 {
        offset * (min / len)
    } else {
        // No offset at all: off the leader's left wing and a little behind.
        Vec3::new(-min, 0.0, min * 0.3)
    };
    leader.position + leader.rotation * offset
}

/// Terrain avoidance in an atmosphere: below 150 m, or heading below 100 m over the ground
/// within the next four seconds, a pilot pulls up to a climb ahead and holds a speed its wings can
/// fly at. Returns the controls to use, or `None` when clear.
pub fn avoid_ground(w: &World, ship: &Ship) -> Option<Controls> {
    // What stands on the ground has nothing to pull up from. (It would do nothing else: these
    // controls take the place of its own, and a battery would never fire.)
    if w.rules.ship(ship.class).max_speed <= 0.0 {
        return None;
    }
    // Coming in to land at something on the ground.
    if matches!(&ship.pilot, Pilot::Ai(AiState { docking: Some(_), .. })) {
        return None;
    }
    let h = w.ground_height(ship.position.x, ship.position.z)?;
    let altitude = ship.position.y - h;
    // The ground *ahead* counts, not only what lies below: a hillside rises to meet a craft
    // that flies level.
    let clear = |seconds: f32| {
        let p = ship.position + ship.velocity * seconds;
        w.ground_height(p.x, p.z).is_none_or(|h| p.y - h > 100.0)
    };
    if altitude > 150.0 && [1.0, 2.0, 3.0, 4.0].into_iter().all(clear) {
        return None;
    }
    let flat = Vec3::new(ship.forward().x, 0.0, ship.forward().z).normalize_or(Vec3::NEG_Z);
    let aim = ship.position + flat * 800.0 + Vec3::Y * 600.0;
    let (pitch, yaw, roll, _) = steer_towards(ship, aim);
    let class = w.rules.ship(ship.class);
    let top = top_speed(w, ship);
    let speed = (class.lift * 1.4).clamp(top * 0.5, top);
    Some(Controls { pitch, yaw, roll, hold_speed: Some(speed), ..Default::default() })
}

/// Black-hole avoidance: inside four times its radius, or heading for it within ten,
/// a pilot turns away and burns out. Returns the controls to use, or `None` when clear.
pub fn escape_black_hole(w: &World, ship: &Ship) -> Option<Controls> {
    let b = w.hazards.black_hole?;
    let to = b.position - ship.position;
    let d = to.length();
    let heading_in = ship.velocity.dot(to) > 0.0;
    if d > b.radius * 10.0 || (d > b.radius * 4.0 && !heading_in) {
        return None;
    }
    let away = ship.position - to.normalize_or(Vec3::Y) * 1000.0;
    let (pitch, yaw, roll, _) = steer_towards(ship, away);
    let class = w.rules.ship(ship.class);
    Some(Controls {
        pitch,
        yaw,
        roll,
        hold_speed: Some(top_speed(w, ship)),
        afterburner: ship.energy > 0.2 * class.energy,
        ..Default::default()
    })
}

/// Ship `i` is what `ship` is docking at, or stands on it, or is docked with `ship` itself.
pub(super) fn docking(w: &World, ship: &Ship, i: usize) -> bool {
    // (Also what it is just leaving: its way out of a hangar leads along the hull.)
    if ship.hold.is_some_and(|h| h.by == w.id_of(i)) {
        return true;
    }
    // And the other way round: nobody dodges what is docked with them, nor the turrets on it:
    // it comes along.
    let guest = w.ships[i].mount.map_or(Some(&w.ships[i]), |(hub, _, _)| w.get(hub));
    let held = guest.and_then(|g| g.hold).filter(|h| !h.leaving);
    if held.and_then(|h| w.get(h.by)).is_some_and(|by| std::ptr::eq(by, ship)) {
        return true;
    }
    let Pilot::Ai(AiState { docking: Some(at), .. }) = &ship.pilot else { return false };
    w.id_of(i) == *at || w.ships[i].mount.is_some_and(|(hub, _, _)| hub == *at)
}

/// Obstacle avoidance for one AI pilot: the original's look-ahead when the campaign has
/// `flight.pilot_grades`, otherwise the engine's predictive [`avoid_collision`].
pub fn avoid(w: &World, me: ShipId) -> Option<Controls> {
    let Some(grades) = &w.rules.flight.pilot_grades else { return avoid_collision(w, me) };
    let ship = w.get(me)?;
    let Pilot::Ai(st) = &ship.pilot else { return avoid_collision(w, me) };
    let (lookahead, _) = grades.of(grade_of(w, ship, st), w.rules.difficulty);
    avoid_ahead(w, me, lookahead)
}

/// The original's obstacle check (`0x587065` / `0x58f33b`, flight README §5.1, verified):
/// a line of sight from the ship along its **velocity**, `lookahead` metres long (225,
/// 100 or 250 by the pilot's grade). When it meets another object the pilot steers away
/// from it and slows to half its top speed when the object is nearer than half the
/// look-ahead, else to three quarters. Which way it steers is not traced: here, away
/// from the object, across the line of flight (derived).
pub fn avoid_ahead(w: &World, me: ShipId, lookahead: f32) -> Option<Controls> {
    let ship = w.get(me)?;
    let mine = w.rules.ship(ship.class);
    if mine.kind.is_static() || mine.max_speed <= 0.0 || lookahead <= 0.0 {
        return None;
    }
    let dir = ship.velocity.try_normalize()?;
    let my_r = w.shapes[ship.class.0 as usize].radius;
    // The nearest object the line meets: (distance along the line, its centre).
    let mut hit: Option<(f32, Vec3)> = None;
    for (i, o) in w.ships.iter().enumerate() {
        if !o.alive || w.id_of(i) == me || o.mount.is_some_and(|(hub, _, _)| hub == me) || docking(w, ship, i) {
            continue;
        }
        // Ray against a sphere of the two radii: the closest point of the line to the
        // centre is `along` metres ahead; it hits if it passes within `r`.
        let r = my_r + w.shapes[o.class.0 as usize].radius;
        let to = o.position - ship.position;
        let along = to.dot(dir);
        let miss = (to - dir * along).length();
        if along < 0.0 || along - r > lookahead || miss > r {
            continue;
        }
        if hit.is_none_or(|(d, _)| along < d) {
            hit = Some((along, o.position));
        }
    }
    let (along, centre) = hit?;
    let across = (ship.position + dir * along - centre).try_normalize().unwrap_or(ship.up());
    let aim = ship.position + dir * 300.0 + across * 300.0;
    let (pitch, yaw, roll, _) = steer_towards(ship, aim);
    let top = top_speed(w, ship);
    let hold = if along < lookahead * 0.5 { 0.5 * top } else { 0.75 * top };
    Some(Controls { pitch, yaw, roll, hold_speed: Some(hold), ..Default::default() })
}

/// Collision avoidance, for every AI pilot. Each other object's path is projected
/// against ours (both at constant velocity) to its **closest approach** within
/// `flight.ai.avoid_ahead` seconds; if that miss distance would be under 1.5 × the combined
/// radii plus 10 m (for a static object, the combined radii plus 30 m), or something is already inside twice the combined radii and
/// closing, the pilot steers to widen the miss and, if the danger is ahead, eases off.
/// Returns the controls to use instead of the normal ones, or `None` when the way is clear.
///
/// The maths: with relative position `r` and relative velocity `v` (the other's minus
/// ours), the gap at time `t` is `r + v·t`; its length is smallest at `t* = −(r·v)/|v|²`.
pub fn avoid_collision(w: &World, me: ShipId) -> Option<Controls> {
    let ship = w.get(me)?;
    // Turrets and other static objects cannot move out of the way (and must keep aiming).
    let mine = w.rules.ship(ship.class);
    if mine.kind.is_static() || mine.max_speed <= 0.0 {
        return None;
    }
    let my_r = w.shapes[ship.class.0 as usize].radius;
    let big = w.shapes[ship.class.0 as usize].mesh.is_some();
    let crashes = w.rules.flight.collision.crash > 0.0;
    let shieldless = ship.shield_fore <= ship.shield_max * w.rules.flight.collision.shields;
    // (time to closest approach, miss vector, where it is now, its velocity)
    let mut worst: Option<(f32, Vec3, Vec3, Vec3, bool)> = None;
    for (i, o) in w.ships.iter().enumerate() {
        if !o.alive || w.id_of(i) == me || docking(w, ship, i) {
            continue;
        }
        // My own modules (a supply ship's cargo pods) are part of me.
        if o.mount.is_some_and(|(hub, _, _)| hub == me) {
            continue;
        }
        // My own wingmen keep clear of me (they avoid their leader); a leader swerving
        // from them as they form up would never fly straight.
        if matches!(&o.pilot, Pilot::Ai(s) if s.behaviour == Behaviour::Wingman && s.leader == Some(me)) {
            continue;
        }
        let hull = &w.shapes[o.class.0 as usize];
        // A big ship holds her course: the small ones keep clear of her.
        if big && hull.mesh.is_none() {
            continue;
        }
        let both = my_r + hull.radius;
        let r = o.position - ship.position;
        let v = o.velocity - ship.velocity;
        let dist = r.length();
        if dist < 1e-3 || dist > both + v.length() * w.rules.flight.ai.avoid_ahead + 50.0 {
            continue; // cannot reach us within the horizon
        }
        // A big ship is passed as closely as a station is.
        let is_static = hull.mesh.is_some();
        // Statics and the pilot's own target are attacked head-on, so they are only
        // avoided at the last moment: a firing pass must not be broken off early.
        // (Where a collision is a crash, nobody cuts it that fine round a wreck that cannot
        // swerve, nor round a wall with no shield of their own left.)
        let attacking = ship.target == Some(w.id_of(i)) && !(crashes && o.adrift);
        let horizon = match () {
            _ if is_static && crashes && shieldless => 2.5,
            _ if is_static || attacking => 1.0,
            _ => w.rules.flight.ai.avoid_ahead,
        };
        let t = if v.length_squared() > 1e-6 { -r.dot(v) / v.length_squared() } else { 0.0 };
        if t > horizon {
            continue; // the closest approach is further off than we look
        }
        let t = t.max(0.0);
        let miss = r + v * t;
        let closing = -v.dot(r / dist);
        let inside = dist < 2.0 * both && closing > 0.0;
        // A station or other static object only needs its hull cleared (attack runs on
        // it must still get close); craft get a wider berth, as they can swerve too.
        let margin = if is_static { both + 30.0 } else { 1.5 * both + 10.0 };
        let inside = inside && (dist < margin || !is_static);
        if miss.length() > margin && !inside {
            continue;
        }
        if worst.is_none_or(|(wt, ..)| t < wt) {
            worst = Some((t, miss, r, o.velocity, crashes && o.adrift));
        }
    }
    let (_, miss, now, other_v, wreck) = worst?;
    // Steer so the other passes further away: away from where it will be at closest
    // approach. A dead-on course (no miss at all) breaks to the pilot's own upper right.
    let away = match (-miss).try_normalize() {
        Some(a) => a,
        None => (ship.rotation * Vec3::new(0.7, 0.7, 0.0)).normalize(),
    };
    // Mostly sideways: a hard break, still a little forwards so speed is not lost.
    let aim = ship.position + away * 400.0 + ship.forward() * 50.0;
    let (pitch, yaw, roll, _) = steer_towards(ship, aim);
    // Ease off to the other craft's speed less a margin when it is ahead of us.
    // (Judged by where it is now: on a dead-on course the miss vector is nearly zero.)
    let ahead = now.dot(ship.forward()) > 0.0;
    let other_speed = other_v.dot(ship.forward()).max(0.0);
    let top = top_speed(w, ship);
    // (Stopping in the way of a wreck that comes at us is no use: it cannot swerve. Out of it!)
    let comes = wreck && other_v.dot(now) < 0.0;
    let hold = if ahead && !comes { (other_speed - 40.0).max(0.0) } else { top };
    Some(Controls { pitch, yaw, roll, hold_speed: Some(hold.min(top)), ..Default::default() })
}

/// The pilot's aim point at `target`: refreshed every `reaction` seconds (with a new aim
/// error), extrapolated in between. Returns the world point to aim at.
fn aim_point(w: &World, me: &Ship, target: ShipId, st: &mut AiState, skill: &Skill, bolt_speed: f32) -> Vec3 {
    let t = w.get(target).expect("callers pass a live target");
    // (The middle of a ring is a hole: there is its rim to shoot at.)
    let mark = w.mark(target, me.position).unwrap_or(t.position);
    st.reaction_clock -= TICK;
    let stale = st.seen.is_none_or(|(id, ..)| id != target);
    if st.reaction_clock <= 0.0 || stale {
        st.reaction_clock = skill.reaction;
        st.seen = Some((target, mark, t.velocity, w.time));
        if let Some(acc) = skill.accuracy {
            // The original's model: `aim_error.x` holds the lead-time scale for this look
            // and `aim_error.y` a sideways miss in metres (see `Skill::accuracy`).
            let scale = if next_random(&mut st.rng) < 0.5 { acc } else { 2.0 - acc };
            let miss = acc < 0.5 && next_random(&mut st.rng) >= acc;
            let off = if miss {
                let m = 15.0 + 10.0 * next_random(&mut st.rng);
                if next_random(&mut st.rng) < 0.5 {
                    -m
                } else {
                    m
                }
            } else {
                0.0
            };
            st.aim_error = Vec2::new(scale, off);
        } else {
            // A new aim error on a disc of radius (1 − aim) × `flight.ai.max_aim_error`. A random
            // number to the power 0.5 is spread evenly over the disc; a higher power (`aim_bias`)
            // makes small errors the rule and large ones the exception.
            let max =
                (1.0 - st.aim.unwrap_or(skill.aim)).clamp(0.0, 1.0) * w.rules.flight.ai.max_aim_error.to_radians();
            // (`sqrt` for the usual 0.5: to the last bit what it always was, so battles replay.)
            let bias = w.rules.flight.ai.aim_bias;
            let u = next_random(&mut st.rng);
            let share = if bias == 0.5 { u.sqrt() } else { u.powf(bias.max(0.0)) };
            let (r, a) = (share * max, next_random(&mut st.rng) * std::f32::consts::TAU);
            st.aim_error = Vec2::new(a.cos(), a.sin()) * r;
        }
    }
    let (_, pos, vel, at) = st.seen.expect("set above");
    // Where the pilot believes the target is: its last sighting, moved on in a straight line.
    let believed = pos + vel * (w.time - at) as f32;
    // Bolts that carry the shooter's own velocity need a lead with the target's velocity
    // *relative* to the shooter; bolts that do not (`bolt_inherit: false`), the target's own.
    let rel = if w.rules.flight.bolt_inherit { vel - me.velocity } else { vel };
    if skill.accuracy.is_some() {
        let dist = me.position.distance(believed);
        if skill.lead_range > 0.0 && dist > skill.lead_range {
            return believed; // pure pursuit at long range
        }
        // Lead time scaled by this look's error, then the sideways miss along the
        // target's own right-hand axis (none within 200 m).
        let lead_time = dist / bolt_speed.max(1.0) * st.aim_error.x;
        // (The original picks the target's x or y axis for the miss; here always x.)
        let side = if dist > 200.0 { t.right() * st.aim_error.y } else { Vec3::ZERO };
        return believed + rel * lead_time + side;
    }
    let lead = lead_point(me.position, believed, rel, bolt_speed);
    let dir = (lead - me.position).normalize_or(me.forward());
    let side = dir.cross(glam::Vec3::Y).normalize_or(me.right());
    let up = side.cross(dir);
    let off = dir + side * st.aim_error.x.tan() + up * st.aim_error.y.tan();
    me.position + off.normalize_or(dir) * me.position.distance(lead)
}

/// True during the firing part of the burst/pause cycle; advances the clock.
fn in_burst(st: &mut AiState, p: &Params) -> bool {
    st.burst_clock += TICK;
    let cycle = p.burst + p.pause;
    cycle <= 0.0 || st.burst_clock % cycle < p.burst
}

/// The pilot's grade: its own record's, else its class's (`pilot_grade`).
pub fn grade_of(w: &World, ship: &Ship, st: &AiState) -> Option<u8> {
    st.pilot.and_then(|p| p.grade).or(w.rules.ship(ship.class).pilot_grade)
}

/// The skill a pilot flies with: with `accuracy: pilot`, the original's accuracy from its
/// record — 50 % with no record, otherwise its Accuracy, held to `pilot_clamp` on the easy
/// levels (own side: the player's faction).
pub fn pilot_skill(w: &World, ship: &Ship, st: &AiState, skill: &Skill) -> Skill {
    if !skill.accuracy_from_pilot {
        return *skill;
    }
    let Some(p) = st.pilot else { return Skill { accuracy: Some(0.5), ..*skill } };
    let player = w.ships.iter().find(|s| s.alive && s.is_player()).map(|s| s.faction);
    let own = player == Some(ship.faction);
    let a = match &skill.pilot_clamp {
        Some(c) => c.apply(p.accuracy, w.rules.difficulty, own),
        None => p.accuracy,
    };
    Skill { accuracy: Some((a / 100.0).clamp(0.0, 1.0)), ..*skill }
}

/// The angles from `ship`'s nose to `point`, degrees: `(pitch, yaw)`, up and right
/// positive (each in its own plane, as the original measures them).
pub fn aim_errors(ship: &Ship, point: Vec3) -> (f32, f32) {
    let local = ship.rotation.inverse() * (point - ship.position);
    // The engine's nose is −Z, so "ahead" is −z.
    (local.y.atan2(-local.z).to_degrees(), local.x.atan2(-local.z).to_degrees())
}

/// The original's steering law (`skill.steer: original`, flight README §5, verified):
/// each axis turns at its angle error *in degrees*, read as radians per second, up to the
/// axis's maximum — so a small error closes within about one tick. A sluggish frame
/// turns at 6 % of that. Returns the stick (pitch, yaw), which `flight` multiplies by the
/// AI turn rates (or the class's rates without `flight.turning`).
pub fn steer_original(w: &World, ship: &Ship, point: Vec3, sluggish: bool) -> (f32, f32) {
    let class = w.rules.ship(ship.class);
    let [max_pitch, max_yaw] = match &w.rules.flight.turning {
        Some(t) => {
            let r = class.ai_turn.unwrap_or(t.ai_rates);
            [r[0], r[1]]
        }
        None => [class.pitch_rate.to_radians(), class.yaw_rate.to_radians()],
    };
    let (pitch, yaw) = aim_errors(ship, point);
    let k = if sluggish { w.rules.flight.ai.sluggish } else { 1.0 };
    // Rate wanted = error° × k (rad/s); the stick is that over the axis maximum.
    ((pitch * k / max_pitch.max(1e-3)).clamp(-1.0, 1.0), (yaw * k / max_yaw.max(1e-3)).clamp(-1.0, 1.0))
}

/// Dogfighting against `target` (the `attack` manoeuvre).
pub(super) fn attack(w: &World, me: ShipId, target: ShipId, st: &mut AiState, p: &Params, skill: &Skill) -> Controls {
    let ship = w.get(me).expect("think only visits live ships");
    let Some(t) = w.get(target) else { return Controls::default() };
    let skill = &pilot_skill(w, ship, st, skill);
    let class = w.rules.ship(ship.class);
    // It aims and judges the range by the gun in hand: a pilot who chooses guns has selected
    // one (the original's lead uses that beam's speed, flight README §5.1); others fire the
    // first and all that go with it.
    let in_hand = st.gun.unwrap_or(if skill.choose_guns { ship.next_mount } else { 0 });
    let gun = class.beams.get(in_hand).or(class.beams.first()).map(|b| w.rules.beam(*b));
    let (bolt_speed, reach) = gun.map_or((2000.0, 2000.0), |b| (b.speed, b.range));
    let dist = ship.position.distance(t.position);
    let top = top_speed(w, ship);
    let mut c = Controls::default();
    st.break_timer = (st.break_timer - TICK).max(0.0);
    // The first launch comes 3 s plus a random part of one interval into the attack, so
    // pilots that start together do not fire together.
    if st.missile_timer.is_nan() {
        st.missile_timer = 3.0 + p.missile_interval.max(1.0) * next_random(&mut st.rng);
    }
    st.missile_timer -= TICK;
    // The original's break-off (`reengage_beyond`, flight README §10, verified): when one
    // break-off manoeuvre ends, come round if the target is far, or after `break_time`
    // with a chance; otherwise fly another.
    if p.reengage_beyond > 0.0 && st.break_timer > 0.0 && st.break_timer <= TICK {
        let long = (w.time - st.break_started) as f32 > p.break_time;
        let again = !(dist > p.reengage_beyond || (long && next_random(&mut st.rng) < p.reengage_chance));
        if again {
            st.break_timer = p.break_manoeuvre + TICK;
        }
    }
    // `come_about`: far enough away already.
    if p.come_about > 0.0 && dist > p.come_about {
        st.break_timer = 0.0;
    }
    // Wings need air speed: who flies on them cannot stop in front of a slow target, or on its
    // tail. It attacks in passes, each from far enough away to come round and take aim.
    let flying = flying_speed(w, ship).filter(|least| t.velocity.length() < *least);
    if let Some(least) = flying {
        let run = (least * 9.0).max(p.range);
        if st.break_timer > 0.0 && dist < run {
            let away = Vec3::new(ship.position.x - t.position.x, 0.0, ship.position.z - t.position.z);
            // Straight over it and on: turning round right above it would lose the speed.
            let along = Vec3::new(ship.forward().x, 0.0, ship.forward().z);
            let on = if dist < run * 0.4 { along } else { away }.normalize_or(Vec3::NEG_Z);
            let climb = (t.position.y + 500.0 - ship.position.y).clamp(-100.0, 300.0);
            (c.pitch, c.yaw, c.roll, _) = steer_towards(ship, ship.position + on * 800.0 + Vec3::Y * climb);
            c.hold_speed = Some(top);
            st.lock_start = None;
            return c;
        }
        st.break_timer = 0.0;
    }
    if st.break_timer > 0.0 && !class.hidden_guns {
        // Breaking off: turn away and accelerate, then come round again.
        let away = ship.position + (ship.position - t.position).normalize_or(Vec3::Y) * 500.0 + ship.up() * 200.0;
        let (pi, y, r, _) = steer_towards(ship, away);
        (c.pitch, c.yaw, c.roll) = (pi, y, r);
        c.hold_speed = Some(top * p.speed);
        st.lock_start = None;
        return c;
    }
    let aim = aim_point(w, ship, target, st, skill, bolt_speed);
    let (pi, y, r, ahead) = steer_towards(ship, aim);
    (c.pitch, c.yaw, c.roll) = (pi, y, r * 0.5);
    if flying.is_some() {
        (c.pitch, c.yaw, c.roll, _) = steer_towards(ship, wide_turn(ship, aim));
    }
    // The original's aim model: each frame the pilot fails its accuracy roll, it turns at
    // 6 % of its usual rate (a sluggish frame), so a 50 % pilot tracks half as well.
    let sluggish = skill.accuracy.is_some_and(|acc| next_random(&mut st.rng) >= acc);
    match skill.steer {
        Steer::Original => (c.pitch, c.yaw) = steer_original(w, ship, aim, sluggish),
        Steer::Smooth if sluggish => {
            let k = w.rules.flight.ai.sluggish;
            (c.pitch, c.yaw, c.roll) = (c.pitch * k, c.yaw * k, c.roll * k)
        }
        Steer::Smooth => {}
    }
    // Close in fast when far; slow to stay on the target's tail when near. A pilot whose
    // grade sprints (`flight.pilot_grades`) goes faster still when the target is far.
    c.hold_speed = Some(top * p.speed * if dist > 1500.0 { 1.0 } else { 0.7 });
    if let Some(g) = &w.rules.flight.pilot_grades {
        let (_, sprints) = g.of(grade_of(w, ship, st), w.rules.difficulty);
        if sprints && dist > g.sprint_beyond {
            c.hold_speed = Some(top * g.sprint_throttle);
        }
    }
    // How fast the two come together, m/s (negative: apart).
    let to = (t.position - ship.position).normalize_or_zero();
    let closing = (ship.velocity - t.velocity).dot(to);
    if ahead < 0.5 {
        // The target is well off the nose: a slower ship comes round in less space.
        c.hold_speed = c.hold_speed.map(|v| v.min(top * p.turn_speed));
    } else if p.close == Close::Tail && dist < p.keep + 2500.0 && flying.is_none() {
        // On its tail: the target's own speed, corrected towards the distance to keep.
        // Never faster than it can still brake from in the way left (v² = 2·a·d, with
        // half the engine's push in hand because the drag and the turn take some).
        let gap = dist - p.keep;
        let brake = (class.acceleration.max(20.0) * gap.max(0.0)).sqrt();
        let v = t.velocity.dot(ship.forward()) + (gap * w.rules.flight.ai.tail_gain).min(brake);
        // A little way on, so as not to hang there as a target - but behind a slower ship
        // still less than its speed, or the pursuer would slide into it.
        let slowest = (top * w.rules.flight.ai.tail_slowest).min(t.velocity.length() * 0.8);
        c.hold_speed = Some(v.clamp(slowest, (top * p.speed).max(slowest)));
    }
    let firing = in_burst(st, p);
    c.fire_beams = firing && ahead >= p.fire_cone.to_radians().cos() && dist < p.range.min(reach * 0.95);
    if class.hidden_guns {
        // No gun to point: it fires from where it is, whichever way it faces.
        c.aim = Some(aim - ship.position);
        c.fire_beams = firing && dist < p.range.min(reach * 0.95);
    }
    let (pitch_err, yaw_err) = aim_errors(ship, aim);
    // The original's fire mode: near the aim point the pilot fires every mount of the
    // type with the chance (intelligence + accuracy) / 2, otherwise one mount.
    if skill.fire_mode_from_pilot {
        let rec = st.pilot.unwrap_or(PilotStats::NONE);
        let all = yaw_err.abs() < 5.0 && next_random(&mut st.rng) * 100.0 < (rec.intelligence + rec.accuracy) * 0.5;
        // (With `flight.link_modes: original`, "linked" is every mount of the type.)
        let group = match w.rules.flight.link_modes {
            crate::content::rules::LinkModes::Original => super::LinkMode::Linked,
            _ => super::LinkMode::Full,
        };
        c.link = Some(if all { group } else { super::LinkMode::Unlinked });
    }
    if skill.choose_guns {
        c.select_beam = choose_gun(w, ship, st, dist);
    }
    // Missiles: only once closing in (2.5× the attack range, at least 2 km) — a pilot
    // does not empty its racks from the edge of radar.
    let missile_reach = if p.missile_range > 0.0 { p.missile_range } else { (p.range * 2.5).max(2000.0) };
    let rack = ship.missiles.get(ship.selected_rack);
    if rack.is_some_and(|(m, _)| w.rules.missile(*m).fuse > 0.0) {
        // A Nova bomb is not for shooting at fighters: when to use it is the player's to say.
    } else if p.missile_interval > 0.0 && p.lock_cone > 0.0 {
        // The original's own lock (flight README §5.1 step 6, verified as read): a timer
        // starts when both errors are inside the cone and is dropped when either leaves;
        // missiles may go during the sensor's lock time after it started, at least the
        // interval apart, with a chance per tick. (That the window is *before* the lock
        // time is how the code reads; the notes allow it may be inverted, derived.)
        if pitch_err.abs() <= p.lock_cone && yaw_err.abs() <= p.lock_cone {
            st.lock_start.get_or_insert(w.time);
        } else {
            st.lock_start = None;
        }
        let window = lock_time(w, ship) as f64;
        let ready = st.lock_start.is_some_and(|t0| w.time < t0 + window)
            && w.time - st.last_missile >= p.missile_interval as f64
            && dist <= missile_reach;
        if ready && next_random(&mut st.rng) < p.missile_chance {
            // (One it lets go by counts like one fired: the next chance is an interval away.)
            c.fire_missile = spends_missile(st);
            c.guide_missile = c.fire_missile;
            st.last_missile = w.time;
        }
    } else if p.missile_interval > 0.0 && ship.lock.locked && st.missile_timer <= 0.0 && dist <= missile_reach {
        // The engine's own rule: on a full sensor lock, each interval varying by ±25 %
        // so a flight's launches do not arrive together.
        c.fire_missile = spends_missile(st);
        st.missile_timer = p.missile_interval * (0.75 + 0.5 * next_random(&mut st.rng));
    }
    let near = 120.0 + class.max_speed * 0.15;
    let breaks = match p.close {
        Close::Pass if p.break_off > 0.0 => dist < p.break_off,
        Close::Pass => dist < near && ahead > 0.5,
        // Turns early enough not to be carried past: the way it still goes while its nose
        // comes round (about 0.8 s) and then while its engine stops the closing.
        Close::TurnAway => {
            let off = if p.break_off > 0.0 { p.break_off } else { near * 2.0 };
            let v = closing.max(0.0);
            let stop = v * 0.8 + v * v / (2.0 * class.acceleration.max(20.0));
            dist < off + stop.min(off * 3.0)
        }
        // Stays behind; a head-on meeting makes it swerve, and so does a target that has
        // stopped or turned back until it is much too near.
        Close::Tail => (dist < near && closing > top * 0.5) || dist < p.keep * 0.4,
    };
    // A pass ends about two seconds before the target.
    let breaks = flying.map_or(breaks, |least| dist < (least * 2.0).max(300.0));
    if breaks && flying.is_some() {
        st.break_timer = 20.0; // (until it is far enough away, see above)
    } else if breaks {
        st.break_timer = if p.reengage_beyond > 0.0 { p.break_manoeuvre } else { p.break_time };
        st.break_started = w.time;
        // A radio call on breaking off: by chance, from a level on, never at the player.
        if let Some(call) = p.break_call {
            let at_player = t.is_player();
            if !at_player && w.rules.difficulty >= call.from_level && next_random(&mut st.rng) < call.chance {
                st.call = Some(call);
            }
        }
    }
    // Strafe with VCT to dodge when the target faces us.
    if class.vct && (ship.position - t.position).normalize_or_zero().dot(t.forward()) > 0.95 {
        c.slide = Vec2::new(if (w.time as i64 / 2) % 2 == 0 { 1.0 } else { -1.0 }, 0.0);
    }
    c
}

/// How long an AI pilot's own lock window lasts, seconds: its sensor's `lock_time`, or the
/// selected missile's when the sensor gives none; 0 without a sensor (the original's
/// `0x458c12` returns 0 then, so such a ship cannot fire on its own lock).
fn lock_time(w: &World, ship: &Ship) -> f32 {
    let Some((_, sensor)) = ship.system(SystemKind::Sensors) else { return 0.0 };
    match w.rules.system(sensor.id).lock_time {
        t if t > 0.0 => t,
        _ => ship.missiles.get(ship.selected_rack).map(|(m, _)| w.rules.missile(*m).lock_time).unwrap_or(0.0),
    }
}

/// Station guns: no flying; swivelling beams track the target (the `turret` manoeuvre).
fn turret(w: &World, me: ShipId, target: ShipId, st: &mut AiState, p: &Params, skill: &Skill) -> Controls {
    if p.turret.aim != TurretAim::Engine {
        return original_turret(w, me, target, st, p);
    }
    let ship = w.get(me).expect("think only visits live ships");
    let class = w.rules.ship(ship.class);
    let bolt_speed = class.beams.first().map(|b| w.rules.beam(*b).speed).unwrap_or(2000.0);
    let reach = class.beams.first().map(|b| w.rules.beam(*b).range).unwrap_or(2000.0);
    let aim = aim_point(w, ship, target, st, skill, bolt_speed);
    let dir = (aim - ship.position).normalize_or(ship.forward());
    let dist = w.get(target).map(|t| t.position.distance(ship.position)).unwrap_or(f32::MAX);
    let ready = in_burst(st, p) && dist < p.range.min(reach * 0.95);
    // It holds its fire while its own ship, or a friend, is in the way, and while the target is
    // where the guns cannot turn (they would fire along the nose, into empty space).
    let firing = ready && in_arc(ship, class, dir) && sight_clear(w, me, ship, target, dir);
    Controls { aim: Some(dir), fire_beams: firing, ..Default::default() }
}

/// Whether swivelling guns can point along `dir`. (Always for fixed guns: those are aimed with the
/// whole ship.)
fn in_arc(ship: &Ship, class: &crate::content::rules::ShipClass, dir: Vec3) -> bool {
    class.turret_arc <= 0.0 || dir.dot(ship.forward()) >= class.turret_arc.to_radians().cos()
}

/// What a turret aims at: its target while it can reach and see it, looked at again every
/// `flight.ai.retarget_every` seconds; else the enemy it likes best of those it can. On a big
/// ship the hull hides half the sky from each gun, and the one on the other side has to do.
fn turret_target(
    w: &World,
    me: ShipId,
    st: &mut AiState,
    p: &Params,
    prefer: &[(crate::content::behaviour::Selector, f32)],
) -> Option<ShipId> {
    let ship = w.get(me)?;
    let current = ship.target.filter(|t| w.get(*t).is_some_and(|o| systems_ok_target(w, ship, o)));
    st.retarget_clock -= TICK;
    if current.is_some() && st.retarget_clock > 0.0 {
        return current;
    }
    st.retarget_clock = w.rules.flight.ai.retarget_every;
    let open = |t: ShipId| {
        let to = w.ships[t.index as usize].position - ship.position;
        let dir = to.normalize_or(ship.forward());
        to.length() <= p.range
            && in_arc(ship, w.rules.ship(ship.class), dir)
            && sight_clear(w, me, ship, t, to.normalize_or(ship.forward()))
    };
    // `ordered`: what the big ship it stands on was told to attack, if this gun can reach that.
    let orders = || {
        let (hub, _, _) = ship.mount.filter(|_| p.ordered)?;
        let Pilot::Ai(captain) = &w.get(hub)?.pilot else { return None };
        super::tactics::objective(w, hub, &captain.goal?).filter(|t| open(*t))
    };
    if let Some(t) = orders() {
        return Some(t);
    }
    current.filter(|t| open(*t)).or_else(|| targeting::preferred_among(w, me, prefer, open).map(|(t, _)| t)).or(current)
}

/// The original's station and freighter turrets (`aim: fixed | gimballed`; flight README
/// §8.6, §8.8 and notes/re/unknowns-2026-11.md §6, verified):
///
/// - **fixed**: the aim point is the target plus its velocity × (distance ÷ beam speed),
///   the full lead; on a tick whose roll on the turret's accuracy fails, beyond
///   `miss_beyond`, it moves up to `miss` along the target's x or y axis (50/50). It fires
///   only when that point lies within `turret_arc` of the mount's facing.
/// - **gimballed**: the lead assumes a `lead_speed` shot (2,000 m/s) and has no error; it
///   fires only at targets in front of the mount.
///
/// Both fire one shot per interval (`interval` + up to `interval_jitter`, or one per beam
/// `rate_of_fire`), with `line_of_sight` only when the line ahead meets nothing of their
/// own side, and with `free_fire` at no energy cost. A turret with missiles launches them
/// (homing) once a target has stayed in its arc and range for `lock_time`, one per
/// interval, while rounds last.
fn original_turret(w: &World, me: ShipId, target: ShipId, st: &mut AiState, p: &Params) -> Controls {
    let ship = w.get(me).expect("think only visits live ships");
    let Some(t) = w.get(target) else { return Controls::default() };
    let class = w.rules.ship(ship.class);
    let tp = &p.turret;
    let beam = class.beams.first().map(|b| w.rules.beam(*b));
    let dist = ship.position.distance(t.position);
    let lead_speed = match tp.aim {
        TurretAim::Gimballed => tp.lead_speed,
        _ => beam.map(|b| b.speed).unwrap_or(tp.lead_speed),
    };
    let mut aim = t.position + t.velocity * (dist / lead_speed.max(1.0));
    if tp.aim == TurretAim::Fixed {
        // The turret's accuracy, rolled once in its band (or from the pilot's record).
        let acc = match st.turret_accuracy {
            Some(a) => a,
            None => {
                let a = if tp.accuracy_from_pilot {
                    // The turret's own record, else its carrier's; 25 with none.
                    let hub = ship.mount.and_then(|m| w.get(m.0));
                    let rec = st.pilot.or_else(|| match hub.map(|h| &h.pilot) {
                        Some(Pilot::Ai(h)) => h.pilot,
                        _ => None,
                    });
                    let unpiloted = |st: &mut AiState| {
                        let [lo, hi] = tp.accuracy_unpiloted;
                        lo + (hi - lo) * next_random(&mut st.rng)
                    };
                    let base = match rec {
                        Some(r) => r.accuracy,
                        None => unpiloted(st),
                    };
                    base * tp.accuracy_factor
                } else {
                    let [lo, hi] = tp.accuracy;
                    lo + (hi - lo) * next_random(&mut st.rng)
                };
                // `S − rand[a, b)`: some turrets are a little worse than their skill.
                let [lo, hi] = tp.accuracy_minus;
                let a = if hi > 0.0 { a - (lo + (hi - lo) * next_random(&mut st.rng)) } else { a };
                let a = (a / 100.0).clamp(0.01, 0.99); // the original holds it to 1–99 %
                st.turret_accuracy = Some(a);
                a
            }
        };
        if dist > tp.miss_beyond && next_random(&mut st.rng) >= acc {
            let side = (2.0 * next_random(&mut st.rng) - 1.0) * tp.miss;
            let axis = if next_random(&mut st.rng) < 0.5 { t.right() } else { t.up() };
            aim += axis * side;
        }
    }
    let dir = (aim - ship.position).normalize_or(ship.forward());
    let in_arc = match tp.aim {
        TurretAim::Gimballed => dir.dot(ship.forward()) > 0.0,
        _ => dir.dot(ship.forward()) >= class.turret_arc.to_radians().cos(),
    };
    let ready = in_arc && dist <= p.range && w.time >= st.next_shot;
    let clear = !tp.line_of_sight || sight_clear(w, me, ship, target, dir);
    let mut c = Controls { aim: Some(dir), free_fire: tp.free_fire, ..Default::default() };
    let interval = |st: &mut AiState, rate: f32| -> f64 {
        let base = if tp.interval_from_rate { 1.0 / rate.max(0.01) } else { tp.interval };
        (base + tp.interval_jitter * next_random(&mut st.rng)) as f64
    };
    if let Some(b) = beam.filter(|_| ready && clear) {
        c.fire_beams = true;
        // One mount per shot: the barrels take turns.
        c.link = Some(super::LinkMode::Unlinked);
        st.next_shot = w.time + interval(st, b.rate_of_fire);
    } else if beam.is_none() && !ship.missiles.is_empty() {
        // A missile turret: the target must stay in arc and range for the lock time.
        if in_arc && dist <= p.range {
            let since = *st.lock_start.get_or_insert(w.time);
            if w.time - since >= tp.lock_time as f64 && w.time >= st.next_shot && ship.missiles.iter().any(|r| r.1 > 0)
            {
                c.fire_missile = true;
                c.guide_missile = true;
                st.next_shot = w.time + interval(st, 1.0);
            }
        } else {
            st.lock_start = None;
        }
    }
    c
}

/// A turret's line of sight (the original's 5,000 m check): clear when the line from the
/// muzzle along `dir` meets nothing, the target, or something not on the turret's side.
fn sight_clear(w: &World, me: ShipId, ship: &Ship, target: ShipId, dir: Vec3) -> bool {
    // Start just outside the turret itself, so the ray does not catch its own hull.
    let from = ship.position + dir * (w.shapes[ship.class.0 as usize].radius + 1.0);
    match super::combat::first_hit(w, from, from + dir * w.rules.flight.ai.turret_sight, me) {
        None => true,
        Some((j, _)) => {
            let o = &w.ships[j];
            w.id_of(j) == target
                || (o.faction != ship.faction
                    && !matches!(o.mount, Some((h, _, _)) if w.get(h).is_some_and(|h| h.faction == ship.faction)))
        }
    }
}

/// Tugs: close on a disabled enemy, tractor it, then jump out with it.
fn tow(w: &World, me: ShipId, st: &mut AiState, p: &Params) -> (Controls, Option<ShipId>) {
    let ship = w.get(me).expect("think only visits live ships");
    if let Some(load) = ship.towing {
        if w.get(load).is_some_and(|o| o.tugs_needed > 0) && !super::systems::enough_tugs(w, load, ship.faction) {
            // Too big for those who have hold of it so far: it holds on and waits for the others.
            return (Controls { hold_speed: Some(0.0), ..Default::default() }, ship.towing);
        }
        // Somebody is waiting for it (`goal: {take: …, to: …}`): there, and wait beside them.
        let home = st.goal.and_then(|g| Some(super::tactics::Goal { group: g.to?, ..g }));
        if let Some(home) = home.and_then(|g| super::tactics::objective(w, me, &g)).and_then(|h| w.get(h)) {
            let (pitch, yaw, roll, ahead) = steer_towards(ship, home.position);
            let room = w.shapes[home.class.0 as usize].radius + w.shapes[ship.class.0 as usize].radius + 60.0;
            let gap = (ship.position.distance(home.position) - room).max(0.0);
            let speed = (gap * 0.3).min(top_speed(w, ship) * 0.25) * ((ahead - 0.8) / 0.2).clamp(0.1, 1.0);
            return (Controls { pitch, yaw, roll, hold_speed: Some(speed), ..Default::default() }, ship.towing);
        }
        // Haul the prize away from the fight to a point `escape` from where it was
        // grabbed, then jump out with it. Haul gently: the tractor can only drag the
        // prize so fast, and outrunning the beam would drop it.
        let from = *st.anchor.get_or_insert(ship.position);
        // (Where only jump points lead out it goes there at once: the way may lie back past
        // the place it came from.)
        let far = w.jump_bound(me) || ship.position.distance(from) >= p.escape;
        let mut c = retreat(w, me, far);
        c.afterburner = false;
        c.hold_speed = c.hold_speed.map(|v| v.min(top_speed(w, ship) * 0.2));
        return (c, ship.towing);
    }
    st.anchor = None;
    if st.fetcher {
        // Nothing to fetch just now: it waits where it is.
        let Some(id) = st.fetch.filter(|m| w.get(*m).is_some()) else {
            return (Controls { hold_speed: Some(0.0), ..Default::default() }, None);
        };
        return (pull(w, ship, id), Some(id));
    }
    // One sent for something in particular waits near it until it has been stopped.
    if let Some(g) = st.goal.filter(|g| g.kind == super::tactics::GoalKind::Take) {
        let Some((id, o)) = super::tactics::objective(w, me, &g).and_then(|o| w.get(o).map(|s| (o, s))) else {
            return (Controls { hold_speed: Some(0.0), ..Default::default() }, None);
        };
        if o.disabled {
            return (pull(w, ship, id), Some(id));
        }
        // One with a ship to bring things to takes the cargo meanwhile: a container of any of the
        // craft it was sent for, or one that has come loose.
        if g.to.is_some() || g.cargo {
            let group = w.groups.get(g.group);
            let theirs = |x: &Ship| x.mount.is_none_or(|(hub, _, _)| group.is_some_and(|v| v.contains(&hub)));
            let container = w
                .live_ids()
                .into_iter()
                .filter_map(|c| w.get(c).map(|x| (c, x)))
                .filter(|(_, x)| w.rules.ship(x.class).towable && w.rules.hostile(ship.faction, x.faction) && theirs(x))
                .filter(|(c, _)| !w.ships.iter().any(|x| x.alive && x.towing == Some(*c)))
                .map(|(c, x)| (c, x.position.distance_squared(ship.position)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((c, _)) = container {
                return (pull(w, ship, c), Some(c));
            }
        }
        let (pitch, yaw, roll, _) = steer_towards(ship, o.position);
        let far = ship.position.distance(o.position) - 600.0;
        let speed = (o.velocity.length() + far * 0.3).clamp(0.0, top_speed(w, ship));
        return (Controls { pitch, yaw, roll, hold_speed: Some(speed), ..Default::default() }, Some(id));
    }
    let Some(prize) = nearest_prize(w, me, p.range.max(5000.0)) else {
        return (Controls::default(), None);
    };
    let _ = st;
    (pull(w, ship, prize), Some(prize))
}

/// Controls that bring `ship` within reach of its tractor beam to `prize` and switch the
/// beam on; it then stays there, holding it.
fn pull(w: &World, ship: &Ship, prize: ShipId) -> Controls {
    let reach = ship.system(SystemKind::Tractor).map(|(_, s)| w.rules.system(s.id).range).unwrap_or(0.0);
    let to = w.ships[prize.index as usize].position;
    let dist = to.distance(ship.position);
    let (pitch, yaw, roll, _) = steer_towards(ship, to);
    let max = top_speed(w, ship);
    // (A ship as big as its beam is long is held from just outside its hull.)
    let big = w.ships[prize.index as usize].tugs_needed > 0;
    let radius = |s: &Ship| w.shapes[s.class.0 as usize].radius;
    let near = if big { radius(&w.ships[prize.index as usize]) + radius(ship) + 40.0 } else { reach * 0.4 };
    let mut speed = (dist - near).max(0.0);
    if w.rules.flight.collision.crash > 0.0 {
        // Ramming it would be the end of it: no faster than the engines can still stop (v² = 2·a·s,
        // with a third of them in hand), and on top of that as fast as it drifts away.
        let brakes = w.rules.ship(ship.class).acceleration * 0.66;
        let away = w.ships[prize.index as usize].velocity.dot((to - ship.position).normalize_or_zero());
        speed = speed.min((2.0 * brakes * speed).sqrt()) + away;
    }
    let mut c = Controls { pitch, yaw, roll, hold_speed: Some(speed.clamp(0.0, max)), ..Default::default() };
    c.requests.tractor = ship.towing.is_none() && dist <= reach * 0.9 && ship.target == Some(prize);
    c
}

/// Escort: formation on the leader (a tug) at `st.offset`; any hostile within `range`
/// of the leader or of us is attacked instead, and the escort returns to its slot when
/// the threat is gone. Without a leader (it was destroyed) the escort just fights.
fn escort(w: &World, me: ShipId, st: &mut AiState, p: &Params, skill: &Skill) -> (Controls, Option<ShipId>) {
    let ship = w.get(me).expect("think only visits live ships");
    let leader = st.leader.and_then(|l| w.get(l));
    let threat = targeting::nearest_hostile(w, me).filter(|t| {
        let at = w.ships[t.index as usize].position;
        match leader {
            Some(l) => at.distance(l.position) < p.range || at.distance(ship.position) < p.range,
            None => true,
        }
    });
    match (threat, leader) {
        (Some(t), _) => (attack(w, me, t, st, p, skill), Some(t)),
        (None, Some(l)) => {
            if let Some(c) = avoid(w, me) {
                return (c, None);
            }
            let slot = formation_slot(w, ship, l, st.offset);
            (fly_to_slot(w, ship, l, slot), None)
        }
        (None, None) => (Controls::default(), None),
    }
}

/// Travel: straight on (at `speed` of top speed) from where the state began; after
/// `range`, jump out. A supply ship making for its hyperspace point.
fn travel(w: &World, me: ShipId, st: &mut AiState, p: &Params) -> Controls {
    let ship = w.get(me).expect("think only visits live ships");
    let from = *st.anchor.get_or_insert(ship.position);
    let mut c = Controls { hold_speed: Some(top_speed(w, ship) * p.speed), ..Default::default() };
    // Where the battle has jump points it makes for the one its course was laid for, chosen
    // once: the nearest to where the course ends.
    if w.jump_bound(me) {
        let end = from + ship.forward() * p.range;
        let there = *st.exit.get_or_insert_with(|| w.way_out(me, end).unwrap_or(end));
        let there = if w.sky_exit().is_some() { w.way_out(me, end).unwrap_or(there) } else { there };
        make_for(w, me, there, &mut c);
        return c;
    }
    c.requests.hyperspace = ship.position.distance(from) >= p.range
        && ship.hyperspace.is_none()
        && ship.efficiency(SystemKind::Hyperdrive) > 0.0;
    c
}

/// Steers for the way out at `there` and starts the hyperdrive on reaching it, slowing down so
/// as not to fly through before the countdown ends.
fn make_for(w: &World, me: ShipId, there: Vec3, c: &mut Controls) {
    let ship = w.get(me).expect("think only visits live ships");
    // Its own way out, not another it happens to pass (a convoy starts in the one it came by).
    let radius = w.jump_points.first().map_or(0.0, |j| j.radius);
    let arrived = w.may_jump(me) && (w.sky_exit().is_some() || there.distance(ship.position) <= radius);
    let there = if there.distance(ship.position) < 50.0 { ship.position + ship.forward() * 100.0 } else { there };
    let ahead;
    (c.pitch, c.yaw, c.roll, ahead) = steer_towards(ship, there);
    if arrived {
        c.hold_speed = c.hold_speed.map(|v| v.min(100.0));
        c.requests.hyperspace = ship.hyperspace.is_none() && ship.efficiency(SystemKind::Hyperdrive) > 0.0;
    } else {
        // It comes round first: speed along the wrong course only carries it past. A tug with
        // its load all but stops to turn, and everybody slows down for the last stretch.
        let share = match ship.towing.is_some() {
            true => ((ahead - 0.8) / 0.2).clamp(0.05, 1.0),
            false if ahead < 0.8 => 0.4,
            false => 1.0,
        };
        let near = ((there.distance(ship.position) - radius * 0.5) * 0.4).max(100.0);
        c.hold_speed = c.hold_speed.map(|v| (v * share).min(near));
    }
}

/// How a craft with `glide` flies a manoeuvre: it goes where it wants while the nose does as it
/// likes. In a fight it hangs at its distance and slides round the target; hit, it is suddenly
/// off to one side; running away it keeps its face to whoever follows.
fn glide(w: &World, me: ShipId, st: &AiState, m: Manoeuvre, p: &Params, target: Option<ShipId>, c: &mut Controls) {
    let ship = w.get(me).expect("think only visits live ships");
    if !w.rules.ship(ship.class).glide {
        return;
    }
    let top = top_speed(w, ship);
    // Two directions across `ahead`, which turn smoothly as it turns.
    let across = |ahead: Vec3| {
        let side = ahead.cross(if ahead.y.abs() < 0.95 { Vec3::Y } else { Vec3::X }).normalize_or(Vec3::X);
        (side, side.cross(ahead))
    };
    let foe = target.and_then(|t| w.get(t));
    let mut want = match (m, foe) {
        (Manoeuvre::Attack, Some(t)) => {
            let to = t.position - ship.position;
            let ahead = to.normalize_or(ship.forward());
            // From full speed towards it, through sliding round it, to backing away.
            let closing = ((to.length() - p.keep) / p.keep).clamp(-1.0, 1.0);
            let turn = w.time as f32 * 0.35 + me.index as f32 * 2.4;
            let (side, up) = across(ahead);
            let round = side * turn.cos() + up * turn.sin();
            // It keeps pace with a target that flies away from it.
            // (It slides at a third of its speed, or no gun could follow it.)
            (ahead * closing + round * 0.33 * (1.0 - closing.abs() * 0.8)) * top * p.speed + t.velocity * 0.5
        }
        (Manoeuvre::Evade, _) => {
            // One direction for the whole dodge: from when it began, so that it needs no memory.
            let began = (w.time - st.state_time as f64).round() as f32;
            let turn = (began * 12.9898 + me.index as f32 * 78.233).sin() * 1000.0;
            let (side, up) = across(ship.forward());
            (side * turn.cos() + up * turn.sin()) * top
        }
        (Manoeuvre::Retreat, _) => {
            let after = targeting::nearest_hostile(w, me).and_then(|t| w.get(t));
            let away = match (w.way_out(me, ship.position).filter(|_| p.jump), after) {
                (Some(there), _) => there - ship.position,
                (None, Some(t)) => ship.position - t.position,
                (None, None) => ship.forward(),
            };
            if let Some(t) = after {
                (c.pitch, c.yaw, c.roll, _) = steer_towards(ship, t.position);
            }
            away.normalize_or(ship.forward()) * top
        }
        _ => ship.forward() * c.hold_speed.unwrap_or(0.0),
    };
    // Clear of everything near it, by moving aside rather than by turning.
    let mine = w.shapes[ship.class.0 as usize].radius;
    for o in w.ships.iter().filter(|o| o.alive && o.mount.is_none()) {
        let gap = ship.position - o.position;
        let room = mine + w.shapes[o.class.0 as usize].radius + 60.0 + ship.velocity.length() * 0.6;
        let dist = gap.length();
        if dist > 0.1 && dist < room {
            want += gap / dist * top * 1.5 * (1.0 - dist / room);
        }
    }
    c.glide = Some(want.clamp_length_max(top));
}

/// Stand off: away from what it fears when that is nearer than `keep`, towards it when it is
/// farther than `range`, and between the two slowly on. What it measures from is its goal's
/// ship, else the nearest enemy. The guns are its turrets', which aim for themselves.
fn stand_off(w: &World, me: ShipId, st: &AiState, p: &Params) -> Controls {
    let ship = w.get(me).expect("think only visits live ships");
    let top = top_speed(w, ship) * p.speed;
    let object = st.goal.and_then(|g| super::tactics::objective(w, me, &g));
    let Some(o) = object.or_else(|| targeting::nearest_hostile(w, me)).and_then(|t| w.get(t)) else {
        return Controls { hold_speed: Some(top * 0.2), ..Default::default() };
    };
    let to = o.position - ship.position;
    let far = to.length();
    let (heading, speed) = if far < p.keep {
        (-to, top)
    } else if far > p.range {
        (to, top)
    } else {
        let drift = if p.waits { 0.0 } else { top * 0.2 };
        return Controls { hold_speed: Some(drift), ..Default::default() };
    };
    let (pitch, yaw, roll, _) = steer_towards(ship, ship.position + heading.normalize_or(ship.forward()) * 1000.0);
    Controls { pitch, yaw, roll, hold_speed: Some(speed), ..Default::default() }
}

/// Dock: to a point just off the goal's ship, slowly at the end, and stay there for
/// `duration`. After that the ship leaves by hyperspace. `speed` is the share of its top speed it
/// takes for the way, on top of the other ship's own.
fn dock(w: &World, me: ShipId, st: &mut AiState, p: &Params) -> Controls {
    let ship = w.get(me).expect("think only visits live ships");
    // With several stops to make it takes the goal's ships in turn, each pilot from another one
    // on; else the nearest.
    let object = match p.stops {
        0 | 1 => st.goal.and_then(|g| super::tactics::objective(w, me, &g)),
        _ => st.goal.and_then(|g| super::tactics::in_turn(w, &g, (me.index + st.stops) as usize)),
    };
    let object = object.filter(|_| !st.docked);
    let Some((id, o)) = object.and_then(|id| w.get(id).map(|o| (id, o))) else {
        if p.waits {
            return Controls { hold_speed: Some(0.0), ..Default::default() };
        }
        st.docking = None;
        return retreat(w, me, true);
    };
    let mine = w.shapes[ship.class.0 as usize].radius;
    let shape = &w.shapes[o.class.0 as usize];
    let gap = w.rules.flight.ai.dock_gap;
    let berth = shape.mounts.iter().find(|(n, _, _)| n.as_deref() == Some("dock"));
    // With real docking (`flight.docking`) it makes for the nearest free dock point, its own
    // back or belly towards it.
    let real = w.rules.flight.docking.is_some();
    let own =
        super::docking::points(&w.shapes[ship.class.0 as usize]).iter().map(|(at, _)| at.length()).fold(0.0, f32::max);
    let free = real.then(|| super::docking::berth(w, me, id)).flatten();
    let (point, outwards) = match berth.filter(|_| free.is_none()) {
        None if free.is_some() => {
            let (at, out) = free.expect("just checked");
            (at + out * (own + gap), out)
        }
        Some((_, at, facing)) => {
            let out = o.rotation * facing.normalize_or(Vec3::Y);
            (o.position + o.rotation * *at + out * (mine + gap), out)
        }
        None => {
            let out = (ship.position - o.position).normalize_or(Vec3::Y);
            (o.position + out * (shape.radius + mine + gap), out)
        }
    };
    let far = ship.position.distance(point);
    // From the wrong side it first makes for a point well out, then comes in from there.
    let above = (ship.position - o.position).dot(outwards) > 0.0;
    let aim = if above { point } else { point + outwards * (shape.radius * 1.5 + mine) };
    // Close in, the ship itself is no obstacle.
    st.docking = (above && far < shape.radius * 3.0 + 500.0).then_some(id);
    let held = |a: &Ship, b: ShipId| a.hold.is_some_and(|h| h.by == b && !h.leaving);
    let there = far < gap.max(12.0) * 2.5 || held(ship, id) || held(o, me);
    if there {
        st.alongside += TICK;
        // A stay of no fixed length is drawn on arrival. The world's dice are only read here, not
        // thrown, so that nothing else in the battle changes with it.
        let stay = *st.stay.get_or_insert_with(|| {
            let mut dice = (w.rng ^ (me.index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)).max(1);
            p.duration + (p.duration_most - p.duration).max(0.0) * next_random(&mut dice)
        });
        if st.alongside >= stay {
            st.stops += 1;
            st.docked = st.stops >= p.stops;
            if !st.docked {
                (st.alongside, st.stay) = (0.0, None);
            }
        }
    }
    // The velocity that brings it there: the other ship's own, plus a part of the way that
    // is left a second. The nose follows it; once it is all but nothing the ship keeps still.
    let top = top_speed(w, ship);
    let to = aim - ship.position;
    let want =
        (o.velocity + to.clamp_length_max((far * 0.3).clamp(3.0, (top * p.speed).max(3.0)))).clamp_length_max(top);
    if want.length() < 2.0 {
        return Controls { hold_speed: Some(0.0), ..Default::default() };
    }
    let (pitch, yaw, roll, ahead) = steer_towards(ship, ship.position + want * 100.0);
    // Turning comes before thrust: speed along the wrong course only carries it away.
    Controls { pitch, yaw, roll, hold_speed: Some(want.length() * ahead.max(0.0)), ..Default::default() }
}

/// Home: round to the mouth of its own ship's hangar and in ([`super::docking`]). Without that
/// ship it leaves by hyperspace.
fn go_home(w: &World, me: ShipId, st: &mut AiState, p: &Params) -> Controls {
    let ports = st.port.and_then(|g| w.groups.get(g)).map_or(&[][..], |g| g.as_slice());
    let open =
        |id: &ShipId| w.get(*id).is_some_and(|o| super::docking::hangar(&w.shapes[o.class.0 as usize]).is_some());
    let Some(id) = ports.iter().copied().find(open) else {
        st.docking = None;
        return retreat(w, me, true);
    };
    board(w, me, st, id, p.speed)
}

/// Flies `me` into the hangar of `id`, at up to `speed` of its top speed.
fn board(w: &World, me: ShipId, st: &mut AiState, id: ShipId, speed: f32) -> Controls {
    let ship = w.get(me).expect("think only visits live ships");
    let hangar = w.get(id).and_then(|o| Some((o, super::docking::hangar(&w.shapes[o.class.0 as usize])?)));
    let Some((o, (at, out))) = hangar else { return retreat(w, me, true) };
    let (mouth, out) = (o.position + o.rotation * at, o.rotation * out);
    let mine = w.shapes[ship.class.0 as usize].radius;
    let from = ship.position - mouth;
    // In front of the mouth and near the line out of it? Then in; else to a place out there.
    let ahead = from.dot(out);
    let aside = (from - out * ahead).length();
    let lined_up = ahead > 0.0 && aside < 40.0 + ahead * 0.3;
    let aim = if lined_up { mouth } else { mouth + out * (w.shapes[o.class.0 as usize].radius + 200.0) };
    st.docking = lined_up.then_some(id);
    st.housed = lined_up && from.length() < mine + 30.0;
    let top = top_speed(w, ship);
    let to = aim - ship.position;
    let want = (o.velocity + to.clamp_length_max((to.length() * 0.4).clamp(15.0, (top * speed).max(15.0))))
        .clamp_length_max(top);
    let (pitch, yaw, roll, facing) = steer_towards(ship, ship.position + want * 100.0);
    Controls { pitch, yaw, roll, hold_speed: Some(want.length() * facing.max(0.0)), ..Default::default() }
}

/// Flying home for good (`flight.disabled.flees_after`): to the hangar of a friend, if one is
/// nearer than the nearest jump point, or else out by that.
fn flee(w: &World, me: ShipId, st: &mut AiState) -> Controls {
    let ship = w.get(me).expect("think only visits live ships");
    let far = |at: Vec3| at.distance(ship.position);
    let berth = refuge(w, me);
    let way = w.way_out(me, ship.position).map(far);
    let engine = ship.efficiency(SystemKind::Hyperdrive) > 0.0;
    match berth {
        // (No jump point needed: it jumps from where it is, if it can.)
        Some(host) if !engine || way.is_some_and(|d| far(w.ships[host.index as usize].position) < d) => {
            board(w, me, st, host, 1.0)
        }
        _ => {
            (st.docking, st.housed) = (None, false);
            retreat(w, me, true)
        }
    }
}

/// The nearest ship of `me`'s side with a hangar that takes in craft.
pub fn refuge(w: &World, me: ShipId) -> Option<ShipId> {
    let ship = w.get(me)?;
    let takes = |id: &ShipId| {
        w.get(*id).is_some_and(|o| {
            o.faction == ship.faction && !o.disabled && super::docking::hangar(&w.shapes[o.class.0 as usize]).is_some()
        })
    };
    let far = |id: &ShipId| w.ships[id.index as usize].position.distance_squared(ship.position);
    w.live_ids().into_iter().filter(|id| *id != me).filter(takes).min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// Weaving flight around `centre`: hard, changing turns at full speed, so a pursuer's
/// guns cannot settle. The pattern is a deterministic function of time and the ship's
/// slot, so a replay repeats it exactly.
fn evade(w: &World, me: ShipId, centre: Vec3) -> Controls {
    let ship = w.get(me).expect("think only visits live ships");
    let class = w.rules.ship(ship.class);
    let phase = w.time as f32 * 0.9 + me.index as f32 * 1.7;
    let mut c = Controls {
        pitch: (phase * 1.3).sin(),
        yaw: (phase * 0.7).cos(),
        roll: (phase * 0.5).sin() * 0.6,
        hold_speed: Some(top_speed(w, ship)),
        ..Default::default()
    };
    if class.vct {
        c.slide = Vec2::new((phase * 2.1).sin(), (phase * 1.7).cos());
    }
    // Do not wander off: steer back when far from the centre.
    if ship.position.distance(centre) > 1500.0 {
        let (p, y, r, _) = steer_towards(ship, centre);
        (c.pitch, c.yaw, c.roll) = (p, y, r);
    }
    c
}

/// Running away: away from the nearest hostile at full speed (burning while energy
/// lasts), starting the hyperdrive when `jump` is set and the ship has one. Where only jump
/// points lead out, it runs for the nearest instead.
pub(super) fn retreat(w: &World, me: ShipId, jump: bool) -> Controls {
    let ship = w.get(me).expect("think only visits live ships");
    let class = w.rules.ship(ship.class);
    if let Some(there) = jump.then(|| w.way_out(me, ship.position)).flatten() {
        let mut c = Controls { hold_speed: Some(top_speed(w, ship)), ..Default::default() };
        make_for(w, me, there, &mut c);
        // (A capital ship that burns would only swing round its way out in wide circles.)
        c.afterburner = !w.may_jump(me) && ship.energy > 0.2 * class.energy && ship.tugs_needed == 0;
        if ship.towing.is_some() {
            // Gently, or it swings wide round its load and never gets there.
            c.afterburner = false;
            c.hold_speed = c.hold_speed.map(|v| v.min(top_speed(w, ship) * 0.2));
        }
        return c;
    }
    let away = match targeting::nearest_hostile(w, me) {
        Some(t) => {
            ship.position + (ship.position - w.ships[t.index as usize].position).normalize_or(ship.forward()) * 1000.0
        }
        None => ship.position + ship.forward() * 1000.0,
    };
    let (pitch, yaw, roll, _) = steer_towards(ship, away);
    let mut c = Controls { pitch, yaw, roll, hold_speed: Some(top_speed(w, ship)), ..Default::default() };
    c.afterburner = ship.energy > 0.2 * class.energy && ship.tugs_needed == 0;
    c.requests.hyperspace = jump && ship.hyperspace.is_none() && ship.efficiency(SystemKind::Hyperdrive) > 0.0;
    c
}

/// The wingmen `leader` still has, in ship order.
pub fn wingmen(w: &World, leader: ShipId) -> Vec<ShipId> {
    let led = |s: &Ship| {
        s.alive && matches!(&s.pilot, Pilot::Ai(a) if a.behaviour == Behaviour::Wingman && a.leader == Some(leader))
    };
    (0..w.ships.len()).filter(|i| led(&w.ships[*i])).map(|i| w.id_of(i)).collect()
}

/// Gives the wingmen led by `leader` a new order: all of them, or only `who`. Returns how
/// many got it; a tractor order goes only to craft with a working tractor beam.
pub fn order_wingmen(w: &mut World, leader: ShipId, order: WingOrder, who: Option<ShipId>) -> usize {
    let mut n = 0;
    let target = w.get(leader).and_then(|l| l.target);
    let helpless = target.filter(|t| w.get(*t).is_some_and(|s| s.disabled));
    for id in wingmen(w, leader).into_iter().filter(|id| who.is_none_or(|x| x == *id)) {
        let s = &mut w.ships[id.index as usize];
        if order == WingOrder::Tractor && s.efficiency(SystemKind::Tractor) <= 0.0 {
            continue;
        }
        if let Pilot::Ai(state) = &mut s.pilot {
            state.order = if order == WingOrder::Ignore { WingOrder::FireAtWill } else { order };
            state.ignoring = target.filter(|_| order == WingOrder::Ignore);
            state.cleared = helpless.filter(|_| order == WingOrder::AttackMyTarget);
            state.order_time = 0.0;
            state.retarget_clock = 0.0;
            n += 1;
        }
    }
    n
}

/// Orders `leader`'s wingmen into the next formation of the campaign's list (after the
/// last one ordered, or the first). Each wingman takes the next slot, in ship order, and
/// is told to form up. Returns the new formation's id, or `None` with no formations or
/// no wingmen.
pub fn next_formation(w: &mut World, leader: ShipId) -> Option<String> {
    let list = &w.rules.formations;
    if list.is_empty() {
        return None;
    }
    let at = w.wing_formation.as_ref().and_then(|id| list.iter().position(|f| &f.id == id));
    let f = list[at.map_or(0, |i| (i + 1) % list.len())].clone();
    let mut k = 0;
    for s in w.ships.iter_mut().filter(|s| s.alive) {
        if let Pilot::Ai(state) = &mut s.pilot {
            if state.behaviour == Behaviour::Wingman && state.leader == Some(leader) {
                state.offset = f.slot(k);
                state.order = WingOrder::Formation;
                k += 1;
            }
        }
    }
    if k == 0 {
        return None;
    }
    w.wing_formation = Some(f.id.clone());
    Some(f.id)
}

/// Which beam mount the pilot changes to, at most every `flight.ai.gun_every`; `None` keeps
/// the one selected (the original's `0x5853b8`, flight README §5.1, verified). A clever
/// pilot (intelligence 75 %, flying 25 %) takes a beam preferred at this range; failing
/// that, a second roll picks among the others, each replacing the one before with 33 %.
fn choose_gun(w: &World, ship: &Ship, st: &mut AiState, dist: f32) -> Option<usize> {
    let ai = &w.rules.flight.ai;
    st.gun_clock -= TICK;
    if st.gun_clock > 0.0 {
        return None;
    }
    st.gun_clock = ai.gun_every;
    let class = w.rules.ship(ship.class);
    let zone = usize::from(dist > ai.gun_split);
    let wits = st.pilot.map_or(0.25, |p| (0.75 * p.intelligence + 0.25 * p.flying) / 100.0);
    // Mounts that can still fire and are used as `want` at this range, in mount order.
    let of = |want: GunUse| {
        (0..class.beams.len()).filter(move |&k| {
            w.rules.beam(class.beams[k]).ai_use[zone] == want
                && super::combat::mount_rate(&w.rules, class, ship, k) > 0.0
        })
    };
    if let Some(k) = of(GunUse::Preferred).next() {
        if next_random(&mut st.rng) < wits {
            return Some(k);
        }
    }
    let mut pick = None;
    for k in of(GunUse::Normal) {
        if pick.is_none() || next_random(&mut st.rng) < 0.33 {
            pick = Some(k);
        }
    }
    pick.filter(|_| next_random(&mut st.rng) < wits)
}

/// How badly off a craft is, 0 (sound) to 3: a point for a scratched hull, two for less
/// than half of it, and one for shields that are not full. The original's status report
/// picks its words this way (`0x4017fa`, verified).
pub fn condition_level(w: &World, id: ShipId) -> usize {
    let s = &w.ships[id.index as usize];
    let c = w.rules.ship(s.class);
    let hull = if s.hull < 0.5 * c.hull { 2 } else { usize::from(s.hull < c.hull) };
    hull + usize::from(s.shield_fore + s.shield_aft < 2.0 * s.shield_max)
}

/// One status line per wingman of `leader` (or for `who` alone): name, hull, shields and
/// current order.
pub fn wing_status(w: &World, leader: ShipId, who: Option<ShipId>) -> Vec<String> {
    let mut out = Vec::new();
    for id in wingmen(w, leader).into_iter().filter(|id| who.is_none_or(|x| x == *id)) {
        let s = &w.ships[id.index as usize];
        let Pilot::Ai(state) = &s.pilot else { continue };
        let c = w.rules.ship(s.class);
        let pct = |v: f32, max: f32| if max > 0.0 { (100.0 * v / max).round().clamp(0.0, 100.0) } else { 0.0 };
        let order = match state.order {
            WingOrder::Formation => "IN FORMATION",
            WingOrder::AttackMyTarget => "ATTACKING YOUR TARGET",
            WingOrder::FireAtWill | WingOrder::Ignore => "ENGAGING",
            WingOrder::Cover => "COVERING YOU",
            WingOrder::Evasive => "EVADING",
            WingOrder::Retreat => "RETREATING",
            WingOrder::Tractor => "HOLDING YOUR TARGET",
        };
        out.push(format!(
            "{}: HULL {:.0}% SHIELDS {:.0}% {}{}",
            s.name.to_uppercase(),
            pct(s.hull, c.hull),
            pct(s.shield_fore + s.shield_aft, 2.0 * s.shield_max),
            order,
            if s.disabled { " - DISABLED" } else { "" }
        ));
    }
    out
}

/// Whether a pilot with a chance to fire a missile takes it ([`AiState::missile_use`]). The dice
/// are only thrown for one that saves them, so that everybody else's battles stay the same.
fn spends_missile(st: &mut AiState) -> bool {
    st.missile_use >= 1.0 || next_random(&mut st.rng) < st.missile_use
}

#[cfg(test)]
mod tests;
