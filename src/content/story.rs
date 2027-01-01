//! # Story data: events, arcs, rival plans, relations, endings (Stage 5)
//!
//! What turns the strategy layer into a campaign with a beginning, a middle and an end.
//! All of it is pack data in the strategy files:
//!
//! ```yaml
//! events:
//!   chapter_2:
//!     arc: serial                      # fires only as the arc's next step
//!     when: "day >= 20 and research(heat_rays)"
//!     check: daily                     # daily, weekly, monthly, after_battle, on_research
//!     chance: 50%                      # per check, once `when` holds (default: certain)
//!     do: ["message(Chapter 2: The Black Comet)", "mission(pocket_ambush)", set_flag(chapter_2)]
//!     choices: [{text: Pay them off, do: ["money(-200000)", "relation(raiders, +40)"]},
//!               {text: Refuse, do: ["relation(raiders, -20)"]}]
//!     once: true                       # default; cooldown: 30d for repeating events
//! arcs: {serial: {steps: [chapter_1, chapter_2, …]}}
//! plans:
//!   eclipse_engine:
//!     owner: dominion
//!     stages: [{name: Frame, count: 6}, {name: Core, count: 6}]
//!     start_when: "flag(chapter_3)"
//!     every: 6d                        # a shipment leaves this often …
//!     chance: 70%                      # … with this chance
//!     raid: cosmium_shipment           # … as a contact of this raid; one that arrives adds a component
//!     warnings: [{at: 50%, do: ["message(The Engine is half built)"]}]
//!     complete: ["defeat(engine_lit)"]
//! relations:
//!   dynamic: true
//!   start: {senate: 30, cartel: -10, raiders: -60}
//!   drift: 2                           # per month, towards 0
//!   stances: {hostile: -40, wary: -10, neutral: 20, friendly: 60}   # upper bounds; above: allied
//! strategist: {aggression: {start: 1, min: 0.5, max: 2, up: 0.15, down: 0.1}, calm_after_wins: 2}
//! endings: {engine_destroyed: {text: …, victory: true}, engine_lit: {text: …}}
//! campaign_end:
//!   victory: [{when: "flag(engine_destroyed)", ending: engine_destroyed}]
//!   defeat: [{when: "bases == 0", ending: last_base}]
//! encyclopaedia: {dominion: {title: The Umbral Dominion, text: …, unlock: "day >= 0", about: [items.x]}}
//! ```
//!
//! Every condition uses the campaign context ([`crate::script::campaign`]), with the
//! story's own queries (`arc(x)`, `plan(x)`, `relation(x)`, `fired(x)`, `battles_won`);
//! every action list is checked against [`crate::script::action::EVENT_ACTIONS`] when the
//! rules load.

use super::relations::Ties;
use super::schema::{f, quantity, Get, Ty, Unit};
use crate::formats::yaml::Node;
use crate::script::{self, action, Expr};

/// How often an event is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Daily,
    Weekly,
    Monthly,
    AfterBattle,
    OnResearch,
    /// Only the side-mission scheduler fires it (`side_missions:`).
    Scheduled,
}

/// A choice the player makes when an event fires.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub text: String,
    pub actions: Vec<action::Action>,
}

/// `events.<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct EventDef {
    pub id: String,
    pub when: Option<Expr>,
    pub chance: f32,
    pub check: Check,
    pub actions: Vec<action::Action>,
    pub choices: Vec<Choice>,
    pub once: bool,
    /// Hours between firings of a repeating event.
    pub cooldown: f32,
    /// The arc it is a step of (index into `arcs`).
    pub arc: Option<usize>,
    /// `delay: [min, max]` hours: once it would fire, it fires that much later instead
    /// (the MacArthur's 24 – 48 hours, RQ-S-15).
    pub delay: Option<[f32; 2]>,
    /// `latest`: checked every day whatever `check` says; once it holds the event fires, chance
    /// or no chance (what a battle may bring early comes by itself in the end).
    pub latest: Option<Expr>,
    /// `replayable`: whether its mission comes round again when it was not won. Yes: until it is
    /// won, and the next step of its arc waits for that. No: never. Not said: its arc's `retry`.
    pub replayable: Option<bool>,
    /// `retry`: the hours until its mission comes round again, instead of its arc's `retry`.
    pub retry: Option<f32>,
    /// `every`: hours between its checks, in place of `check`. What it brings waits until the
    /// enemy leaves some peace (`tempo:`), a craft is ready and nothing else is offered.
    pub every: Option<f32>,
    /// `after`: whether it comes again once its mission was flown or declined, in place of
    /// `once` and `cooldown`.
    pub after: Option<super::offers::After>,
    /// `settled`: what happens once its mission has been flown or declined, whatever came of it
    /// (but not while it only waits for a craft to be ready).
    pub settled: Vec<action::Action>,
}

/// One entry of the side-mission scheduler: a `scheduled` event, the months it may fire
/// in (whole 30-day months since the start), and its chance.
#[derive(Debug, Clone, PartialEq)]
pub struct SideMission {
    pub event: usize,
    pub months: [f32; 2],
    pub chance: f32,
}

/// `side_missions:` (RQ-S-13, strategy README §6.2): checked every `every` hours (a random
/// time in the range), firing the first qualifying entry of `list` in order.
#[derive(Debug, Clone, PartialEq)]
pub struct SideMissions {
    pub every: [f32; 2],
    /// Hours to the first check (`first_check`; else the least of `every`).
    pub first: [f32; 2],
    pub list: Vec<SideMission>,
}

/// `strategist.economy:` — the aliens' treasury and tech level (RQ-S-14, README §6.1): income
/// every `income_every` hours (`income`, an expression), split every `split_every` hours by
/// `ratios` (research, goods, Doomsday), research money spent every `spend_every` hours up to
/// `research_per_downlink` × `downlinks` / 7 (/ 14 with none), and the tech level rising at
/// `tech_levels` (per difficulty level, `[to 2, to 3]` research money).
#[derive(Debug, Clone, PartialEq)]
pub struct AlienEconomy {
    pub income_every: f32,
    pub income: Expr,
    pub split_every: f32,
    pub ratios: [f32; 3],
    pub spend_every: f32,
    pub research_per_downlink: f32,
    pub downlinks: f32,
    pub tech_levels: Vec<[f32; 2]>,
}

/// One thing an intelligence table (`intelligence.<table>`) may reveal: drawn by
/// `intel(<table>)` when `when` holds, by weight, and run (see [`crate::campaign::intel`]).
#[derive(Debug, Clone, PartialEq)]
pub struct IntelEntry {
    pub when: Option<Expr>,
    pub weight: f32,
    /// Drawn at most once a campaign.
    pub once: bool,
    pub actions: Vec<action::Action>,
}

/// The actions an intelligence entry may not use: they take over the screen or end the
/// campaign, and the entry is drawn while a debriefing is on it.
const NOT_IN_INTEL: [&str; 8] =
    ["mission", "assignment", "video", "play_cutscene", "card", "victory", "defeat", "intel"];

impl EventDef {
    /// The title of its card, if it shows one: what a chapter is known by.
    pub fn card_title(&self) -> Option<&str> {
        let card = self.actions.iter().find(|a| a.name == "card")?.args.first()?;
        Some(card.split_once('|').map_or(card.as_str(), |(title, _)| title).trim())
    }

    /// Its card's title and text, if it shows one.
    pub fn card(&self) -> Option<(&str, &str)> {
        let card = self.actions.iter().find(|a| a.name == "card")?.args.first()?;
        let (title, text) = card.split_once('|').unwrap_or((card.as_str(), ""));
        Some((title.trim(), text.trim()))
    }

    /// The missions it offers: at once, then with each of its choices.
    pub fn missions(&self) -> impl Iterator<Item = &str> {
        let chosen = self.choices.iter().flat_map(|c| &c.actions);
        let all = self.actions.iter().chain(chosen).filter(|a| a.name == "mission");
        all.filter_map(|a| a.args.first()).map(String::as_str)
    }

    /// The first mission it offers at once, and whether that one waits at the base (an
    /// `assignment`).
    pub fn offers(&self) -> Option<(&str, bool)> {
        let a = self.actions.iter().find(|a| matches!(a.name, "mission" | "assignment"))?;
        Some((a.args.first()?.as_str(), a.name == "assignment"))
    }
}

/// `arcs.<id>`: events that fire in order.
#[derive(Debug, Clone, PartialEq)]
pub struct ArcDef {
    pub id: String,
    /// Indices into `events`.
    pub steps: Vec<usize>,
    /// Least hours between one step and the next, whatever their conditions say.
    pub gap: f32,
    /// Hours after which a step's mission that was lost, left or declined is offered once more
    /// (`None`: never).
    pub retry: Option<f32>,
}

/// One stage of a rival plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Stage {
    pub name: String,
    pub count: u32,
    /// Finished pieces of the stage wait for this before they are shipped.
    pub ship_when: Option<Expr>,
    /// Until this holds, no more than half of the stage's pieces count when they arrive.
    pub half_until: Option<Expr>,
    /// The research topic a captured container of this stage opens.
    pub topic: Option<String>,
    /// The rival's tech level a piece of this stage needs (with the plan's `order`).
    pub tech: u8,
}

/// `plans.<id>.order`: with `work` and `rebuild`, each piece is ordered and paid for before the
/// work on it begins.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PieceOrder {
    /// Hours between two orders, at least.
    pub every: f32,
    /// What a piece costs the rival, out of the plan's share of its treasury.
    pub price: f32,
}

/// `plans.<id>.convoy`: what flies with a piece, instead of what the raid's mission brings.
#[derive(Debug, Clone, PartialEq)]
pub struct Convoy {
    /// Ships in all, the carrier too: with a real piece, and with a decoy.
    pub ships: u32,
    pub decoy_ships: u32,
    /// The escorts' class, and by stage that of a decoy's.
    pub escort: String,
    pub decoy_escorts: Vec<String>,
    /// One more ship may go along with a decoy: its class, from which tech level, its chance.
    pub extra: Option<(String, u8, f32)>,
}

/// `plans.<id>.decoys`: with `rebuild` and `container`, convoys sent only to be caught, so that a
/// player who let the real pieces through can still find one to study.
#[derive(Debug, Clone, PartialEq)]
pub struct Decoys {
    /// The chance of one after each real shipment.
    pub after_piece: f32,
    /// The chance at each work update while no convoy is out.
    pub idle: f32,
    /// After more than this many decoys for a stage its topic opens by itself (0: never).
    pub give_up: u32,
    /// Decoys go on when the player lacks no piece: the chance that one poses as each stage,
    /// tried from the last, the first stage taking the rest. Empty: they stop.
    pub known: Vec<f32>,
}

/// `plans.<id>`: a rival's project, built from shipments the player can intercept.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanDef {
    pub id: String,
    pub owner: String,
    pub stages: Vec<Stage>,
    pub start_when: Option<Expr>,
    /// Hours between shipment rolls.
    pub every: f32,
    pub chance: f32,
    /// With `alien_bases`: each piece takes this much work (technician-hours; the rival's
    /// outposts' technicians work on it every 20 h) and is shipped when done, instead of the
    /// `every` / `chance` rolls. 0: the rolls.
    pub work: f32,
    /// With `work`: one piece under way at a time, and one that is lost is made again.
    pub rebuild: bool,
    /// The ship class that carries the pieces: capturing one opens its stage's `topic`.
    pub container: Option<String>,
    /// Decoy convoys, carrying a piece the player still lacks.
    pub decoys: Option<Decoys>,
    /// Each piece is ordered and paid for (`order`); `None`: work simply goes on.
    pub order: Option<PieceOrder>,
    /// The ships of a shipment (`convoy`), which then sets out from one of the rival's outposts.
    pub convoy: Option<Convoy>,
    /// The raid (index into the strategy's raids) a shipment flies as.
    pub raid: Option<usize>,
    /// `(fraction, actions)`, in order. (`left: n` is written as the fraction that leaves `n`.)
    pub warnings: Vec<(f32, Vec<action::Action>)>,
    pub complete: Vec<action::Action>,
}

impl PlanDef {
    /// Components in all.
    pub fn total(&self) -> u32 {
        self.stages.iter().map(|s| s.count).sum::<u32>().max(1)
    }

    /// The stage piece number `n` (from 0) belongs to, and how many of its pieces come before it.
    pub fn stage_of(&self, n: u32) -> Option<(usize, u32)> {
        let mut before = n;
        for (k, s) in self.stages.iter().enumerate() {
            if before < s.count {
                return Some((k, before));
            }
            before -= s.count;
        }
        None
    }
}

/// Relations between the player and the other factions.
#[derive(Debug, Clone, PartialEq)]
pub struct Relations {
    pub dynamic: bool,
    /// The player's own faction, which has no opinion of itself: nothing moves or records its
    /// standing.
    pub own: Option<String>,
    /// Faction id → starting standing (−100..100).
    pub start: Vec<(String, f32)>,
    /// Standing moved towards 0 each month.
    pub drift: f32,
    /// `(stance, upper bound)` in ascending order; above the last: `allied`.
    pub stances: Vec<(String, f32)>,
    /// What some factions do besides: `returns`, `raiding`, `allies`, `invites`.
    pub ties: Ties,
}

impl Relations {
    /// The stance for a standing.
    pub fn stance(&self, standing: f32) -> &str {
        self.stances.iter().find(|(_, up)| standing <= *up).map(|(s, _)| s.as_str()).unwrap_or("allied")
    }

    /// The highest standing at which a faction is hostile (-100 if there is no such stance).
    pub fn hostile_until(&self) -> f32 {
        self.stances.iter().find(|(s, _)| s == "hostile").map_or(-100.0, |(_, up)| *up)
    }
}

/// The rival's mood: raids scale with its aggression.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strategist {
    pub start: f32,
    pub min: f32,
    pub max: f32,
    /// Monthly rise while the player wins fewer than `calm_after_wins` battles…
    pub up: f32,
    /// … and fall when the player wins at least that many.
    pub down: f32,
    pub calm_after_wins: u32,
}

impl Default for Strategist {
    fn default() -> Self {
        Strategist { start: 1.0, min: 1.0, max: 1.0, up: 0.0, down: 0.0, calm_after_wins: 0 }
    }
}

/// `endings.<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ending {
    pub id: String,
    pub text: String,
    pub victory: bool,
    /// A video played when the campaign ends this way (credits, a cut-scene).
    pub video: Option<String>,
    /// The screen (`screens.<id>`) that shows it; `None`: the engine's own page.
    pub screen: Option<String>,
}

/// An encyclopaedia entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub text: String,
    pub unlock: Option<Expr>,
    /// It is taken out again once this holds.
    pub until: Option<Expr>,
    /// The heading it is listed under (none: "General"); headings are paged through in the
    /// order they first appear.
    pub category: Option<String>,
    /// A picture shown with it.
    pub picture: Option<String>,
    /// The ship or object class, or the model set, a 3D view shows for it.
    pub shows: Option<String>,
    /// The research topic it is about: it is listed once that topic is known, and the
    /// research screen shows its picture.
    pub topic: Option<String>,
    /// Listed only once a `page(<id>)` action has handed it out (`given:`).
    pub given: bool,
    /// The items, craft and modules it describes (`items.x`, `hulls.x`, `modules.x`): a right
    /// click on one of them opens it.
    pub about: Vec<String>,
    /// Ship, station or module classes: it is listed once the player has met one of them in a
    /// battle, and that first meeting scores `score`.
    pub met: Vec<String>,
    pub score: f32,
}

/// The story layer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StoryDef {
    pub events: Vec<EventDef>,
    pub arcs: Vec<ArcDef>,
    pub plans: Vec<PlanDef>,
    pub relations: Option<Relations>,
    pub strategist: Strategist,
    pub endings: Vec<Ending>,
    /// `(condition, ending index)`.
    pub victory: Vec<(Expr, usize)>,
    pub defeat: Vec<(Expr, usize)>,
    pub encyclopaedia: Vec<Entry>,
    /// The side-mission scheduler, if the campaign has one.
    pub side_missions: Option<SideMissions>,
    /// What `intel(<table>)` may reveal (`intelligence:`).
    pub intelligence: Vec<(String, Vec<IntelEntry>)>,
    /// The aliens' treasury and tech level, if the campaign models them.
    pub alien_economy: Option<AlienEconomy>,
}

/// The dictionary sections of the story layer.
pub const DEF_SECTIONS: [&str; 5] = ["events", "arcs", "plans", "endings", "encyclopaedia"];
impl StoryDef {
    /// The index of the event `id`.
    pub fn event(&self, id: &str) -> Option<usize> {
        self.events.iter().position(|e| e.id == id)
    }
    /// The hours after which a mission of `e` that was not won comes round again: the event's
    /// own `retry`, else its arc's.
    pub fn retry(&self, e: &EventDef) -> Option<f32> {
        e.retry.or_else(|| self.arcs[e.arc?].retry)
    }
    /// The index of the arc `id`.
    pub fn arc(&self, id: &str) -> Option<usize> {
        self.arcs.iter().position(|a| a.id == id)
    }
    /// The index of the plan `id`.
    pub fn plan(&self, id: &str) -> Option<usize> {
        self.plans.iter().position(|p| p.id == id)
    }
    /// The index of the ending `id`.
    pub fn ending(&self, id: &str) -> Option<usize> {
        self.endings.iter().position(|e| e.id == id)
    }

    /// Builds the story layer. `schema` is the campaign condition schema (its names
    /// include every story id); `raids` the strategy's raid ids; `scripts` the packs'
    /// script files, for `script(...)` entries in action lists (campaign context).
    pub fn build(
        defs: &[(&str, &str, &Node)],
        global: &dyn Fn(&str) -> Option<Node>,
        schema: &script::Schema,
        raids: &[String],
        scripts: &script::stmt::Library,
        errors: &mut Vec<String>,
    ) -> StoryDef {
        let rd = Reader { defs, schema, hooks: action::Hooks { library: scripts, schema, context: "campaign" } };
        let mut events = events(&rd, errors);
        let arcs = arcs(&rd, &events, errors);
        // An event listed as an arc's step belongs to that arc even without `arc:`.
        for (a, arc) in arcs.iter().enumerate() {
            for &s in &arc.steps {
                events[s].arc = Some(a);
            }
        }
        let plans = of(defs, "plans").map(|(id, g)| plan(&rd, id, g, raids, errors)).collect();
        let relations = global("relations").map(|n| relations(&n, errors));
        let strategist = global("strategist").map(|n| strategist(&n)).unwrap_or_default();
        let endings = endings(&rd);
        let (victory, defeat) = campaign_end(&rd, global("campaign_end"), &endings, errors);
        let encyclopaedia = encyclopaedia(&rd, errors);
        let side_missions = global("side_missions").map(|n| side_missions(&n, &events, errors));
        let intelligence = intelligence(&rd, global("intelligence"), errors);
        let alien_economy = global("strategist").and_then(|n| alien_economy(&n, schema, errors));
        StoryDef {
            events,
            arcs,
            plans,
            relations,
            strategist,
            endings,
            victory,
            defeat,
            encyclopaedia,
            side_missions,
            intelligence,
            alien_economy,
        }
    }
}

/// The definitions of one section, as `(id, accessor)`. (A plain function rather than a
/// closure, so its signature can tie the iterator's lifetime to `defs`.)
fn of<'a>(defs: &'a [(&'a str, &'a str, &'a Node)], s: &'a str) -> impl Iterator<Item = (&'a str, Get<'a>)> + 'a {
    defs.iter().filter(move |(sec, _, _)| *sec == s).map(|(_, id, n)| (*id, Get(n)))
}

/// What the story sections are read with.
struct Reader<'a> {
    /// The resolved definitions.
    defs: &'a [(&'a str, &'a str, &'a Node)],
    /// The campaign context of the condition language.
    schema: &'a script::Schema,
    /// Lets `script(...)` entries of action lists be compiled.
    hooks: action::Hooks<'a>,
}

impl Reader<'_> {
    /// Parses a condition, if one is written; `at` names the key for the message.
    fn cond(&self, text: Option<&str>, at: &str, errors: &mut Vec<String>) -> Option<Expr> {
        match script::parse_condition(text?, self.schema) {
            Ok(e) => Some(e),
            Err(e) => {
                errors.push(format!("{at}: {e}"));
                None
            }
        }
    }

    /// Parses the action list (or single action) under `key`.
    fn actions(&self, g: Get, key: &str, at: &str, errors: &mut Vec<String>) -> Vec<action::Action> {
        let list: Vec<String> = match g.node(key) {
            Some(n) => match (n.as_seq(), n.as_str()) {
                (Some(s), _) => s.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                (None, Some(one)) => vec![one.to_string()],
                _ => Vec::new(),
            },
            None => Vec::new(),
        };
        list.iter()
            .filter_map(|a| match action::parse_with(a, action::EVENT_ACTIONS, Some(&self.hooks)) {
                Ok(x) => Some(x),
                Err(e) => {
                    errors.push(format!("{at}.{key}: {e}"));
                    None
                }
            })
            .collect()
    }
}

/// A `…_time` value in hours.
fn hours_of(g: Get, k: &str) -> Option<f32> {
    g.qty(k, Unit::Time).map(|s| s / 3600.0)
}

/// The `events:` section.
fn events(rd: &Reader, errors: &mut Vec<String>) -> Vec<EventDef> {
    let arc_ids: Vec<String> = of(rd.defs, "arcs").map(|(id, _)| id.to_string()).collect();
    of(rd.defs, "events").map(|(id, g)| event(rd, id, g, &arc_ids, errors)).collect()
}

/// One event.
fn event(rd: &Reader, id: &str, g: Get, arc_ids: &[String], errors: &mut Vec<String>) -> EventDef {
    let at = format!("events.{id}");
    let check = match g.str("check").unwrap_or("daily") {
        "weekly" => Check::Weekly,
        "monthly" => Check::Monthly,
        "after_battle" => Check::AfterBattle,
        "on_research" => Check::OnResearch,
        "scheduled" => Check::Scheduled,
        "daily" => Check::Daily,
        other => {
            errors.push(format!(
                "{at}.check: '{other}' is not daily, weekly, monthly, after_battle, on_research or scheduled"
            ));
            Check::Daily
        }
    };
    let choices = g
        .node("choices")
        .and_then(|n| n.as_seq())
        .unwrap_or(&[])
        .iter()
        .map(|c| Choice {
            text: Get(c).str("text").unwrap_or("").to_string(),
            actions: rd.actions(Get(c), "do", &format!("{at}.choices"), errors),
        })
        .collect();
    let arc = g.str("arc").map(|a| {
        arc_ids.iter().position(|x| x == a).unwrap_or_else(|| {
            errors.push(format!("{at}.arc: unknown arc '{a}'"));
            usize::MAX
        })
    });
    EventDef {
        id: id.to_string(),
        when: rd.cond(g.str("when"), &format!("{at}.when"), errors),
        chance: g.qty("chance", Unit::Fraction).unwrap_or(1.0).clamp(0.0, 1.0),
        check,
        actions: rd.actions(g, "do", &at, errors),
        choices,
        once: g.bool("once").unwrap_or(true),
        cooldown: g.qty("cooldown", Unit::Time).map(|s| s / 3600.0).unwrap_or(0.0),
        arc: arc.filter(|a| *a != usize::MAX),
        delay: event_delay(g, &at, errors),
        latest: rd.cond(g.str("latest"), &format!("{at}.latest"), errors),
        replayable: g.bool("replayable"),
        retry: hours_of(g, "retry").map(|h| h.max(0.0)),
        every: hours_of(g, "every").map(|h| h.max(1.0)),
        after: super::offers::After::parse(g),
        settled: rd.actions(g, "settled", &at, errors),
    }
}

/// An event's `delay: [min, max]`, in hours.
fn event_delay(g: Get, at: &str, errors: &mut Vec<String>) -> Option<[f32; 2]> {
    match g.node("delay").and_then(|n| n.as_seq()) {
        Some([a, b]) => {
            let h = |n: &Node| n.as_str().and_then(|t| quantity(t, Unit::Time).ok()).map(|s| s / 3600.0);
            match (h(a), h(b)) {
                (Some(a), Some(b)) => Some([a.min(b), a.max(b)]),
                _ => {
                    errors.push(format!("{at}.delay: expected [min, max] times"));
                    None
                }
            }
        }
        Some(_) => {
            errors.push(format!("{at}.delay: expected [min, max] times"));
            None
        }
        None => None,
    }
}

/// The `arcs:` section; each step is an event.
fn arcs(rd: &Reader, events: &[EventDef], errors: &mut Vec<String>) -> Vec<ArcDef> {
    of(rd.defs, "arcs")
        .map(|(id, g)| ArcDef {
            id: id.to_string(),
            steps: g
                .list("steps")
                .iter()
                .filter_map(|s| {
                    let k = events.iter().position(|e| &e.id == s);
                    if k.is_none() {
                        errors.push(format!("arcs.{id}.steps: unknown event '{s}'"));
                    }
                    k
                })
                .collect(),
            gap: hours_of(g, "gap").unwrap_or(0.0).max(0.0),
            retry: hours_of(g, "retry"),
        })
        .collect()
}

/// One rival plan of `plans:`. `raids` are the strategy's raid ids.
fn plan(rd: &Reader, id: &str, g: Get, raids: &[String], errors: &mut Vec<String>) -> PlanDef {
    let at = format!("plans.{id}");
    let mut p = PlanDef {
        id: id.to_string(),
        owner: g.str("owner").unwrap_or("").to_string(),
        rebuild: g.bool("rebuild").unwrap_or(false),
        container: g.str("container").map(str::to_string),
        decoys: g.node("decoys").map(|n| {
            let d = Get(n);
            Decoys {
                after_piece: d.qty("after_piece", Unit::Fraction).unwrap_or(0.0).clamp(0.0, 1.0),
                idle: d.qty("idle", Unit::Fraction).unwrap_or(0.0).clamp(0.0, 1.0),
                give_up: d.num("give_up").unwrap_or(0.0).max(0.0) as u32,
                known: d
                    .list("known")
                    .iter()
                    .filter_map(|t| crate::content::schema::quantity(t, Unit::Fraction).ok())
                    .collect(),
            }
        }),
        order: g.node("order").map(Get).map(|o| PieceOrder {
            every: o.qty("every", Unit::Time).map_or(0.0, |s| s / 3600.0).max(0.0),
            price: o.num("price").unwrap_or(0.0).max(0.0),
        }),
        convoy: g.node("convoy").map(Get).map(|c| {
            let ships = c.num("ships").unwrap_or(1.0).max(1.0) as u32;
            Convoy {
                ships,
                decoy_ships: c.num("decoy_ships").map_or(ships, |n| n.max(1.0) as u32),
                escort: c.str("escort").unwrap_or("").to_string(),
                decoy_escorts: c.list("decoy_escorts"),
                extra: c.node("extra").map(Get).and_then(|e| {
                    let chance = e.qty("chance", Unit::Fraction).unwrap_or(1.0);
                    Some((e.str("class")?.to_string(), e.num("tech").unwrap_or(1.0) as u8, chance))
                }),
            }
        }),
        stages: g
            .node("stages")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .map(|s| Stage {
                name: Get(s).str("name").unwrap_or("").to_string(),
                count: Get(s).num("count").unwrap_or(1.0).max(1.0) as u32,
                ship_when: rd.cond(Get(s).str("ship_when"), &format!("{at}.stages.ship_when"), errors),
                topic: Get(s).str("topic").map(str::to_string),
                tech: Get(s).num("tech").unwrap_or(0.0).max(0.0) as u8,
                half_until: rd.cond(Get(s).str("half_until"), &format!("{at}.stages.half_until"), errors),
            })
            .collect(),
        start_when: rd.cond(g.str("start_when"), &format!("{at}.start_when"), errors),
        every: g.qty("every", Unit::Time).map(|s| s / 3600.0).unwrap_or(168.0).max(1.0),
        chance: g.qty("chance", Unit::Fraction).unwrap_or(1.0).clamp(0.0, 1.0),
        work: g.num("work").unwrap_or(0.0).max(0.0),
        raid: g.str("raid").and_then(|r| {
            let k = raids.iter().position(|x| x == r);
            if k.is_none() {
                errors.push(format!("{at}.raid: unknown raid '{r}'"));
            }
            k
        }),
        warnings: Vec::new(),
        complete: rd.actions(g, "complete", &at, errors),
    };
    let total = p.total() as f32;
    p.warnings = g
        .node("warnings")
        .and_then(|n| n.as_seq())
        .unwrap_or(&[])
        .iter()
        .map(|w| {
            let wg = Get(w);
            // (A hair under the exact share, so rounding cannot hold the warning back.)
            let by_left = wg.num("left").map(|n| ((total - n) / total - 1e-4).clamp(0.0, 1.0));
            let share = by_left.or_else(|| wg.qty("at", Unit::Fraction)).unwrap_or(0.5);
            (share, rd.actions(wg, "do", &format!("{at}.warnings"), errors))
        })
        .collect();
    p
}

/// The `relations:` section.
fn relations(n: &Node, errors: &mut Vec<String>) -> Relations {
    let g = Get(n);
    let pairs = |k: &str| -> Vec<(String, f32)> {
        g.map(k).iter().filter_map(|(a, v)| Some((a.clone(), v.as_str()?.trim().parse().ok()?))).collect()
    };
    let mut stances = pairs("stances");
    if stances.is_empty() {
        stances = vec![
            ("hostile".into(), -40.0),
            ("wary".into(), -10.0),
            ("neutral".into(), 20.0),
            ("friendly".into(), 60.0),
        ];
    }
    stances.sort_by(|a, b| a.1.total_cmp(&b.1));
    Relations {
        dynamic: g.bool("dynamic").unwrap_or(false),
        own: g.str("own").map(str::to_string),
        start: pairs("start"),
        drift: g.num("drift").unwrap_or(0.0),
        stances,
        ties: Ties::read(g, errors),
    }
}

/// `strategist.aggression:`: the rival's mood.
fn strategist(n: &Node) -> Strategist {
    let g = Get(n);
    let a = g.node("aggression").map(Get);
    let num = |k: &str, d: f32| a.and_then(|a| a.num(k)).unwrap_or(d);
    Strategist {
        start: num("start", 1.0),
        min: num("min", 0.5),
        max: num("max", 2.0),
        up: num("up", 0.1),
        down: num("down", 0.1),
        calm_after_wins: g.num("calm_after_wins").unwrap_or(2.0) as u32,
    }
}

/// The `endings:` section.
fn endings(rd: &Reader) -> Vec<Ending> {
    of(rd.defs, "endings")
        .map(|(id, g)| Ending {
            id: id.to_string(),
            text: g.str("text").unwrap_or("").to_string(),
            victory: g.bool("victory").unwrap_or(false),
            video: g.str("video").map(str::to_string),
            screen: g.str("screen").map(str::to_string),
        })
        .collect()
}

/// `(condition, ending index)` pairs.
type EndConditions = Vec<(Expr, usize)>;

/// `campaign_end:`: the victory and the defeat conditions.
fn campaign_end(
    rd: &Reader,
    node: Option<Node>,
    endings: &[Ending],
    errors: &mut Vec<String>,
) -> (EndConditions, EndConditions) {
    let mut victory = Vec::new();
    let mut defeat = Vec::new();
    if let Some(n) = node {
        for (key, out) in [("victory", &mut victory), ("defeat", &mut defeat)] {
            for c in Get(&n).node(key).and_then(|x| x.as_seq()).unwrap_or(&[]) {
                let c = Get(c);
                let at = format!("campaign_end.{key}");
                let ending = c.str("ending").unwrap_or("");
                match (rd.cond(c.str("when"), &at, errors), endings.iter().position(|e| e.id == ending)) {
                    (Some(w), Some(e)) => out.push((w, e)),
                    (_, None) => errors.push(format!("{at}: unknown ending '{ending}'")),
                    _ => {}
                }
            }
        }
    }
    (victory, defeat)
}

/// The `encyclopaedia:` section.
fn encyclopaedia(rd: &Reader, errors: &mut Vec<String>) -> Vec<Entry> {
    of(rd.defs, "encyclopaedia")
        .map(|(id, g)| Entry {
            id: id.to_string(),
            title: g.str("title").unwrap_or(id).to_string(),
            text: g.str("text").unwrap_or("").to_string(),
            unlock: match (g.str("unlock"), g.str("topic")) {
                (None, Some(t)) => {
                    rd.cond(Some(&format!("research({t})")), &format!("encyclopaedia.{id}.topic"), errors)
                }
                (u, _) => rd.cond(u, &format!("encyclopaedia.{id}.unlock"), errors),
            },
            until: rd.cond(g.str("until"), &format!("encyclopaedia.{id}.until"), errors),
            category: g.str("category").map(str::to_string),
            picture: g.str("picture").map(str::to_string),
            shows: g.str("shows").map(str::to_string),
            topic: g.str("topic").map(str::to_string),
            given: g.bool("given").unwrap_or(false),
            about: g.list("about"),
            met: g.list("met"),
            score: g.num("score").unwrap_or(0.0),
        })
        .collect()
}

/// `side_missions:`: how often one is offered and which events they are.
fn side_missions(n: &Node, events: &[EventDef], errors: &mut Vec<String>) -> SideMissions {
    let g = Get(n);
    let hours = |n: &Node| n.as_str().and_then(|t| quantity(t, Unit::Time).ok()).map(|s| s / 3600.0);
    let range = |key: &str, or: [f32; 2]| match g.node(key).and_then(|n| n.as_seq()) {
        Some([a, b]) => [hours(a).unwrap_or(or[0]), hours(b).unwrap_or(or[1])],
        _ => or,
    };
    let every = range("check_every", [144.0, 216.0]);
    let first = range("first_check", [every[0]; 2]);
    let list = g
        .node("list")
        .and_then(|n| n.as_seq())
        .unwrap_or(&[])
        .iter()
        .filter_map(|e| {
            let e = Get(e);
            let id = e.str("event").unwrap_or("");
            let Some(k) = events.iter().position(|x| x.id == id) else {
                errors.push(format!("side_missions.list: unknown event '{id}'"));
                return None;
            };
            let months = match e.nums("months").as_deref() {
                Some([a, b]) => [*a, *b],
                _ => [0.0, f32::MAX],
            };
            Some(SideMission { event: k, months, chance: e.qty("chance", Unit::Fraction).unwrap_or(1.0) })
        })
        .collect();
    SideMissions { every, first, list }
}

/// `intelligence:`: the tables `intel(<table>)` draws from.
fn intelligence(rd: &Reader, node: Option<Node>, errors: &mut Vec<String>) -> Vec<(String, Vec<IntelEntry>)> {
    let mut intelligence = Vec::new();
    if let Some(n) = node {
        for (table, list) in n.as_map().unwrap_or(&[]) {
            let mut entries = Vec::new();
            for (k, e) in list.as_seq().unwrap_or(&[]).iter().enumerate() {
                let at = format!("intelligence.{table}[{k}]");
                let g = Get(e);
                let actions = rd.actions(g, "do", &at, errors);
                for a in actions.iter().filter(|a| NOT_IN_INTEL.contains(&a.name)) {
                    errors.push(format!("{at}.do: {}(...) cannot be used in an intelligence table", a.name));
                }
                entries.push(IntelEntry {
                    when: g.str("when").and_then(|t| rd.cond(Some(t), &format!("{at}.when"), errors)),
                    weight: g.num("weight").unwrap_or(1.0).max(0.0),
                    once: g.bool("once").unwrap_or(false),
                    actions,
                });
            }
            intelligence.push((table.clone(), entries));
        }
    }
    intelligence
}

/// `strategist.economy:`: the aliens' treasury and tech level.
fn alien_economy(n: &Node, schema: &script::Schema, errors: &mut Vec<String>) -> Option<AlienEconomy> {
    let g = Get(n).node("economy").map(Get)?;
    Some(AlienEconomy {
        income_every: hours_of(g, "income_every").unwrap_or(600.0).max(1.0),
        income: match g.str("income").map(|t| script::parse(t, schema)) {
            Some(Ok((e, _))) => e,
            Some(Err(e)) => {
                errors.push(format!("strategist.economy.income: {e}"));
                script::parse("0", schema).expect("0 parses").0
            }
            None => script::parse("125000 * (difficulty + 1)", schema).expect("the default parses").0,
        },
        split_every: hours_of(g, "split_every").unwrap_or(150.0).max(1.0),
        ratios: match g.nums("ratios").as_deref() {
            Some([r, gd, d]) => [*r, *gd, *d],
            _ => [0.3, 0.4, 0.3],
        },
        spend_every: hours_of(g, "spend_every").unwrap_or(20.0).max(1.0),
        research_per_downlink: g.num("research_per_downlink").unwrap_or(20000.0),
        downlinks: g.num("downlinks").unwrap_or(0.0),
        tech_levels: g
            .node("tech_levels")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .filter_map(|r| {
                match r
                    .as_seq()?
                    .iter()
                    .filter_map(|v| v.as_str()?.trim().parse().ok())
                    .collect::<Vec<f32>>()
                    .as_slice()
                {
                    [a, b] => Some([*a, *b]),
                    _ => None,
                }
            })
            .collect(),
    })
}

/// The schema of the story sections.
pub fn sections() -> Vec<super::schema::Field> {
    let dict = |t: Ty| Ty::Dict(Box::new(t));
    let actions = || Ty::List(Box::new(Ty::Text));
    vec![
        f(
            "events",
            dict(Ty::Def(vec![
                f("arc", Ty::Name, "the arc it is a step of"),
                f("when", Ty::Condition, "when it may fire"),
                f(
                    "check",
                    Ty::Enum(&["daily", "weekly", "monthly", "after_battle", "on_research", "scheduled"]),
                    "how often it is checked",
                ),
                f("chance", Ty::Qty(Unit::Fraction), "chance per check once when holds"),
                f("do", actions(), "actions"),
                f(
                    "choices",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("text", Ty::Text, "button text"),
                        f("do", actions(), "actions"),
                    ]))),
                    "a choice for the player",
                ),
                f("once", Ty::Bool, "fires only once (default true)"),
                f("cooldown", Ty::Qty(Unit::Time), "repeating events: time between firings"),
                f(
                    "delay",
                    Ty::List(Box::new(Ty::Qty(Unit::Time))),
                    "[min, max]: once it would fire, it fires this much later",
                ),
                f("replayable", Ty::Bool, "yes: its mission is offered again until it is won, and the arc's next step waits for it; no: never again (default: once more after the arc's retry)"),
                f("retry", Ty::Qty(Unit::Time), "a step of an arc: its mission comes round again after this, instead of the arc's retry"),
                f("every", Ty::Qty(Unit::Time), "checked this often instead of check:; what it brings then waits until tempo: leaves some peace, a craft is ready and nothing else is offered"),
                f("after", super::offers::After::schema(), "whether it comes again once its mission was flown or declined, instead of once: and cooldown:"),
                f("settled", actions(), "actions once its mission has been flown or declined, whatever the result"),
                f("latest", Ty::Condition, "checked daily: once it holds the event fires for certain, whatever `check`, `when` and `chance` say"),
            ])),
            "story events",
        ),
        f(
            "arcs",
            dict(Ty::Def(vec![
                f("steps", Ty::List(Box::new(Ty::Name)), "events in order"),
                f("gap", Ty::Qty(Unit::Time), "least time between a step and the next (0)"),
                f(
                    "retry",
                    Ty::Qty(Unit::Time),
                    "offer a step's lost or declined mission once more after this (default: never)",
                ),
            ])),
            "story arcs",
        ),
        f(
            "plans",
            dict(Ty::Def(vec![
                f("owner", Ty::Name, "the faction"),
                f(
                    "stages",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("name", Ty::Text, "stage name"),
                        f("count", Ty::Num, "components"),
                        f("topic", Ty::Name, "with `container`: the topic (hidden until then) a captured piece of the stage opens"),
                        f("ship_when", Ty::Condition, "finished pieces wait for this before they are shipped (`rebuild`)"),
                        f("half_until", Ty::Condition, "until this holds only half of the stage's pieces count on arrival"),
                        f("tech", Ty::Num, "with `order`: no piece is ordered before the rival has this tech level"),
                    ]))),
                    "stages",
                ),
                f("start_when", Ty::Condition, "when work begins"),
                f("every", Ty::Qty(Unit::Time), "time between shipment rolls"),
                f(
                    "work",
                    Ty::Num,
                    "with alien_bases: technician-hours of work per piece, shipped when done (0: the rolls)",
                ),
                f("container", Ty::Name, "the ship class that carries the pieces; capturing one opens its stage's `topic`"),
                f(
                    "decoys",
                    Ty::Struct(vec![
                        f("after_piece", Ty::Qty(Unit::Fraction), "chance of a decoy after each real shipment"),
                        f("idle", Ty::Qty(Unit::Fraction), "chance at each work update while no convoy is out"),
                        f("give_up", Ty::Num, "after more decoys than this for a stage its topic opens by itself (0: never)"),
                        f("known", Ty::List(Box::new(Ty::Qty(Unit::Fraction))), "decoys go on when the player lacks no piece: chance by stage, tried from the last, else the first (none: they stop)"),
                    ]),
                    "with `rebuild`: convoys carrying a piece the player lacks, which add nothing to the plan",
                ),
                f(
                    "order",
                    Ty::Struct(vec![
                        f("every", Ty::Qty(Unit::Time), "least time between two orders (0)"),
                        f("price", Ty::Num, "a piece's price, out of the plan's share of the rival's treasury (strategist.economy.ratios) (0)"),
                    ]),
                    "with `work` and `rebuild`: each piece is ordered and paid for before the work on it begins",
                ),
                f(
                    "convoy",
                    Ty::Struct(vec![
                        f("ships", Ty::Num, "ships in all, with the one of `container` (1)"),
                        f("escort", Ty::Name, "the class of the others"),
                        f("decoy_ships", Ty::Num, "the same for a decoy (as `ships`)"),
                        f("decoy_escorts", Ty::List(Box::new(Ty::Name)), "the others' class with a decoy, by stage (as `escort`)"),
                        f(
                            "extra",
                            Ty::Struct(vec![
                                f("class", Ty::Name, "its class"),
                                f("tech", Ty::Num, "from this tech level of the rival (1)"),
                                f("chance", Ty::Qty(Unit::Fraction), "its chance (100 %)"),
                            ]),
                            "one more ship that may go with a decoy",
                        ),
                    ]),
                    "with `work`: shipments leave one of the rival's outposts with just these ships",
                ),
                f("rebuild", Ty::Bool, "with `work`: one piece is under way at a time, and a lost one is made again (off)"),
                f("chance", Ty::Qty(Unit::Fraction), "chance per roll"),
                f("raid", Ty::Name, "the raid a shipment flies as"),
                f(
                    "warnings",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("at", Ty::Qty(Unit::Fraction), "progress"),
                        f("left", Ty::Num, "or: the pieces still to come"),
                        f("do", actions(), "actions"),
                    ]))),
                    "warnings",
                ),
                f("complete", actions(), "actions when complete"),
            ])),
            "rival plans",
        ),
        f(
            "endings",
            dict(Ty::Def(vec![
                f("text", Ty::Text, "ending text"),
                f("victory", Ty::Bool, "a victory"),
                f("video", Ty::Asset, "a video played at the end (credits)"),
                f("screen", Ty::Name, "the screen that shows the ending (screens.<id>), after its video"),
            ])),
            "endings",
        ),
        f(
            "encyclopaedia",
            dict(Ty::Def(vec![
                f("title", Ty::Text, "title"),
                f("text", Ty::Text, "text"),
                f("unlock", Ty::Condition, "shown once this holds (default: once its topic is known)"),
                f("until", Ty::Condition, "taken out again once this holds (never)"),
                f("category", Ty::Text, "the heading it is listed under (text or @key)"),
                f("picture", Ty::Asset, "a picture shown with it"),
                f("shows", Ty::Name, "the ship or object class, or the model set, a screen's 3D view shows for it"),
                f("topic", Ty::Name, "the research topic it is about (also gives the research screen its picture)"),
                f("given", Ty::Bool, "listed only once a page(id) action has handed it out (no)"),
                f("met", Ty::List(Box::new(Ty::Name)), "ship, station or module classes: listed once the player has met one in a battle"),
                f("score", Ty::Num, "what the first such meeting scores (0)"),
                f(
                    "about",
                    Ty::List(Box::new(Ty::Text)),
                    "items.x, hulls.x, modules.x: a right click on one opens this entry",
                ),
            ])),
            "encyclopaedia entries",
        ),
        f(
            "relations",
            Ty::Struct({
                let mut all = vec![
                    f("dynamic", Ty::Bool, "standings change with what happens"),
                    f("own", Ty::Name, "the player's own faction, which has no standing"),
                    f("start", Ty::Dict(Box::new(Ty::Num)), "faction: starting standing (-100..100)"),
                    f("drift", Ty::Num, "monthly drift towards 0"),
                    f("stances", Ty::Dict(Box::new(Ty::Num)), "stance: upper bound"),
                ];
                all.extend(super::relations::fields());
                all
            }),
            "relations with the other factions",
        ),
        f(
            "strategist",
            Ty::Struct(vec![
                f(
                    "aggression",
                    Ty::Struct(vec![
                        f("start", Ty::Num, "starting aggression (raid chance multiplier)"),
                        f("min", Ty::Num, "lowest"),
                        f("max", Ty::Num, "highest"),
                        f("up", Ty::Num, "monthly rise while the player is passive"),
                        f("down", Ty::Num, "monthly fall while the player is winning"),
                    ]),
                    "aggression",
                ),
                f("calm_after_wins", Ty::Num, "battles won in a month that count as winning"),
                f(
                    "economy",
                    Ty::Struct(vec![
                        f("income_every", Ty::Qty(Unit::Time), "time between incomes (25 days)"),
                        f("income", Ty::Text, "the income, an expression (125000 * (difficulty + 1))"),
                        f("split_every", Ty::Qty(Unit::Time), "time between treasury splits (6.25 days)"),
                        f("ratios", Ty::Numbers(3), "research, goods, Doomsday shares of a split"),
                        f("spend_every", Ty::Qty(Unit::Time), "time between research spending (20 hours)"),
                        f("research_per_downlink", Ty::Num, "weekly research money per alien downlink"),
                        f("downlinks", Ty::Num, "the aliens' downlinks (0: spending halves)"),
                        f(
                            "tech_levels",
                            Ty::List(Box::new(Ty::Numbers(2))),
                            "research money for tech 2 and 3, per difficulty level",
                        ),
                    ]),
                    "the aliens' treasury and tech level",
                ),
            ]),
            "the rival's mood",
        ),
        f(
            "side_missions",
            Ty::Struct(vec![
                f("check_every", Ty::List(Box::new(Ty::Qty(Unit::Time))), "[min, max] time between checks"),
                f("first_check", Ty::List(Box::new(Ty::Qty(Unit::Time))), "[min, max] time to the first check (the least of `check_every`)"),
                f(
                    "list",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("event", Ty::Name, "a scheduled event"),
                        f("months", Ty::Numbers(2), "[first, last] whole months since the start"),
                        f("chance", Ty::Qty(Unit::Fraction), "chance when it qualifies"),
                    ]))),
                    "in order: the first that qualifies fires",
                ),
            ]),
            "the side-mission scheduler",
        ),
        f(
            "intelligence",
            dict(Ty::List(Box::new(Ty::Struct(vec![
                f("when", Ty::Condition, "when it is of use"),
                f("weight", Ty::Num, "how likely against the others of use (1)"),
                f("once", Ty::Bool, "at most once a campaign (no)"),
                f(
                    "do",
                    actions(),
                    "what it reveals: advance(topic, share), discover, reveal(system), track(raid), ...",
                ),
            ])))),
            "tables of secrets that intel(<table>) draws from",
        ),
        f(
            "campaign_end",
            Ty::Struct(vec![
                f(
                    "victory",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("when", Ty::Condition, "condition"),
                        f("ending", Ty::Name, "ending"),
                    ]))),
                    "victories",
                ),
                f(
                    "defeat",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("when", Ty::Condition, "condition"),
                        f("ending", Ty::Name, "ending"),
                    ]))),
                    "defeats",
                ),
            ]),
            "how the campaign ends",
        ),
    ]
}
