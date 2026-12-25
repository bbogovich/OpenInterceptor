//! # Joysticks and their profiles
//!
//! A gamepad always has the same controls, so one table of bindings serves every pad. No two
//! joysticks are alike: one has 12 buttons, a twist and a throttle dial, the next has 16
//! buttons and none of these. So a joystick is described as what it reports, and each
//! *model* has a **profile** that says what its controls do:
//!
//! ```text
//!  platform ──▶ StickState (numbered buttons, a hat, named axes)
//!                    │  looked up by the model's USB numbers (046d:c215)
//!                    ▼
//!               Profile ──▶ actions held and pressed, pitch / turn / roll, a throttle lever
//! ```
//!
//! Profiles are YAML. Those in `src/input/profiles/` are built into the program
//! (`include_str!` copies a file's text into it at compile time); what the player changes is
//! saved as `controllers/<model>.yaml` in the user data folder and wins over them. A model
//! nobody has described gets the general profile, fitted to the axes it has.
//!
//! Several sticks and a gamepad can be used at once: what they ask for is added up.

use super::gamepad::Button;
use super::{compete, Action, ACTIONS};
use crate::content::schema::Get;
use crate::formats::yaml::{self, Node};
use std::collections::{HashMap, HashSet};

/// A model of USB device: its maker's number and its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Model {
    pub vendor: u16,
    pub product: u16,
}

impl Model {
    /// Parses `046d:c215` (or `046d-c215`, as in a file name).
    pub fn parse(s: &str) -> Option<Model> {
        let (v, p) = s.trim().split_once([':', '-'])?;
        Some(Model { vendor: u16::from_str_radix(v, 16).ok()?, product: u16::from_str_radix(p, 16).ok()? })
    }

    /// The form in a profile's `devices:`.
    pub fn text(self) -> String {
        format!("{:04x}:{:04x}", self.vendor, self.product)
    }

    /// The name of the player's own profile of this model.
    pub fn file_name(self) -> String {
        format!("{:04x}-{:04x}.yaml", self.vendor, self.product)
    }
}

/// A joystick's axes, by the names the USB standard gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Axis {
    X,
    Y,
    Z,
    Rx,
    Ry,
    Rz,
    Slider,
    Dial,
}

impl Axis {
    /// Every axis, in the order of [`StickState::axes`].
    pub const ALL: [Axis; 8] = [Axis::X, Axis::Y, Axis::Z, Axis::Rx, Axis::Ry, Axis::Rz, Axis::Slider, Axis::Dial];

    /// The name in a profile.
    pub fn name(self) -> &'static str {
        ["X", "Y", "Z", "Rx", "Ry", "Rz", "Slider", "Dial"][self as usize]
    }

    /// The name on the Controls screen.
    pub fn label(self) -> &'static str {
        match self {
            Axis::X => "side to side (X)",
            Axis::Y => "forward and back (Y)",
            Axis::Rz => "twist (Rz)",
            Axis::Slider => "throttle or slider",
            Axis::Dial => "dial",
            other => other.name(),
        }
    }

    fn parse(s: &str) -> Option<Axis> {
        Axis::ALL.into_iter().find(|a| a.name().eq_ignore_ascii_case(s))
    }
}

/// An axis put to a use, perhaps the other way round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AxisChoice {
    pub axis: Axis,
    pub reversed: bool,
}

impl AxisChoice {
    /// Parses `Y` or `-Slider`.
    fn parse(s: &str) -> Option<AxisChoice> {
        let s = s.trim();
        let (reversed, name) = s.strip_prefix('-').map_or((false, s), |n| (true, n));
        Some(AxisChoice { axis: Axis::parse(name)?, reversed })
    }

    fn text(self) -> String {
        format!("{}{}", if self.reversed { "-" } else { "" }, self.axis.name())
    }

    /// The axis's value in `s`, -1..1.
    fn value(self, s: &StickState) -> f32 {
        let v = s.axes[self.axis as usize].unwrap_or(0.0);
        if self.reversed {
            -v
        } else {
            v
        }
    }
}

/// What an axis can steer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisUse {
    /// Back = nose up.
    Pitch,
    /// Right = nose to the right.
    Turn,
    /// Right = clockwise.
    Roll,
    /// The lowest value is a stop, the highest full power.
    Throttle,
}

impl AxisUse {
    /// Every use, in the order of [`Profile::axes`] and of the screen.
    pub const ALL: [AxisUse; 4] = [AxisUse::Pitch, AxisUse::Turn, AxisUse::Roll, AxisUse::Throttle];

    fn name(self) -> &'static str {
        ["pitch", "turn", "roll", "throttle"][self as usize]
    }

    /// The name on the Controls screen.
    pub fn label(self) -> &'static str {
        ["Nose up and down", "Turn", "Roll", "Throttle"][self as usize]
    }
}

/// One control that is on or off: a button, by the number the device gives it (from 1), or
/// a direction of the hat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Control {
    Button(u8),
    HatUp,
    HatRight,
    HatDown,
    HatLeft,
}

impl Control {
    /// Buttons beyond this number are not read.
    pub const BUTTONS: u8 = 64;

    fn all() -> impl Iterator<Item = Control> {
        let hat = [Control::HatUp, Control::HatRight, Control::HatDown, Control::HatLeft];
        (1..=Self::BUTTONS).map(Control::Button).chain(hat)
    }

    /// Parses `Button7` or `HatUp`.
    pub fn parse(s: &str) -> Option<Control> {
        let s = s.trim().to_ascii_lowercase();
        Some(match s.as_str() {
            "hatup" => Control::HatUp,
            "hatright" => Control::HatRight,
            "hatdown" => Control::HatDown,
            "hatleft" => Control::HatLeft,
            _ => {
                let n: u8 = s.strip_prefix("button")?.parse().ok()?;
                (1..=Self::BUTTONS).contains(&n).then_some(Control::Button(n))?
            }
        })
    }

    /// The form in a profile.
    pub fn text(self) -> String {
        match self {
            Control::Button(n) => format!("Button{n}"),
            hat => format!("{hat:?}"),
        }
    }
}

/// A control with an optional second one held: `Button2+HatUp` or `Button1`. As on a
/// gamepad, a control used as a modifier does nothing on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StickChord {
    pub modifier: Option<Control>,
    pub control: Control,
}

impl StickChord {
    /// A control on its own.
    pub fn plain(control: Control) -> StickChord {
        StickChord { modifier: None, control }
    }

    /// Parses `Button1` or `Button2+HatUp`.
    pub fn parse(s: &str) -> Option<StickChord> {
        match s.split_once('+') {
            Some((m, c)) => {
                let (m, control) = (Control::parse(m)?, Control::parse(c)?);
                (m != control).then_some(StickChord { modifier: Some(m), control })
            }
            None => Control::parse(s).map(StickChord::plain),
        }
    }

    /// The form in a profile.
    pub fn text(&self) -> String {
        match self.modifier {
            Some(m) => format!("{}+{}", m.text(), self.control.text()),
            None => self.control.text(),
        }
    }
}

/// What a connected joystick is.
#[derive(Debug, Clone, PartialEq)]
pub struct StickInfo {
    pub model: Model,
    /// The name the device gives itself.
    pub name: String,
    /// The axes it has.
    pub axes: Vec<Axis>,
}

/// What a joystick reports: nothing here knows what a control is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StickState {
    pub model: Model,
    /// Bit 0 is button 1.
    pub buttons: u64,
    /// The hat's direction in eighths clockwise from forward; `None` when it is centred.
    pub hat: Option<u8>,
    /// Each of [`Axis::ALL`] from its lowest (-1) to its highest value (1); `None`: it has
    /// no such axis. To the right, back and clockwise are the high ends.
    pub axes: [Option<f32>; 8],
}

impl StickState {
    /// A joystick at rest.
    pub fn at_rest(model: Model) -> StickState {
        StickState { model, buttons: 0, hat: None, axes: [None; 8] }
    }

    /// Whether `c` is on. The hat's diagonals are no direction: on the way to one side a
    /// thumb easily passes over a corner, and that must not choose a target.
    pub fn on(&self, c: Control) -> bool {
        match c {
            Control::Button(n) => (1..=64).contains(&n) && self.buttons >> (n - 1) & 1 == 1,
            Control::HatUp => self.hat == Some(0),
            Control::HatRight => self.hat == Some(2),
            Control::HatDown => self.hat == Some(4),
            Control::HatLeft => self.hat == Some(6),
        }
    }
}

/// One joystick in one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StickFrame {
    pub now: StickState,
    /// As it was a frame ago, for detecting presses.
    pub before: StickState,
    /// The player has used it since they last used the gamepad: its throttle counts from
    /// the start of a battle. (Otherwise a stick left on the desk would stop the craft.)
    pub in_use: bool,
}

/// What the controls of one model do.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub model: Model,
    pub name: String,
    /// By [`AxisUse`]; `None`: no axis does it.
    pub axes: [Option<AxisChoice>; 4],
    /// The part of the way from the centre that does nothing, 0..1. Not for the throttle.
    pub dead_zone: f32,
    /// The player's names for some controls ("Trigger").
    pub labels: Vec<(Control, String)>,
    pub buttons: HashMap<Action, Vec<StickChord>>,
}

/// The profiles built into the program; the last one is for every other model.
const BUILT_IN: [&str; 2] =
    [include_str!("profiles/logitech-extreme-3d-pro.yaml"), include_str!("profiles/joystick.yaml")];

impl Profile {
    /// The profile a model starts with: its own if one is built in, else the general one
    /// with the device's name.
    pub fn built_in(info: &StickInfo) -> Profile {
        let docs = BUILT_IN.map(|t| yaml::parse(t).expect("the built-in profiles are tested to parse"));
        let own = docs.iter().find(|d| Get(d).list("devices").iter().any(|m| Model::parse(m) == Some(info.model)));
        let mut p = Profile::read(own.unwrap_or(&docs[docs.len() - 1]), info.model, None, Some(&info.axes));
        if own.is_none() && !info.name.trim().is_empty() {
            p.name = info.name.trim().to_string();
        }
        p
    }

    /// Reads the player's profile of a model, from the text of its file. Actions it does not
    /// mention (a newer game may have more) have what `base` gives them, unless the player
    /// uses that control for something else.
    pub fn from_yaml(doc: &Node, base: &Profile) -> Profile {
        Profile::read(doc, base.model, Some(base), None)
    }

    fn read(doc: &Node, model: Model, base: Option<&Profile>, has: Option<&[Axis]>) -> Profile {
        let d = Get(doc);
        // One name or a list of them.
        let names = |n: &Node| -> Vec<String> {
            let one = |n: &Node| n.as_str().map(str::to_string);
            n.as_seq().map_or_else(|| one(n).into_iter().collect(), |l| l.iter().filter_map(one).collect())
        };
        let axis = |u: AxisUse| match doc.get("axes").and_then(|a| a.get(u.name())) {
            // The first of a list that the device has.
            Some(n) => {
                let choices: Vec<_> = names(n).iter().filter_map(|s| AxisChoice::parse(s)).collect();
                choices.into_iter().find(|c| has.is_none_or(|h| h.contains(&c.axis)))
            }
            None => base.and_then(|b| b.axes[u as usize]),
        };
        let mut buttons: HashMap<Action, Vec<StickChord>> = HashMap::new();
        for i in ACTIONS {
            if let Some(n) = doc.get("buttons").and_then(|b| b.get(i.name)) {
                buttons.insert(i.action, names(n).iter().filter_map(|s| StickChord::parse(s)).collect());
            }
        }
        for i in ACTIONS {
            if !buttons.contains_key(&i.action) {
                let mut list = base.and_then(|b| b.buttons.get(&i.action)).cloned().unwrap_or_default();
                list.retain(|c| !buttons.iter().any(|(a, l)| compete(*a, i.action) && l.contains(c)));
                buttons.insert(i.action, list);
            }
        }
        let labels = d.map("labels").iter().filter_map(|(k, v)| Some((Control::parse(k)?, v.as_str()?.to_string())));
        let labels: Vec<_> = labels.collect();
        Profile {
            model,
            name: d.str("name").or(base.map(|b| b.name.as_str())).unwrap_or("Joystick").to_string(),
            axes: AxisUse::ALL.map(axis),
            dead_zone: d.num("dead_zone").or(base.map(|b| b.dead_zone)).unwrap_or(0.1).clamp(0.0, 0.9),
            labels: if labels.is_empty() { base.map(|b| b.labels.clone()).unwrap_or_default() } else { labels },
            buttons,
        }
    }

    /// The text of the player's profile file.
    pub fn to_yaml_text(&self) -> String {
        // (JSON strings are YAML strings: quoted, a name may hold any character.)
        let quote = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
        let mut out = format!(
            "# A joystick's controls in OpenInterceptor. Edit here or in the game's Controls menu.\n\
             # Controls: Button1 to Button64, HatUp, HatRight, HatDown, HatLeft; Button2+HatUp\n\
             # needs the first held. Axes: X, Y, Z, Rx, Ry, Rz, Slider, Dial; a minus reverses one.\n\
             name: {}\ndevices: [\"{}\"]\naxes:\n",
            quote(&self.name),
            self.model.text()
        );
        for u in AxisUse::ALL {
            let a = self.axes[u as usize].map(|a| format!("\"{}\"", a.text())).unwrap_or_default();
            out += &format!("  {}: [{a}]\n", u.name());
        }
        out += &format!("dead_zone: {}\n", self.dead_zone);
        if !self.labels.is_empty() {
            out += "labels:\n";
            for (c, l) in &self.labels {
                out += &format!("  {}: {}\n", c.text(), quote(l));
            }
        }
        out += "buttons:\n";
        for i in ACTIONS {
            let list: Vec<String> = self.of(i.action).iter().map(|c| format!("\"{}\"", c.text())).collect();
            out += &format!("  {}: [{}]\n", i.name, list.join(", "));
        }
        out
    }

    /// The chords of an action.
    pub fn of(&self, a: Action) -> &[StickChord] {
        self.buttons.get(&a).map_or(&[], Vec::as_slice)
    }

    /// A control as shown to the player: its label, else `Button 7` or `Hat up`.
    pub fn control_name(&self, c: Control) -> String {
        let own = self.labels.iter().find(|(l, _)| *l == c).map(|(_, name)| name.clone());
        own.unwrap_or_else(|| match c {
            Control::Button(n) => format!("Button {n}"),
            Control::HatUp => "Hat forward".into(),
            Control::HatRight => "Hat right".into(),
            Control::HatDown => "Hat back".into(),
            Control::HatLeft => "Hat left".into(),
        })
    }

    /// A chord as shown to the player.
    pub fn chord_name(&self, c: &StickChord) -> String {
        match c.modifier {
            Some(m) => format!("{} + {}", self.control_name(m), self.control_name(c.control)),
            None => self.control_name(c.control),
        }
    }

    /// The actions held and those pressed in this frame, among the ones read together with
    /// `with` (a battle's, or the campaign screens').
    pub fn actions(&self, f: &StickFrame, with: Action) -> (HashSet<Action>, HashSet<Action>) {
        let lists = || self.buttons.iter().filter(|(a, _)| compete(**a, with));
        let modifiers: HashSet<Control> = lists().flat_map(|(_, l)| l).filter_map(|c| c.modifier).collect();
        let layer = modifiers.iter().any(|m| f.now.on(*m));
        let held = |c: &StickChord| {
            f.now.on(c.control)
                && match c.modifier {
                    Some(m) => f.now.on(m),
                    None => !layer,
                }
        };
        let (mut down, mut pressed) = (HashSet::new(), HashSet::new());
        for (a, list) in lists() {
            for c in list.iter().filter(|c| held(c)) {
                down.insert(*a);
                if !f.before.on(c.control) {
                    pressed.insert(*a);
                }
            }
        }
        (down, pressed)
    }

    /// Pitch (up), turn (right) and roll (clockwise), -1..1.
    pub fn steering(&self, s: &StickState) -> [f32; 3] {
        [AxisUse::Pitch, AxisUse::Turn, AxisUse::Roll]
            .map(|u| self.axes[u as usize].map_or(0.0, |a| super::dead(a.value(s), self.dead_zone)))
    }

    /// Where the throttle lever stands, 0..1. Its last hundredths count as the end: a worn
    /// lever does not quite reach it.
    pub fn throttle(&self, s: &StickState) -> Option<f32> {
        let a = self.axes[AxisUse::Throttle as usize]?;
        s.axes[a.axis as usize]?;
        let v = (a.value(s) + 1.0) / 2.0;
        Some(((v - 0.02) / 0.96).clamp(0.0, 1.0))
    }

    /// The gamepad buttons that this frame's presses stand for in the menus, which know only
    /// a gamepad: the same controls as on the campaign's screens.
    pub fn menu_buttons(&self, f: &StickFrame) -> Vec<Button> {
        const SAME: [(Action, Button); 9] = [
            (Action::FocusUp, Button::DpadUp),
            (Action::FocusDown, Button::DpadDown),
            (Action::FocusLeft, Button::DpadLeft),
            (Action::FocusRight, Button::DpadRight),
            (Action::FocusPress, Button::A),
            (Action::ScreenBack, Button::B),
            (Action::FocusPrev, Button::LeftShoulder),
            (Action::FocusNext, Button::RightShoulder),
            (Action::ScreenLeave, Button::Back),
        ];
        let (_, pressed) = self.actions(f, Action::FocusUp);
        SAME.iter().filter(|(a, _)| pressed.contains(a)).map(|(_, b)| *b).collect()
    }
}

/// Follows a throttle lever through a battle. The keys and *match speed* change the throttle
/// too, and the lever then stands somewhere else; it takes over again when it is moved.
#[derive(Debug, Clone, Default)]
pub struct Lever {
    /// The position it last set.
    set: Option<f32>,
}

impl Lever {
    /// How far the lever must move to count: more than a worn one trembles.
    const MOVED: f32 = 0.015;

    /// This frame's throttle, if the lever sets it. `in_use`: see [`StickFrame::in_use`].
    pub fn step(&mut self, at: Option<f32>, in_use: bool) -> Option<f32> {
        let at = at?;
        let moved = match self.set {
            None => in_use,
            // (An end is reached exactly, however small the last step.)
            Some(s) => (at - s).abs() > Self::MOVED || (at != s && (at == 0.0 || at == 1.0)),
        };
        moved.then(|| {
            self.set = Some(at);
            at
        })
    }
}

/// Waits for a control on the Controls screen, as the gamepad's capture does: a second one
/// pressed while the first is held makes a chord.
pub fn capture(first: &mut Option<Control>, now: &StickState, before: &StickState) -> Option<StickChord> {
    let went_down = Control::all().find(|c| now.on(*c) && !before.on(*c));
    match *first {
        None => {
            *first = went_down;
            None
        }
        Some(f) => match went_down.filter(|c| *c != f && now.on(f)) {
            Some(c) => Some(StickChord { modifier: Some(f), control: c }),
            None => (!now.on(f)).then_some(StickChord::plain(f)),
        },
    }
}

/// The controls that are on, and where the axes stand, in words: the Controls screen shows
/// it so that the player can see which button is which.
pub fn describe(p: &Profile, s: &StickState) -> String {
    let mut out: Vec<String> = Control::all().filter(|c| s.on(*c)).map(|c| p.control_name(c)).collect();
    let axes = Axis::ALL.iter().filter_map(|a| Some(format!("{} {:+.2}", a.name(), s.axes[*a as usize]?)));
    out.extend(axes);
    format!("{}: {}", p.name, out.join("   "))
}

#[cfg(test)]
#[path = "stick_tests.rs"]
mod tests;
