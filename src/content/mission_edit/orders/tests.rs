//! Tests of the Orders page's logic, on small missions made up here.

use super::*;
use crate::content::mission::MissionDef;
use crate::content::mission_edit::{map::at, put};
use crate::content::schema::Get;
use crate::formats::{yaml, yaml_write};
use crate::sim::test_support::rules_with;
use std::sync::Arc;

const EXTRA: &str = "\
behaviours:
  visit: {states: {go: {do: dock}}}
  run: {states: {go: {do: travel}}}
  hunt: {states: {go: {do: attack}}}
  sit: {states: {go: {do: idle}}}
orders:
  hold: sit
";

const MISSION: &str = "\
player: {class: fighter}
objectives: {win: time > 1h}
roles:
  base: {class: raider, at: {distance: 2km}}
  old: {class: raider, at: {distance: 1km}, goal: {attack: base, leash: 2km}, change: {when: time > 5s, behaviour: run}}
  new:
    class: raider
    at: {distance: 1km}
    orders:
      - {do: attack, of: Base}
      - {when: time > 9s, do: defend, of: base}
  walker: {class: raider, at: {distance: 1km}, path: [[0, 0, -100], [0, 0, -900]]}
  wing: {class: fighter, ai: wingman, at: {distance: 100m}}
  plain: {class: raider, at: {distance: 1km}}
waves:
  - {role: new, when: gone(new)}
  - {role: new, when: time > 1min, orders: [{do: hold}]}
  - {role: plain, when: time > 1min, path: [[1, 0, 0]]}
";

fn rules() -> Arc<Ruleset> {
    rules_with(EXTRA, &Default::default())
}

fn mission() -> Node {
    yaml::parse(MISSION).expect("valid")
}

fn role(name: &str) -> Subject {
    Subject::Role(name.into())
}

fn page(m: &Node, subject: &Subject) -> Group {
    group(&rules(), m, subject).expect("there")
}

/// The mission with the changes made, as the editor's model makes them.
fn applied(m: &Node, changes: &[Change]) -> Node {
    fn set(node: &mut Node, path: &[String], value: &Option<Node>) {
        let Some((first, rest)) = path.split_first() else { return };
        match &mut node.value {
            Value::Seq(items) => set(&mut items[first.parse::<usize>().expect("a number")], rest, value),
            Value::Map(entries) if rest.is_empty() => match value {
                Some(v) => put(node, first, v.clone()),
                None => entries.retain(|(k, _)| k != first),
            },
            Value::Map(entries) => {
                set(&mut entries.iter_mut().find(|(k, _)| k == first).expect("there").1, rest, value);
            }
            _ => panic!("nothing at {first}"),
        }
    }
    let mut out = m.clone();
    changes.iter().for_each(|(p, v)| set(&mut out, p, v));
    out
}

/// The mission loads in the game.
fn loads(m: &Node) {
    let r = rules();
    let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
    MissionDef::parse("t", Get(m), 0, &classes, &r.difficulty_levels)
        .unwrap_or_else(|e| panic!("{e}\n{}", yaml_write::write(m)));
}

/// Writes `lines` for `subject` and returns the mission as it then is, after loading it.
fn write(m: &Node, subject: &Subject, lines: &[Line]) -> Node {
    let changed = applied(m, &changes(&rules(), m, &page(m, subject), lines).expect("accepted"));
    loads(&changed);
    changed
}

fn words_of(m: &Node, subject: &Subject) -> Vec<String> {
    page(m, subject).lines.iter().map(|l| format!("{}: {}", when_words(l), l.words())).collect()
}

fn with(m: &Node, subject: &Subject, more: Line) -> Vec<Line> {
    let mut lines = page(m, subject).lines;
    lines.push(more);
    lines
}

#[test]
fn the_page_lists_groups_and_waves_with_their_lines() {
    let m = mission();
    loads(&m);
    let all = subjects(&m);
    assert_eq!(all.len(), 9);
    assert_eq!(all[6], Subject::Wave(0));
    assert_eq!(words_of(&m, &role("old")), ["at first: Attack base", "time > 5s: Travel (flown as run)"]);
    assert!(page(&m, &role("old")).old_style);
    assert!(!page(&m, &role("new")).old_style);
    // A wave without orders shows its group's and says so; one with its own shows those.
    assert!(page(&m, &Subject::Wave(0)).follows);
    assert_eq!(words_of(&m, &Subject::Wave(0)), words_of(&m, &role("new")));
    assert_eq!(words_of(&m, &Subject::Wave(1)), ["at first: Hold"]);
    // A wave's own path, where the group has no orders and no path: the wave travels it.
    assert!(!page(&m, &Subject::Wave(2)).follows);
    assert_eq!(page(&m, &Subject::Wave(2)).path.as_deref(), Some("1 point, then stops"));
    assert_eq!(words_of(&m, &Subject::Wave(2)), ["at first (the craft's own way): Travel"]);
    assert_eq!(page(&m, &role("walker")).path.as_deref(), Some("2 points, then stops"));
    assert!(page(&m, &role("wing")).locked.expect("wingmen").contains("take precedence"));
    assert!(page(&m, &role("wing")).lines.is_empty());
    assert_eq!(summary(&page(&m, &role("old"))), "attack +1");
    assert_eq!(summary(&page(&m, &Subject::Wave(0))), "");
    assert_eq!(summary(&page(&m, &role("plain"))), "-");
    assert!(reasons(&rules(), &m, &page(&m, &role("new"))).iter().all(|r| r.is_ascii()));
}

#[test]
fn nothing_is_written_unless_something_changes() {
    let (r, m) = (rules(), mission());
    for s in ["old", "new", "walker", "plain"] {
        let g = page(&m, &role(s));
        assert_eq!(changes(&r, &m, &g, &g.lines).expect("fine"), [], "{s}");
    }
}

#[test]
fn the_first_change_of_an_old_group_replaces_its_old_keys() {
    let m = mission();
    let mut lines = page(&m, &role("old")).lines;
    lines[1].when = Some("time > 7s".into());
    let out = write(&m, &role("old"), &lines);
    let entry = at(&out, &["roles".into(), "old".into()]).expect("there");
    assert!(["goal", "change", "escort"].iter().all(|k| entry.get(k).is_none()));
    assert_eq!(words_of(&out, &role("old")), ["at first: Attack base", "time > 7s: Travel (flown as run)"]);
    assert!(!page(&out, &role("old")).old_style);
}

#[test]
fn an_untouched_line_keeps_the_files_wording() {
    let m = mission();
    let out = write(
        &m,
        &role("new"),
        &with(&m, &role("new"), {
            let mut l = Line::new(Order::Hold);
            l.when = Some("time > 20s".into());
            l
        }),
    );
    let lines = at(&out, &["roles".into(), "new".into(), "orders".into()]).and_then(Node::as_seq).expect("lines");
    assert_eq!(lines[0].get("of").and_then(Node::as_str), Some("Base"));
    assert_eq!(lines.len(), 3);
}

#[test]
fn a_change_added_to_a_path_keeps_the_path_flown() {
    let (r, m) = (rules(), mission());
    let g = page(&m, &role("walker"));
    let mut lines = g.lines.clone();
    let mut add = new_line(&r, &m, &g, Some("time > 30s".into())).expect("something quiet");
    assert_eq!(add.order, Order::Hold);
    add.when = Some("time > 30s".into());
    lines.push(add);
    let out = write(&m, &role("walker"), &lines);
    assert_eq!(words_of(&out, &role("walker")), ["at first: Travel", "time > 30s: Hold"]);
    assert_eq!(page(&out, &role("walker")).path.as_deref(), Some("2 points, then stops"));
}

#[test]
fn a_change_added_to_craft_on_their_own_writes_only_the_change() {
    let (r, m) = (rules(), mission());
    let g = page(&m, &role("plain"));
    let mut lines = g.lines.clone();
    lines.push(new_line(&r, &m, &g, Some("time > 30s".into())).expect("an order"));
    let out = write(&m, &role("plain"), &lines);
    let written = at(&out, &["roles".into(), "plain".into(), "orders".into()]).and_then(Node::as_seq);
    assert_eq!(written.expect("lines").len(), 1);
}

#[test]
fn a_wave_gets_orders_of_its_own_and_gives_them_up() {
    let m = mission();
    let wave = Subject::Wave(0);
    let mut lines = page(&m, &wave).lines;
    let out = write(&m, &wave, &lines);
    assert!(!page(&out, &wave).follows);
    assert_eq!(words_of(&out, &wave), words_of(&m, &role("new")));
    lines.clear();
    let back = write(&out, &wave, &lines);
    assert!(page(&back, &wave).follows);
}

#[test]
fn what_would_not_load_is_refused() {
    let (r, m) = (rules(), mission());
    let g = page(&m, &role("new"));
    let try_with = |line: Line| changes(&r, &m, &g, &with(&m, &role("new"), line)).expect_err("refused");
    let at_nine = |order| {
        let mut l = Line::new(order);
        l.when = Some("time > 1s".into());
        l
    };
    assert!(try_with(Line::new(Order::Hold)).contains("first line"));
    assert!(try_with(at_nine(Order::Attack)).contains("needs a group"));
    assert!(try_with(at_nine(Order::StealCargo)).contains("tractor"));
    assert!(try_with(at_nine(Order::Return)).contains("ship to go to"));
    assert!(try_with(at_nine(Order::Behaviour)).contains("name of one"));
    assert!(try_with(at_nine(Order::Board)).contains("boarding"));
    let mut gone = at_nine(Order::Defend);
    gone.of = vec!["nobody".into()];
    assert!(try_with(gone).contains("no group 'nobody'"));
}

#[test]
fn orders_a_class_cannot_fly_come_with_the_reason() {
    let (r, m) = (rules(), mission());
    let g = page(&m, &role("new"));
    assert!(possible(&r, &m, &g, Order::Attack).is_ok());
    assert!(possible(&r, &m, &g, Order::StealCargo).expect_err("no").contains("tractor"));
    assert!(possible(&r, &m, &g, Order::Scan).is_err());
    let all = reasons(&r, &m, &g);
    assert!(all.iter().any(|w| w.starts_with("Steal cargo, Capture: ") && w.contains("tractor")), "{all:?}");
    assert!(all.iter().any(|w| w.starts_with("Board: ")), "{all:?}");
    assert_eq!(behaviours(&r, Order::Dock), ["visit"]);
}

#[test]
fn another_order_drops_what_it_has_no_use_for() {
    let r = rules();
    let mut line = Line::new(Order::Attack);
    line.of = vec!["base".into()];
    line.behaviour = Some("hunt".into());
    let chance = settings(&line).into_iter().find(|s| s.key == "chance").expect("offered");
    let line = set_setting(&line, &chance, "50%").expect("a fraction");
    assert_eq!(how_words(&line), "flown as hunt, chance of taking it 50%");
    let hold = with_order(&r, &line, Order::Hold);
    assert_eq!((hold.more.len(), hold.behaviour.clone(), hold.of.len()), (0, None, 1));
    let cleared = set_setting(&line, &settings(&line)[2], "").expect("taken away");
    assert!(cleared.more.is_empty());
    assert!(set_setting(&line, &settings(&line)[0], "far").is_err());
}

#[test]
fn lines_move_only_where_the_game_allows() {
    let m = mission();
    let lines = page(&m, &role("new")).lines;
    assert!(move_line(&lines, 1, true).expect_err("no condition").contains("first line"));
    assert!(move_line(&lines, 0, true).is_err());
    assert!(move_line(&lines, 1, false).is_err());
    let mut both = lines;
    both[0].when = Some("time > 1s".into());
    let moved = move_line(&both, 0, false).expect("both have conditions");
    assert_eq!(moved[0].order, Order::Defend);
}

#[test]
fn what_is_written_per_level_is_left_alone() {
    let m = yaml::parse(
        "{roles: {a: {class: raider, goal: {attack: b, at_least: {per_level: [1, 2]}}}, \
         b: {class: raider, goal: {per_level: [{attack: a}, {guard: a}]}}}}",
    )
    .expect("valid");
    assert!(page(&m, &role("a")).locked.is_none());
    assert!(page(&m, &role("b")).locked.expect("locked").contains("per difficulty"));
}

/// Through the real document: a mission that takes its groups and waves from a parent gets
/// what the page writes, also when the page only takes something away.
#[test]
fn orders_from_a_parent_mission_can_be_changed_and_taken_away() {
    use crate::content::mission_edit::{Doc, Library};
    use crate::content::pack::{PackInfo, PackKind};
    use crate::content::workshop::{self, New};
    let root = std::env::temp_dir().join(format!("oi-orders-parent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let base = root.join("packs/base");
    for dir in [root.join("mods"), base.join("missions")] {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(base.join("pack.yaml"), "id: base\nname: Base game\nkind: campaign\n").unwrap();
    std::fs::write(
        base.join("missions/all.yaml"),
        "missions:\n  first:\n    roles:\n      base: {class: base}\n      foe: {class: raider, orders: [{do: hold}]}\n    waves:\n      - {role: foe, when: gone(foe), orders: [{do: attack, of: base}]}\n  second: {inherit: first}\n",
    )
    .unwrap();
    let base = PackInfo::load(&base).unwrap();
    let new = New { name: "M".into(), kind: PackKind::Addon, base: base.id.clone(), requires_original: false };
    let pack = PackInfo::load(&workshop::create(&root.join("mods"), &new, &[]).unwrap()).unwrap();
    let library = Library::open(&root.join("mods"), &pack, std::slice::from_ref(&base), "en").unwrap();
    let rules = rules();
    let attack = Line { of: vec!["base".into()], ..Line::new(Order::Attack) };
    for (subject, line) in [(Subject::Wave(0), Line::new(Order::Hold)), (role("foe"), attack)] {
        let mut doc = Doc::open(&library, "second").unwrap();
        // Changed: the new line is what the mission has.
        let now = doc.effective(&library);
        let page = group(&rules, &now, &subject).unwrap();
        doc.set_all(&library, &changes(&rules, &now, &page, std::slice::from_ref(&line)).unwrap());
        assert_eq!(group(&rules, &doc.effective(&library), &subject).unwrap().lines, [line], "{subject:?}");
        // Taken away, straight from what the parent says.
        doc.undo();
        assert!(!doc.dirty());
        doc.set_all(&library, &changes(&rules, &now, &page, &[]).unwrap());
        let left = group(&rules, &doc.effective(&library), &subject).unwrap();
        assert!(left.node.get("orders").is_none_or(|n| n.is_null()) || left.follows, "{subject:?}: {:?}", left.lines);
    }
    let _ = std::fs::remove_dir_all(&root);
}
