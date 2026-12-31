//! # Laboratories: several topics at one base (`research_model.topics`)
//!
//! A base does so much research an hour (`research_model.rate`). A campaign that allows more
//! than one topic at a time shares that out by laboratory: each topic in hand has one or more
//! of the base's working laboratories (the modules of the group `research_model.links`), and
//! gets that part of the base's work. So two topics side by side take as long as the same two
//! one after the other; what the player gains is the choice.
//!
//! No laboratory stands idle while its base has a topic: one that is built, repaired or set
//! free goes to the topic with the fewest ([`Campaign::settle_labs`]). A campaign with one
//! topic at a time (`topics: 1`, the default) needs none of this: the topic gets everything.

use super::{Base, Campaign};
use crate::content::strategy::StrategyDef;

/// A topic in hand at a base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Study {
    /// Index into `def.research`.
    pub topic: usize,
    /// How many of the base's laboratories work on it. Only counted where a base can have
    /// several topics.
    pub labs: usize,
}

impl Base {
    /// The first topic in hand in the laboratories.
    pub fn research(&self) -> Option<usize> {
        self.studies.first().map(|s| s.topic)
    }

    /// Whether the laboratories (not a slot) work on `topic`.
    pub fn in_labs(&self, topic: usize) -> bool {
        self.studies.iter().any(|s| s.topic == topic)
    }

    /// Stops the work on `topic`; its laboratories go to the topics with the fewest.
    pub fn stop_study(&mut self, topic: usize) {
        let Some(k) = self.studies.iter().position(|s| s.topic == topic) else { return };
        let freed = self.studies.remove(k).labs;
        (0..freed).for_each(|_| self.add_lab());
    }

    /// One laboratory more, for the topic with the fewest (the first of several).
    fn add_lab(&mut self) {
        // (`min_by_key` gives the first of equals, `max_by_key` below the last.)
        if let Some(s) = self.studies.iter_mut().min_by_key(|s| s.labs) {
            s.labs += 1;
        }
    }

    /// One laboratory fewer, from the topic with the most (the last of several).
    fn drop_lab(&mut self) {
        if let Some(s) = self.studies.iter_mut().max_by_key(|s| s.labs) {
            s.labs = s.labs.saturating_sub(1);
        }
    }
}

impl Campaign {
    /// How many laboratories of a base are built and whole.
    pub fn working_labs(&self, def: &StrategyDef, base: usize) -> usize {
        let Some(group) = &def.research_model.links else { return 0 };
        let lab = |m: &&super::ModuleInst| m.working(self.hours) && def.modules[m.module].group == *group;
        self.bases[base].modules.iter().filter(lab).count()
    }

    /// Makes the laboratories shared out at a base as many as it has.
    pub fn settle_labs(&mut self, def: &StrategyDef, base: usize) {
        if def.research_model.topics <= 1 || self.bases[base].studies.is_empty() {
            return;
        }
        let have = self.working_labs(def, base);
        let b = &mut self.bases[base];
        let given: usize = b.studies.iter().map(|s| s.labs).sum();
        (have..given).for_each(|_| b.drop_lab());
        (given..have).for_each(|_| b.add_lab());
    }

    /// The part of a base's work that goes to `topic`, which its laboratories have in hand.
    /// Without a working laboratory the first topic gets what little the base still does.
    fn lab_share(&self, def: &StrategyDef, base: usize, topic: usize) -> f32 {
        let b = &self.bases[base];
        let given: usize = b.studies.iter().map(|s| s.labs).sum();
        if def.research_model.topics <= 1 || given == 0 {
            return if b.research() == Some(topic) { 1.0 } else { 0.0 };
        }
        let own = b.studies.iter().find(|s| s.topic == topic).map_or(0, |s| s.labs);
        own as f32 / given as f32
    }

    /// The units an hour that `topic` gets from a base's laboratories, of the `rate` they do in
    /// all; for a topic they do not have yet, what it would get.
    pub fn lab_rate(&self, def: &StrategyDef, base: usize, topic: usize, rate: f32) -> f32 {
        let b = &self.bases[base];
        if b.in_labs(topic) {
            return rate * self.lab_share(def, base, topic);
        }
        match self.working_labs(def, base) {
            labs if labs > 1 && !b.studies.is_empty() && def.research_model.topics > 1 => rate / labs as f32,
            _ => rate,
        }
    }

    /// The topic that has to go when `base` takes up `topic`: the one in hand, where there can
    /// be only one.
    pub(super) fn replaced_topic(&self, def: &StrategyDef, base: usize, topic: usize) -> Option<usize> {
        let b = self.bases.get(base)?;
        let one = def.research_model.topics <= 1 || b.studies.len() == 1 && self.working_labs(def, base) <= 1;
        b.research().filter(|&old| one && old != topic)
    }

    /// Gives `topic` a laboratory of a base: the only one, or one of the topic that has the
    /// most.
    pub(super) fn take_up(&mut self, def: &StrategyDef, base: usize, topic: usize) -> Result<(), String> {
        self.settle_labs(def, base);
        if self.bases[base].in_labs(topic) {
            return Ok(());
        }
        if self.replaced_topic(def, base, topic).is_some() {
            self.bases[base].studies.clear();
        }
        let (n, labs, most) = (self.bases[base].studies.len(), self.working_labs(def, base), def.research_model.topics);
        if n >= most.max(1) {
            return Err(format!("{n} topics are in hand here already. Stop one of them first"));
        }
        if n > 0 && n >= labs {
            return Err("Every laboratory here has its topic. Stop one, or build another laboratory".into());
        }
        let b = &mut self.bases[base];
        if n > 0 {
            b.drop_lab();
        }
        b.studies.push(Study { topic, labs: usize::from(n > 0) });
        self.settle_labs(def, base);
        Ok(())
    }

    /// Moves one laboratory to `topic` from the one with the most (`more`), or from it to the
    /// one with the fewest.
    pub fn move_lab(&mut self, def: &StrategyDef, base: usize, topic: usize, more: bool) -> Result<(), String> {
        self.settle_labs(def, base);
        let studies = &mut self.bases[base].studies;
        let Some(own) = studies.iter().position(|s| s.topic == topic) else { return Ok(()) };
        let others = (0..studies.len()).filter(|&k| k != own);
        let (from, to) = if more {
            (others.max_by_key(|&k| studies[k].labs).filter(|&k| studies[k].labs > 1), Some(own))
        } else {
            (Some(own).filter(|&k| studies[k].labs > 1), others.min_by_key(|&k| studies[k].labs))
        };
        match (from, to) {
            (Some(from), Some(to)) => {
                studies[from].labs -= 1;
                studies[to].labs += 1;
                Ok(())
            }
            (_, None) => Err("There is no other topic to give it to".into()),
            (None, _) if more => Err("No other topic can spare a laboratory".into()),
            (None, _) => Err("A topic needs one laboratory. Stop the work to take it away".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::save::{read, write, PackRef};
    use crate::campaign::ModuleInst;
    use crate::content::strategy::tests::{build, SAMPLE};

    /// A campaign with six topics and `labs` laboratories at its base, 10 units an hour each.
    fn campaign(labs: usize) -> (StrategyDef, Campaign, Vec<usize>) {
        let text = SAMPLE
            .replace("rate: 5 + module_count(lab) * 10,", "rate: 5 + module_count(lab) * 10, topics: 5,")
            .replace(
                "research:\n",
                "research:\n  a: {size: 500}\n  b: {size: 500}\n  c: {size: 500}\n  d: {size: 500}\n  e: {size: 500}\n  f: {size: 500}\n",
            );
        let (d, errors) = build(&text);
        assert!(errors.is_empty(), "{errors:?}");
        let mut d = d.unwrap();
        let lab = d.modules.iter().position(|m| m.id == "lab").unwrap();
        d.modules[lab].group = "laboratories".into();
        d.research_model.links = Some("laboratories".into());
        let mut c = Campaign::new(&d, 0, 5);
        c.bases[0].modules.retain(|m| m.module != lab);
        let one = ModuleInst { module: lab, ready_at: 0.0, wrecked: false, ..c.bases[0].modules[0].clone() };
        c.bases[0].modules.extend(vec![one; labs]);
        let topics = ["a", "b", "c", "d", "e", "f"].map(|t| d.topic(t).unwrap()).to_vec();
        (d, c, topics)
    }

    fn labs(c: &Campaign) -> Vec<usize> {
        c.bases[0].studies.iter().map(|s| s.labs).collect()
    }

    #[test]
    fn topics_share_the_laboratories_and_none_stands_idle() {
        let (d, mut c, t) = campaign(3);
        c.start_research(&d, 0, t[0]).unwrap();
        assert_eq!(labs(&c), [3], "a topic alone has them all");
        c.start_research(&d, 0, t[1]).unwrap();
        c.start_research(&d, 0, t[1]).unwrap();
        assert_eq!(labs(&c), [2, 1], "taken up twice is once");
        // The base does 35 an hour in all, as it would with one topic.
        assert_eq!(c.topic_rate(&d, 0, t[2]), 35.0 / 3.0);
        c.advance(&d, 3.0);
        let done = |c: &Campaign, k: usize| c.progress[t[k]].round();
        assert_eq!((done(&c, 0), done(&c, 1)), (70.0, 35.0));
        c.start_research(&d, 0, t[2]).unwrap();
        assert_eq!(labs(&c), [1, 1, 1]);
        assert!(c.start_research(&d, 0, t[3]).unwrap_err().contains("another laboratory"));
        c.bases[0].stop_study(t[0]);
        assert_eq!(labs(&c), [2, 1]);
        // One finished leaves its laboratory to the other.
        c.progress[t[1]] = 499.0;
        c.advance(&d, 1.0);
        assert!(c.known[t[1]] && !c.bases[0].in_labs(t[1]));
        assert_eq!(labs(&c), [3]);
    }

    #[test]
    fn five_at_most_and_a_base_with_one_laboratory_changes_its_topic() {
        let (d, mut c, t) = campaign(7);
        (0..5).for_each(|k| c.start_research(&d, 0, t[k]).unwrap());
        assert_eq!(labs(&c).iter().sum::<usize>(), 7);
        assert!(labs(&c).iter().all(|n| *n > 0));
        assert!(c.start_research(&d, 0, t[5]).unwrap_err().contains("Stop one"));
        let (d, mut c, t) = campaign(1);
        c.start_research(&d, 0, t[0]).unwrap();
        c.start_research(&d, 0, t[1]).unwrap();
        assert_eq!((c.bases[0].research(), labs(&c)), (Some(t[1]), vec![1]));
        // Without any the base itself does a little.
        let (d, mut c, t) = campaign(0);
        c.start_research(&d, 0, t[0]).unwrap();
        assert_eq!(c.topic_rate(&d, 0, t[0]), 5.0);
    }

    #[test]
    fn laboratories_are_moved_lost_and_repaired() {
        let (d, mut c, t) = campaign(4);
        c.start_research(&d, 0, t[0]).unwrap();
        assert!(c.move_lab(&d, 0, t[0], false).is_err(), "nobody to give it to");
        c.start_research(&d, 0, t[1]).unwrap();
        assert_eq!(labs(&c), [3, 1]);
        c.move_lab(&d, 0, t[1], true).unwrap();
        c.move_lab(&d, 0, t[1], true).unwrap();
        assert_eq!(labs(&c), [1, 3]);
        assert!(c.move_lab(&d, 0, t[1], true).is_err());
        assert!(c.move_lab(&d, 0, t[0], false).is_err());
        c.move_lab(&d, 0, t[1], false).unwrap();
        assert_eq!(labs(&c), [2, 2]);
        // Three are hit: the topic left without waits, and gets the next one repaired.
        let hit: Vec<usize> = (c.bases[0].modules.len() - 3..c.bases[0].modules.len()).collect();
        hit.iter().for_each(|&m| c.bases[0].modules[m].wrecked = true);
        c.advance(&d, 1.0);
        assert_eq!(labs(&c), [1, 0]);
        assert_eq!(c.topic_rate(&d, 0, t[1]), 0.0);
        c.bases[0].modules[hit[0]].wrecked = false;
        c.advance(&d, 1.0);
        assert_eq!(labs(&c), [1, 1]);
    }

    #[test]
    fn topics_in_hand_are_saved_and_an_older_save_has_one() {
        let (d, mut c, t) = campaign(3);
        (0..2).for_each(|k| c.start_research(&d, 0, t[k]).unwrap());
        let packs = [PackRef { id: "default".into(), version: "1".into() }];
        let text = write(&c, &d, "default", &packs);
        assert_eq!(read(&text, &d, &packs).unwrap().bases[0].studies, c.bases[0].studies);
        let old: String = text.replace("studies:", "unheard_of:");
        let mut back = read(&old, &d, &packs).unwrap();
        assert_eq!(back.bases[0].research(), Some(t[0]));
        back.settle_labs(&d, 0);
        assert_eq!(labs(&back), [3]);
    }
}
