//! # Intelligence: what spies, defectors and captured papers tell the player
//!
//! A mission won for the intelligence service (an agent brought home, a courier caught)
//! ends in the outcome `intel(<table>)`. It draws one entry of the campaign's
//! `intelligence:` table ([`IntelEntry`]) that is of use *now*, and runs its actions.
//! Three campaign actions exist mainly for such entries:
//!
//! | Action | What the player learns |
//! |---|---|
//! | `advance(topic, 0.4)` | notes that are worth 40 % of a research topic |
//! | `reveal(system)` | where a hidden system is |
//! | `track(raid)` | a flight's course and timing: its contact is on the map from the start, however far it is from any radar |
//!
//! `track` is how a supply run in the enemy's own space becomes a mission the player can
//! choose to fly, and, with a raid that `stays`, how a hidden base becomes one.

use super::{distance, Campaign, Event, NoticeKind};
use crate::content::story::IntelEntry;
use crate::content::strategy::StrategyDef;

impl Campaign {
    /// Draws one useful entry of intelligence table `table` and runs its actions.
    /// Nothing useful left: the papers are old news, and the log says so.
    pub fn draw_intel(&mut self, def: &StrategyDef, table: &str, events: &mut Vec<Event>) {
        let Some((_, entries)) = def.story.intelligence.iter().find(|(id, _)| id == table) else { return };
        // An entry drawn before is remembered as a flag, so saves need nothing new.
        let flag = |k: usize| format!("intel.{table}.{k}");
        let open: Vec<(usize, &IntelEntry)> =
            entries.iter().enumerate().filter(|(k, e)| !(e.once && self.flags.contains(&flag(*k)))).collect();
        // (A second pass, because `holds` needs `self` mutably for `random(p)`.)
        let open: Vec<(usize, &IntelEntry)> =
            open.into_iter().filter(|(_, e)| self.holds(def, e.when.as_ref())).collect();
        let total: f32 = open.iter().map(|(_, e)| e.weight).sum();
        let mut left = self.roll() * total;
        let mut drawn = open.last().copied();
        for (k, e) in &open {
            left -= e.weight;
            if left < 0.0 {
                drawn = Some((*k, *e));
                break;
            }
        }
        let Some((k, entry)) = drawn else {
            notice(self, "Intelligence: nothing we did not know already.".into(), events);
            return;
        };
        if entry.once {
            self.flags.push(flag(k));
        }
        self.apply_actions(def, &entry.actions, events);
    }

    /// `advance(topic, share)`: notes worth `share` of a topic's work.
    pub(super) fn advance_topic(&mut self, def: &StrategyDef, topic: &str, share: f32, events: &mut Vec<Event>) {
        let Some(t) = def.topic(topic).filter(|t| !self.known[*t]) else { return };
        let size = def.research[t].size;
        let most = size * def.research_model.notes_limit;
        self.progress[t] = (self.progress[t] + size * share.clamp(0.0, 1.0)).min(most.max(self.progress[t]));
        let done = self.progress[t] / size.max(1.0) * 100.0;
        notice(self, format!("Intelligence: notes on {} ({done:.0} % known)", def.research[t].name), events);
    }

    /// `reveal(system)`: a hidden system is on the map from now on.
    pub(super) fn reveal_system(&mut self, system: &str, events: &mut Vec<Event>) {
        let Some(s) = self.systems.iter_mut().find(|s| s.id == system && s.hidden) else { return };
        s.hidden = false;
        let text = format!("Intelligence: {} is on the charts", s.name);
        notice(self, text, events);
    }

    /// `track(raid)`: the raid flies now, and the player knows its course. Works outside
    /// every sensor's range: that is the point of it.
    pub(super) fn track_raid(&mut self, def: &StrategyDef, raid: &str, events: &mut Vec<Event>) {
        let Some(r) = def.raids.iter().position(|x| x.id == raid) else { return };
        // (Nobody hears of those nobody knows exist.)
        if self.bases.is_empty() || self.veiled(def, &def.raids[r].faction) {
            return;
        }
        self.launch(def, r);
        let Some(c) = self.contacts.last_mut() else { return };
        c.detected = true;
        let (pos, dest, leaves_at) = (c.pos, c.dest, c.leaves_at);
        // The way it still has to go: over the systems on its route, then to `dest`.
        let (mut way, mut at) = (0.0, pos);
        for next in c.route.iter().chain([&dest]) {
            way += distance(at, *next);
            at = *next;
        }
        let (name, place) = (&def.raids[r].name, &self.systems[self.nearest_system(dest)].name);
        let text = match leaves_at {
            Some(t) => format!("Intelligence: {name} at {place}, there for {:.0} days", (t - self.hours) / 24.0),
            None => format!("Intelligence: {name} on its way to {place}, {:.0} hours out", way / def.raids[r].speed),
        };
        notice(self, text, events);
    }

    /// `finish_research`: one of the topics the bases work on is done.
    pub(super) fn finish_research(&mut self, def: &StrategyDef, events: &mut Vec<Event>) {
        let busy: Vec<usize> =
            self.bases.iter().flat_map(|b| &b.studies).map(|s| s.topic).filter(|&t| !def.research[t].repeat).collect();
        if busy.is_empty() {
            self.log("Nobody was working on anything the scientists could help with".to_string());
            return;
        }
        let t = busy[((self.roll() * busy.len() as f32) as usize).min(busy.len() - 1)];
        // (The base's next hour of work finds it finished, and does all that belongs to that.)
        self.progress[t] = def.research[t].size;
        notice(self, format!("The scientists you helped had the answer to {}", def.research[t].name), events);
    }

    /// Contacts that `stay` in one place leave when their time is over.
    pub(super) fn leave_stays(&mut self, def: &StrategyDef, events: &mut Vec<Event>) {
        let now = self.hours;
        // One being fought off-screen, or about to be, waits for the end of that.
        let busy: Vec<u32> = self.offscreen.iter().map(|o| o.contact).collect();
        let over = |c: &super::Contact| c.leaves_at.is_some_and(|t| now >= t) && !busy.contains(&c.id);
        // (An own ship adrift is not told of here but below, by her name.)
        let mine = |c: &super::Contact| self.hulk(c.id).is_some_and(|h| h.own);
        let told = self.contacts.iter().filter(|c| over(c) && c.detected && !mine(c));
        let gone: Vec<String> = told.map(|c| def.raids[c.raid].name.clone()).collect();
        let left: Vec<super::Contact> = self.contacts.iter().filter(|c| over(c)).cloned().collect();
        self.contacts.retain(|c| !over(c));
        if !self.hulks.is_empty() {
            self.hulks_fetched(def, &left, events);
        }
        for name in gone {
            notice(self, format!("{name} has been moved: the chance is gone"), events);
        }
    }
}

/// Logs `text` and shows it as an intelligence report (a `transmission` notice).
fn notice(c: &mut Campaign, text: String, events: &mut Vec<Event>) {
    c.log(text.clone());
    events.push(Event::Notice(text, NoticeKind::Transmission));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    fn campaign(extra: &str) -> (StrategyDef, Campaign) {
        let text = SAMPLE.replace(
            "raids:\n",
            "raids:\n  run: {mission: m1, faction: enemy, chance: 0%, target: system, speed: 100, strikes: false}\n  \
             yard: {mission: m1, faction: enemy, chance: 0%, target: system, stays: 5d}\n",
        ) + extra;
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let c = Campaign::new(&d, 0, 5);
        (d, c)
    }

    fn act(c: &mut Campaign, d: &StrategyDef, text: &str) -> Vec<Event> {
        let a = crate::script::action::parse(text, crate::script::action::EVENT_ACTIONS).unwrap();
        let mut events = Vec::new();
        c.apply_actions(d, &[a], &mut events);
        events
    }

    #[test]
    fn a_table_gives_each_secret_once_then_only_what_repeats() {
        let (d, mut c) = campaign(
            "intelligence:\n  papers:\n    - {once: true, do: [\"advance(plasma, 0.4)\"]}\n    \
             - {once: true, when: day >= 900, do: [\"money(5)\"]}\n    - {once: true, do: [\"reveal(c)\"]}\n",
        );
        let t = d.topic("plasma").unwrap();
        for _ in 0..2 {
            assert_eq!(act(&mut c, &d, "intel(papers)").len(), 1);
        }
        assert_eq!(c.progress[t], 400.0);
        assert!(c.systems.iter().all(|s| !s.hidden));
        let events = act(&mut c, &d, "intel(papers)");
        assert!(matches!(&events[0], Event::Notice(t, _) if t.contains("nothing we did not know")), "{events:?}");
        // Notes never finish a topic by themselves.
        act(&mut c, &d, "advance(plasma, 1)");
        assert_eq!((c.progress[t], c.known[t]), (900.0, false));
    }

    #[test]
    fn a_tracked_run_is_seen_from_afar_and_arrives_without_a_strike() {
        let (d, mut c) = campaign("");
        let events = act(&mut c, &d, "track(run)");
        assert!(matches!(&events[0], Event::Notice(t, _) if t.contains("hours out")), "{events:?}");
        assert!(c.contacts[0].detected);
        let score = c.score;
        let mut events = Vec::new();
        for _ in 0..24 * 60 {
            events.extend(c.advance(&d, 1.0));
        }
        assert!(c.contacts.is_empty(), "arrived");
        assert_eq!(c.score, score, "no strike, no loss of score");
        assert!(!events.iter().any(|e| matches!(e, Event::Notice(t, _) if t.contains("struck"))), "{events:?}");
    }

    #[test]
    fn a_hidden_place_stays_put_for_its_time() {
        let (d, mut c) = campaign("");
        act(&mut c, &d, "track(yard)");
        let at = c.contacts[0].pos;
        assert!(c.bases.iter().all(|b| c.systems[b.system].pos != at), "not at the player's own base");
        let mut events = Vec::new();
        for _ in 0..24 * 4 {
            events.extend(c.advance(&d, 1.0));
        }
        assert_eq!(c.contacts[0].pos, at);
        for _ in 0..24 * 2 {
            events.extend(c.advance(&d, 1.0));
        }
        assert!(c.contacts.is_empty(), "moved away after five days");
    }

    #[test]
    fn a_jammer_cuts_the_research_of_bases_in_its_radius_until_it_is_gone() {
        let (mut d, mut c) = campaign("");
        let yard = d.raids.iter().position(|r| r.id == "yard").unwrap();
        let clear = c.research_rate(&d, 0);
        assert!(clear > 0.0);
        act(&mut c, &d, "track(yard)");
        assert_eq!(c.jammed(&d, 0), 0.0, "an ordinary contact disturbs nothing");
        let far = distance(c.contacts[0].pos, c.base_pos(0));
        let jams = |radius, share| Some(crate::content::strategy::Jams { radius, share, links: 0 });
        d.raids[yard].jams = jams(far - 1.0, 0.5);
        assert_eq!(c.research_rate(&d, 0), clear, "out of reach");
        d.raids[yard].jams = jams(far + 1.0, 0.5);
        assert_eq!(c.research_rate(&d, 0), clear * 0.5);
        // A second one of the same strength makes it no worse.
        act(&mut c, &d, "track(yard)");
        assert_eq!(c.jammed(&d, 0), 0.5);
        c.contacts.clear();
        assert_eq!(c.research_rate(&d, 0), clear);
    }

    #[test]
    fn a_jammer_probe_cuts_off_one_link_and_a_second_the_next() {
        let (mut d, mut c) = campaign("");
        let yard = d.raids.iter().position(|r| r.id == "yard").unwrap();
        let lab = d.module("lab").unwrap();
        d.research_model.links = Some(d.modules[lab].group.clone());
        d.raids[yard].jams = Some(crate::content::strategy::Jams { radius: 1e6, share: 0.0, links: 1 });
        c.bases.truncate(1);
        c.bases[0].modules =
            vec![
                crate::campaign::ModuleInst { module: lab, ready_at: 0.0, wrecked: false, slot: None, upgrade: None };
                2
            ];
        let clear = c.research_rate(&d, 0);
        act(&mut c, &d, "track(yard)");
        assert_eq!(c.jammed_links(&d, 0), [0]);
        let one = c.research_rate(&d, 0);
        assert!(one < clear);
        assert!(c.bases[0].modules.iter().all(|m| !m.wrecked), "only jammed, not wrecked");
        act(&mut c, &d, "track(yard)");
        assert_eq!(c.jammed_links(&d, 0), [0, 1]);
        assert!(c.research_rate(&d, 0) < one);
        c.contacts.clear();
        assert_eq!(c.research_rate(&d, 0), clear);
    }

    #[test]
    fn a_jammer_takes_station_in_open_space_when_no_system_is_near() {
        let (mut d, mut c) = campaign("");
        let yard = d.raids.iter().position(|r| r.id == "yard").unwrap();
        // Nearer than any system is to another.
        d.raids[yard].jams = Some(crate::content::strategy::Jams { radius: 1.0, share: 0.5, links: 0 });
        for k in 0..20 {
            c.launch(&d, yard);
            let at = c.contacts[k].pos;
            assert!((0..c.bases.len()).any(|b| distance(at, c.base_pos(b)) < 1.0), "{at:?}");
        }
        assert!((0..c.bases.len()).any(|b| c.jammed(&d, b) == 0.5));
    }

    #[test]
    fn a_won_mission_brings_its_intelligence_home() {
        let (d, mut c) = campaign("intelligence: {papers: [{do: [\"track(run)\"]}]}\n");
        c.mission_result(&d, "win", &["intel(papers)".into()], 0);
        assert_eq!(c.contacts.len(), 1);
        assert!(c.notices.iter().any(|t| t.contains("on its way")), "{:?}", c.notices);
        // And it survives a save.
        let text = crate::campaign::save::write(&c, &d, "t", &[]);
        assert!(text.contains("leaves_at"));
    }

    #[test]
    fn tables_and_raids_are_checked_when_they_load() {
        for (extra, says) in [
            ("intelligence: {p: [{do: [\"track(nothing)\"]}]}\n", "no raid 'nothing'"),
            ("intelligence: {p: [{do: [\"mission(m1)\"]}]}\n", "mission"),
            ("intelligence: {p: [{when: nonsense, do: [\"money(1)\"]}]}\n", "nonsense"),
            ("events: {e: {do: [\"intel(nowhere)\"]}}\n", "no intelligence table 'nowhere'"),
        ] {
            let (_, errors) = build(&(SAMPLE.to_string() + extra));
            assert!(errors.iter().any(|e| e.contains(says)), "{extra}: {errors:?}");
        }
    }
}
