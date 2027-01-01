//! # Sources: where the goods that somebody lacks come from
//!
//! With `logistics.carriers` a facility belongs to no base. Whatever lacks something, a base for
//! its jobs or a facility for its work, gets it from the source it **arrives from first**, the
//! cheaper of two that are equally fast:
//!
//! 1. its own store (then it lacks nothing);
//! 2. a store of the player's in the same system: at once, and free;
//! 3. any other base, mine or manufacturing center of the player's, by the lanes;
//! 4. a company's mine or shelves;
//! 5. Earth.
//!
//! The player's own places have a start on the others (`carriers.prefer_own`): what they send may
//! come so much later and is still taken. One rule goes before all that: nobody hires a ship for more than the goods it brings would cost to
//! buy, if they can be bought.
//!
//! The parts of a base's jobs are ordered from here ([`order_parts`]), and so are the materials of
//! centers and research stations ([`fetch`]). What is bought travels as it always did
//! ([`super::supplies`]); what is the player's already goes by [`super::haulage`].

use super::haulage::SAME;
use super::logistics::{add, amount, inbound, share, Convoy, Dest, Order, CRUMB, ORDER_PART};
use super::supplies::{buy_parts, pay, Import, AHEAD};
use super::Campaign;
use crate::content::logistics::{LogisticsDef, Role};
use crate::content::strategy::StrategyDef;

/// A place of the player's that can give some goods.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Own {
    place: Dest,
    /// How much of what is wanted it can give.
    amount: f32,
    /// Hours until that has arrived, and the money it takes.
    hours: f64,
    cost: f64,
}

/// How many different places one need is met from in one slice of time.
const PLACES: usize = 4;

impl Campaign {
    /// How much of `goods` base `b` can do without: what its own jobs do not need.
    fn spare(&self, def: &StrategyDef, b: usize, goods: &str) -> f32 {
        let jobs = self.bases[b].jobs.iter().map(|j| {
            let units = j.count.saturating_sub(u32::from(j.started)) as f32;
            let each: f32 = super::parts_of(def, j.product).iter().filter(|(g, _)| g == goods).map(|(_, n)| n).sum();
            units * each
        });
        (self.goods_at(def, b, goods) - jobs.sum::<f32>()).max(0.0)
    }

    /// What mine or center `f` has of `goods` that no order has a claim to.
    fn unclaimed(&self, f: usize, goods: &str) -> f32 {
        let mine = |o: &&Order| o.source == Dest::Facility(f) && !o.packed && o.goods == goods;
        let claimed: f32 = self.logistics.orders.iter().filter(mine).map(|o| o.amount).sum();
        amount(&self.logistics.facilities[f].store, goods) - claimed
    }

    /// How much of `n` units of `goods` facility `f` can have ready, and in how many hours.
    /// `inputs`: a center may count the time its materials take to come.
    fn ready_at_facility(&self, def: &StrategyDef, f: usize, goods: &str, n: f32, inputs: bool) -> Option<(f32, f64)> {
        let l = def.logistics.as_ref()?;
        let x = &self.logistics.facilities[f];
        let ft = &l.facility_types[x.ftype];
        if x.site.is_some() || !self.facility_works(l, f) {
            return None;
        }
        // An order is filled when all of it is in the store, which other goods share.
        let n = n.min((ft.storage * ORDER_PART).max(1.0));
        let free = self.unclaimed(f, goods);
        match ft.role {
            Role::Mining => {
                let deposits = &l.systems[x.system].deposits;
                let left = &self.logistics.reserves[x.system];
                // What is still in the ground, and how much a day comes out of it.
                let dug = deposits.iter().zip(left).filter(|(d, _)| d.resource == goods);
                let (rate, reserve) =
                    dug.fold((0.0, 0.0), |(r, all), (d, left)| (r + d.rate, all + left.unwrap_or(f32::MAX / 4.0)));
                let most = (free + reserve).min(share(ft, deposits.len()));
                let n = n.min(most);
                let short = (n - free).max(0.0);
                if n <= CRUMB || short > 0.0 && rate <= 0.0 {
                    return None;
                }
                Some((n, if short > 0.0 { (short / rate) as f64 * 24.0 } else { 0.0 }))
            }
            Role::Manufacturing => {
                // (Materials in its store are for its own work.)
                let r = l.recipe_for(goods)?;
                if free + 1e-3 >= n {
                    return Some((n, 0.0));
                }
                let running = x.lines.iter().filter(|w| l.recipes[w.recipe].component == goods);
                let (made, last) = running.fold((0.0, 0.0f32), |(m, t), w| (m + r.output, t.max(w.hours_left)));
                let short = n - free.max(0.0) - made;
                if short <= 0.0 {
                    return Some((n, last as f64));
                }
                let runs = (short / r.output).ceil();
                let mut wait = 0.0f64;
                for (g, each) in &r.inputs {
                    let lacks = each * runs - amount(&x.store, g);
                    if lacks > CRUMB {
                        wait = wait.max(if inputs {
                            self.soonest(def, g, lacks, Dest::Facility(f))?
                        } else {
                            return None;
                        });
                    }
                }
                let turns = (runs / ft.lines.max(1) as f32).ceil();
                Some((n, wait + (turns * r.hours) as f64))
            }
            Role::Research => None,
        }
    }

    /// Hours until `n` of `goods` could be at `to`, from wherever that is soonest.
    fn soonest(&self, def: &StrategyDef, goods: &str, n: f32, to: Dest) -> Option<f64> {
        let own = self.best_own(def, goods, n, to, false).map(|o| o.hours);
        let bought = self.on_sale(def, goods, n, to).map(|(h, _)| h);
        [own, bought].into_iter().flatten().min_by(f64::total_cmp)
    }

    /// The player's own source that `n` of `goods` reach `to` from first.
    fn best_own(&self, def: &StrategyDef, goods: &str, n: f32, to: Dest, inputs: bool) -> Option<Own> {
        let item = def.item(goods);
        let give = |place: Dest| -> Option<Own> {
            let barred = |x: &super::haulage::Barred| x.goods == goods && x.source == place && x.to == to;
            if place == to || self.logistics.barred.iter().any(barred) {
                return None;
            }
            let (amount, ready) = match place {
                Dest::Base(b) => {
                    // (A capital ship keeps what it has. Things come whole.)
                    let idle = self.bases[b].ship.is_none() && self.bases[b].ready_at <= self.hours;
                    let spare = if idle { self.spare(def, b, goods) } else { 0.0 };
                    let spare = if item.is_some() { (spare + 1e-3).floor() } else { spare };
                    (spare.min(n) > CRUMB).then_some((spare.min(n), 0.0))?
                }
                Dest::Facility(f) => self.ready_at_facility(def, f, goods, n, inputs)?,
            };
            let (hours, cost) = self.haul_time(def, [place, to], amount, ready)?;
            Some(Own { place, amount, hours, cost })
        };
        self.places(def).into_iter().filter_map(give).min_by(|a, b| {
            // Equally soon: the cheaper one.
            if (a.hours - b.hours).abs() < SAME {
                a.cost.total_cmp(&b.cost).then(a.hours.total_cmp(&b.hours))
            } else {
                a.hours.total_cmp(&b.hours)
            }
        })
    }

    /// The company's mine that `n` of a raw material reach `to` from first: the facility, and the
    /// hours. Those that refuse to deal with the player are passed over.
    fn company_mine(&self, def: &StrategyDef, l: &LogisticsDef, goods: &str, n: f32, to: Dest) -> Option<(usize, f64)> {
        let goal = self.dest_system(to);
        let sells = |f: &usize| {
            let x = &self.logistics.facilities[*f];
            self.owner_of(*f).is_some_and(|k| !self.defected(k) && !self.refuses(l, k))
                && l.facility_types[x.ftype].role == Role::Mining
                && self.facility_works(l, *f)
                && amount(&x.store, goods) >= n.min(1.0)
        };
        let hours = |f: usize| {
            let from = self.logistics.facilities[f].system;
            let way = super::lanes::length(self.systems[from].pos, self.lane_route(def, from, goal));
            (way / l.speed_of(&self.owner_of(f))) as f64
        };
        let all = (0..self.logistics.facilities.len()).filter(sells).map(|f| (f, hours(f)));
        all.min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Whether some company digs `goods` and none of those that do sells the player any: then
    /// Earth does not either (`trade.refuses_below`).
    fn withheld_ore(&self, l: &LogisticsDef, goods: &str) -> bool {
        let digs = |f: &usize| {
            let mine = l.facility_types[self.logistics.facilities[*f].ftype].role == Role::Mining;
            mine && self.facility_works(l, *f) && self.digs(l, *f, goods)
        };
        let all = (0..self.logistics.facilities.len()).filter(digs).filter_map(|f| self.owner_of(f));
        let mut firms = all.filter(|&k| !self.defected(k)).peekable();
        firms.peek().is_some() && firms.all(|k| self.refuses(l, k))
    }

    /// Hours and price of buying `n` of `goods` for `to`, from a company or from Earth. `None`:
    /// nobody sells them, or there is not the money.
    fn on_sale(&self, def: &StrategyDef, goods: &str, n: f32, to: Dest) -> Option<(f64, f64)> {
        let l = self.supplied(def)?;
        let n = n.ceil();
        let (hours, cost) = if l.is_resource(goods) {
            match self.company_mine(def, l, goods, n, to) {
                Some((f, hours)) => (hours, self.material_price(l, self.owner_of(f)?, goods) * n as f64),
                None if self.withheld_ore(l, goods) || !self.earth_open(def) => return None,
                None => (l.trade.earth_time as f64, (l.trade.material(goods) * l.trade.earth_price * n) as f64),
            }
        } else {
            // (Finished parts are only bought for bases: a facility has no office to order them.)
            let Dest::Base(b) = to else { return None };
            let item = def.item(goods).filter(|&i| def.items[i].cost > 0.0)?;
            let plan = self.buy_plan(def, b, item, n as u32).filter(|p| !p.is_empty())?;
            let last = plan.iter().map(|o| o.hours).fold(0.0, f64::max);
            (last, plan.iter().map(|o| o.each * o.count as f64).sum())
        };
        (cost <= self.money).then_some((hours, cost))
    }

    /// The own source that `n` of `goods` for `to` come from, or `None` when they are bought
    /// instead (or cannot be had).
    fn own_first(&self, def: &StrategyDef, goods: &str, n: f32, to: Dest) -> Option<Own> {
        let own = self.best_own(def, goods, n, to, true)?;
        let Some((hours, cost)) = self.on_sale(def, goods, own.amount, to) else { return Some(own) };
        // (Nobody hires a ship for more than what is in it.)
        let dear = own.cost > cost;
        // Goods of one's own have a start, so that a mine two stars away is not idle beside a faster seller.
        let start = def.logistics.as_ref().and_then(|l| l.carriers.as_ref()).map_or(0.0, |c| c.prefer_own as f64);
        let hours = hours + start;
        let sooner = own.hours < hours - SAME || (own.hours - hours).abs() <= SAME && own.cost <= cost;
        (sooner && !dear).then_some(own)
    }

    /// Whether base `b` gets `goods` that it lacks from a place of the player's own.
    pub(super) fn own_wins(&self, def: &StrategyDef, b: usize, goods: &str) -> bool {
        let lacks = amount(&self.lacking(def, b, AHEAD), goods).max(1.0);
        self.own_first(def, goods, lacks, Dest::Base(b)).is_some()
    }

    /// What is ordered for `to` and has not left yet.
    pub(super) fn ordered(&self, to: Dest, goods: &str) -> f32 {
        self.logistics.orders.iter().filter(|o| o.to == to && o.goods == goods).map(|o| o.amount).sum()
    }

    /// Orders goods from a place of the player's own. A base's are packed at once, so that no two
    /// orders count on the same ones; a facility packs them when it has them all.
    fn order_own(&mut self, def: &StrategyDef, goods: &str, own: Own, to: Dest) {
        let packed = matches!(own.place, Dest::Base(_));
        if let Dest::Base(b) = own.place {
            self.use_goods(def, b, goods, own.amount);
        }
        let since = self.hours;
        self.logistics.orders.push(Order { since, packed, ..Order::new(goods, own.amount, to, own.place) });
    }
}

/// Bases order what their jobs lack.
pub(super) fn order_parts(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef) {
    for b in 0..c.bases.len() {
        for (goods, mut all) in c.lacking(def, b, u32::MAX) {
            // From one's own stores for all the units of a job; bought only for the next ones.
            let mut soon = amount(&c.lacking(def, b, AHEAD), &goods);
            for _ in 0..PLACES {
                let n = if soon > CRUMB { soon } else { all };
                let Some(own) = c.own_first(def, &goods, n.ceil(), Dest::Base(b)) else {
                    if soon > CRUMB {
                        buy(c, def, l, &goods, soon.ceil(), Dest::Base(b));
                    }
                    break;
                };
                // (It was asked about the next units; of what it has, the others get theirs too.)
                let more = c.best_own(def, &goods, all.ceil(), Dest::Base(b), true).filter(|m| m.place == own.place);
                let own = more.unwrap_or(own);
                c.order_own(def, &goods, own, Dest::Base(b));
                (all, soon) = (all - own.amount, soon - own.amount);
                if all <= CRUMB {
                    break;
                }
            }
        }
    }
}

/// Makes sure that facility `f` gets `need` of `goods`, counting what it has and what is coming.
pub(super) fn fetch(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, goods: &str, need: f32, f: usize) {
    let to = Dest::Facility(f);
    let sent: f32 = c.logistics.imports.iter().filter(|m| m.to == to && m.goods == goods).map(|m| m.amount).sum();
    let have = amount(&c.logistics.facilities[f].store, goods) + inbound(c, to, goods) + c.ordered(to, goods) + sent;
    let mut short = (need - have).min(c.facility_room(l, f));
    for _ in 0..PLACES {
        if short <= CRUMB {
            return;
        }
        let Some(own) = c.own_first(def, goods, short, to) else {
            // (Whole units are sold; if that is too much for the store, no more than fits.)
            let n = short.ceil().min(c.facility_room(l, f));
            return buy(c, def, l, goods, n, to);
        };
        c.order_own(def, goods, own, to);
        short -= own.amount;
    }
}

/// Buys `n` of `goods` for a place, from the company they arrive from first, or from Earth.
fn buy(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, goods: &str, n: f32, to: Dest) {
    if c.supplied(def).is_none() || n <= CRUMB {
        return;
    }
    if !l.is_resource(goods) {
        if let (Dest::Base(b), Some(item)) = (to, def.item(goods).filter(|&i| def.items[i].cost > 0.0)) {
            buy_parts(c, def, l, b, item, n as u32);
        }
        return;
    }
    let name = l.goods_name(goods);
    let Some((f, _)) = c.company_mine(def, l, goods, n, to) else {
        if c.withheld_ore(l, goods) || !c.earth_open(def) {
            return;
        }
        let cost = (l.trade.material(goods) * l.trade.earth_price * n) as f64;
        if pay(c, cost, format!("{n:.0} x {name} from Earth")) {
            let at = c.hours + l.trade.earth_time as f64;
            c.logistics.imports.push(Import { to, goods: goods.to_string(), amount: n, at });
        }
        return;
    };
    let Some(k) = c.owner_of(f) else { return };
    let n = n.min(amount(&c.logistics.facilities[f].store, goods));
    let cost = c.material_price(l, k, goods) * n as f64;
    if !pay(c, cost, format!("{n:.0} x {name} from {}", l.corporations[k].name)) {
        return;
    }
    add(&mut c.logistics.facilities[f].store, goods, -n);
    c.logistics.firms.list[k].money += cost;
    let from = c.logistics.facilities[f].system;
    let route = c.lane_route(def, from, c.dest_system(to));
    c.logistics.convoys.push(Convoy {
        cargo: vec![(goods.to_string(), n)],
        to,
        pos: c.systems[from].pos,
        route,
        vessels: l.vessels,
        ambush_in: None,
        held: false,
        escorted: false,
        condition: 1.0,
        raider: None,
        owner: Some(k),
        errand: None,
        carrier: None,
        waits: None,
    });
}
