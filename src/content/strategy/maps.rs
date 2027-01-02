//! The `maps:` and `star_classes:` sections.

use super::source::*;
use super::*;

/// Every `maps:` definition.
pub(super) fn maps(src: &Source, errors: &mut Vec<String>) -> Vec<MapDef> {
    of(src.defs, "maps").map(|(id, g)| map_def(id, g, errors)).collect()
}

/// One star map.
fn map_def(id: &str, g: Get, errors: &mut Vec<String>) -> MapDef {
    let at = format!("maps.{id}");
    let systems = map_systems(g, &at, errors);
    let (lanes, secret_lanes) = map_lanes(g, &at, &systems, errors);
    let kind = map_kind(g, &at, errors);
    let travel = match g.str("travel").unwrap_or("free") {
        "lanes" => Travel::Lanes,
        _ => Travel::Free,
    };
    let mut colour = |key: &str| match g.nums(key).as_deref() {
        None => None,
        Some([r, gr, b]) => Some([*r, *gr, *b, 1.0]),
        Some([r, gr, b, a]) => Some([*r, *gr, *b, *a]),
        Some(_) => {
            errors.push(format!("{at}.{key}: expected [r, g, b] or [r, g, b, a]"));
            None
        }
    };
    let reach_colour = colour("reach_colour").unwrap_or([0.07, 0.12, 0.0, 1.0]);
    let site_colour = colour("site_colour");
    MapDef {
        id: id.to_string(),
        kind,
        systems,
        lanes,
        secret_lanes,
        travel,
        uncharted: g.bool("uncharted").unwrap_or(false),
        unit_ly: g.num("unit_ly").unwrap_or(0.001),
        base_reach: g.num("base_reach").unwrap_or(0.0).max(0.0),
        base_in_radar: g.bool("base_in_radar").unwrap_or(false),
        box_clicks: g.bool("box_clicks").unwrap_or(false),
        name_list: g.bool("name_list").unwrap_or(false),
        lose_contacts: g.bool("lose_contacts").unwrap_or(false),
        reach_colour,
        site_colour,
        frontier: g.num("frontier").unwrap_or(0.0).max(0.0),
    }
}

/// The `systems:` of a fixed map.
fn map_systems(g: Get, at: &str, errors: &mut Vec<String>) -> Vec<SystemDef> {
    g.map("systems")
        .iter()
        .map(|(sid, n)| {
            let s = Get(n);
            let pos = s.nums("pos").unwrap_or_default();
            if pos.len() != 2 {
                errors.push(format!("{at}.systems.{sid}: pos: expected [x, y]"));
            }
            SystemDef {
                id: sid.clone(),
                name: s.str("name").unwrap_or(sid).to_string(),
                pos: [pos.first().copied().unwrap_or(0.0), pos.get(1).copied().unwrap_or(0.0)],
                class: s.str("class").unwrap_or("yellow").to_string(),
                hidden: s.bool("hidden").unwrap_or(false) || s.bool("secret").unwrap_or(false),
                secret: s.bool("secret").unwrap_or(false),
                habitable: s.bool("habitable"),
                bodies: s.list("bodies"),
                landmarks: s.node("landmarks").and_then(|n| n.as_seq()).unwrap_or(&[]).iter().map(landmark).collect(),
            }
        })
        .collect()
}

/// One of a system's `landmarks:`.
fn landmark(n: &crate::formats::yaml::Node) -> crate::content::strategy::Landmark {
    let g = Get(n);
    let c = g.nums("color").unwrap_or_default();
    let part = |i: usize| c.get(i).copied().unwrap_or(1.0);
    crate::content::strategy::Landmark {
        name: g.str("name").unwrap_or_default().to_string(),
        orbit: g.num("orbit").map_or(1, |n| n.max(1.0) as usize),
        icon: g.str("icon").unwrap_or("base").to_string(),
        color: [part(0), part(1), part(2)],
        text: g.str("text").unwrap_or_default().to_string(),
    }
}

/// The `lanes:`; each joins two of the map's systems. Second: which of them are `secret`.
fn map_lanes(g: Get, at: &str, systems: &[SystemDef], errors: &mut Vec<String>) -> (Vec<(String, String)>, Vec<usize>) {
    let mut lanes = Vec::new();
    let mut secret = Vec::new();
    for l in g.node("lanes").and_then(|n| n.as_seq()).unwrap_or(&[]) {
        let b = Get(l).list("between");
        match b.as_slice() {
            [a, c] if systems.iter().any(|s| &s.id == a) && systems.iter().any(|s| &s.id == c) => {
                if Get(l).bool("secret").unwrap_or(false) {
                    secret.push(lanes.len());
                }
                lanes.push((a.clone(), c.clone()))
            }
            _ => errors.push(format!("{at}.lanes: between needs two of the map's systems, found {b:?}")),
        }
    }
    (lanes, secret)
}

/// `kind:` and, for a generated map, what to generate it from.
fn map_kind(g: Get, at: &str, errors: &mut Vec<String>) -> MapKind {
    match g.str("kind").unwrap_or("fixed") {
        "fixed" => MapKind::Fixed,
        "generated" => {
            let size = g.nums("size").filter(|v| v.len() == 2).unwrap_or(vec![60000.0, 60000.0]);
            let count = match g.nums("systems") {
                Some(v) if v.len() == 2 => (v[0] as u32, v[1] as u32),
                _ => (g.num("systems").unwrap_or(30.0) as u32, g.num("systems").unwrap_or(30.0) as u32),
            };
            // `system_counts: {65: 11, 70: 10, …}`: counts and their weights.
            let count_table: Vec<(u32, f32)> = g
                .map("system_counts")
                .iter()
                .filter_map(|(k, n)| Some((k.trim().parse().ok()?, n.as_str()?.trim().parse().ok()?)))
                .collect();
            MapKind::Generated {
                size: [size[0], size[1]],
                count,
                count_table,
                names: g.list("names"),
                seed: g.num("seed").map(|s| s as u64),
                // `black_holes: n` or `[min, max]`.
                black_holes: match g.nums("black_holes").as_deref() {
                    Some([lo, _]) => *lo as u32,
                    _ => g.num("black_holes").unwrap_or(1.0) as u32,
                },
                black_holes_max: match g.nums("black_holes").as_deref() {
                    Some([lo, hi]) => hi.max(*lo) as u32,
                    _ => g.num("black_holes").unwrap_or(1.0) as u32,
                },
                black_hole_spacing: g.num("black_hole_spacing").unwrap_or(0.0),
            }
        }
        k => {
            errors.push(format!("{at}: kind: '{k}' is not fixed or generated"));
            MapKind::Fixed
        }
    }
}

/// Every `star_classes:` definition.
pub(super) fn star_classes(src: &Source) -> Vec<StarClass> {
    of(src.defs, "star_classes")
        .map(|(id, g)| {
            let c = g.nums("color").filter(|v| v.len() == 3).unwrap_or(vec![1.0, 0.9, 0.6]);
            StarClass {
                id: id.to_string(),
                color: [c[0], c[1], c[2]],
                weight: g.num("weight").unwrap_or(1.0),
                icon: g.str("icon").map(str::to_string),
                portrait: g.str("portrait").map(str::to_string),
                portrait_frames: g.num("portrait_frames").map_or(1, |v| v.max(1.0) as u32),
                planets: g.nums("planets").unwrap_or_default().iter().map(|&n| n.clamp(0.0, 255.0) as u8).collect(),
                habitable: g.bool("habitable").unwrap_or(false),
            }
        })
        .collect()
}
