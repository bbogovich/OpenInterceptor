//! # Ship systems: power, damage to systems, repair and special equipment
//!
//! Everything a pilot manages *inside* the ship during a fight:
//!
//! | Mechanic | Rule (data in the ruleset) |
//! |---|---|
//! | **Power** | Two settings, beam charge and shield charge, each one of the `[power]` levels (A–E). Together with every switched-on system they may not exceed the `Budget`. |
//! | **Shield balance** | Equal, forward or aft: the favoured facing holds more, the other less; points above a facing's capacity flow to the other one. |
//! | **Systems** | Each fitted system has hit points. Damage that gets past the armour also strikes one system at random — or, with `damage.system_table`, is shared out by weighted rolls that also hit beam mounts and launchers. How well a damaged system works is its `efficiency` table (by default: fully above half its hit points, half at or below, nothing at zero until repaired; far below zero it is destroyed). Engines below `disables_below` disable the ship. |
//! | **Repair** | The crew repairs one system at a time, worst first; a damage control computer multiplies the speed. With `damage.repair_order`, the whole rate goes to the first item in the order that needs it, hull included. |
//! | **Tractor beam** | Holds the target at a distance and drags it along; while it is on, beams cannot fire. A disabled ship held when you jump out is *captured*. |
//! | **Cloak** | Hides the ship from enemy sensors beyond the cloak's range; firing drops it. Missiles homing on a cloaked ship may lose it. |
//! | **ECM** | Incoming missiles within range may lose their lock each second. |
//! | **Hyperdrive** | A countdown, then the ship leaves the battle; pressing again aborts. |
//!
//! [`handle_requests`] runs early in a tick (it acts on the pilot's switches) and
//! [`step`] runs after combat (recharge, repair, tractor, countermeasures, jumps).
//!
//! ## Pure helpers
//!
//! The power arithmetic ([`raise`], [`cycle`]) works on a plain [`Power`] value and the
//! rules, not on the world, so it is easy to test exhaustively.

use super::flight::approach_vec;
use super::{Condition, Power, Requests, ShieldBalance, Ship, ShipId, SimEvent, World};
use crate::content::equipment::{BalanceMode, PowerRules, RepairItem, SystemHit, SystemKind};
use crate::content::rules::{Ruleset, ShipClass};

/// Which of the two power settings a request changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Beam,
    Shield,
}

/// Power steps used by switched-on systems.
pub fn switched_power(ship: &Ship, rules: &Ruleset) -> u32 {
    ship.systems.iter().filter(|s| s.on).map(|s| rules.system(s.id).power as u32).sum()
}

/// Power steps in use: both settings plus switched-on systems.
pub fn power_used(ship: &Ship, rules: &Ruleset) -> u32 {
    ship.power.beam as u32 + ship.power.shield as u32 + switched_power(ship, rules)
}

/// The share of the ship's power that drives its engines, 0..1: what the two settings and
/// switched-on systems leave. With `flight.drive` (the original's motion) it is that model's
/// figure, else the free part of the budget.
pub fn engine_share(ship: &Ship, rules: &Ruleset) -> f32 {
    share_left(power_used(ship, rules), rules)
}

/// The share of the power that `used` steps leave.
pub fn share_left(used: u32, rules: &Ruleset) -> f32 {
    let each = match &rules.flight.drive {
        Some(d) => d.power_cost,
        None => 1.0 / f32::from(rules.power.budget.max(1)),
    };
    (1.0 - each * used as f32).clamp(0.0, 1.0)
}

/// Raises `which` by one level. If that goes over the budget the *other* setting is
/// lowered as far as needed. Returns false, leaving `power` unchanged, when the setting
/// is already at the top or the budget cannot be met (`switched` = steps used by
/// switched-on systems).
pub fn raise(power: &mut Power, which: Setting, rules: &PowerRules, switched: u32) -> bool {
    let (mut mine, mut other) = match which {
        Setting::Beam => (power.beam, power.shield),
        Setting::Shield => (power.shield, power.beam),
    };
    if mine + 1 >= rules.levels() {
        return false;
    }
    mine += 1;
    while (mine + other) as u32 + switched > rules.budget as u32 && other > 0 {
        other -= 1;
    }
    if (mine + other) as u32 + switched > rules.budget as u32 {
        return false;
    }
    match which {
        Setting::Beam => (power.beam, power.shield) = (mine, other),
        Setting::Shield => (power.shield, power.beam) = (mine, other),
    }
    true
}

/// Sets `which` to `level` (clamped to the levels there are), as from a slider. Like
/// [`raise`], the *other* setting is lowered as far as the budget needs; returns false,
/// leaving `power` unchanged, when the budget cannot be met even so.
pub fn set_level(power: &mut Power, which: Setting, level: u8, rules: &PowerRules, switched: u32) -> bool {
    let top = rules.levels().saturating_sub(1);
    let mine = level.min(top);
    let mut other = match which {
        Setting::Beam => power.shield,
        Setting::Shield => power.beam,
    };
    while (mine + other) as u32 + switched > rules.budget as u32 && other > 0 {
        other -= 1;
    }
    if (mine + other) as u32 + switched > rules.budget as u32 {
        return false;
    }
    match which {
        Setting::Beam => (power.beam, power.shield) = (mine, other),
        Setting::Shield => (power.shield, power.beam) = (mine, other),
    }
    true
}

/// Steps `which` up one level, wrapping from the top level back to A (the original's
/// F9/F10 keys). Raising follows the same budget rule as [`raise`].
pub fn cycle(power: &mut Power, which: Setting, rules: &PowerRules, switched: u32) -> bool {
    let current = match which {
        Setting::Beam => &mut power.beam,
        Setting::Shield => &mut power.shield,
    };
    if *current + 1 >= rules.levels() {
        *current = 0;
        return true;
    }
    raise(power, which, rules, switched)
}

/// Capacity of the fore and aft shields for a balance setting.
pub fn shield_caps(shields: f32, balance: ShieldBalance, shift: f32) -> (f32, f32) {
    let b = match balance {
        ShieldBalance::Equal => 0.0,
        ShieldBalance::Forward => shift,
        ShieldBalance::Aft => -shift,
    };
    (shields * (1.0 + b), shields * (1.0 - b))
}

/// The power settings as the pilot's message line shows them; `engines` is the share of the
/// power left for them, where they live on it.
pub fn power_message(p: &Power, rules: &PowerRules, engines: Option<f32>) -> String {
    let pct = |table: &[f32], level: u8| {
        let max = table.iter().cloned().fold(0.0f32, f32::max).max(1e-6);
        (table.get(level as usize).copied().unwrap_or(0.0) / max * 100.0).round()
    };
    let engines = engines.map(|e| format!("  ENGINES {:.0}%", e * 100.0)).unwrap_or_default();
    format!(
        "BEAMS {} {:.0}%  SHIELDS {} {:.0}%{engines}",
        PowerRules::letter(p.beam),
        pct(&rules.beam_recharge, p.beam),
        PowerRules::letter(p.shield),
        pct(&rules.shield_recharge, p.shield)
    )
}

/// Acts on every ship's power and equipment switches (see the module docs).
pub fn handle_requests(w: &mut World) {
    let rules = w.rules.clone();
    for i in 0..w.ships.len() {
        let r = w.ships[i].controls.requests;
        if !w.ships[i].alive || r == Requests::default() {
            continue;
        }
        let id = w.id_of(i);
        // Read what we need about the target before borrowing our own ship mutably.
        let target = w.ships[i].target.and_then(|t| w.get(t).map(|s| (t, s.position)));
        // And what the place says to a jump.
        let way = match (w.may_jump(id), w.jump_bound(id)) {
            (true, false) => JumpWay::Anywhere,
            (true, true) => JumpWay::Here,
            (false, _) => JumpWay::Elsewhere { up: w.sky_exit().is_some() },
        };
        let mut messages: Vec<String> = Vec::new();
        let mut switched: Vec<(SystemKind, bool)> = Vec::new();
        let s = &mut w.ships[i];
        let budget_used = switched_power(s, &rules);
        let mut changed = false;
        let p = &rules.power;
        for (pressed, setting, wraps) in [
            (r.beam_charge, Setting::Beam, true),
            (r.shield_charge, Setting::Shield, true),
            (r.power_to_beams, Setting::Beam, false),
            (r.power_to_shields, Setting::Shield, false),
        ] {
            if !pressed {
                continue;
            }
            let ok = if wraps {
                cycle(&mut s.power, setting, p, budget_used)
            } else {
                raise(&mut s.power, setting, p, budget_used)
            };
            if ok {
                changed = true;
            } else {
                messages.push(match setting {
                    Setting::Beam if s.power.beam + 1 >= p.levels() => "BEAM CHARGE AT MAXIMUM".into(),
                    Setting::Shield if s.power.shield + 1 >= p.levels() => "SHIELD CHARGE AT MAXIMUM".into(),
                    _ => "INSUFFICIENT POWER".into(),
                });
            }
        }
        for (level, setting) in [(r.set_beam, Setting::Beam), (r.set_shield, Setting::Shield)] {
            let Some(level) = level else { continue };
            let before = s.power;
            if set_level(&mut s.power, setting, level, p, budget_used) {
                changed |= s.power != before;
            } else {
                messages.push("INSUFFICIENT POWER".into());
            }
        }
        if changed {
            // The engines' share matters to the pilot only where they fly on it.
            let engines = p.engines.is_some() || rules.flight.drive.is_some();
            messages.push(power_message(&s.power, p, engines.then(|| engine_share(s, &rules))));
        }
        if let Some(b) = r.set_balance.filter(|b| *b != s.power.balance) {
            s.power.balance = b;
            messages.push(
                match b {
                    ShieldBalance::Equal => "SHIELDS BALANCED",
                    ShieldBalance::Forward => "SHIELDS FULL FORWARD",
                    ShieldBalance::Aft => "SHIELDS FULL AFT",
                }
                .into(),
            );
        }
        if r.shield_balance {
            s.power.balance = match s.power.balance {
                ShieldBalance::Equal => ShieldBalance::Forward,
                ShieldBalance::Forward => ShieldBalance::Aft,
                ShieldBalance::Aft => ShieldBalance::Equal,
            };
            messages.push(
                match s.power.balance {
                    ShieldBalance::Equal => "SHIELDS BALANCED",
                    ShieldBalance::Forward => "SHIELDS FULL FORWARD",
                    ShieldBalance::Aft => "SHIELDS FULL AFT",
                }
                .into(),
            );
        }
        for (pressed, kind) in
            [(r.tractor, SystemKind::Tractor), (r.cloak, SystemKind::Cloak), (r.ecm, SystemKind::Ecm)]
        {
            if pressed {
                let (m, sw) = toggle(s, kind, &rules, target);
                messages.push(m);
                if let Some(on) = sw {
                    switched.push((kind, on));
                }
            }
        }
        if r.hyperspace {
            messages.push(toggle_hyperspace(s, &rules, way));
        }
        // A mine going off: its first missile rack is the warhead.
        let warhead = r.detonate.then(|| s.missiles.first().map(|(m, _)| *m)).flatten();
        let at = s.position;
        for text in messages {
            w.events.push(SimEvent::Message { ship: id, text });
        }
        for (kind, on) in switched {
            w.events.push(SimEvent::Switched { ship: id, kind, on });
        }
        if let Some(m) = warhead {
            let class = rules.missile(m);
            // A mine's blast reaches four times its warhead's fuse radius (at least 100 m).
            let radius = (class.proximity_radius * 4.0).max(100.0);
            super::guidance::area_blast(w, at, radius, class.proximity_damage, Some(id));
            super::combat::apply_damage(w, id, f32::MAX / 4.0, at);
        }
    }
}

/// Switches a tractor, cloak or ECM on or off. Returns the pilot's message and, if the
/// switch changed, the new state.
fn toggle(
    s: &mut Ship,
    kind: SystemKind,
    rules: &Ruleset,
    target: Option<(ShipId, glam::Vec3)>,
) -> (String, Option<bool>) {
    let Some((idx, sys)) = s.system(kind).map(|(i, st)| (i, *st)) else {
        let what = match kind {
            SystemKind::Tractor => "TRACTOR BEAM",
            SystemKind::Cloak => "CLOAKING DEVICE",
            _ => "ECM",
        };
        return (format!("NO {what} FITTED"), None);
    };
    let def = rules.system(sys.id);
    let name = def.name.to_uppercase();
    if sys.on {
        s.systems[idx].on = false;
        if kind == SystemKind::Tractor {
            s.towing = None;
        }
        return (format!("{name} OFF"), Some(false));
    }
    let eff = sys.efficiency();
    if eff <= 0.0 {
        return (format!("{name} INOPERATIVE"), None);
    }
    if power_used(s, rules) + def.power as u32 > rules.power.budget as u32 {
        return (format!("INSUFFICIENT POWER FOR {name}"), None);
    }
    if kind == SystemKind::Tractor {
        match target.filter(|(_, p)| p.distance(s.position) <= def.range * eff) {
            Some((t, _)) => s.towing = Some(t),
            None => return ("NO TARGET IN TRACTOR RANGE".into(), None),
        }
    }
    s.systems[idx].on = true;
    (format!("{name} ON"), Some(true))
}

/// What the place says to a craft that wants to jump ([`super::jump`]).
#[derive(Clone, Copy, PartialEq)]
enum JumpWay {
    /// The battle has no jump points, or they do not matter to it.
    Anywhere,
    /// It is in one.
    Here,
    /// It has to reach one first; over a planet, by climbing.
    Elsewhere { up: bool },
}

/// Starts or aborts the hyperdrive countdown. Returns the pilot's message.
fn toggle_hyperspace(s: &mut Ship, rules: &Ruleset, way: JumpWay) -> String {
    if s.hyperspace.take().is_some() {
        return "HYPERJUMP ABORTED".into();
    }
    if s.system(SystemKind::Hyperdrive).is_none() {
        return "NO HYPERDRIVE".into();
    }
    let eff = s.efficiency(SystemKind::Hyperdrive);
    if eff <= 0.0 {
        return "HYPERDRIVE INOPERATIVE".into();
    }
    let time = match (way, &rules.flight.jump_points) {
        (JumpWay::Elsewhere { up: true }, _) => return "TOO LOW TO JUMP: CLIMB".into(),
        (JumpWay::Elsewhere { up: false }, _) => return "NO JUMP POINT HERE".into(),
        (JumpWay::Here, Some(j)) => j.time,
        _ => rules.flight.hyperspace_time,
    };
    // A damaged hyperdrive takes twice as long.
    let time = time / eff;
    s.hyperspace = Some(time);
    format!("HYPERDRIVE ACTIVATED: JUMP IN {time:.0} S")
}

/// The energy part of [`recharge`]: the pool gains its beam-level rate — not while the
/// afterburner burns, unless `power.recharge_while_burning` (the original, D-11).
pub fn recharge_energy(ship: &mut Ship, class: &ShipClass, p: &PowerRules, dt: f32) {
    let level = |table: &[f32], l: u8| table.get(l as usize).copied().unwrap_or(0.0);
    if !ship.afterburning || p.recharge_while_burning {
        let rate = class.energy_recharge * level(&p.beam_recharge, ship.power.beam);
        ship.energy = (ship.energy + rate * dt).min(class.energy);
    }
}

/// Regenerates the energy pool and the shields for one tick, honouring the power
/// settings, the shield generator's condition and the shield balance
/// (`power.balance`: shift moves capacity, share moves the recharge).
pub fn recharge(ship: &mut Ship, class: &ShipClass, p: &PowerRules, dt: f32) {
    let level = |table: &[f32], l: u8| table.get(l as usize).copied().unwrap_or(0.0);
    recharge_energy(ship, class, p, dt);
    // A station's single pool has its own fixed rate (no power levels, no facings).
    if let Some(pool) = class.shield_pool {
        super::stations::recharge(ship, pool, dt);
        return;
    }
    if ship.shield_max <= 0.0 {
        return;
    }
    let eff = ship.efficiency(SystemKind::Shields);
    // A ship hit a moment ago gets nothing back yet (`shield_delay`).
    let held = ship.shield_hold > 0.0;
    ship.shield_hold = (ship.shield_hold - dt).max(0.0);
    let mut rate = if held { 0.0 } else { class.shield_recharge * level(&p.shield_recharge, ship.power.shield) * eff };
    // Shields fed from the energy pool (`power.shield_energy`) gain no more than it pays for.
    let before = ship.shield_fore + ship.shield_aft;
    if p.shield_energy > 0.0 {
        rate = rate.min(ship.energy.max(0.0) / (p.shield_energy * dt));
    }
    fill_banks(ship, class, p, rate, eff, dt);
    let gained = (ship.shield_fore + ship.shield_aft - before).max(0.0);
    ship.energy = (ship.energy - gained * p.shield_energy).max(0.0);
}

/// Spreads `rate` shield points a second over the two banks, as the shield balance says.
fn fill_banks(ship: &mut Ship, class: &ShipClass, p: &PowerRules, rate: f32, eff: f32, dt: f32) {
    if p.balance == BalanceMode::Share {
        share_recharge(ship, rate * dt);
        return;
    }
    let (cap_f, cap_a) = shield_caps(ship.shield_max, ship.power.balance, p.balance_shift);
    // Shield points above a facing's capacity flow to the other facing, as fast as the
    // generator can move them; any that do not fit are lost.
    let transfer = class.shield_recharge.max(1.0) * 2.0 * eff * dt;
    if ship.shield_fore > cap_f {
        let m = (ship.shield_fore - cap_f).min(transfer);
        ship.shield_fore -= m;
        ship.shield_aft = (ship.shield_aft + m).min(cap_a.max(ship.shield_aft));
    }
    if ship.shield_aft > cap_a {
        let m = (ship.shield_aft - cap_a).min(transfer);
        ship.shield_aft -= m;
        ship.shield_fore = (ship.shield_fore + m).min(cap_f.max(ship.shield_fore));
    }
    if ship.shield_fore < cap_f {
        ship.shield_fore = (ship.shield_fore + rate * dt).min(cap_f);
    }
    if ship.shield_aft < cap_a {
        ship.shield_aft = (ship.shield_aft + rate * dt).min(cap_a);
    }
}

/// `power.balance: share` (the original): the generator makes `gain` points, and the
/// balance decides where they go. Forward fills the fore bank first and sends the
/// overflow aft; aft the reverse; equal gives each half, and a full bank's half goes to
/// the other. Both banks hold at most `shield_max`.
pub fn share_recharge(ship: &mut Ship, gain: f32) {
    let max = ship.shield_max;
    // Adds up to `amount` to one bank and returns what did not fit.
    let fill = |bank: &mut f32, amount: f32| -> f32 {
        let room = (max - *bank).max(0.0);
        let put = amount.min(room);
        *bank += put;
        amount - put
    };
    match ship.power.balance {
        ShieldBalance::Forward => {
            let left = fill(&mut ship.shield_fore, gain);
            fill(&mut ship.shield_aft, left);
        }
        ShieldBalance::Aft => {
            let left = fill(&mut ship.shield_aft, gain);
            fill(&mut ship.shield_fore, left);
        }
        ShieldBalance::Equal => {
            let left = fill(&mut ship.shield_fore, gain * 0.5) + fill(&mut ship.shield_aft, gain * 0.5);
            let left = fill(&mut ship.shield_fore, left);
            fill(&mut ship.shield_aft, left);
        }
    }
}

/// Repairs for one tick. Returns `(system index, condition before, after)` when a
/// repaired system's condition changed.
///
/// With `damage.repair_order` the original's rule applies ([`repair_in_order`]);
/// otherwise the engine's own: one system at a time, the worst first, never the hull.
pub fn repair(ship: &mut Ship, class: &ShipClass, rules: &Ruleset, dt: f32) -> Option<(usize, Condition, Condition)> {
    if let Some(order) = &rules.damage.repair_order {
        return repair_in_order(ship, class, rules, order, dt);
    }
    let needs = |s: &super::SystemState| !s.destroyed && s.hp < s.max;
    // Keep working on the current job; otherwise take the worst-off system (first in
    // fitting order on a tie).
    let idx = ship.repairing.filter(|&i| ship.systems.get(i).is_some_and(needs)).or_else(|| {
        ship.systems
            .iter()
            .enumerate()
            .filter(|(_, s)| needs(s))
            .max_by(|(ia, a), (ib, b)| a.condition().cmp(&b.condition()).then(ib.cmp(ia)))
            .map(|(i, _)| i)
    });
    ship.repairing = idx;
    let Some(i) = idx else {
        // Nothing left to repair: a Tachyon hit's slowdown wears off.
        ship.repair_slow = 1.0;
        return None;
    };
    let dc = damage_control_factor(ship, rules, Some(i));
    let slow = ship.repair_slow.max(1.0);
    let s = &mut ship.systems[i];
    let before = s.condition();
    let faster = rules.damage.mending(rules.system(s.id).hit_points, class.hull);
    s.set_hp(s.hp + class.repair_rate * faster * dc * dt / slow);
    let after = s.condition();
    (before != after).then_some((i, before, after))
}

/// The damage control computer's speed-up: its `repair_rate` multiplier, scaled by its
/// own efficiency; 1 without one, or while it is the system being repaired (`skip`).
fn damage_control_factor(ship: &Ship, rules: &Ruleset, skip: Option<usize>) -> f32 {
    ship.system(SystemKind::DamageControl)
        .filter(|(di, _)| Some(*di) != skip)
        .map(|(_, d)| 1.0 + (rules.system(d.id).repair_rate - 1.0).max(0.0) * d.efficiency())
        .unwrap_or(1.0)
}

/// The original's repair (`0x458534`, flight README §4.3, verified): the whole repair rate
/// goes to the **first** item in `order` that needs it — hull included. A system or mount
/// at 0 hit points is never repaired. A disabled ship repairs its hull first.
///
/// The original adds its 2 points once a second; adding `rate × dt` every tick gives the
/// same total.
pub fn repair_in_order(
    ship: &mut Ship,
    class: &ShipClass,
    rules: &Ruleset,
    order: &[RepairItem],
    dt: f32,
) -> Option<(usize, Condition, Condition)> {
    // Only systems still standing and short of their maximum can be worked on.
    let needs = |s: &super::SystemState| !s.destroyed && s.hp > 0.0 && s.hp < s.max;
    // `Others` covers the systems whose kind the order does not name.
    let named = |k: SystemKind| order.contains(&RepairItem::System(k));
    // A disabled ship (rt flag 0x8 in the original) takes a branch that repairs the hull
    // first; the rest keeps its order. `chain` puts that one item in front without
    // building a new list.
    // (Where the crew mends hulls at all.)
    let hull_first = ship.disabled && order.contains(&RepairItem::Hull);
    let first = hull_first.then_some(RepairItem::Hull);
    let items = first.into_iter().chain(order.iter().copied().filter(|i| !(hull_first && *i == RepairItem::Hull)));
    let mut job = None;
    for item in items {
        let found = match item {
            RepairItem::Hull => (!class.kind.is_static() && ship.hull < class.hull).then_some(Job::Hull),
            RepairItem::System(k) => ship.systems.iter().position(|s| s.kind == k && needs(s)).map(Job::System),
            RepairItem::Others => ship.systems.iter().position(|s| !named(s.kind) && needs(s)).map(Job::System),
            RepairItem::Beams => {
                let max = |k: usize| rules.damage.part_points(rules.beam(class.beams[k]).hit_points, class.hull);
                (0..ship.beam_hp.len()).find(|&k| ship.beam_hp[k] > 0.0 && ship.beam_hp[k] < max(k)).map(Job::Beam)
            }
            RepairItem::Launchers => {
                let points = |k: usize| rules.missile(ship.missiles[k].0).launcher_hit_points;
                let max = |k: usize| rules.damage.part_points(points(k), class.hull);
                (0..ship.rack_hp.len()).find(|&k| ship.rack_hp[k] > 0.0 && ship.rack_hp[k] < max(k)).map(Job::Rack)
            }
        };
        if found.is_some() {
            job = found;
            break;
        }
    }
    let skip = match job {
        Some(Job::System(i)) => Some(i),
        _ => None,
    };
    let amount = class.repair_rate * damage_control_factor(ship, rules, skip) * dt / ship.repair_slow.max(1.0);
    ship.repairing = skip;
    let Some(job) = job else {
        // Nothing left to repair: a Tachyon hit's slowdown wears off (the original clears
        // its flag then).
        ship.repair_slow = 1.0;
        return None;
    };
    match job {
        Job::Hull => ship.hull = (ship.hull + amount).min(class.hull),
        Job::Beam(k) => {
            let points = rules.beam(class.beams[k]).hit_points;
            let mended = ship.beam_hp[k] + amount * rules.damage.mending(points, class.hull);
            ship.beam_hp[k] = mended.min(rules.damage.part_points(points, class.hull));
        }
        Job::Rack(k) => {
            let points = rules.missile(ship.missiles[k].0).launcher_hit_points;
            let mended = ship.rack_hp[k] + amount * rules.damage.mending(points, class.hull);
            ship.rack_hp[k] = mended.min(rules.damage.part_points(points, class.hull));
        }
        Job::System(i) => {
            let s = &mut ship.systems[i];
            let before = s.condition();
            s.set_hp(s.hp + amount * rules.damage.mending(rules.system(s.id).hit_points, class.hull));
            let after = s.condition();
            return (before != after).then_some((i, before, after));
        }
    }
    None
}

/// What [`repair_in_order`] works on this tick.
#[derive(Debug, Clone, Copy)]
enum Job {
    Hull,
    System(usize),
    Beam(usize),
    Rack(usize),
}

/// Deals `amount` of system damage to `id` (the caller has already taken
/// `damage.system_share` of the hit): with `damage.system_table`, by the original's
/// weighted rolls ([`damage_by_table`]); otherwise to one random fitted system.
pub fn damage_system(w: &mut World, id: ShipId, amount: f32) {
    if amount <= 0.0 {
        return;
    }
    // `Arc` clone: a pointer copy, so the table can be read while `w` is changed.
    let rules = w.rules.clone();
    if let Some(table) = &rules.damage.system_table {
        damage_by_table(w, id, amount, table);
        return;
    }
    w.events.push(SimEvent::SystemsStruck { ship: id });
    let Some(ship) = w.get(id) else { return };
    let candidates: Vec<usize> = (0..ship.systems.len()).filter(|&i| !ship.systems[i].destroyed).collect();
    if candidates.is_empty() {
        return;
    }
    let pick = candidates[((w.random() * candidates.len() as f32) as usize).min(candidates.len() - 1)];
    strike_system(w, id, pick, amount);
}

/// The original's system damage (`0x44ddee`, flight README §4.1, verified): up to
/// `tries` rolls on the weighted table. A roll whose system is missing or already at 0
/// uses up its try. When the damage is more than the system has left, the system goes
/// to 0 (or to its `min_hit_points`) and, for a `carry` entry, the rest goes on to the
/// next try; otherwise the rest is lost.
pub fn damage_by_table(w: &mut World, id: ShipId, amount: f32, table: &crate::content::equipment::SystemTable) {
    w.events.push(SimEvent::SystemsStruck { ship: id });
    let mut left = amount;
    for _ in 0..table.tries {
        if left <= 0.0 {
            break;
        }
        // Pick an entry: walk the cumulative chances; past the end strikes nothing.
        let roll = w.random();
        let mut acc = 0.0;
        let entry = table.rolls.iter().find(|r| {
            acc += r.chance;
            roll < acc
        });
        let Some(entry) = entry.copied() else {
            left = 0.0;
            continue;
        };
        let Some(ship) = w.get(id) else { return };
        // A uniform pick among `n` things, from the world's seeded generator.
        let pick = |w: &mut World, n: usize| ((w.random() * n as f32) as usize).min(n.saturating_sub(1));
        match entry.hit {
            // Nothing: the damage is lost, or with `carry` the try is simply used up
            // (the Tachyon table's empty rolls).
            SystemHit::None if !entry.carry => left = 0.0,
            SystemHit::None => {}
            SystemHit::System(kind) => {
                let Some((i, sys)) = ship.system(kind) else { continue };
                if sys.destroyed || sys.hp <= 0.0 {
                    continue;
                }
                let had = sys.hp;
                strike_system(w, id, i, left);
                left = if entry.carry { (left - had).max(0.0) } else { 0.0 };
            }
            SystemHit::Special => {
                let specials = ship.systems.iter().filter(|s| is_special(s.kind)).count();
                if specials == 0 {
                    continue;
                }
                let n = pick(w, specials);
                let Some(ship) = w.get(id) else { return };
                let i = (0..ship.systems.len()).filter(|&i| is_special(ship.systems[i].kind)).nth(n).unwrap_or(0);
                let sys = ship.systems[i];
                if sys.destroyed || sys.hp <= 0.0 {
                    continue;
                }
                strike_system(w, id, i, left);
                left = if entry.carry { (left - sys.hp).max(0.0) } else { 0.0 };
            }
            SystemHit::Beams | SystemHit::Launchers => {
                let beams = entry.hit == SystemHit::Beams;
                let n = if beams { ship.beam_hp.len() } else { ship.rack_hp.len() };
                if n == 0 {
                    continue;
                }
                let k = pick(w, n);
                let Some(ship) = w.get_mut(id) else { return };
                let hp = if beams { &mut ship.beam_hp[k] } else { &mut ship.rack_hp[k] };
                let had = *hp;
                // A mount with no hit points (a class whose weapon gives none, or one
                // already at 0) cannot be struck: the try is used up.
                if had <= 0.0 {
                    continue;
                }
                *hp = (had - left).max(0.0);
                if *hp <= 0.0 {
                    let text = if beams { "BEAM MOUNT DESTROYED" } else { "LAUNCHER DESTROYED" };
                    if !beams {
                        // A destroyed launcher loses its rounds (the original clears +0x50).
                        ship.missiles[k].1 = 0;
                    }
                    w.events.push(SimEvent::Message { ship: id, text: text.into() });
                }
                left = if entry.carry { (left - had).max(0.0) } else { 0.0 };
            }
        }
    }
}

/// The original's "special systems": everything but the five core systems.
fn is_special(kind: SystemKind) -> bool {
    !matches!(
        kind,
        SystemKind::Engines
            | SystemKind::Manoeuvring
            | SystemKind::Sensors
            | SystemKind::Shields
            | SystemKind::Hyperdrive
    )
}

/// Takes `amount` off system `pick` of ship `id` (never below its `min_hit_points`),
/// destroys it past `damage.destroy_below` (at 0 when that is 0), switches it off when it
/// stops working, and reports a change of condition.
pub(super) fn strike_system(w: &mut World, id: ShipId, pick: usize, amount: f32) {
    let (destroy_below, rays_destroy) = (w.rules.damage.destroy_below, w.rules.damage.rays_destroy);
    let Some(ship) = w.get_mut(id) else { return };
    let spared = ship.ray_struck && !rays_destroy;
    let s = &mut ship.systems[pick];
    let before = s.condition();
    // A ray that only stops things leaves a last hundredth, which can be repaired.
    let floor = if spared { (s.max * 0.01).min(s.hp) } else { f32::NEG_INFINITY };
    s.set_hp((s.hp - amount).max(floor));
    // `destroy_below: 0` makes 0 hit points final (the original never repairs a system
    // at 0); a floored system (`min_hit_points`) never gets there.
    if s.hp < -destroy_below * s.max || (destroy_below <= 0.0 && s.hp <= 0.0) {
        s.destroyed = true;
    }
    let after = s.condition();
    if s.efficiency() <= 0.0 {
        // A knocked-out system switches off.
        s.on = false;
        match s.kind {
            SystemKind::Tractor => ship.towing = None,
            SystemKind::Hyperdrive if ship.hyperspace.take().is_some() => {
                w.events.push(SimEvent::Message { ship: id, text: "HYPERJUMP ABORTED: HYPERDRIVE DAMAGED".into() })
            }
            _ => {}
        }
    }
    if before != after {
        w.events.push(SimEvent::SystemChanged { ship: id, system: pick, condition: after, repaired: false });
    }
}

/// Whether a ship is disabled: engines and manoeuvring both out (the engine's rule), or
/// its engines below their `disables_below` share or destroyed (the original's engine
/// failure below 15 %, flight README §11, verified).
pub fn is_disabled(s: &Ship, rules: &Ruleset) -> bool {
    let both_out = s.efficiency(SystemKind::Engines) <= 0.0 && s.efficiency(SystemKind::Manoeuvring) <= 0.0;
    let engine_failed = s.system(SystemKind::Engines).is_some_and(|(_, e)| {
        let below = rules.system(e.id).disables_below;
        below > 0.0 && (e.destroyed || e.hp < below * e.max)
    });
    // A pilot out cold or dead (`damage.pilot_injury`) flies nothing either.
    let pilot_out = s.pilot_health.is_some_and(|h| h <= 0.0);
    // What has to hold out until its time (`holds_out:`) is not stopped by shots either.
    let shot_out = (both_out || engine_failed) && s.hull_floor <= 0.0;
    shot_out || pilot_out || s.yielded || s.unpowered || s.burnt_out
}

/// Runs one tick of the systems (see the module docs).
pub fn step(w: &mut World, dt: f32) {
    let rules = w.rules.clone();
    // 1. Recharge, repair and the disabled check, ship by ship.
    for i in 0..w.ships.len() {
        if !w.ships[i].alive {
            continue;
        }
        let id = w.id_of(i);
        let class = rules.ship(w.ships[i].class);
        let s = &mut w.ships[i];
        // A cloak with a `drain` (the original: 50 a second) costs energy instead of the
        // shields recharging, and drops when the energy is gone.
        let drain = s.system(SystemKind::Cloak).filter(|(_, c)| c.on).map_or(0.0, |(_, c)| rules.system(c.id).drain);
        if drain > 0.0 {
            recharge_energy(s, class, &rules.power, dt);
            s.energy = (s.energy - drain * dt).max(0.0);
            if s.energy <= 0.0 {
                if let Some((k, _)) = s.system(SystemKind::Cloak) {
                    s.systems[k].on = false;
                }
                w.events.push(SimEvent::Message { ship: id, text: "CLOAK DROPPED".into() });
                w.events.push(SimEvent::Switched { ship: id, kind: SystemKind::Cloak, on: false });
            }
        } else {
            recharge(s, class, &rules.power, dt);
        }
        let s = &mut w.ships[i];
        // The disabled check comes before repair: the original disables a ship at the
        // moment of the engine hit, so its next repair already puts the hull first.
        let disabled = is_disabled(s, &rules);
        if disabled && !s.disabled {
            if let Some(rule) = &rules.flight.disabled {
                let flown = matches!(s.pilot, super::Pilot::Ai(_));
                s.wanted_whole = flown;
                // (A factor of 0 means never, and endless minus a tick is still endless.)
                let factor = if class.recovery > 0.0 && !s.stays_disabled { class.recovery } else { f32::INFINITY };
                if let Some([lo, hi]) = rule.recovers.filter(|_| flown) {
                    let wait = lo + (hi - lo) * w.random();
                    w.ships[i].recovers_in = Some(wait.max(0.1) * factor);
                }
            }
            let s = &mut w.ships[i];
            s.times_disabled += 1;
            w.events.push(SimEvent::Disabled { ship: id });
            // The original's engine-off routine (`0x44d874`): the afterburner stops and
            // the cloak drops (thrust follows `Ship::disabled` in `flight`).
            s.afterburning = false;
            if let Some((k, _)) = s.system(SystemKind::Cloak).filter(|(_, c)| c.on) {
                s.systems[k].on = false;
                w.events.push(SimEvent::Switched { ship: id, kind: SystemKind::Cloak, on: false });
            }
        }
        let s = &mut w.ships[i];
        if !disabled {
            s.broken_down = false;
        } else if !s.disabled {
            // A pilot who is out, or has given up, is no engine trouble.
            let engines = !s.yielded && !s.unpowered && !s.burnt_out && s.pilot_health.is_none_or(|h| h > 0.0);
            s.broken_down = rules.flight.breakdown.is_some() && engines && !s.ray_struck;
        }
        s.disabled = disabled;
        // Some leave nothing to be taken (`self_destruct`).
        // (`self_destruct_after`: only after that many times, and never what the mission wants.)
        let enough = class.self_destruct_after > 0 && s.times_disabled >= class.self_destruct_after;
        let flown = matches!(s.pilot, super::Pilot::Ai(_));
        if disabled && (class.self_destruct || (enough && flown && !s.stays_disabled && !s.yielded)) {
            super::combat::blow_up(w, id);
            continue;
        }
        // Its crew works on the engines and on nothing else (`flight.disabled.recovers`).
        if disabled && s.recovers_in.is_some() {
            recover(w, id, &rules, dt);
            continue;
        }
        if let Some((sys, _, after)) = repair(s, class, &rules, dt) {
            w.events.push(SimEvent::SystemChanged { ship: id, system: sys, condition: after, repaired: true });
        }
    }
    let caught: Vec<ShipId> = w
        .ships
        .iter()
        .filter(|s| s.alive && matches!(&s.pilot, super::Pilot::Ai(a) if a.fetcher))
        .filter_map(|s| s.towing)
        .collect();
    caught.into_iter().for_each(|m| try_wreck(w, m));
    tractors(w, dt);
    countermeasures(w, dt);
    hyperdrives(w, dt);
}

/// One tick of the wait until disabled ship `id` has its engines back. The clock stands still
/// while somebody has hold of it: a craft in a tractor beam or with a shuttle alongside does
/// not get away.
fn recover(w: &mut World, id: ShipId, rules: &Ruleset, dt: f32) {
    let held = w.ships.iter().any(|o| {
        let alongside = matches!(&o.pilot, super::Pilot::Ai(a) if a.docking == Some(id) && a.alongside > 0.0);
        o.alive && (o.towing == Some(id) || alongside)
    });
    let Some(s) = w.get_mut(id) else { return };
    let helpless = s.yielded || s.unpowered || s.burnt_out || s.pilot_health.is_some_and(|h| h <= 0.0);
    if held || helpless {
        return;
    }
    let left = s.recovers_in.unwrap_or(0.0) - dt;
    s.recovers_in = Some(left);
    if left > 0.0 {
        return;
    }
    let share = rules.flight.disabled.as_ref().map_or(1.0, |d| d.recovers_to);
    restart(s, share);
    s.repair_slow = 1.0;
    let most = rules.flight.disabled.as_ref().map_or(0, |d| d.flees_after);
    // Wingmen stay with their leader, and big ships do not run from a fight.
    let free = matches!(&s.pilot, super::Pilot::Ai(a) if a.behaviour == super::ai::Behaviour::Enemy);
    let small = rules.ship(s.class).kind != crate::content::rules::ShipKind::Capital;
    s.fleeing = most > 0 && s.times_disabled >= most && free && small && !s.stands;
    w.events.push(SimEvent::Recovered { ship: id });
}

/// Somebody pulls at `id` to bring it home: with its engines shot to pieces it may blow up
/// (`flight.breakdown.explodes`). Once it has held, it holds.
pub fn try_wreck(w: &mut World, id: ShipId) {
    let chance = w.rules.flight.breakdown.as_ref().map_or(0.0, |b| b.explodes);
    let Some(s) = w.get_mut(id).filter(|s| s.broken_down && !s.tow_tried && !s.stays_disabled) else { return };
    s.tow_tried = true;
    if chance > 0.0 && w.random() < chance {
        // (Nobody's kill.)
        let before = w.striker.take();
        super::combat::blow_up(w, id);
        w.striker = before;
    }
}

/// Gives a craft that was stopped the use of what moves it again, up to `share` of its hit points.
pub fn restart(s: &mut Ship, share: f32) {
    for sys in &mut s.systems {
        if matches!(sys.kind, SystemKind::Engines | SystemKind::Manoeuvring) {
            sys.destroyed = false;
            sys.offline = false;
            sys.set_hp(sys.hp.max(sys.max * share));
        }
    }
    s.recovers_in = None;
}

/// What a tractor beam does this tick.
enum Tow {
    /// Drag ship `.0` towards velocity `.1`, changing it by at most `.2` m/s².
    Pull(ShipId, glam::Vec3, f32),
    /// The beam of ship `.0` lost its hold and switches off.
    Release(ShipId),
}

/// Whether `side` has enough tractor beams on ship `load` to drag it away
/// ([`Ship::tugs_needed`]).
pub fn enough_tugs(w: &World, load: ShipId, side: crate::content::rules::FactionId) -> bool {
    let need = w.get(load).map_or(0, |s| s.tugs_needed);
    let pulls = w.ships.iter().filter(|s| s.alive && s.faction == side && s.towing == Some(load)).count();
    pulls > 0 && pulls as u32 >= need
}

/// Holds and drags every tractored ship; releases beams whose target has gone or
/// slipped out of range. Decisions are collected first and applied afterwards (the
/// two-phase pattern of `ai::think`), because a pull changes *another* ship.
fn tractors(w: &mut World, dt: f32) {
    let mut tows = Vec::new();
    for i in 0..w.ships.len() {
        let s = &w.ships[i];
        let Some((_, sys)) = s.system(SystemKind::Tractor).filter(|(_, t)| t.on && s.alive) else { continue };
        let def = w.rules.system(sys.id);
        let eff = sys.efficiency();
        match s.towing.and_then(|t| w.get(t).map(|o| (t, o))) {
            Some((t, o)) if o.position.distance(s.position) <= def.range * 1.5 && eff > 0.0 => {
                // Hold the target on its current bearing, inside the beam's range and
                // clear of both hulls.
                let radii = w.shapes[s.class.0 as usize].radius + w.shapes[o.class.0 as usize].radius;
                let to = o.position - s.position;
                let dist = to.length().clamp(radii * 1.2, (def.range * 0.6).max(radii * 1.2));
                let hold = s.position + to.normalize_or(-s.forward()) * dist;
                tows.push(Tow::Pull(t, s.velocity + (hold - o.position) * 0.8, def.strength * eff));
            }
            _ => tows.push(Tow::Release(w.id_of(i))),
        }
    }
    for tow in tows {
        match tow {
            Tow::Pull(t, wanted, pull) => {
                if let Some(o) = w.get_mut(t) {
                    // A towable module (a cargo container) is torn off its hub.
                    let torn = o.mount.take().is_some();
                    o.velocity = approach_vec(o.velocity, wanted, pull * dt);
                    if o.adrift {
                        // The beam steadies it, too.
                        o.angular_velocity *= (1.0 - 2.0 * dt).max(0.0);
                    }
                    if torn {
                        w.events.push(SimEvent::Message { ship: t, text: "CARGO CONTAINER TORN AWAY".into() });
                    }
                }
            }
            Tow::Release(captor) => {
                if let Some(s) = w.get_mut(captor) {
                    s.towing = None;
                    if let Some((k, _)) = s.system(SystemKind::Tractor) {
                        s.systems[k].on = false;
                    }
                }
                w.events.push(SimEvent::Message { ship: captor, text: "TRACTOR BEAM RELEASED".into() });
                w.events.push(SimEvent::Switched { ship: captor, kind: SystemKind::Tractor, on: false });
            }
        }
    }
}

/// True if `observer` can see `other` on its sensors: cloaked ships of other factions
/// are hidden beyond their cloak's range.
pub fn detectable(w: &World, observer: &Ship, other: &Ship) -> bool {
    if observer.faction == other.faction {
        return true;
    }
    match other.system(SystemKind::Cloak) {
        Some((_, c)) if c.on => observer.position.distance(other.position) <= w.rules.system(c.id).range,
        _ => true,
    }
}

/// Whether `ship` is inside the jamming field of a live probe hostile to it.
pub fn jammed(w: &World, ship: &Ship) -> bool {
    w.ships.iter().any(|p| {
        p.alive
            && w.rules.hostile(p.faction, ship.faction)
            && w.rules
                .ship(p.class)
                .probe
                .is_some_and(|d| d.jamming > 0.0 && p.position.distance(ship.position) <= d.jamming)
    })
}

/// Whether `other` shows on `observer`'s radar: detectable (not hidden by a cloak), and
/// within radar range — halved while jammed — or within the sensor range of one of the
/// observer's side's probes. Stations and mines (objects that never move) always show.
pub fn on_radar(w: &World, observer: &Ship, other: &Ship) -> bool {
    if !detectable(w, observer, other) {
        return false;
    }
    if w.rules.ship(other.class).max_speed <= 0.0 && !other.scenery {
        return true;
    }
    // Jamming halves the range; an ion storm cuts it to its sensors factor.
    let range =
        w.rules.flight.radar_range * if jammed(w, observer) { 0.5 } else { 1.0 } * w.hazards.ion_storm.unwrap_or(1.0);
    if observer.position.distance(other.position) <= range {
        return true;
    }
    w.ships.iter().any(|p| {
        p.alive
            && p.faction == observer.faction
            && w.rules.ship(p.class).probe.is_some_and(|d| p.position.distance(other.position) <= d.sensors)
    })
}

/// Cloaks hide their ships from sensors and shake off missiles; ECM confuses missiles.
fn countermeasures(w: &mut World, dt: f32) {
    // Sensors lose cloaked targets.
    for i in 0..w.ships.len() {
        let lost = match w.ships[i].target.and_then(|t| w.get(t)) {
            Some(t) => w.ships[i].alive && !detectable(w, &w.ships[i], t),
            None => false,
        };
        if lost {
            let id = w.id_of(i);
            let s = &mut w.ships[i];
            s.target = None;
            s.lock = Default::default();
            w.events.push(SimEvent::Message { ship: id, text: "TARGET LOST".into() });
        }
    }
    // Systems with `every` roll at intervals instead: ECM throws every missile near it off
    // its target, whoever fired it and whatever it chases; a cloak shakes off those chasing it.
    let level = w.rules.difficulty as f32;
    let player_side = w.ships.iter().find(|s| s.is_player()).map(|s| s.faction);
    let due = |clock: f64, every: f32| {
        every > 0.0 && (clock / every as f64).floor() > ((clock - dt as f64) / every as f64).floor()
    };
    for m in 0..w.missiles.len() {
        let Some(target) = w.missiles[m].target else { continue };
        let side = usize::from(Some(w.missiles[m].faction) != player_side);
        let mut lost = false;
        for i in 0..w.ships.len() {
            if !w.ships[i].alive {
                continue;
            }
            let near = w.ships[i].position.distance(w.missiles[m].position);
            let chased = w.id_of(i) == target;
            for k in 0..w.ships[i].systems.len() {
                let (on, kind, id, eff) = {
                    let st = &w.ships[i].systems[k];
                    (st.on, st.kind, st.id, st.efficiency())
                };
                let def = w.rules.system(id);
                let rolls = on
                    && match kind {
                        SystemKind::Ecm => near < def.range && due(w.time, def.every),
                        // Each missile keeps its own time, so a salvo does not roll as one.
                        SystemKind::Cloak => chased && due(w.missiles[m].age as f64, def.every),
                        _ => false,
                    };
                if rolls {
                    let chance = (def.strength + def.strength_per_level[side] * level) / 100.0 * eff;
                    lost |= w.random() < chance;
                }
            }
        }
        if lost {
            w.missiles[m].target = None;
        }
    }
    // Otherwise a missile homing on a cloaked or jamming ship may lose it at any moment.
    for m in 0..w.missiles.len() {
        let Some(t) = w.missiles[m].target.and_then(|t| w.get(t)) else { continue };
        let dist = t.position.distance(w.missiles[m].position);
        let mut chance = 0.0;
        for st in t.systems.iter().filter(|s| s.on) {
            let def = w.rules.system(st.id);
            let eff = st.efficiency();
            if def.every > 0.0 {
                continue;
            }
            chance += match st.kind {
                SystemKind::Ecm if dist <= def.range => def.strength / 100.0 * eff,
                SystemKind::Cloak => def.strength / 100.0 * eff,
                _ => 0.0,
            };
        }
        if chance > 0.0 && w.random() < chance * dt {
            w.missiles[m].target = None;
        }
    }
}

/// Counts down hyperdrives and removes ships that jump, with any captured prize.
fn hyperdrives(w: &mut World, dt: f32) {
    for i in 0..w.ships.len() {
        let id = w.id_of(i);
        let s = &mut w.ships[i];
        let Some(left) = s.hyperspace.filter(|_| s.alive) else { continue };
        if s.efficiency(SystemKind::Hyperdrive) <= 0.0 {
            s.hyperspace = None;
            w.events.push(SimEvent::Message { ship: id, text: "HYPERJUMP ABORTED: HYPERDRIVE DAMAGED".into() });
            continue;
        }
        let stay = w.rules.flight.jump_points.as_ref().is_none_or(|j| j.stay);
        if stay && !w.may_jump(id) {
            w.ships[i].hyperspace = None;
            w.events.push(SimEvent::Message { ship: id, text: "HYPERJUMP ABORTED: LEFT THE JUMP POINT".into() });
            continue;
        }
        let s = &mut w.ships[i];
        let left = left - dt;
        if left > 0.0 {
            // Announce whole seconds as they pass.
            if left.ceil() < (left + dt).ceil() && left.ceil() <= 5.0 {
                w.events.push(SimEvent::Message { ship: id, text: format!("JUMP IN {:.0}", left.ceil()) });
            }
            s.hyperspace = Some(left);
            continue;
        }
        // The mission has another use for this ship's jump (`World::jump_held`).
        if w.jump_held == Some(id) {
            w.ships[i].hyperspace = None;
            w.events.push(SimEvent::JumpHeld { ship: id });
            continue;
        }
        // Jump: a disabled, capturable ship in the tractor beam - or anything towable (a
        // cargo container) - comes along as a prize.
        let prize = s.towing.filter(|t| {
            w.get(*t).is_some_and(|p| {
                let c = w.rules.ship(p.class);
                // (A ship that takes several tugs comes along only when there are enough.)
                match p.tugs_needed {
                    0 => (p.disabled && c.capturable) || c.towable,
                    _ => p.disabled && enough_tugs(w, *t, w.ships[i].faction),
                }
            })
        });
        depart(w, id);
        if let Some(p) = prize {
            depart(w, p);
            w.events.push(SimEvent::Captured { captor: id, prize: p });
        }
    }
}

/// [`depart`], for tests elsewhere in the crate.
#[cfg(test)]
pub(crate) fn depart_for_test(w: &mut World, id: ShipId) {
    depart(w, id);
}

/// Takes a ship out of the battle by hyperspace.
pub(crate) fn depart(w: &mut World, id: ShipId) {
    let Some(s) = w.get_mut(id) else { return };
    s.alive = false;
    s.departed = true;
    // (`take` empties the countdown and says whether there was one.)
    let jumped = s.hyperspace.take().is_some();
    let position = s.position;
    w.events.push(SimEvent::Departed { ship: id, position, jumped });
    super::combat::forget_ship(w, id);
    // Its modules (a supply ship's cargo pods, a station's turrets) go with it.
    let modules: Vec<ShipId> = (0..w.ships.len())
        .filter(|&i| w.ships[i].alive && w.ships[i].mount.is_some_and(|(h, _, _)| h == id))
        .map(|i| w.id_of(i))
        .collect();
    for m in modules {
        depart(w, m);
    }
    // And so does whoever is docked with it: a shuttle on its back is taken along.
    let guest = |s: &super::Ship| s.alive && s.hold.is_some_and(|h| h.by == id && !h.leaving);
    let guests: Vec<ShipId> = (0..w.ships.len()).filter(|&i| guest(&w.ships[i])).map(|i| w.id_of(i)).collect();
    for g in guests {
        depart(w, g);
    }
}

#[cfg(test)]
mod tests;
