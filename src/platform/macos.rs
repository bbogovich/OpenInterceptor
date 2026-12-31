//! # macOS: the Rust side of the Objective-C gamepad shim
//!
//! Nearly all of the platform layer's `unsafe` code is here. Calling a C function is `unsafe` in Rust
//! because the compiler cannot check what the foreign code does with the pointers it
//! receives. We keep that promise small and documented: four functions, three plain structs.
//!
//! `#[repr(C)]` makes Rust lay the struct out exactly as C would, field by field, so
//! both sides agree on where each field lives in memory.

use crate::input::gamepad::PadState;
use crate::input::stick::{Axis, Model, StickInfo, StickState};

/// Must match `OiPad` in `macos/shim/oi_platform.m`.
#[repr(C)]
#[derive(Default)]
struct OiPad {
    buttons: u16,
    lt: u8,
    rt: u8,
    lx: i16,
    ly: i16,
    rx: i16,
    ry: i16,
}

/// Must match `OiTouch` in `macos/shim/oi_platform.m`.
#[repr(C)]
#[derive(Default)]
struct OiTouch {
    x: f32,
    y: f32,
    pinch: f32,
}

/// Must match `OiStick` in `macos/shim/oi_platform.m`.
#[repr(C)]
struct OiStick {
    buttons: u64,
    axes: [f32; 8],
    has: u32,
    hat: i32,
    serial: u32,
    vendor: u16,
    product: u16,
    name: [u8; 64],
}

extern "C" {
    /// Fills `out` and returns 1 when there is a joystick `index`; otherwise 0.
    fn oi_stick_state(index: u32, out: *mut OiStick) -> i32;
    /// Fills `out` and returns 1 when a trackpad was used since the last call; otherwise 0.
    fn oi_touch(out: *mut OiTouch) -> i32;
    /// Fills `out` and returns 1 when controller `index` is connected; otherwise 0.
    fn oi_pad_state(index: u32, out: *mut OiPad) -> i32;
    /// Keeps the window about to be opened out of sight. Call it on the main thread.
    fn oi_background();
    /// 1 while the game is the active program.
    fn oi_active() -> i32;
}

/// See [`super::run_in_background`].
pub fn run_in_background() {
    // SAFETY: takes and returns nothing; `main` calls it once, on the main thread, before
    // the window library starts, as AppKit requires.
    unsafe { oi_background() }
}

/// See [`super::active`].
pub fn active() -> bool {
    // SAFETY: takes nothing and only reads a property of the program; called on the main
    // thread, like everything else here.
    unsafe { oi_active() != 0 }
}

/// See [`super::touch`].
pub fn touch() -> Option<super::Touch> {
    let mut raw = OiTouch::default();
    // SAFETY: as for `pad_state`: a valid, writable struct of the shim's layout, not kept
    // after the call. Input is read on the main thread, as AppKit requires.
    let used = unsafe { oi_touch(&mut raw) } == 1;
    used.then_some(super::Touch { fingers: [raw.x, raw.y], pinch: raw.pinch })
}

/// The connected joysticks, remembered so that their names are read only once.
#[derive(Default)]
pub struct Sticks {
    /// The shim's number of each connection, and what is connected.
    known: Vec<(u32, StickInfo)>,
}

impl Sticks {
    /// Puts this frame's joysticks into `out`.
    pub fn poll(&mut self, out: &mut Vec<StickState>) {
        let mut n = 0;
        while let Some(raw) = stick(n as u32) {
            let model = Model { vendor: raw.vendor, product: raw.product };
            if self.known.get(n).is_none_or(|(serial, _)| *serial != raw.serial) {
                self.known.truncate(n);
                self.known.push((raw.serial, info(&raw, model)));
            }
            let has = |k: usize| raw.has >> k & 1 == 1 && !raw.axes[k].is_nan();
            out.push(StickState {
                model,
                buttons: raw.buttons,
                hat: u8::try_from(raw.hat).ok(),
                axes: std::array::from_fn(|k| has(k).then_some(raw.axes[k])),
            });
            n += 1;
        }
        self.known.truncate(n);
    }

    /// What is connected, in the order of the last [`Sticks::poll`].
    pub fn connected(&self) -> impl Iterator<Item = &StickInfo> {
        self.known.iter().map(|(_, info)| info)
    }
}

fn stick(index: u32) -> Option<OiStick> {
    let mut raw =
        OiStick { buttons: 0, axes: [0.0; 8], has: 0, hat: -1, serial: 0, vendor: 0, product: 0, name: [0; 64] };
    // SAFETY: as for `pad_state`: a valid, writable struct of the shim's layout, not kept
    // after the call; every bit pattern the shim can write is a valid value of its fields.
    // Called on the main thread, where the shim's callbacks run too.
    let found = unsafe { oi_stick_state(index, &mut raw) } == 1;
    found.then_some(raw)
}

fn info(raw: &OiStick, model: Model) -> StickInfo {
    let name = raw.name.split(|b| *b == 0).next().unwrap_or(&[]);
    let axes = Axis::ALL.into_iter().filter(|a| raw.has >> (*a as u32) & 1 == 1).collect();
    StickInfo { model, name: String::from_utf8_lossy(name).into_owned(), axes }
}

/// The `index`-th controller, or `None`.
pub fn pad_state(index: u32) -> Option<PadState> {
    let mut raw = OiPad::default();
    // SAFETY: `raw` is a valid, writable `OiPad` with the shim's exact C layout
    // (`#[repr(C)]`, same field order and types); the shim writes it only on success and
    // keeps no pointer to it after returning.
    let connected = unsafe { oi_pad_state(index, &mut raw) } == 1;
    connected.then_some(PadState {
        buttons: raw.buttons,
        lt: raw.lt,
        rt: raw.rt,
        lx: raw.lx,
        ly: raw.ly,
        rx: raw.rx,
        ry: raw.ry,
    })
}
