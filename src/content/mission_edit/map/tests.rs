use super::*;
use crate::content::mission::MissionDef;
use crate::content::schema::Get;
use crate::formats::yaml;

const MISSION: &str = "\
player: {class: choose}
jump_points:
  - {distance: 6km, bearing: [0, 0]}
  - {distance: 5km, from: station, bearing: random}
roles:
  station: {class: hub, ai: idle, at: {distance: 2km, bearing: [90, 0]}}
  foes: {class: dart, at: {distance: 1km, from: station, bearing: random}}
  late: {class: dart, arrive: \"time > 1s\", at: {jump_point: 2}}
objectives: {win: destroyed_all(foes), lose: destroyed(station) or not player_alive}
outcomes: {win: [\"relation(late, +5)\"]}
chatter: [{when: arrived(late), line: \"@chat.station\"}]
";

fn mission() -> Node {
    yaml::parse(MISSION).unwrap()
}

fn role(name: &str) -> Target {
    Target::Role(name.into())
}

/// Applies changes the simple way: enough for paths of maps and lists that exist.
fn apply(node: &mut Node, changes: &[Change]) {
    fn put(node: &mut Node, path: &[String], value: Option<Node>) {
        let (first, rest) = path.split_first().unwrap();
        match &mut node.value {
            Value::Seq(items) => put(&mut items[first.parse::<usize>().unwrap()], rest, value),
            Value::Map(m) => {
                if !m.iter().any(|(k, _)| k == first) {
                    m.push((first.clone(), map(vec![])));
                }
                if !rest.is_empty() {
                    put(&mut m.iter_mut().find(|(k, _)| k == first).unwrap().1, rest, value);
                } else {
                    match value {
                        Some(v) => m.iter_mut().find(|(k, _)| k == first).unwrap().1 = v,
                        None => m.retain(|(k, _)| k != first),
                    }
                }
            }
            _ => panic!("not a place to change: {first}"),
        }
    }
    for (path, value) in changes {
        put(node, path, value.clone());
    }
}

/// Removes `target`.
fn take(node: &mut Node, target: &Target) {
    let changes = remove(node, target).unwrap();
    apply(node, &changes);
}

fn read(node: &Node) -> MissionDef {
    let classes = ["dart".to_string(), "hub".to_string(), "rock".to_string()];
    MissionDef::parse("t", Get(node), 0, &classes, &[]).unwrap()
}

#[test]
fn a_drag_becomes_distance_and_bearing_and_back() {
    let m = mission();
    let origin = Vec3::new(100.0, 0.0, -50.0);
    let centre = placed(origin, 2000.0, [90.0, 0.0]);
    assert!(centre.distance(origin + Vec3::new(-2000.0, 0.0, 0.0)) < 0.01, "+yaw is to the left");
    let stands = Stands { origin, centre, by_lot: false };
    let delta = Vec3::new(400.0, 500.0, -700.0);
    let changes = drag(&m, &role("station"), stands, delta, 10.0).unwrap();
    let mut after = m.clone();
    apply(&mut after, &changes);
    let at = read(&after).roles[0].at.clone();
    let back = placed(origin, at.distance, at.bearing.unwrap());
    assert!(back.distance(centre + delta) < 10.0, "{back} {}", centre + delta);
    // Written as before: no point, no new keys.
    let names: Vec<&str> = after
        .get("roles")
        .unwrap()
        .get("station")
        .unwrap()
        .get("at")
        .unwrap()
        .as_map()
        .unwrap()
        .iter()
        .map(|(k, _)| k.as_str())
        .collect();
    assert_eq!(names, ["distance", "bearing"]);
}

#[test]
fn a_bearing_by_lot_stays_so_and_from_stays() {
    let m = mission();
    let stands = Stands { origin: Vec3::ZERO, centre: Vec3::new(0.0, 0.0, -1000.0), by_lot: true };
    let changes = drag(&m, &role("Foes"), stands, Vec3::new(0.0, 0.0, -530.0), 100.0).unwrap();
    assert_eq!(changes.len(), 1);
    let mut after = m.clone();
    apply(&mut after, &changes);
    let at = read(&after).roles[1].at.clone();
    assert_eq!((at.distance, at.bearing, at.from), (1500.0, None, Some(0)));
    // Per difficulty level: left alone.
    let levelled = yaml::parse("roles: {a: {at: {distance: {per_level: [1km, 2km]}}}}").unwrap();
    assert!(drag(&levelled, &role("a"), stands, Vec3::X, 10.0).unwrap_err().contains("per difficulty"));
    assert!(drag(&m, &Target::Storm, stands, Vec3::X, 10.0).is_err());
}

#[test]
fn what_is_put_down_loads_and_can_be_taken_away_again() {
    let mut m = mission();
    let start = Vec3::ZERO;
    let place = Vec3::new(1234.0, -56.0, -2000.0);
    let new = [
        New::Start,
        New::Group { class: "dart".into(), faction: Some("red".into()), still: false },
        New::Group { class: "hub".into(), faction: None, still: true },
        New::Jump,
        New::Object { class: "rock".into(), faction: None, scenery: true },
        New::Object { class: "dart".into(), faction: None, scenery: false },
        New::Field { class: "rock".into(), mines: false },
        New::Field { class: "rock".into(), mines: false },
        New::Field { class: "dart".into(), mines: true },
        New::Hole,
        New::Storm,
    ];
    let mut put = Vec::new();
    for n in &new {
        let (changes, target) = add(&m, n, start, place).unwrap();
        // (`apply` makes a map where a key is new; a list comes whole.)
        apply(&mut m, &changes);
        put.push(target);
    }
    let def = read(&m);
    assert_eq!(put[1], role("group_1"));
    assert_eq!(put[2], role("group_2"));
    assert_eq!((def.jump_points.len(), def.objects.len(), def.roles.len()), (3, 2, 5));
    assert!((placed(start, def.roles[3].at.distance, def.roles[3].at.bearing.unwrap())).distance(place) < 10.0);
    assert_eq!(def.player_position, Vec3::new(1230.0, -60.0, -2000.0));
    assert!(def.objects[0].scenery);
    assert_eq!(def.hazards.asteroid_fields.len(), 1);
    assert_eq!(put[7], Target::Field { mines: false, index: Some(0) });
    assert!(def.hazards.minefield.is_some() && def.hazards.black_hole.is_some() && def.hazards.ion_storm.is_some());
    assert!(add(&m, &New::Hole, start, place).is_err(), "one black hole");
    for target in [Target::Storm, Target::Hole, put[8].clone(), put[7].clone(), put[6].clone(), put[5].clone()] {
        take(&mut m, &target);
    }
    take(&mut m, &put[4]);
    take(&mut m, &role("group_2"));
    let def = read(&m);
    assert!(def.objects.is_empty() && def.hazards == Default::default());
    assert_eq!(def.roles.len(), 4);
}

#[test]
fn what_is_named_elsewhere_stays_and_says_where() {
    let m = mission();
    assert_eq!(named_by(&m, "foes"), ["objectives.win"]);
    let station = named_by(&m, "station");
    assert!(station.contains(&"jump_points.1.from".to_string()), "{station:?}");
    assert!(station.contains(&"roles.foes.at.from".to_string()) && station.contains(&"objectives.lose".to_string()));
    assert_eq!(station.len(), 3, "a text key is no name: {station:?}");
    // `relation(late, …)` speaks of a faction.
    assert_eq!(named_by(&m, "late"), ["chatter.0.when"]);
    assert!(remove(&m, &role("foes")).unwrap_err().contains("objectives.win"));
    assert!(remove(&m, &Target::Jump(1)).unwrap_err().contains("roles.late.at.jump_point"));
    assert!(remove(&m, &Target::Jump(0)).is_err(), "it would renumber the second");
    assert!(remove(&m, &Target::Start).is_err());
    let one = yaml::parse("roles: {a: {class: dart}}").unwrap();
    assert!(remove(&one, &role("a")).unwrap_err().contains("at least one"));
}

#[test]
fn properties_read_what_is_written_and_write_what_is_typed() {
    let m = mission();
    let names = Names { classes: vec!["dart".into()], factions: vec!["red".into()], environments: vec![] };
    let props = properties(&m, &role("foes"), &names);
    let of = |label: &str| props.iter().find(|p| p.label == label).unwrap();
    assert_eq!((of("Distance").value.as_str(), of("Bearing").value.as_str()), ("1km", "random"));
    assert_eq!((of("From").value.as_str(), of("How many").value.as_str()), ("station", "1"));
    assert!(of("How many").unset && !of("From").unset);
    let (path, value) = set(of("How many"), "2, 4").unwrap();
    assert_eq!((path.join("."), value.unwrap().as_seq().unwrap().len()), ("roles.foes.count".to_string(), 2));
    assert_eq!(set(of("Faction"), "class's own").unwrap().1, None);
    assert_eq!(set(of("From"), "player").unwrap().1, None);
    assert!(set(of("Distance"), "far").is_err());
    assert!(set(of("Bearing"), "1, 2").is_ok() && set(of("Bearing"), "random").is_ok());
    let around = properties(&m, &Target::Surroundings, &names);
    assert_eq!(around[0].value, "open space");
    assert!(set(&around[1], "1, 2").is_err());
}

#[test]
fn lengths_read_as_missions_write_them() {
    assert_eq!(
        (length(850.4), length(1000.0), length(10600.0), length(-3.0)),
        ("850m".into(), "1km".into(), "10.6km".into(), "0m".into())
    );
    assert_eq!(snap(1449.0, 100.0), 1400.0);
}
