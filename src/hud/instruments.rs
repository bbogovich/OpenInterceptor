//! # What the instruments read
//!
//! The pure half of the dials, the speedometer, the shield display, the top bar, the
//! missile-lock ring and the target screen: numbers, picture indices and words worked out
//! from the world. [`super::draw`] only paints them, so everything here is unit-tested
//! without a window.

use super::Lamp;
use crate::content::equipment::{ArmorMode, SystemKind};
use crate::content::rules::{GaugeValue, Relation, Ruleset};
use crate::sim::{LinkMode, Pilot, Ship, ShipId, World};

/// `value / max` held to 0..1; 0 when there is no maximum (nothing fitted).
fn share(value: f32, max: f32) -> f32 {
    if max > 0.0 {
        (value / max).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The readings (0..1) of the four dials `gauge1`–`gauge4`.
pub fn gauge_values(rules: &Ruleset, ship: &Ship, meanings: [GaugeValue; 4]) -> [f32; 4] {
    meanings.map(|m| gauge_value(rules, ship, m))
}

fn gauge_value(rules: &Ruleset, ship: &Ship, meaning: GaugeValue) -> f32 {
    let c = rules.ship(ship.class);
    let top_level = f32::from(rules.power.levels().saturating_sub(1));
    match meaning {
        GaugeValue::Speed => share(ship.forward_speed().abs(), c.max_speed + rules.flight.afterburner_boost),
        GaugeValue::Energy => share(ship.energy, c.energy),
        GaugeValue::Shields => share(ship.shield_fore + ship.shield_aft, ship.shield_max * 2.0),
        GaugeValue::Hull => share(ship.hull, c.hull),
        GaugeValue::BeamPower => share(f32::from(ship.power.beam), top_level),
        GaugeValue::ShieldPower => share(f32::from(ship.power.shield), top_level),
        // What the two settings leave for special systems, and what those then leave for the
        // engines (the original's manual, p. 93), as shares of the whole power plant.
        GaugeValue::SystemPower => {
            crate::sim::systems::share_left(u32::from(ship.power.beam) + u32::from(ship.power.shield), rules)
        }
        GaugeValue::EnginePower => crate::sim::systems::engine_share(ship, rules),
    }
}

/// The short label of a drawn dial (dials with pictures have none, as in the original).
pub fn gauge_label(meaning: GaugeValue) -> &'static str {
    match meaning {
        GaugeValue::Speed => "SPD",
        GaugeValue::Energy => "NRG",
        GaugeValue::Shields => "SHD",
        GaugeValue::Hull => "HUL",
        GaugeValue::BeamPower => "BMS",
        GaugeValue::ShieldPower => "SHP",
        GaugeValue::SystemPower => "SYS",
        GaugeValue::EnginePower => "ENG",
    }
}

/// Which of `n` pictures shows a reading of `frac` (0 = first, 1 = last).
pub fn level_frame(frac: f32, n: usize) -> usize {
    let last = n.saturating_sub(1);
    (frac.clamp(0.0, 1.0) * last as f32).round() as usize
}

/// Which of `n` speedometer pictures shows the throttle: the middle one is zero, the
/// pictures after it forward, those before it reverse.
pub fn needle_frame(throttle: f32, reverse: bool, n: usize) -> usize {
    let signed = if reverse { -throttle } else { throttle };
    level_frame((signed.clamp(-1.0, 1.0) + 1.0) * 0.5, n)
}

/// The radar sweep's picture at `time` seconds, `rate` pictures a second.
pub fn sweep_frame(time: f64, rate: f32, n: usize) -> usize {
    ((time.max(0.0) * f64::from(rate)) as usize) % n.max(1)
}

/// Which condition picture of `n` shows a part at `frac` of its strength: the first is
/// "gone" and only that; anything left shows at least the second.
pub fn condition_frame(frac: f32, n: usize) -> usize {
    let last = n.saturating_sub(1);
    if frac <= 0.02 {
        0
    } else {
        ((frac.min(1.0) * last as f32).ceil() as usize).min(last)
    }
}

/// The strength (0..1) of the shields, armour and hull, fore and aft, for the display.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Protection {
    pub shields: [f32; 2],
    pub armor: [f32; 2],
    pub hull: f32,
}

/// Reads the ship's protection. With one armour pool both halves show the pool.
pub fn protection(rules: &Ruleset, s: &Ship) -> Protection {
    let aft = match rules.damage.armor {
        ArmorMode::Pool => s.armor,
        ArmorMode::PerSide => s.armor_aft,
    };
    Protection {
        shields: [share(s.shield_fore, s.shield_max), share(s.shield_aft, s.shield_max)],
        armor: [share(s.armor, s.armor_max), share(aft, s.armor_max)],
        hull: share(s.hull, rules.ship(s.class).hull),
    }
}

/// The target screen's lower-left reading and whether it is less than whole: the
/// shields, once they are down the armour, and with neither left the hull ("vitals").
pub fn target_strength(rules: &Ruleset, t: &Ship) -> (String, bool) {
    let p = protection(rules, t);
    let both = |v: [f32; 2]| (v[0] + v[1]) * 0.5;
    let (word, frac) = if both(p.shields) > 0.0 {
        ("SHIELDS", both(p.shields))
    } else if both(p.armor) > 0.0 {
        ("ARMOR", both(p.armor))
    } else {
        ("VITALS", p.hull)
    };
    // Rounded up: something that still holds never reads 0 %.
    (format!("{word}: {:.0}%", (frac * 100.0).ceil()), frac < 1.0)
}

/// What has stopped the target, where the campaign tells (`flight.disabled`, `.breakdown`).
pub fn stopped(rules: &Ruleset, t: &Ship) -> Option<&'static str> {
    let told = rules.flight.disabled.is_some() || rules.flight.breakdown.is_some();
    (told && t.disabled).then(|| super::stopped_word(t))
}

/// `flight.target_facing`: the target's two shield banks, or, once the bank on the side
/// towards `from` is down, what is left of the armour or the hull behind it. A craft can lose
/// one bank and keep the other whole, which a single figure would show as half its shields.
pub fn target_facing(rules: &Ruleset, t: &Ship, from: glam::Vec3) -> (String, bool) {
    let p = protection(rules, t);
    let front = (from - t.position).dot(t.forward()) >= 0.0;
    let side = usize::from(!front);
    let pc = |v: f32| (v * 100.0).ceil();
    if p.shields[side] > 0.0 {
        let hurt = p.shields[0] < 1.0 || p.shields[1] < 1.0;
        return (format!("SHLD F{:.0} A{:.0}", pc(p.shields[0]), pc(p.shields[1])), hurt);
    }
    // (A craft without shields has no bank to lose.)
    let lost = match (t.shield_max > 0.0, front) {
        (false, _) => "",
        (_, true) => "FORE DOWN ",
        (_, false) => "AFT DOWN ",
    };
    let (word, left) = if p.armor[side] > 0.0 { ("ARMOR", p.armor[side]) } else { ("HULL", p.hull) };
    (format!("{lost}{word} {:.0}%", pc(left)), left < 1.0 || t.shield_max > 0.0)
}

/// A distance as the original writes it: "0.80 km".
pub fn kilometres(metres: f32) -> String {
    format!("{:.2} km", metres / 1000.0)
}

/// How many of the ring's `dashes` are lit: the lock's progress round the circle, and the
/// full ring only once locked.
pub fn lit_dashes(progress: f32, lock_time: f32, locked: bool, dashes: u32) -> u32 {
    if locked {
        return dashes;
    }
    if progress <= 0.0 {
        return 0;
    }
    let frac = if lock_time > 0.0 { (progress / lock_time).min(1.0) } else { 1.0 };
    ((frac * dashes as f32) as u32).min(dashes.saturating_sub(1))
}

/// How many of the `max` dots of the charge line show for `energy` of `capacity`: any
/// charge at all shows one.
pub fn charge_dots(energy: f32, capacity: f32, max: usize) -> usize {
    (share(energy, capacity) * max as f32).ceil() as usize
}

/// The link indicator: how many of the ship's guns fire together. Linked guns are the next
/// two, or in the original's way (`flight.link_modes`) every gun of the selected type.
pub fn linked_guns(rules: &Ruleset, s: &Ship) -> usize {
    let beams = &rules.ship(s.class).beams;
    let mounts = beams.len();
    match s.link_mode {
        LinkMode::Linked if rules.flight.link_modes == crate::content::rules::LinkModes::Original => {
            beams.iter().filter(|b| beams.get(s.next_mount) == Some(b)).count()
        }
        LinkMode::Unlinked => mounts.min(1),
        LinkMode::Linked => mounts.min(2),
        LinkMode::Full => mounts,
    }
}

/// Whether gun `k` of the ship fires with the next shot: it works, and with guns that are not
/// linked it is its turn. None does in a disabled craft or while the tractor beam is on.
pub fn gun_fires_next(rules: &Ruleset, s: &Ship, k: usize) -> bool {
    let class = rules.ship(s.class);
    let n = class.beams.len();
    let works = |k: usize| crate::sim::combat::mount_rate(rules, class, s, k) > 0.0;
    if k >= n || s.disabled || s.is_on(SystemKind::Tractor) || !works(k) {
        return false;
    }
    let selected = s.next_mount % n;
    match s.link_mode {
        LinkMode::Full => true,
        LinkMode::Linked if rules.flight.link_modes == crate::content::rules::LinkModes::Original => {
            class.beams[k] == class.beams[selected]
        }
        LinkMode::Linked => (selected..selected + 2).contains(&k),
        // A broken gun is passed over.
        LinkMode::Unlinked => (selected..selected + n).map(|j| j % n).find(|&j| works(j)) == Some(k),
    }
}

/// The active missile and how many are left ("X-Winder Missile: 8").
pub fn missile_label(rules: &Ruleset, s: &Ship) -> Option<String> {
    s.missiles.get(s.selected_rack).map(|(m, n)| format!("{}: {n}", rules.missile(*m).name))
}

/// The active beam weapon's name (the selected mount's).
pub fn beam_label(rules: &Ruleset, s: &Ship) -> Option<String> {
    rules.ship(s.class).beams.get(s.next_mount).map(|b| rules.beam(*b).name.clone())
}

/// The enemy missile-lock light: [`Lamp::Destroyed`] is never used here; `None` = dark,
/// [`Lamp::Damaged`] = an enemy is locking (flashes), [`Lamp::Out`] = locked (steady,
/// also while a missile is homing on the player).
pub fn enemy_lock(world: &World, player: ShipId) -> Option<Lamp> {
    let me = world.get(player)?;
    let homing = world.missiles.iter().any(|m| m.target == Some(player) && !m.decoy && m.lured_by.is_none());
    if homing {
        return Some(Lamp::Out);
    }
    let mut locking = false;
    for s in &world.ships {
        let hostile = world.rules.relation(s.faction, me.faction) == Relation::Hostile;
        if !s.alive || s.target != Some(player) || !hostile {
            continue;
        }
        if s.lock.locked {
            return Some(Lamp::Out);
        }
        // A pilot with its own lock cone (`lock_cone`) times its lock itself.
        let own = matches!(&s.pilot, Pilot::Ai(a) if a.lock_start.is_some())
            && s.missiles.get(s.selected_rack).is_some_and(|(_, n)| *n > 0);
        locking |= s.lock.progress > 0.0 || own;
    }
    locking.then_some(Lamp::Damaged)
}

/// Whether a missile is homing on the player: the original's "Incoming Missile Warning".
/// A missile that a decoy has drawn off no longer counts.
pub fn incoming_missile(world: &World, player: ShipId) -> bool {
    world.missiles.iter().any(|m| m.target == Some(player) && !m.decoy && m.lured_by.is_none())
}

/// Whether the ship's ECM is switched on and still works.
pub fn ecm_on(s: &Ship) -> bool {
    s.is_on(SystemKind::Ecm) && s.efficiency(SystemKind::Ecm) > 0.0
}

/// What a lamp with its name across it shows (the instruments `jammer`, `lock_warning` and
/// `burn`): its name, its colour when lit, and whether it is lit at battle time `now`. `None` for
/// any other instrument.
pub fn named_lamp(world: &World, player: ShipId, name: &str, now: f64) -> Option<(&'static str, [f32; 3], bool)> {
    let me = world.get(player)?;
    Some(match name {
        "jammer" => ("ECM", [0.1, 0.72, 0.35], ecm_on(me)),
        // It flashes while an enemy is still locking on, and is steady once the lock holds or a
        // missile is on its way.
        "lock_warning" => {
            let lit = match enemy_lock(world, player) {
                Some(Lamp::Out) => true,
                Some(_) => blink_on(now, 3.0),
                None => false,
            };
            ("LOCK", [0.95, 0.5, 0.05], lit)
        }
        // With no energy left the burn itself stutters, and the lamp with it.
        "burn" => ("BURN", [1.0, 0.12, 0.08], me.afterburning),
        _ => return None,
    })
}

/// Whether a sign that blinks `rate` times a second is in its lit half at time `now`.
/// A rate of zero is a steady sign.
pub fn blink_on(now: f64, rate: f32) -> bool {
    // Two half-periods per blink: dark first, then lit.
    rate <= 0.0 || (now * f64::from(rate) * 2.0) as i64 % 2 != 0
}

/// Whether a ship's sensors work at all (radar pictures of missiles need them).
pub fn sensors_work(s: &Ship) -> bool {
    s.efficiency(SystemKind::Sensors) > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::FactionId;
    use crate::sim::test_support::world;
    use glam::{Quat, Vec3};

    /// A battle with the player's fighter and an enemy.
    fn pair() -> (World, ShipId, ShipId) {
        let mut w = world();
        let (f, r) = (w.rules.ship_id("fighter").unwrap(), w.rules.ship_id("raider").unwrap());
        let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let foe = w.spawn(r, FactionId(1), "foe", Vec3::new(0.0, 0.0, -500.0), Quat::IDENTITY, Pilot::External);
        (w, me, foe)
    }

    #[test]
    fn the_power_dials_use_their_whole_scale_under_the_originals_engines() {
        use GaugeValue::*;
        let (mut w, me, _) = pair();
        let mut rules = (*w.rules).clone();
        // Twelve steps are the whole power, as in the original, however large the budget is.
        rules.power.budget = 20;
        rules.flight.drive = Some(crate::content::rules::Drive {
            drag: 2.0,
            thrust_scale: 1.0,
            power_cost: 1.0 / 12.0,
            reverse: 0.5,
            afterburner: 0.5,
            shield_mass: 0.0,
            ai_speed_range: [100.0, 500.0],
        });
        let s = w.get_mut(me).unwrap();
        for (level, left) in [(0, 1.0), (2, 2.0 / 3.0), (4, 1.0 / 3.0)] {
            (s.power.beam, s.power.shield) = (level, level);
            let v = gauge_values(&rules, s, [BeamPower, ShieldPower, SystemPower, EnginePower]);
            assert!((v[2] - left).abs() < 1e-5 && (v[3] - left).abs() < 1e-5, "{level}: {v:?}");
        }
    }

    #[test]
    fn a_needle_is_centred_at_zero_throttle() {
        assert_eq!(needle_frame(0.0, false, 17), 8);
        assert_eq!(needle_frame(0.0, true, 17), 8);
        assert_eq!(needle_frame(1.0, false, 17), 16);
        assert_eq!(needle_frame(1.0, true, 17), 0);
        assert_eq!(needle_frame(0.5, false, 17), 12);
        assert_eq!(needle_frame(1.0, false, 0), 0, "no pictures: no panic");
    }

    #[test]
    fn dashes_light_round_the_ring_and_close_only_on_a_lock() {
        assert_eq!(lit_dashes(0.0, 2.0, false, 24), 0);
        assert_eq!(lit_dashes(1.0, 2.0, false, 24), 12);
        assert_eq!(lit_dashes(2.0, 2.0, false, 24), 23, "not full until the lock is announced");
        assert_eq!(lit_dashes(2.0, 2.0, true, 24), 24);
    }

    #[test]
    fn the_charge_line_recedes_with_the_energy() {
        assert_eq!(charge_dots(1000.0, 1000.0, 30), 30);
        assert_eq!(charge_dots(500.0, 1000.0, 30), 15);
        assert_eq!(charge_dots(1.0, 1000.0, 30), 1);
        assert_eq!(charge_dots(0.0, 1000.0, 30), 0);
        assert_eq!(charge_dots(5.0, 0.0, 30), 0);
    }

    #[test]
    fn the_link_indicator_counts_the_guns_that_fire_together() {
        let (mut w, me, _) = pair();
        let mut r = (*w.rules).clone();
        // Three guns of one type and one of another.
        let mut other = r.beams[0].clone();
        other.name = "Other".into();
        r.beams.push(other);
        let (a, b) = (crate::content::rules::BeamId(0), crate::content::rules::BeamId(r.beams.len() as u16 - 1));
        let class = w.get(me).unwrap().class.0 as usize;
        r.ships[class].beams = vec![b, a, a, a];
        let count = |r: &Ruleset, w: &mut World, mode, at| {
            let s = w.get_mut(me).unwrap();
            (s.link_mode, s.next_mount) = (mode, at);
            linked_guns(r, w.get(me).unwrap())
        };
        assert_eq!(count(&r, &mut w, LinkMode::Unlinked, 1), 1);
        assert_eq!(count(&r, &mut w, LinkMode::Linked, 1), 2, "the engine links two");
        assert_eq!(count(&r, &mut w, LinkMode::Full, 1), 4);
        r.flight.link_modes = crate::content::rules::LinkModes::Original;
        assert_eq!(count(&r, &mut w, LinkMode::Linked, 1), 3, "the original links a type");
        assert_eq!(count(&r, &mut w, LinkMode::Linked, 0), 1);
        assert_eq!(beam_label(&r, w.get(me).unwrap()).as_deref(), Some("Other"), "the selected gun's name");
    }

    #[test]
    fn pictures_follow_readings() {
        assert_eq!((level_frame(0.0, 9), level_frame(0.5, 9), level_frame(1.0, 9)), (0, 4, 8));
        assert_eq!((condition_frame(0.0, 5), condition_frame(0.1, 5), condition_frame(1.0, 5)), (0, 1, 4));
        assert_eq!(sweep_frame(1.7, 10.0, 16), 1);
        assert_eq!(kilometres(800.0), "0.80 km");
    }

    #[test]
    fn dials_show_what_the_cockpit_says_and_the_screen_shields_then_armour() {
        use GaugeValue::*;
        let (mut w, me, _) = pair();
        let rules = w.rules.clone();
        let s = w.get_mut(me).unwrap();
        s.power.beam = rules.power.levels() - 1;
        s.power.shield = 0;
        let v = gauge_values(&rules, s, [BeamPower, ShieldPower, SystemPower, EnginePower]);
        let left = 1.0 - f32::from(s.power.beam) / f32::from(rules.power.budget);
        assert_eq!(v[0], 1.0);
        assert_eq!(v[1], 0.0);
        assert!((v[2] - left).abs() < 1e-5 && (v[3] - left).abs() < 1e-5);
        s.shield_max = 100.0;
        (s.shield_fore, s.shield_aft) = (100.0, 50.0);
        assert_eq!(target_strength(&rules, s), ("SHIELDS: 75%".to_string(), true));
        (s.shield_fore, s.shield_aft) = (0.0, 0.0);
        s.armor_max = 10.0;
        (s.armor, s.armor_aft) = (5.0, 5.0);
        assert_eq!(target_strength(&rules, s), ("ARMOR: 50%".to_string(), true));
        (s.armor, s.armor_aft) = (0.0, 0.0);
        s.hull = rules.ship(s.class).hull;
        assert_eq!(target_strength(&rules, s), ("VITALS: 100%".to_string(), false));
    }

    #[test]
    fn a_sign_blinks_half_dark_half_lit() {
        // One blink a second: dark for the first half, lit for the second.
        assert!(!blink_on(0.2, 1.0));
        assert!(blink_on(0.7, 1.0));
        assert!(!blink_on(1.2, 1.0));
        assert!(blink_on(1.2, 0.0), "no rate: steady");
    }

    #[test]
    fn the_enemy_lock_light_flashes_then_holds() {
        let (mut w, me, foe) = pair();
        assert_eq!(enemy_lock(&w, me), None);
        let f = w.get_mut(foe).unwrap();
        f.target = Some(me);
        f.lock.progress = 0.5;
        assert_eq!(enemy_lock(&w, me), Some(Lamp::Damaged));
        w.get_mut(foe).unwrap().lock.locked = true;
        assert_eq!(enemy_lock(&w, me), Some(Lamp::Out));
    }

    #[test]
    fn the_guns_that_fire_next_are_lit() {
        let (mut w, me, _) = pair();
        let mut rules = (*w.rules).clone();
        let class = w.get(me).unwrap().class;
        let beam = rules.ships[class.0 as usize].beams[0];
        rules.ships[class.0 as usize].beams = vec![beam, beam];
        rules.beams[beam.0 as usize].hit_points = 10.0;
        let s = w.get_mut(me).unwrap();
        s.beam_hp = vec![10.0, 10.0];
        let lit = |s: &Ship| [0, 1].map(|k| gun_fires_next(&rules, s, k));
        (s.link_mode, s.next_mount) = (LinkMode::Full, 0);
        assert_eq!(lit(s), [true, true]);
        // One after the other.
        s.link_mode = LinkMode::Unlinked;
        assert_eq!(lit(s), [true, false]);
        s.next_mount = 1;
        assert_eq!(lit(s), [false, true]);
        // The second is shot away: the first fires in its place, and alone when linked.
        s.beam_hp[1] = 0.0;
        assert_eq!(lit(s), [true, false]);
        s.link_mode = LinkMode::Full;
        assert_eq!(lit(s), [true, false]);
        // A craft that is out of action fires nothing, and there is no third gun.
        assert!(!gun_fires_next(&rules, s, 2));
        s.disabled = true;
        assert_eq!(lit(s), [false, false]);
    }

    #[test]
    fn named_lamps_light_with_what_they_name() {
        let (mut w, me, foe) = pair();
        let lit = |w: &World, name: &str, now: f64| named_lamp(w, me, name, now).unwrap().2;
        for name in ["jammer", "lock_warning", "burn"] {
            assert!(!lit(&w, name, 0.0), "{name}");
        }
        assert_eq!(named_lamp(&w, me, "mfd", 0.0), None);
        w.get_mut(me).unwrap().afterburning = true;
        assert!(lit(&w, "burn", 0.0));
        // Locking: it flashes. Locked: it is steady.
        let f = w.get_mut(foe).unwrap();
        (f.target, f.lock.progress) = (Some(me), 0.5);
        assert!(!lit(&w, "lock_warning", 0.1) && lit(&w, "lock_warning", 0.2));
        w.get_mut(foe).unwrap().lock.locked = true;
        assert!(lit(&w, "lock_warning", 0.1) && lit(&w, "lock_warning", 0.2));
    }
}
