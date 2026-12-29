//! Tests of the Waves page's logic, on small missions made up here.

use super::*;
use crate::content::mission_edit::{Doc, Library};
use crate::content::pack::{PackInfo, PackKind};
use crate::content::workshop::{self, New};
use crate::formats::yaml;

const MISSION: &str = "\
roles:
  lamp: {class: barge, ai: idle, count: 1}
  raiders: {class: dart, count: [3, 4], at: {distance: 5km, bearing: [10, 0]}}
  tugs: {class: tug, arrive: time > 70s, delay: [10s, 20s], at: {distance: 3km}}
waves:
  - {role: raiders, when: gone(raiders), after: [60s, 90s], times: 2}
  - {role: tugs, when: time > 100s, every: 60s, times: 3, count: 1, at: {hangar: lamp}}
  - {role: tugs, when: gone(tugs) and alive(lamp), still: alive(lamp), path: [[0, 0, 0]]}
objectives:
  win: destroyed_all(raiders)
";

fn mission() -> Node {
    yaml::parse(MISSION).unwrap()
}

fn levels() -> Vec<String> {
    vec!["easy".into(), "hard".into()]
}

/// The entry `k` after setting `key` to `typed`, written on one line.
fn after_set(m: &Node, k: usize, key: Key, typed: &str) -> Result<String, String> {
    let Some(changes) = set(m, k, key, typed, &levels(), false)? else { return Ok("unchanged".into()) };
    let items = changes[0].1.as_ref().and_then(Node::as_seq).unwrap();
    let one = Node { value: Value::Seq(vec![items[k].clone()]), line: 0 };
    Ok(crate::formats::yaml_write::write(&one))
}

#[test]
fn a_wave_is_said_in_words() {
    let m = mission();
    let all = list(&m).unwrap();
    let s = summary(&m, &all[0], &levels());
    assert_eq!(
        [s.group, s.ships, s.when, s.after, s.times, s.from],
        ["raiders", "3-4", "the wave before is beaten", "60s to 90s", "2", "as the group"].map(String::from)
    );
    let s = summary(&m, &all[1], &levels());
    assert_eq!(
        [s.ships, s.when, s.times, s.from],
        ["1", "100s of battle have passed", "3, 60s apart", "lamp"].map(String::from)
    );
    assert_eq!(kept(&all[2]), ["still: alive(lamp) (calls it off)", "its own path"]);
}

#[test]
fn conditions_without_a_phrase_stay_as_written() {
    let names: Vec<String> = ["a", "b"].map(String::from).to_vec();
    let words = |t: &str| when_words(t, "a", &names, &[]);
    assert_eq!(words("gone(b) or alive(a)"), "b is beaten or a is still there");
    for kept in ["not gone(a)", "distance(a, b) < 2km", "gone(a) and count(b) > 0", "count(a) == disabled(a)"] {
        assert_eq!(words(kept), kept);
    }
}

#[test]
fn rows_are_written_as_the_format_has_them() {
    let m = mission();
    assert_eq!(
        after_set(&m, 0, Key::After, "45s").unwrap(),
        "- {role: raiders, when: gone(raiders), after: 45s, times: 2}\n"
    );
    assert_eq!(after_set(&m, 0, Key::After, "").unwrap(), "- {role: raiders, when: gone(raiders), times: 2}\n");
    assert!(after_set(&m, 0, Key::Count, "2 to 5").unwrap().contains("count: [2, 5]"));
    assert_eq!(after_set(&m, 0, Key::Times, "2").unwrap(), "unchanged");
    // Taking a condition as it is changes nothing, even where the file quotes it.
    let quoted = yaml::parse("roles: {a: {class: dart}}\nwaves: [{role: a, when: \"gone(a)\"}]").unwrap();
    assert_eq!(after_set(&quoted, 0, Key::When, "gone(a)").unwrap(), "unchanged");
    for (key, bad) in [
        (Key::After, "soon"),
        (Key::Times, "0"),
        (Key::Count, "many"),
        (Key::When, "nonsense("),
        (Key::When, ""),
        (Key::Group, "nobody"),
        (Key::Distance, "5km"), // no `at:` yet
    ] {
        assert!(after_set(&m, 0, key, bad).is_err(), "{key:?} {bad}");
    }
    // A condition with a comma is quoted, so that the entry stays on its line.
    let near = after_set(&m, 0, Key::When, "distance(raiders, lamp) < 2km").unwrap();
    assert!(near.starts_with("- {") && near.contains("\"distance(raiders, lamp) < 2km\""), "{near}");
}

#[test]
fn the_way_of_coming_starts_from_the_groups_place() {
    let m = mission();
    let hangar = after_set(&m, 0, Key::Way, "hangar of lamp").unwrap();
    for part in ["distance: 5km", "bearing: [10, 0]", "hangar: lamp"] {
        assert!(hangar.contains(part), "{hangar}");
    }
    assert_eq!(after_set(&m, 0, Key::Way, "as the group").unwrap(), "unchanged");
    assert!(!after_set(&m, 1, Key::Way, "as the group").unwrap().contains("at:"));
    let point = after_set(&m, 1, Key::Way, "jump point: other").unwrap();
    assert!(point.contains("at: {jump_point: other}"), "{point}");
    let rows = fields(&m, 1);
    assert_eq!(rows.iter().find(|f| f.key == Key::Way).unwrap().value, "hangar of lamp");
    assert!(rows.iter().any(|f| f.key == Key::Distance && f.unset));
    assert!(!fields(&m, 0).iter().any(|f| f.key == Key::Distance));
}

#[test]
fn values_per_level_are_kept() {
    let m = yaml::parse(
        "roles: {a: {class: dart}}\nwaves:\n  - {role: a, when: time > 1s, count: {per_level: [1, 2]}, \
         after: {per_level: [1s, 2s]}, at: {per_level: [{distance: 1km}]}}\n",
    )
    .unwrap();
    for f in fields(&m, 0) {
        let kept = matches!(f.key, Key::Count | Key::After | Key::Way);
        assert_eq!(f.control == Control::Kept, kept, "{:?}", f.key);
    }
    let whole = yaml::parse("waves: {per_level: [[], []]}").unwrap();
    assert!(list(&whole).is_none() && add(&whole, "a", false).is_err());
    let lots = yaml::parse("variants: {hard: {waves+: [{role: a}]}}\nrandom: {x: [{waves: []}]}").unwrap();
    assert_eq!(overlays(&lots), ["random.x.0", "variants.hard"]);
}

#[test]
fn the_list_is_added_to_copied_moved_and_emptied() {
    let m = mission();
    let items = |changes: &[Change]| changes[0].1.as_ref().and_then(Node::as_seq).map(<[Node]>::to_vec);
    let roles_of = |all: &[Node]| {
        all.iter().map(|w| w.get("role").and_then(Node::as_str).unwrap().to_string()).collect::<Vec<_>>()
    };
    let (changes, k) = add(&m, "lamp", false).unwrap();
    assert_eq!((k, roles_of(&items(&changes).unwrap())[k].as_str()), (3, "lamp"));
    let (changes, k) = copy(&m, 0, false).unwrap();
    assert_eq!(
        (k, roles_of(&items(&changes).unwrap())),
        (1, ["raiders", "raiders", "tugs", "tugs"].map(String::from).to_vec())
    );
    let (changes, k) = shift(&m, 0, true, false).unwrap();
    assert_eq!((k, roles_of(&items(&changes).unwrap())[0].as_str()), (1, "tugs"));
    assert!(shift(&m, 0, false, false).is_err() && shift(&m, 2, true, false).is_err());
    assert_eq!(items(&remove(&m, 0, false).unwrap()).unwrap().len(), 2);
    let one = yaml::parse("waves: [{role: a, when: time > 1s}]").unwrap();
    assert_eq!(remove(&one, 0, false).unwrap()[0].1, None);
    assert_eq!(items(&remove(&one, 0, true).unwrap()).map(|v| v.len()), Some(0));
}

#[test]
fn the_time_line_has_only_what_the_file_fixes() {
    let line = timeline(&mission(), &levels(), 0.0);
    let names: Vec<&str> = line.tracks.iter().map(|t| t.group.as_str()).collect();
    assert_eq!(names, ["raiders", "tugs", "lamp"]);
    let spans = |t: &Track| t.marks.iter().map(|m| (m.from, m.to)).collect::<Vec<_>>();
    // Waits for the battle: no time, only words.
    assert_eq!(spans(&line.tracks[0]), [(0.0, 0.0)]);
    assert_eq!(line.tracks[0].notes, ["1: when the wave before is beaten"]);
    // The arrival at 70s plus its delay, then three comings a minute apart.
    assert_eq!(spans(&line.tracks[1]), [(80.0, 90.0), (100.0, 100.0), (160.0, 160.0), (220.0, 220.0)]);
    assert_eq!(line.tracks[1].notes, ["3: when the wave before is beaten and lamp is still there"]);
    assert_eq!(line.end, 300.0);
    let endless =
        yaml::parse("roles: {a: {class: dart}}\nwaves: [{role: a, when: time > 10min, every: 1min, after: 30s}]")
            .unwrap();
    let line = timeline(&endless, &[], 15.0);
    assert_eq!(line.end, 660.0);
    assert_eq!(spans(&line.tracks[0]), [(0.0, 0.0), (630.0, 630.0)]);
    // By a jump point nobody comes before it has been open long enough, each time anew.
    let jump = yaml::parse(
        "roles: {a: {class: dart, at: {jump_point: other}}}\nwaves: [{role: a, when: time > 60s, every: 60s, times: 2}]",
    )
    .unwrap();
    assert_eq!(spans(&timeline(&jump, &[], 15.0).tracks[0]), [(0.0, 0.0), (75.0, 75.0), (150.0, 150.0)]);
}

/// A made-up campaign whose mission has commented waves, and a mod for it.
fn saved(name: &str) -> (std::path::PathBuf, PackInfo, PackInfo) {
    let root = std::env::temp_dir().join(format!("oi-waves-{name}-{}", std::process::id()));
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
        "missions:\n  first:\n    roles:\n      foe: {class: dart}\n      friend: {class: dart}\n    waves:\n      # The first of them.\n      - {role: foe, when: gone(foe)}   # soon\n      # And these.\n      - {role: friend, when: time > 5s}\n    objectives:\n      win: destroyed_all(foe)\n",
    );
    let base = PackInfo::load(&base).unwrap();
    let new = New { name: "M".into(), kind: PackKind::Addon, base: base.id.clone(), requires_original: false };
    let pack = PackInfo::load(&workshop::create(&root.join("mods"), &new, &[]).unwrap()).unwrap();
    (root, base, pack)
}

#[test]
fn a_change_is_one_step_and_keeps_the_comments() {
    let (root, base, pack) = saved("keep");
    let mut library = Library::open(&root.join("mods"), &pack, std::slice::from_ref(&base), "en").unwrap();
    let mut doc = Doc::open(&library, "first").unwrap();
    let changes = set(&doc.effective(&library), 0, Key::After, "30s", &[], false).unwrap().unwrap();
    doc.set_all(&library, &changes);
    doc.undo();
    assert!(!doc.dirty(), "one step");
    doc.redo();
    doc.save(&mut library).unwrap();
    let file = root.join("mods").join(&pack.id).join("missions/first.yaml");
    let text = std::fs::read_to_string(&file).unwrap();
    for kept in ["# The first of them.", "after: 30s}   # soon", "# And these.", "- {role: friend, when: time > 5s}"] {
        assert!(text.contains(kept), "{kept} in\n{text}");
    }
    // Removing all of a base's waves takes them away from the mod's mission.
    for _ in 0..2 {
        let changes = remove(&doc.effective(&library), 0, false).unwrap();
        doc.set_all(&library, &changes);
    }
    assert_eq!(list(&doc.effective(&library)), Some(Vec::new()));
}

#[test]
fn renaming_and_removing_a_group_reach_the_waves() {
    let (root, base, pack) = saved("rename");
    let mut library = Library::open(&root.join("mods"), &pack, std::slice::from_ref(&base), "en").unwrap();
    let mut doc = Doc::open(&library, "first").unwrap();
    doc.rename_role(&library, "foe", "wolf");
    let m = doc.effective(&library);
    let all = list(&m).unwrap();
    assert_eq!(all[0].get("role").and_then(Node::as_str), Some("wolf"));
    assert_eq!(all[0].get("when").and_then(Node::as_str), Some("gone(wolf)"));
    doc.save(&mut library).unwrap();
    // A group that a wave sends is not removed until the wave is.
    let m = doc.effective(&library);
    let why = map::remove(&m, &Target::Role("friend".into())).unwrap_err();
    assert!(why.contains("waves.1.role"), "{why}");
    doc.set_all(&library, &remove(&m, 1, false).unwrap());
    assert!(map::remove(&doc.effective(&library), &Target::Role("friend".into())).is_ok());
}
