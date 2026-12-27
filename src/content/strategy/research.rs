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
        })
        .collect()
}

/// `research_model:`: how points are made and what switching costs.
pub(super) fn model(src: &Source, errors: &mut Vec<String>) -> ResearchModel {
    let rm = src.global("research_model");

    let g = rm.as_ref().map(Get);
    ResearchModel {
        mode: match g.and_then(|g| g.str("mode")) {
            Some("labs") => ResearchMode::Labs,
            _ => ResearchMode::Download,
        },
        rate: src.num_expr(g.and_then(|g| g.str("rate")).or(Some("10")), "research_model.rate", errors),
        notes_limit: g.and_then(|g| g.qty("notes_limit", Unit::Fraction)).unwrap_or(0.9).clamp(0.0, 1.0),
        links: g.and_then(|g| g.str("links")).map(str::to_string),
        switching_loses: g.and_then(|g| g.str("switching")) == Some("lose_progress"),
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
