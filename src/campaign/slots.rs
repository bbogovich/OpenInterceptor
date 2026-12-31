//! # Research slots: places of study beside the laboratories (`research_model.slots`)
//!
//! A base's laboratories have their topics ([`super::labs`]). A slot is one more
//! place, for topics of one kind only: a topic names its slot (`slot: interrogation`), and once
//! the slot is open (its own `requires:`) that topic is studied there, at the slot's own rate,
//! while the laboratories go on with theirs. Until then it takes the laboratories' time like
//! any other topic.

use super::{Base, Campaign};
use crate::content::strategy::StrategyDef;

impl Base {
    /// The topic in slot `s`.
    pub fn slot(&self, s: usize) -> Option<usize> {
        // (`get` gives an `Option<&Option<usize>>`; `flatten` makes the two one.)
        self.slots.get(s).copied().flatten()
    }

    /// Puts `topic` into slot `s`.
    pub(super) fn study(&mut self, s: usize, topic: usize) {
        if self.slots.len() <= s {
            self.slots.resize(s + 1, None);
        }
        self.slots[s] = Some(topic);
    }

    /// Whether the base is working on `topic`, in its laboratories or in a slot.
    pub fn studies(&self, topic: usize) -> bool {
        self.in_labs(topic) || self.slots.contains(&Some(topic))
    }
}

impl Campaign {
    /// Whether slot `s` can be used yet.
    pub fn slot_open(&mut self, def: &StrategyDef, s: usize) -> bool {
        self.holds(def, def.research_model.slots[s].requires.as_ref())
    }

    /// The slot that `topic` is studied in now; `None`: the laboratories.
    pub fn open_slot(&mut self, def: &StrategyDef, topic: usize) -> Option<usize> {
        let s = def.research[topic].slot?;
        self.slot_open(def, s).then_some(s)
    }

    /// The units an hour that slot `s` of a base does.
    pub fn slot_rate(&mut self, def: &StrategyDef, base: usize, s: usize) -> f32 {
        self.eval(def, &def.research_model.slots[s].rate, Some(base)).max(0.0)
    }

    /// The units an hour that `topic` would get at a base, wherever it is studied there.
    pub fn topic_rate(&mut self, def: &StrategyDef, base: usize, topic: usize) -> f32 {
        match self.open_slot(def, topic) {
            Some(s) => self.slot_rate(def, base, s),
            None => {
                let rate = self.research_rate(def, base);
                self.lab_rate(def, base, topic, rate)
            }
        }
    }

    /// Nobody works on `topic` any more.
    pub(super) fn put_down(&mut self, topic: usize) {
        for b in &mut self.bases {
            b.stop_study(topic);
            for place in &mut b.slots {
                if *place == Some(topic) {
                    *place = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::save::{read, write, PackRef};
    use crate::content::strategy::tests::{build, SAMPLE};

    fn campaign() -> (StrategyDef, Campaign) {
        let text = SAMPLE
            .replace(
                "switching: keep_progress}",
                "switching: lose_progress, slots: {talks: {name: Talks, requires: research(plasma), rate: 3 + module_count(lab)}}}",
            )
            .replace("research:\n", "research:\n  chat: {size: 40, slot: talks}\n  other: {size: 500}\n");
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let d = d.unwrap();
        let mut c = Campaign::new(&d, 0, 5);
        // (Everything built, so that the laboratory counts.)
        c.bases[0].modules.iter_mut().for_each(|m| m.ready_at = 0.0);
        (d, c)
    }

    #[test]
    fn a_topic_takes_the_laboratory_until_its_slot_opens_and_then_leaves_it_alone() {
        let (d, mut c) = campaign();
        let [chat, other, plasma] = ["chat", "other", "plasma"].map(|t| d.topic(t).unwrap());
        c.start_research(&d, 0, chat).unwrap();
        assert_eq!((c.bases[0].research(), c.bases[0].slot(0)), (Some(chat), None));
        assert_eq!(c.topic_rate(&d, 0, chat), 15.0);
        c.known[plasma] = true;
        c.start_research(&d, 0, other).unwrap();
        c.start_research(&d, 0, chat).unwrap();
        assert_eq!((c.bases[0].research(), c.bases[0].slot(0)), (Some(other), Some(chat)));
        assert_eq!(c.topic_rate(&d, 0, chat), 4.0);
        assert!(c.bases[0].studies(chat) && c.bases[0].studies(other) && !c.bases[0].studies(plasma));
        // Both go on at the same time, each at its own rate.
        c.advance(&d, 5.0);
        assert_eq!((c.progress[chat], c.progress[other]), (20.0, 75.0));
        let packs = [PackRef { id: "default".into(), version: "1".into() }];
        let back = read(&write(&c, &d, "default", &packs), &d, &packs).unwrap();
        assert_eq!(back.bases[0].slots, c.bases[0].slots);
        c.advance(&d, 6.0);
        assert!(c.known[chat] && c.bases[0].slot(0).is_none());
        assert_eq!(c.bases[0].research(), Some(other), "the laboratories never noticed");
    }

    #[test]
    fn a_slot_must_exist() {
        let text = SAMPLE.replace("research:\n", "research:\n  chat: {size: 40, slot: talks}\n");
        assert!(build(&text).1.iter().any(|e| e.contains("no slot 'talks'")));
    }
}
