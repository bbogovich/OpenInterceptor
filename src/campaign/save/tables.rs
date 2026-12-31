//! Which things a save's numbers mean.
//!
//! A save names a base's type, an item or a topic by its **place in the rules' list**: short
//! to write and quick to check. But a new version of a pack may put something new in the
//! middle of a list, and then every later number means its neighbour. So a save also
//! carries the lists themselves, ids only (`tables:`), and before it is read its numbers are
//! translated to the places the same ids have now. This module works on the parsed document
//! (a tree of [`Node`]s), so the readers in [`super::records`] need not know about it.

use super::*;
use crate::content::strategy::StrategyDef;

/// The lists a save's numbers point into: a name, and the ids in order.
fn lists(def: &StrategyDef) -> Vec<(&'static str, Vec<&str>)> {
    // A macro instead of a function: each list holds another type, and all have an `id`.
    macro_rules! ids {
        ($list:expr) => {
            $list.iter().map(|x| x.id.as_str()).collect()
        };
    }
    let mut out = vec![
        ("base_types", ids!(def.base_types)),
        ("items", ids!(def.items)),
        ("hulls", ids!(def.hulls)),
        ("modules", ids!(def.modules)),
        ("research", ids!(def.research)),
        ("raids", ids!(def.raids)),
        ("flows", def.incomes.iter().chain(&def.expenses).map(|f| f.id.as_str()).collect()),
        ("events", ids!(def.story.events)),
        ("arcs", ids!(def.story.arcs)),
        ("plans", ids!(def.story.plans)),
        ("endings", ids!(def.story.endings)),
    ];
    if let Some(p) = &def.probes {
        out.push(("probes", p.kinds.iter().map(|k| k.item.as_str()).collect()));
    }
    if let Some(l) = &def.logistics {
        out.push(("facilities", ids!(l.facility_types)));
        out.push(("recipes", ids!(l.recipes)));
    }
    out
}

/// The `tables:` section.
pub(super) fn node(def: &StrategyDef) -> Node {
    map(lists(def).into_iter().map(|(k, ids)| (k, seq(ids.iter().map(s).collect()))).collect())
}

/// One list, then and now.
struct Table {
    name: &'static str,
    /// The ids when the save was made.
    old: Vec<String>,
    /// Where each of them is now; `None`: the rules have it no more.
    to: Vec<Option<usize>>,
    /// Where each of the ids of now was; `None`: it is new.
    from: Vec<Option<usize>>,
}

impl Table {
    /// The place now of what was at `k`.
    fn place(&self, k: usize) -> Result<usize, String> {
        match self.to.get(k) {
            Some(Some(now)) => Ok(*now),
            Some(None) => {
                Err(format!("this save uses '{}' ({}), which the loaded rules do not have", self.old[k], self.name))
            }
            None => Err(bad(&format!("a number for {}", self.name))),
        }
    }

    /// Translates a number in place; what is no number (`~`) stays.
    fn number(&self, node: &mut Node) -> Result<(), String> {
        if let Some(k) = node.as_str().and_then(|t| t.parse::<usize>().ok()) {
            *node = n(self.place(k)? as f64);
        }
        Ok(())
    }

    /// Puts a list with one entry for each id into today's order; `fresh` makes a new id's.
    fn reorder(&self, node: &mut Node, fresh: impl Fn(usize) -> Node) {
        if let Y::Seq(v) = &mut node.value {
            // (A list of another length, such as an empty one, was not kept per id.)
            if v.len() == self.old.len() {
                *v = self
                    .from
                    .iter()
                    .enumerate()
                    .map(|(now, k)| k.map_or_else(|| fresh(now), |k| v[k].clone()))
                    .collect();
            }
        }
    }
}

/// The value at `key`, to change.
fn at<'a>(node: &'a mut Node, key: &str) -> Option<&'a mut Node> {
    match &mut node.value {
        Y::Map(m) => m.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
        _ => None,
    }
}

/// The entries of the list at `key`, to change (none when there is no such list).
fn each<'a>(node: &'a mut Node, key: &str) -> impl Iterator<Item = &'a mut Node> {
    let list = match at(node, key).map(|n| &mut n.value) {
        Some(Y::Seq(v)) => v.as_mut_slice(),
        _ => &mut [],
    };
    list.iter_mut()
}

/// The first number of a `[number, …]` entry, to change.
fn first(node: &mut Node) -> Option<&mut Node> {
    match &mut node.value {
        Y::Seq(v) => v.first_mut(),
        _ => None,
    }
}

/// The number at place `at` of a `[number, …]` entry, to change.
fn nth(node: &mut Node, at: usize) -> Option<&mut Node> {
    match &mut node.value {
        Y::Seq(v) => v.get_mut(at),
        _ => None,
    }
}

/// Translates the number at `key`.
fn number_at(t: &Table, node: &mut Node, key: &str) -> Result<(), String> {
    at(node, key).map_or(Ok(()), |x| t.number(x))
}

/// Translates `item:3` or `hull:0` at `product`.
fn product(items: &Table, hulls: &Table, node: &mut Node) -> Result<(), String> {
    let Some(x) = at(node, "product") else { return Ok(()) };
    let Some((kind, k)) = x.as_str().and_then(|t| t.split_once(':')) else { return Ok(()) };
    let table = match kind {
        "item" => items,
        "hull" => hulls,
        _ => return Ok(()),
    };
    if let Ok(k) = k.parse() {
        *x = s(format!("{kind}:{}", table.place(k)?));
    }
    Ok(())
}

/// Translates the document's numbers to the loaded rules' places. A save from before the
/// lists were kept (0.22.81) goes through [`repair_old`] instead.
pub(super) fn translate(doc: &mut Node, def: &StrategyDef) -> Result<(), String> {
    let Some(saved) = at(doc, "tables").map(|t| t.clone()) else {
        repair_old(doc, def);
        return Ok(());
    };
    let tables: Vec<Table> = lists(def)
        .into_iter()
        .map(|(name, now)| {
            let old: Vec<String> = match saved.get(name).and_then(|x| x.as_seq()) {
                Some(v) => v.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect(),
                None => now.iter().map(|x| x.to_string()).collect(),
            };
            let to = old.iter().map(|id| now.iter().position(|x| x == id)).collect();
            let from = now.iter().map(|id| old.iter().position(|x| x == id)).collect();
            Table { name, old, to, from }
        })
        .collect();
    // The usual case: nothing moved.
    if tables.iter().all(|t| t.to.len() == t.from.len() && t.to.iter().enumerate().all(|(k, to)| *to == Some(k))) {
        return Ok(());
    }
    // (Lists a campaign does not have are empty: nothing points into them.)
    let none = Table { name: "a list", old: Vec::new(), to: Vec::new(), from: Vec::new() };
    let table = |name: &str| tables.iter().find(|t| t.name == name).unwrap_or(&none);
    let (items, hulls, modules, research) = (table("items"), table("hulls"), table("modules"), table("research"));
    let raids = table("raids");

    for b in each(doc, "bases") {
        number_at(table("base_types"), b, "type")?;
        number_at(research, b, "research")?;
        each(b, "studies").filter_map(first).try_for_each(|t| research.number(t))?;
        each(b, "slots").filter(|t| !t.is_null()).try_for_each(|t| research.number(t))?;
        for key in ["modules", "parts"] {
            for m in each(b, key) {
                // The module, and what it is being turned into.
                for at in [0, 4] {
                    if let Some(n) = nth(m, at) {
                        modules.number(n)?;
                    }
                }
            }
        }
        each(b, "stock").filter_map(first).try_for_each(|i| items.number(i))?;
        each(b, "jobs").try_for_each(|j| product(items, hulls, j))?;
    }
    for key in ["craft", "configs"] {
        for c in each(doc, key) {
            number_at(hulls, c, "hull")?;
            each(c, "fit").try_for_each(|f| number_at(items, f, "item"))?;
        }
    }
    each(doc, "deliveries").try_for_each(|d| product(items, hulls, d))?;
    for c in each(doc, "contacts") {
        number_at(raids, c, "raid")?;
        number_at(table("plans"), c, "plan")?;
    }
    if let Some(p) = at(doc, "probes") {
        each(p, "list").try_for_each(|x| number_at(table("probes"), x, "kind"))?;
    }
    if let Some(l) = at(doc, "logistics") {
        for f in each(l, "facilities") {
            number_at(table("facilities"), f, "type")?;
            each(f, "lines").filter_map(first).try_for_each(|r| table("recipes").number(r))?;
            at(f, "project").and_then(first).map_or(Ok(()), |t| research.number(t))?;
        }
    }

    // Lists with one entry for each id. What is new starts as in a new campaign, its clocks now.
    let hours = Get(doc).num("hours").map_or(0.0, f64::from);
    let zero = |_: usize| n(0.0);
    let mut reorder = |key: &str, t: &Table, fresh: &dyn Fn(usize) -> Node| {
        if let Some(x) = at(doc, key) {
            t.reorder(x, fresh);
        }
    };
    let flow = |k: usize| def.incomes.iter().chain(&def.expenses).nth(k).map_or(0.0, |f| f.every as f64);
    let offers = Campaign::first_offers(def);
    reorder("known", research, &|_| s(false));
    reorder("progress", research, &zero);
    reorder("next_flow", table("flows"), &|k| n(hours + flow(k)));
    reorder("next_raid", raids, &|k| n(hours + def.raids[k].every as f64));
    reorder("raid_wins", raids, &zero);
    reorder("offers", table("base_types"), &|k| nums(&[offers[k].count as f64]));
    if let Some(story) = at(doc, "story") {
        let new = super::story::StoryState::new(def);
        number_at(table("endings"), story, "ending")?;
        let (events, plans) = (table("events"), table("plans"));
        // A chapter to be offered again; of an event that is gone, nothing is left to offer.
        // (Nor of one that was not settled.)
        for key in ["retries", "open"] {
            if let Some(Y::Seq(v)) = at(story, key).map(|x| &mut x.value) {
                v.retain_mut(|r| first(r).is_some_and(|k| events.number(k).is_ok()));
            }
        }
        let mut reorder = |key: &str, t: &Table, fresh: &dyn Fn(usize) -> Node| {
            if let Some(x) = at(story, key) {
                t.reorder(x, fresh);
            }
        };
        reorder("fired", events, &zero);
        reorder("last_fired", events, &|_| n(-1e12));
        reorder("pending_at", events, &|_| n(-1.0));
        reorder("arc_step", table("arcs"), &zero);
        reorder("plan_started", plans, &|_| s(false));
        reorder("plan_done", plans, &zero);
        reorder("plan_next", plans, &|k| n(new.plan_next[k].max(hours)));
        reorder("plan_warned", plans, &|k| n(new.plan_warned[k] as f64));
    }
    Ok(())
}

/// Mends a save without lists. One mix-up can be recognised for certain: a base whose type is
/// a **ship** but which is nowhere in space is a real base (0.22.78 put the X-COM campaign's
/// MacArthur before its station, and every older base became one).
fn repair_old(doc: &mut Node, def: &StrategyDef) {
    let ship = |k: usize| def.base_types.get(k).is_some_and(|t| t.capital.is_some());
    let Some(station) = def.base_types.iter().position(|t| t.capital.is_none()) else { return };
    for b in each(doc, "bases") {
        let is_ship = b.get("ship").is_some_and(|x| !x.is_null());
        let of_ship = b.get("type").and_then(|t| t.as_str()?.parse().ok()).is_some_and(ship);
        if let Some(t) = at(b, "type").filter(|_| of_ship && !is_ship) {
            *t = n(station as f64);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    fn rules(text: &str) -> StrategyDef {
        let (def, errors) = build(text);
        assert!(errors.is_empty(), "{errors:?}");
        def.unwrap()
    }

    fn packs() -> [PackRef; 1] {
        [PackRef { id: "t".into(), version: "1".into() }]
    }

    /// The same rules with every item, topic and hull the other way round.
    fn turned(def: &StrategyDef) -> StrategyDef {
        let mut d = def.clone();
        d.items.reverse();
        d.modules.reverse();
        d.raids.reverse();
        d
    }

    #[test]
    fn numbers_follow_their_ids_when_the_rules_lists_change_order() {
        let def = rules(SAMPLE);
        let mut c = Campaign::new(&def, 0, 5);
        c.next_raid = (0..def.raids.len()).map(|k| 100.0 + k as f64).collect();
        let text = write(&c, &def, "t", &packs());
        let now = turned(&def);
        let back = read(&text, &now, &packs()).unwrap();
        let stock = |c: &Campaign, d: &StrategyDef| -> Vec<(String, u32)> {
            c.bases[0].stock.iter().map(|(i, k)| (d.items[*i].id.clone(), *k)).collect()
        };
        assert_eq!(stock(&back, &now), stock(&c, &def));
        let modules = |c: &Campaign, d: &StrategyDef| -> Vec<String> {
            c.bases[0].modules.iter().map(|m| d.modules[m.module].id.clone()).collect()
        };
        assert_eq!(modules(&back, &now), modules(&c, &def));
        for (k, r) in def.raids.iter().enumerate() {
            let at = now.raids.iter().position(|x| x.id == r.id).unwrap();
            assert_eq!(back.next_raid[at], c.next_raid[k]);
        }
    }

    /// A chapter that is to be offered again is found by its name, not by its place.
    #[test]
    fn a_waiting_chapter_follows_its_event() {
        let events =
            "events:\n  one: {when: day >= 90, do: [\"news(a)\"]}\n  two: {when: day >= 90, do: [\"news(b)\"]}\n";
        let def = rules(&format!("{SAMPLE}{events}"));
        let mut c = Campaign::new(&def, 0, 5);
        let retry = |event| crate::campaign::story::Retry { event, at: Some(9.0), mission: 1 };
        c.story.retries = vec![retry(0), retry(1)];
        let text = write(&c, &def, "t", &packs());
        let mut now = def.clone();
        now.story.events.reverse();
        assert_eq!(read(&text, &now, &packs()).unwrap().story.retries, [retry(1), retry(0)]);
        now.story.events.remove(0);
        assert_eq!(read(&text, &now, &packs()).unwrap().story.retries, [retry(0)], "the other is gone");
    }

    #[test]
    fn a_save_that_uses_something_gone_says_what() {
        let def = rules(SAMPLE);
        let mut c = Campaign::new(&def, 0, 5);
        c.bases[0].stock = vec![(0, 1)];
        let text = write(&c, &def, "t", &packs());
        let mut now = def.clone();
        let gone = now.items.remove(0).id;
        let error = read(&text, &now, &packs()).unwrap_err();
        assert!(error.contains(&gone), "{error}");
    }

    #[test]
    fn an_old_saves_station_is_no_ship() {
        let def = rules(SAMPLE);
        let c = Campaign::new(&def, 0, 5);
        // A save as older versions wrote it: without the lists.
        let text = write(&c, &def, "t", &packs());
        let mut doc = yaml::parse(&text).unwrap();
        if let Y::Map(m) = &mut doc.value {
            m.retain(|(k, _)| k != "tables");
        }
        // Since then a ship came first in the list.
        let mut now = def.clone();
        let text =
            SAMPLE.replace("base_types:\n", "base_types:\n  cruiser: {name: C, capital: {class: x, speed: 9}}\n");
        let ship = build(&text).0.unwrap().base_types.into_iter().find(|t| t.id == "cruiser").unwrap();
        now.base_types.insert(0, ship);
        let back = read(&doc.to_yaml(), &now, &packs()).unwrap();
        assert_eq!(now.base_types[back.bases[0].base_type].id, def.base_types[0].id);
    }

    #[test]
    fn placeholder_names_give_way_to_real_ones() {
        let def = rules(SAMPLE);
        let mut c = Campaign::new(&def, 0, 5);
        let mut p = c.make_pilot(&def);
        p.name = "Pilot 3".into();
        c.pilots.push(p);
        let mut named = def.clone();
        named.pilots.as_mut().unwrap().names = vec!["Ada Vale".into(), "Kit Orr".into()];
        let text = write(&c, &def, "t", &packs());
        let back = read(&text, &named, &packs()).unwrap();
        assert!(back.pilots.iter().all(|p| !p.name.starts_with("Pilot ")));
        // Without any names the number stays.
        let mut none = def.clone();
        let rules = none.pilots.as_mut().unwrap();
        rules.names.clear();
        rules.name_parts.clear();
        assert_eq!(read(&text, &none, &packs()).unwrap().pilots.last().unwrap().name, "Pilot 3");
    }
}
