//! # Headless content validation (`--check`)
//!
//! Loads everything a game session could need — without opening a window — and reports
//! every problem found. It serves two audiences:
//!
//! - **Modders** run `openinterceptor --check --mods <dir>` to find mistakes in a pack
//!   (unknown ids, missing models, bad textures) before playing.
//! - **The quality gate** (`scripts/check.sh`) runs it against the original-free
//!   `default` campaign always, and against the `interceptor` campaign when the original
//!   data is present. Each campaign is checked with its own active set of packs.
//!
//! The result is a [`Report`]: counts of what was checked plus a list of errors. The
//! binary prints it and exits non-zero if there are errors.

use crate::content::mission::MissionDef;
use crate::content::orders::{resolve, Ask};
use crate::content::rules::Ruleset;
use crate::content::Content;
use crate::sim::World;
use std::collections::HashSet;
use std::sync::Arc;

/// What a check run found.
#[derive(Debug, Default)]
pub struct Report {
    pub packs: usize,
    pub ships: usize,
    pub models: usize,
    pub textures: usize,
    pub images: usize,
    pub sounds: usize,
    pub scenarios: usize,
    /// Text strings (pack text files plus imported original text).
    pub texts: usize,
    /// Mission types.
    pub missions: usize,
    /// Original meshes/textures parsed in the exhaustive pass.
    pub original_resources: usize,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

impl Report {
    /// One-line summary.
    pub fn summary(&self) -> String {
        format!(
            "{} packs, {} ship classes, {} models, {} textures, {} images, {} sounds, {} scenarios, {} missions, {} texts, {} original resources; {} warnings, {} errors",
            self.packs,
            self.ships,
            self.models,
            self.textures,
            self.images,
            self.sounds,
            self.scenarios,
            self.missions,
            self.texts,
            self.original_resources,
            self.warnings.len(),
            self.errors.len()
        )
    }
}

/// Validates loaded content. Rules warnings from loading count as errors here: a
/// definition that failed to load is a bug in the pack.
pub fn run(content: &Content) -> Report {
    let mut r = Report {
        packs: content.packs.len(),
        texts: content.text.len(),
        missions: content.rules.missions.len(),
        warnings: content.warnings.iter().chain(&content.rules.old_ways).cloned().collect(),
        ..Default::default()
    };
    // Problems in the mod files (bad YAML, schema violations, unknown ids) are errors;
    // the remaining warnings (skipped packs) stay warnings.
    r.errors.extend(content.errors.iter().cloned());
    let rules = &content.rules;
    r.ships = rules.ships.len();
    let mut textures_seen = HashSet::new();
    let mut shapes = Vec::new();
    for class in &rules.ships {
        // Every ship's model, and every texture it uses.
        match content.load_model(&class.model, class.model_pack, class.model_scale) {
            Ok(model) => {
                r.models += 1;
                for lod in &model.lods {
                    for g in &lod.groups {
                        if let Some(t) = &g.texture {
                            if textures_seen.insert((t.clone(), class.model_pack)) {
                                match content.load_texture(t, class.model_pack) {
                                    Ok(_) => r.textures += 1,
                                    Err(e) => r.errors.push(format!("ship {}: texture {t}: {e}", class.id)),
                                }
                            }
                        }
                    }
                }
                shapes.push(crate::sim::collision::Shape::from_model(&model, false));
            }
            Err(e) => {
                r.errors.push(format!("ship {}: model {}: {e}", class.id, class.model));
                shapes.push(crate::sim::collision::Shape::sphere(10.0));
            }
        }
        if let Some(c) = &class.cockpit {
            if rules.cockpit(c).is_none() {
                r.errors.push(format!("ship {}: unknown cockpit '{c}'", class.id));
            }
        }
    }
    // 3D cockpits: the model and every texture it uses, `original:` references in its
    // materials included (a mod painting a 3D cockpit with the player's cockpit art).
    for c in &rules.cockpits {
        let Some(model) = &c.model else { continue };
        match content.load_model(model, c.image_pack, c.model_scale) {
            Ok(m) => {
                r.models += 1;
                // Faces reserved for instruments: a known name, and a UV map to place it by.
                for s in &m.instruments {
                    let first = s.triangles[0][0].1;
                    if !crate::hud::draw::INSTRUMENTS.contains(&s.name.as_str()) {
                        let known = crate::hud::draw::INSTRUMENTS.join(", ");
                        let wrong = format!("material instrument_{}: no such instrument", s.name);
                        r.errors.push(format!("cockpit {}: {wrong} ({known})", c.id));
                    } else if s.triangles.iter().flatten().all(|(_, uv)| uv.distance(first) < 1e-4) {
                        let name = &s.name;
                        r.errors
                            .push(format!("cockpit {}: material instrument_{name}: its faces have no UV map", c.id));
                    }
                }
                for g in m.lods.iter().flat_map(|l| l.groups.iter()) {
                    let Some(t) = &g.texture else { continue };
                    if textures_seen.insert((t.clone(), c.image_pack)) {
                        match content.load_texture(t, c.image_pack) {
                            Ok(_) => r.textures += 1,
                            Err(e) => r.errors.push(format!("cockpit {}: texture {t}: {e}", c.id)),
                        }
                    }
                }
            }
            Err(e) => r.errors.push(format!("cockpit {}: model {model}: {e}", c.id)),
        }
    }
    // Model sets: every swapped texture and state mesh loads; debris sets: every piece
    // and chunk loads.
    for set in &rules.model_sets {
        for (state, m) in &set.state_models {
            match content.load_model(m, set.pack, set.scale) {
                Ok(_) => r.models += 1,
                Err(e) => r.errors.push(format!("model set {}: state {state}: {m}: {e}", set.id)),
            }
        }
        let swapped = set.textures.iter().chain(set.damage.iter().flat_map(|d| d.swaps.iter()));
        for (_, t) in swapped.chain(set.states.iter().flat_map(|(_, s)| s.iter())) {
            if textures_seen.insert((t.clone(), set.pack)) {
                match content.load_texture(t, set.pack) {
                    Ok(_) => r.textures += 1,
                    Err(e) => r.errors.push(format!("model set {}: texture {t}: {e}", set.id)),
                }
            }
        }
    }
    // Terrains: detail textures load (and can be mipmapped: power-of-two sides), and
    // every scatter model loads with its textures.
    for t in &rules.terrains {
        for tex in t.detail.iter().chain(t.slope_detail.iter()) {
            match content.load_texture(tex, t.pack) {
                Ok(img) => {
                    r.textures += 1;
                    if !(img.width.is_power_of_two() && img.height.is_power_of_two()) {
                        r.warnings.push(format!(
                            "terrains.{}: detail {tex} is {}x{}; power-of-two sides let it fade smoothly into the distance",
                            t.id, img.width, img.height
                        ));
                    }
                }
                Err(e) => r.errors.push(format!("terrains.{}: detail {tex}: {e}", t.id)),
            }
        }
        for s in &t.scatter {
            match content.load_model(&s.model, t.pack, 1.0) {
                Ok(m) => {
                    r.models += 1;
                    for g in m.lods.iter().flat_map(|l| l.groups.iter()) {
                        let Some(tex) = &g.texture else { continue };
                        if textures_seen.insert((tex.clone(), t.pack)) {
                            match content.load_texture(tex, t.pack) {
                                Ok(_) => r.textures += 1,
                                Err(e) => {
                                    r.errors.push(format!("terrains.{}: scatter {}: texture {tex}: {e}", t.id, s.model))
                                }
                            }
                        }
                    }
                }
                Err(e) => r.errors.push(format!("terrains.{}: scatter {}: {e}", t.id, s.model)),
            }
        }
    }
    let mut pieces_seen = HashSet::new();
    for d in &rules.debris_sets {
        for piece in d.pieces.iter().chain(d.chunks.iter()) {
            if pieces_seen.insert((piece.clone(), d.pack)) {
                match content.load_model(piece, d.pack, 1.0) {
                    Ok(_) => r.models += 1,
                    Err(e) => r.errors.push(format!("debris {}: {piece}: {e}", d.id)),
                }
            }
        }
    }
    // Instrument pictures (`art:`).
    for c in &rules.cockpits {
        let a = &c.art;
        let sh = &a.shields;
        let pieces = [
            &a.radar_front,
            &a.radar_rear,
            &a.gauges,
            &a.speed,
            &sh.shields_fore,
            &sh.shields_aft,
            &sh.armor_fore,
            &sh.armor_aft,
            &sh.hull,
            &a.missile_warning,
            &a.ecm,
            &a.link,
            &a.beam_charge,
        ];
        let screen = a.screen.as_ref().and_then(|s| s.image.as_ref());
        for reference in pieces.into_iter().filter_map(Option::as_ref).chain(screen).flat_map(|p| &p.frames) {
            if let Err(e) = content.load_image(reference, c.image_pack, false) {
                r.errors.push(format!("cockpit {}: art: {e}", c.id));
            }
        }
    }
    for c in &rules.cockpits {
        if let Some(image) = &c.image {
            match content.load_image(image, c.image_pack, true) {
                Ok(_) => r.images += 1,
                Err(e) => r.errors.push(format!("cockpit {}: {e}", c.id)),
            }
        }
        if let Some(model) = &c.model {
            match content.load_model(model, c.image_pack, c.model_scale) {
                Ok(_) => r.models += 1,
                Err(e) => r.errors.push(format!("cockpit {} model: {e}", c.id)),
            }
        }
    }
    // Skins' sheet fonts must read as grid sheets, and every screen widget's `font:`
    // must name one of the campaign skin's fonts.
    for skin in &rules.skins {
        // The dialog style's fill, capsule sprites and frame pieces must load.
        for img in skin.dialog.as_ref().map(|d| d.images()).unwrap_or_default() {
            match content.load_image(&img, skin.pack, false) {
                Ok(_) => r.images += 1,
                Err(e) => r.errors.push(format!("skins.{}.dialog: {img}: {e}", skin.id)),
            }
        }
        for img in skin.text_button.iter().flat_map(|t| t.images.iter().flatten()) {
            match content.load_image(img, skin.pack, false) {
                Ok(_) => r.images += 1,
                Err(e) => r.errors.push(format!("skins.{}.text_button: {img}: {e}", skin.id)),
            }
        }
        let ui = &skin.sounds;
        for (k, snd) in [
            ("button", &ui.button),
            ("text_button", &ui.text_button),
            ("capsule", &ui.capsule),
            ("box_open", &ui.box_open),
            ("arrow", &ui.arrow),
        ] {
            if let Some(snd) = snd.as_deref().filter(|s| !rules.sounds.contains_key(*s)) {
                r.errors.push(format!("skins.{}.sounds.{k}: '{snd}' is not in sounds:", skin.id));
            }
        }
        for f in &skin.fonts {
            match crate::content::skin::load_sheet(content, f, skin.pack) {
                Ok(_) => r.images += 1,
                Err(e) => r.errors.push(format!("skins.{}.fonts.{}: {e}", skin.id, f.name)),
            }
        }
    }
    let skin_fonts: Vec<&str> =
        rules.skins.first().map(|s| s.fonts.iter().map(|f| f.name.as_str()).collect()).unwrap_or_default();
    for screen in &rules.screens {
        for w in &screen.items {
            // A sprite widget's first and last state must load (`original:sprite#N`).
            if let Some(sp) = &w.sprite {
                let last = format!("{sp}+{}", w.states.max(1) - 1);
                for img in [sp.as_str(), last.as_str()] {
                    if let Err(e) = content.load_image(img, screen.pack, false) {
                        r.errors.push(format!("screens.{}.widgets.{}: sprite {img}: {e}", screen.id, w.name));
                    }
                }
            }
            // A widget's sound must be a name of the rules' sounds: (or none).
            if let Some(snd) = w.sound.as_deref().filter(|s| *s != "none" && !rules.sounds.contains_key(*s)) {
                r.errors.push(format!("screens.{}.widgets.{}: sound '{snd}' is not in sounds:", screen.id, w.name));
            }
            // An animation's frames, and the briefing's badges, must load.
            let badges = w.muster.iter().flat_map(|m| m.badges.iter().map(|(_, img)| img));
            for img in w.frames.iter().chain(badges) {
                if let Err(e) = content.load_image(img, screen.pack, false) {
                    r.errors.push(format!("screens.{}.widgets.{}: frame {img}: {e}", screen.id, w.name));
                }
            }
            // A list's scroll-arrow images must load.
            for img in [&w.list.up, &w.list.down].into_iter().flatten().flat_map(|a| a.images.iter()) {
                if let Err(e) = content.load_image(img, screen.pack, false) {
                    r.errors.push(format!("screens.{}.widgets.{}: arrow image {img}: {e}", screen.id, w.name));
                }
            }
            let named = [w.font.as_deref(), w.list.title_font.as_deref(), w.list.detail_font.as_deref()];
            for f in named.into_iter().flatten().filter(|f| !skin_fonts.contains(f)) {
                r.errors.push(format!(
                    "screens.{}.widgets.{}: font '{f}' is not a font of the campaign's skin",
                    screen.id, w.name
                ));
            }
        }
    }
    // Beams' bolt textures must load and divide into their frames.
    for b in &rules.beams {
        if let Some(t) = &b.look.texture {
            match content.load_beam_texture(&t.reference, b.pack, t.frames) {
                Ok(_) => r.images += 1,
                Err(e) => r.errors.push(format!("beams.{}.look: {e}", b.id)),
            }
        }
    }
    let mut sounds: Vec<(String, usize)> = rules.sounds.values().cloned().collect();
    sounds.extend(rules.beams.iter().filter_map(|b| b.sound.clone().map(|s| (s, b.pack))));
    sounds.extend(rules.missiles.iter().filter_map(|m| m.sound.clone().map(|s| (s, m.pack))));
    // Radio voices and mission chatter, music segments and stingers, and the voice
    // sets' faces (pictures; a Smacker face is checked as an asset that exists).
    sounds.extend(rules.voice_clips.iter().cloned());
    for m in &rules.music {
        for (_, segs) in &m.states {
            sounds.extend(segs.iter().map(|s| (s.clone(), m.pack)));
        }
        sounds.extend(m.stingers.iter().map(|(_, s)| (s.clone(), m.pack)));
    }
    for v in &rules.voices {
        if let Some(face) = &v.face {
            let found = if face.to_ascii_lowercase().ends_with(".smk") {
                content.read_asset(face, v.pack).map(|_| ())
            } else {
                content.load_image(face, v.pack, false).map(|_| ())
            };
            if let Err(e) = found {
                r.errors.push(format!("voices.{}.face {face}: {e}", v.id));
            }
        }
    }
    sounds.sort();
    sounds.dedup();
    for (s, pack) in sounds {
        match content.load_sound(&s, pack) {
            Ok(_) => r.sounds += 1,
            Err(e) => r.errors.push(format!("sound {s}: {e}")),
        }
    }
    // Every scenario must spawn, with every playable ship when it lets the player choose.
    let rules_arc = Arc::new(rules.clone());
    let shapes = Arc::new(shapes);
    for s in &content.scenarios {
        let choices =
            if s.player_class.is_some() { vec![None] } else { rules.playable_ships().into_iter().map(Some).collect() };
        let mut ok = true;
        for choice in choices {
            if let Err(e) = World::from_scenario(s, rules_arc.clone(), shapes.clone(), choice) {
                r.errors.push(format!("scenario {}: {e}", s.id));
                ok = false;
                break;
            }
        }
        if ok {
            r.scenarios += 1;
        }
    }
    // Missions: the classes their hazards place must exist (scenarios are checked by
    // building them above, which places the hazards).
    for m in rules.missions.iter().flat_map(|m| m.choices()) {
        if let Some(e) = m.environment.as_ref().filter(|e| !rules.environments.iter().any(|x| &x.id == *e)) {
            r.errors.push(format!("mission {}: unknown environment '{e}'", m.id));
        }
        for c in m.hazards.classes() {
            if rules.ship_id(c).is_none() {
                r.errors.push(format!("mission {}: hazards: unknown class '{c}'", m.id));
            }
        }
        for e in unflyable_orders(rules, m) {
            let e = format!("mission {}: {e}", m.id);
            // (Each `random:` choice of a mission would say it again.)
            if !r.errors.contains(&e) {
                r.errors.push(e);
            }
        }
    }
    // Exhaustive pass over the original data: every mesh and texture must decode.
    // The exhaustive pass over the CD runs only for an active set that uses it.
    let uses_original = content.packs.iter().any(|p| p.requires_original);
    if let Some(o) = content.original.as_ref().filter(|_| uses_original) {
        for name in o.resource_names("XMSH") {
            let data = o.resource("XMSH", None, &name).unwrap_or_default();
            match crate::formats::xmsh::parse(data) {
                Ok(_) => r.original_resources += 1,
                Err(e) => r.errors.push(format!("original mesh {name}: {e}")),
            }
        }
        for name in o.resource_names("XTXR") {
            let data = o.resource("XTXR", None, &name).unwrap_or_default();
            match crate::formats::xtxr::parse(data) {
                Ok(_) => r.original_resources += 1,
                Err(e) => r.errors.push(format!("original texture {name}: {e}")),
            }
        }
    }
    r
}

/// The lines of the mission's `orders:` that no behaviour can fly for a class they are given
/// to. In a battle they would only show as a `MISSION ERROR` once their time came.
fn unflyable_orders(rules: &Ruleset, m: &MissionDef) -> Vec<String> {
    let mut out = Vec::new();
    let roles = m.roles.iter().map(|r| (r, &r.orders, &r.path));
    // A wave's own lines are flown by the role's classes.
    let waves = m.waves.iter().filter_map(|w| m.roles.get(w.role).map(|r| (r, &w.orders, &w.path)));
    for (role, lines, path) in roles.chain(waves) {
        for line in lines {
            let going = line.goal.is_some() || line.point.is_some() || path.is_some() || role.path.is_some();
            let ask = Ask { line: line.behaviour.as_deref(), group: role.behaviour.as_deref(), going };
            for class in role.classes.iter().filter_map(|c| rules.ship_id(c)) {
                if let Err(e) = resolve(rules, line.order, ask, rules.ship(class)) {
                    out.push(format!("roles.{}.orders: {e}", role.name));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentConfig;

    #[test]
    fn an_order_nobody_can_fly_is_reported_before_the_battle() {
        let rules = crate::sim::test_support::rules();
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
        let content =
            Content::load(&ContentConfig { pack_dirs: packs, no_original: true, ..Default::default() }).unwrap();
        let report = run(&content);
        assert!(report.errors.is_empty(), "{:#?}", report.errors);
        assert!(
            report.ships >= 12 && report.models >= 12 && report.textures >= 5 && report.scenarios >= 4,
            "{}",
            report.summary()
        );
        assert!(report.summary().contains("0 errors"));
        assert_eq!(content.campaign.as_deref(), Some("default"));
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
        let all = report.errors.join("\n");
        for needle in [
            "ships.y: no model",
            "bad/rules/r.yaml:5: ships.z.speeed: unknown key",
            "bad/scenarios/t.yaml:2: unbalanced",
            "model models/missing.obj",
            "debris",
            "unknown cockpit",
            "cockpit c",
            "s/none.wav",
            "s/boom.wav",
            "scenario s",
            "terrains.t: detail textures/none.png",
            "terrains.t: scatter models/nope.obj",
            "terrains.u: scatter[0]: max_slope 95",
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
}
