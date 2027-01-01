//! `base_types.<id>.capital`: a base type that is a **capital ship**.
//!
//! A carrier is a base that moves: it has a hangar, a store, module slots and a hull, all
//! of which `base_types` already describes. So a capital ship is not a new kind of thing in
//! the data or in the campaign; it is a base type with this extra block, which says how it
//! is bought, how it travels and what it is in a battle. Everything that works on bases
//! (stock, craft, sensors, raids, saves) works on it without knowing.

use crate::content::schema::{f, Field, Get, Ty, Unit};

/// How a capital ship differs from a base.
#[derive(Debug, Clone, PartialEq)]
pub struct CapitalDef {
    /// Its ship class in a battle (`ships.<id>`).
    pub class: String,
    /// Map units an hour.
    pub speed: f32,
    /// The base type its price is measured against, and the share of that type's price it
    /// costs (`price: {of: guard_base, share: 0.667}`). Without `of` it costs the base
    /// type's own `cost`.
    pub price_of: Option<String>,
    pub price_share: f32,
    /// How many are on offer when the campaign begins, and the hours after a purchase until
    /// the next has been built and has arrived.
    pub stock: u32,
    pub restock: f32,
    /// It holds the system it lies in, as a base does.
    pub claims: bool,
    /// It can be put on escort duty: it then joins battles near it.
    pub escort: bool,
    /// On escort duty, how far away (map units) it still reaches a convoy under attack.
    pub escort_range: f32,
    /// The share of a convoy's losses one escort prevents when nobody flies the battle.
    pub guard: f32,
    /// The mission flown when it is attacked; none: the raid's own.
    pub mission: Option<String>,
    /// The rival never goes for it (`safe: yes`).
    pub safe: bool,
    /// Money a month.
    pub upkeep: f32,
    /// Whose colours it flies in battle (none: its ship class's own), and whether it fights with the
    /// modules its class has rather than with those of the campaign: a ship taken from the enemy.
    pub faction: Option<String>,
    pub as_built: bool,
    /// Names given to new ships, in order; then the type's name and a number.
    pub names: Vec<String>,
}

impl CapitalDef {
    /// Reads the block from a base type, if it has one. `hours` turns a time into hours.
    pub(super) fn parse(g: Get, hours: impl Fn(Get, &str) -> Option<f32>) -> Option<CapitalDef> {
        let c = Get(g.node("capital")?);
        let price = c.node("price").map(Get);
        Some(CapitalDef {
            class: c.str("class").unwrap_or("").to_string(),
            speed: c.num("speed").unwrap_or(200.0).max(1.0),
            price_of: price.and_then(|p| p.str("of")).map(str::to_string),
            price_share: price.and_then(|p| p.qty("share", Unit::Fraction)).unwrap_or(1.0).max(0.0),
            stock: c.num("stock").unwrap_or(1.0).max(0.0) as u32,
            restock: hours(c, "restock").unwrap_or(1440.0).max(1.0),
            claims: c.bool("claims").unwrap_or(false),
            escort: c.bool("escort").unwrap_or(false),
            escort_range: c.num("escort_range").unwrap_or(0.0).max(0.0),
            guard: c.qty("guard", Unit::Fraction).unwrap_or(0.0).clamp(0.0, 1.0),
            mission: c.str("mission").map(str::to_string),
            safe: c.bool("safe").unwrap_or(false),
            upkeep: c.num("upkeep").unwrap_or(0.0),
            faction: c.str("faction").map(str::to_string),
            as_built: c.bool("as_built").unwrap_or(false),
            names: c.list("names"),
        })
    }

    /// Its keys.
    pub(super) fn schema() -> Vec<Field> {
        vec![
            f("class", Ty::Name, "the ship class it is in a battle"),
            f("speed", Ty::Num, "map units an hour (200)"),
            f(
                "price",
                Ty::Struct(vec![
                    f("of", Ty::Name, "the base type its price is measured against"),
                    f("share", Ty::Qty(Unit::Fraction), "the share of that type's price it costs (1)"),
                ]),
                "its price; without it the base type's cost",
            ),
            f("stock", Ty::Num, "how many are on offer at the start (1); 0: never for sale, only an event's deliver(<base type>) brings one"),
            f("restock", Ty::Qty(Unit::Time), "after a purchase, the time until the next is on offer (60d)"),
            f("claims", Ty::Bool, "it holds the system it lies in, as a base does (no)"),
            f("escort", Ty::Bool, "it can be put on escort duty and joins battles near it (no)"),
            f("escort_range", Ty::Num, "map units within which it reaches a convoy under attack (0)"),
            f("guard", Ty::Qty(Unit::Fraction), "the share of an unflown convoy's losses each escort prevents (0)"),
            f("mission", Ty::Name, "the mission flown when it is attacked (the raid's own)"),
            f("safe", Ty::Bool, "raids never go for it (no)"),
            f("upkeep", Ty::Num, "money a month"),
            f("faction", Ty::Name, "whose colours it flies in battle (its ship class's own)"),
            f("as_built", Ty::Bool, "it fights with its ship class's own guns, not with modules built at a base (no)"),
            f("names", Ty::List(Box::new(Ty::Text)), "names for new ships, in order"),
        ]
    }
}
