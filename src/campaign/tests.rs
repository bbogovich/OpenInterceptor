//! Unit tests of `campaign/mod.rs`.

#[test]
fn month_records_round_trip_and_activity_counts() {
    let r = MonthRecord { income: 5.0, spent: 3.0, maintenance: 2.0, balance: 9.0, score: -1.0, alien: 4, xcom: 2 };
    assert_eq!(MonthRecord::from_nums(&r.to_nums()), r);
    assert_eq!(MonthRecord::from_nums(&[1.0]).income, 1.0);
    // The activity grid: 3,750-unit cells on a 60,000-unit map, row-major.
    assert_eq!(activity_cell([0.0, 0.0], 3750.0), 0);
    assert_eq!(activity_cell([3750.0, 7499.0], 3750.0), 16 + 1);
    assert_eq!(activity_cell([70000.0, -5.0], 3750.0), 15, "clamped to the grid");
}

#[test]
fn readouts_never_show_negative_zero() {
    assert_eq!(format!("{:.0}", shown(-0.0)), "0");
    assert_eq!(format!("{:.0}", shown(-0.4)), "0");
    assert_eq!(format!("{:.0}", shown(-3.0)), "-3");
    assert_eq!(format!("{:+.0}", shown(-0.2)), "+0");
}

use super::*;
use crate::content::strategy::tests::{build, SAMPLE};

#[test]
fn black_holes_are_spaced_systems_picked_at_random() {
    let (d, _) = sample();
    let mut rng = 11u64;
    let mut out = generate_map(&d, [60000.0, 60000.0], (75, 75), &[], 1, &mut rng);
    place_black_holes(&mut out, (4, 5), 7500.0, &["s0"], &mut rng);
    let holes: Vec<[f32; 2]> = out.iter().filter(|s| s.class == "black_hole").map(|s| s.pos).collect();
    assert!((4..=5).contains(&holes.len()), "{} holes", holes.len());
    assert!(out.iter().filter(|s| s.class == "black_hole").all(|s| s.hidden));
    // The player's first system is never one of them, whatever the seed.
    for seed in 1..200u64 {
        let mut rng = seed;
        place_black_holes(&mut out, (4, 5), 7500.0, &["s0"], &mut rng);
        assert!(out.iter().all(|s| s.id != "s0" || s.class != "black_hole"), "seed {seed}");
    }
    for (i, a) in holes.iter().enumerate() {
        for b in &holes[i + 1..] {
            assert!(distance(*a, *b) >= 7500.0);
        }
    }
}

#[test]
fn finished_topics_score_by_their_level() {
    let text = SAMPLE
        .replace(
            "  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}",
            "  plasma: {size: 10, level: 3, unlocks: [items.plasma]}",
        )
        .replace("switching: keep_progress}", "switching: keep_progress, score_by_level: [250, 250, 500, 750]}");
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 1);
    let t = d.topic("plasma").unwrap();
    assert_eq!(d.research[t].level, 3);
    c.start_research(&d, 0, t).unwrap();
    let before = c.month_score;
    c.advance(&d, 24.0);
    assert!(c.known[t]);
    assert_eq!(c.month_score - before, 750.0, "Level 3: 750");
}

#[test]
fn artefact_topics_open_with_their_salvage_and_close_when_it_is_gone() {
    // An artefact item, a topic needing it, a goodies table that always hits, and a
    // raid whose salvage brings the artefact.
    let text = SAMPLE
        .replace(
            "  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}",
            "  plasma: {size: 1000, requires_item: wreck}",
        )
        .replace("items:\n", "items:\n  wreck: {kind: artefact, cost: 0}\n")
        .replace(
            "speed: 500, requires: flag(raids)}",
            "speed: 500, requires: flag(raids), salvage_items: [{item: wreck, goodies: always}]}",
        )
        + "goodies:\n  always: {chances: [100, 100, 100, 100, 100]}\n";
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 1);
    let t = d.topic("plasma").unwrap();
    assert!(!c.researchable(&d).contains(&t), "hidden until the artefact is recovered");
    // A won battle with salvage recovers it into the party's base.
    c.contacts.push(Contact {
        id: 7,
        raid: 0,
        pos: [0.0, 0.0],
        dest: [0.0, 0.0],
        target_base: None,
        detected: true,
        route: Vec::new(),
        plan: None,
        piece: None,
        leaves_at: None,
    });
    c.battle_result(&d, 7, "win", &["salvage".into()], 1);
    let wreck = d.items.iter().position(|i| i.id == "wreck").unwrap();
    assert_eq!(c.stock_of(wreck), 1);
    assert!(c.researchable(&d).contains(&t), "open while the artefact is in stores");
    // Gone from the stores (sold, lost): the topic closes, and stays closed even if
    // an artefact comes back by other means (the flag was cleared).
    c.bases[0].stock.retain(|(i, _)| *i != wreck);
    assert!(!c.researchable(&d).contains(&t));
    c.bases[0].stock.push((wreck, 1));
    assert!(!c.researchable(&d).contains(&t), "only recovery sets the flag");
    // Unknown items and tables are load errors.
    let bad = text.replace("goodies: always", "goodies: never");
    assert!(build(&bad).1.iter().any(|e| e.contains("no goodies table 'never'")));
}

/// `--soak-capture` and `--soak-fleet` (test tooling): a won battle's kill of a class
/// some topic needs captured counts as the capture; the automatic player keeps its fleet.
/// With outpost freighters a hired pilot is a shipment: on the way until a freighter
/// brings them (one cargo unit), then ready (unknowns §2.1 – 2.2).
#[test]
fn hired_pilots_arrive_by_freighter() {
    let text = SAMPLE.to_string()
        + "outposts: {yield_table: [[100]]}\nshipments: {capacity: 10, speed: 1000, unload: 30min, refuel: 1h}\n";
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 5);
    c.outposts.push(outposts::Outpost {
        system: 1,
        funding: 0.75,
        founded: 0.0,
        opps: vec![(1, 0)],
        freighter_free: 0.0,
        ..Default::default()
    });
    c.refresh_recruits(&d);
    let before = c.pilots.len();
    c.hire(&d, 0).unwrap();
    let k = c.pilots.len() - 1;
    assert_eq!((c.pilots.len(), c.pilots[k].state), (before + 1, PilotState::Arriving));
    assert!(c.deliveries.iter().any(|x| x.product == Product::Pilot(k)));
    // A freighter loads them in the first hour and lands 3 h + 30 min later.
    c.advance(&d, 2.0);
    assert_eq!(c.pilots[k].state, PilotState::Arriving);
    c.advance(&d, 3.0);
    assert_eq!(c.pilots[k].state, PilotState::Ready);
}

#[test]
fn soak_tooling_captures_and_keeps_the_fleet() {
    let text = SAMPLE.replace(
        "  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}",
        "  plasma: {size: 1000, unlock_on: [\"captured(saucer)\"]}",
    );
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let plasma = d.topic("plasma").unwrap();
    let contact = |id| Contact {
        id,
        raid: 0,
        pos: [0.0, 0.0],
        dest: [0.0, 0.0],
        target_base: None,
        detected: true,
        route: Vec::new(),
        plan: None,
        piece: None,
        leaves_at: None,
    };
    // Off: a destroyed saucer opens nothing.
    let mut c = Campaign::new(&d, 0, 1);
    c.contacts.push(contact(1));
    c.battle_result(&d, 1, "win", &["destroyed(saucer)".into()], 1);
    assert!(!c.researchable(&d).contains(&plasma));
    // On: it counts as captured; a lost battle never does.
    let mut c = Campaign::new(&d, 0, 1);
    c.autoplay_capture = true;
    c.contacts.push(contact(2));
    c.battle_result(&d, 2, "lose", &["destroyed(saucer)".into()], 0);
    assert!(!c.researchable(&d).contains(&plasma));
    c.contacts.push(contact(3));
    c.battle_result(&d, 3, "win", &["destroyed(saucer)".into()], 1);
    assert!(c.researchable(&d).contains(&plasma));
    // The fleet: with 4 wanted and 2 flying, hulls are ordered until 4 are flying or
    // coming, one a day.
    let c = Campaign::new(&d, 0, 1);
    assert_eq!(c.craft.len(), 2);
    let c = autoplay_run(&d, &Autoplay { rules: None, fleet: 4, capture: false, assault: false }, c, 3.0);
    let coming = c.deliveries.iter().filter(|x| matches!(x.product, Product::Hull(_))).count();
    assert!(c.craft.len() + coming >= 4, "{} flying, {coming} coming", c.craft.len());
}

#[test]
fn battle_events_open_special_topics_and_fits_drive_salvage() {
    // Event-gated topics, a launcher-or-torpedo topic, a destroyed class's fit.
    let text = SAMPLE
            .replace("  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}", "  plasma: {size: 1000, unlock_on: [\"captured(saucer)\", \"won(raid#2)\"]}\n  rays: {size: 1000, requires_item: [ray_launcher, ray_round]}\n  wreck_study: {size: 1000, complete_on: [\"captured(freighter)\"]}\n  scout_study: {size: 1000, unlock_on: [\"kind(scout)\"]}")
            .replace("speed: 500, requires: flag(raids)}", "speed: 500, requires: flag(raids), kinds: [scout]}")
            .replace("items:\n", "items:\n  ray_launcher: {kind: launcher, cost: 0}\n  ray_round: {kind: missile, cost: 0}\n")
            + "goodies:\n  always: {chances: [100]}\nsalvage_fits:\n  saucer: [{item: ray_round, goodies: always}]\n";
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 1);
    let (plasma, rays, study) = (d.topic("plasma").unwrap(), d.topic("rays").unwrap(), d.topic("wreck_study").unwrap());
    let open = |c: &mut Campaign, t| c.researchable(&d).contains(&t);
    assert!(!open(&mut c, plasma) && !open(&mut c, rays));
    let contact = |id| Contact {
        id,
        raid: 0,
        pos: [0.0, 0.0],
        dest: [0.0, 0.0],
        target_base: None,
        detected: true,
        route: Vec::new(),
        plan: None,
        piece: None,
        leaves_at: None,
    };
    // A won battle where a saucer was destroyed: its fit yields the torpedo round, which
    // opens the launcher-or-round topic. The first win of the raid opens nothing else.
    c.contacts.push(contact(1));
    c.battle_result(&d, 1, "win", &["destroyed(saucer)".into()], 1);
    assert!(open(&mut c, rays), "the round counts as well as the launcher");
    assert!(!open(&mut c, plasma));
    // The raid's second win opens the event-gated topic; a capture finishes another.
    c.contacts.push(contact(2));
    c.battle_result(&d, 2, "win", &["captured(freighter)".into()], 1);
    assert!(open(&mut c, plasma), "won(raid#2)");
    assert!(c.known[study], "complete_on: finished outright");
    assert_eq!(c.raid_wins, vec![2]);
    let scout = d.topic("scout_study").unwrap();
    assert!(open(&mut c, scout), "a won raid reports its kind");
}

#[test]
fn goodies_tables_read_the_originals_keys() {
    let text = format!(
        "{SAMPLE}goodies:\n  beam: {{beginner: 30, experienced: 25, veteran: 15, genius: 10, superhuman: 7}}\n"
    );
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let g = &d.unwrap().goodies[0];
    assert_eq!((g.chance(0), g.chance(4), g.chance(9)), (0.3, 0.07, 0.07));
}

#[test]
fn bases_price_from_the_template_repair_and_technicians_manufacture() {
    let text = SAMPLE
            .replace("template: [radar, lab],", "template: [radar, lab], price_share: 0.75, hub_cost: 100000, hull: 1000, repair: {per_minute: 2, min_step: 5, boost: {works: 2}},")
            .replace("  laser: {kind: beam, cost: 1000, sell_price: 500}", "  laser: {kind: beam, cost: 1000, sell_price: 500, prod_time: 500}")
            + "manufacture: {per_outpost: 10, per_opp: 10}\noutposts: {yield_table: [[100]]}\n";
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 1);
    // RQ-S-08: 0.75 x (hub 100,000 + radar 5,000 + lab 10,000).
    assert_eq!(c.base_price(&d, 0), 86_250.0);
    // RQ-S-16: 600 points in 300 game minutes; twice as fast with the boost module.
    c.bases[0].hull = 400.0;
    c.advance(&d, 5.0);
    assert_eq!(c.bases[0].hull, 1000.0);
    c.bases[0].hull = 400.0;
    let works = d.module("works").unwrap();
    c.bases[0].modules.push(ModuleInst { module: works, ready_at: 0.0, wrecked: false, slot: None, upgrade: None });
    c.advance(&d, 2.5);
    assert_eq!(c.bases[0].hull, 1000.0, "150 minutes with the boost");
    // RQ-S-09: two outposts with two OPPs each are 60 technicians; a 500-hour item at
    // the whole capacity takes 500 / 60 = 8.3 hours.
    let rules = d.outposts.clone().unwrap();
    c.outposts.clear();
    for s in [1, 2] {
        c.outposts.push(super::outposts::Outpost {
            system: s,
            funding: 0.75,
            founded: 0.0,
            opps: vec![(1, 0); 2],
            freighter_free: 0.0,
            ..Default::default()
        });
    }
    let _ = rules;
    assert_eq!(c.technicians(d.manufacture.as_ref().unwrap()), 60.0);
    let laser = d.item("laser").unwrap();
    let before = c.stock_of(laser);
    c.manufacture(&d, 0, Product::Item(laser), 1).unwrap();
    c.advance(&d, 8.0);
    assert_eq!(c.stock_of(laser), before, "not yet after 8 hours");
    c.advance(&d, 0.5);
    assert_eq!(c.stock_of(laser), before + 1, "done after 8.3 hours");
}

#[test]
fn centre_distance_is_from_the_maps_middle() {
    let (d, c) = sample();
    // The sample's systems span (0, 0) - (3000, 4000): the middle is (1500, 2000).
    assert_eq!(c.map_centre(&d), [1500.0, 2000.0]);
}

#[test]
fn system_counts_roll_from_their_table() {
    let t = [(65, 11.0), (70, 10.0), (75, 70.0), (80, 9.0)];
    let mut rng = 7u64;
    let rolls: Vec<u32> = (0..400).map(|_| roll_count(&t, &mut rng).unwrap()).collect();
    assert!(rolls.iter().all(|n| [65, 70, 75, 80].contains(n)));
    let most = rolls.iter().filter(|n| **n == 75).count();
    assert!(most > 200, "75 is the common count ({most} of 400)");
    assert_eq!(roll_count(&[], &mut rng), None);
}

#[test]
fn generated_maps_are_spaced_named_seeded_and_hide_black_holes() {
    let (d, _) = sample();
    let make = |seed: u64| {
        let mut rng = seed;
        generate_map(&d, [10000.0, 10000.0], (8, 12), &["Alpha".into(), "Beta".into()], 1, &mut rng)
    };
    let m = make(7);
    assert!((8..=12).contains(&m.len()), "{} systems", m.len());
    assert_eq!((m[0].name.as_str(), m[1].name.as_str()), ("Alpha", "Beta"), "names in order, then numbered");
    assert!(m[2].name.starts_with("System"));
    let spacing = (10000.0f32 * 10000.0 / m.len() as f32).sqrt() * 0.4 * 0.99;
    for (i, a) in m.iter().enumerate() {
        for b in &m[i + 1..] {
            assert!(distance(a.pos, b.pos) >= spacing * 0.9, "systems too close");
        }
    }
    let last = m.last().unwrap();
    assert!(last.hidden && last.class == "black_hole", "the last is a hidden black hole");
    assert_eq!(make(7), m, "the same seed makes the same map");
    assert_ne!(make(8), m, "another seed, another map");
}

pub(crate) fn sample() -> (StrategyDef, Campaign) {
    let (d, errors) = build(SAMPLE);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let c = Campaign::new(&d, 0, 42);
    (d, c)
}

#[test]
fn a_new_campaign_has_its_start() {
    let (d, c) = sample();
    assert_eq!(c.bases.len(), 1);
    assert_eq!(c.bases[0].modules.len(), 2, "the template: radar and lab");
    assert_eq!(c.craft.len(), 2);
    assert_eq!(c.pilots.len(), 2);
    assert_eq!(c.pilots[1].craft, Some(1), "pilots take the craft in order");
    assert!(c.known[d.topic("basics").unwrap()]);
    assert_eq!(c.stock_of(d.item("laser").unwrap()), 2);
    assert_eq!(c.recruits.len(), 3);
    assert!(c.systems[2].hidden, "c is 4000 away: beyond the 500 + 2500 sensors");
    assert_eq!(c.date(&d).to_string(), "2084-03-01");
}

#[test]
fn research_follows_prerequisites_and_unlocks() {
    let (d, mut c) = sample();
    let plasma = d.topic("plasma").unwrap();
    assert!(!c.available(&d, "items.plasma"), "locked until researched");
    c.start_research(&d, 0, plasma).unwrap();
    // 5 + 1 lab × 10 = 15 work units an hour: 1000 takes 67 hours.
    let events = c.advance(&d, 100.0);
    assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t.contains("Research complete"))), "{events:?}");
    assert!(c.hours > 66.0 && c.hours < 68.0, "stopped at completion: {}", c.hours);
    assert!(c.known[plasma] && c.available(&d, "items.plasma"));
    assert!(c.start_research(&d, 0, plasma).is_err(), "already known");
}

#[test]
fn requires_any_and_hidden_topics_wait_for_one_prerequisite_and_their_discovery() {
    let text = crate::content::strategy::tests::SAMPLE.replace(
            "  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}",
            "  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}\n  either: {size: 10, requires_any: [plasma, basics]}\n  both: {size: 10, requires: research(basics), requires_any: [plasma]}\n  secret: {size: 10, hidden: true}",
        );
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 42);
    let open = |c: &mut Campaign, id: &str| c.researchable(&d).contains(&d.topic(id).unwrap());
    assert!(open(&mut c, "either"), "basics is known: one of the two is enough");
    assert!(!open(&mut c, "both"), "requires and requires_any together");
    assert!(!open(&mut c, "secret"), "hidden until discovered");
    let mut events = Vec::new();
    let discover = crate::script::action::parse("discover(secret)", crate::script::action::EVENT_ACTIONS).unwrap();
    c.apply_actions(&d, &[discover], &mut events);
    assert!(open(&mut c, "secret"), "discovered");
    assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t.contains("New research"))));
}

#[test]
fn pilots_train_up_to_their_maximum_and_can_be_dismissed() {
    let text = crate::content::strategy::tests::SAMPLE
        .replace("pool: 3, names: [Ann, Bo]}", "pool: 3, names: [Ann, Bo], training: {gain: 10, cost: 100}}");
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 42);
    let before = c.pilots[0].stats[0];
    c.set_training(&d, 0, true).unwrap();
    let money = c.money;
    c.advance(&d, 24.0);
    let gained = c.pilots[0].stats[0] - before;
    assert!((gained - 10.0).abs() < 0.01 || c.pilots[0].stats[0] == 100.0, "a day's training: {gained}");
    assert!(c.money <= money - 99.0, "training costs");
    for _ in 0..20 {
        c.advance(&d, 24.0);
    }
    assert_eq!(c.pilots[0].stats[0], 100.0, "no further than the stat's maximum");
    let n = c.pilots.len();
    c.dismiss(0).unwrap();
    assert_eq!(c.pilots.len(), n - 1);
    assert!(c.dismiss(99).is_err());
}

#[test]
fn the_monthly_evaluation_rates_the_month_and_runs_its_actions() {
    // Two campaigns differing only in the catch-all rating's action.
    let month = |action: &str| {
        let text = format!(
            "{}\nevaluations:\n  - {{rating: Fine, when: month_score > 0}}\n  - {{rating: Bad, do: [{action}]}}\n",
            crate::content::strategy::tests::SAMPLE
        );
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 42);
        while !c.messages.iter().any(|m| m.text.starts_with("Monthly report")) {
            c.advance(&d, 24.0);
        }
        let report = c.messages.iter().find(|m| m.text.starts_with("Monthly report")).unwrap().text.clone();
        (report, c.money)
    };
    let (report, cut) = month("\"money(-1000)\"");
    let (_, plain) = month("");
    assert!(report.ends_with("rated Bad"), "nothing scored: the catch-all: {report}");
    assert_eq!(plain - cut, 1000.0, "its action ran");
}

#[test]
fn quarters_limit_the_roster_and_modules_can_be_dismantled() {
    let (d, mut c) = sample();
    c.advance(&d, 24.0 * 8.0); // the starting base's template finishes
    assert_eq!(c.quarters(&d), 6, "the hq houses six");
    c.money = 1e9;
    let mut hired = 0;
    while c.hire(&d, 0).is_ok() {
        hired += 1;
        if c.recruits.is_empty() {
            c.refresh_recruits(&d);
        }
    }
    let living = c.pilots.iter().filter(|p| p.state != PilotState::Dead).count();
    assert_eq!(living, 6, "hired {hired}, then no room");
    assert!(c.hire(&d, 0).unwrap_err().contains("quarters"));
    let n = c.bases[0].modules.len();
    let money = c.money;
    c.dismantle_module(&d, 0, 0).unwrap();
    assert_eq!(c.bases[0].modules.len(), n - 1);
    assert!(c.money > money, "half the cost back");
    assert!(c.dismantle_module(&d, 0, 99).is_err());
}

#[test]
fn queues_reorder_and_cancel_and_deliveries_can_be_lost() {
    let (d, mut c) = sample();
    c.money = 1e9;
    let plasma = d.item("plasma").unwrap();
    let laser = d.item("laser").unwrap();
    c.known.iter_mut().for_each(|k| *k = true);
    c.manufacture(&d, 0, Product::Item(plasma), 3).unwrap();
    c.manufacture(&d, 0, Product::Hull(0), 1).unwrap();
    assert_eq!(c.bases[0].jobs.len(), 2);
    c.raise_job(0, 1).unwrap();
    assert!(matches!(c.bases[0].jobs[0].product, Product::Hull(0)), "moved up");
    assert!(c.raise_job(0, 0).is_err(), "the first cannot move up");
    c.cancel_job(&d, 0, 1).unwrap();
    assert_eq!(c.bases[0].jobs.len(), 1, "an unstarted job is cancelled outright");
    // Every delivery lost.
    let text = format!("{}\neconomy: {{delivery_loss: 100%}}\n", crate::content::strategy::tests::SAMPLE);
    let (d2, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d2 = d2.unwrap();
    let mut c2 = Campaign::new(&d2, 0, 42);
    let before = c2.stock_of(laser);
    c2.buy(&d2, 0, Product::Item(laser), 2).unwrap();
    let events = c2.advance(&d2, 24.0 * 30.0);
    assert_eq!(c2.stock_of(laser), before, "lost on the way");
    assert!(c2.messages.iter().any(|m| m.text.contains("was lost")), "{events:?}");
}

#[test]
fn modules_bases_purchases_and_manufacture() {
    let (d, mut c) = sample();
    let lab = d.module("lab").unwrap();
    c.build_module(&d, 0, lab).unwrap();
    assert!(c.build_module(&d, 0, lab).is_err(), "the research limit is 2");
    assert_eq!(c.money, 990000.0);
    let works = d.module("works").unwrap();
    c.build_module(&d, 0, works).unwrap();
    c.buy(&d, 0, Product::Item(d.item("laser").unwrap()), 3).unwrap();
    c.buy(&d, 0, Product::Hull(0), 1).unwrap();
    while c.hours < 60.0 {
        c.advance(&d, 60.0 - c.hours);
    }
    assert_eq!(c.stock_of(d.item("laser").unwrap()), 5, "delivered after 48 h");
    assert_eq!(c.craft.len(), 3);
    assert_eq!(c.effect(&d, 0, "research_rate"), 20.0, "both labs working");
    // Manufacture (plasma guns need the research first).
    let plasma = d.item("plasma").unwrap();
    assert!(c.manufacture(&d, 0, Product::Item(plasma), 2).is_err());
    c.known[d.topic("plasma").unwrap()] = true;
    c.manufacture(&d, 0, Product::Item(plasma), 2).unwrap();
    while c.hours < 85.0 {
        c.advance(&d, 85.0 - c.hours);
    }
    assert_eq!(c.stock_of(plasma), 2, "200 work units each at 20 an hour");
    c.sell(&d, 0, d.item("laser").unwrap(), 5).unwrap();
    assert!(c.sell(&d, 0, d.item("laser").unwrap(), 1).is_err());
    // A second base: within reach of a system with no base. Asking first orders nothing.
    let (money, bases) = (c.money, c.bases.len());
    let price = c.can_build_base(&d, 0, 1).unwrap();
    assert_eq!((c.money, c.bases.len()), (money, bases), "only asked");
    c.money = price - 1.0;
    assert!(c.can_build_base(&d, 0, 1).unwrap_err().contains("not enough money"));
    c.money = money;
    c.build_base(&d, 0, 1, "Outpost").unwrap();
    assert_eq!(c.money, money - price);
    assert!(c.build_base(&d, 0, 1, "Again").is_err(), "one base per system");
}

/// With `manufacture.exclusive` what takes work to make is ordered from the works only.
#[test]
fn goods_that_are_made_are_not_sold_ready() {
    let text = SAMPLE.replace("sell_price: 500}", "sell_price: 500, prod_time: 50}");
    let (d, _) = build(&(text.clone() + "manufacture: {exclusive: true}\n"));
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 5);
    let laser = Product::Item(d.item("laser").unwrap());
    let money = c.money;
    assert!(c.buy(&d, 0, laser, 1).unwrap_err().contains("made to order"));
    assert_eq!(c.money, money, "nothing is charged");
    c.manufacture(&d, 0, laser, 1).unwrap();
    assert!(c.buy(&d, 0, Product::Hull(0), 1).is_err(), "the rocket takes work too");
    // By default they can be had either way.
    let (d, _) = build(&(text + "manufacture: {per_opp: 10}\n"));
    let d = d.unwrap();
    Campaign::new(&d, 0, 5).buy(&d, 0, laser, 1).unwrap();
}

#[test]
fn craft_are_fitted_from_the_store_and_fly_their_loadout() {
    let (d, mut c) = sample();
    let laser = d.item("laser").unwrap();
    // Two lasers in store, the rocket has two beam slots.
    let msg = c.fit_best(&d, 0).unwrap();
    assert!(msg.contains("Laser") || msg.contains("laser"), "{msg}");
    assert_eq!(c.stock_of(laser), 0);
    let l = c.loadout(&d, 0);
    assert_eq!((l.beams, l.missiles, l.shields), (vec!["laser".to_string(), "laser".to_string()], vec![], None));
    assert!(c.fit_best(&d, 1).is_err(), "nothing left for the second craft");
    // Refitting returns the old fit first.
    c.fit_best(&d, 0).unwrap();
    assert_eq!(c.craft[0].fit.len(), 2);
}

/// A new ship carries the best equipment researched so far, the next best on its inner
/// mounts, and nothing that is still to be researched, not even with its guns taken out.
#[test]
fn a_new_ship_carries_only_what_is_researched() {
    let text = SAMPLE.replace(
        "  laser: {kind: beam, cost: 1000, sell_price: 500}",
        "  laser: {kind: beam, cost: 1000, sell_price: 500}
  ray: {kind: beam, cost: 9000, requires: day >= 9}",
    ) + "factory_fit: {beam: [ray, laser]}
";
    let text = text.replacen("  rocket: {", "  rocket: {factory: {beam: [1, 2]}, ", 1);
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 5);
    let rocket = d.hull("rocket").unwrap();
    assert_eq!(c.loadout(&d, 0).beams, ["laser", "laser"], "no rays yet");
    c.hours = 24.0 * 9.0;
    c.add_craft(&d, rocket, 0);
    let new = c.craft.len() - 1;
    assert_eq!(c.loadout(&d, new).beams, ["ray", "laser"], "the best, then the next best");
    assert_eq!(c.loadout(&d, 0).beams, ["laser", "laser"], "older ships keep theirs");
    // Stripped, it flies the basic issue; its own equipment is in the store.
    c.clear_fit(&d, new).unwrap();
    assert_eq!(c.loadout(&d, new).beams, ["laser", "laser"]);
    assert_eq!(c.stock_of(d.item("ray").unwrap()), 1);
    // Mistakes are load errors.
    for (from, to, what) in [
        ("[ray, laser]", "[ray, lazer]", "no item 'lazer'"),
        ("beam: [1, 2]", "beam: [1, 2, 1]", "3 entries for 2 hard points"),
        ("beam: [1, 2]", "missile: []", "factory_fit names no missile"),
    ] {
        let (_, errors) = build(&text.replace(from, to));
        assert!(errors.iter().any(|e| e.contains(what)), "{what}: {errors:?}");
    }
}

#[test]
fn money_flows_monthly_with_costs() {
    let (d, mut c) = sample();
    let start = c.money;
    while c.hours < MONTH + 1.0 {
        c.advance(&d, MONTH + 1.0 - c.hours);
    }
    // Stipend 100000 + 20000 × 1 base; rent 1000; lab maintenance 500; 2 × 1000
    // hull upkeep; 2 × 2000 salaries.
    assert_eq!(c.money - start, 120000.0 - 1000.0 - 500.0 - 2000.0 - 4000.0);
    assert!(c.messages.iter().any(|m| m.text.starts_with("Monthly report")));
}

/// The sample with the original's pilot rules (RQ-S-10, RQ-S-11).
fn original_pilots() -> (StrategyDef, Campaign) {
    let text = SAMPLE.replace(
            "pilots: {stats: {flying: [25, 100]}, ranks: {rookie: 0, ensign: 3}, salary: 2000, recruit_fee: 5000, pool: 3, names: [Ann, Bo]}",
            "pilots:
  stats: {intelligence: [75, 75], accuracy: [60, 60], flying: [25, 25], psionics: [0, 0]}
  stat_max: 100
  ranks: {rookie: 0, ensign: 2, lieutenant: 10, lt_commander: 24, commander: 38}
  generate: {rank_roll: [0, 41, 61, 81, 96], bonus: {accuracy: {add: [0, 5, 10, 15, 20], times: intelligence}}}
  health: {max: {base: [10, 10], per_rank: [1, 1]}, per_day: 1, in_medical: 2, medical: medical}
  training: {every: 5d, stats: [accuracy, flying, psionics], factor: 0.0166667, add: 1, scale_by: intelligence, capacity: training}
  salary: {base: 4000, rank: [-1000, -500, 0, 750, 1500], brackets: {accuracy: [[25, -300], [96, 800]]}, kills: [[0, 0], [1, 50]]}
  recruit_fee: 5000
  pool: 3
  names: [Ann, Bo]",
        )
        .replace(
            "  radar: {group: sensor",
            "  bay: {group: medical, cost: 1, build_time: 1h, effects: {medical: 5, training: 5}}\n  radar: {group: sensor",
        )
        .replace("template: [radar, lab]", "template: [radar, lab, bay]");
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let c = Campaign::new(&d, 0, 9);
    (d, c)
}

#[test]
fn pilots_heal_train_and_are_paid_as_the_original() {
    let (d, mut c) = original_pilots();
    c.advance(&d, 2.0); // the bay is built
                        // Generated: a starting rank, its Accuracy bonus x Int / 100, health 10 + rank.
    for p in &c.pilots {
        let rank = Campaign::rank(&d, p);
        assert_eq!(p.stats[1], 60.0 + ([0.0, 5.0, 10.0, 15.0, 20.0][rank] * 0.75f32).trunc(), "{rank}");
        assert_eq!((p.max_health, p.health), (10.0 + rank as f32, 10.0 + rank as f32));
    }
    // Healing: 2 a day in the bay, so 4 -> 10+ in a few days, then flying again.
    let k = 0;
    c.pilots[k].craft = Some(0);
    let full = c.pilots[k].max_health;
    c.pilot_back(&d, 0, 4.0);
    assert!(matches!(c.pilots[k].state, PilotState::Injured(_)));
    c.advance(&d, 24.0 * 2.0);
    assert!((c.pilots[k].health - 8.0).abs() < 0.01, "{}", c.pilots[k].health);
    c.advance(&d, 24.0 * (full - 8.0) as f64 / 2.0 + 1.0);
    assert_eq!((c.pilots[k].health, c.pilots[k].state), (full, PilotState::Ready));
    // Training: a 75-Int pilot's Accuracy 60 gains trunc(0.75 x 60 x 0.1 / 6 + 1) = 1
    // in 5 days (Flying 25: +1).
    c.pilots[k].stats[1] = 60.0;
    c.set_training(&d, k, true).unwrap();
    c.advance(&d, 24.0 * 5.0);
    assert_eq!((c.pilots[k].stats[1], c.pilots[k].stats[2]), (61.0, 26.0));
    // Salary: a commander with 96 Accuracy and a kill: 4,000 + (1,500 + 800 + 50) / 12.
    c.pilots[k].experience = 40.0;
    c.pilots[k].stats[1] = 96.0;
    c.pilots[k].kills = 1;
    assert!((Campaign::salary(&d, &c.pilots[k]) - (4000.0 + 2350.0 / 12.0)).abs() < 0.01);
    // Below 0 health in battle: dead.
    c.pilot_back(&d, 0, -1.0);
    assert_eq!(c.pilots[k].state, PilotState::Dead);
    // The battle record carries the health.
    c.pilots[1].craft = Some(1);
    let rec = c.battle_pilot(&d, 1).unwrap();
    assert_eq!((rec.health, rec.accuracy, rec.intelligence), (Some(c.pilots[1].health), c.pilots[1].stats[1], 75.0));
}

#[test]
fn a_pilot_who_ejected_unhurt_flies_again_after_the_days_off() {
    // With `pilots.health` a pilot can be off duty at full health (a wrecked hangar).
    let (d, mut c) = original_pilots();
    c.pilots[0].state = PilotState::Injured(c.hours + 48.0);
    c.advance(&d, 24.0);
    assert!(matches!(c.pilots[0].state, PilotState::Injured(_)));
    c.advance(&d, 25.0);
    assert_eq!(c.pilots[0].state, PilotState::Ready);
}

#[test]
fn a_remembered_craft_is_followed_as_others_are_lost() {
    // Craft 4 of five; those at 1 and then (of the four left) 3 go: it was the second.
    assert_eq!(follow_craft(4, &[1]), Some(3));
    assert_eq!(follow_craft(4, &[1, 3]), None);
    assert_eq!(follow_craft(0, &[1, 3]), Some(0));
}

#[test]
fn a_topic_finished_by_other_means_frees_the_base_and_tells_the_story() {
    let (d, mut c) = sample();
    let t = d.topic("plasma").unwrap();
    c.bases[0].studies = vec![labs::Study { topic: t, labs: 0 }];
    c.learn(t);
    assert!(c.known[t] && c.story.research_pending);
    assert_eq!(c.bases[0].research(), None);
}

#[test]
fn battle_damage_stays_on_craft_mends_by_the_day_and_saves() {
    let text = SAMPLE.to_string() + "craft_damage: {repair_per_day: 10%}\n";
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 5);
    c.pilots[0].craft = Some(0);
    c.pilots[1].craft = Some(1);
    // A flown battle brings craft 0 back at 30 % hull.
    c.set_condition(&d, 0, [0.3, 1.0, 1.0, 0.5, 0.5]);
    assert_eq!(c.craft[0].condition, Some([0.3, 1.0, 1.0, 0.5, 0.5]));
    // An off-screen battle running: it saves and loads with the campaign.
    c.offscreen.push(autoresolve::Offscreen {
        contact: 9,
        units: Vec::new(),
        station: None,
        began: 2.0,
        next_round: 12.0,
        last_round: 7.0,
        destroyed: vec!["saucer".into()],
        wrecked: vec![2],
        outcomes: vec![("win".into(), vec!["salvage".into()])],
    });
    let packs = [save::PackRef { id: "t".into(), version: "1".into() }];
    let back = save::read(&save::write(&c, &d, "t", &packs), &d, &packs).unwrap();
    assert_eq!((back.craft[0].condition, back.offscreen.clone()), (c.craft[0].condition, c.offscreen.clone()));
    c.offscreen.clear();
    // A day at home: +10 % of each bank.
    c.advance(&d, 24.0);
    let v = c.craft[0].condition.unwrap();
    assert!((v[0] - 0.4).abs() < 1e-4 && (v[3] - 0.6).abs() < 1e-4, "{v:?}");
    // Joining a running battle in real time (RQ-C-21): it stops, its damage stays.
    let hurt = autoresolve::Unit {
        side: 0,
        craft: Some(0),
        class: "rocket".into(),
        hull_max: 100.0,
        hull: 20.0,
        shield_max: 10.0,
        shields: [10.0, 0.0],
        armor_max: 10.0,
        armor: [10.0, 10.0],
        beam: 1.0,
        missile: 0.0,
        rounds: 0,
        offence: 0.5,
        attack: 0.0,
        alive: true,
    };
    c.offscreen.push(autoresolve::Offscreen { contact: 4, units: vec![hurt], ..back.offscreen[0].clone() });
    assert!(c.fighting(4) && c.join_offscreen(&d, 4) && !c.fighting(4));
    assert_eq!(c.craft[0].condition, Some([0.2, 1.0, 0.0, 1.0, 1.0]));
    // A craft destroyed off-screen is lost with its pilot.
    c.apply_craft_states(&d, &[(1, None)]);
    assert_eq!(c.craft.len(), 1);
    assert_eq!(c.pilots[1].state, PilotState::Dead);
}

/// A save tells the level it was played at before it is read, so the app can load the
/// content at that level first (`per_level` values resolve at load).
#[test]
fn a_save_names_its_difficulty_before_it_is_read() {
    let (d, errors) = build(SAMPLE);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let c = Campaign::new(&d, 1, 5);
    let packs = [save::PackRef { id: "t".into(), version: "1".into() }];
    let text = save::write(&c, &d, "t", &packs);
    assert_eq!(save::difficulty_of(&text), Some(1));
    assert_eq!(save::difficulty_of("not: [a save"), None);
}

/// Content loaded at a level resolves `per_level` values at that level — the default
/// campaign's saucer scout aims 0.15 at its first level and 0.6 at its last — and a
/// campaign started from it takes the level (the app's New Game).
#[test]
fn content_resolves_per_level_values_at_the_chosen_level() {
    let load = |level: &str| {
        crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            campaign: Some("default".into()),
            difficulty: Some(level.into()),
            ..Default::default()
        })
        .unwrap()
    };
    let first = load("cadet");
    let levels = first.rules.difficulty_levels.clone();
    let last = load(levels.last().unwrap());
    assert_eq!((first.rules.difficulty, last.rules.difficulty), (0, levels.len() - 1));
    let aim = |c: &crate::content::Content| {
        let r = &c.rules;
        r.behaviour(r.behaviour_id("saucer_scout").unwrap()).skill.aim
    };
    // (The values are the pack's to change: only that they differ by level is tested.)
    assert!(aim(&first) < aim(&last), "{} {}", aim(&first), aim(&last));
    let def = last.rules.strategy.as_ref().unwrap();
    assert_eq!(Campaign::new(def, last.rules.difficulty, 1).difficulty, levels.len() - 1);
}

#[test]
fn a_seen_contact_may_turn_on_the_base_that_saw_it() {
    // A probe heading for system b, reacting with certainty; the home base at a sees
    // 500 (hub) + 2,500 (radar) = 3,000 map units.
    let text = SAMPLE.replace(
            "raids:\n",
            "raids:\n  probe: {mission: m1, faction: enemy, every: 24h, chance: 0%, target: system, speed: 10, react_on_detect: 100%}\n",
        );
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    assert_eq!(d.raids[0].react_on_detect, 1.0);
    let mut c = Campaign::new(&d, 0, 7);
    c.advance(&d, 48.0); // the radar is built
    assert_eq!(c.sensor_range(&d, 0), 3000.0);
    let probe = |pos: [f32; 2]| Contact {
        id: 50,
        raid: 0,
        pos,
        dest: [3000.0, 0.0],
        target_base: None,
        detected: false,
        route: Vec::new(),
        plan: None,
        piece: None,
        leaves_at: None,
    };
    // Out of range: unseen, on course.
    c.contacts.push(probe([0.0, 3500.0]));
    c.advance(&d, 0.1);
    assert!(!c.contacts[0].detected && c.contacts[0].target_base.is_none());
    // Inside: seen, and it turns on the base.
    c.contacts[0] = probe([0.0, 2900.0]);
    c.advance(&d, 0.1);
    let k = &c.contacts[0];
    assert!(k.detected);
    assert_eq!((k.target_base, k.dest), (Some(0), c.systems[c.bases[0].system].pos));
}

#[test]
fn generated_systems_draw_planets_from_their_class() {
    let text = SAMPLE.to_string() + "star_classes: {yellow: {weight: 1, planets: [4]}, black_hole: {weight: 0}}\n";
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    assert_eq!(d.star_classes[0].planets, vec![4]);
    let mut rng = 3;
    let systems = generate_map(&d, [20000.0, 20000.0], (6, 6), &[], 1, &mut rng);
    assert_eq!(systems.len(), 6);
    for s in &systems {
        assert_eq!(s.planets, if s.class == "black_hole" { 0 } else { 4 }, "{}", s.class);
    }
}

#[test]
fn raids_are_detected_intercepted_and_fought() {
    let (d, mut c) = sample();
    c.flags.push("raids".into()); // the sample's raid only flies once this is set
    let mut battle = None;
    let mut detected = false;
    for _ in 0..200 {
        for e in c.advance(&d, 24.0) {
            match e {
                Event::Notice(t, _) if t.starts_with("Contact") => {
                    detected = true;
                    let id = c.contacts.iter().find(|x| x.detected).unwrap().id;
                    c.intercept(&d, id, &[0]).unwrap();
                }
                Event::Battle { contact } => battle = Some(contact),
                _ => {}
            }
        }
        if battle.is_some() {
            break;
        }
    }
    assert!(detected, "a raid every day is seen on the way in");
    let id = battle.expect("the interception reached it");
    // The automatic save written before the battle: loading it meets the contact again.
    let text = save::write(&c, &d, "sample", &[]);
    let mut again = save::read(&text, &d, &[]).unwrap();
    assert!(again.advance(&d, 1.0).contains(&Event::Battle { contact: id }), "asked again after loading");
    c.battle_result(&d, id, "win", &["score(station_defended)".into(), "salvage".into()], 3);
    assert!(c.contacts.iter().all(|x| x.id != id), "a won battle removes the contact");
    assert_eq!(c.score, 150.0);
    assert_eq!(c.pilots[0].kills, 3);
    assert!(c.craft[0].away.is_some(), "flying home");
    // A lost pilot: the craft is gone, the pilot injured or dead.
    let before = c.craft.len();
    c.contacts.push(Contact {
        id: 99,
        raid: 0,
        pos: [0.0, 0.0],
        dest: [0.0, 0.0],
        target_base: None,
        detected: true,
        route: Vec::new(),
        plan: None,
        piece: None,
        leaves_at: None,
    });
    c.craft[1].away = Some((99, [0.0, 0.0]));
    c.battle_result(&d, 99, "killed", &[], 0);
    assert_eq!(c.craft.len(), before - 1);
    assert_ne!(c.pilots[1].state, PilotState::Ready);
}

/// RQ-C-18 end to end: the default campaign given the hourly auto-resolve fights its
/// interceptions off-screen in game time and keeps flying (D-24).
#[test]
fn pilots_have_names_of_their_own_while_the_list_lasts() {
    let content = crate::content::Content::load(&crate::content::ContentConfig {
        pack_dirs: crate::content::checkout_dirs(),
        no_original: true,
        campaign: Some("default".into()),
        ..Default::default()
    })
    .unwrap();
    let def = content.rules.strategy.clone().unwrap();
    for seed in 0..20 {
        let c = Campaign::new(&def, 1, seed);
        let mut names: Vec<&str> = c.pilots.iter().chain(&c.recruits).map(|p| p.name.as_str()).collect();
        let n = names.len();
        assert!(n <= def.pilots.as_ref().unwrap().names.len(), "the list is long enough to begin with");
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), n, "seed {seed}");
    }
    // Put together from parts, in the pattern's order.
    let mut def = def;
    let rules = def.pilots.as_mut().unwrap();
    rules.name = Some("{first} \"{call}\" {last}".into());
    rules.name_parts = vec![
        ("last".into(), vec!["Frost".into()]),
        ("first".into(), vec!["Ann".into()]),
        ("call".into(), (0..40).map(|n| format!("C{n}")).collect()),
    ];
    let c = Campaign::new(&def, 1, 5);
    assert!(c.pilots.iter().all(|p| p.name.starts_with("Ann \"C") && p.name.ends_with("\" Frost")));
    // A list that is missing: the plain names.
    def.pilots.as_mut().unwrap().name_parts[0].1.clear();
    let c = Campaign::new(&def, 1, 5);
    assert!(def.pilots.as_ref().unwrap().names.contains(&c.pilots[0].name));
}

#[test]
fn a_squadron_can_be_called_home_or_sent_after_another_contact() {
    let content = crate::content::Content::load(&crate::content::ContentConfig {
        pack_dirs: crate::content::checkout_dirs(),
        no_original: true,
        campaign: Some("default".into()),
        ..Default::default()
    })
    .unwrap();
    let def = content.rules.strategy.clone().unwrap();
    let mut c = Campaign::new(&def, 1, 7);
    let home = c.systems[c.bases[0].system].pos;
    let far = [home[0] + 5000.0, home[1]];
    for id in [71, 72] {
        c.contacts.push(Contact {
            id,
            raid: 0,
            pos: far,
            dest: far,
            target_base: None,
            detected: id == 71,
            route: Vec::new(),
            plan: None,
            piece: None,
            leaves_at: None,
        });
    }
    assert_eq!(def.max_launch, 4, "the pack's `launch:` is read");
    assert!(c.recall(&def, 0).is_err(), "still in its hangar");
    c.intercept(&def, 71, &[0, 1]).unwrap();
    assert_eq!(c.squadron(0), [0, 1]);
    assert!(c.squadron(2).is_empty(), "the third stayed behind");
    assert!(c.redirect(&def, 0, 72).is_err(), "not detected");
    c.contacts[1].detected = true;
    c.redirect(&def, 1, 72).unwrap();
    assert_eq!((c.battle_party(&def, 71).len(), c.battle_party(&def, 72).len()), (0, 2), "the whole squadron turns");
    c.recall(&def, 0).unwrap();
    assert!(c.recall(&def, 0).is_err(), "it is on its way");
    c.contacts.clear();
    for _ in 0..48 {
        c.advance(&def, 1.0);
    }
    assert!(c.craft.iter().all(|k| k.away.is_none()), "home again");
}

#[test]
fn interceptions_are_fought_off_screen_by_the_hour() {
    let content = crate::content::Content::load(&crate::content::ContentConfig {
        pack_dirs: crate::content::checkout_dirs(),
        no_original: true,
        campaign: Some("default".into()),
        ..Default::default()
    })
    .unwrap();
    let mut def = content.rules.strategy.clone().unwrap();
    let doc = crate::formats::yaml::parse("model: hourly\noffence: {gunnery: 1, divisor: 100}\n").unwrap();
    def.auto_resolve = crate::content::autoresolve::AutoResolveDef::parse(Some(crate::content::schema::Get(&doc)));
    def.craft_damage = Some(crate::content::autoresolve::CraftDamage {
        repair_per_day: 0.1,
        banks_on_landing: false,
        rounds_spent: false,
        ..Default::default()
    });
    let c = super::autoplay_with(&def, Some(&content.rules), Campaign::new(&def, 1, 11), 120.0);
    let fought = c.messages.iter().filter(|m| m.text.starts_with("Auto-resolved battle")).count();
    assert!(fought >= 3, "{fought} off-screen battles");
    assert!(c.messages.iter().any(|m| m.text.contains("under way")));
    // Its losses are real: craft destroyed in them are gone with their pilots.
    assert!(c.messages.iter().any(|m| m.text.ends_with("was destroyed")) || c.craft.len() == 3);
}

#[test]
fn the_default_campaign_runs_six_months() {
    let content = crate::content::Content::load(&crate::content::ContentConfig {
        pack_dirs: crate::content::checkout_dirs(),
        no_original: true,
        campaign: Some("default".into()),
        ..Default::default()
    })
    .unwrap();
    let def = content.rules.strategy.as_ref().expect("the default campaign has a strategy layer");
    // Loaded through the rules builder: its evaluations reach the strategy layer.
    assert!(!def.evaluations.is_empty(), "evaluations must pass through the rules");
    assert!(def.priorities.is_some() && def.flights.endurance.is_some(), "and so must these");
    let mut c = super::autoplay(def, 3, 180.0);
    assert!(c.hours >= 180.0 * 24.0);
    assert!(c.known.iter().filter(|k| **k).count() >= 4, "research progressed: {:?}", c.known);
    assert!(c.messages.iter().filter(|m| m.text.starts_with("Monthly report")).count() >= 5);
    assert!(c.messages.iter().any(|m| m.text.starts_with("Battle with")), "raids were fought");
    assert!(c.money > 0.0, "solvent after six months: {:.0}", c.money);
    // And it saves and loads. (What a screen has still to hear of is not saved.)
    c.removed_craft.clear();
    c.removed_facilities.clear();
    c.notices.clear();
    c.tally = None;
    c.field_held = false;
    let packs = [save::PackRef { id: "default".into(), version: "test".into() }];
    let text = save::write(&c, def, "default", &packs);
    assert_eq!(save::read(&text, def, &packs).unwrap(), c);
}

/// A craft brought home whole gives what it carried: nobody can fit it before it is
/// understood, nor ever buy or make it, and what its crew is here for is learned step by step.
#[test]
fn a_captured_visitor_gives_what_nobody_sells_and_its_secrets_one_by_one() {
    let content = crate::content::Content::load(&crate::content::ContentConfig {
        pack_dirs: crate::content::checkout_dirs(),
        no_original: true,
        campaign: Some("default".into()),
        ..Default::default()
    })
    .unwrap();
    let def = content.rules.strategy.as_ref().unwrap();
    let mut c = Campaign::new(def, 1, 3);
    let topic = |id: &str| def.topic(id).unwrap();
    let chain = ["visitor_recordings", "visitor_engine", "visitor_survey", "visitor_purpose"].map(topic);
    let open = |c: &mut Campaign| -> Vec<usize> {
        c.advance(def, 1.0);
        chain.iter().copied().filter(|t| c.researchable(def).contains(t)).collect()
    };
    assert!(open(&mut c).is_empty(), "nothing is known of them at the start");
    c.launch_visitor(def, &def.visitors.as_ref().unwrap().flights[0]);
    let id = c.contacts.last().unwrap().id;
    let actions = ["score(visitors_met)".to_string(), "capture".into(), "captured(visitor_triangle)".into()];
    c.battle_result(def, id, "win", &actions, 0);
    let lance = def.item("plasma_lance").unwrap();
    assert_eq!(c.stock_of(lance), 1);
    assert!(c.contacts.iter().all(|k| k.id != id));

    // In store, but a mystery.
    assert!(!c.understood(def, lance));
    c.fit_best(def, 0).unwrap();
    assert!(c.craft[0].fit.iter().all(|(_, i)| *i != lance));
    c.learn(topic("plasma_lances"));
    assert!(c.understood(def, lance));
    assert!(c.buy(def, 0, Product::Item(lance), 1).is_err(), "not for sale");
    assert_eq!(def.items[lance].prod_time, 0.0, "nor made");

    // One answer opens the next question.
    for (k, t) in chain.iter().enumerate() {
        assert_eq!(open(&mut c), [*t], "step {k}");
        c.learn(*t);
    }
}

/// Saves name a star by its number: the first seven are those of saves from before 0.22.103,
/// and new stars go after all the others.
#[test]
fn the_default_maps_stars_keep_their_numbers() {
    let content = crate::content::Content::load(&crate::content::ContentConfig {
        pack_dirs: crate::content::checkout_dirs(),
        no_original: true,
        campaign: Some("default".into()),
        ..Default::default()
    })
    .unwrap();
    let def = content.rules.strategy.as_ref().unwrap();
    let ids: Vec<&str> = def.map.systems.iter().map(|s| s.id.as_str()).collect();
    let first = ["mercury_gate", "ajax", "cinder", "vesta_reach", "tycho_drift", "nebula_haven", "dark_moon"];
    assert_eq!(ids[..7], first);
    assert_eq!((ids[7], ids[ids.len() - 1], ids.len()), ("halley_post", "umbra", 47));
    // A save of the first seven gains the rest.
    let mut c = Campaign::new(def, 1, 3);
    c.systems.truncate(7);
    c.logistics.surveyed.truncate(7);
    c.logistics.reserves.truncate(7);
    let c = save::read(&save::write(&c, def, "default", &[]), def, &[]).unwrap();
    assert_eq!((c.systems.len(), c.logistics.reserves.len(), c.logistics.surveyed.len()), (47, 47, 47));
}

#[test]
fn testbed_cheats_do_what_they_say() {
    let (d, mut c) = sample();
    let money = c.money;
    c.cheat_payday();
    assert_eq!(c.money, money + 1_000_000.0);
    c.build_module(&d, 0, d.module("works").unwrap()).unwrap();
    c.cheat_quickbase();
    assert!(c.bases[0].modules.iter().all(|m| m.ready_at <= c.hours));
    c.cheat_knowitall();
    assert!(c.known.iter().all(|k| *k));
    c.contacts.push(Contact {
        id: 5,
        raid: 0,
        pos: [10.0, 0.0],
        dest: [0.0, 0.0],
        target_base: None,
        detected: true,
        route: Vec::new(),
        plan: None,
        piece: None,
        leaves_at: None,
    });
    let k = c.cheat_jump(5).unwrap();
    assert_eq!(c.battle_party(&d, 5), vec![k]);
}

#[test]
fn manufacture_is_paid_per_unit_and_salvage_names_the_raid_by_id() {
    let (d, mut c) = sample();
    c.build_module(&d, 0, d.module("works").unwrap()).unwrap();
    c.cheat_quickbase();
    let plasma = d.item("plasma").unwrap();
    c.known[d.topic("plasma").unwrap()] = true;
    let before = c.money;
    c.manufacture(&d, 0, Product::Item(plasma), 2).unwrap();
    assert_eq!(c.money, before, "nothing paid until a unit starts");
    c.advance(&d, 1.0);
    assert_eq!(c.money, before - 5000.0, "the first unit's cost");
    // Salvage: recorded by raid id, which salvaged(x) conditions name.
    c.contacts.push(Contact {
        id: 7,
        raid: 0,
        pos: [0.0, 0.0],
        dest: [0.0, 0.0],
        target_base: None,
        detected: true,
        route: Vec::new(),
        plan: None,
        piece: None,
        leaves_at: None,
    });
    c.battle_result(&d, 7, "win", &["salvage".into()], 1);
    assert_eq!(c.salvaged, vec!["raid".to_string()]);
}

#[test]
fn lane_maps_route_along_lanes() {
    let (d, c) = sample();
    // Lanes a-b and a-c only: b to c goes through a.
    let (a, b, cc) = (0, 1, 2);
    assert_eq!(c.lane_route(&d, b, cc), vec![c.systems[a].pos, c.systems[cc].pos]);
    assert_eq!(c.lane_route(&d, a, b), vec![c.systems[b].pos]);
    assert!(c.lane_route(&d, a, a).is_empty());
    assert_eq!(c.nearest_system([2900.0, 100.0]), b);
}

/// Checks that nothing in a campaign points at something that is not there.
fn assert_consistent(def: &StrategyDef, c: &Campaign) {
    for k in &c.craft {
        assert!(k.base < c.bases.len() && k.hull < def.hulls.len(), "craft {k:?}");
    }
    for p in &c.pilots {
        assert!(p.craft.is_none_or(|k| k < c.craft.len()), "pilot {}", p.name);
    }
    for b in &c.bases {
        assert!(b.system < c.systems.len() && b.base_type < def.base_types.len());
        assert!(b.modules.iter().all(|m| m.module < def.modules.len()));
        assert!(b.studies.iter().all(|s| s.topic < def.research.len()));
    }
    for k in &c.contacts {
        assert!(k.raid < def.raids.len() && k.target_base.is_none_or(|b| b < c.bases.len()));
        assert!(k.plan.is_none_or(|p| p < def.story.plans.len()));
    }
    for f in &c.logistics.facilities {
        assert!(f.system < c.systems.len());
    }
    // Facilities keep to their limit. So do the bases' stores, but for what was recovered in
    // battle: an artefact a topic needs is taken even into a full store (`recover_artefact`).
    assert!(!c.over_capacity(def).iter().any(|o| o.contains(" at ")), "{:?}", c.over_capacity(def));
    for b in 0..c.bases.len() {
        let needed = |i: usize| def.research.iter().any(|t| t.requires_item.contains(&def.items[i].id));
        let stock = c.bases[b].stock.iter().filter(|(i, _)| needed(*i));
        let artefacts: f32 = stock.map(|(i, n)| def.items[*i].size * *n as f32).sum();
        let (cap, used) = c.storage(def, b);
        assert!(cap.is_none_or(|cap| used - artefacts <= cap + 1e-3), "{:?}", c.over_capacity(def));
    }
    assert!(c.money.is_finite() && c.score.is_finite());
}

#[test]
fn the_default_campaign_runs_a_year_with_its_story_and_stays_consistent() {
    let content = crate::content::Content::load(&crate::content::ContentConfig {
        pack_dirs: crate::content::checkout_dirs(),
        no_original: true,
        campaign: Some("default".into()),
        ..Default::default()
    })
    .unwrap();
    let def = content.rules.strategy.as_ref().unwrap();
    // A month at a time, checking as it goes: arcs only move forward.
    let mut c = Campaign::new(def, 1, 11);
    let mut last_arc = c.story.arc_step.clone();
    for month in 1..=12 {
        let next = super::autoplay_from(def, c, month as f64 * 30.0);
        c = next;
        assert_consistent(def, &c);
        for (a, b) in c.story.arc_step.iter().zip(&last_arc) {
            assert!(a >= b, "arc progress went backwards");
        }
        last_arc = c.story.arc_step.clone();
        if c.story.ending.is_some() {
            break;
        }
    }
    assert!(c.story.arc_step[0] >= 6, "the serial has moved on: {:?}", c.story.arc_step);
    assert!(c.story.plan_started[0], "the Eclipse Engine is under way");
    // Every condition the story names evaluates without trouble along the way.
    let mut c2 = c.clone();
    for (cond, _) in def.story.defeat.iter().chain(&def.story.victory) {
        let _ = c2.holds(def, Some(cond));
    }
}

#[test]
fn same_seed_same_campaign() {
    let (d, mut a) = sample();
    let mut b = Campaign::new(&d, 0, 42);
    a.advance(&d, 500.0);
    b.advance(&d, 500.0);
    assert_eq!(a, b);
}

/// The sample with a store limit, a depot, a hangar bay and a bunk room.
fn with_bases() -> (StrategyDef, Campaign) {
    let text = crate::content::strategy::tests::SAMPLE
            .replace(
                "  radar: {group: sensor, cost: 5000, build_time: 1d, effects: {sensor_range: 2500}}",
                "  radar: {group: sensor, cost: 5000, build_time: 1d, effects: {sensor_range: 2500}}
  big_radar: {group: sensor, cost: 9000, build_time: 1d, effects: {sensor_range: 6000}, requires: research(plasma)}
  depot: {group: store, cost: 1000, build_time: 1h, effects: {storage: 5}, on_destroyed: [stock]}
  bay: {group: hangar, cost: 4000, build_time: 10h, effects: {hangar: 2}, on_destroyed: [craft]}
  bunk: {group: bunks, cost: 1000, build_time: 1h, effects: {quarters: 1}, on_destroyed: [pilots]}",
            )
            .replace(
                "template: [radar, lab], sensor_range: 500, hangar: 4, quarters: 6}",
                "template: [sensor, lab, bay, bunk], sensor_range: 500, hangar: 0, quarters: 1, storage: 10, placement: base_distance(system) <= 3500}",
            );
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let c = Campaign::new(&d, 0, 42);
    (d, c)
}

#[test]
fn stores_hold_deliveries_and_output_to_their_capacity() {
    let (d, mut c) = with_bases();
    let (laser, plasma) = (d.item("laser").unwrap(), d.item("plasma").unwrap());
    c.money = 1e9;
    assert_eq!(c.storage(&d, 0), (Some(10.0), 2.0), "the hub's 10, two lasers in store");
    c.buy(&d, 0, Product::Item(laser), 8).unwrap();
    assert!(c.buy(&d, 0, Product::Item(laser), 1).unwrap_err().contains("on its way"), "what is coming counts");
    c.advance(&d, d.delivery as f64 + 1.0);
    assert_eq!(c.storage(&d, 0).1, 10.0);
    // Manufacture waits for room, unpaid.
    c.known[d.topic("plasma").unwrap()] = true;
    c.build_module(&d, 0, d.module("works").unwrap()).unwrap();
    c.manufacture(&d, 0, Product::Item(plasma), 1).unwrap();
    c.advance(&d, 48.0);
    assert!(!c.bases[0].jobs[0].started, "no room: the job waits");
    c.sell(&d, 0, laser, 1).unwrap();
    c.advance(&d, 24.0);
    assert_eq!(c.stock_of(plasma), 1, "made once there was room");
    // A delivery that finds no room waits (announced once) and arrives when there is.
    let depot = d.module("depot").unwrap();
    c.build_module(&d, 0, depot).unwrap();
    c.advance(&d, 2.0);
    c.buy(&d, 0, Product::Item(laser), 5).unwrap();
    let k = c.bases[0].modules.iter().position(|m| m.module == depot).unwrap();
    c.bases[0].modules[k].wrecked = true; // the depot is lost before they arrive
    let events = c.advance(&d, d.delivery as f64 + 1.0);
    assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t.contains("no room"))), "{events:?}");
    assert_eq!(c.deliveries.len(), 1);
    assert!(c.deliveries[0].held);
    assert!(c.over_capacity(&d).is_empty());
    c.repair_module(&d, 0, k).unwrap();
    c.advance(&d, 5.0);
    assert_eq!(c.storage(&d, 0), (Some(15.0), 15.0), "arrived after the repair");
    assert!(c.deliveries.is_empty());
    // A full depot cannot be dismantled: its stock would have nowhere to go.
    let err = c.dismantle_module(&d, 0, k).unwrap_err();
    assert!(err.contains("nowhere to go"), "{err}");
}

#[test]
fn wrecked_modules_lose_what_they_held_until_repaired() {
    let (d, mut c) = with_bases();
    c.advance(&d, 24.0 * 8.0);
    assert_eq!(c.hangar(&d, 0), 2);
    assert_eq!(c.quarters(&d), 2);
    // Two pilots in two craft; a third hired, without a craft.
    c.money = 1e9;
    assert!(c.hire(&d, 0).unwrap_err().contains("quarters"));
    let mut events = Vec::new();
    let bay = c.bases[0].modules.iter().position(|m| def_id(&d, m) == "bay").unwrap();
    c.wreck_module(&d, 0, bay, &mut events);
    assert!(c.craft.is_empty(), "no hangar room left: both craft lost");
    assert!(c.pilots.iter().all(|p| matches!(p.state, PilotState::Injured(_))), "their pilots ejected");
    assert_eq!(c.hangar(&d, 0), 0, "a wreck does nothing");
    let bunk = c.bases[0].modules.iter().position(|m| def_id(&d, m) == "bunk").unwrap();
    c.wreck_module(&d, 0, bunk, &mut events);
    assert_eq!(c.pilots.iter().filter(|p| p.state == PilotState::Dead).count(), 1, "one bunk fewer");
    assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t.contains("wrecked") && t.contains("lost"))));
    // Repair: half the cost now, half the build time.
    let money = c.money;
    c.repair_module(&d, 0, bay).unwrap();
    assert_eq!(c.money, money - 2000.0);
    assert!(c.repair_module(&d, 0, bay).unwrap_err().contains("not damaged"));
    c.advance(&d, 4.0);
    assert_eq!(c.hangar(&d, 0), 0, "still under repair");
    c.advance(&d, 2.0);
    assert_eq!(c.hangar(&d, 0), 2, "working again after 5 hours");
    // A wreck is cleared for nothing.
    c.wreck_module(&d, 0, bunk, &mut events);
    let money = c.money;
    c.dismantle_module(&d, 0, bunk).unwrap();
    assert_eq!(c.money, money);
}

fn def_id(d: &StrategyDef, m: &ModuleInst) -> String {
    d.modules[m.module].id.clone()
}

#[test]
fn templates_take_the_best_module_and_placement_decides_where() {
    let (d, mut c) = with_bases();
    assert_eq!(def_id(&d, &c.bases[0].modules[0]), "radar", "the best sensor known at the start");
    c.money = 1e9;
    // b is 3000 from the base, c 4000: only b is within 3500.
    assert!(c.build_base(&d, 0, 2, "Far").unwrap_err().contains("cannot be built"));
    c.known[d.topic("plasma").unwrap()] = true;
    c.build_base(&d, 0, 1, "Second").unwrap();
    assert_eq!(def_id(&d, &c.bases[1].modules[0]), "big_radar", "the best sensor now");
    c.advance(&d, 24.0 * 8.0);
    c.build_base(&d, 0, 2, "Far").unwrap_err();
}

#[test]
fn a_whole_base_is_dismantled_with_its_craft_and_stock_moved() {
    let (d, mut c) = with_bases();
    c.money = 1e9;
    assert!(c.dismantle_base(&d, 0).unwrap_err().contains("last base"));
    c.build_base(&d, 0, 1, "Second").unwrap();
    c.advance(&d, 24.0 * 8.0);
    // The craft and the stock live at the first base; a delivery is on its way to it.
    c.buy(&d, 0, Product::Item(0), 3).unwrap();
    c.contacts.push(Contact {
        id: 99,
        raid: 0,
        pos: [0.0, 0.0],
        dest: [0.0, 0.0],
        target_base: Some(0),
        detected: false,
        route: Vec::new(),
        plan: None,
        piece: None,
        leaves_at: None,
    });
    let money = c.money;
    c.dismantle_base(&d, 0).unwrap();
    assert_eq!(c.bases.len(), 1);
    assert_eq!(c.bases[0].name, "Second");
    assert_eq!(c.craft.len(), 2, "rehoused: the second base's bay holds two");
    assert!(c.craft.iter().all(|k| k.base == 0));
    assert_eq!(c.stock_of(0), 2, "the lasers moved");
    assert_eq!(c.deliveries[0].base, 0, "the delivery goes to the remaining base");
    assert_eq!(c.contacts.last().unwrap().target_base, None, "the raid's target is gone");
    // Half the hub's 500000 and the working modules' cost back.
    assert!(c.money >= money + 250_000.0, "{} vs {money}", c.money);
    c.advance(&d, 100.0); // and the game goes on
}

#[test]
fn a_face_goes_with_its_name_and_stays_the_same() {
    let names = vec!["Ace".to_string(), "Vera".to_string()];
    assert_eq!(face_of("Vera", &names), 1);
    assert_eq!(face_of("Someone", &names), face_of("Someone", &[]), "from the letters");
    assert_ne!(face_of("Someone", &[]), face_of("Another", &[]));
}

#[test]
fn the_squadron_brings_its_own_damage_home_and_a_lost_craft_is_gone() {
    let (d, mut c) = sample();
    let first = c.craft[0].clone();
    c.craft.truncate(1);
    for name in ["Two", "Three"] {
        let mut x = first.clone();
        x.name = name.into();
        c.craft.push(x);
    }
    c.squadron_result(&d, &[(1, None, None), (2, Some([0.5, 1.0, 1.0, 1.0, 1.0]), None)]);
    let names: Vec<&str> = c.craft.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(names, [first.name.as_str(), "Three"], "the lost one is gone, the others moved down");
    let expected = d.craft_damage.is_some().then_some([0.5, 1.0, 1.0, 1.0, 1.0]);
    assert_eq!(c.craft[1].condition, expected);
}

#[test]
fn a_module_stands_where_it_was_put() {
    let view = "\n    view: {class: hub, slots: [a, b, c], takes: {c: [production]}, modules: {default: pod}}";
    let (mut d, mut c) = sample();
    assert!(c.build_module_at(&d, 0, 0, 0).is_err(), "a base type without a view has no points");
    let g = crate::formats::yaml::parse(&format!("x:{view}\n")).unwrap();
    d.base_types[c.bases[0].base_type].view = crate::content::strategy::BaseView::of(g.get("x").unwrap());
    let g = crate::formats::yaml::parse("x: {view: {class: hub, defences: [gun, shield]}}\n").unwrap();
    let mut v = crate::content::strategy::BaseView::of(g.get("x").unwrap()).unwrap();
    assert_eq!((v.defence_mark("shield"), v.defence_mark("lab")), (Some(None), None), "in the usual colour");
    v.defence_marks = vec![("gun".into(), [0.0, 0.0, 1.0])];
    assert_eq!((v.defence_mark("gun"), v.defence_mark("shield")), (Some(Some([0.0, 0.0, 1.0])), None));
    let (lab, works) = (d.module("lab").unwrap(), d.module("works").unwrap());
    c.bases[0].modules.clear();
    // Older saves name no point: the first ones free.
    c.build_module(&d, 0, lab).unwrap();
    assert_eq!(c.module_places(&d, 0), [Some(0)]);
    assert!(c.build_module_at(&d, 0, lab, 2).unwrap_err().contains("does not fit"));
    assert!(c.build_module_at(&d, 0, works, 0).unwrap_err().contains("already"));
    assert!(c.build_module_at(&d, 0, works, 9).is_err());
    c.build_module_at(&d, 0, works, 2).unwrap();
    assert_eq!(c.module_places(&d, 0), [Some(0), Some(2)]);
    // Taking the first away leaves the other where it is, and a save remembers it.
    c.dismantle_module(&d, 0, 0).unwrap();
    assert_eq!(c.module_places(&d, 0), [Some(2)]);
    let back = save::read(&save::write(&c, &d, "x", &[]), &d, &[]).unwrap();
    assert_eq!(back.bases[0].modules, c.bases[0].modules);
    // Point c is made for works alone: with a and b in use a third lab finds no room.
    c.bases[0].modules.clear();
    d.base_types[c.bases[0].base_type].limits.clear();
    c.build_module(&d, 0, lab).unwrap();
    c.build_module(&d, 0, lab).unwrap();
    let money = c.money;
    assert!(c.build_module(&d, 0, lab).unwrap_err().contains("no free attachment point"));
    assert_eq!(c.money, money, "and nothing is paid");
    c.build_module(&d, 0, works).unwrap();
    assert_eq!(c.module_places(&d, 0), [Some(0), Some(1), Some(2)]);
    // A lab that a save has on point c moves to one that takes it.
    c.bases[0].modules.truncate(1);
    c.bases[0].modules[0].slot = Some(2);
    assert_eq!(c.module_places(&d, 0), [Some(0)]);
}

/// A new craft takes the lowest number free in its class: a lost one's, not one more than
/// there are, which another may bear.
#[test]
fn a_new_craft_takes_a_lost_ones_number() {
    let (d, _) = build(SAMPLE);
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 1);
    c.craft.clear();
    for _ in 0..3 {
        c.add_craft(&d, 0, 0);
    }
    let class = d.hulls[0].id.to_uppercase();
    c.craft.remove(0);
    c.rename_craft(0, "Lucky Lady").unwrap(); // the second: its number is free as well
    for _ in 0..3 {
        c.add_craft(&d, 0, 0);
    }
    let names: Vec<&str> = c.craft.iter().map(|k| k.name.as_str()).collect();
    let want = [3, 1, 2, 4].map(|n| format!("{class}-{n}"));
    assert_eq!(names, ["Lucky Lady", &want[0], &want[1], &want[2], &want[3]]);
}

/// `upgrades:` — the old module works until the new one takes its place, at the lower price.
#[test]
fn a_module_is_upgraded_in_place_and_works_meanwhile() {
    let text = crate::content::strategy::tests::SAMPLE.replace(
        "  radar: {group: sensor, cost: 5000, build_time: 1d, effects: {sensor_range: 2500}}",
        "  radar: {group: sensor, cost: 5000, build_time: 1d, effects: {sensor_range: 2500}}
  big_radar: {group: sensor, upgrades: radar, cost: 9000, build_time: 2d, effects: {sensor_range: 6000}}",
    );
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 42);
    let (radar, big) = (d.module("radar").unwrap(), d.module("big_radar").unwrap());
    let k = c.module_to_upgrade(&d, 0, big).expect("the base has a radar");
    let before = c.sensor_range(&d, 0);
    assert_eq!(c.module_price(&d, 0, big), (4000.0, 48.0), "the difference of the two prices");
    c.money = 10_000.0;
    c.build_module(&d, 0, big).unwrap();
    assert_eq!(c.money, 6000.0);
    assert!(c.build_module(&d, 0, big).unwrap_err().contains("already being upgraded"));
    assert_eq!(c.sensor_range(&d, 0), before, "no gap in the coverage");
    // A save keeps the work.
    let packs = [save::PackRef { id: "t".into(), version: "1".into() }];
    let back = save::read(&save::write(&c, &d, "t", &packs), &d, &packs).unwrap();
    assert_eq!(back.bases[0].modules, c.bases[0].modules);
    c.advance(&d, 47.0);
    assert_eq!(c.bases[0].modules[k].module, radar);
    c.advance(&d, 2.0);
    assert_eq!((c.bases[0].modules[k].module, c.bases[0].modules[k].upgrade), (big, None));
    assert_eq!(c.sensor_range(&d, 0), before + 3500.0);
    // With no radar to start from it is built whole, at its own price.
    c.bases[0].modules.remove(k);
    assert_eq!(c.module_price(&d, 0, big), (9000.0, 48.0));
    // A wreck loses the work on it too.
    c.bases[0].modules.push(ModuleInst { module: radar, ready_at: 0.0, wrecked: false, slot: None, upgrade: None });
    c.build_module(&d, 0, big).unwrap();
    let last = c.bases[0].modules.len() - 1;
    c.bases[0].modules[last].wrecked = true;
    assert!(c.module_to_upgrade(&d, 0, big).is_none(), "a wreck is repaired first");
}

/// The way to the Eclipse Engine: cosmium-115 from the mining station, a drive made of it,
/// charts from the flagship, and then a star that no lane leads to.
#[test]
fn the_eclipse_engine_is_reached_with_the_drive_that_needs_no_lanes() {
    let content = crate::content::Content::load(&crate::content::ContentConfig {
        pack_dirs: crate::content::checkout_dirs(),
        no_original: true,
        campaign: Some("default".into()),
        ..Default::default()
    })
    .unwrap();
    let def = content.rules.strategy.as_ref().unwrap();
    let mut c = Campaign::new(def, 1, 3);
    c.flags.push("dominion_returned".into());
    let topic = |id: &str| def.topic(id).unwrap();
    let contact = |c: &Campaign, raid: &str| c.contacts.iter().find(|x| def.raids[x.raid].id == raid).map(|x| x.id);
    let (metal, drive) = (def.item("cosmium_115").unwrap(), def.item("void_drive").unwrap());
    let system = |c: &Campaign, id: &str| c.systems.iter().position(|s| s.id == id).unwrap();
    let (moon, umbra) = (system(&c, "dark_moon"), system(&c, "umbra"));
    assert!(c.systems[moon].hidden && c.systems[umbra].hidden, "nobody knows of them");
    assert!(!c.available(def, "items.void_drive") && !c.researchable(def).contains(&topic("cosmium_115")));

    // Chapter 10 waits on the map until the vessel is taken whole.
    c.fire_event(def, def.story.event("harvest").unwrap());
    let id = contact(&c, "belt_harvest").expect("a place on the map");
    assert!(c.contacts.iter().any(|x| x.id == id && x.detected));
    c.battle_result(def, id, "lose", &[], 0);
    let id = contact(&c, "belt_harvest").expect("still there after a defeat");
    c.battle_result(def, id, "win", &["recover(cosmium_115, 8)".into()], 0);
    assert_eq!((c.stock_of(metal), contact(&c, "belt_harvest")), (8, None));
    assert!(c.researchable(def).contains(&topic("cosmium_115")));

    // A sphere blows up and cannot be taken: what it leaves behind opens its topic. (Without it
    // the drive could never be built, nor the Engine reached.)
    let sphere = topic("visitor_spheres");
    assert!(!content.rules.ship(content.rules.ship_id("visitor_sphere").unwrap()).capturable);
    assert!(!c.researchable(def).contains(&sphere));
    c.fire_event(def, def.story.event("harvest").unwrap());
    let id = contact(&c, "belt_harvest").unwrap();
    c.battle_result(def, id, "win", &["destroyed(visitor_sphere)".into()], 1);
    assert!(c.researchable(def).contains(&sphere), "the grain is studied");

    // The drive wants every visitor's craft understood, and every engine and rocket known.
    let all: Vec<usize> = (0..def.research.len()).collect();
    let kept = ["lane_free_drive", "visitor_wedges", "engine_location"].map(topic);
    all.iter().filter(|t| !kept.contains(t)).for_each(|t| c.known[*t] = true);
    assert!(!c.researchable(def).contains(&kept[0]), "one of the three craft is missing");
    c.known[kept[1]] = true;
    assert!(c.researchable(def).contains(&kept[0]));
    c.learn(kept[0]);
    assert!(c.available(def, "items.void_drive"));
    let two = parts_of(def, Product::Item(drive)).iter().find(|(g, _)| g == "cosmium_115").unwrap().1;
    assert_eq!(8.0 / two, 4.0, "enough for four craft");

    // The charts of the flagship, and no other ship's.
    assert!(!c.researchable(def).contains(&kept[2]));
    c.fire_event(def, def.story.event("flagship").unwrap());
    let id = contact(&c, "flagship").unwrap();
    c.battle_result(def, id, "win", &["set_flag(flagship_taken)".into()], 0);
    assert!(c.researchable(def).contains(&kept[2]));
    c.known[kept[2]] = true;
    c.fire_event(def, def.story.event("ch10").unwrap());
    assert!(!c.systems[moon].hidden && contact(&c, "engine_works").is_some());
    let (from, to) = (c.systems[c.bases[0].system].pos, c.systems[moon].pos);
    assert!(c.can_reach(def, from, to).is_err(), "no lane leads there");
    assert!(!c.flies_straight(def, &[0]));
    c.craft[0].fit.retain(|(slot, _)| slot != "engine");
    c.craft[0].fit.push(("engine".into(), drive));
    assert!(c.flies_straight(def, &[0]));

    // A drive that is shot down brings a pod within reach, on the next day's check.
    c.take_stock(0, metal, 8);
    c.lose_craft(0);
    c.story.arc_step[0] = u16::MAX as _;
    for _ in 0..30 {
        c.advance(def, 1.0);
    }
    let id = contact(&c, "cargo_pod").expect("a pod");
    c.battle_result(def, id, "win", &["recover(cosmium_115, 2)".into()], 0);
    assert_eq!(c.stock_of(metal), 2);
}

/// Leaving a topic that only this base studies loses what was done (`switching: lose_progress`),
/// and the campaign says so beforehand; with a second base on it nothing is lost.
#[test]
fn a_topic_left_behind_loses_its_progress() {
    let (d, errors) = build(SAMPLE);
    assert!(errors.is_empty(), "{errors:?}");
    let mut d = d.unwrap();
    d.research_model.switching_loses = true;
    let mut c = Campaign::new(&d, 0, 1);
    let now = c.researchable(&d)[0];
    let old = (0..d.research.len()).find(|t| *t != now).expect("the sample has two topics");
    c.bases[0].studies = vec![labs::Study { topic: old, labs: 0 }];
    assert_eq!(c.lost_by_switching(&d, 0, now), None, "not begun yet");
    c.progress[old] = 5.0;
    assert_eq!(c.lost_by_switching(&d, 0, old), None, "the same topic");
    assert_eq!(c.lost_by_switching(&d, 0, now), Some(old));
    c.start_research(&d, 0, now).unwrap();
    assert_eq!(c.progress[old], 0.0);
}

/// `pilots.promotion` and `rescue: field_held`: every pilot who comes back is judged by their
/// own record, and one shot down is only brought home from a field that was held.
#[test]
fn pilots_rise_by_their_record_and_are_picked_up_from_a_held_field() {
    let text = SAMPLE.replace(
        "ranks: {rookie: 0, ensign: 3}",
        "ranks: {rookie: 0, ensign: 3, captain: 8}, promotion: {stats: {flying: [0, 5, 9]}, health: [0, 0]}, rescue: field_held",
    );
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 3);
    let p = c.pilots.iter().position(|p| p.craft == Some(0)).expect("a pilot in the first craft");
    c.pilots[p].stats[0] = 50.0;
    // (A recruit comes with a record of their own; this one starts from nothing.)
    (c.pilots[p].kills, c.pilots[p].missions, c.pilots[p].points) = (0, 0, 0.0);
    // Two points in one mission: 2 / 1 + 1 = 3, not above 3.
    c.pilots_flew(&d, &[(0, 2, 2.0)]);
    assert_eq!((Campaign::rank(&d, &c.pilots[p]), c.pilots[p].missions, c.pilots[p].kills), (0, 1, 2));
    // Two more: 4 / 2 + 2 = 4.
    c.pilots_flew(&d, &[(0, 2, 2.0)]);
    assert_eq!((Campaign::rank(&d, &c.pilots[p]), c.pilots[p].stats[0]), (1, 55.0));
    // A battle's result adds nothing on top.
    c.battle_result(&d, 999, "win", &[], 5);
    assert_eq!((c.pilots[p].missions, c.pilots[p].kills), (2, 4));
    // Shot down: picked up when the field was held, else missing.
    let mut lost = c.clone();
    (c.field_held, lost.field_held) = (true, false);
    c.squadron_result(&d, &[(0, None, None)]);
    lost.squadron_result(&d, &[(0, None, None)]);
    assert_eq!((c.pilots[p].state, c.pilots[p].craft), (PilotState::Ready, None));
    assert_eq!(lost.pilots[p].state, PilotState::Dead);
}

/// `opened_by_item`: a recovered item opens its topic although the requirements do not hold,
/// and only while one is in stock.
#[test]
fn a_recovered_item_opens_its_topic_early() {
    let text = SAMPLE.replace(
        "requires: research(basics), unlocks: [items.plasma]",
        "requires: research(basics), opened_by_item: laser",
    );
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 3);
    let (topic, item) = (d.topic("plasma").unwrap(), d.item("laser").unwrap());
    c.known.iter_mut().for_each(|k| *k = false);
    c.bases.iter_mut().for_each(|b| b.stock.clear());
    assert!(!c.researchable(&d).contains(&topic));
    c.recover_artefact(&d, 0, item);
    assert!(c.researchable(&d).contains(&topic));
    c.bases.iter_mut().for_each(|b| b.stock.clear());
    assert!(!c.researchable(&d).contains(&topic));
}

/// A platform or an outpost that fell pays nothing and gives no technicians until it is back.
#[test]
fn a_fallen_outpost_is_out_of_use_for_a_time() {
    let mut o = outposts::Outpost { opps: vec![(1, 0), (1, 0)], platforms_down: vec![0.0, 50.0], ..Default::default() };
    assert!(o.platform_stands(0, 10.0) && !o.platform_stands(1, 10.0) && o.platform_stands(1, 50.0));
    assert!(!o.platform_stands(2, 10.0), "it has no third platform");
    o.down_until = 30.0;
    assert!(!o.stands(10.0) && !o.platform_stands(0, 10.0) && o.platform_stands(0, 30.0));
}

/// `auto_resolve.undefended`: a base whose station falls is gone, with the craft in its hangars
/// and their pilots; without the rule a lost battle leaves it standing.
#[test]
fn a_base_falls_when_its_defence_is_lost() {
    let text = format!("{SAMPLE}\nauto_resolve: {{undefended: yes}}\n");
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let raid = |c: &Campaign, away: f32| Contact {
        id: 77,
        raid: 0,
        pos: [c.base_pos(0)[0] + away, c.base_pos(0)[1]],
        dest: c.base_pos(0),
        target_base: Some(0),
        detected: true,
        route: Vec::new(),
        plan: None,
        piece: None,
        leaves_at: None,
    };
    let mut c = Campaign::new(&d, 0, 3);
    let pilot = c.pilots.iter().position(|p| p.craft == Some(0)).expect("a pilot in the first craft");
    // Lost far from the base: the raid flies on and the base stands.
    c.contacts.push(raid(&c, 5000.0));
    c.battle_result(&d, 77, "lose", &[], 0);
    assert_eq!(c.bases.len(), 1);
    c.contacts.clear();
    c.contacts.push(raid(&c, 0.0));
    // What is told of it while it holds (`auto_resolve.status`).
    let mut told = d.clone();
    told.auto_resolve.as_mut().unwrap().status[0] = vec!["%s is hit".into(), "{place} is burning".into()];
    let name = c.bases[0].name.clone();
    assert_eq!(c.station_told(&told, 77, 1), Some(format!("{name} is hit")));
    assert_eq!(c.station_told(&told, 77, 2), Some(format!("{name} is burning")));
    assert_eq!((c.station_told(&told, 77, 3), c.station_told(&d, 77, 1)), (None, None));
    c.battle_result(&d, 77, "lose", &[], 0);
    assert!(c.bases.is_empty() && c.craft.is_empty() && c.contacts.is_empty());
    assert_eq!(c.pilots[pilot].state, PilotState::Dead);
    // It goes on without a base, until the story ends it.
    c.advance(&d, 48.0);
}

/// `manufacture.pay_order`: an order is paid whole when placed, the money must be there, and
/// cancelling gives back what has not been made.
#[test]
fn a_whole_order_can_be_paid_when_it_is_placed() {
    let text = format!("{SAMPLE}\nmanufacture: {{per_outpost: 0, per_opp: 0, pay_order: yes}}\n");
    let (d, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let mut d = d.unwrap();
    let i = d.item("laser").unwrap();
    d.items[i].prod_time = 10.0;
    let mut c = Campaign::new(&d, 0, 3);
    let price = production::unit_cost(&c, &d, Product::Item(i));
    assert!(price > 0.0);
    c.money = price * 3.0;
    assert!(c.manufacture(&d, 0, Product::Item(i), 4).is_err(), "too dear");
    c.manufacture(&d, 0, Product::Item(i), 3).unwrap();
    assert_eq!(c.money, 0.0);
    c.bases[0].jobs[0].count = 2; // one of them has been made since
    c.cancel_job(&d, 0, 0).unwrap();
    assert_eq!(c.money, price * 2.0);
    assert!(c.bases[0].jobs.is_empty());
}

/// `storage_limited`: a hub that holds nothing means no room, not room without end.
#[test]
fn a_store_can_be_limited_to_its_modules() {
    let mut d = build(SAMPLE).0.unwrap();
    let b = d.base_types.iter().position(|_| true).unwrap();
    d.base_types[b].storage = 0.0;
    let c = Campaign::new(&d, 0, 3);
    assert_eq!(c.storage(&d, 0).0, None);
    d.base_types[b].storage_limited = true;
    assert_eq!(c.storage(&d, 0).0, Some(c.effect(&d, 0, "storage")));
}

/// `pool_per_outpost` and `fee_year_less`: candidates by the number of outposts, made up as
/// they are hired, each at a price from their own pay.
#[test]
fn recruits_come_by_outposts_and_cost_by_their_pay() {
    let mut d = build(SAMPLE).0.unwrap();
    let p = d.pilots.as_mut().unwrap();
    (p.pool, p.pool_per_outpost, p.fee_year_less) = (5, 2, Some(1000.0));
    let mut c = Campaign::new(&d, 0, 3);
    c.outposts = vec![outposts::Outpost::default(); 2];
    c.recruits.clear();
    assert!(c.top_up_recruits(&d));
    assert_eq!(c.recruits.len(), 4);
    c.outposts.push(outposts::Outpost::default());
    c.top_up_recruits(&d);
    assert_eq!(c.recruits.len(), 5, "at most the pool");
    let fee = Campaign::hire_fee(&d, &c.recruits[0]);
    assert_eq!(fee, 12.0 * Campaign::salary(&d, &c.recruits[0]) - 1000.0);
    (c.money, d.shipments) = (fee as f64, None);
    c.hire(&d, 0).unwrap();
    assert_eq!((c.money, c.recruits.len()), (0.0, 5), "another took the place");
}

/// `craft_damage.rounds_spent`: missiles fired are missing until the craft lands, when they
/// come out of the base's store; a rack can be loaded in part, and gives back what is in it.
#[test]
fn fired_missiles_are_replaced_from_the_store() {
    let mut d = build(SAMPLE).0.unwrap();
    d.craft_damage = Some(crate::content::autoresolve::CraftDamage {
        repair_per_day: 1.0,
        banks_on_landing: true,
        rounds_spent: true,
        ..Default::default()
    });
    let i = d.item("laser").unwrap();
    d.items[i].rounds = 5;
    let mut c = Campaign::new(&d, 0, 3);
    let hull = c.craft[0].hull;
    d.hulls[hull].slots = vec![("missile".into(), 1)];
    d.items[i].kind = "missile".into();
    c.craft[0].fit.clear();
    let stock = |c: &Campaign| c.bases[0].stock.iter().find(|(x, _)| *x == i).map_or(0, |(_, n)| *n);
    let had = stock(&c);
    if had > 0 {
        c.take_stock(0, i, had);
    }
    let rounds = |c: &Campaign, d: &StrategyDef| c.loadout(d, 0).missiles.first().map_or(0, |(_, n)| *n);
    // Three in store: the rack takes them all and is two short.
    c.add_stock(0, i, 3);
    c.fit_point(&d, 0, "missile", 0, Some(i)).unwrap();
    assert_eq!((rounds(&c, &d), stock(&c)), (3, 0));
    // One left after a battle. It is still short on the way home, and is saved so.
    c.rounds_left(&d, 0, &[("laser".into(), 1)]);
    assert_eq!(rounds(&c, &d), 1);
    // With two in store the rack is filled up as far as that goes.
    c.add_stock(0, i, 2);
    c.reload(&d, 0);
    assert_eq!((rounds(&c, &d), stock(&c)), (3, 0));
    // Taken off, only what is in it goes back.
    c.fit_point(&d, 0, "missile", 0, None).unwrap();
    assert_eq!((stock(&c), c.craft[0].short.len()), (3, 0));
}

/// Guns shot off a craft leave their slots (`economy.parts_lost`): one of a pair can go, and
/// once all are gone the basic issue does not stand in for them until something is fitted.
#[test]
fn parts_destroyed_in_battle_leave_their_slots() {
    let (mut d, mut c) = sample();
    d.parts_lost = true;
    let (hull, gun) = (c.craft[0].hull, d.item("laser").unwrap());
    d.hulls[hull].slots = vec![("beam".into(), 2)];
    d.factory_fit = vec![("beam".into(), vec![gun])];
    c.craft[0].fit = vec![("beam".into(), gun), ("beam".into(), gun)];
    let guns = |c: &Campaign, d: &StrategyDef| c.loadout(d, 0).beams.len();
    c.parts_lost(&d, 0, &["laser".into(), "no_such_gun".into()]);
    assert_eq!((guns(&c, &d), c.craft[0].bare.len()), (1, 0));
    c.parts_lost(&d, 0, &["laser".into()]);
    assert_eq!(guns(&c, &d), 0);
    assert_eq!(c.loadout(&d, 0).bare, ["beam"], "no free guns instead");
    // It is saved so.
    let saved = save::read(&save::write(&c, &d, "t", &[]), &d, &[]).unwrap();
    assert_eq!(saved.craft[0].bare, ["beam"]);
    c.add_stock(0, gun, 1);
    c.fit_point(&d, 0, "beam", 0, Some(gun)).unwrap();
    assert!(c.loadout(&d, 0).bare.is_empty());
    // Without the rule nothing is lost.
    d.parts_lost = false;
    c.parts_lost(&d, 0, &["laser".into()]);
    assert_eq!(c.craft[0].fit.len(), 1);
}

/// A slot the hull declares `fixed` can have its item exchanged, never taken out
/// (the original's engines and targeting computers).
#[test]
fn a_fixed_slot_is_never_left_empty() {
    let mut d = build(SAMPLE).0.unwrap();
    let i = d.item("laser").unwrap();
    d.items[i].kind = "engine".into();
    let mut c = Campaign::new(&d, 0, 3);
    let hull = c.craft[0].hull;
    d.hulls[hull].slots = vec![("engine".into(), 1)];
    d.hulls[hull].fixed = vec!["engine".into()];
    c.craft[0].fit = vec![("engine".into(), i)];
    assert!(c.fit_point(&d, 0, "engine", 0, None).is_err());
    c.clear_fit(&d, 0).unwrap();
    assert_eq!(c.craft[0].fit, [("engine".to_string(), i)], "emptying the ship leaves it in");
    d.hulls[hull].fixed.clear();
    c.fit_point(&d, 0, "engine", 0, None).unwrap();
    assert!(c.craft[0].fit.is_empty());
}

/// A craft sells for a share of its hull and of what it carries, and its pilot stays; the
/// others keep their places on the form although the first one sold moves them up.
#[test]
fn craft_are_sold_for_a_share_of_their_worth() {
    use orders::OrderKind;
    let mut d = build(SAMPLE).0.unwrap();
    let mut c = Campaign::new(&d, 0, 3);
    let both = [(Product::Craft(0), 1), (Product::Craft(1), 1)];
    assert!(c.place_order(&d, 0, OrderKind::Sell, &both).is_err(), "not sold in this campaign");
    d.craft_sale = [0.8, 0.5];
    let laser = d.item("laser").unwrap();
    c.craft[0].fit = vec![("beam".into(), laser)];
    c.craft[1].fit.clear();
    let hull = d.hulls[c.craft[1].hull].cost as f64;
    let (a, b) = (c.craft_value(&d, 0), c.craft_value(&d, 1));
    assert!((b - hull * 0.8).abs() < 1.0);
    assert!((a - b - d.items[laser].cost as f64 * 0.5).abs() < 1.0, "the laser counts too");
    let (had, pilots) = (c.money, c.pilots.len());
    c.place_order(&d, 0, OrderKind::Sell, &both).unwrap();
    assert_eq!((c.craft.len(), c.pilots.len()), (0, pilots));
    assert!((c.money - had - a - b).abs() < 1.0);
}

/// `economy.craft_equipment` — a new craft is priced with what it comes with, so one bought and
/// sold again is always a loss.
#[test]
fn a_new_craft_is_priced_with_its_equipment() {
    let mut d = build(SAMPLE).0.unwrap();
    let mut c = Campaign::new(&d, 0, 3);
    let h = c.craft[0].hull;
    let laser = d.item("laser").unwrap();
    d.items[laser].requires = None;
    d.research.iter_mut().for_each(|t| t.unlocks.clear());
    d.factory_fit = vec![("beam".into(), vec![laser])];
    d.hulls[h].factory = vec![("beam".into(), vec![1, 1])];
    let (hull, gun) = (d.hulls[h].cost as f64, d.items[laser].cost as f64);
    assert!(gun > 0.0);
    assert!((c.hull_price(&d, h) - hull).abs() < 1.0, "the equipment comes free unless told");
    d.craft_equipment = 0.9;
    let price = c.hull_price(&d, h);
    assert!((price - hull - 2.0 * gun * 0.9).abs() < 1.0);
    assert_eq!(c.purchase_cost(&d, 0, Product::Hull(h), 2), price * 2.0);
    d.craft_sale = [0.8, 0.72];
    c.add_craft(&d, h, 0);
    let value = c.craft_value(&d, c.craft.len() - 1);
    assert!((value - price * 0.8).abs() < 1.0, "sold for 80 % of the price");
}

/// `replaces:` — a new module of a full group takes the old one's place, at the full price,
/// and works only when it is finished.
#[test]
fn a_module_takes_the_place_of_another_of_its_group() {
    let mut d = build(SAMPLE).0.unwrap();
    let mut c = Campaign::new(&d, 0, 3);
    let old = c.bases[0].modules[0].module;
    let mut better = d.modules[old].clone();
    better.id = "better".into();
    better.requires = None;
    better.upgrades = None;
    d.modules.push(better);
    let new = d.modules.len() - 1;
    let (group, t) = (d.modules[old].group.clone(), c.bases[0].base_type);
    d.base_types[t].limits = vec![(group.clone(), 1)];
    d.base_types[t].view = None;
    assert!(c.build_module(&d, 0, new).is_err(), "refused at the limit");
    d.base_types[t].replaces = vec![group];
    assert_eq!(c.module_replaced(&d, 0, new), Some(0));
    assert_eq!(c.module_replaced(&d, 0, old), None, "the same again gains nothing");
    c.money = 1e9;
    let n = c.bases[0].modules.len();
    c.build_module(&d, 0, new).unwrap();
    assert_eq!((c.bases[0].modules.len(), c.bases[0].modules[0].module), (n, new));
    assert!(!c.bases[0].modules[0].working(c.hours), "not ready yet");
    assert!((c.money - (1e9 - d.modules[new].cost as f64)).abs() < 1.0);
}

/// `clock.calendar_months`: months are as long as the calendar's.
#[test]
fn months_can_follow_the_calendar() {
    let mut d = build(SAMPLE).0.unwrap();
    assert_eq!(Campaign::month_after(&d, 0.0), MONTH);
    d.clock.calendar_months = true;
    d.start.date = crate::content::strategy::Date { year: 2067, month: 1, day: 1 };
    let c = Campaign::new(&d, 0, 3);
    assert_eq!(c.next_month, 31.0 * 24.0, "January");
    let february = Campaign::month_after(&d, c.next_month);
    let days = (february - c.next_month) / 24.0;
    assert!(days == 28.0 || days == 29.0, "{days}");
    assert_eq!((c.month_index(&d, c.next_month - 1.0), c.month_index(&d, february)), (0, 2));
}

/// `start.clustered`: the first system has near neighbours.
#[test]
fn a_clustered_start_has_near_neighbours() {
    let (d, _) = sample();
    let crowding = |m: &[StarSystem]| {
        let mut v: Vec<f32> = m[1..].iter().map(|s| distance(s.pos, m[0].pos)).collect();
        v.sort_by(f32::total_cmp);
        v[0] + v[1]
    };
    let (mut before, mut after) = (0.0, 0.0);
    for seed in 1..40u64 {
        let mut rng = seed * 977 + 1;
        let mut m = generate_map(&d, [10000.0, 10000.0], (20, 20), &[], 1, &mut rng);
        before += crowding(&m);
        start_among_neighbours(&mut m, [10000.0, 10000.0], &mut rng);
        after += crowding(&m);
        assert_eq!((m[0].id.as_str(), m[0].class == "black_hole"), ("s0", false));
    }
    assert!(after < before * 0.8, "{after} against {before}");
}

/// `shipments.refund_no_room`: what finds no room in the store on arrival goes back for its
/// price; without the key it waits.
#[test]
fn goods_without_room_go_back_for_their_price() {
    for refund in ["yes", "no"] {
        let text = format!("{SAMPLE}\nshipments: {{capacity: 100, speed: 100, refund_no_room: {refund}}}\n");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let mut d = d.unwrap();
        d.incomes.clear();
        let mut c = Campaign::new(&d, 0, 3);
        d.base_types[c.bases[0].base_type].storage = 0.0;
        d.base_types[c.bases[0].base_type].storage_limited = true;
        d.modules.iter_mut().for_each(|m| m.effects.retain(|(e, _)| e != "storage"));
        let i = d.item("laser").unwrap();
        d.items[i].size = 5.0;
        let had = c.stock_of(i);
        let money = c.money;
        c.deliveries.push(Delivery {
            product: Product::Item(i),
            base: 0,
            count: 2,
            arrive_at: c.hours,
            held: false,
            from_parts: false,
            from: None,
        });
        c.advance(&d, 0.5);
        assert_eq!(c.stock_of(i), had, "there is no room");
        assert_eq!(c.deliveries.is_empty(), refund == "yes");
        let back = if refund == "yes" { d.items[i].cost as f64 * 2.0 } else { 0.0 };
        assert!((c.money - money - back).abs() < 1.0, "{refund}: {} back", c.money - money);
    }
}

/// `outposts.sensors`: an outpost sees what is near it while it stands.
#[test]
fn an_outpost_sees_only_while_it_stands() {
    let (d, errors) = build(&format!("{SAMPLE}\noutposts: {{sensors: 1000}}\n"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 3);
    c.outposts = vec![outposts::Outpost { system: 1, ..Default::default() }];
    let at = c.systems[1].pos;
    let near = [at[0] + 900.0, at[1]];
    assert!(c.outpost_sees(&d, near) && !c.outpost_sees(&d, [at[0] + 1100.0, at[1]]));
    c.outposts[0].down_until = c.hours + 10.0;
    assert!(!c.outpost_sees(&d, near), "it has fallen");
    c.outposts[0].down_until = 0.0;
    d.outposts.as_mut().unwrap().sensors = 0.0;
    assert!(!c.outpost_sees(&d, at), "no sensors unless the rules give them");
}

/// Out of the sensors' reach a contact is lost, and the squadron after it flies to where it
/// was last seen; back in reach it is told of as found again.
#[test]
fn contacts_out_of_every_sensors_reach_are_lost_until_found_again() {
    let (mut d, mut c) = with_bases();
    d.map.lose_contacts = true;
    c.advance(&d, 24.0 * 8.0);
    let home = c.base_pos(0);
    c.contacts.clear();
    c.contacts.push(Contact {
        id: 71,
        raid: 0,
        pos: home,
        dest: [home[0] + 90_000.0, home[1]],
        target_base: None,
        detected: false,
        route: Vec::new(),
        plan: None,
        piece: None,
        leaves_at: None,
    });
    let mut events = Vec::new();
    c.detect_contacts(&d, &mut events);
    assert!(c.contacts[0].detected && !c.reacquired(71));
    c.craft[0].away = Some((71, home));
    // Far from everything the player has.
    c.contacts[0].pos = [home[0] + 80_000.0, home[1]];
    events.clear();
    c.detect_contacts(&d, &mut events);
    assert!(!c.contacts[0].detected);
    assert!(events.contains(&Event::Lost { contact: 71, craft: 0 }), "{events:?}");
    let (flight, _) = c.craft[0].away.unwrap();
    assert!(flight != 71 && c.craft[0].patrol == Some([home[0] + 80_000.0, home[1]]));
    // Found again; and never lost where the campaign does not ask for it.
    c.contacts[0].pos = home;
    events.clear();
    c.detect_contacts(&d, &mut events);
    assert!(c.contacts[0].detected && c.reacquired(71));
    d.map.lose_contacts = false;
    c.contacts[0].pos = [home[0] + 80_000.0, home[1]];
    c.detect_contacts(&d, &mut events);
    assert!(c.contacts[0].detected);
}

/// `economy.dismantle_sells`: what a dismantled base holds is sold with it, and what was on its
/// way there is paid back; nothing moves to the other base.
#[test]
fn a_dismantled_base_can_sell_all_it_holds() {
    let (d, errors) = build(SAMPLE);
    assert!(errors.is_empty(), "{errors:?}");
    let mut d = d.unwrap();
    d.dismantle_sells = true;
    let mut c = Campaign::new(&d, 0, 3);
    let mut second = c.bases[0].clone();
    (second.name, second.system, second.modules) = ("Second".into(), 1, Vec::new());
    let laser = d.item("laser").unwrap();
    second.stock = vec![(laser, 2)];
    c.bases.push(second);
    c.deliveries.push(Delivery {
        product: Product::Item(laser),
        base: 1,
        count: 3,
        arrive_at: 1.0e6,
        held: false,
        from_parts: false,
        from: None,
    });
    let (before, stock, sale) = (c.money, c.bases[0].stock.clone(), c.sale_value(&d, laser, 2));
    let parts = c.bases[1].parts.iter().map(|m| d.modules[m.module].cost as f64).sum::<f64>();
    c.dismantle_base(&d, 1).unwrap();
    let expected = sale + 3.0 * d.items[laser].cost as f64 + parts * d.dismantle_refund as f64;
    assert!((c.money - before - expected).abs() < 0.5, "{} is not {expected}", c.money - before);
    assert_eq!((c.bases.len(), c.deliveries.len()), (1, 0));
    assert_eq!(c.bases[0].stock, stock, "nothing moved");
}

/// Without `promotion`: each pilot is credited with their own kills, whatever the battle was
/// about, and the result does not count them again.
#[test]
fn a_wingmans_kills_are_the_wingmans() {
    let (d, mut c) = sample();
    assert!(d.pilots.as_ref().unwrap().promotion.is_none());
    let pilots: Vec<usize> = (0..2).map(|k| c.pilots.iter().position(|p| p.craft == Some(k)).unwrap()).collect();
    for &p in &pilots {
        (c.pilots[p].kills, c.pilots[p].missions, c.pilots[p].experience) = (0, 0, 0.0);
    }
    let record = |c: &Campaign| -> Vec<(u32, u32, f32)> {
        pilots.iter().map(|&p| (c.pilots[p].kills, c.pilots[p].missions, c.pilots[p].experience)).collect()
    };
    // An interception: the leader shot down one, the wingman three; a station got the fifth.
    for x in &mut c.craft[..2] {
        x.away = Some((77, [0.0, 0.0]));
    }
    let mut settled = c.clone();
    c.pilots_flew(&d, &[(0, 1, 1.0), (1, 3, 3.0)]);
    c.battle_result(&d, 77, "win", &[], 5);
    assert_eq!(record(&c), [(1, 1, 2.0), (3, 1, 4.0)]);
    // A story mission has no contact, but counts all the same.
    c.pilots_flew(&d, &[(0, 0, 0.0), (1, 1, 1.0)]);
    c.mission_result(&d, "win", &[], 1);
    assert_eq!(record(&c), [(1, 2, 3.0), (4, 2, 6.0)]);
    // Settled without a battle: they share the kills.
    settled.battle_result(&d, 77, "win", &[], 5);
    assert_eq!(record(&settled), [(3, 1, 4.0), (2, 1, 3.0)]);
    // One who is shot down keeps the kills of that battle, and flew it once.
    c.pilots_flew(&d, &[(1, 2, 2.0)]);
    c.squadron_result(&d, &[(1, None, None)]);
    assert_eq!(record(&c)[1], (6, 3, 9.0));
}
