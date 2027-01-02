//! # Sound effects
//!
//! Sounds are triggered by the simulation's [`SimEvent`]s, like the visual effects.
//! [`event_sound`] decides *which* sound an event makes and *how loud* (by distance from
//! the listener) — a pure, tested function. [`SoundBank`] owns the decoded sounds and
//! plays them through macroquad.
//!
//! Original sounds are ADPCM-compressed WAVs; [`crate::formats::wav`] decodes them to
//! PCM, which is re-wrapped as a PCM WAV in memory for macroquad's player.

use crate::content::Content;
use crate::sim::{ShipId, SimEvent, World};
use glam::Vec3;
use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};
use std::collections::HashMap;

/// Which sound to play.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SoundKey {
    /// A named event sound from the rules' `[sounds]` section.
    Named(&'static str),
    /// The firing sound of a beam weapon (index into `rules.beams`).
    Beam(u16),
    /// The launch sound of a missile type.
    Missile(u16),
    /// The sound of an effect (index into `rules.effects`).
    Effect(u16),
    /// A radio voice clip (index into `rules.voice_clips`).
    Voice(u32),
    /// A music segment: set, state, segment (indices into `rules.music`).
    Music(u16, u16, u16),
    /// A music stinger: set, stinger.
    Stinger(u16, u16),
    /// Any other sound of the rules' `sounds:` section (the interface's: a button's
    /// click, a message box opening), by its index in [`SoundBank::ui_names`].
    Ui(u16),
}

/// Volume falls off with distance: full within 50 m, half at ~350 m.
pub fn attenuate(distance: f32) -> f32 {
    (1.0 / (1.0 + (distance - 50.0).max(0.0) / 300.0)).clamp(0.0, 1.0)
}

/// The sound for one event heard by `listener` at `ear`, if any.
pub fn event_sound(world: &World, e: &SimEvent, listener: ShipId, ear: Vec3) -> Option<(SoundKey, f32)> {
    let at = |p: Vec3| attenuate(p.distance(ear));
    let mine = |s: &ShipId| *s == listener;
    Some(match e {
        SimEvent::BeamFired { ship, position } => {
            let s = &world.ships[ship.index as usize];
            let beam = world.rules.ship(s.class).beams.first()?;
            (SoundKey::Beam(beam.0), if mine(ship) { 0.6 } else { at(*position) * 0.5 })
        }
        SimEvent::MissileLaunched { ship, position } => {
            let s = &world.ships[ship.index as usize];
            let rack = s.missiles.get(s.selected_rack).or(s.missiles.first())?;
            (SoundKey::Missile(rack.0 .0), if mine(ship) { 0.8 } else { at(*position) })
        }
        SimEvent::Hit { ship, position, shield } => {
            let key = if *shield { "shield_hit" } else { "hull_hit" };
            (SoundKey::Named(key), if mine(ship) { 1.0 } else { at(*position) * 0.7 })
        }
        SimEvent::Destroyed { ship, position, radius } => {
            // The model set's destroyed effect may carry its own sound.
            let s = &world.ships[ship.index as usize];
            let fx = world.rules.model_set(world.rules.ship(s.class).model_set).destroyed_effect;
            let key = match fx.filter(|e| world.rules.effect(*e).sound.is_some()) {
                Some(e) => SoundKey::Effect(e.0),
                None if *radius > 100.0 => SoundKey::Named("big_explosion"),
                None => SoundKey::Named("explosion"),
            };
            (key, at(*position).max(0.15))
        }
        SimEvent::MissileExploded { position, effect } => {
            let key = match effect.filter(|e| world.rules.effect(*e).sound.is_some()) {
                Some(e) => SoundKey::Effect(e.0),
                None => SoundKey::Named("explosion"),
            };
            (key, at(*position) * 0.6)
        }
        SimEvent::PointDefence { from, .. } => (SoundKey::Named("point_defence"), at(*from) * 0.4),
        SimEvent::LockAcquired { ship } if mine(ship) => (SoundKey::Named("lock"), 0.8),
        SimEvent::Collision { position, .. } => (SoundKey::Named("collision"), at(*position)),
        SimEvent::NoEnergy { ship } if mine(ship) => (SoundKey::Named("denied"), 0.6),
        SimEvent::SystemChanged { ship, repaired: false, .. } if mine(ship) => (SoundKey::Named("system_damage"), 0.8),
        SimEvent::Switched { ship, kind, on } => {
            let key = match kind {
                crate::content::equipment::SystemKind::Tractor => "tractor",
                crate::content::equipment::SystemKind::Cloak => "cloak",
                _ => "ecm",
            };
            let pos = world.ships.get(ship.index as usize).map(|s| s.position).unwrap_or(ear);
            (
                SoundKey::Named(key),
                if mine(ship) {
                    if *on {
                        0.8
                    } else {
                        0.5
                    }
                } else {
                    at(pos) * 0.6
                },
            )
        }
        SimEvent::Departed { ship, position, .. } => {
            (SoundKey::Named("hyperspace"), if mine(ship) { 1.0 } else { at(*position) })
        }
        _ => return None,
    })
}

/// Named event sounds the engine knows about.
pub const NAMED: [&str; 20] = [
    "mission_accomplished",
    "mission_failed",
    "explosion",
    "big_explosion",
    "shield_hit",
    "hull_hit",
    "lock",
    "missile_launch",
    "afterburner",
    "target",
    "denied",
    "collision",
    "system_damage",
    "tractor",
    "cloak",
    "ecm",
    "hyperspace",
    "jump_alarm",
    "point_defence",
    "radio_static",
];

/// Decoded, playable sounds.
#[derive(Default)]
pub struct SoundBank {
    sounds: HashMap<SoundKey, Sound>,
    /// Lengths of music segments and stingers, seconds (to know when one ends).
    lengths: HashMap<SoundKey, f32>,
    /// The effects volume from the settings (music has its own, on the player).
    pub effects_volume: f32,
    pub errors: Vec<String>,
    /// The names of the `sounds:` entries that are not engine event sounds ([`NAMED`]),
    /// in the order of their [`SoundKey::Ui`] index.
    pub ui_names: Vec<String>,
}

impl SoundBank {
    /// Loads every sound the rules mention. Missing sounds are recorded, not fatal.
    pub async fn load(content: &Content) -> SoundBank {
        let mut bank = SoundBank { effects_volume: 1.0, ..Default::default() };
        let rules = &content.rules;
        let mut wanted: Vec<(SoundKey, String, usize)> = Vec::new();
        for name in NAMED {
            if let Some((r, p)) = rules.sounds.get(name) {
                wanted.push((SoundKey::Named(name), r.clone(), *p));
            }
        }
        // Every other named sound is an interface sound a screen may play by name. The
        // names are sorted so the indices do not depend on the map's order.
        let mut ui: Vec<(&String, &(String, usize))> =
            rules.sounds.iter().filter(|(n, _)| !NAMED.contains(&n.as_str())).collect();
        ui.sort_by(|a, b| a.0.cmp(b.0));
        for (i, (name, (r, p))) in ui.into_iter().enumerate() {
            bank.ui_names.push(name.clone());
            wanted.push((SoundKey::Ui(i as u16), r.clone(), *p));
        }
        // Effect sounds: an event name from `sounds:`, or an asset in the effect's pack.
        for (i, fx) in rules.effects.iter().enumerate() {
            if let Some(snd) = &fx.sound {
                let (r, p) = rules.sounds.get(snd.as_str()).cloned().unwrap_or((snd.clone(), fx.pack));
                wanted.push((SoundKey::Effect(i as u16), r, p));
            }
        }
        for (i, b) in rules.beams.iter().enumerate() {
            if let Some(s) = &b.sound {
                wanted.push((SoundKey::Beam(i as u16), s.clone(), b.pack));
            }
        }
        for (i, m) in rules.missiles.iter().enumerate() {
            if let Some(s) = &m.sound {
                wanted.push((SoundKey::Missile(i as u16), s.clone(), m.pack));
            }
        }
        for (i, (r, p)) in rules.voice_clips.iter().enumerate() {
            wanted.push((SoundKey::Voice(i as u32), r.clone(), *p));
        }
        for (s, set) in rules.music.iter().enumerate() {
            for (k, (_, segs)) in set.states.iter().enumerate() {
                for (j, r) in segs.iter().enumerate() {
                    wanted.push((SoundKey::Music(s as u16, k as u16, j as u16), r.clone(), set.pack));
                }
            }
            for (k, (_, r)) in set.stingers.iter().enumerate() {
                wanted.push((SoundKey::Stinger(s as u16, k as u16), r.clone(), set.pack));
            }
        }
        for (key, reference, pack) in wanted {
            match content.load_sound(&reference, pack) {
                Ok(pcm) => match load_sound_from_bytes(&pcm.to_wav_bytes()).await {
                    Ok(s) => {
                        if matches!(key, SoundKey::Music(..) | SoundKey::Stinger(..) | SoundKey::Voice(..)) {
                            bank.lengths.insert(key.clone(), pcm.duration());
                        }
                        bank.sounds.insert(key, s);
                    }
                    Err(e) => bank.errors.push(format!("{reference}: {e:?}")),
                },
                Err(e) => bank.errors.push(e),
            }
        }
        bank
    }

    /// Plays a named event sound (one of [`NAMED`]) by its name.
    pub fn play_named(&self, name: &str, volume: f32) {
        if let Some(n) = NAMED.iter().find(|n| **n == name) {
            self.play(&SoundKey::Named(n), volume);
        }
    }

    /// Plays an interface sound by its `sounds:` name (`none`, or a name not loaded, plays
    /// nothing).
    pub fn play_ui(&self, name: &str) {
        if let Some(i) = self.ui_names.iter().position(|n| n == name) {
            self.play(&SoundKey::Ui(i as u16), 1.0);
        }
    }

    /// The length of a loaded music segment, stinger or voice clip, seconds.
    pub fn length(&self, key: &SoundKey) -> Option<f32> {
        self.lengths.get(key).copied()
    }

    /// Stops a sound (a music segment cut short when leaving a screen).
    pub fn stop(&self, key: &SoundKey) {
        if let Some(s) = self.sounds.get(key) {
            macroquad::audio::stop_sound(s);
        }
    }

    /// Changes how loud a piece of music that plays is (0..1).
    pub fn set_volume(&self, key: &SoundKey, volume: f32) {
        if let Some(s) = self.sounds.get(key) {
            macroquad::audio::set_sound_volume(s, volume);
        }
    }

    /// Plays one sound at `volume` (0..1).
    pub fn play(&self, key: &SoundKey, volume: f32) {
        // Music and stingers carry the music volume already; everything else the effects'.
        let volume = if matches!(key, SoundKey::Music(..) | SoundKey::Stinger(..)) {
            volume
        } else {
            volume * self.effects_volume
        };
        if volume < 0.02 {
            return;
        }
        if let Some(s) = self.sounds.get(key) {
            play_sound(s, PlaySoundParams { looped: false, volume });
        }
    }

    /// Plays the sounds for this tick's events.
    pub fn play_events(&self, world: &World, listener: ShipId, ear: Vec3) {
        for e in &world.events {
            if let Some((key, volume)) = event_sound(world, e, listener, ear) {
                self.play(&key, volume);
            }
            // So is the collapse of a portal. (Its station may be gone; its class is still known.)
            if let SimEvent::PortalClosed { ship, .. } = e {
                let class = world.rules.ship(world.ships[ship.index as usize].class);
                if let Some(name) = class.portal.as_ref().and_then(|p| p.sound.as_ref()) {
                    self.play_named(name, 1.0);
                    self.play_ui(name);
                }
            }
            // A superweapon is heard wherever one is; its sound is any name of `sounds:`.
            if let SimEvent::SuperweaponFired { ship, .. } = e {
                let class = world.rules.ship(world.ships[ship.index as usize].class);
                if let Some(name) = class.superweapon.as_ref().and_then(|g| g.beam.sound.as_ref()) {
                    self.play_named(name, 1.0);
                    self.play_ui(name);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::rules::FactionId;
    use crate::sim::test_support::world;
    use crate::sim::Pilot;
    use glam::Quat;

    #[test]
    fn attenuation_falls_with_distance() {
        assert_eq!(attenuate(10.0), 1.0);
        assert!((attenuate(350.0) - 0.5).abs() < 1e-6);
        assert!(attenuate(5000.0) < 0.1);
    }

    #[test]
    fn events_choose_sounds_and_volumes() {
        let mut w = world();
        let f = w.rules.ship_id("fighter").unwrap();
        let me = w.spawn(f, FactionId(0), "me", Vec3::ZERO, Quat::IDENTITY, Pilot::External);
        let other = w.spawn(f, FactionId(1), "o", Vec3::new(0.0, 0.0, -2000.0), Quat::IDENTITY, Pilot::External);
        let ear = Vec3::ZERO;
        let s = |e: SimEvent| event_sound(&w, &e, me, ear);
        assert_eq!(s(SimEvent::BeamFired { ship: me, position: Vec3::ZERO }), Some((SoundKey::Beam(0), 0.6)));
        let far = s(SimEvent::BeamFired { ship: other, position: Vec3::new(0.0, 0.0, -2000.0) }).unwrap();
        assert!(far.1 < 0.1);
        assert_eq!(s(SimEvent::MissileLaunched { ship: me, position: Vec3::ZERO }).unwrap().0, SoundKey::Missile(0));
        assert_eq!(
            s(SimEvent::Hit { ship: me, position: Vec3::ZERO, shield: true }),
            Some((SoundKey::Named("shield_hit"), 1.0))
        );
        assert_eq!(
            s(SimEvent::Hit { ship: me, position: Vec3::ZERO, shield: false }).unwrap().0,
            SoundKey::Named("hull_hit")
        );
        assert_eq!(
            s(SimEvent::Destroyed { ship: other, position: Vec3::ZERO, radius: 500.0 }).unwrap().0,
            SoundKey::Named("big_explosion")
        );
        assert_eq!(
            s(SimEvent::Destroyed { ship: other, position: Vec3::new(0.0, 0.0, -1e6), radius: 5.0 }).unwrap().1,
            0.15,
            "always faintly audible"
        );
        assert_eq!(s(SimEvent::LockAcquired { ship: me }).unwrap().0, SoundKey::Named("lock"));
        assert_eq!(s(SimEvent::LockAcquired { ship: other }), None, "only the listener's lock tone");
        assert_eq!(s(SimEvent::NoEnergy { ship: me }).unwrap().0, SoundKey::Named("denied"));
        assert_eq!(
            s(SimEvent::MissileExploded { position: Vec3::ZERO, effect: None }).unwrap().0,
            SoundKey::Named("explosion")
        );
        assert_eq!(s(SimEvent::Collision { ship: me, position: Vec3::ZERO }).unwrap().0, SoundKey::Named("collision"));
        assert_eq!(s(SimEvent::Message { ship: me, text: "x".into() }), None);
        let dmg =
            SimEvent::SystemChanged { ship: me, system: 0, condition: crate::sim::Condition::Damaged, repaired: false };
        assert_eq!(s(dmg).unwrap().0, SoundKey::Named("system_damage"));
        let on = SimEvent::Switched { ship: me, kind: crate::content::equipment::SystemKind::Cloak, on: true };
        assert_eq!(s(on), Some((SoundKey::Named("cloak"), 0.8)));
        assert_eq!(
            s(SimEvent::Departed { ship: me, position: Vec3::ZERO, jumped: true }).unwrap().0,
            SoundKey::Named("hyperspace")
        );
    }
}

/// What a cue of the battle's music is about, the least important first. `derive(PartialOrd)`
/// makes the order of the lines the order of the values, so two cues can be compared with `<`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cue {
    /// The player shot somebody down.
    Kill,
    /// Somebody has come.
    Arrival,
    /// Somebody very large has come.
    Great,
    /// One of the squadron is lost.
    Lost,
    /// What was to be protected is lost.
    Setback,
}

/// Seconds for which a cue about an arrival is not played again: a squadron comes one by one, and
/// several groups often come together.
const ARRIVAL_GAP: f64 = 8.0;
/// How loud the music itself goes on under a cue.
const UNDER_CUE: f32 = 0.35;

/// The cue that plays, and when each was last heard.
#[derive(Debug, Default)]
struct CueDesk {
    playing: Option<(SoundKey, Cue, f64)>,
    heard: Vec<(String, f64)>,
}

impl CueDesk {
    /// Whether cue `name` may begin at `now`: nothing as important plays, and it is not the echo
    /// of one that has just been. Remembers it if so.
    fn admit(&mut self, cue: Cue, name: &str, now: f64) -> bool {
        if self.playing.as_ref().is_some_and(|(_, c, end)| now < *end && *c >= cue) {
            return false;
        }
        let gap = if matches!(cue, Cue::Arrival | Cue::Great) { ARRIVAL_GAP } else { 0.0 };
        match self.heard.iter_mut().find(|(n, _)| n == name) {
            Some((_, last)) if now - *last < gap => return false,
            Some((_, last)) => *last = now,
            None => self.heard.push((name.to_string(), now)),
        }
        true
    }
}

/// Plays a music set: one segment at a time, moving to the wanted state only when a
/// segment ends (the original's `segment_end` transition), so the music never cuts
/// mid-phrase. Owned by the app; the screens tell it which state they want each frame.
#[derive(Debug, Default)]
pub struct MusicPlayer {
    /// The set playing (index into `rules.music`).
    set: Option<usize>,
    /// The segment playing, and when it ends (`get_time` seconds).
    playing: Option<(SoundKey, f64)>,
    /// Segments played so far (each state walks its segment list in turn).
    count: usize,
    /// For the states a set shuffles: `(set, segments' state)` and how many of it have played. It
    /// outlasts a change of the set, so that the star map does not begin with the same tune
    /// after every battle.
    turns: Vec<((usize, String), usize)>,
    /// Makes the mixed order another one every time the game runs.
    seed: u64,
    /// The short pieces over it (`stingers:` such as `kill`).
    cues: CueDesk,
    /// The music has been turned down for one of them.
    low: bool,
    /// Music volume from the settings, 0..1 (the set's own volume multiplies it).
    pub volume: f32,
}

/// The next segment to play: the wanted state's segment at `count`, as a key.
pub fn next_segment(
    set: &crate::content::music::MusicSet,
    set_index: usize,
    state: &str,
    count: usize,
) -> Option<SoundKey> {
    let segs = set.segments(state);
    if segs.is_empty() {
        return None;
    }
    let state_index = set.states.iter().position(|(_, v)| v.as_slice() == segs)?;
    Some(SoundKey::Music(set_index as u16, state_index as u16, (count % segs.len()) as u16))
}

impl MusicPlayer {
    /// A silent player at `volume` (0..1).
    pub fn new(volume: f32) -> MusicPlayer {
        // (The clock is good enough as a source of chance here; one set before 1970 gives 0.)
        let seed =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        MusicPlayer { volume, seed, ..Default::default() }
    }

    /// The segment that follows in `state` of set `index`: the next of its list or, where the
    /// set shuffles that state, the next of a mixed order.
    fn advance(&mut self, set: &crate::content::music::MusicSet, index: usize, state: &str) -> Option<SoundKey> {
        if !set.shuffle.iter().any(|s| s == state) {
            let key = next_segment(set, index, state, self.count)?;
            self.count += 1;
            return Some(key);
        }
        let at = match self.turns.iter().position(|((s, name), _)| *s == index && name == state) {
            Some(at) => at,
            None => {
                self.turns.push(((index, state.to_string()), 0));
                self.turns.len() - 1
            }
        };
        let turn = self.turns[at].1;
        self.turns[at].1 += 1;
        let pick = crate::content::music::shuffled(turn, set.segments(state).len(), self.seed);
        next_segment(set, index, state, pick)
    }

    /// Called every frame with the set and state wanted (`None`: silence). Starts the
    /// next segment when the current one has ended (or the set changed).
    pub fn frame(
        &mut self,
        bank: &SoundBank,
        rules: &crate::content::rules::Ruleset,
        set: Option<usize>,
        state: &str,
        now: f64,
    ) {
        if set != self.set {
            if let Some((k, _)) = self.playing.take() {
                bank.stop(&k);
            }
            self.set = set;
            self.count = 0;
        }
        let Some(s) = set.and_then(|s| rules.music.get(s).map(|m| (s, m))) else { return };
        // Under a cue the music steps back.
        let low = self.cues.playing.as_ref().is_some_and(|(.., end)| now < *end);
        let level = (s.1.volume * self.volume).clamp(0.0, 1.0) * if low { UNDER_CUE } else { 1.0 };
        if low != self.low {
            self.low = low;
            if let Some((key, _)) = &self.playing {
                bank.set_volume(key, level);
            }
        }
        if self.playing.as_ref().is_some_and(|(_, end)| now < *end - 0.02) {
            return;
        }
        let Some(key) = self.advance(s.1, s.0, state) else { return };
        let len = bank.length(&key).unwrap_or(4.0).max(0.25) as f64;
        bank.play(&key, level);
        self.playing = Some((key, now + len));
    }

    /// Plays a stinger of the current set once (death, victory, good, bad).
    pub fn stinger(&self, bank: &SoundBank, rules: &crate::content::rules::Ruleset, name: &str) {
        let Some(s) = self.set.and_then(|s| rules.music.get(s).map(|m| (s, m))) else { return };
        if let Some(k) = s.1.stingers.iter().position(|(n, _)| n == name) {
            bank.play(&SoundKey::Stinger(s.0 as u16, k as u16), (s.1.volume * self.volume).clamp(0.0, 1.0));
        }
    }

    /// Plays the first of `names` that the current set has among its stingers as a cue of the
    /// battle, over the music, if nothing more important plays ([`CueDesk::admit`]). `now` as in
    /// [`MusicPlayer::frame`].
    pub fn cue(
        &mut self,
        bank: &SoundBank,
        rules: &crate::content::rules::Ruleset,
        cue: Cue,
        names: &[String],
        now: f64,
    ) {
        let Some((s, set)) = self.set.and_then(|s| rules.music.get(s).map(|m| (s, m))) else { return };
        let Some(k) = names.iter().find_map(|name| set.stingers.iter().position(|(n, _)| n == name)) else { return };
        if !self.cues.admit(cue, &set.stingers[k].0, now) {
            return;
        }
        if let Some((old, ..)) = self.cues.playing.take() {
            bank.stop(&old);
        }
        let key = SoundKey::Stinger(s as u16, k as u16);
        bank.play(&key, (set.volume * self.volume).clamp(0.0, 1.0));
        let length = f64::from(bank.length(&key).unwrap_or(2.0));
        self.cues.playing = Some((key, cue, now + length));
    }

    /// Stops the music (leaving a screen with music).
    pub fn stop(&mut self, bank: &SoundBank) {
        if let Some((k, ..)) = self.cues.playing.take() {
            bank.stop(&k);
        }
        self.cues.heard.clear();
        self.low = false;
        if let Some((k, _)) = self.playing.take() {
            bank.stop(&k);
        }
        self.set = None;
    }
}

#[cfg(test)]
mod music_tests {
    use super::*;

    #[test]
    fn a_cue_is_not_repeated_and_gives_way_to_a_more_important_one() {
        let mut d = CueDesk::default();
        assert!(d.admit(Cue::Arrival, "arrival_enemy", 10.0));
        assert!(!d.admit(Cue::Arrival, "arrival_enemy", 10.5), "the second of the same squadron");
        d.playing = Some((SoundKey::Stinger(0, 0), Cue::Arrival, 12.0));
        assert!(!d.admit(Cue::Kill, "kill", 11.0), "it waits for nothing, it just is not heard");
        assert!(d.admit(Cue::Lost, "wingman_lost", 11.0), "this one has to be");
        d.playing = Some((SoundKey::Stinger(0, 1), Cue::Lost, 14.0));
        assert!(!d.admit(Cue::Great, "arrival_big", 12.0));
        assert!(d.admit(Cue::Great, "arrival_big", 14.0), "what was not played does not count as heard");
        d.playing = None;
        assert!(d.admit(Cue::Kill, "kill", 20.0) && d.admit(Cue::Kill, "kill", 21.0));
        assert!(!d.admit(Cue::Arrival, "arrival_enemy", 17.9) && d.admit(Cue::Arrival, "arrival_enemy", 18.0));
    }

    #[test]
    fn segments_cycle_within_the_wanted_state() {
        let n = crate::formats::yaml::parse("states: {cruise: [a, b], battle: [c, d, e]}").unwrap();
        let set = crate::content::music::MusicSet::parse("m", crate::content::schema::Get(&n), 0).unwrap();
        assert_eq!(next_segment(&set, 2, "cruise", 0), Some(SoundKey::Music(2, 0, 0)));
        assert_eq!(next_segment(&set, 2, "cruise", 3), Some(SoundKey::Music(2, 0, 1)));
        assert_eq!(next_segment(&set, 2, "battle", 4), Some(SoundKey::Music(2, 1, 1)));
        assert_eq!(next_segment(&set, 2, "threat", 0), Some(SoundKey::Music(2, 0, 0)), "missing: cruise");
    }

    #[test]
    fn a_shuffled_state_goes_on_where_it_was_and_the_others_keep_their_order() {
        let n = crate::formats::yaml::parse(
            "states: {cruise: [a, b, c], strategy: [d, e, f, g], strategy_contacts: [h, i, j]}\nshuffle: [strategy, strategy_contacts]",
        )
        .unwrap();
        let set = crate::content::music::MusicSet::parse("m", crate::content::schema::Get(&n), 0).unwrap();
        let mut p = MusicPlayer { seed: 5, ..Default::default() };
        let mut next = |state: &str| match p.advance(&set, 0, state) {
            Some(SoundKey::Music(0, state, segment)) => (state, segment),
            other => panic!("{other:?}"),
        };
        assert_eq!([next("cruise"), next("cruise"), next("cruise"), next("cruise")], [(0, 0), (0, 1), (0, 2), (0, 0)]);
        // Two of the four, an alarm, and then the other two: nothing is heard twice.
        let mut calm = vec![next("strategy"), next("strategy")];
        let mut tense = vec![next("strategy_contacts"), next("strategy_contacts"), next("strategy_contacts")];
        calm.extend([next("strategy"), next("strategy")]);
        calm.sort_unstable();
        tense.sort_unstable();
        assert_eq!(calm, [(1, 0), (1, 1), (1, 2), (1, 3)]);
        assert_eq!(tense, [(2, 0), (2, 1), (2, 2)]);
    }
}
