//! Tests of the Goals page's logic, on missions made up here and on the default campaign's.

use super::*;
use crate::content::mission_edit::{Doc, Library};
use crate::content::pack::{PackInfo, PackKind};
use crate::content::workshop::{self, New};
use crate::formats::yaml;
use std::path::{Path, PathBuf};

const MISSION: &str = "\
roles:
  foe: {class: dart}
objectives:
  win: destroyed_all(foe)
timer: {after: 20min, then: lose}
secondary:
  safe: player_alive
  quick: {when: time < 1min, hidden: yes, reward: [\"money(5)\"]}
outcomes:
  win: [salvage, \"one_of(3: money(100) | 1: nothing)\", \"script(scripts/a.ois:f)\"]
";

fn mission() -> Node {
    yaml::parse(MISSION).unwrap()
}

fn texts(items: &[Node]) -> Vec<&str> {
    items.iter().filter_map(Node::as_str).collect()
}

#[test]
fn every_action_but_a_script_is_offered_and_can_be_made() {
    for def in action::MISSION_ACTIONS.iter().filter(|a| a.name != "script") {
        let r = reward(def.name).unwrap_or_else(|| panic!("no kind for {}", def.name));
        assert_eq!(r.values.len(), if def.name == "one_of" { 0 } else { def.args.len() }, "{}", def.name);
        let values: Vec<String> = r
            .values
            .iter()
            .map(|(_, takes, start)| match takes {
                Takes::Name(_) if start.is_empty() => "x".to_string(),
                _ => start.to_string(),
            })
            .collect();
        compose(def.name, &values).unwrap_or_else(|e| panic!("{}: {e}", def.name));
    }
    assert!(compose("money", &["lots".into()]).is_err());
    assert!(compose("relation", &["a, b".into(), "1".into()]).unwrap_err().contains("one value"));
    assert!(compose("score", &[String::new()]).unwrap_err().contains("nothing is chosen"));
}

#[test]
fn a_list_is_shown_as_lines_with_the_lot_under_it() {
    let mut known = Known::default();
    known.put(Of::Item, [("ore".to_string(), "Iron ore".to_string())].into_iter());
    let items = list(&mission(), &Owner::Result(0)).unwrap();
    let all = lines(&items, &known);
    let said: Vec<&str> = all.iter().map(|l| l.words.trim()).collect();
    assert_eq!(
        said,
        [
            "salvage of the wrecks",
            "one of several, drawn by lot:",
            "weight 3 (75%)",
            "money +100",
            "weight 1 (25%): nothing",
            "runs a script: scripts/a.ois:f",
        ]
    );
    assert!(!all[5].editable && !all[1].editable && all[3].editable);
    assert_eq!(words("recover(ore, 2)", &known), "goods: 2 x Iron ore");
}

#[test]
fn lines_are_added_changed_moved_and_removed() {
    let items = list(&mission(), &Owner::Result(0)).unwrap();
    let lot = |v: &[Node]| v[1].as_str().unwrap().to_string();
    let v = replace(&items, At::Sub(1, 0, 0), "money(200)").unwrap();
    assert_eq!(lot(&v), "one_of(3: money(200) | 1: nothing)");
    let v = replace(&v, At::Choice(1, 1), "3").unwrap();
    assert!(lot(&v).ends_with("| 3: nothing)"));
    assert!(replace(&v, At::Choice(1, 1), "0").is_err());
    let (v, at) = add(&v, Some(At::Choice(1, 1)), "salvage").unwrap();
    assert_eq!((at, call(&v, at).unwrap()), (At::Sub(1, 1, 0), "salvage".to_string()));
    assert!(add(&v, Some(at), "message(hi)").is_err());
    let (v, at) = add_choice(&v, At::Action(1)).unwrap();
    assert_eq!(at, At::Choice(1, 2));
    let (v, at) = shift(&v, at, false).unwrap();
    assert_eq!((at, lot(&v)), (At::Choice(1, 1), "one_of(3: money(200) | 1: nothing | 3: salvage)".into()));
    assert!(shift(&v, At::Action(0), false).is_none());
    let v = remove(&v, At::Choice(1, 0)).unwrap();
    let v = remove(&v, At::Choice(1, 0)).unwrap();
    let v = remove(&v, At::Choice(1, 0)).unwrap();
    // A lot without a choice goes, the script stays.
    assert_eq!(texts(&v), ["salvage", "script(scripts/a.ois:f)"]);
    let (v, at) = add(&v, None, "score(x)").unwrap();
    assert_eq!((at, v.len()), (At::Action(2), 3));
}

#[test]
fn a_side_objective_written_short_is_written_out_when_changed() {
    let m = mission();
    let all = tasks(&m);
    assert_eq!((all[0].when.as_str(), all[1].hidden), ("player_alive", true));
    let c = set_hidden(&m, &all[0], true);
    assert_eq!(c[0].0, ["secondary", "safe"]);
    assert_eq!(c[0].1.as_ref().and_then(|n| n.get("when")).and_then(Node::as_str), Some("player_alive"));
    assert!(set_condition(&m, &all[0], "when", "").unwrap_err().contains("condition"));
    assert!(set_condition(&m, &all[0], "when", "player_alive").unwrap().is_empty());
    assert_eq!(new_task(&m, Tier::Tertiary).unwrap().1, "objective_1");
    let moved = shift_task(&m, &all[1], false).unwrap();
    let order: Vec<&String> = moved[0].1.as_ref().and_then(Node::as_map).unwrap().iter().map(|(k, _)| k).collect();
    assert_eq!(order, ["quick", "safe"]);
    assert_eq!(set_tier(&m, &all[1], Tier::Tertiary).unwrap().len(), 2);
}

#[test]
fn how_it_ends_is_checked_and_warned_about() {
    let m = mission();
    assert_eq!(warning(&m), None);
    assert!(set_end(&m, End::Limit, "soon").is_err());
    assert_eq!(set_end(&m, End::Limit, "").unwrap()[0].0, ["timer"]);
    let none = yaml::parse("roles: {a: {class: dart}}").unwrap();
    assert!(warning(&none).unwrap().contains("cannot end"));
    assert!(set_end(&none, End::Then, "win").is_err());
    let lost = yaml::parse("objectives: {lose: not player_alive}").unwrap();
    assert!(warning(&lost).unwrap().contains("cannot be won"));
}

/// Takes every row and line of the page and writes it back.
fn rewrite(doc: &mut Doc, library: &Library) {
    let m = doc.effective(library);
    for end in End::ALL {
        if let Some(now) = value(&m, end) {
            doc.set_all(library, &set_end(&m, end, &now).unwrap());
        }
    }
    for task in tasks(&m) {
        for (key, now) in [("when", &task.when), ("keep", &task.keep)] {
            if !now.is_empty() {
                doc.set_all(library, &set_condition(&m, &task, key, now).unwrap());
            }
        }
    }
    let owners = (0..RESULTS.len()).map(Owner::Result);
    let owners: Vec<Owner> = owners.chain(tasks(&m).into_iter().map(|t| Owner::Task(t.tier, t.id))).collect();
    for owner in owners {
        let m = doc.effective(library);
        let Some(mut items) = list(&m, &owner) else { continue };
        for line in lines(&items, &Known::default()).into_iter().filter(|l| l.editable) {
            let now = call(&items, line.at).unwrap();
            let again = match line.at {
                At::Choice(..) => now,
                _ => {
                    let (r, values) = split(&now).unwrap();
                    compose(r.name, &values).unwrap()
                }
            };
            items = replace(&items, line.at, &again).unwrap();
        }
        if !items.is_empty() {
            doc.set_all(library, &write(&m, &owner, items));
        }
    }
}

/// The same entries with the same values, in any order.
fn same(a: &Node, b: &Node) -> bool {
    match (a.as_map(), b.as_map()) {
        (Some(x), Some(y)) => x.len() == y.len() && x.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w))),
        _ => yaml_write::same(a, b),
    }
}

/// A folder for a mod of the default campaign.
fn a_mod(name: &str) -> (PathBuf, PackInfo, Library) {
    let root = std::env::temp_dir().join(format!("oi-goals-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("mods")).unwrap();
    let root = root.canonicalize().unwrap();
    let base = PackInfo::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/default")).unwrap();
    let new = New { name: "M".into(), kind: PackKind::Addon, base: base.id.clone(), requires_original: false };
    let pack = PackInfo::load(&workshop::create(&root.join("mods"), &new, &[]).unwrap()).unwrap();
    let library = Library::open(&root.join("mods"), &pack, std::slice::from_ref(&base), "en").unwrap();
    (root, pack, library)
}

#[test]
fn every_default_mission_keeps_its_meaning() {
    let (root, _, mut library) = a_mod("all");
    let ids: Vec<String> = library.list().into_iter().map(|l| l.id).collect();
    assert!(ids.len() > 20);
    for id in ids {
        let mut doc = Doc::open(&library, &id).unwrap();
        let before = doc.effective(&library);
        rewrite(&mut doc, &library);
        assert!(same(&before, &doc.effective(&library)), "{id}");
        assert!(!doc.dirty(), "{id}: nothing was changed");
        // And through the writer.
        doc.set(&library, &["order"], Some(Node::text("999", 0)));
        doc.save(&mut library).unwrap_or_else(|e| panic!("{id}: {e}"));
        let mut now = Doc::open(&library, &id).unwrap().effective(&library);
        let order = before.get("order").cloned();
        if let crate::formats::yaml::Value::Map(m) = &mut now.value {
            m.retain(|(k, _)| k != "order");
            m.extend(order.map(|o| ("order".to_string(), o)));
        }
        assert!(same(&before, &now), "{id}:\n{}\n{}", yaml_write::write(&before), yaml_write::write(&now));
    }
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_reward_and_a_name_are_one_step_each() {
    let (root, pack, mut library) = a_mod("step");
    let id = library.new_mission().unwrap();
    let mut doc = Doc::open(&library, &id).unwrap();
    let (changes, task) = new_task(&doc.effective(&library), Tier::Secondary).unwrap();
    doc.set_all(&library, &changes);
    let owner = Owner::Task(Tier::Secondary, task.clone());
    let m = doc.effective(&library);
    let (items, _) = add(&list(&m, &owner).unwrap(), None, "relation(consortium, +5)").unwrap();
    doc.set_all(&library, &write(&m, &owner, items));
    doc.together(|d| d.set_text(&library, &["secondary", &task, "text"], "Stay alive"));
    doc.undo();
    assert!(doc.text(&library, &["secondary", &task, "text"]).words.is_empty());
    doc.redo();
    doc.save(&mut library).unwrap();
    let written = std::fs::read_to_string(root.join("mods").join(&pack.id).join(format!("missions/{id}.yaml")));
    let written = written.unwrap();
    assert!(
        written.contains("relation(consortium, +5)") && written.contains(&format!("@task.{id}.{task}")),
        "{written}"
    );
    std::fs::remove_dir_all(&root).unwrap();
}
