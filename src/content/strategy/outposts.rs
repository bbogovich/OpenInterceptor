//! `outposts:`: outposts as campaign objects (the original's mining outposts).

use super::*;

/// Outposts (RQ-S-04/05): the original's values are the defaults where it has them.
pub(super) fn outpost_rules(n: &Node) -> OutpostRules {
    let g = Get(n);
    let pair = |k: &str, d: [f32; 2]| match g.nums(k).as_deref() {
        Some([a, b]) => [*a, *b],
        _ => d,
    };
    let ev = g.node("evaluation").map(Get);
    let gr = g.node("growth").map(Get);
    OutpostRules {
        exchange_rate: g.num("exchange_rate").unwrap_or(250.0),
        owners: g.list("owners"),
        yield_table: g
            .node("yield_table")
            .and_then(|t| t.as_seq())
            .map(|rows| {
                rows.iter()
                    .map(|r| r.as_seq().unwrap_or(&[]).iter().filter_map(|v| v.as_str()?.trim().parse().ok()).collect())
                    .collect()
            })
            .unwrap_or_default(),
        start_funding: g.num("start_funding").unwrap_or(0.75).clamp(0.0, 1.0),
        max_funding: g.num("max_funding").unwrap_or(0.95).clamp(0.0, 1.0),
        min_age: hours(g, "min_age").unwrap_or(0.95 * 28.0 * 24.0),
        withdraw_below: g.num("withdraw_below").unwrap_or(0.03),
        withdraw_cost: g.num("withdraw_cost").unwrap_or(1500.0),
        withdraw_score: g.num("withdraw_score").unwrap_or(1000.0),
        pool_weights: ev.map_or([0.1, 0.2], |e| match e.nums("pool_weights").as_deref() {
            Some([a, b]) => [*a, *b],
            _ => [0.1, 0.2],
        }),
        steps: evaluation_steps(ev),
        growth: growth_table(gr),
        growth_per_month: gr.and_then(|e| e.num("max_per_month")).map_or(3, |v| v as u32),
        growth_max: gr.and_then(|e| e.num("max")).map_or(16, |v| v as u32),
        growth_per_base: gr
            .and_then(|e| e.node("per_base"))
            .and_then(|t| t.as_seq())
            .map(|rows| {
                let row = |r: &Node| -> Option<[u32; 2]> {
                    let v: Vec<u32> = r.as_seq()?.iter().filter_map(|v| v.as_str()?.trim().parse().ok()).collect();
                    Some([*v.first()?, *v.get(1)?])
                };
                rows.iter().filter_map(row).collect()
            })
            .unwrap_or_default(),
        judged_first: g.bool("judged_first").unwrap_or(false),
        sensors: g.num("sensors").unwrap_or(0.0).max(0.0),
        fallen: ["outpost", "platform"]
            .map(|k| g.node("fallen").and_then(|n| hours(Get(n), k)).unwrap_or(0.0).max(0.0)),
        fallen_score: ["outpost", "platform"].map(|k| {
            match g.node("fallen_score").and_then(|n| Get(n).nums(k)).as_deref() {
                Some([a, b]) => [*a, *b],
                _ => [0.0, 0.0],
            }
        }),
        fallen_penalty: ["outpost", "platform"]
            .map(|k| g.node("fallen_penalty").and_then(|n| Get(n).num(k)).unwrap_or(0.0)),
        stations: ["outpost", "platform"].map(|k| {
            let s = Get(Get(g.node("stations")?).node(k)?);
            let range = |k: &str| match s.nums(k).as_deref() {
                Some([a, b]) => [*a, *b],
                _ => [0.0, 0.0],
            };
            Some(PlaceStation {
                class: s.str("class")?.to_string(),
                attack: range("attack"),
                defence: range("defence"),
                offence: range("offence"),
                evasion: range("evasion"),
            })
        }),
        start_count: pair("start", [0.0, 0.0]).map(|v| v.max(0.0) as u32),
        min_opps: g.num("min_opps").map_or(1, |v| v.max(0.0) as u32),
        // (Never below the least, or there would be no number to pick.)
        max_opps: g
            .num("max_opps")
            .map_or(20, |v| v.max(1.0) as u32)
            .max(g.num("min_opps").map_or(1, |v| v.max(0.0) as u32)),
    }
}

/// `evaluation.steps:`: `[threshold, change]` rows.
fn evaluation_steps(ev: Option<Get>) -> Vec<(f32, f32)> {
    ev.and_then(|e| e.node("steps").and_then(|n| n.as_seq()))
        .map(|rows| {
            rows.iter()
                .filter_map(|r| {
                    match r
                        .as_seq()?
                        .iter()
                        .filter_map(|v| v.as_str()?.trim().parse().ok())
                        .collect::<Vec<f32>>()
                        .as_slice()
                    {
                        [t, s] => Some((*t, *s)),
                        _ => None,
                    }
                })
                .collect()
        })
        .unwrap_or_else(|| {
            vec![
                (-1000.0, -21.0),
                (-501.0, -11.0),
                (-251.0, -6.0),
                (-1.0, -2.0),
                (0.0, 0.0),
                (250.0, 2.0),
                (500.0, 6.0),
                (f32::MAX, 11.0),
            ]
        })
}

/// `growth.per_level:`: `[min, max]` rows.
fn growth_table(gr: Option<Get>) -> Vec<[u32; 2]> {
    gr.and_then(|e| e.node("per_level").and_then(|n| n.as_seq()))
        .map(|rows| {
            rows.iter()
                .filter_map(|r| {
                    match r
                        .as_seq()?
                        .iter()
                        .filter_map(|v| v.as_str()?.trim().parse().ok())
                        .collect::<Vec<u32>>()
                        .as_slice()
                    {
                        [a, b] => Some([*a.min(b), *a.max(b)]),
                        _ => None,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}
