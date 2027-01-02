//! What a battle is made of besides ship classes: missions and their voices, the
//! places they are flown in, and the campaign's skins, screens, music and formations.

use super::*;
use crate::content::environment::{EnvironmentDef, TerrainDef};
use crate::content::mission::MissionDef;
use crate::content::screens::ScreenLayout;

/// Missions: roles name classes, conditions use the battle context. Sorted by `order`, then id.
pub(super) fn missions(
    resolved: &Resolved,
    ships: &[ShipClass],
    difficulty_levels: &[String],
    scripts: &crate::script::stmt::Library,
    errors: &mut Vec<String>,
) -> Vec<MissionDef> {
    let class_ids: Vec<String> = ships.iter().map(|c| c.id.clone()).collect();
    let mut missions = Vec::new();
    for (_, id, e) in resolved.of("missions") {
        let forms = match choices(&e.node) {
            Ok(f) => f,
            Err(msg) => {
                errors.push(format!("{}: missions.{id}: {msg}", e.origin));
                continue;
            }
        };
        for (node, weight, what) in forms {
            match MissionDef::parse_with(id, Get(&node), e.pack, &class_ids, difficulty_levels, scripts) {
                // (All of them by the same id, one after the other, until `gather_choices`.)
                Ok(m) => missions.push(MissionDef { weight, ..m }),
                Err(msg) => errors.push(format!("{}: missions.{id}{what}: {msg}", e.origin)),
            }
        }
    }
    missions.sort_by(|a, b| a.order.cmp(&b.order).then(a.id.cmp(&b.id)));
    missions
}

/// A mission from its definition as written (inheritance already applied), at the difficulty
/// level `rules` were loaded at, with the first of its `random:` choices. For the mission
/// editor's map, which shows a mission that is not saved yet: `outcomes:` and the side
/// objectives, which place nothing and may call scripts, are left out.
pub fn mission_as_flown(rules: &Ruleset, id: &str, node: &Node, pack: usize) -> Result<MissionDef, String> {
    let mut node = node.clone();
    for key in ["outcomes", "secondary", "tertiary"] {
        merge::remove_key(&mut node, key);
    }
    let levels = &rules.difficulty_levels;
    let mut errors = Vec::new();
    merge::apply_variant(&mut node, levels.get(rules.difficulty).map(String::as_str), levels, &mut errors, id);
    merge::pick_levels(&mut node, rules.difficulty);
    let (first, ..) = choices(&node)?.into_iter().next().ok_or("the mission has no form")?;
    let classes: Vec<String> = rules.ships.iter().map(|c| c.id.clone()).collect();
    MissionDef::parse(id, Get(&first), pack, &classes, levels)
}

/// Every form a mission's `random:` gives it: `(definition, weight, which)`. Each group of
/// choices contributes one, merged over the mission in the order of the groups, so three groups
/// of four make 64 forms: the most there may be. All of them are read when the pack is loaded, so a
/// mistake in one shows at once and not on the day it is drawn.
fn choices(node: &Node) -> Result<Vec<(Node, f32, String)>, String> {
    let mut plain = node.clone();
    merge::remove_key(&mut plain, "random");
    let mut forms = vec![(plain, 1.0, String::new())];
    for (group, list) in Get(node).map("random") {
        let list = list.as_seq().filter(|l| !l.is_empty()).ok_or(format!("random.{group}: needs a list of choices"))?;
        if forms.len() * list.len() > 64 {
            return Err(format!("random.{group}: more than 64 combinations"));
        }
        let mut next = Vec::with_capacity(forms.len() * list.len());
        for (form, weight, what) in &forms {
            for (k, choice) in list.iter().enumerate() {
                let own = Get(choice).num("weight").unwrap_or(1.0).max(0.0);
                let mut over = choice.clone();
                merge::remove_key(&mut over, "weight");
                let mut form = form.clone();
                merge::merge_into(&mut form, &over);
                next.push((form, weight * own, format!("{what} (random.{group}[{k}])")));
            }
        }
        forms = next;
    }
    Ok(forms)
}

/// Folds the forms of each mission with `random:` into its first one. Called once every pass over
/// the missions (texts, voices) is done, so that none of those passes need know about them.
pub fn gather_choices(missions: &mut Vec<MissionDef>) {
    let mut out: Vec<MissionDef> = Vec::with_capacity(missions.len());
    for m in missions.drain(..) {
        match out.iter_mut().find(|x| x.id == m.id) {
            Some(first) => first.others.push(m),
            None => out.push(m),
        }
    }
    *missions = out;
}

/// The `voices:` sets. Each line's clips are appended to `voice_clips`.
pub(super) fn voice_sets(
    resolved: &Resolved,
    cues: &mut SoundCues,
    voice_clips: &mut Vec<(String, usize)>,
) -> Vec<VoiceSet> {
    let mut voices = Vec::new();
    for (_, id, e) in resolved.of("voices") {
        let g = Get(&e.node);
        let lines = e
            .node
            .as_map()
            .unwrap_or(&[])
            .iter()
            .filter(|(line, _)| !matches!(line.as_str(), "name" | "face" | "answers" | "color"))
            .map(|(line, v)| {
                let refs: Vec<String> = match (v.as_seq(), v.as_str()) {
                    (Some(s), _) => s.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                    (None, Some(one)) => vec![one.to_string()],
                    _ => Vec::new(),
                };
                let idx = refs
                    .into_iter()
                    .map(|r| {
                        // A clip may name a sound cue, like the `sounds:` section.
                        let r = cues.sound_ref(&r, &format!("voices.{id}.{line}"));
                        voice_clips.push((r, e.pack));
                        (voice_clips.len() - 1) as u32
                    })
                    .collect();
                (line.to_ascii_lowercase(), idx)
            })
            .collect();
        voices.push(VoiceSet {
            id: id.clone(),
            lines,
            name: g.str("name").map(str::to_string),
            face: g.str("face").map(str::to_string),
            color: g.nums("color").and_then(|c| <[f32; 3]>::try_from(c).ok()),
            answers: g.list("answers"),
            pack: e.pack,
        });
    }
    voices
}

/// Gives mission chatter its voice clips and speaker sets.
pub(super) fn link_chatter(
    missions: &mut [MissionDef],
    voices: &[VoiceSet],
    cues: &mut SoundCues,
    voice_clips: &mut Vec<(String, usize)>,
    errors: &mut Vec<String>,
) {
    for m in missions {
        for c in &mut m.chatter {
            if let Some(v) = &c.voice {
                voice_clips.push((cues.sound_ref(v, &format!("missions.{}.chatter", m.id)), m.pack));
                c.voice_clip = Some((voice_clips.len() - 1) as u32);
            }
            if let Some(s) = &c.speaker {
                match voices.iter().position(|v: &VoiceSet| &v.id == s) {
                    Some(k) => c.speaker_set = Some(k),
                    None => errors.push(format!("missions.{}.chatter: no voice set '{s}' (speaker)", m.id)),
                }
            }
        }
    }
}

/// Finds the voice set that speaks for the mission (`flight.messages.speaker`).
pub(super) fn link_speaker(messages: &mut MessageRules, voices: &[VoiceSet], errors: &mut Vec<String>) {
    let Some(id) = &messages.speaker else { return };
    messages.speaker_set = voices.iter().position(|v| &v.id == id);
    if messages.speaker_set.is_none() {
        errors.push(format!("flight.messages.speaker: no voice set '{id}'"));
    }
}

/// Every voice a ship class names must be a voice set.
pub(super) fn check_ship_voices(ships: &[ShipClass], voices: &[VoiceSet], errors: &mut Vec<String>) {
    for s in ships {
        for v in s.voices.iter().filter(|v| !voices.iter().any(|x: &VoiceSet| &x.id == *v)) {
            errors.push(format!("ships.{}: unknown voice '{v}'", s.id));
        }
    }
}

/// The `terrains:` section.
pub(super) fn terrains(resolved: &Resolved, errors: &mut Vec<String>) -> Vec<TerrainDef> {
    let mut terrains = Vec::new();
    for (_, id, e) in resolved.of("terrains") {
        match crate::content::environment::TerrainDef::parse(id, Get(&e.node), e.pack) {
            Ok(t) => terrains.push(t),
            Err(msg) => errors.push(format!("{}: terrains.{id}: {msg}", e.origin)),
        }
    }
    terrains
}

/// The environments, missiles, behaviours and factions missions name must exist.
pub(super) fn check_missions(
    missions: &[MissionDef],
    environments: &[EnvironmentDef],
    missiles: &[crate::content::rules::MissileClass],
    behaviours: &[crate::content::behaviour::BehaviourDef],
    factions: &[crate::content::rules::Faction],
    errors: &mut Vec<String>,
) {
    for m in missions {
        let known = |b: &str| behaviours.iter().any(|x| x.id.eq_ignore_ascii_case(b));
        if let Some(b) = m.boarding.as_ref().filter(|b| !known(&b.runs)) {
            errors.push(format!("missions.{}.boarding.runs: unknown behaviour '{}'", m.id, b.runs));
        }
        for (k, object) in m.objects.iter().enumerate() {
            if let Some(f) = &object.faction {
                if !factions.iter().any(|x| x.id.eq_ignore_ascii_case(f)) {
                    errors.push(format!("missions.{}.objects[{k}]: unknown faction '{f}'", m.id));
                }
            }
        }
        for r in &m.roles {
            if let Some(b) = r.change.as_ref().and_then(|c| c.behaviour.as_ref()).filter(|b| !known(b)) {
                errors.push(format!("missions.{}.roles.{}.change: unknown behaviour '{b}'", m.id, r.name));
            }
            if let Some((_, f)) =
                r.turns.as_ref().filter(|(_, f)| !factions.iter().any(|x| x.id.eq_ignore_ascii_case(f)))
            {
                errors.push(format!("missions.{}.roles.{}.turns: unknown faction '{f}'", m.id, r.name));
            }
        }
        let there = m.jump.as_ref().and_then(|j| j.environment.as_ref());
        for e in m.environment.iter().chain(there).filter(|e| !environments.iter().any(|x| &x.id == *e)) {
            errors.push(format!("missions.{}: unknown environment '{e}'", m.id));
        }
        let kept = m.jump.iter().flat_map(|j| &j.rearm_except);
        for x in kept.chain(m.needs.iter().map(|n| &n.0)).filter(|x| !missiles.iter().any(|c| &c.id == *x)) {
            errors.push(format!("missions.{}: unknown missile '{x}'", m.id));
        }
    }
}

/// The `environments:` section; each may name a terrain.
pub(super) fn environments(
    resolved: &Resolved,
    terrains: &[TerrainDef],
    errors: &mut Vec<String>,
) -> Vec<EnvironmentDef> {
    let mut environments = Vec::new();
    for (_, id, e) in resolved.of("environments") {
        match crate::content::environment::EnvironmentDef::parse(id, Get(&e.node)) {
            Ok(env) => {
                if let Some(t) = env.terrain.as_ref().filter(|t| !terrains.iter().any(|x: &TerrainDef| &x.id == *t)) {
                    errors.push(format!("{}: environments.{id}: unknown terrain '{t}'", e.origin));
                }
                environments.push(env)
            }
            Err(msg) => errors.push(format!("{}: environments.{id}: {msg}", e.origin)),
        }
    }
    environments
}

/// The `skins:` section, the campaign's own first.
pub(super) fn skins(
    resolved: &Resolved,
    campaign: Option<&Node>,
    errors: &mut Vec<String>,
) -> Vec<crate::content::skin::Skin> {
    let mut skins = Vec::new();
    for (_, id, e) in resolved.of("skins") {
        match crate::content::skin::Skin::parse(id, Get(&e.node), e.pack) {
            Ok(s) => skins.push(s),
            Err(msg) => errors.push(format!("{}: skins.{id}: {msg}", e.origin)),
        }
    }
    // The campaign's own skin goes first.
    if let Some(want) = campaign.and_then(|c| Get(c).str("skin")) {
        match skins.iter().position(|s: &crate::content::skin::Skin| s.id == want) {
            Some(k) => skins.swap(0, k),
            None => errors.push(format!("campaign.skin: unknown skin '{want}'")),
        }
    }
    skins
}

/// The built-in starmap with the packs' `screens:` over it.
pub(super) fn screens(resolved: &Resolved, errors: &mut Vec<String>) -> Vec<ScreenLayout> {
    let mut screens = vec![crate::content::screens::default_starmap()];
    for (_, id, e) in resolved.of("screens") {
        let (base, known): (_, &[&str]) = match id.as_str() {
            "starmap" => (crate::content::screens::default_starmap(), &crate::content::screens::STARMAP_WIDGETS),
            _ => (crate::content::screens::ScreenLayout::empty(id, e.pack), &[]),
        };
        match crate::content::screens::ScreenLayout::parse(id, Get(&e.node), base, known, e.pack) {
            Ok(l) => {
                screens.retain(|s| s.id != l.id);
                screens.push(l);
            }
            Err(msg) => errors.push(format!(
                "{}: {}: {msg}",
                e.origin,
                if id == "starmap" { "testbed_layout".into() } else { format!("screens.{id}") }
            )),
        }
    }
    screens
}

/// Checks that every screen named by a widget or by the campaign exists.
pub(super) fn check_screen_names(screens: &[ScreenLayout], campaign: Option<&Node>, errors: &mut Vec<String>) {
    // Every open(<screen>) names a screen of the set.
    for s in screens {
        for w in &s.items {
            if let Some(
                crate::content::screens::UiAction::Open(to)
                | crate::content::screens::UiAction::MenuOpen(to)
                | crate::content::screens::UiAction::Replace(to),
            ) = &w.action
            {
                if !screens.iter().any(|x| &x.id == to) {
                    errors.push(format!("screens.{}.widgets.{}: open({to}): no such screen", s.id, w.name));
                }
            }
        }
    }
    // So does every screen the campaign itself names.
    if let Some(c) = campaign.map(Get) {
        let menu = c.node("menu").map(Get);
        let named = [
            ("strategy_screen", c.str("strategy_screen")),
            ("briefing_screen", c.str("briefing_screen")),
            ("debriefing_screen", c.str("debriefing_screen")),
            ("save_screen", c.str("save_screen")),
            ("launch_screen", c.str("launch_screen")),
            ("menu.screen", menu.and_then(|m| m.str("screen"))),
            ("menu.options_screen", menu.and_then(|m| m.str("options_screen"))),
            ("menu.simulator_screen", menu.and_then(|m| m.str("simulator_screen"))),
            ("menu.load_screen", menu.and_then(|m| m.str("load_screen"))),
            ("credits.screen", c.node("credits").and_then(|n| Get(n).str("screen"))),
        ];
        let loading = crate::content::front::LoadingDef::parse(c.node("loading").map(Get));
        let loading = loading.screens.iter().map(|id| ("loading.screens", Some(id.as_str())));
        for (key, id) in named.into_iter().chain(loading) {
            if let Some(id) = id.filter(|id| !screens.iter().any(|s| s.id == *id)) {
                errors.push(format!("campaign.{key}: no screen '{id}'"));
            }
        }
    }
}

/// Checks that every ending's `screen:` exists.
pub(super) fn check_ending_screens(
    screens: &[ScreenLayout],
    endings: &[crate::content::story::Ending],
    errors: &mut Vec<String>,
) {
    for e in endings {
        if let Some(id) = e.screen.as_ref().filter(|id| !screens.iter().any(|s| s.id == **id)) {
            errors.push(format!("endings.{}: no screen '{id}'", e.id));
        }
    }
}

/// The `music:` section.
pub(super) fn music(resolved: &Resolved, errors: &mut Vec<String>) -> Vec<crate::content::music::MusicSet> {
    let mut music = Vec::new();
    for (_, id, e) in resolved.of("music") {
        match crate::content::music::MusicSet::parse(id, Get(&e.node), e.pack) {
            Ok(m) => music.push(m),
            Err(msg) => errors.push(format!("{}: music.{id}: {msg}", e.origin)),
        }
    }
    music
}

/// The `formations:` section.
pub(super) fn formations(
    resolved: &Resolved,
    errors: &mut Vec<String>,
) -> Vec<crate::content::formation::FormationDef> {
    let mut formations = Vec::new();
    for (_, id, e) in resolved.of("formations") {
        match crate::content::formation::FormationDef::parse(id, Get(&e.node)) {
            Ok(f) => formations.push(f),
            Err(msg) => errors.push(format!("{}: formations.{id}: {msg}", e.origin)),
        }
    }
    formations
}

/// Every formation named must exist (a campaign with none uses the built-in vee).
pub(super) fn check_formation_names(
    formations: &[crate::content::formation::FormationDef],
    flight_formation: &str,
    missions: &[MissionDef],
    errors: &mut Vec<String>,
) {
    let named = std::iter::once(("flight.formation".to_string(), flight_formation.to_string())).chain(
        missions.iter().flat_map(|m| {
            m.roles
                .iter()
                .filter_map(move |r| r.formation.clone().map(|f| (format!("missions.{}.roles.{}", m.id, r.name), f)))
        }),
    );
    for (at, f) in named {
        if !formations.is_empty() && !formations.iter().any(|x| x.id == f) {
            errors.push(format!("{at}: unknown formation '{f}'"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::story::Ending;

    #[test]
    fn an_ending_must_name_a_screen_there_is() {
        let screens = [crate::content::screens::default_starmap()];
        let ending = |screen: Option<&str>| Ending {
            id: "lost".into(),
            text: String::new(),
            victory: false,
            video: None,
            screen: screen.map(str::to_string),
        };
        let mut errors = Vec::new();
        check_ending_screens(&screens, &[ending(None), ending(Some("starmap"))], &mut errors);
        assert!(errors.is_empty());
        check_ending_screens(&screens, &[ending(Some("curtain"))], &mut errors);
        assert_eq!(errors, ["endings.lost: no screen 'curtain'"]);
    }
}
