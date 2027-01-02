//! # Relations in play: raids that never stop, help in battle, and invitations
//!
//! The runtime of [`crate::content::relations`], the optional parts of `relations:`.
//!
//! 1. **`returns`** — the monthly drift of a standing goes to a place of its own
//!    ([`Campaign::drift_standings`]).
//! 2. **`raiding`** — [`Campaign::raid_share`] says how many of a faction's raids still come.
//!    Everything that launches raids asks it, and [`Campaign::is_enemy`] keeps such a faction
//!    hostile in battles and on the map, whatever its stance.
//! 3. **`allies`** — [`Campaign::help_in`] decides whether a battle gets help. The lot is drawn
//!    from the campaign's own dice *without using them up*: asked twice about the same battle
//!    (briefed, called off, briefed again) the answer is the same, and a campaign's later rolls
//!    are what they would have been.
//! 4. **`invites`** — [`step`] offers a raid on something that is really there: a corporation's
//!    site, or one of its freighters. The invitation is part of the campaign's state, so a saved
//!    game still has it. The player answers it on the screen; what follows is in
//!    [`Campaign::decline_raid`] and [`Campaign::joint_result`].
//! 5. **`pacts`** — [`Campaign::pact`] says whether a faction is an ally for good. It is worked out
//!    from the campaign's flags each time, so it needs no place in a saved game, and a game saved
//!    before the campaign had pacts has them too.

use super::hulks::Company;
use super::logistics::{add, Convoy, Facility};
use super::{Campaign, Delivery, Event, NoticeKind, Product};
use crate::content::environment::Physics;
use crate::content::logistics::Role;
use crate::content::mission::{MissionDef, Reinforcement, StandIn};
use crate::content::relations::{Invite, Pact, StandsIn};
use crate::content::rules::Ruleset;
use crate::content::scenario::AiRole;
use crate::content::strategy::StrategyDef;

/// What a raid flown together is aimed at. Facilities and convoys have no number of their own
/// and their places in the lists move, so it is described and looked up when it is needed.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// The site of this facility type (an index) in this system (an index).
    Site { ftype: usize, system: usize },
    /// The freighter with this cargo.
    Freighter { cargo: Vec<(String, f32)> },
}

/// An invitation that waits for the player's answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Invitation {
    /// The faction that asks.
    pub by: String,
    /// The corporation it is about (an index into the rules' corporations).
    pub victim: usize,
    pub target: Target,
    /// The hour it lapses.
    pub until: f64,
}

/// What the campaign remembers of invitations.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Raids {
    pub invitation: Option<Invitation>,
    /// The hour the last one was settled, however.
    pub last: Option<f64>,
    /// The raids flown together: with whom, and the hour.
    pub flown: Vec<(String, f64)>,
}

/// The names in a sentence: "A", "A and B", "A, B and C".
pub fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => one.to_string(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// A sum of money for a message: `$75,000`.
fn dollars(n: f64) -> String {
    let digits = format!("{:.0}", n.abs());
    let mut out = String::new();
    for (k, d) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(d);
    }
    format!("${out}")
}

impl Campaign {
    /// How many of `faction`'s raids come now, 0 (none) to 1 (all of them). Hostile, all; else
    /// none, unless it goes on raiding whatever its stance (`relations.raiding`): then the better
    /// the standing the fewer. `ambush`: the same question for its ambushes.
    pub fn raid_share(&self, def: &StrategyDef, faction: &str, ambush: bool) -> f32 {
        if self.veiled(def, faction) || self.pact(def, faction).is_some() {
            return 0.0;
        }
        let Some(r) = def.story.relations.as_ref().filter(|r| r.dynamic) else { return 1.0 };
        let Some((_, standing)) = self.story.standing.iter().find(|(f, _)| f == faction) else { return 1.0 };
        match r.ties.raids_on(faction) {
            Some(on) => on.share(*standing, r.hostile_until(), ambush),
            None if r.stance(*standing) == "hostile" => 1.0,
            None => 0.0,
        }
    }

    /// The pact with `faction`, once it holds.
    pub fn pact<'a>(&self, def: &'a StrategyDef, faction: &str) -> Option<&'a Pact> {
        let r = def.story.relations.as_ref().filter(|r| r.dynamic)?;
        r.ties.pacts.iter().find(|p| p.faction == faction && self.flags.contains(&p.since))
    }

    /// Who flies in the places of the factions the player has a pact with.
    pub(super) fn stand_ins(&self, def: &StrategyDef) -> Vec<StandsIn> {
        let Some(r) = &def.story.relations else { return Vec::new() };
        let held = r.ties.pacts.iter().filter(|p| self.pact(def, &p.faction).is_some());
        held.filter_map(|p| p.instead.clone()).collect()
    }

    /// Keeps the pacts that hold: the standing stays where it was agreed, and whoever of that
    /// faction is still on the map after the player or somebody else turns back.
    fn keep_pacts(&mut self, def: &StrategyDef) {
        let Some(r) = def.story.relations.as_ref().filter(|r| r.dynamic && !r.ties.pacts.is_empty()) else { return };
        for p in &r.ties.pacts {
            if self.pact(def, &p.faction).is_none() {
                continue;
            }
            if let Some((_, v)) = self.story.standing.iter_mut().find(|(f, _)| *f == p.faction) {
                *v = p.standing;
            }
            if def.hulks.as_ref().is_some_and(|h| h.rival.as_ref() == Some(&p.faction)) {
                for h in self.hulks.iter_mut().filter(|h| h.company == Company::Rivals) {
                    h.company = Company::Friends;
                }
            }
            // (A battle that is being fought is fought to its end.)
            let gone: Vec<u32> = (self.contacts.iter())
                .filter(|c| def.raids[c.raid].faction == p.faction && !self.fighting(c.id) && self.hulk(c.id).is_none())
                .map(|c| c.id)
                .collect();
            for id in gone {
                if let Some(prey) = self.prey_of(id) {
                    self.let_go(prey);
                }
                self.contacts.retain(|c| c.id != id);
            }
        }
    }

    /// Whether a raid already chosen is called off after all, because its faction thinks well of
    /// the player. (A lot is drawn only where there is something to decide, so that a campaign
    /// without `raiding:` has the dice it always had.)
    pub(super) fn called_off(&mut self, def: &StrategyDef, faction: &str, ambush: bool) -> bool {
        let share = self.raid_share(def, faction, ambush);
        share < 1.0 && self.roll() >= share
    }

    /// Whether `faction` is the player's enemy: its stance is hostile, or it raids the player
    /// whatever its stance. One without a standing is an enemy, as in every campaign without
    /// changing relations.
    pub fn is_enemy(&self, def: &StrategyDef, faction: &str) -> bool {
        let Some(r) = def.story.relations.as_ref().filter(|r| r.dynamic) else { return true };
        if self.pact(def, faction).is_some() {
            return false;
        }
        let standing = self.story.standing.iter().find(|(f, _)| f == faction);
        standing.is_none_or(|(_, v)| r.stance(*v) == "hostile") || r.ties.raids_on(faction).is_some()
    }

    /// A month has passed: every standing moves towards 0, or to where it `returns`. Only a
    /// corporation that has changed sides thinks of the player what it did on that day, for good.
    pub(super) fn drift_standings(&mut self, def: &StrategyDef) {
        let Some(r) = def.story.relations.as_ref().filter(|r| r.dynamic) else { return };
        // (`self.defected` would borrow all of `self` while the loop changes the standings; the
        // list of corporations alone is another field, so the two do not get in each other's way.)
        let firms = &self.logistics.firms.list;
        let corps = def.logistics.as_ref().map_or(&[][..], |l| &l.corporations);
        let gone = |id: &str| corps.iter().zip(firms).any(|(c, f)| f.defected && c.id == id);
        let pacts: Vec<String> =
            (r.ties.pacts.iter()).filter(|p| self.flags.contains(&p.since)).map(|p| p.faction.clone()).collect();
        for (faction, v) in &mut self.story.standing {
            if gone(faction) || pacts.contains(faction) {
                continue;
            }
            let (to, by) = r.ties.returns_to(faction).map_or((0.0, r.drift.max(0.0)), |x| (x.to, x.by));
            // (Never past its goal.)
            *v = if *v > to { (*v - by).max(to) } else { (*v + by).min(to) };
        }
    }

    /// Raids flown together with others that are still remembered, each counting less with the
    /// time (`joint_raids`).
    pub(super) fn joint_raids(&self, def: &StrategyDef) -> f32 {
        let Some(r) = &def.story.relations else { return 0.0 };
        let counts = self.story.raids.flown.iter().map(|(by, at)| {
            let fades = r.ties.invites.iter().find(|i| i.faction == *by).map_or(1.0, |i| i.fades);
            (1.0 - (self.hours - at) as f32 / fades).clamp(0.0, 1.0)
        });
        counts.sum()
    }

    /// Whether somebody comes to help in the battle `m`, which the player's faction `me` is about
    /// to fight: at most one group. `seed` tells battles in the same hour apart.
    pub fn help_in(
        &self,
        def: &StrategyDef,
        rules: &Ruleset,
        m: &MissionDef,
        me: &str,
        seed: u64,
    ) -> Option<Reinforcement> {
        let r = def.story.relations.as_ref().filter(|r| r.dynamic)?;
        // Who is in the battle: `(faction, not under the player's protection)`.
        // (A function, not a closure: the answer may borrow from the role or from the rules, and
        // only a function can say so, with the lifetime `'a`.)
        fn faction_of<'a>(rules: &'a Ruleset, class: &str, own: &'a Option<String>) -> Option<&'a str> {
            match own {
                Some(f) => Some(f.as_str()),
                None => rules.ship_id(class).map(|id| rules.faction(rules.ship(id).faction).id.as_str()),
            }
        }
        let there: Vec<(&str, bool)> = (m.roles.iter())
            .filter(|x| x.ai != AiRole::Wingman)
            .flat_map(|x| x.classes.iter().filter_map(move |c| Some((faction_of(rules, c, &x.faction)?, !x.protect))))
            .collect();
        let in_air = (m.environment.as_ref())
            .and_then(|e| rules.environments.iter().find(|x| x.id == *e))
            .is_some_and(|e| e.physics == Physics::Atmosphere);
        // The bits of the campaign's dice, the hour and the battle, well mixed (splitmix64).
        let mut lots = self.rng ^ self.hours.to_bits().rotate_left(17) ^ seed;
        let mut lot = || {
            lots = lots.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = lots;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
        };
        for a in &r.ties.allies {
            let chance = self.pact(def, &a.faction).and_then(|p| p.help).unwrap_or(a.chance);
            let drawn = lot() < chance;
            let number = lot();
            let class = rules.ship_id(&a.class).map(|id| rules.ship(id));
            if !drawn
                || self.story.standing(&a.faction) < a.above
                || self.veiled(def, &a.faction)
                || !there.iter().any(|(f, foe)| *f == a.against && *foe)
                || there.iter().any(|(f, _)| *f == a.faction)
                || class.is_none_or(|c| in_air && !c.atmospheric)
            {
                continue;
            }
            let more = (number * (a.count[1] - a.count[0] + 1) as f32) as u32;
            return Some(Reinforcement {
                class: a.class.clone(),
                count: (a.count[0] + more).min(a.count[1]),
                faction: me.to_string(),
                arrive: a.arrive,
                line: a.line.clone(),
                speaker: a.speaker.clone(),
                speaker_set: a.speaker.as_ref().and_then(|s| rules.voices.iter().position(|v| v.id == *s)),
            });
        }
        None
    }

    /// The rules of the invitation that waits.
    pub fn invite<'a>(&self, def: &'a StrategyDef) -> Option<&'a Invite> {
        let by = &self.story.raids.invitation.as_ref()?.by;
        def.story.relations.as_ref()?.ties.invites.iter().find(|i| i.faction == *by)
    }

    /// The facility the invitation is about, if it is a site and still there.
    pub fn invited_site(&self) -> Option<usize> {
        let i = self.story.raids.invitation.as_ref()?;
        let Target::Site { ftype, system } = i.target else { return None };
        (0..self.logistics.facilities.len()).find(|&f| {
            let x = &self.logistics.facilities[f];
            x.ftype == ftype && x.system == system && self.owner_of(f) == Some(i.victim)
        })
    }

    /// The convoy the invitation is about, if it is a freighter and still on its way.
    pub fn invited_freighter(&self) -> Option<usize> {
        let i = self.story.raids.invitation.as_ref()?;
        let Target::Freighter { cargo } = &i.target else { return None };
        self.logistics.convoys.iter().position(|v| v.owner == Some(i.victim) && v.errand.is_none() && v.cargo == *cargo)
    }

    /// Where the raid would be, on the map; `None`: what it was about is gone.
    pub fn raid_place(&self) -> Option<[f32; 2]> {
        let site = self.invited_site().map(|f| self.systems[self.logistics.facilities[f].system].pos);
        site.or_else(|| Some(self.logistics.convoys[self.invited_freighter()?].pos))
    }

    /// The mission the raid is flown as.
    pub fn joint_mission(&self, def: &StrategyDef) -> Option<String> {
        let i = self.invite(def)?;
        match self.story.raids.invitation.as_ref()?.target {
            Target::Site { .. } => i.site.clone(),
            Target::Freighter { .. } => i.freighter.clone(),
        }
    }

    /// What stands in for the site attacked: its own class, finished.
    pub fn joint_stand_in(&self, def: &StrategyDef) -> Option<StandIn> {
        let l = def.logistics.as_ref()?;
        let ftype = &l.facility_types[self.logistics.facilities[self.invited_site()?].ftype];
        let own = self.invite(def)?.sites.iter().find(|(t, _)| *t == ftype.id).map(|(_, class)| class.clone());
        let class = own.or_else(|| ftype.hub.clone());
        Some(StandIn { class, state: Some(String::new()), target: true, ..Default::default() })
    }

    /// The names an invitation and its mission's texts use, `(victim, Vulcan Armaments)`.
    pub fn joint_names(&self, def: &StrategyDef) -> Vec<(String, String)> {
        let (Some(i), Some(l)) = (&self.story.raids.invitation, &def.logistics) else { return Vec::new() };
        let target = match (&i.target, self.invited_site()) {
            (Target::Site { .. }, Some(f)) => {
                format!("the {}", l.facility_types[self.logistics.facilities[f].ftype].name.to_lowercase())
            }
            (Target::Freighter { cargo }, _) => {
                let load: Vec<String> = cargo.iter().map(|(g, _)| l.goods_name(g).to_lowercase()).collect();
                let load: Vec<&str> = load.iter().map(String::as_str).collect();
                format!("a freighter with {}", listed(&load))
            }
            _ => String::new(),
        };
        let system = self.raid_place().map(|p| self.systems[self.nearest_system(p)].name.clone());
        vec![
            ("victim".into(), l.corporations[i.victim].name.clone()),
            ("target".into(), target),
            ("system".into(), system.unwrap_or_default()),
        ]
    }

    /// The invitation in words.
    pub fn invitation_text(&self, def: &StrategyDef) -> String {
        let Some(i) = self.invite(def) else { return String::new() };
        let text = match self.story.raids.invitation.as_ref().map(|i| &i.target) {
            Some(Target::Freighter { .. }) => &i.words.to_freighter,
            _ => &i.words.to_site,
        };
        filled(text, &self.joint_names(def))
    }

    /// The player says no.
    pub fn decline_raid(&mut self, def: &StrategyDef) {
        let Some(i) = self.invite(def) else { return };
        self.shift(def, &[(i.faction.clone(), i.refused)]);
        self.settle_invitation();
    }

    /// The invitation has been answered, or there is no more to answer. (By itself this is not a
    /// no: nobody holds it against the player that there was nobody to fly.)
    pub fn settle_invitation(&mut self) {
        self.story.raids.invitation = None;
        self.story.raids.last = Some(self.hours);
    }

    /// The raid has been flown: everybody has heard of it, and, when it was `won`, the loot is
    /// split. The player's part goes to base `base`.
    pub fn joint_result(&mut self, def: &StrategyDef, won: bool, base: usize) {
        let (Some(i), Some(l)) = (self.invite(def), def.logistics.as_ref()) else { return };
        let Some(raid) = self.story.raids.invitation.clone() else { return };
        let victim = &l.corporations[raid.victim].id;
        // 1. What it does to every standing. (One that has changed sides has no opinion any more.)
        let moved: Vec<(String, f32)> = (self.story.standing.iter())
            .filter(|(f, _)| !l.corporations.iter().position(|c| c.id == *f).is_some_and(|k| self.defected(k)))
            .map(|(f, _)| {
                let by = match f {
                    f if *f == i.faction => i.accepted,
                    f if f == victim => i.victim,
                    _ => i.others,
                };
                (f.clone(), by)
            })
            .collect();
        let income = self.incomes(def);
        self.shift(def, &moved);
        self.story.raids.flown.push((i.faction.clone(), self.hours));
        let less = income - self.incomes(def);
        if less >= 1000.0 {
            self.report_back(i.words.paid_less.replace("{less}", &dollars(less)));
        }
        self.logistics.firms.list[raid.victim].attacks += 1;
        // 2. The loot.
        if won {
            self.split_loot(def, i, &raid, base);
        }
        // (A raid long forgotten need not be remembered.)
        let old = self.hours - i.fades as f64;
        self.story.raids.flown.retain(|(by, at)| *by != i.faction || *at > old);
        self.settle_invitation();
        self.alarmed();
    }

    /// Takes the loot from what the victim really has there, and brings the player's part home.
    fn split_loot(&mut self, def: &StrategyDef, i: &Invite, raid: &Invitation, base: usize) {
        let Some(l) = &def.logistics else { return };
        // `(item, how many)` and `(goods, how much)` taken.
        let mut items: Vec<(usize, u32)> = Vec::new();
        let mut goods: Vec<(String, f32)> = Vec::new();
        let mut from = None;
        if let Some(f) = self.invited_site() {
            let x = &mut self.logistics.facilities[f];
            from = Some(x.system);
            for (g, n) in &mut x.store {
                goods.push((g.clone(), *n * i.takes));
                *n -= *n * i.takes;
            }
            let stock = x.site.as_ref().map(|s| s.stock.clone()).unwrap_or_default();
            for (item, n) in stock {
                // (At least one of what there is.)
                let taken = ((n as f32 * i.takes).round() as u32).clamp(1, n);
                items.push((item, taken));
                if let Some(s) = &mut x.site {
                    s.change(item, -(taken as i64));
                }
            }
        } else if let Some(v) = self.invited_freighter() {
            // A freighter is taken whole.
            let gone = self.logistics.convoys.remove(v);
            from = Some(self.nearest_system(gone.pos));
            goods = gone.cargo;
        }
        let firm = &mut self.logistics.firms.list[raid.victim];
        let purse = (i.purse as f64).min(firm.money.max(0.0));
        firm.money -= purse;
        // The player's half: whole things and units, what does not divide in money.
        let mut money = purse * i.share as f64;
        let mut won: Vec<String> = Vec::new();
        let fixed = |b: &usize| self.bases.get(*b).is_some_and(|b| b.ship.is_none());
        let home = Some(base).filter(fixed).or_else(|| (0..self.bases.len()).find(fixed));
        for (item, n) in items {
            let mine = n as f32 * i.share;
            let whole = mine.floor() as u32;
            money += ((mine - whole as f32) * def.items[item].sell_price) as f64;
            let Some(b) = home.filter(|_| whole > 0) else { continue };
            won.push(format!("{whole} x {}", def.items[item].name));
            self.deliveries.push(Delivery {
                product: Product::Item(item),
                base: b,
                count: whole,
                arrive_at: self.hours + i.delivery as f64,
                held: false,
                from_parts: false,
                from,
            });
        }
        for (g, n) in goods {
            let mine = n * i.share;
            let whole = mine.floor();
            money += ((mine - whole) * l.trade.material(&g)) as f64;
            let Some(b) = home.filter(|_| whole >= 1.0) else { continue };
            won.push(format!("{whole:.0} {}", l.goods_name(&g).to_lowercase()));
            // (Raw goods come back with the squadron: nobody waits for a shipment of ore.)
            self.logistics.base_goods.resize(self.bases.len(), Vec::new());
            add(&mut self.logistics.base_goods[b], &g, whole);
        }
        let money = (money / 100.0).round() * 100.0;
        if money > 0.0 {
            self.money += money;
            self.this_month.income += money;
            won.push(dollars(money));
        }
        let won: Vec<&str> = won.iter().map(String::as_str).collect();
        let text = i.words.loot.replace("{loot}", &listed(&won));
        let text = text.replace("{base}", home.map_or("", |b| self.bases[b].name.as_str()));
        self.report_back(text);
    }

    /// The next payment of every regular income, in money. (The dice are put back: asking what
    /// something would pay must not change the campaign.)
    fn incomes(&mut self, def: &StrategyDef) -> f64 {
        let dice = self.rng;
        let mut sum = 0.0;
        for x in &def.incomes {
            if self.holds(def, x.when.as_ref()) {
                sum += self.eval(def, &x.amount, None) as f64;
            }
        }
        self.rng = dice;
        sum
    }

    /// Moves several standings at once, and says what became of them in one message for each new
    /// stance: a raid that everybody resents would else put up a box for everybody.
    fn shift(&mut self, def: &StrategyDef, by: &[(String, f32)]) {
        let Some(r) = def.story.relations.as_ref().filter(|r| r.dynamic) else { return };
        let mut changed: Vec<(String, Vec<String>)> = Vec::new();
        for (faction, by) in by {
            let Some((_, v)) = self.story.standing.iter_mut().find(|(f, _)| f == faction) else { continue };
            let before = r.stance(*v);
            *v = (*v + by).clamp(-100.0, 100.0);
            let now = r.stance(*v);
            if now == before {
                continue;
            }
            let corps = def.logistics.iter().flat_map(|l| &l.corporations);
            let name = corps.into_iter().find(|c| c.id == *faction).map_or(faction, |c| &c.name).clone();
            match changed.iter_mut().find(|(s, _)| s == now) {
                Some((_, names)) => names.push(name),
                None => changed.push((now.to_string(), vec![name])),
            }
        }
        for (stance, names) in changed {
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            self.report_back(format!("Relations: now {stance}: {}", listed(&names)));
        }
    }

    /// A message from outside the clock: into the log, and onto the screen.
    fn report_back(&mut self, text: String) {
        self.log(text.clone());
        self.notices.push(text);
    }

    /// What the invitation `i` could be about: every working site and every freighter of a
    /// corporation that the player knows of and nobody else is after.
    fn raid_targets(&self, def: &StrategyDef, i: &Invite) -> Vec<(usize, Target)> {
        let Some(l) = &def.logistics else { return Vec::new() };
        // (The scientists are nobody's prey here, and one that changed sides is the enemy's.)
        let trades = |k: usize| !self.defected(k) && l.science.as_ref().is_none_or(|s| s.corporation != k);
        let site = |(f, x): (usize, &Facility)| {
            let k = self.owner_of(f).filter(|&k| trades(k) && x.raider.is_none() && x.ready_at <= self.hours)?;
            let t = &l.facility_types[x.ftype];
            let works = matches!(t.role, Role::Mining | Role::Manufacturing) && t.hub.is_some();
            (works && self.facility_known(def, f)).then_some((k, Target::Site { ftype: x.ftype, system: x.system }))
        };
        let freighter = |v: &Convoy| {
            let k = v.owner.filter(|&k| trades(k) && v.errand.is_none() && v.raider.is_none() && !v.held)?;
            // (Not one that brings the player what they have paid for.)
            let theirs = matches!(v.to, super::logistics::Dest::Facility(_)) && !v.route.is_empty();
            (theirs && !v.cargo.is_empty()).then(|| (k, Target::Freighter { cargo: v.cargo.clone() }))
        };
        let mut sites: Vec<_> = self.logistics.facilities.iter().enumerate().filter_map(site).collect();
        let mut ships: Vec<_> = self.logistics.convoys.iter().filter_map(freighter).collect();
        if i.site.is_none() {
            sites.clear();
        }
        if i.freighter.is_none() {
            ships.clear();
        }
        sites.extend(ships);
        sites
    }
}

/// `text` with each `{key}` of `names` filled in.
fn filled(text: &str, names: &[(String, String)]) -> String {
    names.iter().fold(text.to_string(), |t, (key, name)| t.replace(&format!("{{{key}}}"), name))
}

/// One slice of `dt` hours: an invitation lapses, or a new one comes.
pub(super) fn step(c: &mut Campaign, def: &StrategyDef, dt: f64, events: &mut Vec<Event>) {
    c.keep_pacts(def);
    // Allies who keep a pact rob nobody the player is on terms with.
    if c.story.raids.invitation.as_ref().is_some_and(|i| c.pact(def, &i.by).is_some()) {
        c.settle_invitation();
    }
    let Some(r) = def.story.relations.as_ref().filter(|r| r.dynamic && !r.ties.invites.is_empty()) else { return };
    if let Some(i) = &c.story.raids.invitation {
        // Time passed it by (nobody could fly), or somebody else was quicker. Neither is a no.
        if c.hours >= i.until || c.raid_place().is_none() {
            let text = c.invite(def).map(|i| i.words.lapsed.clone());
            c.settle_invitation();
            if let Some(text) = text {
                c.notice(text, NoticeKind::Other, events);
            }
        }
        return;
    }
    for i in &r.ties.invites {
        let every = i.every as f64;
        let due = (c.hours / every).floor() > ((c.hours - dt) / every).floor();
        let rested = c.story.raids.last.is_none_or(|h| c.hours >= h + i.rest as f64);
        if !due
            || !rested
            || c.story.standing(&i.faction) < i.above
            || c.veiled(def, &i.faction)
            || c.pact(def, &i.faction).is_some()
        {
            continue;
        }
        // Only at a moment when it can be taken up: in peace, with somebody to fly, and with
        // nothing else being asked.
        let asked =
            events.iter().any(|e| matches!(e, Event::Mission { .. } | Event::Choice { .. } | Event::Battle { .. }));
        if asked || c.bases.is_empty() || c.calm(def) || c.ready_craft().is_none() {
            continue;
        }
        let mut targets = c.raid_targets(def, i);
        if targets.is_empty() || c.roll() >= i.chance {
            continue;
        }
        let pick = ((c.roll() * targets.len() as f32) as usize).min(targets.len() - 1);
        let (victim, target) = targets.swap_remove(pick);
        let until = c.hours + i.stands as f64;
        c.story.raids.invitation = Some(Invitation { by: i.faction.clone(), victim, target, until });
        c.alarmed();
        // (The log keeps it; the screen asks for as long as it stands.)
        let text = c.invitation_text(def);
        c.log(text);
        events.push(Event::Invitation);
        return;
    }
}

#[cfg(test)]
#[path = "relations/tests.rs"]
mod tests;
