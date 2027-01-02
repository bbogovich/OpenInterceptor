//! Tests of the validator: each check with a mission, campaign or pack that has just that fault.

use super::*;
use crate::content::ContentConfig;

#[test]
fn an_order_nobody_can_fly_is_reported_before_the_battle() {
    let rules = (*crate::sim::test_support::rules()).clone();
    let text = "player: {class: fighter}\nobjectives: {win: time > 1h}\nroles:\n  \
                a: {class: raider, at: {distance: 1km}, orders: [{do: hold}, {when: time > 1s, do: steal_cargo}]}\n";
    let doc = crate::formats::yaml::parse(text).expect("valid");
    let classes: Vec<String> = rules.ships.iter().map(|c| c.id.clone()).collect();
    let get = crate::content::schema::Get(&doc);
    let m = MissionDef::parse("t", get, 0, &classes, &rules.difficulty_levels).expect("reads");
    let found = unflyable_orders(&rules, &m);
    // These rules have no `orders:` table, and a raider has no tractor beam.
    assert!(found.iter().any(|e| e.contains("hold: the rules do not say")), "{found:?}");
    assert!(found.iter().any(|e| e.contains("no tractor beam")), "{found:?}");
}

/// The repository's own default campaign must always pass the check: it is the
/// template modders copy, and the one campaign every build can test without
/// original data.
/// Enemies may jump out of a battle, and `destroyed_all` never comes true then: a mission
/// won that way alone needs another end.
#[test]
fn no_default_mission_goes_on_for_ever_when_an_enemy_escapes() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/default/missions");
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    let text = read("missions.yaml") + &read("chapters.yaml");
    for mission in text.split("\n    objectives:\n").skip(1) {
        let ends = mission.split("\n    outcomes:").next().unwrap();
        let win = ends.lines().find(|l| l.trim_start().starts_with("win:")).unwrap_or("");
        let other = ["draw:", "timer:", "retreated_all"].iter().any(|k| ends.contains(k));
        assert!(!win.contains("destroyed_all") || other, "{ends}");
    }
}

#[test]
fn the_default_campaign_passes() {
    let packs = crate::content::checkout_dirs();
    let content = Content::load(&ContentConfig { pack_dirs: packs, no_original: true, ..Default::default() }).unwrap();
    let report = run(&content);
    assert!(!report.failed(), "{}", report.text());
    assert!(
        report.ships >= 12 && report.models >= 12 && report.textures >= 5 && report.scenarios >= 4,
        "{}",
        report.summary()
    );
    assert!(report.summary().contains("0 errors"));
    assert_eq!(content.campaign.as_deref(), Some("default"));
}

/// What a lot may bring is looked at like any other action.
#[test]
fn a_lots_choices_are_checked_too() {
    let table = crate::script::action::MISSION_ACTIONS;
    let lot = crate::script::action::parse("one_of(1: score(a) & research(b) | 2: nothing)", table).unwrap();
    let inner: Vec<String> = campaign::plain(&lot).iter().map(|a| a.display()).collect();
    assert_eq!(inner, ["score(a)", "research(b)"]);
    let one = crate::script::action::parse("salvage", table).unwrap();
    assert_eq!(campaign::plain(&one).len(), 1);
}

#[test]
fn broken_definitions_are_errors() {
    let root = std::env::temp_dir().join(format!("oi-check-{}", std::process::id()));
    let dir = root.join("bad");
    std::fs::create_dir_all(dir.join("rules")).unwrap();
    std::fs::create_dir_all(dir.join("scenarios")).unwrap();
    std::fs::write(dir.join("pack.yaml"), "id: bad\n").unwrap();
    std::fs::write(
        dir.join("rules/r.yaml"),
        "factions: {a: {}}\nships:\n  x: {model: models/missing.obj, faction: a, playable: true, cockpit: nope, debris: [models/gone.obj]}\n  \
         y: {faction: a}\n  z: {model: m, faction: a, speeed: 3}\ncockpits: {c: {image: img/none.png}}\nbeams: {b: {sound: s/none.wav}}\n\
         sounds: {boom: s/boom.wav}\n\
         terrains:\n  t: {generate: {kind: hills}, detail: textures/none.png, scatter: [{model: models/nope.obj, count: 3}]}\n  \
         u: {generate: {kind: hills}, scatter: [{model: models/rock.obj, max_slope: 95}]}\n\
         skins: {k: {fonts: {f: fonts/none.png}, dialog: {fill: img/fill.png}}}\n\
         screens: {s: {widgets: {w: {kind: value, value: time, rect: [0, 0, 1, 1], font: nope}, \
         l: {kind: list, rect: [0, 0, 1, 1], up: {rect: [0, 0, 1, 1], images: [img/gone.png]}}, \
         b: {kind: button, centre: [1, 1], images: {sprite: img/none.png, states: 1}, sound: beep}}}}\n",
    )
    .unwrap();
    std::fs::write(dir.join("scenarios/s.yaml"), "id: s\nobjects:\n  o: {class: ghost}\n").unwrap();
    std::fs::write(dir.join("scenarios/t.yaml"), "id: t\nobjects: [\n").unwrap();
    let content = Content::load(&ContentConfig { pack_dirs: vec![root.clone()], ..Default::default() }).unwrap();
    let report = run(&content);
    let all = report.of(Severity::Error).map(ToString::to_string).collect::<Vec<_>>().join("\n");
    for needle in [
        "ships.y: no model",
        "bad/rules/r.yaml:5: ships.z.speeed: unknown key",
        "bad/scenarios/t.yaml:2: unbalanced",
        "model models/missing.obj",
        "debris",
        "unknown cockpit",
        "cockpits.c",
        "s/none.wav",
        "s/boom.wav",
        "scenarios.s",
        "terrains.t: detail textures/none.png",
        "terrains.t: scatter models/nope.obj",
        "terrains.u.scatter[0]: max_slope 95",
        "skins.k.fonts.f",
        "skins.k.dialog: img/fill.png",
        "screens.s.widgets.w: font 'nope'",
        "screens.s.widgets.l: arrow image img/gone.png",
        "screens.s.widgets.b: sprite img/none.png",
        "screens.s.widgets.b: sound 'beep'",
    ] {
        assert!(all.contains(needle), "missing '{needle}' in:\n{all}");
    }
    std::fs::remove_dir_all(&root).unwrap();
}

use super::campaign::Reach;
use crate::content::rules::Ruleset;
use crate::content::strategy::tests::{build, SAMPLE};
use crate::sim::collision::{tests::a_box, Shape, TriMesh};
use std::path::PathBuf;

/// A mission read against `rules`; `extra` follows the player and an end that can hold.
fn read(rules: &Ruleset, extra: &str) -> MissionDef {
    let text = format!("name: N\nbriefing: B\nplayer: {{class: fighter}}\n{extra}");
    let doc = crate::formats::yaml::parse(&text).expect("valid yaml");
    let classes: Vec<String> = rules.ships.iter().map(|c| c.id.clone()).collect();
    MissionDef::parse("t", crate::content::schema::Get(&doc), 0, &classes, &rules.difficulty_levels).expect("reads")
}

/// What the mission checks say, one line a finding, with the given shapes.
fn say_with(rules: Ruleset, shapes: Vec<Shape>, extra: &str) -> String {
    let m = read(&rules, extra);
    let reach = Reach::of(&rules);
    let found = mission::findings(&Arc::new(rules), &Arc::new(shapes), &reach, &m);
    found.iter().map(|f| format!("{} {f}\n", f.severity.word())).collect()
}

/// [`say_with`] the test rules and small round craft.
fn say(extra: &str) -> String {
    let rules = (*crate::sim::test_support::rules()).clone();
    let shapes = vec![Shape::sphere(10.0); rules.ships.len()];
    say_with(rules, shapes, extra)
}

/// Roles and an end for the tests that are about something else.
const PLAIN: &str = "objectives: {win: destroyed_all(a)}\nroles:\n  a: {class: raider, at: {distance: 2km}}\n";

#[test]
fn a_sound_mission_has_no_findings() {
    assert_eq!(say(PLAIN), "");
}

#[test]
fn unknown_names_in_a_mission_are_errors() {
    let all = say("jump_points: [{distance: 5km}]\nobjectives: {win: time > 9s}\nroles:\n  a: {class: raider, \
                   faction: nobody, behaviour: dance, destroyed_systems: [warp], superweapon: {target: a}, at: {distance: 2km, jump_point: 3}}\n\
                   outcomes: {win: ['relation(nobody, +1)']}\n");
    for needle in [
        "roles.a.faction: unknown faction 'nobody'",
        "roles.a.behaviour: unknown behaviour 'dance'",
        "unknown system 'warp'",
        "roles.a.superweapon: the class 'raider' has no superweapon:",
        "jump point 3",
        "outcomes.win: relation: unknown faction 'nobody'",
    ] {
        assert!(all.contains(needle), "missing '{needle}' in:\n{all}");
    }
}

#[test]
fn groups_and_waves_that_never_come_are_reported() {
    let all =
        say("objectives: {win: time > 1h}\nroles:\n  a: {class: raider, arrive: arrived(b), at: {distance: 2km}}\n  \
                   b: {class: raider, arrive: destroyed_all(a), at: {distance: 3km}}\n  \
                   c: {class: raider, arrive: time > 20min, at: {distance: 4km}}\n\
                   waves: [{role: b, when: arrived(a)}]\ntimer: {after: 10min, then: win}\n\
                   chatter: [{when: arrived(c), line: Hello}]\n");
    for needle in ["roles.a.arrive", "roles.b.arrive", "roles.c.arrive", "waves[0].when: this wave", "chatter[0].when"]
    {
        assert!(all.contains(needle), "missing '{needle}' in:\n{all}");
    }
    // A wave that can come brings its group.
    let brought =
        say("objectives: {win: destroyed_all(a)}\nroles:\n  a: {class: raider, arrive: false, at: {distance: \
                       2km}}\nwaves: [{role: a, when: time > 5s}]\n");
    assert_eq!(brought, "");
}

#[test]
fn a_mission_that_cannot_end_or_be_won_is_an_error() {
    let roles = "roles:\n  a: {class: raider, arrive: arrived(a), at: {distance: 2km}}\n";
    let all = say(&format!("objectives: {{win: destroyed_all(a)}}\n{roles}"));
    assert!(all.contains("error missions.t.objectives: the mission cannot end"), "{all}");
    let all = say(&format!("objectives: {{win: destroyed_all(a), lose: not player_alive}}\n{roles}"));
    assert!(all.contains("error missions.t.objectives.win: the mission cannot be won"), "{all}");
    // A timer that wins it is a way to win.
    let all = say(&format!("objectives: {{win: destroyed_all(a)}}\ntimer: {{after: 1min, then: win}}\n{roles}"));
    assert!(!all.contains("error"), "{all}");
}

#[test]
fn craft_inside_each_other_or_inside_something_solid_are_reported() {
    // Two static things on one spot: nothing moves them apart.
    let all = say("objectives: {win: time > 9s}\nobjects:\n  - {class: raider, position: [0, 0, -900]}\n  \
                   - {class: raider, position: [0, 0, -905]}\nroles:\n  a: {class: raider, at: {distance: 3km}}\n");
    assert!(all.contains("starts inside object.") && all.contains("missions.t.objects["), "{all}");
    // A craft inside a solid box far bigger than the sphere rule would catch.
    let mut rules = (*crate::sim::test_support::rules()).clone();
    rules.ships.truncate(3);
    let big = rules.ships.len() - 1;
    let hull = rules.ships[big].id.clone();
    let mut shapes = vec![Shape::sphere(5.0); rules.ships.len()];
    let mesh = TriMesh { triangles: a_box(glam::Vec3::ZERO, glam::Vec3::splat(200.0)) };
    shapes[big] = Shape { radius: 350.0, mesh: Some(mesh), ..Default::default() };
    let small = rules.ships[0].id.clone();
    let extra = format!(
        "objectives: {{win: time > 9s}}\nobjects:\n  - {{class: {hull}, position: [0, 0, -900]}}\n  \
         - {{class: {small}, position: [150, 0, -900]}}\nroles:\n  a: {{class: raider, at: {{distance: 3km}}}}\n"
    );
    let all = say_with(rules, shapes, &extra);
    assert!(all.contains("objects[1]: object.2 starts inside the solid object.1"), "{all}");
}

#[test]
fn an_order_nobody_can_fly_is_a_finding_at_its_role() {
    let all = say("objectives: {win: time > 9s}\nroles:\n  a: {class: raider, at: {distance: 1km}, orders: \
                   [{do: steal_cargo}]}\n");
    assert!(all.contains("error missions.t.roles.a.orders: steal_cargo"), "{all}");
}

#[test]
fn a_topic_a_side_objective_discovers_is_reachable() {
    let text = SAMPLE.replace("  basics: {size: 100}\n", "  basics: {size: 100}\n  secret: {size: 1, hidden: true}\n");
    let mut rules = campaign_rules(&text);
    let extra = format!("secondary: {{x: {{keep: time > 1s, reward: [discover(secret)]}}}}\n{PLAIN}");
    let m = read(&rules, &extra);
    rules.missions.push(m);
    assert!(Reach::of(&rules).findings(&rules).is_empty());
}

/// The test rules with a campaign made of `text` (strategy data).
fn campaign_rules(text: &str) -> Ruleset {
    let (def, errors) = build(text);
    assert!(errors.is_empty(), "{errors:?}");
    Ruleset { strategy: def, ..(*crate::sim::test_support::rules()).clone() }
}

#[test]
fn research_in_a_circle_or_never_met_is_reported() {
    let text = SAMPLE.replace(
        "  basics: {size: 100}\n",
        "  basics: {size: 100}\n  a: {size: 1, requires: research(b)}\n  b: {size: 1, requires: research(a)}\n  \
         secret: {size: 1, hidden: true}\n  after: {size: 1, requires: research(a) and day > 1}\n  \
         either: {size: 1, requires: research(a) or research(basics)}\n  \
         off: {size: 1, requires: \"false\"}\n",
    );
    let rules = campaign_rules(&text);
    let all: String = Reach::of(&rules).findings(&rules).iter().map(|f| format!("{f}\n")).collect();
    assert!(
        all.contains(
            "research.a.requires: can never be researched: its prerequisites go round in a circle (a -> b -> a)"
        ),
        "{all}"
    );
    assert!(all.contains("research.secret.requires: can never be researched: it is hidden"), "{all}");
    assert!(all.contains("research.after.requires"), "{all}");
    assert!(!all.contains("research.either") && !all.contains("research.plasma"), "{all}");
    assert!(!all.contains("research.off"), "{all}");
}

#[test]
fn a_topic_that_wants_a_craft_nobody_can_take_is_reported() {
    // Two topics, each after a prize: one craft can be taken in tow, the other cannot. (The
    // loader adds the names of all craft; here the sample campaign lists the two as flags.)
    let base = crate::sim::test_support::rules();
    let (yes, no) = (base.ships[0].id.clone(), base.ships[1].id.clone());
    let topics = format!(
        "  basics: {{size: 100}}\n  prize: {{size: 1, requires: salvaged({yes})}}\n  \
         never: {{size: 1, requires: salvaged({no})}}\n  then: {{size: 1, requires: research(never)}}\n"
    );
    let text =
        SAMPLE.replace("  basics: {size: 100}\n", &topics).replace("flags: [", &format!("flags: [{yes}, {no}, "));
    let mut rules = campaign_rules(&text);
    (rules.ships[0].capturable, rules.ships[1].capturable) = (true, false);
    let all: String = Reach::of(&rules).findings(&rules).iter().map(|f| format!("{f}\n")).collect();
    assert!(all.contains("research.never.requires") && all.contains("research.then.requires"), "{all}");
    assert!(!all.contains("research.prize"), "{all}");
}

#[test]
fn a_part_that_nothing_makes_is_reported() {
    let text = format!(
        "{SAMPLE}resources: {{ore: {{}}, dust: {{}}}}\ncomponents: {{plate: {{}}, gem: {{}}}}\n\
         facility_types: {{mine: {{role: mining}}}}\nrecipes:\n  plate: {{component: plate, inputs: {{ore: 1}}, hours: 1}}\n  \
         gem: {{component: gem, inputs: {{gem: 1}}, hours: 1}}\n"
    )
    .replace("  rocket: {cost: 100000,", "  rocket: {components: {plate: 1, gem: 1}, cost: 100000,");
    let rules = campaign_rules(&text);
    let all: String = Reach::of(&rules).findings(&rules).iter().map(|f| format!("{f}\n")).collect();
    assert!(all.contains("'ore' is never there"), "{all}");
    assert!(all.contains("hulls.rocket.components: needs 'gem'"), "{all}");
    assert!(all.contains("hulls.rocket.components: needs 'plate'"), "{all}");
}

#[test]
fn a_chapter_that_blocks_the_story_is_an_error() {
    let story = "events:\n  ch1: {arc: serial, do: [mission(t)]}\n  ch2: {arc: serial, when: research(secret)}\n\
                 arcs: {serial: {steps: [ch1, ch2]}}\n";
    let text = format!(
        "{}{story}",
        SAMPLE
            .replace("  basics: {size: 100}\n", "  basics: {size: 100}\n  secret: {size: 1, hidden: true}\n")
            .replace(
            "  laser: {kind: beam, cost: 1000, sell_price: 500}\n",
            "  laser: {kind: beam, cost: 1000, sell_price: 500}\n  nova: {kind: missile, requires: research(secret)}\n",
        )
    );
    let rules = campaign_rules(&text);
    let reach = Reach::of(&rules);
    let all: String = reach.findings(&rules).iter().map(|f| format!("{} {f}\n", f.severity.word())).collect();
    assert!(all.contains("error events.ch2.when: the chapter can never come up"), "{all}");
    let needs = format!("needs: {{missile: nova, text: No}}\n{PLAIN}");
    let shapes = vec![Shape::sphere(10.0); rules.ships.len()];
    let all = say_with(rules, shapes, &needs);
    assert!(
        all.contains("error missions.t.needs.missile: the chapter 'ch1' blocks the story: needs the missile 'nova'"),
        "{all}"
    );
    // With no item of that name at all, and no chapter, it is a warning.
    let rules = campaign_rules(SAMPLE);
    let needs = format!("needs: {{missile: nova, text: No}}\n{PLAIN}");
    let shapes = vec![Shape::sphere(10.0); rules.ships.len()];
    let all = say_with(rules, shapes, &needs);
    assert!(all.contains("warning missions.t.needs.missile: needs the missile 'nova', which no item"), "{all}");
}

/// A pack on disk with a few faults, loaded without original data.
struct Pack {
    root: PathBuf,
    content: Content,
}

impl Pack {
    fn new(name: &str, files: &[(&str, &str)]) -> Pack {
        let root = std::env::temp_dir().join(format!("oi-check-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("bad");
        for (file, text) in [("pack.yaml", "id: bad\n")].iter().chain(files) {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().expect("inside the pack")).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let config = ContentConfig { pack_dirs: vec![root.clone()], ..Default::default() };
        Pack { content: Content::load(&config).unwrap(), root }
    }
}

impl Drop for Pack {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

const SHIPS: &str = "factions: {a: {}}\nships:\n  dart: {model: m.obj, faction: a, playable: true, \
                     silhouette: textures/none.png}\nbehaviours:\n  lonely: {inherit: nothing}\n";

#[test]
fn one_mission_is_checked_with_its_file_and_line() {
    let missions = "missions:\n  m:\n    name: N\n    briefing: B\n    player: {class: choose}\n    \
                    environment: moon\n    roles:\n      a: {class: dart, behaviour: dance, at: {distance: 1km}}\n    \
                    objectives: {win: destroyed_all(a)}\n  n:\n    roles:\n      a: {class: ghost}\n";
    let ground = "terrains:\n  t: {generate: {kind: hills}, height: 100m}\nenvironments:\n  \
                  moon: {kind: atmosphere, terrain: t}\n";
    let pack = Pack::new("one", &[("rules/s.yaml", SHIPS), ("rules/e.yaml", ground), ("missions/m.yaml", missions)]);
    let found = check_mission(&pack.content, "m", &[]);
    let f = found.iter().find(|f| f.path == "roles.a.behaviour").unwrap_or_else(|| panic!("{found:#?}"));
    assert_eq!((f.file.as_str(), f.line, f.pack.as_str()), ("bad/missions/m.yaml", 8, "bad"));
    assert!(found.iter().all(|f| f.id == "m"), "{found:#?}");
    // A mission the loader refused is told by the loader's own message.
    let found = check_mission(&pack.content, "n", &[]);
    assert!(found.iter().any(|f| f.path == "roles.a.class" && f.message.contains("ghost")), "{found:#?}");
}

#[test]
fn places_under_the_ground_are_reported() {
    let missions =
        "missions:\n  m:\n    name: N\n    briefing: B\n    player: {class: dart, position: [0, -5000, 0]}\n    \
                    environment: moon\n    roles:\n      a: {class: dart, at: {distance: 3km}, \
                    path: [[0, -900, 0]]}\n    objectives: {win: destroyed_all(a)}\n";
    let ground = "terrains:\n  t: {generate: {kind: hills}, height: 100m}\nenvironments:\n  \
                  moon: {kind: atmosphere, terrain: t}\n";
    let pack = Pack::new("ground", &[("rules/s.yaml", SHIPS), ("rules/e.yaml", ground), ("missions/m.yaml", missions)]);
    let found = check_mission(&pack.content, "m", &[]);
    let under: Vec<&str> =
        found.iter().filter(|f| f.message.contains("under the ground")).map(|f| f.path.as_str()).collect();
    assert_eq!(under, ["player.position", "roles.a.path"], "{found:#?}");
}

#[test]
fn every_name_and_file_of_a_pack_is_followed() {
    let missions = "missions:\n  m:\n    name: N\n    briefing: B\n    player: {class: dart}\n    roles:\n      \
                    a: {class: dart, at: {distance: 1km}, inspect: {line: \"@no.line\"}}\n    \
                    objectives: {win: destroyed_all(a)}\n    \
                    secondary: {t: {when: time > 1s, text: \"@no.task\"}}\n    \
                    outcomes: {win: [\"script(scripts/a.ois:nothing)\"]}\n";
    let events = "events:\n  e: {do: [\"play_cutscene(none)\"]}\n";
    let pack = Pack::new(
        "refs",
        &[
            ("rules/s.yaml", SHIPS),
            ("rules/e.yaml", events),
            ("missions/m.yaml", missions),
            ("scripts/a.ois", "def something() { message(\"x\"); }\n"),
        ],
    );
    let report = run_with(&pack.content, true);
    let all = report.text();
    for needle in [
        "missing key '@no.line'",
        "missing key '@no.task'",
        "no pack has the file 'textures/none.png'",
        "no cutscene 'none'",
        "nothing",
        "behaviours.lonely: nothing mentions it",
    ] {
        assert!(all.contains(needle), "missing '{needle}' in:\n{all}");
    }
    assert!(report.failed() && all.contains("mission m:\n"), "{all}");
    assert!(run(&pack.content).of(Severity::Hint).next().is_none(), "hints only when asked for");
    let json = report.json("bad");
    assert!(json.starts_with("{\"campaign\":\"bad\",\"errors\":") && json.contains("\"pack\":\"bad\""), "{json}");
}

#[test]
fn a_mission_whose_cutscene_does_not_exist_is_reported() {
    let scene = "id: here\nlength: 2s\nentities:\n  a: {class: dart, keys: {position: [[0s, [0, 0, 0]]]}}\n";
    let missions = "missions:\n  m:\n    name: N\n    briefing: B\n    player: {class: dart}\n    \
                    cutscene: {before: here, win: nowhere}\n    \
                    roles: {a: {class: dart, at: {distance: 1km}}}\n    objectives: {win: destroyed_all(a)}\n";
    let files = [("rules/s.yaml", SHIPS), ("cutscenes/here.yaml", scene), ("missions/m.yaml", missions)];
    let pack = Pack::new("scenes", &files);
    let all = run(&pack.content).text();
    assert!(all.contains("missions.m.cutscene.win: no cutscene 'nowhere'"), "{all}");
    assert!(!all.contains("cutscene.before"), "{all}");
}

/// The warnings about the offer of mission `x`, as `key: message`.
fn offer_findings(offer: &str, more: &[&str]) -> Vec<String> {
    use crate::content::offers::tests::{battle, sound};
    let one = battle("x", offer);
    let mods: Vec<&str> = more.iter().copied().chain([one.as_str()]).collect();
    let (_, def) = sound(&mods);
    let mut out = Vec::new();
    super::offers::findings(&def, "x", &mut out);
    assert!(out.iter().all(|f| f.id == "x" && f.kind == "mission" && f.severity == Severity::Warning), "{out:#?}");
    out.iter().map(|f| format!("{}: {}", f.path, f.message)).collect()
}

#[test]
fn an_offer_without_faults_has_no_findings() {
    for offer in [
        "{by: contact}",
        "{by: contact, approach: {from: e, to: science_station}}",
        "{by: place, approach: {to: d, stays: 3d}}",
        "{by: message}",
        "{by: chapter}",
        // Three times as much work as is done by day 1, but it only asks for day 60.
        "{by: chapter, behind: ch1, months: [2, 99], ready: {research: [beams]}}",
    ] {
        let found: Vec<String> = offer_findings(offer, &[]).into_iter().filter(|f| !f.contains("month 99")).collect();
        assert!(found.is_empty(), "{offer}: {found:#?}");
    }
}

#[test]
fn an_offer_that_cannot_be_met_or_reached_is_reported() {
    for (offer, words) in [
        (
            "{by: contact, ready: {research: [dream]}}",
            "offer.ready.research: the mission is left out of the campaign: 'dream' can never",
        ),
        ("{by: message, ready: {tech: 3}}", "offer.ready.tech: the mission is left out"),
        ("{by: contact, requires: research(dream)}", "offer.requires: the mission is left out"),
        (
            "{by: chapter, behind: ch1, ready: {research: [beams]}}",
            "offer.ready.research: its turn can come on day 2, but the player cannot have 'beams' before day 15",
        ),
        ("{by: chapter, ready: {items: [stopper]}, behind: ch1}", "offer.ready.items: its turn"),
        ("{by: chapter, months: [0, 3]}", "offer.months: once month 3 is over"),
        ("{by: place, approach: {to: lost, stays: 3d}}", "offer.approach.to: nobody can reach 'lost'"),
        ("{by: contact, approach: {to: outpost}}", "offer.approach.to: there is never a 'outpost'"),
        ("{by: contact, approach: {from: lost}}", "offer.approach.from: no lane leads from 'lost'"),
        ("{by: contact, approach: {from: guard}}", "offer.approach.from: 'guard' is at home nowhere"),
        (
            "{by: message, every: 1d, chance: 100%, after: {won: again, rest: 1h}}",
            "offer.every: it comes again about every 1 days for ever",
        ),
        (
            "{by: contact, every: 6h, chance: 100%, after: {rest: 1d}}",
            "offer.after.rest: it comes again about every 1 days until it is won",
        ),
        ("{by: chapter, after: {rest: 1h}}", "offer.after.rest: it comes again"),
    ] {
        let found = offer_findings(offer, &[]);
        assert!(found.iter().any(|f| f.starts_with(words)), "{offer}\n  should say: {words}\n  says: {found:#?}");
    }
    // Where the enemy plans its months, what counts is the weight beside the other raids.
    let tempo = "tempo: {months: [4], gap: 3d}\nraids: {patrol: {chance: 30%}}\n";
    let found = offer_findings("{by: contact, chance: 90%}", &[tempo]);
    assert!(found.iter().any(|f| f.starts_with("offer.chance: it weighs more")), "{found:#?}");
    assert!(offer_findings("{by: contact, chance: 20%}", &[tempo]).is_empty());
    assert!(offer_findings("{by: contact, chance: 90%, after: {lost: never}}", &[tempo]).is_empty());
}
