//! The `flight:` and `console:` global sections.

use super::*;

/// The flight rules, with defaults for what `flight:` leaves out.
pub(super) fn flight_rules(node: Option<&Node>, errors: &mut Vec<String>) -> FlightRules {
    let fl = node.map(Get);
    let model = match fl.and_then(|g| g.str("model")).map(str::to_ascii_lowercase).as_deref() {
        None | Some("newtonian") => FlightModel::Newtonian,
        Some("assisted") => FlightModel::Assisted,
        Some(other) => {
            errors.push(format!("flight: unknown model '{other}' (newtonian or assisted)"));
            FlightModel::Newtonian
        }
    };
    FlightRules {
        model,
        arena_radius: fl.and_then(|g| g.qty("arena_radius", Unit::Distance)).unwrap_or(60_000.0).max(0.0),
        afterburner_boost: fl.and_then(|g| g.num("boost")).unwrap_or(150.0),
        afterburner_cost: fl.and_then(|g| g.num("cost")).unwrap_or(50.0),
        lock_angle: fl.and_then(|g| g.qty("lock_angle", Unit::Angle)).unwrap_or(10.0),
        radar_range: fl.and_then(|g| g.qty("radar_range", Unit::Distance)).unwrap_or(6000.0),
        hyperspace_time: fl.and_then(|g| g.qty("hyperspace_time", Unit::Time)).unwrap_or(10.0).max(0.0),
        start_throttle: fl.and_then(|g| g.qty("start_throttle", Unit::Fraction)).unwrap_or(0.0).clamp(0.0, 1.0),
        beams_hit_missiles: fl.and_then(|g| g.node("beams_hit_missiles")).map(|n| {
            let b = Get(n);
            (
                b.qty("chance", Unit::Fraction).unwrap_or(0.9).clamp(0.0, 1.0),
                b.qty("radius", Unit::Distance).unwrap_or(3.0).max(0.0),
            )
        }),
        radar_colors: {
            let d = RadarColors::default();
            match fl.and_then(|g| g.node("radar_colors")).map(Get) {
                Some(c) => RadarColors {
                    friendly: rgb(c, "friendly", d.friendly),
                    hostile: rgb(c, "hostile", d.hostile),
                    neutral: rgb(c, "neutral", d.neutral),
                    objective: rgb(c, "objective", d.objective),
                },
                None => d,
            }
        },
        bolt_frame: match fl.and_then(|g| g.str("bolt_frame")).map(str::to_ascii_lowercase).as_deref() {
            None | Some("world") => BoltFrame::World,
            Some("ship") => BoltFrame::Ship,
            Some(other) => {
                errors.push(format!("flight: unknown bolt_frame '{other}' (world or ship)"));
                BoltFrame::World
            }
        },
        bolt_carry: fl.and_then(|g| g.qty("bolt_carry", Unit::Time)).unwrap_or(0.3).max(0.0),
        bolt_inherit: fl.and_then(|g| g.bool("bolt_inherit")).unwrap_or(true),
        lock_decay: fl.and_then(|g| g.bool("lock_decay")).unwrap_or(false),
        lock_hold: fl.and_then(|g| g.num("lock_hold")).unwrap_or(1.0).max(1.0),
        lighting: {
            let d = Lighting::default();
            match fl.and_then(|g| g.node("lighting")).map(Get) {
                Some(l) => Lighting {
                    ambient: l.num("ambient").unwrap_or(d.ambient).max(0.0),
                    sun: l.num("sun").unwrap_or(d.sun).max(0.0),
                    rim: l.num("rim").unwrap_or(d.rim).max(0.0),
                    distant_dot: l.num("distant_dot").unwrap_or(d.distant_dot).max(0.0),
                },
                None => d,
            }
        },
        collision: {
            let d = CollisionRules::default();
            match fl.and_then(|g| g.node("collision")).map(Get) {
                Some(c) => CollisionRules {
                    restitution: c.num("restitution").unwrap_or(d.restitution).clamp(0.0, 1.0),
                    spin: c.num("spin").unwrap_or(d.spin).max(0.0),
                    tumble: c.qty("tumble", Unit::Time).unwrap_or(d.tumble).max(0.0),
                    damage: c.num("damage").unwrap_or(d.damage).max(0.0),
                    damage_above: c.num("damage_above").unwrap_or(d.damage_above).max(0.0),
                    damage_max: c.num("damage_max").unwrap_or(d.damage_max).max(0.0),
                },
                None => d,
            }
        },
        formation_gap: fl.and_then(|g| g.num("formation_gap")).unwrap_or(3.0).max(0.0),
        attackers: fl.and_then(|g| g.node("attackers")).map(|n| {
            // At least one: a limit of 0 would leave a target nobody may attack.
            let limit = |k: &str| Get(n).num(k).map_or(usize::MAX, |v| v.max(1.0) as usize);
            Attackers { player: limit("player"), other: limit("other") }
        }),
        finish_own: fl.and_then(|g| g.qty("finish_own", Unit::Fraction)).unwrap_or(0.0).clamp(0.0, 1.0),
        formation: fl.and_then(|g| g.str("formation")).unwrap_or("vee").to_string(),
        debrief_delay: fl.and_then(|g| g.qty("debrief_delay", Unit::Time)).unwrap_or(30.0).max(0.0),
        ai: crate::content::tuning::AiTuning::parse(fl.and_then(|g| g.node("ai")).map(Get)),
        missiles: crate::content::tuning::MissileTuning::parse(fl.and_then(|g| g.node("missiles")).map(Get)),
        physics: crate::content::tuning::PhysicsTuning::parse(fl.and_then(|g| g.node("physics")).map(Get)),
        turning: fl.and_then(|g| g.node("turning")).map(|n| Turning::parse(Get(n))),
        drive: fl.and_then(|g| g.node("drive")).map(|n| Drive::parse(Get(n))),
        pilot_grades: fl.and_then(|g| g.node("pilot_grades")).map(|n| PilotGrades::parse(Get(n))),
        link_modes: match fl.and_then(|g| g.str("link_modes")) {
            None | Some("engine") => LinkModes::Engine,
            Some("original") => LinkModes::Original,
            Some(other) => {
                errors.push(format!("flight.link_modes: '{other}' is not engine or original"));
                LinkModes::Engine
            }
        },
    }
}

/// The console theme (R-CON-020).
pub(super) fn console_theme(node: Option<&Node>, errors: &mut Vec<String>) -> ConsoleTheme {
    let layer = |g: Get, errors: &mut Vec<String>, at: &str| ThemeLayer {
        colors: g
            .map("colors")
            .iter()
            .filter_map(|(k, _)| {
                let k = k.to_ascii_lowercase();
                if !CONSOLE_COLORS.contains(&k.as_str()) {
                    errors
                        .push(format!("console.{at}colors.{k}: not a console colour ({})", CONSOLE_COLORS.join(", ")));
                    return None;
                }
                Some((k.clone(), rgb(g.node("colors").map(Get)?, &k, [0.0; 3])))
            })
            .collect(),
        font: g.str("font").map(str::to_string),
        corner: g.num("corner"),
    };
    match node.map(Get) {
        Some(c) => ConsoleTheme {
            base: c.node("theme").map(|t| layer(Get(t), errors, "theme.")).unwrap_or_default(),
            cockpits: c
                .map("cockpits")
                .iter()
                .map(|(id, v)| (id.to_ascii_lowercase(), layer(Get(v), errors, &format!("cockpits.{id}."))))
                .collect(),
        },
        None => ConsoleTheme::default(),
    }
}
