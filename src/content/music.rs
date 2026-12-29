//! # Music: interactive music sets (Stage 6.4)
//!
//! A music set has **states** — `cruise` (nothing about), `threat` (enemies on the
//! radar), `battle` (enemies close), `strategy` (the star map), `strategy_contacts` (the
//! star map with an enemy on the radar) — each a list of
//! **segments** played one after another, and **stingers** played once (death, victory,
//! a good or bad result). The state changes only when a segment ends, so the music never
//! cuts mid-phrase (the original's `segment_end` transition).
//!
//! ```yaml
//! music:
//!   set_1:
//!     states:
//!       cruise: [original:Loops/cruise1-1.wav, original:Loops/cruise1-2.wav]
//!       threat: [original:Loops/threat1-1.wav]
//!       battle: [original:Loops/battle1-1.wav]
//!     stingers: {death: original:Loops/death1.wav, victory: original:Loops/victory1.wav}
//!     threat_range: 12km      # an enemy on the radar this close: threat
//!     battle_range: 4km       # this close: battle
//!     volume: 60%
//!     shuffle: [strategy]     # this state's segments in a new order every time round
//! ```
//!
//! A battle picks one of the campaign's sets (by the battle's star field seed, so the
//! same battle always has the same music); the strategy screen plays the first set's
//! `strategy` state (or its `cruise`), and while the player sees an enemy on the map its
//! `strategy_contacts`, if it has one ([`strategy_state`]).
//!
//! The segments of a state play in the order they are written, over and over. That suits short
//! pieces that belong together; whole tunes are better mixed: `shuffle` ([`shuffled`]).
//!
//! A set with `factions:` is kept for battles against those factions: it plays as soon as one
//! of their craft is there, and never otherwise.

use super::schema::{f, Get, Ty, Unit};

/// One music set.
#[derive(Debug, Clone, PartialEq)]
pub struct MusicSet {
    pub id: String,
    /// `(state, segments)`: asset references, with the pack that named them.
    pub states: Vec<(String, Vec<String>)>,
    /// `(stinger, asset)`.
    pub stingers: Vec<(String, String)>,
    pub threat_range: f32,
    pub battle_range: f32,
    pub volume: f32,
    /// The factions whose battles it is for (empty: anybody's).
    pub factions: Vec<String>,
    /// The states whose segments play in a mixed order, not as they are written.
    pub shuffle: Vec<String>,
    pub pack: usize,
}

impl MusicSet {
    /// Parses `music.<id>`.
    pub fn parse(id: &str, g: Get, pack: usize) -> Result<MusicSet, String> {
        let mut states = Vec::new();
        for (name, list) in g.map("states") {
            let segs: Vec<String> = match (list.as_seq(), list.as_str()) {
                (Some(s), _) => s.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                (None, Some(one)) => vec![one.to_string()],
                _ => Vec::new(),
            };
            if segs.is_empty() {
                return Err(format!("states.{name}: no segments"));
            }
            states.push((name.to_ascii_lowercase(), segs));
        }
        if states.is_empty() {
            return Err("a music set needs states (cruise, threat, battle, strategy)".into());
        }
        let shuffle: Vec<String> = g.list("shuffle").iter().map(|s| s.to_ascii_lowercase()).collect();
        if let Some(s) = shuffle.iter().find(|s| !states.iter().any(|(name, _)| name == *s)) {
            return Err(format!("shuffle: there is no state '{s}'"));
        }
        Ok(MusicSet {
            id: id.to_string(),
            states,
            stingers: g
                .map("stingers")
                .iter()
                .filter_map(|(k, v)| Some((k.to_ascii_lowercase(), v.as_str()?.to_string())))
                .collect(),
            threat_range: g.qty("threat_range", Unit::Distance).unwrap_or(12_000.0),
            battle_range: g.qty("battle_range", Unit::Distance).unwrap_or(4_000.0),
            volume: g.qty("volume", Unit::Fraction).unwrap_or(0.6).clamp(0.0, 1.0),
            factions: g.list("factions"),
            shuffle,
            pack,
        })
    }

    /// Whether the set has music of its own for `state` (else [`MusicSet::segments`] falls back).
    pub fn has(&self, state: &str) -> bool {
        self.states.iter().any(|(s, _)| s == state)
    }

    /// The segments of a state, falling back cruise → any.
    pub fn segments(&self, state: &str) -> &[String] {
        self.states
            .iter()
            .find(|(s, _)| s == state)
            .or_else(|| self.states.iter().find(|(s, _)| s == "cruise"))
            .or_else(|| self.states.first())
            .map(|(_, v)| v.as_slice())
            .unwrap_or(&[])
    }
}

/// The set (index into `sets`) for a battle with this `seed`, against craft of the factions
/// `present`: one kept for one of them, else one of the sets kept for nobody.
pub fn choose_set(sets: &[MusicSet], seed: usize, present: &[&str]) -> Option<usize> {
    let of =
        |wanted: &dyn Fn(&MusicSet) -> bool| -> Vec<usize> { (0..sets.len()).filter(|&i| wanted(&sets[i])).collect() };
    let own = of(&|s| s.factions.iter().any(|f| present.contains(&f.as_str())));
    let pick = if own.is_empty() { of(&|s| s.factions.is_empty()) } else { own };
    (!pick.is_empty()).then(|| pick[seed % pick.len()])
}

/// The state a battle's music should be in: `battle` with a hostile within
/// `battle_range` of the player, `threat` with one within `threat_range`, else `cruise`.
/// `hostiles` are the distances to the player's live hostiles.
pub fn battle_state(set: &MusicSet, hostiles: impl Iterator<Item = f32>) -> &'static str {
    let nearest = hostiles.fold(f32::MAX, f32::min);
    if nearest <= set.battle_range {
        "battle"
    } else if nearest <= set.threat_range {
        "threat"
    } else {
        "cruise"
    }
}

/// The state of the star map's music: `strategy_contacts` while an enemy is in sight
/// (`enemies`, from `Campaign::enemy_in_sight`) if the set has that state, else `strategy`.
pub fn strategy_state(set: &MusicSet, enemies: bool) -> &'static str {
    if enemies && set.has("strategy_contacts") {
        "strategy_contacts"
    } else {
        "strategy"
    }
}

/// Which of `n` segments plays at `turn` (0, 1, 2 …) in a mixed order. As with a pack of cards,
/// all of them play once before any plays again, then the pack is shuffled anew; the first of a
/// round is never the last of the one before. The same `seed` gives the same order.
///
/// Nothing has to be remembered between the calls: the order of a round is worked out from its
/// number. That makes this a **pure function** (the result depends on the arguments alone),
/// the easiest kind to test.
pub fn shuffled(turn: usize, n: usize, seed: u64) -> usize {
    // One or two segments have no other order that does not repeat one.
    if n < 3 {
        return turn % n.max(1);
    }
    let order = |round: usize| -> Vec<usize> {
        // A small random number generator (splitmix64). `wrapping_…` lets the numbers overflow
        // on purpose, which plain `+` and `*` would report as a mistake in a debug build.
        let mut x = seed.wrapping_add((round as u64).wrapping_mul(0xD1B5_4A32_D192_ED03));
        let mut next = || {
            x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        // Fisher and Yates: each place, from the last down, changes with one before it or itself.
        let mut v: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            v.swap(i, (next() % (i as u64 + 1)) as usize);
        }
        v
    };
    let round = turn / n;
    let mut now = order(round);
    // (Changing the first two leaves the last alone, so the round before needs no such look back.)
    if round > 0 && order(round - 1)[n - 1] == now[0] {
        now.swap(0, 1);
    }
    now[turn % n]
}

/// The schema of `music.<id>`.
pub fn schema() -> Ty {
    Ty::Def(vec![
        f(
            "states",
            Ty::Dict(Box::new(Ty::Either(Box::new(Ty::List(Box::new(Ty::Asset))), Box::new(Ty::Asset)))),
            "state: segments. States: cruise, threat, battle; strategy (the star map), strategy_contacts (the star map while an enemy is in sight; without it: strategy), menu (without it: strategy)",
        ),
        f("stingers", Ty::Dict(Box::new(Ty::Asset)), "death, victory, good, bad: a sound played once"),
        f("threat_range", Ty::Qty(Unit::Distance), "an enemy this close: threat"),
        f("battle_range", Ty::Qty(Unit::Distance), "an enemy this close: battle"),
        f("volume", Ty::Qty(Unit::Fraction), "music volume"),
        f("factions", Ty::List(Box::new(Ty::Name)), "play it only in battles against these factions (any battle)"),
        f(
            "shuffle",
            Ty::List(Box::new(Ty::Name)),
            "states whose segments play in a mixed order, all once before any again (none: as written)",
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::yaml;

    #[test]
    fn sets_parse_and_the_state_follows_the_nearest_enemy() {
        let n = yaml::parse("states: {cruise: [a.wav, b.wav], battle: c.wav}\nbattle_range: 3km\nthreat_range: 10km\nstingers: {death: d.wav}").unwrap();
        let s = MusicSet::parse("m", Get(&n), 0).unwrap();
        assert_eq!(s.segments("cruise"), &["a.wav".to_string(), "b.wav".to_string()]);
        assert_eq!(s.segments("threat"), s.segments("cruise"), "a missing state falls back to cruise");
        assert_eq!(battle_state(&s, [20_000.0].into_iter()), "cruise");
        assert_eq!(battle_state(&s, [20_000.0, 8_000.0].into_iter()), "threat");
        assert_eq!(battle_state(&s, [2_000.0, 8_000.0].into_iter()), "battle");
        assert_eq!(battle_state(&s, std::iter::empty()), "cruise");
        assert!(MusicSet::parse("m", Get(&yaml::parse("{}").unwrap()), 0).is_err());
    }

    #[test]
    fn the_star_map_has_music_for_enemies_only_where_the_data_has_it() {
        let set = |text: &str| MusicSet::parse("m", Get(&yaml::parse(text).unwrap()), 0);
        let old = set("states: {cruise: a.wav, strategy: b.wav}").unwrap();
        assert_eq!((strategy_state(&old, false), strategy_state(&old, true)), ("strategy", "strategy"));
        let new =
            set("states: {strategy: b.wav, strategy_contacts: [c.wav, d.wav]}\nshuffle: [strategy_contacts]").unwrap();
        assert_eq!((strategy_state(&new, false), strategy_state(&new, true)), ("strategy", "strategy_contacts"));
        assert_eq!(new.shuffle, ["strategy_contacts"]);
        assert!(set("states: {cruise: a.wav}\nshuffle: [strategy]").unwrap_err().contains("strategy"));
    }

    #[test]
    fn a_shuffled_state_plays_all_before_any_again_and_none_twice_running() {
        for seed in 0..50 {
            for n in 1..9 {
                let played: Vec<usize> = (0..n * 6).map(|t| shuffled(t, n, seed)).collect();
                for round in played.chunks(n) {
                    let mut all = round.to_vec();
                    all.sort_unstable();
                    assert_eq!(all, (0..n).collect::<Vec<_>>());
                }
                assert!(n == 1 || played.windows(2).all(|w| w[0] != w[1]), "seed {seed}, {n}: {played:?}");
            }
        }
        // The rounds differ from one another, and so do the seeds.
        let round = |r: usize, seed| (0..8).map(|i| shuffled(r * 8 + i, 8, seed)).collect::<Vec<_>>();
        assert_ne!(round(0, 1), round(1, 1));
        assert_ne!(round(0, 1), round(0, 2));
    }

    #[test]
    fn a_set_kept_for_a_faction_plays_against_it_and_never_else() {
        let set = |id: &str, more: &str| {
            let n = yaml::parse(&format!("states: {{cruise: a.wav}}\n{more}")).unwrap();
            MusicSet::parse(id, Get(&n), 0).unwrap()
        };
        let sets = [set("a", ""), set("strange", "factions: [visitors]"), set("b", "")];
        for seed in 0..6 {
            assert_ne!(choose_set(&sets, seed, &["dominion"]), Some(1));
            assert_eq!(choose_set(&sets, seed, &["dominion", "visitors"]), Some(1));
        }
        assert_eq!((choose_set(&sets, 0, &[]), choose_set(&sets, 1, &[])), (Some(0), Some(2)));
        assert_eq!(choose_set(&sets[1..2], 0, &[]), None);
    }
}
