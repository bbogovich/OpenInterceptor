//! # Relations that are more than a number: pirates, allies and invitations (data)
//!
//! `relations:` gives every faction a standing with the player, -100 to 100, which the player
//! sees as a **reputation** of 0 to 100 % ([`reputation`]). By itself a standing only decides
//! who is an enemy. This module holds five optional parts that make more of it, each for the
//! factions it names. A campaign that writes none of them plays exactly as it did before.
//!
//! ```yaml
//! relations:
//!   returns: {raiders: {to: -70, by: 3}}                   # they forget what you did for them
//!   raiding: {raiders: {least: 35%, ambush: 15%}}          # they raid you whatever they think of you
//!   allies: {raiders: {above: 80%, against: dominion, chance: 10%, class: hotrod, count: 3}}
//!   invites: {raiders: {above: 80%, chance: 8%, site: joint_site, freighter: joint_freighters}}
//!   pacts: {raiders: {since: gateway_fallen, help: 35%}}   # from then on they are allies, for good
//! ```
//!
//! Here is only what is written in the files and what can be worked out from it alone. What a
//! campaign does with it is in [`crate::campaign::relations`].

use super::schema::{f, Field, Get, Ty, Unit};
use crate::formats::yaml::Node;

/// A standing (-100..100) as the player sees it: 0 to 100 %, 50 neutral.
pub fn reputation(standing: f32) -> f32 {
    (standing + 100.0) * 0.5
}

/// The standing at which the player sees the reputation `share` (0..1).
fn standing_at(share: f32) -> f32 {
    share * 200.0 - 100.0
}

/// `relations.returns.<faction>`: where its standing goes when nothing happens.
#[derive(Debug, Clone, PartialEq)]
pub struct Returns {
    pub faction: String,
    /// The standing it falls (or rises) back to, instead of 0.
    pub to: f32,
    /// How far each month.
    pub by: f32,
}

/// `relations.raiding.<faction>`: it never stops raiding the player.
#[derive(Debug, Clone, PartialEq)]
pub struct Raiding {
    pub faction: String,
    /// The share of its raids that still come at the best standing.
    pub least: f32,
    /// The same for its ambushes.
    pub ambush: f32,
}

/// `relations.allies.<faction>`: it may send help into a battle with somebody else.
#[derive(Debug, Clone, PartialEq)]
pub struct Ally {
    pub faction: String,
    /// The standing it takes.
    pub above: f32,
    /// Who the battle must be with.
    pub against: String,
    /// How likely it is in such a battle.
    pub chance: f32,
    /// What it sends, and how many.
    pub class: String,
    pub count: [u32; 2],
    /// Seconds from the start of the battle until they jump in.
    pub arrive: f32,
    /// What they say then, and the voice that says it.
    pub line: Option<String>,
    pub speaker: Option<String>,
}

/// `relations.invites.<faction>`: it asks the player to come along on a raid.
#[derive(Debug, Clone, PartialEq)]
pub struct Invite {
    pub faction: String,
    /// The standing it takes.
    pub above: f32,
    /// How often it is thought of (hours), and how likely it is then.
    pub every: f32,
    pub chance: f32,
    /// Hours of peace after one, and how long one stands.
    pub rest: f32,
    pub stands: f32,
    /// What saying no and saying yes do to the standing with them.
    pub refused: f32,
    pub accepted: f32,
    /// What saying yes does to the standing with everybody else, and with the victim.
    pub others: f32,
    pub victim: f32,
    /// The loot: how much of what the victim has there is taken, how much of that is the
    /// player's, and the most money found.
    pub takes: f32,
    pub share: f32,
    pub purse: f32,
    /// Hours until the player's share of the goods is brought to a base.
    pub delivery: f32,
    /// Hours until a raid flown together is forgotten (`joint_raids` counts down to 0).
    pub fades: f32,
    /// The missions flown against a site and against a freighter; at least one.
    pub site: Option<String>,
    pub freighter: Option<String>,
    /// What stands for a site in its battle: facility type → class. A type not in it is shown as
    /// what it is when the player defends it (its `hub`).
    pub sites: Vec<(String, String)>,
    /// The words: see [`InviteWords`].
    pub words: InviteWords,
}

/// What the player reads. `{victim}`, `{target}`, `{system}` and `{base}` stand for names.
#[derive(Debug, Clone, PartialEq)]
pub struct InviteWords {
    pub title: String,
    /// The invitation, for a site and for a freighter.
    pub to_site: String,
    pub to_freighter: String,
    /// The two answers.
    pub join: String,
    pub refuse: String,
    /// The day it lapsed, and why nothing came of it.
    pub lapsed: String,
    /// The Senate's view of it; `{less}` is what the next payments lose.
    pub paid_less: String,
    /// What was won; `{loot}` lists it.
    pub loot: String,
}

/// `relations.pacts.<faction>`: once a flag is set, it is the player's ally for good.
#[derive(Debug, Clone, PartialEq)]
pub struct Pact {
    pub faction: String,
    /// The flag it begins with.
    pub since: String,
    /// The standing it has from then on, whatever happens.
    pub standing: f32,
    /// How likely its help in a battle is then, instead of its `allies.chance`.
    pub help: Option<f32>,
    /// Who flies in its place where a mission has it among the player's enemies.
    pub instead: Option<StandsIn>,
}

/// `pacts.<faction>.instead`: another faction takes the places of this one in battles.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StandsIn {
    /// Whose places (the faction of the pact).
    pub of: String,
    /// Who takes them.
    pub by: String,
    /// Ship class -> the class that comes for it. Others keep their craft and change sides.
    pub classes: Vec<(String, String)>,
}

/// The five optional parts of `relations:`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ties {
    pub returns: Vec<Returns>,
    pub raiding: Vec<Raiding>,
    pub allies: Vec<Ally>,
    pub invites: Vec<Invite>,
    pub pacts: Vec<Pact>,
}

impl Ties {
    /// Every text the player may read, so that loading can put the pack's own language in place of
    /// `@keys`. (`impl Iterator` hides the long type that `flat_map` makes.)
    pub fn texts_mut(&mut self) -> impl Iterator<Item = &mut String> {
        // Destructuring lends every field out on its own, which one `&mut w` could not.
        let words = self.invites.iter_mut().flat_map(|i| {
            let InviteWords { title, to_site, to_freighter, join, refuse, lapsed, paid_less, loot } = &mut i.words;
            [title, to_site, to_freighter, join, refuse, lapsed, paid_less, loot]
        });
        words.chain(self.allies.iter_mut().filter_map(|a| a.line.as_mut()))
    }

    /// Reads them from the `relations:` node `g`; what is wrong goes to `errors`.
    pub fn read(g: Get, errors: &mut Vec<String>) -> Ties {
        let share = |g: Get, k: &str, d: f32| g.qty(k, Unit::Fraction).unwrap_or(d).clamp(0.0, 1.0);
        let hours = |g: Get, k: &str, d: f32| g.qty(k, Unit::Time).map_or(d, |s| s / 3600.0).max(0.0);
        let text = |g: Get, k: &str, d: &str| g.str(k).unwrap_or(d).to_string();
        let name = |g: Get, k: &str| g.str(k).map(str::to_string);
        let returns = g.map("returns").iter().map(|(faction, n)| {
            let g = Get(n);
            Returns {
                faction: faction.clone(),
                to: g.num("to").unwrap_or(0.0).clamp(-100.0, 100.0),
                by: g.num("by").unwrap_or(2.0).max(0.0),
            }
        });
        let raiding = g.map("raiding").iter().map(|(faction, n)| {
            let least = share(Get(n), "least", 0.35);
            Raiding { faction: faction.clone(), least, ambush: share(Get(n), "ambush", least) }
        });
        let mut allies = Vec::new();
        for (faction, n) in g.map("allies") {
            let g = Get(n);
            let (Some(against), Some(class)) = (name(g, "against"), name(g, "class")) else {
                errors.push(format!("relations.allies.{faction}: it needs `against:` and `class:`"));
                continue;
            };
            // `count: 3` or `count: [2, 4]`.
            let count = g.nums("count").filter(|v| v.len() == 2).map(|v| [v[0], v[1]]);
            let count = count.or(g.num("count").map(|n| [n, n])).unwrap_or([2.0, 2.0]).map(|n| n.max(1.0) as u32);
            allies.push(Ally {
                faction: faction.clone(),
                above: standing_at(share(g, "above", 0.8)),
                against,
                chance: share(g, "chance", 0.1),
                class,
                count: [count[0].min(count[1]), count[0].max(count[1])],
                arrive: g.qty("arrive", Unit::Time).unwrap_or(60.0).max(0.0),
                line: name(g, "line"),
                speaker: name(g, "speaker"),
            });
        }
        let mut invites = Vec::new();
        for (faction, n) in g.map("invites") {
            let g = Get(n);
            let (site, freighter) = (name(g, "site"), name(g, "freighter"));
            if site.is_none() && freighter.is_none() {
                errors.push(format!("relations.invites.{faction}: it needs a mission: `site:` or `freighter:`"));
                continue;
            }
            // (A node of its own, so that one without `words:` still has its defaults.)
            let empty = Node::null(0);
            let w = Get(g.node("words").unwrap_or(&empty));
            invites.push(Invite {
                faction: faction.clone(),
                above: standing_at(share(g, "above", 0.8)),
                every: hours(g, "every", 24.0).max(1.0),
                chance: share(g, "chance", 0.08),
                rest: hours(g, "rest", 168.0),
                stands: hours(g, "stands", 24.0).max(1.0),
                refused: g.num("refused").unwrap_or(-10.0),
                accepted: g.num("accepted").unwrap_or(10.0),
                others: g.num("others").unwrap_or(-12.0),
                victim: g.num("victim").unwrap_or(-25.0),
                takes: share(g, "takes", 0.6),
                share: share(g, "share", 0.5),
                purse: g.num("purse").unwrap_or(150_000.0).max(0.0),
                delivery: hours(g, "delivery", 24.0),
                fades: hours(g, "fades", 2160.0).max(1.0),
                site,
                freighter,
                sites: g.map("sites").iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect(),
                words: InviteWords {
                    title: text(w, "title", "An invitation"),
                    to_site: text(w, "to_site", "Fly with us against {target} of {victim} at {system}."),
                    to_freighter: text(w, "to_freighter", "Fly with us against {target} of {victim}."),
                    join: text(w, "join", "Fly with them"),
                    refuse: text(w, "refuse", "Refuse"),
                    lapsed: text(w, "lapsed", "The invitation has lapsed."),
                    paid_less: text(w, "paid_less", "The next payment will be {less} less."),
                    loot: text(w, "loot", "Your share: {loot}."),
                },
            });
        }
        let mut pacts = Vec::new();
        for (faction, n) in g.map("pacts") {
            let g = Get(n);
            let Some(since) = name(g, "since") else {
                errors.push(format!("relations.pacts.{faction}: it needs `since:`, the flag it begins with"));
                continue;
            };
            let classes = g.map("classes").iter();
            let classes = classes.filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect();
            pacts.push(Pact {
                faction: faction.clone(),
                since,
                standing: standing_at(share(g, "reputation", 1.0)),
                help: g.qty("help", Unit::Fraction).map(|h| h.clamp(0.0, 1.0)),
                instead: name(g, "instead").map(|by| StandsIn { of: faction.clone(), by, classes }),
            });
        }
        Ties { returns: returns.collect(), raiding: raiding.collect(), allies, invites, pacts }
    }

    /// Where `faction`'s standing returns to, if it has a place of its own.
    pub fn returns_to(&self, faction: &str) -> Option<&Returns> {
        self.returns.iter().find(|r| r.faction == faction)
    }

    /// How `faction` goes on raiding, if it does so whatever its standing.
    pub fn raids_on(&self, faction: &str) -> Option<&Raiding> {
        self.raiding.iter().find(|r| r.faction == faction)
    }
}

impl Raiding {
    /// The share of its raids that come at `standing`: all of them up to `hostile`, where the
    /// hostile stance ends, and from there evenly down to `least` (or `ambush`) at 100.
    pub fn share(&self, standing: f32, hostile: f32, ambush: bool) -> f32 {
        let least = if ambush { self.ambush } else { self.least };
        let way = ((standing - hostile) / (100.0 - hostile).max(1.0)).clamp(0.0, 1.0);
        1.0 - way * (1.0 - least)
    }
}

/// The schema of the five parts, for `relations:`.
pub fn fields() -> Vec<Field> {
    let dict = |fields: Vec<Field>| Ty::Dict(Box::new(Ty::Struct(fields)));
    let share = || Ty::Qty(Unit::Fraction);
    let time = || Ty::Qty(Unit::Time);
    vec![
        f(
            "returns",
            dict(vec![
                f("to", Ty::Num, "the standing it goes back to (0)"),
                f("by", Ty::Num, "how far each month (2)"),
            ]),
            "faction: its standing goes back there by itself, instead of drifting to 0",
        ),
        f(
            "raiding",
            dict(vec![
                f("least", share(), "how many of its raids still come at the best standing (35%)"),
                f("ambush", share(), "the same for its ambushes (as least)"),
            ]),
            "faction: it raids the player whatever its stance, less often the better the standing",
        ),
        f(
            "allies",
            dict(vec![
                f("above", share(), "the reputation it takes (80%)"),
                f("against", Ty::Name, "the faction the battle must be with"),
                f("chance", share(), "how likely help is in such a battle (10%)"),
                f("class", Ty::Name, "the ship class that comes"),
                f("count", Ty::Either(Box::new(Ty::Num), Box::new(Ty::Numbers(2))), "how many, or [min, max] (2)"),
                f("arrive", time(), "how long after the start they jump in (60s)"),
                f("line", Ty::Text, "what they say on the radio then"),
                f("speaker", Ty::Name, "the voice set that says it"),
            ]),
            "faction: it may send a few ships into the player's battles with another one",
        ),
        f(
            "pacts",
            dict(vec![
                f("since", Ty::Name, "the flag it begins with"),
                f("reputation", share(), "its reputation from then on, whatever happens (100%)"),
                f("help", share(), "how likely its help in a battle is then (its allies.chance)"),
                f("instead", Ty::Name, "the faction that takes its places among the enemies in missions"),
                f("classes", Ty::Dict(Box::new(Ty::Name)), "ship class: the class that comes for it then"),
            ]),
            "faction: once a flag is set it is the player's ally for good, and neither raids nor invites to raids",
        ),
        f(
            "invites",
            dict(vec![
                f("above", share(), "the reputation it takes (80%)"),
                f("every", time(), "how often it is rolled for (1d)"),
                f("chance", share(), "how likely an invitation is then (8%)"),
                f("rest", time(), "the least time between two (7d)"),
                f("stands", time(), "how long one stands (24h)"),
                f("refused", Ty::Num, "refusing: the change of standing with them (-10)"),
                f("accepted", Ty::Num, "accepting: the same (10)"),
                f("others", Ty::Num, "accepting: the change of standing with every other faction (-12)"),
                f("victim", Ty::Num, "accepting: the change of standing with the victim, instead (-25)"),
                f("takes", share(), "how much of what the victim has there is taken (60%)"),
                f("share", share(), "how much of the loot is the player's (50%)"),
                f("purse", Ty::Num, "the most money there is to take (150000)"),
                f("delivery", time(), "how long the player's goods take to a base (24h)"),
                f("fades", time(), "how long the query joint_raids remembers a raid (90d)"),
                f("site", Ty::Name, "the mission against a corporation's site; its first priority role is the site"),
                f("sites", Ty::Dict(Box::new(Ty::Name)), "facility type: the class that stands for it there (its hub)"),
                f(
                    "freighter",
                    Ty::Name,
                    "the mission against a corporation's freighter; its cargo role is the freighter",
                ),
                f(
                    "words",
                    Ty::Struct(vec![
                        f("title", Ty::Text, "the title of the prompt"),
                        f("to_site", Ty::Text, "the invitation against a site ({victim}, {target}, {system})"),
                        f(
                            "to_freighter",
                            Ty::Text,
                            "the invitation against a freighter ({victim}, {target}, {system})",
                        ),
                        f("join", Ty::Text, "the button that accepts"),
                        f("refuse", Ty::Text, "the button that refuses"),
                        f("lapsed", Ty::Text, "the message when nothing came of it"),
                        f("paid_less", Ty::Text, "the message when the raid lowers the incomes ({less})"),
                        f("loot", Ty::Text, "the message with the player's share ({loot}, {base})"),
                    ]),
                    "what the player reads",
                ),
            ]),
            "faction: now and then it invites the player to raid a corporation with it",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (Ties, Vec<String>) {
        let node = crate::formats::yaml::parse(text).unwrap();
        let mut errors = Vec::new();
        (Ties::read(Get(&node), &mut errors), errors)
    }

    #[test]
    fn nothing_written_is_nothing_at_all() {
        assert_eq!(read("dynamic: true\n"), (Ties::default(), Vec::new()));
    }

    #[test]
    fn a_share_falls_evenly_from_the_hostile_bound() {
        let (t, errors) = read("raiding: {reds: {least: 35%, ambush: 15%}, blues: {least: 50%}}\n");
        assert!(errors.is_empty());
        let r = t.raids_on("reds").unwrap();
        assert_eq!((r.share(-100.0, -40.0, false), r.share(-40.0, -40.0, false)), (1.0, 1.0));
        assert!((r.share(30.0, -40.0, false) - 0.675).abs() < 1e-5, "half way");
        assert!((r.share(100.0, -40.0, false) - 0.35).abs() < 1e-5);
        assert!((r.share(100.0, -40.0, true) - 0.15).abs() < 1e-5);
        assert_eq!(t.raids_on("blues").unwrap().ambush, 0.5, "as its raids");
        assert!(t.raids_on("greens").is_none());
    }

    #[test]
    fn percentages_are_reputation_and_mistakes_are_told() {
        let (t, errors) = read(
            "allies: {reds: {above: 80%, against: blues, class: dart, count: [4, 2], arrive: 40s}, greens: {chance: 5%}}\ninvites: {reds: {site: s, others: -3}, blues: {}}\n",
        );
        let a = &t.allies[0];
        assert!((a.above - 60.0).abs() < 1e-3 && a.count == [2, 4] && a.arrive == 40.0);
        assert_eq!(reputation(a.above).round(), 80.0);
        let i = &t.invites[0];
        assert_eq!((i.others, i.victim, i.rest, i.fades), (-3.0, -25.0, 168.0, 2160.0));
        assert_eq!((t.allies.len(), t.invites.len(), errors.len()), (1, 1, 2), "{errors:?}");
    }
}
