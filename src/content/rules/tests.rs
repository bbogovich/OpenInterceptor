//! Unit tests of `content/rules.rs`.

use super::*;
use crate::formats::ini::Ini;
use crate::formats::yaml;

const ORIGINAL: &str = "[Ship_IntType1]\nSide=XCOM\nHitPoints=100\nRollRate=200\nMaxSpeed=600\n\
                            [LaserCannon]\nRange=4\nDamage=30\nEnergyCost=10\nRateOfFire=2\nSpeed=2000\n\
                            [ShieldX]\nSpecial=321\nHitPoints=50\n[ArmorX]\nHitPoints=77\n\
                            [StationHP]\nHP1=10\nHP2=20\nHP3=30\nHP4=0\nSD=7\n";

fn original_lookup() -> impl Fn(&str, &str) -> Option<Section> {
    let ini = Ini::parse(ORIGINAL);
    move |file: &str, section: &str| {
        if file.eq_ignore_ascii_case("GameSettings.ini") {
            ini.section(section).cloned()
        } else {
            None
        }
    }
}

/// A rules source from YAML text.
pub fn source(pack: usize, text: &str) -> RulesSource {
    RulesSource { pack, file: format!("pack{pack}.yaml"), doc: yaml::parse(text).unwrap() }
}

const BASE: &str = "\
factions:
  xcom: {name: X-COM, color: [0, 1, 0], hostile: [alien]}
  alien: {}
  neutral: {}
beams:
  laser: {inherit: 'original:GameSettings.ini/LaserCannon', color: [1, 0, 0]}
missiles:
  xwinder: {speed: 1000}
ships:
  interceptor:
    inherit: original:GameSettings.ini/Ship_IntType1
    model: original:INTTYPEA
    playable: true
    beams: [laser, laser]
    missiles: {xwinder: 5}
    cockpit: a
    silhouette: images/top.png
  pirate: {inherit: interceptor, playable: false, faction: alien, max_speed: 500}
objects:
  base: {model: models/base.obj, faction: xcom, hit_points: 5000}
cockpits:
  a: {image: 'original:CockpitA.dll#12000', instruments: {radar: [10, 20, 30, 40]}, wide: {blackout: true, from: 305, left: images/l.png}, ship_status: {rings: [0.8, 0.6, 0.3], tilt: 6.8, arc: 166, craft_art: [1, 2, 3, 4]}}
  vr:
    image: none
    model: models/pit.obj
    model_offset: [0, -0.5, 0]
    design: [1920, 1080]
    anchors: {mfd: {at: [0, -0.3, -0.8], normal: [0, 0.4, 0.9], size: [0.2, 0.15]}}
voices:
  radio: {acknowledge: [models/a.wav, models/b.wav], down: models/down.wav, name: Red Two, face: models/face.png}
flight: {boost: 120, bolt_frame: ship, bolt_carry: 0.2s, lighting: {rim: 0.4}}
sounds: {lock: 'original:target lock.wav'}
";

#[test]
fn fitted_equipment_and_hit_point_charts_set_protection() {
    let text = "\
factions: {xcom: {}}
ships:
  craft:
    faction: xcom
    model: m
    fitted: {shield: 'original:GameSettings.ini/ShieldX', armor: 'original:GameSettings.ini/ArmorX'}
  own:
    faction: xcom
    model: m
    shields: 5
    fitted: {shield: 'original:GameSettings.ini/ShieldX'}
  copy: {inherit: craft}
objects:
  station: {faction: xcom, model: m, inherit: 'original:GameSettings.ini/StationHP'}
  outpost: {faction: xcom, model: m, inherit: 'original:GameSettings.ini/StationHP', shield_pool: {}}
  based: {inherit: outpost, modules: [{slot: '0', class: station}]}
";
    let (rules, errors) = build(&[source(0, text)], &original_lookup());
    assert!(errors.is_empty(), "{errors:?}");
    let get = |id: &str| rules.ship(rules.ship_id(id).unwrap()).clone();
    // A shield's protection is its Special, armour's its HitPoints.
    assert_eq!((get("craft").shields, get("craft").armor), (321.0, 77.0));
    assert_eq!(get("own").shields, 5.0, "the class's own value wins");
    assert_eq!(get("copy").shields, 321.0, "inherited with the class");
    // RQ-C-01: the original reads only HP1 of a station's chart (flight README §8.1).
    assert_eq!(get("station").hull, 10.0, "hull = HP1; HP2-HP4 are never read");
    // An outpost's pool is its chart's SD (the original copies HP1 and SD at load,
    // unknowns-2026-11 §8); only a pool with no modules takes it.
    assert_eq!((get("outpost").shields, get("station").shields, get("based").shields), (7.0, 0.0, 0.0));
    let bad = "factions: {xcom: {}}\nships:\n  c: {faction: xcom, model: m, fitted: {wings: x}}\n";
    let (_, errors) = build(&[source(0, bad)], &original_lookup());
    assert!(errors.iter().any(|e| e.contains("fitted.wings")), "{errors:?}");
    // An engine's Special is its thrust in kN.
    let engine = "factions: {xcom: {}}\nships:\n  c: {faction: xcom, model: m, fitted: {engine: 'original:GameSettings.ini/ShieldX'}}\n";
    let (rules, errors) = build(&[source(0, engine)], &original_lookup());
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(rules.ship(rules.ship_id("c").unwrap()).thrust, 321.0);
}

#[test]
fn station_shield_pool_and_damage_model_keys() {
    let text = "\
factions: {xcom: {}}
objects:
  hub:
    faction: xcom
    model: m
    shields: 700
    damage_model: station
    shield_pool: {recharge: 2, on_generator_lost: keep}
    modules: [{slot: '0', class: gen}, {slot: '1', class: gun}]
  gen: {faction: xcom, model: m, shield_capacity: 3000, shielded_by_hub: true}
  gun: {faction: xcom, model: m, shield_generator: true}
  plain: {faction: xcom, model: m}
  bad: {faction: xcom, model: m, shield_pool: {on_generator_lost: melt}}
";
    let (rules, errors) = build(&[source(0, text)], &original_lookup());
    assert!(!errors.is_empty() && errors.iter().all(|e| e.contains("objects.bad")), "only `bad` fails: {errors:?}");
    assert!(errors.iter().any(|e| e.contains("on_generator_lost")), "{errors:?}");
    let get = |id: &str| rules.ship(rules.ship_id(id).unwrap()).clone();
    let hub = get("hub");
    assert_eq!(hub.damage_model, DamageModel::Station);
    assert_eq!(hub.shield_pool, Some(ShieldPool { recharge: 2.0, on_generator_lost: GeneratorLost::Keep }));
    // A capacity makes a module a generator; a generator without one feeds the
    // hub's own `shields`.
    assert_eq!(
        (get("gen").shield_generator, get("gen").shield_capacity, get("gen").shielded_by_hub),
        (true, 3000.0, true)
    );
    assert_eq!((get("gun").shield_generator, get("gun").shield_capacity), (true, 0.0));
    assert_eq!(rules.pool_capacity(rules.ship_id("hub").unwrap(), rules.ship_id("gen").unwrap()), 3000.0);
    assert_eq!(rules.pool_capacity(rules.ship_id("hub").unwrap(), rules.ship_id("gun").unwrap()), 700.0);
    // Absent keys keep today's model: two banks, ship damage.
    let plain = get("plain");
    assert_eq!((plain.shield_pool, plain.damage_model, plain.shielded_by_hub), (None, DamageModel::Ship, false));
    // The pool's defaults: 2 points per second, dropped when the generators are gone.
    let (rules, _) = build(
        &[source(0, "factions: {xcom: {}}\nobjects:\n  s: {faction: xcom, model: m, shield_pool: {}}\n")],
        &original_lookup(),
    );
    assert_eq!(
        rules.ship(rules.ship_id("s").unwrap()).shield_pool,
        Some(ShieldPool { recharge: 2.0, on_generator_lost: GeneratorLost::Drop })
    );
}

#[test]
fn original_missile_flight_cloak_and_flight_keys_parse() {
    let text = "\
flight:
  start_throttle: 50%
  finish_own: 25%
  beams_hit_missiles: {chance: 90%}
missiles:
  dart:
    launcher_rate: 4
    flight: original
    pass_fuse: 25m
    blast: {impact: 15m, radius: 200m}
    dud_on_expiry: true
    lose_lock_beyond: 170
    hit_points: 600
    max_life: 10s
    images: {count: 2, offset: 20m, after: 1s}
    retarget_every: [5s, 6s]
    intercept: {ships: 2, escorts: 1}
  plain: {}
";
    let (rules, errors) = build(&[source(0, text)], &original_lookup());
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!((rules.flight.start_throttle, rules.flight.beams_hit_missiles), (0.5, Some((0.9, 3.0))));
    let m = rules.missiles.iter().find(|m| m.id == "dart").unwrap();
    assert_eq!((m.launcher_rate, m.original_flight, m.pass_fuse, m.blast), (4.0, true, 25.0, Some((15.0, 200.0))));
    assert_eq!((m.dud_on_expiry, m.lose_lock_beyond, m.max_life), (true, 170.0, 10.0));
    assert_eq!((rules.flight.finish_own, m.intercept), (0.25, [2, 1]));
    assert_eq!(m.hit_points, 500.0, "held to the original's [10, 500]");
    assert_eq!((m.images, m.retarget_every), (Some((2, 20.0, 1.0)), Some([5.0, 6.0])));
    // Absent keys keep the engine's behaviour.
    let p = rules.missiles.iter().find(|m| m.id == "plain").unwrap();
    assert_eq!((p.launcher_rate, p.original_flight, p.blast, p.dud_on_expiry), (0.0, false, None, false));
    assert_eq!((p.hit_points, p.images, p.retarget_every), (10.0, None, None));
}

#[test]
fn hard_points_placed_modules_and_minefields_parse() {
    let text = "\
factions: {red: {}}
objects:
  hive:
    faction: red
    model: m
    destroyed_when: either
    hard_points: [{name: core, hit_points: 1400, at: [0, -217, 0], radius: 124m, message: '@x'}]
    modules: [{at: [1, 2, 3], facing: [0, 1, 0], class: gun, chance: 75%}, {slot: '4', class: gun}, {class: gun}]
    minefields: [{mine: boom, count: 4, radius: 4km, rings: [[90, 0, 90], [90, 0, -90]], chance: 55%}, {mine: nothing}]
  gun: {faction: red, model: m}
  boom: {faction: red, model: m, kind: mine}
  bad: {faction: red, model: m, destroyed_when: never}
";
    let (rules, errors) = build(&[source(0, text)], &original_lookup());
    assert!(errors.iter().any(|e| e.contains("needs slot: or at:")), "{errors:?}");
    assert!(errors.iter().any(|e| e.contains("unknown class 'nothing'")), "{errors:?}");
    assert!(errors.iter().any(|e| e.contains("destroyed_when")), "{errors:?}");
    let hive = rules.ship(rules.ship_id("hive").unwrap());
    assert_eq!(hive.destroyed_when, DestroyedWhen::Either);
    assert_eq!(
        hive.hard_points,
        vec![HardPoint {
            name: "core".into(),
            hit_points: 1400.0,
            at: [0.0, -217.0, 0.0],
            radius: 124.0,
            message: "@x".into(),
            direct_only: true,
            explosion: 0.0
        }]
    );
    assert_eq!(hive.modules.len(), 2, "the entry with neither slot nor at is dropped");
    assert_eq!(
        (hive.modules[0].at, hive.modules[0].facing, hive.modules[0].chance),
        (Some([1.0, 2.0, 3.0]), [0.0, 1.0, 0.0], 0.75)
    );
    assert_eq!((hive.modules[1].slot.as_str(), hive.modules[1].at, hive.modules[1].chance), ("4", None, 1.0));
    let f = &hive.minefields[0];
    assert_eq!((f.count, f.radius, f.rings.len(), f.chance), (4, 4000.0, 2, 0.55));
    // Absent keys: no hard points, the hull decides.
    let gun = rules.ship(rules.ship_id("gun").unwrap());
    assert!(gun.hard_points.is_empty() && gun.minefields.is_empty() && gun.destroyed_when == DestroyedWhen::Hull);
}

#[test]
fn a_bad_ship_status_region_is_reported_and_ignored() {
    let lookup = original_lookup();
    let src = "cockpits:\n  a: {image: images/a.png, ship_status: {craft_art: [1, 2, 0, 4]}}\n";
    let (rules, errors) = build(&[source(0, src)], &lookup);
    assert!(errors.iter().any(|e| e.contains("craft_art needs [x, y, w, h]")), "{errors:?}");
    assert_eq!(rules.cockpit("a").unwrap().ship_status, ShipStatusLook::default());
}

#[test]
fn builds_typed_definitions_with_inheritance() {
    let lookup = original_lookup();
    let (rules, errors) = build(&[source(0, BASE)], &lookup);
    assert!(errors.is_empty(), "{errors:?}");
    let i = rules.ship(rules.ship_id("INTERCEPTOR").unwrap());
    assert_eq!((i.hull, i.roll_rate, i.max_speed), (100.0, 200.0, 600.0), "from the original section");
    assert_eq!(rules.faction(i.faction).id, "xcom", "original Side key maps to faction");
    assert_eq!(i.beams.len(), 2);
    assert_eq!(i.missiles, vec![(MissileId(0), 5)]);
    assert!(i.playable);
    let laser = rules.beam(i.beams[0]);
    assert_eq!((laser.damage, laser.range, laser.color), (30.0, 4000.0, [1.0, 0.0, 0.0]), "original Range is km");
    let p = rules.ship(rules.ship_id("pirate").unwrap());
    assert_eq!((p.max_speed, p.hull, p.playable), (500.0, 100.0, false), "variant overrides and inherits");
    let base = rules.ship(rules.ship_id("base").unwrap());
    assert_eq!((base.kind, base.max_speed), (ShipKind::Station, 0.0));
    assert_eq!(rules.playable_ships(), vec![rules.ship_id("interceptor").unwrap()]);
    let a = rules.cockpit("A").unwrap();
    assert_eq!(a.instruments["radar"], [10.0, 20.0, 30.0, 40.0]);
    assert_eq!(
        a.wide,
        WideFill { blackout: true, color: [0.0; 3], from: 305.0, left: Some("images/l.png".into()), right: None }
    );
    // The ship status look: given keys replace the engine's, the rest keep its defaults.
    let d = ShipStatusLook::default();
    let look =
        ShipStatusLook { rings: [0.8, 0.6, 0.3], tilt: 6.8, arc: 166.0, craft_art: Some([1.0, 2.0, 3.0, 4.0]), ..d };
    assert_eq!(a.ship_status, look);
    // #147: the craft picture — a region of the art, or the class's own silhouette.
    assert_eq!(i.silhouette, Some(("images/top.png".to_string(), 0)));
    assert_eq!(p.silhouette, i.silhouette, "inherited");
    assert_eq!(rules.cockpit("vr").unwrap().ship_status, d, "no key: the engine's own look");
    assert_eq!((rules.flight.bolt_frame, rules.flight.bolt_carry), (BoltFrame::Ship, 0.2));
    let v = &rules.voices[0];
    assert_eq!((v.id.as_str(), v.clips("acknowledge"), v.clips("down")), ("radio", &[0u32, 1][..], &[2u32][..]));
    assert_eq!(rules.voice_clips[2], ("models/down.wav".to_string(), 0));
    // name and face are not lines; a clip finds its speaker.
    assert_eq!((v.name.as_deref(), v.face.as_deref(), v.lines.len()), (Some("Red Two"), Some("models/face.png"), 2));
    assert_eq!((rules.voice_of_clip(1), rules.voice_of_clip(99)), (Some(0), None));
    assert_eq!(rules.flight.lighting, Lighting { rim: 0.4, ..Lighting::default() }, "unset keys keep defaults");
    assert_eq!(
        (a.design, a.model.as_deref(), a.image.as_deref()),
        ([640.0, 480.0], None, Some("original:CockpitA.dll#12000"))
    );
    assert_eq!(rules.flight.afterburner_boost, 120.0);
    assert_eq!(rules.flight.afterburner_cost, 50.0, "default");
    assert_eq!((rules.flight.model, rules.flight.arena_radius), (FlightModel::Newtonian, 60_000.0), "defaults");
    let vr = rules.cockpit("vr").unwrap();
    assert_eq!(
        (vr.image.clone(), vr.model.as_deref(), vr.model_offset, vr.design),
        (None, Some("models/pit.obj"), [0.0, -0.5, 0.0], [1920.0, 1080.0])
    );
    assert_eq!(vr.anchors["mfd"].size, [0.2, 0.15]);
    assert_eq!(rules.sounds["lock"], ("original:target lock.wav".to_string(), 0));
    let (x, al) = (rules.faction_id("xcom").unwrap(), rules.faction_id("alien").unwrap());
    assert!(rules.hostile(x, al) && rules.hostile(al, x));
    assert!(!rules.hostile(x, rules.faction_id("neutral").unwrap()));
    assert_eq!(rules.missile(MissileId(0)).speed, 1000.0);
}

#[test]
fn later_packs_merge_delete_and_edit_lists() {
    let lookup = original_lookup();
    let patch = "ships:\n  interceptor: {max_speed: 900, systems+: [ecm], beams-: [laser]}\n  pirate: {delete: true}\n\
                     objects:\n  base: {model: models/mybase.obj}\n";
    let (rules, errors) = build(&[source(0, BASE), source(1, patch)], &lookup);
    assert!(errors.is_empty(), "{errors:?}");
    let i = rules.ship(rules.ship_id("interceptor").unwrap());
    assert_eq!(i.max_speed, 900.0);
    assert_eq!(i.hull, 100.0, "untouched keys keep the base value");
    assert!(i.beams.is_empty(), "beams- removed both lasers");
    assert!(i.systems.iter().any(|s| rules.system(*s).kind == SystemKind::Ecm), "systems+ on the default list");
    assert!(rules.ship_id("pirate").is_none(), "deleted");
    let base = rules.ship(rules.ship_id("base").unwrap());
    assert_eq!(
        (base.model.as_str(), base.model_pack),
        ("models/mybase.obj", 1),
        "paths resolve in the overriding pack"
    );
}

/// A heading whose lines are all commented out must not wipe what an earlier file says.
#[test]
fn an_empty_heading_in_a_later_file_changes_nothing() {
    let lookup = original_lookup();
    let patch = "ships:\n  interceptor:\nflight:\n";
    let plain = build(&[source(0, BASE)], &lookup);
    let patched = build(&[source(0, BASE), source(1, patch)], &lookup);
    assert_eq!(plain.1, patched.1);
    let speed = |r: &Ruleset| r.ship(r.ship_id("interceptor").unwrap()).max_speed;
    assert_eq!(speed(&plain.0), speed(&patched.0));
    assert_eq!(format!("{:?}", plain.0.flight), format!("{:?}", patched.0.flight));
}

/// An id may have a dot of its own.
#[test]
fn a_definition_with_a_dot_in_its_name_can_be_inherited() {
    let patch = "ships:\n  comet.mk2: {inherit: interceptor, max_speed: 77}\n  comet.mk3: {inherit: comet.mk2}\n";
    let (r, e) = build(&[source(0, BASE), source(1, patch)], &original_lookup());
    assert!(e.is_empty(), "{e:?}");
    assert_eq!(r.ship(r.ship_id("comet.mk3").unwrap()).max_speed, 77.0);
}

#[test]
fn difficulty_variants_and_per_level_values() {
    let lookup = original_lookup();
    let text = "campaign: {difficulty: [cadet, ranger, captain, ace], default_difficulty: ranger}\n\
                    factions: {a: {}}\n\
                    behaviours:\n  b:\n    states: {go: {do: attack}}\n    skill: {aim: 0.5}\n    variants:\n      ace: {skill: {aim: 0.9}}\n\
                    ships:\n  s: {model: m, faction: a, hit_points: {per_level: [80, 100, 120]}, behaviour: b}\n";
    let (r, e) = build(&[source(0, text)], &lookup);
    assert!(e.is_empty(), "{e:?}");
    assert_eq!((r.difficulty, r.difficulty_levels.len()), (1, 4), "default level");
    let s = r.ship(r.ship_id("s").unwrap());
    assert_eq!(s.hull, 100.0);
    assert_eq!(r.behaviour(s.behaviour.unwrap()).skill.aim, 0.5);
    let (r, e) = build_at(&[source(0, text)], &lookup, Some("ace"));
    assert!(e.is_empty(), "{e:?}");
    let s = r.ship(r.ship_id("s").unwrap());
    assert_eq!(s.hull, 120.0, "a short list repeats its last value");
    let b = r.behaviour(s.behaviour.unwrap());
    assert_eq!((b.skill.aim, b.states.len()), (0.9, 1), "the variant merges into the base");
    assert_eq!(r.behaviours.len(), 3, "b and the two built-in ones: the plain attack and the path");
    let (_, e) = build_at(&[source(0, text)], &lookup, Some("god"));
    assert!(e.iter().any(|x| x.contains("unknown difficulty 'god'")));
    let bad = "campaign: {difficulty: [a, b]}\nbehaviours:\n  x:\n    states: {s: {do: idle}}\n    variants: {zzz: {start: s}}\n";
    let (_, e) = build(&[source(0, bad)], &lookup);
    assert!(e.iter().any(|x| x.contains("unknown difficulty level 'zzz'")), "{e:?}");
}

#[test]
fn reports_every_error_and_keeps_going() {
    let lookup = original_lookup();
    let bad = "\
factions: {xcom: {}}
beams: {laser: {}}
ships:
  a: {model: m, faction: xcom, beams: [nope]}
  b: {model: m, faction: xcom, missiles: {ghost: 1}}
  c: {faction: nobody, model: m}
  d: {model: m, kind: submarine, faction: xcom}
  e: {faction: xcom}
  f: {inherit: g, model: m}
  g: {inherit: f}
  h: {inherit: 'original:GameSettings.ini/Nope'}
  i: {inherit: missing}
  j: {inherit: 'original:nofile'}
  k: {model: m, faction: xcom, max_sped: 3}
  ok: {model: m, faction: xcom, beams: [laser]}
cockpits: {z: {}}
flight: {model: warp}
";
    let (rules, errors) = build(&[source(0, bad)], &lookup);
    assert_eq!(rules.ships.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["k", "ok"], "{errors:#?}");
    let all = errors.join("\n");
    for needle in [
        "unknown beam 'nope'",
        "unknown missile 'ghost'",
        "unknown faction 'nobody'",
        "kind: 'submarine' is not one of",
        "ships.e: no model",
        "inherit chain too long",
        "original section GameSettings.ini/Nope not found",
        "inherits from unknown ships 'missing'",
        "original:<file>/<section>",
        "pack0.yaml:14: ships.k.max_sped: unknown key (did you mean 'max_speed'?)",
        "cockpits.z: a cockpit needs an image",
        "flight.model: 'warp' is not one of",
    ] {
        assert!(all.contains(needle), "missing '{needle}' in:\n{all}");
    }
}

#[test]
fn logistics_stand_ins_and_classes_are_checked() {
    let lookup = original_lookup();
    let text = "\
factions: {xcom: {}}
ships:
  rocket: {model: m, faction: xcom}
missions:
  open_space: {roles: {foes: {class: rocket}}, objectives: {win: destroyed_all(foes)}}
start: {date: 2084-03-01, money: 1000, map: m, bases: [{type: hq, system: a, name: Home}]}
maps: {m: {kind: fixed, systems: {a: {pos: [0, 0]}}}}
hulls: {rocket: {cost: 1}}
base_types: {hq: {cost: 1}}
resources: {iron: {name: Iron}}
facility_types: {mine: {role: mining, hub: no_such_hub}}
logistics: {survey_mission: open_space, survey_class: ghost, construction_strikes: {mission: nowhere}}
";
    let (_, errors) = build(&[source(0, text)], &lookup);
    let all = errors.join("\n");
    for needle in [
        "logistics.survey_mission: mission 'open_space' has no protected role",
        "logistics.construction_strikes.mission: unknown mission 'nowhere'",
        "facility_types.mine.hub: no ship or object class 'no_such_hub'",
        "logistics.survey_class: no ship or object class 'ghost'",
    ] {
        assert!(all.contains(needle), "missing '{needle}' in:\n{all}");
    }
}

#[test]
fn sound_cues_resolve_through_the_original_table() {
    let ini = Ini::parse("[S]\nCloak = \"SoundFX\\\\SpaceFlight\\\\cloak.wav\"\nBeam1 = LaserCannon.wav ;\n");
    let lookup =
        move |file: &str, section: &str| (file == "soundfx.ini").then(|| ini.section(section).cloned()).flatten();
    let text = "audio: {cue_table: original:soundfx.ini/S}\nsounds: {cloak: 'cue:Cloak', boom: 'cue:Nope'}\nbeams: {b: {sound: 'cue:beam1'}}\n";
    let (r, e) = build(&[source(0, text)], &lookup);
    assert_eq!(r.sounds["cloak"].0, "original:cloak.wav");
    assert_eq!(
        r.beams[0].sound.as_deref(),
        Some("original:LaserCannon.wav"),
        "cue names ignore case; comments dropped"
    );
    assert!(e.iter().any(|x| x.contains("unknown sound cue 'Nope'")), "{e:?}");
    assert_eq!(cue_file("\"a\\\\b\\\\c.wav\""), Some("original:c.wav".into()));
}

#[test]
fn spelling_of_original_keys() {
    assert_eq!(snake_case("HitPoints"), "hit_points");
    assert_eq!(snake_case("RateOfFire"), "rate_of_fire");
    assert_eq!(snake_case("MaxBeamWeapons"), "max_beam_weapons");
    assert_eq!(snake_case("speed"), "speed");
}

#[test]
fn the_single_screen_layout_has_its_own_key_and_the_old_one_still_works() {
    let map = "widgets: {map: [1, 2, 30, 40]}";
    let old = source(0, &format!("screens: {{starmap: {{{map}}}}}"));
    let new = source(0, &format!("testbed_layout: {{{map}}}"));
    for (src, warned) in [(old, true), (new, false)] {
        let resolved = {
            let (defs, _) = merge::merge_files(std::slice::from_ref(&src));
            defs.iter().any(|(s, i, _)| s == "screens" && i == "starmap")
        };
        assert!(resolved, "both are read as the layout");
        assert_eq!(!merge::old_ways(std::slice::from_ref(&src)).is_empty(), warned);
    }
}

#[test]
fn cockpit_art_and_dial_meanings_parse() {
    let src = "cockpits:\n  a:\n    image: images/a.png\n    hide: [power]\n    gauges: [beam_power, engine_power]\n    ship_status: {show: layers}\n    art:\n      gauges: {frames: {first: 'original:CockpitA.dll#12008', count: 3}}\n      speed: {frames: [images/l.png, images/r.png], number_at: [0.5, 0.7], size: [40, 40]}\n      screen: {image: images/grid.png, picture: true}\n      missile_warning: {frames: [images/w.png], rate: 1}\n      link: {frames: [images/1.png, images/2.png]}\n";
    let (rules, errors) = build(&[source(0, src)], &original_lookup());
    assert!(errors.is_empty(), "{errors:?}");
    let a = rules.cockpit("a").unwrap();
    let dials = a.art.gauges.as_ref().unwrap();
    assert_eq!(
        dials.frames,
        ["original:CockpitA.dll#12008", "original:CockpitA.dll#12009", "original:CockpitA.dll#12010"]
    );
    let speed = a.art.speed.as_ref().unwrap();
    assert_eq!((speed.frames.len(), speed.size, a.art.speed_number_at), (2, Some([40.0, 40.0]), Some([0.5, 0.7])));
    assert!(a.art.screen.as_ref().unwrap().picture && a.ship_status.layers);
    assert_eq!(a.hide, ["power"]);
    assert_eq!(a.art.missile_warning.as_ref().map(|p| p.rate), Some(1.0));
    assert_eq!(a.art.link.as_ref().map(|p| p.frames.len()), Some(2));
    assert!(a.art.ecm.is_none() && a.art.beam_charge.is_none());
    use GaugeValue::*;
    assert_eq!(a.gauges, [BeamPower, EnginePower, Shields, Hull], "unnamed dials keep the default meaning");
}

#[test]
fn the_rules_for_received_messages_parse() {
    let (rules, errors) = build(&[source(0, "flight: {model: newtonian}")], &original_lookup());
    assert!(errors.is_empty(), "{errors:?}");
    let d = &rules.flight.messages;
    assert_eq!(*d, MessageRules::default());
    assert_eq!((d.picture, d.text, d.rows, d.backlog), (5.0, 10.0, 2, 4));
    assert_eq!((d.log.rows, d.log.time), (10, 10.0));
    let src = "voices: {ada: {name: Ada}, control: {name: Control}}\nsounds: {lock: none, radio_static: s/burst.wav}\n\
               flight: {messages: {picture: 3s, rows: 0, backlog: 1, speaker: control, log: {rows: 6, place: [0.7, 0.1, 0.2], opacity: 80%}}}\n";
    let (rules, errors) = build(&[source(0, src)], &original_lookup());
    assert!(errors.is_empty(), "{errors:?}");
    let m = &rules.flight.messages;
    assert_eq!((m.picture, m.rows, m.backlog, m.speaker_set), (3.0, 1, 1, Some(1)), "at least one row");
    assert_eq!((m.log.rows, m.log.place, m.log.opacity, m.log.time), (6, [0.7, 0.1, 0.2], 0.8, 10.0));
    assert!(!rules.sounds.contains_key("lock"), "none: silent");
    assert_eq!(rules.sounds["radio_static"].0, "s/burst.wav");
    let (_, errors) = build(&[source(0, "flight: {messages: {speaker: nobody}}")], &original_lookup());
    assert!(errors.iter().any(|e| e.contains("flight.messages.speaker: no voice set 'nobody'")), "{errors:?}");
}

#[test]
fn struck_systems_put_instruments_out_of_order() {
    let src = "cockpits:\n  a:\n    image: images/a.png\n    art:\n      shields: {struck: {hull: {frames: [images/h1.png, images/h2.png]}}}\n      failing:\n        mfd: {frames: [images/n.png]}\n      smashed:\n        gauge1: {frames: [images/1.png, images/2.png], random: yes, at: [10, 20]}\nflight:\n  cockpit_faults:\n    rules:\n      - {on: engines, crosses: 25%, chance: 40%, one_of: {speed: 2, none: 1}, smash: yes}\n      - {on: any, one_of: {mfd: 1}}\n    mends: {speed: engines}\n";
    let (rules, errors) = build(&[source(0, src)], &original_lookup());
    assert!(errors.is_empty(), "{errors:?}");
    let art = &rules.cockpit("a").unwrap().art;
    assert!(art.shields.struck[4].is_some() && art.shields.struck[0].is_none());
    let dial = &art.smashed["gauge1"];
    assert_eq!((dial.random, dial.at, art.failing["mfd"].random), (true, Some([10.0, 20.0]), false));
    let f = &rules.flight.faults;
    assert_eq!((f.rules.len(), f.mends.len()), (2, 1));
    let r = &f.rules[0];
    assert_eq!((r.crosses, r.chance, r.smash, r.destroyed), (Some(0.25), 0.4, true, Some(false)));
    assert_eq!((f.rules[1].destroyed, f.rules[1].chance), (None, 1.0), "a blow has no system to ask about");
    // Mistakes are named, one by one.
    let bad = "flight:\n  cockpit_faults:\n    rules:\n      - {on: kitchen, one_of: {speed: 1}}\n      - {on: engines}\n    mends: {speed: soup}\n";
    let (_, errors) = build(&[source(0, bad)], &original_lookup());
    assert_eq!(errors.iter().filter(|e| e.contains("cockpit_faults")).count(), 3, "{errors:?}");
}

#[test]
fn a_cockpit_says_how_it_breaks_and_a_campaign_how_hits_feel() {
    let src = "cockpits:\n  a:\n    image: images/a.png\n    breaks: {mfd: [40%, 75%], gauge1: [30%]}\n    art:\n      static: {frames: [images/n.png]}\n      broken:\n        mfd: {frames: [images/1.png, images/2.png]}\nflight:\n  hit_feedback: {full: 60, time: 1s, shake: 2}\n";
    let (rules, errors) = build(&[source(0, src)], &original_lookup());
    assert!(errors.is_empty(), "{errors:?}");
    let a = rules.cockpit("a").unwrap();
    assert_eq!(a.breaks["mfd"], [0.75, 0.4], "the first step to come is the first in the list");
    assert_eq!(a.art.broken["mfd"].frames.len(), 2);
    assert!(a.art.noise.is_some());
    let h = rules.flight.hits;
    assert_eq!((h.full, h.time, h.shake, h.shielded), (60.0, 1.0, 2.0, 0.4), "what is left out has its default");
    // Without the rule nothing shows, and a list that is none is reported.
    let (rules, errors) =
        build(&[source(0, "cockpits:\n  a: {image: images/a.png, breaks: {mfd: half}}\n")], &original_lookup());
    assert_eq!(rules.flight.hits, HitRules::default());
    assert!(errors.iter().any(|e| e.contains("breaks.mfd")), "{errors:?}");
}
