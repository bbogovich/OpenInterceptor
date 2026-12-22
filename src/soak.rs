//! # Headless battle runs (`--soak`)
//!
//! Balancing a fight by playing it again and again is slow and subjective. A soak run
//! plays a scenario without a window, as fast as the computer allows, and reports what
//! happened to the player's ship. Two pilots stand in for the player:
//!
//! - `passive` — flies at the nearest enemy at 60 % throttle and never shoots: how long
//!   does an undefended rocket last against these enemies at this difficulty?
//! - `ai` — flown by the ship class's own behaviour, like a wingman: roughly, can an
//!   average pilot in this ship win?
//! - `idle` — sits still and does nothing: in a defence mission, how long does the
//!   player have before the enemy wins on its own?
//!
//! ```text
//! openinterceptor --campaign default --soak rocket-vs-saucer --ship comet --difficulty cadet
//! soak rocket-vs-saucer (comet, cadet, passive): destroyed at 41.2 s; 214 hits taken; 0/3 enemies destroyed
//! ```

use crate::content::Content;
use crate::sim::{ai, collision, Pilot, SimEvent, World, TICK};
use std::sync::Arc;

/// Who flies the player's ship during a soak run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoakPilot {
    Passive,
    Ai,
    Idle,
}

impl SoakPilot {
    /// Reads `passive`, `ai` or `idle` (the `--soak-pilot` values).
    pub fn parse(s: &str) -> Option<SoakPilot> {
        match s {
            "passive" => Some(SoakPilot::Passive),
            "ai" => Some(SoakPilot::Ai),
            "idle" => Some(SoakPilot::Idle),
            _ => None,
        }
    }

    /// The name `parse` reads.
    pub fn name(self) -> &'static str {
        match self {
            SoakPilot::Passive => "passive",
            SoakPilot::Ai => "ai",
            SoakPilot::Idle => "idle",
        }
    }
}

/// What a soak run found.
#[derive(Debug, Clone, PartialEq)]
pub struct SoakReport {
    /// Seconds until the player was destroyed, if it was.
    pub destroyed_at: Option<f32>,
    pub seconds: f32,
    pub hits_taken: usize,
    /// Hostile ships destroyed and present at the start.
    pub kills: usize,
    pub enemies: usize,
    /// The player's hull fraction at the end.
    pub hull: f32,
    /// When the first hit landed on the player: `destroyed_at` minus this is the time
    /// under fire, the figure to compare with `--balance`'s kill times.
    pub first_hit: Option<f32>,
    /// Hits on the player's friends (wingmen, a defended station or freighter): a
    /// scenario whose enemies go for those shows its fight here, not in `hits_taken`.
    pub friends_hit: usize,
    /// How spread out the fight was for the player, sampled twice a second.
    pub spread: Spread,
}

/// Distances from the player to the enemy fighters during a run: what decides whether a
/// person can find, follow and hit them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Spread {
    /// Metres to the nearest enemy craft at each sample.
    nearest: Vec<f32>,
    /// That craft's speed relative to the player at each sample, m/s.
    closing: Vec<f32>,
    /// The farthest an enemy craft ever was, metres.
    pub farthest: f32,
}

impl Spread {
    /// Adds one sample of the world as it is now.
    fn sample(&mut self, w: &World, player: crate::sim::ShipId) {
        let Some(me) = w.get(player) else { return };
        let mut best: Option<(f32, f32)> = None;
        for s in &w.ships {
            if !s.alive || !w.rules.hostile(me.faction, s.faction) || w.rules.ship(s.class).max_speed < 1.0 {
                continue;
            }
            let d = s.position.distance(me.position);
            self.farthest = self.farthest.max(d);
            if best.is_none_or(|(b, _)| d < b) {
                best = Some((d, (s.velocity - me.velocity).length()));
            }
        }
        if let Some((d, v)) = best {
            self.nearest.push(d);
            self.closing.push(v);
        }
    }

    /// The value below which `part` (0..1) of the samples lie; 0 without samples.
    fn quantile(v: &[f32], part: f32) -> f32 {
        let mut v = v.to_vec();
        v.sort_by(f32::total_cmp);
        v.get(((v.len() as f32 * part) as usize).min(v.len().saturating_sub(1))).copied().unwrap_or(0.0)
    }

    /// `nearest enemy 900 m (90 %: 2400 m), relative speed 310 m/s, farthest 4100 m`.
    pub fn summary(&self) -> String {
        format!(
            "nearest enemy {:.0} m (90 %: {:.0} m), relative speed {:.0} m/s, farthest {:.0} m",
            Self::quantile(&self.nearest, 0.5),
            Self::quantile(&self.nearest, 0.9),
            Self::quantile(&self.closing, 0.5),
            self.farthest
        )
    }
}

impl SoakReport {
    /// One line for the console.
    pub fn summary(&self) -> String {
        let fate = match self.destroyed_at {
            Some(t) => format!("destroyed at {t:.1} s"),
            None => format!("survived {:.0} s with {:.0}% hull", self.seconds, self.hull * 100.0),
        };
        let mut out = format!("{fate}; {} hits taken", self.hits_taken);
        if let Some(t) = self.first_hit {
            out.push_str(&format!(" (the first at {t:.1} s)"));
        }
        out.push_str(&format!(
            "; {} hits on friends; {}/{} enemies destroyed",
            self.friends_hit, self.kills, self.enemies
        ));
        out.push_str(&format!("; {}", self.spread.summary()));
        out
    }
}

/// Collision shapes for every ship class, from the models (as the game builds them).
pub fn collision_shapes(content: &Content) -> Vec<collision::Shape> {
    content
        .rules
        .ships
        .iter()
        .map(|class| match content.load_model(&class.model, class.model_pack, class.model_scale) {
            Ok(m) => collision::Shape::from_model(&m, class.kind.is_static()),
            Err(_) => collision::Shape::sphere(10.0),
        })
        .collect()
}

/// Plays mission `id` for up to `seconds` with `pilot` in the player's seat, and returns
/// the report and the mission's result (`None` if it was still running).
pub fn run_mission(
    content: &Content,
    id: &str,
    ship: Option<&str>,
    seconds: f32,
    pilot: SoakPilot,
    seed: Option<u64>,
) -> Result<(SoakReport, Option<String>), String> {
    let def = content.rules.missions.iter().find(|m| m.id == id).ok_or(format!("no mission '{id}'"))?;
    let rules = Arc::new(content.rules.clone());
    let choice = match ship {
        Some(s) => Some(rules.ship_id(s).ok_or(format!("no ship class '{s}'"))?),
        None => None,
    };
    let (mut w, mut run) =
        crate::mission::MissionRun::start(def, rules.clone(), Arc::new(collision_shapes(content)), choice)?;
    w.reseed(seed);
    let player = run.player;
    if pilot == SoakPilot::Ai {
        if let Some(s) = w.get_mut(player) {
            s.pilot = Pilot::Ai(ai::AiState::new(ai::Behaviour::Enemy, None, glam::Vec3::ZERO));
        }
    }
    let ticks = (seconds / TICK) as usize;
    let mut spread = Spread::default();
    for k in 0..ticks {
        drive(&mut w, player, pilot);
        w.step();
        if k % 30 == 0 {
            spread.sample(&w, player);
        }
        run.update(&mut w);
        if run.debrief.is_some() {
            break;
        }
    }
    let d = run.debrief.clone();
    let s = &w.ships[player.index as usize];
    let report = SoakReport {
        destroyed_at: (!s.alive && !s.departed).then_some((w.time - 0.0) as f32),
        seconds: d.as_ref().map(|d| d.seconds).unwrap_or(seconds),
        hits_taken: 0,
        kills: run.kills() as usize,
        enemies: 0,
        hull: (s.hull / w.rules.ship(s.class).hull.max(1.0)).clamp(0.0, 1.0),
        first_hit: None,
        friends_hit: 0,
        spread,
    };
    Ok((report, d.map(|d| d.result)))
}

/// Sets the player's controls for this tick (the AI pilot flies itself).
fn drive(w: &mut World, player: crate::sim::ShipId, pilot: SoakPilot) {
    match pilot {
        SoakPilot::Passive => passive_controls(w, player),
        SoakPilot::Idle => {
            if let Some(s) = w.get_mut(player) {
                s.controls = crate::sim::Controls { throttle_set: Some(0.0), ..Default::default() };
            }
        }
        SoakPilot::Ai => {}
    }
}

/// The passive pilot: 60 % throttle, nose on the nearest enemy, never shooting.
fn passive_controls(w: &mut World, player: crate::sim::ShipId) {
    let aim = crate::sim::targeting::nearest_hostile(w, player).map(|t| w.ships[t.index as usize].position);
    if let Some(s) = w.get_mut(player) {
        let mut c = crate::sim::Controls { throttle_set: Some(0.6), ..Default::default() };
        if let Some(p) = aim {
            let (pitch, yaw, roll, _) = ai::steer_towards(s, p);
            (c.pitch, c.yaw, c.roll) = (pitch, yaw, roll);
        }
        s.controls = c;
    }
}

/// Plays `scenario` for up to `seconds` with `pilot` in the player's seat.
pub fn run(
    content: &Content,
    scenario: &str,
    ship: Option<&str>,
    seconds: f32,
    pilot: SoakPilot,
    seed: Option<u64>,
) -> Result<SoakReport, String> {
    let sc = content.scenario(scenario).ok_or(format!("no scenario '{scenario}'"))?;
    let rules = Arc::new(content.rules.clone());
    let choice = match ship {
        Some(s) => Some(rules.ship_id(s).ok_or(format!("no ship class '{s}'"))?),
        None => None,
    };
    let (mut w, player) = World::from_scenario(sc, rules.clone(), Arc::new(collision_shapes(content)), choice)?;
    w.reseed(seed);
    let me = w.get(player).expect("just spawned").faction;
    let enemies = w.ships.iter().filter(|s| s.alive && rules.hostile(me, s.faction)).count();
    if pilot == SoakPilot::Ai {
        if let Some(s) = w.get_mut(player) {
            s.pilot = Pilot::Ai(ai::AiState::new(ai::Behaviour::Enemy, None, glam::Vec3::ZERO));
        }
    }
    let mut report = SoakReport {
        destroyed_at: None,
        seconds,
        hits_taken: 0,
        kills: 0,
        enemies,
        hull: 1.0,
        first_hit: None,
        friends_hit: 0,
        spread: Spread::default(),
    };
    let ticks = (seconds / TICK) as usize;
    for k in 0..ticks {
        drive(&mut w, player, pilot);
        w.step();
        if k % 30 == 0 {
            report.spread.sample(&w, player);
        }
        for e in &w.events {
            match e {
                SimEvent::Hit { ship, .. } if *ship == player => {
                    report.first_hit.get_or_insert((k + 1) as f32 * TICK);
                    report.hits_taken += 1
                }
                SimEvent::Hit { ship, .. } if !rules.hostile(me, w.ships[ship.index as usize].faction) => {
                    report.friends_hit += 1
                }
                SimEvent::Destroyed { ship, .. } if *ship == player => {
                    report.destroyed_at = Some((k + 1) as f32 * TICK);
                }
                SimEvent::Destroyed { ship, .. } if rules.hostile(me, w.ships[ship.index as usize].faction) => {
                    report.kills += 1
                }
                _ => {}
            }
        }
        if report.destroyed_at.is_some() {
            break;
        }
    }
    let s = &w.ships[player.index as usize];
    report.hull = (s.hull / w.rules.ship(s.class).hull.max(1.0)).clamp(0.0, 1.0);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentConfig;

    fn content(level: &str) -> Content {
        let packs = crate::content::checkout_dirs();
        Content::load(&ContentConfig {
            pack_dirs: packs,
            no_original: true,
            difficulty: Some(level.into()),
            ..Default::default()
        })
        .unwrap()
    }

    /// The balance promise of the default campaign: at cadet, an undefended rocket is not
    /// shot down in the first minute of the Dominion raid (whose enemies are after the
    /// station), and enemies that are after the rocket itself hit it far more at space_ace
    /// than at cadet. Three seeds each: which personalities the pilots draw differs.
    #[test]
    fn default_campaign_difficulty_scales_enemy_lethality() {
        let easy = run(&content("cadet"), "dominion-raid", Some("meteor"), 60.0, SoakPilot::Passive, None).unwrap();
        assert!(easy.destroyed_at.is_none(), "cadet: {}", easy.summary());
        let hits = |level: &str| -> usize {
            let c = content(level);
            let one = |s| run(&c, "duel-raider-saucer", Some("meteor"), 60.0, SoakPilot::Passive, Some(s));
            (1..=3).map(|s| one(s).unwrap().hits_taken).sum()
        };
        let (cadet, ace) = (hits("cadet"), hits("space_ace"));
        assert!(ace > cadet * 2, "hits in three duels: cadet {cadet}, space_ace {ace}");
    }

    /// The default campaign keeps its fights together: the nearest enemy is within 1.2 km
    /// for at least half of a duel, and never more than a few kilometres off. (Before
    /// app 0.22.70 that median was up to 3 km.)
    #[test]
    fn default_duels_stay_within_reach() {
        let c = content("cadet");
        for sc in ["duel-scout-saucer", "duel-raider-saucer", "duel-hotrod"] {
            let r = run(&c, sc, None, 90.0, SoakPilot::Ai, Some(1)).unwrap();
            let (half, most) = (Spread::quantile(&r.spread.nearest, 0.5), Spread::quantile(&r.spread.nearest, 0.9));
            assert!(half < 1200.0 && most < 2500.0, "{sc}: {}", r.summary());
        }
    }

    /// The balance promise for defence missions: at the easiest level the defended
    /// station holds for at least 150 s with nobody defending it, so a player always has
    /// time to engage more than one attacker.
    /// D-43: in the two default scenarios where the player is never hit, the enemies
    /// do engage: they go for the guard station and the freighter.
    #[test]
    fn default_scenarios_engage_the_players_friends() {
        let content = content("cadet");
        for sc in ["rocket-vs-saucer", "black-comet-ambush"] {
            let r = run(&content, sc, None, 60.0, SoakPilot::Ai, None).unwrap();
            assert!(r.friends_hit > 0, "{sc}: {}", r.summary());
        }
    }

    #[test]
    fn at_cadet_an_undefended_station_holds_for_150_seconds() {
        let (r, result) = run_mission(&content("cadet"), "defend_station", None, 150.0, SoakPilot::Idle, None).unwrap();
        assert_eq!(result, None, "still running at 150 s, not {result:?} ({})", r.summary());
    }

    /// The default campaign's Tier 2 example: the scripted saucer ace taunts once, and
    /// turns furious (its `fury` state, with its own radio line) once badly hurt.
    #[test]
    fn the_default_campaigns_scripted_ace_taunts_and_turns_furious() {
        let content = content("captain");
        let sc = content.scenario("duel-saucer-ace").unwrap();
        let rules = Arc::new(content.rules.clone());
        let (mut w, player) =
            World::from_scenario(sc, rules.clone(), Arc::new(collision_shapes(&content)), rules.ship_id("comet"))
                .unwrap();
        let ace = w.live_ids().into_iter().find(|&id| id != player).unwrap();
        let mut radio = Vec::new();
        let mut step = |w: &mut World, secs: f32| {
            for _ in 0..(secs / TICK) as usize {
                w.step();
                radio.extend(w.events.iter().filter_map(|e| match e {
                    SimEvent::Radio { text, .. } => Some(text.clone()),
                    _ => None,
                }));
            }
        };
        step(&mut w, 2.0);
        let state = |w: &World| match &w.get(ace).unwrap().pilot {
            Pilot::Ai(st) => st.state,
            _ => usize::MAX,
        };
        let def = rules.behaviour(rules.behaviour_id("saucer_ace").unwrap());
        assert_eq!(def.states[state(&w)].name, "duel");
        let hull = w.rules.ship(w.get(ace).unwrap().class).hull;
        w.get_mut(ace).unwrap().hull = 0.4 * hull;
        step(&mut w, 1.0);
        assert_eq!(def.states[state(&w)].name, "fury");
        assert_eq!(radio.len(), 2, "{radio:?}");
        assert!(radio[0].starts_with("Ace: You fly") && radio[1].starts_with("Ace: Enough"), "{radio:?}");
    }
}
