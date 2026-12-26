//! The rows of the panel's tabs: one function for each tab, building its list from the
//! campaign. [`StrategyScreen::rows`](super::StrategyScreen) picks the one for the open tab.

use super::*;

/// The player's bases, then the types that can be built at the chosen system.
pub(super) fn bases(c: &mut Campaign, def: &StrategyDef, base: usize, system: Option<usize>) -> Vec<Row> {
    let mut rows = Vec::new();
    for (i, b) in c.bases.clone().iter().enumerate() {
        let building = b.modules.iter().filter(|m| m.ready_at > c.hours).count();
        let research = b.research.map(|t| def.research[t].name.clone()).unwrap_or("nothing".into());
        let mark = if i == base { "*" } else { " " };
        let state = if b.ready_at > c.hours { " (under construction)".to_string() } else { String::new() };
        let max = def.base_types[b.base_type].hull;
        let hull = if max > 0.0 { format!("; hull {:.0}/{max:.0}", b.hull) } else { String::new() };
        rows.push(Row::new(
            format!(
                "{mark} {} - {}{state}: {} modules ({building} building); researching {research}{hull}",
                b.name,
                c.systems[b.system].name,
                b.modules.len()
            ),
            Act::SelectBase(i),
        ));
    }
    let free = |s: &usize| !c.bases.iter().any(|b| b.system == *s && b.ship.is_none()) && c.base_in_reach(def, *s);
    if let Some(s) = system.filter(free) {
        for (t, bt) in def.base_types.iter().enumerate().filter(|(_, t)| t.capital.is_none()) {
            let price = c.base_price(def, t);
            rows.push(Row::new(
                format!("Build a {} at {} ({})", bt.name, c.systems[s].name, money(price)),
                Act::NewBase(t, s),
            ));
        }
    } else {
        rows.push(Row::new("(choose a system without a base on the map to build one there)".into(), Act::None));
    }
    rows
}

/// What the base is researching and what it could.
pub(super) fn research(c: &mut Campaign, def: &StrategyDef, base: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    if let Some(b) = c.bases.get(base) {
        let now = b.research.map(|t| def.research[t].name.clone()).unwrap_or("nothing".into());
        rows.push(Row::new(format!("{} is researching: {now}", b.name), Act::None));
    }
    for t in c.researchable(def) {
        let pct = 100.0 * c.progress[t] / def.research[t].size;
        rows.push(Row::new(
            format!("{} - {:.0}% ({} units)", def.research[t].name, pct, def.research[t].size),
            Act::Research(t),
        ));
    }
    let done: Vec<&str> =
        (0..def.research.len()).filter(|&t| c.known[t]).map(|t| def.research[t].name.as_str()).collect();
    rows.push(Row::new(format!("Known: {}", done.join(", ")), Act::None));
    rows
}

/// The modules that can be built, then those of the current base.
pub(super) fn build(c: &mut Campaign, def: &StrategyDef, base: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    for (m, md) in def.modules.iter().enumerate() {
        if c.available(def, &format!("modules.{}", md.id)) {
            let (cost, time) = c.module_price(def, base, m);
            let what = if c.module_to_upgrade(def, base, m).is_some() { "upgrade" } else { md.group.as_str() };
            rows.push(Row::new(
                format!("{} - {}, {:.0} days ({what})", md.name, money(cost as f64), time / 24.0),
                Act::Build(m),
            ));
        }
    }
    if let Some(b) = c.bases.get(base) {
        for (mi, m) in b.modules.iter().enumerate() {
            let left = (m.ready_at - c.hours) / 24.0;
            let name = &def.modules[m.module].name;
            // A wreck offers its repair first; dismantling stays a button of its own.
            if m.wrecked {
                let cost = def.modules[m.module].cost * def.repair_share;
                rows.push(
                    Row::new(format!("   {name}: wrecked (repair {})", money(cost as f64)), Act::Repair(mi))
                        .with("Dismantle", Act::Dismantle(mi)),
                );
                continue;
            }
            let state = match m.upgrade {
                Some((to, at)) => {
                    format!("working; {} in {:.1} days", def.modules[to].name, (at - c.hours) / 24.0)
                }
                None if left > 0.0 => format!("building, {left:.1} days"),
                None => "working".into(),
            };
            rows.push(Row::new(format!("   {name}: {state}"), Act::Dismantle(mi)));
        }
        if c.bases.len() > 1 {
            rows.push(Row::new(format!("{}: the whole base", b.name), Act::DismantleBase));
        }
        if let (Some(cap), used) = c.storage(def, base) {
            rows.push(Row::new(format!("Store: {used:.0} of {cap:.0} used"), Act::None));
        }
        let room = c.quarters(def);
        if room > 0 {
            rows.push(Row::new(format!("Quarters: room for {room} pilots"), Act::None));
        }
    }
    rows
}

/// What can be bought: items and craft.
pub(super) fn market(c: &mut Campaign, def: &StrategyDef, base: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    // (`order` rows: the management screens' form takes their quantities.)
    for (i, it) in def.items.iter().enumerate() {
        if it.cost > 0.0 && Campaign::sold_ready(def, Product::Item(i)) && c.available(def, &format!("items.{}", it.id))
        {
            rows.push(
                Row::new(
                    format!("{} - {} (have {})", it.name, money(it.cost as f64), c.stock_of(i)),
                    Act::Buy(Product::Item(i), 1),
                )
                .with("Buy 5", Act::Buy(Product::Item(i), 5))
                .with("Sell 1", Act::Sell(i))
                .order(Product::Item(i))
                .cells(vec![
                    it.name.clone(),
                    format!("{}", it.size),
                    money(it.cost as f64),
                    c.stock_at(base, i).to_string(),
                ]),
            );
        }
    }
    for (h, hu) in def.hulls.iter().enumerate() {
        if Campaign::sold_ready(def, Product::Hull(h)) && c.available(def, &format!("hulls.{}", hu.id)) {
            rows.push(
                Row::new(
                    format!("{} (craft) - {}", crate::content::label(&hu.id), money(hu.cost as f64)),
                    Act::Buy(Product::Hull(h), 1),
                )
                .order(Product::Hull(h))
                .cells(vec![
                    format!("{} (craft)", crate::content::label(&hu.id)),
                    String::new(),
                    money(hu.cost as f64),
                ]),
            );
        }
    }
    rows
}

/// What the base can make, and its production queue.
pub(super) fn factory(c: &mut Campaign, def: &StrategyDef, base: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    // The outposts' technicians do the work, or the base's own workshops.
    let head = match &def.manufacture {
        Some(m) => format!("Production: {:.0} technicians at the outposts", c.technicians(m)),
        None => {
            let rate = c.effect(def, base.min(c.bases.len().saturating_sub(1)), "production_rate");
            if rate > 0.0 {
                "TIME: for one, with all of this base's workshops on it".to_string()
            } else {
                "No workshop at work here: build one, and what is ordered gets made".to_string()
            }
        }
    };
    rows.push(Row::new(head, Act::None));
    // Where nothing made can be bought the list has the market's columns (size, price); else
    // what making one costs, and how long it takes.
    let priced = def.manufacture.as_ref().is_some_and(|m| m.exclusive);
    let middle = |c: &Campaign, p: Product, size: String, cost: f32| match priced {
        true => [size, money(cost as f64)],
        false => [making::cost_cell(def, p), making::time_cell(c, def, base, p)],
    };
    for (i, it) in def.items.iter().enumerate() {
        if it.prod_time > 0.0 && c.available(def, &format!("items.{}", it.id)) {
            rows.push(
                Row::new(making::line(c, def, base, Product::Item(i)), Act::Make(Product::Item(i), 1))
                    .with("Make 5", Act::Make(Product::Item(i), 5))
                    .order(Product::Item(i))
                    .cells({
                        let [a, b] = middle(c, Product::Item(i), format!("{}", it.size), it.cost);
                        vec![it.name.clone(), a, b, c.stock_at(base, i).to_string()]
                    })
                    .detail(making::needs(c, def, base, Product::Item(i))),
            );
        }
    }
    for (h, hu) in def.hulls.iter().enumerate() {
        if hu.prod_time > 0.0 && c.available(def, &format!("hulls.{}", hu.id)) {
            rows.push(
                Row::new(making::line(c, def, base, Product::Hull(h)), Act::Make(Product::Hull(h), 1))
                    .order(Product::Hull(h))
                    .cells({
                        let [a, b] = middle(c, Product::Hull(h), String::new(), hu.cost);
                        vec![format!("{} (craft)", crate::content::label(&hu.id)), a, b]
                    })
                    .detail(making::needs(c, def, base, Product::Hull(h))),
            );
        }
    }
    if let Some(b) = c.bases.get(base) {
        for (ji, j) in b.jobs.iter().enumerate() {
            let what = match j.product {
                Product::Item(i) => def.items[i].name.clone(),
                Product::Hull(h) => def.hulls[h].name.clone(),
                Product::Pilot(_) => "pilot".into(),
            };
            let row = Row::new(
                format!("   queued: {} x {what} ({})", j.count, making::progress(c, def, base, ji)),
                if ji > 0 { Act::RaiseJob(ji) } else { Act::None },
            );
            let row = row.with("Cancel", Act::CancelJob(ji));
            rows.push(match &def.priorities {
                Some(_) => row.with("Priority", Act::NextPriority(ji)),
                None => row,
            });
        }
    }
    rows
}

/// The craft, each with its pilot, fit and damage.
fn hangar_craft(c: &Campaign, def: &StrategyDef) -> Vec<Row> {
    let mut rows = Vec::new();
    for (k, cr) in c.craft.iter().enumerate() {
        let pilot = c.flown_by(def, k, "no pilot");
        let state = if cr.away.is_some() { " (away)" } else { "" };
        let fit: Vec<&str> = cr.fit.iter().map(|(_, i)| def.items[*i].name.as_str()).collect();
        let fit = if fit.is_empty() { "standard fit".to_string() } else { fit.join(", ") };
        // Its battle damage (`craft_damage`, #134): hull and the weakest shield
        // and armour, as percentages.
        let condition = match cr.condition {
            Some(v) => format!(
                "; hull {:.0}%, shields {:.0}%, armour {:.0}%",
                v[0] * 100.0,
                v[1].min(v[2]) * 100.0,
                v[3].min(v[4]) * 100.0
            ),
            None => String::new(),
        };
        rows.push(
            Row::new(
                format!("{} at {} - {pilot}{state} [{fit}]{condition}", cr.name, c.bases[cr.base].name),
                Act::AssignPilot(k),
            )
            .with("Fit best", Act::FitBest(k))
            .cells(vec![cr.name.clone(), pilot, format!("{}{}", c.bases[cr.base].name, state)]),
        );
    }
    rows
}

/// The pilots, each with rank, record, state and stats.
fn hangar_pilots(c: &Campaign, def: &StrategyDef) -> Vec<Row> {
    let mut rows = Vec::new();
    let can_train = def.pilots.as_ref().is_some_and(|r| r.train_gain > 0.0);
    for (pi, p) in c.pilots.iter().enumerate() {
        let rank = def
            .pilots
            .as_ref()
            .and_then(|r| r.ranks.get(Campaign::rank(def, p)))
            .map(|r| r.0.clone())
            .unwrap_or_default();
        let state = match p.state {
            PilotState::Ready => "ready".to_string(),
            PilotState::Injured(h) => format!("injured, {:.0} days", (h - c.hours) / 24.0),
            PilotState::Dead => "killed".into(),
            PilotState::Arriving => "on the way".into(),
        };
        let training = if p.training { ", training" } else { "" };
        // Their stats, by the campaign's stat names: flying 52, gunnery 40 …
        let stats: Vec<String> = def
            .pilots
            .as_ref()
            .map(|r| r.stats.iter().zip(&p.stats).map(|((n, _), v)| format!("{n} {v:.0}")).collect())
            .unwrap_or_default();
        let training = format!("{training} ({})", stats.join(", "));
        let mut row = Row::new(
            format!("   {rank} {} - {} kills, {} missions, {state}{training}", p.name, p.kills, p.missions),
            if can_train && p.state != PilotState::Dead { Act::Train(pi, !p.training) } else { Act::None },
        );
        if p.state != PilotState::Dead {
            row = row.with("Dismiss", Act::Dismiss(pi));
        }
        rows.push(row);
    }
    rows
}

/// The recruits on offer.
fn hangar_recruits(c: &Campaign, def: &StrategyDef) -> Vec<Row> {
    let mut rows = Vec::new();
    let fee = def.pilots.as_ref().map_or(0.0, |p| p.recruit_fee);
    for (i, p) in c.recruits.iter().enumerate() {
        let stats: Vec<String> = p.stats.iter().map(|s| format!("{s:.0}")).collect();
        rows.push(Row::new(format!("Hire {} ({}) - {}", p.name, stats.join("/"), money(fee as f64)), Act::Hire(i)));
    }
    rows
}

/// The hangar: the craft, the pilots and the recruits.
pub(super) fn hangar(c: &Campaign, def: &StrategyDef) -> Vec<Row> {
    let mut rows = hangar_craft(c, def);
    rows.extend(hangar_pilots(c, def));
    rows.extend(hangar_recruits(c, def));
    rows
}

/// The contacts on the sensors.
pub(super) fn contacts(c: &Campaign, def: &StrategyDef) -> Vec<Row> {
    let mut rows = Vec::new();
    for k in c.contacts.iter().filter(|k| k.detected) {
        let to = k.target_base.map(|b| format!(" -> {}", c.bases[b].name)).unwrap_or_default();
        // A contact fought off-screen offers to join its battle (RQ-C-21).
        let row = if c.fighting(k.id) {
            Row::new(format!("{}{to} - battle in progress", def.raids[k.raid].name), Act::JoinBattle(k.id))
        } else {
            Row::new(format!("{}{to}", def.raids[k.raid].name), Act::Intercept(k.id))
        };
        rows.push(row);
    }
    if rows.is_empty() {
        rows.push(Row::new("No contacts on the sensors".into(), Act::None));
    }
    rows
}

/// The supply chain: what can be done at the chosen system, the facilities and stores.
pub(super) fn logistics(c: &Campaign, def: &StrategyDef, base: usize, system: Option<usize>) -> Vec<Row> {
    let mut rows = Vec::new();
    match &def.logistics {
        None => rows.push(Row::new("This campaign has no supply chain".into(), Act::None)),
        Some(l) => {
            // The standing order for hired escorts, where the campaign has them for hire.
            if let Some(fee) = l.escort_fee {
                let on = c.logistics.hire_escorts;
                let state = if on { "hired for every convoy" } else { "none hired" };
                let text = format!("Convoy escorts: {state} ({} each)", money(fee as f64));
                rows.push(Row::new(text, Act::HireEscorts(!on)));
            }
            match system {
                Some(s) => {
                    if !c.logistics.surveyed[s] {
                        rows.push(Row::new(
                            format!("Survey {} from {}", c.systems[s].name, c.bases[base].name),
                            Act::Survey(s),
                        ));
                    }
                    for (t, ft) in l.facility_types.iter().enumerate() {
                        let why = c.facility_allowed(def, t, s).err().map(|e| format!(" ({e})")).unwrap_or_default();
                        rows.push(Row::new(
                            format!("Build a {} at {} - {}{why}", ft.name, c.systems[s].name, money(ft.cost as f64)),
                            Act::BuildFacility(t, s),
                        ));
                    }
                }
                None => {
                    rows.push(Row::new("(choose a system on the map to survey it or build there)".into(), Act::None))
                }
            }
            for (f, fac) in c.logistics.facilities.iter().enumerate() {
                let ft = &l.facility_types[fac.ftype];
                let state = if fac.ready_at > c.hours {
                    let stage = c
                        .construction_stage(l, f)
                        .map(|st| format!(", stage {} of {}", st + 1, l.stages.len()))
                        .unwrap_or_default();
                    format!("building{stage}, {:.1} days", (fac.ready_at - c.hours) / 24.0)
                } else {
                    let goods: Vec<String> =
                        fac.store.iter().map(|(g, a)| format!("{a:.0} {}", l.goods_name(g))).collect();
                    if goods.is_empty() {
                        "store empty".into()
                    } else {
                        goods.join(", ")
                    }
                };
                let project = fac
                    .project
                    .map(|(t, started)| {
                        format!(
                            "; researching {}{}",
                            def.research[t].name,
                            if started { "" } else { " (awaiting materials)" }
                        )
                    })
                    .unwrap_or_default();
                rows.push(Row::new(
                    format!("{} at {}: {state}{project}", ft.name, c.systems[fac.system].name),
                    Act::None,
                ));
                if ft.role == crate::content::logistics::Role::Research
                    && fac.project.is_none()
                    && fac.ready_at <= c.hours
                {
                    for (t, st) in l.station_topics.iter().enumerate() {
                        if st.as_ref().is_some_and(|st| st.lab == ft.id) && !c.known[t] {
                            rows.push(Row::new(
                                format!("   Research {} here", def.research[t].name),
                                Act::StationResearch(f, t),
                            ));
                        }
                    }
                }
            }
            if let Some(b) = c.logistics.base_goods.get(base).filter(|g| !g.is_empty()) {
                let goods: Vec<String> = b.iter().map(|(g, a)| format!("{a:.0} {}", l.goods_name(g))).collect();
                rows.push(Row::new(format!("{} store: {}", c.bases[base].name, goods.join(", ")), Act::None));
            }
            rows.push(Row::new(
                format!(
                    "{} orders open, {} convoys under way, {} survey ships out",
                    c.logistics.orders.len(),
                    c.logistics.convoys.len(),
                    c.logistics.surveys.len()
                ),
                Act::None,
            ));
        }
    }
    rows
}

/// The rival's plans, relations and the databank.
pub(super) fn archive(c: &mut Campaign, def: &StrategyDef) -> Vec<Row> {
    let mut rows = Vec::new();
    // The rival's plans as far as intelligence knows, relations, then entries.
    for (p, plan) in def.story.plans.iter().enumerate() {
        if c.story.plan_started[p] {
            let pct = c.story.plan_progress(def, p) * 100.0;
            rows.push(Row::new(format!("Rival plan '{}': {pct:.0}% built", plan.id), Act::None));
        }
    }
    if let Some(r) = &def.story.relations {
        for (f, v) in &c.story.standing {
            rows.push(Row::new(format!("{f}: {} ({v:+.0})", r.stance(*v)), Act::None));
        }
    }
    rows.push(Row::new(
        format!("Rival aggression x{:.2}; battles won {}", c.story.aggression, c.story.battles_won),
        Act::None,
    ));
    // The databank: the topics researched, then the encyclopaedia (D-26).
    for t in (0..def.research.len()).filter(|&t| c.known[t]) {
        let r = &def.research[t];
        rows.push(Row::new(format!("{}: {}", r.name, r.description), Act::None));
    }
    for (title, text) in c.encyclopaedia(def) {
        rows.push(Row::new(format!("{title}: {text}"), Act::None));
    }
    rows
}

/// Every story arc and event, with a way to fire each event.
pub(super) fn debug(c: &mut Campaign, def: &StrategyDef) -> Vec<Row> {
    let mut rows = Vec::new();
    // Every story event: has it fired, does its condition hold now.
    let s = &def.story;
    for (a, arc) in s.arcs.iter().enumerate() {
        rows.push(Row::new(format!("Arc {}: step {} of {}", arc.id, c.story.arc_step[a], arc.steps.len()), Act::None));
    }
    for (e, ev) in s.events.iter().enumerate() {
        let holds = c.holds(def, ev.when.as_ref());
        rows.push(Row::new(
            format!("{} - fired {}, condition {}", ev.id, c.story.fired[e], if holds { "holds" } else { "false" }),
            Act::FireEvent(e),
        ));
    }
    rows
}

/// The last messages, newest first.
pub(super) fn messages(c: &Campaign, def: &StrategyDef) -> Vec<Row> {
    let mut rows = Vec::new();
    for m in c.messages.iter().rev().take(30) {
        let d = def.start.date.plus_days((m.hour / 24.0) as u32);
        rows.push(Row::new(format!("{d}  {}", m.text), Act::None));
    }
    rows
}
