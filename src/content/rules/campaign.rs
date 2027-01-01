//! The strategy layer of a campaign and its cross-checks against what a battle is made
//! of: missions, classes, factions and screens it names must exist.

use super::*;
use crate::content::looks::ModelSet;
use crate::content::mission::MissionDef;
use crate::content::offers;
use crate::content::screens::ScreenLayout;
use crate::content::strategy::StrategyDef;

/// The battle definitions the strategy layer is built and checked against.
pub(super) struct Battle<'a> {
    pub(super) factions: &'a [Faction],
    pub(super) ships: &'a [ShipClass],
    pub(super) missions: &'a [MissionDef],
    pub(super) screens: &'a [ScreenLayout],
    pub(super) model_sets: &'a [ModelSet],
    pub(super) voices: &'a [VoiceSet],
    pub(super) beams: &'a [BeamClass],
    pub(super) missiles: &'a [MissileClass],
}

impl Battle<'_> {
    /// Whether a ship or object class has this id.
    fn has_class(&self, id: &str) -> bool {
        self.ships.iter().any(|x| x.id == id)
    }

    /// Whether a 3D view can show this: a ship or object class, or a model set.
    fn has_model(&self, id: &str) -> bool {
        self.has_class(id) || self.model_sets.iter().any(|x| x.id.eq_ignore_ascii_case(id))
    }

    /// Whether a mission has this id.
    fn has_mission(&self, id: &str) -> bool {
        self.missions.iter().any(|x| x.id == id)
    }
}

/// The strategy layer (Stage 4): `None` for a campaign without `start:`.
pub(super) fn strategy_layer(
    resolved: &Resolved,
    strategy_globals: &[(&str, Node)],
    battle: &Battle,
    difficulty_levels: &[String],
    scripts: &crate::script::stmt::Library,
    errors: &mut Vec<String>,
) -> Option<StrategyDef> {
    let Battle { factions, ships, missions, .. } = *battle;
    let defs: Vec<(&str, &str, &Node)> = resolved
        .all()
        .filter(|(s, _, _)| {
            crate::content::strategy::DEF_SECTIONS.contains(&s.as_str())
                || crate::content::logistics::DEF_SECTIONS.contains(&s.as_str())
                || crate::content::story::DEF_SECTIONS.contains(&s.as_str())
        })
        .map(|(s, id, e)| (s.as_str(), id.as_str(), &e.node))
        .collect();
    let lookup = |name: &str| strategy_globals.iter().find(|(s, _)| *s == name).map(|(_, n)| n.clone());
    let mut extra: Vec<String> = factions.iter().map(|f| f.id.clone()).collect();
    extra.extend(ships.iter().map(|s| s.id.clone()));
    extra.extend(missions.iter().map(|m| m.id.clone()));
    // Flags missions set (set_flag(x) outcomes, also inside their scripts) may be
    // tested by campaign conditions.
    for m in missions {
        for actions in m.outcomes.iter().map(|(_, a)| a).chain(m.tasks.iter().map(|t| &t.reward)) {
            extra.extend(actions.iter().filter(|a| a.name == "set_flag").filter_map(|a| a.args.first().cloned()));
            // The flags a lot may set.
            for c in actions.iter().filter(|a| a.name == "one_of").filter_map(|a| a.args.first()) {
                let inner = crate::script::action::choices(c).unwrap_or_default().into_iter().flat_map(|c| c.actions);
                extra.extend(inner.filter_map(|a| Some(a.strip_prefix("set_flag(")?.strip_suffix(')')?.to_string())));
            }
            for p in actions.iter().filter_map(|a| a.program.as_ref()) {
                extra.extend(p.action_words("set_flag"));
            }
        }
    }
    // The missions' own `offer:` blocks become raids, events and steps of arcs like any others.
    let nodes: Vec<(&str, &Node)> =
        resolved.all().filter(|(s, _, _)| s == "missions").map(|(_, id, e)| (id.as_str(), &e.node)).collect();
    let start = lookup("start");
    let map = start.as_ref().and_then(|n| Get(n).str("map"));
    let world = offers::World { defs: &defs, map, missions, ships, factions };
    let made = match start {
        Some(_) => offers::expand(&nodes, &world, errors),
        None => offers::Made::default(), // (no campaign to be offered in)
    };
    // (Last in the list, so that nothing else changes its place.)
    let mut defs = defs.clone();
    for d in defs.iter_mut().filter(|(s, _, _)| *s == "arcs") {
        if let Some((_, node)) = made.arcs.iter().find(|(id, _)| id == d.1) {
            d.2 = node;
        }
    }
    defs.extend(made.defs.iter().map(|(s, id, node)| (*s, id.as_str(), node)));
    let before = errors.len();
    let mut s = StrategyDef::build(&defs, &lookup, difficulty_levels, &extra, scripts, errors);
    if let Some(s) = &mut s {
        offers::settle(s, made.offers, errors, before);
        check_campaign(s, battle, errors);
    }
    s
}

/// Checks every name the strategy layer takes from the battle definitions.
fn check_campaign(s: &StrategyDef, battle: &Battle, errors: &mut Vec<String>) {
    let Battle { factions, missions, screens, .. } = *battle;
    for (_, label, open) in &s.clock.notice_links {
        if !screens.iter().any(|x| &x.id == open) {
            errors.push(format!("clock.notice_links: '{label}': no screen '{open}'"));
        }
    }
    // What a mission's outcome learns or launches is the campaign's.
    for m in missions {
        if let Some(t) = &m.flagship {
            if s.base_type(t).is_none_or(|t| s.base_types[t].capital.is_none()) {
                errors.push(format!("missions.{}.flagship: no capital ship '{t}' (base_types.<id>.capital)", m.id));
            }
            if m.stand_in_role().is_none() {
                errors.push(format!("missions.{}.flagship: the mission has no protected role (protect: true)", m.id));
            }
        }
        for a in m.outcomes.iter().flat_map(|(_, a)| a) {
            if let Some(e) = s.unknown_name(a) {
                errors.push(format!("missions.{}.outcomes: {e}", m.id));
            }
        }
        for task in &m.tasks {
            for e in task.reward.iter().filter_map(|a| s.unknown_name(a)) {
                errors.push(format!("missions.{}.{}.reward: {e}", m.id, task.id));
            }
        }
    }
    for e in &s.story.events {
        for a in e.actions.iter().chain(e.choices.iter().flat_map(|c| &c.actions)) {
            if let Some(m) = a.args.first().filter(|m| a.name == "assignment" && !battle.has_mission(m)) {
                errors.push(format!("events.{}: assignment: unknown mission '{m}'", e.id));
            }
            if let Some(what) = s.unknown_name(a).filter(|_| a.name == "deliver") {
                errors.push(format!("events.{}: {what}", e.id));
            }
        }
    }
    for r in &s.raids {
        if !battle.has_mission(&r.mission) {
            errors.push(format!("raids.{}: unknown mission '{}'", r.id, r.mission));
        }
        if let Some(e) = r.fires.as_ref().filter(|e| !s.story.events.iter().any(|x| x.id == **e)) {
            errors.push(format!("raids.{}.fires: unknown event '{e}'", r.id));
        }
        for (key, m) in [("siege", &r.siege), ("ambush", &r.ambush)] {
            if let Some(m) = m.as_ref().filter(|m| !battle.has_mission(m)) {
                errors.push(format!("raids.{}.{key}: unknown mission '{m}'", r.id));
            }
        }
        if let Some(m) = r.en_route.as_ref().filter(|m| !battle.has_mission(m)) {
            errors.push(format!("raids.{}.en_route: unknown mission '{m}'", r.id));
        }
        if !factions.iter().any(|f| f.id == r.faction) {
            errors.push(format!("raids.{}: unknown faction '{}'", r.id, r.faction));
        }
    }
    for (key, m) in s.hulks.iter().flat_map(|h| h.missions()).filter(|(_, m)| !battle.has_mission(m)) {
        errors.push(format!("hulks.{key}: unknown mission '{m}'"));
    }
    for (class, _) in s.hulks.iter().flat_map(|h| &h.classes).filter(|(c, _)| !battle.has_class(c)) {
        errors.push(format!("hulks.classes: no ship class '{class}'"));
    }
    for (key, m) in s.visitors.iter().flat_map(|v| v.missions()).filter(|(_, m)| !battle.has_mission(m)) {
        errors.push(format!("visitors.flights: {key}: unknown mission '{m}'"));
    }
    if let Some(l) = &s.logistics {
        if let Some(r) = l.response.as_ref().filter(|r| !s.raids.iter().any(|x| x.id == r.raid)) {
            errors.push(format!("logistics.response.raid: unknown raid '{}'", r.raid));
        }
        for (key, raid) in l.science.iter().flat_map(|x| x.raid_names()) {
            if !s.raids.iter().any(|r| r.id == raid) {
                errors.push(format!("{key}: unknown raid '{raid}'"));
            }
        }
        check_logistics(l, battle, errors);
    }
    check_relations(s, battle, errors);
    for r in s.colony_ships.iter().flat_map(|c| &c.raiders) {
        if !battle.has_mission(&r.mission) {
            errors.push(format!("colony_ships.raiders: unknown mission '{}'", r.mission));
        }
    }
    for t in &s.research {
        if let Some(c) = t.shows.as_ref().filter(|c| !battle.has_model(c)) {
            errors.push(format!("research.{}.shows: no ship or object class or model set '{c}'", t.id));
        }
    }
    for i in &s.items {
        if let Some(c) = i.shows.as_ref().filter(|c| !battle.has_model(c)) {
            errors.push(format!("items.{}.shows: no ship or object class or model set '{c}'", i.id));
        }
    }
    for e in &s.story.encyclopaedia {
        if let Some(c) = e.shows.as_ref().filter(|c| !battle.has_model(c)) {
            errors.push(format!("encyclopaedia.{}.shows: no ship or object class or model set '{c}'", e.id));
        }
        // (What is the campaign's own, `strategy::check` has looked at.)
        for thing in &e.about {
            let known = match thing.split_once('.') {
                Some(("ships", x)) => battle.has_class(x),
                Some(("beams", x)) => battle.beams.iter().any(|b| b.id == x),
                Some(("missiles", x)) => battle.missiles.iter().any(|m| m.id == x),
                _ => true,
            };
            if !known {
                errors.push(format!("encyclopaedia.{}.about: nothing is called '{thing}'", e.id));
            }
        }
    }
    for bt in &s.base_types {
        if let Some(cap) = &bt.capital {
            if !battle.has_class(&cap.class) {
                errors.push(format!("base_types.{}.capital.class: no ship class '{}'", bt.id, cap.class));
            }
            // The ship attacked takes the mission's protected role.
            if let Some(m) = &cap.mission {
                match missions.iter().find(|x| &x.id == m) {
                    None => errors.push(format!("base_types.{}.capital.mission: unknown mission '{m}'", bt.id)),
                    Some(x) if x.stand_in_role().is_none() => errors.push(format!(
                        "base_types.{}.capital.mission: mission '{m}' has no protected role (protect: true)",
                        bt.id
                    )),
                    Some(_) => {}
                }
            }
        }
        let Some(v) = &bt.view else { continue };
        for c in std::iter::once(&v.class).chain(v.modules.iter().chain(&v.fixed).map(|(_, c)| c)) {
            // `none`: a module inside the hull, with nothing to show or shoot at.
            if c != "none" && !battle.has_class(c) {
                errors.push(format!("base_types.{}.view: no ship or object class '{c}'", bt.id));
            }
        }
    }
    for h in &s.hulls {
        if !battle.has_class(&h.id) {
            errors.push(format!("hulls.{}: no ship class with this id", h.id));
        }
    }
}

/// What `relations:` names: factions, ship classes, missions and voices.
fn check_relations(s: &StrategyDef, battle: &Battle, errors: &mut Vec<String>) {
    let Some(r) = &s.story.relations else { return };
    let t = &r.ties;
    let named = (t.returns.iter().map(|x| ("returns", &x.faction)))
        .chain(t.raiding.iter().map(|x| ("raiding", &x.faction)))
        .chain(t.allies.iter().map(|x| ("allies", &x.faction)))
        .chain(t.invites.iter().map(|x| ("invites", &x.faction)));
    for (key, faction) in named {
        // (Without a standing none of it would ever do anything.)
        if !r.start.iter().any(|(f, _)| f == faction) {
            errors.push(format!("relations.{key}.{faction}: no such faction in relations.start"));
        }
    }
    for a in &t.allies {
        let at = format!("relations.allies.{}", a.faction);
        if !battle.has_class(&a.class) {
            errors.push(format!("{at}.class: no ship class '{}'", a.class));
        }
        if !battle.factions.iter().any(|f| f.id == a.against) {
            errors.push(format!("{at}.against: no faction '{}'", a.against));
        }
        if let Some(v) = a.speaker.as_ref().filter(|v| !battle.voices.iter().any(|x| x.id == **v)) {
            errors.push(format!("{at}.speaker: no voice set '{v}'"));
        }
    }
    for i in &t.invites {
        let at = format!("relations.invites.{}", i.faction);
        if s.logistics.as_ref().is_none_or(|l| l.corporations.is_empty()) {
            errors.push(format!("{at}: there are no corporations to raid"));
        }
        if let Some(m) = i.freighter.as_ref().filter(|m| !battle.has_mission(m)) {
            errors.push(format!("{at}.freighter: unknown mission '{m}'"));
        }
        for (ftype, class) in &i.sites {
            if !battle.has_class(class) {
                errors.push(format!("{at}.sites: no ship or object class '{class}'"));
            }
            if s.logistics.as_ref().is_some_and(|l| !l.facility_types.iter().any(|t| t.id == *ftype)) {
                errors.push(format!("{at}.sites: no facility type '{ftype}'"));
            }
        }
        let Some(m) = &i.site else { continue };
        match battle.missions.iter().find(|x| x.id == *m) {
            None => errors.push(format!("{at}.site: unknown mission '{m}'")),
            Some(x) if x.target_role().is_none() => {
                errors.push(format!("{at}.site: mission '{m}' has no role that is the site (priority: true)"))
            }
            Some(_) => {}
        }
    }
}

/// The missions and classes named by the logistics rules.
fn check_logistics(l: &crate::content::logistics::LogisticsDef, battle: &Battle, errors: &mut Vec<String>) {
    if let Some(m) = &l.ambush_mission {
        if !battle.has_mission(m) {
            errors.push(format!("logistics.ambush_mission: unknown mission '{m}'"));
        }
    }
    // Missions a campaign object stands in for need a protected role to put
    // it in (see `MissionDef::with_stand_in`).
    let stand_ins = [
        ("logistics.survey_mission", l.survey_mission.as_ref()),
        ("logistics.construction_strikes.mission", l.strikes.as_ref().and_then(|x| x.mission.as_ref())),
    ];
    for (key, m) in stand_ins {
        let Some(m) = m else { continue };
        match battle.missions.iter().find(|x| &x.id == m) {
            None => errors.push(format!("{key}: unknown mission '{m}'")),
            Some(x) if x.stand_in_role().is_none() => {
                errors.push(format!("{key}: mission '{m}' has no protected role (protect: true) to stand in for"))
            }
            Some(_) => {}
        }
    }
    let class_ok = |c: &str| battle.has_class(c);
    for ft in &l.facility_types {
        if let Some(h) = ft.hub.as_ref().filter(|h| !class_ok(h)) {
            errors.push(format!("facility_types.{}.hub: no ship or object class '{h}'", ft.id));
        }
    }
    if let Some(c) = l.survey_class.as_ref().filter(|c| !class_ok(c)) {
        errors.push(format!("logistics.survey_class: no ship or object class '{c}'"));
    }
}
