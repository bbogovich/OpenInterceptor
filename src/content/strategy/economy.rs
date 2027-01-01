//! Money and traffic: shipments, manufacture, raids, salvage, incomes and expenses,
//! the monthly evaluation, scores and the `economy:` settings.

use super::source::*;
use super::*;

/// `shipments:`, if the campaign has them.
pub(super) fn shipments(src: &Source) -> Option<ShipmentRules> {
    src.global("shipments").map(|n| {
        let g = Get(&n);
        ShipmentRules {
            capacity: g.num("capacity").unwrap_or(100.0).max(1.0),
            speed: g.num("speed").unwrap_or(135.0).max(1.0),
            unload: hours(g, "unload").unwrap_or(0.5),
            refuel: hours(g, "refuel").unwrap_or(1.0),
            replace: hours(g, "replace").unwrap_or(0.0).max(0.0),
            refund_no_room: g.bool("refund_no_room").unwrap_or(false),
            lost_score: match g.nums("lost_score").as_deref() {
                Some([ours, theirs]) => [*ours, *theirs],
                _ => [0.0, 0.0],
            },
        }
    })
}

/// `speed_by_mass:` rows of `[mass bound, speed]`.
pub(super) fn speed_by_mass(src: &Source) -> Vec<[f32; 2]> {
    src.global("speed_by_mass")
        .and_then(|n| {
            n.as_seq().map(|rows| {
                rows.iter()
                    .filter_map(|r| {
                        match r
                            .as_seq()?
                            .iter()
                            .filter_map(|v| v.as_str()?.trim().parse().ok())
                            .collect::<Vec<f32>>()
                            .as_slice()
                        {
                            [m, v] => Some([*m, *v]),
                            _ => None,
                        }
                    })
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// `manufacture:`, if the campaign has it.
pub(super) fn manufacture(src: &Source) -> Option<ManufactureRules> {
    src.global("manufacture").map(|n| {
        let g = Get(&n);
        ManufactureRules {
            per_outpost: g.num("per_outpost").unwrap_or(10.0),
            per_opp: g.num("per_opp").unwrap_or(10.0),
            exclusive: g.bool("exclusive").unwrap_or(false),
            pay_order: g.bool("pay_order").unwrap_or(false),
        }
    })
}

/// The rules of craft under way, from `launch:`.
pub(super) fn flight_rules(src: &Source) -> FlightRules {
    let n = src.global("launch");
    let g = n.as_ref().map(Get);
    FlightRules {
        endurance: g.and_then(|g| hours(g, "endurance")).filter(|h| *h > 0.0),
        round_trip: g.and_then(|g| g.bool("round_trip")).unwrap_or(false),
        range: g.and_then(|g| g.num("range")).filter(|n| *n >= 1.0).map(|n| n as u32),
        empty_speed: g.and_then(|g| g.qty("empty_speed", Unit::Fraction)).unwrap_or(0.75).clamp(0.05, 1.0),
        sensors: g.and_then(|g| g.num("sensors")).unwrap_or(0.0),
        orders_need: g.and_then(|g| g.str("orders_need").map(str::to_string)),
    }
}

/// `tempo:`, if the campaign has it.
pub(super) fn tempo(src: &Source, errors: &mut Vec<String>) -> Option<Tempo> {
    let n = src.global("tempo")?;
    let g = Get(&n);
    let known: Vec<String> = of(src.defs, "raids").map(|(id, _)| id.to_string()).collect();
    let climax = g.node("climax").map(Get).map(|c| {
        let raids = c.list("raids");
        for r in raids.iter().filter(|r| !known.contains(r)) {
            errors.push(format!("tempo.climax.raids: no raid '{r}'"));
        }
        let days = c.nums("days").unwrap_or_default();
        let from = days.first().copied().unwrap_or(22.0).clamp(0.0, 29.0);
        Climax {
            chance: c.qty("chance", Unit::Fraction).unwrap_or(0.75).clamp(0.0, 1.0),
            days: [from, days.get(1).copied().unwrap_or(28.0).clamp(from, 29.5)],
            raids,
        }
    });
    Some(Tempo {
        months: g.nums("months").unwrap_or_else(|| vec![4.0]).iter().map(|m| m.max(0.0)).collect(),
        gap: hours(g, "gap").unwrap_or(48.0).max(0.0),
        first: hours(g, "first").unwrap_or(0.0).max(0.0),
        climax,
    })
}

/// `ambushes:`, if the campaign has it.
pub(super) fn ambushes(src: &Source, errors: &mut Vec<String>) -> Option<AmbushDef> {
    let n = src.global("ambushes")?;
    let g = Get(&n);
    let raids = g.list("raids");
    for r in raids.iter().filter(|r| !of(src.defs, "raids").any(|(id, _)| id == r.as_str())) {
        errors.push(format!("ambushes.raids: no raid '{r}'"));
    }
    let or = |key: &str, text: &str| g.str(key).unwrap_or(text).to_string();
    Some(AmbushDef {
        chance: g.qty("chance", Unit::Fraction).unwrap_or(0.03).clamp(0.0, 1.0),
        gap: hours(g, "gap").unwrap_or(72.0).max(0.0),
        clear: g.num("clear").unwrap_or(300.0).max(0.0),
        raids,
        missile_use: g.qty("missile_use", Unit::Fraction).unwrap_or(1.0).clamp(0.0, 1.0),
        title: or("title", "Ambush!"),
        text: or("text", "{craft} is under attack: {enemy}, between {place}."),
    })
}

/// `veiled:`, if the campaign has it.
pub(super) fn veil(src: &Source, errors: &mut Vec<String>) -> Option<Veil> {
    let n = src.global("veiled")?;
    let g = Get(&n);
    let meanwhile = g.str("meanwhile").map(str::to_string);
    if let Some(r) = meanwhile.as_ref().filter(|r| !of(src.defs, "raids").any(|(id, _)| id == r.as_str())) {
        errors.push(format!("veiled.meanwhile: no raid '{r}'"));
    }
    let (Some(faction), Some(until)) = (g.str("faction"), g.str("until")) else {
        errors.push("veiled: needs a faction and the flag that lifts it (until)".into());
        return None;
    };
    Some(Veil { faction: faction.to_string(), until: until.to_string(), meanwhile })
}

/// `pursuit:`, if the campaign has it.
pub(super) fn pursuit(src: &Source) -> Option<Pursuit> {
    let n = src.global("pursuit")?;
    let g = Get(&n);
    let chance = |k: &str, or: f32| g.qty(k, Unit::Fraction).unwrap_or(or).clamp(0.0, 1.0);
    Some(Pursuit {
        catch: chance("catch", 0.25),
        chase: chance("chase", 0.05),
        // (Slower than the craft behind them they could never break away.)
        pace: g.qty("pace", Unit::Fraction).unwrap_or(1.05).max(1.0),
        alarm: hours(g, "alarm").unwrap_or(1.0).max(0.0),
        siege: hours(g, "siege").unwrap_or(4.0).max(0.0),
    })
}

/// `production_priorities:`, if the campaign has them.
pub(super) fn priorities(src: &Source, errors: &mut Vec<String>) -> Option<Priorities> {
    let n = src.global("production_priorities")?;
    let g = Get(&n);
    let levels: Vec<(String, f32)> = g
        .node("levels")
        .and_then(|l| l.as_seq())
        .unwrap_or(&[])
        .iter()
        .map(|l| {
            let l = Get(l);
            let share = l.qty("share", Unit::Fraction).unwrap_or(1.0).clamp(0.0, 1.0);
            (l.str("name").unwrap_or("").to_string(), share)
        })
        .collect();
    if levels.is_empty() {
        errors.push("production_priorities: 'levels' names at least one level".into());
        return None;
    }
    let start = match g.str("start") {
        None => 0,
        Some(name) => levels.iter().position(|(l, _)| l == name).unwrap_or_else(|| {
            errors.push(format!("production_priorities.start: no level '{name}'"));
            0
        }),
    };
    Some(Priorities {
        levels,
        start,
        even_below: g.num("even_below").unwrap_or(0.0).max(0.0) as usize,
        idle_rest: g.bool("idle_rest").unwrap_or(false),
    })
}

/// Every `raids:` definition.
pub(super) fn raids(src: &Source, errors: &mut Vec<String>) -> Vec<Raid> {
    of(src.defs, "raids")
        .map(|(id, g)| Raid {
            id: id.to_string(),
            name: name_of(g, id),
            mission: g.str("mission").unwrap_or("").to_string(),
            siege: g.str("siege").map(str::to_string),
            en_route: g.str("en_route").map(str::to_string),
            faction: g.str("faction").unwrap_or("").to_string(),
            every: hours(g, "every").unwrap_or(72.0).max(1.0),
            chance: g.qty("chance", Unit::Fraction).unwrap_or(0.5).clamp(0.0, 1.0),
            requires: src.cond(g.str("requires"), &format!("raids.{id}.requires"), errors),
            target: match g.str("target") {
                Some("system") => RaidTarget::System,
                _ => RaidTarget::Base,
            },
            speed: g.num("speed").unwrap_or(600.0).max(1.0),
            sighted: g.str("sighted").map(str::to_string),
            react_on_detect: g.qty("react_on_detect", Unit::Fraction).unwrap_or(0.0).clamp(0.0, 1.0),
            strikes: g.bool("strikes").unwrap_or(true),
            stays: hours(g, "stays").filter(|h| *h > 0.0),
            at: g.str("at").map(str::to_string),
            from: g.str("from").map(str::to_string),
            jumps: g.num("jumps").filter(|n| *n >= 1.0).map(|n| n as u32),
            after: crate::content::offers::After::parse(g),
            known: g.bool("known").unwrap_or(false),
            must_fly: g.bool("must_fly").unwrap_or(false),
            transport: g.bool("transport").unwrap_or(false),
            ambush: g.str("ambush").map(str::to_string),
            fires: g.str("fires").map(str::to_string),
            capital: g.bool("capital").unwrap_or(false),
            jams: g.node("jams").map(|n| {
                let j = Get(n);
                Jams {
                    radius: j.num("radius").unwrap_or(0.0).max(0.0),
                    // (With `links`, only a share that is written counts as well.)
                    share: j
                        .qty("share", Unit::Fraction)
                        .unwrap_or(if j.num("links").is_some() { 0.0 } else { 1.0 })
                        .clamp(0.0, 1.0),
                    links: j.num("links").unwrap_or(0.0).max(0.0) as u32,
                }
            }),
            kinds: g.list("kinds"),
            salvage_items: g
                .node("salvage_items")
                .and_then(|n| n.as_seq())
                .unwrap_or(&[])
                .iter()
                .filter_map(|n| {
                    let e = Get(n);
                    Some((e.str("item")?.to_string(), e.str("goodies")?.to_string()))
                })
                .collect(),
        })
        .collect()
}

/// A ship class, and the items found in one with the `goodies` table of each one's chance.
type ClassFits = (String, Vec<(String, String)>);

/// `salvage_fits:` or `capture_fits:` (the `key`): `{<ship class>: [{item, goodies}]}`.
pub(super) fn item_fits(src: &Source, key: &str) -> Vec<(String, Vec<(String, String)>)> {
    let item_pairs = |n: &Node| -> Vec<(String, String)> {
        n.as_seq()
            .unwrap_or(&[])
            .iter()
            .filter_map(|e| {
                let e = Get(e);
                Some((e.str("item")?.to_string(), e.str("goodies")?.to_string()))
            })
            .collect()
    };
    src.global(key)
        .map(|n| n.as_map().unwrap_or(&[]).iter().map(|(k, v)| (k.clone(), item_pairs(v))).collect())
        .unwrap_or_default()
}

/// Every salvage entry and research requirement names an item and a goodies table that
/// exist.
pub(super) fn check_item_names(
    fits: &[(&str, &[ClassFits])],
    raids: &[Raid],
    research: &[Topic],
    items: &[Item],
    goodies: &[Goodies],
    errors: &mut Vec<String>,
) {
    for (key, class, list) in fits.iter().flat_map(|(key, of)| of.iter().map(move |(class, list)| (key, class, list))) {
        for (item, table) in list {
            if !items.iter().any(|i| &i.id == item) {
                errors.push(format!("{key}.{class}: no item '{item}'"));
            }
            if !goodies.iter().any(|g| &g.id == table) {
                errors.push(format!("{key}.{class}: no goodies table '{table}'"));
            }
        }
    }
    // Every raid's salvage names an item and a goodies table.
    for r in raids {
        for (item, table) in &r.salvage_items {
            if !items.iter().any(|i| &i.id == item) {
                errors.push(format!("raids.{}.salvage_items: no item '{item}'", r.id));
            }
            if !goodies.iter().any(|g| &g.id == table) {
                errors.push(format!("raids.{}.salvage_items: no goodies table '{table}'", r.id));
            }
        }
    }
    for t in research {
        for item in t.requires_item.iter().filter(|i| !items.iter().any(|x| &x.id == *i)) {
            errors.push(format!("research.{}.requires_item: no item '{item}'", t.id));
        }
        for item in t.opened_by_item.iter().filter(|i| !items.iter().any(|x| &x.id == *i)) {
            errors.push(format!("research.{}.opened_by_item: no item '{item}'", t.id));
        }
    }
}

/// The `incomes:` or `expenses:` section, named by `s`.
pub(super) fn flows(src: &Source, s: &str, errors: &mut Vec<String>) -> Vec<Flow> {
    of(src.defs, s)
        .map(|(id, g)| Flow {
            id: id.to_string(),
            name: name_of(g, id),
            every: hours(g, "every").unwrap_or(720.0).max(1.0),
            amount: src.num_expr(g.str("amount"), &format!("{s}.{id}.amount"), errors),
            when: src.cond(g.str("when"), &format!("{s}.{id}.when"), errors),
        })
        .collect()
}

/// The monthly `evaluations:`, in order.
pub(super) fn evaluations(src: &Source, scripts: &script::stmt::Library, errors: &mut Vec<String>) -> Vec<Evaluation> {
    let mut evaluations = Vec::new();
    let hooks = script::action::Hooks { library: scripts, schema: &src.schema, context: "campaign" };
    for (k, n) in src.global("evaluations").as_ref().and_then(|n| n.as_seq()).unwrap_or(&[]).iter().enumerate() {
        let e = Get(n);
        let at = format!("evaluations[{k}]");
        let actions = e
            .list("do")
            .iter()
            .filter_map(|a| match script::action::parse_with(a, script::action::EVENT_ACTIONS, Some(&hooks)) {
                Ok(x) => Some(x),
                Err(err) => {
                    errors.push(format!("{at}.do: {err}"));
                    None
                }
            })
            .collect();
        evaluations.push(Evaluation {
            rating: e.str("rating").unwrap_or("").to_string(),
            when: src.cond(e.str("when"), &format!("{at}.when"), errors),
            actions,
        });
    }
    evaluations
}

/// `scores:`: the points of each named event.
pub(super) fn scores(src: &Source) -> Vec<(String, f32)> {
    let scores = src.global("scores").map(|n| pairs(Get(&n), "")).unwrap_or_default();
    if scores.is_empty() {
        src.global("scores")
            .map(|n| {
                n.as_map()
                    .unwrap_or(&[])
                    .iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.trim().parse().ok()?)))
                    .collect()
            })
            .unwrap_or_default()
    } else {
        scores
    }
}

/// A share in `economy:` (a fraction, 0 to 1), `default` when it is not written.
pub(super) fn percent(s: &str) -> Option<f32> {
    crate::content::schema::quantity(s, Unit::Fraction).ok().map(|v| v.clamp(0.0, 1.0))
}

pub(super) fn share(economy: Option<&Node>, key: &str, default: f32) -> f32 {
    economy.and_then(|n| Get(n).qty(key, Unit::Fraction)).unwrap_or(default).clamp(0.0, 1.0)
}
