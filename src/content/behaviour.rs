//! # Behaviours: AI state machines as data
//!
//! A behaviour is a small **state machine** for one ship. Each state runs one built-in
//! **manoeuvre** with parameters; **transitions** move between states when a condition
//! (the [`crate::script`] language, object context) becomes true. A **skill** line sets
//! how well the pilot aims and how fast it reacts.
//!
//! ```yaml
//! behaviours:
//!   scout_saucer:
//!     start: engage
//!     states:
//!       engage: {do: attack, range: 2km, fire_cone: 4, burst: 1.2s, pause: 1.4s}
//!       evade: {do: evade, duration: 3s}
//!       flee: {do: retreat, jump: true}
//!     transitions:
//!       - {from: engage, to: evade, when: "hit_recently(0.5s) and random(0.3)"}
//!       - {from: evade, to: engage, when: "time_in_state > 3s"}
//!       - {from: "*", to: flee, when: "hull < 20% and difficulty >= captain"}
//!     skill: {aim: 0.4, reaction: 0.9s}
//!     prefer: {player: 1.5, class:comet: 2}   # chase the player over a nearer wingman
//!     variants:                        # per difficulty level: only what differs
//!       cadet: {skill: {aim: 0.2, reaction: 1.4s}}
//! ```
//!
//! Transitions are tried in order; the first whose `from` matches the current state
//! (`*` matches any) and whose condition holds wins.
//!
//! ## Scripted states (Tier 2)
//!
//! A state can hand its decisions to a script function ([`crate::script::stmt`]):
//!
//! ```yaml
//! behaviours:
//!   ace:
//!     vars: [phase, hits]               # object variables the script keeps
//!     start: duel
//!     states:
//!       duel: {do: script, call: "scripts/ace.ois:duel", every: 0.5s, fly: attack, range: 2km}
//!       berserk: {do: attack, range: 1km}
//! ```
//!
//! While in the state the ship flies the `fly:` manoeuvre (with the state's usual
//! parameters), and every `every` seconds the function runs in the object context: it
//! asks the same queries as conditions, plus `var(name)`, and may `goto(state)`,
//! `set_var(name, value)` and `message(text)`. Everything — the file, the function, every
//! state and variable it names — is checked when the rules load.

use super::schema::{Get, Unit};
use crate::script::stmt::Library;
use crate::script::{self, object::MAX_VARS, Expr, Schema};
use std::sync::Arc;

/// Index of a [`BehaviourDef`] in the ruleset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BehaviourId(pub u16);

/// The built-in manoeuvres a state can run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manoeuvre {
    /// Do nothing (parked ships, stations without guns).
    Idle,
    /// Fly a slow circle (practice targets).
    Circle,
    /// Patrol a circle of `range` around the spawn point.
    Patrol,
    /// Pursue and shoot the target.
    Attack,
    /// Weave unpredictably for `duration`.
    Evade,
    /// Run from the nearest threat; `jump: yes` starts the hyperdrive.
    Retreat,
    /// Stay put and turn guns on anything hostile in `range` (stations, turrets).
    Turret,
    /// Find a disabled enemy, tractor it and jump out with it (tugs).
    Tow,
    /// Fly in formation on the leader the mission gives (a tug), and attack any hostile
    /// that comes within `range` of it or of us; back into formation when it is gone.
    Escort,
    /// Fly straight on for `range` from where the state began, then jump out (a supply
    /// ship making for its hyperspace point).
    Travel,
    /// Wait; when a hostile comes within `range`, detonate (the first missile rack is
    /// the warhead: its proximity damage, falling off over four times its proximity
    /// radius, at least 100 m).
    Mine,
    /// Keep between `keep` and `range` metres from the goal's ship, or from the nearest enemy:
    /// a big ship lets its turrets do the fighting and its distance the defending.
    StandOff,
    /// Come alongside the goal's ship (its `dock` attachment point, or its near side), stay
    /// for `duration` and leave by hyperspace: boarding parties and transports.
    Dock,
    /// Fly into the hangar of the ship it belongs to (a mission role's `home:`), and so out of
    /// the battle; by hyperspace when that ship is gone.
    Hangar,
    /// Stay where it is, engines idle.
    Hold,
    /// Fly through the points of the mission's `path:`; without one, to the goal's ship or
    /// the order's place; with neither, straight on.
    Path,
}

impl Manoeuvre {
    fn parse(s: &str) -> Option<Manoeuvre> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "idle" => Manoeuvre::Idle,
            "circle" => Manoeuvre::Circle,
            "patrol" => Manoeuvre::Patrol,
            "attack" => Manoeuvre::Attack,
            "evade" => Manoeuvre::Evade,
            "retreat" => Manoeuvre::Retreat,
            "turret" => Manoeuvre::Turret,
            "tow" => Manoeuvre::Tow,
            "escort" => Manoeuvre::Escort,
            "travel" => Manoeuvre::Travel,
            "mine" => Manoeuvre::Mine,
            "stand_off" => Manoeuvre::StandOff,
            "dock" => Manoeuvre::Dock,
            "hangar" => Manoeuvre::Hangar,
            "hold" => Manoeuvre::Hold,
            "path" => Manoeuvre::Path,
            _ => return None,
        })
    }
}

/// Manoeuvre parameters. Each manoeuvre reads the ones it needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    /// Attack: distance at which to open fire; patrol: radius; turret: reach, metres.
    pub range: f32,
    /// Half-angle off the aim point inside which guns fire, degrees.
    pub fire_cone: f32,
    /// Seconds of firing, then seconds of holding fire (fire discipline).
    pub burst: f32,
    pub pause: f32,
    /// Evade: how long, seconds. Dock: the stay, at least.
    pub duration: f32,
    /// Dock: the stay at most (`duration: [3min, 5min]`), drawn by each craft as it comes alongside.
    pub duration_most: f32,
    /// Dock: how many of the goal's ships it stays alongside, one after the other.
    pub stops: u32,
    /// Dock: it keeps still when it has nowhere to dock, or has been everywhere, instead of
    /// leaving by hyperspace (another state takes it on from there).
    pub waits: bool,
    /// Turret: with engines and no goal it makes for its target, instead of keeping its course.
    pub closes: bool,
    /// Turret of a big ship: first of all the enemy she has orders to attack, when it is in reach.
    pub ordered: bool,
    /// Fraction of top speed to fly at.
    pub speed: f32,
    /// Seconds between missile launches (0 = never fire missiles).
    pub missile_interval: f32,
    /// Launch missiles only within this distance, metres (0 = 2.5 × `range`, at least
    /// 2 km).
    pub missile_range: f32,
    /// Retreat: start the hyperdrive.
    pub jump: bool,
    /// Retreat: not before it is this far from where it turned to run, metres.
    pub jump_beyond: f32,
    /// Retreat: it goes on shooting at whoever is nearest.
    pub fighting: bool,
    /// Tow: how far to haul the prize from where it was grabbed before jumping out.
    pub escape: f32,
    /// Attack: break off when closer than this, metres (0 = the engine's
    /// `120 m + 0.15 × max_speed`; the original's 250 m).
    pub break_off: f32,
    /// Attack: the pilot's own missile lock (the original's AI): a timer starts while the
    /// aim point is within this many degrees on both axes, and missiles may fire during
    /// the sensor's lock time after it started. 0 = fire only on a full sensor lock.
    pub lock_cone: f32,
    /// With `lock_cone`: the chance per tick that a ready missile is fired (the original's
    /// 5 + 2 × level %).
    pub missile_chance: f32,
    /// Attack: seconds a break-off lasts before the pilot comes round again (2). With
    /// `reengage_beyond`, the time after which a 25 % roll may end it at any range (the
    /// original's 5,000 − 500 × level ms).
    pub break_time: f32,
    /// Attack, the original's break-off (flight README §10, verified): it ends only when its
    /// manoeuvre (`break_manoeuvre` seconds) ends — then the pilot comes round if the target
    /// is farther than this, or after `break_time` with `reengage_chance`, else flies
    /// another break-off. 0 = the engine's fixed `break_time`.
    pub reengage_beyond: f32,
    pub reengage_chance: f32,
    pub break_manoeuvre: f32,
    /// Attack: a radio call on breaking off (`break_call: {chance, from_level, line, text}`):
    /// with `chance`, from difficulty level `from_level`, and only when the target is not
    /// the player's craft.
    pub break_call: Option<RadioCall>,
    /// Attack: what the pilot does once it is close (`close:`), and for `tail` the
    /// distance it keeps, metres.
    pub close: Close,
    pub keep: f32,
    /// Attack: at most this fraction of its top speed while the target is more than 60°
    /// off the nose (`turn_speed:`): slower turns are tighter.
    pub turn_speed: f32,
    /// Attack: a break-off ends as soon as the target is farther than this, metres
    /// (`come_about:`; 0 = only after `break_time`).
    pub come_about: f32,
    /// Turret: the original's turret fire control (`aim:`), or the engine's.
    pub turret: TurretParams,
}

/// What an attacking pilot does when it gets close to its target (`close:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Close {
    /// Flies on past it and comes round again (the original's way).
    #[default]
    Pass,
    /// Cautious: turns away before it gets there.
    TurnAway,
    /// Matches its speed and stays behind it.
    Tail,
}

/// How far a pilot goes for its goal and its formation (`tactics:`; see
/// [`crate::sim::tactics`]). Metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tactics {
    /// With a goal: an enemy nearer than this is worth turning on.
    pub respond: f32,
    /// With a goal: how far from its object a fight may drift before the pilot goes back.
    pub leash: f32,
    /// In a flight: an enemy nearer than this breaks the formation.
    pub break_at: f32,
    /// …and with none nearer than this it forms up again.
    pub rejoin_at: f32,
    /// Against a capital ship: shoot its modules off first (guns, then the rest), and the hull
    /// only when none is left. (Stations are attacked as they always were.)
    pub modules_first: bool,
}

impl Default for Tactics {
    fn default() -> Self {
        Tactics { respond: 2000.0, leash: 3000.0, break_at: 2000.0, rejoin_at: 4000.0, modules_first: false }
    }
}

impl Tactics {
    fn parse(g: Get) -> Tactics {
        let d = Tactics::default();
        let dist = |k: &str, d: f32| g.qty(k, Unit::Distance).unwrap_or(d).max(0.0);
        let break_at = dist("break_at", d.break_at);
        Tactics {
            respond: dist("respond", d.respond),
            leash: dist("leash", d.leash),
            break_at,
            // Never nearer than the breaking distance, or a pilot would do both at once.
            rejoin_at: dist("rejoin_at", d.rejoin_at).max(break_at),
            modules_first: g.bool("modules_first").unwrap_or(false),
        }
    }
}

/// A radio call (`{chance, from_level, line, text}`): a voice line (`line`, from the
/// speaker's voice set) and/or a text for the message display, said with `chance` from
/// difficulty level `from_level` on. `Copy` with a fixed-size line name keeps `Params`
/// `Copy`; names are short ids.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadioCall {
    pub chance: f32,
    pub from_level: usize,
    pub line: Option<ShortName>,
    pub text: Option<ShortName>,
}

/// A short id or text stored inline (at most 32 bytes), so the structs holding it stay
/// `Copy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortName {
    bytes: [u8; 32],
    len: u8,
}

impl ShortName {
    /// Stores `s`, cut to what fits.
    pub fn new(s: &str) -> ShortName {
        let mut bytes = [0u8; 32];
        // Cut at a character boundary so the stored bytes stay valid UTF-8.
        let mut n = s.len().min(32);
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        bytes[..n].copy_from_slice(&s.as_bytes()[..n]);
        ShortName { bytes, len: n as u8 }
    }
    /// The name as text.
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or("")
    }
}

impl RadioCall {
    fn parse(g: Get) -> RadioCall {
        RadioCall {
            chance: g.qty("chance", Unit::Fraction).unwrap_or(1.0).clamp(0.0, 1.0),
            from_level: g.num("from_level").unwrap_or(0.0).max(0.0) as usize,
            line: g.str("line").map(ShortName::new),
            text: g.str("text").map(ShortName::new),
        }
    }
}

/// How a `turret` state aims and fires (`aim:` and the keys beside it). The original's
/// station and freighter turrets (flight README §8.6, §8.8; notes/re/unknowns-2026-11.md
/// §6, verified) come in two kinds:
///
/// - **fixed**: leads fully with the beam's speed; when a roll on its accuracy fails and
///   the target is beyond `miss_beyond`, it aims up to `miss` to one side along the
///   target's x or y axis; fires only when the aim lies within its arc (`turret_arc`);
/// - **gimballed**: leads as if its shot flew at `lead_speed`, with no error at all, and
///   only at targets in front of the mount.
///
/// Both fire one shot per `interval` (+ up to `interval_jitter` at random), optionally only
/// with a clear `line_of_sight`, and with `free_fire` pay no energy.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TurretParams {
    pub aim: TurretAim,
    /// Gimballed: the shot speed the lead assumes, m/s (the original's 2,000).
    pub lead_speed: f32,
    /// Fixed: the accuracy band a turret rolls once, percent (`accuracy: [40, 75]`).
    pub accuracy: [f32; 2],
    /// Fixed: take the accuracy from the pilot's record instead (`accuracy: pilot`),
    /// times this factor (`accuracy_factor`); 25 with no record.
    pub accuracy_from_pilot: bool,
    pub accuracy_factor: f32,
    /// With `accuracy: pilot`: the accuracy band rolled when there is no pilot record
    /// (`accuracy_unpiloted: [50, 75]`; default 25).
    pub accuracy_unpiloted: [f32; 2],
    /// Subtracted from the accuracy, a band rolled once per turret (`accuracy_minus:
    /// [5, 15]`, the original's `S − rand[5, 15)`).
    pub accuracy_minus: [f32; 2],
    /// Fixed: the largest sideways miss, metres, and the distance below which it does
    /// not miss.
    pub miss: f32,
    pub miss_beyond: f32,
    /// Seconds between shots (0: the `burst`/`pause` cycle); `interval_from_rate`: one
    /// shot per beam `rate_of_fire` (`interval: rate_of_fire`).
    pub interval: f32,
    pub interval_jitter: f32,
    pub interval_from_rate: bool,
    /// Fire only when the line ahead (5 km) meets nothing, the target, or another side.
    pub line_of_sight: bool,
    /// Shots draw no energy and ignore the mounts' own cooldown.
    pub free_fire: bool,
    /// Missile turrets: seconds a target must stay in the arc before the first launch.
    pub lock_time: f32,
}

/// A `turret` state's kind of aim (`aim:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TurretAim {
    /// The engine's: the skill's aim error, bursts and pauses.
    #[default]
    Engine,
    /// The original's fixed turret.
    Fixed,
    /// The original's gimballed turret.
    Gimballed,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            range: 2000.0,
            fire_cone: 5.0,
            burst: 1.5,
            pause: 1.0,
            duration: 3.0,
            duration_most: 0.0,
            stops: 1,
            waits: false,
            closes: false,
            ordered: false,
            speed: 1.0,
            missile_interval: 10.0,
            missile_range: 0.0,
            jump: false,
            jump_beyond: 0.0,
            fighting: false,
            escape: 2500.0,
            break_off: 0.0,
            lock_cone: 0.0,
            missile_chance: 1.0,
            break_time: 2.0,
            reengage_beyond: 0.0,
            reengage_chance: 0.25,
            break_manoeuvre: 2.0,
            break_call: None,
            close: Close::Pass,
            keep: 350.0,
            turn_speed: 1.0,
            come_about: 0.0,
            turret: TurretParams {
                lead_speed: 2000.0,
                accuracy: [50.0, 50.0],
                accuracy_factor: 1.0,
                accuracy_unpiloted: [25.0, 25.0],
                miss: 20.0,
                miss_beyond: 200.0,
                ..TurretParams::default()
            },
        }
    }
}

/// One state: a manoeuvre and its parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct StateDef {
    pub name: String,
    pub manoeuvre: Manoeuvre,
    pub params: Params,
    /// `do: script`: the script that decides while the ship flies `manoeuvre`.
    pub script: Option<StateScript>,
}

/// The script hook of a `do: script` state.
#[derive(Debug, Clone, PartialEq)]
pub struct StateScript {
    /// The compiled function (shared: every ship flying the behaviour runs the same one).
    pub program: Arc<script::stmt::Program>,
    /// Seconds between runs (at least one simulation tick).
    pub every: f32,
}

/// How often a scripted state runs its script unless it says (`every:`), seconds.
pub const DEFAULT_SCRIPT_EVERY: f32 = 0.5;

/// A rule for leaving a state.
#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    /// Index of the state it leaves (`None` = any state).
    pub from: Option<usize>,
    pub to: usize,
    pub when: Expr,
}

/// How well the pilot flies and shoots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skill {
    /// 0 = wild, 1 = perfect. The aim error is up to `(1 − aim) × 8°`.
    pub aim: f32,
    /// Seconds between updates of the pilot's picture of the target (and of the aim
    /// error); a slow pilot leads where the target *was* going.
    pub reaction: f32,
    /// The original's aim model instead of `aim` (`accuracy: 50%`): no angle error, but
    /// at each look the lead time is scaled by `accuracy` or by `2 − accuracy`
    /// (half the time each), and a pilot below 50 % who fails a roll aims 15–25 m beside
    /// the target.
    pub accuracy: Option<f32>,
    /// Beyond this distance the pilot aims straight at the target, without lead
    /// (0 = always leads; the original's 1,750 m).
    pub lead_range: f32,
    /// `accuracy: pilot`: the accuracy is the pilot's own (its `PilotStats`; 50 with no
    /// pilot), held to `pilot_clamp` on the easy levels; `accuracy` holds that fallback.
    pub accuracy_from_pilot: bool,
    /// Below some difficulty level the pilot's accuracy is held to a band (the original:
    /// X-COM's own pilots 50–100, everyone else 25 + 10·level … 50 + 10·level).
    pub pilot_clamp: Option<PilotClamp>,
    /// How the pilot turns towards its aim point (`steer:`).
    pub steer: Steer,
    /// `fire_mode: pilot`: near the aim point the pilot fires every mount with the chance
    /// `(intelligence + accuracy) / 2`, otherwise one mount at a time (the original).
    pub fire_mode_from_pilot: bool,
    /// `choose_guns`: the pilot changes beams by range (`ai_near`, `ai_far` of each beam).
    pub choose_guns: bool,
}

/// How an AI pilot turns towards a point (`skill.steer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Steer {
    /// The engine's: a stick of `4 × sin(error)` (soft for small errors, banking).
    #[default]
    Smooth,
    /// The original's (`0x585bf6`, flight README §5, verified): each axis turns at the
    /// error *in degrees* used as radians per second, up to its maximum, which closes a
    /// small error within about a tick; a sluggish frame turns at 6 % of that, unclamped.
    Original,
}

/// `skill.pilot_clamp`: below difficulty level `below_level`, a pilot's accuracy is held
/// to `own` (pilots of the player's faction) or `others` + `per_level × level`, in %.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PilotClamp {
    pub below_level: usize,
    pub own: [f32; 2],
    pub others: [f32; 2],
    pub per_level: f32,
}

/// Two limits, the lower one first, however the file has them.
fn ordered([a, b]: [f32; 2]) -> [f32; 2] {
    [a.min(b), a.max(b)]
}

impl PilotClamp {
    /// The accuracy (%) a pilot with `accuracy` flies with at `level`, `own` side or not.
    pub fn apply(&self, accuracy: f32, level: usize, own: bool) -> f32 {
        if level >= self.below_level {
            return accuracy;
        }
        let [lo, hi] = if own {
            self.own
        } else {
            let up = self.per_level * level as f32;
            [self.others[0] + up, self.others[1] + up]
        };
        // (`clamp` would end the program on limits that make no sense.)
        accuracy.max(lo).min(hi)
    }
}

/// A pilot's record as the AI uses it in battle (the original's pilot record, flight
/// README §9): stats 0–100 and a grade. A scenario gives one with `pilot:`; a ship with
/// none uses [`PilotStats::NONE`] (the original's 50 everywhere) and its class's grade.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PilotStats {
    pub accuracy: f32,
    pub intelligence: f32,
    pub flying: f32,
    pub bravery: f32,
    pub stamina: f32,
    /// For `psi:` beams; `None`: rolled by the pilot's grade when first needed.
    pub psionics: Option<f32>,
    pub grade: Option<u8>,
    /// The pilot's rank, 0 (rookie) upwards (`rank:`; 0 when unset).
    pub rank: Option<u8>,
    /// The pilot's health (`health:`): with `damage.pilot_injury`, hits take it down; at 0
    /// the pilot is unconscious, below 0 dead. `None`: rolled by the rule.
    pub health: Option<f32>,
}

impl PilotStats {
    /// The original's values for a ship with no pilot record.
    pub const NONE: PilotStats = PilotStats {
        accuracy: 50.0,
        intelligence: 50.0,
        flying: 50.0,
        bravery: 50.0,
        stamina: 50.0,
        psionics: None,
        grade: None,
        rank: None,
        health: None,
    };

    /// Parses `pilot: {accuracy: 80, intelligence: 60, flying: 50, bravery: 50, stamina: 50, grade: 1}`.
    pub fn parse(g: Get) -> PilotStats {
        let n = PilotStats::NONE;
        let stat = |k: &str, d: f32| g.num(k).unwrap_or(d).clamp(0.0, 100.0);
        PilotStats {
            accuracy: stat("accuracy", n.accuracy),
            intelligence: stat("intelligence", n.intelligence),
            flying: stat("flying", n.flying),
            bravery: stat("bravery", n.bravery),
            stamina: stat("stamina", n.stamina),
            psionics: g.num("psionics").map(|v| v.clamp(0.0, 100.0)),
            grade: g.num("grade").map(|v| v.clamp(0.0, 255.0) as u8),
            rank: g.num("rank").map(|v| v.clamp(0.0, 255.0) as u8),
            health: g.num("health"),
        }
    }
}

/// A whole number drawn uniformly from `[lo, hi]` with `r` in 0..1 (the original's
/// `lo + rand % (hi − lo + 1)`).
pub fn whole_in(range: [f32; 2], r: f32) -> f32 {
    let (lo, hi) = (range[0].min(range[1]), range[0].max(range[1]));
    (lo + (r * (hi - lo + 1.0)).floor()).min(hi)
}

/// How a generated pilot's rank and maximum health come out (the original's pilot
/// generator `0x40e8b6`, verified): the rank is the last of `rank_roll`'s thresholds a roll
/// of 1–100 reaches; the health is `base` plus the rank times `per_rank`, each a whole
/// number drawn from its range (`(rand % 5 + 1) × rank + rand % 11 + 5`).
#[derive(Debug, Clone, PartialEq)]
pub struct HealthRoll {
    pub base: [f32; 2],
    pub per_rank: [f32; 2],
    pub rank_roll: Vec<f32>,
}

impl HealthRoll {
    /// Parses `{base: [5, 15], per_rank: [1, 5], rank_roll: [0, 41, 61, 81, 96]}`.
    pub fn parse(g: Get) -> HealthRoll {
        let pair = |k: &str, d: [f32; 2]| g.nums(k).filter(|v| v.len() == 2).map_or(d, |v| [v[0], v[1]]);
        HealthRoll {
            base: pair("base", [5.0, 15.0]),
            per_rank: pair("per_rank", [0.0, 0.0]),
            rank_roll: g.nums("rank_roll").unwrap_or_default(),
        }
    }

    /// The rank a roll `r` in 0..1 gives: the last threshold that 1 + floor(100 r) reaches.
    pub fn rank(&self, r: f32) -> usize {
        let roll = whole_in([1.0, 100.0], r);
        self.rank_roll.iter().rposition(|&t| roll >= t).unwrap_or(0)
    }

    /// The maximum health of a pilot of `rank`, from two rolls in 0..1.
    pub fn health(&self, rank: usize, r1: f32, r2: f32) -> f32 {
        whole_in(self.per_rank, r1) * rank as f32 + whole_in(self.base, r2)
    }
}

impl Default for Skill {
    fn default() -> Self {
        Skill {
            aim: 0.5,
            reaction: 0.7,
            accuracy: None,
            lead_range: 0.0,
            accuracy_from_pilot: false,
            pilot_clamp: None,
            steer: Steer::Smooth,
            fire_mode_from_pilot: false,
            choose_guns: false,
        }
    }
}

/// When a pilot uses its ship's systems: each a condition (object context), checked with
/// the transitions. Cloak and ECM are switched to match their condition; while
/// `shields_first` (or else `beams_first`) holds, power is moved one level that way.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SystemsUse {
    pub cloak: Option<Expr>,
    pub ecm: Option<Expr>,
    pub shields_first: Option<Expr>,
    pub beams_first: Option<Expr>,
}

/// What a target preference matches.
#[derive(Debug, Clone, PartialEq)]
pub enum Selector {
    /// The ship flown by the human player.
    Player,
    /// Every ship of a kind (`fighter`, `station`, …).
    Kind(super::rules::ShipKind),
    /// Ships of one class id.
    Class(String),
    /// Ships of one faction id.
    Faction(String),
}

impl Selector {
    /// `player`, a kind name, `class:<id>` or `faction:<id>`.
    pub fn parse(text: &str) -> Result<Selector, String> {
        let t = text.trim();
        if t == "player" {
            return Ok(Selector::Player);
        }
        if let Some(c) = t.strip_prefix("class:") {
            return Ok(Selector::Class(c.trim().to_string()));
        }
        if let Some(f) = t.strip_prefix("faction:") {
            return Ok(Selector::Faction(f.trim().to_string()));
        }
        super::rules::ShipKind::parse(t)
            .map(Selector::Kind)
            .ok_or(format!("prefer: '{t}' is not player, a ship kind, class:<id> or faction:<id>"))
    }
}

/// A complete behaviour.
#[derive(Debug, Clone, PartialEq)]
pub struct BehaviourDef {
    pub id: String,
    pub states: Vec<StateDef>,
    pub start: usize,
    pub transitions: Vec<Transition>,
    pub skill: Skill,
    /// Target preferences: a matching hostile counts as `distance / weight` when the
    /// pilot picks the nearest one, so weight 2 makes it as attractive as one half as far. Weight 0: never picked by the
    /// pilot itself (it still answers fire, and follows orders).
    pub prefer: Vec<(Selector, f32)>,
    /// When to use cloak, ECM and power settings.
    pub systems: SystemsUse,
    /// Object variables (`vars: [phase]`): names for the slots of the pilot's
    /// `AiState::vars`, read with `var(name)` and set by scripts with `set_var`.
    pub vars: Vec<String>,
    /// Jump out when every beam mount is gone (`retreat_when_disarmed:`).
    pub retreat_disarmed: Option<RetreatRule>,
    /// Jump out when a Nova bomb goes off (`retreat_on_nova:`).
    pub retreat_nova: Option<RetreatRule>,
    /// Throw the ship aside when hit (`dodge:`).
    pub dodge: Option<DodgeRule>,
    /// Distances for goals and formations (`tactics:`).
    pub tactics: Tactics,
}

/// Side thrusters that fire when the ship is hit, while it goes on flying and aiming as it
/// was (unlike a transition to `evade`, which turns away). The original's AlienType3 does
/// this (`0x58efac`, flight README §15, verified).
///
/// ```yaml
/// dodge: {chance: 50%, per_level: 5%, every: 0.75s, push: [250, 450], fade: 1.5}
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DodgeRule {
    /// The chance a hit sets it off, plus `per_level` × the difficulty level's index.
    pub chance: f32,
    pub per_level: f32,
    /// At most this often, seconds.
    pub every: f32,
    /// The push, m/s², rolled in this band: left, right, up or down.
    pub push: [f32; 2],
    /// How fast it dies away, per second.
    pub fade: f32,
}

/// A pilot's chance to leave the battle, from its record (the original's retreat rolls,
/// flight README §9, verified): with `b = 100 − Bravery`, `i = 100 − Intelligence` and
/// `s = 100 − Stamina`, the first row whose rank band holds the pilot's rank gives
/// `p = bravery·b + intelligence·i + stamina·s + add` (%), held to `clamp`; a ship with no
/// pilot record rolls `p` in `no_pilot`.
///
/// ```yaml
/// retreat_when_disarmed:
///   to: flee                 # the state to switch to (a retreat with jump: true)
///   every: 5s                # at most this often
///   settle: 5s               # and at least this long after the last change of state
///   rows: [{ranks: [0, 1], bravery: 0.7, add: 40}, {ranks: [2, 2], bravery: 0.6, add: 25}, {ranks: [3, 9], bravery: 0.5}]
///   clamp: [5, 85]
///   no_pilot: [50, 75]
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct RetreatRule {
    /// Index of the state it switches to.
    pub to: usize,
    pub every: f32,
    pub settle: f32,
    pub rows: Vec<RetreatRow>,
    pub clamp: [f32; 2],
    pub no_pilot: [f32; 2],
}

/// One `rows:` entry of a [`RetreatRule`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RetreatRow {
    pub ranks: [u8; 2],
    pub bravery: f32,
    pub intelligence: f32,
    pub stamina: f32,
    pub add: f32,
}

impl RetreatRule {
    /// The chance (0..1) for a pilot record; `None` asks for the `no_pilot` roll, which the
    /// caller makes with `roll` (a number in 0..1).
    pub fn chance(&self, pilot: Option<&PilotStats>, roll: f32) -> f32 {
        let p = match pilot {
            None => self.no_pilot[0] + (self.no_pilot[1] - self.no_pilot[0]) * roll,
            Some(r) => {
                let rank = r.rank.unwrap_or(0);
                let row = self.rows.iter().find(|w| (w.ranks[0]..=w.ranks[1]).contains(&rank));
                let p = row.map_or(0.0, |w| {
                    w.bravery * (100.0 - r.bravery)
                        + w.intelligence * (100.0 - r.intelligence)
                        + w.stamina * (100.0 - r.stamina)
                        + w.add
                });
                p.max(self.clamp[0]).min(self.clamp[1])
            }
        };
        (p / 100.0).clamp(0.0, 1.0)
    }

    fn parse(g: Get, at: &str, states: &[StateDef]) -> Result<RetreatRule, String> {
        let to = g.str("to").ok_or(format!("{at}: needs to: (a state)"))?;
        let to = states.iter().position(|s| s.name.eq_ignore_ascii_case(to)).ok_or(format!("{at}: no state '{to}'"))?;
        let pair = |k: &str, d: [f32; 2]| g.nums(k).filter(|v| v.len() == 2).map(|v| [v[0], v[1]]).unwrap_or(d);
        let rows = g
            .node("rows")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .map(|item| {
                let r = Get(item);
                let ranks =
                    r.nums("ranks").filter(|v| v.len() == 2).map(|v| [v[0] as u8, v[1] as u8]).unwrap_or([0, 255]);
                RetreatRow {
                    ranks,
                    bravery: r.num("bravery").unwrap_or(0.0),
                    intelligence: r.num("intelligence").unwrap_or(0.0),
                    stamina: r.num("stamina").unwrap_or(0.0),
                    add: r.num("add").unwrap_or(0.0),
                }
            })
            .collect();
        Ok(RetreatRule {
            to,
            every: g.qty("every", Unit::Time).unwrap_or(5.0).max(0.0),
            settle: g.qty("settle", Unit::Time).unwrap_or(5.0).max(0.0),
            rows,
            clamp: ordered(pair("clamp", [0.0, 100.0])),
            no_pilot: pair("no_pilot", [50.0, 75.0]),
        })
    }
}

impl BehaviourDef {
    /// The engine's fallback for an armed AI ship whose class names no behaviour:
    /// attack with average skill, evade sometimes when hit.
    pub fn builtin_attack(schema: &Schema) -> BehaviourDef {
        let cond = |t: &str| script::parse_condition(t, schema).expect("built-in conditions are valid");
        BehaviourDef {
            id: "builtin_attack".into(),
            states: vec![
                StateDef {
                    name: "engage".into(),
                    manoeuvre: Manoeuvre::Attack,
                    params: Params::default(),
                    script: None,
                },
                StateDef {
                    name: "evade".into(),
                    manoeuvre: Manoeuvre::Evade,
                    params: Params { duration: 2.5, ..Params::default() },
                    script: None,
                },
            ],
            start: 0,
            transitions: vec![
                Transition { from: Some(0), to: 1, when: cond("hit_recently(0.3s) and random(0.2)") },
                Transition { from: Some(1), to: 0, when: cond("time_in_state > 2.5s") },
            ],
            skill: Skill::default(),
            prefer: Vec::new(),
            systems: SystemsUse::default(),
            vars: Vec::new(),
            retreat_disarmed: None,
            retreat_nova: None,
            dodge: None,
            tactics: Tactics::default(),
        }
    }

    /// The behaviour that flies a mission's `path:` where the rules say nothing
    /// ([`crate::content::orders::BUILTIN_PATH`]).
    pub fn builtin_path() -> BehaviourDef {
        BehaviourDef {
            id: crate::content::orders::BUILTIN_PATH.into(),
            states: vec![StateDef {
                name: "fly".into(),
                manoeuvre: Manoeuvre::Path,
                params: Params::default(),
                script: None,
            }],
            start: 0,
            transitions: Vec::new(),
            skill: Skill::default(),
            prefer: Vec::new(),
            systems: SystemsUse::default(),
            vars: Vec::new(),
            retreat_disarmed: None,
            retreat_nova: None,
            dodge: None,
            tactics: Tactics::default(),
        }
    }

    /// The first state running `m`, if any (wingmen borrow the attack parameters).
    pub fn state_with(&self, m: Manoeuvre) -> Option<&StateDef> {
        self.states.iter().find(|s| s.manoeuvre == m)
    }

    /// Parses a `behaviours:` definition, checking every condition against `schema`
    /// and compiling the scripts of `do: script` states from `scripts`.
    pub fn parse(id: &str, g: Get, schema: &Schema, scripts: &Library) -> Result<BehaviourDef, String> {
        // Object variables first: their names become constants of this behaviour's
        // schema (slot numbers), so `var(phase)` checks the name like any other.
        let vars: Vec<String> = g.list("vars").iter().map(|v| v.to_ascii_lowercase()).collect();
        if vars.len() > MAX_VARS {
            return Err(format!("vars: at most {MAX_VARS} object variables"));
        }
        let mut own = schema.clone();
        for (i, v) in vars.iter().enumerate() {
            if vars[..i].contains(v) || own.constants.iter().any(|(c, _)| c == v) {
                return Err(format!("vars: '{v}' is named twice or is already a name (a difficulty level)"));
            }
            own.constants.push((v.clone(), i as f32));
        }
        let schema = &own;
        let mut states = Vec::new();
        let mut hooks = Vec::new();
        for (name, body) in g.map("states") {
            let sg = Get(body);
            let m = sg.str("do").ok_or(format!("states.{name}: say what it does (do: attack, …)"))?;
            // `do: script` flies its `fly:` manoeuvre (attack unless it says) and runs the
            // script named by `call:`; any other state may not have a `call:`.
            let scripted = m.trim().eq_ignore_ascii_case("script");
            let fly = if scripted { sg.str("fly").unwrap_or("attack") } else { m };
            if !scripted && (sg.str("call").is_some() || sg.str("fly").is_some()) {
                return Err(format!("states.{name}: call: and fly: belong to a do: script state"));
            }
            let manoeuvre = Manoeuvre::parse(fly).ok_or(format!("states.{name}: unknown manoeuvre '{fly}'"))?;
            if scripted {
                let call = sg.str("call").ok_or(format!("states.{name}: do: script needs call: <file>:<function>"))?;
                let program = scripts
                    .compile(call, schema, script::action::OBJECT_ACTIONS, "object")
                    .map_err(|e| format!("states.{name}.call: {e}"))?;
                // At least one 60 Hz tick: a smaller interval could not run more often.
                let every = sg.qty("every", Unit::Time).unwrap_or(DEFAULT_SCRIPT_EVERY).max(1.0 / 60.0);
                hooks.push((states.len(), StateScript { program: Arc::new(program), every }));
            }
            let d = Params::default();
            // `duration:` as two times is a range.
            let time = |t: &String| crate::content::schema::quantity(t, Unit::Time).unwrap_or(0.0).max(0.0);
            let stay = match sg.list("duration").as_slice() {
                [a, b] => Some([time(a).min(time(b)), time(a).max(time(b))]),
                _ => None,
            };
            let params = Params {
                range: sg.qty("range", Unit::Distance).unwrap_or(d.range),
                fire_cone: sg.qty("fire_cone", Unit::Angle).unwrap_or(d.fire_cone).clamp(0.1, 180.0),
                burst: sg.qty("burst", Unit::Time).unwrap_or(d.burst).max(0.0),
                pause: sg.qty("pause", Unit::Time).unwrap_or(d.pause).max(0.0),
                duration: stay.map_or(sg.qty("duration", Unit::Time).unwrap_or(d.duration).max(0.0), |s| s[0]),
                duration_most: stay.map_or(0.0, |s| s[1]),
                stops: sg.num("stops").map_or(d.stops, |n| n.max(1.0) as u32),
                waits: sg.bool("waits").unwrap_or(d.waits),
                closes: sg.bool("closes").unwrap_or(d.closes),
                ordered: sg.bool("ordered").unwrap_or(d.ordered),
                speed: sg.qty("speed", Unit::Fraction).unwrap_or(d.speed).clamp(0.0, 1.0),
                missile_interval: sg.qty("missiles", Unit::Time).unwrap_or(d.missile_interval).max(0.0),
                missile_range: sg.qty("missile_range", Unit::Distance).unwrap_or(d.missile_range).max(0.0),
                jump: sg.bool("jump").unwrap_or(d.jump),
                jump_beyond: sg.qty("jump_beyond", Unit::Distance).unwrap_or(d.jump_beyond).max(0.0),
                fighting: sg.bool("fighting").unwrap_or(d.fighting),
                escape: sg.qty("escape", Unit::Distance).unwrap_or(d.escape).max(0.0),
                break_off: sg.qty("break_off", Unit::Distance).unwrap_or(d.break_off).max(0.0),
                lock_cone: sg.qty("lock_cone", Unit::Angle).unwrap_or(d.lock_cone).clamp(0.0, 180.0),
                missile_chance: sg.qty("missile_chance", Unit::Fraction).unwrap_or(d.missile_chance).clamp(0.0, 1.0),
                break_time: sg.qty("break_time", Unit::Time).unwrap_or(d.break_time).max(0.0),
                reengage_beyond: sg.qty("reengage_beyond", Unit::Distance).unwrap_or(0.0).max(0.0),
                reengage_chance: sg.qty("reengage_chance", Unit::Fraction).unwrap_or(d.reengage_chance).clamp(0.0, 1.0),
                break_manoeuvre: sg.qty("break_manoeuvre", Unit::Time).unwrap_or(d.break_manoeuvre).max(0.1),
                break_call: sg.node("break_call").map(|n| RadioCall::parse(Get(n))),
                close: match sg.str("close") {
                    None | Some("pass") => Close::Pass,
                    Some("turn_away") => Close::TurnAway,
                    Some("tail") => Close::Tail,
                    Some(o) => return Err(format!("states.{name}.close: '{o}' is not pass, turn_away or tail")),
                },
                keep: sg.qty("keep", Unit::Distance).unwrap_or(d.keep).max(50.0),
                turn_speed: sg.qty("turn_speed", Unit::Fraction).unwrap_or(d.turn_speed).clamp(0.1, 1.0),
                come_about: sg.qty("come_about", Unit::Distance).unwrap_or(0.0).max(0.0),
                turret: {
                    let t = d.turret;
                    let band = sg.nums("accuracy").filter(|v| v.len() == 2).map(|v| [v[0], v[1]]);
                    let pair = |k: &str| sg.nums(k).filter(|v| v.len() == 2).map(|v| [v[0], v[1]]);
                    TurretParams {
                        accuracy_unpiloted: pair("accuracy_unpiloted").unwrap_or(t.accuracy_unpiloted),
                        accuracy_minus: pair("accuracy_minus").unwrap_or([0.0, 0.0]),
                        aim: match sg.str("aim") {
                            None | Some("engine") => TurretAim::Engine,
                            Some("fixed") => TurretAim::Fixed,
                            Some("gimballed") => TurretAim::Gimballed,
                            Some(other) => {
                                return Err(format!("states.{name}.aim: '{other}' is not engine, fixed or gimballed"))
                            }
                        },
                        lead_speed: sg.num("lead_speed").unwrap_or(t.lead_speed).max(1.0),
                        accuracy: band.or_else(|| sg.num("accuracy").map(|a| [a, a])).unwrap_or(t.accuracy),
                        accuracy_from_pilot: sg.str("accuracy") == Some("pilot"),
                        accuracy_factor: sg.qty("accuracy_factor", Unit::Fraction).unwrap_or(1.0).max(0.0),
                        miss: sg.qty("miss", Unit::Distance).unwrap_or(t.miss).max(0.0),
                        miss_beyond: sg.qty("miss_beyond", Unit::Distance).unwrap_or(t.miss_beyond).max(0.0),
                        interval: sg.qty("interval", Unit::Time).unwrap_or(0.0).max(0.0),
                        interval_jitter: sg.qty("interval_jitter", Unit::Time).unwrap_or(0.0).max(0.0),
                        interval_from_rate: sg.str("interval") == Some("rate_of_fire"),
                        line_of_sight: sg.bool("line_of_sight").unwrap_or(false),
                        free_fire: sg.bool("free_fire").unwrap_or(false),
                        lock_time: sg.qty("lock_time", Unit::Time).unwrap_or(0.0).max(0.0),
                    }
                },
            };
            // The original's turret constructor (`0x598347`, flight README §8.8): a 500 ms
            // interval and a 2,500 m range unless the turret says otherwise.
            let mut params = params;
            if params.turret.aim != TurretAim::Engine {
                if sg.node("interval").is_none() {
                    params.turret.interval = 0.5;
                }
                if sg.node("range").is_none() {
                    params.range = 2500.0;
                }
            }
            states.push(StateDef { name: name.to_ascii_lowercase(), manoeuvre, params, script: None });
        }
        if states.is_empty() {
            return Err("a behaviour needs at least one state (states: {name: {do: …}})".into());
        }
        // Now every state name is known: check what the scripts name.
        for (k, hook) in hooks {
            let at = format!("states.{}.call: {}", states[k].name, hook.program.reference());
            for target in hook.program.action_words("goto") {
                if !states.iter().any(|s| s.name == target) {
                    return Err(format!("{at}: goto({target}): no state '{target}'"));
                }
            }
            for v in hook.program.action_words("set_var") {
                if !vars.contains(&v) {
                    return Err(format!("{at}: set_var({v}, …): '{v}' is not in this behaviour's vars:"));
                }
            }
            states[k].script = Some(hook);
        }
        let find = |n: &str| states.iter().position(|st| st.name.eq_ignore_ascii_case(n.trim()));
        let start = match g.str("start") {
            Some(n) => find(n).ok_or(format!("start: no state '{n}'"))?,
            None => 0,
        };
        let mut transitions = Vec::new();
        for (k, t) in g.node("transitions").and_then(|n| n.as_seq()).unwrap_or(&[]).iter().enumerate() {
            let tg = Get(t);
            let at = format!("transitions[{k}]");
            let from = match tg.str("from").unwrap_or("*") {
                "*" => None,
                f => Some(find(f).ok_or(format!("{at}: no state '{f}'"))?),
            };
            let to_name = tg.str("to").ok_or(format!("{at}: needs to:"))?;
            let to = find(to_name).ok_or(format!("{at}: no state '{to_name}'"))?;
            let cond = tg.str("when").ok_or(format!("{at}: needs when: (a condition)"))?;
            let when = script::parse_condition(cond, schema).map_err(|e| format!("{at}: {e}"))?;
            transitions.push(Transition { from, to, when });
        }
        let d = Skill::default();
        let skill = match g.node("skill") {
            Some(n) => {
                let sk = Get(n);
                let from_pilot = sk.str("accuracy") == Some("pilot");
                Skill {
                    aim: sk.qty("aim", Unit::Fraction).unwrap_or(d.aim).clamp(0.0, 1.0),
                    reaction: sk.qty("reaction", Unit::Time).unwrap_or(d.reaction).max(0.05),
                    // `pilot`: the original's model at the pilot's own accuracy, 50 % when
                    // there is no pilot.
                    accuracy: if from_pilot {
                        Some(0.5)
                    } else {
                        sk.qty("accuracy", Unit::Fraction).map(|a| a.clamp(0.0, 1.0))
                    },
                    lead_range: sk.qty("lead_range", Unit::Distance).unwrap_or(0.0).max(0.0),
                    accuracy_from_pilot: from_pilot,
                    pilot_clamp: sk.node("pilot_clamp").map(|n| {
                        let c = Get(n);
                        let pair = |k: &str, dflt: [f32; 2]| match c.nums(k).as_deref() {
                            Some([a, b]) => ordered([*a, *b]),
                            _ => dflt,
                        };
                        PilotClamp {
                            below_level: c.num("below_level").unwrap_or(2.0).max(0.0) as usize,
                            own: pair("own", [50.0, 100.0]),
                            others: pair("others", [25.0, 50.0]),
                            per_level: c.num("per_level").unwrap_or(10.0),
                        }
                    }),
                    steer: match sk.str("steer") {
                        None | Some("smooth") => Steer::Smooth,
                        Some("original") => Steer::Original,
                        Some(other) => return Err(format!("skill.steer: '{other}' is not smooth or original")),
                    },
                    fire_mode_from_pilot: sk.str("fire_mode") == Some("pilot"),
                    choose_guns: sk.bool("choose_guns").unwrap_or(false),
                }
            }
            None => d,
        };
        let mut prefer = Vec::new();
        for (k, v) in g.map("prefer") {
            let w: f32 = v.as_str().and_then(|x| x.parse().ok()).ok_or(format!("prefer.{k}: needs a number"))?;
            if w < 0.0 || w.is_nan() {
                return Err(format!("prefer.{k}: weight must be 0 (leave it alone) or more"));
            }
            prefer.push((Selector::parse(k)?, w));
        }
        let mut systems = SystemsUse::default();
        if let Some(n) = g.node("systems") {
            let sg = Get(n);
            for (key, slot) in [
                ("cloak", &mut systems.cloak),
                ("ecm", &mut systems.ecm),
                ("shields_first", &mut systems.shields_first),
                ("beams_first", &mut systems.beams_first),
            ] {
                if let Some(text) = sg.str(key) {
                    *slot = Some(script::parse_condition(text, schema).map_err(|e| format!("systems.{key}: {e}"))?);
                }
            }
        }
        let retreat_disarmed = match g.node("retreat_when_disarmed") {
            Some(n) => Some(RetreatRule::parse(Get(n), "retreat_when_disarmed", &states)?),
            None => None,
        };
        let retreat_nova = match g.node("retreat_on_nova") {
            Some(n) => Some(RetreatRule::parse(Get(n), "retreat_on_nova", &states)?),
            None => None,
        };
        Ok(BehaviourDef {
            id: id.to_string(),
            states,
            start,
            transitions,
            skill,
            prefer,
            systems,
            vars,
            retreat_disarmed,
            retreat_nova,
            tactics: g.node("tactics").map(|n| Tactics::parse(Get(n))).unwrap_or_default(),
            dodge: g.node("dodge").map(|n| {
                let d = Get(n);
                let push = d.nums("push").filter(|v| v.len() == 2).map_or([250.0, 450.0], |v| [v[0], v[1]]);
                DodgeRule {
                    chance: d.qty("chance", Unit::Fraction).unwrap_or(0.5),
                    per_level: d.qty("per_level", Unit::Fraction).unwrap_or(0.0),
                    every: d.qty("every", Unit::Time).unwrap_or(0.75).max(0.0),
                    push,
                    fade: d.num("fade").unwrap_or(1.5).max(0.0),
                }
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_the_wrong_way_round_are_put_right() {
        assert_eq!(ordered([85.0, 5.0]), [5.0, 85.0]);
        let c = PilotClamp { below_level: 9, own: [f32::NAN, f32::NAN], others: ordered([50.0, 25.0]), per_level: 0.0 };
        assert_eq!(c.apply(90.0, 0, false), 50.0);
        assert_eq!(c.apply(90.0, 0, true), 90.0, "no limits, and no crash");
    }
    use crate::formats::yaml;
    use crate::script::object;

    fn schema() -> Schema {
        object::schema(&["cadet".into(), "captain".into()])
    }

    fn parse(text: &str) -> Result<BehaviourDef, String> {
        let doc = yaml::parse(text).unwrap();
        BehaviourDef::parse("b", Get(&doc), &schema(), &scripts())
    }

    /// One synthetic script file for the scripted-state tests.
    fn scripts() -> Library {
        let mut l = Library::default();
        l.add(
            "scripts/b.ois",
            "test/scripts/b.ois",
            "def think() {\n if var(phase) < 1 and hull < 50% {\n  set_var(phase, 1)\n  goto(rage)\n }\n}\n\
             def bad_state() { goto(nowhere) }\ndef bad_var() { set_var(mood, 1) }\n\
             def campaign_only() { set_flag(x) }\n",
        )
        .unwrap();
        l
    }

    #[test]
    fn scripted_states_compile_and_check_what_they_name() {
        let b = parse(
            "vars: [phase]\nstates:\n  think: {do: script, call: 'scripts/b.ois:think', every: 0.25s, fly: evade}\n  \
             rage: {do: attack}\ntransitions:\n  - {from: rage, to: think, when: var(phase) > 5}\n",
        )
        .unwrap();
        assert_eq!(b.vars, ["phase"]);
        assert_eq!(b.states[0].manoeuvre, Manoeuvre::Evade);
        let hook = b.states[0].script.as_ref().unwrap();
        assert_eq!((hook.every, hook.program.reference()), (0.25, "scripts/b.ois:think"));
        assert!(b.states[1].script.is_none());
        // fly: defaults to attack, every: to half a second.
        let b =
            parse("vars: [phase]\nstates:\n  think: {do: script, call: 'scripts/b.ois:think'}\n  rage: {do: attack}\n")
                .unwrap();
        assert_eq!(b.states[0].manoeuvre, Manoeuvre::Attack);
        assert_eq!(b.states[0].script.as_ref().unwrap().every, DEFAULT_SCRIPT_EVERY);
        for (text, needle) in [
            ("states: {a: {do: script}}\n", "needs call:"),
            ("states: {a: {do: attack, call: 'scripts/b.ois:think'}}\n", "belong to a do: script"),
            (
                "vars: [phase]\nstates: {a: {do: script, call: 'scripts/b.ois:think', fly: dance}}\n",
                "unknown manoeuvre",
            ),
            ("vars: [phase]\nstates: {rage: {do: script, call: 'scripts/b.ois:bad_state'}}\n", "no state 'nowhere'"),
            ("vars: [phase]\nstates: {rage: {do: script, call: 'scripts/b.ois:bad_var'}}\n", "'mood' is not in"),
            ("states: {rage: {do: script, call: 'scripts/b.ois:think'}}\n", "unknown name 'phase'"),
            ("states: {rage: {do: script, call: 'scripts/b.ois:campaign_only'}}\n", "object context"),
            ("states: {rage: {do: script, call: 'scripts/none.ois:x'}}\n", "no script file"),
            ("vars: [a, a]\nstates: {s: {do: idle}}\n", "named twice"),
            ("vars: [cadet]\nstates: {s: {do: idle}}\n", "already a name"),
            ("vars: [a, b, c, d, e, f, g, h, i]\nstates: {s: {do: idle}}\n", "at most 8"),
        ] {
            let e = parse(text).unwrap_err();
            assert!(e.contains(needle), "{text}: {e}");
        }
    }

    #[test]
    fn target_preferences_parse_and_reject_unknown_selectors() {
        use crate::content::rules::ShipKind;
        assert_eq!(Selector::parse("player"), Ok(Selector::Player));
        assert_eq!(Selector::parse("station"), Ok(Selector::Kind(ShipKind::Station)));
        assert_eq!(Selector::parse("class:comet"), Ok(Selector::Class("comet".into())));
        assert_eq!(Selector::parse("faction: guard"), Ok(Selector::Faction("guard".into())));
        assert!(Selector::parse("everyone").is_err());
    }

    #[test]
    fn parses_states_transitions_and_skill() {
        let b = parse(
            "start: engage\nstates:\n  engage: {do: attack, range: 1.5km, fire_cone: 4, burst: 1s, pause: 2s, missiles: 8s, missile_range: 1.2km}\n  \
             evade: {do: evade, duration: 3s}\n  flee: {do: retreat, jump: true}\ntransitions:\n  \
             - {from: engage, to: evade, when: hit_recently(1s) and random(0.4)}\n  \
             - {from: evade, to: engage, when: time_in_state > 3s}\n  \
             - {from: '*', to: flee, when: hull < 25% and difficulty >= captain}\nskill: {aim: 0.6, reaction: 0.8s, accuracy: 50%, lead_range: 1750m}\n",
        )
        .unwrap();
        assert_eq!(b.states.len(), 3);
        assert_eq!(b.states[0].params.range, 1500.0);
        assert_eq!(
            (b.states[0].params.burst, b.states[0].params.pause, b.states[0].params.missile_interval),
            (1.0, 2.0, 8.0)
        );
        assert!(b.states[2].params.jump);
        assert_eq!(b.transitions.len(), 3);
        assert_eq!((b.transitions[0].from, b.transitions[0].to), (Some(0), 1));
        assert_eq!((b.transitions[2].from, b.transitions[2].to), (None, 2));
        assert_eq!(b.states[0].params.missile_range, 1200.0);
        assert_eq!(
            b.skill,
            Skill { aim: 0.6, reaction: 0.8, accuracy: Some(0.5), lead_range: 1750.0, ..Skill::default() }
        );
        assert_eq!(b.state_with(Manoeuvre::Retreat).unwrap().name, "flee");
    }

    #[test]
    fn reports_mistakes() {
        for (text, needle) in [
            ("start: a\n", "at least one state"),
            ("states: {a: {do: dance}}\n", "unknown manoeuvre"),
            ("states: {a: {range: 3}}\n", "say what it does"),
            ("states: {a: {do: attack}}\nstart: b\n", "no state 'b'"),
            ("states: {a: {do: attack}}\ntransitions: [{from: a, to: z, when: 'true'}]\n", "no state 'z'"),
            ("states: {a: {do: attack}}\ntransitions: [{from: a, to: a, when: hull}]\n", "is a number"),
            ("states: {a: {do: attack}}\ntransitions: [{from: a, to: a}]\n", "needs when"),
        ] {
            let e = parse(text).unwrap_err();
            assert!(e.contains(needle), "{text}: {e}");
        }
    }

    #[test]
    fn the_builtin_attack_is_valid() {
        let b = BehaviourDef::builtin_attack(&schema());
        assert_eq!(b.states[b.start].manoeuvre, Manoeuvre::Attack);
    }

    #[test]
    fn retreat_chances_follow_rank_stats_and_clamps() {
        let b = parse(
            "states: {go: {do: attack}, flee: {do: retreat, jump: true}}
retreat_when_disarmed: {to: flee, every: 5s, settle: 5s, rows: [{ranks: [0, 1], bravery: 0.7, add: 40}, {ranks: [2, 2], bravery: 0.6, add: 25}, {ranks: [3, 9], bravery: 0.5}], clamp: [5, 85], no_pilot: [50, 75]}
retreat_on_nova: {to: flee, rows: [{ranks: [4, 9], bravery: 0.5, intelligence: 0.25, stamina: 0.25, add: -25}, {ranks: [2, 3], bravery: 0.6, intelligence: 0.1, stamina: 0.05, add: 25}, {ranks: [0, 1], bravery: 0.25, intelligence: 0.1, stamina: 0.05, add: 50}], clamp: [5, 95]}
",
        )
        .unwrap();
        let d = b.retreat_disarmed.as_ref().unwrap();
        let rec = |rank: u8, stat: f32| PilotStats {
            rank: Some(rank),
            bravery: stat,
            intelligence: stat,
            stamina: stat,
            ..PilotStats::NONE
        };
        // RQ-C-11: rank 0, Bravery 100: 40 %; rank 3: 0, held to 5 %; rank 0, Bravery 0: 110 → 85.
        assert!((d.chance(Some(&rec(0, 100.0)), 0.0) - 0.40).abs() < 1e-6);
        assert!((d.chance(Some(&rec(3, 100.0)), 0.0) - 0.05).abs() < 1e-6);
        assert!((d.chance(Some(&rec(0, 0.0)), 0.0) - 0.85).abs() < 1e-6);
        assert!((d.chance(None, 0.5) - 0.625).abs() < 1e-6, "no pilot: the band");
        assert_eq!((d.to, d.every, d.settle), (1, 5.0, 5.0));
        // RQ-C-12: rank 0, all stats 100: 50 %; all 0: 25 + 10 + 5 + 50 = 90 %.
        let n = b.retreat_nova.as_ref().unwrap();
        assert!((n.chance(Some(&rec(0, 100.0)), 0.0) - 0.50).abs() < 1e-6);
        assert!((n.chance(Some(&rec(0, 0.0)), 0.0) - 0.90).abs() < 1e-6);
        assert!((n.chance(Some(&rec(4, 100.0)), 0.0) - 0.05).abs() < 1e-6, "−25, held to 5");
        assert!(parse("states: {go: {do: attack}}\nretreat_on_nova: {to: nowhere}\n").unwrap_err().contains("nowhere"));
    }

    #[test]
    fn health_rolls_follow_the_original_generator() {
        let h = HealthRoll { base: [5.0, 15.0], per_rank: [1.0, 5.0], rank_roll: vec![0.0, 41.0, 61.0, 81.0, 96.0] };
        // A roll of 1 + floor(100 r): 40 is rank 0, 41 rank 1, 96 rank 4.
        assert_eq!((h.rank(0.39), h.rank(0.40), h.rank(0.95), h.rank(0.999)), (0, 1, 4, 4));
        // (rand % 5 + 1) x rank + rand % 11 + 5: the extremes at rank 4.
        assert_eq!((h.health(4, 0.0, 0.0), h.health(4, 0.999, 0.999)), (9.0, 35.0));
        assert_eq!(whole_in([1.0, 3.0], 0.5), 2.0);
    }
}
