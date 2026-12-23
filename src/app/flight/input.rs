//! # The flight screen's input
//!
//! The first half of [`FlightSession::frame`]: everything the player's keys, mouse and
//! pad do before the simulation runs. Each step is a method of its own, called by
//! `frame` in a fixed order; a method returns `Some(next)` when the frame ends there
//! (the screen changes, or the key press must not reach anything else).
//!
//! This is a *child module* of `flight`: Rust lets a child see its parent's private
//! fields, so the `impl` block here works on [`FlightSession`] as if it were written
//! in the parent file.

use super::{apply_command, radio, wingman_voice, FlightSession, LayoutEditor, WING_MENU};
use crate::app::{AppContext, Next};
use crate::input::{Command, RawInput, View};
use crate::sim::Controls;
use macroquad::prelude::*;

impl FlightSession {
    /// Reads this frame's devices, with the pad standing in for keys on the screens that
    /// read only keys, and the tablet console's input merged in.
    pub(super) fn read_input(&mut self, ctx: &mut AppContext) -> RawInput {
        let mut raw = ctx.devices.read();
        // The Enter (or pad A) that started this battle must not also fire the guns.
        self.start_guard.filter(&mut raw);
        // The pad in the debrief and the pause menu, which otherwise read only keys.
        {
            use crate::input::gamepad::Button as B;
            if self.mission.as_ref().is_some_and(|m| m.debrief.is_some()) && self.debrief_shown() {
                raw.pad_as_keys(&[(B::Start, "enter"), (B::A, "enter"), (B::B, "escape"), (B::Back, "escape")]);
            } else if self.menu_open {
                raw.pad_as_keys(&[(B::B, "escape"), (B::Start, "escape"), (B::X, "r"), (B::Y, "k"), (B::Back, "l")]);
            }
        }
        self.console_frame(ctx, &mut raw);
        raw
    }

    /// F12 opens or closes the cockpit layout editor, which then handles this frame.
    pub(super) fn layout_editor_input(&mut self, ctx: &mut AppContext, raw: &RawInput) {
        // F12 in the cockpit view opens the layout editor (the battle pauses).
        let in_custom_cockpit = self.view == View::Cockpit && (self.cockpit.is_some() || self.cockpit_model.is_some());
        if raw.pressed.contains("f12") && in_custom_cockpit {
            self.editor = match self.editor {
                Some(_) => None,
                None => Some(LayoutEditor {
                    selected: 0,
                    drag: None,
                    message: "Tab: next instrument   click/drag: place   wheel or +/-: size   S: save   F12/Esc: done"
                        .into(),
                    changed: false,
                }),
            };
        }
        if self.editor.is_some() {
            self.edit_layout(ctx, raw);
        }
    }

    /// The wingman menu, while open, takes its keys out of `controls` and `commands`
    /// and adds the chosen order.
    pub(super) fn wing_menu_input(&mut self, raw: &RawInput, controls: &mut Controls, commands: &mut Vec<Command>) {
        // --- Wingman menu: digits (or the d-pad and A) choose, the menu key closes ----
        if let Some(sel) = self.wing_menu {
            let pressed = |k: &str| raw.pressed.contains(k);
            let n = WING_MENU.len();
            let mut choice = (1..=n).find(|d| pressed(&format!("key{d}")) || pressed(&format!("kp{d}")));
            let mut highlight = sel;
            if raw.pad_pressed(crate::input::gamepad::Button::DpadDown) {
                highlight = (sel + 1) % n;
            }
            if raw.pad_pressed(crate::input::gamepad::Button::DpadUp) {
                highlight = (sel + n - 1) % n;
            }
            if raw.pad_pressed(crate::input::gamepad::Button::A) {
                choice = Some(sel + 1);
            }
            let close = raw.pad_pressed(crate::input::gamepad::Button::B) || commands.contains(&Command::WingMenu);
            self.wing_menu = Some(highlight);
            // While the menu is open the d-pad and A belong to it, not to the throttle,
            // the MFD or the afterburner.
            controls.throttle_delta = 0.0;
            controls.afterburner = false;
            commands.retain(|c| !matches!(c, Command::MfdNext | Command::MfdPrev | Command::WingMenu));
            if let Some(k) = choice {
                commands.push(WING_MENU[k - 1].1);
                self.wing_menu = None;
            } else if close {
                self.wing_menu = None;
            }
        }
    }

    /// What the mission says about `result` (its `debrief:`); empty when it says nothing.
    fn closing_words(&self, result: &str) -> String {
        self.mission.as_ref().map(|m| m.def.closing_words(result)).unwrap_or_default()
    }

    /// `--battle-result` (testbed): ends a campaign battle with the given result.
    pub(super) fn testbed_result(&mut self, ctx: &mut AppContext) -> Option<Next> {
        // --- `--battle-result` (testbed): the battle ends by itself after a second ------
        if let Some(result) = ctx.battle_result.as_ref().filter(|_| self.campaign_battle && self.world.time > 1.0) {
            // What the mission does then, but for the words and scripts of the battle itself.
            let outcome = self.mission.as_ref().map(|m| m.def.outcome(result)).unwrap_or_default();
            let kept = outcome.iter().filter(|a| !matches!(a.name, "message" | "script"));
            ctx.battle_report = Some(crate::app::strategy::BattleReport {
                result: result.clone(),
                text: self.closing_words(result),
                actions: kept.map(|a| a.display()).collect(),
                condition: self.condition(),
                squadron: self.squadron_report(),
                ..Default::default()
            });
            return Some(Next::Strategy);
        }

        None
    }

    /// The keys that act once the mission has a result: skip the wait, then leave the
    /// debrief.
    pub(super) fn debrief_input(&mut self, ctx: &mut AppContext, raw: &RawInput) -> Option<Next> {
        // --- Debrief: the mission is over ---------------------------------------------
        // Between the result and the debrief, Enter skips the wait.
        if self.mission.as_ref().is_some_and(|m| m.debrief.is_some()) && !self.debrief_shown() {
            if raw.pressed.contains("enter") {
                self.skip_wait = true;
                return Some(Next::Stay); // this press only opens the debrief
            }
        } else if self.debrief_shown() && self.campaign_battle {
            // A campaign battle: any key returns to the campaign with the result.
            // (at once when it has a debriefing screen of its own).
            let screen = ctx.content.rules.debriefing_screen.is_some() && ctx.content.rules.strategy_screen.is_some();
            if screen || raw.pressed.contains("enter") || raw.pressed.contains("escape") {
                self.report_campaign_result(ctx);
                return Some(Next::Strategy);
            }
        } else if self.debrief_shown() {
            if raw.pressed.contains("enter") {
                return Some(self.again());
            }
            if raw.pressed.contains("escape") || raw.pressed.contains("l") {
                return Some(Next::Launcher);
            }
        }

        None
    }

    /// Leaves the won or lost campaign battle's report for the strategy screen.
    fn report_campaign_result(&self, ctx: &mut AppContext) {
        if let Some(d) = self.mission.as_ref().and_then(|m| m.debrief.as_ref()) {
            // The outcome's actions, and each prize the tractor beam brought home
            // (kept only if the outcome says `capture`).
            let mut actions = d.campaign.clone();
            actions.extend(self.captured_ids.iter().map(|id| format!("captured({id})")));
            // And each enemy destroyed, by class (salvage and research triggers).
            actions.extend(d.destroyed.iter().map(|id| format!("destroyed({id})")));
            actions.extend(d.lost.iter().map(|id| format!("lost({id})")));
            actions.extend(d.saved.iter().map(|id| format!("saved({id})")));
            // The pilot's health, read from the slot (a lost craft's too).
            let pilot_health = self.world.ships.get(self.player.index as usize).and_then(|s| s.pilot_health);
            ctx.battle_report = Some(crate::app::strategy::BattleReport {
                result: d.result.clone(),
                player_lost: d.player_lost,
                text: d.text.clone(),
                losses: d.losses,
                seconds: d.seconds,
                optional: d.optional.clone(),
                actions,
                kills: d.kills,
                cargo: d.cargo,
                pilot_health,
                condition: self.condition(),
                squadron: self.squadron_report(),
                ships: d.ships.clone(),
                prisoners: d.prisoners,
            });
        }
    }

    /// Hands this frame's keys to whichever is on top: the condition console, the keys
    /// help, the pause menu, or else the battle itself. `alive` is whether the player's
    /// craft still exists.
    pub(super) fn overlay_input(
        &mut self,
        ctx: &mut AppContext,
        raw: &RawInput,
        commands: &[Command],
        alive: bool,
    ) -> Option<Next> {
        // --- Condition console (testbed, R-TST-008): type a battle condition, see its
        // value now. ` opens and closes it; Esc closes; the battle waits meanwhile.
        if is_key_pressed(KeyCode::GraveAccent) && !self.menu_open && !self.help_open {
            self.cond = if self.cond.is_some() { None } else { Some(String::new()) };
            while get_char_pressed().is_some() {} // the opening key is not part of the text
        }
        // --- Pause menu -------------------------------------------------------------
        if self.cond.is_some() {
            self.condition_console_input(raw);
        } else if self.help_open {
            if raw.pressed.contains("escape") || commands.contains(&Command::Help) {
                self.help_open = false;
            }
        } else if self.menu_open {
            return self.pause_menu_input(ctx, raw);
        } else {
            self.battle_commands(ctx, commands);
            if !alive
                && (raw.pressed.contains("enter")
                    || raw.pad.is_some_and(|p| p.button(crate::input::gamepad::Button::A)))
            {
                return Some(self.again());
            }
        }
        None
    }

    /// Typing into the testbed's condition console.
    fn condition_console_input(&mut self, raw: &RawInput) {
        let Some(text) = &mut self.cond else { return };
        while let Some(ch) = get_char_pressed() {
            if ch != '`' && !ch.is_control() {
                text.push(ch);
            }
        }
        if is_key_pressed(KeyCode::Backspace) {
            text.pop();
        }
        if raw.pressed.contains("escape") {
            self.cond = None;
        }
    }

    /// The pause menu's keys: resume, restart, leave, controls.
    fn pause_menu_input(&mut self, ctx: &mut AppContext, raw: &RawInput) -> Option<Next> {
        if raw.pressed.contains("escape") {
            self.menu_open = false;
        } else if raw.pressed.contains("r") && !self.campaign_battle {
            return Some(self.again());
        } else if (raw.pressed.contains("l") || raw.pressed.contains("q")) && self.campaign_battle {
            // Leaving a campaign battle early is a retreat.
            ctx.battle_report = Some(crate::app::strategy::BattleReport {
                result: "retreat".into(),
                text: self.closing_words("retreat"),
                actions: Vec::new(),
                kills: 0,
                pilot_health: self.world.get(self.player).and_then(|s| s.pilot_health),
                condition: self.condition(),
                squadron: self.squadron_report(),
                ..Default::default()
            });
            return Some(Next::Strategy);
        } else if raw.pressed.contains("l") || raw.pressed.contains("q") {
            return Some(Next::Launcher);
        } else if raw.pressed.contains("k") {
            self.controls = Some(crate::app::controls::ControlsMenu::new(ctx));
            return Some(Next::Stay);
        }
        None
    }

    /// The commands given while flying with nothing on top of the battle.
    fn battle_commands(&mut self, ctx: &mut AppContext, commands: &[Command]) {
        for cmd in commands {
            match cmd {
                Command::Menu if self.wing_menu.is_some() => self.wing_menu = None,
                Command::Menu => self.menu_open = true,
                Command::WingMenu => self.wing_menu = Some(0),
                Command::RepeatMessage => {
                    if let Some(m) = self.messages.last().map(str::to_string) {
                        self.messages.push(self.world.time, m);
                    }
                }
                Command::Pause => self.paused = !self.paused,
                Command::Help => self.help_open = true,
                Command::View(v) => self.view = *v,
                Command::MfdNext => self.mfd = self.mfd.cycle(true),
                Command::MfdPrev => self.mfd = self.mfd.cycle(false),
                Command::NextNav if !self.nav.is_empty() => {
                    self.nav_index = (self.nav_index + 1) % self.nav.len();
                    self.messages
                        .push(self.world.time, format!("NAV {}", self.nav[self.nav_index].name.to_uppercase()));
                }
                Command::RadioSilence => {
                    self.radio_silence = !self.radio_silence;
                    let text = if self.radio_silence { "RADIO SILENCE ON" } else { "RADIO SILENCE OFF" };
                    self.messages.push(self.world.time, text);
                }
                Command::MouseFlight => {
                    self.mouse_flight = !self.mouse_flight;
                    set_cursor_grab(self.mouse_flight);
                }
                other => self.give_order(ctx, *other),
            }
        }
    }

    /// A command the simulation carries out (targeting, wingman orders…), with the sound,
    /// the wingman's answer and the messages that go with it.
    fn give_order(&mut self, ctx: &mut AppContext, cmd: Command) {
        let lines = apply_command(&mut self.world, self.player, cmd);
        if !lines.is_empty() {
            ctx.sounds.play(&crate::audio::SoundKey::Named("target"), 0.5);
        }
        // A wingman answers on the radio (R-MSN-007).
        let line = match cmd {
            Command::WingStatus => Some("status"),
            Command::WingFireAtWill
            | Command::WingAttackMyTarget
            | Command::WingFormation
            | Command::WingEvasive
            | Command::WingCover
            | Command::WingRetreat => Some("acknowledge"),
            _ => None,
        };
        let pick = (self.world.time * 7.0) as usize;
        let line = line.filter(|_| !self.radio_silence);
        if let Some(clip) = line.and_then(|l| wingman_voice(&self.world, self.player, None, l, pick)) {
            radio(ctx, &mut self.comms, &self.world, clip, None);
        }
        for text in lines {
            self.messages.push(self.world.time, text);
        }
    }
}
