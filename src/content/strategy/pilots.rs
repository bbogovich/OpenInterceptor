//! `pilots:`: statistics, ranks, pay, training and health.

use super::source::pairs;
use super::*;

/// The pilot rules from the `pilots:` section.
pub(super) fn pilot_rules(n: &Node) -> PilotRules {
    let g = Get(n);
    let stats = g
        .map("stats")
        .iter()
        .filter_map(|(k, v)| {
            let r = Get(v).0.as_seq()?;
            let lo = r.first()?.as_str()?.parse().ok()?;
            let hi = r.get(1)?.as_str()?.parse().ok()?;
            Some((k.clone(), [lo, hi]))
        })
        .collect();
    let mut ranks = pairs(g, "ranks");
    ranks.sort_by(|a, b| a.1.total_cmp(&b.1));
    PilotRules {
        stats,
        ranks,
        salary: g.num("salary").unwrap_or(0.0),
        recruit_fee: g.num("recruit_fee").unwrap_or(0.0),
        fee_year_less: g.num("fee_year_less"),
        pool_per_outpost: g.num("pool_per_outpost").unwrap_or(0.0).max(0.0) as u32,
        pool: g.num("pool").unwrap_or(6.0) as u32,
        names: g.list("names"),
        faces: g.list("faces"),
        face_sets: g
            .node("face_sets")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .map(|n| (Get(n).list("names"), Get(n).list("faces")))
            .collect(),
        name: g.str("name").map(str::to_string),
        name_parts: {
            let parts = g.map("name_parts");
            let lines =
                |v: &Node| v.as_seq().unwrap_or(&[]).iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
            parts.iter().map(|(k, v)| (k.clone(), lines(v))).collect()
        },
        heal_days: g.num("heal_days").unwrap_or(14.0),
        survive: g.qty("survive", Unit::Fraction).unwrap_or(0.6).clamp(0.0, 1.0),
        train_gain: g.node("training").map(Get).and_then(|t| t.num("gain")).unwrap_or(0.0).max(0.0),
        train_cost: g.node("training").map(Get).and_then(|t| t.num("cost")).unwrap_or(0.0).max(0.0),
        training: g.node("training").map(Get).filter(|t| t.str("every").is_some()).map(|t| Training {
            every: hours(t, "every").unwrap_or(120.0).max(1.0),
            stats: t.list("stats"),
            factor: t.num("factor").unwrap_or(0.0),
            add: t.num("add").unwrap_or(1.0),
            scale_by: t.str("scale_by").map(str::to_string),
            capacity: t.str("capacity").map(str::to_string),
        }),
        salary_table: g.node("salary").filter(|n| n.as_map().is_some()).map(salary_table),
        generate: g.node("generate").map(generate),
        stat_max: g.num("stat_max"),
        promotion: g.node("promotion").map(Get).map(|t| Promotion {
            stats: stat_gains(t, "stats"),
            health: match t.nums("health").as_deref() {
                Some([lo, hi]) => [*lo, *hi],
                _ => [0.0; 2],
            },
        }),
        rescue: g.str("rescue") == Some("field_held"),
        health: g.node("health").map(health_rules),
    }
}

/// `salary:` written as a table (rank, stat brackets, kills, health).
fn salary_table(n: &Node) -> SalaryTable {
    let t = Get(n);
    let pairs_of = |n: Option<&Node>| -> Vec<[f32; 2]> {
        n.and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .filter_map(|e| {
                let v: Vec<f32> = e.as_seq()?.iter().filter_map(|x| x.as_str()?.parse().ok()).collect();
                (v.len() == 2).then(|| [v[0], v[1]])
            })
            .collect()
    };
    SalaryTable {
        base: t.num("base").unwrap_or(0.0),
        rank: t.nums("rank").unwrap_or_default(),
        brackets: t.map("brackets").iter().map(|(k, v)| (k.clone(), pairs_of(Some(v)))).collect(),
        kills: pairs_of(t.node("kills")),
        max_health: pairs_of(t.node("max_health")),
    }
}

/// `generate:`: how a new recruit's statistics are rolled.
fn generate(n: &Node) -> Generate {
    let t = Get(n);
    Generate { rank_roll: t.nums("rank_roll").unwrap_or_default(), bonus: stat_gains(t, "bonus") }
}

/// Stat gains by rank: `stat: [..]` is the `add` list; `stat: {add, times}` scales it.
fn stat_gains(t: Get, key: &str) -> Vec<(String, Vec<f32>, Option<String>)> {
    let list =
        |n: &Node| -> Vec<f32> { n.as_seq().unwrap_or(&[]).iter().filter_map(|x| x.as_str()?.parse().ok()).collect() };
    let one = |(k, v): &(String, Node)| match v.as_seq() {
        Some(_) => (k.clone(), list(v), None),
        None => (k.clone(), Get(v).node("add").map(list).unwrap_or_default(), Get(v).str("times").map(str::to_string)),
    };
    t.map(key).iter().map(one).collect()
}

/// `health:`: hit points, healing and fitness to fly.
fn health_rules(n: &Node) -> HealthRules {
    let t = Get(n);
    HealthRules {
        max: t.node("max").map(|m| crate::content::behaviour::HealthRoll::parse(Get(m))).unwrap_or(
            crate::content::behaviour::HealthRoll { base: [100.0, 100.0], per_rank: [0.0, 0.0], rank_roll: Vec::new() },
        ),
        per_day: t.num("per_day").unwrap_or(1.0).max(0.0),
        in_medical: t.num("in_medical").unwrap_or(1.0).max(0.0),
        medical: t.str("medical").map(str::to_string),
        fly_from: t.qty("fly_from", Unit::Fraction).unwrap_or(1.0).clamp(0.0, 1.0),
    }
}
