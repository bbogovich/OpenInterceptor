//! # Ambushes: attacks on the player's squadrons between the stars (`ambushes:`)
//!
//! Every other attack in the campaign is a *contact*: something the radar finds, that crosses
//! the map and that the player decides to meet or not. An ambush is the opposite. Nothing is
//! on the map, nobody is told, and while a squadron is under way between two systems the
//! enemy is suddenly there: the next thing that happens is the battle.
//!
//! The rule ([`AmbushDef`]) says how likely that is for each hour under way and which `raids:`
//! may do it. The contact is made only at the moment it strikes, on the very spot, because
//! everything after that (briefing, battle, losses, salvage) works with contacts. Whoever wins
//! goes on with the orders they had ([`Orders`]); everyone else turns for home.

use super::{distance, Campaign, Contact, Event};
use crate::content::strategy::{AmbushDef, StrategyDef};

/// What a craft was doing when it was ambushed, to go on with afterwards.
#[derive(Debug, Clone, PartialEq)]
pub struct Orders {
    /// The contact it was flying to (`u32::MAX`: home), or a patrol's own number.
    pub target: u32,
    pub patrol: Option<[f32; 2]>,
    /// The stars it still had to pass.
    pub route: Vec<[f32; 2]>,
}

impl Campaign {
    /// Whether the battle with contact `id` is an ambush: it cannot be declined.
    pub fn is_ambush(&self, id: u32) -> bool {
        self.sprung == Some(id)
    }

    /// The prompt's text: who was attacked, by whom, and between which stars.
    pub fn ambush_text(&self, def: &StrategyDef, id: u32) -> String {
        let (Some(a), Some(c)) = (&def.ambushes, self.contact(id)) else { return String::new() };
        // The two nearest stars that the player knows of, for the place.
        let mut stars: Vec<_> = self.systems.iter().filter(|s| !s.hidden).collect();
        stars.sort_by(|x, y| distance(x.pos, c.pos).total_cmp(&distance(y.pos, c.pos)));
        let place = match stars[..] {
            [one, two, ..] => format!("{} and {}", one.name, two.name),
            [one] => one.name.clone(),
            [] => String::new(),
        };
        let lead = self.battle_party(def, id).first().map_or("", |&k| self.craft[k].name.as_str());
        a.text.replace("{craft}", lead).replace("{enemy}", &def.raids[c.raid].name).replace("{place}", &place)
    }

    /// One slice of `dt` hours: any squadron between the stars may be ambushed.
    pub(super) fn spring_ambush(&mut self, def: &StrategyDef, dt: f64, events: &mut Vec<Event>) {
        let Some(a) = &def.ambushes else { return };
        // The last one is over once its contact has gone.
        if self.sprung.is_some_and(|id| self.contact(id).is_none()) {
            self.sprung = None;
        }
        let quiet = self.ambushed_at.is_some_and(|h| self.hours < h + a.gap as f64);
        // One battle at a time: a squadron that meets its contact in this slice goes first.
        if quiet || self.sprung.is_some() || events.iter().any(|e| matches!(e, Event::Battle { .. })) {
            return;
        }
        // For a whole slice: the chance that it does not stay quiet for `dt` hours.
        let chance = 1.0 - (1.0 - a.chance).powf(dt as f32);
        for squad in self.between_stars(def, a) {
            if self.roll() >= chance {
                continue;
            }
            // Who may be about: hostile, no longer a secret, and able to be there yet.
            // (One closure for both questions: `holds` needs `self` mutably, for its dice.)
            let may = |r: &usize| {
                let x = &def.raids[*r];
                a.raids.contains(&x.id) && self.raids_allowed(def, &x.faction) && self.holds(def, x.requires.as_ref())
            };
            let open: Vec<usize> = (0..def.raids.len()).filter(may).collect();
            if open.is_empty() {
                return;
            }
            let raid = open[((self.roll() * open.len() as f32) as usize).min(open.len() - 1)];
            // (Raiders who like the player let most squadrons pass.)
            if self.called_off(def, &def.raids[raid].faction, true) {
                return;
            }
            self.strike_squadron(raid, &squad, events);
            return;
        }
    }

    /// The squadrons that are between two stars, each as its craft. Transports alone are left
    /// in peace: nobody aboard could fight.
    fn between_stars(&self, def: &StrategyDef, a: &AmbushDef) -> Vec<Vec<usize>> {
        let mut squads: Vec<Vec<usize>> = Vec::new();
        for k in 0..self.craft.len() {
            let Some((id, pos)) = self.craft[k].away else { continue };
            let near = |p: [f32; 2]| distance(p, pos) < a.clear;
            let safe =
                self.systems.iter().any(|s| near(s.pos)) || (0..self.bases.len()).any(|b| near(self.base_pos(b)));
            if safe || self.fighting(id) || self.craft[k].adrift {
                continue;
            }
            // Those that fly together: the same orders, at the same place. (Everyone on the way
            // home has the same target, wherever they come from.)
            let together = |s: &&mut Vec<usize>| {
                self.craft[s[0]].away.is_some_and(|(other, at)| other == id && distance(at, pos) < 1.0)
            };
            match squads.iter_mut().find(together) {
                Some(s) => s.push(k),
                None => squads.push(vec![k]),
            }
        }
        squads.retain(|s| s.iter().any(|&k| !self.is_transport(def, k)));
        squads
    }

    /// Raid `raid` falls upon the craft `squad`, where they are.
    fn strike_squadron(&mut self, raid: usize, squad: &[usize], events: &mut Vec<Event>) {
        let Some((_, pos)) = self.craft[squad[0]].away else { return };
        let id = self.next_contact;
        self.next_contact += 1;
        self.contacts.push(Contact {
            id,
            raid,
            pos,
            dest: pos,
            target_base: None,
            detected: true,
            route: Vec::new(),
            plan: None,
            piece: None,
            leaves_at: None,
        });
        for &k in squad {
            let c = &mut self.craft[k];
            let target = c.away.map_or(u32::MAX, |(t, _)| t);
            // (`take` leaves an empty list or `None` behind: the craft has no orders now.)
            c.resumes = Some(Orders { target, patrol: c.patrol.take(), route: std::mem::take(&mut c.route) });
            c.away = Some((id, pos));
        }
        self.sprung = Some(id);
        self.ambushed_at = Some(self.hours);
        self.alarmed();
        self.log("Ambush!".into());
        events.push(Event::Battle { contact: id });
    }

    /// The battle with contact `id` is over. If it was an ambush the raiders are gone, however
    /// it went, and the craft `party` get their orders back: after a victory to go on, else to
    /// go home.
    pub(super) fn after_ambush(&mut self, def: &StrategyDef, id: u32, party: &[usize], won: bool) {
        if self.sprung != Some(id) {
            return;
        }
        self.sprung = None;
        self.contacts.retain(|c| c.id != id);
        self.tow_home(party);
        for &k in party {
            let Some(o) = self.craft[k].resumes.take() else { continue };
            let Some((_, pos)) = self.craft[k].away else { continue };
            // What they were after may have gone in the meantime.
            let goes_on = o.patrol.is_some() || o.target == u32::MAX || self.contact(o.target).is_some();
            if won && goes_on && !self.craft[k].adrift {
                let c = &mut self.craft[k];
                (c.away, c.patrol, c.route) = (Some((o.target, pos)), o.patrol, o.route);
            } else {
                self.turn(def, k, u32::MAX, self.base_pos(self.craft[k].base));
            }
        }
    }

    /// Contact `id` has been fought without the player: it counts as an encounter all the same.
    /// (Of a battle the player flew, the classes that were there tell more.)
    pub fn met_contact(&mut self, def: &StrategyDef, id: u32) {
        if let Some(raid) = self.contact(id).map(|c| c.raid) {
            self.encountered(&def.raids[raid].faction);
        }
    }

    /// The player has fought craft of `faction`: `encounters(<faction>)` counts it.
    pub fn encountered(&mut self, faction: &str) {
        self.count(&format!("encounter({faction})"), 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::save::{read, write, PackRef};
    use crate::content::strategy::tests::{build, SAMPLE};

    /// The sample campaign with an ambush in every hour under way, and two craft on their way
    /// home from half way to the next star.
    fn campaign(rule: &str) -> (StrategyDef, Campaign) {
        let text = SAMPLE.replace(
            "raids:\n",
            "raids:\n  lurkers: {mission: m2, faction: enemy, chance: 0%, target: system, speed: 100, strikes: false}\n",
        ) + rule;
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        for k in &mut c.craft {
            (k.away, k.leads) = (Some((u32::MAX, [1500.0, 0.0])), false);
        }
        c.craft[0].leads = true;
        (d, c)
    }

    const ALWAYS: &str =
        "ambushes: {chance: 100%, gap: 4d, clear: 200, raids: [lurkers], text: \"{craft}: {enemy}, {place}\"}\n";

    #[test]
    fn a_squadron_between_stars_is_attacked_without_any_word_of_it() {
        let (d, mut c) = campaign(ALWAYS);
        let events = c.advance(&d, 0.1);
        let Some(Event::Battle { contact }) = events.last() else { panic!("{events:?}") };
        assert_eq!(events.len(), 1, "no notice and no sighting before it: {events:?}");
        assert!(c.is_ambush(*contact));
        assert_eq!(c.battle_party(&d, *contact), [0, 1], "everyone who was there");
        assert_eq!(c.battle_mission(&d, *contact).as_deref(), Some("m2"));
        assert_eq!(c.ambush_text(&d, *contact), format!("{}: lurkers, a and b", c.craft[0].name));
    }

    #[test]
    fn whoever_wins_goes_on_and_the_others_turn_for_home() {
        for (result, target) in [("win", 77), ("retreat", u32::MAX)] {
            let (d, mut c) = campaign(ALWAYS);
            c.launch(&d, 0);
            c.contacts[0].id = 77;
            c.contacts[0].pos = [3000.0, 0.0];
            c.craft.iter_mut().for_each(|k| k.away = Some((77, [1500.0, 0.0])));
            let mut events = Vec::new();
            c.spring_ambush(&d, 1.0, &mut events);
            let Some(Event::Battle { contact }) = events.pop() else { panic!() };
            c.battle_result(&d, contact, result, &[], 0);
            assert!(c.contact(contact).is_none(), "{result}: they are gone either way");
            assert!(c.contact(77).is_some());
            for k in &c.craft {
                assert_eq!((k.away.unwrap().0, &k.resumes), (target, &None), "{result}");
            }
            // Not again for some days, although they are still out there.
            c.spring_ambush(&d, 1.0, &mut events);
            assert!(events.is_empty() && !c.is_ambush(contact));
            c.hours += 97.0;
            c.spring_ambush(&d, 1.0, &mut events);
            assert_eq!(events.len(), 1);
        }
    }

    #[test]
    fn near_a_star_or_with_nobody_to_do_it_the_flight_is_quiet() {
        let quiet = |d: &StrategyDef, c: &mut Campaign| {
            let mut events = Vec::new();
            c.spring_ambush(d, 1.0, &mut events);
            events.is_empty() && c.contacts.is_empty()
        };
        let (d, mut c) = campaign(ALWAYS);
        c.craft.iter_mut().for_each(|k| k.away = Some((u32::MAX, [2900.0, 0.0])));
        assert!(quiet(&d, &mut c), "within `clear` of a star");
        c.craft.iter_mut().for_each(|k| k.away = None);
        assert!(quiet(&d, &mut c), "in their hangar");
        let (d, mut c) = campaign("");
        assert!(quiet(&d, &mut c), "no rule");
        let never = ALWAYS.replace("raids: [lurkers]", "raids: []");
        let (d, mut c) = campaign(&never);
        assert!(quiet(&d, &mut c), "nobody");
        let bad = SAMPLE.to_string() + "ambushes: {raids: [nobody]}\n";
        assert!(build(&bad).1.iter().any(|e| e.contains("no raid 'nobody'")));
    }

    #[test]
    fn a_game_saved_in_the_middle_of_it_goes_on_with_the_battle() {
        let (d, mut c) = campaign(ALWAYS);
        c.craft[0].patrol = Some([1500.0, 10.0]);
        c.craft[0].route = vec![[3000.0, 0.0]];
        c.spring_ambush(&d, 1.0, &mut Vec::new());
        c.notices.clear();
        let packs = [PackRef { id: "default".into(), version: "1".into() }];
        let mut back = read(&write(&c, &d, "default", &packs), &d, &packs).unwrap();
        assert_eq!((back.sprung, back.ambushed_at), (c.sprung, c.ambushed_at));
        assert_eq!(back.craft[0].resumes, c.craft[0].resumes);
        assert_eq!(back.craft[1].resumes, c.craft[1].resumes);
        let events = back.advance(&d, 0.1);
        assert!(events.contains(&Event::Battle { contact: c.sprung.unwrap() }), "{events:?}");
    }

    #[test]
    fn encounters_are_counted_by_faction() {
        let (d, mut c) = campaign(ALWAYS);
        c.spring_ambush(&d, 1.0, &mut Vec::new());
        c.met_contact(&d, c.sprung.unwrap());
        c.encountered("enemy");
        c.encountered("others");
        assert_eq!(c.figure("encounter(enemy)"), 2.0);
    }

    /// The default campaign: the first chapter waits for three fights with the pirates, and
    /// they come often enough that it does not wait for ever.
    #[test]
    fn chapter_one_comes_after_three_encounters_with_pirates() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        })
        .unwrap();
        let d = content.rules.strategy.as_ref().unwrap();
        let ch01 = d.story.event("ch01").unwrap();
        let mut days = Vec::new();
        for seed in 1..=12 {
            let mut c = Campaign::new(d, 1, seed);
            while c.story.fired[ch01] == 0 && c.hours < 90.0 * 24.0 {
                let until = c.hours / 24.0 + 1.0;
                c = crate::campaign::autoplay_with(d, None, c, until);
            }
            assert!(c.figure("encounter(raiders)") >= 3.0, "seed {seed}");
            days.push((c.hours / 24.0) as u32);
        }
        days.sort_unstable();
        println!("chapter 1 on day {days:?}");
        assert!(days[0] >= 8 && days[11] < 60, "{days:?}");
    }
}
