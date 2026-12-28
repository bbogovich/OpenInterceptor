//! # Captives: what is found in a captured craft, and what its pilot tells
//!
//! An enemy craft that ends a won battle disabled, or that the player has towed home, is a prize.
//! With `captures:` in the campaign's data ([`crate::content::strategy::CapturesDef`]) two
//! things come out of it: every **part** that is still in fair order, as an item, and its
//! **pilot**, as an item too: someone who waits in the station's cells.
//!
//! Questioning a prisoner is a research topic like any other, with three keys of its own:
//! `uses_item` (each answer uses up one prisoner), `repeat` (there may be another next month)
//! and `do` (what the answer does, usually `intel(<table>)`, see [`super::intel`]). So a pack
//! decides who can be questioned, what it takes and what there is to learn.

use super::{Campaign, Event, NoticeKind};
use crate::content::strategy::StrategyDef;

/// An enemy craft that was taken.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Capture {
    /// Its ship class.
    pub class: String,
    /// What is left of each part, 0..1, by beam, missile or system id.
    pub parts: Vec<(String, f32)>,
}

impl Campaign {
    /// Strips the captured craft: parts and pilots go to base `home`, and into `recovered` for
    /// the debriefing.
    pub(super) fn strip_captures(
        &mut self,
        def: &StrategyDef,
        home: usize,
        taken: &[Capture],
        recovered: &mut Vec<usize>,
    ) {
        let Some(rules) = &def.captures else { return };
        let mut found = Vec::new();
        for c in taken {
            let Some((_, list, crew)) = rules.craft.iter().find(|(class, _, _)| *class == c.class) else { continue };
            let list = rules.parts.iter().find(|(id, _)| Some(id) == list.as_ref()).map_or(&[][..], |(_, l)| l);
            let whole = c.parts.iter().filter(|(_, left)| *left > rules.above);
            let items = whole.filter_map(|(id, _)| list.iter().find(|(part, _)| part == id).map(|(_, item)| item));
            found.extend(items.chain(crew).filter_map(|item| def.item(item)));
        }
        // Kind by kind, so that three alike are one line in the log.
        found.sort_unstable();
        for same in found.chunk_by(|a, b| a == b) {
            self.recover_many(def, home, same[0], same.len() as u32);
        }
        recovered.extend(found);
    }

    /// Takes one of topic `t`'s items out of the stores, if finishing it uses one up. Returns
    /// whether it had what it takes.
    pub(super) fn use_up(&mut self, def: &StrategyDef, t: usize) -> bool {
        let topic = &def.research[t];
        if !topic.uses_item {
            return true;
        }
        let items: Vec<usize> = topic.requires_item.iter().filter_map(|i| def.item(i)).collect();
        (0..self.bases.len()).any(|b| items.iter().any(|&i| self.take_stock(b, i, 1)))
    }

    /// A topic with `repeat` is finished: its actions happen, and it may begin again.
    pub(super) fn answered(&mut self, def: &StrategyDef, t: usize, events: &mut Vec<Event>) {
        self.progress[t] = 0.0;
        for base in self.bases.iter_mut().filter(|b| b.research == Some(t)) {
            base.research = None;
        }
        // (Sold, sent away or lost with its depot meanwhile: nobody is left to ask.)
        if !self.use_up(def, t) {
            return;
        }
        self.research_score(def, t);
        let text = format!("Research complete: {}", def.research[t].name);
        self.notice(text, NoticeKind::ResearchComplete, events);
        self.apply_actions(def, &def.research[t].actions, events);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::strategy::tests::{build, SAMPLE};

    fn campaign() -> (StrategyDef, Campaign) {
        let text = SAMPLE
            .replace("\nitems:\n", "\nitems:\n  prisoner: {name: Prisoner, kind: artefact}\n  gun: {name: Gun, kind: artefact}\n")
            .replace(
                "\nresearch:\n",
                "\nresearch:\n  talk: {name: Talk, size: 10, requires_item: prisoner, uses_item: yes, repeat: yes, do: [\"money(7)\"]}\n",
            )
            + "captures: {always: yes, parts: {disc: {ray: gun}}, craft: {saucer: {parts: disc, crew: prisoner}}}\n";
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let c = Campaign::new(&d, 0, 5);
        (d, c)
    }

    fn saucer(rays: &[f32]) -> Capture {
        Capture { class: "saucer".into(), parts: rays.iter().map(|r| ("ray".to_string(), *r)).collect() }
    }

    #[test]
    fn parts_in_fair_order_and_the_pilot_come_home_from_any_won_battle() {
        let (d, mut c) = campaign();
        let (gun, man) = (d.item("gun").unwrap(), d.item("prisoner").unwrap());
        c.captures = vec![saucer(&[1.0, 0.5, 0.51]), saucer(&[0.0])];
        c.mission_result(&d, "win", &["captured(saucer)".to_string()], 0);
        assert_eq!((c.stock_of(gun), c.stock_of(man)), (2, 2), "exactly half is too little");
        assert!(c.captures.is_empty(), "taken once");
        c.mission_result(&d, "win", &[], 0);
        assert_eq!(c.stock_of(man), 2);
    }

    #[test]
    fn each_answer_uses_up_a_prisoner_and_the_next_can_be_asked() {
        let (d, mut c) = campaign();
        let (man, talk) = (d.item("prisoner").unwrap(), d.topic("talk").unwrap());
        assert!(!c.researchable(&d).contains(&talk), "nobody to ask");
        c.captures = vec![saucer(&[]), saucer(&[])];
        c.mission_result(&d, "win", &[], 0);
        for left in [1, 0] {
            assert!(c.researchable(&d).contains(&talk));
            let money = c.money;
            let mut events = Vec::new();
            c.progress[talk] = 10.0;
            c.answered(&d, talk, &mut events);
            assert_eq!((c.stock_of(man), c.known[talk], c.progress[talk]), (left, false, 0.0));
            assert_eq!(c.money, money + 7.0);
            assert_eq!(events.len(), 1, "{events:?}");
        }
        assert!(!c.researchable(&d).contains(&talk), "the last one has gone");
        let money = c.money;
        c.answered(&d, talk, &mut Vec::new());
        assert_eq!(c.money, money, "nobody there, no answer");
    }

    /// The default campaign, on its own data: a beaten raider's gun and pilot come home, the mind
    /// scanner can be built, and its answers fill the Archive and end in a mission.
    #[test]
    fn a_captured_raider_leads_to_the_mind_scanner_and_its_answers() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        })
        .unwrap();
        let d = content.rules.strategy.as_ref().unwrap();
        let mut c = Campaign::new(d, 1, 7);
        c.hours = 30.0 * 24.0;
        let raider = |left| Capture {
            class: "raider_saucer".into(),
            parts: vec![("death_ray".into(), left), ("shields".into(), 1.0), ("hyperdrive".into(), 1.0)],
        };
        c.captures = vec![raider(0.9); 14];
        c.captures.push(raider(0.3));
        c.mission_result(d, "win", &[], 0);
        let stock = |c: &Campaign, id: &str| c.stock_of(d.item(id).unwrap());
        assert_eq!((stock(&c, "dominion_pilot"), stock(&c, "death_ray"), stock(&c, "saucer_screen")), (15, 14, 15));

        let topic = |id: &str| d.topic(id).unwrap();
        let ask = topic("question_pilot");
        assert!(c.researchable(d).contains(&topic("mind_scanner")));
        assert!(!c.researchable(d).contains(&ask), "no scanner yet");
        c.known[topic("mind_scanner")] = true;
        let module = d.modules.iter().position(|m| m.id == "mind_scanner").unwrap();
        c.bases[0].modules.push(crate::campaign::ModuleInst {
            module,
            ready_at: 0.0,
            wrecked: false,
            slot: None,
            upgrade: None,
        });
        assert!(c.researchable(d).contains(&ask));

        let archive = c.open_entries(d).len();
        let mut events = Vec::new();
        for _ in 0..15 {
            c.answered(d, ask, &mut events);
        }
        assert_eq!(stock(&c, "dominion_pilot"), 0);
        let told = c.flags.iter().filter(|f| f.starts_with("told_")).count();
        assert!(told >= 6, "{:?}", c.flags);
        assert!(c.open_entries(d).len() >= archive + told, "each has its page");
        assert!(c.flags.iter().any(|f| f == "comrade_waits"));
        // The comrade's freighter turns up as a mission.
        for _ in 0..200 {
            events.extend(c.advance(d, 6.0));
        }
        let offered = |e: &Event| matches!(e, Event::Mission { mission } if mission == "cargo_inspection");
        assert!(events.iter().any(offered));
    }
}
