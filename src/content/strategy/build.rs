//! [`StrategyDef::build`]: reads the sections in turn (one child module per group) and
//! puts the strategy layer together.

use super::source::*;
use super::*;
use super::{economy, hardware, maps, outposts, pilots, reports, research, start};

impl StrategyDef {
    /// Builds the strategy layer from the resolved definitions (`(section, id, node)`) and
    /// global sections. `None` when the campaign has no `start:` (no strategy layer).
    /// Problems are added to `errors`; `extra_names` are ids from elsewhere (factions,
    /// ship classes, missions) that expressions may also name; `scripts` are the packs'
    /// script files, for `script(...)` entries in action lists.
    pub fn build(
        defs: &[(&str, &str, &Node)],
        global: &dyn Fn(&str) -> Option<Node>,
        levels: &[String],
        extra_names: &[String],
        scripts: &script::stmt::Library,
        errors: &mut Vec<String>,
    ) -> Option<StrategyDef> {
        let start_node = global("start")?;
        // 1. The name table, before any expression is parsed.
        let names = name_table(defs, global, extra_names);
        // A name is looked up among the ids first, so an id spelt like a query would hide it:
        // `prisoners_lost` would silently mean the id's number, not how many there are.
        for q in script::campaign::QUERIES.iter().filter(|q| q.args.is_empty()) {
            if names.iter().any(|n| n == q.name) {
                errors.push(format!("the id '{0}' hides the campaign query '{0}': give it another name", q.name));
            }
        }
        let schema = script::campaign::schema(&names, levels);
        let src = Source::new(defs, global, schema);
        // 2. Maps and star classes.
        let maps = maps::maps(&src, errors);
        let star_classes = maps::star_classes(&src);
        // 3. Research.
        let research = research::topics(&src, errors);
        let research_model = research::model(&src, errors);
        // Outposts (RQ-S-04/05): the original's values are the defaults where it has them.
        let outposts = global("outposts").map(|n| outposts::outpost_rules(&n));
        let goodies = research::goodies(&src);
        // Money in the original's files is in thousands (`economy.cost_scale: 1000`), and
        // its module build times are days (`economy.module_time: days`).
        let economy = global("economy");
        let scale = economy.as_ref().and_then(|n| Get(n).num("cost_scale")).unwrap_or(1.0);
        // (What a sale brings may be written in whole money, as the original's is.)
        let sell_scale = economy.as_ref().and_then(|n| Get(n).num("sell_scale")).unwrap_or(scale);
        let module_days = economy.as_ref().and_then(|n| Get(n).str("module_time")) == Some("days");
        // 4. Items, hulls, modules, base types.
        let items = hardware::items(&src, scale, sell_scale, errors);
        let hulls = hardware::hulls(&src, scale, errors);
        let factory_fit = hardware::factory_fit(&src, &items, &hulls, errors);
        let modules = hardware::modules(&src, scale, module_days, errors);
        let base_types = hardware::base_types(&src, errors);
        let shipments = economy::shipments(&src);
        let speed_by_mass = economy::speed_by_mass(&src);
        let manufacture = economy::manufacture(&src);
        // 5. Raids, incomes, expenses.
        let raids = economy::raids(&src, errors);
        let salvage_fits = economy::item_fits(&src, "salvage_fits");
        let capture_fits = economy::item_fits(&src, "capture_fits");
        let captures = research::captures(&src, &items, errors);
        let alien_bases = crate::content::aliens::AlienBasesDef::parse(global("alien_bases").as_ref().map(Get));
        if let Some(a) = &alien_bases {
            a.check(&raids, &items, &goodies, errors);
        }
        economy::check_item_names(
            &[("salvage_fits", &salvage_fits), ("capture_fits", &capture_fits)],
            &raids,
            &research,
            &items,
            &goodies,
            errors,
        );
        let incomes = economy::flows(&src, "incomes", errors);
        let expenses = economy::flows(&src, "expenses", errors);
        // 6. Pilots and scores.
        let pilots = global("pilots").map(|n| pilots::pilot_rules(&n));
        let evaluations = economy::evaluations(&src, scripts, errors);
        let scores = economy::scores(&src);
        let debrief = debrief::DebriefDef::parse(global("debrief").as_ref().map(Get), &items, errors);
        let delivery = economy.as_ref().and_then(|n| hours(Get(n), "delivery")).unwrap_or(48.0);
        let salvage = economy.as_ref().and_then(|n| Get(n).num("salvage_per_kill")).unwrap_or(0.0);
        // 7. The start.
        let start = start::start(&start_node, &maps, errors);
        let visitors = VisitorsDef::parse(global("visitors"), &raids, errors);
        let raid_ids: Vec<String> = raids.iter().map(|r| r.id.clone()).collect();
        let start_map_id = start.map.clone();
        let Some(map) = maps.iter().find(|m| m.id == start.map).cloned() else {
            errors.push(format!("start.map: unknown map '{}'", start.map));
            return None;
        };
        let escalation =
            global("escalation").map(|n| crate::content::escalation::Escalation::read(&n)).unwrap_or_default();
        let topic_ids: Vec<String> = research.iter().map(|t| t.id.clone()).collect();
        escalation.check(extra_names, &topic_ids, errors);
        let def = StrategyDef {
            names,
            start,
            map,
            star_classes,
            research,
            research_model,
            outposts,
            manufacture,
            shipments,
            speed_by_mass,
            items,
            hulls,
            modules,
            hulks: hulks::parse(&src, &raids, &base_types, errors),
            base_types,
            raids,
            goodies,
            factory_fit,
            salvage_fits,
            capture_fits,
            captures,
            visitors,
            incomes,
            expenses,
            pilots,
            max_launch: global("launch")
                .as_ref()
                .and_then(|n| Get(n).num("max_craft"))
                .map_or(0, |v| v.max(0.0) as usize),
            max_grapplers: global("launch")
                .as_ref()
                .and_then(|n| Get(n).num("max_grapplers"))
                .map_or(3, |v| v.max(0.0) as usize),
            launch_empty: global("launch").as_ref().and_then(|n| Get(n).str("choose")) == Some("none"),
            order_limits: economy.as_ref().and_then(|n| Get(n).bool("order_limits")).unwrap_or(false),
            flights: economy::flight_rules(&src),
            pursuit: economy::pursuit(&src),
            tempo: economy::tempo(&src, errors),
            escalation,
            ambushes: economy::ambushes(&src, errors),
            veil: economy::veil(&src, errors),
            priorities: economy::priorities(&src, errors),
            alien_bases,
            auto_resolve: crate::content::autoresolve::AutoResolveDef::parse(global("auto_resolve").as_ref().map(Get)),
            craft_damage: crate::content::autoresolve::CraftDamage::parse(global("craft_damage").as_ref().map(Get)),
            debrief,
            scores,
            evaluations,
            delivery_loss: economy::share(economy.as_ref(), "delivery_loss", 0.0),
            dismantle_sells: economy.as_ref().and_then(|n| Get(n).bool("dismantle_sells")).unwrap_or(false),
            dismantle_refund: economy::share(economy.as_ref(), "dismantle", 0.5),
            parts_lost: economy.as_ref().and_then(|n| Get(n).bool("parts_lost")).unwrap_or(false),
            craft_equipment: economy::share(economy.as_ref(), "craft_equipment", 0.0),
            craft_sale: {
                let shares = economy.as_ref().map(|n| Get(n).list("craft_sale")).unwrap_or_default();
                let at = |k: usize| shares.get(k).and_then(|s| economy::percent(s)).unwrap_or(0.0);
                [at(0), at(1)]
            },
            defence_point: economy::share(economy.as_ref(), "defence_point", 0.15),
            repair_share: economy::share(economy.as_ref(), "repair", 0.5),
            delivery,
            salvage,
            clock: ClockDef::parse(global("clock").as_ref(), errors),
            words: crate::content::words::Words::parse(global("words").as_ref().map(Get)),
            story: crate::content::story::StoryDef::build(defs, global, &src.schema, &raid_ids, scripts, errors),
            logistics: logistics(&src, &start_map_id, errors),
            colony_ships: ColonyShipsDef::parse(global("colony_ships"), errors),
            probes: ProbesDef::parse(global("probes")),
            reports: reports::parse(&src, errors),
            prisoners: PrisonersDef::parse(global("prisoners"), errors),
            offers: Vec::new(), // (`offers::settle` hands them over)
        };
        def.check(errors);
        Some(def)
    }
}

/// Every id an expression may name, sorted and without repeats. `extra_names` are ids
/// from elsewhere (factions, ship classes, missions).
fn name_table(defs: &[Def], global: &dyn Fn(&str) -> Option<Node>, extra_names: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for s in DEF_SECTIONS.iter().chain(&crate::content::story::DEF_SECTIONS) {
        for (id, _) in of(defs, s) {
            names.push(id.to_string());
        }
    }
    // Logistics ids, and the map's systems and their feature tags (for `deposit`,
    // `feature`, `survey_known`, `owned`, `lane_distance`, … ).
    for s in crate::content::logistics::DEF_SECTIONS {
        for (id, _) in of(defs, s) {
            names.push(id.to_string());
        }
    }
    for (_, g) in of(defs, "maps") {
        for (sid, n) in g.map("systems") {
            names.push(sid.clone());
            names.extend(Get(n).list("features"));
        }
    }
    // Advice (`reports.advice.tips`), for told(x).
    names.extend(reports::tip_ids(global("reports")));
    // Campaign flags (`flags: [..]`) are names too, for flag(x).
    if let Some(fl) = global("flags") {
        names.extend(fl.as_seq().unwrap_or(&[]).iter().filter_map(|x| x.as_str().map(str::to_string)));
    }
    // And those that a finished topic, a story event or an intelligence entry sets.
    let answers = global("intelligence");
    let events = of(defs, "events").map(|(_, g)| g.0);
    for n in of(defs, "research").filter_map(|(_, g)| g.node("do")).chain(events).chain(answers.as_ref()) {
        flags_set(n, &mut names);
    }
    if let Some(sc) = global("scores") {
        names.extend(Get(&sc).0.as_map().unwrap_or(&[]).iter().map(|(k, _)| k.clone()));
    }
    names.extend(extra_names.iter().cloned());
    // Words with a meaning of their own in system queries: the candidate `system` of a
    // `placement:` condition, the `nearest_base`'s system, and `any` resource or site.
    names.extend(script::campaign::RESERVED.iter().map(|s| s.to_string()));
    names.sort();
    names.dedup();
    names
}

/// The flag of every `set_flag(<flag>)` written anywhere inside `n`.
fn flags_set(n: &Node, names: &mut Vec<String>) {
    let flag = n.as_str().and_then(|t| t.trim().strip_prefix("set_flag(")?.strip_suffix(')'));
    names.extend(flag.map(|f| f.trim().to_string()));
    n.as_seq().unwrap_or(&[]).iter().for_each(|x| flags_set(x, names));
    n.as_map().unwrap_or(&[]).iter().for_each(|(_, x)| flags_set(x, names));
}

/// The logistics rules, with each facility type's `placement:` parsed against the
/// campaign's names. `start_map_id` chooses whose systems are read.
fn logistics(
    src: &Source,
    start_map_id: &str,
    errors: &mut Vec<String>,
) -> Option<crate::content::logistics::LogisticsDef> {
    let defs = src.defs;
    // The chosen map's systems (their deposits and features), the hulls' and
    // topics' nodes in the same order as the lists above.
    let map_node = defs.iter().find(|(s, id, _)| *s == "maps" && *id == start_map_id).map(|(_, _, n)| *n);
    let systems: Vec<(String, Option<Node>)> = match map_node {
        Some(n) => Get(n).map("systems").iter().map(|(id, sn)| (id.clone(), Some(sn.clone()))).collect(),
        None => Vec::new(),
    };
    let hull_nodes: Vec<(&str, &Node)> = of(defs, "hulls").map(|(id, g)| (id, g.0)).collect();
    let item_nodes: Vec<(&str, &Node)> = of(defs, "items").map(|(id, g)| (id, g.0)).collect();
    let topic_nodes: Vec<(&str, &Node)> = of(defs, "research").map(|(id, g)| (id, g.0)).collect();
    let mut l = crate::content::logistics::LogisticsDef::build(
        defs,
        src.lookup,
        &systems,
        &hull_nodes,
        &item_nodes,
        &topic_nodes,
        errors,
    );
    // Placement conditions need the campaign's name table, so they are parsed
    // here: a facility type's own `placement:`, else its role's default rule.
    if let Some(l) = l.as_mut() {
        for ft in &mut l.facility_types {
            let own = of(defs, "facility_types").find(|(id, _)| *id == ft.id).and_then(|(_, g)| g.str("placement"));
            let text = own.unwrap_or(ft.role.default_placement());
            ft.placement = src.cond(Some(text), &format!("facility_types.{}.placement", ft.id), errors);
        }
    }
    l
}
