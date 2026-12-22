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
        }
    })
}

/// Every `raids:` definition.
pub(super) fn raids(src: &Source, errors: &mut Vec<String>) -> Vec<Raid> {
    of(src.defs, "raids")
        .map(|(id, g)| Raid {
            id: id.to_string(),
            name: name_of(g, id),
            mission: g.str("mission").unwrap_or("").to_string(),
            faction: g.str("faction").unwrap_or("").to_string(),
            every: hours(g, "every").unwrap_or(72.0).max(1.0),
            chance: g.qty("chance", Unit::Fraction).unwrap_or(0.5).clamp(0.0, 1.0),
            requires: src.cond(g.str("requires"), &format!("raids.{id}.requires"), errors),
            target: match g.str("target") {
                Some("system") => RaidTarget::System,
                _ => RaidTarget::Base,
            },
            speed: g.num("speed").unwrap_or(600.0).max(1.0),
            react_on_detect: g.qty("react_on_detect", Unit::Fraction).unwrap_or(0.0).clamp(0.0, 1.0),
            strikes: g.bool("strikes").unwrap_or(true),
            stays: hours(g, "stays").filter(|h| *h > 0.0),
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

/// `salvage_fits: {<ship class>: [{item, goodies}]}`.
pub(super) fn salvage_fits(src: &Source) -> Vec<(String, Vec<(String, String)>)> {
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
    src.global("salvage_fits")
        .map(|n| n.as_map().unwrap_or(&[]).iter().map(|(k, v)| (k.clone(), item_pairs(v))).collect())
        .unwrap_or_default()
}

/// Every salvage entry and research requirement names an item and a goodies table that
/// exist.
pub(super) fn check_item_names(
    salvage_fits: &[(String, Vec<(String, String)>)],
    raids: &[Raid],
    research: &[Topic],
    items: &[Item],
    goodies: &[Goodies],
    errors: &mut Vec<String>,
) {
    for (class, list) in salvage_fits {
        for (item, table) in list {
            if !items.iter().any(|i| &i.id == item) {
                errors.push(format!("salvage_fits.{class}: no item '{item}'"));
            }
            if !goodies.iter().any(|g| &g.id == table) {
                errors.push(format!("salvage_fits.{class}: no goodies table '{table}'"));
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
pub(super) fn share(economy: Option<&Node>, key: &str, default: f32) -> f32 {
    economy.and_then(|n| Get(n).qty(key, Unit::Fraction)).unwrap_or(default).clamp(0.0, 1.0)
}
