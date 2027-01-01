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

pub mod alert;
pub mod aliens;
pub mod ambush;
pub mod autoresolve;
mod berths;
pub mod capital;
pub mod captives;
mod career;
pub mod colony;
pub mod corporations;
pub mod debrief;
pub mod escalation;
pub mod fleets;
mod flights;
pub mod haulage;
pub mod hulks;
pub mod intel;
pub mod labs;
mod lanes;
pub mod logistics;
pub mod offers;
pub mod orders;
pub mod outposts;
pub mod probes;
pub mod production;
pub mod pursuit;
pub mod relations;
pub mod reports;
pub mod save;
pub mod science;
mod slots;
mod sources;
pub mod standings;
mod step;
pub mod story;
pub mod supplies;
mod tempo;
pub mod threats;
pub mod traffic;
pub mod visitors;
pub mod wear;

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

impl StarSystem {
    /// A hand-made map's system as a campaign begins.
    pub(crate) fn of(s: &crate::content::strategy::SystemDef) -> StarSystem {
        StarSystem {
            id: s.id.clone(),
            name: s.name.clone(),
            pos: s.pos,
            class: s.class.clone(),
            hidden: s.hidden,
            planets: 0,
        }
    }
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
    /// The attachment point the player chose for it: an index into its base type's
    /// `view.slots`. `None`: the first one free ([`Campaign::module_places`]).
    pub slot: Option<usize>,
    /// What it is being turned into, and the campaign hour that is done. It works till then.
    pub upgrade: Option<(usize, f64)>,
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
    /// One of the player's own craft (index into `Campaign::craft`; sales only).
    Craft(usize),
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
    /// Its level in `production_priorities.levels`.
    pub priority: usize,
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
    /// The topics its laboratories have in hand ([`labs`]): one at most, unless the campaign
    /// allows more (`research_model.topics`).
    pub studies: Vec<labs::Study>,
    /// Its other places of study, one for each of `research_model.slots` ([`slots`]); a list
    /// that is too short stands for empty ones.
    pub slots: Vec<Option<usize>>,
    pub jobs: Vec<Job>,
    /// Items in store: `(item index, count)`.
    pub stock: Vec<(usize, u32)>,
    /// Campaign hour the hub is finished (a new base is under construction until then).
    pub ready_at: f64,
    /// The hub's hull points (`base_types.<id>.hull`; repaired over time, RQ-S-16).
    pub hull: f32,
    /// Modules built here for capital ships, waiting to be fitted.
    pub parts: Vec<ModuleInst>,
    /// It is a capital ship, and this is where it is.
    pub ship: Option<capital::ShipState>,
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
    /// Kill points (`pilots.promotion`): what they shot down, weighed by its class.
    pub points: f32,
    /// Which of `pilots.faces` is theirs (counted round when there are fewer). Kept with the
    /// pilot, so that a new name does not change the face.
    pub face: usize,
}

impl Pilot {
    /// Writes a mission flown and what was shot down in it into the record.
    fn flew(&mut self, kills: u32) {
        self.missions += 1;
        self.kills += kills;
        self.experience += kills as f32 + 1.0;
    }
}

/// Craft `k`'s part of `kills` shared among `n` craft: evenly, the first ones taking the rest.
fn shared(kills: u32, n: usize, k: usize) -> u32 {
    let n = n.max(1) as u32;
    kills / n + u32::from((k as u32) < kills % n)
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
    /// Hours it can still fly (`None`: no limit). At 0 it is on its way home, slowly.
    pub fuel: Option<f32>,
    /// Out on patrol: the point it watches (its `away` id then names no contact, only the
    /// squadron).
    pub patrol: Option<[f32; 2]>,
    /// Battle damage it carries (`craft_damage`): `[hull, shield fore, aft, armour fore,
    /// aft]` as fractions of the maxima; `None`: whole.
    pub condition: Option<[f32; 5]>,
    /// Missing missiles: `(item index, rounds short of full racks)` (`craft_damage.rounds_spent`).
    pub short: Vec<(usize, u32)>,
    /// Slot kinds of which everything was shot away (`economy.parts_lost`): nothing flies there
    /// until something is fitted in the hangar.
    pub bare: Vec<String>,
    /// Its damaged parts, by id: what is left of each (`craft_damage.parts`, [`wear`]).
    pub wear: Vec<(String, f32)>,
    /// Its engine is destroyed: it is towed home, and flies again when it is repaired.
    pub adrift: bool,
    /// Its squadron's leader, which the player flies: the first chosen at the launch.
    pub leads: bool,
    /// What it was doing when it was ambushed, until that battle is over ([`ambush`]).
    pub resumes: Option<ambush::Orders>,
}

impl Craft {
    /// Whether nothing is fitted in the `kind` slots, and nothing was shot off them either: then
    /// the basic issue flies there.
    fn nothing_of(&self, kind: &str) -> bool {
        !self.fit.iter().any(|(k, _)| k == kind) && !self.bare.iter().any(|k| k == kind)
    }

    /// `n` more rounds of missile `item` are missing from its racks.
    pub fn add_short(&mut self, item: usize, n: u32) {
        match self.short.iter_mut().find(|(i, _)| *i == item) {
            Some((_, m)) => *m += n,
            None => self.short.push((item, n)),
        }
    }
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
    /// Found by the player's sensors (stays so; on a secret lane it is not shown all the same,
    /// see [`Campaign::in_sight`]).
    pub detected: bool,
    /// On a lane map: the systems still to pass through before `dest`.
    pub route: Vec<[f32; 2]>,
    /// A shipment for a rival plan (index into `story.plans`): arriving adds a component.
    pub plan: Option<usize>,
    /// What a plan's convoy carries: the plan and the stage of the piece. A decoy has this too,
    /// but no `plan`: its arrival adds nothing.
    pub piece: Option<(usize, usize)>,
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
    /// The system of the outpost whose freighter carries it, once loaded.
    pub from: Option<usize>,
}

/// What a message is about, for the reports that pick theirs from the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MessageKind {
    #[default]
    Other,
    /// A month's report.
    Monthly,
    /// A raid that struck, or was driven off.
    Raid,
}

impl MessageKind {
    /// Each kind's name in a save.
    pub const NAMES: [(&'static str, MessageKind); 3] =
        [("other", MessageKind::Other), ("monthly", MessageKind::Monthly), ("raid", MessageKind::Raid)];

    /// The kind a save names. Saves from before app 0.22.74 name none: their texts tell.
    pub fn of_save(name: Option<&str>, text: &str) -> MessageKind {
        match name {
            Some(n) => Self::NAMES.iter().find(|(x, _)| *x == n).map_or(MessageKind::Other, |(_, k)| *k),
            None if text.starts_with("Monthly report") => MessageKind::Monthly,
            None if text.contains(" struck ") || text.contains("drove the raid") => MessageKind::Raid,
            None => MessageKind::Other,
        }
    }
}

/// A line in the message log.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub hour: f64,
    pub text: String,
    pub kind: MessageKind,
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
    /// A report to read (`reports:`): the week's, the month's, modules or a topic.
    Report(reports::Report),
    /// The player's sensors have found a contact (its notice comes with it).
    Sighted { contact: u32 },
    /// The sensors have lost a contact that the squadron of `craft` was after; it now flies
    /// to where the contact was last seen.
    Lost { contact: u32, craft: usize },
    /// An interception has reached its contact: fly the battle.
    Battle { contact: u32 },
    /// A supply convoy (index into `logistics.convoys`) has been ambushed: fly its escort
    /// (the campaign's ambush mission) or let it fight through
    /// ([`Campaign::convoy_result`]). It waits where it is until then.
    Convoy { convoy: usize },
    /// The notice just before told of finished work: the topic, and the page of the archive
    /// that its result opened (for one that is asked again and again and has no page itself).
    Learnt { topic: usize, entry: Option<usize> },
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
    /// A colony ship (index into `colonies.ships`) is under attack: fly its defence or let
    /// it be ([`Campaign::colony_result`]). It waits until then.
    Colony { ship: usize },
    /// Somebody invites the player to a raid ([`relations`]). It waits in the campaign's state
    /// (`story.raids.invitation`) until it is answered or lapses.
    Invitation,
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
    /// Thrust of a fitted engine, kN (`None`: the class's own).
    pub thrust: Option<f32>,
    /// What a fitted engine adds to the class's speed and push (`items.<id>.speed`; 0.2: a
    /// fifth more).
    pub speed: f32,
    /// It needs no lanes, and so no jump points (`items.<id>.off_lanes`).
    pub free_jump: bool,
    /// Slot kinds shot away and not replaced: the class's own do not stand in for them.
    pub bare: Vec<String>,
    /// The parts that are not whole, by id: what is left of each ([`wear`]).
    pub wear: Vec<(String, f32)>,
}

/// One campaign in progress.
#[derive(Debug, Clone, PartialEq)]
pub struct Campaign {
    /// The contact of the ambush being fought ([`ambush`]), and the hour of the last one.
    pub sprung: Option<u32>,
    pub ambushed_at: Option<f64>,
    /// Notices raised outside the clock (a debrief moving a faction's stance): the
    /// screen shows them at once. Not saved: they are shown before the next save.
    pub notices: Vec<String>,
    /// Where in `craft` a craft was when it was removed, in order. Whoever remembers a craft by
    /// its place follows them ([`follow_craft`]) and empties the list. Not saved.
    pub removed_craft: Vec<usize>,
    /// The same for `logistics.facilities`.
    pub removed_facilities: Vec<usize>,
    /// The account of the last battle, for the debriefing, which takes it. Not saved.
    pub tally: Option<debrief::Tally>,
    /// How what the last battle was fought over came out of it (`threats`). Not saved.
    pub relief: threats::Relief,
    /// Capital ships adrift, each with its contact (`hulks:`).
    pub hulks: Vec<hulks::Hulk>,
    /// Whether the last battle's field was held, for the pilots shot down in it. Not saved.
    pub field_held: bool,
    /// Whether [`Campaign::pilots_flew`] has written the last battle's record, so that its
    /// result does not count it again. Not saved.
    pub flight_noted: bool,
    /// What a flown battle left of the enemy, for [`Campaign::battle_result`] to take
    /// (`None`: not known, as when it was settled without a battle).
    pub enemies_left: Option<Vec<pursuit::Survivor>>,
    /// The craft taken in the last battle, for [`Campaign::battle_result`] to take. Not saved.
    pub captures: Vec<captives::Capture>,
    /// The raids with a target that have been met, or have arrived (`pursuit:`).
    pub chases: Vec<pursuit::Chase>,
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
    /// Per base type: how many capital ships of it can be bought.
    pub offers: Vec<capital::Offer>,
    /// What the weekly and monthly reports remember.
    pub reports: reports::ReportLog,
    /// Colony ships, colonies and prisoners.
    pub colonies: colony::Colonies,
    /// The player's probes on the map.
    pub probes: probes::Probes,
    /// The map's lanes the player knows, as indices into its `lanes:` (`maps.<id>.uncharted`).
    pub charted: std::collections::BTreeSet<usize>,
    /// What was lost with craft so far, by item (`lost(<item>)`).
    pub lost_items: std::collections::BTreeMap<usize, u32>,
    /// The contacts the sensors found, and how often each was lost again
    /// (`maps.<id>.lose_contacts`).
    pub tracked: std::collections::BTreeMap<u32, u32>,
    /// What the player has done since the campaign began, by name: `beams_fired`,
    /// `destroyed(<class>)`, `outposts_lost` … (`career`).
    pub career: std::collections::BTreeMap<String, u32>,
    /// The enemy's operations this month (`tempo:`).
    pub tempo: tempo::Plan,
    /// Craft that only pass through, and where each is going.
    pub visitors: visitors::Visitors,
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
    /// The diary of relations the reports chart ([`standings`]).
    pub standings: standings::Standings,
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
            q::RESEARCHING => Value::Bool(self.def.topic(name()).is_some_and(|t| c.bases.iter().any(|b| b.studies(t)))),
            q::HAS => Value::Num(self.def.item(name()).map_or(0.0, |i| c.stock_of(i) as f32)),
            q::FITTED => Value::Num(
                self.def
                    .item(name())
                    .map_or(0, |i| c.craft.iter().flat_map(|x| &x.fit).filter(|(_, f)| *f == i).count())
                    as f32,
            ),
            q::LOST => Value::Num(self.def.item(name()).and_then(|i| c.lost_items.get(&i)).map_or(0.0, |n| *n as f32)),
            q::MODULE_COUNT => {
                let m = self.def.module(name());
                let count = |b: &Base| b.modules.iter().filter(|x| Some(x.module) == m && x.working(c.hours)).count();
                Value::Num(match self.base {
                    Some(b) => count(&c.bases[b]),
                    None => c.bases.iter().map(count).sum(),
                } as f32)
            }
            q::BASES => Value::Num(c.fixed_bases() as f32),
            q::CAPITAL_SHIPS => Value::Num((c.bases.len() - c.fixed_bases()) as f32),
            q::FLEET => Value::Num(self.def.base_type(name()).map_or(0.0, |t| c.fleet_of(t) as f32)),
            q::SYSTEMS_HELD => {
                let held = |s: usize| (0..c.bases.len()).any(|b| c.bases[b].system == s && c.holds_system(self.def, b));
                Value::Num((0..c.systems.len()).filter(|&s| held(s)).count() as f32)
            }
            q::SEES => {
                let first = c.systems.iter().find(|s| s.class == name());
                Value::Bool(first.is_some_and(|s| c.sees(self.def, s.pos)))
            }
            q::COLONIES => Value::Num(c.colonies.settled.len() as f32),
            q::PRISONERS_HELD => Value::Num(c.colonies.held() as f32),
            q::PRISONERS_LOST => Value::Num(c.colonies.lost as f32),
            q::PRISONERS_RESCUED => Value::Num(c.colonies.rescued as f32),
            q::MONEY => Value::Num(c.money as f32),
            q::DAY => Value::Num((c.hours / 24.0).floor() as f32),
            q::MONTH => Value::Num(c.month_index(self.def, c.hours) as f32),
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
            q::ARC => Value::Num(self.def.story.arc(name()).map_or(0.0, |a| c.steps_told(self.def, a) as f32)),
            q::PLAN => Value::Num(self.def.story.plan(name()).map_or(0.0, |p| c.story.plan_progress(self.def, p))),
            q::RELATION => Value::Num(c.story.standing(name())),
            q::FIRED => Value::Num(self.def.story.event(name()).map_or(0.0, |e| c.story.fired[e] as f32)),
            q::ENCOUNTERS => Value::Num(c.figure(&format!("encounter({})", name())) as f32),
            q::FIGHTERS_OWNED => {
                Value::Num((0..c.craft.len()).filter(|&k| !c.is_transport(self.def, k)).count() as f32)
            }
            q::JOINT_RAIDS => Value::Num(c.joint_raids(self.def)),
            q::BATTLES_WON => Value::Num(c.story.battles_won as f32),
            q::MET => Value::Num(c.figure(&format!("met({})", name())) as f32),
            q::RATING => Value::Num(c.rating(self.def, name()).unwrap_or(0.0)),
            q::ALIEN_TECH => Value::Num(c.story.alien.tech.max(1) as f32),
            q::TOLD => Value::Num(c.told(name()) as f32),
            q::PROBES_OUT => Value::Num(c.probes.list.len() as f32),
            q::ALIEN_BASES_KNOWN => {
                Value::Num(c.aliens.bases.iter().filter(|b| aliens::known(c, self.def, b.system)).count() as f32)
            }
            q::ALIEN_OUTPOSTS_KNOWN => {
                Value::Num(c.aliens.outposts.iter().filter(|o| aliens::known(c, self.def, o.system)).count() as f32)
            }
            q::BASES_RESEARCHING => Value::Num(c.bases.iter().filter(|b| !b.studies.is_empty()).count() as f32),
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

/// What a flown battle did to one of the squadron's craft: its index, its condition
/// (`None`: destroyed) and its pilot's health, where the campaign keeps one.
pub type MateResult = (usize, Option<[f32; 5]>, Option<f32>);

impl Campaign {
    /// A new campaign from the strategy data, at a difficulty level, with a seed (used
    /// for a generated map unless the map fixes its own, and for every roll).
    pub fn new(def: &StrategyDef, difficulty: usize, seed: u64) -> Campaign {
        let rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let systems = match &def.map.kind {
            MapKind::Fixed => def.map.systems.iter().map(StarSystem::of).collect(),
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
                if def.start.clustered {
                    start_among_neighbours(&mut out, *size, &mut r);
                }
                if *black_hole_spacing > 0.0 {
                    // Never where the player's first bases stand.
                    let homes: Vec<&str> = def.start.bases.iter().map(|b| b.system.as_str()).collect();
                    let range = (*black_holes, *black_holes_max);
                    place_black_holes(&mut out, range, *black_hole_spacing, &homes, &mut r);
                }
                out
            }
        };
        let mut c = Campaign {
            notices: Vec::new(),
            sprung: None,
            ambushed_at: None,
            removed_craft: Vec::new(),
            removed_facilities: Vec::new(),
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
            next_month: Self::month_after(def, 0.0),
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
            standings: Default::default(),
            activity: Vec::new(),
            outposts: Vec::new(),
            system_scores: Vec::new(),
            pool_scores: [0.0, 0.0],
            raid_wins: Vec::new(),
            offscreen: Vec::new(),
            aliens: Default::default(),
            offers: Self::first_offers(def),
            colonies: Default::default(),
            probes: Default::default(),
            charted: Default::default(),
            lost_items: Default::default(),
            tracked: Default::default(),
            career: Default::default(),
            tempo: Default::default(),
            visitors: Default::default(),
            reports: Default::default(),
            autoplay_capture: false,
            tally: None,
            relief: Default::default(),
            hulks: Vec::new(),
            field_held: false,
            flight_noted: false,
            enemies_left: None,
            captures: Vec::new(),
            chases: Vec::new(),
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
                .map(|module| ModuleInst { module, ready_at: 0.0, wrecked: false, slot: None, upgrade: None })
                .collect();
            c.bases.push(Base {
                name: b.name.clone(),
                base_type: bt,
                system: sys,
                modules,
                studies: Vec::new(),
                slots: Vec::new(),
                jobs: Vec::new(),
                stock: Vec::new(),
                ready_at: 0.0,
                hull: def.base_types[bt].hull,
                parts: Vec::new(),
                ship: def.base_types[bt]
                    .capital
                    .is_some()
                    .then(|| capital::ShipState { pos: c.systems[sys].pos, ..Default::default() }),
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
        c.top_up_recruits(def); // (Their number may hang on the outposts just placed.)
        if let Some(l) = &def.logistics {
            c.logistics = logistics::Logistics::new(l, c.systems.len());
            if !c.bases.is_empty() {
                c.logistics.base_goods = vec![Vec::new(); c.bases.len()];
                c.logistics.base_goods[0] = def.start.materials.clone();
            }
            c.found_corporations(def);
        }
        c.chart_lanes(def, &mut Vec::new());
        c.log(format!("Campaign begins: {}", def.start.date));
        c.record_standings(def);
        c
    }

    /// Which month of the campaign `hour` lies in, from 0.
    pub fn month_index(&self, def: &StrategyDef, hour: f64) -> usize {
        if !def.clock.calendar_months {
            return (hour / MONTH).max(0.0) as usize;
        }
        let (a, b) = (def.start.date, def.start.date.plus_days((hour / 24.0).max(0.0) as u32));
        ((b.year - a.year) * 12 + b.month as i32 - a.month as i32).max(0) as usize
    }

    /// The hour at which the month after the one `hour` lies in begins.
    pub(crate) fn month_after(def: &StrategyDef, hour: f64) -> f64 {
        if !def.clock.calendar_months {
            return hour + MONTH;
        }
        let day = (hour / 24.0).max(0.0) as u32;
        let now = def.start.date.plus_days(day);
        // (No month is longer than 31 days, so one of these is the next one's first.)
        let left = (1..=31).find(|&n| now.plus_days(n).day == 1).unwrap_or(30);
        (day + left) as f64 * 24.0
    }

    /// The calendar date now.
    pub fn date(&self, def: &StrategyDef) -> crate::content::strategy::Date {
        def.start.date.plus_days((self.hours / 24.0).floor() as u32)
    }

    fn log(&mut self, text: String) {
        self.log_as(MessageKind::Other, text);
    }

    fn log_as(&mut self, kind: MessageKind, text: String) {
        self.messages.push(Message { hour: self.hours, text, kind });
    }

    pub(crate) fn roll(&mut self) -> f32 {
        next_random(&mut self.rng)
    }

    /// A random index into a list of `n` things; `None` (and no die thrown) when it is empty.
    pub(crate) fn pick(&mut self, n: usize) -> Option<usize> {
        (n > 0).then(|| ((self.roll() * n as f32) as usize).min(n - 1))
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
        let name = self.free_craft_name(&def.hulls[hull].id);
        let fit = self.factory_fit(def, hull);
        self.craft.push(Craft {
            route: Vec::new(),
            name,
            hull,
            base,
            fit,
            away: None,
            fuel: None,
            patrol: None,
            leads: false,
            wear: Vec::new(),
            adrift: false,
            resumes: None,
            condition: None,
            short: Vec::new(),
            bare: Vec::new(),
        });
    }

    /// The class's name with the lowest number no craft bears: a lost craft's number is given
    /// out again, and one the player gave by hand is passed over.
    fn free_craft_name(&self, class: &str) -> String {
        let class = class.to_uppercase();
        (1..)
            .map(|n| format!("{class}-{n}"))
            .find(|name| !self.craft.iter().any(|c| c.name.eq_ignore_ascii_case(name)))
            // (The range has no end and the craft do.)
            .unwrap_or(class)
    }

    /// Whether item `i` can be had now: `available`, asked without changing the campaign (a roll
    /// in its condition uses a copy of the generator), so that a price can be shown every frame.
    fn offered(&self, def: &StrategyDef, i: usize) -> bool {
        let item = &def.items[i];
        def.unlocked_by(&format!("items.{}", item.id)).is_none_or(|t| self.known[t])
            && self.placement_ok(def, item.requires.as_ref(), 0)
    }

    /// The price of a new `hull`: its own, and `economy.craft_equipment` of what the works
    /// mount on it (`0x40a5f1`).
    pub fn hull_price(&self, def: &StrategyDef, hull: usize) -> f64 {
        let own = def.hulls[hull].cost as f64;
        if def.craft_equipment <= 0.0 {
            return own;
        }
        own + self.fit_worth(def, &self.factory_fit(def, hull)) * def.craft_equipment as f64
    }

    /// The list price of what is fitted, a missile launcher's rounds included.
    pub(super) fn fit_worth(&self, def: &StrategyDef, fit: &[(String, usize)]) -> f64 {
        fit.iter().map(|(_, i)| def.items[*i].cost as f64 * def.items[*i].rounds.max(1) as f64).sum()
    }

    /// What the works mount on a new `hull`: on each hard point of its `factory` list the
    /// best, second best … equipment the campaign has now, never anything still to be
    /// researched. With fewer kinds available than asked for, the plainest is taken.
    fn factory_fit(&self, def: &StrategyDef, hull: usize) -> Vec<(String, usize)> {
        let mut fit = Vec::new();
        for (kind, ranks) in &def.hulls[hull].factory {
            let Some((_, ladder)) = def.factory_fit.iter().find(|(k, _)| k == kind) else { continue };
            let have: Vec<usize> = ladder.iter().copied().filter(|&i| self.offered(def, i)).collect();
            for rank in ranks.iter().filter(|r| **r > 0) {
                if let Some(&i) = have.get(*rank as usize - 1).or(have.last()) {
                    fit.push((kind.clone(), i));
                }
            }
        }
        fit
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

    /// Gives the pilots called "Pilot 4" real names, when the rules have names now: a
    /// campaign begun without the player's game files, or before the pack had names, was
    /// left with numbers.
    pub(crate) fn name_the_nameless(&mut self, def: &StrategyDef) {
        let has_names = def.pilots.as_ref().is_some_and(|r| {
            !r.names.is_empty()
                || (r.name.is_some()
                    && !r.name_parts.is_empty()
                    && r.name_parts.iter().all(|(_, list)| !list.is_empty()))
        });
        if !has_names {
            return;
        }
        let numbered = |p: &Pilot| p.name.strip_prefix("Pilot ").is_some_and(|n| n.parse::<u32>().is_ok());
        for k in 0..self.pilots.len() {
            if numbered(&self.pilots[k]) {
                self.pilots[k].name = self.pilot_name(def);
            }
        }
        for k in 0..self.recruits.len() {
            if numbered(&self.recruits[k]) {
                self.recruits[k].name = self.pilot_name(def);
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
        // With promotions by record, a recruit has a record that fits the rank: as many
        // missions as its figure, and points between it and the next.
        let (mut missions, mut points) = (0, 0.0);
        if let Some(r) = rules.filter(|r| r.promotion.is_some()) {
            let next = r.ranks.get(rank + 1).map_or(experience, |(_, need)| *need);
            missions = experience as u32;
            points = (experience + (next - experience) * self.roll()).trunc();
        }
        Pilot {
            face: face_of(&name, rules.map_or(&[], |r| &r.names)),
            name,
            stats,
            experience,
            kills: points as u32,
            missions,
            state: PilotState::Ready,
            craft: None,
            training: false,
            health: max_health,
            max_health,
            trained: 0.0,
            points,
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

    /// What hiring `p` costs: the flat fee, or by the pilot's own pay (`fee_year_less`).
    pub fn hire_fee(def: &StrategyDef, p: &Pilot) -> f32 {
        let Some(r) = def.pilots.as_ref() else { return 0.0 };
        r.fee_year_less.map_or(r.recruit_fee, |less| (12.0 * Self::salary(def, p) - less).max(0.0))
    }

    /// With `pool_per_outpost`: makes the candidates up to what the outposts can offer.
    /// Returns whether the campaign works that way.
    pub(crate) fn top_up_recruits(&mut self, def: &StrategyDef) -> bool {
        let Some(r) = def.pilots.as_ref().filter(|p| p.pool_per_outpost > 0) else { return false };
        let outposts = self.outposts.iter().filter(|o| o.stands(self.hours)).count();
        let n = (r.pool_per_outpost as usize * outposts).min(r.pool as usize);
        while self.recruits.len() < n {
            let p = self.make_pilot(def);
            self.recruits.push(p);
        }
        true
    }

    /// Whether goods come by outpost freighter and no outpost is left to send any.
    fn cut_off(&self, def: &StrategyDef) -> Result<(), String> {
        let none = !self.outposts.iter().any(|o| o.stands(self.hours));
        match def.shipments.is_some() && def.outposts.is_some() && none {
            true => Err("no outpost is left to send anything".into()),
            false => Ok(()),
        }
    }

    fn refresh_recruits(&mut self, def: &StrategyDef) {
        if self.top_up_recruits(def) {
            return;
        }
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
    /// With `manufacture.pay_order` the whole job goes, and what is not made is refunded.
    pub fn cancel_job(&mut self, def: &StrategyDef, base: usize, j: usize) -> Result<(), String> {
        if def.manufacture.as_ref().is_some_and(|m| m.pay_order) {
            let job = self.bases.get(base).ok_or("no such base")?.jobs.get(j).ok_or("no such job")?;
            let back = production::unit_cost(self, def, job.product) * job.count as f64;
            self.bases[base].jobs.remove(j);
            self.money += back;
            return Ok(());
        }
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
        // (`+ 0.0`: the sum of nothing is -0, which would be shown with its sign.)
        let used = self.bases[base].stock.iter().map(|(i, n)| def.items[*i].size * *n as f32).sum::<f32>() + 0.0;
        // A ship without a store has room for nothing, not for everything.
        let bt = &def.base_types[self.bases[base].base_type];
        let limited = hub > 0.0 || bt.storage_limited || self.bases[base].ship.is_some();
        let cap = limited.then(|| hub + self.effect(def, base, "storage"));
        (cap, used)
    }

    /// What dismantling module `m` of base `base` gives back: a wreck nothing.
    pub fn module_refund(&self, def: &StrategyDef, base: usize, m: usize) -> f64 {
        let Some(x) = self.bases.get(base).and_then(|b| b.modules.get(m)).filter(|x| !x.wrecked) else { return 0.0 };
        let paid = def.modules[x.module].cost + x.upgrade.map_or(0.0, |(to, _)| def.modules[to].upgrade_cost);
        paid as f64 * def.dismantle_refund as f64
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
        let refund = self.module_refund(def, base, m);
        // Taking one away must not move the others along.
        let places = self.module_places(def, base);
        let b = &mut self.bases[base];
        b.modules.iter_mut().zip(places).for_each(|(m, p)| m.slot = p);
        let gone = b.modules.remove(m);
        let md = &def.modules[gone.module];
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
                Product::Hull(_) | Product::Pilot(_) | Product::Craft(_) => None,
            })
            .sum();
        Some(self.store_free(def, base) - inbound - self.haul_size(def, base))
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
                Product::Hull(_) | Product::Pilot(_) | Product::Craft(_) => None,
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
                .max_by(|&a, &b| {
                    let prefer = &def.base_types[base_type].prefer;
                    let place = |m: usize| prefer.iter().position(|p| *p == def.modules[m].id).unwrap_or(prefer.len());
                    let cost = def.modules[a].cost.total_cmp(&def.modules[b].cost);
                    place(b).cmp(&place(a)).then(cost)
                });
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
        def.hull_speed(hull, mass) * factor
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
        self.count("modules_lost", 1);
        // The work on it is lost too.
        self.bases[base].modules[m].upgrade = None;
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
                        self.lose_craft(k);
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
        let ship = self.bases[base].ship.is_some();
        if !ship && self.fixed_bases() == 1 {
            return Err("you cannot dismantle your last base".into());
        }
        if self.under_way(base) {
            return Err(format!("{} is under way", self.bases[base].name));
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
        // The other bases, nearest first, without ships that have no room for anything. (There
        // is one: the last base cannot go, and a ship always has a base besides it.)
        let mut others = self.bases_by_distance(base);
        others.retain(|&b| self.workplace(def, b));
        let Some(&nearest) = others.first() else { return Err("there is no other base".into()) };
        let price = self.ship_price(def, self.bases[base].base_type);
        let share = def.dismantle_refund as f64;
        let bt = &def.base_types[self.bases[base].base_type];
        // What the hub itself cost: its share of a price made up of parts, else the price.
        let hub = match () {
            _ if ship => price as f32,
            _ if def.dismantle_sells => 0.0,
            _ if bt.price_share > 0.0 => bt.hub_cost * bt.price_share,
            _ => bt.cost,
        };
        let mut refund = hub as f64 * share;
        refund += self.bases[base]
            .modules
            .iter()
            .chain(&self.bases[base].parts)
            .filter(|m| !m.wrecked)
            .map(|m| def.modules[m.module].cost as f64 * share)
            .sum::<f64>();
        self.unpack_all(base);
        // Craft: rehoused where there is hangar room, else sold.
        let mut sold = 0;
        let mut k = 0;
        while k < self.craft.len() {
            if self.craft[k].base != base {
                k += 1;
                continue;
            }
            let to = others.iter().copied().filter(|_| ship || !def.dismantle_sells).find(|&b| {
                (self.craft.iter().filter(|c| c.base == b).count() as u32) < self.hangar(def, b)
                    || def.base_types[self.bases[b].base_type].hangar + self.effect(def, b, "hangar") <= 0.0
            });
            match to {
                Some(b) => {
                    self.craft[k].base = b;
                    k += 1;
                }
                None => {
                    // (Where craft are sold, one goes for what it would bring.)
                    let worth = self.craft_value(def, k);
                    refund += if worth > 0.0 { worth } else { def.hulls[self.craft[k].hull].cost as f64 * share };
                    sold += 1;
                    self.remove_craft(k);
                }
            }
        }
        // Stock: to the nearest base with room, else sold.
        let mut sales = 0.0;
        for (item, n) in std::mem::take(&mut self.bases[base].stock) {
            let mut left = n;
            for &b in others.iter().filter(|_| ship || !def.dismantle_sells) {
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
            if def.items[item].sold.is_empty() {
                sales += self.sale_value(def, item, left);
                self.fill_market(def, item, left);
            }
        }
        refund += sales;
        if def.dismantle_sells && !ship {
            // Goods on their way here are paid back; ships and pilots go to the nearest base.
            for d in self.deliveries.iter().filter(|d| d.base == base && !d.from_parts) {
                if let Product::Item(i) = d.product {
                    refund += def.items[i].cost as f64 * d.count as f64;
                }
            }
            self.deliveries.retain(|d| d.base != base || !matches!(d.product, Product::Item(_)));
        }
        self.forget_base(base, Some(nearest));
        self.money += refund;
        let mut t = format!("{name} dismantled ({refund:.0} back)");
        if sold > 0 {
            t += &format!("; {sold} craft sold for want of hangar room");
        }
        self.log(t);
        Ok(())
    }

    /// Takes base `base` out of the list. Everything that names bases by index is pointed to
    /// base `heir` (craft, deliveries, convoys, goods), and the indices after it move down by
    /// one. Without an heir what was bound for it is gone.
    pub(crate) fn forget_base(&mut self, base: usize, heir: Option<usize>) {
        self.haulage_loses(logistics::Dest::Base(base));
        let after = |b: usize| if b > base { b - 1 } else { b };
        if heir.is_none() {
            while let Some(k) = self.craft.iter().position(|c| c.base == base) {
                self.remove_craft(k);
            }
            self.deliveries.retain(|d| d.base != base);
            self.aliens.hunts.retain(|h| h.base != base);
            self.logistics.convoys.retain(|c| c.to != logistics::Dest::Base(base));
            self.logistics.imports.retain(|m| m.to != logistics::Dest::Base(base));
        }
        let to_nearest = heir.map_or(0, after);
        for c in &mut self.craft {
            c.base = if c.base == base { to_nearest } else { after(c.base) };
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
        // (What is paid for goes where the stores went.)
        let redirect = |d: &mut logistics::Dest| {
            if let logistics::Dest::Base(b) = d {
                *b = if *b == base { to_nearest } else { after(*b) };
            }
        };
        lg.imports.iter_mut().for_each(|m| redirect(&mut m.to));
        lg.ships.iter_mut().for_each(|s| redirect(&mut s.home));
        lg.barred.iter_mut().flat_map(|x| [&mut x.source, &mut x.to]).for_each(redirect);
        for o in &mut lg.orders {
            redirect(&mut o.source);
            redirect(&mut o.to);
        }
        for cv in &mut lg.convoys {
            redirect(&mut cv.to);
        }
        self.bases.remove(base);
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
                !self.known[t]
                    && (self.short_cut(def, t)
                        || (self.holds(def, def.research[t].requires.as_ref()) && self.artefact_open(def, t)))
            })
            // Station-only topics are researched at research stations, not at bases.
            .filter(|&t| !def.logistics.as_ref().is_some_and(|l| l.station_topics.get(t).is_some_and(|s| s.is_some())))
            .collect()
    }

    /// Topics that are on the bench but not understood (`early:`): listed, with what has to be
    /// learnt first, though nobody can begin them.
    pub fn glimpsed(&mut self, def: &StrategyDef) -> Vec<usize> {
        let open = self.researchable(def);
        let seen = |t: &usize| {
            let when = def.research[*t].early.as_ref().map(|(when, _)| when);
            when.is_some() && !self.known[*t] && !open.contains(t) && self.holds(def, when)
        };
        (0..def.research.len()).filter(seen).collect()
    }

    // --- Orders ---------------------------------------------------------------------

    /// The research units a base does an hour (`research_model.rate`).
    pub fn research_rate(&mut self, def: &StrategyDef, base: usize) -> f32 {
        // A link cut off counts as little as a wrecked one while the rate is worked out.
        let cut = self.jammed_links(def, base);
        cut.iter().for_each(|&m| self.bases[base].modules[m].wrecked = true);
        let rate = self.eval(def, &def.research_model.rate, Some(base)).max(0.0);
        cut.iter().for_each(|&m| self.bases[base].modules[m].wrecked = false);
        rate * (1.0 - self.jammed(def, base))
    }

    /// The downlinks of a base that enemy contacts cut off (`raids.<id>.jams.links`), as
    /// indices into its modules. Each contact takes the first links still free, of the first
    /// base in its reach that has any.
    pub fn jammed_links(&self, def: &StrategyDef, base: usize) -> Vec<usize> {
        let Some(group) = &def.research_model.links else { return Vec::new() };
        let mut free: Vec<Vec<usize>> = self
            .bases
            .iter()
            .map(|b| {
                let link = |m: &ModuleInst| m.working(self.hours) && def.modules[m.module].group == *group;
                (0..b.modules.len()).filter(|&k| link(&b.modules[k])).collect()
            })
            .collect();
        let mut cut = Vec::new();
        for (c, j) in self.contacts.iter().filter_map(|c| def.raids[c.raid].jams.map(|j| (c, j))) {
            for _ in 0..j.links {
                let reach = |b: &usize| !free[*b].is_empty() && distance(c.pos, self.base_pos(*b)) < j.radius;
                let Some(b) = (0..free.len()).find(reach) else { break };
                let m = free[b].remove(0);
                if b == base {
                    cut.push(m);
                }
            }
        }
        cut
    }

    /// The share of a base's research lost to enemy contacts near it (`raids.<id>.jams`).
    /// Several do not add up: the strongest counts. Seen or not, they disturb it.
    pub fn jammed(&self, def: &StrategyDef, base: usize) -> f32 {
        if base >= self.bases.len() {
            return 0.0;
        }
        let at = self.base_pos(base);
        self.contacts
            .iter()
            .filter_map(|c| def.raids[c.raid].jams.map(|j| (c, j)))
            .filter(|(c, j)| distance(c.pos, at) <= j.radius)
            .map(|(_, j)| j.share)
            .fold(0.0, f32::max)
    }

    /// The topic whose progress is lost when `base` takes up `topic` instead: the one it is on,
    /// once begun, if no other base studies it too (`research_model.switching: lose_progress`).
    pub fn lost_by_switching(&self, def: &StrategyDef, base: usize, topic: usize) -> Option<usize> {
        let old = self.replaced_topic(def, base, topic).filter(|o| self.progress[*o] > 0.0)?;
        let shared = self.bases.iter().enumerate().any(|(i, b)| i != base && b.in_labs(old));
        (def.research_model.switching_loses && !shared).then_some(old)
    }

    /// Sets a base researching a topic. Switching away may lose the old topic's
    /// progress (`research_model.switching`).
    pub fn start_research(&mut self, def: &StrategyDef, base: usize, topic: usize) -> Result<(), String> {
        if self.bases.get(base).is_some_and(|b| b.ship.is_some()) {
            return Err("research is done at a base".into());
        }
        if !self.researchable(def).contains(&topic) {
            return Err(format!("{} cannot be researched now", def.research[topic].name));
        }
        // Some topics have a place of their own (`slot:`), and leave the laboratories to theirs.
        if let Some(s) = self.open_slot(def, topic) {
            self.bases[base].study(s, topic);
            return Ok(());
        }
        if let Some(old) = self.lost_by_switching(def, base, topic) {
            self.progress[old] = 0.0;
        }
        self.take_up(def, base, topic)
    }

    /// The attachment point (an index into `view.slots`) of each module of a base, in the
    /// order of its modules.
    pub fn module_places(&self, def: &StrategyDef, base: usize) -> Vec<Option<usize>> {
        let b = &self.bases[base];
        def.base_types[b.base_type]
            .view
            .as_ref()
            .map_or(vec![None; b.modules.len()], |v| v.places(&def.modules, &b.modules))
    }

    /// Orders a module built on attachment point `slot` of a base (an index into its type's
    /// `view.slots`), which must be free and made for such a module.
    pub fn build_module_at(
        &mut self,
        def: &StrategyDef,
        base: usize,
        module: usize,
        slot: usize,
    ) -> Result<(), String> {
        let b = self.bases.get(base).ok_or("no such base")?;
        let m = &def.modules[module];
        let view = def.base_types[b.base_type].view.as_ref().ok_or("this base has no attachment points")?;
        // An upgrade stands where the old one does, wherever the player points.
        if self.module_to_upgrade(def, base, module).is_some() || self.module_replaced(def, base, module).is_some() {
            return self.build_module(def, base, module);
        }
        if slot >= view.slots.len() || !view.takes(slot, m) {
            return Err(format!("{} does not fit there", m.name));
        }
        let places = self.module_places(def, base);
        if places.contains(&Some(slot)) {
            return Err("there is a module there already".into());
        }
        self.build_module(def, base, module)?;
        // The others stay where they are seen, whatever is built or removed from now on.
        let modules = &mut self.bases[base].modules;
        modules.iter_mut().zip(places).for_each(|(m, p)| m.slot = p);
        if let Some(new) = modules.last_mut() {
            new.slot = Some(slot);
        }
        Ok(())
    }

    /// The module at a base that ordering `module` there would turn into it (`upgrades:`).
    pub fn module_to_upgrade(&self, def: &StrategyDef, base: usize, module: usize) -> Option<usize> {
        let old = def.modules[module].upgrades.as_ref()?;
        let fits = |m: &ModuleInst| def.modules[m.module].id == *old && m.working(self.hours) && m.upgrade.is_none();
        self.bases.get(base)?.modules.iter().position(fits)
    }

    /// The module at a base that ordering `module` there would do away with
    /// (`base_types.<id>.replaces`): one of its group, when the group is full. Another of the
    /// very same kind is refused, as there would be nothing gained.
    pub fn module_replaced(&self, def: &StrategyDef, base: usize, module: usize) -> Option<usize> {
        let b = self.bases.get(base)?;
        let (bt, group) = (&def.base_types[b.base_type], &def.modules[module].group);
        let limit = bt.limits.iter().find(|(g, _)| g == group)?.1 as usize;
        let mut there = (0..b.modules.len()).filter(|&k| def.modules[b.modules[k].module].group == *group);
        if !bt.replaces.contains(group) || there.clone().count() < limit {
            return None;
        }
        there.find(|&k| b.modules[k].module != module)
    }

    /// What `module` costs at a base and the hours it takes: from scratch, or as an upgrade.
    pub fn module_price(&self, def: &StrategyDef, base: usize, module: usize) -> (f32, f32) {
        let m = &def.modules[module];
        match self.module_to_upgrade(def, base, module) {
            Some(_) => (m.upgrade_cost, m.upgrade_time),
            None => (m.cost, m.build_time),
        }
    }

    /// Orders a module built at a base (paid now; ready after its build time). A base with
    /// the module it `upgrades` has that one turned into it instead.
    pub fn build_module(&mut self, def: &StrategyDef, base: usize, module: usize) -> Result<(), String> {
        let m = &def.modules[module];
        if !self.available(def, &format!("modules.{}", m.id)) {
            return Err(format!("{} is not available yet", m.name));
        }
        if self.bases[base].ship.is_some() {
            return Err("a ship builds nothing: order the module at a base and fit it there".into());
        }
        if let Some(k) = self.module_to_upgrade(def, base, module) {
            let (cost, time) = (m.upgrade_cost as f64, m.upgrade_time as f64);
            if self.money < cost {
                return Err(format!("{} costs {cost:.0}; there is {:.0}", m.name, self.money));
            }
            self.money -= cost;
            let old = &mut self.bases[base].modules[k];
            old.upgrade = Some((module, self.hours + time));
            let was = &def.modules[old.module].name;
            let t = format!("{}: {was} being upgraded to {}", self.bases[base].name, m.name);
            self.log(t);
            return Ok(());
        }
        if self.bases[base].modules.iter().any(|x| x.upgrade.is_some_and(|(to, _)| to == module)) {
            return Err(format!("{} is already being upgraded to {}", self.bases[base].name, m.name));
        }
        if let Some(old) = self.module_replaced(def, base, module) {
            if self.money < m.cost as f64 {
                return Err(format!("{} costs {:.0}; there is {:.0}", m.name, m.cost, self.money));
            }
            // The new one stands where the old one stood, which is gone at once.
            self.money -= m.cost as f64;
            let ready_at = self.hours.max(self.bases[base].ready_at) + m.build_time as f64;
            let slot = self.bases[base].modules[old].slot;
            self.bases[base].modules[old] = ModuleInst { module, ready_at, wrecked: false, slot, upgrade: None };
            return Ok(());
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
        if bt.view.as_ref().is_some_and(|v| !v.has_room(&def.modules, &self.bases[base].modules, m)) {
            return Err(format!("{} has no free attachment point for {}", self.bases[base].name, m.name));
        }
        if self.money < m.cost as f64 {
            return Err(format!("{} costs {:.0}; there is {:.0}", m.name, m.cost, self.money));
        }
        self.money -= m.cost as f64;
        let start = self.hours.max(self.bases[base].ready_at);
        self.bases[base].modules.push(ModuleInst {
            module,
            ready_at: start + m.build_time as f64,
            wrecked: false,
            slot: None,
            upgrade: None,
        });
        Ok(())
    }

    /// The discs of the star map (centre, radius) a new base must stand in: round each base
    /// (`maps.<id>.base_reach`), or the radar range of each base and probe (`base_in_radar`).
    /// `None`: it may stand anywhere, as it may without a base left.
    pub fn base_discs(&self, def: &StrategyDef) -> Option<Vec<([f32; 2], f32)>> {
        let homes = || self.bases.iter().filter(|b| b.ship.is_none());
        // (`?` on an `Option`: without a first home the answer is `None`.)
        homes().next()?;
        if def.map.base_in_radar {
            let bases = (0..self.bases.len()).map(|b| (self.base_pos(b), self.sensor_range(def, b)));
            let probes = (0..self.probes.list.len()).map(|p| (self.probes.list[p].pos, self.probe_range(def, p)));
            return Some(bases.chain(probes).filter(|d| d.1 > 0.0).collect());
        }
        let reach = def.map.base_reach;
        (reach > 0.0).then(|| homes().map(|b| (self.systems[b.system].pos, reach)).collect())
    }

    /// Whether system `system` is near enough for a new base (`base_discs`).
    pub fn base_in_reach(&self, def: &StrategyDef, system: usize) -> bool {
        let to = self.systems[system].pos;
        self.base_discs(def).is_none_or(|discs| discs.iter().any(|&(at, r)| distance(at, to) <= r))
    }

    /// Whether a system can take a new base of `base_type`, whatever it costs; the error says
    /// why not, in words for the player.
    pub fn base_site(&self, def: &StrategyDef, base_type: usize, system: usize) -> Result<(), String> {
        let (bt, name) = (&def.base_types[base_type], &self.systems[system].name);
        if self.bases.iter().any(|b| b.system == system && b.ship.is_none()) {
            return Err(format!("There is already a base at {name}"));
        }
        if def.map.base_in_radar && !self.base_in_reach(def, system) {
            return Err(format!("{name} is out of radar range: a new base needs radar there, from a base or a probe"));
        }
        if !self.base_in_reach(def, system) {
            let to = self.systems[system].pos;
            let far = |b: &&Base| distance(self.systems[b.system].pos, to);
            let homes = self.bases.iter().filter(|b| b.ship.is_none());
            let near = homes.min_by(|a, b| far(a).total_cmp(&far(b)));
            let (ly, from) = near.map_or((0.0, ""), |b| (far(&b) * def.map.unit_ly, b.name.as_str()));
            let reach = def.map.base_reach * def.map.unit_ly;
            return Err(format!(
                "{name} is too far away: {ly:.1} light years from {from}. A new base must be within {reach:.1}"
            ));
        }
        if !self.placement_ok(def, bt.placement.as_ref(), system) {
            return Err(format!("{name} is no place for a {}: it cannot be built there", bt.name));
        }
        self.on_the_chart(def, system)
    }

    /// Whether a new base of `base_type` can be ordered in a system now, and its price; the
    /// error says why not. Nothing is ordered: the map asks this before it asks the player.
    pub fn can_build_base(&mut self, def: &StrategyDef, base_type: usize, system: usize) -> Result<f64, String> {
        let bt = &def.base_types[base_type];
        if bt.capital.is_some() {
            return Err(format!("{} is bought, not built", bt.name));
        }
        self.base_site(def, base_type, system)?;
        if self.bases.iter().filter(|b| b.base_type == base_type).count() as u32 >= bt.max_bases {
            return Err(format!("You have {} {}s already, the most there can be", bt.max_bases, bt.name));
        }
        let price = self.base_price(def, base_type);
        if self.money < price {
            return Err(format!("There is not enough money for a {}", bt.name));
        }
        Ok(price)
    }

    /// Orders a new base built in a system.
    pub fn build_base(&mut self, def: &StrategyDef, base_type: usize, system: usize, name: &str) -> Result<(), String> {
        let price = self.can_build_base(def, base_type, system)?;
        let bt = &def.base_types[base_type];
        self.money -= price;
        let ready_at = self.hours + bt.build_time as f64;
        let modules = self
            .template_modules(def, base_type)
            .into_iter()
            .map(|module| ModuleInst { module, ready_at, wrecked: false, slot: None, upgrade: None })
            .collect();
        self.bases.push(Base {
            name: name.to_string(),
            base_type,
            system,
            modules,
            studies: Vec::new(),
            slots: Vec::new(),
            jobs: Vec::new(),
            stock: Vec::new(),
            ready_at,
            hull: bt.hull,
            parts: Vec::new(),
            ship: None,
        });
        Ok(())
    }

    /// Buys products for a base: paid now, delivered after `def.delivery` hours.
    pub fn buy(&mut self, def: &StrategyDef, base: usize, product: Product, count: u32) -> Result<(), String> {
        if self.bases.get(base).is_none_or(|b| b.ship.is_some()) {
            return Err("order it at a base, then send it aboard".into());
        }
        let what = match product {
            Product::Item(i) => format!("items.{}", def.items[i].id),
            Product::Hull(h) => format!("hulls.{}", def.hulls[h].id),
            Product::Pilot(_) => return Err("pilots are hired, not bought".into()),
            Product::Craft(_) => return Err("that one is yours already".into()),
        };
        if !Self::sold_ready(def, product) {
            return Err("this is made to order: see Manufacture".into());
        }
        if !self.available(def, &what) {
            return Err("not available yet".into());
        }
        // (A thing without a price is one that nobody sells.)
        if matches!(product, Product::Item(i) if def.items[i].cost <= 0.0) {
            return Err("nobody sells this".into());
        }
        if let Product::Item(i) = product {
            let shut = self.withheld(def, i);
            if !shut.is_empty() {
                let verb = if shut.len() == 1 { "refuses" } else { "refuse" };
                return Err(format!("unavailable: {} {verb} to sell to you", self.firm_names(def, &shut)));
            }
        }
        self.cut_off(def)?;
        // Without Earth there is only what the companies here have on their shelves.
        if !self.earth_open(def) {
            let there = match product {
                Product::Item(i) => {
                    self.buy_plan(def, base, i, count).unwrap_or_default().iter().map(|o| o.count).sum()
                }
                _ => 0,
            };
            if there < count {
                return Err(match there {
                    0 => "nobody in the region has any, and nothing comes from Earth now".to_string(),
                    n => format!("only {n} to be had: nothing comes from Earth now"),
                });
            }
        }
        let total = self.purchase_cost(def, base, product, count);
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
        // Corporations sell what they have in stock; Earth sends the rest.
        let plan = match product {
            Product::Item(i) => self.buy_plan(def, base, i, count).map(|p| (i, p)),
            _ => None,
        };
        if let Some((item, plan)) = plan {
            self.buy_from_plan(def, base, item, &plan);
            return Ok(());
        }
        let earth = def.logistics.as_ref().filter(|l| !l.corporations.is_empty()).map(|l| l.trade.earth_time);
        self.deliveries.push(Delivery {
            product,
            base,
            count,
            arrive_at: if let Some(h) = earth {
                self.hours + h as f64
            } else if def.shipments.is_some() {
                QUEUED
            } else {
                self.hours + def.delivery as f64
            },
            held: false,
            from_parts: false,
            from: None,
        });
        Ok(())
    }

    /// Sells items from a base's store at their sale price.
    pub fn sell(&mut self, def: &StrategyDef, base: usize, item: usize, count: u32) -> Result<(), String> {
        if !self.take_on_hand(def, base, item, count) {
            return Err("not that many in store".into());
        }
        self.money += self.sale_value(def, item, count);
        self.fill_market(def, item, count);
        let mut events = Vec::new();
        for _ in 0..count {
            self.apply_actions(def, &def.items[item].sold, &mut events);
        }
        // (No clock is running here to hand the events to.)
        self.notices.extend(events.into_iter().filter_map(|e| match e {
            Event::Notice(text, _) => Some(text),
            _ => None,
        }));
        Ok(())
    }

    /// Whether a product is sold ready made. With `manufacture.exclusive` whatever takes work
    /// to make has to be ordered from the works instead.
    pub fn sold_ready(def: &StrategyDef, product: Product) -> bool {
        let work = match product {
            Product::Item(i) => def.items[i].prod_time,
            Product::Hull(h) => def.hulls[h].prod_time,
            Product::Pilot(_) | Product::Craft(_) => return false,
        };
        work <= 0.0 || !def.manufacture.as_ref().is_some_and(|m| m.exclusive)
    }

    /// Queues manufacture at a base (the cost is paid as each unit starts).
    pub fn manufacture(&mut self, def: &StrategyDef, base: usize, product: Product, count: u32) -> Result<(), String> {
        if self.bases.get(base).is_none_or(|b| b.ship.is_some()) {
            return Err("a ship makes nothing itself".into());
        }
        let (what, work) = match product {
            Product::Item(i) => (format!("items.{}", def.items[i].id), def.items[i].prod_time),
            Product::Hull(h) => (format!("hulls.{}", def.hulls[h].id), def.hulls[h].prod_time),
            Product::Pilot(_) | Product::Craft(_) => return Err("pilots are hired, not made".into()),
        };
        if work <= 0.0 {
            return Err("this can only be bought".into());
        }
        if !self.available(def, &what) {
            return Err("not available yet".into());
        }
        self.cut_off(def)?;
        if def.manufacture.as_ref().is_some_and(|m| m.pay_order) {
            let total = production::unit_cost(self, def, product) * count as f64;
            if self.money < total {
                return Err(format!("costs {total:.0}; there is {:.0}", self.money));
            }
            if let (Product::Item(i), Some(room)) = (product, self.room(def, base)) {
                if def.items[i].size * count as f32 > room + 1e-3 {
                    return Err(format!("no room in store: {room:.0} left for this order"));
                }
            }
            self.money -= total;
        }
        let priority = def.priorities.as_ref().map_or(0, |p| p.start);
        self.bases[base].jobs.push(Job { product, left: work, count, started: false, priority });
        Ok(())
    }

    /// Hires a recruit.
    pub fn hire(&mut self, def: &StrategyDef, recruit: usize) -> Result<(), String> {
        let fee = Self::hire_fee(def, self.recruits.get(recruit).ok_or("no such recruit")?) as f64;
        self.cut_off(def)?;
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
        self.top_up_recruits(def);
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
                from: None,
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
        if !self.in_sight(def, c) {
            return Err("not on the sensors".into());
        }
        if def.raids[c.raid].fires.is_some() {
            return Err("too strong to be met in open space: be ready where it is going".into());
        }
        // (Raiders are met where they are going.)
        let target = self.meeting_point(def, c);
        // A rescue needs somewhere to put the people: a transport flies along, with its own
        // crew.
        let transport = match self.is_prison(contact) || def.raids[c.raid].transport {
            true => Some(self.free_transport(def, target).ok_or("this needs a transport: buy one, or wait for yours")?),
            // A ship adrift can be had without one, but is easier with it.
            false if self.hulk(contact).is_some() => {
                self.free_transport(def, target).filter(|&k| self.in_reach(def, &[k], target).is_ok())
            }
            false => None,
        };
        // (Those that would go: a craft out already is passed over below.)
        let squad: Vec<usize> = craft
            .iter()
            .chain(&transport)
            .copied()
            .filter(|&k| self.craft.get(k).is_some_and(|c| c.away.is_none()))
            .collect();
        self.in_reach(def, &squad, target)?;
        let straight = self.flies_straight(def, &squad);
        let mut sent = 0;
        // (Transports and grapplers come last, and do not go alone.)
        let (tugs, fighters): (Vec<usize>, Vec<usize>) = craft.iter().partition(|&&k| self.is_grappler(def, k));
        for &k in fighters.iter().chain(&tugs).chain(&transport) {
            let crewed = (transport == Some(k) || tugs.contains(&k)) && sent > 0;
            if self.craft.get(k).is_some_and(|c| c.away.is_none())
                && !self.craft[k].adrift
                && (crewed || self.pilots.iter().any(|p| p.craft == Some(k) && p.state == PilotState::Ready))
            {
                let home = self.base_pos(self.craft[k].base);
                self.craft[k].away = Some((contact, home));
                self.craft[k].patrol = None;
                self.craft[k].leads = sent == 0;
                // X-COM activity: one mission launched, at its launch point (§14.7).
                if sent == 0 {
                    self.count_activity(def, home, 1);
                }
                // On a lane map, along the lanes to where it is to be met.
                self.craft[k].route = self.way_to_meet(def, straight, home, target);
                sent += 1;
            }
        }
        if sent == 0 {
            return Err("no ready craft with a pilot".into());
        }
        self.fuel_up(def, contact);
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
        self.can_order(def, k)?;
        if id == u32::MAX {
            return Err("already on the way home".into());
        }
        for j in squad {
            self.turn(def, j, u32::MAX, self.base_pos(self.craft[j].base));
        }
        self.drop_empty_assault(id);
        Ok(())
    }

    /// Orders craft `k`'s squadron after another contact, from where it is.
    pub fn redirect(&mut self, def: &StrategyDef, k: usize, contact: u32) -> Result<(), String> {
        let (squad, id) = self.at_large(k)?;
        self.can_order(def, k)?;
        let Some(c) = self.contacts.iter().find(|c| c.id == contact) else { return Err("no such contact".into()) };
        if !self.in_sight(def, c) {
            return Err("not on the sensors".into());
        }
        let target = self.meeting_point(def, c);
        self.in_reach(def, &squad, target)?;
        let needs = self.is_prison(contact) || def.raids[c.raid].transport;
        if needs && !squad.iter().any(|&j| self.carries_people(def, j)) {
            return Err("this needs a transport: send one from its hangar".into());
        }
        for j in squad {
            self.turn(def, j, contact, target);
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
        // (One under tow is not spoken to, though it is on the way home like others.)
        let mut squad = self.squadron(k);
        squad.retain(|&j| j == k || !self.craft[j].adrift);
        Ok((squad, id))
    }

    /// The stars a craft at `from` passes on its way to meet a contact at `to` (last of them the
    /// one the contact is at or nearest, unless it is met on a lane before that).
    fn way_to_meet(&self, def: &StrategyDef, straight: bool, from: [f32; 2], to: [f32; 2]) -> Vec<[f32; 2]> {
        if straight {
            return Vec::new();
        }
        let mut way = self.course(def, false, from, to);
        let star = self.systems[self.nearest_system(to)].pos;
        if distance(star, to) < 1.0 && distance(star, from) >= 1.0 {
            way.push(star);
        }
        way
    }

    /// Points craft `j` at a contact (`u32::MAX`: home), which is at `to`: on a lane map along
    /// the lanes, from wherever it is.
    fn turn(&mut self, def: &StrategyDef, j: usize, target: u32, to: [f32; 2]) {
        let Some((_, pos)) = self.craft[j].away else { return };
        let straight = self.flies_straight(def, &self.squadron(j));
        self.craft[j].route = self.way_to_meet(def, straight, pos, to);
        self.craft[j].away = Some((target, pos));
        self.craft[j].patrol = None;
    }

    /// An attack on one of the rival's places that nobody flies any more is called off.
    fn drop_empty_assault(&mut self, contact: u32) {
        let assault = self.aliens.assaults.iter().any(|a| a.contact == contact);
        if assault && self.sent_to(contact).is_empty() {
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

    /// The system nearest a map point.
    pub fn nearest_system(&self, p: [f32; 2]) -> usize {
        (0..self.systems.len())
            .min_by(|a, b| distance(self.systems[*a].pos, p).total_cmp(&distance(self.systems[*b].pos, p)))
            .unwrap_or(0)
    }

    /// The shortest way along the map's lanes from system `from` to system `to`, as the
    /// positions of the systems after `from` (ending with `to`). Dijkstra's algorithm:
    /// repeatedly settle the unsettled system with the shortest known distance and
    /// relax its lanes. Empty when `from == to`; a straight hop when no lanes join them. (The
    /// rival's secret lanes are not among them.)
    pub fn lane_route(&self, def: &StrategyDef, from: usize, to: usize) -> Vec<[f32; 2]> {
        let public = |l: usize| !def.map.secret_lanes.contains(&l);
        self.route_by(def, from, to, public).unwrap_or_else(|| vec![self.systems[to].pos])
    }

    /// [`Campaign::lane_route`] by only those lanes that `open` allows; `None` when they do not
    /// lead there.
    fn route_by(
        &self,
        def: &StrategyDef,
        from: usize,
        to: usize,
        open: impl Fn(usize) -> bool,
    ) -> Option<Vec<[f32; 2]>> {
        if from == to {
            return Some(Vec::new());
        }
        let n = self.systems.len();
        let lanes: Vec<(usize, usize)> =
            (0..def.map.lanes.len()).filter(|&l| open(l)).filter_map(|l| self.lane_ends(def, l)).collect();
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
            return None;
        }
        // Walk back from `to` to `from`, then reverse.
        let mut path = vec![to];
        let mut at = to;
        while prev[at] != from && prev[at] != usize::MAX {
            at = prev[at];
            path.push(at);
        }
        Some(path.iter().rev().map(|&s| self.systems[s].pos).collect())
    }

    /// Reveals hidden systems inside the player's sensor range.
    fn reveal(&mut self, def: &StrategyDef) {
        for s in 0..self.systems.len() {
            // (A secret one is found by no sensor.)
            let secret = |c: &Self| def.map.systems.iter().any(|d| d.secret && d.id == c.systems[s].id);
            if self.systems[s].hidden && !secret(self) {
                let pos = self.systems[s].pos;
                if self.sees(def, pos) {
                    self.systems[s].hidden = false;
                    let t = format!("Sensors have found {}", self.systems[s].name);
                    self.log(t);
                }
            }
        }
    }

    /// Whether system `s` is where the campaign plays now: within `times` the map's `frontier`
    /// of a base (everywhere, on a map without one or for a player without a base). A star that
    /// no lane leads to is not part of the game's ordinary business.
    fn on_frontier(&self, def: &StrategyDef, s: usize, times: f32) -> bool {
        if self.off_the_lanes(def, s) {
            return false;
        }
        let far = def.map.frontier * times;
        let at = self.systems[s].pos;
        far <= 0.0 || self.bases.is_empty() || (0..self.bases.len()).any(|b| distance(self.base_pos(b), at) <= far)
    }

    /// A point well outside the map's systems, in a random direction.
    fn outer_point(&mut self) -> [f32; 2] {
        let (min, max) = self.systems.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), s| {
            ([lo[0].min(s.pos[0]), lo[1].min(s.pos[1])], [hi[0].max(s.pos[0]), hi[1].max(s.pos[1])])
        });
        let centre = [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5];
        let reach = distance(min, max).max(1000.0) * 0.6;
        let a = self.roll() * std::f32::consts::TAU;
        [centre[0] + a.cos() * reach, centre[1] + a.sin() * reach]
    }

    /// Puts a contact of raid `r` on the map.
    pub(crate) fn launch(&mut self, def: &StrategyDef, r: usize) {
        let raid = &def.raids[r];
        if !self.has_a_target(def, raid) {
            return;
        }
        let fixed = self.raid_goal(def, raid);
        // Something that stays in one place (`stays:`) is at a system without a base of
        // the player's, if there is one the player can see.
        let away: Vec<usize> = (0..self.systems.len())
            .filter(|&s| raid.stays.is_some() && !self.systems[s].hidden && !self.bases.iter().any(|b| b.system == s))
            .filter(|&s| self.on_frontier(def, s, 1.0))
            .collect();
        // One that jams looks for a system from which it reaches a base, if there is one.
        let near: Vec<usize> = away
            .iter()
            .copied()
            .filter(|&s| {
                let pos = self.systems[s].pos;
                raid.jams.is_some_and(|j| (0..self.bases.len()).any(|b| distance(pos, self.base_pos(b)) <= j.radius))
            })
            .collect();
        // On a wide map no system may be that near: then it takes station in open space, half
        // way to its radius or more from one of the bases.
        let bases: Vec<usize> = (0..self.bases.len()).filter(|&b| self.bases[b].ship.is_none()).collect();
        let station = match raid.jams.filter(|_| raid.stays.is_some() && near.is_empty() && !bases.is_empty()) {
            Some(j) => {
                let b = bases[((self.roll() * bases.len() as f32) as usize).min(bases.len() - 1)];
                let (at, r) = (self.base_pos(b), j.radius * (0.5 + 0.45 * self.roll()));
                // (By lane on a map with lanes: there it can be got at.)
                let spots = self.lane_points(def, at, r);
                // (One roll either way, so that a map without lanes keeps its run of the dice.)
                let roll = self.roll();
                let a = roll * std::f32::consts::TAU;
                let k = ((roll * spots.len() as f32) as usize).min(spots.len().saturating_sub(1));
                Some(spots.get(k).copied().unwrap_or([at[0] + a.cos() * r, at[1] + a.sin() * r]))
            }
            None => None,
        };
        let away = if near.is_empty() { away } else { near };
        let (target_base, dest) = match raid.target {
            _ if fixed.is_some() => (None, self.systems[fixed.unwrap_or(0)].pos),
            _ if station.is_some() => (None, station.unwrap_or_default()),
            _ if !away.is_empty() => {
                let k = ((self.roll() * away.len() as f32) as usize).min(away.len() - 1);
                (None, self.systems[away[k]].pos)
            }
            RaidTarget::Base => {
                // Any base, and any ship that lies in a system in commission.
                let at: Vec<usize> = (0..self.bases.len()).filter(|&b| self.can_be_raided(def, b)).collect();
                let k = ((self.roll() * at.len() as f32) as usize).min(at.len().saturating_sub(1));
                let Some(&b) = at.get(k) else { return };
                (Some(b), self.base_pos(b))
            }
            RaidTarget::System => {
                let near: Vec<usize> = (0..self.systems.len()).filter(|&s| self.on_frontier(def, s, 1.0)).collect();
                // (`None` only on a map without systems.)
                let k = ((self.roll() * near.len() as f32) as usize).min(near.len().saturating_sub(1));
                let Some(&s) = near.get(k) else { return };
                (None, self.systems[s].pos)
            }
        };
        let pos = self.outer_point();
        let id = self.next_contact;
        self.next_contact += 1;
        // On a lane map, raiders come in along the lanes from the free system farthest
        // from their target, or from where they are at home (`from`, `jumps`).
        let start = match def.map.travel {
            Travel::Lanes => self.raid_start(def, raid, self.nearest_system(dest)),
            Travel::Free => None,
        };
        let (pos, route) = match def.map.travel {
            Travel::Lanes => {
                let to = self.nearest_system(dest);
                let entry = (0..self.systems.len())
                    .filter(|s| {
                        !self.bases.iter().any(|b| b.system == *s) && *s != to && self.on_frontier(def, *s, 2.0)
                    })
                    .filter(|&s| self.rival_reaches(def, s, to))
                    .max_by(|a, b| {
                        distance(self.systems[*a].pos, dest).total_cmp(&distance(self.systems[*b].pos, dest))
                    });
                match start.filter(|&s| s != to && self.rival_reaches(def, s, to)).or(entry) {
                    Some(e) => (self.systems[e].pos, self.rival_course(def, self.systems[e].pos, dest)),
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
            detected: raid.known,
            route,
            plan: None,
            piece: None,
            leaves_at,
        });
        self.raid_set_out(def, r);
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

    /// The words for raiders that have engaged a place by themselves; `None` when contact
    /// `id` is doing no such thing.
    pub fn attack_text(&self, def: &StrategyDef, id: u32) -> Option<String> {
        let c = self.contacts.iter().find(|c| c.id == id).filter(|_| self.fighting(id))?;
        let w = &def.words;
        let (text, place) = match (self.aliens.strikes.iter().find(|s| s.contact == id), c.target_base) {
            (Some(s), _) if s.platform.is_some() => (&w.attack_platform, &self.systems[s.system].name),
            (Some(s), _) => (&w.attack_outpost, &self.systems[s.system].name),
            (None, Some(b)) => (&w.attack_base, &self.bases[b].name),
            _ => return None,
        };
        Some(format!("{}{}", w.attack_text, text.replace("{place}", place).replace("%s", place)))
    }

    /// What is told of the place contact `id` fights over once it is hit as badly as `state`
    /// (`auto_resolve.status`).
    pub(crate) fn station_told(&self, def: &StrategyDef, id: u32, state: usize) -> Option<String> {
        let texts = &def.auto_resolve.as_ref()?.status;
        let c = self.contacts.iter().find(|c| c.id == id)?;
        let (kind, place) = match (self.aliens.strikes.iter().find(|s| s.contact == id), c.target_base) {
            (Some(s), _) => (1 + usize::from(s.platform.is_some()), &self.systems[s.system].name),
            (None, Some(b)) => (0, &self.bases[b].name),
            _ => return None,
        };
        let text = texts[kind].get(state.checked_sub(1)?)?;
        Some(text.replace("{place}", place).replace("%s", place))
    }

    /// A contact reached its target unopposed: the mission's `lose` outcomes apply.
    fn unopposed(&mut self, def: &StrategyDef, contact: u32, events: &mut Vec<Event>) {
        // A raid after a freighter catches it instead of striking (RQ-S-23).
        if aliens::hunt_arrived(self, def, contact, events) || aliens::quiet_arrival(self, def, contact) {
            return;
        }
        // Raiders stay with what they are after (`threats`).
        if self.prey_of(contact).is_some() {
            return;
        }
        let Some(k) = self.contacts.iter().position(|c| c.id == contact) else { return };
        let c = self.contacts.remove(k);
        // A plan's shipment that gets through builds the plan rather than striking.
        if c.plan.is_some() {
            self.shipment_arrived(def, &c, events);
            return;
        }
        // The place defends itself (`auto_resolve.undefended`): a battle against its station.
        let strikes = def.raids[c.raid].strikes;
        if strikes && def.auto_resolve.as_ref().is_some_and(|a| a.undefended) {
            let (id, rules) = (c.id, self.battle_rules.0.clone());
            self.contacts.push(c.clone());
            if self.fighting(id) {
                return;
            }
            if rules.is_some_and(|r| self.start_offscreen(def, &r, id).is_ok()) {
                // The place calls for help: the player may still send someone.
                if let Some(x) = self.contacts.iter_mut().find(|x| x.id == id) {
                    x.detected = true;
                }
                events.push(Event::Sighted { contact: id });
                let text = self.attack_text(def, id).unwrap_or_default().replace('~', " ");
                self.notice(text, NoticeKind::Contact, events);
                return;
            }
            self.contacts.pop();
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
        self.log_as(MessageKind::Raid, text.clone());
        events.push(Event::Notice(text, NoticeKind::Other));
        // Losing a base's module: the raid damaged it (the newest finished module) —
        // unless the base's `defence` turns it away: each point of its modules' defence
        // drives off `economy.defence_point` of raids on its own (15 %: 1 - 0.85^points in all).
        let defended = c.target_base.is_some_and(|b| {
            let points = self.effect(def, b, "defence");
            let d = 1.0 - (1.0 - def.defence_point).powf(points.max(0.0));
            d > 0.0 && self.roll() < d
        });
        if defended {
            let t = format!("{place}'s defences drove the raid off");
            self.log_as(MessageKind::Raid, t.clone());
            events.push(Event::Notice(t, NoticeKind::Other));
            return;
        }
        if let Some(b) = c.target_base.filter(|&b| self.bases[b].ship.is_some()) {
            self.strike_ship(def, b, events);
        } else if let Some(b) = c.target_base {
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

    /// Whether a recovered item opens topic `t` before its time (`opened_by_item`).
    fn short_cut(&self, def: &StrategyDef, t: usize) -> bool {
        let topic = &def.research[t];
        let stocked = |item: &String| def.item(item).is_some_and(|i| self.stock_of(i) > 0);
        topic.opened_by_item.iter().any(stocked) && self.flags.contains(&format!("artefact.{}", topic.id))
    }

    /// A topic is finished, however that came about: it is known, no base works on it any
    /// more, and the story's `on_research` events are due.
    pub(crate) fn learn(&mut self, topic: usize) {
        if self.known[topic] {
            return;
        }
        self.known[topic] = true;
        self.story.research_pending = true;
        self.put_down(topic);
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

    /// A captured container of a plan's convoy opens the topic of the piece it carried.
    fn take_piece(&mut self, def: &StrategyDef, contact: u32, actions: &[String]) {
        let Some((p, s)) = self.contacts.iter().find(|c| c.id == contact).and_then(|c| c.piece) else { return };
        let plan = &def.story.plans[p];
        let (Some(class), Some(topic)) = (&plan.container, &plan.stages[s].topic) else { return };
        if actions.iter().any(|a| *a == format!("captured({class})")) {
            self.find_topic(def, topic);
        }
    }

    /// Opens a hidden topic for research (its `discovered.<topic>` flag) and says so.
    pub(super) fn find_topic(&mut self, def: &StrategyDef, topic: &str) {
        let flag = format!("discovered.{topic}");
        let Some(t) = def.topic(topic).filter(|_| !self.flags.contains(&flag)) else { return };
        self.flags.push(flag);
        let text = format!("New research possible: {}", def.research[t].name);
        self.log(text.clone());
        self.notices.push(text);
    }

    /// Puts a recovered artefact into base `base`'s stores and opens the topics that
    /// need it (their `artefact.<topic>` flag).
    pub fn recover_artefact(&mut self, def: &StrategyDef, base: usize, item: usize) {
        self.recover_many(def, base, item, 1);
    }

    /// [`Campaign::recover_artefact`] with `n` of them.
    /// Returns how many of them there was a place for (see [`Campaign::take_in`]).
    fn recover_many(&mut self, def: &StrategyDef, base: usize, item: usize, n: u32) -> u32 {
        if base >= self.bases.len() {
            return 0;
        }
        let n = self.take_in(def, base, item, n);
        if n == 0 {
            return 0;
        }
        self.add_stock(base, item, n as _);
        // `salvaged(<item>)` holds from now on, even when the last one is sold.
        if !self.salvaged.contains(&def.items[item].id) {
            self.salvaged.push(def.items[item].id.clone());
        }
        for t in def.research.iter().filter(|t| {
            let id = &def.items[item].id;
            t.requires_item.contains(id) || t.opened_by_item.contains(id)
        }) {
            let flag = format!("artefact.{}", t.id);
            if !self.flags.contains(&flag) {
                self.flags.push(flag);
            }
        }
        let times = if n > 1 { format!(" x{n}") } else { String::new() };
        self.log(format!("Recovered: {}{times}", def.items[item].name));
        n
    }

    /// `recover(<item>, <n>)`: so many of an item come home to base `base`.
    pub(super) fn recover_named(&mut self, def: &StrategyDef, base: usize, args: &str) {
        let (id, n) = args.split_once(',').unwrap_or((args, "1"));
        let Some(item) = def.item(id.trim()) else { return };
        self.recover_many(def, base, item, n.trim().parse::<f32>().unwrap_or(1.0).max(0.0) as u32);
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
            // (A craft on a sales form is never delivered.)
            Product::Craft(_) => {}
            Product::Hull(h) => {
                for _ in 0..count {
                    self.add_craft(def, h, base);
                }
                let t = format!("{}: {} x {} ready", self.bases[base].name, count, def.hulls[h].name.clone());
                self.log(t);
            }
        }
    }

    // --- Battles --------------------------------------------------------------------

    /// The craft that reached a contact (the first is the player's), with their pilots.
    pub fn battle_party(&self, def: &StrategyDef, contact: u32) -> Vec<usize> {
        let mut party = self.sent_to(contact);
        party.retain(|&k| !self.is_transport(def, k));
        // The leader first (`false` sorts before `true`); the others keep their order.
        party.sort_by_key(|&k| !self.craft[k].leads);
        party
    }

    /// Every craft flying to `contact`, transports too.
    pub(super) fn sent_to(&self, contact: u32) -> Vec<usize> {
        (0..self.craft.len()).filter(|&k| matches!(self.craft[k].away, Some((id, _)) if id == contact)).collect()
    }

    /// Applies a battle's debrief: the outcome's campaign actions, the pilots' results,
    /// and the contact's fate. `result` is the debrief result (`win`, `lose`, `draw`,
    /// `retreat`, `killed`); `actions` the outcome's campaign actions as written
    /// (`score(x)`, `money(n)`, `salvage`, `set_flag(x)`, `lose(class)`, …).
    pub fn battle_result(&mut self, def: &StrategyDef, contact: u32, result: &str, actions: &[String], kills: u32) {
        // A `one_of(…)` becomes what its lot falls on, so that everything below sees plain
        // actions. Without one, nothing is drawn and the campaign's lots are not disturbed.
        let drawn: Vec<String>;
        let actions = if actions.iter().any(|a| crate::script::action::one_of_arg(a).is_some()) {
            drawn = actions
                .iter()
                .flat_map(|a| match crate::script::action::one_of_arg(a) {
                    Some(arg) => self.drawn(arg),
                    None => vec![a.clone()],
                })
                .collect();
            drawn.as_slice()
        } else {
            actions
        };
        // An attack on one of the rival's places: won, the place is gone.
        aliens::assault_result(self, def, contact, result);
        // A transport that went along and did not come back.
        self.lose_transports(def, contact, actions);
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
                    || def.story.plans.iter().any(|p| p.container.as_deref() == Some(class))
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
        let party = self.battle_party(def, contact);
        let fastest = self.fastest(def, &party);
        let sieged = self.besieging(contact);
        let raid_name =
            self.contacts.iter().find(|c| c.id == contact).map(|c| def.raids[c.raid].name.clone()).unwrap_or_default();
        // `salvaged(x)` names raids by id.
        let raid_id =
            self.contacts.iter().find(|c| c.id == contact).map(|c| def.raids[c.raid].id.clone()).unwrap_or_default();
        // `capture`: the prizes the player brought home (`captured(<class>)`, added by the
        // battle) become salvage — research that needs them can start.
        // Or in every battle, with `captures: {always: yes}`.
        let always = def.captures.as_ref().is_some_and(|c| c.always);
        let keep_prizes = always || actions.iter().any(|a| a.trim() == "capture");
        let taken = std::mem::take(&mut self.captures);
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
        let mut recovered = Vec::new();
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
            rolls.extend(fleets::bodies(self, def, actions, &mut recovered));
            for (item, table) in rolls {
                let chance = def.goodies.iter().find(|g| g.id == table).map_or(0.0, |g| g.chance(self.difficulty));
                if let Some(i) = def.items.iter().position(|x| x.id == item) {
                    if next_random(&mut self.rng) < chance {
                        recovered.push(i);
                    }
                }
            }
            // Put away kind by kind, so that five wrecks are one line in the log. A topic that
            // was waiting for such a find (`requires: salvaged(<item>)`) is announced.
            let before = if recovered.is_empty() { Vec::new() } else { self.researchable(def) };
            let mut kinds = recovered.clone();
            kinds.sort_unstable();
            for same in kinds.chunk_by(|a, b| a == b) {
                self.recover_many(def, home, same[0], same.len() as u32);
            }
            if !recovered.is_empty() {
                for t in self.researchable(def) {
                    let r = &def.research[t];
                    // (Topics gated by the item itself are only logged, as in the original.)
                    let gated = !r.requires_item.is_empty() || !r.opened_by_item.is_empty();
                    if !gated && !before.contains(&t) {
                        let text = format!("New research possible: {}", r.name);
                        self.log(text.clone());
                        self.notices.push(text);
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
        // What a captured craft carried comes home with it (`capture_fits`), whatever else the
        // battle decided.
        if keep_prizes {
            let home = party.first().map(|&k| self.craft[k].base).unwrap_or(0);
            let of = |a: &String| a.strip_prefix("captured(").and_then(|r| r.strip_suffix(')')).map(str::to_string);
            for class in actions.iter().filter_map(of) {
                let fits = def.capture_fits.iter().filter(|(c, _)| *c == class).flat_map(|(_, fit)| fit);
                for (item, table) in fits {
                    let chance = def.goodies.iter().find(|g| &g.id == table).map_or(0.0, |g| g.chance(self.difficulty));
                    if let Some(i) = def.item(item).filter(|_| next_random(&mut self.rng) < chance) {
                        self.recover_artefact(def, home, i);
                        recovered.push(i);
                    }
                }
            }
            self.strip_captures(def, home, &taken, &mut recovered);
        }
        self.battle_events(def, &tokens);
        self.take_piece(def, contact, actions);
        // The battle's worth: the debriefing's table, whose sum is the score (`debrief:`).
        let tally = debrief::tally(def, result == "win", actions, &recovered);
        self.credit_score(tally.score as f64, battle_system);
        self.tally = Some(tally);
        for a in actions {
            let (name, arg) = match a.split_once('(') {
                Some((n, rest)) => (n.trim(), rest.trim_end_matches(')').trim()),
                None => (a.trim(), ""),
            };
            match name {
                "score" => {} // counted by the tally above
                "money" => self.money += arg.trim_start_matches('+').parse::<f64>().unwrap_or(0.0),
                "wreck" => self.wreck_sites(def, arg),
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
                    // (Nothing to tell where the salvage is goods, not money.)
                    if def.salvage_per_kill() > 0.0 {
                        self.log(format!("Salvage recovered: {value:.0}"));
                    }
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
                            .rposition(|f| f.ftype == t && f.site.is_none() && Some(f.system) == at_system)
                            .or_else(|| {
                                self.logistics.facilities.iter().rposition(|f| f.ftype == t && f.site.is_none())
                            })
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
                // What a mission hands over. The log's new lines are told on the screen too.
                "research" | "page" | "craft" | "deliver" => {
                    let before = self.messages.len();
                    let home = party.first().map_or(0, |&k| self.craft[k].base);
                    let learnt = def.topic(arg).filter(|&t| name == "research" && !self.known[t]);
                    if name == "craft" {
                        self.give_craft(def, home, arg);
                    } else if let Ok(action) = crate::script::action::parse(a, crate::script::action::EVENT_ACTIONS) {
                        self.apply_actions(def, &[action], &mut Vec::new());
                    }
                    if let Some(t) = learnt {
                        self.log(format!("Research complete: {}", def.research[t].name));
                    }
                    let told: Vec<String> = self.messages[before..].iter().map(|m| m.text.clone()).collect();
                    self.notices.extend(told);
                }
                // What a mission learnt: the same actions as an event's (`campaign::intel`).
                "recover" => {
                    let home = party.first().map_or(0, |&k| self.craft[k].base);
                    self.recover_named(def, home, arg);
                }
                "intel" | "advance" | "discover" | "reveal" | "track" | "finish_research" => {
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
        // The pilots' record, if `pilots_flew` has not written it; a killed leader may survive
        // injured.
        self.field_held = result == "win";
        // (With `promotion` only `pilots_flew` writes it.)
        let by_record = def.pilots.as_ref().is_some_and(|r| r.promotion.is_some());
        let noted = std::mem::take(&mut self.flight_noted) || by_record;
        for (n, &k) in party.iter().enumerate() {
            if let Some(p) = self.pilots.iter().position(|p| p.craft == Some(k)) {
                if !noted {
                    // Settled without a battle: nobody saw who shot what down, so they share it.
                    self.pilots[p].flew(shared(kills, party.len(), n));
                }
                if n == 0 && result == "killed" {
                    self.shot_down(def, p);
                }
            }
        }
        if result == "killed" {
            if let Some(&k) = party.first() {
                self.lose_craft(k);
            }
        }
        // Everyone else flies home, on a lane map by the lanes. (Whether they need any is asked of
        // the whole squadron, before the first of them has turned.)
        let sent = self.sent_to(contact);
        let straight = self.flies_straight(def, &sent);
        for &k in &sent {
            let pos = self.craft[k].away.map(|(_, p)| p).unwrap_or([0.0, 0.0]);
            self.craft[k].route = self.way_to_meet(def, straight, pos, self.base_pos(self.craft[k].base));
            self.craft[k].away = Some((u32::MAX, pos));
        }
        self.story.battle_pending = true;
        self.count_mission(result == "win");
        if result == "win" {
            self.battle_won();
        }
        if matches!(result, "win" | "draw") {
            self.hangar_battle(contact);
            self.freed_station(def, contact, result == "win");
        }
        self.relieve(def, contact, result);
        self.fly_on(def, contact, result, fastest);
        self.corps_hear_of_battle(def, result);
        // Two visitors at one place were one battle.
        self.after_ambush(def, contact, &sent, result == "win");
        // The rival's own squadrons go home with those they have left.
        let homeward = fleets::after_battle(self, contact, result, actions);
        let company = self.visitor_with(contact).filter(|_| result == "win" && !sieged);
        // (What becomes of a ship adrift, `hulk_result` says.)
        if matches!(result, "win" | "draw") && !homeward && self.hulk(contact).is_none() {
            self.contacts.retain(|c| c.id != contact && Some(c.id) != company);
        }
        let how = match result {
            "win" => "won",
            "lose" => "lost",
            "killed" => "your craft was destroyed",
            "draw" => "no winner",
            "retreat" => "broken off",
            other => other,
        };
        // (A mission of the story is against no raid.)
        self.log(match raid_name.is_empty() {
            true => format!("Battle: {how}"),
            false => format!("Battle with {raid_name}: {how}"),
        });
        self.rescue_result(def, contact, result);
        // Last, because it may take a base and its craft out of the lists.
        if result == "lose" {
            self.place_falls(def, contact, kills);
        }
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
        let party = self.battle_party(def, contact);
        // With `escalation:` the enemies come in what they would fly by now; without it nothing is
        // drawn here, and the campaign's dice stay as they were.
        let own = party.first().map(|&k| def.hulls[self.craft[k].hull].id.as_str());
        let stances = match &def.story.relations {
            Some(r) if r.dynamic => {
                self.story.standing.iter().map(|(f, _)| (f.clone(), self.is_enemy(def, f))).collect()
            }
            _ => Vec::new(),
        };
        let mut fits = self.fit_context(def, rules, own.or(def.hulls.first().map(|h| h.id.as_str())), stances);
        fits.lot = self.hours.to_bits() ^ contact as u64;
        let escalated;
        let mission = if fits.ratings.is_empty() {
            mission
        } else {
            escalated = crate::content::escalation::escalate(rules, &mission.settled(fits.lot), &fits);
            &escalated
        };
        // A raid that has met the freighter it hunted fights the freighter itself.
        let freighter = self
            .aliens
            .hunts
            .iter()
            .any(|h| h.contact == contact && h.met)
            .then(|| def.alien_bases.as_ref().and_then(|a| a.freighter_class.clone()))
            .flatten()
            .filter(|_| party.is_empty());
        // Where it is fought decides whether a station takes part (with `undefended`, only at
        // the place itself; else wherever a raid on a base is met).
        let there = !ar.undefended || distance(c.pos, c.dest) <= 100.0;
        let strike = self.aliens.strikes.iter().find(|s| s.contact == contact).cloned().filter(|_| there);
        let station = match (c.target_base.filter(|_| there), &strike) {
            (Some(b), _) => {
                let mut rng = self.rng;
                let st = autoresolve::Offscreen::station_of(def, self, b, &mut || next_random(&mut rng));
                self.rng = rng;
                st
            }
            (None, Some(s)) => self.place_station(def, rules, s),
            _ => None,
        };
        if party.is_empty() && freighter.is_none() && !(ar.undefended && station.is_some()) {
            return Err("no craft can engage".into());
        }
        let mine = match &freighter {
            Some(f) => rules.ship_id(f).map(|id| rules.ship(id).faction),
            // (Nobody there: the player's own faction, as their first hull has it.)
            None if party.is_empty() => {
                def.hulls.first().and_then(|h| rules.ship_id(&h.id)).map(|id| rules.ship(id).faction)
            }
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
            // (The place itself fights as the station.)
            if side == 0 && ar.undefended && rules.ship(first).kind == crate::content::rules::ShipKind::Station {
                continue;
            }
            let mut n = role.count.0
                + ((self.roll() * (role.count.1.saturating_sub(role.count.0) + 1) as f32) as u32)
                    .min(role.count.1.saturating_sub(role.count.0));
            // (Where its very ships are known they are added below, and nobody else.)
            if side == 1 && sized.as_ref().is_some_and(|s| !s.classes.is_empty()) {
                continue;
            }
            if let (Some(sz), 1, false) = (&sized, side, sized_used) {
                n = sz.ships;
                sized_used = true;
            }
            for k in 0..n as usize {
                let any = ((self.roll() * role.classes.len() as f32) as usize).min(role.classes.len() - 1);
                // (A settled role lists its members one by one.)
                let class = role.classes[if role.settled && k < role.classes.len() { k } else { any }].clone();
                // What it carries by now, if its faction has a rating.
                let fit = rules.ship_id(&class).and_then(|id| {
                    let rating = fits.rating(&rules.faction(faction).id)?;
                    let name = format!("{}.{}", role.name, k + 1);
                    let c = crate::content::escalation::fitted(rules, id, &fits, rating, &name);
                    Some(Loadout::of(rules, &c))
                });
                let p = self.make_pilot(def);
                people.push(stats_of(&p));
                plan.push((side, None, class, fit.unwrap_or_default(), None, Some(people.len() - 1)));
            }
        }
        for e in sized.iter().flat_map(|s| s.classes.iter().chain(&s.escort).cloned()) {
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
        if let Some(rules) = def.craft_damage.filter(|_| k < self.craft.len()) {
            self.craft[k].condition = rules.after_battle(v);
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
        // (What it did to the station stays too. The notices go with those of the battle.)
        let mut events = Vec::new();
        self.station_damage(def, &out, &mut events);
        self.notices.extend(events.into_iter().filter_map(|e| match e {
            Event::Notice(t, _) => Some(t),
            _ => None,
        }));
        self.offscreen_rounds(def, &o);
        self.apply_craft_states(def, &out.craft);
        true
    }

    /// The missiles the craft of an off-screen battle have left (each fires its first rack).
    fn offscreen_rounds(&mut self, def: &StrategyDef, o: &autoresolve::Offscreen) {
        for u in o.units.iter().filter(|u| u.alive) {
            let Some(k) = u.craft.filter(|k| *k < self.craft.len()) else { continue };
            if let Some((id, _)) = self.loadout(def, k).missiles.first().cloned() {
                self.rounds_left(def, k, &[(id, u.rounds)]);
            }
        }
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
                Some(v) if def.craft_damage.is_some() => self.set_condition(def, k, v),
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
            self.lose_craft(k);
        }
    }

    /// What an off-screen battle did to the base it was fought over: wrecked modules, hull.
    fn station_damage(&mut self, def: &StrategyDef, out: &autoresolve::Outcome, events: &mut Vec<Event>) {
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
    }

    /// A finished off-screen battle: wrecked station modules, the craft, then the
    /// mission's outcome through [`Campaign::battle_result`].
    fn offscreen_result(&mut self, def: &StrategyDef, out: autoresolve::Outcome, events: &mut Vec<Event>) {
        self.station_damage(def, &out, events);
        // Nobody saw who shot what down: those who came back share it.
        let back: Vec<usize> = out.craft.iter().filter(|(_, s)| s.is_some()).map(|(k, _)| *k).collect();
        let share = |k: usize| shared(out.kills, back.len(), k);
        let mut flown: Vec<(usize, u32, f32)> =
            back.iter().enumerate().map(|(k, c)| (*c, share(k), share(k) as f32)).collect();
        // (Without `promotion` a pilot shot down has flown the mission too.)
        if def.pilots.as_ref().is_some_and(|r| r.promotion.is_none()) {
            flown.extend(out.craft.iter().filter(|(_, s)| s.is_none()).map(|(k, _)| (*k, 0, 0.0)));
        }
        self.pilots_flew(def, &flown);
        self.apply_craft_states(def, &out.craft);
        // Craft that came through fly home (battle_result sends the party home).
        let result = if out.station_lost { "lose" } else { out.result.as_str() };
        let hulls: Vec<Option<f32>> = out.craft.iter().map(|(_, s)| s.map(|s| s[0])).collect();
        if let Some(ended) = escalation::ended(result, &hulls) {
            let foes = self.contact(out.contact).map(|c| def.raids[c.raid].faction.clone());
            self.battle_told(def, foes.as_slice(), ended);
        }
        self.met_contact(def, out.contact);
        self.battle_result(def, out.contact, result, &out.actions, out.kills);
        let t = format!("Auto-resolved battle: {}", result.to_uppercase());
        self.log(t.clone());
        events.push(Event::Notice(t, NoticeKind::Other));
    }

    /// A battle's record goes to those who flew it: for each craft, how many its pilot shot down
    /// and what those were worth. With `pilots.promotion` give it only those who came back. Call
    /// it before the battle's result, while the pilots still sit in their craft.
    pub fn pilots_flew(&mut self, def: &StrategyDef, flown: &[(usize, u32, f32)]) {
        self.flight_noted = true;
        let Some(rules) = def.pilots.as_ref() else { return };
        let Some(rise) = rules.promotion.as_ref() else {
            for &(craft, kills, _) in flown {
                if let Some(p) = self.pilots.iter_mut().find(|p| p.craft == Some(craft)) {
                    p.flew(kills);
                }
            }
            return;
        };
        for &(craft, kills, points) in flown {
            let Some(i) = self.pilots.iter().position(|p| p.craft == Some(craft)) else { continue };
            if self.pilots[i].state == PilotState::Dead {
                continue;
            }
            let more = (rise.health[0] + (rise.health[1] - rise.health[0]) * self.roll()).round();
            let new = Self::rank(def, &self.pilots[i]) + 1;
            let p = &mut self.pilots[i];
            p.missions += 1;
            p.kills += kills;
            p.points += points;
            let Some((title, need)) = rules.ranks.get(new) else { continue };
            if p.points / p.missions as f32 + p.missions as f32 <= *need {
                continue;
            }
            // (The rank is read from `experience`: the figure of the rank reached.)
            p.experience = *need;
            let index = |name: &str| rules.stats.iter().position(|(n, _)| n == name);
            for (stat, add, times) in &rise.stats {
                let Some(k) = index(stat) else { continue };
                let gain = add.get(new).copied().unwrap_or(0.0);
                let scale = times.as_deref().and_then(index).map_or(1.0, |t| p.stats[t] / 100.0);
                p.stats[k] = (p.stats[k] + (gain * scale).trunc()).min(rules.ceiling(k));
            }
            if p.max_health > 0.0 {
                p.max_health += more;
                p.health += more;
            }
            let text = format!("{} is promoted: {title}", p.name);
            self.log(text);
        }
    }

    /// Pilot `p`'s craft was destroyed under them: they eject, injured, or die.
    fn shot_down(&mut self, def: &StrategyDef, p: usize) {
        if self.pilots[p].state == PilotState::Dead {
            return;
        }
        if def.pilots.as_ref().is_some_and(|r| r.rescue) {
            let back = self.field_held;
            let pilot = &mut self.pilots[p];
            pilot.craft = None;
            if !back {
                pilot.state = PilotState::Dead;
            }
            let t = format!("{} {}", pilot.name, if back { "was picked up" } else { "is missing" });
            self.log(t);
            return;
        }
        let survive = def.pilots.as_ref().map_or(0.6, |p| p.survive);
        let heal = def.pilots.as_ref().map_or(14.0, |p| p.heal_days) as f64 * 24.0;
        let lives = self.roll() < survive;
        self.pilots[p].state = if lives { PilotState::Injured(self.hours + heal) } else { PilotState::Dead };
        self.pilots[p].craft = None;
        self.log(format!("{} {}", self.pilots[p].name, if lives { "ejected, injured" } else { "was killed" }));
    }

    /// What a flown battle did to the squadron's other craft. Call it before [`Campaign::battle_result`],
    /// while the craft are still where the battle found them.
    pub fn squadron_result(&mut self, def: &StrategyDef, mates: &[MateResult]) {
        let mut mates: Vec<_> = mates.iter().filter(|m| m.0 < self.craft.len()).copied().collect();
        // The highest index first: a lost craft moves the ones after it down.
        mates.sort_by_key(|m| std::cmp::Reverse(m.0));
        for (k, condition, health) in mates {
            if let Some(h) = health {
                self.pilot_back(def, k, h);
            }
            match condition {
                Some(v) => self.set_condition(def, k, v),
                None => {
                    let name = self.craft[k].name.clone();
                    self.log(format!("{name} was lost"));
                    if let Some(p) = self.pilots.iter().position(|p| p.craft == Some(k)) {
                        if !self.flight_noted && def.pilots.as_ref().is_none_or(|r| r.promotion.is_none()) {
                            self.pilots[p].missions += 1;
                        }
                        self.shot_down(def, p);
                    }
                    self.lose_craft(k);
                }
            }
        }
    }

    /// Craft `k` is destroyed, and what it carried with it.
    fn lose_craft(&mut self, k: usize) {
        for (_, i) in &self.craft[k].fit {
            *self.lost_items.entry(*i).or_default() += 1;
        }
        self.remove_craft(k);
    }

    fn remove_craft(&mut self, k: usize) {
        self.craft.remove(k);
        self.removed_craft.push(k);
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
            self.stow(def, k, item);
        }
        let mut fitted = Vec::new();
        for (slot, count) in def.hulls[self.craft[k].hull].slots.clone() {
            for _ in 0..count {
                // The best item of this slot's kind with enough in store.
                let best = self.bases[base]
                    .stock
                    .iter()
                    .filter(|(i, n)| {
                        def.items[*i].kind == slot && *n >= def.items[*i].rounds && self.understood(def, *i)
                    })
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
        let cr = &self.craft[k];
        l.wear.clone_from(&cr.wear);
        l.bare = cr.bare.iter().filter(|b| !cr.fit.iter().any(|(f, _)| f == *b)).cloned().collect();
        for (slot, i) in self.equipped(def, k) {
            let it = &def.items[i];
            if slot == "engine" {
                l.speed = l.speed.max(it.speed);
                l.free_jump |= it.off_lanes;
            }
            match slot {
                "beam" => l.beams.push(it.id.clone()),
                "missile" => match l.missiles.iter_mut().find(|(id, _)| *id == it.id) {
                    Some((_, n)) => *n += it.rounds,
                    None => l.missiles.push((it.id.clone(), it.rounds)),
                },
                // One shield per craft: the strongest fitted. Armour plates add up.
                "shield" if it.protection > 0.0 => l.shields = Some(l.shields.unwrap_or(0.0).max(it.protection)),
                "engine" if it.thrust > 0.0 => l.thrust = Some(l.thrust.unwrap_or(0.0).max(it.thrust)),
                "armor" if it.protection > 0.0 => l.armor = Some(l.armor.unwrap_or(0.0) + it.protection),
                _ => {}
            }
        }
        // What was fired and could not be replaced is missing from the racks.
        for (i, n) in &self.craft[k].short {
            if let Some((_, rounds)) = l.missiles.iter_mut().find(|(id, _)| *id == def.items[*i].id) {
                *rounds = rounds.saturating_sub(*n);
            }
        }
        l
    }

    /// Craft `k` comes out of a battle with these rounds left, by missile id
    /// (`craft_damage.rounds_spent`).
    pub fn rounds_left(&mut self, def: &StrategyDef, k: usize, left: &[(String, u32)]) {
        let Some(rules) = def.craft_damage.filter(|_| k < self.craft.len()) else { return };
        // (Loaded again at home for nothing, so there it is as if none had been fired.)
        let until_home = rules.rounds_until_home && self.craft[k].away.is_some();
        if !rules.rounds_spent && !until_home {
            return;
        }
        for (id, before) in self.loadout(def, k).missiles {
            let Some((_, now)) = left.iter().find(|(l, _)| *l == id) else { continue };
            let Some(i) = def.items.iter().position(|i| i.id == id) else { continue };
            // (Only what was taken from a store can be missing, not the class's own fit.)
            if before > *now && (until_home || self.craft[k].fit.iter().any(|(_, f)| *f == i)) {
                self.craft[k].add_short(i, before - now);
            }
        }
    }

    /// Craft `k` comes home without these parts: item ids of guns and launchers that were
    /// destroyed, one for each, and `shield` for its generator (`economy.parts_lost`). They leave
    /// their slots and have to be replaced in the hangar.
    pub fn parts_lost(&mut self, def: &StrategyDef, k: usize, lost: &[String]) {
        if !def.parts_lost || lost.is_empty() || k >= self.craft.len() {
            return;
        }
        // The basic issue counts as fitted now, so that one gun of a pair can go.
        let mut fit: Vec<(String, usize)> = self.equipped(def, k).map(|(kind, i)| (kind.to_string(), i)).collect();
        let mut gone = Vec::new();
        for id in lost {
            let hit = |(kind, i): &(String, usize)| def.items[*i].id == *id || kind == id;
            // (The class's own equipment is no item: the ground crew sees to it.)
            if let Some(n) = fit.iter().position(hit) {
                gone.push(fit.remove(n));
            }
        }
        if gone.is_empty() {
            return;
        }
        let craft = &mut self.craft[k];
        for (kind, i) in &gone {
            if !fit.iter().any(|(f, _)| f == kind) && !craft.bare.contains(kind) {
                craft.bare.push(kind.clone());
            }
            // What was missing from a rack that is gone is no longer missing.
            if !fit.iter().any(|(_, f)| f == i) {
                craft.short.retain(|(s, _)| s != i);
            }
        }
        craft.fit = fit;
        let names: Vec<&str> = gone.iter().map(|(_, i)| def.items[*i].name.as_str()).collect();
        let text = format!("{}: destroyed in battle, to be replaced in the hangar: {}", craft.name, names.join(", "));
        self.notices.push(text.clone());
        self.log(text);
    }

    /// Loads craft `k`'s racks from its base's store, one missile after another while there
    /// are any.
    pub(crate) fn reload(&mut self, def: &StrategyDef, k: usize) {
        if def.craft_damage.is_some_and(|c| c.rounds_until_home) {
            self.craft[k].short.clear();
            return;
        }
        let base = self.craft[k].base;
        for (i, n) in std::mem::take(&mut self.craft[k].short) {
            let have = self.bases[base].stock.iter().find(|(x, _)| *x == i).map_or(0, |(_, n)| *n);
            let got = have.min(n);
            if got > 0 {
                self.take_stock(base, i, got);
            }
            if got < n {
                self.craft[k].short.push((i, n - got));
                let t = format!(
                    "{}: {} is {} x {} short",
                    self.bases[base].name,
                    self.craft[k].name,
                    n - got,
                    def.items[i].name
                );
                self.log(t);
            }
        }
    }

    /// Takes one `item` off craft `k` into its base's store: of a missile rack, the rounds
    /// that are still in it.
    pub(crate) fn stow(&mut self, def: &StrategyDef, k: usize, item: usize) {
        let full = def.items[item].rounds.max(1);
        let craft = &mut self.craft[k];
        let missing = craft.short.iter_mut().find(|(i, _)| *i == item).map_or(0, |(_, n)| {
            let gone = (*n).min(full);
            *n -= gone;
            gone
        });
        craft.short.retain(|(_, n)| *n > 0);
        let base = craft.base;
        if full > missing {
            self.add_stock(base, item, full - missing);
        }
    }

    /// What craft `k` flies with, for a list: its weapons, then its other equipment. Each is
    /// an item and how many: of a missile its rounds, of anything else the pieces fitted.
    pub fn carried(&self, def: &StrategyDef, k: usize) -> [Vec<(usize, u32)>; 2] {
        let mut lists = [Vec::new(), Vec::new()];
        let mut all: Vec<(&str, usize)> = self.equipped(def, k).collect();
        // Beams, missiles, then the rest as fitted (the sort keeps the order of equals).
        let rank = |slot: &str| ["beam", "missile"].iter().position(|s| *s == slot).unwrap_or(2);
        all.sort_by_key(|(slot, _)| rank(slot));
        for (slot, i) in all {
            let n = if slot == "missile" { def.items[i].rounds } else { 1 };
            let list: &mut Vec<(usize, u32)> = &mut lists[usize::from(rank(slot) == 2)];
            match list.iter_mut().find(|(item, _)| *item == i) {
                Some((_, count)) => *count += n,
                None => list.push((i, n)),
            }
        }
        lists
    }

    /// The slot kind and item of everything craft `k` flies with.
    fn equipped<'a>(&'a self, def: &'a StrategyDef, k: usize) -> impl Iterator<Item = (&'a str, usize)> {
        let cr = &self.craft[k];
        // Where nothing of a kind is fitted, the basic issue flies: the class's own weapons
        // may be ones the campaign has yet to research.
        let basic =
            def.hulls[cr.hull].factory.iter().filter(move |(kind, _)| cr.nothing_of(kind)).flat_map(|(kind, ranks)| {
                let points = ranks.iter().filter(|r| **r > 0).count();
                def.basic_issue(kind).into_iter().flat_map(move |i| std::iter::repeat_n((kind.as_str(), i), points))
            });
        cr.fit.iter().map(|(kind, i)| (kind.as_str(), *i)).chain(basic)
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
        self.bases.iter_mut().for_each(|b| (b.studies, b.slots) = (Vec::new(), Vec::new()));
        self.log("Cheat: knowitall".into());
    }

    /// `quickbase`: every base and module under construction finished now.
    pub fn cheat_quickbase(&mut self) {
        let now = self.hours;
        for b in &mut self.bases {
            b.ready_at = b.ready_at.min(now);
            for m in &mut b.modules {
                m.ready_at = m.ready_at.min(now);
                m.upgrade = m.upgrade.map(|(to, at)| (to, at.min(now)));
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
                    && !self.craft[k].adrift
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

/// Plays a campaign automatically until just before its first arc takes step number `step`
/// (the first is 1), or until it is `max_days` old: the testbed's start-at-chapter. The chapter
/// is then the next thing to happen, within hours.
pub fn autoplay_to_chapter(def: &StrategyDef, mut c: Campaign, step: usize, max_days: f64) -> Campaign {
    while !def.story.arcs.is_empty() && c.hours < max_days * 24.0 {
        // A little at a time, on a copy: the one that has gone too far is thrown away.
        let next = autoplay_from(def, c.clone(), c.hours / 24.0 + 0.25);
        if next.story.arc_step[0] >= step {
            break;
        }
        c = next;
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
    let mut invited = 0;
    while c.hours < days * 24.0 {
        // A mission that waits is flown at once, with the same results as an offered one.
        if let Some(mission) = c.story.assignments.first().cloned() {
            battles += 1;
            let result = if battles % 3 == 0 { "lose" } else { "win" };
            c.mission_result(def, result, &[], 2);
            c.assignment_flown(&mission, result);
            c.offer_flown(def, &mission, result);
        }
        // Fewer craft than the fleet (counting hulls on order): buy the cheapest hull
        // available, one a day, and put a ready pilot in each craft (hiring one when
        // nobody is free).
        let coming = c.deliveries.iter().filter(|d| matches!(d.product, Product::Hull(_))).count();
        if c.craft.len() + coming < o.fleet && !c.bases.is_empty() {
            let mut hulls: Vec<usize> = (0..def.hulls.len()).filter(|&h| !def.hulls[h].transport).collect();
            hulls.sort_by(|&a, &b| def.hulls[a].cost.total_cmp(&def.hulls[b].cost));
            // The first the campaign can buy (`find` stops at the first order placed).
            let _ = hulls.into_iter().find(|&h| c.buy(def, 0, Product::Hull(h), 1).is_ok());
        }
        for k in 0..c.craft.len() {
            if c.is_transport(def, k) || c.pilots.iter().any(|p| p.craft == Some(k)) {
                continue;
            }
            let free = c.pilots.iter().position(|p| p.craft.is_none() && p.state == PilotState::Ready);
            let free = free.or_else(|| (!c.recruits.is_empty() && c.hire(def, 0).is_ok()).then(|| c.pilots.len() - 1));
            if let Some(p) = free {
                c.assign(p, Some(k));
            }
        }
        for b in 0..c.bases.len() {
            if c.bases[b].studies.is_empty() {
                // Event-opened topics first (the saucer examinations and the like): the
                // story waits on them.
                let open = c.researchable(def);
                let pick =
                    open.iter().copied().find(|&t| !def.research[t].unlock_on.is_empty()).or(open.first().copied());
                if let Some(t) = pick {
                    c.start_research(def, b, t).unwrap();
                }
            }
            // The places for one kind of topic only (prisoners to question).
            for s in 0..def.research_model.slots.len() {
                if c.bases[b].slot(s).is_none() {
                    let open = c.researchable(def);
                    if let Some(&t) = open.iter().find(|&&t| c.open_slot(def, t) == Some(s)) {
                        let _ = c.start_research(def, b, t);
                    }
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
        // (Not a raw material: nobody hoards ore.)
        let ore = |i: usize| def.logistics.as_ref().is_some_and(|l| l.is_resource(&def.items[i].id));
        let cheapest = (0..def.items.len())
            .filter(|&i| def.items[i].cost > 0.0 && def.items[i].size > 0.0 && !ore(i))
            .min_by(|&a, &b| def.items[a].cost.total_cmp(&def.items[b].cost));
        if let Some(i) = cheapest.filter(|_| !c.bases.is_empty()) {
            if c.money > 3_000_000.0 {
                let _ = c.buy(def, 0, Product::Item(i), 4);
            }
            if c.bases[0].jobs.is_empty() && def.items[i].prod_time > 0.0 {
                let _ = c.manufacture(def, 0, Product::Item(i), 2);
            }
        }
        // Where prices move, what the wrecks yielded is sold.
        if def.logistics.as_ref().is_some_and(|l| l.trade.selling.is_some()) {
            for (i, _) in def
                .items
                .iter()
                .enumerate()
                .filter(|(_, x)| x.kind == "artefact" && x.sell_price > 0.0 && x.sold.is_empty())
            {
                for b in 0..c.bases.len() {
                    let _ = c.sell(def, b, i, c.stock_at(b, i));
                }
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
                Event::Mission { mission } => {
                    battles += 1;
                    // (Nobody flies it, so the missions' own outcomes are not known here. The first
                    // one won is taken for the one that lifts the veil.)
                    let lifts = def.veil.as_ref().map(|v| format!("set_flag({})", v.until));
                    let won = battles % 3 != 0;
                    let actions: Vec<String> = lifts.into_iter().filter(|_| won).collect();
                    let result = if won { "win" } else { "lose" };
                    c.mission_result(def, result, &actions, 2);
                    c.offer_flown(def, &mission, result);
                    if let Some(e) = def.story.events.iter().position(|e| e.missions().any(|m| m == mission)) {
                        c.settle(def, e);
                    }
                }
                Event::Ending { .. } => return c,
                Event::Card { .. } | Event::Video { .. } | Event::Cutscene { .. } => {}
                Event::Strike { facility } => c.strike_result(def, facility, None),
                Event::Survey { survey } => c.survey_result(def, survey, None),
                Event::Colony { ship } => c.colony_result(def, ship, None),
                // Yes and no in turn, and of the raids flown two in three are won.
                Event::Invitation => {
                    invited += 1;
                    if invited % 2 == 0 {
                        c.decline_raid(def);
                    } else {
                        battles += 1;
                        c.joint_result(def, battles % 3 != 0, 0);
                    }
                }
                Event::Battle { contact } => {
                    battles += 1;
                    if def.auto_resolve.is_none() || rules.is_none() {
                        c.met_contact(def, contact);
                    }
                    let fought = match (rules, def.auto_resolve.is_some()) {
                        (Some(r), true) => c.start_offscreen(def, r, contact).is_ok(),
                        _ => false,
                    };
                    if !fought {
                        let result = if battles % 3 == 0 { "retreat" } else { "win" };
                        // Two wrecks, of the classes that yield something, in turn.
                        let mut actions = vec!["salvage".to_string()];
                        let wrecks = def.salvage_fits.iter().cycle().skip(battles as usize);
                        actions.extend(wrecks.take(2).map(|(class, _)| format!("destroyed({class})")));
                        c.battle_result(def, contact, result, &actions, 2);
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
/// when no system is far enough. The systems `homes` (ids) are left alone.
fn place_black_holes(systems: &mut [StarSystem], range: (u32, u32), spacing: f32, homes: &[&str], rng: &mut u64) {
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
                systems[i].class != "black_hole"
                    && !homes.contains(&systems[i].id.as_str())
                    && placed.iter().all(|p| distance(*p, systems[i].pos) >= spacing)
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

/// `start.clustered`: puts the first system, where the player starts, among near neighbours
/// in a random half of the map (DERIVED from 0x44579b and 0x5f37c7: there the base stands in
/// open space beside the three most clustered systems).
fn start_among_neighbours(systems: &mut [StarSystem], size: [f32; 2], rng: &mut u64) {
    // Which half: left, right, upper or lower.
    let half = (next_random(rng) * 4.0) as usize % 4;
    let inside = |p: [f32; 2]| (p[half / 2] < size[half / 2] * 0.5) == (half % 2 == 0);
    let open = |s: &StarSystem| s.class != "black_hole";
    // How far the two nearest others are, taken together.
    let crowding = |k: usize| {
        let others = systems.iter().enumerate().filter(|(j, s)| *j != k && open(s));
        let mut d: Vec<f32> = others.map(|(_, s)| distance(s.pos, systems[k].pos)).collect();
        d.sort_by(f32::total_cmp);
        d.iter().take(2).sum::<f32>()
    };
    let best = (0..systems.len())
        .filter(|&k| open(&systems[k]) && inside(systems[k].pos))
        .min_by(|&a, &b| crowding(a).total_cmp(&crowding(b)));
    let Some(k) = best.filter(|&k| k != 0) else { return };
    // The first system changes places with it; ids and names stay in order.
    let (first, rest) = systems.split_at_mut(1);
    let (a, b) = (&mut first[0], &mut rest[k - 1]);
    std::mem::swap(&mut a.pos, &mut b.pos);
    std::mem::swap(&mut a.class, &mut b.class);
    std::mem::swap(&mut a.planets, &mut b.planets);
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

/// Where the craft that was at `k` is after those at `removed` went, one after another.
/// `None`: it is one of them.
pub fn follow_craft(k: usize, removed: &[usize]) -> Option<usize> {
    removed.iter().try_fold(k, |k, &gone| match k.cmp(&gone) {
        std::cmp::Ordering::Less => Some(k),
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some(k - 1),
    })
}

/// What one `product` is made from: resources and components of the supply chain, with their
/// amounts. Empty: it is made for money alone.
pub fn parts_of(def: &StrategyDef, product: Product) -> &[(String, f32)] {
    let Some(l) = def.logistics.as_ref() else { return &[] };
    let list = match product {
        Product::Hull(h) => l.hull_components.get(h),
        Product::Item(i) => l.item_components.get(i),
        Product::Pilot(_) | Product::Craft(_) => None,
    };
    list.map_or(&[], Vec::as_slice)
}

/// Whether `product` is made from parts (its `labour` is paid then, not its `cost`).
fn needs_parts(def: &StrategyDef, product: Product) -> bool {
    !parts_of(def, product).is_empty()
}

#[cfg(test)]
pub(crate) mod tests;
