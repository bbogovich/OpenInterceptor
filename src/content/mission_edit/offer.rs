//! # What the Campaign page shows and changes
//!
//! A mission's `offer:` block says when and how the campaign brings it up: as an enemy that
//! crosses the map, a place to go to, a message or a chapter of the story. This module reads
//! the block into the page's values, turns what was typed or picked back into [`Change`]s,
//! says in plain words what it all means, and finds where the campaign's rules already name a
//! mission. It draws nothing.
//!
//! **Defaults are never written.** A value that is what the game would do anyway takes the
//! key out of the file instead, so that a mission says only what its author meant.
//!
//! **A key list of its own.** The engine reads `offer:` while loading; this module keeps the
//! list of keys the page knows ([`Key`]) and needs nothing else of the engine.

use super::condition::{Named, Vocabulary};
use super::map::at;
use super::{parse, quoted, read, Change, Doc, Library, FOLDERS};
use crate::content::rules::Ruleset;
use crate::content::schema::{quantity, Unit};
use crate::formats::yaml::{Node, Value};

/// The way a mission is offered (`offer.by`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// An enemy that crosses the map.
    Contact,
    /// A place that stays at a star.
    Place,
    /// A message that offers the battle.
    Message,
    /// A step of a story.
    Chapter,
}

/// The ways as the page lists them: the way (`None`: not offered), its name and what the
/// player experiences.
pub const WAYS: [(Option<By>, &str, &str); 5] = [
    (None, "Not offered", "The campaign never brings it up; it is flown from the Launcher or simulator."),
    (Some(By::Contact), "An enemy crosses the map", "The player sees it coming from star to star and can meet it."),
    (Some(By::Place), "A place to go to", "It appears at a star and stays a while; the player can fly there."),
    (Some(By::Message), "A message", "A message offers the battle: the player takes it or lets it go."),
    (Some(By::Chapter), "A chapter", "It comes in its turn in a story, with a title card."),
];

impl By {
    /// The word written in the file.
    pub fn word(self) -> &'static str {
        match self {
            By::Contact => "contact",
            By::Place => "place",
            By::Message => "message",
            By::Chapter => "chapter",
        }
    }

    fn from_word(word: &str) -> Option<By> {
        [By::Contact, By::Place, By::Message, By::Chapter].into_iter().find(|b| b.word().eq_ignore_ascii_case(word))
    }
}

/// A value of the block, as the page has it. `Card` is written as one text, `title | text`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Every,
    Chance,
    FromMonth,
    ToMonth,
    Requires,
    Research,
    Items,
    Craft,
    Pilots,
    Tech,
    Lost,
    Won,
    Rest,
    CardTitle,
    CardText,
    Arc,
    Behind,
    Waits,
    Faction,
    Name,
    Sighted,
    From,
    Jumps,
    To,
    Speed,
    Known,
    EnRoute,
    Strikes,
    Stays,
}

/// How a value is changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// Typed into its box.
    Typed,
    /// One of a list.
    Pick,
    /// Any number of a list.
    Several,
    /// Yes or no.
    Toggle,
    /// Put together with the condition builder.
    Condition,
}

/// Every key the page knows, in the order it shows them.
pub const KEYS: [Key; 29] = {
    use Key::*;
    [
        Every, Chance, FromMonth, ToMonth, Requires, Research, Items, Craft, Pilots, Tech, Lost, Won, Rest, CardTitle,
        CardText, Arc, Behind, Waits, Faction, Name, Sighted, From, Jumps, To, Speed, Known, EnRoute, Strikes, Stays,
    ]
};

/// The last month a range can name; `[n, 99]` is "from month n on".
const NO_END: u32 = 99;

impl Key {
    /// Where the value stands below the mission.
    pub fn path(self) -> &'static [&'static str] {
        match self {
            Key::Every => &["offer", "every"],
            Key::Chance => &["offer", "chance"],
            Key::FromMonth | Key::ToMonth => &["offer", "months"],
            Key::Requires => &["offer", "requires"],
            Key::Research => &["offer", "ready", "research"],
            Key::Items => &["offer", "ready", "items"],
            Key::Craft => &["offer", "ready", "craft"],
            Key::Pilots => &["offer", "ready", "pilots"],
            Key::Tech => &["offer", "ready", "tech"],
            Key::Lost => &["offer", "after", "lost"],
            Key::Won => &["offer", "after", "won"],
            Key::Rest => &["offer", "after", "rest"],
            Key::CardTitle | Key::CardText => &["offer", "card"],
            Key::Arc => &["offer", "arc"],
            Key::Behind => &["offer", "behind"],
            Key::Waits => &["offer", "waits"],
            Key::Faction => &["offer", "approach", "faction"],
            Key::Name => &["offer", "approach", "name"],
            Key::Sighted => &["offer", "approach", "sighted"],
            Key::From => &["offer", "approach", "from"],
            Key::Jumps => &["offer", "approach", "jumps"],
            Key::To => &["offer", "approach", "to"],
            Key::Speed => &["offer", "approach", "speed"],
            Key::Known => &["offer", "approach", "known"],
            Key::EnRoute => &["offer", "approach", "en_route"],
            Key::Strikes => &["offer", "approach", "strikes"],
            Key::Stays => &["offer", "approach", "stays"],
        }
    }

    /// What the page calls it.
    pub fn label(self) -> &'static str {
        match self {
            Key::Every => "Tried every",
            Key::Chance => "Chance",
            Key::FromMonth => "From month",
            Key::ToMonth => "To month",
            Key::Requires => "Only if",
            Key::Research => "Research done",
            Key::Items => "Items owned",
            Key::Craft => "Fighters",
            Key::Pilots => "Pilots",
            Key::Tech => "Enemy tech",
            Key::Lost => "If lost",
            Key::Won => "If won",
            Key::Rest => "Rest after",
            Key::CardTitle => "Card title",
            Key::CardText => "Card text",
            Key::Arc => "Story",
            Key::Behind => "Comes after",
            Key::Waits => "Waits at base",
            Key::Faction => "Who",
            Key::Name => "Shown as",
            Key::Sighted => "Alert says",
            Key::From => "Sets out from",
            Key::Jumps => "or jumps away",
            Key::To => "Goes to",
            Key::Speed => "Speed",
            Key::Known => "Known at once",
            Key::EnRoute => "Met on its way",
            Key::Strikes => "Attacks",
            Key::Stays => "Stays",
        }
    }

    /// What the value means, for the line under the page.
    pub fn help(self) -> &'static str {
        match self {
            Key::Every => "Time between two tries: 9d, 12h. A plain number is days.",
            Key::Chance => "The chance at each try: 35%.",
            Key::FromMonth => "The first 30-day month it can come in; 0 is the campaign's first.",
            Key::ToMonth => "The last month it can come in; empty is no end.",
            Key::Requires => "A condition about the campaign, checked before it is offered.",
            Key::Research => "Topics that must be finished before it is offered.",
            Key::Items => "Items that must be in a store or fitted to a craft.",
            Key::Craft => "Fighters the player must own, at least.",
            Key::Pilots => "Pilots the player must have, at least.",
            Key::Tech => "The enemy's level of technology, where the campaign has one.",
            Key::Lost => "After it was lost, declined or missed: does it come again?",
            Key::Won => "After it was won: does it come again?",
            Key::Rest => "At least this long before it is offered again: 3d.",
            Key::CardTitle => "The heading of the title card or message.",
            Key::CardText => "The words of the title card or message.",
            Key::Arc => "The story (arc) it is a chapter of.",
            Key::Behind => "The chapter it follows.",
            Key::Waits => "Yes: it waits at the base until flown. No: fly it now or never.",
            Key::Faction => "Whose craft these are.",
            Key::Name => "What the map calls it.",
            Key::Sighted => "What the alert says when it is found.",
            Key::From => "A star, or one of a faction's places. Not together with a number of jumps.",
            Key::Jumps => "It sets out this many lanes from where it is going.",
            Key::To => "A base, any star system, one star, or a kind of place.",
            Key::Speed => "Map units an hour.",
            Key::Known => "The player knows of it from the start, whatever the sensors see.",
            Key::EnRoute => "The battle flown when it is met on its way.",
            Key::Strikes => "Arriving unopposed it attacks what is there.",
            Key::Stays => "How long it is there: 6d. A place needs this.",
        }
    }

    pub fn control(self) -> Control {
        match self {
            Key::Requires => Control::Condition,
            Key::Research | Key::Items => Control::Several,
            Key::Waits | Key::Known | Key::Strikes => Control::Toggle,
            Key::Lost | Key::Won | Key::Arc | Key::Behind | Key::Faction => Control::Pick,
            Key::From | Key::To | Key::EnRoute => Control::Pick,
            _ => Control::Typed,
        }
    }

    /// Whether the key belongs to this way of offering.
    pub fn applies(self, by: By) -> bool {
        use By::*;
        match self {
            Key::Every | Key::Chance => by != Chapter,
            Key::CardTitle | Key::CardText => matches!(by, Message | Chapter),
            Key::Arc | Key::Behind => by == Chapter,
            Key::Waits => by == Message,
            Key::Faction | Key::Name | Key::Sighted | Key::To | Key::Known => matches!(by, Contact | Place),
            Key::From | Key::Jumps | Key::Speed | Key::EnRoute | Key::Strikes => by == Contact,
            Key::Stays => by == Place,
            _ => true,
        }
    }
}

// --- Names -----------------------------------------------------------------------------------

/// An id and what it is called.
pub type Pair = (String, String);

/// The names of the loaded pack that the page offers.
#[derive(Debug, Clone, Default)]
pub struct Lists {
    pub factions: Vec<Pair>,
    pub stars: Vec<Pair>,
    /// The kinds of place an enemy can make for.
    pub places: Vec<Pair>,
    pub missions: Vec<Pair>,
    pub topics: Vec<Pair>,
    pub items: Vec<Pair>,
    /// Each story, with its chapters in order.
    pub arcs: Vec<(String, Vec<String>)>,
    /// The campaign plans the enemy's attacks by the month (`tempo:`).
    pub tempo: bool,
    /// There is a campaign at all.
    pub campaign: bool,
    /// What the condition builder asks.
    pub vocabulary: Vocabulary,
}

fn pairs<'a>(list: impl Iterator<Item = (&'a String, &'a String)>) -> Vec<Pair> {
    list.map(|(id, name)| (id.clone(), name.clone())).collect()
}

impl Lists {
    /// The names of the content with this mod.
    pub fn from(rules: &Ruleset) -> Lists {
        let factions = pairs(rules.factions.iter().map(|f| (&f.id, &f.name)));
        // (The missions made from offers are the campaign's own affair.)
        let missions = pairs(rules.missions.iter().map(|m| (&m.id, &m.name)));
        let vocabulary = Vocabulary { campaign: true, levels: rules.difficulty_levels.clone(), ..Default::default() };
        let Some(s) = &rules.strategy else {
            return Lists { factions, missions, vocabulary, ..Default::default() };
        };
        let ids = |list: &[Pair]| list.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
        let stars = pairs(s.map.systems.iter().map(|x| (&x.id, &x.name)));
        let topics = pairs(s.research.iter().map(|x| (&x.id, &x.name)));
        let items = pairs(s.items.iter().map(|x| (&x.id, &x.name)));
        let logistics = s.logistics.as_ref();
        let places = logistics.map_or_else(Vec::new, |l| pairs(l.facility_types.iter().map(|x| (&x.id, &x.name))));
        let events = &s.story.events;
        let steps = |a: &crate::content::story::ArcDef| {
            a.steps.iter().filter_map(|&k| events.get(k)).map(|e| e.id.clone()).collect()
        };
        let arcs: Vec<(String, Vec<String>)> = s.story.arcs.iter().map(|a| (a.id.clone(), steps(a))).collect();
        let hulls: Vec<String> = s.hulls.iter().map(|x| x.id.clone()).collect();
        let kinds = vec![
            (Named::Topic, ids(&topics)),
            // (`salvaged` asks about craft classes too.)
            (Named::Item, ids(&items).into_iter().chain(hulls.clone()).collect()),
            (Named::Hull, hulls),
            (Named::Module, s.modules.iter().map(|x| x.id.clone()).collect()),
            (Named::Arc, arcs.iter().map(|a| a.0.clone()).collect()),
            (Named::Plan, s.story.plans.iter().map(|x| x.id.clone()).collect()),
            (Named::Faction, ids(&factions)),
            (Named::Event, events.iter().map(|x| x.id.clone()).collect()),
            (Named::Resource, logistics.map_or_else(Vec::new, |l| l.resources.iter().map(|r| r.0.clone()).collect())),
            (Named::Site, logistics.map_or_else(Vec::new, |l| l.sites.iter().map(|r| r.0.clone()).collect())),
            (Named::System, ids(&stars)),
            (Named::BaseType, s.base_types.iter().map(|x| x.id.clone()).collect()),
        ];
        let vocabulary = Vocabulary { names: s.names.clone(), kinds, ..vocabulary };
        let tempo = s.tempo.is_some();
        Lists { factions, stars, places, missions, topics, items, arcs, tempo, campaign: true, vocabulary }
    }

    /// The arc a chapter of this mission belongs to, if nothing is written.
    fn only_arc(&self) -> Option<&str> {
        match self.arcs.as_slice() {
            [(id, _)] => Some(id),
            _ => None,
        }
    }

    /// The chapters of the arc the mission is in, but for its own.
    fn chapters(&self, mission: &Node, id: &str) -> Vec<String> {
        let arc = text(mission, Key::Arc).or_else(|| self.only_arc().map(str::to_string));
        let steps = self.arcs.iter().find(|a| Some(&a.0) == arc.as_ref());
        let own = format!("offer_{id}");
        steps.map_or_else(Vec::new, |a| a.1.iter().filter(|s| **s != own).cloned().collect())
    }

    /// The words to pick from for `key`, each with what it stands for. The first entry with an
    /// empty word means "leave it out".
    pub fn options(&self, mission: &Node, id: &str, key: Key) -> Vec<Pair> {
        let entry = |v: &str, help: &str| (v.to_string(), help.to_string());
        match key {
            Key::Research => self.topics.clone(),
            Key::Items => self.items.clone(),
            Key::Faction => self.factions.clone(),
            Key::From => {
                let mut out = vec![entry("anywhere", "from far away, or as many jumps as said")];
                out.extend(self.factions.iter().map(|(i, n)| (i.clone(), format!("a place of {n}"))));
                out.extend(self.stars.iter().cloned());
                out
            }
            Key::To => {
                let mut out = vec![entry("base", "one of the player's bases"), entry("system", "any star system")];
                out.extend(self.places.iter().map(|(i, n)| (i.clone(), format!("a place of this kind: {n}"))));
                out.extend(self.stars.iter().cloned());
                out
            }
            Key::EnRoute => self.missions.clone(),
            Key::Arc => self.arcs.iter().map(|a| entry(&a.0, &format!("{} chapters", a.1.len()))).collect(),
            Key::Behind => {
                let mut out = vec![entry("the last", "after the last chapter there is")];
                out.extend(self.chapters(mission, id).iter().map(|s| entry(s, "")));
                out
            }
            Key::Lost | Key::Won => {
                let mut out = vec![entry("never", "it is not offered again")];
                // (A chapter that was won is over: the story goes on.)
                if key == Key::Lost || way(mission) != Ok(Some(By::Chapter)) {
                    out.insert(0, entry("again", "it can be offered again"));
                }
                out
            }
            _ => Vec::new(),
        }
    }
}

// --- Reading ---------------------------------------------------------------------------------

fn scalar(mission: &Node, path: &[&str]) -> Option<String> {
    let path: Vec<String> = path.iter().map(|p| p.to_string()).collect();
    at(mission, &path).and_then(Node::as_str).map(str::to_string)
}

fn node<'a>(mission: &'a Node, path: &[&str]) -> Option<&'a Node> {
    path.iter().try_fold(mission, |n, p| n.get(p)).filter(|n| !n.is_null())
}

/// The way the mission is offered: `Ok(None)` without an `offer:`, an error where the block
/// is written in a form the page does not know (which it then leaves alone).
pub fn way(mission: &Node) -> Result<Option<By>, String> {
    let Some(offer) = node(mission, &["offer"]) else { return Ok(None) };
    if offer.as_map().is_none() {
        return Err("'offer:' is not a list of keys: change it in the file".into());
    }
    match offer.get("by").and_then(Node::as_str) {
        Some(w) => By::from_word(w).map(Some).ok_or_else(|| format!("'by: {w}' is not a way this page knows")),
        None => Err("'offer:' does not say 'by:'".into()),
    }
}

/// The words of a value as written: a list as `a, b`, the card's and months' halves apart.
/// `None` if it is not written.
pub fn text(mission: &Node, key: Key) -> Option<String> {
    let found = node(mission, key.path())?;
    match (key, &found.value) {
        (Key::FromMonth | Key::ToMonth, Value::Seq(items)) => {
            let i = usize::from(key == Key::ToMonth);
            items.get(i).and_then(Node::as_str).map(str::to_string)
        }
        (Key::CardTitle | Key::CardText, Value::Scalar { text, .. }) => {
            let (title, body) = card(text);
            Some(if key == Key::CardTitle { title } else { body }).filter(|t| !t.is_empty())
        }
        (_, Value::Scalar { text, .. }) => Some(text.clone()),
        (Key::Research | Key::Items, Value::Seq(items)) => {
            let words: Vec<&str> = items.iter().filter_map(Node::as_str).collect();
            Some(words.join(", ")).filter(|w| !w.is_empty())
        }
        _ => None,
    }
}

/// Whether the key is written in a form the page cannot show in its box (a value per
/// difficulty level, say): it is shown as locked and kept.
pub fn locked(mission: &Node, key: Key) -> bool {
    let Some(found) = node(mission, key.path()) else { return false };
    match key {
        Key::FromMonth | Key::ToMonth => !found.as_seq().is_some_and(|s| s.len() == 2),
        Key::Research | Key::Items => !found.as_seq().is_some_and(|s| s.iter().all(|i| i.as_str().is_some())),
        _ => found.as_str().is_none(),
    }
}

/// `Title | text` in its two halves.
fn card(written: &str) -> (String, String) {
    let (title, body) = written.split_once('|').unwrap_or((written, ""));
    (title.trim().to_string(), body.trim().to_string())
}

/// The names of a list value.
pub fn list(mission: &Node, key: Key) -> Vec<String> {
    let items = node(mission, key.path()).and_then(Node::as_seq).unwrap_or(&[]);
    items.iter().filter_map(Node::as_str).map(str::to_string).collect()
}

/// What the game does when the key is not written, in the words the file would use; `None`
/// where the page does not know.
///
/// These must be the engine's own ([`crate::content::offers`]), because a value equal to its
/// default is not written; a test there compares the two.
pub fn default_of(key: Key, by: By, lists: &Lists, mission: &Node, id: &str) -> Option<String> {
    let word = |w: &str| Some(w.to_string());
    match key {
        Key::Every if by != By::Chapter => word("9d"),
        Key::Chance if by != By::Chapter => word("35%"),
        Key::FromMonth => word("0"),
        Key::ToMonth => word(&NO_END.to_string()),
        Key::Craft | Key::Pilots | Key::Tech => word("0"),
        Key::Rest => word("3d"),
        Key::Lost => word("again"),
        Key::Won => word("never"),
        Key::Waits | Key::Known => word("no"),
        Key::Strikes => word("yes"),
        Key::Speed => word("600"),
        Key::To => word(if by == By::Place { "system" } else { "base" }),
        Key::From => word("anywhere"),
        Key::Arc => lists.only_arc().map(str::to_string),
        Key::Behind => word("the last"),
        Key::Name => scalar(mission, &["name"]),
        Key::EnRoute => word(id),
        _ => None,
    }
}

// --- Writing ---------------------------------------------------------------------------------

fn change(path: &[&str], value: Option<Node>) -> Change {
    (path.iter().map(|p| p.to_string()).collect(), value)
}

fn plain(text: &str) -> Node {
    Node::text(text, 0)
}

fn seq(items: Vec<Node>) -> Node {
    Node { value: Value::Seq(items), line: 0 }
}

/// A time as typed, in the file's words: a plain number is days.
fn time(typed: &str) -> Result<(String, f32), String> {
    let t = typed.replace(' ', "");
    let t = if t.parse::<f32>().is_ok() { format!("{t}d") } else { t };
    match quantity(&t, Unit::Time) {
        Ok(seconds) if seconds >= 0.0 => Ok((t, seconds)),
        _ => Err(format!("'{typed}' is not a time: write 9d or 12h")),
    }
}

fn whole(typed: &str) -> Result<u32, String> {
    typed.parse().map_err(|_| format!("'{typed}' is not a whole number"))
}

/// A typed value of `key` as it is written; `None` if it is what the default says.
fn written(typed: &str, key: Key, default: Option<&str>) -> Result<Option<Node>, String> {
    let same = |a: &str| default.is_some_and(|d| d.eq_ignore_ascii_case(a));
    Ok(match key {
        Key::Every | Key::Rest | Key::Stays => {
            let (words, seconds) = time(typed)?;
            if key != Key::Rest && seconds <= 0.0 {
                return Err("it must be longer than nothing".into());
            }
            let default = default.and_then(|d| quantity(d, Unit::Time).ok());
            (default != Some(seconds)).then(|| plain(&words))
        }
        Key::Chance => {
            let number = typed.trim_end_matches('%').trim();
            let percent: f32 = number.parse().map_err(|_| format!("'{typed}' is not a chance: write 35%"))?;
            if !(percent > 0.0 && percent <= 100.0) {
                return Err("a chance lies between 0% and 100%".into());
            }
            let words = format!("{number}%");
            (!same(&words)).then(|| plain(&words))
        }
        Key::Craft | Key::Pilots | Key::Tech | Key::Jumps => {
            let n = whole(typed)?;
            (!same(&n.to_string())).then(|| plain(&n.to_string()))
        }
        Key::Speed => {
            let n: f32 = typed.parse().map_err(|_| format!("'{typed}' is not a speed"))?;
            if n <= 0.0 || n.is_nan() {
                return Err("a speed is more than nothing".into());
            }
            let words = n.to_string();
            (!same(&words)).then(|| plain(&words))
        }
        Key::Name | Key::Sighted => (!same(typed)).then(|| quoted(typed)),
        _ => (!same(typed)).then(|| plain(typed)),
    })
}

/// The changes that give `key` the value `typed` (picked words come the same way; empty
/// takes the key out).
pub fn set(mission: &Node, id: &str, lists: &Lists, key: Key, typed: &str) -> Result<Vec<Change>, String> {
    let by = way(mission)?.ok_or("first choose how it is offered")?;
    if !key.applies(by) {
        return Err(format!("'{}' does not belong to this way of offering", key.label()));
    }
    let typed = typed.trim();
    if key == Key::Stays && typed.is_empty() {
        return Err("a place must say how long it stays".into());
    }
    let default = default_of(key, by, lists, mission, id);
    match key {
        Key::FromMonth | Key::ToMonth => {
            let other = |k: Key, d: u32| text(mission, k).and_then(|t| t.parse().ok()).unwrap_or(d);
            let (mut from, mut to) = (other(Key::FromMonth, 0), other(Key::ToMonth, NO_END));
            let given = match typed {
                "" => None,
                t => Some(whole(t)?),
            };
            if key == Key::FromMonth {
                from = given.unwrap_or(0);
            } else {
                to = given.unwrap_or(NO_END);
            }
            if from > to {
                return Err(format!("month {from} comes after month {to}"));
            }
            let months = (from, to) != (0, NO_END);
            let value = months.then(|| seq(vec![plain(&from.to_string()), plain(&to.to_string())]));
            Ok(vec![change(key.path(), value)])
        }
        Key::CardTitle | Key::CardText => {
            if typed.contains('|') {
                return Err("the card cannot hold a '|': it parts the title from the text".into());
            }
            let (mut title, mut body) = card(&scalar(mission, key.path()).unwrap_or_default());
            if key == Key::CardTitle {
                title = typed.to_string();
            } else {
                body = typed.to_string();
            }
            let joined = match (title.is_empty(), body.is_empty()) {
                (_, true) => title,
                (true, false) => format!("| {body}"),
                (false, false) => format!("{title} | {body}"),
            };
            Ok(vec![change(key.path(), (!joined.is_empty()).then(|| quoted(&joined)))])
        }
        Key::Research | Key::Items => {
            let names: Vec<Node> = typed.split(',').map(str::trim).filter(|n| !n.is_empty()).map(plain).collect();
            Ok(vec![change(key.path(), (!names.is_empty()).then(|| seq(names)))])
        }
        Key::Requires => {
            if !typed.is_empty() {
                lists.vocabulary.check(typed)?;
            }
            Ok(vec![change(key.path(), (!typed.is_empty()).then(|| plain(typed)))])
        }
        _ => {
            let value = if typed.is_empty() { None } else { written(typed, key, default.as_deref())? };
            let mut changes = Vec::new();
            // `from` and `jumps` are two ways to say the same thing.
            let other = match key {
                Key::From => Some(Key::Jumps),
                Key::Jumps => Some(Key::From),
                _ => None,
            };
            if let Some(other) = other.filter(|_| value.is_some()) {
                changes.push(change(other.path(), None));
            }
            changes.push(change(key.path(), value));
            Ok(changes)
        }
    }
}

/// The changes that offer the mission `to` (`None`: not at all), and the values written now
/// that do not fit it and would be lost, in words. The page asks before it loses any.
pub fn change_way(mission: &Node, to: Option<By>) -> (Vec<Change>, Vec<String>) {
    let said = |k: &Key| format!("{}: {}", k.label(), text(mission, *k).unwrap_or_else(|| "(as written)".into()));
    // (A last month of 99 is no value anybody would miss.)
    let written = KEYS.iter().filter(|k| node(mission, k.path()).is_some());
    let worth_saying = |k: &&Key| **k != Key::ToMonth || text(mission, **k).as_deref() != Some("99");
    let Some(to) = to else {
        let dropped = written.filter(worth_saying).map(said).collect();
        return (vec![change(&["offer"], None)], dropped);
    };
    let mut changes = vec![change(&["offer", "by"], Some(plain(to.word())))];
    let mut dropped = Vec::new();
    for key in written.filter(|k| !k.applies(to)) {
        // (The card's and the months' two halves are one key.)
        let gone = change(key.path(), None);
        if !changes.contains(&gone) {
            changes.push(gone);
        }
        if worth_saying(&key) && (text(mission, *key).is_some() || locked(mission, *key)) {
            dropped.push(said(key));
        }
    }
    // A place cannot do without saying how long it is there.
    if to == By::Place && node(mission, Key::Stays.path()).is_none() {
        changes.push(change(Key::Stays.path(), Some(plain("6d"))));
    }
    (changes, dropped)
}

// --- Texts kept in the text files ------------------------------------------------------------

/// The values that are words for the player, which a mission may name by a key (`@key`).
const WORDS: [Key; 3] = [Key::CardTitle, Key::Name, Key::Sighted];

/// The mission with the block's `@key` texts, and its name, written out, as the page reads
/// and shows it.
pub fn resolved(doc: &Doc, library: &Library) -> Node {
    let mut mission = doc.effective(library);
    // (The name is what the map calls the force where the block does not say.)
    for path in WORDS.map(Key::path).into_iter().chain([["name"].as_slice()]) {
        let named = scalar(&mission, path).is_some_and(|raw| raw.starts_with('@'));
        if named {
            put_at(&mut mission, path, quoted(&doc.text(library, path).words));
        }
    }
    mission
}

fn put_at(node: &mut Node, path: &[&str], value: Node) {
    let Value::Map(entries) = &mut node.value else { return };
    let Some((first, rest)) = path.split_first() else { return };
    let Some((_, child)) = entries.iter_mut().find(|(k, _)| k == first) else { return };
    if rest.is_empty() {
        *child = value;
    } else {
        put_at(child, rest, value);
    }
}

/// Makes the changes as one step to undo. A text the mission names by a key keeps its key and
/// gets the new words.
pub fn apply(doc: &mut Doc, library: &Library, changes: &[Change]) {
    doc.together(|doc| {
        for (path, value) in changes {
            let path: Vec<&str> = path.iter().map(String::as_str).collect();
            let named = WORDS.iter().any(|k| k.path() == path.as_slice())
                && doc.get(library, &path).is_some_and(|n| n.as_str().is_some_and(|t| t.starts_with('@')));
            match value.as_ref().and_then(Node::as_str) {
                Some(words) if named => doc.set_text(library, &path, words),
                _ => doc.set(library, &path, value.clone()),
            }
        }
    });
}

// --- Words -----------------------------------------------------------------------------------

/// A time as words: `9d` is "9 days".
fn time_words(written: &str) -> String {
    let split = written.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(written.len());
    let (n, unit) = written.split_at(split);
    let unit = match unit {
        "d" => "day",
        "h" => "hour",
        "min" => "minute",
        _ => return written.to_string(),
    };
    if n == "1" {
        format!("1 {unit}")
    } else {
        format!("{n} {unit}s")
    }
}

fn chance_words(written: &str) -> String {
    match written {
        "50%" => "one time in two".into(),
        "33%" | "34%" | "35%" => "one time in three".into(),
        "25%" => "one time in four".into(),
        "20%" => "one time in five".into(),
        "10%" => "one time in ten".into(),
        other => format!("{other} of the time"),
    }
}

/// Month `m` (0 is the first) as "the third month".
fn month_words(m: u32) -> String {
    const WORDS: [&str; 12] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh",
        "twelfth",
    ];
    match WORDS.get(m as usize) {
        Some(w) => format!("the {w} month"),
        None => format!("month {}", u64::from(m) + 1),
    }
}

fn named<'a>(list: &'a [Pair], id: &'a str) -> &'a str {
    list.iter().find(|p| p.0.eq_ignore_ascii_case(id)).map_or(id, |p| p.1.as_str())
}

/// The whole block in a few plain sentences.
pub fn summary(mission: &Node, id: &str, lists: &Lists) -> String {
    let by = match way(mission) {
        Ok(Some(by)) => by,
        Ok(None) => return "The campaign does not offer this mission.".into(),
        Err(e) => return e,
    };
    let get = |k: Key| text(mission, k);
    let or_default = |k: Key| get(k).or_else(|| default_of(k, by, lists, mission, id));
    let mut when = Vec::new();
    // (A certain thing needs no odds.)
    let chance = or_default(Key::Chance).filter(|c| c != "100%").map(|c| chance_words(&c));
    match by {
        By::Contact | By::Place if lists.tempo => {
            let weight = or_default(Key::Chance).unwrap_or_default();
            when.push(format!("One of the attacks the campaign plans each month, drawn with weight {weight}"));
        }
        By::Contact | By::Place | By::Message => {
            let every = get(Key::Every).or_else(|| default_of(Key::Every, by, lists, mission, id));
            let every = every.map(|e| format!("About every {}", time_words(&e)));
            when.push(every.unwrap_or_else(|| "Now and then".into()));
            when.extend(chance);
        }
        By::Chapter => when.push("In its turn in the story".into()),
    }
    let month = |k: Key| get(k).and_then(|m| m.parse::<u32>().ok());
    let (from, to) = (month(Key::FromMonth).unwrap_or(0), month(Key::ToMonth).unwrap_or(NO_END));
    if from > 0 {
        when.push(format!("from {}", month_words(from)));
    }
    if to < NO_END {
        when.push(format!("until {}", month_words(to)));
    }
    if let Some(c) = get(Key::Requires) {
        when.push(format!("only if {c}"));
    }

    let who = get(Key::Faction).map(|f| format!(" of {}", named(&lists.factions, &f))).unwrap_or_default();
    let name = get(Key::Name).or_else(|| scalar(mission, &["name"])).filter(|n| !n.starts_with('@'));
    let name = name.unwrap_or_else(|| "a force".into());
    let target = or_default(Key::To).unwrap_or_default();
    let target = match target.as_str() {
        "base" => "one of the player's bases".to_string(),
        "system" => "a star system".to_string(),
        other if lists.stars.iter().any(|s| s.0 == other) => named(&lists.stars, other).to_string(),
        other => format!("a place of the kind '{}'", named(&lists.places, other)),
    };
    let what = match by {
        By::Contact => {
            let from = match (get(Key::Jumps), get(Key::From)) {
                (Some(j), _) => format!(" from {j} jumps away"),
                (None, Some(f)) if lists.stars.iter().any(|s| s.0 == f) => format!(" from {}", named(&lists.stars, &f)),
                (None, Some(f)) => format!(" from a place of {}", named(&lists.factions, &f)),
                _ => String::new(),
            };
            format!("'{name}'{who} sets out{from} for {target}")
        }
        By::Place => {
            let stays = get(Key::Stays).map_or_else(String::new, |s| format!(" for {}", time_words(&s)));
            format!("'{name}'{who} is at {target}{stays}")
        }
        By::Message => {
            let waits = or_default(Key::Waits).is_some_and(|w| w == "yes");
            let how = if waits { "it waits at the base until flown" } else { "to be flown now or not at all" };
            format!("a message offers the battle, {how}")
        }
        By::Chapter => {
            let arc = or_default(Key::Arc).map_or_else(String::new, |a| format!(" of the story '{a}'"));
            let behind = get(Key::Behind).map_or_else(|| "at the end".to_string(), |b| format!("after '{b}'"));
            format!("it is a chapter{arc}, {behind}")
        }
    };
    let mut out = format!("{}: {what}.", when.join(", "));

    let mut needs = Vec::new();
    let topics: Vec<String> =
        list(mission, Key::Research).iter().map(|t| named(&lists.topics, t).to_string()).collect();
    if !topics.is_empty() {
        needs.push(format!("{} researched", topics.join(" and ")));
    }
    needs.extend(list(mission, Key::Items).iter().map(|i| format!("a {}", named(&lists.items, i))));
    for (key, one, many) in [(Key::Craft, "fighter", "fighters"), (Key::Pilots, "pilot", "pilots")] {
        if let Some(n) = get(key).filter(|n| n != "0") {
            needs.push(format!("{n} {}", if n == "1" { one } else { many }));
        }
    }
    if let Some(t) = get(Key::Tech).filter(|t| t != "0") {
        needs.push(format!("enemy technology {t}"));
    }
    if !needs.is_empty() {
        out += &format!(" It waits until the player has {}.", needs.join(", "));
    }

    let mut after = Vec::new();
    for (key, word) in [(Key::Lost, "Lost or missed"), (Key::Won, "Won")] {
        if let Some(a) = get(key) {
            let again = if a == "never" { "it does not come back" } else { "it may come again" };
            after.push(format!("{word}, {again}."));
        }
    }
    if let Some(r) = get(Key::Rest) {
        after.push(format!("At least {} pass before it is offered again.", time_words(&r)));
    }
    for a in after {
        out += " ";
        out += &a;
    }
    out
}

// --- Where the campaign already names the mission --------------------------------------------

/// Whether a value under `key` names a mission.
fn names_mission(key: &str) -> bool {
    matches!(key, "mission" | "siege" | "en_route" | "ambush" | "together") || key.ends_with("_mission")
}

/// The keys under which `node` names mission `id`, each as the path of keys to it.
/// `in_missions`: inside a map of several missions by role (`missions: {convoy: …}`).
fn references(node: &Node, id: &str, path: &mut Vec<String>, in_missions: bool, out: &mut Vec<Vec<String>>) {
    match &node.value {
        Value::Map(entries) => {
            for (key, value) in entries {
                path.push(key.clone());
                let is_name = value.as_str().is_some_and(|v| v.eq_ignore_ascii_case(id));
                if is_name && (in_missions || names_mission(key)) {
                    out.push(path.clone());
                } else {
                    references(value, id, path, in_missions || key == "missions", out);
                }
                path.pop();
            }
        }
        Value::Seq(items) => items.iter().for_each(|i| references(i, id, path, in_missions, out)),
        Value::Scalar { text, .. } => {
            // An action of an event: `mission(x)`, `assignment(x)`.
            let call = |name: &str| text.trim().eq_ignore_ascii_case(&format!("{name}({id})"));
            if call("mission") || call("assignment") {
                out.push(path.clone());
            }
        }
        Value::Null => {}
    }
}

/// One place in words; `doc` is the file it was found in.
fn place_words(doc: &Node, path: &[String]) -> String {
    let [section, rest @ ..] = path else { return String::new() };
    let entry = rest.first().map(String::as_str).unwrap_or_default();
    let name = doc.get(section).and_then(|s| s.get(entry)).and_then(|e| e.get("name")).and_then(Node::as_str);
    let name = name.filter(|n| !n.starts_with('@')).unwrap_or(entry);
    match section.as_str() {
        "raids" => format!("the raid '{name}' ({})", rest.last().map(String::as_str).unwrap_or_default()),
        "events" => format!("the event '{entry}'"),
        _ => path.join("."),
    }
}

/// Where the campaign's own rules (raids, events, arcs, logistics and the rest) name the
/// mission `id`, in words. Missions' own definitions are not looked at.
pub fn named_by(library: &Library, id: &str) -> Vec<String> {
    let mut docs = Vec::new();
    for pack in library.packs() {
        for folder in FOLDERS {
            for file in crate::content::yaml_files(&pack.dir.join(folder)) {
                // (A file that cannot be read is told of by the loader.)
                if let Ok(doc) = read(&file).and_then(|t| parse(&file, &t)) {
                    docs.push(doc);
                }
            }
        }
    }
    named_in(&docs, id)
}

/// [`named_by`] for files already read.
fn named_in(docs: &[Node], id: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut events = Vec::new();
    for doc in docs {
        for (section, value) in doc.as_map().unwrap_or(&[]) {
            if section == "missions" || section == "text" {
                continue;
            }
            let mut found = Vec::new();
            references(value, id, &mut vec![section.clone()], false, &mut found);
            for path in found {
                if let [s, e, ..] = path.as_slice() {
                    if s == "events" {
                        events.push(e.clone());
                    }
                }
                let words = place_words(doc, &path);
                if !out.contains(&words) {
                    out.push(words);
                }
            }
        }
    }
    // An event that is a chapter is worth knowing as one.
    for doc in docs {
        for (arc, def) in doc.get("arcs").and_then(Node::as_map).unwrap_or(&[]) {
            let steps = def.get("steps").and_then(Node::as_seq).unwrap_or(&[]);
            for event in &events {
                if steps.iter().any(|s| s.as_str() == Some(event)) {
                    out.push(format!("'{event}' is a chapter of '{arc}'"));
                }
            }
        }
    }
    out
}

// --- The engine's half -----------------------------------------------------------------------
//
// What the *Campaign* page asks of the rules, for the mission as it stands in the editor.

pub use super::ready::{Journey, Suggestion};

/// What `ready:` should ask for this mission, by the rules as they are saved.
pub fn suggest_ready(rules: &Ruleset, id: &str) -> Vec<Suggestion> {
    super::ready::suggest(rules, id)
}

/// How long the approach of this mission takes, for the player to see the warning there is;
/// `None` where nothing flies, or the map does not tell.
pub fn journey_of(rules: &Ruleset, mission: &Node) -> Option<Journey> {
    // (No `approach:` is an approach with everything left out.)
    let none = Node { value: Value::Map(Vec::new()), line: 0 };
    super::ready::journey(rules, node(mission, &["offer", "approach"]).unwrap_or(&none))
}

/// The journey in words: how long the enemy is under way, and how long fighters need.
pub fn journey_words(j: &Journey) -> String {
    let span = |a: f32, b: f32| {
        let (a, b) = (a.round().max(1.0), b.round().max(1.0));
        if a == b {
            format!("{a:.0}")
        } else {
            format!("{a:.0} to {b:.0}")
        }
    };
    let way = format!("It is under way for {} hours.", span(j.shortest, j.longest));
    match j.fighters {
        Some([a, b]) if b >= 0.5 => format!("{way} Fighters from the first base need {}.", span(a, b)),
        Some(_) => format!("{way} It comes to the first base itself."),
        None => way,
    }
}

/// The changes that write the suggested lines into `ready:`. Names are added to those there
/// are; a number is only ever raised.
pub fn take_suggestions(mission: &Node, suggestions: &[Suggestion]) -> Vec<Change> {
    let mut changes = Vec::new();
    for key in [Key::Research, Key::Items] {
        let mut names = list(mission, key);
        let had = names.len();
        for s in suggestions.iter().filter(|s| key.path().last() == Some(&s.key.as_str())) {
            if !names.contains(&s.value) {
                names.push(s.value.clone());
            }
        }
        if names.len() > had && !locked(mission, key) {
            changes.push(change(key.path(), Some(seq(names.iter().map(|n| plain(n)).collect()))));
        }
    }
    for key in [Key::Craft, Key::Pilots, Key::Tech] {
        let now = text(mission, key).and_then(|t| t.parse::<u32>().ok()).unwrap_or(0);
        let proposed = suggestions.iter().filter(|s| key.path().last() == Some(&s.key.as_str()));
        if let Some(n) = proposed.filter_map(|s| s.value.parse::<u32>().ok()).max().filter(|n| *n > now) {
            if !locked(mission, key) {
                changes.push(change(key.path(), Some(plain(&n.to_string()))));
            }
        }
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    fn mission(offer: &str) -> Node {
        yaml::parse(&format!("name: Lamplighter\n{offer}")).unwrap()
    }

    fn lists() -> Lists {
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        Lists {
            factions: vec![pair("dominion", "the Dominion")],
            stars: vec![pair("umbra", "Umbra")],
            places: vec![pair("science_station", "Science station")],
            topics: vec![pair("heat_ray", "Heat ray")],
            items: vec![pair("nova_bomb", "Nova Bomb")],
            arcs: vec![("serial".into(), vec!["ch01".into(), "offer_lamp".into(), "ch02".into()])],
            campaign: true,
            vocabulary: Vocabulary {
                campaign: true,
                names: vec!["ch01".into(), "dominion".into()],
                kinds: vec![(Named::Faction, vec!["dominion".into()])],
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// The path and the words of each change, for short comparisons.
    fn said(changes: &[Change]) -> Vec<(String, String)> {
        let words = |n: &Node| match &n.value {
            Value::Seq(s) => {
                let items: Vec<&str> = s.iter().filter_map(Node::as_str).collect();
                format!("[{}]", items.join(", "))
            }
            _ => n.as_str().unwrap_or("?").to_string(),
        };
        changes.iter().map(|(p, v)| (p.join("."), v.as_ref().map_or("-".into(), words))).collect()
    }

    fn one(offer: &str, key: Key, typed: &str) -> Result<Vec<(String, String)>, String> {
        set(&mission(offer), "lamp", &lists(), key, typed).map(|c| said(&c))
    }

    fn pair(path: &str, value: &str) -> (String, String) {
        (path.to_string(), value.to_string())
    }

    const CONTACT: &str =
        "offer: {by: contact, every: 9d, chance: 35%, months: [2, 99], approach: {jumps: 3, speed: 180}}";

    #[test]
    fn values_are_read_as_the_boxes_show_them() {
        let m = mission(
            "offer:\n  by: chapter\n  months: [2, 5]\n  card: \"Title | the text\"\n  ready:\n    research: [heat_ray, b]\n",
        );
        assert_eq!(way(&m), Ok(Some(By::Chapter)));
        for (key, words) in [
            (Key::FromMonth, "2"),
            (Key::ToMonth, "5"),
            (Key::CardTitle, "Title"),
            (Key::CardText, "the text"),
            (Key::Research, "heat_ray, b"),
        ] {
            assert_eq!(text(&m, key).as_deref(), Some(words), "{key:?}");
        }
        assert_eq!(text(&m, Key::Every), None);
        assert_eq!(way(&mission("")), Ok(None));
        for odd in ["offer: {by: attack}", "offer: yes", "offer: {every: 3d}"] {
            assert!(way(&mission(odd)).is_err(), "{odd}");
        }
        let odd = mission("offer: {by: contact, every: {per_level: [1d, 2d]}, months: 3}");
        assert!(locked(&odd, Key::Every) && locked(&odd, Key::FromMonth) && !locked(&odd, Key::Chance));
    }

    #[test]
    fn typed_values_become_the_files_words_and_defaults_are_not_written() {
        assert_eq!(one(CONTACT, Key::Every, "5"), Ok(vec![pair("offer.every", "5d")]));
        assert_eq!(one(CONTACT, Key::Every, "9d"), Ok(vec![pair("offer.every", "-")]));
        assert_eq!(one(CONTACT, Key::Every, "216h"), Ok(vec![pair("offer.every", "-")]));
        assert_eq!(one(CONTACT, Key::Chance, "20"), Ok(vec![pair("offer.chance", "20%")]));
        assert_eq!(one(CONTACT, Key::Chance, "35%"), Ok(vec![pair("offer.chance", "-")]));
        assert_eq!(one(CONTACT, Key::ToMonth, "8"), Ok(vec![pair("offer.months", "[2, 8]")]));
        assert_eq!(one(CONTACT, Key::FromMonth, ""), Ok(vec![pair("offer.months", "-")]));
        assert_eq!(one(CONTACT, Key::Speed, "600"), Ok(vec![pair("offer.approach.speed", "-")]));
        assert_eq!(one(CONTACT, Key::Known, "no"), Ok(vec![pair("offer.approach.known", "-")]));
        assert_eq!(one(CONTACT, Key::Strikes, "yes"), Ok(vec![pair("offer.approach.strikes", "-")]));
        assert_eq!(one(CONTACT, Key::Name, "Lamplighter"), Ok(vec![pair("offer.approach.name", "-")]));
        assert_eq!(one(CONTACT, Key::EnRoute, "lamp"), Ok(vec![pair("offer.approach.en_route", "-")]));
        assert_eq!(one(CONTACT, Key::To, "base"), Ok(vec![pair("offer.approach.to", "-")]));
        assert_eq!(one(CONTACT, Key::Craft, "0"), Ok(vec![pair("offer.ready.craft", "-")]));
        assert_eq!(one(CONTACT, Key::Rest, "3"), Ok(vec![pair("offer.after.rest", "-")]));
        assert_eq!(one(CONTACT, Key::Rest, "0"), Ok(vec![pair("offer.after.rest", "0d")]));
        assert_eq!(one(CONTACT, Key::Lost, "never"), Ok(vec![pair("offer.after.lost", "never")]));
        assert_eq!(one(CONTACT, Key::Lost, "again"), Ok(vec![pair("offer.after.lost", "-")]));
        assert_eq!(
            one(CONTACT, Key::From, "dominion"),
            Ok(vec![pair("offer.approach.jumps", "-"), pair("offer.approach.from", "dominion")])
        );
        assert_eq!(one(CONTACT, Key::From, "anywhere"), Ok(vec![pair("offer.approach.from", "-")]));
        assert_eq!(one("offer: {by: chapter}", Key::Arc, "serial"), Ok(vec![pair("offer.arc", "-")]));
        assert_eq!(one("offer: {by: chapter}", Key::Behind, "the last"), Ok(vec![pair("offer.behind", "-")]));
        let card = "offer: {by: message, card: \"Old | words\"}";
        assert_eq!(one(card, Key::CardTitle, "New"), Ok(vec![pair("offer.card", "New | words")]));
        assert_eq!(one(card, Key::CardText, ""), Ok(vec![pair("offer.card", "Old")]));
    }

    #[test]
    fn what_cannot_be_is_refused() {
        for (key, typed) in [
            (Key::Every, "soon"),
            (Key::Every, "0"),
            (Key::Chance, "150%"),
            (Key::Chance, "0"),
            (Key::ToMonth, "1"),
            (Key::Speed, "-3"),
            (Key::Jumps, "1.5"),
            (Key::Requires, "fired(nobody) > 0"),
            (Key::Stays, "3d"),
            (Key::CardTitle, "x"),
        ] {
            assert!(one(CONTACT, key, typed).is_err(), "{key:?} {typed}");
        }
        assert!(one("offer: {by: place, approach: {stays: 6d}}", Key::Stays, "").is_err());
        assert!(one("offer: {by: message}", Key::CardText, "a | b").is_err());
        assert!(one("", Key::Every, "3d").is_err(), "nothing is offered yet");
        assert!(one(CONTACT, Key::Requires, "fired(ch01) >= 1 and relation(dominion) > -10").is_ok());
    }

    #[test]
    fn another_way_keeps_what_fits_and_says_what_it_drops() {
        let m = mission(CONTACT);
        let (changes, dropped) = change_way(&m, Some(By::Place));
        assert_eq!(dropped, ["or jumps away: 3", "Speed: 180"]);
        assert_eq!(
            said(&changes),
            [
                pair("offer.by", "place"),
                pair("offer.approach.jumps", "-"),
                pair("offer.approach.speed", "-"),
                pair("offer.approach.stays", "6d"),
            ]
        );
        let (changes, dropped) = change_way(&m, Some(By::Chapter));
        assert_eq!(dropped.len(), 4, "{dropped:?}");
        assert!(said(&changes).contains(&pair("offer.every", "-")));
        assert!(!said(&changes).iter().any(|c| c.0 == "offer.months"), "months fit every way");
        let (changes, dropped) = change_way(&m, None);
        assert_eq!(said(&changes), [pair("offer", "-")]);
        assert_eq!(dropped.len(), 5, "an end of month 99 is no value to miss: {dropped:?}");
        assert_eq!(change_way(&mission(""), Some(By::Message)).1, Vec::<String>::new());
    }

    /// A value equal to its default is not written, so the page's defaults must be the engine's.
    #[test]
    fn the_defaults_are_the_engines() {
        use crate::content::offers::{After, CHANCE, EVERY, SPEED};
        let m = mission("offer: {by: contact}");
        let usual = |key| default_of(key, By::Contact, &lists(), &m, "lamp").unwrap();
        let hours = |key| quantity(&usual(key), Unit::Time).unwrap() / 3600.0;
        let after = After::default();
        assert_eq!((hours(Key::Every), hours(Key::Rest)), (EVERY, after.rest));
        assert!((quantity(&usual(Key::Chance), Unit::Fraction).unwrap() - CHANCE).abs() < 1e-6);
        assert_eq!(usual(Key::Speed).parse::<f32>().unwrap(), SPEED);
        assert_eq!((usual(Key::Lost) == "again", usual(Key::Won) == "again"), (after.lost, after.won));
    }

    #[test]
    fn the_journey_is_told_in_words() {
        let j = |s, l, f| journey_words(&Journey { shortest: s, longest: l, fighters: f });
        assert_eq!(j(5.2, 5.4, None), "It is under way for 5 hours.");
        let both = "It is under way for 5 to 9 hours. Fighters from the first base need 3 to 4.";
        assert_eq!(j(5.0, 9.0, Some([3.0, 4.0])), both);
        assert!(j(5.0, 5.0, Some([0.0, 0.0])).ends_with("the first base itself."));
    }

    #[test]
    fn every_key_belongs_somewhere_and_has_its_words() {
        for key in KEYS {
            assert!(WAYS.iter().filter_map(|w| w.0).any(|by| key.applies(by)), "{key:?}");
            assert!(!key.label().is_empty() && !key.help().is_empty() && key.path()[0] == "offer");
        }
    }

    #[test]
    fn the_summary_says_it_in_plain_words() {
        let m = mission(
            "offer: {by: contact, every: 9d, chance: 35%, months: [2, 99], ready: {research: [heat_ray], craft: 2}, \
             after: {lost: again, won: never, rest: 3d}, approach: {faction: dominion, jumps: 3, to: science_station}}",
        );
        assert_eq!(
            summary(&m, "lamp", &lists()),
            "About every 9 days, one time in three, from the third month: 'Lamplighter' of the Dominion sets out from \
             3 jumps away for a place of the kind 'Science station'. It waits until the player has Heat ray \
             researched, 2 fighters. Lost or missed, it may come again. Won, it does not come back. At least 3 days \
             pass before it is offered again."
        );
        let tempo = Lists { tempo: true, ..lists() };
        assert!(summary(&m, "lamp", &tempo).contains("plans each month, drawn with weight 35%"));
        for (offer, part) in [
            ("offer: {by: place, approach: {to: umbra, stays: 6d}}", "is at Umbra for 6 days"),
            ("offer: {by: message, waits: yes}", "waits at the base until flown"),
            ("offer: {by: chapter, behind: ch01}", "a chapter of the story 'serial', after 'ch01'"),
            ("", "does not offer"),
        ] {
            let s = summary(&mission(offer), "lamp", &lists());
            assert!(s.contains(part), "{offer}: {s}");
        }
    }

    #[test]
    fn the_lists_leave_out_the_missions_own_chapter() {
        let m = mission("offer: {by: chapter}");
        let words: Vec<String> = lists().options(&m, "lamp", Key::Behind).into_iter().map(|p| p.0).collect();
        assert_eq!(words, ["the last", "ch01", "ch02"]);
        assert_eq!(lists().options(&m, "lamp", Key::Lost).len(), 2);
        assert_eq!(lists().options(&m, "lamp", Key::Won).len(), 1, "a chapter that was won is over");
    }

    #[test]
    fn the_campaigns_own_naming_of_a_mission_is_found() {
        let docs: Vec<Node> = [
            "raids: {r: {name: Scouts, mission: lamp, en_route: lamp}}\nlogistics: {survey_mission: lamp}",
            "events: {ch01: {do: [\"card(x)\", \"mission(lamp)\"]}}\narcs: {serial: {steps: [ch01]}}",
            "visitors: {missions: {convoy: lamp}}\nitems: {lamp: {shows: lamp}}\nmissions: {other: {ambush: lamp}}",
        ]
        .iter()
        .map(|t| yaml::parse(t).unwrap())
        .collect();
        assert_eq!(
            named_in(&docs, "lamp"),
            [
                "the raid 'Scouts' (mission)",
                "the raid 'Scouts' (en_route)",
                "logistics.survey_mission",
                "the event 'ch01'",
                "visitors.missions.convoy",
                "'ch01' is a chapter of 'serial'",
            ]
        );
        assert!(named_in(&docs, "nobody").is_empty());
    }

    #[test]
    fn suggestions_add_names_and_only_raise_numbers() {
        let m = mission("offer: {by: contact, ready: {research: [a], craft: 3}}");
        let s = |key: &str, value: &str| Suggestion { key: key.into(), value: value.into(), why: String::new() };
        let all = [s("research", "a"), s("research", "b"), s("craft", "2"), s("pilots", "2"), s("items", "bomb")];
        assert_eq!(
            said(&take_suggestions(&m, &all)),
            [
                pair("offer.ready.research", "[a, b]"),
                pair("offer.ready.items", "[bomb]"),
                pair("offer.ready.pilots", "2")
            ]
        );
        assert!(take_suggestions(&m, &[]).is_empty());
    }
}
