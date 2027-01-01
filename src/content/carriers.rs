//! # Carriers: whose ships move the player's goods, and what a trip costs
//!
//! Without `logistics.carriers` supply convoys are free and there is always one to be had. With
//! it a trip between two stars needs a ship:
//!
//! * an **own** supply ship, bought once and kept for a monthly upkeep that pays its crew. A trip
//!   burns `fuel`; it flies one at a time and has to fly back;
//! * a **hired** one: no upkeep and no fuel, but a price for every trip, the higher the farther.
//!
//! ```yaml
//! logistics:
//!   carriers:
//!     fuel: cosmium
//!     own: {price: 250000, upkeep: 12000, delivery: 3d, resale: 50%, capacity: 120, speed: 60, burns: 1}
//!     hired: {fee: 5000, per_ly: 4000, capacity: 120, speed: 60}
//!     bundle: {part: 25%, wait: 24h, barred: 10d}
//!     prefer_own: 2d
//! ```
//!
//! What happens with them is in `campaign::haulage`.

use super::schema::{f, Field, Get, Ty, Unit};
use crate::formats::yaml::Node;

/// `carriers.own`: a supply ship of the player's.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnShip {
    pub price: f32,
    /// What it costs each month, its crew's pay included.
    pub upkeep: f32,
    /// Hours from buying one until it can fly.
    pub delivery: f32,
    /// The share of the price that selling it brings.
    pub resale: f32,
    /// Units of goods it carries.
    pub capacity: f32,
    /// Map units an hour.
    pub speed: f32,
    /// Units of the fuel for each light year of a trip with cargo.
    pub burns: f32,
}

/// `carriers.hired`: a ship hired for one trip.
#[derive(Debug, Clone, PartialEq)]
pub struct HiredShip {
    pub fee: f32,
    /// And so much for each light year.
    pub per_ly: f32,
    pub capacity: f32,
    pub speed: f32,
}

/// `logistics.carriers`.
#[derive(Debug, Clone, PartialEq)]
pub struct Carriers {
    /// The goods own ships burn (a resource, a component or an item); `None`: they need none.
    pub fuel: Option<String>,
    /// `None`: supply ships are not for sale.
    pub own: Option<OwnShip>,
    /// `None`: none are for hire.
    pub hired: Option<HiredShip>,
    /// Goods ordered automatically leave when they fill this part of a ship ...
    pub bundle_part: f32,
    /// ... or when the first of them has waited this many hours.
    pub bundle_wait: f32,
    /// Hours that an automatic order the player cancelled is not given to the same place again.
    pub barred: f32,
    /// Hours by which the player's own goods may come later than bought ones and still be taken.
    pub prefer_own: f32,
}

impl Carriers {
    /// Reads the block. `convoy`: what a convoy carries and how fast it flies, which is what
    /// ships do that say nothing else; `known`: whether goods or an item of that id exist.
    pub fn parse(n: &Node, convoy: (f32, f32), known: &dyn Fn(&str) -> bool, errors: &mut Vec<String>) -> Carriers {
        let g = Get(n);
        let fuel = g.str("fuel").map(str::to_string);
        if let Some(x) = fuel.as_ref().filter(|x| !known(x)) {
            errors.push(format!("logistics.carriers.fuel: no goods or item '{x}'"));
        }
        // (At least 1 of each: a ship that carries nothing would never get an order done.)
        let load = |g: Get| {
            let or = |k: &str, d: f32| g.num(k).unwrap_or(d).max(1.0);
            (or("capacity", convoy.0), or("speed", convoy.1))
        };
        let own = g.node("own").map(Get).map(|g| {
            let (capacity, speed) = load(g);
            OwnShip {
                price: g.num("price").unwrap_or(0.0).max(0.0),
                upkeep: g.num("upkeep").unwrap_or(0.0).max(0.0),
                delivery: g.qty("delivery", Unit::Time).unwrap_or(0.0).max(0.0) / 3600.0,
                resale: g.qty("resale", Unit::Fraction).unwrap_or(0.5).clamp(0.0, 1.0),
                capacity,
                speed,
                burns: g.num("burns").unwrap_or(1.0).max(0.0),
            }
        });
        let hired = g.node("hired").map(Get).map(|g| {
            let (capacity, speed) = load(g);
            HiredShip {
                fee: g.num("fee").unwrap_or(0.0).max(0.0),
                per_ly: g.num("per_ly").unwrap_or(0.0).max(0.0),
                capacity,
                speed,
            }
        });
        if own.is_none() && hired.is_none() {
            errors.push("logistics.carriers: neither own nor hired: nothing could be moved".into());
        }
        let b = g.node("bundle").map(Get);
        Carriers {
            fuel,
            own,
            hired,
            bundle_part: b.and_then(|b| b.qty("part", Unit::Fraction)).unwrap_or(0.25).clamp(0.0, 1.0),
            bundle_wait: b.and_then(|b| b.qty("wait", Unit::Time)).map_or(24.0, |s| s.max(0.0) / 3600.0),
            barred: b.and_then(|b| b.qty("barred", Unit::Time)).map_or(240.0, |s| s.max(0.0) / 3600.0),
            prefer_own: g.qty("prefer_own", Unit::Time).map_or(0.0, |s| s.max(0.0) / 3600.0),
        }
    }

    /// What hiring one for a trip of `ly` light years costs.
    pub fn hire_price(&self, ly: f32) -> Option<f64> {
        self.hired.as_ref().map(|h| (h.fee + h.per_ly * ly).round() as f64)
    }

    /// The fuel an own ship burns over `ly` light years.
    pub fn fuel_for(&self, ly: f32) -> f32 {
        match (&self.fuel, &self.own) {
            (Some(_), Some(o)) => o.burns * ly,
            _ => 0.0,
        }
    }
}

/// The schema of the block.
pub fn schema() -> Field {
    let capacity = || f("capacity", Ty::Num, "units of goods it carries (vessels x cargo_capacity)");
    let speed = || f("speed", Ty::Num, "map units an hour (convoy_speed)");
    f(
        "carriers",
        Ty::Struct(vec![
            f("fuel", Ty::Name, "the goods or item own ships burn (none: they need no fuel)"),
            f(
                "own",
                Ty::Struct(vec![
                    f("price", Ty::Num, "what a supply ship costs"),
                    f("upkeep", Ty::Num, "and each month, its crew's pay included"),
                    f("delivery", Ty::Qty(Unit::Time), "time from buying one until it can fly (0)"),
                    f("resale", Ty::Qty(Unit::Fraction), "the share of the price selling it brings (50 %)"),
                    capacity(),
                    speed(),
                    f("burns", Ty::Num, "units of fuel for each light year with cargo (1)"),
                ]),
                "supply ships of the player's own (none: not for sale)",
            ),
            f(
                "hired",
                Ty::Struct(vec![
                    f("fee", Ty::Num, "what hiring a ship for one trip costs"),
                    f("per_ly", Ty::Num, "and for each light year of it"),
                    capacity(),
                    speed(),
                ]),
                "ships hired for one trip (none: not for hire)",
            ),
            f(
                "bundle",
                Ty::Struct(vec![
                    f(
                        "part",
                        Ty::Qty(Unit::Fraction),
                        "goods ordered automatically leave when they fill this part of a ship (25 %)",
                    ),
                    f("wait", Ty::Qty(Unit::Time), "or when the first of them has waited this long (24h)"),
                    f(
                        "barred",
                        Ty::Qty(Unit::Time),
                        "an automatic order the player cancels is not given to the same place again for so long (10d)",
                    ),
                ]),
                "how automatic orders share a ship",
            ),
            f(
                "prefer_own",
                Ty::Qty(Unit::Time),
                "goods of the player's own are taken before bought ones unless they come this much later (0: whatever is there first)",
            ),
        ]),
        "moving the player's goods needs a ship, own or hired (none: supply convoys are free)",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (Carriers, Vec<String>) {
        let mut errors = Vec::new();
        let n = crate::formats::yaml::parse(text).unwrap();
        let c = Carriers::parse(&n, (120.0, 60.0), &|x| x == "cosmium", &mut errors);
        (c, errors)
    }

    #[test]
    fn a_trip_costs_fuel_or_money() {
        let (c, e) =
            read("fuel: cosmium\nown: {price: 250000, burns: 2, delivery: 2d}\nhired: {fee: 5000, per_ly: 4000}\n");
        assert!(e.is_empty(), "{e:?}");
        assert_eq!((c.hire_price(2.5), c.fuel_for(2.5)), (Some(15_000.0), 5.0));
        let own = c.own.unwrap();
        assert_eq!((own.capacity, own.speed, own.delivery), (120.0, 60.0, 48.0), "as a convoy, where nothing is said");
        assert_eq!((c.bundle_part, c.bundle_wait, c.prefer_own), (0.25, 24.0, 0.0));
    }

    #[test]
    fn mistakes_are_reported() {
        let (c, e) = read("fuel: coal\nbundle: {part: 50%, wait: 12h}\nprefer_own: 2d\n");
        assert!(e.iter().any(|e| e.contains("coal")) && e.iter().any(|e| e.contains("neither")), "{e:?}");
        assert_eq!((c.bundle_part, c.bundle_wait, c.hire_price(1.0)), (0.5, 12.0, None));
        assert_eq!(c.prefer_own, 48.0);
        assert_eq!(c.fuel_for(3.0), 0.0, "no own ships, nothing to burn");
    }
}
