//! # What a thing can do, in figures
//!
//! The Archive's pages and the hangar describe equipment in words. This module adds the numbers:
//! a gun's damage and what it costs in energy, what a shield holds, how fast a craft turns. All
//! of them are worked out from the same rules that the battle uses, never typed in a second
//! time, so a mod that changes a gun changes its page as well.
//!
//! It also draws up the hangar's **power report** ([`power_report`]): what the chosen craft's
//! plant makes, and what each thing that is fitted takes of it.
//!
//! Everything here is a plain function from rules to text, which is why it can be tested
//! without a screen.

use super::*;
use crate::content::equipment::{BalanceMode, PowerRules};
use crate::content::rules::{BeamClass, DamageMode, Guidance, MissileClass, Ruleset, ShipClass};
use crate::content::strategy::Item;

/// Puts the figures of what `row` is about before its text.
pub(super) fn add(row: &mut Row, rules: &Ruleset, def: &StrategyDef) {
    let lines: Vec<String> = row.things.iter().flat_map(|t| figures(t, rules, def)).collect();
    if lines.is_empty() {
        return;
    }
    let text = row.detail.take().unwrap_or_else(|| row.text.clone());
    row.detail = Some(format!("{}\n{text}", lines.join("\n")));
}

/// The lines of figures about `thing` (`items.x`, `hulls.x`, `ships.x`, `beams.x`,
/// `missiles.x`); none for anything that has no figures.
pub(super) fn figures(thing: &str, rules: &Ruleset, def: &StrategyDef) -> Vec<String> {
    let Some((kind, id)) = thing.split_once('.') else { return Vec::new() };
    let beam = || rules.beams.iter().find(|b| b.id == id);
    let missile = || rules.missiles.iter().find(|m| m.id == id);
    match kind {
        "items" => match def.item(id).map(|i| &def.items[i]) {
            Some(it) => item_lines(it, rules, def),
            None => Vec::new(),
        },
        "beams" => beam().map(|b| beam_lines(b, rules)).unwrap_or_default(),
        "missiles" => missile().map(|m| missile_lines(m, None)).unwrap_or_default(),
        "ships" | "hulls" => {
            let Some(class) = rules.ship_id(id) else { return Vec::new() };
            let mut lines = craft_lines(rules.ship(class), rules);
            // What can be changed about it, for a craft that is ours to fit.
            if let Some(h) = def.hull(id).filter(|_| kind == "hulls") {
                let slots = &def.hulls[h].slots;
                let list: Vec<String> = slots.iter().map(|(k, n)| format!("{n} {k}")).collect();
                if !list.is_empty() {
                    lines.push(format!("Sockets: {}.", list.join(", ")));
                }
            }
            lines
        }
        _ => Vec::new(),
    }
}

/// The figures of something that can be fitted.
fn item_lines(it: &Item, rules: &Ruleset, def: &StrategyDef) -> Vec<String> {
    let p = &rules.power;
    match it.kind.as_str() {
        "beam" => rules.beams.iter().find(|b| b.id == it.id).map(|b| beam_lines(b, rules)).unwrap_or_default(),
        "missile" | "launcher" => {
            let class = rules.missiles.iter().find(|m| m.id == it.id);
            class.map(|m| missile_lines(m, Some(it.rounds))).unwrap_or_default()
        }
        "shield" if it.protection > 0.0 => {
            let mut line = format!("Holds {} points fore and {0} aft.", count(it.protection));
            if p.shield_energy > 0.0 {
                let all = it.protection * 2.0 * p.shield_energy;
                line += &format!(
                    " Each point put back takes {} energy: {} for all of it.",
                    num(p.shield_energy),
                    count(all)
                );
            }
            vec![line, format!("Power: up to {} of the plant's {} steps.", p.levels().saturating_sub(1), p.budget)]
        }
        "armor" if it.protection > 0.0 => {
            vec![format!("{} points. Needs no power. Nothing puts them back in flight.", count(it.protection))]
        }
        "engine" => {
            let mut parts = Vec::new();
            if it.speed != 0.0 {
                parts.push(format!("Top speed and acceleration {:+.0}%.", it.speed * 100.0));
            }
            if it.endurance > 0.0 {
                let own = def.flights.endurance.map(|h| format!(" ({h:.0} with the craft's own motor)"));
                parts.push(format!("Fuel for {:.0} hours{}.", it.endurance, own.unwrap_or_default()));
            }
            if it.off_lanes {
                parts.push("Needs no lane.".into());
            }
            let mut lines = vec![parts.join(" ")];
            if p.engines.is_some() {
                lines.push("Power: whatever the rays, the shields and switched-on systems leave.".into());
            }
            lines.retain(|l| !l.is_empty());
            lines
        }
        _ => Vec::new(),
    }
}

/// A ray gun: what it does, what it costs, and what is special about it.
fn beam_lines(b: &BeamClass, rules: &Ruleset) -> Vec<String> {
    let mut out = Vec::new();
    let rate = b.rate_of_fire;
    if b.damage > 0.0 {
        out.push(format!(
            "Damage {} a hit, {} a second. {} shots a second. Range {} km, bolt {} m/s.",
            num(b.damage),
            count(b.damage * rate),
            num(rate),
            num(b.range / 1000.0),
            count(b.speed)
        ));
    } else {
        out.push(format!("No damage. {} shots a second. Range {} km.", num(rate), num(b.range / 1000.0)));
    }
    let mut energy = format!("Energy {} a shot, {} a second", num(b.energy_cost), count(b.energy_cost * rate));
    if b.damage > 0.0 && b.energy_cost > 0.0 {
        energy += &format!(": {} damage for each unit", num(b.damage / b.energy_cost));
    }
    out.push(energy + ".");
    if b.damage_mode == DamageMode::Systems {
        let slow = match b.repair_slowdown {
            s if s > 1.0 => format!(", and repairs take {} times as long", num(s)),
            _ => String::new(),
        };
        out.push(format!("Past the shields it breaks systems and spares the hull{slow}."));
    }
    if b.shield_factor != 1.0 {
        out.push(format!("Against shields it counts {} times.", num(b.shield_factor)));
    }
    if b.psi.is_some() {
        out.push("It strikes the pilot's mind, not the craft.".into());
    }
    if let Some(n) = &b.numbs {
        let spared = n.spares.iter().filter_map(|f| rules.factions.iter().find(|x| x.id.eq_ignore_ascii_case(f)));
        let spared: Vec<String> = spared.map(|f| format!(" Pilots of the {} are spared.", f.name)).collect();
        out.push(format!(
            "Each shot slows the turning of the craft that fires it by {}%, up to {}%. Over in {} seconds.{}",
            num(n.per_shot * 100.0),
            num(n.most * 100.0),
            num(n.recovers),
            spared.concat()
        ));
    }
    out
}

/// A rocket; `rounds` is how many fill a rack.
fn missile_lines(m: &MissileClass, rounds: Option<u32>) -> Vec<String> {
    let mut hit = format!("Damage {} on a hit, {} close by.", count(m.impact_damage), count(m.proximity_damage));
    if let Some((_, n)) = &m.cluster {
        hit += &format!(" Parts into {n} smaller ones near the target.");
    }
    if m.decoys > 0 {
        hit += &format!(" Lets go {} decoys.", m.decoys);
    }
    let mut out = vec![hit];
    if m.speed > 0.0 {
        let reach = m.speed * m.duration / 1000.0;
        let mut way = format!("Speed {} m/s for {} seconds: {} km.", count(m.speed), num(m.duration), num(reach));
        if m.guidance != Guidance::Dumbfire && m.turn_rate > 0.0 {
            way += &format!(" Turns {} degrees a second. Locks on in {} s.", count(m.turn_rate), num(m.lock_time));
        }
        out.push(way);
    }
    if let Some(n) = rounds.filter(|n| *n > 0) {
        out.push(format!("{n} to a rack. Needs no power."));
    }
    out
}

/// A craft as it leaves the yard.
fn craft_lines(c: &ShipClass, rules: &Ruleset) -> Vec<String> {
    let mut first = format!("Hull {}, armour {}", count(c.hull), count(c.armor * c.armor_scale));
    first += &match c.shields * c.shield_scale {
        s if s > 0.0 => format!(", shields {} a side.", count(s)),
        _ => ", no shields.".into(),
    };
    if c.max_speed > 0.0 {
        first += &format!(
            " Top speed {} m/s, acceleration {}, turns {} degrees a second.",
            count(c.max_speed),
            count(c.acceleration),
            count(c.pitch_rate)
        );
    }
    let mut arms: Vec<String> = alike(c.beams.iter().map(|b| rules.beam(*b).name.as_str()))
        .iter()
        .map(|(n, name)| format!("{n} x {name}"))
        .collect();
    arms.extend(c.missiles.iter().map(|(m, n)| format!("{n} x {}", rules.missile(*m).name)));
    let arms = if arms.is_empty() { "No weapons of its own".into() } else { arms.join(", ") };
    let power = match c.energy_recharge {
        e if e > 0.0 && !c.beams.is_empty() => {
            format!(" Plant {} energy a second, battery {}.", count(e), count(c.energy))
        }
        _ => String::new(),
    };
    vec![first, format!("{arms}.{power}")]
}

/// Equal names, counted, in the order in which each first comes.
fn alike<'a>(names: impl Iterator<Item = &'a str>) -> Vec<(u32, &'a str)> {
    let mut out: Vec<(u32, &str)> = Vec::new();
    for name in names {
        match out.iter_mut().find(|(_, x)| *x == name) {
            Some((n, _)) => *n += 1,
            None => out.push((1, name)),
        }
    }
    out
}

/// A number with one decimal where it has one: 2.4, but 3.
fn num(v: f32) -> String {
    let tenths = (v * 10.0).round() / 10.0;
    format!("{tenths}")
}

/// A whole number with its thousands parted.
fn count(v: f32) -> String {
    money(v.round() as f64)
}

/// What a craft's guns and plant come to, for the verdict and the lines under it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Draw {
    /// Energy a second: made at the starting setting, and used by all guns together.
    made: f32,
    guns: f32,
    /// Seconds of fire with every gun from a full battery; infinite when the plant keeps up.
    lasts: f32,
}

/// Works out [`Draw`] for a craft.
fn draw(c: &ShipClass, rules: &Ruleset) -> Draw {
    let p = &rules.power;
    let made = c.energy_recharge * level(&p.beam_recharge, p.start_beam);
    let guns = c.beams.iter().map(|b| rules.beam(*b)).map(|b| b.energy_cost * b.rate_of_fire).sum::<f32>();
    let short = guns - made;
    Draw { made, guns, lasts: if short > 0.0 { c.energy / short } else { f32::INFINITY } }
}

/// The table's figure for a setting.
fn level(table: &[f32], l: u8) -> f32 {
    table.get(l as usize).copied().unwrap_or(0.0)
}

/// What the plant of craft `c` makes and what everything on it takes, a line each, the verdict
/// first. `c` is the class with its equipment fitted ([`crate::campaign::Loadout::on`]).
fn power_lines(c: &ShipClass, rules: &Ruleset) -> Vec<String> {
    let p: &PowerRules = &rules.power;
    let d = draw(c, rules);
    let [good, bad] = p.steady_fire;
    let verdict = match d.lasts {
        _ if c.beams.is_empty() => "POWER: NO GUNS TO FEED",
        t if t >= good => "POWER: AMPLE",
        t if t >= bad => "POWER: ENOUGH FOR SHORT BURSTS",
        _ => "POWER: OVERTAXED",
    };
    let (beam, shield) = (PowerRules::letter(p.start_beam), PowerRules::letter(p.start_shield));
    let top = PowerRules::letter(p.levels().saturating_sub(1));
    let mut out = vec![verdict.to_string()];
    out.push(format!("Plant at {beam}: +{} a second (at {top}: +{})", num(d.made), num(c.energy_recharge)));
    for (n, name) in alike(c.beams.iter().map(|b| rules.beam(*b).name.as_str())) {
        let one = c.beams.iter().map(|b| rules.beam(*b)).find(|b| b.name == name);
        let each = one.map_or(0.0, |b| b.energy_cost * b.rate_of_fire);
        out.push(format!("{n} x {name}: -{}", count(each * n as f32)));
    }
    if !c.beams.is_empty() {
        out.push(if d.lasts.is_finite() {
            let after = 100.0 * d.made / d.guns;
            format!("Battery {}: {} s of fire, then {after:.0}%", count(c.energy), num(d.lasts))
        } else {
            format!("Battery {}: fires without a pause", count(c.energy))
        });
    }
    if c.shields > 0.0 && p.shield_energy > 0.0 {
        // (With `balance: shift` each side is fed at the full rate.)
        let sides = if p.balance == BalanceMode::Shift { 2.0 } else { 1.0 };
        let fed = c.shield_recharge * level(&p.shield_recharge, p.start_shield) * sides * p.shield_energy;
        out.push(format!("Shields at {shield}, filling: -{}", num(fed)));
    }
    let settings = f32::from(p.start_beam) + f32::from(p.start_shield);
    let steps = f32::from(p.budget) - settings;
    let speed = |left: f32| p.engines.map_or(1.0, |e| e.factors(left.max(0.0)).0) * 100.0;
    for s in c.systems.iter().map(|s| rules.system(*s)).filter(|s| s.power > 0) {
        let left = speed(steps - s.power as f32);
        out.push(format!("{} on: {} steps, top speed {left:.0}%", s.name, s.power));
    }
    if p.engines.is_some() {
        out.push(format!("Engines: {} of {} steps, top speed {:.0}%", num(steps), p.budget, speed(steps)));
    }
    out
}

impl StrategyScreen {
    /// The power report of the craft chosen in the hangar; empty without one.
    pub(super) fn power_report(&self, rules: &Ruleset, def: &StrategyDef) -> String {
        let Some(k) = self.chosen_craft() else { return String::new() };
        let Some(class) = rules.ship_id(&def.hulls[self.campaign.craft[k].hull].id) else { return String::new() };
        let fitted = self.campaign.loadout(def, k).on(rules, rules.ship(class));
        power_lines(&fitted, rules).join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{checkout_dirs, Content, ContentConfig};

    fn content() -> Content {
        let config = ContentConfig { pack_dirs: checkout_dirs(), no_original: true, ..Default::default() };
        Content::load(&config).unwrap()
    }

    #[test]
    fn numbers_are_short() {
        assert_eq!((num(3.0), num(2.44), num(0.05 + 0.1)), ("3".into(), "2.4".into(), "0.2".into()));
        assert_eq!(count(1234.4), "1,234");
        assert_eq!(alike(["a", "b", "a"].into_iter()), [(2, "a"), (1, "b")]);
    }

    #[test]
    fn a_gun_says_what_it_does_and_what_it_costs() {
        let c = content();
        let def = c.rules.strategy.as_ref().unwrap();
        let text = figures("items.blaster", &c.rules, def).join("\n");
        let b = c.rules.beams.iter().find(|b| b.id == "blaster").unwrap();
        assert!(
            text.contains(&format!("Damage {} a hit, {} a second", num(b.damage), count(b.damage * b.rate_of_fire))),
            "{text}"
        );
        assert!(text.contains(&format!("Energy {} a shot", num(b.energy_cost))), "{text}");
        assert!(figures("items.magnet_ray", &c.rules, def).join("\n").contains("spares the hull"));
        let nerve = figures("items.paralyzer_ray", &c.rules, def).join("\n");
        assert!(nerve.contains("slows the turning") && nerve.contains("are spared"), "{nerve}");
        assert!(figures("items.iron", &c.rules, def).is_empty() && figures("nonsense", &c.rules, def).is_empty());
    }

    #[test]
    fn everything_that_can_be_fitted_has_figures() {
        let c = content();
        let def = c.rules.strategy.as_ref().unwrap();
        for it in
            def.items.iter().filter(|i| ["beam", "missile", "shield", "armor", "engine"].contains(&i.kind.as_str()))
        {
            let lines = figures(&format!("items.{}", it.id), &c.rules, def);
            assert!(!lines.is_empty(), "items.{} has no figures", it.id);
        }
        for h in &def.hulls {
            assert!(figures(&format!("hulls.{}", h.id), &c.rules, def).len() >= 2, "hulls.{}", h.id);
        }
    }

    #[test]
    fn the_power_report_says_whether_the_guns_ask_too_much() {
        let c = content();
        let rules = &c.rules;
        let comet = rules.ship(rules.ship_id("comet").unwrap());
        let gun = |id: &str| crate::content::rules::BeamId(rules.beams.iter().position(|b| b.id == id).unwrap() as u16);
        let with = |guns: &[&str]| ShipClass { beams: guns.iter().map(|g| gun(g)).collect(), ..comet.clone() };
        let first = |guns: &[&str]| power_lines(&with(guns), rules)[0].clone();
        assert_eq!(first(&["blaster", "blaster"]), "POWER: AMPLE");
        assert_eq!(first(&["heat_ray", "heat_ray"]), "POWER: ENOUGH FOR SHORT BURSTS");
        assert_eq!(first(&["disintegrator"; 4]), "POWER: OVERTAXED");
        assert_eq!(first(&[]), "POWER: NO GUNS TO FEED");
        // The seconds are those a battle gives: the battery against what the plant cannot make good.
        let d = draw(&with(&["blaster", "blaster"]), rules);
        assert_eq!(d.guns, 2.0 * 8.0 * 4.0);
        assert!((d.lasts - comet.energy / (d.guns - d.made)).abs() < 1e-3);
        let report = power_lines(comet, rules).join("\n");
        assert!(report.contains("top speed 100%") && report.contains("2 x Blaster: -64"), "{report}");
    }

    #[test]
    fn the_hangar_reports_on_the_chosen_craft() {
        let c = content();
        let def = c.rules.strategy.as_ref().unwrap();
        let s = StrategyScreen::from_campaign(Campaign::new(def, 0, 1));
        assert!(s.power_report(&c.rules, def).starts_with("POWER: "));
    }
}
