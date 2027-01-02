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

use super::radio_menu::{Choice, Page, RadioMenu};
use super::{apply_command, apply_order, order_answer, radio, FlightSession, LayoutEditor};
use crate::app::{AppContext, Next};
use crate::input::{Command, RawInput, View};
use crate::sim::Controls;
use macroquad::prelude::*;

/// Whether the player answers "go on" once the battle is over for them: Enter, or a gamepad's A
/// pressed this frame. Not the joystick control that stands for A in the menus: that is the
/// trigger, and whoever is shot down is pulling it.
fn goes_on(raw: &RawInput) -> bool {
    let a = |p: &crate::input::gamepad::PadState| p.button(crate::input::gamepad::Button::A);
    raw.pressed.contains("enter") || (raw.pad.as_ref().is_some_and(a) && !raw.pad_previous.as_ref().is_some_and(a))
}

impl FlightSession {
    /// Reads this frame's devices, with the pad standing in for keys on the screens that
    /// read only keys, and the tablet console's input merged in.
    pub(super) fn read_input(&mut self, ctx: &mut AppContext) -> RawInput {
        let mut raw = ctx.devices.read(&mut ctx.bindings);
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
        // A throttle lever moved during a pause sets the throttle when the battle goes on.
        let waiting = self.paused || self.menu_open || self.help_open || self.cond.is_some() || self.editor.is_some();
        if let Some((at, in_use)) = ctx.bindings.lever(&raw).filter(|_| !waiting) {
            raw.remote_throttle = self.lever.step(Some(at), in_use).or(raw.remote_throttle);
        }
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

    /// The radio menu, while open, takes its keys out of `controls` and `commands` and
    /// carries out what is chosen.
    pub(super) fn radio_menu_input(
        &mut self,
        ctx: &mut AppContext,
        raw: &RawInput,
        controls: &mut Controls,
        commands: &mut Vec<Command>,
    ) {
        use crate::input::gamepad::Button as B;
        let Some(mut menu) = self.radio_menu else { return };
        let rows = menu.rows(&self.world, self.player, self.radio_silence);
        let pressed = |k: String| raw.pressed.contains(k.as_str());
        let mut choice = rows.iter().find(|r| pressed(format!("key{}", r.digit)) || pressed(format!("kp{}", r.digit)));
        // The pad: up and down move, A chooses, left and right change between the lists.
        let n = rows.len().max(1);
        menu.row = menu.row.min(n - 1); // a wingman may have been lost since
        if raw.pad_pressed(B::DpadDown) {
            menu.row = (menu.row + 1) % n;
        }
        if raw.pad_pressed(B::DpadUp) {
            menu.row = (menu.row + n - 1) % n;
        }
        if raw.pad_pressed(B::A) {
            choice = rows.get(menu.row);
        }
        if raw.pad_pressed(B::DpadLeft) || raw.pad_pressed(B::DpadRight) {
            menu = RadioMenu::open(if menu.page == Page::Taunts { Page::Recipient } else { Page::Taunts });
        }
        // B goes back from the orders to the wingmen; the menu's own key closes it.
        let back = raw.pad_pressed(B::B);
        let own = if menu.page == Page::Taunts { Command::TauntMenu } else { Command::WingMenu };
        let close = commands.contains(&own) || (back && !matches!(menu.page, Page::Orders(_)));
        // While the menu is open the d-pad and A belong to it, not to the throttle, the MFD
        // or the afterburner.
        controls.throttle_delta = 0.0;
        controls.afterburner = false;
        // A joystick's hat and buttons too, which move through the menu and choose.
        if raw.sticks.iter().any(|s| s.now.buttons != 0 || s.now.hat.is_some()) {
            (controls.fire_beams, controls.fire_missile) = (false, false);
            let targets = [Command::TargetInSights, Command::NearestEnemy, Command::NextTarget, Command::PrevTarget];
            commands.retain(|c| !targets.contains(c));
        }
        if raw.menu_pad.contains(&B::A) {
            // The trigger that chose must not fire while it is still down.
            self.start_guard = Default::default();
        }
        commands.retain(|c| !matches!(c, Command::MfdNext | Command::MfdPrev) && *c != own);
        self.radio_menu = match choice.map(|r| r.choice) {
            Some(Choice::To(who)) => Some(RadioMenu::open(Page::Orders(who))),
            Some(Choice::Send(cmd, who)) => {
                match cmd {
                    // Not for one wingman: these go the way of their keys.
                    Command::Taunt(_) | Command::RadioSilence => commands.push(cmd),
                    _ => self.give_order(ctx, cmd, who),
                }
                None
            }
            None if close => None,
            None if back => Some(RadioMenu::open(Page::Recipient)),
            None => Some(menu),
        };
    }

    /// What the mission says about `result` (its `debrief:`); empty when it says nothing.
    fn closing_words(&self, result: &str) -> String {
        self.mission.as_ref().map(|m| m.closing_words(&self.world, result)).unwrap_or_default()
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
                gunnery: self.world.ships.get(self.lead.index as usize).map_or([0; 4], |s| s.gunnery),
                met: super::squadron::met(&self.world),
                foes: super::squadron::foes(&self.world, self.player),
                parts: super::squadron::parts_lost(&self.world, self.lead),
                wear: super::squadron::wear(&self.world, self.lead),
                condition: self.condition(),
                squadron: self.squadron_report(),
                grapplers: self.grapplers_report(),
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
        // Between the result and the debrief, Enter skips the wait - once no enemy is left who
        // would see the player off. Until then the way out is a jump point.
        if self.mission.as_ref().is_some_and(|m| m.debrief.is_some()) && !self.debrief_shown() {
            if raw.pressed.contains("enter") && self.enemies_holding() == 0 {
                self.skip_wait = true;
                return Some(Next::Stay); // this press only opens the debrief
            }
        } else if self.debrief_shown() && self.campaign_battle {
            // A campaign battle: any key returns to the campaign with the result.
            // (at once when it has a debriefing screen of its own).
            let screen = ctx.content.rules.debriefing_screen.is_some() && ctx.content.rules.strategy_screen.is_some();
            if screen || goes_on(raw) || raw.pressed.contains("escape") {
                self.report_campaign_result(ctx);
                return Some(Next::Strategy);
            }
        } else if self.debrief_shown() {
            if goes_on(raw) {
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
            // Those left helpless with nobody to fight for them are fetched after the battle.
            let left = self.mission.as_ref().map(|m| m.prizes(&self.world)).unwrap_or_default();
            // (What the wingmen and the grapplers took out is ours as well.)
            let ours = self.mission.as_ref().map(|m| m.taken.clone()).unwrap_or_default();
            let ours = ours.into_iter().filter(|m| !self.captured_ids.contains(m)).collect::<Vec<_>>();
            let taken = self.captured_ids.iter().chain(&ours).chain(&left);
            let captures: Vec<_> = taken.map(|m| super::squadron::captured(&self.world, *m)).collect();
            actions.extend(captures.iter().map(|c| format!("captured({})", c.class)));
            // And each enemy destroyed, by class (salvage and research triggers).
            actions.extend(d.destroyed.iter().map(|id| format!("destroyed({id})")));
            actions.extend(d.lost.iter().map(|id| format!("lost({id})")));
            actions.extend(d.saved.iter().map(|id| format!("saved({id})")));
            // The pilot's health, read from the slot (a lost craft's too).
            let pilot_health = self.world.ships.get(self.lead.index as usize).and_then(|s| s.pilot_health);
            ctx.battle_report = Some(crate::app::strategy::BattleReport {
                result: d.result.clone(),
                player_lost: d.player_lost || self.lead != self.player,
                text: d.text.clone(),
                losses: d.losses,
                seconds: d.seconds,
                optional: d.optional.clone(),
                actions,
                kills: d.kills,
                cargo: d.cargo,
                ward: d.ward,
                pilot_health,
                credit: super::squadron::credit(&self.world, self.lead),
                mines: super::squadron::mines(&self.world, self.lead),
                missiles: super::squadron::missiles_left(&self.world, self.lead),
                gunnery: self.world.ships.get(self.lead.index as usize).map_or([0; 4], |s| s.gunnery),
                met: super::squadron::met(&self.world),
                foes: super::squadron::foes(&self.world, self.player),
                parts: super::squadron::parts_lost(&self.world, self.lead),
                wear: super::squadron::wear(&self.world, self.lead),
                condition: self.condition().filter(|_| !d.player_lost),
                squadron: self.squadron_report(),
                grapplers: self.grapplers_report(),
                ships: d.ships.clone(),
                claim: d.claim.clone(),
                // (After the race for a ship adrift, `claim` says how she is.)
                adrift: match d.claim {
                    Some(_) => Vec::new(),
                    None => super::squadron::adrift(&self.world, self.player),
                },
                prisoners: d.prisoners,
                captures,
                enemies: self.mission.as_ref().map(|m| m.enemies_alive(&self.world)),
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
            // (A mission has its debrief for that, which knows whether it belongs to a campaign.)
            if !alive && self.mission.is_none() && goes_on(raw) {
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
            // Once the result is in, leaving changes nothing about it; but with enemies about and
            // no jump point here the craft stays behind.
            let gives_up = self.leaving_costs_the_craft();
            if let Some(m) = &mut self.mission {
                m.leave(&mut self.world, gives_up);
            }
            if self.mission.as_ref().is_some_and(|m| m.debrief.is_some()) {
                self.report_campaign_result(ctx);
                return Some(Next::Strategy);
            }
            // Leaving a campaign battle early is a retreat; away from a jump point the pilot
            // bails out and the craft stays behind.
            ctx.battle_report = Some(crate::app::strategy::BattleReport {
                result: "retreat".into(),
                text: self.closing_words("retreat"),
                actions: Vec::new(),
                kills: 0,
                pilot_health: self.world.ships.get(self.lead.index as usize).and_then(|s| s.pilot_health),
                gunnery: self.world.ships.get(self.lead.index as usize).map_or([0; 4], |s| s.gunnery),
                met: super::squadron::met(&self.world),
                foes: super::squadron::foes(&self.world, self.player),
                parts: super::squadron::parts_lost(&self.world, self.lead),
                wear: super::squadron::wear(&self.world, self.lead),
                credit: super::squadron::credit(&self.world, self.lead),
                mines: super::squadron::mines(&self.world, self.lead),
                missiles: super::squadron::missiles_left(&self.world, self.lead),
                condition: self.condition().filter(|_| !self.leaving_costs_the_craft()),
                player_lost: self.leaving_costs_the_craft() || self.lead != self.player || self.between_craft(),
                squadron: self.squadron_report(),
                enemies: self.mission.as_ref().map(|m| m.enemies_alive(&self.world)),
                claim: self.mission.as_ref().and_then(|m| m.claim_report(&self.world)),
                ..Default::default()
            });
            return Some(Next::Strategy);
        } else if raw.pressed.contains("l") || raw.pressed.contains("q") {
            return Some(Next::Launcher);
        } else if raw.pressed.contains("o") && self.test.is_some() {
            self.test = self.test.map(|shown| !shown);
            self.menu_open = false;
        } else if raw.pressed.contains("k") {
            self.controls = Some(crate::app::controls::ControlsMenu::new(ctx));
            return Some(Next::Stay);
        }
        None
    }

    /// The commands given while flying with nothing on top of the battle.
    fn battle_commands(&mut self, ctx: &mut AppContext, commands: &[Command]) {
        let bound = ctx.bindings.keys.get(&crate::input::Action::Hyperspace).and_then(|k| k.first());
        self.jump_key = bound.map(|k| k.text().to_uppercase());
        for cmd in commands {
            match cmd {
                Command::Menu if self.radio_menu.is_some() => self.radio_menu = None,
                Command::Menu => self.menu_open = true,
                Command::WingMenu => self.radio_menu = Some(RadioMenu::open(Page::Recipient)),
                Command::TauntMenu => self.radio_menu = Some(RadioMenu::open(Page::Taunts)),
                // Radio silence binds the player too, as in the original.
                Command::Taunt(_) if self.radio_silence => self.messages.push(self.world.time, "RADIO SILENCE"),
                Command::Taunt(k) => {
                    crate::sim::radio::taunt(&mut self.world, self.player, usize::from(*k));
                }
                Command::RepeatMessage => {
                    self.received.repeat(&self.world.rules.flight.messages, self.world.time);
                }
                Command::MessageLog => self.toggle_message_box(),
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
                    // The first words after a silence are a wingman's.
                    if !self.radio_silence {
                        self.speak_answer(ctx, Command::WingFireAtWill, None);
                    }
                }
                Command::MouseFlight => {
                    self.mouse_flight = !self.mouse_flight;
                    set_cursor_grab(self.mouse_flight);
                }
                other => self.give_order(ctx, *other, None),
            }
        }
    }

    /// A command the simulation carries out (targeting, wingman orders…), with the sound,
    /// the wingman's answer and the messages that go with it. `who`: the wingman meant.
    fn give_order(&mut self, ctx: &mut AppContext, cmd: Command, who: Option<crate::sim::ShipId>) {
        let lines = match apply_order(&mut self.world, self.player, cmd, who) {
            Some(lines) => lines,
            None => apply_command(&mut self.world, self.player, cmd),
        };
        if !lines.is_empty() {
            ctx.sounds.play(&crate::audio::SoundKey::Named("target"), 0.5);
        }
        self.speak_answer(ctx, cmd, who);
        for text in lines {
            self.messages.push(self.world.time, text);
        }
    }

    /// A wingman answers order `cmd` on the radio (R-MSN-007), unless there is silence.
    fn speak_answer(&mut self, ctx: &mut AppContext, cmd: Command, who: Option<crate::sim::ShipId>) {
        let pick = (self.world.time * 7.0) as usize;
        if let Some(clip) = order_answer(&self.world, self.player, cmd, who, pick).filter(|_| !self.radio_silence) {
            radio(ctx, &mut self.received, &self.world, clip, None);
        }
    }

    /// The message list's key: opens it, turns to the older ones, closes it.
    pub fn toggle_message_box(&mut self) {
        let look = &self.world.rules.flight.messages.log;
        self.message_box.toggle(get_time(), look.time, self.received.pages(look.rows));
    }

    /// `--radio` (testbed): opens the radio menu, or calls out a taunt, as the keys do.
    pub fn testbed_radio(&mut self, what: &str) {
        let wing = crate::sim::ai::wingmen(&self.world, self.player);
        self.radio_menu = match what {
            "recipient" => Some(RadioMenu::open(Page::Recipient)),
            "orders" => Some(RadioMenu::open(Page::Orders(wing.first().copied()))),
            "taunts" => Some(RadioMenu::open(Page::Taunts)),
            _ => {
                // Said again until the dice give an answer, so that it can be looked at.
                for _ in 0..50 {
                    self.world.timed_lines.clear();
                    crate::sim::radio::taunt(&mut self.world, self.player, 0);
                    if self.world.timed_lines.len() > 1 {
                        break;
                    }
                }
                None
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::gamepad::{Button, PadState};

    #[test]
    fn the_trigger_does_not_start_a_battle_again() {
        let mut raw = RawInput::default();
        assert!(!goes_on(&raw));
        raw.menu_pad.insert(Button::A); // a joystick's trigger
        assert!(!goes_on(&raw));
        // A gamepad's A counts when it goes down, not while it is held from the fight.
        let held = Some(PadState { buttons: Button::A.bit().unwrap(), ..Default::default() });
        raw.pad = held;
        assert!(goes_on(&raw));
        raw.pad_previous = held;
        assert!(!goes_on(&raw));
        raw.pressed.insert("enter".into());
        assert!(goes_on(&raw));
    }
}
