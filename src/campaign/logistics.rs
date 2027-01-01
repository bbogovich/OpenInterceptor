//! # Logistics in play: facilities, orders and supply convoys (Stages 4.14–4.17)
//!
//! The runtime of [`crate::content::logistics`]. Everything here is demand-driven:
//!
//! 1. A main base's hull job needs components → it **orders** what its store lacks from the
//!    nearest manufacturing center.
//! 2. A manufacturing center fills orders from its store, or runs a **recipe** when it has
//!    the inputs, or **orders** the missing inputs from the nearest mining facility that
//!    has a deposit of them.
//! 3. A mining facility **extracts** its system's deposits every hour into its store, and
//!    fills orders from it.
//! 4. A filled order leaves as an automatic **convoy** of several vessels along the lanes
//!    (several convoys when it is more than one can carry, `cargo_capacity`).
//!    At launch a roll decides whether it will be ambushed, and where along its route;
//!    there, each vessel may be lost (auto-resolved), and the surviving share arrives.
//!    With `logistics.carriers` no convoy is free: ships are the player's own or hired, goods
//!    come from wherever they arrive first, and [`super::haulage`] and [`super::sources`] do
//!    what steps 1 and 4 say.
//! 5. A **survey ship** reveals a system's deposits and which facilities suit it; a roll
//!    at launch decides whether it is attacked. An attacked ship fights at the survey
//!    site (the campaign's `survey_mission`, flown or auto-resolved) before it reports.
//! 6. A **research station** works on station-only topics once their start materials
//!    have been delivered.
//!
//! A facility may be built where its type's `placement:` condition holds for the candidate
//! `system` (its role's default rule otherwise), and its store holds at most `storage`:
//! orders and recipe runs wait for room.
//!
//! The state lives in [`Logistics`] inside the campaign; [`step`] runs one slice of time.

use super::corporations::{Firms, Site};
use super::haulage::{Carrier, Means, SupplyShip};
use super::science::Errand;
use super::threats::Prey;
use super::{distance, travel, Campaign, Event, Message, NoticeKind};
use crate::content::logistics::{FacilityType, LogisticsDef, Role};
use crate::content::strategy::StrategyDef;

/// Where goods go: a base or a facility (indices).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dest {
    Base(usize),
    Facility(usize),
}

/// A recipe running on one of a manufacturing center's lines.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Index into `logistics.recipes`.
    pub recipe: usize,
    pub hours_left: f32,
}

/// A built (or building) facility.
#[derive(Debug, Clone, PartialEq)]
pub struct Facility {
    /// Index into `logistics.facility_types`.
    pub ftype: usize,
    pub system: usize,
    pub ready_at: f64,
    /// Goods in store: `(resource or component, amount)`.
    pub store: Vec<(String, f32)>,
    pub lines: Vec<Line>,
    /// Research: the station-only topic, and whether its start materials have been used.
    pub project: Option<(usize, bool)>,
    /// Strikes against it (`construction_attacks(system)`).
    pub attacks: u32,
    /// What is left of it, 0 to 1 (`logistics.response`), and the contact that attacks it.
    pub condition: f32,
    pub raider: Option<u32>,
    /// Whose it is, when it is a corporation's and not the player's.
    pub site: Option<Site>,
}

impl Facility {
    /// A facility with nothing in it yet, ready at the hour `ready_at`.
    pub fn new(ftype: usize, system: usize, ready_at: f64, site: Option<Site>) -> Facility {
        Facility {
            ftype,
            system,
            ready_at,
            store: Vec::new(),
            lines: Vec::new(),
            project: None,
            attacks: 0,
            condition: 1.0,
            raider: None,
            site,
        }
    }
}

/// An order: `amount` of `goods` wanted at `to`, to be filled by `source`: a facility, or with
/// `logistics.carriers` a base's store too. The fields after that are only used with carriers.
#[derive(Debug, Clone, PartialEq)]
pub struct Order {
    pub goods: String,
    pub amount: f32,
    pub to: Dest,
    pub source: Dest,
    /// The hour it was given.
    pub since: f64,
    /// By the player's own hand, not by a job or a facility that lacks something.
    pub by_hand: bool,
    /// The goods have been taken out of the store and wait for a ship.
    pub packed: bool,
    /// Which item they are, if they are nothing the supply chain knows (a gun, a prisoner).
    pub item: Option<usize>,
    /// The own ship that is on its way to fetch them ([`SupplyShip::id`]).
    pub ship: Option<u32>,
    /// The kind of ship the player chose. `None`: whichever is there first.
    pub by: Option<Means>,
}

impl Order {
    /// An order as a job or a facility gives it.
    pub fn new(goods: &str, amount: f32, to: Dest, source: Dest) -> Order {
        Order {
            goods: goods.to_string(),
            amount,
            to,
            source,
            since: 0.0,
            by_hand: false,
            packed: false,
            item: None,
            ship: None,
            by: None,
        }
    }
}

/// A supply convoy on its way.
#[derive(Debug, Clone, PartialEq)]
pub struct Convoy {
    pub cargo: Vec<(String, f32)>,
    pub to: Dest,
    pub pos: [f32; 2],
    pub route: Vec<[f32; 2]>,
    pub vessels: u32,
    /// Distance still to travel before the ambush (None: not ambushed).
    pub ambush_in: Option<f32>,
    /// Ambushed and waiting for the player's choice (fly the escort, or not).
    pub held: bool,
    /// It left with a hired escort (`logistics.escort_fee`).
    pub escorted: bool,
    /// As a [`Facility`]'s.
    pub condition: f32,
    pub raider: Option<u32>,
    /// The corporation whose goods these are; `None`: the player's.
    pub owner: Option<usize>,
    /// What a ship of the science stations is about ([`super::science`]).
    pub errand: Option<Errand>,
    /// The player's own ship or a hired one (`logistics.carriers`); `None`: nobody asks. An own
    /// ship that flies without cargo, to fetch some or to go home, is a convoy too.
    pub carrier: Option<Carrier>,
    /// It lies at its destination and cannot unload: the hour it tries again.
    pub waits: Option<f64>,
}

/// A survey ship on its way.
#[derive(Debug, Clone, PartialEq)]
pub struct Survey {
    pub system: usize,
    pub pos: [f32; 2],
    /// The stars it still passes on the way (a lane map).
    pub route: Vec<[f32; 2]>,
    /// Where it set out from (`logistics.survey_item`).
    pub home: [f32; 2],
    /// Its work is done: it is on its way back.
    pub returning: bool,
    /// Rolled at launch: it will be attacked.
    pub attacked: bool,
    /// How far it still flies until then (`attacks_per_day`); `None`: at the survey site.
    pub ambush_in: Option<f32>,
    /// Attacked and waiting at the site for the player's choice (fly or auto-resolve).
    pub held: bool,
    /// As a [`Facility`]'s.
    pub condition: f32,
    pub raider: Option<u32>,
}

impl Survey {
    /// The points it still flies through, its goal `target` last.
    fn route_to(&self, target: [f32; 2]) -> Vec<[f32; 2]> {
        self.route.iter().copied().chain([target]).collect()
    }
}

/// Running totals of the supply chain (R-TST-011's logistics soak reads them; they are
/// saved with the campaign so a long game's totals survive a reload).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LogisticsStats {
    /// Convoys that left.
    pub convoys: u32,
    /// Goods loaded into convoys, and goods delivered (any unit, summed).
    pub shipped: f32,
    pub delivered: f32,
    /// Convoys ambushed, and vessels lost in ambushes.
    pub ambushes: u32,
    pub vessels_lost: u32,
    /// Survey ships sent, attacked and lost.
    pub surveys: u32,
    pub surveys_attacked: u32,
    pub surveys_lost: u32,
    /// With `logistics.carriers`: trips with cargo by own and by hired ships, the fuel burnt and
    /// the money paid for hiring.
    pub trips_own: u32,
    pub trips_hired: u32,
    pub fuel: f32,
    pub hire: f64,
    /// Units the workshops have finished (saved only with carriers).
    pub finished: u32,
}

/// The logistics state of a campaign.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Logistics {
    pub facilities: Vec<Facility>,
    pub orders: Vec<Order>,
    pub convoys: Vec<Convoy>,
    pub surveys: Vec<Survey>,
    /// Per system: surveyed?
    pub surveyed: Vec<bool>,
    /// Per system and deposit: what is left (None = unlimited).
    pub reserves: Vec<Vec<Option<f32>>>,
    /// Per base: components (and anything else) in its store.
    pub base_goods: Vec<Vec<(String, f32)>>,
    pub stats: LogisticsStats,
    /// The standing order: convoys that leave hire an escort while there is money for it.
    pub hire_escorts: bool,
    /// The other one: automatic orders wait for a supply ship of the player's own and hire none.
    pub own_ships_only: bool,
    /// The player's supply ships (`logistics.carriers`).
    pub ships: Vec<SupplyShip>,
    pub next_ship: u32,
    /// Automatic orders that the player has cancelled.
    pub barred: Vec<super::haulage::Barred>,
    /// The corporations' money and what is in demand.
    pub firms: Firms,
    /// Raw materials for the workshops, on their way from Earth.
    pub imports: Vec<super::supplies::Import>,
    /// What the corporations sold to Earth, on its way to the gate.
    pub exports: Vec<super::supplies::Export>,
    /// The science stations' affairs.
    pub science: super::science::Science,
}

impl Logistics {
    /// The starting state for a campaign's map.
    pub fn new(l: &LogisticsDef, systems: usize) -> Logistics {
        Logistics {
            surveyed: vec![false; systems],
            reserves: (0..systems)
                .map(|s| l.systems.get(s).map_or(Vec::new(), |g| g.deposits.iter().map(|d| d.reserve).collect()))
                .collect(),
            ..Default::default()
        }
    }
}

/// Amount of `goods` in a store.
pub fn amount(store: &[(String, f32)], goods: &str) -> f32 {
    store.iter().filter(|(g, _)| g == goods).map(|(_, a)| a).sum()
}

pub(super) fn add(store: &mut Vec<(String, f32)>, goods: &str, n: f32) {
    match store.iter_mut().find(|(g, _)| g == goods) {
        Some((_, a)) => *a += n,
        None => store.push((goods.to_string(), n)),
    }
    store.retain(|(_, a)| *a > 1e-4);
}

pub(super) fn total(store: &[(String, f32)]) -> f32 {
    store.iter().map(|(_, a)| a).sum()
}

impl Campaign {
    /// How much of a resource or component base `b` can build with: what the supply chain
    /// brought, and any item of the same id in its store (salvaged cosmium is cosmium).
    pub fn goods_at(&self, def: &StrategyDef, b: usize, goods: &str) -> f32 {
        let brought = self.logistics.base_goods.get(b).map_or(0.0, |s| amount(s, goods));
        brought + def.item(goods).map_or(0, |i| self.stock_at(b, i)) as f32
    }

    /// How many whole units of `item` the player can sell or send from base `b`: what is in its
    /// store, and, for a resource or a component, what the supply chain brought.
    pub fn on_hand(&self, def: &StrategyDef, b: usize, item: usize) -> u32 {
        let goods = def.logistics.as_ref().is_some_and(|l| l.is_goods(&def.items[item].id));
        // (A hair over: 5 units that came as 3.3 and 1.7 are 5.)
        if goods {
            (self.goods_at(def, b, &def.items[item].id) + 1e-3).floor() as u32
        } else {
            self.stock_at(b, item)
        }
    }

    /// Takes `n` of `item` out of what is [on hand](Self::on_hand); `false`: not that many.
    pub(super) fn take_on_hand(&mut self, def: &StrategyDef, b: usize, item: usize, n: u32) -> bool {
        // (The store first: it is what takes up room.)
        let stored = self.stock_at(b, item).min(n);
        if self.on_hand(def, b, item) < n {
            return false;
        }
        if stored > 0 {
            self.take_stock(b, item, stored);
        }
        if n > stored {
            let goods = &def.items[item].id;
            let left = amount(&self.logistics.base_goods[b], goods);
            add(&mut self.logistics.base_goods[b], goods, -((n - stored) as f32).min(left));
        }
        true
    }

    /// Uses up `n` of `goods` at base `b`: first what the supply chain brought, then whole
    /// items from the store, whose unused part joins the goods.
    pub(super) fn use_goods(&mut self, def: &StrategyDef, b: usize, goods: &str, n: f32) {
        let brought = amount(&self.logistics.base_goods[b], goods);
        let short = (n - brought).max(0.0);
        let whole = short.ceil();
        if let (true, Some(i)) = (whole > 0.0, def.item(goods)) {
            self.take_stock(b, i, whole as u32);
        }
        add(&mut self.logistics.base_goods[b], goods, whole - n);
    }

    pub fn dest_system(&self, d: Dest) -> usize {
        match d {
            Dest::Base(b) => self.bases[b].system,
            Dest::Facility(f) => self.logistics.facilities[f].system,
        }
    }

    /// The nearest ready facility of a role that can supply `goods` (a mining facility
    /// needs a deposit of it in its system), by distance from `system`.
    pub(super) fn supplier(&self, l: &LogisticsDef, role: Role, goods: &str, system: usize) -> Option<usize> {
        let at = self.systems[system].pos;
        (0..self.logistics.facilities.len())
            .filter(|&f| {
                let fac = &self.logistics.facilities[f];
                l.facility_types[fac.ftype].role == role
                    && fac.site.is_none()
                    && self.facility_works(l, f)
                    && (role != Role::Mining || self.digs(l, f, goods))
            })
            .min_by(|a, b| {
                let da = distance(self.systems[self.logistics.facilities[*a].system].pos, at);
                let db = distance(self.systems[self.logistics.facilities[*b].system].pos, at);
                da.total_cmp(&db)
            })
    }

    /// What facility `f` is called, with its owner's name when it is not the player's.
    pub fn facility_title(&self, l: &LogisticsDef, f: usize) -> String {
        let x = &self.logistics.facilities[f];
        let name = &l.facility_types[x.ftype].name;
        match &x.site {
            Some(s) => format!("{} {}", l.corporations[s.owner].name, name.to_lowercase()),
            None => name.clone(),
        }
    }

    /// Whether mine `f` has `goods` to give: in its store, or still in the ground.
    pub(super) fn digs(&self, l: &LogisticsDef, f: usize, goods: &str) -> bool {
        let fac = &self.logistics.facilities[f];
        let left = &self.logistics.reserves[fac.system];
        // (A crumb is not something to give.)
        amount(&fac.store, goods) > CRUMB
            || (l.systems[fac.system].deposits.iter().zip(left))
                .any(|(d, r)| d.resource == goods && r.is_none_or(|r| r > 0.0))
    }

    /// Whether mine `f` will never have more of `goods` than it has now: nothing is left in the
    /// ground, or its share of the store is full.
    pub(super) fn dug_out(&self, l: &LogisticsDef, f: usize, goods: &str) -> bool {
        let fac = &self.logistics.facilities[f];
        let ft = &l.facility_types[fac.ftype];
        if ft.role != Role::Mining {
            return false;
        }
        let deposits = &l.systems[fac.system].deposits;
        let left = &self.logistics.reserves[fac.system];
        let more = deposits.iter().zip(left).any(|(d, r)| d.resource == goods && r.is_none_or(|r| r > 0.0));
        !more || amount(&fac.store, goods) + 1e-4 >= share(ft, deposits.len())
    }

    /// Room left in facility `f`'s store (R-STR-014): its `storage` less what it holds,
    /// what is ordered for it or on its way, and what its running recipes will add.
    pub fn facility_room(&self, l: &LogisticsDef, f: usize) -> f32 {
        let fac = &self.logistics.facilities[f];
        let to = Dest::Facility(f);
        let ordered: f32 = self.logistics.orders.iter().filter(|o| o.to == to).map(|o| o.amount).sum();
        let shipping: f32 = self.logistics.convoys.iter().filter(|v| v.to == to).map(|v| total(&v.cargo)).sum();
        let making: f32 = fac.lines.iter().map(|x| l.recipes[x.recipe].output).sum();
        // (What is packed can still be unpacked: its place is kept.)
        let packed: f32 = self.logistics.orders.iter().filter(|o| o.packed && o.source == to).map(|o| o.amount).sum();
        l.facility_types[fac.ftype].storage - total(&fac.store) - ordered - shipping - making - packed
    }

    /// Makes sure `amount` of `goods` is ordered for `to` (adding to an open order). A
    /// facility orders no more than its store has room for.
    fn want(&mut self, l: &LogisticsDef, goods: &str, amount: f32, to: Dest) {
        let ordered: f32 =
            self.logistics.orders.iter().filter(|o| o.to == to && o.goods == goods).map(|o| o.amount).sum();
        let mut short = amount - ordered;
        if let Dest::Facility(f) = to {
            short = short.min(self.facility_room(l, f));
        }
        if short <= 1e-4 {
            return;
        }
        let role = if l.is_resource(goods) { Role::Mining } else { Role::Manufacturing };
        if let Some(source) = self.supplier(l, role, goods, self.dest_system(to)) {
            if let Dest::Base(_) = to {
                // An order leaves when all of it is in the supplier's store, which other goods
                // share: a big one goes out in parts, or it might never be filled. The next
                // slice of time orders the rest.
                let store = l.facility_types[self.logistics.facilities[source].ftype].storage;
                short = short.min((store * ORDER_PART).max(1.0));
            }
            self.logistics.orders.push(Order::new(goods, short, to, Dest::Facility(source)));
        }
    }

    /// Whether a facility type may be built in a system: at most one of a type per
    /// system, and the type's `placement:` condition must hold with `system` the
    /// candidate (by default its role's rule, [`Role::default_placement`]).
    pub fn facility_allowed(&self, def: &StrategyDef, ftype: usize, system: usize) -> Result<(), String> {
        let l = def.logistics.as_ref().ok_or("this campaign has no logistics")?;
        let lg = &self.logistics;
        if lg.facilities.iter().any(|f| f.system == system && f.ftype == ftype && f.site.is_none()) {
            return Err("there is already one in this system".into());
        }
        let ft = &l.facility_types[ftype];
        if !ft.buildable {
            return Err("not ours to build".into());
        }
        if !self.placement_ok(def, ft.placement.as_ref(), system) {
            let name = &self.systems[system].name;
            // The condition is the modder's; name the missing survey only when surveying
            // would change the answer (asked of a copy: refusals are rare, so cloning is fine).
            let survey_helps = lg.surveyed.get(system) == Some(&false) && {
                let mut after = self.clone();
                after.logistics.surveyed[system] = true;
                after.placement_ok(def, ft.placement.as_ref(), system)
            };
            let hint = if survey_helps { " (not surveyed yet)" } else { "" };
            return Err(format!("{name} does not suit a {}{hint}", ft.name));
        }
        self.on_the_chart(def, system)
    }

    /// Orders a facility built.
    pub fn build_facility(&mut self, def: &StrategyDef, ftype: usize, system: usize) -> Result<(), String> {
        self.facility_allowed(def, ftype, system)?;
        let ft = &def.logistics.as_ref().expect("checked above").facility_types[ftype];
        if self.money < ft.cost as f64 {
            return Err(format!("{} costs {:.0}", ft.name, ft.cost));
        }
        self.money -= ft.cost as f64;
        let ready_at = self.hours + ft.time as f64;
        self.logistics.facilities.push(Facility::new(ftype, system, ready_at, None));
        Ok(())
    }

    /// Sends a survey ship from a base to a system inside that base's sensor range.
    pub fn survey(&mut self, def: &StrategyDef, base: usize, system: usize) -> Result<(), String> {
        let l = def.logistics.as_ref().ok_or("this campaign has no logistics")?;
        let from = self.systems[self.bases[base].system].pos;
        if distance(from, self.systems[system].pos) > self.sensor_range(def, base) {
            return Err(format!("{} is outside {}'s radar range", self.systems[system].name, self.bases[base].name));
        }
        if self.logistics.surveyed[system] {
            return Err("already surveyed".into());
        }
        if self.logistics.surveys.iter().any(|v| v.system == system && !v.returning) {
            return Err("a survey ship is on its way there".into());
        }
        self.can_travel(def, self.bases[base].system, system)?;
        // One of the player's own ships goes, and comes back.
        if let Some(i) = l.survey_item.as_ref().and_then(|x| def.item(x)) {
            if self.stock_at(base, i) == 0 {
                let what = def.items[i].name.to_lowercase();
                return Err(format!("no {what} at {}: wait for yours, or buy another", self.bases[base].name));
            }
            self.take_stock(base, i, 1);
        }
        // (The dice are thrown in quiet times too, so that all that follows stays the same.)
        let to = self.systems[system].pos;
        let route = self.survey_way(def, from, to);
        let way = super::lanes::length(from, route.iter().copied().chain([to]));
        let chance = l.attack_chance(l.survey_attack_chance, way / l.survey_speed);
        let later = l.attacks_on_the_way();
        let attacked = self.roll() < chance && (later || !self.calm(def));
        if attacked && !later {
            self.alarmed();
        }
        // Raiders that come over the map can catch it anywhere; else it is fought for at the site.
        let ambush_in = (attacked && later).then(|| self.roll() * way);
        self.logistics.surveys.push(Survey {
            system,
            pos: from,
            route,
            home: from,
            returning: false,
            attacked,
            ambush_in,
            held: false,
            condition: 1.0,
            raider: None,
        });
        self.logistics.stats.surveys += 1;
        Ok(())
    }

    /// The construction stage of facility `f` (an index into `logistics.stages`), or
    /// `None` once it is built (or when the campaign defines no stages).
    pub fn construction_stage(&self, l: &LogisticsDef, f: usize) -> Option<usize> {
        let fac = self.logistics.facilities.get(f)?;
        if fac.ready_at <= self.hours {
            return None;
        }
        let time = (l.facility_types[fac.ftype].time as f64).max(1e-6);
        let progress = (1.0 - (fac.ready_at - self.hours) / time).clamp(0.0, 1.0) as f32;
        l.stage_at(progress)
    }

    /// What stands in for struck facility `f` in its defence battle: its type's `hub`
    /// class and its construction stage (R-STR-022). `None` when there is no such
    /// facility; the class is `None` when its type names no hub (the mission's own
    /// object is then shown, in the right stage).
    pub fn strike_stand_in(&self, def: &StrategyDef, f: usize) -> Option<crate::content::mission::StandIn> {
        let l = def.logistics.as_ref()?;
        let fac = self.logistics.facilities.get(f)?;
        Some(crate::content::mission::StandIn {
            class: l.facility_types[fac.ftype].hub.clone(),
            // (Finished: its whole look, `""`, not the site the mission was written with.)
            state: self.construction_stage(l, f).map(|s| l.stages[s].0.clone()).or_else(|| Some(String::new())),
            count: None,
            hull: None,
            ..Default::default()
        })
    }

    /// What stands in for an attacked survey ship in its battle: one of `survey_class`.
    pub fn survey_stand_in(&self, def: &StrategyDef) -> crate::content::mission::StandIn {
        crate::content::mission::StandIn {
            class: def.logistics.as_ref().and_then(|l| l.survey_class.clone()),
            state: None,
            count: Some(1),
            hull: None,
            ..Default::default()
        }
    }

    /// Settles an attacked survey ship waiting at its site: `Some(true)` the player flew
    /// its battle and won (it reports), `Some(false)` flew and lost (it is lost), `None`
    /// not flown (lost with chance `survey_loss`).
    pub fn survey_result(&mut self, def: &StrategyDef, s: usize, won: Option<bool>) {
        let Some(l) = def.logistics.as_ref() else { return };
        if s >= self.logistics.surveys.len() {
            return;
        }
        let lost = match won {
            Some(w) => !w,
            None => self.roll() < l.survey_loss,
        };
        let sv = self.logistics.surveys.remove(s);
        let text = self.survey_report(def, &sv, lost);
        self.messages.push(Message { hour: self.hours, text: text.clone(), kind: Default::default() });
        self.notices.push(text);
    }

    /// Ends survey `sv` at its site: lost, or the system is surveyed and the report
    /// written (deposits with their reserves, features, research sites, and which
    /// facility types its placement rules now allow there — R-STR-021).
    fn survey_report(&mut self, def: &StrategyDef, sv: &Survey, lost: bool) -> String {
        let Some(l) = def.logistics.as_ref() else { return String::new() };
        let name = self.systems[sv.system].name.clone();
        if lost {
            self.logistics.stats.surveys_lost += 1;
            return format!("Survey ship attacked and lost at {name}");
        }
        self.logistics.surveyed[sv.system] = true;
        let lanes = match self.survey_lanes(def, sv.system) {
            0 => String::new(),
            1 => "; one new hyperspace lane charted".into(),
            n => format!("; {n} new hyperspace lanes charted"),
        };
        // Its work done, it flies home; a campaign without `survey_item` thinks no more of it.
        if l.survey_item.is_some() {
            let at = self.systems[sv.system].pos;
            let route = self.survey_way(def, at, self.survey_home(sv));
            let back = Survey {
                pos: at,
                route,
                returning: true,
                attacked: false,
                ambush_in: None,
                held: false,
                raider: None,
                ..sv.clone()
            };
            self.logistics.surveys.push(back);
        }
        let deposits: Vec<String> = l.systems[sv.system]
            .deposits
            .iter()
            .map(|d| {
                let reserve = d.reserve.map_or("unlimited".to_string(), |r| format!("{r:.0} in reserve"));
                format!("{} {:.0}/day ({reserve})", l.goods_name(&d.resource), d.rate)
            })
            .collect();
        let features = &l.systems[sv.system].features;
        let sites: Vec<&str> =
            l.sites.iter().filter(|(x, _)| l.site_ok(x, sv.system)).map(|(x, _)| x.as_str()).collect();
        // Suitability: each type's own placement rule, asked now that the survey is in.
        let suits: Vec<&str> = l
            .facility_types
            .iter()
            .filter(|ft| self.placement_ok(def, ft.placement.as_ref(), sv.system))
            .map(|ft| ft.name.as_str())
            .collect();
        let attacked = if sv.attacked { " (after fighting off an attack)" } else { "" };
        let list = |v: &[&str]| if v.is_empty() { "none".to_string() } else { v.join(", ") };
        format!(
            "Survey of {name}{attacked}: {}; features: {}; research site: {}; suits: {}{lanes}",
            if deposits.is_empty() { "no deposits".into() } else { deposits.join(", ") },
            list(&features.iter().map(String::as_str).collect::<Vec<_>>()),
            list(&sites),
            list(&suits)
        )
    }

    /// The stars between the points `from` and `to` on a survey ship's way: none where ships fly
    /// straight, and neither end counted.
    fn survey_way(&self, def: &StrategyDef, from: [f32; 2], to: [f32; 2]) -> Vec<[f32; 2]> {
        if def.map.travel != crate::content::strategy::Travel::Lanes {
            return Vec::new();
        }
        let mut way = self.own_route(def, self.nearest_system(from), self.nearest_system(to));
        way.pop();
        way
    }

    /// The base a survey ship returns to: the one it left, or the nearest to it if that is gone.
    fn survey_dock(&self, sv: &Survey) -> Option<usize> {
        let far = |b: &usize| distance(self.base_pos(*b), sv.home);
        (0..self.bases.len()).filter(|&b| self.bases[b].ship.is_none()).min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// Where a returning survey ship is bound.
    pub fn survey_home(&self, sv: &Survey) -> [f32; 2] {
        self.survey_dock(sv).map_or(sv.home, |b| self.base_pos(b))
    }

    /// A survey ship is back: into the store with it, for the next survey.
    fn dock_survey(&mut self, def: &StrategyDef, l: &LogisticsDef, sv: &Survey) {
        let item = l.survey_item.as_ref().and_then(|x| def.item(x));
        if let (Some(b), Some(i)) = (self.survey_dock(sv), item) {
            self.add_stock(b, i, 1);
            self.log(format!("{} is back at {}", def.items[i].name, self.bases[b].name));
        }
    }

    /// How many survey ships stand ready at `base`; `None` where they are not counted.
    pub fn survey_ships(&self, def: &StrategyDef, base: usize) -> Option<u32> {
        let i = def.item(def.logistics.as_ref()?.survey_item.as_ref()?)?;
        Some(self.stock_at(base, i))
    }

    /// Starts a research station on a station-only topic (its start materials are
    /// ordered; the work begins when they arrive).
    pub fn start_station_research(&mut self, def: &StrategyDef, facility: usize, topic: usize) -> Result<(), String> {
        let l = def.logistics.as_ref().ok_or("this campaign has no logistics")?;
        let fac = &self.logistics.facilities[facility];
        let ft = &l.facility_types[fac.ftype];
        let st = l.station_topics.get(topic).cloned().flatten().ok_or("not a station topic")?;
        if st.lab != ft.id {
            return Err(format!("only a {} can research this", st.lab));
        }
        if let Some(site) = &st.site {
            if !l.site_ok(site, fac.system) {
                return Err(format!("this station is not on a {site} site"));
            }
        }
        if self.known[topic] || !self.holds(def, def.research[topic].requires.as_ref()) {
            return Err("not available".into());
        }
        let others = self.logistics.facilities.iter().enumerate().filter(|(f, _)| *f != facility);
        if others.filter_map(|(_, x)| x.project).any(|(t, _)| t == topic) {
            return Err("another station is working on this".into());
        }
        self.logistics.facilities[facility].project = Some((topic, false));
        Ok(())
    }
}

/// One slice of logistics time (called from [`Campaign::advance`]). The parts run in this
/// order, which fixes the order of the random rolls.
pub fn step(c: &mut Campaign, def: &StrategyDef, dt: f64, events: &mut Vec<Event>) {
    let Some(l) = def.logistics.as_ref() else { return };
    let now = c.hours;
    let dtf = dt as f32;
    c.logistics.base_goods.resize(c.bases.len(), Vec::new());
    announce_finished(c, l, now, dt, events);
    roll_strikes(c, def, l, now, dtf, events);
    if l.carriers.is_some() {
        super::supplies::unload_imports(c);
        super::sources::order_parts(c, def, l);
    } else {
        order_components(c, def, l);
        super::supplies::step(c, def, l);
    }
    work_facilities(c, def, l, dtf, events);
    super::corporations::step(c, def, l, dt, events);
    super::science::step(c, def, events);
    match &l.carriers {
        Some(k) => super::haulage::dispatch(c, def, l, k, events),
        None => dispatch_convoys(c, def, l),
    }
    move_convoys(c, def, l, dtf, events);
    start_jobs_with_parts(c, def);
    move_surveys(c, def, l, dtf, events);
    c.step_threats(def, dtf, events);
}

/// Announces the facilities whose building ended in this slice.
fn announce_finished(c: &mut Campaign, l: &LogisticsDef, now: f64, dt: f64, events: &mut Vec<Event>) {
    // Facilities finished.
    for f in 0..c.logistics.facilities.len() {
        let fac = &c.logistics.facilities[f];
        if fac.ready_at > now - dt && fac.ready_at <= now {
            let at = &c.systems[fac.system].name;
            let t = format!("{} at {at} is complete", c.facility_title(l, f));
            c.messages.push(Message { hour: now, text: t.clone(), kind: Default::default() });
            events.push(Event::Notice(t, NoticeKind::ModuleBuilt));
        }
    }
}

/// Rolls for enemy strikes on the facilities under construction.
fn roll_strikes(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, now: f64, dtf: f32, events: &mut Vec<Event>) {
    // Strikes on construction sites (R-STR-023): from `from` progress, at most `max`
    // per location, `chance` a day.
    if let Some(s) = l.strikes.as_ref().filter(|_| !c.calm(def)) {
        for f in 0..c.logistics.facilities.len() {
            let fac = &c.logistics.facilities[f];
            let time = l.facility_types[fac.ftype].time as f64;
            let progress = 1.0 - (fac.ready_at - now) / time.max(1e-6);
            let here: u32 = c.logistics.facilities.iter().filter(|x| x.system == fac.system).map(|x| x.attacks).sum();
            // (With `response`, one at a time each, and finished ones too: `built`.)
            // (A corporation's are left alone at first and while they are built, and for good once
            // it has changed sides.)
            let spared = fac.site.as_ref().is_some_and(|s| {
                l.science.as_ref().is_some_and(|x| x.corporation == s.owner)
                    || now < l.trade.peace as f64
                    || fac.ready_at > now
                    || c.logistics.firms.list[s.owner].defected
            });
            if fac.raider.is_some() || spared {
                continue;
            }
            let building = fac.ready_at > now;
            let due = building && progress >= s.from as f64 && here < s.max && c.roll() < s.chance * dtf / 24.0
                || !building && s.built > 0.0 && c.roll() < s.built * dtf / 24.0;
            if due {
                c.alarmed();
                c.logistics.facilities[f].attacks += 1;
                if let Some(r) = &l.response {
                    let at = c.systems[c.logistics.facilities[f].system].pos;
                    c.send_raiders(def, Prey::Facility(f), at, r.warning, events);
                    break;
                }
                events.push(Event::Strike { facility: f });
                break; // one at a time
            }
        }
    }
}

/// The largest part of its supplier's storage that one order of a base asks for.
pub(super) const ORDER_PART: f32 = 1.0 / 8.0;

/// Less than this of anything is not worth a convoy.
pub(super) const CRUMB: f32 = 0.01;

/// How much of a mine's store each of its `deposits` may fill. With one store for all, the
/// deposit nobody orders from would fill it, and leave no room to dig what is wanted.
pub(super) fn share(ft: &FacilityType, deposits: usize) -> f32 {
    ft.storage / deposits.max(1) as f32
}

/// Bases order the parts their jobs lack: first for each job's next unit, then for all the
/// units after it, so that a long job does not wait for a convoy per unit.
fn order_components(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef) {
    // 1. Demand at bases: jobs waiting for their parts.
    for b in 0..c.bases.len() {
        // (A started unit has its parts already.)
        let next = c.bases[b].jobs.iter().map(|j| (j.product, if j.started { 0 } else { 1 }));
        let later = c.bases[b].jobs.iter().map(|j| (j.product, j.count.saturating_sub(1)));
        let units: Vec<(super::Product, u32)> = next.chain(later).filter(|(_, n)| *n > 0).collect();
        // What the jobs so far need of each of the goods, all together.
        let mut needs: Vec<(String, f32)> = Vec::new();
        for (product, count) in units {
            for (goods, n) in super::parts_of(def, product) {
                // (Else the corporations send it: `supplies`.)
                if c.supplied(def).is_some() && !c.own_source(def, l, b, goods) {
                    continue;
                }
                add(&mut needs, goods, n * count as f32);
                let have = c.goods_at(def, b, goods) + inbound(c, Dest::Base(b), goods);
                c.want(l, goods, amount(&needs, goods) - have, Dest::Base(b));
            }
        }
    }
}

/// Gives each finished facility its slice of work, by its role.
fn work_facilities(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, dtf: f32, events: &mut Vec<Event>) {
    // 2. Facilities at work.
    for f in 0..c.logistics.facilities.len() {
        if !c.facility_works(l, f) {
            continue;
        }
        let ft = &l.facility_types[c.logistics.facilities[f].ftype];
        match ft.role {
            Role::Mining => mine(c, l, f, ft, dtf),
            // (A corporation's factory works for itself: `corporations`.)
            // (And the science stations work for science.)
            Role::Manufacturing | Role::Research if c.owner_of(f).is_some() => {}
            Role::Manufacturing => manufacture(c, def, l, f, ft, dtf),
            Role::Research => station_work(c, def, l, f, ft, dtf, events),
        }
    }
}

/// A mining facility digs its system's deposits into its store.
fn mine(c: &mut Campaign, l: &LogisticsDef, f: usize, ft: &FacilityType, dtf: f32) {
    let sys = c.logistics.facilities[f].system;
    for (k, d) in l.systems[sys].deposits.iter().enumerate() {
        let full = share(ft, l.systems[sys].deposits.len());
        // (What is packed for a ship may come back: it still counts.)
        let here = |o: &&Order| o.packed && o.source == Dest::Facility(f) && o.goods == d.resource;
        let packed: f32 = c.logistics.orders.iter().filter(here).map(|o| o.amount).sum();
        let room = (full - amount(&c.logistics.facilities[f].store, &d.resource) - packed).max(0.0);
        let left = c.logistics.reserves[sys][k].unwrap_or(f32::MAX);
        let got = (d.rate / 24.0 * dtf).min(room).min(left);
        if got > 0.0 {
            add(&mut c.logistics.facilities[f].store, &d.resource, got);
            if let Some(r) = &mut c.logistics.reserves[sys][k] {
                *r -= got;
            }
        }
    }
}

/// A manufacturing center runs its lines, then makes (or orders inputs for) what its
/// orders are short of.
fn manufacture(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, f: usize, ft: &FacilityType, dtf: f32) {
    // Running lines.
    let mut done = Vec::new();
    for line in &mut c.logistics.facilities[f].lines {
        line.hours_left -= dtf;
        if line.hours_left <= 0.0 {
            done.push(line.recipe);
        }
    }
    c.logistics.facilities[f].lines.retain(|line| line.hours_left > 0.0);
    for r in done {
        let rc = &l.recipes[r];
        add(&mut c.logistics.facilities[f].store, &rc.component, rc.output);
    }
    // For each order it must fill: make what is short.
    let mine = |o: &&Order| o.source == Dest::Facility(f) && !o.packed;
    let wanted: Vec<(String, f32)> =
        c.logistics.orders.iter().filter(mine).map(|o| (o.goods.clone(), o.amount)).collect();
    for (goods, n) in wanted {
        let Some(rc) = l.recipe_for(&goods) else { continue };
        let r = l.recipes.iter().position(|x| x.id == rc.id).expect("found above");
        let making = c.logistics.facilities[f].lines.iter().filter(|x| x.recipe == r).count() as f32 * rc.output;
        if amount(&c.logistics.facilities[f].store, &goods) + making >= n {
            continue;
        }
        let free = (c.logistics.facilities[f].lines.len() as u32) < ft.lines;
        let ready = rc.inputs.iter().all(|(g, a)| amount(&c.logistics.facilities[f].store, g) >= *a);
        // The output needs room once the inputs are used (storage stops
        // production when full).
        let inputs: f32 = rc.inputs.iter().map(|(_, a)| a).sum();
        let fits = c.facility_room(l, f) + inputs >= rc.output - 1e-4;
        if free && ready && fits {
            for (g, a) in &rc.inputs {
                add(&mut c.logistics.facilities[f].store, g, -a);
            }
            c.logistics.facilities[f].lines.push(Line { recipe: r, hours_left: rc.hours });
        } else if l.carriers.is_some() {
            // Ships cost something: all that the order still takes comes at once.
            let short = n - amount(&c.logistics.facilities[f].store, &goods) - making;
            let runs = (short / rc.output).ceil().max(1.0);
            for (g, a) in &rc.inputs {
                super::sources::fetch(c, def, l, g, a * runs, f);
            }
        } else if !ready {
            for (g, a) in rc.inputs.clone() {
                let have = amount(&c.logistics.facilities[f].store, &g) + inbound(c, Dest::Facility(f), &g);
                c.want(l, &g, a - have, Dest::Facility(f));
            }
        }
    }
}

/// A research station starts its project once the materials are in, then advances it.
fn station_work(
    c: &mut Campaign,
    def: &StrategyDef,
    l: &LogisticsDef,
    f: usize,
    ft: &FacilityType,
    dtf: f32,
    events: &mut Vec<Event>,
) {
    let now = c.hours;
    let Some((topic, started)) = c.logistics.facilities[f].project else { return };
    let Some(st) = l.station_topics.get(topic).cloned().flatten() else { return };
    // (Learned another way in the meantime.)
    if c.known[topic] {
        c.logistics.facilities[f].project = None;
        return;
    }
    if !started {
        let ready = st.start_cost.iter().all(|(g, a)| amount(&c.logistics.facilities[f].store, g) >= *a);
        if ready {
            for (g, a) in &st.start_cost {
                add(&mut c.logistics.facilities[f].store, g, -a);
            }
            c.logistics.facilities[f].project = Some((topic, true));
        } else {
            for (g, a) in st.start_cost {
                if l.carriers.is_some() {
                    super::sources::fetch(c, def, l, &g, a, f);
                    continue;
                }
                let have = amount(&c.logistics.facilities[f].store, &g) + inbound(c, Dest::Facility(f), &g);
                c.want(l, &g, a - have, Dest::Facility(f));
            }
        }
    } else {
        c.progress[topic] += ft.research_rate * dtf;
        if c.progress[topic] >= def.research[topic].size {
            c.learn(topic);
            c.research_score(def, topic);
            c.logistics.facilities[f].project = None;
            let t = format!("Research complete: {}", def.research[topic].name);
            c.messages.push(Message { hour: now, text: t.clone(), kind: Default::default() });
            events.push(Event::Notice(t, NoticeKind::ResearchComplete));
            events.push(Event::Learnt { topic, entry: None });
        }
    }
}

/// Filled orders leave as convoys, each rolling its own ambush.
fn dispatch_convoys(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef) {
    // 3. Filled orders leave as convoys: as many as the order needs, each carrying at
    // most `vessels × cargo_capacity` (decision D1).
    let per_convoy = l.cargo_capacity.map_or(f32::INFINITY, |c| c * l.vessels as f32);
    let mut k = 0;
    while k < c.logistics.orders.len() {
        let mut o = c.logistics.orders[k].clone();
        // (Without carriers only facilities fill orders.)
        let Dest::Facility(source) = o.source else {
            c.logistics.orders.remove(k);
            continue;
        };
        let have = amount(&c.logistics.facilities[source].store, &o.goods);
        // What the mine will never have more of leaves now. The rest is ordered anew, from
        // whoever can deliver it then.
        if have < o.amount && c.dug_out(l, source, &o.goods) {
            o.amount = have;
            if have <= CRUMB {
                c.logistics.orders.remove(k);
                continue;
            }
        }
        if have + 1e-4 >= o.amount {
            add(&mut c.logistics.facilities[source].store, &o.goods, -o.amount);
            let from = c.logistics.facilities[source].system;
            let to = c.dest_system(o.to);
            // (A company's ships know its ways.)
            let route = match c.logistics.facilities[source].site {
                None => c.own_route(def, from, to),
                Some(_) => c.lane_route(def, from, to),
            };
            let mut left = o.amount;
            while left > 1e-4 {
                let load = left.min(per_convoy);
                left -= load;
                let (cargo, at) = (vec![(o.goods.clone(), load)], c.systems[from].pos);
                send_convoy(c, def, l, Leaving { cargo, to: o.to, at, route: route.clone(), carrier: None });
            }
            c.logistics.orders.remove(k);
        } else {
            k += 1;
        }
    }
}

/// A convoy about to leave.
pub(super) struct Leaving {
    pub cargo: Vec<(String, f32)>,
    pub to: Dest,
    pub at: [f32; 2],
    pub route: Vec<[f32; 2]>,
    pub carrier: Option<Carrier>,
}

/// Sends a convoy off with its cargo: it rolls its own ambush, at its own point on the route, and
/// takes an escort along if the standing order says so.
pub(super) fn send_convoy(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, v: Leaving) {
    let Leaving { cargo, to, at, route, carrier } = v;
    let length = super::lanes::length(at, route.iter().copied());
    let chance = l.attack_chance(l.ambush_chance, length / super::haulage::speed(l, carrier));
    let later = l.attacks_on_the_way();
    let ambush_in = (c.roll() < chance && (later || !c.calm(def))).then(|| c.roll() * length);
    if ambush_in.is_some() && !later {
        c.alarmed();
    }
    // The standing order hires an escort for each convoy that can be paid for.
    let fee = l.escort_fee.filter(|f| c.logistics.hire_escorts && c.money >= *f as f64);
    c.money -= fee.unwrap_or(0.0) as f64;
    c.logistics.stats.convoys += 1;
    c.logistics.stats.shipped += total(&cargo);
    c.logistics.convoys.push(Convoy {
        cargo,
        to,
        pos: at,
        route,
        // (A supply ship of one's own is one ship: it gets through or it does not.)
        vessels: if matches!(carrier, Some(Carrier::Own(_))) { 1 } else { l.vessels },
        ambush_in,
        held: false,
        escorted: fee.is_some(),
        condition: 1.0,
        raider: None,
        owner: None,
        errand: None,
        carrier,
        waits: None,
    });
}

/// What a hired escort leaves of an ambush's danger: 1 without one.
pub(super) fn hired_factor(l: &LogisticsDef, escorted: bool) -> f32 {
    if escorted {
        1.0 - l.escort_guard
    } else {
        1.0
    }
}

/// Moves the convoys along, then unloads those that arrived.
fn move_convoys(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, dtf: f32, events: &mut Vec<Event>) {
    // 4. Convoys travel; ambushes; deliveries.
    if l.carriers.is_some() {
        super::haulage::reroute(c, def, l);
    }
    let mut arrived = Vec::new();
    for v in 0..c.logistics.convoys.len() {
        if advance_convoy(c, def, l, v, dtf, events) {
            arrived.push(v);
        }
    }
    for v in arrived.into_iter().rev() {
        let cv = c.logistics.convoys.remove(v);
        // What is brought to the scientists is used up at once.
        if let Some(errand) = cv.errand {
            let s = &mut c.logistics.science;
            match errand {
                Errand::Ore if s.ship_lost => s.parts[0] += 1,
                Errand::Parts if s.ship_lost => s.parts[1] += 1,
                _ => {}
            }
            continue;
        }
        if l.carriers.is_some() && c.bound_for_player(&cv) {
            super::haulage::arrive(c, def, l, cv, events);
            continue;
        }
        let share = cv.vessels as f32 / l.vessels as f32;
        for (g, a) in &cv.cargo {
            let n = a * share;
            if cv.owner.is_none() {
                c.logistics.stats.delivered += n;
            }
            match cv.to {
                Dest::Base(b) => add(&mut c.logistics.base_goods[b], g, n),
                Dest::Facility(f) => add(&mut c.logistics.facilities[f].store, g, n),
            }
        }
    }
}

/// Flies convoy `v` for one slice, springing its ambush on the way. Returns whether it
/// has arrived; a convoy held for its escort battle has not.
fn advance_convoy(
    c: &mut Campaign,
    def: &StrategyDef,
    l: &LogisticsDef,
    v: usize,
    dtf: f32,
    events: &mut Vec<Event>,
) -> bool {
    let now = c.hours;
    // (With regular freight the companies' own ships carry it, at their pace.)
    let speed = super::haulage::pace(l, &c.logistics.convoys[v]);
    let step = speed * dtf;
    let cv = &mut c.logistics.convoys[v];
    if cv.held || cv.waits.is_some_and(|t| now < t) {
        return false;
    }
    // A research ship at the system it was sent to works there for a while.
    if let Some(Errand::Voyage { goal, until }) = &mut cv.errand {
        match *until {
            None if cv.pos == c.systems[*goal].pos => {
                let stay = l.science.as_ref().map_or(0.0, |s| s.voyage_stay);
                *until = Some(now + stay as f64);
                return false;
            }
            // (Nor does it leave with raiders on their way to it.)
            Some(t) if now < t || cv.raider.is_some() && cv.ambush_in.is_none() => return false,
            _ => {}
        }
    }
    // Raiders are seen before they strike, making for the place where they will.
    if let (Some(r), Some(left), None) = (&l.response, cv.ambush_in, cv.raider) {
        if left <= r.warning * speed {
            let at = point_ahead(cv.pos, &cv.route, left);
            // (The companies' ships are fair game at any time; ours are left alone after an alarm.)
            let ours = cv.owner.is_none() && l.attacks_on_the_way();
            if ours && c.calm(def) {
                c.logistics.convoys[v].ambush_in = None;
            } else {
                if ours {
                    c.alarmed();
                }
                c.send_raiders(def, Prey::Convoy(v), at, left / speed, events);
            }
        }
    }
    let cv = &mut c.logistics.convoys[v];
    let before = cv.pos;
    let at_end = match cv.route.first().copied() {
        Some(next) => {
            if travel(&mut cv.pos, next, step) {
                cv.route.remove(0);
            }
            cv.route.is_empty() && cv.pos == next
        }
        None => true,
    };
    let moved = distance(before, cv.pos);
    if let Some(left) = cv.ambush_in.as_mut() {
        *left -= moved;
        if *left <= 0.0 {
            cv.ambush_in = None;
            // `cv` borrows only the `convoys` field, so the separate `stats` field
            // can be updated while `cv` is in use (disjoint field borrows).
            c.logistics.stats.ambushes += 1;
            if let Some(id) = c.logistics.convoys[v].raider {
                c.logistics.convoys[v].held = true;
                c.meet(id, c.logistics.convoys[v].pos);
                return false;
            }
            let cv = &mut c.logistics.convoys[v];
            // With an ambush mission the player may fly the escort: the convoy waits.
            if l.ambush_mission.is_some() {
                cv.held = true;
                let what =
                    cv.cargo.iter().map(|(g, a)| format!("{a:.0} {}", l.goods_name(g))).collect::<Vec<_>>().join(", ");
                c.messages.push(Message {
                    hour: now,
                    text: format!("Supply convoy ({what}) under attack"),
                    kind: Default::default(),
                });
                events.push(Event::Convoy { convoy: v });
                return false;
            }
            // Auto-resolved: each vessel may be lost.
            let (n, pos, hired) = (cv.vessels, cv.pos, cv.escorted);
            let risk = l.ambush_loss * c.unguarded(def, pos) * hired_factor(l, hired);
            let mut lost = 0;
            for _ in 0..n {
                if super::next_random(&mut c.rng) < risk {
                    lost += 1;
                }
            }
            let cv = &mut c.logistics.convoys[v];
            cv.vessels -= lost;
            c.logistics.stats.vessels_lost += lost;
            // (Nothing is left to fly on: it is taken off the map as if it had arrived.)
            let nothing_left = cv.vessels == 0 && cv.carrier.is_some();
            let cv = &c.logistics.convoys[v];
            let what =
                cv.cargo.iter().map(|(g, a)| format!("{a:.0} {}", l.goods_name(g))).collect::<Vec<_>>().join(", ");
            let t = format!("Supply convoy ({what}) ambushed: {lost} of {n} vessels lost");
            c.messages.push(Message { hour: now, text: t.clone(), kind: Default::default() });
            events.push(Event::Notice(t, NoticeKind::Damage));
            if nothing_left {
                return true;
            }
        }
    }
    at_end
}

/// The point `far` along the way from `pos` through `route` (its end, when that is nearer).
pub(super) fn point_ahead(pos: [f32; 2], route: &[[f32; 2]], far: f32) -> [f32; 2] {
    let (mut at, mut left) = (pos, far.max(0.0));
    for next in route {
        let way = distance(at, *next);
        // `travel` moves `at` and says whether it got there.
        if !travel(&mut at, *next, left) {
            return at;
        }
        left -= way;
    }
    at
}

/// Starts the jobs whose parts have arrived, using them up and paying the labour.
fn start_jobs_with_parts(c: &mut Campaign, def: &StrategyDef) {
    // 5. Jobs whose parts are in: they start (the parts are used).
    for b in 0..c.bases.len() {
        for j in 0..c.bases[b].jobs.len() {
            let job = &c.bases[b].jobs[j];
            if job.started {
                continue;
            }
            let product = job.product;
            let need = super::parts_of(def, product);
            // (What is made for money alone starts in `production`.)
            if need.is_empty() || c.job_wait(def, b, j).is_some() {
                continue;
            }
            for (g, a) in need {
                c.use_goods(def, b, g, *a);
            }
            // (`pay_order` took the labour of the whole order when it was placed.)
            if !def.manufacture.as_ref().is_some_and(|m| m.pay_order) {
                c.money -= super::production::unit_cost(c, def, product);
            }
            c.bases[b].jobs[j].started = true;
        }
    }
}

/// Flies the survey ships; one that arrives reports, or fights first if attacked.
fn move_surveys(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, dtf: f32, events: &mut Vec<Event>) {
    let now = c.hours;
    // 6. Survey ships. An attacked one stops at the site: with a survey mission the
    // player may fly its battle (it waits, like an ambushed convoy); without one the
    // attack is auto-resolved at once (decision D3).
    let mut done = Vec::new();
    let mut caught = Vec::new();
    for s in 0..c.logistics.surveys.len() {
        if c.logistics.surveys[s].held {
            continue;
        }
        let sv = &c.logistics.surveys[s];
        let target = if sv.returning { c.survey_home(sv) } else { c.systems[sv.system].pos };
        if let (Some(r), true, None) = (&l.response, sv.attacked, sv.raider) {
            let stops = sv.route.iter().copied().chain(std::iter::once(target));
            let way = super::lanes::length(sv.pos, stops);
            // Where they will strike: on the way, or at its end.
            let (left, at) = match sv.ambush_in {
                Some(left) if left < way => (left.max(0.0), point_ahead(sv.pos, &sv.route_to(target), left)),
                _ => (way, target),
            };
            let hours = left / l.survey_speed;
            if hours <= r.warning {
                let later = l.attacks_on_the_way();
                if later && c.calm(def) {
                    let sv = &mut c.logistics.surveys[s];
                    (sv.attacked, sv.ambush_in) = (false, None);
                } else {
                    if later {
                        c.alarmed();
                    }
                    c.send_raiders(def, Prey::Survey(s), at, hours, events);
                }
            }
        }
        // Along the lanes: what is left of this step's way goes on from each star it passes.
        let sv = &mut c.logistics.surveys[s];
        let mut left = l.survey_speed * dtf;
        if let Some(until) = sv.ambush_in.as_mut() {
            // It flies no farther than to where they are waiting.
            left = left.min(until.max(0.0));
            *until -= left;
            if *until <= 0.0 {
                caught.push(s);
            }
        }
        while let Some(&next) = sv.route.first() {
            let leg = distance(sv.pos, next);
            if !travel(&mut sv.pos, next, left) {
                break;
            }
            left -= leg;
            sv.route.remove(0);
        }
        if sv.route.is_empty() && travel(&mut sv.pos, target, left.max(0.0)) {
            done.push(s);
        }
    }
    // Those the raiders have caught on the way stop there, and go on once they are rid of them.
    for s in caught {
        c.logistics.stats.surveys_attacked += 1;
        let sv = &mut c.logistics.surveys[s];
        sv.ambush_in = None;
        done.retain(|d| *d != s);
        let at = sv.pos;
        match sv.raider {
            Some(id) => {
                sv.held = true;
                c.meet(id, at);
            }
            // (The raiders were beaten before they got there.)
            None => sv.attacked = false,
        }
    }
    for s in done.into_iter().rev() {
        if c.logistics.surveys[s].returning {
            let sv = c.logistics.surveys.remove(s);
            c.dock_survey(def, l, &sv);
            continue;
        }
        let sv = &c.logistics.surveys[s];
        if sv.attacked {
            c.logistics.stats.surveys_attacked += 1;
            if let Some(id) = sv.raider {
                let at = sv.pos;
                c.logistics.surveys[s].held = true;
                c.meet(id, at);
                continue;
            }
            if l.survey_mission.is_some() {
                let t = format!("Survey ship under attack at {}", c.systems[sv.system].name);
                c.logistics.surveys[s].held = true;
                c.messages.push(Message { hour: now, text: t, kind: Default::default() });
                events.push(Event::Survey { survey: s });
                continue;
            }
        }
        let sv = c.logistics.surveys.remove(s);
        let lost = sv.attacked && c.roll() < l.survey_loss;
        let t = c.survey_report(def, &sv, lost);
        c.messages.push(Message { hour: now, text: t.clone(), kind: Default::default() });
        events.push(Event::Notice(t, NoticeKind::Report));
    }
}

impl Campaign {
    /// The logistics queries of the condition language for system `s` (`other`: the
    /// second argument's name — a resource, feature tag, site or system).
    pub(crate) fn logistics_query(&self, def: &StrategyDef, id: u16, s: usize, other: &str) -> crate::script::Value {
        use crate::script::campaign::id as q;
        use crate::script::Value;
        let goods = def.logistics.as_ref().and_then(|l| l.systems.get(s));
        let surveyed = self.logistics.surveyed.get(s) == Some(&true);
        match id {
            // A deposit is known only once surveyed; `any`: the richest one.
            q::DEPOSIT => Value::Num(
                goods
                    .filter(|_| surveyed)
                    .map(|g| {
                        g.deposits
                            .iter()
                            .filter(|d| other == "any" || d.resource == other)
                            .map(|d| d.rate)
                            .fold(0.0, f32::max)
                    })
                    .unwrap_or(0.0),
            ),
            q::FEATURE => Value::Bool(goods.is_some_and(|g| g.features.iter().any(|f| f == other))),
            q::RESEARCH_SITE => Value::Bool(def.logistics.as_ref().is_some_and(|l| {
                if other == "any" {
                    l.sites.iter().any(|(x, _)| l.site_ok(x, s))
                } else {
                    l.site_ok(other, s)
                }
            })),
            q::BASE_DISTANCE => Value::Num(
                (0..self.bases.len())
                    .filter(|&b| self.holds_system(def, b))
                    .map(|b| distance(self.base_pos(b), self.systems[s].pos))
                    .fold(1e9, f32::min),
            ),
            q::SURVEY_KNOWN => Value::Bool(surveyed),
            q::OWNED => Value::Bool(
                (0..self.bases.len()).any(|b| self.bases[b].system == s && self.holds_system(def, b))
                    || self.logistics.facilities.iter().any(|f| f.system == s && f.site.is_none()),
            ),
            q::LANE_DISTANCE => Value::Num(
                self.systems
                    .iter()
                    .position(|x| x.id == other)
                    .and_then(|t| self.lane_hops(def, s, t))
                    .map_or(-1.0, |h| h as f32),
            ),
            q::FACILITY_PROGRESS => {
                let l = def.logistics.as_ref();
                let progress = self
                    .logistics
                    .facilities
                    .iter()
                    .filter(|f| f.system == s)
                    .map(|f| {
                        let time = l.map_or(1.0, |l| l.facility_types[f.ftype].time as f64).max(1e-6);
                        (1.0 - (f.ready_at - self.hours) / time).clamp(0.0, 1.0) as f32
                    })
                    .fold(1.0f32, f32::min);
                Value::Num(progress)
            }
            q::CONSTRUCTION_ATTACKS => Value::Num(
                self.logistics.facilities.iter().filter(|f| f.system == s).map(|f| f.attacks).sum::<u32>() as f32,
            ),
            _ => Value::Num(0.0),
        }
    }

    /// Settles a strike on facility `f`: `Some(true)` the player flew its defence and
    /// won, `Some(false)` flew and lost (the site is destroyed), `None` not flown (the
    /// strike sets construction back by `setback` of the build time).
    pub fn strike_result(&mut self, def: &StrategyDef, f: usize, won: Option<bool>) {
        let Some(l) = def.logistics.as_ref() else { return };
        let Some(fac) = self.logistics.facilities.get(f) else { return };
        let name = format!("{} at {}", l.facility_types[fac.ftype].name, self.systems[fac.system].name);
        let text = match won {
            Some(true) => format!("{name}: the strike was beaten off"),
            Some(false) => {
                self.remove_facility(f);
                format!("{name} was destroyed under construction")
            }
            None => {
                let setback = l.strikes.as_ref().map_or(0.25, |s| s.setback) as f64;
                let time = l.facility_types[fac.ftype].time as f64;
                self.logistics.facilities[f].ready_at += time * setback;
                format!("{name} was struck: construction set back {:.0} days", time * setback / 24.0)
            }
        };
        self.messages.push(Message { hour: self.hours, text: text.clone(), kind: Default::default() });
        self.notices.push(text);
    }

    /// Removes facility `f` (lost to the enemy): its orders and the convoys bound for it
    /// go too, and every other reference to a facility index after it moves down by one
    /// (orders' sources and convoys' and orders' destinations hold indices, not names).
    pub fn remove_facility(&mut self, f: usize) {
        if f >= self.logistics.facilities.len() {
            return;
        }
        // What a ship carries there, or was to fetch there, is seen to first, while the places in
        // the list still mean what they meant.
        self.haulage_loses(Dest::Facility(f));
        self.logistics.facilities.remove(f);
        self.removed_facilities.push(f);
        let shift = |d: &mut Dest| {
            if let Dest::Facility(x) = d {
                if *x > f {
                    *x -= 1;
                }
            }
        };
        self.logistics.orders.retain(|o| o.source != Dest::Facility(f) && o.to != Dest::Facility(f));
        for o in &mut self.logistics.orders {
            shift(&mut o.source);
            shift(&mut o.to);
        }
        self.logistics.convoys.retain(|c| c.to != Dest::Facility(f));
        for c in &mut self.logistics.convoys {
            shift(&mut c.to);
        }
        self.logistics.imports.retain(|m| m.to != Dest::Facility(f));
        self.logistics.imports.iter_mut().for_each(|m| shift(&mut m.to));
        self.logistics.ships.iter_mut().for_each(|x| shift(&mut x.home));
        self.logistics.barred.iter_mut().flat_map(|x| [&mut x.source, &mut x.to]).for_each(shift);
    }

    /// The system of the player's base fewest lane jumps from system `s` (ties, and
    /// systems no lane reaches, by straight-line distance); `None` with no base.
    pub fn nearest_base_system(&self, def: &StrategyDef, s: usize) -> Option<usize> {
        let at = self.systems[s].pos;
        self.bases.iter().filter(|b| b.ship.is_none()).map(|b| b.system).min_by(|&a, &b| {
            let hops = |x: usize| self.lane_hops(def, x, s).unwrap_or(u32::MAX);
            hops(a).cmp(&hops(b)).then(distance(self.systems[a].pos, at).total_cmp(&distance(self.systems[b].pos, at)))
        })
    }

    /// Jumps along the map's lanes from system `a` to `b` (a breadth-first search: each
    /// lane is one jump), `None` when no route exists. A map without lanes counts
    /// every pair of systems as one jump apart.
    pub fn lane_hops(&self, def: &StrategyDef, a: usize, b: usize) -> Option<u32> {
        if a == b {
            return Some(0);
        }
        if def.map.lanes.is_empty() {
            return Some(1);
        }
        let index = |id: &str| self.systems.iter().position(|s| s.id == id);
        let lanes: Vec<(usize, usize)> =
            def.map.lanes.iter().filter_map(|(x, y)| Some((index(x)?, index(y)?))).collect();
        let mut hops = vec![u32::MAX; self.systems.len()];
        hops[a] = 0;
        let mut queue = std::collections::VecDeque::from([a]);
        while let Some(s) = queue.pop_front() {
            for &(x, y) in &lanes {
                let next = if x == s {
                    y
                } else if y == s {
                    x
                } else {
                    continue;
                };
                if hops[next] == u32::MAX {
                    hops[next] = hops[s] + 1;
                    if next == b {
                        return Some(hops[next]);
                    }
                    queue.push_back(next);
                }
            }
        }
        None
    }
}

impl Campaign {
    /// Switches the standing order for hired convoy escorts (`logistics.escort_fee`).
    pub fn set_hire_escorts(&mut self, def: &StrategyDef, on: bool) -> Result<(), String> {
        if def.logistics.as_ref().and_then(|l| l.escort_fee).is_none() {
            return Err("no escorts are for hire".into());
        }
        self.logistics.hire_escorts = on;
        Ok(())
    }

    /// Settles an ambushed convoy: `Some(share)` after the player flew its escort (the
    /// share of the cargo that got away), `None` to let it fight through on its own
    /// (each vessel may be lost, as for convoys with no ambush mission).
    pub fn convoy_result(&mut self, def: &StrategyDef, convoy: usize, share: Option<f32>) {
        let Some(l) = def.logistics.as_ref() else { return };
        let Some(cv) = self.logistics.convoys.get_mut(convoy) else { return };
        cv.held = false;
        let text = match share {
            Some(s) => {
                let s = s.clamp(0.0, 1.0);
                for (_, a) in &mut cv.cargo {
                    *a *= s;
                }
                format!("Convoy escort: {:.0}% of the cargo got through", s * 100.0)
            }
            None => {
                let (n, pos, hired) = (cv.vessels, cv.pos, cv.escorted);
                let risk = l.ambush_loss * self.unguarded(def, pos) * hired_factor(l, hired);
                let mut lost = 0;
                for _ in 0..n {
                    if super::next_random(&mut self.rng) < risk {
                        lost += 1;
                    }
                }
                let cv = &mut self.logistics.convoys[convoy];
                cv.vessels -= lost;
                if cv.vessels == 0 && cv.carrier.is_some() {
                    // Its way ends here: the next slice takes it off the map.
                    cv.route.clear();
                }
                self.logistics.stats.vessels_lost += lost;
                format!("The convoy fought through alone: {lost} of {n} vessels lost")
            }
        };
        self.messages.push(Message { hour: self.hours, text, kind: Default::default() });
    }
}

/// The automatic player's supply moves, one call a day (R-TST-011's logistics soak):
/// keep one survey ship out to the nearest unsurveyed system in range, build one
/// facility of each type (two mines), in supply-chain order, where its placement
/// allows and while there is money to spare, set an idle research station on a station topic, and keep a hull on order
/// so the supply chain has demand to fill. Refusals are expected and ignored.
pub fn autoplay_day(c: &mut Campaign, def: &StrategyDef) {
    let Some(l) = def.logistics.as_ref() else { return };
    if c.bases.is_empty() {
        return;
    }
    // A lost survey ship is replaced.
    if let Some(i) = l.survey_item.as_ref().and_then(|x| def.item(x)) {
        let ordered = c.deliveries.iter().any(|d| d.product == super::Product::Item(i));
        if c.logistics.surveys.is_empty() && c.stock_of(i) == 0 && !ordered {
            let _ = c.buy(def, 0, super::Product::Item(i), 1);
        }
    }
    if c.logistics.surveys.is_empty() {
        let home = c.systems[c.bases[0].system].pos;
        let mut order: Vec<usize> = (0..c.systems.len()).filter(|&s| !c.logistics.surveyed[s]).collect();
        order.sort_by(|&a, &b| distance(c.systems[a].pos, home).total_cmp(&distance(c.systems[b].pos, home)));
        for s in order {
            if (0..c.bases.len()).any(|b| c.survey(def, b, s).is_ok()) {
                break;
            }
        }
    }
    // Somebody has to chart the lanes: a probe to the nearest star with ways out unknown.
    if let Some(rules) = def.probes.as_ref().filter(|_| def.map.uncharted && c.probes.list.len() < 3) {
        let home = c.systems[c.bases[0].system].pos;
        let watched = |c: &Campaign, s: usize| c.probes.list.iter().any(|p| p.dest == c.systems[s].pos);
        let open = |&s: &usize| {
            !c.systems[s].hidden && !watched(c, s) && c.has_uncharted(def, s) && c.on_the_chart(def, s).is_ok()
        };
        let near = |&s: &usize| distance(c.systems[s].pos, home);
        let next = (0..c.systems.len()).filter(open).min_by(|a, b| near(a).total_cmp(&near(b)));
        if let (Some(s), Some(kind)) = (next, rules.kinds.first()) {
            let to = c.systems[s].pos;
            if let (Err(_), Some(i)) = (c.launch_probe(def, 0, 0, to), def.item(&kind.item)) {
                if c.stock_of(i) == 0 && !c.deliveries.iter().any(|d| d.product == super::Product::Item(i)) {
                    let _ = c.buy(def, 0, super::Product::Item(i), 1);
                }
            }
        }
    }
    // In supply-chain order: a center gives the hulls' orders somewhere to go, then
    // mines feed it, then a research station. One build a day at most.
    let mut types: Vec<usize> = (0..l.facility_types.len()).collect();
    let rank = |r: Role| match r {
        Role::Manufacturing => 0,
        Role::Mining => 1,
        Role::Research => 2,
    };
    types.sort_by_key(|&t| rank(l.facility_types[t].role));
    for t in types {
        let want = if l.facility_types[t].role == Role::Mining { 2 } else { 1 };
        let have = c.logistics.facilities.iter().filter(|f| f.ftype == t && f.site.is_none()).count();
        if have >= want {
            continue;
        }
        if c.money < l.facility_types[t].cost as f64 + 500_000.0 {
            break; // save up for this one rather than skip ahead
        }
        if let Some(s) = (0..c.systems.len()).find(|&s| c.facility_allowed(def, t, s).is_ok()) {
            let _ = c.build_facility(def, t, s);
            break;
        }
    }
    for f in 0..c.logistics.facilities.len() {
        let fac = &c.logistics.facilities[f];
        if l.facility_types[fac.ftype].role != Role::Research || fac.project.is_some() || fac.ready_at > c.hours {
            continue;
        }
        if let Some(t) = (0..def.research.len()).find(|&t| l.station_topics[t].is_some() && !c.known[t]) {
            let _ = c.start_station_research(def, f, t);
        }
    }
    // Every mine and center gets a supply ship of its own, once it stands.
    if let Some(own) = l.carriers.as_ref().and_then(|k| k.own.as_ref()) {
        let homes = (0..c.logistics.facilities.len()).filter(|&f| {
            let x = &c.logistics.facilities[f];
            let needs = l.facility_types[x.ftype].role != Role::Research;
            needs && x.site.is_none() && x.ready_at <= c.hours
        });
        let without = |d: &Dest| !c.logistics.ships.iter().any(|s| s.home == *d);
        let next = homes.map(Dest::Facility).find(without);
        if let Some(home) = next.filter(|_| c.money > own.price as f64 + 500_000.0) {
            let _ = c.buy_supply_ship(def, home);
        }
    }
    // Demand: one hull (the cheapest that needs components) waiting at the first base.
    let waiting = c.bases[0].jobs.iter().any(|j| matches!(j.product, super::Product::Hull(_)) && !j.started);
    let cheapest = (0..def.hulls.len())
        .filter(|&h| l.hull_components.get(h).is_some_and(|c| !c.is_empty()))
        .min_by(|&a, &b| def.hulls[a].cost.total_cmp(&def.hulls[b].cost));
    if let (false, Some(h)) = (waiting, cheapest) {
        if c.money > def.hulls[h].cost as f64 + 500_000.0 {
            let _ = c.manufacture(def, 0, super::Product::Hull(h), 1);
        }
    }
}

/// Goods already on their way to `to` (in convoys and open orders).
pub(super) fn inbound(c: &Campaign, to: Dest, goods: &str) -> f32 {
    c.logistics.convoys.iter().filter(|v| v.to == to).map(|v| amount(&v.cargo, goods)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::strategy::tests::build;

    const SAMPLE: &str = "\
start: {date: 2084-03-01, money: 9000000, map: m, pilots: 1, bases: [{type: hq, system: a, name: Home}]}
maps:
  m:
    kind: fixed
    travel: lanes
    systems:
      a: {pos: [0, 0]}
      b: {pos: [1000, 0], deposits: {iron: {rate: 240, reserve: 100000}}}
      c: {pos: [0, 1000], features: [nebula]}
    lanes: [{between: [a, b]}, {between: [a, c]}]
research:
  rocketry: {size: 10}
  theremin: {size: 400, lab: station, site: nebula_lab, start_cost: {iron: 30}}
research_model: {rate: 0}
hulls:
  rocket: {cost: 1, prod_time: 10, speed: 1000, components: {plating: 4}}
base_modules:
  works: {group: production, cost: 0, build_time: 1h, effects: {production_rate: 10, sensor_range: 5000}}
base_types:
  hq: {cost: 1, template: [works]}
resources: {iron: {name: Iron, unit: t}}
components: {plating: {name: Hull plating}}
recipes: {plating: {inputs: {iron: 10}, time: 5h, output: 2}}
facility_types:
  mine: {role: mining, cost: 1000, time: 10h, storage: 400}
  plant: {role: manufacturing, cost: 1000, time: 10h, lines: 2, storage: 400}
  station: {role: research, cost: 1000, time: 10h, research_rate: 20}
research_sites: {nebula_lab: {features: [nebula]}}
logistics: {vessels: 4, ambush_chance: 0%, survey_attack_chance: 0%, survey_speed: 1000, convoy_speed: 1000}
";

    fn run(c: &mut Campaign, d: &StrategyDef, hours: f64) {
        let end = c.hours + hours;
        while c.hours < end {
            c.advance(d, end - c.hours);
        }
    }

    #[test]
    fn survey_build_mine_make_and_deliver_on_demand() {
        let (d, errors) = build(SAMPLE);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        run(&mut c, &d, 2.0); // the works module finishes
        let (mine, plant) = (0, 1);
        assert!(c.build_facility(&d, mine, 1).unwrap_err().contains("surveyed"), "survey first");
        c.survey(&d, 0, 1).unwrap();
        run(&mut c, &d, 2.0);
        assert!(c.logistics.surveyed[1]);
        assert!(c.messages.iter().any(|m| m.text.contains("Survey of") && m.text.contains("Iron")));
        c.build_facility(&d, mine, 1).unwrap();
        c.build_facility(&d, plant, 0).unwrap();
        assert!(c.build_facility(&d, 2, 1).unwrap_err().contains("does not suit"), "not a research site");
        run(&mut c, &d, 11.0);
        // Demand: a rocket needs 4 plating; the plant needs 20 iron for two runs.
        c.manufacture(&d, 0, crate::campaign::Product::Hull(0), 1).unwrap();
        run(&mut c, &d, 60.0);
        assert_eq!(c.craft.len(), 1, "built once the plating arrived: {:?}", c.logistics);
        assert!(c.logistics.reserves[1][0].unwrap() < 100000.0, "mined");
    }

    #[test]
    fn a_base_orders_for_all_its_units_the_next_ones_first() {
        let text = SAMPLE.to_string() + "items:\n  gun: {kind: beam, cost: 9, prod_time: 10, components: {iron: 6}}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let l = d.logistics.as_ref().unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        c.logistics.surveyed[1] = true;
        c.build_facility(&d, 0, 1).unwrap();
        run(&mut c, &d, 11.0);
        c.logistics.base_goods[0] = vec![("iron".into(), 2.0)];
        let gun = crate::campaign::Product::Item(d.item("gun").unwrap());
        c.manufacture(&d, 0, gun, 2).unwrap();
        c.manufacture(&d, 0, gun, 20).unwrap();
        order_components(&mut c, &d, l);
        let orders = |c: &Campaign| c.logistics.orders.iter().map(|o| o.amount).collect::<Vec<f32>>();
        // The first units of both jobs, the first job's second, then as much as an order may be.
        assert_eq!(orders(&c), [4.0, 6.0, 6.0, 50.0]);
        for _ in 0..5 {
            order_components(&mut c, &d, l);
        }
        assert_eq!(orders(&c).iter().sum::<f32>(), 22.0 * 6.0 - 2.0, "all of it, and no more");
        assert!(orders(&c).iter().all(|n| *n <= 50.0));
    }

    #[test]
    fn items_are_made_from_materials_and_labour_is_paid() {
        let text = SAMPLE
            .replace("pilots: 1,", "pilots: 1, materials: {iron: 3}, stock: {iron: 2},")
            .replace("components: {plating: 4}}", "components: {plating: 4}, labour: 500}")
            + "items:\n  iron: {name: Iron, size: 1}\n  probe: {kind: probe, cost: 900, prod_time: 10, components: {iron: 2}}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        run(&mut c, &d, 2.0); // the works module finishes
        let (iron, probe) = (d.item("iron").unwrap(), d.item("probe").unwrap());
        assert_eq!(c.goods_at(&d, 0, "iron"), 5.0, "the start's materials, and iron in the store");
        let money = c.money;
        c.manufacture(&d, 0, crate::campaign::Product::Item(probe), 3).unwrap();
        run(&mut c, &d, 80.0);
        assert_eq!(c.stock_at(0, probe), 2, "iron for two; the third waits");
        assert_eq!((c.stock_at(0, iron), c.goods_at(&d, 0, "iron")), (1, 1.0), "the brought iron first");
        assert_eq!(c.money, money, "no labour, so no money");
        let wait = c.job_wait(&d, 0, 0);
        assert_eq!(wait, Some(crate::campaign::production::JobWait::Parts(vec![("iron".into(), 1.0)])));

        // A craft waits for its parts, then for the money for the work on them.
        c.bases[0].jobs.clear();
        c.manufacture(&d, 0, crate::campaign::Product::Hull(0), 1).unwrap();
        add(&mut c.logistics.base_goods[0], "plating", 4.0);
        c.money = 499.0;
        run(&mut c, &d, 2.0);
        assert_eq!(c.job_wait(&d, 0, 0), Some(crate::campaign::production::JobWait::Money));
        assert_eq!(c.goods_at(&d, 0, "plating"), 4.0, "nothing is used before it starts");
        c.money = 600.0;
        run(&mut c, &d, 60.0);
        assert_eq!((c.craft.len(), c.money, c.goods_at(&d, 0, "plating")), (1, 100.0, 0.0));
    }

    #[test]
    fn a_convoy_shows_in_the_supply_traffic_until_it_arrives() {
        let (d, errors) = build(SAMPLE);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        assert!(c.supply_traffic(&d, &[]).is_empty());
        let (pos, route) = ([0.0, 0.0], vec![[300.0, 0.0], [300.0, 1700.0]]);
        c.logistics.convoys.push(Convoy {
            cargo: vec![("iron".into(), 5.0)],
            to: Dest::Base(0),
            pos,
            route: route.clone(),
            vessels: 1,
            ambush_in: None,
            held: false,
            escorted: false,
            condition: 1.0,
            raider: None,
            owner: None,
            errand: None,
            carrier: None,
            waits: None,
        });
        let runs = c.supply_traffic(&d, &[]);
        assert_eq!((runs.len(), &runs[0].ahead), (1, &route));
        assert!((runs[0].hours - 2.0).abs() < 1e-6, "2000 units at 1000 an hour, along both legs");
        run(&mut c, &d, 3.0);
        assert!(c.supply_traffic(&d, &[]).is_empty());
    }

    #[test]
    fn logistics_queries_answer_about_systems() {
        let (d, errors) = build(SAMPLE);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        let q = |c: &mut Campaign, text: &str| {
            let schema = crate::script::campaign::schema(&d.names, &[]);
            let e = crate::script::parse(text, &schema).unwrap_or_else(|e| panic!("{text}: {e}"));
            c.eval(&d, &e.0, None)
        };
        assert_eq!(q(&mut c, "deposit(b, iron)"), 0.0, "unknown until surveyed");
        assert_eq!(q(&mut c, "survey_known(b)"), 0.0);
        assert_eq!(q(&mut c, "feature(c, nebula)"), 1.0);
        assert_eq!(q(&mut c, "research_site(c, nebula_lab)"), 1.0);
        assert_eq!(q(&mut c, "research_site(b, nebula_lab)"), 0.0);
        assert_eq!(q(&mut c, "owned(a)"), 1.0, "the starting base");
        assert_eq!(q(&mut c, "owned(b)"), 0.0);
        assert_eq!(q(&mut c, "lane_distance(b, c)"), 2.0, "b - a - c");
        assert_eq!(q(&mut c, "lane_distance(a, a)"), 0.0);
        run(&mut c, &d, 2.0);
        c.survey(&d, 0, 1).unwrap();
        run(&mut c, &d, 2.0);
        assert_eq!(q(&mut c, "deposit(b, iron)"), 240.0, "known once surveyed");
        assert_eq!(q(&mut c, "survey_known(b)"), 1.0);
        assert_eq!(q(&mut c, "facility_progress(b)"), 1.0, "nothing building");
        c.build_facility(&d, 0, 1).unwrap();
        let p = q(&mut c, "facility_progress(b)");
        assert!(p < 0.1, "just started: {p}");
        assert_eq!(q(&mut c, "owned(b)"), 1.0, "a facility owns it");
        c.logistics.facilities[0].attacks = 2;
        assert_eq!(q(&mut c, "construction_attacks(b)"), 2.0);
    }

    #[test]
    fn outcomes_capture_prizes_and_lose_facilities_safely() {
        let (d, errors) = build(SAMPLE);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        // A prize is kept only when the outcome says capture.
        c.mission_result(&d, "win", &["captured(saucer)".into()], 1);
        assert!(!c.salvaged.contains(&"saucer".to_string()));
        c.mission_result(&d, "win", &["capture".into(), "captured(saucer)".into()], 1);
        assert!(c.salvaged.contains(&"saucer".to_string()), "captured: salvage for research");
        // Two facilities; losing the first renumbers what pointed at the second.
        run(&mut c, &d, 2.0);
        c.survey(&d, 0, 1).unwrap();
        run(&mut c, &d, 2.0);
        c.build_facility(&d, 0, 1).unwrap();
        c.build_facility(&d, 1, 0).unwrap();
        c.logistics.orders.push(Order::new("iron", 5.0, Dest::Facility(1), Dest::Facility(0)));
        c.logistics.orders.push(Order::new("iron", 5.0, Dest::Base(0), Dest::Facility(1)));
        let lost = d.logistics.as_ref().unwrap().facility_types[0].id.clone();
        c.mission_result(&d, "lose", &[format!("lose({lost})")], 0);
        assert_eq!(c.logistics.facilities.len(), 1);
        assert_eq!(c.logistics.orders.len(), 1, "the lost facility's own orders went with it");
        assert_eq!(c.logistics.orders[0].source, Dest::Facility(0), "the other facility's index moved down");
        assert!(c.notices.iter().any(|n| n.contains("lost")), "{:?}", c.notices);
    }

    #[test]
    fn construction_sites_are_struck_from_halfway_at_most_max_times() {
        let text = SAMPLE
            .replace(
                "ambush_chance: 0%",
                "ambush_chance: 0%, construction_strikes: {from: 50%, max: 2, chance: 100%, setback: 50%}",
            )
            // A long build, so the window from halfway is wide enough for daily rolls.
            .replace("mine: {role: mining, cost: 1000, time: 10h", "mine: {role: mining, cost: 1000, time: 400h");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        run(&mut c, &d, 2.0);
        c.survey(&d, 0, 1).unwrap();
        run(&mut c, &d, 2.0);
        c.build_facility(&d, 0, 1).unwrap();
        let time = d.logistics.as_ref().unwrap().facility_types[0].time as f64;
        // Until halfway: no strike. Then strikes, each settled as not flown (a setback).
        let mut strikes = Vec::new();
        let mut early = 0;
        let start = c.hours;
        for _ in 0..(time as usize * 4) {
            for e in c.advance(&d, 1.0) {
                if let Event::Strike { facility } = e {
                    if c.hours - start < time * 0.5 - 1.0 {
                        early += 1;
                    }
                    strikes.push(c.hours);
                    let before = c.logistics.facilities[facility].ready_at;
                    c.strike_result(&d, facility, None);
                    assert!(
                        (c.logistics.facilities[facility].ready_at - before - time * 0.5).abs() < 1e-6,
                        "set back half the build time"
                    );
                }
            }
        }
        assert_eq!(early, 0, "no strikes before halfway");
        assert_eq!(strikes.len(), 2, "at most max per location: {strikes:?}");
        assert_eq!(c.logistics.facilities[0].attacks, 2);
        // A lost defence destroys the site.
        c.strike_result(&d, 0, Some(false));
        assert!(c.logistics.facilities.is_empty());
    }

    /// The chance of an attack is for a trip, or, with `attacks_per_day`, for each day of it.
    #[test]
    fn the_chance_of_an_attack_grows_with_the_days_under_way() {
        let (d, _) = build(SAMPLE);
        let mut l = d.unwrap().logistics.unwrap();
        assert_eq!((l.attack_chance(0.2, 1.0), l.attack_chance(0.2, 500.0)), (0.2, 0.2), "for the trip, however long");
        l.attacks_per_day = true;
        for (chance, hours, is) in [(0.2, 0.0, 0.0), (0.2, 24.0, 0.2), (0.2, 48.0, 0.36), (1.0, 1.0, 1.0)] {
            let got = l.attack_chance(chance, hours);
            assert!((got - is).abs() < 1e-5, "{chance} a day for {hours} h: {got}, not {is}");
        }
    }

    #[test]
    fn hired_escorts_cost_a_fee_and_save_vessels() {
        // A total loss without an escort, none with one: no luck involved.
        let text = SAMPLE.replace(
            "ambush_chance: 0%",
            "ambush_chance: 100%, ambush_loss: 100%, escort_fee: 700, escort_guard: 100%",
        );
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let l = d.logistics.as_ref().unwrap();
        // (standing order, money) -> (paid, escorted, vessels left)
        let send = |hire: bool, money: f64| {
            let mut c = Campaign::new(&d, 0, 5);
            run(&mut c, &d, 2.0);
            c.survey(&d, 0, 1).unwrap();
            run(&mut c, &d, 2.0);
            c.build_facility(&d, 0, 1).unwrap();
            run(&mut c, &d, 11.0);
            c.logistics.orders.clear();
            c.logistics.convoys.clear();
            c.set_hire_escorts(&d, hire).unwrap();
            c.money = money;
            c.logistics.facilities[0].store = vec![("ore".into(), 5.0)];
            c.logistics.orders.push(Order::new("ore", 5.0, Dest::Base(0), Dest::Facility(0)));
            dispatch_convoys(&mut c, &d, l);
            let paid = money - c.money;
            let escorted = c.logistics.convoys[0].escorted;
            c.convoy_result(&d, 0, None);
            (paid, escorted, c.logistics.convoys[0].vessels)
        };
        assert_eq!(send(true, 1000.0), (700.0, true, l.vessels));
        assert_eq!(send(false, 1000.0), (0.0, false, 0));
        assert_eq!(send(true, 699.0), (0.0, false, 0), "no money, no escort");
        // The order survives a save; a campaign without the rule refuses it.
        let mut c = Campaign::new(&d, 0, 5);
        c.set_hire_escorts(&d, true).unwrap();
        assert!(crate::campaign::save::write(&c, &d, "t", &[]).contains("hire_escorts: true"));
        let (plain, _) = build(SAMPLE);
        assert!(c.set_hire_escorts(&plain.unwrap(), true).is_err());
    }

    #[test]
    fn an_ambushed_convoy_waits_for_its_escort_and_delivers_the_share_that_got_through() {
        let text = SAMPLE
            .replace("ambush_chance: 0%", "ambush_chance: 100%, ambush_mission: m1")
            .replace("research_model: {rate: 0}", "research_model: {rate: 0}\nmissions_note: {}");
        let text = text.replace("missions_note: {}\n", "");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        run(&mut c, &d, 2.0);
        c.survey(&d, 0, 1).unwrap();
        run(&mut c, &d, 2.0);
        c.build_facility(&d, 0, 1).unwrap();
        c.build_facility(&d, 1, 0).unwrap();
        run(&mut c, &d, 11.0);
        c.manufacture(&d, 0, crate::campaign::Product::Hull(0), 1).unwrap();
        // Run until a convoy is ambushed: it stops and waits.
        let mut held = None;
        for _ in 0..200 {
            for e in c.advance(&d, 1.0) {
                if let Event::Convoy { convoy } = e {
                    held = Some(convoy);
                }
            }
            if held.is_some() {
                break;
            }
        }
        let v = held.expect("every convoy is ambushed here");
        let (pos, cargo) = (c.logistics.convoys[v].pos, c.logistics.convoys[v].cargo[0].1);
        c.advance(&d, 5.0);
        assert_eq!(c.logistics.convoys[v].pos, pos, "waits for the player's choice");
        c.convoy_result(&d, v, Some(0.5));
        assert!(!c.logistics.convoys[v].held);
        assert!((c.logistics.convoys[v].cargo[0].1 - cargo * 0.5).abs() < 1e-3, "half got through");
    }

    #[test]
    fn station_research_waits_for_its_start_materials_and_convoys_lose_vessels() {
        let text = SAMPLE
            .replace("ambush_chance: 0%", "ambush_chance: 100%")
            .replace("logistics: {vessels: 4,", "logistics: {ambush_loss: 50%, vessels: 4,");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 9);
        run(&mut c, &d, 2.0);
        c.survey(&d, 0, 1).unwrap();
        c.survey(&d, 0, 2).unwrap();
        run(&mut c, &d, 2.0);
        c.build_facility(&d, 0, 1).unwrap();
        c.build_facility(&d, 2, 2).unwrap();
        run(&mut c, &d, 11.0);
        let theremin = d.topic("theremin").unwrap();
        assert!(c.start_station_research(&d, 0, theremin).is_err(), "a mine is no station");
        c.start_station_research(&d, 1, theremin).unwrap();
        run(&mut c, &d, 100.0);
        assert!(c.messages.iter().any(|m| m.text.contains("ambushed")), "every convoy is ambushed here");
        // Losses only shrink deliveries; more orders follow until the cost is met.
        assert!(c.known[theremin], "researched once its iron arrived: {:?}", c.logistics.facilities[1]);
    }

    /// A mine with two deposits, and an order for more than the wanted one still holds.
    #[test]
    fn a_mine_keeps_room_for_each_deposit_and_an_empty_one_ships_what_is_left() {
        let text = SAMPLE
            .replace("{iron: {rate: 240, reserve: 100000}}", "{iron: {rate: 1, reserve: 5}, gold: {rate: 240}}")
            .replace("{iron: {name: Iron, unit: t}}", "{iron: {name: Iron, unit: t}, gold: {name: Gold}}");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        c.logistics.surveyed[1] = true;
        c.build_facility(&d, 0, 1).unwrap();
        run(&mut c, &d, 60.0);
        let store = &c.logistics.facilities[0].store;
        assert!((amount(store, "gold") - 200.0).abs() < 0.1, "half the store, and no more: {store:?}");
        assert!(amount(store, "iron") > 1.0, "the slow one is still dug");
        c.logistics.orders.push(Order::new("iron", 30.0, Dest::Base(0), Dest::Facility(0)));
        run(&mut c, &d, 24.0 * 5.0);
        assert!(c.logistics.orders.is_empty(), "nothing waits for iron that will never be dug");
        let got = amount(&c.logistics.base_goods[0], "iron");
        assert!((got - 5.0).abs() < 0.05, "all there was: {got}");
    }

    #[test]
    fn two_stations_do_not_work_on_the_same_topic() {
        let d = build(SAMPLE).0.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        for _ in 0..2 {
            c.logistics.facilities.push(Facility::new(2, 2, 0.0, None));
        }
        let t = d.topic("theremin").unwrap();
        c.start_station_research(&d, 0, t).unwrap();
        assert!(c.start_station_research(&d, 1, t).unwrap_err().contains("another station"));
        c.known[t] = true;
        run(&mut c, &d, 1.0);
        assert_eq!(c.logistics.facilities[0].project, None, "learned another way");
    }

    #[test]
    fn an_order_larger_than_a_convoy_leaves_as_several_convoys() {
        // Four vessels of one unit each: a convoy carries 4, so 10 iron is three convoys.
        let text = SAMPLE.replace("logistics: {vessels: 4,", "logistics: {cargo_capacity: 1, vessels: 4,");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        assert_eq!(d.logistics.as_ref().unwrap().cargo_capacity, Some(1.0));
        let mut c = Campaign::new(&d, 0, 5);
        c.logistics.surveyed[1] = true;
        c.build_facility(&d, 0, 1).unwrap();
        run(&mut c, &d, 11.0);
        // Stock the mine by hand and order from it (no hull job: nothing else moves).
        c.logistics.facilities[0].store = vec![("iron".into(), 10.0)];
        c.logistics.orders.push(Order::new("iron", 10.0, Dest::Base(0), Dest::Facility(0)));
        c.advance(&d, 0.1);
        let loads: Vec<f32> = c.logistics.convoys.iter().map(|v| v.cargo[0].1).collect();
        assert_eq!(loads, vec![4.0, 4.0, 2.0], "split at the capacity");
        assert!(c.logistics.orders.is_empty(), "the whole order left");
        run(&mut c, &d, 5.0);
        assert!(c.logistics.convoys.is_empty(), "all three arrived");
        assert!((amount(&c.logistics.base_goods[0], "iron") - 10.0).abs() < 1e-3);
        let t = &c.logistics.stats;
        assert_eq!((t.convoys, t.shipped, t.delivered), (3, 10.0, 10.0));
        // Without a capacity, one convoy carries any order.
        let (d, _) = build(SAMPLE);
        assert_eq!(d.unwrap().logistics.unwrap().cargo_capacity, None);
    }

    #[test]
    fn construction_stages_follow_progress_and_stand_in_for_the_struck_site() {
        let text = SAMPLE.replace("mine: {role: mining,", "mine: {hub: mine_hub, role: mining,");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let l = d.logistics.as_ref().unwrap();
        // The default stages (R-STR-022): build_25 from the start, build_60 from 60 %, build_90 from 90 %.
        let names: Vec<&str> = l.stages.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["build_25", "build_60", "build_90"]);
        assert_eq!(
            (l.stage_at(0.0), l.stage_at(0.59), l.stage_at(0.6), l.stage_at(0.95)),
            (Some(0), Some(0), Some(1), Some(2))
        );
        let mut c = Campaign::new(&d, 0, 5);
        c.logistics.surveyed[1] = true;
        c.build_facility(&d, 0, 1).unwrap(); // 10 hours
        let state = |c: &Campaign| c.strike_stand_in(&d, 0).unwrap().state;
        assert_eq!(state(&c).as_deref(), Some("build_25"));
        run(&mut c, &d, 6.5);
        assert_eq!(state(&c).as_deref(), Some("build_60"));
        run(&mut c, &d, 3.0);
        let si = c.strike_stand_in(&d, 0).unwrap();
        assert_eq!((si.class.as_deref(), si.state.as_deref(), si.count), (Some("mine_hub"), Some("build_90"), None));
        run(&mut c, &d, 2.0);
        assert_eq!(c.construction_stage(l, 0), None, "built: no stage");
        assert_eq!(c.strike_stand_in(&d, 5), None, "no such facility");
        // A pack's own stages, listed in any order, are sorted by where they start.
        let text = SAMPLE
            .replace("logistics: {vessels: 4,", "logistics: {construction_stages: {top: 70%, frame: 0%}, vessels: 4,");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let st = d.unwrap().logistics.unwrap().stages;
        assert_eq!(st, vec![("frame".to_string(), 0.0), ("top".to_string(), 0.7)]);
    }

    #[test]
    fn an_owned_survey_ship_is_taken_from_the_store_and_flies_home() {
        let slow = SAMPLE.replace("survey_speed: 1000", "survey_speed: 50, survey_item: scout_ship");
        let text = slow + "items: {scout_ship: {name: Scout ship, cost: 10, size: 1}}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 1, 0);
        let ship = d.item("scout_ship").unwrap();
        assert!(c.survey(&d, 0, 1).unwrap_err().contains("no scout ship at"), "none owned");
        c.add_stock(0, ship, 2);
        c.survey(&d, 0, 1).unwrap();
        assert_eq!(c.survey_ships(&d, 0), Some(1));
        assert!(c.survey(&d, 0, 1).unwrap_err().contains("on its way"), "one is enough");
        // It reports first, and is on its way home after that.
        let mut reported = false;
        for _ in 0..400 {
            c.advance(&d, 0.25);
            if c.logistics.surveyed[1] && !reported {
                reported = true;
                assert!(c.logistics.surveys[0].returning, "it does not vanish");
                // A save keeps it on its way.
                let saved = crate::campaign::save::write(&c, &d, "t", &[]);
                let back = crate::campaign::save::read(&saved, &d, &[]).unwrap();
                assert_eq!(back.logistics.surveys, c.logistics.surveys);
                assert_eq!(back.survey_ships(&d, 0), Some(1), "no gift to a save that counts them");
            }
            if reported && c.logistics.surveys.is_empty() {
                break;
            }
        }
        assert!(reported && c.logistics.surveys.is_empty());
        assert_eq!(c.survey_ships(&d, 0), Some(2), "home again");
    }

    #[test]
    fn an_attacked_survey_ship_waits_at_the_site_then_reports_or_is_lost() {
        let text = SAMPLE.replace(
            "survey_attack_chance: 0%",
            "survey_attack_chance: 100%, survey_mission: m1, survey_class: scout, survey_loss: 100%",
        );
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        run(&mut c, &d, 2.0);
        c.survey(&d, 0, 1).unwrap();
        let mut held = None;
        for _ in 0..5 {
            for e in c.advance(&d, 1.0) {
                if let Event::Survey { survey } = e {
                    held = Some(survey);
                }
            }
        }
        let s = held.expect("attacked at the site");
        assert!(c.logistics.surveys[s].held && !c.logistics.surveyed[1], "waits for the player");
        let si = c.survey_stand_in(&d);
        assert_eq!((si.class.as_deref(), si.count), (Some("scout"), Some(1)));
        // Saved while it waits: the held ship and the totals round-trip.
        let packs = [crate::campaign::save::PackRef { id: "t".into(), version: "1".into() }];
        let back = crate::campaign::save::read(&crate::campaign::save::write(&c, &d, "t", &packs), &d, &packs).unwrap();
        assert_eq!(back.logistics, c.logistics);
        assert_eq!((c.logistics.stats.surveys, c.logistics.stats.surveys_attacked), (1, 1));
        // Flown and won: it reports, with the facility types the system suits.
        c.survey_result(&d, s, Some(true));
        assert!(c.logistics.surveyed[1] && c.logistics.surveys.is_empty());
        let report = c.notices.last().unwrap();
        assert!(report.contains("after fighting off an attack") && report.contains("suits: mine"), "{report}");
        // Not flown, with a 100 % loss: lost, and the system stays unknown.
        c.survey(&d, 0, 2).unwrap();
        run(&mut c, &d, 5.0);
        c.survey_result(&d, 0, None);
        assert!(!c.logistics.surveyed[2]);
        assert!(c.notices.last().unwrap().contains("lost"));
        assert_eq!(c.logistics.stats.surveys_lost, 1);
    }

    #[test]
    fn without_a_survey_mission_an_attack_is_settled_at_once() {
        let text = SAMPLE.replace("survey_attack_chance: 0%", "survey_attack_chance: 100%, survey_loss: 0%");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        run(&mut c, &d, 2.0);
        c.survey(&d, 0, 2).unwrap();
        let events: Vec<Event> = (0..5).flat_map(|_| c.advance(&d, 1.0)).collect();
        assert!(!events.iter().any(|e| matches!(e, Event::Survey { .. })), "nothing to fly");
        assert!(c.logistics.surveyed[2], "a 0 % loss: it got away");
        let report = c.messages.iter().rev().find(|m| m.text.starts_with("Survey of")).unwrap();
        // The station suits a nebula; the mine has no deposit there.
        assert!(report.text.contains("suits: plant, station"), "{}", report.text);
    }

    #[test]
    fn placement_conditions_and_storage_limit_facilities() {
        // A plant that may only stand in a nebula, with room for 12 units of goods.
        let text = SAMPLE.replace(
            "plant: {role: manufacturing, cost: 1000, time: 10h, lines: 2, storage: 400}",
            "plant: {role: manufacturing, cost: 1000, time: 10h, lines: 2, storage: 12, placement: \"feature(system, nebula)\"}",
        );
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        let (mine, plant) = (0, 1);
        assert!(c.facility_allowed(&d, plant, 0).unwrap_err().contains("does not suit"), "a has no nebula");
        c.facility_allowed(&d, plant, 2).unwrap();
        // The mine keeps its role's default rule, written as a condition.
        let rule = d.logistics.as_ref().unwrap().facility_types[mine].placement.clone();
        assert!(rule.is_some(), "the default rule parsed");
        assert!(!c.placement_ok(&d, rule.as_ref(), 1), "b is not surveyed yet");
        c.logistics.surveyed[1] = true;
        assert!(c.placement_ok(&d, rule.as_ref(), 1));
        assert!(!c.placement_ok(&d, rule.as_ref(), 0), "a has no deposit");
        run(&mut c, &d, 2.0);
        c.build_facility(&d, mine, 1).unwrap();
        c.build_facility(&d, plant, 2).unwrap();
        run(&mut c, &d, 11.0);
        // Rockets need 4 plating each: 3 rockets = 12 plating = 60 iron, far more than the
        // plant's 12 units of room. It orders only what fits, and never holds more.
        c.manufacture(&d, 0, crate::campaign::Product::Hull(0), 3).unwrap();
        for _ in 0..200 {
            run(&mut c, &d, 1.0);
            let f = &c.logistics.facilities[1];
            assert!(total(&f.store) <= 12.0 + 1e-3, "plant store {:?}", f.store);
            assert!(c.facility_room(d.logistics.as_ref().unwrap(), 1) >= -1e-3, "nothing ordered beyond room");
            assert!(c.over_capacity(&d).is_empty());
        }
        assert_eq!(c.craft.len(), 3, "all three built, in small shipments: {:?}", c.logistics);
    }
}
