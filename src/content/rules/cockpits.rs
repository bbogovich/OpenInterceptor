//! The `cockpits:` section: pictures or 3D models, and where the instruments go.

use super::*;
use std::collections::HashMap;

/// Every cockpit that has an image or a model.
pub(super) fn cockpits(resolved: &Resolved, errors: &mut Vec<String>) -> Vec<CockpitDef> {
    let mut cockpits = Vec::new();
    for (_, id, e) in resolved.of("cockpits") {
        let g = Get(&e.node);
        let image = g.str("image").filter(|i| !i.eq_ignore_ascii_case("none")).map(str::to_string);
        let model = g.str("model").map(str::to_string);
        if image.is_none() && model.is_none() {
            errors.push(format!("{}: cockpits.{id}: a cockpit needs an image, a model, or both", e.origin));
            continue;
        }
        let instruments = instruments(g);
        let anchors = anchors(g);
        let design = match g.nums("design") {
            Some(v) if v.len() == 2 && v[0] > 0.0 && v[1] > 0.0 => [v[0], v[1]],
            _ => [640.0, 480.0],
        };
        let offset = match g.nums("model_offset") {
            Some(v) if v.len() == 3 => [v[0], v[1], v[2]],
            _ => [0.0; 3],
        };
        let wide = wide_fill(g);
        let ship_status = ship_status(g, id, errors);
        let art = super::art::cockpit_art(g, id, errors);
        let gauges = super::art::gauges(g, id, errors);
        let hide = g
            .node("hide")
            .and_then(crate::formats::yaml::Node::as_seq)
            .map(|l| l.iter().filter_map(|n| n.as_str().map(str::to_ascii_lowercase)).collect())
            .unwrap_or_default();
        cockpits.push(CockpitDef {
            ship_status,
            art,
            gauges,
            breaks: breaks(g, id, errors),
            hide,
            wide,
            image,
            image_pack: e.pack,
            design,
            model,
            model_offset: offset,
            model_scale: g.num("model_scale").unwrap_or(1.0),
            overhead: g.node("overhead").map(Get).and_then(|o| {
                Some(Overhead {
                    model: o.str("model")?.to_string(),
                    rise: o.num("rise").unwrap_or(0.0).max(0.0),
                    tuck: o.num("tuck").unwrap_or(0.0).max(0.0),
                    slide: o.qty("slide", Unit::Time).unwrap_or(0.4).max(0.0),
                })
            }),
            instruments,
            anchors,
            id: id.clone(),
        });
    }
    cockpits
}

/// `instruments:`: name to rectangle on the cockpit picture.
fn instruments(g: Get) -> HashMap<String, [f32; 4]> {
    g.map("instruments")
        .iter()
        .filter_map(|(k, _)| Some((k.to_ascii_lowercase(), rect(g.node("instruments")?, k)?)))
        .collect()
}

/// `breaks:`: instrument name to the hull shares at which it takes another step, largest first.
fn breaks(g: Get, id: &str, errors: &mut Vec<String>) -> HashMap<String, Vec<f32>> {
    let mut out = HashMap::new();
    for (name, node) in g.map("breaks") {
        let list = node.as_seq().unwrap_or_default();
        let share = |n: &crate::formats::yaml::Node| crate::content::schema::quantity(n.as_str()?, Unit::Fraction).ok();
        let mut steps: Vec<f32> = list.iter().filter_map(share).collect();
        if steps.is_empty() || steps.len() != list.len() || steps.iter().any(|s| !(0.0..=1.0).contains(s)) {
            errors.push(format!("cockpit {id}: breaks.{name} needs a list of hull shares, e.g. [70%, 40%]"));
            continue;
        }
        steps.sort_by(|a, b| b.total_cmp(a));
        out.insert(name.to_ascii_lowercase(), steps);
    }
    out
}

/// `anchors:`: name to surface in a cockpit model.
fn anchors(g: Get) -> HashMap<String, Anchor> {
    g.map("anchors")
        .iter()
        .filter_map(|(k, v)| {
            let a = Get(v);
            let at = a.nums("at")?;
            let normal = a.nums("normal")?;
            let size = a.nums("size")?;
            (at.len() == 3 && normal.len() == 3 && size.len() == 2).then(|| {
                (
                    k.to_ascii_lowercase(),
                    Anchor {
                        at: [at[0], at[1], at[2]],
                        normal: [normal[0], normal[1], normal[2]],
                        size: [size[0], size[1]],
                    },
                )
            })
        })
        .collect()
}

/// `wide:`: what fills the sides of a screen wider than the cockpit.
fn wide_fill(g: Get) -> WideFill {
    match g.node("wide").map(Get) {
        Some(w) => WideFill {
            blackout: w.str("blackout").is_some_and(|b| b == "true" || b == "yes"),
            color: rgb(w, "color", [0.0, 0.0, 0.0]),
            from: w.num("from").unwrap_or(0.0).max(0.0),
            left: w.str("left").map(str::to_string),
            right: w.str("right").map(str::to_string),
        },
        None => WideFill::default(),
    }
}

/// `ship_status:`: how the own-ship shield display is drawn.
fn ship_status(g: Get, id: &str, errors: &mut Vec<String>) -> ShipStatusLook {
    match g.node("ship_status").map(Get) {
        Some(s) => {
            let d = ShipStatusLook::default();
            let rings = match s.nums("rings") {
                Some(v) if v.len() == 3 && v.iter().all(|r| *r > 0.0) => [v[0], v[1], v[2]],
                Some(_) => {
                    errors.push(format!("cockpit {id}: ship_status.rings needs three positive radii"));
                    d.rings
                }
                None => d.rings,
            };
            ShipStatusLook {
                layers: s.str("show").is_some_and(|m| m.eq_ignore_ascii_case("layers")),
                rings,
                width: s.num("width").unwrap_or(d.width).max(0.0),
                tilt: s.num("tilt").unwrap_or(d.tilt),
                arc: s.num("arc").unwrap_or(d.arc).clamp(0.0, 180.0),
                craft: s.num("craft").unwrap_or(d.craft).max(0.0),
                craft_art: match s.nums("craft_art") {
                    Some(v) if v.len() == 4 && v[2] > 0.0 && v[3] > 0.0 => Some([v[0], v[1], v[2], v[3]]),
                    Some(_) => {
                        errors.push(format!("cockpit {id}: ship_status.craft_art needs [x, y, w, h]"));
                        None
                    }
                    None => None,
                },
            }
        }
        None => ShipStatusLook::default(),
    }
}
