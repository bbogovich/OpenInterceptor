//! # Corporations in play: supply, demand and grudges
//!
//! The runtime of [`crate::content::corporations`]. A corporation's mines and factories are
//! ordinary facilities ([`super::logistics::Facility`]) with a [`Site`] on them, so the map,
//! the enemy's attacks and the damage they do need nothing special. What is different is who
//! they work for:
//!
//! 1. A **mine** digs as the player's do. What factories do not buy is sold on Earth.
//! 2. A **factory** makes whichever of its corporation's items is shortest, counting what
//!    has been in demand. It buys the raw materials from a mine that has them, which come by
//!    convoy, or from Earth, dearer and slower.
//! 3. The **player** buys what is in stock nearest by, brought by transport in hours; the
//!    rest comes from Earth ([`Campaign::buy_plan`]). Pirates and the market buy as well.
//! 4. A corporation's **standing** with the player is a faction's, moved by battles. It moves
//!    prices; low, the corporation hires pirates; at the very bottom it changes sides.
//!
//! 5. One that has changed sides is given a [`Hangar`] by the enemy. It is empty until the enemy
//!    has flown craft in, a flight the player can intercept; then it attacks with them.
//!
//! State: [`Firms`] inside [`super::logistics::Logistics`], and a [`Site`] on each facility.

use super::logistics::{amount, Convoy, Dest, Facility};
use super::threats::Prey;
use super::{distance, Campaign, Delivery, Event, NoticeKind, Product};
use crate::content::corporations::TradeRules;
use crate::content::logistics::{LogisticsDef, Role};
use crate::content::strategy::StrategyDef;

/// What makes a facility a corporation's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Site {
    /// Index into the rules' corporations.
    pub owner: usize,
    /// Finished items: `(item, how many)`.
    pub stock: Vec<(usize, u32)>,
    /// What it is making: the item, how many, and the hours left.
    pub making: Option<(usize, u32, f32)>,
    /// Materials on their way from Earth: goods, amount, and the hour they arrive.
    pub imports: Vec<(String, f32, f64)>,
    /// Rockets of its own.
    pub guards: u32,
    /// A science station ([`super::science`]): the player knows of it; how often attackers got
    /// aboard; and once it has changed sides, the contact that stands for it on the map.
    pub known: bool,
    pub boarded: u32,
    pub turned: Option<u32>,
}

impl Site {
    /// How many of `item` are in stock.
    pub fn has(&self, item: usize) -> u32 {
        self.stock.iter().find(|(i, _)| *i == item).map_or(0, |(_, n)| *n)
    }

    /// Adds to the stock of `item` (or takes from it), never below nothing.
    pub(super) fn change(&mut self, item: usize, by: i64) {
        let n = (self.has(item) as i64 + by).max(0) as u32;
        self.stock.retain(|(i, _)| *i != item);
        if n > 0 {
            self.stock.push((item, n));
        }
        self.stock.sort_unstable();
    }
}

/// One corporation's affairs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Firm {
    /// It has been set up in this campaign.
    pub founded: bool,
    pub money: f64,
    /// Attacks on its sites so far.
    pub attacks: u32,
    /// It has changed sides, for good.
    pub defected: bool,
    /// The enemy's hangar at one of its sites.
    pub hangar: Option<Hangar>,
    /// The player has been told that it sells them nothing (`trade.refuses_below`).
    pub refusing: bool,
}

/// The enemy's hangar at a site of a corporation that has changed sides. Flights are contacts
/// like any other; the hangar remembers their ids. A flight whose contact is gone has arrived
/// (or come back), unless the player's victory took it off the list first
/// ([`Campaign::hangar_battle`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Hangar {
    /// The system of the site it stands at.
    pub system: usize,
    pub ready_at: f64,
    /// Craft standing in it.
    pub craft: u32,
    /// The contact that is the hangar itself, once it is ready: a target for the player.
    pub contact: Option<u32>,
    /// Craft on their way from the enemy, and when the next may leave.
    pub transfer: Option<u32>,
    pub next_transfer: f64,
    /// Attacks under way: the contact, and the craft in it.
    pub sorties: Vec<(u32, u32)>,
}

/// All of them, in the rules' order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Firms {
    pub list: Vec<Firm>,
    /// How much each item has been wanted lately, 0 (not) to 1: `(item, demand)`.
    pub demand: Vec<(usize, f32)>,
    /// How full the market is of what the player sold lately, 0 (not) to 1 (`trade.selling`).
    pub glut: Vec<(usize, f32)>,
}

/// One part of a purchase: how many, from where, at what price, and how soon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Offer {
    pub count: u32,
    /// The facility that has them; `None`: Earth.
    pub site: Option<usize>,
    pub each: f64,
    /// Hours until they arrive.
    pub hours: f64,
}

/// Most materials a factory orders at once, in batches of what it wants to make.
const BATCHES: f32 = 3.0;
/// What a mine keeps of each resource when it sells the rest on Earth.
const MINE_KEEPS: f32 = 60.0;

/// How far from its star a hangar is drawn, in map units.
const BESIDE: f32 = 60.0;

/// Whether a day ended in the last `dt` hours before `now`.
fn day_ended(now: f64, dt: f64) -> bool {
    (now / 24.0).floor() > ((now - dt) / 24.0).floor()
}

/// The raw resources in `n` of some goods: a component's are its recipe's.
fn add_raw(l: &LogisticsDef, goods: &str, n: f32, out: &mut Vec<(String, f32)>) {
    if l.is_resource(goods) {
        match out.iter_mut().find(|(g, _)| g == goods) {
            Some((_, a)) => *a += n,
            None => out.push((goods.to_string(), n)),
        }
    } else if let Some(r) = l.recipe_for(goods) {
        for (g, a) in &r.inputs {
            // (Recipes are made of resources; one made of itself would never end.)
            if l.is_resource(g) {
                add_raw(l, g, a * n / r.output, out);
            }
        }
    }
}

/// The raw resources one of item `i` is made from: its parts', or, when it is itself a
/// component (a motor), its recipe's.
fn raw_of(def: &StrategyDef, l: &LogisticsDef, i: usize) -> Vec<(String, f32)> {
    let mut out = Vec::new();
    let parts = &l.item_components[i];
    for (g, n) in parts {
        add_raw(l, g, *n, &mut out);
    }
    if parts.is_empty() {
        add_raw(l, &def.items[i].id, 1.0, &mut out);
    }
    out
}

/// Work in one of item `i`: its `prod_time`, or its recipe's hours at the usual rate of 10.
fn work_of(def: &StrategyDef, l: &LogisticsDef, i: usize) -> f32 {
    let it = &def.items[i];
    match it.prod_time > 0.0 {
        true => it.prod_time,
        false => l.recipe_for(&it.id).map_or(100.0, |r| r.hours * 10.0 / r.output),
    }
}

impl Campaign {
    /// Sets up the corporations that this campaign does not have yet, with their first sites:
    /// at the start, and when a save is older than its corporations.
    pub(super) fn found_corporations(&mut self, def: &StrategyDef) {
        let Some(l) = &def.logistics else { return };
        self.logistics.firms.list.resize(l.corporations.len(), Firm::default());
        for (k, corp) in l.corporations.iter().enumerate() {
            if self.logistics.firms.list[k].founded {
                continue;
            }
            self.logistics.firms.list[k] = Firm { founded: true, money: corp.money as f64, ..Default::default() };
            for (ftype, system) in &corp.start {
                let Some(system) = self.systems.iter().position(|s| s.id == *system) else { continue };
                let mut site = Site { owner: k, ..Default::default() };
                // In business for a while already: half of what it likes to have.
                for &(item, target) in corp.makes.iter() {
                    if self.available(def, &format!("items.{}", def.items[item].id)) {
                        site.change(item, target.div_ceil(2) as i64);
                    }
                }
                self.logistics.facilities.push(Facility::new(*ftype, system, self.hours, Some(site)));
            }
        }
    }

    /// For a save from before the corporations made parts: what they would have in stock.
    pub(super) fn stock_parts(&mut self, def: &StrategyDef) {
        let Some(l) = &def.logistics else { return };
        for x in &mut self.logistics.facilities {
            let Some(site) = &mut x.site else { continue };
            if l.facility_types[x.ftype].role != Role::Manufacturing {
                continue;
            }
            for &(item, target) in &l.corporations[site.owner].makes {
                let part = l.components.iter().any(|(c, _)| *c == def.items[item].id);
                if part && site.has(item) == 0 {
                    site.change(item, target.div_ceil(2) as i64);
                }
            }
        }
    }

    /// The corporation facility `f` belongs to; `None`: the player.
    pub fn owner_of(&self, f: usize) -> Option<usize> {
        self.logistics.facilities.get(f)?.site.as_ref().map(|s| s.owner)
    }

    /// How corporation `k` stands with the player, -100 to 100 (0: neutral).
    pub fn corp_standing(&self, l: &LogisticsDef, k: usize) -> f32 {
        self.story.standing(&l.corporations[k].id)
    }

    /// Its standing as the player sees it: 0 (gone over to the enemy) to 100, 50 neutral.
    pub fn reputation(&self, l: &LogisticsDef, k: usize) -> f32 {
        (self.corp_standing(l, k) + 100.0) * 0.5
    }

    pub(super) fn defected(&self, k: usize) -> bool {
        self.logistics.firms.list.get(k).is_some_and(|f| f.defected)
    }

    /// Whether corporation `k` thinks too little of the player to sell anything
    /// (`trade.refuses_below`). One that has changed sides is another matter: it is an enemy, and
    /// Earth sends what it made.
    pub fn refuses(&self, l: &LogisticsDef, k: usize) -> bool {
        l.trade.refuses_below.is_some_and(|least| !self.defected(k) && self.reputation(l, k) < least)
    }

    /// The corporations that keep `item` from the player: everybody who makes it, when all of them
    /// refuse to sell. Empty: it can be had, from one of them or from Earth.
    pub fn withheld(&self, def: &StrategyDef, item: usize) -> Vec<usize> {
        let Some(l) = def.logistics.as_ref().filter(|l| l.trade.refuses_below.is_some()) else { return Vec::new() };
        let makes = |k: &usize| !self.defected(*k) && l.corporations[*k].makes.iter().any(|(i, _)| *i == item);
        let makers: Vec<usize> = (0..l.corporations.len()).filter(makes).collect();
        match makers.iter().all(|&k| self.refuses(l, k)) {
            true => makers,
            false => Vec::new(),
        }
    }

    /// The names of the corporations `list`, for a sentence: "Vulcan and Faraday".
    pub fn firm_names(&self, def: &StrategyDef, list: &[usize]) -> String {
        let Some(l) = &def.logistics else { return String::new() };
        let names: Vec<&str> = list.iter().map(|&k| l.corporations[k].name.as_str()).collect();
        super::relations::listed(&names)
    }

    /// Tells the player, once each time, that a corporation has stopped selling or sells again.
    fn announce_refusals(&mut self, l: &LogisticsDef, events: &mut Vec<Event>) {
        let Some(least) = l.trade.refuses_below else { return };
        for (k, corp) in l.corporations.iter().enumerate() {
            let refuses = self.refuses(l, k);
            // (The scientists sell nothing; one that changed sides has been told of already.)
            let trades = l.science.as_ref().is_none_or(|s| s.corporation != k);
            if !trades || self.logistics.firms.list[k].refusing == refuses {
                continue;
            }
            self.logistics.firms.list[k].refusing = refuses;
            if self.defected(k) {
                continue;
            }
            let text = match refuses {
                true => format!(
                    "{} sells you nothing any more: your reputation there is below {least:.0} %. What only they make cannot be had. Win battles and defend their sites to win them back.",
                    corp.name
                ),
                false => format!("{} deals with you again.", corp.name),
            };
            self.notice(text, NoticeKind::Other, events);
        }
    }

    fn demand(&self, item: usize) -> f32 {
        self.logistics.firms.demand.iter().find(|(i, _)| *i == item).map_or(0.0, |(_, d)| *d)
    }

    /// Somebody wants `n` of `item`, of which `target` is a full stock.
    fn want_more(&mut self, item: usize, n: u32, target: u32) {
        let by = n as f32 / target.max(1) as f32 * 0.5;
        match self.logistics.firms.demand.iter_mut().find(|(i, _)| *i == item) {
            Some((_, d)) => *d = (*d + by).min(1.0),
            None => self.logistics.firms.demand.push((item, by.min(1.0))),
        }
    }

    /// The price of one of `item` at a site with `have` of `target` in stock, to anybody:
    /// scarce or sought-after things cost more.
    fn market_price(&self, def: &StrategyDef, t: &TradeRules, item: usize, have: u32, target: u32) -> f64 {
        let full = (have as f32 / target.max(1) as f32).min(1.0);
        let factor = 1.0 + t.swing * (0.5 - full + self.demand(item));
        def.items[item].cost as f64 * factor as f64
    }

    /// The same for the player: standing gives a discount, or a surcharge. In whole hundreds.
    fn player_price(&self, def: &StrategyDef, l: &LogisticsDef, k: usize, item: usize, have: u32) -> f64 {
        let target = l.corporations[k].makes.iter().find(|(i, _)| *i == item).map_or(1, |(_, n)| *n);
        let friend = 1.0 - l.trade.reputation * self.corp_standing(l, k) / 100.0;
        let price = self.market_price(def, &l.trade, item, have, target) * friend as f64;
        ((price / 100.0).round() * 100.0).max(1.0)
    }

    /// What the player gets for one of `item` now. Without `trade.selling` that is its
    /// `sell_price`; with it, more when the makers' shelves are empty and less when the player
    /// has sold many lately.
    pub fn sale_price(&self, def: &StrategyDef, item: usize) -> f64 {
        self.sale_price_at(def, item, self.glut(item))
    }

    /// What `count` of them fetch, sold together: each one sold lowers the price of the next, so
    /// a big sale is no better than many small ones.
    pub fn sale_value(&self, def: &StrategyDef, item: usize, count: u32) -> f64 {
        let step = self.glut_of_one(def, item);
        let glut = self.glut(item);
        (0..count).map(|n| self.sale_price_at(def, item, (glut + step * n as f32).min(1.0))).sum()
    }

    /// Remembers that the player sold `count` of `item`.
    pub(super) fn fill_market(&mut self, def: &StrategyDef, item: usize, count: u32) {
        let by = self.glut_of_one(def, item) * count as f32;
        if by <= 0.0 {
            return;
        }
        match self.logistics.firms.glut.iter_mut().find(|(i, _)| *i == item) {
            Some((_, g)) => *g = (*g + by).min(1.0),
            None => self.logistics.firms.glut.push((item, by.min(1.0))),
        }
    }

    fn glut(&self, item: usize) -> f32 {
        self.logistics.firms.glut.iter().find(|(i, _)| *i == item).map_or(0.0, |(_, g)| *g)
    }

    /// How much fuller one more sale makes the market.
    fn glut_of_one(&self, def: &StrategyDef, item: usize) -> f32 {
        let Some(l) = &def.logistics else { return 0.0 };
        let Some(s) = &l.trade.selling else { return 0.0 };
        let made = l.corporations.iter().flat_map(|c| &c.makes).find(|(i, _)| *i == item);
        let other = if l.is_resource(&def.items[item].id) { s.materials } else { s.stock };
        s.glut / made.map_or(other, |(_, n)| *n as f32).max(1.0)
    }

    fn sale_price_at(&self, def: &StrategyDef, item: usize, glut: f32) -> f64 {
        let it = &def.items[item];
        let list = it.sell_price as f64;
        let Some(l) = def.logistics.as_ref().filter(|_| list > 0.0) else { return list };
        let Some(s) = &l.trade.selling else { return list };
        // How empty the shelves of its makers are, -0.5 (full) to 0.5, over all their sites; and
        // the cheapest one to be had there.
        let (mut empty, mut sites) = (0.0f32, 0);
        let mut cheapest = (it.cost * l.trade.earth_price) as f64;
        // What a mine asks for a raw resource, whether it has any today or not: nobody buys there
        // today to sell tomorrow.
        if l.is_resource(&it.id) && it.cost > 0.0 {
            let mines = (0..l.corporations.len()).filter(|&k| l.corporations[k].makes.is_empty() && !self.defected(k));
            let least = mines.map(|k| self.material_price(l, k, &it.id)).fold(f64::MAX, f64::min);
            cheapest = cheapest.min(least);
        }
        for site in self.logistics.facilities.iter().filter_map(|x| x.site.as_ref()) {
            let makes = l.corporations[site.owner].makes.iter().find(|(i, _)| *i == item);
            let Some((_, target)) = makes.filter(|_| !self.defected(site.owner)) else { continue };
            let have = site.has(item);
            empty += 0.5 - (have as f32 / (*target).max(1) as f32).min(1.0);
            sites += 1;
            if have > 0 && !self.refuses(l, site.owner) {
                cheapest = cheapest.min(self.player_price(def, l, site.owner, item, have));
            }
        }
        let moved = empty / sites.max(1) as f32 + self.demand(item) - glut;
        let mut price = list * (1.0 + l.trade.swing * moved).max(0.0) as f64;
        // (What nobody sells has no purchase price to stay below.)
        if cheapest > 0.0 {
            price = price.min(cheapest * s.below_purchase as f64);
        }
        if it.sell_floor > 0.0 {
            price = price.max(self.dearest_to_make(def, l, item) * it.sell_floor as f64);
            // A friend's discount can bring its price below that floor. Buying to sell must not
            // pay even then (and the discount is on the parts as well).
            if cheapest > 0.0 {
                price = price.min(cheapest * s.below_purchase as f64);
            }
        }
        let step = if price < 10_000.0 { 10.0 } else { 100.0 };
        (price / step).round() * step
    }

    /// What one of `item` costs to make at the very worst: its labour, and every part bought
    /// when it is scarcest and most wanted, or from Earth if that is dearer still.
    fn dearest_to_make(&self, def: &StrategyDef, l: &LogisticsDef, item: usize) -> f64 {
        let t = &l.trade;
        let friend = |k: usize| 1.0 - t.reputation * self.corp_standing(l, k) / 100.0;
        // The surcharge of the least friendly corporation that `sells` the part.
        let worst = |sells: &dyn Fn(usize) -> bool| {
            (0..l.corporations.len()).filter(|&k| sells(k)).map(friend).fold(0.0f32, f32::max)
        };
        let parts = super::parts_of(def, super::Product::Item(item));
        let bought = parts.iter().map(|(id, n)| {
            let each = if l.is_resource(id) {
                t.material(id) * worst(&|k| l.corporations[k].makes.is_empty()).max(t.earth_price)
            } else {
                let Some(i) = def.item(id) else { return 0.0 };
                let makers = worst(&|k| l.corporations[k].makes.iter().any(|(m, _)| *m == i));
                // (`market_price` at an empty shelf and full demand.)
                def.items[i].cost * ((1.0 + t.swing * 1.5) * makers).max(t.earth_price)
            };
            (each * n) as f64
        });
        def.items[item].labour as f64 + bought.sum::<f64>()
    }

    /// The points a corporation's transport passes from system `from` to base `base`.
    pub(super) fn transport_route(&self, def: &StrategyDef, from: usize, base: usize) -> Vec<[f32; 2]> {
        let to = self.base_pos(base);
        if !Self::by_lanes(def) || self.bases[base].ship.is_some() {
            return vec![to];
        }
        let mut way = self.lane_route(def, from, self.bases[base].system);
        if way.is_empty() {
            way.push(to);
        }
        way
    }

    /// How far that is, map units.
    fn transport_way(&self, def: &StrategyDef, from: usize, base: usize) -> f32 {
        super::lanes::length(self.systems[from].pos, self.transport_route(def, from, base))
    }

    /// How `count` of an item bought at `base` would be supplied: first from the corporations'
    /// stocks, the soonest there first, then from Earth. `None` when the campaign has no
    /// corporations (or for what is not an item): the ordinary price and delivery hold. An empty
    /// plan: nobody sells it to the player ([`Campaign::withheld`]). Once Earth is out of reach the
    /// plan ends with what the corporations have.
    pub fn buy_plan(&self, def: &StrategyDef, base: usize, item: usize, count: u32) -> Option<Vec<Offer>> {
        let l = def.logistics.as_ref().filter(|l| !l.corporations.is_empty())?;
        let mut offers: Vec<Offer> = Vec::new();
        let raw = l.is_resource(&def.items[item].id);
        for (f, x) in self.logistics.facilities.iter().enumerate() {
            let Some(site) = &x.site else { continue };
            // (A raw resource is sold from a mine's store, a finished thing off a shelf.)
            let have = match raw {
                true if l.facility_types[x.ftype].role != Role::Mining => 0,
                true => super::logistics::amount(&x.store, &def.items[item].id) as u32,
                false => site.has(item),
            };
            // (Nothing leaves a site under attack.)
            let open = self.facility_works(l, f) && !x.raider.is_some_and(|id| self.besieging(id));
            if have > 0 && open && !self.defected(site.owner) && !self.refuses(l, site.owner) {
                let hours = self.transport_way(def, x.system, base) / l.trade.speed + l.trade.unload;
                let each = match raw {
                    true => self.material_price(l, site.owner, &def.items[item].id).round().max(1.0),
                    false => self.player_price(def, l, site.owner, item, have),
                };
                offers.push(Offer { count: have, site: Some(f), each, hours: hours as f64 });
            }
        }
        offers.sort_by(|a, b| a.hours.total_cmp(&b.hours));
        let mut left = count;
        offers.retain_mut(|o| {
            o.count = o.count.min(left);
            left -= o.count;
            o.count > 0
        });
        if left > 0 && self.earth_open(def) && self.withheld(def, item).is_empty() {
            let each = (def.items[item].cost * l.trade.earth_price) as f64;
            offers.push(Offer { count: left, site: None, each, hours: l.trade.earth_time as f64 });
        }
        Some(offers)
    }

    /// What `count` of a product cost at `base` now.
    pub fn purchase_cost(&self, def: &StrategyDef, base: usize, product: Product, count: u32) -> f64 {
        let list = match product {
            Product::Item(i) => match self.buy_plan(def, base, i, count) {
                // (What nobody sells keeps a price to show: nothing must look as if it were free.)
                Some(plan) if plan.is_empty() && count > 0 => {
                    let earth = def.logistics.as_ref().map_or(1.0, |l| l.trade.earth_price);
                    return (def.items[i].cost * earth) as f64 * count as f64;
                }
                Some(plan) => return plan.iter().map(|o| o.each * o.count as f64).sum(),
                None => def.items[i].cost,
            },
            Product::Hull(h) => return self.hull_price(def, h) * count as f64,
            Product::Pilot(_) | Product::Craft(_) => 0.0,
        };
        list as f64 * count as f64
    }

    /// Carries out a plan already paid for: stocks go down, the sellers are paid, and what was
    /// bought sets out.
    pub(super) fn buy_from_plan(&mut self, def: &StrategyDef, base: usize, item: usize, plan: &[Offer]) {
        let Some(l) = &def.logistics else { return };
        for o in plan {
            let from = o.site.map(|f| self.logistics.facilities[f].system);
            if let Some(f) = o.site {
                let x = &mut self.logistics.facilities[f];
                if let Some(site) = &mut x.site {
                    if l.is_resource(&def.items[item].id) {
                        super::logistics::add(&mut x.store, &def.items[item].id, -(o.count as f32));
                    } else {
                        site.change(item, -(o.count as i64));
                    }
                    let owner = site.owner;
                    self.logistics.firms.list[owner].money += o.each * o.count as f64;
                }
            }
            self.deliveries.push(Delivery {
                product: Product::Item(item),
                base,
                count: o.count,
                arrive_at: self.hours + o.hours,
                held: false,
                from_parts: false,
                from,
            });
        }
        // Who makes it hears that it is wanted, also when it had none to sell.
        let target = l.corporations.iter().flat_map(|c| &c.makes).find(|(i, _)| *i == item).map(|(_, n)| *n);
        if let Some(target) = target {
            self.want_more(item, plan.iter().map(|o| o.count).sum(), target);
        }
    }

    /// Moves corporation `k`'s standing, telling the player when its stance changes.
    pub(super) fn move_corp(&mut self, def: &StrategyDef, k: usize, by: f32) {
        let Some(l) = &def.logistics else { return };
        if self.defected(k) || by == 0.0 {
            return;
        }
        let mut events = Vec::new();
        self.change_standing(def, &l.corporations[k].id, by, &mut events);
        // (A battle's result has no event list of its own: the screen shows `notices`.)
        self.notices.extend(events.into_iter().filter_map(|e| match e {
            Event::Notice(t, _) => Some(t),
            _ => None,
        }));
    }

    /// The outcome of a battle for all of them: they like a Guard that wins.
    pub(super) fn corps_hear_of_battle(&mut self, def: &StrategyDef, result: &str) {
        let Some(l) = &def.logistics else { return };
        let by = match result {
            "win" => l.trade.battle_won,
            "lose" | "killed" => l.trade.battle_lost,
            _ => return,
        };
        for k in 0..l.corporations.len() {
            self.move_corp(def, k, by);
        }
    }

    /// The player has won a battle with the contact `id`: if it was a flight to or from an
    /// enemy hangar its craft are lost, and if it was a hangar, that and the site it stood at.
    pub(super) fn hangar_battle(&mut self, id: u32) {
        let mut fallen = None;
        for (k, firm) in self.logistics.firms.list.iter_mut().enumerate() {
            let Some(h) = &mut firm.hangar else { continue };
            h.sorties.retain(|(s, _)| *s != id);
            if h.transfer == Some(id) {
                h.transfer = None;
            }
            if h.contact == Some(id) {
                fallen = Some((k, h.system));
                firm.hangar = None;
            }
        }
        let Some((k, system)) = fallen else { return };
        let site = (0..self.logistics.facilities.len())
            .find(|&f| self.owner_of(f) == Some(k) && self.logistics.facilities[f].system == system);
        if let Some(f) = site {
            self.remove_facility(f);
        }
    }

    /// A contact the player knows of, from `pos` to `dest`. Returns its id.
    pub(super) fn put_contact(
        &mut self,
        def: &StrategyDef,
        raid: usize,
        pos: [f32; 2],
        dest: [f32; 2],
        target_base: Option<usize>,
        leaves_at: Option<f64>,
    ) -> u32 {
        let route = self.rival_course(def, pos, dest);
        let id = self.next_contact;
        self.next_contact += 1;
        self.contacts.push(super::Contact {
            id,
            raid,
            pos,
            dest,
            target_base,
            detected: true,
            route,
            plan: None,
            piece: None,
            leaves_at,
        });
        id
    }

    /// The corporation that owns what raiders are after.
    pub(super) fn prey_owner(&self, prey: Prey) -> Option<usize> {
        match prey {
            Prey::Facility(f) => self.owner_of(f),
            Prey::Convoy(v) => self.logistics.convoys.get(v)?.owner,
            Prey::Survey(_) | Prey::Colony(_) => None,
        }
    }

    /// One hour or less of an attack on facility `f` by the raiders `id`: its own fighters may
    /// drive them off (returns true), or be lost. Also how much of the damage they prevent.
    pub(super) fn site_defends(&mut self, def: &StrategyDef, f: usize, dt: f32) -> (bool, f32) {
        let rules = def.logistics.as_ref().and_then(|l| l.trade.fighters);
        let guards = self.logistics.facilities[f].site.as_ref().map_or(0, |s| s.guards);
        let Some(r) = rules.filter(|_| guards > 0) else { return (false, 1.0) };
        let won = self.roll() < r.repel * guards as f32 * dt;
        if !won && self.roll() < r.loss * dt {
            if let Some(s) = &mut self.logistics.facilities[f].site {
                s.guards -= 1;
            }
        }
        (won, (1.0 - r.guard * guards as f32).max(0.1))
    }
}

/// One slice of the corporations' time (from [`super::logistics::step`]).
pub(super) fn step(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, dt: f64, events: &mut Vec<Event>) {
    if l.corporations.is_empty() {
        return;
    }
    c.announce_refusals(l, events);
    for f in 0..c.logistics.facilities.len() {
        if c.owner_of(f).is_some() {
            receive_imports(c, l, f);
            if c.facility_works(l, f) && l.facility_types[c.logistics.facilities[f].ftype].role == Role::Manufacturing {
                work(c, def, l, f, dt as f32);
            }
        }
    }
    // (The scientists are nobody's enemy, build nothing for sale and hire no pirates.)
    let trades = |k: &usize| l.science.as_ref().is_none_or(|s| s.corporation != *k);
    for k in (0..l.corporations.len()).filter(trades) {
        change_sides(c, def, l, k, events);
        step_hangar(c, def, l, k, events);
    }
    if day_ended(c.hours, dt) {
        day(c, def, l, events);
    }
}

/// Unloads the materials from Earth that have arrived at site `f`, as far as there is room.
fn receive_imports(c: &mut Campaign, l: &LogisticsDef, f: usize) {
    let now = c.hours;
    let x = &mut c.logistics.facilities[f];
    let Some(site) = &mut x.site else { return };
    let mut arrived = Vec::new();
    site.imports.retain(|(g, n, at)| {
        if *at <= now {
            arrived.push((g.clone(), *n));
        }
        *at > now
    });
    for (g, n) in arrived {
        let used: f32 = x.store.iter().map(|(_, a)| a).sum();
        let room = (l.facility_types[x.ftype].storage - used).max(0.0);
        super::logistics::add(&mut x.store, &g, n.min(room));
    }
}

/// A factory's slice: finish what is being made, else begin the item it is shortest of, or
/// buy the materials for it.
fn work(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, f: usize, dt: f32) {
    let Some(site) = c.logistics.facilities[f].site.as_mut() else { return };
    let corp = &l.corporations[site.owner];
    if let Some((item, n, left)) = site.making {
        site.making = (left > dt).then_some((item, n, left - dt));
        if site.making.is_none() {
            site.change(item, n as i64);
        }
        return;
    }
    keep_materials(c, def, l, f);
    let Some(site) = c.logistics.facilities[f].site.as_ref() else { return };
    // The shortest of its items: stock against the target, which demand raises.
    let site = site.clone();
    let mut pick: Option<(usize, u32, f32)> = None;
    for &(item, target) in &corp.makes {
        let full = site.has(item) as f32 / (target as f32 * (1.0 + c.demand(item)));
        let shorter = pick.is_none_or(|(_, _, best)| full < best);
        if full < 1.0
            && shorter
            && c.available(def, &format!("items.{}", def.items[item].id))
            && c.part_has_use(def, item)
        {
            pick = Some((item, target, full));
        }
    }
    // What the player's workshops wait for goes before all of that. (Not for one that would not
    // sell it to them.)
    let owner = site.owner;
    let wanted =
        corp.makes.iter().filter(|_| !c.refuses(l, owner)).map(|&(i, target)| (i, target, c.parts_wanted(def, i)));
    let wanted = wanted.filter(|(_, _, n)| *n > 0).max_by_key(|(_, _, n)| *n);
    if let Some((item, target, _)) = wanted {
        pick = Some((item, target, 0.0));
    }
    let Some((item, target, _)) = pick else { return };
    // Small things are made several at a time.
    let batch = target.div_ceil(6).max(wanted.map_or(1, |(_, target, n)| n.min(target.div_ceil(3))));
    let raw = raw_of(def, l, item);
    let store = &c.logistics.facilities[f].store;
    if raw.iter().all(|(g, n)| amount(store, g) >= n * batch as f32) {
        let x = &mut c.logistics.facilities[f];
        for (g, n) in &raw {
            super::logistics::add(&mut x.store, g, -n * batch as f32);
        }
        if let Some(s) = &mut x.site {
            s.making = Some((item, batch, work_of(def, l, item) * batch as f32 / corp.rate));
        }
        return;
    }
    for (g, n) in raw {
        let need = n * batch as f32;
        let have = amount(&c.logistics.facilities[f].store, &g) + coming(c, f, &g);
        if have < need {
            buy_material(c, def, l, f, &g, need, need * BATCHES - have);
        }
    }
}

/// With `trade.freight`, sends for a load of each material factory `f` works with whenever that
/// much of its working stock is gone.
fn keep_materials(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, f: usize) {
    let (Some(r), Some(owner)) = (l.trade.freight, c.owner_of(f)) else { return };
    let mut needs: Vec<String> = Vec::new();
    for &(item, _) in &l.corporations[owner].makes {
        if c.available(def, &format!("items.{}", def.items[item].id)) && c.part_has_use(def, item) {
            for (g, _) in raw_of(def, l, item) {
                if !needs.contains(&g) {
                    needs.push(g);
                }
            }
        }
    }
    for g in needs {
        let have = amount(&c.logistics.facilities[f].store, &g) + coming(c, f, &g);
        if have <= r.stock - r.load {
            buy_material(c, def, l, f, &g, r.load, r.load);
        }
    }
}

/// How much of `goods` is on its way to site `f`.
fn coming(c: &Campaign, f: usize, goods: &str) -> f32 {
    let convoys = c.logistics.convoys.iter().filter(|v| v.to == Dest::Facility(f));
    let imports = c.logistics.facilities[f].site.iter().flat_map(|s| &s.imports);
    convoys.map(|v| amount(&v.cargo, goods)).sum::<f32>()
        + imports.filter(|(g, _, _)| g == goods).map(|(_, n, _)| n).sum::<f32>()
}

/// Factory `f` buys up to `most` of a resource: from the nearest corporation's mine that has
/// at least `least`, else, when nobody here digs it, from Earth.
fn buy_material(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, f: usize, goods: &str, least: f32, most: f32) {
    let t = &l.trade;
    let Some(owner) = c.owner_of(f) else { return };
    let to = c.logistics.facilities[f].system;
    let mut dug = false;
    let mut best: Option<(usize, f32)> = None;
    for m in 0..c.logistics.facilities.len() {
        let x = &c.logistics.facilities[m];
        let Some(seller) = c.owner_of(m) else { continue };
        let mine = l.facility_types[x.ftype].role == Role::Mining;
        // (Those who changed sides trade with nobody but each other.)
        if !mine || !c.facility_works(l, m) || !c.digs(l, m, goods) || c.defected(seller) != c.defected(owner) {
            continue;
        }
        // (One with nothing left in the ground is no reason to wait for it.)
        dug |= !c.dug_out(l, m, goods) || amount(&x.store, goods) >= least.min(MINE_KEEPS);
        let far = distance(c.systems[x.system].pos, c.systems[to].pos);
        if amount(&x.store, goods) >= least.min(MINE_KEEPS) && best.is_none_or(|(_, d)| far < d) {
            best = Some((m, far));
        }
    }
    let price = t.material(goods);
    let money = c.logistics.firms.list[owner].money.max(0.0) as f32;
    // As much as it can pay for.
    let paid_for = |each: f32| if each > 0.0 { most.min(money / each) } else { most };
    if let Some((m, _)) = best {
        let n = paid_for(price).min(amount(&c.logistics.facilities[m].store, goods));
        if n < 0.1 {
            return;
        }
        super::logistics::add(&mut c.logistics.facilities[m].store, goods, -n);
        c.logistics.firms.list[owner].money -= (n * price) as f64;
        if let Some(seller) = c.owner_of(m) {
            c.logistics.firms.list[seller].money += (n * price) as f64;
        }
        let from = c.logistics.facilities[m].system;
        let route = c.lane_route(def, from, to);
        let mut at = c.systems[from].pos;
        let mut length = 0.0;
        for p in &route {
            length += distance(at, *p);
            at = *p;
        }
        let chance = l.attack_chance(t.ambush_chance, length / l.speed_of(&Some(owner)));
        let ambush_in = (c.roll() < chance).then(|| c.roll() * length);
        c.logistics.convoys.push(Convoy {
            cargo: vec![(goods.to_string(), n)],
            to: Dest::Facility(f),
            pos: c.systems[from].pos,
            route,
            vessels: l.vessels,
            ambush_in,
            held: false,
            escorted: false,
            condition: 1.0,
            raider: None,
            owner: Some(owner),
            errand: None,
            carrier: None,
            waits: None,
        });
    } else if !dug && c.earth_open(def) {
        let each = price * t.earth_price;
        let n = paid_for(each);
        if n < 0.1 {
            return;
        }
        c.logistics.firms.list[owner].money -= (n * each) as f64;
        let at = c.hours + t.earth_time as f64;
        if let Some(s) = &mut c.logistics.facilities[f].site {
            s.imports.push((goods.to_string(), n, at));
        }
    }
}

/// What happens once a day: sales, hiring, building, and changing sides.
fn day(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, events: &mut Vec<Event>) {
    let t = &l.trade;
    let fade = 0.5f32.powf(24.0 / t.demand_fade);
    c.logistics.firms.demand.iter_mut().for_each(|(_, d)| *d *= fade);
    c.logistics.firms.demand.retain(|(_, d)| *d > 0.005);
    c.logistics.firms.glut.iter_mut().for_each(|(_, g)| *g *= fade);
    c.logistics.firms.glut.retain(|(_, g)| *g > 0.005);
    for (k, corp) in l.corporations.iter().enumerate() {
        c.logistics.firms.list[k].money += corp.income as f64 / 30.0;
    }
    for f in 0..c.logistics.facilities.len() {
        let Some(owner) = c.owner_of(f) else { continue };
        if !c.facility_works(l, f) {
            continue;
        }
        match l.facility_types[c.logistics.facilities[f].ftype].role {
            // (Without Earth the ore waits in the store for whoever needs it here.)
            Role::Mining if !c.earth_open(def) => {}
            Role::Mining => sell_ore(c, l, f, owner),
            _ => sell_goods(c, def, l, f, owner),
        }
        if l.science.as_ref().is_none_or(|s| s.corporation != owner) {
            buy_fighter(c, l, f, owner);
        }
    }
    let trades = |k: &usize| l.science.as_ref().is_none_or(|s| s.corporation != *k);
    for k in (0..l.corporations.len()).filter(trades) {
        hire_pirates(c, def, l, k, events);
        hangar_attacks(c, def, l, k, events);
        expand(c, def, l, k, events);
    }
}

/// A mine sells on Earth what the factories have not taken, a little under its price.
fn sell_ore(c: &mut Campaign, l: &LogisticsDef, f: usize, owner: usize) {
    let mut earned = 0.0;
    for (g, n) in &mut c.logistics.facilities[f].store {
        let extra = (*n - MINE_KEEPS).max(0.0);
        *n -= extra;
        earned += extra * l.trade.material(g) * 0.8;
    }
    c.logistics.firms.list[owner].money += earned as f64;
}

impl Campaign {
    /// Sends what factory `f` sold off to the gate, where the campaign has one.
    fn ship_to_earth(&mut self, def: &StrategyDef, l: &LogisticsDef, f: usize, owner: usize, item: usize, count: u32) {
        let Some(gate) = self.gate(def) else { return };
        let from = self.logistics.facilities[f].system;
        let way = super::lanes::length(self.systems[from].pos, self.lane_route(def, from, gate));
        let at = self.hours + (way / l.trade.speed) as f64;
        let now = self.hours;
        self.logistics.exports.retain(|x| x.at > now);
        self.logistics.exports.push(super::supplies::Export { owner, from, item, count, at });
    }
}

/// The market and the pirates buy from a factory's stock.
fn sell_goods(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, f: usize, owner: usize) {
    let corp = &l.corporations[owner];
    for &(item, target) in &corp.makes {
        let have = c.logistics.facilities[f].site.as_ref().map_or(0, |s| s.has(item));
        if have == 0 {
            continue;
        }
        let lucky = c.roll() < l.trade.sales * (1.0 + c.demand(item));
        let mut sold = u32::from(lucky && c.earth_open(def));
        if let Some(p) = &l.trade.pirates {
            if c.roll() < p.buys / corp.makes.len() as f32 {
                let n = ((have as f32 * p.share).ceil() as u32).min(have - sold);
                if n > 0 {
                    sold += n;
                    c.want_more(item, n, target);
                    c.log(format!("Traders' talk: {} sold {n} x {} to pirates", corp.name, def.items[item].name));
                }
            }
        }
        if sold > 0 {
            let price = c.market_price(def, &l.trade, item, have, target);
            c.logistics.firms.list[owner].money += price * sold as f64;
            if let Some(s) = &mut c.logistics.facilities[f].site {
                s.change(item, -(sold as i64));
            }
            c.ship_to_earth(def, l, f, owner, item, sold);
        }
    }
}

/// A corporation that has been attacked and can afford it buys a rocket for this site.
fn buy_fighter(c: &mut Campaign, l: &LogisticsDef, f: usize, owner: usize) {
    let Some(r) = l.trade.fighters else { return };
    let firm = &c.logistics.firms.list[owner];
    let guards = c.logistics.facilities[f].site.as_ref().map_or(0, |s| s.guards);
    if firm.attacks == 0 || guards >= r.max || firm.money < r.cost as f64 * 1.5 {
        return;
    }
    if c.roll() < (r.chance * c.logistics.firms.list[owner].attacks as f32).min(1.0) {
        c.logistics.firms.list[owner].money -= r.cost as f64;
        if let Some(s) = &mut c.logistics.facilities[f].site {
            s.guards += 1;
        }
        let at = c.systems[c.logistics.facilities[f].system].name.clone();
        c.log(format!("{} has bought a fighter for its site at {at}", l.corporations[owner].name));
    }
}

/// At the bottom of its standing a corporation goes over to the enemy.
fn change_sides(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, k: usize, events: &mut Vec<Event>) {
    // (What the player sees as 0. Exactly the least would be missed: feelings mend a little all
    // the time.)
    if c.defected(k) || c.reputation(l, k) >= 0.5 {
        return;
    }
    c.logistics.firms.list[k].defected = true;
    let s = def.story.strategist;
    c.story.aggression = (c.story.aggression + l.trade.defection).clamp(s.min.min(s.start), s.max.max(s.start));
    let name = &l.corporations[k].name;
    c.notice(format!("{name} has gone over to {} and sells to us no more", l.trade.rival), NoticeKind::Other, events);
    // One that had no site here is given one: its hangar has to stand somewhere.
    if l.trade.hangar.is_some() && !(0..c.logistics.facilities.len()).any(|f| c.owner_of(f) == Some(k)) {
        let role = if l.corporations[k].makes.is_empty() { Role::Mining } else { Role::Manufacturing };
        let ftype = l.facility_types.iter().position(|x| x.role == role);
        if let Some((ftype, s)) = ftype.and_then(|t| Some((t, place_for(c, def, l, t, None, l.trade.expand_reach)?))) {
            c.logistics.facilities.push(Facility::new(
                ftype,
                s,
                c.hours + l.facility_types[ftype].time as f64,
                Some(Site { owner: k, ..Default::default() }),
            ));
        }
    }
}

/// The hangar's own affairs, every slice: it is assigned, it opens, craft arrive.
fn step_hangar(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, k: usize, events: &mut Vec<Event>) {
    let Some(r) = &l.trade.hangar else { return };
    if !c.defected(k) {
        return;
    }
    let raid = |id: &str| def.raids.iter().position(|x| x.id == id);
    let name = &l.corporations[k].name;
    let now = c.hours;
    let Some(mut h) = c.logistics.firms.list[k].hangar.take() else {
        // Assigned at its first site; when that one falls, at the next.
        let site = (0..c.logistics.facilities.len()).find(|&f| c.owner_of(f) == Some(k));
        if let Some(f) = site {
            let system = c.logistics.facilities[f].system;
            let ready_at = now + r.time as f64;
            let h = Hangar { system, ready_at, next_transfer: ready_at, ..Default::default() };
            c.logistics.firms.list[k].hangar = Some(h);
            let at = &c.systems[system].name;
            c.notice(format!("{name} gets a hangar from {} at {at}", l.trade.rival), NoticeKind::Other, events);
        }
        return;
    };
    let here = c.systems[h.system].pos;
    // It falls with the site.
    if !c.logistics.facilities.iter().any(|x| x.system == h.system && x.site.as_ref().is_some_and(|s| s.owner == k)) {
        c.contacts.retain(|x| Some(x.id) != h.contact);
        return;
    }
    let flying = |c: &Campaign, id: u32| c.contacts.iter().any(|x| x.id == id);
    if now >= h.ready_at && !h.contact.is_some_and(|id| flying(c, id)) {
        // Beside the star, each corporation's on its own side, so that all can be picked.
        let a = k as f32 * 2.4;
        let at = [here[0] + a.cos() * BESIDE, here[1] + a.sin() * BESIDE];
        h.contact = raid(&r.raid).map(|raid| c.put_contact(def, raid, at, at, None, Some(now + 1.0e6)));
    }
    if h.transfer.is_some_and(|id| !flying(c, id)) {
        h.transfer = None;
        h.craft = (h.craft + r.brings).min(r.capacity);
        let at = &c.systems[h.system].name;
        c.log(format!("Craft from {} have reached the hangar of {name} at {at}", l.trade.rival));
    }
    let mut back = 0;
    h.sorties.retain(|(id, n)| {
        let out = flying(c, *id);
        back += if out { 0 } else { *n };
        out
    });
    h.craft = (h.craft + back).min(r.capacity);
    // The next craft, while there is room for them.
    if now >= h.next_transfer.max(h.ready_at) && h.transfer.is_none() && h.craft < r.capacity {
        if let Some(raid) = raid(&r.transfer) {
            h.next_transfer = now + r.every as f64;
            let from = c.out_there(def, here, def.raids[raid].speed * r.trip);
            let id = c.put_contact(def, raid, from, here, None, None);
            h.transfer = Some(id);
            events.push(Event::Sighted { contact: id });
            let at = &c.systems[h.system].name;
            let text = format!("Contact: {} for the hangar of {name} at {at}", def.raids[raid].name);
            c.notice(text, NoticeKind::Contact, events);
        }
    }
    c.logistics.firms.list[k].hangar = Some(h);
}

/// Once a day: with a flight in the hangar it may attack a facility or a base of the player's.
fn hangar_attacks(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, k: usize, events: &mut Vec<Event>) {
    let Some(r) = &l.trade.hangar else { return };
    let Some(h) = &c.logistics.firms.list[k].hangar else { return };
    let (system, ready) = (h.system, c.hours >= h.ready_at && h.craft >= r.flight);
    if !ready || c.roll() >= r.chance {
        return;
    }
    let from = c.systems[system].pos;
    let raid = |id: &str| def.raids.iter().position(|x| x.id == id);
    let targets: Vec<usize> = (0..c.logistics.facilities.len())
        .filter(|&f| c.owner_of(f).is_none() && c.logistics.facilities[f].raider.is_none())
        .collect();
    // A facility half the time, if there is one; else the nearest base.
    let id = match raid(&r.attack).filter(|_| !targets.is_empty() && c.roll() < 0.5) {
        Some(raid) => {
            let f = targets[((c.roll() * targets.len() as f32) as usize).min(targets.len() - 1)];
            let at = c.systems[c.logistics.facilities[f].system].pos;
            c.logistics.facilities[f].attacks += 1;
            c.send_from(def, raid, Prey::Facility(f), at, from, events)
        }
        None => {
            let near = (0..c.bases.len())
                .filter(|&b| c.can_be_raided(def, b))
                .min_by(|&a, &b| distance(c.base_pos(a), from).total_cmp(&distance(c.base_pos(b), from)));
            let (Some(b), Some(raid)) = (near, raid(&r.base_attack)) else { return };
            let id = c.put_contact(def, raid, from, c.base_pos(b), Some(b), None);
            events.push(Event::Sighted { contact: id });
            let text = format!(
                "Contact: {} from the hangar of {}, heading for {}",
                def.raids[raid].name, l.corporations[k].name, c.bases[b].name
            );
            c.notice(text, NoticeKind::Contact, events);
            id
        }
    };
    if let Some(h) = &mut c.logistics.firms.list[k].hangar {
        h.craft -= r.flight;
        h.sorties.push((id, r.flight));
    }
}

/// A corporation with a grudge pays pirates to attack the player; now and then one pays them
/// to attack a competitor.
fn hire_pirates(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, k: usize, events: &mut Vec<Event>) {
    let Some(p) = &l.trade.pirates else { return };
    let raid = |id: &str| def.raids.iter().position(|r| r.id == id);
    let Some(band) = raid(&p.raid) else { return };
    // (Pirates with a pact are not for hire.)
    if c.pact(def, &def.raids[band].faction).is_some() {
        return;
    }
    if c.logistics.firms.list[k].money < p.fee as f64 * 2.0 {
        return;
    }
    let grudge = c.corp_standing(l, k) < p.below || c.defected(k);
    // (Pirates who like the player take fewer of these jobs, but they take them.)
    let share = c.raid_share(def, &def.raids[band].faction, false);
    let ours = grudge && share > 0.0 && c.roll() < p.against_player * share && !c.calm(def);
    let rivals = !ours && c.hours >= l.trade.peace as f64 && c.roll() < p.against_rivals;
    if !ours && !rivals {
        return;
    }
    if ours {
        c.alarmed();
    }
    // One of the player's facilities, or of another corporation's, that nobody attacks yet.
    let targets: Vec<usize> = (0..c.logistics.facilities.len())
        .filter(|&f| c.logistics.facilities[f].raider.is_none() && c.logistics.facilities[f].ready_at <= c.hours)
        .filter(|&f| if ours { c.owner_of(f).is_none() } else { c.owner_of(f).is_some_and(|o| o != k) })
        .collect();
    let pay = |c: &mut Campaign| c.logistics.firms.list[k].money -= p.fee as f64;
    if targets.is_empty() {
        // The player has nothing but bases.
        if let (true, Some(r)) = (ours, raid(&p.base_raid)) {
            pay(c);
            c.launch(def, r);
        }
        return;
    }
    let Some(warning) = l.response.as_ref().map(|r| r.warning) else { return };
    pay(c);
    let f = targets[((c.roll() * targets.len() as f32) as usize).min(targets.len() - 1)];
    let at = c.systems[c.logistics.facilities[f].system].pos;
    c.logistics.facilities[f].attacks += 1;
    c.send_band(def, band, Prey::Facility(f), at, warning, events);
}

/// A corporation with the money builds: a mining company where something is missing that the
/// others have to fetch from Earth, a maker its first factory, or another one when it cannot
/// keep up.
fn expand(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, k: usize, events: &mut Vec<Event>) {
    let (corp, t) = (&l.corporations[k], &l.trade);
    let sites: Vec<usize> = (0..c.logistics.facilities.len()).filter(|&f| c.owner_of(f) == Some(k)).collect();
    let building = sites.iter().any(|&f| c.logistics.facilities[f].ready_at > c.hours);
    if building || c.defected(k) {
        return;
    }
    let role = if corp.makes.is_empty() { Role::Mining } else { Role::Manufacturing };
    // Cut off from Earth, a maker without a factory here sets one up, and the miners open a mine
    // for what nobody digs: at once, whatever it costs them, or a thing could never be had again.
    let lacking = if c.earth_open(def) { Vec::new() } else { undug(c, def, l) };
    let must = !c.earth_open(def)
        && match role {
            Role::Mining => !lacking.is_empty(),
            _ => sites.is_empty(),
        };
    if !must && sites.len() as u32 >= corp.max_sites {
        return;
    }
    let Some(ftype) = l.facility_types.iter().position(|x| x.role == role) else { return };
    let cost = l.facility_types[ftype].cost as f64;
    if !must && c.logistics.firms.list[k].money < cost * t.expand_money as f64 {
        return;
    }
    // What is missing: the resources somebody is having sent from Earth, or would be.
    let sent =
        (c.logistics.facilities.iter()).flat_map(|x| x.site.iter().flat_map(|s| &s.imports).map(|(g, _, _)| g.clone()));
    let missing: Vec<String> = if must { lacking } else { sent.collect() };
    let need = match role {
        Role::Mining => !missing.is_empty(),
        _ => {
            let short = |f: &usize| {
                let has = |i: usize| c.logistics.facilities[*f].site.as_ref().map_or(0, |s| s.has(i));
                corp.makes.iter().filter(|(i, n)| has(*i) * 4 < *n).count() * 2 >= corp.makes.len()
            };
            sites.iter().all(short)
        }
    };
    if !must && (!need || c.roll() >= t.expand_chance) {
        return;
    }
    let Some(s) = place_for(c, def, l, ftype, Some(&missing), if must { f32::MAX } else { t.expand_reach }) else {
        return;
    };
    let firm = &mut c.logistics.firms.list[k];
    // (One that must build pays what it can, and keeps enough to buy its first ore.)
    firm.money -= if must { cost.min(firm.money.max(0.0) / 2.0) } else { cost };
    let ready = c.hours + l.facility_types[ftype].time as f64;
    c.logistics.facilities.push(Facility::new(ftype, s, ready, Some(Site { owner: k, ..Default::default() })));
    let what = l.facility_types[ftype].name.to_lowercase();
    c.notice(format!("{} is building a {what} at {}", corp.name, c.systems[s].name), NoticeKind::Other, events);
}

/// The raw materials that the makers here work with and nobody digs, or will when a mine that is
/// being built is ready.
fn undug(c: &Campaign, def: &StrategyDef, l: &LogisticsDef) -> Vec<String> {
    let makers = (0..l.corporations.len()).filter(|&k| !c.defected(k));
    let mut goods: Vec<String> = Vec::new();
    for (item, _) in makers.flat_map(|k| &l.corporations[k].makes) {
        for (g, _) in raw_of(def, l, *item) {
            if !goods.contains(&g) {
                goods.push(g);
            }
        }
    }
    // (A mine whose store is full still counts, one that has only its store left does not.)
    let dug = |g: &String| {
        c.logistics.facilities.iter().enumerate().any(|(f, x)| {
            let ground = l.systems[x.system].deposits.iter().zip(&c.logistics.reserves[x.system]);
            c.owner_of(f).is_some_and(|k| !c.defected(k))
                && l.facility_types[x.ftype].role == Role::Mining
                && ground.into_iter().any(|(d, r)| d.resource == *g && r.is_none_or(|r| r > 0.0))
        })
    };
    goods.retain(|g| !dug(g));
    goods
}

/// The system nearest one of the player's bases where a facility of type `ftype` can stand:
/// no other of that type there, and for a mine something to dig (one of the `missing`
/// resources, when they are given), no farther than `reach` from a base.
fn place_for(
    c: &Campaign,
    def: &StrategyDef,
    l: &LogisticsDef,
    ftype: usize,
    missing: Option<&[String]>,
    reach: f32,
) -> Option<usize> {
    let homes: Vec<[f32; 2]> = (0..c.bases.len()).map(|b| c.base_pos(b)).collect();
    let far = |s: usize| homes.iter().map(|h| distance(*h, c.systems[s].pos)).fold(f32::MAX, f32::min);
    let suits = |s: usize| {
        let star = &c.systems[s];
        let home = c.bases.iter().any(|b| b.system == s);
        let free = !home && !c.logistics.facilities.iter().any(|x| x.system == s && x.ftype == ftype);
        let ore = l.facility_types[ftype].role != Role::Mining || {
            let left = &c.logistics.reserves[s];
            (l.systems[s].deposits.iter().zip(left))
                .any(|(d, r)| missing.is_none_or(|m| m.contains(&d.resource)) && r.is_none_or(|r| r > 0.0))
        };
        !star.hidden && star.class != "black_hole" && !c.off_the_lanes(def, s) && free && ore && far(s) <= reach
    };
    (0..c.systems.len()).filter(|&s| suits(s)).min_by(|&a, &b| far(a).total_cmp(&far(b)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    /// A mining company and a gunsmith on the sample map, whose `laser` takes 2 iron.
    const MORE: &str = "
resources: {iron: {name: Iron}, gold: {name: Gold}}
facility_types:
  mine: {name: Mine, role: mining, cost: 1000, time: 10h}
  works: {name: Works, role: manufacturing, cost: 1000, time: 10h}
logistics: {ambush_chance: 0%, survey_attack_chance: 0%, convoy_speed: 1000, response: {raid: band, warning: 1h, wear: 10%, disabled: 50%, repair: 0%}}
corporations:
  diggers: {name: Diggers, money: 10000, max_sites: 2, start: [{facility: mine, system: b}]}
  smiths: {name: Smiths, money: 10000, makes: {laser: 4}, rate: 100, max_sites: 2, start: [{facility: works, system: a}]}
trade:
  materials: {iron: 10, gold: 50}
  sales: 0%
  earth: {price: 150%, time: 100h}
  transports: {speed: 1000, unload: 1h, ambush_chance: 0%}
  pirates: {raid: band, base_raid: band, fee: 100, below: -40, against_player: 100%, against_rivals: 0%, buys: 0%}
  fighters: {cost: 100, max: 1, chance: 100%, repel: 100%, loss: 0%}
  expand: {chance: 100%, money: 1.1, reach: 100000}
  defection: 0.2
relations: {dynamic: true, start: {diggers: 0, smiths: 0}}
";

    fn world() -> (StrategyDef, Campaign) {
        let (d, errors) = build(&(SAMPLE.to_string() + MORE));
        assert!(errors.is_empty(), "{errors:?}");
        let mut d = d.unwrap();
        let mut band = d.raids[0].clone();
        (band.id, band.chance, band.speed) = ("band".into(), 0.0, 100.0);
        d.raids = vec![band];
        let laser = d.item("laser").unwrap();
        let l = d.logistics.as_mut().unwrap();
        l.item_components[laser] = vec![("iron".into(), 2.0)];
        l.systems[1].deposits =
            vec![crate::content::logistics::Deposit { resource: "iron".into(), rate: 240.0, reserve: None }];
        let c = Campaign::new(&d, 0, 5);
        (d, c)
    }

    fn run(c: &mut Campaign, d: &StrategyDef, hours: f64) {
        let end = c.hours + hours;
        while c.hours < end {
            c.advance(d, (end - c.hours).min(1.0));
        }
    }

    /// The gunsmiths' factory (the second site), and what a laser is.
    fn works(c: &Campaign, d: &StrategyDef) -> (usize, usize) {
        let f = (0..c.logistics.facilities.len()).find(|&f| c.owner_of(f) == Some(1)).unwrap();
        (f, d.item("laser").unwrap())
    }

    /// The world above, where a corporation refuses below 10 %.
    fn proud() -> (StrategyDef, Campaign) {
        let (mut d, c) = world();
        d.logistics.as_mut().unwrap().trade.refuses_below = Some(10.0);
        (d, c)
    }

    fn stand(c: &mut Campaign, faction: &str, at: f32) {
        c.story.standing.iter_mut().find(|(f, _)| f == faction).unwrap().1 = at;
    }

    #[test]
    fn a_corporation_that_refuses_keeps_its_goods_from_earth_too() {
        let (d, mut c) = proud();
        let l = d.logistics.as_ref().unwrap();
        let (_, laser) = works(&c, &d);
        c.money = 1.0e6;
        // At 10 % exactly it still sells, dearly.
        stand(&mut c, "smiths", -80.0);
        assert!(!c.refuses(l, 1) && c.withheld(&d, laser).is_empty());
        c.buy(&d, 0, Product::Item(laser), 1).unwrap();
        stand(&mut c, "smiths", -81.0);
        assert_eq!(c.withheld(&d, laser), [1]);
        assert_eq!(c.buy_plan(&d, 0, laser, 9), Some(vec![]));
        let money = c.money;
        let e = c.buy(&d, 0, Product::Item(laser), 1).unwrap_err();
        assert!(e.contains("unavailable: Smiths refuses"), "{e}");
        assert!(c.money == money && c.purchase_cost(&d, 0, Product::Item(laser), 2) > 0.0, "never for nothing");
        // What nobody here makes comes from Earth as ever, and so do craft.
        let other = (0..d.items.len()).find(|&i| i != laser && d.items[i].cost > 0.0);
        if let Some(i) = other {
            assert!(c.withheld(&d, i).is_empty() && !c.buy_plan(&d, 0, i, 1).unwrap().is_empty());
        }
        // One that has changed sides is an enemy: then Earth sends what it made.
        c.logistics.firms.list[1].defected = true;
        assert!(c.withheld(&d, laser).is_empty());
        assert_eq!(c.buy_plan(&d, 0, laser, 1).unwrap()[0].site, None);
        // Without the key they always sell.
        let (d, mut c) = world();
        stand(&mut c, "smiths", -99.0);
        assert!(!c.refuses(d.logistics.as_ref().unwrap(), 1));
        assert!(c.buy_plan(&d, 0, laser, 1).unwrap()[0].site.is_some());
    }

    #[test]
    fn a_second_maker_who_sells_is_enough() {
        let (mut d, c0) = proud();
        let laser = d.item("laser").unwrap();
        let l = d.logistics.as_mut().unwrap();
        l.corporations[0].makes = vec![(laser, 2)];
        let mut c = c0;
        stand(&mut c, "smiths", -90.0);
        assert!(c.withheld(&d, laser).is_empty(), "the other has none now, but would sell");
        assert_eq!(c.buy_plan(&d, 0, laser, 1).unwrap()[0].site, None, "so Earth sends it");
        stand(&mut c, "diggers", -90.0);
        assert_eq!(c.withheld(&d, laser), [0, 1]);
        assert_eq!(c.firm_names(&d, &[0, 1]), "Diggers and Smiths");
    }

    #[test]
    fn the_player_is_told_once_and_can_always_win_them_back() {
        let (d, mut c) = proud();
        let l = d.logistics.as_ref().unwrap();
        let said = |c: &mut Campaign, hours: u32| {
            let mut all = Vec::new();
            for _ in 0..hours {
                all.extend(c.advance(&d, 1.0));
            }
            let about = |e: &Event| matches!(e, Event::Notice(t, _) if t.contains("sells you nothing") || t.contains("deals with you again"));
            all.iter().filter(|e| about(e)).count()
        };
        assert_eq!(said(&mut c, 5), 0);
        stand(&mut c, "smiths", -95.0);
        assert_eq!(said(&mut c, 5), 1, "once");
        // It is saved, so a loaded game does not say it again.
        let text = crate::campaign::save::write(&c, &d, "t", &[]);
        assert!(crate::campaign::save::read(&text, &d, &[]).unwrap().logistics.firms.list[1].refusing);
        // Nothing but battles won, as in any week. (They do not sell, but they hear of it.)
        let mut won = 0;
        while c.refuses(l, 1) {
            c.corps_hear_of_battle(&d, "win");
            won += 1;
            assert!(won < 100, "trust comes back");
        }
        assert_eq!(won, (15.0 / l.trade.battle_won).ceil() as i32);
        assert_eq!(said(&mut c, 5), 1, "and once when it is over");
        // Defending one of their sites is worth many such battles.
        stand(&mut c, "smiths", -95.0);
        c.move_corp(&d, 1, l.trade.defended);
        c.move_corp(&d, 1, l.trade.defended);
        assert!(!c.refuses(l, 1));
    }

    #[test]
    fn a_corporation_that_changed_sides_keeps_its_standing() {
        let (mut d, mut c) = world();
        let r = d.story.relations.as_mut().unwrap();
        r.drift = 5.0;
        // Even one with a place of its own to go back to.
        r.ties.returns = vec![crate::content::relations::Returns { faction: "smiths".into(), to: 0.0, by: 9.0 }];
        stand(&mut c, "smiths", -100.0);
        stand(&mut c, "diggers", -50.0);
        c.logistics.firms.list[1].defected = true;
        (0..3).for_each(|_| c.drift_standings(&d));
        assert_eq!((c.story.standing("smiths"), c.story.standing("diggers")), (-100.0, -35.0));
        c.logistics.firms.list[1].defected = false;
        c.drift_standings(&d);
        assert_eq!(c.story.standing("smiths"), -91.0, "before that it goes back");
    }

    /// The same with the default campaign's numbers, and time alone does it too: a grudge fades.
    #[test]
    fn in_the_default_campaign_a_refusal_never_lasts_for_ever() {
        let rules = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        })
        .unwrap()
        .rules;
        let d = rules.strategy.as_ref().unwrap();
        let l = d.logistics.as_ref().unwrap();
        assert_eq!((l.trade.reputation, l.trade.refuses_below), (0.4, Some(10.0)));
        for k in 0..l.corporations.len() {
            let id = l.corporations[k].id.clone();
            let mut c = Campaign::new(d, 0, 2);
            stand(&mut c, &id, -95.0);
            assert!(c.refuses(l, k));
            (0..15).for_each(|_| c.corps_hear_of_battle(d, "win"));
            assert!(!c.refuses(l, k), "{id}: fifteen battles");
            stand(&mut c, &id, -95.0);
            (0..2).for_each(|_| c.move_corp(d, k, l.trade.defended));
            assert!(!c.refuses(l, k), "{id}: two defences");
            stand(&mut c, &id, -95.0);
            (0..8).for_each(|_| c.drift_standings(d));
            assert!(!c.refuses(l, k), "{id}: eight months");
        }
    }

    #[test]
    fn a_factory_buys_from_the_mine_and_fills_its_shelves() {
        let (d, mut c) = world();
        let (f, laser) = works(&c, &d);
        assert_eq!(c.logistics.facilities[f].site.as_ref().unwrap().has(laser), 2, "half a stock to begin with");
        run(&mut c, &d, 100.0);
        assert_eq!(c.logistics.facilities[f].site.as_ref().unwrap().has(laser), 4, "and then a full one, no more");
        let firms = &c.logistics.firms.list;
        assert!(firms[1].money < 10_000.0 && firms[0].money > 10_000.0, "the iron was paid for: {firms:?}");
        // None of it is the player's.
        assert!(c.facility_allowed(&d, 0, 1).is_ok() || !c.logistics.surveyed[1]);
        assert!(c.supply_traffic(&d, &[]).is_empty());
    }

    #[test]
    fn a_purchase_takes_the_stock_first_and_the_rest_from_earth() {
        let (d, mut c) = world();
        let (f, laser) = works(&c, &d);
        let plan = c.buy_plan(&d, 0, laser, 3).unwrap();
        assert_eq!(plan.iter().map(|o| (o.count, o.site)).collect::<Vec<_>>(), [(2, Some(f)), (1, None)]);
        assert!(plan[0].hours < plan[1].hours && plan[0].each < plan[1].each, "{plan:?}");
        let cost = c.purchase_cost(&d, 0, Product::Item(laser), 3);
        let money = c.money;
        c.buy(&d, 0, Product::Item(laser), 3).unwrap();
        assert_eq!(c.money, money - cost);
        assert_eq!(c.logistics.facilities[f].site.as_ref().unwrap().has(laser), 0);
        assert!(c.demand(laser) > 0.0);
        let had = c.stock_at(0, laser);
        run(&mut c, &d, 3.0);
        assert_eq!(c.stock_at(0, laser), had + 2, "from next door in an hour");
        run(&mut c, &d, 100.0);
        assert_eq!(c.stock_at(0, laser), had + 3);
    }

    #[test]
    fn a_factory_with_regular_freight_keeps_a_working_stock() {
        let (mut d, mut c) = world();
        d.logistics.as_mut().unwrap().trade.freight =
            Some(crate::content::corporations::Freight { stock: 20.0, load: 5.0 });
        let (f, _) = works(&c, &d);
        run(&mut c, &d, 1.0);
        assert!(c.logistics.convoys.iter().any(|v| v.owner == Some(1)), "sent for before anything is short");
        run(&mut c, &d, 200.0);
        let iron = c.logistics.facilities[f].store.iter().find(|(g, _)| g == "iron").map_or(0.0, |(_, n)| *n);
        assert!((15.0..=25.0).contains(&iron), "{iron} in store");
    }

    #[test]
    fn what_earth_sends_comes_out_of_the_gate_on_its_last_leg() {
        let (mut d, mut c) = world();
        d.logistics.as_mut().unwrap().trade.gate = Some(crate::content::corporations::Gate {
            system: "b".into(),
            carrier: "Earth Line".into(),
            color: [1.0; 3],
            text: String::new(),
            lost_name: Some("Wreck".into()),
            lost_text: String::new(),
        });
        let laser = d.item("laser").unwrap();
        let gate = c.gate(&d).unwrap();
        let (f, _) = works(&c, &d);
        c.logistics.facilities[f].site.as_mut().unwrap().change(laser, -2);
        c.buy(&d, 0, Product::Item(laser), 1).unwrap();
        let flights = |c: &Campaign| {
            c.freighters_in_flight(&d).into_iter().filter(|f| f.earth && f.site.is_none()).collect::<Vec<_>>()
        };
        assert!(flights(&c).is_empty(), "still far beyond the gate");
        let trip = c.transport_way(&d, gate, 0) as f64 / 1000.0;
        c.deliveries[0].arrive_at = c.hours + 1.0 + trip * 0.5;
        let seen = flights(&c);
        assert_eq!((seen.len(), seen[0].from, seen[0].owner), (1, gate, None));
        assert_ne!(seen[0].pos, c.systems[gate].pos, "halfway along");
        assert_eq!(seen[0].ahead.last(), Some(&c.base_pos(0)));
    }

    #[test]
    fn scarcity_and_dislike_raise_the_price() {
        let (d, mut c) = world();
        let (f, laser) = works(&c, &d);
        let price = |c: &Campaign| c.buy_plan(&d, 0, laser, 1).unwrap()[0].each;
        let usual = price(&c);
        c.move_corp(&d, 1, -50.0);
        assert!(price(&c) > usual);
        c.move_corp(&d, 1, 100.0);
        assert!(price(&c) < usual);
        c.move_corp(&d, 1, -50.0);
        c.logistics.facilities[f].site.as_mut().unwrap().change(laser, -1);
        assert!(price(&c) > usual, "one left");
    }

    /// `trade.earth.until`: no goods, no craft and no ore from Earth, and the companies here set up
    /// what they need, however poor they are.
    #[test]
    fn once_earth_is_cut_off_there_is_only_what_the_region_makes() {
        let (mut d, mut c) = world();
        d.logistics.as_mut().unwrap().trade.earth_until = Some("fallen".into());
        c.money = 1.0e6;
        let (f, laser) = works(&c, &d);
        assert!(c.earth_open(&d) && c.buy_plan(&d, 0, laser, 99).unwrap().iter().any(|o| o.site.is_none()));
        c.flags.push("fallen".into());
        let have = c.logistics.facilities[f].site.as_ref().unwrap().has(laser);
        assert!(have > 0);
        assert_eq!(c.buy_plan(&d, 0, laser, 99).unwrap().iter().map(|o| o.count).sum::<u32>(), have);
        let money = c.money;
        assert!(c.buy(&d, 0, Product::Item(laser), have + 1).unwrap_err().contains("to be had"));
        assert_eq!(c.money, money, "nothing is paid for what does not come");
        c.buy(&d, 0, Product::Item(laser), have).unwrap();
        assert!(c.buy_plan(&d, 0, laser, 1).unwrap().is_empty());
        // Neither the miners nor the smiths have a site left, nor the money for one (1,000).
        while !c.logistics.facilities.is_empty() {
            c.remove_facility(0);
        }
        c.logistics.firms.list.iter_mut().for_each(|x| x.money = 500.0);
        run(&mut c, &d, 24.0 * 12.0);
        for k in 0..2 {
            assert!(
                (0..c.logistics.facilities.len()).any(|f| c.owner_of(f) == Some(k)),
                "company {k} has a site again"
            );
        }
        assert!(c.buy_plan(&d, 0, laser, 1).unwrap().iter().any(|o| o.site.is_some()), "and there are lasers again");
        let sent = c.logistics.facilities.iter().flat_map(|x| &x.site).map(|s| s.imports.len()).sum::<usize>();
        assert_eq!(sent + c.logistics.imports.len(), 0, "nothing came from Earth for it");
    }

    #[test]
    fn without_a_mine_the_materials_come_from_earth_and_somebody_builds_one() {
        let (d, mut c) = world();
        c.remove_facility(0);
        let (f, _) = works(&c, &d);
        run(&mut c, &d, 2.0);
        assert!(!c.logistics.facilities[f].site.as_ref().unwrap().imports.is_empty());
        run(&mut c, &d, 48.0);
        assert!((0..c.logistics.facilities.len()).any(|f| c.owner_of(f) == Some(0)), "the miners build again");
    }

    #[test]
    fn an_attacked_company_buys_a_fighter_that_drives_the_next_ones_off() {
        let (d, mut c) = world();
        let (f, _) = works(&c, &d);
        run(&mut c, &d, 25.0);
        assert_eq!(c.logistics.facilities[f].site.as_ref().unwrap().guards, 0, "never attacked: none");
        c.logistics.firms.list[1].attacks = 1;
        run(&mut c, &d, 25.0);
        assert_eq!(c.logistics.facilities[f].site.as_ref().unwrap().guards, 1);
        let at = c.systems[c.logistics.facilities[f].system].pos;
        c.send_band(&d, 0, Prey::Facility(f), at, 1.0, &mut Vec::new());
        assert_eq!(c.logistics.firms.list[1].attacks, 2);
        run(&mut c, &d, 5.0);
        assert!(c.contacts.is_empty() && c.logistics.facilities[f].raider.is_none());
    }

    #[test]
    fn a_grudge_pays_pirates_and_the_bottom_changes_sides() {
        let (d, mut c) = world();
        run(&mut c, &d, 25.0);
        assert!(c.contacts.is_empty(), "neutral: nobody is hired");
        c.move_corp(&d, 1, -60.0);
        run(&mut c, &d, 24.0);
        assert_eq!(c.contacts.len(), 1, "raiders for the player's base");
        let mood = c.story.aggression;
        c.move_corp(&d, 1, -100.0);
        run(&mut c, &d, 24.0);
        assert!(c.logistics.firms.list[1].defected && c.reputation(d.logistics.as_ref().unwrap(), 1) == 0.0);
        assert!(c.story.aggression >= mood);
        let (_, laser) = works(&c, &d);
        assert!(c.buy_plan(&d, 0, laser, 1).unwrap()[0].site.is_none(), "it sells to us no more");
        c.move_corp(&d, 1, 100.0);
        assert_eq!(c.corp_standing(d.logistics.as_ref().unwrap(), 1), -100.0, "for good");
    }

    #[test]
    fn saving_or_losing_a_site_moves_its_owners_standing() {
        let (d, mut c) = world();
        let l = d.logistics.as_ref().unwrap();
        let (f, _) = works(&c, &d);
        let at = c.systems[c.logistics.facilities[f].system].pos;
        c.send_band(&d, 0, Prey::Facility(f), at, 0.0, &mut Vec::new());
        let id = c.logistics.facilities[f].raider.unwrap();
        c.battle_result(&d, id, "win", &[], 1);
        assert_eq!((c.corp_standing(l, 0), c.corp_standing(l, 1)), (1.0, 11.0));
        c.logistics.facilities[f].raider = None;
        c.send_band(&d, 0, Prey::Facility(f), at, 0.0, &mut Vec::new());
        let id = c.logistics.facilities[f].raider.unwrap();
        c.battle_result(&d, id, "lose", &[], 0);
        assert_eq!(c.corp_standing(l, 1), -1.0);
        assert!((0..c.logistics.facilities.len()).all(|f| c.owner_of(f) != Some(1)), "the works are gone");
    }

    #[test]
    fn it_is_all_saved_and_an_older_save_gets_its_corporations() {
        let (d, mut c) = world();
        c.buy(&d, 0, Product::Item(d.item("laser").unwrap()), 1).unwrap();
        run(&mut c, &d, 2.0);
        let text = crate::campaign::save::write(&c, &d, "sample", &[]);
        let r = crate::campaign::save::read(&text, &d, &[]).unwrap();
        assert_eq!(r.logistics.firms.list, c.logistics.firms.list);
        for (a, b) in c.logistics.facilities.iter().zip(&r.logistics.facilities) {
            let (a, b) = (a.site.as_ref().unwrap(), b.site.as_ref().unwrap());
            assert_eq!((a.owner, &a.stock, a.guards), (b.owner, &b.stock, b.guards));
            assert_eq!(a.making.map(|m| (m.0, m.1)), b.making.map(|m| (m.0, m.1)));
        }
        // Made before there were any.
        let mut old = d.clone();
        old.logistics.as_mut().unwrap().corporations.clear();
        let text = crate::campaign::save::write(&Campaign::new(&old, 0, 5), &old, "sample", &[]);
        let r = crate::campaign::save::read(&text, &d, &[]).unwrap();
        assert_eq!(r.logistics.facilities.len(), 2);
        assert!(r.logistics.firms.list.iter().all(|f| f.founded));
    }

    #[test]
    fn a_defector_gets_a_hangar_and_attacks_only_with_craft_flown_in() {
        let mut d = world().0;
        let mut raids = vec![d.raids[0].clone(); 4];
        for (r, id) in raids.iter_mut().zip(["band", "den", "ferry", "saucers"]) {
            r.id = id.into();
            r.strikes = id == "saucers";
        }
        d.raids = raids;
        d.logistics.as_mut().unwrap().trade.pirates = None;
        d.logistics.as_mut().unwrap().trade.hangar = Some(crate::content::corporations::Hangar {
            raid: "den".into(),
            transfer: "ferry".into(),
            attack: "band".into(),
            base_attack: "saucers".into(),
            time: 10.0,
            every: 1000.0,
            trip: 30.0,
            capacity: 4,
            brings: 2,
            flight: 2,
            chance: 1.0,
        });
        let mut c = Campaign::new(&d, 0, 5);
        c.move_corp(&d, 1, -100.0);
        run(&mut c, &d, 2.0);
        let hangar = |c: &Campaign| c.logistics.firms.list[1].hangar.clone().unwrap();
        assert!(hangar(&c).ready_at > c.hours, "being built");
        run(&mut c, &d, 20.0);
        let h = hangar(&c);
        assert!(h.contact.is_some() && h.transfer.is_some(), "open, and the first craft are on their way: {h:?}");
        assert_eq!((h.craft, h.sorties.len()), (0, 0), "nothing to attack with yet");

        // Shot down on the way, they never arrive.
        let mut won = c.clone();
        won.battle_result(&d, h.transfer.unwrap(), "win", &[], 2);
        run(&mut won, &d, 72.0);
        assert_eq!((hangar(&won).craft, hangar(&won).sorties.len()), (0, 0));

        // Left alone, they arrive and then they attack.
        let mut n = 0;
        while hangar(&c).sorties.is_empty() && n < 72 {
            run(&mut c, &d, 1.0);
            n += 1;
        }
        let h = hangar(&c);
        assert_eq!((h.craft, h.sorties.len()), (0, 1), "{h:?}");
        let text = crate::campaign::save::write(&c, &d, "sample", &[]);
        let r = crate::campaign::save::read(&text, &d, &[]).unwrap();
        assert_eq!(r.logistics.firms.list, c.logistics.firms.list);

        // The hangar destroyed: the site goes with it.
        c.battle_result(&d, h.contact.unwrap(), "win", &[], 1);
        assert!(c.logistics.firms.list[1].hangar.is_none());
        assert!((0..c.logistics.facilities.len()).all(|f| c.owner_of(f) != Some(1)));
    }
}
