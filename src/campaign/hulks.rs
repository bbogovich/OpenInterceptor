//! # Capital ships adrift (`hulks:`)
//!
//! A capital ship that is helpless when a battle ends stays where she is. She becomes a contact on
//! the map that waits there for some days, and whoever brings a crew first can have her: the battle
//! with that contact is the race for her ([`crate::mission`], `claim:`). If nobody comes in time
//! the Dominion fetches her, its own ship or the player's.
//!
//! This module decides which mission that is, and what becomes of the ship afterwards.

use super::{Campaign, Contact, Event, NoticeKind};
use crate::content::strategy::{HulkKind, StrategyDef};
use crate::mission::{ClaimEnd, ClaimReport};

/// Who turns up at the race besides the two sides it is between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Company {
    Nobody,
    /// The third party wants her too.
    Rivals,
    /// The third party helps the player.
    Friends,
}

impl Company {
    /// How a save file writes it.
    pub fn id(self) -> &'static str {
        match self {
            Company::Nobody => "nobody",
            Company::Rivals => "rivals",
            Company::Friends => "friends",
        }
    }

    pub fn of(id: &str) -> Company {
        let all = [Company::Rivals, Company::Friends];
        all.into_iter().find(|c| c.id() == id).unwrap_or(Company::Nobody)
    }
}

/// A capital ship adrift.
#[derive(Debug, Clone, PartialEq)]
pub struct Hulk {
    /// The contact she is on the map.
    pub contact: u32,
    /// Her ship class.
    pub class: String,
    /// The hull she has left, 0 to 1 (an enemy's; the player's own ship knows her own).
    pub hull: f32,
    /// She is one of the player's: the contact's `target_base`.
    pub own: bool,
    pub company: Company,
}

impl Campaign {
    /// The ship adrift that contact `id` is.
    pub fn hulk(&self, id: u32) -> Option<&Hulk> {
        self.hulks.iter().find(|h| h.contact == id)
    }

    /// Whether capital ship `b` lies helpless somewhere.
    pub fn is_adrift(&self, b: usize) -> bool {
        self.contacts.iter().any(|c| c.target_base == Some(b) && self.hulk(c.id).is_some_and(|h| h.own))
    }

    /// The mission of the race for contact `id`, if she is such a ship.
    pub(super) fn hulk_mission(&self, def: &StrategyDef, id: u32) -> Option<String> {
        let h = self.hulk(id)?;
        let kind = hulk_kind(def, h)?;
        let company = match h.company {
            Company::Nobody => None,
            Company::Rivals => kind.rivals.clone(),
            Company::Friends => kind.helped.clone(),
        };
        Some(company.unwrap_or_else(|| def.raids[kind.raid].mission.clone()))
    }

    /// Whether somebody who can dock and repair her flies to contact `id` with the squadron.
    pub fn brings_rescue(&self, def: &StrategyDef, id: u32) -> bool {
        self.sent_to(id).into_iter().any(|k| self.carries_people(def, k))
    }

    /// What the map says of contact `id` when it is a ship adrift.
    pub fn hulk_info(&self, def: &StrategyDef, id: u32) -> Option<String> {
        let (h, d) = (self.hulk(id)?, def.hulks.as_ref()?);
        let c = self.contacts.iter().find(|c| c.id == id)?;
        let base = c.target_base.filter(|_| h.own).and_then(|b| self.bases.get(b));
        let ship = base.map_or_else(|| def.raids[c.raid].name.clone(), |b| b.name.clone());
        let hull = base.map_or(h.hull, |b| b.hull / def.base_types[b.base_type].hull.max(1.0));
        let days = c.leaves_at.map_or(0.0, |t| ((t - self.hours) / 24.0).ceil().max(0.0));
        let days = if days == 1.0 { "1 day".to_string() } else { format!("{days:.0} days") };
        let text = if h.own { &d.own_text } else { &d.text };
        Some(text.replace("{ship}", &ship).replace("{hull}", &format!("{:.0}%", hull * 100.0)).replace("{days}", &days))
    }

    /// A battle at map point `at` has left capital ships helpless: the enemy's `theirs` (class and
    /// hull) and the player's own, by name.
    pub fn leave_hulks(&mut self, def: &StrategyDef, at: [f32; 2], theirs: &[(String, f32)], own: &[String]) {
        let Some(d) = &def.hulks else { return };
        for (class, hull) in theirs {
            if let Some(kind) = d.class(class) {
                let h = Hulk { contact: 0, class: class.clone(), hull: *hull, own: false, company: Company::Nobody };
                self.lay_adrift(def, kind, h, at, None);
            }
        }
        for name in own {
            let b = self.bases.iter().position(|b| b.name == *name && b.ship.is_some());
            let (Some(b), Some(kind)) = (b, &d.own) else { continue };
            if self.is_adrift(b) {
                continue;
            }
            let class = self.capital(def, b).map(|c| c.class.clone()).unwrap_or_default();
            if let Some(ship) = self.bases[b].ship.as_mut() {
                ship.route.clear();
            }
            let h = Hulk { contact: 0, class, hull: 1.0, own: true, company: Company::Nobody };
            self.lay_adrift(def, kind, h, self.base_pos(b), Some(b));
        }
    }

    /// Puts ship `h` on the map, and decides who else will come for her.
    fn lay_adrift(&mut self, def: &StrategyDef, kind: &HulkKind, mut h: Hulk, at: [f32; 2], base: Option<usize>) {
        let Some(d) = &def.hulks else { return };
        if let Some(rival) = &d.rival {
            h.company = match self.story.standing(rival) >= d.friend {
                true => Company::Friends,
                false if self.roll() < d.chance => Company::Rivals,
                false => Company::Nobody,
            };
        }
        let raid = &def.raids[kind.raid];
        let id = self.next_contact;
        self.next_contact += 1;
        h.contact = id;
        self.hulks.push(h);
        self.contacts.push(Contact {
            id,
            raid: kind.raid,
            pos: at,
            dest: at,
            target_base: base,
            detected: true,
            route: Vec::new(),
            plan: None,
            piece: None,
            leaves_at: raid.stays.map(|hours| self.hours + hours as f64),
        });
        let name = base.map_or_else(|| raid.name.clone(), |b| self.bases[b].name.clone());
        let text = format!("{name} drifts without engines near {}", self.systems[self.nearest_system(at)].name);
        self.log(text.clone());
        self.notices.push(text);
    }

    /// What the race for contact `id` came to. Without a `claim` (the player left, or the battle
    /// was never flown to an end) she lies there still, unless `result` says who won.
    ///
    /// Comes after [`Campaign::ships_result`], which has already struck off a ship of the
    /// player's that was lost.
    pub fn hulk_result(&mut self, def: &StrategyDef, id: u32, claim: Option<&ClaimReport>, result: &str) {
        let Some(h) = self.hulk(id).cloned() else { return };
        let end = claim.map(|c| c.end).unwrap_or(match result {
            "win" => ClaimEnd::Ours,
            "lose" => ClaimEnd::Theirs,
            _ => ClaimEnd::Adrift,
        });
        let Some(c) = self.contacts.iter().find(|c| c.id == id).cloned() else {
            return self.hulks.retain(|h| h.contact != id);
        };
        if end == ClaimEnd::Adrift {
            if let (Some(r), Some(h)) = (claim, self.hulks.iter_mut().find(|h| h.contact == id)) {
                h.hull = r.hull;
            }
            return;
        }
        self.hulks.retain(|h| h.contact != id);
        self.contacts.retain(|c| c.id != id);
        let name = &def.raids[c.raid].name;
        match (h.own, end) {
            (false, ClaimEnd::Ours) => {
                let Some(t) = hulk_kind(def, &h).and_then(|k| k.joins) else { return };
                let at = self.nearest_system(c.pos);
                let new = self.commission(def, t, at, self.hours);
                let hull = claim.map_or(h.hull, |r| r.hull).clamp(0.05, 1.0);
                if let Some(b) = self.bases.last_mut() {
                    b.hull = def.base_types[t].hull * hull;
                }
                let text =
                    format!("{new}, a {}, has joined the fleet at {}", def.base_types[t].name, self.systems[at].name);
                self.log(text.clone());
                self.notices.push(text);
            }
            // (Lost in a battle that told nothing of her.)
            (true, ClaimEnd::Theirs | ClaimEnd::Destroyed) => {
                if let Some(b) = c.target_base {
                    self.lose_hulk(def, b, &mut Vec::new());
                }
            }
            (true, _) => {}
            (false, _) => self.log(format!("{name}: gone")),
        }
    }

    /// Nobody has come for these in time. (Their contacts are off the map already.)
    pub(super) fn hulks_fetched(&mut self, def: &StrategyDef, gone: &[Contact], events: &mut Vec<Event>) {
        // The highest first: losing one moves those after it down.
        let of = |c: &&Contact| self.hulk(c.id).is_some_and(|h| h.own);
        let mut own: Vec<usize> = gone.iter().filter(of).filter_map(|c| c.target_base).collect();
        own.sort_unstable_by(|a, b| b.cmp(a));
        self.hulks.retain(|h| !gone.iter().any(|c| c.id == h.contact));
        for b in own {
            self.lose_hulk(def, b, events);
        }
    }

    /// The player's ship `b` is somebody else's now.
    fn lose_hulk(&mut self, def: &StrategyDef, b: usize, events: &mut Vec<Event>) {
        let text = format!("{} has been towed away by the enemy", self.bases[b].name);
        self.log(text.clone());
        events.push(Event::Notice(text, NoticeKind::Damage));
        self.lose_ship(def, b, events);
    }
}

/// The entry of `hulks:` ship `h` comes under.
fn hulk_kind<'a>(def: &'a StrategyDef, h: &Hulk) -> Option<&'a HulkKind> {
    let d = def.hulks.as_ref()?;
    if h.own {
        d.own.as_ref()
    } else {
        d.class(&h.class)
    }
}

#[cfg(test)]
mod tests;
