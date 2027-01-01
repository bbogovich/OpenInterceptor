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
            sell_floor: g.qty("sell_floor", Unit::Fraction).unwrap_or(0.0).max(0.0),
            sold: super::colony::actions(g, &format!("items.{id}"), "sold", errors),
            prod_time: g.num("prod_time").unwrap_or(0.0),
            labour: g.num("labour").unwrap_or(0.0).max(0.0) * scale,
            size: g.num("size").unwrap_or(1.0),
            requires: src.cond(src.req_text(g, &TECH).as_deref(), &format!("items.{id}.requires"), errors),
            rounds: g.num("rounds").unwrap_or(1.0).max(1.0) as u32,
            protection: protection_of(g.str("kind").unwrap_or("goods"), g).unwrap_or(0.0),
            // An engine's `Special` is its thrust in kN (the original's own comment says so).
            thrust: g
                .num("thrust")
                .or_else(|| g.num("special").filter(|_| g.str("kind") == Some("engine")))
                .unwrap_or(0.0),
            mass: g.num("mass").unwrap_or(0.0),
            strategic_factor: g.num("strategic_factor").unwrap_or(1.0),
            endurance: hours(g, "endurance").unwrap_or(0.0),
            range: g.num("range").unwrap_or(0.0).max(0.0) as u32,
            sensors: g.num("sensors").unwrap_or(0.0),
            study: g.bool("study").unwrap_or(false),
            off_lanes: g.bool("off_lanes").unwrap_or(false),
            speed: g.qty("speed", Unit::Fraction).unwrap_or(0.0).max(-0.9),
            shows: g.str("shows").map(str::to_string),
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
                labour: g.num("labour").unwrap_or(0.0).max(0.0) * scale,
                upkeep: g.num("upkeep").or_else(|| g.num("maint_cost")).unwrap_or(0.0) * scale,
                speed: g.num("speed").unwrap_or(1000.0).max(1.0),
                slots,
                fixed: g.list("fixed"),
                sockets: sockets(g, id, errors),
                standard: g
                    .node("standard")
                    .map(|n| g.map("standard").iter().map(|(k, _)| (k.clone(), Get(n).list(k))).collect())
                    .unwrap_or_default(),
                factory: g
                    .node("factory")
                    .map(|n| {
                        let ranks = |k: &str| Get(n).nums(k).unwrap_or_default().iter().map(|x| *x as u32).collect();
                        g.map("factory").iter().map(|(k, _)| (k.clone(), ranks(k))).collect()
                    })
                    .unwrap_or_default(),
                requires: src.cond(src.req_text(g, &TECH).as_deref(), &format!("hulls.{id}.requires"), errors),
                mass: g.num("mass").unwrap_or(0.0),
                transport: g.bool("transport").unwrap_or(false) || g.bool("grappler").unwrap_or(false),
                grappler: g.bool("grappler").unwrap_or(false),
                range: g.num("range").unwrap_or(0.0).max(0.0) as u32,
                endurance: hours(g, "endurance").unwrap_or(0.0).max(0.0),
            }
        })
        .collect()
}

/// `factory_fit: {<slot kind>: [<item>, …]}`, best first, and a check of the hulls' `factory:`
/// against it.
pub(super) fn factory_fit(
    src: &Source,
    items: &[Item],
    hulls: &[Hull],
    errors: &mut Vec<String>,
) -> Vec<(String, Vec<usize>)> {
    let node = src.global("factory_fit");
    let mut out: Vec<(String, Vec<usize>)> = Vec::new();
    for (kind, list) in node.as_ref().and_then(|n| n.as_map()).unwrap_or(&[]) {
        let mut found = Vec::new();
        for name in list.as_seq().unwrap_or(&[]).iter().filter_map(|n| n.as_str()) {
            match items.iter().position(|i| i.id == name) {
                // A hard point only takes its own kind.
                Some(i) if items[i].kind == *kind => found.push(i),
                Some(i) => errors.push(format!("factory_fit.{kind}: '{name}' is a {}", items[i].kind)),
                None => errors.push(format!("factory_fit.{kind}: no item '{name}'")),
            }
        }
        if !found.is_empty() {
            out.push((kind.clone(), found));
        }
    }
    for h in hulls {
        for (kind, ranks) in &h.factory {
            let points = h.slots.iter().find(|(k, _)| k == kind).map_or(0, |(_, n)| *n as usize);
            if ranks.len() > points {
                errors.push(format!("hulls.{}.factory.{kind}: {} entries for {points} hard points", h.id, ranks.len()));
            }
            if !out.iter().any(|(k, _)| k == kind) {
                errors.push(format!("hulls.{}.factory.{kind}: factory_fit names no {kind}", h.id));
            }
        }
    }
    out
}

/// Every `base_modules:` definition. `module_days` is `economy.module_time: days`.
pub(super) fn modules(src: &Source, scale: f32, module_days: bool, errors: &mut Vec<String>) -> Vec<ModuleDef> {
    let mut modules: Vec<ModuleDef> = of(src.defs, "base_modules")
        .map(|(id, g)| ModuleDef {
            id: id.to_string(),
            name: name_of(g, id),
            group: g.str("group").unwrap_or(id).to_string(),
            cost: g.num("cost").unwrap_or(0.0) * scale,
            build_time: hours(g, "build_time")
                .or_else(|| g.num("prod_time").filter(|_| module_days).map(|d| d * 24.0))
                .unwrap_or(72.0),
            upgrades: g.str("upgrades").map(str::to_string),
            upgrade_cost: g.num("upgrade_cost").map_or(-1.0, |c| c.max(0.0) * scale),
            upgrade_time: hours(g, "upgrade_time").unwrap_or(-1.0),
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
        .collect();
    // An upgrade costs, where its keys say nothing, the difference of the two prices, and
    // takes as long as building it. (Below 0 stands for "not said" until here.)
    for k in 0..modules.len() {
        let Some(old) = modules[k].upgrades.clone() else { continue };
        let Some(cost) = modules.iter().find(|m| m.id == old && m.id != modules[k].id).map(|m| m.cost) else {
            errors.push(format!("base_modules.{}.upgrades: '{old}' is no other module", modules[k].id));
            modules[k].upgrades = None;
            continue;
        };
        let m = &mut modules[k];
        if m.upgrade_cost < 0.0 {
            m.upgrade_cost = (m.cost - cost).max(0.0);
        }
        if m.upgrade_time < 0.0 {
            m.upgrade_time = m.build_time;
        }
    }
    modules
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
            replaces: g.list("replaces"),
            template: g.list("template"),
            prefer: g.list("prefer"),
            sensor_range: g.num("sensor_range").unwrap_or(0.0),
            hangar: g.num("hangar").unwrap_or(0.0),
            quarters: g.num("quarters").unwrap_or(0.0),
            storage: g.num("storage").unwrap_or(0.0),
            storage_limited: g.bool("storage_limited").unwrap_or(false),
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
