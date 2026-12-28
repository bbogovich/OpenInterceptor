//! Tests of the Groups page's logic, on small missions made up here.

use super::*;
use crate::content::mission_edit::{Doc, Library};
use crate::content::pack::{PackInfo, PackKind};
use crate::content::workshop::{self, New};
use crate::formats::yaml;

const MISSION: &str = "\
roles:
  lamp: {class: barge, ai: idle, protect: yes}
  raiders:
    class: [dart, spike]
    count: {per_level: [2, [2, 3], 4]}
    arrive: time > 70s and alive(lamp)
    at: {hangar: lamp}
    goal: {attack: [lamp]}
  late: {class: dart, at: {distance: 3km, from: raiders}, escort: raiders, yields: {hull: 40%}}
waves:
  - {role: raiders, when: gone(raiders)}
objectives:
  win: destroyed_all(raiders)
  lose: destroyed(lamp) or not player_alive
optional: {quick: time < 3min and gone(raiders)}
secondary: {clean: \"hull(lamp) > 90%\"}
chatter:
  - {when: arrived(raiders), line: raiders are here}
outcomes:
  win: [score(raiders)]
random:
  place:
    - {roles: {raiders: {at: {distance: 5km}}}}
    - {roles: {extra: {class: dart}}}
";

fn mission() -> Node {
    yaml::parse(MISSION).unwrap()
}

fn lists() -> Lists {
    Lists {
        factions: vec!["guild".into(), "raid".into()],
        levels: vec!["easy".into(), "normal".into(), "hard".into()],
        ..Default::default()
    }
}

fn row<'a>(rows: &'a [Row], label: &str) -> &'a Row {
    rows.iter().find(|r| r.label == label).unwrap_or_else(|| panic!("no row {label}"))
}

fn show(changes: &[Change]) -> Vec<String> {
    changes
        .iter()
        .map(|(p, v)| {
            let value = v.as_ref().map_or("-".into(), |v| crate::formats::yaml_write::write(v).trim().to_string());
            format!("{}={value}", p.join("."))
        })
        .collect()
}

#[test]
fn rows_say_what_is_written_and_what_is_taken_otherwise() {
    let (m, l) = (mission(), lists());
    let rows = rows(&m, "raiders", &l);
    assert_eq!(row(&rows, "Class").value, "dart, spike");
    assert_eq!(row(&rows, "How many").value, "2, 2-3, 4  (per level)");
    assert_eq!(row(&rows, "When").value, "time > 70s and alive(lamp)");
    assert_eq!(row(&rows, "Comes by").value, "hangar of lamp");
    assert_eq!((row(&rows, "Flown as").value.as_str(), row(&rows, "Flown as").unset), ("enemy", true));
    assert_eq!(row(&rows, "Can be scanned").control, Control::Flag(false));
    assert!(!rows.iter().any(|r| r.label == "Within"), "its numbers come with the scan");
    assert_eq!(orders(&m, "raiders"), "Orders come with the next part of the editor; kept: goal.");
    let lamp = super::rows(&m, "lamp", &l);
    assert_eq!(row(&lamp, "Must survive").control, Control::Flag(true));
    assert_eq!(row(&super::rows(&m, "late", &l), "Gives up at").value, "40%");
}

#[test]
fn a_value_per_level_is_shown_and_kept() {
    let m = yaml::parse("roles: {a: {class: dart, hull: {per_level: [50%, 60%]}, at: {per_level: [{}, {}]}}}").unwrap();
    let rows = rows(&m, "a", &lists());
    for label in ["Hull", "Comes by", "Distance"] {
        assert_eq!(row(&rows, label).control, Control::Kept, "{label}");
        assert!(set(&m, "a", row(&rows, label), "1", &lists()).is_err());
    }
}

#[test]
fn what_is_picked_becomes_changes() {
    let (m, l) = (mission(), lists());
    let rows = rows(&m, "late", &l);
    let change = |label: &str, typed: &str| show(&set(&m, "late", row(&rows, label), typed, &l).unwrap());
    assert_eq!(change("Flown as", "wingman"), ["roles.late.ai=wingman"]);
    assert_eq!(change("Flown as", "enemy"), ["roles.late.ai=-"]);
    assert_eq!(change("Must survive", "yes"), ["roles.late.protect=yes"]);
    assert_eq!(change("Comes by", "hangar of lamp"), ["roles.late.at.hangar=lamp"]);
    assert_eq!(change("Comes by", "jump point: nearest"), ["roles.late.at.jump_point=nearest"]);
    assert_eq!(change("Gives up at", ""), ["roles.late.yields=-"]);
    assert_eq!(change("Can be scanned", "yes")[0].split('=').next(), Some("roles.late.inspect"));
    // A side to change to comes with the condition.
    assert_eq!(
        change("Changes side", "destroyed(lamp)"),
        ["roles.late.turns.when=destroyed(lamp)", "roles.late.turns.faction=guild"]
    );
    let wrong = set(&m, "late", row(&rows, "When"), "destroyed(nobody)", &l);
    assert!(wrong.unwrap_err().contains("nobody"));
    assert!(set(&m, "late", row(&rows, "Hull"), "much", &l).is_err());
    assert_eq!(change("Waits", "10s to 40s")[0].replace(['\n', ' '], ""), "roles.late.delay=-10s-40s");
    assert!(read_delay("soon").is_err());
    let who = read_characters("bold 3, shy").unwrap().unwrap();
    assert_eq!(show_characters(&who).unwrap(), "bold 3, shy 1");
    assert!(read_characters("bold very").is_err());
}

#[test]
fn numbers_of_ships_for_each_level() {
    let m = mission();
    let levels = Count::Levels(vec![(2, 2), (2, 3), (4, 4)]);
    assert_eq!(count(&m, "raiders"), Some(levels));
    assert_eq!(count(&m, "lamp"), Some(Count::One((1, 1))));
    assert_eq!((read_range("4"), read_range("2 to 4"), read_range("5-3")), (Ok((4, 4)), Ok((2, 4)), Ok((3, 5))));
    assert!(read_range("a few").is_err() && read_range("").is_err() && read_range("-1 2 3").is_err());
    let (path, node) = set_count(&m, "Lamp", &Count::One((2, 4)));
    assert_eq!(path, ["roles", "lamp", "count"], "the file's own spelling");
    assert_eq!(node_range(&node.unwrap()), Some((2, 4)));
    let (_, node) = set_count(&m, "lamp", &Count::Levels(vec![(1, 1), (2, 3)]));
    assert!(node.unwrap().get("per_level").is_some());
}

#[test]
fn modules_are_written_out_whole_the_first_time() {
    let m = mission();
    let defaults = vec![("a".to_string(), "gun".to_string()), ("b".to_string(), "gun".to_string())];
    let changes = set_module(&m, "lamp", &defaults, "b", Some("dome"));
    assert_eq!(changes.len(), 1);
    let all = changes[0].1.as_ref().unwrap();
    assert_eq!(all.get("a").and_then(Node::as_str), Some("gun"));
    assert_eq!(all.get("b").and_then(Node::as_str), Some("dome"));
    let own = yaml::parse("roles: {lamp: {class: barge, modules: {a: gun, b: gun}}}").unwrap();
    assert_eq!(show(&set_module(&own, "lamp", &defaults, "a", None)), ["roles.lamp.modules.a=-"]);
}

#[test]
fn names_that_a_condition_would_misread_are_refused() {
    let (m, levels) = (mission(), lists().levels);
    for bad in ["Time", "time", "easy", "or", "player", "lamp", "extra", "two words", "1st", ""] {
        assert!(check_name(&m, None, bad, &levels).is_err(), "{bad}");
    }
    assert!(check_name(&m, None, "scouts_2", &levels).is_ok());
    assert!(check_name(&m, Some("lamp"), "lamp", &levels).is_ok());
    assert_eq!(overlays(&m, "raiders"), ["random.place.0"]);
    assert_eq!(elsewhere(&m), ["extra"]);
    assert_eq!(copy(&m, "lamp").unwrap().1, "lamp_2");
}

#[test]
fn the_places_that_name_a_group_are_summed_up() {
    let places: Vec<String> =
        ["roles.a.goal.attack.0", "roles.a.goal.guard", "roles.a.at.from", "waves.0.role", "waves.1.when", "win"]
            .map(String::from)
            .to_vec();
    assert_eq!(summary(&places), "a (goal, at); waves; win");
    assert_eq!(summary(&[]), "");
}

#[test]
fn a_rename_reaches_every_place_that_names_the_group() {
    let out = renamed(&mission(), "raiders", "wolves");
    let left = map::named_by(&out, "raiders");
    // The player's words and the campaign's own names are not the group.
    assert_eq!(left, ["outcomes.win.0"]);
    let text = crate::formats::yaml_write::write(&out);
    for expected in ["wolves:", "role: wolves", "escort: wolves", "gone(wolves)", "arrived(wolves)", "from: wolves"] {
        assert!(text.contains(expected), "{expected} in\n{text}");
    }
    assert!(text.contains("raiders are here"));
}

#[test]
fn a_rename_reaches_the_orders_that_name_the_group() {
    let mission = yaml::parse(
        "orders: Stop raiders
roles:
  raiders: {class: dart}
  lamp: {class: barge}
  tugs:
    class: tug
    orders:
      - {do: steal_cargo, of: lamp, to: raiders}
      - {when: gone(lamp), do: follow, of: [raiders, lamp]}
waves:
  - {role: tugs, when: gone(tugs), orders: [{do: defend, of: raiders}]}
",
    )
    .unwrap();
    let out = renamed(&mission, "raiders", "wolves");
    assert!(map::named_by(&out, "raiders").is_empty(), "{:?}", map::named_by(&out, "raiders"));
    assert_eq!(out.get("orders").and_then(Node::as_str), Some("Stop raiders"), "the briefing's words stay");
    let places = map::named_by(&out, "wolves");
    assert_eq!(places.len(), 3, "{places:?}");
}

#[test]
fn a_rename_is_one_step_and_keeps_the_comments() {
    let root = std::env::temp_dir().join(format!("oi-groups-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let put = |file: &std::path::Path, text: &str| {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    std::fs::create_dir_all(root.join("mods")).unwrap();
    let base = root.join("packs/base");
    put(&base.join("pack.yaml"), "id: base\nname: Base game\nkind: campaign\n");
    put(&base.join("rules/ships.yaml"), "ships:\n  dart: {name: Dart}\n");
    put(
        &base.join("missions/all.yaml"),
        "missions:\n  first:\n    roles:\n      # Who comes.\n      foe:\n        # Fast ones.\n        class: dart\n      friend: {class: dart, at: {from: foe}}\n    objectives:\n      win: destroyed_all(foe)\n",
    );
    let base = PackInfo::load(&base).unwrap();
    let new = New { name: "M".into(), kind: PackKind::Addon, base: base.id.clone(), requires_original: false };
    let pack = PackInfo::load(&workshop::create(&root.join("mods"), &new, &[]).unwrap()).unwrap();
    let mut library = Library::open(&root.join("mods"), &pack, std::slice::from_ref(&base), "en").unwrap();

    let mut doc = Doc::open(&library, "first").unwrap();
    doc.rename_role(&library, "foe", "wolf");
    let names = |doc: &Doc, library: &Library| map::roles(&doc.effective(library));
    let living = |doc: &Doc, library: &Library| {
        let m = doc.effective(library);
        names(doc, library).into_iter().filter(|r| at(&m, &key(&m, r, &[])).is_some()).collect::<Vec<_>>()
    };
    assert_eq!(living(&doc, &library), ["friend", "wolf"]);
    doc.undo();
    assert!(!doc.dirty(), "one step");
    doc.redo();
    doc.save(&mut library).unwrap();
    let written = std::fs::read_to_string(library.dir().join("missions/first.yaml")).unwrap();
    assert!(written.contains("# Who comes.") && written.contains("# Fast ones."), "{written}");
    assert!(written.contains("destroyed_all(wolf)") && written.contains("from: wolf"), "{written}");
    let again = Doc::open(&library, "first").unwrap();
    assert_eq!(living(&again, &library), ["friend", "wolf"]);

    // A second rename, into the mod's own file.
    let mut doc = again;
    doc.rename_role(&library, "wolf", "lynx");
    doc.save(&mut library).unwrap();
    let written = std::fs::read_to_string(library.dir().join("missions/first.yaml")).unwrap();
    assert!(written.contains("# Fast ones.") && written.contains("destroyed_all(lynx)"), "{written}");
    std::fs::remove_dir_all(&root).unwrap();
}
