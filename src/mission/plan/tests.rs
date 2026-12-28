use super::*;
use crate::content::schema::Get;
use crate::content::{Content, ContentConfig};
use crate::formats::yaml;
use crate::sim::test_support::{rules, shapes};

fn plan_of(text: &str) -> (Plan, MissionDef) {
    let r = rules();
    let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
    let def = MissionDef::parse("t", Get(&yaml::parse(text).unwrap()), 0, &classes, &r.difficulty_levels).unwrap();
    (Plan::new(&def, r.clone(), shapes(&r)).unwrap(), def)
}

/// Where the craft of role `i` are in a real battle.
fn real(w: &World, run: &MissionRun, i: usize) -> Vec<Vec3> {
    run.planned(w, i).iter().map(|c| c.position).collect()
}

fn assert_same(plan: &[Craft], real: &[Vec3], what: &str) {
    assert_eq!(plan.len(), real.len(), "{what}");
    for (p, r) in plan.iter().zip(real) {
        assert!(p.position.distance(*r) < 0.1, "{what}: planned {} stands at {r}", p.position);
    }
}

const PLACES: &str = "\
player: {class: fighter, position: [100, 0, 0]}
roles:
  base: {class: fighter, ai: idle, at: {distance: 2km, bearing: [30, 10]}}
  near: {class: raider, count: 3, at: {from: base, distance: 500m, bearing: [-90, 0]}}
  lost: {class: raider, count: [1, 3], at: {from: base, distance: 3km, bearing: random}}
  late: {class: raider, arrive: \"time > 10s\", at: {from: near, distance: 1km}}
objects:
  - {class: fighter, position: [50, 60, -700]}
hazards:
  minefield: {class: raider, count: 2, radius: 100, center: [0, 0, -500]}
  minefields: [{class: raider, count: 1, center: [900, 0, 0]}]
  black_hole: {position: [0, 0, -9000]}
objectives: {lose: not player_alive}
";

#[test]
fn the_plan_shows_the_places_and_is_honest_about_lots() {
    let (plan, def) = plan_of(PLACES);
    let at = |t: Target| plan.find(&t).unwrap();
    assert_eq!(plan.start, Vec3::new(100.0, 0.0, 0.0));
    let base = at(Target::Role("base".into()));
    let want = plan.start + crate::content::mission::bearing_dir([30.0, 10.0]) * 2000.0;
    assert!(base.at.distance(want) < 0.1 && base.ring.is_none() && base.stands.is_some());
    let lost = at(Target::Role("lost".into()));
    assert_eq!(lost.ring, Some((base.at, 3000.0)), "a bearing by lot is a ring");
    assert_eq!((lost.craft.len(), lost.label.as_str()), (3, "lost x1-3"));
    assert!(lost.stands.unwrap().by_lot);
    let late = at(Target::Role("late".into()));
    assert!(late.later);
    assert_eq!(late.from, Some(at(Target::Role("near".into())).stands.unwrap().origin).map(|_| late.from.unwrap()));
    assert_eq!(at(Target::Object(0)).at, Vec3::new(50.0, 60.0, -700.0));
    assert_eq!(at(Target::Field { mines: true, index: None }).radius, 100.0);
    assert_eq!(at(Target::Field { mines: true, index: Some(0) }).at, Vec3::new(900.0, 0.0, 0.0));
    assert_eq!(at(Target::Hole).at.z, -9000.0);
    // The battle agrees about everything that is not drawn by lot.
    let r = rules();
    let (w, run) = MissionRun::start(&def, r.clone(), shapes(&r), None).unwrap();
    for i in [0, 1] {
        let name = def.roles[i].name.clone();
        assert_same(&at(Target::Role(name.clone())).craft, &real(&w, &run, i), &name);
    }
    let object = w.get(run.objects[0]).unwrap();
    assert_eq!(object.position, Vec3::new(50.0, 60.0, -700.0));
}

/// The default campaign's missions, each against a battle of it: the lots the battle drew are
/// given to the plan, and then every role with a written bearing must stand where the plan
/// says; one by lot must be on the plan's ring.
#[test]
fn the_plans_of_the_default_missions_agree_with_their_battles() {
    let content = Content::load(&ContentConfig {
        pack_dirs: crate::content::checkout_dirs(),
        no_original: true,
        campaign: Some("default".into()),
        ..Default::default()
    })
    .unwrap();
    let shapes = Arc::new(crate::soak::collision_shapes(&content));
    let rules = Arc::new(content.rules.clone());
    assert!(content.rules.missions.len() > 10);
    let (mut exact, mut rings) = (0, 0);
    for def in &content.rules.missions {
        let start = || MissionRun::start(def, rules.clone(), shapes.clone(), None).unwrap();
        let (mut w, mut run) = start();
        // Those who come later, brought in one after another into battles of their own.
        for (i, role) in def.roles.iter().enumerate() {
            if role.arrive.is_some() {
                (w, run) = start();
                // Those it is placed from that come later too, before it.
                let mut chain = vec![i];
                while let Some(p) = def.roles[*chain.last().unwrap()].at.from {
                    if def.roles[p].arrive.is_none() || chain.contains(&p) {
                        break;
                    }
                    chain.push(p);
                }
                for &r in chain.iter().rev() {
                    run.spawn_role(&mut w, r, None, None).unwrap();
                }
            }
            let members: Vec<_> = run.roles[i].members.iter().filter_map(|m| w.get(*m)).collect();
            if members.is_empty() {
                continue; // (out of a hangar that is not there)
            }
            let mut assumed: Assumed = vec![None; def.roles.len()];
            // The numbers and classes the battle drew, for every role that is there.
            for (j, a) in assumed.iter_mut().enumerate() {
                let there: Vec<String> = run.roles[j]
                    .members
                    .iter()
                    .filter_map(|m| w.get(*m))
                    .map(|s| w.rules.ship(s.class).id.clone())
                    .collect();
                *a = (!there.is_empty()).then_some(there);
            }
            let plan = Plan::assuming(def, rules.clone(), shapes.clone(), &assumed).unwrap();
            let s = plan.find(&Target::Role(role.name.clone())).unwrap();
            let what = format!("{} {}", def.id, role.name);
            assert_eq!(s.later, role.arrive.is_some(), "{what}");
            match (&s.by, s.ring) {
                (By::Place, None) => {
                    assert_same(&s.craft, &real(&w, &run, i), &what);
                    exact += 1;
                }
                (By::Place, Some((_, distance))) => {
                    // The distance holds, from wherever its parent came to in this battle.
                    let origin = run.origin_of(&w, role.at.from);
                    let centre = middle(members.iter().map(|m| m.position)).unwrap();
                    let slack = 250.0 + role.at.spread * members.len() as f32;
                    let off = (centre.distance(origin) - distance).abs();
                    assert!(off < slack, "{what}: {off} m off its ring");
                    rings += 1;
                }
                (By::Jump(points), _) => {
                    let centre = middle(members.iter().map(|m| m.position)).unwrap();
                    assert!(!points.is_empty(), "{what}");
                    // (The points may be by lot themselves; their number is what is sure.)
                    assert!(points.len() <= w.jump_points.len(), "{what}: {centre}");
                }
                (By::Hangar(_), _) => {}
            }
        }
    }
    assert!(exact > 15 && rings > 10, "too little compared: {exact} exact, {rings} rings");
}
