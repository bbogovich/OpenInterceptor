//! # Platform layer
//!
//! The only place with operating-system-specific code. Everything else in the engine
//! is portable. `#[cfg(target_os = "…")]` attributes choose, *at compile time*, which
//! implementation is built: a macOS build contains no Linux code and vice versa.
//!
//! | Platform | Gamepads | Joysticks |
//! |---|---|---|
//! | macOS | GameController.framework, through the Objective-C shim (`macos.rs`) | the HID manager, through the same shim |
//! | Linux | the kernel joystick API, `/dev/input/js*` (`linux.rs`), std only | the same |
//! | other | none yet (Windows XInput is planned) | none yet |

// (Also built for the tests of other systems: it uses only what every Unix has, and its
// reading of the kernel's tables is tested there.)
#[cfg(any(target_os = "linux", all(test, unix)))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod sound_start;

use crate::input::gamepad::PadState;
use crate::input::stick::{StickInfo, StickState};

/// Keeps the game's window out of sight, out of the Dock and away from the keyboard and
/// mouse, for scripted runs (`--background`). Call it before the window is opened. Returns
/// false where the platform has no way to do so (all but macOS).
pub fn run_in_background() -> bool {
    #[cfg(target_os = "macos")]
    macos::run_in_background();
    cfg!(target_os = "macos")
}

/// Whether the game is the program in use, the one that gets the keys. Always true where the
/// platform layer cannot tell (all but macOS).
pub fn active() -> bool {
    #[cfg(target_os = "macos")]
    {
        macos::active()
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

/// What two fingers did on a trackpad since the last frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Touch {
    /// Their movement together, in points (right and down positive, as the content follows).
    pub fingers: [f32; 2],
    /// How much they spread: 0.1 = the picture grows by a tenth; negative: they close.
    pub pinch: f32,
}

/// The trackpad since the last call; `None` when it was not used, and on systems where it
/// cannot be told from a mouse wheel (all but macOS).
pub fn touch() -> Option<Touch> {
    #[cfg(target_os = "macos")]
    {
        macos::touch()
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// Reads the first connected game controller and all joysticks. Holds whatever per-device
/// state the platform needs between frames (on Linux, the open devices and their last
/// values).
#[derive(Default)]
pub struct Gamepads {
    #[cfg(target_os = "linux")]
    linux: linux::JoystickReader,
    #[cfg(target_os = "macos")]
    sticks: macos::Sticks,
}

impl Gamepads {
    /// Starts gamepad support for this system.
    pub fn new() -> Gamepads {
        Gamepads::default()
    }

    /// The first controller's state this frame, or `None` if none is connected.
    pub fn poll(&mut self) -> Option<PadState> {
        #[cfg(target_os = "macos")]
        {
            macos::pad_state(0)
        }
        #[cfg(target_os = "linux")]
        {
            self.linux.poll()
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            None
        }
    }

    /// Puts the joysticks' states of this frame into `out`. Call it after [`Gamepads::poll`].
    pub fn poll_sticks(&mut self, out: &mut Vec<StickState>) {
        #[cfg(target_os = "macos")]
        self.sticks.poll(out);
        #[cfg(target_os = "linux")]
        self.linux.sticks(out);
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let _ = out;
    }

    /// The connected joysticks, in the order of the last [`Gamepads::poll_sticks`].
    pub fn sticks(&self) -> Vec<&StickInfo> {
        #[cfg(target_os = "macos")]
        {
            self.sticks.connected().collect()
        }
        #[cfg(target_os = "linux")]
        {
            self.linux.connected().collect()
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            Vec::new()
        }
    }
}
