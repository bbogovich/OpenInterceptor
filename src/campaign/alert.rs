//! # Alert: is there an enemy about?
//!
//! One question about the map, asked by the music of the strategy screens: does the player see
//! an enemy that is up to something? Almost everything among the campaign's
//! [`contacts`](Campaign::contacts) is an enemy, but some of it lies where it is for weeks, or
//! years, and nobody can be tense for that long. So the answer leaves out what only is there.
//! Nothing here changes the campaign.

use super::{Campaign, Contact};
use crate::content::strategy::StrategyDef;

impl Campaign {
    /// Whether the player sees a hostile contact on the map now ([`Campaign::in_sight`]).
    pub fn enemy_in_sight(&self, def: &StrategyDef) -> bool {
        // (`any` stops at the first one found.)
        self.contacts.iter().any(|c| self.in_sight(def, c) && self.is_threat(def, c))
    }

    /// Whether contact `c` is an enemy that is up to something. It is not:
    ///
    /// * a raid that `stays`: a hidden outpost, a prison, a place of the story;
    /// * a place of the rival's that the player's own craft are on their way to attack;
    /// * a visitor passing through, until it falls on something;
    /// * one of a faction that is not hostile, where the campaign's relations can change.
    fn is_threat(&self, def: &StrategyDef, c: &Contact) -> bool {
        // (`get`, not `[…]`: a contact whose raid is unknown is no reason to stop the game.)
        let Some(raid) = def.raids.get(c.raid) else { return false };
        if raid.stays.is_some() || self.aliens.assaults.iter().any(|a| a.contact == c.id) {
            return false;
        }
        if self.is_visitor(c.id) && !self.besieging(c.id) {
            return false;
        }
        // The same rule as for the sides in a battle: a faction without a standing is an enemy.
        match &def.story.relations {
            Some(r) if r.dynamic => {
                let standing = self.story.standing.iter().find(|(f, _)| *f == raid.faction);
                standing.is_none_or(|(_, v)| r.stance(*v) == "hostile")
            }
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::visitors::Tour;
    use super::*;
    use crate::content::rules::Ruleset;

    /// The rules of the default campaign.
    fn default_rules() -> Ruleset {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        });
        content.unwrap().rules
    }

    /// A new campaign with nothing on the map but one detected contact of raid `raid`, at the
    /// first base.
    fn with(def: &StrategyDef, raid: &str) -> Campaign {
        let mut c = Campaign::new(def, 0, 1);
        let pos = c.systems[c.bases[0].system].pos;
        c.contacts = vec![Contact {
            id: 9000,
            raid: def.raids.iter().position(|r| r.id == raid).unwrap(),
            pos,
            dest: pos,
            target_base: None,
            detected: true,
            route: Vec::new(),
            plan: None,
            piece: None,
            leaves_at: None,
        }];
        c
    }

    #[test]
    fn raiders_count_once_the_sensors_have_them() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        for raid in ["saucer_raid", "comet_ambush", "courier_run"] {
            let mut c = with(d, raid);
            assert!(c.enemy_in_sight(d), "{raid}");
            c.contacts[0].detected = false;
            assert!(!c.enemy_in_sight(d), "{raid} unseen");
        }
        let mut c = with(d, "saucer_raid");
        c.contacts.clear();
        assert!(!c.enemy_in_sight(d), "an empty map");
    }

    #[test]
    fn what_only_lies_there_does_not_count() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        for raid in ["flagship", "eclipse_engine", "hidden_outpost", "prison_camp", "static_buoy"] {
            assert!(!with(d, raid).enemy_in_sight(d), "{raid}");
        }
        // Nor does what the player attacks: a contact made for the player's own craft.
        let mut c = with(d, "saucer_raid");
        c.aliens.assaults.push(super::super::aliens::Assault { contact: 9000, base: false, system: 0 });
        assert!(!c.enemy_in_sight(d));
    }

    #[test]
    fn a_visitor_counts_only_while_it_attacks() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let mut c = with(d, "visitor_craft");
        let home = [0.0, 0.0];
        c.visitors.tours.push(Tour { contact: 9000, stops: Vec::new(), home, until: None, leaving: false });
        assert!(!c.enemy_in_sight(d));
        // It is where the base's system is; now so is a mine, and the visitor fires on it.
        let mut mine = super::super::logistics::Facility::new(0, c.bases[0].system, 0.0, None);
        mine.raider = Some(9000);
        c.logistics.facilities.push(mine);
        assert!(c.enemy_in_sight(d));
    }

    #[test]
    fn a_faction_that_has_made_peace_does_not_count() {
        let rules = default_rules();
        let d = rules.strategy.as_ref().unwrap();
        let mut c = with(d, "comet_ambush");
        c.story.standing.iter_mut().find(|(f, _)| f == "raiders").unwrap().1 = 50.0;
        assert!(!c.enemy_in_sight(d));
        c.story.standing.retain(|(f, _)| f != "raiders");
        assert!(c.enemy_in_sight(d), "one nobody has relations with is an enemy");
    }
}
