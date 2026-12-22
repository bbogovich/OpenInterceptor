//! # Strategy data: the campaign around the battles (Stage 4)
//!
//! Everything the strategy layer plays with is pack data in the rules files (by
//! convention under `strategy/*.yaml`): the star map, what the player starts with, research
//! topics, items, hulls, base types and their modules, recurring incomes and expenses,
//! enemy raids, pilots and mission scores. This module turns those sections into typed
//! definitions ([`StrategyDef`]); the runtime that plays them is [`crate::campaign`].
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

use super::schema::{f, Get, Ty, Unit};
use crate::formats::yaml::Node;
use crate::script::{self, Expr};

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
    pub craft: Vec<StartCraft>,
    pub pilots: u32,
    /// Topics already known.
    pub research: Vec<String>,
    /// Items in stock at the first base: `(item, count)`.
    pub stock: Vec<(String, u32)>,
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
    pub travel: Travel,
    /// Light years per map unit (display only).
    pub unit_ly: f32,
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
    pub mode: ResearchMode,
    /// Work units per hour at one base (evaluated per base).
    pub rate: Expr,
    /// Switching a base to another topic loses the old topic's progress.
    pub switching_loses: bool,
    /// Score for finishing a topic, by its Level (`score_by_level`; the original's 250,
    /// 250, 500, 750). Empty: none.
    pub score_by_level: Vec<f32>,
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
    /// Outposts at the start, in the systems nearest the first base (`[min, max]`).
    pub start_count: [u32; 2],
    /// OPPs per outpost: one per planet of its system, at least `min_opps`, at most `max_opps`.
    pub min_opps: u32,
    pub max_opps: u32,
}

impl OutpostRules {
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
    /// Work units to manufacture (0 = bought only).
    pub prod_time: f32,
    pub size: f32,
    pub requires: Option<Expr>,
    /// A missile: rounds one missile slot holds (fitting takes this many from store).
    pub rounds: u32,
    /// A shield or armour: the protection it gives when fitted ([`protection_of`]).
    pub protection: f32,
    /// Mass it adds to a craft when fitted (RQ-S-22).
    pub mass: f32,
    /// A fitted engine's speed factor on the strategic map (the original: × 1.15, × 1.4).
    pub strategic_factor: f32,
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

/// `hulls.<id>`: the strategy side of a ship class (same id).
#[derive(Debug, Clone, PartialEq)]
pub struct Hull {
    pub id: String,
    pub cost: f32,
    pub prod_time: f32,
    /// Per month.
    pub upkeep: f32,
    /// Map units per hour.
    pub speed: f32,
    /// Slot kind → count.
    pub slots: Vec<(String, u32)>,
    pub requires: Option<Expr>,
    /// Mass, for `speed_by_mass` (RQ-S-22); 0 = use `speed`.
    pub mass: f32,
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
    /// Modules a new base comes with. An entry names a module, or a module **group**:
    /// then the best module of that group available when the base is ordered (the
    /// costliest; see `Campaign::template_modules`).
    pub template: Vec<String>,
    /// The hub alone: map units of sensor range, craft and pilots housed.
    pub sensor_range: f32,
    pub hangar: f32,
    pub quarters: f32,
    /// Store capacity of the hub (item sizes); 0 = a base type without a store limit.
    pub storage: f32,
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
    /// Module id, module group or `default` → the class that stands for it.
    pub modules: Vec<(String, String)>,
    /// The module groups that defend the base (pointed out by `overlay(defences)`).
    pub defences: Vec<String>,
}

impl BaseView {
    fn parse(g: Get) -> Option<BaseView> {
        let v = Get(g.node("view")?);
        Some(BaseView {
            class: v.str("class")?.to_string(),
            slots: v.list("slots"),
            defences: v.list("defences"),
            modules: v
                .map("modules")
                .iter()
                .filter_map(|(k, n)| n.as_str().map(|c| (k.clone(), c.to_string())))
                .collect(),
        })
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
}

/// `manufacture:` — production by outpost technicians (RQ-S-09, README §2.5): capacity is
/// `per_outpost` + `per_opp` × its OPPs technicians for each outpost; a job gains one work
/// unit per technician-hour, queue order across bases taking the capacity first.
#[derive(Debug, Clone, PartialEq)]
pub struct ManufactureRules {
    pub per_outpost: f32,
    pub per_opp: f32,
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
    pub faction: String,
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
    /// Artefacts a won battle may recover: `(item, goodies table)` — each
    /// rolled once with the table's chance at the campaign's difficulty (RQ-S-03).
    pub salvage_items: Vec<(String, String)>,
    /// What each launch of this raid may be (`kinds:`, e.g. the original's seven probe
    /// types): one is picked per contact, and a won battle reports it as `kind(<kind>)`.
    pub kinds: Vec<String>,
}

/// `incomes.<id>` and `expenses.<id>`: an amount every so often.
#[derive(Debug, Clone, PartialEq)]
pub struct Flow {
    pub id: String,
    pub name: String,
    pub every: f32,
    pub amount: Expr,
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
    /// Candidates offered at a time.
    pub pool: u32,
    pub names: Vec<String>,
    /// Their pictures (`faces:`), the first name's first; other names take one by their
    /// letters.
    pub faces: Vec<String>,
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
    /// Production by outpost technicians (`manufacture:`), if the campaign has it.
    pub manufacture: Option<ManufactureRules>,
    /// Outposts as campaign objects (`outposts:`), if the campaign has them.
    pub outposts: Option<OutpostRules>,
    pub items: Vec<Item>,
    pub hulls: Vec<Hull>,
    pub modules: Vec<ModuleDef>,
    pub base_types: Vec<BaseType>,
    pub raids: Vec<Raid>,
    /// Salvage by destroyed class (`salvage_fits: {<class>: [{item, goodies}]}`, §15.2):
    /// what a destroyed enemy of that class may yield.
    pub salvage_fits: Vec<(String, Vec<(String, String)>)>,
    /// Salvage chance tables (`goodies:`).
    pub goodies: Vec<Goodies>,
    pub incomes: Vec<Flow>,
    pub expenses: Vec<Flow>,
    pub pilots: Option<PilotRules>,
    /// The rival's bases and outposts (`alien_bases:`); `None`: raids by their schedules.
    /// The most craft one mission takes (`launch: {max_craft: 5}`); 0: no limit.
    pub max_launch: usize,
    pub alien_bases: Option<super::aliens::AlienBasesDef>,
    /// The original's hourly auto-resolve (`auto_resolve:`); `None`: one roll of odds.
    pub auto_resolve: Option<super::autoresolve::AutoResolveDef>,
    /// Battle damage stays on craft (`craft_damage:`); `None`: craft return whole.
    pub craft_damage: Option<super::autoresolve::CraftDamage>,
    pub scores: Vec<(String, f32)>,
    /// The monthly evaluation (R-STR-009): the first whose condition holds rates the
    /// month and runs its actions (a funding cut, a warning, a bonus).
    pub evaluations: Vec<Evaluation>,
    /// The share of a module's cost refunded when it is dismantled (`economy.dismantle`).
    pub dismantle_refund: f32,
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
    /// The time controls' speeds (`clock:`).
    pub clock: ClockDef,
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
        let name = a.args.first()?;
        let (known, what) = match a.name {
            "track" => (self.raids.iter().any(|r| &r.id == name), "raid"),
            "intel" => (self.story.intelligence.iter().any(|(t, _)| t == name), "intelligence table"),
            "advance" => (self.topic(name).is_some(), "research topic"),
            _ => return None,
        };
        (!known).then(|| format!("{}: no {what} '{name}'", a.name))
    }

    /// The index of the research topic `id`.
    pub fn topic(&self, id: &str) -> Option<usize> {
        self.research.iter().position(|t| t.id == id)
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
    /// The topic (if any) whose `unlocks` lists `what` (`items.x`).
    pub fn unlocked_by(&self, what: &str) -> Option<usize> {
        self.research.iter().position(|t| t.unlocks.iter().any(|u| u == what))
    }

    /// Builds the strategy layer from the resolved definitions (`(section, id, node)`) and
    /// global sections. `None` when the campaign has no `start:` (no strategy layer).
    /// Problems are added to `errors`; `extra_names` are ids from elsewhere (factions,
    /// ship classes, missions) that expressions may also name; `scripts` are the packs'
    /// script files, for `script(...)` entries in action lists.
    pub fn build(
        defs: &[(&str, &str, &Node)],
        global: &dyn Fn(&str) -> Option<Node>,
        levels: &[String],
        extra_names: &[String],
        scripts: &script::stmt::Library,
        errors: &mut Vec<String>,
    ) -> Option<StrategyDef> {
        let start_node = global("start")?;
        // The definitions of one section, as `(id, accessor)`. (A plain function rather
        // than a closure, so its signature can tie the iterator's lifetime to `defs`.)
        fn of<'a>(
            defs: &'a [(&'a str, &'a str, &'a Node)],
            s: &'a str,
        ) -> impl Iterator<Item = (&'a str, Get<'a>)> + 'a {
            defs.iter().filter(move |(sec, _, _)| *sec == s).map(|(_, id, n)| (*id, Get(n)))
        }
        // 1. The name table, before any expression is parsed.
        let mut names: Vec<String> = Vec::new();
        for s in DEF_SECTIONS.iter().chain(&super::story::DEF_SECTIONS) {
            for (id, _) in of(defs, s) {
                names.push(id.to_string());
            }
        }
        // Logistics ids, and the map's systems and their feature tags (for `deposit`,
        // `feature`, `survey_known`, `owned`, `lane_distance`, … ).
        for s in super::logistics::DEF_SECTIONS {
            for (id, _) in of(defs, s) {
                names.push(id.to_string());
            }
        }
        for (_, g) in of(defs, "maps") {
            for (sid, n) in g.map("systems") {
                names.push(sid.clone());
                names.extend(Get(n).list("features"));
            }
        }
        // Campaign flags (`flags: [..]`) are names too, for flag(x).
        if let Some(fl) = global("flags") {
            names.extend(fl.as_seq().unwrap_or(&[]).iter().filter_map(|x| x.as_str().map(str::to_string)));
        }
        if let Some(sc) = global("scores") {
            names.extend(Get(&sc).0.as_map().unwrap_or(&[]).iter().map(|(k, _)| k.clone()));
        }
        names.extend(extra_names.iter().cloned());
        // Words with a meaning of their own in system queries: the candidate `system` of a
        // `placement:` condition, the `nearest_base`'s system, and `any` resource or site.
        names.extend(script::campaign::RESERVED.iter().map(|s| s.to_string()));
        names.sort();
        names.dedup();
        let schema = script::campaign::schema(&names, levels);
        // The original's numeric tech ids (`Prereq1..3`, `TechRequired`, read from its own
        // files by inheritance) become readable research ids through the mod's
        // `tech_ids: {<number>: <research id>}` table. Ids it does not list (the
        // original's alien craft, 75 and up) are left out of the condition.
        let tech_ids: Vec<(i64, String)> = global("tech_ids")
            .map(|n| {
                n.as_map()
                    .unwrap_or(&[])
                    .iter()
                    .filter_map(|(k, v)| Some((k.trim().parse().ok()?, v.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        let tech_req = |g: Get, keys: &[&str]| -> Option<String> {
            if tech_ids.is_empty() {
                return None;
            }
            let parts: Vec<String> = keys
                .iter()
                .filter_map(|k| g.str(k)?.trim().parse::<i64>().ok())
                .filter_map(|n| tech_ids.iter().find(|(i, _)| *i == n).map(|(_, id)| format!("research({id})")))
                .collect();
            (!parts.is_empty()).then(|| parts.join(" and "))
        };
        // `requires:` as written, else the original's prerequisites translated.
        // `requires_any: [a, b]` is shorthand for `research(a) or research(b)`, joined
        // to any `requires:` with `and`.
        // `requires_all: [a, b]` adds `research(a) and research(b)` (Nova Bomb's five extra
        // prerequisites, which the original's code adds to its INI ones).
        let req_text = |g: Get, keys: &[&str]| -> Option<String> {
            let own = g.str("requires").map(str::to_string).or_else(|| tech_req(g, keys));
            let any: Vec<String> = g.list("requires_any").iter().map(|t| format!("research({t})")).collect();
            let own = match (own, any.is_empty()) {
                (own, true) => own,
                (None, false) => Some(any.join(" or ")),
                (Some(o), false) => Some(format!("({o}) and ({})", any.join(" or "))),
            };
            let all: Vec<String> = g.list("requires_all").iter().map(|t| format!("research({t})")).collect();
            match (own, all.is_empty()) {
                (own, true) => own,
                (None, false) => Some(all.join(" and ")),
                (Some(o), false) => Some(format!("({o}) and {}", all.join(" and "))),
            }
        };
        const PREREQS: [&str; 3] = ["prereq1", "prereq2", "prereq3"];
        const TECH: [&str; 2] = ["tech_required", "tech_required2"];
        let cond = |text: Option<&str>, at: &str, errors: &mut Vec<String>| -> Option<Expr> {
            let t = text?;
            match script::parse_condition(t, &schema) {
                Ok(e) => Some(e),
                Err(e) => {
                    errors.push(format!("{at}: {e}"));
                    None
                }
            }
        };
        let num_expr = |text: Option<&str>, at: &str, errors: &mut Vec<String>| -> Expr {
            match text {
                None => Expr::Num(0.0),
                Some(t) => match script::parse(t, &schema) {
                    Ok((e, script::Type::Num)) => e,
                    Ok(_) => {
                        errors.push(format!("{at}: expected a number, not a condition"));
                        Expr::Num(0.0)
                    }
                    Err(e) => {
                        errors.push(format!("{at}: {e}"));
                        Expr::Num(0.0)
                    }
                },
            }
        };
        let name_of = |g: Get, id: &str| g.str("name").unwrap_or(id).to_string();
        let pairs = |g: Get, key: &str| -> Vec<(String, f32)> {
            g.map(key).iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.trim().parse().ok()?))).collect()
        };
        // 2. Maps and star classes.
        let mut maps = Vec::new();
        for (id, g) in of(defs, "maps") {
            let at = format!("maps.{id}");
            let systems: Vec<SystemDef> = g
                .map("systems")
                .iter()
                .map(|(sid, n)| {
                    let s = Get(n);
                    let pos = s.nums("pos").unwrap_or_default();
                    if pos.len() != 2 {
                        errors.push(format!("{at}.systems.{sid}: pos: expected [x, y]"));
                    }
                    SystemDef {
                        id: sid.clone(),
                        name: s.str("name").unwrap_or(sid).to_string(),
                        pos: [pos.first().copied().unwrap_or(0.0), pos.get(1).copied().unwrap_or(0.0)],
                        class: s.str("class").unwrap_or("yellow").to_string(),
                        hidden: s.bool("hidden").unwrap_or(false),
                    }
                })
                .collect();
            let mut lanes = Vec::new();
            for l in g.node("lanes").and_then(|n| n.as_seq()).unwrap_or(&[]) {
                let b = Get(l).list("between");
                match b.as_slice() {
                    [a, c] if systems.iter().any(|s| &s.id == a) && systems.iter().any(|s| &s.id == c) => {
                        lanes.push((a.clone(), c.clone()))
                    }
                    _ => errors.push(format!("{at}.lanes: between needs two of the map's systems, found {b:?}")),
                }
            }
            let kind = match g.str("kind").unwrap_or("fixed") {
                "fixed" => MapKind::Fixed,
                "generated" => {
                    let size = g.nums("size").filter(|v| v.len() == 2).unwrap_or(vec![60000.0, 60000.0]);
                    let count = match g.nums("systems") {
                        Some(v) if v.len() == 2 => (v[0] as u32, v[1] as u32),
                        _ => (g.num("systems").unwrap_or(30.0) as u32, g.num("systems").unwrap_or(30.0) as u32),
                    };
                    // `system_counts: {65: 11, 70: 10, …}`: counts and their weights.
                    let count_table: Vec<(u32, f32)> = g
                        .map("system_counts")
                        .iter()
                        .filter_map(|(k, n)| Some((k.trim().parse().ok()?, n.as_str()?.trim().parse().ok()?)))
                        .collect();
                    MapKind::Generated {
                        size: [size[0], size[1]],
                        count,
                        count_table,
                        names: g.list("names"),
                        seed: g.num("seed").map(|s| s as u64),
                        // `black_holes: n` or `[min, max]`.
                        black_holes: match g.nums("black_holes").as_deref() {
                            Some([lo, _]) => *lo as u32,
                            _ => g.num("black_holes").unwrap_or(1.0) as u32,
                        },
                        black_holes_max: match g.nums("black_holes").as_deref() {
                            Some([lo, hi]) => hi.max(*lo) as u32,
                            _ => g.num("black_holes").unwrap_or(1.0) as u32,
                        },
                        black_hole_spacing: g.num("black_hole_spacing").unwrap_or(0.0),
                    }
                }
                k => {
                    errors.push(format!("{at}: kind: '{k}' is not fixed or generated"));
                    MapKind::Fixed
                }
            };
            let travel = match g.str("travel").unwrap_or("free") {
                "lanes" => Travel::Lanes,
                _ => Travel::Free,
            };
            maps.push(MapDef {
                id: id.to_string(),
                kind,
                systems,
                lanes,
                travel,
                unit_ly: g.num("unit_ly").unwrap_or(0.001),
            });
        }
        let star_classes = of(defs, "star_classes")
            .map(|(id, g)| {
                let c = g.nums("color").filter(|v| v.len() == 3).unwrap_or(vec![1.0, 0.9, 0.6]);
                StarClass {
                    id: id.to_string(),
                    color: [c[0], c[1], c[2]],
                    weight: g.num("weight").unwrap_or(1.0),
                    icon: g.str("icon").map(str::to_string),
                    portrait: g.str("portrait").map(str::to_string),
                    portrait_frames: g.num("portrait_frames").map_or(1, |v| v.max(1.0) as u32),
                    planets: g.nums("planets").unwrap_or_default().iter().map(|&n| n.clamp(0.0, 255.0) as u8).collect(),
                }
            })
            .collect();
        // 3. Research.
        let research: Vec<Topic> = of(defs, "research")
            .map(|(id, g)| Topic {
                id: id.to_string(),
                name: name_of(g, id),
                // `file_size` (k work units) is the original's key, read by inheritance.
                size: g.num("size").or_else(|| g.num("file_size").map(|k| k * 1000.0)).unwrap_or(1000.0).max(1.0),
                requires: cond(req_text(g, &PREREQS).as_deref(), &format!("research.{id}.requires"), errors),
                unlocks: g.list("unlocks"),
                description: g.str("description").unwrap_or("").to_string(),
                hidden: g.bool("hidden").unwrap_or(false),
                // `level` is the original's `Level`, read by inheritance.
                level: g.num("level").map_or(0, |v| v.max(0.0) as u32),
                // One item or a list (any of them).
                requires_item: match g.str("requires_item") {
                    Some(one) => vec![one.to_string()],
                    None => g.list("requires_item"),
                },
                unlock_on: g.list("unlock_on"),
                complete_on: g.list("complete_on"),
                shows: g.str("shows").map(str::to_string),
            })
            .collect();
        let rm = global("research_model");
        let research_model = {
            let g = rm.as_ref().map(Get);
            ResearchModel {
                mode: match g.and_then(|g| g.str("mode")) {
                    Some("labs") => ResearchMode::Labs,
                    _ => ResearchMode::Download,
                },
                rate: num_expr(g.and_then(|g| g.str("rate")).or(Some("10")), "research_model.rate", errors),
                notes_limit: g.and_then(|g| g.qty("notes_limit", Unit::Fraction)).unwrap_or(0.9).clamp(0.0, 1.0),
                switching_loses: g.and_then(|g| g.str("switching")) == Some("lose_progress"),
                score_by_level: g.and_then(|g| g.nums("score_by_level")).unwrap_or_default(),
            }
        };
        // Outposts (RQ-S-04/05): the original's values are the defaults where it has them.
        let outposts = global("outposts").map(|n| {
            let g = Get(&n);
            let pair = |k: &str, d: [f32; 2]| match g.nums(k).as_deref() {
                Some([a, b]) => [*a, *b],
                _ => d,
            };
            let ev = g.node("evaluation").map(Get);
            let gr = g.node("growth").map(Get);
            OutpostRules {
                exchange_rate: g.num("exchange_rate").unwrap_or(250.0),
                yield_table: g
                    .node("yield_table")
                    .and_then(|t| t.as_seq())
                    .map(|rows| {
                        rows.iter()
                            .map(|r| {
                                r.as_seq()
                                    .unwrap_or(&[])
                                    .iter()
                                    .filter_map(|v| v.as_str()?.trim().parse().ok())
                                    .collect()
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                start_funding: g.num("start_funding").unwrap_or(0.75).clamp(0.0, 1.0),
                max_funding: g.num("max_funding").unwrap_or(0.95).clamp(0.0, 1.0),
                min_age: hours(g, "min_age").unwrap_or(0.95 * 28.0 * 24.0),
                withdraw_below: g.num("withdraw_below").unwrap_or(0.03),
                withdraw_cost: g.num("withdraw_cost").unwrap_or(1500.0),
                withdraw_score: g.num("withdraw_score").unwrap_or(1000.0),
                pool_weights: ev.map_or([0.1, 0.2], |e| match e.nums("pool_weights").as_deref() {
                    Some([a, b]) => [*a, *b],
                    _ => [0.1, 0.2],
                }),
                steps: ev
                    .and_then(|e| e.node("steps").and_then(|n| n.as_seq()))
                    .map(|rows| {
                        rows.iter()
                            .filter_map(|r| {
                                match r
                                    .as_seq()?
                                    .iter()
                                    .filter_map(|v| v.as_str()?.trim().parse().ok())
                                    .collect::<Vec<f32>>()
                                    .as_slice()
                                {
                                    [t, s] => Some((*t, *s)),
                                    _ => None,
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_else(|| {
                        vec![
                            (-1000.0, -21.0),
                            (-501.0, -11.0),
                            (-251.0, -6.0),
                            (-1.0, -2.0),
                            (0.0, 0.0),
                            (250.0, 2.0),
                            (500.0, 6.0),
                            (f32::MAX, 11.0),
                        ]
                    }),
                growth: gr
                    .and_then(|e| e.node("per_level").and_then(|n| n.as_seq()))
                    .map(|rows| {
                        rows.iter()
                            .filter_map(|r| {
                                match r
                                    .as_seq()?
                                    .iter()
                                    .filter_map(|v| v.as_str()?.trim().parse().ok())
                                    .collect::<Vec<u32>>()
                                    .as_slice()
                                {
                                    [a, b] => Some([*a.min(b), *a.max(b)]),
                                    _ => None,
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                growth_per_month: gr.and_then(|e| e.num("max_per_month")).map_or(3, |v| v as u32),
                growth_max: gr.and_then(|e| e.num("max")).map_or(16, |v| v as u32),
                start_count: pair("start", [0.0, 0.0]).map(|v| v.max(0.0) as u32),
                min_opps: g.num("min_opps").map_or(1, |v| v.max(0.0) as u32),
                // (Never below the least, or there would be no number to pick.)
                max_opps: g
                    .num("max_opps")
                    .map_or(20, |v| v.max(1.0) as u32)
                    .max(g.num("min_opps").map_or(1, |v| v.max(0.0) as u32)),
            }
        });
        // Salvage chances: `chances: [..]` in per cent, or the original's keys Beginner …
        // Superhuman (read by inheritance from a `*Goodies` section).
        const LEVELS: [&str; 5] = ["beginner", "experienced", "veteran", "genius", "superhuman"];
        let goodies: Vec<Goodies> = of(defs, "goodies")
            .map(|(id, g)| Goodies {
                id: id.to_string(),
                chances: g
                    .nums("chances")
                    .unwrap_or_else(|| LEVELS.iter().map_while(|k| g.num(k)).collect())
                    .iter()
                    .map(|p| (p / 100.0).clamp(0.0, 1.0))
                    .collect(),
            })
            .collect();
        // Money in the original's files is in thousands (`economy.cost_scale: 1000`), and
        // its module build times are days (`economy.module_time: days`).
        let economy = global("economy");
        let scale = economy.as_ref().and_then(|n| Get(n).num("cost_scale")).unwrap_or(1.0);
        let module_days = economy.as_ref().and_then(|n| Get(n).str("module_time")) == Some("days");
        // 4. Items, hulls, modules, base types.
        let items: Vec<Item> = of(defs, "items")
            .map(|(id, g)| Item {
                id: id.to_string(),
                name: name_of(g, id),
                kind: g.str("kind").unwrap_or("goods").to_string(),
                cost: g.num("cost").unwrap_or(0.0) * scale,
                sell_price: g.num("sell_price").unwrap_or(0.0) * scale,
                prod_time: g.num("prod_time").unwrap_or(0.0),
                size: g.num("size").unwrap_or(1.0),
                requires: cond(req_text(g, &TECH).as_deref(), &format!("items.{id}.requires"), errors),
                rounds: g.num("rounds").unwrap_or(1.0).max(1.0) as u32,
                protection: protection_of(g.str("kind").unwrap_or("goods"), g).unwrap_or(0.0),
                mass: g.num("mass").unwrap_or(0.0),
                strategic_factor: g.num("strategic_factor").unwrap_or(1.0),
            })
            .collect();
        let hulls: Vec<Hull> = of(defs, "hulls")
            .map(|(id, g)| {
                let mut slots: Vec<(String, u32)> = pairs(g, "slots").into_iter().map(|(k, v)| (k, v as u32)).collect();
                // The original's mount counts, read by inheritance.
                for (key, slot) in [
                    ("max_beam_weapons", "beam"),
                    ("max_missile_weapons", "missile"),
                    ("special_system_mounts", "special"),
                ] {
                    if let (Some(n), false) = (g.num(key), slots.iter().any(|(k, _)| k == slot)) {
                        slots.push((slot.into(), n as u32));
                    }
                }
                Hull {
                    id: id.to_string(),
                    cost: g.num("cost").unwrap_or(0.0) * scale,
                    prod_time: g.num("prod_time").unwrap_or(0.0),
                    upkeep: g.num("upkeep").or_else(|| g.num("maint_cost")).unwrap_or(0.0) * scale,
                    speed: g.num("speed").unwrap_or(1000.0).max(1.0),
                    slots,
                    requires: cond(req_text(g, &TECH).as_deref(), &format!("hulls.{id}.requires"), errors),
                    mass: g.num("mass").unwrap_or(0.0),
                }
            })
            .collect();
        let modules: Vec<ModuleDef> = of(defs, "base_modules")
            .map(|(id, g)| ModuleDef {
                id: id.to_string(),
                name: name_of(g, id),
                group: g.str("group").unwrap_or(id).to_string(),
                cost: g.num("cost").unwrap_or(0.0) * scale,
                build_time: hours(g, "build_time")
                    .or_else(|| g.num("prod_time").filter(|_| module_days).map(|d| d * 24.0))
                    .unwrap_or(72.0),
                maintenance: g.num("maintenance").unwrap_or(0.0) * scale,
                effects: pairs(g, "effects"),
                requires: cond(req_text(g, &TECH).as_deref(), &format!("base_modules.{id}.requires"), errors),
                on_destroyed: g
                    .list("on_destroyed")
                    .iter()
                    .filter_map(|x| match x.as_str() {
                        "craft" => Some(Loss::Craft),
                        "pilots" => Some(Loss::Pilots),
                        "stock" => Some(Loss::Stock),
                        other => {
                            errors.push(format!(
                                "base_modules.{id}.on_destroyed: '{other}' is not craft, pilots or stock"
                            ));
                            None
                        }
                    })
                    .collect(),
                auto_resolve: super::autoresolve::Weights::parse(g),
            })
            .collect();
        let base_types: Vec<BaseType> = of(defs, "base_types")
            .map(|(id, g)| BaseType {
                id: id.to_string(),
                name: name_of(g, id),
                cost: g.num("cost").unwrap_or(0.0),
                build_time: hours(g, "build_time").unwrap_or(168.0),
                max_bases: g.num("max_bases").unwrap_or(8.0) as u32,
                limits: pairs(g, "limits").into_iter().map(|(k, v)| (k, v as u32)).collect(),
                template: g.list("template"),
                sensor_range: g.num("sensor_range").unwrap_or(0.0),
                hangar: g.num("hangar").unwrap_or(0.0),
                quarters: g.num("quarters").unwrap_or(0.0),
                storage: g.num("storage").unwrap_or(0.0),
                placement: cond(g.str("placement"), &format!("base_types.{id}.placement"), errors),
                price_share: g.num("price_share").unwrap_or(0.0).max(0.0),
                hub_cost: g.num("hub_cost").unwrap_or(0.0),
                hull: g.num("hull").unwrap_or(0.0).max(0.0),
                repair_per_minute: g.node("repair").map(Get).and_then(|r| r.num("per_minute")).unwrap_or(0.0),
                repair_min_step: g.node("repair").map(Get).and_then(|r| r.num("min_step")).unwrap_or(0.0),
                repair_boost: g.node("repair").map(Get).map(|r| pairs(r, "boost")).unwrap_or_default(),
                strike_damage: g.num("strike_damage").unwrap_or(0.0),
                auto_resolve: super::autoresolve::StationDef::parse(g),
                view: BaseView::parse(g),
            })
            .collect();
        let shipments = global("shipments").map(|n| {
            let g = Get(&n);
            ShipmentRules {
                capacity: g.num("capacity").unwrap_or(100.0).max(1.0),
                speed: g.num("speed").unwrap_or(135.0).max(1.0),
                unload: hours(g, "unload").unwrap_or(0.5),
                refuel: hours(g, "refuel").unwrap_or(1.0),
            }
        });
        let speed_by_mass: Vec<[f32; 2]> = global("speed_by_mass")
            .and_then(|n| {
                n.as_seq().map(|rows| {
                    rows.iter()
                        .filter_map(|r| {
                            match r
                                .as_seq()?
                                .iter()
                                .filter_map(|v| v.as_str()?.trim().parse().ok())
                                .collect::<Vec<f32>>()
                                .as_slice()
                            {
                                [m, v] => Some([*m, *v]),
                                _ => None,
                            }
                        })
                        .collect()
                })
            })
            .unwrap_or_default();
        let manufacture = global("manufacture").map(|n| {
            let g = Get(&n);
            ManufactureRules {
                per_outpost: g.num("per_outpost").unwrap_or(10.0),
                per_opp: g.num("per_opp").unwrap_or(10.0),
            }
        });
        // 5. Raids, incomes, expenses.
        let raids: Vec<Raid> = of(defs, "raids")
            .map(|(id, g)| Raid {
                id: id.to_string(),
                name: name_of(g, id),
                mission: g.str("mission").unwrap_or("").to_string(),
                faction: g.str("faction").unwrap_or("").to_string(),
                every: hours(g, "every").unwrap_or(72.0).max(1.0),
                chance: g.qty("chance", Unit::Fraction).unwrap_or(0.5).clamp(0.0, 1.0),
                requires: cond(g.str("requires"), &format!("raids.{id}.requires"), errors),
                target: match g.str("target") {
                    Some("system") => RaidTarget::System,
                    _ => RaidTarget::Base,
                },
                speed: g.num("speed").unwrap_or(600.0).max(1.0),
                react_on_detect: g.qty("react_on_detect", Unit::Fraction).unwrap_or(0.0).clamp(0.0, 1.0),
                strikes: g.bool("strikes").unwrap_or(true),
                stays: hours(g, "stays").filter(|h| *h > 0.0),
                kinds: g.list("kinds"),
                salvage_items: g
                    .node("salvage_items")
                    .and_then(|n| n.as_seq())
                    .unwrap_or(&[])
                    .iter()
                    .filter_map(|n| {
                        let e = Get(n);
                        Some((e.str("item")?.to_string(), e.str("goodies")?.to_string()))
                    })
                    .collect(),
            })
            .collect();
        // `salvage_fits: {<ship class>: [{item, goodies}]}`.
        let item_pairs = |n: &Node| -> Vec<(String, String)> {
            n.as_seq()
                .unwrap_or(&[])
                .iter()
                .filter_map(|e| {
                    let e = Get(e);
                    Some((e.str("item")?.to_string(), e.str("goodies")?.to_string()))
                })
                .collect()
        };
        let salvage_fits: Vec<(String, Vec<(String, String)>)> = global("salvage_fits")
            .map(|n| n.as_map().unwrap_or(&[]).iter().map(|(k, v)| (k.clone(), item_pairs(v))).collect())
            .unwrap_or_default();
        for (class, list) in &salvage_fits {
            for (item, table) in list {
                if !items.iter().any(|i| &i.id == item) {
                    errors.push(format!("salvage_fits.{class}: no item '{item}'"));
                }
                if !goodies.iter().any(|g| &g.id == table) {
                    errors.push(format!("salvage_fits.{class}: no goodies table '{table}'"));
                }
            }
        }
        // Every raid's salvage names an item and a goodies table.
        for r in &raids {
            for (item, table) in &r.salvage_items {
                if !items.iter().any(|i| &i.id == item) {
                    errors.push(format!("raids.{}.salvage_items: no item '{item}'", r.id));
                }
                if !goodies.iter().any(|g| &g.id == table) {
                    errors.push(format!("raids.{}.salvage_items: no goodies table '{table}'", r.id));
                }
            }
        }
        for t in &research {
            for item in t.requires_item.iter().filter(|i| !items.iter().any(|x| &x.id == *i)) {
                errors.push(format!("research.{}.requires_item: no item '{item}'", t.id));
            }
        }
        let flows = |s: &str, errors: &mut Vec<String>| -> Vec<Flow> {
            of(defs, s)
                .map(|(id, g)| Flow {
                    id: id.to_string(),
                    name: name_of(g, id),
                    every: hours(g, "every").unwrap_or(720.0).max(1.0),
                    amount: num_expr(g.str("amount"), &format!("{s}.{id}.amount"), errors),
                })
                .collect()
        };
        let incomes = flows("incomes", errors);
        let expenses = flows("expenses", errors);
        // 6. Pilots and scores.
        let pilots = global("pilots").map(|n| {
            let g = Get(&n);
            let stats = g
                .map("stats")
                .iter()
                .filter_map(|(k, v)| {
                    let r = Get(v).0.as_seq()?;
                    let lo = r.first()?.as_str()?.parse().ok()?;
                    let hi = r.get(1)?.as_str()?.parse().ok()?;
                    Some((k.clone(), [lo, hi]))
                })
                .collect();
            let mut ranks = pairs(g, "ranks");
            ranks.sort_by(|a, b| a.1.total_cmp(&b.1));
            PilotRules {
                stats,
                ranks,
                salary: g.num("salary").unwrap_or(0.0),
                recruit_fee: g.num("recruit_fee").unwrap_or(0.0),
                pool: g.num("pool").unwrap_or(6.0) as u32,
                names: g.list("names"),
                faces: g.list("faces"),
                name: g.str("name").map(str::to_string),
                name_parts: {
                    let parts = g.map("name_parts");
                    let lines = |v: &Node| {
                        v.as_seq().unwrap_or(&[]).iter().filter_map(|x| x.as_str().map(str::to_string)).collect()
                    };
                    parts.iter().map(|(k, v)| (k.clone(), lines(v))).collect()
                },
                heal_days: g.num("heal_days").unwrap_or(14.0),
                survive: g.qty("survive", Unit::Fraction).unwrap_or(0.6).clamp(0.0, 1.0),
                train_gain: g.node("training").map(Get).and_then(|t| t.num("gain")).unwrap_or(0.0).max(0.0),
                train_cost: g.node("training").map(Get).and_then(|t| t.num("cost")).unwrap_or(0.0).max(0.0),
                training: g.node("training").map(Get).filter(|t| t.str("every").is_some()).map(|t| Training {
                    every: hours(t, "every").unwrap_or(120.0).max(1.0),
                    stats: t.list("stats"),
                    factor: t.num("factor").unwrap_or(0.0),
                    add: t.num("add").unwrap_or(1.0),
                    scale_by: t.str("scale_by").map(str::to_string),
                    capacity: t.str("capacity").map(str::to_string),
                }),
                salary_table: g.node("salary").filter(|n| n.as_map().is_some()).map(|n| {
                    let t = Get(n);
                    let pairs_of = |n: Option<&Node>| -> Vec<[f32; 2]> {
                        n.and_then(|n| n.as_seq())
                            .unwrap_or(&[])
                            .iter()
                            .filter_map(|e| {
                                let v: Vec<f32> = e.as_seq()?.iter().filter_map(|x| x.as_str()?.parse().ok()).collect();
                                (v.len() == 2).then(|| [v[0], v[1]])
                            })
                            .collect()
                    };
                    SalaryTable {
                        base: t.num("base").unwrap_or(0.0),
                        rank: t.nums("rank").unwrap_or_default(),
                        brackets: t.map("brackets").iter().map(|(k, v)| (k.clone(), pairs_of(Some(v)))).collect(),
                        kills: pairs_of(t.node("kills")),
                        max_health: pairs_of(t.node("max_health")),
                    }
                }),
                generate: g.node("generate").map(|n| {
                    let t = Get(n);
                    Generate {
                        rank_roll: t.nums("rank_roll").unwrap_or_default(),
                        // `stat: [..]` is the `add` list; `stat: {add, times}` scales it.
                        bonus: t
                            .map("bonus")
                            .iter()
                            .map(|(k, v)| {
                                let list = |n: &Node| -> Vec<f32> {
                                    n.as_seq().unwrap_or(&[]).iter().filter_map(|x| x.as_str()?.parse().ok()).collect()
                                };
                                match v.as_seq() {
                                    Some(_) => (k.clone(), list(v), None),
                                    None => (
                                        k.clone(),
                                        Get(v).node("add").map(list).unwrap_or_default(),
                                        Get(v).str("times").map(str::to_string),
                                    ),
                                }
                            })
                            .collect(),
                    }
                }),
                stat_max: g.num("stat_max"),
                health: g.node("health").map(|n| {
                    let t = Get(n);
                    HealthRules {
                        max: t.node("max").map(|m| super::behaviour::HealthRoll::parse(Get(m))).unwrap_or(
                            super::behaviour::HealthRoll {
                                base: [100.0, 100.0],
                                per_rank: [0.0, 0.0],
                                rank_roll: Vec::new(),
                            },
                        ),
                        per_day: t.num("per_day").unwrap_or(1.0).max(0.0),
                        in_medical: t.num("in_medical").unwrap_or(1.0).max(0.0),
                        medical: t.str("medical").map(str::to_string),
                        fly_from: t.qty("fly_from", Unit::Fraction).unwrap_or(1.0).clamp(0.0, 1.0),
                    }
                }),
            }
        });
        let mut evaluations = Vec::new();
        let hooks = script::action::Hooks { library: scripts, schema: &schema, context: "campaign" };
        for (k, n) in global("evaluations").as_ref().and_then(|n| n.as_seq()).unwrap_or(&[]).iter().enumerate() {
            let e = Get(n);
            let at = format!("evaluations[{k}]");
            let actions = e
                .list("do")
                .iter()
                .filter_map(|a| match script::action::parse_with(a, script::action::EVENT_ACTIONS, Some(&hooks)) {
                    Ok(x) => Some(x),
                    Err(err) => {
                        errors.push(format!("{at}.do: {err}"));
                        None
                    }
                })
                .collect();
            evaluations.push(Evaluation {
                rating: e.str("rating").unwrap_or("").to_string(),
                when: cond(e.str("when"), &format!("{at}.when"), errors),
                actions,
            });
        }
        let scores = global("scores").map(|n| pairs(Get(&n), "")).unwrap_or_default();
        let scores = if scores.is_empty() {
            global("scores")
                .map(|n| {
                    n.as_map()
                        .unwrap_or(&[])
                        .iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.trim().parse().ok()?)))
                        .collect()
                })
                .unwrap_or_default()
        } else {
            scores
        };
        let delivery = economy.as_ref().and_then(|n| hours(Get(n), "delivery")).unwrap_or(48.0);
        let salvage = economy.as_ref().and_then(|n| Get(n).num("salvage_per_kill")).unwrap_or(0.0);
        // 7. The start.
        let s = Get(&start_node);
        let start = Start {
            date: s.str("date").and_then(Date::parse).unwrap_or_else(|| {
                errors.push("start.date: expected YYYY-MM-DD".into());
                Date { year: 2100, month: 1, day: 1 }
            }),
            money: s.num("money").unwrap_or(0.0),
            map: s
                .str("map")
                .map(str::to_string)
                .or_else(|| maps.first().map(|m: &MapDef| m.id.clone()))
                .unwrap_or_default(),
            bases: s
                .node("bases")
                .and_then(|n| n.as_seq())
                .unwrap_or(&[])
                .iter()
                .map(|b| {
                    let b = Get(b);
                    StartBase {
                        base_type: b.str("type").unwrap_or("").to_string(),
                        system: b.str("system").unwrap_or("").to_string(),
                        name: b.str("name").unwrap_or("Base").to_string(),
                        modules: b.list("modules"),
                    }
                })
                .collect(),
            craft: s
                .node("craft")
                .and_then(|n| n.as_seq())
                .unwrap_or(&[])
                .iter()
                .map(|c| {
                    let c = Get(c);
                    StartCraft {
                        hull: c.str("hull").unwrap_or("").to_string(),
                        base: c.num("base").unwrap_or(0.0) as usize,
                        count: c.num("count").unwrap_or(1.0) as u32,
                    }
                })
                .collect(),
            pilots: s.num("pilots").unwrap_or(0.0) as u32,
            research: s.list("research"),
            stock: pairs(s, "stock").into_iter().map(|(k, v)| (k, v as u32)).collect(),
        };
        let raids_for_story: Vec<String> = raids.iter().map(|r| r.id.clone()).collect();
        let start_map_id = start.map.clone();
        let start_map_id = start_map_id.as_str();
        let Some(map) = maps.iter().find(|m| m.id == start.map).cloned() else {
            errors.push(format!("start.map: unknown map '{}'", start.map));
            return None;
        };
        let def = StrategyDef {
            names,
            start,
            map,
            star_classes,
            research,
            research_model,
            outposts,
            manufacture,
            shipments,
            speed_by_mass,
            items,
            hulls,
            modules,
            base_types,
            raids,
            goodies,
            salvage_fits,
            incomes,
            expenses,
            pilots,
            max_launch: global("launch")
                .as_ref()
                .and_then(|n| Get(n).num("max_craft"))
                .map_or(0, |v| v.max(0.0) as usize),
            alien_bases: super::aliens::AlienBasesDef::parse(global("alien_bases").as_ref().map(Get)),
            auto_resolve: super::autoresolve::AutoResolveDef::parse(global("auto_resolve").as_ref().map(Get)),
            craft_damage: super::autoresolve::CraftDamage::parse(global("craft_damage").as_ref().map(Get)),
            scores,
            evaluations,
            delivery_loss: economy
                .as_ref()
                .and_then(|n| Get(n).qty("delivery_loss", Unit::Fraction))
                .unwrap_or(0.0)
                .clamp(0.0, 1.0),
            dismantle_refund: economy
                .as_ref()
                .and_then(|n| Get(n).qty("dismantle", Unit::Fraction))
                .unwrap_or(0.5)
                .clamp(0.0, 1.0),
            defence_point: economy
                .as_ref()
                .and_then(|n| Get(n).qty("defence_point", Unit::Fraction))
                .unwrap_or(0.15)
                .clamp(0.0, 1.0),
            repair_share: economy
                .as_ref()
                .and_then(|n| Get(n).qty("repair", Unit::Fraction))
                .unwrap_or(0.5)
                .clamp(0.0, 1.0),
            delivery,
            salvage,
            clock: ClockDef::parse(global("clock").as_ref(), errors),
            words: super::words::Words::parse(global("words").as_ref().map(Get)),
            story: {
                let raid_ids: Vec<String> = raids_for_story;
                super::story::StoryDef::build(defs, global, &schema, &raid_ids, scripts, errors)
            },
            logistics: {
                // The chosen map's systems (their deposits and features), the hulls' and
                // topics' nodes in the same order as the lists above.
                let map_node = defs.iter().find(|(s, id, _)| *s == "maps" && *id == start_map_id).map(|(_, _, n)| *n);
                let systems: Vec<(String, Option<Node>)> = match map_node {
                    Some(n) => Get(n).map("systems").iter().map(|(id, sn)| (id.clone(), Some(sn.clone()))).collect(),
                    None => Vec::new(),
                };
                let hull_nodes: Vec<(&str, &Node)> = of(defs, "hulls").map(|(id, g)| (id, g.0)).collect();
                let topic_nodes: Vec<(&str, &Node)> = of(defs, "research").map(|(id, g)| (id, g.0)).collect();
                let mut l =
                    super::logistics::LogisticsDef::build(defs, global, &systems, &hull_nodes, &topic_nodes, errors);
                // Placement conditions need the campaign's name table, so they are parsed
                // here: a facility type's own `placement:`, else its role's default rule.
                if let Some(l) = l.as_mut() {
                    for ft in &mut l.facility_types {
                        let own = of(defs, "facility_types")
                            .find(|(id, _)| *id == ft.id)
                            .and_then(|(_, g)| g.str("placement"));
                        let text = own.unwrap_or(ft.role.default_placement());
                        ft.placement = cond(Some(text), &format!("facility_types.{}.placement", ft.id), errors);
                    }
                }
                l
            },
        };
        def.check(errors);
        Some(def)
    }

    /// Cross-references: everything named must exist.
    fn check(&self, errors: &mut Vec<String>) {
        // The intelligence actions of every event, choice and table.
        let events = self.story.events.iter().map(|e| (format!("events.{}", e.id), &e.actions));
        let choices = self
            .story
            .events
            .iter()
            .flat_map(|e| e.choices.iter().map(move |c| (format!("events.{}.choices", e.id), &c.actions)));
        let tables = self.story.intelligence.iter().flat_map(|(t, list)| {
            list.iter().enumerate().map(move |(k, e)| (format!("intelligence.{t}[{k}]"), &e.actions))
        });
        for (at, actions) in events.chain(choices).chain(tables) {
            errors.extend(actions.iter().filter_map(|a| self.unknown_name(a)).map(|e| format!("{at}.do: {e}")));
        }
        let mut bad = |at: String, what: &str, id: &str| errors.push(format!("{at}: unknown {what} '{id}'"));
        for (i, b) in self.start.bases.iter().enumerate() {
            if self.base_type(&b.base_type).is_none() {
                bad(format!("start.bases[{i}].type"), "base type", &b.base_type);
            }
            if let MapKind::Fixed = self.map.kind {
                if !self.map.systems.iter().any(|s| s.id == b.system) {
                    bad(format!("start.bases[{i}].system"), "system", &b.system);
                }
            }
            for m in &b.modules {
                if self.module(m).is_none() {
                    bad(format!("start.bases[{i}].modules"), "module", m);
                }
            }
        }
        for (i, c) in self.start.craft.iter().enumerate() {
            if self.hull(&c.hull).is_none() {
                bad(format!("start.craft[{i}].hull"), "hull", &c.hull);
            }
            if c.base >= self.start.bases.len() {
                bad(format!("start.craft[{i}].base"), "start base", &c.base.to_string());
            }
        }
        let mut bad = |at: String, what: &str, id: &str| errors.push(format!("{at}: unknown {what} '{id}'"));
        for t in &self.start.research {
            if self.topic(t).is_none() {
                bad("start.research".into(), "topic", t);
            }
        }
        for (k, _) in &self.start.stock {
            if self.item(k).is_none() {
                bad("start.stock".into(), "item", k);
            }
        }
        for b in &self.base_types {
            for m in &b.template {
                // A module id, or a module group (the best available of it).
                if self.module(m).is_none() && !self.modules.iter().any(|x| &x.group == m) {
                    bad(format!("base_types.{}.template", b.id), "module or module group", m);
                }
            }
        }
        for t in &self.research {
            for u in &t.unlocks {
                let ok = match u.split_once('.') {
                    Some(("items", x)) => self.item(x).is_some(),
                    Some(("hulls", x)) => self.hull(x).is_some(),
                    Some(("modules", x)) | Some(("base_modules", x)) => self.module(x).is_some(),
                    Some(("base_types", x)) => self.base_type(x).is_some(),
                    _ => false,
                };
                if !ok {
                    bad(format!("research.{}.unlocks", t.id), "item, hull, module or base type", u);
                }
            }
        }
    }
}

/// The schema of the strategy sections, added to the rules file schema.
pub fn sections() -> Vec<super::schema::Field> {
    let mut all = sections_core();
    all.extend(super::logistics::sections());
    all.extend(super::story::sections());
    all
}

fn sections_core() -> Vec<super::schema::Field> {
    let dict = |t: Ty| Ty::Dict(Box::new(t));
    let expr = || Ty::Condition;
    let nums = || Ty::Dict(Box::new(Ty::Num));
    vec![
        f(
            "start",
            Ty::Struct(vec![
                f("date", Ty::Text, "the first day, YYYY-MM-DD"),
                f("money", Ty::Num, "starting money"),
                f("map", Ty::Name, "the map (maps.<id>)"),
                f(
                    "bases",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("type", Ty::Name, "base type"),
                        f("system", Ty::Name, "the system it is in"),
                        f("name", Ty::Text, "its name"),
                        f("modules", Ty::List(Box::new(Ty::Name)), "modules beyond the template"),
                    ]))),
                    "bases the player starts with",
                ),
                f(
                    "craft",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("hull", Ty::Name, "hull id"),
                        f("base", Ty::Num, "index into bases"),
                        f("count", Ty::Num, "how many"),
                    ]))),
                    "craft the player starts with",
                ),
                f("pilots", Ty::Num, "pilots the player starts with"),
                f("research", Ty::List(Box::new(Ty::Name)), "topics already known"),
                f("stock", nums(), "items in stock at the first base"),
                f("money_from", Ty::Text, "original:<file>/<key>: starting money from the difficulty level's section"),
            ]),
            "how a new campaign begins (no start: no strategy layer)",
        ),
        f(
            "maps",
            dict(Ty::Def(vec![
                f("kind", Ty::Enum(&["fixed", "generated"]), "hand-made or generated"),
                f("system_counts", Ty::Dict(Box::new(Ty::Num)), "generated: system counts and their weights"),
                f(
                    "systems",
                    Ty::Either(
                        Box::new(Ty::Dict(Box::new(Ty::Struct(vec![
                            f("name", Ty::Text, "display name"),
                            f("pos", Ty::Numbers(2), "map position"),
                            f("class", Ty::Name, "star class"),
                            f("hidden", Ty::Bool, "not drawn until found"),
                            f("bodies", Ty::List(Box::new(Ty::Text)), "planets, moons and belts (descriptive)"),
                            f(
                                "deposits",
                                Ty::Dict(Box::new(Ty::Struct(vec![
                                    f("rate", Ty::Num, "per day, for a mining facility"),
                                    f("reserve", Ty::Text, "how much there is, or unlimited"),
                                    f("body", Ty::Text, "which body (descriptive)"),
                                ]))),
                                "logistics: what can be mined here",
                            ),
                            f("features", Ty::List(Box::new(Ty::Name)), "logistics: tags for research sites"),
                        ])))),
                        Box::new(Ty::Either(Box::new(Ty::Numbers(2)), Box::new(Ty::Num))),
                    ),
                    "fixed: the systems; generated: [min, max] count",
                ),
                f(
                    "lanes",
                    Ty::List(Box::new(Ty::Struct(vec![f("between", Ty::List(Box::new(Ty::Name)), "two systems")]))),
                    "lanes",
                ),
                f("travel", Ty::Enum(&["free", "lanes"]), "straight lines anywhere, or only along lanes"),
                f("size", Ty::Numbers(2), "generated: width and height, map units"),
                f("names", Ty::List(Box::new(Ty::Text)), "generated: system names to draw from"),
                f("seed", Ty::Num, "generated: a fixed seed (default: new every campaign)"),
                f(
                    "black_holes",
                    Ty::Either(Box::new(Ty::Num), Box::new(Ty::Numbers(2))),
                    "generated: hidden black holes, a number or [min, max]",
                ),
                f("black_hole_spacing", Ty::Num, "generated: black holes picked at random this far apart"),
                f("unit_ly", Ty::Num, "light years per map unit"),
            ])),
            "star maps",
        ),
        f(
            "star_classes",
            dict(Ty::Def(vec![
                f("color", Ty::Numbers(3), "star colour"),
                f("weight", Ty::Num, "relative frequency"),
                f("icon", Ty::Asset, "an image for the star on the map instead of a dot"),
                f("portrait", Ty::Asset, "the system picture of a map's zoom level 2"),
                f("portrait_frames", Ty::Num, "the portrait's animation frames (rows N, N+1, ...)"),
                f("planets", Ty::List(Box::new(Ty::Num)), "generated: planet counts to draw one from at random"),
            ])),
            "star classes",
        ),
        f(
            "goodies",
            dict(Ty::Def(vec![
                f("chances", Ty::List(Box::new(Ty::Num)), "per cent by difficulty, Beginner first"),
                f("beginner", Ty::Num, "per cent at Beginner (the original's key)"),
                f("experienced", Ty::Num, "per cent at Experienced"),
                f("veteran", Ty::Num, "per cent at Veteran"),
                f("genius", Ty::Num, "per cent at Genius"),
                f("superhuman", Ty::Num, "per cent at Superhuman"),
            ])),
            "salvage chance tables",
        ),
        f(
            "research",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("size", Ty::Num, "work units"),
                f("requires", expr(), "available when this holds"),
                f("unlocks", Ty::List(Box::new(Ty::Text)), "items.x, hulls.x, modules.x, base_types.x"),
                f(
                    "requires_any",
                    Ty::List(Box::new(Ty::Name)),
                    "any one of these topics (joined to requires: with and)",
                ),
                f("hidden", Ty::Bool, "not offered until an event's discover(<topic>)"),
                f("level", Ty::Num, "the original's Level: the score its completion earns"),
                f(
                    "requires_item",
                    Ty::Either(Box::new(Ty::Name), Box::new(Ty::List(Box::new(Ty::Name)))),
                    "artefact items (any of them): offered once one is recovered, while one is in a base's stores",
                ),
                f("unlock_on", Ty::List(Box::new(Ty::Text)), "battle events that open it: destroyed(class), captured(class), won(raid), won(raid#n)"),
                f("complete_on", Ty::List(Box::new(Ty::Text)), "battle events that finish it outright"),
                f("shows", Ty::Text, "what a 3D view shows for it: a ship or object class (default: the first hull it unlocks)"),
                f("requires_all", Ty::List(Box::new(Ty::Name)), "topics that must all be known as well"),
                f("description", Ty::Text, "encyclopaedia text"),
                f("lab", Ty::Name, "logistics: only this facility type may research it"),
                f("site", Ty::Name, "logistics: only at a station on this research site"),
                f("start_cost", nums(), "logistics: materials delivered once to begin"),
            ])),
            "research topics",
        ),
        f(
            "shipments",
            Ty::Struct(vec![
                f("capacity", Ty::Num, "cargo units a freighter holds (100)"),
                f("speed", Ty::Num, "a freighter's map units an hour (135)"),
                f("unload", Ty::Qty(Unit::Time), "unloading time (30 min)"),
                f("refuel", Ty::Qty(Unit::Time), "refuelling time (1 h)"),
            ]),
            "deliveries carried by the outposts' freighters",
        ),
        f("speed_by_mass", Ty::List(Box::new(Ty::Numbers(2))), "[mass bound, map units a second] bands, rising"),
        f(
            "manufacture",
            Ty::Struct(vec![
                f("per_outpost", Ty::Num, "technicians an outpost gives (10)"),
                f("per_opp", Ty::Num, "technicians each of its OPPs adds (10)"),
            ]),
            "production by outpost technicians",
        ),
        f(
            "salvage_fits",
            dict(Ty::List(Box::new(Ty::Struct(vec![
                f("item", Ty::Name, "an item the class carries"),
                f("goodies", Ty::Name, "the goodies table giving its chance"),
            ])))),
            "what a destroyed enemy of each class may yield",
        ),
        f(
            "outposts",
            Ty::Struct(vec![
                f("exchange_rate", Ty::Num, "credits per yield point"),
                f("exchange_rate_from", Ty::Text, "original:<file>/<key>: the exchange rate from the difficulty level's section"),
                f("yield_table", Ty::List(Box::new(Ty::List(Box::new(Ty::Num)))), "OPP yield by body class (rows) and richness (columns)"),
                f("start_funding", Ty::Num, "a new outpost's funding (0.75)"),
                f("max_funding", Ty::Num, "funding's ceiling (0.95)"),
                f("min_age", Ty::Qty(Unit::Time), "age before an outpost pays"),
                f("withdraw_below", Ty::Num, "funding below which an outpost withdraws (0.03)"),
                f("withdraw_cost", Ty::Num, "money lost when one withdraws"),
                f("withdraw_score", Ty::Num, "score moved to the aliens when one withdraws"),
                f(
                    "evaluation",
                    Ty::Struct(vec![
                        f("pool_weights", Ty::Numbers(2), "weights of the player's and the aliens' totals"),
                        f("steps", Ty::List(Box::new(Ty::Numbers(2))), "[threshold, step] pairs, thresholds rising"),
                    ]),
                    "the monthly funding drift",
                ),
                f(
                    "growth",
                    Ty::Struct(vec![
                        f("per_level", Ty::List(Box::new(Ty::Numbers(2))), "[min, max] new outposts by difficulty level"),
                        f("max_per_month", Ty::Num, "new outposts a month at most"),
                        f("max", Ty::Num, "outposts in all at most"),
                    ]),
                    "new outposts after a month the player out-scored the aliens",
                ),
                f("start", Ty::Numbers(2), "[min, max] outposts at the start"),
                f("min_opps", Ty::Num, "OPPs per outpost at least (one per planet otherwise)"),
                f("max_opps", Ty::Num, "OPPs per outpost at most (20)"),
            ]),
            "corporate outposts as campaign objects",
        ),
        f(
            "research_model",
            Ty::Struct(vec![
                f("mode", Ty::Enum(&["download", "labs"]), "how research is described"),
                f("rate", expr(), "work units per hour at one base"),
                f("notes_limit", Ty::Qty(Unit::Fraction), "the most of a topic that advance(topic, share) can give (90%)"),
                f("switching", Ty::Enum(&["keep_progress", "lose_progress"]), "switching topics"),
                f("score_by_level", Ty::List(Box::new(Ty::Num)), "score for a finished topic by its Level (0, 1, 2, 3)"),
            ]),
            "how research progresses",
        ),
        f(
            "items",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f(
                    "kind",
                    Ty::Name,
                    "beam, launcher, missile, armor, shield, engine, sensor, special, probe, mine, goods",
                ),
                f("cost", Ty::Num, "purchase price"),
                f("sell_price", Ty::Num, "sale price"),
                f("prod_time", Ty::Num, "work units to manufacture (0: bought only)"),
                f("size", Ty::Num, "storage space"),
                f("requires", expr(), "available when this holds"),
                f("rounds", Ty::Num, "missiles: rounds one missile slot holds"),
                f("protection", Ty::Num, "shield: points per facing; armor: armour points"),
                f("mass", Ty::Num, "mass it adds when fitted (speed_by_mass)"),
                f("strategic_factor", Ty::Num, "an engine's strategic speed factor"),
            ])),
            "equipment and goods",
        ),
        f(
            "hulls",
            dict(Ty::Def(vec![
                f("cost", Ty::Num, "purchase price"),
                f("prod_time", Ty::Num, "work units to manufacture"),
                f("upkeep", Ty::Num, "per month"),
                f("speed", Ty::Num, "map units per hour"),
                f("mass", Ty::Num, "mass, for speed_by_mass (0: speed)"),
                f("slots", nums(), "slot kind: count"),
                f("components", nums(), "logistics: components a main base builds one from"),
                f("requires", expr(), "available when this holds"),
            ])),
            "the strategy side of ship classes",
        ),
        f(
            "base_modules",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("group", Ty::Name, "limits group"),
                f("cost", Ty::Num, "build price"),
                f("build_time", Ty::Qty(Unit::Time), "time to build"),
                f("maintenance", Ty::Num, "per month"),
                f(
                    "effects",
                    nums(),
                    "research_rate, production_rate, sensor_range, hangar, quarters (pilots housed), storage (store capacity, item sizes), defence (points: each turns away economy.defence_point of unopposed raids); income is a tag for incomes: formulas (module_count)",
                ),
                f("requires", expr(), "available when this holds"),
                f(
                    "on_destroyed",
                    Ty::List(Box::new(Ty::Enum(&["craft", "pilots", "stock"]))),
                    "lost when a raid wrecks it: craft over the hangar room, pilots over the quarters, stock over the store",
                ),
                f("auto_resolve", super::autoresolve::Weights::schema(), "its part in an auto-resolved battle at its base"),
            ])),
            "base modules",
        ),
        f(
            "base_types",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("cost", Ty::Num, "build price"),
                f("build_time", Ty::Qty(Unit::Time), "time to build"),
                f("max_bases", Ty::Num, "most bases of this type"),
                f("limits", nums(), "group: most modules"),
                f(
                    "template",
                    Ty::List(Box::new(Ty::Name)),
                    "modules a new base comes with; a module group gives the best available module of it",
                ),
                f("sensor_range", Ty::Num, "the hub's sensor range, map units"),
                f("hangar", Ty::Num, "craft the hub houses"),
                f("storage", Ty::Num, "store capacity of the hub (item sizes; 0 = no limit at this base type)"),
                f("quarters", Ty::Num, "pilots the hub houses"),
                f("placement", expr(), "where a base may be built: a condition over the candidate system (anywhere)"),
                f("price_share", Ty::Num, "a new base costs this share of hub_cost + its template's modules (0: cost)"),
                f("hub_cost", Ty::Num, "the hub's cost, for price_share"),
                f("hull", Ty::Num, "the hub's hull points (0: none)"),
                f(
                    "repair",
                    Ty::Struct(vec![
                        f("per_minute", Ty::Num, "hull points a game minute"),
                        f("min_step", Ty::Num, "at least this many a step"),
                        f("boost", nums(), "module: factor while one works"),
                    ]),
                    "hull repair",
                ),
                f("strike_damage", Ty::Num, "hull points an unopposed strike takes"),
                f("auto_resolve", super::autoresolve::StationDef::schema(), "its station in an auto-resolved battle"),
                f(
                    "view",
                    Ty::Struct(vec![
                        f("class", Ty::Name, "the hub's object class"),
                        f("slots", Ty::List(Box::new(Ty::Name)), "its attachment points, in the order modules fill them"),
                        f("defences", Ty::List(Box::new(Ty::Name)), "the module groups that defend the base (overlay(defences))"),
                        f("modules", dict(Ty::Name), "module id, group or default: the class standing for it"),
                    ]),
                    "how a screen's 3D view (kind: model) shows a base",
                ),
            ])),
            "base types",
        ),
        f(
            "raids",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("mission", Ty::Name, "the battle when it is intercepted"),
                f("faction", Ty::Name, "who flies it"),
                f("every", Ty::Qty(Unit::Time), "time between rolls"),
                f("chance", Ty::Qty(Unit::Fraction), "chance per roll"),
                f("requires", expr(), "only while this holds"),
                f("target", Ty::Enum(&["base", "system"]), "what it heads for"),
                f("react_on_detect", Ty::Qty(Unit::Fraction), "chance it turns on the base whose sensors see it (per_level allowed)"),
                f("speed", Ty::Num, "map units per hour"),
                f("strikes", Ty::Bool, "attacks what it reaches unopposed (default yes); no: a courier or supply run"),
                f("stays", Ty::Qty(Unit::Time), "does not fly: it is at one system for this long (a hidden base)"),
                f(
                    "salvage_items",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("item", Ty::Name, "the artefact item"),
                        f("goodies", Ty::Name, "the goodies table giving its chance"),
                    ]))),
                    "artefacts a won battle may recover",
                ),
                f("kinds", Ty::List(Box::new(Ty::Name)), "what each launch may be; a won battle reports kind(<kind>)"),
            ])),
            "enemy flights the campaign launches",
        ),
        f(
            "incomes",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("every", Ty::Qty(Unit::Time), "period"),
                f("amount", expr(), "amount each period"),
            ])),
            "recurring income",
        ),
        f(
            "expenses",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("every", Ty::Qty(Unit::Time), "period"),
                f("amount", expr(), "amount each period"),
            ])),
            "recurring costs (beyond maintenance, upkeep and salaries)",
        ),
        f(
            "pilots",
            Ty::Struct(vec![
                f("stats", Ty::Dict(Box::new(Ty::Numbers(2))), "stat: [min, max]"),
                f("ranks", nums(), "rank: experience needed"),
                f(
                    "salary",
                    Ty::Either(
                        Box::new(Ty::Num),
                        Box::new(Ty::Struct(vec![
                            f("base", Ty::Num, "per month"),
                            f("rank", Ty::List(Box::new(Ty::Num)), "a year's bonus by rank"),
                            f("brackets", Ty::Dict(Box::new(Ty::List(Box::new(Ty::Numbers(2))))), "stat: [[from, a year's bonus], ...]"),
                            f("kills", Ty::List(Box::new(Ty::Numbers(2))), "[[kills from, a year's bonus], ...]"),
                            f("max_health", Ty::List(Box::new(Ty::Numbers(2))), "[[maximum health from, a year's bonus], ...]"),
                        ])),
                    ),
                    "per month: a number, or the original's table (base + bonuses / 12)",
                ),
                f("recruit_fee", Ty::Num, "cost to hire"),
                f("pool", Ty::Num, "candidates offered"),
                f("names", Ty::List(Box::new(Ty::Text)), "names to draw from"),
                f("faces", Ty::List(Box::new(Ty::Asset)), "pilots' pictures: the k-th name has the k-th face"),
                f("name", Ty::Text, "a name put together from parts: '{first} {last}'"),
                f("name_parts", dict(Ty::List(Box::new(Ty::Text))), "part of a name: its list (original:<file>/<section> for a list of the player's data)"),
                f("heal_days", Ty::Num, "days to heal an injury"),
                f(
                    "training",
                    Ty::Struct(vec![
                        f("gain", Ty::Num, "stat points a day while training (up to each stat's maximum)"),
                        f("cost", Ty::Num, "money a day per pilot training"),
                        f("every", Ty::Qty(Unit::Time), "the original's training: gains come this often"),
                        f("stats", Ty::List(Box::new(Ty::Name)), "with every: the stats that grow"),
                        f("factor", Ty::Num, "with every: trunc(scale_by / 100 x stat x factor + add)"),
                        f("add", Ty::Num, "with every: see factor (1)"),
                        f("scale_by", Ty::Name, "with every: the stat that scales the gain"),
                        f("capacity", Ty::Name, "with every: the base module effect that limits trainees"),
                    ]),
                    "pilot training",
                ),
                f("survive", Ty::Qty(Unit::Fraction), "chance a pilot shot down survives"),
                f("stat_max", Ty::Num, "the most training or a generator bonus raises a stat to (each range's maximum)"),
                f(
                    "generate",
                    Ty::Struct(vec![
                        f("rank_roll", Ty::List(Box::new(Ty::Num)), "starting rank: thresholds on a 1-100 roll"),
                        f(
                            "bonus",
                            Ty::Dict(Box::new(Ty::Either(
                                Box::new(Ty::List(Box::new(Ty::Num))),
                                Box::new(Ty::Struct(vec![
                                    f("add", Ty::List(Box::new(Ty::Num)), "by rank"),
                                    f("times", Ty::Name, "a stat: the bonus x stat / 100, truncated"),
                                ])),
                            ))),
                            "stat: [by rank] or {add: [by rank], times: stat}",
                        ),
                    ]),
                    "the original's recruit generator: starting rank and rank bonuses",
                ),
                f(
                    "health",
                    Ty::Struct(vec![
                        f(
                            "max",
                            Ty::Struct(vec![
                                f("base", Ty::Numbers(2), "whole-number range"),
                                f("per_rank", Ty::Numbers(2), "added per rank, whole-number range"),
                            ]),
                            "a recruit's maximum health",
                        ),
                        f("per_day", Ty::Num, "healing a day (1)"),
                        f("in_medical", Ty::Num, "healing a day in a medical bay (1)"),
                        f("medical", Ty::Name, "the base module effect: medical bay places"),
                        f("fly_from", Ty::Qty(Unit::Fraction), "grounded below this share of the maximum (100 %)"),
                    ]),
                    "pilot health: battle injuries, healing and death",
                ),
            ]),
            "pilot rules",
        ),
        f(
            "launch",
            Ty::Struct(vec![f("max_craft", Ty::Num, "the most craft one mission takes (default: no limit; the original: 5)")]),
            "launching missions",
        ),
        f("alien_bases", super::aliens::AlienBasesDef::schema(), "the rival's bases and outposts, its raid planner and expansion"),
        f("auto_resolve", super::autoresolve::AutoResolveDef::schema(), "the original's hourly auto-resolve (absent: one roll of odds)"),
        f("craft_damage", super::autoresolve::CraftDamage::schema(), "battle damage stays on craft and is repaired a day at a time"),
        f("scores", nums(), "mission score names (score(x) in outcomes): points"),
        f(
            "evaluations",
            Ty::List(Box::new(Ty::Struct(vec![
                f("rating", Ty::Text, "the month's rating"),
                f("when", Ty::Condition, "when it applies (first match; none: always)"),
                f("do", Ty::List(Box::new(Ty::Text)), "actions: money(-50000), news(...), relation(...)"),
            ]))),
            "the monthly evaluation, first match wins",
        ),
        f(
            "tech_ids",
            Ty::Dict(Box::new(Ty::Name)),
            "the original's numeric tech ids (Prereq1..3, TechRequired) to research ids",
        ),
        f(
            "flags",
            Ty::List(Box::new(Ty::Name)),
            "campaign flags conditions may test with flag(x) (set_flag names are added)",
        ),
        f("words", Ty::Struct(super::words::Words::schema()), "what the strategy texts call the two sides"),
        f(
            "clock",
            Ty::Struct(vec![
                f("speeds", Ty::List(Box::new(Ty::Qty(Unit::Time))), "game time per real second at each speed; 0 is a pause"),
                f("labels", Ty::List(Box::new(Ty::Text)), "what the speed readout shows for each speed"),
                f("on_event", Ty::Num, "the speed (0 = first) an event or alert drops the clock to"),
                f("run", Ty::Num, "the speed the Space key toggles to"),
                f("notices", Ty::Enum(&["drop", "keep", "ask"]), "what a notice does to the speed: drop to on_event (default), keep it, or ask with two buttons"),
                f("notice_buttons", Ty::List(Box::new(Ty::Text)), "with ask: the two captions [keep the speed, drop to on_event]"),
                f("first_key", Ty::Num, "the speed the number key 1 picks (default: the one after on_event)"),
                f(
                    "ask_for",
                    Ty::List(Box::new(Ty::Enum(&["base_built", "module_built", "research_complete", "delivery", "report", "contact", "damage", "transmission", "other"]))),
                    "with ask: the notice kinds that ask (default: all)",
                ),
                f("notice_titles", dict(Ty::Text), "notice kind: the title of its prompt (default Report)"),
                f(
                    "notice_links",
                    dict(Ty::List(Box::new(Ty::Struct(vec![
                        f("label", Ty::Text, "the button's caption"),
                        f("open", Ty::Name, "the screen it opens (screens.<id>)"),
                    ])))),
                    "notice kind: more buttons on its prompt, each opening a screen",
                ),
            ]),
            "the time controls (default: a pause, then 1 h, 6 h, 1 d and 5 d per second)",
        ),
        f(
            "economy",
            Ty::Struct(vec![
                f("delivery", Ty::Qty(Unit::Time), "time for a purchase to arrive"),
                f("dismantle", Ty::Qty(Unit::Fraction), "share of a module's or base's cost refunded when dismantled (50 %)"),
                f("repair", Ty::Qty(Unit::Fraction), "share of a module's cost and build time a repair takes (50 %)"),
                f("defence_point", Ty::Qty(Unit::Fraction), "share of unopposed raids each point of defence turns away (15 %)"),
                f("delivery_loss", Ty::Qty(Unit::Fraction), "chance a purchase is lost on the way (0 %)"),
                f("salvage_per_kill", Ty::Num, "money per enemy destroyed when an outcome says salvage"),
                f(
                    "cost_scale",
                    Ty::Num,
                    "multiplies every cost, price, upkeep and maintenance (the original's are thousands)",
                ),
                f("module_time", Ty::Enum(&["days"]), "modules without build_time take their prod_time in days"),
            ]),
            "economy settings",
        ),
    ]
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
                "  laser: {kind: beam, cost: 1000, sell_price: 500, tech_required: 8}",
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
