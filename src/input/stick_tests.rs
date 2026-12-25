//! Tests of [`super`]: profiles, chords, the hat, the throttle lever and captures.

use super::*;
use crate::input::{Bindings, RawInput, StartGuard};

const EXTREME: Model = Model { vendor: 0x046d, product: 0xc215 };

fn info(model: Model, axes: &[Axis]) -> StickInfo {
    StickInfo { model, name: "Logitech Extreme 3D".into(), axes: axes.to_vec() }
}

fn extreme() -> (StickInfo, Profile, StickState) {
    let info = info(EXTREME, &[Axis::X, Axis::Y, Axis::Rz, Axis::Slider]);
    let mut s = StickState::at_rest(EXTREME);
    for a in &info.axes {
        s.axes[*a as usize] = Some(0.0);
    }
    s.axes[Axis::Slider as usize] = Some(1.0); // pulled right back
    (info.clone(), Profile::built_in(&info), s)
}

fn raw(p: &Profile, now: StickState, before: StickState) -> (Bindings, RawInput) {
    let b = Bindings { sticks: vec![p.clone()], ..Default::default() };
    let mut raw = RawInput { sticks: vec![StickFrame { now, before, in_use: true }], ..Default::default() };
    b.sticks_in_menus(&mut raw);
    (b, raw)
}

#[test]
fn the_built_in_profiles_parse_and_name_only_known_things() {
    for text in BUILT_IN {
        let doc = yaml::parse(text).unwrap();
        for (name, chords) in Get(&doc).map("buttons") {
            assert!(ACTIONS.iter().any(|i| i.name == name), "unknown action {name}");
            for c in chords.as_seq().unwrap() {
                assert!(StickChord::parse(c.as_str().unwrap()).is_some(), "{name}: {c:?}");
            }
        }
        assert!(Get(&doc).list("devices").iter().all(|d| Model::parse(d).is_some()));
        // No control does two things at once.
        let p = Profile::read(&doc, EXTREME, None, None);
        for (a, list) in &p.buttons {
            for (b, other) in p.buttons.iter().filter(|(b, _)| *b != a && compete(**b, *a)) {
                assert!(!list.iter().any(|c| other.contains(c)), "{a:?} and {b:?} share a control");
            }
        }
    }
}

#[test]
fn the_extreme_3d_flies_and_shoots() {
    let (_, p, rest) = extreme();
    assert_eq!(p.name, "Logitech Extreme 3D Pro");
    let mut s = rest;
    s.axes[Axis::X as usize] = Some(1.0);
    s.axes[Axis::Y as usize] = Some(1.0);
    s.axes[Axis::Rz as usize] = Some(-1.0);
    s.buttons = 0b11;
    let (b, r) = raw(&p, s, rest);
    let (c, commands, _) = b.translate(&r, false);
    assert_eq!((c.yaw, c.pitch, c.roll), (1.0, 1.0, -1.0), "right turns, back climbs, the twist rolls");
    assert!(c.fire_beams && c.fire_missile && commands.is_empty());
    // Held: the beams go on, a second missile needs a second press.
    let (b, r) = raw(&p, s, s);
    let c = b.translate(&r, false).0;
    assert!(c.fire_beams && !c.fire_missile);
    // A stick a little off its centre does not steer.
    let mut s = rest;
    s.axes[Axis::X as usize] = Some(0.08);
    let (b, r) = raw(&p, s, rest);
    assert_eq!(b.translate(&r, false).0.yaw, 0.0);
}

#[test]
fn the_hat_chooses_targets_and_its_corners_do_nothing() {
    use crate::input::Command as C;
    let (_, p, rest) = extreme();
    for (hat, command) in [
        (0, Some(C::TargetInSights)),
        (1, None),
        (2, Some(C::NextTarget)),
        (4, Some(C::NearestEnemy)),
        (6, Some(C::PrevTarget)),
    ] {
        let (b, r) = raw(&p, StickState { hat: Some(hat), ..rest }, rest);
        assert_eq!(b.translate(&r, false).1, Vec::from_iter(command), "{hat}");
    }
}

#[test]
fn a_stick_and_a_gamepad_work_together() {
    use crate::input::gamepad::PadState;
    let (_, p, rest) = extreme();
    let mut s = rest;
    s.axes[Axis::X as usize] = Some(1.0);
    let (b, mut r) = raw(&p, s, rest);
    let mut pad = PadState { rx: i16::MAX, ..Default::default() };
    pad.set(Button::RightTrigger, true);
    (r.pad, r.pad_previous) = (Some(pad), Some(PadState::default()));
    let c = b.translate(&r, false).0;
    assert_eq!((c.yaw, c.roll, c.fire_beams), (1.0, 1.0, true), "one turns, the other rolls and shoots");
}

#[test]
fn the_same_controls_work_the_menus_and_screens() {
    let (_, p, rest) = extreme();
    let (b, r) = raw(&p, StickState { buttons: 1, hat: Some(4), ..rest }, rest);
    assert!(r.pad_pressed(Button::A) && r.pad_pressed(Button::DpadDown) && !r.pad_pressed(Button::B));
    let ask = b.screens(&r);
    assert!(ask.press && ask.dirs[1]);
}

#[test]
fn the_throttle_is_read_from_end_to_end() {
    let (_, p, mut s) = extreme();
    let mut at = |v| {
        s.axes[Axis::Slider as usize] = Some(v);
        p.throttle(&s).unwrap()
    };
    assert_eq!((at(1.0), at(-1.0)), (0.0, 1.0), "back is a stop, forward full power");
    assert_eq!((at(0.99), at(-0.99)), (0.0, 1.0), "a worn end still counts");
    assert!((at(0.0) - 0.5).abs() < 1e-6);
    s.axes[Axis::Slider as usize] = None;
    assert_eq!(p.throttle(&s), None, "not known behind another window");
}

#[test]
fn a_lever_sets_the_throttle_when_it_is_moved() {
    let mut l = Lever::default();
    assert_eq!(l.step(Some(0.0), false), None, "a stick nobody touches does not stop the craft");
    assert_eq!(l.step(Some(0.4), true), Some(0.4), "in use: it counts at once");
    assert_eq!(l.step(Some(0.4), true), None, "then the keys may change the throttle");
    assert_eq!(l.step(Some(0.41), true), None, "it trembles");
    assert_eq!(l.step(Some(0.45), true), Some(0.45));
    assert_eq!(l.step(Some(0.995), true), Some(0.995));
    assert_eq!(l.step(Some(1.0), true), Some(1.0), "the end is reached exactly");
    assert_eq!((l.step(Some(1.0), true), l.step(None, true)), (None, None));
}

#[test]
fn another_joystick_gets_the_general_profile_fitted_to_its_axes() {
    let model = Model { vendor: 0x06a3, product: 0x0762 };
    let mut i = info(model, &[Axis::X, Axis::Y, Axis::Z, Axis::Slider]);
    i.name = " Some stick ".into();
    let p = Profile::built_in(&i);
    assert_eq!(p.name, "Some stick");
    let z = AxisChoice { axis: Axis::Z, reversed: true };
    assert_eq!(p.axes[2..], [None, Some(z)], "it has no twist, and Z is its throttle");
    i.axes = vec![Axis::X, Axis::Y];
    assert_eq!(Profile::built_in(&i).axes[3], None);
}

#[test]
fn a_profile_survives_its_file() {
    let (info, mut p, _) = extreme();
    p.name = "My \"old\" stick".into();
    p.axes = [None, p.axes[1], p.axes[0], p.axes[3]];
    p.dead_zone = 0.22;
    p.buttons.insert(Action::Cloak, vec![StickChord::parse("Button2+HatUp").unwrap()]);
    p.buttons.insert(Action::Tractor, Vec::new());
    let doc = yaml::parse(&p.to_yaml_text()).unwrap();
    assert_eq!(Profile::from_yaml(&doc, &Profile::built_in(&info)), p, "{}", p.to_yaml_text());
}

#[test]
fn a_file_may_leave_things_out_and_keeps_its_controls() {
    let (info, base, _) = extreme();
    let doc = yaml::parse("buttons: {cloak: Button3}\naxes: {roll: X, turn: -Rz}\n").unwrap();
    let p = Profile::from_yaml(&doc, &base);
    assert_eq!(p.of(Action::Cloak), [StickChord::plain(Control::Button(3))]);
    assert!(p.of(Action::Tractor).is_empty(), "its button has another use now");
    assert_eq!(p.of(Action::MapFarther), base.of(Action::MapFarther), "but not on the screens");
    assert_eq!(p.of(Action::FireBeams), base.of(Action::FireBeams));
    assert_eq!(p.axes[AxisUse::Turn as usize], Some(AxisChoice { axis: Axis::Rz, reversed: true }));
    assert_eq!((p.axes[0], p.name.as_str()), (base.axes[0], base.name.as_str()));
    assert_eq!(Model::parse("046d-c215"), Some(info.model));
    for bad in ["Button0", "Button65", "Hat", "Button1+Button1", ""] {
        assert_eq!(StickChord::parse(bad), None, "{bad}");
    }
}

#[test]
fn a_modifier_opens_a_second_layer() {
    let (_, mut p, rest) = extreme();
    p.buttons.insert(Action::FireMissile, vec![]);
    p.buttons.insert(Action::Cloak, vec![StickChord::parse("Button2+Button3").unwrap()]);
    let press = |buttons| {
        let (b, r) = raw(&p, StickState { buttons, ..rest }, rest);
        let q = b.translate(&r, false).0.requests;
        (q.cloak, q.tractor)
    };
    assert_eq!(press(0b100), (false, true));
    assert_eq!(press(0b110), (true, false));
}

#[test]
fn a_trigger_held_when_the_battle_starts_does_not_fire() {
    let (_, p, rest) = extreme();
    let down = StickState { buttons: 1, ..rest };
    let mut guard = StartGuard::default();
    let mut fires = |now, before| {
        let (b, mut r) = raw(&p, now, before);
        guard.filter(&mut r);
        b.translate(&r, false).0.fire_beams
    };
    assert!(!fires(down, down) && !fires(down, down) && !fires(rest, down));
    assert!(fires(down, rest), "pressed again");
}

#[test]
fn a_capture_takes_a_control_or_two() {
    let (_, _, rest) = extreme();
    let one = StickState { buttons: 0b100, ..rest };
    let two = StickState { hat: Some(0), ..one };
    let mut first = None;
    assert_eq!(capture(&mut first, &one, &rest), None);
    assert_eq!(capture(&mut first, &one, &one), None, "still held: a chord may follow");
    assert_eq!(capture(&mut first, &two, &one), StickChord::parse("Button3+HatUp"));
    let mut first = None;
    capture(&mut first, &one, &rest);
    assert_eq!(capture(&mut first, &rest, &one), StickChord::parse("Button3"));
}
