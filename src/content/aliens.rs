//! # The rival's bases and outposts (`alien_bases:` in a campaign's strategy data)
//!
//! With this section the rival is not just a schedule of raids: it owns **bases** and
//! **outposts** on the star map, as the original's alien strategist does
//! (`notes/re/unknowns-2026-11.md` §3, §12.1, verified):
//!
//! * the bases founded at the start are variant **A**, every later one **B**; only A
//!   bases queue ships (one every few hours), so only they can send raids;
//! * every 20 hours the rival may found a new base, and every 25 days it grows outposts;
//! * the **raid planner** picks each raid's target (a player base, or a corporate outpost
//!   or one of its platforms) and sends it from the nearest A base with enough ships
//!   queued, instead of rolling the raids' own schedules;
//! * its outposts pay its treasury (`strategist.economy`) and can build its plan's pieces.
//!
//! This module only parses the numbers; `campaign::aliens` runs them.
//!
//! ```yaml
//! alien_bases:
//!   start: {bases: 2, outposts: 2}
//!   raids: {base: [heavy_base_attack, base_attack], outpost: outpost_attack, opp: opp_attack}
//! ```

use super::schema::{f, Get, Ty, Unit};

/// `[below month, from, to]`: a value range that applies while the campaign month is
/// below the first number (the last row applies after).
pub type ByMonth = Vec<[f32; 3]>;

/// The `alien_bases:` section.
#[derive(Debug, Clone, PartialEq)]
pub struct AlienBasesDef {
    /// Bases (variant A) and outposts founded at the start.
    pub start_bases: u32,
    pub start_outposts: u32,
    /// Ships each of the first bases already has queued.
    pub start_queued: u32,
    /// Every base queues, raids and scouts, not only those of the start (`queue.all`).
    pub all_queue: bool,
    /// A place the player has once seen stays known (`remembered`).
    pub remembered: bool,
    /// When the planner found no target: the chance of any outpost, and after month
    /// `else_base_after` of any base (each plus its share per level).
    pub else_outpost: [f32; 2],
    pub else_base: [f32; 2],
    pub else_base_after: f32,
    /// A base is founded at least this far from every player base (map units).
    pub base_distance: f32,
    /// An outpost is founded within this of an alien base.
    pub outpost_range: f32,
    /// Hours between updates of the work on plan pieces (`piece_every: 20h`, the original's
    /// `0x57b746`).
    pub piece_every: f32,
    /// The 20-hour check for a new base: its period, the most bases, the least time
    /// between two foundings.
    pub expand_every: f32,
    pub max_bases: u32,
    pub expand_gap: f32,
    /// The 5-day check: with no base alive one is founded, a second with
    /// `second + second_per_level × d`; with `grow + grow_per_level × d` outposts grow too.
    pub refound_every: f32,
    pub second: [f32; 2],
    pub grow: [f32; 2],
    /// The outposts' growth period (25 days).
    pub outposts_every: f32,
    /// An A base queues a ship this often, up to `queue_max`.
    pub queue_every: f32,
    pub queue_max: u32,
    /// The classes a base builds, the plainest first (`queue.classes`). Empty: its queue is
    /// only a number, and a raid's mission decides what flies.
    pub queue_classes: Vec<String>,
    /// Which of them the next ship is (`queue.picks`): the first rule that applies; none: the
    /// first class.
    pub queue_picks: Vec<QueuePick>,
    /// Which classes a flight takes from the queue, by its kind (`raids.draw`), best first.
    pub draw: Vec<(String, Vec<String>)>,
    /// Blockades of the player's outposts (`raids.blockade`).
    pub blockade: Option<Blockade>,
    /// Whose bodies are found in a won battle (`bodies`), and the goodies table for those shot
    /// down (a captured craft's is certain).
    pub bodies: Vec<Body>,
    pub body_goodies: String,
    /// Flights that only pass by (`minor`).
    pub minor: Option<Minor>,
    /// Other raid sizes from this month on (`raids.later_month`, `raids.later_sizes`).
    pub later_month: f32,
    pub later_sizes: Vec<(String, Vec<[f32; 2]>)>,
    /// The raid planner: the interval in days by month, the chance a raid goes at a player
    /// base by month (plus `base_per_level × d`), the outpost choices, the ships a raid
    /// needs queued and takes.
    pub interval: ByMonth,
    pub base_chance: Vec<[f32; 2]>,
    pub base_per_level: f32,
    pub outpost_chance: f32,
    pub outpost_only_chance: f32,
    pub richest: [f32; 2],
    pub min_queued: u32,
    /// Raid ids: at a base (the first whose `requires` holds), at a corporate outpost, at
    /// one of its platforms.
    pub base_raids: Vec<String>,
    pub outpost_raid: Option<String>,
    pub opp_raid: Option<String>,
    /// The raid sent after a freighter near the rival's places (RQ-S-23); `None`: its
    /// cargo is simply lost.
    pub freighter_raid: Option<String>,
    /// Raid sizes by target kind (`base`, `outpost`, `opp`, `freighter`): per difficulty
    /// level `[from, to)` ships, capped by the ships queued at the sending base.
    pub sizes: Vec<(String, Vec<[f32; 2]>)>,
    /// Escorts by alien tech level: the first that applies and wins its roll joins.
    pub escorts: Vec<Escort>,
    /// The player's attacks on the rival's places (`assault: {base, outpost}`): the raid
    /// whose mission is flown at each (its contact sits at the place).
    pub assault_base: Option<String>,
    pub assault_outpost: Option<String>,
    /// Scouts (`scouts:`): every `every` an A base with at least `min_queued` ships queued
    /// sends up to `ships` of them (raid `raid`) to a free system `range` away.
    pub scouts: Option<Scouts>,
    /// Base growth (`growth:`): hangars built every `every` hours (a range), each with
    /// `chance` + `per_hangar` × hangars while fewer than `max`; the ship queue holds
    /// `queue_per_hangar` × hangars. `None`: `queue.max`.
    pub growth: Option<Growth>,
    /// What an alien outpost pays the rival's treasury each income period, once
    /// `income_after` hours old (0: the economy's own `income` formula).
    pub outpost_income: f32,
    pub income_after: f32,
    /// The harassment check (RQ-S-23): every `harass_every[0] + harass_every[1] × d`
    /// hours (6 − d), a freighter within `harass_radius[0]` of an alien outpost or
    /// `[1]` of a base is attacked with `harass_chance[0] + [1] × d` (50 + 5d %).
    pub harass_every: [f32; 2],
    pub harass_radius: [f32; 2],
    pub harass_chance: [f32; 2],
    /// Near a base the chance is `harass_base_chance[0] + [1] × d` (25 + 10d %).
    pub harass_base_chance: [f32; 2],
    /// The raid and the freighter meet within this many map units (600).
    pub harass_meet: f32,
    /// The freighter's ship class in its battle (`harass.freighter`).
    pub freighter_class: Option<String>,
}

impl AlienBasesDef {
    /// Reads `alien_bases:`; `None` when the campaign has none.
    pub fn parse(g: Option<Get>) -> Option<AlienBasesDef> {
        let g = g?;
        let sub = |k: &str| g.node(k).map(Get);
        let hours =
            |g: Option<Get>, k: &str, d: f32| g.and_then(|g| g.qty(k, Unit::Time)).map_or(d, |s| s / 3600.0).max(0.01);
        let num = |g: Option<Get>, k: &str, d: f32| g.and_then(|g| g.num(k)).unwrap_or(d);
        let frac = |g: Option<Get>, k: &str, d: f32| g.and_then(|g| g.qty(k, Unit::Fraction)).unwrap_or(d);
        let rows = |g: Option<Get>, k: &str, width: usize| -> Vec<Vec<f32>> {
            g.and_then(|g| g.node(k))
                .and_then(|n| n.as_seq())
                .unwrap_or(&[])
                .iter()
                .filter_map(|r| {
                    let v: Vec<f32> = r
                        .as_seq()?
                        .iter()
                        .filter_map(|x| {
                            let s = x.as_str()?;
                            s.parse().ok().or_else(|| super::schema::quantity(s, Unit::Fraction).ok())
                        })
                        .collect();
                    (v.len() == width).then_some(v)
                })
                .collect()
        };
        let (start, exp, refound, queue, raids) =
            (sub("start"), sub("expansion"), sub("refound"), sub("queue"), sub("raids"));
        let interval: ByMonth = rows(raids, "interval", 3).into_iter().map(|v| [v[0], v[1], v[2]]).collect();
        let base_chance: Vec<[f32; 2]> = rows(raids, "base_chance", 2).into_iter().map(|v| [v[0], v[1]]).collect();
        let list = |k: &str| raids.map(|r| r.list(k)).unwrap_or_default();
        let one = |k: &str| raids.and_then(|r| r.str(k)).map(str::to_string);
        Some(AlienBasesDef {
            start_bases: num(start, "bases", 2.0).max(0.0) as u32,
            start_outposts: num(start, "outposts", 2.0).max(0.0) as u32,
            start_queued: num(start, "queued", 0.0).max(0.0) as u32,
            all_queue: queue.and_then(|q| q.bool("all")).unwrap_or(false),
            remembered: g.bool("remembered").unwrap_or(false),
            else_outpost: [frac(raids, "else_outpost", 0.0), frac(raids, "else_outpost_per_level", 0.0)],
            else_base: [frac(raids, "else_base", 0.0), frac(raids, "else_base_per_level", 0.0)],
            else_base_after: num(raids, "else_base_after", 0.0),
            base_distance: g.num("base_distance").unwrap_or(15000.0).max(0.0),
            outpost_range: g.num("outpost_range").unwrap_or(15000.0).max(0.0),
            piece_every: hours(Some(g), "piece_every", 20.0),
            expand_every: hours(exp, "every", 20.0),
            max_bases: num(exp, "max_bases", 8.0).max(0.0) as u32,
            expand_gap: hours(exp, "min_gap", 300.0),
            refound_every: hours(refound, "every", 120.0),
            second: [frac(refound, "second", 0.10), frac(refound, "second_per_level", 0.07)],
            grow: [frac(refound, "grow", 0.50), frac(refound, "grow_per_level", 0.05)],
            outposts_every: hours(sub("outposts"), "every", 600.0),
            queue_every: hours(queue, "every", 6.0),
            queue_max: num(queue, "max", 6.0).max(0.0) as u32,
            interval: if interval.is_empty() { vec![[f32::MAX, 7.0, 10.0]] } else { interval },
            base_chance: if base_chance.is_empty() { vec![[f32::MAX, 0.25]] } else { base_chance },
            base_per_level: frac(raids, "base_per_level", 0.05),
            outpost_chance: frac(raids, "outpost_chance", 0.45),
            outpost_only_chance: frac(raids, "outpost_only_chance", 0.25),
            richest: [frac(raids, "richest", 0.40), frac(raids, "richest_per_level", 0.10)],
            min_queued: num(raids, "min_queued", 3.0).max(0.0) as u32,
            base_raids: list("base"),
            outpost_raid: one("outpost"),
            opp_raid: one("opp"),
            freighter_raid: one("freighter"),
            sizes: size_table(raids, "sizes"),
            later_month: num(raids, "later_month", 0.0),
            later_sizes: size_table(raids, "later_sizes"),
            queue_classes: queue.map(|q| q.list("classes")).unwrap_or_default(),
            queue_picks: queue
                .and_then(|q| q.node("picks"))
                .and_then(|n| n.as_seq())
                .unwrap_or(&[])
                .iter()
                .map(|n| {
                    let p = Get(n);
                    QueuePick {
                        class: p.str("class").unwrap_or("").to_string(),
                        tech: p.num("tech").map(|t| t as u8),
                        after_month: p.num("after_month").unwrap_or(-1.0),
                        below: p.qty("below", Unit::Fraction).unwrap_or(f32::MAX),
                        by_progress: p.bool("by_progress").unwrap_or(false),
                    }
                })
                .collect(),
            draw: raids
                .map(|r| r.map("draw"))
                .unwrap_or(&[])
                .iter()
                .map(|(k, v)| {
                    let classes = v.as_seq().unwrap_or(&[]).iter().filter_map(|n| n.as_str().map(str::to_string));
                    (k.clone(), classes.collect())
                })
                .collect(),
            blockade: raids.and_then(|r| r.node("blockade")).map(Get).map(|b| Blockade {
                raid: b.str("raid").unwrap_or("").to_string(),
                after_month: num(Some(b), "after_month", 1.0),
                offset: b.nums("offset").filter(|v| v.len() == 2).map_or([200.0, 800.0], |v| [v[0], v[1]]),
                bounds: b.nums("bounds").filter(|v| v.len() == 2).map(|v| [v[0], v[1]]),
                stays: hours(Some(b), "stays", 336.0),
                every: hours(Some(b), "every", 24.0),
                chance: [frac(Some(b), "chance", 0.5), frac(Some(b), "per_level", 0.0)],
                reach: num(Some(b), "reach", 5000.0),
            }),
            body_goodies: sub("bodies").and_then(|b| b.str("goodies")).unwrap_or("").to_string(),
            bodies: sub("bodies")
                .and_then(|b| b.node("rules"))
                .and_then(|n| n.as_seq())
                .unwrap_or(&[])
                .iter()
                .map(|n| {
                    let r = Get(n);
                    Body {
                        classes: r.list("classes"),
                        before_month: r.num("before_month").unwrap_or(f32::MAX),
                        item: r.str("item").unwrap_or("").to_string(),
                        chance: r.qty("chance", Unit::Fraction).unwrap_or(1.0),
                        per_month: r.qty("per_month", Unit::Fraction).unwrap_or(0.0),
                        other: r.str("else").map(str::to_string),
                    }
                })
                .collect(),
            minor: sub("minor").map(|m| Minor {
                raid: m.str("raid").unwrap_or("").to_string(),
                gap: hours(Some(m), "gap", 280.0),
                look: hours(Some(m), "look", 1.0),
                chance: frac(Some(m), "chance", 0.2),
                most: num(Some(m), "most", 4.0).max(0.0) as u32,
                ships: pairs(m.node("ships")),
                class: m.str("class").unwrap_or("").to_string(),
                freighter: m.str("freighter").map(str::to_string),
                freighter_chance: frac(Some(m), "freighter_chance", 0.0),
                offset: m.nums("offset").filter(|v| v.len() == 2).map_or([5000.0, 7500.0], |v| [v[0], v[1]]),
                bounds: m.nums("bounds").filter(|v| v.len() == 2).map(|v| [v[0], v[1]]),
            }),
            assault_base: sub("assault").and_then(|g| g.str("base")).map(str::to_string),
            assault_outpost: sub("assault").and_then(|g| g.str("outpost")).map(str::to_string),
            scouts: sub("scouts").map(|g| Scouts {
                every: g.qty("every", Unit::Time).map_or(120.0, |s| s / 3600.0).max(1.0),
                min_queued: g.num("min_queued").unwrap_or(5.0).max(0.0) as u32,
                ships: g.num("ships").unwrap_or(3.0).max(1.0) as u32,
                raid: g.str("raid").map(str::to_string),
                range: g.nums("range").filter(|v| v.len() == 2).map_or([15000.0, 25000.0], |v| [v[0], v[1]]),
                go_on: g.qty("go_on", Unit::Fraction).unwrap_or(0.0),
                out_for: g.qty("out_for", Unit::Time).map_or(168.0, |s| s / 3600.0),
            }),
            growth: sub("growth").map(|g| Growth {
                every: {
                    let v: Vec<f32> = g
                        .list("every")
                        .iter()
                        .filter_map(|t| super::schema::quantity(t, Unit::Time).ok().map(|s| s / 3600.0))
                        .collect();
                    if v.len() == 2 {
                        [v[0], v[1]]
                    } else {
                        [40.0, 52.0]
                    }
                },
                start: g.num("start_hangars").unwrap_or(1.0).max(0.0) as u32,
                max: g.num("max_hangars").unwrap_or(2.0).max(0.0) as u32,
                chance: g.qty("chance", Unit::Fraction).unwrap_or(0.75),
                per_hangar: g.qty("per_hangar", Unit::Fraction).unwrap_or(-0.10),
                queue_per_hangar: g.num("queue_per_hangar").unwrap_or(3.0).max(0.0) as u32,
            }),
            escorts: raids
                .and_then(|r| r.node("escorts"))
                .and_then(|n| n.as_seq())
                .unwrap_or(&[])
                .iter()
                .map(|e| {
                    let e = Get(e);
                    Escort {
                        class: e.str("class").unwrap_or("").to_string(),
                        tech: e.num("tech").unwrap_or(3.0) as u8,
                        after_month: e.num("after_month").unwrap_or(-1.0),
                        kinds: e.list("kinds"),
                        chance: e.qty("chance", Unit::Fraction).unwrap_or(0.25),
                        per_level: e.qty("per_level", Unit::Fraction).unwrap_or(0.0),
                    }
                })
                .collect(),
            outpost_income: g.num("outpost_income").unwrap_or(0.0).max(0.0),
            income_after: g.qty("income_after", Unit::Time).map_or(638.4, |s| s / 3600.0).max(0.0),
            harass_every: [hours(sub("harass"), "every", 6.0), num(sub("harass"), "every_per_level", -1.0)],
            harass_radius: [num(sub("harass"), "outpost_radius", 4000.0), num(sub("harass"), "base_radius", 2000.0)],
            harass_chance: [frac(sub("harass"), "chance", 0.5), frac(sub("harass"), "chance_per_level", 0.05)],
            harass_base_chance: [
                frac(sub("harass"), "base_chance", 0.25),
                frac(sub("harass"), "base_chance_per_level", 0.10),
            ],
            harass_meet: num(sub("harass"), "meet", 600.0).max(1.0),
            freighter_class: sub("harass").and_then(|g| g.str("freighter")).map(str::to_string),
        })
    }

    /// The month's row of a [`ByMonth`] table (the last when past every row).
    pub fn by_month(table: &[[f32; 3]], month: f32) -> [f32; 2] {
        let r = table.iter().find(|r| month < r[0]).or(table.last()).copied().unwrap_or([0.0, 7.0, 10.0]);
        [r[1], r[2]]
    }

    /// The chance a raid goes at a player base in `month` at difficulty `d`.
    pub fn base_raid_chance(&self, month: f32, d: usize) -> f32 {
        let r = self.base_chance.iter().find(|r| month < r[0]).or(self.base_chance.last()).map_or(0.0, |r| r[1]);
        (r + self.base_per_level * d as f32).clamp(0.0, 1.0)
    }

    /// The schema of `alien_bases:`.
    pub fn schema() -> Ty {
        let rows = |n| Ty::List(Box::new(Ty::Numbers(n)));
        Ty::Struct(vec![
            f(
                "start",
                Ty::Struct(vec![f("bases", Ty::Num, "variant-A bases (2)"), f("outposts", Ty::Num, "outposts (2)"),
                    f("queued", Ty::Num, "ships each base has queued (0)")]),
                "what the rival holds at the start",
            ),
            f("remembered", Ty::Bool, "a place once seen stays on the map (off)"),
            f("base_distance", Ty::Num, "a new base this far at least from every player base (15000)"),
            f("outpost_range", Ty::Num, "a new outpost within this of an alien base (15000)"),
            f("piece_every", Ty::Qty(Unit::Time), "between updates of the work on plan pieces (20h)"),
            f(
                "expansion",
                Ty::Struct(vec![
                    f("every", Ty::Qty(Unit::Time), "the new-base check (20h)"),
                    f("max_bases", Ty::Num, "most bases (8)"),
                    f("min_gap", Ty::Qty(Unit::Time), "least time between two foundings (300h)"),
                ]),
                "new bases (the original's triggers: 3 x bases < outposts, bases - d/2 < player bases, month / 8 > bases)",
            ),
            f(
                "refound",
                Ty::Struct(vec![
                    f("every", Ty::Qty(Unit::Time), "the check (5d)"),
                    f("second", Ty::Qty(Unit::Fraction), "a second base (10 %)"),
                    f("second_per_level", Ty::Qty(Unit::Fraction), "+ per level (7 %)"),
                    f("grow", Ty::Qty(Unit::Fraction), "outposts grow too (50 %)"),
                    f("grow_per_level", Ty::Qty(Unit::Fraction), "+ per level (5 %)"),
                ]),
                "with no base alive: one is founded",
            ),
            f("outposts", Ty::Struct(vec![f("every", Ty::Qty(Unit::Time), "outpost growth (25d)")]), "outpost growth"),
            f(
                "queue",
                Ty::Struct(vec![
                    f("every", Ty::Qty(Unit::Time), "an A base queues a ship (6h)"),
                    f("max", Ty::Num, "most queued (6)"),
                    f("all", Ty::Bool, "every base queues, not only the first ones (off)"),
                    f("classes", Ty::List(Box::new(Ty::Name)), "ship classes the bases build, the plainest first: raids then fly what is queued (default: a number of ships only)"),
                    f(
                        "picks",
                        Ty::List(Box::new(Ty::Struct(vec![
                            f("class", Ty::Name, "one of `classes`"),
                            f("tech", Ty::Num, "only at exactly this alien tech level (any)"),
                            f("after_month", Ty::Num, "only after this month"),
                            f("below", Ty::Qty(Unit::Fraction), "only while its share of the queue is below this"),
                            f("by_progress", Ty::Bool, "its chance is how far the rival's research has come to its next tech level (off: certain)"),
                        ]))),
                        "the class of the next ship: the first that applies, else the first of `classes`",
                    ),
                ]),
                "ship queues",
            ),
            f(
                "raids",
                Ty::Struct(vec![
                    f("interval", rows(3), "[[below month, min days, max days], ...]"),
                    f("base_chance", Ty::List(Box::new(Ty::List(Box::new(Ty::Text)))), "[[below month, chance], ...]: a raid at a player base"),
                    f("base_per_level", Ty::Qty(Unit::Fraction), "+ per level (5 %)"),
                    f("else_outpost", Ty::Qty(Unit::Fraction), "no target yet: any outpost (0)"),
                    f("else_outpost_per_level", Ty::Qty(Unit::Fraction), "+ per level (0)"),
                    f("else_base", Ty::Qty(Unit::Fraction), "still none: any base (0)"),
                    f("else_base_per_level", Ty::Qty(Unit::Fraction), "+ per level (0)"),
                    f("else_base_after", Ty::Num, "... after this month (0)"),
                    f("outpost_chance", Ty::Qty(Unit::Fraction), "else at an outpost or a platform (45 %)"),
                    f("outpost_only_chance", Ty::Qty(Unit::Fraction), "else at an outpost (25 %)"),
                    f("richest", Ty::Qty(Unit::Fraction), "the richest outpost, else a random one (40 %)"),
                    f("richest_per_level", Ty::Qty(Unit::Fraction), "+ per level (10 %)"),
                    f("min_queued", Ty::Num, "ships a base needs queued to send a raid, and takes (3)"),
                    f("base", Ty::List(Box::new(Ty::Name)), "raids at a base: the first whose requires holds"),
                    f("outpost", Ty::Name, "the raid at a corporate outpost"),
                    f("opp", Ty::Name, "the raid at an outpost's platform"),
                    f("freighter", Ty::Name, "the raid sent after a freighter (harass); without it the cargo is lost"),
                    f("sizes", Ty::Dict(Box::new(rows(2))), "kind (base, outpost, opp, freighter, blockade): [[from, to), ...] ships by level"),
                    f("later_sizes", Ty::Dict(Box::new(rows(2))), "the same, from `later_month` on; a kind not named keeps its size"),
                    f("later_month", Ty::Num, "the month `later_sizes` begin"),
                    f("draw", Ty::Dict(Box::new(Ty::List(Box::new(Ty::Name)))), "with queue.classes, by kind (also `scout`): the classes such a flight takes from the queue, the first ones first"),
                    f(
                        "blockade",
                        Ty::Struct(vec![
                            f("raid", Ty::Name, "the raid that blockades one of the player's outposts"),
                            f("after_month", Ty::Num, "only after this month (1)"),
                            f("offset", Ty::Numbers(2), "it waits this far beyond the outpost's sensors ([200, 800))"),
                            f("bounds", Ty::Numbers(2), "the least and greatest map coordinate it waits at"),
                            f("stays", Ty::Qty(Unit::Time), "it goes home after this long (14d)"),
                            f("every", Ty::Qty(Unit::Time), "how often it looks for a freighter (1d)"),
                            f("chance", Ty::Qty(Unit::Fraction), "it goes after one it found (50 %)"),
                            f("per_level", Ty::Qty(Unit::Fraction), "+ per level (0)"),
                            f("reach", Ty::Num, "how far away it finds one (5000)"),
                        ]),
                        "no target found: one squadron at a time lies in wait near an outpost for its freighters",
                    ),
                    f(
                        "escorts",
                        Ty::List(Box::new(Ty::Struct(vec![
                            f("class", Ty::Name, "the escort's class"),
                            f("tech", Ty::Num, "from this alien tech level (3)"),
                            f("after_month", Ty::Num, "only after this month"),
                            f("kinds", Ty::List(Box::new(Ty::Name)), "only for these target kinds"),
                            f("chance", Ty::Qty(Unit::Fraction), "its chance (25 %)"),
                            f("per_level", Ty::Qty(Unit::Fraction), "+ per level"),
                        ]))),
                        "escorts: the first that applies and wins its roll joins",
                    ),
                ]),
                "the raid planner (it replaces the schedules of the raids it names)",
            ),
            f(
                "harass",
                Ty::Struct(vec![
                    f("every", Ty::Qty(Unit::Time), "the check at level 0 (6h)"),
                    f("every_per_level", Ty::Num, "hours added per level (-1)"),
                    f("outpost_radius", Ty::Num, "a freighter this close to an alien outpost (4000)"),
                    f("base_radius", Ty::Num, "or to an alien base (2000)"),
                    f("chance", Ty::Qty(Unit::Fraction), "is attacked (50 %)"),
                    f("chance_per_level", Ty::Qty(Unit::Fraction), "+ per level (5 %)"),
                    f("base_chance", Ty::Qty(Unit::Fraction), "near a base instead (25 %)"),
                    f("base_chance_per_level", Ty::Qty(Unit::Fraction), "+ per level (10 %)"),
                    f("meet", Ty::Num, "the raid meets the freighter this close (600)"),
                    f("freighter", Ty::Name, "the freighter's ship class in the battle"),
                ]),
                "freighters in flight near the rival's places are attacked",
            ),
            f(
                "assault",
                Ty::Struct(vec![
                    f("base", Ty::Name, "the raid whose mission the player flies against an alien base"),
                    f("outpost", Ty::Name, "the same against an alien outpost"),
                ]),
                "the player's attacks on the rival's places: a won battle removes the place",
            ),
            f(
                "scouts",
                Ty::Struct(vec![
                    f("every", Ty::Qty(Unit::Time), "the check (5d)"),
                    f("min_queued", Ty::Num, "ships an A base needs queued (5)"),
                    f("ships", Ty::Num, "most sent (3)"),
                    f("raid", Ty::Name, "the scouts' raid"),
                    f("range", Ty::Numbers(2), "to a free system this far ([15000, 25000))"),
                    f("go_on", Ty::Qty(Unit::Fraction), "chance to fly on to another system from each (0: they vanish at the first)"),
                    f("out_for", Ty::Qty(Unit::Time), "with `go_on`: they turn home after this long (7d)"),
                ]),
                "scouts from the A bases",
            ),
            f(
                "growth",
                Ty::Struct(vec![
                    f("every", Ty::List(Box::new(Ty::Qty(Unit::Time))), "[from, to): time between builds ([40h, 52h])"),
                    f("start_hangars", Ty::Num, "hangars a new base has (1)"),
                    f("max_hangars", Ty::Num, "most hangars (2)"),
                    f("chance", Ty::Qty(Unit::Fraction), "a hangar's chance (75 %)"),
                    f("per_hangar", Ty::Qty(Unit::Fraction), "+ per hangar it has (-10 %)"),
                    f("queue_per_hangar", Ty::Num, "queued ships per hangar (3)"),
                ]),
                "alien base growth: hangars and the ship queue",
            ),
            f(
                "bodies",
                Ty::Struct(vec![
                    f("goodies", Ty::Name, "the goodies table with the chance to find the body from a craft shot down (a captured one's is certain)"),
                    f(
                        "rules",
                        Ty::List(Box::new(Ty::Struct(vec![
                            f("classes", Ty::List(Box::new(Ty::Name)), "whose pilots"),
                            f("before_month", Ty::Num, "only before this month (always)"),
                            f("item", Ty::Name, "the item found"),
                            f("chance", Ty::Qty(Unit::Fraction), "that it is this one (100 %)"),
                            f("per_month", Ty::Qty(Unit::Fraction), "+ per month (0)"),
                            f("else", Ty::Name, "the item found otherwise (none)"),
                        ]))),
                        "who flies what: the first rule that fits a craft",
                    ),
                ]),
                "the bodies found in a won battle",
            ),
            f(
                "minor",
                Ty::Struct(vec![
                    f("raid", Ty::Name, "the raid they fly as"),
                    f("gap", Ty::Qty(Unit::Time), "least time between two (280h)"),
                    f("look", Ty::Qty(Unit::Time), "how often one may come after that (1h)"),
                    f("chance", Ty::Qty(Unit::Fraction), "its chance at each look (20 %)"),
                    f("most", Ty::Num, "most of them out at once (4)"),
                    f("ships", rows(2), "[from, to) ships by level ([1, 7))"),
                    f("class", Ty::Name, "their class"),
                    f("freighter", Ty::Name, "a class one of them may be instead"),
                    f("freighter_chance", Ty::Qty(Unit::Fraction), "its chance (0)"),
                    f("offset", Ty::Numbers(2), "they fly to a point this far beyond a base's sensors ([5000, 7500))"),
                    f("bounds", Ty::Numbers(2), "the least and greatest map coordinate of that point"),
                ]),
                "flights that pass near a base of the player's and go home again",
            ),
            f("outpost_income", Ty::Num, "each alien outpost's pay into the rival's treasury per income period (0: the economy's formula)"),
            f("income_after", Ty::Qty(Unit::Time), "an outpost pays once this old (0.95 x 28 days)"),
        ])
    }
}

/// One escort rule (`alien_bases.raids.escorts`): from alien tech level `tech`, after
/// month `after_month`, for targets of `kinds` (all when empty), with `chance` +
/// `per_level` × d, a ship of `class` joins the raid (the original's `0x5a2f30`).
#[derive(Debug, Clone, PartialEq)]
pub struct Escort {
    pub class: String,
    pub tech: u8,
    pub after_month: f32,
    pub kinds: Vec<String>,
    pub chance: f32,
    pub per_level: f32,
}

impl AlienBasesDef {
    /// The `[from, to)` ships of a raid at a target of `kind` at level `d` in `month`.
    pub fn size(&self, kind: &str, d: usize, month: f32) -> Option<[f32; 2]> {
        let later = self.later_sizes.iter().filter(|_| month >= self.later_month);
        let rows = &later.chain(&self.sizes).find(|(k, _)| k == kind)?.1;
        rows.get(d).or(rows.last()).copied()
    }

    /// Reports what the newer keys name that the campaign does not have. (Ship classes are
    /// the ruleset's, which is not at hand here.)
    pub fn check(
        &self,
        raids: &[crate::content::strategy::Raid],
        items: &[crate::content::strategy::Item],
        goodies: &[crate::content::strategy::Goodies],
        errors: &mut Vec<String>,
    ) {
        let mut raid = |key: &str, name: &str| {
            if !raids.iter().any(|r| r.id == name) {
                errors.push(format!("alien_bases.{key}: no raid '{name}'"));
            }
        };
        if let Some(b) = &self.blockade {
            raid("raids.blockade.raid", &b.raid);
        }
        if let Some(m) = &self.minor {
            raid("minor.raid", &m.raid);
        }
        for class in self.queue_picks.iter().map(|p| &p.class).chain(self.draw.iter().flat_map(|(_, c)| c)) {
            if !self.queue_classes.contains(class) {
                errors.push(format!("alien_bases: '{class}' is not one of queue.classes"));
            }
        }
        if !self.bodies.is_empty() && !goodies.iter().any(|g| g.id == self.body_goodies) {
            errors.push(format!("alien_bases.bodies.goodies: no goodies table '{}'", self.body_goodies));
        }
        for item in self.bodies.iter().flat_map(|b| b.other.iter().chain([&b.item])) {
            if !items.iter().any(|i| i.id == *item) {
                errors.push(format!("alien_bases.bodies.rules: no item '{item}'"));
            }
        }
    }
}

/// `alien_bases.scouts` (the original's `0x57d439`).
#[derive(Debug, Clone, PartialEq)]
pub struct Scouts {
    pub every: f32,
    pub min_queued: u32,
    pub ships: u32,
    pub raid: Option<String>,
    pub range: [f32; 2],
    /// The chance to fly on to another system from each one they reach (0: they are gone at
    /// the first), until `out_for` hours have passed.
    pub go_on: f32,
    pub out_for: f32,
}

/// One rule of `alien_bases.queue.picks` (the original's `0x57e51e`).
#[derive(Debug, Clone, PartialEq)]
pub struct QueuePick {
    pub class: String,
    /// Exactly this alien tech level (`None`: any).
    pub tech: Option<u8>,
    pub after_month: f32,
    /// Only while the class is less than this share of the queue.
    pub below: f32,
    /// Its chance is the rival's progress to its next tech level; else it is certain.
    pub by_progress: bool,
}

/// `alien_bases.raids.blockade` (the original's mission 3, `0x577cd7`).
#[derive(Debug, Clone, PartialEq)]
pub struct Blockade {
    pub raid: String,
    pub after_month: f32,
    /// How far beyond the outpost's sensors it waits, `[from, to)`.
    pub offset: [f32; 2],
    /// The least and greatest coordinate of its waiting point.
    pub bounds: Option<[f32; 2]>,
    /// Hours until it goes home, and between its looks for a freighter.
    pub stays: f32,
    pub every: f32,
    /// The chance it goes after a freighter it finds, and what each level adds.
    pub chance: [f32; 2],
    /// How far away it finds one.
    pub reach: f32,
}

/// One rule of `alien_bases.bodies` (the original's pilot grades, `0x5a44f9`).
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    pub classes: Vec<String>,
    pub before_month: f32,
    pub item: String,
    /// The chance that it is `item`, and what each month adds; else it is `other`.
    pub chance: f32,
    pub per_month: f32,
    pub other: Option<String>,
}

/// `alien_bases.minor` (the original's `0x57fbd3`, `0x57f0b5`).
#[derive(Debug, Clone, PartialEq)]
pub struct Minor {
    pub raid: String,
    /// Hours that must pass after one before another may come; hours between looks then.
    pub gap: f32,
    pub look: f32,
    pub chance: f32,
    /// Most of them on the map at once.
    pub most: u32,
    /// Their number, `[from, to)`, by difficulty level (`[1, 7)` when empty).
    pub ships: Vec<[f32; 2]>,
    pub class: String,
    pub freighter: Option<String>,
    pub freighter_chance: f32,
    /// How far beyond a base's sensors they fly, `[from, to)`.
    pub offset: [f32; 2],
    pub bounds: Option<[f32; 2]>,
}

/// A table of raid sizes, `{<kind>: [[from, to), ...]}`.
fn size_table(raids: Option<Get>, key: &str) -> Vec<(String, Vec<[f32; 2]>)> {
    let table = raids.map(|r| r.map(key)).unwrap_or(&[]);
    table.iter().map(|(k, v)| (k.clone(), pairs(Some(v)))).collect()
}

/// A list of number pairs, `[[a, b], ...]`.
fn pairs(n: Option<&crate::formats::yaml::Node>) -> Vec<[f32; 2]> {
    let pair = |r: &crate::formats::yaml::Node| {
        let x: Vec<f32> = r.as_seq()?.iter().filter_map(|n| n.as_str()?.parse().ok()).collect();
        (x.len() == 2).then(|| [x[0], x[1]])
    };
    n.and_then(|n| n.as_seq()).unwrap_or(&[]).iter().filter_map(pair).collect()
}

/// `alien_bases.growth` (the original's `0x57d86c`, its first steps).
#[derive(Debug, Clone, PartialEq)]
pub struct Growth {
    pub every: [f32; 2],
    pub start: u32,
    pub max: u32,
    pub chance: f32,
    pub per_hangar: f32,
    pub queue_per_hangar: u32,
}
