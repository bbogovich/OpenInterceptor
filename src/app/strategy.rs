//! # The strategy screen (Stage 4.10, rebuilt in 0.16): the campaign between battles
//!
//! A screen over a [`Campaign`], laid out by the pack's `screens.starmap` (a design
//! space stretched to the window; see [`crate::content::screens`]) and drawn in the
//! campaign's skin with the immediate-mode [`widgets`]:
//!
//! ```text
//!  2084-03-14  Funds 2,140,000  Score 310   < Gatehouse >   [||][1h][6h][1d][5d][Save][Menu]
//! ┌─ map ─────────────────────────────┐ ┌─ nav: Bases Research Build Market … ─┐
//! │   ·Ajax ─────── ·Vesta Reach      │ ├─ info: the selection + its buttons ───┤
//! │  /                   ▲ contact    │ ├─ panel: a scrolling list ─────────────┤
//! │ ■Mercury Gate                     │ │  the selected row in full + buttons    │
//! └───────────────────────────────────┘ └────────────────────────────────────────┘
//! ```
//!
//! **Mouse**: click the map to select a system, contact, convoy, survey ship or craft
//! (wheel zooms about the cursor, right or middle drag pans); the info panel shows it
//! with its actions as buttons; the nav buttons open panels; a list row is chosen by a
//! click and acted on by a double click or the buttons under the list.
//!
//! **Keys**: Space pause, 1–4 speed, Tab / Shift+Tab change panel, Up/Down choose a row,
//! Enter act on it, Left/Right change the current base, F5 save, F10 the game
//! menu (save to a slot, load, leave), Esc save and leave.
//!
//! **Prompts.** When something needs a decision — an interception reaching its contact,
//! an ambushed convoy, a story choice or mission offer, the ending, a notice — the clock
//! stops and a modal asks, with buttons (Enter takes the first, Esc the last). Flying a
//! battle hands the screen to the app, which flies the mission and comes back here with
//! the debrief (see `AppContext::campaign`).

use super::button;
use super::caption;
use super::floater;
use super::graph;
use super::history::History;
use super::listbox;
use super::maplabel;
use super::saves::slot_path;
use super::text;
mod boxes;
mod facts;
mod fleet;
mod forms;
mod lab;
mod launch;
mod ledger;
mod making;
mod moving;
mod muster;
mod naming;
mod orders;
mod period;
mod places;
mod popup;
mod probes;
mod prompts;
mod relations;
mod report;
mod saving;
mod shipping;
mod specs;
mod starmap;
mod system;
mod tabs;

mod battle;
mod drawset;
pub use battle::mission_of;
pub use facts::Overlay;

use super::ui::Ui;
use super::widgets::{self, Input, ListView};
use super::{view3d, AppContext, Next};
use crate::campaign::aliens::AlienPlace;
use crate::campaign::{save, Campaign, Event, MessageKind, PilotState, Product};
use crate::content::mission::ShipInBattle;
use crate::content::strategy::{NoticeClock, NoticeKind, StrategyDef};
use crate::content::words::fill;
use macroquad::prelude::*;

/// The panel's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Bases,
    Research,
    Build,
    Market,
    Factory,
    Hangar,
    Contacts,
    Logistics,
    /// The companies the player trades with.
    Corporations,
    Archive,
    Reports,
    Messages,
    /// The testbed's event debugger (Ctrl+D shows it).
    Debug,
    /// The databank: known research topics and encyclopaedia entries (the UFOpedia, D-26).
    Databank,
    /// One of the original's six status reports (D-27): income, finance, alien activity,
    /// X-COM activity, outposts, player status.
    Report(u8),
    /// The reports' graph and list of reputation with factions and corporations (see
    /// `relations`).
    Relations(relations::Group),
    /// The management screens' own lists (see `forms`): the current base's craft, the items
    /// for the chosen hard point, the roster, the recruits, and its store to sell or send.
    Ships,
    Fit,
    Pilots,
    Recruits,
    Sell,
    Transfer,
    /// The supply ships, and what is on its way (see `shipping`).
    Shipments,
    /// What the current base is making.
    Production,
    /// Lists about a base (see `facts`): topics it can research, its modules, the modules
    /// it can build, its state, its monthly costs.
    Topics,
    Modules,
    Construct,
    BaseInfo,
    BaseShips,
    BaseStock,
    BaseCosts,
    /// The craft to choose from in the launch dialog (see `launch`).
    Launch,
    /// The fits saved for the chosen craft's class (see `naming`).
    Configs,
    /// The probes the current base can send (see `probes`).
    Probes,
    /// Capital ships, their modules, and the craft's homes (see `fleet`).
    Fleet,
    Refit,
    Wings,
}

/// The map's icon kinds (`markers:`), in `StrategyScreen::marker_tex` order.
const MARKER_KINDS: [&str; 7] = ["base", "alien_base", "alien_outpost", "freighter", "contact", "ship", "contact_2"];

/// The six status reports' list sources, in the original's order (screens 32-37).
pub const REPORTS: [&str; 6] =
    ["report_income", "report_finance", "report_alien", "report_xcom", "report_outpost", "report_player"];

impl Tab {
    /// Every tab, in screen order.
    pub const ALL: [Tab; 16] = [
        Tab::Bases,
        Tab::Research,
        Tab::Build,
        Tab::Market,
        Tab::Factory,
        Tab::Hangar,
        Tab::Fleet,
        Tab::Refit,
        Tab::Wings,
        Tab::Contacts,
        Tab::Logistics,
        Tab::Corporations,
        Tab::Archive,
        Tab::Reports,
        Tab::Messages,
        Tab::Debug,
    ];
    fn name(self) -> &'static str {
        match self {
            Tab::Bases => "Bases",
            Tab::Research => "Research",
            Tab::Build => "Build",
            Tab::Market => "Market",
            Tab::Factory => "Factory",
            Tab::Hangar => "Hangar",
            Tab::Contacts => "Contacts",
            Tab::Logistics => "Supply",
            Tab::Corporations => "Corporations",
            Tab::Archive => "Archive",
            Tab::Reports => "Reports",
            Tab::Debug => "Debug",
            Tab::Messages => "Messages",
            Tab::Databank => "Databank",
            Tab::Report(0) => "Income",
            Tab::Report(1) => "Finance",
            Tab::Report(2) => "Enemy activity",
            Tab::Report(3) => "Our activity",
            Tab::Report(4) => "Outposts",
            Tab::Report(_) => "Player status",
            Tab::Relations(_) => "Relations",
            Tab::Ships => "Ships",
            Tab::Fit => "Fit",
            Tab::Pilots => "Pilots",
            Tab::Launch => "Launch",
            Tab::Configs => "Configs",
            Tab::Probes => "Probes",
            Tab::Fleet => "Fleet",
            Tab::Refit => "Refit",
            Tab::Wings => "Wings",
            Tab::Recruits => "Recruits",
            Tab::Sell => "Sell",
            Tab::Transfer => "Transfer",
            Tab::Shipments => "Shipments",
            Tab::Production => "Production",
            Tab::Topics => "Topics",
            Tab::Modules => "Modules",
            Tab::Construct => "Construct",
            Tab::BaseInfo => "Base_info",
            Tab::BaseShips => "Base_ships",
            Tab::BaseStock => "Base_stock",
            Tab::BaseCosts => "Base_costs",
        }
    }

    /// The panel's title: its name, or the campaign's own (`words:`).
    fn title(self, def: &StrategyDef) -> &str {
        match self {
            Tab::Report(2) => &def.words.rival_activity,
            Tab::Report(3) => &def.words.own_activity,
            _ => self.name(),
        }
    }
}

/// How a 3D view stands after a hand has turned it: the way it is seen from, radians (the
/// pitch on top of the widget's own), and how much nearer than usual.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Turn {
    yaw: f32,
    pitch: f32,
    zoom: f32,
}

/// Something on the map the player has picked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sel {
    System(usize),
    Contact(u32),
    Convoy(usize),
    /// A freighter with the player's purchases (an index into the screen's `flights`).
    Flight(usize),
    Survey(usize),
    /// A colony ship (an index into `colonies.ships`).
    Colony(usize),
    /// One of the player's facilities (an index into `logistics.facilities`): only on a map
    /// that sets things apart, or in the picture of its system (`places.rs`).
    Facility(usize),
    /// One of the player's probes (an index into `probes.list`).
    Probe(usize),
    Craft(usize),
    /// One of the player's capital ships, under way (an index into `bases`).
    Ship(usize),
    /// One of the rival's places the player knows of (#139, #142).
    Alien(AlienPlace),
}

/// A page of the databank: an encyclopaedia entry, or a research topic (which shows the entry
/// about it, or its own text).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Page {
    Entry(usize),
    Topic(usize),
}

/// What Enter does on a row.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Act {
    None,
    SelectBase(usize),
    NewBase(usize, usize), // base type, system
    Research(usize),
    Build(usize),
    /// Build module type `.0` on attachment point `.1` of the current base.
    BuildAt(usize, usize),
    Buy(Product, u32),
    Make(Product, u32),
    /// Sell one of an item from the current base.
    Sell(usize),
    /// Fit a craft with the best items in store.
    FitBest(usize),
    /// Start (true) or stop training a pilot.
    Train(usize, bool),
    /// Dismiss a pilot.
    Dismiss(usize),
    /// Dismantle module `m` of the current base.
    Dismantle(usize),
    /// Place the order on the form, delete a saved configuration, or change the topic: the
    /// "Yes" to the question asked first (`words.ask_…`).
    PlaceOrder,
    DropConfig(usize),
    /// Builds a module in the place of the one there is.
    ReplaceModule(usize),
    /// Builds a module, on an attachment point if one was chosen: the question is answered.
    BuildNow(usize, Option<usize>),
    /// Leaves a page although there are goods on its order form.
    LeaveForm,
    /// Puts a pilot into the chosen craft although they have another.
    MovePilot(usize),
    StudyInstead(usize),
    /// Repair wrecked module `m` of the current base.
    Repair(usize),
    /// Dismantle the whole current base.
    DismantleBase,
    /// Fire a story event now (debugger).
    FireEvent(usize),
    /// Join the off-screen battle against a contact and fly it (RQ-C-21).
    JoinBattle(u32),
    /// Send the current base's ready craft against a rival base or outpost (#142).
    Attack(AlienPlace),
    /// Move job `j` of the current base's queue up, or cancel it.
    RaiseJob(usize),
    CancelJob(usize),
    Hire(usize),
    AssignPilot(usize), // craft: give it the next free pilot
    /// Put an item in the chosen hard point, or empty it.
    Fit(usize),
    Unfit,
    /// Empty all of a craft's hard points.
    ClearFit(usize),
    /// Assign a pilot to the chosen craft, or take them out of theirs.
    PutInCraft(usize),
    TakeOut(usize),
    Intercept(u32),
    /// Fly a mission that waits for the player (an index into `story.assignments`).
    Assignment(usize),
    /// Fly to the help of something under attack.
    Defend(PendingBattle),
    Survey(usize),
    /// Switch the standing order for hired convoy escorts on or off.
    HireEscorts(bool),
    /// Whether ships may be hired for automatic orders (`logistics.carriers`).
    HireShips(bool),
    /// Buy a supply ship for a place; sell one by its number.
    BuyShip(crate::campaign::logistics::Dest),
    SellShip(u32),
    /// Cancel an order that no ship has loaded yet (an index into `logistics.orders`).
    CancelShipment(usize),
    BuildFacility(usize, usize),   // facility type, system
    StationResearch(usize, usize), // facility, topic
    /// Take a craft into the mission being launched, or leave it out.
    Pick(usize),
    /// Order a craft's squadron home (`true`: and slow the clock), or choose it another
    /// target with the next click on the map.
    Recall(usize, bool),
    Retarget(usize),
    /// Send the chosen craft to patrol a point; hold a squadron where it is.
    Patrol([f32; 2]),
    PatrolHere(usize),
    /// Give job `j` of the current base's queue the next priority.
    NextPriority(usize),
    /// Put a saved fit on the chosen craft, or forget it.
    ApplyConfig(usize),
    DeleteConfig(usize),
    RenamePilot(usize),
    /// Choose where a probe of this kind goes; send it to a point on the map.
    Probe(usize),
    SendProbe(usize, [f32; 2]),
    /// Ask whether a probe shall destroy itself; have it do so.
    RetireProbe(usize),
    EndProbe(usize),
    /// Opens the Bases screen on a base (a screen set's star menu).
    OpenBase(usize),
    /// The craft chosen in the launch dialog get their target on the map.
    PickTarget,
    /// An order about a capital ship.
    Ship(fleet::ShipOrder),
}

/// One line of a panel's list, with what can be done to it: the first action is the
/// default (Enter, or a double click), all of them are buttons under the list.
#[derive(Debug, Clone, PartialEq, Default)]
struct Row {
    text: String,
    acts: Vec<(&'static str, Act)>,
    /// The row's cells for a list with columns, in the source's documented order
    /// (empty: the text spans the row).
    cells: Vec<String>,
    /// What the detail box shows for the row (default: its text).
    detail: Option<String>,
    /// What the row is about, for a 3D view, when its actions do not say.
    about: Option<Act>,
    /// The product the row's editable column orders.
    order: Option<Product>,
    /// The row's picture in an icon grid (an item's index).
    icon: Option<usize>,
    /// A picture shown beside the list (`kind: image, source: selected`).
    picture: Option<String>,
    /// The class a 3D view shows for it, where its action does not say (`shows:`).
    shows: Option<String>,
    /// Chosen, in a list where several can be: drawn with the bar, and a click acts.
    marked: Option<bool>,
    /// A small square of this colour at the row's left (the key to a graph's line).
    swatch: Option<[f32; 3]>,
    /// A heading over a group of rows: not chosen, not acted on.
    heading: bool,
    /// The things it is about, as the rules name them (`items.blaster`, `ships.hotrod`): with
    /// `statistics: yes` the detail box begins with their figures ([`specs`]).
    things: Vec<String>,
}

impl Row {
    /// A row with one action (none for `Act::None`), labelled by its kind.
    fn new(text: String, act: Act) -> Row {
        let label = match act {
            Act::None => return Row { text, ..Default::default() },
            Act::SelectBase(_) => "Select",
            Act::NewBase(..) | Act::Build(_) | Act::BuildAt(..) | Act::BuildFacility(..) => "Build",
            Act::Research(_) | Act::StudyInstead(_) => "Research",
            Act::PlaceOrder => "Order",
            Act::LeaveForm => "Continue",
            Act::Buy(..) => "Buy 1",
            Act::Make(..) => "Make 1",
            Act::Sell(_) => "Sell 1",
            Act::Hire(_) => "Hire",
            Act::AssignPilot(_) => "Assign pilot",
            Act::FitBest(_) => "Fit best",
            Act::Train(_, true) => "Train",
            Act::Train(_, false) => "Stop training",
            Act::Dismiss(_) => "Dismiss",
            Act::RetireProbe(_) | Act::EndProbe(_) => "Retire",
            Act::Dismantle(_) => "Dismantle",
            Act::Repair(_) => "Repair",
            Act::DismantleBase => "Dismantle base",
            Act::RaiseJob(_) => "Move up",
            Act::FireEvent(_) => "Fire now",
            Act::CancelJob(_) => "Cancel",
            Act::Pick(_) => "Choose",
            Act::Recall(..) => "Return to base",
            Act::Retarget(_) => "Select new target",
            Act::Patrol(_) | Act::PatrolHere(_) => "Patrol here",
            Act::NextPriority(_) => "Priority",
            Act::ApplyConfig(_) => "Fit",
            Act::DeleteConfig(_) | Act::DropConfig(_) => "Delete",
            Act::MovePilot(_) => "Assign pilot",
            Act::ReplaceModule(_) | Act::BuildNow(..) => "Build",
            Act::RenamePilot(_) => "Rename",
            Act::Ship(order) => order.label(),
            Act::Probe(_) | Act::SendProbe(..) => "Launch",
            Act::OpenBase(_) => "Open",
            Act::PickTarget => "Choose the target",
            Act::Defend(_) => "Defend",
            Act::Intercept(_) => "Intercept",
            Act::JoinBattle(_) => "Join the battle",
            Act::Attack(_) => "Attack",
            Act::Assignment(_) => "Fly the mission",
            Act::Survey(_) => "Survey",
            Act::HireEscorts(true) => "Hire escorts",
            Act::HireEscorts(false) => "Stop hiring",
            Act::HireShips(true) => "Hire ships",
            Act::HireShips(false) => "Hire none",
            Act::BuyShip(_) => "Buy",
            Act::SellShip(_) => "Sell",
            Act::CancelShipment(_) => "Cancel",
            Act::StationResearch(..) => "Start",
            Act::Fit(_) => "Fit",
            Act::Unfit => "Remove",
            Act::ClearFit(_) => "Clear",
            Act::PutInCraft(_) => "Assign",
            Act::TakeOut(_) => "Unassign",
        };
        Row { text, acts: vec![(label, act)], ..Default::default() }
    }

    /// Gives the row a longer text for the detail box.
    fn detail(mut self, text: String) -> Row {
        self.detail = Some(text);
        self
    }

    /// Gives the row a picture, for a grid of portraits and `kind: image, source: selected`.
    fn pictured(mut self, image: Option<String>) -> Row {
        self.picture = image;
        self
    }

    /// Makes the row a line of the order form: its editable column orders `p`.
    fn order(mut self, p: Product) -> Row {
        self.order = Some(p);
        self
    }

    /// Gives the row its cells (a list with `columns`).
    fn cells(mut self, cells: Vec<String>) -> Row {
        self.cells = cells;
        self
    }

    /// What Enter or a double click does: the first action, unless it is destructive
    /// (dismantling, dismissing), which only its own button does.
    fn default_act(&self) -> Option<Act> {
        self.acts.first().map(|(_, a)| *a).filter(|a| {
            !matches!(
                a,
                Act::Dismantle(_)
                    | Act::DismantleBase
                    | Act::Dismiss(_)
                    | Act::CancelJob(_)
                    | Act::BuyShip(_)
                    | Act::SellShip(_)
                    | Act::CancelShipment(_)
            )
        })
    }

    /// Adds another action.
    fn with(mut self, label: &'static str, act: Act) -> Row {
        self.acts.push((label, act));
        self
    }
}

/// The part of the line `p`–`q` inside a map's window: the rectangle `r`, or the circle in it.
/// `None` when no part is. A point (`p == q`) is inside or not.
pub fn clip_segment(p: Vec2, q: Vec2, r: [f32; 4], round: bool) -> Option<(Vec2, Vec2)> {
    let d = q - p;
    // The line is p + t d with t from 0 to 1; each border narrows that range.
    let (mut from, mut to) = (0.0f32, 1.0f32);
    if round {
        let c = p - vec2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        let radius = r[2].min(r[3]) * 0.5;
        // |c + t d|² = radius², a quadratic in t.
        let (a, b, k) = (d.length_squared(), c.dot(d), c.length_squared() - radius * radius);
        if a <= f32::EPSILON {
            return (k <= 0.0).then_some((p, q));
        }
        let root = b * b - a * k;
        if root < 0.0 {
            return None;
        }
        (from, to) = (from.max((-b - root.sqrt()) / a), to.min((-b + root.sqrt()) / a));
    } else {
        for (start, step, low, high) in [(p.x, d.x, r[0], r[0] + r[2]), (p.y, d.y, r[1], r[1] + r[3])] {
            if step.abs() <= f32::EPSILON {
                if start < low || start > high {
                    return None;
                }
                continue;
            }
            let (a, b) = ((low - start) / step, (high - start) / step);
            (from, to) = (from.max(a.min(b)), to.min(a.max(b)));
        }
    }
    (from <= to).then(|| (p + d * from, p + d * to))
}

/// The panel a `list` widget's `source` names.
fn tab_of(source: &str) -> Option<Tab> {
    if source == "databank" {
        return Some(Tab::Databank);
    }
    if let Some(k) = REPORTS.iter().position(|r| *r == source) {
        return Some(Tab::Report(k as u8));
    }
    if let Some(group) = relations::Group::of_list(source) {
        return Some(Tab::Relations(group));
    }
    let management = [
        Tab::Launch,
        Tab::Configs,
        Tab::Probes,
        Tab::Ships,
        Tab::Fit,
        Tab::Pilots,
        Tab::Recruits,
        Tab::Sell,
        Tab::Transfer,
        Tab::Shipments,
        Tab::Production,
    ];
    let facts =
        [Tab::Topics, Tab::Modules, Tab::Construct, Tab::BaseInfo, Tab::BaseShips, Tab::BaseStock, Tab::BaseCosts];
    Tab::ALL
        .into_iter()
        .chain(management)
        .chain(facts)
        .find(|t| t.name().eq_ignore_ascii_case(source) || (source == "supply" && *t == Tab::Logistics))
}

/// A battle being flown: the contact, so the debrief can be applied on return.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PendingBattle {
    /// An interception of a contact.
    Contact(u32),
    /// The escort of an ambushed supply convoy (index into `logistics.convoys`).
    Convoy(usize),
    /// A mission a story event offered.
    Story,
    /// The defence of a struck construction site (index into `logistics.facilities`).
    Strike(usize),
    /// The battle of an attacked survey ship (index into `logistics.surveys`).
    Survey(usize),
    /// The defence of a colony ship (index into `colonies.ships`).
    Colony(usize),
    /// The raid somebody has invited the player to (`story.raids.invitation`).
    Joint,
}

/// What a campaign battle hands back (filled in by the flight screen).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BattleReport {
    pub result: String,
    /// The player's craft was destroyed, whatever the result.
    pub player_lost: bool,
    /// The mission's words for the result, the player's side's losses, how long it took
    /// and its optional objectives (the debriefing screen).
    pub text: String,
    pub losses: u32,
    pub seconds: f32,
    pub optional: Vec<(String, bool)>,
    pub actions: Vec<String>,
    pub kills: u32,
    /// The share of the mission's cargo that got through (convoy escorts).
    pub cargo: Option<f32>,
    /// The hull left of what the mission protected.
    pub ward: Option<f32>,
    /// The player's pilot's health at the end (`damage.pilot_injury`).
    pub pilot_health: Option<f32>,
    /// What the player shot down, and its kill points.
    pub credit: (u32, f32),
    /// How many of those were only mines.
    pub mines: u32,
    /// Its shooting (`Ship::gunnery`).
    pub gunnery: [u32; 4],
    /// The classes of everything that was in the battle, each once.
    pub met: Vec<String>,
    /// The factions that were the player's enemies in it.
    pub foes: Vec<String>,
    /// The player's craft's parts that were destroyed (`flight::squadron::parts_lost`).
    pub parts: Vec<String>,
    /// The state of the others.
    pub wear: crate::campaign::wear::Wear,
    /// The missiles left in its racks, by id.
    pub missiles: Vec<(String, u32)>,
    /// The player's craft's state at the end, `[hull, shield fore, aft, armour fore, aft]`
    /// as fractions (`craft_damage`).
    pub condition: Option<[f32; 5]>,
    /// How the rest of the squadron came through.
    pub squadron: Vec<super::flight::MateReport>,
    /// And the grapplers: the craft, and the hull it has left (`None`: it was lost).
    pub grapplers: Vec<(usize, Option<f32>)>,
    /// How the campaign's capital ships came through.
    pub ships: Vec<crate::mission::ShipReport>,
    /// The race for a ship adrift, if the battle was one.
    pub claim: Option<crate::mission::ClaimReport>,
    /// The enemy's capital ships that were left helpless: class, and the hull they have.
    pub adrift: Vec<(String, f32)>,
    /// Containers with people in them the enemy carried off.
    pub prisoners: u32,
    /// The enemy craft that were taken, and the state of what is in them.
    pub captures: Vec<crate::campaign::captives::Capture>,
    /// The enemy craft that came out of it (`None`: not known).
    pub enemies: Option<Vec<crate::campaign::pursuit::Survivor>>,
}

/// The strategy screen and the campaign it shows.
pub struct StrategyScreen {
    pub campaign: Campaign,
    speed: usize,
    tab: Tab,
    /// The open panel's list: scroll position and selected row.
    list: ListView,
    /// What the factions and corporations are called and painted (read once from the pack),
    /// and the RELATIONS graph's own colours, if its screen gives any.
    faces: Vec<relations::Face>,
    palette: Vec<[f32; 3]>,
    /// The map's zoom (1 = the whole map fits) and pan (map units from the centre).
    zoom: f32,
    pan: Vec2,
    /// How the map shows its stars and what stands at them (its `objects:`), and whether it
    /// has been put at its first zoom.
    look: Option<crate::content::screens::starmap::MapLook>,
    /// Its `icons:`, loaded.
    mark_icons: Vec<(String, Texture2D)>,
    framed: bool,
    /// Where the picture of one system shows its facilities, screen pixels.
    facility_spots: Vec<(usize, Vec2)>,
    /// How far a pinch has come towards its next step (`touch_map`).
    pinched: f32,
    /// A drag of the map in progress: where the mouse was last frame.
    drag: Option<Vec2>,
    /// What is selected on the map (shown in the info panel).
    sel: Option<Sel>,
    /// The last row clicked and when (a second click soon after acts on it).
    last_click: (usize, f64),
    /// The mouse, while a report lies over the screen it opened (the entry of a finished
    /// topic): it may scroll the text there and nothing else.
    reading: Option<Input>,
    /// The button that would leave a page with goods on its form, and whether it may.
    leaving: Option<(crate::content::screens::UiAction, bool)>,
    /// Where and when the map was last clicked, to tell a double click: the first one may
    /// have moved the map, so the second is not over the same star any more.
    map_click: (Vec2, f64),
    /// The testbed's Debug panel is shown (Ctrl+D).
    debug: bool,
    /// The save-slot prompt is up.
    saving: Option<saving::Saving>,
    /// The game menu is up (Esc on the first screen).
    game_menu: bool,
    /// The original-style screens open, bottom first (dialogs over screens).
    /// Where the screen set is: the current screen, Back's history and open dialogs
    /// (RQ-UI-15). `None` until the set is first drawn.
    history: Option<History>,
    /// The top screen of the set holds the clock (`clock: pause`, RQ-UI-16).
    screen_holds_clock: bool,
    /// The testbed's single-screen layout instead (Ctrl+T, or a `testbed` button).
    testbed: bool,
    /// The map shows the supply ships' routes.
    traffic: bool,
    /// What the main map showed last: its centre and half its size in map units, and whether
    /// its window is round. The minimap marks it.
    main_view: Option<([f32; 2], [f32; 2], bool)>,
    /// Half the main map's width, design pixels, and the picture behind its stars.
    map_half: f32,
    sky: Option<starmap::Sky>,
    /// Images loaded for the screens, by reference.
    images: super::images::Images,
    /// Glyph positions of the text being drawn (one buffer reused every frame).
    glyphs: Vec<text::Placed>,
    /// The open list's scroll arrows' auto-repeat (up, down).
    arrows: [listbox::Repeat; 2],
    /// Each screen-set button's press and repeat, by (screen, widget) index.
    presses: std::collections::HashMap<(usize, usize), (button::Press, listbox::Repeat)>,
    /// The latched member of each radio group, by (screen, group).
    radios: std::collections::HashMap<(usize, String), String>,
    /// Check rows that are on, by (screen, widget) index.
    checks: std::collections::HashMap<(usize, usize), bool>,
    /// The hover help box that is open, by (screen, widget) index.
    floater: floater::Floater<(usize, usize)>,
    /// Real seconds the campaign clock has run (the clock-driven animations).
    clock_seconds: f64,
    /// A prompt was up last frame (to play the box's opening sound once).
    prompt_up: bool,
    /// Drawing over art: panels are not framed (the art frames them).
    art: bool,
    /// The 3D views the open screen shows this frame (`kind: model`), drawn after its art.
    views: Vec<view3d::View>,
    /// The screen being drawn lies under a dialog or an open drop-down: 3D views, which are drawn
    /// last, would cover those.
    covered: bool,
    /// Where the base's attachment points were drawn last frame, to be clicked.
    spots: Vec<view3d::Spot>,
    /// The open screen offers modules to build: a click on the base's view places one.
    placing_module: bool,
    /// Where the button went down on a view (a click that has not become a drag).
    view_press: Option<Vec2>,
    /// How each view a hand has turned stands, by (screen, widget) index, and the view being dragged with the mouse's last place.
    turns: std::collections::HashMap<(usize, usize), Turn>,
    turning: Option<((usize, usize), Vec2)>,
    /// What the screen's list has selected, for a view with `source: selected`.
    focus: Option<Act>,
    /// The map is clipped to a circle.
    map_round: bool,
    /// The map's labels the original's way (`labels:`), and the screen's layout they are
    /// placed in; `None`: every star's name.
    map_labels: Option<(crate::content::screens::MapLabels, crate::hud::Layout)>,
    /// The map's fixed zoom levels this frame (`zoom_levels`, units per design pixel) and
    /// the layout scale they are drawn at; empty: free zoom.
    levels: (Vec<f32>, f32),
    /// The zoom level shown: an index into `levels`, or `levels.len()` for a system's
    /// picture (the CSD's level 2), and the map point the fixed levels centre on.
    level: usize,
    view_at: Option<[f32; 2]>,
    /// The map's base pictures and their frame count (`base_portraits`), this frame.
    base_pics: (Vec<String>, u32),
    /// The zoom at which a freely zooming map opens a star's picture (`system: {open_at}`), and
    /// the bodies of the system opened last, by the number that stands for it.
    open_at: Option<f32>,
    bodies: Option<(u64, crate::content::screens::system::Bodies)>,
    /// The map's outpost marker this frame (`outpost_marker`), if it has one.
    outpost_tex: Option<Texture2D>,
    /// The map's icons this frame (`markers:`), by kind: base, alien base, alien outpost,
    /// freighter, contact.
    marker_tex: [Option<Texture2D>; 7],
    /// The minimap is being dragged: the press began on it.
    minimap_held: bool,
    /// New bases' prices by base type (`Campaign::base_price`), cached for the info panel:
    /// recomputed only when the selected system or the research known changes, so the
    /// per-frame draw neither allocates nor needs the campaign mutably.
    base_prices: Vec<f64>,
    base_prices_key: Option<(Option<usize>, usize)>,
    /// The view knob's shown frame (it turns towards its stop).
    knob_frame: f32,
    /// The panels `hide(<panel>)` has hidden (`show` brings them back).
    hidden_panels: Vec<String>,
    /// The databank heading a button asked for (`category(<n>)`).
    heading: Option<String>,
    /// The screens drawn so far, by index: each one's `hidden` panels start hidden.
    seen_screens: Vec<usize>,
    /// What a button asks of the screen's 3D view (`view`, `turn`, `zoom`), until it is drawn.
    pose: Option<crate::content::screens::UiAction>,
    /// The selected hard-point socket (Equip Ships' ring), and the slot kinds the list in
    /// use shows (`kinds:`; empty: all).
    socket: usize,
    kinds: Vec<String>,
    /// The ring layout of the list in use (`socket_layout:`).
    ring: Option<String>,
    /// The headings the list in use parts its products under (`groups:`).
    groups: Vec<(String, Vec<String>)>,
    /// The product the last list drawn has selected.
    product: Option<Product>,
    followed: Option<usize>,
    /// The open drop-down (screen, widget), the map object's menu, and whether the next
    /// system clicked is the site of a new base.
    dropdown: Option<(usize, usize)>,
    menu_open: bool,
    placing: bool,
    /// While it is: the stars that can take the base, what that was worked out for (hours,
    /// bases, money), and why the star clicked last cannot.
    sites: Vec<usize>,
    sites_key: Option<(u32, usize, i64)>,
    site_why: Option<String>,
    /// The contact the notice on show is about.
    sighted: Option<u32>,
    /// The box beside the map now up (its name and title), and its list's scroll position.
    side: (String, String, usize),
    /// The kind of probe, or the craft, the next click on the map sends (see `probes`).
    probing: Option<usize>,
    targeting: Option<Vec<usize>>,
    /// The battle waiting on the briefing screen, and what the debriefing screen says.
    briefing: Option<battle::Briefing>,
    debriefing: battle::Debriefing,
    /// The databank's heading (a position in the open ones) and its name, the first line
    /// shown of the selected row's text and whose text that was, and the row's picture.
    category: usize,
    category_name: String,
    text_line: usize,
    /// The covers of the buttons that have one (`moving::Cover`), by (screen, widget), and the
    /// screen shown with the tick it opened at.
    covers: std::collections::HashMap<(usize, usize), moving::Cover>,
    entered: (String, u64),
    text_of: String,
    picture: Option<String>,
    shows: Option<String>,
    /// The order waiting on the launch dialog, the craft chosen in it, and the dialog's
    /// screen; the squadron waiting for a new target (see `launch`).
    launching: Option<Act>,
    picked: Vec<usize>,
    /// The missile the craft the player flies must carry on the mission being launched.
    must_carry: Option<String>,
    launch_screen: Option<String>,
    redirecting: Option<usize>,
    /// The capital ship the next star clicked is a destination for.
    sailing: Option<usize>,
    /// The campaign has capital ships (set each frame), so the panels about them show.
    fleet_tabs: bool,
    /// The name being typed, and the order waiting for a yes (see `naming`).
    naming: Option<(naming::Naming, String)>,
    /// The row selected in the list of saved fits when it was last drawn.
    config: usize,
    confirm: Option<(String, Act)>,
    /// What the base's 3D view points out.
    overlay: facts::Overlay,
    /// The research screen's state.
    lab: lab::Lab,
    /// The month the reports are about.
    period: period::Period,
    /// How many rows the list in use shows at once (a page).
    page: usize,
    /// The order-form button being held: its product, side (- or +) and repeat timer.
    stepping: Option<(Product, usize, listbox::Repeat)>,
    /// Every list's own state, by (screen, widget) index; the one in use is in the fields
    /// above and `active` names it.
    lists: std::collections::HashMap<(usize, usize), forms::ListState>,
    active: Option<(usize, usize)>,
    /// The craft the hangar's lists are about.
    craft: usize,
    /// The order form being filled in, and the base transfers go to.
    order: forms::Order,
    dest: Option<usize>,
    /// The transfers page's choices, in a campaign with carriers.
    shipping: shipping::Shipping,
    /// Squadrons that lost their target, each by one of its craft and with the target's name:
    /// the orders asked for next.
    lost: std::collections::VecDeque<(usize, String)>,
    /// The list of names that has popped up on the map (see `popup`).
    popup: Option<popup::Popup>,
    /// `--hover`: where the map's labels take the cursor to be (design space; testbed).
    pub hover: Option<[f32; 2]>,
    /// What was under the mouse when the map was last drawn (the value `hover`).
    /// A `Cell`, which can be set through a shared reference: drawing only borrows the screen.
    under_mouse: std::cell::Cell<Option<Sel>>,
    /// `--map-demo`: every rival place is drawn as known (testbed).
    reveal_all: bool,
    /// The freighters in flight this frame (filled once per frame, read by the map and
    /// its labels; the buffer is reused).
    flights: Vec<crate::campaign::outposts::FreighterFlight>,
    /// The map is the small overview (no names, no legend).
    minimap: bool,
    /// The base orders apply to.
    base: usize,
    system: Option<usize>,
    /// A message shown until dismissed (Enter / Esc / click).
    banner: Option<String>,
    /// What the banner's notice is about (which ones offer "OK (5 secs)").
    banner_kind: NoticeKind,
    /// The notices behind it, each with the contact a sighting is about.
    waiting: std::collections::VecDeque<(String, NoticeKind, Option<u32>)>,
    /// The contact the next sighting notice is about (`Event::Sighted` comes before it).
    sighted_next: Option<u32>,
    /// The reports and boxed notices to be read.
    reports: report::Reports,
    /// What the databank is to turn to when it is drawn next.
    entry_about: Option<Page>,
    /// The thing right-clicked this frame (`items.x`): its page opens once all is drawn.
    look_up: Option<String>,
    /// An interception waiting for the player's choice.
    battle: Option<u32>,
    /// An ambushed convoy waiting for the player's choice.
    convoy: Option<usize>,
    /// A construction site struck, waiting for the player's choice.
    strike: Option<usize>,
    /// An attacked survey ship waiting at its site for the player's choice.
    survey: Option<usize>,
    /// A colony ship under attack, until the player answers.
    colony: Option<usize>,
    /// A story event's choice waiting (index into `story.events`).
    choice: Option<usize>,
    /// A story mission offered.
    offer: Option<String>,
    /// The title of the story's last card, until the mission it announces takes it, and the
    /// title of the chapter that the mission offered or flown belongs to.
    card_title: Option<String>,
    /// When the story last put something up, by macroquad's clock.
    told_at: f64,
    chapter: Option<String>,
    /// A mission about to start, with the craft chosen for it.
    departing: Option<(String, Vec<usize>, PendingBattle)>,
    /// The craft of the mission being flown (an interception's are those sent to the
    /// contact), and which mission of the story it is.
    party: Vec<usize>,
    story_mission: Option<String>,
    /// Cards, choices and offers of the story still to be shown, one after the other.
    told: std::collections::VecDeque<crate::campaign::Event>,
    /// The names of the missions that wait (`story.assignments`), for the menus.
    assignments: Vec<String>,
    /// The campaign's ending, once reached (index into `story.endings`).
    ending: Option<usize>,
    /// A title card on screen: (title, text).
    card: Option<(String, String)>,
    /// A video to hand to the app on the next frame (an ending reached after a battle).
    pending_video: Option<String>,
    /// The screen the ending reached is shown on, once it has been drawn.
    end_page: Option<super::pages::Page>,
    /// The battle being flown.
    pub flying: Option<PendingBattle>,
    /// The craft flying it (its pilot comes back hurt or not: `Campaign::pilot_back`).
    flying_craft: Option<usize>,
    /// A short feedback line (an order's error, a save).
    flash: Option<(String, f64)>,
}

/// The packs loaded now, for a save's header.
fn pack_refs(ctx: &AppContext) -> Vec<save::PackRef> {
    ctx.content.packs.iter().map(|p| save::PackRef { id: p.id.clone(), version: p.version.clone() }).collect()
}

/// The map's screen transform: the scale and offset that fit every system (with a
/// margin) into `rect` (x, y, w, h), keeping the map's proportions.
pub fn map_transform(points: &[[f32; 2]], rect: [f32; 4]) -> (f32, [f32; 2]) {
    let (lo, hi) = points.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| {
        ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])])
    });
    if points.is_empty() {
        return (1.0, [rect[0], rect[1]]);
    }
    let span = [(hi[0] - lo[0]).max(1.0), (hi[1] - lo[1]).max(1.0)];
    let margin = 0.1;
    let scale = ((rect[2] * (1.0 - 2.0 * margin)) / span[0]).min((rect[3] * (1.0 - 2.0 * margin)) / span[1]);
    // Centre the map in the rectangle.
    let off = [
        rect[0] + (rect[2] - span[0] * scale) * 0.5 - lo[0] * scale,
        rect[1] + (rect[3] - span[1] * scale) * 0.5 - lo[1] * scale,
    ];
    (scale, off)
}

pub(super) fn money(v: f64) -> String {
    // Thousands separators, for funds that run to millions.
    let n = v.round() as i64;
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// How near a star, in design pixels, something on the map is at it.
const AT_STAR: f32 = 12.0;

/// Who flew the battle and what each shot down: the craft, its kills and their points. `lead` is
/// the player's craft. `back`: only those who came home, mines included (`pilots.promotion`);
/// else everyone, and mines are no kills, as in the mission's own count.
fn flown(report: &BattleReport, lead: Option<usize>, back: bool) -> Vec<(usize, u32, f32)> {
    let mates = report.squadron.iter().filter(|m| !back || m.condition.is_some());
    let lead = lead.filter(|_| !back || !report.player_lost);
    mates.map(|m| (m.craft, m.kills.0, m.kills.1)).chain(lead.map(|k| (k, report.credit.0, report.credit.1))).collect()
}

impl StrategyScreen {
    /// A new campaign at the content's difficulty, from `seed`, or one from the clock.
    pub fn new_campaign(ctx: &AppContext, seed: Option<u64>) -> Option<StrategyScreen> {
        let def = ctx.content.rules.strategy.as_ref()?;
        let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let seed = seed.unwrap_or(clock.map_or(1, |d| d.as_secs()));
        let mut c = Campaign::new(def, ctx.content.rules.difficulty, seed);
        c.battle_rules = crate::campaign::BattleRules::of(&ctx.content.rules);
        Some(StrategyScreen { testbed: super::single_screen(ctx), ..Self::with(c) })
    }

    /// A screen over a campaign made elsewhere (the testbed's start-at-chapter).
    pub fn from_campaign(c: Campaign) -> StrategyScreen {
        Self::with(c)
    }

    /// Opens one of the campaign's screens over the first (the testbed's `--screen`).
    /// Shows `text` in the Report prompt (`--notice`, to try a skin's dialog look).
    pub fn notice(&mut self, text: &str) {
        // `kind|text`: a notice of that kind, as `research_complete|…`.
        let kind = text.split_once('|').and_then(|(k, t)| Some((NoticeKind::parse(k)?, t)));
        let (kind, text) = kind.unwrap_or((NoticeKind::Other, text));
        self.banner_kind = kind;
        self.banner = Some(text.to_string());
    }

    /// Opens screen `id` of the campaign's set over its first screen (`--screen`).
    pub fn open_screen(&mut self, ctx: &AppContext, id: &str) {
        // `briefing:<mission>` previews that mission's briefing.
        let (id, mission) = id.split_once(':').map_or((id, None), |(i, m)| (i, Some(m)));
        // `--screen testbed`: the testbed's single-screen layout (as Ctrl+T).
        if id == "testbed" {
            self.testbed = true;
            return;
        }
        let rules = &ctx.content.rules;
        // `ending:<id>` shows that ending as if it had been reached (without its film).
        if let (Some(def), "ending", Some(name)) = (&rules.strategy, id, mission) {
            match def.story.ending(name) {
                Some(e) => self.ending = Some(e),
                None => eprintln!("--screen: the campaign has no ending '{name}' (endings.<id>)"),
            }
            return;
        }
        // `report:<name>` shows that report as the campaign would write it now.
        if let (Some(def), "report", Some(name)) = (&rules.strategy, id, mission) {
            self.preview_report(def, name);
            return;
        }
        if !rules.screens.iter().any(|s| s.id == id) {
            eprintln!("--screen: the campaign has no screen '{id}' (screens.<id>)");
            return;
        }
        self.testbed = false; // (the screen asked for is one of the set's)
        if let Some(first) = rules.strategy_screen.clone() {
            let mut h = History::new(&first, history_limit(rules, &first));
            match rules.screens.iter().find(|s| s.id == id) {
                Some(s) if s.dialog => h.open_dialog(id),
                _ => h.push(id),
            }
            self.history = Some(h);
        }
        if let (Some(def), true) = (&rules.strategy, rules.briefing_screen.as_deref() == Some(id)) {
            self.preview_briefing(rules, def, mission);
        }
        if rules.debriefing_screen.as_deref() == Some(id) {
            if let Some(def) = &rules.strategy {
                self.preview_debriefing(def);
            }
        }
        if let (Some(def), true) = (&rules.strategy, rules.launch_screen.as_deref() == Some(id)) {
            self.preview_launch(def);
        }
    }

    /// The saved campaign of the current campaign, if there is one.
    pub fn load(ctx: &AppContext) -> Result<StrategyScreen, String> {
        Self::load_slot(ctx, 0)
    }

    /// The difficulty level name the campaign saved in slot `slot` was played at, when it
    /// differs from the level the content is loaded at (the content must then be reloaded
    /// at that level before loading: `per_level` values are resolved at load).
    pub fn saved_level(ctx: &AppContext, slot: usize) -> Option<String> {
        let id = ctx.content.campaign.clone().unwrap_or_default();
        let text = std::fs::read_to_string(slot_path(&id, slot)?).ok()?;
        let d = save::difficulty_of(&text)?;
        let r = &ctx.content.rules;
        (d != r.difficulty).then(|| r.difficulty_levels.get(d).cloned()).flatten()
    }

    /// The campaign saved in slot `slot` (0: the automatic save).
    pub fn load_slot(ctx: &AppContext, slot: usize) -> Result<StrategyScreen, String> {
        let def = ctx.content.rules.strategy.as_ref().ok_or("this campaign has no strategy layer")?;
        let id = ctx.content.campaign.clone().unwrap_or_default();
        let path = slot_path(&id, slot).ok_or("no user data folder")?;
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut s = Self::with(save::read(&text, def, &pack_refs(ctx))?);
        s.campaign.battle_rules = crate::campaign::BattleRules::of(&ctx.content.rules);
        s.testbed = super::single_screen(ctx);
        // A campaign that has ended shows its ending again.
        s.ending = s.campaign.story.ending;
        // A chapter whose battle was never finished is put to the player again.
        s.told.extend(s.campaign.unsettled(def));
        Ok(s)
    }

    fn with(campaign: Campaign) -> StrategyScreen {
        StrategyScreen {
            campaign,
            speed: 0,
            tab: Tab::Bases,
            list: ListView::default(),
            faces: Vec::new(),
            palette: Vec::new(),
            zoom: 1.0,
            pan: Vec2::ZERO,
            look: None,
            mark_icons: Vec::new(),
            framed: false,
            facility_spots: Vec::new(),
            pinched: 0.0,
            drag: None,
            sel: None,
            last_click: (usize::MAX, 0.0),
            reading: None,
            leaving: None,
            map_click: (Vec2::ZERO, f64::MIN),
            debug: false,
            saving: None,
            game_menu: false,
            history: None,
            screen_holds_clock: false,
            testbed: false,
            traffic: false,
            main_view: None,
            images: Default::default(),
            glyphs: Vec::new(),
            arrows: Default::default(),
            presses: Default::default(),
            radios: Default::default(),
            checks: Default::default(),
            floater: Default::default(),
            clock_seconds: 0.0,
            prompt_up: false,
            art: false,
            views: Vec::new(),
            covered: false,
            spots: Vec::new(),
            placing_module: false,
            view_press: None,
            turns: Default::default(),
            turning: None,
            focus: None,
            kinds: Vec::new(),
            ring: None,
            groups: Vec::new(),
            product: None,
            followed: None,
            page: 1,
            dropdown: None,
            menu_open: false,
            placing: false,
            sites: Vec::new(),
            sites_key: None,
            site_why: None,
            sighted: None,
            side: Default::default(),
            probing: None,
            targeting: None,
            seen_screens: Vec::new(),
            pose: None,
            briefing: None,
            covers: Default::default(),
            entered: Default::default(),
            debriefing: Default::default(),
            category: 0,
            category_name: String::new(),
            text_line: 0,
            text_of: String::new(),
            picture: None,
            shows: None,
            launching: None,
            picked: Vec::new(),
            must_carry: None,
            launch_screen: None,
            redirecting: None,
            sailing: None,
            fleet_tabs: false,
            naming: None,
            config: 0,
            confirm: None,
            overlay: Default::default(),
            lab: Default::default(),
            period: Default::default(),
            stepping: None,
            lists: Default::default(),
            active: None,
            craft: 0,
            order: Default::default(),
            dest: None,
            shipping: Default::default(),
            map_round: false,
            map_labels: None,
            map_half: 0.0,
            sky: None,
            hover: None,
            under_mouse: Default::default(),
            reveal_all: false,
            flights: Vec::new(),
            socket: 0,
            hidden_panels: Vec::new(),
            heading: None,
            levels: (Vec::new(), 1.0),
            level: 0,
            view_at: None,
            base_pics: (Vec::new(), 1),
            open_at: None,
            bodies: None,
            knob_frame: 0.0,
            outpost_tex: None,
            marker_tex: [const { None }; 7],
            minimap_held: false,
            base_prices: Vec::new(),
            base_prices_key: None,
            minimap: false,
            base: 0,
            system: None,
            banner: None,
            banner_kind: NoticeKind::Other,
            waiting: Default::default(),
            sighted_next: None,
            reports: Default::default(),
            entry_about: None,
            look_up: None,
            popup: None,
            lost: Default::default(),
            battle: None,
            convoy: None,
            strike: None,
            survey: None,
            colony: None,
            choice: None,
            offer: None,
            card_title: None,
            told_at: 0.0,
            chapter: None,
            departing: None,
            party: Vec::new(),
            story_mission: None,
            told: Default::default(),
            assignments: Vec::new(),
            ending: None,
            card: None,
            pending_video: None,
            end_page: None,
            flying: None,
            flying_craft: None,
            flash: None,
        }
    }

    /// Saves to the campaign's slot.
    pub fn save(&self, ctx: &AppContext) -> Result<std::path::PathBuf, String> {
        self.save_slot(ctx, 0)
    }

    /// Saves to slot `slot` (0: the automatic save).
    pub fn save_slot(&self, ctx: &AppContext, slot: usize) -> Result<std::path::PathBuf, String> {
        let def = ctx.content.rules.strategy.as_ref().ok_or("no campaign is loaded")?;
        let id = ctx.content.campaign.clone().unwrap_or_default();
        let path = slot_path(&id, slot).ok_or("no user data folder")?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        crate::settings::write_whole(&path, save::write(&self.campaign, def, &id, &pack_refs(ctx)).as_bytes())
            .map_err(|e| e.to_string())?;
        Ok(path)
    }

    /// Applies a finished battle's debrief (called when the app returns here).
    pub fn battle_done(&mut self, ctx: &AppContext, report: BattleReport) {
        let Some(def) = ctx.content.rules.strategy.as_ref() else { return };
        // The music's good-news or bad-news stinger for the result (R-CPN-012).
        let mood = if report.result == "win" { "good" } else { "bad" };
        ctx.music.stinger(&ctx.sounds, &ctx.content.rules, mood);
        // The pilots as they are now, to tell afterwards what became of them.
        let roll = crate::campaign::debrief::Roll::call(&self.campaign, def);
        self.campaign.tally = None;
        self.campaign.record_battle(&report.result, &report.actions, report.gunnery);
        self.campaign.meet_classes(def, &report.met);
        // Whose craft were there: each faction counts once (`encounters(<faction>)`).
        let rules = &ctx.content.rules;
        let whose = report.met.iter().filter_map(|c| rules.ship_id(c)).map(|id| rules.ship(id).faction);
        let mut factions: Vec<_> = whose.map(|f| rules.faction(f).id.as_str()).collect();
        factions.sort_unstable();
        factions.dedup();
        factions.into_iter().for_each(|f| self.campaign.encountered(f));
        let lead = self.flying_craft.take();
        // Whether it was easy, for those who will come next time.
        let mine = report.condition.filter(|_| !report.player_lost).map(|v| v[0]);
        let mates = report.squadron.iter().map(|m| m.condition.map(|v| v[0]));
        let hulls: Vec<Option<f32>> = std::iter::once(mine).chain(mates).collect();
        if let Some(ended) = crate::campaign::escalation::ended(&report.result, &hulls) {
            self.campaign.battle_told(def, &report.foes, ended);
        }
        // (Before the losses change the craft's numbers.)
        let home_base = lead.and_then(|k| self.campaign.craft.get(k)).map_or(self.base, |k| k.base);
        if let Some(k) = lead {
            if let Some(v) = report.condition {
                self.campaign.set_condition(def, k, v);
            }
            if let Some(h) = report.pilot_health {
                self.campaign.pilot_back(def, k, h);
            }
        }
        // What everyone fired is gone (before the losses change the craft's numbers).
        let racks = report.squadron.iter().map(|m| (m.craft, &m.missiles)).chain(lead.map(|k| (k, &report.missiles)));
        for (k, left) in racks {
            self.campaign.rounds_left(def, k, left);
        }
        // And what was shot off the craft that came home.
        let home = report.squadron.iter().filter(|m| m.condition.is_some()).map(|m| (m.craft, &m.parts, &m.wear));
        let lead_home = lead.filter(|_| !report.player_lost).map(|k| (k, &report.parts, &report.wear));
        for (k, parts, wear) in home.chain(lead_home) {
            self.campaign.parts_lost(def, k, parts);
            self.campaign.worn(def, k, wear.clone());
        }
        // The record of everyone who came back; and whether those shot down can be picked up.
        self.campaign.field_held = report.result == "win";
        self.campaign.captures = report.captures.clone();
        let flown = flown(&report, lead, def.pilots.as_ref().is_some_and(|r| r.promotion.is_some()));
        let noted = self.campaign.messages.len();
        self.campaign.pilots_flew(def, &flown);
        let mut mates: Vec<crate::campaign::MateResult> =
            report.squadron.iter().map(|m| (m.craft, m.condition, m.pilot_health)).collect();
        // A battle won or drawn although the player was shot down: the craft is lost all the
        // same. (An interception's result of `killed` sees to it itself; any other battle has
        // no contact to find its craft by.)
        let contact = matches!(self.flying, Some(PendingBattle::Contact(_)));
        if let Some(k) = lead.filter(|_| report.player_lost && !(contact && report.result == "killed")) {
            mates.push((k, None, None));
        }
        // (A grappler's shields are up again at once; it has no pilot of ours.)
        mates.extend(report.grapplers.iter().map(|(k, hull)| (*k, hull.map(|h| [h, 1.0, 1.0, 1.0, 1.0]), None)));
        self.campaign.squadron_result(def, &mates);
        // Whoever was carried off is a prisoner now, whatever the battle was.
        self.campaign.take_prisoners(def, report.prisoners);
        // Where it was, for what is left lying there; and whether it was the race for such a ship.
        let place = self.battle_place(home_base);
        let race = match self.flying {
            Some(PendingBattle::Contact(id)) => self.campaign.hulk(id).map(|h| h.contact),
            _ => None,
        };
        match self.flying.take() {
            Some(PendingBattle::Contact(id)) => {
                self.campaign.relief = crate::campaign::threats::Relief { cargo: report.cargo, hull: report.ward };
                self.campaign.enemies_left = report.enemies.clone();
                self.campaign.battle_result(def, id, &report.result, &report.actions, report.kills);
                self.banner =
                    Some(format!("Battle result: {} ({} destroyed)", report.result.to_uppercase(), report.kills));
            }
            Some(PendingBattle::Convoy(v)) => {
                // Won: the cargo still aboard got through; lost: none of it; left early or
                // shot down: the convoy fights on alone.
                let share = match report.result.as_str() {
                    "lose" => Some(0.0),
                    "retreat" | "killed" => None,
                    _ => Some(report.cargo.unwrap_or(1.0)),
                };
                self.campaign.convoy_result(def, v, share);
                // A flown escort is a battle like any other: its outcome's actions
                // (score, relations, captures) apply too.
                if report.result != "retreat" {
                    self.campaign.mission_result(def, &report.result, &report.actions, report.kills);
                }
                self.banner = Some(format!(
                    "Convoy escort: {}{}",
                    report.result.to_uppercase(),
                    share.map(|s| format!(" - {:.0}% of the cargo got through", s * 100.0)).unwrap_or_default()
                ));
            }
            Some(PendingBattle::Strike(f)) => {
                let won = match report.result.as_str() {
                    "win" => Some(true),
                    "lose" => Some(false),
                    _ => None,
                };
                self.campaign.strike_result(def, f, won);
                self.campaign.mission_result(def, &report.result, &report.actions, report.kills);
                self.banner = Some(format!("Construction defence: {}", report.result.to_uppercase()));
            }
            Some(PendingBattle::Survey(s)) => {
                // Won or drawn: the survey ship got away and reports; lost: it is lost;
                // left early or shot down: the attack is settled without the player.
                let won = match report.result.as_str() {
                    "lose" => Some(false),
                    "retreat" | "killed" => None,
                    _ => Some(true),
                };
                self.campaign.survey_result(def, s, won);
                if report.result != "retreat" {
                    self.campaign.mission_result(def, &report.result, &report.actions, report.kills);
                }
                self.banner = Some(format!("Survey ship battle: {}", report.result.to_uppercase()));
            }
            Some(PendingBattle::Colony(k)) => {
                // Won or drawn: she goes on; lost: what they came for is gone, and perhaps
                // she is too; left early or shot down: she is on her own.
                let saved = match report.result.as_str() {
                    "win" | "draw" => Some(true),
                    "lose" => Some(false),
                    _ => None,
                };
                self.campaign.colony_result(def, k, saved);
                self.campaign.mission_result(def, &report.result, &report.actions, report.kills);
                self.banner = Some(format!("Colony ship: {}", report.result.to_uppercase()));
            }
            Some(PendingBattle::Story) => {
                self.campaign.mission_result(def, &report.result, &report.actions, report.kills);
                let flown = self.story_mission.take().unwrap_or_default();
                self.campaign.assignment_flown(&flown, &report.result);
                self.campaign.offer_flown(def, &flown, &report.result);
                let chapter = self.chapter.take();
                if let Some(c) = &chapter {
                    self.campaign.chapter_flown(def, c, &flown, &report.result);
                }
                let what = chapter.as_deref().unwrap_or("Mission");
                self.banner = Some(format!("{what}: {} ({} destroyed)", report.result.to_uppercase(), report.kills));
            }
            Some(PendingBattle::Joint) => {
                let won = report.result == "win";
                self.campaign.joint_result(def, won, home_base);
                self.banner =
                    Some(format!("Joint raid: {} ({} destroyed)", report.result.to_uppercase(), report.kills));
            }
            None => {}
        }
        // (A battle that no result was applied for, as an escort left early.)
        self.campaign.flight_noted = false;
        // (By name: a ship that is lost moves the others in the list.)
        let of = |r: &&crate::mission::ShipReport| r.disabled && !r.lost;
        let helpless = report.ships.iter().filter(of).filter_map(|r| self.campaign.bases.get(r.base));
        let helpless: Vec<String> = helpless.map(|b| b.name.clone()).collect();
        self.campaign.ships_result(def, &report.ships);
        if let Some(id) = race {
            self.campaign.hulk_result(def, id, report.claim.as_ref(), &report.result);
        }
        // Whoever lost the battle leaves its helpless ships behind.
        let theirs: &[_] = if matches!(report.result.as_str(), "win" | "draw") { &report.adrift } else { &[] };
        self.campaign.leave_hulks(def, place, theirs, &helpless);
        let people = roll.changes(&self.campaign, def);
        self.debrief(&ctx.content.rules, def, &report, noted, people);
        // A battle can end the campaign.
        let mut events = Vec::new();
        crate::campaign::story::check_end(&mut self.campaign, def, &mut events);
        if let Some(crate::campaign::Event::Ending { ending }) = events.first() {
            self.reach_ending(def, *ending);
        }
        // Back from a battle: the clock drops to its event speed (`clock.on_event`).
        self.speed = def.clock.on_event;
    }

    /// The relations a battle uses: each faction with a standing, hostile or not
    /// (dynamic relations only; otherwise the factions' own hostility stands).
    fn stances(&self, def: &StrategyDef) -> Vec<(String, bool)> {
        let c = &self.campaign;
        match &def.story.relations {
            Some(r) if r.dynamic => c.story.standing.iter().map(|(f, _)| (f.clone(), c.is_enemy(def, f))).collect(),
            _ => Vec::new(),
        }
    }

    /// Puts up the story's next card, choice or offer once the one before is answered (and
    /// its mission flown). One at a time: a second must never replace the first unseen.
    fn tell_next(&mut self) {
        use crate::campaign::Event;
        let busy = self.card.is_some() || self.choice.is_some() || self.offer.is_some();
        if busy || self.departing.is_some() || self.flying.is_some() || self.briefing.is_some() {
            return;
        }
        // (macroquad's clock needs a window, which a unit test has not.)
        if !self.told.is_empty() && !cfg!(test) {
            self.told_at = get_time();
        }
        match self.told.pop_front() {
            Some(Event::Card { title, text }) => {
                // The title is for the mission or the choice that comes with it. A card on its
                // own must not lend its name to some later mission.
                let more = matches!(self.told.front(), Some(Event::Mission { .. } | Event::Choice { .. }));
                self.card_title = more.then(|| title.clone());
                self.card = Some((title, text));
            }
            Some(Event::Choice { event }) => self.choice = Some(event),
            // The mission's prompt, briefing and result name the chapter: a card is easily
            // clicked away, and the battle then looks like any other.
            Some(Event::Mission { mission }) => {
                self.chapter = self.card_title.take();
                self.offer = Some(mission);
            }
            _ => {}
        }
    }

    /// Takes in what an answer or the event debugger set off: told before anything that waits
    /// already, because it belongs to what the player has just seen.
    fn hear(&mut self, def: &StrategyDef, events: Vec<crate::campaign::Event>) {
        use crate::campaign::Event;
        for ev in events.into_iter().rev() {
            match ev {
                Event::Notice(t, k) => {
                    self.banner = Some(t);
                    self.banner_kind = k;
                }
                Event::Choice { .. } | Event::Mission { .. } | Event::Card { .. } => self.told.push_front(ev),
                Event::Ending { ending } => self.reach_ending(def, ending),
                _ => {}
            }
        }
    }

    fn say(&mut self, text: impl Into<String>) {
        // (macroquad's clock needs a window, which a unit test has not.)
        let now = if cfg!(test) { 0.0 } else { get_time() };
        self.flash = Some((text.into(), now + 4.0));
    }

    /// The panel rows for the current tab: `(text, action)`.
    fn rows(&mut self, def: &StrategyDef) -> Vec<Row> {
        let rows = self.plain_rows(def);
        if self.groups.is_empty() {
            rows
        } else {
            forms::grouped(def, rows, &self.groups)
        }
    }

    /// The rows of the list in use, before any headings.
    fn plain_rows(&mut self, def: &StrategyDef) -> Vec<Row> {
        if let Some(rows) = self.form_rows(def) {
            return rows;
        }
        if let Some(rows) = self.fact_rows(def) {
            return rows;
        }
        let system = self.system;
        let c = &mut self.campaign;
        let base = self.base.min(c.bases.len().saturating_sub(1));
        let mut rows = Vec::new();
        match self.tab {
            // Built by `form_rows` above.
            Tab::Ships
            | Tab::Launch
            | Tab::Configs
            | Tab::Probes
            | Tab::Fit
            | Tab::Pilots
            | Tab::Recruits
            | Tab::Sell
            | Tab::Transfer
            | Tab::Shipments
            | Tab::Production => {}
            // And by `fact_rows`.
            Tab::Topics
            | Tab::Modules
            | Tab::Construct
            | Tab::BaseInfo
            | Tab::BaseShips
            | Tab::BaseStock
            | Tab::BaseCosts => {}
            Tab::Bases => rows = tabs::bases(c, def, base, system),
            Tab::Research => rows = tabs::research(c, def, base),
            Tab::Build => rows = tabs::build(c, def, base),
            Tab::Market => rows = tabs::market(c, def, base),
            Tab::Factory => rows = tabs::factory(c, def, base),
            Tab::Hangar => rows = tabs::hangar(c, def),
            Tab::Fleet => rows = fleet::fleet(c, def, base),
            Tab::Refit => rows = fleet::refit(c, def, base),
            Tab::Wings => rows = fleet::wings(c, def, base),
            Tab::Contacts => rows = tabs::contacts(c, def),
            Tab::Logistics => rows = tabs::logistics(c, def, base, system),
            Tab::Corporations => rows = tabs::corporations(c, def),
            Tab::Archive => rows = tabs::archive(c, def),
            Tab::Reports => {
                // The six status reports one after another, each under its name (D-27).
                for k in 0..REPORTS.len() as u8 {
                    rows.push(Row::new(format!("-- {} --", Tab::Report(k).title(def)), Act::None));
                    rows.extend(report_rows(c, def, k, None));
                }
                // (Only where relations change.)
                let group = relations::Group::All;
                let sides = relations::sides(c, def, &self.faces, &self.palette, group);
                if !sides.is_empty() {
                    rows.push(Row::new(format!("-- {} --", Tab::Relations(group).title(def)), Act::None));
                    rows.extend(relations::rows(c, def, &sides, None));
                }
            }
            // Built by `fact_rows`.
            Tab::Databank => {}
            Tab::Report(k) => rows = report_rows(c, def, k, self.period.month(c.history.len())),
            Tab::Relations(group) => {
                let sides = relations::sides(c, def, &self.faces, &self.palette, group);
                rows = relations::rows(c, def, &sides, self.period.month(c.history.len()));
            }
            Tab::Debug => rows = tabs::debug(c, def),
            Tab::Messages => rows = tabs::messages(c, def),
        }
        rows
    }

    /// Asks before something that cannot be taken back, where the campaign has a question for
    /// it (`words.ask_…`). `true`: the question is up, and its "Yes" does the rest.
    fn asks_first(&mut self, def: &StrategyDef, act: Act) -> bool {
        let w = &def.words;
        let (text, yes) = match act {
            Act::Research(t) => match self.campaign.lost_by_switching(def, self.base, t) {
                Some(old) => {
                    let name = &def.research[old].name;
                    (w.ask_switch.replace("{topic}", name).replace("%s", name), Act::StudyInstead(t))
                }
                None => return false,
            },
            Act::Build(m) | Act::BuildAt(m, _) if self.campaign.module_replaced(def, self.base, m).is_some() => {
                let new = &def.modules[m];
                (w.ask_replace.replace("{group}", &new.group).replace("%s", &new.name), Act::ReplaceModule(m))
            }
            Act::Build(m) | Act::BuildAt(m, _) if !w.ask_build.is_empty() => {
                let slot = if let Act::BuildAt(_, slot) = act { Some(slot) } else { None };
                // Tried on a copy first: what cannot be built is refused at once, not after a "Yes".
                let mut trial = self.campaign.clone();
                let built = match slot {
                    Some(slot) => trial.build_module_at(def, self.base, m, slot),
                    None => trial.build_module(def, self.base, m),
                };
                if built.is_err() {
                    return false;
                }
                let new = &def.modules[m];
                let upgrade = self.campaign.module_to_upgrade(def, self.base, m).is_some();
                let hours = if upgrade { new.upgrade_time } else { new.build_time };
                let text = w
                    .ask_build
                    .replace("%s", &new.name)
                    .replace("{base}", &self.campaign.bases[self.base].name)
                    .replace("{cost}", &money(self.campaign.money - trial.money))
                    .replace("{days}", &format!("{:.0}", (hours / 24.0).ceil()));
                (text, Act::BuildNow(m, slot))
            }
            Act::DeleteConfig(i) => (w.ask_drop_fit.clone(), Act::DropConfig(i)),
            Act::PutInCraft(p) => match self.campaign.pilots.get(p).and_then(|x| x.craft) {
                Some(old) if self.chosen_craft().is_some_and(|k| k != old) => {
                    (w.ask_reassign.replace("%s", &self.campaign.craft[old].name), Act::MovePilot(p))
                }
                _ => return false,
            },
            _ => return false,
        };
        if text.is_empty() {
            return false;
        }
        self.confirm = Some((text, yes));
        true
    }

    /// Puts a notice up, or in the line behind the one that is up. A sighting's notice
    /// carries the contact it is about, so each alert keeps its own.
    fn tell(&mut self, text: String, kind: NoticeKind) {
        let contact = self.sighted_next.take().filter(|_| kind == NoticeKind::Contact);
        if self.banner.is_some() {
            self.waiting.push_back((text, kind, contact));
        } else {
            (self.banner, self.banner_kind, self.sighted) = (Some(text), kind, contact);
        }
    }

    /// Drops the newest notice: a prompt that says the same is about to open.
    fn untell(&mut self) {
        if self.waiting.pop_back().is_none() {
            self.banner = None;
        }
    }

    fn act(&mut self, def: &StrategyDef, act: Act) {
        // Joining an off-screen battle: its simulation stops and the battle is flown, as
        // when an interception arrives (RQ-C-21, `Campaign::join_offscreen`).
        if let Act::JoinBattle(id) = act {
            if self.campaign.join_offscreen(def, id) {
                self.battle = Some(id);
                self.sel = Some(Sel::Contact(id));
            } else {
                self.say("That battle is over");
            }
            return;
        }
        if self.launch_act(def, act) || self.probe_act(def, act) {
            return;
        }
        if let Act::Ship(order) = act {
            self.ship_act(def, order);
            return;
        }
        if self.asks_first(def, act) {
            return;
        }
        let act = match act {
            Act::PlaceOrder => return self.place_form(def),
            Act::LeaveForm => {
                self.cancel_order();
                if let Some(l) = self.leaving.as_mut() {
                    l.1 = true;
                }
                return;
            }
            Act::DropConfig(i) => Act::DeleteConfig(i),
            Act::MovePilot(p) => Act::PutInCraft(p),
            Act::ReplaceModule(m) | Act::BuildNow(m, None) => Act::Build(m),
            Act::BuildNow(m, Some(slot)) => Act::BuildAt(m, slot),
            Act::StudyInstead(t) => Act::Research(t),
            other => other,
        };
        if let Some(r) = self.form_act(def, act) {
            if let Err(e) = r {
                self.say(e);
            }
            return;
        }
        let base = self.base.min(self.campaign.bases.len().saturating_sub(1));
        let c = &mut self.campaign;
        let r = match act {
            // (The others are `probe_act`'s and the launch dialog's.)
            Act::None | Act::Probe(_) | Act::SendProbe(..) | Act::OpenBase(_) | Act::PickTarget | Act::Defend(_) => {
                Ok(())
            }
            Act::SelectBase(i) => {
                self.base = i;
                Ok(())
            }
            Act::NewBase(t, s) => {
                let built = c.build_base(def, t, s, &format!("{} Station", c.systems[s].name));
                // (Refused, the player may choose another star.)
                self.placing &= built.is_err();
                built
            }
            Act::Research(t) => c.start_research(def, base, t),
            Act::Build(m) => c.build_module(def, base, m),
            Act::BuildAt(m, slot) => c.build_module_at(def, base, m, slot),
            Act::Buy(p, n) => c.buy(def, base, p, n),
            Act::Make(p, n) => c.manufacture(def, base, p, n),
            Act::Sell(i) => c.sell(def, base, i, 1),
            Act::FitBest(k) => c.fit_best(def, k).map(|_| ()),
            Act::Train(p, on) => c.set_training(def, p, on),
            Act::Dismiss(p) => c.dismiss(p),
            Act::Dismantle(m) => c.dismantle_module(def, base, m),
            Act::Repair(m) => c.repair_module(def, base, m),
            // (An order form filled in for a base that is gone, or renumbered, starts again.)
            Act::DismantleBase => c.dismantle_base(def, base).map(|()| self.order = Default::default()),
            Act::RaiseJob(j) => c.raise_job(base, j),
            Act::NextPriority(j) => c.next_priority(def, base, j),
            Act::CancelJob(j) => c.cancel_job(def, base, j),
            Act::FireEvent(e) => {
                let events = c.fire_event(def, e);
                self.hear(def, events);
                Ok(())
            }
            Act::Hire(i) => c.hire(def, i),
            Act::AssignPilot(k) => {
                match c.pilots.iter().position(|p| p.craft.is_none() && p.state == PilotState::Ready) {
                    _ if c.is_transport(def, k) => Err("a transport has its own crew".into()),
                    Some(p) => {
                        c.assign(p, Some(k));
                        Ok(())
                    }
                    None => Err("no free pilot".into()),
                }
            }
            Act::Survey(s) => c.survey(def, base, s),
            Act::HireEscorts(on) => c.set_hire_escorts(def, on),
            Act::HireShips(on) => c.set_own_ships_only(def, !on),
            Act::BuyShip(home) => c.buy_supply_ship(def, home),
            Act::SellShip(id) => c.sell_supply_ship(def, id),
            Act::CancelShipment(n) => c.cancel_order(def, n),
            Act::BuildFacility(t, s) => c.build_facility(def, t, s),
            Act::StationResearch(f, t) => c.start_station_research(def, f, t),
            // Handled above.
            Act::JoinBattle(_)
            | Act::PlaceOrder
            | Act::LeaveForm
            | Act::DropConfig(_)
            | Act::MovePilot(_)
            | Act::ReplaceModule(_)
            | Act::BuildNow(..)
            | Act::StudyInstead(_) => Ok(()),
            // Handled by `launch_act`.
            Act::Pick(_) | Act::Recall(..) | Act::Retarget(_) | Act::Patrol(_) | Act::PatrolHere(_) => Ok(()),
            Act::ApplyConfig(_) | Act::DeleteConfig(_) | Act::RenamePilot(_) => Ok(()), // by `form_act`
            Act::RetireProbe(_) | Act::EndProbe(_) => Ok(()),                           // by `probe_act`
            Act::Ship(_) => Ok(()),                                                     // by `ship_act`
            // Handled by `form_act`.
            Act::Fit(_) | Act::Unfit | Act::ClearFit(_) | Act::PutInCraft(_) | Act::TakeOut(_) => Ok(()),
            // An assault: the ready craft of the current base, as an interception chooses
            // them (`Campaign::assault`).
            Act::Attack(place) => c.assault(def, place, &launch::ready_all(c, def, base)).map(|_| ()),
            Act::Intercept(id) => c.intercept(def, id, &launch::ready_all(c, def, base)),
            Act::Assignment(_) => Ok(()), // by `launch_act`
        };
        match r {
            Ok(()) if !matches!(act, Act::None | Act::SelectBase(_)) => self.say("Done."),
            Ok(()) => {}
            Err(e) => self.say(e),
        }
    }

    /// Where on the map the battle being flown is; a mission of the story is at base `home`.
    fn battle_place(&self, home: usize) -> [f32; 2] {
        let c = &self.campaign;
        let at = |s: usize| c.systems[s].pos;
        let place = match self.flying {
            Some(PendingBattle::Contact(id)) => c.contacts.iter().find(|x| x.id == id).map(|x| x.pos),
            Some(PendingBattle::Convoy(v)) => c.logistics.convoys.get(v).map(|x| x.pos),
            Some(PendingBattle::Strike(f)) => c.logistics.facilities.get(f).map(|x| at(x.system)),
            Some(PendingBattle::Survey(s)) => c.logistics.surveys.get(s).map(|x| at(x.system)),
            Some(PendingBattle::Colony(k)) => c.colonies.ships.get(k).map(|x| x.pos),
            Some(PendingBattle::Joint) => c.raid_place(),
            Some(PendingBattle::Story) | None => None,
        };
        place.unwrap_or_else(|| c.base_pos(home.min(c.bases.len().saturating_sub(1))))
    }

    /// The capital ships in a battle: the one under attack, and the escorts that reach it.
    fn ships_there(&self, def: &StrategyDef, pending: PendingBattle) -> (Option<ShipInBattle>, Vec<ShipInBattle>) {
        let c = &self.campaign;
        let contact = |id| c.contacts.iter().find(|x| x.id == id);
        let at = |s: usize| c.systems[s].pos;
        let (attacked, place, convoy) = match pending {
            PendingBattle::Contact(id) => {
                let ship = |b: &usize| c.fights_itself(def, *b) && !c.on_its_way(def, id);
                let target = contact(id).and_then(|x| x.target_base).filter(ship);
                // An assault on a place of the enemy's is where the contact is, too.
                (target, target.map(|b| c.base_pos(b)).or(contact(id).map(|x| x.pos)), false)
            }
            PendingBattle::Convoy(v) => (None, c.logistics.convoys.get(v).map(|x| x.pos), true),
            PendingBattle::Strike(f) => (None, c.logistics.facilities.get(f).map(|x| at(x.system)), false),
            PendingBattle::Survey(s) => (None, c.logistics.surveys.get(s).map(|x| at(x.system)), false),
            PendingBattle::Colony(k) => (None, c.colonies.ships.get(k).map(|x| x.pos), true),
            // (The Guard's own capital ships have no part in a raid with pirates.)
            PendingBattle::Joint | PendingBattle::Story => (None, None, false),
        };
        let near = place.map(|p| c.escorts_near(def, p, convoy)).unwrap_or_default();
        let escorts = near.into_iter().filter(|b| Some(*b) != attacked);
        (attacked.and_then(|b| c.ship_in_battle(def, b)), escorts.filter_map(|b| c.ship_in_battle(def, b)).collect())
    }

    /// Starts a campaign battle flown by craft `k`.
    fn fly(&mut self, def: &StrategyDef, k: usize, mission: String, pending: PendingBattle) -> Next {
        // A struck site or an attacked survey ship stands in for the mission's first
        // protected role: the battle shows the real facility in its real stage.
        let stand_in = match pending {
            PendingBattle::Strike(f) => self.campaign.strike_stand_in(def, f),
            PendingBattle::Survey(_) => Some(self.campaign.survey_stand_in(def)),
            PendingBattle::Contact(id) => self.campaign.prey_stand_in(def, id),
            PendingBattle::Joint => self.campaign.joint_stand_in(def),
            _ => None,
        };
        self.flying = Some(pending);
        self.flying_craft = Some(k);
        let ship = def.hulls[self.campaign.craft[k].hull].id.clone();
        let loadout = self.campaign.loadout(def, k);
        // The craft's pilot record, and the campaign month (`grade_rise`).
        let pilot = self.campaign.battle_pilot(def, k);
        let condition = self.campaign.craft[k].condition;
        let month = self.campaign.month_index(def, self.campaign.hours) as u32;
        let stances = self.stances(def);
        // A planned raid's size and escort (`alien_bases.raids.sizes`).
        let size = match pending {
            PendingBattle::Contact(id) => crate::campaign::aliens::size_of(&self.campaign, id).cloned(),
            _ => None,
        };
        let band = match pending {
            PendingBattle::Contact(id) => self.campaign.band_of(id).map(<[_]>::to_vec),
            _ => None,
        };
        let (attacked, escorts) = self.ships_there(def, pending);
        let squadron = self.squadron_of(def, k, pending);
        let grapplers = self.grapplers_of(def, pending);
        let carry = Box::new(super::CampaignCarry {
            pilot,
            month,
            condition,
            // (Put together in `brief`, which has the rules at hand.)
            fits: Default::default(),
            size,
            band,
            attacked,
            escorts,
            squadron,
            grapplers,
            hulk: match pending {
                PendingBattle::Contact(id) => self
                    .campaign
                    .hulk(id)
                    .map(|h| super::HulkCarry { hull: h.hull, rescue: self.campaign.brings_rescue(def, id) }),
                _ => None,
            },
            roll: None,
            names: Vec::new(),
            help: None,
        });
        Next::CampaignBattle { mission, ship: Some(ship), loadout, stances, stand_in: stand_in.map(Box::new), carry }
    }

    /// Who flies with craft `k`: the others sent to a contact or chosen for the mission, as
    /// many as one mission takes.
    fn squadron_of(&self, def: &StrategyDef, k: usize, pending: PendingBattle) -> Vec<super::flight::Mate> {
        let c = &self.campaign;
        let party = match pending {
            PendingBattle::Contact(id) => c.battle_party(def, id),
            _ => self.party.clone(),
        };
        let most = if def.max_launch == 0 { usize::MAX } else { def.max_launch - 1 };
        // On their way to another battle they save their missiles for it.
        let missile_use = match (&def.ambushes, pending) {
            (Some(a), PendingBattle::Contact(id)) if c.is_ambush(id) => a.missile_use,
            _ => 1.0,
        };
        let mate = |j: usize| super::flight::Mate {
            craft: j,
            name: c.craft[j].name.clone(),
            class: def.hulls[c.craft[j].hull].id.clone(),
            loadout: c.loadout(def, j),
            condition: c.craft[j].condition,
            pilot: c.battle_pilot(def, j),
            missile_use,
        };
        party.into_iter().filter(|&j| j != k && !c.is_transport(def, j)).take(most).map(mate).collect()
    }

    /// The grapplers that go with them.
    fn grapplers_of(&self, def: &StrategyDef, pending: PendingBattle) -> Vec<super::flight::Tug> {
        let c = &self.campaign;
        let tugs = match pending {
            PendingBattle::Contact(id) => c.grapplers_at(def, id),
            _ => self.party.iter().copied().filter(|&j| c.is_grappler(def, j)).take(def.max_grapplers).collect(),
        };
        let tug = |j: usize| super::flight::Tug {
            craft: j,
            name: c.craft[j].name.clone(),
            class: def.hulls[c.craft[j].hull].id.clone(),
            hull: c.craft[j].condition.map_or(1.0, |v| v[0]),
        };
        tugs.into_iter().map(tug).collect()
    }

    /// The first ready craft with a ready pilot, anywhere.
    fn ready_craft(&self) -> Option<usize> {
        self.campaign.ready_craft()
    }

    /// The map transform: map units → screen, for the map rectangle `r`, with zoom and pan.
    fn map_view(&self, r: [f32; 4]) -> (f32, Vec2) {
        let centre = vec2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        // Fixed levels: a set scale, centred on `view_at` (default the first base's
        // system), then panned.
        if let Some(units) = self.levels.0.get(self.level.min(self.levels.0.len().saturating_sub(1))) {
            let s = self.levels.1 / units;
            let at = self.view_at.unwrap_or_else(|| {
                let c = &self.campaign;
                c.bases.first().map_or([0.0, 0.0], |b| c.systems[b.system].pos)
            });
            return (s, centre - vec2(at[0], at[1]) * s - self.pan * s);
        }
        let pos: Vec<[f32; 2]> = self.campaign.systems.iter().map(|s| s.pos).collect();
        let (scale, off) = map_transform(&pos, r);
        // Zoom about the rectangle's centre, then pan (in map units).
        let s = scale * self.zoom;
        let origin = centre + (vec2(off[0], off[1]) - centre) * self.zoom - self.pan * s;
        (s, origin)
    }

    /// One step of the wheel over the map: in when `way` is positive, else out.
    fn zoom_step(&mut self, def: &StrategyDef, map: [f32; 4], mouse: Vec2, way: f32) {
        let n = self.levels.0.len();
        if n == 0 {
            return self.zoom_freely(def, map, mouse, way);
        }
        // Fixed levels: the wheel steps between them (in place of the CSD's view knob);
        // from a system's picture it goes back to the closest.
        self.level = if self.level >= n {
            if way > 0.0 {
                n
            } else {
                n - 1
            }
        } else if way > 0.0 {
            // Past the closest level: the chosen system's picture.
            let open = self.star_to_open(def);
            if self.level + 1 == n && open.is_some() {
                self.system = open;
            }
            (self.level + 1).min(if open.is_some() { n } else { n - 1 })
        } else {
            self.level.saturating_sub(1)
        };
    }

    /// The object nearest `p` (screen) within `reach` pixels.
    /// Whether the player knows of the rival's place in system `sys` (`--map-demo` shows all).
    fn place_known(&self, def: &StrategyDef, sys: usize) -> bool {
        self.reveal_all || crate::campaign::aliens::known(&self.campaign, def, sys)
    }

    fn pick(&self, def: &StrategyDef, p: Vec2, s: f32, origin: Vec2, reach: f32) -> Option<Sel> {
        let mut best: Option<(f32, Sel)> = None;
        // Inside one system only what is there can be hit: the map around it is not shown.
        let only = self.system.filter(|_| self.inside_one()).and_then(|i| self.campaign.systems.get(i)).map(|s| s.pos);
        if only.is_some() {
            let near = |(f, q): &(usize, Vec2)| (q.distance(p), Sel::Facility(*f));
            best = self.facility_spots.iter().map(near).filter(|(d, _)| *d < reach).min_by(|a, b| a.0.total_cmp(&b.0));
        }
        self.each_placed(def, s, |q, sel, bias, by| {
            if only.is_some_and(|o| (q[0] - o[0]).abs() >= 1.0 || (q[1] - o[1]).abs() >= 1.0) {
                return;
            }
            let d = (origin + vec2(q[0], q[1]) * s + by).distance(p) - bias;
            if d < reach && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, sel));
            }
        });
        best.map(|(_, s)| s)
    }

    /// The star system something chosen on the map lies in: a star itself, the rival's place at
    /// one, or whatever else is at a star now (a probe on station, a squadron). `None`: it is
    /// out between the stars.
    fn system_of(&self, def: &StrategyDef, sel: Sel) -> Option<usize> {
        if let Some(s) = self.place_of(sel) {
            return Some(s);
        }
        let mut at = None;
        self.each_object(def, |q, x, _| {
            if x == sel {
                at = Some(q);
            }
        });
        let at = at?;
        // At the star: so near that on the map as it is zoomed now they are one spot. (A probe
        // is sent to the point clicked, which is rarely the star's exact one.)
        let unit = self.main_view.map_or(0.0, |(_, half, _)| half[0] / self.map_half.max(1.0));
        let reach = (AT_STAR * unit).max(1.0);
        let far = |s: usize| {
            let p = self.campaign.systems[s].pos;
            (p[0] - at[0]).hypot(p[1] - at[1])
        };
        (0..self.campaign.systems.len())
            .filter(|&s| !self.campaign.systems[s].hidden && far(s) <= reach)
            .min_by(|a, b| far(*a).total_cmp(&far(*b)))
    }

    /// The system the map's closest view shows next: that of what is chosen, never one chosen
    /// earlier. With nothing chosen, the last one.
    fn star_to_open(&self, def: &StrategyDef) -> Option<usize> {
        match self.sel {
            Some(sel) if !self.inside_one() => self.system_of(def, sel),
            _ => self.system,
        }
        .filter(|&s| self.can_open(def, s))
    }

    /// The system a star or a rival place is.
    fn place_of(&self, sel: Sel) -> Option<usize> {
        match sel {
            Sel::System(s) => Some(s),
            Sel::Facility(f) => self.campaign.logistics.facilities.get(f).map(|x| x.system),
            Sel::Alien(AlienPlace::Base(k)) => self.campaign.aliens.bases.get(k).map(|b| b.system),
            Sel::Alien(AlienPlace::Outpost(k)) => self.campaign.aliens.outposts.get(k).map(|o| o.system),
            _ => None,
        }
    }

    /// A double click on the map: the player's base opens its screen, any other star its
    /// closest view. Returns whether there was something to open.
    fn look_closer(&mut self, def: &StrategyDef, sel: Sel) -> bool {
        let Some(s) = self.system_of(def, sel) else { return false };
        let own = self.campaign.bases.iter().position(|b| b.system == s && b.ship.is_none());
        if let (Some(b), Some(_)) = (own, &self.history) {
            self.act(def, Act::OpenBase(b));
            return true;
        }
        let Some(level) = self.picture_level().filter(|_| !self.inside_one() && self.can_open(def, s)) else {
            return false;
        };
        self.centre_map(self.campaign.systems[s].pos);
        (self.system, self.level) = (Some(s), level);
        true
    }

    /// Shows the point `at` (map units) in the middle of the map.
    fn centre_map(&mut self, at: [f32; 2]) {
        if !self.levels.0.is_empty() {
            // Fixed levels are drawn around `view_at`.
            self.level = self.level.min(self.levels.0.len() - 1);
            (self.view_at, self.pan) = (Some(at), Vec2::ZERO);
            return;
        }
        self.level = 0;
        let pos: Vec<[f32; 2]> = self.campaign.systems.iter().map(|s| s.pos).collect();
        // The free view is a pan from the middle of the galaxy (`map_view`): with a window
        // of no particular size, that middle is what the transform puts in its centre.
        let r = [0.0, 0.0, 100.0, 100.0];
        let (scale, off) = map_transform(&pos, r);
        self.pan = vec2(at[0], at[1]) - (vec2(50.0, 50.0) - vec2(off[0], off[1])) / scale;
    }

    /// Everything on the map that can be selected: where it is, what it is, and how many
    /// pixels it gains on its neighbours when they are equally near the cursor.
    fn each_object(&self, def: &StrategyDef, mut consider: impl FnMut([f32; 2], Sel, f32)) {
        let c = &self.campaign;
        for (i, sys) in c.systems.iter().enumerate().filter(|(_, s)| !s.hidden) {
            consider(sys.pos, Sel::System(i), 0.0);
        }
        // (First, so that their places round the star do not change as ships come and go.)
        if self.look.as_ref().is_some_and(|l| l.apart > 0.0) && !self.inside_one() {
            let known = |(f, x): &(usize, &crate::campaign::logistics::Facility)| {
                !c.systems[x.system].hidden && c.facility_known(def, *f)
            };
            for (f, x) in c.logistics.facilities.iter().enumerate().filter(known) {
                consider(c.systems[x.system].pos, Sel::Facility(f), 0.0);
            }
        }
        // Moving things win a near tie: they are smaller targets.
        for k in c.contacts.iter().filter(|k| c.in_sight(def, k)) {
            consider(k.pos, Sel::Contact(k.id), 4.0);
        }
        for (v, cv) in c.logistics.convoys.iter().enumerate() {
            consider(cv.pos, Sel::Convoy(v), 4.0);
        }
        if self.freight_mark().is_some() {
            for (n, f) in self.flights.iter().enumerate() {
                consider(f.pos, Sel::Flight(n), 4.0);
            }
        }
        for (i, sv) in c.logistics.surveys.iter().enumerate() {
            consider(sv.pos, Sel::Survey(i), 4.0);
        }
        for (i, s) in c.colonies.ships.iter().enumerate() {
            consider(s.pos, Sel::Colony(i), 4.0);
        }
        for (i, p) in c.probes.list.iter().enumerate() {
            consider(p.pos, Sel::Probe(i), 4.0);
        }
        for (k, cr) in c.craft.iter().enumerate() {
            if let Some((_, pos)) = cr.away {
                consider(pos, Sel::Craft(k), 4.0);
            }
        }
        // Capital ships under way; one lying at a star is in the star's own menu.
        for b in (0..c.bases.len()).filter(|&b| c.under_way(b)) {
            consider(c.base_pos(b), Sel::Ship(b), 4.0);
        }
        // The rival's known places win over their star (the same point).
        for (k, b) in c.aliens.bases.iter().enumerate().filter(|(_, b)| self.place_known(def, b.system)) {
            consider(c.systems[b.system].pos, Sel::Alien(AlienPlace::Base(k)), 2.0);
        }
        for (k, o) in c.aliens.outposts.iter().enumerate().filter(|(_, o)| self.place_known(def, o.system)) {
            consider(c.systems[o.system].pos, Sel::Alien(AlienPlace::Outpost(k)), 1.0);
        }
    }

    /// The map's objects as places for the focus: those inside the map's window.
    fn map_spots(&self, ui: &Ui, def: &StrategyDef, r: [f32; 4], s: f32, origin: Vec2, k: f32) {
        let centre = vec2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
        let home = self.campaign.bases.get(self.base).map(|b| Sel::System(b.system));
        self.each_placed(def, s, |q, sel, _, by| {
            let at = origin + vec2(q[0], q[1]) * s + by;
            let inside =
                if self.map_round { at.distance(centre) < r[2].min(r[3]) * 0.5 } else { widgets::contains(r, at) };
            if inside {
                let half = 9.0 * k;
                let spot = [at.x - half, at.y - half, half * 2.0, half * 2.0];
                // It starts on the selection, or at the current base.
                let start = self.sel.or(home) == Some(sel);
                ui.focus.spot_at(spot, start);
            }
        });
    }

    /// The info panel's text and actions for the selection.
    fn info(&self, def: &StrategyDef) -> (String, String, Vec<(String, Act)>) {
        let c = &self.campaign;
        let base = self.base.min(c.bases.len().saturating_sub(1));
        match self.sel {
            None => (
                "Nothing selected".into(),
                "Click a star system, a contact or a convoy on the map. Wheel zooms, right-drag pans.".into(),
                Vec::new(),
            ),
            Some(Sel::System(s)) => {
                let sys = &c.systems[s];
                let class = def
                    .star_classes
                    .iter()
                    .find(|k| k.id == sys.class)
                    .map(|k| k.id.replace('_', " "))
                    .unwrap_or(sys.class.clone());
                let mut text = if class.contains("hole") { format!("{class}.") } else { format!("{class} star.") };
                let mut acts = Vec::new();
                match c.bases.iter().position(|b| b.system == s && b.ship.is_none()) {
                    Some(b) => {
                        let bb = &c.bases[b];
                        let research = tabs::in_hand(def, bb);
                        text += &format!(" {}: {} modules; researching {research}.", bb.name, bb.modules.len());
                        if self.history.is_some() {
                            acts.push((format!("Open {}", bb.name), Act::OpenBase(b)));
                        }
                        if b != base {
                            acts.push((format!("Make {} current", bb.name), Act::SelectBase(b)));
                        }
                    }
                    None if c.base_in_reach(def, s) => {
                        let fixed = def.base_types.iter().enumerate().filter(|(_, t)| t.capital.is_none());
                        for (t, bt) in fixed {
                            let price = self.base_prices.get(t).copied().unwrap_or(bt.cost as f64);
                            acts.push((format!("Build {} ({})", bt.name, money(price)), Act::NewBase(t, s)));
                        }
                    }
                    None if self.placing => text += " Too far from our bases for a new one.",
                    None => {}
                }
                // Missions that wait are flown from the current base: its star's menu has them.
                if c.bases.get(base).is_some_and(|b| b.system == s) {
                    let all = self.assignments.iter().enumerate();
                    acts.extend(all.map(|(i, name)| (format!("Fly: {name}"), Act::Assignment(i))));
                }
                if let Some(g) =
                    def.logistics.as_ref().and_then(|l| l.trade.gate.as_ref()).filter(|g| g.system == sys.id)
                {
                    text += &format!(" {}", if c.earth_open(def) { &g.text } else { &g.lost_text });
                }
                for l in def.map.systems.iter().filter(|d| d.id == sys.id).flat_map(|d| &d.landmarks) {
                    text += &format!(" {}", l.text);
                }
                self.probes_to(def, sys.pos, &mut acts);
                self.ships_at(def, s, &mut text, &mut acts);
                if c.colonies.settled.contains(&s) {
                    text += " A colony of settlers from Earth.";
                } else if def.colony_ships.is_some() && def.habitable(&sys.id, &sys.class) {
                    text += " People could live here.";
                }
                if let Some(l) = &def.logistics {
                    if c.logistics.surveyed.get(s) == Some(&true) {
                        text += " Surveyed.";
                    } else if !c.bases.is_empty() {
                        if let Some(n) = c.survey_ships(def, base) {
                            text += &format!(" Survey ships at {}: {n}.", c.bases[base].name);
                        }
                        acts.push(("Survey".into(), Act::Survey(s)));
                    }
                    let here: Vec<String> = (0..c.logistics.facilities.len())
                        .filter(|&f| c.logistics.facilities[f].system == s && c.facility_known(def, f))
                        .map(|f| c.facility_title(l, f))
                        .collect();
                    if !here.is_empty() {
                        text += &format!(" Facilities: {}.", here.join(", "));
                    }
                    for (t, ft) in l.facility_types.iter().enumerate() {
                        if c.facility_allowed(def, t, s).is_ok() {
                            acts.push((
                                format!("Build {} ({})", ft.name, money(ft.cost as f64)),
                                Act::BuildFacility(t, s),
                            ));
                        }
                    }
                }
                (sys.name.clone(), text, acts)
            }
            Some(Sel::Contact(id)) => match c.contacts.iter().find(|k| k.id == id && c.in_sight(def, k)) {
                Some(k) => {
                    let known = k.target_base.filter(|_| c.course_known(def, k) && c.hulk(id).is_none());
                    let to = known.map(|b| format!(" Heading for {}.", c.bases[b].name)).unwrap_or_default();
                    let ready = c.craft.iter().filter(|cr| cr.base == base && cr.away.is_none()).count();
                    if c.fighting(id) {
                        (
                            def.raids[k.raid].name.clone(),
                            format!("A battle is being fought.{to} Join it to fly it yourself."),
                            vec![("Join the battle".into(), Act::JoinBattle(id))],
                        )
                    } else {
                        let after =
                            c.hulk_info(def, id).or_else(|| self.raider_info(def, id)).or_else(|| c.visitor_info(id));
                        (
                            def.raids[k.raid].name.clone(),
                            format!(
                                "{}{to} {ready} craft ready at {}.",
                                if let Some(what) = &after {
                                    what
                                } else if c.is_prison(id) {
                                    "Prisoners are held here. A rescue needs a transport, which goes along."
                                } else {
                                    "A hostile contact."
                                },
                                c.bases.get(base).map_or("-", |b| b.name.as_str())
                            ),
                            vec![("Intercept".into(), Act::Intercept(id))],
                        )
                    }
                }
                None => ("Contact lost".into(), String::new(), Vec::new()),
            },
            Some(Sel::Convoy(v)) => match c.logistics.convoys.get(v) {
                Some(x) => {
                    let (more, acts) = self.threat_info(x.raider, x.condition);
                    (self.ship_name(def, x), self.convoy_text(def, x) + &more, acts)
                }
                None => ("Convoy arrived".into(), String::new(), Vec::new()),
            },
            Some(Sel::Flight(n)) => match self.flights.get(n) {
                Some(f) => (self.flight_name(def, f), self.flight_text(def, f), Vec::new()),
                None => ("Freighter arrived".into(), String::new(), Vec::new()),
            },
            Some(Sel::Colony(i)) => match c.colonies.ships.get(i) {
                Some(s) => {
                    let to = &c.systems[s.system].name;
                    let (more, acts) = self.threat_info(s.raider, s.condition);
                    (s.name.clone(), format!("A colony ship from Earth, bound for {to}.{more}"), acts)
                }
                None => ("Colony ship arrived".into(), String::new(), Vec::new()),
            },
            Some(Sel::Probe(p)) => self.probe_info(def, p),
            Some(Sel::Facility(f)) => self.facility_info(def, f),
            Some(Sel::Survey(i)) => {
                let ship = c.logistics.surveys.get(i);
                let (more, acts) = ship.map_or_else(Default::default, |x| self.threat_info(x.raider, x.condition));
                let doing = ship.map_or(String::new(), |x| match x.returning {
                    true => format!("On its way home from {}.", c.systems[x.system].name),
                    false => format!("On its way to survey {}.", c.systems[x.system].name),
                });
                ("Survey ship".into(), doing + &more, acts)
            }
            Some(Sel::Craft(k)) => match c.craft.get(k) {
                Some(_) => self.squadron_info(def, k),
                None => ("Craft".into(), String::new(), Vec::new()),
            },
            Some(Sel::Ship(b)) => self.ship_info(def, b.min(c.bases.len().saturating_sub(1))),
            // The rival's place: attack it with the current base's ready craft (#142).
            Some(Sel::Alien(place)) => {
                let (what, sys) = match place {
                    AlienPlace::Base(k) => (&def.words.rival_base, c.aliens.bases.get(k).map(|b| b.system)),
                    AlienPlace::Outpost(k) => (&def.words.rival_outpost, c.aliens.outposts.get(k).map(|o| o.system)),
                };
                match sys {
                    Some(s) => {
                        let ready = c.craft.iter().filter(|cr| cr.base == base && cr.away.is_none()).count();
                        (
                            what.clone(),
                            format!(
                                "{} {ready} craft ready at {}.",
                                fill(&def.words.rival_place, "system", &c.systems[s].name),
                                c.bases.get(base).map_or("-", |b| b.name.as_str())
                            ),
                            vec![("Attack".into(), Act::Attack(place))],
                        )
                    }
                    None => ("Gone".into(), String::new(), Vec::new()),
                }
            }
        }
    }

    /// What a click on the map does, at `point` (map units) on `found`: it answers what the map
    /// was asked for, else it chooses the thing. `double`: the second of two clicks. `true`:
    /// the frame is done.
    fn map_answer(
        &mut self,
        def: &StrategyDef,
        point: [f32; 2],
        found: Option<Sel>,
        double: bool,
        set_mode: bool,
    ) -> bool {
        if self.answer_on_map(def, point, found) {
            return true;
        }
        if self.redirecting.is_some() {
            self.redirect_to(def, point, found);
            return true;
        }
        if self.placing && set_mode && !def.map.box_clicks && self.site_chosen(def, found) {
            return true;
        }
        let Some(sel) = found else { return false };
        // A second click on the selected contact or rival place acts on it —
        // intercept, join its battle, or attack (screens without an info
        // panel, the CSD).
        // On a screen set without an info panel the object's menu opens;
        // so it does on the first click while choosing a base's site.
        let boxes = def.map.box_clicks;
        let site = self.placing && matches!(sel, Sel::System(_))
            || boxes && self.sailing.is_none() && matches!(sel, Sel::Craft(_));
        let again = self.sel == Some(sel);
        self.sel = Some(sel);
        let plain = self.sailing.is_none() && !self.placing;
        let own = self.system_of(def, sel).filter(|_| matches!(sel, Sel::System(_)));
        let own = own.is_some_and(|s| self.campaign.bases.iter().any(|b| b.system == s));
        let closer = own || !boxes;
        if double && again && plain && set_mode && closer && self.look_closer(def, sel) {
            return true;
        }
        if self.sailing.is_some() {
            self.sail_to(def, sel);
        } else if set_mode && (again || site) {
            if let Some(s) = self.system_of(def, sel) {
                self.system = Some(s);
            }
            self.price_bases(def);
            // (A facility's box says how it stands, orders or none.)
            if self.info(def).2.is_empty() && !matches!(sel, Sel::Facility(_)) {
                self.say("Nothing to order there");
            } else {
                self.menu_open = true;
                return true;
            }
        } else if again && matches!(sel, Sel::Contact(_) | Sel::Alien(_)) {
            if let Some(a) = self.info(def).2.first().map(|(_, a)| *a) {
                self.act(def, a);
            }
        }
        if let Some(sys) = self.system_of(def, sel) {
            self.system = Some(sys);
            // Fixed levels: the system is centred. Its picture (level 2) is
            // the wheel's or the view knob's next step.
            if !boxes && !self.levels.0.is_empty() && self.level < self.levels.0.len() {
                self.view_at = Some(self.campaign.systems[sys].pos);
                self.pan = Vec2::ZERO;
            }
            // Its base becomes the current one, unless that is a ship lying there
            // or one being given orders.
            let bases = &self.campaign.bases;
            let ship = bases.get(self.base).is_some_and(|b| b.ship.is_some());
            if let Some(b) = bases.iter().position(|b| b.system == sys && b.ship.is_none()) {
                if !ship {
                    self.base = b;
                }
            }
        }
        false
    }

    /// One frame: input, time, drawing.
    pub fn frame(&mut self, ctx: &mut AppContext) -> Next {
        if let Some(reference) = self.pending_video.take() {
            return Next::Video { reference };
        }
        {
            let set = (!ctx.content.rules.music.is_empty()).then_some(0);
            // Tenser music while an enemy is on the map, if the campaign has any.
            let enemies = ctx.content.rules.strategy.as_ref().is_some_and(|d| self.campaign.enemy_in_sight(d));
            let state = ctx
                .content
                .rules
                .music
                .first()
                .map_or("strategy", |m| crate::content::music::strategy_state(m, enemies));
            ctx.music.frame(&ctx.sounds, &ctx.content.rules, set, state, get_time());
        }
        super::console_idle(ctx, "campaign");
        // (Borrowed from `ctx`, which this screen does not otherwise change: the campaign
        // lives in `self`, so the two borrows never overlap.)
        let Some(def) = ctx.content.rules.strategy.as_ref() else { return Next::Launcher };
        let input = ctx.input;
        if self.faces.is_empty() {
            self.faces = relations::faces(&ctx.content, def);
        }
        let missions = &ctx.content.rules.missions;
        let name = |id: &String| missions.iter().find(|m| &m.id == id).map_or(id.clone(), |m| m.name.clone());
        if self.assignments.len() != self.campaign.story.assignments.len() {
            self.assignments = self.campaign.story.assignments.iter().map(name).collect();
        }
        self.fleet_tabs = def.base_types.iter().any(|t| t.capital.is_some());
        // The next notice in line.
        if self.banner.is_none() {
            if let Some((text, kind, contact)) = self.waiting.pop_front() {
                (self.banner, self.banner_kind, self.sighted) = (Some(text), kind, contact);
            }
        }
        // Notices raised outside the clock (a debrief's change of stance), one at a time.
        if self.banner.is_none() && !self.campaign.notices.is_empty() {
            self.banner = Some(self.campaign.notices.remove(0));
            if def.clock.notices == NoticeClock::Drop {
                self.speed = def.clock.on_event;
            }
        }
        self.follow_removed();
        // A dismantled base may have been the current one.
        self.base = self.base.min(self.campaign.bases.len().saturating_sub(1));
        // A convoy or survey ship under attack waits (`held`) for the player's answer. Asking
        // the campaign, rather than remembering the event, finds those of a loaded save and
        // the second of two in the same hour. One being flown or briefed is not asked again.
        if self.flying.is_none() {
            let l = &self.campaign.logistics;
            self.convoy = l.convoys.iter().position(|v| v.held && v.raider.is_none());
            self.survey = l.surveys.iter().position(|v| v.held && v.raider.is_none());
            self.colony = self.campaign.colonies.ships.iter().position(|v| v.held && v.raider.is_none());
        }
        self.tell_next();
        let prompting = self.card.is_some()
            || self.battle.is_some()
            || self.ending.is_some()
            || self.choice.is_some()
            || self.offer.is_some()
            || (!self.defending()
                && (self.convoy.is_some()
                    || self.strike.is_some()
                    || self.survey.is_some()
                    || self.colony.is_some()
                    || self.invited()))
            || self.saving.is_some()
            || self.game_menu
            || self.menu_open
            || self.popup.is_some()
            || !self.lost.is_empty()
            // (A waiting mission chosen from the star's menu starts from there too.)
            || self.departing.is_some()
            || self.naming.is_some()
            || self.confirm.is_some()
            || self.banner.is_some()
            || self.reports.waiting();
        // While a prompt is up, the screen underneath takes no input.
        let over_box = self.over_site_box(&ctx.ui, input.mouse);
        let live = if prompting || over_box { Input::default() } else { input };
        self.reading = self.reports.lets_read(&ctx.ui, input.mouse).then_some(Input {
            mouse: input.mouse,
            clicked: input.clicked,
            released: input.released,
            down: input.down,
            wheel: input.wheel,
            fingers: input.fingers,
            ..Input::default()
        });
        clear_background(ctx.ui.colour("background"));
        // The campaign's original-style screens (Stage 6.9), or the testbed's single
        // screen (also the fallback, and Ctrl+T's switch).
        let set_mode = ctx.content.rules.strategy_screen.is_some() && !self.testbed;
        let waited = self.waiting_for().is_some();
        let (map, k, mut next) =
            if set_mode { self.draw_set(ctx, def, &live) } else { self.draw_grid(ctx, def, &live) };
        self.open_looked_up(ctx, def);
        if set_mode {
            // (`renderer` and `content` are separate fields, so one can be borrowed mutably
            // while the other is read.)
            self.spots =
                view3d::draw(&mut ctx.renderer, &ctx.content, &self.views, screen_height(), screen_dpi_scale());
        }
        // Leaving the map takes back a question put to it: the answer must not surprise the
        // player when they come back much later. (`waited`: not in the frame that asks it.)
        if waited && map[2] <= 0.0 && self.stop_asking() {
            self.say("Order cancelled: nothing was launched");
        }
        let ui = &ctx.ui;
        // A passing message first; then what the map waits for, for as long as it does.
        let passing = self.flash.clone().filter(|(_, until)| get_time() < *until);
        let shown = passing.or_else(|| Some((self.waiting_for()?, f64::MAX)));
        if let Some((t, until)) = &shown {
            // On the campaign's own screens, in the skin's font and panel.
            if get_time() < *until && set_mode && caption::strip(ui, t) {
            } else if get_time() < *until && map[2] > 0.0 {
                ui.text_in(t, map[0] + 12.0, map[1] + map[3] - 12.0, 18.0 * k, YELLOW);
            } else if get_time() < *until {
                // A screen without a map: a strip across the foot of the window.
                let size = 11.0 * k;
                let (w, h) = (ui.measure(t, size) + 24.0 * k, size * 1.9);
                let (x, y) = ((screen_width() - w) * 0.5, screen_height() - h - 6.0 * k);
                ui.panel(x, y, w, h);
                ui.text_in(t, x + 12.0 * k, y + h * 0.5 + size * 0.35, size, ui.colour("accent"));
            }
        }
        // A prompt opening plays the box's sound once (the original's MsgBoxOpen).
        if prompting && !self.prompt_up && self.popup.is_none() {
            play_ui(ctx, None, ctx.ui.skin.sounds.box_open.as_deref());
        }
        self.prompt_up = prompting;
        if prompting {
            if let Some(n) = self.prompts(ctx, def, &input) {
                // A battle waits on the briefing screen, if there is one.
                return self.brief(&ctx.content.rules, def, n);
            }
        }

        // --- Map input: select, zoom, pan ------------------------------------------
        let (s, origin) = self.map_view(map);
        if self.placing && !prompting {
            self.site_box(ctx, def, &input);
        }
        if !prompting && !over_box {
            if widgets::contains(map, input.mouse) {
                // A trackpad moves the map and pinches; a wheel, the pad and the keys zoom.
                if input.fingers.is_some() {
                    self.touch_map(def, map, &input);
                } else if input.wheel != 0.0 {
                    self.zoom_step(def, map, input.mouse, input.wheel);
                }
                if input.clicked {
                    let now = get_time();
                    let double = now - self.map_click.1 < 0.4 && input.mouse.distance(self.map_click.0) < 8.0;
                    self.map_click = (input.mouse, if double { f64::MIN } else { now });
                    let point = (input.mouse - origin) / s;
                    // Several things under the pointer: their names to choose from.
                    if def.map.name_list && !double {
                        let there = self.all_at(def, input.mouse, s, origin);
                        if there.len() > 1 {
                            self.list_names(def, input.mouse, point.into(), &there);
                            return Next::Stay;
                        }
                    }
                    // The second click of two means what the first chose.
                    let found = match self.sel.filter(|_| double) {
                        Some(sel) => Some(sel),
                        None => self.pick(def, input.mouse, s, origin, 22.0),
                    };
                    // Inside one system (the last fixed level) empty space means that system.
                    let inside_one = self.inside_one();
                    let found = found.or(self.system.filter(|_| inside_one).map(Sel::System));
                    if self.map_answer(def, point.into(), found, double, set_mode) {
                        return Next::Stay;
                    }
                }
            }
            // The right stick, or Shift and the arrows, move the map. (The triggers and Page Up
            // and Down come as the wheel.)
            if map[2] > 0.0 {
                self.pan += input.pan / s;
            }
            let dragging = is_mouse_button_down(MouseButton::Right) || is_mouse_button_down(MouseButton::Middle);
            match (dragging, self.drag) {
                (true, Some(last)) => {
                    self.pan -= (input.mouse - last) / s;
                    self.drag = Some(input.mouse);
                }
                (true, None) if widgets::contains(map, input.mouse) => self.drag = Some(input.mouse),
                (false, _) => self.drag = None,
                _ => {}
            }
            next = next.or_else(|| self.keys(ctx, def));
        }
        if let Some(n) = next {
            return n;
        }

        // --- Time ---------------------------------------------------------------
        // Game hours this frame: the speed's rate times the frame's real seconds (capped,
        // so a stalled frame does not jump the campaign ahead).
        let rate = def.clock.speeds.get(self.speed).copied().unwrap_or(0.0);
        let dt = rate * get_frame_time().min(0.1) as f64;
        // A screen of the set that holds the clock (the original: every screen but the
        // CSD) stops it while it is on top; the testbed layout never does.
        // So does an order waiting for its place on the map.
        let held = self.screen_holds_clock && set_mode || self.redirecting.is_some();
        if dt > 0.0 && !prompting && !held {
            // The clock-driven animations (the dial's globe) move with it.
            self.clock_seconds += get_frame_time().min(0.1) as f64;
            let mut video: Option<String> = None;
            let mut cutscene: Option<String> = None;
            let probe = self.chosen_probe();
            let events = self.campaign.advance(def, dt);
            self.keep_probe(probe);
            self.follow_removed();
            // (A base may have fallen: the one on show must still be there.)
            self.base = self.base.min(self.campaign.bases.len().saturating_sub(1));
            // A contact that has gone out of sight is no longer chosen.
            if let Some(Sel::Contact(id)) = self.sel {
                let c = &self.campaign;
                if !c.contacts.iter().any(|x| x.id == id && c.in_sight(def, x)) {
                    self.sel = None;
                }
            }
            // Whether this step has already told something: a prompt that opens in the same
            // step takes the place of the notice that announced it, and of no other.
            let mut told_now = false;
            for e in events {
                // A notice drops the clock unless the campaign keeps it or asks (RQ-S-18);
                // every other event (a battle, a choice …) drops it.
                // A report's own buttons say what becomes of the clock.
                let asks = match &e {
                    Event::Report(_) | Event::Learnt { .. } => true,
                    Event::Sighted { .. } | Event::Lost { .. } => true,
                    Event::Notice(_, kind) => report::boxed(ctx, *kind) || def.clock.notices != NoticeClock::Drop,
                    _ => false,
                };
                if !asks {
                    self.speed = def.clock.on_event;
                }
                match e {
                    Event::Report(r) => {
                        if r.topic.is_some() {
                            ctx.music.stinger(&ctx.sounds, &ctx.content.rules, "good");
                        }
                        self.reports.add(r);
                    }
                    Event::Notice(t, kind) if report::boxed(ctx, kind) => self.box_notice(ctx, def, kind, t),
                    Event::Notice(t, kind) => {
                        if kind == NoticeKind::ResearchComplete {
                            ctx.music.stinger(&ctx.sounds, &ctx.content.rules, "good");
                        }
                        self.tell(t, kind);
                        told_now = true;
                    }
                    Event::Learnt { topic, entry } => {
                        let known = self.campaign.known[topic].then_some(Page::Topic(topic));
                        self.reports.leads_to(known.or(entry.map(Page::Entry)));
                    }
                    Event::Sighted { contact } => self.sighted_next = Some(contact),
                    Event::Lost { contact, craft } => {
                        let raid = self.campaign.contacts.iter().find(|x| x.id == contact).map(|x| x.raid);
                        self.lost.push_back((craft, raid.map_or(String::new(), |r| def.raids[r].name.clone())));
                    }
                    Event::Battle { contact } => {
                        if std::mem::take(&mut told_now) {
                            self.untell();
                        }
                        self.battle = Some(contact);
                        self.sel = Some(Sel::Contact(contact));
                    }
                    // The prompt comes from the convoy itself (`prompt_held`).
                    Event::Convoy { .. } if std::mem::take(&mut told_now) => self.untell(),
                    Event::Choice { .. } | Event::Mission { .. } => {
                        if std::mem::take(&mut told_now) {
                            self.untell();
                        }
                        self.told.push_back(e);
                    }
                    Event::Ending { ending } => {
                        if std::mem::take(&mut told_now) {
                            self.untell();
                        }
                        self.ending = Some(ending);
                        let mood = if def.story.endings[ending].victory { "good" } else { "bad" };
                        ctx.music.stinger(&ctx.sounds, &ctx.content.rules, mood);
                        // The ending's own film first, then its text.
                        video = video.or_else(|| def.story.endings[ending].video.clone());
                    }
                    Event::Card { .. } => self.told.push_back(e),
                    Event::Video { reference } => video = Some(reference),
                    Event::Cutscene { id } => cutscene = Some(id),
                    Event::Strike { facility } => {
                        if std::mem::take(&mut told_now) {
                            self.untell();
                        }
                        self.strike = Some(facility);
                    }
                    Event::Survey { .. } | Event::Colony { .. } if std::mem::take(&mut told_now) => self.untell(),
                    Event::Convoy { .. } | Event::Survey { .. } | Event::Colony { .. } => {}
                    // (So does this one, from the campaign's state.)
                    Event::Invitation => {}
                }
            }
            // A video takes the whole screen; the campaign waits here.
            if let Some(reference) = video {
                return Next::Video { reference };
            }
            if let Some(id) = cutscene {
                return Next::Cutscene { id };
            }
        }
        Next::Stay
    }

    /// The craft this screen remembers by their place in the list, after some were lost (in an
    /// off-screen battle, with a dismantled base) and the others moved up.
    fn follow_removed(&mut self) {
        // Facilities too.
        let gone = std::mem::take(&mut self.campaign.removed_facilities);
        let place = |f: usize| crate::campaign::follow_craft(f, &gone);
        self.shipping.follow(place);
        self.strike = self.strike.and_then(place);
        if let Some(Sel::Facility(f)) = self.sel {
            self.sel = place(f).map(Sel::Facility);
        }
        let removed = std::mem::take(&mut self.campaign.removed_craft);
        if removed.is_empty() {
            return;
        }
        let now = |k: usize| crate::campaign::follow_craft(k, &removed);
        self.craft = now(self.craft).unwrap_or(0);
        self.picked = self.picked.iter().filter_map(|&k| now(k)).collect();
        self.redirecting = self.redirecting.and_then(now);
        self.lost = std::mem::take(&mut self.lost).into_iter().filter_map(|(k, t)| Some((now(k)?, t))).collect();
        let left = |t: Vec<usize>| t.into_iter().filter_map(now).collect::<Vec<_>>();
        self.targeting = self.targeting.take().map(left).filter(|t| !t.is_empty());
        self.flying_craft = self.flying_craft.and_then(now);
        if let Some(Sel::Craft(k)) = self.sel {
            self.sel = now(k).map(Sel::Craft);
        }
    }

    /// Whether the keyboard and the pad move a focus over this screen: on a pack's screen
    /// set, but not on the testbed's layout, which has keys of its own.
    pub fn has_focus(&self, ctx: &AppContext) -> bool {
        ctx.content.rules.strategy_screen.is_some() && !self.testbed
    }

    /// Whether a name is being typed, so that letters are text.
    pub fn typing(&self) -> bool {
        self.naming.is_some()
    }

    /// The keyboard: time, panels, rows, save, leave, and the testbed cheats.
    fn keys(&mut self, ctx: &AppContext, def: &StrategyDef) -> Option<Next> {
        // On a screen set: Escape leaves the screen (a briefing: back to its prompt), and
        // only the first screen leaves the campaign. Enter answers a briefing.
        let set = self.has_focus(ctx);
        let input = ctx.input;
        if input.enter && set && self.briefing.is_some() {
            return self.launch();
        }
        // Esc closes an open drop-down before anything else.
        if input.escape && self.dropdown.take().is_some() {
            return Some(Next::Stay);
        }
        // Then it calls off what the map is waiting for a click for.
        if input.escape && self.stop_asking() {
            self.say("Cancelled");
            return Some(Next::Stay);
        }
        if input.escape
            && set
            && (self.abort() || self.cancel_mission() || self.history.as_mut().is_some_and(|h| h.back()))
        {
            return Some(Next::Stay);
        }
        if input.traffic {
            self.traffic = !self.traffic;
        }
        if input.leave && set {
            self.game_menu = true;
            return Some(Next::Stay);
        }
        if input.leave {
            let _ = self.save(ctx);
            return Some(Next::Menu);
        }
        if is_key_pressed(KeyCode::Space) {
            let clock = &def.clock;
            self.speed = if self.speed == clock.on_event { clock.run } else { clock.on_event };
        }
        // The number keys pick speeds from `clock.first_key` (by default the one after the
        // event speed: with a pause first, 1 is the first running speed).
        let keys = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6];
        for (k, key) in keys.into_iter().enumerate() {
            let speed = def.clock.first_key + k;
            if is_key_pressed(key) && speed < def.clock.speeds.len() {
                self.speed = speed;
            }
        }
        // The game menu, from any strategy screen.
        if is_key_pressed(KeyCode::F10) {
            self.game_menu = true;
            return Some(Next::Stay);
        }
        if is_key_pressed(KeyCode::F5) {
            match self.save(ctx) {
                Ok(p) => self.say(format!("Saved to {}", p.display())),
                Err(e) => self.say(format!("Save failed: {e}")),
            }
        }
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        // On a screen set Tab and the arrows move the focus (`app::focus`).
        if is_key_pressed(KeyCode::Tab) && !set {
            let tabs = self.tabs();
            let i = tabs.iter().position(|t| *t == self.tab).unwrap_or(0);
            let n = tabs.len();
            self.open(tabs[if shift { (i + n - 1) % n } else { (i + 1) % n }]);
        }
        if is_key_pressed(KeyCode::Right) && !set {
            self.base = self.campaign.next_workplace(def, self.base, 1);
        }
        if is_key_pressed(KeyCode::Left) && !set {
            self.base = self.campaign.next_workplace(def, self.base, -1);
        }
        // (A screen set's lists build their own rows when they are drawn.)
        let rows = if set { Vec::new() } else { self.rows(def) };
        let visible = 8;
        if is_key_pressed(KeyCode::Down) && !set {
            self.list.step(1, rows.len(), visible);
        }
        if is_key_pressed(KeyCode::Up) && !set {
            self.list.step(-1, rows.len(), visible);
        }
        // (On a screen set Enter presses the focus; this list may not even be showing.)
        if input.enter && !set {
            if let Some(a) = rows.get(self.list.selected).and_then(Row::default_act) {
                self.act(def, a);
            }
        }
        // Testbed cheats (Ctrl+…): the original's payday, knowitall and quickbase, and
        // jump to battle with the selected contact.
        let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        // Ctrl+T: the testbed's single-screen layout, and back.
        if ctrl && is_key_pressed(KeyCode::T) {
            self.testbed = !self.testbed;
        }
        if ctrl && is_key_pressed(KeyCode::D) {
            self.debug = !self.debug;
            if self.debug {
                self.open(Tab::Debug);
            } else if self.tab == Tab::Debug {
                self.open(Tab::Bases);
            }
        }
        if ctrl && is_key_pressed(KeyCode::M) {
            self.campaign.cheat_payday();
            self.say("Cheat: payday");
        }
        if ctrl && is_key_pressed(KeyCode::K) {
            self.campaign.cheat_knowitall();
            self.say("Cheat: knowitall");
        }
        if ctrl && is_key_pressed(KeyCode::B) {
            self.campaign.cheat_quickbase();
            self.say("Cheat: quickbase");
        }
        if ctrl && is_key_pressed(KeyCode::J) {
            let picked = match self.sel {
                Some(Sel::Contact(id)) => Some(id),
                _ => rows.get(self.list.selected).and_then(|r| match r.acts.first() {
                    Some((_, Act::Intercept(id))) => Some(*id),
                    _ => None,
                }),
            };
            match picked {
                Some(id) => match self.campaign.cheat_jump(id) {
                    Ok(_) => self.battle = Some(id),
                    Err(e) => self.say(e),
                },
                None => self.say("Select a contact first"),
            }
        }
        None
    }

    /// The panels to choose from: the debugger when it is on, the ships' in a campaign with ships.
    fn tabs(&self) -> Vec<Tab> {
        let shown = |t: &Tab| match t {
            Tab::Debug => self.debug,
            Tab::Fleet | Tab::Refit | Tab::Wings => self.fleet_tabs,
            _ => true,
        };
        Tab::ALL.into_iter().filter(shown).collect()
    }

    /// Opens a panel.
    fn open(&mut self, tab: Tab) {
        self.tab = tab;
        self.list = ListView::default();
    }

    /// The testbed's single-screen layout (`screens.starmap`, stretched to the window):
    /// top bar, map, panel buttons, info and the panel. The map's rectangle, the text
    /// scale and a request to leave.
    fn draw_grid(&mut self, ctx: &AppContext, def: &StrategyDef, live: &Input) -> ([f32; 4], f32, Option<Next>) {
        self.art = false;
        self.map_round = false;
        self.levels.0.clear();
        self.marker_tex = [const { None }; 7];
        let layout_def = ctx
            .content
            .rules
            .screens
            .iter()
            .find(|s| s.id == "starmap")
            .cloned()
            .unwrap_or_else(crate::content::screens::default_starmap);
        let (w, h) = (screen_width(), screen_height());
        // Unlike a cockpit, this screen fills the window: the design space stretches to
        // it, and text scales by the smaller of the two stretches.
        let (sx, sy) = (w / layout_def.design[0], h / layout_def.design[1]);
        let place = |name: &str| {
            let r = layout_def.widget(name).unwrap_or_default();
            [r[0] * sx, r[1] * sy, r[2] * sx, r[3] * sy]
        };
        let (top, map, nav, info_r, panel) = (place("top"), place("map"), place("nav"), place("info"), place("panel"));
        let k = sx.min(sy).max(0.5);
        if let Some(img) = &layout_def.background {
            if let Some(tex) = self.image(ctx, img, layout_def.pack) {
                draw_texture_ex(
                    &tex,
                    0.0,
                    0.0,
                    WHITE,
                    DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() },
                );
            }
        }
        let (s, origin) = self.map_view(map);
        // The map's hover labels (`widgets.map.labels`), placed in the screen's pixels
        // scaled by the text scale `k` (this layout stretches, so no single design space).
        let screen_px = crate::hud::Layout { scale: k, offset: Vec2::ZERO, design: vec2(w / k, h / k) };
        self.map_labels = layout_def
            .items
            .iter()
            .find(|wd| wd.name == "map")
            .and_then(|wd| wd.labels.clone())
            .filter(|l| l.font.as_deref().and_then(|f| ctx.ui.sheet(f)).is_some())
            .map(|l| (l, screen_px));
        let icons = self.star_icons(ctx, def);
        self.campaign.freighters_in_flight_into(def, &mut self.flights);
        self.draw_map(&ctx.ui, def, map, s, origin, k, &icons);
        let next = self.draw_top(ctx, def, top, live, k);
        let ui = &ctx.ui;
        self.draw_nav(ui, nav, live, k);
        if let Some(a) = self.draw_info(ui, def, info_r, live, k) {
            self.act(def, a);
        }
        if let Some(a) = self.draw_panel(ui, def, panel, live, k) {
            self.act(def, a);
        }
        (map, k, next)
    }

    /// An image by asset reference, loaded once and kept (`None`: it failed to load,
    /// reported once).
    fn image(&mut self, ctx: &AppContext, reference: &str, pack: usize) -> Option<Texture2D> {
        self.image_keyed(ctx, reference, pack, false)
    }

    /// An image, optionally keyed by its corner colour (the original's button sprites,
    /// such as the scroll arrows, carry their key colour in their corners).
    fn image_keyed(&mut self, ctx: &AppContext, reference: &str, pack: usize, key: bool) -> Option<Texture2D> {
        self.images.get(ctx, reference, pack, key)
    }

    /// The design size of the screen on top: what `--click`'s points are measured in.
    pub fn design(&self, ctx: &AppContext) -> [f32; 2] {
        let rules = &ctx.content.rules;
        let shown = self.history.as_ref().map(|h| h.top()).or(rules.strategy_screen.as_deref());
        rules.screens.iter().find(|s| Some(s.id.as_str()) == shown).map_or([1280.0, 720.0], |s| s.design)
    }

    /// What a 3D view shows: the current base (`base`), or what the screen's list has
    /// selected (`selected`): a craft, a hull, a module, or a topic's own subject.
    fn view_subject(
        &self,
        rules: &crate::content::rules::Ruleset,
        def: &StrategyDef,
        source: &str,
    ) -> Option<view3d::Subject> {
        let c = &self.campaign;
        let base = c.bases.get(self.base)?;
        let base_type = &def.base_types[base.base_type];
        if source == "base" {
            return view3d::base_subject(
                rules,
                base_type,
                &def.modules,
                &base.modules,
                c.hours,
                self.overlay,
                // (An upgrade needs no free place, so none is offered.)
                self.module_placed(def).filter(|_| !self.placing_upgrade(def)),
                // The module the list has selected: the row is about it.
                match self.focus {
                    Some(Act::Dismantle(m) | Act::Repair(m)) => Some(m),
                    _ => None,
                },
                base.ready_at,
            );
        }
        let hull = |h: usize| def.hulls[h].id.as_str();
        if source == "craft" {
            return rules.ship_id(hull(c.craft[self.chosen_craft()?].hull)).map(view3d::Subject::Class);
        }
        let module = |m: usize| base_type.view.as_ref().and_then(|v| v.class_of(&def.modules[m]));
        if let Some(class) = self.shows.as_ref().filter(|_| source != "topic") {
            return view3d::Subject::named(rules, class);
        }
        let focus = if source == "topic" { Act::Research(self.lab.topic?) } else { self.focus? };
        let class = match focus {
            Act::AssignPilot(k) | Act::FitBest(k) => hull(c.craft.get(k)?.hull),
            Act::Buy(Product::Hull(h), _) | Act::Make(Product::Hull(h), _) => hull(h),
            // (A ship's module is shown as it stands on a ship.)
            Act::Build(m) => module(m).filter(|c| *c != "none")?,
            Act::Dismantle(m) | Act::Repair(m) => module(base.modules.get(m)?.module)?,
            Act::Research(t) => {
                let topic = &def.research[t];
                let unlocked = topic.unlocks.iter().find_map(|u| u.strip_prefix("hulls."));
                topic.shows.as_deref().or(unlocked)?
            }
            _ => return None,
        };
        view3d::Subject::named(rules, class)
    }

    /// A line about the outpost chosen in the outpost report (`outpost_place` …); empty while
    /// there is none.
    fn outpost_value(&self, def: &StrategyDef, name: &str) -> String {
        let (c, w) = (&self.campaign, &def.words);
        let Some(o) = c.outposts.get(self.list.selected) else { return String::new() };
        let number = |text: &str, n: f32| text.replacen("%d", &format!("{n:.0}"), 1).replace("%%", "%");
        let up = o.stands(c.hours);
        match name {
            "outpost_place" => {
                let owner = c.outpost_owner(def, o.system);
                w.outpost_place.replacen("%s", &owner, 1).replacen("%s", &c.systems[o.system].name, 1)
            }
            "outpost_platforms" if !up => w.outpost_gone.clone(),
            _ if !up => String::new(),
            "outpost_platforms" => {
                let working = (0..o.opps.len()).filter(|&k| o.platform_stands(k, c.hours)).count();
                number(&w.outpost_platforms, working as f32)
            }
            // (Nothing wears an outpost down between raids: it stands whole, or not at all.)
            "outpost_shields" => number(&w.outpost_shields, 100.0),
            "outpost_hull" => number(&w.outpost_hull, 100.0),
            _ => {
                let staff = def.manufacture.as_ref().map_or(0.0, |m| {
                    let working = (0..o.opps.len()).filter(|&k| o.platform_stands(k, c.hours)).count();
                    m.per_outpost + m.per_opp * working as f32
                });
                number(&w.outpost_staff, staff)
            }
        }
    }

    /// A named value for a `value` widget.
    fn value(&self, def: &StrategyDef, name: &str) -> String {
        let c = &self.campaign;
        let date = c.date(def);
        match name {
            "date" => date.to_string(),
            // The original's readouts: SATURDAY, and JAN 01, 2067.
            "weekday" => ["MONDAY", "TUESDAY", "WEDNESDAY", "THURSDAY", "FRIDAY", "SATURDAY", "SUNDAY"]
                [date.weekday() as usize % 7]
                .to_string(),
            "date_long" => {
                const M: [&str; 12] =
                    ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
                format!("{} {:02}, {}", M[(date.month as usize + 11) % 12], date.day, date.year)
            }
            "time" => {
                let h = c.hours.rem_euclid(24.0);
                format!("{:02}:{:02}:{:02}", h as u32, (h.fract() * 60.0) as u32, ((h * 3600.0) % 60.0) as u32)
            }
            "money" | "funds" => format!("${}", money(c.money)),
            "score" => format!("{:.0}", c.score),
            "base" => c.bases.get(self.base).map(|b| b.name.clone()).unwrap_or_default(),
            // The current base's hull (RQ-S-16): "HULL 5,400 / 6,000"; empty without one.
            "base_hull" => c
                .bases
                .get(self.base)
                .map(|b| (b.hull, def.base_types[b.base_type].hull))
                .filter(|(_, max)| *max > 0.0)
                .map(|(h, max)| format!("HULL {} / {}", money(h as f64), money(max as f64)))
                .unwrap_or_default(),
            // The reports' month: "TO DATE" or "MAR 2084".
            "period" => match self.period.month(c.history.len()) {
                None => "TO DATE".into(),
                Some(m) => {
                    let first = def.start.date.month.max(1) as usize - 1 + m;
                    let name = MONTHS[first % 12].to_uppercase();
                    format!("{name} {}", def.start.date.year + (first / 12) as i32)
                }
            },
            "order_total" => format!("${}", money(self.order_total(def))),
            "order_size" => {
                let size = self.order_size(def);
                // Small things: 0.2 is not "0".
                if (size - size.round()).abs() < 0.05 {
                    format!("{size:.0}")
                } else {
                    format!("{size:.1}")
                }
            }
            "origin" | "destination" | "distance" | "arrival" | "carrier" | "carrier_kind"
                if crate::campaign::haulage::carriers(def).is_some() =>
            {
                self.shipping_value(def, name).unwrap_or_default()
            }
            "destination" if self.destination(def) != self.base => c.bases[self.destination(def)].name.clone(),
            "destination" => String::new(),
            "origin" => c.bases.get(self.base).map(|b| b.name.clone()).unwrap_or_default(),
            // The current base's store: used of its capacity ("no limit" without one).
            "store" if self.base < c.bases.len() => match c.storage(def, self.base) {
                (Some(cap), used) => format!("{used:.0} / {cap:.0}"),
                (None, used) => format!("{used:.0}"),
            },
            "category" => self.category_name.clone(),
            "target" | "chosen" | "you_fly" => self.launch_value(def, name).unwrap_or_default(),
            "mission" => self.briefing.as_ref().map(|b| b.title.clone()).unwrap_or_default(),
            "briefing" => self.briefing.as_ref().map(|b| b.text.clone()).unwrap_or_default(),
            "result" => self.debriefing.result.clone(),
            "debriefing" => self.debriefing.text.clone(),
            "debriefing_story" => self.debriefing.story.clone(),
            "craft" => self.chosen_craft().map(|k| c.craft[k].name.clone()).unwrap_or_default(),
            "craft_pilot" => self
                .chosen_craft()
                .and_then(|k| c.pilots.iter().find(|p| p.craft == Some(k)))
                .map(|p| p.name.clone())
                .unwrap_or_default(),
            "speed" => def.clock.labels.get(self.speed).cloned().unwrap_or_default(),
            "selection" => self.info(def).0,
            "outpost_place" | "outpost_platforms" | "outpost_shields" | "outpost_hull" | "outpost_staff" => {
                self.outpost_value(def, name)
            }
            "hover" => self.under_mouse.get().map(|s| self.name_of(def, s)).unwrap_or_default(),
            // (For a widget that is only its `fill` and `line`.)
            "none" => String::new(),
            other => {
                self.lab_value(def, other).or_else(|| self.box_value(def, other)).unwrap_or_else(|| format!("?{other}"))
            }
        }
    }

    /// The top bar: date, funds, score, the current base, time controls, save and leave.
    fn draw_top(&mut self, ctx: &AppContext, def: &StrategyDef, r: [f32; 4], input: &Input, k: f32) -> Option<Next> {
        let ui = &ctx.ui;
        ui.panel(r[0], r[1], r[2], r[3]);
        let c = &self.campaign;
        let size = 20.0 * k;
        let y = r[1] + r[3] * 0.5 + size * 0.35;
        let base = c.bases.get(self.base).map_or("no base".to_string(), |b| b.name.clone());
        ui.text_in(
            &format!("{}    Funds {}    Score {:.0}", c.date(def), money(c.money), c.score),
            r[0] + 12.0 * k,
            y,
            size,
            ui.colour("text"),
        );
        // Base switcher: ◀ name ▶ (Left/Right keys too).
        let bh = r[3] - 12.0 * k;
        let bx = r[0] + r[2] * 0.42;
        let (before, next) = (c.next_workplace(def, self.base, -1), c.next_workplace(def, self.base, 1));
        let several = next != self.base;
        if widgets::button(ui, input, [bx, r[1] + 6.0 * k, bh, bh], "<", several) {
            self.base = before;
        }
        ui.text_in(&base, bx + bh + 8.0 * k, y, size * 0.9, ui.colour("accent"));
        let after = bx + bh + 16.0 * k + ui.measure(&base, size * 0.9);
        if widgets::button(ui, input, [after, r[1] + 6.0 * k, bh, bh], ">", several) {
            self.base = next;
        }
        // Time: one button per clock speed; then save and leave.
        let speeds = def.clock.speeds.len();
        let mut labels: Vec<String> =
            def.clock.speeds.iter().map(|&h| crate::content::strategy::ClockDef::short(h)).collect();
        labels.extend(["Save".to_string(), "Menu".to_string()]);
        let bw = 46.0 * k;
        let row = [r[0] + r[2] - (bw + 4.0 * k) * labels.len() as f32 - 8.0 * k, r[1] + 6.0 * k, r[2], bh];
        for (i, l) in labels.iter().enumerate() {
            let x = row[0] + i as f32 * (bw + 4.0 * k);
            let rect = [x, row[1], bw, bh];
            if i < speeds && i == self.speed {
                draw_rectangle(rect[0] - 2.0, rect[1] - 2.0, rect[2] + 4.0, rect[3] + 4.0, ui.colour("accent"));
            }
            if widgets::button(ui, input, rect, l, true) {
                match i {
                    i if i < speeds => self.speed = i,
                    i if i == speeds => self.saving = Some(Default::default()),
                    _ => {
                        let _ = self.save(ctx);
                        return Some(Next::Menu);
                    }
                }
            }
        }
        None
    }

    /// The buttons to the panels.
    fn draw_nav(&mut self, ui: &Ui, r: [f32; 4], input: &Input, k: f32) {
        let tabs = self.tabs();
        let cells = widgets::grid(r, tabs.len(), 6, 4.0 * k);
        for (t, cell) in tabs.iter().zip(cells) {
            if *t == self.tab {
                draw_rectangle(cell[0] - 2.0, cell[1] - 2.0, cell[2] + 4.0, cell[3] + 4.0, ui.colour("accent"));
            }
            if widgets::button(ui, input, cell, t.name(), true) {
                self.open(*t);
            }
        }
    }

    /// Works out what a new base costs at the selected system, when that may have changed.
    fn price_bases(&mut self, def: &StrategyDef) {
        // The base prices depend on the research known (the template's best modules).
        let key = (self.system, self.campaign.known.iter().filter(|k| **k).count());
        if self.base_prices_key != Some(key) {
            self.base_prices_key = Some(key);
            self.base_prices.clear();
            for t in 0..def.base_types.len() {
                let p = self.campaign.base_price(def, t);
                self.base_prices.push(p);
            }
        }
    }

    /// The info panel: the selection's name, wrapped details and its actions as buttons.
    fn draw_info(&mut self, ui: &Ui, def: &StrategyDef, r: [f32; 4], input: &Input, k: f32) -> Option<Act> {
        if !self.art {
            ui.panel(r[0], r[1], r[2], r[3]);
        }
        self.price_bases(def);
        let (title, text, acts) = self.info(def);
        // Room for a nine-slice frame's corners.
        let pad = 22.0 * k;
        ui.text_in(&title, r[0] + pad, r[1] + 36.0 * k, 22.0 * k, ui.colour("border"));
        let size = 16.0 * k;
        let lines = widgets::wrap(&text, r[2] - pad * 2.0, &|s| ui.measure(s, size));
        let bh = 26.0 * k;
        let button_rows = acts.len().min(6).div_ceil(2) as f32;
        let rows_room = ((r[3] - 60.0 * k - bh * button_rows - pad) / (size * 1.25)).max(1.0) as usize;
        for (i, l) in lines.iter().take(rows_room).enumerate() {
            ui.text_in(l, r[0] + pad, r[1] + 60.0 * k + i as f32 * size * 1.25, size, ui.colour("text"));
        }
        // Actions: two columns of buttons at the bottom, as many rows as they need (up
        // to three; a longer list is in the Bases and Supply panels).
        let n = acts.len().min(6);
        let rows_n = n.div_ceil(2).max(1) as f32;
        let area_h = bh * rows_n + 4.0 * k * (rows_n - 1.0);
        let area = [r[0] + pad, r[1] + r[3] - pad - area_h, r[2] - pad * 2.0, area_h];
        let cells = widgets::grid(area, (rows_n as usize) * 2, 2, 4.0 * k);
        let mut hit = None;
        for ((label, act), cell) in acts.iter().take(n).zip(cells) {
            if widgets::button(ui, input, cell, label, true) {
                hit = Some(*act);
            }
        }
        hit
    }

    /// A screen set's list in its sheet font (RQ-UI-06, audit D-32…D-38): every part is
    /// placed from a rectangle of its own in the design space — the title (or the column
    /// headers) in the `header` strip, the rows below it cut with "...", the selected
    /// row's full text in `detail` and its actions as text buttons in `buttons` — so
    /// nothing is drawn outside the art made for it. `style: compact` is the original's
    /// list box (RQ-UI-13, `app::listbox`): its row count and pitch, the pulsing bar,
    /// columns from a header template, scroll arrows that repeat while held.
    #[allow(clippy::too_many_arguments)]
    fn draw_list_art(
        &mut self,
        ctx: &AppContext,
        def: &StrategyDef,
        wd: &crate::content::screens::WidgetDef,
        pack: usize,
        layout: &crate::hud::Layout,
        input: &Input,
    ) -> Option<Act> {
        let ui = &ctx.ui;
        let style = &wd.list;
        let sheet = wd.font.as_deref().and_then(|f| ui.sheet(f))?;
        let face = sheet.face();
        let mut rows = self.rows(def);
        self.follow_craft(&rows);
        // Only the chosen row's text is read, so only that one gets its figures.
        if let Some(row) = rows.get_mut(self.list.selected).filter(|_| style.statistics) {
            specs::add(row, &ctx.content.rules, def);
        }
        // The bar steps over headings.
        if rows.get(self.list.selected).is_some_and(|r| r.heading) {
            self.list.selected += 1;
        }
        if !style.grid.is_empty() {
            self.draw_sockets(ctx, def, style, pack, layout, input);
            return self.draw_icons(ctx, def, wd, pack, layout, input, &rows);
        }
        let r = wd.rect.map(|v| v as i32);
        let lh = sheet.font.line_height as i32;
        let pitch = style.row_height.map_or(lh + 2, |v| v as i32).max(1);
        let size = style.row_size.map_or(pitch, |v| v as i32).clamp(1, pitch);
        let header = style.header as i32;
        let body = [r[0], r[1] + header, r[2], (r[3] - header).max(0)];
        // The compact box's rows sit 3 px below its top (its 7 px of margin split; DERIVED).
        let (first_y, visible) = if style.compact {
            (body[1] + 3, listbox::visible_rows(body[3], lh))
        } else {
            (body[1], caption::rows_that_fit(body[3], pitch, size))
        };
        self.page = visible.max(1);
        self.list.fit(rows.len(), visible);
        let screen_body = layout.rect(body.map(|v| v as f32));
        if widgets::contains(screen_body, input.mouse) && input.wheel != 0.0 {
            self.list.scroll(if input.wheel > 0.0 { -1 } else { 1 }, rows.len(), visible);
        }
        let mut glyphs = std::mem::take(&mut self.glyphs);
        let title_sheet = style.title_font.as_deref().and_then(|f| ui.sheet(f)).unwrap_or(sheet);
        // Columns from the header template (a text key is looked up), measured in the
        // title font as the original measures them in its header font.
        let template = style.columns.as_ref().map(|t| ctx.content.text.resolve(t).unwrap_or_else(|k| k));
        let cols = template.as_deref().map(|t| listbox::columns(&title_sheet.face(), t)).unwrap_or_default();
        // The title or the column headers, in the strip.
        if header > 0 {
            glyphs.clear();
            let strip = |x: i32, w: i32| [x, r[1], w, header];
            if cols.is_empty() {
                text::draw_text_rect(
                    &title_sheet.face(),
                    self.tab.title(def),
                    strip(r[0] + 4, r[2] - 8),
                    text::Align::Left,
                    false,
                    &mut glyphs,
                );
            }
            for (i, c) in cols.iter().enumerate() {
                let w = listbox::column_width(&cols, i, r[2] - 2);
                let t = caption::ellipsize(&title_sheet.face(), &c.title, w);
                text::draw_text_rect(
                    &title_sheet.face(),
                    &t,
                    strip(r[0] + 2 + c.x, w),
                    text::Align::Left,
                    false,
                    &mut glyphs,
                );
            }
            ui.draw_glyphs(title_sheet, &glyphs, layout, WHITE);
        }
        let scroll = rows.len() > visible;
        let bar_w = if scroll && !style.compact { 4 } else { 0 };
        let ticks = (get_time() * 60.0) as u64;
        let held = input.down;
        let mut hit = None;
        for (i, row) in rows.iter().enumerate().skip(self.list.first).take(visible) {
            let y = first_y + (i - self.list.first) as i32 * pitch;
            let rr = [body[0], y, body[2] - bar_w - 1, size];
            let sr = layout.rect(rr.map(|v| v as f32));
            if row.heading {
                glyphs.clear();
                let name = ctx.content.text.resolve(&row.text).unwrap_or_else(|k| k).to_uppercase();
                let at = [rr[0] + 3, rr[1], rr[2] - 6, rr[3]];
                text::draw_text_rect(&face, &name, at, text::Align::Left, false, &mut glyphs);
                ui.draw_glyphs(sheet, &glyphs, layout, WHITE);
                continue;
            }
            // A box to tick, which puts the row on the order.
            let mut rr = rr;
            let mut sr = sr;
            if let (true, Some(product)) = (style.ticks, row.order) {
                let side = size.min(9);
                let b = layout.rect([rr[0] + 2, y + (size - side) / 2, side, side].map(|v| v as f32));
                let ink = Color::new(0.8, 0.85, 0.8, 1.0);
                draw_rectangle_lines(b[0], b[1], b[2], b[3], layout.scale.max(1.0), ink);
                let on = self.ordered(product) > 0;
                if on {
                    let t = layout.scale.max(1.0) * 1.5;
                    let at = |x: f32, y: f32| vec2(b[0] + b[2] * x, b[1] + b[3] * y);
                    let (p, q, r) = (at(0.2, 0.5), at(0.45, 0.8), at(0.95, 0.05));
                    draw_line(p.x, p.y, q.x, q.y, t, ink);
                    draw_line(q.x, q.y, r.x, r.y, t, ink);
                }
                let hot = [sr[0], sr[1], layout.scale * (side + 4) as f32, sr[3]];
                if input.clicked_in(hot) {
                    self.change_order(ctx, def, product, if on { -1 } else { 1 });
                    self.list.selected = i;
                    // (Not the first half of a double click.)
                    self.last_click = (usize::MAX, 0.0);
                    continue;
                }
                rr[0] += side + 5;
                rr[2] -= side + 5;
                sr = layout.rect(rr.map(|v| v as f32));
            }
            let pressed = held && widgets::contains(sr, input.mouse);
            if style.compact && pressed && ticks % 2 == 0 {
                // A pressed row flashes amber on alternate frames.
                let [cr, cg, cb] = listbox::PRESSED;
                draw_rectangle(sr[0], sr[1], sr[2], sr[3], Color::new(cr, cg, cb, 1.0));
            } else if row.marked.unwrap_or(i == self.list.selected) {
                let bar = if style.compact {
                    // The original's pulsing green bar (its level 75-153 of 255).
                    let k = listbox::pulse_level(listbox::pulse_step(ticks)) / 255.0;
                    let [cr, cg, cb] = style.bar.unwrap_or([0.0, 1.0, 0.0]);
                    Color::new(cr * k, cg * k, cb * k, 1.0)
                } else {
                    ui.colour("highlight")
                };
                draw_rectangle(sr[0], sr[1], sr[2], sr[3], bar);
            }
            let more = [i == self.list.first && i > 0, i + 1 == self.list.first + visible && i + 1 < rows.len()];
            if ui.focus.row(sr, i == self.list.selected, more) {
                self.list.selected = i;
            }
            if input.looked_up_in(sr) {
                self.look_up = self.thing(def, row);
                self.list.selected = i;
            }
            if input.clicked_in(sr) {
                // A second click on the same row soon after acts on it.
                let now = get_time();
                if input.acts || row.marked.is_some() || (self.last_click.0 == i && now - self.last_click.1 < 0.4) {
                    hit = row.default_act();
                }
                self.last_click = (i, now);
                self.list.selected = i;
            }
            glyphs.clear();
            if cols.is_empty() || row.cells.is_empty() {
                let shown = caption::ellipsize(&face, &row.text, rr[2] - 6);
                text::draw_text_rect(
                    &face,
                    &shown,
                    [rr[0] + 3, rr[1], rr[2] - 6, rr[3]],
                    text::Align::Left,
                    false,
                    &mut glyphs,
                );
            } else {
                // One cell per column, each cut to its column.
                for (ci, col) in cols.iter().enumerate() {
                    let w = listbox::column_width(&cols, ci, rr[2] - 2) - 2;
                    if let (true, Some(product)) = (col.editable, row.order) {
                        // (A little air before the next column.)
                        let cell = [rr[0] + 2 + col.x, rr[1], w - 6, rr[3]];
                        // The cells so far are drawn first: the stepper reuses the buffer.
                        ui.draw_glyphs(sheet, &glyphs, layout, WHITE);
                        if let Some(by) = self.draw_stepper(ctx, wd, pack, layout, input, cell, product, &mut glyphs) {
                            self.list.selected = i;
                            self.change_order(ctx, def, product, by);
                            // Two quick steps are not a double click on the row, which
                            // would buy one at once.
                            self.last_click = (usize::MAX, 0.0);
                        }
                        continue;
                    }
                    let Some(cell) = row.cells.get(ci) else { continue };
                    let shown = caption::ellipsize(&face, cell, w);
                    text::draw_text_rect(
                        &face,
                        &shown,
                        [rr[0] + 2 + col.x, rr[1], w, rr[3]],
                        text::Align::Left,
                        false,
                        &mut glyphs,
                    );
                }
            }
            // Rows of facts in columns are not greyed for having nothing to do.
            let tint = if row.acts.is_empty() && row.cells.is_empty() && row.detail.is_none() {
                Color::new(0.65, 0.65, 0.65, 1.0)
            } else {
                WHITE
            };
            ui.draw_glyphs(sheet, &glyphs, layout, tint);
            if let Some([cr, cg, cb]) = row.swatch {
                let side = (size - 2).clamp(1, 7);
                let at = [rr[0] + 3, rr[1] + (size - side) / 2, side, side];
                let b = layout.rect(at.map(|v| v as f32));
                draw_rectangle(b[0], b[1], b[2], b[3], Color::new(cr, cg, cb, 1.0));
            }
        }
        if scroll && bar_w > 0 {
            let track = [body[0] + body[2] - bar_w, first_y, bar_w, (visible as i32 - 1) * pitch + size];
            let t = layout.rect(track.map(|v| v as f32));
            draw_rectangle(t[0], t[1], t[2], t[3], ui.colour("panel"));
            let (n, first) = (rows.len() as f32, self.list.first as f32);
            draw_rectangle(t[0], t[1] + t[3] * first / n, t[2], t[3] * visible as f32 / n, ui.colour("border"));
        }
        if self.tab == Tab::Configs {
            self.config = self.list.selected;
        }
        self.draw_sockets(ctx, def, style, pack, layout, input);
        for (k, arrow) in [&style.up, &style.down].into_iter().enumerate() {
            let Some(arrow) = arrow else { continue };
            let enabled = if k == 0 { self.list.first > 0 } else { self.list.first + visible < rows.len() };
            if self.scroll_arrow(ctx, arrow, k, enabled, pack, layout, input) {
                self.list.scroll(if k == 0 { -1 } else { 1 }, rows.len(), visible);
            }
        }
        let selected = rows.get(self.list.selected);
        self.product = selected.and_then(|r| r.order);
        let named = self.product.and_then(|p| {
            let id = match p {
                Product::Item(i) => &def.items[i].id,
                Product::Hull(h) => &def.hulls[h].id,
                Product::Craft(k) => &def.hulls[self.campaign.craft.get(k)?.hull].id,
                Product::Pilot(_) => return None,
            };
            style.pictures.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone())
        });
        self.picture = named.or_else(|| selected.and_then(|r| r.picture.clone()));
        self.shows = selected.and_then(|r| r.shows.clone());
        self.focus = selected.and_then(|r| r.about.or(r.acts.first().map(|(_, a)| *a)));
        // The selected row in full, wrapped from the top of its own box; lines below the
        // box are left out.
        if let (Some(row), Some(d)) = (selected, style.detail) {
            let df = style.detail_font.as_deref().and_then(|f| ui.sheet(f)).unwrap_or(sheet);
            let d = d.map(|v| v as i32);
            glyphs.clear();
            // A text longer than its box scrolls (the wheel over it, or `list(text_down)`);
            // another row's text starts from its top.
            let words = row.detail.as_deref().unwrap_or(&row.text);
            if self.text_of != row.text {
                self.text_of = row.text.clone();
                self.text_line = 0;
            }
            if input.wheel != 0.0 && widgets::contains(layout.rect(d.map(|v| v as f32)), input.mouse) {
                let up = input.wheel > 0.0;
                self.text_line = if up { self.text_line.saturating_sub(1) } else { self.text_line + 1 };
            }
            let (lines, fit) = text::draw_text_from(&df.face(), words, d, self.text_line, None, &mut glyphs);
            self.text_line = self.text_line.min(lines.saturating_sub(fit));
            ui.draw_glyphs(df, &glyphs, layout, WHITE);
        }
        // Its actions as text buttons.
        if let (Some(row), Some(b)) = (selected, style.buttons) {
            let rects = caption::button_block(b.map(|v| v as i32), row.acts.len(), 150, 60, 6);
            let down = input.down;
            for ((label, act), br) in row.acts.iter().zip(rects) {
                let clicked = match &ui.skin.text_button {
                    Some(st) => caption::draw_text_button(
                        ui,
                        st,
                        layout,
                        br,
                        label,
                        input.mouse,
                        input.clicked,
                        down,
                        &mut glyphs,
                    ),
                    None => widgets::button(ui, input, layout.rect(br.map(|v| v as f32)), label, true),
                };
                if clicked {
                    play_ui(ctx, None, ui.skin.sounds.text_button.as_deref());
                    hit = Some(*act);
                }
            }
        }
        self.glyphs = glyphs;
        hit
    }

    /// The open panel: a scrolling list (one line per row, clipped), the selected row in
    /// full beneath it, and that row's actions as buttons.
    fn draw_panel(&mut self, ui: &Ui, def: &StrategyDef, r: [f32; 4], input: &Input, k: f32) -> Option<Act> {
        if !self.art {
            ui.panel(r[0], r[1], r[2], r[3]);
        }
        let rows = self.rows(def);
        let pad = 22.0 * k; // room for a nine-slice frame's corners
        let line = 21.0 * k;
        let size = 15.0 * k;
        ui.text_in(self.tab.title(def), r[0] + pad, r[1] + 34.0 * k, 20.0 * k, ui.colour("border"));
        let detail_h = 3.0 * line + 34.0 * k;
        let list = [r[0] + pad, r[1] + 44.0 * k, r[2] - pad * 2.0 - 10.0 * k, r[3] - 44.0 * k - detail_h - pad];
        let visible = (list[3] / line).max(1.0) as usize;
        self.list.fit(rows.len(), visible);
        if widgets::contains(list, input.mouse) && input.wheel != 0.0 {
            // (The focus scrolls by single rows: half a step of the wheel.)
            let by = if input.wheel.abs() < 1.0 { 1 } else { 2 };
            self.list.scroll(if input.wheel > 0.0 { -by } else { by }, rows.len(), visible);
        }
        let mut hit = None;
        for (i, row) in rows.iter().enumerate().skip(self.list.first).take(visible) {
            let y = list[1] + (i - self.list.first) as f32 * line;
            let rect = [list[0], y, list[2], line];
            let on = i == self.list.selected;
            if on {
                draw_rectangle(rect[0], rect[1], rect[2], rect[3], ui.colour("highlight"));
            }
            let more = [i == self.list.first && i > 0, i + 1 == self.list.first + visible && i + 1 < rows.len()];
            if ui.focus.row(rect, on, more) {
                self.list.selected = i;
            }
            if input.looked_up_in(rect) {
                self.look_up = self.thing(def, row);
                self.list.selected = i;
            }
            if input.clicked_in(rect) {
                // A second click on the same row soon after acts on it.
                let now = get_time();
                if input.acts || self.last_click.0 == i && now - self.last_click.1 < 0.4 {
                    hit = row.default_act();
                }
                self.last_click = (i, now);
                self.list.selected = i;
            }
            let colour = if row.acts.is_empty() { ui.colour("dim") } else { ui.colour("text") };
            let mut shown = row.text.clone();
            while ui.measure(&shown, size) > rect[2] - 8.0 && shown.chars().count() > 4 {
                let keep = shown.trim_end_matches('.').chars().count().saturating_sub(1);
                shown = shown.chars().take(keep).collect();
                shown.push_str("...");
            }
            ui.text_in(&shown, rect[0] + 4.0, y + line * 0.72, size, colour);
        }
        // Scroll bar.
        if rows.len() > visible {
            let bar = [list[0] + list[2] + 4.0 * k, list[1], 6.0 * k, list[3]];
            draw_rectangle(bar[0], bar[1], bar[2], bar[3], ui.colour("panel"));
            let frac = visible as f32 / rows.len() as f32;
            let at = self.list.first as f32 / rows.len() as f32;
            draw_rectangle(bar[0], bar[1] + bar[3] * at, bar[2], bar[3] * frac, ui.colour("border"));
        }
        // The selected row in full, and its actions.
        let dy = r[1] + r[3] - detail_h - pad * 0.5;
        draw_line(r[0] + pad, dy, r[0] + r[2] - pad, dy, 1.0, ui.colour("dim"));
        if let Some(row) = rows.get(self.list.selected) {
            let lines = widgets::wrap(&row.text, r[2] - pad * 2.0, &|s| ui.measure(s, size));
            for (i, l) in lines.iter().take(2).enumerate() {
                ui.text_in(l, r[0] + pad, dy + line * (0.9 + i as f32), size, ui.colour("text"));
            }
            let bh = 26.0 * k;
            let labels: Vec<(&str, bool)> = row.acts.iter().map(|(l, _)| (*l, true)).collect();
            let brow = [r[0] + pad, r[1] + r[3] - pad - bh, r[2] - pad * 2.0, bh];
            if let Some(i) = widgets::button_row(ui, input, brow, &labels, 120.0 * k, 6.0 * k) {
                hit = Some(row.acts[i].1);
            }
        }
        hit
    }

    /// The star map: lanes, sensor ranges, systems, bases, contacts, convoys, craft,
    /// the selection, a hover label and a legend.
    /// The map's hover labels (D-39, `app::maplabel`): the systems and bases inside a
    /// box around the cursor (and inside the round map), one at a time, upper-cased in
    /// the labels' sheet font, centred above the object and kept inside the circle.
    #[allow(clippy::too_many_arguments)]
    fn draw_map_labels(
        &self,
        ui: &Ui,
        def: &StrategyDef,
        cfg: &crate::content::screens::MapLabels,
        layout: &crate::hud::Layout,
        at: &dyn Fn([f32; 2]) -> Vec2,
        centre: Vec2,
        radius: f32,
    ) {
        // The cursor, or `--hover`'s design-space point (for screenshots).
        let (mx, my) = self.map_cursor().into();
        // From here on everything is measured in the text's own pixels (`labels.size`).
        let layout = &layout.resized(cfg.size);
        let px = |v: i32| v as f32 / cfg.size;
        let to_design = |p: Vec2| [(p.x - layout.offset.x) / layout.scale, (p.y - layout.offset.y) / layout.scale];
        let cursor = to_design(vec2(mx, my));
        if self.map_round && vec2(mx, my).distance(centre) > radius {
            return;
        }
        let c = &self.campaign;
        let mut queued: Vec<(String, [f32; 2], i32, [f32; 4])> = Vec::new();
        for sys in c.systems.iter().filter(|s| !s.hidden) {
            let d = to_design(at(sys.pos));
            if maplabel::in_box(d, cursor, px(cfg.box_size)) {
                queued.push((sys.name.to_uppercase(), d, cfg.rise, cfg.colour));
            }
        }
        for (i, b) in c.bases.iter().enumerate() {
            let d = to_design(at(c.base_pos(i)));
            if maplabel::in_box(d, cursor, px(cfg.box_size)) {
                let building = if b.ready_at > c.hours { " BUILDING" } else { "" };
                queued.push((format!("{}{building}", b.name.to_uppercase()), d, cfg.base_rise, cfg.base_colour));
            }
        }
        // The rest of the map's objects, in the original's label colours (RQ-UI-19): the
        // rival's known places and contacts RGB(200,100,50), freighters as X-COM plans
        // RGB(0,120,0), battles RGB(200,200,200). (The texts are DERIVED.)
        let rgb = |r: u8, g: u8, b: u8| [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0];
        let mut other = |text: String, p: [f32; 2], colour: [f32; 4]| {
            let d = to_design(at(p));
            if maplabel::in_box(d, cursor, px(cfg.box_size)) {
                queued.push((text, d, cfg.base_rise, colour));
            }
        };
        for ab in c.aliens.bases.iter().filter(|b| self.reveal_all || crate::campaign::aliens::known(c, def, b.system))
        {
            other("ALIEN BASE".into(), c.systems[ab.system].pos, rgb(200, 100, 50));
        }
        for o in
            c.aliens.outposts.iter().filter(|o| self.reveal_all || crate::campaign::aliens::known(c, def, o.system))
        {
            other("ALIEN OUTPOST".into(), c.systems[o.system].pos, rgb(200, 100, 50));
        }
        for p in &c.probes.list {
            other(p.name.to_uppercase(), p.pos, rgb(0, 160, 160));
        }
        for (craft, pos) in c.squadrons_out() {
            let name = c.craft[craft[0]].name.to_uppercase();
            let more = if craft.len() > 1 { format!(" +{}", craft.len() - 1) } else { String::new() };
            other(name + &more, pos, rgb(0, 120, 0));
        }
        for f in self.flights.iter().filter(|f| f.site.is_none() && f.sold.is_none()) {
            other("FREIGHTER".into(), f.pos, rgb(0, 120, 0));
        }
        for kk in c.contacts.iter().filter(|kk| c.in_sight(def, kk)) {
            let text = if c.fighting(kk.id) {
                "ATTACK IN PROGRESS".to_string()
            } else {
                def.raids[kk.raid].name.to_uppercase()
            };
            let colour = if c.fighting(kk.id) { rgb(200, 200, 200) } else { rgb(220, 0, 0) };
            other(text, kk.pos, colour);
        }
        if queued.is_empty() {
            return;
        }
        let ticks = (get_time() * 60.0) as u64;
        let (text_s, d, rise, colour) = &queued[maplabel::turn(queued.len(), ticks, cfg.cycle)];
        self.draw_label(ui, cfg, layout, text_s, *d, *rise, *colour, (centre, radius));
    }

    /// One label of the map: centred `rise` above the point `d`, and kept inside a round map
    /// (`circle`: its middle and radius on the screen). `layout` and `d` are in the label's own
    /// pixels (`labels.size`).
    #[allow(clippy::too_many_arguments)]
    fn draw_label(
        &self,
        ui: &Ui,
        cfg: &crate::content::screens::MapLabels,
        layout: &crate::hud::Layout,
        name: &str,
        d: [f32; 2],
        rise: i32,
        colour: [f32; 4],
        circle: (Vec2, f32),
    ) {
        let Some(sheet) = cfg.font.as_deref().and_then(|f| ui.sheet(f)) else { return };
        let (face, name) = (sheet.face(), name.to_uppercase());
        let px = |v: i32| v as f32 / cfg.size;
        let w = text::width(&face, &name, false) as f32;
        let y = d[1] - px(rise);
        let dc = (circle.0 - layout.offset) / layout.scale;
        let dr = circle.1 / layout.scale;
        let x = if self.map_round { maplabel::chord_x(d[0], y, w, [dc.x, dc.y], dr, px(cfg.margin)) } else { d[0] };
        let mut buf = Vec::new();
        text::draw_text(&face, &name, x as i32, y as i32, text::Align::Centre, false, &mut buf);
        ui.draw_glyphs(sheet, &buf, layout, Color::new(colour[0], colour[1], colour[2], colour[3]));
    }

    /// The cursor over the map, or `--hover`'s point (for screenshots).
    fn map_cursor(&self) -> Vec2 {
        match (self.hover, &self.map_labels) {
            (Some([x, y]), Some((_, layout))) => layout.offset + vec2(x, y) * layout.scale,
            _ => mouse_position().into(),
        }
    }

    /// What the map calls one of its objects.
    fn name_of(&self, def: &StrategyDef, sel: Sel) -> String {
        let c = &self.campaign;
        match sel {
            // The player's base stands at its star, and is chosen with it.
            Sel::System(i) => match c.bases.iter().find(|b| b.system == i && b.ship.is_none()) {
                Some(b) if b.ready_at > c.hours => format!("{} - {} (building)", c.systems[i].name, b.name),
                Some(b) => format!("{} - {}", c.systems[i].name, b.name),
                None => c.systems[i].name.clone(),
            },
            Sel::Contact(id) if c.fighting(id) => "Attack in progress".into(),
            Sel::Contact(id) => {
                let raid = c.contacts.iter().find(|x| x.id == id).map(|x| def.raids[x.raid].name.clone());
                raid.unwrap_or_default()
            }
            Sel::Convoy(v) => c.logistics.convoys.get(v).map(|x| self.ship_name(def, x)).unwrap_or_default(),
            Sel::Flight(n) => self.flights.get(n).map_or_else(String::new, |f| self.flight_name(def, f)),
            Sel::Survey(_) => "Survey ship".into(),
            Sel::Facility(f) => self.facility_name(def, f).unwrap_or_default(),
            Sel::Probe(i) => c.probes.list.get(i).map(|x| x.name.clone()).unwrap_or_default(),
            Sel::Colony(i) => c.colonies.ships.get(i).map(|x| x.name.clone()).unwrap_or_default(),
            Sel::Craft(k) => c.craft.get(k).map(|x| x.name.clone()).unwrap_or_default(),
            Sel::Ship(b) => match c.bases.get(b) {
                Some(x) if x.ready_at > c.hours => format!("{} (building)", x.name),
                Some(x) => x.name.clone(),
                None => String::new(),
            },
            Sel::Alien(AlienPlace::Base(_)) => def.words.rival_base.clone(),
            Sel::Alien(AlienPlace::Outpost(_)) => def.words.rival_outpost.clone(),
        }
    }

    /// One centred line over the map at the pixel `p`, in the map's label font or the skin's own.
    fn map_text(&self, ui: &Ui, s: &str, p: Vec2, c: Color, k: f32) {
        let labels = self
            .map_labels
            .as_ref()
            .and_then(|(cfg, layout)| Some((ui.sheet(cfg.font.as_deref()?)?, layout.resized(cfg.size))));
        match &labels {
            Some((sheet, layout)) => {
                let d = (p - layout.offset) / layout.scale;
                let mut glyphs = Vec::new();
                let s = s.to_uppercase();
                text::draw_text(&sheet.face(), &s, d.x as i32, d.y as i32, text::Align::Centre, false, &mut glyphs);
                ui.draw_glyphs(sheet, &glyphs, layout, c);
            }
            None => {
                ui.text_in(s, p.x - ui.measure(s, 14.0 * k) * 0.5, p.y + 5.0 * k, 14.0 * k, c);
            }
        }
    }

    /// Raiders that make for a target (`pursuit:`): the course they are on, and beneath them how
    /// long until they are there, or how long what they attack still has. The nearer they are,
    /// the brighter and faster it pulses.
    fn draw_threats(&self, ui: &Ui, def: &StrategyDef, r: [f32; 4], at: &dyn Fn([f32; 2]) -> Vec2, k: f32) {
        if def.pursuit.is_none() {
            return;
        }
        let c = &self.campaign;
        for x in c.contacts.iter().filter(|x| c.in_sight(def, x) && !c.fighting(x.id)) {
            let here = at(x.pos);
            let (text, hours) = if c.on_its_way(def, x.id) {
                let h = c.hours_out(def, x);
                match c.course_known(def, x) {
                    true => (format!("{} {}", c.aim(def, x.id), crate::campaign::traffic::span(h as f64)), h),
                    // (How long is as telling as where.)
                    false => ("course unknown".to_string(), f32::MAX),
                }
            } else if let Some((_, left)) = c.siege_of(x.id) {
                (format!("strikes in {}", crate::campaign::traffic::span(left)), 0.0)
            } else if let Some(left) = c.prey_of(x.id).filter(|_| c.besieging(x.id)).map(|p| c.prey_left(p)) {
                (format!("{:.0}% left", left * 100.0), 0.0)
            } else {
                continue;
            };
            let close = (1.0 - hours / 6.0).clamp(0.0, 1.0);
            let beat = (get_time() as f32 * (2.0 + 6.0 * close)).sin() * 0.5 + 0.5;
            let colour = Color::new(1.0, 0.35, 0.3, 0.45 + 0.25 * close + 0.3 * close * beat);
            let mut last = here;
            for p in c.way_shown(def, x) {
                let to = at(p);
                if let Some((p, q)) = clip_segment(last, to, r, self.map_round) {
                    draw_line(p.x, p.y, q.x, q.y, (1.5 * k).max(2.0), colour);
                }
                last = to;
            }
            if clip_segment(here, here, r, self.map_round).is_some() {
                self.map_text(ui, &text, here + vec2(0.0, 12.0 * k), Color { a: 1.0, ..colour }, k);
            }
        }
    }

    /// The supply view over the map: each run's way so far (dim) and still to go (bright), the
    /// hours to its arrival, and a line that sums them up.
    fn draw_traffic(&self, ui: &Ui, def: &StrategyDef, r: [f32; 4], at: &dyn Fn([f32; 2]) -> Vec2, k: f32) {
        let runs = self.campaign.supply_traffic(def, &self.flights);
        // Gold as the convoys' own dots; red is for the attacked, whatever the skin's accent.
        let (bright, held) = (Color::new(1.0, 0.82, 0.3, 1.0), Color::new(1.0, 0.35, 0.3, 1.0));
        let line = |p: Vec2, q: Vec2, w: f32, c: Color| {
            if let Some((p, q)) = clip_segment(p, q, r, self.map_round) {
                draw_line(p.x, p.y, q.x, q.y, w, c);
            }
        };
        let write = |s: &str, p: Vec2, c: Color| self.map_text(ui, s, p, c, k);
        for run in &runs {
            let colour = if run.held { held } else { bright };
            let here = at(run.pos);
            if let Some(from) = run.from {
                line(at(from), here, 1.0, Color { a: 0.4, ..colour });
            }
            let mut last = here;
            for p in &run.ahead {
                let to = at(*p);
                line(last, to, (1.5 * k).max(2.0), colour);
                last = to;
            }
            if clip_segment(here, here, r, self.map_round).is_some() {
                let text = if run.held { "attacked".to_string() } else { crate::campaign::traffic::span(run.hours) };
                write(&text, here - vec2(0.0, 10.0 * k), colour);
            }
        }
        // Low in the window, where a round one is still wide.
        write(&crate::campaign::traffic::summary(&runs), vec2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.87), bright);
    }

    /// A status report's line graph (D-27, `app::graph`, §14.8): the month-by-month series
    /// of its `source` — `income` ($1000s), `alien`, `xcom`, or `finance`, whose series the
    /// screen's list picks (income, expenditure, maintenance, balance, score) and which
    /// also draws the low and high lines (labelled by `legend`) — over the closed months
    /// and the month running now, in the widget's rect (the report's panel).
    fn draw_graph(
        &mut self,
        ctx: &AppContext,
        def: &StrategyDef,
        wd: &crate::content::screens::WidgetDef,
        layout: &crate::hud::Layout,
    ) {
        if let Some(group) = wd.source.as_deref().and_then(relations::Group::of_graph) {
            return self.draw_relations(ctx, def, wd, group, layout);
        }
        let ui = &ctx.ui;
        let c = &self.campaign;
        let source = wd.source.as_deref().unwrap_or("income");
        let pick = |m: &crate::campaign::MonthRecord| -> f64 {
            match source {
                "alien" => m.alien as f64,
                "xcom" => m.xcom as f64,
                "finance" => match self.list.selected {
                    0 => m.income / 1000.0,
                    1 => m.spent / 1000.0,
                    2 => m.maintenance / 1000.0,
                    3 => m.balance / 1000.0,
                    _ => m.score,
                },
                _ => m.income / 1000.0,
            }
        };
        // The running month's balance is the money now (it is filled in at the month's end).
        let mut now = c.this_month;
        now.balance = c.money;
        now.score = c.month_score;
        let values: Vec<f64> = c.history.iter().chain(std::iter::once(&now)).map(pick).collect();
        let px = layout.scale;
        let of = |c: [f32; 4]| Color::new(c[0], c[1], c[2], c[3]);
        let (grid, axis, ink, mark) = (of(wd.chart.grid), of(wd.chart.axis), of(wd.chart.text), of(wd.chart.mark));
        let sheet = wd.font.as_deref().and_then(|f| ui.sheet(f));
        let mut glyphs = Vec::new();
        let mut label = |s: &str, x: f32, y: f32, align: text::Align| {
            if let Some(sh) = sheet {
                glyphs.clear();
                text::draw_text(&sh.face(), s, x as i32, y as i32, align, false, &mut glyphs);
                ui.draw_glyphs(sh, &glyphs, layout, ink);
            }
        };
        let width = |s: &str| sheet.map_or(0.0, |sh| text::width(&sh.face(), s, false) as f32);
        let axes = graph::Axes {
            scale: match wd.y_range {
                Some(r) => graph::Scale::Fixed(r, if wd.y_steps > 0 { wd.y_steps } else { 18 }),
                None => graph::Scale::Auto(if wd.y_steps > 0 { wd.y_steps } else { 6 }),
            },
            ..graph::Axes::default()
        };
        // Back far enough for the chosen month to show.
        let chosen = self.period.month(c.history.len());
        let values = &values[..period::window_end(values.len(), axes.months, chosen)];
        let g = graph::layout(wd.rect, &axes, values);
        let at = |x: f32, y: f32| vec2(layout.offset.x + x * px, layout.offset.y + y * px);
        let line = |x0: f32, y0: f32, x1: f32, y1: f32, c: Color| {
            let (a, b) = (at(x0, y0), at(x1, y1));
            draw_line(a.x, a.y, b.x, b.y, px.max(1.0), c)
        };
        let [pl, pt, _, ph] = g.plot;
        let bottom = pt + ph;
        let right = pl + g.column * axes.months as f32;
        // The grid and ticks per step, the values at the left.
        for (y, v) in &g.grid {
            line(pl, *y, right, *y, grid);
            line(pl - 3.0, *y, pl, *y, axis);
            label(&format!("{:.0}", crate::campaign::shown(*v)), pl - 5.0, *y, text::Align::Right);
        }
        // A vertical grid line per month column, then the axes.
        for k in 0..=axes.months {
            let x = pl + g.column * k as f32;
            line(x, pt, x, bottom, grid);
        }
        line(pl, pt, pl, bottom, axis);
        line(pl, bottom, right, bottom, axis);
        // The months, upper-cased, centred under their columns at bottom + 10; each year at
        // bottom + 25 between bracket lines at bottom + 20 across its months.
        let names: Vec<String> = if wd.months.len() == 12 {
            wd.months.iter().map(|m| ctx.content.text.resolve(m).unwrap_or(m.clone())).collect()
        } else {
            MONTHS.map(String::from).to_vec()
        };
        let start = def.start.date.month.max(1) as usize - 1;
        for (x, i) in &g.months {
            label(&names[(start + i) % 12].to_uppercase(), *x, bottom + 10.0, text::Align::Centre);
        }
        for (first, last, year) in graph::years(&g, start, def.start.date.year) {
            let (x0, x1) = (g.months[first].0 - g.column / 2.0 + 1.0, g.months[last].0 + g.column / 2.0 - 1.0);
            let t = year.to_string();
            let mid = (x0 + x1) / 2.0;
            let half = width(&t) / 2.0 + 3.0;
            if x1 - x0 > 2.0 * half {
                line(x0, bottom + 20.0, mid - half, bottom + 20.0, axis);
                line(mid + half, bottom + 20.0, x1, bottom + 20.0, axis);
            }
            line(x0, bottom + 17.0, x0, bottom + 20.0, axis);
            line(x1, bottom + 17.0, x1, bottom + 20.0, axis);
            label(&t, mid, bottom + 25.0, text::Align::Centre);
        }
        // The month the figures are about.
        if let Some((x, _)) = g.months.iter().find(|(_, i)| Some(*i) == chosen) {
            line(*x, pt, *x, bottom, mark);
        }
        // Finance: the low and high lines of the months shown.
        if source == "finance" {
            let shown = &values[values.len().saturating_sub(axes.months)..];
            let lo = shown.iter().copied().fold(f64::MAX, f64::min);
            let hi = shown.iter().copied().fold(f64::MIN, f64::max);
            let text_of = |k: usize, d: &str| {
                wd.legend.get(k).map(|t| ctx.content.text.resolve(t).unwrap_or(t.clone())).unwrap_or(d.to_string())
            };
            for (v, k, d) in [(lo, 0, "LOW"), (hi, 1, "HIGH")] {
                // (One line has one label: the two would be drawn over each other.)
                if k == 0 && lo == hi {
                    continue;
                }
                let y = g.y_of(v);
                line(pl, y, right, y, mark);
                label(&text_of(k, d), right - 2.0, y - 5.0, text::Align::Right);
            }
        }
        // The series, 1 px.
        let col = wd.colour.map_or(Color::new(0.0, 1.0, 0.0, 1.0), of);
        for w in g.points.windows(2) {
            line(w[0][0], w[0][1], w[1][0], w[1][1], col);
        }
        if g.points.len() == 1 {
            let p = at(g.points[0][0], g.points[0][1]);
            draw_rectangle(p.x - px, p.y - px, 2.0 * px, 2.0 * px, col);
        }
    }

    /// The activity reports' map (D-27, §13.1, §14.7): the 16 × 16 activity grid over the
    /// galaxy, each cell tinted by its average alien (`activity_alien`) or X-COM
    /// (`activity_xcom`) incursions a month — none, 1 – 5, 6 – 15, 16+ — with the systems as
    /// dots in their cell's colour and the `legend` beneath in `font`. The colours (`chart`)
    /// and the tint are DERIVED.
    fn draw_activity_map(
        &self,
        ctx: &AppContext,
        def: &StrategyDef,
        wd: &crate::content::screens::WidgetDef,
        r: [f32; 4],
        layout: &crate::hud::Layout,
    ) {
        let c = &self.campaign;
        let who = u8::from(wd.source.as_deref() == Some("activity_xcom"));
        let month = self.period.month(c.history.len());
        let cells = c.activity_by_cell(who, month);
        let size = crate::campaign::activity_cell_size(def, &c.systems);
        let months = if month.is_some() { 1 } else { c.history.len() + 1 };
        let colours = wd.chart.levels.map(|c| Color::new(c[0], c[1], c[2], c[3]));
        // The map fills the rectangle minus the legend's rows.
        let legend_h = if wd.legend.len() == 4 { 4.0 * 9.0 * layout.scale } else { 0.0 };
        let mr = [r[0], r[1], r[2], r[3] - legend_h];
        let pos: Vec<[f32; 2]> = c.systems.iter().map(|s| s.pos).collect();
        let (s, off) = map_transform(&pos, mr);
        let class_of = |cell: usize| graph::activity_class(cells[cell], months);
        // The cells with activity, tinted.
        let n = crate::campaign::ACTIVITY_GRID;
        for cell in (0..n * n).filter(|&k| cells[k] > 0) {
            let (cx, cy) = ((cell % n) as f32 * size, (cell / n) as f32 * size);
            let p = vec2(off[0], off[1]) + vec2(cx, cy) * s;
            let mut tint = colours[class_of(cell)];
            tint.a = 0.35;
            draw_rectangle(p.x, p.y, size * s, size * s, tint);
        }
        for sys in c.systems.iter().filter(|s| !s.hidden) {
            let cell = crate::campaign::activity_cell(sys.pos, size) as usize;
            let p = vec2(off[0], off[1]) + vec2(sys.pos[0], sys.pos[1]) * s;
            draw_circle(p.x, p.y, 2.0 * layout.scale, colours[class_of(cell)]);
        }
        let Some(sheet) = wd.font.as_deref().and_then(|f| ctx.ui.sheet(f)) else { return };
        if wd.legend.len() != 4 {
            return;
        }
        let ink = wd.chart.text;
        let mut glyphs = Vec::new();
        let base = (r[1] + r[3] - legend_h - layout.offset.y) / layout.scale;
        let left = (r[0] - layout.offset.x) / layout.scale;
        for (k, t) in wd.legend.iter().enumerate() {
            let y = base + 4.0 + 9.0 * k as f32;
            let sq = layout.rect([left, y, 5.0, 5.0]);
            draw_rectangle(sq[0], sq[1], sq[2], sq[3], colours[k]);
            let mut t = ctx.content.text.resolve(t).unwrap_or(t.clone()).to_uppercase();
            // Kept inside the widget: cut with "..." where it would pass its right edge.
            let room = r[2] / layout.scale - 9.0;
            let face = sheet.face();
            if text::width(&face, &t, false) as f32 > room {
                while !t.is_empty() && text::width(&face, &format!("{t}..."), false) as f32 > room {
                    t.pop();
                }
                t = format!("{}...", t.trim_end());
            }
            glyphs.clear();
            text::draw_text(&sheet.face(), &t, left as i32 + 9, y as i32 + 3, text::Align::Left, false, &mut glyphs);
            ctx.ui.draw_glyphs(sheet, &glyphs, layout, Color::new(ink[0], ink[1], ink[2], ink[3]));
        }
    }

    /// Whether system `sys` can be opened at the system-picture level: its class has a
    /// portrait, or it has the player's base and the map has base pictures. A black hole
    /// cannot (§14.4).
    fn can_open(&self, def: &StrategyDef, sys: usize) -> bool {
        let Some(sy) = self.campaign.systems.get(sys) else { return false };
        let class_pic = def.star_classes.iter().any(|c| c.id == sy.class && c.portrait.is_some());
        let base_pic = !self.base_pics.0.is_empty() && self.campaign.bases.iter().any(|b| b.system == sys);
        class_pic || base_pic
    }

    /// The CSD's view knob (§14.5): its turning frames at `pos` over a lamp per stop, and a
    /// click within `reach` of a stop choosing that zoom level (the last stop: the
    /// selected system's picture, when it can be opened) with the widget's sound.
    fn draw_knob(
        &mut self,
        ctx: &AppContext,
        def: &StrategyDef,
        wd: &crate::content::screens::WidgetDef,
        layout: &crate::hud::Layout,
        input: &Input,
        pack: usize,
    ) {
        let Some(k) = wd.knob.clone() else { return };
        let n = k.stops.len();
        if n == 0 {
            return;
        }
        let to_open = self.star_to_open(def);
        let open_ok = to_open.is_some();
        let available = |i: usize| i + 1 < n || open_ok;
        for stop in k.stops.iter().enumerate().filter(|(i, _)| available(*i)).map(|(_, s)| s) {
            ctx.ui.focus.spot(layout.rect([stop[0] - k.reach, stop[1] - k.reach, k.reach * 2.0, k.reach * 2.0]));
        }
        // A click near a stop picks it.
        if input.clicked {
            let m =
                [(input.mouse.x - layout.offset.x) / layout.scale, (input.mouse.y - layout.offset.y) / layout.scale];
            let near = |i: usize| (m[0] - k.stops[i][0]).abs() <= k.reach && (m[1] - k.stops[i][1]).abs() <= k.reach;
            if let Some(i) = (0..n).find(|&i| near(i)) {
                if available(i) {
                    if i + 1 == n {
                        self.system = to_open;
                    }
                    self.level = i;
                    play_ui(ctx, wd.sound.as_deref(), None);
                }
            }
        }
        // The knob turns towards its stop's frame, 30 frames a second.
        let stop = self.level.min(n - 1);
        let target = if n > 1 { stop as f32 * (k.count - 1) as f32 / (n - 1) as f32 } else { 0.0 };
        let step = get_frame_time() * 30.0;
        self.knob_frame = if (target - self.knob_frame).abs() <= step {
            target
        } else {
            self.knob_frame + step * (target - self.knob_frame).signum()
        };
        let pos = match wd.place {
            Some(crate::content::screens::Place::TopLeft(p)) => p,
            _ => [wd.rect[0], wd.rect[1]],
        };
        let frame = crate::content::skin::DialogStyle::row(&k.frames, self.knob_frame.round() as usize);
        // The lamps first, each centred on its click point, then the knob frame on top
        // (`0x4cda2d`, §14.5).
        let mut images: Vec<(String, [f32; 2], bool)> = Vec::new();
        for i in 0..n {
            let lamp = if !available(i) {
                k.unavailable.clone()
            } else if i == stop {
                k.lamps_on.get(i).cloned()
            } else {
                k.lamps_off.get(i).cloned()
            };
            if let Some(l) = lamp {
                images.push((l, k.stops[i], true));
            }
        }
        images.push((frame, pos, false));
        for (img, at, centred) in images {
            let Some(tex) = self.image_keyed(ctx, &img, pack, img.starts_with("original:")) else { continue };
            let (w, h) = (tex.width(), tex.height());
            let tl = if centred { [at[0] - w / 2.0, at[1] - h / 2.0] } else { at };
            let r = layout.rect([tl[0], tl[1], w, h]);
            let params = DrawTextureParams { dest_size: Some(vec2(r[2], r[3])), ..Default::default() };
            draw_texture_ex(&tex, r[0], r[1], WHITE, params);
        }
    }

    /// `--map-level <n>` (testbed, for screenshots): the CSD opens at zoom level `n`; at the
    /// picture level, of the star nearest the first base that has a picture.
    pub fn map_level(&mut self, ctx: &AppContext, level: usize) {
        let Some(def) = ctx.content.rules.strategy.as_ref() else { return };
        self.level = level;
        let c = &self.campaign;
        let here = c.bases.first().map_or([0.0, 0.0], |b| c.systems[b.system].pos);
        let d = |s: usize| {
            let p = c.systems[s].pos;
            (p[0] - here[0]).powi(2) + (p[1] - here[1]).powi(2)
        };
        let star = (0..c.systems.len())
            .filter(|&s| !c.systems[s].hidden && !c.bases.iter().any(|b| b.system == s))
            .filter(|&s| def.star_classes.iter().any(|k| k.id == c.systems[s].class && k.portrait.is_some()))
            .min_by(|a, b| d(*a).total_cmp(&d(*b)));
        if let Some(s) = star {
            self.system = Some(s);
            self.sel = Some(Sel::System(s));
        }
    }

    /// `--map-demo` (testbed, for screenshots): stages the map's objects next to the first
    /// base — the rival's first base and outpost moved to the systems nearest it and shown
    /// as known, a purchase loaded on an outpost freighter and flown part of the way, and a
    /// contact beside the base fought off-screen. A campaign with capital ships has one of
    /// each, the last under way.
    pub fn map_demo(&mut self, ctx: &AppContext) {
        let Some(def) = ctx.content.rules.strategy.as_ref() else { return };
        self.reveal_all = true;
        // A fixed seed: the same map and places every run.
        self.campaign = Campaign::new(def, self.campaign.difficulty, 1);
        let c = &mut self.campaign;
        // Two hours on: the rival starts (its bases and outposts are founded).
        c.advance(def, 2.0);
        let Some(home) = c.bases.first().map(|b| b.system) else { return };
        let here = c.systems[home].pos;
        let mut near: Vec<usize> = (0..c.systems.len()).filter(|&s| s != home && !c.systems[s].hidden).collect();
        let dist = |s: usize| {
            let p = c.systems[s].pos;
            ((p[0] - here[0]).powi(2) + (p[1] - here[1]).powi(2)).sqrt()
        };
        near.sort_by(|a, b| dist(*a).total_cmp(&dist(*b)));
        if let (Some(b), Some(&s)) = (c.aliens.bases.first_mut(), near.first()) {
            b.system = s;
        }
        if let (Some(o), Some(&s)) = (c.aliens.outposts.first_mut(), near.first()) {
            o.system = s;
        }
        // A purchase on its way, from an outpost two systems away (the others' freighters
        // kept busy so that one carries it).
        if let Some(&s) = near.get(1) {
            for (k, o) in c.outposts.iter_mut().enumerate() {
                if k == 0 {
                    o.system = s;
                } else {
                    o.freighter_free = f64::MAX;
                }
            }
        }
        if let Some(i) = (0..def.items.len()).find(|&i| def.items[i].cost > 0.0) {
            let _ = c.buy(def, 0, Product::Item(i), 1);
        }
        c.load_freighters(def);
        c.hours += 6.0;
        // A contact beside the base, intercepted and fought off-screen.
        let id = 9000;
        c.contacts.push(crate::campaign::Contact {
            id,
            raid: 0,
            pos: [here[0] + 900.0, here[1] - 600.0],
            dest: here,
            target_base: None,
            detected: true,
            route: Vec::new(),
            plan: None,
            piece: None,
            leaves_at: None,
        });
        if c.cheat_jump(id).is_ok() {
            if let Err(e) = c.start_offscreen(def, &ctx.content.rules, id) {
                self.say(format!("Map demo: {e}"));
            }
        }
        fleet::demo(&mut self.campaign, def, near.get(2).copied());
        // A probe on station a little off a star, as one sent there by hand is.
        if let (Some(&s), Some(p)) = (near.get(1), self.campaign.probes.list.first_mut()) {
            let [x, y] = self.campaign.systems[s].pos;
            p.pos = [x + 60.0, y - 40.0];
            p.dest = p.pos;
        }
        // The rival's base selected: its info offers Attack (#142).
        if !self.campaign.aliens.bases.is_empty() {
            self.sel = Some(Sel::Alien(AlienPlace::Base(0)));
        }
    }

    /// The star classes' map icons (`star_classes.<id>.icon`), by class index; the
    /// original's are keyed by their corner colour.
    fn star_icons(&mut self, ctx: &AppContext, def: &StrategyDef) -> Vec<Option<Texture2D>> {
        let pack = ctx.content.campaign_pack().unwrap_or(0);
        def.star_classes
            .iter()
            .map(|c| c.icon.as_ref().and_then(|i| self.image_keyed(ctx, i, pack, i.starts_with("original:"))))
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_map(
        &self,
        ui: &Ui,
        def: &StrategyDef,
        r: [f32; 4],
        s: f32,
        origin: Vec2,
        k: f32,
        icons: &[Option<Texture2D>],
    ) {
        if !self.art {
            ui.panel(r[0], r[1], r[2], r[3]);
        }
        let c = &self.campaign;
        let at = |q: [f32; 2]| origin + vec2(q[0], q[1]) * s;
        // Inside the viewport: the rectangle, or the circle within it (a round map).
        let (centre, radius) = (vec2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5), r[2].min(r[3]) * 0.5);
        let round = self.map_round;
        if round {
            // Space behind the stars: the art's viewport is only a frame.
            draw_poly(centre.x, centre.y, 96, radius, 0.0, Color::new(0.01, 0.02, 0.04, 1.0));
        }
        if !self.minimap {
            self.draw_sky(r, round);
        }
        let inside = |p: Vec2| if round { p.distance(centre) <= radius } else { widgets::contains(r, p) };
        let clip_line = |p: Vec2, q: Vec2, w: f32, col: Color| {
            if let Some((p, q)) = clip_segment(p, q, r, round) {
                draw_line(p.x, p.y, q.x, q.y, w, col);
            }
        };
        self.draw_reach(def, &at, s, r);
        for l in (0..def.map.lanes.len()).filter(|&l| c.lane_known(def, l)) {
            let Some((i, j)) = c.lane_ends(def, l) else { continue };
            if c.systems[i].hidden || c.systems[j].hidden {
                continue;
            }
            clip_line(at(c.systems[i].pos), at(c.systems[j].pos), 1.0, Color::new(0.3, 0.35, 0.5, 1.0));
        }
        for b in 0..c.bases.len() {
            // As short lines, so that each is kept inside the map's window.
            let (p, reach) = (at(c.base_pos(b)), c.sensor_range(def, b) * s);
            let on_ring = |k: i32| p + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 64.0) * reach;
            for k in (0..64).filter(|_| reach > 0.0) {
                clip_line(on_ring(k), on_ring(k + 1), 1.0, Color::new(0.2, 0.6, 0.3, 0.5));
            }
        }
        let text_c = ui.colour("text");
        let star = self.star_size(k);
        // How far from its star each thing there stands, on a map that sets them apart.
        let shifts = self.shifts(def, s);
        let shift = |sel: Sel| shifts.iter().find(|(x, _)| *x == sel).map_or(Vec2::ZERO, |(_, by)| *by);
        let apart = !shifts.is_empty();
        for (i, sys) in c.systems.iter().enumerate() {
            let p = at(sys.pos);
            if sys.hidden || !inside(p) {
                continue;
            }
            let class = def.star_classes.iter().position(|x| x.id == sys.class);
            let col = class.map(|c| def.star_classes[c].color).unwrap_or([1.0, 1.0, 0.8]);
            if self.minimap {
                // A point: the minimap shows where, the map what.
                let q = k.max(1.0);
                draw_rectangle(p.x - q * 0.5, p.y - q * 0.5, q, q, Color::new(col[0], col[1], col[2], 1.0));
                continue;
            }
            match class.and_then(|c| icons.get(c)).and_then(Option::as_ref) {
                // The class's icon at its own size (design pixels), centred on the star.
                Some(tex) => {
                    let (w, h) = (tex.width() * k, tex.height() * k);
                    draw_texture_ex(
                        tex,
                        p.x - w / 2.0,
                        p.y - h / 2.0,
                        WHITE,
                        DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() },
                    );
                }
                None => draw_circle(p.x, p.y, star, Color::new(col[0], col[1], col[2], 1.0)),
            }
            if self.sel == Some(Sel::System(i)) {
                draw_circle_lines(p.x, p.y, star + 6.0, 2.0, YELLOW);
            }
            if let Some(col) = def.map.site_colour.filter(|_| self.placing && self.sites.contains(&i)) {
                draw_circle_lines(p.x, p.y, star + 8.0, (0.5 * k).max(1.0), Color::from(col));
            }
            if !self.minimap && self.map_labels.is_none() {
                ui.text_in(&sys.name, p.x + star + 4.0, p.y - 6.0, 16.0 * k, text_c);
            }
        }
        self.draw_veil(def, &at, s, r);
        // The gate to Earth, a ring about its star.
        if let (false, Some(gate)) = (self.minimap, c.gate(def)) {
            let p = at(c.systems[gate].pos);
            if let Some(t) = self.mark_icon(&["gate"]).filter(|_| inside(p)) {
                let tint = def.logistics.as_ref().and_then(|l| l.trade.gate.as_ref()).map_or([1.0; 3], |g| g.color);
                self.draw_mark(t, p, k * 1.5, tint);
            }
        }
        // The fast counter (every 4 ticks) blinks the markers (RQ-UI-21).
        let step = (get_time() * 15.0) as u64;
        let icon = |t: &Texture2D, p: Vec2, dy: f32| {
            let (w, h) = (t.width() * k, t.height() * k);
            let params = DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() };
            draw_texture_ex(t, p.x - w / 2.0, p.y - h / 2.0 + dy, WHITE, params);
        };
        self.draw_ships(&at, &inside, &clip_line, star, k);
        for (i, b) in c.bases.iter().enumerate().filter(|(_, b)| b.ship.is_none()) {
            let p = at(c.systems[b.system].pos);
            if !inside(p) {
                continue;
            }
            if let Some(t) = self.mark_icon(&["base"]).filter(|_| b.ready_at <= c.hours) {
                // On a dark disc over its star: green on yellow would hardly show.
                let half = self.look.as_ref().map_or(3.5, |l| l.mark) * 1.7 * k;
                draw_circle(p.x, p.y, half * 1.12, Color::new(0.01, 0.05, 0.05, 1.0));
                self.draw_mark(t, p, k * 1.7, if i == self.base { [0.45, 1.0, 0.5] } else { [0.3, 0.8, 0.4] });
                continue;
            }
            match &self.marker_tex[0] {
                // The base icon (the original's 902) and, while it is built, a progress bar
                // under it: 15 x 5, red, filled green by the time elapsed (RQ-UI-19).
                Some(t) => {
                    icon(t, p, 0.0);
                    if b.ready_at > c.hours {
                        let total = def.base_types[b.base_type].build_time as f64;
                        let done = (1.0 - (b.ready_at - c.hours) / total.max(1.0)).clamp(0.0, 1.0) as f32;
                        let (x, y, w, h) = (p.x - 7.5 * k, p.y + 10.0 * k, 15.0 * k, 5.0 * k);
                        draw_rectangle(x, y, w, h, Color::from_rgba(150, 0, 0, 255));
                        draw_rectangle(x, y, w * done, h, Color::from_rgba(0, 150, 0, 255));
                    }
                }
                None => {
                    let col =
                        if i == self.base { Color::new(0.3, 1.0, 0.4, 1.0) } else { Color::new(0.2, 0.7, 0.3, 1.0) };
                    let q = star + 4.0;
                    draw_rectangle_lines(p.x - q, p.y - q, q * 2.0, q * 2.0, 2.0, col);
                }
            }
        }
        // The rival's places the player knows of (RQ-UI-19): outposts' blinking marker under
        // the star (917; on 3 of every 6 steps), bases' icon (903).
        if !self.minimap {
            let red = Color::from_rgba(220, 60, 40, 255);
            for (n, o) in c.aliens.outposts.iter().enumerate() {
                let me = Sel::Alien(AlienPlace::Outpost(n));
                let p = at(c.systems[o.system].pos) + shift(me);
                if !inside(p) || !(self.reveal_all || crate::campaign::aliens::known(c, def, o.system)) || step % 6 >= 3
                {
                    continue;
                }
                // (Under its star, or at a place of its own.)
                let below = if apart { -3.0 * k } else { star + 2.0 * k };
                if apart && self.sel == Some(me) {
                    draw_circle_lines(p.x, p.y, 6.0 * k, 2.0, YELLOW);
                }
                match &self.marker_tex[2] {
                    Some(t) => icon(t, p, below + t.height() * k / 2.0),
                    None => draw_rectangle(p.x - 3.5 * k, p.y + below, 7.0 * k, 5.0 * k, red),
                }
            }
            for (k, ab) in c.aliens.bases.iter().enumerate() {
                let me = Sel::Alien(AlienPlace::Base(k));
                let p = at(c.systems[ab.system].pos) + shift(me);
                if self.sel == Some(me) && inside(p) {
                    draw_circle_lines(p.x, p.y, star + 6.0, 2.0, YELLOW);
                }
                if !inside(p) || !(self.reveal_all || crate::campaign::aliens::known(c, def, ab.system)) {
                    continue;
                }
                match &self.marker_tex[1] {
                    Some(t) => icon(t, p, 0.0),
                    None => draw_poly_lines(p.x, p.y, 4, star + 5.0, 0.0, 2.0, red),
                }
            }
            // Freighters on their way with a load (the X-COM plan icon).
            for (n, f) in self.flights.iter().enumerate() {
                let p = at(f.pos) + shift(Sel::Flight(n));
                if !inside(p) {
                    continue;
                }
                if self.freight_mark().is_some() {
                    let next = f.ahead.first().map_or(p, |q| at(*q));
                    self.draw_freighter(Self::flight_colour(def, f), p, next, k, self.sel == Some(Sel::Flight(n)));
                    continue;
                }
                match &self.marker_tex[3] {
                    Some(t) => icon(t, p, 0.0),
                    None => {
                        draw_rectangle(p.x - 2.5 * k, p.y - 2.5 * k, 5.0 * k, 5.0 * k, Color::new(0.5, 0.9, 1.0, 1.0))
                    }
                }
            }
            // Battles in progress (RQ-UI-19): a translucent red square, 5 of every 10 steps.
            if step % 10 < 5 {
                for o in &c.offscreen {
                    let Some(kk) = c.contacts.iter().find(|kk| kk.id == o.contact) else { continue };
                    let p = at(kk.pos);
                    let q = 7.5 * k;
                    draw_rectangle(p.x - q, p.y - q, 2.0 * q, 2.0 * q, Color::from_rgba(255, 50, 50, 64)); // level 25 (%)
                    draw_rectangle_lines(p.x - q, p.y - q, 2.0 * q, 2.0 * q, 1.0, Color::from_rgba(100, 100, 100, 255));
                }
            }
        }
        // Outposts: a marker under the star (the original's 916, 5 x 5; its offset DERIVED).
        if !self.minimap {
            for o in &c.outposts {
                let sys = &c.systems[o.system];
                let p = at(sys.pos);
                // As its star: not when hidden or outside the (round) map.
                if sys.hidden || !inside(p) {
                    continue;
                }
                if let Some(t) = self.mark_icon(&["colony"]) {
                    // Below its star, clear of it.
                    self.draw_mark(t, vec2(p.x, p.y + star + 4.5 * k), k, [0.6, 0.9, 1.0]);
                    continue;
                }
                match &self.outpost_tex {
                    Some(t) => {
                        let (w, h) = (t.width() * k, t.height() * k);
                        let params = DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() };
                        draw_texture_ex(t, p.x - w / 2.0, p.y + star + 2.0 * k, WHITE, params);
                    }
                    None => draw_rectangle(
                        p.x - 2.5 * k,
                        p.y + star + 2.0 * k,
                        5.0 * k,
                        5.0 * k,
                        Color::new(0.6, 0.9, 1.0, 1.0),
                    ),
                }
            }
        }
        // Labels the original's way: only near the cursor, upper-cased, taking turns. (Where things
        // stand apart, `objects`, the one under the pointer is named instead, below.)
        if let (Some((cfg, layout)), false) = (&self.map_labels, self.minimap || self.apart().is_some()) {
            self.draw_map_labels(ui, def, cfg, layout, &at, centre, radius);
        }
        for kk in c.contacts.iter().filter(|kk| c.in_sight(def, kk)) {
            // A visitor is nobody's enemy yet: it has a colour of its own.
            let visitor = c.is_visitor(kk.id);
            let tint = if visitor { Color::new(0.75, 0.85, 1.0, 1.0) } else { Color::new(1.0, 0.3, 0.3, 1.0) };
            let mut from = at(kk.pos);
            for q in c.way_shown(def, kk) {
                let to = at(q);
                clip_line(from, to, 1.0, Color { a: 0.5, ..tint });
                from = to;
            }
            let p = at(kk.pos) + shift(Sel::Contact(kk.id));
            if !inside(p) {
                continue;
            }
            // Its icon, or its two in turn (the original's alien plans, 608 / 609).
            let second = self.marker_tex[6].as_ref().filter(|_| step % 2 == 1);
            match second.or(self.marker_tex[4].as_ref()) {
                Some(t) => {
                    // In a red ring, as the original's.
                    if !self.minimap {
                        let ring = if visitor { tint } else { Color::from_rgba(196, 23, 43, 255) };
                        draw_circle_lines(p.x, p.y, 6.0 * k, 1.5 * k, ring);
                    }
                    icon(t, p, 0.0)
                }
                None => draw_triangle(
                    vec2(p.x, p.y - 7.0),
                    vec2(p.x - 6.0, p.y + 5.0),
                    vec2(p.x + 6.0, p.y + 5.0),
                    if visitor { tint } else { RED },
                ),
            }
            if self.sel == Some(Sel::Contact(kk.id)) {
                draw_circle_lines(p.x, p.y, 12.0, 2.0, YELLOW);
            }
            // With the original's labels its name shows on hover only.
            if self.map_labels.is_none() && !self.minimap {
                ui.text_in(&def.raids[kk.raid].name, p.x + 8.0, p.y + 14.0, 14.0 * k, Color::new(1.0, 0.5, 0.5, 1.0));
            }
        }
        let stages = def.logistics.as_ref().map_or(0, |l| l.stages.len());
        for (f, fac) in c.logistics.facilities.iter().enumerate().filter(|(f, _)| c.facility_known(def, *f)) {
            if apart {
                let p = at(c.systems[fac.system].pos) + shift(Sel::Facility(f));
                if let Some(l) = def.logistics.as_ref().filter(|_| inside(p)) {
                    self.draw_facility_mark(l, f, p, k);
                }
                continue;
            }
            let p = at(c.systems[fac.system].pos) + vec2(star + 8.0, star + 4.0);
            // (On the minimap they would hide the stars.)
            if inside(p) && !(self.minimap && self.look.is_some()) {
                let col = if fac.ready_at > c.hours { GRAY } else { ORANGE };
                draw_poly_lines(p.x, p.y, 4, 6.0, 45.0, 2.0, col);
                // Under construction: one pip per stage under the marker, the stages
                // reached filled (R-STR-022).
                if let Some(st) = def.logistics.as_ref().and_then(|l| c.construction_stage(l, f)) {
                    for i in 0..stages {
                        let x = p.x - (stages as f32 - 1.0) * 2.5 + i as f32 * 5.0;
                        if i <= st {
                            draw_circle(x, p.y + 10.0, 1.8, ORANGE);
                        } else {
                            draw_circle_lines(x, p.y + 10.0, 1.8, 1.0, GRAY);
                        }
                    }
                }
            }
        }
        for (v, cv) in c.logistics.convoys.iter().enumerate() {
            let p = at(cv.pos) + shift(Sel::Convoy(v));
            if inside(p) && self.freight_mark().is_some() {
                let next = cv.route.first().map_or(p, |q| at(*q));
                let colour = def.logistics.as_ref().map_or([1.0; 3], |l| l.colour_of(cv.owner));
                self.draw_freighter(colour, p, next, k, self.sel == Some(Sel::Convoy(v)));
            } else if inside(p) {
                draw_circle(p.x, p.y, 4.0, GOLD);
                if self.sel == Some(Sel::Convoy(v)) {
                    draw_circle_lines(p.x, p.y, 10.0, 2.0, YELLOW);
                }
            }
        }
        for (i, sv) in c.logistics.surveys.iter().enumerate() {
            let p = at(sv.pos) + shift(Sel::Survey(i));
            if inside(p) {
                draw_circle_lines(p.x, p.y, 4.0, 1.5, SKYBLUE);
                if apart && self.sel == Some(Sel::Survey(i)) {
                    draw_circle_lines(p.x, p.y, 10.0, 2.0, YELLOW);
                }
            }
        }
        if !self.minimap {
            self.draw_probes(def, &at, &clip_line, &inside, s, &shift);
        }
        // Colonies: a small dome beside the star.
        for &s in c.colonies.settled.iter().filter(|_| !self.minimap) {
            let p = at(c.systems[s].pos) + vec2(-(star + 7.0 * k), star * 0.5);
            if let Some(t) = self.mark_icon(&["colony"]).filter(|_| inside(p)) {
                self.draw_mark(t, p, k, [0.7, 0.95, 0.3]);
            } else if inside(p) {
                draw_circle_lines(p.x, p.y, 3.5 * k, 1.5, LIME);
                draw_line(p.x - 5.0 * k, p.y + 3.5 * k, p.x + 5.0 * k, p.y + 3.5 * k, 1.5, LIME);
            }
        }
        // Colony ships: a ring with a dot, and the way ahead.
        for (i, s) in c.colonies.ships.iter().enumerate() {
            let p = at(s.pos);
            let mut from = p;
            for q in &s.route {
                clip_line(from, at(*q), 1.0, Color { a: 0.4, ..LIME });
                from = at(*q);
            }
            let p = p + shift(Sel::Colony(i));
            if inside(p) {
                draw_circle_lines(p.x, p.y, 6.0, 1.5, LIME);
                draw_circle(p.x, p.y, 2.5, LIME);
                if self.sel == Some(Sel::Colony(i)) {
                    draw_circle_lines(p.x, p.y, 10.0, 2.0, YELLOW);
                }
            }
        }
        self.draw_squadrons(def, &at, &inside, &clip_line, k, &shift);
        if self.traffic && !self.minimap {
            self.draw_traffic(ui, def, r, &at, k);
        }
        if !self.minimap {
            self.draw_threats(ui, def, r, &at, k);
        }
        // Hover: the name of what is under the mouse. A map with `labels` that sets things apart
        // writes it over the thing itself; any other puts it in a box beside the pointer.
        let mouse = self.map_cursor();
        let under = if inside(mouse) { self.pick(def, mouse, s, origin, 18.0) } else { None };
        if !self.minimap {
            self.under_mouse.set(under);
        }
        match (under, self.map_labels.as_ref().filter(|_| self.apart().is_some())) {
            (Some(_), Some(_)) if self.minimap => {}
            (Some(sel), Some((cfg, layout))) => {
                let mut place = None;
                self.each_placed(def, s, |q, x, _, by| {
                    if x == sel {
                        place = Some((at(q) + by, by.y > 0.0));
                    }
                });
                if let Some((p, below)) = place {
                    let (rise, colour) = match sel {
                        Sel::System(_) => (cfg.rise, cfg.colour),
                        Sel::Contact(id) if !c.is_visitor(id) => (cfg.rise, [1.0, 0.45, 0.4, 1.0]),
                        _ => (cfg.rise, cfg.base_colour),
                    };
                    // What stands below its star has its name below it, clear of the star.
                    let rise = if below { -cfg.base_rise } else { rise };
                    let layout = &layout.resized(cfg.size);
                    let d = (p - layout.offset) / layout.scale;
                    self.draw_label(
                        ui,
                        cfg,
                        layout,
                        &self.name_of(def, sel),
                        [d.x, d.y],
                        rise,
                        colour,
                        (centre, radius),
                    );
                }
            }
            (Some(sel), None) => {
                let name = self.name_of(def, sel);
                let tw = ui.measure(&name, 15.0 * k) + 12.0;
                draw_rectangle(mouse.x + 14.0, mouse.y - 4.0, tw, 22.0 * k, Color::new(0.0, 0.0, 0.0, 0.8));
                ui.text_in(&name, mouse.x + 20.0, mouse.y + 13.0 * k, 15.0 * k, WHITE);
            }
            _ => {}
        }
        // Legend (not over a campaign's own art).
        if !self.art {
            let ly = r[1] + r[3] - 16.0 * k;
            ui.text_in(
                "square: base   red: hostile   gold: convoy   blue: survey/craft   diamond: facility   wheel: zoom   right-drag: pan",
                r[0] + 10.0,
                ly,
                12.0 * k,
                ui.colour("dim"),
            );
        }
    }
}

/// The history size of a screen set: the first screen's `history`, else the original's 29.
fn history_limit(rules: &crate::content::rules::Ruleset, first: &str) -> usize {
    rules.screens.iter().find(|s| s.id == first).and_then(|s| s.history).unwrap_or(super::history::DEFAULT_LIMIT)
}

/// A prompt (`widgets::modal_kind`) that plays the skin's sound for its button when one is
/// chosen by a click: a capsule's, else a text button's (RQ-UI-09).
fn ask(ctx: &AppContext, input: &Input, kind: &str, title: &str, body: &str, buttons: &[&str]) -> Option<usize> {
    let chosen = widgets::modal_kind(&ctx.ui, input, kind, title, body, buttons);
    if chosen.is_some() && input.clicked {
        let s = &ctx.ui.skin.sounds;
        let capsule = ctx.ui.skin.dialog.as_ref().is_some_and(|d| d.capsule.is_some());
        let sound = if capsule { s.capsule.as_deref() } else { s.text_button.as_deref() };
        play_ui(ctx, None, sound);
    }
    chosen
}

/// A date as the original's readouts show it: `JAN 01, 2067`.
pub(super) fn date_text(d: crate::content::strategy::Date) -> String {
    let month = MONTHS.get(d.month.max(1) as usize - 1).copied().unwrap_or_default().to_uppercase();
    format!("{month} {:02}, {}", d.day, d.year)
}

/// The months' short names.
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// The rows of status report `k` (0 income … 5 player status) from the campaign's state,
/// about one `month` (an index into its `history`) or, with `None`, up to now.
fn report_rows(c: &mut Campaign, def: &StrategyDef, k: u8, month: Option<usize>) -> Vec<Row> {
    use crate::campaign::shown;
    let line = |s: String| Row::new(s, Act::None);
    let mut rows = Vec::new();
    match k {
        // Income: the monthly reports, newest first.
        0 => {
            for m in c
                .messages
                .iter()
                .rev()
                .filter(|m| m.kind == MessageKind::Monthly && period::within(c, def, m.hour, month))
            {
                let d = def.start.date.plus_days((m.hour / 24.0) as u32);
                rows.push(line(format!("{d}  {}", m.text.trim_start_matches("Monthly report: "))));
            }
            if rows.is_empty() {
                rows.push(line("No monthly report yet".into()));
            }
        }
        // Finance: the five series the graph can show, picked by selecting a row (§13.1),
        // with the chosen month's figures, or this month's so far.
        1 => {
            // (A closed month's balance and score are in its record.)
            let now = crate::campaign::MonthRecord { balance: c.money, score: c.month_score, ..c.this_month };
            let m = month.and_then(|m| c.history.get(m)).unwrap_or(&now);
            rows.push(line(format!("Income: {}", money(shown(m.income)))));
            rows.push(line(format!("Expenditure: {}", money(shown(m.spent)))));
            rows.push(line(format!("Maintenance: {}", money(shown(m.maintenance)))));
            rows.push(line(format!("Balance: {}", money(shown(m.balance)))));
            rows.push(line(format!("Score: {:+.0}", shown(m.score))));
        }
        // The rival's activity: the contacts on the sensors and the raids struck.
        2 => {
            if let Some(m) = month {
                let seen = c.history.get(m).unwrap_or(&c.this_month).alien;
                rows.push(line(format!("Sightings: {seen}")));
            }
            // (The contacts are of now.)
            let now = month.is_none_or(|m| m == c.history.len());
            for kk in c.contacts.iter().filter(|kk| c.in_sight(def, kk) && now) {
                let to = kk.target_base.map(|b| format!(" -> {}", c.bases[b].name)).unwrap_or_default();
                rows.push(line(format!("{}{to}", def.raids[kk.raid].name)));
            }
            for m in c
                .messages
                .iter()
                .rev()
                .filter(|m| period::within(c, def, m.hour, month))
                .filter(|m| m.kind == MessageKind::Raid)
                .take(20)
            {
                rows.push(line(m.text.clone()));
            }
            if rows.is_empty() {
                rows.push(line(def.words.nothing_seen.clone()));
            }
        }
        // The player's side: battles, craft and pilots.
        3 => {
            if let Some(m) = month {
                let flown = c.history.get(m).unwrap_or(&c.this_month).xcom;
                rows.push(line(format!("Missions launched: {flown}")));
                return rows;
            }
            rows.push(line(format!("Battles won: {}", c.story.battles_won)));
            for cr in &c.craft {
                rows.push(line(format!("{} at {}", cr.name, c.bases[cr.base].name)));
            }
            for p in c.pilots.iter().filter(|p| p.state != PilotState::Dead) {
                rows.push(line(format!("{}: {} kills, {} missions", p.name, p.kills, p.missions)));
            }
        }
        // Outposts: each outpost (RQ-S-04), its system, OPPs, funding, the month's income
        // and state (the original's lines, S_GREP_238 - 243; the columns DERIVED); without
        // outposts, the bases.
        4 => {
            for (k, o) in c.outposts.iter().enumerate() {
                let sys = &c.systems[o.system].name;
                let pays = def.outposts.as_ref().map_or(0.0, |r| o.income(r, c.hours));
                let state = if pays > 0.0 { "paying" } else { "new" };
                rows.push(line(format!("Outpost {} in the {sys} system", k + 1)).cells(vec![
                    format!("Outpost {}", k + 1),
                    sys.clone(),
                    o.opps.len().to_string(),
                    format!("{:.0}%", o.funding * 100.0),
                    money(shown(pays)),
                    state.to_string(),
                ]));
            }
            if c.outposts.is_empty() {
                for b in &c.bases {
                    let state = if b.ready_at > c.hours { "under construction" } else { "operating" };
                    rows.push(line(format!("{} in the {} system", b.name, c.systems[b.system].name)).cells(vec![
                        b.name.clone(),
                        c.systems[b.system].name.clone(),
                        b.modules.len().to_string(),
                        String::new(),
                        String::new(),
                        state.to_string(),
                    ]));
                }
            }
        }
        // Player status: the pilots with their skill rank, then the losses (§13.1).
        _ if def.reports.as_ref().is_some_and(|r| !r.player.is_empty()) => rows = player_report(c, def),
        _ => {
            for p in c.pilots.iter().filter(|p| p.state != PilotState::Dead) {
                let rank = def
                    .pilots
                    .as_ref()
                    .and_then(|r| r.ranks.get(Campaign::rank(def, p)))
                    .map(|r| r.0.clone())
                    .unwrap_or_default();
                rows.push(line(format!("{}: {rank}, {} kills, {} missions", p.name, p.kills, p.missions)));
            }
            let dead = c.pilots.iter().filter(|p| p.state == PilotState::Dead).count();
            rows.push(line(format!("Pilots killed in action: {dead}")));
            rows.push(line(format!("Score {:.0} ({:+.0} this month)", shown(c.score), shown(c.month_score))));
        }
    }
    rows
}

/// The report about the player as the campaign writes it (`reports.player`).
fn player_report(c: &Campaign, def: &StrategyDef) -> Vec<Row> {
    use crate::content::strategy::reports::Figure;
    let mut rows = Vec::new();
    // (`~` parts the columns of a line; in the original's own texts it has become a new line.)
    let mut line = |text: String| {
        let cells: Vec<String> = text.split(['~', '\n']).map(|s| s.trim_end().to_string()).collect();
        rows.push(Row::new(text.replace(['~', '\n'], " "), Act::None).cells(cells));
    };
    for l in def.reports.iter().flat_map(|r| &r.player) {
        let say = |n: f64| l.text.replacen("%d", &format!("{n:.0}"), 1).replace("%%", "%");
        match &l.figure {
            Figure::None => line(l.text.clone()),
            Figure::Count(of) => line(say(of.iter().map(|k| c.figure(k)).sum())),
            Figure::Ratio(part, whole) => {
                let whole = c.figure(whole);
                line(say(if whole > 0.0 { c.figure(part) * 100.0 / whole } else { 0.0 }));
            }
            Figure::Pilots => {
                for p in c.pilots.iter().filter(|p| p.state != PilotState::Dead) {
                    let ranks = def.pilots.as_ref().map(|r| &r.ranks);
                    let rank = ranks.and_then(|r| r.get(Campaign::rank(def, p))).map_or("", |r| r.0.as_str());
                    line(format!(" ~{}~{rank}", p.name));
                }
            }
        }
    }
    rows
}

/// A notice kind's name (`dialog.styles` and `clock.ask_for` use these).
fn notice_name(kind: NoticeKind) -> &'static str {
    NoticeKind::NAMES.iter().find(|(_, k)| *k == kind).map_or("other", |(n, _)| n)
}

/// Plays a control's interface sound: its own (`none`: silent), else the skin's default.
fn play_ui(ctx: &AppContext, own: Option<&str>, default: Option<&str>) {
    match own {
        Some("none") => {}
        Some(name) => ctx.sounds.play_ui(name),
        None => {
            if let Some(name) = default {
                ctx.sounds.play_ui(name);
            }
        }
    }
}

/// Draws a hover help box for the control `rect` (design space) with the cursor at
/// `cursor_x`: the skin's tooltip style, lines split at `~` (or newlines).
fn draw_floater(
    ctx: &AppContext,
    tip: &str,
    rect: [f32; 4],
    cursor_x: i32,
    layout: &crate::hud::Layout,
    buf: &mut Vec<text::Placed>,
) {
    let ui = &ctx.ui;
    let Some(style) = ui.skin.tooltip.as_ref() else { return };
    let Some(sheet) = style.font.as_deref().and_then(|f| ui.sheet(f)) else { return };
    let face = sheet.face();
    let text = ctx.content.text.resolve(tip).unwrap_or_else(|k| k);
    let lines: Vec<&str> = text.split(['~', '\n']).collect();
    let widths: Vec<i32> = lines.iter().map(|l| text::width(&face, l, false)).collect();
    let (b, at) = floater::tip_box(&widths, rect.map(|v| v as i32), cursor_x, style.right);
    let s = layout.rect(b.map(|v| v as f32));
    let c = |v: [f32; 4]| Color::new(v[0], v[1], v[2], v[3]);
    draw_rectangle(s[0], s[1], s[2], s[3], c(style.fill));
    draw_rectangle_lines(s[0], s[1], s[2], s[3], 1.0, c(style.frame));
    buf.clear();
    for (l, [x, y]) in lines.iter().zip(at) {
        // `y` is the line's top: the DrawText anchor is the glyph top + the font's `top`.
        text::draw_text(&face, l, x, y + face.top, text::Align::Left, false, buf);
    }
    ui.draw_glyphs(sheet, buf, layout, WHITE);
}

/// A widget's rect in its design space: a placed sprite's from its image's size
/// (`app::button::sprite_rect`), else its `rect`.
fn widget_rect(wd: &crate::content::screens::WidgetDef, tex: Option<&Texture2D>) -> [f32; 4] {
    match (wd.place, tex) {
        (Some(p), Some(t)) => button::sprite_rect(p, t.width(), t.height()),
        _ => wd.rect,
    }
}

/// Draws a widget's image: a placed sprite at its own size centred on its rect (state
/// images are drawn centred, as the exe draws them), anything else stretched over it.
pub(super) fn draw_widget_image(tex: &Texture2D, wd: &crate::content::screens::WidgetDef, layout: &crate::hud::Layout) {
    let d = match wd.place {
        Some(p) => {
            let r = button::sprite_rect(p, tex.width(), tex.height());
            // Centred: the rect is the image plus 1 px all round.
            [r[0] + 1.0, r[1] + 1.0, tex.width(), tex.height()]
        }
        None => wd.rect,
    };
    let s = layout.rect(d);
    draw_texture_ex(
        tex,
        s[0],
        s[1],
        WHITE,
        DrawTextureParams { dest_size: Some(vec2(s[2], s[3])), ..Default::default() },
    );
}

/// Draws a widget's text in its sheet font by the original's anchor rules (RQ-UI-04):
/// at its `at` anchor (DrawText) or in its rect (DrawTextRect). `false` when the widget
/// names no sheet font, or the skin has none by that name (the caller then falls back
/// to the TrueType path). `buf` is reused every frame to avoid allocating.
pub(super) fn sheet_text(
    ui: &Ui,
    wd: &crate::content::screens::WidgetDef,
    s: &str,
    layout: &crate::hud::Layout,
    buf: &mut Vec<text::Placed>,
) -> bool {
    let Some(sheet) = wd.font.as_deref().and_then(|f| ui.sheet(f)) else { return false };
    let face = sheet.face();
    let align = text::Align::parse(&wd.align);
    buf.clear();
    match wd.at {
        Some([x, y]) => text::draw_text(&face, s, x as i32, y as i32, align, wd.monospace, buf),
        None => {
            let r = wd.rect.map(|v| v as i32);
            text::draw_text_rect(&face, s, r, align, wd.monospace, buf)
        }
    }
    let tint = wd.colour.map_or(WHITE, |c| Color::new(c[0], c[1], c[2], c[3]));
    ui.draw_glyphs(sheet, buf, layout, tint);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pan_centres_any_point_whatever_the_window() {
        // What `centre_map` relies on: the free view's pan does not depend on the window.
        let points = [[-40.0, 10.0], [60.0, 90.0], [0.0, 30.0]];
        let middle = |r: [f32; 4]| {
            let (scale, off) = map_transform(&points, r);
            [(r[0] + r[2] * 0.5 - off[0]) / scale, (r[1] + r[3] * 0.5 - off[1]) / scale]
        };
        for r in [[0.0, 0.0, 100.0, 100.0], [30.0, 7.0, 640.0, 200.0]] {
            let m = middle(r);
            assert!((m[0] - 10.0).abs() < 0.01 && (m[1] - 50.0).abs() < 0.01, "{m:?}");
        }
    }

    #[test]
    fn every_list_source_has_its_list() {
        // (The debriefing's table is no list of rows to choose from: `ledger.rs` draws it.)
        for s in crate::content::screens::LIST_SOURCES.iter().filter(|s| **s != "debriefing") {
            assert!(tab_of(s).is_some(), "{s}");
        }
    }

    #[test]
    fn lines_end_at_the_edge_of_the_maps_window() {
        let r = [0.0, 0.0, 100.0, 100.0];
        let cut = |p: [f32; 2], q: [f32; 2], round| {
            clip_segment(p.into(), q.into(), r, round).map(|(p, q)| [p.x, p.y, q.x, q.y].map(|v| v.round() as i32))
        };
        for round in [false, true] {
            assert_eq!(cut([-50.0, 50.0], [150.0, 50.0], round), Some([0, 50, 100, 50]), "across");
            assert_eq!(cut([40.0, 50.0], [60.0, 50.0], round), Some([40, 50, 60, 50]), "inside: whole");
            assert_eq!(cut([-50.0, 200.0], [150.0, 200.0], round), None, "past it");
            assert_eq!(cut([-90.0, 50.0], [-10.0, 50.0], round), None, "stops short of it");
            assert!(cut([50.0, 50.0], [50.0, 50.0], round).is_some());
        }
        // The corner is in the rectangle and outside the circle.
        assert_eq!((cut([5.0, 5.0], [5.0, 5.0], false).is_some(), cut([5.0, 5.0], [5.0, 5.0], true)), (true, None));
    }

    #[test]
    fn the_map_fits_its_rectangle_centred() {
        let pts = [[0.0, 0.0], [1000.0, 500.0]];
        let (s, off) = map_transform(&pts, [100.0, 50.0, 400.0, 400.0]);
        // Width-limited: 1000 units into 80% of 400 px.
        assert!((s - 0.32).abs() < 1e-5, "{s}");
        let p = |q: [f32; 2]| [off[0] + q[0] * s, off[1] + q[1] * s];
        assert!((p([0.0, 0.0])[0] - 140.0).abs() < 1e-3 && (p([1000.0, 0.0])[0] - 460.0).abs() < 1e-3);
        let mid = p([500.0, 250.0]);
        assert!((mid[0] - 300.0).abs() < 1e-3 && (mid[1] - 250.0).abs() < 1e-3, "centred: {mid:?}");
    }

    #[test]
    fn money_has_thousands_separators() {
        assert_eq!(money(2500000.0), "2,500,000");
        assert_eq!(money(-1234.4), "-1,234");
        assert_eq!(money(999.0), "999");
    }
}
