//! What a campaign can own: `items:`, `hulls:`, `base_modules:` and `base_types:`.

use super::source::*;
use super::*;

/// Every `items:` definition. `scale` is `economy.cost_scale`, `sell_scale`
/// `economy.sell_scale`.
pub(super) fn items(src: &Source, scale: f32, sell_scale: f32, errors: &mut Vec<String>) -> Vec<Item> {
    of(src.defs, "items")
        .map(|(id, g)| Item {
            id: id.to_string(),
            name: name_of(g, id),
            kind: g.str("kind").unwrap_or("goods").to_string(),
            cost: g.num("cost").unwrap_or(0.0) * scale,
            sell_price: g.num("sell_price").unwrap_or(0.0) * sell_scale,
            prod_time: g.num("prod_time").unwrap_or(0.0),
            size: g.num("size").unwrap_or(1.0),
            requires: src.cond(src.req_text(g, &TECH).as_deref(), &format!("items.{id}.requires"), errors),
            rounds: g.num("rounds").unwrap_or(1.0).max(1.0) as u32,
            protection: protection_of(g.str("kind").unwrap_or("goods"), g).unwrap_or(0.0),
            mass: g.num("mass").unwrap_or(0.0),
            strategic_factor: g.num("strategic_factor").unwrap_or(1.0),
            endurance: hours(g, "endurance").unwrap_or(0.0),
            sensors: g.num("sensors").unwrap_or(0.0),
        })
        .collect()
}

/// A hull's `sockets:`: each layout's list of `<slot kind> <number from 1>` or `none`.
fn sockets(g: Get, id: &str, errors: &mut Vec<String>) -> Vec<(String, Ring)> {
    let mut out = Vec::new();
    for (layout, n) in g.map("sockets") {
        let mut points = Vec::new();
        for name in n.as_seq().unwrap_or(&[]).iter().filter_map(|x| x.as_str()) {
            let point = name.rsplit_once(' ').and_then(|(kind, n)| Some((kind.trim(), n.parse::<usize>().ok()?)));
            points.push(match point {
                Some((kind, n)) if n > 0 => Some((kind.to_string(), n - 1)),
                _ if name == "none" => None,
                _ => {
                    errors.push(format!("hulls.{id}.sockets.{layout}: '{name}' is not none or '<slot kind> <number>'"));
                    None
                }
            });
        }
        out.push((layout.clone(), points));
    }
    out
}

/// Every `hulls:` definition.
pub(super) fn hulls(src: &Source, scale: f32, errors: &mut Vec<String>) -> Vec<Hull> {
    of(src.defs, "hulls")
        .map(|(id, g)| {
            let mut slots: Vec<(String, u32)> = pairs(g, "slots").into_iter().map(|(k, v)| (k, v as u32)).collect();
            // The original's mount counts, read by inheritance.
            for (key, slot) in
                [("max_beam_weapons", "beam"), ("max_missile_weapons", "missile"), ("special_system_mounts", "special")]
            {
                if let (Some(n), false) = (g.num(key), slots.iter().any(|(k, _)| k == slot)) {
                    slots.push((slot.into(), n as u32));
                }
            }
            Hull {
                id: id.to_string(),
                name: g.str("name").map_or_else(|| crate::content::label(id), str::to_string),
                cost: g.num("cost").unwrap_or(0.0) * scale,
                prod_time: g.num("prod_time").unwrap_or(0.0),
                upkeep: g.num("upkeep").or_else(|| g.num("maint_cost")).unwrap_or(0.0) * scale,
                speed: g.num("speed").unwrap_or(1000.0).max(1.0),
                slots,
                sockets: sockets(g, id, errors),
                standard: g
                    .node("standard")
                    .map(|n| g.map("standard").iter().map(|(k, _)| (k.clone(), Get(n).list(k))).collect())
                    .unwrap_or_default(),
                requires: src.cond(src.req_text(g, &TECH).as_deref(), &format!("hulls.{id}.requires"), errors),
                mass: g.num("mass").unwrap_or(0.0),
                transport: g.bool("transport").unwrap_or(false),
            }
        })
        .collect()
}

/// Every `base_modules:` definition. `module_days` is `economy.module_time: days`.
pub(super) fn modules(src: &Source, scale: f32, module_days: bool, errors: &mut Vec<String>) -> Vec<ModuleDef> {
    of(src.defs, "base_modules")
        .map(|(id, g)| ModuleDef {
            id: id.to_string(),
            name: name_of(g, id),
            group: g.str("group").unwrap_or(id).to_string(),
            cost: g.num("cost").unwrap_or(0.0) * scale,
            build_time: hours(g, "build_time")
                .or_else(|| g.num("prod_time").filter(|_| module_days).map(|d| d * 24.0))
                .unwrap_or(72.0),
            maintenance: g.num("maintenance").unwrap_or(0.0) * scale,
            effects: pairs(g, "effects"),
            requires: src.cond(src.req_text(g, &TECH).as_deref(), &format!("base_modules.{id}.requires"), errors),
            on_destroyed: g
                .list("on_destroyed")
                .iter()
                .filter_map(|x| match x.as_str() {
                    "craft" => Some(Loss::Craft),
                    "pilots" => Some(Loss::Pilots),
                    "stock" => Some(Loss::Stock),
                    other => {
                        errors.push(format!("base_modules.{id}.on_destroyed: '{other}' is not craft, pilots or stock"));
                        None
                    }
                })
                .collect(),
            auto_resolve: crate::content::autoresolve::Weights::parse(g),
        })
        .collect()
}

/// Every `base_types:` definition.
pub(super) fn base_types(src: &Source, errors: &mut Vec<String>) -> Vec<BaseType> {
    of(src.defs, "base_types")
        .map(|(id, g)| BaseType {
            id: id.to_string(),
            name: name_of(g, id),
            cost: g.num("cost").unwrap_or(0.0),
            build_time: hours(g, "build_time").unwrap_or(168.0),
            max_bases: g.num("max_bases").unwrap_or(8.0) as u32,
            limits: pairs(g, "limits").into_iter().map(|(k, v)| (k, v as u32)).collect(),
            template: g.list("template"),
            sensor_range: g.num("sensor_range").unwrap_or(0.0),
            hangar: g.num("hangar").unwrap_or(0.0),
            quarters: g.num("quarters").unwrap_or(0.0),
            storage: g.num("storage").unwrap_or(0.0),
            placement: src.cond(g.str("placement"), &format!("base_types.{id}.placement"), errors),
            price_share: g.num("price_share").unwrap_or(0.0).max(0.0),
            hub_cost: g.num("hub_cost").unwrap_or(0.0),
            hull: g.num("hull").unwrap_or(0.0).max(0.0),
            repair_per_minute: g.node("repair").map(Get).and_then(|r| r.num("per_minute")).unwrap_or(0.0),
            repair_min_step: g.node("repair").map(Get).and_then(|r| r.num("min_step")).unwrap_or(0.0),
            repair_boost: g.node("repair").map(Get).map(|r| pairs(r, "boost")).unwrap_or_default(),
            strike_damage: g.num("strike_damage").unwrap_or(0.0),
            auto_resolve: crate::content::autoresolve::StationDef::parse(g),
            view: BaseView::parse(g),
            capital: CapitalDef::parse(g, hours),
        })
        .collect()
}
