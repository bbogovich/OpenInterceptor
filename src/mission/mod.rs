//! # Running a mission
//!
//! [`MissionRun`] turns a [`MissionDef`] into a battle and referees it:
//!
//! 1. **Start** — roles that arrive at the start are placed (relative to the player's
//!    start or to another role, at a distance and bearing, spread out and facing the
//!    player) and the [`World`] is built.
//! 2. **Every tick** (after [`World::step`]) — the battle's events are counted per role
//!    (destroyed, retreated, captured); roles whose `arrive:` condition now holds come
//!    in; waves and radio chatter fire once when their condition first holds; optional
//!    objectives are latched.
//! 3. **The end** — `lose` is checked before `win`, then `draw`, then the timer; the
//!    player jumping out is a `retreat`. The result's battle actions run (messages) and
//!    the [`Debrief`] lists the rest for the strategy layer. A `script(...)` outcome runs
//!    its script here, in the battle context ([`BattleHost`]): its battle actions show on
//!    the message display, its campaign actions join the debrief's list.
//!
//! ## Layering
//!
//! `mission` sits between `sim` and `app`: it reads and spawns into a `World`, but the
//! simulation knows nothing about missions, so `sim` stays testable on its own. The
//! battle conditions are evaluated through [`BattleCx`], which implements the script
//! language's [`Context`] trait for this battle.

use crate::content::hazards::{Hazards, Scatter};
use crate::content::mission::{bearing_dir, bearing_of, Arrival, JumpWay, MissionDef, RoleDef};
use crate::content::rules::{MissileId, ShipKind};
use crate::content::scenario::{AiRole, Placement, Scenario};
use crate::script::action::{Action, Scope};
use crate::script::battle::id;
use crate::script::stmt::Host;
use crate::script::{Context, Value};
use crate::sim::{collision::Shape, Pilot, ShipId, SimEvent, World};
use glam::{Quat, Vec3};
use std::cell::Cell;
use std::sync::Arc;

mod after;
mod boarding;
mod claim;
mod gates;
mod helpless;
mod inspect;
mod jump;
mod orders;
mod passenger;
pub mod plan;
mod recovery;
mod relay;
mod report;
mod superweapon;
pub use claim::{ClaimEnd, ClaimReport};
pub use report::{GroupNow, WaveNow};

/// One role during the battle.
#[derive(Debug, Clone, Default)]
pub struct RoleRun {
    /// Every craft that has entered for this role (alive or not).
    pub members: Vec<ShipId>,
    pub arrived: bool,
    /// The battle time it arrives, once `arrive:` has held and `delay:` runs.
    pub due: Option<f64>,
    /// The jump point that has opened for it (`flight.jump_points.notice`).
    pub gate: Option<Vec3>,
    pub destroyed: u32,
    pub retreated: u32,
    pub captured: u32,
    /// Members the player has inspected (`inspect:`), and the one under inspection with
    /// the battle time it began.
    pub inspected: Vec<ShipId>,
    pub inspecting: Option<(ShipId, f64)>,
    /// The modules its members came with, in order: `(member, module)`.
    pub mounts: Vec<(ShipId, ShipId)>,
    /// Enemies among them that were towed away or fled for good: as good as destroyed.
    pub beaten_off: u32,
    /// Their modules an enemy has carried off.
    pub taken: u32,
    /// Members in enemy hands (`boarding:`), and those won back.
    pub stolen: Vec<ShipId>,
    pub retaken: Vec<ShipId>,
    /// Members that have docked for as long as they had to (`do: dock`).
    pub docked: Vec<ShipId>,
}

/// What a battle did to a capital ship.
#[derive(Debug, Clone, PartialEq)]
pub struct ShipReport {
    pub base: usize,
    /// Destroyed (or carried off).
    pub lost: bool,
    pub hull: f32,
    /// It was left without engines.
    pub disabled: bool,
    /// The modules shot off, as indices into `Base::modules`.
    pub wrecked: Vec<usize>,
}

/// What the debrief screen shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Debrief {
    /// `win`, `lose`, `draw`, `retreat` or `killed` (the player's craft destroyed).
    pub result: String,
    /// The player's craft was destroyed, whatever the result (a battle can be won with it).
    pub player_lost: bool,
    pub text: String,
    /// `(optional objective, achieved)`.
    pub optional: Vec<(String, bool)>,
    /// Campaign actions of the outcome, for the strategy layer (Stage 4).
    pub campaign: Vec<String>,
    /// The share (0..1) of the mission's `cargo:` role's containers still aboard at the
    /// end, for the campaign (`None` when the mission names no cargo role).
    pub cargo: Option<f32>,
    /// The hull (0..1) left of what the mission protects, a mean over all of it.
    pub ward: Option<f32>,
    /// People the enemy carried off, in containers of that role (`prisoners: true`).
    pub prisoners: u32,
    /// How the race for a disabled ship stands (`claim:`).
    pub claim: Option<ClaimReport>,
    /// How the campaign's capital ships came through.
    pub ships: Vec<ShipReport>,
    /// Enemy craft destroyed, the player's side's craft lost, seconds.
    pub kills: u32,
    pub losses: u32,
    pub seconds: f32,
    /// The class ids of the enemy craft destroyed, one per craft (the campaign's salvage
    /// and research triggers read them as `destroyed(<class>)`).
    pub destroyed: Vec<String>,
    /// The class ids of the player's side's craft lost (the campaign reads `lost(<class>)`).
    pub lost: Vec<String>,
    /// The classes of what the mission protects that is still there, one per object, when the
    /// battle is won (`saved(<class>)`).
    pub saved: Vec<String>,
}

/// A mission in progress.
pub struct MissionRun {
    /// The mission's single objects, in the order of `objects:`.
    pub objects: Vec<ShipId>,
    /// Who runs on whose power (`powers:`): (generator, the one it feeds).
    power: Vec<(ShipId, ShipId)>,
    /// The group with the player's craft alone in it, if a goal names it (`goal: {attack: player}`).
    player_group: Option<usize>,
    /// (Shared, so that a tick can read it while it changes the rest.)
    pub def: std::sync::Arc<MissionDef>,
    pub player: ShipId,
    pub roles: Vec<RoleRun>,
    /// Per wave: how often it has come, and when it is due (`after:`).
    waves_done: Vec<u32>,
    waves_due: Vec<Option<f64>>,
    /// Per wave: the jump point that has opened for it.
    waves_gate: Vec<Option<Vec3>>,
    /// Where the mission's own `jump_points:` are, in the order it names them.
    own_points: Vec<Vec3>,
    /// Where the craft now entering come from, if that was settled before.
    gate: Option<Vec3>,
    /// Who is under `orders:`, and which line of each list counts.
    orders: orders::Orders,
    /// Per wave with `every:`: the battle time it may come again.
    waves_again: Vec<f64>,
    chatter_done: Vec<bool>,
    /// Per line of chatter with `after:`: since when its condition has held.
    chatter_since: Vec<Option<f64>>,
    optional_met: Vec<bool>,
    /// Which of the mission's `tasks` are met.
    tasks_met: Vec<bool>,
    start: f64,
    rng: u64,
    kills: u32,
    /// The classes of the enemy craft destroyed so far.
    destroyed: Vec<String>,
    /// Enemy mines destroyed: they belong to no role and are no kills, but a campaign may learn
    /// from them (`unlock_on: [destroyed(<class>)]`).
    mines: Vec<String>,
    /// And those of the player's side.
    lost: Vec<String>,
    losses: u32,
    /// The way to the second part is open; the battle is in it.
    jump_ready: bool,
    pub jumped: bool,
    /// `objectives.secured` has held: the battle is won and goes on.
    pub secured: bool,
    /// The player gives the battle up although it goes on ([`MissionRun::leave`]).
    leaving: bool,
    /// The enemy craft the player's side has towed out of the battle.
    pub taken: Vec<ShipId>,
    /// The craft that have come since the battle began, until somebody reads and empties it (the
    /// session, for the music).
    pub arrivals: Vec<ShipId>,
    /// With a number: this many seconds after the player's craft is lost the player goes on in a
    /// wingman's ([`MissionRun::relay`]). The session sets it from `flight.take_over`; a battle
    /// that nobody flies ends with the craft.
    pub take_over: Option<f32>,
    /// Since when the player has had no craft.
    lost_at: Option<f64>,
    /// While a win is looked for: disabled enemies count as destroyed (`helpless.rs`).
    beaten: bool,
    /// Somebody aboard one of the craft (`passenger:`).
    pub passenger: passenger::Passenger,
    /// Ships taken over by boarders (`boarding:`).
    boarding: boarding::Boarding,
    /// The race for a disabled ship (`claim:`).
    claim: claim::Claim,
    /// Set when the battle ends.
    pub debrief: Option<Debrief>,
    /// Who says the lines the last [`MissionRun::update`] returned, for those of the mission's
    /// chatter that name a speaker or a voice clip.
    pub voices: Vec<Spoken>,
}

/// What is known of a line of chatter besides its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spoken {
    /// Which of the lines [`MissionRun::update`] returned.
    pub line: usize,
    /// Its voice clip (index into `Ruleset::voice_clips`).
    pub clip: Option<u32>,
    /// The speaker's voice set (index into `Ruleset::voices`).
    pub speaker: Option<usize>,
}

/// How fast craft leave a hangar, m/s.
const LAUNCH_SPEED: f32 = 70.0;

/// xorshift64: the mission's own deterministic random numbers (counts, bearings).
fn next(rng: &mut u64) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    (*rng >> 40) as f32 / (1u64 << 24) as f32
}

/// The battle condition context: the world plus this mission's bookkeeping.
pub struct BattleCx<'a> {
    pub world: &'a World,
    pub run: &'a MissionRun,
    /// `random(p)` draws from a copy of the mission's generator (a `Cell`, because
    /// [`Context::query`] takes `&self`), written back after the check.
    rng: Cell<u64>,
}

impl Context for BattleCx<'_> {
    fn query(&self, q: u16, args: &[f32]) -> Value {
        let w = self.world;
        let role = |i: f32| self.run.roles.get(i as usize);
        // Helpless with nobody left to help it, a craft is as good as shot down.
        let beaten = |m: &ShipId| self.run.beaten && self.run.helpless(w, *m);
        let alive = |r: &RoleRun| r.members.iter().filter(|m| w.get(**m).is_some() && !beaten(m)).count();
        let destroyed =
            |r: &RoleRun| (r.destroyed + r.beaten_off) as usize + r.members.iter().filter(|m| beaten(m)).count();
        let player = w.get(self.run.player);
        let n = Value::Num;
        let b = Value::Bool;
        match q {
            id::TIME => n((w.time - self.run.start) as f32),
            id::ALIVE => b(role(args[0]).is_some_and(|r| alive(r) > 0)),
            id::COUNT => n(role(args[0]).map(|r| alive(r) as f32).unwrap_or(0.0)),
            id::DESTROYED_ALL | id::DESTROYED => {
                b(role(args[0]).is_some_and(|r| r.arrived && !r.members.is_empty() && destroyed(r) == r.members.len()))
            }
            id::DESTROYED_ANY => b(role(args[0]).is_some_and(|r| destroyed(r) > 0)),
            id::RETREATED_ALL => b(role(args[0])
                .is_some_and(|r| r.arrived && !r.members.is_empty() && r.retreated as usize == r.members.len())),
            id::CAPTURED_ANY => b(role(args[0]).is_some_and(|r| {
                r.captured > 0 || r.members.iter().any(|m| beaten(m) && self.run.can_be_taken(w, *m))
            })),
            id::CARGO => n(role(args[0]).map(|r| cargo_share(w, r)).unwrap_or(0.0)),
            id::PLAYER_ALIVE => b(player.is_some()),
            id::PLAYER_HULL => n(player.map(|p| p.hull / w.rules.ship(p.class).hull.max(1.0)).unwrap_or(0.0)),
            id::PLAYER_RETREATED => b(w.ships[self.run.player.index as usize].departed),
            id::DIFFICULTY => n(w.rules.difficulty as f32),
            id::NOVA_TIME => n(w.nova_at.map_or(-1.0, |t| (w.time - t) as f32)),
            id::BATTLE_OVER => b(w.battle_over_at.is_some_and(|t| w.time >= t)),
            id::RANDOM => {
                let mut r = self.rng.get();
                let x = next(&mut r);
                self.rng.set(r);
                b(x < args[0])
            }
            id::HULL => n(role(args[0])
                .map(|r| {
                    r.members
                        .iter()
                        .filter_map(|m| w.get(*m))
                        .map(|s| s.hull / w.rules.ship(s.class).hull.max(1.0))
                        .fold(1.0f32, f32::min)
                })
                .unwrap_or(1.0)),
            id::SHIELDS => n(role(args[0]).map_or(1.0, |r| {
                // (Both banks together. A station's pool stands in both of them; a craft without
                // any shields has none that could fall, and does not count.)
                let left = |s: &crate::sim::Ship| (s.shield_fore + s.shield_aft) / (2.0 * s.shield_max);
                let ships = r.members.iter().filter_map(|m| w.get(*m)).filter(|s| s.shield_max > 0.0);
                ships.map(left).fold(1.0f32, f32::min)
            })),
            id::NEAR => b(match (role(args[0]), player) {
                (Some(r), Some(p)) => {
                    r.members.iter().filter_map(|m| w.get(*m)).any(|s| s.position.distance(p.position) <= args[1])
                }
                _ => false,
            }),
            id::DISTANCE => n(match (role(args[0]), role(args[1])) {
                (Some(a), Some(b)) => {
                    let at = |r: &RoleRun| -> Vec<Vec3> {
                        r.members.iter().filter_map(|m| w.get(*m)).map(|s| s.position).collect()
                    };
                    let there = at(b);
                    let far =
                        at(a).into_iter().flat_map(|p| there.iter().map(move |q| p.distance(*q)).collect::<Vec<_>>());
                    far.fold(1.0e9, f32::min)
                }
                _ => 1.0e9,
            }),
            id::INSPECTED => n(role(args[0]).map(|r| r.inspected.len() as f32).unwrap_or(0.0)),
            id::DOCKED => n(role(args[0]).map_or(0.0, |r| {
                let has = |m: &&ShipId| {
                    w.same_slot(**m) && matches!(&w.ships[m.index as usize].pilot, Pilot::Ai(a) if a.docked)
                };
                // (Whoever has docked and left, or been lost since, still has.)
                (r.members.iter().filter(has).count().max(r.docked.len())) as f32
            })),
            id::DOCKING => n(role(args[0]).map_or(0.0, |r| {
                let has = |m: &&ShipId| {
                    // (One lost alongside no longer counts; one that has gone home does.)
                    w.same_slot(**m)
                        && (w.get(**m).is_some() || w.ships[m.index as usize].departed)
                        && matches!(&w.ships[m.index as usize].pilot, Pilot::Ai(a) if a.alongside > 0.0 || a.stops > 0)
                };
                r.members.iter().filter(has).count() as f32
            })),
            id::DISABLED => n(role(args[0])
                .map_or(0.0, |r| r.members.iter().filter(|m| w.get(**m).is_some_and(|s| s.disabled)).count() as f32)),
            id::PASSENGER_FOUND => b(self.run.passenger.found),
            id::PASSENGER_SPOTTED => b(self.run.passenger.spotted),
            id::PASSENGER_ABOARD => b(self.run.passenger_with(args[0] as usize)),
            id::PASSENGER_AWAY => b(self.run.passenger.away && self.run.passenger_with(args[0] as usize)),
            id::PASSENGER_LOST => b(self.run.passenger.lost),
            id::MODULES_LOST => n(role(args[0]).map_or(0.0, |r| lost_modules(w, r).len() as f32)),
            id::ARMED => n(role(args[0]).map_or(0.0, |r| {
                let armed = |(_, m): &&(ShipId, ShipId)| w.get(*m).is_some_and(|s| crate::sim::tactics::armed(w, s));
                r.mounts.iter().filter(armed).count() as f32
            })),
            id::TAKEN => n(role(args[0]).map_or(0.0, |r| r.taken as f32)),
            id::ARRIVED => b(role(args[0]).is_some_and(|r| r.arrived)),
            id::MEMBERS => n(role(args[0]).map(|r| r.members.len() as f32).unwrap_or(0.0)),
            // One member of a role, by its index in `members` (0 = the first to enter).
            id::MEMBER_ALIVE | id::MEMBER_HULL | id::MEMBER_DISTANCE => {
                let ship = role(args[0]).and_then(|r| r.members.get(args[1].max(0.0) as usize)).and_then(|m| w.get(*m));
                match q {
                    id::MEMBER_ALIVE => b(ship.is_some()),
                    id::MEMBER_HULL => n(ship.map(|s| s.hull / w.rules.ship(s.class).hull.max(1.0)).unwrap_or(0.0)),
                    _ => n(match (ship, player) {
                        (Some(s), Some(p)) => s.position.distance(p.position),
                        _ => 1e9,
                    }),
                }
            }
            id::JUMPED => b(self.run.jumped),
            id::GONE => b(role(args[0]).is_some_and(|r| r.arrived && r.at_work(w) == 0)),
            id::ACTIVE => n(role(args[0]).map_or(0.0, |r| r.at_work(w) as f32)),
            // Whoever is out of the fight counts too: a ship destroyed after it was hurt must not
            // make the number fall again, or what waits for the second would wait for the third.
            id::HURT => n(role(args[0]).map_or(0.0, |r| {
                let sound = |m: &&ShipId| {
                    w.get(**m).is_some_and(|s| {
                        !s.disabled && !s.yielded && s.hull / w.rules.ship(s.class).hull.max(1.0) >= args[1]
                    })
                };
                (r.members.len() - r.members.iter().filter(sound).count()) as f32
            })),
            id::PLAYER_DAMAGE => n(role(args[0]).map_or(0.0, |r| {
                let by = self.run.player;
                w.trespasses.iter().filter(|(a, m, _)| *a == by && r.members.contains(m)).map(|(_, _, d)| d).sum()
            })),
            id::FIRED => b(role(args[0]).is_some_and(|r| superweapon::fired(w, r))),
            id::SALVAGED | id::CARRIED_OFF => {
                let ours = self.run.hulk_away(w).filter(|_| self.run.is_claimed(args[0] as usize));
                b(ours == Some(q == id::SALVAGED))
            }
            id::ABANDONED => b(self.run.is_claimed(args[0] as usize) && self.run.hulk_abandoned()),
            id::TIME_TO_FIRE => n(role(args[0]).map_or(superweapon::NEVER, |r| superweapon::time_to_fire(w, r))),
            id::STOLEN => n(role(args[0]).map_or(0.0, |r| r.stolen.len() as f32)),
            id::STRANDED => n(role(args[0]).map_or(0.0, |r| r.stranded(w).len() as f32)),
            id::RETAKEN => n(role(args[0]).map_or(0.0, |r| r.retaken.len() as f32)),
            id::DOCKING_FAILED => b(self.run.docking_failed(w, args[0] as usize)),
            id::BOARDABLE => n(role(args[0]).map_or(0.0, |r| r.boardable(w).len() as f32)),
            id::ESCAPED => n(role(args[0]).map_or(0.0, |r| r.escaped(w) as f32)),
            id::RETURNED | id::DELIVERED => n(role(args[0]).map_or(0.0, |r| {
                let did = |m: &&ShipId| {
                    let s = &w.ships[m.index as usize];
                    let Pilot::Ai(a) = &s.pilot else { return false };
                    w.same_slot(**m) && s.departed && if q == id::RETURNED { a.housed } else { a.docked }
                };
                r.members.iter().filter(did).count() as f32
            })),
            id::NOVA_BOMBS => n(nova_bombs(w, w.ships[self.run.player.index as usize].faction) as f32),
            _ => b(false),
        }
    }
}

/// The missiles with a fuse `side` still has: in its ships' racks and in flight.
fn nova_bombs(w: &World, side: crate::content::rules::FactionId) -> u32 {
    let fused = |m: crate::content::rules::MissileId| w.rules.missile(m).fuse > 0.0;
    let racks = w.ships.iter().filter(|s| s.alive && s.faction == side).flat_map(|s| &s.missiles);
    let aboard: u32 = racks.filter(|(m, _)| fused(*m)).map(|(_, n)| n).sum();
    aboard + w.missiles.iter().filter(|m| m.faction == side && !m.decoy && fused(m.class)).count() as u32
}

/// What a `script(...)` outcome runs against: the battle's queries, with its actions
/// sorted like an outcome list's — battle actions become message lines, campaign actions
/// go to the debrief.
pub struct BattleHost<'a> {
    /// The battle's queries.
    pub cx: BattleCx<'a>,
    /// Lines for the message display (battle actions).
    pub lines: Vec<String>,
    /// Campaign actions, as written, for the debrief.
    pub campaign: Vec<String>,
}

impl Context for BattleHost<'_> {
    fn query(&self, q: u16, args: &[f32]) -> Value {
        self.cx.query(q, args)
    }
}

impl Host for BattleHost<'_> {
    fn act(&mut self, a: Action) {
        match a.scope {
            Scope::Battle => self.lines.extend(a.args.first().cloned()),
            Scope::Campaign => self.campaign.push(a.display()),
            // Not in the mission table: a script here cannot name one.
            Scope::Object => {}
        }
    }
}

/// The share (0..1) of a role's cargo containers still aboard its craft: modules of a
/// `cargo: true` class, alive and still mounted on a live member, over every cargo slot
/// the members' classes have. 0 when the role has no cargo (or no members left).
pub fn cargo_share(w: &World, r: &RoleRun) -> f32 {
    let slots: usize = r
        .members
        .iter()
        .filter(|m| w.same_slot(**m))
        .map(|m| {
            let class = w.ships[m.index as usize].class;
            w.rules.ship(class).modules.iter().filter(|m| w.rules.ship(m.class).cargo).count()
        })
        .sum();
    if slots == 0 {
        return 0.0;
    }
    // Aboard: alive and mounted on a live member, or gone into hyperspace with it (its
    // hub departed and it departed while still mounted). Containers torn off keep no
    // mount; destroyed ones are neither alive nor departed.
    let aboard = w
        .ships
        .iter()
        .filter(|s| w.rules.ship(s.class).cargo)
        .filter(|s| {
            s.mount.is_some_and(|(hub, _, _)| {
                r.members.contains(&hub)
                    && !r.stolen.contains(&hub)
                    && ((s.alive && w.get(hub).is_some())
                        || (s.departed && w.same_slot(hub) && w.ships[hub.index as usize].departed))
            })
        })
        .count();
    aboard as f32 / slots as f32
}

/// The modules a role's members have lost: destroyed or torn off, as indices into
/// [`RoleRun::mounts`]. A module that left the battle with its ship is not lost, and neither
/// is one that went down with it: the ship is.
fn lost_modules(w: &World, r: &RoleRun) -> Vec<usize> {
    let lost = |(hub, m): &(ShipId, ShipId)| {
        let ship = &w.ships[m.index as usize];
        let there = w.same_slot(*m) && (ship.alive || ship.departed) && ship.mount.is_some();
        !there && (w.get(*hub).is_some() || (w.same_slot(*hub) && w.ships[hub.index as usize].departed))
    };
    (0..r.mounts.len()).filter(|&k| lost(&r.mounts[k])).collect()
}

impl MissionRun {
    /// How the campaign's capital ships came through ([`RoleDef::ship`]).
    fn ship_reports(&self, w: &World) -> Vec<ShipReport> {
        let roles = self.def.roles.iter().zip(&self.roles);
        let one = |(def, run): (&RoleDef, &RoleRun)| {
            let ((base, modules), id) = (def.ship.as_ref()?, *run.members.first()?);
            let s = &w.ships[id.index as usize];
            // (One that was raced for is ours or not by how the race ended, whoever towed it.)
            let raced = self.claim_report(w).filter(|_| self.hulk() == Some(id)).map(|r| r.end);
            let here = match raced {
                Some(end) => matches!(end, ClaimEnd::Ours | ClaimEnd::Adrift),
                None => w.same_slot(id) && (s.alive || s.departed) && run.captured == 0,
            };
            Some(ShipReport {
                base: *base,
                lost: !here,
                hull: if here { s.hull / w.rules.ship(s.class).hull.max(1.0) } else { 0.0 },
                disabled: here && raced.is_none() && s.alive && s.disabled,
                wrecked: lost_modules(w, run).into_iter().filter_map(|k| modules.get(k).copied()).collect(),
            })
        };
        roles.filter_map(one).collect()
    }

    /// Evaluates a condition or expression typed at the testbed's condition console
    /// against this battle now: parsed with the mission's own schema (its role names
    /// and `levels`, the difficulty level names), evaluated on a *copy* of the mission's
    /// random generator so looking never changes the battle. The value as text, or the
    /// parse error.
    pub fn evaluate(&self, w: &World, text: &str, levels: &[String]) -> Result<String, String> {
        let roles: Vec<String> = self.def.roles.iter().map(|r| r.name.to_ascii_lowercase()).collect();
        let schema = crate::script::battle::schema(&roles, levels);
        let (e, _) = crate::script::parse(text, &schema)?;
        let cx = BattleCx { world: w, run: self, rng: Cell::new(self.rng) };
        Ok(match e.eval(&cx) {
            Value::Bool(b) => b.to_string(),
            Value::Num(n) => format!("{n}"),
        })
    }

    /// The hull left of the first protected role, as a mean of its members' fractions (one
    /// lost or carried off counts as nothing).
    fn ward_hull(&self, w: &World) -> Option<f32> {
        let members = &self.roles.get(self.def.stand_in_role()?)?.members;
        let left = |id: &ShipId| {
            let s = &w.ships[id.index as usize];
            let here = w.same_slot(*id) && (s.alive || s.departed) && !self.is_stolen(*id);
            if here {
                s.hull / w.rules.ship(s.class).hull.max(1.0)
            } else {
                0.0
            }
        };
        (!members.is_empty()).then(|| members.iter().map(left).sum::<f32>() / members.len() as f32)
    }

    /// The classes of what the mission protects that is still in the battle or got away.
    fn saved(&self, w: &World) -> Vec<String> {
        let kept = |m: &&ShipId| {
            let s = &w.ships[m.index as usize];
            !self.is_stolen(**m) && (w.get(**m).is_some() || (w.same_slot(**m) && s.departed))
        };
        self.roles
            .iter()
            .zip(&self.def.roles)
            .filter(|(_, d)| d.protect)
            .flat_map(|(r, _)| r.members.iter().filter(kept))
            .map(|m| w.rules.ship(w.ships[m.index as usize].class).id.clone())
            .collect()
    }

    /// Enemy craft destroyed so far (also while the battle is still running).
    pub fn kills(&self) -> u32 {
        self.kills
    }

    /// Builds the battle for `def`: the player (class `player_class` when the mission
    /// lets the player choose) and every role that arrives at the start.
    pub fn start(
        def: &MissionDef,
        rules: Arc<crate::content::rules::Ruleset>,
        shapes: Arc<Vec<Shape>>,
        player_class: Option<crate::content::rules::ShipClassId>,
    ) -> Result<(World, MissionRun), String> {
        let (mut w, mut run) = MissionRun::set_up(def, rules, shapes, player_class)?;
        for (i, role) in def.roles.iter().enumerate() {
            if role.arrive.is_none() {
                run.spawn_role(&mut w, i, None, None)?;
            }
        }
        run.lay_hulk(&mut w);
        run.jump_points(&mut w);
        run.place_objects(&mut w)?;
        // Hazards last, so the asteroids and mines keep clear of every craft placed.
        w.apply_hazards(&run.laid(&w, &def.hazards))?;
        Ok((w, run))
    }

    /// `h` with every field that lies `around:` a role turned into one field for each of its
    /// members, which stand in the world by now.
    fn laid(&self, w: &World, h: &Hazards) -> Hazards {
        let spread = |list: &[Scatter]| -> Vec<Scatter> {
            list.iter()
                .flat_map(|f| match &f.around {
                    None => vec![f.clone()],
                    // (`Scatter { center, ..f.clone() }`: a copy of `f` with another centre.)
                    Some(role) => {
                        let places = self.places_of(w, role);
                        places.map(|at| Scatter { center: at + f.center, around: None, ..f.clone() }).collect()
                    }
                })
                .collect()
        };
        Hazards { asteroid_fields: spread(&h.asteroid_fields), minefields: spread(&h.minefields), ..h.clone() }
    }

    /// Where the members of the role called `name` are.
    fn places_of<'a>(&'a self, w: &'a World, name: &str) -> impl Iterator<Item = Vec3> + 'a {
        let role = self.def.roles.iter().position(|r| r.name == name);
        let members = role.map_or(&[][..], |r| &self.roles[r].members);
        members.iter().filter_map(|m| w.get(*m)).map(|s| s.position)
    }

    /// The battle before anything but the player is in it. [`MissionRun::start`] goes on from
    /// here, and so does the editor's map ([`plan`]), which looks between the steps.
    fn set_up(
        def: &MissionDef,
        rules: Arc<crate::content::rules::Ruleset>,
        shapes: Arc<Vec<Shape>>,
        player_class: Option<crate::content::rules::ShipClassId>,
    ) -> Result<(World, MissionRun), String> {
        // Enemies made for this battle only: in a copy of the rules, which others share.
        // (And truces.)
        let mut rules = rules;
        def.take_sides(&mut rules);
        let mut run = MissionRun {
            def: std::sync::Arc::new(def.clone()),
            objects: Vec::new(),
            power: Vec::new(),
            player_group: None,
            player: ShipId { index: 0, generation: 0 },
            roles: vec![RoleRun::default(); def.roles.len()],
            waves_done: vec![0; def.waves.len()],
            waves_due: vec![None; def.waves.len()],
            waves_gate: vec![None; def.waves.len()],
            own_points: Vec::new(),
            gate: None,
            orders: Default::default(),
            tasks_met: vec![false; def.tasks.len()],
            waves_again: vec![0.0; def.waves.len()],
            chatter_done: vec![false; def.chatter.len()],
            chatter_since: vec![None; def.chatter.len()],
            optional_met: vec![false; def.optional.len()],
            start: 0.0,
            rng: def.starfield_seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
            kills: 0,
            destroyed: Vec::new(),
            mines: Vec::new(),
            lost: Vec::new(),
            losses: 0,
            jump_ready: false,
            jumped: false,
            secured: false,
            leaving: false,
            taken: Vec::new(),
            arrivals: Vec::new(),
            take_over: None,
            lost_at: None,
            beaten: false,
            passenger: Default::default(),
            boarding: Default::default(),
            claim: Default::default(),
            debrief: None,
            voices: Vec::new(),
        };
        // An empty scenario carrying the player and the battle's look; roles go in
        // through `spawn_role`, the same path waves use.
        let scenario = Scenario {
            id: def.id.clone(),
            title: def.name.clone(),
            description: def.briefing.clone(),
            player_class: def.player_class.clone(),
            player_position: def.player_position,
            player_rotation: Vec3::ZERO,
            player_hull: 1.0,
            player_faults: Vec::new(),
            hazards: Default::default(), // missions place theirs after the roles
            environment: None,           // set by the mission run
            sun_direction: def.sun,
            starfield_seed: def.starfield_seed,
            music: None,
            objects: Vec::new(),
            nav_points: Vec::new(),
            pack: def.pack,
            order: def.order,
        };
        let (mut w, player) = World::from_scenario(&scenario, rules, shapes, player_class)?;
        run.player = player;
        run.orders = orders::Orders::set_up(def, &mut w);
        run.start = w.time;
        if let Some(e) = &def.environment {
            w.set_environment(e)?;
        }
        // Flown outside a campaign, the player's craft gets what the mission needs. (A
        // campaign's own loadout replaces its racks afterwards.)
        let id = |name: &String| w.rules.missiles.iter().position(|m| &m.id == name);
        let needed = def.needs.as_ref().and_then(|(m, _)| id(m)).map(|k| MissileId(k as u16));
        if let Some(m) = needed {
            let hp = w.rules.missile(m).launcher_hit_points;
            if let Some(p) = w.get_mut(player).filter(|p| !p.missiles.iter().any(|r| r.0 == m)) {
                p.missiles.push((m, 1));
                p.rack_hp.push(hp);
            }
        }
        if def.passenger.is_some() {
            // (And a third: the craft they are on, for those who hunt it.)
            w.groups.resize(run.passenger_groups().1 + 2, Vec::new());
        }
        run.prepare_boarding(&mut w);
        run.prepare_claim(&mut w);
        let goals = def.roles.iter().flat_map(|r| r.goal.iter().chain(r.change.iter().filter_map(|c| c.goal.as_ref())));
        if goals.flat_map(|g| &g.names).any(|n| n == crate::content::mission::PLAYER) {
            // After the groups with fixed places: the roles', the passenger's and the boarders'.
            w.groups.resize(w.groups.len().max(def.roles.len()), Vec::new());
            run.player_group = Some(w.groups.len());
            w.groups.push(vec![player]);
        }
        Ok((w, run))
    }

    /// Whoever's generator is destroyed has no power any more (`powers:`).
    fn cut_power(&mut self, w: &mut World) {
        self.power.retain(|&(generator, fed)| {
            let runs = w.get(generator).is_some();
            if let Some(s) = w.get_mut(fed).filter(|_| !runs) {
                s.unpowered = true;
            }
            runs
        });
    }

    /// The mission's single objects (`objects:`), as they were placed.
    #[cfg(test)]
    pub fn objects_placed(&self) -> &[ShipId] {
        &self.objects
    }

    /// Puts the mission's single objects (`objects:`) where they belong.
    fn place_objects(&mut self, w: &mut World) -> Result<(), String> {
        let def = self.def.clone();
        for (k, o) in def.objects.iter().enumerate() {
            // A mine watches for ships near it, which is a pilot's work.
            let mine = w.rules.ship_id(&o.class).is_some_and(|c| w.rules.ship(c).kind == ShipKind::Mine);
            let p = Placement {
                name: format!("object.{}", k + 1),
                class: o.class.clone(),
                faction: o.faction.clone(),
                position: o.position,
                rotation: Vec3::new(o.heading[0], o.heading[1], 0.0),
                ai: if mine { AiRole::Enemy } else { AiRole::Idle },
                leader: None,
                offset: Vec3::ZERO,
                speed: 0.0,
                destroyed_systems: Vec::new(),
                broken_down: false,
                hull: 1.0,
                modules: None,
                protect: false,
                priority: false,
                state: None,
                behaviour: None,
                pilot: None,
                goal: None,
            };
            let id = w.spawn_placement(&p, self.player)?;
            if let Some(s) = w.get_mut(id) {
                // (Tumbling about a slant axis, so that it shows from every side.)
                s.angular_velocity = Vec3::new(0.3, 0.9, 0.3).normalize() * o.spin.to_radians();
                if o.scenery {
                    s.scenery = true;
                    s.pilot = Pilot::External;
                }
            }
            self.objects.push(id);
        }
        Ok(())
    }

    /// Sets out the battle's jump points (`flight.jump_points`): the one the player's side comes
    /// by, and those the mission names. Those its travellers make for are already there
    /// ([`MissionRun::mark_way_out`]).
    fn jump_points(&mut self, w: &mut World) {
        let Some(j) = w.rules.flight.jump_points.clone() else { return };
        if w.sky_exit().is_some() {
            return; // over a planet the way out is up
        }
        let def = self.def.clone();
        let start = def.player_position;
        // Taken by surprise, the player has come some way already: the way in lies behind.
        w.add_jump_point(if def.ambushed { start + Vec3::Z * j.ambush_distance } else { start });
        for at in &def.jump_points {
            let at = self.arrival_point(w, at);
            w.add_jump_point(at);
            // Where it is by now: moved inside the arena, or one that was there already.
            let far = |p: &Vec3| p.distance_squared(at);
            let there = w.jump_points.iter().map(|j| j.at).min_by(|a, b| far(a).total_cmp(&far(b)));
            self.own_points.extend(there);
        }
        if def.ambushed || j.arrival_speed <= 0.0 {
            return;
        }
        // The player and the wingmen are coming out of it.
        let wing = |s: &crate::sim::Ship| matches!(&s.pilot, Pilot::Ai(a) if a.leader == Some(self.player));
        for id in w.live_ids() {
            let Some(s) = w.get_mut(id).filter(|s| id == self.player || wing(s)) else { continue };
            s.velocity = s.forward() * j.arrival_speed;
        }
        let me = &mut w.ships[self.player.index as usize];
        let top = w.rules.ship(me.class).max_speed;
        me.throttle = if top > 0.0 { (j.arrival_speed / top).clamp(0.0, 1.0) } else { 0.0 };
    }

    /// What the `k`-th member of a role is sent to do by `g`: the world's groups are this
    /// mission's roles, by the same index. A goal may name several roles; each member takes one
    /// in turn. `None`: nobody by that name.
    fn goal_for(&self, g: &crate::content::scenario::GoalDef, k: usize) -> Option<crate::sim::tactics::Goal> {
        use crate::sim::tactics::{Goal, GoalKind};
        let name = &g.names[k % g.names.len()];
        let aboard = (name == crate::content::mission::PASSENGER).then(|| self.passenger_groups().1 + 1);
        let named = |n: &String| self.def.roles.iter().position(|r| &r.name == n);
        let player = self.player_group.filter(|_| name == crate::content::mission::PLAYER);
        let group = named(name).or(aboard).or(player)?;
        let kind = match (g.guard, g.take) {
            (true, _) => GoalKind::Guard,
            (_, true) => GoalKind::Take,
            _ => GoalKind::Attack,
        };
        Some(Goal {
            kind,
            group,
            leash: g.leash,
            respond: g.respond,
            near_me: g.near_me,
            share: g.share,
            at_least: g.at_least,
            to: g.to.as_ref().and_then(named),
            cargo: false,
        })
    }

    /// Craft of role `i` whose orders are to travel through have a jump point at the end of
    /// their way.
    fn mark_way_out(&self, w: &mut World, i: usize) {
        use crate::content::behaviour::Manoeuvre;
        if w.rules.flight.jump_points.is_none() || w.sky_exit().is_some() {
            return;
        }
        let Some(s) = self.roles[i].members.last().and_then(|m| w.get(*m)) else { return };
        let Pilot::Ai(a) = &s.pilot else { return };
        let Some(b) = a.def.or(w.rules.ship(s.class).behaviour).map(|b| w.rules.behaviour(b)) else { return };
        let first = &b.states[b.start];
        if a.behaviour == crate::sim::ai::Behaviour::Enemy && first.manoeuvre == Manoeuvre::Travel {
            w.add_jump_point(s.position + s.forward() * first.params.range);
        }
    }

    /// Who may leave from anywhere: the player's side, once nothing is left to decide and nobody
    /// to stop it, or when the mission's own second part takes the place of a jump point.
    fn open_ways(&self, w: &mut World) {
        let home = self.def.jump.as_ref().is_some_and(|j| j.home.is_some());
        let decided = self.debrief.is_some() || self.secured;
        let free = (decided && !self.def.jump_only && self.enemies_holding(w) == 0)
            || (self.jump_ready && !self.jumped)
            || (self.jumped && home);
        w.jump_free = free.then(|| w.ships[self.player.index as usize].faction);
    }

    /// Where a role's craft enter: the reference point (the player's start, or another
    /// role's survivors' centre), then the bearing and distance.
    fn arrival_point(&mut self, w: &World, at: &Arrival) -> Vec3 {
        let place = |w: &World, r: usize| -> Option<Vec3> {
            let there: Vec<Vec3> = self.roles[r].members.iter().filter_map(|m| w.get(*m)).map(|s| s.position).collect();
            (!there.is_empty()).then(|| there.iter().sum::<Vec3>() / there.len() as f32)
        };
        // Settled when the jump point opened for them.
        if let Some(gate) = self.gate.take() {
            return gate;
        }
        // Out of a jump point, where there are any.
        if let Some(way) = at.jump_point.filter(|_| !w.jump_points.is_empty()) {
            let near = at.from.and_then(|r| place(w, r)).unwrap_or(self.def.player_position);
            let k = match way {
                JumpWay::Random => {
                    ((next(&mut self.rng) * w.jump_points.len() as f32) as usize).min(w.jump_points.len() - 1)
                }
                JumpWay::Other => {
                    let far = |k: &usize| w.jump_points[*k].at.distance_squared(self.def.player_position);
                    let count = w.jump_points.len();
                    let own = (0..count).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0);
                    // One of the others: skipping over the player's own.
                    let k = (next(&mut self.rng) * (count - 1) as f32) as usize;
                    if count < 2 {
                        own
                    } else {
                        k.min(count - 2) + usize::from(k.min(count - 2) >= own)
                    }
                }
                JumpWay::Own(n) => match self.own_points.get(n) {
                    Some(at) => return *at,
                    None => 0, // (after `jump:` into another place the mission's own are gone)
                },
                JumpWay::Entry => {
                    let far = |k: &usize| w.jump_points[*k].at.distance_squared(self.def.player_position);
                    (0..w.jump_points.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
                }
                JumpWay::Nearest => {
                    let far = |k: &usize| w.jump_points[*k].at.distance_squared(near);
                    (0..w.jump_points.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
                }
            };
            return w.jump_points[k].at;
        }
        let origin = self.origin_of(w, at.from);
        let [yaw, pitch] = match at.bearing {
            Some(b) => b,
            None => [next(&mut self.rng) * 360.0 - 180.0, next(&mut self.rng) * 40.0 - 20.0],
        };
        origin + bearing_dir([yaw, pitch]) * at.distance
    }

    /// What a place is measured from: the centre of the role's survivors, else the player's
    /// start.
    fn origin_of(&self, w: &World, from: Option<usize>) -> Vec3 {
        let alive: Vec<Vec3> = from
            .map(|r| self.roles[r].members.iter().filter_map(|m| w.get(*m)).map(|s| s.position).collect())
            .unwrap_or_default();
        if alive.is_empty() {
            self.def.player_position
        } else {
            alive.iter().copied().sum::<Vec3>() / alive.len() as f32
        }
    }

    /// `from`, or the nearest place found along `way` where a craft of `class` has free
    /// space round it. "At the player's start" is a natural thing to write for a ship to
    /// protect, and with one member and nothing to spread it would be *on* the player.
    fn clear_place(w: &World, class: &str, from: Vec3, way: Vec3, clear: Option<f32>) -> Vec3 {
        let Some(class) = w.rules.ship_id(class) else { return from }; // reported when it is spawned
        let radius = w.shapes[class.0 as usize].radius;
        let fixed = w.rules.ship(class).kind.is_static();
        let mut place = from;
        // Each step leaves one craft's space by a part of its size, so a gap between two is
        // found. The number of steps is limited: a crowd without a gap must not hang the game.
        for _ in 0..200 {
            let blocked = w.ships.iter().find_map(|s| {
                // Turrets and pods belong to their hub; two stations never collide.
                if !s.alive || s.mount.is_some() || (fixed && w.rules.ship(s.class).kind.is_static()) {
                    return None;
                }
                let other = w.shapes[s.class.0 as usize].radius;
                let gap = clear.unwrap_or(radius.max(other).max(crate::content::mission::CLEARANCE));
                let need = radius + other + gap;
                (s.position.distance(place) < need).then_some(need)
            });
            match blocked {
                Some(need) => place += way * need * 0.1,
                None => return place,
            }
        }
        from
    }

    /// The hangar of the first ship of role `r` that is there and in working order: the ship,
    /// the mouth and the way out of it.
    /// With `portal`, its hyperspace portal instead, as long as that is open.
    fn port_of(&self, w: &World, r: usize, portal: bool) -> Option<(ShipId, Vec3, Vec3)> {
        if portal {
            let p = w.portals.iter().find(|p| p.closed.is_none() && self.roles[r].members.contains(&p.hub))?;
            let shape = w.rules.ship(w.get(p.hub)?.class).portal.as_ref()?;
            let out = (shape.mouth.0 - shape.tail.0).normalize_or(Vec3::NEG_Z);
            return Some((p.hub, p.position + p.rotation * shape.mouth.0, p.rotation * out));
        }
        self.roles[r].members.iter().find_map(|&id| {
            let s = w.get(id).filter(|s| !s.disabled && !s.yielded)?;
            let (at, out) = crate::sim::docking::hangar(&w.shapes[s.class.0 as usize])?;
            Some((id, s.position + s.rotation * at, s.rotation * out))
        })
    }

    /// Whether those who would come out of a hangar have to wait: the ship they are aboard is
    /// disabled now, but will be under way again.
    fn port_shut(&self, w: &World, at: &Arrival) -> bool {
        let Some(r) = at.hangar.filter(|r| self.port_of(w, *r, at.portal).is_none()) else { return false };
        let mends = |s: &crate::sim::Ship| s.disabled && !s.yielded && s.recovers_in.is_some_and(f32::is_finite);
        self.roles[r].members.iter().filter_map(|m| w.get(*m)).any(mends)
    }

    /// Spawns `count` (or the role's own count) members of role `i` at `at` (or the
    /// role's own arrival). Returns how many entered.
    pub fn spawn_role(
        &mut self,
        w: &mut World,
        i: usize,
        count: Option<(u32, u32)>,
        at: Option<&Arrival>,
    ) -> Result<usize, String> {
        // Also when something is wrong with it: one error message, not one every tick.
        self.roles[i].arrived = true;
        let role: RoleDef = self.def.roles[i].clone();
        if let Some(ship) = role.part_of {
            return Ok(self.find_parts(w, i, ship));
        }
        let (lo, hi) = count.unwrap_or(role.count);
        let n = lo + ((next(&mut self.rng) * (hi - lo + 1) as f32) as u32).min(hi - lo);
        let at = at.cloned().unwrap_or_else(|| role.at.clone());
        // Generators: one for each member there is of the role they feed.
        let fed = role.powers.map(|r| self.roles[r].members.clone());
        let n = fed.as_ref().map_or(n, |f| f.len() as u32);
        // Moored to a ship or a station: with that gone, nobody comes.
        let quay = match at.docked {
            Some(r) => match self.roles[r].members.iter().copied().find(|m| w.get(*m).is_some()) {
                Some(q) => Some(q),
                None => return Ok(0),
            },
            None => None,
        };
        // Out of a hangar: with no such ship there any more, nobody comes.
        let port = match at.hangar {
            Some(r) => match self.port_of(w, r, at.portal) {
                Some(p) => Some(p),
                None => return Ok(0),
            },
            None => None,
        };
        // `each: yes`: shared out among the members of the role they are placed by. Without any
        // left they come as if it were not written.
        let hosts: Vec<Vec3> = match at.from.filter(|_| at.each && port.is_none()) {
            Some(r) => self.roles[r].members.iter().filter_map(|m| w.get(*m)).map(|s| s.position).collect(),
            None => Vec::new(),
        };
        let centre = port.map_or_else(|| self.arrival_point(w, &at), |(_, mouth, _)| mouth);
        // Face the player's start (or, if placed on it, straight ahead).
        let look = (self.def.player_position - centre).normalize_or(Vec3::NEG_Z);
        // Those who come by a jump point look for whomever they have come for.
        let prey = at.from.filter(|_| at.jump_point.is_some()).and_then(|r| {
            let m = self.roles[r].members.iter().find_map(|m| w.get(*m))?;
            (m.position - centre).try_normalize()
        });
        let look = prey.unwrap_or(look);
        let look = role.heading.map_or(look, bearing_dir);
        let look = port.map_or(look, |(_, _, out)| out);
        let [yaw, pitch] = bearing_of(look);
        // Members side by side across the line of sight.
        let side = Quat::from_euler(glam::EulerRot::YXZ, yaw.to_radians(), 0.0, 0.0) * Vec3::X;
        // Wingmen take the next free slots of their formation (MD1), counting the
        // wingmen of every role already flying, so two wingman roles do not share slots.
        let wingman = role.ai == crate::content::scenario::AiRole::Wingman;
        let formation = w.rules.formation(role.formation.as_deref());
        let mut wing_slot: usize = self
            .roles
            .iter()
            .zip(&self.def.roles)
            .filter(|(_, d)| d.ai == crate::content::scenario::AiRole::Wingman)
            .map(|(r, _)| r.members.len())
            .sum();
        // Each arrival is a flight of its own, in a group after those of the roles.
        w.groups.resize(w.groups.len().max(self.def.roles.len()), Vec::new());
        let flight = w.groups.len();
        if role.flight {
            w.groups.push(Vec::new());
        }
        for k in 0..n {
            // Its number among those who stand together, and how many they are: the whole role,
            // or the ones with the same host (the first hosts have one more if it does not divide).
            let (nth, together) = match hosts.len() as u32 {
                0 => (k, n),
                h => (k / h, n / h + u32::from(k % h < n % h)),
            };
            let offset = (nth as f32 - (together as f32 - 1.0) * 0.5) * at.spread;
            // (The die is thrown for a settled role too, so that all that follows stays the same.)
            let any = ((next(&mut self.rng) * role.classes.len() as f32) as usize).min(role.classes.len() - 1);
            let class = match role.classes.get(k as usize).filter(|_| role.settled && count.is_none()) {
                Some(own) => own.clone(),
                None if role.in_turn => role.classes[k as usize % role.classes.len()].clone(),
                None => role.classes[any].clone(),
            };
            // Outward from the middle of the row, so that members do not cross each other.
            // (One of the squadron has a place of its own, at the player's left or right: outward
            // is away from the player, not across the player's bow.)
            let own_side = if wingman { (centre - self.def.player_position).dot(side) } else { 0.0 };
            let way = if offset < 0.0 || own_side < 0.0 { -side } else { side };
            let centre = match hosts.len() {
                0 => centre,
                h => {
                    let bearing = at
                        .bearing
                        .unwrap_or_else(|| [next(&mut self.rng) * 360.0 - 180.0, next(&mut self.rng) * 40.0 - 20.0]);
                    hosts[k as usize % h] + bearing_dir(bearing) * at.distance
                }
            };
            let position = match port {
                // One behind the other, the first farthest out.
                Some((_, mouth, out)) => {
                    let r = w.rules.ship_id(&class).map_or(20.0, |c| w.shapes[c.0 as usize].radius);
                    mouth + out * (r + (n - 1 - k) as f32 * (r * 2.0 + 15.0))
                }
                // Beside its own, on the side the die says.
                None if fed.is_some() => {
                    let own = fed.as_ref().and_then(|f| w.get(f[k as usize])).map_or(centre, |s| s.position);
                    own + bearing_dir([next(&mut self.rng) * 360.0, 0.0]) * at.distance
                }
                None => Self::clear_place(w, &class, centre + side * offset, way, at.clear),
            };
            let p = Placement {
                name: role
                    .named
                    .clone()
                    .unwrap_or_else(|| format!("{}.{}", role.name, self.roles[i].members.len() + 1)),
                class,
                faction: role.faction.clone(),
                position,
                rotation: Vec3::new(yaw, pitch, 0.0),
                ai: role.ai,
                leader: None,
                offset: if wingman {
                    wing_slot += 1;
                    formation.slot(wing_slot - 1)
                } else {
                    Vec3::new(offset, 0.0, 40.0)
                },
                speed: role.speed,
                destroyed_systems: role.destroyed_systems.clone(),
                broken_down: false,
                hull: role.hulls.get(k as usize).copied().unwrap_or(role.hull),
                modules: role.modules.clone(),
                protect: role.protect,
                priority: role.priority,
                state: role.state.clone(),
                behaviour: match role.personalities.as_slice() {
                    [] => role.behaviour.clone(),
                    from => crate::content::scenario::pick(from, next(&mut self.rng)).cloned(),
                },
                pilot: None,
                goal: None,
            };
            let id = w.spawn_placement(&p, self.player)?;
            if let Some(quay) = quay {
                crate::sim::docking::moor(w, id, quay);
            }
            if let Some(own) = fed.as_ref().map(|f| f[k as usize]) {
                self.power.push((id, own));
                if let Some(s) = w.get_mut(id) {
                    s.powers = Some(own);
                }
            }
            let launch =
                port.map(|(by, _, out)| (by, w.get(by).map_or(Vec3::ZERO, |h| h.velocity) + out * LAUNCH_SPEED));
            if let Some(s) = w.get_mut(id) {
                s.stays_disabled = role.stays_disabled;
                s.stands = role.stands;
                if let Some((by, velocity)) = launch {
                    s.velocity = velocity;
                    s.hold = Some(crate::sim::docking::Hold::launched(by));
                }
                if let Pilot::Ai(a) = &mut s.pilot {
                    a.port = role.home;
                    a.fetcher = role.grappler;
                }
            }
            let on_it = |m: &ShipId| w.get(*m).is_some_and(|s| s.mount.is_some_and(|(hub, _, _)| hub == id));
            let mounts: Vec<ShipId> = w.live_ids().into_iter().filter(on_it).collect();
            // Its gunners shoot as well as the role says, as it does itself.
            for g in mounts.iter().chain([&id]).filter(|_| role.aim.is_some()) {
                if let Some(Pilot::Ai(a)) = w.get_mut(*g).map(|s| &mut s.pilot) {
                    a.aim = role.aim;
                }
            }
            self.roles[i].mounts.extend(mounts.into_iter().map(|m| (id, m)));
            // Escorts fly in formation on the newest live member of the role they guard.
            if let Some(target) = role.escort.as_ref().and_then(|e| self.def.roles.iter().position(|r| &r.name == e)) {
                let leader = self.roles[target].members.iter().rev().copied().find(|m| w.get(*m).is_some());
                if let (Some(l), Some(crate::sim::Ship { pilot: Pilot::Ai(state), .. })) = (leader, w.get_mut(id)) {
                    state.leader = Some(l);
                    state.offset = formation.slot(k as usize);
                }
            }
            // Wingmen fly with the player.
            if role.ai == crate::content::scenario::AiRole::Wingman {
                if let Some(crate::sim::Ship { pilot: Pilot::Ai(state), .. }) = w.get_mut(id) {
                    state.leader = Some(self.player);
                }
            }
            // Under `orders:` they say what it does; `goal:` is then not written.
            let ordered = self.enlist(w, id, i, k as usize);
            if let Some(crate::sim::Ship { pilot: Pilot::Ai(state), .. }) = w.get_mut(id) {
                // The world's groups are this mission's roles, by the same index.
                if let Some(g) = role.goal.as_ref().filter(|_| !ordered) {
                    if let Some(goal) = self.goal_for(g, k as usize) {
                        state.goal = Some(goal);
                        if g.guard {
                            state.offset = formation.slot(nth as usize);
                        }
                    }
                }
                if role.flight {
                    state.flight = Some(flight);
                    // The first of a flight leads it; the others take the slots behind.
                    if k > 0 && !ordered {
                        state.offset = formation.slot(k as usize - 1);
                    }
                }
            }
            if role.flight {
                w.groups[flight].push(id);
            }
            self.roles[i].members.push(id);
            w.groups[i].push(id);
            if w.time > self.start {
                self.arrivals.push(id);
            }
        }
        self.mark_way_out(w, i);
        Ok(n as usize)
    }

    /// A role of parts (`part_of:`) has no craft of its own: its members are the modules of role
    /// `ship`'s members whose class it names. They are in the battle already, and are now also what
    /// goals, conditions, `holds_out:` and `falls:` can speak of.
    fn find_parts(&mut self, w: &mut World, i: usize, ship: usize) -> usize {
        let role = &self.def.roles[i];
        let ours = |m: &ShipId| {
            let class = w.get(*m).map(|s| &w.rules.ship(s.class).id);
            class.is_some_and(|c| role.classes.iter().any(|k| k.eq_ignore_ascii_case(c)))
        };
        let parts: Vec<ShipId> = self.roles[ship].mounts.iter().map(|(_, m)| *m).filter(ours).collect();
        for m in &parts {
            let mine = w.get(self.player).map(|s| s.faction);
            if let Some(s) = w.get_mut(*m) {
                s.priority |= role.priority;
                if role.protect {
                    s.protected_by = mine;
                }
            }
        }
        w.groups.resize(w.groups.len().max(self.def.roles.len()), Vec::new());
        // (A second wave of the ship finds the first one's parts again: those are known.)
        let known = &self.roles[i].members;
        let new: Vec<ShipId> = parts.into_iter().filter(|m| !known.contains(m)).collect();
        w.groups[i].extend(&new);
        self.roles[i].members.extend(&new);
        new.len()
    }

    /// Members shot down to their role's `yields:` give up, once each.
    fn give_up(&self, w: &mut World, lines: &mut Vec<String>) {
        let rules = w.rules.clone();
        for (r, def) in self.roles.iter().zip(&self.def.roles) {
            let Some(how) = &def.yields else { continue };
            for m in &r.members {
                let Some(s) = w.get_mut(*m).filter(|s| !s.yielded) else { continue };
                if s.hull <= how.hull * rules.ship(s.class).hull {
                    s.yielded = true;
                    lines.push(how.line.replace("{name}", &s.name));
                }
            }
        }
    }

    /// Whether condition `e` holds now.
    fn holds(&mut self, w: &World, e: &crate::script::Expr) -> bool {
        let cx = BattleCx { world: w, run: self, rng: Cell::new(self.rng) };
        let ok = e.test(&cx);
        let r = cx.rng.get();
        self.rng = r;
        ok
    }

    /// The number `e` stands for now, as a whole one.
    fn counted(&self, w: &World, e: &crate::script::Expr) -> u32 {
        // (Rust: `as` turns a negative number into 0 and one that is too big into the biggest.)
        match e.eval(&BattleCx { world: w, run: self, rng: Cell::new(self.rng) }) {
            Value::Num(n) => n.round() as u32,
            Value::Bool(b) => u32::from(b),
        }
    }

    /// What the mission says about its end as it is now: the first of its `debrief_if:` that
    /// fits, else what it always says about `result`.
    pub fn closing_words(&self, w: &World, result: &str) -> String {
        let cx = BattleCx { world: w, run: self, rng: Cell::new(self.rng) };
        match self.def.debrief_if.iter().find(|(r, when, _)| r == result && when.test(&cx)) {
            Some((_, _, text)) => self.def.with_names(text),
            None => self.def.closing_words(result),
        }
    }

    /// Counts what each side has lost so far.
    fn count(&mut self, w: &World) {
        let me = w.ships[self.player.index as usize].faction;
        // Captures come from this tick's events; destroyed and retreated
        //    are read from each member's state, so damage dealt outside a tick counts too.
        for e in &w.events {
            if let SimEvent::Destroyed { ship, .. } = e {
                let s = &w.ships[ship.index as usize];
                let class = w.rules.ship(s.class);
                let counted = self.roles.iter().any(|r| r.members.contains(ship));
                if class.kind == ShipKind::Mine && w.rules.hostile(me, s.faction) && !counted {
                    self.mines.push(class.id.clone());
                }
            }
            if let SimEvent::Captured { captor, prize } = e {
                let ours = w.ships[captor.index as usize].faction == me;
                // (A ship that was raced for goes home as a ship, not as a prize.)
                let raced = self.def.claim.is_some() && self.hulk() == Some(*prize);
                if ours && !raced && w.rules.hostile(me, w.ships[prize.index as usize].faction) {
                    self.taken.push(*prize);
                }
                if let Some(r) = self.roles.iter_mut().find(|r| r.members.contains(prize)) {
                    r.captured += 1;
                }
                if let Some(r) = self.roles.iter_mut().find(|r| r.mounts.iter().any(|(_, m)| m == prize)) {
                    r.taken += 1;
                }
            }
        }
        let (mut kills, mut losses) = (0, 0);
        let mut destroyed_classes = Vec::new();
        let mut lost_classes = Vec::new();
        let pods = self.def.claim.as_ref().and_then(|c| c.pods);
        for (i, r) in self.roles.iter_mut().enumerate() {
            let (mut destroyed, mut departed, mut beaten_off) = (0u32, 0u32, 0u32);
            let rule = w.rules.flight.disabled.as_ref().is_some_and(|d| d.beaten);
            for m in &r.members {
                let s = &w.ships[m.index as usize];
                let gone = w.get(*m).is_none();
                if !gone {
                    continue;
                }
                if w.same_slot(*m) && s.departed {
                    departed += 1;
                    let for_good = s.fleeing || self.taken.contains(m);
                    beaten_off += u32::from(rule && for_good && w.rules.hostile(me, s.faction));
                } else {
                    destroyed += 1;
                    if r.stolen.contains(m) {
                        continue; // ours, whoever flew it: no kill
                    }
                    if pods == Some(i) {
                        continue; // nobody is proud of that
                    }
                    if w.rules.hostile(me, s.faction) {
                        kills += 1;
                        destroyed_classes.push(w.rules.ship(s.class).id.clone());
                    } else if s.faction == me {
                        losses += 1;
                        lost_classes.push(w.rules.ship(s.class).id.clone());
                    }
                }
            }
            r.destroyed = destroyed;
            r.beaten_off = beaten_off;
            r.retreated = departed.saturating_sub(r.captured);
        }
        (self.kills, self.losses) = (kills, losses);
        (self.destroyed, self.lost) = (destroyed_classes, lost_classes);
    }

    /// Referees one tick (call after `World::step`). Returns lines for the pilot's
    /// message display (chatter and battle actions).
    pub fn update(&mut self, w: &mut World) -> Vec<String> {
        let mut lines = Vec::new();
        self.voices.clear();
        self.open_ways(w);
        self.cut_power(w);
        self.superweapons(w);
        self.change_errands(w);
        self.follow_orders(w, &mut lines);
        if self.debrief.is_some() {
            self.aftermath(w);
            self.close_gates(w);
            return lines;
        }
        // 1. Losses.
        self.scuttle(w);
        self.fall(w);
        self.count(w);
        self.give_up(w, &mut lines);
        self.surrender(w, &mut lines);
        self.inspect(w, &mut lines);
        self.deliver(w);
        self.carry_passenger(w, &mut lines);
        self.board(w, &mut lines);
        self.race(w, &mut lines);
        self.note_docked(w);
        self.turn_coats(w);
        self.stand_or_run(w);
        self.send_grapplers(w);
        self.hold_pods(w);
        // 2. Arrivals, waves, chatter and optional objectives.
        self.second_part(w, &mut lines);
        let check = MissionRun::holds;
        // For what comes next and for the win, helpless enemies are beaten ones.
        let won = MissionRun::holds_beaten;
        let def = self.def.clone();
        for i in 0..self.def.roles.len() {
            if let Some(cond) = def.roles[i].arrive.as_ref().filter(|_| !self.roles[i].arrived) {
                // The condition need hold only once; then the delay runs, whatever comes.
                if self.roles[i].due.is_none() && won(self, w, cond) {
                    let (lo, hi) = def.roles[i].delay;
                    let wait = if hi > 0.0 { lo + (hi - lo) * next(&mut self.rng) } else { 0.0 };
                    // (Not before the jump point has been open for as long as it should.)
                    let wait = wait.max(Self::notice(w, &def.roles[i].at));
                    self.roles[i].due = Some(w.time + wait as f64);
                }
                if let Some(due) = self.roles[i].due {
                    self.roles[i].gate = self.announce(w, &def.roles[i].at, due, self.roles[i].gate);
                }
                if self.roles[i].due.is_some_and(|t| w.time >= t) && !self.port_shut(w, &def.roles[i].at) {
                    self.gate = self.roles[i].gate;
                    if let Err(e) = self.spawn_role(w, i, None, None) {
                        lines.push(format!("MISSION ERROR: {e}"));
                    }
                }
            }
        }
        for k in 0..self.def.waves.len() {
            let wave = &def.waves[k];
            // A repeating wave may come again once its interval has passed.
            let times = self.waves_done[k];
            if times >= wave.times || (times > 0 && w.time < self.waves_again[k]) {
                continue;
            }
            if self.waves_due[k].is_none() && won(self, w, &wave.when) {
                let (lo, hi) = wave.after;
                let wait = if hi > lo { lo + (hi - lo) * next(&mut self.rng) } else { lo };
                let wait = wait.max(Self::notice(w, wave.at.as_ref().unwrap_or(&def.roles[wave.role].at)));
                self.waves_due[k] = Some(w.time + wait as f64);
            }
            // Called off: the reason for it is gone before it came.
            if self.waves_due[k].is_some() && wave.still.as_ref().is_some_and(|e| !check(self, w, e)) {
                (self.waves_due[k], self.waves_gate[k]) = (None, None);
            }
            if let Some(due) = self.waves_due[k] {
                let at = wave.at.as_ref().unwrap_or(&def.roles[wave.role].at);
                self.waves_gate[k] = self.announce(w, at, due, self.waves_gate[k]);
            }
            let shut = self.port_shut(w, wave.at.as_ref().unwrap_or(&def.roles[wave.role].at));
            if self.waves_due[k].is_some_and(|t| w.time >= t) && !shut {
                self.waves_due[k] = None;
                self.gate = self.waves_gate[k].take();
                self.waves_done[k] += 1;
                if let Some(e) = wave.every {
                    self.waves_again[k] = w.time + e as f64;
                }
                self.orders.from_wave = Some(k);
                if let Err(e) = self.spawn_role(w, wave.role, wave.count, wave.at.as_ref()) {
                    lines.push(format!("MISSION ERROR: {e}"));
                }
                self.orders.from_wave = None;
            }
        }
        self.close_gates(w);
        // Those who have just come may have to hold out from their first moment on.
        self.superweapons(w);
        // Boarders who have just come know at once where to go: without a ship to dock with they
        // would turn back.
        if let Some(b) = &def.boarding {
            self.point_boarders(w, b);
        }
        for k in 0..self.def.chatter.len() {
            let c = &def.chatter[k];
            if self.chatter_done[k] {
                continue;
            }
            if !check(self, w, &c.when) {
                self.chatter_since[k] = None; // the wait begins again
                continue;
            }
            let since = *self.chatter_since[k].get_or_insert(w.time);
            if w.time - since >= c.after as f64 {
                self.chatter_done[k] = true;
                lines.push(c.line.clone());
                if c.voice_clip.is_some() || c.speaker_set.is_some() {
                    self.voices.push(Spoken { line: lines.len() - 1, clip: c.voice_clip, speaker: c.speaker_set });
                }
            }
        }
        for k in 0..self.def.optional.len() {
            if !self.optional_met[k] && check(self, w, &def.optional[k].1) {
                self.optional_met[k] = true;
            }
        }
        for (k, task) in def.tasks.iter().enumerate() {
            if !self.tasks_met[k] && task.when.as_ref().is_some_and(|c| won(self, w, c)) {
                self.tasks_met[k] = true;
                // (A surprise stays one until the debriefing.)
                if !task.hidden {
                    lines.push(format!("{} objective: {}", task.tier.name(), task.text));
                }
            }
        }
        // 3. The end.
        let time = (w.time - self.start) as f32;
        let me = &w.ships[self.player.index as usize];
        let player_gone = me.departed;
        // `same_slot` guards against a reused slot: a destroyed player's slot may hold a
        // new ship later, and that ship's state says nothing about the player.
        // A dead pilot (`damage.pilot_injury`) loses the craft as surely as its hull.
        let player_killed = !w.same_slot(self.player) || !me.alive || me.pilot_health.is_some_and(|h| h < 0.0);
        // (For a few seconds nobody flies, and then the player has another craft.)
        let player_killed = player_killed && (player_gone || !self.relay(w));
        if !self.secured && def.secured.as_ref().is_some_and(|c| won(self, w, c)) {
            self.secured = true;
        }
        let over = w.battle_over_at.is_some_and(|t| w.time >= t);
        let result = if self.secured {
            // Won whatever comes now; it only has to end.
            // (With nobody left to fight it is over, and the prizes are ours.)
            let done = match &def.over {
                Some(c) => won(self, w, c),
                None => self.only_helpless(w),
            };
            (player_gone || player_killed || over || done || self.leaving).then_some("win")
        } else if player_gone {
            Some("retreat")
        } else if player_killed {
            // Checked before the mission's own conditions, so the debrief says what
            // actually happened ("your craft was destroyed"), not the lose text, which
            // usually describes the objective failing (e.g. the base falling).
            Some("killed")
        } else if def.lose.as_ref().is_some_and(|c| check(self, w, c)) {
            Some("lose")
        } else if def.win.as_ref().is_some_and(|c| won(self, w, c)) {
            Some("win")
        } else if def.draw.as_ref().is_some_and(|c| check(self, w, c)) {
            Some("draw")
        } else if let Some(t) = self.def.timer.as_ref().filter(|(after, _)| time >= *after) {
            Some(t.1.as_str())
        } else if over {
            // A Nova bomb's battle end (`ends_battle_after`) with no objective deciding it:
            // the flight ends as a draw (derived: the original's evaluators decide; write
            // `win: battle_over and …` for a mission that knows).
            Some("draw")
        } else {
            None
        };
        if let Some(result) = result {
            let result = result.to_string();
            let mut campaign = Vec::new();
            // A mission without its own `killed` outcomes counts it as a loss.
            let has_own = self.def.outcomes.iter().any(|(r, _)| r == "killed");
            let key = if result == "killed" && !has_own { "lose" } else { result.as_str() };
            let mut rng = self.rng;
            for a in self.def.outcome(key) {
                if let Some(program) = &a.program {
                    // A script outcome: run it now, against the battle as it ended.
                    let cx = BattleCx { world: w, run: self, rng: Cell::new(rng) };
                    let mut host = BattleHost { cx, lines: Vec::new(), campaign: Vec::new() };
                    if program.run(&mut host).is_err() {
                        host.lines
                            .push(format!("SCRIPT STOPPED: {} used its whole operation budget", program.reference()));
                    }
                    rng = host.cx.rng.get();
                    lines.append(&mut host.lines);
                    campaign.append(&mut host.campaign);
                    continue;
                }
                match a.scope {
                    Scope::Battle => lines.extend(a.args.first().cloned()),
                    Scope::Campaign => campaign.push(a.display()),
                    Scope::Object => {}
                }
            }
            self.rng = rng;
            // What had to be so at the end counts only for the winner, who stayed for it.
            for (k, task) in def.tasks.iter().enumerate() {
                if let Some(c) = &task.keep {
                    let reached = task.when.is_none() || self.tasks_met[k];
                    self.tasks_met[k] = reached && result == "win" && won(self, w, c);
                }
                let times = task.each.as_ref().map_or(1, |e| self.counted(w, e));
                self.tasks_met[k] |= task.each.is_some() && times > 0;
                for _ in 0..if self.tasks_met[k] { times } else { 0 } {
                    for a in &task.reward {
                        match a.scope {
                            Scope::Battle => lines.extend(a.args.first().cloned()),
                            Scope::Campaign => campaign.push(a.display()),
                            Scope::Object => {}
                        }
                    }
                }
            }
            let text = self.closing_words(w, &result);
            lines.push(match result.as_str() {
                "win" => "MISSION ACCOMPLISHED".into(),
                "lose" => "MISSION FAILED".into(),
                "draw" => "MISSION ENDED".into(),
                "killed" => "YOUR CRAFT WAS DESTROYED".into(),
                _ => "LEFT THE BATTLE".into(),
            });
            let cargo = self.def.cargo.and_then(|r| self.roles.get(r)).map(|r| cargo_share(w, r));
            let prisoners =
                self.def.cargo.filter(|_| self.def.prisoners).and_then(|r| self.roles.get(r)).map_or(0, |r| r.taken);
            let result_won = result == "win";
            self.debrief = Some(Debrief {
                player_lost: player_killed && !player_gone,
                cargo,
                ward: self.ward_hull(w),
                prisoners,
                claim: self.claim_report(w),
                ships: self.ship_reports(w),
                result,
                text,
                optional: {
                    let old = self.def.optional.iter().zip(&self.optional_met).map(|((k, _), m)| (k.clone(), *m));
                    let tasks = self.def.tasks.iter().zip(&self.tasks_met);
                    let told = tasks.filter(|(t, met)| **met || !t.hidden);
                    let count = |t: &crate::content::mission::TaskDef| match (&t.each, &t.of) {
                        (Some(n), Some(of)) => format!(" ({} of {})", self.counted(w, n), self.counted(w, of)),
                        (Some(n), None) => format!(" ({})", self.counted(w, n)),
                        _ => String::new(),
                    };
                    let line =
                        |t: &crate::content::mission::TaskDef| format!("{}: {}{}", t.tier.name(), t.text, count(t));
                    old.chain(told.map(|(t, m)| (line(t), *m))).collect()
                },
                campaign,
                kills: self.kills,
                losses: self.losses,
                seconds: time,
                destroyed: self.destroyed.iter().chain(&self.mines).cloned().collect(),
                lost: self.lost.clone(),
                saved: if result_won { self.saved(w) } else { Vec::new() },
            });
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::mission::MissionDef;
    use crate::content::schema::Get;
    use crate::formats::yaml;
    use crate::sim::test_support::{rules, shapes};

    pub(super) fn mission(text: &str) -> (World, MissionRun) {
        let r = rules();
        let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
        let doc = yaml::parse(text).unwrap();
        let def = MissionDef::parse("t", Get(&doc), 0, &classes, &r.difficulty_levels).unwrap();
        let s = shapes(&r);
        MissionRun::start(&def, r, s, None).unwrap()
    }

    #[test]
    fn what_became_of_a_member_is_not_changed_by_later_arrivals() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  foe: {class: raider, count: 2, at: {distance: 9km}}\nobjectives: {win: destroyed_all(foe)}\n",
        );
        let first = m.roles[0].members[0];
        w.get_mut(first).unwrap().departed = true;
        w.get_mut(first).unwrap().alive = false;
        m.update(&mut w);
        assert_eq!((m.roles[0].retreated, m.roles[0].destroyed), (1, 0));
        let class = w.ships[0].class;
        w.spawn(class, w.ships[0].faction, "late", Vec3::X * 5000.0, Quat::IDENTITY, Pilot::External);
        m.update(&mut w);
        assert_eq!((m.roles[0].retreated, m.roles[0].destroyed, m.kills()), (1, 0, 0));
    }

    #[test]
    fn what_is_left_of_the_enemy_is_known_with_its_damage() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  foes: {class: raider, count: 4, ai: idle, at: {distance: 9km}}\n  late: {class: raider, count: 2, arrive: \"time > 1h\", at: {distance: 9km}}\nobjectives: {win: time > 1h}\n",
        );
        run(&mut w, &mut m, 0.5);
        let foes = m.roles[0].members.clone();
        let full = w.rules.ship(w.get(foes[0]).unwrap().class).hull;
        kill(&mut w, foes[0]);
        w.get_mut(foes[1]).unwrap().disabled = true;
        w.get_mut(foes[2]).unwrap().hull = full * 0.5;
        // One damaged, one whole; and the two that were still to come.
        let hulls: Vec<f32> = m.enemies_alive(&w).iter().map(|(_, h)| *h).collect();
        assert_eq!(hulls, [0.5, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn a_decided_battle_keeps_counting_while_enemies_are_left() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  foes: {class: raider, count: 2, ai: idle, at: {distance: 9km}}\nobjectives: {win: time > 0.5s}\noutcomes: {win: [score(won)]}\n",
        );
        std::sync::Arc::make_mut(&mut w.rules).flight.stay_for_enemies = true;
        run(&mut w, &mut m, 1.0);
        let foes = m.roles[0].members.clone();
        assert_eq!((m.debrief.as_ref().unwrap().result.as_str(), m.enemies_left(&w)), ("win", 2));
        // One is shot down afterwards, the other shot helpless: nobody is left to fight.
        kill(&mut w, foes[0]);
        m.update(&mut w);
        assert_eq!((m.debrief.as_ref().unwrap().kills, m.enemies_left(&w)), (1, 1));
        w.get_mut(foes[1]).unwrap().disabled = true;
        assert_eq!(m.enemies_left(&w), 0);
        // Jumping out is no retreat any more, and what was won is kept.
        crate::sim::systems::depart_for_test(&mut w, m.player);
        m.update(&mut w);
        let d = m.debrief.as_ref().unwrap();
        assert!(m.player_departed(&w) && !d.player_lost);
        assert_eq!((d.result.as_str(), d.campaign.clone()), ("win", vec!["score(won)".to_string()]));
    }

    /// With enemies about, a won battle is left by a jump point; without any, from anywhere.
    #[test]
    fn a_decided_battle_is_left_by_a_jump_point_while_enemies_are_about() {
        for objective in ["win", "secured"] {
            let (mut w, mut m) = mission(&format!(
                "player: {{class: fighter}}\nroles:\n  foe: {{class: raider, ai: idle, at: {{distance: 9km}}}}\nobjectives: {{{objective}: time > 0.5s}}\n",
            ));
            let us = w.ships[m.player.index as usize].faction;
            let foe = m.roles[0].members[0];
            // (Without the rule nothing holds the player back.)
            run(&mut w, &mut m, 1.0);
            m.update(&mut w); // (the ways open the tick after)
            assert_eq!((m.enemies_holding(&w), w.jump_free), (0, Some(us)), "{objective}");
            std::sync::Arc::make_mut(&mut w.rules).flight.stay_for_enemies = true;
            m.update(&mut w);
            assert_eq!((m.enemies_holding(&w), w.jump_free), (1, None), "{objective}");
            w.get_mut(foe).unwrap().disabled = true;
            m.update(&mut w);
            assert_eq!((m.enemies_holding(&w), w.jump_free), (0, Some(us)), "{objective}");
        }
    }

    /// Leaving by the pause menu: what is won stays won, whether the craft comes home or not.
    #[test]
    fn leaving_a_secured_battle_is_a_win() {
        for gives_up in [false, true] {
            let (mut w, mut m) = mission(
                "player: {class: fighter}\nroles:\n  foe: {class: raider, ai: idle, at: {distance: 9km}}\nobjectives: {win: time > 1h, secured: time > 0.5s}\n",
            );
            m.leave(&mut w, gives_up);
            assert!(m.debrief.is_none(), "nothing is decided yet: a retreat");
            run(&mut w, &mut m, 1.0);
            assert!(m.secured && m.debrief.is_none());
            m.leave(&mut w, gives_up);
            let d = m.debrief.as_ref().unwrap();
            assert_eq!((d.result.as_str(), d.player_lost), ("win", gives_up));
        }
    }

    /// `goal: {attack: player}`: past a nearer wingman, and however many are after the player already.
    #[test]
    fn a_goal_can_be_the_player() {
        let target = |goal: &str| {
            let (mut w, mut m) = mission(&format!(
                "player: {{class: fighter}}\nroles:\n  mate: {{class: fighter, ai: idle, at: {{distance: 1km}}}}\n  foe: {{class: raider, at: {{distance: 2km}}{goal}}}\nobjectives: {{win: time > 1h}}\n"
            ));
            run(&mut w, &mut m, 1.0);
            (w.get(m.roles[1].members[0]).unwrap().target, m.player, m.roles[0].members[0])
        };
        let (t, _, mate) = target("");
        assert_eq!(t, Some(mate), "the nearest, without a goal");
        let (t, me, _) = target(", goal: {attack: player}");
        assert_eq!(t, Some(me));
    }

    /// `jump_only:`: a won battle with nobody left in it is still left by a jump point.
    #[test]
    fn with_jump_only_the_drive_never_works_elsewhere() {
        for (key, free) in [("", true), ("jump_only: yes\n", false)] {
            let (mut w, mut m) = mission(&format!(
                "player: {{class: fighter}}\n{key}roles:\n  foe: {{class: raider, ai: idle, at: {{distance: 9km}}}}\nobjectives: {{win: time > 1h, secured: time > 0.5s}}\n"
            ));
            run(&mut w, &mut m, 1.0);
            m.update(&mut w);
            assert!(m.secured);
            assert_eq!(w.jump_free.is_some(), free);
        }
    }

    #[test]
    fn a_line_with_after_waits_until_its_condition_has_held_that_long() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  foe: {class: raider, ai: idle, at: {distance: 3km}}\n\
             chatter: [{when: \"near(foe, 2km)\", after: 1s, line: Run}]\nobjectives: {win: time > 1h}\n",
        );
        let foe = m.roles[0].members[0];
        let said = |w: &mut World, m: &mut MissionRun, seconds: f32| {
            let mut lines = Vec::new();
            for _ in 0..(seconds / crate::sim::TICK) as usize {
                w.step();
                lines.extend(m.update(w));
            }
            lines
        };
        // Not for a condition that holds for a moment only.
        w.get_mut(foe).unwrap().position = Vec3::NEG_Z * 1000.0;
        assert!(said(&mut w, &mut m, 0.7).is_empty());
        w.get_mut(foe).unwrap().position = Vec3::NEG_Z * 3000.0;
        assert!(said(&mut w, &mut m, 0.7).is_empty());
        w.get_mut(foe).unwrap().position = Vec3::NEG_Z * 1000.0;
        assert!(said(&mut w, &mut m, 0.7).is_empty());
        assert_eq!(said(&mut w, &mut m, 0.7), ["Run"]);
        assert!(said(&mut w, &mut m, 2.0).is_empty(), "once");
    }

    #[test]
    fn a_craft_shot_down_after_the_win_is_lost_but_the_win_stands() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  foes: {class: raider, ai: idle, at: {distance: 9km}}\nobjectives: {win: time > 0.5s}\n",
        );
        std::sync::Arc::make_mut(&mut w.rules).flight.stay_for_enemies = true;
        run(&mut w, &mut m, 1.0);
        let me = m.player;
        kill(&mut w, me);
        m.update(&mut w);
        let d = m.debrief.as_ref().unwrap();
        assert!(d.player_lost && d.result == "win" && m.player_out(&w));
    }

    #[test]
    fn a_destroyed_enemy_mine_is_reported_but_is_no_kill() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  foe: {class: raider, ai: idle, at: {distance: 9km}}\nobjectives: {win: destroyed_all(foe)}\n",
        );
        let mine = w.rules.ships.iter().position(|c| c.id == "mine").unwrap();
        let mine = crate::content::rules::ShipClassId(mine as _);
        let red = w.rules.ship(mine).faction;
        let id = w.spawn(mine, red, "mine", Vec3::X * 7000.0, Quat::IDENTITY, Pilot::External);
        w.events.clear();
        kill(&mut w, id);
        m.update(&mut w);
        w.events.clear();
        assert_eq!(m.kills(), 0);
        kill(&mut w, m.roles[0].members[0]);
        m.update(&mut w);
        let d = m.debrief.as_ref().unwrap();
        assert_eq!((d.kills, d.destroyed.clone()), (1, vec!["raider".to_string(), "mine".into()]));
    }

    #[test]
    fn a_role_that_cannot_arrive_says_so_once_and_leaves_nothing_behind() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  foe: {class: raider, destroyed_systems: [cloak], arrive: time > 0.1s, at: {distance: 9km}}\nobjectives: {win: time > 100s}\n",
        );
        let ships = w.ships.len();
        let lines = run(&mut w, &mut m, 1.0);
        assert_eq!(lines.iter().filter(|l| l.contains("no system 'cloak'")).count(), 1, "{lines:?}");
        assert_eq!(w.ships.len(), ships);
    }

    /// Destroys a ship outright (shields and armour first, so the hit lands on the hull).
    fn kill(w: &mut World, id: ShipId) {
        let s = w.get_mut(id).unwrap();
        (s.shield_fore, s.shield_aft, s.armor, s.armor_aft) = (0.0, 0.0, 0.0, 0.0);
        crate::sim::combat::apply_damage(w, id, 1e9, Vec3::ZERO);
    }

    pub(super) fn run(w: &mut World, m: &mut MissionRun, secs: f32) -> Vec<String> {
        let mut out = Vec::new();
        for _ in 0..(secs / crate::sim::TICK) as usize {
            w.step();
            out.extend(m.update(w));
            if m.debrief.is_some() {
                break;
            }
        }
        out
    }

    #[test]
    fn the_condition_console_evaluates_against_the_battle_without_changing_it() {
        let (w, m) = mission(
            "player: {class: fighter}\nroles:\n  foes: {class: raider, count: 3, ai: idle, at: {distance: 2km, bearing: [90, 0], spread: 100m}}\nobjectives: {win: destroyed_all(foes)}\n",
        );
        assert_eq!(m.evaluate(&w, "count(foes)", &[]).as_deref(), Ok("3"));
        assert_eq!(m.evaluate(&w, "destroyed_all(foes)", &[]).as_deref(), Ok("false"));
        assert!(m.evaluate(&w, "count(friends)", &[]).is_err(), "an unknown role is an error");
        let before = m.rng;
        let _ = m.evaluate(&w, "random(0.5)", &[]);
        assert_eq!(m.rng, before, "looking never changes the battle");
    }

    #[test]
    fn a_nova_battle_end_is_a_draw_unless_an_objective_decides() {
        // `battle_over` with no objective: a draw.
        let (mut w, mut m) = mission("player: {class: fighter}\nroles:\n  foes: {class: raider, ai: idle}\nobjectives: {win: destroyed_all(foes)}\n");
        w.battle_over_at = Some(w.time + 1.0);
        run(&mut w, &mut m, 2.0);
        assert_eq!(m.debrief.as_ref().unwrap().result, "draw");
        // A final mission can make it a win (the original: an X-COM Patton still there).
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  patton: {class: base, ai: idle}\nobjectives: {win: battle_over and alive(patton)}\n",
        );
        assert_eq!(m.evaluate(&w, "nova_time", &[]).as_deref(), Ok("-1"));
        w.nova_at = Some(w.time);
        w.battle_over_at = Some(w.time + 1.0);
        run(&mut w, &mut m, 2.0);
        assert_eq!(m.debrief.as_ref().unwrap().result, "win");
    }

    #[test]
    fn roles_are_placed_counted_and_faced_at_the_player() {
        let (w, m) = mission(
            "player: {class: fighter}\nroles:\n  foes: {class: raider, count: 3, ai: idle, at: {distance: 2km, bearing: [90, 0], spread: 100m}}\n  later: {class: raider, arrive: time > 1s}\nobjectives: {win: destroyed_all(foes)}\n",
        );
        assert_eq!(m.roles[0].members.len(), 3);
        assert!(!m.roles[1].arrived, "arrives later");
        let s = w.get(m.roles[0].members[1]).unwrap();
        // Bearing 90° (yaw left): the middle member is 2 km along −X.
        assert!((s.position - Vec3::new(-2000.0, 0.0, 0.0)).length() < 1.0, "{:?}", s.position);
        assert!(s.forward().dot(Vec3::X) > 0.99, "facing the player");
    }

    #[test]
    fn nothing_enters_on_top_of_the_player_or_another_craft() {
        for (n, clear) in [(1, 200.0), (2, 200.0), (3, 200.0), (1, 0.0), (3, 0.0)] {
            let key = if clear > 0.0 { format!(", clear: {clear}m") } else { String::new() };
            let (w, m) = mission(&format!(
                "player: {{class: fighter}}\nroles:\n  ward: {{class: raider, count: {n}, ai: idle, protect: true, at: {{distance: 0m, spread: 30m{key}}}}}\nobjectives: {{win: time > 9s}}\n",
            ));
            assert_eq!(m.roles[0].members.len(), n);
            let least = if clear > 0.0 { clear } else { crate::content::mission::CLEARANCE };
            let all = w.live_ids();
            for (i, a) in all.iter().enumerate() {
                for b in &all[i + 1..] {
                    let (a, b) = (w.get(*a).unwrap(), w.get(*b).unwrap());
                    let hulls = w.shapes[a.class.0 as usize].radius + w.shapes[b.class.0 as usize].radius;
                    let gap = a.position.distance(b.position) - hulls;
                    assert!(gap >= least - 0.01 && gap < 1000.0, "{n} of them: a gap of {gap} m");
                }
            }
        }
    }

    #[test]
    fn wingmen_take_successive_slots_of_their_formation() {
        let (w, m) = mission(
            "player: {class: fighter}\nroles:\n  a: {class: fighter, ai: wingman, count: 2, at: {distance: 0m}}\n  b: {class: fighter, ai: wingman, at: {distance: 0m}}\nobjectives: {win: time > 9s}\n",
        );
        // The test rules define no formations: the built-in vee (60 m) applies.
        let slot = |id: ShipId| match &w.get(id).unwrap().pilot {
            Pilot::Ai(s) => s.offset,
            _ => panic!("an AI pilot"),
        };
        let vee = crate::content::formation::FormationDef::fallback();
        assert_eq!(slot(m.roles[0].members[0]), vee.slot(0));
        assert_eq!(slot(m.roles[0].members[1]), vee.slot(1));
        assert_eq!(slot(m.roles[1].members[0]), vee.slot(2), "the second role continues the formation");
    }

    #[test]
    fn a_line_of_chatter_tells_who_says_it() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  foe: {class: raider, ai: idle, at: {distance: 3km}}\n\
             chatter:\n  - {when: time > 0.1s, line: Nobody}\n  - {when: time > 0.1s, line: Somebody}\n\
             objectives: {win: destroyed_all(foe), lose: not player_alive}\n",
        );
        // The rules link a speaker's name to its voice set; the test does it by hand.
        std::sync::Arc::make_mut(&mut m.def).chatter[1].speaker_set = Some(5);
        for _ in 0..30 {
            w.step();
            let lines = m.update(&mut w);
            if !lines.is_empty() {
                assert_eq!(lines, ["Nobody", "Somebody"]);
                assert_eq!(m.voices, [Spoken { line: 1, clip: None, speaker: Some(5) }]);
                w.step();
                m.update(&mut w);
                assert!(m.voices.is_empty(), "only of the last lines");
                return;
            }
        }
        panic!("nothing was said");
    }

    #[test]
    fn arrivals_waves_chatter_and_a_win() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  foes: {class: raider, count: 1, ai: idle, at: {distance: 3km}}\n  late: {class: raider, ai: idle, arrive: time > 0.5s, at: {distance: 4km}}\n\
             waves:\n  - {role: foes, when: destroyed_all(foes), count: 2}\n\
             chatter:\n  - {when: arrived(late), line: Here they come}\n\
             objectives: {win: count(foes) == 0 and arrived(late) and destroyed_any(foes) and time > 2s, lose: not player_alive}\n\
             optional: {quick: time < 100s}\n\
             outcomes: {win: [message(Well flown), score(won), money(+500)]}\ndebrief: {win: Good show}\n",
        );
        let lines = run(&mut w, &mut m, 1.0);
        assert!(m.roles[1].arrived && lines.contains(&"Here they come".to_string()));
        // Destroy the first foe: the wave brings two more.
        kill(&mut w, m.roles[0].members[0]);
        run(&mut w, &mut m, 0.2);
        assert_eq!((m.roles[0].members.len(), m.roles[0].destroyed), (3, 1), "a wave of two");
        for &id in &m.roles[0].members[1..3] {
            kill(&mut w, id);
        }
        let lines = run(&mut w, &mut m, 3.0);
        let d = m.debrief.clone().expect("won");
        assert_eq!((d.result.as_str(), d.text.as_str()), ("win", "Good show"));
        assert_eq!(d.campaign, vec!["score(won)".to_string(), "money(+500)".to_string()]);
        assert_eq!(d.optional, vec![("quick".to_string(), true)]);
        assert!(lines.contains(&"Well flown".to_string()) && lines.contains(&"MISSION ACCOMPLISHED".to_string()));
        assert_eq!(d.kills, 3);
        assert_eq!(d.destroyed.len(), 3, "one class id per enemy destroyed");
    }

    /// A craft that yields is stopped by any gun, and only then can it be boarded.
    #[test]
    fn a_craft_that_yields_is_disabled_and_can_then_be_inspected() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  boat: {class: fighter, ai: idle, at: {distance: 300m}, yields: {hull: 50%, line: \"{name} stops\"}, inspect: {range: 400m, time: 1s, disabled: yes}}\n\
             objectives: {win: inspected(boat) == 1, lose: destroyed_all(boat)}\n",
        );
        let boat = m.roles[0].members[0];
        w.get_mut(m.player).unwrap().target = Some(boat);
        run(&mut w, &mut m, 1.5);
        assert!(m.roles[0].inspected.is_empty(), "it is still under way");
        w.get_mut(boat).unwrap().hull *= 0.4;
        let lines = run(&mut w, &mut m, 0.5);
        assert_eq!(lines.iter().filter(|l| l.ends_with("stops")).count(), 1, "{lines:?}");
        assert!(w.get(boat).unwrap().disabled);
        run(&mut w, &mut m, 1.5);
        assert_eq!(m.debrief.as_ref().map(|d| d.result.as_str()), Some("win"));
    }

    /// Holding a craft as the target within range for the time inspects it, once.
    #[test]
    fn craft_are_inspected_by_holding_them_in_range() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  boats: {class: fighter, ai: idle, count: 2, at: {distance: 300m, spread: 100m}, inspect: {range: 400m, time: 1s, line: \"Looked at {name}\"}}\n\
             objectives: {win: inspected(boats) == 2}\n",
        );
        run(&mut w, &mut m, 1.5);
        assert!(m.roles[0].inspected.is_empty(), "nothing targeted");
        let (a, b) = (m.roles[0].members[0], m.roles[0].members[1]);
        w.get_mut(m.player).unwrap().target = Some(a);
        run(&mut w, &mut m, 0.5);
        assert!(m.roles[0].inspected.is_empty(), "not long enough");
        let lines = run(&mut w, &mut m, 1.0);
        assert!(lines.iter().any(|l| l.starts_with("Looked at boats.1")), "{lines:?}");
        let lines = run(&mut w, &mut m, 2.0);
        assert!(lines.is_empty() && m.debrief.is_none(), "once each");
        // Out of range the second does not count; back in range it does, and wins.
        let near = w.get(b).unwrap().position;
        w.get_mut(b).unwrap().position = near * 5.0;
        w.get_mut(m.player).unwrap().target = Some(b);
        run(&mut w, &mut m, 1.5);
        assert_eq!(m.roles[0].inspected.len(), 1);
        w.get_mut(b).unwrap().position = near;
        run(&mut w, &mut m, 1.5);
        assert_eq!(m.debrief.as_ref().map(|d| d.result.as_str()), Some("win"));
    }

    #[test]
    fn lose_beats_win_and_the_timer_ends_it() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  ward: {class: fighter, ai: idle, protect: true, at: {distance: 1km}}\nobjectives: {lose: destroyed(ward), win: destroyed(ward)}\n",
        );
        kill(&mut w, m.roles[0].members[0]);
        run(&mut w, &mut m, 0.5);
        assert_eq!(m.debrief.as_ref().unwrap().result, "lose", "lose is checked first");
        let (mut w, mut m) =
            mission("player: {class: fighter}\nroles:\n  x: {class: raider, ai: idle, at: {distance: 5km}}\ntimer: {after: 1s, then: draw}\n");
        run(&mut w, &mut m, 2.0);
        assert_eq!(m.debrief.as_ref().unwrap().result, "draw");
    }

    #[test]
    fn a_script_outcome_runs_in_the_battle_context() {
        let mut lib = crate::script::stmt::Library::default();
        lib.add(
            "scripts/end.ois",
            "test/scripts/end.ois",
            "def tally() {\n  let left = 0\n  for each m of foes {\n    if member_alive(foes, m) { left = left + 1 }\n  }\n  \
             message(\"Survivors counted\")\n  if left == 0 { score(clean) } else { money(left * 100) }\n}\n\
             def news_here() { news(\"Extra\") }\ndef wrong_role() { money(count(friends)) }\n",
        )
        .unwrap();
        let r = rules();
        let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
        let parse = |outcome: &str| {
            let text = format!(
                "player: {{class: fighter}}\nroles:\n  foes: {{class: raider, count: 3, ai: idle, at: {{distance: 3km}}}}\n\
                 objectives: {{win: time > 0.5s}}\noutcomes: {{win: ['{outcome}', salvage]}}\n"
            );
            let doc = yaml::parse(&text).unwrap();
            MissionDef::parse_with("t", Get(&doc), 0, &classes, &r.difficulty_levels, &lib)
        };
        let def = parse("script(scripts/end.ois:tally)").unwrap();
        let (mut w, mut m) = MissionRun::start(&def, r.clone(), shapes(&r), None).unwrap();
        kill(&mut w, m.roles[0].members[0]);
        let lines = run(&mut w, &mut m, 1.0);
        let d = m.debrief.clone().expect("won");
        assert_eq!(d.campaign, ["money(200)", "salvage"], "two survivors; then the list goes on");
        assert!(lines.contains(&"Survivors counted".to_string()), "{lines:?}");
        // The script is checked against this mission's battle context.
        let e = parse("script(scripts/end.ois:news_here)").unwrap_err();
        assert!(e.contains("outcomes.win") && e.contains("'news'") && e.contains("battle context"), "{e}");
        assert!(parse("script(scripts/end.ois:wrong_role)").unwrap_err().contains("unknown name 'friends'"));
        // Without the script files, a script outcome cannot be compiled.
        let doc = yaml::parse("roles: {a: {class: raider}}\nobjectives: {win: alive(a)}\noutcomes: {win: ['script(scripts/end.ois:tally)']}\n").unwrap();
        assert!(MissionDef::parse("t", Get(&doc), 0, &classes, &[]).unwrap_err().contains("no script file"));
    }

    #[test]
    fn the_players_death_is_its_own_result_with_the_lose_outcomes() {
        let text = "player: {class: fighter}\nroles:\n  ward: {class: fighter, ai: idle, protect: true, at: {distance: 1km}}\n\
                    objectives: {lose: destroyed(ward) or not player_alive}\noutcomes: {lose: [lose(ward)]}\n\
                    debrief: {lose: The ward fell}\n";
        let (mut w, mut m) = mission(text);
        let me = m.player;
        kill(&mut w, me);
        run(&mut w, &mut m, 0.5);
        let d = m.debrief.as_ref().unwrap();
        assert_eq!(d.result, "killed", "not 'lose': the ward is fine");
        assert_eq!(d.text, "", "the lose text describes the ward, so it is not shown");
        assert_eq!(d.campaign, vec!["lose(ward)".to_string()], "the lose outcomes apply");
    }

    /// `after:` and `times:` of a wave.
    #[test]
    fn a_wave_is_called_off_when_its_reason_is_gone() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  foe: {class: raider, ai: idle, arrive: \"time > 1h\", at: {distance: 9km}}\nwaves:\n  - {role: foe, when: \"time < 2s\", still: \"time < 3s\", after: 5s, count: 1}\n  - {role: foe, when: \"time < 2s\", still: \"time < 9s\", after: 5s, count: 2}\nobjectives: {win: time > 1h}\n",
        );
        run(&mut w, &mut m, 8.0);
        assert_eq!(m.roles[0].members.len(), 2, "only the one whose reason still held");
        assert_eq!(m.waves_done, [0, 1]);
    }

    #[test]
    fn a_wave_waits_and_comes_only_so_often() {
        let (mut w, mut m) = mission(
            "player: {class: fighter}\nroles:\n  foes: {class: raider, ai: idle, at: {distance: 9km}}\nwaves:\n  - {role: foes, when: gone(foes), after: 3s, times: 2}\nobjectives: {win: time > 1h}\n",
        );
        let n = |m: &MissionRun, w: &World| -> usize { m.evaluate(w, "members(foes)", &[]).unwrap().parse().unwrap() };
        for wave in 1..=3 {
            assert_eq!(n(&m, &w), wave);
            let id = *m.roles[0].members.last().unwrap();
            kill(&mut w, id);
            run(&mut w, &mut m, 2.5);
            assert_eq!(n(&m, &w), wave, "not yet");
            run(&mut w, &mut m, 1.5);
        }
        assert_eq!(n(&m, &w), 3, "twice more, and that was all");
    }

    /// Secondary and tertiary objectives do not decide the battle; they are rewarded.
    #[test]
    fn side_objectives_are_kept_or_met_and_the_hidden_ones_told_only_when_met() {
        let text = "player: {class: fighter}\nroles:\n  foes: {class: raider, ai: idle, at: {distance: 9km}}\n  ward: {class: raider, ai: idle, at: {distance: 12km}}\n\
            objectives: {win: time > 2s}\n\
            secondary:\n  safe: {keep: not destroyed_any(ward), reward: [money(5)]}\n  secret: {when: destroyed(foes), hidden: yes, reward: [money(7)]}\n\
            tertiary:\n  fast: {when: time < 1s, text: Be quick}\n";
        let (mut w, mut m) = mission(text);
        run(&mut w, &mut m, 3.0);
        let d = m.debrief.unwrap();
        assert_eq!(d.result, "win");
        assert!(d.optional.iter().any(|(t, met)| t.ends_with("safe") && *met));
        assert!(d.optional.iter().any(|(t, met)| t.ends_with("Be quick") && *met));
        assert!(!d.optional.iter().any(|(t, _)| t.contains("secret")));
        assert!(d.campaign.iter().any(|a| a == "money(5)") && !d.campaign.iter().any(|a| a == "money(7)"));

        let (mut w, mut m) = mission(text);
        let (foe, ward) = (m.roles[0].members[0], m.roles[1].members[0]);
        kill(&mut w, foe);
        kill(&mut w, ward);
        run(&mut w, &mut m, 3.0);
        let d = m.debrief.unwrap();
        assert!(d.optional.iter().any(|(t, met)| t.ends_with("secret") && *met));
        assert!(d.optional.iter().any(|(t, met)| t.ends_with("safe") && !*met));
        assert!(d.campaign.iter().any(|a| a == "money(7)") && !d.campaign.iter().any(|a| a == "money(5)"));
    }
}
