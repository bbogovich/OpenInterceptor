//! # Capital ships: bases that move
//!
//! A capital ship is a [`Base`] with a [`ShipState`]: its base type has a `capital:` block
//! (see `content::strategy::capital`). Its hangar, store, module slots, sensors and hull
//! are the base's own; this module adds what a base cannot do:
//!
//! * **Buying one.** Few are on offer. Buying the last leaves nothing to buy until the next
//!   has been built and has arrived ([`Offer`]).
//! * **Sailing.** [`Campaign::sail`] sends it to another system, along the lanes on a lane
//!   map. Under way it is at a map point between systems and holds none of them.
//! * **Fitting.** It makes nothing itself. A base builds a module as a **part**
//!   ([`Campaign::build_part`]) and hands it over while the ship lies in the same system
//!   ([`Campaign::fit_part`]). Stores change hands the same way ([`Campaign::load`]).
//! * **Fighters** are bought at a base and then stationed aboard
//!   ([`Campaign::station_craft`]); they fly over on their own.
//! * **Being lost.** A strike wrecks the ship's modules one by one and only then the hull;
//!   at zero the ship is gone, with everything in it ([`Campaign::lose_ship`]).
//!
//! Rust note: whether a base is a ship is an `Option` in it, not a second list. Every index
//! into `bases` (a craft's home, a raid's target) then means a ship just as well, and the
//! compiler makes each use of the ship's own data handle the case that there is none.

use super::{distance, travel, Base, Campaign, Event, ModuleInst, NoticeKind, PilotState};
use crate::content::mission::ShipInBattle;
use crate::content::strategy::{CapitalDef, StrategyDef, Travel};
use crate::mission::ShipReport;

/// What a capital ship has been told to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Duty {
    /// Lie in its system, and hold it if its type can.
    #[default]
    Station,
    /// Join the battles near it: convoys in reach, and fights in its system.
    Escort,
}

/// Where a capital ship is. `Base::system` is the system it lies in or last left.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShipState {
    pub pos: [f32; 2],
    /// Map points still to pass, the last one its destination; empty: it lies in a system.
    pub route: Vec<[f32; 2]>,
    pub duty: Duty,
}

/// What can be bought of one capital type.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Offer {
    pub count: u32,
    /// Campaign hour the next one arrives; `None`: none is on its way.
    pub next_at: Option<f64>,
}

impl Campaign {
    /// The `capital:` block of base `b`'s type, when `b` is a ship.
    pub fn capital<'a>(&self, def: &'a StrategyDef, b: usize) -> Option<&'a CapitalDef> {
        let base = self.bases.get(b)?;
        base.ship.as_ref().and(def.base_types[base.base_type].capital.as_ref())
    }

    /// Whether there is anything to do at base `b`: a base on a planet always, a capital ship
    /// only if it can hold craft, stores or modules. (The MacArthur of `interceptor` cannot:
    /// she only waits for her mission.)
    pub fn workplace(&self, def: &StrategyDef, b: usize) -> bool {
        self.bases.get(b).is_some_and(|base| {
            let bt = &def.base_types[base.base_type];
            base.ship.is_none() || bt.hangar > 0.0 || bt.storage > 0.0 || !bt.limits.is_empty()
        })
    }

    /// The next base after `from` to work at, `by` steps on (negative: back), round and
    /// round; `from` itself if there is no other.
    pub fn next_workplace(&self, def: &StrategyDef, from: usize, by: i32) -> usize {
        let all: Vec<usize> = (0..self.bases.len()).filter(|&b| self.workplace(def, b)).collect();
        let at = all.iter().position(|&b| b == from).unwrap_or(0) as i32;
        all.get((at + by).rem_euclid(all.len().max(1) as i32) as usize).copied().unwrap_or(from)
    }

    /// Where base `b` is on the map.
    pub fn base_pos(&self, b: usize) -> [f32; 2] {
        let base = &self.bases[b];
        base.ship.as_ref().map_or(self.systems[base.system].pos, |s| s.pos)
    }

    /// Base `b` is a ship between systems.
    pub fn under_way(&self, b: usize) -> bool {
        self.bases[b].ship.as_ref().is_some_and(|s| !s.route.is_empty())
    }

    /// Base `b` keeps its system for the player: a base always, a ship while it lies there
    /// in commission, if its type `claims`.
    pub fn holds_system(&self, def: &StrategyDef, b: usize) -> bool {
        match self.capital(def, b) {
            Some(cap) => cap.claims && !self.under_way(b) && self.bases[b].ready_at <= self.hours,
            None => self.bases[b].ship.is_none(),
        }
    }

    /// The player's bases that stay where they were built.
    pub fn fixed_bases(&self) -> usize {
        self.bases.iter().filter(|b| b.ship.is_none()).count()
    }

    // --- Buying ---------------------------------------------------------------------

    /// What a base type costs now: a capital ship's share of a base's price, else as
    /// [`Campaign::base_price`] has it.
    pub fn ship_price(&mut self, def: &StrategyDef, base_type: usize) -> f64 {
        let bt = &def.base_types[base_type];
        match bt.capital.as_ref().and_then(|c| Some((def.base_type(c.price_of.as_deref()?)?, c.price_share))) {
            Some((of, share)) => self.base_price(def, of) * share as f64,
            None => self.base_price(def, base_type),
        }
    }

    /// The offers a new campaign begins with, one per base type.
    pub(super) fn first_offers(def: &StrategyDef) -> Vec<Offer> {
        let count = |c: &Option<CapitalDef>| c.as_ref().map_or(0, |c| c.stock);
        def.base_types.iter().map(|t| Offer { count: count(&t.capital), next_at: None }).collect()
    }

    /// Buys a capital ship; it comes to base `at`'s system after its type's `build_time`.
    pub fn buy_ship(&mut self, def: &StrategyDef, base_type: usize, at: usize) -> Result<(), String> {
        let bt = def.base_types.get(base_type).ok_or("no such ship")?;
        let cap = bt.capital.as_ref().ok_or_else(|| format!("{} is not a ship", bt.name))?;
        if !self.available(def, &format!("base_types.{}", bt.id)) {
            return Err(format!("{} is not available yet", bt.name));
        }
        if !self.earth_open(def) {
            return Err("no ship comes from Earth any more".into());
        }
        let home = self.bases.get(at).filter(|b| b.ship.is_none()).ok_or("a new ship is delivered to a base")?;
        let system = home.system;
        let offer = self.offers.get(base_type).copied().unwrap_or_default();
        if offer.count == 0 {
            return Err(match offer.next_at {
                Some(t) => format!("none to be had: the next arrives in {:.0} days", ((t - self.hours) / 24.0).ceil()),
                None => format!("no {} is to be had", bt.name),
            });
        }
        if self.bases.iter().filter(|b| b.base_type == base_type).count() as u32 >= bt.max_bases {
            return Err(format!("at most {} of {}", bt.max_bases, bt.name));
        }
        let price = self.ship_price(def, base_type);
        if self.money < price {
            return Err(format!("{} costs {price:.0}; there is {:.0}", bt.name, self.money));
        }
        self.money -= price;
        self.offers[base_type] =
            Offer { count: offer.count - 1, next_at: offer.next_at.or(Some(self.hours + cap.restock as f64)) };
        let ready_at = self.hours + bt.build_time as f64;
        let name = self.commission(def, base_type, system, ready_at);
        self.log(format!("{name} ({}) ordered for {price:.0}", bt.name));
        Ok(())
    }

    /// Puts a new ship of a type at a system, in commission from `ready_at` on; its name.
    pub(super) fn commission(&mut self, def: &StrategyDef, base_type: usize, system: usize, ready_at: f64) -> String {
        let bt = &def.base_types[base_type];
        let mut names = bt.capital.iter().flat_map(|c| &c.names);
        let taken = |n: &str| self.bases.iter().any(|b| b.name == n);
        let name = names.find(|n| !taken(n)).cloned().unwrap_or_else(|| {
            // One more than there are bases always leaves a number free.
            let free = (1..=self.bases.len() + 1).map(|k| format!("{} {k}", bt.name)).find(|n| !taken(n));
            free.unwrap_or_else(|| bt.name.clone())
        });
        let modules = self.template_modules(def, base_type);
        self.bases.push(Base {
            name: name.clone(),
            base_type,
            system,
            modules: modules
                .into_iter()
                .map(|module| ModuleInst { module, ready_at, wrecked: false, slot: None, upgrade: None })
                .collect(),
            parts: Vec::new(),
            slots: Vec::new(),
            studies: Vec::new(),
            jobs: Vec::new(),
            stock: Vec::new(),
            ready_at,
            hull: bt.hull,
            ship: Some(ShipState { pos: self.systems[system].pos, ..Default::default() }),
        });
        name
    }

    /// A ship of a type joins the player for nothing (an event's `deliver`), in commission at
    /// once at the first base. Does nothing when there is one already or no base to come to.
    pub(super) fn deliver_ship(&mut self, def: &StrategyDef, base_type: usize) {
        let Some(home) = self.bases.iter().find(|b| b.ship.is_none()).map(|b| b.system) else { return };
        if self.fleet_of(base_type) == 0 {
            let name = self.commission(def, base_type, home, self.hours);
            self.log(format!("{name} has arrived at {}", self.systems[home].name));
        }
    }

    /// How many capital ships of a type the player has.
    pub fn fleet_of(&self, base_type: usize) -> usize {
        self.bases.iter().filter(|b| b.base_type == base_type && b.ship.is_some()).count()
    }

    /// Raids may go for base `b`.
    pub(super) fn can_be_raided(&self, def: &StrategyDef, b: usize) -> bool {
        match self.capital(def, b) {
            Some(cap) => !cap.safe && !self.under_way(b) && self.bases[b].ready_at <= self.hours && !self.is_adrift(b),
            None => true,
        }
    }

    /// New ships come on offer as they arrive.
    pub(super) fn restock_ships(&mut self, def: &StrategyDef, events: &mut Vec<Event>) {
        for (t, bt) in def.base_types.iter().enumerate() {
            let (Some(cap), Some(offer)) = (bt.capital.as_ref(), self.offers.get_mut(t)) else { continue };
            if offer.next_at.is_none_or(|at| at > self.hours) {
                continue;
            }
            offer.count += 1;
            // One is built at a time: the next is begun while fewer than at the start wait.
            offer.next_at = (offer.count < cap.stock).then_some(self.hours + cap.restock as f64);
            let text = format!("A new {} is ready for sale", bt.name);
            self.log(text.clone());
            events.push(Event::Notice(text, NoticeKind::Delivery));
        }
    }

    // --- Sailing --------------------------------------------------------------------

    /// Sends ship `b` to `system`.
    pub fn sail(&mut self, def: &StrategyDef, b: usize, system: usize) -> Result<(), String> {
        let pos = self.base_pos_checked(b)?;
        if self.bases[b].ready_at > self.hours {
            return Err(format!("{} has not arrived yet", self.bases[b].name));
        }
        let dest = self.systems.get(system).filter(|s| !s.hidden).ok_or("no such system")?.pos;
        if self.offscreen.iter().any(|o| self.contacts.iter().any(|c| c.id == o.contact && c.target_base == Some(b))) {
            return Err(format!("{} is in battle", self.bases[b].name));
        }
        if self.is_adrift(b) {
            return Err(format!("{} has no engines: somebody has to go and get her", self.bases[b].name));
        }
        let mut route = Vec::new();
        if def.map.travel == Travel::Lanes {
            // From between systems, by way of the nearest one.
            let from = self.nearest_system(pos);
            self.can_travel(def, from, system)?;
            if self.systems[from].pos != pos {
                route.push(self.systems[from].pos);
            }
            route.extend(self.own_route(def, from, system));
        } else if pos != dest {
            route.push(dest);
        }
        if let Some(ship) = self.bases[b].ship.as_mut() {
            ship.route = route;
        }
        Ok(())
    }

    fn base_pos_checked(&self, b: usize) -> Result<[f32; 2], String> {
        match self.bases.get(b) {
            Some(x) if x.ship.is_some() => Ok(self.base_pos(b)),
            Some(x) => Err(format!("{} is not a ship", x.name)),
            None => Err("no such ship".into()),
        }
    }

    /// Hours until ship `b` arrives, when it is under way.
    pub fn voyage(&self, def: &StrategyDef, b: usize) -> Option<f32> {
        let (cap, ship) = (self.capital(def, b)?, self.bases[b].ship.as_ref()?);
        let mut at = ship.pos;
        let length: f32 = ship.route.iter().map(|p| distance(std::mem::replace(&mut at, *p), *p)).sum();
        (!ship.route.is_empty()).then_some(length / cap.speed)
    }

    /// Puts ship `b` on a duty.
    pub fn set_duty(&mut self, def: &StrategyDef, b: usize, duty: Duty) -> Result<(), String> {
        let cap = self.capital(def, b).ok_or("no such ship")?;
        if duty == Duty::Escort && !cap.escort {
            return Err(format!("{} does not do escort duty", self.bases[b].name));
        }
        if let Some(ship) = self.bases[b].ship.as_mut() {
            ship.duty = duty;
        }
        Ok(())
    }

    /// Moves the ships under way.
    pub(super) fn move_ships(&mut self, def: &StrategyDef, dt: f64, events: &mut Vec<Event>) {
        for b in 0..self.bases.len() {
            let Some(speed) = self.capital(def, b).map(|c| c.speed) else { continue };
            let Some(ship) = self.bases[b].ship.as_mut().filter(|s| !s.route.is_empty()) else { continue };
            if travel(&mut ship.pos, ship.route[0], speed * dt as f32) {
                let at = ship.route.remove(0);
                let done = ship.route.is_empty();
                self.bases[b].system = self.nearest_system(at);
                if done {
                    let text =
                        format!("{} has reached {}", self.bases[b].name, self.systems[self.bases[b].system].name);
                    self.log(text.clone());
                    events.push(Event::Notice(text, NoticeKind::Delivery));
                }
            }
        }
    }

    // --- Fitting out ----------------------------------------------------------------

    /// Bases `a` and `b` lie in the same system, one of them a ship: they can hand things
    /// to each other.
    pub fn alongside(&self, a: usize, b: usize) -> bool {
        let (Some(x), Some(y)) = (self.bases.get(a), self.bases.get(b)) else { return false };
        a != b
            && x.system == y.system
            && (x.ship.is_some() || y.ship.is_some())
            && !self.under_way(a)
            && !self.under_way(b)
            && x.ready_at <= self.hours
            && y.ready_at <= self.hours
    }

    /// Orders a module built at a base as a part for a capital ship (paid now). It fills no
    /// slot of the base and does nothing until it is fitted.
    pub fn build_part(&mut self, def: &StrategyDef, base: usize, module: usize) -> Result<(), String> {
        let b = self.bases.get(base).ok_or("no such base")?;
        if b.ship.is_some() {
            return Err("a ship builds nothing: order it at a base".into());
        }
        let start = self.hours.max(b.ready_at);
        let m = &def.modules[module];
        let fits = |t: &crate::content::strategy::BaseType| t.capital.is_some() && t.limit(&m.group) > 0;
        if !def.base_types.iter().any(fits) {
            return Err(format!("no ship carries {}", m.name));
        }
        if !self.available(def, &format!("modules.{}", m.id)) {
            return Err(format!("{} is not available yet", m.name));
        }
        if self.money < m.cost as f64 {
            return Err(format!("{} costs {:.0}; there is {:.0}", m.name, m.cost, self.money));
        }
        self.money -= m.cost as f64;
        let ready_at = start + m.build_time as f64;
        self.bases[base].parts.push(ModuleInst { module, ready_at, wrecked: false, slot: None, upgrade: None });
        Ok(())
    }

    /// Fits base `base`'s part `part` to `ship`, which must lie in the base's system. A
    /// wreck of the same group makes way for it when the ship has no slot free.
    pub fn fit_part(&mut self, def: &StrategyDef, base: usize, part: usize, ship: usize) -> Result<(), String> {
        let p = self.bases.get(base).and_then(|b| b.parts.get(part)).ok_or("no such module")?.clone();
        let m = &def.modules[p.module];
        if p.ready_at > self.hours {
            return Err(format!("{} is still being built", m.name));
        }
        let to = self.bases.get(ship).filter(|b| b.ship.is_some()).ok_or("choose a ship to fit it to")?;
        if !self.alongside(base, ship) {
            return Err(format!("{} must lie at {}", to.name, self.systems[self.bases[base].system].name));
        }
        let limit = def.base_types[to.base_type].limit(&m.group);
        if limit == 0 {
            return Err(format!("{} has no place for {}", to.name, m.name));
        }
        let same: Vec<usize> =
            (0..to.modules.len()).filter(|&k| def.modules[to.modules[k].module].group == m.group).collect();
        if same.len() as u32 >= limit {
            let wreck = same.into_iter().find(|&k| to.modules[k].wrecked);
            let k = wreck.ok_or_else(|| format!("{} has no {} slot free ({limit})", to.name, m.group))?;
            self.bases[ship].modules.remove(k);
        } else if def.base_types[to.base_type].view.as_ref().is_some_and(|v| !v.has_room(&def.modules, &to.modules, m))
        {
            return Err(format!("{} has no free attachment point for {}", to.name, m.name));
        }
        self.bases[base].parts.remove(part);
        let text = format!("{}: {} fitted", self.bases[ship].name, m.name);
        // (Where it stood belongs to the base that made it.)
        self.bases[ship].modules.push(ModuleInst { slot: None, ..p });
        self.log(text);
        Ok(())
    }

    /// Moves items between a ship and the base (or ship) it lies alongside, at once.
    pub fn load(&mut self, def: &StrategyDef, from: usize, to: usize, item: usize, count: u32) -> Result<(), String> {
        if !self.alongside(from, to) {
            return Err("they must lie in the same system".into());
        }
        if self.room(def, to).is_some_and(|room| def.items[item].size * count as f32 > room + 1e-3) {
            return Err(format!("no room for that aboard {}", self.bases[to].name));
        }
        if !self.take_on_hand(def, from, item, count) {
            return Err("not that many in store".into());
        }
        self.add_stock(to, item, count);
        Ok(())
    }

    /// Gives craft `k` a new home with room in its hangar, a ship or a base; it flies there.
    pub fn station_craft(&mut self, def: &StrategyDef, k: usize, to: usize) -> Result<(), String> {
        let c = self.craft.get(k).ok_or("no such craft")?;
        let home = self.bases.get(to).ok_or("no such base")?;
        if c.away.is_some() {
            return Err(format!("{} is out", c.name));
        }
        if c.base == to {
            return Err(format!("{} is already there", c.name));
        }
        if home.ready_at > self.hours {
            return Err(format!("{} is not ready", home.name));
        }
        if self.craft.iter().filter(|c| c.base == to).count() as u32 >= self.hangar(def, to) {
            return Err(format!("no room in {}'s hangar", home.name));
        }
        let from = self.base_pos(c.base);
        if from != self.base_pos(to) {
            let mut route = Vec::new();
            if def.map.travel == Travel::Lanes {
                let start = self.nearest_system(from);
                route.push(self.systems[start].pos);
                self.can_travel(def, start, self.bases[to].system)?;
                route.extend(self.own_route(def, start, self.bases[to].system));
            }
            // `u32::MAX` is "on the way home", and home is now `to`.
            self.craft[k].away = Some((u32::MAX, from));
            self.craft[k].route = route;
        }
        self.craft[k].base = to;
        self.log(format!("{} is now stationed at {}", self.craft[k].name, self.bases[to].name));
        Ok(())
    }

    // --- Battles --------------------------------------------------------------------

    /// Ship `b` as a battle needs it: its class, and which class stands on which of its
    /// attachment points for each working module (the base type's `view:`).
    pub fn ship_in_battle(&self, def: &StrategyDef, b: usize) -> Option<ShipInBattle> {
        let (base, bt) = (self.bases.get(b)?, &def.base_types[self.bases[b].base_type]);
        let class = match self.capital(def, b) {
            Some(cap) => cap.class.clone(),
            None => bt.view.as_ref().filter(|v| v.fights)?.class.clone(),
        };
        let mut modules = Vec::new();
        if let Some(v) = &bt.view {
            // A module without a class of its own (`none`) is inside the hull and takes no point.
            let places = v.places(&def.modules, &base.modules);
            for (k, m) in base.modules.iter().enumerate().filter(|(_, m)| m.working(self.hours)) {
                if let Some(class) = v.class_of(&def.modules[m.module]).filter(|c| *c != "none") {
                    let Some(slot) = places[k].and_then(|s| v.slots.get(s)) else { continue };
                    modules.push((slot.clone(), class.to_string(), k));
                }
            }
            // What belongs to the hub: no module of the base, so its loss is not one either.
            modules.extend(v.fixed.iter().map(|(slot, class)| (slot.clone(), class.clone(), usize::MAX)));
        }
        let hull = if bt.hull > 0.0 { (base.hull / bt.hull).clamp(0.05, 1.0) } else { 1.0 };
        let cap = self.capital(def, b);
        let (faction, as_built) = (cap.and_then(|c| c.faction.clone()), cap.is_some_and(|c| c.as_built));
        Some(ShipInBattle { base: b, name: base.name.clone(), class, modules, hull, faction, as_built })
    }

    /// Whether base `b` is itself in a battle over it: a capital ship, or a base whose `view`
    /// says so (`fights`).
    pub fn fights_itself(&self, def: &StrategyDef, b: usize) -> bool {
        let view = def.base_types[self.bases[b].base_type].view.as_ref();
        self.capital(def, b).is_some() || view.is_some_and(|v| v.fights)
    }

    /// The mission that fights contact `id`: its raid's, or that of the capital ship it is
    /// after (`capital.mission`).
    pub fn battle_mission(&self, def: &StrategyDef, id: u32) -> Option<String> {
        if let Some(m) = self.visitor_mission(def, id).or_else(|| self.hulk_mission(def, id)) {
            return Some(m);
        }
        // Raiders at what they came for: the battle is over that.
        let raid = self.contacts.iter().find(|c| c.id == id).map(|c| &def.raids[c.raid]);
        let own = raid.and_then(|r| r.siege.clone());
        let ambush = raid.and_then(|r| r.ambush.clone());
        let siege = |p| match p {
            super::threats::Prey::Facility(_) if own.is_some() => own.clone(),
            super::threats::Prey::Convoy(_) | super::threats::Prey::Survey(_) if ambush.is_some() => ambush.clone(),
            _ => self.prey_mission(def, p),
        };
        if let Some(m) = self.prey_of(id).filter(|_| self.besieging(id)).and_then(siege) {
            return Some(m);
        }
        let c = self.contacts.iter().find(|c| c.id == id)?;
        // Met on the way to what they are after, they fight in open space.
        if let Some(m) = def.raids[c.raid].en_route.as_ref().filter(|_| self.on_its_way(def, id)) {
            return Some(m.clone());
        }
        let ship = c.target_base.and_then(|b| self.capital(def, b)).and_then(|cap| cap.mission.clone());
        Some(ship.unwrap_or_else(|| def.raids[c.raid].mission.clone()))
    }

    /// The escorts that reach a battle at map point `pos`: those on escort duty in its
    /// system, and with `convoy` those within their `escort_range`.
    pub fn escorts_near(&self, def: &StrategyDef, pos: [f32; 2], convoy: bool) -> Vec<usize> {
        let reaches = |b: usize| {
            let Some(cap) = self.capital(def, b) else { return false };
            let ship = self.bases[b].ship.as_ref();
            let d = distance(self.base_pos(b), pos);
            ship.is_some_and(|s| s.duty == Duty::Escort)
                && self.bases[b].ready_at <= self.hours
                && !self.is_adrift(b)
                && (d < 1.0 || convoy && d <= cap.escort_range)
        };
        (0..self.bases.len()).filter(|&b| reaches(b)).collect()
    }

    /// The share of an unflown convoy battle's losses that stay after its escorts' work.
    pub(super) fn unguarded(&self, def: &StrategyDef, pos: [f32; 2]) -> f32 {
        let escorts = self.escorts_near(def, pos, true);
        escorts.iter().filter_map(|&b| self.capital(def, b)).map(|c| 1.0 - c.guard).product()
    }

    /// Applies what a battle did to the ships and stations that were in it.
    /// Whether module `m` of base `b` is one of its guns.
    pub fn is_defence(&self, def: &StrategyDef, b: usize, m: usize) -> bool {
        self.bases[b].modules.get(m).is_some_and(|m| def.modules[m.module].group == "defence")
    }

    pub fn ships_result(&mut self, def: &StrategyDef, reports: &[ShipReport]) {
        // The highest index first: losing a ship moves the ones after it down.
        let mut reports: Vec<&ShipReport> = reports.iter().collect();
        reports.sort_by_key(|r| std::cmp::Reverse(r.base));
        for r in reports {
            if r.base >= self.bases.len() || !self.fights_itself(def, r.base) {
                continue;
            }
            let mut events = Vec::new();
            // (A station is shot to pieces, but not off the map: it can be repaired.)
            if r.lost && self.capital(def, r.base).is_some() {
                self.lose_ship(def, r.base, &mut events);
            } else {
                let full = def.base_types[self.bases[r.base].base_type].hull;
                self.bases[r.base].hull = full * r.hull.clamp(0.0, 1.0);
                for &m in &r.wrecked {
                    if self.bases[r.base].modules.get(m).is_some_and(|m| !m.wrecked) {
                        self.wreck_module(def, r.base, m, &mut events);
                    }
                }
            }
            for e in events {
                if let Event::Notice(t, _) = e {
                    self.notices.push(t);
                }
            }
        }
    }

    /// An unopposed strike on ship `b`: a working module is wrecked while there is one, and
    /// after that the hull takes the damage.
    pub(super) fn strike_ship(&mut self, def: &StrategyDef, b: usize, events: &mut Vec<Event>) {
        let now = self.hours;
        if let Some(m) = self.bases[b].modules.iter().rposition(|m| m.working(now)) {
            self.wreck_module(def, b, m, events);
            return;
        }
        self.bases[b].hull -= def.base_types[self.bases[b].base_type].strike_damage;
        if self.bases[b].hull <= 0.0 {
            self.lose_ship(def, b, events);
        }
    }

    /// Ship `b` is destroyed. The craft in its hangar and its store go with it; craft that
    /// are out fly to the nearest base. Pilots aboard eject or die as in a battle.
    pub fn lose_ship(&mut self, def: &StrategyDef, b: usize, events: &mut Vec<Event>) {
        let (survive, heal) = def.pilots.as_ref().map_or((0.6, 14.0), |p| (p.survive, p.heal_days as f64));
        while let Some(k) = (0..self.craft.len()).find(|&k| self.craft[k].base == b && self.craft[k].away.is_none()) {
            for p in (0..self.pilots.len()).filter(|&p| self.pilots[p].craft == Some(k)).collect::<Vec<_>>() {
                let lives = self.roll() < survive;
                self.pilots[p].state =
                    if lives { PilotState::Injured(self.hours + heal * 24.0) } else { PilotState::Dead };
                self.pilots[p].craft = None;
            }
            self.remove_craft(k);
        }
        let text = format!("{} has been lost", self.bases[b].name);
        let at = self.nearest_system(self.base_pos(b));
        let near = self.bases_by_distance(b);
        self.forget_base(b, near.first().copied());
        self.add_score(def, "capital_lost", Some(at));
        self.log(text.clone());
        events.push(Event::Notice(text, NoticeKind::Damage));
    }

    /// The bases other than `b`, nearest first; those that stay in place before ships.
    pub(super) fn bases_by_distance(&self, b: usize) -> Vec<usize> {
        let here = self.base_pos(b);
        let mut out: Vec<usize> = (0..self.bases.len()).filter(|&x| x != b).collect();
        out.sort_by(|&x, &y| {
            let ship = |i: usize| self.bases[i].ship.is_some();
            ship(x).cmp(&ship(y)).then(distance(self.base_pos(x), here).total_cmp(&distance(self.base_pos(y), here)))
        });
        out
    }

    /// Raids that chase a ship follow it; one that arrives where it no longer is gives up.
    pub(super) fn follow_ships(&mut self, def: &StrategyDef) {
        for k in 0..self.contacts.len() {
            let Some(b) = self.contacts[k].target_base.filter(|&b| self.bases[b].ship.is_some()) else { continue };
            let dest = self.base_pos(b);
            if self.contacts[k].dest == dest {
                continue;
            }
            // On a lane map it keeps to the lanes until it is in the ship's own system.
            let route = match def.map.travel {
                Travel::Lanes => {
                    let from = self.nearest_system(self.contacts[k].pos);
                    let mut r = self.lane_route(def, from, self.bases[b].system);
                    r.pop();
                    r
                }
                Travel::Free => Vec::new(),
            };
            self.contacts[k].dest = dest;
            self.contacts[k].route = route;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::{save, Contact, Product};
    use crate::content::strategy::tests::{build, SAMPLE};

    /// The sample campaign with a hangar, a gun and a store module, a big and a small ship.
    fn navy() -> (StrategyDef, Campaign) {
        let text = SAMPLE.replace(
            "base_types:\n",
            "base_types:
  carrier:
    {name: Carrier, build_time: 48h, hangar: 2, storage: 50, hull: 100, strike_damage: 60, limits: {cannon: 1, depot: 1},
     view: {class: hub, slots: [a, b], modules: {gun: turret, depot: none, default: pod}},
     capital: {class: big_ship, speed: 10, price: {of: TYPE, share: 0.5}, stock: 1, restock: 60d, claims: yes, names: [Hope]}}
  frigate:
    {name: Frigate, build_time: 0h, cost: 100, hull: 50, strike_damage: 60, limits: {cannon: 2},
     capital: {class: small_ship, speed: 20, stock: 2, restock: 10d, escort: yes, escort_range: 500, guard: 50%}}
",
        );
        let text = text.replace(
            "base_modules:\n",
            "base_modules:
  gun: {group: cannon, cost: 10, build_time: 24h}
  depot: {group: depot, cost: 10, build_time: 24h, effects: {storage: 100}}
",
        );
        // Its price is measured against the sample's first own base type.
        let first = SAMPLE.split("base_types:").nth(1).and_then(|t| t.split(['{', ':']).find(|w| !w.trim().is_empty()));
        let (def, errors) = build(&text.replace("TYPE", first.expect("the sample has a base type").trim()));
        assert!(errors.is_empty(), "{errors:?}");
        let def = def.expect("the sample builds");
        let mut c = Campaign::new(&def, 0, 1);
        c.money = 1e9;
        (def, c)
    }

    fn kind(def: &StrategyDef, id: &str) -> usize {
        def.base_type(id).expect("a type of the test's own")
    }

    /// A carrier in commission at the first base; its index.
    fn carrier(def: &StrategyDef, c: &mut Campaign) -> usize {
        c.buy_ship(def, kind(def, "carrier"), 0).unwrap();
        let b = c.bases.len() - 1;
        c.bases[b].ready_at = 0.0;
        b
    }

    /// Lets hours pass, whatever happens.
    fn pass(def: &StrategyDef, c: &mut Campaign, hours: f64) {
        let end = c.hours + hours;
        while c.hours < end - 1e-6 {
            c.advance(def, end - c.hours);
        }
    }

    #[test]
    fn a_ship_costs_its_share_of_a_base_and_the_next_takes_its_time() {
        let (def, mut c) = navy();
        let t = kind(&def, "carrier");
        let of = def.base_type(def.base_types[t].capital.as_ref().unwrap().price_of.as_deref().unwrap()).unwrap();
        let (base, before) = (c.base_price(&def, of), c.money);
        c.buy_ship(&def, t, 0).unwrap();
        assert!((before - c.money - base * 0.5).abs() < 1.0);
        assert_eq!(c.bases[c.bases.len() - 1].name, "Hope");
        assert!(c.buy_ship(&def, t, 0).unwrap_err().contains("60 days"));
        pass(&def, &mut c, 59.0 * 24.0);
        assert_eq!(c.offers[t].count, 0);
        pass(&def, &mut c, 30.0);
        assert_eq!(c.offers[t], Offer { count: 1, next_at: None }, "full again: nothing more is built");
    }

    #[test]
    fn a_delivered_ship_comes_once_and_a_safe_one_is_never_raided() {
        let (mut def, mut c) = navy();
        let t = kind(&def, "carrier");
        def.base_types[t].capital.as_mut().unwrap().safe = true;
        let table = crate::script::action::EVENT_ACTIONS;
        let deliver = crate::script::action::parse("deliver(carrier)", table).unwrap();
        let (money, before) = (c.money, c.bases.len());
        for _ in 0..2 {
            c.apply_actions(&def, std::slice::from_ref(&deliver), &mut Vec::new());
        }
        assert_eq!((c.bases.len(), c.fleet_of(t), c.money), (before + 1, 1, money), "one, and for nothing");
        let b = before;
        assert!(c.bases[b].ready_at <= c.hours && !c.can_be_raided(&def, b) && c.can_be_raided(&def, 0));
        def.base_types[t].capital.as_mut().unwrap().safe = false;
        assert!(c.can_be_raided(&def, b));
    }

    #[test]
    fn a_ship_without_rooms_is_no_place_to_work_at() {
        let (mut def, mut c) = navy();
        let b = carrier(&def, &mut c);
        assert!(c.workplace(&def, b), "a carrier has a hangar");
        assert_eq!(c.next_workplace(&def, 0, -1), b);
        let bt = &mut def.base_types[c.bases[b].base_type];
        (bt.hangar, bt.storage) = (0.0, 0.0);
        bt.limits.clear();
        assert!(!c.workplace(&def, b) && c.workplace(&def, 0));
        // Choosing the next base passes it by, and so does what a dismantled base leaves.
        assert!((0..c.bases.len()).all(|from| c.next_workplace(&def, from, 1) != b || from == b));
        let mut second = c.bases[0].clone();
        second.system = (0..c.systems.len()).find(|&s| s != second.system).unwrap();
        second.modules.clear();
        c.bases.push(second);
        let last = c.bases.len() - 1;
        c.craft.iter_mut().for_each(|x| x.base = last);
        c.dismantle_base(&def, last).unwrap();
        assert!(c.craft.iter().all(|x| x.base == 0), "craft go to the base, not to the ship");
    }

    #[test]
    fn a_ship_sails_slowly_and_holds_a_system_only_while_it_lies_there() {
        let (def, mut c) = navy();
        let b = carrier(&def, &mut c);
        let fixed = c.fixed_bases();
        assert!(c.holds_system(&def, b));
        let to = (0..c.systems.len()).find(|&s| s != c.bases[b].system && !c.systems[s].hidden).unwrap();
        c.sail(&def, b, to).unwrap();
        assert!(c.under_way(b) && !c.holds_system(&def, b));
        let hours = c.voyage(&def, b).unwrap();
        pass(&def, &mut c, hours as f64 + 1.0);
        assert!(!c.under_way(b));
        assert_eq!((c.bases[b].system, c.base_pos(b)), (to, c.systems[to].pos));
        assert!(c.holds_system(&def, b));
        assert_eq!(c.fixed_bases(), fixed, "a ship is no base");
        assert!(c.sail(&def, 0, to).is_err(), "and a base does not sail");
    }

    #[test]
    fn modules_are_built_at_a_base_and_fitted_only_alongside() {
        let (def, mut c) = navy();
        let b = carrier(&def, &mut c);
        let gun = def.module("gun").unwrap();
        assert!(c.build_module(&def, b, gun).is_err());
        assert!(c.manufacture(&def, b, Product::Item(0), 1).is_err());
        assert!(c.buy(&def, b, Product::Hull(0), 1).is_err());
        assert!(c.start_research(&def, b, 0).is_err());
        c.build_part(&def, 0, gun).unwrap();
        assert!(c.fit_part(&def, 0, 0, b).unwrap_err().contains("being built"));
        pass(&def, &mut c, 25.0);
        let home = c.bases[0].system;
        let away = (home + 1) % c.systems.len();
        c.bases[b].system = away;
        assert!(c.fit_part(&def, 0, 0, b).unwrap_err().contains("must lie at"));
        c.bases[b].system = home;
        c.fit_part(&def, 0, 0, b).unwrap();
        assert_eq!((c.bases[0].parts.len(), c.bases[b].modules.len()), (0, 1));
        // The one gun place is taken, until its gun is a wreck.
        c.build_part(&def, 0, gun).unwrap();
        pass(&def, &mut c, 25.0);
        assert!(c.fit_part(&def, 0, 0, b).unwrap_err().contains("free"));
        c.bases[b].modules[0].wrecked = true;
        c.fit_part(&def, 0, 0, b).unwrap();
        assert!(c.bases[b].modules.len() == 1 && !c.bases[b].modules[0].wrecked);
    }

    #[test]
    fn fighters_fly_over_and_stores_change_hands_alongside() {
        let (def, mut c) = navy();
        let b = carrier(&def, &mut c);
        c.station_craft(&def, 0, b).unwrap();
        assert_eq!((c.craft[0].base, c.craft[0].away), (b, None), "in the same system: at once");
        c.station_craft(&def, 0, 0).unwrap();
        c.bases[0].stock = vec![(0, 5)];
        c.transfer(&def, 0, b, 0, 2).unwrap();
        assert_eq!((c.stock_at(0, 0), c.stock_at(b, 0)), (3, 2));
        let to = (0..c.systems.len()).find(|&s| s != c.bases[b].system && !c.systems[s].hidden).unwrap();
        c.sail(&def, b, to).unwrap();
        assert!(c.transfer(&def, 0, b, 0, 1).is_err(), "not to a ship under way");
        let hours = c.voyage(&def, b).unwrap();
        pass(&def, &mut c, hours as f64 + 1.0);
        c.station_craft(&def, 0, b).unwrap();
        assert!(c.craft[0].away.is_some(), "it flies to the ship");
        for _ in 0..400 {
            pass(&def, &mut c, 1.0);
        }
        assert_eq!(c.craft[0].away, None);
    }

    #[test]
    fn a_strike_takes_the_modules_first_and_then_the_ship() {
        let (def, mut c) = navy();
        let b = carrier(&def, &mut c);
        let gun = def.module("gun").unwrap();
        c.bases[b].modules.push(ModuleInst { module: gun, ready_at: 0.0, wrecked: false, slot: None, upgrade: None });
        c.station_craft(&def, 0, b).unwrap();
        let fleet = c.craft.len();
        let mut events = Vec::new();
        c.strike_ship(&def, b, &mut events);
        assert!(c.bases[b].modules[0].wrecked);
        assert_eq!(c.bases[b].hull, 100.0, "the hull is untouched while a module stood");
        c.strike_ship(&def, b, &mut events);
        assert_eq!(c.bases[b].hull, 40.0);
        let bases = c.bases.len();
        c.strike_ship(&def, b, &mut events);
        assert_eq!((c.bases.len(), c.craft.len()), (bases - 1, fleet - 1), "lost, with the craft aboard");
    }

    #[test]
    fn a_lost_ship_leaves_every_index_after_it_right() {
        let (def, mut c) = navy();
        let b = carrier(&def, &mut c);
        c.buy_ship(&def, kind(&def, "frigate"), 0).unwrap();
        let contact = |id, base| Contact {
            id,
            raid: 0,
            pos: [0.0; 2],
            dest: [0.0; 2],
            target_base: Some(base),
            detected: true,
            route: Vec::new(),
            plan: None,
            piece: None,
            leaves_at: None,
        };
        c.contacts = vec![contact(1, b), contact(2, b + 1)];
        c.craft[0].base = b;
        c.craft[0].away = Some((u32::MAX, [9.0, 9.0]));
        let report = |base, lost| ShipReport { base, lost, hull: 0.5, disabled: false, wrecked: vec![] };
        c.ships_result(&def, &[report(b, true), report(b + 1, false)]);
        assert_eq!(c.bases[b].name, "Frigate 1");
        assert_eq!(c.bases[b].hull, 25.0, "the frigate's own report reached the frigate");
        assert_eq!((c.contacts[0].target_base, c.contacts[1].target_base), (None, Some(b)));
        assert_eq!(c.craft[0].base, 0, "craft that were out find another home");
    }

    #[test]
    fn a_raid_follows_a_ship_that_leaves() {
        let (def, mut c) = navy();
        let b = carrier(&def, &mut c);
        let raid = def.raids.iter().position(|r| r.target == crate::content::strategy::RaidTarget::Base).unwrap();
        c.launch(&def, raid);
        c.contacts[0].target_base = Some(b);
        let to = (0..c.systems.len()).find(|&s| s != c.bases[b].system && !c.systems[s].hidden).unwrap();
        c.sail(&def, b, to).unwrap();
        c.bases[b].ship.as_mut().unwrap().pos = [77.0, 88.0];
        c.follow_ships(&def);
        assert_eq!(c.contacts[0].dest, [77.0, 88.0]);
    }

    #[test]
    fn escorts_answer_a_convoy_in_reach_and_cut_its_losses() {
        let (def, mut c) = navy();
        let t = kind(&def, "frigate");
        c.buy_ship(&def, t, 0).unwrap();
        let b = c.bases.len() - 1;
        let at = c.base_pos(b);
        let near = [at[0] + 400.0, at[1]];
        assert!(c.escorts_near(&def, near, true).is_empty(), "not on escort duty");
        c.set_duty(&def, b, Duty::Escort).unwrap();
        assert_eq!(c.escorts_near(&def, near, true), [b]);
        assert!(c.escorts_near(&def, near, false).is_empty(), "other fights only in its own system");
        assert_eq!(c.escorts_near(&def, at, false), [b]);
        assert!(c.escorts_near(&def, [at[0] + 600.0, at[1]], true).is_empty());
        assert_eq!(c.unguarded(&def, near), 0.5);
        let carrier = carrier(&def, &mut c);
        assert!(c.set_duty(&def, carrier, Duty::Escort).is_err());
    }

    #[test]
    fn a_battle_shows_the_modules_on_their_points() {
        let (def, mut c) = navy();
        let b = carrier(&def, &mut c);
        let m = |id: &str, wrecked| ModuleInst {
            module: def.module(id).unwrap(),
            ready_at: 0.0,
            wrecked,
            slot: None,
            upgrade: None,
        };
        c.bases[b].modules = vec![m("depot", false), m("gun", true), m("gun", false)];
        c.bases[b].hull = 50.0;
        let s = c.ship_in_battle(&def, b).unwrap();
        assert_eq!((s.class.as_str(), s.hull), ("big_ship", 0.5));
        assert_eq!(
            s.modules,
            [("b".to_string(), "turret".to_string(), 2)],
            "the wreck is gone but keeps its point; nothing for the depot"
        );
        assert!(c.ship_in_battle(&def, 0).is_none(), "a base is no ship");
    }

    /// What a battle did to a base that fights as it is: its hull and its modules, but it is
    /// never lost.
    #[test]
    fn a_base_that_fights_keeps_its_damage_but_is_not_lost() {
        let (mut def, mut c) = navy();
        let t = c.bases[0].base_type;
        def.base_types[t].hull = 200.0;
        let g = crate::formats::yaml::parse(
            "x: {view: {class: hub, fights: yes, slots: [a, b], modules: {default: pod}}}\n",
        );
        let g = g.unwrap();
        let of = g.as_map().unwrap()[0].1.clone();
        def.base_types[t].view = crate::content::strategy::BaseView::of(&of);
        c.bases[0].modules.iter_mut().for_each(|m| m.ready_at = 0.0);
        c.hours = 1.0;
        let n = c.ship_in_battle(&def, 0).unwrap().modules.len();
        assert!(n > 0);
        let report = |lost| ShipReport { base: 0, lost, hull: 0.25, disabled: false, wrecked: vec![0, usize::MAX] };
        c.ships_result(&def, &[report(false)]);
        assert!((c.bases[0].hull - 50.0).abs() < 1e-3 && c.bases[0].modules[0].wrecked);
        assert_eq!(c.ship_in_battle(&def, 0).unwrap().modules.len(), n - 1);
        let bases = c.bases.len();
        c.ships_result(&def, &[ShipReport { hull: 0.0, ..report(true) }]);
        assert_eq!((c.bases.len(), c.bases[0].hull), (bases, 0.0));
    }

    #[test]
    fn ships_parts_and_offers_survive_a_save() {
        let (def, mut c) = navy();
        let b = carrier(&def, &mut c);
        c.buy_ship(&def, kind(&def, "frigate"), 0).unwrap();
        c.set_duty(&def, b + 1, Duty::Escort).unwrap();
        c.build_part(&def, 0, def.module("gun").unwrap()).unwrap();
        let to = (0..c.systems.len()).find(|&s| s != c.bases[b].system && !c.systems[s].hidden).unwrap();
        c.sail(&def, b, to).unwrap();
        let back = save::read(&save::write(&c, &def, "x", &[]), &def, &[]).unwrap();
        assert_eq!(back.bases, c.bases);
        assert_eq!(back.offers, c.offers);
    }
}
