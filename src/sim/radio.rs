//! # The radio: taunts and their answers
//!
//! The player can call out a taunt (`flight: {taunts: {…}}`). It changes nothing in the
//! battle, but the nearest enemy may answer a few seconds later, as in the original
//! (flight README §22): a chance, a delay with a random part, and a while of quiet after an
//! answer so that one enemy does not talk without end.
//!
//! What is said becomes [`TimedLine`]s in the world, which [`World::step`] turns into
//! [`super::SimEvent`]s when their time has come. So a taunt runs on the battle's own clock:
//! nobody answers while the game is paused.

use super::{targeting, ShipId, World};

/// A line on the radio that is due at a world time.
#[derive(Debug, Clone, PartialEq)]
pub struct TimedLine {
    /// World time, seconds.
    pub at: f64,
    /// Who speaks (with `wingmen`: whose wingmen do).
    pub ship: ShipId,
    /// The line of the speaker's voice set (`voices.<id>.<line>`), if it is spoken.
    pub line: Option<String>,
    /// The words for the message display; empty shows none.
    pub text: String,
    /// One of the player's wingmen says it, instead of `ship`.
    pub wingmen: bool,
}

/// `ship` calls out taunt `k` (from 0). Returns false if the pack has no such taunt.
///
/// The voice line is `taunt1`, `taunt2`…; the answer is the enemy voice's line `answer` and
/// one of its `answers:` texts.
pub fn taunt(w: &mut World, ship: ShipId, k: usize) -> bool {
    // An `Arc` clone copies a pointer, not the rules: it lets us read them while `w` changes.
    let rules = w.rules.clone();
    let t = &rules.flight.taunts;
    let Some(text) = t.texts.get(k) else { return false };
    let now = w.time;
    let name = |w: &World, id: ShipId| w.ships[id.index as usize].name.to_uppercase();
    let said = format!("{}: {text}", name(w, ship));
    w.timed_lines.push(TimedLine { at: now, ship, line: Some(format!("taunt{}", k + 1)), text: said, wingmen: false });
    let Some(foe) = targeting::nearest_hostile(w, ship) else { return true };
    // A station or a mine has no pilot to be insulted.
    if !rules.ship(w.ships[foe.index as usize].class).crewed {
        return true;
    }
    if now - w.taunt_answered < f64::from(t.quiet) || w.random() >= t.answer_chance {
        return true;
    }
    let at = now + f64::from(t.answer_delay + t.answer_spread * w.random());
    let voice = w.ships[foe.index as usize].voice.and_then(|v| rules.voices.get(v as usize));
    let text = match voice.map_or(&[][..], |v| &v.answers[..]) {
        [] => String::new(),
        words => {
            let i = ((w.random() * words.len() as f32) as usize).min(words.len() - 1);
            // An enemy is known by its voice's name ("Dominion pilot"), not by the ship's.
            let who = voice.and_then(|v| v.name.as_ref()).map(|n| n.to_uppercase());
            format!("{}: {}", who.unwrap_or_else(|| name(w, foe)), words[i])
        }
    };
    w.taunt_answered = at;
    w.timed_lines.push(TimedLine { at, ship: foe, line: Some("answer".into()), text, wingmen: false });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::FactionId;
    use crate::sim::{test_support, Pilot, SimEvent};
    use glam::{Quat, Vec3};

    /// A world with two taunts that are always answered after 4 s.
    fn world(chance: f32) -> (World, ShipId, ShipId) {
        let mut w = test_support::world();
        let mut rules = (*w.rules).clone();
        rules.flight.taunts = crate::content::rules::TauntRules {
            texts: vec!["Boo".into(), "Ha".into()],
            answer_chance: chance,
            answer_delay: 4.0,
            answer_spread: 0.0,
            quiet: 15.0,
        };
        rules.voices = vec![crate::content::rules::VoiceSet {
            name: Some("Raider pilot".into()),
            answers: vec!["Bah".into()],
            ..Default::default()
        }];
        w.rules = std::sync::Arc::new(rules);
        let fighter = w.rules.ship_id("fighter").unwrap();
        let raider = w.rules.ship_id("raider").unwrap();
        let me = w.spawn(fighter, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let foe = w.spawn(raider, FactionId(1), "foe", Vec3::Z * -900.0, Quat::IDENTITY, Pilot::External);
        w.get_mut(foe).unwrap().voice = Some(0);
        (w, me, foe)
    }

    /// The radio texts heard in the next `seconds`, with the voice lines.
    fn listen(w: &mut World, seconds: f32) -> Vec<String> {
        let mut out = Vec::new();
        for _ in 0..(seconds * 60.0) as usize {
            w.step();
            for e in &w.events {
                match e {
                    SimEvent::Radio { text, .. } => out.push(text.clone()),
                    SimEvent::RadioLine { line, wingmen: false, .. } => out.push(line.clone()),
                    _ => {}
                }
            }
        }
        out
    }

    #[test]
    fn the_nearest_enemy_answers_a_taunt_and_then_keeps_quiet() {
        let (mut w, me, _) = world(1.0);
        assert!(taunt(&mut w, me, 1));
        assert_eq!(listen(&mut w, 3.0), vec!["taunt2", "ME: Ha"], "said at once, not answered yet");
        assert_eq!(listen(&mut w, 2.0), vec!["answer", "RAIDER PILOT: Bah"]);
        assert!(taunt(&mut w, me, 0));
        assert_eq!(listen(&mut w, 6.0), vec!["taunt1", "ME: Boo"], "no second answer within 15 s");
        assert!(!taunt(&mut w, me, 2), "the pack has two taunts");
    }

    #[test]
    fn nobody_answers_by_chance_or_when_nobody_is_there() {
        let (mut w, me, _) = world(0.0);
        taunt(&mut w, me, 0);
        assert_eq!(listen(&mut w, 6.0).len(), 2);
        let (mut w, me, _) = world(1.0);
        w.ships[1].alive = false;
        taunt(&mut w, me, 0);
        assert_eq!(listen(&mut w, 6.0).len(), 2);
    }
}
