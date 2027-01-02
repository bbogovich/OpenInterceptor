//! Tests of [`super`], most of them on the default campaign, whose pirates use all four parts.

use super::*;
use crate::campaign::save;
use crate::content::relations::Ties;
use crate::content::strategy::tests::{build, SAMPLE};

fn default_rules() -> Ruleset {
    let content = crate::content::Content::load(&crate::content::ContentConfig {
        pack_dirs: crate::content::checkout_dirs(),
        no_original: true,
        ..Default::default()
    });
    content.unwrap().rules
}

fn set(c: &mut Campaign, faction: &str, standing: f32) {
    c.story.standing.iter_mut().find(|(f, _)| f == faction).unwrap().1 = standing;
}

/// A campaign some weeks old in which the pirates like the player.
fn friends(def: &StrategyDef) -> Campaign {
    let mut c = Campaign::new(def, 0, 11);
    c.hours = 24.0 * 40.0;
    set(&mut c, "raiders", 70.0);
    c
}

/// The default rules with an invitation certain on the first day it may come.
fn certain(rules: &Ruleset) -> StrategyDef {
    let mut def = rules.strategy.clone().unwrap();
    let r = def.story.relations.as_mut().unwrap();
    r.ties.invites[0].chance = 1.0;
    def
}

/// Runs the invitations' own step until one comes.
fn invited(def: &StrategyDef, c: &mut Campaign) -> bool {
    (0..24 * 60).any(|_| {
        c.hours += 1.0;
        let mut events = Vec::new();
        step(c, def, 1.0, &mut events);
        events.contains(&Event::Invitation)
    })
}

#[test]
fn a_standing_returns_to_its_own_place_and_the_others_to_nothing() {
    let rules = default_rules();
    let def = rules.strategy.as_ref().unwrap();
    let mut c = Campaign::new(def, 0, 1);
    set(&mut c, "raiders", 40.0);
    set(&mut c, "cartel", 40.0);
    c.drift_standings(def);
    assert_eq!((c.story.standing("raiders"), c.story.standing("cartel")), (37.0, 38.0));
    for _ in 0..60 {
        c.drift_standings(def);
    }
    assert_eq!((c.story.standing("raiders"), c.story.standing("cartel")), (-70.0, 0.0));
    // From below it comes up again, and no farther.
    set(&mut c, "raiders", -71.0);
    c.drift_standings(def);
    assert_eq!(c.story.standing("raiders"), -70.0);
}

#[test]
fn pirates_who_like_the_player_raid_less_and_never_stop() {
    let rules = default_rules();
    let def = rules.strategy.as_ref().unwrap();
    let mut c = Campaign::new(def, 0, 1);
    let mut last = 1.1;
    for standing in [-70.0, -40.0, 0.0, 60.0, 100.0] {
        set(&mut c, "raiders", standing);
        let share = c.raid_share(def, "raiders", false);
        assert!(share > 0.0 && (share < last || standing <= -40.0), "{share} at {standing}");
        assert!(c.raids_allowed(def, "raiders") && c.is_enemy(def, "raiders"));
        last = share;
    }
    assert!((last - 0.35).abs() < 1e-4 && (c.raid_share(def, "raiders", true) - 0.15).abs() < 1e-4);
    // What the dice make of it.
    let flown = (0..4000).filter(|_| !c.called_off(def, "raiders", false)).count();
    assert!((1250..1550).contains(&flown), "{flown} of 4000");
    // Everybody else stops, as before.
    set(&mut c, "dominion", 0.0);
    assert!(!c.is_enemy(def, "dominion") && !c.raids_allowed(def, "dominion"));
}

#[test]
fn a_month_of_a_friendly_gang_has_fewer_of_its_raids_and_no_more_of_the_others() {
    let rules = default_rules();
    let def = rules.strategy.as_ref().unwrap();
    // How many contacts of the pirates, and of everybody, a plain plan of months launches.
    let flown = |standing: f32| {
        let mut n = (0, 0);
        for seed in 1..12 {
            let mut c = Campaign::new(def, 0, seed);
            // (Until the Dominion has shown itself nobody but the pirates flies.)
            c.flags.push("dominion_returned".into());
            while c.hours < 24.0 * 360.0 {
                c.hours += 1.0;
                set(&mut c, "raiders", standing);
                c.follow_tempo(def);
                for k in c.contacts.drain(..) {
                    let theirs = def.raids[k.raid].faction == "raiders";
                    n = (n.0 + u32::from(theirs), n.1 + u32::from(!theirs));
                }
            }
        }
        n
    };
    let (foes, friends) = (flown(-70.0), flown(100.0));
    assert!(friends.0 > 0 && (friends.0 as f32) < foes.0 as f32 * 0.6, "{friends:?} against {foes:?}");
    assert!((friends.1 as f32) < foes.1 as f32 * 1.35, "nobody fills the gap: {friends:?} against {foes:?}");
}

#[test]
fn a_campaign_without_the_keys_is_as_it_was() {
    let text = format!("{SAMPLE}\nrelations: {{dynamic: true, start: {{enemy: -60, reds: 80}}, drift: 5}}\n");
    let (def, errors) = build(&text);
    assert!(errors.is_empty(), "{errors:?}");
    let def = def.unwrap();
    assert_eq!(def.story.relations.as_ref().unwrap().ties, Ties::default());
    let mut c = Campaign::new(&def, 0, 3);
    // Neither asking nor stepping draws a lot.
    let dice = c.rng;
    assert!(!c.called_off(&def, "enemy", false) && c.is_enemy(&def, "enemy"));
    set(&mut c, "enemy", 10.0);
    assert!(!c.raids_allowed(&def, "enemy") && !c.is_enemy(&def, "enemy"));
    let mut events = Vec::new();
    for _ in 0..500 {
        c.hours += 1.0;
        step(&mut c, &def, 1.0, &mut events);
    }
    assert!(events.is_empty() && c.rng == dice && c.joint_raids(&def) == 0.0);
    c.drift_standings(&def);
    assert_eq!((c.story.standing("enemy"), c.story.standing("reds")), (5.0, 75.0));
    let saved = save::write(&c, &def, "sample", &[]);
    assert!(!saved.contains("raids: {") && !saved.contains("invitation") && !saved.contains("refusing"));
    assert_eq!(save::read(&saved, &def, &[]).unwrap().story, c.story);
}

#[test]
fn help_comes_against_the_dominion_and_only_there() {
    let rules = default_rules();
    let mut def = rules.strategy.clone().unwrap();
    let c = friends(&def);
    let mission = |id: &str| rules.missions.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("{id}")).clone();
    let scouts = mission("intercept_scouts");
    // One battle in ten, and the same answer however often one asks.
    let came = (0..4000).filter(|n| c.help_in(&def, &rules, &scouts, "guard", *n).is_some()).count();
    assert!((300..520).contains(&came), "{came} of 4000");
    let with = (0..200).find(|n| c.help_in(&def, &rules, &scouts, "guard", *n).is_some()).unwrap();
    assert_eq!(c.help_in(&def, &rules, &scouts, "guard", with), c.help_in(&def, &rules, &scouts, "guard", with));

    def.story.relations.as_mut().unwrap().ties.allies[0].chance = 1.0;
    let help = c.help_in(&def, &rules, &scouts, "guard", 7).unwrap();
    assert_eq!((help.class.as_str(), help.faction.as_str()), ("hotrod", "guard"));
    assert!((2..=4).contains(&help.count) && help.speaker_set.is_some());
    // Never against themselves.
    assert_eq!(c.help_in(&def, &rules, &mission("pocket_ambush"), "guard", 7), None);
    assert_eq!(c.help_in(&def, &rules, &mission("convoy_ambush"), "guard", 7).is_some(), {
        let m = mission("convoy_ambush");
        let of = |id: &str| rules.faction(rules.ship(rules.ship_id(id).unwrap()).faction).id.clone();
        !m.roles.iter().flat_map(|r| &r.classes).any(|c| of(c) == "raiders")
            && m.roles.iter().filter(|r| !r.protect).flat_map(|r| &r.classes).any(|c| of(c) == "dominion")
    });
    // Nor without the reputation, nor over a planet for a class that cannot fly there.
    let mut cool = c.clone();
    set(&mut cool, "raiders", 59.0);
    assert_eq!(cool.help_in(&def, &rules, &scouts, "guard", 7), None);
    let air = rules.environments.iter().find(|e| e.physics == Physics::Atmosphere).unwrap();
    let mut over = scouts.clone();
    over.environment = Some(air.id.clone());
    let mut heavy = rules.clone();
    let id = heavy.ship_id("hotrod").unwrap();
    heavy.ships[id.0 as usize].atmospheric = false;
    assert_eq!(c.help_in(&def, &heavy, &over, "guard", 7), None);
    assert!(c.help_in(&def, &heavy, &scouts, "guard", 7).is_some(), "in space it can");
}

/// The pirates in a battle they came to help in: friends of the player's, enemies of the
/// Dominion's, and not there before their time.
#[test]
fn those_who_help_fight_on_the_players_side() {
    let content = crate::content::Content::load(&crate::content::ContentConfig {
        pack_dirs: crate::content::checkout_dirs(),
        no_original: true,
        ..Default::default()
    })
    .unwrap();
    let rules = std::sync::Arc::new(content.rules.clone());
    let help = Reinforcement {
        class: "hotrod".into(),
        count: 3,
        faction: "guard".into(),
        arrive: 5.0,
        line: Some("Which ones are yours?".into()),
        speaker: None,
        speaker_set: None,
    };
    let m = rules.missions.iter().find(|m| m.id == "intercept_scouts").unwrap().with_help(&help);
    let shapes = std::sync::Arc::new(crate::soak::collision_shapes(&content));
    let (mut w, mut run) = crate::mission::MissionRun::start(&m, rules.clone(), shapes, None).unwrap();
    let id = rules.ship_id("hotrod").unwrap();
    let there = |w: &crate::sim::World| w.ships.iter().filter(|s| s.class == id).map(|s| s.faction).collect::<Vec<_>>();
    assert!(there(&w).is_empty());
    let mut spoken = false;
    for _ in 0..60 * 9 {
        w.step();
        spoken |= run.update(&mut w).iter().any(|t| t.contains("Which ones are yours"));
    }
    let (guard, dominion) = (rules.faction_id("guard").unwrap(), rules.faction_id("dominion").unwrap());
    assert_eq!(there(&w), [guard; 3]);
    assert!(rules.hostile(guard, dominion) && spoken);
}

#[test]
fn an_invitation_names_something_real_and_refusing_offends_only_them() {
    let rules = default_rules();
    let def = &certain(&rules);
    for seed in 1..15 {
        let mut c = friends(def);
        c.rng = c.rng.wrapping_mul(seed * 2 + 1);
        for _ in 0..24 * 20 {
            c.advance(def, 1.0);
            c.settle_invitation();
        }
        c.story.raids.last = None;
        c.tempo.alarm = None;
        set(&mut c, "raiders", 70.0);
        if !invited(def, &mut c) {
            continue;
        }
        let i = c.story.raids.invitation.clone().unwrap();
        let place = c.raid_place().expect("it is there");
        assert!(place.iter().all(|v| v.is_finite()));
        assert_ne!(def.logistics.as_ref().unwrap().corporations[i.victim].id, "consortium");
        let text = c.invitation_text(def);
        assert!(!text.contains('{'), "every name is filled in: {text}");
        let m = c.joint_mission(def).unwrap();
        assert!(rules.missions.iter().any(|x| x.id == m));
        if let Some(s) = c.joint_stand_in(def) {
            let real = rules.missions.iter().find(|x| x.id == m).unwrap().with_stand_in(&s).unwrap();
            let role = &real.roles[real.target_role().unwrap()];
            let own = rules.ship(rules.ship_id(&role.classes[0]).unwrap()).faction;
            assert_eq!(role.faction.as_deref().unwrap_or(&rules.faction(own).id), "company");
            assert_eq!(Some(&role.classes[0]), s.class.as_ref());
        }
        // Saved and loaded it still waits.
        let back = save::read(&save::write(&c, def, "default", &[]), def, &[]).unwrap();
        assert_eq!(back.story.raids, c.story.raids);
        assert_eq!(back.raid_place().map(|p| p[0].round()), Some(place[0].round()));

        let before = c.story.standing.clone();
        c.decline_raid(def);
        for (f, v) in &before {
            let by = if f == "raiders" { -10.0 } else { 0.0 };
            assert_eq!(c.story.standing(f), v + by, "{f}");
        }
        assert!(c.story.raids.invitation.is_none() && c.joint_raids(def) == 0.0);
        // There is peace for a while.
        let hours = c.hours;
        assert!(!invited(def, &mut c) || c.hours >= hours + 168.0);
    }
}

/// A campaign with an invitation to the site of a factory that has something in stock.
fn at_a_site(def: &StrategyDef) -> (Campaign, usize) {
    let mut c = friends(def);
    let l = def.logistics.as_ref().unwrap();
    let f = (0..c.logistics.facilities.len())
        .find(|&f| {
            let x = &c.logistics.facilities[f];
            l.facility_types[x.ftype].role == Role::Manufacturing && c.owner_of(f).is_some()
        })
        .unwrap();
    let x = &mut c.logistics.facilities[f];
    let item = x.site.as_ref().unwrap().stock[0].0;
    let site = x.site.as_mut().unwrap();
    site.stock = vec![(item, 5)];
    x.store = vec![("iron".into(), 20.0)];
    let target = Target::Site { ftype: x.ftype, system: x.system };
    let victim = c.owner_of(f).unwrap();
    let until = c.hours + 24.0;
    c.story.raids.invitation = Some(Invitation { by: "raiders".into(), victim, target, until });
    (c, f)
}

#[test]
fn a_raid_won_splits_what_was_there_and_offends_everybody_else() {
    let rules = default_rules();
    let def = rules.strategy.as_ref().unwrap();
    let l = def.logistics.as_ref().unwrap();
    let (mut c, f) = at_a_site(def);
    let victim = c.owner_of(f).unwrap();
    let id = l.corporations[victim].id.clone();
    let (before, money) = (c.story.standing.clone(), c.money);
    let firm = c.logistics.firms.list[victim].money;
    let iron = crate::campaign::logistics::amount(&c.logistics.base_goods[0], "iron");
    let stipend = c.incomes(def);
    let deliveries = c.deliveries.len();
    c.joint_result(def, true, 0);
    for (faction, v) in &before {
        let by = match faction.as_str() {
            "raiders" => 10.0,
            x if x == id => -25.0,
            _ => -12.0,
        };
        assert_eq!(c.story.standing(faction), (v + by).clamp(-100.0, 100.0), "{faction}");
    }
    // Three of five taken: one for the player and the odd one in money; twelve iron, six each.
    let x = &c.logistics.facilities[f];
    assert_eq!(x.site.as_ref().unwrap().stock[0].1, 2);
    assert!((crate::campaign::logistics::amount(&x.store, "iron") - 8.0).abs() < 1e-3);
    assert_eq!(c.deliveries.len(), deliveries + 1);
    assert_eq!(c.deliveries.last().unwrap().count, 1);
    assert!((crate::campaign::logistics::amount(&c.logistics.base_goods[0], "iron") - iron - 6.0).abs() < 1e-3);
    let purse = firm - c.logistics.firms.list[victim].money;
    assert!(purse > 0.0 && purse <= 300_000.0 && c.money >= money + purse * 0.5 - 100.0);
    // The Senate pays less, and says so.
    let less = stipend - c.incomes(def);
    assert!((less - 136_000.0).abs() < 500.0, "12 points at 3000 and 100000 for the raid: {less}");
    assert!(c.notices.iter().any(|t| t.contains("$136,000")), "{:?}", c.notices);
    assert!(c.notices.iter().any(|t| t.contains("iron")), "{:?}", c.notices);
    // In 90 days that is forgotten.
    c.hours += 45.0 * 24.0;
    assert!((c.joint_raids(def) - 0.5).abs() < 1e-3);
    c.hours += 45.0 * 24.0;
    assert_eq!(c.joint_raids(def), 0.0);
}

#[test]
fn a_raid_lost_brings_nothing_but_the_bad_name() {
    let rules = default_rules();
    let def = rules.strategy.as_ref().unwrap();
    let (mut c, f) = at_a_site(def);
    let (money, stock) = (c.money, c.logistics.facilities[f].clone());
    let victim = c.owner_of(f).unwrap();
    let firm = c.logistics.firms.list[victim].money;
    c.joint_result(def, false, 0);
    assert_eq!((c.money, &c.logistics.facilities[f]), (money, &stock));
    assert_eq!(c.logistics.firms.list[victim].money, firm);
    assert_eq!(c.story.standing("senate"), 28.0);
    assert!(c.story.raids.invitation.is_none() && c.joint_raids(def) == 1.0);
}

#[test]
fn a_freighter_is_taken_with_all_its_cargo_and_a_poor_victim_pays_what_it_has() {
    let rules = default_rules();
    let def = rules.strategy.as_ref().unwrap();
    let mut c = friends(def);
    let to = (0..c.logistics.facilities.len()).find(|&f| c.owner_of(f) == Some(1)).unwrap();
    let cargo = vec![("gold".to_string(), 7.0)];
    c.logistics.convoys.push(Convoy {
        cargo: cargo.clone(),
        to: crate::campaign::logistics::Dest::Facility(to),
        pos: c.systems[0].pos,
        route: vec![c.systems[1].pos],
        vessels: 2,
        ambush_in: None,
        held: false,
        escorted: false,
        condition: 1.0,
        raider: None,
        owner: Some(1),
        errand: None,
        carrier: None,
        waits: None,
    });
    c.logistics.firms.list[1].money = 1000.0;
    let until = c.hours + 24.0;
    let target = Target::Freighter { cargo };
    c.story.raids.invitation = Some(Invitation { by: "raiders".into(), victim: 1, target, until });
    let saved = save::read(&save::write(&c, def, "default", &[]), def, &[]).unwrap();
    assert_eq!(saved.invited_freighter(), c.invited_freighter(), "found again after loading");
    assert!(c.invitation_text(def).contains("a freighter with gold"));
    let money = c.money;
    c.joint_result(def, true, 0);
    assert!(c.logistics.convoys.is_empty());
    assert_eq!(c.logistics.firms.list[1].money, 0.0, "never into debt");
    assert_eq!(crate::campaign::logistics::amount(&c.logistics.base_goods[0], "gold"), 3.0);
    // Half of 1000, and half a load of gold at 3000.
    assert_eq!(c.money - money, 2000.0);
}

#[test]
fn an_invitation_nobody_answers_lapses_without_a_grudge() {
    let rules = default_rules();
    let def = rules.strategy.as_ref().unwrap();
    let (mut c, f) = at_a_site(def);
    let standing = c.story.standing.clone();
    let mut events = Vec::new();
    c.hours += 23.0;
    step(&mut c, def, 1.0, &mut events);
    assert!(events.is_empty() && c.story.raids.invitation.is_some());
    c.hours += 1.0;
    step(&mut c, def, 1.0, &mut events);
    assert!(matches!(&events[..], [Event::Notice(t, _)] if t.contains("lapsed")), "{events:?}");
    assert!(c.story.raids.invitation.is_none() && c.story.standing == standing);
    // And when the place is gone before the answer.
    let (mut c, _) = at_a_site(def);
    c.remove_facility(f);
    step(&mut c, def, 1.0, &mut Vec::new());
    assert!(c.story.raids.invitation.is_none());
}

/// The Regent does not wait, and neither does anything else: with an invitation open the
/// campaign goes on, and one that is always accepted never stops it either.
#[test]
fn a_campaign_with_invitations_goes_on() {
    let rules = default_rules();
    let def = &certain(&rules);
    let mut c = friends(def);
    let mut seen = 0;
    for day in 0..150 {
        set(&mut c, "raiders", 80.0);
        set(&mut c, "senate", 40.0);
        for e in c.advance(def, 24.0) {
            if e == Event::Invitation {
                seen += 1;
                if day % 2 == 0 {
                    c.joint_result(def, true, 0);
                }
            }
        }
    }
    assert!(seen >= 3, "{seen} in five months");
    // (The clock stops at every event, so 150 calls are less than 150 days.)
    assert!(c.hours > 24.0 * 60.0, "{}", c.hours / 24.0);
}

#[test]
fn names_and_sums_read_well() {
    assert_eq!((listed(&["A"]), listed(&["A", "B", "C"])), ("A".into(), "A, B and C".into()));
    assert_eq!(
        (dollars(75_000.0), dollars(900.0), dollars(1_250_000.0)),
        ("$75,000".into(), "$900".into(), "$1,250,000".into())
    );
}

#[test]
fn the_players_own_faction_has_no_standing_and_loses_the_one_an_old_save_gave_it() {
    let rules = default_rules();
    let def = rules.strategy.as_ref().unwrap();
    let mut c = Campaign::new(def, 0, 1);
    let before = c.story.standing.clone();
    c.change_standing(def, "guard", 30.0, &mut Vec::new());
    assert_eq!(c.story.standing, before);
    c.story.standing.push(("guard".into(), 5.0));
    let back = save::read(&save::write(&c, def, "default", &[]), def, &[]).unwrap();
    assert_eq!(back.story.standing, before);
}

#[test]
fn with_gateway_gone_the_pirates_are_allies_for_good() {
    let rules = default_rules();
    let def = rules.strategy.as_ref().unwrap();
    let mut c = Campaign::new(def, 0, 11);
    c.hours = 24.0 * 200.0;
    set(&mut c, "raiders", -90.0);
    let raid = def.raids.iter().position(|r| r.faction == "raiders").unwrap();
    c.launch(def, raid);
    assert!(c.contacts.iter().any(|k| k.raid == raid) && c.is_enemy(def, "raiders"));
    // Nothing yet: the flag decides.
    step(&mut c, def, 1.0, &mut Vec::new());
    assert!(c.pact(def, "raiders").is_none() && c.stand_ins(def).is_empty());
    c.flags.push("gateway_fallen".into());
    step(&mut c, def, 1.0, &mut Vec::new());
    assert_eq!(c.story.standing("raiders"), 100.0);
    assert!(!c.contacts.iter().any(|k| k.raid == raid), "whoever was on the way has turned back");
    assert!(!c.is_enemy(def, "raiders") && c.is_enemy(def, "dominion"));
    assert_eq!((c.raid_share(def, "raiders", false), c.raid_share(def, "raiders", true)), (0.0, 0.0));
    c.drift_standings(def);
    assert_eq!(c.story.standing("raiders"), 100.0, "and they do not forget");
    // No invitations to rob anybody, however long one waits.
    let sure = certain(&rules);
    assert!(!invited(&sure, &mut c));
}

#[test]
fn others_take_the_pirates_places_in_missions() {
    let rules = default_rules();
    let def = rules.strategy.as_ref().unwrap();
    let mut c = Campaign::new(def, 0, 11);
    let classes = |c: &Campaign, id: &str| {
        let fits = c.fit_context(def, &rules, Some("comet"), Vec::new());
        let m = rules.missions.iter().find(|m| m.id == id).unwrap().settled(3);
        let m = crate::content::escalation::escalate(&rules, &m, &fits);
        // Everybody who flies for the pirates in it.
        let pirate = |x: &str| rules.ship_id(x).is_some_and(|s| rules.faction(rules.ship(s).faction).id == "raiders");
        let roles = m
            .roles
            .iter()
            .filter(|r| r.faction.as_deref().map_or_else(|| r.classes.iter().any(|x| pirate(x)), |f| f == "raiders"));
        roles.map(|r| r.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(classes(&c, "convoy_ambush"), ["hotrods"]);
    assert!(classes(&c, "station_turned").len() >= 5);
    let gateway = classes(&c, "battle_of_gateway");
    c.flags.push("gateway_fallen".into());
    assert!(classes(&c, "convoy_ambush").is_empty() && classes(&c, "station_turned").is_empty());
    // Where the mission itself has them as friends they stay.
    assert!(!gateway.is_empty() && classes(&c, "battle_of_gateway") == gateway);
}
