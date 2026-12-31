//! # Offers: what comes again, and where from (`after:`, `every:`, `jumps:`, places)
//!
//! A mission's `offer:` block ([`crate::content::offers`]) is written out as a raid or an event
//! while the rules load, so there is little to run here. This module holds what raids and events
//! could not say before:
//!
//! - **`after:`** — once a raid was on the map, or the mission of an event was put to the player,
//!   whether it may come again depends on how it ended. [`OfferState`] remembers that, by the id
//!   of the raid or event. (By id and not by its place in the rules' list: a mod that is added or
//!   taken away between two games then needs no translation of the save.)
//! - **where a flight starts and goes** when that is a number of lanes, a faction or a kind of
//!   facility instead of a star.
//!
//! None of it draws from the campaign's dice unless a raid uses one of those keys: a campaign
//! without them plays the same, throw for throw, as before they existed.

use super::{Campaign, Event};
use crate::content::offers::After;
use crate::content::story::EventDef;
use crate::content::strategy::{Raid, StrategyDef};

/// How an offer stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// On the map, or put to the player.
    Open,
    Won,
    /// Lost, declined or missed.
    Lost,
    /// Nobody was there to fly it: it counts as not offered.
    Unflown,
}

impl Standing {
    /// All of them with the word a save uses.
    const WORDS: [(Standing, &'static str); 4] =
        [(Standing::Open, "open"), (Standing::Won, "won"), (Standing::Lost, "lost"), (Standing::Unflown, "unflown")];

    /// The word for it.
    pub fn word(self) -> &'static str {
        Self::WORDS.iter().find(|(s, _)| *s == self).map_or("open", |(_, w)| w)
    }

    /// Reads the word.
    pub fn parse(word: &str) -> Option<Standing> {
        Self::WORDS.iter().find(|(_, w)| *w == word).map(|(s, _)| *s)
    }
}

/// What the campaign remembers of a raid or event with `after:`.
#[derive(Debug, Clone, PartialEq)]
pub struct OfferState {
    /// The raid's or event's id.
    pub id: String,
    pub standing: Standing,
    /// The hour it came to stand so.
    pub at: f64,
    /// A raid: how often it had been beaten when it set out.
    pub wins: u32,
}

impl Campaign {
    /// The steps of arc `a` done so far, without the chapters that missions with `offer:` put in:
    /// `arc(serial) >= 5` goes on meaning the campaign's own fifth step, whatever mods are there.
    pub(super) fn steps_told(&self, def: &StrategyDef, a: usize) -> usize {
        let (steps, next) = (&def.story.arcs[a].steps, self.story.arc_step[a]);
        let offered = |e: usize| def.offers.iter().any(|o| o.id == def.story.events[e].id);
        if !steps.iter().any(|&e| offered(e)) {
            return next;
        }
        // (One behind the arc's place counts if it was told: an old save goes back to a chapter
        // that a new mod put in before it.)
        steps.iter().enumerate().filter(|&(k, &e)| !offered(e) && (k < next || self.story.fired[e] > 0)).count()
    }

    /// Whether what `after` says lets the raid or event `id` come now.
    pub(super) fn may_come(&self, id: &str, after: Option<&After>) -> bool {
        let Some(after) = after else { return true };
        let Some(o) = self.story.offers.iter().find(|o| o.id == id) else { return true };
        let again = match o.standing {
            Standing::Open => return false,
            Standing::Won => after.won,
            Standing::Lost => after.lost,
            Standing::Unflown => true,
        };
        again && self.hours >= o.at + after.rest as f64
    }

    /// Notes how the offer `id` stands now.
    fn note_offer(&mut self, id: &str, standing: Standing, wins: u32) {
        self.story.offers.retain(|o| o.id != id);
        self.story.offers.push(OfferState { id: id.to_string(), standing, at: self.hours, wins });
    }

    /// Raid `r` has just appeared on the map.
    pub(super) fn raid_set_out(&mut self, def: &StrategyDef, r: usize) {
        if def.raids[r].after.is_some() {
            let wins = self.raid_wins.get(r).copied().unwrap_or(0);
            self.note_offer(&def.raids[r].id, Standing::Open, wins);
        }
    }

    /// Event `ev` has put its mission to the player.
    pub(super) fn event_offered(&mut self, ev: &EventDef) {
        if ev.after.is_some() {
            self.note_offer(&ev.id, Standing::Open, 0);
        }
    }

    /// Settles the raids that have left the map: beaten if they were beaten once more than when
    /// they set out, else lost or missed.
    pub(super) fn settle_raids(&mut self, def: &StrategyDef) {
        for k in 0..self.story.offers.len() {
            let o = &self.story.offers[k];
            if o.standing != Standing::Open {
                continue;
            }
            let Some(r) = def.raids.iter().position(|r| r.id == o.id) else { continue };
            if self.contacts.iter().any(|c| c.raid == r) {
                continue;
            }
            let won = self.raid_wins.get(r).is_some_and(|w| *w > o.wins);
            let now = self.hours;
            let o = &mut self.story.offers[k];
            (o.standing, o.at) = (if won { Standing::Won } else { Standing::Lost }, now);
        }
    }

    /// The mission `mission`, which an event may have offered, came to `result`: a battle's
    /// result, `declined`, or `no craft`. (A chapter's result goes to `chapter_flown`.)
    pub fn offer_flown(&mut self, def: &StrategyDef, mission: &str, result: &str) {
        let offers = |ev: &&EventDef| ev.after.is_some() && ev.offers().is_some_and(|(m, _)| m == mission);
        for ev in def.story.events.iter().filter(offers) {
            let open = |o: &OfferState| o.id == ev.id && o.standing == Standing::Open;
            if !self.story.offers.iter().any(open) {
                continue;
            }
            let standing = match result {
                "win" => Standing::Won,
                "no craft" => Standing::Unflown,
                _ => Standing::Lost,
            };
            // One that waits at the base is still there after a defeat, unless it is to be flown
            // only once.
            if ev.offers().is_some_and(|(_, waits)| waits) && standing != Standing::Won {
                let gone = standing == Standing::Lost && ev.after.is_some_and(|a| !a.lost);
                if !gone {
                    continue;
                }
                self.story.assignments.retain(|m| m != mission);
            }
            self.note_offer(&ev.id, standing, 0);
        }
    }

    /// The offers that were put to the player when the game was saved and have no answer yet.
    pub(super) fn unanswered(&self, def: &StrategyDef) -> Vec<Event> {
        let mut out = Vec::new();
        for o in self.story.offers.iter().filter(|o| o.standing == Standing::Open) {
            let Some(ev) = def.story.events.iter().find(|e| e.id == o.id && e.after.is_some()) else { continue };
            // (One that waits is in the menu of the base's star.)
            let Some((mission, false)) = ev.offers() else { continue };
            if let Some((title, text)) = ev.card() {
                out.push(Event::Card { title: title.to_string(), text: text.to_string() });
            }
            out.push(Event::Mission { mission: mission.to_string() });
        }
        out
    }

    /// Whether what event `ev` brings may be put to the player now (`every:`): not in the peace
    /// after an alarm, not together with another offer, and not while nobody could fly it.
    pub(super) fn good_moment(&self, def: &StrategyDef, ev: &EventDef, events: &[Event]) -> bool {
        let asked = events.iter().any(|e| matches!(e, Event::Mission { .. } | Event::Choice { .. }));
        let flown_now = ev.offers().is_some_and(|(_, waits)| !waits);
        !asked && !self.calm(def) && (!flown_now || self.ready_craft().is_some())
    }

    // --- Where from and where to ---------------------------------------------------------

    /// Draws one of `list`; no throw of the dice where there is no choice.
    fn one_of(&mut self, list: &[usize]) -> Option<usize> {
        match list {
            [] => None,
            [one] => Some(*one),
            _ => {
                let k = (self.roll() * list.len() as f32) as usize;
                Some(list[k.min(list.len() - 1)])
            }
        }
    }

    /// The systems with a finished facility of type `kind`, whoever owns it; `None` if that is no
    /// facility type.
    fn places_of_kind(&self, def: &StrategyDef, kind: &str) -> Option<Vec<usize>> {
        let t = def.logistics.as_ref()?.facility_types.iter().position(|t| t.id == kind)?;
        let mut out: Vec<usize> = self
            .logistics
            .facilities
            .iter()
            .filter(|f| f.ftype == t && f.ready_at <= self.hours && f.condition > 0.0)
            .map(|f| f.system)
            .collect();
        out.sort_unstable();
        out.dedup();
        Some(out)
    }

    /// The systems where `faction` is at home: a company's finished facilities, the rival's bases
    /// and outposts, and the stars its other raids set out from.
    fn places_of_faction(&self, def: &StrategyDef, faction: &str) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        if let Some(l) = &def.logistics {
            let owner = l.corporations.iter().position(|c| c.id == faction);
            let theirs = |f: &&super::logistics::Facility| {
                owner.is_some() && f.site.as_ref().map(|s| s.owner) == owner && f.ready_at <= self.hours
            };
            out.extend(self.logistics.facilities.iter().filter(theirs).map(|f| f.system));
        }
        // The rules do not name the side that owns `alien_bases:`; it is whoever flies its raids.
        if def.raids.iter().any(|r| r.faction == faction && super::step::planned_raid(def, &r.id)) {
            out.extend(self.aliens.bases.iter().map(|b| b.system));
            out.extend(self.aliens.outposts.iter().map(|o| o.system));
        }
        let homes = def.raids.iter().filter(|r| r.faction == faction).filter_map(|r| r.from.as_ref());
        out.extend(homes.filter_map(|id| self.systems.iter().position(|s| s.id == *id)));
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Whether raid `raid` has somewhere to go: false only while it is meant for a kind of
    /// facility and there is none.
    pub(super) fn has_a_target(&self, def: &StrategyDef, raid: &Raid) -> bool {
        let Some(at) = &raid.at else { return true };
        self.systems.iter().any(|s| s.id == *at) || self.places_of_kind(def, at).is_none_or(|p| !p.is_empty())
    }

    /// The system that `raids.<id>.at` stands for in this flight.
    pub(super) fn raid_goal(&mut self, def: &StrategyDef, raid: &Raid) -> Option<usize> {
        let at = raid.at.as_ref()?;
        if let Some(s) = self.systems.iter().position(|s| s.id == *at) {
            return Some(s);
        }
        let places = self.places_of_kind(def, at)?;
        self.one_of(&places)
    }

    /// The system that `raid`, on its way to `to`, sets out from, as far as it says so itself
    /// (`from`, `jumps`).
    pub(super) fn raid_start(&mut self, def: &StrategyDef, raid: &Raid, to: usize) -> Option<usize> {
        if let Some(from) = &raid.from {
            if let Some(s) = self.systems.iter().position(|s| s.id == *from) {
                return Some(s);
            }
            let mut places = self.places_of_faction(def, from);
            places.retain(|&s| s != to && (!Self::by_lanes(def) || self.rival_reaches(def, s, to)));
            return self.one_of(&places);
        }
        let stars = self.stars_away(def, to, raid.jumps?);
        self.one_of(&stars)
    }

    /// The systems `lanes` lanes from system `to`, by any lane; when there is none, those that are
    /// as far as one can get, but no farther. A star where the player has a base does not count.
    pub(super) fn stars_away(&self, def: &StrategyDef, to: usize, lanes: u32) -> Vec<usize> {
        let ends: Vec<(usize, usize)> = (0..def.map.lanes.len()).filter_map(|l| self.lane_ends(def, l)).collect();
        let far = crate::content::strategy::lanes_from(self.systems.len(), &ends, to);
        let open = |s: usize| s != to && !self.bases.iter().any(|b| b.system == s);
        let reach: Vec<(usize, u32)> = (0..far.len()).filter(|&s| open(s)).filter_map(|s| Some((s, far[s]?))).collect();
        // The nearest to the wish from below; else (bases on all the near ones) from above.
        let below = reach.iter().map(|(_, n)| *n).filter(|n| *n <= lanes).max();
        let Some(n) = below.or(reach.iter().map(|(_, n)| *n).min()) else { return Vec::new() };
        reach.iter().filter(|(_, k)| *k == n).map(|(s, _)| *s).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::save;
    use crate::content::offers::tests::{battle, sound};

    /// The war of the offers' own tests with one more mission, and a campaign in it.
    fn world(offer: &str) -> (StrategyDef, Campaign) {
        let (_, d) = sound(&[&battle("x", offer)]);
        let mut c = Campaign::new(&d, 0, 7);
        // Its two pilots are in their craft.
        c.pilots.iter_mut().enumerate().for_each(|(k, p)| p.craft = Some(k));
        (d, c)
    }

    /// Runs hour by hour until `stop`, for at most `days`; the hour it was, if it was.
    fn until(c: &mut Campaign, d: &StrategyDef, days: f64, stop: impl Fn(&Campaign, &[Event]) -> bool) -> Option<f64> {
        let end = c.hours + days * 24.0;
        while c.hours < end {
            let events = c.advance(d, 1.0);
            if stop(c, &events) {
                return Some(c.hours);
            }
        }
        None
    }

    fn on_map(c: &Campaign, _: &[Event]) -> bool {
        !c.contacts.is_empty()
    }

    fn asked(_: &Campaign, events: &[Event]) -> bool {
        events.iter().any(|e| matches!(e, Event::Mission { mission } if mission == "x"))
    }

    fn star(c: &Campaign, id: &str) -> usize {
        c.systems.iter().position(|s| s.id == id).unwrap()
    }

    /// The star contact 0 sets out from.
    fn start_of(d: &StrategyDef, c: &mut Campaign) -> String {
        let r = d.raids.iter().position(|r| r.id == "offer_x").unwrap();
        c.contacts.clear();
        c.launch(d, r);
        let pos = c.contacts[0].pos;
        c.systems.iter().find(|s| s.pos == pos).map(|s| s.id.clone()).unwrap_or_default()
    }

    #[test]
    fn a_contact_that_was_missed_comes_again_and_one_that_was_beaten_does_not() {
        let offer = "{by: contact, every: 1d, chance: 100%, months: [1, 99], after: {rest: 4d}, approach: {from: c, speed: 1000}}";
        let (d, mut c) = world(offer);
        let first = until(&mut c, &d, 60.0, on_map).unwrap();
        assert!((720.0..750.0).contains(&first), "not in month 0: {first}");
        // Nobody goes out to meet it: it arrives and is gone.
        let gone = until(&mut c, &d, 5.0, |c, _| c.contacts.is_empty()).unwrap();
        c.advance(&d, 1.0); // (settled with the next hour's raids)
        assert_eq!(c.story.offers[0].standing, Standing::Lost);
        let again = until(&mut c, &d, 20.0, on_map).unwrap();
        assert!((gone + 96.0..gone + 96.0 + 25.0).contains(&again), "after its rest: {gone} {again}");
        // A battle that is broken off settles nothing: it is still there.
        let id = c.contacts[0].id;
        c.battle_result(&d, id, "retreat", &[], 0);
        assert_eq!(c.story.offers[0].standing, Standing::Open);
        // Saved and loaded in between, then beaten: that was all.
        let mut c = save::read(&save::write(&c, &d, "t", &[]), &d, &[]).unwrap();
        c.battle_result(&d, id, "win", &[], 1);
        assert!(until(&mut c, &d, 60.0, on_map).is_none());
        assert_eq!(c.story.offers[0].standing, Standing::Won);
        assert_eq!(c.story.offers.len(), 1);
    }

    #[test]
    fn a_contact_may_come_again_after_a_victory_only() {
        let offer = "{by: contact, every: 1d, chance: 100%, after: {lost: never, won: again, rest: 2d}, approach: {from: c, speed: 1000}}";
        let (d, mut c) = world(offer);
        until(&mut c, &d, 5.0, on_map).unwrap();
        let id = c.contacts[0].id;
        c.battle_result(&d, id, "win", &[], 1);
        assert!(until(&mut c, &d, 5.0, on_map).is_some());
        // This one gets through.
        assert!(until(&mut c, &d, 5.0, |c, _| c.contacts.is_empty()).is_some());
        assert!(until(&mut c, &d, 60.0, on_map).is_none());
    }

    #[test]
    fn a_place_lies_at_its_star_and_goes() {
        let (d, mut c) =
            world("{by: place, every: 1d, chance: 100%, after: {lost: never}, approach: {to: science_station, stays: 3d, known: yes}}");
        let came = until(&mut c, &d, 10.0, on_map).unwrap();
        let there = c.systems[star(&c, "f")].pos;
        assert_eq!((c.contacts[0].pos, c.contacts[0].dest), (there, there), "where the scholars have theirs");
        assert!(c.contacts[0].detected);
        let went = until(&mut c, &d, 10.0, |c, _| c.contacts.is_empty()).unwrap();
        assert!((72.0..=74.0).contains(&(went - came)), "{}", went - came);
        assert!(until(&mut c, &d, 60.0, on_map).is_none());
    }

    #[test]
    fn nothing_comes_to_a_kind_of_place_that_does_not_exist_yet() {
        let (d, mut c) = world("{by: contact, every: 1d, chance: 100%, approach: {to: outpost}}");
        assert!(until(&mut c, &d, 30.0, on_map).is_none());
        let kind = d.logistics.as_ref().unwrap().facility_types.iter().position(|t| t.id == "outpost").unwrap();
        let at = star(&c, "d");
        c.logistics.facilities.push(crate::campaign::logistics::Facility::new(kind, at, 0.0, None));
        assert!(until(&mut c, &d, 5.0, on_map).is_some());
        assert_eq!(c.contacts[0].dest, c.systems[at].pos);
    }

    #[test]
    fn a_flight_sets_out_as_many_lanes_away_as_it_says() {
        // From home: b is 1 lane away, c and f are 2, d is 3 and e is 4.
        for (jumps, stars) in [(1, vec!["b"]), (2, vec!["c", "f"]), (3, vec!["d"]), (9, vec!["e"])] {
            let (d, mut c) = world(&format!("{{by: contact, approach: {{jumps: {jumps}}}}}"));
            let mut seen: Vec<String> = (0..30).map(|_| start_of(&d, &mut c)).collect();
            seen.sort();
            seen.dedup();
            assert_eq!(seen, stars, "{jumps}");
        }
        // Not from under a base of the player's: then from the next star that is nearer.
        let (d, mut c) = world("{by: contact, approach: {jumps: 3, to: home}}");
        let mut second = c.bases[0].clone();
        second.system = star(&c, "d");
        c.bases.push(second);
        assert!(["c", "f"].contains(&start_of(&d, &mut c).as_str()));
    }

    #[test]
    fn a_flight_sets_out_from_a_place_of_a_faction() {
        let (d, mut c) = world("{by: contact, approach: {from: saucers}}");
        assert_eq!(start_of(&d, &mut c), "e", "where their patrols come from");
        let (d, mut c) = world("{by: contact, approach: {from: scholars}}");
        assert_eq!(start_of(&d, &mut c), "f", "their station");
        let (d, mut c) = world("{by: contact, approach: {from: guard}}");
        assert_eq!(start_of(&d, &mut c), "e", "no place: from far away, as without the key");
    }

    /// The dice of a campaign, and what is in its log, after `days`.
    fn played(d: &StrategyDef, days: f64) -> (u64, Vec<String>) {
        let mut c = Campaign::new(d, 0, 11);
        until(&mut c, d, days, |_, _| false);
        (c.rng, c.messages.iter().map(|m| m.text.clone()).collect())
    }

    #[test]
    fn an_offer_whose_time_has_not_come_leaves_the_dice_alone() {
        let (_, without) = sound(&[]);
        for by in ["contact", "message", "chapter"] {
            let (_, with) = sound(&[&battle("x", &format!("{{by: {by}, requires: day > 9000}}"))]);
            assert_eq!(played(&with, 40.0), played(&without, 40.0), "{by}");
        }
    }

    #[test]
    fn a_message_is_offered_declined_lost_and_won() {
        let (d, mut c) =
            world("{by: message, every: 1d, chance: 100%, card: 'Call | Come', after: {rest: 3d}, requires: day >= 2}");
        let first = until(&mut c, &d, 9.0, asked).unwrap();
        assert_eq!(first, 48.0);
        // Put again after loading, as long as there is no answer; and not asked twice meanwhile.
        let loaded = save::read(&save::write(&c, &d, "t", &[]), &d, &[]).unwrap();
        let again = loaded.unsettled(&d);
        assert!(
            matches!(again.as_slice(), [Event::Card { title, .. }, Event::Mission { .. }] if title == "Call"),
            "{again:?}"
        );
        assert!(until(&mut c, &d, 9.0, asked).is_none());
        let mut said_no = c.hours;
        for result in ["declined", "lose"] {
            c.offer_flown(&d, "x", result);
            assert!(!asked(&c, &c.unsettled(&d)));
            let next = until(&mut c, &d, 9.0, asked).unwrap();
            assert!((72.0..=96.0).contains(&(next - said_no)), "{result}: {}", next - said_no);
            said_no = next;
        }
        c.offer_flown(&d, "x", "win");
        assert!(until(&mut c, &d, 60.0, asked).is_none());
    }

    #[test]
    fn a_message_declined_for_good_and_one_that_comes_after_every_victory() {
        let (d, mut c) = world("{by: message, every: 1d, chance: 100%, after: {lost: never, won: again, rest: 1d}}");
        until(&mut c, &d, 5.0, asked).unwrap();
        c.offer_flown(&d, "x", "win");
        assert!(until(&mut c, &d, 5.0, asked).is_some());
        // With no craft at home it was not offered at all: that is not a refusal.
        c.offer_flown(&d, "x", "no craft");
        assert!(until(&mut c, &d, 5.0, asked).is_some());
        c.offer_flown(&d, "x", "declined");
        assert!(until(&mut c, &d, 60.0, asked).is_none());
    }

    #[test]
    fn a_message_waits_for_a_craft_and_never_comes_with_another() {
        let two = [
            battle("x", "{by: message, every: 1d, chance: 100%}"),
            battle("y", "{by: message, every: 1d, chance: 100%}"),
        ];
        let (_, d) = sound(&[&two[0], &two[1]]);
        let mut c = Campaign::new(&d, 0, 7);
        let any = |_: &Campaign, ev: &[Event]| ev.iter().any(|e| matches!(e, Event::Mission { .. }));
        c.pilots.iter_mut().for_each(|p| p.craft = None);
        assert!(until(&mut c, &d, 5.0, any).is_none(), "nobody can fly it");
        c.pilots[0].craft = Some(0);
        let events = c.advance(&d, 1.0);
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Mission { .. })).count(), 1);
        let events = c.advance(&d, 1.0);
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Mission { .. })).count(), 1, "the other an hour later");
    }

    #[test]
    fn one_that_waits_stays_until_it_is_won_or_flown_once() {
        let (d, mut c) = world("{by: message, waits: yes, every: 1d, chance: 100%}");
        until(&mut c, &d, 5.0, asked).unwrap();
        c.offer_flown(&d, "x", "lose");
        assert_eq!(c.story.assignments, ["x"]);
        assert!(until(&mut c, &d, 20.0, asked).is_none(), "it is there already");
        c.assignment_flown("x", "win");
        c.offer_flown(&d, "x", "win");
        assert!(c.story.assignments.is_empty() && until(&mut c, &d, 20.0, asked).is_none());
        let (d, mut c) = world("{by: message, waits: yes, every: 1d, chance: 100%, after: {lost: never}}");
        until(&mut c, &d, 5.0, asked).unwrap();
        c.offer_flown(&d, "x", "lose");
        assert!(c.story.assignments.is_empty(), "flown once");
    }

    #[test]
    fn a_chapter_is_offered_until_it_is_won_and_holds_up_the_next() {
        let (d, mut c) = world("{by: chapter, behind: ch1, after: {rest: 5d}}");
        let first = until(&mut c, &d, 20.0, asked).unwrap();
        for result in ["declined", "lose"] {
            let at = c.hours;
            c.chapter_flown(&d, "The x", "x", result);
            let next = until(&mut c, &d, 20.0, asked).unwrap();
            assert!((120.0..=122.0).contains(&(next - at)), "{result}: its own rest, not the arc's: {}", next - at);
        }
        let ch2 = d.story.event("ch2").unwrap();
        assert!(c.hours > 240.0 && c.story.fired[ch2] == 0, "day 10 is over, and it waits: {first}");
        c.chapter_flown(&d, "The x", "x", "win");
        assert!(until(&mut c, &d, 3.0, |c, _| c.story.fired[ch2] > 0).is_some());
        assert!(until(&mut c, &d, 30.0, asked).is_none());
        // With `lost: never` the story goes on without it.
        let (d, mut c) = world("{by: chapter, behind: ch1, after: {lost: never}}");
        until(&mut c, &d, 20.0, asked).unwrap();
        c.chapter_flown(&d, "The x", "x", "lose");
        assert!(until(&mut c, &d, 20.0, |c, _| c.story.fired[ch2] > 0).is_some());
        assert!(until(&mut c, &d, 30.0, asked).is_none());
    }

    #[test]
    fn a_game_saved_before_the_mod_gets_its_offers() {
        let (_, old) = sound(&[]);
        let mut c = Campaign::new(&old, 0, 7);
        c.pilots.iter_mut().enumerate().for_each(|(k, p)| p.craft = Some(k));
        until(&mut c, &old, 15.0, |_, _| false);
        assert_eq!(c.story.arc_step[0], 2, "the old story is told");
        c.chapter_flown(&old, "Two", "old_battle", "win");
        let text = save::write(&c, &old, "t", &[]);
        assert!(!text.contains("standing: open"), "nothing new in the save of a campaign without offers");
        for (offer, contact) in [
            ("{by: contact, every: 1d, chance: 100%, approach: {from: e, speed: 100}}", true),
            ("{by: message, every: 1d, chance: 100%}", false),
            ("{by: chapter, behind: ch1}", false),
        ] {
            let (_, now) = sound(&[&battle("x", offer)]);
            let mut c = save::read(&text, &now, &[]).unwrap();
            assert_eq!(c.steps_told(&now, 0), 2, "arc(tale) counts the story's own chapters");
            let come = until(&mut c, &now, 5.0, if contact { on_map } else { asked });
            assert!(come.is_some(), "{offer}");
            let twice = until(&mut c, &now, 5.0, |_, ev| {
                ev.iter().any(|e| matches!(e, Event::Mission { mission } if mission == "old_battle"))
            });
            assert!(twice.is_none(), "what was told is not told again");
        }
    }

    #[test]
    fn offers_share_the_enemys_plan() {
        let raids = battle("x", "{by: contact, chance: 100%, after: {won: again}, approach: {from: c, speed: 1000}}");
        let calls = battle("y", "{by: message, every: 1d, chance: 100%, after: {rest: 0d}}");
        let (_, d) = sound(&[&raids, &calls, "tempo: {months: [4], gap: 3d, first: 5d}\n"]);
        let mut c = Campaign::new(&d, 0, 7);
        c.pilots.iter_mut().enumerate().for_each(|(k, p)| p.craft = Some(k));
        let mut alarms: Vec<f64> = Vec::new();
        let mut flights = 0;
        while c.hours < 720.0 {
            let before = c.next_contact;
            let events = c.advance(&d, 1.0);
            if c.next_contact > before {
                flights += 1;
                alarms.push(c.hours);
            }
            // (A chapter does not ask whether it is quiet.)
            if events.iter().any(|e| matches!(e, Event::Mission { mission } if mission == "y")) {
                alarms.push(c.hours);
                c.offer_flown(&d, "y", "declined");
            }
        }
        assert!((1..=4).contains(&flights), "no more than the enemy planned: {flights}");
        assert!(alarms.len() > flights && alarms[0] >= 120.0, "{alarms:?}");
        assert!(alarms.windows(2).all(|w| w[1] - w[0] >= 72.0), "peace between them: {alarms:?}");
    }
}
