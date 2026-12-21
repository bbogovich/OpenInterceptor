//! # Order forms and craft fitting
//!
//! What the management screens ask of a campaign beyond one-off purchases:
//!
//! * an **order form** ([`Campaign::place_order`]): several products with quantities, bought,
//!   sold, manufactured or transferred to another base in one go. The order either happens
//!   whole or not at all, so a form that cannot be paid for changes nothing.
//! * **fitting one hard point** ([`Campaign::fit_point`]): the item in it goes back to the
//!   base's store and another takes its place, or it is left empty.
//!
//! A craft's hard points are its hull's `slots`, in order, each `count` times; a point is
//! named by its slot kind and its number within that kind. [`Craft::fit`](super::Craft)
//! keeps the fitted items without gaps, so emptying a point moves later items of the same
//! kind up one.

use super::{Campaign, Delivery, Product, QUEUED};
use crate::content::strategy::StrategyDef;

/// What an order form does with its lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrderKind {
    Buy,
    Sell,
    Make,
    /// To this base (an index into `Campaign::bases`).
    Transfer(usize),
}

impl Campaign {
    /// Places an order at `base`: every line, or none of them. The error names the first
    /// line that could not be done.
    pub fn place_order(
        &mut self,
        def: &StrategyDef,
        base: usize,
        kind: OrderKind,
        lines: &[(Product, u32)],
    ) -> Result<(), String> {
        if lines.iter().all(|(_, n)| *n == 0) {
            return Err("nothing is on the order form".into());
        }
        // Each line checks money and room against what the lines before it left. Undoing a
        // half-done order by hand would repeat every rule backwards; putting the campaign
        // back as it was cannot go wrong, and orders are rare enough for the copy.
        let before = self.clone();
        for &(product, count) in lines.iter().filter(|(_, n)| *n > 0) {
            let done = match (kind, product) {
                (OrderKind::Buy, _) => self.buy(def, base, product, count),
                (OrderKind::Make, _) => self.manufacture(def, base, product, count),
                (OrderKind::Sell, Product::Item(i)) => self.sell(def, base, i, count),
                (OrderKind::Transfer(to), Product::Item(i)) => self.transfer(def, base, to, i, count),
                _ => Err("only items in store can be sold or transferred".into()),
            };
            if let Err(e) = done {
                *self = before;
                let what = match product {
                    Product::Item(i) => def.items[i].name.as_str(),
                    Product::Hull(h) => def.hulls[h].id.as_str(),
                    Product::Pilot(_) => "pilot",
                };
                return Err(format!("{what}: {e}"));
            }
        }
        Ok(())
    }

    /// How many of an item one base has in store.
    pub fn stock_at(&self, base: usize, item: usize) -> u32 {
        let stock = self.bases.get(base).map(|b| b.stock.as_slice()).unwrap_or_default();
        stock.iter().find(|(i, _)| *i == item).map_or(0, |(_, n)| *n)
    }

    /// What a form's lines come to: the cost of a purchase, the proceeds of a sale (0 for
    /// production, paid unit by unit, and transfers).
    pub fn order_total(def: &StrategyDef, kind: OrderKind, lines: &[(Product, u32)]) -> f64 {
        lines
            .iter()
            .map(|&(p, n)| {
                let each = match (kind, p) {
                    (OrderKind::Buy, Product::Item(i)) => def.items[i].cost,
                    (OrderKind::Buy, Product::Hull(h)) => def.hulls[h].cost,
                    (OrderKind::Sell, Product::Item(i)) => def.items[i].sell_price,
                    _ => 0.0,
                };
                each as f64 * n as f64
            })
            .sum()
    }

    /// Sends items from one base's store to another's. They leave at once and travel as a
    /// purchase does: with `shipments:` they wait for a freighter, else they take
    /// `economy.delivery`. The other base must have room for them.
    pub fn transfer(
        &mut self,
        def: &StrategyDef,
        from: usize,
        to: usize,
        item: usize,
        count: u32,
    ) -> Result<(), String> {
        if from == to || to >= self.bases.len() {
            return Err("choose another base to send it to".into());
        }
        if let Some(room) = self.room(def, to) {
            if def.items[item].size * count as f32 > room + 1e-3 {
                return Err(format!("no room for that at {}", self.bases[to].name));
            }
        }
        if !self.take_stock(from, item, count) {
            return Err("not that many in store".into());
        }
        self.deliveries.push(Delivery {
            product: Product::Item(item),
            base: to,
            count,
            arrive_at: if def.shipments.is_some() { QUEUED } else { self.hours + def.delivery as f64 },
            held: false,
        });
        Ok(())
    }

    /// The items a craft's hard points of `kind` can take now: what its base has enough of
    /// in store (a missile point needs a full rack), costliest first.
    pub fn fitting_items(&self, def: &StrategyDef, craft: usize, kind: &str) -> Vec<usize> {
        let mut out: Vec<usize> = self.bases[self.craft[craft].base]
            .stock
            .iter()
            .filter(|(i, n)| def.items[*i].kind == kind && *n >= def.items[*i].rounds.max(1))
            .map(|(i, _)| *i)
            .collect();
        out.sort_by(|a, b| def.items[*b].cost.total_cmp(&def.items[*a].cost));
        out
    }

    /// Puts `item` in hard point `n` of slot `kind`, or empties it (`None`). What was there
    /// goes back into the base's store.
    pub fn fit_point(
        &mut self,
        def: &StrategyDef,
        craft: usize,
        kind: &str,
        n: usize,
        item: Option<usize>,
    ) -> Result<(), String> {
        let cr = self.craft.get(craft).ok_or("no such craft")?;
        if cr.away.is_some() {
            return Err(format!("{} is away", cr.name));
        }
        let points = def.hulls[cr.hull].slots.iter().find(|(k, _)| k == kind).map_or(0, |(_, c)| *c as usize);
        if n >= points {
            return Err("this craft has no such hard point".into());
        }
        let base = cr.base;
        // Where the n-th item of this kind sits in the fit (none: the point is empty).
        let at = cr.fit.iter().enumerate().filter(|(_, (k, _))| k == kind).map(|(i, _)| i).nth(n);
        let old = at.map(|i| self.craft[craft].fit[i].1);
        if old == item {
            return Ok(());
        }
        if let Some(new) = item {
            if def.items[new].kind != kind {
                return Err(format!("{} does not go in a {kind} hard point", def.items[new].name));
            }
            // Taken first: when there is not enough, nothing has changed yet.
            if !self.take_stock(base, new, def.items[new].rounds.max(1)) {
                return Err(format!("not enough {} in store", def.items[new].name));
            }
        }
        match (at, item) {
            (Some(i), Some(new)) => self.craft[craft].fit[i].1 = new,
            (Some(i), None) => {
                self.craft[craft].fit.remove(i);
            }
            (None, Some(new)) => self.craft[craft].fit.push((kind.to_string(), new)),
            (None, None) => {}
        }
        if let Some(old) = old {
            self.add_stock(base, old, def.items[old].rounds.max(1));
        }
        Ok(())
    }

    /// Empties every hard point of a craft into its base's store: it flies its class's own
    /// fit again.
    pub fn clear_fit(&mut self, def: &StrategyDef, craft: usize) -> Result<(), String> {
        let cr = self.craft.get_mut(craft).ok_or("no such craft")?;
        if cr.away.is_some() {
            return Err(format!("{} is away", cr.name));
        }
        let base = cr.base;
        for (_, item) in std::mem::take(&mut cr.fit) {
            self.add_stock(base, item, def.items[item].rounds.max(1));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::tests::sample;

    #[test]
    fn an_order_happens_whole_or_not_at_all() {
        let (d, mut c) = sample();
        let laser = Product::Item(d.item("laser").unwrap());
        let money = c.money;
        // 1,000 a laser and 100,000 a rocket: the second line cannot be paid for, so the
        // first one is undone.
        let too_much = [(laser, 1), (Product::Hull(0), 11)];
        assert!(c.place_order(&d, 0, OrderKind::Buy, &too_much).unwrap_err().starts_with("rocket: "));
        assert_eq!((c.money, c.deliveries.len()), (money, 0));
        let order = [(laser, 3), (Product::Hull(0), 1)];
        assert_eq!(Campaign::order_total(&d, OrderKind::Buy, &order), 103_000.0);
        c.place_order(&d, 0, OrderKind::Buy, &order).unwrap();
        assert_eq!((c.money, c.deliveries.len()), (money - 103_000.0, 2));
        assert!(c.place_order(&d, 0, OrderKind::Buy, &[(laser, 0)]).is_err(), "an empty form");
        // The two in store are sold; a third is not there.
        assert!(c.place_order(&d, 0, OrderKind::Sell, &[(laser, 3)]).is_err());
        c.place_order(&d, 0, OrderKind::Sell, &[(laser, 2)]).unwrap();
        assert_eq!(c.money, money - 102_000.0);
    }

    #[test]
    fn a_transfer_leaves_one_store_and_reaches_the_other() {
        let (d, mut c) = sample();
        let laser = d.item("laser").unwrap();
        assert!(c.transfer(&d, 0, 0, laser, 1).is_err(), "not to the same base");
        assert!(c.transfer(&d, 0, 1, laser, 1).is_err(), "there is no second base");
        c.build_base(&d, 0, 1, "Outpost").unwrap();
        assert!(c.transfer(&d, 0, 1, laser, 3).is_err(), "only two in store");
        c.place_order(&d, 0, OrderKind::Transfer(1), &[(Product::Item(laser), 2)]).unwrap();
        assert!(c.bases[0].stock.is_empty(), "they leave at once");
        c.advance(&d, d.delivery as f64 + 1.0);
        assert_eq!(c.bases[1].stock, vec![(laser, 2)]);
    }

    #[test]
    fn hard_points_are_fitted_one_at_a_time() {
        let (d, mut c) = sample();
        let laser = d.item("laser").unwrap();
        assert_eq!(c.fitting_items(&d, 0, "beam"), vec![laser]);
        assert!(c.fitting_items(&d, 0, "missile").is_empty());
        c.fit_point(&d, 0, "beam", 1, Some(laser)).unwrap();
        assert_eq!((c.craft[0].fit.len(), c.stock_of(laser)), (1, 1));
        assert!(c.fit_point(&d, 0, "beam", 2, Some(laser)).is_err(), "a rocket has two beam points");
        assert!(c.fit_point(&d, 0, "missile", 0, None).is_err(), "and no missile point");
        // Fitting what is already there changes nothing, even with the store empty.
        c.fit_point(&d, 1, "beam", 0, Some(laser)).unwrap();
        c.fit_point(&d, 0, "beam", 0, Some(laser)).unwrap();
        assert_eq!((c.craft[0].fit.len(), c.stock_of(laser)), (1, 0));
        // Emptied: back in the store.
        c.fit_point(&d, 0, "beam", 0, None).unwrap();
        c.clear_fit(&d, 1).unwrap();
        assert_eq!(c.stock_of(laser), 2);
        // A craft on its way to a contact is not in the hangar.
        c.craft[0].away = Some((1, [0.0, 0.0]));
        assert!(c.fit_point(&d, 0, "beam", 0, Some(laser)).is_err());
        assert!(c.clear_fit(&d, 0).is_err());
    }
}
