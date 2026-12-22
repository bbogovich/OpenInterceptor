//! # The campaign: the strategy game around the battles (Stage 4)
//!
//! A [`Campaign`] is the whole state of one game in progress: the date, the money, the
//! star map, the player's bases with their modules, research, production queues and
//! stock, craft and pilots, enemy contacts on the map, deliveries on the way, messages.
//! Its rules come from [`StrategyDef`] (pack data); this module only *plays* them.
//!
//! ## Where it sits
//!
//! Like `sim`, the campaign is deterministic and knows nothing of rendering or input:
//! the strategy screen (`app::strategy`) shows it and turns the player's clicks into calls
//! here (`start_research`, `build_module`, `intercept`, …). Time passes only through
//! [`Campaign::advance`], which steps the game in slices of at most an hour, so the same
//! orders from the same save always give the same game. Battles are the bridge to `sim`:
//! when an interception meets its contact, `advance` stops with [`Event::Battle`]; the
//! app flies the mission and hands the debrief back to [`Campaign::battle_result`].
//!
//! ## Ownership and handles
//!
//! Everything refers to everything else by **index** — a craft's base is `usize` into
//! `bases`, a module's definition is `usize` into `def.modules` — never by reference.
//! That keeps the state a plain tree the compiler is happy to mutate, and makes saving
//! it ([`save`]) a matter of writing numbers.

pub mod aliens;
pub mod autoresolve;
pub mod intel;
pub mod logistics;
pub mod orders;
pub mod outposts;
pub mod save;
pub mod story;

use crate::content::strategy::{Loss, MapKind, RaidTarget, StrategyDef, Travel};
use crate::script::{self, Context, Expr, Value};
use std::cell::Cell;

/// A star system in this campaign (a generated map's systems are made at the start).
#[derive(Debug, Clone, PartialEq)]
pub struct StarSystem {
    pub id: String,
    pub name: String,
    pub pos: [f32; 2],
    pub class: String,
    /// Not shown until something of the player's has had it in sensor range.
    pub hidden: bool,
    /// Its planets (generated from the star class's `planets`; 0 on a fixed map).
    pub planets: u8,
}

/// One module at a base.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleInst {
    /// Index into `def.modules`.
    pub module: usize,
    /// Campaign hour it finishes building (working from then on).
    pub ready_at: f64,
    /// Wrecked by a raid: it does nothing and costs no upkeep until repaired
    /// ([`Campaign::repair_module`]) or dismantled, but still fills its slot.
    pub wrecked: bool,
}

impl ModuleInst {
    /// Built, and not a wreck: its effects count.
    pub fn working(&self, now: f64) -> bool {
        self.ready_at <= now && !self.wrecked
    }
}

/// Something bought or made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Product {
    Item(usize),
    Hull(usize),
    /// A hired pilot on the way (index into `Campaign::pilots`; shipments only).
    Pilot(usize),
}

/// A manufacturing job at a base.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub product: Product,
    /// Work units still to do on the current unit.
    pub left: f32,
    /// Units still to make (including the current one).
    pub count: u32,
    /// The current unit is paid for (its cost, or with logistics its components used).
    pub started: bool,
}

/// A player base.
#[derive(Debug, Clone, PartialEq)]
pub struct Base {
    pub name: String,
    /// Index into `def.base_types`.
    pub base_type: usize,
    /// Index into `Campaign::systems`.
    pub system: usize,
    pub modules: Vec<ModuleInst>,
    /// The topic this base is researching (index into `def.research`).
    pub research: Option<usize>,
    pub jobs: Vec<Job>,
    /// Items in store: `(item index, count)`.
    pub stock: Vec<(usize, u32)>,
    /// Campaign hour the hub is finished (a new base is under construction until then).
    pub ready_at: f64,
    /// The hub's hull points (`base_types.<id>.hull`; repaired over time, RQ-S-16).
    pub hull: f32,
}

/// The battle rules a campaign holds for the battles it starts itself
/// ([`Campaign::battle_rules`]). Shared (`Arc`), not saved, and equal whatever they hold:
/// two campaigns compare by their own state.
#[derive(Clone, Default)]
pub struct BattleRules(pub Option<std::sync::Arc<crate::content::rules::Ruleset>>);

impl BattleRules {
    /// A shared copy of `rules`.
    pub fn of(rules: &crate::content::rules::Ruleset) -> BattleRules {
        BattleRules(Some(std::sync::Arc::new(rules.clone())))
    }
}

impl PartialEq for BattleRules {
    fn eq(&self, _: &BattleRules) -> bool {
        true
    }
}

impl std::fmt::Debug for BattleRules {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "BattleRules({})", if self.0.is_some() { "set" } else { "none" })
    }
}

/// A pilot's state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PilotState {
    Ready,
    /// Hired and on the way to the base by freighter (`shipments:`).
    Arriving,
    /// Healing until this campaign hour.
    Injured(f64),
    Dead,
}

/// A pilot.
#[derive(Debug, Clone, PartialEq)]
pub struct Pilot {
    pub name: String,
    /// One value per `def.pilots.stats` entry.
    pub stats: Vec<f32>,
    pub experience: f32,
    pub kills: u32,
    pub missions: u32,
    pub state: PilotState,
    /// The craft they fly (index into `Campaign::craft`).
    pub craft: Option<usize>,
    /// In training: stats grow each day (`pilots.training`), at a cost.
    pub training: bool,
    /// Health and its maximum (`pilots.health`; both 0 without it).
    pub health: f32,
    pub max_health: f32,
    /// Hours in training towards the next gain (`pilots.training.every`).
    pub trained: f32,
    /// Which of `pilots.faces` is theirs (counted round when there are fewer). Kept with the
    /// pilot, so that a new name does not change the face.
    pub face: usize,
}

/// The face of someone called `name`: the name's place in `names`, so that a campaign can
/// match faces to names; for other names a number made from the letters (FNV-1a), which is
/// the same in every game and takes no roll of the campaign's dice.
pub fn face_of(name: &str, names: &[String]) -> usize {
    names
        .iter()
        .position(|n| n == name)
        .unwrap_or_else(|| name.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) as usize)
}

/// The most letters a name the player gives may have.
pub const NAME_LETTERS: usize = 28;

/// A fit saved under a name, for every craft of its hull.
#[derive(Debug, Clone, PartialEq)]
pub struct ShipConfig {
    pub name: String,
    /// Index into `def.hulls`.
    pub hull: usize,
    /// As `Craft::fit`.
    pub fit: Vec<(String, usize)>,
}

/// A craft.
#[derive(Debug, Clone, PartialEq)]
pub struct Craft {
    pub name: String,
    /// Index into `def.hulls`.
    pub hull: usize,
    /// Home base.
    pub base: usize,
    /// Fitted items: `(slot kind, item index)`.
    pub fit: Vec<(String, usize)>,
    /// Out on an interception: the contact id it flies to, and its map position.
    pub away: Option<(u32, [f32; 2])>,
    /// On a lane map: the systems still to pass through (to the contact, or home).
    pub route: Vec<[f32; 2]>,
    /// Battle damage it carries (`craft_damage`): `[hull, shield fore, aft, armour fore,
    /// aft]` as fractions of the maxima; `None`: whole.
    pub condition: Option<[f32; 5]>,
}

/// An enemy flight on the map.
#[derive(Debug, Clone, PartialEq)]
pub struct Contact {
    pub id: u32,
    /// Index into `def.raids`.
    pub raid: usize,
    pub pos: [f32; 2],
    /// Where it is heading.
    pub dest: [f32; 2],
    /// The base it attacks, if any.
    pub target_base: Option<usize>,
    /// Seen by the player's sensors (stays seen).
    pub detected: bool,
    /// On a lane map: the systems still to pass through before `dest`.
    pub route: Vec<[f32; 2]>,
    /// A shipment for a rival plan (index into `story.plans`): arriving adds a component.
    pub plan: Option<usize>,
    /// A raid that `stays` (a hidden base, a depot): the hour it is gone again.
    pub leaves_at: Option<f64>,
}

/// A delivery on its way.
#[derive(Debug, Clone, PartialEq)]
pub struct Delivery {
    pub product: Product,
    pub base: usize,
    pub count: u32,
    pub arrive_at: f64,
    /// Arrived but waiting for room in the base's store (announced once).
    pub held: bool,
    /// Built from components, not bought: sent back, there is no money to refund.
    pub from_parts: bool,
}

/// A line in the message log.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub hour: f64,
    pub text: String,
}

pub use crate::content::strategy::NoticeKind;

/// A value as a readout shows it: one that rounds to zero is plain 0, never "-0" (D-29;
/// `-0.0` and tiny negatives print with a minus sign under `{:.0}`).
pub fn shown(x: f64) -> f64 {
    if x.round() == 0.0 {
        0.0
    } else {
        x
    }
}

/// What happened during [`Campaign::advance`] that the screen should react to.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A message worth stopping the clock for (also in the log), and what it is about
    /// (a campaign may treat kinds differently: the original offers "OK (5 secs)" on
    /// some of its message boxes only).
    Notice(String, NoticeKind),
    /// An interception has reached its contact: fly the battle.
    Battle { contact: u32 },
    /// A supply convoy (index into `logistics.convoys`) has been ambushed: fly its escort
    /// (the campaign's ambush mission) or let it fight through
    /// ([`Campaign::convoy_result`]). It waits where it is until then.
    Convoy { convoy: usize },
    /// A story event offers a choice (index into `story.events`): see [`Campaign::choose`].
    Choice { event: usize },
    /// A story event offers a mission to fly now (or decline).
    Mission { mission: String },
    /// The campaign has ended (index into `story.endings`).
    Ending { ending: usize },
    /// A full-screen title card: a title and, after `|`, its text.
    Card { title: String, text: String },
    /// A video to play (an asset reference).
    Video { reference: String },
    /// A cutscene to play (its id).
    Cutscene { id: String },
    /// A facility under construction (index into `logistics.facilities`) is struck: fly
    /// its defence or let it be ([`Campaign::strike_result`]).
    Strike { facility: usize },
    /// A survey ship (index into `logistics.surveys`) is attacked at its survey site:
    /// fly its battle (the campaign's `survey_mission`) or let it be auto-resolved
    /// ([`Campaign::survey_result`]). It waits at the site until then.
    Survey { survey: usize },
}

/// What a campaign craft flies into battle with (from [`Campaign::loadout`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Loadout {
    /// Beam item ids, one per fitted beam slot.
    pub beams: Vec<String>,
    /// Missile item ids and rounds.
    pub missiles: Vec<(String, u32)>,
    /// Shield points per facing from a fitted shield (`None`: the class's own).
    pub shields: Option<f32>,
    /// Armour points from fitted armour (`None`: the class's own).
    pub armor: Option<f32>,
}

/// One campaign in progress.
#[derive(Debug, Clone, PartialEq)]
pub struct Campaign {
    /// Notices raised outside the clock (a debrief moving a faction's stance): the
    /// screen shows them at once. Not saved: they are shown before the next save.
    pub notices: Vec<String>,
    /// Hours since the campaign began.
    pub hours: f64,
    pub money: f64,
    pub difficulty: usize,
    pub rng: u64,
    pub systems: Vec<StarSystem>,
    pub bases: Vec<Base>,
    /// Per topic: researched?
    pub known: Vec<bool>,
    /// Per topic: work done so far.
    pub progress: Vec<f32>,
    pub craft: Vec<Craft>,
    /// Fits the player saved.
    pub configs: Vec<ShipConfig>,
    pub pilots: Vec<Pilot>,
    /// Pilots who can be hired.
    pub recruits: Vec<Pilot>,
    pub contacts: Vec<Contact>,
    pub deliveries: Vec<Delivery>,
    /// Per income, then per expense: the hour it next pays.
    pub next_flow: Vec<f64>,
    /// Per raid: the hour of its next roll.
    pub next_raid: Vec<f64>,
    pub next_month: f64,
    pub score: f64,
    pub month_score: f64,
    pub flags: Vec<String>,
    pub salvaged: Vec<String>,
    pub messages: Vec<Message>,
    pub next_contact: u32,
    /// Facilities, orders, convoys and surveys (campaigns with logistics).
    pub logistics: logistics::Logistics,
    /// Events, arcs, plans, relations, the rival's mood and the ending (Stage 5).
    pub story: story::StoryState,
    /// The months closed so far, oldest first (the status reports' graphs).
    pub history: Vec<MonthRecord>,
    /// The month running now (folded into `history` at the month's end).
    pub this_month: MonthRecord,
    /// The activity reports' counts (§14.7): per month, grid cell and side, how many alien
    /// incursions (sightings the player was alerted to) or X-COM incursions (missions
    /// launched) happened there. Only non-zero cells are kept.
    pub activity: Vec<ActivityCell>,
    /// The corporate outposts (`outposts:`, RQ-S-04/05).
    pub outposts: Vec<outposts::Outpost>,
    /// This month's scores per system, `[player, aliens]` (RQ-S-06), and the pools for
    /// those outside any outpost system.
    pub system_scores: Vec<[f64; 2]>,
    pub pool_scores: [f64; 2],
    /// Battles won against each raid (`won(<raid>#<n>)` research triggers).
    pub raid_wins: Vec<u32>,
    /// Off-screen battles under way (`auto_resolve:`, the original's hourly simulation).
    pub offscreen: Vec<autoresolve::Offscreen>,
    /// The rival's bases and outposts (`alien_bases:`).
    pub aliens: aliens::AlienState,
    /// The battle rules the campaign starts its own off-screen battles with (an alien raid
    /// meeting a freighter, RQ-S-23): set by the screen or the automatic player, never saved.
    pub battle_rules: BattleRules,
    /// Test tooling only (`--soak-capture`, never saved): a won battle's first destroyed
    /// ship of each class that some topic needs `captured(<class>)` counts as captured.
    pub autoplay_capture: bool,
}

/// The activity grid's size: 16 × 16 cells over the galaxy (the original's, 3,750 map units
/// a cell on its 60,000-unit map; `unknowns-2026-11.md` §14.7).
pub const ACTIVITY_GRID: usize = 16;

/// One activity count: `count` events of side `who` (0 alien, 1 X-COM) in grid `cell`
/// (row × 16 + column) during month `month` (an index into `history`; the running month
/// is `history.len()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivityCell {
    pub month: u32,
    pub cell: u16,
    pub who: u8,
    pub count: u32,
}

/// The activity grid's cell size for a map: its generated size (or the systems' extent)
/// over 16 cells.
pub fn activity_cell_size(def: &StrategyDef, systems: &[StarSystem]) -> f32 {
    let extent = match &def.map.kind {
        MapKind::Generated { size, .. } => size[0].max(size[1]),
        MapKind::Fixed => systems.iter().map(|s| s.pos[0].max(s.pos[1])).fold(1.0, f32::max),
    };
    (extent / ACTIVITY_GRID as f32).max(1.0)
}

/// The grid cell (row × 16 + column) holding map point `p`, cells `size` units wide.
pub fn activity_cell(p: [f32; 2], size: f32) -> u16 {
    let at = |v: f32| ((v / size).floor().max(0.0) as usize).min(ACTIVITY_GRID - 1);
    (at(p[1]) * ACTIVITY_GRID + at(p[0])) as u16
}

/// One month's figures, as the original's status reports chart them (StatusReports.cpp,
/// `unknowns-2026-11.md` §13.1): money in and out, maintenance, the balance at the end,
/// the month's score, and the alien and X-COM activity counts.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MonthRecord {
    pub income: f64,
    pub spent: f64,
    pub maintenance: f64,
    pub balance: f64,
    pub score: f64,
    pub alien: u32,
    pub xcom: u32,
}

impl MonthRecord {
    /// The record as numbers, in field order (saves).
    pub fn to_nums(&self) -> [f64; 7] {
        [self.income, self.spent, self.maintenance, self.balance, self.score, self.alien as f64, self.xcom as f64]
    }

    /// The record from [`to_nums`](Self::to_nums)' numbers (missing ones are 0).
    pub fn from_nums(v: &[f64]) -> MonthRecord {
        let g = |i: usize| v.get(i).copied().unwrap_or(0.0);
        MonthRecord {
            income: g(0),
            spent: g(1),
            maintenance: g(2),
            balance: g(3),
            score: g(4),
            alien: g(5) as u32,
            xcom: g(6) as u32,
        }
    }
}

/// A delivery's `arrive_at` while it waits at the outposts for a freighter (`shipments:`).
pub const QUEUED: f64 = 1e18;

/// The speed (map units a second) of `mass` in a `speed_by_mass` table: the first band
/// whose bound it does not pass, else the last.
pub fn speed_band(table: &[[f32; 2]], mass: f32) -> f32 {
    table.iter().find(|[bound, _]| mass <= *bound).or(table.last()).map_or(0.0, |[_, v]| *v)
}

/// Hours in a campaign month (reports, salaries, maintenance).
pub const MONTH: f64 = 720.0;

/// The xorshift step used for every campaign roll (seeded, so games replay exactly).
pub(crate) fn next_random(state: &mut u64) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 40) as f32 / (1u64 << 24) as f32
}

pub(crate) fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Moves `pos` towards `dest` by at most `step`; returns whether it arrived.
pub(crate) fn travel(pos: &mut [f32; 2], dest: [f32; 2], step: f32) -> bool {
    let d = distance(*pos, dest);
    if d <= step {
        *pos = dest;
        return true;
    }
    pos[0] += (dest[0] - pos[0]) / d * step;
    pos[1] += (dest[1] - pos[1]) / d * step;
    false
}

/// What expressions see: the campaign, optionally from one base's point of view (for
/// `module_count` in a research rate), optionally about one candidate system (the
/// `system` of a `placement:` condition), and the shared roll generator.
pub(crate) struct Cx<'a> {
    pub(crate) c: &'a Campaign,
    pub(crate) def: &'a StrategyDef,
    pub(crate) base: Option<usize>,
    pub(crate) system: Option<usize>,
    pub(crate) rng: Cell<u64>,
}

impl Context for Cx<'_> {
    fn query(&self, id: u16, args: &[f32]) -> Value {
        use script::campaign::id as q;
        let name = || args.first().and_then(|i| self.def.names.get(*i as usize)).map(String::as_str).unwrap_or("");
        let c = self.c;
        match id {
            q::RESEARCH => Value::Bool(self.def.topic(name()).is_some_and(|t| c.known[t])),
            q::RESEARCHING => {
                Value::Bool(self.def.topic(name()).is_some_and(|t| c.bases.iter().any(|b| b.research == Some(t))))
            }
            q::HAS => Value::Num(self.def.item(name()).map_or(0.0, |i| c.stock_of(i) as f32)),
            q::MODULE_COUNT => {
                let m = self.def.module(name());
                let count = |b: &Base| b.modules.iter().filter(|x| Some(x.module) == m && x.working(c.hours)).count();
                Value::Num(match self.base {
                    Some(b) => count(&c.bases[b]),
                    None => c.bases.iter().map(count).sum(),
                } as f32)
            }
            q::BASES => Value::Num(c.bases.len() as f32),
            q::MONEY => Value::Num(c.money as f32),
            q::DAY => Value::Num((c.hours / 24.0).floor() as f32),
            q::MONTH => Value::Num((c.hours / MONTH).floor() as f32),
            q::DIFFICULTY => Value::Num(c.difficulty as f32),
            q::PILOTS => Value::Num(c.pilots.iter().filter(|p| p.state != PilotState::Dead).count() as f32),
            q::SCORE => Value::Num(c.score as f32),
            q::MONTH_SCORE => Value::Num(c.month_score as f32),
            q::RANDOM => {
                let mut s = self.rng.get();
                let r = next_random(&mut s);
                self.rng.set(s);
                Value::Bool(r < args.first().copied().unwrap_or(0.0))
            }
            q::FLAG => Value::Bool(c.flags.iter().any(|f| f == name())),
            q::SALVAGED => Value::Bool(c.salvaged.iter().any(|f| f == name())),
            q::CRAFT => Value::Num(c.craft.len() as f32),
            q::ARC => Value::Num(self.def.story.arc(name()).map_or(0.0, |a| c.story.arc_step[a] as f32)),
            q::PLAN => Value::Num(self.def.story.plan(name()).map_or(0.0, |p| c.story.plan_progress(self.def, p))),
            q::RELATION => Value::Num(c.story.standing(name())),
            q::FIRED => Value::Num(self.def.story.event(name()).map_or(0.0, |e| c.story.fired[e] as f32)),
            q::BATTLES_WON => Value::Num(c.story.battles_won as f32),
            q::ALIEN_TECH => Value::Num(c.story.alien.tech.max(1) as f32),
            q::ALIEN_BASES => Value::Num(c.aliens.bases.len() as f32),
            q::ALIEN_OUTPOSTS => Value::Num(c.aliens.outposts.len() as f32),
            // Logistics: the first argument is a system (by map id, or `system` /
            // `nearest_base`, resolved here to a map id).
            q::DEPOSIT
            | q::FEATURE
            | q::RESEARCH_SITE
            | q::SURVEY_KNOWN
            | q::OWNED
            | q::LANE_DISTANCE
            | q::FACILITY_PROGRESS
            | q::CONSTRUCTION_ATTACKS
            | q::BASE_DISTANCE
            | q::CENTRE_DISTANCE => {
                let arg = |k: usize| -> &str {
                    let n = args.get(k).and_then(|i| self.def.names.get(*i as usize)).map(String::as_str).unwrap_or("");
                    let sys = match n {
                        "system" => self.system,
                        "nearest_base" => self.system.and_then(|s| c.nearest_base_system(self.def, s)),
                        _ => return n,
                    };
                    sys.map_or("", |s| c.systems[s].id.as_str())
                };
                let Some(s) = c.systems.iter().position(|x| x.id == arg(0)) else { return Value::Num(0.0) };
                if id == q::CENTRE_DISTANCE {
                    return Value::Num(distance(c.systems[s].pos, c.map_centre(self.def)));
                }
                c.logistics_query(self.def, id, s, arg(1))
            }
            _ => Value::Num(0.0),
        }
    }
}

impl Campaign {
    /// A new campaign from the strategy data, at a difficulty level, with a seed (used
    /// for a generated map unless the map fixes its own, and for every roll).
    pub fn new(def: &StrategyDef, difficulty: usize, seed: u64) -> Campaign {
        let rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let systems = match &def.map.kind {
            MapKind::Fixed => def
                .map
                .systems
                .iter()
                .map(|s| StarSystem {
                    id: s.id.clone(),
                    name: s.name.clone(),
                    pos: s.pos,
                    class: s.class.clone(),
                    hidden: s.hidden,
                    planets: 0,
                })
                .collect(),
            MapKind::Generated {
                size,
                count,
                count_table,
                names,
                seed: map_seed,
                black_holes,
                black_holes_max,
                black_hole_spacing,
            } => {
                let mut r = map_seed.map_or(rng, |s| s.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
                // A count table rolls the count; the range is then that one number.
                let count = match roll_count(count_table, &mut r) {
                    Some(n) => (n, n),
                    None => *count,
                };
                let mut out = generate_map(def, *size, count, names, *black_holes, &mut r);
                if *black_hole_spacing > 0.0 {
                    place_black_holes(&mut out, (*black_holes, *black_holes_max), *black_hole_spacing, &mut r);
                }
                out
            }
        };
        let mut c = Campaign {
            notices: Vec::new(),
            hours: 0.0,
            money: def.start.money as f64,
            difficulty,
            rng,
            systems,
            bases: Vec::new(),
            known: vec![false; def.research.len()],
            progress: vec![0.0; def.research.len()],
            craft: Vec::new(),
            pilots: Vec::new(),
            recruits: Vec::new(),
            configs: Vec::new(),
            contacts: Vec::new(),
            deliveries: Vec::new(),
            next_flow: def.incomes.iter().chain(&def.expenses).map(|f| f.every as f64).collect(),
            next_raid: def.raids.iter().map(|r| r.every as f64).collect(),
            next_month: MONTH,
            score: 0.0,
            month_score: 0.0,
            flags: Vec::new(),
            salvaged: Vec::new(),
            messages: Vec::new(),
            next_contact: 1,
            logistics: Default::default(),
            story: story::StoryState::new(def),
            history: Vec::new(),
            this_month: MonthRecord::default(),
            activity: Vec::new(),
            outposts: Vec::new(),
            system_scores: Vec::new(),
            pool_scores: [0.0, 0.0],
            raid_wins: Vec::new(),
            offscreen: Vec::new(),
            aliens: Default::default(),
            autoplay_capture: false,
            battle_rules: BattleRules::default(),
        };
        for t in &def.start.research {
            if let Some(i) = def.topic(t) {
                c.known[i] = true;
            }
        }
        for b in &def.start.bases {
            let (Some(bt), Some(sys)) =
                (def.base_type(&b.base_type), c.systems.iter().position(|s| s.id == b.system).or(Some(0)))
            else {
                continue;
            };
            // The template's best available modules (the start's research counts), then the
            // start's own extras.
            let modules = c
                .template_modules(def, bt)
                .into_iter()
                .chain(b.modules.iter().filter_map(|m| def.module(m)))
                .map(|module| ModuleInst { module, ready_at: 0.0, wrecked: false })
                .collect();
            c.bases.push(Base {
                name: b.name.clone(),
                base_type: bt,
                system: sys,
                modules,
                research: None,
                jobs: Vec::new(),
                stock: Vec::new(),
                ready_at: 0.0,
                hull: def.base_types[bt].hull,
            });
        }
        if !c.bases.is_empty() {
            for (item, n) in &def.start.stock {
                if let Some(i) = def.item(item) {
                    c.add_stock(0, i, *n);
                }
            }
        }
        for sc in &def.start.craft {
            if let Some(h) = def.hull(&sc.hull) {
                for _ in 0..sc.count {
                    c.add_craft(def, h, sc.base.min(c.bases.len().saturating_sub(1)));
                }
            }
        }
        for _ in 0..def.start.pilots {
            let p = c.make_pilot(def);
            c.pilots.push(p);
        }
        // Pilots take the craft in order.
        for (k, p) in c.pilots.iter_mut().enumerate() {
            if k < c.craft.len() {
                p.craft = Some(k);
            }
        }
        c.refresh_recruits(def);
        c.reveal(def);
        c.start_outposts(def);
        if let Some(l) = &def.logistics {
            c.logistics = logistics::Logistics::new(l, c.systems.len());
        }
        c.log(format!("Campaign begins: {}", def.start.date));
        c
    }

    /// The calendar date now.
    pub fn date(&self, def: &StrategyDef) -> crate::content::strategy::Date {
        def.start.date.plus_days((self.hours / 24.0).floor() as u32)
    }

    fn log(&mut self, text: String) {
        self.messages.push(Message { hour: self.hours, text });
    }

    pub(crate) fn roll(&mut self) -> f32 {
        next_random(&mut self.rng)
    }

    /// Evaluates a number expression (optionally from one base's point of view).
    pub fn eval(&mut self, def: &StrategyDef, e: &Expr, base: Option<usize>) -> f32 {
        self.eval_at(def, e, base, None)
    }

    /// Whether a `placement:` condition holds for a candidate system. It reads the
    /// campaign without changing it: a roll inside (`random`) uses a copy of the
    /// generator, so asking (the screen does, every frame) never alters the game.
    pub fn placement_ok(&self, def: &StrategyDef, e: Option<&Expr>, system: usize) -> bool {
        let Some(e) = e else { return true };
        let cx = Cx { c: self, def, base: None, system: Some(system), rng: Cell::new(self.rng) };
        match e.eval(&cx) {
            Value::Num(n) => n != 0.0,
            Value::Bool(b) => b,
        }
    }

    /// Evaluates an expression about a candidate system (`system` in it names that one).
    fn eval_at(&mut self, def: &StrategyDef, e: &Expr, base: Option<usize>, system: Option<usize>) -> f32 {
        let cx = Cx { c: self, def, base, system, rng: Cell::new(self.rng) };
        let v = match e.eval(&cx) {
            Value::Num(n) => n,
            Value::Bool(b) => b as i32 as f32,
        };
        self.rng = cx.rng.get();
        v
    }

    /// Whether a condition holds (`None` = no condition = true).
    pub fn holds(&mut self, def: &StrategyDef, e: Option<&Expr>) -> bool {
        match e {
            None => true,
            Some(e) => self.eval(def, e, None) != 0.0,
        }
    }

    /// Items of one kind in store, all bases.
    pub fn stock_of(&self, item: usize) -> u32 {
        self.bases.iter().flat_map(|b| &b.stock).filter(|(i, _)| *i == item).map(|(_, n)| n).sum()
    }

    fn add_stock(&mut self, base: usize, item: usize, n: u32) {
        let s = &mut self.bases[base].stock;
        match s.iter_mut().find(|(i, _)| *i == item) {
            Some((_, k)) => *k += n,
            None => s.push((item, n)),
        }
    }

    fn take_stock(&mut self, base: usize, item: usize, n: u32) -> bool {
        let s = &mut self.bases[base].stock;
        match s.iter_mut().find(|(i, k)| *i == item && *k >= n) {
            Some((_, k)) => {
                *k -= n;
                s.retain(|(_, k)| *k > 0);
                true
            }
            None => false,
        }
    }

    fn add_craft(&mut self, def: &StrategyDef, hull: usize, base: usize) {
        let n = self.craft.iter().filter(|c| c.hull == hull).count() + 1;
        self.craft.push(Craft {
            route: Vec::new(),
            name: format!("{}-{n}", def.hulls[hull].id.to_uppercase()),
            hull,
            base,
            fit: Vec::new(),
            away: None,
            condition: None,
        });
    }

    /// A name nobody bears, while there are any: put together from the rules' parts, or
    /// from their list of names, else a number.
    fn pilot_name(&mut self, def: &StrategyDef) -> String {
        let rules = def.pilots.as_ref();
        let borne = |c: &Campaign, n: &str| c.pilots.iter().chain(&c.recruits).any(|p| p.name == n);
        if let Some((pattern, parts)) = rules.and_then(|r| Some((r.name.as_deref()?, &r.name_parts))) {
            // Two of a name are rare with whole lists: a few tries are enough.
            for _ in 0..8 {
                let mut name = pattern.to_string();
                for (part, list) in parts {
                    let pick = (self.roll() * list.len() as f32) as usize;
                    let word = list.get(pick.min(list.len().saturating_sub(1))).map_or("", String::as_str);
                    name = name.replace(&format!("{{{part}}}"), word);
                }
                // (Without the player's data its lists are empty.)
                if !parts.iter().any(|(_, list)| list.is_empty()) && !borne(self, &name) {
                    return name;
                }
            }
        }
        let names = rules.map(|p| p.names.as_slice()).unwrap_or(&[]);
        let mut free: Vec<&String> = names.iter().filter(|n| !borne(self, n)).collect();
        if free.is_empty() {
            free = names.iter().collect();
        }
        let pick = (self.roll() * free.len() as f32) as usize;
        match free.get(pick.min(free.len().saturating_sub(1))) {
            Some(n) => n.to_string(),
            // No list: the first number nobody has.
            None => {
                let first = self.pilots.len() + self.recruits.len() + 1;
                (first..).map(|n| format!("Pilot {n}")).find(|n| !borne(self, n)).unwrap_or_default()
            }
        }
    }

    fn make_pilot(&mut self, def: &StrategyDef) -> Pilot {
        let rules = def.pilots.as_ref();
        let name = self.pilot_name(def);
        let ranges: Vec<[f32; 2]> = rules.map(|p| p.stats.iter().map(|(_, r)| *r).collect()).unwrap_or_default();
        let mut stats: Vec<f32> = ranges.iter().map(|[lo, hi]| (lo + (hi - lo) * self.roll()).round()).collect();
        // The original's generator (`pilots.generate`): a starting rank, and the rank's
        // bonus on some stats (some scaled by another stat, truncated), up to the maximum.
        let (mut experience, mut rank) = (0.0, 0);
        if let Some((r, g)) = rules.and_then(|r| r.generate.as_ref().map(|g| (r, g))) {
            rank = crate::content::behaviour::HealthRoll {
                base: [0.0; 2],
                per_rank: [0.0; 2],
                rank_roll: g.rank_roll.clone(),
            }
            .rank(self.roll());
            experience = r.ranks.get(rank.min(r.ranks.len().saturating_sub(1))).map_or(0.0, |(_, need)| *need);
            let index = |name: &str| r.stats.iter().position(|(n, _)| n == name);
            for (stat, add, times) in &g.bonus {
                let Some(k) = index(stat) else { continue };
                let mut b = add.get(rank).copied().unwrap_or(0.0);
                if let Some(t) = times.as_deref().and_then(index) {
                    b = (stats[t] / 100.0 * b).trunc();
                }
                stats[k] = (stats[k] + b).min(r.ceiling(k));
            }
        }
        let max_health = match rules.and_then(|r| r.health.as_ref()) {
            Some(h) => h.max.health(rank, self.roll(), self.roll()),
            None => 0.0,
        };
        Pilot {
            face: face_of(&name, rules.map_or(&[], |r| &r.names)),
            name,
            stats,
            experience,
            kills: 0,
            missions: 0,
            state: PilotState::Ready,
            craft: None,
            training: false,
            health: max_health,
            max_health,
            trained: 0.0,
        }
    }

    /// A pilot's month of pay: the flat `salary`, or the original's table (base plus a
    /// twelfth of the year's rank and bracket bonuses).
    pub fn salary(def: &StrategyDef, p: &Pilot) -> f32 {
        let Some(r) = def.pilots.as_ref() else { return 0.0 };
        let Some(t) = &r.salary_table else { return r.salary };
        let mut year = t.rank.get(Self::rank(def, p)).copied().unwrap_or(0.0);
        for (stat, list) in &t.brackets {
            if let Some(k) = r.stats.iter().position(|(n, _)| n == stat) {
                year += crate::content::strategy::SalaryTable::bracket(list, p.stats.get(k).copied().unwrap_or(0.0));
            }
        }
        year += crate::content::strategy::SalaryTable::bracket(&t.kills, p.kills as f32);
        year += crate::content::strategy::SalaryTable::bracket(&t.max_health, p.max_health);
        t.base + year / 12.0
    }

    /// The pilot record the craft `k`'s pilot flies a battle with: the stats the sim
    /// reads (by name: accuracy, intelligence, flying, bravery, stamina), the rank and,
    /// with `pilots.health`, the health. `None` when nobody flies it.
    pub fn battle_pilot(&self, def: &StrategyDef, k: usize) -> Option<crate::content::behaviour::PilotStats> {
        let p = self.pilots.iter().find(|p| p.craft == Some(k))?;
        let r = def.pilots.as_ref()?;
        let n = crate::content::behaviour::PilotStats::NONE;
        let stat = |name: &str, d: f32| {
            r.stats.iter().position(|(s, _)| s == name).and_then(|i| p.stats.get(i)).copied().unwrap_or(d)
        };
        Some(crate::content::behaviour::PilotStats {
            accuracy: stat("accuracy", n.accuracy),
            intelligence: stat("intelligence", n.intelligence),
            flying: stat("flying", n.flying),
            bravery: stat("bravery", n.bravery),
            stamina: stat("stamina", n.stamina),
            psionics: r.stats.iter().position(|(s, _)| s == "psionics").and_then(|i| p.stats.get(i)).copied(),
            grade: Some(0),
            rank: Some(Self::rank(def, p).min(255) as u8),
            health: r.health.is_some().then_some(p.health),
        })
    }

    /// The craft `k`'s pilot comes back from a battle with `health` (call before
    /// [`Campaign::battle_result`]): below 0 they are dead; grounded while hurt.
    pub fn pilot_back(&mut self, def: &StrategyDef, k: usize, health: f32) {
        let Some(h) = def.pilots.as_ref().and_then(|r| r.health.as_ref()) else { return };
        let Some(i) = self.pilots.iter().position(|p| p.craft == Some(k)) else { return };
        let p = &mut self.pilots[i];
        p.health = health.min(p.max_health);
        if health < 0.0 {
            p.state = PilotState::Dead;
            p.craft = None;
            let t = format!("{} was killed", p.name);
            self.log(t);
        } else if p.health < h.fly_from * p.max_health {
            p.state = PilotState::Injured(self.hours + 24.0 * ((p.max_health - p.health) / h.per_day.max(0.01)) as f64);
            let t = format!("{} is injured", p.name);
            self.log(t);
        }
    }

    fn refresh_recruits(&mut self, def: &StrategyDef) {
        let n = def.pilots.as_ref().map_or(0, |p| p.pool);
        // One at a time, so that each sees the names of those before.
        self.recruits.clear();
        for _ in 0..n {
            let p = self.make_pilot(def);
            self.recruits.push(p);
        }
    }

    /// A pilot's rank (index into `def.pilots.ranks`) from their experience.
    pub fn rank(def: &StrategyDef, p: &Pilot) -> usize {
        def.pilots.as_ref().map_or(0, |r| r.ranks.iter().rposition(|(_, need)| p.experience >= *need).unwrap_or(0))
    }

    // --- Effects of working modules ------------------------------------------------

    /// The sum of a named effect over a base's finished modules.
    pub fn effect(&self, def: &StrategyDef, base: usize, name: &str) -> f32 {
        let b = &self.bases[base];
        if b.ready_at > self.hours {
            return 0.0;
        }
        b.modules
            .iter()
            .filter(|m| m.working(self.hours))
            .flat_map(|m| &def.modules[m.module].effects)
            .filter(|(k, _)| k == name)
            .map(|(_, v)| v)
            .sum()
    }

    /// Moves job `j` of a base's manufacturing queue one place up (the first job is the
    /// one being worked on).
    pub fn raise_job(&mut self, base: usize, j: usize) -> Result<(), String> {
        let jobs = &mut self.bases.get_mut(base).ok_or("no such base")?.jobs;
        if j == 0 || j >= jobs.len() {
            return Err("already first".into());
        }
        jobs.swap(j - 1, j);
        Ok(())
    }

    /// Cancels job `j`: the units not yet started are not made (and not paid for); the
    /// one being worked on is finished first if it has been paid.
    pub fn cancel_job(&mut self, base: usize, j: usize) -> Result<(), String> {
        let jobs = &mut self.bases.get_mut(base).ok_or("no such base")?.jobs;
        let job = jobs.get_mut(j).ok_or("no such job")?;
        if job.started && job.count > 1 {
            job.count = 1; // keep the paid unit
        } else if !job.started {
            jobs.remove(j);
        } else {
            return Err("the last unit is already under way".into());
        }
        Ok(())
    }

    /// Pilots the bases can house: each base type's `quarters` plus `quarters` modules.
    pub fn quarters(&self, def: &StrategyDef) -> u32 {
        (0..self.bases.len())
            .map(|b| def.base_types[self.bases[b].base_type].quarters + self.effect(def, b, "quarters"))
            .sum::<f32>() as u32
    }

    /// A base's store capacity — its base type's hub `storage` plus its `storage`
    /// modules — and what its store holds now (item `size`s). `None`: no limit (a base
    /// type without hub storage has none; its modules then only add room elsewhere).
    pub fn storage(&self, def: &StrategyDef, base: usize) -> (Option<f32>, f32) {
        let hub = def.base_types[self.bases[base].base_type].storage;
        let used = self.bases[base].stock.iter().map(|(i, n)| def.items[*i].size * *n as f32).sum();
        let cap = (hub > 0.0).then(|| hub + self.effect(def, base, "storage"));
        (cap, used)
    }

    /// Dismantles module `m` of base `base`: half its cost back (`economy.dismantle`
    /// refund share), the slot free again.
    pub fn dismantle_module(&mut self, def: &StrategyDef, base: usize, m: usize) -> Result<(), String> {
        let b = self.bases.get_mut(base).ok_or("no such base")?;
        if m >= b.modules.len() {
            return Err("no such module".into());
        }
        // Not below what the module houses: craft in the hangar, pilots in quarters, the
        // store's contents. (A wreck or a module still building houses nothing.)
        let md = &def.modules[b.modules[m].module];
        let working = b.modules[m].working(self.hours);
        let wreck = b.modules[m].wrecked;
        let effect =
            |k: &str| md.effects.iter().filter(|(e, _)| e == k).map(|(_, v)| *v).sum::<f32>() * working as i32 as f32;
        let craft_here = self.craft.iter().filter(|c| c.base == base).count() as f32;
        if effect("hangar") > 0.0 && (self.hangar(def, base) as f32 - effect("hangar")) < craft_here {
            return Err(format!("{} houses craft that would have nowhere to go", md.name));
        }
        let living = self.pilots.iter().filter(|p| p.state != PilotState::Dead).count() as f32;
        if effect("quarters") > 0.0
            && self.quarters(def) as f32 > 0.0
            && (self.quarters(def) as f32 - effect("quarters")) < living
        {
            return Err(format!("{} houses pilots who would have nowhere to sleep", md.name));
        }
        if let (Some(cap), used) = self.storage(def, base) {
            if effect("storage") > 0.0 && used > cap - effect("storage") + 1e-3 {
                return Err(format!("{} holds stock that would have nowhere to go", md.name));
            }
        }
        let b = &mut self.bases[base];
        let gone = b.modules.remove(m);
        let md = &def.modules[gone.module];
        // A wreck is cleared for nothing.
        let refund = if wreck { 0.0 } else { md.cost as f64 * def.dismantle_refund as f64 };
        self.money += refund;
        let t = format!("{}: {} dismantled ({refund:.0} back)", self.bases[base].name, md.name);
        self.log(t);
        Ok(())
    }

    /// Room left in a base's store for new orders (item `size`s): its capacity less what
    /// it holds, what is on its way (deliveries, including those waiting for room) and
    /// the item being made. `None`: the base's store has no limit.
    pub fn room(&self, def: &StrategyDef, base: usize) -> Option<f32> {
        let (cap, _) = self.storage(def, base);
        cap?;
        let inbound: f32 = self
            .deliveries
            .iter()
            .filter(|d| d.base == base)
            .filter_map(|d| match d.product {
                Product::Item(i) => Some(def.items[i].size * d.count as f32),
                Product::Hull(_) | Product::Pilot(_) => None,
            })
            .sum();
        Some(self.store_free(def, base) - inbound)
    }

    /// Room in a base's store for something arriving now: its capacity less what it
    /// holds and the item being made (which has its place kept). Unlimited: `f32::MAX`.
    fn store_free(&self, def: &StrategyDef, base: usize) -> f32 {
        let (Some(cap), used) = self.storage(def, base) else { return f32::MAX };
        let making: f32 = self.bases[base]
            .jobs
            .iter()
            .filter(|j| j.started)
            .filter_map(|j| match j.product {
                Product::Item(i) => Some(def.items[i].size),
                Product::Hull(_) | Product::Pilot(_) => None,
            })
            .sum();
        cap - used - making
    }

    /// The modules a new base of a type comes with: each `template` entry that names a
    /// module is that module; one that names a module **group** is the best module of
    /// that group available now (the costliest, as fitting picks the costliest item),
    /// and is left out while none is.
    pub fn template_modules(&mut self, def: &StrategyDef, base_type: usize) -> Vec<usize> {
        let mut out = Vec::new();
        for entry in &def.base_types[base_type].template {
            if let Some(m) = def.module(entry) {
                out.push(m);
                continue;
            }
            let best = (0..def.modules.len())
                .filter(|&m| def.modules[m].group == *entry)
                .filter(|&m| self.available(def, &format!("modules.{}", def.modules[m].id)))
                // `max_by` keeps the last of equals: a later (newer) module wins a tie.
                .max_by(|&a, &b| def.modules[a].cost.total_cmp(&def.modules[b].cost));
            out.extend(best);
        }
        out
    }

    /// A craft's map speed, map units an hour (RQ-S-22): with `speed_by_mass` and a hull
    /// `mass`, the band of its mass (hull + fitted items, a missile's per round) × 3600 ×
    /// its fitted engines' best `strategic_factor`; else the hull's `speed`.
    pub fn craft_speed(&self, def: &StrategyDef, k: usize) -> f32 {
        let cr = &self.craft[k];
        let hull = &def.hulls[cr.hull];
        if def.speed_by_mass.is_empty() || hull.mass <= 0.0 {
            return hull.speed;
        }
        let fitted = cr.fit.iter().map(|(_, i)| &def.items[*i]);
        let mass = hull.mass + fitted.clone().map(|it| it.mass * it.rounds.max(1) as f32).sum::<f32>();
        let factor = fitted.map(|it| it.strategic_factor).fold(1.0f32, f32::max);
        speed_band(&def.speed_by_mass, mass) * 3600.0 * factor
    }

    /// The map's centre: a generated map's middle (the original's (30000, 30000) on its
    /// 60,000-unit map), else the middle of the systems' bounding box.
    pub fn map_centre(&self, def: &StrategyDef) -> [f32; 2] {
        if let MapKind::Generated { size, .. } = &def.map.kind {
            return [size[0] / 2.0, size[1] / 2.0];
        }
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for s in &self.systems {
            for k in 0..2 {
                lo[k] = lo[k].min(s.pos[k]);
                hi[k] = hi[k].max(s.pos[k]);
            }
        }
        if self.systems.is_empty() {
            return [0.0, 0.0];
        }
        [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
    }

    /// The price of a new base of `base_type` (RQ-S-08): `price_share` × (`hub_cost` + the
    /// template's modules as they would be chosen now), or the type's `cost`.
    pub fn base_price(&mut self, def: &StrategyDef, base_type: usize) -> f64 {
        let bt = &def.base_types[base_type];
        if bt.price_share <= 0.0 {
            return bt.cost as f64;
        }
        let (share, hub) = (bt.price_share, bt.hub_cost);
        let modules: f32 = self.template_modules(def, base_type).iter().map(|&m| def.modules[m].cost).sum();
        (share * (hub + modules)) as f64
    }

    /// A raid wrecks module `m` of base `base`: it stops working, and what it held that
    /// now has no room is lost, as its `on_destroyed` says (craft, pilots, stock).
    fn wreck_module(&mut self, def: &StrategyDef, base: usize, m: usize, events: &mut Vec<Event>) {
        self.bases[base].modules[m].wrecked = true;
        let md = &def.modules[self.bases[base].modules[m].module];
        let mut lost = Vec::new();
        for loss in &md.on_destroyed {
            match loss {
                Loss::Craft => {
                    // Craft at home beyond the hangar's room, newest first; their pilots
                    // eject, injured.
                    let room = self.hangar(def, base) as usize;
                    let heal = def.pilots.as_ref().map_or(14.0, |p| p.heal_days) as f64 * 24.0;
                    loop {
                        let home: Vec<usize> = (0..self.craft.len())
                            .filter(|&k| self.craft[k].base == base && self.craft[k].away.is_none())
                            .collect();
                        let Some(&k) = home.last().filter(|_| home.len() > room) else { break };
                        for p in self.pilots.iter_mut().filter(|p| p.craft == Some(k)) {
                            p.state = PilotState::Injured(self.hours + heal);
                        }
                        lost.push(self.craft[k].name.clone());
                        self.remove_craft(k);
                    }
                }
                Loss::Pilots => {
                    // Quarters are shared by the whole roster; those without a craft go
                    // first, the newest first. (No quarters anywhere: no limit, no loss.)
                    let room = self.quarters(def) as usize;
                    while room > 0 && self.pilots.iter().filter(|p| p.state != PilotState::Dead).count() > room {
                        let living: Vec<usize> =
                            (0..self.pilots.len()).filter(|&p| self.pilots[p].state != PilotState::Dead).collect();
                        let p = living
                            .iter()
                            .rev()
                            .find(|&&p| self.pilots[p].craft.is_none())
                            .or(living.last())
                            .copied()
                            .expect("more living pilots than a positive room, so at least one");
                        self.pilots[p].state = PilotState::Dead;
                        self.pilots[p].craft = None;
                        lost.push(self.pilots[p].name.clone());
                    }
                }
                Loss::Stock => {
                    // Whole units from the end of the store until it fits.
                    while let (Some(cap), used) = self.storage(def, base) {
                        if used <= cap + 1e-3 {
                            break;
                        }
                        let Some(&(item, _)) = self.bases[base].stock.last() else { break };
                        self.take_stock(base, item, 1);
                        lost.push(def.items[item].name.clone());
                    }
                }
            }
        }
        let mut t = format!("{}: {} wrecked", self.bases[base].name, md.name);
        if !lost.is_empty() {
            lost.dedup();
            t += &format!("; lost: {}", lost.join(", "));
        }
        self.log(t.clone());
        events.push(Event::Notice(t, NoticeKind::Damage));
    }

    /// Repairs a wrecked module: `economy.repair` (50 %) of its cost now, and the same
    /// share of its build time before it works again.
    pub fn repair_module(&mut self, def: &StrategyDef, base: usize, m: usize) -> Result<(), String> {
        let b = self.bases.get(base).ok_or("no such base")?;
        let inst = b.modules.get(m).ok_or("no such module")?;
        let md = &def.modules[inst.module];
        if !inst.wrecked {
            return Err(format!("{} is not damaged", md.name));
        }
        let cost = md.cost as f64 * def.repair_share as f64;
        if self.money < cost {
            return Err(format!("repairing {} costs {cost:.0}; there is {:.0}", md.name, self.money));
        }
        self.money -= cost;
        let start = self.hours.max(b.ready_at);
        let inst = &mut self.bases[base].modules[m];
        inst.wrecked = false;
        inst.ready_at = start + (md.build_time * def.repair_share) as f64;
        let t = format!("{}: repairing {} ({cost:.0})", self.bases[base].name, md.name);
        self.log(t);
        Ok(())
    }

    /// Dismantles a whole base. Its hub and working modules refund `economy.dismantle`
    /// (50 %) of their cost. Its craft move to the other bases with hangar room, nearest
    /// first, and the rest are sold at the same share of their hull's cost. Its store
    /// moves to the nearest base with room, and the rest is sold. Deliveries and convoys
    /// bound for it go to the nearest base. Its queue and research stop (research keeps
    /// its progress). The last base cannot be dismantled, and neither can one whose
    /// quarters house pilots who would have nowhere else to sleep.
    pub fn dismantle_base(&mut self, def: &StrategyDef, base: usize) -> Result<(), String> {
        if base >= self.bases.len() {
            return Err("no such base".into());
        }
        if self.bases.len() == 1 {
            return Err("you cannot dismantle your last base".into());
        }
        if let Some(c) = self.craft.iter().find(|c| c.base == base && c.away.is_some()) {
            return Err(format!("{} is still out", c.name));
        }
        let own_quarters = def.base_types[self.bases[base].base_type].quarters + self.effect(def, base, "quarters");
        let total = self.quarters(def) as f32;
        let living = self.pilots.iter().filter(|p| p.state != PilotState::Dead).count() as f32;
        if total > 0.0 && total - own_quarters < living {
            return Err(format!("{}'s quarters house pilots who would have nowhere to sleep", self.bases[base].name));
        }
        let name = self.bases[base].name.clone();
        let here = self.systems[self.bases[base].system].pos;
        // The other bases, nearest first.
        let mut others: Vec<usize> = (0..self.bases.len()).filter(|&b| b != base).collect();
        others.sort_by(|&a, &b| {
            distance(self.systems[self.bases[a].system].pos, here)
                .total_cmp(&distance(self.systems[self.bases[b].system].pos, here))
        });
        let nearest = others[0]; // there are at least two bases (checked above)
        let share = def.dismantle_refund as f64;
        let bt = &def.base_types[self.bases[base].base_type];
        // What the hub itself cost: its share of a price made up of parts, else the price.
        let hub = if bt.price_share > 0.0 { bt.hub_cost * bt.price_share } else { bt.cost };
        let mut refund = hub as f64 * share;
        refund += self.bases[base]
            .modules
            .iter()
            .filter(|m| !m.wrecked)
            .map(|m| def.modules[m.module].cost as f64 * share)
            .sum::<f64>();
        // Craft: rehoused where there is hangar room, else sold.
        let mut sold = 0;
        let mut k = 0;
        while k < self.craft.len() {
            if self.craft[k].base != base {
                k += 1;
                continue;
            }
            let to = others.iter().copied().find(|&b| {
                (self.craft.iter().filter(|c| c.base == b).count() as u32) < self.hangar(def, b)
                    || def.base_types[self.bases[b].base_type].hangar + self.effect(def, b, "hangar") <= 0.0
            });
            match to {
                Some(b) => {
                    self.craft[k].base = b;
                    k += 1;
                }
                None => {
                    refund += def.hulls[self.craft[k].hull].cost as f64 * share;
                    sold += 1;
                    self.remove_craft(k);
                }
            }
        }
        // Stock: to the nearest base with room, else sold.
        let mut sales = 0.0;
        for (item, n) in std::mem::take(&mut self.bases[base].stock) {
            let mut left = n;
            for &b in &others {
                let size = def.items[item].size;
                let fits = if size > 0.0 {
                    ((self.store_free(def, b) + 1e-3) / size).floor().clamp(0.0, left as f32) as u32
                } else {
                    left
                };
                if fits > 0 {
                    self.add_stock(b, item, fits);
                    left -= fits;
                }
                if left == 0 {
                    break;
                }
            }
            sales += def.items[item].sell_price as f64 * left as f64;
        }
        refund += sales;
        // Everything that names bases by index: point it away from `base`, and move the
        // indices after it down by one (the base is removed from the list at the end).
        let after = |b: usize| if b > base { b - 1 } else { b };
        let to_nearest = after(nearest);
        for c in &mut self.craft {
            c.base = after(c.base);
        }
        for d in &mut self.deliveries {
            d.base = if d.base == base { to_nearest } else { after(d.base) };
        }
        for c in &mut self.contacts {
            c.target_base = c.target_base.filter(|b| *b != base).map(after);
        }
        for h in &mut self.aliens.hunts {
            h.base = if h.base == base { to_nearest } else { after(h.base) };
        }
        let lg = &mut self.logistics;
        if base < lg.base_goods.len() {
            let goods = lg.base_goods.remove(base);
            if let Some(dest) = lg.base_goods.get_mut(to_nearest) {
                for (g, a) in goods {
                    match dest.iter_mut().find(|(x, _)| *x == g) {
                        Some((_, have)) => *have += a,
                        None => dest.push((g, a)),
                    }
                }
            }
        }
        lg.orders.retain(|o| o.to != logistics::Dest::Base(base));
        let redirect = |d: &mut logistics::Dest| {
            if let logistics::Dest::Base(b) = d {
                *b = if *b == base { to_nearest } else { after(*b) };
            }
        };
        for o in &mut lg.orders {
            redirect(&mut o.to);
        }
        for cv in &mut lg.convoys {
            redirect(&mut cv.to);
        }
        self.bases.remove(base);
        self.money += refund;
        let mut t = format!("{name} dismantled ({refund:.0} back)");
        if sold > 0 {
            t += &format!("; {sold} craft sold for want of hangar room");
        }
        self.log(t);
        Ok(())
    }

    /// Stores holding more than their capacity: each base and facility over its limit,
    /// as `"<place>: <used> of <capacity>"`. The soak checks this stays empty (a wreck
    /// without `on_destroyed: [stock]` may leave a store over its limit; nothing more
    /// is stored there until it fits again).
    pub fn over_capacity(&self, def: &StrategyDef) -> Vec<String> {
        let mut out = Vec::new();
        for b in 0..self.bases.len() {
            if let (Some(cap), used) = self.storage(def, b) {
                if used > cap + 1e-3 {
                    out.push(format!("{}: {used:.1} of {cap:.1}", self.bases[b].name));
                }
            }
        }
        if let Some(l) = def.logistics.as_ref() {
            for f in &self.logistics.facilities {
                let cap = l.facility_types[f.ftype].storage;
                let used: f32 = f.store.iter().map(|(_, a)| a).sum();
                if used > cap + 1e-3 {
                    let at = &self.systems[f.system].name;
                    out.push(format!("{} at {at}: {used:.1} of {cap:.1}", l.facility_types[f.ftype].name));
                }
            }
        }
        out
    }

    /// A base's sensor range: the hub's plus its sensor modules'.
    pub fn sensor_range(&self, def: &StrategyDef, base: usize) -> f32 {
        let hub = if self.bases[base].ready_at <= self.hours {
            def.base_types[self.bases[base].base_type].sensor_range
        } else {
            0.0
        };
        hub + self.effect(def, base, "sensor_range")
    }

    /// Craft a base can house.
    pub fn hangar(&self, def: &StrategyDef, base: usize) -> u32 {
        (def.base_types[self.bases[base].base_type].hangar + self.effect(def, base, "hangar")) as u32
    }

    /// Whether `what` (`items.x`, `hulls.x`, `modules.x`, `base_types.x`) is available:
    /// its own `requires` holds and, if a topic unlocks it, that topic is researched.
    pub fn available(&mut self, def: &StrategyDef, what: &str) -> bool {
        if let Some(t) = def.unlocked_by(what) {
            if !self.known[t] {
                return false;
            }
        }
        let req = match what.split_once('.') {
            Some(("items", x)) => def.item(x).and_then(|i| def.items[i].requires.clone()),
            Some(("hulls", x)) => def.hull(x).and_then(|i| def.hulls[i].requires.clone()),
            Some(("modules", x)) => def.module(x).and_then(|i| def.modules[i].requires.clone()),
            _ => None,
        };
        self.holds(def, req.as_ref())
    }

    /// Topics that can be researched now (prerequisites met, not yet known).
    pub fn researchable(&mut self, def: &StrategyDef) -> Vec<usize> {
        // A hidden topic waits for its discovery (an event's `discover`). (Collected
        // first: `holds` below needs `self` mutably, for its random rolls.)
        let shown: Vec<bool> = def
            .research
            .iter()
            .map(|r| !r.hidden || self.flags.iter().any(|f| f.strip_prefix("discovered.") == Some(r.id.as_str())))
            .collect();
        (0..def.research.len())
            .filter(|&t| shown[t])
            .filter(|&t| {
                !self.known[t] && self.holds(def, def.research[t].requires.as_ref()) && self.artefact_open(def, t)
            })
            // Station-only topics are researched at research stations, not at bases.
            .filter(|&t| !def.logistics.as_ref().is_some_and(|l| l.station_topics.get(t).is_some_and(|s| s.is_some())))
            .collect()
    }

    // --- Orders ---------------------------------------------------------------------

    /// The research units a base does an hour (`research_model.rate`).
    pub fn research_rate(&mut self, def: &StrategyDef, base: usize) -> f32 {
        self.eval(def, &def.research_model.rate, Some(base)).max(0.0)
    }

    /// Sets a base researching a topic. Switching away may lose the old topic's
    /// progress (`research_model.switching`).
    pub fn start_research(&mut self, def: &StrategyDef, base: usize, topic: usize) -> Result<(), String> {
        if !self.researchable(def).contains(&topic) {
            return Err(format!("{} cannot be researched now", def.research[topic].name));
        }
        if let Some(old) = self.bases[base].research.filter(|o| *o != topic) {
            if def.research_model.switching_loses
                && !self.bases.iter().enumerate().any(|(i, b)| i != base && b.research == Some(old))
            {
                self.progress[old] = 0.0;
            }
        }
        self.bases[base].research = Some(topic);
        Ok(())
    }

    /// Orders a module built at a base (paid now; ready after its build time).
    pub fn build_module(&mut self, def: &StrategyDef, base: usize, module: usize) -> Result<(), String> {
        let m = &def.modules[module];
        if !self.available(def, &format!("modules.{}", m.id)) {
            return Err(format!("{} is not available yet", m.name));
        }
        let bt = &def.base_types[self.bases[base].base_type];
        if let Some((_, limit)) = bt.limits.iter().find(|(g, _)| *g == m.group) {
            let have = self.bases[base].modules.iter().filter(|x| def.modules[x.module].group == m.group).count();
            if have as u32 >= *limit {
                return Err(format!(
                    "{} already has the most {} modules it can hold ({limit})",
                    self.bases[base].name, m.group
                ));
            }
        }
        if self.money < m.cost as f64 {
            return Err(format!("{} costs {:.0}; there is {:.0}", m.name, m.cost, self.money));
        }
        self.money -= m.cost as f64;
        let start = self.hours.max(self.bases[base].ready_at);
        self.bases[base].modules.push(ModuleInst { module, ready_at: start + m.build_time as f64, wrecked: false });
        Ok(())
    }

    /// Orders a new base built in a system.
    pub fn build_base(&mut self, def: &StrategyDef, base_type: usize, system: usize, name: &str) -> Result<(), String> {
        let bt = &def.base_types[base_type];
        if self.bases.iter().any(|b| b.system == system) {
            return Err(format!("There is already a base at {}", self.systems[system].name));
        }
        if self.bases.iter().filter(|b| b.base_type == base_type).count() as u32 >= bt.max_bases {
            return Err(format!("At most {} {} bases", bt.max_bases, bt.name));
        }
        if !self.placement_ok(def, bt.placement.as_ref(), system) {
            return Err(format!("{} cannot be built at {}", bt.name, self.systems[system].name));
        }
        let price = self.base_price(def, base_type);
        if self.money < price {
            return Err(format!("A {} base costs {price:.0}; there is {:.0}", bt.name, self.money));
        }
        self.money -= price;
        let ready_at = self.hours + bt.build_time as f64;
        let modules = self
            .template_modules(def, base_type)
            .into_iter()
            .map(|module| ModuleInst { module, ready_at, wrecked: false })
            .collect();
        self.bases.push(Base {
            name: name.to_string(),
            base_type,
            system,
            modules,
            research: None,
            jobs: Vec::new(),
            stock: Vec::new(),
            ready_at,
            hull: bt.hull,
        });
        Ok(())
    }

    /// Buys products for a base: paid now, delivered after `def.delivery` hours.
    pub fn buy(&mut self, def: &StrategyDef, base: usize, product: Product, count: u32) -> Result<(), String> {
        let (what, cost) = match product {
            Product::Item(i) => (format!("items.{}", def.items[i].id), def.items[i].cost),
            Product::Hull(h) => (format!("hulls.{}", def.hulls[h].id), def.hulls[h].cost),
            Product::Pilot(_) => return Err("pilots are hired, not bought".into()),
        };
        if !self.available(def, &what) {
            return Err("not available yet".into());
        }
        let total = cost as f64 * count as f64;
        if self.money < total {
            return Err(format!("costs {total:.0}; there is {:.0}", self.money));
        }
        if let (Product::Item(i), Some(room)) = (product, self.room(def, base)) {
            if def.items[i].size * count as f32 > room + 1e-3 {
                let (cap, used) = self.storage(def, base);
                return Err(format!(
                    "no room in store: {used:.0} of {:.0} used, {:.0} more on its way",
                    cap.unwrap_or(0.0),
                    cap.unwrap_or(0.0) - used - room
                ));
            }
        }
        self.money -= total;
        self.deliveries.push(Delivery {
            product,
            base,
            count,
            arrive_at: if def.shipments.is_some() { QUEUED } else { self.hours + def.delivery as f64 },
            held: false,
            from_parts: false,
        });
        Ok(())
    }

    /// Sells items from a base's store at their sale price.
    pub fn sell(&mut self, def: &StrategyDef, base: usize, item: usize, count: u32) -> Result<(), String> {
        if !self.take_stock(base, item, count) {
            return Err("not that many in store".into());
        }
        self.money += def.items[item].sell_price as f64 * count as f64;
        Ok(())
    }

    /// Queues manufacture at a base (the cost is paid as each unit starts).
    pub fn manufacture(&mut self, def: &StrategyDef, base: usize, product: Product, count: u32) -> Result<(), String> {
        let (what, work) = match product {
            Product::Item(i) => (format!("items.{}", def.items[i].id), def.items[i].prod_time),
            Product::Hull(h) => (format!("hulls.{}", def.hulls[h].id), def.hulls[h].prod_time),
            Product::Pilot(_) => return Err("pilots are hired, not made".into()),
        };
        if work <= 0.0 {
            return Err("this can only be bought".into());
        }
        if !self.available(def, &what) {
            return Err("not available yet".into());
        }
        self.bases[base].jobs.push(Job { product, left: work, count, started: false });
        Ok(())
    }

    /// Hires a recruit.
    pub fn hire(&mut self, def: &StrategyDef, recruit: usize) -> Result<(), String> {
        let fee = def.pilots.as_ref().map_or(0.0, |p| p.recruit_fee) as f64;
        if recruit >= self.recruits.len() {
            return Err("no such recruit".into());
        }
        // Quarters (the base types' and `quarters` modules'): room for this many pilots.
        // A campaign that gives no quarters at all has no limit.
        let room = self.quarters(def);
        let living = self.pilots.iter().filter(|p| p.state != PilotState::Dead).count() as u32;
        if room > 0 && living >= room {
            return Err(format!("no quarters: room for {room} pilots"));
        }
        if self.money < fee {
            return Err(format!("hiring costs {fee:.0}"));
        }
        self.money -= fee;
        let mut p = self.recruits.remove(recruit);
        // With outpost freighters (`shipments:`) a hire travels like any shipment: loaded
        // at an outpost (one cargo unit), flown to the base (unknowns §2.1, RQ-S-21).
        if def.shipments.is_some() && !self.bases.is_empty() {
            p.state = PilotState::Arriving;
            self.log(format!("{} is hired and on the way", p.name));
            self.pilots.push(p);
            let k = self.pilots.len() - 1;
            self.deliveries.push(Delivery {
                product: Product::Pilot(k),
                base: 0,
                count: 1,
                arrive_at: QUEUED,
                held: false,
                from_parts: false,
            });
            return Ok(());
        }
        self.log(format!("{} joins the roster", p.name));
        self.pilots.push(p);
        Ok(())
    }

    /// Sends craft from their bases to intercept a contact.
    pub fn intercept(&mut self, def: &StrategyDef, contact: u32, craft: &[usize]) -> Result<(), String> {
        let Some(c) = self.contacts.iter().find(|c| c.id == contact) else { return Err("no such contact".into()) };
        if !c.detected {
            return Err("not detected".into());
        }
        let target = c.pos;
        let mut sent = 0;
        for &k in craft {
            if self.craft.get(k).is_some_and(|c| c.away.is_none())
                && self.pilots.iter().any(|p| p.craft == Some(k) && p.state == PilotState::Ready)
            {
                let home_sys = self.bases[self.craft[k].base].system;
                let home = self.systems[home_sys].pos;
                self.craft[k].away = Some((contact, home));
                // X-COM activity: one mission launched, at its launch point (§14.7).
                if sent == 0 {
                    self.count_activity(def, home, 1);
                }
                // On a lane map, along the lanes to the system nearest the contact.
                if def.map.travel == Travel::Lanes {
                    let to = self.nearest_system(target);
                    self.craft[k].route = self.lane_route(def, home_sys, to);
                }
                sent += 1;
            }
        }
        if sent == 0 {
            return Err("no ready craft with a pilot".into());
        }
        Ok(())
    }

    /// The craft out together with craft `k`: those from its base with the same target.
    pub fn squadron(&self, k: usize) -> Vec<usize> {
        let Some(Craft { away: Some((id, _)), base, .. }) = self.craft.get(k) else { return Vec::new() };
        let same = |c: &Craft| c.base == *base && c.away.is_some_and(|(other, _)| other == *id);
        (0..self.craft.len()).filter(|&j| same(&self.craft[j])).collect()
    }

    /// Orders craft `k`'s squadron home.
    pub fn recall(&mut self, def: &StrategyDef, k: usize) -> Result<(), String> {
        let (squad, id) = self.at_large(k)?;
        if id == u32::MAX {
            return Err("already on the way home".into());
        }
        for j in squad {
            let home = self.bases[self.craft[j].base].system;
            self.turn(def, j, u32::MAX, home);
        }
        self.drop_empty_assault(id);
        Ok(())
    }

    /// Orders craft `k`'s squadron after another contact, from where it is.
    pub fn redirect(&mut self, def: &StrategyDef, k: usize, contact: u32) -> Result<(), String> {
        let (squad, id) = self.at_large(k)?;
        let Some(c) = self.contacts.iter().find(|c| c.id == contact) else { return Err("no such contact".into()) };
        if !c.detected {
            return Err("not detected".into());
        }
        let to = self.nearest_system(c.pos);
        for j in squad {
            self.turn(def, j, contact, to);
        }
        if id != contact {
            self.drop_empty_assault(id);
        }
        Ok(())
    }

    /// Craft `k`'s squadron and its target, when it can take orders: out, and not in a
    /// battle being fought off-screen.
    fn at_large(&self, k: usize) -> Result<(Vec<usize>, u32), String> {
        let away = self.craft.get(k).and_then(|c| c.away);
        let Some((id, _)) = away else { return Err("it is in its hangar".into()) };
        if self.fighting(id) {
            return Err("it is in battle".into());
        }
        Ok((self.squadron(k), id))
    }

    /// Points craft `j` at a contact (`u32::MAX`: home), on a lane map along the lanes to
    /// system `to` from the system nearest it.
    fn turn(&mut self, def: &StrategyDef, j: usize, target: u32, to: usize) {
        let Some((_, pos)) = self.craft[j].away else { return };
        let mut route = Vec::new();
        if def.map.travel == Travel::Lanes {
            let from = self.nearest_system(pos);
            route.push(self.systems[from].pos);
            route.extend(self.lane_route(def, from, to));
        }
        self.craft[j].route = route;
        self.craft[j].away = Some((target, pos));
    }

    /// An attack on one of the rival's places that nobody flies any more is called off.
    fn drop_empty_assault(&mut self, contact: u32) {
        let assault = self.aliens.assaults.iter().any(|a| a.contact == contact);
        if assault && self.battle_party(contact).is_empty() {
            self.aliens.assaults.retain(|a| a.contact != contact);
            self.contacts.retain(|c| c.id != contact);
        }
    }

    // --- Time -----------------------------------------------------------------------

    /// Lets `hours` of campaign time pass, in slices of at most an hour. Stops early
    /// (returning what happened) when something needs the player: a battle, or a notice.
    pub fn advance(&mut self, def: &StrategyDef, hours: f64) -> Vec<Event> {
        let end = self.hours + hours;
        let mut events = Vec::new();
        while self.hours < end - 1e-9 && events.is_empty() {
            let dt = (end - self.hours).min(1.0);
            self.step(def, dt, &mut events);
        }
        events
    }

    fn step(&mut self, def: &StrategyDef, dt: f64, events: &mut Vec<Event>) {
        self.hours += dt;
        let now = self.hours;
        let notice = |c: &mut Campaign, text: String, kind: NoticeKind, events: &mut Vec<Event>| {
            c.log(text.clone());
            events.push(Event::Notice(text, kind));
        };
        // Construction finished.
        for b in 0..self.bases.len() {
            let done: Vec<String> = self.bases[b]
                .modules
                .iter()
                .filter(|m| m.ready_at > now - dt && m.ready_at <= now)
                .map(|m| def.modules[m.module].name.clone())
                .collect();
            for d in done {
                let t = format!("{}: {d} is complete", self.bases[b].name);
                notice(self, t, NoticeKind::ModuleBuilt, events);
            }
            if self.bases[b].ready_at > now - dt && self.bases[b].ready_at <= now {
                let t = format!("{} is complete", self.bases[b].name);
                notice(self, t, NoticeKind::BaseBuilt, events);
            }
        }
        // Research: each base works on its topic at its rate.
        for b in 0..self.bases.len() {
            let Some(t) = self.bases[b].research else { continue };
            if self.bases[b].ready_at > now {
                continue;
            }
            let rate = self.research_rate(def, b);
            self.progress[t] += rate * dt as f32;
            if self.progress[t] >= def.research[t].size && !self.known[t] {
                self.learn(t);
                self.research_score(def, t);
                notice(
                    self,
                    format!("Research complete: {}", def.research[t].name),
                    NoticeKind::ResearchComplete,
                    events,
                );
            }
        }
        // Hull repair (RQ-S-16, README §3.2): `per_minute` points a game minute, at least
        // `min_step` a step, times each working `boost` module's factor, up to the hull.
        for b in 0..self.bases.len() {
            let bt = &def.base_types[self.bases[b].base_type];
            if bt.hull <= 0.0 || self.bases[b].hull >= bt.hull || self.bases[b].ready_at > now {
                continue;
            }
            let boost: f32 = bt
                .repair_boost
                .iter()
                .filter(|(m, _)| self.bases[b].modules.iter().any(|x| def.modules[x.module].id == *m && x.working(now)))
                .map(|(_, f)| *f)
                .product();
            let gain = (dt as f32 * 60.0 * bt.repair_per_minute).max(bt.repair_min_step) * boost;
            self.bases[b].hull = (self.bases[b].hull + gain).min(bt.hull);
        }
        // Manufacturing: each base's production rate, first job first. With `manufacture:`
        // the outposts' technicians are one pool, taken in queue order across the bases
        // (RQ-S-09; the original shares it by each job's percentage: DERIVED, the first
        // job takes it all).
        let mut pool = def.manufacture.as_ref().map(|m| self.technicians(m) * dt as f32);
        for b in 0..self.bases.len() {
            let mut work = match pool {
                Some(p) => p,
                None => self.effect(def, b, "production_rate") * dt as f32,
            };
            while work > 0.0 && !self.bases[b].jobs.is_empty() {
                // Each unit is paid for as it starts (the docs' promise); with logistics a
                // hull instead waits for its components (see `logistics::step`).
                if !self.bases[b].jobs[0].started {
                    let product = self.bases[b].jobs[0].product;
                    if needs_parts(def, product) {
                        break;
                    }
                    // An item needs room in the store for when it is done (R-STR-014:
                    // storage stops production when full).
                    if let (Product::Item(i), Some(room)) = (product, self.room(def, b)) {
                        if def.items[i].size > room + 1e-3 {
                            break;
                        }
                    }
                    let cost = match product {
                        Product::Item(i) => def.items[i].cost,
                        Product::Hull(h) => def.hulls[h].cost,
                        Product::Pilot(_) => 0.0, // never a job
                    } as f64;
                    if self.money < cost {
                        break; // waits until it can be paid
                    }
                    self.money -= cost;
                    self.bases[b].jobs[0].started = true;
                }
                let job = &mut self.bases[b].jobs[0];
                let used = work.min(job.left);
                job.left -= used;
                work -= used;
                if job.left <= 0.0 {
                    let product = job.product;
                    let from_parts = needs_parts(def, product);
                    job.count -= 1;
                    job.started = false;
                    job.left = match product {
                        Product::Item(i) => def.items[i].prod_time,
                        Product::Hull(h) => def.hulls[h].prod_time,
                        Product::Pilot(_) => 0.0, // never a job
                    };
                    if job.count == 0 {
                        self.bases[b].jobs.remove(0);
                    }
                    // With shipments the output is carried from an outpost (RQ-S-21).
                    if def.shipments.is_some() {
                        self.deliveries.push(Delivery {
                            product,
                            base: b,
                            count: 1,
                            arrive_at: QUEUED,
                            held: false,
                            from_parts,
                        });
                    } else {
                        self.receive(def, b, product, 1);
                    }
                }
            }
            // What the base left over goes on to the next (the technician pool).
            if let Some(p) = pool.as_mut() {
                *p = work;
            }
        }
        // Deliveries.
        let (arrived, waiting): (Vec<Delivery>, Vec<Delivery>) =
            std::mem::take(&mut self.deliveries).into_iter().partition(|d| d.arrive_at <= now);
        self.deliveries = waiting;
        for mut d in arrived {
            // A delivery may be lost on the way (`economy.delivery_loss`), paid for all
            // the same. (Rolled once: a delivery held for room has already arrived.)
            if !d.held && def.delivery_loss > 0.0 && self.roll() < def.delivery_loss {
                let what = match d.product {
                    Product::Item(i) => def.items[i].name.clone(),
                    Product::Hull(h) => crate::content::label(&def.hulls[h].id),
                    Product::Pilot(p) => {
                        // A pilot lost on the way is lost for good.
                        if let Some(x) = self.pilots.get_mut(p) {
                            x.state = PilotState::Dead;
                        }
                        self.pilots.get(p).map_or_else(String::new, |x| x.name.clone())
                    }
                };
                notice(
                    self,
                    format!("A delivery of {} x {what} to {} was lost", d.count, self.bases[d.base].name),
                    NoticeKind::Delivery,
                    events,
                );
                continue;
            }
            // Items take room in the store (R-STR-004): what fits is stored, the rest waits
            // at the base (announced once) and is tried again each hour.
            if let Product::Item(i) = d.product {
                let free = self.store_free(def, d.base);
                let fits = if def.items[i].size > 0.0 {
                    ((free + 1e-3) / def.items[i].size).floor().clamp(0.0, d.count as f32) as u32
                } else {
                    d.count
                };
                if fits < d.count {
                    if fits > 0 {
                        self.receive(def, d.base, d.product, fits);
                    }
                    d.count -= fits;
                    d.arrive_at = now + 1.0;
                    if !d.held {
                        d.held = true;
                        let t = format!(
                            "{}: no room in store for {} x {}; it waits until there is",
                            self.bases[d.base].name, d.count, def.items[i].name
                        );
                        notice(self, t, NoticeKind::Delivery, events);
                    }
                    self.deliveries.push(d);
                    continue;
                }
            }
            // A ship with no bay free is sent back and refunded (RQ-S-19, README §2.6).
            // One built from components was never paid for: it waits at the works instead.
            if let (Product::Hull(h), true) = (d.product, def.shipments.is_some()) {
                let craft_here = self.craft.iter().filter(|c| c.base == d.base).count() as u32;
                let room = self.hangar(def, d.base).saturating_sub(craft_here);
                if room < d.count && d.from_parts {
                    d.arrive_at = now + 1.0;
                    if !d.held {
                        d.held = true;
                        let what = crate::content::label(&def.hulls[h].id);
                        let t =
                            format!("{}: no hangar bay for {what}; it waits until there is", self.bases[d.base].name);
                        notice(self, t, NoticeKind::Delivery, events);
                    }
                    self.deliveries.push(d);
                    continue;
                }
                if room < d.count {
                    let back = d.count - room;
                    let refund = def.hulls[h].cost as f64 * back as f64;
                    self.money += refund;
                    let t = format!(
                        "{}: no hangar bay for {back} x {}; returned, {refund:.0} refunded",
                        self.bases[d.base].name,
                        crate::content::label(&def.hulls[h].id)
                    );
                    notice(self, t, NoticeKind::Delivery, events);
                    d.count = room;
                    if room == 0 {
                        continue;
                    }
                }
            }
            self.receive(def, d.base, d.product, d.count);
        }
        // The outposts' freighters load what is queued (RQ-S-21).
        self.load_freighters(def);
        // Incomes and expenses.
        for k in 0..self.next_flow.len() {
            if now >= self.next_flow[k] {
                let (flow, sign) = if k < def.incomes.len() {
                    (&def.incomes[k], 1.0)
                } else {
                    (&def.expenses[k - def.incomes.len()], -1.0)
                };
                self.next_flow[k] += flow.every as f64;
                let amount = self.eval(def, &flow.amount, None) as f64 * sign;
                self.money += amount;
                if amount >= 0.0 {
                    self.this_month.income += amount;
                } else {
                    self.this_month.spent -= amount;
                }
                self.log(format!("{}: {:+.0}", flow.name, amount));
            }
        }
        // Training: each ready pilot in training gains a little each hour, and pays.
        if let Some(r) = def.pilots.as_ref().filter(|r| r.train_gain > 0.0) {
            let day = (dt / 24.0) as f32;
            let mut paid = 0.0;
            for p in self.pilots.iter_mut().filter(|p| p.training && p.state == PilotState::Ready) {
                for (k, v) in p.stats.iter_mut().enumerate() {
                    let max = r.stats.get(k).map_or(f32::MAX, |(_, mm)| mm[1]);
                    *v = (*v + r.train_gain * day).min(max);
                }
                paid += r.train_cost * day;
            }
            self.money -= paid as f64;
        }
        // The original's training (`pilots.training.every`): up to the bases' capacity of
        // trainees, each gains in its stats every period.
        if let Some((r, t)) = def.pilots.as_ref().and_then(|r| r.training.as_ref().map(|t| (r, t))) {
            let room = match &t.capacity {
                Some(e) => (0..self.bases.len()).map(|b| self.effect(def, b, e)).sum::<f32>() as usize,
                None => usize::MAX,
            };
            let index = |name: &str| r.stats.iter().position(|(n, _)| n == name);
            let mut count = 0;
            let mut dropped = Vec::new();
            for p in self.pilots.iter_mut().filter(|p| p.training && p.state == PilotState::Ready) {
                count += 1;
                if count > room {
                    p.training = false;
                    dropped.push(p.name.clone());
                    continue;
                }
                p.trained += dt as f32;
                while p.trained >= t.every {
                    p.trained -= t.every;
                    let scale = t.scale_by.as_deref().and_then(index).map_or(100.0, |k| p.stats[k]);
                    for stat in &t.stats {
                        if let Some(k) = index(stat) {
                            let v = p.stats[k];
                            p.stats[k] = (v + (scale / 100.0 * v * t.factor + t.add).trunc()).min(r.ceiling(k));
                        }
                    }
                }
            }
            for name in dropped {
                self.log(format!("{name} left training: no room"));
            }
        }
        // Pilot health (`pilots.health`): healing, faster in a medical bay while it has
        // room; a pilot back over `fly_from` of the maximum flies again.
        if let Some(h) = def.pilots.as_ref().and_then(|r| r.health.as_ref()) {
            let mut beds = match &h.medical {
                Some(e) => (0..self.bases.len()).map(|b| self.effect(def, b, e)).sum::<f32>() as usize,
                None => 0,
            };
            let day = (dt / 24.0) as f32;
            for p in self.pilots.iter_mut().filter(|p| p.state != PilotState::Dead && p.health < p.max_health) {
                let rate = if beds > 0 {
                    beds -= 1;
                    h.in_medical
                } else {
                    h.per_day
                };
                p.health = (p.health + rate * day).min(p.max_health);
                if matches!(p.state, PilotState::Injured(_)) && p.health >= h.fly_from * p.max_health {
                    p.state = PilotState::Ready;
                }
            }
        }
        // Off-screen battles: rounds due by now; a finished one hands its result back.
        if let Some(ar) = def.auto_resolve.as_ref() {
            let mut k = 0;
            while k < self.offscreen.len() {
                let mut o = self.offscreen[k].clone();
                let mut rng = self.rng;
                let done = o.step(ar, now, &mut || next_random(&mut rng));
                self.rng = rng;
                match done {
                    Some(out) => {
                        self.offscreen.remove(k);
                        self.offscreen_result(def, out, events);
                    }
                    None => {
                        self.offscreen[k] = o;
                        k += 1;
                    }
                }
            }
        }
        // Battle damage on craft at home mends a little every hour (`craft_damage`).
        if let Some(cd) = def.craft_damage {
            let mend = cd.repair_per_day * (dt / 24.0) as f32;
            for c in self.craft.iter_mut().filter(|c| c.away.is_none()) {
                if let Some(v) = c.condition.as_mut() {
                    v.iter_mut().for_each(|x| *x = (*x + mend).min(1.0));
                    if v.iter().all(|x| *x >= 1.0) {
                        c.condition = None;
                    }
                }
            }
        }
        // The month: maintenance, upkeep and salaries; the report; new recruits.
        if now >= self.next_month {
            self.next_month += MONTH;
            let maintenance: f32 = self
                .bases
                .iter()
                .flat_map(|b| &b.modules)
                .filter(|m| !m.wrecked)
                .map(|m| def.modules[m.module].maintenance)
                .sum();
            let upkeep: f32 = self.craft.iter().map(|c| def.hulls[c.hull].upkeep).sum();
            let salaries: f32 =
                self.pilots.iter().filter(|p| p.state != PilotState::Dead).map(|p| Self::salary(def, p)).sum();
            let total = (maintenance + upkeep + salaries) as f64;
            self.money -= total;
            // The outposts: their income, the funding drift, withdrawals and growth.
            let (_, outposts) = self.outpost_month(def);
            // The month's record for the reports.
            self.this_month.spent += total;
            self.this_month.maintenance = total;
            self.this_month.balance = self.money;
            self.this_month.score = self.month_score;
            self.history.push(std::mem::take(&mut self.this_month));
            // The evaluation: the first rating whose condition holds (it may cut funding).
            let mut rating = String::new();
            if let Some(k) = (0..def.evaluations.len()).find(|&k| self.holds(def, def.evaluations[k].when.as_ref())) {
                rating = format!("; rated {}", def.evaluations[k].rating);
                let actions = def.evaluations[k].actions.clone();
                self.apply_actions(def, &actions, events);
            }
            let (maintenance, upkeep, salaries) =
                (shown(maintenance as f64), shown(upkeep as f64), shown(salaries as f64));
            let t = format!(
                "Monthly report: score {:+.0} this month ({:.0} in all); costs {:.0} (modules {maintenance:.0}, craft {upkeep:.0}, salaries {salaries:.0}){outposts}; funds {:.0}{rating}",
                shown(self.month_score),
                shown(self.score),
                shown(total),
                shown(self.money)
            );
            self.month_score = 0.0;
            self.refresh_recruits(def);
            notice(self, t, NoticeKind::Report, events);
        }
        // Pilots heal (with `pilots.health`, by their health above; one who ejected unhurt
        // has only the days off).
        let by_health = def.pilots.as_ref().is_some_and(|r| r.health.is_some());
        for p in self.pilots.iter_mut().filter(|p| !by_health || p.health >= p.max_health) {
            if let PilotState::Injured(until) = p.state {
                if now >= until {
                    p.state = PilotState::Ready;
                }
            }
        }
        // The rival's bases and outposts (`alien_bases:`): its planner sends the raids it
        // names, so their own schedules do not roll.
        aliens::step(self, def, events);
        let planned = |id: &str| {
            def.alien_bases.as_ref().is_some_and(|a| {
                a.base_raids.iter().any(|r| r == id)
                    || a.outpost_raid.as_deref() == Some(id)
                    || a.opp_raid.as_deref() == Some(id)
                    || a.freighter_raid.as_deref() == Some(id)
                    || a.assault_base.as_deref() == Some(id)
                    || a.assault_outpost.as_deref() == Some(id)
                    || a.scouts.as_ref().and_then(|s| s.raid.as_deref()) == Some(id)
            })
        };
        // Raids: roll, and launch a contact from the map's edge towards a target.
        for r in 0..def.raids.len() {
            if now < self.next_raid[r] {
                continue;
            }
            self.next_raid[r] += def.raids[r].every as f64;
            if planned(&def.raids[r].id) {
                continue;
            }
            let raid = &def.raids[r];
            // The rival's aggression scales every raid; a faction no longer hostile stops.
            let chance = raid.chance * self.story.aggression;
            if self.bases.is_empty()
                || !self.raids_allowed(def, &raid.faction)
                || !self.holds(def, raid.requires.as_ref())
                || self.roll() >= chance
            {
                continue;
            }
            self.launch(def, r);
        }
        // Contacts move; sensors find them; unopposed arrivals hit their targets.
        let mut arrived = Vec::new();
        let fought: Vec<u32> = self.offscreen.iter().map(|o| o.contact).collect();
        for c in self.contacts.iter_mut().filter(|c| !fought.contains(&c.id) && c.leaves_at.is_none()) {
            let step = def.raids[c.raid].speed * dt as f32;
            match c.route.first().copied() {
                Some(next) => {
                    if travel(&mut c.pos, next, step) {
                        c.route.remove(0);
                    }
                }
                None => {
                    if travel(&mut c.pos, c.dest, step) {
                        arrived.push(c.id);
                    }
                }
            }
        }
        for k in 0..self.contacts.len() {
            if self.contacts[k].detected {
                continue;
            }
            let pos = self.contacts[k].pos;
            if let Some(seer) = (0..self.bases.len())
                .find(|&b| distance(self.systems[self.bases[b].system].pos, pos) <= self.sensor_range(def, b))
            {
                self.contacts[k].detected = true;
                // Alien activity: a sighting the player is alerted to, at the fleet (§14.7).
                self.count_activity(def, pos, 0);
                // `react_on_detect` (the original: 25 + 10 × level %): the contact turns
                // on the base that saw it. A plan's shipment keeps its course.
                let react = def.raids[self.contacts[k].raid].react_on_detect;
                if react > 0.0 && self.contacts[k].plan.is_none() && self.roll() < react {
                    let to = self.bases[seer].system;
                    // On a lane map it follows the lanes from where it is.
                    let route = match def.map.travel {
                        Travel::Lanes => {
                            let mut r = self.lane_route(def, self.nearest_system(pos), to);
                            r.pop(); // the last stop is `dest` itself
                            r
                        }
                        Travel::Free => Vec::new(),
                    };
                    let c = &mut self.contacts[k];
                    (c.target_base, c.dest, c.route) = (Some(seer), self.systems[to].pos, route);
                }
                let raid = &def.raids[self.contacts[k].raid];
                let what = match self.contacts[k].target_base {
                    Some(b) => format!(", heading for {}", self.bases[b].name),
                    None => String::new(),
                };
                notice(self, format!("Contact: {}{what}", raid.name), NoticeKind::Contact, events);
            }
        }
        self.reveal(def);
        self.leave_stays(def, events);
        // Interceptions fly to their contacts; meeting one is a battle.
        for k in 0..self.craft.len() {
            let Some((id, mut pos)) = self.craft[k].away else { continue };
            let speed = self.craft_speed(def, k) * dt as f32;
            // Lane stops first (to the contact's system, or home).
            if let Some(next) = self.craft[k].route.first().copied() {
                if travel(&mut pos, next, speed) {
                    self.craft[k].route.remove(0);
                }
                let home = self.systems[self.bases[self.craft[k].base].system].pos;
                let done = id == u32::MAX && self.craft[k].route.is_empty() && pos == home;
                self.craft[k].away = if done { None } else { Some((id, pos)) };
                continue;
            }
            match self.contacts.iter().find(|c| c.id == id) {
                Some(c) => {
                    // A contact already being fought off-screen raises no new interception.
                    if travel(&mut pos, c.pos, speed)
                        && !fought.contains(&id)
                        && !events.iter().any(|e| matches!(e, Event::Battle { .. }))
                    {
                        events.push(Event::Battle { contact: id });
                    }
                    self.craft[k].away = Some((id, pos));
                }
                None => {
                    // The contact is gone: fly home (along the lanes on a lane map).
                    let home_sys = self.bases[self.craft[k].base].system;
                    let home = self.systems[home_sys].pos;
                    if def.map.travel == Travel::Lanes && id != u32::MAX {
                        let from = self.nearest_system(pos);
                        let mut route = vec![self.systems[from].pos];
                        route.extend(self.lane_route(def, from, home_sys));
                        self.craft[k].route = route;
                        self.craft[k].away = Some((u32::MAX, pos));
                        continue;
                    }
                    self.craft[k].away = if travel(&mut pos, home, speed) { None } else { Some((u32::MAX, pos)) };
                }
            }
        }
        for id in arrived {
            if events.contains(&Event::Battle { contact: id }) {
                continue;
            }
            self.unopposed(def, id, events);
        }
        logistics::step(self, def, dt, events);
        story::step(self, def, dt, events);
    }

    /// The system nearest a map point.
    pub fn nearest_system(&self, p: [f32; 2]) -> usize {
        (0..self.systems.len())
            .min_by(|a, b| distance(self.systems[*a].pos, p).total_cmp(&distance(self.systems[*b].pos, p)))
            .unwrap_or(0)
    }

    /// The shortest way along the map's lanes from system `from` to system `to`, as the
    /// positions of the systems after `from` (ending with `to`). Dijkstra's algorithm:
    /// repeatedly settle the unsettled system with the shortest known distance and
    /// relax its lanes. Empty when `from == to`; a straight hop when no lanes join them.
    pub fn lane_route(&self, def: &StrategyDef, from: usize, to: usize) -> Vec<[f32; 2]> {
        if from == to {
            return Vec::new();
        }
        let n = self.systems.len();
        let index = |id: &str| self.systems.iter().position(|s| s.id == id);
        let lanes: Vec<(usize, usize)> =
            def.map.lanes.iter().filter_map(|(a, b)| Some((index(a)?, index(b)?))).collect();
        let mut dist = vec![f32::MAX; n];
        let mut prev = vec![usize::MAX; n];
        let mut settled = vec![false; n];
        dist[from] = 0.0;
        while let Some(u) =
            (0..n).filter(|&i| !settled[i] && dist[i] < f32::MAX).min_by(|a, b| dist[*a].total_cmp(&dist[*b]))
        {
            if u == to {
                break;
            }
            settled[u] = true;
            for &(a, b) in &lanes {
                let v = if a == u {
                    b
                } else if b == u {
                    a
                } else {
                    continue;
                };
                let d = dist[u] + distance(self.systems[u].pos, self.systems[v].pos);
                if d < dist[v] {
                    dist[v] = d;
                    prev[v] = u;
                }
            }
        }
        if prev[to] == usize::MAX {
            return vec![self.systems[to].pos];
        }
        // Walk back from `to` to `from`, then reverse.
        let mut path = vec![to];
        let mut at = to;
        while prev[at] != from && prev[at] != usize::MAX {
            at = prev[at];
            path.push(at);
        }
        path.iter().rev().map(|&s| self.systems[s].pos).collect()
    }

    /// Reveals hidden systems inside the player's sensor range.
    fn reveal(&mut self, def: &StrategyDef) {
        for s in 0..self.systems.len() {
            if self.systems[s].hidden {
                let pos = self.systems[s].pos;
                if (0..self.bases.len())
                    .any(|b| distance(self.systems[self.bases[b].system].pos, pos) <= self.sensor_range(def, b))
                {
                    self.systems[s].hidden = false;
                    let t = format!("Sensors have found {}", self.systems[s].name);
                    self.log(t);
                }
            }
        }
    }

    /// Puts a contact of raid `r` on the map.
    pub(crate) fn launch(&mut self, def: &StrategyDef, r: usize) {
        let raid = &def.raids[r];
        // Something that stays in one place (`stays:`) is at a system without a base of
        // the player's, if there is one the player can see.
        let away: Vec<usize> = (0..self.systems.len())
            .filter(|s| raid.stays.is_some() && !self.systems[*s].hidden && !self.bases.iter().any(|b| b.system == *s))
            .collect();
        let (target_base, dest) = match raid.target {
            _ if !away.is_empty() => {
                let k = ((self.roll() * away.len() as f32) as usize).min(away.len() - 1);
                (None, self.systems[away[k]].pos)
            }
            RaidTarget::Base => {
                let b = ((self.roll() * self.bases.len() as f32) as usize).min(self.bases.len() - 1);
                (Some(b), self.systems[self.bases[b].system].pos)
            }
            RaidTarget::System => {
                let s = ((self.roll() * self.systems.len() as f32) as usize).min(self.systems.len() - 1);
                (None, self.systems[s].pos)
            }
        };
        // From a point well outside the map's systems, in a random direction.
        let (min, max) = self.systems.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), s| {
            ([lo[0].min(s.pos[0]), lo[1].min(s.pos[1])], [hi[0].max(s.pos[0]), hi[1].max(s.pos[1])])
        });
        let centre = [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5];
        let reach = distance(min, max).max(1000.0) * 0.6;
        let a = self.roll() * std::f32::consts::TAU;
        let pos = [centre[0] + a.cos() * reach, centre[1] + a.sin() * reach];
        let id = self.next_contact;
        self.next_contact += 1;
        // On a lane map, raiders come in along the lanes from the free system farthest
        // from their target (often the hidden dark moon).
        let (pos, route) = match def.map.travel {
            Travel::Lanes => {
                let to = self.nearest_system(dest);
                let entry =
                    (0..self.systems.len()).filter(|s| !self.bases.iter().any(|b| b.system == *s) && *s != to).max_by(
                        |a, b| distance(self.systems[*a].pos, dest).total_cmp(&distance(self.systems[*b].pos, dest)),
                    );
                match entry {
                    Some(e) => {
                        let mut route = self.lane_route(def, e, to);
                        route.pop(); // the last stop is `dest` itself
                        (self.systems[e].pos, route)
                    }
                    None => (pos, Vec::new()),
                }
            }
            Travel::Free => (pos, Vec::new()),
        };
        let leaves_at = raid.stays.map(|h| self.hours + h as f64);
        let (pos, route) = if leaves_at.is_some() { (dest, Vec::new()) } else { (pos, route) };
        self.contacts.push(Contact {
            id,
            raid: r,
            pos,
            dest,
            target_base,
            detected: false,
            route,
            plan: None,
            leaves_at,
        });
    }

    /// Counts one alien (`who` 0) or X-COM (1) incursion this month in the grid cell at
    /// map point `p` (§14.7), and in the month's totals.
    pub fn count_activity(&mut self, def: &StrategyDef, p: [f32; 2], who: u8) {
        if who == 0 {
            self.this_month.alien += 1;
        } else {
            self.this_month.xcom += 1;
        }
        let cell = activity_cell(p, activity_cell_size(def, &self.systems));
        let month = self.history.len() as u32;
        match self.activity.iter_mut().find(|a| a.month == month && a.cell == cell && a.who == who) {
            Some(a) => a.count += 1,
            None => self.activity.push(ActivityCell { month, cell, who, count: 1 }),
        }
    }

    /// The activity of side `who` per grid cell (16 × 16), in one month (an index into
    /// `history`; its length is the running month) or, with `None`, in all of them.
    pub fn activity_by_cell(&self, who: u8, month: Option<usize>) -> Vec<u32> {
        let mut out = vec![0; ACTIVITY_GRID * ACTIVITY_GRID];
        for a in self.activity.iter().filter(|a| a.who == who && month.is_none_or(|m| a.month as usize == m)) {
            out[a.cell as usize] += a.count;
        }
        out
    }

    /// A contact reached its target unopposed: the mission's `lose` outcomes apply.
    fn unopposed(&mut self, def: &StrategyDef, contact: u32, events: &mut Vec<Event>) {
        // A raid after a freighter catches it instead of striking (RQ-S-23).
        if aliens::hunt_arrived(self, def, contact, events) || aliens::quiet_arrival(self, contact) {
            return;
        }
        let Some(k) = self.contacts.iter().position(|c| c.id == contact) else { return };
        let c = self.contacts.remove(k);
        // A plan's shipment that gets through builds the plan rather than striking.
        if c.plan.is_some() {
            self.shipment_arrived(def, &c, events);
            return;
        }
        let raid = &def.raids[c.raid];
        // A flight with no quarrel here (`strikes: false`: a courier, a supply run).
        if !raid.strikes {
            if c.detected {
                self.log(format!("{} got through", raid.name));
            }
            return;
        }
        let place = c.target_base.map(|b| self.bases[b].name.clone()).unwrap_or_else(|| "a system".into());
        let text = format!("{} struck {place} unopposed", raid.name);
        self.log(text.clone());
        events.push(Event::Notice(text, NoticeKind::Other));
        // Losing a base's module: the raid damaged it (the newest finished module) —
        // unless the base's `defence` turns it away: each point of its modules' defence
        // drives off 15 % of raids on its own (1 - 0.85^points in all).
        let defended = c.target_base.is_some_and(|b| {
            let points = self.effect(def, b, "defence");
            let d = 1.0 - 0.85f32.powf(points.max(0.0));
            d > 0.0 && self.roll() < d
        });
        if defended {
            let t = format!("{place}'s defences drove the raid off");
            self.log(t.clone());
            events.push(Event::Notice(t, NoticeKind::Other));
            return;
        }
        if let Some(b) = c.target_base {
            let now = self.hours;
            if let Some(m) = self.bases[b].modules.iter().rposition(|m| m.working(now)) {
                self.wreck_module(def, b, m, events);
            }
            // And the hub's hull takes the strike (repaired over time, RQ-S-16).
            let damage = def.base_types[self.bases[b].base_type].strike_damage;
            self.bases[b].hull = (self.bases[b].hull - damage).max(0.0);
        }
        let at = self.nearest_system(c.pos);
        self.add_score(def, "undefended", Some(at));
    }

    /// The score for finishing topic `t`: `research_model.score_by_level` at its Level
    /// (RQ-S-02; the original's 250 / 250 / 500 / 750, §2.4).
    pub(crate) fn research_score(&mut self, def: &StrategyDef, t: usize) {
        let levels = &def.research_model.score_by_level;
        if let Some(v) = levels.get(def.research[t].level as usize).or(levels.last()).copied() {
            // To the player's pool (README §2.4).
            self.credit_score(v as f64, None);
        }
    }

    /// Whether a special topic is open (RQ-S-03, §4.2, §15): an artefact-gated one once its
    /// artefact has been recovered (flag `artefact.<topic>`) and while one is in some base's
    /// stores — when the artefact is gone the flag is cleared, as the original's `0x40689e`
    /// does; an event-gated one (`unlock_on`) once its event happened (the same flag). Other
    /// topics are always open.
    fn artefact_open(&mut self, def: &StrategyDef, t: usize) -> bool {
        let topic = &def.research[t];
        let flag = format!("artefact.{}", topic.id);
        if topic.requires_item.is_empty() {
            return topic.unlock_on.is_empty() || self.flags.contains(&flag);
        }
        let present = topic
            .requires_item
            .iter()
            .any(|item| def.items.iter().position(|i| &i.id == item).is_some_and(|i| self.stock_of(i) > 0));
        if !present {
            self.flags.retain(|f| *f != flag);
        }
        present && self.flags.contains(&flag)
    }

    /// A topic is finished, however that came about: it is known, no base works on it any
    /// more, and the story's `on_research` events are due.
    pub(crate) fn learn(&mut self, topic: usize) {
        if self.known[topic] {
            return;
        }
        self.known[topic] = true;
        self.story.research_pending = true;
        for base in self.bases.iter_mut().filter(|b| b.research == Some(topic)) {
            base.research = None;
        }
    }

    /// A battle's events (§15.3) — `destroyed(<class>)`, `captured(<class>)`, `won(<raid>)`,
    /// `won(<raid>#<n>)`, `kind(<kind>)` — open the topics they `unlock_on` and finish those they
    /// `complete_on`.
    pub fn battle_events(&mut self, def: &StrategyDef, events: &[String]) {
        for (t, topic) in def.research.iter().enumerate() {
            if self.known[t] {
                continue;
            }
            if topic.complete_on.iter().any(|e| events.contains(e)) {
                self.learn(t);
                self.research_score(def, t);
                let text = format!("Research complete: {}", topic.name);
                self.log(text.clone());
                self.notices.push(text);
                continue;
            }
            let flag = format!("artefact.{}", topic.id);
            if topic.unlock_on.iter().any(|e| events.contains(e)) && !self.flags.contains(&flag) {
                self.flags.push(flag);
                self.log(format!("New research possible: {}", topic.name));
            }
        }
    }

    /// Puts a recovered artefact into base `base`'s stores and opens the topics that
    /// need it (their `artefact.<topic>` flag).
    pub fn recover_artefact(&mut self, def: &StrategyDef, base: usize, item: usize) {
        if base >= self.bases.len() {
            return;
        }
        self.add_stock(base, item, 1);
        for t in def.research.iter().filter(|t| t.requires_item.contains(&def.items[item].id)) {
            let flag = format!("artefact.{}", t.id);
            if !self.flags.contains(&flag) {
                self.flags.push(flag);
            }
        }
        self.log(format!("Recovered: {}", def.items[item].name));
    }

    /// Adds score `key` where it happened: system `sys` (its outpost's tally) or the pool.
    fn add_score(&mut self, def: &StrategyDef, key: &str, sys: Option<usize>) {
        self.credit_score(def.score(key) as f64, sys);
    }

    /// Puts bought or made products into a base.
    fn receive(&mut self, def: &StrategyDef, base: usize, product: Product, count: u32) {
        match product {
            Product::Item(i) => {
                self.add_stock(base, i, count);
                let t = format!("{}: {} x {} arrived", self.bases[base].name, count, def.items[i].name);
                self.log(t);
            }
            Product::Pilot(p) => {
                if let Some(x) = self.pilots.get_mut(p).filter(|x| x.state == PilotState::Arriving) {
                    x.state = PilotState::Ready;
                    let t = format!("{}: {} arrived", self.bases[base].name, x.name);
                    self.log(t);
                }
            }
            Product::Hull(h) => {
                for _ in 0..count {
                    self.add_craft(def, h, base);
                }
                let t =
                    format!("{}: {} x {} ready", self.bases[base].name, count, crate::content::label(&def.hulls[h].id));
                self.log(t);
            }
        }
    }

    // --- Battles --------------------------------------------------------------------

    /// The craft that reached a contact (the first is the player's), with their pilots.
    pub fn battle_party(&self, contact: u32) -> Vec<usize> {
        (0..self.craft.len()).filter(|&k| matches!(self.craft[k].away, Some((id, _)) if id == contact)).collect()
    }

    /// Applies a battle's debrief: the outcome's campaign actions, the pilots' results,
    /// and the contact's fate. `result` is the debrief result (`win`, `lose`, `draw`,
    /// `retreat`, `killed`); `actions` the outcome's campaign actions as written
    /// (`score(x)`, `money(n)`, `salvage`, `set_flag(x)`, `lose(class)`, …).
    pub fn battle_result(&mut self, def: &StrategyDef, contact: u32, result: &str, actions: &[String], kills: u32) {
        // An attack on one of the rival's places: won, the place is gone.
        aliens::assault_result(self, contact, result);
        // A raid's battle with the freighter it hunted: lost, so is the cargo.
        let mut hunt_events = Vec::new();
        aliens::hunt_result(self, def, contact, result, &mut hunt_events);
        for e in hunt_events {
            if let Event::Notice(t, _) = e {
                self.notices.push(t);
            }
        }
        // Test tooling (`autoplay_capture`): kills of classes a topic needs captured count
        // as captures, so an automatic player can open those topics.
        let mut owned: Vec<String>;
        let actions = if self.autoplay_capture && result == "win" {
            owned = actions.to_vec();
            let wanted = |class: &str| {
                let ev = format!("captured({class})");
                def.research.iter().any(|t| t.unlock_on.contains(&ev) || t.complete_on.contains(&ev))
            };
            let mut seen: Vec<String> = Vec::new();
            for a in actions {
                if let Some(class) = a.strip_prefix("destroyed(").and_then(|x| x.strip_suffix(')')) {
                    if wanted(class) && !seen.iter().any(|s| s == class) {
                        seen.push(class.to_string());
                        owned.push(format!("captured({class})"));
                    }
                }
            }
            owned.as_slice()
        } else {
            actions
        };
        let party = self.battle_party(contact);
        let raid_name =
            self.contacts.iter().find(|c| c.id == contact).map(|c| def.raids[c.raid].name.clone()).unwrap_or_default();
        // `salvaged(x)` names raids by id.
        let raid_id =
            self.contacts.iter().find(|c| c.id == contact).map(|c| def.raids[c.raid].id.clone()).unwrap_or_default();
        // `capture`: the prizes the player brought home (`captured(<class>)`, added by the
        // battle) become salvage — research that needs them can start.
        let keep_prizes = actions.iter().any(|a| a.trim() == "capture");
        // The battle's system, for its scores (RQ-S-06): the one nearest the contact.
        let battle_system = self.contacts.iter().find(|c| c.id == contact).map(|c| self.nearest_system(c.pos));
        // Artefacts (RQ-S-03, the salvage counters of §11.2): on a won battle, each of the
        // raid's salvage items is rolled with its goodies chance at this difficulty and
        // goes to the party's home base.
        let raid = self.contacts.iter().find(|c| c.id == contact).map(|c| c.raid);
        // The battle's events for the special topics (§15.3): what was destroyed and
        // captured (or disabled), and a won raid with its win count.
        let mut tokens: Vec<String> =
            actions.iter().filter(|a| a.starts_with("destroyed(") || a.starts_with("captured(")).cloned().collect();
        if result == "win" {
            let home = party.first().map(|&k| self.craft[k].base).unwrap_or(0);
            // Salvage by what was destroyed: each destroyed class's fitted items (§15.2,
            // `salvage_fits`), then the raid's own list (`salvage_items`), each rolled with
            // its goodies chance at this difficulty.
            let mut rolls: Vec<(String, String)> = Vec::new();
            for a in actions {
                if let Some(class) = a.strip_prefix("destroyed(").and_then(|r| r.strip_suffix(')')) {
                    if let Some((_, fit)) = def.salvage_fits.iter().find(|(c, _)| c == class) {
                        rolls.extend(fit.iter().cloned());
                    }
                }
            }
            rolls.extend(raid.map(|r| def.raids[r].salvage_items.clone()).unwrap_or_default());
            for (item, table) in rolls {
                let chance = def.goodies.iter().find(|g| g.id == table).map_or(0.0, |g| g.chance(self.difficulty));
                if let Some(i) = def.items.iter().position(|x| x.id == item) {
                    if next_random(&mut self.rng) < chance {
                        self.recover_artefact(def, home, i);
                    }
                }
            }
            // The raid's kind (a probe's type, §15.3): one of `kinds`, picked from the contact
            // id (DERIVED: the original's alien AI picks it; here every kind is as likely).
            if let Some(kinds) = raid.map(|r| &def.raids[r].kinds).filter(|k| !k.is_empty()) {
                let k = (contact as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
                tokens.push(format!("kind({})", kinds[(k % kinds.len() as u64) as usize]));
            }
            if let Some(r) = raid {
                if self.raid_wins.len() < def.raids.len() {
                    self.raid_wins.resize(def.raids.len(), 0);
                }
                self.raid_wins[r] += 1;
                let id = &def.raids[r].id;
                tokens.push(format!("won({id})"));
                tokens.push(format!("won({id}#{})", self.raid_wins[r]));
            }
        }
        self.battle_events(def, &tokens);
        for a in actions {
            let (name, arg) = match a.split_once('(') {
                Some((n, rest)) => (n.trim(), rest.trim_end_matches(')').trim()),
                None => (a.trim(), ""),
            };
            match name {
                "score" => self.add_score(def, arg, battle_system),
                "money" => self.money += arg.trim_start_matches('+').parse::<f64>().unwrap_or(0.0),
                "set_flag" => {
                    if !self.flags.iter().any(|f| f == arg) {
                        self.flags.push(arg.to_string());
                    }
                }
                "salvage" => {
                    let value = def.salvage_per_kill() as f64 * kills as f64;
                    self.money += value;
                    if !raid_id.is_empty() && !self.salvaged.contains(&raid_id) {
                        self.salvaged.push(raid_id.clone());
                    }
                    self.log(format!("Salvage recovered: {value:.0}"));
                }
                "captured" if keep_prizes => {
                    if !self.salvaged.iter().any(|s| s == arg) {
                        self.salvaged.push(arg.to_string());
                    }
                    self.log(format!("Captured: {arg}"));
                }
                // `lose(<facility type>)`: the player's most recent facility of that type
                // is lost (a base type or anything else is only recorded).
                "lose" => {
                    let ft = def.logistics.as_ref().and_then(|l| l.facility_types.iter().position(|t| t.id == arg));
                    // The one at the battle's system (the contact's target base), else the
                    // most recent of that type.
                    let at_system = self
                        .contacts
                        .iter()
                        .find(|c| c.id == contact)
                        .and_then(|c| c.target_base)
                        .map(|b| self.bases[b].system);
                    let pick = ft.and_then(|t| {
                        self.logistics
                            .facilities
                            .iter()
                            .rposition(|f| f.ftype == t && Some(f.system) == at_system)
                            .or_else(|| self.logistics.facilities.iter().rposition(|f| f.ftype == t))
                    });
                    match pick {
                        Some(f) => {
                            let name = def
                                .logistics
                                .as_ref()
                                .map(|l| l.facility_types[self.logistics.facilities[f].ftype].name.clone())
                                .unwrap_or_default();
                            let at = self.systems[self.logistics.facilities[f].system].name.clone();
                            self.remove_facility(f);
                            self.notices.push(format!("{name} at {at} lost"));
                            self.log(format!("Lost: {name} at {at}"));
                        }
                        None => self.log(format!("Lost: {arg}")),
                    }
                }
                // The convoy's share settles the cargo (`convoy_result`); recorded here.
                "cargo_lost" => self.log("Convoy cargo lost".into()),
                "cargo_captured" => self.log("Convoy cargo taken by the enemy".into()),
                // `relation(owner, +8)`: a mission outcome moves a faction's standing.
                "relation" => {
                    if let Some((f, n)) = arg.split_once(',') {
                        let by = n.trim().trim_start_matches('+').parse::<f32>().unwrap_or(0.0);
                        // A stance that changes is announced as soon as the screen is back.
                        let mut events = Vec::new();
                        self.change_standing(def, f.trim(), by, &mut events);
                        for e in events {
                            if let Event::Notice(t, _) = e {
                                self.notices.push(t);
                            }
                        }
                    }
                }
                // What a mission learnt: the same actions as an event's (`campaign::intel`).
                "intel" | "advance" | "discover" | "reveal" | "track" => {
                    let table = crate::script::action::EVENT_ACTIONS;
                    if let Ok(action) = crate::script::action::parse(a, table) {
                        let mut events = Vec::new();
                        self.apply_actions(def, &[action], &mut events);
                        for e in events {
                            if let Event::Notice(t, _) = e {
                                self.notices.push(t);
                            }
                        }
                    }
                }
                _ => {} // capture and cargo outcomes: see the logistics and capture systems
            }
        }
        // Pilots: missions and kills to the leader; a killed leader may survive injured.
        let survive = def.pilots.as_ref().map_or(0.6, |p| p.survive);
        let heal = def.pilots.as_ref().map_or(14.0, |p| p.heal_days) as f64 * 24.0;
        for (n, &k) in party.iter().enumerate() {
            if let Some(p) = self.pilots.iter().position(|p| p.craft == Some(k)) {
                self.pilots[p].missions += 1;
                if n == 0 {
                    self.pilots[p].kills += kills;
                    self.pilots[p].experience += kills as f32 + 1.0;
                }
                if n == 0 && result == "killed" && self.pilots[p].state != PilotState::Dead {
                    let lives = self.roll() < survive;
                    self.pilots[p].state =
                        if lives { PilotState::Injured(self.hours + heal) } else { PilotState::Dead };
                    self.pilots[p].craft = None;
                    let t =
                        format!("{} {}", self.pilots[p].name, if lives { "ejected, injured" } else { "was killed" });
                    self.log(t);
                }
            }
        }
        if result == "killed" {
            if let Some(&k) = party.first() {
                self.remove_craft(k);
            }
        }
        // Everyone else flies home.
        for k in self.battle_party(contact) {
            let pos = self.craft[k].away.map(|(_, p)| p).unwrap_or([0.0, 0.0]);
            self.craft[k].away = Some((u32::MAX, pos));
        }
        self.story.battle_pending = true;
        if result == "win" {
            self.battle_won();
        }
        if matches!(result, "win" | "draw") {
            self.contacts.retain(|c| c.id != contact);
        }
        let how = match result {
            "win" => "won",
            "lose" => "lost",
            "killed" => "your craft was destroyed",
            "draw" => "no winner",
            "retreat" => "broken off",
            other => other,
        };
        self.log(format!("Battle with {raid_name}: {how}"));
    }

    /// Starts the original's hourly simulation against `contact` with its interception
    /// party (`auto_resolve:`): the party's craft with their fits, condition and pilots
    /// against the raid's mission's hostile roles (each at a count rolled in its range,
    /// pilots rolled as recruits), the mission's friendly roles with the party, and the
    /// targeted base's station when its type has one. The battle then runs in game time
    /// ([`autoresolve`]); its result comes back through [`Campaign::battle_result`].
    pub fn start_offscreen(
        &mut self,
        def: &StrategyDef,
        rules: &crate::content::rules::Ruleset,
        contact: u32,
    ) -> Result<(), String> {
        let ar = def.auto_resolve.as_ref().ok_or("this campaign has no auto_resolve")?;
        let c = self.contacts.iter().find(|c| c.id == contact).ok_or("no such contact")?.clone();
        let mission = rules
            .missions
            .iter()
            .find(|m| m.id == def.raids[c.raid].mission)
            .ok_or_else(|| format!("no mission '{}'", def.raids[c.raid].mission))?;
        let party = self.battle_party(contact);
        // A raid that has met the freighter it hunted fights the freighter itself.
        let freighter = self
            .aliens
            .hunts
            .iter()
            .any(|h| h.contact == contact && h.met)
            .then(|| def.alien_bases.as_ref().and_then(|a| a.freighter_class.clone()))
            .flatten()
            .filter(|_| party.is_empty());
        if party.is_empty() && freighter.is_none() {
            return Err("no craft can engage".into());
        }
        let mine = match &freighter {
            Some(f) => rules.ship_id(f).map(|id| rules.ship(id).faction),
            None => rules.ship_id(&def.hulls[self.craft[party[0]].hull].id).map(|id| rules.ship(id).faction),
        };
        // Pilot stats by name: a craft's pilot, or a recruit rolled for an enemy.
        let stats_of = |p: &Pilot| -> Vec<(String, f32)> {
            def.pilots
                .as_ref()
                .map_or(Vec::new(), |r| r.stats.iter().map(|(n, _)| n.clone()).zip(p.stats.iter().copied()).collect())
        };
        let mut people: Vec<Vec<(String, f32)>> = Vec::new();
        // (side, craft, class, fit, condition, index into `people`)
        type Planned = (u8, Option<usize>, String, Loadout, Option<[f32; 5]>, Option<usize>);
        let mut plan: Vec<Planned> = Vec::new();
        if let Some(f) = &freighter {
            let p = self.make_pilot(def);
            people.push(stats_of(&p));
            plan.push((0, None, f.clone(), Loadout::default(), None, Some(people.len() - 1)));
        }
        for &k in &party {
            let pilot = self.pilots.iter().find(|p| p.craft == Some(k)).map(stats_of);
            let who = pilot.map(|s| {
                people.push(s);
                people.len() - 1
            });
            plan.push((
                0,
                Some(k),
                def.hulls[self.craft[k].hull].id.clone(),
                self.loadout(def, k),
                self.craft[k].condition,
                who,
            ));
        }
        // The planner's size for this raid (`alien_bases.raids.sizes`): its first hostile
        // role flies that many, and its escort joins.
        let sized = aliens::size_of(self, contact).cloned();
        let mut sized_used = false;
        for role in &mission.roles {
            let Some(first) = role.classes.iter().find_map(|c| rules.ship_id(c)) else { continue };
            let faction =
                role.faction.as_deref().and_then(|f| rules.faction_id(f)).unwrap_or(rules.ship(first).faction);
            let side = match mine {
                Some(me) if rules.hostile(me, faction) => 1,
                Some(me) if me == faction => 0,
                _ => continue, // neutrals stay out of it
            };
            let mut n = role.count.0
                + ((self.roll() * (role.count.1.saturating_sub(role.count.0) + 1) as f32) as u32)
                    .min(role.count.1.saturating_sub(role.count.0));
            if let (Some(sz), 1, false) = (&sized, side, sized_used) {
                n = sz.ships;
                sized_used = true;
            }
            for _ in 0..n {
                let class = role.classes
                    [((self.roll() * role.classes.len() as f32) as usize).min(role.classes.len() - 1)]
                .clone();
                let p = self.make_pilot(def);
                people.push(stats_of(&p));
                plan.push((side, None, class, Loadout::default(), None, Some(people.len() - 1)));
            }
        }
        if let Some(e) = sized.as_ref().and_then(|s| s.escort.clone()) {
            let p = self.make_pilot(def);
            people.push(stats_of(&p));
            plan.push((1, None, e, Loadout::default(), None, Some(people.len() - 1)));
        }
        // One stat lookup per pilot (a boxed closure: the entries borrow them as
        // `&dyn Fn`, so each needs a home that outlives the entries).
        type Lookup = Box<dyn Fn(&str) -> f32>;
        let lookups: Vec<Lookup> = people
            .iter()
            .map(|s| {
                let s = s.clone();
                Box::new(move |k: &str| s.iter().find(|(n, _)| n == k).map_or(0.0, |(_, v)| *v)) as Lookup
            })
            .collect();
        let entries: Vec<autoresolve::Entry> = plan
            .iter()
            .map(|(side, craft, class, l, cond, who)| autoresolve::Entry {
                side: *side,
                craft: *craft,
                class: class.as_str(),
                beams: &l.beams,
                missiles: &l.missiles,
                fitted: (l.shields, l.armor),
                condition: *cond,
                pilot: who.map(|w| lookups[w].as_ref()),
            })
            .collect();
        let station = match c.target_base {
            Some(b) => {
                let mut rng = self.rng;
                let st = autoresolve::Offscreen::station_of(def, self, b, &mut || next_random(&mut rng));
                self.rng = rng;
                st
            }
            None => None,
        };
        let outcomes =
            mission.outcomes.iter().map(|(r, a)| (r.clone(), a.iter().map(|x| x.display()).collect())).collect();
        let o = autoresolve::Offscreen::start(ar, rules, contact, &entries, station, outcomes, self.hours);
        self.log(format!("Battle with {} under way", def.raids[c.raid].name));
        self.offscreen.push(o);
        Ok(())
    }

    /// A flown battle's damage back on craft `k` (`craft_damage`): `[hull, shield fore,
    /// aft, armour fore, aft]` as fractions.
    pub fn set_condition(&mut self, def: &StrategyDef, k: usize, v: [f32; 5]) {
        if def.craft_damage.is_some() && k < self.craft.len() {
            self.craft[k].condition = v.iter().any(|x| *x < 1.0).then_some(v);
        }
    }

    /// Is an off-screen battle being fought against `contact`?
    pub fn fighting(&self, contact: u32) -> bool {
        self.offscreen.iter().any(|o| o.contact == contact)
    }

    /// The player joins the off-screen battle against `contact` in real time (RQ-C-21,
    /// the original's "exited due to realtime resolution"): the simulation stops, its
    /// damage stays on the craft (destroyed craft are lost), and the battle is flown.
    pub fn join_offscreen(&mut self, def: &StrategyDef, contact: u32) -> bool {
        let Some(k) = self.offscreen.iter().position(|o| o.contact == contact) else { return false };
        let o = self.offscreen.remove(k);
        let out = o.outcome();
        self.apply_craft_states(def, &out.craft);
        true
    }

    /// Writes battle states back onto the craft: a condition, or the craft and its pilot
    /// lost (the original deletes both).
    fn apply_craft_states(&mut self, def: &StrategyDef, states: &[(usize, Option<[f32; 5]>)]) {
        let mut lost = Vec::new();
        for &(k, state) in states {
            if k >= self.craft.len() {
                continue;
            }
            match state {
                Some(v) if def.craft_damage.is_some() => {
                    self.craft[k].condition = v.iter().any(|x| *x < 1.0).then_some(v);
                }
                Some(_) => {}
                None => lost.push(k),
            }
        }
        lost.sort_unstable();
        for &k in lost.iter().rev() {
            if let Some(p) = self.pilots.iter().position(|p| p.craft == Some(k)) {
                self.pilots[p].state = PilotState::Dead;
                self.pilots[p].craft = None;
                let t = format!("{} was killed", self.pilots[p].name);
                self.log(t);
            }
            let t = format!("{} was destroyed", self.craft[k].name);
            self.log(t);
            self.remove_craft(k);
        }
    }

    /// A finished off-screen battle: wrecked station modules, the craft, then the
    /// mission's outcome through [`Campaign::battle_result`].
    fn offscreen_result(&mut self, def: &StrategyDef, out: autoresolve::Outcome, events: &mut Vec<Event>) {
        if let Some(b) = self.contacts.iter().find(|c| c.id == out.contact).and_then(|c| c.target_base) {
            for &m in &out.wrecked {
                if b < self.bases.len() && m < self.bases[b].modules.len() && !self.bases[b].modules[m].wrecked {
                    self.wreck_module(def, b, m, events);
                }
            }
            // The hub keeps the battle's hull damage (repaired over time, RQ-S-16).
            if let (Some(h), true) = (out.station_hull, b < self.bases.len()) {
                if def.base_types[self.bases[b].base_type].hull > 0.0 {
                    self.bases[b].hull = h;
                }
            }
        }
        self.apply_craft_states(def, &out.craft);
        // Craft that came through fly home (battle_result sends the party home).
        let result = if out.station_lost { "lose" } else { out.result.as_str() };
        self.battle_result(def, out.contact, result, &out.actions, out.kills);
        let t = format!("Auto-resolved battle: {}", result.to_uppercase());
        self.log(t.clone());
        events.push(Event::Notice(t, NoticeKind::Other));
    }

    fn remove_craft(&mut self, k: usize) {
        self.craft.remove(k);
        for u in self.offscreen.iter_mut().flat_map(|o| o.units.iter_mut()) {
            u.craft = match u.craft {
                Some(c) if c == k => None,
                Some(c) if c > k => Some(c - 1),
                other => other,
            };
        }
        for p in &mut self.pilots {
            p.craft = match p.craft {
                Some(c) if c == k => None,
                Some(c) if c > k => Some(c - 1),
                other => other,
            };
        }
    }

    /// Fits a craft with the best equipment in its base's store, slot by slot: for each
    /// slot kind the hull has (`beam`, `missile`, …), the costliest item of that kind
    /// available, as many as there are slots (a missile slot takes `rounds` of its
    /// missile). What was fitted before goes back into the store first.
    pub fn fit_best(&mut self, def: &StrategyDef, k: usize) -> Result<String, String> {
        if self.craft[k].away.is_some() {
            return Err(format!("{} is not at its base", self.craft[k].name));
        }
        let base = self.craft[k].base;
        for (_, item) in std::mem::take(&mut self.craft[k].fit) {
            self.add_stock(base, item, def.items[item].rounds);
        }
        let mut fitted = Vec::new();
        for (slot, count) in def.hulls[self.craft[k].hull].slots.clone() {
            for _ in 0..count {
                // The best item of this slot's kind with enough in store.
                let best = self.bases[base]
                    .stock
                    .iter()
                    .filter(|(i, n)| def.items[*i].kind == slot && *n >= def.items[*i].rounds)
                    .max_by(|a, b| def.items[a.0].cost.total_cmp(&def.items[b.0].cost))
                    .map(|(i, _)| *i);
                let Some(i) = best else { break };
                self.take_stock(base, i, def.items[i].rounds);
                self.craft[k].fit.push((slot.clone(), i));
                fitted.push(def.items[i].name.clone());
            }
        }
        if fitted.is_empty() {
            return Err("nothing in store fits this craft".into());
        }
        Ok(format!("{} fitted: {}", self.craft[k].name, fitted.join(", ")))
    }

    /// A craft's fit for battle ([`Loadout`]): beam item ids (one per fitted beam slot),
    /// missile item ids with their rounds, and the protection of a fitted shield and
    /// armour. Empty parts leave the class's own (its weapons, its `shields`/`armor`).
    pub fn loadout(&self, def: &StrategyDef, k: usize) -> Loadout {
        let mut l = Loadout::default();
        for (slot, i) in &self.craft[k].fit {
            let it = &def.items[*i];
            match slot.as_str() {
                "beam" => l.beams.push(it.id.clone()),
                "missile" => match l.missiles.iter_mut().find(|(id, _)| *id == it.id) {
                    Some((_, n)) => *n += it.rounds,
                    None => l.missiles.push((it.id.clone(), it.rounds)),
                },
                // One shield per craft: the strongest fitted. Armour plates add up.
                "shield" if it.protection > 0.0 => l.shields = Some(l.shields.unwrap_or(0.0).max(it.protection)),
                "armor" if it.protection > 0.0 => l.armor = Some(l.armor.unwrap_or(0.0) + it.protection),
                _ => {}
            }
        }
        l
    }

    /// Puts pilot `p` into training, or takes them out.
    pub fn set_training(&mut self, def: &StrategyDef, p: usize, on: bool) -> Result<(), String> {
        if def.pilots.as_ref().is_none_or(|r| r.train_gain <= 0.0 && r.training.is_none()) {
            return Err("this campaign has no pilot training".into());
        }
        let pilot = self.pilots.get_mut(p).ok_or("no such pilot")?;
        if pilot.state == PilotState::Dead {
            return Err(format!("{} is dead", pilot.name));
        }
        pilot.training = on;
        Ok(())
    }

    /// Dismisses pilot `p` (the original's *sack*): off the roster and out of their
    /// craft. Later pilots move up one place.
    pub fn dismiss(&mut self, p: usize) -> Result<(), String> {
        if p >= self.pilots.len() {
            return Err("no such pilot".into());
        }
        let gone = self.pilots.remove(p);
        // Their shipment goes too; later pilots' shipments move up one place.
        self.deliveries.retain(|d| d.product != Product::Pilot(p));
        for d in &mut self.deliveries {
            if let Product::Pilot(k) = &mut d.product {
                if *k > p {
                    *k -= 1;
                }
            }
        }
        self.log(format!("Dismissed: {}", gone.name));
        Ok(())
    }

    // --- Testbed cheats (the original's own: payday, knowitall, quickbase) ----------

    /// `payday`: a million more.
    pub fn cheat_payday(&mut self) {
        self.money += 1_000_000.0;
        self.log("Cheat: payday".into());
    }

    /// `knowitall`: every topic researched.
    pub fn cheat_knowitall(&mut self) {
        self.known.iter_mut().for_each(|k| *k = true);
        self.bases.iter_mut().for_each(|b| b.research = None);
        self.log("Cheat: knowitall".into());
    }

    /// `quickbase`: every base and module under construction finished now.
    pub fn cheat_quickbase(&mut self) {
        let now = self.hours;
        for b in &mut self.bases {
            b.ready_at = b.ready_at.min(now);
            for m in &mut b.modules {
                m.ready_at = m.ready_at.min(now);
            }
        }
        self.log("Cheat: quickbase".into());
    }

    /// Jump to battle: puts a ready craft with a pilot (the first found) at a detected
    /// contact at once, as if its interception had arrived. Returns the craft.
    pub fn cheat_jump(&mut self, contact: u32) -> Result<usize, String> {
        let c = self.contacts.iter().find(|c| c.id == contact).ok_or("no such contact")?;
        let pos = c.pos;
        let k = (0..self.craft.len())
            .find(|&k| {
                self.craft[k].away.is_none()
                    && self.pilots.iter().any(|p| p.craft == Some(k) && p.state == PilotState::Ready)
            })
            .ok_or("no ready craft with a pilot")?;
        self.craft[k].away = Some((contact, pos));
        self.craft[k].route.clear();
        Ok(k)
    }

    /// Assigns a pilot to a craft (a craft has one pilot).
    pub fn assign(&mut self, pilot: usize, craft: Option<usize>) {
        if let Some(c) = craft {
            for p in &mut self.pilots {
                if p.craft == Some(c) {
                    p.craft = None;
                }
            }
        }
        self.pilots[pilot].craft = craft;
    }
}

impl StrategyDef {
    /// Money per enemy destroyed when an outcome says `salvage` (`economy.salvage_per_kill`).
    pub fn salvage_per_kill(&self) -> f32 {
        self.salvage
    }
}

/// Plays a campaign for `days` with a simple automatic player: keeps every base
/// researching, builds a lab and a workshop when it can, intercepts every contact it
/// sees, and alternates battle results. Returns the campaign.
pub fn autoplay(def: &StrategyDef, seed: u64, days: f64) -> Campaign {
    autoplay_from(def, Campaign::new(def, 1, seed), days)
}

/// Plays a campaign automatically until its first arc reaches `step` (a chapter of the
/// story) or it is `max_days` old — the testbed's start-at-chapter.
pub fn autoplay_to_chapter(def: &StrategyDef, mut c: Campaign, step: usize, max_days: f64) -> Campaign {
    while def.story.arcs.first().is_some_and(|_| c.story.arc_step[0] < step) && c.hours < max_days * 24.0 {
        let days = c.hours / 24.0 + 5.0;
        c = autoplay_from(def, c, days);
    }
    c
}

/// [`autoplay`] continuing an existing campaign until it is `days` old.
pub fn autoplay_from(def: &StrategyDef, c: Campaign, days: f64) -> Campaign {
    autoplay_with(def, None, c, days)
}

/// [`autoplay_from`] with the battle rules: with them and an `auto_resolve:` section,
/// every interception is fought by the original's hourly simulation instead of the
/// alternating results; and a campaign left without craft buys the cheapest hull it
/// can and crews it (D-24).
pub fn autoplay_with(
    def: &StrategyDef,
    rules: Option<&crate::content::rules::Ruleset>,
    c: Campaign,
    days: f64,
) -> Campaign {
    autoplay_run(def, &Autoplay { rules, fleet: 1, capture: false, assault: false }, c, days)
}

/// How the automatic player plays (`--strategy-soak` options).
pub struct Autoplay<'a> {
    /// The battle rules: with them and `auto_resolve:` interceptions are fought off-screen.
    pub rules: Option<&'a crate::content::rules::Ruleset>,
    /// The craft it keeps: it buys a hull while fewer are flying or on order.
    pub fleet: usize,
    /// Test tooling: kills of classes a topic needs captured count as captures
    /// ([`Campaign::autoplay_capture`]).
    pub capture: bool,
    /// Attack the rival's nearest outpost (else base) every 10 days with the free craft,
    /// when at least two are free (`alien_bases.assault`).
    pub assault: bool,
}

/// The automatic player with its options (see [`Autoplay`]).
pub fn autoplay_run(def: &StrategyDef, o: &Autoplay, mut c: Campaign, days: f64) -> Campaign {
    let rules = o.rules;
    c.autoplay_capture = o.capture;
    if let (Some(r), None) = (rules, c.battle_rules.0.as_ref()) {
        c.battle_rules = BattleRules::of(r);
    }
    let mut battles = c.story.battles_won;
    while c.hours < days * 24.0 {
        // Fewer craft than the fleet (counting hulls on order): buy the cheapest hull
        // available, one a day, and put a ready pilot in each craft (hiring one when
        // nobody is free).
        let coming = c.deliveries.iter().filter(|d| matches!(d.product, Product::Hull(_))).count();
        if c.craft.len() + coming < o.fleet && !c.bases.is_empty() {
            let mut hulls: Vec<usize> = (0..def.hulls.len()).collect();
            hulls.sort_by(|&a, &b| def.hulls[a].cost.total_cmp(&def.hulls[b].cost));
            // The first the campaign can buy (`find` stops at the first order placed).
            let _ = hulls.into_iter().find(|&h| c.buy(def, 0, Product::Hull(h), 1).is_ok());
        }
        for k in 0..c.craft.len() {
            if c.pilots.iter().any(|p| p.craft == Some(k)) {
                continue;
            }
            let free = c.pilots.iter().position(|p| p.craft.is_none() && p.state == PilotState::Ready);
            let free = free.or_else(|| (!c.recruits.is_empty() && c.hire(def, 0).is_ok()).then(|| c.pilots.len() - 1));
            if let Some(p) = free {
                c.assign(p, Some(k));
            }
        }
        for b in 0..c.bases.len() {
            if c.bases[b].research.is_none() {
                // Event-opened topics first (the saucer examinations and the like): the
                // story waits on them.
                let open = c.researchable(def);
                let pick =
                    open.iter().copied().find(|&t| !def.research[t].unlock_on.is_empty()).or(open.first().copied());
                if let Some(t) = pick {
                    c.start_research(def, b, t).unwrap();
                }
            }
        }
        for m in ["laboratory", "workshop"] {
            if let Some(m) = def.module(m) {
                if c.money > 1_500_000.0 {
                    let _ = c.build_module(def, 0, m);
                }
            }
        }
        // Stock the store (the cheapest item that takes room): bought while rich, and
        // made while the queue is idle — so a soak meets full stores. Refusals for want
        // of room are expected.
        let cheapest = (0..def.items.len())
            .filter(|&i| def.items[i].cost > 0.0 && def.items[i].size > 0.0)
            .min_by(|&a, &b| def.items[a].cost.total_cmp(&def.items[b].cost));
        if let Some(i) = cheapest {
            if c.money > 3_000_000.0 {
                let _ = c.buy(def, 0, Product::Item(i), 4);
            }
            if c.bases[0].jobs.is_empty() && def.items[i].prod_time > 0.0 {
                let _ = c.manufacture(def, 0, Product::Item(i), 2);
            }
        }
        // Every 10 days, with two craft or more free and crewed: attack the rival's
        // outpost (else base) nearest the first base.
        if o.assault && (c.hours / 24.0) as u64 % 10 == 0 && !c.bases.is_empty() {
            let free: Vec<usize> = (0..c.craft.len())
                .filter(|&k| c.craft[k].away.is_none())
                .filter(|&k| c.pilots.iter().any(|p| p.craft == Some(k) && p.state == PilotState::Ready))
                .collect();
            let home = c.systems[c.bases[0].system].pos;
            let near = |systems: Vec<usize>| -> Option<usize> {
                (0..systems.len()).min_by(|&x, &y| {
                    distance(c.systems[systems[x]].pos, home).total_cmp(&distance(c.systems[systems[y]].pos, home))
                })
            };
            let target = match near(c.aliens.outposts.iter().map(|x| x.system).collect()) {
                Some(k) => Some(aliens::AlienPlace::Outpost(k)),
                None => near(c.aliens.bases.iter().map(|x| x.system).collect()).map(aliens::AlienPlace::Base),
            };
            if let (Some(t), true) = (target, free.len() >= 2 && c.aliens.assaults.is_empty()) {
                let _ = c.assault(def, t, &free);
            }
        }
        // The supply chain: surveys, facilities and the demand that drives them.
        logistics::autoplay_day(&mut c, def);
        // The screen shows and clears `notices`; the automatic player has no screen, so
        // it clears them here (they are on-screen only and never saved).
        c.notices.clear();
        for e in c.advance(def, 24.0) {
            match e {
                Event::Notice(t, _) if t.starts_with("Contact") => {
                    if let Some(id) = c.contacts.iter().rev().find(|x| x.detected).map(|x| x.id) {
                        let free: Vec<usize> = (0..c.craft.len()).filter(|&k| c.craft[k].away.is_none()).collect();
                        let _ = c.intercept(def, id, &free[..free.len().min(1)]);
                    }
                }
                Event::Convoy { convoy } => c.convoy_result(def, convoy, None),
                Event::Choice { event } => {
                    c.choose(def, event, 0);
                }
                Event::Mission { .. } => {
                    battles += 1;
                    c.mission_result(def, if battles % 3 == 0 { "lose" } else { "win" }, &[], 2);
                }
                Event::Ending { .. } => return c,
                Event::Card { .. } | Event::Video { .. } | Event::Cutscene { .. } => {}
                Event::Strike { facility } => c.strike_result(def, facility, None),
                Event::Survey { survey } => c.survey_result(def, survey, None),
                Event::Battle { contact } => {
                    battles += 1;
                    let fought = match (rules, def.auto_resolve.is_some()) {
                        (Some(r), true) => c.start_offscreen(def, r, contact).is_ok(),
                        _ => false,
                    };
                    if !fought {
                        let result = if battles % 3 == 0 { "retreat" } else { "win" };
                        c.battle_result(def, contact, result, &["salvage".into()], 2);
                    }
                }
                _ => {}
            }
        }
    }
    c
}

/// Turns `range` (min ≤ n ≤ max, rolled) existing systems into hidden black holes, each
/// picked at random among the others at least `spacing` from every hole already placed
/// (the original, `0x5da74e`: 4 or 5 of them, 7,500 units apart, `unknowns-2026-11.md`
/// §14.6). The last systems' black holes from `generate_map` are undone first. Stops early
/// when no system is far enough.
fn place_black_holes(systems: &mut [StarSystem], range: (u32, u32), spacing: f32, rng: &mut u64) {
    // Undo generate_map's last-systems holes: they become ordinary yellow stars.
    for s in systems.iter_mut().filter(|s| s.class == "black_hole") {
        s.class = "yellow".into();
        s.hidden = false;
    }
    let (lo, hi) = (range.0.min(range.1), range.0.max(range.1));
    let n = lo + ((next_random(rng) * (hi - lo + 1) as f32) as u32).min(hi - lo);
    let mut placed: Vec<[f32; 2]> = Vec::new();
    for _ in 0..n {
        let candidates: Vec<usize> = (0..systems.len())
            .filter(|&i| {
                systems[i].class != "black_hole" && placed.iter().all(|p| distance(*p, systems[i].pos) >= spacing)
            })
            .collect();
        if candidates.is_empty() {
            break;
        }
        let k = candidates[((next_random(rng) * candidates.len() as f32) as usize).min(candidates.len() - 1)];
        systems[k].class = "black_hole".into();
        systems[k].hidden = true;
        placed.push(systems[k].pos);
    }
}

/// Rolls a system count from a weighted table (`None` when the table is empty).
fn roll_count(table: &[(u32, f32)], rng: &mut u64) -> Option<u32> {
    let total: f32 = table.iter().map(|(_, w)| w.max(0.0)).sum();
    if table.is_empty() || total <= 0.0 {
        return None;
    }
    let mut pick = next_random(rng) * total;
    for (n, w) in table {
        pick -= w.max(0.0);
        if pick <= 0.0 {
            return Some(*n);
        }
    }
    table.last().map(|(n, _)| *n)
}

/// Makes a generated map: `count` systems scattered in a `size` rectangle, at least a
/// little apart, star classes by weight, names from the list (then numbered), and
/// `black_holes` of them hidden.
fn generate_map(
    def: &StrategyDef,
    size: [f32; 2],
    count: (u32, u32),
    names: &[String],
    black_holes: u32,
    rng: &mut u64,
) -> Vec<StarSystem> {
    let n = count.0
        + ((next_random(rng) * (count.1.saturating_sub(count.0) + 1) as f32) as u32)
            .min(count.1 - count.0.min(count.1));
    let spacing = (size[0] * size[1] / n.max(1) as f32).sqrt() * 0.4;
    let total_weight: f32 = def.star_classes.iter().map(|c| c.weight).sum();
    let mut out: Vec<StarSystem> = Vec::new();
    let mut tries = 0;
    while out.len() < n as usize && tries < n * 50 {
        tries += 1;
        let pos = [next_random(rng) * size[0], next_random(rng) * size[1]];
        if out.iter().any(|s| distance(s.pos, pos) < spacing) {
            continue;
        }
        let mut pick = next_random(rng) * total_weight;
        let class = def
            .star_classes
            .iter()
            .find(|c| {
                pick -= c.weight;
                pick <= 0.0
            })
            .map(|c| c.id.clone())
            .unwrap_or_else(|| "yellow".into());
        let k = out.len();
        let name = names.get(k).cloned().unwrap_or_else(|| format!("System {}", k + 1));
        out.push(StarSystem { id: format!("s{k}"), name, pos, class, hidden: false, planets: 0 });
    }
    // The last few are black holes, hidden until found.
    for s in out.iter_mut().rev().take(black_holes as usize) {
        s.class = "black_hole".into();
        s.hidden = true;
    }
    // Planets last, so classes and positions come out as before. The original adds 1 to
    // its class table's entry (rand % 10) and holds the result to 2–5; a pack lists the
    // results directly. A class with no list draws nothing.
    for s in out.iter_mut() {
        if let Some(c) = def.star_classes.iter().find(|c| c.id == s.class).filter(|c| !c.planets.is_empty()) {
            let k = ((next_random(rng) * c.planets.len() as f32) as usize).min(c.planets.len() - 1);
            s.planets = c.planets[k];
        }
    }
    out
}

/// Whether `product` is built from components the supply chain brings (paid for as such).
fn needs_parts(def: &StrategyDef, product: Product) -> bool {
    let Product::Hull(h) = product else { return false };
    def.logistics.as_ref().is_some_and(|l| l.hull_components.get(h).is_some_and(|c| !c.is_empty()))
}

#[cfg(test)]
pub(crate) mod tests {

    #[test]
    fn month_records_round_trip_and_activity_counts() {
        let r = MonthRecord { income: 5.0, spent: 3.0, maintenance: 2.0, balance: 9.0, score: -1.0, alien: 4, xcom: 2 };
        assert_eq!(MonthRecord::from_nums(&r.to_nums()), r);
        assert_eq!(MonthRecord::from_nums(&[1.0]).income, 1.0);
        // The activity grid: 3,750-unit cells on a 60,000-unit map, row-major.
        assert_eq!(activity_cell([0.0, 0.0], 3750.0), 0);
        assert_eq!(activity_cell([3750.0, 7499.0], 3750.0), 16 + 1);
        assert_eq!(activity_cell([70000.0, -5.0], 3750.0), 15, "clamped to the grid");
    }

    #[test]
    fn readouts_never_show_negative_zero() {
        assert_eq!(format!("{:.0}", shown(-0.0)), "0");
        assert_eq!(format!("{:.0}", shown(-0.4)), "0");
        assert_eq!(format!("{:.0}", shown(-3.0)), "-3");
        assert_eq!(format!("{:+.0}", shown(-0.2)), "+0");
    }

    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    #[test]
    fn black_holes_are_spaced_systems_picked_at_random() {
        let (d, _) = sample();
        let mut rng = 11u64;
        let mut out = generate_map(&d, [60000.0, 60000.0], (75, 75), &[], 1, &mut rng);
        place_black_holes(&mut out, (4, 5), 7500.0, &mut rng);
        let holes: Vec<[f32; 2]> = out.iter().filter(|s| s.class == "black_hole").map(|s| s.pos).collect();
        assert!((4..=5).contains(&holes.len()), "{} holes", holes.len());
        assert!(out.iter().filter(|s| s.class == "black_hole").all(|s| s.hidden));
        for (i, a) in holes.iter().enumerate() {
            for b in &holes[i + 1..] {
                assert!(distance(*a, *b) >= 7500.0);
            }
        }
    }

    #[test]
    fn finished_topics_score_by_their_level() {
        let text = SAMPLE
            .replace(
                "  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}",
                "  plasma: {size: 10, level: 3, unlocks: [items.plasma]}",
            )
            .replace("switching: keep_progress}", "switching: keep_progress, score_by_level: [250, 250, 500, 750]}");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 1);
        let t = d.topic("plasma").unwrap();
        assert_eq!(d.research[t].level, 3);
        c.start_research(&d, 0, t).unwrap();
        let before = c.month_score;
        c.advance(&d, 24.0);
        assert!(c.known[t]);
        assert_eq!(c.month_score - before, 750.0, "Level 3: 750");
    }

    #[test]
    fn artefact_topics_open_with_their_salvage_and_close_when_it_is_gone() {
        // An artefact item, a topic needing it, a goodies table that always hits, and a
        // raid whose salvage brings the artefact.
        let text = SAMPLE
            .replace(
                "  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}",
                "  plasma: {size: 1000, requires_item: wreck}",
            )
            .replace("items:\n", "items:\n  wreck: {kind: artefact, cost: 0}\n")
            .replace(
                "speed: 500, requires: flag(raids)}",
                "speed: 500, requires: flag(raids), salvage_items: [{item: wreck, goodies: always}]}",
            )
            + "goodies:\n  always: {chances: [100, 100, 100, 100, 100]}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 1);
        let t = d.topic("plasma").unwrap();
        assert!(!c.researchable(&d).contains(&t), "hidden until the artefact is recovered");
        // A won battle with salvage recovers it into the party's base.
        c.contacts.push(Contact {
            id: 7,
            raid: 0,
            pos: [0.0, 0.0],
            dest: [0.0, 0.0],
            target_base: None,
            detected: true,
            route: Vec::new(),
            plan: None,
            leaves_at: None,
        });
        c.battle_result(&d, 7, "win", &["salvage".into()], 1);
        let wreck = d.items.iter().position(|i| i.id == "wreck").unwrap();
        assert_eq!(c.stock_of(wreck), 1);
        assert!(c.researchable(&d).contains(&t), "open while the artefact is in stores");
        // Gone from the stores (sold, lost): the topic closes, and stays closed even if
        // an artefact comes back by other means (the flag was cleared).
        c.bases[0].stock.retain(|(i, _)| *i != wreck);
        assert!(!c.researchable(&d).contains(&t));
        c.bases[0].stock.push((wreck, 1));
        assert!(!c.researchable(&d).contains(&t), "only recovery sets the flag");
        // Unknown items and tables are load errors.
        let bad = text.replace("goodies: always", "goodies: never");
        assert!(build(&bad).1.iter().any(|e| e.contains("no goodies table 'never'")));
    }

    /// `--soak-capture` and `--soak-fleet` (test tooling): a won battle's kill of a class
    /// some topic needs captured counts as the capture; the automatic player keeps its fleet.
    /// With outpost freighters a hired pilot is a shipment: on the way until a freighter
    /// brings them (one cargo unit), then ready (unknowns §2.1 – 2.2).
    #[test]
    fn hired_pilots_arrive_by_freighter() {
        let text = SAMPLE.to_string()
            + "outposts: {yield_table: [[100]]}\nshipments: {capacity: 10, speed: 1000, unload: 30min, refuel: 1h}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        c.outposts.push(outposts::Outpost {
            system: 1,
            funding: 0.75,
            founded: 0.0,
            opps: vec![(1, 0)],
            freighter_free: 0.0,
        });
        c.refresh_recruits(&d);
        let before = c.pilots.len();
        c.hire(&d, 0).unwrap();
        let k = c.pilots.len() - 1;
        assert_eq!((c.pilots.len(), c.pilots[k].state), (before + 1, PilotState::Arriving));
        assert!(c.deliveries.iter().any(|x| x.product == Product::Pilot(k)));
        // A freighter loads them in the first hour and lands 3 h + 30 min later.
        c.advance(&d, 2.0);
        assert_eq!(c.pilots[k].state, PilotState::Arriving);
        c.advance(&d, 3.0);
        assert_eq!(c.pilots[k].state, PilotState::Ready);
    }

    #[test]
    fn soak_tooling_captures_and_keeps_the_fleet() {
        let text = SAMPLE.replace(
            "  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}",
            "  plasma: {size: 1000, unlock_on: [\"captured(saucer)\"]}",
        );
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let plasma = d.topic("plasma").unwrap();
        let contact = |id| Contact {
            id,
            raid: 0,
            pos: [0.0, 0.0],
            dest: [0.0, 0.0],
            target_base: None,
            detected: true,
            route: Vec::new(),
            plan: None,
            leaves_at: None,
        };
        // Off: a destroyed saucer opens nothing.
        let mut c = Campaign::new(&d, 0, 1);
        c.contacts.push(contact(1));
        c.battle_result(&d, 1, "win", &["destroyed(saucer)".into()], 1);
        assert!(!c.researchable(&d).contains(&plasma));
        // On: it counts as captured; a lost battle never does.
        let mut c = Campaign::new(&d, 0, 1);
        c.autoplay_capture = true;
        c.contacts.push(contact(2));
        c.battle_result(&d, 2, "lose", &["destroyed(saucer)".into()], 0);
        assert!(!c.researchable(&d).contains(&plasma));
        c.contacts.push(contact(3));
        c.battle_result(&d, 3, "win", &["destroyed(saucer)".into()], 1);
        assert!(c.researchable(&d).contains(&plasma));
        // The fleet: with 4 wanted and 2 flying, hulls are ordered until 4 are flying or
        // coming, one a day.
        let c = Campaign::new(&d, 0, 1);
        assert_eq!(c.craft.len(), 2);
        let c = autoplay_run(&d, &Autoplay { rules: None, fleet: 4, capture: false, assault: false }, c, 3.0);
        let coming = c.deliveries.iter().filter(|x| matches!(x.product, Product::Hull(_))).count();
        assert!(c.craft.len() + coming >= 4, "{} flying, {coming} coming", c.craft.len());
    }

    #[test]
    fn battle_events_open_special_topics_and_fits_drive_salvage() {
        // Event-gated topics, a launcher-or-torpedo topic, a destroyed class's fit.
        let text = SAMPLE
            .replace("  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}", "  plasma: {size: 1000, unlock_on: [\"captured(saucer)\", \"won(raid#2)\"]}\n  rays: {size: 1000, requires_item: [ray_launcher, ray_round]}\n  wreck_study: {size: 1000, complete_on: [\"captured(freighter)\"]}\n  scout_study: {size: 1000, unlock_on: [\"kind(scout)\"]}")
            .replace("speed: 500, requires: flag(raids)}", "speed: 500, requires: flag(raids), kinds: [scout]}")
            .replace("items:\n", "items:\n  ray_launcher: {kind: launcher, cost: 0}\n  ray_round: {kind: missile, cost: 0}\n")
            + "goodies:\n  always: {chances: [100]}\nsalvage_fits:\n  saucer: [{item: ray_round, goodies: always}]\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 1);
        let (plasma, rays, study) =
            (d.topic("plasma").unwrap(), d.topic("rays").unwrap(), d.topic("wreck_study").unwrap());
        let open = |c: &mut Campaign, t| c.researchable(&d).contains(&t);
        assert!(!open(&mut c, plasma) && !open(&mut c, rays));
        let contact = |id| Contact {
            id,
            raid: 0,
            pos: [0.0, 0.0],
            dest: [0.0, 0.0],
            target_base: None,
            detected: true,
            route: Vec::new(),
            plan: None,
            leaves_at: None,
        };
        // A won battle where a saucer was destroyed: its fit yields the torpedo round, which
        // opens the launcher-or-round topic. The first win of the raid opens nothing else.
        c.contacts.push(contact(1));
        c.battle_result(&d, 1, "win", &["destroyed(saucer)".into()], 1);
        assert!(open(&mut c, rays), "the round counts as well as the launcher");
        assert!(!open(&mut c, plasma));
        // The raid's second win opens the event-gated topic; a capture finishes another.
        c.contacts.push(contact(2));
        c.battle_result(&d, 2, "win", &["captured(freighter)".into()], 1);
        assert!(open(&mut c, plasma), "won(raid#2)");
        assert!(c.known[study], "complete_on: finished outright");
        assert_eq!(c.raid_wins, vec![2]);
        let scout = d.topic("scout_study").unwrap();
        assert!(open(&mut c, scout), "a won raid reports its kind");
    }

    #[test]
    fn goodies_tables_read_the_originals_keys() {
        let text = format!(
            "{SAMPLE}goodies:\n  beam: {{beginner: 30, experienced: 25, veteran: 15, genius: 10, superhuman: 7}}\n"
        );
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let g = &d.unwrap().goodies[0];
        assert_eq!((g.chance(0), g.chance(4), g.chance(9)), (0.3, 0.07, 0.07));
    }

    #[test]
    fn bases_price_from_the_template_repair_and_technicians_manufacture() {
        let text = SAMPLE
            .replace("template: [radar, lab],", "template: [radar, lab], price_share: 0.75, hub_cost: 100000, hull: 1000, repair: {per_minute: 2, min_step: 5, boost: {works: 2}},")
            .replace("  laser: {kind: beam, cost: 1000, sell_price: 500}", "  laser: {kind: beam, cost: 1000, sell_price: 500, prod_time: 500}")
            + "manufacture: {per_outpost: 10, per_opp: 10}\noutposts: {yield_table: [[100]]}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 1);
        // RQ-S-08: 0.75 x (hub 100,000 + radar 5,000 + lab 10,000).
        assert_eq!(c.base_price(&d, 0), 86_250.0);
        // RQ-S-16: 600 points in 300 game minutes; twice as fast with the boost module.
        c.bases[0].hull = 400.0;
        c.advance(&d, 5.0);
        assert_eq!(c.bases[0].hull, 1000.0);
        c.bases[0].hull = 400.0;
        let works = d.module("works").unwrap();
        c.bases[0].modules.push(ModuleInst { module: works, ready_at: 0.0, wrecked: false });
        c.advance(&d, 2.5);
        assert_eq!(c.bases[0].hull, 1000.0, "150 minutes with the boost");
        // RQ-S-09: two outposts with two OPPs each are 60 technicians; a 500-hour item at
        // the whole capacity takes 500 / 60 = 8.3 hours.
        let rules = d.outposts.clone().unwrap();
        c.outposts.clear();
        for s in [1, 2] {
            c.outposts.push(super::outposts::Outpost {
                system: s,
                funding: 0.75,
                founded: 0.0,
                opps: vec![(1, 0); 2],
                freighter_free: 0.0,
            });
        }
        let _ = rules;
        assert_eq!(c.technicians(d.manufacture.as_ref().unwrap()), 60.0);
        let laser = d.item("laser").unwrap();
        let before = c.stock_of(laser);
        c.manufacture(&d, 0, Product::Item(laser), 1).unwrap();
        c.advance(&d, 8.0);
        assert_eq!(c.stock_of(laser), before, "not yet after 8 hours");
        c.advance(&d, 0.5);
        assert_eq!(c.stock_of(laser), before + 1, "done after 8.3 hours");
    }

    #[test]
    fn centre_distance_is_from_the_maps_middle() {
        let (d, c) = sample();
        // The sample's systems span (0, 0) - (3000, 4000): the middle is (1500, 2000).
        assert_eq!(c.map_centre(&d), [1500.0, 2000.0]);
    }

    #[test]
    fn system_counts_roll_from_their_table() {
        let t = [(65, 11.0), (70, 10.0), (75, 70.0), (80, 9.0)];
        let mut rng = 7u64;
        let rolls: Vec<u32> = (0..400).map(|_| roll_count(&t, &mut rng).unwrap()).collect();
        assert!(rolls.iter().all(|n| [65, 70, 75, 80].contains(n)));
        let most = rolls.iter().filter(|n| **n == 75).count();
        assert!(most > 200, "75 is the common count ({most} of 400)");
        assert_eq!(roll_count(&[], &mut rng), None);
    }

    #[test]
    fn generated_maps_are_spaced_named_seeded_and_hide_black_holes() {
        let (d, _) = sample();
        let make = |seed: u64| {
            let mut rng = seed;
            generate_map(&d, [10000.0, 10000.0], (8, 12), &["Alpha".into(), "Beta".into()], 1, &mut rng)
        };
        let m = make(7);
        assert!((8..=12).contains(&m.len()), "{} systems", m.len());
        assert_eq!((m[0].name.as_str(), m[1].name.as_str()), ("Alpha", "Beta"), "names in order, then numbered");
        assert!(m[2].name.starts_with("System"));
        let spacing = (10000.0f32 * 10000.0 / m.len() as f32).sqrt() * 0.4 * 0.99;
        for (i, a) in m.iter().enumerate() {
            for b in &m[i + 1..] {
                assert!(distance(a.pos, b.pos) >= spacing * 0.9, "systems too close");
            }
        }
        let last = m.last().unwrap();
        assert!(last.hidden && last.class == "black_hole", "the last is a hidden black hole");
        assert_eq!(make(7), m, "the same seed makes the same map");
        assert_ne!(make(8), m, "another seed, another map");
    }

    pub(crate) fn sample() -> (StrategyDef, Campaign) {
        let (d, errors) = build(SAMPLE);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let c = Campaign::new(&d, 0, 42);
        (d, c)
    }

    #[test]
    fn a_new_campaign_has_its_start() {
        let (d, c) = sample();
        assert_eq!(c.bases.len(), 1);
        assert_eq!(c.bases[0].modules.len(), 2, "the template: radar and lab");
        assert_eq!(c.craft.len(), 2);
        assert_eq!(c.pilots.len(), 2);
        assert_eq!(c.pilots[1].craft, Some(1), "pilots take the craft in order");
        assert!(c.known[d.topic("basics").unwrap()]);
        assert_eq!(c.stock_of(d.item("laser").unwrap()), 2);
        assert_eq!(c.recruits.len(), 3);
        assert!(c.systems[2].hidden, "c is 4000 away: beyond the 500 + 2500 sensors");
        assert_eq!(c.date(&d).to_string(), "2084-03-01");
    }

    #[test]
    fn research_follows_prerequisites_and_unlocks() {
        let (d, mut c) = sample();
        let plasma = d.topic("plasma").unwrap();
        assert!(!c.available(&d, "items.plasma"), "locked until researched");
        c.start_research(&d, 0, plasma).unwrap();
        // 5 + 1 lab × 10 = 15 work units an hour: 1000 takes 67 hours.
        let events = c.advance(&d, 100.0);
        assert!(
            events.iter().any(|e| matches!(e, Event::Notice(t, _) if t.contains("Research complete"))),
            "{events:?}"
        );
        assert!(c.hours > 66.0 && c.hours < 68.0, "stopped at completion: {}", c.hours);
        assert!(c.known[plasma] && c.available(&d, "items.plasma"));
        assert!(c.start_research(&d, 0, plasma).is_err(), "already known");
    }

    #[test]
    fn requires_any_and_hidden_topics_wait_for_one_prerequisite_and_their_discovery() {
        let text = crate::content::strategy::tests::SAMPLE.replace(
            "  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}",
            "  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}\n  either: {size: 10, requires_any: [plasma, basics]}\n  both: {size: 10, requires: research(basics), requires_any: [plasma]}\n  secret: {size: 10, hidden: true}",
        );
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 42);
        let open = |c: &mut Campaign, id: &str| c.researchable(&d).contains(&d.topic(id).unwrap());
        assert!(open(&mut c, "either"), "basics is known: one of the two is enough");
        assert!(!open(&mut c, "both"), "requires and requires_any together");
        assert!(!open(&mut c, "secret"), "hidden until discovered");
        let mut events = Vec::new();
        let discover = crate::script::action::parse("discover(secret)", crate::script::action::EVENT_ACTIONS).unwrap();
        c.apply_actions(&d, &[discover], &mut events);
        assert!(open(&mut c, "secret"), "discovered");
        assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t.contains("New research"))));
    }

    #[test]
    fn pilots_train_up_to_their_maximum_and_can_be_dismissed() {
        let text = crate::content::strategy::tests::SAMPLE
            .replace("pool: 3, names: [Ann, Bo]}", "pool: 3, names: [Ann, Bo], training: {gain: 10, cost: 100}}");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 42);
        let before = c.pilots[0].stats[0];
        c.set_training(&d, 0, true).unwrap();
        let money = c.money;
        c.advance(&d, 24.0);
        let gained = c.pilots[0].stats[0] - before;
        assert!((gained - 10.0).abs() < 0.01 || c.pilots[0].stats[0] == 100.0, "a day's training: {gained}");
        assert!(c.money <= money - 99.0, "training costs");
        for _ in 0..20 {
            c.advance(&d, 24.0);
        }
        assert_eq!(c.pilots[0].stats[0], 100.0, "no further than the stat's maximum");
        let n = c.pilots.len();
        c.dismiss(0).unwrap();
        assert_eq!(c.pilots.len(), n - 1);
        assert!(c.dismiss(99).is_err());
    }

    #[test]
    fn the_monthly_evaluation_rates_the_month_and_runs_its_actions() {
        // Two campaigns differing only in the catch-all rating's action.
        let month = |action: &str| {
            let text = format!(
                "{}\nevaluations:\n  - {{rating: Fine, when: month_score > 0}}\n  - {{rating: Bad, do: [{action}]}}\n",
                crate::content::strategy::tests::SAMPLE
            );
            let (d, errors) = build(&text);
            assert!(errors.is_empty(), "{errors:?}");
            let d = d.unwrap();
            let mut c = Campaign::new(&d, 0, 42);
            while !c.messages.iter().any(|m| m.text.starts_with("Monthly report")) {
                c.advance(&d, 24.0);
            }
            let report = c.messages.iter().find(|m| m.text.starts_with("Monthly report")).unwrap().text.clone();
            (report, c.money)
        };
        let (report, cut) = month("\"money(-1000)\"");
        let (_, plain) = month("");
        assert!(report.ends_with("rated Bad"), "nothing scored: the catch-all: {report}");
        assert_eq!(plain - cut, 1000.0, "its action ran");
    }

    #[test]
    fn quarters_limit_the_roster_and_modules_can_be_dismantled() {
        let (d, mut c) = sample();
        c.advance(&d, 24.0 * 8.0); // the starting base's template finishes
        assert_eq!(c.quarters(&d), 6, "the hq houses six");
        c.money = 1e9;
        let mut hired = 0;
        while c.hire(&d, 0).is_ok() {
            hired += 1;
            if c.recruits.is_empty() {
                c.refresh_recruits(&d);
            }
        }
        let living = c.pilots.iter().filter(|p| p.state != PilotState::Dead).count();
        assert_eq!(living, 6, "hired {hired}, then no room");
        assert!(c.hire(&d, 0).unwrap_err().contains("quarters"));
        let n = c.bases[0].modules.len();
        let money = c.money;
        c.dismantle_module(&d, 0, 0).unwrap();
        assert_eq!(c.bases[0].modules.len(), n - 1);
        assert!(c.money > money, "half the cost back");
        assert!(c.dismantle_module(&d, 0, 99).is_err());
    }

    #[test]
    fn queues_reorder_and_cancel_and_deliveries_can_be_lost() {
        let (d, mut c) = sample();
        c.money = 1e9;
        let plasma = d.item("plasma").unwrap();
        let laser = d.item("laser").unwrap();
        c.known.iter_mut().for_each(|k| *k = true);
        c.manufacture(&d, 0, Product::Item(plasma), 3).unwrap();
        c.manufacture(&d, 0, Product::Hull(0), 1).unwrap();
        assert_eq!(c.bases[0].jobs.len(), 2);
        c.raise_job(0, 1).unwrap();
        assert!(matches!(c.bases[0].jobs[0].product, Product::Hull(0)), "moved up");
        assert!(c.raise_job(0, 0).is_err(), "the first cannot move up");
        c.cancel_job(0, 1).unwrap();
        assert_eq!(c.bases[0].jobs.len(), 1, "an unstarted job is cancelled outright");
        // Every delivery lost.
        let text = format!("{}\neconomy: {{delivery_loss: 100%}}\n", crate::content::strategy::tests::SAMPLE);
        let (d2, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d2 = d2.unwrap();
        let mut c2 = Campaign::new(&d2, 0, 42);
        let before = c2.stock_of(laser);
        c2.buy(&d2, 0, Product::Item(laser), 2).unwrap();
        let events = c2.advance(&d2, 24.0 * 30.0);
        assert_eq!(c2.stock_of(laser), before, "lost on the way");
        assert!(c2.messages.iter().any(|m| m.text.contains("was lost")), "{events:?}");
    }

    #[test]
    fn modules_bases_purchases_and_manufacture() {
        let (d, mut c) = sample();
        let lab = d.module("lab").unwrap();
        c.build_module(&d, 0, lab).unwrap();
        assert!(c.build_module(&d, 0, lab).is_err(), "the research limit is 2");
        assert_eq!(c.money, 990000.0);
        let works = d.module("works").unwrap();
        c.build_module(&d, 0, works).unwrap();
        c.buy(&d, 0, Product::Item(d.item("laser").unwrap()), 3).unwrap();
        c.buy(&d, 0, Product::Hull(0), 1).unwrap();
        while c.hours < 60.0 {
            c.advance(&d, 60.0 - c.hours);
        }
        assert_eq!(c.stock_of(d.item("laser").unwrap()), 5, "delivered after 48 h");
        assert_eq!(c.craft.len(), 3);
        assert_eq!(c.effect(&d, 0, "research_rate"), 20.0, "both labs working");
        // Manufacture (plasma guns need the research first).
        let plasma = d.item("plasma").unwrap();
        assert!(c.manufacture(&d, 0, Product::Item(plasma), 2).is_err());
        c.known[d.topic("plasma").unwrap()] = true;
        c.manufacture(&d, 0, Product::Item(plasma), 2).unwrap();
        while c.hours < 85.0 {
            c.advance(&d, 85.0 - c.hours);
        }
        assert_eq!(c.stock_of(plasma), 2, "200 work units each at 20 an hour");
        c.sell(&d, 0, d.item("laser").unwrap(), 5).unwrap();
        assert!(c.sell(&d, 0, d.item("laser").unwrap(), 1).is_err());
        // A second base: within reach of a system with no base.
        c.build_base(&d, 0, 1, "Outpost").unwrap();
        assert!(c.build_base(&d, 0, 1, "Again").is_err(), "one base per system");
    }

    #[test]
    fn craft_are_fitted_from_the_store_and_fly_their_loadout() {
        let (d, mut c) = sample();
        let laser = d.item("laser").unwrap();
        // Two lasers in store, the rocket has two beam slots.
        let msg = c.fit_best(&d, 0).unwrap();
        assert!(msg.contains("Laser") || msg.contains("laser"), "{msg}");
        assert_eq!(c.stock_of(laser), 0);
        let l = c.loadout(&d, 0);
        assert_eq!((l.beams, l.missiles, l.shields), (vec!["laser".to_string(), "laser".to_string()], vec![], None));
        assert!(c.fit_best(&d, 1).is_err(), "nothing left for the second craft");
        // Refitting returns the old fit first.
        c.fit_best(&d, 0).unwrap();
        assert_eq!(c.craft[0].fit.len(), 2);
    }

    #[test]
    fn money_flows_monthly_with_costs() {
        let (d, mut c) = sample();
        let start = c.money;
        while c.hours < MONTH + 1.0 {
            c.advance(&d, MONTH + 1.0 - c.hours);
        }
        // Stipend 100000 + 20000 × 1 base; rent 1000; lab maintenance 500; 2 × 1000
        // hull upkeep; 2 × 2000 salaries.
        assert_eq!(c.money - start, 120000.0 - 1000.0 - 500.0 - 2000.0 - 4000.0);
        assert!(c.messages.iter().any(|m| m.text.starts_with("Monthly report")));
    }

    /// The sample with the original's pilot rules (RQ-S-10, RQ-S-11).
    fn original_pilots() -> (StrategyDef, Campaign) {
        let text = SAMPLE.replace(
            "pilots: {stats: {flying: [25, 100]}, ranks: {rookie: 0, ensign: 3}, salary: 2000, recruit_fee: 5000, pool: 3, names: [Ann, Bo]}",
            "pilots:
  stats: {intelligence: [75, 75], accuracy: [60, 60], flying: [25, 25], psionics: [0, 0]}
  stat_max: 100
  ranks: {rookie: 0, ensign: 2, lieutenant: 10, lt_commander: 24, commander: 38}
  generate: {rank_roll: [0, 41, 61, 81, 96], bonus: {accuracy: {add: [0, 5, 10, 15, 20], times: intelligence}}}
  health: {max: {base: [10, 10], per_rank: [1, 1]}, per_day: 1, in_medical: 2, medical: medical}
  training: {every: 5d, stats: [accuracy, flying, psionics], factor: 0.0166667, add: 1, scale_by: intelligence, capacity: training}
  salary: {base: 4000, rank: [-1000, -500, 0, 750, 1500], brackets: {accuracy: [[25, -300], [96, 800]]}, kills: [[0, 0], [1, 50]]}
  recruit_fee: 5000
  pool: 3
  names: [Ann, Bo]",
        )
        .replace(
            "  radar: {group: sensor",
            "  bay: {group: medical, cost: 1, build_time: 1h, effects: {medical: 5, training: 5}}\n  radar: {group: sensor",
        )
        .replace("template: [radar, lab]", "template: [radar, lab, bay]");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let c = Campaign::new(&d, 0, 9);
        (d, c)
    }

    #[test]
    fn pilots_heal_train_and_are_paid_as_the_original() {
        let (d, mut c) = original_pilots();
        c.advance(&d, 2.0); // the bay is built
                            // Generated: a starting rank, its Accuracy bonus x Int / 100, health 10 + rank.
        for p in &c.pilots {
            let rank = Campaign::rank(&d, p);
            assert_eq!(p.stats[1], 60.0 + ([0.0, 5.0, 10.0, 15.0, 20.0][rank] * 0.75f32).trunc(), "{rank}");
            assert_eq!((p.max_health, p.health), (10.0 + rank as f32, 10.0 + rank as f32));
        }
        // Healing: 2 a day in the bay, so 4 -> 10+ in a few days, then flying again.
        let k = 0;
        c.pilots[k].craft = Some(0);
        let full = c.pilots[k].max_health;
        c.pilot_back(&d, 0, 4.0);
        assert!(matches!(c.pilots[k].state, PilotState::Injured(_)));
        c.advance(&d, 24.0 * 2.0);
        assert!((c.pilots[k].health - 8.0).abs() < 0.01, "{}", c.pilots[k].health);
        c.advance(&d, 24.0 * (full - 8.0) as f64 / 2.0 + 1.0);
        assert_eq!((c.pilots[k].health, c.pilots[k].state), (full, PilotState::Ready));
        // Training: a 75-Int pilot's Accuracy 60 gains trunc(0.75 x 60 x 0.1 / 6 + 1) = 1
        // in 5 days (Flying 25: +1).
        c.pilots[k].stats[1] = 60.0;
        c.set_training(&d, k, true).unwrap();
        c.advance(&d, 24.0 * 5.0);
        assert_eq!((c.pilots[k].stats[1], c.pilots[k].stats[2]), (61.0, 26.0));
        // Salary: a commander with 96 Accuracy and a kill: 4,000 + (1,500 + 800 + 50) / 12.
        c.pilots[k].experience = 40.0;
        c.pilots[k].stats[1] = 96.0;
        c.pilots[k].kills = 1;
        assert!((Campaign::salary(&d, &c.pilots[k]) - (4000.0 + 2350.0 / 12.0)).abs() < 0.01);
        // Below 0 health in battle: dead.
        c.pilot_back(&d, 0, -1.0);
        assert_eq!(c.pilots[k].state, PilotState::Dead);
        // The battle record carries the health.
        c.pilots[1].craft = Some(1);
        let rec = c.battle_pilot(&d, 1).unwrap();
        assert_eq!(
            (rec.health, rec.accuracy, rec.intelligence),
            (Some(c.pilots[1].health), c.pilots[1].stats[1], 75.0)
        );
    }

    #[test]
    fn a_pilot_who_ejected_unhurt_flies_again_after_the_days_off() {
        // With `pilots.health` a pilot can be off duty at full health (a wrecked hangar).
        let (d, mut c) = original_pilots();
        c.pilots[0].state = PilotState::Injured(c.hours + 48.0);
        c.advance(&d, 24.0);
        assert!(matches!(c.pilots[0].state, PilotState::Injured(_)));
        c.advance(&d, 25.0);
        assert_eq!(c.pilots[0].state, PilotState::Ready);
    }

    #[test]
    fn a_topic_finished_by_other_means_frees_the_base_and_tells_the_story() {
        let (d, mut c) = sample();
        let t = d.topic("plasma").unwrap();
        c.bases[0].research = Some(t);
        c.learn(t);
        assert!(c.known[t] && c.story.research_pending);
        assert_eq!(c.bases[0].research, None);
    }

    #[test]
    fn battle_damage_stays_on_craft_mends_by_the_day_and_saves() {
        let text = SAMPLE.to_string() + "craft_damage: {repair_per_day: 10%}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        c.pilots[0].craft = Some(0);
        c.pilots[1].craft = Some(1);
        // A flown battle brings craft 0 back at 30 % hull.
        c.set_condition(&d, 0, [0.3, 1.0, 1.0, 0.5, 0.5]);
        assert_eq!(c.craft[0].condition, Some([0.3, 1.0, 1.0, 0.5, 0.5]));
        // An off-screen battle running: it saves and loads with the campaign.
        c.offscreen.push(autoresolve::Offscreen {
            contact: 9,
            units: Vec::new(),
            station: None,
            began: 2.0,
            next_round: 12.0,
            last_round: 7.0,
            destroyed: vec!["saucer".into()],
            wrecked: vec![2],
            outcomes: vec![("win".into(), vec!["salvage".into()])],
        });
        let packs = [save::PackRef { id: "t".into(), version: "1".into() }];
        let back = save::read(&save::write(&c, "t", &packs), &d, &packs).unwrap();
        assert_eq!((back.craft[0].condition, back.offscreen.clone()), (c.craft[0].condition, c.offscreen.clone()));
        c.offscreen.clear();
        // A day at home: +10 % of each bank.
        c.advance(&d, 24.0);
        let v = c.craft[0].condition.unwrap();
        assert!((v[0] - 0.4).abs() < 1e-4 && (v[3] - 0.6).abs() < 1e-4, "{v:?}");
        // Joining a running battle in real time (RQ-C-21): it stops, its damage stays.
        let hurt = autoresolve::Unit {
            side: 0,
            craft: Some(0),
            class: "rocket".into(),
            hull_max: 100.0,
            hull: 20.0,
            shield_max: 10.0,
            shields: [10.0, 0.0],
            armor_max: 10.0,
            armor: [10.0, 10.0],
            beam: 1.0,
            missile: 0.0,
            rounds: 0,
            offence: 0.5,
            attack: 0.0,
            alive: true,
        };
        c.offscreen.push(autoresolve::Offscreen { contact: 4, units: vec![hurt], ..back.offscreen[0].clone() });
        assert!(c.fighting(4) && c.join_offscreen(&d, 4) && !c.fighting(4));
        assert_eq!(c.craft[0].condition, Some([0.2, 1.0, 0.0, 1.0, 1.0]));
        // A craft destroyed off-screen is lost with its pilot.
        c.apply_craft_states(&d, &[(1, None)]);
        assert_eq!(c.craft.len(), 1);
        assert_eq!(c.pilots[1].state, PilotState::Dead);
    }

    /// A save tells the level it was played at before it is read, so the app can load the
    /// content at that level first (`per_level` values resolve at load).
    #[test]
    fn a_save_names_its_difficulty_before_it_is_read() {
        let (d, errors) = build(SAMPLE);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let c = Campaign::new(&d, 1, 5);
        let packs = [save::PackRef { id: "t".into(), version: "1".into() }];
        let text = save::write(&c, "t", &packs);
        assert_eq!(save::difficulty_of(&text), Some(1));
        assert_eq!(save::difficulty_of("not: [a save"), None);
    }

    /// Content loaded at a level resolves `per_level` values at that level — the default
    /// campaign's saucer scout aims 0.15 at its first level and 0.6 at its last — and a
    /// campaign started from it takes the level (the app's New Game).
    #[test]
    fn content_resolves_per_level_values_at_the_chosen_level() {
        let load = |level: &str| {
            crate::content::Content::load(&crate::content::ContentConfig {
                pack_dirs: crate::content::checkout_dirs(),
                no_original: true,
                campaign: Some("default".into()),
                difficulty: Some(level.into()),
                ..Default::default()
            })
            .unwrap()
        };
        let first = load("cadet");
        let levels = first.rules.difficulty_levels.clone();
        let last = load(levels.last().unwrap());
        assert_eq!((first.rules.difficulty, last.rules.difficulty), (0, levels.len() - 1));
        let aim = |c: &crate::content::Content| {
            let r = &c.rules;
            r.behaviour(r.behaviour_id("saucer_scout").unwrap()).skill.aim
        };
        assert_eq!((aim(&first), aim(&last)), (0.15, 0.6));
        let def = last.rules.strategy.as_ref().unwrap();
        assert_eq!(Campaign::new(def, last.rules.difficulty, 1).difficulty, levels.len() - 1);
    }

    #[test]
    fn a_seen_contact_may_turn_on_the_base_that_saw_it() {
        // A probe heading for system b, reacting with certainty; the home base at a sees
        // 500 (hub) + 2,500 (radar) = 3,000 map units.
        let text = SAMPLE.replace(
            "raids:\n",
            "raids:\n  probe: {mission: m1, faction: enemy, every: 24h, chance: 0%, target: system, speed: 10, react_on_detect: 100%}\n",
        );
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        assert_eq!(d.raids[0].react_on_detect, 1.0);
        let mut c = Campaign::new(&d, 0, 7);
        c.advance(&d, 48.0); // the radar is built
        assert_eq!(c.sensor_range(&d, 0), 3000.0);
        let probe = |pos: [f32; 2]| Contact {
            id: 50,
            raid: 0,
            pos,
            dest: [3000.0, 0.0],
            target_base: None,
            detected: false,
            route: Vec::new(),
            plan: None,
            leaves_at: None,
        };
        // Out of range: unseen, on course.
        c.contacts.push(probe([0.0, 3500.0]));
        c.advance(&d, 0.1);
        assert!(!c.contacts[0].detected && c.contacts[0].target_base.is_none());
        // Inside: seen, and it turns on the base.
        c.contacts[0] = probe([0.0, 2900.0]);
        c.advance(&d, 0.1);
        let k = &c.contacts[0];
        assert!(k.detected);
        assert_eq!((k.target_base, k.dest), (Some(0), c.systems[c.bases[0].system].pos));
    }

    #[test]
    fn generated_systems_draw_planets_from_their_class() {
        let text = SAMPLE.to_string() + "star_classes: {yellow: {weight: 1, planets: [4]}, black_hole: {weight: 0}}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        assert_eq!(d.star_classes[0].planets, vec![4]);
        let mut rng = 3;
        let systems = generate_map(&d, [20000.0, 20000.0], (6, 6), &[], 1, &mut rng);
        assert_eq!(systems.len(), 6);
        for s in &systems {
            assert_eq!(s.planets, if s.class == "black_hole" { 0 } else { 4 }, "{}", s.class);
        }
    }

    #[test]
    fn raids_are_detected_intercepted_and_fought() {
        let (d, mut c) = sample();
        c.flags.push("raids".into()); // the sample's raid only flies once this is set
        let mut battle = None;
        let mut detected = false;
        for _ in 0..200 {
            for e in c.advance(&d, 24.0) {
                match e {
                    Event::Notice(t, _) if t.starts_with("Contact") => {
                        detected = true;
                        let id = c.contacts.iter().find(|x| x.detected).unwrap().id;
                        c.intercept(&d, id, &[0]).unwrap();
                    }
                    Event::Battle { contact } => battle = Some(contact),
                    _ => {}
                }
            }
            if battle.is_some() {
                break;
            }
        }
        assert!(detected, "a raid every day is seen on the way in");
        let id = battle.expect("the interception reached it");
        c.battle_result(&d, id, "win", &["score(station_defended)".into(), "salvage".into()], 3);
        assert!(c.contacts.iter().all(|x| x.id != id), "a won battle removes the contact");
        assert_eq!(c.score, 150.0);
        assert_eq!(c.pilots[0].kills, 3);
        assert!(c.craft[0].away.is_some(), "flying home");
        // A lost pilot: the craft is gone, the pilot injured or dead.
        let before = c.craft.len();
        c.contacts.push(Contact {
            id: 99,
            raid: 0,
            pos: [0.0, 0.0],
            dest: [0.0, 0.0],
            target_base: None,
            detected: true,
            route: Vec::new(),
            plan: None,
            leaves_at: None,
        });
        c.craft[1].away = Some((99, [0.0, 0.0]));
        c.battle_result(&d, 99, "killed", &[], 0);
        assert_eq!(c.craft.len(), before - 1);
        assert_ne!(c.pilots[1].state, PilotState::Ready);
    }

    /// RQ-C-18 end to end: the default campaign given the hourly auto-resolve fights its
    /// interceptions off-screen in game time and keeps flying (D-24).
    #[test]
    fn pilots_have_names_of_their_own_while_the_list_lasts() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            campaign: Some("default".into()),
            ..Default::default()
        })
        .unwrap();
        let def = content.rules.strategy.clone().unwrap();
        for seed in 0..20 {
            let c = Campaign::new(&def, 1, seed);
            let mut names: Vec<&str> = c.pilots.iter().chain(&c.recruits).map(|p| p.name.as_str()).collect();
            let n = names.len();
            assert!(n <= def.pilots.as_ref().unwrap().names.len(), "the list is long enough to begin with");
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), n, "seed {seed}");
        }
        // Put together from parts, in the pattern's order.
        let mut def = def;
        let rules = def.pilots.as_mut().unwrap();
        rules.name = Some("{first} \"{call}\" {last}".into());
        rules.name_parts = vec![
            ("last".into(), vec!["Frost".into()]),
            ("first".into(), vec!["Ann".into()]),
            ("call".into(), (0..40).map(|n| format!("C{n}")).collect()),
        ];
        let c = Campaign::new(&def, 1, 5);
        assert!(c.pilots.iter().all(|p| p.name.starts_with("Ann \"C") && p.name.ends_with("\" Frost")));
        // A list that is missing: the plain names.
        def.pilots.as_mut().unwrap().name_parts[0].1.clear();
        let c = Campaign::new(&def, 1, 5);
        assert!(def.pilots.as_ref().unwrap().names.contains(&c.pilots[0].name));
    }

    #[test]
    fn a_squadron_can_be_called_home_or_sent_after_another_contact() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            campaign: Some("default".into()),
            ..Default::default()
        })
        .unwrap();
        let def = content.rules.strategy.clone().unwrap();
        let mut c = Campaign::new(&def, 1, 7);
        let home = c.systems[c.bases[0].system].pos;
        let far = [home[0] + 5000.0, home[1]];
        for id in [71, 72] {
            c.contacts.push(Contact {
                id,
                raid: 0,
                pos: far,
                dest: far,
                target_base: None,
                detected: id == 71,
                route: Vec::new(),
                plan: None,
                leaves_at: None,
            });
        }
        assert_eq!(def.max_launch, 4, "the pack's `launch:` is read");
        assert!(c.recall(&def, 0).is_err(), "still in its hangar");
        c.intercept(&def, 71, &[0, 1]).unwrap();
        assert_eq!(c.squadron(0), [0, 1]);
        assert!(c.squadron(2).is_empty(), "the third stayed behind");
        assert!(c.redirect(&def, 0, 72).is_err(), "not detected");
        c.contacts[1].detected = true;
        c.redirect(&def, 1, 72).unwrap();
        assert_eq!((c.battle_party(71).len(), c.battle_party(72).len()), (0, 2), "the whole squadron turns");
        c.recall(&def, 0).unwrap();
        assert!(c.recall(&def, 0).is_err(), "it is on its way");
        c.contacts.clear();
        for _ in 0..48 {
            c.advance(&def, 1.0);
        }
        assert!(c.craft.iter().all(|k| k.away.is_none()), "home again");
    }

    #[test]
    fn interceptions_are_fought_off_screen_by_the_hour() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            campaign: Some("default".into()),
            ..Default::default()
        })
        .unwrap();
        let mut def = content.rules.strategy.clone().unwrap();
        let doc = crate::formats::yaml::parse("model: hourly\noffence: {gunnery: 1, divisor: 100}\n").unwrap();
        def.auto_resolve = crate::content::autoresolve::AutoResolveDef::parse(Some(crate::content::schema::Get(&doc)));
        def.craft_damage = Some(crate::content::autoresolve::CraftDamage { repair_per_day: 0.1 });
        let c = super::autoplay_with(&def, Some(&content.rules), Campaign::new(&def, 1, 11), 120.0);
        let fought = c.messages.iter().filter(|m| m.text.starts_with("Auto-resolved battle")).count();
        assert!(fought >= 3, "{fought} off-screen battles");
        assert!(c.messages.iter().any(|m| m.text.contains("under way")));
        // Its losses are real: craft destroyed in them are gone with their pilots.
        assert!(c.messages.iter().any(|m| m.text.ends_with("was destroyed")) || c.craft.len() == 3);
    }

    #[test]
    fn the_default_campaign_runs_six_months() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            campaign: Some("default".into()),
            ..Default::default()
        })
        .unwrap();
        let def = content.rules.strategy.as_ref().expect("the default campaign has a strategy layer");
        // Loaded through the rules builder: its evaluations reach the strategy layer.
        assert!(!def.evaluations.is_empty(), "evaluations must pass through the rules");
        let c = super::autoplay(def, 3, 180.0);
        assert!(c.hours >= 180.0 * 24.0);
        assert!(c.known.iter().filter(|k| **k).count() >= 4, "research progressed: {:?}", c.known);
        assert!(c.messages.iter().filter(|m| m.text.starts_with("Monthly report")).count() >= 5);
        assert!(c.messages.iter().any(|m| m.text.starts_with("Battle with")), "raids were fought");
        assert!(c.money > 0.0, "solvent after six months: {:.0}", c.money);
        // And it saves and loads.
        let packs = [save::PackRef { id: "default".into(), version: "test".into() }];
        let text = save::write(&c, "default", &packs);
        assert_eq!(save::read(&text, def, &packs).unwrap(), c);
    }

    #[test]
    fn testbed_cheats_do_what_they_say() {
        let (d, mut c) = sample();
        let money = c.money;
        c.cheat_payday();
        assert_eq!(c.money, money + 1_000_000.0);
        c.build_module(&d, 0, d.module("works").unwrap()).unwrap();
        c.cheat_quickbase();
        assert!(c.bases[0].modules.iter().all(|m| m.ready_at <= c.hours));
        c.cheat_knowitall();
        assert!(c.known.iter().all(|k| *k));
        c.contacts.push(Contact {
            id: 5,
            raid: 0,
            pos: [10.0, 0.0],
            dest: [0.0, 0.0],
            target_base: None,
            detected: true,
            route: Vec::new(),
            plan: None,
            leaves_at: None,
        });
        let k = c.cheat_jump(5).unwrap();
        assert_eq!(c.battle_party(5), vec![k]);
    }

    #[test]
    fn manufacture_is_paid_per_unit_and_salvage_names_the_raid_by_id() {
        let (d, mut c) = sample();
        c.build_module(&d, 0, d.module("works").unwrap()).unwrap();
        c.cheat_quickbase();
        let plasma = d.item("plasma").unwrap();
        c.known[d.topic("plasma").unwrap()] = true;
        let before = c.money;
        c.manufacture(&d, 0, Product::Item(plasma), 2).unwrap();
        assert_eq!(c.money, before, "nothing paid until a unit starts");
        c.advance(&d, 1.0);
        assert_eq!(c.money, before - 5000.0, "the first unit's cost");
        // Salvage: recorded by raid id, which salvaged(x) conditions name.
        c.contacts.push(Contact {
            id: 7,
            raid: 0,
            pos: [0.0, 0.0],
            dest: [0.0, 0.0],
            target_base: None,
            detected: true,
            route: Vec::new(),
            plan: None,
            leaves_at: None,
        });
        c.battle_result(&d, 7, "win", &["salvage".into()], 1);
        assert_eq!(c.salvaged, vec!["raid".to_string()]);
    }

    #[test]
    fn lane_maps_route_along_lanes() {
        let (d, c) = sample();
        // Lanes a-b and a-c only: b to c goes through a.
        let (a, b, cc) = (0, 1, 2);
        assert_eq!(c.lane_route(&d, b, cc), vec![c.systems[a].pos, c.systems[cc].pos]);
        assert_eq!(c.lane_route(&d, a, b), vec![c.systems[b].pos]);
        assert!(c.lane_route(&d, a, a).is_empty());
        assert_eq!(c.nearest_system([2900.0, 100.0]), b);
    }

    /// Checks that nothing in a campaign points at something that is not there.
    fn assert_consistent(def: &StrategyDef, c: &Campaign) {
        for k in &c.craft {
            assert!(k.base < c.bases.len() && k.hull < def.hulls.len(), "craft {k:?}");
        }
        for p in &c.pilots {
            assert!(p.craft.is_none_or(|k| k < c.craft.len()), "pilot {}", p.name);
        }
        for b in &c.bases {
            assert!(b.system < c.systems.len() && b.base_type < def.base_types.len());
            assert!(b.modules.iter().all(|m| m.module < def.modules.len()));
            assert!(b.research.is_none_or(|t| t < def.research.len()));
        }
        for k in &c.contacts {
            assert!(k.raid < def.raids.len() && k.target_base.is_none_or(|b| b < c.bases.len()));
            assert!(k.plan.is_none_or(|p| p < def.story.plans.len()));
        }
        for f in &c.logistics.facilities {
            assert!(f.system < c.systems.len());
        }
        assert!(c.over_capacity(def).is_empty(), "{:?}", c.over_capacity(def));
        assert!(c.money.is_finite() && c.score.is_finite());
    }

    #[test]
    fn the_default_campaign_runs_a_year_with_its_story_and_stays_consistent() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            campaign: Some("default".into()),
            ..Default::default()
        })
        .unwrap();
        let def = content.rules.strategy.as_ref().unwrap();
        // A month at a time, checking as it goes: arcs only move forward.
        let mut c = Campaign::new(def, 1, 11);
        let mut last_arc = c.story.arc_step.clone();
        for month in 1..=12 {
            let next = super::autoplay_from(def, c, month as f64 * 30.0);
            c = next;
            assert_consistent(def, &c);
            for (a, b) in c.story.arc_step.iter().zip(&last_arc) {
                assert!(a >= b, "arc progress went backwards");
            }
            last_arc = c.story.arc_step.clone();
            if c.story.ending.is_some() {
                break;
            }
        }
        assert!(c.story.arc_step[0] >= 6, "the serial has moved on: {:?}", c.story.arc_step);
        assert!(c.story.plan_started[0], "the Eclipse Engine is under way");
        // Every condition the story names evaluates without trouble along the way.
        let mut c2 = c.clone();
        for (cond, _) in def.story.defeat.iter().chain(&def.story.victory) {
            let _ = c2.holds(def, Some(cond));
        }
    }

    #[test]
    fn same_seed_same_campaign() {
        let (d, mut a) = sample();
        let mut b = Campaign::new(&d, 0, 42);
        a.advance(&d, 500.0);
        b.advance(&d, 500.0);
        assert_eq!(a, b);
    }

    /// The sample with a store limit, a depot, a hangar bay and a bunk room.
    fn with_bases() -> (StrategyDef, Campaign) {
        let text = crate::content::strategy::tests::SAMPLE
            .replace(
                "  radar: {group: sensor, cost: 5000, build_time: 1d, effects: {sensor_range: 2500}}",
                "  radar: {group: sensor, cost: 5000, build_time: 1d, effects: {sensor_range: 2500}}
  big_radar: {group: sensor, cost: 9000, build_time: 1d, effects: {sensor_range: 6000}, requires: research(plasma)}
  depot: {group: store, cost: 1000, build_time: 1h, effects: {storage: 5}, on_destroyed: [stock]}
  bay: {group: hangar, cost: 4000, build_time: 10h, effects: {hangar: 2}, on_destroyed: [craft]}
  bunk: {group: bunks, cost: 1000, build_time: 1h, effects: {quarters: 1}, on_destroyed: [pilots]}",
            )
            .replace(
                "template: [radar, lab], sensor_range: 500, hangar: 4, quarters: 6}",
                "template: [sensor, lab, bay, bunk], sensor_range: 500, hangar: 0, quarters: 1, storage: 10, placement: base_distance(system) <= 3500}",
            );
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let c = Campaign::new(&d, 0, 42);
        (d, c)
    }

    #[test]
    fn stores_hold_deliveries_and_output_to_their_capacity() {
        let (d, mut c) = with_bases();
        let (laser, plasma) = (d.item("laser").unwrap(), d.item("plasma").unwrap());
        c.money = 1e9;
        assert_eq!(c.storage(&d, 0), (Some(10.0), 2.0), "the hub's 10, two lasers in store");
        c.buy(&d, 0, Product::Item(laser), 8).unwrap();
        assert!(c.buy(&d, 0, Product::Item(laser), 1).unwrap_err().contains("on its way"), "what is coming counts");
        c.advance(&d, d.delivery as f64 + 1.0);
        assert_eq!(c.storage(&d, 0).1, 10.0);
        // Manufacture waits for room, unpaid.
        c.known[d.topic("plasma").unwrap()] = true;
        c.build_module(&d, 0, d.module("works").unwrap()).unwrap();
        c.manufacture(&d, 0, Product::Item(plasma), 1).unwrap();
        c.advance(&d, 48.0);
        assert!(!c.bases[0].jobs[0].started, "no room: the job waits");
        c.sell(&d, 0, laser, 1).unwrap();
        c.advance(&d, 24.0);
        assert_eq!(c.stock_of(plasma), 1, "made once there was room");
        // A delivery that finds no room waits (announced once) and arrives when there is.
        let depot = d.module("depot").unwrap();
        c.build_module(&d, 0, depot).unwrap();
        c.advance(&d, 2.0);
        c.buy(&d, 0, Product::Item(laser), 5).unwrap();
        let k = c.bases[0].modules.iter().position(|m| m.module == depot).unwrap();
        c.bases[0].modules[k].wrecked = true; // the depot is lost before they arrive
        let events = c.advance(&d, d.delivery as f64 + 1.0);
        assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t.contains("no room"))), "{events:?}");
        assert_eq!(c.deliveries.len(), 1);
        assert!(c.deliveries[0].held);
        assert!(c.over_capacity(&d).is_empty());
        c.repair_module(&d, 0, k).unwrap();
        c.advance(&d, 5.0);
        assert_eq!(c.storage(&d, 0), (Some(15.0), 15.0), "arrived after the repair");
        assert!(c.deliveries.is_empty());
        // A full depot cannot be dismantled: its stock would have nowhere to go.
        let err = c.dismantle_module(&d, 0, k).unwrap_err();
        assert!(err.contains("nowhere to go"), "{err}");
    }

    #[test]
    fn wrecked_modules_lose_what_they_held_until_repaired() {
        let (d, mut c) = with_bases();
        c.advance(&d, 24.0 * 8.0);
        assert_eq!(c.hangar(&d, 0), 2);
        assert_eq!(c.quarters(&d), 2);
        // Two pilots in two craft; a third hired, without a craft.
        c.money = 1e9;
        assert!(c.hire(&d, 0).unwrap_err().contains("quarters"));
        let mut events = Vec::new();
        let bay = c.bases[0].modules.iter().position(|m| def_id(&d, m) == "bay").unwrap();
        c.wreck_module(&d, 0, bay, &mut events);
        assert!(c.craft.is_empty(), "no hangar room left: both craft lost");
        assert!(c.pilots.iter().all(|p| matches!(p.state, PilotState::Injured(_))), "their pilots ejected");
        assert_eq!(c.hangar(&d, 0), 0, "a wreck does nothing");
        let bunk = c.bases[0].modules.iter().position(|m| def_id(&d, m) == "bunk").unwrap();
        c.wreck_module(&d, 0, bunk, &mut events);
        assert_eq!(c.pilots.iter().filter(|p| p.state == PilotState::Dead).count(), 1, "one bunk fewer");
        assert!(events.iter().any(|e| matches!(e, Event::Notice(t, _) if t.contains("wrecked") && t.contains("lost"))));
        // Repair: half the cost now, half the build time.
        let money = c.money;
        c.repair_module(&d, 0, bay).unwrap();
        assert_eq!(c.money, money - 2000.0);
        assert!(c.repair_module(&d, 0, bay).unwrap_err().contains("not damaged"));
        c.advance(&d, 4.0);
        assert_eq!(c.hangar(&d, 0), 0, "still under repair");
        c.advance(&d, 2.0);
        assert_eq!(c.hangar(&d, 0), 2, "working again after 5 hours");
        // A wreck is cleared for nothing.
        c.wreck_module(&d, 0, bunk, &mut events);
        let money = c.money;
        c.dismantle_module(&d, 0, bunk).unwrap();
        assert_eq!(c.money, money);
    }

    fn def_id(d: &StrategyDef, m: &ModuleInst) -> String {
        d.modules[m.module].id.clone()
    }

    #[test]
    fn templates_take_the_best_module_and_placement_decides_where() {
        let (d, mut c) = with_bases();
        assert_eq!(def_id(&d, &c.bases[0].modules[0]), "radar", "the best sensor known at the start");
        c.money = 1e9;
        // b is 3000 from the base, c 4000: only b is within 3500.
        assert!(c.build_base(&d, 0, 2, "Far").unwrap_err().contains("cannot be built"));
        c.known[d.topic("plasma").unwrap()] = true;
        c.build_base(&d, 0, 1, "Second").unwrap();
        assert_eq!(def_id(&d, &c.bases[1].modules[0]), "big_radar", "the best sensor now");
        c.advance(&d, 24.0 * 8.0);
        c.build_base(&d, 0, 2, "Far").unwrap_err();
    }

    #[test]
    fn a_whole_base_is_dismantled_with_its_craft_and_stock_moved() {
        let (d, mut c) = with_bases();
        c.money = 1e9;
        assert!(c.dismantle_base(&d, 0).unwrap_err().contains("last base"));
        c.build_base(&d, 0, 1, "Second").unwrap();
        c.advance(&d, 24.0 * 8.0);
        // The craft and the stock live at the first base; a delivery is on its way to it.
        c.buy(&d, 0, Product::Item(0), 3).unwrap();
        c.contacts.push(Contact {
            id: 99,
            raid: 0,
            pos: [0.0, 0.0],
            dest: [0.0, 0.0],
            target_base: Some(0),
            detected: false,
            route: Vec::new(),
            plan: None,
            leaves_at: None,
        });
        let money = c.money;
        c.dismantle_base(&d, 0).unwrap();
        assert_eq!(c.bases.len(), 1);
        assert_eq!(c.bases[0].name, "Second");
        assert_eq!(c.craft.len(), 2, "rehoused: the second base's bay holds two");
        assert!(c.craft.iter().all(|k| k.base == 0));
        assert_eq!(c.stock_of(0), 2, "the lasers moved");
        assert_eq!(c.deliveries[0].base, 0, "the delivery goes to the remaining base");
        assert_eq!(c.contacts.last().unwrap().target_base, None, "the raid's target is gone");
        // Half the hub's 500000 and the working modules' cost back.
        assert!(c.money >= money + 250_000.0, "{} vs {money}", c.money);
        c.advance(&d, 100.0); // and the game goes on
    }

    #[test]
    fn a_face_goes_with_its_name_and_stays_the_same() {
        let names = vec!["Ace".to_string(), "Vera".to_string()];
        assert_eq!(face_of("Vera", &names), 1);
        assert_eq!(face_of("Someone", &names), face_of("Someone", &[]), "from the letters");
        assert_ne!(face_of("Someone", &[]), face_of("Another", &[]));
    }
}
