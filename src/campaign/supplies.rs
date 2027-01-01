//! # Parts for the workshops: who sends what a job lacks
//!
//! A thing made from parts (`components:`) waits until they are in the base's store. The
//! player's own mines and manufacturing centers send what they can ([`super::logistics`]).
//! With `trade.supply_jobs: yes` the corporations see to the rest, unasked:
//!
//! 1. A **part** (a ray emitter: a component that is also an item) is bought from the stock of
//!    a corporation that makes it, and comes by its transport.
//! 2. What nobody has in stock is **wanted**: a factory that makes it takes it up next, before
//!    anything for its own shelves ([`Campaign::parts_wanted`]).
//! 3. A **raw material** comes by convoy from a corporation's mine.
//! 4. What nobody on the frontier makes or digs is sent from Earth, dearer and slower. With
//!    `trade.supply_from_earth: yes` so is what they make but have none of: a workshop does not
//!    stand still for a maker's sake.
//! 5. What is made or dug here, but only by companies that refuse to deal with the player
//!    (`trade.refuses_below`), does not come at all: the job waits until one of them does.
//!
//! All of it is paid for when it leaves, so a job never runs the player into debt. It is
//! bought for the next [`AHEAD`] units of a job, not for all of a long one at once.

use super::logistics::{amount, Convoy, Dest};
use super::{Campaign, Delivery, Product};
use crate::content::logistics::{LogisticsDef, Role};
use crate::content::strategy::StrategyDef;

/// Units of each job for which parts are bought: the one that waits, and one more.
pub(super) const AHEAD: u32 = 2;

/// Raw materials on their way from Earth.
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    /// The base they are for (with `logistics.carriers` a facility of the player's, too).
    pub to: Dest,
    pub goods: String,
    pub amount: f32,
    /// The hour they arrive.
    pub at: f64,
}

/// Something a corporation sold to Earth, on its way to the gate (`trade.earth.gate`). It is
/// paid for already: only the map still cares.
#[derive(Debug, Clone, PartialEq)]
pub struct Export {
    /// The corporation, and the system the ship left.
    pub owner: usize,
    pub from: usize,
    /// The item (an index) and how many.
    pub item: usize,
    pub count: u32,
    /// The hour it reaches the gate.
    pub at: f64,
}

/// How a base gets the goods a job lacks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    /// Already on the way: hours until they arrive, when that is known.
    Coming(Option<f64>),
    /// The player's own mine or manufacturing center sends them.
    Own,
    /// Corporation `k` has them, for so much apiece.
    Stock(usize, f64),
    /// Corporation `k` makes them, and will take them up next.
    Made(usize),
    /// They come from Earth, for so much apiece and in so many hours.
    Earth(f64, f64),
    /// Corporation `k` has them, and sells the player nothing (`trade.refuses_below`).
    Refused(usize),
    /// Nobody can send any.
    Nobody,
    /// Nobody in the region has any, and Earth is out of reach (`trade.earth.until`).
    CutOff,
}

impl Campaign {
    /// Whether the corporations supply the workshops in this campaign.
    pub(super) fn supplied<'a>(&self, def: &'a StrategyDef) -> Option<&'a LogisticsDef> {
        def.logistics.as_ref().filter(|l| l.trade.supply_jobs && !l.corporations.is_empty())
    }

    /// What the jobs of base `b` lack for the units they still have to begin, at most `units`
    /// of each job: neither here nor on its way. Nothing for a base where nobody can make them.
    pub(super) fn lacking(&self, def: &StrategyDef, b: usize, units: u32) -> Vec<(String, f32)> {
        let mut needs: Vec<(String, f32)> = Vec::new();
        if self.work_rate(def, b) <= 0.0 {
            return needs;
        }
        for j in &self.bases[b].jobs {
            let n = j.count.saturating_sub(u32::from(j.started)).min(units.max(self.units_ahead(def, b, j.product)));
            for (goods, each) in super::parts_of(def, j.product) {
                super::logistics::add(&mut needs, goods, each * n as f32);
            }
        }
        for (goods, n) in &mut needs {
            *n -= self.goods_at(def, b, goods) + self.on_the_way(def, b, goods);
        }
        needs.retain(|(_, n)| *n > 1e-3);
        needs
    }

    /// With `trade.supply_from_earth`: how many of `product` the workshops of base `b` make while
    /// a load travels from Earth, and one more. Fewer parts than that, and they would stand
    /// still until the next load.
    fn units_ahead(&self, def: &StrategyDef, b: usize, product: Product) -> u32 {
        let Some(l) = def.logistics.as_ref().filter(|l| l.trade.supply_from_earth) else { return 0 };
        let work = match product {
            Product::Item(i) => def.items[i].prod_time,
            Product::Hull(h) => def.hulls[h].prod_time,
            Product::Pilot(_) | Product::Craft(_) => return 0,
        };
        (l.trade.earth_time * self.work_rate(def, b) / work.max(1.0)).ceil() as u32 + 1
    }

    /// How many of `item` are on the benches of companies that deal with the player.
    fn being_made(&self, l: &LogisticsDef, item: usize) -> u32 {
        let sites = self.logistics.facilities.iter().filter_map(|f| f.site.as_ref());
        let ours = sites.filter(|s| !self.defected(s.owner) && !self.refuses(l, s.owner));
        ours.filter_map(|s| s.making).filter(|(i, _, _)| *i == item).map(|(_, n, _)| n).sum()
    }

    /// How much of `goods` is on its way to base `b`, by whatever means.
    fn on_the_way(&self, def: &StrategyDef, b: usize, goods: &str) -> f32 {
        let bought = |d: &&Delivery| d.base == b && matches!(d.product, Product::Item(i) if def.items[i].id == goods);
        super::logistics::inbound(self, Dest::Base(b), goods)
            + self.deliveries.iter().filter(bought).map(|d| d.count as f32).sum::<f32>()
            + self.logistics.imports.iter().filter(|m| m.to == Dest::Base(b) && m.goods == goods).map(|m| m.amount).sum::<f32>()
            // (What is ordered and has not left: without carriers that is a facility's affair.)
            + def.logistics.as_ref().filter(|l| l.carriers.is_some()).map_or(0.0, |_| self.ordered(Dest::Base(b), goods))
    }

    /// Whether a facility of the player's own sends `goods` to base `b`: a mine that digs them,
    /// or a manufacturing center that can get everything its recipe takes. (With carriers: any
    /// place of theirs from which they arrive first.)
    pub(super) fn own_source(&self, def: &StrategyDef, l: &LogisticsDef, b: usize, goods: &str) -> bool {
        if l.carriers.is_some() {
            return self.own_wins(def, b, goods);
        }
        let at = self.bases[b].system;
        if l.is_resource(goods) {
            return self.supplier(l, Role::Mining, goods, at).is_some();
        }
        let Some(r) = l.recipe_for(goods) else { return false };
        let Some(f) = self.supplier(l, Role::Manufacturing, goods, at) else { return false };
        let x = &self.logistics.facilities[f];
        // (What is finished or being made there counts, whatever is left of the inputs.)
        amount(&x.store, goods) >= 1.0
            || x.lines.iter().any(|line| l.recipes[line.recipe].component == goods)
            || r.inputs
                .iter()
                .all(|(g, n)| amount(&x.store, g) >= *n || self.supplier(l, Role::Mining, g, x.system).is_some())
    }

    /// The corporation with a working factory that makes `item`, if any deals with the player.
    fn maker_of(&self, l: &LogisticsDef, item: usize) -> Option<usize> {
        (0..self.logistics.facilities.len()).find_map(|f| {
            let k = self.owner_of(f).filter(|&k| !self.logistics.firms.list[k].defected)?;
            let makes = !self.refuses(l, k) && l.corporations[k].makes.iter().any(|(i, _)| *i == item);
            let factory = l.facility_types[self.logistics.facilities[f].ftype].role == Role::Manufacturing;
            (makes && factory && self.facility_works(l, f)).then_some(k)
        })
    }

    /// The nearest corporation's mine with some of `goods` to sell to base `b`: the facility.
    fn mine_with(&self, l: &LogisticsDef, b: usize, goods: &str, least: f32) -> Option<usize> {
        self.mine_of(l, b, goods, least, false)
    }

    /// The corporation whose mine digs `goods` but that sells the player none, when no other
    /// company digs them.
    fn mine_shut(&self, l: &LogisticsDef, b: usize, goods: &str) -> Option<usize> {
        l.trade.refuses_below?;
        if self.mine_with(l, b, goods, 0.0).is_some() {
            return None;
        }
        self.owner_of(self.mine_of(l, b, goods, 0.0, true)?)
    }

    /// The nearest mine with at least `least` of `goods` whose company does (or does not) refuse.
    fn mine_of(&self, l: &LogisticsDef, b: usize, goods: &str, least: f32, refusing: bool) -> Option<usize> {
        let at = self.base_pos(b);
        (0..self.logistics.facilities.len())
            .filter(|&f| {
                let x = &self.logistics.facilities[f];
                self.owner_of(f)
                    .is_some_and(|k| !self.logistics.firms.list[k].defected && self.refuses(l, k) == refusing)
                    && l.facility_types[x.ftype].role == Role::Mining
                    && self.facility_works(l, f)
                    && self.digs(l, f, goods)
                    && amount(&x.store, goods) >= least
            })
            .min_by(|&x, &y| {
                let far = |f: usize| super::distance(self.systems[self.logistics.facilities[f].system].pos, at);
                far(x).total_cmp(&far(y))
            })
    }

    /// What a unit of a raw material costs the player from corporation `k`.
    pub(super) fn material_price(&self, l: &LogisticsDef, k: usize, goods: &str) -> f64 {
        let friend = 1.0 - l.trade.reputation * self.corp_standing(l, k) / 100.0;
        (l.trade.material(goods) * friend) as f64
    }

    /// Where base `b` gets `goods` that a job there lacks (`None`: this campaign's workshops
    /// see to themselves).
    pub fn source_of(&self, def: &StrategyDef, b: usize, goods: &str) -> Option<Source> {
        let l = self.supplied(def)?;
        let ordered = if l.carriers.is_some() { self.ordered(Dest::Base(b), goods) } else { 0.0 };
        if ordered > 0.0 {
            return Some(Source::Own);
        }
        if self.on_the_way(def, b, goods) > 0.0 {
            let mine = |d: &&Delivery| d.base == b && matches!(d.product, Product::Item(i) if def.items[i].id == goods);
            let bought = self.deliveries.iter().filter(mine).map(|d| d.arrive_at);
            let sent =
                self.logistics.imports.iter().filter(|m| m.to == Dest::Base(b) && m.goods == goods).map(|m| m.at);
            let first = bought.chain(sent).min_by(f64::total_cmp);
            return Some(Source::Coming(first.map(|t| (t - self.hours).max(0.0))));
        }
        if self.own_source(def, l, b, goods) {
            return Some(Source::Own);
        }
        let earth = l.trade.earth_time as f64;
        if l.is_resource(goods) {
            if let Some(k) = self.mine_shut(l, b, goods) {
                return Some(Source::Refused(k));
            }
            return Some(match self.mine_with(l, b, goods, 0.0).and_then(|f| self.owner_of(f)) {
                Some(k) => Source::Stock(k, self.material_price(l, k, goods)),
                None if !self.earth_open(def) => Source::CutOff,
                None => Source::Earth((l.trade.material(goods) * l.trade.earth_price) as f64, earth),
            });
        }
        let Some(item) = def.item(goods).filter(|&i| def.items[i].cost > 0.0) else { return Some(Source::Nobody) };
        let offer = self.buy_plan(def, b, item, 1).and_then(|p| p.first().copied());
        if let Some((o, k)) = offer.and_then(|o| Some((o, self.owner_of(o.site?)?))) {
            return Some(Source::Stock(k, o.each));
        }
        if let Some(&k) = self.withheld(def, item).first() {
            return Some(Source::Refused(k));
        }
        Some(match self.maker_of(l, item) {
            Some(k) if !l.trade.supply_from_earth || !self.earth_open(def) || self.being_made(l, item) > 0 => {
                Source::Made(k)
            }
            None if !self.earth_open(def) => Source::CutOff,
            _ => Source::Earth((def.items[item].cost * l.trade.earth_price) as f64, earth),
        })
    }

    /// How many of `item` the player's workshops wait for and nobody has yet, for the factories:
    /// all that their jobs will need.
    pub(super) fn parts_wanted(&self, def: &StrategyDef, item: usize) -> u32 {
        let Some(l) = self.supplied(def) else { return 0 };
        let id = &def.items[item].id;
        let short = |b: usize| {
            let lacks = self.lacking(def, b, u32::MAX);
            let n = amount(&lacks, id);
            if n > 0.0 && !self.own_source(def, l, b, id) {
                n.ceil() as u32
            } else {
                0
            }
        };
        let wanted: u32 = (0..self.bases.len()).map(short).sum();
        let sites = self.logistics.facilities.iter().filter_map(|f| f.site.as_ref());
        let there: u32 =
            sites.map(|s| s.has(item) + s.making.filter(|(i, _, _)| *i == item).map_or(0, |(_, n, _)| n)).sum();
        wanted.saturating_sub(there)
    }

    /// Whether anything is known that `item` is a part of. (True of what is no part at all.)
    pub(super) fn part_has_use(&mut self, def: &StrategyDef, item: usize) -> bool {
        let Some(l) = def.logistics.as_ref() else { return true };
        let id = &def.items[item].id;
        if !l.components.iter().any(|(c, _)| c == id) {
            return true;
        }
        let uses = |parts: &[(String, f32)]| parts.iter().any(|(g, _)| g == id);
        let in_items = l.item_components.iter().enumerate().filter(|(_, p)| uses(p));
        let in_hulls = l.hull_components.iter().enumerate().filter(|(_, p)| uses(p));
        in_items
            .map(|(i, _)| format!("items.{}", def.items[i].id))
            .chain(in_hulls.map(|(h, _)| format!("hulls.{}", def.hulls[h].id)))
            .any(|name| self.available(def, &name))
    }
}

/// One slice: what has come from Earth is unloaded, and what the jobs lack is bought.
pub(super) fn step(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef) {
    unload_imports(c);
    if c.supplied(def).is_none() {
        return;
    }
    for b in 0..c.bases.len() {
        for (goods, n) in c.lacking(def, b, AHEAD) {
            if c.own_source(def, l, b, &goods) {
                continue;
            }
            if l.is_resource(&goods) {
                buy_raw(c, def, l, b, &goods, n.ceil());
            } else if let Some(item) = def.item(&goods).filter(|&i| def.items[i].cost > 0.0) {
                buy_parts(c, def, l, b, item, n.ceil() as u32);
            }
        }
    }
}

/// Unloads what has come from Earth.
pub(super) fn unload_imports(c: &mut Campaign) {
    let now = c.hours;
    let (come, rest) = std::mem::take(&mut c.logistics.imports).into_iter().partition(|m: &Import| m.at <= now);
    c.logistics.imports = rest;
    let come: Vec<Import> = come;
    for m in come {
        let store = match m.to {
            Dest::Base(b) => c.logistics.base_goods.get_mut(b),
            Dest::Facility(f) => c.logistics.facilities.get_mut(f).map(|x| &mut x.store),
        };
        if let Some(store) = store {
            super::logistics::add(store, &m.goods, m.amount);
        }
    }
}

/// The player pays `cost` for `what`; `false`: there is not enough money.
pub(super) fn pay(c: &mut Campaign, cost: f64, what: String) -> bool {
    if c.money < cost {
        return false;
    }
    c.money -= cost;
    c.this_month.spent += cost;
    c.log(format!("For the workshops: {what}, {cost:.0}"));
    true
}

/// Buys up to `n` of `item` from the corporations' shelves, or from Earth when none makes it.
pub(super) fn buy_parts(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, b: usize, item: usize, n: u32) {
    let Some(mut plan) = c.buy_plan(def, b, item, n) else { return };
    if c.maker_of(l, item).is_some() {
        // What a maker has on its bench is waited for; the rest too, or it comes from Earth.
        let made = if l.trade.supply_from_earth { c.being_made(l, item) } else { u32::MAX };
        for o in plan.iter_mut().filter(|o| o.site.is_none()) {
            o.count = o.count.saturating_sub(made);
        }
    }
    // As many as there is money and room for: some of the jobs are better than none.
    if l.trade.supply_from_earth {
        let size = def.items[item].size;
        let mut room = c.room(def, b).filter(|_| size > 0.0).map_or(u32::MAX, |r| (r.max(0.0) / size) as u32);
        for o in &mut plan {
            o.count = o.count.min(room);
            if o.site.is_none() && o.each > 0.0 {
                o.count = o.count.min((c.money.max(0.0) / o.each) as u32);
            }
            room -= o.count;
        }
    }
    plan.retain(|o| o.count > 0);
    for o in plan {
        let from = match o.site.and_then(|f| c.owner_of(f)) {
            Some(k) => l.corporations[k].name.as_str(),
            None => "Earth",
        };
        if pay(c, o.each * o.count as f64, format!("{} x {} from {from}", o.count, def.items[item].name)) {
            c.buy_from_plan(def, b, item, &[o]);
        }
    }
}

/// Buys up to `n` units of a raw material from the nearest corporation's mine that has any, or
/// from Earth when nobody here digs it.
fn buy_raw(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, b: usize, goods: &str, n: f32) {
    let name = l.goods_name(goods);
    if let Some(f) = c.mine_with(l, b, goods, n.min(1.0)) {
        let Some(k) = c.owner_of(f) else { return };
        let n = n.min(amount(&c.logistics.facilities[f].store, goods));
        let cost = c.material_price(l, k, goods) * n as f64;
        if !pay(c, cost, format!("{n:.0} x {name} from {}", l.corporations[k].name)) {
            return;
        }
        super::logistics::add(&mut c.logistics.facilities[f].store, goods, -n);
        c.logistics.firms.list[k].money += cost;
        let from = c.logistics.facilities[f].system;
        let route = c.lane_route(def, from, c.bases[b].system);
        c.logistics.convoys.push(Convoy {
            cargo: vec![(goods.to_string(), n)],
            to: Dest::Base(b),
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
    } else if c.earth_open(def) && c.mine_with(l, b, goods, 0.0).is_none() && c.mine_shut(l, b, goods).is_none() {
        let cost = (l.trade.material(goods) * l.trade.earth_price * n) as f64;
        if pay(c, cost, format!("{n:.0} x {name} from Earth")) {
            let at = c.hours + l.trade.earth_time as f64;
            c.logistics.imports.push(Import { to: Dest::Base(b), goods: goods.to_string(), amount: n, at });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::Ruleset;

    fn default_rules() -> Ruleset {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        });
        content.unwrap().rules
    }

    /// The default campaign with a workshop, heat rays known, and `count` of them ordered.
    fn ordered(d: &StrategyDef, count: u32) -> (Campaign, usize) {
        let mut c = Campaign::new(d, 0, 4);
        c.money = 5.0e6;
        if c.work_rate(d, 0) <= 0.0 {
            c.bases[0].modules.push(crate::campaign::ModuleInst {
                module: d.module("workshop").unwrap(),
                ready_at: 0.0,
                wrecked: false,
                slot: None,
                upgrade: None,
            });
        }
        c.known[d.topic("heat_rays").unwrap()] = true;
        let ray = d.item("heat_ray").unwrap();
        c.manufacture(d, 0, Product::Item(ray), count).unwrap();
        (c, ray)
    }

    fn until(c: &mut Campaign, d: &StrategyDef, days: u32, done: impl Fn(&Campaign) -> bool) -> bool {
        (0..days * 24).any(|_| {
            c.advance(d, 1.0);
            done(c)
        })
    }

    #[test]
    fn a_workshops_parts_come_from_who_makes_them() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let (mut c, ray) = ordered(d, 1);
        let vulcan = d.logistics.as_ref().unwrap().corporations.iter().position(|k| k.id == "vulcan").unwrap();
        assert!(matches!(c.source_of(d, 0, "ray_emitter"), Some(Source::Stock(k, _)) if k == vulcan));
        let money = c.money;
        c.advance(d, 1.0);
        assert!(c.money < money, "paid for as they leave");
        assert!(matches!(c.source_of(d, 0, "ray_emitter"), Some(Source::Coming(Some(_)))));
        assert!(until(&mut c, d, 25, |c| c.stock_at(0, ray) > 0), "the heat ray was made: {:?}", c.bases[0].jobs);
    }

    #[test]
    fn what_nobody_has_is_made_next_and_a_long_order_is_filled() {
        let rules = default_rules();
        // (Without `supply_from_earth`, which would not wait for them.)
        let mut d = rules.strategy.clone().unwrap();
        d.logistics.as_mut().unwrap().trade.supply_from_earth = false;
        let d = &d;
        let (mut c, ray) = ordered(d, 6);
        let part = d.item("ray_emitter").unwrap();
        // The shelves are bare.
        for f in &mut c.logistics.facilities {
            if let Some(s) = &mut f.site {
                s.stock.clear();
            }
        }
        assert!(matches!(c.source_of(d, 0, "ray_emitter"), Some(Source::Made(_))));
        assert_eq!(c.parts_wanted(d, part), 12);
        let taken_up = |c: &Campaign| {
            c.logistics.facilities.iter().filter_map(|f| f.site.as_ref()?.making).any(|(i, _, _)| i == part)
        };
        assert!(until(&mut c, d, 12, taken_up), "a factory makes them before anything else");
        assert!(until(&mut c, d, 110, |c| c.stock_at(0, ray) >= 6), "{} made", c.stock_at(0, ray));
    }

    #[test]
    fn a_job_waits_for_parts_that_nobody_will_sell() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let l = d.logistics.as_ref().unwrap();
        let k = |id: &str| l.corporations.iter().position(|k| k.id == id).unwrap();
        let (mut c, ray) = ordered(d, 1);
        let stand = |c: &mut Campaign, id: &str, at: f32| {
            c.story.standing.iter_mut().find(|(f, _)| f == id).unwrap().1 = at;
        };
        stand(&mut c, "vulcan", -90.0);
        assert_eq!(c.source_of(d, 0, "ray_emitter"), Some(Source::Refused(k("vulcan"))));
        let money = c.money;
        step(&mut c, d, l);
        assert!(!c.deliveries.iter().any(|x| x.product == Product::Item(d.item("ray_emitter").unwrap())));
        // A mining company the same: not from Earth either, for as long as it digs here.
        let dug = l
            .trade
            .materials
            .iter()
            .map(|(g, _)| g.as_str())
            .find(|g| matches!(c.source_of(d, 0, g), Some(Source::Stock(..))));
        let dug = dug.expect("somebody digs something").to_string();
        stand(&mut c, "belt_mining", -90.0);
        assert_eq!(c.source_of(d, 0, &dug), Some(Source::Refused(k("belt_mining"))));
        let money_now = c.money;
        buy_raw(&mut c, d, l, 0, &dug, 5.0);
        assert!(c.money == money_now && c.money <= money);
        // Friends again, the job goes on.
        stand(&mut c, "vulcan", 0.0);
        stand(&mut c, "belt_mining", 0.0);
        assert!(until(&mut c, d, 40, |c| c.stock_at(0, ray) > 0));
    }

    #[test]
    fn an_own_center_without_materials_does_not_hold_a_job_up() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let l = d.logistics.as_ref().unwrap();
        let (mut c, ray) = ordered(d, 1);
        let ftype = l.facility_types.iter().position(|t| t.role == Role::Manufacturing).unwrap();
        let center = crate::campaign::logistics::Facility::new(ftype, c.bases[0].system, c.hours, None);
        c.logistics.facilities.push(center);
        assert!(!c.own_source(d, l, 0, "ray_emitter"), "no gold and no dilithium");
        assert!(until(&mut c, d, 25, |c| c.stock_at(0, ray) > 0), "bought instead");
        assert!(c.logistics.orders.iter().all(|o| o.goods != "ray_emitter"), "and not ordered twice");
        // (Others may have built one since.)
        let f = c.logistics.facilities.iter().rposition(|x| x.site.is_none()).unwrap();
        c.logistics.facilities[f].store = vec![("gold".into(), 10.0), ("dilithium".into(), 10.0)];
        c.logistics.facilities[f].ready_at = 0.0;
        assert!(c.own_source(d, l, 0, "ray_emitter"), "with them it makes its own");
    }

    #[test]
    fn nothing_is_bought_without_money_or_without_a_workshop() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let (mut c, _) = ordered(d, 1);
        c.money = 100.0;
        step(&mut c, d, d.logistics.as_ref().unwrap());
        assert!(c.money == 100.0 && c.deliveries.is_empty());
        let (mut c, _) = ordered(d, 1);
        c.bases[0].modules.retain(|m| m.module != d.module("workshop").unwrap());
        step(&mut c, d, d.logistics.as_ref().unwrap());
        assert!(c.deliveries.is_empty(), "nobody there to use them");
    }

    #[test]
    fn a_raw_material_nobody_digs_comes_from_earth_and_survives_a_save() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let (mut c, _) = ordered(d, 1);
        let l = d.logistics.as_ref().unwrap();
        buy_raw(&mut c, d, l, 0, "dilithium", 4.0);
        assert_eq!(c.logistics.imports.len(), 1);
        let back = crate::campaign::save::read(&crate::campaign::save::write(&c, d, "t", &[]), d, &[]).unwrap();
        assert_eq!(back.logistics.imports, c.logistics.imports);
        assert!(until(&mut c, d, 6, |c| amount(&c.logistics.base_goods[0], "dilithium") >= 4.0));
        // Iron is dug by a company: that comes by convoy.
        c.logistics.base_goods[0].clear();
        assert!(until(&mut c, d, 30, |c| c.mine_with(l, 0, "iron", 5.0).is_some()));
        buy_raw(&mut c, d, l, 0, "iron", 5.0);
        assert!(c.logistics.convoys.iter().any(|v| v.to == Dest::Base(0) && amount(&v.cargo, "iron") == 5.0));
    }

    #[test]
    fn a_workshop_does_not_stand_still_for_a_slow_maker() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let l = d.logistics.as_ref().unwrap();
        let (mut c, ray) = ordered(d, 6);
        let part = d.item("ray_emitter").unwrap();
        // The shelves are bare, and one factory has three on its bench.
        for f in &mut c.logistics.facilities {
            if let Some(s) = &mut f.site {
                s.stock.clear();
            }
        }
        let maker = c.maker_of(l, part).unwrap();
        let f = (0..c.logistics.facilities.len()).find(|&f| c.owner_of(f) == Some(maker)).unwrap();
        c.logistics.facilities[f].site.as_mut().unwrap().making = Some((part, 3, 50.0));
        // Heat rays take 60 hours each and Earth five days: parts for three of them, less the
        // three that are being made.
        assert_eq!(c.units_ahead(d, 0, Product::Item(ray)), 3);
        step(&mut c, d, l);
        let sent: Vec<_> = c.deliveries.iter().filter(|x| x.product == Product::Item(part)).collect();
        assert_eq!((sent.len(), sent[0].count, sent[0].from), (1, 3, None), "from Earth");
        // Hardly any money: as many as it pays for.
        c.deliveries.clear();
        c.money = 40_000.0;
        step(&mut c, d, l);
        assert_eq!(c.deliveries[0].count, 2);
    }

    #[test]
    fn raw_materials_are_bought_sold_and_sent_like_anything_else() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let l = d.logistics.as_ref().unwrap();
        let (mut c, _) = ordered(d, 1);
        c.bases[0].jobs.clear();
        let (iron, gold) = (d.item("iron").unwrap(), d.item("gold").unwrap());
        // The list and the companies agree on what they cost.
        for (g, price) in &l.trade.materials {
            assert_eq!(d.items[d.item(g).unwrap()].cost, *price, "{g}");
        }
        // Nobody digs gold yet: Earth has it. The iron comes from a mine's own store.
        c.buy(d, 0, Product::Item(gold), 3).unwrap();
        assert!(c.deliveries.iter().any(|x| x.product == Product::Item(gold) && x.from.is_none()));
        assert!(until(&mut c, d, 30, |c| c.mine_with(l, 0, "iron", 12.0).is_some()));
        let f = c.mine_with(l, 0, "iron", 12.0).unwrap();
        let before = amount(&c.logistics.facilities[f].store, "iron");
        c.buy(d, 0, Product::Item(iron), 5).unwrap();
        assert!((before - amount(&c.logistics.facilities[f].store, "iron") - 5.0).abs() < 1e-3);
        // What a convoy brought is sold as well as what is in the store, whole units only.
        c.bases[0].stock.clear();
        c.logistics.base_goods[0] = vec![("iron".into(), 7.6)];
        c.add_stock(0, iron, 2);
        assert_eq!(c.on_hand(d, 0, iron), 9);
        assert!(c.sell(d, 0, iron, 10).is_err());
        let (money, first) = (c.money, c.sale_price(d, iron));
        c.sell(d, 0, iron, 9).unwrap();
        assert!(c.money > money && c.on_hand(d, 0, iron) == 0);
        assert!((amount(&c.logistics.base_goods[0], "iron") - 0.6).abs() < 1e-3, "the rest stays");
        // Much of it lowers the price, and buying to sell never pays.
        c.logistics.base_goods[0] = vec![("iron".into(), 400.0)];
        c.sell(d, 0, iron, 400).unwrap();
        assert!(c.sale_price(d, iron) < first);
        for g in ["iron", "gold", "cosmium", "dilithium"] {
            let i = d.item(g).unwrap();
            assert!(c.sale_price(d, i) < c.purchase_cost(d, 0, Product::Item(i), 1), "{g}");
        }
    }
}
