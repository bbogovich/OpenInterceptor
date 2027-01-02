use super::*;
use crate::content::pack::PackKind;
use crate::content::workshop::{self, New};
use crate::content::{Content, ContentConfig};
use glam::Vec3;

/// An empty folder of the test's own, without links in its path.
fn root(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("oi-medit-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("mods")).unwrap();
    std::fs::create_dir_all(d.join("packs")).unwrap();
    d.canonicalize().unwrap()
}

fn put_file(path: PathBuf, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn file(path: PathBuf) -> String {
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A mod named `m` for the campaign at `base`.
fn a_mod(mods: &Path, base: &PackInfo) -> PackInfo {
    let new = New { name: "M".into(), kind: PackKind::Addon, base: base.id.clone(), requires_original: false };
    PackInfo::load(&workshop::create(mods, &new, &[]).unwrap()).unwrap()
}

const BASE: &str = "# The base's file.\n\nmissions:\n  # The first one,\n  # with a comment at its head.\n  first:\n    name: \"@mission.first.name\"\n    briefing: \"@mission.first.brief\"\n    order: 1   # sorted\n    player: {class: choose}\n    timer: {after: 2min, then: draw}\n    roles:\n      # Who comes.\n      foe: {class: dart, at: {distance: 3km}}\n    chatter:\n      - {when: \"time > 1s\", line: \"@chat.hello\"}\n    debrief: {win: \"@debrief.shared\"}\n\n  # The second.\n  second:\n    inherit: first\n    order: 2\n";

/// A made-up campaign, and a mod for it.
fn small(name: &str) -> (PathBuf, PackInfo, PackInfo) {
    let root = root(name);
    let base = root.join("packs/base");
    put_file(base.join("pack.yaml"), "id: base\nname: Base game\nkind: campaign\n");
    put_file(base.join("rules/ships.yaml"), "ships:\n  dart: {name: Dart}\n");
    put_file(base.join("missions/all.yaml"), BASE);
    put_file(
        base.join("text/en/all.yaml"),
        "text:\n  mission.first.name: First\n  mission.first.brief: Go.\n  chat.hello: Hello.\n  debrief.shared: Done.\n",
    );
    let base = PackInfo::load(&base).unwrap();
    let pack = a_mod(&root.join("mods"), &base);
    (root, base, pack)
}

fn open(root: &Path, base: &PackInfo, pack: &PackInfo) -> Library {
    Library::open(&root.join("mods"), pack, std::slice::from_ref(base), "en").unwrap()
}

fn text(s: &str) -> Option<Node> {
    Some(Node::text(s, 0))
}

fn value(doc: &Doc, library: &Library, path: &[&str]) -> Option<String> {
    doc.get(library, path).and_then(|n| n.as_str().map(str::to_string))
}

/// What the map does goes through the mission's entry: one change for a drag, undone at once,
/// and written so that the next to open it reads it.
#[test]
fn a_drag_on_the_map_is_one_step_and_keeps_how_the_place_is_written() {
    let (root, base, pack) = small("map");
    let mut library = open(&root, &base, &pack);
    let mut doc = Doc::open(&library, "first").unwrap();
    let stands = map::Stands { origin: Vec3::ZERO, centre: Vec3::new(0.0, 0.0, -3000.0), by_lot: false };
    let foe = map::Target::Role("foe".into());
    let changes = map::drag(&doc.effective(&library), &foe, stands, Vec3::new(3000.0, 0.0, 0.0), 10.0).unwrap();
    assert_eq!(changes.len(), 2);
    let tried = doc.tried(&library, &changes);
    assert_eq!(
        tried
            .get("roles")
            .and_then(|r| r.get("foe"))
            .and_then(|f| f.get("at"))
            .and_then(|a| a.get("distance"))
            .and_then(Node::as_str),
        Some("4.24km")
    );
    assert!(!doc.dirty(), "trying changes nothing");
    let before = doc.revision();
    doc.set_all(&library, &changes);
    assert_eq!(doc.revision(), before + 1);
    assert_eq!(value(&doc, &library, &["roles", "foe", "at", "distance"]).as_deref(), Some("4.24km"));
    doc.undo();
    assert!(!doc.dirty(), "one step takes all of it back");
    doc.redo();
    // A new list and an inherited entry: put down, saved and read again.
    let new = map::New::Jump;
    let (changes, _) = map::add(&doc.effective(&library), &new, Vec3::ZERO, Vec3::new(0.0, 0.0, -5000.0)).unwrap();
    doc.set_all(&library, &changes);
    doc.save(&mut library).unwrap();
    let again = Doc::open(&library, "first").unwrap();
    assert_eq!(value(&again, &library, &["jump_points", "0", "distance"]).as_deref(), Some("5km"));
    assert_eq!(value(&again, &library, &["roles", "foe", "at", "distance"]).as_deref(), Some("4.24km"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_cutscenes_of_a_mission_are_shown_and_kept() {
    let shown: Vec<String> = fields::simple().iter().map(|s| s.path.join(".")).collect();
    assert!(shown.iter().any(|p| p == "cutscene.before") && shown.iter().any(|p| p == "cutscene.win"), "{shown:?}");
    let (root, base, pack) = small("cutscene");
    let mut library = open(&root, &base, &pack);
    let mut doc = Doc::open(&library, "first").unwrap();
    doc.set_all(&library, &[(vec!["cutscene".into(), "win".into()], text("triumph"))]);
    doc.save(&mut library).unwrap();
    // Another change, by somebody who opens the saved mission, leaves the key alone.
    let mut again = Doc::open(&library, "first").unwrap();
    again.set_all(&library, &[(vec!["order".into()], text("7"))]);
    again.save(&mut library).unwrap();
    let last = Doc::open(&library, "first").unwrap();
    assert_eq!(value(&last, &library, &["cutscene", "win"]).as_deref(), Some("triumph"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn only_the_players_own_folders_are_opened() {
    let root = root("refused");
    let resources = Path::new(env!("CARGO_MANIFEST_DIR"));
    for dir in ["resources/default", "packs/interceptor"] {
        let shipped = PackInfo::load(&resources.join(dir)).unwrap();
        let e = Library::open(&root.join("mods"), &shipped, &[], "en").unwrap_err();
        assert!(e.contains("came with the game"), "{e}");
    }
    // A link in the mods folder that leads to a shipped campaign is one too.
    #[cfg(unix)]
    {
        let link = root.join("mods/sneaky");
        std::os::unix::fs::symlink(resources.join("resources/default"), &link).unwrap();
        let p = PackInfo::load(&link).unwrap();
        assert!(Library::open(&root.join("mods"), &p, &[], "en").is_err());
    }
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_list_says_where_each_mission_comes_from() {
    let (root, base, pack) = small("list");
    put_file(pack.dir.join("missions/x.yaml"), "missions:\n  first: {order: 5}\n  mine: {name: Mine}\n");
    put_file(pack.dir.join("missions/broken.yaml"), "missions:\n\tx: 1\n");
    let library = open(&root, &base, &pack);
    let list: Vec<(String, String, Origin)> = library.list().into_iter().map(|l| (l.id, l.title, l.origin)).collect();
    assert_eq!(
        list,
        [
            ("mine".into(), "Mine".into(), Origin::Mine),
            ("first".into(), "First".into(), Origin::Changed),
            ("second".into(), "First".into(), Origin::Base("Base game".into())),
        ]
    );
    assert!(library.problems.len() == 1 && library.problems[0].contains("tabs"), "{:?}", library.problems);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn undo_and_redo_go_back_and_forth() {
    let (root, base, pack) = small("undo");
    let library = open(&root, &base, &pack);
    let mut doc = Doc::open(&library, "first").unwrap();
    assert!(!doc.dirty() && !doc.can_undo() && !doc.can_redo());
    doc.set(&library, &["order"], text("7"));
    doc.set(&library, &["timer", "after"], text("3min"));
    doc.set_text(&library, &["briefing"], "Stay.");
    assert!(doc.dirty() && doc.can_undo());
    doc.undo();
    assert_eq!(doc.text(&library, &["briefing"]).words, "Go.");
    doc.undo();
    assert_eq!(value(&doc, &library, &["timer", "after"]).as_deref(), Some("2min"));
    doc.redo();
    assert_eq!(value(&doc, &library, &["timer", "after"]).as_deref(), Some("3min"));
    doc.undo();
    doc.undo();
    assert!(!doc.dirty() && !doc.can_undo() && doc.can_redo(), "back where it was");
    // A new change forgets what could have been redone; the same value is no change.
    doc.set(&library, &["order"], text("1"));
    assert!(doc.can_redo() && !doc.can_undo());
    doc.set(&library, &["order"], text("8"));
    assert!(!doc.can_redo());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_base_mission_is_copied_into_the_mod_at_the_first_save() {
    let (root, base, pack) = small("first-save");
    let mut library = open(&root, &base, &pack);
    let mut doc = Doc::open(&library, "first").unwrap();
    assert_eq!(doc.save(&mut library).unwrap(), Vec::<String>::new(), "nothing changed, nothing written");
    doc.set(&library, &["order"], text("7"));
    doc.set_text(&library, &["briefing"], "Stay: \"here\" # now");
    let written = doc.save(&mut library).unwrap();
    assert_eq!(written, ["text/en/first.yaml", "missions/first.yaml"]);
    assert!(!doc.dirty());
    let mission = file(pack.dir.join("missions/first.yaml"));
    assert!(mission.contains("# The first one,\n  # with a comment at its head.\n  first:"), "{mission}");
    assert!(mission.contains("order: 7   # sorted") && mission.contains("# Who comes."), "{mission}");
    assert!(!mission.contains("second"), "only the one mission");
    assert_eq!(file(base.dir.join("missions/all.yaml")), BASE, "the base is left alone");
    assert_eq!(library.text("mission.first.brief"), Some("Stay: \"here\" # now"));
    assert_eq!(library.list()[0].origin, Origin::Changed);
    // A key taken away must stay away although the base has it: it is written empty.
    doc.set(&library, &["timer"], None);
    assert_eq!(doc.get(&library, &["timer"]), None);
    doc.save(&mut library).unwrap();
    let mission = file(pack.dir.join("missions/first.yaml"));
    assert!(mission.contains("timer: ~") && mission.contains("# Who comes."), "{mission}");
    let again = Doc::open(&library, "first").unwrap();
    assert_eq!(again.get(&library, &["timer"]), None);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn shared_texts_are_not_changed_under_others() {
    let (root, base, pack) = small("shared");
    let library = open(&root, &base, &pack);
    let mut doc = Doc::open(&library, "first").unwrap();
    // `second` inherits from `first`, but names no text itself; make another that does.
    put_file(pack.dir.join("missions/other.yaml"), "missions:\n  other: {debrief: {win: \"@debrief.shared\"}}\n");
    let library = {
        drop(library);
        open(&root, &base, &pack)
    };
    doc.set_text(&library, &["debrief", "win"], "Mine alone.");
    let t = doc.text(&library, &["debrief", "win"]);
    assert_eq!((t.key.as_deref(), t.words.as_str()), (Some("debrief.first.win"), "Mine alone."));
    // A text nobody else names keeps its key; an empty field gets one.
    doc.set_text(&library, &["name"], "Renamed");
    assert_eq!(doc.text(&library, &["name"]).key.as_deref(), Some("mission.first.name"));
    doc.set_text(&library, &["orders"], "Hold.");
    assert_eq!(doc.text(&library, &["orders"]).key.as_deref(), Some("orders.first"));
    doc.set_text(&library, &["chatter", "0", "line"], "Hi.");
    assert_eq!(doc.text(&library, &["chatter", "0", "line"]).words, "Hi.");
    assert_eq!(doc.text(&library, &["chatter", "0", "line"]).key.as_deref(), Some("chat.hello"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_save_keeps_the_other_missions_of_the_file() {
    let (root, base, pack) = small("others");
    let mine = "# My missions.\n\nmissions:\n  # A.\n  a:\n    order: 1\n    roles: {x: {class: dart}}   # one\n\n  # B, by hand.\n  b:\n    order:   2\n    roles:\n      y: {class: dart}\nships:\n  # A ship of mine.\n  big: {name: Big}\n";
    put_file(pack.dir.join("missions/m.yaml"), mine);
    let mut library = open(&root, &base, &pack);
    let mut doc = Doc::open(&library, "a").unwrap();
    doc.set(&library, &["order"], text("9"));
    assert_eq!(doc.save(&mut library).unwrap(), ["missions/m.yaml"]);
    assert_eq!(file(pack.dir.join("missions/m.yaml")), mine.replace("order: 1", "order: 9"));
    // Changed by hand while it was open: not written over.
    doc.set(&library, &["order"], text("3"));
    put_file(pack.dir.join("missions/m.yaml"), &mine.replace("order: 1", "order: 4"));
    library.reload();
    library.own.get_mut("a").unwrap()[0].node = Node::text("old", 0);
    assert!(doc.save(&mut library).unwrap_err().contains("changed by something else"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_wrong_value_is_not_saved() {
    let (root, base, pack) = small("wrong");
    let mut library = open(&root, &base, &pack);
    let mut doc = Doc::open(&library, "first").unwrap();
    doc.set(&library, &["order"], text("soon"));
    assert!(doc.save(&mut library).unwrap_err().contains("expected a number"));
    assert!(!pack.dir.join("missions/first.yaml").exists());
    std::fs::remove_dir_all(&root).unwrap();
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_mod_is_not_written() {
    let (root, base, pack) = small("link");
    let outside = root.join("outside.yaml");
    put_file(outside.clone(), "missions:\n  a: {order: 1}\n");
    std::os::unix::fs::symlink(&outside, pack.dir.join("missions/a.yaml")).unwrap();
    let mut library = open(&root, &base, &pack);
    let mut doc = Doc::open(&library, "a").unwrap();
    doc.set(&library, &["order"], text("2"));
    assert!(doc.save(&mut library).unwrap_err().contains("link"));
    assert_eq!(file(outside), "missions:\n  a: {order: 1}\n");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn new_copy_rename_and_remove() {
    let (root, base, pack) = small("whole");
    let mut library = open(&root, &base, &pack);
    let new = library.new_mission().unwrap();
    assert_eq!(new, "new_mission");
    assert_eq!(library.new_mission().unwrap(), "new_mission_2");
    let doc = Doc::open(&library, &new).unwrap();
    assert_eq!(doc.text(&library, &["name"]).words, "New mission");
    assert_eq!(value(&doc, &library, &["roles", "enemies", "class"]).as_deref(), Some("dart"), "the base's ship");

    let copy = library.copy("first").unwrap();
    assert_eq!(copy, "first_copy");
    let text_of_copy = file(pack.dir.join("missions/first_copy.yaml"));
    assert!(text_of_copy.contains("# with a comment at its head.\n  first_copy:"), "{text_of_copy}");
    let doc = Doc::open(&library, &copy).unwrap();
    assert_eq!(doc.text(&library, &["name"]).words, "First (copy)");
    assert_eq!(value(&doc, &library, &["order"]).as_deref(), Some("1"));
    let heir = library.copy("second").unwrap();
    let doc = Doc::open(&library, &heir).unwrap();
    assert_eq!(doc.parent(&library).as_deref(), Some("first"), "still an heir");

    assert!(library.rename("first", "x").is_err(), "the base's is not renamed");
    assert!(library.rename(&copy, "Bad Id").is_err());
    assert!(library.rename(&copy, "first").is_err());
    library.rename(&copy, "renamed").unwrap();
    let renamed = file(pack.dir.join("missions/first_copy.yaml"));
    assert!(renamed.contains("  renamed:\n") && renamed.contains("# Who comes."), "{renamed}");
    assert_eq!(library.file_of("renamed").as_deref(), Some("missions/first_copy.yaml"));
    // Its file name is taken, so the next copy gets another.
    assert_eq!(library.copy("first").unwrap(), "first_copy_2");

    put_file(pack.dir.join("missions/heir.yaml"), "missions:\n  child: {inherit: renamed}\n");
    library.reload();
    assert!(library.remove("renamed").unwrap_err().contains("child"));
    library.remove("child").unwrap();
    library.remove("renamed").unwrap();
    assert!(!pack.dir.join("missions/first_copy.yaml").exists(), "nothing left in it");
    assert!(library.remove("first").is_err(), "the base's cannot be removed");
    // Removing the mod's changes leaves the base's.
    let mut doc = Doc::open(&library, "first").unwrap();
    doc.set(&library, &["order"], text("7"));
    doc.save(&mut library).unwrap();
    library.remove("first").unwrap();
    let first = library.list().into_iter().find(|l| l.id == "first").unwrap();
    assert_eq!(first.origin, Origin::Base("Base game".into()));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn every_simple_field_reads_what_it_shows() {
    let specs = fields::simple();
    let labels: Vec<String> = specs.iter().map(fields::Spec::label).collect();
    for wanted in ["order", "player.class", "player.position", "environment", "sun", "timer.after", "timer.then"] {
        assert!(labels.iter().any(|l| l == wanted), "{wanted} in {labels:?}");
    }
    assert!(!labels.iter().any(|l| l == "name" || l.starts_with("roles")));
    let later: Vec<&str> = fields::later().iter().map(|l| l.0).collect();
    for wanted in ["roles", "waves", "objectives", "outcomes", "random", "jump_points"] {
        assert!(later.contains(&wanted), "{wanted} in {later:?}");
    }
    let ty = |l: &str| specs.iter().find(|s| s.label() == l).unwrap().ty.clone();
    let shown = |l: &str, typed: &str| fields::read(&ty(l), typed).unwrap().and_then(|n| fields::show(&n));
    assert_eq!(shown("order", " 3 "), Some("3".into()));
    assert_eq!(shown("sun", "1,0, -1"), Some("1, 0, -1".into()));
    assert_eq!(shown("timer.after", "90s"), Some("90s".into()));
    assert_eq!(shown("order", ""), None);
    for (l, bad) in
        [("order", "soon"), ("order", "inf"), ("sun", "1, 2"), ("timer.then", "maybe"), ("environment", "Big One")]
    {
        assert!(fields::read(&ty(l), bad).is_err(), "{l}: {bad}");
    }
    assert_eq!(fields::show(&crate::formats::yaml::parse("per_level: [1, 2]").unwrap()), None);
}

#[test]
fn awkward_texts_survive_a_save() {
    let (root, base, pack) = small("awkward");
    let mut library = open(&root, &base, &pack);
    for words in
        ["a: b", "# not a comment", "say \"hi\"", "it's", "@leading", "12", "yes", "two\nlines", "{system} [x], y"]
    {
        let mut doc = Doc::open(&library, "first").unwrap();
        doc.set_text(&library, &["name"], words);
        doc.set(
            &library,
            &["briefing_names"],
            fields::read(&crate::content::schema::Ty::List(Box::new(crate::content::schema::Ty::Name)), "yes, 12")
                .unwrap(),
        );
        doc.save(&mut library).unwrap();
        let again = Doc::open(&library, "first").unwrap();
        assert_eq!(again.text(&library, &["name"]).words, words, "{words:?}");
        let names = again.get(&library, &["briefing_names"]).unwrap();
        assert_eq!(fields::show(&names).as_deref(), Some("yes, 12"));
    }
    std::fs::remove_dir_all(&root).unwrap();
}

/// Every mission of both campaigns is opened in a mod, changed, saved and read again: it must
/// be what it was, but for the change, and the game must accept the mod.
#[test]
fn every_shipped_mission_is_saved_and_read_back() {
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"));
    for (name, dir) in [("default", "resources/default"), ("interceptor", "packs/interceptor")] {
        let root = root(&format!("shipped-{name}"));
        let base = PackInfo::load(&checkout.join(dir)).unwrap();
        let pack = a_mod(&root.join("mods"), &base);
        let mut library = open(&root, &base, &pack);
        assert!(library.problems.is_empty(), "{:?}", library.problems);
        let ids: Vec<String> = library.list().into_iter().map(|l| l.id).collect();
        assert!(ids.len() > 20, "{}", ids.len());
        let mut wanted = Vec::new();
        for id in &ids {
            let mut doc = Doc::open(&library, id).unwrap();
            let mut before = doc.effective(&library);
            doc.set(&library, &["order"], text("999"));
            super::put(&mut before, "order", Node::text("999", 0));
            doc.save(&mut library).unwrap_or_else(|e| panic!("{id}: {e}"));
            wanted.push((id.clone(), before));
        }
        for (id, before) in wanted {
            let now = Doc::open(&library, &id).unwrap().effective(&library);
            assert!(
                same_but_order(&before, &now),
                "{id}:\n{}\n{}",
                yaml_write::write(&before),
                yaml_write::write(&now)
            );
        }
        if name == "default" {
            let cfg = ContentConfig {
                pack_dirs: vec![checkout.join("resources")],
                mods_dir: Some(root.join("mods")),
                no_original: true,
                ..Default::default()
            };
            let content = Content::load(&cfg).unwrap();
            assert!(content.errors.is_empty(), "{:#?}", content.errors);
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
}

/// The same entries with the same values; the order of keys may differ (a key that a parent
/// gave is added at the end of a child's own).
fn same_but_order(a: &Node, b: &Node) -> bool {
    match (&a.value, &b.value) {
        (Value::Map(a), Value::Map(_)) => {
            a.len() == b.as_map().map_or(0, <[_]>::len)
                && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same_but_order(v, w)))
        }
        _ => yaml_write::same(a, b),
    }
}

/// The Check page asks about the mission as it stands, loads it with what *Save* would write
/// without writing anything, and *Show YAML* marks what will change. (With the campaign the
/// game ships, because the game's own loader is asked.)
#[test]
fn an_unsaved_mission_is_checked_and_compared_without_being_written() {
    let root = root("check");
    let shipped = crate::content::checkout_dirs();
    let base = shipped.iter().flat_map(|d| crate::content::pack::discover(d)).flatten().find(|p| p.id == "default");
    let base = base.expect("the default campaign is in the checkout");
    let pack = a_mod(&root.join("mods"), &base);
    let library = open(&root, &base, &pack);
    let mut doc = Doc::open(&library, "defend_station").unwrap();
    let config = || {
        Ok(ContentConfig {
            pack_dirs: shipped.clone(),
            mods_dir: Some(root.join("mods")),
            no_original: true,
            campaign: Some("default".into()),
            ..Default::default()
        })
    };
    // The page's validator: the real one, with the models' shapes, as the page gives it.
    let validator = |content: &crate::content::Content, id: &str| -> Vec<check::Finding> {
        let found = crate::check::check_mission(content, id, &crate::soak::collision_shapes(content));
        let fault = |f: crate::check::Finding| check::Finding {
            severity: check::Severity::Fault,
            path: check::keys(&f.path),
            message: f.message,
        };
        found.into_iter().map(fault).collect()
    };
    assert_eq!(check::check(&library, &doc, config(), &validator), []);
    let as_it_is = yaml_view::files(&library, &doc).unwrap();
    assert!(as_it_is[0].rows.iter().all(|r| !r.changed) && !as_it_is[0].rows.is_empty());
    assert!(doc.files(&library).unwrap().is_empty());

    doc.set(&library, &["roles", "raiders", "class"], text("nothing_such"));
    let found = check::check(&library, &doc, config(), &validator);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(check::target(&found[0].path), check::Target::Group("raiders".into()));
    assert!(found[0].message.contains("nothing_such"));
    let written = doc.files(&library).unwrap();
    assert_eq!(written.len(), 1);
    assert!(!written[0].0.exists(), "nothing reaches the disk");
    let compared = yaml_view::files(&library, &doc).unwrap();
    assert!(compared[0].was.contains(&format!("{} defines it", base.name)), "{}", compared[0].was);
    assert!(compared[0].rows.iter().any(|r| r.changed && r.new.as_ref().is_some_and(|n| n.1.contains("nothing_such"))));
    std::fs::remove_dir_all(&root).unwrap();
}

/// The Campaign page's changes reach the file and come back, comments kept, and each change
/// is one step to undo.
#[test]
fn every_key_of_an_offer_is_written_read_back_and_undone() {
    use offer::{By, Key, Lists};
    let (root, base, pack) = small("offer");
    let mut library = open(&root, &base, &pack);
    let lists =
        Lists { vocabulary: condition::Vocabulary { campaign: true, ..Default::default() }, ..Default::default() };
    // Each way with every key that belongs to it, and what to type for each.
    let typed = |key: Key| match key {
        Key::Every => "8d",
        Key::Chance => "40%",
        Key::FromMonth => "2",
        Key::ToMonth => "8",
        Key::Requires => "day >= 3 and money > 100",
        Key::Research => "heat_ray, deflector",
        Key::Items => "nova_bomb",
        Key::Craft | Key::Pilots => "2",
        Key::Tech => "3",
        Key::Lost => "never",
        Key::Won => "again",
        Key::Rest => "5d",
        Key::CardTitle => "A card: chapter 1",
        Key::CardText => "Words, {braces} and # marks.",
        Key::Arc => "serial",
        Key::Behind => "ch05",
        Key::Waits | Key::Known => "yes",
        Key::Faction => "dominion",
        Key::Name => "Raiders",
        Key::Sighted => "Something: coming",
        Key::From => "umbra",
        Key::Jumps => "3",
        Key::To => "science_station",
        Key::Speed => "180",
        Key::EnRoute => "second",
        Key::Strikes => "no",
        Key::Stays => "6d",
    };
    let mut doc = Doc::open(&library, "first").unwrap();
    for by in [By::Contact, By::Place, By::Message, By::Chapter] {
        let (changes, _) = offer::change_way(&doc.effective(&library), Some(by));
        doc.set_all(&library, &changes);
        // (`from` and `jumps` exclude each other, so one of them is checked by itself.)
        // (A value equal to its default is not written, so every sample differs from it; a chapter
        // that was won has no other value than the default.)
        let won = |k: Key| by == By::Chapter && k == Key::Won;
        let keys: Vec<Key> = offer::KEYS.into_iter().filter(|&k| k.applies(by) && k != Key::From && !won(k)).collect();
        for &key in &keys {
            let changes = offer::set(&doc.effective(&library), "first", &lists, key, typed(key)).unwrap();
            doc.set_all(&library, &changes);
        }
        assert!(doc.problems().is_empty(), "{:?}", doc.problems());
        doc.save(&mut library).unwrap();
        library = open(&root, &base, &pack);
        let read = Doc::open(&library, "first").unwrap().effective(&library);
        assert_eq!(offer::way(&read), Ok(Some(by)));
        for &key in &keys {
            assert_eq!(offer::text(&read, key).as_deref(), Some(typed(key)), "{by:?} {key:?}");
        }
        doc = Doc::open(&library, "first").unwrap();
    }
    let changes = offer::set(&doc.effective(&library), "first", &lists, Key::Rest, "4d").unwrap();
    doc.set_all(&library, &changes);
    doc.undo();
    assert!(!doc.dirty(), "one change, one step");
    let changes = offer::change_way(&doc.effective(&library), Some(By::Contact)).0;
    doc.set_all(&library, &changes);
    let changes = offer::set(&doc.effective(&library), "first", &lists, Key::From, "umbra").unwrap();
    doc.set_all(&library, &changes);
    doc.save(&mut library).unwrap();
    let written = file(root.join("mods").join(&pack.id).join(library.file_of("first").unwrap()));
    assert!(written.contains("# Who comes."), "the mission's comments stay:\n{written}");
    assert!(written.contains("from: umbra"), "{written}");
    // A text named by a key keeps the key and gets the new words.
    let mut doc = Doc::open(&library, "first").unwrap();
    doc.set(&library, &["offer", "approach", "sighted"], text("@chat.hello"));
    assert_eq!(offer::text(&offer::resolved(&doc, &library), Key::Sighted).as_deref(), Some("Hello."));
    let changes = offer::set(&offer::resolved(&doc, &library), "first", &lists, Key::Sighted, "Look out").unwrap();
    offer::apply(&mut doc, &library, &changes);
    assert_eq!(value(&doc, &library, &["offer", "approach", "sighted"]).as_deref(), Some("@chat.hello"));
    assert_eq!(doc.text(&library, &["offer", "approach", "sighted"]).words, "Look out");
    // Taking the offer away leaves no trace of it.
    let mut doc = Doc::open(&library, "first").unwrap();
    let changes = offer::change_way(&doc.effective(&library), None).0;
    doc.set_all(&library, &changes);
    assert_eq!(doc.own().get("offer"), None);
}
