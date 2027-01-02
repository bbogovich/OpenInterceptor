//! The `ships:` and `objects:` sections: ship classes, and the links between classes
//! (station modules and minefields), which can only be made once every class is known.

use super::*;

/// The look definitions a ship class refers to or creates (mutable: a class written
/// with the `model:`/`debris:` shorthand adds a model set of its own).
struct Looks<'a> {
    model_sets: &'a mut Vec<ModelSet>,
    debris_sets: &'a mut Vec<DebrisSet>,
    effects: &'a [EffectDef],
}

/// The definitions a ship class may refer to, bundled to keep the argument list short.
pub(super) struct ClassRefs<'a> {
    pub(super) factions: &'a [Faction],
    pub(super) beams: &'a [BeamClass],
    pub(super) missiles: &'a [MissileClass],
    pub(super) systems: &'a [SystemDef],
    pub(super) behaviours: &'a [BehaviourDef],
    /// Pack-wide defaults for classes that leave a power value out.
    pub(super) power: &'a PowerRules,
}

/// Parses every class of `ships:` and `objects:`.
pub(super) fn ship_classes(
    resolved: &Resolved,
    refs: &ClassRefs,
    damage: &DamageRules,
    model_sets: &mut Vec<ModelSet>,
    debris_sets: &mut Vec<DebrisSet>,
    effects: &[EffectDef],
    errors: &mut Vec<String>,
) -> Vec<ShipClass> {
    let mut ships = Vec::new();
    for section in ["ships", "objects"] {
        for (_, id, e) in resolved.of(section) {
            let looks = Looks { model_sets: &mut *model_sets, debris_sets: &mut *debris_sets, effects };
            match ship_class(id, Get(&e.node), section, refs, damage, e.pack, looks) {
                Ok(c) => ships.push(c),
                Err(msg) => errors.push(format!("{}: {section}.{id}: {msg}", e.origin)),
            }
        }
    }
    ships
}

/// Station modules name other classes.
pub(super) fn station_modules(resolved: &Resolved, ships: &mut [ShipClass], errors: &mut Vec<String>) {
    for section in ["ships", "objects"] {
        for (_, id, e) in resolved.of(section) {
            let Some(list) = Get(&e.node).node("modules").and_then(|n| n.as_seq()) else { continue };
            let Some(me) = ships.iter().position(|c: &ShipClass| c.id == *id) else { continue };
            let mut modules = Vec::new();
            for m in list {
                let g = Get(m);
                let Some(class) = g.str("class") else { continue };
                let at = g.nums("at").filter(|v| v.len() == 3).map(|v| [v[0], v[1], v[2]]);
                let slot = g.str("slot").map(str::to_ascii_lowercase);
                if slot.is_none() && at.is_none() {
                    errors.push(format!("{}: {section}.{id}.modules: '{class}' needs slot: or at:", e.origin));
                    continue;
                }
                match ships.iter().position(|c| c.id.eq_ignore_ascii_case(class)) {
                    Some(k) => modules.push(ModuleSlot {
                        slot: slot.unwrap_or_default(),
                        at,
                        facing: g
                            .nums("facing")
                            .filter(|v| v.len() == 3)
                            .map(|v| [v[0], v[1], v[2]])
                            .unwrap_or([0.0, 0.0, -1.0]),
                        class: ShipClassId(k as u16),
                        chance: g.qty("chance", Unit::Fraction).unwrap_or(1.0).clamp(0.0, 1.0),
                    }),
                    None => errors.push(format!("{}: {section}.{id}.modules: unknown class '{class}'", e.origin)),
                }
            }
            ships[me].modules = modules;
        }
    }
}

/// `better:` names the classes that come instead.
pub(super) fn better_craft(resolved: &Resolved, ships: &mut [ShipClass], errors: &mut Vec<String>) {
    for section in ["ships", "objects"] {
        for (_, id, e) in resolved.of(section) {
            let Some(list) = Get(&e.node).node("better").and_then(|n| n.as_seq()) else { continue };
            let Some(me) = ships.iter().position(|c: &ShipClass| c.id == *id) else { continue };
            let find = |n: &str| ships.iter().position(|c| c.id.eq_ignore_ascii_case(n)).map(|k| ShipClassId(k as u16));
            let mut better = Vec::new();
            for entry in list {
                match crate::content::escalation::Better::parse(Get(entry), find) {
                    Ok(b) => better.push(b),
                    Err(msg) => errors.push(format!("{}: {section}.{id}: {msg}", e.origin)),
                }
            }
            ships[me].better = better;
        }
    }
}

/// Minefields name mine classes.
pub(super) fn minefields(resolved: &Resolved, ships: &mut [ShipClass], errors: &mut Vec<String>) {
    for section in ["ships", "objects"] {
        for (_, id, e) in resolved.of(section) {
            let Some(list) = Get(&e.node).node("minefields").and_then(|n| n.as_seq()) else { continue };
            let Some(me) = ships.iter().position(|c: &ShipClass| c.id == *id) else { continue };
            let mut fields = Vec::new();
            for m in list {
                let g = Get(m);
                let Some(mine) = g.str("mine") else { continue };
                let Some(k) = ships.iter().position(|c| c.id.eq_ignore_ascii_case(mine)) else {
                    errors.push(format!("{}: {section}.{id}.minefields: unknown class '{mine}'", e.origin));
                    continue;
                };
                let rings = mine_rings(g);
                fields.push(Minefield {
                    mine: ShipClassId(k as u16),
                    count: g.num("count").unwrap_or(0.0).max(0.0) as u32,
                    radius: g.qty("radius", Unit::Distance).unwrap_or(1000.0).max(0.0),
                    center: g.nums("center").filter(|v| v.len() == 3).map(|v| [v[0], v[1], v[2]]).unwrap_or([0.0; 3]),
                    rings,
                    chance: g.qty("chance", Unit::Fraction).unwrap_or(1.0).clamp(0.0, 1.0),
                });
            }
            ships[me].minefields = fields;
        }
    }
}

/// A minefield's `rings:` (three numbers each); one ring of zeros when it has none.
fn mine_rings(g: Get) -> Vec<[f32; 3]> {
    g.node("rings")
        .and_then(|n| n.as_seq())
        .map(|items| {
            items
                .iter()
                .filter_map(|r| {
                    let v: Vec<f32> = r.as_seq()?.iter().filter_map(|x| x.as_str()?.parse().ok()).collect();
                    (v.len() == 3).then(|| [v[0], v[1], v[2]])
                })
                .collect()
        })
        .unwrap_or_else(|| vec![[0.0; 3]])
}

/// The systems a class has when its definition has no `systems` list: what any craft of
/// its kind obviously contains.
fn default_systems(kind: ShipKind, shields: bool) -> Vec<SystemKind> {
    let mut v = Vec::new();
    if !kind.is_static() {
        v.extend([SystemKind::Engines, SystemKind::Manoeuvring]);
    }
    v.push(SystemKind::Sensors);
    if shields {
        v.push(SystemKind::Shields);
    }
    if matches!(kind, ShipKind::Fighter | ShipKind::Freighter | ShipKind::Capital) {
        v.push(SystemKind::Hyperdrive);
    }
    v
}

/// Resolves the class's systems: `systems` (or the default list), then any remaining
/// `systems+` / `systems-` edits, then `vct: true`.
fn class_systems(g: Get, kind: ShipKind, shields: bool, vct: bool, all: &[SystemDef]) -> Result<Vec<SystemId>, String> {
    let find = |name: &str| {
        all.iter()
            .position(|d| d.id.eq_ignore_ascii_case(name))
            .map(|i| SystemId(i as u16))
            .ok_or(format!("unknown system '{name}'"))
    };
    let mut ids: Vec<SystemId> = match g.node("systems") {
        Some(_) => g.list("systems").iter().map(|n| find(n)).collect::<Result<_, _>>()?,
        None => default_systems(kind, shields).into_iter().map(|k| find(k.key())).collect::<Result<_, _>>()?,
    };
    for n in g.list("systems+") {
        ids.push(find(&n)?);
    }
    for n in g.list("systems-") {
        let id = find(&n)?;
        ids.retain(|x| *x != id);
    }
    // `vct: true` fits vector-control thrusters if none are listed.
    if vct && !ids.iter().any(|i| all[i.0 as usize].kind == SystemKind::Vct) {
        ids.push(find("vct")?);
    }
    Ok(ids)
}

/// Parses one class. `section` is `ships` or `objects`, which sets the default kind.
fn ship_class(
    id: &str,
    g: Get,
    section: &str,
    refs: &ClassRefs,
    damage: &DamageRules,
    pack: usize,
    looks: Looks,
) -> Result<ShipClass, String> {
    let ClassRefs { factions, beams, missiles, systems, behaviours, power } = *refs;
    let default_kind = if section == "objects" { ShipKind::Station } else { ShipKind::Fighter };
    let kind = match g.str("kind") {
        Some(k) => ShipKind::parse(k).ok_or(format!("unknown kind '{k}'"))?,
        None => default_kind,
    };
    let (behaviour, personalities) = class_behaviours(g, behaviours)?;
    let faction_name = g.str("faction").unwrap_or("neutral");
    let faction = factions
        .iter()
        .position(|f| f.id.eq_ignore_ascii_case(faction_name))
        .ok_or(format!("unknown faction '{faction_name}'"))?;
    let model_set = class_model_set(id, g, section, pack, &mut *looks.model_sets, looks.debris_sets)?;
    let set = &looks.model_sets[model_set.0 as usize];
    let _ = looks.effects;
    let (model, model_pack, model_scale) = (set.intact.clone(), set.pack, set.scale);
    let beam_ids = beam_list(g, beams)?;
    let missile_ids = missile_list(g, missiles)?;
    let is_static = kind.is_static();
    // A station pool with no modules to power it (the original's outposts and ore plants)
    // takes its maximum from its hit-point chart's `SD` (verified, notes/re/unknowns-2026-11.md
    // §8): the `*HP` charts give HP1 as the hull and SD as the shields.
    let self_powered_pool = g.node("shield_pool").is_some() && g.node("modules").is_none();
    let shields = g.num("shields").or_else(|| g.num("sd").filter(|_| self_powered_pool)).unwrap_or(0.0);
    let system_ids = class_systems(g, kind, shields > 0.0, g.bool("vct").unwrap_or(false), systems)?;
    let vct = system_ids.iter().any(|i| systems[i.0 as usize].kind == SystemKind::Vct);
    let fits = g
        .node("fits")
        .and_then(|n| n.as_seq())
        .unwrap_or(&[])
        .iter()
        .enumerate()
        .map(|(k, n)| fit_layer(Get(n), beams, missiles, systems, &system_ids).map_err(|e| format!("fits[{k}]: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ShipClass {
        id: id.to_string(),
        name: g.str("name").unwrap_or(id).to_string(),
        description: g.str("description").unwrap_or("").trim().to_string(),
        kind,
        faction: FactionId(faction as u16),
        model,
        model_pack,
        model_scale,
        model_set,
        playable: g.bool("playable").unwrap_or(false),
        cockpit: g.str("cockpit").map(str::to_string),
        silhouette: g.str("silhouette").map(|s| (s.to_string(), pack)),
        crew_label: g.str("crew_label").map(str::to_string),
        voices: g.str("voice").map(|v| vec![v.to_string()]).unwrap_or_else(|| g.list("voice")),
        // A station inheriting the original's hit-point chart (`*HP` sections: HP1–HP4)
        // has no HitPoints key: its hull is the chart's HP1. The original reads only HP1
        // (`0x41f9fe`); HP2–HP4 and SD are loaded and never used (flight README §8.1,
        // verified; RQ-C-01).
        hull: g.num("hit_points").or_else(|| g.num("hp1")).filter(|h| *h > 0.0).unwrap_or(100.0),
        armor: g.num("armor").unwrap_or(0.0),
        shields,
        shield_recharge: g.num("shield_recharge").unwrap_or(5.0),
        shield_delay: g.qty("shield_delay", Unit::Time).unwrap_or(0.0).max(0.0),
        max_speed: if is_static { 0.0 } else { g.num("max_speed").unwrap_or(400.0) },
        acceleration: g.num("acceleration").unwrap_or(150.0),
        roll_rate: g.num("roll_rate").unwrap_or(120.0),
        pitch_rate: g.num("pitch_rate").unwrap_or(70.0),
        yaw_rate: g.num("yaw_rate").unwrap_or(70.0),
        angular_damp: g.num("angular_damp").unwrap_or(3.0),
        lock_speed: g.num("lock_speed").unwrap_or(1000.0),
        vct,
        atmosphere_max_speed: g
            .num("atmosphere_max_speed")
            .unwrap_or(0.6 * g.num("max_speed").unwrap_or(400.0))
            .max(1.0),
        lift: g.num("lift").unwrap_or(if kind == ShipKind::Fighter { 120.0 } else { 0.0 }).max(0.0),
        hover: g.bool("hover").unwrap_or(false),
        atmospheric: g.bool("atmospheric").unwrap_or(true),
        energy: g.num("energy").unwrap_or(power.energy),
        energy_recharge: g.num("energy_recharge").unwrap_or(power.energy_recharge),
        mass: g.num("mass").unwrap_or(10_000.0).max(1.0),
        missiles_kill: g.bool("missiles_kill").unwrap_or(false),
        steady: g.bool("steady").unwrap_or(false),
        crewed: g.bool("crewed").unwrap_or(kind.crewed_by_default()),
        thrust: g.num("thrust").unwrap_or(0.0).max(0.0),
        ai_speed: match g.node("ai_speed") {
            None => None,
            Some(n) => Some(AiSpeed::parse(n).map_err(|e| format!("ai_speed: {e}"))?),
        },
        shield_scale: g.node("protection_scale").and_then(|n| Get(n).num("shields")).unwrap_or(1.0).max(0.0),
        armor_scale: g.node("protection_scale").and_then(|n| Get(n).num("armor")).unwrap_or(1.0).max(0.0),
        ai_turn: g.node("ai_turn").map(|n| {
            let t = Get(n);
            // Radians per second, as the original's table holds them.
            let r = |k: &str| t.num(k).unwrap_or(0.0).max(0.0);
            [r("pitch"), r("yaw"), r("roll")]
        }),
        beams: beam_ids,
        missiles: missile_ids,
        systems: system_ids,
        behaviour,
        personalities,
        // (Hidden guns fire all round.)
        turret_arc: match g.bool("hidden_guns") {
            Some(true) => 180.0,
            _ => g.qty("turret_arc", Unit::Angle).unwrap_or(0.0).clamp(0.0, 180.0),
        },
        glide: g.bool("glide").unwrap_or(false),
        hidden_guns: g.bool("hidden_guns").unwrap_or(false),
        self_destruct: g.bool("self_destruct").unwrap_or(false),
        self_destruct_after: g.num("self_destruct_after").map_or(0, |n| n.max(0.0) as u32),
        free_jump: g.bool("free_jump").unwrap_or(false),
        superweapon: match g.node("superweapon") {
            None => None,
            Some(n) => Some(crate::content::superweapon::Superweapon::parse(Get(n))?),
        },
        portal: match g.node("portal") {
            None => None,
            Some(n) => Some(crate::content::portal::Portal::parse(Get(n))?),
        },
        aim_ring: g.qty("aim_ring", Unit::Distance).unwrap_or(0.0).max(0.0) * model_scale,
        modules: Vec::new(), // resolved once every class is known
        hard_points: hard_points(g),
        destroyed_when: match g.str("destroyed_when") {
            None | Some("hull") => DestroyedWhen::Hull,
            Some("hard_points") => DestroyedWhen::HardPoints,
            Some("either") => DestroyedWhen::Either,
            Some(other) => return Err(format!("destroyed_when: '{other}' is not hull, hard_points or either")),
        },
        minefields: Vec::new(), // resolved once every class is known
        better: Vec::new(),     // likewise
        // A capacity makes the module a generator without also writing `shield_generator`.
        shield_generator: g.bool("shield_generator").unwrap_or(false) || g.num("shield_capacity").unwrap_or(0.0) > 0.0,
        shield_capacity: g.num("shield_capacity").unwrap_or(0.0).max(0.0),
        shield_pool: match g.node("shield_pool") {
            None => None,
            Some(n) => Some(ShieldPool::parse(Get(n))?),
        },
        shielded_by_hub: g.bool("shielded_by_hub").unwrap_or(false),
        damage_model: match g.str("damage_model") {
            None | Some("ship") => DamageModel::Ship,
            Some("station") => DamageModel::Station,
            Some(other) => return Err(format!("damage_model: '{other}' is not ship or station")),
        },
        point_defence: g.node("point_defence").map(|n| PointDefence::parse(Get(n))),
        probe: g.node("probe").map(|n| {
            let p = Get(n);
            ProbeDef {
                sensors: p.qty("sensors", Unit::Distance).unwrap_or(0.0).max(0.0),
                jamming: p.qty("jamming", Unit::Distance).unwrap_or(0.0).max(0.0),
            }
        }),
        repair_rate: g.num("repair_rate").unwrap_or(damage.repair_rate).max(0.0),
        capturable: g
            .bool("capturable")
            .unwrap_or(matches!(kind, ShipKind::Fighter | ShipKind::Drone | ShipKind::Probe | ShipKind::Debris)),
        debris: g.list("debris"),
        engine_color: rgb(g, "engine_color", [0.5, 0.7, 1.0]),
        towable: g.bool("towable").unwrap_or(false),
        recovery: g.num("recovery").unwrap_or(1.0).max(0.0),
        kill_points: g.num("kill_points").unwrap_or(match kind {
            ShipKind::Fighter | ShipKind::Freighter => 1.0,
            ShipKind::Station => 5.0,
            ShipKind::Drone | ShipKind::Probe => 0.5,
            ShipKind::Mine => 0.25,
            _ => 0.0,
        }),
        cargo: g.bool("cargo").unwrap_or(false),
        pilot_grade: g.num("pilot_grade").map(|n| n.clamp(0.0, 255.0) as u8),
        auto_resolve: crate::content::autoresolve::Weights::parse(g),
        grade_rise: g.node("grade_rise").map(|n| {
            let r = Get(n);
            GradeRise {
                from_month: r.num("from_month").unwrap_or(0.0).max(0.0) as u32,
                chance: r.qty("chance", Unit::Fraction).unwrap_or(0.0),
                per_month: r.qty("per_month", Unit::Fraction).unwrap_or(0.0),
                grade: r.num("grade").unwrap_or(0.0).clamp(0.0, 255.0) as u8,
            }
        }),
        accumulator_shields: g.bool("accumulator_shields").unwrap_or(false),
        psi_guard: g.num("psi_guard").unwrap_or(0.0),
        fits,
    })
}

/// Behaviours with the weight each has among a class's pilots.
type Personalities = Vec<(BehaviourId, f32)>;

/// The class's `behaviour` and its weighted `personalities`, as ids.
fn class_behaviours(g: Get, behaviours: &[BehaviourDef]) -> Result<(Option<BehaviourId>, Personalities), String> {
    let behaviour = match g.str("behaviour") {
        Some(b) => Some(
            behaviours
                .iter()
                .position(|x| x.id.eq_ignore_ascii_case(b))
                .map(|i| BehaviourId(i as u16))
                .ok_or(format!("unknown behaviour '{b}'"))?,
        ),
        None => None,
    };
    let mut personalities = Vec::new();
    for (b, weight) in crate::content::scenario::personalities(g) {
        let i = behaviours
            .iter()
            .position(|x| x.id.eq_ignore_ascii_case(&b))
            .ok_or(format!("personalities: unknown behaviour '{b}'"))?;
        personalities.push((BehaviourId(i as u16), weight));
    }
    Ok((behaviour, personalities))
}

/// The class's look: a named model set, or one made from the `model:`/`debris:`
/// shorthand (which is added to the lists).
fn class_model_set(
    id: &str,
    g: Get,
    section: &str,
    pack: usize,
    model_sets: &mut Vec<ModelSet>,
    debris_sets: &mut Vec<DebrisSet>,
) -> Result<ModelSetId, String> {
    Ok(match g.str("model_set") {
        Some(m) => model_sets
            .iter()
            .position(|x| x.id.eq_ignore_ascii_case(m))
            .map(|i| ModelSetId(i as u16))
            .ok_or(format!("unknown model set '{m}'"))?,
        None => {
            let model = g.str("model").ok_or("no model (give model: or model_set:)")?.to_string();
            let pieces = g.list("debris");
            let debris = (!pieces.is_empty()).then(|| {
                debris_sets.push(DebrisSet::from_list(&format!("{section}.{id}"), pieces, pack));
                DebrisId(debris_sets.len() as u16 - 1)
            });
            model_sets.push(ModelSet {
                id: format!("{section}.{id}"),
                intact: model,
                pack,
                scale: g.num("model_scale").unwrap_or(1.0),
                textures: Vec::new(),
                damage: Vec::new(),
                states: Vec::new(),
                state_models: Vec::new(),
                state_debris: Vec::new(),
                debris,
                destroyed_effect: None,
                lights: Vec::new(),
            });
            ModelSetId(model_sets.len() as u16 - 1)
        }
    })
}

/// The `hard_points:` list of a class.
fn hard_points(g: Get) -> Vec<HardPoint> {
    g.node("hard_points")
        .and_then(|n| n.as_seq())
        .unwrap_or(&[])
        .iter()
        .enumerate()
        .map(|(k, item)| {
            let h = Get(item);
            let at = h.nums("at").filter(|v| v.len() == 3).map(|v| [v[0], v[1], v[2]]).unwrap_or([0.0; 3]);
            HardPoint {
                name: h.str("name").map(str::to_string).unwrap_or_else(|| format!("hard_point{k}")),
                hit_points: h.num("hit_points").unwrap_or(0.0).max(0.0),
                at,
                radius: h.qty("radius", Unit::Distance).unwrap_or(0.0).max(0.0),
                message: h.str("message").unwrap_or("").to_string(),
                direct_only: h.str("hits") != Some("any"),
                explosion: h.qty("explosion", Unit::Distance).unwrap_or(0.0).max(0.0),
            }
        })
        .collect()
}

/// The `beams:` list of a class or a fit layer, as ids.
fn beam_list(g: Get, beams: &[BeamClass]) -> Result<Vec<BeamId>, String> {
    g.list("beams")
        .iter()
        .map(|b| {
            beams
                .iter()
                .position(|x| x.id.eq_ignore_ascii_case(b))
                .map(|i| BeamId(i as u16))
                .ok_or(format!("unknown beam '{b}'"))
        })
        .collect()
}

/// The `missiles: {id: rounds}` map of a class or a fit layer, as ids.
fn missile_list(g: Get, missiles: &[MissileClass]) -> Result<Vec<(MissileId, u32)>, String> {
    g.map("missiles")
        .iter()
        .map(|(name, count)| {
            let i = missiles
                .iter()
                .position(|x| x.id.eq_ignore_ascii_case(name))
                .ok_or(format!("unknown missile '{name}'"))?;
            let n =
                count.as_str().and_then(|c| c.parse::<f32>().ok()).ok_or(format!("missiles.{name}: give a count"))?;
            Ok((MissileId(i as u16), n.max(0.0) as u32))
        })
        .collect()
}

/// One entry of a class's `fits:` (see [`FitLayer`]). `own` is the class's systems.
fn fit_layer(
    g: Get,
    beams: &[BeamClass],
    missiles: &[MissileClass],
    systems: &[SystemDef],
    own: &[SystemId],
) -> Result<FitLayer, String> {
    let range = |k: &str| -> Result<[u32; 2], String> {
        if g.node(k).is_none() {
            return Ok([0, u32::MAX]);
        }
        let v = g.nums(k).filter(|v| v.len() == 2 && v[0] <= v[1]).ok_or(format!("{k}: give [from, to]"))?;
        Ok([v[0].max(0.0) as u32, v[1].max(0.0) as u32])
    };
    let added = match g.node("systems") {
        None => None,
        Some(_) => {
            let mut all = own.to_vec();
            for name in g.list("systems") {
                let i = systems
                    .iter()
                    .position(|d| d.id.eq_ignore_ascii_case(&name))
                    .ok_or(format!("unknown system '{name}'"))?;
                if !all.contains(&SystemId(i as u16)) {
                    all.push(SystemId(i as u16));
                }
            }
            Some(all)
        }
    };
    Ok(FitLayer {
        tech: range("tech")?,
        level: range("level")?,
        topic: g.str("topic").map(str::to_string),
        chance: g.qty("chance", Unit::Fraction).unwrap_or(1.0),
        per_level: g.qty("per_level", Unit::Fraction).unwrap_or(0.0),
        per_month: g.qty("per_month", Unit::Fraction).unwrap_or(0.0),
        per_rating: g.qty("per_rating", Unit::Fraction).unwrap_or(0.0),
        rating: crate::content::escalation::rating_range(g)?,
        beams: g
            .node("beams")
            .map(|_| {
                let find = |b: &String| beams.iter().position(|x| x.id.eq_ignore_ascii_case(b));
                g.list("beams")
                    .iter()
                    .map(|b| match b.as_str() {
                        "same" => Ok(None),
                        _ => find(b).map(|i| Some(BeamId(i as u16))).ok_or(format!("unknown beam '{b}'")),
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?,
        missiles: g.node("missiles").map(|_| missile_list(g, missiles)).transpose()?,
        shields: g.num("shields").map(|v| v.max(0.0)),
        armor: g.num("armor").map(|v| v.max(0.0)),
        accumulator_shields: g.bool("accumulator_shields"),
        psi_guard: g.num("psi_guard"),
        systems: added,
    })
}
