//! # Haulage: the ships that move the player's goods
//!
//! With `logistics.carriers` ([`crate::content::carriers`]) nothing the player owns moves from
//! star to star by itself. A transfer goes through four steps:
//!
//! 1. An [`Order`] says what is wanted where, and which place gives it ([`super::sources`]
//!    chooses that for jobs and facilities; the player for a transfer by hand).
//! 2. As soon as the place has the goods they are **packed**: taken out of its store, so that
//!    nobody else gets them. Between two places in one system that is all: they are handed over.
//! 3. A ship is found ([`Campaign::carrier_for`]): the player's own that can deliver soonest, or a
//!    hired one if that is sooner still. Automatic orders wait a while for company first, so that
//!    a ship does not fly for a single crate.
//! 4. The ship is a [`Convoy`], like those of a campaign without carriers: it can be ambushed and
//!    escorted in the same way. Own ships fly back afterwards.
//!
//! An own ship is only a home and a number ([`SupplyShip`]). While it is out there is a convoy
//! that carries its number, and that says all about where it is and what it does.

use super::logistics::{add, amount, send_convoy, total, Convoy, Dest, Leaving, Order, CRUMB};
use super::{distance, Campaign, Event, NoticeKind};
use crate::content::carriers::Carriers;
use crate::content::logistics::LogisticsDef;
use crate::content::strategy::StrategyDef;

/// Hours that a ship lies at a place where it cannot unload before it tries again, or before it
/// takes the goods elsewhere.
const LIES: f64 = 24.0;

/// Two arrivals (hours) nearer together than this count as equally soon.
pub(super) const SAME: f64 = 1.0;

/// Whose ship a convoy is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carrier {
    /// The player's own, by its [`SupplyShip::id`].
    Own(u32),
    Hired,
}

/// The kind of ship a player can ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Means {
    Own,
    Hired,
}

/// A supply ship of the player's.
#[derive(Debug, Clone, PartialEq)]
pub struct SupplyShip {
    /// It never changes, whatever other ships come and go.
    pub id: u32,
    /// The base or facility it is stationed at.
    pub home: Dest,
    /// The hour it can first fly.
    pub ready_at: f64,
}

/// What an own ship does now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShipState {
    /// Not delivered yet: hours to go.
    Building(f64),
    Idle,
    /// On its way without cargo, to fetch some or to go home.
    Empty(Dest),
    Carrying(Dest),
}

/// Why packed goods have not left.
#[derive(Debug, Clone, PartialEq)]
pub enum Hold {
    /// Nothing is packed for this way.
    Nothing,
    /// They wait for others that go the same way: hours at most.
    Company(f64),
    /// The place they are at is under attack.
    Attacked,
    /// One of the two places is a capital ship under way: its name.
    Sailing(String),
    /// No lane leads there: why.
    NoLane(String),
    /// Every own ship is out, or there is none, and none may be hired.
    NoShip,
    /// An own ship is there, but nothing for it to burn.
    NoFuel,
    /// Hiring costs more than there is.
    NoMoney(f64),
}

/// The way between two places.
#[derive(Debug, Clone, PartialEq)]
pub struct Way {
    /// The stars after the first, the goal last.
    pub route: Vec<[f32; 2]>,
    /// Its length, map units.
    pub units: f32,
    /// And light years.
    pub ly: f32,
}

/// The ship found for a load.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Found {
    /// Own ship `id`, which first flies `empty` map units to the goods.
    Own { id: u32, empty: f32 },
    /// A hired one, for a price. `no_fuel`: only because there is nothing for an own one to burn.
    Hired { price: f64, no_fuel: bool },
}

/// Orders that can share a ship: from the same place to the same place, on the same terms.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Lot {
    pub source: Dest,
    pub to: Dest,
    pub by_hand: bool,
    pub by: Option<Means>,
}

impl Lot {
    fn of(o: &Order) -> Lot {
        Lot { source: o.source, to: o.to, by_hand: o.by_hand, by: o.by }
    }

    /// Whether `o` belongs to it and no ship is coming for it yet.
    fn takes(&self, o: &Order) -> bool {
        o.packed && o.ship.is_none() && Lot::of(o) == *self
    }
}

/// What a transfer would cost and when it would be there, for the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Quote {
    pub ly: f32,
    pub hours: f64,
    /// `None`: within one system, at once and free.
    pub ship: Option<Found>,
    /// The fuel an own ship burns on the way.
    pub fuel: f32,
    /// How many ships it takes.
    pub ships: u32,
}

/// The carriers of a campaign that has them.
pub fn carriers(def: &StrategyDef) -> Option<(&LogisticsDef, &Carriers)> {
    let l = def.logistics.as_ref()?;
    Some((l, l.carriers.as_ref()?))
}

/// How fast a convoy flies, map units an hour.
pub(super) fn pace(l: &LogisticsDef, cv: &Convoy) -> f32 {
    match cv.owner {
        Some(_) => l.speed_of(&cv.owner),
        None => speed(l, cv.carrier),
    }
}

/// How fast a ship of the player's flies: their own, a hired one, or a convoy nobody pays for.
pub(super) fn speed(l: &LogisticsDef, carrier: Option<Carrier>) -> f32 {
    let k = l.carriers.as_ref();
    let own = match carrier {
        Some(Carrier::Own(_)) => k.and_then(|k| k.own.as_ref()).map(|x| x.speed),
        Some(Carrier::Hired) => k.and_then(|k| k.hired.as_ref()).map(|x| x.speed),
        None => None,
    };
    own.unwrap_or(l.convoy_speed)
}

/// How much one ship takes along.
fn capacity(k: &Carriers, found: Found) -> f32 {
    let (own, hired) = (k.own.as_ref().map(|x| x.capacity), k.hired.as_ref().map(|x| x.capacity));
    match found {
        Found::Own { .. } => own,
        Found::Hired { .. } => hired,
    }
    .unwrap_or(1.0)
}

/// Places.
impl Campaign {
    /// Where goods can be sent from and to: the bases and ships with a store, and the player's
    /// facilities. (Also those that cannot be used now: [`Campaign::may_send`] says why.)
    pub fn places(&self, def: &StrategyDef) -> Vec<Dest> {
        let bases = (0..self.bases.len()).filter(|&b| self.workplace(def, b)).map(Dest::Base);
        let own = (0..self.logistics.facilities.len()).filter(|&f| self.logistics.facilities[f].site.is_none());
        bases.chain(own.map(Dest::Facility)).collect()
    }

    /// What a place is called.
    pub fn place_name(&self, def: &StrategyDef, d: Dest) -> String {
        match (d, &def.logistics) {
            (Dest::Base(b), _) => self.bases[b].name.clone(),
            (Dest::Facility(f), Some(l)) => {
                format!("{} {}", self.systems[self.dest_system(d)].name, self.facility_title(l, f).to_lowercase())
            }
            (Dest::Facility(_), None) => String::new(),
        }
    }

    /// Whether a place is under attack now: nothing leaves it.
    fn attacked(&self, d: Dest) -> bool {
        match d {
            Dest::Facility(f) => self.logistics.facilities[f].raider.is_some_and(|id| self.besieging(id)),
            Dest::Base(b) => {
                let at = self.base_pos(b);
                self.contacts.iter().any(|c| c.target_base == Some(b) && distance(c.pos, at) < 1.0)
            }
        }
    }

    fn sailing(&self, d: Dest) -> bool {
        matches!(d, Dest::Base(b) if self.under_way(b))
    }

    /// The way ships take between two places, by charted lanes. The error says why there is none.
    pub(super) fn way(&self, def: &StrategyDef, from: Dest, to: Dest) -> Result<Way, String> {
        let (a, b) = (self.dest_system(from), self.dest_system(to));
        self.can_travel(def, a, b)?;
        let route = self.own_route(def, a, b);
        let units = super::lanes::length(self.systems[a].pos, route.iter().copied());
        Ok(Way { route, units, ly: units * def.map.unit_ly })
    }

    /// How far two places are apart by the lanes, light years (`None`: no way leads there).
    pub fn light_years(&self, def: &StrategyDef, [from, to]: [Dest; 2]) -> Option<f32> {
        self.way(def, from, to).ok().map(|w| w.ly)
    }

    /// Whether goods can be sent from one place to the other; if not, why not.
    pub fn may_send(&self, def: &StrategyDef, from: Dest, to: Dest) -> Result<(), String> {
        if from == to {
            return Err("choose another place to send it to".into());
        }
        for d in [from, to] {
            let ready = match d {
                Dest::Base(b) => self.bases[b].ready_at,
                Dest::Facility(f) => self.logistics.facilities[f].ready_at,
            };
            if ready > self.hours {
                return Err(format!("{} is still being built", self.place_name(def, d)));
            }
            if self.sailing(d) {
                return Err(format!("{} is under way: it must lie in a system", self.place_name(def, d)));
            }
        }
        self.can_travel(def, self.dest_system(from), self.dest_system(to))
    }

    /// How many whole units of `item` can be sent from a place.
    pub fn sendable(&self, def: &StrategyDef, from: Dest, item: usize) -> u32 {
        match from {
            Dest::Base(b) => self.on_hand(def, b, item),
            // (A hair over: 5 units that were dug as 3.3 and 1.7 are 5.)
            Dest::Facility(f) => {
                (amount(&self.logistics.facilities[f].store, &def.items[item].id) + 1e-3).floor() as u32
            }
        }
    }

    /// How much of `goods` lies at a place.
    pub(super) fn lies_at(&self, def: &StrategyDef, d: Dest, goods: &str) -> f32 {
        match d {
            Dest::Base(b) => self.goods_at(def, b, goods),
            Dest::Facility(f) => amount(&self.logistics.facilities[f].store, goods),
        }
    }

    /// Takes `n` of `goods` out of a place's store, which has them.
    fn take_from(&mut self, def: &StrategyDef, d: Dest, goods: &str, n: f32) {
        match d {
            Dest::Base(b) => self.use_goods(def, b, goods, n),
            Dest::Facility(f) => add(&mut self.logistics.facilities[f].store, goods, -n),
        }
    }

    /// Puts goods that were packed back where they came from.
    fn unpack(&mut self, o: &Order) {
        if !o.packed {
            return;
        }
        match (o.source, o.item) {
            (Dest::Base(b), Some(i)) => self.add_stock(b, i, o.amount.round() as u32),
            (Dest::Base(b), None) => add(&mut self.logistics.base_goods[b], &o.goods, o.amount),
            (Dest::Facility(f), _) => add(&mut self.logistics.facilities[f].store, &o.goods, o.amount),
        }
    }

    /// Unloads up to `n` of `goods` at a place and returns how much there was no room for.
    fn unload(&mut self, def: &StrategyDef, l: &LogisticsDef, to: Dest, goods: &str, n: f32) -> f32 {
        match to {
            Dest::Facility(f) => {
                let x = &mut self.logistics.facilities[f];
                let fits = (l.facility_types[x.ftype].storage - total(&x.store)).clamp(0.0, n);
                add(&mut x.store, goods, fits);
                n - fits
            }
            // (Raw materials and components take up no room at a base, however they come.)
            Dest::Base(b) if l.is_goods(goods) && self.bases[b].ship.is_none() => {
                add(&mut self.logistics.base_goods[b], goods, n);
                0.0
            }
            Dest::Base(b) => {
                let Some(i) = def.item(goods) else { return 0.0 };
                // Things come whole: what an ambush left of the last one is scrap.
                let whole = n.round() as u32;
                let size = def.items[i].size;
                let room = match size > 0.0 {
                    true => ((self.store_free(def, b) + 1e-3) / size).floor().max(0.0) as u32,
                    false => u32::MAX,
                };
                let fits = whole.min(room).min(self.free_cells(def, b, i).unwrap_or(u32::MAX));
                if fits > 0 {
                    self.add_stock(b, i, fits);
                }
                (whole - fits) as f32
            }
        }
    }

    /// The room that goods on their way to base `b`, or packed there, will take or may need again.
    pub(super) fn haul_size(&self, def: &StrategyDef, b: usize) -> f32 {
        let Some((l, _)) = carriers(def) else { return 0.0 };
        let here = Dest::Base(b);
        let takes_room = |goods: &str| !l.is_goods(goods) || self.bases[b].ship.is_some();
        let size = |(goods, n): (&str, f32)| def.item(goods).map_or(0.0, |i| def.items[i].size * n);
        let coming = self.logistics.convoys.iter().filter(|v| v.to == here).flat_map(|v| &v.cargo);
        let orders = self.logistics.orders.iter().filter(|o| o.packed && (o.to == here || o.source == here));
        let goods = coming.map(|(g, n)| (g.as_str(), *n)).chain(orders.map(|o| (o.goods.as_str(), o.amount)));
        goods.filter(|(g, _)| takes_room(g)).map(size).sum()
    }

    /// Prisoners on their way to base `b`: each needs a cell when it arrives.
    fn prisoners_coming(&self, def: &StrategyDef, b: usize) -> u32 {
        let here = Dest::Base(b);
        let held = |goods: &str| def.item(goods).is_some_and(|i| self.free_cells(def, b, i).is_some());
        let orders = self.logistics.orders.iter().filter(|o| o.packed && o.to == here && held(&o.goods));
        let convoys = self.logistics.convoys.iter().filter(|v| v.to == here).flat_map(|v| &v.cargo);
        let n: f32 = orders.map(|o| o.amount).chain(convoys.filter(|(g, _)| held(g)).map(|(_, n)| *n)).sum();
        n.round() as u32
    }

    /// The base (not a ship) nearest to a point, other than `not`.
    fn refuge(&self, at: [f32; 2], not: Dest) -> Option<usize> {
        let far = |b: &usize| distance(self.base_pos(*b), at);
        (0..self.bases.len())
            .filter(|&b| self.bases[b].ship.is_none() && Dest::Base(b) != not)
            .min_by(|a, b| far(a).total_cmp(&far(b)))
    }
}

/// Orders by hand.
impl Campaign {
    /// Sends items from one place to another. Between places in one system they are there at once;
    /// else they are packed, and a ship is found for them within the hour. `by`: the kind of ship
    /// the player wants. The error says why it cannot be.
    pub fn send(
        &mut self,
        def: &StrategyDef,
        [from, to]: [Dest; 2],
        item: usize,
        count: u32,
        by: Option<Means>,
    ) -> Result<(), String> {
        let (l, k) = carriers(def).ok_or("this campaign has no supply ships")?;
        self.may_send(def, from, to)?;
        if by == Some(Means::Own) && self.logistics.ships.is_empty() {
            return Err("you have no supply ship".into());
        }
        if by == Some(Means::Hired) && k.hired.is_none() {
            return Err("no ships are for hire".into());
        }
        let id = def.items[item].id.as_str();
        let goods = l.is_goods(id);
        let at = self.place_name(def, to);
        match to {
            Dest::Facility(_) if !goods => {
                return Err(format!("{at} keeps only raw materials and components"));
            }
            Dest::Facility(f) => {
                let room = self.facility_room(l, f).max(0.0);
                if count as f32 > room + 1e-3 {
                    return Err(format!("{at} has room for {:.0} more", room.floor()));
                }
            }
            Dest::Base(b) => {
                if let Some(free) = self.free_cells(def, b, item) {
                    if free.saturating_sub(self.prisoners_coming(def, b)) < count {
                        return Err(format!("no free cell at {at}"));
                    }
                }
                let takes_room = !goods || self.bases[b].ship.is_some();
                let size = def.items[item].size * count as f32;
                if takes_room && self.room(def, b).is_some_and(|room| size > room + 1e-3) {
                    return Err(format!("no room for that at {at}"));
                }
            }
        }
        if self.sendable(def, from, item) < count {
            return Err("not that many in store".into());
        }
        match from {
            Dest::Base(b) => _ = self.take_on_hand(def, b, item, count),
            Dest::Facility(f) => {
                let store = &mut self.logistics.facilities[f].store;
                // (What is floored to a whole number may be a hair less.)
                let n = (count as f32).min(amount(store, id));
                add(store, id, -n);
            }
        }
        if self.dest_system(from) == self.dest_system(to) {
            self.unload(def, l, to, id, count as f32);
            return Ok(());
        }
        self.logistics.orders.push(Order {
            since: self.hours,
            by_hand: true,
            packed: true,
            item: (!goods).then_some(item),
            by,
            ..Order::new(id, count as f32, to, from)
        });
        Ok(())
    }

    /// What sending `units` from one place to the other would take, as things stand.
    pub fn quote(
        &self,
        def: &StrategyDef,
        [from, to]: [Dest; 2],
        units: f32,
        by: Option<Means>,
    ) -> Result<Quote, String> {
        let (l, k) = carriers(def).ok_or("this campaign has no supply ships")?;
        self.may_send(def, from, to)?;
        if self.dest_system(from) == self.dest_system(to) {
            return Ok(Quote { ly: 0.0, hours: 0.0, ship: None, fuel: 0.0, ships: 0 });
        }
        let lot = Lot { source: from, to, by_hand: true, by };
        let (found, way) = self.carrier_for(def, l, k, &lot).map_err(|h| self.why_held(&h))?;
        Ok(Quote {
            ly: way.ly,
            hours: Self::trip_hours(l, found, &way),
            ship: Some(found),
            fuel: k.fuel_for(way.ly),
            ships: (units / capacity(k, found)).ceil().max(1.0) as u32,
        })
    }

    /// Cancels order `n`, which no ship has loaded yet: its goods go back into the store. One that
    /// a job or a facility gave is not given again to the same place for a while
    /// (`carriers.bundle.barred`), so that the next source gets its turn.
    pub fn cancel_order(&mut self, def: &StrategyDef, n: usize) -> Result<(), String> {
        let (_, k) = carriers(def).ok_or("this campaign has no supply ships")?;
        if n >= self.logistics.orders.len() {
            return Err("that has left already".into());
        }
        let o = self.logistics.orders.remove(n);
        self.unpack(&o);
        if !o.by_hand {
            let until = self.hours + k.barred as f64;
            self.logistics.barred.push(Barred { goods: o.goods, source: o.source, to: o.to, until });
        }
        Ok(())
    }

    /// Why packed goods wait, in words.
    pub fn why_held(&self, h: &Hold) -> String {
        match h {
            Hold::Nothing => "nothing to load".into(),
            Hold::Company(t) => format!("waits for more, {} at most", super::traffic::span(*t)),
            Hold::Attacked => "waits: under attack".into(),
            Hold::Sailing(name) => format!("waits: {name} is under way"),
            Hold::NoLane(why) => why.clone(),
            Hold::NoShip if self.logistics.ships.is_empty() => "waits: no supply ship, and none is hired".into(),
            Hold::NoShip => "waits: every supply ship is out".into(),
            Hold::NoFuel => "waits: no fuel for the supply ship".into(),
            Hold::NoMoney(price) => format!("waits: hiring a ship costs {price:.0}"),
        }
    }

    /// Switches between hiring ships for automatic orders and waiting for an own one.
    pub fn set_own_ships_only(&mut self, def: &StrategyDef, on: bool) -> Result<(), String> {
        let hired = carriers(def).and_then(|(_, k)| k.hired.as_ref());
        hired.ok_or("no ships are for hire")?;
        self.logistics.own_ships_only = on;
        Ok(())
    }
}

/// A place the player does not want an automatic order to be filled from.
#[derive(Debug, Clone, PartialEq)]
pub struct Barred {
    pub goods: String,
    pub source: Dest,
    pub to: Dest,
    /// The hour it is forgotten.
    pub until: f64,
}

/// Own ships.
impl Campaign {
    /// Buys a supply ship for a base or a facility.
    pub fn buy_supply_ship(&mut self, def: &StrategyDef, home: Dest) -> Result<(), String> {
        let own = carriers(def).and_then(|(_, k)| k.own.as_ref()).ok_or("no supply ships are for sale")?;
        if !self.places(def).contains(&home) || matches!(home, Dest::Base(b) if self.bases[b].ship.is_some()) {
            return Err("a supply ship is stationed at a base or a facility of yours".into());
        }
        if self.money < own.price as f64 {
            return Err(format!("a supply ship costs {:.0}; there is {:.0}", own.price, self.money));
        }
        self.money -= own.price as f64;
        self.this_month.spent += own.price as f64;
        let id = self.logistics.next_ship;
        self.logistics.next_ship += 1;
        self.logistics.ships.push(SupplyShip { id, home, ready_at: self.hours + own.delivery as f64 });
        self.log(format!("Supply ship bought for {}", self.place_name(def, home)));
        Ok(())
    }

    /// Sells supply ship `id`, which must be at home.
    pub fn sell_supply_ship(&mut self, def: &StrategyDef, id: u32) -> Result<(), String> {
        let own = carriers(def).and_then(|(_, k)| k.own.as_ref()).ok_or("this campaign has no supply ships")?;
        let n = self.logistics.ships.iter().position(|s| s.id == id).ok_or("no such ship")?;
        if self.ship_state(id) != Some(ShipState::Idle) {
            return Err("it must be at home to be sold".into());
        }
        self.logistics.ships.remove(n);
        self.money += (own.price * own.resale) as f64;
        self.log("Supply ship sold".into());
        Ok(())
    }

    /// The convoy that is own ship `id`, while it is out.
    fn trip_of(&self, id: u32) -> Option<&Convoy> {
        self.logistics.convoys.iter().find(|v| v.carrier == Some(Carrier::Own(id)))
    }

    /// What own ship `id` does.
    pub fn ship_state(&self, id: u32) -> Option<ShipState> {
        let s = self.logistics.ships.iter().find(|s| s.id == id)?;
        Some(match self.trip_of(id) {
            Some(v) if v.cargo.is_empty() => ShipState::Empty(v.to),
            Some(v) => ShipState::Carrying(v.to),
            None if s.ready_at > self.hours => ShipState::Building(s.ready_at - self.hours),
            None => ShipState::Idle,
        })
    }

    /// Hours until own ship `s` is at home and free.
    fn free_in(&self, def: &StrategyDef, l: &LogisticsDef, s: &SupplyShip) -> f64 {
        let speed = speed(l, Some(Carrier::Own(s.id)));
        let Some(v) = self.trip_of(s.id) else { return (s.ready_at - self.hours).max(0.0) };
        let ahead = super::lanes::length(v.pos, v.route.iter().copied());
        let back = self.way(def, v.to, s.home).map_or(0.0, |w| w.units);
        ((ahead + back) / speed) as f64 + v.waits.map_or(0.0, |t| (t - self.hours).max(0.0))
    }

    /// What the supply ships cost a month.
    pub(super) fn haulage_upkeep(&self, def: &StrategyDef) -> f32 {
        let own = carriers(def).and_then(|(_, k)| k.own.as_ref());
        own.map_or(0.0, |o| o.upkeep * self.logistics.ships.len() as f32)
    }

    /// Own ship `id` is lost: it is struck off the list.
    pub(super) fn carrier_lost(&mut self, carrier: Option<Carrier>) {
        if let Some(Carrier::Own(id)) = carrier {
            self.logistics.ships.retain(|s| s.id != id);
            // (Nothing waits for it any more.)
            self.logistics.orders.iter_mut().filter(|o| o.ship == Some(id)).for_each(|o| o.ship = None);
        }
    }
}

/// Finding a ship.
impl Campaign {
    /// Hours until a convoy is where it goes, if nothing stops it.
    pub fn convoy_hours(&self, l: &LogisticsDef, v: &Convoy) -> f64 {
        (super::lanes::length(v.pos, v.route.iter().copied()) / pace(l, v)) as f64
    }

    /// The store that gives an own ship the fuel for a trip: the one it loads at, else its home,
    /// else its goal. `None`: none of them has enough.
    fn fuel_from(&self, def: &StrategyDef, k: &Carriers, places: [Dest; 3], need: f32) -> Option<Dest> {
        let Some(fuel) = k.fuel.as_ref().filter(|_| need > 0.0) else { return Some(places[0]) };
        places.into_iter().find(|&d| self.lies_at(def, d, fuel) + 1e-3 >= need)
    }

    /// The ship for a lot: the own one that delivers soonest, or a hired one if that is there
    /// sooner, if there is no fuel, or if the player wants one.
    pub(super) fn carrier_for(
        &self,
        def: &StrategyDef,
        l: &LogisticsDef,
        k: &Carriers,
        lot: &Lot,
    ) -> Result<(Found, Way), Hold> {
        if self.attacked(lot.source) {
            return Err(Hold::Attacked);
        }
        if let Some(d) = [lot.source, lot.to].into_iter().find(|&d| self.sailing(d)) {
            return Err(Hold::Sailing(self.place_name(def, d)));
        }
        let way = self.way(def, lot.source, lot.to).map_err(Hold::NoLane)?;
        let may_hire = lot.by != Some(Means::Own) && (lot.by_hand || !self.logistics.own_ships_only);
        let hired = k.hire_price(way.ly).filter(|_| may_hire);
        // The idle own ships by how far they are from the goods.
        let idle = self.logistics.ships.iter().filter(|s| {
            lot.by != Some(Means::Hired)
                && self.ship_state(s.id) == Some(ShipState::Idle)
                && !self.logistics.orders.iter().any(|o| o.ship == Some(s.id))
        });
        let mut idle: Vec<(f32, &SupplyShip)> =
            idle.filter_map(|s| Some((self.way(def, s.home, lot.source).ok()?.units, s))).collect();
        idle.sort_by(|a, b| a.0.total_cmp(&b.0));
        let need = k.fuel_for(way.ly);
        let fuelled = idle.iter().find(|(_, s)| self.fuel_from(def, k, [lot.source, s.home, lot.to], need).is_some());
        let no_fuel = !idle.is_empty() && fuelled.is_none();
        let hired = hired.map(|price| Found::Hired { price, no_fuel });
        let own = fuelled.map(|(empty, s)| Found::Own { id: s.id, empty: *empty });
        let found = match (own, hired) {
            (Some(own), Some(hired)) => {
                let sooner = Self::trip_hours(l, own, &way) <= Self::trip_hours(l, hired, &way) + SAME;
                if sooner {
                    own
                } else {
                    hired
                }
            }
            (Some(one), None) | (None, Some(one)) => one,
            (None, None) if no_fuel => return Err(Hold::NoFuel),
            (None, None) => return Err(Hold::NoShip),
        };
        Ok((found, way))
    }

    /// Hours until a load is there with the ship `found`, its flight to the goods included.
    fn trip_hours(l: &LogisticsDef, found: Found, way: &Way) -> f64 {
        let (empty, carrier) = match found {
            Found::Own { id, empty } => (empty, Carrier::Own(id)),
            Found::Hired { .. } => (0.0, Carrier::Hired),
        };
        ((empty + way.units) / speed(l, Some(carrier))) as f64
    }

    /// Whether what is packed for a lot leaves now, or waits for more.
    fn full_enough(&self, k: &Carriers, lot: &Lot) -> Result<(), Hold> {
        let mine = || self.logistics.orders.iter().filter(|o| lot.takes(o));
        let load: f32 = mine().map(|o| o.amount).sum();
        if load <= CRUMB {
            return Err(Hold::Nothing);
        }
        let oldest = mine().map(|o| o.since).fold(f64::MAX, f64::min);
        let left = oldest + k.bundle_wait as f64 - self.hours;
        if lot.by_hand || load + 1e-3 >= Self::enough(k) || left <= 1e-6 {
            return Ok(());
        }
        Err(Hold::Company(left))
    }

    /// The load a ship does not wait with.
    fn enough(k: &Carriers) -> f32 {
        let most = k.own.as_ref().map(|x| x.capacity).or(k.hired.as_ref().map(|x| x.capacity));
        k.bundle_part * most.unwrap_or(0.0)
    }

    /// Why order `n` has not left. `None`: it is not packed yet, or a ship is on its way to it.
    pub fn held(&self, def: &StrategyDef, n: usize) -> Option<Hold> {
        let (l, k) = carriers(def)?;
        let o = self.logistics.orders.get(n).filter(|o| o.packed && o.ship.is_none())?;
        let lot = Lot::of(o);
        self.full_enough(k, &lot)
            .and_then(|()| self.carrier_for(def, l, k, &lot))
            .and_then(|(found, _)| self.can_pay(found))
            .err()
    }

    fn can_pay(&self, found: Found) -> Result<(), Hold> {
        match found {
            Found::Hired { price, .. } if self.money < price => Err(Hold::NoMoney(price)),
            _ => Ok(()),
        }
    }

    /// For the choice of a source: hours until `n` units ordered now, and ready in `ready` hours,
    /// would be brought from one place to the other, and the money that takes. `None`: they would
    /// not be brought at all.
    pub(super) fn haul_time(&self, def: &StrategyDef, [from, to]: [Dest; 2], n: f32, ready: f64) -> Option<(f64, f64)> {
        let (l, k) = carriers(def)?;
        if self.dest_system(from) == self.dest_system(to) {
            return (!self.attacked(from)).then_some((ready, 0.0));
        }
        let lot = Lot { source: from, to, by_hand: false, by: None };
        // Few goods wait for more, unless enough goes that way already.
        let queue = || self.logistics.orders.iter().filter(|o| !o.by_hand && o.source == from && o.to == to);
        let oldest = queue().map(|o| o.since).fold(self.hours, f64::min);
        let few = queue().map(|o| o.amount).sum::<f32>() + n + 1e-3 < Self::enough(k);
        let wait = if few { (oldest + k.bundle_wait as f64 - self.hours).max(0.0) } else { 0.0 };
        let leaves = ready.max(wait);
        match self.carrier_for(def, l, k, &lot) {
            Ok((found, way)) => {
                let ships = (n / capacity(k, found)).ceil().max(1.0) as f64;
                let price = if let Found::Hired { price, .. } = found { price * ships } else { 0.0 };
                Some((leaves + Self::trip_hours(l, found, &way), price))
            }
            // All are out: the first one back takes them.
            Err(Hold::NoShip) => {
                let way = self.way(def, from, to).ok()?;
                let back = |s: &SupplyShip| {
                    let empty = self.way(def, s.home, from).ok()?.units;
                    let trip = Self::trip_hours(l, Found::Own { id: s.id, empty }, &way);
                    Some(self.free_in(def, l, s).max(leaves) + trip)
                };
                self.logistics.ships.iter().filter_map(back).min_by(f64::total_cmp).map(|h| (h, 0.0))
            }
            Err(_) => None,
        }
    }
}

/// One slice: goods are packed where they are ready, handed over within a system, and loaded.
pub(super) fn dispatch(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, k: &Carriers, events: &mut Vec<Event>) {
    let now = c.hours;
    c.logistics.barred.retain(|b| b.until > now);
    pack(c, l);
    hand_over(c, def, l);
    let mut lots: Vec<Lot> = Vec::new();
    for lot in c.logistics.orders.iter().filter(|o| o.packed && o.ship.is_none()).map(Lot::of) {
        if !lots.contains(&lot) {
            lots.push(lot);
        }
    }
    for lot in lots {
        // (One ship after the other, until nothing is left or something is in the way.)
        while load(c, def, l, k, &lot, events).is_ok() {}
    }
}

/// Takes what is ordered out of the stores of the facilities, the oldest order first.
fn pack(c: &mut Campaign, l: &LogisticsDef) {
    let mut n = 0;
    while n < c.logistics.orders.len() {
        let o = &c.logistics.orders[n];
        let (Dest::Facility(f), false) = (o.source, o.packed) else {
            n += 1;
            continue;
        };
        let have = amount(&c.logistics.facilities[f].store, &o.goods);
        let mut take = o.amount;
        // What a mine will never have more of goes now; the rest finds another source. So does all
        // of it when the place can no longer work.
        if have < take && (c.dug_out(l, f, &o.goods) || !c.facility_works(l, f)) {
            take = have;
            if have <= CRUMB {
                c.logistics.orders.remove(n);
                continue;
            }
        }
        if have + 1e-4 >= take {
            let goods = o.goods.clone();
            add(&mut c.logistics.facilities[f].store, &goods, -take);
            let o = &mut c.logistics.orders[n];
            (o.amount, o.packed) = (take, true);
        }
        n += 1;
    }
}

/// Between two places in one system no ship is needed.
fn hand_over(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef) {
    let mut n = 0;
    while n < c.logistics.orders.len() {
        let o = &c.logistics.orders[n];
        let near = o.packed
            && o.ship.is_none()
            && c.dest_system(o.source) == c.dest_system(o.to)
            && !c.sailing(o.source)
            && !c.sailing(o.to);
        if !near || c.attacked(o.source) {
            n += 1;
            continue;
        }
        let (goods, to, all) = (o.goods.clone(), o.to, o.amount);
        let left = c.unload(def, l, to, &goods, all);
        c.logistics.stats.delivered += all - left;
        c.logistics.stats.shipped += all - left;
        if left > CRUMB {
            c.logistics.orders[n].amount = left;
            n += 1;
        } else {
            c.logistics.orders.remove(n);
        }
    }
}

/// Finds one ship for a lot and loads it, or sends it to fetch the goods.
fn load(
    c: &mut Campaign,
    def: &StrategyDef,
    l: &LogisticsDef,
    k: &Carriers,
    lot: &Lot,
    events: &mut Vec<Event>,
) -> Result<(), Hold> {
    c.full_enough(k, lot)?;
    let (found, way) = c.carrier_for(def, l, k, lot)?;
    c.can_pay(found)?;
    let most = capacity(k, found);
    let id = match found {
        Found::Hired { price, .. } => {
            c.money -= price;
            c.this_month.spent += price;
            c.logistics.stats.trips_hired += 1;
            c.logistics.stats.hire += price;
            let cargo = take_cargo(c, |o| lot.takes(o), most);
            let text = format!("Ship hired for {}: {price:.0}", listed(l, def, &cargo));
            c.log(text);
            let at = c.systems[c.dest_system(lot.source)].pos;
            let v = Leaving { cargo, to: lot.to, at, route: way.route, carrier: Some(Carrier::Hired) };
            send_convoy(c, def, l, v);
            return Ok(());
        }
        Found::Own { id, .. } => id,
    };
    // The goods are kept for this ship.
    let mut room = most;
    let mut n = 0;
    while n < c.logistics.orders.len() && room > CRUMB {
        if lot.takes(&c.logistics.orders[n]) {
            let o = &mut c.logistics.orders[n];
            if o.amount > room + 1e-3 {
                let rest = Order { amount: o.amount - room, ..o.clone() };
                o.amount = room;
                c.logistics.orders.insert(n + 1, rest);
            }
            let o = &mut c.logistics.orders[n];
            o.ship = Some(id);
            room -= o.amount;
        }
        n += 1;
    }
    let home = c.logistics.ships.iter().find(|s| s.id == id).map(|s| s.home).ok_or(Hold::NoShip)?;
    let at = c.systems[c.dest_system(home)].pos;
    next_trip(c, def, l, id, at, events);
    Ok(())
}

/// Takes up to `most` units out of the orders that `mine` picks, the oldest first.
fn take_cargo(c: &mut Campaign, mine: impl Fn(&Order) -> bool, most: f32) -> Vec<(String, f32)> {
    let (mut cargo, mut room) = (Vec::new(), most);
    for o in c.logistics.orders.iter_mut().filter(|o| mine(o)) {
        let n = o.amount.min(room);
        add(&mut cargo, &o.goods, n);
        o.amount -= n;
        room -= n;
    }
    c.logistics.orders.retain(|o| o.amount > 1e-4);
    cargo
}

/// A cargo in words: `40 Iron, 2 Blaster`.
pub fn listed(l: &LogisticsDef, def: &StrategyDef, cargo: &[(String, f32)]) -> String {
    let name = |g: &str| match (l.is_goods(g), def.item(g)) {
        (false, Some(i)) => def.items[i].name.clone(),
        _ => l.goods_name(g),
    };
    cargo.iter().map(|(g, n)| format!("{n:.0} {}", name(g))).collect::<Vec<_>>().join(", ")
}

/// What own ship `id`, at the star at `at`, does next: it loads what is kept for it, flies to where
/// that is, or goes home.
fn next_trip(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, id: u32, at: [f32; 2], events: &mut Vec<Event>) {
    let Some(k) = &l.carriers else { return };
    let Some(home) = c.logistics.ships.iter().find(|s| s.id == id).map(|s| s.home) else { return };
    let here = c.nearest_system(at);
    // (A flight without cargo: nobody lies in wait for that.)
    let empty = |c: &mut Campaign, to: Dest, waits: Option<f64>| {
        let mut route = c.own_route(def, here, c.dest_system(to));
        if waits.is_some() {
            route.clear();
        }
        c.logistics.convoys.push(Convoy {
            cargo: Vec::new(),
            to,
            pos: at,
            route,
            vessels: 1,
            ambush_in: None,
            held: false,
            escorted: false,
            condition: 1.0,
            raider: None,
            owner: None,
            errand: None,
            carrier: Some(Carrier::Own(id)),
            waits,
        });
    };
    if let Some(lot) = c.logistics.orders.iter().find(|o| o.ship == Some(id)).map(Lot::of) {
        if c.dest_system(lot.source) != here {
            return empty(c, lot.source, None);
        }
        if c.attacked(lot.source) || c.sailing(lot.source) || c.sailing(lot.to) {
            let later = c.hours + 1.0;
            return empty(c, lot.source, Some(later));
        }
        let way = c.way(def, lot.source, lot.to);
        let need = way.as_ref().map_or(0.0, |w| k.fuel_for(w.ly));
        if let (Ok(way), Some(d)) = (way, c.fuel_from(def, k, [lot.source, home, lot.to], need)) {
            if let Some(fuel) = k.fuel.as_ref().filter(|_| need > 0.0) {
                let n = need.min(c.lies_at(def, d, fuel));
                c.take_from(def, d, fuel, n);
                c.logistics.stats.fuel += n;
            }
            let cargo = take_cargo(c, |o| o.ship == Some(id) && Lot::of(o) == lot, f32::MAX);
            c.logistics.stats.trips_own += 1;
            let v = Leaving { cargo, to: lot.to, at, route: way.route, carrier: Some(Carrier::Own(id)) };
            return send_convoy(c, def, l, v);
        }
        // The fuel has gone to somebody else meanwhile: the goods need another ship.
        c.logistics.orders.iter_mut().filter(|o| o.ship == Some(id)).for_each(|o| o.ship = None);
        c.notice("A supply ship found no fuel and goes home empty".into(), NoticeKind::Other, events);
    }
    if c.dest_system(home) != here {
        empty(c, home, None);
    }
}

/// Points convoys whose goal has moved (their base or facility is lost) at the new one.
pub(super) fn reroute(c: &mut Campaign, def: &StrategyDef, _: &LogisticsDef) {
    for v in 0..c.logistics.convoys.len() {
        let cv = &c.logistics.convoys[v];
        // (A capital ship is not followed: they fly to where it lay.)
        if cv.held
            || cv.vessels == 0
            || !c.bound_for_player(cv)
            || matches!(cv.to, Dest::Base(b) if c.bases[b].ship.is_some())
        {
            continue;
        }
        let goal = c.systems[c.dest_system(cv.to)].pos;
        if distance(cv.route.last().copied().unwrap_or(cv.pos), goal) > 1.0 {
            let mut route = c.course(def, false, cv.pos, goal);
            route.push(goal);
            let cv = &mut c.logistics.convoys[v];
            (cv.route, cv.waits) = (route, None);
        }
    }
}

/// Convoy `cv` has reached the end of its way.
pub(super) fn arrive(c: &mut Campaign, def: &StrategyDef, l: &LogisticsDef, mut cv: Convoy, events: &mut Vec<Event>) {
    // Raiders have left nothing of it.
    if cv.vessels == 0 {
        c.carrier_lost(cv.carrier);
        return;
    }
    if !matches!(cv.carrier, Some(Carrier::Own(_))) {
        let share = cv.vessels as f32 / l.vessels as f32;
        cv.cargo.iter_mut().for_each(|(_, n)| *n *= share);
        cv.vessels = l.vessels;
    }
    let at_sea = matches!(cv.to, Dest::Base(b) if c.under_way(b) || distance(c.base_pos(b), cv.pos) > 1.0);
    if at_sea && !cv.cargo.is_empty() {
        let name = c.place_name(def, cv.to);
        // It waits a day for the ship it was to meet, and then goes to the nearest base.
        match (cv.waits, c.refuge(cv.pos, cv.to)) {
            (Some(_), Some(b)) => (cv.to, cv.waits) = (Dest::Base(b), None),
            _ => {
                let text =
                    format!("{name} has sailed: goods for it wait at {}", c.systems[c.nearest_system(cv.pos)].name);
                if cv.waits.is_none() {
                    c.notice(text, NoticeKind::Delivery, events);
                }
                cv.waits = Some(c.hours + LIES);
            }
        }
        c.logistics.convoys.push(cv);
        return;
    }
    let mut left = Vec::new();
    for (goods, n) in std::mem::take(&mut cv.cargo) {
        let rest = c.unload(def, l, cv.to, &goods, n);
        if cv.owner.is_none() {
            c.logistics.stats.delivered += n - rest;
        }
        if n - rest > CRUMB {
            let text =
                format!("{}: {} arrived", c.place_name(def, cv.to), listed(l, def, &[(goods.clone(), n - rest)]));
            c.log(text);
        }
        if rest > CRUMB {
            left.push((goods, rest));
        }
    }
    if !left.is_empty() {
        if cv.waits.is_none() {
            let text = format!("{}: no room for {}; it waits aboard", c.place_name(def, cv.to), listed(l, def, &left));
            c.notice(text, NoticeKind::Delivery, events);
        }
        (cv.cargo, cv.waits) = (left, Some(c.hours + LIES));
        c.logistics.convoys.push(cv);
        return;
    }
    if let Some(Carrier::Own(id)) = cv.carrier {
        next_trip(c, def, l, id, cv.pos, events);
    }
}

/// Places that are lost.
impl Campaign {
    /// Whether a convoy brings something to a place of the player's (or is their ship flying
    /// empty), and not to a company's or about the business of the science stations.
    pub fn bound_for_player(&self, cv: &Convoy) -> bool {
        let theirs = matches!(cv.to, Dest::Facility(f) if self.logistics.facilities[f].site.is_some());
        cv.errand.is_none() && !theirs
    }

    /// The place `d` is about to be struck off its list. Ships bound for it make for the nearest
    /// base, those at home there move to it, and what was packed for it goes back.
    pub(super) fn haulage_loses(&mut self, d: Dest) {
        // (Orders that are not packed are the caller's affair: a campaign without carriers has them too.)
        let theirs = |o: &Order| o.packed && o.to == d && o.source != d;
        let waiting: Vec<Order> = self.logistics.orders.iter().filter(|o| theirs(o)).cloned().collect();
        self.logistics.orders.retain(|o| !theirs(o));
        waiting.iter().for_each(|o| self.unpack(o));
        if self.logistics.orders.iter().any(|o| o.source == d && o.by_hand) {
            self.log("A transfer is lost with the place it was to leave from".into());
        }
        self.logistics.orders.retain(|o| o.source != d);
        self.logistics.barred.retain(|b| b.source != d && b.to != d);
        for v in 0..self.logistics.convoys.len() {
            let cv = &self.logistics.convoys[v];
            let bought = cv.owner.is_some() && matches!(d, Dest::Facility(_)) && self.bound_for_player(cv);
            if cv.to == d && (cv.carrier.is_some() || bought) {
                if let Some(b) = self.refuge(cv.pos, d) {
                    self.logistics.convoys[v].to = Dest::Base(b);
                }
            }
        }
        let at = match d {
            Dest::Base(b) => self.base_pos(b),
            Dest::Facility(f) => self.systems[self.logistics.facilities[f].system].pos,
        };
        let refuge = self.refuge(at, d);
        if let (Dest::Facility(_), Some(b)) = (d, refuge) {
            self.logistics.imports.iter_mut().filter(|m| m.to == d).for_each(|m| m.to = Dest::Base(b));
        }
        for n in 0..self.logistics.ships.len() {
            let s = &self.logistics.ships[n];
            let (Some(b), true) = (refuge, s.home == d) else { continue };
            let (id, idle) = (s.id, self.ship_state(s.id) == Some(ShipState::Idle));
            self.logistics.ships[n].home = Dest::Base(b);
            if idle {
                // (Its route is worked out in the next slice: `reroute`.)
                self.logistics.convoys.push(Convoy {
                    cargo: Vec::new(),
                    to: Dest::Base(b),
                    pos: at,
                    route: Vec::new(),
                    vessels: 1,
                    ambush_in: None,
                    held: false,
                    escorted: false,
                    condition: 1.0,
                    raider: None,
                    owner: None,
                    errand: None,
                    carrier: Some(Carrier::Own(id)),
                    waits: None,
                });
            }
        }
        self.logistics.ships.retain(|s| s.home != d);
    }

    /// The goods packed at base `b`, which is given up, not lost: back into its store.
    pub(super) fn unpack_all(&mut self, b: usize) {
        let d = Dest::Base(b);
        let (mine, rest) = std::mem::take(&mut self.logistics.orders).into_iter().partition(|o: &Order| o.source == d);
        self.logistics.orders = rest;
        let mine: Vec<Order> = mine;
        mine.iter().for_each(|o| self.unpack(o));
    }
}

#[cfg(test)]
#[path = "haulage/tests.rs"]
mod tests;
