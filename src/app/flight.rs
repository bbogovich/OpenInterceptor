//! # A flight session: playing one scenario
//!
//! Each frame:
//!
//! 1. read devices → [`Controls`](crate::sim::Controls) for the player + [`Command`]s;
//! 2. apply commands (targeting, views, wingman orders, pause…);
//! 3. run as many fixed 60 Hz simulation ticks as real time requires (the
//!    *accumulator* pattern), feeding each tick's events to effects, sound and messages;
//! 4. place the camera for the current view and draw: sky, world, glows, cockpit, HUD.
//!
//! ## The accumulator
//!
//! Frames arrive at irregular intervals (16.7 ms at 60 Hz, 8.3 ms at 120 Hz, 50 ms on a
//! hiccup). The simulation must always step by exactly [`TICK`](crate::sim::TICK). So
//! real elapsed time is added to an accumulator, and whole ticks are taken out of it; the
//! remainder carries over. Capping the frame time stops a long stall (a breakpoint, a
//! window drag) from triggering hundreds of catch-up ticks.
//!
//! ## Files
//!
//! [`FlightSession::frame`] only names the steps of a frame, in order. They are methods
//! written in three child modules: `input` (keys, menus, the debrief), `ticks` (the
//! simulation and what its events set off) and `draw` (world, HUD, overlays). The mission's
//! cutscenes around the battle are in `scenes`.

mod draw;
mod input;
pub mod radio_menu;
mod scenes;
mod squadron;
mod ticks;

pub use squadron::{Mate, MateReport, Tug};

use super::view3d::Portrait;
use super::{AppContext, Next};
use crate::content::rules::{Anchor, GaugeValue, Overhead};
use crate::content::scenario::NavPoint;
use crate::hud::art::ArtTextures;
use crate::hud::glyphs::{self, draw_text};
use crate::hud::received::{Inbox, LogBox};
use crate::hud::{self, draw::HudFrame, layout, Layout, MessageLog, MfdPage};
use crate::input::{ChaseInput, Command, View};
use crate::render::camera::SpaceCamera;
use crate::render::effects::Effects;
use crate::render::gpu::GpuModel;
use crate::sim::{ai, collision, targeting, Condition, ShipId, SimEvent, World};
use glam::{Quat, Vec2, Vec3};
use macroquad::prelude::*;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// Longest frame time fed to the simulation, seconds.
pub const MAX_FRAME: f32 = 0.25;

/// Manual chase-camera orbit around the player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChaseOrbit {
    pub yaw: f32,
    pub pitch: f32,
    /// Distance in multiples of the ship's radius.
    pub distance: f32,
}

impl Default for ChaseOrbit {
    fn default() -> Self {
        ChaseOrbit { yaw: 0.0, pitch: 0.25, distance: 3.2 }
    }
}

impl ChaseOrbit {
    /// Turns and zooms the chase camera by this frame's input.
    pub fn apply(&mut self, input: &ChaseInput, dt: f32) {
        if input.reset {
            *self = ChaseOrbit::default();
        }
        self.yaw += input.yaw * dt * 1.5;
        self.pitch = (self.pitch + input.pitch * dt * 1.0).clamp(-1.4, 1.4);
        self.distance = (self.distance * (1.0 - input.zoom * dt)).clamp(1.2, 20.0);
    }
}

/// Camera position and rotation for a view of a ship at `pos`/`rot` with bounding
/// `radius`. Pure, so every view is unit-tested.
pub fn view_pose(view: View, pos: Vec3, rot: Quat, radius: f32, chase: &ChaseOrbit) -> (Vec3, Quat) {
    // The pilot's eye: slightly up and forward of the centre.
    let eye = pos + rot * Vec3::new(0.0, radius * 0.08, -radius * 0.15);
    let look = |deg: f32| rot * Quat::from_rotation_y(deg.to_radians());
    match view {
        View::Cockpit | View::Forward => (eye, rot),
        View::Left => (eye, look(90.0)),
        View::Right => (eye, look(-90.0)),
        View::RearLeft => (eye, look(135.0)),
        View::RearRight => (eye, look(-135.0)),
        View::Chase => (pos + rot * Vec3::new(0.0, radius * 0.7, radius * 3.2), rot * Quat::from_rotation_x(-0.12)),
        View::ChaseManual => {
            let orbit = rot * Quat::from_rotation_y(chase.yaw) * Quat::from_rotation_x(-chase.pitch);
            (pos + orbit * Vec3::new(0.0, 0.0, radius * chase.distance), orbit)
        }
    }
}

/// Vertical field of view (radians) for a cockpit designed at `design_aspect` (width /
/// height) shown on a screen of `aspect`. The engine's normal view has a 60° vertical
/// field; on a screen narrower than the design that would cut off the cockpit's sides
/// and misplace its instruments, so the field widens until the design's full width fits
/// — the 3D equivalent of the 2D layout fitting the design inside the screen.
pub fn cockpit_fov(design_aspect: f32, aspect: f32) -> f32 {
    let base = 60f32.to_radians();
    if aspect >= design_aspect || aspect <= 0.0 {
        base
    } else {
        2.0 * ((base * 0.5).tan() * design_aspect / aspect).atan()
    }
}

/// Whether a view shows the player's own ship model.
pub fn shows_own_ship(view: View) -> bool {
    matches!(view, View::Chase | View::ChaseManual)
}

/// Whether the debrief is due: `delay` seconds after the result was decided at
/// `ended_at` (a result with no recorded time shows at once).
pub fn debrief_due(ended_at: Option<f64>, now: f64, delay: f32) -> bool {
    ended_at.is_none_or(|t| now >= t + delay as f64)
}

/// The line under the verdict while a decided battle goes on: who is left (`holding` enemies),
/// and how to leave. `here`: the hyperdrive can be started where the craft is; `sky`: over a
/// planet, where the way out is up; `key` starts the hyperdrive.
fn leave_line(verdict: &str, holding: usize, here: bool, sky: bool, key: &str) -> String {
    let who = match holding {
        0 => String::new(),
        1 => "  -  1 enemy remains".into(),
        n => format!("  -  {n} enemies remain"),
    };
    let how = match (here, sky) {
        (true, _) => format!("press {key} to jump out"),
        (false, true) => "climb out of the sky to leave".into(),
        (false, false) => "fly to a jump point to leave".into(),
    };
    format!("{verdict}{who}  ({how})")
}

/// Applies the campaign's relations to a battle (Stage 5.5): each `(faction, hostile)`
/// makes that faction hostile to the player's faction, or not. In the battle's own copy
/// of the rules, like the loadout.
pub fn apply_stances(world: &mut World, player: ShipId, stances: &[(String, bool)]) {
    let Some(me) = world.get(player).map(|s| s.faction) else { return };
    let mine = world.rules.faction(me).id.clone();
    let rules = std::sync::Arc::make_mut(&mut world.rules);
    for (f, hostile) in stances {
        if *f != mine {
            rules.set_hostile(&mine, f, *hostile);
        }
    }
}

/// The campaign loadout on a battle's world (see [`FlightSession::apply_loadout`]).
pub fn apply_loadout(world: &mut World, player: ShipId, loadout: &crate::campaign::Loadout) {
    let (beams, missiles) = (&loadout.beams, &loadout.missiles);
    let Some(class) = world.get(player).map(|s| s.class) else { return };
    let rules = std::sync::Arc::make_mut(&mut world.rules);
    // Fitted shields and armour: the class in this battle's copy of the rules (shield
    // recharge is capped by the class value), and the craft starts full.
    if let Some(s) = loadout.shields {
        rules.ships[class.0 as usize].shields = s;
    }
    if let Some(a) = loadout.armor {
        rules.ships[class.0 as usize].armor = a;
    }
    if let Some(t) = loadout.thrust {
        rules.ships[class.0 as usize].thrust = t;
    }
    if loadout.speed != 0.0 {
        let c = &mut rules.ships[class.0 as usize];
        let k = 1.0 + loadout.speed;
        (c.max_speed, c.acceleration, c.thrust) = (c.max_speed * k, c.acceleration * k, c.thrust * k);
    }
    rules.ships[class.0 as usize].free_jump |= loadout.free_jump;
    let beam_ids: Vec<_> = beams
        .iter()
        .filter_map(|b| rules.beams.iter().position(|x| &x.id == b))
        .map(|i| crate::content::rules::BeamId(i as u16))
        .collect();
    let racks: Vec<_> = missiles
        .iter()
        .filter_map(|(m, n)| {
            rules.missiles.iter().position(|x| &x.id == m).map(|i| (crate::content::rules::MissileId(i as u16), *n))
        })
        .collect();
    // What was shot away and not replaced leaves its slots empty.
    let bare = |kind: &str| loadout.bare.iter().any(|b| b == kind);
    if bare("shield") {
        rules.ships[class.0 as usize].shields = 0.0;
    }
    if !beam_ids.is_empty() || bare("beam") {
        rules.ships[class.0 as usize].beams = beam_ids;
    }
    let mounts = rules.ships[class.0 as usize].beams.len();
    for s in world.ships.iter_mut().filter(|s| s.alive && s.class == class) {
        s.beam_cooldown = vec![0.0; mounts];
        s.next_mount = 0;
        // The guns fitted here are whole, whatever the class carried before.
        s.beam_hp = crate::sim::beam_points(&world.rules, world.rules.ship(class));
    }
    let fitted = loadout.shields.is_some() || bare("shield") || loadout.armor.is_some();
    let rules = world.rules.clone();
    if let Some(me) = world.get_mut(player) {
        if fitted {
            // The fitted protection, after the class's scale and the difficulty factors,
            // with every bank full.
            crate::sim::fill_protection(me, &rules);
        }
        if !racks.is_empty() || bare("missile") {
            me.rack_hp = crate::sim::rack_points(&rules, rules.ship(class), &racks);
            me.missiles = racks;
            me.selected_rack = 0;
        }
    }
    squadron::set_wear(world, player, &loadout.wear);
}

/// A clip of `line` from the voice of one of the player's wingmen (`except` excluded),
/// for the radio: the first wingman with a voice set that has the line. `pick` chooses
/// among its clips.
pub fn wingman_voice(world: &World, player: ShipId, except: Option<ShipId>, line: &str, pick: usize) -> Option<u32> {
    ai::wingmen(world, player)
        .into_iter()
        .filter(|id| Some(*id) != except)
        .find_map(|id| clip_of(world, id, line, pick))
}

/// A clip of `line` in `ship`'s own voice, if it has one.
fn clip_of(world: &World, ship: ShipId, line: &str, pick: usize) -> Option<u32> {
    let clips = world.rules.voices.get(world.ships[ship.index as usize].voice? as usize)?.clips(line);
    (!clips.is_empty()).then(|| clips[pick % clips.len()])
}

/// The clip that answers order `cmd`: from `who`, or from the first wingman with something
/// to say.
fn order_answer(world: &World, player: ShipId, cmd: Command, who: Option<ShipId>, pick: usize) -> Option<u32> {
    let mut wing = ai::wingmen(world, player).into_iter().filter(|id| who.is_none_or(|x| x == *id));
    wing.find_map(|id| radio_menu::answer_lines(world, id, cmd)?.iter().find_map(|line| clip_of(world, id, line, pick)))
}

/// Gives a wingman order, to `who` or to all; `None` if `cmd` is not one. Returns the lines
/// for the message display (a status report has one per wingman).
pub fn apply_order(world: &mut World, player: ShipId, cmd: Command, who: Option<ShipId>) -> Option<Vec<String>> {
    use ai::WingOrder as O;
    let (order, text) = match cmd {
        Command::WingFireAtWill => (O::FireAtWill, "FIRE AT WILL"),
        Command::WingAttackMyTarget => (O::AttackMyTarget, "ATTACK MY TARGET"),
        // In the original they then fight the others; elsewhere they form up as well.
        Command::WingFormation if world.rules.flight.wing.ignore_fights => (O::Ignore, "IGNORE MY TARGET"),
        Command::WingFormation => (O::Formation, "IGNORE MY TARGET"),
        Command::WingEvasive => (O::Evasive, "EVASIVE!"),
        Command::WingRetreat => (O::Retreat, "RETREAT!"),
        Command::WingCover => (O::Cover, "COVER ME"),
        Command::WingTractor => (O::Tractor, "TRACTOR MY TARGET"),
        Command::WingStatus => {
            let lines = ai::wing_status(world, player, who);
            return Some(if lines.is_empty() { vec!["NO WINGMEN".into()] } else { lines });
        }
        _ => return None,
    };
    let to = match who {
        Some(id) => world.ships[id.index as usize].name.to_uppercase(),
        None => "WINGMEN".into(),
    };
    Some(vec![match ai::order_wingmen(world, player, order, who) {
        0 => "NO WINGMEN".into(),
        _ => format!("{to}: {text}"),
    }])
}

/// Marks the current target, or takes the mark off: pressed on the marked craft, or with no
/// target at all. Returns the line for the message display.
fn mark_target(world: &mut World, player: ShipId, target: Option<ShipId>) -> String {
    let target = target.filter(|t| world.get(*t).is_some());
    let name = |id: ShipId| world.rules.ship(world.ships[id.index as usize].class).name.to_uppercase();
    let old = world.get(player).and_then(|s| s.marked);
    let (new, text) = match (target, old) {
        (Some(t), old) if old != Some(t) => (Some(t), format!("MARKED: {}", name(t))),
        (None, None) => (None, "NO TARGET TO MARK".into()),
        _ => (None, "MARK REMOVED".into()),
    };
    if let Some(s) = world.get_mut(player) {
        s.marked = new;
    }
    text
}

/// Carries out one of the player's commands; returns the lines to show on the message display.
pub fn apply_command(world: &mut World, player: ShipId, cmd: Command) -> Vec<String> {
    let Some(current) = world.get(player).map(|s| s.target) else { return Vec::new() };
    let new_target = match cmd {
        Command::NextTarget => targeting::cycle(world, player, current, true),
        Command::PrevTarget => targeting::cycle(world, player, current, false),
        Command::NearestEnemy => targeting::nearest_hostile(world, player),
        Command::NearestAttacker => targeting::nearest_attacker(world, player),
        // Nothing ahead: the target stays, so that a press at empty space loses nothing.
        Command::TargetInSights => match targeting::in_sights(world, player, 15.0) {
            Some(t) => Some(t),
            None => return vec!["NOTHING IN SIGHTS".into()],
        },
        Command::TargetMarked => match targeting::marked(world, player) {
            Some(t) => Some(t),
            None => return vec!["NO MARKED CRAFT IN RANGE".into()],
        },
        Command::MarkTarget => return vec![mark_target(world, player, current)],
        Command::ToggleModules => {
            let Some(s) = world.get_mut(player) else { return Vec::new() };
            s.skip_modules = !s.skip_modules;
            let text =
                if s.skip_modules { "TARGETING IGNORES STATION MODULES" } else { "TARGETING INCLUDES STATION MODULES" };
            return vec![text.into()];
        }
        Command::WingNextFormation => {
            return vec![match ai::next_formation(world, player) {
                Some(f) => format!("WINGMEN: FORM {}", f.replace('_', " ").to_uppercase()),
                None => "NO WINGMEN".into(),
            }]
        }
        _ => return apply_order(world, player, cmd, None).unwrap_or_default(),
    };
    let Some(s) = world.get_mut(player) else { return Vec::new() };
    if new_target != s.target {
        s.lock = Default::default();
    }
    s.target = new_target;
    vec![match new_target {
        Some(t) => {
            let name = world.rules.ship(world.ships[t.index as usize].class).name.clone();
            format!("TARGET: {}", name.to_uppercase())
        }
        None => "NO TARGET".into(),
    }]
}

/// Where a line for the pilot comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The player's own craft: a notice, or what the player says.
    Own,
    /// Somebody on the radio: their voice set, if they have one.
    Radio(Option<usize>),
}

/// The voice set `ship` speaks with, if it has one.
fn voice_set(world: &World, ship: ShipId) -> Option<usize> {
    world.ships.get(ship.index as usize)?.voice.map(|v| v as usize)
}

/// Message-line texts for this tick's events, from the player's point of view.
pub fn event_messages(world: &World, player: ShipId) -> Vec<(String, Source)> {
    let me = world.ships.get(player.index as usize);
    let (target, marked) = (me.and_then(|s| s.target), me.and_then(|s| s.marked));
    let mut out: Vec<String> = Vec::new();
    // Which of them somebody else said, and in whose voice.
    let mut calls: Vec<(usize, Option<usize>)> = Vec::new();
    for e in &world.events {
        match e {
            SimEvent::Message { ship, text } if *ship == player => out.push(text.clone()),
            SimEvent::Radio { ship, text, wingmen } => {
                let voice = match wingmen {
                    true => ai::wingmen(world, *ship).into_iter().find_map(|id| voice_set(world, id)),
                    false => voice_set(world, *ship),
                };
                // The player's own taunts are not received.
                if *wingmen || *ship != player {
                    calls.push((out.len(), voice));
                }
                out.push(text.clone())
            }
            // A station's weak point falling is news to everyone (the original's
            // "Connection Point Destroyed").
            SimEvent::HardPointDestroyed { text, .. } if !text.is_empty() => out.push(text.clone()),
            SimEvent::ScriptStopped { call, .. } => {
                out.push(format!("SCRIPT STOPPED: {call} used its whole operation budget"))
            }
            SimEvent::LockAcquired { ship } if *ship == player => out.push("MISSILE LOCK".into()),
            SimEvent::NoEnergy { ship } if *ship == player => out.push("INSUFFICIENT POWER".into()),
            SimEvent::Destroyed { ship, .. } if *ship == player => out.push("YOUR SHIP HAS BEEN DESTROYED".into()),
            SimEvent::SystemChanged { ship, system, condition, repaired } if *ship == player => {
                let s = &world.ships[player.index as usize];
                let name = world.rules.system(s.systems[*system].id).name.to_uppercase();
                out.push(match (condition, repaired) {
                    (Condition::Ok, _) => format!("{name} REPAIRED"),
                    (Condition::Damaged, true) => format!("{name} BACK ON-LINE"),
                    (Condition::Damaged, false) => format!("{name} DAMAGED: HALF EFFICIENCY"),
                    (Condition::Inoperative, _) => format!("{name} INOPERATIVE: REPAIRS UNDERWAY"),
                    (Condition::Destroyed, _) => format!("{name} DESTROYED"),
                });
            }
            SimEvent::Disabled { ship } if *ship == player => {
                out.push(if world.ships[ship.index as usize].broken_down {
                    "ENGINE BREAKDOWN: REPAIRS UNDERWAY".into()
                } else {
                    "ENGINES AND THRUSTERS OUT: SHIP DISABLED".into()
                })
            }
            SimEvent::Disabled { ship } if Some(*ship) == target => {
                let s = &world.ships[ship.index as usize];
                out.push(match (s.burnt_out, s.broken_down) {
                    (true, _) => "TARGET BROKEN: NO SHIELDS, NO ENGINES".into(),
                    (_, true) => "TARGET ENGINES BROKEN DOWN".into(),
                    _ => "TARGET DISABLED".into(),
                })
            }
            SimEvent::Recovered { ship } if Some(*ship) == target => out.push("TARGET UNDER POWER AGAIN".into()),
            SimEvent::Departed { ship, .. } if *ship == player => out.push("HYPERJUMP COMPLETE".into()),
            SimEvent::Departed { ship, .. } | SimEvent::Destroyed { ship, .. } if Some(*ship) == marked => {
                let name = world.rules.ship(world.ships[ship.index as usize].class).name.to_uppercase();
                let fate = if matches!(e, SimEvent::Departed { .. }) { "JUMPED OUT" } else { "DESTROYED" };
                out.push(format!("MARKED {name} {fate}"));
            }
            SimEvent::Departed { ship, .. } => {
                let s = &world.ships[ship.index as usize];
                if world.rules.hostile(world.ships[player.index as usize].faction, s.faction) || Some(*ship) == target {
                    out.push(format!("{} JUMPED OUT", world.rules.ship(s.class).name.to_uppercase()));
                }
            }
            SimEvent::Captured { prize, .. } => {
                let s = &world.ships[prize.index as usize];
                out.push(format!("{} CAPTURED", world.rules.ship(s.class).name.to_uppercase()));
            }
            SimEvent::Destroyed { ship, .. } => {
                let name = world.rules.ship(world.ships[ship.index as usize].class).name.to_uppercase();
                // The target was cleared on death, so compare with last frame's target.
                if Some(*ship) == target
                    || world
                        .rules
                        .hostile(world.ships[player.index as usize].faction, world.ships[ship.index as usize].faction)
                {
                    out.push(format!("{name} DESTROYED"));
                }
            }
            _ => {}
        }
    }
    let source = |k: usize| calls.iter().find(|(i, _)| *i == k).map_or(Source::Own, |(_, v)| Source::Radio(*v));
    out.into_iter().enumerate().map(|(k, text)| (text, source(k))).collect()
}

/// Plays voice clip `clip` on the radio and shows who is speaking: `speaker`'s face, or
/// else that of the voice set the clip belongs to.
///
/// A free function rather than a method: it borrows only the fields it needs, so it can
/// be called while another field of the session (the mission) is borrowed.
fn radio(ctx: &AppContext, received: &mut Inbox, world: &World, clip: u32, speaker: Option<usize>) {
    ctx.sounds.play(&crate::audio::SoundKey::Voice(clip), 0.9);
    let length = ctx.sounds.length(&crate::audio::SoundKey::Voice(clip));
    let speaker = speaker.or(world.rules.voice_of_clip(clip));
    received.speak(&world.rules.flight.messages, world.time, speaker, length);
}

/// A message from somebody has come over the radio: its words, the speaker's picture, a burst
/// of static (`sounds.radio_static`, quiet enough to lie under a voice clip) and its place in
/// the list of messages.
fn receive(
    ctx: &AppContext,
    received: &mut Inbox,
    log: &mut MessageLog,
    world: &World,
    text: String,
    speaker: Option<usize>,
) {
    log.push_call(world.time, text.clone());
    if received.receive(&world.rules.flight.messages, world.time, text, speaker) {
        ctx.sounds.play(&crate::audio::SoundKey::Named("radio_static"), 0.5);
    }
}

/// The console over the pilot's view (`overhead:`), and how far it is tipped up now.
struct OverheadModel {
    model: Rc<GpuModel>,
    offset: Vec3,
    def: Overhead,
    /// Where it is between up (0) and down (1), and at which battle time.
    place: f32,
    seen: f64,
    /// Radians; not a number until it is first drawn.
    tilt: f32,
    /// Its instruments as the model has them, before it is tipped up.
    patches: HashMap<String, layout::Patch>,
}

/// What belongs to the craft the player sits in: the cockpit's pictures and where its
/// instruments are. Loaded when a battle starts, and again when the player takes over another
/// craft ([`FlightSession::take_over`]).
struct Fit {
    /// A console over the pilot's view, if the 3D cockpit has one.
    overhead: Option<OverheadModel>,
    /// 2D cockpit art, if the player's cockpit has an image.
    cockpit: Option<Texture2D>,
    /// The cockpit's wide-screen side bands (R-HUD-013) and their extension art.
    cockpit_wide: Option<crate::content::rules::WideFill>,
    wide_art: [Option<Texture2D>; 2],
    /// 3D cockpit model and its offset from the pilot's eye, if any.
    cockpit_model: Option<(Rc<GpuModel>, Vec3)>,
    /// The cockpit's design space (instrument coordinates).
    design: Vec2,
    instruments: HashMap<String, [f32; 4]>,
    /// Where the cockpit art paints the ship status display's shield rings.
    ship_status_look: crate::content::rules::ShipStatusLook,
    /// The player's craft from above (the class's `silhouette`), for the ship status
    /// display when the cockpit art paints no craft of its own (#147).
    silhouette: Option<Texture2D>,
    /// The cockpit's instrument pictures (`art:`), loaded once at the start.
    art: ArtTextures,
    /// What the cockpit's dials show, and the panels it does without.
    gauges: [GaugeValue; 4],
    /// At which hull shares its instruments break (`breaks:`), and what the pilot feels of hits.
    breaks: HashMap<String, Vec<f32>>,
    hide: Vec<String>,
    /// The off-screen picture of the target; `Some` when the cockpit's screen shows one.
    portrait: Option<Portrait>,
    /// The cockpit's id (for saving its layout).
    cockpit_id: Option<String>,
    /// A 3D cockpit's instruments placed on its surface (drawn in perspective).
    anchors: HashMap<String, Anchor>,
    /// Its instruments on faces of the model itself (`instrument_<name>` materials).
    surfaces: HashMap<String, layout::Patch>,
}

impl Fit {
    /// Whether there is a cockpit to look out of (else the view ahead has instruments over it).
    fn has_cockpit(&self) -> bool {
        self.cockpit.is_some() || self.cockpit_model.is_some()
    }

    fn load(
        ctx: &mut AppContext,
        rules: &crate::content::rules::Ruleset,
        class: &crate::content::rules::ShipClass,
    ) -> Fit {
        let content = &ctx.content;
        let cockpit_def = class.cockpit.as_deref().and_then(|c| rules.cockpit(c));
        let cockpit = cockpit_def.and_then(|c| c.image.as_ref().map(|i| (i, c.image_pack))).and_then(
            |(image, pack)| match content.load_image(image, pack, true) {
                Ok(img) => {
                    let t = Texture2D::from_rgba8(img.width as u16, img.height as u16, &img.rgba);
                    t.set_filter(FilterMode::Linear);
                    Some(t)
                }
                Err(e) => {
                    eprintln!("cockpit: {e}");
                    None
                }
            },
        );
        let cockpit_id = cockpit_def.map(|c| c.id.clone());
        // Wide screens (R-HUD-013): the side bands and their optional extension art.
        let cockpit_wide = cockpit_def.map(|c| c.wide.clone());
        let load_art = |name: Option<&String>, pack: usize| {
            let img = content.load_image(name?, pack, true).map_err(|e| eprintln!("cockpit wide art: {e}")).ok()?;
            let t = Texture2D::from_rgba8(img.width as u16, img.height as u16, &img.rgba);
            t.set_filter(FilterMode::Linear);
            Some(t)
        };
        let wide_art = match cockpit_def {
            Some(c) => [load_art(c.wide.left.as_ref(), c.image_pack), load_art(c.wide.right.as_ref(), c.image_pack)],
            None => [None, None],
        };
        let cockpit_model = cockpit_def.and_then(|c| {
            let model = c.model.as_ref()?;
            let gpu = ctx.renderer.models.get(content, model, c.image_pack, c.model_scale)?;
            Some((gpu, Vec3::from(c.model_offset)))
        });
        let has_cockpit = cockpit.is_some() || cockpit_model.is_some();
        // The console over the view belongs to a 3D cockpit.
        let overhead = cockpit_def.filter(|_| cockpit_model.is_some() && cockpit.is_none()).and_then(|c| {
            let def = c.overhead.as_ref()?;
            let model = ctx.renderer.models.get(content, &def.model, c.image_pack, c.model_scale)?;
            let offset = Vec3::from(c.model_offset);
            let patch = |s: &crate::model::InstrumentSurface| {
                let flat = layout::Patch::from_surface(s, offset);
                // The radio's screen has the curved glass of an old television.
                let bent = (s.name == "comms").then(|| flat.bulged(Vec2::new(0.012, 0.05))).flatten();
                (s.name.clone(), bent.unwrap_or(flat))
            };
            let patches = model.model.instruments.iter().map(patch).collect();
            Some(OverheadModel { model, offset, def: def.clone(), place: 0.0, seen: 0.0, tilt: f32::NAN, patches })
        });
        // Anchors apply to a 3D cockpit without 2D art.
        let anchors = match (cockpit_def, &cockpit_model, &cockpit) {
            (Some(c), Some(_), None) => c.anchors.clone(),
            _ => HashMap::new(),
        };
        // Faces the model reserves for instruments: they win over an anchor of that name.
        let surfaces: HashMap<String, layout::Patch> = match (&cockpit_model, &cockpit) {
            (Some((m, offset)), None) => {
                let of = |s: &crate::model::InstrumentSurface| layout::Patch::from_surface(s, *offset);
                m.model.instruments.iter().map(|s| (s.name.clone(), of(s))).collect()
            }
            _ => HashMap::new(),
        };
        let (instruments, design) = match cockpit_def.filter(|_| has_cockpit) {
            Some(c) => (c.instruments.clone(), Vec2::from(c.design)),
            None => (hud::default_instruments(), hud::DESIGN),
        };
        let ship_status_look = cockpit_def.filter(|_| has_cockpit).map(|c| c.ship_status).unwrap_or_default();
        // Loaded once here, never per frame; a missing image only loses the picture.
        let silhouette = class.silhouette.as_ref().and_then(|(image, pack)| {
            let img = content.load_image(image, *pack, false).map_err(|e| eprintln!("silhouette: {e}")).ok()?;
            let t = Texture2D::from_rgba8(img.width as u16, img.height as u16, &img.rgba);
            t.set_filter(FilterMode::Linear);
            Some(t)
        });
        // The instrument pictures and the target screen belong to a cockpit that is shown.
        let fitted = cockpit_def.filter(|_| has_cockpit);
        let art = fitted.map(|c| ArtTextures::load(content, &c.art, c.image_pack)).unwrap_or_default();
        let gauges = fitted.map_or(GaugeValue::DEFAULT, |c| c.gauges);
        let breaks = fitted.map(|c| c.breaks.clone()).unwrap_or_default();
        let hide = fitted.map(|c| c.hide.clone()).unwrap_or_default();
        let portrait = fitted.and_then(|c| c.art.screen.as_ref()).filter(|s| s.picture).map(|_| Portrait::create());
        Fit {
            overhead,
            cockpit,
            cockpit_wide,
            wide_art,
            cockpit_model,
            design,
            instruments,
            ship_status_look,
            silhouette,
            art,
            gauges,
            breaks,
            hide,
            portrait,
            cockpit_id,
            anchors,
            surfaces,
        }
    }
}

/// The factions whose own music a battle may have: each that the player has to do with. One that
/// helps the player counts only if no more craft fight against the player than it has brought:
/// pirates who turn up in somebody else's great battle do not make a pirates' battle of it.
fn present<'a>(world: &'a World, player: ShipId, def: Option<&crate::content::mission::MissionDef>) -> Vec<&'a str> {
    let rules = &world.rules;
    let me = world.ships[player.index as usize].faction;
    let fighter = |s: &&crate::sim::Ship| s.mount.is_none() && !rules.ship(s.class).kind.is_static();
    let foes = world.ships.iter().filter(fighter).filter(|s| rules.hostile(me, s.faction)).count();
    let mut out: Vec<&str> = Vec::new();
    for s in &world.ships {
        let id = rules.faction(s.faction).id.as_str();
        // (Helpers are those whom the mission itself has made friends with the player's side.)
        let ally = def.is_some_and(|d| d.says_hostile(&rules.faction(me).id, id) == Some(false));
        let brought = || world.ships.iter().filter(fighter).filter(|o| o.faction == s.faction).count();
        if !out.contains(&id) && (!ally || brought() >= foes) {
            out.push(id);
        }
    }
    out
}

/// A running scenario.
pub struct FlightSession {
    pub world: World,
    pub player: ShipId,
    /// The craft the player began the battle in: the campaign asks what became of that one.
    lead: ShipId,
    /// How many of the world's `credits` the music has heard of.
    credits_heard: usize,
    scenario_title: String,
    sun: Vec3,
    seed: u64,
    effects: Effects,
    /// The wingmen keep off the radio (`Command::RadioSilence`).
    radio_silence: bool,
    /// The pictures of those who speak on the radio.
    comms: super::comms::Comms,
    /// What was received on the radio, and the list of it.
    received: Inbox,
    message_box: LogBox,
    messages: MessageLog,
    /// The current camera view (public so `--view` can set the starting view).
    pub view: View,
    mfd: MfdPage,
    chase: ChaseOrbit,
    nav: Vec<NavPoint>,
    nav_index: usize,
    paused: bool,
    menu_open: bool,
    /// The key that starts the hyperdrive, as the player has bound it.
    jump_key: Option<String>,
    /// Seconds since the last telemetry message to the console.
    console_clock: f32,
    /// A campaign battle: the debrief returns to the strategy screen, with the result.
    pub campaign_battle: bool,
    /// The campaign's other craft in it, the player's wingmen.
    squadron: Vec<Mate>,
    /// World time the mission's result was decided (the debrief waits
    /// `flight.debrief_delay` after it, so the battle can be watched to its end).
    ended_at: Option<f64>,
    /// World time the result itself came in (`ended_at` moves on while enemies are left).
    decided_at: f64,
    /// The player asked for the debrief now (Enter during the wait).
    skip_wait: bool,
    /// A simulator mission (a modified copy), kept so "again" flies the same setup.
    custom: Option<crate::content::mission::MissionDef>,
    /// Hides the keys still held from the menu that started this battle (see StartGuard).
    start_guard: crate::input::StartGuard,
    /// The joystick's throttle lever.
    lever: crate::input::stick::Lever,
    /// Hits on the player's craft so far, and how many reached the hull: the console plays
    /// a burst of static when either count rises.
    console_hits: [u32; 2],
    /// The craft class the console's catalogue was built for (resent when it changes).
    console_class: Option<crate::content::rules::ShipClassId>,
    /// The target class whose model the console has (C3), and the encoded `model`
    /// messages by class, built once each.
    console_target: Option<crate::content::rules::ShipClassId>,
    /// Seconds since the last `contacts` message (5 Hz), and how many log messages the
    /// console has been sent as events.
    console_contacts_clock: f32,
    console_messages_seen: u64,
    console_models: std::collections::HashMap<crate::content::rules::ShipClassId, std::rc::Rc<String>>,
    /// The keys help overlay (`?` or Shift+F1) is showing; the battle pauses under it.
    help_open: bool,
    /// The testbed's condition console (backquote): the text typed so far. While it is
    /// open the battle is paused and the text is evaluated every frame.
    cond: Option<String>,
    mouse_flight: bool,
    accumulator: f32,
    /// 2D cockpit art, if the player's cockpit has an image.
    cockpit: Option<Texture2D>,
    /// The cockpit's wide-screen side bands (R-HUD-013) and their extension art.
    cockpit_wide: Option<crate::content::rules::WideFill>,
    wide_art: [Option<Texture2D>; 2],
    /// 3D cockpit model and its offset from the pilot's eye, if any.
    cockpit_model: Option<(Rc<GpuModel>, Vec3)>,
    /// The console over the view; its instruments are among the `surfaces`.
    overhead: Option<OverheadModel>,
    /// The cockpit's design space (instrument coordinates).
    design: Vec2,
    instruments: HashMap<String, [f32; 4]>,
    /// Where the cockpit art paints the ship status display's shield rings.
    ship_status_look: crate::content::rules::ShipStatusLook,
    /// The player's craft from above (the class's `silhouette`), for the ship status
    /// display when the cockpit art paints no craft of its own (#147).
    silhouette: Option<Texture2D>,
    /// The cockpit's instrument pictures (`art:`), loaded once at the start.
    art: ArtTextures,
    /// What the cockpit's dials show, and the panels it does without.
    gauges: [GaugeValue; 4],
    /// At which hull shares its instruments break (`breaks:`), and what the pilot feels of hits.
    breaks: HashMap<String, Vec<f32>>,
    trauma: hud::trauma::Trauma,
    /// The instruments that struck systems have put out of order.
    faults: hud::faults::Faults,
    hide: Vec<String>,
    /// The off-screen picture of the target; `Some` when the cockpit's screen shows one.
    portrait: Option<Portrait>,
    scenario_id: String,
    ship_choice: Option<String>,
    /// The radio menu (wingmen, orders, taunts), while open.
    radio_menu: Option<radio_menu::RadioMenu>,
    /// The controls menu, while open over the battle (from the pause menu).
    controls: Option<super::controls::ControlsMenu>,
    /// Prizes captured by the player's tractor beam when jumping out (names, shown).
    captured: Vec<String>,
    /// Their class ids, reported to the campaign as `captured(<class>)`.
    captured_ids: Vec<ShipId>,
    /// The campaign's grapplers in this battle, as craft, in the order of their roles.
    pub grapplers: Vec<usize>,
    /// The cockpit's id (for saving its layout).
    cockpit_id: Option<String>,
    /// A 3D cockpit's instruments placed on its surface (drawn in perspective).
    anchors: HashMap<String, Anchor>,
    /// Its instruments on faces of the model itself (`instrument_<name>` materials).
    surfaces: HashMap<String, layout::Patch>,
    /// One texture per anchored instrument, drawn into each frame.
    instrument_targets: HashMap<String, RenderTarget>,
    /// The cockpit layout editor, while open (F12).
    editor: Option<LayoutEditor>,
    /// The mission refereeing this battle, if it is one.
    mission: Option<crate::mission::MissionRun>,
    /// A test flight of the mission editor ([`super::test_flight`]): every way out leads back
    /// to the editor. `true` shows the groups' orders and the waves (O in the menu).
    pub(super) test: Option<bool>,
    /// The mission's cutscene that plays over the battle, and which have had their turn.
    cutscene: Option<Box<super::cutscene::CutscenePlayer>>,
    curtain: scenes::Curtain,
}

/// The cockpit layout editor's state (see `hud::layout` for the maths).
struct LayoutEditor {
    /// Index into `hud::draw::INSTRUMENTS`.
    selected: usize,
    /// A 2D drag in progress: the grip and the last mouse position (design units).
    drag: Option<(layout::Grip, Vec2)>,
    message: String,
    changed: bool,
}

impl FlightSession {
    /// Builds the world for scenario `id`, with `ship` as the player's class if the
    /// scenario lets the player choose.
    pub fn start(ctx: &mut AppContext, id: &str, ship: Option<&str>) -> Result<FlightSession, String> {
        Self::start_battle(ctx, id, ship, false)
    }

    /// Like [`FlightSession::start`] for mission `id` (refereed by a
    /// [`crate::mission::MissionRun`]).
    pub fn start_mission(ctx: &mut AppContext, id: &str, ship: Option<&str>) -> Result<FlightSession, String> {
        Self::start_battle(ctx, id, ship, true)
    }

    /// Like [`FlightSession::start_mission`] for a mission definition built by the caller
    /// (a campaign battle's copy with a stand-in, see
    /// [`crate::content::mission::MissionDef::with_stand_in`]). Unlike
    /// [`FlightSession::start_custom`], "fly again" repeats the mission by its id.
    pub fn start_mission_def(
        ctx: &mut AppContext,
        def: crate::content::mission::MissionDef,
        ship: Option<&str>,
    ) -> Result<FlightSession, String> {
        let id = def.id.clone();
        Self::start_with(ctx, &id, ship, Some(def))
    }

    /// The campaign's relations in this battle ([`apply_stances`]), and above them what the
    /// mission itself says about who fights whom (`hostile:`, `friendly:`).
    pub fn take_stances(&mut self, stances: &[(String, bool)]) {
        apply_stances(&mut self.world, self.player, stances);
        if let Some(m) = &self.mission {
            m.def.take_sides(&mut self.world.rules);
        }
    }

    /// Fits the player's craft with a campaign loadout (Stage 4.7): `beams` are beam ids
    /// (one per mount) and `missiles` missile ids with rounds. Ids that are not beams or
    /// missiles of this campaign are skipped; with no beams the class's own are kept.
    ///
    /// Beams belong to the ship *class*, so the class is changed in this battle's own
    /// copy of the rules (`Arc::make_mut` copies the shared ruleset the first time it is
    /// changed) — the content everyone else uses is untouched. Other craft of the same
    /// class in this battle (wingmen) fly the same fit.
    pub fn apply_loadout(&mut self, loadout: &crate::campaign::Loadout) {
        apply_loadout(&mut self.world, self.player, loadout);
    }

    /// Starts the player's craft with its campaign battle damage (`craft_damage`):
    /// `[hull, shield fore, aft, armour fore, aft]` as fractions of the maxima.
    pub fn set_condition(&mut self, v: [f32; 5]) {
        squadron::set_condition(&mut self.world, self.player, v);
    }

    /// The state now of the craft the player began in, as [`FlightSession::set_condition`] takes
    /// it (`None` once it is gone).
    fn condition(&self) -> Option<[f32; 5]> {
        squadron::condition(&self.world, self.lead).filter(|_| self.lead == self.player)
    }

    /// The player goes on in craft `next`, a wingman's until now: its cockpit, its instruments,
    /// and a pilot who has not been hit yet.
    fn take_over(&mut self, ctx: &mut AppContext, next: ShipId) {
        self.player = next;
        let rules = self.world.rules.clone();
        let Some(s) = self.world.get_mut(next) else { return };
        s.simple_physics = ctx.simple_physics && rules.simple_physics_allowed();
        let class = rules.ship(s.class);
        let fit = Fit::load(ctx, &rules, class);
        self.view = if fit.has_cockpit() { View::Cockpit } else { View::Forward };
        self.cockpit = fit.cockpit;
        self.cockpit_wide = fit.cockpit_wide;
        self.wide_art = fit.wide_art;
        self.cockpit_model = fit.cockpit_model;
        self.overhead = fit.overhead;
        self.design = fit.design;
        self.instruments = fit.instruments;
        self.ship_status_look = fit.ship_status_look;
        self.silhouette = fit.silhouette;
        self.art = fit.art;
        self.gauges = fit.gauges;
        self.breaks = fit.breaks;
        self.hide = fit.hide;
        self.portrait = fit.portrait;
        self.cockpit_id = fit.cockpit_id;
        self.anchors = fit.anchors;
        self.surfaces = fit.surfaces;
        self.instrument_targets.clear();
        self.editor = None;
        self.trauma = Default::default();
        self.faults = Default::default();
        self.radio_menu = None;
        // (A throttle lever sets this craft's speed again at once.)
        self.lever = Default::default();
        let name = self.squadron_name(next).unwrap_or(class.name.clone()).to_uppercase();
        self.messages.push(self.world.time, format!("YOU ARE FLYING {name} NOW"));
    }

    /// Whether the player has lost one craft and waits for the next.
    fn between_craft(&self) -> bool {
        self.mission.as_ref().is_some_and(|m| m.between_craft())
    }

    /// What the campaign calls wingman `id`'s craft.
    fn squadron_name(&self, id: ShipId) -> Option<String> {
        let k = squadron::mate_in(self.mission.as_ref()?, &self.squadron, id)?;
        Some(self.squadron[k].name.clone())
    }

    /// Gives the squadron's craft their own fits, damage and pilots. Call it before
    /// [`FlightSession::apply_loadout`], which changes the player's class.
    pub fn bring_squadron(&mut self, mates: Vec<Mate>) {
        if let Some(run) = &self.mission {
            squadron::enter(&mut self.world, run, &mates);
        }
        self.squadron = mates;
    }

    /// How the squadron's craft came through.
    fn squadron_report(&self) -> Vec<MateReport> {
        let Some(run) = &self.mission else { return Vec::new() };
        let mut out = squadron::report(&self.world, run, &self.squadron);
        // The player gives this one up by leaving now, as it would be with the player's own.
        let given_up = run.debrief.as_ref().map_or(self.leaving_costs_the_craft(), |d| d.player_lost);
        if let Some(k) = squadron::mate_in(run, &self.squadron, self.player).filter(|_| given_up) {
            out.iter_mut().filter(|r| r.craft == self.squadron[k].craft).for_each(|r| r.condition = None);
        }
        out
    }

    /// How the grapplers came through: each craft, and the hull it has left.
    fn grapplers_report(&self) -> Vec<(usize, Option<f32>)> {
        let hulls = self.mission.as_ref().map_or(Vec::new(), |run| run.grapplers(&self.world));
        self.grapplers.iter().copied().zip(hulls).collect()
    }

    /// Whether leaving through the pause menu now leaves the craft behind: a campaign battle
    /// that is not decided, or that enemies are still about in, and no jump point here.
    fn leaving_costs_the_craft(&self) -> bool {
        self.campaign_battle
            && self
                .mission
                .as_ref()
                .is_some_and(|m| (m.debrief.is_none() && !m.secured) || m.enemies_holding(&self.world) > 0)
            && self.world.get(self.player).is_some()
            && !self.world.may_jump(self.player)
    }

    /// Seconds still to wait before the debrief (0 once it shows).
    fn debrief_wait_left(&self) -> f64 {
        match self.ended_at {
            Some(t) => (t + self.world.rules.flight.debrief_delay as f64 - self.world.time).max(0.0),
            None => 0.0,
        }
    }

    /// Whether the debrief panel is up: the mission has a result, and the wait after it
    /// is over (or was skipped, or the player left the battle, when there is nothing
    /// left to watch).
    fn debrief_shown(&self) -> bool {
        let Some(m) = &self.mission else { return false };
        let Some(d) = &m.debrief else { return false };
        self.skip_wait
            || d.result == "retreat"
            || (self.world.rules.flight.stay_for_enemies && m.player_departed(&self.world))
            || debrief_due(self.ended_at, self.world.time, self.world.rules.flight.debrief_delay)
    }

    /// How many enemies keep a decided battle going ([`crate::mission::MissionRun::enemies_holding`]).
    fn enemies_holding(&self) -> usize {
        self.mission.as_ref().map_or(0, |m| m.enemies_holding(&self.world))
    }

    /// Starts a mission from a ready-made definition: the simulator's modified copy.
    pub fn start_custom(
        ctx: &mut AppContext,
        def: crate::content::mission::MissionDef,
        ship: Option<&str>,
    ) -> Result<FlightSession, String> {
        let id = def.id.clone();
        let mut session = Self::start_with(ctx, &id, ship, Some(def.clone()))?;
        session.custom = Some(def);
        Ok(session)
    }

    fn start_battle(
        ctx: &mut AppContext,
        id: &str,
        ship: Option<&str>,
        is_mission: bool,
    ) -> Result<FlightSession, String> {
        let mission_def = match is_mission {
            true => Some({
                // (The clock picks among a mission's random choices.)
                let m = ctx.content.rules.missions.iter().find(|m| m.id == id);
                m.ok_or(format!("no mission '{id}'"))?.pick(macroquad::miniquad::date::now().to_bits())
            }),
            false => None,
        };
        Self::start_with(ctx, id, ship, mission_def)
    }

    fn start_with(
        ctx: &mut AppContext,
        id: &str,
        ship: Option<&str>,
        mission_def: Option<crate::content::mission::MissionDef>,
    ) -> Result<FlightSession, String> {
        let content = &ctx.content;
        // A mission shows its name and briefing; its battle is built by the mission run.
        let scenario = match &mission_def {
            Some(m) => crate::content::scenario::Scenario {
                id: m.id.clone(),
                title: m.name.clone(),
                description: m.brief(&|_| None),
                player_class: m.player_class.clone(),
                player_position: m.player_position,
                player_rotation: Vec3::ZERO,
                player_hull: 1.0,
                player_faults: Vec::new(),
                hazards: Default::default(), // missions place theirs after the roles
                environment: None,           // set by the mission run
                sun_direction: m.sun,
                starfield_seed: m.starfield_seed,
                music: None,
                objects: Vec::new(),
                nav_points: Vec::new(),
                pack: m.pack,
                order: m.order,
            },
            None => content.scenario(id).ok_or(format!("no scenario '{id}'"))?.clone(),
        };
        let rules = Arc::new(content.rules.clone());
        let choice = match ship {
            Some(s) => Some(rules.ship_id(s).ok_or(format!("no ship class '{s}'"))?),
            None => None,
        };
        // Collision shapes: spheres for craft, triangle meshes (cheapest LOD) for
        // stations and other big static objects.
        let mut shapes = Vec::with_capacity(rules.ships.len());
        for class in &rules.ships {
            let shape = match ctx.renderer.models.get(content, &class.model, class.model_pack, class.model_scale) {
                Some(m) => collision::Shape::from_model(&m.model, class.solid()),
                None => collision::Shape::sphere(10.0),
            };
            shapes.push(shape);
        }
        let (world, player, mission) = match &mission_def {
            Some(def) => {
                let (w, run) = crate::mission::MissionRun::start(def, rules.clone(), Arc::new(shapes), choice)?;
                let player = run.player;
                (w, player, Some(run))
            }
            None => {
                let (w, p) = World::from_scenario(&scenario, rules.clone(), Arc::new(shapes), choice)?;
                (w, p, None)
            }
        };
        let mut world = world;
        let mut mission = mission;
        if let Some(m) = &mut mission {
            m.take_over = rules.flight.take_over;
        }
        // Simple physics for the player, when chosen and allowed at this level (R-FLT-013).
        if let Some(s) = world.get_mut(player) {
            s.simple_physics = ctx.simple_physics && rules.simple_physics_allowed();
        }
        let class = rules.ship(world.get(player).expect("just spawned").class);
        let fit = Fit::load(ctx, &rules, class);
        let mut messages = MessageLog::default();
        messages.push(0.0, scenario.title.to_uppercase());
        // Tell the pilot about an ion storm (it shortens their radar).
        if let Some(f) = world.hazards.ion_storm {
            messages.push(0.0, format!("ION STORM: SENSORS AT {:.0}%", f * 100.0));
        }
        let seated = fit.has_cockpit();
        Ok(FlightSession {
            world,
            player,
            lead: player,
            credits_heard: 0,
            scenario_title: scenario.title.clone(),
            sun: scenario.sun_direction,
            seed: scenario.starfield_seed,
            effects: Effects::default(),
            comms: Default::default(),
            received: Default::default(),
            message_box: Default::default(),
            messages,
            view: if seated { View::Cockpit } else { View::Forward },
            mfd: MfdPage::Target,
            chase: ChaseOrbit::default(),
            nav: scenario.nav_points.clone(),
            nav_index: 0,
            paused: false,
            menu_open: false,
            jump_key: None,
            help_open: false,
            cond: None,
            console_clock: 0.0,
            start_guard: Default::default(),
            lever: Default::default(),
            custom: None,
            campaign_battle: false,
            squadron: Vec::new(),
            ended_at: None,
            decided_at: 0.0,
            skip_wait: false,
            console_hits: [0, 0],
            console_class: None,
            console_target: None,
            console_contacts_clock: 0.0,
            console_messages_seen: 0,
            console_models: Default::default(),
            mouse_flight: false,
            accumulator: 0.0,
            cockpit: fit.cockpit,
            cockpit_wide: fit.cockpit_wide,
            wide_art: fit.wide_art,
            cockpit_model: fit.cockpit_model,
            overhead: fit.overhead,
            design: fit.design,
            instruments: fit.instruments,
            ship_status_look: fit.ship_status_look,
            silhouette: fit.silhouette,
            art: fit.art,
            gauges: fit.gauges,
            breaks: fit.breaks,
            trauma: Default::default(),
            faults: hud::faults::Faults::starting(&scenario.player_faults),
            hide: fit.hide,
            portrait: fit.portrait,
            scenario_id: scenario.id,
            ship_choice: ship.map(str::to_string),
            radio_menu: None,
            radio_silence: false,
            controls: None,
            captured: Vec::new(),
            captured_ids: Vec::new(),
            grapplers: Vec::new(),
            cockpit_id: fit.cockpit_id,
            anchors: fit.anchors,
            surfaces: fit.surfaces,
            instrument_targets: HashMap::new(),
            editor: None,
            mission,
            test: None,
            cutscene: None,
            curtain: Default::default(),
        })
    }

    /// Whether there is something to point at: the controls menu or the cockpit's layout
    /// editor. A battle itself is flown without a pointer.
    pub fn has_pointer(&self) -> bool {
        self.controls.is_some() || self.editor.is_some()
    }

    /// Where "fly again" goes: the same scenario or mission with the same ship.
    fn again(&self) -> Next {
        // The new battle starts with the mouse free, as this one did.
        set_cursor_grab(false);
        if let Some(def) = &self.custom {
            return Next::Simulate { mission: Box::new(def.clone()), ship: self.ship_choice.clone() };
        }
        match &self.mission {
            Some(_) => Next::Mission { mission: self.scenario_id.clone(), ship: self.ship_choice.clone() },
            None => Next::Fly { scenario: self.scenario_id.clone(), ship: self.ship_choice.clone() },
        }
    }

    /// One frame of flight: input, simulation ticks, drawing. Returns what comes next.
    /// The input methods live in `flight/input.rs`, the ticks in `flight/ticks.rs` and
    /// the drawing in `flight/draw.rs`.
    pub fn frame(&mut self, ctx: &mut AppContext) -> Next {
        // A cutscene of the mission has the screen to itself; the battle waits.
        if let Some(next) = self.cutscene_frame(ctx) {
            return next;
        }
        let next = self.battle_frame(ctx);
        self.with_closing_scene(ctx, next)
    }

    /// One frame of the battle itself.
    fn battle_frame(&mut self, ctx: &mut AppContext) -> Next {
        self.music_frame(ctx);
        // The controls menu, opened from the pause menu, takes the whole frame.
        if let Some(menu) = &mut self.controls {
            if menu.frame(ctx) {
                self.controls = None;
            }
            // Keep the tablet served, or its taps would all arrive when the menu closes. What
            // it asks for meanwhile is dropped.
            self.console_frame(ctx, &mut Default::default());
            return Next::Stay;
        }
        let raw = self.read_input(ctx);
        self.layout_editor_input(ctx, &raw);
        let (mut controls, mut commands, chase_input) = ctx.bindings.translate(&raw, self.mouse_flight);
        if self.editor.is_some() {
            // The editor owns the keyboard and mouse; the battle waits.
            controls = Default::default();
            commands.clear();
        }
        let dt = get_frame_time().min(MAX_FRAME);
        // Both as they were before this frame's ticks: the drawing below uses them too.
        let alive = self.world.get(self.player).is_some();
        let departed = self.world.ships[self.player.index as usize].departed;

        self.radio_menu_input(ctx, &raw, &mut controls, &mut commands);
        if let Some(next) = self.testbed_result(ctx) {
            return next;
        }
        if let Some(next) = self.debrief_input(ctx, &raw) {
            return next;
        }
        if let Some(next) = self.overlay_input(ctx, &raw, &commands, alive) {
            return next;
        }
        self.chase.apply(&chase_input, dt);

        self.simulate(ctx, controls, dt);

        let (cam, view) = self.draw_scene(ctx, alive);
        let screen = Vec2::new(screen_width(), screen_height());
        self.draw_hud(ctx, &cam, view, alive, screen);
        self.draw_message_box(screen);
        self.draw_banners(view, alive, departed, screen);
        self.draw_layout_editor(&cam, screen);
        self.draw_menus(ctx, screen);
        self.draw_test_view(screen);
        // Other screens draw plain space: the sky belongs to this battle only.
        ctx.renderer.env_sky = None;
        ctx.renderer.planet = None;
        ctx.renderer.nebula = None;
        Next::Stay
    }

    /// Keeps the battle's music playing.
    fn music_frame(&mut self, ctx: &mut AppContext) {
        // Music: one of the campaign's sets, chosen by who is met here and the battle's seed;
        // its state from the nearest hostile on the radar.
        {
            let rules = &self.world.rules;
            // (Asked once a frame of a few dozen ships, and only when a set is kept for somebody.)
            let present: Vec<&str> = match rules.music.iter().any(|m| !m.factions.is_empty()) {
                true => present(&self.world, self.player, self.mission.as_ref().map(|m| &*m.def)),
                false => Vec::new(),
            };
            let set = crate::content::music::choose_set(&rules.music, self.seed as usize, &present);
            let state = match (set, self.world.get(self.player)) {
                (Some(s), Some(me)) => {
                    let hostiles = self
                        .world
                        .ships
                        .iter()
                        .filter(|o| {
                            o.alive && rules.hostile(me.faction, o.faction) && !rules.ship(o.class).kind.is_static()
                        })
                        .map(|o| o.position.distance(me.position));
                    crate::content::music::battle_state(&rules.music[s], hostiles)
                }
                _ => "cruise",
            };
            let rules = self.world.rules.clone();
            ctx.music.frame(&ctx.sounds, &rules, set, state, get_time());
        }
    }
}

impl FlightSession {
    /// One frame of the tablet console: its input joins this frame's `raw`; paired
    /// consoles get the catalogue (again when the craft changes) and 20 Hz telemetry.
    fn console_frame(&mut self, ctx: &mut AppContext, raw: &mut crate::input::RawInput) {
        use crate::remote::{protocol, server::Event};
        let Some(server) = &ctx.console else { return };
        let class = self.world.get(self.player).map(|s| s.class);
        let mut resend = class != self.console_class;
        for e in server.poll() {
            if let Event::Paired(id) = e {
                let welcome = crate::remote::json::Obj::new()
                    .str("type", "welcome")
                    .num("version", protocol::VERSION as f64)
                    .str("campaign", ctx.content.campaign.as_deref().unwrap_or(""))
                    .end();
                server.send(id, &welcome);
                resend = true;
            }
            // Tapping a contact on the map targets it (if the player can see it).
            if let Event::Input(_, protocol::Inbound::Target { index, generation }) = e {
                let id = crate::sim::ShipId { index, generation };
                let visible = match (self.world.get(self.player), self.world.get(id)) {
                    (Some(me), Some(t)) => crate::sim::systems::on_radar(&self.world, me, t),
                    _ => false,
                };
                if visible {
                    if let Some(me) = self.world.get_mut(self.player) {
                        me.target = Some(id);
                    }
                }
            }
            ctx.remote.apply(&e, get_time());
        }
        if resend {
            // The page builds its buttons anew, so none is held; and what was touched before the
            // battle's first frame was meant for another screen.
            ctx.remote = Default::default();
            server.broadcast(&protocol::catalogue(&self.world.rules, &self.world, self.player));
            // The console takes the look of the campaign and of this craft's cockpit.
            let cockpit = class.and_then(|c| self.world.rules.ship(c).cockpit.clone());
            server.broadcast(&protocol::theme(&self.world.rules.console.for_cockpit(cockpit.as_deref())));
            self.console_class = class;
            self.console_target = None; // a new console needs the target model too
        }
        // The target viewport's model (C3): sent when the target's class changes.
        let target_class =
            self.world.get(self.player).and_then(|s| s.target).and_then(|t| self.world.get(t)).map(|t| t.class);
        if let Some(tc) = target_class.filter(|tc| Some(*tc) != self.console_target) {
            let content = &ctx.content;
            let rules = &self.world.rules;
            let msg = self.console_models.entry(tc).or_insert_with(|| {
                let c = rules.ship(tc);
                let text = match content.load_model(&c.model, c.model_pack, c.model_scale) {
                    Ok(m) => {
                        let lod = m.lods.iter().find(|l| l.triangle_count() <= protocol::MODEL_TRIANGLE_BUDGET);
                        let lod = lod.unwrap_or_else(|| m.lods.last().expect("a model always has a LOD"));
                        // Each textured group: its average colour (shown until the
                        // image loads) and the image itself, shrunk, as a PNG.
                        let (colors, textures): (Vec<[f32; 3]>, Vec<Option<String>>) = lod
                            .groups
                            .iter()
                            .map(|g| {
                                match g.texture.as_ref().and_then(|t| content.load_texture(t, c.model_pack).ok()) {
                                    Some(img) => (
                                        protocol::average_color(&img.rgba),
                                        Some(protocol::texture_url(img.width, img.height, &img.rgba)),
                                    ),
                                    None => ([0.7, 0.7, 0.7], None),
                                }
                            })
                            .unzip();
                        protocol::model(&c.name, &m, &colors, &textures)
                    }
                    Err(_) => crate::remote::json::Obj::new().str("type", "model").str("name", &c.name).end(),
                };
                std::rc::Rc::new(text)
            });
            server.broadcast(msg);
            self.console_target = Some(tc);
        }
        // The map's contacts, 5 times a second, and new log lines as events.
        self.console_contacts_clock += get_frame_time();
        if self.console_contacts_clock >= 0.2 {
            self.console_contacts_clock = 0.0;
            server.broadcast(&protocol::contacts(&self.world, self.player));
        }
        for line in self.messages.since(self.console_messages_seen) {
            server.broadcast(&protocol::event(line));
        }
        self.console_messages_seen = self.messages.total();
        self.console_clock += get_frame_time();
        if self.console_clock >= 0.05 {
            self.console_clock = 0.0;
            server.broadcast(&protocol::telemetry(&self.world, self.player, self.world.time, self.console_hits));
        }
        ctx.remote.merge_into(raw, get_time());
    }

    /// One frame of the cockpit layout editor's input (see `hud::layout`).
    fn edit_layout(&mut self, ctx: &mut AppContext, raw: &crate::input::RawInput) {
        let Some(ed) = &mut self.editor else { return };
        let pressed = |k: &str| raw.pressed.contains(k);
        if pressed("escape") {
            self.editor = None;
            return;
        }
        let n = hud::draw::INSTRUMENTS.len();
        if pressed("tab") {
            ed.selected = if raw.shift { (ed.selected + n - 1) % n } else { (ed.selected + 1) % n };
            ed.drag = None;
        }
        let name = hud::draw::INSTRUMENTS[ed.selected].to_string();
        let screen = Vec2::new(screen_width(), screen_height());
        let (mx, my) = mouse_position();
        let mouse = Vec2::new(mx, my);
        let (_, wheel) = mouse_wheel();
        let grow = if pressed("equal") || pressed("kpadd") || wheel > 0.0 {
            1.05
        } else if pressed("minus") || pressed("kpsubtract") || wheel < 0.0 {
            1.0 / 1.05
        } else {
            1.0
        };
        if self.surfaces.contains_key(&name) {
            ed.message = format!("{name}: placed by the model's material; move it in your 3D program");
        } else if let Some(a) = self.anchors.get(&name).copied() {
            // 3D: click the dashboard to place; size with the wheel.
            if is_mouse_button_pressed(MouseButton::Left) {
                if let Some((model, offset)) = &self.cockpit_model {
                    let aspect = screen.x / screen.y;
                    let fov = cockpit_fov(self.design.x / self.design.y, aspect);
                    let dir = layout::cursor_ray(mouse, screen, fov, aspect);
                    match layout::pick(model.model.lods[0].triangles(), *offset, dir) {
                        Some((at, normal)) => {
                            self.anchors.insert(name.clone(), Anchor { at: at.into(), normal: normal.into(), ..a });
                            ed.changed = true;
                            ed.message = format!("{name} placed at {at:.3}");
                        }
                        None => ed.message = "No cockpit surface under the cursor".into(),
                    }
                }
            }
            if grow != 1.0 {
                self.anchors.insert(name.clone(), layout::scale_anchor(&a, grow));
                ed.changed = true;
            }
        } else if let Some(r) = self.instruments.get(&name).copied() {
            // 2D: drag to move, drag the corner to resize.
            let l = Layout::new(screen, self.design);
            let design_point = (mouse - l.offset) / l.scale;
            if is_mouse_button_pressed(MouseButton::Left) {
                ed.drag = layout::grip(r, design_point, 8.0 / l.scale.max(0.1)).map(|g| (g, design_point));
            }
            if !is_mouse_button_down(MouseButton::Left) {
                ed.drag = None;
            }
            let mut r2 = r;
            if let Some((g, last)) = ed.drag {
                r2 = layout::drag_rect(r2, g, design_point - last, 8.0);
                ed.drag = Some((g, design_point));
            }
            let step = if raw.shift { 10.0 } else { 1.0 };
            let nudge = Vec2::new(
                (pressed("right") as i32 - pressed("left") as i32) as f32,
                (pressed("down") as i32 - pressed("up") as i32) as f32,
            ) * step;
            r2 = layout::drag_rect(r2, layout::Grip::Move, nudge, 8.0);
            if grow != 1.0 {
                let (cx, cy) = (r2[0] + r2[2] * 0.5, r2[1] + r2[3] * 0.5);
                let (w, h) = (r2[2] * grow, r2[3] * grow);
                r2 = [cx - w * 0.5, cy - h * 0.5, w, h];
            }
            if r2 != r {
                self.instruments.insert(name.clone(), r2);
                ed.changed = true;
            }
        }
        if pressed("s") {
            let ed = self.editor.as_mut().expect("checked above");
            ed.message = match save_layout(ctx, self.cockpit_id.as_deref(), &self.instruments, &self.anchors) {
                Ok(path) => format!("Saved as an addon: {}", path.display()),
                Err(e) => format!("Not saved: {e}"),
            };
        }
    }
}

/// Saves a cockpit layout as a small addon in the user's mods folder, so it loads with
/// the campaign from now on (and can be copied into a mod's own rules).
fn save_layout(
    ctx: &AppContext,
    cockpit: Option<&str>,
    instruments: &HashMap<String, [f32; 4]>,
    anchors: &HashMap<String, Anchor>,
) -> Result<std::path::PathBuf, String> {
    let cockpit = cockpit.ok_or("this ship has no cockpit definition")?;
    let campaign = ctx.content.campaign.clone().unwrap_or_else(|| "all".into());
    let dir = crate::cli::user_data_dir()
        .ok_or("no user data folder")?
        .join("mods")
        .join(format!("{campaign}-cockpit-{cockpit}"));
    std::fs::create_dir_all(dir.join("rules")).map_err(|e| e.to_string())?;
    let pack = format!(
        "# yaml-language-server: $schema=../../schemas/pack.schema.json\n\
         # Written by the cockpit layout editor. Copy rules/cockpit-layout.yaml into your own\n\
         # mod to ship the layout with it.\n\
         id: {campaign}-cockpit-{cockpit}\nname: Cockpit layout ({cockpit})\nkind: addon\ntargets: [{campaign}]\nformat: 2\n"
    );
    crate::settings::write_whole(&dir.join("pack.yaml"), pack.as_bytes()).map_err(|e| e.to_string())?;
    let path = dir.join("rules").join("cockpit-layout.yaml");
    crate::settings::write_whole(&path, layout::layout_yaml(cockpit, instruments, anchors).as_bytes())
        .map_err(|e| e.to_string())?;
    Ok(path)
}

/// Draws each instrument of a 3D cockpit into its own texture, then maps the texture onto
/// the cockpit's surface, in perspective: `patches` say where ([`layout::Patch`]).
fn draw_patches(
    frame: &HudFrame,
    patches: &[(&str, &layout::Patch)],
    targets: &mut HashMap<String, RenderTarget>,
    cam: &SpaceCamera,
    screen: Vec2,
) {
    let Some(me) = frame.world.get(frame.player) else { return };
    // Texture pixels per screen pixel: drawing at twice the on-screen size keeps lines
    // and text crisp after the texture is mapped (and filtered) onto the dashboard.
    const DENSITY: f32 = 2.0;
    let mut placed: Vec<(&str, &layout::Patch, Vec<Vec2>)> = Vec::with_capacity(patches.len());
    for (name, patch) in patches {
        // Collecting `Option`s into an `Option<Vec>` stops at the first `None`: a patch
        // partly behind the eye is left out.
        let points: Option<Vec<Vec2>> =
            patch.points.iter().map(|(p, _)| cam.project(cam.position + cam.rotation * *p, screen)).collect();
        let Some(points) = points else { continue };
        let Some(size) = patch.picture_size(&points) else { continue };
        let w = (size.x * DENSITY).clamp(32.0, 2048.0).round();
        let h = (size.y * DENSITY).clamp(16.0, 2048.0).round();
        // Recreate the texture only when its size changes noticeably (window resizes).
        let stale = targets.get(*name).is_none_or(|rt| {
            let (tw, th) = (rt.texture.width(), rt.texture.height());
            (tw - w).abs() > tw * 0.2 || (th - h).abs() > th * 0.2
        });
        if stale {
            let rt = render_target(w as u32, h as u32);
            rt.texture.set_filter(FilterMode::Linear);
            targets.insert(name.to_string(), rt);
        }
        let rt = targets[*name].clone();
        let (w, h) = (rt.texture.width(), rt.texture.height());
        let mut camera = Camera2D::from_display_rect(Rect::new(0.0, 0.0, w, h));
        camera.render_target = Some(rt);
        set_camera(&camera);
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        let inner = HudFrame { layout: Layout::new(Vec2::new(w, h), Vec2::new(w, h)), text_scale: DENSITY, ..*frame };
        hud::draw::draw_instrument(&inner, me, name, [0.0, 0.0, w, h]);
        placed.push((name, patch, points));
    }
    set_default_camera();
    for (name, patch, points) in placed {
        let vertices = points
            .iter()
            .zip(&patch.points)
            // Render targets come out upside down: sample with v flipped.
            .map(|(p, (_, uv))| macroquad::models::Vertex::new(p.x, p.y, 0.0, uv.x, 1.0 - uv.y, WHITE))
            .collect();
        let texture = Some(targets[name].texture.clone());
        draw_mesh(&macroquad::models::Mesh { vertices, indices: patch.indices.clone(), texture });
    }
}

/// Where everything in the keys help goes, worked out by [`help_layout`]. Positions are
/// `(column, line)` pairs, turned into pixels by the caller.
#[derive(Debug, Clone, PartialEq)]
struct HelpLayout {
    /// Text lines per action: 2 when each description gets a line under its label, else 1.
    lines_per_row: usize,
    /// How many columns the list is split into.
    columns: usize,
    /// Where each group's title goes.
    titles: Vec<(usize, usize)>,
    /// Where each action's first line goes, in table order across all groups.
    rows: Vec<(usize, usize)>,
}

/// The narrowest column, in multiples of the text size, that is given description lines
/// (about 55 characters at the smaller description size; longer ones are shortened).
const HELP_DESCRIPTION_MIN_WIDTH: f32 = 20.0;

/// Places the keys help: groups top to bottom, spilling into further columns. A group
/// takes a title line, `lines_per_row` lines per action, and a blank line after; its title
/// is never left at the foot of a column without at least its first two actions.
fn help_place(group_sizes: &[usize], per_column: usize, lines_per_row: usize) -> HelpLayout {
    // At least one action (plus its title) must fit in a column, or nothing would move on.
    let per_column = per_column.max(1 + lines_per_row);
    let (mut titles, mut rows) = (Vec::new(), Vec::new());
    let (mut col, mut line) = (0usize, 0usize);
    for &n in group_sizes {
        if line > 0 && line + 1 + 2 * lines_per_row > per_column {
            (col, line) = (col + 1, 0);
        }
        titles.push((col, line));
        line += 1;
        for _ in 0..n {
            if line + lines_per_row > per_column {
                (col, line) = (col + 1, 0);
            }
            rows.push((col, line));
            line += lines_per_row;
        }
        line += 1;
    }
    HelpLayout { lines_per_row, columns: col + 1, titles, rows }
}

/// Chooses the keys help layout. `group_sizes` is the number of actions in each group,
/// `per_column` how many text lines fit in one column. Descriptions are shown, each on a
/// second line under its action, only if the columns that needs are still wide enough
/// to read them; otherwise each action keeps to one line, as a small screen needs.
/// Pure maths, so it is unit-tested.
fn help_layout(group_sizes: &[usize], per_column: usize, screen_width: f32, size: f32) -> HelpLayout {
    let detailed = help_place(group_sizes, per_column, 2);
    if screen_width / detailed.columns as f32 >= size * HELP_DESCRIPTION_MIN_WIDTH {
        detailed
    } else {
        help_place(group_sizes, per_column, 1)
    }
}

/// Shortens `text` with a trailing "..." until it is at most `max_width` pixels wide at
/// `size`, so a long description never runs into the next column.
fn fit_text(text: &str, max_width: f32, size: f32) -> String {
    let width = |s: &str| glyphs::width(s, size);
    if width(text) <= max_width {
        return text.to_string();
    }
    // Drop characters from the end until it fits. `char_indices` steps over whole
    // characters, so a multi-byte character is never cut in half.
    let mut end = text.len();
    while let Some((i, _)) = text[..end].char_indices().next_back() {
        end = i;
        let short = format!("{}...", text[..end].trim_end());
        if width(&short) <= max_width {
            return short;
        }
    }
    String::new()
}

/// The keys help overlay: every action, grouped, with the player's current bindings and,
/// when the screen has room, a dimmer line under each saying what it does. Laid out in as
/// many columns as the screen needs.
fn draw_help(bindings: &crate::input::Bindings, screen: Vec2) {
    draw_rectangle(0.0, 0.0, screen.x, screen.y, Color::new(0.0, 0.02, 0.0, 0.9));
    let size = (screen.y * 0.021).clamp(13.0, 20.0);
    let small = (size * 0.8).round();
    let line = size * 1.25;
    draw_centered("KEYS   (? or Shift+F1 or Esc to close)", size * 2.2, size * 1.4, Color::new(0.4, 1.0, 0.5, 1.0));
    let groups = crate::input::help_rows(bindings);
    let top = size * 4.0;
    let per_column = (((screen.y - top - size) / line) as usize).max(8);
    let sizes: Vec<usize> = groups.iter().map(|(_, r)| r.len()).collect();
    let layout = help_layout(&sizes, per_column, screen.x, size);
    let width = screen.x / layout.columns as f32;
    // (column, line) to the pixel position of a line's text baseline.
    let at = |(col, l): (usize, usize)| (col as f32 * width + size, top + l as f32 * line);
    // The layout's `rows` run through every group in order; this iterator hands them out.
    let mut places = layout.rows.iter().copied();
    for ((group, items), &title) in groups.iter().zip(&layout.titles) {
        let (x, y) = at(title);
        draw_text(group.title(), x, y, size, Color::new(0.4, 1.0, 0.5, 1.0));
        for (item, place) in items.iter().zip(&mut places) {
            let (x, y) = at(place);
            draw_text(item.label, x, y, size, WHITE);
            draw_text(&item.keys, x + width * 0.48, y, size, Color::new(0.75, 0.85, 0.75, 1.0));
            if layout.lines_per_row == 2 {
                // The description, indented and dimmer, on the line below the label.
                let text = fit_text(item.description, width - size * 2.5, small);
                draw_text(&text, x + size * 0.5, y + line * 0.9, small, Color::new(0.55, 0.68, 0.58, 1.0));
            }
        }
    }
}

/// The debrief panel over the frozen battle.
fn draw_debrief(d: &crate::mission::Debrief, screen: Vec2, test: bool) {
    let (w, h) = ((screen.x * 0.6).min(760.0), (screen.y * 0.6).min(520.0));
    let (x, y) = ((screen.x - w) * 0.5, (screen.y - h) * 0.5);
    draw_rectangle(x, y, w, h, Color::new(0.0, 0.04, 0.0, 0.88));
    draw_rectangle_lines(x, y, w, h, 2.0, Color::new(0.35, 1.0, 0.45, 0.8));
    let (title, color) = match d.result.as_str() {
        "win" => ("MISSION ACCOMPLISHED", Color::new(0.4, 1.0, 0.5, 1.0)),
        "lose" => ("MISSION FAILED", Color::new(1.0, 0.35, 0.3, 1.0)),
        "killed" => ("YOUR CRAFT WAS DESTROYED", Color::new(1.0, 0.35, 0.3, 1.0)),
        "draw" => ("MISSION ENDED", YELLOW),
        _ => ("LEFT THE BATTLE", YELLOW),
    };
    draw_centered(title, y + 48.0, 34.0, color);
    let mut ly = y + 90.0;
    let green = Color::new(0.7, 0.95, 0.75, 1.0);
    for line in wrap_text(&d.text, (w / 11.0) as usize) {
        draw_text(&line, x + 24.0, ly, 20.0, green);
        ly += 24.0;
    }
    ly += 10.0;
    let mins = (d.seconds / 60.0) as u32;
    let stats = format!("Kills {}   Losses {}   Time {}:{:02}", d.kills, d.losses, mins, d.seconds as u32 % 60);
    draw_text(&stats, x + 24.0, ly, 20.0, WHITE);
    ly += 30.0;
    for (k, met) in &d.optional {
        let mark = if *met { "[x]" } else { "[ ]" };
        draw_text(&format!("{mark} {}", k.replace('_', " ")), x + 24.0, ly, 20.0, if *met { green } else { GRAY });
        ly += 24.0;
    }
    if !d.campaign.is_empty() {
        ly += 6.0;
        let by = if test { "not applied in a test flight" } else { "applied by the strategy layer" };
        draw_text(&format!("Campaign effects ({by}):"), x + 24.0, ly, 18.0, GRAY);
        ly += 22.0;
        for c in &d.campaign {
            draw_text(&format!("  {c}"), x + 24.0, ly, 18.0, LIGHTGRAY);
            ly += 20.0;
        }
    }
    let back = if test { "editor" } else { "launcher" };
    draw_centered(&format!("Enter: fly again     L / Esc: {back}"), y + h - 20.0, 20.0, YELLOW);
}

/// Splits text into lines of at most `width` characters at spaces.
fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.len() + 1 + word.len() > width.max(10) {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn draw_centered(s: &str, y: f32, size: f32, color: Color) {
    let w = glyphs::width(s, size);
    draw_text(s, (screen_width() - w) * 0.5, y, size, color);
}

/// The ship status display's craft picture (#147): with 2D cockpit art whose cockpit
/// names a `craft_art` region, that region of the art (in texture pixels: the design
/// rect scaled by the art's size over the design); otherwise the class's silhouette.
fn craft_image<'a>(
    art: Option<&'a Texture2D>,
    craft_art: Option<[f32; 4]>,
    design: Vec2,
    silhouette: Option<&'a Texture2D>,
) -> Option<(&'a Texture2D, Option<Rect>)> {
    if let (Some(tex), Some(a)) = (art, craft_art) {
        let (kx, ky) = (tex.width() / design.x.max(1.0), tex.height() / design.y.max(1.0));
        return Some((tex, Some(Rect::new(a[0] * kx, a[1] * ky, a[2] * kx, a[3] * ky))));
    }
    silhouette.map(|t| (t, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::FactionId;
    use crate::sim::test_support::world;
    use crate::sim::Pilot;

    #[test]
    fn views_place_the_camera() {
        let (pos, rot, r) = (Vec3::new(100.0, 0.0, 0.0), Quat::IDENTITY, 10.0);
        let chase = ChaseOrbit::default();
        let (p, q) = view_pose(View::Cockpit, pos, rot, r, &chase);
        assert!(p.distance(pos) < r && q == rot);
        let (_, q) = view_pose(View::Left, pos, rot, r, &chase);
        assert!(((q * Vec3::NEG_Z) - Vec3::NEG_X).length() < 1e-5, "left view looks left");
        let (_, q) = view_pose(View::RearRight, pos, rot, r, &chase);
        let look = q * Vec3::NEG_Z;
        assert!(look.z > 0.5 && look.x > 0.5, "rear-right looks back and right");
        let (p, _) = view_pose(View::Chase, pos, rot, r, &chase);
        assert!(p.z > pos.z + 2.0 * r && p.y > pos.y, "chase sits behind and above");
        let (p, q) = view_pose(View::ChaseManual, pos, rot, r, &chase);
        assert!(((q * Vec3::NEG_Z) - (pos - p).normalize()).length() < 1e-4, "orbit looks at the ship");
        assert!(shows_own_ship(View::Chase) && !shows_own_ship(View::Cockpit));
    }

    #[test]
    fn the_keys_help_shows_descriptions_only_when_the_columns_are_wide_enough() {
        // 3 groups of 10 actions: 22 lines each with descriptions, 12 without.
        let groups = [10, 10, 10];
        // A wide screen: in 45-line columns, two groups share the first column (lines
        // 0-43) and the third starts the second. 960 px columns are plenty.
        let l = help_layout(&groups, 45, 1920.0, 20.0);
        assert_eq!((l.lines_per_row, l.columns), (2, 2));
        assert_eq!(l.titles, vec![(0, 0), (0, 22), (1, 0)]);
        assert_eq!(l.rows[..2], [(0, 1), (0, 3)], "each action takes two lines");
        assert_eq!(l.rows.len(), 30, "every action is placed");
        // A narrow screen: 2 columns of 400 px are under 20 x 24 px, so one line each,
        // and then everything fits in one column.
        let l = help_layout(&groups, 45, 800.0, 24.0);
        assert_eq!((l.lines_per_row, l.columns), (1, 1));
        assert_eq!(l.rows[..2], [(0, 1), (0, 2)]);
        // A short screen: a group spills into the next column, and a title never sits at
        // the foot of a column without at least its first two actions.
        let l = help_place(&groups, 10, 1);
        assert_eq!(l.titles[0], (0, 0));
        assert_eq!(l.rows[8..10], [(0, 9), (1, 0)], "the first group spills over");
        assert_eq!(l.titles[1], (1, 2), "a title with room for two actions stays");
        assert!(l.titles.iter().all(|&(_, line)| line + 3 <= 10));
        // Degenerate input never divides by zero or loops forever.
        assert_eq!(help_layout(&[], 0, 100.0, 20.0).columns, 1);
        assert_eq!(help_place(&[3], 0, 2).rows.len(), 3);
    }

    #[test]
    fn cockpit_fov_widens_only_on_narrow_screens() {
        let base = 60f32.to_radians();
        assert_eq!(cockpit_fov(16.0 / 9.0, 16.0 / 9.0), base);
        assert_eq!(cockpit_fov(16.0 / 9.0, 21.0 / 9.0), base, "wider screens keep 60°");
        let f = cockpit_fov(16.0 / 9.0, 4.0 / 3.0);
        // The horizontal half-angle must match the design's at 60° vertical.
        let horizontal = |fov: f32, a: f32| ((fov * 0.5).tan() * a).atan();
        assert!((horizontal(f, 4.0 / 3.0) - horizontal(base, 16.0 / 9.0)).abs() < 1e-5);
    }

    #[test]
    fn chase_orbit_responds_and_resets() {
        let mut c = ChaseOrbit::default();
        c.apply(&ChaseInput { yaw: 1.0, pitch: 1.0, zoom: 1.0, reset: false }, 0.5);
        assert!(c.yaw > 0.0 && c.pitch > 0.25 && c.distance < 3.2);
        c.apply(&ChaseInput { reset: true, ..Default::default() }, 0.0);
        assert_eq!(c, ChaseOrbit::default());
    }

    #[test]
    fn the_line_under_the_verdict_says_how_to_leave() {
        assert_eq!(leave_line("WON", 1, false, false, "H"), "WON  -  1 enemy remains  (fly to a jump point to leave)");
        assert_eq!(leave_line("WON", 3, true, false, "J"), "WON  -  3 enemies remain  (press J to jump out)");
        assert_eq!(leave_line("WON", 2, false, true, "H"), "WON  -  2 enemies remain  (climb out of the sky to leave)");
        assert_eq!(leave_line("WON", 0, true, false, "H"), "WON  (press H to jump out)");
    }

    #[test]
    fn the_debrief_waits_for_the_delay_after_the_result() {
        assert!(!debrief_due(Some(100.0), 110.0, 30.0), "still watching");
        assert!(debrief_due(Some(100.0), 130.0, 30.0));
        assert!(debrief_due(Some(100.0), 100.0, 0.0), "no delay: at once");
        assert!(debrief_due(None, 0.0, 30.0));
    }

    #[test]
    fn campaign_stances_decide_who_fights_whom() {
        let mut w = crate::sim::test_support::world();
        let f = w.rules.ship_id("fighter").unwrap();
        let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, glam::Quat::IDENTITY, crate::sim::Pilot::External);
        let (a, b) = (w.rules.factions[0].id.clone(), w.rules.factions[1].id.clone());
        assert!(w.rules.hostile(FactionId(0), FactionId(1)), "the test rules start hostile");
        apply_stances(&mut w, me, &[(b.clone(), false)]);
        assert!(!w.rules.hostile(FactionId(0), FactionId(1)), "made friends");
        apply_stances(&mut w, me, &[(b, true), (a, false)]);
        assert!(w.rules.hostile(FactionId(0), FactionId(1)), "hostile again; its own faction is left alone");
    }

    #[test]
    fn a_campaign_loadout_refits_the_players_class_in_this_battle_only() {
        let mut w = crate::sim::test_support::world();
        let f = w.rules.ship_id("fighter").unwrap();
        let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, glam::Quat::IDENTITY, crate::sim::Pilot::External);
        let shared = w.rules.clone();
        let beam = w.rules.beams[0].id.clone();
        let missile = w.rules.missiles[0].id.clone();
        let l = crate::campaign::Loadout {
            beams: vec![beam.clone(), beam.clone(), beam],
            missiles: vec![(missile, 7), ("nope".into(), 3)],
            shields: Some(321.0),
            armor: Some(55.0),
            thrust: None,
            speed: 0.5,
            free_jump: true,
            ..Default::default()
        };
        let top = w.rules.ship(f).max_speed;
        apply_loadout(&mut w, me, &l);
        assert_eq!(w.rules.ship(f).max_speed, top * 1.5, "a better engine");
        assert!(w.rules.ship(f).free_jump && !shared.ship(f).free_jump);
        let s = w.get(me).unwrap();
        assert_eq!((s.shield_fore, s.shield_aft, s.armor), (321.0, 321.0, 55.0), "fitted protection");
        assert_eq!(w.rules.ship(f).beams.len(), 3, "three beam mounts now");
        assert_eq!(w.get(me).unwrap().beam_cooldown.len(), 3);
        assert_eq!(w.get(me).unwrap().missiles, vec![(crate::content::rules::MissileId(0), 7)], "unknown ids skipped");
        assert_eq!(shared.ship(f).beams.len(), 2, "the shared rules are untouched");
        // An empty loadout keeps the class's own weapons.
        let mut w2 = crate::sim::test_support::world();
        let me2 = w2.spawn(f, FactionId(0), "me", Vec3::ZERO, glam::Quat::IDENTITY, crate::sim::Pilot::External);
        apply_loadout(&mut w2, me2, &Default::default());
        assert_eq!(w2.rules.ship(f).beams.len(), 2);
    }

    #[test]
    fn a_wingman_answers_in_its_own_voice() {
        use crate::content::rules::{FactionId, VoiceSet};
        let mut w = crate::sim::test_support::world();
        let mut rules = (*w.rules).clone();
        rules.voices = vec![VoiceSet {
            color: None,
            name: None,
            face: None,
            answers: Vec::new(),
            pack: 0,
            id: "v".into(),
            lines: vec![("acknowledge".into(), vec![4, 5]), ("down".into(), vec![9])],
        }];
        w.rules = std::sync::Arc::new(rules);
        let f = w.rules.ship_id("fighter").unwrap();
        let me = w.spawn(f, FactionId(0), "me", glam::Vec3::ZERO, glam::Quat::IDENTITY, crate::sim::Pilot::External);
        assert_eq!(wingman_voice(&w, me, None, "acknowledge", 0), None, "no wingmen yet");
        let ai = crate::sim::ai::AiState::new(crate::sim::ai::Behaviour::Wingman, Some(me), glam::Vec3::X * 60.0);
        let wing =
            w.spawn(f, FactionId(0), "wing", glam::Vec3::X * 60.0, glam::Quat::IDENTITY, crate::sim::Pilot::Ai(ai));
        assert_eq!(wingman_voice(&w, me, None, "acknowledge", 0), None, "a wingman without a voice says nothing");
        w.get_mut(wing).unwrap().voice = Some(0);
        assert_eq!(wingman_voice(&w, me, None, "acknowledge", 1), Some(5));
        assert_eq!(wingman_voice(&w, me, None, "status", 0), None, "a line the voice lacks");
        assert_eq!(wingman_voice(&w, me, Some(wing), "down", 0), None, "the lost wingman is not the speaker");
    }

    #[test]
    fn a_target_is_marked_kept_and_called_back() {
        let mut w = world();
        let (f, r) = (w.rules.ship_id("fighter").unwrap(), w.rules.ship_id("raider").unwrap());
        let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let ward = w.spawn(f, FactionId(0), "ward", Vec3::X * 300.0, Quat::IDENTITY, Pilot::External);
        let foe = w.spawn(r, FactionId(1), "foe", Vec3::Z * 500.0, Quat::IDENTITY, Pilot::External);
        assert_eq!(apply_command(&mut w, me, Command::MarkTarget), ["NO TARGET TO MARK"]);
        assert_eq!(apply_command(&mut w, me, Command::TargetMarked), ["NO MARKED CRAFT IN RANGE"]);
        w.get_mut(me).unwrap().target = Some(ward);
        assert_eq!(apply_command(&mut w, me, Command::MarkTarget), ["MARKED: FIGHTER"]);
        apply_command(&mut w, me, Command::NearestEnemy);
        // Nothing lies ahead: the target and the mark both stay.
        assert_eq!(apply_command(&mut w, me, Command::TargetInSights), ["NOTHING IN SIGHTS"]);
        assert_eq!((w.get(me).unwrap().target, w.get(me).unwrap().marked), (Some(foe), Some(ward)));
        assert_eq!(apply_command(&mut w, me, Command::TargetMarked), ["TARGET: FIGHTER"]);
        assert_eq!(apply_command(&mut w, me, Command::MarkTarget), ["MARK REMOVED"]);
        assert_eq!(w.get(me).unwrap().marked, None);
        // With no target, the key takes an old mark off.
        w.get_mut(me).unwrap().marked = Some(ward);
        w.get_mut(me).unwrap().target = None;
        assert_eq!(apply_command(&mut w, me, Command::MarkTarget), ["MARK REMOVED"]);
        w.get_mut(me).unwrap().marked = Some(ward);
        w.events = vec![SimEvent::Departed { ship: ward, position: Vec3::ZERO, jumped: true }];
        assert_eq!(event_messages(&w, me), [("MARKED FIGHTER JUMPED OUT".to_string(), Source::Own)]);
    }

    #[test]
    fn commands_target_and_order_wingmen() {
        let mut w = world();
        let f = w.rules.ship_id("fighter").unwrap();
        let r = w.rules.ship_id("raider").unwrap();
        let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let foe = w.spawn(r, FactionId(1), "foe", Vec3::new(0.0, 0.0, -500.0), Quat::IDENTITY, Pilot::External);
        assert_eq!(apply_command(&mut w, me, Command::NearestEnemy), vec!["TARGET: RAIDER"]);
        assert_eq!(w.get(me).unwrap().target, Some(foe));
        assert_eq!(apply_command(&mut w, me, Command::WingFireAtWill), vec!["NO WINGMEN"]);
        assert_eq!(apply_command(&mut w, me, Command::WingStatus), vec!["NO WINGMEN"]);
        w.spawn(
            f,
            FactionId(0),
            "wing",
            Vec3::X * 50.0,
            Quat::IDENTITY,
            Pilot::Ai(ai::AiState::new(ai::Behaviour::Wingman, Some(me), Vec3::X * 50.0)),
        );
        assert_eq!(apply_command(&mut w, me, Command::WingAttackMyTarget), vec!["WINGMEN: ATTACK MY TARGET"]);
        assert_eq!(apply_command(&mut w, me, Command::WingFormation), vec!["WINGMEN: IGNORE MY TARGET"]);
        assert_eq!(apply_command(&mut w, me, Command::WingEvasive), vec!["WINGMEN: EVASIVE!"]);
        assert_eq!(apply_command(&mut w, me, Command::WingRetreat), vec!["WINGMEN: RETREAT!"]);
        assert_eq!(apply_command(&mut w, me, Command::WingCover), vec!["WINGMEN: COVER ME"]);
        assert_eq!(apply_command(&mut w, me, Command::ToggleModules), vec!["TARGETING IGNORES STATION MODULES"]);
        assert!(w.get(me).unwrap().skip_modules);
        assert_eq!(apply_command(&mut w, me, Command::WingStatus).len(), 1, "one line per wingman");
        assert!(apply_command(&mut w, me, Command::Pause).is_empty(), "not a world command");
        w.get_mut(foe).unwrap().alive = false;
        w.get_mut(me).unwrap().target = None;
        assert_eq!(apply_command(&mut w, me, Command::NearestEnemy), vec!["NO TARGET"]);
        assert!(apply_command(&mut w, me, Command::NextTarget)[0].starts_with("TARGET:"));
        assert!(!apply_command(&mut w, me, Command::PrevTarget).is_empty());
        assert!(!apply_command(&mut w, me, Command::TargetInSights).is_empty());
        // An order to one wingman reaches only that one.
        let second = w.spawn(
            f,
            FactionId(0),
            "two",
            Vec3::X * 90.0,
            Quat::IDENTITY,
            Pilot::Ai(ai::AiState::new(ai::Behaviour::Wingman, Some(me), Vec3::X * 90.0)),
        );
        let said = apply_order(&mut w, me, Command::WingFireAtWill, Some(second));
        assert_eq!(said, Some(vec!["TWO: FIRE AT WILL".to_string()]));
        let orders: Vec<_> = ai::wing_status(&w, me, None);
        assert!(orders[0].ends_with("COVERING YOU") && orders[1].ends_with("ENGAGING"), "{orders:?}");
        assert_eq!(apply_order(&mut w, me, Command::Pause, None), None);
    }

    #[test]
    fn events_become_pilot_messages() {
        let mut w = world();
        let f = w.rules.ship_id("fighter").unwrap();
        let r = w.rules.ship_id("raider").unwrap();
        let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let foe = w.spawn(r, FactionId(1), "foe", Vec3::new(0.0, 0.0, -500.0), Quat::IDENTITY, Pilot::External);
        w.events = vec![
            SimEvent::Message { ship: me, text: "WEAPONS FULL".into() },
            SimEvent::Message { ship: foe, text: "not mine".into() },
            SimEvent::LockAcquired { ship: me },
            SimEvent::NoEnergy { ship: me },
            SimEvent::Destroyed { ship: foe, position: Vec3::ZERO, radius: 5.0 },
            SimEvent::Destroyed { ship: me, position: Vec3::ZERO, radius: 5.0 },
        ];
        assert_eq!(
            event_messages(&w, me).into_iter().map(|(text, _)| text).collect::<Vec<_>>(),
            vec![
                "WEAPONS FULL",
                "MISSILE LOCK",
                "INSUFFICIENT POWER",
                "RAIDER DESTROYED",
                "YOUR SHIP HAS BEEN DESTROYED"
            ]
        );
    }

    #[test]
    fn only_what_somebody_else_says_is_received() {
        let mut w = world();
        let f = w.rules.ship_id("fighter").unwrap();
        let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let foe = w.spawn(f, FactionId(1), "foe", Vec3::Z * -500.0, Quat::IDENTITY, Pilot::External);
        let at = Vec3::X * 50.0;
        let pilot = Pilot::Ai(ai::AiState::new(ai::Behaviour::Wingman, Some(me), at));
        let wing = w.spawn(f, FactionId(0), "wing", at, Quat::IDENTITY, pilot);
        w.get_mut(foe).unwrap().voice = Some(4);
        w.get_mut(wing).unwrap().voice = Some(2);
        let say = |ship: ShipId, text: &str, wingmen: bool| SimEvent::Radio { ship, text: text.into(), wingmen };
        w.events = vec![
            say(me, "my taunt", false),
            SimEvent::LockAcquired { ship: me },
            say(foe, "its answer", false),
            say(me, "a wingman's warning", true),
        ];
        let expected = [
            ("my taunt", Source::Own),
            ("MISSILE LOCK", Source::Own),
            ("its answer", Source::Radio(Some(4))),
            ("a wingman's warning", Source::Radio(Some(2))),
        ];
        assert_eq!(event_messages(&w, me), expected.map(|(t, s)| (t.to_string(), s)));
    }
}
