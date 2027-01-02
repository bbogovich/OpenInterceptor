//! # Strategy data: the campaign around the battles (Stage 4)
//!
//! Everything the strategy layer plays with is pack data in the rules files (by
//! convention under `strategy/*.yaml`): the star map, what the player starts with, research
//! topics, items, hulls, base types and their modules, recurring incomes and expenses,
//! enemy raids, pilots and mission scores. This module turns those sections into typed
//! definitions ([`StrategyDef`]); the runtime that plays them is [`crate::campaign`].
//! The types are here; reading them is split by group of sections into child modules
//! (`build` calls them in order, `check` checks names, `fields` is the file schema).
//!
//! ```yaml
//! start:   {date: 2084-03-01, money: 2500000, map: reach, pilots: 4,
//!           bases: [{type: guard, system: mercury_gate, name: Gatehouse}],
//!           craft: [{hull: comet, base: 0, count: 2}], research: [lasers]}
//! maps:    {reach: {kind: fixed, systems: {mercury_gate: {pos: [1200, 800]}, …}, lanes: […]}}
//! research: {plasma: {size: 4000, requires: "research(lasers)", unlocks: [items.plasma_gun]}}
//! research_model: {mode: labs, rate: "module_count(lab) * 10"}
//! items:   {plasma_gun: {kind: beam, cost: 90000, prod_time: 600, requires: "research(plasma)"}}
//! hulls:   {comet: {cost: 400000, upkeep: 8000, speed: 900, slots: {beam: 2, missile: 2}}}
//! base_modules: {lab: {group: research, cost: 300000, build_time: 10d, maintenance: 12000,
//!                      effects: {research_rate: 10}}}
//! base_types: {guard: {cost: 1500000, build_time: 14d, max_bases: 6, limits: {research: 3},
//!                      template: [hangar, sensor], sensor_range: 1500}}
//! incomes: {stipend: {every: 30d, amount: "250000 + 50000 * bases + month_score * 100"}}
//! raids:   {saucer_raid: {mission: defend_station, faction: dominion, every: 3d, chance: 40%}}
//! pilots:  {stats: {flying: [25, 100], accuracy: [25, 100]}, ranks: {rookie: 0, ensign: 3}, …}
//! scores:  {station_defended: 150, station_lost: -300}
//! ```
//!
//! **Amounts are expressions.** Every cost-like value that a campaign might want to vary
//! (incomes, research rates, raid conditions, prerequisites) is written in the condition
//! language with the campaign context ([`crate::script::campaign`]), so formulas are data.
//! Plain numbers are expressions too. Names inside them (`research(lasers)`) are checked
//! against every id defined here when the rules load.
//!
//! **Times** are hours in the engine (`10d` and `240h` are the same). Map distances are
//! map units; `unit_ly` says how many light years one unit is (for display).

use super::schema::{Get, Unit};
use crate::formats::yaml::Node;
use crate::script::{self, Expr};

pub use capital::CapitalDef;
pub use colony::{ColonyRaider, ColonyShipsDef, PrisonersDef};
pub use hulks::{HulkKind, HulksDef};
pub use probes::{Patrol, ProbeKind, ProbesDef};
pub use reports::{About, ReportDef, ReportsDef, Section, Show};
pub use visitors::{VisitorFlight, VisitorsDef};

mod build;
mod capital;
mod check;
mod colony;
pub mod debrief;
mod economy;
mod fields;
mod hardware;
mod hulks;
mod maps;
mod outposts;
mod pilots;
mod probes;
pub mod reports;
mod research;
mod source;
mod start;
mod visitors;

/// Hours in a duration written with a time unit (`10d`, `36h`); a plain number is hours.
fn hours(g: Get, key: &str) -> Option<f32> {
    let s = g.str(key)?;
    if s.trim().chars().all(|c| c.is_ascii_digit() || c == '.') {
        return s.trim().parse().ok();
    }
    super::schema::quantity(s, Unit::Time).ok().map(|secs| secs / 3600.0)
}

/// A calendar date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Date {
    /// The day of the week, 0 = Monday (Zeller's congruence, Gregorian calendar).
    pub fn weekday(&self) -> u32 {
        let (mut y, mut m) = (self.year, self.month as i32);
        if m < 3 {
            m += 12;
            y -= 1;
        }
        let (k, j) = (y.rem_euclid(100), y.div_euclid(100));
        // h: 0 = Saturday … 6 = Friday.
        let h = (self.day as i32 + 13 * (m + 1) / 5 + k + k / 4 + j / 4 + 5 * j).rem_euclid(7);
        ((h + 5) % 7) as u32
    }

    /// Parses `YYYY-MM-DD`.
    pub fn parse(s: &str) -> Option<Date> {
        let mut it = s.trim().split('-');
        let year = it.next()?.parse().ok()?;
        let month: u32 = it.next()?.parse().ok()?;
        let day: u32 = it.next()?.parse().ok()?;
        ((1..=12).contains(&month) && (1..=31).contains(&day)).then_some(Date { year, month, day })
    }

    /// Whether `year` has a 29 February (the Gregorian rule).
    fn leap(year: i32) -> bool {
        (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
    }

    fn month_days(year: i32, month: u32) -> u32 {
        match month {
            2 if Self::leap(year) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// The date `days` whole days after this one.
    pub fn plus_days(self, days: u32) -> Date {
        let mut d = self;
        for _ in 0..days {
            d.day += 1;
            if d.day > Self::month_days(d.year, d.month) {
                d.day = 1;
                d.month += 1;
                if d.month > 12 {
                    d.month = 1;
                    d.year += 1;
                }
            }
        }
        d
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// A base the campaign starts with.
#[derive(Debug, Clone, PartialEq)]
pub struct StartBase {
    pub base_type: String,
    pub system: String,
    pub name: String,
    /// Modules beyond the base type's template.
    pub modules: Vec<String>,
}

/// Craft the campaign starts with.
#[derive(Debug, Clone, PartialEq)]
pub struct StartCraft {
    pub hull: String,
    /// Index into `start.bases`.
    pub base: usize,
    pub count: u32,
}

/// `start:` — how a new campaign begins.
#[derive(Debug, Clone, PartialEq)]
pub struct Start {
    pub date: Date,
    pub money: f32,
    pub map: String,
    pub bases: Vec<StartBase>,
    /// Generated maps: the first system is one with near neighbours, in a random half.
    pub clustered: bool,
    pub craft: Vec<StartCraft>,
    pub pilots: u32,
    /// Topics already known.
    pub research: Vec<String>,
    /// Items in stock at the first base: `(item, count)`.
    pub stock: Vec<(String, u32)>,
    /// Resources and components in the first base's store: `(id, amount)`.
    pub materials: Vec<(String, f32)>,
}

/// A star system on the map.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemDef {
    pub id: String,
    pub name: String,
    pub pos: [f32; 2],
    pub class: String,
    /// Hidden until found (a black hole).
    pub hidden: bool,
    /// Hidden from every sensor as well: only an event's `reveal(<system>)` puts it on the map.
    pub secret: bool,
    /// People can live here (`None`: the star class says).
    pub habitable: Option<bool>,
    /// What is on its orbits, from the star out (`belt`, `none`, `planet 2`; empty: drawn from
    /// the star's place). Only the map's closest level shows them.
    pub bodies: Vec<String>,
    /// Places worth knowing that belong to nobody's economy (`landmarks:`).
    pub landmarks: Vec<Landmark>,
}

/// A place in a system that is only there to be seen: a parliament in orbit, a wreck, a monument.
#[derive(Debug, Clone, PartialEq)]
pub struct Landmark {
    pub name: String,
    /// The planet it circles, counted from the star (1 = the first orbit).
    pub orbit: usize,
    /// The name of its picture among the map's `icons:`.
    pub icon: String,
    pub color: [f32; 3],
    /// What the star's description says about it.
    pub text: String,
}

/// How craft travel between systems.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Travel {
    /// Straight lines anywhere (the original).
    Free,
    /// Only along lanes.
    Lanes,
}

/// What kind of map.
#[derive(Debug, Clone, PartialEq)]
pub enum MapKind {
    /// Hand-made: the systems and lanes as written.
    Fixed,
    /// Made when a campaign starts: `count` systems in a `size` rectangle, seeded. With a
    /// `count_table` (`system_counts: {count: weight, …}`) the count is rolled from it instead
    /// (the original: 65 / 70 / 75 / 80 systems, `unknowns-2026-11.md` §13.5).
    Generated {
        size: [f32; 2],
        count: (u32, u32),
        count_table: Vec<(u32, f32)>,
        names: Vec<String>,
        seed: Option<u64>,
        black_holes: u32,
        /// With a spacing, `black_holes` is a range `[min, max]` (`black_holes_max`) and the
        /// holes are existing systems picked at random at least `black_hole_spacing` apart
        /// (the original: 4 or 5, 7,500 units, §14.6); without, the last systems become them.
        black_holes_max: u32,
        black_hole_spacing: f32,
    },
}

/// `maps.<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct MapDef {
    pub id: String,
    pub kind: MapKind,
    pub systems: Vec<SystemDef>,
    pub lanes: Vec<(String, String)>,
    /// The lanes (indices into `lanes`) that only the rival flies: the player never learns of
    /// them (`secret: yes`).
    pub secret_lanes: Vec<usize>,
    pub travel: Travel,
    /// The player starts without most of the lanes on the chart (`campaign::lanes`).
    pub uncharted: bool,
    /// Light years per map unit (display only).
    pub unit_ly: f32,
    /// How far from a base of the player's a new one may be built, map units (0: anywhere),
    /// and the colour of the disc that shows it.
    pub base_reach: f32,
    /// Instead of `base_reach`: a new base may be built wherever a base or probe of the player's
    /// has radar.
    pub base_in_radar: bool,
    pub reach_colour: [f32; 4],
    /// The ring round each star where one can be built, while its site is chosen (`None`: no
    /// rings).
    pub site_colour: Option<[f32; 4]>,
    /// Clicks open boxes: one on a squadron its orders, a double click on anything but a base
    /// what is known of it. A click then never moves the map.
    pub box_clicks: bool,
    /// A click where several things of the map overlap lists their names to choose from.
    pub name_list: bool,
    /// A contact no sensor reaches any more is lost again, until one does.
    pub lose_contacts: bool,
    /// Raids and hidden places keep to the systems this near a base, map units (0: anywhere).
    pub frontier: f32,
}

/// `star_classes.<id>`: how a generated system's star looks and how often it appears.
#[derive(Debug, Clone, PartialEq)]
pub struct StarClass {
    pub id: String,
    pub color: [f32; 3],
    pub weight: f32,
    /// An image drawn for the star on the map instead of a dot (the original: its
    /// 9 × 9 star-class icons, `original:sprite#893`…`#901`).
    pub icon: Option<String>,
    /// The system picture a zoomed-in map shows (the CSD's level 2), and how many
    /// animation frames follow it (`portrait_frames`, rows N … N + frames − 1).
    pub portrait: Option<String>,
    pub portrait_frames: u32,
    /// Planet counts a generated system of this class draws from, one at random
    /// (`planets: [2, 2, 3, ...]`; the original: ten entries per class). Empty: none.
    pub planets: Vec<u8>,
    /// Systems of this class have a planet people can live on, unless the map says.
    pub habitable: bool,
}

/// `research.<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Topic {
    pub id: String,
    pub name: String,
    /// Work units to finish.
    pub size: f32,
    pub requires: Option<Expr>,
    /// What finishing it makes available: `items.x`, `hulls.x`, `modules.x`, `base_types.x`.
    pub unlocks: Vec<String>,
    pub description: String,
    /// Not offered until a story event's `discover(<topic>)` (R-STR-005).
    pub hidden: bool,
    /// The original's Level (0 – 3): the score its completion earns
    /// (`research_model.score_by_level`).
    pub level: u32,
    /// An artefact-gated topic (the original's Prereq 127, RQ-S-03): offered only once one
    /// of these items has been recovered, and only while one stays in some base's stores
    /// (a launcher or its torpedoes both count in the original). Empty: no item.
    pub requires_item: Vec<String>,
    /// Items (any of them) that open the topic whatever its other requirements, once one is
    /// recovered and while one is in a base's stores: the short cut by salvage.
    pub opened_by_item: Vec<String>,
    /// A special topic opened by a battle event instead (§15.3): offered once any of these
    /// happened — `destroyed(<class>)`, `captured(<class>)` (captured or disabled),
    /// `won(<raid>)`, `won(<raid>#<n>)` (that raid's n-th win), `kind(<kind>)` (a won
    /// raid's kind).
    pub unlock_on: Vec<String>,
    /// Finished outright by any of these events (the original's topics 74 / 75).
    pub complete_on: Vec<String>,
    /// What a screen's 3D view shows for it (`shows:`): a ship or object class.
    /// Without it: the class of the first hull it unlocks.
    pub shows: Option<String>,
    /// The databank heading it is listed under once it is known, when no entry is about it
    /// (`category:`; none: "General").
    pub category: Option<String>,
    /// It can be studied again and again (`repeat:`): finishing it never makes it known.
    pub repeat: bool,
    /// Finishing it uses up one of its `requires_item` (`uses_item:`).
    pub uses_item: bool,
    /// What it turned out to be (`report:`), to be read once it is known. Empty: `description`
    /// serves for both.
    pub report: String,
    /// Shown before it can be begun (`early:`): while the condition holds, with this text, which
    /// says what has to be learnt first.
    pub early: Option<(Expr, String)>,
    /// Where it is studied once that is open (`slot:`; index into `research_model.slots`);
    /// `None`, or not open yet: in the laboratories.
    pub slot: Option<usize>,
    /// What happens when it is finished (`do:`).
    pub actions: Vec<crate::script::action::Action>,
}

impl Topic {
    /// The text about it once it is known.
    pub fn findings(&self) -> &str {
        if self.report.is_empty() {
            &self.description
        } else {
            &self.report
        }
    }
}

/// `captures:`: what an enemy craft that was taken is worth. Without the key a captured craft
/// yields what its class's `capture_fits` says, and only where the mission's outcome says
/// `capture`.
#[derive(Debug, Clone, PartialEq)]
pub struct CapturesDef {
    /// Every battle's prizes are kept, whether its outcome says `capture` or not.
    pub always: bool,
    /// A part comes home when more than this share of it is left.
    pub above: f32,
    /// Which item each part becomes, in lists that classes share: `(list, [(beam, missile or
    /// system id, item id)])`.
    pub parts: Vec<(String, Vec<(String, String)>)>,
    /// The classes that yield something: `(ship class, its parts list, who is aboard)`.
    pub craft: Vec<(String, Option<String>, Option<String>)>,
    /// The module effect that gives prisoners a place (`cells: cells`), one each. Without the
    /// key they need none.
    pub cells: Option<String>,
    /// What the account of the battle says of one prisoner, and of several, for whom there was
    /// no place (`expired`, `expired_many`).
    pub expired: [String; 2],
}

/// How research progresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResearchMode {
    /// The original: each base downloads one topic through its links.
    Download,
    /// Labs: the same, but described as staff working in labs.
    Labs,
}

/// `research_model:`.
#[derive(Debug, Clone, PartialEq)]
pub struct ResearchModel {
    /// The share of a topic that notes alone can ever give (`notes_limit: 90%`): the last bit is
    /// the player's own laboratories' work, so a topic is finished the usual way.
    pub notes_limit: f32,
    /// The module group research comes through (`links: downlink`): a research screen lists
    /// a base's own, and raises the alarm when one is wrecked.
    pub links: Option<String>,
    pub mode: ResearchMode,
    /// Work units per hour at one base (evaluated per base).
    pub rate: Expr,
    /// How many topics a base can have in hand at once, one laboratory each at least
    /// (`topics:`; [`crate::campaign::labs`]).
    pub topics: usize,
    /// Switching a base to another topic loses the old topic's progress.
    pub switching_loses: bool,
    /// Score for finishing a topic, by its Level (`score_by_level`; the original's 250,
    /// 250, 500, 750). Empty: none.
    pub score_by_level: Vec<f32>,
    /// Places of study beside the laboratories, for one kind of topic each (`slots:`).
    pub slots: Vec<ResearchSlot>,
}

/// One of `research_model.slots` ([`crate::campaign::slots`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ResearchSlot {
    pub id: String,
    pub name: String,
    /// It can be used once this holds.
    pub requires: Option<Expr>,
    /// Work units per hour at one base (evaluated per base).
    pub rate: Expr,
}

/// An outpost's or a platform's station for the off-screen battle: its hull and shields are
/// ship class `class`'s; the four ratings are drawn from `[from, to]`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceStation {
    pub class: String,
    pub attack: [f32; 2],
    pub defence: [f32; 2],
    pub offence: [f32; 2],
    pub evasion: [f32; 2],
}

/// `outposts:` — corporate outposts as campaign objects (RQ-S-04/05; strategy README
/// §2.2 – §2.3, verified): each pays the player monthly from its OPPs' yields, its funding
/// drifts with the month's scores in its system, it withdraws when funding falls too low,
/// and a good month brings new ones. Absent: no outposts (incomes as written).
#[derive(Debug, Clone, PartialEq)]
pub struct OutpostRules {
    /// Credits per yield point at this difficulty (the original's `ExchangeRate`, by level;
    /// `exchange_rate_from` reads it).
    pub exchange_rate: f32,
    /// OPP yield by body class (rows 1 – 3) and richness (columns 0 – 4).
    pub yield_table: Vec<Vec<f32>>,
    /// Whose outposts they are: each system has one of these (the map's `{owner}`).
    pub owners: Vec<String>,
    /// A new outpost's funding (0.75).
    pub start_funding: f32,
    /// Funding never passes this (0.95).
    pub max_funding: f32,
    /// Hours an outpost must exist before it pays (0.95 × 28 days).
    pub min_age: f32,
    /// Below this funding the outpost withdraws (0.03), costing `withdraw_cost` and moving
    /// `withdraw_score` from the player to the aliens in its system.
    pub withdraw_below: f32,
    pub withdraw_cost: f32,
    pub withdraw_score: f32,
    /// The month's evaluation: `e = X[i] + X × w0 − (A[i] + A × w1)`.
    pub pool_weights: [f32; 2],
    /// `(threshold, step)`: the first threshold ≥ e gives the step (percentage points;
    /// the change is 1 … |step| at random, with its sign).
    pub steps: Vec<(f32, f32)>,
    /// New outposts after a month the player out-scored the aliens: `[min, max]` by
    /// difficulty level, at most `growth_per_month` a month and `growth_max` in all.
    pub growth: Vec<[u32; 2]>,
    pub growth_per_month: u32,
    pub growth_max: u32,
    /// By difficulty level, `[outposts per base, how far a month may pass that]`: none are
    /// founded once there are more than so many for each of the player's bases.
    pub growth_per_base: Vec<[u32; 2]>,
    /// The month is judged, and outposts come and go, before the accounts are paid.
    pub judged_first: bool,
    /// How far an outpost's sensors see (map units; 0 = not at all).
    pub sensors: f32,
    /// Hours an outpost, and one of its platforms, is out of use after it fell
    /// (`fallen: {outpost, platform}`).
    pub fallen: [f32; 2],
    /// What losing one scores in its system, `[player, rival]`, and what it costs the player's
    /// score besides (`fallen_score`, `fallen_penalty`: `{outpost, platform}`).
    pub fallen_score: [[f32; 2]; 2],
    pub fallen_penalty: [f32; 2],
    /// Their stations in an off-screen battle (`stations: {outpost, platform}`).
    pub stations: [Option<PlaceStation>; 2],
    /// Outposts at the start, in the systems nearest the first base (`[min, max]`).
    pub start_count: [u32; 2],
    /// OPPs per outpost: one per planet of its system, at least `min_opps`, at most `max_opps`.
    pub min_opps: u32,
    pub max_opps: u32,
}

impl OutpostRules {
    /// Whose outposts stand in system `s`: the systems take the owners in turn.
    pub fn owner(&self, s: usize) -> Option<&str> {
        self.owners.get(s % self.owners.len().max(1)).map(String::as_str)
    }

    /// The yield of one OPP of body `class` (1 – 3) and `richness` (0 – 4).
    pub fn opp_yield(&self, class: u8, richness: u8) -> f32 {
        let row = self.yield_table.get((class.max(1) - 1) as usize).or(self.yield_table.last());
        row.and_then(|r| r.get(richness as usize).or(r.last())).copied().unwrap_or(0.0)
    }

    /// The funding step for an evaluation `e` (0 past the table).
    pub fn step(&self, e: f32) -> f32 {
        self.steps.iter().find(|(t, _)| *t >= e).or(self.steps.last()).map_or(0.0, |(_, s)| *s)
    }
}

/// `goodies.<id>`: a salvage chance per difficulty level (the original's `*Goodies`
/// tables, per cent from Beginner to Superhuman; `unknowns-2026-11.md` §11.2).
#[derive(Debug, Clone, PartialEq)]
pub struct Goodies {
    pub id: String,
    /// Fractions 0 – 1, by difficulty index.
    pub chances: Vec<f32>,
}

impl Goodies {
    /// The chance at difficulty `d` (the last level's past the table's end).
    pub fn chance(&self, d: usize) -> f32 {
        self.chances.get(d).or(self.chances.last()).copied().unwrap_or(0.0)
    }
}

/// `items.<id>`: equipment, ammunition and goods.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: String,
    pub name: String,
    /// beam, launcher, missile, armor, shield, engine, sensor, special, probe, mine, goods.
    pub kind: String,
    pub cost: f32,
    pub sell_price: f32,
    /// With `trade.selling`: it never fetches less than this share of what making one costs with
    /// every part bought at its dearest (0: no such promise).
    pub sell_floor: f32,
    /// What follows from selling one (`sold:`): campaign actions, for each. Such a thing is only
    /// ever sold on purpose, never as what is left over when a base is given up.
    pub sold: Vec<crate::script::action::Action>,
    /// Work units to manufacture (0 = bought only).
    pub prod_time: f32,
    /// Money to make one from its `components` (without any, making one costs `cost`).
    pub labour: f32,
    pub size: f32,
    pub requires: Option<Expr>,
    /// A missile: rounds one missile slot holds (fitting takes this many from store).
    pub rounds: u32,
    /// A shield or armour: the protection it gives when fitted ([`protection_of`]).
    pub protection: f32,
    /// An engine's thrust in battle, kN (`thrust:`, else the original's `Special`; 0: the
    /// class's own).
    pub thrust: f32,
    /// Mass it adds to a craft when fitted (RQ-S-22).
    pub mass: f32,
    /// A fitted engine's speed factor on the strategic map (the original: × 1.15, × 1.4).
    pub strategic_factor: f32,
    /// Hours a craft with it fitted can fly before it must turn back (an engine; 0: the
    /// campaign's `launch.endurance`).
    pub endurance: f32,
    /// How many systems from its base a craft with it fitted reaches (0: `launch.range`).
    pub range: u32,
    /// How far a craft with it fitted sees on the strategic map (0: `launch.sensors`).
    pub sensors: f32,
    /// Nobody can fit it before the topic that unlocks it is known, even with one in store.
    pub study: bool,
    /// An engine that needs no lanes: a craft with it flies straight across a map with
    /// `travel: lanes`.
    pub off_lanes: bool,
    /// An engine: in battle its craft is faster and quicker by this share (`speed: 20%`).
    pub speed: f32,
    /// What the hangar shows in a socket that carries it: a model set or a ship or object class
    /// (`shows:`). Without one the socket has a picture for its id or kind (`slot_icons`).
    pub shows: Option<String>,
}

/// The protection an item of `kind` gives when fitted: shield points per facing for a
/// `shield`, armour points for an `armor` (`protection:`). An item inheriting the
/// original's equipment has none: a shield's strength is its `Special` key and armour's
/// its `HitPoints` (DERIVED from the original's values).
pub fn protection_of(kind: &str, g: Get) -> Option<f32> {
    g.num("protection").or_else(|| match kind {
        "shield" => g.num("special"),
        "armor" => g.num("hit_points"),
        _ => None,
    })
}

/// The strategy clock's speeds (`clock:`): how much game time passes per real second at
/// each setting of the time controls, and what an interrupting event does to it.
///
/// ```yaml
/// clock:
///   speeds: [0, 1h, 6h, 1d, 5d]   # game time per real second; 0 is a pause
///   labels: [paused, 1 hour/s, 6 hours/s, 1 day/s, 5 days/s]
///   on_event: 0                  # the speed an event or prompt drops the clock to
///   run: 3                       # the speed the Space key toggles to
///   notices: drop                # drop | keep | ask: what a notice (a Report) does to it
///   notice_buttons: [OK, "OK (slow)"]   # with ask: keep the speed, or drop to on_event
/// ```
///
/// The original Interceptor's dial has six speeds and no pause (5 s, 1 min, 5 min,
/// 30 min, 1 h and 1 day per second); its "(5 secs)" buttons pick the slowest.
#[derive(Debug, Clone, PartialEq)]
pub struct ClockDef {
    /// Game hours per real second, one per speed.
    pub speeds: Vec<f64>,
    /// What the speed readout shows for each speed.
    pub labels: Vec<String>,
    /// The speed an event drops the clock to.
    pub on_event: usize,
    /// The speed Space toggles to from `on_event`.
    pub run: usize,
    /// What a notice (a Report prompt) does to the speed (RQ-S-18).
    pub notices: NoticeClock,
    /// With `NoticeClock::Ask`: the notice kinds that ask (`ask_for`; empty: all).
    pub ask_for: Vec<NoticeKind>,
    /// The speed the number key 1 picks (2 the next …). Default: the one after
    /// `on_event` (with a pause first, 1 is the first running speed); the original's
    /// keys 1-6 pick its six speeds from the first (`first_key: 0`).
    pub first_key: usize,
    /// Months end with the calendar's, not every 30 days.
    pub calendar_months: bool,
    /// With `NoticeClock::Ask`: the Report's two buttons — keep the speed, or drop it
    /// to `on_event` (the original: "OK" and "OK (5 secs)").
    pub notice_buttons: [String; 2],
    /// A notice kind's title (`notice_titles`; else "Report").
    pub notice_titles: Vec<(NoticeKind, String)>,
    /// More buttons of a notice kind, each opening a screen (`notice_links`): kind,
    /// caption, screen (the original: "Allocate New Research", "View UFOpedia").
    pub notice_links: Vec<(NoticeKind, String, String)>,
}

/// What a notice is about (`clock.ask_for` names these: `base_built`, `module_built`, …).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    /// A base finished building (the original's queued event 0xc).
    BaseBuilt,
    /// A module or facility finished building (event 0xb).
    ModuleBuilt,
    /// A research topic is complete.
    ResearchComplete,
    /// A delivery arrived, or waits for room.
    Delivery,
    /// The monthly report, or a survey's.
    Report,
    /// A contact detected on the sensors (the original's sightings).
    Contact,
    /// Base modules wrecked or people lost in a raid (events 2 and 6).
    Damage,
    /// An intercepted message (the event action `transmission(text)`).
    Transmission,
    /// Anything else (story, stances, raids beaten off …).
    Other,
}

impl NoticeKind {
    /// The kinds by name, for `clock.ask_for`.
    pub const NAMES: [(&'static str, NoticeKind); 9] = [
        ("base_built", NoticeKind::BaseBuilt),
        ("module_built", NoticeKind::ModuleBuilt),
        ("research_complete", NoticeKind::ResearchComplete),
        ("delivery", NoticeKind::Delivery),
        ("report", NoticeKind::Report),
        ("contact", NoticeKind::Contact),
        ("damage", NoticeKind::Damage),
        ("transmission", NoticeKind::Transmission),
        ("other", NoticeKind::Other),
    ];

    /// A kind by name.
    pub fn parse(s: &str) -> Option<NoticeKind> {
        NoticeKind::NAMES.iter().find(|(n, _)| *n == s).map(|(_, k)| *k)
    }
}

/// What a notice does to the clock (`clock.notices`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeClock {
    /// Drop to `on_event` (the engine's behaviour so far).
    Drop,
    /// Leave the speed alone.
    Keep,
    /// Ask: the Report's second button drops to `on_event`, its first keeps the speed
    /// (the original's queued-event dialogs, 0x46bdc4 → SetSpeed(0), verified).
    Ask,
}

impl Default for ClockDef {
    /// The engine's own clock: a pause and four speeds from an hour to five days per second.
    fn default() -> Self {
        ClockDef {
            speeds: vec![0.0, 1.0, 6.0, 24.0, 120.0],
            labels: ["paused", "1 hour/s", "6 hours/s", "1 day/s", "5 days/s"].iter().map(|s| s.to_string()).collect(),
            on_event: 0,
            run: 3,
            notices: NoticeClock::Drop,
            notice_buttons: ["OK".into(), "OK (slow)".into()],
            first_key: 1,
            calendar_months: false,
            ask_for: Vec::new(),
            notice_titles: Vec::new(),
            notice_links: Vec::new(),
        }
    }
}

impl ClockDef {
    /// Reads `clock:` (the default clock when it is absent). Errors name the bad key.
    pub fn parse(node: Option<&Node>, errors: &mut Vec<String>) -> ClockDef {
        let d = ClockDef::default();
        let Some(n) = node else { return d };
        let g = Get(n);
        let mut speeds = Vec::new();
        for item in g.list("speeds") {
            // `Unit::Time` gives seconds; the campaign clock counts hours.
            match super::schema::quantity(&item, Unit::Time) {
                Ok(v) if v >= 0.0 => speeds.push(v as f64 / 3600.0),
                _ => errors.push(format!("clock.speeds: '{item}' is not a time per second (e.g. 5s, 1h, 1d)")),
            }
        }
        if speeds.is_empty() {
            if !g.list("speeds").is_empty() {
                return d;
            }
            speeds = d.speeds.clone();
        }
        let mut labels: Vec<String> = g.list("labels").iter().map(|s| s.to_string()).collect();
        // Speeds without a label get one made from their rate.
        for &h in speeds.iter().skip(labels.len()) {
            labels.push(ClockDef::describe(h));
        }
        labels.truncate(speeds.len());
        let top = speeds.len() - 1;
        let index = |key: &str, default: usize, errors: &mut Vec<String>| match g.num(key) {
            Some(v) if v >= 0.0 && (v as usize) <= top => v as usize,
            Some(v) => {
                errors.push(format!("clock.{key}: {v} is not one of the {} speeds (0–{top})", speeds.len()));
                default.min(top)
            }
            None => default.min(top),
        };
        let on_event = index("on_event", 0, errors);
        let run = index("run", 3, errors);
        let notices = match g.str("notices") {
            None | Some("drop") => NoticeClock::Drop,
            Some("keep") => NoticeClock::Keep,
            Some("ask") => NoticeClock::Ask,
            Some(o) => {
                errors.push(format!("clock.notices: '{o}' is not drop, keep or ask"));
                NoticeClock::Drop
            }
        };
        let mut notice_buttons = d.notice_buttons;
        match g.list("notice_buttons").as_slice() {
            [] => {}
            [ok, slow] => notice_buttons = [ok.clone(), slow.clone()],
            _ => errors.push("clock.notice_buttons: expected two captions [keep, slow]".into()),
        }
        let first_key = index("first_key", on_event + 1, errors);
        let mut ask_for = Vec::new();
        for k in g.list("ask_for") {
            match NoticeKind::parse(&k) {
                Some(kind) => ask_for.push(kind),
                None => errors.push(format!(
                    "clock.ask_for: '{k}' is not one of {}",
                    NoticeKind::NAMES.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
                )),
            }
        }
        let mut kind_of = |key: &str, k: &str| {
            let kind = NoticeKind::parse(k);
            if kind.is_none() {
                let known = NoticeKind::NAMES.map(|(n, _)| n).join(", ");
                errors.push(format!("clock.{key}: '{k}' is not one of {known}"));
            }
            kind
        };
        let mut notice_titles = Vec::new();
        for (k, v) in g.map("notice_titles") {
            if let (Some(kind), Some(t)) = (kind_of("notice_titles", k), v.as_str()) {
                notice_titles.push((kind, t.to_string()));
            }
        }
        let mut notice_links = Vec::new();
        for (k, v) in g.map("notice_links") {
            let Some(kind) = kind_of("notice_links", k) else { continue };
            for link in v.as_seq().unwrap_or(&[]).iter().map(Get) {
                if let (Some(label), Some(open)) = (link.str("label"), link.str("open")) {
                    notice_links.push((kind, label.to_string(), open.to_string()));
                }
            }
        }
        ClockDef {
            speeds,
            labels,
            on_event,
            run,
            notices,
            notice_buttons,
            first_key,
            calendar_months: g.bool("calendar_months").unwrap_or(false),
            ask_for,
            notice_titles,
            notice_links,
        }
    }

    /// Whether a notice of this kind asks (`notices: ask` and in `ask_for`, or `ask_for`
    /// empty).
    pub fn asks(&self, kind: NoticeKind) -> bool {
        self.notices == NoticeClock::Ask && (self.ask_for.is_empty() || self.ask_for.contains(&kind))
    }

    /// A short button caption for a rate of `hours` per second ("||", "5s", "30m", "1d").
    pub fn short(hours: f64) -> String {
        let s = hours * 3600.0;
        let (v, unit) = match s {
            s if s <= 0.0 => return "||".to_string(),
            s if s < 60.0 => (s, "s"),
            s if s < 3600.0 => (s / 60.0, "m"),
            s if s < 86400.0 => (s / 3600.0, "h"),
            s => (s / 86400.0, "d"),
        };
        format!("{v:.0}{unit}")
    }

    /// A readout for a rate of `hours` game hours per real second ("paused", "5 secs/s").
    pub fn describe(hours: f64) -> String {
        let s = hours * 3600.0;
        let (v, one, many) = match s {
            s if s <= 0.0 => return "paused".to_string(),
            s if s < 60.0 => (s, "sec", "secs"),
            s if s < 3600.0 => (s / 60.0, "min", "mins"),
            s if s < 86400.0 => (s / 3600.0, "hour", "hours"),
            s => (s / 86400.0, "day", "days"),
        };
        let v = v.round();
        format!("{v:.0} {}/s", if v == 1.0 { one } else { many })
    }
}

/// One rating of `evaluations: [{rating, when, do}]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Evaluation {
    pub rating: String,
    /// `None`: always (a last, catch-all rating).
    pub when: Option<Expr>,
    pub actions: Vec<crate::script::action::Action>,
}

/// The sockets of a screen's ring, in order: the hard point each has, as its slot kind and
/// number within that kind (from 0), or `None` for a closed one.
pub type Ring = Vec<Option<(String, usize)>>;

/// `hulls.<id>`: the strategy side of a ship class (same id).
#[derive(Debug, Clone, PartialEq)]
pub struct Hull {
    pub id: String,
    /// What the screens call it (default: its id as words).
    pub name: String,
    pub cost: f32,
    pub prod_time: f32,
    /// Money to build one from its `components` (without any, building one costs `cost`).
    pub labour: f32,
    /// Per month.
    pub upkeep: f32,
    /// Map units per hour.
    pub speed: f32,
    /// Slot kind → count.
    pub slots: Vec<(String, u32)>,
    /// Which socket of a screen's ring each hard point has, by layout name (`sockets:
    /// {weapons: [none, missile 1, beam 1, ...]}`): slot kind and number within its kind,
    /// from 0; `None`: a closed socket.
    pub sockets: Vec<(String, Ring)>,
    /// Slot kinds that are never left empty: what is in them can be exchanged, not taken out.
    pub fixed: Vec<String>,
    /// What the class carries where nothing of a slot kind is fitted, as item ids in the order
    /// of its hard points (`standard: {beam: [laser_cannon, laser_cannon]}`), for the screens
    /// to show.
    pub standard: Vec<(String, Vec<String>)>,
    /// What the works mount on a new one, by slot kind: for each hard point which of the
    /// equipment available then it takes from `factory_fit` (`factory: {beam: [1, 1, 2, 2]}`:
    /// 1 the best, 2 the next best, 0 nothing). Kinds left out keep the class's own.
    pub factory: Vec<(String, Vec<u32>)>,
    pub requires: Option<Expr>,
    /// Mass, for `speed_by_mass` (RQ-S-22); 0 = use `speed`.
    pub mass: f32,
    /// It carries people, not guns: it has its own crew, flies along on rescues and is
    /// never the player's own craft.
    pub transport: bool,
    /// A grappler (`grappler: yes`): like a transport it has its own crew and is never the
    /// player's, but it goes along to fight's end and brings home a disabled enemy
    /// (`crate::mission::recovery`).
    pub grappler: bool,
    /// How many systems from its base it reaches by itself, if more than `launch.range`.
    pub range: u32,
    /// Hours it can fly by itself, if more than `launch.endurance`.
    pub endurance: f32,
}

/// `base_modules.<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleDef {
    pub id: String,
    pub name: String,
    /// Limits group (`research`, `hangar`, …).
    pub group: String,
    pub cost: f32,
    /// Hours to build.
    pub build_time: f32,
    /// The module it can be made from (`upgrades: radar`): a base that has one turns it into
    /// this, and the old one works until the new one is ready.
    pub upgrades: Option<String>,
    /// What that costs, and the hours it takes.
    pub upgrade_cost: f32,
    pub upgrade_time: f32,
    /// Per month.
    pub maintenance: f32,
    /// Named campaign quantities it adds while working.
    pub effects: Vec<(String, f32)>,
    pub requires: Option<Expr>,
    /// What is lost with it when a raid wrecks it (`on_destroyed: [craft, pilots, stock]`).
    pub on_destroyed: Vec<Loss>,
    /// Its part in an auto-resolved battle at its base (`auto_resolve:`).
    pub auto_resolve: Option<super::autoresolve::Weights>,
}

/// A consequence of losing a module (`base_modules.<id>.on_destroyed`): what no longer
/// has room at the base once the module stops working is lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loss {
    /// Craft at the base beyond its remaining hangar room are destroyed (their pilots
    /// eject, injured).
    Craft,
    /// Pilots beyond the remaining quarters are killed (those not flying a craft first).
    Pilots,
    /// The base's stock beyond its remaining store capacity is destroyed.
    Stock,
}

/// `base_types.<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct BaseType {
    pub id: String,
    pub name: String,
    pub cost: f32,
    pub build_time: f32,
    pub max_bases: u32,
    /// Most modules per group.
    pub limits: Vec<(String, u32)>,
    /// Module groups in which a new module takes the old one's place, at its full price and
    /// time, instead of being refused at the limit.
    pub replaces: Vec<String>,
    /// Modules a new base comes with. An entry names a module, or a module **group**:
    /// then the best module of that group available when the base is ordered (the
    /// costliest; see `Campaign::template_modules`).
    pub template: Vec<String>,
    /// Which modules a `template` group takes first, best first; one that is not named here
    /// comes after all that are, by its price.
    pub prefer: Vec<String>,
    /// The hub alone: map units of sensor range, craft and pilots housed.
    pub sensor_range: f32,
    pub hangar: f32,
    pub quarters: f32,
    /// Store capacity of the hub (item sizes); 0 = a base type without a store limit.
    pub storage: f32,
    /// The store has a limit even where the hub itself holds nothing (`storage_limited`).
    pub storage_limited: bool,
    /// Where a base may be built: a campaign condition over the candidate `system`
    /// (`base_distance(system) <= 9000`); `None` = anywhere.
    pub placement: Option<Expr>,
    /// The price from the template (RQ-S-08, README §3.1): when above 0, a new base costs
    /// this share of `hub_cost` + the template's modules (the original: 0.75); else `cost`.
    pub price_share: f32,
    pub hub_cost: f32,
    /// The hub's hull points (the original: the station chart's HP1), 0 = no hull.
    pub hull: f32,
    /// Hull repair (RQ-S-16): `per_minute` points a game minute, at least `min_step` a step,
    /// times each `boost` module's factor while one works (the original: 2, 5,
    /// AdvancedDamageControl × 2).
    pub repair_per_minute: f32,
    pub repair_min_step: f32,
    pub repair_boost: Vec<(String, f32)>,
    /// Hull points an unopposed strike takes.
    pub strike_damage: f32,
    /// Its station in an auto-resolved battle (`auto_resolve:`); `None`: no station.
    pub auto_resolve: Option<super::autoresolve::StationDef>,
    /// How a screen's 3D view shows it (`view:`); `None`: nothing is shown.
    pub view: Option<BaseView>,
    /// It is a capital ship (`capital:`).
    pub capital: Option<CapitalDef>,
}

impl BaseType {
    /// The most modules of a group it takes. A base has no limit where its type names none;
    /// a ship has no place for what its type does not name.
    pub fn limit(&self, group: &str) -> u32 {
        let named = self.limits.iter().find(|(g, _)| g == group).map(|(_, n)| *n);
        named.unwrap_or(if self.capital.is_some() { 0 } else { u32::MAX })
    }
}

/// `base_types.<id>.view` — the base in a screen's `model` widget: the hub's object class,
/// and on its attachment points the classes standing for the modules built there.
#[derive(Debug, Clone, PartialEq)]
pub struct BaseView {
    /// The hub's class (`objects.<id>`).
    pub class: String,
    /// The hub's attachment points in the order modules fill them (an index, or an OBJ
    /// model's `slot_<name>` name). Modules past the last point are not shown.
    pub slots: Vec<String>,
    /// Attachment point → the module ids or groups it takes. One not listed takes any. Where a
    /// base type lists any, a module needs a free point that takes it to be built.
    pub takes: Vec<(String, Vec<String>)>,
    /// What is part of the hub itself, not a module of the player's: attachment point → class.
    pub fixed: Vec<(String, String)>,
    /// A battle over this base has the base as it is: its own modules where they stand, and its
    /// damage. (Capital ships always do.)
    pub fights: bool,
    /// Module id, module group or `default` → the class that stands for it.
    pub modules: Vec<(String, String)>,
    /// The module groups that defend the base (pointed out by `overlay(defences)`).
    pub defences: Vec<String>,
    /// Module group → the colour it is pointed out in there. With any, only the groups named here
    /// are pointed out; without, all of `defences`.
    pub defence_marks: Vec<(String, [f32; 3])>,
    /// The colour of the ring round the module chosen in a list (`None`: no ring, as in the
    /// original).
    pub chosen: Option<[f32; 3]>,
    /// The colour of the wire frame in which a module, or the base itself, stands while it is being
    /// built; what is ready of it is solid. `None`: it is shown whole, in amber.
    pub wire: Option<[f32; 3]>,
}

impl BaseView {
    /// Reads the `view:` of a base type's mapping.
    pub fn of(base_type: &Node) -> Option<BaseView> {
        BaseView::parse(Get(base_type))
    }

    fn parse(g: Get) -> Option<BaseView> {
        let v = Get(g.node("view")?);
        Some(BaseView {
            class: v.str("class")?.to_string(),
            slots: v.list("slots"),
            takes: v
                .node("takes")
                .map_or(vec![], |t| v.map("takes").iter().map(|(k, _)| (k.clone(), Get(t).list(k))).collect()),
            fixed: v.map("fixed").iter().filter_map(|(k, n)| n.as_str().map(|c| (k.clone(), c.to_string()))).collect(),
            fights: v.bool("fights").unwrap_or(false),
            defences: v.list("defences"),
            chosen: v.nums("chosen").and_then(|c| c.try_into().ok()),
            wire: v.nums("wire").and_then(|c| c.try_into().ok()),
            defence_marks: v
                .node("defence_marks")
                .map_or(vec![], |t| v.map("defence_marks").iter().map(|(k, _)| (k.clone(), Get(t).nums(k))).collect())
                .into_iter()
                .filter_map(|(k, c)| Some((k, c?.try_into().ok()?)))
                .collect(),
            modules: v
                .map("modules")
                .iter()
                .filter_map(|(k, n)| n.as_str().map(|c| (k.clone(), c.to_string())))
                .collect(),
        })
    }

    /// Whether the defences view points out a module group (`Some`), and in which colour (`None`:
    /// the usual one).
    pub fn defence_mark(&self, group: &str) -> Option<Option<[f32; 3]>> {
        if self.defence_marks.is_empty() {
            return self.defences.iter().any(|g| g == group).then_some(None);
        }
        self.defence_marks.iter().find(|(g, _)| g == group).map(|(_, c)| Some(*c))
    }

    /// Whether attachment point `slot` (an index into `slots`) is made for a module. `takes` may
    /// name one point (`dock3`) or, without its number, all of a kind (`dock`).
    pub fn takes(&self, slot: usize, m: &ModuleDef) -> bool {
        let Some(name) = self.slots.get(slot) else { return false };
        let kind = name.trim_end_matches(|c: char| c.is_ascii_digit());
        let find = |key: &str| self.takes.iter().find(|(s, _)| s == key);
        let only = find(name).or_else(|| find(kind).filter(|_| !kind.is_empty()));
        only.is_none_or(|(_, kinds)| kinds.iter().any(|k| *k == m.id || *k == m.group))
    }

    /// The class standing for a module: by its id, else its group, else `default`.
    pub fn class_of(&self, m: &ModuleDef) -> Option<&str> {
        [m.id.as_str(), m.group.as_str(), "default"]
            .iter()
            .find_map(|key| self.modules.iter().find(|(k, _)| k == key))
            .map(|(_, c)| c.as_str())
    }
}

/// `shipments:` — deliveries carried by the outposts' freighters (RQ-S-19/21, unknowns §2):
/// purchases and finished manufacture queue as shipments; an idle freighter at an outpost
/// loads them in order into `capacity` units (a hull fills it), flies to the base at
/// `speed` map units an hour, unloads for `unload` and refuels for `refuel` hours, and flies
/// home.
#[derive(Debug, Clone, PartialEq)]
pub struct ShipmentRules {
    pub capacity: f32,
    pub speed: f32,
    pub unload: f32,
    pub refuel: f32,
    /// Hours until an outpost has another freighter for one that was shot down (0: the lost
    /// one's place in the timetable is taken at once).
    pub replace: f32,
    /// Goods that find no room on arrival are sent back for their price, not kept waiting.
    pub refund_no_room: bool,
    /// A freighter lost to raiders scores this for the player and for the rival, where its
    /// outpost is.
    pub lost_score: [f32; 2],
}

/// `launch:` — the rules of craft under way (all optional: a campaign without them has
/// craft that fly for ever, see nothing, and always take orders).
#[derive(Debug, Clone, PartialEq)]
pub struct FlightRules {
    /// Hours a squadron flies before it is sent home (`None`: no limit).
    pub endurance: Option<f32>,
    /// A craft goes only where its fuel takes it there and back, and turns home while it still
    /// has enough for the way.
    pub round_trip: bool,
    /// How many systems away from its base a craft's own motor takes it, along the lanes
    /// (`None`: anywhere). A fitted engine may reach farther ([`ItemDef::range`]).
    pub range: Option<u32>,
    /// The share of its speed a craft keeps once that time is up.
    pub empty_speed: f32,
    /// How far a craft under way sees, unless something it carries sees farther.
    pub sensors: f32,
    /// The module group its home base needs working to give it orders in flight.
    pub orders_need: Option<String>,
}

/// `tempo:` — how many operations the enemy flies a month, instead of dice for every raid
/// (`campaign::tempo`).
#[derive(Debug, Clone, PartialEq)]
pub struct Tempo {
    /// Operations in the first month, the second, …; the last number stays.
    pub months: Vec<f32>,
    /// Hours of peace after an alarm, and at the start.
    pub gap: f32,
    pub first: f32,
    pub climax: Option<Climax>,
}

/// `ambushes:` — attacks on squadrons under way between the stars, of which nobody is warned
/// ([`crate::campaign::ambush`]).
#[derive(Debug, Clone, PartialEq)]
pub struct AmbushDef {
    /// The chance for each hour that a squadron is under way.
    pub chance: f32,
    /// Hours without another one.
    pub gap: f32,
    /// How far from every star and base a squadron must be, in map units.
    pub clear: f32,
    /// Ids of the raids that lie in wait.
    pub raids: Vec<String>,
    /// The share of their usual launches that wingmen allow themselves: they were on their way
    /// to another battle, and what they fire here is missing there.
    pub missile_use: f32,
    /// The prompt; `{craft}`, `{enemy}` and `{place}` are filled in.
    pub title: String,
    pub text: String,
}

/// `veiled:` — a faction nobody has seen yet. Until the flag is set it flies nothing against the
/// player, and nothing it does is reported; whoever it would have sent, somebody else flies.
#[derive(Debug, Clone, PartialEq)]
pub struct Veil {
    pub faction: String,
    /// The campaign flag that lifts it for good.
    pub until: String,
    /// The raid that takes the place of its raiders (`logistics.response`), if any.
    pub meanwhile: Option<String>,
}

/// The great attack that may end a month (`tempo.climax`).
#[derive(Debug, Clone, PartialEq)]
pub struct Climax {
    pub chance: f32,
    /// The first and the last day of the month for it.
    pub days: [f32; 2],
    /// Ids of raids.
    pub raids: Vec<String>,
}

/// `pursuit:` — raiders with a target do not stop for whoever comes to meet them
/// (`campaign::pursuit`). Without it every meeting is a battle where it happens.
#[derive(Debug, Clone, PartialEq)]
pub struct Pursuit {
    /// The chance that the first meeting on the way is a battle.
    pub catch: f32,
    /// The chance per hour that craft close behind them catch them after that.
    pub chase: f32,
    /// How fast they run, as a multiple of the fastest craft behind them.
    pub pace: f32,
    /// The player is warned when they are this many hours from their target (0: not).
    pub alarm: f32,
    /// Hours they stay at a base before they strike.
    pub siege: f32,
}

/// `production_priorities:` — how a queue's jobs share the workers. Without it the first job
/// takes them all.
#[derive(Debug, Clone, PartialEq)]
pub struct Priorities {
    /// Each level's name and the share of the workers it asks for, least first.
    pub levels: Vec<(String, f32)>,
    /// The level a new job starts at.
    pub start: usize,
    /// With fewer jobs than this, jobs at the starting level split what is left evenly.
    pub even_below: usize,
    /// The original's sum for that split: what is left over *all* the jobs, not over those
    /// still to come, so two jobs get 50 % and 25 % and the rest stand idle.
    pub idle_rest: bool,
}

/// `manufacture:` — production by outpost technicians (RQ-S-09, README §2.5): capacity is
/// `per_outpost` + `per_opp` × its OPPs technicians for each outpost; a job gains one work
/// unit per technician-hour, queue order across bases taking the capacity first.
#[derive(Debug, Clone, PartialEq)]
pub struct ManufactureRules {
    pub per_outpost: f32,
    pub per_opp: f32,
    /// What takes work to make (`prod_time`) is only made, never bought ready.
    pub exclusive: bool,
    /// The whole order is paid when it is placed; what is not made of it is refunded.
    pub pay_order: bool,
}

/// What a raid heads for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaidTarget {
    Base,
    System,
}

/// `raids.<id>`: an enemy flight the campaign launches now and then; meeting it is a battle.
#[derive(Debug, Clone, PartialEq)]
pub struct Raid {
    pub id: String,
    pub name: String,
    pub mission: String,
    /// The battle flown when it has reached a facility (`siege`); none: the strikes' own.
    pub siege: Option<String>,
    /// The battle flown when it is met on its way (`pursuit:`), `mission` being the one at its
    /// target. It then makes for that target rather than stop for whoever meets it.
    pub en_route: Option<String>,
    pub faction: String,
    /// What the alert says when it is found (default: `words.alert_text`).
    pub sighted: Option<String>,
    /// Hours between rolls.
    pub every: f32,
    pub chance: f32,
    pub requires: Option<Expr>,
    pub target: RaidTarget,
    /// Map units per hour.
    pub speed: f32,
    /// The chance that a contact, once a base's sensors see it, turns on that base
    /// (`react_on_detect`, per level; the original: 25 + 10 × level %). 0: never.
    pub react_on_detect: f32,
    /// Arriving unopposed it attacks what is there (`strikes`, default yes). No: a courier
    /// or a supply run, which just gets through.
    pub strikes: bool,
    /// It does not fly: it is at one system for this many hours (`stays: 20d`), such as a
    /// hidden outpost the player has learnt of.
    pub stays: Option<f32>,
    /// The system it stays at or flies to, or a kind of facility: then one of the systems that
    /// have such a facility, whoever owns it (`at`; `None`: any that suits).
    pub at: Option<String>,
    /// The system it sets out from, or a faction: then one of its places (`from`; `None`: from
    /// far away).
    pub from: Option<String>,
    /// On a map with lanes it sets out this many lanes from its target, or from the farthest
    /// star there is (`jumps`; not used with `from`).
    pub jumps: Option<u32>,
    /// Whether it may come again once it has been there (`after`; `None`: whenever its time is).
    pub after: Option<super::offers::After>,
    /// The player knows of it from the moment it is there, whatever the sensors see (`known`).
    pub known: bool,
    /// Only the player can settle it: it is never left to fight itself out (`must_fly`).
    pub must_fly: bool,
    /// Craft sent there take a transport along (`transport`), as on a rescue.
    pub transport: bool,
    /// The mission flown once it is attacking a ship: a convoy or a survey ship (`ambush`).
    pub ambush: Option<String>,
    /// Arriving, it leaves the map and this story event fires (`fires`): the battle that awaits it
    /// there is a mission of the story. Nobody can go out to meet it.
    pub fires: Option<String>,
    /// There is a capital ship in it (`capital`): the map calls it a strike force.
    pub capital: bool,
    /// It disturbs the research of bases near it (`jams`).
    pub jams: Option<Jams>,
    /// Artefacts a won battle may recover: `(item, goodies table)` — each
    /// rolled once with the table's chance at the campaign's difficulty (RQ-S-03).
    pub salvage_items: Vec<(String, String)>,
    /// What each launch of this raid may be (`kinds:`, e.g. the original's seven probe
    /// types): one is picked per contact, and a won battle reports it as `kind(<kind>)`.
    pub kinds: Vec<String>,
}

/// `raids.<id>.jams`: while such a contact is within `radius` of a base, the base loses
/// `share` of its research rate (1: all of it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jams {
    /// Map units.
    pub radius: f32,
    /// 0 to 1.
    pub share: f32,
    /// How many of one base's downlinks (`research_model.links`) it cuts off instead: those
    /// deliver nothing, the others all they did. Several such contacts cut off more.
    pub links: u32,
}

/// `incomes.<id>` and `expenses.<id>`: an amount every so often.
#[derive(Debug, Clone, PartialEq)]
pub struct Flow {
    pub id: String,
    pub name: String,
    pub every: f32,
    pub amount: Expr,
    /// `when`: it is only paid while this holds.
    pub when: Option<Expr>,
}

/// `pilots:`.
#[derive(Debug, Clone, PartialEq)]
pub struct PilotRules {
    /// Stat → [min, max].
    pub stats: Vec<(String, [f32; 2])>,
    /// Rank → experience needed (ascending).
    pub ranks: Vec<(String, f32)>,
    /// Per month.
    pub salary: f32,
    pub recruit_fee: f32,
    /// Hiring costs the recruit's own pay for a year less this, in place of `recruit_fee`.
    pub fee_year_less: Option<f32>,
    /// Candidates on offer per outpost, at most `pool`; they are then not exchanged each
    /// month, only made up to that number (0: `pool` new ones every month).
    pub pool_per_outpost: u32,
    /// Candidates offered at a time.
    pub pool: u32,
    pub names: Vec<String>,
    /// Their pictures (`faces:`), the first name's first; other names take one by their
    /// letters.
    pub faces: Vec<String>,
    /// Pictures by first name instead (`face_sets: [{names, faces}]`): the first set whose
    /// names hold a pilot's gives the picture (men's and women's, say).
    pub face_sets: Vec<(Vec<String>, Vec<String>)>,
    /// Names put together from lists instead (`name: '{first} {last}'`, `name_parts:
    /// {first: [..], last: [..]}`): the pattern, and each part's list.
    pub name: Option<String>,
    pub name_parts: Vec<(String, Vec<String>)>,
    /// Days to heal an injury.
    pub heal_days: f32,
    /// Chance that a pilot shot down survives (injured).
    pub survive: f32,
    /// Training (R-STR-008): stat points gained a day by a pilot in training (up to the
    /// stat's maximum) and its cost a day; 0 gain = no training.
    pub train_gain: f32,
    pub train_cost: f32,
    /// The original's training instead (`training: {every: 5d, ...}`): see [`Training`].
    pub training: Option<Training>,
    /// The original's salary (`salary: {base, rank, brackets, ...}`): see [`SalaryTable`].
    /// `None`: the flat `salary`.
    pub salary_table: Option<SalaryTable>,
    /// The original's generator extras (`generate:`): see [`Generate`].
    pub generate: Option<Generate>,
    /// Pilot health (`health:`): see [`HealthRules`]. `None`: injuries last `heal_days`.
    pub health: Option<HealthRules>,
    /// The most a stat can reach by training or a generator bonus (`stat_max:`; `None`:
    /// each stat's own range maximum).
    pub stat_max: Option<f32>,
    /// The original's promotions (`promotion:`): see [`Promotion`]. `None`: the leader alone
    /// gains, a point for the mission and one for each ship destroyed.
    pub promotion: Option<Promotion>,
    /// A pilot shot down is brought home from a field that was won, and missing from one that
    /// was not (`rescue: field_held`), instead of the `survive` chance.
    pub rescue: bool,
}

/// `pilots.promotion: {stats: {stamina: [0, 3, 3, 3, 3], ...}, health: [1, 5]}`: after each
/// mission every pilot who came back is judged by `kill points / missions + missions`; above
/// the next rank's `ranks` figure they rise, one rank a mission.
#[derive(Debug, Clone, PartialEq)]
pub struct Promotion {
    /// What each stat gains, by the new rank; with a stat named, scaled by it / 100.
    pub stats: Vec<(String, Vec<f32>, Option<String>)>,
    /// Added to the health and its maximum, rolled.
    pub health: [f32; 2],
}

impl PilotRules {
    /// The most stat `k` can reach.
    pub fn ceiling(&self, k: usize) -> f32 {
        self.stat_max.unwrap_or_else(|| self.stats.get(k).map_or(f32::MAX, |(_, r)| r[1]))
    }
}

/// `pilots.training: {every: 5d, stats: [accuracy, flying, psionics], factor: 0.016667,
/// add: 1, scale_by: intelligence, capacity: training}` (the original's `0x40f55c`, strategy
/// README §5.1): every `every` a pilot in training gains, in each of `stats`,
/// `trunc(scale_by / 100 × stat × factor + add)` up to the stat's maximum; at most the
/// bases' `capacity` effect (5 per Training module) train, the rest drop out.
#[derive(Debug, Clone, PartialEq)]
pub struct Training {
    pub every: f32,
    pub stats: Vec<String>,
    pub factor: f32,
    pub add: f32,
    pub scale_by: Option<String>,
    pub capacity: Option<String>,
}

/// `pilots.salary: {base: 4000, rank: [...], brackets: {stat: [[from, bonus], ...]},
/// kills: [[from, bonus], ...], max_health: [...]}` (the original's `0x410297`, §5.2): a
/// month's pay is `base + (rank bonus + every bracket bonus) / 12`; a bracket list gives
/// the bonus of the last entry whose `from` the value reaches (the first when none does).
#[derive(Debug, Clone, PartialEq)]
pub struct SalaryTable {
    pub base: f32,
    pub rank: Vec<f32>,
    pub brackets: Vec<(String, Vec<[f32; 2]>)>,
    pub kills: Vec<[f32; 2]>,
    pub max_health: Vec<[f32; 2]>,
}

impl SalaryTable {
    /// The bonus a bracket list gives for `v`.
    pub fn bracket(list: &[[f32; 2]], v: f32) -> f32 {
        list.iter().rposition(|e| v >= e[0]).or((!list.is_empty()).then_some(0)).map_or(0.0, |k| list[k][1])
    }
}

/// `pilots.generate: {rank_roll: [0, 41, 61, 81, 96], bonus: {stamina: [0, 3, 6, 9, 12],
/// accuracy: {add: [0, 5, 10, 15, 20], times: intelligence}}}` (the original's generator
/// `0x40e8b6`, verified): a recruit's starting rank is the last threshold a 1–100 roll
/// reaches; each stat with a `bonus` gains the rank's entry (times `times / 100`,
/// truncated), up to its maximum.
#[derive(Debug, Clone, PartialEq)]
pub struct Generate {
    pub rank_roll: Vec<f32>,
    pub bonus: Vec<(String, Vec<f32>, Option<String>)>,
}

/// `pilots.health: {max: {base: [5, 15], per_rank: [1, 5]}, per_day: 1, in_medical: 2,
/// medical: medical, fly_from: 100%}` (strategy README §5.1): a recruit's maximum health
/// is rolled (and the pilot starts at it); every day each pilot heals `per_day`, or
/// `in_medical` while the bases' `medical` effect has room; a pilot below `fly_from` of
/// the maximum is grounded, at or below 0 out cold, below 0 dead.
#[derive(Debug, Clone, PartialEq)]
pub struct HealthRules {
    pub max: super::behaviour::HealthRoll,
    pub per_day: f32,
    pub in_medical: f32,
    pub medical: Option<String>,
    pub fly_from: f32,
}

/// The whole strategy layer of a campaign.
#[derive(Debug, Clone, PartialEq)]
pub struct StrategyDef {
    /// Every id above, in one table: expression names index it.
    pub names: Vec<String>,
    pub start: Start,
    pub map: MapDef,
    pub star_classes: Vec<StarClass>,
    pub research: Vec<Topic>,
    pub research_model: ResearchModel,
    /// Deliveries by outpost freighter (`shipments:`), if the campaign has them.
    pub shipments: Option<ShipmentRules>,
    /// Strategic speed by mass (`speed_by_mass: [[mass bound, map units a second], …]`,
    /// RQ-S-22): a craft whose hull has a `mass` moves at its band's speed × 3600 an hour,
    /// times its fitted engines' best `strategic_factor`. Empty: hull `speed`.
    pub speed_by_mass: Vec<[f32; 2]>,
    /// How much of its equipment's price a new craft's own price takes in (0: it comes free).
    pub craft_equipment: f32,
    /// Guns, launchers and shields destroyed in battle leave their slots (`economy.parts_lost`).
    pub parts_lost: bool,
    /// What a craft sells for: the share of its hull's price, and of its equipment's (0: not sold).
    pub craft_sale: [f32; 2],
    /// Production by outpost technicians (`manufacture:`), if the campaign has it.
    pub manufacture: Option<ManufactureRules>,
    /// Outposts as campaign objects (`outposts:`), if the campaign has them.
    pub outposts: Option<OutpostRules>,
    pub items: Vec<Item>,
    pub hulls: Vec<Hull>,
    pub modules: Vec<ModuleDef>,
    pub base_types: Vec<BaseType>,
    pub raids: Vec<Raid>,
    /// What new ships are fitted with, by slot kind: indices into `items`, best first
    /// (`factory_fit: {beam: [phase_cannon, …, laser_cannon]}`). The last of a kind is the
    /// basic issue: what a ship carries while nothing of the kind is fitted.
    pub factory_fit: Vec<(String, Vec<usize>)>,
    /// Salvage by destroyed class (`salvage_fits: {<class>: [{item, goodies}]}`, §15.2):
    /// what a destroyed enemy of that class may yield.
    pub salvage_fits: Vec<(String, Vec<(String, String)>)>,
    /// What a captured craft of a class yields (`capture_fits:`, written like `salvage_fits`).
    pub capture_fits: Vec<(String, Vec<(String, String)>)>,
    /// What is stripped from a captured craft, and who is found in it (`captures:`).
    pub captures: Option<CapturesDef>,
    /// Salvage chance tables (`goodies:`).
    pub goodies: Vec<Goodies>,
    pub incomes: Vec<Flow>,
    pub expenses: Vec<Flow>,
    pub pilots: Option<PilotRules>,
    /// The most craft one mission takes (`launch: {max_craft: 5}`); 0: no limit.
    pub max_launch: usize,
    /// And the most grapplers that go along besides (`launch: {max_grapplers: 3}`).
    pub max_grapplers: usize,
    /// The launch dialog opens with no craft chosen (`launch: {choose: none}`), rather than
    /// with all that are ready.
    pub launch_empty: bool,
    /// A quantity on an order form stops where the money or the room does
    /// (`economy.order_limits`).
    pub order_limits: bool,
    pub flights: FlightRules,
    pub pursuit: Option<Pursuit>,
    pub tempo: Option<Tempo>,
    /// How hard each faction tries (`escalation:`); empty: nobody ever comes in better craft.
    pub escalation: super::escalation::Escalation,
    pub ambushes: Option<AmbushDef>,
    /// What becomes of capital ships left adrift (`hulks:`); `None`: nothing.
    pub hulks: Option<HulksDef>,
    pub veil: Option<Veil>,
    pub priorities: Option<Priorities>,
    /// The rival's bases and outposts (`alien_bases:`); `None`: raids by their schedules.
    pub alien_bases: Option<super::aliens::AlienBasesDef>,
    /// The original's hourly auto-resolve (`auto_resolve:`); `None`: one roll of odds.
    pub auto_resolve: Option<super::autoresolve::AutoResolveDef>,
    /// Battle damage stays on craft (`craft_damage:`); `None`: craft return whole.
    pub craft_damage: Option<super::autoresolve::CraftDamage>,
    pub scores: Vec<(String, f32)>,
    /// What counts in a battle, and how it is rated (`debrief:`).
    pub debrief: debrief::DebriefDef,
    /// The monthly evaluation (R-STR-009): the first whose condition holds rates the
    /// month and runs its actions (a funding cut, a warning, a bonus).
    pub evaluations: Vec<Evaluation>,
    /// The share of a module's cost refunded when it is dismantled (`economy.dismantle`).
    pub dismantle_refund: f32,
    /// A dismantled base's stock and craft are sold with it, its hub brings nothing, and what
    /// was on its way there is paid back (`economy.dismantle_sells`).
    pub dismantle_sells: bool,
    /// The share of a module's cost and build time a repair takes (`economy.repair`).
    pub repair_share: f32,
    /// What the texts call the two sides (`words:`).
    pub words: super::words::Words,
    /// The share of unopposed raids each point of a base's `defence` turns away
    /// (`economy.defence_point`).
    pub defence_point: f32,
    /// The chance a delivery is lost on the way (`economy.delivery_loss`).
    pub delivery_loss: f32,
    /// Hours for a purchase to arrive.
    pub delivery: f32,
    /// Money per enemy destroyed when an outcome says `salvage`.
    pub salvage: f32,
    /// Resources, facilities and supply (Stages 4.14–4.17), if the campaign has them.
    pub logistics: Option<super::logistics::LogisticsDef>,
    /// Events, arcs, rival plans, relations and endings (Stage 5).
    pub story: super::story::StoryDef,
    /// Ships from Earth with settlers (`colony_ships:`).
    pub colony_ships: Option<ColonyShipsDef>,
    /// Sensors the player sends to a point on the map (`probes:`).
    pub probes: Option<ProbesDef>,
    /// Craft that only pass through (`visitors:`).
    pub visitors: Option<VisitorsDef>,
    /// What becomes of people the enemy takes (`prisoners:`).
    pub prisoners: Option<PrisonersDef>,
    /// The weekly and monthly reports, the advice and the news (`reports:`).
    pub reports: Option<ReportsDef>,
    /// The time controls' speeds (`clock:`).
    pub clock: ClockDef,
    /// The missions' own `offer:` blocks, and which raid or event each became.
    pub offers: Vec<super::offers::OfferDef>,
}

/// The dictionary sections of the strategy layer.
pub const DEF_SECTIONS: [&str; 11] = [
    "goodies",
    "maps",
    "star_classes",
    "research",
    "items",
    "hulls",
    "base_modules",
    "base_types",
    "raids",
    "incomes",
    "expenses",
];

impl StrategyDef {
    /// Whether an intelligence action names something this campaign does not have: what
    /// is wrong, for a load error.
    pub fn unknown_name(&self, a: &script::action::Action) -> Option<String> {
        use crate::script::action;
        let name = a.args.first()?;
        if a.name == "one_of" {
            // What any of the choices names must be there too.
            let all = action::choices(name).ok()?;
            return all.iter().flat_map(|c| &c.actions).find_map(|text| {
                let inner = action::parse(text, action::MISSION_ACTIONS)
                    .or_else(|_| action::parse(text, action::EVENT_ACTIONS))
                    .ok()?;
                self.unknown_name(&inner)
            });
        }
        let (known, what) = match a.name {
            "deliver" => {
                let ship = |t: usize| self.base_types[t].capital.is_some();
                (self.base_type(name).is_some_and(ship), "capital ship")
            }
            "track" | "raid" => (self.raids.iter().any(|r| &r.id == name), "raid"),
            "recover" => (self.item(name).is_some(), "item"),
            "reveal" => (self.map.systems.is_empty() || self.map.systems.iter().any(|s| &s.id == name), "system"),
            "intel" => (self.story.intelligence.iter().any(|(t, _)| t == name), "intelligence table"),
            "advance" | "research" => (self.topic(name).is_some(), "research topic"),
            "craft" => (self.hull(name).is_some(), "craft class (hulls)"),
            "page" => (self.story.encyclopaedia.iter().any(|e| &e.id == name), "archive page"),
            _ => return None,
        };
        (!known).then(|| format!("{}: no {what} '{name}'", a.name))
    }

    /// The index of the research topic `id`.
    pub fn topic(&self, id: &str) -> Option<usize> {
        self.research.iter().position(|t| t.id == id)
    }
    /// The plainest item of a slot kind in `factory_fit`: what a ship carries for nothing
    /// while no such item is fitted.
    pub fn basic_issue(&self, kind: &str) -> Option<usize> {
        self.factory_fit.iter().find(|(k, _)| k == kind)?.1.last().copied()
    }

    /// The index of the item `id`.
    pub fn item(&self, id: &str) -> Option<usize> {
        self.items.iter().position(|t| t.id == id)
    }
    /// The index of the hull `id`.
    pub fn hull(&self, id: &str) -> Option<usize> {
        self.hulls.iter().position(|t| t.id == id)
    }
    /// The index of the base module `id`.
    pub fn module(&self, id: &str) -> Option<usize> {
        self.modules.iter().position(|t| t.id == id)
    }
    /// The index of the base type `id`.
    pub fn base_type(&self, id: &str) -> Option<usize> {
        self.base_types.iter().position(|t| t.id == id)
    }
    /// The points for the event `id`; 0 if it scores nothing.
    pub fn score(&self, id: &str) -> f32 {
        self.scores.iter().find(|(k, _)| k == id).map(|(_, v)| *v).unwrap_or(0.0)
    }
    /// Map units an hour of a craft of hull `h` that weighs `mass`, before what its engine adds.
    pub fn hull_speed(&self, h: &Hull, mass: f32) -> f32 {
        if self.speed_by_mass.is_empty() || h.mass <= 0.0 {
            return h.speed;
        }
        speed_band(&self.speed_by_mass, mass) * 3600.0
    }
    /// The topic (if any) whose `unlocks` lists `what` (`items.x`).
    pub fn unlocked_by(&self, what: &str) -> Option<usize> {
        self.research.iter().position(|t| t.unlocks.iter().any(|u| u == what))
    }
}

/// The speed (map units a second) of `mass` in a `speed_by_mass` table: the first band
/// whose bound it does not pass, else the last.
pub fn speed_band(table: &[[f32; 2]], mass: f32) -> f32 {
    table.iter().find(|[bound, _]| mass <= *bound).or(table.last()).map_or(0.0, |[_, v]| *v)
}

impl MapDef {
    /// The index of the star `id`.
    pub fn star(&self, id: &str) -> Option<usize> {
        self.systems.iter().position(|s| s.id == id)
    }

    /// The map's lanes as pairs of stars; `all`: also the rival's secret ones.
    pub fn lane_pairs(&self, all: bool) -> Vec<(usize, usize)> {
        let lanes = self.lanes.iter().enumerate().filter(|(l, _)| all || !self.secret_lanes.contains(l));
        lanes.filter_map(|(_, (a, b))| Some((self.star(a)?, self.star(b)?))).collect()
    }

    /// The shortest way from star `from` to each star of a map drawn by hand, in map units
    /// (`None`: there is none): by lane where ships keep to lanes, else straight.
    pub fn ways(&self, from: usize, all: bool) -> Vec<Option<f32>> {
        let far = |a: usize, b: usize| {
            let (p, q) = (self.systems[a].pos, self.systems[b].pos);
            (p[0] - q[0]).hypot(p[1] - q[1])
        };
        if self.travel == Travel::Free {
            return (0..self.systems.len()).map(|s| Some(far(from, s))).collect();
        }
        let lanes = self.lane_pairs(all);
        let mut best: Vec<Option<f32>> = vec![None; self.systems.len()];
        best[from] = Some(0.0);
        // As long as some lane shortens some way, go round again (the Bellman-Ford method: slow
        // for thousands of stars, simple for dozens).
        loop {
            let mut shorter = false;
            for (a, b) in lanes.iter().flat_map(|&(a, b)| [(a, b), (b, a)]) {
                let Some(d) = best[a].map(|d| d + far(a, b)) else { continue };
                if best[b].is_none_or(|old| d < old - 0.01) {
                    best[b] = Some(d);
                    shorter = true;
                }
            }
            if !shorter {
                return best;
            }
        }
    }
}

/// How many lanes each of `n` stars is from star `from`, `lanes` being pairs of stars; `None` for
/// one that cannot be reached. (A *breadth-first search*: first the neighbours, then theirs …)
pub fn lanes_from(n: usize, lanes: &[(usize, usize)], from: usize) -> Vec<Option<u32>> {
    let mut far = vec![None; n];
    let mut edge = vec![from];
    let mut steps = 0;
    while !edge.is_empty() {
        for &s in &edge {
            far[s] = Some(steps);
        }
        let ways = lanes.iter().flat_map(|&(a, b)| [(a, b), (b, a)]);
        let mut next: Vec<usize> =
            ways.filter(|(a, b)| edge.contains(a) && far[*b].is_none()).map(|(_, b)| b).collect();
        next.sort_unstable();
        next.dedup();
        edge = next;
        steps += 1;
    }
    far
}

/// The schema of the strategy sections, added to the rules file schema.
pub fn sections() -> Vec<super::schema::Field> {
    let mut all = fields::sections_core();
    all.extend(super::logistics::sections());
    all.extend(super::corporations::sections());
    all.push(super::science::fields());
    all.extend(super::story::sections());
    all
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn the_clock_reads_speeds_as_time_per_second() {
        let g = |s: &str| yaml::parse(s).unwrap();
        let mut errors = Vec::new();
        // No `clock:` keeps the engine's pause and four speeds.
        let d = ClockDef::parse(None, &mut errors);
        assert_eq!((d.speeds.len(), d.speeds[0], d.speeds[4], d.run), (5, 0.0, 120.0, 3));
        // The original's dial: six speeds, no pause; labels made from the rates.
        let n = g("speeds: [5s, 1min, 5min, 30min, 1h, 1d]\non_event: 0\nrun: 3");
        let c = ClockDef::parse(Some(&n), &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        let secs: Vec<f64> = c.speeds.iter().map(|h| (h * 3600.0).round()).collect();
        assert_eq!(secs, vec![5.0, 60.0, 300.0, 1800.0, 3600.0, 86400.0]);
        assert_eq!(c.labels[0], "5 secs/s");
        assert_eq!(c.labels[5], "1 day/s");
        assert_eq!(ClockDef::short(c.speeds[3]), "30m");
        assert_eq!(ClockDef::short(0.0), "||");
        assert_eq!(c.notices, NoticeClock::Drop, "notices drop the speed unless told otherwise");
        assert_eq!(c.first_key, 1, "key 1: the speed after on_event");
        assert_eq!(ClockDef::parse(Some(&g("speeds: [5s, 1min]\nfirst_key: 0")), &mut errors).first_key, 0);
        let af = ClockDef::parse(Some(&g("notices: ask\nask_for: [base_built, report]")), &mut errors);
        assert!(af.asks(NoticeKind::BaseBuilt) && af.asks(NoticeKind::Report));
        assert!(!af.asks(NoticeKind::Other), "an unlisted kind is a plain OK");
        let all = ClockDef::parse(Some(&g("notices: ask")), &mut errors);
        assert!(all.asks(NoticeKind::Other), "no list: every notice asks");
        let mut e3 = Vec::new();
        ClockDef::parse(Some(&g("ask_for: [lunch]")), &mut e3);
        assert!(e3[0].contains("lunch"), "{e3:?}");
        let a = ClockDef::parse(Some(&g("notices: ask\nnotice_buttons: [Fine, Slow down]")), &mut errors);
        assert_eq!((a.notices, a.notice_buttons[1].as_str()), (NoticeClock::Ask, "Slow down"));
        // Titles and buttons of a kind's prompt.
        let links = "notice_titles: {transmission: Signal}\nnotice_links: {research_complete: [{label: Lab, open: lab}, {label: Read, open: archive}]}";
        let l = ClockDef::parse(Some(&g(links)), &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(l.notice_titles, [(NoticeKind::Transmission, "Signal".to_string())]);
        assert_eq!(l.notice_links[1], (NoticeKind::ResearchComplete, "Read".to_string(), "archive".to_string()));
        let mut e4 = Vec::new();
        ClockDef::parse(Some(&g("notice_links: {gossip: [{label: A, open: b}]}")), &mut e4);
        assert!(e4[0].contains("notice_links: 'gossip'"), "{e4:?}");
        let mut e2 = Vec::new();
        ClockDef::parse(Some(&g("notices: sometimes\nnotice_buttons: [one]")), &mut e2);
        assert_eq!(e2.len(), 2, "{e2:?}");
        // Own labels win; a bad speed or index is an error naming the key.
        let n = g("speeds: [0, 2h, fast]\nlabels: [stop]\nrun: 7");
        let c = ClockDef::parse(Some(&n), &mut errors);
        assert_eq!(c.labels, vec!["stop".to_string(), "2 hours/s".into()]);
        assert_eq!(c.run, 1, "clamped to the last speed");
        assert!(errors.iter().any(|e| e.contains("clock.speeds") && e.contains("fast")), "{errors:?}");
        assert!(errors.iter().any(|e| e.contains("clock.run")), "{errors:?}");
    }

    #[test]
    fn weekdays_follow_the_calendar() {
        let d = |year, month, day| Date { year, month, day }.weekday();
        assert_eq!(d(2067, 1, 1), 5, "1 January 2067 is a Saturday (the original opens on one)");
        assert_eq!(d(2084, 3, 1), 2, "1 March 2084 is a Wednesday");
        assert_eq!(d(2000, 2, 29), 1, "a leap day: Tuesday");
    }

    #[test]
    fn protection_comes_from_the_item_or_the_originals_keys() {
        use crate::formats::yaml;
        let g = |s: &str| yaml::parse(s).unwrap();
        assert_eq!(protection_of("shield", Get(&g("protection: 40\nspecial: 99"))), Some(40.0), "its own key first");
        assert_eq!(protection_of("shield", Get(&g("special: 99\nhit_points: 5"))), Some(99.0));
        assert_eq!(protection_of("armor", Get(&g("special: 99\nhit_points: 5"))), Some(5.0));
        assert_eq!(protection_of("beam", Get(&g("special: 99"))), None, "only shields and armour protect");
    }
    use crate::formats::yaml;

    #[test]
    fn a_hulls_sockets_and_standard_equipment_parse() {
        let rocket = SAMPLE.lines().find(|l| l.trim_start().starts_with("rocket: {")).unwrap();
        let more = "sockets: {w: [none, beam 2, wrong]}, standard: {beam: [laser, laser]}, ";
        let text = SAMPLE.replace(rocket, &rocket.replacen("rocket: {", &format!("rocket: {{{more}"), 1));
        let (d, errors) = build(&text);
        let hull = &d.unwrap().hulls[0];
        assert_eq!(hull.sockets, [("w".to_string(), vec![None, Some(("beam".to_string(), 1)), None])]);
        assert_eq!(hull.standard, [("beam".to_string(), vec!["laser".to_string(), "laser".to_string()])]);
        assert!(errors.iter().any(|e| e.contains("'wrong' is not none")), "{errors:?}");
    }

    #[test]
    fn dates_count_days_across_months_and_leap_years() {
        let d = Date::parse("2084-02-28").unwrap();
        assert_eq!(d.plus_days(1).to_string(), "2084-02-29", "2084 is a leap year");
        assert_eq!(d.plus_days(2).to_string(), "2084-03-01");
        assert_eq!(Date::parse("2100-12-31").unwrap().plus_days(1).to_string(), "2101-01-01");
        assert!(Date::parse("2100-13-01").is_none());
    }

    /// Builds a strategy layer from one YAML document holding every section.
    pub(crate) fn build(text: &str) -> (Option<StrategyDef>, Vec<String>) {
        build_with(text, &script::stmt::Library::default())
    }

    /// [`build`] with script files.
    pub(crate) fn build_with(text: &str, scripts: &script::stmt::Library) -> (Option<StrategyDef>, Vec<String>) {
        let doc = yaml::parse(text).unwrap();
        let mut defs = Vec::new();
        for (sec, body) in doc.as_map().unwrap() {
            if DEF_SECTIONS.contains(&sec.as_str())
                || super::super::logistics::DEF_SECTIONS.contains(&sec.as_str())
                || super::super::story::DEF_SECTIONS.contains(&sec.as_str())
            {
                for (id, n) in body.as_map().unwrap() {
                    defs.push((sec.as_str(), id.as_str(), n));
                }
            }
        }
        let global = |name: &str| doc.get(name).cloned();
        let mut errors = Vec::new();
        let d = StrategyDef::build(&defs, &global, &["easy".into(), "hard".into()], &[], scripts, &mut errors);
        (d, errors)
    }

    pub(crate) const SAMPLE: &str = "\
start: {date: 2084-03-01, money: 1000000, map: m, pilots: 2, bases: [{type: hq, system: a, name: Home}], craft: [{hull: rocket, base: 0, count: 2}], research: [basics], stock: {laser: 2}}
maps:
  m: {kind: fixed, travel: lanes, systems: {a: {pos: [0, 0]}, b: {pos: [3000, 0]}, c: {pos: [0, 4000], hidden: true}}, lanes: [{between: [a, b]}, {between: [a, c]}]}
research:
  basics: {size: 100}
  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}
research_model: {mode: labs, rate: 5 + module_count(lab) * 10, switching: keep_progress}
items:
  laser: {kind: beam, cost: 1000, sell_price: 500}
  plasma: {kind: beam, cost: 5000, prod_time: 200, requires: research(plasma)}
hulls:
  rocket: {cost: 100000, prod_time: 500, upkeep: 1000, speed: 1000, slots: {beam: 2}}
base_modules:
  lab: {group: research, cost: 10000, build_time: 2d, maintenance: 500, effects: {research_rate: 10}}
  works: {group: production, cost: 20000, build_time: 1d, effects: {production_rate: 20}}
  radar: {group: sensor, cost: 5000, build_time: 1d, effects: {sensor_range: 2500}}
base_types:
  hq: {cost: 500000, build_time: 7d, max_bases: 3, limits: {research: 2}, template: [radar, lab], sensor_range: 500, hangar: 4, quarters: 6}
raids:
  raid: {mission: m1, faction: enemy, every: 24h, chance: 100%, target: base, speed: 500, requires: flag(raids)}
incomes:
  stipend: {every: 30d, amount: 100000 + 20000 * bases}
expenses:
  rent: {every: 30d, amount: 1000}
pilots: {stats: {flying: [25, 100]}, ranks: {rookie: 0, ensign: 3}, salary: 2000, recruit_fee: 5000, pool: 3, names: [Ann, Bo]}
scores: {station_defended: 150, station_lost: -300}
flags: [raids]
";

    #[test]
    fn a_base_view_names_a_class_for_each_module() {
        let text = SAMPLE.replace(
            "  hq: {cost: 500000,",
            "  hq: {view: {class: station, slots: [dock, '2'], modules: {lab: dome, sensor: dish, default: pod}}, cost: 500000,",
        );
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let view = d.base_types[0].view.as_ref().unwrap();
        assert_eq!(
            (view.class.as_str(), view.slots.as_slice()),
            ("station", ["dock".to_string(), "2".into()].as_slice())
        );
        // By id, by group, and the rest by `default`.
        let class = |id: &str| view.class_of(&d.modules[d.module(id).unwrap()]);
        assert_eq!((class("lab"), class("radar"), class("works")), (Some("dome"), Some("dish"), Some("pod")));
    }

    #[test]
    fn original_tech_ids_become_research_prerequisites() {
        // A topic and an item carrying the original's numeric keys (as inheritance from
        // its files gives them), and the mod's table translating them.
        let text = SAMPLE
            .replace(
                "  plasma: {size: 1000, requires: research(basics), unlocks: [items.plasma]}",
                "  plasma: {size: 1000, prereq1: 7, prereq2: 99, unlocks: [items.plasma]}",
            )
            .replace(
                "  laser: {kind: beam, cost: 1000, sell_price: 500}",
                "  laser: {kind: beam, cost: 1000, sell_price: 500, tech_required: 8}
  relic: {kind: beam, cost: 1, tech_required: 99}
  trinket: {kind: beam, cost: 1, tech_required: -1}",
            )
            + "tech_ids: {7: basics, 8: plasma}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = crate::campaign::Campaign::new(&d, 0, 1);
        let plasma = d.topic("plasma").unwrap();
        assert!(c.researchable(&d).contains(&plasma), "basics known; 99 is not listed and is left out");
        c.known[d.topic("basics").unwrap()] = false;
        assert!(!c.researchable(&d).contains(&plasma));
        assert!(!c.available(&d, "items.laser"), "TechRequired 8 = plasma, not yet known");
        assert!(!c.available(&d, "items.relic"), "no such topic: never");
        assert!(c.available(&d, "items.trinket"), "-1: no topic asked for");
    }

    #[test]
    fn a_strategy_layer_builds_with_checked_names() {
        let (d, errors) = build(SAMPLE);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        assert_eq!(d.start.date.to_string(), "2084-03-01");
        assert_eq!(d.map.systems.len(), 3);
        assert_eq!(d.map.travel, Travel::Lanes);
        assert_eq!(d.research[1].unlocks, vec!["items.plasma"]);
        assert_eq!(d.modules[0].build_time, 48.0, "2d in hours");
        assert_eq!(d.base_types[0].template, vec!["radar", "lab"]);
        assert_eq!(d.score("station_lost"), -300.0);
        assert_eq!(d.unlocked_by("items.plasma"), Some(1));
        assert_eq!(d.pilots.as_ref().unwrap().ranks[1], ("ensign".into(), 3.0));
        // A misspelt name in an expression, an unknown base type and an unknown unlock.
        let bad = SAMPLE
            .replace("requires: research(basics)", "requires: research(basix)")
            .replace("{type: hq,", "{type: hqq,")
            .replace("unlocks: [items.plasma]", "unlocks: [items.plazma]");
        let (_, errors) = build(&bad);
        assert!(errors.iter().any(|e| e.contains("basix")), "{errors:?}");
        assert!(errors.iter().any(|e| e.contains("unknown base type 'hqq'")), "{errors:?}");
        assert!(errors.iter().any(|e| e.contains("items.plazma")), "{errors:?}");
        // No start: no strategy layer, and no complaint.
        let (none, errors) = build("research: {a: {size: 1}}\n");
        assert!(none.is_none() && errors.is_empty());
    }
}
