//! # Screen layouts: `screens.<id>` (Stage 6.1, R-CPN-011)
//!
//! The engine provides each strategy screen's logic and widgets; a pack decides where
//! the widgets go. A layout names a **design space** (the size the rectangles are
//! written in, scaled to the window and centred, as cockpits are) and a rectangle per
//! widget:
//!
//! ```yaml
//! screens:
//!   starmap:
//!     design: [1280, 720]
//!     background: images/ui/starmap_frame.png   # optional, drawn over the whole space
//!     widgets:
//!       top: [0, 0, 1280, 44]        # date, funds, time controls
//!       map: [8, 52, 790, 660]       # the star map
//!       nav: [806, 52, 466, 72]      # buttons to the other screens
//!       info: [806, 132, 466, 212]   # the selected object, with its actions
//!       panel: [806, 352, 466, 360]  # the open screen's list
//! ```
//!
//! A widget a pack leaves out keeps the engine's place ([`default_starmap`]), so a mod
//! can move one panel without restating the rest.

use super::schema::{f, Get, Ty};
use starmap::{Backdrop, Details, PanDef};

pub mod battle;
pub mod boxes;
pub mod lab;
pub mod starmap;
pub mod system;

/// What a widget is (Stage 6.9: the original-style screens).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetKind {
    /// A picture (state images optional).
    Image,
    /// A button: state images and an action.
    Button,
    /// A live value as text: `date`, `time`, `money`, `score`, `base`, `day` …
    Value,
    /// Fixed text (a text key), wrapped.
    Text,
    /// A panel's list (`source`: bases, research, build, market, factory, hangar,
    /// contacts, supply, archive, reports, messages), with its actions as buttons.
    List,
    /// The star map (`shape: round` clips it to the circle inside the rectangle).
    Map,
    /// The selected object's details and actions.
    Info,
    /// A check row (the original's TextButton2): a lamp that toggles, its label 20 px
    /// to the right.
    Check,
    /// An animation: its `frames` in turn, one every `interval` ticks (RQ-UI-12).
    Anim,
    /// A status report's line graph of a month-by-month `source` (`income`, `finance`,
    /// `alien`, `xcom`), labels in `font` (D-27).
    Graph,
    /// The CSD's view knob (`knob:`): clicked at one of its stops, it sets the map's zoom
    /// level (§14.5).
    Knob,
    /// The ball that moves the map's view (`pan:`, [`starmap::PanDef`]).
    Pan,
    /// A turning 3D model in its rectangle (`source: base`, the current base with its
    /// modules, or `source: selected`, what the screen's list has selected).
    Model,
    /// The current base in a box; a click drops the list of bases down.
    Dropdown,
    /// How full something is (`source: music`, …): one of its `frames`, or its picture
    /// moved along its `travel` (a slider). On the menus' pages (`app::pages`).
    Gauge,
    /// A column of headings with live values under them (`facts:`).
    Facts,
    /// The chosen pilot's stats as rows of ticks (`stats:`).
    Stats,
    /// The bases and the topic each one researches (`stations:`).
    Stations,
}

/// A view knob (the CSD's control 101, `unknowns-2026-11.md` §14.5): its turning `frames`
/// (rows N … N + count − 1) at the widget's `pos`; clicked within `reach` px of a stop,
/// it turns to that stop and sets the map's level (stop k = level k; the last stop past
/// the map's `zoom_levels` is the system picture). A lamp per stop (off / on rows,
/// `unavailable` on a stop that cannot be chosen), centred on the stop.
#[derive(Debug, Clone, PartialEq)]
pub struct KnobDef {
    pub frames: String,
    pub count: u32,
    pub stops: Vec<[f32; 2]>,
    pub reach: f32,
    pub lamps_off: Vec<String>,
    pub lamps_on: Vec<String>,
    pub unavailable: Option<String>,
}

/// The colours of a `graph` and of an activity `map` (`chart:`). Without the key they are
/// the greens of the original's report screens.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartColours {
    /// The lines behind the graph.
    pub grid: [f32; 4],
    /// The axes, their ticks and the year brackets.
    pub axis: [f32; 4],
    /// The numbers, months and legends.
    pub text: [f32; 4],
    /// The finance report's low and high lines.
    pub mark: [f32; 4],
    /// An activity map's cells: none, 1 – 5, 6 – 15, 16+ a month.
    pub levels: [[f32; 4]; 4],
}

impl Default for ChartColours {
    fn default() -> ChartColours {
        let rgb = |r: u8, g: u8, b: u8| [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0];
        ChartColours {
            grid: rgb(0, 50, 0),
            axis: rgb(0, 100, 0),
            text: rgb(0, 200, 0),
            mark: rgb(0, 150, 0),
            levels: [rgb(70, 70, 70), rgb(0, 200, 0), rgb(200, 200, 0), rgb(220, 40, 0)],
        }
    }
}

/// How a map labels its objects (the original's CSD, `notes/re/unknowns-2026-11.md` §1.3):
/// on hover only — objects inside a `box` × `box` square around the cursor, inside the
/// round viewport — upper-cased, centred `rise` px above a star (`base_rise` above a
/// base), kept `margin` px inside the circle, several taking turns every `cycle` ticks.
#[derive(Debug, Clone, PartialEq)]
pub struct MapLabels {
    pub font: Option<String>,
    pub colour: [f32; 4],
    pub base_colour: [f32; 4],
    pub rise: i32,
    pub base_rise: i32,
    pub box_size: i32,
    pub cycle: u32,
    pub margin: i32,
    /// How large the text over the map is drawn: 1 is the font's own size, 0.5 half of it.
    pub size: f32,
}

impl Default for MapLabels {
    /// The original's: stars RGB(160,160,0) 20 px up, bases RGB(120,120,0) 8 px up, a
    /// 30 px box, turns every 15 map-counter steps of 4 ticks, 3 px inside the circle.
    fn default() -> Self {
        MapLabels {
            font: None,
            colour: [160.0 / 255.0, 160.0 / 255.0, 0.0, 1.0],
            base_colour: [120.0 / 255.0, 120.0 / 255.0, 0.0, 1.0],
            rise: 20,
            base_rise: 8,
            box_size: 30,
            cycle: 60,
            margin: 3,
            size: 1.0,
        }
    }
}

/// Where a sprite widget is placed (the size comes from its image).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    /// Centred on a point (the original's SpriteButtonC).
    Centre([f32; 2]),
    /// The image's top-left at a point (SpriteButtonTL).
    TopLeft([f32; 2]),
}

/// What a button does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiAction {
    /// Opens another screen (or dialog) of the set, remembering this one for Back.
    Open(String),
    /// `menu(<screen>)`: a menu-bar switch — a run of them remembers only the first
    /// screen left (RQ-UI-15).
    MenuOpen(String),
    /// `replace(<screen>)`: switch without remembering this screen.
    Replace(String),
    /// Closes this screen or dialog (back to the one under it).
    Back,
    /// Sets the campaign clock's speed: an index into `clock.speeds` (0 = the first).
    Speed(usize),
    Save,
    /// `game_menu`: the box with Save game, Load game and Main menu.
    GameMenu,
    Menu,
    /// Opens the testbed's single-screen layout.
    Testbed,
    /// Shows or hides the supply ships' routes on the map.
    Traffic,
    /// `list(prev)`, `list(next)`: moves the screen's list selection one row (the
    /// original's one-at-a-time panels, Bases' 401 / 402); `list(act)` runs the selected
    /// row's first action.
    List(ListOp),
    /// `hide(<panel>)`, `show(<panel>)`: hides or shows the widgets of a `panel` (Bases'
    /// 400 closes its side panel).
    Hide(String),
    Show(String),
    /// `toggle(<panel>)`: shows it if it is hidden, else hides it.
    Toggle(String),
    /// `order(submit)`, `order(cancel)`: places or clears the order form that a list's
    /// editable (`#`) column fills in.
    Order(OrderOp),
    /// `base(prev)`, `base(next)`: the current base.
    Base(i32),
    /// `base(rename)`: names the current base; `base(dismantle)`: takes it down, after a
    /// question.
    BaseName,
    BaseGone,
    /// `craft(best)`, `craft(clear)`, `craft(remove)`: fits the chosen craft with the best
    /// in store, empties all its hard points, or empties the chosen one.
    Craft(CraftOp),
    /// `overlay(normal)`, `overlay(defences)`, `overlay(damage)`: what the base's 3D view
    /// points out (a number: 0, 1, 2).
    Overlay(u8),
    /// `overlay(next)`: the next of the three.
    OverlayNext,
    /// `view(<yaw>, <pitch>)`: the screen's 3D view seen from there, whole degrees.
    View([i32; 2]),
    /// `turn(left | right | up | down)`: the 3D view turned a little that way (steps of yaw
    /// and pitch); `zoom(in | out)`: seen from nearer or farther.
    Turn([i32; 2]),
    Zoom(i32),
    /// `category(prev)`, `category(next)`: the databank's heading.
    Category(i32),
    /// `category(<n>)`: that heading, counted from 0; `category(<n>, <screen>)` opens the
    /// screen at it.
    Heading(usize, Option<String>),
    /// `battle(launch)`: flies the battle the briefing is about; `battle(abort)`: back to
    /// the prompt it was started from.
    Battle(bool),
    /// `mission(launch)`: sends the craft chosen in the launch dialog; `mission(cancel)`:
    /// none.
    Mission(bool),
    /// `probe(retire)`: the selected probe destroys itself, once the player has confirmed it.
    ProbeRetire,
    /// `mission(choose)`: the launch dialog first, its target afterwards on the map.
    MissionChoose,
    /// `mission(lead)`: the next of the chosen craft becomes the one the player flies.
    MissionLead,
    /// `title(<item>)`: an item of the main menu ([`TITLE_ITEMS`]), on the screen
    /// `campaign.menu.screen` names.
    Title(String),
    /// `option(<row>)`, `option_back(<row>)`: steps a row of the options or of the
    /// simulator's setup ([`OPTION_ROWS`]) on (`true`) or back.
    Option(String, bool),
    /// `new_base`: opens the campaign's first screen (its map) to choose a site.
    NewBase,
    /// `topic(prev)`, `topic(next)`, `topic(assign)`: the topic a research screen shows, and
    /// the current base set to work on it; `links(up)`, `links(down)`: its downlinks.
    Topic(TopicOp),
    /// `destination`: the next base to send transfers to.
    Destination,
    /// `origin`: the next place transfers leave from; `swap`: *From* and *To* change places;
    /// `carrier`: the next kind of supply ship (all three with `logistics.carriers`).
    Origin,
    Swap,
    Carrier,
    /// `period(prev)`, `period(next)`: the month the reports are about, earlier or later.
    Period(i32),
}

/// The main menu's items, as `title(<item>)` names them.
pub const TITLE_ITEMS: [&str; 9] =
    ["continue", "new", "load", "battles", "simulator", "options", "intro", "credits", "quit"];

/// The rows `option(<row>)` steps: the options page's, then the simulator's. `music_on`
/// switches the music off and on again; `controls` opens the controls page.
pub const OPTION_ROWS: [&str; 18] = [
    "campaign",
    "difficulty",
    "physics",
    "music",
    "music_on",
    "effects",
    "fullscreen",
    "layout",
    "controls",
    "tablet",
    "mission",
    "ship",
    "environment",
    "asteroids",
    "minefield",
    "black_hole",
    "ion_storm",
    "force",
];

/// What `craft(…)` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftOp {
    Best,
    Clear,
    Remove,
    /// `craft(rename)`, `craft(save)`, `craft(delete)`: names the craft; saves its fit under
    /// a name; forgets the saved fit selected in the list.
    Rename,
    Save,
    Delete,
}

/// What `topic(…)` and `links(…)` do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopicOp {
    Prev,
    Next,
    Assign,
    LinkUp,
    LinkDown,
}

/// What `order(…)` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderOp {
    Submit,
    Cancel,
}

/// What `list(…)` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListOp {
    Prev,
    Next,
    /// A page up or down (an icon grid's arrows).
    PageUp,
    PageDown,
    /// The selected row's text a line up or down.
    TextUp,
    TextDown,
    /// The selected row's n-th action (0 = the first).
    Act(usize),
}

impl WidgetDef {
    /// The widget moved by (dx, dy) in the design space.
    pub fn moved(&self, dx: f32, dy: f32) -> WidgetDef {
        let mut w = self.clone();
        w.rect[0] += dx;
        w.rect[1] += dy;
        w.hot = w.hot.map(|[x, y, a, b]| [x + dx, y + dy, a, b]);
        w.place = w.place.map(|p| match p {
            Place::Centre([x, y]) => Place::Centre([x + dx, y + dy]),
            Place::TopLeft([x, y]) => Place::TopLeft([x + dx, y + dy]),
        });
        w
    }
}

impl UiAction {
    /// Parses `open(bases)`, `back`, `speed(2)`, `save`, `menu`, `testbed`.
    pub fn parse(s: &str) -> Result<UiAction, String> {
        let s = s.trim();
        let (name, arg) = match s.split_once('(') {
            Some((n, rest)) => (n.trim(), rest.trim_end_matches(')').trim()),
            None => (s, ""),
        };
        match name {
            "open" if !arg.is_empty() => Ok(UiAction::Open(arg.to_string())),
            "menu" if !arg.is_empty() => Ok(UiAction::MenuOpen(arg.to_string())),
            "replace" if !arg.is_empty() => Ok(UiAction::Replace(arg.to_string())),
            "back" => Ok(UiAction::Back),
            "speed" => arg
                .parse()
                .map(UiAction::Speed)
                .map_err(|_| format!("speed({arg}): expected a speed number (0 = the first)")),
            "save" => Ok(UiAction::Save),
            "game_menu" => Ok(UiAction::GameMenu),
            "menu" => Ok(UiAction::Menu),
            "testbed" => Ok(UiAction::Testbed),
            "traffic" => Ok(UiAction::Traffic),
            "hide" if !arg.is_empty() => Ok(UiAction::Hide(arg.to_string())),
            "show" if !arg.is_empty() => Ok(UiAction::Show(arg.to_string())),
            "toggle" if !arg.is_empty() => Ok(UiAction::Toggle(arg.to_string())),
            "order" => match arg {
                "submit" => Ok(UiAction::Order(OrderOp::Submit)),
                "cancel" => Ok(UiAction::Order(OrderOp::Cancel)),
                _ => Err(format!("order({arg}): expected order(submit) or order(cancel)")),
            },
            "base" => match arg {
                "prev" => Ok(UiAction::Base(-1)),
                "next" => Ok(UiAction::Base(1)),
                "rename" => Ok(UiAction::BaseName),
                "dismantle" => Ok(UiAction::BaseGone),
                _ => Err(format!("base({arg}): expected base(prev|next|rename|dismantle)")),
            },
            "overlay" => match arg {
                "normal" => Ok(UiAction::Overlay(0)),
                "defences" => Ok(UiAction::Overlay(1)),
                "damage" => Ok(UiAction::Overlay(2)),
                "next" => Ok(UiAction::OverlayNext),
                _ => Err(format!("overlay({arg}): expected overlay(normal|defences|damage|next)")),
            },
            "view" => {
                let v: Vec<i32> = arg.split(',').filter_map(|t| t.trim().parse().ok()).collect();
                match v[..] {
                    [yaw, pitch] => Ok(UiAction::View([yaw, pitch.clamp(-85, 85)])),
                    _ => Err(format!("view({arg}): expected view(<yaw>, <pitch>) in whole degrees")),
                }
            }
            "turn" => match arg {
                "left" => Ok(UiAction::Turn([-1, 0])),
                "right" => Ok(UiAction::Turn([1, 0])),
                "up" => Ok(UiAction::Turn([0, 1])),
                "down" => Ok(UiAction::Turn([0, -1])),
                _ => Err(format!("turn({arg}): expected turn(left|right|up|down)")),
            },
            "zoom" => match arg {
                "in" => Ok(UiAction::Zoom(1)),
                "out" => Ok(UiAction::Zoom(-1)),
                _ => Err(format!("zoom({arg}): expected zoom(in) or zoom(out)")),
            },
            "category" => match arg {
                "prev" => Ok(UiAction::Category(-1)),
                "next" => Ok(UiAction::Category(1)),
                _ => {
                    let (n, screen) = arg.split_once(',').map_or((arg, None), |(n, s)| (n, Some(s.trim().to_string())));
                    let n = n.trim().parse().map_err(|_| {
                        format!("category({arg}): expected category(prev), category(next) or category(<n>[, <screen>])")
                    })?;
                    Ok(UiAction::Heading(n, screen.filter(|s| !s.is_empty())))
                }
            },
            "battle" => match arg {
                "launch" => Ok(UiAction::Battle(true)),
                "abort" => Ok(UiAction::Battle(false)),
                _ => Err(format!("battle({arg}): expected battle(launch) or battle(abort)")),
            },
            "mission" => match arg {
                "launch" => Ok(UiAction::Mission(true)),
                "cancel" => Ok(UiAction::Mission(false)),
                "choose" => Ok(UiAction::MissionChoose),
                "lead" => Ok(UiAction::MissionLead),
                _ => Err(format!("mission({arg}): expected mission(launch|cancel|choose|lead)")),
            },
            "probe" => match arg {
                "retire" => Ok(UiAction::ProbeRetire),
                _ => Err(format!("probe({arg}): expected probe(retire)")),
            },
            "title" if TITLE_ITEMS.contains(&arg) => Ok(UiAction::Title(arg.to_string())),
            "title" => Err(format!("title({arg}): expected one of {}", TITLE_ITEMS.join(", "))),
            "option" | "option_back" if OPTION_ROWS.contains(&arg) => {
                Ok(UiAction::Option(arg.to_string(), name == "option"))
            }
            "option" | "option_back" => Err(format!("{name}({arg}): expected one of {}", OPTION_ROWS.join(", "))),
            "period" => match arg {
                "prev" => Ok(UiAction::Period(-1)),
                "next" => Ok(UiAction::Period(1)),
                _ => Err(format!("period({arg}): expected period(prev) or period(next)")),
            },
            "new_base" => Ok(UiAction::NewBase),
            "destination" => Ok(UiAction::Destination),
            "origin" => Ok(UiAction::Origin),
            "swap" => Ok(UiAction::Swap),
            "carrier" => Ok(UiAction::Carrier),
            "topic" | "links" => match (name, arg) {
                ("topic", "prev") => Ok(UiAction::Topic(TopicOp::Prev)),
                ("topic", "next") => Ok(UiAction::Topic(TopicOp::Next)),
                ("topic", "assign") => Ok(UiAction::Topic(TopicOp::Assign)),
                ("links", "up") => Ok(UiAction::Topic(TopicOp::LinkUp)),
                ("links", "down") => Ok(UiAction::Topic(TopicOp::LinkDown)),
                _ => Err(format!("{name}({arg}): expected topic(prev|next|assign) or links(up|down)")),
            },
            "list" => match arg {
                "prev" => Ok(UiAction::List(ListOp::Prev)),
                "next" => Ok(UiAction::List(ListOp::Next)),
                "page_up" => Ok(UiAction::List(ListOp::PageUp)),
                "page_down" => Ok(UiAction::List(ListOp::PageDown)),
                "text_up" => Ok(UiAction::List(ListOp::TextUp)),
                "text_down" => Ok(UiAction::List(ListOp::TextDown)),
                "act" => Ok(UiAction::List(ListOp::Act(0))),
                // Counted from 1, as the buttons of a list are.
                n => match n.parse::<usize>() {
                    Ok(n) if n > 0 => Ok(UiAction::List(ListOp::Act(n - 1))),
                    _ => Err(format!(
                        "list({arg}): expected list(prev), list(next), list(page_up), list(page_down), list(text_up), list(text_down), list(act) or list(<action number>)"
                    )),
                },
            },
            "craft" => match arg {
                "best" => Ok(UiAction::Craft(CraftOp::Best)),
                "clear" => Ok(UiAction::Craft(CraftOp::Clear)),
                "remove" => Ok(UiAction::Craft(CraftOp::Remove)),
                "rename" => Ok(UiAction::Craft(CraftOp::Rename)),
                "save" => Ok(UiAction::Craft(CraftOp::Save)),
                "delete" => Ok(UiAction::Craft(CraftOp::Delete)),
                _ => Err(format!("craft({arg}): expected craft(best|clear|remove|rename|save|delete)")),
            },
            _ => Err(format!(
                "'{s}' is not open(<screen>), menu(<screen>), replace(<screen>), back, speed(n), save, menu, testbed, traffic, list(prev|next|page_up|page_down|text_up|text_down|act|<n>), craft(best|clear|remove|rename|save|delete), order(submit|cancel), base(prev|next|rename|dismantle), overlay(normal|defences|damage|next), view(<yaw>, <pitch>), turn(left|right|up|down), zoom(in|out), category(prev|next|<n>[, <screen>]), battle(launch|abort), mission(launch|cancel|choose|lead), period(prev|next), new_base, origin, destination, swap, carrier, topic(prev|next|assign), links(up|down), toggle(<panel>), hide(<panel>) or show(<panel>)"
            )),
        }
    }
}

/// A widget placed on a screen of the set.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetDef {
    pub name: String,
    pub kind: WidgetKind,
    /// x, y, w, h in the screen's design space.
    pub rect: [f32; 4],
    /// State images: up (or the image), down, hover, disabled.
    pub images: [Option<String>; 4],
    pub action: Option<UiAction>,
    /// A value's name, a list's source, a text's text.
    pub source: Option<String>,
    /// A `text` widget shows a live value (`value:`), scrolled in its rectangle.
    pub live: bool,
    /// Text size in design pixels.
    pub size: f32,
    pub colour: Option<[f32; 4]>,
    /// `left`, `centre` or `right`.
    pub align: String,
    /// A sheet font of the skin (`skins.<id>.fonts.<name>`): the text is drawn with it
    /// by the original's anchor rules (`app::text`); without one, `size` and the skin's
    /// TrueType font are used as before.
    pub font: Option<String>,
    /// A button's caption while it is the chosen one (`font_lit`), another font of the skin.
    pub font_lit: Option<String>,
    /// A `value`'s box behind its text, filled and framed (`fill`, `line`).
    pub fill: Option<[f32; 4]>,
    pub line: Option<[f32; 4]>,
    /// The words round a `value`, `%s` standing for it (`format`: text or `@key`).
    pub format: Option<String>,
    /// The DrawText anchor `[x, y]` (design space): the line's left, centre or right
    /// (by `align`) at x, glyph tops at y − the font's `top`. Without it the text is
    /// placed in `rect` (one line centred vertically, longer text wrapped).
    pub at: Option<[f32; 2]>,
    /// Every character in a cell as wide as the font's widest glyph (the original's
    /// clock readout).
    pub monospace: bool,
    /// A `list` drawn in its sheet `font`: where its parts go (RQ-UI-06; the original
    /// screens' lists, plan M2 #123). Ignored without `font`.
    pub list: ListStyle,
    /// A sprite button's base image (`images.sprite`, e.g. `original:sprite#372`): state
    /// `k` is the sprite `k` rows on (`…#372+1`). RQ-UI-02.
    pub sprite: Option<String>,
    /// How many states the sprite has (`images.states`; 1: nothing drawn when up).
    pub states: u8,
    /// Placed by its image's size at a point (`centre: [x, y]` or `pos: [x, y]`) instead
    /// of stretched over `rect`.
    pub place: Option<Place>,
    /// Fires when pressed instead of when released (RQ-UI-07).
    pub fire_on_press: bool,
    /// While held: fire again after `[delay, interval]` ticks (1/60 s).
    pub repeat: Option<[u32; 2]>,
    /// A radio group: the chosen member stays latched, the others not (RQ-UI-08).
    pub group: Option<String>,
    /// Latched at the start (a radio group's member, a check row).
    pub selected: bool,
    /// The interface sound played when pressed (a `sounds:` name; `none`: silent;
    /// absent: the skin's default for the kind). RQ-UI-09.
    pub sound: Option<String>,
    /// Hover help (text or `@key`): a floating box after the cursor rests (RQ-UI-10).
    pub tip: Option<String>,
    /// An `anim`'s frames (images), drawn in turn.
    pub frames: Vec<String>,
    /// A `gauge`'s picture moves this far (design space) from empty to full: a slider.
    pub travel: [f32; 2],
    /// An `anim`'s step, ticks (1/60 s).
    pub interval: u32,
    /// An `anim` that only moves while the campaign clock runs.
    pub with_clock: bool,
    /// A `map`'s labels the original's way (`labels:`): only for objects near the
    /// cursor, upper-cased, in a sheet font, taking turns. `None`: every star's name.
    pub labels: Option<MapLabels>,
    /// The panel the widget belongs to (`panel:`): `hide(<panel>)` hides it.
    pub panel: Option<String>,
    /// Where a button is pressed (`hot`), when that is not its whole picture: keys whose
    /// pictures' corners overlap.
    pub hot: Option<[f32; 4]>,
    /// A `map`'s picture behind the stars, and its lines about the chosen object.
    pub backdrop: Option<Backdrop>,
    pub details: Option<Details>,
    /// How a `map` shows its stars and what stands at them.
    pub objects: Option<starmap::MapLook>,
    /// How a `map`'s closest level shows one star system ([`system::SystemView`]).
    pub system: Option<system::SystemView>,
    /// A `pan` ball's pictures and speed.
    pub pan: Option<PanDef>,
    pub facts: Option<boxes::Facts>,
    pub stats: Option<boxes::StatBars>,
    pub stations: Option<lab::Stations>,
    /// An `anim`'s frames while a base's downlink is down (none: the usual ones).
    pub alarm: Vec<String>,
    /// A briefing's display and a debriefing's table (`muster:`, `ledger:`).
    pub muster: Option<battle::Muster>,
    pub ledger: Option<battle::Ledger>,
    /// An `anim` that starts when the screen opens (`once: true`), after `delay` ticks: it
    /// stays on its last frame, or goes on from frame `then[0]`, one every `then[1]` ticks.
    pub once: bool,
    /// From line to line of a wrapped text; none: as the font has it.
    pub leading: Option<f32>,
    pub delay: u32,
    pub then: Option<[u32; 2]>,
    /// A `knob`'s frames, stops and lamps.
    pub knob: Option<KnobDef>,
    /// A `map`'s picture for an opened system with a base: `[x-com, enemy]` portraits
    /// (rows N … N + `portrait_frames` − 1), the enemy one for `enemy_factions`' bases.
    pub base_portraits: Vec<String>,
    /// A `map`'s icons by object kind (`markers: {base, alien_base, alien_outpost, freighter,
    /// contact}`; the original's level-0 icons, RQ-UI-19). A missing kind is drawn as a shape.
    pub markers: Vec<(String, String)>,
    /// A `map`'s marker under a star with the player's outpost (the original: 916).
    pub outpost_marker: Option<String>,
    /// A `graph`'s fixed y range and its steps (`y_range: [0, 18000]`, `y_steps: 18`, the
    /// original's); without it the range fits the values.
    pub y_range: Option<[f64; 2]>,
    pub y_steps: usize,
    /// A relations `graph` (`source: relations`): how many months it shows (`span`; 0: 12),
    /// the reputations marked with a line across it (`marks`, per cent), and the colours of
    /// its lines (`palette`, by the order of everyone charted; empty: each one's own colour).
    pub span: usize,
    pub marks: Vec<f32>,
    pub palette: Vec<[f32; 3]>,
    /// The colours of a `graph` or an activity `map` (`chart: {grid, axis, text, mark, levels}`).
    pub chart: ChartColours,
    pub base_portrait_frames: u32,
    /// A `map`'s fixed zoom levels in map units per design pixel (the CSD's 45 and 30):
    /// the wheel picks one, a click on a system with a portrait shows it (level 2).
    pub zoom_levels: Vec<f32>,
    /// A `graph`'s month names, January first (text keys allowed; default Jan … Dec).
    pub months: Vec<String>,
    /// An activity map's legend: none, 1 – 5, 6 – 15, 16+ a month (text keys allowed).
    pub legend: Vec<String>,
    /// A label drawn on a button without images.
    pub label: Option<String>,
    /// Map: clipped to a circle.
    pub round: bool,
    /// A `model`'s turning speed, degrees a second (0: still), and the pitch it is seen
    /// from, degrees above its horizon.
    pub spin: f32,
    pub pitch: f32,
    /// How much larger than "it always fits, however it turns" a `model` is drawn.
    pub zoom: f32,
}

/// Where the parts of a list in a sheet font go (all in the screen's design space). The
/// rows fill the widget's `rect` below its header; the selected row's full text and its
/// actions go in rectangles of their own, so each part sits on the art made for it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ListStyle {
    /// Row pitch, pixels (default: the font's line height + 2, the original's list box).
    pub row_height: Option<f32>,
    /// A row's own height when it is less than the pitch (rows on separate slots of the
    /// art, as Research's 25 px rows every 34 px); default: the pitch.
    pub row_size: Option<f32>,
    /// A strip this tall at the top of `rect` holds the list's title (0: no title).
    pub header: f32,
    /// The title's sheet font (default: the row font).
    pub title_font: Option<String>,
    /// Where the selected row's full text goes, wrapped (none: not shown).
    pub detail: Option<[f32; 4]>,
    /// The detail's sheet font (default: the row font).
    pub detail_font: Option<String>,
    /// Where the selected row's actions go, as text buttons (none: no buttons; a double
    /// click still does the row's first action).
    pub buttons: Option<[f32; 4]>,
    /// `style: compact`: the original's list box (RQ-UI-13) — rows a line + 2 apart,
    /// `round((h − 7)/(lh + 2))` of them, a pulsing selection bar.
    pub compact: bool,
    /// A header template (text or `@key`): columns split at `~`, each as wide as its
    /// header text in the title font; `#` marks the editable column.
    pub columns: Option<String>,
    /// The selection bar's colour at full level (compact; default green, the original's).
    pub bar: Option<[f32; 3]>,
    /// The scroll arrows (one row per step, repeating while held); also those of a `text`
    /// with a `value:`, which are shown only while there is more that way.
    pub up: Option<Arrow>,
    pub down: Option<Arrow>,
    /// Sockets on the art (centres) showing the selected craft's hard points as icons
    /// only (Equip Ships' ring of nine, `unknowns-2026-11.md` §13.2): the fitted item's
    /// icon by item id or kind (`slot_icons`), `slot_unusable` on sockets past the hull's hard
    /// points, `slot_selected` at (+1, +1) on the selected socket. A click selects one.
    pub slots: Vec<[f32; 2]>,
    pub slot_size: [f32; 2],
    pub slot_icons: Vec<(String, String)>,
    pub slot_unusable: Option<String>,
    /// A usable hard point with nothing fitted (none: nothing is drawn).
    pub slot_empty: Option<String>,
    pub slot_selected: Option<String>,
    /// Pixels over which the overlay's edge fades out (`slot_feather`; 0: it does not), for
    /// art painted on a plate of another colour.
    pub slot_feather: u8,
    /// The slot kinds the sockets and a `fit` list are about (`kinds: [beam, missile]`;
    /// empty: every hard point), so a screen can part weapons from equipment.
    pub kinds: Vec<String>,
    /// The detail box begins with the figures of what the row is about, worked out from the
    /// rules (`statistics: yes`).
    pub statistics: bool,
    /// A list drawn as a grid of icons instead of rows (`grid`: the cells' centres, as
    /// Equip Ships' three by three): each row's item by `slot_icons`;
    /// a click runs the row's first action, and the row under the cursor fills
    /// `detail`.
    pub grid: Vec<[f32; 2]>,
    /// The cells hold portraits (`pick: true`): a click selects one, which `slot_selected`
    /// then marks, a second click runs its first action; pictures are fitted into
    /// `grid_size`, and a cell without a row shows `slot_empty`.
    pub pick: bool,
    /// A cell's clickable size (`grid_size`).
    pub grid_size: [f32; 2],
    /// Products parted under headings (`groups:`): `(heading, kinds)`, `craft` for hulls and
    /// no kinds for the rest.
    pub groups: Vec<(String, Vec<String>)>,
    /// The editable column's arrows after the number (`spinner: [up, down]`), instead of
    /// `steppers` either side of it.
    pub spinner: Vec<String>,
    /// Each row has a box to tick, which puts it on the order (`ticks: true`).
    pub ticks: bool,
    /// Products' pictures by item or hull id, for an image with `source: selected`.
    pub pictures: Vec<(String, String)>,
    /// Which of a hull's `sockets:` layouts places its hard points on `slots`
    /// (`socket_layout: weapons`; none: in order).
    pub socket_layout: Option<String>,
    /// Drawn in every cell of `grid`, under its item (`grid_cell`).
    pub grid_cell: Option<String>,
    /// The words `detail` tells the chosen hard point in (`point:`; none: the item's text).
    pub point: Option<PointText>,
    /// The editable column's - and + (`steppers: [up, pressed]`); none: drawn as text.
    pub steppers: Vec<String>,
}

/// What a `fit` list's detail box says about the chosen hard point: what it is, what is in
/// it, and, under the cursor, what a click would put there. `%s` is the item, `%d` how many
/// are in store.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PointText {
    /// Each slot kind's name (text or `@key`).
    pub names: Vec<(String, String)>,
    /// After the kind: `BEAM WEAPON` + ` HARDPOINT`.
    pub suffix: String,
    pub empty: String,
    pub stock: String,
    pub install: String,
    /// When nothing in store fits.
    pub none: String,
}

/// A list's scroll arrow: where it is and its images (normal, pressed, disabled; any may
/// be left out — without images it is a hot spot over the art).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Arrow {
    pub rect: [f32; 4],
    pub images: Vec<String>,
}

impl Arrow {
    /// Parses `[x, y, w, h]`, `{rect, images: [normal, pressed, disabled]}` or
    /// `{pos: [x, y], images}` (top-left at `pos`, sized by its first image: the rect's
    /// width and height are 0 until drawn).
    fn parse(key: &str, n: &crate::formats::yaml::Node) -> Result<Arrow, String> {
        if let Some([x, y, w, h]) = numbers(n).as_deref() {
            return Ok(Arrow { rect: [*x, *y, *w, *h], images: Vec::new() });
        }
        let g = Get(n);
        if let Some(p) = g.node("pos") {
            let images = g.list("images");
            return match numbers(p).as_deref() {
                Some([x, y]) if !images.is_empty() => Ok(Arrow { rect: [*x, *y, 0.0, 0.0], images }),
                _ => Err(format!("{key}: pos needs [x, y] and images")),
            };
        }
        let rect =
            rect_of(&g, "rect")?.ok_or(format!("{key}: expected [x, y, w, h], {{rect, images}} or {{pos, images}}"))?;
        Ok(Arrow { rect, images: g.list("images") })
    }
}

/// The widget kinds by name.
pub const WIDGET_KINDS: [(&str, WidgetKind); 18] = [
    ("image", WidgetKind::Image),
    ("button", WidgetKind::Button),
    ("value", WidgetKind::Value),
    ("text", WidgetKind::Text),
    ("list", WidgetKind::List),
    ("map", WidgetKind::Map),
    ("info", WidgetKind::Info),
    ("check", WidgetKind::Check),
    ("anim", WidgetKind::Anim),
    ("graph", WidgetKind::Graph),
    ("knob", WidgetKind::Knob),
    ("pan", WidgetKind::Pan),
    ("model", WidgetKind::Model),
    ("dropdown", WidgetKind::Dropdown),
    ("gauge", WidgetKind::Gauge),
    ("facts", WidgetKind::Facts),
    ("stats", WidgetKind::Stats),
    ("stations", WidgetKind::Stations),
];

/// What a `list` can show (`source:`). The strategy screen draws each of them; its tests
/// check that it knows them all.
pub const LIST_SOURCES: [&str; 45] = [
    "corporations",
    "base_ships",
    "base_stock",
    "debriefing",
    "probes",
    "fleet",
    "refit",
    "wings",
    "launch",
    "configs",
    "bases",
    "research",
    "build",
    "market",
    "factory",
    "hangar",
    "contacts",
    "supply",
    "archive",
    "reports",
    "messages",
    "databank",
    "report_income",
    "report_finance",
    "report_alien",
    "report_xcom",
    "report_outpost",
    "report_player",
    "report_relations",
    "report_relations_factions",
    "report_relations_companies",
    "ships",
    "fit",
    "pilots",
    "recruits",
    "sell",
    "transfer",
    "shipments",
    "production",
    "topics",
    "modules",
    "construct",
    "base_info",
    "base_costs",
    "debug",
];

impl WidgetDef {
    /// Parses one `widgets.<name>: {kind, rect, …}` entry.
    pub fn parse(name: &str, g: Get) -> Result<WidgetDef, String> {
        let kind_name = g.str("kind").unwrap_or("image");
        let kind = WIDGET_KINDS
            .iter()
            .find(|(n, _)| *n == kind_name)
            .map(|(_, k)| *k)
            .ok_or(format!("kind: '{kind_name}' is not one of {}", WIDGET_KINDS.map(|(n, _)| n).join(", ")))?;
        // A list whose source has no rows to give would be an empty box for ever.
        if let (WidgetKind::List, Some(s)) = (kind, g.str("source")) {
            if !LIST_SOURCES.contains(&s) {
                return Err(format!("source: '{s}' is not one of {}", LIST_SOURCES.join(", ")));
            }
        }
        let point = |k: &str| -> Result<Option<[f32; 2]>, String> {
            match g.node(k) {
                None => Ok(None),
                Some(n) => match numbers(n).as_deref() {
                    Some([x, y]) => Ok(Some([*x, *y])),
                    _ => Err(format!("{k}: expected [x, y]")),
                },
            }
        };
        let place = match (point("centre")?, point("pos")?) {
            (Some(_), Some(_)) => return Err("give centre or pos, not both".into()),
            (Some(c), None) => Some(Place::Centre(c)),
            (None, Some(p)) => Some(Place::TopLeft(p)),
            (None, None) => None,
        };
        // A placed sprite takes its size from its image: its rect is only a placeholder.
        let r = match (g.node("rect").and_then(numbers).filter(|v| v.len() == 4), place) {
            (Some(r), _) => r,
            (None, Some(Place::Centre([x, y]) | Place::TopLeft([x, y]))) => vec![x, y, 0.0, 0.0],
            (None, None) => return Err("rect: expected [x, y, w, h] (or centre/pos for a sprite)".into()),
        };
        let images = g.node("images").map(Get);
        let states = images.and_then(|i| i.num("states")).or_else(|| g.num("states")).unwrap_or(2.0);
        if !(1.0..=8.0).contains(&states) || states.fract() != 0.0 {
            return Err(format!("states: {states} is not a whole number from 1 to 8"));
        }
        let repeat = match g.node("repeat") {
            None => None,
            Some(n) => match numbers(n).as_deref() {
                Some([d, i]) if *d >= 0.0 && *i >= 1.0 => Some([*d as u32, *i as u32]),
                _ => return Err("repeat: expected [delay, interval] in ticks (interval at least 1)".into()),
            },
        };
        let img = |k: &str| g.node("images").map(Get).and_then(|i| i.str(k)).map(str::to_string);
        let rgba = |key: &str| {
            g.node(key).and_then(numbers).map(|v| match v.as_slice() {
                [r, gg, b] => [*r, *gg, *b, 1.0],
                [r, gg, b, a] => [*r, *gg, *b, *a],
                _ => [1.0, 1.0, 1.0, 1.0],
            })
        };
        let colour = rgba("colour");
        Ok(WidgetDef {
            name: name.to_string(),
            kind,
            rect: [r[0], r[1], r[2], r[3]],
            images: [
                img("up").or_else(|| g.str("image").map(str::to_string)),
                img("down"),
                img("hover"),
                img("disabled"),
            ],
            action: g.str("action").map(UiAction::parse).transpose()?,
            source: g.str("source").or_else(|| g.str("value")).or_else(|| g.str("text")).map(str::to_string),
            live: kind == WidgetKind::Text && g.str("value").is_some(),
            size: g.num("size").unwrap_or(12.0).max(4.0),
            colour,
            align: g.str("align").unwrap_or("left").to_string(),
            font: g.str("font").map(str::to_string),
            font_lit: g.str("font_lit").map(str::to_string),
            fill: rgba("fill"),
            line: rgba("line"),
            format: g.str("format").map(str::to_string),
            at: match g.node("at") {
                Some(n) => match numbers(n).as_deref() {
                    Some([x, y]) => Some([*x, *y]),
                    _ => return Err("at: expected [x, y]".into()),
                },
                None => None,
            },
            monospace: g.bool("monospace").unwrap_or(false),
            sprite: images.and_then(|i| i.str("sprite")).map(str::to_string),
            // Checked to be 1-8 above: the cast is exact.
            states: states as u8,
            place,
            fire_on_press: g.bool("fire_on_press").unwrap_or(false),
            repeat,
            group: g.str("group").map(str::to_string),
            selected: g.bool("selected").unwrap_or(false),
            sound: g.str("sound").map(str::to_string),
            tip: g.str("tip").map(str::to_string),
            frames: g.list("frames"),
            travel: match g.nums("travel").as_deref() {
                None => [0.0, 0.0],
                Some([x, y]) => [*x, *y],
                Some(_) => return Err("travel: expected [dx, dy]".into()),
            },
            interval: match g.num("interval") {
                None => 6,
                Some(v) if v >= 1.0 && v.fract() == 0.0 => v as u32,
                Some(v) => return Err(format!("interval: {v} is not a whole number of ticks (at least 1)")),
            },
            with_clock: g.bool("with_clock").unwrap_or(false),
            panel: g.str("panel").map(str::to_string),
            hot: rect_of(&g, "hot")?,
            months: g.list("months"),
            base_portraits: g.list("base_portraits"),
            markers: g
                .map("markers")
                .iter()
                .filter_map(|(k, n)| n.as_str().map(|v| (k.clone(), v.to_string())))
                .collect(),
            outpost_marker: g.str("outpost_marker").map(str::to_string),
            y_range: match g.nums("y_range").as_deref() {
                Some([lo, hi]) if hi > lo => Some([*lo as f64, *hi as f64]),
                _ => None,
            },
            y_steps: g.num("y_steps").map_or(0, |v| v.max(1.0) as usize),
            span: g.num("span").map_or(0, |v| v.max(1.0) as usize),
            marks: g.nums("marks").unwrap_or_default(),
            palette: g
                .node("palette")
                .and_then(|n| n.as_seq())
                .unwrap_or(&[])
                .iter()
                .filter_map(|n| <[f32; 3]>::try_from(numbers(n)?).ok())
                .collect(),
            chart: {
                let mut c = ChartColours::default();
                if let Some(cg) = g.node("chart").map(Get) {
                    let set = |to: &mut [f32; 4], v: Option<Vec<f32>>| {
                        if let Some([r, gg, b]) = v.as_deref() {
                            *to = [*r, *gg, *b, 1.0];
                        }
                    };
                    set(&mut c.grid, cg.nums("grid"));
                    set(&mut c.axis, cg.nums("axis"));
                    set(&mut c.text, cg.nums("text"));
                    set(&mut c.mark, cg.nums("mark"));
                    let levels = cg.node("levels").and_then(|n| n.as_seq()).unwrap_or(&[]);
                    for (to, n) in c.levels.iter_mut().zip(levels) {
                        set(to, numbers(n));
                    }
                }
                c
            },
            base_portrait_frames: g.num("base_portrait_frames").map_or(1, |v| v.max(1.0) as u32),
            backdrop: g.node("backdrop").map(|n| Backdrop::parse(Get(n))).transpose()?,
            objects: g.node("objects").map(|n| starmap::MapLook::parse(Get(n))),
            details: g.node("details").map(|n| Details::parse(Get(n))),
            system: g.node("system").map(|n| system::SystemView::parse(Get(n))).transpose()?,
            pan: g.node("pan").map(|n| PanDef::parse(Get(n))).transpose()?,
            facts: g.node("facts").map(|n| boxes::Facts::parse(Get(n))).transpose()?,
            stats: g.node("stats").map(|n| boxes::StatBars::parse(Get(n))).transpose()?,
            stations: g.node("stations").map(|n| lab::Stations::parse(Get(n))).transpose()?,
            alarm: g.list("alarm"),
            muster: g.node("muster").map(|n| battle::Muster::parse(Get(n), [r[0], r[1], r[2], r[3]])).transpose()?,
            // (The debriefing's table has one even when the pack says nothing about it.)
            ledger: match g.node("ledger") {
                Some(n) => Some(battle::Ledger::parse(Get(n), [r[0], r[1], r[2], r[3]])?),
                None if g.str("source") == Some("debriefing") => {
                    let nothing =
                        crate::formats::yaml::Node { value: crate::formats::yaml::Value::Map(Vec::new()), line: 0 };
                    Some(battle::Ledger::parse(Get(&nothing), [r[0], r[1], r[2], r[3]])?)
                }
                None => None,
            },
            leading: g.num("leading").map(|v| v.max(1.0)),
            once: g.bool("once").unwrap_or(false),
            delay: g.num("delay").map_or(0, |v| v.max(0.0) as u32),
            then: match g.nums("then").as_deref() {
                None if g.node("then").is_none() => None,
                Some([from, every]) if *from >= 0.0 && *every >= 1.0 => Some([*from as u32, *every as u32]),
                _ => return Err("then: expected [frame, ticks]".into()),
            },
            knob: match g.node("knob").map(Get) {
                None => None,
                Some(k) => Some(KnobDef {
                    frames: k.str("frames").ok_or("knob: frames is required")?.to_string(),
                    count: k.num("count").map_or(1, |v| v.max(1.0) as u32),
                    stops: match k.node("stops").and_then(|n| n.as_seq()) {
                        None => Vec::new(),
                        Some(items) => items
                            .iter()
                            .map(|n| match numbers(n).as_deref() {
                                Some([x, y]) => Ok([*x, *y]),
                                _ => Err("knob: stops: expected [x, y] points".to_string()),
                            })
                            .collect::<Result<_, _>>()?,
                    },
                    reach: k.num("reach").unwrap_or(14.0),
                    lamps_off: k.list("lamps_off"),
                    lamps_on: k.list("lamps_on"),
                    unavailable: k.str("unavailable").map(str::to_string),
                }),
            },
            zoom_levels: g.nums("zoom_levels").unwrap_or_default().into_iter().filter(|v| *v > 0.0).collect(),
            legend: g.list("legend"),
            labels: match g.node("labels").map(Get) {
                None => None,
                Some(lg) => {
                    let d = MapLabels::default();
                    let rgb = |k: &str, dflt: [f32; 4]| match lg.nums(k).as_deref() {
                        Some([r, gg, b]) => [*r, *gg, *b, 1.0],
                        _ => dflt,
                    };
                    let int = |k: &str, dflt: i32| lg.num(k).map_or(dflt, |v| v as i32);
                    Some(MapLabels {
                        font: lg.str("font").map(str::to_string),
                        colour: rgb("colour", d.colour),
                        base_colour: rgb("base_colour", d.base_colour),
                        rise: int("rise", d.rise),
                        base_rise: int("base_rise", d.base_rise),
                        box_size: int("box", d.box_size).max(1),
                        cycle: int("cycle", d.cycle as i32).max(1) as u32,
                        margin: int("margin", d.margin),
                        size: lg.num("size").filter(|v| *v > 0.0).unwrap_or(d.size),
                    })
                }
            },
            list: ListStyle {
                row_height: g.num("row_height").filter(|v| *v >= 4.0),
                row_size: g.num("row_size").filter(|v| *v >= 4.0),
                header: g.num("header").unwrap_or(0.0).max(0.0),
                title_font: g.str("title_font").map(str::to_string),
                detail: rect_of(&g, "detail")?,
                detail_font: g.str("detail_font").map(str::to_string),
                buttons: rect_of(&g, "buttons")?,
                compact: match g.str("style") {
                    None | Some("plain") => false,
                    Some("compact") => true,
                    Some(o) => return Err(format!("style: '{o}' is not plain or compact")),
                },
                columns: g.str("columns").map(str::to_string),
                bar: g.node("bar").and_then(numbers).and_then(|v| match v.as_slice() {
                    [r, gg, b] => Some([*r, *gg, *b]),
                    _ => None,
                }),
                up: g.node("up").map(|n| Arrow::parse("up", n)).transpose()?,
                down: g.node("down").map(|n| Arrow::parse("down", n)).transpose()?,
                slots: points_of(&g, "slots")?,
                grid: match g.node("ring").map(Get) {
                    Some(r) => ring_of(&r)?,
                    None => points_of(&g, "grid")?,
                },
                pick: g.bool("pick").unwrap_or(false),
                grid_size: match g.nums("grid_size").as_deref() {
                    Some([w, h]) => [*w, *h],
                    _ => [64.0, 56.0],
                },
                slot_size: match g.nums("slot_size").as_deref() {
                    Some([w, h]) => [*w, *h],
                    _ => [76.0, 75.0],
                },
                slot_icons: g
                    .map("slot_icons")
                    .iter()
                    .filter_map(|(k, n)| n.as_str().map(|v| (k.clone(), v.to_string())))
                    .collect(),
                slot_unusable: g.str("slot_unusable").map(str::to_string),
                slot_empty: g.str("slot_empty").map(str::to_string),
                slot_selected: g.str("slot_selected").map(str::to_string),
                slot_feather: g.num("slot_feather").unwrap_or(0.0).clamp(0.0, 32.0) as u8,
                kinds: g.list("kinds"),
                statistics: g.bool("statistics").unwrap_or(false),
                steppers: g.list("steppers"),
                groups: g
                    .node("groups")
                    .and_then(|n| n.as_seq())
                    .unwrap_or(&[])
                    .iter()
                    .map(|n| (Get(n).str("name").unwrap_or_default().to_string(), Get(n).list("kinds")))
                    .collect(),
                spinner: g.list("spinner"),
                ticks: g.bool("ticks").unwrap_or(false),
                pictures: g
                    .map("pictures")
                    .iter()
                    .filter_map(|(k, n)| n.as_str().map(|v| (k.clone(), v.to_string())))
                    .collect(),
                socket_layout: g.str("socket_layout").map(str::to_string),
                grid_cell: g.str("grid_cell").map(str::to_string),
                point: g.node("point").map(Get).map(|p| {
                    let say = |key: &str, default: &str| p.str(key).unwrap_or(default).to_string();
                    PointText {
                        names: p
                            .map("names")
                            .iter()
                            .filter_map(|(k, n)| n.as_str().map(|v| (k.clone(), v.to_string())))
                            .collect(),
                        suffix: say("suffix", " hard point"),
                        empty: say("empty", "Empty"),
                        stock: say("stock", "%d in store"),
                        install: say("install", "Click to fit %s"),
                        none: say("none", "Nothing in store fits"),
                    }
                }),
            },
            label: g.str("label").map(str::to_string),
            round: g.str("shape") == Some("round"),
            spin: g.num("spin").unwrap_or(20.0),
            pitch: g.num("pitch").unwrap_or(20.0),
            zoom: g.num("zoom").filter(|z| *z > 0.0).unwrap_or(1.0),
        })
    }
}

/// `ring: {centre, radius, count, start}`: cells round a circle, clockwise from `start`
/// degrees past the top.
fn ring_of(g: &Get) -> Result<Vec<[f32; 2]>, String> {
    let Some([x, y]) = g.nums("centre").as_deref().and_then(|v| <[f32; 2]>::try_from(v).ok()) else {
        return Err("ring: centre: expected [x, y]".into());
    };
    let radius = g.num("radius").filter(|r| *r > 0.0).ok_or("ring: radius: expected a number above 0")?;
    let count = g.num("count").filter(|n| (1.0..=64.0).contains(n) && n.fract() == 0.0);
    let count = count.ok_or("ring: count: expected a whole number from 1 to 64")? as usize;
    let start = g.num("start").unwrap_or(0.0);
    Ok((0..count)
        .map(|k| {
            // Clockwise from the top, with y growing downwards: x = sin, y = -cos.
            let (s, c) = (start + 360.0 * k as f32 / count as f32).to_radians().sin_cos();
            [x + radius * s, y - radius * c]
        })
        .collect())
}

/// A list of `[x, y]` points under `key` (none: empty).
fn points_of(g: &Get, key: &str) -> Result<Vec<[f32; 2]>, String> {
    let Some(items) = g.node(key).and_then(|n| n.as_seq()) else { return Ok(Vec::new()) };
    items
        .iter()
        .map(|n| match numbers(n).as_deref() {
            Some([x, y]) => Ok([*x, *y]),
            _ => Err(format!("{key}: expected a list of [x, y] centres")),
        })
        .collect()
}

/// One screen's layout.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenLayout {
    pub id: String,
    /// The size the rectangles are written in.
    pub design: [f32; 2],
    /// An image drawn over the whole design space, under the widgets.
    pub background: Option<String>,
    /// The order the focus goes through the widgets in (`focus`: names); empty: by place.
    pub focus: Vec<String>,
    /// Widget name → rectangle (x, y, w, h) in the design space.
    pub widgets: Vec<(String, [f32; 4])>,
    /// The widgets given in full (`{kind, rect, …}`): the original-style screens.
    pub items: Vec<WidgetDef>,
    /// Drawn over the screen under it (a dialog), not on its own.
    pub dialog: bool,
    /// A box in the look of the skin's prompts, drawn under the widgets (`frame:`), and
    /// which of the skin's frame kits it has (`frame_style:`).
    pub frame: Option<[f32; 4]>,
    pub frame_style: u8,
    /// Whether the campaign clock runs while this screen (or dialog) is on top
    /// (`clock: run | pause`; RQ-UI-16). `None`: runs (as before).
    pub clock_runs: Option<bool>,
    /// The history's size while navigating from this screen as home (`history: N`; the
    /// original's 29). Read from the first screen.
    pub history: Option<usize>,
    /// Panels that are hidden until something shows them (`hidden`).
    pub hidden: Vec<String>,
    pub pack: usize,
}

/// The widgets the strategy screen (`starmap`) places.
pub const STARMAP_WIDGETS: [&str; 5] = ["top", "map", "nav", "info", "panel"];

/// The engine's own layout of the strategy screen, 1280 × 720.
pub fn default_starmap() -> ScreenLayout {
    ScreenLayout {
        id: "starmap".into(),
        design: [1280.0, 720.0],
        background: None,
        focus: Vec::new(),
        widgets: vec![
            ("top".into(), [0.0, 0.0, 1280.0, 44.0]),
            ("map".into(), [8.0, 52.0, 790.0, 660.0]),
            ("nav".into(), [806.0, 52.0, 466.0, 72.0]),
            ("info".into(), [806.0, 132.0, 466.0, 212.0]),
            ("panel".into(), [806.0, 352.0, 466.0, 360.0]),
        ],
        items: Vec::new(),
        dialog: false,
        frame: None,
        frame_style: 0,
        clock_runs: None,
        history: None,
        hidden: Vec::new(),
        pack: 0,
    }
}

impl ScreenLayout {
    /// An empty screen of a set in the engine's 1280 × 720 design space (what a pack's
    /// `screens.<id>` is read over).
    pub fn empty(id: &str, pack: usize) -> ScreenLayout {
        ScreenLayout {
            id: id.to_string(),
            design: [1280.0, 720.0],
            background: None,
            focus: Vec::new(),
            widgets: Vec::new(),
            items: Vec::new(),
            dialog: false,
            frame: None,
            frame_style: 0,
            clock_runs: None,
            history: None,
            hidden: Vec::new(),
            pack,
        }
    }

    /// A widget's rectangle in the design space.
    pub fn widget(&self, name: &str) -> Option<[f32; 4]> {
        self.widgets.iter().find(|(n, _)| n == name).map(|(_, r)| *r)
    }

    /// Parses `screens.<id>` over `base` (the engine's layout for that screen): the
    /// pack's design space, background and the widgets it names; the rest keep `base`.
    pub fn parse(id: &str, g: Get, base: ScreenLayout, known: &[&str], pack: usize) -> Result<ScreenLayout, String> {
        let mut l = ScreenLayout { id: id.to_string(), pack, ..base };
        if let Some(d) = g.node("design") {
            let v = numbers(d).ok_or("design: expected [width, height]")?;
            match v.as_slice() {
                [w, h] if *w > 0.0 && *h > 0.0 => l.design = [*w, *h],
                _ => return Err("design: expected [width, height]".into()),
            }
        }
        l.background = g.str("background").map(str::to_string).or(l.background);
        l.dialog = g.bool("dialog").unwrap_or(l.dialog);
        l.frame = rect_of(&g, "frame")?.or(l.frame);
        l.frame_style = g.num("frame_style").map_or(l.frame_style, |v| v.clamp(0.0, 3.0) as u8);
        l.clock_runs = match g.str("clock") {
            None => l.clock_runs,
            Some("run") => Some(true),
            Some("pause") => Some(false),
            Some(o) => return Err(format!("clock: '{o}' is not run or pause")),
        };
        if let Some(n) = g.num("history") {
            if n < 1.0 || n.fract() != 0.0 {
                return Err(format!("history: {n} is not a whole number of screens (at least 1)"));
            }
            l.history = Some(n as usize);
        }
        for (name, n) in g.map("widgets") {
            // A full widget definition (an original-style screen's).
            if n.as_map().is_some() {
                let w = WidgetDef::parse(name, Get(n)).map_err(|e| format!("widgets.{name}: {e}"))?;
                l.widgets.retain(|(x, _)| x != name);
                l.widgets.push((name.clone(), w.rect));
                l.items.retain(|x| x.name != *name);
                l.items.push(w);
                continue;
            }
            if !known.is_empty() && !known.contains(&name.as_str()) {
                return Err(format!("widgets.{name}: not one of {}", known.join(", ")));
            }
            let r = numbers(n).filter(|v| v.len() == 4).ok_or(format!("widgets.{name}: expected [x, y, w, h]"))?;
            let r = [r[0], r[1], r[2], r[3]];
            match l.widgets.iter_mut().find(|(n, _)| n == name) {
                Some((_, old)) => *old = r,
                None => l.widgets.push((name.clone(), r)),
            }
        }
        if g.node("hidden").is_some() {
            l.hidden = g.list("hidden");
        }
        if g.node("focus").is_some() {
            l.focus = g.list("focus");
        }
        if let Some(name) = l.focus.iter().find(|n| !l.items.iter().any(|w| w.name == **n)) {
            return Err(format!("focus: the screen has no widget '{name}'"));
        }
        Ok(l)
    }
}

/// An optional `[x, y, w, h]` key.
fn rect_of(g: &Get, key: &str) -> Result<Option<[f32; 4]>, String> {
    match g.node(key) {
        None => Ok(None),
        Some(n) => match numbers(n).as_deref() {
            Some([x, y, w, h]) => Ok(Some([*x, *y, *w, *h])),
            _ => Err(format!("{key}: expected [x, y, w, h]")),
        },
    }
}

fn numbers(n: &crate::formats::yaml::Node) -> Option<Vec<f32>> {
    n.as_seq()?.iter().map(|x| x.as_str()?.trim().parse().ok()).collect()
}

/// The schema of `screens.<id>`.
pub fn schema() -> Ty {
    Ty::Def(vec![
        f("design", Ty::Numbers(2), "the design space the rectangles are written in"),
        f("background", Ty::Asset, "an image over the whole design space"),
        f("dialog", Ty::Bool, "drawn over the screen under it"),
        f("frame", Ty::Numbers(4), "a box in the look of the skin's prompts, under the widgets"),
        f("frame_style", Ty::Num, "which of the skin's frame kits the box has (dialog.kits: style1 to style3; default 0: rows2)"),
        f("focus", Ty::List(Box::new(Ty::Name)), "the order the keyboard and gamepad go through these widgets in (default: by where they are)"),
        f("hidden", Ty::List(Box::new(Ty::Name)), "panels that are hidden until a button shows them"),
        f("clock", Ty::Enum(&["run", "pause"]), "whether the campaign clock runs while this screen is on top (default run)"),
        f("history", Ty::Num, "on the first screen: how many screens Back remembers (the original: 29)"),
        f(
            "widgets",
            Ty::Dict(Box::new(Ty::Either(
                Box::new(Ty::Numbers(4)),
                Box::new(Ty::Struct(vec![
                    f("kind", Ty::Enum(&["image", "button", "value", "text", "list", "map", "info", "check", "anim", "graph", "knob", "pan", "model", "dropdown", "gauge", "facts", "stats", "stations"]), "what it is"),
                    f("rect", Ty::Numbers(4), "x, y, w, h in the design space"),
                    f("image", Ty::Asset, "its picture"),
                    f(
                        "images",
                        Ty::Struct(vec![
                            f("up", Ty::Asset, "normal"),
                            f("down", Ty::Asset, "pressed"),
                            f("hover", Ty::Asset, "under the mouse"),
                            f("disabled", Ty::Asset, "unavailable"),
                            f("sprite", Ty::Asset, "a sprite's base image (original:sprite#N): state k is row N+k"),
                            f("states", Ty::Num, "how many states the sprite has (1: nothing drawn when up)"),
                        ]),
                        "a button's states",
                    ),
                    f(
                        "action",
                        Ty::Text,
                        "open(<screen>), menu(<screen>), replace(<screen>), back, speed(n) (an index into clock.speeds), save, menu, testbed, traffic, list(prev|next|page_up|page_down|text_up|text_down|act|<n>), craft(best|clear|remove|rename|save|delete), order(submit|cancel), base(prev|next|rename|dismantle), overlay(normal|defences|damage|next), view(<yaw>, <pitch>), turn(left|right|up|down), zoom(in|out), category(prev|next|<n>[, <screen>]), battle(launch|abort), mission(launch|cancel|choose|lead), period(prev|next), new_base, origin, destination, swap, carrier, toggle(<panel>), hide(<panel>), show(<panel>)",
                    ),
                    f("value", Ty::Name, "a value: date, time, money, score, base, speed, selection, store, order_total, order_size, category, mission, briefing, result, debriefing, debriefing_story, origin, destination, distance, arrival, carrier, carrier_kind, craft, craft_pilot; of what the list has chosen: item, item_price, item_size, item_work, pilot, callsign, pilot_rank, pilot_kills, pilot_salary; and room, hangar_room, quarters_room, order_craft, order_pilots"),
                    f("source", Ty::Name, "a list: debriefing, bases, research, build, market, factory, hangar, contacts, supply, archive, reports, messages, ships, fit, pilots, recruits, sell, transfer, shipments, production, topics, modules, construct, base_info, base_costs"),
                    f("text", Ty::Text, "fixed text (a text key)"),
                    f("label", Ty::Text, "a button's caption when it has no images"),
                    f("size", Ty::Num, "text size, design pixels"),
                    f("colour", Ty::List(Box::new(Ty::Num)), "text colour, RGB or RGBA"),
                    f("align", Ty::Enum(&["left", "centre", "right"]), "text alignment"),
                    f("font_lit", Ty::Name, "a button's caption font while it is the chosen one"),
                    f("fill", Ty::List(Box::new(Ty::Num)), "a value's box behind its text, [r, g, b] or [r, g, b, a]"),
                    f("line", Ty::List(Box::new(Ty::Num)), "the frame of a value's box, [r, g, b] or [r, g, b, a]"),
                    f("format", Ty::Text, "the words round a value, %s standing for it: text or @key"),
                    f("font", Ty::Name, "a sheet font of the skin (skins.<id>.fonts): placed by the original's anchor rules"),
                    f("at", Ty::Numbers(2), "with font: the DrawText anchor [x, y] (glyph tops at y - the font's top)"),
                    f("monospace", Ty::Bool, "with font: every character in a cell of the widest glyph"),
                    f("centre", Ty::Numbers(2), "a sprite centred on this point (its size from the image)"),
                    f("pos", Ty::Numbers(2), "a sprite with its top-left at this point"),
                    f("states", Ty::Num, "how many states the sprite has"),
                    f("fire_on_press", Ty::Bool, "a button fires when pressed, not when released"),
                    f("repeat", Ty::Numbers(2), "a held button fires again after [delay, interval] ticks"),
                    f("group", Ty::Name, "a radio group: the chosen member stays latched"),
                    f("selected", Ty::Bool, "latched at the start"),
                    f("sound", Ty::Text, "the interface sound when pressed: a sounds: name, or none"),
                    f("tip", Ty::Text, "hover help (text or @key): a floating box after the cursor rests"),
                    f("frames", Ty::List(Box::new(Ty::Asset)), "an anim's frames, in turn; a gauge's, from empty to full; a button's: a cover that opens when the mouse comes near (images.down: pressed)"),
                    f("travel", Ty::Numbers(2), "how far a gauge's picture moves from empty to full (a slider)"),
                    f("spin", Ty::Num, "a model's turning speed, degrees a second (default 20; 0 = still)"),
                    f("pitch", Ty::Num, "the angle a model is seen from, degrees above its horizon (default 20)"),
                    f("zoom", Ty::Num, "a model's size: 1 (default) always fits as it turns, more is larger"),
                    f("interval", Ty::Num, "an anim's step, ticks (1/60 s; default 6)"),
                    f("with_clock", Ty::Bool, "an anim that moves only while the campaign clock runs"),
                    f(
                        "labels",
                        Ty::Struct(vec![
                            f("font", Ty::Name, "a sheet font of the skin (the original: its 6 px font)"),
                            f("colour", Ty::Numbers(3), "stars' labels (original: 160,160,0)"),
                            f("base_colour", Ty::Numbers(3), "bases' labels (original: 120,120,0)"),
                            f("rise", Ty::Num, "px above a star (original: 20)"),
                            f("base_rise", Ty::Num, "px above a base (original: 8)"),
                            f("box", Ty::Num, "objects within this square around the cursor are labelled (original: 30)"),
                            f("cycle", Ty::Num, "ticks each of several labels shows (original: 60)"),
                            f("margin", Ty::Num, "px kept inside a round map (original: 3)"),
                            f("size", Ty::Num, "how large the text over the map is: 1 the font's own size, 0.5 half (1)"),
                        ]),
                        "a map's labels the original's way: on hover, upper-cased, taking turns",
                    ),
                    f("row_height", Ty::Num, "a list in a sheet font: row pitch (default line height + 2)"),
                    f("row_size", Ty::Num, "a list in a sheet font: a row's own height when less than row_height"),
                    f("header", Ty::Num, "a list in a sheet font: height of the title strip at the top of rect (0: no title)"),
                    f("title_font", Ty::Name, "a list's title font (default: font)"),
                    f("detail", Ty::Numbers(4), "a list in a sheet font: where the selected row's full text goes"),
                    f("detail_font", Ty::Name, "the detail's font (default: font)"),
                    f("buttons", Ty::Numbers(4), "a list in a sheet font: where the selected row's actions go, as text buttons"),
                    f("style", Ty::Enum(&["plain", "compact"]), "a list in a sheet font: compact = the original's list box"),
                    f("columns", Ty::Text, "a list's header template (text or @key): columns split at ~, # = editable"),
                    f("bar", Ty::Numbers(3), "compact: the pulsing selection bar's colour (default green)"),
                    f("slots", Ty::List(Box::new(Ty::Numbers(2))), "sockets (centres) showing the selected craft's hard points"),
                    f("grid", Ty::List(Box::new(Ty::Numbers(2))), "cells (centres): the list drawn as icons (slot_icons) instead of rows; a click runs the row's first action"),
                    f(
                        "ring",
                        Ty::Struct(vec![
                            f("centre", Ty::Numbers(2), "the circle's middle"),
                            f("radius", Ty::Num, "to the cells' centres"),
                            f("count", Ty::Num, "how many cells"),
                            f("start", Ty::Num, "degrees from the top to the first, clockwise (0)"),
                        ]),
                        "grid's cells round a circle instead",
                    ),
                    f("pick", Ty::Bool, "a grid of portraits: a click selects (slot_selected marks it), a second acts; slot_empty fills free cells"),
                    f("grid_size", Ty::Numbers(2), "a cell's clickable size (default 64 x 56)"),
                    f("slot_size", Ty::Numbers(2), "a socket's clickable size (default 76 x 75)"),
                    f("slot_icons", Ty::Dict(Box::new(Ty::Asset)), "a fitted item's icon by item id, else by item kind"),
                    f("slot_unusable", Ty::Asset, "drawn on sockets past the hull's hard points"),
                    f("slot_empty", Ty::Asset, "a hard point with nothing fitted (default: nothing drawn)"),
                    f("slot_selected", Ty::Asset, "the selected socket's overlay, at (+1, +1)"),
                    f("slot_feather", Ty::Num, "px over which slot_selected's edge fades out (0)"),
                    f("kinds", Ty::List(Box::new(Ty::Name)), "the slot kinds the sockets and a fit list are about (default: all)"),
                    f("statistics", Ty::Bool, "databank and fit lists: the detail box begins with the figures of what the row is about (no)"),
                    f("facts", Ty::Struct(boxes::facts_schema()), "a facts widget's headings and values"),
                    f("stats", Ty::Struct(boxes::stats_schema()), "a stats widget's rows"),
                    f("stations", Ty::Struct(lab::stations_schema()), "a stations widget's rows: the bases and what each researches"),
                    f("alarm", Ty::List(Box::new(Ty::Asset)), "an anim's frames while a base's downlink is down"),
                    f("muster", Ty::Struct(battle::muster_schema()), "a map with source: battle: where the ships, their captions and the pilot's box go"),
                    f("ledger", Ty::Struct(battle::ledger_schema()), "a list with source: debriefing: the table's columns and words"),
                    f("leading", Ty::Num, "design pixels from line to line of a wrapped text (the font's own)"),
                    f("once", Ty::Bool, "an anim plays once from the opening of the screen and stays on its last frame"),
                    f("delay", Ty::Num, "an anim with once: ticks before it starts (0)"),
                    f("then", Ty::Numbers(2), "an anim with once goes on from this frame, one every so many ticks: [frame, ticks]"),
                    f(
                        "groups",
                        Ty::List(Box::new(Ty::Struct(vec![
                            f("name", Ty::Text, "the heading, text or @key"),
                            f("kinds", Ty::List(Box::new(Ty::Name)), "item kinds, or craft; empty: every other"),
                        ]))),
                        "a list of products parted under headings, in this order",
                    ),
                    f("spinner", Ty::List(Box::new(Ty::Asset)), "the editable column's up and down arrows after the number: [up, down] (instead of steppers)"),
                    f("ticks", Ty::Bool, "a box before each row to tick it for the order (no)"),
                    f("pictures", Ty::Dict(Box::new(Ty::Asset)), "a product's picture for image widgets with source: selected, by item or hull id"),
                    f("socket_layout", Ty::Name, "which of the hull's sockets: layouts places its hard points on slots"),
                    f("grid_cell", Ty::Asset, "drawn in every cell of grid, under its item"),
                    f(
                        "point",
                        Ty::Struct(vec![
                            f("names", Ty::Dict(Box::new(Ty::Text)), "each slot kind's name, text or @key"),
                            f("suffix", Ty::Text, "after the kind's name ( hard point)"),
                            f("empty", Ty::Text, "nothing is fitted (Empty)"),
                            f("stock", Ty::Text, "how many of the item under the cursor: %d (%d in store)"),
                            f("install", Ty::Text, "what a click does: %s is the item (Click to fit %s)"),
                            f("none", Ty::Text, "nothing in store fits"),
                        ]),
                        "a fit list's detail tells the chosen hard point and what is in it",
                    ),
                    f("steppers", Ty::List(Box::new(Ty::Asset)), "the editable column's - and + image: [normal, pressed] (default: text)"),
                    f(
                        "up",
                        Ty::Either(
                            Box::new(Ty::Numbers(4)),
                            Box::new(Ty::Struct(vec![
                                f("rect", Ty::Numbers(4), "x, y, w, h"),
                                f("pos", Ty::Numbers(2), "top-left; sized by the first image"),
                                f("images", Ty::List(Box::new(Ty::Asset)), "normal, pressed, disabled"),
                            ])),
                        ),
                        "a list's scroll-up arrow, or that of a text with a value (shown while there is more)",
                    ),
                    f(
                        "down",
                        Ty::Either(
                            Box::new(Ty::Numbers(4)),
                            Box::new(Ty::Struct(vec![
                                f("rect", Ty::Numbers(4), "x, y, w, h"),
                                f("pos", Ty::Numbers(2), "top-left; sized by the first image"),
                                f("images", Ty::List(Box::new(Ty::Asset)), "normal, pressed, disabled"),
                            ])),
                        ),
                        "a list's scroll-down arrow, or that of a text with a value",
                    ),
                    f("shape", Ty::Enum(&["rect", "round"]), "a map's viewport"),
                    f("months", Ty::List(Box::new(Ty::Text)), "a graph's month names, January first"),
                    f("panel", Ty::Text, "the panel the widget belongs to (hide(panel) / show(panel) / toggle(panel)); !panel: shown while that one is hidden; several, parted by commas: only while all of them say so"),
                    f("hot", Ty::Numbers(4), "where a button is pressed, if not on its whole picture (x, y, w, h)"),
                    f("outpost_marker", Ty::Asset, "a map's marker under a star with an outpost"),
                    f("markers", Ty::Dict(Box::new(Ty::Asset)), "a map's icons: base, ship, alien_base, alien_outpost, freighter, contact (contact_2: in turn with it); with source: battle, a picture per ship class"),
                    f("y_range", Ty::Numbers(2), "a graph's fixed y range (default: fitted to the values)"),
                    f("y_steps", Ty::Num, "a graph's y grid steps (fixed: default 18; fitted: about 6)"),
                    f("span", Ty::Num, "a relations graph: the months it shows (12)"),
                    f("marks", Ty::List(Box::new(Ty::Num)), "a relations graph: reputations (per cent) marked with a line"),
                    f("palette", Ty::List(Box::new(Ty::Numbers(3))), "a relations graph: the lines' colours, by the order of everyone charted (default: each one's own)"),
                    f(
                        "chart",
                        Ty::Struct(vec![
                            f("grid", Ty::Numbers(3), "the lines behind a graph"),
                            f("axis", Ty::Numbers(3), "a graph's axes and brackets"),
                            f("text", Ty::Numbers(3), "numbers, months and legends"),
                            f("mark", Ty::Numbers(3), "the finance report's low and high lines"),
                            f("levels", Ty::List(Box::new(Ty::Numbers(3))), "an activity map's cells: none, 1-5, 6-15, 16+"),
                        ]),
                        "the colours of a graph or an activity map, RGB (default: the original's greens)",
                    ),
                    f("base_portraits", Ty::List(Box::new(Ty::Asset)), "a map's level-2 picture of a system with a base: x-com, enemy"),
                    f("base_portrait_frames", Ty::Num, "the base pictures' animation frames"),
                    f("backdrop", Ty::Struct(Backdrop::schema()), "a map's picture behind the stars, sliding less than they do"),
                    f("objects", Ty::Struct(starmap::MapLook::schema()), "a map's stars, the things at them set apart, and the veil over what is not seen"),
                    f("details", Ty::Struct(Details::schema()), "a map's lines about the chosen object, over the map"),
                    f("system", Ty::Struct(system::SystemView::schema()), "a map's closest level: one star with its planets, belts and installations"),
                    f("pan", Ty::Struct(PanDef::schema()), "a ball that moves the map's view"),
                    f(
                        "knob",
                        Ty::Struct(vec![
                            f("frames", Ty::Asset, "the first of the knob's turning frames"),
                            f("count", Ty::Num, "how many frames"),
                            f("stops", Ty::List(Box::new(Ty::Numbers(2))), "click points, one per level"),
                            f("reach", Ty::Num, "px around a stop that selects it (default 14)"),
                            f("lamps_off", Ty::List(Box::new(Ty::Asset)), "a lamp per stop, off"),
                            f("lamps_on", Ty::List(Box::new(Ty::Asset)), "a lamp per stop, on"),
                            f("unavailable", Ty::Asset, "the lamp of a stop that cannot be chosen"),
                        ]),
                        "a view knob setting the map's zoom level",
                    ),
                    f("zoom_levels", Ty::List(Box::new(Ty::Num)), "a map's fixed zoom levels, map units per design pixel"),
                    f("legend", Ty::List(Box::new(Ty::Text)), "an activity map's legend: none, 1-5, 6-15, 16+ a month"),
                ])),
            ))),
            "widget → [x, y, w, h] (the testbed layout) or {kind, rect, …} (a screen of the set)",
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    #[test]
    fn widgets_and_actions_parse_for_the_screen_sets() {
        let n = yaml::parse(
            "design: [640, 480]\nbackground: art.png\nwidgets:\n  map: {kind: map, rect: [10, 20, 300, 300], shape: round}\n  \
             go: {kind: button, rect: [1, 2, 3, 4], images: {up: a.png, down: b.png}, action: open(bases)}\n  \
             cash: {kind: value, value: money, rect: [0, 0, 50, 10], colour: [1, 0, 0], align: right}",
        )
        .unwrap();
        let base = ScreenLayout {
            focus: Vec::new(),
            id: "csd".into(),
            design: [1.0, 1.0],
            background: None,
            widgets: vec![],
            items: vec![],
            dialog: false,
            frame: None,
            frame_style: 0,
            clock_runs: None,
            history: None,
            hidden: Vec::new(),
            pack: 0,
        };
        let l = ScreenLayout::parse("csd", Get(&n), base, &[], 0).unwrap();
        assert_eq!(l.items.len(), 3);
        let map = &l.items[0];
        assert_eq!((map.kind, map.round, map.rect), (WidgetKind::Map, true, [10.0, 20.0, 300.0, 300.0]));
        let go = &l.items[1];
        assert_eq!(go.action, Some(UiAction::Open("bases".into())));
        assert_eq!((go.images[0].as_deref(), go.images[1].as_deref()), (Some("a.png"), Some("b.png")));
        assert_eq!(
            (l.items[2].source.as_deref(), l.items[2].colour, l.items[2].align.as_str()),
            (Some("money"), Some([1.0, 0.0, 0.0, 1.0]), "right")
        );
        assert_eq!(UiAction::parse("speed(3)"), Ok(UiAction::Speed(3)));
        assert_eq!(UiAction::parse("back"), Ok(UiAction::Back));
        assert_eq!(UiAction::parse("menu(research)"), Ok(UiAction::MenuOpen("research".into())));
        assert_eq!(UiAction::parse("replace(csd)"), Ok(UiAction::Replace("csd".into())));
        assert_eq!(UiAction::parse("list(next)"), Ok(UiAction::List(ListOp::Next)));
        assert!(UiAction::parse("list(up)").is_err());
        assert_eq!(UiAction::parse("hide(side)"), Ok(UiAction::Hide("side".into())));
        assert_eq!(UiAction::parse("menu"), Ok(UiAction::Menu));
        assert_eq!(UiAction::parse("game_menu"), Ok(UiAction::GameMenu));
        let ck = yaml::parse("clock: pause\nhistory: 29\nwidgets: {}").unwrap();
        let ckl = ScreenLayout::parse("bases", Get(&ck), l.clone(), &[], 0).unwrap();
        assert_eq!((ckl.clock_runs, ckl.history), (Some(false), Some(29)));
        let bad_ck = yaml::parse("clock: slow").unwrap();
        assert!(ScreenLayout::parse("bases", Get(&bad_ck), l.clone(), &[], 0).is_err());
        assert!(UiAction::parse("fly(away)").is_err());
        assert_eq!((l.items[2].font.as_deref(), l.items[2].at, l.items[2].monospace), (None, None, false));
        let t = yaml::parse("widgets: {t: {kind: value, value: time, rect: [0, 0, 1, 1], font: readout, at: [561, 370], monospace: true}}").unwrap();
        let tl = ScreenLayout::parse("csd", Get(&t), l.clone(), &[], 0).unwrap();
        let tw = tl.items.iter().find(|w| w.name == "t").unwrap();
        assert_eq!((tw.font.as_deref(), tw.at, tw.monospace), (Some("readout"), Some([561.0, 370.0]), true));
        let li = yaml::parse(
            "widgets: {l: {kind: list, source: market, rect: [18, 272, 538, 188], font: body, row_height: 16, header: 18, \
             detail: [301, 42, 140, 123], buttons: [135, 42, 140, 123]}}",
        )
        .unwrap();
        let ll = ScreenLayout::parse("p", Get(&li), l.clone(), &[], 0).unwrap();
        let lw = &ll.items.iter().find(|w| w.name == "l").unwrap().list;
        assert_eq!((lw.row_height, lw.header, lw.detail), (Some(16.0), 18.0, Some([301.0, 42.0, 140.0, 123.0])));
        assert_eq!((lw.buttons, lw.title_font.as_deref()), (Some([135.0, 42.0, 140.0, 123.0]), None));
        let cl = yaml::parse(
            "widgets: {l: {kind: list, rect: [0, 0, 100, 100], font: body, style: compact, columns: '@orig.HDR', \
             up: [562, 290, 24, 24], down: {rect: [562, 314, 24, 24], images: [a.png, b.png]}}}",
        )
        .unwrap();
        let cll = ScreenLayout::parse("p", Get(&cl), l.clone(), &[], 0).unwrap();
        let cw = &cll.items.iter().find(|w| w.name == "l").unwrap().list;
        assert!(cw.compact);
        assert_eq!(cw.columns.as_deref(), Some("@orig.HDR"));
        assert_eq!(cw.up.as_ref().unwrap().rect, [562.0, 290.0, 24.0, 24.0]);
        assert_eq!(cw.down.as_ref().unwrap().images, vec!["a.png".to_string(), "b.png".to_string()]);
        let bad_s = yaml::parse("widgets: {l: {kind: list, rect: [0, 0, 1, 1], style: fancy}}").unwrap();
        assert!(ScreenLayout::parse("p", Get(&bad_s), l.clone(), &[], 0).unwrap_err().contains("fancy"));
        let sp = yaml::parse(
            "widgets: {b: {kind: button, centre: [516, 194], images: {sprite: 'original:sprite#372', states: 1}, action: open(bases)}, \
             r: {kind: button, pos: [81, 226], images: {sprite: 'original:sprite#1053'}, group: category, selected: true, \
             fire_on_press: true, repeat: [20, 5]}, c: {kind: check, rect: [0, 0, 100, 16], label: Sound}}",
        )
        .unwrap();
        let spl = ScreenLayout::parse("p", Get(&sp), l.clone(), &[], 0).unwrap();
        let b = spl.items.iter().find(|w| w.name == "b").unwrap();
        assert_eq!(
            (b.sprite.as_deref(), b.states, b.place),
            (Some("original:sprite#372"), 1, Some(Place::Centre([516.0, 194.0])))
        );
        let r = spl.items.iter().find(|w| w.name == "r").unwrap();
        assert_eq!(
            (r.states, r.group.as_deref(), r.selected, r.fire_on_press, r.repeat),
            (2, Some("category"), true, true, Some([20, 5]))
        );
        assert_eq!(r.place, Some(Place::TopLeft([81.0, 226.0])));
        assert_eq!(spl.items.iter().find(|w| w.name == "c").unwrap().kind, WidgetKind::Check);
        for bad in [
            "{kind: button, centre: [1, 2], pos: [1, 2]}",
            "{kind: button, rect: [0, 0, 1, 1], states: 0}",
            "{kind: button}",
            "{kind: button, rect: [0, 0, 1, 1], repeat: [1]}",
        ] {
            let n = yaml::parse(&format!("widgets: {{x: {bad}}}")).unwrap();
            assert!(ScreenLayout::parse("p", Get(&n), l.clone(), &[], 0).is_err(), "{bad}");
        }
        let an = yaml::parse(
            "widgets: {lamp: {kind: anim, pos: [59, 70], frames: [a.png, b.png], interval: 4}, \
             b: {kind: button, rect: [0, 0, 1, 1], sound: ui_click, tip: '@orig.S_CSD_BASES'}}",
        )
        .unwrap();
        let anl = ScreenLayout::parse("p", Get(&an), l.clone(), &[], 0).unwrap();
        let lamp = anl.items.iter().find(|w| w.name == "lamp").unwrap();
        assert_eq!((lamp.kind, lamp.frames.len(), lamp.interval, lamp.with_clock), (WidgetKind::Anim, 2, 4, false));
        let b = anl.items.iter().find(|w| w.name == "b").unwrap();
        assert_eq!((b.sound.as_deref(), b.tip.as_deref()), (Some("ui_click"), Some("@orig.S_CSD_BASES")));
        let ml = yaml::parse(
            "widgets: {m: {kind: map, rect: [66, 61, 333, 333], labels: {font: caption, rise: 18, size: 0.5}}}",
        )
        .unwrap();
        let mll = ScreenLayout::parse("p", Get(&ml), l.clone(), &[], 0).unwrap();
        let lab = mll.items.iter().find(|w| w.name == "m").unwrap().labels.clone().unwrap();
        assert_eq!((lab.font.as_deref(), lab.rise, lab.base_rise, lab.cycle), (Some("caption"), 18, 8, 60));
        assert_eq!((lab.size, MapLabels::default().size), (0.5, 1.0));
        let bad_i = yaml::parse("widgets: {a: {kind: anim, rect: [0, 0, 1, 1], interval: 0}}").unwrap();
        assert!(ScreenLayout::parse("p", Get(&bad_i), l.clone(), &[], 0).unwrap_err().contains("interval"));
        let bad_d = yaml::parse("widgets: {l: {kind: list, rect: [0, 0, 1, 1], detail: [1, 2]}}").unwrap();
        assert!(ScreenLayout::parse("p", Get(&bad_d), l.clone(), &[], 0).unwrap_err().contains("detail:"));
        let bad_at = yaml::parse("widgets: {t: {kind: value, rect: [0, 0, 1, 1], at: [1]}}").unwrap();
        assert!(ScreenLayout::parse("csd", Get(&bad_at), l.clone(), &[], 0).unwrap_err().contains("at:"));
        let bad = yaml::parse("widgets: {x: {kind: dial, rect: [0, 0, 1, 1]}}").unwrap();
        let base = ScreenLayout {
            focus: Vec::new(),
            id: "csd".into(),
            design: [1.0, 1.0],
            background: None,
            widgets: vec![],
            items: vec![],
            dialog: false,
            frame: None,
            frame_style: 0,
            clock_runs: None,
            history: None,
            hidden: Vec::new(),
            pack: 0,
        };
        assert!(ScreenLayout::parse("csd", Get(&bad), base, &[], 0).unwrap_err().contains("dial"));
    }

    #[test]
    fn a_graph_takes_its_colours_from_the_pack() {
        let y = "w: {kind: graph, rect: [0, 0, 9, 9], chart: {text: [1, 0.5, 0], levels: [[0, 0, 0], [0, 0, 1]]}}";
        let doc = yaml::parse(y).unwrap();
        let w = WidgetDef::parse("w", Get(Get(&doc).node("w").unwrap())).unwrap();
        assert_eq!(w.chart.text, [1.0, 0.5, 0.0, 1.0]);
        assert_eq!(w.chart.levels[1], [0.0, 0.0, 1.0, 1.0]);
        let d = ChartColours::default();
        assert_eq!((w.chart.grid, w.chart.levels[2]), (d.grid, d.levels[2]), "the rest as they were");
    }

    #[test]
    fn the_management_screens_keys_parse() {
        let doc = yaml::parse(
            "widgets: {v: {kind: model, source: craft, rect: [0, 0, 9, 9], zoom: 1.5}, \
             w: {kind: model, source: base, rect: [0, 0, 9, 9], spin: 0, pitch: 5}, \
             fit: {kind: list, source: fit, rect: [0, 0, 9, 9], kinds: [beam, missile], grid: [[1, 2], [3, 4]], \
                   slots: [[5, 6]], steppers: [a.png, b.png]}}",
        )
        .unwrap();
        let l = ScreenLayout::parse("p", Get(&doc), ScreenLayout::empty("p", 0), &[], 0).unwrap();
        let get = |n: &str| l.items.iter().find(|w| w.name == n).unwrap();
        assert_eq!((get("v").kind, get("v").zoom, get("v").spin), (WidgetKind::Model, 1.5, 20.0));
        assert_eq!((get("w").zoom, get("w").spin, get("w").pitch), (1.0, 0.0, 5.0));
        let fit = &get("fit").list;
        assert_eq!(fit.kinds, ["beam", "missile"]);
        assert_eq!((fit.grid.clone(), fit.slots.clone()), (vec![[1.0, 2.0], [3.0, 4.0]], vec![[5.0, 6.0]]));
        assert_eq!((fit.steppers.len(), fit.grid_size), (2, [64.0, 56.0]));
        // Their actions, and mistakes in them.
        for (text, action) in [
            ("order(submit)", UiAction::Order(OrderOp::Submit)),
            ("order(cancel)", UiAction::Order(OrderOp::Cancel)),
            ("craft(remove)", UiAction::Craft(CraftOp::Remove)),
            ("base(prev)", UiAction::Base(-1)),
            ("destination", UiAction::Destination),
            ("origin", UiAction::Origin),
            ("swap", UiAction::Swap),
            ("carrier", UiAction::Carrier),
            ("topic(assign)", UiAction::Topic(TopicOp::Assign)),
            ("links(down)", UiAction::Topic(TopicOp::LinkDown)),
            ("list(page_down)", UiAction::List(ListOp::PageDown)),
            ("list(act)", UiAction::List(ListOp::Act(0))),
            ("list(2)", UiAction::List(ListOp::Act(1))),
        ] {
            assert_eq!(UiAction::parse(text), Ok(action), "{text}");
        }
        for bad in ["order(later)", "craft(paint)", "base(home)", "list(0)", "list(up)"] {
            assert!(UiAction::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_layout_moves_only_what_it_names() {
        let n = yaml::parse("design: [1920, 1080]\nwidgets: {map: [0, 0, 1000, 1080]}").unwrap();
        let l = ScreenLayout::parse("starmap", Get(&n), default_starmap(), &STARMAP_WIDGETS, 1).unwrap();
        // A focus order may only name widgets the screen has.
        let order = |list: &str| {
            let text = format!("focus: [{list}]\nwidgets: {{a: {{kind: text, text: x, rect: [0, 0, 9, 9]}}}}");
            let n = crate::formats::yaml::parse(&text).unwrap();
            ScreenLayout::parse("x", Get(&n), ScreenLayout::empty("x", 0), &[], 0).map(|l| l.focus)
        };
        assert_eq!(order("a").unwrap(), ["a"]);
        assert!(order("a, b").unwrap_err().contains("no widget 'b'"));
        assert_eq!(l.design, [1920.0, 1080.0]);
        assert_eq!(l.widget("map"), Some([0.0, 0.0, 1000.0, 1080.0]));
        assert_eq!(l.widget("info"), default_starmap().widget("info"), "unnamed widgets keep the engine's place");
        let bad = yaml::parse("widgets: {radar: [0, 0, 1, 1]}").unwrap();
        assert!(ScreenLayout::parse("starmap", Get(&bad), default_starmap(), &STARMAP_WIDGETS, 0)
            .unwrap_err()
            .contains("radar"));
    }

    #[test]
    fn a_ring_of_portraits_starts_at_the_top_and_runs_clockwise() {
        let parse = |t: &str| WidgetDef::parse("faces", Get(&crate::formats::yaml::parse(t).unwrap()));
        let w = parse("{kind: list, source: pilots, rect: [0, 0, 9, 9], pick: true, ring: {centre: [100, 50], radius: 40, count: 4}}");
        let l = w.unwrap().list;
        assert!(l.pick);
        for (at, want) in l.grid.iter().zip([[100.0, 10.0], [140.0, 50.0], [100.0, 90.0], [60.0, 50.0]]) {
            assert!((at[0] - want[0]).abs() < 0.01 && (at[1] - want[1]).abs() < 0.01, "{at:?} {want:?}");
        }
        for bad in
            ["{radius: 4, count: 4}", "{centre: [1, 2], radius: 0, count: 4}", "{centre: [1, 2], radius: 4, count: 0}"]
        {
            assert!(
                parse(&format!("{{kind: list, source: pilots, rect: [0, 0, 9, 9], ring: {bad}}}")).is_err(),
                "{bad}"
            );
        }
        assert_eq!(UiAction::parse("period(prev)"), Ok(UiAction::Period(-1)));
        assert!(UiAction::parse("period(2)").is_err());
    }
}
