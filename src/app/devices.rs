//! # Reading the real input devices
//!
//! Converts macroquad's keyboard and mouse state, the platform gamepad and the joysticks, into the
//! device-independent [`RawInput`] the input module works with.

use crate::input::stick::{StickFrame, StickState};
use crate::input::{canonical, Bindings, RawInput};
use crate::platform::Gamepads;
use macroquad::prelude::*;

/// The canonical name of a key: macroquad's `KeyCode` variant name, lower-cased
/// (`KeyCode::Kp7` → `"kp7"`, `KeyCode::PageUp` → `"pageup"`). Deriving names from the
/// enum's `Debug` output means every key macroquad knows is bindable automatically.
pub fn key_name(k: KeyCode) -> String {
    canonical(&format!("{k:?}"))
}

/// Gathers this frame's input. Keeps last frame's pad state for press detection.
pub struct Devices {
    pads: Gamepads,
    previous_pad: Option<crate::input::gamepad::PadState>,
    trackpad: super::widgets::Trackpad,
    /// Each joystick as it was last frame.
    sticks: Vec<LastStick>,
    /// What was down when the window lost the keyboard and mouse.
    stale: Stale,
}

/// The keys (and the mouse button) that were down when the player went to another window. The
/// system does not tell us when they are let go there, so they count as up until they are
/// pressed again: otherwise the craft would go on turning by itself.
#[derive(Debug, Default)]
struct Stale {
    keys: std::collections::HashSet<String>,
    mouse: bool,
}

impl Stale {
    /// Takes out of this frame's keys what is not really down. `active`: ours is the window
    /// in use.
    fn hide(&mut self, active: bool, held: &mut Vec<String>, pressed: &mut Vec<String>) {
        if !active {
            self.keys.extend(held.drain(..));
            pressed.clear();
            return;
        }
        self.keys.retain(|k| held.contains(k) && !pressed.contains(k));
        held.retain(|k| !self.keys.contains(k));
    }

    /// The same for the mouse button; returns whether it is down.
    fn hide_mouse(&mut self, active: bool, down: bool, pressed: bool) -> bool {
        self.mouse = down && !pressed && (self.mouse || !active);
        down && active && !self.mouse
    }
}

/// What is remembered of a joystick from frame to frame.
#[derive(Debug, Clone, Copy)]
struct LastStick {
    state: StickState,
    /// Where its axes stood when it was last laid aside: it is in use once it has moved.
    rest: [Option<f32>; 8],
    in_use: bool,
}

impl LastStick {
    fn new(state: StickState) -> LastStick {
        LastStick { state, rest: state.axes, in_use: false }
    }

    /// Takes in the next frame. `pad`: the player has just pressed a gamepad button instead.
    fn step(&mut self, now: StickState, pad: bool) -> StickFrame {
        // (An axis whose place was not known yet, as behind another window, is at rest now.)
        for (r, a) in self.rest.iter_mut().zip(now.axes) {
            *r = r.or(a);
        }
        let moved = |(r, a): (&Option<f32>, Option<f32>)| r.zip(a).is_some_and(|(r, a)| (r - a).abs() > 0.2);
        if now.buttons != 0 || now.hat.is_some() {
            self.in_use = true;
        } else if pad {
            (self.in_use, self.rest) = (false, now.axes);
        } else if self.rest.iter().zip(now.axes).any(moved) {
            self.in_use = true;
        }
        let before = std::mem::replace(&mut self.state, now);
        StickFrame { now, before, in_use: self.in_use }
    }
}

impl Devices {
    /// Finds the connected input devices.
    pub fn new() -> Devices {
        Devices {
            pads: Gamepads::new(),
            previous_pad: None,
            trackpad: Default::default(),
            sticks: Vec::new(),
            stale: Default::default(),
        }
    }

    /// The mouse and keys of the menu screens, and the trackpad. Once a frame.
    pub fn read_pointer(&mut self) -> super::widgets::Input {
        let mut input = super::widgets::Input::read();
        self.trackpad.apply(&mut input, crate::platform::touch());
        input
    }

    /// The devices plugged in, for the Controls screen.
    pub fn connected(&self) -> crate::input::editor::Connected {
        crate::input::editor::Connected {
            pad: self.previous_pad.is_some(),
            sticks: self.pads.sticks().into_iter().cloned().collect(),
        }
    }

    /// This frame's joysticks. A model met for the first time gets its profile.
    fn read_sticks(&mut self, bindings: &mut Bindings, pad: bool) -> Vec<StickFrame> {
        let mut now = Vec::new();
        self.pads.poll_sticks(&mut now);
        for info in self.pads.sticks() {
            if bindings.profile(info.model).is_none() {
                bindings.sticks.push(super::load_profile(info));
            }
        }
        // A stick plugged in or taken out: the others may have moved up a place.
        let same =
            self.sticks.len() == now.len() && self.sticks.iter().zip(&now).all(|(l, n)| l.state.model == n.model);
        if !same {
            self.sticks = now.iter().map(|s| LastStick::new(*s)).collect();
        }
        self.sticks.iter_mut().zip(now).map(|(l, n)| l.step(n, pad)).collect()
    }

    /// This frame's keys, mouse, gamepad and joysticks, as plain data. (`bindings` gains the
    /// profile of a joystick that is new.)
    pub fn read(&mut self, bindings: &mut Bindings) -> RawInput {
        let mut held: Vec<String> = get_keys_down().into_iter().map(key_name).collect();
        let mut pressed: Vec<String> = get_keys_pressed().into_iter().map(key_name).collect();
        let active = crate::platform::active();
        self.stale.hide(active, &mut held, &mut pressed);
        let left = (is_mouse_button_down(MouseButton::Left), is_mouse_button_pressed(MouseButton::Left));
        let mouse_left = self.stale.hide_mouse(active, left.0, left.1);
        let shift = held.iter().any(|k| k == "leftshift" || k == "rightshift");
        let (mx, my) = mouse_position();
        let pad = self.pads.poll();
        let before = self.previous_pad.unwrap_or_default();
        let pad_used = pad.is_some_and(|p| p.buttons & !before.buttons != 0);
        let sticks = self.read_sticks(bindings, pad_used);
        let mut raw = RawInput {
            held: held.into_iter().collect(),
            pressed: pressed.into_iter().collect(),
            shift,
            mouse_offset: (mx - screen_width() * 0.5, my - screen_height() * 0.5),
            mouse_left,
            mouse_right_pressed: is_mouse_button_pressed(MouseButton::Right),
            pad,
            pad_previous: self.previous_pad,
            sticks,
            // The console's actions are merged in by the flight screen.
            ..Default::default()
        };
        bindings.sticks_in_menus(&mut raw);
        self.previous_pad = pad;
        // Debug aid (documented on the docs site): OI_DEBUG_KEYS=1 prints the name of
        // every key pressed, which is the name to use in bindings.yaml.
        if !raw.pressed.is_empty() && std::env::var_os("OI_DEBUG_KEYS").is_some() {
            eprintln!("keys pressed: {:?}", raw.pressed);
        }
        raw
    }
}

impl Default for Devices {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_joystick_is_in_use_once_it_is_touched_and_until_the_pad_is() {
        let model = crate::input::stick::Model { vendor: 1, product: 2 };
        let mut s = StickState::at_rest(model);
        let mut last = LastStick::new(s);
        s.axes[6] = Some(1.0);
        assert!(!last.step(s, false).in_use, "a lever that was not known has not moved");
        s.axes[6] = Some(0.9);
        assert!(!last.step(s, false).in_use, "it trembles");
        s.axes[6] = Some(0.5);
        assert!(last.step(s, false).in_use, "moved");
        assert!(last.step(s, false).in_use, "and it stays in use at rest");
        assert!(!last.step(s, true).in_use, "the player took the gamepad");
        assert!(!last.step(s, false).in_use);
        s.buttons = 1;
        assert!(last.step(s, false).in_use);
        let f = last.step(s, false);
        assert_eq!((f.now.buttons, f.before.buttons), (1, 1));
    }

    #[test]
    fn keys_held_while_the_player_looks_elsewhere_are_up_until_pressed_again() {
        let mut s = Stale::default();
        // One frame: which keys the system says are down, and which were just pressed.
        let mut frame = |active: bool, held: &[&str], pressed: &[&str]| {
            let list = |k: &[&str]| k.iter().map(|k| k.to_string()).collect::<Vec<_>>();
            let (mut h, mut p) = (list(held), list(pressed));
            s.hide(active, &mut h, &mut p);
            h.join(" ")
        };
        assert_eq!(frame(true, &["a"], &["a"]), "a");
        assert_eq!(frame(false, &["a"], &[]), "");
        assert_eq!(frame(true, &["a", "b"], &["b"]), "b", "back again; nobody said that a went up");
        assert_eq!(frame(true, &["a"], &["a"]), "a", "pressed again");
        assert!(s.hide_mouse(true, true, true) && !s.hide_mouse(false, true, false));
        assert!(!s.hide_mouse(true, true, false) && s.hide_mouse(true, true, true));
    }

    #[test]
    fn key_names_match_the_bindings_vocabulary() {
        assert_eq!(key_name(KeyCode::Kp7), "kp7");
        assert_eq!(key_name(KeyCode::PageUp), "pageup");
        assert_eq!(key_name(KeyCode::F1), "f1");
        assert_eq!(key_name(KeyCode::Backslash), "backslash");
        // Every default binding names a key in the vocabulary below.
        for i in crate::input::ACTIONS {
            // (An action only the pad has by default lists no key.)
            for k in i.keys.split(',').filter(|k| !k.trim().is_empty()) {
                let chord = crate::input::KeyChord::parse(k).unwrap();
                assert!(KNOWN.contains(&chord.key.as_str()), "{}: unknown key {}", i.name, chord.key);
            }
        }
    }

    /// Key names used by the default bindings, checked against `key_name` above.
    const KNOWN: &[&str] = &[
        "d",
        "i",
        "j",
        "k",
        "u",
        "kp0",
        "slash",
        "kpenter",
        "o",
        "up",
        "down",
        "left",
        "right",
        "kp7",
        "kp9",
        "q",
        "e",
        "kp4",
        "kp6",
        "kp8",
        "kp2",
        "kp5",
        "equal",
        "kpadd",
        "minus",
        "kpsubtract",
        "backspace",
        "backslash",
        "z",
        "m",
        "tab",
        "enter",
        "leftcontrol",
        "space",
        "x",
        "v",
        "w",
        "t",
        "y",
        "r",
        "g",
        "period",
        "comma",
        "f1",
        "f2",
        "f3",
        "f4",
        "f5",
        "f6",
        "f7",
        "f8",
        "insert",
        "delete",
        "pageup",
        "pagedown",
        "home",
        "end",
        "f",
        "a",
        "i",
        "n",
        "p",
        "escape",
        "c",
        "b",
        "f9",
        "f10",
        "semicolon",
        "apostrophe",
        "s",
        "h",
        "j",
        "k",
        "leftbracket",
        "key1",
        "key2",
        "key3",
        "key4",
        "key5",
        "rightbracket",
        "l",
    ];

    #[test]
    fn known_names_are_real_keycodes() {
        let codes = [
            KeyCode::Up,
            KeyCode::Kp9,
            KeyCode::KpAdd,
            KeyCode::KpSubtract,
            KeyCode::Equal,
            KeyCode::Minus,
            KeyCode::LeftControl,
            KeyCode::Period,
            KeyCode::Comma,
            KeyCode::Insert,
            KeyCode::Delete,
            KeyCode::Home,
            KeyCode::End,
            KeyCode::Escape,
            KeyCode::Kp5,
            KeyCode::Enter,
            KeyCode::Tab,
            KeyCode::Space,
            KeyCode::Semicolon,
            KeyCode::Apostrophe,
            KeyCode::LeftBracket,
            KeyCode::Key1,
            KeyCode::Key5,
            KeyCode::RightBracket,
            KeyCode::F10,
        ];
        for c in codes {
            assert!(KNOWN.contains(&key_name(c).as_str()), "{}", key_name(c));
        }
    }
}
