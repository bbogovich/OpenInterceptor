//! Research: the `research:` topics, the `research_model:` and the `goodies:` tables.

use super::source::*;
use super::*;

/// Every `research:` topic.
pub(super) fn topics(src: &Source, errors: &mut Vec<String>) -> Vec<Topic> {
    of(src.defs, "research")
        .map(|(id, g)| Topic {
            id: id.to_string(),
            name: name_of(g, id),
            // `file_size` (k work units) is the original's key, read by inheritance.
            size: g.num("size").or_else(|| g.num("file_size").map(|k| k * 1000.0)).unwrap_or(1000.0).max(1.0),
            requires: src.cond(src.req_text(g, &PREREQS).as_deref(), &format!("research.{id}.requires"), errors),
            unlocks: g.list("unlocks"),
            description: g.str("description").unwrap_or("").to_string(),
            hidden: g.bool("hidden").unwrap_or(false),
            // `level` is the original's `Level`, read by inheritance.
            level: g.num("level").map_or(0, |v| v.max(0.0) as u32),
            // One item or a list (any of them).
            requires_item: match g.str("requires_item") {
                Some(one) => vec![one.to_string()],
                None => g.list("requires_item"),
            },
            opened_by_item: match g.str("opened_by_item") {
                Some(one) => vec![one.to_string()],
                None => g.list("opened_by_item"),
            },
            unlock_on: g.list("unlock_on"),
            complete_on: g.list("complete_on"),
            shows: g.str("shows").map(str::to_string),
            category: g.str("category").map(str::to_string),
            repeat: g.bool("repeat").unwrap_or(false),
            uses_item: g.bool("uses_item").unwrap_or(false),
            report: g.str("report").unwrap_or("").to_string(),
            early: g.node("early").map(Get).and_then(|e| {
                let when = src.cond(e.str("when"), &format!("research.{id}.early.when"), errors);
                Some((when?, e.str("text").unwrap_or("").to_string()))
            }),
            slot: g.str("slot").and_then(|s| {
                let k = slot_ids(src).iter().position(|x| x == s);
                if k.is_none() {
                    errors.push(format!("research.{id}.slot: no slot '{s}' in research_model.slots"));
                }
                k
            }),
            actions: super::colony::actions(g, &format!("research.{id}"), "do", errors),
        })
        .collect()
}

/// The ids of `research_model.slots`, in their order.
fn slot_ids(src: &Source) -> Vec<String> {
    let model = src.global("research_model");
    let slots = model.as_ref().map(|n| Get(n).map("slots")).unwrap_or_default();
    slots.iter().map(|(id, _)| id.clone()).collect()
}

/// `captures:`; every item it names must exist.
pub(super) fn captures(src: &Source, items: &[Item], errors: &mut Vec<String>) -> Option<CapturesDef> {
    let node = src.global("captures")?;
    let g = Get(&node);
    let mut known = |at: &str, item: &str| {
        let ok = items.iter().any(|i| i.id == item);
        if !ok {
            errors.push(format!("captures.{at}: no item '{item}'"));
        }
        ok
    };
    let map = |key: &str| g.node(key).and_then(|n| n.as_map()).unwrap_or(&[]);
    let mut parts = Vec::new();
    for (list, node) in map("parts") {
        let all = node.as_map().unwrap_or(&[]).iter();
        let all = all.filter_map(|(part, item)| Some((part.clone(), item.as_str()?.to_string())));
        parts.push((list.clone(), all.filter(|(part, item)| known(&format!("parts.{list}.{part}"), item)).collect()));
    }
    let mut craft = Vec::new();
    for (class, node) in map("craft") {
        let of = |key: &str| Get(node).str(key).map(str::to_string);
        let crew = of("crew").filter(|item| known(&format!("craft.{class}.crew"), item));
        craft.push((class.clone(), of("parts"), crew));
    }
    for (class, list, _) in &craft {
        if let Some(l) = list.as_ref().filter(|l| !parts.iter().any(|(id, _): &(String, _)| id == *l)) {
            errors.push(format!("captures.craft.{class}.parts: no parts list '{l}'"));
        }
    }
    Some(CapturesDef {
        parts,
        craft,
        always: g.bool("always").unwrap_or(false),
        cells: g.str("cells").map(str::to_string),
        expired: {
            let one = g.str("expired").unwrap_or("There was no room for the prisoner.").to_string();
            [one.clone(), g.str("expired_many").map_or(one, str::to_string)]
        },
        above: g.qty("above", Unit::Fraction).unwrap_or(0.5).clamp(0.0, 1.0),
    })
}

/// `research_model:`: how points are made and what switching costs.
pub(super) fn model(src: &Source, errors: &mut Vec<String>) -> ResearchModel {
    let rm = src.global("research_model");

    let g = rm.as_ref().map(Get);
    let slot = |(id, n): &(String, Node), errors: &mut Vec<String>| {
        let at = |key: &str| format!("research_model.slots.{id}.{key}");
        ResearchSlot {
            id: id.clone(),
            name: Get(n).str("name").unwrap_or(id).to_string(),
            requires: src.cond(Get(n).str("requires"), &at("requires"), errors),
            rate: src.num_expr(Get(n).str("rate").or(Some("10")), &at("rate"), errors),
        }
    };
    ResearchModel {
        mode: match g.and_then(|g| g.str("mode")) {
            Some("labs") => ResearchMode::Labs,
            _ => ResearchMode::Download,
        },
        rate: src.num_expr(g.and_then(|g| g.str("rate")).or(Some("10")), "research_model.rate", errors),
        notes_limit: g.and_then(|g| g.qty("notes_limit", Unit::Fraction)).unwrap_or(0.9).clamp(0.0, 1.0),
        links: g.and_then(|g| g.str("links")).map(str::to_string),
        topics: g.and_then(|g| g.num("topics")).unwrap_or(1.0).clamp(1.0, 64.0) as usize,
        switching_loses: g.and_then(|g| g.str("switching")) == Some("lose_progress"),
        slots: g.map(|g| g.map("slots")).unwrap_or_default().iter().map(|x| slot(x, errors)).collect(),
        score_by_level: g.and_then(|g| g.nums("score_by_level")).unwrap_or_default(),
    }
}

/// Salvage chances: `chances: [..]` in per cent, or the original's keys Beginner …
/// Superhuman (read by inheritance from a `*Goodies` section).
pub(super) fn goodies(src: &Source) -> Vec<Goodies> {
    const LEVELS: [&str; 5] = ["beginner", "experienced", "veteran", "genius", "superhuman"];
    of(src.defs, "goodies")
        .map(|(id, g)| Goodies {
            id: id.to_string(),
            chances: g
                .nums("chances")
                .unwrap_or_else(|| LEVELS.iter().map_while(|k| g.num(k)).collect())
                .iter()
                .map(|p| (p / 100.0).clamp(0.0, 1.0))
                .collect(),
        })
        .collect()
}
