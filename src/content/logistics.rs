//! # Logistics data: resources, facilities, recipes and supply (Stages 4.14–4.17)
//!
//! An optional part of a campaign's strategy layer (the default campaign uses it; the
//! `interceptor` campaign deliberately does not). Raw **resources** are mined from
//! **deposits** in star systems; **manufacturing centers** turn them into **components**
//! by **recipes**; main bases build hulls from components. Demand pulls supply: a base
//! that needs components orders them, a center that needs materials orders those, and
//! automatic government **supply convoys** carry each filled order along the lanes. A
//! **survey ship** finds out what a system holds. Research stations work on topics no
//! ordinary base can, once their start materials arrive. Docs: Design › Logistics.
//!
//! ```yaml
//! resources:  {iron: {name: Iron, unit: t}, cosmium: {name: Cosmium, unit: t}}
//! components: {hull_plating: {name: Hull plating}}
//! recipes:    {hull_plating: {inputs: {iron: 20, cosmium: 2}, time: 24h, output: 4}}
//! facility_types:
//!   mining_facility: {role: mining, cost: 400000, time: 10d, storage: 400}
//!   manufacturing_center: {role: manufacturing, cost: 1200000, time: 15d, lines: 2, storage: 800}
//!   research_station: {role: research, cost: 900000, time: 20d, research_rate: 40}
//! research_sites: {nebula_lab: {features: [nebula]}}
//! logistics: {vessels: 3, cargo_capacity: 40, ambush_chance: 30%, survey_attack_chance: 25%,
//!             survey_speed: 900, convoy_speed: 500, survey_class: survey_ship, survey_mission: convoy_ambush}
//! # on a map system:  deposits: {cosmium: {rate: 6, reserve: 1800}}   features: [nebula]
//! # on a hull:        components: {hull_plating: 8}
//! # on a topic:       lab: research_station   site: nebula_lab   start_cost: {cosmium: 20}
//! ```
//!
//! Amounts are plain numbers in the resource's unit; mining `rate` is per day.
//!
//! **Stand-ins.** Three campaign battles put a strategy-layer object into a ready-made
//! mission: a struck construction site, and an attacked survey ship. The mission's
//! *first protected role* (`protect: true`) stands for it: the app replaces that role's
//! class (the facility type's `hub`, or `survey_class`), its model-set state (the
//! site's construction stage) and, for the survey ship, its count (one). See
//! [`crate::content::mission::MissionDef::with_stand_in`].

use super::schema::{f, Get, Ty, Unit};
use crate::formats::yaml::Node;

/// What a facility does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Mining,
    Manufacturing,
    Research,
}

impl Role {
    /// Its name in the rules.
    pub fn id(self) -> &'static str {
        match self {
            Role::Mining => "mining",
            Role::Manufacturing => "manufacturing",
            Role::Research => "research",
        }
    }

    /// The rule a facility type of this role follows when it has no `placement:` of its
    /// own, written in the condition language (so it reads as data, and a mod can copy
    /// and change it): mining needs a surveyed system with a deposit, research a
    /// surveyed research site, manufacturing a system at most two lanes from a base.
    pub fn default_placement(self) -> &'static str {
        match self {
            Role::Mining => "survey_known(system) and deposit(system, any) > 0",
            Role::Research => "survey_known(system) and research_site(system, any)",
            Role::Manufacturing => "bases > 0 and lane_distance(system, nearest_base) <= 2",
        }
    }
}

/// `facility_types.<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct FacilityType {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub cost: f32,
    /// Hours to build.
    pub time: f32,
    /// Store capacity (units of goods).
    pub storage: f32,
    /// Manufacturing: recipes running at once.
    pub lines: u32,
    /// Research: work units an hour.
    pub research_rate: f32,
    /// The battle object at the facility (with construction stages), if any.
    pub hub: Option<String>,
    /// Where it may be built: a campaign condition over the candidate `system` (its own
    /// `placement:`, else [`Role::default_placement`]). Parsed by `StrategyDef::build`,
    /// which owns the name table; `None` only when the text did not parse.
    pub placement: Option<crate::script::Expr>,
    /// The player can order one (`buildable`, default yes).
    pub buildable: bool,
}

/// `recipes.<id>`: inputs → an amount of a component, at a manufacturing center.
#[derive(Debug, Clone, PartialEq)]
pub struct Recipe {
    pub id: String,
    /// The component made (default: the recipe's id).
    pub component: String,
    pub inputs: Vec<(String, f32)>,
    pub hours: f32,
    pub output: f32,
}

/// A deposit in a system: per-day rate and the reserve (`None` = unlimited).
#[derive(Debug, Clone, PartialEq)]
pub struct Deposit {
    pub resource: String,
    pub rate: f32,
    pub reserve: Option<f32>,
}

/// What a system holds (from the map): deposits and feature tags.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SystemGoods {
    pub deposits: Vec<Deposit>,
    pub features: Vec<String>,
}

/// A topic's research-station restriction.
#[derive(Debug, Clone, PartialEq)]
pub struct StationTopic {
    /// The facility type that may research it.
    pub lab: String,
    /// The research site its station's system must be.
    pub site: Option<String>,
    /// Materials delivered once to begin.
    pub start_cost: Vec<(String, f32)>,
}

/// The whole logistics layer.
#[derive(Debug, Clone, PartialEq)]
pub struct LogisticsDef {
    /// `(id, name, unit)` of raw resources.
    pub resources: Vec<(String, String, String)>,
    /// `(id, name)` of components.
    pub components: Vec<(String, String)>,
    pub recipes: Vec<Recipe>,
    pub facility_types: Vec<FacilityType>,
    /// Site id → feature tags a system must have (all of them).
    pub sites: Vec<(String, Vec<String>)>,
    /// Per map system (same order as the map's systems).
    pub systems: Vec<SystemGoods>,
    /// Per hull (same order as the strategy's hulls): what one is built from.
    pub hull_components: Vec<Vec<(String, f32)>>,
    /// Per item, likewise.
    pub item_components: Vec<Vec<(String, f32)>>,
    /// Per topic (same order as the research list): a station restriction.
    pub station_topics: Vec<Option<StationTopic>>,
    /// Vessels per convoy (each carries an even share).
    pub vessels: u32,
    /// Goods one vessel carries (`cargo_capacity:`, decision D1): a convoy carries
    /// `vessels × cargo_capacity`, and a larger order leaves as several convoys.
    /// `None` = unlimited (one convoy per order).
    pub cargo_capacity: Option<f32>,
    pub ambush_chance: f32,
    /// Chance each vessel of an ambushed, unescorted convoy is lost (auto-resolved).
    pub ambush_loss: f32,
    /// What a convoy's hired escort costs (`escort_fee`). None: none are for hire.
    pub escort_fee: Option<f32>,
    /// The part of an ambush's losses a hired escort prevents (`escort_guard`).
    pub escort_guard: f32,
    pub survey_attack_chance: f32,
    /// The battle an attacked survey ship fights at the survey site (`survey_mission:`,
    /// decision D3), flown or auto-resolved; `None` = always auto-resolved.
    pub survey_mission: Option<String>,
    /// The survey ship's class in that battle (`survey_class:`): it stands in for the
    /// mission's first protected role.
    pub survey_class: Option<String>,
    /// The item that is a survey ship (`survey_item:`): a survey takes one from the base's
    /// store and it flies back there. `None`: there is always one to be had.
    pub survey_item: Option<String>,
    /// A survey charts every lane of its system (`survey_charts:`; an `uncharted` map).
    pub survey_charts: bool,
    /// The colour of the player's convoys on the map.
    pub color: Option<[f32; 3]>,
    /// Chance an attacked survey ship is lost when its battle is not flown.
    pub survey_loss: f32,
    pub survey_speed: f32,
    pub convoy_speed: f32,
    /// The chances of an attack on a convoy, a survey ship and a corporation's transport are for
    /// each day under way, not for the whole trip (`attacks_per_day:`).
    pub attacks_per_day: bool,
    /// The battle flown when the player escorts an ambushed convoy (`ambush_mission:`);
    /// `None` = ambushes are always auto-resolved.
    pub ambush_mission: Option<String>,
    /// Strikes on facilities under construction (R-STR-023): `None` = none.
    pub strikes: Option<Strikes>,
    pub response: Option<Response>,
    /// The construction stages (R-STR-022): `(model-set state, progress it starts at)`,
    /// in rising order. A site under construction is shown in the last stage it has
    /// reached, on the map and in its defence battle.
    pub stages: Vec<(String, f32)>,
    /// Companies with facilities of their own, and how they trade.
    pub corporations: Vec<super::corporations::Corporation>,
    pub trade: super::corporations::TradeRules,
    /// `carriers:`: moving goods needs a ship, own or hired. `None`: convoys are free.
    pub carriers: Option<super::carriers::Carriers>,
    /// `science:`: one of the corporations keeps science stations.
    pub science: Option<super::science::ScienceDef>,
}

/// The default construction stages (R-STR-022, the developer's logistics decisions of
/// 2026-11-11): `build_25` from the start, `build_60` from 60 %, `build_90` from 90 %.
pub const DEFAULT_STAGES: [(&str, f32); 3] = [("build_25", 0.0), ("build_60", 0.6), ("build_90", 0.9)];

/// `logistics.response`: attacks cross the map, and help must fly to them
/// (`campaign::threats`).
#[derive(Debug, Clone, PartialEq)]
pub struct Response {
    /// The raid (`raids.<id>`) the attackers are on the map: their name, their speed, and the
    /// battle of meeting them on their way.
    pub raid: String,
    /// Hours before they arrive that they are seen.
    pub warning: f32,
    /// The share of what they attack that goes each hour.
    pub wear: f32,
    /// A facility with less than this left does not work.
    pub disabled: f32,
    /// The share mended a day, and what mending all of it costs, as a share of the price.
    pub repair: f32,
    pub repair_cost: f32,
}

/// `logistics.construction_strikes`: when the enemy strikes a construction site.
#[derive(Debug, Clone, PartialEq)]
pub struct Strikes {
    /// Construction progress (0..1) from which a site can be struck.
    pub from: f32,
    /// At most this many strikes per location.
    pub max: u32,
    /// Chance per day of a strike on each eligible site.
    pub chance: f32,
    /// Chance per day of a strike on each finished facility.
    pub built: f32,
    /// The battle flown in its defence (`construction_defence`); `None`: auto-resolved.
    pub mission: Option<String>,
    /// A strike not flown sets construction back by this share of the build time.
    pub setback: f32,
}
impl LogisticsDef {
    /// The recipe that makes `component`.
    pub fn recipe_for(&self, component: &str) -> Option<&Recipe> {
        self.recipes.iter().find(|r| r.component == component)
    }
    /// Whether `id` is a raw resource (not a component or an item).
    pub fn is_resource(&self, id: &str) -> bool {
        self.resources.iter().any(|r| r.0 == id)
    }

    /// Whether `id` is a raw resource or a component: goods that the supply chain moves.
    pub fn is_goods(&self, id: &str) -> bool {
        self.is_resource(id) || self.components.iter().any(|(c, _)| c == id)
    }
    /// The display name of the goods `id`.
    pub fn goods_name(&self, id: &str) -> String {
        self.resources
            .iter()
            .find(|r| r.0 == id)
            .map(|r| r.1.clone())
            .or_else(|| self.components.iter().find(|c| c.0 == id).map(|c| c.1.clone()))
            .unwrap_or_else(|| id.to_string())
    }
    /// The construction stage (an index into `stages`) of a site at `progress` (0..1):
    /// the last stage whose start it has reached. `None` when there are no stages.
    pub fn stage_at(&self, progress: f32) -> Option<usize> {
        self.stages.iter().rposition(|(_, from)| progress >= *from).or((!self.stages.is_empty()).then_some(0))
    }

    /// Whether a system meets a research site's features.
    pub fn site_ok(&self, site: &str, system: usize) -> bool {
        let Some((_, need)) = self.sites.iter().find(|(s, _)| s == site) else { return false };
        let have = &self.systems[system].features;
        need.iter().all(|f| have.contains(f))
    }

    /// Builds the layer. `None` when the campaign defines no facility types. `defs` are
    /// the strategy layer's resolved definitions; `map_systems` the map's systems' nodes
    /// (`(id, node)`, in the map's order); `hulls`, `items` and `topics` the ids in the strategy's
    /// order, with their nodes.
    pub fn build(
        defs: &[(&str, &str, &Node)],
        global: &dyn Fn(&str) -> Option<Node>,
        map_systems: &[(String, Option<Node>)],
        hulls: &[(&str, &Node)],
        items: &[(&str, &Node)],
        topics: &[(&str, &Node)],
        errors: &mut Vec<String>,
    ) -> Option<LogisticsDef> {
        let of = |s: &'static str| defs.iter().filter(move |(sec, _, _)| *sec == s).map(|(_, id, n)| (*id, Get(n)));
        let facility_types: Vec<FacilityType> = of("facility_types")
            .map(|(id, g)| FacilityType {
                id: id.to_string(),
                name: g.str("name").unwrap_or(id).to_string(),
                role: match g.str("role") {
                    Some("mining") => Role::Mining,
                    Some("research") => Role::Research,
                    Some("manufacturing") => Role::Manufacturing,
                    other => {
                        errors.push(format!(
                            "facility_types.{id}.role: '{}' is not mining, manufacturing or research",
                            other.unwrap_or("")
                        ));
                        Role::Mining
                    }
                },
                cost: g.num("cost").unwrap_or(0.0),
                time: g.qty("time", Unit::Time).map(|s| s / 3600.0).unwrap_or(240.0),
                storage: g.num("storage").unwrap_or(500.0),
                lines: g.num("lines").unwrap_or(1.0) as u32,
                research_rate: g.num("research_rate").unwrap_or(0.0),
                hub: g.str("hub").map(str::to_string),
                placement: None, // parsed by the caller, which has the campaign's names
                buildable: g.bool("buildable").unwrap_or(true),
            })
            .collect();
        if facility_types.is_empty() {
            return None;
        }
        let amounts = |g: Get, key: &str| -> Vec<(String, f32)> {
            g.map(key).iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.trim().parse().ok()?))).collect()
        };
        let resources: Vec<(String, String, String)> = of("resources")
            .map(|(id, g)| {
                (id.to_string(), g.str("name").unwrap_or(id).to_string(), g.str("unit").unwrap_or("").to_string())
            })
            .collect();
        let components: Vec<(String, String)> =
            of("components").map(|(id, g)| (id.to_string(), g.str("name").unwrap_or(id).to_string())).collect();
        let known = |x: &str| resources.iter().any(|r| r.0 == x) || components.iter().any(|c| c.0 == x);
        let recipes: Vec<Recipe> = of("recipes")
            .map(|(id, g)| Recipe {
                id: id.to_string(),
                component: g.str("component").unwrap_or(id).to_string(),
                inputs: amounts(g, "inputs"),
                hours: g.qty("time", Unit::Time).map(|s| s / 3600.0).unwrap_or(24.0).max(0.1),
                output: g.num("output").unwrap_or(1.0).max(0.01),
            })
            .collect();
        for r in &recipes {
            for (k, _) in r.inputs.iter().chain(std::iter::once(&(r.component.clone(), 0.0))) {
                if !known(k) {
                    errors.push(format!("recipes.{}: unknown resource or component '{k}'", r.id));
                }
            }
        }
        let sites: Vec<(String, Vec<String>)> =
            of("research_sites").map(|(id, g)| (id.to_string(), g.list("features"))).collect();
        let systems: Vec<SystemGoods> = map_systems
            .iter()
            .map(|(sid, n)| {
                let Some(n) = n else { return SystemGoods::default() };
                let g = Get(n);
                let deposits = g
                    .map("deposits")
                    .iter()
                    .map(|(res, d)| {
                        if !resources.iter().any(|r| &r.0 == res) {
                            errors.push(format!("maps: system {sid}: unknown resource '{res}'"));
                        }
                        let d = Get(d);
                        Deposit {
                            resource: res.clone(),
                            rate: d.num("rate").unwrap_or(1.0),
                            reserve: d.str("reserve").filter(|r| *r != "unlimited").and_then(|r| r.parse().ok()),
                        }
                    })
                    .collect();
                SystemGoods { deposits, features: g.list("features") }
            })
            .collect();
        let mut parts = |section: &str, defs: &[(&str, &Node)]| -> Vec<Vec<(String, f32)>> {
            let mut out = Vec::with_capacity(defs.len());
            for (id, n) in defs {
                let mut c = amounts(Get(n), "components");
                c.retain(|(k, n)| {
                    if !known(k) {
                        errors.push(format!("{section}.{id}.components: unknown resource or component '{k}'"));
                    }
                    *n > 0.0
                });
                out.push(c);
            }
            out
        };
        let hull_components = parts("hulls", hulls);
        let item_components = parts("items", items);
        let station_topics = topics
            .iter()
            .map(|(id, n)| {
                let g = Get(n);
                let lab = g.str("lab")?.to_string();
                if !facility_types.iter().any(|f| f.id == lab) {
                    errors.push(format!("research.{id}.lab: unknown facility type '{lab}'"));
                }
                let site = g.str("site").map(str::to_string);
                if let Some(s) = site.as_ref().filter(|s| !sites.iter().any(|x| &x.0 == *s)) {
                    errors.push(format!("research.{id}.site: unknown research site '{s}'"));
                }
                Some(StationTopic { lab, site, start_cost: amounts(g, "start_cost") })
            })
            .collect();
        let l = global("logistics");
        let lg = l.as_ref().map(Get);
        let num = |k: &str, d: f32| lg.and_then(|g| g.num(k)).unwrap_or(d);
        let frac = |k: &str, d: f32| lg.and_then(|g| g.qty(k, Unit::Fraction)).unwrap_or(d).clamp(0.0, 1.0);
        let corporations = {
            let types: Vec<&str> = facility_types.iter().map(|t| t.id.as_str()).collect();
            let item_ids: Vec<&str> = items.iter().map(|(id, _)| *id).collect();
            if let Some(i) = lg.and_then(|g| g.str("survey_item")).filter(|i| !item_ids.contains(i)) {
                errors.push(format!("logistics.survey_item: no item '{i}'"));
            }
            let stars: Vec<&str> = map_systems.iter().map(|(id, _)| id.as_str()).collect();
            super::corporations::corporations(defs, &types, &item_ids, &stars, errors)
        };
        let trade = super::corporations::TradeRules::parse(global("trade").as_ref());
        let science = {
            let own: Vec<&str> = corporations.iter().map(|c| c.id.as_str()).collect();
            super::science::ScienceDef::parse(global("science").as_ref(), &own, errors)
        };
        if let Some(g) = trade.gate.as_ref().filter(|g| !map_systems.iter().any(|(id, _)| *id == g.system)) {
            errors.push(format!("trade.earth.gate: no system '{}'", g.system));
        }
        let carriers = lg.and_then(|g| g.node("carriers")).map(|n| {
            // (As a convoy, where the block says nothing: see `vessels` and `cargo_capacity`.)
            let load = num("cargo_capacity", 0.0) * num("vessels", 3.0).max(1.0);
            let convoy = (if load > 0.0 { load } else { 1.0e9 }, num("convoy_speed", 500.0));
            let has = |x: &str| known(x) || items.iter().any(|(id, _)| *id == x);
            super::carriers::Carriers::parse(n, convoy, &has, errors)
        });
        Some(LogisticsDef {
            carriers,
            corporations,
            trade,
            science,
            resources,
            components,
            recipes,
            facility_types,
            sites,
            systems,
            hull_components,
            item_components,
            station_topics,
            vessels: num("vessels", 3.0).max(1.0) as u32,
            cargo_capacity: lg.and_then(|g| g.num("cargo_capacity")).filter(|c| *c > 0.0),
            ambush_chance: frac("ambush_chance", 0.3),
            ambush_loss: frac("ambush_loss", 0.35),
            escort_fee: lg.and_then(|g| g.num("escort_fee")).filter(|f| *f >= 0.0),
            escort_guard: frac("escort_guard", 0.5).clamp(0.0, 1.0),
            survey_attack_chance: frac("survey_attack_chance", 0.25),
            survey_mission: lg.and_then(|g| g.str("survey_mission")).map(str::to_string),
            survey_class: lg.and_then(|g| g.str("survey_class")).map(str::to_string),
            survey_item: lg.and_then(|g| g.str("survey_item")).map(str::to_string),
            survey_charts: lg.and_then(|g| g.bool("survey_charts")).unwrap_or(false),
            color: lg.and_then(|g| g.nums("color")).and_then(|v| <[f32; 3]>::try_from(v).ok()),
            survey_loss: frac("survey_loss", 0.5),
            survey_speed: num("survey_speed", 900.0).max(1.0),
            convoy_speed: num("convoy_speed", 500.0).max(1.0),
            attacks_per_day: lg.and_then(|g| g.bool("attacks_per_day")).unwrap_or(false),
            ambush_mission: lg.and_then(|g| g.str("ambush_mission")).map(str::to_string),
            response: lg.and_then(|g| g.node("response")).map(|n| {
                let s = Get(n);
                let part = |k: &str, d: f32| s.qty(k, Unit::Fraction).unwrap_or(d).clamp(0.0, 1.0);
                Response {
                    raid: s.str("raid").unwrap_or("").to_string(),
                    warning: s.qty("warning", Unit::Time).unwrap_or(6.0 * 3600.0) / 3600.0,
                    wear: part("wear", 0.05),
                    disabled: part("disabled", 0.5),
                    repair: part("repair", 0.1),
                    repair_cost: part("repair_cost", 0.0),
                }
            }),
            strikes: lg.and_then(|g| g.node("construction_strikes")).map(|n| {
                let s = Get(n);
                let fr = |k: &str, d: f32| s.qty(k, Unit::Fraction).unwrap_or(d).clamp(0.0, 1.0);
                Strikes {
                    from: fr("from", 0.5),
                    max: s.num("max").unwrap_or(3.0).max(0.0) as u32,
                    chance: fr("chance", 0.1),
                    built: fr("built", 0.0),
                    mission: s.str("mission").map(str::to_string),
                    setback: fr("setback", 0.25),
                }
            }),
            stages: {
                // `construction_stages: {build_25: 0%, build_60: 50%, build_90: 80%}`;
                // sorted by start, whatever order the file lists them in.
                let mut st: Vec<(String, f32)> = lg
                    .map(|g| g.map("construction_stages"))
                    .unwrap_or_default()
                    .iter()
                    .map(|(k, v)| {
                        let from = v
                            .as_str()
                            .and_then(|t| super::schema::quantity(t, Unit::Fraction).ok())
                            .unwrap_or_else(|| {
                                errors.push(format!("logistics.construction_stages.{k}: not a percentage"));
                                0.0
                            });
                        (k.clone(), from.clamp(0.0, 1.0))
                    })
                    .collect();
                if st.is_empty() {
                    st = DEFAULT_STAGES.iter().map(|(k, f)| (k.to_string(), *f)).collect();
                }
                st.sort_by(|a, b| a.1.total_cmp(&b.1));
                st
            },
        })
    }
}

impl LogisticsDef {
    /// How fast a convoy flies, map units an hour: the player's, or a corporation's.
    pub fn speed_of(&self, owner: &Option<usize>) -> f32 {
        match (owner, self.trade.freight) {
            (Some(_), Some(_)) => self.trade.speed,
            _ => self.convoy_speed,
        }
    }

    /// The chance that a trip of `hours` is attacked, from the chance `p` of the rules: `p` itself,
    /// or, with `attacks_per_day`, that of at least one bad day among so many. (To get through,
    /// every day must be a good one: (1 − p) multiplied by itself once for each day.)
    pub fn attack_chance(&self, p: f32, hours: f32) -> f32 {
        if !self.attacks_per_day {
            return p;
        }
        1.0 - (1.0 - p.clamp(0.0, 1.0)).powf(hours.max(0.0) / 24.0)
    }

    /// Whether attacks on ships under way are settled when the raiders would set out, not when the
    /// ship does: a trip of days may begin in quiet times and end in others.
    pub fn attacks_on_the_way(&self) -> bool {
        self.attacks_per_day && self.response.is_some()
    }

    /// The colour of a ship's operator on the map: a corporation, or the player.
    pub fn colour_of(&self, owner: Option<usize>) -> [f32; 3] {
        let own = owner.map_or(self.color, |k| self.corporations.get(k).and_then(|c| c.color));
        own.unwrap_or([1.0; 3])
    }
}

/// The dictionary sections of the logistics layer.
pub const DEF_SECTIONS: [&str; 6] =
    ["resources", "components", "recipes", "facility_types", "research_sites", "corporations"];

/// Schema of the logistics sections.
pub fn sections() -> Vec<super::schema::Field> {
    let dict = |t: Ty| Ty::Dict(Box::new(t));
    let amounts = || Ty::Dict(Box::new(Ty::Num));
    vec![
        f(
            "resources",
            dict(Ty::Def(vec![f("name", Ty::Text, "display name"), f("unit", Ty::Text, "unit shown")])),
            "raw resources",
        ),
        f("components", dict(Ty::Def(vec![f("name", Ty::Text, "display name")])), "manufactured components"),
        f(
            "recipes",
            dict(Ty::Def(vec![
                f("component", Ty::Name, "the component made (default: the recipe id)"),
                f("inputs", amounts(), "resource or component: amount"),
                f("time", Ty::Qty(Unit::Time), "time to run once"),
                f("output", Ty::Num, "amount made per run"),
            ])),
            "manufacturing recipes",
        ),
        f(
            "facility_types",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("role", Ty::Enum(&["mining", "manufacturing", "research"]), "what it does"),
                f("cost", Ty::Num, "build price"),
                f("time", Ty::Qty(Unit::Time), "time to build"),
                f("storage", Ty::Num, "store capacity"),
                f("buildable", Ty::Bool, "the player can order one (yes); no: only corporations have them"),
                f("lines", Ty::Num, "manufacturing: recipes at once"),
                f("research_rate", Ty::Num, "research: work units an hour"),
                f("hub", Ty::Name, "the battle object at the facility"),
                f("placement", Ty::Condition, "where it may be built: a condition over the candidate system (default: its role's rule)"),
            ])),
            "production facility types",
        ),
        f(
            "research_sites",
            dict(Ty::Def(vec![f("features", Ty::List(Box::new(Ty::Name)), "features a system must have")])),
            "research sites",
        ),
        f(
            "logistics",
            Ty::Struct(vec![
                f("vessels", Ty::Num, "vessels per supply convoy"),
                f("cargo_capacity", Ty::Num, "goods one vessel carries; a larger order leaves as several convoys (none: unlimited)"),
                f("ambush_chance", Ty::Qty(Unit::Fraction), "chance a convoy is attacked on its way"),
                f("ambush_loss", Ty::Qty(Unit::Fraction), "chance each vessel of an ambushed convoy is lost"),
                f("escort_fee", Ty::Num, "what hired escorts cost for each convoy (default: none are for hire)"),
                f("escort_guard", Ty::Qty(Unit::Fraction), "part of an ambush's losses hired escorts prevent (default 50%)"),
                f("survey_attack_chance", Ty::Qty(Unit::Fraction), "chance a survey ship is attacked (25 %)"),
                f("survey_mission", Ty::Name, "the battle an attacked survey ship fights at the site (none: auto-resolved)"),
                f("survey_item", Ty::Name, "the item that is a survey ship: one is taken from the base's store and flies back (none: free, and used up)"),
                f("survey_charts", Ty::Bool, "a survey charts every lane that meets at its system, on an uncharted map (no)"),
                f("color", Ty::Numbers(3), "the player's convoys on a map with `objects: {ship}` (white)"),
                f("survey_class", Ty::Name, "the survey ship's class in that battle (stands in for its first protected role)"),
                f("survey_loss", Ty::Qty(Unit::Fraction), "chance an attacked survey ship is lost when not flown (50 %)"),
                f("survey_speed", Ty::Num, "survey ship speed, map units an hour"),
                f("convoy_speed", Ty::Num, "convoy speed, map units an hour"),
                super::carriers::schema(),
                f("attacks_per_day", Ty::Bool, "ambush_chance, survey_attack_chance and trade.transports.ambush_chance are for each day under way, not for a trip; a survey ship may then be caught anywhere on its way out (no)"),
                f("ambush_mission", Ty::Name, "the mission flown when the player escorts an ambushed convoy (its cargo: role's surviving share arrives)"),
                f(
                    "construction_strikes",
                    Ty::Struct(vec![
                        f("from", Ty::Qty(Unit::Fraction), "construction progress from which a site can be struck (50 %)"),
                        f("max", Ty::Num, "strikes at most per location (3)"),
                        f("chance", Ty::Qty(Unit::Fraction), "chance per day per eligible site (10 %)"),
                        f("built", Ty::Qty(Unit::Fraction), "chance per day per finished facility (0 %)"),
                        f("mission", Ty::Name, "the defence flown (construction_defence); none: auto-resolved"),
                        f("setback", Ty::Qty(Unit::Fraction), "a strike not flown sets construction back this share (25 %)"),
                    ]),
                    "enemy strikes on facilities under construction (R-STR-023)",
                ),
                f(
                    "response",
                    Ty::Struct(vec![
                        f("raid", Ty::Name, "the raid (raids.<id>) the attackers are on the map"),
                        f("warning", Ty::Qty(Unit::Time), "how long before they arrive they are seen (6h)"),
                        f("wear", Ty::Qty(Unit::Fraction), "the share of what they attack that goes each hour (5 %)"),
                        f("disabled", Ty::Qty(Unit::Fraction), "a facility with less than this left does not work (50 %)"),
                        f("repair", Ty::Qty(Unit::Fraction), "the share of a facility mended a day (10 %)"),
                        f("repair_cost", Ty::Qty(Unit::Fraction), "what mending all of it costs, as a share of its price (0 %)"),
                    ]),
                    "attacks cross the map: help must fly there, while the damage grows (none: a battle on the spot)",
                ),
                f(
                    "construction_stages",
                    Ty::Dict(Box::new(Ty::Qty(Unit::Fraction))),
                    "model-set state: progress it starts at (default build_25: 0%, build_60: 60%, build_90: 90%)",
                ),
            ]),
            "supply settings",
        ),
    ]
}
