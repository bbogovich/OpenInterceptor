# Platform layer

`src/platform/`: the only operating-system-specific code. `#[cfg(target_os = "…")]` chooses at
compile time which implementation is built. Plan: Stage 1 (gamepads); Stage 7 (packaging).

| Platform | Gamepads and joysticks | Window / GL / audio |
|---|---|---|
| macOS | GameController.framework and, for joysticks, IOKit's HID manager, via the Objective-C shim `macos/shim/oi_platform.m` | macroquad (Cocoa, OpenGL, CoreAudio) |
| Linux | kernel joystick API `/dev/input/js0` – `js7`, `std` only (`linux.rs`) | macroquad (X11, OpenGL, ALSA) |
| other | none yet (Windows XInput planned) | macroquad |

## Architecture Overview

```mermaid
flowchart LR
    A["app::devices::Devices::read"] --> G["platform::Gamepads::poll"]
    G -->|macOS| M["macos::pad_state(0)<br/>unsafe extern \"C\" oi_pad_state(index, *mut OiPad)"]
    G -->|Linux| J["linux::JoystickReader::poll<br/>non-blocking read of 8-byte js events"]
    M --> P["input::gamepad::PadState"]
    J --> P
    A --> ST["platform::Gamepads::poll_sticks"]
    ST -->|macOS| H["macos::Sticks::poll<br/>oi_stick_state(index, *mut OiStick)"]
    ST -->|Linux| J
    H --> SS["input::stick::StickState"]
    J --> SS
```

- **macOS**: `build.rs` compiles `oi_platform.m` with `xcrun clang` and `ar` (no extra crates)
  and links `GameController` and `Foundation`. The shim reports the first controller with an
  extended-gamepad profile (Xbox, PlayStation, Switch Pro, MFi) in XInput layout. Adapted from
  the Looking Glass macOS port's shim (MIT).
- **macOS joysticks** (app 0.22.97): GameController ignores plain joysticks, but the system's own HID driver reads
  them, so no driver is needed. The shim matches HID devices that call themselves a *joystick* or *multi-axis
  controller*, leaves out those GameController supports, and keeps the last value of each button, the hat and eight
  axes (scaled to -1..1 from the range the device states). The callbacks run on the main thread's run loop. Behind
  another window a stick reads as at rest. Pads that call themselves a *gamepad* and are unknown to GameController are not read.
- **Linux joysticks**: `/sys/class/input/jsN/device/capabilities` tells a joystick from a pad (`is_joystick`) and
  which axis each number is (`axis_map`).
- **Linux**: the device is opened with `O_NONBLOCK`; each read applies all pending events
  (`apply_event`): buttons 0–10 and axes 0–7 in the common xpad layout, stick Y inverted to
  XInput's "up is positive", triggers rescaled to 0–255. If no device exists it retries about
  every two seconds; unplugging drops the device and retries.

## Key Symbols

| Symbol | What it is |
|---|---|
| `Gamepads` | Owns per-platform reader state; `poll() -> Option<PadState>`. |
| `macos::OiPad` | `#[repr(C)]` mirror of the shim's struct. |
| `oi_pad_state` | The shim's C function (`macos/shim/oi_platform.m`). |
| `macos::Sticks`, `macos::OiStick`, `oi_stick_state` | The same for joysticks. |
| `linux::JoystickReader`, `linux::apply_event` | Linux reader and its tested event mapping. |

## API Reference

- `Gamepads::new()`, `gamepads.poll()`, `gamepads.poll_sticks(&mut Vec<StickState>)`, `gamepads.sticks()` (what is plugged in).

## Debugging

- macOS: a controller must be paired and show in System Settings → Game Controllers.
- Linux: `ls -l /dev/input/js*`; your user needs read access. Non-Xbox pads may number axes
  differently — remap buttons in the controls menu or `bindings.yaml`.
- Every FFI call in `src/platform/macos.rs` is an `unsafe` block with a `// SAFETY:` comment stating why it is
  sound.

## The window in use

`platform::active` (app 0.22.114, macOS; `true` elsewhere) says whether the game is the program that
gets the keys. The system does not report a key that is let go in another program, so
`app::devices::Stale` counts everything that was down as up until it is pressed again.

## Running out of sight

`platform::run_in_background` (app 0.22.84, `--background`, macOS) lets scripted runs take their
screenshots without disturbing whoever is using the computer. The window library brings its window
to the front by itself, so the shim (`oi_background`) replaces the AppKit methods it calls, before
the window is opened: the app may never be activated and has no Dock icon, and the window is ordered
behind all others, fully transparent, deaf to the mouse. It still has to be ordered in, or macOS
would not draw it. `main` calls it before `macroquad::Window::from_config`; start-up sets the volume
to zero. Elsewhere it returns `false` and the window shows.
