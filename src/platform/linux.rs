//! # Linux: gamepads through the kernel joystick API
//!
//! Linux exposes each controller as `/dev/input/js0`, `js1`, … Reading the file yields
//! 8-byte events: `u32 time, i16 value, u8 type, u8 number`. Type 1 is a button, type 2
//! an axis; bit `0x80` marks the initial-state events sent when the device is opened.
//! We open the device *non-blocking* so a read with no new events returns immediately
//! instead of freezing the game.
//!
//! Button and axis numbers follow the common `xpad` / SDL layout used by Xbox-style
//! controllers (the most widespread on Linux); other pads may map differently and can
//! be remapped in `bindings.yaml`.
//!
//! Joysticks come through the same files. What a device is, and which axis has which number,
//! is told by small text files under `/sys/class/input/js0/device/`: its name, its USB
//! numbers, and bit masks of the buttons and axes it has. The kernel numbers the axes in the
//! order of those bits. A joystick has the button "trigger" (0x120), a gamepad the button
//! "south", an Xbox pad's A (0x130).
//!
//! Only `std` is used: no udev, no extra crates.

use crate::input::gamepad::{Button, PadState};
use crate::input::stick::{Axis, Model, StickInfo, StickState};
use std::fs::File;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;

/// `O_NONBLOCK` on Linux (the same value on x86-64 and ARM).
const O_NONBLOCK: i32 = 0o4000;

/// The most devices looked for: `js0` to `js7`.
const DEVICES: usize = 8;

/// One open device and what its events add up to.
struct Device {
    number: usize,
    file: File,
    kind: Kind,
}

enum Kind {
    Pad(PadState),
    Stick {
        info: StickInfo,
        state: StickState,
        /// What each of the kernel's axis numbers is.
        map: Vec<AxisPlace>,
        /// The hat's two axes.
        hat: [i16; 2],
    },
}

/// Where an axis's value goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AxisPlace {
    Axis(Axis),
    /// The first hat's sideways (0) or lengthways (1) axis.
    Hat(usize),
    Unused,
}

/// Keeps the open devices and the state accumulated from their events.
#[derive(Default)]
pub struct JoystickReader {
    devices: Vec<Device>,
    /// Frames until we look for new devices again.
    retry: u32,
}

impl JoystickReader {
    /// Applies all pending events and returns the first gamepad's state.
    pub fn poll(&mut self) -> Option<PadState> {
        if self.retry == 0 {
            self.retry = 120; // look again in about two seconds
            for number in 0..DEVICES {
                if !self.devices.iter().any(|d| d.number == number) {
                    self.devices.extend(open(number));
                }
            }
            self.devices.sort_by_key(|d| d.number);
        }
        self.retry -= 1;
        // Unplugged or unreadable: forget the device; it is looked for again.
        self.devices.retain_mut(|d| d.read().is_ok());
        self.devices.iter().find_map(|d| match &d.kind {
            Kind::Pad(state) => Some(*state),
            Kind::Stick { .. } => None,
        })
    }

    /// The joysticks' states after [`JoystickReader::poll`].
    pub fn sticks(&self, out: &mut Vec<StickState>) {
        out.extend(self.devices.iter().filter_map(|d| match &d.kind {
            Kind::Stick { state, .. } => Some(*state),
            Kind::Pad(_) => None,
        }));
    }

    /// The connected joysticks, in the same order.
    pub fn connected(&self) -> impl Iterator<Item = &StickInfo> {
        self.devices.iter().filter_map(|d| match &d.kind {
            Kind::Stick { info, .. } => Some(info),
            Kind::Pad(_) => None,
        })
    }
}

/// Opens `/dev/input/js<number>` and finds out what it is.
fn open(number: usize) -> Option<Device> {
    let path = format!("/dev/input/js{number}");
    let file = std::fs::OpenOptions::new().read(true).custom_flags(O_NONBLOCK).open(path).ok()?;
    let about = |name: &str| {
        let path = format!("/sys/class/input/js{number}/device/{name}");
        std::fs::read_to_string(path).unwrap_or_default().trim().to_string()
    };
    let (keys, axes) = (bits(&about("capabilities/key")), bits(&about("capabilities/abs")));
    let kind = if is_joystick(&keys) {
        let hex = |s: String| u16::from_str_radix(&s, 16).unwrap_or(0);
        let model = Model { vendor: hex(about("id/vendor")), product: hex(about("id/product")) };
        let map = axis_map(&axes);
        let mut state = StickState::at_rest(model);
        let has: Vec<Axis> = Axis::ALL.into_iter().filter(|a| map.contains(&AxisPlace::Axis(*a))).collect();
        has.iter().for_each(|a| state.axes[*a as usize] = Some(0.0));
        Kind::Stick { info: StickInfo { model, name: about("name"), axes: has }, state, map, hat: [0, 0] }
    } else {
        Kind::Pad(PadState::default())
    };
    Some(Device { number, file, kind })
}

/// The set bits of one of the kernel's masks: hexadecimal words of the machine's size, the
/// highest first.
pub fn bits(text: &str) -> Vec<usize> {
    let words = text.split_whitespace().rev().map(|w| u64::from_str_radix(w, 16).unwrap_or(0));
    let size = usize::BITS as usize;
    words.enumerate().flat_map(|(k, w)| (0..size).filter(move |b| w >> b & 1 == 1).map(move |b| k * size + b)).collect()
}

/// Whether a device with these buttons is a joystick (see the module's notes).
pub fn is_joystick(keys: &[usize]) -> bool {
    keys.contains(&0x120) && !keys.contains(&0x130)
}

/// What each axis number stands for on a device with these axes. The kernel's first eight
/// axes are the USB standard's, in the same order.
pub fn axis_map(axes: &[usize]) -> Vec<AxisPlace> {
    let place = |a: &usize| match a {
        0..=7 => AxisPlace::Axis(Axis::ALL[*a]),
        0x10 | 0x11 => AxisPlace::Hat(a - 0x10),
        _ => AxisPlace::Unused,
    };
    axes.iter().map(place).collect()
}

impl Device {
    /// Applies all pending events; an error means that the device is gone.
    fn read(&mut self) -> std::io::Result<()> {
        let mut buf = [0u8; 8 * 64];
        loop {
            match self.file.read(&mut buf) {
                Ok(0) => return Ok(()),
                Ok(n) => {
                    for e in buf[..n].chunks_exact(8) {
                        let (value, kind, number) = (i16::from_le_bytes([e[4], e[5]]), e[6] & 0x7f, e[7]);
                        match &mut self.kind {
                            Kind::Pad(state) => apply_event(state, value, kind, number),
                            Kind::Stick { state, map, hat, .. } => stick_event(state, map, hat, value, kind, number),
                        }
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(()),
                Err(e) => return Err(e),
            }
        }
    }
}

/// Applies one event to a joystick's state.
pub fn stick_event(s: &mut StickState, map: &[AxisPlace], hat: &mut [i16; 2], value: i16, kind: u8, number: u8) {
    match (kind, map.get(number as usize)) {
        (1, _) if number < 64 => {
            let bit = 1 << number;
            s.buttons = if value != 0 { s.buttons | bit } else { s.buttons & !bit };
        }
        (2, Some(AxisPlace::Axis(a))) => s.axes[*a as usize] = Some((value as f32 / 32767.0).clamp(-1.0, 1.0)),
        (2, Some(AxisPlace::Hat(k))) => {
            hat[*k] = value.signum();
            s.hat = match (hat[0], hat[1]) {
                (0, -1) => Some(0),
                (1, -1) => Some(1),
                (1, 0) => Some(2),
                (1, 1) => Some(3),
                (0, 1) => Some(4),
                (-1, 1) => Some(5),
                (-1, 0) => Some(6),
                (-1, -1) => Some(7),
                _ => None,
            };
        }
        _ => {}
    }
}

/// Applies one joystick event to `state` (xpad layout).
pub fn apply_event(state: &mut PadState, value: i16, kind: u8, number: u8) {
    match kind {
        1 => {
            let b = match number {
                0 => Button::A,
                1 => Button::B,
                2 => Button::X,
                3 => Button::Y,
                4 => Button::LeftShoulder,
                5 => Button::RightShoulder,
                6 => Button::Back,
                7 => Button::Start,
                9 => Button::LeftThumb,
                10 => Button::RightThumb,
                _ => return,
            };
            state.set(b, value != 0);
        }
        2 => match number {
            0 => state.lx = value,
            // The kernel reports Y positive when pushed *down*; XInput is positive up.
            1 => state.ly = value.saturating_neg(),
            2 => state.lt = trigger(value),
            3 => state.rx = value,
            4 => state.ry = value.saturating_neg(),
            5 => state.rt = trigger(value),
            6 => {
                state.set(Button::DpadLeft, value < 0);
                state.set(Button::DpadRight, value > 0);
            }
            7 => {
                state.set(Button::DpadUp, value < 0);
                state.set(Button::DpadDown, value > 0);
            }
            _ => {}
        },
        _ => {}
    }
}

/// Kernel triggers run −32767 (released) … 32767 (pressed).
fn trigger(value: i16) -> u8 {
    ((value as i32 + 32767) * 255 / 65534) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_map_to_xinput_layout() {
        let mut s = PadState::default();
        apply_event(&mut s, 1, 1, 0);
        assert!(s.button(Button::A));
        apply_event(&mut s, 0, 1, 0);
        assert!(!s.button(Button::A));
        apply_event(&mut s, 32767, 2, 1);
        assert_eq!(s.ly, -32767, "down on the stick is negative Y");
        apply_event(&mut s, 32767, 2, 5);
        assert_eq!(s.rt, 255);
        apply_event(&mut s, -32767, 2, 7);
        assert!(s.button(Button::DpadUp) && !s.button(Button::DpadDown));
        apply_event(&mut s, 1, 1, 42);
        apply_event(&mut s, 1, 9, 0);
    }

    #[test]
    fn a_joystick_is_told_by_its_masks_and_its_axes_find_their_places() {
        // The masks of a stick with 12 buttons, X, Y, Rz, a throttle and a hat, on a 64-bit
        // machine: buttons 0x120 to 0x12b are bits 32 to 43 of the fifth word.
        let keys = bits("fff00000000 0 0 0 0");
        assert_eq!((keys.len(), keys[0]), (12, 0x120));
        assert!(is_joystick(&keys));
        assert!(!is_joystick(&bits("7cdb000000000000 0 0 0 0")), "an Xbox pad");
        let map = axis_map(&bits("30063"));
        let (a, h) = (AxisPlace::Axis, AxisPlace::Hat);
        assert_eq!(map, [a(Axis::X), a(Axis::Y), a(Axis::Rz), a(Axis::Slider), h(0), h(1)]);
        let mut s = StickState::at_rest(Model { vendor: 1, product: 2 });
        let mut hat = [0, 0];
        stick_event(&mut s, &map, &mut hat, 1, 1, 11);
        stick_event(&mut s, &map, &mut hat, -32767, 2, 3);
        stick_event(&mut s, &map, &mut hat, 32767, 2, 4);
        assert_eq!((s.buttons, s.axes[Axis::Slider as usize], s.hat), (1 << 11, Some(-1.0), Some(2)));
        stick_event(&mut s, &map, &mut hat, 0, 2, 4);
        stick_event(&mut s, &map, &mut hat, 0, 1, 11);
        stick_event(&mut s, &map, &mut hat, 5, 2, 200); // no such axis
        assert_eq!((s.buttons, s.hat), (0, None));
    }
}
