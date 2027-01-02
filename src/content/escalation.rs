//! # Enemies that keep up with the player (data)
//!
//! The same pirates in the same craft are a danger to a rocket with blasters and none to one
//! with heat rays and a force field. Two pieces of data keep a campaign from running down:
//!
//! 1. **`escalation:`**, a strategy section, gives each faction it names a **rating**: how hard
//!    it tries, a plain number from 0 up. It is a sum of what the player knows, how long the
//!    campaign has gone on, how far its story has come, and how *easily* the last battles were
//!    won. All but the last can be worked out from the campaign as it is, so only the easy wins
//!    are remembered ([`crate::campaign::escalation`]).
//! 2. **`better:`**, a key of a ship class, says what its pilots turn up in instead once their
//!    faction's rating is high enough.
//!
//! ```yaml
//! escalation:
//!   raiders: {topics: {heat_rays: 1.5}, months: {each: 0.4, most: 3}, easy: {hull: 80%, win: 1}}
//! ships:
//!   hotrod: {better: [{class: tuned_rod, rating: [3, 99], chance: 20%, per_rating: 10%}]}
//! ```
//!
//! [`escalate`] puts the better craft into a mission before the battle begins. A mission whose
//! dice are thrown ([`MissionDef::settled`]) lists its craft one by one, so exchanging a name in
//! that list is all it takes: the craft that comes in is one of the new class from the start,
//! with its own hull, guns, pilot, voice and orders. The briefing, the battle and the sums of an
//! auto-resolved one all read the same list, so they agree.
//!
//! The lots here are a function of the battle's seed and the craft's name, not of a generator that
//! others share. So nothing else in the battle changes when a craft is exchanged, and a campaign
//! without these keys plays exactly as it did.

use super::mission::{MissionDef, RoleDef};
use super::rules::{FitContext, Ruleset, ShipClass, ShipClassId};
use super::scenario::AiRole;
use super::schema::{f, Field, Get, Ty, Unit};
use crate::formats::yaml::Node;

/// One entry of a class's `better:`.
#[derive(Debug, Clone, PartialEq)]
pub struct Better {
    pub class: ShipClassId,
    /// The ratings of its faction at which it comes, `[from, to]`.
    pub rating: [f32; 2],
    /// Its chance at the lowest of them, and what each point above that adds.
    pub chance: f32,
    pub per_rating: f32,
    /// Only once the player has researched this topic.
    pub topic: Option<String>,
    /// At most so many in one battle.
    pub most: Option<u32>,
    /// There is only one of it: once shot down or taken it never comes again.
    pub unique: bool,
}

impl Better {
    /// Reads one entry; `find` turns a class id into its index.
    pub fn parse(g: Get, find: impl Fn(&str) -> Option<ShipClassId>) -> Result<Better, String> {
        let id = g.str("class").ok_or("better: an entry needs `class:`")?;
        let share = |k: &str, d: f32| g.qty(k, Unit::Fraction).unwrap_or(d);
        Ok(Better {
            class: find(id).ok_or(format!("better: unknown class '{id}'"))?,
            rating: rating_range(g)?,
            chance: share("chance", 1.0),
            per_rating: share("per_rating", 0.0),
            topic: g.str("topic").map(str::to_string),
            most: g.num("most").map(|n| n.max(0.0) as u32),
            unique: g.bool("unique").unwrap_or(false),
        })
    }

    /// The chance (0 to 1) that a pilot of a faction with `rating` comes in this one.
    fn odds(&self, cx: &FitContext, rating: f32) -> f32 {
        let [from, to] = self.rating;
        if rating < from || rating > to || !self.topic.as_ref().is_none_or(|t| cx.knows(t)) {
            return 0.0;
        }
        // (Not written, `from` is minus infinity: then counted from 0.)
        (self.chance + self.per_rating * (rating - from.max(0.0))).clamp(0.0, 1.0)
    }
}

/// `rating: [from, to]` of a `better:` entry or a `fits:` layer; not written: any.
pub fn rating_range(g: Get) -> Result<[f32; 2], String> {
    if g.node("rating").is_none() {
        return Ok([f32::NEG_INFINITY, f32::INFINITY]);
    }
    let v = g.nums("rating").filter(|v| v.len() == 2 && v[0] <= v[1]).ok_or("rating: give [from, to]")?;
    Ok([v[0], v[1]])
}

/// Points that add up to a limit (`months: {each: 0.4, most: 3}`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Step {
    pub each: f32,
    /// No more than this in all.
    pub most: f32,
}

impl Step {
    fn read(g: Get, key: &str) -> Step {
        let Some(n) = g.node(key).map(Get) else { return Step::default() };
        Step { each: n.num("each").unwrap_or(0.0), most: n.num("most").unwrap_or(f32::INFINITY) }
    }

    /// The points for `n` of them.
    pub fn points(&self, n: f32) -> f32 {
        (self.each * n).min(self.most)
    }
}

/// What easy victories and defeats do (`easy:`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Easy {
    /// A battle was easily won if no craft was lost and the squadron came home with at least
    /// this much of its hulls, on average.
    pub hull: f32,
    /// One that was reckoned out instead of flown: if the odds were at least these.
    pub odds: f32,
    /// Points for such a victory, and points taken off for a battle lost or a craft lost.
    pub win: f32,
    pub lose: f32,
    /// The sum stays between these.
    pub least: f32,
    pub most: f32,
    /// How far it goes back towards 0 in a month.
    pub fades: f32,
}

impl Easy {
    /// What is left of `points` after `months`.
    pub fn faded(&self, points: f32, months: f32) -> f32 {
        let gone = self.fades * months.max(0.0);
        points.signum() * (points.abs() - gone).max(0.0)
    }
}

/// More craft in a battle than its mission asks for (`more: {from: 4, each: 0.3, most: 2}`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct More {
    /// Up to this rating nobody is added.
    pub from: f32,
    /// Craft for each point above it. What is left over a whole number is the chance of one more.
    pub each: f32,
    pub most: f32,
}

impl More {
    /// How many come on top at `rating`; `lot` (0 to 1) decides about the last one.
    pub fn craft(&self, rating: f32, lot: f32) -> usize {
        // (Adding the lot before cutting off the fraction: 1.3 becomes 2 for lots from 0.7 up.)
        (((rating - self.from) * self.each).clamp(0.0, self.most) + lot).floor() as usize
    }
}

/// How hard one faction tries (`escalation.<faction>`).
#[derive(Debug, Clone, PartialEq)]
pub struct Climb {
    pub faction: String,
    /// What it has from the start.
    pub start: f32,
    pub months: Step,
    /// Chapters of the story the player has behind them.
    pub chapters: Step,
    /// The rival's tech levels above the first.
    pub alien_tech: Step,
    /// What the player's knowledge is worth to it: topic → points.
    pub topics: Vec<(String, f32)>,
    /// The most all topics together count.
    pub topics_most: f32,
    /// Multiplies the sum of all these (not the easy wins).
    pub scale: f32,
    pub easy: Easy,
    /// More craft than the mission asks for.
    pub more: More,
    /// The share of its pilots who stay in their usual craft, however high the rating (0 to 1).
    pub keeps: f32,
    /// The highest rating there is.
    pub most: f32,
}

/// The `escalation:` section.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Escalation {
    pub factions: Vec<Climb>,
}

/// What a rating is made of, for [`Climb::rating`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Progress<'a> {
    pub months: f32,
    pub chapters: f32,
    /// The rival's tech level, 1 = the first.
    pub alien_tech: f32,
    pub topics: &'a [String],
    /// The points for easy victories, faded.
    pub easy: f32,
}

impl Climb {
    /// The rating: never below 0, never above `most`.
    pub fn rating(&self, p: Progress) -> f32 {
        let known = self.topics.iter().filter(|(t, _)| p.topics.iter().any(|k| k.eq_ignore_ascii_case(t)));
        let learnt = known.map(|(_, n)| n).sum::<f32>().min(self.topics_most);
        let sum = self.start
            + self.months.points(p.months)
            + self.chapters.points(p.chapters)
            + self.alien_tech.points((p.alien_tech - 1.0).max(0.0))
            + learnt;
        (sum * self.scale + p.easy).clamp(0.0, self.most)
    }
}

impl Escalation {
    /// Reads the section; `n` is its node.
    pub fn read(n: &Node) -> Escalation {
        let factions = n.as_map().unwrap_or(&[]).iter().map(|(faction, n)| {
            let g = Get(n);
            // (A node of its own, so that one without `easy:` still has the defaults.)
            let empty = Node::null(0);
            let e = Get(g.node("easy").unwrap_or(&empty));
            let num = |g: Get, k: &str, d: f32| g.num(k).unwrap_or(d);
            let topics = g.map("topics").iter().filter_map(|(t, n)| Some((t.clone(), n.as_str()?.parse().ok()?)));
            Climb {
                faction: faction.clone(),
                start: num(g, "start", 0.0),
                months: Step::read(g, "months"),
                chapters: Step::read(g, "chapters"),
                alien_tech: Step::read(g, "alien_tech"),
                topics: topics.collect(),
                topics_most: num(g, "topics_most", f32::INFINITY),
                scale: num(g, "scale", 1.0).max(0.0),
                easy: Easy {
                    hull: e.qty("hull", Unit::Fraction).unwrap_or(0.8),
                    odds: e.qty("odds", Unit::Fraction).unwrap_or(0.8),
                    win: num(e, "win", 1.0),
                    lose: num(e, "lose", 1.5),
                    least: num(e, "least", -2.0).min(0.0),
                    most: num(e, "most", 3.0).max(0.0),
                    fades: num(e, "fades", 0.5).max(0.0),
                },
                more: g.node("more").map(Get).map_or(More::default(), |m| More {
                    from: num(m, "from", 0.0),
                    each: num(m, "each", 0.0).max(0.0),
                    most: num(m, "most", 1.0).max(0.0),
                }),
                keeps: g.qty("keeps", Unit::Fraction).unwrap_or(0.0).clamp(0.0, 1.0),
                most: num(g, "most", 12.0).max(0.0),
            }
        });
        Escalation { factions: factions.collect() }
    }

    /// The rules for `faction`, if it has any.
    pub fn of(&self, faction: &str) -> Option<&Climb> {
        self.factions.iter().find(|c| c.faction == faction)
    }

    /// Names in it that nobody knows, as messages.
    pub fn check(&self, factions: &[String], topics: &[String], errors: &mut Vec<String>) {
        for c in &self.factions {
            if !factions.contains(&c.faction) {
                errors.push(format!("escalation: unknown faction '{}'", c.faction));
            }
            for (t, _) in c.topics.iter().filter(|(t, _)| !topics.contains(t)) {
                errors.push(format!("escalation.{}.topics: unknown topic '{t}'", c.faction));
            }
        }
    }
}

/// A lot from 0 to 1 that depends on `seed` and `name` alone (FNV-1a over the name's bytes, then
/// splitmix64 to spread the bits, so that `raiders.1` and `raiders.2` have nothing in common).
fn lot(seed: u64, name: &str) -> f32 {
    let h = name.bytes().fold(0xcbf2_9ce4_8422_2325 ^ seed, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    let mut z = h.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// What the pilot `name` of a faction with `rating` turns up in instead of `class`; `None`: in
/// what was expected. `there` counts the exchanged craft of the battle so far, for `most:`.
fn promoted(
    rules: &Ruleset,
    class: ShipClassId,
    cx: &FitContext,
    rating: f32,
    name: &str,
    there: &[(ShipClassId, u32)],
) -> Option<ShipClassId> {
    let odds = |b: &Better| {
        let here = there.iter().find(|(c, _)| *c == b.class).map_or(0, |(_, n)| *n);
        let full = b.most.is_some_and(|m| here >= m) || b.unique && here > 0;
        if full || b.unique && cx.gone.contains(&rules.ship(b.class).id) {
            return 0.0;
        }
        b.odds(cx, rating)
    };
    let list: Vec<(ShipClassId, f32)> = rules.ship(class).better.iter().map(|b| (b.class, odds(b))).collect();
    let sum: f32 = list.iter().map(|(_, o)| o).sum();
    if sum <= 0.0 {
        return None;
    }
    // Each has its chance as written; what is left over keeps the usual craft. Where they come to
    // more than the faction allows (`keeps:`; else 100 %), they share that much between them.
    let faction = &rules.faction(rules.ship(class).faction).id;
    let keeps = rules.strategy.as_ref().and_then(|s| s.escalation.of(faction)).map_or(0.0, |c| c.keeps);
    let allowed = 1.0 - keeps;
    if allowed <= 0.0 {
        return None;
    }
    let mut left = lot(cx.lot, name) * (sum / allowed).max(1.0);
    list.into_iter().find_map(|(c, o)| {
        left -= o;
        (left < 0.0).then_some(c)
    })
}

/// The places that faction `s.of` has among the enemies go to `s.by`, because the two sides have made
/// peace. A mission that says itself how the player (`me`) and that faction stand keeps its word.
fn stand_in(rules: &Ruleset, m: &mut MissionDef, s: &super::relations::StandsIn, me: Option<&str>) {
    if me.is_some_and(|me| m.says_hostile(me, &s.of).is_some()) {
        return;
    }
    for role in m.roles.iter_mut().filter(|r| r.ai == AiRole::Enemy && !r.protect) {
        let flies_for = |c: &String| match &role.faction {
            Some(f) => *f == s.of,
            None => rules.ship_id(c).is_some_and(|id| rules.faction(rules.ship(id).faction).id == s.of),
        };
        // (Asked before anything is changed, because the answer borrows the role.)
        if !role.classes.iter().any(flies_for) {
            continue;
        }
        for c in &mut role.classes {
            if let Some((_, other)) = s.classes.iter().find(|(from, _)| from == c) {
                *c = other.clone();
            }
        }
        role.faction = Some(s.by.clone());
    }
}

/// The mission `m` with the better craft in it that the player's enemies have by now. Only a
/// mission with its dice thrown can have any. Left as written are the player's side, neutrals,
/// roles with `as_written: yes`, and factions that have no rating in `cx`.
pub fn escalate(rules: &Ruleset, m: &MissionDef, cx: &FitContext) -> MissionDef {
    let mut m = m.clone();
    for s in &cx.stand_ins {
        stand_in(rules, &mut m, s, cx.against.as_deref());
    }
    if cx.ratings.is_empty() {
        return m;
    }
    let Some(me) = cx.against.as_deref().and_then(|f| rules.faction_id(f)) else { return m };
    // Who shoots at whom: the mission's own word first, then what the campaign's relations say,
    // then the factions' usual feelings.
    let foe = |m: &MissionDef, them: super::rules::FactionId| {
        let (mine, theirs) = (&rules.faction(me).id, &rules.faction(them).id);
        let here = m.says_hostile(mine, theirs);
        let stance = cx.stances.iter().find(|(f, _)| f == theirs).map(|(_, h)| *h);
        them != me && here.or(stance).unwrap_or_else(|| rules.hostile(me, them))
    };
    let ours_or_story =
        |role: &RoleDef| role.as_written || role.protect || role.ship.is_some() || role.ai != AiRole::Enemy;
    // Reinforcements first, so that they too may come in something better: they join the largest
    // band of everyday fighters, and never somebody who came alone.
    let side = |role: &RoleDef, c: ShipClassId| {
        role.faction.as_deref().and_then(|f| rules.faction_id(f)).unwrap_or(rules.ship(c).faction)
    };
    let mut joined: Vec<super::rules::FactionId> = Vec::new();
    let mut bands: Vec<usize> =
        (0..m.roles.len()).filter(|&r| m.roles[r].settled && m.roles[r].classes.len() > 1).collect();
    bands.sort_by_key(|&r| std::cmp::Reverse(m.roles[r].classes.len())); // (stable: the first of equals)
    for r in bands {
        let role = &m.roles[r];
        let first = rules.ship_id(&role.classes[0]);
        let Some(c) = first.filter(|&c| !ours_or_story(role) && !rules.ship(c).better.is_empty()) else { continue };
        let faction = side(role, c);
        if joined.contains(&faction) || !foe(&m, faction) {
            continue;
        }
        let id = &rules.faction(faction).id;
        let Some(rating) = cx.rating(id) else { continue };
        let climb = rules.strategy.as_ref().and_then(|s| s.escalation.of(id));
        let n = climb.map_or(0, |c| c.more.craft(rating, lot(cx.lot, &format!("more {id}"))));
        joined.push(faction);
        let role = &mut m.roles[r];
        let more: Vec<String> = role.classes.iter().cycle().take(n).cloned().collect();
        role.classes.extend(more);
        role.count = (role.classes.len() as u32, role.classes.len() as u32);
    }
    let mut there: Vec<(ShipClassId, u32)> = Vec::new();
    for r in 0..m.roles.len() {
        let role = &m.roles[r];
        if ours_or_story(role) {
            continue;
        }
        // A role that only a wave brings has still its choice of classes: so many lots are drawn
        // for it that the shares come out about right.
        let called = m.waves.iter().any(|w| w.role == r);
        let mut classes = role.classes.clone();
        if !role.settled {
            if !called || classes.is_empty() {
                continue;
            }
            classes = classes.iter().cycle().take(12_usize.next_multiple_of(classes.len())).cloned().collect();
        }
        let mut new = Vec::with_capacity(classes.len());
        let mut exchanged = false;
        for (k, id) in classes.iter().enumerate() {
            let better = rules.ship_id(id).and_then(|c| {
                let side = side(role, c);
                let rating = cx.rating(&rules.faction(side).id).filter(|_| foe(&m, side))?;
                let to = promoted(rules, c, cx, rating, &format!("{}.{}", role.name, k + 1), &there)?;
                // Whom a wave can call again from this list may come twice: not one of a kind.
                let one = rules.ship(c).better.iter().any(|b| b.class == to && (b.unique || b.most == Some(1)));
                (!(called && one)).then_some(to)
            });
            exchanged |= better.is_some();
            if let Some(b) = better {
                match there.iter_mut().find(|(c, _)| *c == b) {
                    Some((_, n)) => *n += 1,
                    None => there.push((b, 1)),
                }
            }
            new.push(better.map_or_else(|| id.clone(), |b| rules.ship(b).id.clone()));
        }
        // (Else the list stays as it was, and so do the dice thrown over it.)
        if exchanged {
            m.roles[r].classes = new;
        }
    }
    m
}

/// The class as craft `name` of a battle really carries it: with those of its `fits:` whose lot
/// falls out so. For battles that are reckoned out; a flown one draws its own lots
/// (`World::fit_ships`), from the same odds.
pub fn fitted(rules: &Ruleset, class: ShipClassId, cx: &FitContext, rating: f32, name: &str) -> ShipClass {
    let mut c = rules.ship(class).clone();
    for (k, layer) in rules.ship(class).fits.iter().enumerate() {
        if lot(cx.lot, &format!("{name}/{k}")) < layer.odds(cx, rules.difficulty, rating) {
            c.fit(layer);
        }
    }
    c
}

/// The schema of `better:`.
pub fn better_type() -> Ty {
    let share = || Ty::Qty(Unit::Fraction);
    Ty::List(Box::new(Ty::Struct(vec![
        f("class", Ty::Name, "the ship class they come in instead"),
        f("rating", Ty::Numbers(2), "the faction's rating (escalation:) at which they do, [from, to]"),
        f("chance", share(), "each craft's chance at the lowest of these ratings (100%)"),
        f("per_rating", share(), "added for each point of rating above it"),
        f("topic", Ty::Name, "only once the player has researched this topic"),
        f(
            "most",
            Ty::Num,
            "at most so many of it in one battle (where waves draw from a role: so many of its choices)",
        ),
        f("unique", Ty::Bool, "there is only one: shot down or taken, it never comes again (no)"),
    ])))
}

/// The schema of `escalation:`.
pub fn section() -> Field {
    let step = |of: &'static str| {
        Ty::Struct(vec![f("each", Ty::Num, of), f("most", Ty::Num, "no more than this in all (no limit)")])
    };
    let share = || Ty::Qty(Unit::Fraction);
    f(
        "escalation",
        Ty::Dict(Box::new(Ty::Struct(vec![
            f("start", Ty::Num, "its rating at the start (0)"),
            f("months", step("points for each month of the campaign"), "the longer it lasts"),
            f("chapters", step("points for each step of the story's arcs that is done"), "the further the story"),
            f("alien_tech", step("points for each of the rival's tech levels above the first"), "strategist.economy"),
            f("topics", Ty::Dict(Box::new(Ty::Num)), "what the player has researched: topic: points"),
            f("topics_most", Ty::Num, "the most the topics count together (no limit)"),
            f("scale", Ty::Num, "multiplies the sum of all these, e.g. per difficulty level (1)"),
            f(
                "easy",
                Ty::Struct(vec![
                    f(
                        "hull",
                        share(),
                        "easily won: nobody lost, and at least this much of the squadron's hulls left (80%)",
                    ),
                    f("odds", share(), "easily won without flying it: at least these odds (80%)"),
                    f("win", Ty::Num, "points for an easy victory (1)"),
                    f("lose", Ty::Num, "points taken off for a battle or a craft lost (1.5)"),
                    f("least", Ty::Num, "the sum of these goes no lower (-2)"),
                    f("most", Ty::Num, "and no higher (3)"),
                    f("fades", Ty::Num, "how far it goes back towards 0 in a month (0.5)"),
                ]),
                "how the last battles with it went",
            ),
            f(
                "more",
                Ty::Struct(vec![
                    f("from", Ty::Num, "up to this rating nobody is added (0)"),
                    f("each", Ty::Num, "craft for each point above it; a fraction is the chance of one more"),
                    f("most", Ty::Num, "at most so many (1)"),
                ]),
                "more craft in the largest band of a battle than its mission asks for",
            ),
            f("keeps", share(), "the share of its pilots who keep their usual craft at any rating (0%)"),
            f("most", Ty::Num, "the highest rating (12)"),
        ]))),
        "faction: how hard it tries, a rating that better: and fits: of its classes ask for",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml::parse;
    use crate::sim::test_support::rules;

    fn climb(text: &str) -> Climb {
        Escalation::read(&parse(text).unwrap()).factions.remove(0)
    }

    #[test]
    fn a_rating_adds_up_and_stays_within_its_bounds() {
        let c = climb("reds: {start: 1, months: {each: 0.5, most: 2}, chapters: {each: 1}, alien_tech: {each: 2}, topics: {rays: 1.5, fields: 1}, scale: 2, most: 20}\n");
        let topics = ["Rays".to_string(), "soup".to_string()];
        let p = Progress { months: 3.0, chapters: 2.0, alien_tech: 2.0, topics: &topics, easy: 0.0 };
        assert_eq!(c.rating(p), (1.0 + 1.5 + 2.0 + 2.0 + 1.5) * 2.0);
        assert_eq!(c.rating(Progress { months: 40.0, ..p }), (1.0 + 2.0 + 2.0 + 2.0 + 1.5) * 2.0, "months end");
        assert_eq!(c.rating(Progress { easy: 1.5, ..p }) - c.rating(p), 1.5, "easy wins are not scaled");
        assert_eq!(c.rating(Progress { chapters: 90.0, ..p }), 20.0);
        let none = Progress { alien_tech: 1.0, ..Default::default() };
        assert_eq!((c.rating(none), c.rating(Progress { easy: -9.0, ..none })), (2.0, 0.0));
        let capped = climb("reds: {topics: {a: 3, b: 3}, topics_most: 4}\n");
        let both = ["a".to_string(), "b".to_string()];
        assert_eq!(capped.rating(Progress { topics: &both, ..none }), 4.0);
    }

    #[test]
    fn easy_wins_have_defaults_and_fade_from_both_sides() {
        let e = climb("reds: {}\n").easy;
        assert_eq!((e.hull, e.odds, e.win, e.lose, e.least, e.most, e.fades), (0.8, 0.8, 1.0, 1.5, -2.0, 3.0, 0.5));
        assert_eq!((e.faded(2.0, 1.0), e.faded(-2.0, 1.0), e.faded(1.0, 9.0)), (1.5, -1.5, 0.0));
    }

    #[test]
    fn unknown_names_are_told() {
        let e = Escalation::read(&parse("reds: {topics: {rays: 1, rais: 1}}\nblus: {}\n").unwrap());
        let mut errors = Vec::new();
        e.check(&["reds".into()], &["rays".into()], &mut errors);
        assert_eq!(errors.len(), 2, "{errors:?}");
    }

    /// The test rules with a `better:` for the raider: the class `to`.
    fn with_better(entry: &str) -> Ruleset {
        let mut r = (*rules()).clone();
        let node = parse(entry).unwrap();
        let b = Better::parse(Get(&node), |id| r.ship_id(id)).unwrap();
        let raider = r.ship_id("raider").unwrap();
        r.ships[raider.0 as usize].better = vec![b];
        r
    }

    fn mission(r: &Ruleset, roles: &str) -> MissionDef {
        let classes: Vec<String> = r.ships.iter().map(|c| c.id.clone()).collect();
        let text = format!("player: {{class: fighter}}\nroles:\n{roles}objectives: {{win: time > 5}}\n");
        MissionDef::parse("t", Get(&parse(&text).unwrap()), 0, &classes, &r.difficulty_levels).unwrap()
    }

    fn context(r: &Ruleset, rating: f32) -> FitContext {
        let of = |c: &str| r.faction(r.ship(r.ship_id(c).unwrap()).faction).id.clone();
        FitContext { ratings: vec![(of("raider"), rating)], against: Some(of("fighter")), ..Default::default() }
    }

    /// A class of the test rules that is neither the player's nor the raider.
    fn other(r: &Ruleset) -> String {
        r.ships.iter().map(|c| c.id.clone()).find(|c| c != "raider" && c != "fighter").unwrap()
    }

    #[test]
    fn enemies_come_in_better_craft_only_from_their_rating_on() {
        let to = other(&rules());
        let r = with_better(&format!("{{class: {to}, rating: [4, 9]}}"));
        let m = mission(&r, "  foes: {class: raider, count: 3}\n  late: {class: raider, count: 2, as_written: yes}\n");
        let m = m.settled(7);
        assert_eq!(escalate(&r, &m, &context(&r, 3.9)), m, "too low");
        assert_eq!(escalate(&r, &m, &FitContext::default()), m, "no ratings: nothing at all");
        let up = escalate(&r, &m, &context(&r, 4.0));
        assert_eq!(up.roles[0].classes, vec![to.clone(); 3]);
        assert_eq!(up.roles[1], m.roles[1], "as_written");
        // Nobody of the player's own side, whatever the class.
        let mut friends = context(&r, 4.0);
        friends.stances = vec![(friends.ratings[0].0.clone(), false)];
        assert_eq!(escalate(&r, &m, &friends), m);
    }

    #[test]
    fn a_chance_holds_on_average_and_the_same_battle_is_the_same() {
        let to = other(&rules());
        let r = with_better(&format!("{{class: {to}, rating: [4, 9], chance: 20%, per_rating: 10%}}"));
        let m = mission(&r, "  foes: {class: raider, count: 4}\n").settled(1);
        let mut n = 0;
        for lot in 0..500 {
            let cx = FitContext { lot, ..context(&r, 6.0) };
            let up = escalate(&r, &m, &cx);
            assert_eq!(up, escalate(&r, &m, &cx));
            n += up.roles[0].classes.iter().filter(|c| **c == to).count();
        }
        let share = n as f32 / 2000.0;
        assert!((share - 0.4).abs() < 0.04, "20 % and two points more at 10 %: {share}");
    }

    #[test]
    fn a_reckoned_craft_carries_what_a_flown_one_would() {
        let mut r = (*rules()).clone();
        let id = r.ship_id("raider").unwrap();
        // Only from rating 5 on, and there with no chance yet: two points more make it certain.
        r.ships[id.0 as usize].fits = vec![crate::content::rules::FitLayer {
            tech: [0, u32::MAX],
            level: [0, u32::MAX],
            topic: Some("rays".into()),
            rating: [5.0, 99.0],
            chance: 0.0,
            per_level: 0.0,
            per_month: 0.0,
            per_rating: 0.5,
            beams: None,
            missiles: None,
            shields: Some(777.0),
            armor: None,
            accumulator_shields: None,
            psi_guard: None,
            systems: None,
        }];
        let cx = FitContext { topics: vec!["Rays".into()], ..Default::default() };
        let shields = |cx: &FitContext, rating: f32| fitted(&r, id, cx, rating, "foes.1").shields;
        let own = r.ship(id).shields;
        assert_eq!((shields(&cx, 4.0), shields(&cx, 5.0), shields(&cx, 7.0)), (own, own, 777.0));
        assert_eq!(shields(&FitContext::default(), 7.0), own, "the topic is not known");
    }

    #[test]
    fn there_is_only_one_of_some() {
        let to = other(&rules());
        let r = with_better(&format!("{{class: {to}, unique: yes}}"));
        let m = mission(&r, "  foes: {class: raider, count: 4}\n").settled(1);
        let count = |m: &MissionDef| m.roles[0].classes.iter().filter(|c| **c == to).count();
        assert_eq!(count(&escalate(&r, &m, &context(&r, 1.0))), 1);
        let gone = FitContext { gone: vec![to.clone()], ..context(&r, 1.0) };
        assert_eq!(count(&escalate(&r, &m, &gone)), 0);
        // Not where a wave may call the same list twice.
        let waved = "  foes: {class: raider, count: 0}\nwaves:\n  - {when: time > 1, role: foes, count: 3}\n";
        let m = mission(&r, waved).settled(1);
        assert_eq!(count(&escalate(&r, &m, &context(&r, 1.0))), 0);
        let r = with_better(&format!("{{class: {to}}}"));
        assert_eq!(count(&escalate(&r, &m, &context(&r, 1.0))), 12, "each of its choices");
    }
}
