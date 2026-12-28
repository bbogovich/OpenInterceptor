use super::*;
use crate::formats::yaml::parse;

/// Writes `doc` and checks that it reads back the same.
fn round(doc: &Node) -> String {
    let text = write(doc);
    let again = parse(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert!(same(doc, &again), "{text}");
    text
}

fn map(entries: Vec<(&str, Node)>) -> Node {
    Node { value: Value::Map(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect()), line: 0 }
}

fn seq(items: Vec<Node>) -> Node {
    Node { value: Value::Seq(items), line: 0 }
}

fn q(text: &str) -> Node {
    Node { value: Value::Scalar { text: text.into(), quoted: true }, line: 0 }
}

/// Texts that are easily read as something else, in every place a value can stand.
#[test]
fn awkward_strings_survive() {
    let awkward = [
        "a: b",
        "a:",
        "#x",
        "a #b",
        "\"quoted\"",
        "say \"hi\" now",
        "'single'",
        "it's",
        "- 'x",
        "x, 'y # z",
        "@key",
        "12",
        "-3.5",
        "yes",
        "no",
        "true",
        "null",
        "~",
        "",
        " padded ",
        "two\nlines\n",
        "tab\there",
        "back\\slash",
        "cr\rhere",
        "[a]",
        "a[",
        "{b}",
        "x}",
        "a, b",
        "&a",
        "*a",
        "!a",
        "|",
        ">-",
        "? q",
        "-",
        "- x",
        "%d",
        "`x`",
        "é \u{a0}",
        "\u{a0}x",
        "\u{2028}",
        "---",
        "...",
        "{system} is lost",
    ];
    for text in awkward {
        for quoted in [true, false] {
            let n = Node { value: Value::Scalar { text: text.into(), quoted }, line: 0 };
            let many = vec![n.clone(), n.clone()];
            let mut doc = map(vec![("block", n.clone()), ("list", seq(many.clone())), ("m", map(vec![("k", n)]))]);
            if !quoted {
                // A plain scalar that needs quotes is written quoted: compare texts only.
                let written = write(&doc);
                let again = parse(&written).unwrap_or_else(|e| panic!("{text:?}: {e}\n{written}"));
                let listed = again.get("list").and_then(Node::as_seq).unwrap_or(&[]);
                let inner = again.get("m").and_then(|m| m.get("k"));
                for found in [again.get("block"), listed.first(), inner] {
                    assert_eq!(found.and_then(Node::as_str), Some(text), "{written}");
                }
                continue;
            }
            round(&doc);
            doc = seq(vec![map(vec![("a", seq(many))])]);
            round(&doc);
        }
    }
    for key in ["a: b", "with \"quote\"", "it's", "#", "- x", "a, b", "[", "", "x y", "true"] {
        round(&map(vec![(key, q("v")), ("o", map(vec![(key, q("v"))]))]));
    }
}

#[test]
fn fresh_output_looks_like_the_campaigns_files() {
    let doc = parse(
        "missions:\n  a:\n    name: \"@n\"\n    player: {class: choose}\n    objectives:\n      win: \"time > 1s\"\n    roles:\n      wing: {class: comet, ai: wingman}\n    waves:\n      - {role: wing, when: \"time > 2s\"}\n",
    )
    .unwrap();
    let text = write(&doc);
    assert!(text.contains("    player: {class: choose}\n    objectives:\n      win: \"time > 1s\"\n"), "{text}");
    assert!(
        text.contains(
            "      wing: {class: comet, ai: wingman}\n    waves:\n      - {role: wing, when: \"time > 2s\"}\n"
        ),
        "{text}"
    );
}

const FILE: &str = "# The head of the file.\n\nmissions:\n  # About one,\n  # in two lines.\n  one:\n    order: 1   # first\n    # The player.\n    player: {class: choose}\n    roles:\n      # The wing.\n      wing: {class: comet, ai: wingman}\n      # The foe.\n      foe:\n        class: saucer   # round\n        count: 2\n    chatter:\n      # At once.\n      - {when: \"time > 1s\", line: \"@a\"}\n      # Later.\n      - when: \"time > 9s\"\n        line: \"@b\"   # said late\n    over: >-\n      a long\n      # not a comment\n\n  # About two.\n  two:\n    order: 2\n# The end.\n";

fn changed(edit: impl Fn(&mut Node)) -> String {
    let mut doc = parse(FILE).unwrap();
    edit(&mut doc);
    rewrite(FILE, &doc).unwrap()
}

/// The entry at `path`, to be changed.
fn at<'a>(mut n: &'a mut Node, path: &[&str]) -> &'a mut Node {
    for p in path {
        n = match &mut n.value {
            Value::Map(m) => &mut m.iter_mut().find(|(k, _)| k == p).unwrap().1,
            Value::Seq(s) => &mut s[p.parse::<usize>().unwrap()],
            _ => panic!("no {p}"),
        };
    }
    n
}

#[test]
fn what_did_not_change_is_copied_line_for_line() {
    assert_eq!(changed(|_| {}), FILE);
    let out = changed(|d| *at(d, &["missions", "one", "order"]) = Node::text("7", 0));
    assert_eq!(out, FILE.replace("order: 1   # first", "order: 7   # first"));
    let out = changed(|d| *at(d, &["missions", "one", "roles", "foe", "count"]) = Node::text("3", 0));
    assert_eq!(out, FILE.replace("count: 2", "count: 3"));
    let out = changed(|d| *at(d, &["missions", "one", "player", "class"]) = Node::text("comet", 0));
    assert_eq!(out, FILE.replace("{class: choose}", "{class: comet}"));
    let out = changed(|d| *at(d, &["missions", "one", "chatter", "1", "line"]) = q("@c"));
    assert_eq!(out, FILE.replace("\"@b\"   # said late", "\"@c\"   # said late"));
    let out = changed(|d| *at(d, &["missions", "one", "chatter", "0", "line"]) = q("@c"));
    assert_eq!(out, FILE.replace("\"@a\"", "\"@c\""));
}

#[test]
fn added_and_removed_entries_leave_the_others_alone() {
    let remove = |d: &mut Node, k: &str| match &mut at(d, &["missions"]).value {
        Value::Map(m) => m.retain(|(x, _)| x != k),
        _ => panic!(),
    };
    let out = changed(|d| remove(d, "one"));
    assert_eq!(
        out,
        "# The head of the file.\n\nmissions:\n\n  # About two.\n  two:\n    order: 2\n# The end.\n"
            .replace("missions:\n\n", "missions:\n")
    );
    let out = changed(|d| remove(d, "two"));
    assert!(out.contains("# About one,") && !out.contains("About two") && out.ends_with("# The end.\n"), "{out}");
    let out = changed(|d| match &mut at(d, &["missions"]).value {
        Value::Map(m) => m.push(("three".into(), map(vec![("order", Node::text("3", 0))]))),
        _ => panic!(),
    });
    assert!(out.contains("    order: 2\n\n  three:\n    order: 3\n# The end.\n"), "{out}");
}

#[test]
fn a_key_is_renamed_where_it_stands() {
    let out = rename_key(FILE, &["missions", "two"], "second").unwrap();
    assert_eq!(out, FILE.replace("  two:\n", "  second:\n"));
    assert!(rename_key(FILE, &["missions", "none"], "x").is_none());
    let crlf = "a:\r\n  b: 1 # c\r\n";
    assert_eq!(rename_key(crlf, &["a", "b"], "d").unwrap(), "a:\r\n  d: 1 # c\r\n");
}

/// Every entry of every file of both campaigns: change its first scalar and nothing else may
/// move.
#[test]
fn a_change_in_the_campaigns_files_changes_one_line() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = 0;
    for dir in ["resources/default/missions", "packs/interceptor/missions"] {
        for f in crate::content::yaml_files(&root.join(dir)) {
            let text = std::fs::read_to_string(&f).unwrap();
            let doc = parse(&text).unwrap();
            round(&doc);
            files += 1;
            let n = doc.get("missions").and_then(Node::as_map).unwrap().len();
            for i in 0..n {
                let mut new = doc.clone();
                let Value::Map(top) = &mut new.value else { panic!() };
                let Value::Map(all) = &mut top[0].1.value else { panic!() };
                let Value::Map(m) = &mut all[i].1.value else { panic!() };
                m.push(("zz_new".into(), q("x: y")));
                let out = rewrite(&text, &new).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
                assert_eq!(out.lines().count(), text.lines().count() + 1, "{}: entry {i}", f.display());
            }
        }
    }
    assert!(files >= 6);
}
