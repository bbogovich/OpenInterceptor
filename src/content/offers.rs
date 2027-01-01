//! # `offer:` — how the campaign offers a mission
//!
//! A campaign knows raids, events, side missions and arcs, each written in a file and a manner of
//! its own. Somebody who has just drawn a battle wants none of that: they want to say "the enemy
//! flies this now and then from the second month on". That is what a mission's own `offer:` block
//! is for:
//!
//! ```yaml
//! missions:
//!   my_battle:
//!     offer:
//!       by: contact                       # contact, place, message or chapter
//!       chance: 35%
//!       months: [2, 99]
//!       ready: {research: [heat_rays], craft: 2}
//!       after: {lost: again, won: never, rest: 3d}
//!       approach: {faction: dominion, to: base, jumps: 3}
//! ```
//!
//! ## Written out, not run
//!
//! The campaign has no code for `offer:`. While the rules load, [`expand`] writes each block out
//! as the definition a modder could have written by hand, named `offer_<mission>`:
//!
//! | `by:` | becomes |
//! |---|---|
//! | `contact` | a raid |
//! | `place` | a raid that `stays:` at a star |
//! | `message` | an event with a clock of its own (`every:`) |
//! | `chapter` | an event, and a step of an arc |
//!
//! These join the other definitions before the strategy layer is built from them, so the map, the
//! alerts, saved games and the content check treat them like any other. (Computer people call this
//! *desugaring*: a short form is rewritten into the long one, and only the long one has to work.)
//! What the long form could not say was added to it: `raids.<id>.jumps` and `after`,
//! `events.<id>.every`, `after` and `retry`, and the campaign query `fighters_owned`.
//!
//! ## Three steps
//!
//! 1. [`expand`] checks the blocks and writes them out. A block with a fault is left out and the
//!    fault is reported: a campaign never fails to load over one.
//! 2. [`settle`], once the strategy layer is built, puts the messages of the builder under the key
//!    the modder wrote (`missions.x.offer.requires`, not `raids.offer_x.requires`).
//! 3. [`shut_hopeless`], once all rules are there, takes those out of play whose `ready:` can
//!    never be met; the content check says why.

use super::mission::MissionDef;
use super::rules::{Faction, Ruleset, ShipClass};
use super::schema::{f, is_id, suggest, Field, Get, Ty, Unit};
use super::strategy::StrategyDef;
use crate::formats::yaml::{Node, Value};
use crate::script::Expr;

/// The hours between two rolls where a block has no `every:`, and the chance of each without
/// `chance:`.
pub const EVERY: f32 = 9.0 * 24.0;
pub const CHANCE: f32 = 0.35;
/// Map units an hour a contact flies when `approach.speed` is not given.
pub const SPEED: f32 = 600.0;
/// The hours before a mission is offered again where `after:` has no `rest:`.
pub const REST: f32 = 3.0 * 24.0;

/// The id of the raid or event that the `offer:` of mission `mission` becomes.
pub fn made_id(mission: &str) -> String {
    format!("offer_{mission}")
}

/// `offer.by`: how the player comes to the mission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// An enemy flight on the map.
    Contact,
    /// Something that lies at a star for a while.
    Place,
    /// A message with an offer.
    Message,
    /// A step of a story.
    Chapter,
}

impl By {
    /// The words of `by:`.
    pub const WORDS: [&'static str; 4] = ["contact", "place", "message", "chapter"];

    /// The word for it.
    pub fn word(self) -> &'static str {
        Self::WORDS[self as usize]
    }

    /// Reads the word.
    fn parse(word: &str) -> Option<By> {
        [By::Contact, By::Place, By::Message, By::Chapter].into_iter().find(|b| b.word() == word)
    }
}

/// `after:` — what becomes of an offer once it was made (also a key of raids and events).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct After {
    /// It may come again when it was lost, declined or missed.
    pub lost: bool,
    /// It may come again when it was won.
    pub won: bool,
    /// Hours before it may.
    pub rest: f32,
}

impl Default for After {
    fn default() -> After {
        After { lost: true, won: false, rest: REST }
    }
}

impl After {
    /// Reads the key `after` of `g`, if it is there.
    pub fn parse(g: Get) -> Option<After> {
        let a = Get(g.node("after")?);
        let d = After::default();
        let again = |key: &str, or: bool| a.str(key).map_or(or, |w| w == "again");
        Some(After {
            lost: again("lost", d.lost),
            won: again("won", d.won),
            rest: a.qty("rest", Unit::Time).map_or(d.rest, |s| s / 3600.0).max(0.0),
        })
    }

    /// Its keys.
    pub fn schema() -> Ty {
        let word = || Ty::Enum(&["again", "never"]);
        Ty::Struct(vec![
            f("lost", word(), "once lost, declined or missed: does it come again? (again)"),
            f("won", word(), "once won: does it come again? (never)"),
            f("rest", Ty::Qty(Unit::Time), "at least this long before it comes again (3d)"),
        ])
    }

    /// Whether nothing can bring it back.
    pub fn once(&self) -> bool {
        !self.lost && !self.won
    }
}

/// `ready:` — the least the player must have.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ready {
    /// Topics that must be known.
    pub research: Vec<String>,
    /// Fighters owned (transports do not count).
    pub craft: u32,
    pub pilots: u32,
    /// Items of which there must be one, in a store or fitted.
    pub items: Vec<String>,
    /// The enemy's level of technology (0: any).
    pub tech: u8,
}

impl Ready {
    fn parse(g: Get) -> Ready {
        let whole = |key: &str| g.num(key).unwrap_or(0.0).max(0.0) as u32;
        Ready {
            research: g.list("research"),
            craft: whole("craft"),
            pilots: whole("pilots"),
            items: g.list("items"),
            tech: whole("tech").min(255) as u8,
        }
    }

    /// The same as campaign conditions, all of which must hold.
    fn conditions(&self) -> Vec<String> {
        let mut out: Vec<String> = self.research.iter().map(|t| format!("research({t})")).collect();
        for (name, n) in [("fighters_owned", self.craft), ("pilots", self.pilots), ("alien_tech", self.tech as u32)] {
            if n > 0 {
                out.push(format!("{name} >= {n}"));
            }
        }
        out.extend(self.items.iter().map(|i| format!("has({i}) + fitted({i}) >= 1")));
        out
    }
}

/// `approach:` — where an enemy comes from and goes to, or where a thing lies.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Approach {
    pub faction: String,
    /// A star or a faction.
    pub from: Option<String>,
    /// So many lanes from the target.
    pub jumps: Option<u32>,
    /// `base`, `system`, a star or a kind of facility.
    pub to: String,
    /// Map units an hour.
    pub speed: f32,
}

/// A mission's `offer:`, for the content check, the editor and the campaign.
#[derive(Debug, Clone, PartialEq)]
pub struct OfferDef {
    pub mission: String,
    /// The id of the raid or event it became ([`made_id`]).
    pub id: String,
    pub by: By,
    pub every: f32,
    pub chance: f32,
    /// The first and the last 30-day month in which it may come.
    pub months: Option<[u32; 2]>,
    pub ready: Ready,
    pub after: After,
    /// `by: contact` and `place`.
    pub approach: Option<Approach>,
    /// Why the campaign leaves it out: the key inside `offer:` and the reason.
    pub out: Option<(String, String)>,
}

// --- The keys ----------------------------------------------------------------------------

/// The schema of `offer:`.
pub fn schema() -> Ty {
    let names = || Ty::List(Box::new(Ty::Name));
    Ty::Struct(vec![
        f(
            "by",
            Ty::Enum(&By::WORDS),
            "how the player comes to it: contact (an enemy flight on the map), place (it lies at a star for a while), message (an offer on the screen), chapter (a step of a story)",
        ),
        f("every", Ty::Qty(Unit::Time), "contact, place, message: time between rolls (9d); not used by contact and place where the campaign has a tempo:"),
        f("chance", Ty::Qty(Unit::Fraction), "contact, place, message: the chance of each roll (35%); where the campaign has a tempo: the weight beside its other raids"),
        f("months", Ty::Numbers(2), "[first, last]: whole 30-day months since the campaign began in which it may come (always)"),
        f("requires", Ty::Condition, "any campaign condition that must hold as well"),
        f(
            "ready",
            Ty::Struct(vec![
                f("research", names(), "topics that must be finished"),
                f("craft", Ty::Num, "fighters the player must own; transports do not count"),
                f("pilots", Ty::Num, "pilots the player must have"),
                f("items", names(), "items the player must have, in a store or fitted"),
                f("tech", Ty::Num, "the enemy's level of technology, 1 to 3, where the campaign has one"),
            ]),
            "the least the player must have; until then it is not offered",
        ),
        f("after", After::schema(), "what becomes of it once it was offered"),
        f("card", Ty::Text, "chapter, message: \"Title | text\", the card shown with it; without a |, a message (chapter: the mission's name)"),
        f("arc", Ty::Name, "chapter: the arc it joins (the campaign's only one)"),
        f("behind", Ty::Name, "chapter: the step it follows, an event or another mission with an offer (the last)"),
        f("waits", Ty::Bool, "message: it waits at the base until it is flown, instead of now or not at all (no)"),
        f(
            "approach",
            Ty::Struct(vec![
                f("faction", Ty::Name, "who flies it or lies there (the first group that is the player's enemy)"),
                f("name", Ty::Text, "what the map calls it (the mission's name)"),
                f("sighted", Ty::Text, "what the alert says when it is found (words.alert_text)"),
                f("from", Ty::Name, "contact: a star, or a faction or company for one of its places (from far away)"),
                f("jumps", Ty::Num, "contact: it sets out this many lanes from its target, or from the farthest star there is; not with from"),
                f("to", Ty::Name, "base (contact), system, a star's id, or a kind of place such as a facility type (contact: base, place: system)"),
                f("speed", Ty::Num, "contact: map units an hour (600)"),
                f("known", Ty::Bool, "the player knows of it from the start (no)"),
                f("en_route", Ty::Name, "contact: the mission flown when it is met on its way (this one)"),
                f("strikes", Ty::Bool, "contact: it attacks what it reaches unopposed (yes)"),
                f("stays", Ty::Qty(Unit::Time), "place: how long it is there"),
            ]),
            "contact, place: where it comes from and goes to",
        ),
    ])
}

/// The keys of `offer:` that belong to some kinds only.
const KEYS: [(&str, &[By]); 7] = [
    ("every", &[By::Contact, By::Place, By::Message]),
    ("chance", &[By::Contact, By::Place, By::Message]),
    ("card", &[By::Message, By::Chapter]),
    ("arc", &[By::Chapter]),
    ("behind", &[By::Chapter]),
    ("waits", &[By::Message]),
    ("approach", &[By::Contact, By::Place]),
];

/// The keys of `approach:` that belong to one kind only.
const WAYS: [(&str, By); 6] = [
    ("from", By::Contact),
    ("jumps", By::Contact),
    ("speed", By::Contact),
    ("en_route", By::Contact),
    ("strikes", By::Contact),
    ("stays", By::Place),
];

// --- Writing them out --------------------------------------------------------------------

/// What a block may name.
pub struct World<'a> {
    /// The campaign's definitions, `(section, id, node)`.
    pub defs: &'a [(&'a str, &'a str, &'a Node)],
    /// The map the campaign starts on (`start.map`).
    pub map: Option<&'a str>,
    pub missions: &'a [MissionDef],
    pub ships: &'a [ShipClass],
    pub factions: &'a [Faction],
}

impl<'a> World<'a> {
    /// The ids of a section.
    fn ids(&self, section: &'a str) -> impl Iterator<Item = &'a str> + '_ {
        self.defs.iter().filter(move |(s, _, _)| *s == section).map(|(_, id, _)| *id)
    }

    /// One definition.
    fn get(&self, section: &str, id: &str) -> Option<&'a Node> {
        self.defs.iter().find(|(s, i, _)| *s == section && *i == id).map(|(_, _, n)| *n)
    }

    /// The campaign's map.
    fn map(&self) -> Option<Get<'a>> {
        self.get("maps", self.map?).map(Get)
    }

    /// The stars of the campaign's map; empty when it is generated anew for every game.
    fn stars(&self) -> Vec<&'a str> {
        self.map().map(|m| m.map("systems").iter().map(|(id, _)| id.as_str()).collect()).unwrap_or_default()
    }

    /// Whether ships keep to lanes there.
    fn lanes(&self) -> bool {
        self.map().is_some_and(|m| m.str("travel") == Some("lanes") && m.node("lanes").is_some())
    }

    /// Whom mission `m` is against: the faction of the first group that is hostile to the player.
    fn enemy(&self, m: &MissionDef) -> Option<&'a str> {
        let class = |id: &str| self.ships.iter().find(|s| s.id.eq_ignore_ascii_case(id));
        let faction = |id: &str| self.factions.iter().find(|x| x.id.eq_ignore_ascii_case(id));
        let own = match &m.player_class {
            Some(c) => class(c),
            None => self.ships.iter().find(|s| s.playable),
        };
        let own = &self.factions.get(own?.faction.0 as usize)?;
        let of = |r: &super::mission::RoleDef| match &r.faction {
            Some(f) => faction(f),
            None => self.factions.get(class(r.classes.first()?)?.faction.0 as usize),
        };
        let lists = |a: &Faction, b: &Faction| a.hostile.iter().any(|h| h.eq_ignore_ascii_case(&b.id));
        let hates =
            |x: &&Faction| lists(x, own) || lists(own, x) || m.hostile.iter().any(|(a, b)| *a == x.id || *b == x.id);
        let truce = |x: &&Faction| m.says_hostile(&own.id, &x.id) == Some(false);
        m.roles.iter().filter_map(of).filter(|x| x.id != own.id).find(|x| hates(x) && !truce(x)).map(|x| x.id.as_str())
    }
}

/// What [`expand`] made of all blocks.
#[derive(Debug, Default)]
pub struct Made {
    /// New definitions, to stand after all others: `(section, id, node)`.
    pub defs: Vec<(&'static str, String, Node)>,
    /// Arcs with more steps than they had: `(id, node)`, each in place of the old one.
    pub arcs: Vec<(String, Node)>,
    pub offers: Vec<OfferDef>,
}

/// A chapter that is still to be put into its arc.
struct Chapter {
    mission: String,
    id: String,
    arc: String,
    behind: Option<String>,
    node: Node,
    def: OfferDef,
}

/// A mapping from the pairs that have a value.
fn mapping(line: u32, pairs: Vec<(&str, Option<Node>)>) -> Node {
    let list = pairs.into_iter().filter_map(|(k, v)| Some((k.to_string(), v?))).collect();
    Node { value: Value::Map(list), line }
}

/// `(did you mean 'x'?)`, if there is something like it.
fn like<'a>(word: &str, known: impl Iterator<Item = &'a str>) -> String {
    suggest(word, known).map_or(String::new(), |s| format!(" (did you mean '{s}'?)"))
}

/// Writes the `offer:` of every mission out as a raid, or as an event and a step of its arc.
///
/// `nodes` are the resolved missions as `(id, node)`, earlier packs first. That order is also the
/// order in which chapters of several mods that follow the same step stand in the arc.
pub fn expand(nodes: &[(&str, &Node)], world: &World, errors: &mut Vec<String>) -> Made {
    let mut made = Made::default();
    let mut chapters = Vec::new();
    for (id, node) in nodes {
        let Some(offer) = node.get("offer").filter(|n| !n.is_null()) else { continue };
        // (A mission that could not be read has been reported already.)
        let Some(m) = world.missions.iter().find(|m| m.id == *id) else { continue };
        let mut one = Block { world, m, g: Get(offer), name: Get(node).str("name").unwrap_or(id), wrong: Vec::new() };
        let done = one.read(&mut made, &mut chapters);
        errors.extend(one.wrong.iter().map(|(key, e)| {
            let dot = if key.is_empty() { "" } else { "." };
            format!("missions.{id}.offer{dot}{key}: {e}")
        }));
        debug_assert!(done.is_some() || !one.wrong.is_empty(), "left out without a word");
    }
    join_arcs(world, chapters, &mut made, errors);
    made
}

/// One `offer:` block while it is read.
struct Block<'a> {
    world: &'a World<'a>,
    m: &'a MissionDef,
    g: Get<'a>,
    /// The mission's name as it is written (perhaps a `@key`).
    name: &'a str,
    /// What is wrong with it: the key inside `offer:`, and the message.
    wrong: Vec<(String, String)>,
}

impl Block<'_> {
    fn wrong(&mut self, key: &str, message: impl Into<String>) {
        self.wrong.push((key.to_string(), message.into()));
    }

    /// Reports `word` if it is none of `known`.
    fn known(&mut self, key: &str, what: &str, word: &str, known: &[&str]) {
        if !known.contains(&word) {
            self.wrong(key, format!("unknown {what} '{word}'{}", like(word, known.iter().copied())));
        }
    }

    /// Reads the whole block into `made` or `chapters`. `None` if it has a fault.
    fn read(&mut self, made: &mut Made, chapters: &mut Vec<Chapter>) -> Option<()> {
        let by = self.by()?;
        self.fitting(by);
        let every = self.g.qty("every", Unit::Time).map_or(EVERY, |s| s / 3600.0).max(1.0);
        let chance = self.g.qty("chance", Unit::Fraction).unwrap_or(CHANCE).clamp(0.0, 1.0);
        let months = self.months();
        let ready = self.ready();
        let after = After::parse(self.g).unwrap_or_default();
        let id = made_id(&self.m.id);
        let sections: [&str; 2] = ["raids", "events"];
        if sections.iter().any(|s| self.world.get(s, &id).is_some()) {
            self.wrong(
                "",
                format!("the campaign has a raid or an event '{id}' already: give one of them another name"),
            );
        }
        let approach = match by {
            By::Contact | By::Place => Some(self.approach(by)),
            _ => None,
        };
        let conditions = self.conditions(months, &ready);
        let def = OfferDef {
            mission: self.m.id.clone(),
            id: id.clone(),
            by,
            every,
            chance,
            months,
            ready,
            after,
            approach,
            out: None,
        };
        match by {
            By::Contact | By::Place => {
                let node = self.raid(&def, conditions);
                self.wrong.is_empty().then(|| {
                    made.defs.push(("raids", id, node));
                    made.offers.push(def);
                })
            }
            By::Message => {
                let node = self.message(&def, conditions);
                self.wrong.is_empty().then(|| {
                    made.defs.push(("events", id, node));
                    made.offers.push(def);
                })
            }
            By::Chapter => {
                let arc = self.arc();
                let node = self.chapter(&def, conditions, &arc);
                self.wrong.is_empty().then(|| {
                    let behind = self.g.str("behind").map(str::to_string);
                    chapters.push(Chapter { mission: self.m.id.clone(), id, arc, behind, node, def });
                })
            }
        }
    }

    /// `by:`.
    fn by(&mut self) -> Option<By> {
        let word = self.g.str("by").unwrap_or("");
        let by = By::parse(word);
        if by.is_none() {
            // The first two are in the design of the editor, and may be tried from there.
            let message = match word {
                "" => format!("say how the player comes to it: {}", By::WORDS.join(", ")),
                "attack" => "an attack on a base is not offered this way: write by: contact with approach: {to: base}, or name the mission in the campaign's own rules (raids.<id>.siege)".to_string(),
                "intelligence" => "a mission that a finding leads to is not offered this way: let the finding set a flag, and write by: message with requires: flag(<the flag>)".to_string(),
                _ => format!("'{word}' is not one of {}{}", By::WORDS.join(", "), like(word, By::WORDS.into_iter())),
            };
            self.wrong("by", message);
        }
        by
    }

    /// Reports keys that mean nothing for this `by:`. A key that would silently do nothing is
    /// worse than an error.
    fn fitting(&mut self, by: By) {
        for (key, fits) in KEYS {
            if self.g.node(key).is_some() && !fits.contains(&by) {
                let list: Vec<&str> = fits.iter().map(|b| b.word()).collect();
                self.wrong(key, format!("does not go with by: {}; it is for by: {}", by.word(), list.join(", ")));
            }
        }
        if self.g.node("approach").is_some() && matches!(by, By::Contact | By::Place) {
            let a = self.g.node("approach").map(Get);
            for (key, fits) in WAYS {
                if a.is_some_and(|a| a.node(key).is_some()) && fits != by {
                    let message = format!("does not go with by: {}; it is for by: {}", by.word(), fits.word());
                    self.wrong(&format!("approach.{key}"), message);
                }
            }
        }
        if by == By::Chapter && self.g.node("after").and_then(|n| Get(n).str("won")) == Some("again") {
            self.wrong("after.won", "a chapter that was won does not come again: the story goes on");
        }
    }

    /// `months: [first, last]`.
    fn months(&mut self) -> Option<[u32; 2]> {
        self.g.node("months")?;
        match self.g.nums("months").as_deref() {
            Some([a, b]) if *a >= 0.0 && b >= a => Some([*a as u32, *b as u32]),
            _ => {
                self.wrong(
                    "months",
                    "expected [first, last]: two whole months, the first is 0, the last not before it",
                );
                None
            }
        }
    }

    /// `ready:`, with its names checked.
    fn ready(&mut self) -> Ready {
        let Some(node) = self.g.node("ready") else { return Ready::default() };
        let ready = Ready::parse(Get(node));
        let (topics, items): (Vec<&str>, Vec<&str>) =
            (self.world.ids("research").collect(), self.world.ids("items").collect());
        for t in &ready.research {
            self.known("ready.research", "topic", t, &topics);
        }
        for i in &ready.items {
            self.known("ready.items", "item", i, &items);
        }
        ready
    }

    /// Everything that must hold, as one campaign condition.
    fn conditions(&self, months: Option<[u32; 2]>, ready: &Ready) -> Option<String> {
        let mut all = Vec::new();
        if let Some([a, b]) = months {
            if a > 0 {
                all.push(format!("day >= {}", a * 30));
            }
            all.push(format!("day < {}", (b + 1) * 30));
        }
        all.extend(ready.conditions());
        // (In brackets: it may be `a or b`.)
        all.extend(self.g.str("requires").map(|r| format!("({r})")));
        (!all.is_empty()).then(|| all.join(" and "))
    }

    /// `approach:`.
    fn approach(&mut self, by: By) -> Approach {
        let empty = Node::null(0);
        let a = Get(self.g.node("approach").unwrap_or(&empty));
        let factions: Vec<&str> = self.world.factions.iter().map(|x| x.id.as_str()).collect();
        let stars = self.world.stars();
        let faction = match a.str("faction") {
            Some(name) => {
                self.known("approach.faction", "faction", name, &factions);
                name.to_string()
            }
            None => self.world.enemy(self.m).map(str::to_string).unwrap_or_else(|| {
                self.wrong("approach.faction", "say who it is: no group of the mission is an enemy of the player");
                String::new()
            }),
        };
        let from = a.str("from").map(str::to_string);
        let jumps = a.num("jumps").map(|n| n.max(0.0) as u32);
        // (A company has places too, though it may be no side in any battle.)
        let sides: Vec<&str> = factions.iter().copied().chain(self.world.ids("corporations")).collect();
        if let Some(name) = &from {
            let known: Vec<&str> = stars.iter().chain(&sides).copied().collect();
            if stars.is_empty() && !sides.contains(&name.as_str()) {
                let message = format!("unknown faction '{name}': the stars of this map are drawn anew for every game, so none can be named");
                self.wrong("approach.from", message);
            } else {
                self.known("approach.from", "star or faction", name, &known);
            }
        }
        if jumps == Some(0) {
            self.wrong("approach.jumps", "expected 1 or more lanes");
        }
        if from.is_some() && jumps.is_some() {
            self.wrong("approach.jumps", "say either from: or jumps:, not both");
        }
        if jumps.is_some() && !self.world.lanes() {
            self.wrong("approach.jumps", "the campaign's map has no lanes to count");
        }
        let to = a.str("to").unwrap_or(if by == By::Contact { "base" } else { "system" }).to_string();
        match to.as_str() {
            "system" => {}
            "base" if by == By::Contact => {}
            "base" => self.wrong(
                "approach.to",
                "a place does not lie at the player's base: write system, a star or a kind of place",
            ),
            other => {
                let mut known: Vec<&str> = stars;
                known.extend(self.world.ids("facility_types"));
                known.extend(["base", "system"]);
                self.known("approach.to", "star or kind of place", other, &known);
            }
        }
        if let Some(m) = a.str("en_route") {
            let missions: Vec<&str> = self.world.missions.iter().map(|m| m.id.as_str()).collect();
            self.known("approach.en_route", "mission", m, &missions);
        }
        if by == By::Place && a.qty("stays", Unit::Time).is_none_or(|s| s <= 0.0) {
            self.wrong("approach.stays", "say how long it is there, such as 6d");
        }
        Approach { faction, from, jumps, to, speed: a.num("speed").unwrap_or(SPEED).max(1.0) }
    }

    /// The raid of a contact or a place.
    fn raid(&self, def: &OfferDef, requires: Option<String>) -> Node {
        let line = self.g.0.line;
        let empty = Node::null(line);
        let a = Get(self.g.node("approach").unwrap_or(&empty));
        let text = |t: &str| Some(Node::text(t, line));
        let keep = |key: &str| a.node(key).cloned();
        let way = def.approach.clone().unwrap_or_default();
        // A star or a kind of place is where it goes; `target` is then only what is written.
        let at = !matches!(way.to.as_str(), "base" | "system");
        mapping(
            line,
            vec![
                ("name", text(a.str("name").unwrap_or(self.name))),
                ("mission", text(&def.mission)),
                ("faction", text(&way.faction)),
                ("every", text(&format!("{}h", def.every))),
                ("chance", text(&format!("{}%", def.chance * 100.0))),
                ("requires", requires.as_deref().and_then(text)),
                ("target", text(if way.to == "base" { "base" } else { "system" })),
                ("at", at.then(|| Node::text(&way.to, line))),
                ("from", keep("from")),
                ("jumps", keep("jumps")),
                ("speed", keep("speed")),
                ("sighted", keep("sighted")),
                ("known", keep("known")),
                ("en_route", keep("en_route")),
                ("strikes", keep("strikes")),
                ("stays", keep("stays")),
                ("after", Some(self.after())),
            ],
        )
    }

    /// `after:` for the raid or event: the block's, or an empty one, which means the defaults.
    fn after(&self) -> Node {
        self.g.node("after").cloned().unwrap_or_else(|| mapping(self.g.0.line, Vec::new()))
    }

    /// The action that offers the mission. Actions take plain names only.
    fn action(&mut self, name: &str) -> String {
        if !is_id(&self.m.id) || !self.m.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            self.wrong(
                "by",
                "a mission offered by a message or a chapter may have only letters, digits and _ in its id",
            );
        }
        format!("{name}({})", self.m.id)
    }

    /// The event of a message.
    fn message(&mut self, def: &OfferDef, when: Option<String>) -> Node {
        let line = self.g.0.line;
        let waits = self.g.bool("waits").unwrap_or(false);
        let card = self.g.str("card").map(|c| {
            let name = if c.contains('|') { "card" } else { "message" };
            Node::text(format!("{name}({c})"), line)
        });
        let offer = Node::text(self.action(if waits { "assignment" } else { "mission" }), line);
        let list = card.into_iter().chain([offer]).collect();
        mapping(
            line,
            vec![
                ("when", when.map(|w| Node::text(w, line))),
                ("every", Some(Node::text(format!("{}h", def.every), line))),
                ("chance", Some(Node::text(format!("{}%", def.chance * 100.0), line))),
                ("do", Some(Node { value: Value::Seq(list), line })),
                ("once", Some(Node::text("no", line))),
                ("after", Some(self.after())),
            ],
        )
    }

    /// The arc of a chapter.
    fn arc(&mut self) -> String {
        let arcs: Vec<&str> = self.world.ids("arcs").collect();
        match (self.g.str("arc"), arcs.as_slice()) {
            (Some(name), _) => {
                self.known("arc", "arc", name, &arcs);
                name.to_string()
            }
            (None, [one]) => one.to_string(),
            (None, []) => {
                self.wrong("arc", "the campaign has no arc a chapter could join (arcs:)");
                String::new()
            }
            (None, many) => {
                self.wrong("arc", format!("say which arc it joins: {}", many.join(", ")));
                String::new()
            }
        }
    }

    /// The event of a chapter.
    fn chapter(&mut self, def: &OfferDef, when: Option<String>, arc: &str) -> Node {
        let line = self.g.0.line;
        let card = Node::text(format!("card({})", self.g.str("card").unwrap_or(self.name)), line);
        let list = vec![card, Node::text(self.action("mission"), line)];
        // Without any condition it comes as soon as it is its turn.
        let when = when.unwrap_or_else(|| "day >= 0".into());
        mapping(
            line,
            vec![
                ("arc", Some(Node::text(arc, line))),
                ("when", Some(Node::text(when, line))),
                ("do", Some(Node { value: Value::Seq(list), line })),
                ("replayable", Some(Node::text(if def.after.lost { "yes" } else { "no" }, line))),
                ("retry", Some(Node::text(format!("{}h", def.after.rest), line))),
            ],
        )
    }
}

/// Puts the chapters into their arcs.
fn join_arcs(world: &World, chapters: Vec<Chapter>, made: &mut Made, errors: &mut Vec<String>) {
    /// An arc's steps, and for each one that was put in the step it was put behind.
    struct Steps {
        ids: Vec<String>,
        behind: Vec<(String, String)>,
    }
    impl Steps {
        /// Whether `step` was put in somewhere behind `first`, directly or not.
        fn hangs_on(&self, step: &str, first: &str) -> bool {
            let before = self.behind.iter().find(|(id, _)| id == step).map(|(_, b)| b);
            // (No circle is possible: a step can only be put behind one that is there already.)
            before.is_some_and(|b| b == first || self.hangs_on(b, first))
        }
    }
    let mut arcs: Vec<(String, Steps)> = Vec::new();
    for c in &chapters {
        if !arcs.iter().any(|(a, _)| *a == c.arc) {
            let ids = world.get("arcs", &c.arc).map(|n| Get(n).list("steps")).unwrap_or_default();
            arcs.push((c.arc.clone(), Steps { ids, behind: Vec::new() }));
        }
    }
    // The step meant by `behind:`: an event, or the one that offers the mission of that name.
    let find = |steps: &[String], name: &str| -> Option<usize> {
        let offers = |step: &String| {
            let said = world.get("events", step).map(|n| n.to_yaml()).unwrap_or_default();
            said.contains(&format!("mission({name})"))
        };
        let made = made_id(name);
        steps.iter().position(|s| s == name || *s == made).or_else(|| steps.iter().position(offers))
    };
    // A chapter may follow one that comes later in this list, so go round until no more fit in.
    let mut left = chapters;
    loop {
        let before = left.len();
        let mut later = Vec::new();
        for c in left {
            let Some((_, steps)) = arcs.iter_mut().find(|(a, _)| *a == c.arc) else { continue };
            let at = match &c.behind {
                None => Some(steps.ids.len()),
                Some(name) => find(&steps.ids, name).map(|k| {
                    let first = steps.ids[k].clone();
                    let more = steps.ids[k + 1..].iter().take_while(|s| steps.hangs_on(s, &first)).count();
                    steps.behind.push((c.id.clone(), first));
                    k + 1 + more
                }),
            };
            match at {
                Some(at) => {
                    steps.ids.insert(at, c.id.clone());
                    made.defs.push(("events", c.id, c.node));
                    made.offers.push(c.def);
                }
                None => later.push(c),
            }
        }
        left = later;
        if left.is_empty() || left.len() == before {
            break;
        }
    }
    for c in left {
        let steps = arcs.iter().find(|(a, _)| *a == c.arc).map(|(_, s)| s.ids.as_slice()).unwrap_or_default();
        let name = c.behind.unwrap_or_default();
        let hint = like(&name, steps.iter().map(String::as_str));
        errors.push(format!(
            "missions.{}.offer.behind: the arc '{}' has no step '{name}', and no step that offers a mission of that name{hint}",
            c.mission, c.arc
        ));
    }
    for (id, steps) in arcs {
        let Some(old) = world.get("arcs", &id) else { continue };
        let mut node = old.clone();
        let list =
            Node { value: Value::Seq(steps.ids.into_iter().map(|s| Node::text(s, 0)).collect()), line: old.line };
        if let Value::Map(m) = &mut node.value {
            m.retain(|(k, _)| k != "steps");
            m.push(("steps".into(), list));
        }
        made.arcs.push((id, node));
    }
}

// --- After the build ---------------------------------------------------------------------

/// Hands the offers to the strategy layer built from them. `errors` from number `from` on are the
/// builder's: what it says about `raids.offer_x` is said about `missions.x.offer` instead, and an
/// offer with such an error is taken out of play. (One whose `requires:` cannot be read would
/// otherwise be offered always.)
pub fn settle(def: &mut StrategyDef, offers: Vec<OfferDef>, errors: &mut [String], from: usize) {
    def.offers = offers;
    for k in 0..def.offers.len() {
        let o = &def.offers[k];
        let sort = if matches!(o.by, By::Contact | By::Place) { "raids" } else { "events" };
        let (place, mission) = (format!("{sort}.{}", o.id), format!("missions.{}.offer", o.mission));
        let mut faulty = false;
        for e in errors.iter_mut().skip(from) {
            let Some(rest) = e.strip_prefix(&place).filter(|r| r.starts_with(['.', ':'])) else { continue };
            // (What an event calls `when:` was written as `requires:`.)
            let rest = rest.strip_prefix(".when").map_or(rest.to_string(), |r| format!(".requires{r}"));
            *e = format!("{mission}{rest}");
            faulty = true;
        }
        if faulty {
            shut(def, k, "", "it has an error");
        }
    }
}

/// Takes offer `k` out of play for the reason `why`, which is about `key` inside `offer:`. Its
/// raid or event stays in the lists, so that a saved game that knows it can still be read.
fn shut(def: &mut StrategyDef, k: usize, key: &str, why: &str) {
    let id = def.offers[k].id.clone();
    if let Some(r) = def.raids.iter_mut().find(|r| r.id == id) {
        r.chance = 0.0;
        r.requires = Some(Expr::Bool(false));
    }
    if let Some(e) = def.story.event(&id) {
        let ev = &mut def.story.events[e];
        ev.when = Some(Expr::Bool(false));
        ev.arc = None;
        // The story does not wait for it.
        def.story.arcs.iter_mut().for_each(|a| a.steps.retain(|s| *s != e));
    }
    def.offers[k].out = Some((key.to_string(), why.to_string()));
}

/// Takes the offers out of play whose `ready:` or `requires:` can never be met.
pub fn shut_hopeless(rules: &mut Ruleset) {
    let hopeless: Vec<(usize, String, String)> = match &rules.strategy {
        // (Following all research is some work, and nearly every campaign has no offers.)
        Some(def) if !def.offers.is_empty() => {
            let reach = super::reach::Reach::of(rules);
            let open = def.offers.iter().enumerate().filter(|(_, o)| o.out.is_none());
            open.filter_map(|(k, o)| reach.never_ready(rules, def, o).map(|(key, why)| (k, key, why))).collect()
        }
        _ => return,
    };
    if let Some(def) = &mut rules.strategy {
        for (k, key, why) in hopeless {
            shut(def, k, &key, &why);
        }
    }
}

/// The field `offer` of a mission.
pub fn field() -> Field {
    f("offer", schema(), "how the campaign offers it, without a raid or an event of its own")
}

#[cfg(test)]
pub(crate) mod tests;
