//! # The flight screen's simulation ticks
//!
//! The simulation runs at a fixed 60 Hz whatever the frame rate: the frame's time is
//! added to an *accumulator* and one tick is taken out of it at a time. After each tick
//! the presentation layers catch up with what happened: effects, sounds, messages, the
//! mission's referee and the radio.
//!
//! A child module of `flight` (see [`FlightSession`]'s fields there).

use super::{event_messages, radio, receive, wingman_voice, FlightSession, Source};
use crate::app::AppContext;
use crate::sim::{ai::Behaviour, Controls, Pilot, SimEvent, TICK};

impl FlightSession {
    /// Runs the ticks this frame's time `dt` allows, unless the battle is waiting for
    /// something on screen.
    pub(super) fn simulate(&mut self, ctx: &mut AppContext, controls: Controls, dt: f32) {
        // --- Simulation -------------------------------------------------------------
        let over = self.debrief_shown();
        if !self.paused && !self.menu_open && !self.help_open && self.cond.is_none() && self.editor.is_none() && !over {
            if let Some(s) = self.world.get_mut(self.player) {
                // Whatever is still set in `s.controls` was not consumed by a tick yet.
                s.controls = controls.carry_unconsumed(&s.controls);
            }
            self.accumulator += dt;
            while self.accumulator >= TICK {
                self.tick(ctx);
                self.accumulator -= TICK;
            }
            self.effects.update(dt);
        }
    }

    /// One tick and everything that follows from it.
    fn tick(&mut self, ctx: &mut AppContext) {
        self.world.step();
        self.effects.on_events(&self.world);
        let ear = self.world.ships[self.player.index as usize].position;
        ctx.sounds.play_events(&self.world, self.player, ear);
        for (text, source) in event_messages(&self.world, self.player) {
            match source {
                Source::Own => self.messages.push(self.world.time, text),
                Source::Radio(who) => {
                    receive(ctx, &mut self.received, &mut self.messages, &self.world, text, who);
                }
            }
        }
        self.referee_tick(ctx);
        self.react_to_events(ctx);
        self.feel_hits();
        self.received.update(&self.world.rules.flight.messages, self.world.time);
    }

    /// The mission's referee after a tick: its messages and chatter, and the result.
    fn referee_tick(&mut self, ctx: &mut AppContext) {
        if let Some(m) = &mut self.mission {
            let ended = m.debrief.is_some();
            for (k, line) in m.update(&mut self.world).into_iter().enumerate() {
                let spoken = m.voices.iter().find(|s| s.line == k);
                // A line that names nobody is said by whoever speaks for the mission.
                let who = spoken.and_then(|s| s.speaker).or(self.world.rules.flight.messages.speaker_set);
                receive(ctx, &mut self.received, &mut self.messages, &self.world, line, who);
                if let Some(clip) = spoken.and_then(|s| s.clip) {
                    radio(ctx, &mut self.received, &self.world, clip, who);
                }
            }
            // The computer's verdict at the end.
            if let (false, Some(d)) = (ended, &m.debrief) {
                self.ended_at = Some(self.world.time);
                self.decided_at = self.world.time;
                let name = if d.result == "win" { "mission_accomplished" } else { "mission_failed" };
                let stinger = if d.result == "win" { "victory" } else { "death" };
                ctx.music.stinger(&ctx.sounds, &self.world.rules, stinger);
                ctx.sounds.play(&crate::audio::SoundKey::Named(name), 0.9);
            }
        }
        // While enemies are left the wait for the debrief does not begin.
        if self.enemies_holding() > 0 {
            self.ended_at = Some(self.world.time);
        }
    }

    /// Hits on the player's craft: the jolt, the static and the flash.
    fn feel_hits(&mut self) {
        let rules = &self.world.rules.flight.hits;
        let me = &self.world.ships[self.player.index as usize];
        // The event says where; how hard is what the craft has lost since the last tick.
        let lost = self.trauma.lost(me.shield_fore + me.shield_aft + me.armor + me.armor_aft + me.hull);
        for e in &self.world.events {
            if let SimEvent::Hit { ship, position, shield } = e {
                if *ship == self.player {
                    let side = crate::hud::trauma::side(me.rotation, *position - me.position);
                    self.trauma.hit(rules, lost, *shield, side);
                }
            }
        }
        self.trauma.update(rules, TICK);
        // And what struck systems do to the instruments.
        if self.world.rules.flight.faults.rules.is_empty() {
            return;
        }
        let blows = |e: &&SimEvent| matches!(e, SimEvent::SystemsStruck { ship } if *ship == self.player);
        let blows = self.world.events.iter().filter(blows).count();
        let seen = |s: &crate::sim::SystemState| crate::hud::faults::Seen {
            kind: s.kind,
            left: (s.hp / s.max.max(1.0)).max(0.0),
            destroyed: s.destroyed,
        };
        let systems: Vec<_> = me.systems.iter().map(seen).collect();
        self.faults.look(&self.world.rules.flight.faults, &systems, blows, self.world.time, TICK);
        self.faults.look_at_bands([me.shield_fore, me.shield_aft, me.armor, me.armor_aft, me.hull], self.world.time);
    }

    /// What this tick's events mean for the screen: hits on the player, radio calls and
    /// captured prizes.
    fn react_to_events(&mut self, ctx: &mut AppContext) {
        // Somebody is coming. The mission opens jump points after this tick's sounds were played
        // (`play_events`), so the alarm is given here; one is enough for several at once.
        if self.world.events.iter().any(|e| matches!(e, SimEvent::JumpPointOpening { .. })) {
            ctx.sounds.play(&crate::audio::SoundKey::Named("jump_alarm"), 0.7);
        }
        for e in &self.world.events {
            if let SimEvent::Hit { ship, shield, .. } = e {
                if *ship == self.player {
                    self.console_hits[0] += 1;
                    self.console_hits[1] += u32::from(!*shield);
                }
            }
            // A wingman lost: another says so on the radio.
            if let SimEvent::Destroyed { ship, .. } = e {
                let was_wingman = matches!(&self.world.ships[ship.index as usize].pilot,
                            Pilot::Ai(a) if a.behaviour == Behaviour::Wingman && a.leader == Some(self.player));
                if was_wingman && !self.radio_silence {
                    let pick = (self.world.time * 11.0) as usize;
                    if let Some(clip) = wingman_voice(&self.world, self.player, Some(*ship), "down", pick) {
                        radio(ctx, &mut self.received, &self.world, clip, None);
                    }
                }
            }
            // A voice line on the radio (`RadioLine`): the speaker's voice set, or
            // one of the player's wingmen's (a Nova bomb's messages).
            if let SimEvent::RadioLine { ship, line, wingmen } = e {
                let pick = (self.world.time * 13.0) as usize;
                let clip = if *wingmen && self.radio_silence {
                    None
                } else if *wingmen {
                    wingman_voice(&self.world, self.player, None, line, pick)
                } else {
                    let s = &self.world.ships[ship.index as usize];
                    s.voice.and_then(|v| self.world.rules.voices.get(v as usize)).and_then(|v| {
                        let c = v.clips(line);
                        (!c.is_empty()).then(|| c[pick % c.len()])
                    })
                };
                match clip {
                    // The player's own voice: heard, but nobody is calling.
                    Some(clip) if *ship == self.player && !*wingmen => {
                        ctx.sounds.play(&crate::audio::SoundKey::Voice(clip), 0.9);
                    }
                    Some(clip) => radio(ctx, &mut self.received, &self.world, clip, None),
                    None => {}
                }
            }
            if let SimEvent::Captured { captor, prize } = e {
                if *captor == self.player {
                    let class = self.world.ships[prize.index as usize].class;
                    self.captured.push(self.world.rules.ship(class).name.clone());
                    self.captured_ids.push(*prize);
                }
            }
        }
    }
}
