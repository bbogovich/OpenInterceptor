//! # A mission's `offer:` in the content check
//!
//! What can be told of an offer without playing: whether the player can ever have what it asks
//! for, whether a chapter's turn comes long before that (the story then stands still), whether
//! the places on the map can be reached, and whether it would come so often that little else does.

use super::{Finding, Severity};
use crate::content::mission_edit::ready::{homes, kind_at_start};
use crate::content::offers::{By, OfferDef};
use crate::content::strategy::{MapKind, StrategyDef, Travel};

/// Something offered again more often than this many hours, in a campaign without a `tempo:`, is
/// in the way of everything else.
const OFTEN: f32 = 72.0;

/// Days that a story may stand still before it is worth a warning.
const PATIENCE: f32 = 1.0;

/// The findings about the offer of mission `mission`, if it has one.
pub(super) fn findings(def: &StrategyDef, mission: &str, out: &mut Vec<Finding>) {
    let Some(o) = def.offers.iter().find(|o| o.mission == mission) else { return };
    let mut wrong = |key: &str, message: String| {
        let dot = if key.is_empty() { "" } else { "." };
        out.push(Finding::at(Severity::Warning, &format!("missions.{mission}.offer{dot}{key}"), message));
    };
    if let Some((key, why)) = &o.out {
        // (Without a key it is one with an error, which has been reported.)
        if !key.is_empty() {
            wrong(key, format!("the mission is left out of the campaign: {why}"));
        }
        return;
    }
    if o.by == By::Chapter {
        chapter(def, o, &mut wrong);
    }
    if o.approach.is_some() {
        places(def, o, &mut wrong);
    }
    too_often(def, o, &mut wrong);
}

/// Whether the story has to wait for it.
fn chapter(def: &StrategyDef, o: &OfferDef, wrong: &mut dyn FnMut(&str, String)) {
    if let Some([_, last]) = o.months {
        wrong(
            "months",
            format!("once month {last} is over the chapter can never come, and if it has not come by then the story stands still for good: leave the last month out (a high number)"),
        );
    }
    let Some(e) = def.story.event(&o.id) else { return };
    let Some(arc) = def.story.events[e].arc.map(|a| &def.story.arcs[a]) else { return };
    // The first day each chapter up to this one can come, those before it as soon as they can.
    let mut day = 0.0_f32;
    for (k, &step) in arc.steps.iter().enumerate() {
        let gap = if k == 0 { 0.0 } else { arc.gap / 24.0 };
        if step == e {
            day += gap;
            break;
        }
        let when = def.story.events[step].when.as_ref();
        let own = when.and_then(|w| def.earliest(&def.way_to(w))).unwrap_or(0.0);
        day = (day + gap).max(own);
    }
    let turn = day.max(o.months.map_or(0.0, |[first, _]| first as f32 * 30.0));
    let mut need = |key: &str, what: &str, ready: Option<f32>| {
        if let Some(ready) = ready.filter(|r| *r > turn + PATIENCE) {
            let (turn, ready) = (turn.ceil(), ready.ceil());
            wrong(
                key,
                format!("its turn can come on day {turn}, but the player cannot have '{what}' before day {ready}: the story waits. Put it behind a later chapter, or ask for less"),
            );
        }
    };
    for t in &o.ready.research {
        need("ready.research", t, def.topic(t).and_then(|t| def.earliest(&def.way_to_topic(t))));
    }
    for i in &o.ready.items {
        need("ready.items", i, def.item(i).and_then(|i| def.earliest(&def.way_to_item(i))));
    }
}

/// Whether the player, and the enemy, can get there. (Nothing is known beforehand of a map that is
/// drawn anew for every game.)
fn places(def: &StrategyDef, o: &OfferDef, wrong: &mut dyn FnMut(&str, String)) {
    let (map, Some(a)) = (&def.map, &o.approach) else { return };
    if !matches!(map.kind, MapKind::Fixed) {
        return;
    }
    let homes_of_player: Vec<usize> = def.start.bases.iter().filter_map(|b| map.star(&b.system)).collect();
    let mut targets = homes_of_player.clone();
    if !matches!(a.to.as_str(), "base" | "system") {
        targets = match map.star(&a.to) {
            Some(star) => {
                let reached = homes_of_player.iter().any(|&b| map.ways(b, false)[star].is_some());
                // (An engine that needs no lanes gets everywhere, and a story may show the way to
                // a secret star.)
                if !homes_of_player.is_empty() && !reached && !def.items.iter().any(|i| i.off_lanes) {
                    wrong(
                        "approach.to",
                        format!("nobody can reach '{}': no lane the player may fly leads there", a.to),
                    );
                } else if map.systems[star].secret && !names(def, "reveal", &a.to) {
                    wrong(
                        "approach.to",
                        format!("the player never finds '{}': it is secret, and nothing reveals it", a.to),
                    );
                }
                vec![star]
            }
            None => {
                let there = kind_at_start(def, &a.to);
                let built = def.logistics.iter().flat_map(|l| &l.facility_types).any(|t| t.id == a.to && t.buildable);
                if there.is_empty() && !built {
                    wrong(
                        "approach.to",
                        format!(
                            "there is never a '{}': nobody has one when the campaign begins and none can be built",
                            a.to
                        ),
                    );
                }
                there
            }
        };
    }
    let Some(from) = &a.from else { return };
    let starts = match map.star(from) {
        Some(s) => vec![s],
        None => homes(def, from),
    };
    if starts.is_empty() && def.alien_bases.is_none() {
        wrong(
            "approach.from",
            format!("'{from}' is at home nowhere on this map when the campaign begins: it comes from far away instead"),
        );
    } else if a.to != "system" && map.travel == Travel::Lanes && !starts.is_empty() && !targets.is_empty() {
        let gets = |s: &usize| {
            map.ways(*s, true).iter().enumerate().any(|(t, d)| d.is_some() && t != *s && targets.contains(&t))
        };
        if !starts.iter().any(gets) {
            wrong(
                "approach.from",
                format!("no lane leads from '{from}' to where it is going: it comes from far away instead"),
            );
        }
    }
}

/// Whether an action `name(arg)` is somewhere in the story.
fn names(def: &StrategyDef, name: &str, arg: &str) -> bool {
    let events =
        def.story.events.iter().flat_map(|e| e.actions.iter().chain(e.choices.iter().flat_map(|c| &c.actions)));
    let topics = def.research.iter().flat_map(|t| &t.actions);
    let intelligence = def.story.intelligence.iter().flat_map(|(_, l)| l.iter().flat_map(|e| &e.actions));
    let mut all = events.chain(topics).chain(intelligence);
    all.any(|a| a.name == name && a.args.first().is_some_and(|x| x == arg))
}

/// Whether it would keep coming in the way of the rest.
fn too_often(def: &StrategyDef, o: &OfferDef, wrong: &mut dyn FnMut(&str, String)) {
    if o.after.once() || o.chance <= 0.0 {
        return;
    }
    let until = if o.after.won { "for ever" } else { "until it is won" };
    let on_map = o.approach.is_some();
    if let (Some(_), true) = (&def.tempo, on_map) {
        // The enemy's plan draws by weight: nothing comes more often than there are operations.
        let others: f32 = def.raids.iter().filter(|r| r.id != o.id).map(|r| r.chance).sum();
        if o.chance > others && others > 0.0 {
            wrong("chance", format!("it weighs more than all other raids together, so most of the enemy's operations would be this one {until}"));
        }
        return;
    }
    let least = def.tempo.as_ref().map_or(OFTEN, |t| t.gap * 2.0);
    let (key, between) = match o.by {
        By::Chapter => ("after.rest", o.after.rest),
        _ => {
            // On average so many hours pass until a roll succeeds.
            let rolls = o.every / o.chance;
            (if rolls < o.after.rest { "after.rest" } else { "every" }, rolls.max(o.after.rest))
        }
    };
    // (A chapter that must be won is meant to come back; only within a day is it a nuisance.)
    let least = if o.by == By::Chapter { 24.0 } else { least };
    if between < least {
        let days = (between / 24.0 * 10.0).round() / 10.0;
        wrong(
            key,
            format!(
                "it comes again about every {days} days {until}, in the way of everything else: give it a longer rest"
            ),
        );
    }
}
