//! # Corporations: the frontier's other builders (data)
//!
//! An optional part of the logistics layer. A **corporation** owns mines or factories on the
//! star map, buys its materials, makes only what is its own trade, and sells it: to the
//! player, to the market and to pirates. How it feels about the player is an ordinary
//! faction standing (`relations:`), under the corporation's id. The runtime is
//! [`crate::campaign::corporations`]; a campaign without `corporations:` has none of it.
//!
//! ```yaml
//! corporations:
//!   vulcan: {name: Vulcan Armaments, trade: Guns and rockets, money: 900000, income: 150000,
//!            makes: {blaster: 4, seeker: 24}, rate: 10, max_sites: 3,
//!            start: [{facility: manufacturing_center, system: cinder}]}
//! trade:
//!   materials: {iron: 200, cosmium: 1500}      # what a unit costs between corporations
//!   earth: {price: 125%, time: 5d}             # what nobody here has in stock
//!   transports: {speed: 200, unload: 1h}       # what somebody has
//! ```

use super::schema::{f, Field, Get, Ty, Unit};
use crate::formats::yaml::Node;

/// `corporations.<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Corporation {
    pub id: String,
    pub name: String,
    /// What it does, in a few words.
    pub trade: String,
    /// Money at the start, and what its business on Earth brings in every 30 days.
    pub money: f32,
    pub income: f32,
    /// What it makes: the item (an index) and how many it likes to have in stock. Empty:
    /// it is a mining company.
    pub makes: Vec<(usize, u32)>,
    /// Work an hour in one of its factories, against the items' `prod_time`.
    pub rate: f32,
    pub max_sites: u32,
    /// Its sites at the start: the facility type (an index) and the system's id.
    pub start: Vec<(usize, String)>,
    /// The colour of its ships on the map.
    pub color: Option<[f32; 3]>,
}

/// `trade:` — how the corporations do business.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeRules {
    /// What the player's people call the side a corporation goes over to.
    pub rival: String,
    /// Hours from the start in which nobody attacks the corporations.
    pub peace: f32,
    /// Price of a unit of each raw resource.
    pub materials: Vec<(String, f32)>,
    /// How far a price moves with what is in stock and what has been bought lately.
    pub swing: f32,
    /// The discount at the best standing (and the surcharge at the worst).
    pub reputation: f32,
    /// Below this reputation (0 to 100, as the player sees it) a corporation sells the player
    /// nothing (`refuses_below:`). `None`: they always sell.
    pub refuses_below: Option<f32>,
    /// What the player gets for goods moves with the market (`selling:`); `None`: each fetches
    /// its `sell_price`, always.
    pub selling: Option<Selling>,
    /// Hours in which half of a demand is forgotten.
    pub demand_fade: f32,
    /// Working stocks of materials, kept up by regular runs from the mines (`freight:`). `None`:
    /// a factory orders only what the next item on its bench takes.
    pub freight: Option<Freight>,
    /// What a workshop's jobs lack is bought and made for it, unasked.
    pub supply_jobs: bool,
    /// What no company here has on its shelves is sent for from Earth at once, for as many units
    /// as are made while it travels (`supply_from_earth:`). Else a job waits for a maker.
    pub supply_from_earth: bool,
    /// Chance a day that a corporation sells one of an item on the open market.
    pub sales: f32,
    pub earth_price: f32,
    pub earth_time: f32,
    /// `earth.until`: once this campaign flag is set nothing comes from Earth or goes there any
    /// more ([`Campaign::earth_open`](crate::campaign::Campaign::earth_open)).
    pub earth_until: Option<String>,
    /// Where ships from Earth enter the map (`earth.gate`). `None`: they are not shown.
    pub gate: Option<Gate>,
    pub speed: f32,
    pub unload: f32,
    /// Chance that a corporation's convoy is attacked on its way.
    pub ambush_chance: f32,
    /// Changes of standing: its site or convoy saved, or lost; any battle won, or lost.
    pub defended: f32,
    pub lost: f32,
    pub battle_won: f32,
    pub battle_lost: f32,
    pub pirates: Option<Pirates>,
    pub hangar: Option<Hangar>,
    pub fighters: Option<Fighters>,
    /// Building: the chance a day to begin when there is a need, the money it wants to have
    /// as a multiple of the cost, and how far from a base of the player's it will go.
    pub expand_chance: f32,
    pub expand_money: f32,
    pub expand_reach: f32,
    /// What one that changes sides adds to the rival's aggression.
    pub defection: f32,
}

/// `trade.earth.gate`: the way to and from Earth. Whatever Earth sends appears at this system
/// and flies the lanes from there; the last part of `earth.time` is that flight.
#[derive(Debug, Clone, PartialEq)]
pub struct Gate {
    /// The system's id.
    pub system: String,
    /// Who flies the ships, and their colour on the map.
    pub carrier: String,
    pub color: [f32; 3],
    /// What the system's box says of it.
    pub text: String,
    /// What the system is called, and what its box says, once `earth.until` has cut it off
    /// (`lost: {name, text}`).
    pub lost_name: Option<String>,
    pub lost_text: String,
}

/// `trade.freight`: a factory keeps `stock` units of each material it works with, and sends for
/// `load` more whenever a load's worth is gone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Freight {
    pub stock: f32,
    pub load: f32,
}

/// `trade.selling`: the player as a seller. Every sale fills the market a little (its *glut*),
/// which is forgotten as demand is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Selling {
    /// How far selling as many as a full stock fills the market (1: as far as it goes).
    pub glut: f32,
    /// How many are a full stock of what no corporation makes.
    pub stock: f32,
    /// How many units are a full stock of a raw resource.
    pub materials: f32,
    /// The most the player gets, as a share of what they could buy one for: nobody lives by
    /// buying and selling again.
    pub below_purchase: f32,
}

/// `trade.pirates`: raiders for hire, who are customers too.
#[derive(Debug, Clone, PartialEq)]
pub struct Pirates {
    /// The raid (`raids.<id>`) sent at a facility, and the one sent at a base.
    pub raid: String,
    pub base_raid: String,
    pub fee: f32,
    /// The standing below which a corporation hires them against the player.
    pub below: f32,
    /// Chances a day: against the player (once so low), and against a competitor.
    pub against_player: f32,
    pub against_rivals: f32,
    /// Chance a day that pirates buy from a corporation, and the share of the stock they take.
    pub buys: f32,
    pub share: f32,
}

/// `trade.hangar`: what the rival gives a corporation that has changed sides. The hangar is
/// empty when it is ready: the rival flies its craft in, and only those can attack.
#[derive(Debug, Clone, PartialEq)]
pub struct Hangar {
    /// Raid ids: the hangar itself, as a target for the player; the flight that brings craft;
    /// an attack on a facility, and one on a base.
    pub raid: String,
    pub transfer: String,
    pub attack: String,
    pub base_attack: String,
    /// Hours to build it, between transfers, and that a transfer is under way.
    pub time: f32,
    pub every: f32,
    pub trip: f32,
    /// Craft it holds, that one transfer brings, and that one attack takes.
    pub capacity: u32,
    pub brings: u32,
    pub flight: u32,
    /// Chance a day of an attack, with a flight ready.
    pub chance: f32,
}

/// `trade.fighters`: a site that is attacked buys rockets of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fighters {
    pub cost: f32,
    /// At most this many at one site.
    pub max: u32,
    /// Chance a day to buy one, for each attack the corporation has seen.
    pub chance: f32,
    /// Each hour of an attack, for each fighter: the chance it drives the raiders off.
    pub repel: f32,
    /// Each hour of an attack: the chance one of them is lost.
    pub loss: f32,
    /// The share of the damage each one prevents.
    pub guard: f32,
}

/// Reads the corporations. `facility_types` and `items` are ids in the rules' order.
pub fn corporations(
    defs: &[(&str, &str, &Node)],
    facility_types: &[&str],
    items: &[&str],
    systems: &[&str],
    errors: &mut Vec<String>,
) -> Vec<Corporation> {
    let mut out = Vec::new();
    for (_, id, n) in defs.iter().filter(|(s, _, _)| *s == "corporations") {
        let g = Get(n);
        let mut makes = Vec::new();
        for (item, n) in g.map("makes") {
            match items.iter().position(|x| *x == item) {
                Some(i) => makes.push((i, n.as_str().and_then(|t| t.trim().parse().ok()).unwrap_or(1u32).max(1))),
                None => errors.push(format!("corporations.{id}.makes: unknown item '{item}'")),
            }
        }
        let mut start = Vec::new();
        for s in g.node("start").and_then(|n| n.as_seq()).unwrap_or(&[]) {
            let s = Get(s);
            let (facility, system) = (s.str("facility").unwrap_or(""), s.str("system").unwrap_or(""));
            match facility_types.iter().position(|x| *x == facility) {
                _ if !systems.contains(&system) => {
                    errors.push(format!("corporations.{id}.start: unknown system '{system}'"))
                }
                Some(t) => start.push((t, system.to_string())),
                None => errors.push(format!("corporations.{id}.start: unknown facility type '{facility}'")),
            }
        }
        out.push(Corporation {
            id: id.to_string(),
            name: g.str("name").unwrap_or(id).to_string(),
            trade: g.str("trade").unwrap_or("").to_string(),
            money: g.num("money").unwrap_or(0.0),
            income: g.num("income").unwrap_or(0.0),
            makes,
            rate: g.num("rate").unwrap_or(10.0).max(0.1),
            max_sites: g.num("max_sites").unwrap_or(3.0).max(0.0) as u32,
            start,
            color: g.nums("color").and_then(|v| <[f32; 3]>::try_from(v).ok()),
        });
    }
    out
}

impl TradeRules {
    /// Reads `trade:`; what it does not say has a sensible default.
    pub fn parse(node: Option<&Node>) -> TradeRules {
        // (`Get` of an empty node answers `None` to everything, so the defaults apply.)
        let empty = Node::null(0);
        let g = Get(node.unwrap_or(&empty));
        let part = |k: &str| Get(g.node(k).unwrap_or(&empty));
        let share = |g: Get, k: &str, d: f32| g.qty(k, Unit::Fraction).unwrap_or(d).max(0.0);
        let hours = |g: Get, k: &str, d: f32| g.qty(k, Unit::Time).map_or(d, |s| s / 3600.0);
        let (earth, ships, standing, expand) = (part("earth"), part("transports"), part("standing"), part("expand"));
        TradeRules {
            rival: g.str("rival").unwrap_or("the enemy").to_string(),
            peace: hours(g, "peace", 0.0),
            materials: g
                .map("materials")
                .iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.trim().parse().ok()?)))
                .collect(),
            swing: share(g, "swing", 0.3).min(0.9),
            reputation: share(g, "reputation", 0.2).min(0.9),
            refuses_below: g.qty("refuses_below", Unit::Fraction).map(|v| v * 100.0).filter(|v| *v > 0.0),
            selling: g.node("selling").map(|n| {
                let p = Get(n);
                Selling {
                    glut: share(p, "glut", 0.2),
                    stock: p.num("stock").unwrap_or(10.0).max(1.0),
                    materials: p.num("materials").unwrap_or(100.0).max(1.0),
                    below_purchase: share(p, "below_purchase", 0.95).min(1.0),
                }
            }),
            freight: g.node("freight").map(|n| {
                let p = Get(n);
                let load = p.num("load").unwrap_or(10.0).max(0.1);
                Freight { stock: p.num("stock").unwrap_or(40.0).max(load), load }
            }),
            demand_fade: hours(g, "demand_fade", 240.0).max(1.0),
            supply_jobs: g.bool("supply_jobs").unwrap_or(false),
            supply_from_earth: g.bool("supply_from_earth").unwrap_or(false),
            sales: share(g, "sales", 0.1),
            earth_price: share(earth, "price", 1.25),
            earth_time: hours(earth, "time", 120.0),
            earth_until: earth.str("until").map(str::to_string),
            gate: earth.node("gate").and_then(|n| {
                let p = Get(n);
                Some(Gate {
                    system: p.str("system")?.to_string(),
                    carrier: p.str("carrier").unwrap_or("Earth").to_string(),
                    color: p.nums("color").and_then(|v| <[f32; 3]>::try_from(v).ok()).unwrap_or([1.0; 3]),
                    text: p.str("text").unwrap_or("").to_string(),
                    lost_name: p.node("lost").and_then(|n| Get(n).str("name")).map(str::to_string),
                    lost_text: p.node("lost").and_then(|n| Get(n).str("text")).unwrap_or("").to_string(),
                })
            }),
            speed: ships.num("speed").unwrap_or(200.0).max(1.0),
            unload: hours(ships, "unload", 1.0),
            ambush_chance: share(ships, "ambush_chance", 0.05),
            defended: standing.num("defended").unwrap_or(10.0),
            lost: standing.num("lost").unwrap_or(-10.0),
            battle_won: standing.num("battle_won").unwrap_or(1.0),
            battle_lost: standing.num("battle_lost").unwrap_or(-2.0),
            pirates: g.node("pirates").map(|n| {
                let p = Get(n);
                Pirates {
                    raid: p.str("raid").unwrap_or("").to_string(),
                    base_raid: p.str("base_raid").unwrap_or("").to_string(),
                    fee: p.num("fee").unwrap_or(50_000.0),
                    below: p.num("below").unwrap_or(-40.0),
                    against_player: share(p, "against_player", 0.05),
                    against_rivals: share(p, "against_rivals", 0.005),
                    buys: share(p, "buys", 0.03),
                    share: share(p, "share", 0.5).min(1.0),
                }
            }),
            hangar: g.node("hangar").map(|n| {
                let p = Get(n);
                let id = |k: &str| p.str(k).unwrap_or("").to_string();
                let count = |k: &str, d: f32| p.num(k).unwrap_or(d).max(1.0) as u32;
                Hangar {
                    raid: id("raid"),
                    transfer: id("transfer"),
                    attack: id("attack"),
                    base_attack: id("base_attack"),
                    time: hours(p, "time", 120.0),
                    every: hours(p, "every", 144.0).max(1.0),
                    trip: hours(p, "trip", 24.0),
                    capacity: count("capacity", 6.0),
                    brings: count("brings", 2.0),
                    flight: count("flight", 2.0),
                    chance: share(p, "chance", 0.15),
                }
            }),
            fighters: g.node("fighters").map(|n| {
                let p = Get(n);
                Fighters {
                    cost: p.num("cost").unwrap_or(0.0),
                    max: p.num("max").unwrap_or(2.0).max(0.0) as u32,
                    chance: share(p, "chance", 0.1),
                    repel: share(p, "repel", 0.04),
                    loss: share(p, "loss", 0.02),
                    guard: share(p, "guard", 0.3),
                }
            }),
            expand_chance: share(expand, "chance", 0.05),
            expand_money: expand.num("money").unwrap_or(1.3).max(1.0),
            expand_reach: expand.num("reach").unwrap_or(5000.0),
            defection: g.num("defection").unwrap_or(0.0),
        }
    }

    /// The price of a unit of a raw resource (0 when the rules name none).
    pub fn material(&self, goods: &str) -> f32 {
        self.materials.iter().find(|(k, _)| k == goods).map_or(0.0, |(_, v)| *v)
    }
}

/// Schema of `corporations:` and `trade:`.
pub fn sections() -> Vec<Field> {
    let dict = |t: Ty| Ty::Dict(Box::new(t));
    let nums = || Ty::Dict(Box::new(Ty::Num));
    let share = || Ty::Qty(Unit::Fraction);
    vec![
        f(
            "corporations",
            dict(Ty::Def(vec![
                f("name", Ty::Text, "display name"),
                f("trade", Ty::Text, "what it does, in a few words"),
                f("money", Ty::Num, "its money at the start"),
                f("income", Ty::Num, "what its business elsewhere brings in every 30 days"),
                f("makes", nums(), "item: how many it likes to have in stock; none: a mining company"),
                f("rate", Ty::Num, "work an hour in one of its factories, against the items' prod_time (10)"),
                f("max_sites", Ty::Num, "the most sites it will own (3)"),
                f("color", Ty::Numbers(3), "its ships on a map with `objects: {ship}` (white)"),
                f(
                    "start",
                    Ty::List(Box::new(Ty::Struct(vec![
                        f("facility", Ty::Name, "a facility type"),
                        f("system", Ty::Name, "where"),
                    ]))),
                    "its sites when the campaign begins",
                ),
            ])),
            "companies with mines and factories of their own, who trade with the player",
        ),
        f(
            "trade",
            Ty::Struct(vec![
                f("rival", Ty::Text, "what the side a corporation goes over to is called (the enemy)"),
                f("peace", Ty::Qty(Unit::Time), "how long after the start nobody attacks the corporations (0)"),
                f("materials", nums(), "resource: the price of a unit between corporations"),
                f(
                    "freight",
                    Ty::Struct(vec![
                        f("stock", Ty::Num, "units of each material a factory keeps (40)"),
                        f("load", Ty::Num, "units one run brings, sent for when so much is gone (10)"),
                    ]),
                    "regular runs from the mines to the factories (none: only what the next item takes)",
                ),
                f("swing", share(), "how far stock and demand move a price (30%)"),
                f("reputation", share(), "the discount at the best standing, and the surcharge at the worst (20%)"),
                f("refuses_below", share(), "below this reputation a corporation sells the player nothing, and what only such ones make cannot be had (never)"),
                f(
                    "selling",
                    Ty::Struct(vec![
                        f("glut", share(), "how far selling a full stock of a thing fills the market for it (20%)"),
                        f("stock", Ty::Num, "a full stock of what no corporation makes (10)"),
                        f("materials", Ty::Num, "a full stock of a raw resource, in units (100)"),
                        f("below_purchase", share(), "the most one fetches, of what one costs to buy now (95%)"),
                    ]),
                    "what the player's goods fetch moves with stock, demand and what they sold lately (off: always sell_price)",
                ),
                f("demand_fade", Ty::Qty(Unit::Time), "the time in which half of a demand is forgotten (10d)"),
                f(
                    "supply_jobs",
                    Ty::Bool,
                    "parts and materials that a base's jobs lack are bought for it, and made first (no)",
                ),
                f(
                    "supply_from_earth",
                    Ty::Bool,
                    "what nobody here has in stock for a job comes from Earth, dearer, instead of waiting for a maker (no)",
                ),
                f("sales", share(), "chance a day that one of an item in stock is sold on the open market (10%)"),
                f(
                    "earth",
                    Ty::Struct(vec![
                        f("price", share(), "the price of what no corporation here has in stock (125%)"),
                        f("time", Ty::Qty(Unit::Time), "how long it takes to come (5d)"),
                        f("until", Ty::Name, "once this campaign flag is set, Earth is out of reach: nothing comes from there, nothing is sold there, and the companies build here what they still lack (never)"),
                        f(
                            "gate",
                            Ty::Struct(vec![
                                f("system", Ty::Name, "the system Earth's ships enter by: from there they fly the lanes"),
                                f("carrier", Ty::Text, "who flies them (Earth)"),
                                f("color", Ty::Numbers(3), "their colour on the map (white)"),
                                f("text", Ty::Text, "what the system's box says of it"),
                                f(
                                    "lost",
                                    Ty::Struct(vec![
                                        f("name", Ty::Text, "what the system is called then (as before)"),
                                        f("text", Ty::Text, "what its box says then"),
                                    ]),
                                    "the system once earth.until has cut it off",
                                ),
                            ]),
                            "the way to Earth on the map (none: its ships are not seen)",
                        ),
                    ]),
                    "purchases sent from Earth",
                ),
                f(
                    "transports",
                    Ty::Struct(vec![
                        f("speed", Ty::Num, "map units an hour of a corporation's supply transport (200)"),
                        f("unload", Ty::Qty(Unit::Time), "time to unload (1h)"),
                        f("ambush_chance", share(), "chance that a convoy with their materials is attacked (5%)"),
                    ]),
                    "purchases from a corporation's stock, and its materials",
                ),
                f(
                    "standing",
                    Ty::Struct(vec![
                        f("defended", Ty::Num, "its site or convoy was saved (10)"),
                        f("lost", Ty::Num, "its site or convoy was lost (-10)"),
                        f("battle_won", Ty::Num, "any battle won (1)"),
                        f("battle_lost", Ty::Num, "any battle lost (-2)"),
                    ]),
                    "changes of a corporation's standing (-100 to 100)",
                ),
                f(
                    "pirates",
                    Ty::Struct(vec![
                        f("raid", Ty::Name, "the raid sent at a facility"),
                        f("base_raid", Ty::Name, "the raid sent at a base"),
                        f("fee", Ty::Num, "what hiring them costs"),
                        f("below", Ty::Num, "the standing under which they are hired against the player (-40)"),
                        f("against_player", share(), "chance a day, once it is so low (5%)"),
                        f("against_rivals", share(), "chance a day that they are hired against a competitor (0.5%)"),
                        f("buys", share(), "chance a day that they buy from a corporation (3%)"),
                        f("share", share(), "the share of an item's stock they take (50%)"),
                    ]),
                    "raiders for hire",
                ),
                f(
                    "hangar",
                    Ty::Struct(vec![
                        f(
                            "raid",
                            Ty::Name,
                            "the raid that stands for the hangar on the map, with the mission to destroy it",
                        ),
                        f("transfer", Ty::Name, "the raid that brings craft from the rival"),
                        f("attack", Ty::Name, "the raid sent from it at a facility"),
                        f("base_attack", Ty::Name, "the raid sent from it at a base"),
                        f("time", Ty::Qty(Unit::Time), "time to build it (5d)"),
                        f("every", Ty::Qty(Unit::Time), "time between transfers (6d)"),
                        f("trip", Ty::Qty(Unit::Time), "how long a transfer is under way (24h)"),
                        f("capacity", Ty::Num, "craft it holds (6)"),
                        f("brings", Ty::Num, "craft one transfer brings (2)"),
                        f("flight", Ty::Num, "craft one attack takes (2)"),
                        f("chance", share(), "chance a day of an attack, with a flight ready (15%)"),
                    ]),
                    "the rival's hangar at a corporation that has changed sides",
                ),
                f(
                    "fighters",
                    Ty::Struct(vec![
                        f("cost", Ty::Num, "price of one"),
                        f("max", Ty::Num, "the most at one site (2)"),
                        f("chance", share(), "chance a day to buy one, for each attack suffered (10%)"),
                        f("repel", share(), "chance an hour that one drives off the attackers (4%)"),
                        f("loss", share(), "chance an hour that one is lost (2%)"),
                        f("guard", share(), "the share of the damage each prevents (30%)"),
                    ]),
                    "rockets a corporation buys to defend its sites",
                ),
                f(
                    "expand",
                    Ty::Struct(vec![
                        f("chance", share(), "chance a day to build when there is a need (5%)"),
                        f("money", Ty::Num, "money it must have, as a multiple of the cost (1.3)"),
                        f("reach", Ty::Num, "map units from a base of the player's (5000)"),
                    ]),
                    "building new sites",
                ),
                f("defection", Ty::Num, "added to the rival's aggression when one changes sides (0)"),
            ]),
            "how corporations do business",
        ),
    ]
}
