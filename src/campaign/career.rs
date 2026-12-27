//! # The player's record since the campaign began
//!
//! Plain counters by name (`Campaign::career`), for a report's lines (`reports.player`): the
//! battles the player flew and the shots fired in them, what was destroyed and lost there by
//! class (`destroyed(wraith)`, `lost(firestar)`), and the places either side has lost. A name
//! nobody counted yet is 0, so a pack may ask for any class it has.

use super::{Campaign, PilotState};

impl Campaign {
    /// Counts `n` more of `what`.
    pub(super) fn count(&mut self, what: &str, n: u32) {
        if n > 0 {
            *self.career.entry(what.to_string()).or_insert(0) += n;
        }
    }

    /// A battle the player flew: its result, its reports (`destroyed(x)`, `lost(x)`) and the
    /// player's shooting (`Ship::gunnery`).
    pub fn record_battle(&mut self, result: &str, actions: &[String], gunnery: [u32; 4]) {
        self.count("missions", 1);
        match result {
            "win" => self.count("missions_won", 1),
            "lose" | "killed" => self.count("missions_lost", 1),
            _ => {}
        }
        for (what, n) in ["beams_fired", "beam_hits", "missiles_fired", "missile_hits"].into_iter().zip(gunnery) {
            self.count(what, n);
        }
        for a in actions.iter().map(|a| a.trim()) {
            if a.starts_with("destroyed(") || a.starts_with("lost(") {
                self.count(a, 1);
            }
        }
    }

    /// Whether the player has met what entry `e` waits for (`met:`; nothing asked: yes).
    pub(super) fn met(&self, e: &crate::content::story::Entry) -> bool {
        e.met.is_empty() || e.met.iter().any(|x| self.career.contains_key(&format!("met({x})")))
    }

    /// The player was in a battle with these classes: the entries that opens score.
    pub fn meet_classes(&mut self, def: &crate::content::strategy::StrategyDef, classes: &[String]) {
        let entries = &def.story.encyclopaedia;
        let before: Vec<bool> = entries.iter().map(|e| self.met(e)).collect();
        for x in classes {
            self.count(&format!("met({x})"), 1);
        }
        for (e, _) in entries.iter().zip(before).filter(|(_, was)| !was) {
            if self.met(e) && e.score != 0.0 {
                self.credit_score(e.score as f64, None);
            }
        }
    }

    /// The figure `name`: a counter, or `score`, `month_score`, `pilots_killed`.
    pub fn figure(&self, name: &str) -> f64 {
        match name {
            "score" => super::shown(self.score),
            "month_score" => super::shown(self.month_score),
            "pilots_killed" => self.pilots.iter().filter(|p| p.state == PilotState::Dead).count() as f64,
            _ => self.career.get(name).copied().unwrap_or(0) as f64,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{checkout_dirs, Content, ContentConfig};

    #[test]
    fn battles_add_up_and_survive_a_save() {
        let config = ContentConfig { pack_dirs: checkout_dirs(), no_original: true, ..Default::default() };
        let content = Content::load(&config).unwrap();
        let def = content.rules.strategy.as_ref().unwrap();
        let mut c = super::Campaign::new(def, 0, 1);
        let did = ["destroyed(scout)", "destroyed(scout)", "score(x)"].map(String::from);
        c.record_battle("win", &did, [10, 4, 2, 1]);
        c.record_battle("killed", &[], [5, 0, 0, 0]);
        assert_eq!(c.figure("missions"), 2.0);
        assert_eq!((c.figure("missions_won"), c.figure("missions_lost")), (1.0, 1.0));
        assert_eq!((c.figure("beams_fired"), c.figure("destroyed(scout)")), (15.0, 2.0));
        assert_eq!(c.figure("score(x)"), 0.0, "only craft are counted");
        // An entry that waits for a meeting opens, and scores, at the first one.
        let mut met = def.clone();
        met.story.encyclopaedia[0].met = vec!["scout".into()];
        met.story.encyclopaedia[0].unlock = None;
        met.story.encyclopaedia[0].score = 250.0;
        let score = c.score;
        assert!(!c.open_entries(&met).contains(&0));
        c.meet_classes(&met, &["scout".to_string()]);
        c.meet_classes(&met, &["scout".to_string()]);
        assert!(c.open_entries(&met).contains(&0));
        assert_eq!(c.score - score, 250.0);
        c.tracked.insert(9, 1);
        let back = crate::campaign::save::read(&crate::campaign::save::write(&c, def, "x", &[]), def, &[]).unwrap();
        assert_eq!((back.career, back.tracked), (c.career, c.tracked));
    }
}
