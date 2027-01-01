//! The definitions ship classes refer to, built before them: factions, weapons,
//! systems, behaviours and looks.

use super::*;
use crate::content::beam_look::BeamLook;

/// The `factions:` section.
pub(super) fn factions(resolved: &Resolved) -> Vec<Faction> {
    resolved
        .of("factions")
        .map(|(_, id, e)| {
            let g = Get(&e.node);
            Faction {
                name: g.str("name").unwrap_or(id).to_string(),
                called: g.str("called").map(str::to_string),
                color: rgb(g, "color", [0.8, 0.8, 0.8]),
                hostile: g.list("hostile").iter().map(|h| h.to_ascii_lowercase()).collect(),
                id: id.clone(),
            }
        })
        .collect()
}

/// The `beams:` section.
pub(super) fn beams(resolved: &Resolved, cues: &mut SoundCues) -> Vec<BeamClass> {
    resolved
        .of("beams")
        .map(|(_, id, e)| {
            let g = Get(&e.node);
            let color = rgb(g, "color", [1.0, 0.2, 0.2]);
            let speed = g.num("speed").unwrap_or(2000.0).max(1.0);
            BeamClass {
                name: g.str("name").unwrap_or(id).to_string(),
                damage: g.num("damage").unwrap_or(25.0),
                energy_cost: g.num("energy_cost").unwrap_or(10.0),
                rate_of_fire: g.num("rate_of_fire").unwrap_or(2.0).max(0.1),
                speed,
                range: g.qty("range", Unit::Distance).unwrap_or(3000.0),
                shield_factor: g.num("shield_factor").unwrap_or(1.0).max(0.01),
                hit_points: g.num("hit_points").unwrap_or(0.0).max(0.0),
                damage_mode: match g.str("effect") {
                    Some("systems") => DamageMode::Systems,
                    _ => DamageMode::Normal,
                },
                repair_slowdown: g.num("repair_slowdown").unwrap_or(1.0).max(1.0),
                knock: g.num("knock").unwrap_or(0.0).max(0.0),
                psi: g.node("psi").map(|n| PsiRule::parse(Get(n))),
                numbs: g.node("numbs").map(|n| Numbs::parse(Get(n))),
                ai_use: [GunUse::parse(g.str("ai_near")), GunUse::parse(g.str("ai_far"))],
                color,
                look: BeamLook::parse(g.node("look").map(Get), color, speed),
                sound: g.str("sound").map(|x| cues.sound_ref(x, &format!("beams.{id}.sound"))),
                pack: e.pack,
                id: id.clone(),
            }
        })
        .collect()
}

/// The `missiles:` section, with cluster submunitions linked.
pub(super) fn missiles(resolved: &Resolved, cues: &mut SoundCues, errors: &mut Vec<String>) -> Vec<MissileClass> {
    let mut missiles: Vec<MissileClass> =
        resolved.of("missiles").map(|(_, id, e)| missile_class(id, e, cues)).collect();
    link_clusters(resolved, &mut missiles, errors);
    missiles
}

/// One `missiles:` definition. `cluster` and `explosion` are filled in later.
fn missile_class(id: &str, e: &Entry, cues: &mut SoundCues) -> MissileClass {
    let g = Get(&e.node);
    MissileClass {
        name: g.str("name").unwrap_or(id).to_string(),
        speed: g.num("speed").unwrap_or(1000.0),
        duration: g.qty("duration", Unit::Time).unwrap_or(10.0),
        impact_damage: g.num("impact_damage").unwrap_or(300.0),
        proximity_damage: g.num("proximity_damage").unwrap_or(200.0),
        proximity_radius: g.qty("proximity_radius", Unit::Distance).unwrap_or(25.0),
        mass: g.num("mass").unwrap_or(0.0).max(0.0),
        lead_speed: g.num("lead_speed").unwrap_or(0.0).max(0.0),
        launcher_hit_points: g.num("launcher_hit_points").unwrap_or(0.0).max(0.0),
        fuse: g.qty("fuse", Unit::Time).unwrap_or(0.0).max(0.0),
        launcher_rate: g.num("launcher_rate").unwrap_or(0.0).max(0.0),
        original_flight: g.str("flight") == Some("original"),
        pass_fuse: g.qty("pass_fuse", Unit::Distance).unwrap_or(0.0).max(0.0),
        blast: g.node("blast").map(|n| {
            let b = Get(n);
            (
                b.qty("impact", Unit::Distance).unwrap_or(15.0).max(0.0),
                b.qty("radius", Unit::Distance).unwrap_or(200.0).max(0.0),
            )
        }),
        dud_on_expiry: g.bool("dud_on_expiry").unwrap_or(false),
        lose_lock_beyond: g.num("lose_lock_beyond").unwrap_or(0.0).clamp(0.0, 180.0),
        hit_points: g.num("hit_points").unwrap_or(10.0).clamp(10.0, 500.0),
        max_life: g.qty("max_life", Unit::Time).unwrap_or(0.0).max(0.0),
        images: g.node("images").map(|n| {
            let i = Get(n);
            (
                i.num("count").unwrap_or(2.0).max(0.0) as u32,
                i.qty("offset", Unit::Distance).unwrap_or(20.0),
                i.qty("after", Unit::Time).unwrap_or(1.0).max(0.0),
            )
        }),
        retarget_every: {
            // `[5s, 6s]`: each entry a time with its unit.
            let v: Vec<f32> = g.list("retarget_every").iter().filter_map(|t| quantity(t, Unit::Time).ok()).collect();
            (v.len() == 2).then(|| [v[0].max(0.1), v[1].max(v[0].max(0.1))])
        },
        intercept: ["ships", "escorts"].map(|k| {
            let n = g.node("intercept").and_then(|n| Get(n).num(k));
            n.map_or(0, |v| v.max(0.0) as usize)
        }),
        ends_battle_after: g.qty("ends_battle_after", Unit::Time).unwrap_or(0.0).max(0.0),
        warnings: g
            .node("warnings")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .filter_map(|item| {
                let w = Get(item);
                let (line, text) = (w.str("line").map(str::to_string), w.str("text").unwrap_or("").to_string());
                if line.is_none() && text.is_empty() {
                    return None;
                }
                Some((w.qty("at", Unit::Time)?.max(0.0), line, text))
            })
            .collect(),
        drag: g.num("drag").unwrap_or(0.0).max(0.0),
        knock: g.num("knock").unwrap_or(0.0).max(0.0),
        spin: g.num("spin").unwrap_or(0.0).max(0.0),
        side_thrust: g.node("side_thrust").map(|n| {
            let t = Get(n);
            (t.num("per_degree").unwrap_or(2.5).max(0.0), t.num("beyond").unwrap_or(10.0).clamp(0.0, 180.0))
        }),
        turn_rate: g.num("turn_rate").unwrap_or(90.0),
        lock_time: g.qty("lock_time", Unit::Time).unwrap_or(2.0),
        color: rgb(g, "color", [1.0, 0.8, 0.4]),
        sound: g.str("sound").map(|x| cues.sound_ref(x, &format!("missiles.{id}.sound"))),
        pack: e.pack,
        guidance: g.str("guidance").and_then(Guidance::parse).unwrap_or(Guidance::Homing),
        damage_mode: match g.str("damage") {
            Some("bypass_shields") => DamageMode::BypassShields,
            Some("enveloping") => DamageMode::Enveloping,
            Some("permeator") => DamageMode::Permeator,
            _ => DamageMode::Normal,
        },
        decoys: g.num("decoys").unwrap_or(2.0).max(0.0) as u32,
        cluster: None, // resolved below, once every missile is known
        split_range: g.node("cluster").and_then(|c| Get(c).qty("at", Unit::Distance)).unwrap_or(600.0),
        trigger_range: g.qty("trigger_range", Unit::Distance).unwrap_or(800.0),
        explosion: None, // resolved once effects are known
        id: id.to_string(),
    }
}

/// Cluster submunitions name other missiles.
fn link_clusters(resolved: &Resolved, missiles: &mut [MissileClass], errors: &mut Vec<String>) {
    for (_, id, e) in resolved.of("missiles") {
        let Some(c) = Get(&e.node).node("cluster").map(Get) else { continue };
        let Some(sub) = c.str("missile") else { continue };
        match missiles.iter().position(|m| m.id.eq_ignore_ascii_case(sub)) {
            Some(i) => {
                let me = missiles.iter_mut().find(|m| &m.id == id).expect("parsed above");
                me.cluster = Some((MissileId(i as u16), c.num("count").unwrap_or(6.0).max(1.0) as u32));
            }
            None => errors.push(format!("{}: missiles.{id}.cluster: unknown missile '{sub}'", e.origin)),
        }
    }
}

/// The systems: the built-in kinds with the packs' `systems:` over them.
pub(super) fn systems(resolved: &Resolved, errors: &mut Vec<String>) -> Vec<SystemDef> {
    // Systems: every built-in kind first, so `systems: {ecm: …}` overrides the default and
    // ships can name a kind without the pack defining it.
    let mut systems: Vec<SystemDef> = SystemKind::ALL.into_iter().map(SystemDef::builtin).collect();
    for (_, id, e) in resolved.of("systems") {
        match SystemDef::parse(id, Get(&e.node)) {
            Ok(d) => match systems.iter_mut().find(|x| x.id == d.id) {
                Some(slot) => *slot = d,
                None => systems.push(d),
            },
            Err(msg) => errors.push(format!("{}: systems.{id}: {msg}", e.origin)),
        }
    }
    systems
}

/// The `behaviours:` section, plus the engine's fallback.
pub(super) fn behaviours(
    resolved: &Resolved,
    difficulty_levels: &[String],
    scripts: &crate::script::stmt::Library,
    errors: &mut Vec<String>,
) -> Vec<BehaviourDef> {
    // Behaviours, with conditions checked against the object context and this
    // campaign's level names.
    let object_schema = crate::script::object::schema(difficulty_levels);
    let mut behaviours = Vec::new();
    for (_, id, e) in resolved.of("behaviours") {
        match BehaviourDef::parse(id, Get(&e.node), &object_schema, scripts) {
            Ok(b) => behaviours.push(b),
            Err(msg) => errors.push(format!("{}: behaviours.{id}: {msg}", e.origin)),
        }
    }
    // The engine's fallback behaviour for armed AI ships whose class names none.
    if !behaviours.iter().any(|b| b.id == "builtin_attack") {
        behaviours.push(BehaviourDef::builtin_attack(&object_schema));
    }
    // And the one that flies a mission's `path:` where the rules name none.
    if !behaviours.iter().any(|b| b.id == crate::content::orders::BUILTIN_PATH) {
        behaviours.push(BehaviourDef::builtin_path());
    }
    behaviours
}

/// The `effects:` section, plus the built-in explosion.
pub(super) fn effects(resolved: &Resolved) -> Vec<EffectDef> {
    let mut effects: Vec<EffectDef> =
        resolved.of("effects").map(|(_, id, e)| EffectDef::parse(id, Get(&e.node), e.pack)).collect();
    if !effects.iter().any(|x| x.id == "explosion") {
        effects.push(EffectDef::builtin("explosion"));
    }
    effects
}

/// Missiles name their detonation effect.
pub(super) fn link_explosions(
    resolved: &Resolved,
    effects: &[EffectDef],
    missiles: &mut [MissileClass],
    errors: &mut Vec<String>,
) {
    for (_, id, e) in resolved.of("missiles") {
        let Some(name) = Get(&e.node).str("explosion") else { continue };
        match effects.iter().position(|x| x.id.eq_ignore_ascii_case(name)) {
            Some(i) => {
                if let Some(m) = missiles.iter_mut().find(|m| &m.id == id) {
                    m.explosion = Some(EffectId(i as u16));
                }
            }
            None => errors.push(format!("{}: missiles.{id}.explosion: unknown effect '{name}'", e.origin)),
        }
    }
}

/// The `debris:` section.
pub(super) fn debris_sets(resolved: &Resolved) -> Vec<DebrisSet> {
    resolved.of("debris").map(|(_, id, e)| DebrisSet::parse(id, Get(&e.node), e.pack)).collect()
}

/// The `modelsets:` section.
pub(super) fn model_sets(
    resolved: &Resolved,
    debris_sets: &[DebrisSet],
    effects: &[EffectDef],
    errors: &mut Vec<String>,
) -> Vec<ModelSet> {
    let mut model_sets: Vec<ModelSet> = Vec::new();
    for (_, id, e) in resolved.of("modelsets") {
        match model_set(id, Get(&e.node), e.pack, debris_sets, effects) {
            Ok(m) => model_sets.push(m),
            Err(msg) => errors.push(format!("{}: modelsets.{id}: {msg}", e.origin)),
        }
    }
    model_sets
}

/// A model set's `lights:`.
fn lamps(g: Get) -> Result<Vec<crate::content::looks::Lamp>, String> {
    let list = g.node("lights").and_then(|n| n.as_seq()).unwrap_or(&[]);
    let one = |n| {
        let l = Get(n);
        let three = |key: &str| l.nums(key).and_then(|v| <[f32; 3]>::try_from(v).ok());
        Ok(crate::content::looks::Lamp {
            at: three("at").ok_or("lights: each needs at: [x, y, z]")?,
            size: l.num("size").unwrap_or(1.0).max(0.0),
            color: three("color").unwrap_or([1.0; 3]),
            pulse: l.qty("pulse", Unit::Time).unwrap_or(0.0).max(0.0),
        })
    };
    list.iter().map(one).collect()
}

/// Parses a `modelsets:` definition.
fn model_set(id: &str, g: Get, pack: usize, debris: &[DebrisSet], effects: &[EffectDef]) -> Result<ModelSet, String> {
    use crate::content::looks::{swaps, DamageLevel};
    let intact = g.str("intact").ok_or("a model set needs intact: <model>")?.to_string();
    let debris_sets = debris;
    let debris = match g.str("debris") {
        Some(d) => Some(
            debris
                .iter()
                .position(|x| x.id.eq_ignore_ascii_case(d))
                .map(|i| DebrisId(i as u16))
                .ok_or(format!("unknown debris set '{d}'"))?,
        ),
        None => None,
    };
    let destroyed_effect = match g.str("destroyed_effect") {
        Some(x) => Some(
            effects
                .iter()
                .position(|e| e.id.eq_ignore_ascii_case(x))
                .map(|i| EffectId(i as u16))
                .ok_or(format!("unknown effect '{x}'"))?,
        ),
        None => None,
    };
    let mut damage: Vec<DamageLevel> = g
        .node("damage")
        .and_then(|n| n.as_seq())
        .unwrap_or(&[])
        .iter()
        .map(|l| DamageLevel {
            below: Get(l).qty("below", Unit::Fraction).unwrap_or(0.5),
            swaps: swaps(Get(l), "textures"),
        })
        .collect();
    damage.sort_by(|a, b| b.below.total_cmp(&a.below));
    Ok(ModelSet {
        id: id.to_string(),
        intact,
        pack,
        scale: g.num("scale").unwrap_or(1.0),
        textures: swaps(g, "textures"),
        damage,
        states: g.map("states").iter().map(|(k, v)| (k.to_ascii_lowercase(), swaps(Get(v), "textures"))).collect(),
        state_debris: g
            .map("states")
            .iter()
            .filter_map(|(k, v)| {
                let id = Get(v).str("debris")?;
                let found = debris_sets.iter().position(|d| d.id.eq_ignore_ascii_case(id));
                found.map(|i| (k.to_ascii_lowercase(), DebrisId(i as u16)))
            })
            .collect(),
        state_models: g
            .map("states")
            .iter()
            .filter_map(|(k, v)| Some((k.to_ascii_lowercase(), Get(v).str("model")?.to_string())))
            .collect(),
        debris,
        destroyed_effect,
        lights: lamps(g)?,
    })
}
