//! `start:`: how a new campaign begins.

use super::source::pairs;
use super::*;

/// The start. `maps` supplies the default map: the first one.
pub(super) fn start(node: &Node, maps: &[MapDef], errors: &mut Vec<String>) -> Start {
    let s = Get(node);
    Start {
        date: s.str("date").and_then(Date::parse).unwrap_or_else(|| {
            errors.push("start.date: expected YYYY-MM-DD".into());
            Date { year: 2100, month: 1, day: 1 }
        }),
        money: s.num("money").unwrap_or(0.0),
        map: s
            .str("map")
            .map(str::to_string)
            .or_else(|| maps.first().map(|m: &MapDef| m.id.clone()))
            .unwrap_or_default(),
        bases: s
            .node("bases")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .map(|b| {
                let b = Get(b);
                StartBase {
                    base_type: b.str("type").unwrap_or("").to_string(),
                    system: b.str("system").unwrap_or("").to_string(),
                    name: b.str("name").unwrap_or("Base").to_string(),
                    modules: b.list("modules"),
                }
            })
            .collect(),
        craft: s
            .node("craft")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .map(|c| {
                let c = Get(c);
                StartCraft {
                    hull: c.str("hull").unwrap_or("").to_string(),
                    base: c.num("base").unwrap_or(0.0) as usize,
                    count: c.num("count").unwrap_or(1.0) as u32,
                }
            })
            .collect(),
        pilots: s.num("pilots").unwrap_or(0.0) as u32,
        research: s.list("research"),
        stock: pairs(s, "stock").into_iter().map(|(k, v)| (k, v as u32)).collect(),
        materials: pairs(s, "materials"),
        clustered: s.bool("clustered").unwrap_or(false),
    }
}
