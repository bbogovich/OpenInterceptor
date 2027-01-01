//! # The transfers page
//!
//! With `logistics.carriers` the page that sends goods knows more than the next base: *From* and
//! *To* are any two places of the player's ([`Campaign::places`]), and it says how far apart they
//! are, when the goods arrive and by whose ship. A second list, `shipments`, shows the supply ships
//! and all that is on its way. A campaign without carriers keeps the page it had.
//!
//! What the player has chosen is a [`Shipping`]; every question about it goes to
//! [`crate::campaign::haulage`].

use super::*;
use crate::campaign::haulage::{carriers, listed, Carrier, Found, Means, Quote, ShipState};
use crate::campaign::logistics::Dest;
use crate::campaign::traffic::span;
use crate::content::screens::UiAction;

/// The choices of the transfers page.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Shipping {
    /// The current base, and how many there are, when they were made: with another one the page
    /// starts again from there.
    of: (usize, usize),
    from: Option<Dest>,
    to: Option<Dest>,
    /// The kind of ship. `None`: whichever is there first.
    by: Option<Means>,
}

impl Shipping {
    /// After facilities were taken off the list: `place` says where one is now.
    pub(super) fn follow(&mut self, place: impl Fn(usize) -> Option<usize>) {
        for d in [&mut self.from, &mut self.to] {
            if let Some(Dest::Facility(f)) = *d {
                *d = place(f).map(Dest::Facility);
            }
        }
    }
}

/// The place after `d` in `all` that is not `not`.
fn after(all: &[Dest], d: Dest, not: Dest) -> Option<Dest> {
    let at = all.iter().position(|x| *x == d).map_or(0, |n| n + 1);
    all.iter().cycle().skip(at).take(all.len()).copied().find(|x| *x != not)
}

/// With a capital first letter.
fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// A distance in light years.
fn light_years(ly: f32) -> String {
    format!("{ly:.1} ly")
}

impl StrategyScreen {
    /// The choices as they are for the current base.
    fn shipping(&self) -> Shipping {
        let of = (self.base, self.campaign.bases.len());
        if self.shipping.of == of {
            self.shipping
        } else {
            Shipping { of, ..Default::default() }
        }
    }

    /// Where goods go from and to: what is chosen, else the current base and the next place.
    /// `None`: there is only one place.
    pub(super) fn ways(&self, def: &StrategyDef) -> Option<[Dest; 2]> {
        let all = self.campaign.places(def);
        let s = self.shipping();
        let from = self.origin(def);
        let to = s.to.filter(|d| *d != from && all.contains(d)).or_else(|| after(&all, from, from))?;
        Some([from, to])
    }

    /// The place whose store the page shows.
    pub(super) fn origin(&self, def: &StrategyDef) -> Dest {
        let chosen = self.shipping().from.filter(|d| self.campaign.places(def).contains(d));
        chosen.unwrap_or(Dest::Base(self.base))
    }

    pub(super) fn ship_choice(&self) -> Option<Means> {
        self.shipping().by
    }

    /// The buttons of the page.
    pub(super) fn shipping_op(&mut self, def: &StrategyDef, action: &UiAction) {
        let Some((_, k)) = carriers(def) else {
            self.say("This campaign has no supply ships");
            return;
        };
        let (own, hired) = (k.own.is_some(), k.hired.is_some());
        let Some([from, to]) = self.ways(def) else {
            self.say("There is no other place to send to");
            return;
        };
        let all = self.campaign.places(def);
        let mut s = self.shipping();
        match action {
            UiAction::Origin => {
                // (The one it goes to steps aside when it is chosen as the start.)
                s.from = after(&all, from, from);
                s.to = Some(to);
            }
            UiAction::Swap => (s.from, s.to) = (Some(to), Some(from)),
            UiAction::Carrier => {
                s.by = match s.by {
                    None if own => Some(Means::Own),
                    None | Some(Means::Own) if hired => Some(Means::Hired),
                    _ => None,
                };
            }
            _ => s.to = after(&all, to, from),
        }
        // Another store: what was on the form is not in it.
        if s.from.is_some_and(|d| d != from) {
            self.cancel_order();
        }
        self.shipping = s;
    }

    /// What the form as it stands would take.
    fn quote(&self, def: &StrategyDef) -> Option<Result<Quote, String>> {
        let units: u32 = match self.order.of {
            Some((Tab::Transfer, _)) => self.order.lines.iter().map(|(_, n)| n).sum(),
            _ => 0,
        };
        Some(self.campaign.quote(def, self.ways(def)?, units as f32, self.ship_choice()))
    }

    /// The page's values for the screens (`origin`, `destination`, `distance`, `arrival`,
    /// `carrier`, `carrier_kind`); `None`: not one of them, or a campaign without carriers.
    pub(super) fn shipping_value(&self, def: &StrategyDef, name: &str) -> Option<String> {
        carriers(def)?;
        let c = &self.campaign;
        let quote = || self.quote(def);
        Some(match name {
            "origin" => c.place_name(def, self.origin(def)),
            "destination" => self.ways(def).map(|[_, to]| c.place_name(def, to)).unwrap_or_default(),
            // (Also when no ship can go just now.)
            "distance" => match self.ways(def).and_then(|w| c.light_years(def, w)) {
                Some(ly) if ly > 0.0 => light_years(ly),
                Some(_) => "Same system".into(),
                None => "-".into(),
            },
            "arrival" => match quote() {
                Some(Ok(q)) if q.ship.is_some() => span(q.hours),
                Some(Ok(_)) => "At once".into(),
                _ => "-".into(),
            },
            "carrier" => match quote() {
                None => "No other place".into(),
                Some(Err(why)) => sentence(&why),
                Some(Ok(q)) => match q.ship {
                    None => "Free".into(),
                    Some(Found::Own { .. }) => format!("Our supply ship: {:.1} {}", q.fuel, self.fuel_name(def)),
                    Some(Found::Hired { price, no_fuel }) => {
                        let ships = if q.ships > 1 { format!("{} hired ships", q.ships) } else { "Hired ship".into() };
                        let why = if no_fuel { " (no fuel for ours)" } else { "" };
                        format!("{ships}: ${}{why}", money(price * q.ships as f64))
                    }
                },
            },
            "carrier_kind" => match self.ship_choice() {
                None => "First to arrive".into(),
                Some(Means::Own) => "Our own ship".into(),
                Some(Means::Hired) => "Hired ship".into(),
            },
            _ => return None,
        })
    }

    fn fuel_name(&self, def: &StrategyDef) -> String {
        let fuel = carriers(def).and_then(|(l, k)| k.fuel.as_ref().map(|f| l.goods_name(f)));
        fuel.unwrap_or_else(|| "fuel".into())
    }

    /// The lines of the list `transfer`: what lies at the place the goods leave from.
    pub(super) fn origin_rows(&self, def: &StrategyDef) -> Vec<Row> {
        let from = self.origin(def);
        let mut rows = Vec::new();
        for (i, it) in def.items.iter().enumerate() {
            let n = self.campaign.sendable(def, from, i);
            if n > 0 {
                let row = Row::new(it.name.clone(), Act::None).order(Product::Item(i));
                rows.push(row.cells(vec![it.name.clone(), n.to_string(), String::new(), format!("{}", it.size)]));
            }
        }
        if rows.is_empty() {
            rows.push(Row::new("The store is empty".into(), Act::None));
        }
        rows
    }

    /// The list `shipments`: the supply ships, then what is on its way.
    pub(super) fn shipment_rows(&self, def: &StrategyDef) -> Vec<Row> {
        let Some((l, k)) = carriers(def) else {
            return vec![Row::new("Supply convoys are found by themselves here".into(), Act::None)];
        };
        let c = &self.campaign;
        let lg = &c.logistics;
        let mut rows: Vec<Row> = hire_row(c, def).into_iter().collect();
        if let Some(own) = &k.own {
            let home = self.origin(def);
            let text = format!("Buy a supply ship for {}: ${}", c.place_name(def, home), money(own.price as f64));
            let detail = format!(
                "{text}\nUpkeep ${} a month. It carries {:.0} units and is there in {}",
                money(own.upkeep as f64),
                own.capacity,
                span(own.delivery as f64)
            );
            rows.push(Row::new(text, Act::BuyShip(home)).detail(detail));
        }
        for s in &lg.ships {
            let place = |d| c.place_name(def, d);
            let state = match c.ship_state(s.id) {
                Some(ShipState::Building(h)) => format!("delivered in {}", span(h)),
                Some(ShipState::Empty(d)) if d == s.home => "on its way home".into(),
                Some(ShipState::Empty(d)) => format!("fetches goods at {}", place(d)),
                Some(ShipState::Carrying(d)) => format!("on its way to {}", place(d)),
                Some(ShipState::Idle) | None => "ready".into(),
            };
            let text = format!("Supply ship {} of {}: {state}", s.id + 1, place(s.home));
            rows.push(Row::new(text, Act::SellShip(s.id)));
        }
        // On its way, then what has not left.
        for v in lg.convoys.iter().filter(|v| !v.cargo.is_empty() && c.bound_for_player(v)) {
            let state = match v.waits {
                _ if v.held => "under attack".into(),
                Some(_) => "waits to unload".to_string(),
                None => format!("in {}", span(c.convoy_hours(l, v))),
            };
            let by = match (v.carrier, v.owner) {
                (Some(Carrier::Own(_)), _) => "our ship",
                (Some(Carrier::Hired), _) => "hired ship",
                (None, Some(_)) => "bought",
                (None, None) => "convoy",
            };
            let text = format!("{} to {}: {state} ({by})", listed(l, def, &v.cargo), c.place_name(def, v.to));
            rows.push(Row::new(text, Act::None));
        }
        for m in &lg.imports {
            let hours = (m.at - c.hours).max(0.0);
            let goods = listed(l, def, &[(m.goods.clone(), m.amount)]);
            rows.push(Row::new(
                format!("{goods} to {}: in {} (from Earth)", c.place_name(def, m.to), span(hours)),
                Act::None,
            ));
        }
        for (n, o) in lg.orders.iter().enumerate() {
            let goods = listed(l, def, &[(o.goods.clone(), o.amount)]);
            let state = match c.held(def, n) {
                Some(why) => c.why_held(&why),
                None if o.ship.is_some() => "our ship is coming for it".into(),
                None if o.packed => "leaves within the hour".into(),
                None => "not all in store yet".into(),
            };
            let (from, to) = (c.place_name(def, o.source), c.place_name(def, o.to));
            rows.push(Row::new(format!("{goods}, {from} to {to}: {state}"), Act::CancelShipment(n)));
        }
        rows
    }
}

/// The switch for hiring ships for automatic orders, where ships are for hire.
pub(super) fn hire_row(c: &Campaign, def: &StrategyDef) -> Option<Row> {
    let hired = carriers(def)?.1.hired.as_ref()?;
    let on = !c.logistics.own_ships_only;
    let state = if on { "hired when needed" } else { "our own only" };
    let price = format!("${} and ${} a light year", money(hired.fee as f64), money(hired.per_ly as f64));
    Some(Row::new(format!("Ships for automatic orders: {state} ({price})"), Act::HireShips(!on)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_place_goes_round_and_skips_the_other_end() {
        let all = [Dest::Base(0), Dest::Base(1), Dest::Facility(3)];
        assert_eq!(after(&all, Dest::Base(0), Dest::Base(1)), Some(Dest::Facility(3)));
        assert_eq!(after(&all, Dest::Facility(3), Dest::Base(0)), Some(Dest::Base(1)));
        assert_eq!(after(&all[..1], Dest::Base(0), Dest::Base(0)), None, "nowhere else to go");
    }

    #[test]
    fn a_chosen_facility_is_followed_when_others_go() {
        let mut s = Shipping { from: Some(Dest::Facility(2)), to: Some(Dest::Facility(0)), ..Default::default() };
        s.follow(|f| f.checked_sub(1));
        assert_eq!((s.from, s.to), (Some(Dest::Facility(1)), None));
    }
}
