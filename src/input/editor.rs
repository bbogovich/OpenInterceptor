//! # The controls menu's model
//!
//! Everything the in-game *Controls* screen does, without drawing anything: the list of
//! rows (actions grouped by [`Group`], then device options), which cell is selected,
//! capturing a new key or gamepad chord, clearing and restoring defaults, and keeping
//! every chord bound to at most one action. The screen in `app::controls` only paints
//! this model and feeds it input, so all of the behaviour is unit-tested here.
//!
//! ## Capturing a gamepad chord
//!
//! A chord is "hold a modifier, press a button". The capture cannot decide on the first
//! button down whether it is a plain press or the start of a chord, so it waits:
//!
//! ```text
//!  first button down ──▶ second button down while the first is held ──▶ chord first+second
//!                   └──▶ first button released alone ─────────────────▶ plain first
//! ```

use super::gamepad::{Button, PadState};
use super::stick::{self, AxisChoice, AxisUse, Control, Profile, StickChord, StickInfo, StickState};
use super::{compete, info, Action, Bindings, Group, KeyChord, PadChord, StickLayout, ACTIONS};

/// The devices plugged in: the menu shows columns and options for these only.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Connected {
    pub pad: bool,
    pub sticks: Vec<StickInfo>,
}

/// An option of a joystick's profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickSetting {
    Axis(AxisUse),
    DeadZone,
    /// Enter gives the whole joystick back the controls it started with.
    Defaults,
}

impl StickSetting {
    /// Every option, in screen order.
    const ALL: [StickSetting; 6] = [
        StickSetting::Axis(AxisUse::Pitch),
        StickSetting::Axis(AxisUse::Turn),
        StickSetting::Axis(AxisUse::Roll),
        StickSetting::Axis(AxisUse::Throttle),
        StickSetting::DeadZone,
        StickSetting::Defaults,
    ];
}

/// A device option shown below the actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    DeadZone,
    InvertPitch,
    StickLayout,
    MouseRange,
    MouseInvert,
    /// An option of the joystick with this place in [`Connected::sticks`].
    Stick(usize, StickSetting),
}

impl Setting {
    /// The gamepad's settings, in screen order.
    const PAD: [Setting; 3] = [Setting::DeadZone, Setting::InvertPitch, Setting::StickLayout];
    /// The mouse's.
    const MOUSE: [Setting; 2] = [Setting::MouseRange, Setting::MouseInvert];

    /// The name on the screen.
    pub fn label(self) -> &'static str {
        match self {
            Setting::DeadZone => "Gamepad stick dead zone",
            Setting::InvertPitch => "Gamepad: pull back to dive",
            Setting::StickLayout => "Gamepad stick layout",
            Setting::MouseRange => "Mouse flight range (pixels)",
            Setting::MouseInvert => "Mouse flight: up = nose down",
            Setting::Stick(_, StickSetting::Axis(u)) => u.label(),
            Setting::Stick(_, StickSetting::DeadZone) => "Dead zone",
            Setting::Stick(_, StickSetting::Defaults) => "All its controls",
        }
    }
}

/// One line of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Header(&'static str),
    /// The heading of a joystick's options, by its place in [`Connected::sticks`].
    Stick(usize),
    Action(Action),
    Setting(Setting),
}

/// What a column holds: the first (0) or second (1) binding of each action on a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Key(usize),
    Pad(usize),
    /// The joystick's place in [`Connected::sticks`], then as above.
    Stick(usize, usize),
}

/// What the menu is waiting for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capture {
    Key,
    /// Waiting for a pad button; `first` is the button already down, if any.
    Pad {
        first: Option<Button>,
    },
    /// Waiting for a control of a joystick; `first` as above.
    Stick {
        index: usize,
        first: Option<Control>,
    },
}

/// The controls menu state.
#[derive(Debug, Clone, PartialEq)]
pub struct Editor {
    /// The bindings being edited (copied back to the game by the screen).
    pub bindings: Bindings,
    pub rows: Vec<Row>,
    /// Index into `rows`; never a header.
    pub selected: usize,
    /// What is plugged in.
    pub connected: Connected,
    /// The columns and their headings.
    pub columns: Vec<(Slot, String)>,
    /// Index into `columns` (ignored on setting rows).
    pub column: usize,
    pub capture: Option<Capture>,
    /// Feedback for the status line.
    pub message: String,
    /// True when something changed since the menu opened.
    pub dirty: bool,
}

impl Editor {
    /// Opens the menu on a copy of `bindings`, for the devices plugged in.
    pub fn new(bindings: &Bindings, connected: &Connected) -> Editor {
        let mut e = Editor {
            bindings: bindings.clone(),
            rows: Vec::new(),
            selected: 1,
            connected: Connected::default(),
            columns: Vec::new(),
            column: 0,
            capture: None,
            message: "Enter: change   Delete: clear   D: default   Esc: save and leave".into(),
            dirty: false,
        };
        e.connect(connected, bindings);
        e
    }

    /// Lays the menu out for the devices now plugged in, keeping the selection and what the
    /// player has changed. `bindings` has the profiles of joysticks that are new.
    pub fn connect(&mut self, connected: &Connected, bindings: &Bindings) {
        let selected = self.rows.get(self.selected).copied();
        self.connected = connected.clone();
        for p in &bindings.sticks {
            if self.bindings.profile(p.model).is_none() {
                self.bindings.sticks.push(p.clone());
            }
        }
        self.rows = Editor::rows_for(connected);
        self.selected = selected.and_then(|s| self.rows.iter().position(|r| *r == s)).unwrap_or(1);
        let mut columns = vec![(Slot::Key(0), "Key".to_string()), (Slot::Key(1), "Alt key".to_string())];
        if connected.pad {
            columns.push((Slot::Pad(0), "Gamepad".into()));
            columns.push((Slot::Pad(1), "Alt gamepad".into()));
        }
        for (k, s) in connected.sticks.iter().enumerate() {
            let name = self.bindings.profile(s.model).map_or(s.name.clone(), |p| p.name.clone());
            columns.push((Slot::Stick(k, 0), name));
            columns.push((Slot::Stick(k, 1), "Alt joystick".into()));
        }
        self.columns = columns;
        self.column = self.column.min(self.columns.len() - 1);
        self.capture = None;
    }

    fn rows_for(connected: &Connected) -> Vec<Row> {
        let mut rows = Vec::new();
        // First what steers: below the long list of actions nobody would look for it.
        for k in 0..connected.sticks.len() {
            rows.push(Row::Stick(k));
            rows.extend(StickSetting::ALL.map(|s| Row::Setting(Setting::Stick(k, s))));
        }
        let mut group: Option<Group> = None;
        // Groups appear in the order of their first action in the table.
        let mut groups: Vec<Group> = Vec::new();
        for i in ACTIONS {
            if !groups.contains(&i.group) {
                groups.push(i.group);
            }
        }
        for g in groups {
            for i in ACTIONS.iter().filter(|i| i.group == g) {
                if group != Some(g) {
                    rows.push(Row::Header(g.title()));
                    group = Some(g);
                }
                rows.push(Row::Action(i.action));
            }
        }
        if connected.pad {
            rows.push(Row::Header("Gamepad"));
            rows.extend(Setting::PAD.map(Row::Setting));
        }
        rows.push(Row::Header("Mouse"));
        rows.extend(Setting::MOUSE.map(Row::Setting));
        rows
    }

    /// The text of a heading; `None` for a row that can be selected.
    pub fn heading(&self, row: Row) -> Option<&str> {
        match row {
            Row::Header(title) => Some(title),
            Row::Stick(k) => Some(self.profile(k).map_or("Joystick", |p| p.name.as_str())),
            _ => None,
        }
    }

    /// The profile of the joystick with this place in [`Connected::sticks`].
    fn profile(&self, index: usize) -> Option<&Profile> {
        self.bindings.profile(self.connected.sticks.get(index)?.model)
    }

    fn profile_mut(&mut self, index: usize) -> Option<&mut Profile> {
        let model = self.connected.sticks.get(index)?.model;
        self.bindings.sticks.iter_mut().find(|p| p.model == model)
    }

    /// What the selected column holds.
    fn slot(&self) -> Slot {
        self.columns[self.column].0
    }

    /// The selected row.
    pub fn row(&self) -> Row {
        self.rows[self.selected]
    }

    /// Moves the selection by `delta` rows, skipping headers and stopping at the ends.
    pub fn move_row(&mut self, delta: i32) {
        let mut i = self.selected as i32;
        let n = self.rows.len() as i32;
        let step = delta.signum();
        for _ in 0..delta.abs() {
            let mut j = i + step;
            while (0..n).contains(&j) && self.heading(self.rows[j as usize]).is_some() {
                j += step;
            }
            if (0..n).contains(&j) {
                i = j;
            }
        }
        self.selected = i as usize;
    }

    /// Moves the selected column (wrapping).
    pub fn move_column(&mut self, delta: i32) {
        self.column = (self.column as i32 + delta).rem_euclid(self.columns.len() as i32) as usize;
    }

    /// Enter on the selection: start capturing for an action cell, or step a setting.
    pub fn activate(&mut self) {
        match self.row() {
            Row::Action(a) => {
                let (capture, what) = match self.slot() {
                    Slot::Key(_) => (Capture::Key, "key, Shift allowed"),
                    Slot::Pad(_) => (Capture::Pad { first: None }, "button, or hold a modifier and press a button"),
                    Slot::Stick(index, _) => (
                        Capture::Stick { index, first: None },
                        "joystick button or push the hat, or hold one and press another",
                    ),
                };
                self.capture = Some(capture);
                self.message = format!("{}: press a {what} (Esc cancels)", info(a).label);
            }
            Row::Setting(Setting::Stick(_, StickSetting::Defaults)) => self.reset_selected(),
            Row::Setting(_) => self.adjust(1),
            Row::Header(_) | Row::Stick(_) => {}
        }
    }

    /// Cancels a capture.
    pub fn cancel(&mut self) {
        if self.capture.take().is_some() {
            self.message = "Cancelled".into();
        }
    }

    /// Feeds a key press to a keyboard capture. `key` is a canonical key name.
    pub fn capture_key(&mut self, key: &str, shift: bool) {
        if self.capture != Some(Capture::Key) {
            return;
        }
        if key == "escape" {
            self.cancel();
            return;
        }
        if matches!(key, "leftshift" | "rightshift") {
            return; // wait for the key that goes with Shift
        }
        let (Row::Action(a), Slot::Key(slot)) = (self.row(), self.slot()) else { return };
        self.capture = None;
        self.assign_key(a, slot, KeyChord { key: key.to_string(), shift });
    }

    /// Feeds one frame of a joystick to a capture that waits for it.
    pub fn capture_stick(&mut self, from: usize, now: &StickState, before: &StickState) {
        let Some(Capture::Stick { index, mut first }) = self.capture else { return };
        let (Row::Action(a), Slot::Stick(_, slot)) = (self.row(), self.slot()) else { return };
        if index != from {
            return;
        }
        match stick::capture(&mut first, now, before) {
            Some(chord) => {
                self.capture = None;
                self.assign_stick(a, index, slot, chord);
            }
            None => self.capture = Some(Capture::Stick { index, first }),
        }
    }

    /// Feeds one frame of pad state to a gamepad capture (see the module docs).
    pub fn capture_pad(&mut self, now: &PadState, previous: &PadState) {
        let Some(Capture::Pad { first }) = self.capture else { return };
        let (Row::Action(a), Slot::Pad(slot)) = (self.row(), self.slot()) else { return };
        let went_down = Button::all().find(|b| now.button(*b) && !previous.button(*b));
        match first {
            None => {
                if let Some(b) = went_down {
                    self.capture = Some(Capture::Pad { first: Some(b) });
                }
            }
            Some(f) => {
                if let Some(b) = went_down.filter(|b| *b != f && now.button(f)) {
                    self.capture = None;
                    self.assign_pad(a, slot, PadChord { modifier: Some(f), button: b });
                } else if !now.button(f) {
                    self.capture = None;
                    self.assign_pad(a, slot, PadChord::plain(f));
                }
            }
        }
    }

    /// Binds `chord` to `action` in keyboard slot `slot`, taking it away from any other
    /// action that had it (a battle's and the campaign screens' keys are apart: [`compete`]).
    pub fn assign_key(&mut self, action: Action, slot: usize, chord: KeyChord) {
        let mut taken = Vec::new();
        for (a, keys) in self.bindings.keys.iter_mut().filter(|(a, _)| compete(**a, action)) {
            let before = keys.len();
            keys.retain(|k| k != &chord);
            if keys.len() != before && *a != action {
                taken.push(info(*a).label);
            }
        }
        set_slot(self.bindings.keys.get_mut(&action).expect("every action has a key list"), slot, chord.clone());
        self.dirty = true;
        self.message = moved_message(&pretty_key(&chord), info(action).label, &taken);
    }

    /// Binds a pad chord to `action` in gamepad slot `slot` (0 or 1), taking it away from
    /// any other action.
    pub fn assign_pad(&mut self, action: Action, slot: usize, chord: PadChord) {
        let mut taken = Vec::new();
        for (a, pads) in self.bindings.pad.iter_mut().filter(|(a, _)| compete(**a, action)) {
            let before = pads.len();
            pads.retain(|p| p != &chord);
            if pads.len() != before && *a != action {
                taken.push(info(*a).label);
            }
        }
        set_slot(self.bindings.pad.get_mut(&action).expect("every action has a pad list"), slot, chord);
        self.dirty = true;
        self.message = moved_message(&pretty_pad(&chord), info(action).label, &taken);
    }

    /// The same for a control of the joystick with this place in [`Connected::sticks`].
    pub fn assign_stick(&mut self, action: Action, index: usize, slot: usize, chord: StickChord) {
        let Some(p) = self.profile_mut(index) else { return };
        let mut taken = Vec::new();
        for (a, list) in p.buttons.iter_mut().filter(|(a, _)| compete(**a, action)) {
            let before = list.len();
            list.retain(|c| c != &chord);
            if list.len() != before && *a != action {
                taken.push(info(*a).label);
            }
        }
        set_slot(p.buttons.entry(action).or_default(), slot, chord);
        let name = p.chord_name(&chord);
        self.dirty = true;
        self.message = moved_message(&name, info(action).label, &taken);
    }

    /// Delete on the selection: removes that cell's binding.
    pub fn clear(&mut self) {
        let Row::Action(a) = self.row() else { return };
        let removed = match self.slot() {
            Slot::Key(k) => take(self.bindings.keys.get_mut(&a), k),
            Slot::Pad(k) => take(self.bindings.pad.get_mut(&a), k),
            Slot::Stick(index, k) => take(self.profile_mut(index).and_then(|p| p.buttons.get_mut(&a)), k),
        };
        if removed {
            self.dirty = true;
            self.message = format!("{}: cleared", info(a).label);
        }
    }

    /// Restores the selected action's (or setting's) default.
    pub fn reset_selected(&mut self) {
        let d = Bindings::default();
        match self.row() {
            Row::Action(a) => {
                self.bindings.keys.insert(a, d.keys[&a].clone());
                self.bindings.pad.insert(a, d.pad[&a].clone());
                for info in &self.connected.sticks {
                    let own = Profile::built_in(info);
                    if let Some(p) = self.bindings.sticks.iter_mut().find(|p| p.model == info.model) {
                        p.buttons.insert(a, own.of(a).to_vec());
                    }
                }
                self.message = format!("{}: default restored", info(a).label);
            }
            Row::Setting(s) => {
                match s {
                    Setting::DeadZone => self.bindings.dead_zone = d.dead_zone,
                    Setting::InvertPitch => self.bindings.pad_invert_pitch = d.pad_invert_pitch,
                    Setting::StickLayout => self.bindings.stick_layout = d.stick_layout,
                    Setting::MouseRange => self.bindings.mouse_range = d.mouse_range,
                    Setting::MouseInvert => self.bindings.mouse_invert = d.mouse_invert,
                    Setting::Stick(k, s) => {
                        let Some(own) = self.connected.sticks.get(k).map(Profile::built_in) else { return };
                        let Some(p) = self.profile_mut(k) else { return };
                        match s {
                            StickSetting::Axis(u) => p.axes[u as usize] = own.axes[u as usize],
                            StickSetting::DeadZone => p.dead_zone = own.dead_zone,
                            StickSetting::Defaults => *p = own,
                        }
                    }
                }
                self.message = format!("{}: default restored", s.label());
            }
            Row::Header(_) | Row::Stick(_) => return,
        }
        self.dirty = true;
    }

    /// Restores every default.
    pub fn reset_all(&mut self) {
        let sticks = self.connected.sticks.iter().map(Profile::built_in).collect();
        self.bindings = Bindings { sticks, ..Bindings::default() };
        self.dirty = true;
        self.message = "All controls restored to their defaults".into();
    }

    /// Steps a setting up (`delta` > 0) or down.
    pub fn adjust(&mut self, delta: i32) {
        let Row::Setting(s) = self.row() else { return };
        if let Setting::Stick(k, s) = s {
            return self.adjust_stick(k, s, delta);
        }
        let b = &mut self.bindings;
        match s {
            Setting::DeadZone => b.dead_zone = ((b.dead_zone + 0.05 * delta as f32) * 100.0).round() / 100.0,
            Setting::MouseRange => b.mouse_range += 25.0 * delta as f32,
            Setting::InvertPitch => b.pad_invert_pitch = !b.pad_invert_pitch,
            Setting::MouseInvert => b.mouse_invert = !b.mouse_invert,
            Setting::StickLayout => {
                b.stick_layout = match b.stick_layout {
                    StickLayout::Space => StickLayout::Aircraft,
                    StickLayout::Aircraft => StickLayout::Space,
                }
            }
            Setting::Stick(..) => {} // (above)
        }
        b.dead_zone = b.dead_zone.clamp(0.0, 0.5);
        b.mouse_range = b.mouse_range.clamp(50.0, 800.0);
        self.dirty = true;
        self.message = format!("{}: {}", s.label(), self.setting_text(s));
    }

    fn adjust_stick(&mut self, index: usize, s: StickSetting, delta: i32) {
        let Some(axes) = self.connected.sticks.get(index).map(|i| i.axes.clone()) else { return };
        let Some(p) = self.profile_mut(index) else { return };
        match s {
            StickSetting::Axis(u) => {
                // None, then each axis the stick has, both ways round.
                let both = |a| [false, true].map(|reversed| Some(AxisChoice { axis: a, reversed }));
                let choices: Vec<_> = std::iter::once(None).chain(axes.into_iter().flat_map(both)).collect();
                let at = choices.iter().position(|c| *c == p.axes[u as usize]).unwrap_or(0) as i32;
                p.axes[u as usize] = choices[(at + delta).rem_euclid(choices.len() as i32) as usize];
            }
            StickSetting::DeadZone => {
                p.dead_zone = (((p.dead_zone + 0.02 * delta as f32) * 100.0).round() / 100.0).clamp(0.0, 0.5);
            }
            StickSetting::Defaults => return, // Enter only
        }
        self.dirty = true;
        let s = Setting::Stick(index, s);
        self.message = format!("{}: {}", s.label(), self.setting_text(s));
    }

    /// The text in an action cell.
    pub fn cell(&self, action: Action, column: usize) -> String {
        match self.columns[column].0 {
            Slot::Key(k) => self.bindings.keys[&action].get(k).map(pretty_key),
            Slot::Pad(k) => self.bindings.pad[&action].get(k).map(pretty_pad),
            Slot::Stick(i, k) => self.profile(i).and_then(|p| Some(p.chord_name(p.of(action).get(k)?))),
        }
        .unwrap_or_default()
    }

    /// The value shown for a setting.
    pub fn setting_text(&self, s: Setting) -> String {
        let b = &self.bindings;
        let yes = |v: bool| if v { "yes" } else { "no" }.to_string();
        match s {
            Setting::DeadZone => format!("{:.2}", b.dead_zone),
            Setting::InvertPitch => yes(b.pad_invert_pitch),
            Setting::StickLayout => match b.stick_layout {
                StickLayout::Space => "space (left: yaw+pitch, right: roll)".into(),
                StickLayout::Aircraft => "aircraft (left: roll+pitch, right: yaw)".into(),
            },
            Setting::MouseRange => format!("{:.0}", b.mouse_range),
            Setting::MouseInvert => yes(b.mouse_invert),
            Setting::Stick(k, s) => match (self.profile(k), s) {
                (Some(p), StickSetting::Axis(u)) => match p.axes[u as usize] {
                    Some(c) if c.reversed => format!("{}, reversed", c.axis.label()),
                    Some(c) => c.axis.label().into(),
                    None => "none".into(),
                },
                (Some(p), StickSetting::DeadZone) => format!("{:.2}", p.dead_zone),
                (_, StickSetting::Defaults) => "Enter: as they were at first".into(),
                (None, _) => String::new(),
            },
        }
    }
}

/// Puts `item` at index `slot`, or appends it if the list is shorter.
fn set_slot<T>(list: &mut Vec<T>, slot: usize, item: T) {
    if slot < list.len() {
        list[slot] = item;
    } else {
        list.push(item);
    }
}

/// Removes entry `k` of a list, if there is one.
fn take<T>(list: Option<&mut Vec<T>>, k: usize) -> bool {
    list.filter(|l| k < l.len()).map(|l| l.remove(k)).is_some()
}

fn moved_message(chord: &str, label: &str, taken: &[&str]) -> String {
    if taken.is_empty() {
        format!("{label}: {chord}")
    } else {
        format!("{label}: {chord} (removed from {})", taken.join(", "))
    }
}

/// A key name as shown to players: `kp7` → `Num 7`, `leftcontrol` → `Left Ctrl`.
pub fn pretty_key(k: &KeyChord) -> String {
    let name = match k.key.as_str() {
        n if n.starts_with("kp") && n.len() == 3 => format!("Num {}", &n[2..]),
        "kpadd" => "Num +".into(),
        "kpsubtract" => "Num -".into(),
        "kpmultiply" => "Num *".into(),
        "kpdivide" => "Num /".into(),
        "kpenter" => "Num Enter".into(),
        "kpdecimal" => "Num .".into(),
        "leftcontrol" => "Left Ctrl".into(),
        "rightcontrol" => "Right Ctrl".into(),
        "leftalt" => "Left Alt".into(),
        "rightalt" => "Right Alt".into(),
        "pageup" => "Page Up".into(),
        "pagedown" => "Page Down".into(),
        "equal" => "=".into(),
        "minus" => "-".into(),
        "backslash" => "\\".into(),
        "semicolon" => ";".into(),
        "apostrophe" => "'".into(),
        "comma" => ",".into(),
        "period" => ".".into(),
        "slash" => "/".into(),
        "leftbracket" => "[".into(),
        "rightbracket" => "]".into(),
        "graveaccent" => "`".into(),
        n if n.starts_with("key") && n.len() == 4 => n[3..].to_string(),
        n => {
            let mut c = n.chars();
            match c.next() {
                Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
                None => String::new(),
            }
        }
    };
    if k.shift {
        format!("Shift+{name}")
    } else {
        name
    }
}

/// A pad chord as shown to players: `LeftShoulder+A` → `LB + A`.
pub fn pretty_pad(c: &PadChord) -> String {
    let short = |b: Button| match b {
        Button::DpadUp => "D-pad Up",
        Button::DpadDown => "D-pad Down",
        Button::DpadLeft => "D-pad Left",
        Button::DpadRight => "D-pad Right",
        Button::LeftThumb => "L-stick click",
        Button::RightThumb => "R-stick click",
        Button::LeftShoulder => "LB",
        Button::RightShoulder => "RB",
        Button::LeftTrigger => "LT",
        Button::RightTrigger => "RT",
        other => other.name(),
    };
    match c.modifier {
        Some(m) => format!("{} + {}", short(m), short(c.button)),
        None => short(c.button).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAD: Connected = Connected { pad: true, sticks: Vec::new() };

    fn editor_at(action: Action, column: usize) -> Editor {
        let mut e = Editor::new(&Bindings::default(), &PAD);
        e.selected = e.rows.iter().position(|r| *r == Row::Action(action)).unwrap();
        e.column = column;
        e
    }

    #[test]
    fn rows_are_grouped_and_headers_are_skipped() {
        let mut e = Editor::new(&Bindings::default(), &PAD);
        assert!(matches!(e.rows[0], Row::Header("Flight")));
        assert_eq!(e.row(), Row::Action(Action::PitchUp));
        e.move_row(-5);
        assert_eq!(e.selected, 1, "cannot move onto the first header");
        let n_actions = e.rows.iter().filter(|r| matches!(r, Row::Action(_))).count();
        assert_eq!(n_actions, ACTIONS.len(), "every action is listed once");
        e.move_row(1000);
        assert_eq!(e.row(), Row::Setting(Setting::MouseInvert));
        // Moving down from the last action of a group lands on the next group's first.
        let mut e = editor_at(Action::SlideDown, 0);
        e.move_row(1);
        assert_eq!(e.row(), Row::Action(Action::ThrottleUp));
        e.move_column(-1);
        assert_eq!(e.column, 3);
    }

    #[test]
    fn capturing_a_key_rebinds_and_steals_it_from_others() {
        let mut e = editor_at(Action::Cloak, 0);
        e.activate();
        assert_eq!(e.capture, Some(Capture::Key));
        e.capture_key("leftshift", true);
        assert_eq!(e.capture, Some(Capture::Key), "Shift alone waits");
        e.capture_key("t", false); // T was next target
        assert_eq!(e.capture, None);
        assert_eq!(e.bindings.keys[&Action::Cloak][0], KeyChord::parse("T").unwrap());
        assert!(e.bindings.keys[&Action::NextTarget].is_empty());
        assert!(e.message.contains("removed from Next target"), "{}", e.message);
        assert!(e.dirty);
        // Escape cancels.
        e.activate();
        e.capture_key("escape", false);
        assert_eq!((e.capture, e.message.as_str()), (None, "Cancelled"));
    }

    #[test]
    fn capturing_pad_plain_presses_and_chords() {
        let mut e = editor_at(Action::Ecm, 2);
        let mut prev = PadState::default();
        let mut now = prev;
        e.activate();
        now.set(Button::Y, true);
        e.capture_pad(&now, &prev);
        assert_eq!(e.capture, Some(Capture::Pad { first: Some(Button::Y) }));
        prev = now;
        now.set(Button::Y, false);
        e.capture_pad(&now, &prev);
        assert_eq!(e.bindings.pad[&Action::Ecm][0], PadChord::plain(Button::Y));
        assert!(e.bindings.pad[&Action::ViewChase].is_empty(), "taken from the chase view");
        // Hold RB, press B: a chord, in the alternate slot.
        e.column = 3;
        e.activate();
        let mut prev = PadState::default();
        let mut now = prev;
        now.set(Button::RightShoulder, true);
        e.capture_pad(&now, &prev);
        prev = now;
        now.set(Button::B, true);
        e.capture_pad(&now, &prev);
        assert_eq!(e.bindings.pad[&Action::Ecm].len(), 2);
        assert_eq!(e.cell(Action::Ecm, 3), "RB + B");
    }

    #[test]
    fn clear_reset_and_settings() {
        let mut e = editor_at(Action::RollLeft, 1);
        assert_eq!(e.cell(Action::RollLeft, 0), "Num 7");
        assert_eq!(e.cell(Action::RollLeft, 1), "Shift+Left");
        e.clear();
        assert_eq!(e.cell(Action::RollLeft, 1), "");
        e.reset_selected();
        assert_eq!(e.cell(Action::RollLeft, 1), "Shift+Left");
        e.reset_all();
        assert_eq!(e.bindings, Bindings::default());
        e.selected = e.rows.iter().position(|r| *r == Row::Setting(Setting::DeadZone)).unwrap();
        e.adjust(1);
        assert!((e.bindings.dead_zone - 0.2).abs() < 1e-6);
        for _ in 0..20 {
            e.adjust(1);
        }
        assert_eq!(e.bindings.dead_zone, 0.5, "clamped");
        e.selected = e.rows.iter().position(|r| *r == Row::Setting(Setting::StickLayout)).unwrap();
        e.activate();
        assert_eq!(e.bindings.stick_layout, StickLayout::Aircraft);
        e.reset_selected();
        assert_eq!(e.bindings.stick_layout, StickLayout::Space);
    }

    #[test]
    fn pretty_names() {
        let k = |s: &str| pretty_key(&KeyChord::parse(s).unwrap());
        assert_eq!(k("kp7"), "Num 7");
        assert_eq!(k("Shift+t"), "Shift+T");
        assert_eq!(k("f10"), "F10");
        assert_eq!((k("up"), k("tab")), ("Up".into(), "Tab".into()));
        assert_eq!(k("backspace"), "Backspace");
        assert_eq!(k("semicolon"), ";");
        assert_eq!(k("key1"), "1");
        assert_eq!(pretty_pad(&PadChord::parse("LeftShoulder+DpadUp").unwrap()), "LB + D-pad Up");
    }

    #[test]
    fn the_columns_and_options_are_those_of_the_devices_plugged_in() {
        use crate::input::stick::{Axis, Model};
        let model = Model { vendor: 0x046d, product: 0xc215 };
        let axes = vec![Axis::X, Axis::Y, Axis::Rz, Axis::Slider];
        let info = StickInfo { model, name: "stick".into(), axes };
        let headings = |e: &Editor| e.columns.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>();
        let mut e = Editor::new(&Bindings::default(), &Connected::default());
        assert_eq!(headings(&e), ["Key", "Alt key"]);
        assert!(!e.rows.contains(&Row::Setting(Setting::DeadZone)), "no gamepad, no options for it");
        // Both plugged in while the menu is open.
        e.selected = e.rows.iter().position(|r| *r == Row::Action(Action::Cloak)).unwrap();
        let met = Bindings { sticks: vec![Profile::built_in(&info)], ..Default::default() };
        e.connect(&Connected { pad: true, sticks: vec![info] }, &met);
        assert_eq!(e.row(), Row::Action(Action::Cloak), "the selection stays");
        let name = "Logitech Extreme 3D Pro";
        assert_eq!(headings(&e), ["Key", "Alt key", "Gamepad", "Alt gamepad", name, "Alt joystick"]);
        // Button 5 becomes the cloak's; it was the next beam's.
        e.column = 4;
        e.activate();
        let rest = StickState::at_rest(model);
        let down = StickState { buttons: 1 << 4, ..rest };
        e.capture_stick(1, &down, &rest); // another joystick: not this one
        e.capture_stick(0, &down, &rest);
        e.capture_stick(0, &rest, &down);
        assert_eq!((e.cell(Action::Cloak, 4).as_str(), e.capture), ("Button 5", None));
        assert_eq!(e.cell(Action::CycleBeam, 4), "");
        assert!(e.message.contains("removed from Next beam type"), "{}", e.message);
        assert_eq!(e.cell(Action::FireBeams, 4), "Trigger");
        e.clear();
        assert_eq!(e.cell(Action::Cloak, 4), "");
        // The axes, and everything back.
        let at = |e: &Editor, s| e.rows.iter().position(|r| *r == Row::Setting(Setting::Stick(0, s))).unwrap();
        e.selected = at(&e, StickSetting::Axis(AxisUse::Roll));
        assert_eq!(e.setting_text(Setting::Stick(0, StickSetting::Axis(AxisUse::Roll))), "twist (Rz)");
        e.adjust(1);
        assert_eq!(e.setting_text(Setting::Stick(0, StickSetting::Axis(AxisUse::Roll))), "twist (Rz), reversed");
        e.selected = at(&e, StickSetting::Defaults);
        e.adjust(1);
        assert_ne!(e.bindings.sticks, met.sticks, "the arrows do not reset it");
        e.activate();
        assert_eq!(e.bindings.sticks, met.sticks);
        assert_eq!(e.heading(Row::Stick(0)), Some(name));
    }
}
