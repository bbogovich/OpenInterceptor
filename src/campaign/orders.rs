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

use super::haulage::Means;
use super::logistics::Dest;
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
    /// With `logistics.carriers`: from any place of the player's to any other, by whichever ship
    /// is there first or by the kind asked for.
    Send {
        from: Dest,
        to: Dest,
        by: Option<Means>,
    },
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
        // Craft from the last to the first: each one sold moves up those after it.
        let mut lines: Vec<(Product, u32)> = lines.iter().copied().filter(|(_, n)| *n > 0).collect();
        lines.sort_by_key(|(p, _)| match p {
            Product::Craft(k) => std::cmp::Reverse(*k),
            _ => std::cmp::Reverse(0),
        });
        for (product, count) in lines {
            let done = match (kind, product) {
                (OrderKind::Buy, _) => self.buy(def, base, product, count),
                (OrderKind::Make, _) => self.manufacture(def, base, product, count),
                (OrderKind::Sell, Product::Item(i)) => self.sell(def, base, i, count),
                (OrderKind::Sell, Product::Craft(k)) => self.sell_craft(def, k),
                (OrderKind::Transfer(to), Product::Item(i)) => self.transfer(def, base, to, i, count),
                (OrderKind::Send { from, to, by }, Product::Item(i)) => self.send(def, [from, to], i, count, by),
                _ => Err("only items in store can be sold or transferred".into()),
            };
            if let Err(e) = done {
                *self = before;
                let what = match product {
                    Product::Item(i) => def.items[i].name.as_str(),
                    Product::Hull(h) => def.hulls[h].id.as_str(),
                    Product::Pilot(_) => "pilot",
                    Product::Craft(_) => "craft",
                };
                return Err(format!("{what}: {e}"));
            }
        }
        Ok(())
    }

    /// What selling craft `k` as it stands brings (`economy.craft_sale`: the share of its
    /// hull's price, and of its equipment's); 0 where craft are not sold.
    pub fn craft_value(&self, def: &StrategyDef, k: usize) -> f64 {
        let Some(c) = self.craft.get(k) else { return 0.0 };
        let fitted = self.fit_worth(def, &c.fit);
        let [hull, equipment] = def.craft_sale;
        def.hulls[c.hull].cost as f64 * hull as f64 + fitted * equipment as f64
    }

    /// Sells craft `k` with what it carries. Its pilot stays.
    fn sell_craft(&mut self, def: &StrategyDef, k: usize) -> Result<(), String> {
        let value = self.craft_value(def, k);
        match self.craft.get(k) {
            Some(c) if c.away.is_some() => return Err(format!("{} is not at its base", c.name)),
            Some(_) if value > 0.0 => {}
            _ => return Err("only items in store can be sold".into()),
        }
        self.money += value;
        self.remove_craft(k);
        Ok(())
    }

    /// How many of an item one base has in store.
    pub fn stock_at(&self, base: usize, item: usize) -> u32 {
        let stock = self.bases.get(base).map(|b| b.stock.as_slice()).unwrap_or_default();
        stock.iter().find(|(i, _)| *i == item).map_or(0, |(_, n)| *n)
    }

    /// What a form's lines come to: the cost of a purchase, the proceeds of a sale (0 for
    /// production, paid unit by unit, and transfers).
    pub fn order_total(&self, def: &StrategyDef, base: usize, kind: OrderKind, lines: &[(Product, u32)]) -> f64 {
        lines
            .iter()
            .map(|&(p, n)| match (kind, p) {
                (OrderKind::Buy, _) => self.purchase_cost(def, base, p, n),
                (OrderKind::Sell, Product::Item(i)) => self.sale_value(def, i, n),
                (OrderKind::Sell, Product::Craft(k)) => self.craft_value(def, k),
                _ => 0.0,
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
        if super::haulage::carriers(def).is_some() {
            return self.send(def, [Dest::Base(from), Dest::Base(to)], item, count, None);
        }
        if self.bases[from].ship.is_some() || self.bases[to].ship.is_some() {
            return self.load(def, from, to, item, count);
        }
        if let Some(room) = self.room(def, to) {
            if def.items[item].size * count as f32 > room + 1e-3 {
                return Err(format!("no room for that at {}", self.bases[to].name));
            }
        }
        if !self.take_on_hand(def, from, item, count) {
            return Err("not that many in store".into());
        }
        self.deliveries.push(Delivery {
            product: Product::Item(item),
            base: to,
            count,
            arrive_at: if def.shipments.is_some() { QUEUED } else { self.hours + def.delivery as f64 },
            held: false,
            from_parts: false,
            // (An outpost's freighter, where there are any, puts its own here when it loads.)
            from: def.shipments.is_none().then(|| self.bases[from].system),
        });
        Ok(())
    }

    /// Whether the player's people can use an item they have: one marked `study` only once
    /// the topic that unlocks it is known.
    pub fn understood(&self, def: &StrategyDef, item: usize) -> bool {
        let it = &def.items[item];
        !it.study || def.unlocked_by(&format!("items.{}", it.id)).is_none_or(|t| self.known[t])
    }

    /// How many rounds of missile `item` are missing from the racks of `craft`.
    pub fn short_of(&self, craft: usize, item: usize) -> u32 {
        let short = self.craft.get(craft).map_or(&[][..], |c| &c.short);
        short.iter().find(|(i, _)| *i == item).map_or(0, |(_, n)| *n)
    }

    /// The items a craft's hard points of `kind` can take now: what its base has enough of
    /// in store (a missile point needs a full rack), costliest first.
    pub fn fitting_items(&self, def: &StrategyDef, craft: usize, kind: &str) -> Vec<usize> {
        // (With `rounds_spent` a rack can also be loaded in part.)
        let part = def.craft_damage.is_some_and(|c| c.rounds_spent);
        let mut out: Vec<usize> = self.bases[self.craft[craft].base]
            .stock
            .iter()
            .filter(|(i, n)| {
                let need = if part { 1 } else { def.items[*i].rounds.max(1) };
                def.items[*i].kind == kind && *n >= need && self.understood(def, *i)
            })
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
            // (The same missile again fills up its racks.)
            self.reload(def, craft);
            return Ok(());
        }
        if item.is_none() && def.hulls[self.craft[craft].hull].fixed.iter().any(|f| f == kind) {
            return Err(def.words.cannot_remove.clone());
        }
        if let Some(new) = item {
            if def.items[new].kind != kind {
                return Err(format!("{} does not go in a {kind} hard point", def.items[new].name));
            }
            if !self.understood(def, new) {
                return Err(format!("nobody knows yet how to work a {}", def.items[new].name));
            }
            // Taken first: when there is not enough, nothing has changed yet.
            // With `rounds_spent` a rack can also be loaded in part.
            let full = def.items[new].rounds.max(1);
            let have = self.bases[base].stock.iter().find(|(i, _)| *i == new).map_or(0, |(_, n)| *n);
            let part = def.craft_damage.is_some_and(|c| c.rounds_spent) && have > 0;
            let load = if part { full.min(have) } else { full };
            if !self.take_stock(base, new, load) {
                return Err(format!("not enough {} in store", def.items[new].name));
            }
            if load < full {
                self.craft[craft].add_short(new, full - load);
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
        // An emptied hard point is free for the basic issue again.
        self.craft[craft].bare.retain(|b| b != kind);
        if let Some(old) = old {
            self.stow(def, craft, old);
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
        let fixed = &def.hulls[cr.hull].fixed;
        let (keep, out): (Vec<_>, Vec<_>) =
            std::mem::take(&mut cr.fit).into_iter().partition(|(k, _)| fixed.contains(k));
        cr.fit = keep;
        cr.bare.clear();
        for (_, item) in out {
            self.stow(def, craft, item);
        }
        Ok(())
    }
}

/// Names and saved fits.
impl Campaign {
    /// A name as it is kept: without spaces around it, not empty, not too long.
    fn tidy_name(name: &str) -> Result<String, String> {
        let name = name.trim();
        match name.chars().count() {
            0 => Err("a name needs at least one letter".into()),
            n if n > super::NAME_LETTERS => Err(format!("at most {} letters", super::NAME_LETTERS)),
            _ => Ok(name.to_string()),
        }
    }

    /// Names craft `k`; another craft must not have the name.
    pub fn rename_craft(&mut self, k: usize, name: &str) -> Result<(), String> {
        let name = Self::tidy_name(name)?;
        if self.craft.iter().enumerate().any(|(j, c)| j != k && c.name == name) {
            return Err(format!("another ship is called {name}"));
        }
        self.craft.get_mut(k).ok_or("no such craft")?.name = name;
        Ok(())
    }

    /// Names a base; another base must not have the name.
    pub fn rename_base(&mut self, base: usize, name: &str) -> Result<(), String> {
        let name = Self::tidy_name(name)?;
        if self.bases.iter().enumerate().any(|(j, b)| j != base && b.name == name) {
            return Err(format!("another base is called {name}"));
        }
        self.bases.get_mut(base).ok_or("no such base")?.name = name;
        Ok(())
    }

    /// Names a pilot; another pilot must not have the name (the original refuses it too).
    pub fn rename_pilot(&mut self, pilot: usize, name: &str) -> Result<(), String> {
        let name = Self::tidy_name(name)?;
        if self.pilots.iter().enumerate().any(|(j, p)| j != pilot && p.name == name) {
            return Err(format!("another pilot is called {name}"));
        }
        self.pilots.get_mut(pilot).ok_or("no such pilot")?.name = name;
        Ok(())
    }

    /// Saves craft `k`'s fit under a name for its hull; one of that name is replaced.
    pub fn save_config(&mut self, k: usize, name: &str) -> Result<(), String> {
        let name = Self::tidy_name(name)?;
        let cr = self.craft.get(k).ok_or("no such craft")?;
        if cr.fit.is_empty() {
            return Err("nothing is fitted".into());
        }
        let new = super::ShipConfig { name, hull: cr.hull, fit: cr.fit.clone() };
        match self.configs.iter_mut().find(|c| c.hull == new.hull && c.name == new.name) {
            Some(old) => *old = new,
            None => self.configs.push(new),
        }
        Ok(())
    }

    /// Fits craft `k` with a saved fit, as far as its base's store has the items. Returns
    /// the names of those it lacks.
    pub fn apply_config(&mut self, def: &StrategyDef, k: usize, config: usize) -> Result<Vec<String>, String> {
        let cf = self.configs.get(config).ok_or("no such configuration")?.clone();
        if self.craft.get(k).ok_or("no such craft")?.hull != cf.hull {
            return Err("that is for another class of ship".into());
        }
        self.clear_fit(def, k)?;
        let mut missing = Vec::new();
        for (kind, item) in &cf.fit {
            // The first free hard point of the kind (one left out leaves no gap).
            let n = self.craft[k].fit.iter().filter(|(s, _)| s == kind).count();
            if self.fit_point(def, k, kind, n, Some(*item)).is_err() {
                missing.push(def.items[*item].name.clone());
            }
        }
        Ok(missing)
    }

    /// Forgets a saved fit.
    pub fn delete_config(&mut self, config: usize) -> Result<(), String> {
        if config >= self.configs.len() {
            return Err("no such configuration".into());
        }
        self.configs.remove(config);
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
        assert_eq!(c.order_total(&d, 0, OrderKind::Buy, &order), 103_000.0);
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
    fn a_fit_is_saved_and_put_on_another_ship_as_far_as_the_store_goes() {
        let (d, mut c) = sample();
        let laser = d.item("laser").unwrap();
        let kind = d.items[laser].kind.clone();
        assert!(c.save_config(0, "Empty").is_err(), "nothing fitted");
        c.fit_point(&d, 0, &kind, 0, Some(laser)).unwrap();
        assert!(c.save_config(0, "  ").is_err(), "no name");
        c.save_config(0, " Gunner ").unwrap();
        c.save_config(0, "Gunner").unwrap();
        assert_eq!((c.configs.len(), c.configs[0].name.as_str()), (1, "Gunner"), "the same name replaces it");
        // It survives a save and a load.
        let back = crate::campaign::save::read(&crate::campaign::save::write(&c, &d, "x", &[]), &d, &[]).unwrap();
        assert_eq!(back.configs, c.configs);
        assert!(c.apply_config(&d, 1, 0).unwrap().is_empty());
        assert_eq!(c.craft[1].fit, c.craft[0].fit);
        // With the store empty the same order says what is missing.
        c.clear_fit(&d, 1).unwrap();
        c.bases[0].stock.clear();
        assert_eq!(c.apply_config(&d, 1, 0).unwrap(), [d.items[laser].name.clone()]);
        c.delete_config(0).unwrap();
        assert!(c.apply_config(&d, 1, 0).is_err());
    }

    #[test]
    fn names_are_tidied_and_not_given_twice() {
        let (_, mut c) = sample();
        c.rename_craft(0, "  Night Hawk ").unwrap();
        assert_eq!(c.craft[0].name, "Night Hawk");
        assert!(c.rename_craft(1, "Night Hawk").unwrap_err().contains("another ship"));
        c.rename_craft(0, "Night Hawk").unwrap();
        assert!(c.rename_base(0, &"x".repeat(60)).is_err());
        c.rename_base(0, "Outer Gate").unwrap();
        let other = c.pilots[1].name.clone();
        assert!(c.rename_pilot(0, &other).is_err());
        assert!(c.rename_pilot(99, "Nobody").is_err());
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
