//! # Headless content validation (`--check`)
//!
//! Loads everything a game session could need — without opening a window — and reports
//! every problem found. It serves three audiences:
//!
//! - **Modders** run `openinterceptor --check --mods <dir>` to find mistakes in a pack
//!   (unknown ids, missing models, bad textures) before playing.
//! - **The mission editor** calls [`check_mission`] for its *Check* page.
//! - **The quality gate** (`scripts/check.sh`) runs it against the original-free
//!   `default` campaign always, and against the `interceptor` campaign when the original
//!   data is present. Each campaign is checked with its own active set of packs.
//!
//! The result is a [`Report`]: counts of what was checked plus a list of [`Finding`]s. The
//! binary prints it and exits non-zero if there are errors.
//!
//! The parts: this file loads every asset and runs the other checks; `finding` is the shape of
//! a result, `sources` says in which file and line a definition stands, `mission` checks one
//! battle, `offers` how a mission is offered, `campaign` what research and story can ever reach, and `refs` every name and file
//! the pack files mention.

mod campaign;
mod finding;
mod mission;
mod offers;
mod refs;
mod sources;
#[cfg(test)]
mod tests;

pub use finding::{kind_of, quote, Finding, Severity};
pub use mission::check_mission;
pub use sources::{SourceFile, Sources};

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
    /// Everything found, errors first.
    pub findings: Vec<Finding>,
}

impl Report {
    /// Adds an error about `place` (`ships.x`).
    fn error(&mut self, place: &str, message: impl Into<String>) {
        self.findings.push(Finding::error(place, message));
    }

    /// Adds an error about the thing `id` of a kind, whose id may hold dots (a sound's file
    /// name, a model set made for a ship).
    fn error_about(&mut self, kind: &str, id: &str, message: String) {
        let mut f = Finding::error("", message);
        (f.kind, f.id) = (kind.into(), id.into());
        self.findings.push(f);
    }

    /// Adds a warning about `place`.
    fn warning(&mut self, place: &str, message: impl Into<String>) {
        self.findings.push(Finding::warning(place, message));
    }

    /// The findings of one severity.
    pub fn of(&self, severity: Severity) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(move |f| f.severity == severity)
    }

    /// Whether there is any error: `--check` then fails.
    pub fn failed(&self) -> bool {
        self.of(Severity::Error).next().is_some()
    }

    /// The findings as text, one a line, under a line for each thing they are about.
    pub fn text(&self) -> String {
        let mut groups: Vec<((&str, &str), Vec<&Finding>)> = Vec::new();
        for f in &self.findings {
            let key = (f.kind.as_str(), f.id.as_str());
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, list)) => list.push(f),
                None => groups.push((key, vec![f])),
            }
        }
        let mut out = String::new();
        for ((kind, id), list) in groups {
            let title = format!("{kind} {id}");
            let title = if title.trim().is_empty() { "other" } else { title.trim() };
            out += &format!("{title}:\n");
            for f in list {
                out += &format!("  {}: {f}\n", f.severity.word());
            }
        }
        out
    }

    /// The report of the campaign `label` as a JSON object.
    pub fn json(&self, label: &str) -> String {
        let list: Vec<String> = self.findings.iter().map(Finding::json).collect();
        format!(
            "{{\"campaign\":{},\"errors\":{},\"warnings\":{},\"findings\":[{}]}}",
            quote(label),
            self.of(Severity::Error).count(),
            self.of(Severity::Warning).count(),
            list.join(",")
        )
    }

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
            self.of(Severity::Warning).count(),
            self.of(Severity::Error).count()
        )
    }
}

/// Validates loaded content. Rules warnings from loading count as errors here: a
/// definition that failed to load is a bug in the pack.
pub fn run(content: &Content) -> Report {
    run_with(content, false)
}

/// [`run`], and with `hints` also what is merely unused.
pub fn run_with(content: &Content, hints: bool) -> Report {
    let mut r = Report {
        packs: content.packs.len(),
        texts: content.text.len(),
        missions: content.rules.missions.len(),
        ..Default::default()
    };
    // Problems in the mod files (bad YAML, schema violations, unknown ids) are errors;
    // the remaining warnings (skipped packs) stay warnings.
    r.findings.extend(content.errors.iter().map(|e| Finding::read(Severity::Error, e)));
    // (`warnings` repeats every error.)
    let warnings = content.warnings.iter().filter(|w| !content.errors.contains(w)).chain(&content.rules.old_ways);
    r.findings.extend(warnings.map(|w| Finding::read(Severity::Warning, w)));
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
                                    Err(e) => r.error(&format!("ships.{}", class.id), format!("texture {t}: {e}")),
                                }
                            }
                        }
                    }
                }
                shapes.push(crate::sim::collision::Shape::from_model(&model, class.solid()));
            }
            Err(e) => {
                r.error(&format!("ships.{}", class.id), format!("model {}: {e}", class.model));
                shapes.push(crate::sim::collision::Shape::sphere(10.0));
            }
        }
        if let Some(c) = &class.cockpit {
            if rules.cockpit(c).is_none() {
                r.error(&format!("ships.{}", class.id), format!("unknown cockpit '{c}'"));
            }
        }
    }
    // 3D cockpits: the model and every texture it uses, `original:` references in its
    // materials included (a mod painting a 3D cockpit with the player's cockpit art).
    let cockpit_models = rules.cockpits.iter().flat_map(|c| {
        let over = c.overhead.as_ref().map(|o| &o.model);
        c.model.iter().chain(over).map(move |m| (c, m))
    });
    for (c, model) in cockpit_models {
        match content.load_model(model, c.image_pack, c.model_scale) {
            Ok(m) => {
                r.models += 1;
                // Faces reserved for instruments: a known name, and a UV map to place it by.
                for s in &m.instruments {
                    let first = s.triangles[0][0].1;
                    if !crate::hud::draw::INSTRUMENTS.contains(&s.name.as_str()) {
                        let known = crate::hud::draw::INSTRUMENTS.join(", ");
                        let wrong = format!("material instrument_{}: no such instrument", s.name);
                        r.error(&format!("cockpits.{}", c.id), format!("{wrong} ({known})"));
                    } else if s.triangles.iter().flatten().all(|(_, uv)| uv.distance(first) < 1e-4) {
                        let name = &s.name;
                        r.error(
                            &format!("cockpits.{}", c.id),
                            format!("material instrument_{name}: its faces have no UV map"),
                        );
                    }
                }
                for g in m.lods.iter().flat_map(|l| l.groups.iter()) {
                    let Some(t) = &g.texture else { continue };
                    if textures_seen.insert((t.clone(), c.image_pack)) {
                        match content.load_texture(t, c.image_pack) {
                            Ok(_) => r.textures += 1,
                            Err(e) => r.error(&format!("cockpits.{}", c.id), format!("texture {t}: {e}")),
                        }
                    }
                }
            }
            Err(e) => r.error(&format!("cockpits.{}", c.id), format!("model {model}: {e}")),
        }
    }
    // Model sets: every swapped texture and state mesh loads; debris sets: every piece
    // and chunk loads.
    for set in &rules.model_sets {
        for (state, m) in &set.state_models {
            match content.load_model(m, set.pack, set.scale) {
                Ok(_) => r.models += 1,
                Err(e) => r.error_about("model set", &set.id, format!("state {state}: {m}: {e}")),
            }
        }
        let swapped = set.textures.iter().chain(set.damage.iter().flat_map(|d| d.swaps.iter()));
        for (_, t) in swapped.chain(set.states.iter().flat_map(|(_, s)| s.iter())) {
            if textures_seen.insert((t.clone(), set.pack)) {
                match content.load_texture(t, set.pack) {
                    Ok(_) => r.textures += 1,
                    Err(e) => r.error_about("model set", &set.id, format!("texture {t}: {e}")),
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
                        r.warning(
                            &format!("terrains.{}", t.id),
                            format!(
                                "detail {tex} is {}x{}; power-of-two sides let it fade smoothly into the distance",
                                img.width, img.height
                            ),
                        );
                    }
                }
                Err(e) => r.error(&format!("terrains.{}", t.id), format!("detail {tex}: {e}")),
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
                                Err(e) => r.error(
                                    &format!("terrains.{}", t.id),
                                    format!("scatter {}: texture {tex}: {e}", s.model),
                                ),
                            }
                        }
                    }
                }
                Err(e) => r.error(&format!("terrains.{}", t.id), format!("scatter {}: {e}", s.model)),
            }
        }
    }
    let mut pieces_seen = HashSet::new();
    for d in &rules.debris_sets {
        for piece in d.pieces.iter().chain(d.chunks.iter()) {
            if pieces_seen.insert((piece.clone(), d.pack)) {
                match content.load_model(piece, d.pack, 1.0) {
                    Ok(_) => r.models += 1,
                    Err(e) => r.error_about("debris set", &d.id, format!("{piece}: {e}")),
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
                r.error(&format!("cockpits.{}", c.id), format!("art: {e}"));
            }
        }
    }
    for c in &rules.cockpits {
        if let Some(image) = &c.image {
            match content.load_image(image, c.image_pack, true) {
                Ok(_) => r.images += 1,
                Err(e) => r.error(&format!("cockpits.{}", c.id), e.to_string()),
            }
        }
        if let Some(model) = &c.model {
            match content.load_model(model, c.image_pack, c.model_scale) {
                Ok(_) => r.models += 1,
                Err(e) => r.error(&format!("cockpits.{}", c.id), format!("model: {e}")),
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
                Err(e) => r.error(&format!("skins.{}.dialog", skin.id), format!("{img}: {e}")),
            }
        }
        for img in skin.text_button.iter().flat_map(|t| t.images.iter().flatten()) {
            match content.load_image(img, skin.pack, false) {
                Ok(_) => r.images += 1,
                Err(e) => r.error(&format!("skins.{}.text_button", skin.id), format!("{img}: {e}")),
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
                r.error(&format!("skins.{}.sounds.{k}", skin.id), format!("'{snd}' is not in sounds:"));
            }
        }
        for f in &skin.fonts {
            match crate::content::skin::load_sheet(content, f, skin.pack) {
                Ok(_) => r.images += 1,
                Err(e) => r.error(&format!("skins.{}.fonts.{}", skin.id, f.name), e.to_string()),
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
                        r.error(&format!("screens.{}.widgets.{}", screen.id, w.name), format!("sprite {img}: {e}"));
                    }
                }
            }
            // A widget's sound must be a name of the rules' sounds: (or none).
            if let Some(snd) = w.sound.as_deref().filter(|s| *s != "none" && !rules.sounds.contains_key(*s)) {
                r.error(
                    &format!("screens.{}.widgets.{}", screen.id, w.name),
                    format!("sound '{snd}' is not in sounds:"),
                );
            }
            // An animation's frames, and the briefing's badges, must load.
            let badges = w.muster.iter().flat_map(|m| m.badges.iter().map(|(_, img)| img));
            for img in w.frames.iter().chain(badges) {
                if let Err(e) = content.load_image(img, screen.pack, false) {
                    r.error(&format!("screens.{}.widgets.{}", screen.id, w.name), format!("frame {img}: {e}"));
                }
            }
            // A list's scroll-arrow images must load.
            for img in [&w.list.up, &w.list.down].into_iter().flatten().flat_map(|a| a.images.iter()) {
                if let Err(e) = content.load_image(img, screen.pack, false) {
                    r.error(&format!("screens.{}.widgets.{}", screen.id, w.name), format!("arrow image {img}: {e}"));
                }
            }
            let named = [w.font.as_deref(), w.list.title_font.as_deref(), w.list.detail_font.as_deref()];
            for f in named.into_iter().flatten().filter(|f| !skin_fonts.contains(f)) {
                r.error(
                    &format!("screens.{}.widgets.{}", screen.id, w.name),
                    format!("font '{f}' is not a font of the campaign's skin"),
                );
            }
        }
    }
    // Beams' bolt textures must load and divide into their frames.
    for b in &rules.beams {
        if let Some(t) = &b.look.texture {
            match content.load_beam_texture(&t.reference, b.pack, t.frames) {
                Ok(_) => r.images += 1,
                Err(e) => r.error(&format!("beams.{}.look", b.id), e.to_string()),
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
                r.error(&format!("voices.{}.face", v.id), format!("{face}: {e}"));
            }
        }
    }
    sounds.sort();
    sounds.dedup();
    for (s, pack) in sounds {
        match content.load_sound(&s, pack) {
            Ok(_) => r.sounds += 1,
            Err(e) => r.error_about("sound", &s, e),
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
                r.error(&format!("scenarios.{}", s.id), e.to_string());
                ok = false;
                break;
            }
        }
        if ok {
            r.scenarios += 1;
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
                Err(e) => r.error(&format!("original mesh {name}"), e.to_string()),
            }
        }
        for name in o.resource_names("XTXR") {
            let data = o.resource("XTXR", None, &name).unwrap_or_default();
            match crate::formats::xtxr::parse(data) {
                Ok(_) => r.original_resources += 1,
                Err(e) => r.error(&format!("original texture {name}"), e.to_string()),
            }
        }
    }
    // Missions, what research and story can reach, and every name the files mention.
    let sources = Sources::read(content);
    let reach = campaign::Reach::of(&rules_arc);
    for m in &rules.missions {
        r.findings.extend(mission::findings(&rules_arc, &shapes, &reach, m));
    }
    r.findings.extend(reach.findings(rules));
    r.findings.extend(refs::sweep(content, &sources, &r.findings));
    if hints {
        r.findings.extend(refs::unused(content, &sources));
    }
    locate(&mut r.findings, &sources);
    // Errors first; a sort by a key keeps the order of those alike.
    let mut said: Vec<Finding> = Vec::with_capacity(r.findings.len());
    for f in r.findings.drain(..) {
        if !said.contains(&f) {
            said.push(f);
        }
    }
    said.sort_by_key(|f| f.severity);
    r.findings = said;
    r
}

/// Fills in the file and line of the findings that only name a definition.
fn locate(findings: &mut [Finding], sources: &Sources) {
    for f in findings.iter_mut().filter(|f| f.file.is_empty() && !f.kind.is_empty()) {
        let place = f.place();
        let section = place.split(['.', '[']).next().unwrap_or_default();
        // (A ship may be defined under `ships:` or `objects:`.)
        let other = if section == "ships" { "objects" } else { section };
        let found = [section, other].iter().find_map(|s| sources.find(s, &f.id, &f.path));
        if let Some((file, line)) = found {
            f.pack = file.split('/').next().unwrap_or_default().to_string();
            (f.file, f.line) = (file.to_string(), line);
        }
    }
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
