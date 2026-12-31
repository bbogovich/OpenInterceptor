//! Tests of `offer:`: each kind written out, the messages, the arcs of several mods, and what is
//! left out. All names and numbers are made up here.

use super::*;
use crate::content::rules::{build_with, RulesSource};
use crate::content::strategy::RaidTarget;
use crate::formats::yaml;

/// A small war: a chain of stars `home - b - c - d - e` with a side way `b - f`, one star no lane
/// leads to, a company, an enemy at home at `e`, and a story of two chapters.
pub(crate) const WAR: &str = "\
factions:
  guard: {name: Guard, hostile: [saucers]}
  saucers: {name: Saucers}
beams:
  popgun: {damage: 10, rate_of_fire: 2, range: 1km, speed: 1000}
  ray: {damage: 40, rate_of_fire: 2, range: 1km, speed: 1000}
  beam: {damage: 90, rate_of_fire: 1, range: 1km, speed: 1000}
  stopper: {damage: 15, rate_of_fire: 2, range: 1km, speed: 1000, effect: systems}
missiles:
  big_one: {speed: 500, hit_points: 9}
ships:
  dart: {model: m.obj, faction: guard, playable: true, hit_points: 100, beams: [popgun]}
  tug: {model: m.obj, faction: guard, hit_points: 100}
  saucer: {model: m.obj, faction: saucers, hit_points: 100, armor: 500, shields: 1000}
  drone: {model: m.obj, faction: saucers, hit_points: 50}
start: {date: 2084-03-01, money: 1000000, map: m, pilots: 2, bases: [{type: hq, system: home, name: Home}], craft: [{hull: dart, base: 0, count: 2}, {hull: tug, base: 0, count: 1}], research: [basics], stock: {popgun: 2}}
maps:
  m:
    kind: fixed
    travel: lanes
    systems: {home: {pos: [0, 0]}, b: {pos: [1000, 0]}, c: {pos: [2000, 0]}, d: {pos: [3000, 0]}, e: {pos: [4000, 0]}, f: {pos: [1000, 1000]}, lost: {pos: [0, 9000]}}
    lanes: [{between: [home, b]}, {between: [b, c]}, {between: [c, d]}, {between: [d, e]}, {between: [b, f]}]
research:
  basics: {size: 100}
  rays: {size: 1200, requires: research(basics), unlocks: [items.ray]}
  beams: {size: 2400, requires: research(rays), unlocks: [items.beam, items.stopper]}
  bombs: {size: 600, unlocks: [items.big_one]}
  dream: {size: 1, hidden: true}
research_model: {mode: labs, rate: 5 + module_count(lab) * 5, switching: keep_progress}
items:
  popgun: {kind: beam, cost: 10}
  ray: {kind: beam, cost: 100}
  beam: {kind: beam, cost: 1000}
  stopper: {kind: beam, cost: 1000}
  big_one: {kind: missile, cost: 1000}
hulls:
  dart: {cost: 1000, speed: 500, slots: {beam: 2}}
  tug: {cost: 1000, speed: 900, transport: yes}
base_modules:
  lab: {group: research, cost: 1, build_time: 1d}
base_types:
  hq: {cost: 5000, build_time: 1d, max_bases: 3, template: [lab], sensor_range: 9000, hangar: 9, quarters: 9}
facility_types:
  science_station: {name: Science station, role: research, cost: 0, time: 1h, buildable: no}
  outpost: {name: Outpost, role: research, cost: 0, time: 1h, buildable: no}
logistics: {ambush_chance: 0%}
corporations:
  scholars: {name: Scholars, money: 1, max_sites: 1, start: [{facility: science_station, system: f}]}
trade: {sales: 0%, expand: {chance: 0%, money: 1, reach: 1}}
raids:
  patrol: {mission: old_battle, faction: saucers, every: 24h, chance: 0%, from: e, speed: 100}
events:
  ch1: {arc: tale, when: day >= 1, do: [\"card(One | It begins)\"]}
  ch2: {arc: tale, when: day >= 10, do: [\"card(Two | It goes on)\", mission(old_battle)]}
arcs:
  tale: {steps: [ch1, ch2], gap: 1d, retry: 2d}
pilots: {stats: {flying: [25, 100]}, ranks: {rookie: 0}, salary: 1, recruit_fee: 1, pool: 3, names: [Ann, Bo]}
missions:
  old_battle: {name: Old, briefing: B, player: {class: choose}, roles: {foe: {class: drone}}, objectives: {win: destroyed_all(foe)}}
";

/// One mission against a saucer, with `offer`.
pub(crate) fn battle(id: &str, offer: &str) -> String {
    format!(
        "missions:\n  {id}: {{name: The {id}, briefing: B, player: {{class: choose}}, roles: {{foe: {{class: saucer}}}}, \
         objectives: {{win: destroyed_all(foe)}}, offer: {offer}}}\n"
    )
}

/// The war with the packs `mods` after it, as the game would load them.
pub(crate) fn load(mods: &[&str]) -> (Ruleset, Vec<String>) {
    let packs = std::iter::once(&WAR).chain(mods).enumerate();
    let sources: Vec<RulesSource> = packs
        .map(|(pack, text)| RulesSource {
            pack,
            file: format!("pack{pack}/rules/r.yaml"),
            doc: yaml::parse(text).unwrap(),
        })
        .collect();
    build_with(&sources, &Default::default(), &|_, _| None, None)
}

/// The same, which must be without a fault.
pub(crate) fn sound(mods: &[&str]) -> (Ruleset, StrategyDef) {
    let (rules, errors) = load(mods);
    assert!(errors.is_empty(), "{errors:#?}");
    let def = rules.strategy.clone().unwrap();
    (rules, def)
}

/// What is said of a mission with `offer`.
fn said(offer: &str) -> String {
    load(&[&battle("x", offer)]).1.join("\n")
}

#[test]
fn a_campaign_without_offers_is_built_as_it_always_was() {
    let (_, def) = sound(&[]);
    assert!(def.offers.is_empty());
    assert_eq!((def.raids.len(), def.story.events.len(), def.story.arcs[0].steps.len()), (1, 2, 2));
    // What an offer adds stands behind everything else, so nothing changes its place.
    let (_, with) = sound(&[&battle("x", "{by: contact}")]);
    assert_eq!(with.raids[0], def.raids[0]);
    assert_eq!(with.raids[1].id, "offer_x");
    assert_eq!(with.story.arcs, def.story.arcs);
}

#[test]
fn a_contact_becomes_a_raid() {
    let offer = "{by: contact, every: 5d, chance: 20%, months: [2, 5], requires: battles_won > 0 or day > 90, \
                 ready: {research: [rays], craft: 2, pilots: 1, items: [ray], tech: 1}, after: {won: again, rest: 4d}, \
                 approach: {name: Raiders, sighted: There, jumps: 3, speed: 180, known: yes, strikes: no, en_route: old_battle}}";
    let (_, def) = sound(&[&battle("x", offer)]);
    let r = &def.raids[1];
    assert_eq!((r.mission.as_str(), r.faction.as_str(), r.name.as_str()), ("x", "saucers", "Raiders"));
    assert_eq!((r.every, r.chance, r.speed, r.jumps), (120.0, 0.2, 180.0, Some(3)));
    assert_eq!(
        (r.target, r.known, r.strikes, r.en_route.as_deref()),
        (RaidTarget::Base, true, false, Some("old_battle"))
    );
    assert_eq!(r.after, Some(After { lost: true, won: true, rest: 96.0 }));
    // All conditions together, each asked for once.
    let mut c = crate::campaign::Campaign::new(&def, 0, 1);
    c.known[def.topic("rays").unwrap()] = true;
    c.story.battles_won = 1;
    c.hours = 61.0 * 24.0;
    assert!(!c.holds(&def, r.requires.as_ref()), "no ray yet");
    c.bases[0].stock.push((def.item("ray").unwrap(), 1));
    assert!(c.holds(&def, r.requires.as_ref()));
    c.hours = 59.0 * 24.0;
    assert!(!c.holds(&def, r.requires.as_ref()), "month 1");
    c.hours = 180.0 * 24.0;
    assert!(!c.holds(&def, r.requires.as_ref()), "month 6");
    c.hours = 61.0 * 24.0;
    c.craft.remove(0);
    assert!(!c.holds(&def, r.requires.as_ref()), "one fighter and a transport are not two fighters");
}

#[test]
fn what_is_left_out_has_its_default() {
    let (_, def) = sound(&[&battle("x", "{by: contact}")]);
    let (r, o) = (&def.raids[1], &def.offers[0]);
    assert_eq!((r.every, r.chance, r.name.as_str(), r.target), (EVERY, CHANCE, "The x", RaidTarget::Base));
    assert_eq!((r.after, r.requires.is_none()), (Some(After::default()), true));
    assert_eq!((o.mission.as_str(), o.id.as_str(), o.by, o.out.is_none()), ("x", "offer_x", By::Contact, true));
}

#[test]
fn a_place_becomes_a_raid_that_stays() {
    let (_, def) = sound(&[&battle("x", "{by: place, approach: {to: c, stays: 6d, known: yes}}")]);
    let r = &def.raids[1];
    assert_eq!((r.stays, r.at.as_deref(), r.target), (Some(144.0), Some("c"), RaidTarget::System));
    let (_, def) = sound(&[&battle("x", "{by: place, approach: {to: science_station, stays: 6d}}")]);
    assert_eq!(def.raids[1].at.as_deref(), Some("science_station"));
}

#[test]
fn a_message_becomes_an_event_with_its_own_clock() {
    let (_, def) = sound(&[&battle("x", "{by: message, every: 3d, card: 'A call | Help, us'}")]);
    let e = &def.story.events[2];
    assert_eq!((e.id.as_str(), e.every, e.arc, e.chance), ("offer_x", Some(72.0), None, CHANCE));
    assert_eq!((e.card(), e.offers()), (Some(("A call", "Help, us")), Some(("x", false))));
    // Without a title it is only a message, and one that waits is an assignment.
    let (_, def) = sound(&[&battle("x", "{by: message, waits: yes, card: Somebody calls}")]);
    let e = &def.story.events[2];
    assert_eq!((e.actions[0].name, e.card(), e.offers()), ("message", None, Some(("x", true))));
}

#[test]
fn a_chapter_joins_the_arc() {
    let (_, def) = sound(&[&battle("x", "{by: chapter, behind: ch1, after: {lost: never, rest: 5d}}")]);
    let ids = |def: &StrategyDef| -> Vec<String> {
        def.story.arcs[0].steps.iter().map(|&e| def.story.events[e].id.clone()).collect()
    };
    assert_eq!(ids(&def), ["ch1", "offer_x", "ch2"]);
    let e = &def.story.events[def.story.event("offer_x").unwrap()];
    assert_eq!((e.card_title(), e.replayable, e.retry, e.arc), (Some("The x"), Some(false), Some(120.0), Some(0)));
    // Several mods: those behind the same step in the order of the packs, one behind another's
    // mission wherever that is, and without `behind:` at the end.
    let mods = [
        battle("p", "{by: chapter, behind: q}"),
        battle("q", "{by: chapter, behind: ch1}"),
        battle("r", "{by: chapter, behind: ch1}"),
        battle("s", "{by: chapter, behind: old_battle}"),
        battle("t", "{by: chapter}"),
    ];
    let mods: Vec<&str> = mods.iter().map(String::as_str).collect();
    let (_, def) = sound(&mods);
    let found = ids(&def);
    assert_eq!(found.len(), 7);
    let at = |id: &str| found.iter().position(|x| x == id).unwrap();
    assert!(at("ch1") < at("offer_q") && at("offer_q") < at("offer_p") && at("offer_p") < at("ch2"), "{found:?}");
    assert!(at("ch1") < at("offer_r") && at("offer_q") < at("offer_r") && at("offer_r") < at("ch2"), "{found:?}");
    assert!(at("ch2") < at("offer_s"), "behind the chapter that offers old_battle: {found:?}");
}

#[test]
fn a_fault_names_the_mission_and_the_key() {
    let cases = [
        ("{by: raid}", "by: 'raid' is not one of contact"),
        ("{every: 3d}", "by: say how"),
        ("{by: attack}", "by: contact with approach: {to: base}"),
        ("{by: intelligence}", "requires: flag("),
        ("{by: contact, card: Hi}", "missions.x.offer.card: does not go with by: contact"),
        ("{by: chapter, every: 3d}", "missions.x.offer.every: does not go with by: chapter"),
        ("{by: message, approach: {to: base}}", "offer.approach: does not go with by: message"),
        ("{by: contact, approach: {stays: 3d}}", "approach.stays: does not go with by: contact; it is for by: place"),
        ("{by: place, approach: {to: c}}", "approach.stays: say how long"),
        ("{by: place, approach: {to: base, stays: 3d}}", "approach.to: a place does not lie"),
        ("{by: contact, ready: {research: [rayz]}}", "ready.research: unknown topic 'rayz' (did you mean 'rays'?)"),
        ("{by: contact, ready: {items: [gun]}}", "ready.items: unknown item 'gun'"),
        (
            "{by: contact, approach: {faction: saucer}}",
            "approach.faction: unknown faction 'saucer' (did you mean 'saucers'?)",
        ),
        ("{by: contact, approach: {from: nowhere}}", "approach.from: unknown star or faction 'nowhere'"),
        ("{by: contact, approach: {to: nowhere}}", "approach.to: unknown star or kind of place 'nowhere'"),
        ("{by: contact, approach: {from: e, jumps: 2}}", "approach.jumps: say either from: or jumps:"),
        ("{by: contact, approach: {en_route: none_such}}", "approach.en_route: unknown mission"),
        ("{by: chapter, arc: tail}", "offer.arc: unknown arc 'tail' (did you mean 'tale'?)"),
        ("{by: chapter, behind: ch9}", "offer.behind: the arc 'tale' has no step 'ch9'"),
        ("{by: chapter, after: {won: again}}", "after.won: a chapter that was won"),
        ("{by: contact, months: [3, 1]}", "months: expected [first, last]"),
        ("{by: contact, requires: reserch(rays)}", "missions.x.offer.requires: "),
        ("{by: message, requires: money}", "missions.x.offer.requires: "),
        // The schema's own message, with the file and the line.
        ("{by: contact, evry: 3d}", "evry"),
    ];
    for (offer, words) in cases {
        let all = said(offer);
        assert!(all.contains(words), "{offer}\n  should say: {words}\n  says: {all}");
        assert!(!all.contains("raids.offer_") && !all.contains("events.offer_"), "{all}");
    }
}

#[test]
fn a_faulty_offer_is_never_made() {
    for offer in ["{by: contact, requires: reserch(rays)}", "{by: message, requires: money}"] {
        let (rules, _) = load(&[&battle("x", offer)]);
        let def = rules.strategy.unwrap();
        assert!(def.offers[0].out.is_some(), "{offer}");
        let made = def.raids.iter().find(|r| r.id == "offer_x").map(|r| &r.requires);
        let made = made.or(def.story.events.iter().find(|e| e.id == "offer_x").map(|e| &e.when));
        assert_eq!(made, Some(&Some(Expr::Bool(false))));
    }
    let (rules, _) = load(&[&battle("x", "{by: contact, ready: {items: [gun]}}")]);
    assert!(rules.strategy.unwrap().offers.is_empty(), "nothing is written out");
}

#[test]
fn what_can_never_be_ready_is_left_out_and_the_story_goes_on() {
    for (ready, why) in [("{research: [dream]}", "'dream' can never be researched"), ("{tech: 2}", "never passes 1")] {
        let (_, def) = sound(&[&battle("x", &format!("{{by: chapter, behind: ch1, ready: {ready}}}"))]);
        let (_, reason) = def.offers[0].out.clone().unwrap();
        assert!(reason.contains(why), "{reason}");
        assert_eq!(def.story.arcs[0].steps.len(), 2, "no chapter waits for it");
    }
}

#[test]
fn an_offer_is_not_inherited() {
    let more = battle("x", "{by: contact}") + "  y: {inherit: x, name: Another}\n";
    let (rules, def) = sound(&[&more]);
    assert!(rules.missions.iter().any(|m| m.id == "y"));
    assert_eq!(def.offers.len(), 1);
}

#[test]
fn a_map_without_named_stars_or_lanes_says_so() {
    let drawn = "maps: {m: {kind: generated, travel: free, systems: 20, size: [9000, 9000]}}\nstar_classes: {yellow: {weight: 1}}\n";
    let war = WAR.replace("start: [{facility: science_station, system: f}]", "start: []");
    let mut cut = String::new();
    let mut skip = false;
    for line in war.lines() {
        skip = if line == "maps:" { true } else { skip && line.starts_with(' ') };
        if !skip {
            cut += line;
            cut.push('\n');
        }
    }
    let build = |offer: &str| {
        let texts = [cut.clone(), drawn.to_string(), battle("x", offer)];
        let sources: Vec<RulesSource> = texts
            .iter()
            .enumerate()
            .map(|(pack, t)| RulesSource { pack, file: format!("p{pack}/rules/r.yaml"), doc: yaml::parse(t).unwrap() })
            .collect();
        build_with(&sources, &Default::default(), &|_, _| None, None).1.join("\n")
    };
    assert!(build("{by: contact, approach: {jumps: 2}}").contains("no lanes to count"));
    assert!(build("{by: contact, approach: {from: sol}}").contains("drawn anew"));
}

/// The default campaign with a mod of these missions and rules.
fn default_with(name: &str, text: &str) -> crate::content::Content {
    use crate::content::{checkout_dirs, Content, ContentConfig};
    let root = std::env::temp_dir().join(format!("oi-offers-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("m/rules")).unwrap();
    std::fs::write(root.join("m/pack.yaml"), "id: m\nname: M\nversion: 1.0.0\n").unwrap();
    std::fs::write(root.join("m/rules/m.yaml"), text).unwrap();
    let content = Content::load(&ContentConfig {
        pack_dirs: checkout_dirs(),
        mods_dir: Some(root.clone()),
        no_original: true,
        campaign: Some("default".into()),
        ..Default::default()
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    content
}

/// Nothing of the default campaign changes: it has no offer, and with one from a mod everything
/// it has is as if the mod had written the raid, the event and the arc's step by hand.
#[test]
fn the_default_campaign_is_built_as_before() {
    let plain = default_with("none", "{}\n").rules.strategy.unwrap();
    assert!(plain.offers.is_empty());
    assert!(!plain
        .raids
        .iter()
        .map(|r| &r.id)
        .chain(plain.story.events.iter().map(|e| &e.id))
        .any(|i| i.starts_with("offer_")));
    let mission = |id: &str, offer: &str| {
        format!(
            "  {id}: {{name: N, briefing: B, player: {{class: choose}}, roles: {{foe: {{class: scout_saucer}}}}, \
             objectives: {{win: destroyed_all(foe)}}{offer}}}\n"
        )
    };
    let offered = String::from("missions:\n")
        + &mission("za", ", offer: {by: contact, months: [2, 9], approach: {jumps: 2}}")
        + &mission("zb", ", offer: {by: chapter}");
    let steps: Vec<&str> = plain.story.arcs[0].steps.iter().map(|&e| plain.story.events[e].id.as_str()).collect();
    let by_hand = String::from("missions:\n")
        + &mission("za", "")
        + &mission("zb", "")
        + "raids:\n  offer_za: {name: N, mission: za, faction: dominion, every: 9d, chance: 35%, target: base, jumps: 2, \
           after: {}, requires: day >= 60 and day < 300}\n"
        + "events:\n  offer_zb: {arc: serial, when: day >= 0, do: [card(N), mission(zb)], replayable: yes, retry: 3d}\n"
        + &format!("arcs:\n  serial: {{steps: [{}, offer_zb]}}\n", steps.join(", "));
    let (a, b) = (default_with("offered", &offered), default_with("by-hand", &by_hand));
    for c in [&a, &b] {
        assert!(c.errors.is_empty(), "{:?}", c.errors);
    }
    let (mut a, b) = (a.rules.strategy.unwrap(), b.rules.strategy.unwrap());
    assert_eq!(std::mem::take(&mut a.offers).len(), 2);
    assert!(a == b, "an offer is the same as its raid or event written by hand");
    // And what was there before keeps its place in every list.
    assert!(a.raids.iter().zip(&plain.raids).all(|(x, y)| x.id == y.id) && a.raids.len() == plain.raids.len() + 1);
    assert!(a.story.events.iter().zip(&plain.story.events).all(|(x, y)| x.id == y.id));
}
