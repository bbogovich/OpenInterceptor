//! # One frame of the current screen
//!
//! Called by the loop in [`super::run`]: reads the input the menu screens share, lets
//! the active screen draw itself, and returns what it asks for next.

use super::{skip_pressed, AppContext, Next, Screen};
use macroquad::prelude::get_time;

/// Runs one frame of `screen`. `controls_from_menu` says where the controls screen was
/// opened from, and so where it returns to.
pub(super) async fn frame(ctx: &mut AppContext, screen: &mut Screen, controls_from_menu: bool) -> Next {
    ctx.input = ctx.devices.read_pointer();
    let design = match screen {
        Screen::Menu(m) => Some(m.design()),
        Screen::Simulator(s) => Some(s.design()),
        Screen::Workshop(_) => Some(super::workshop::DESIGN),
        Screen::Strategy(s) => Some(s.design(ctx)),
        _ => None,
    };
    // (The other screens do not follow them, so the clicks wait there.)
    if let Some(design) = design {
        ctx.clicks.play(&mut ctx.input, design);
    }
    // The campaign's screens are worked by one pointer, which the keyboard and the pad
    // move from control to control. (The menus read those devices themselves.)
    let focus = matches!(screen, Screen::Strategy(s) if s.has_focus(ctx));
    // So is the mission editor, on the mods' page.
    if let Screen::Workshop(w) = screen {
        if w.editing() && !w.typing() {
            let raw = ctx.devices.read(&mut ctx.bindings);
            let mut nav = ctx.keys.read(&raw, &ctx.bindings, get_time());
            if w.wants_arrows() {
                nav.dir = None;
            }
            ctx.ui.focus.step(&nav, &mut ctx.input);
        }
    }
    if let Screen::Strategy(s) = screen {
        let raw = ctx.devices.read(&mut ctx.bindings);
        // While a name is typed the letters are text: only the built-in keys, which are no
        // letters, move the frame (and the letters among them, supply traffic and look it up, are ignored).
        let typing = s.typing();
        let standard = crate::input::Bindings::default();
        let nav = ctx.keys.read(&raw, if typing { &standard } else { &ctx.bindings }, get_time());
        if focus {
            ctx.ui.focus.step(&nav, &mut ctx.input);
        }
        ctx.input.traffic = nav.traffic && !typing;
        ctx.input.look_up |= nav.look_up && !typing;
    }
    match screen {
        Screen::Launcher(l) => l.frame(ctx),
        Screen::Menu(m) => m.frame(ctx),
        Screen::Credits(c) => {
            if c.frame(ctx) {
                Next::Menu
            } else {
                Next::Stay
            }
        }
        Screen::Viewer(v) => v.frame(ctx),
        Screen::Assets(a) => a.frame(ctx).await,
        Screen::Controls(c) => {
            if c.frame(ctx) {
                // Back where it was opened from.
                if controls_from_menu {
                    Next::Menu
                } else {
                    Next::Launcher
                }
            } else {
                Next::Stay
            }
        }
        Screen::Flight(f) => f.frame(ctx),
        Screen::Simulator(s) => s.frame(ctx),
        Screen::Workshop(w) => w.frame(ctx),
        Screen::Strategy(s) => {
            let next = s.frame(ctx);
            if focus {
                // Over everything the screen drew.
                ctx.ui.focus.draw(ctx.ui.colour("text"), ctx.ui.focus_image());
            }
            next
        }
        Screen::Cutscene(c) => {
            if c.frame(ctx) {
                c.finish(ctx);
                if ctx.campaign.is_some() {
                    Next::Strategy
                } else {
                    Next::Menu
                }
            } else {
                Next::Stay
            }
        }
        Screen::Video(v) => {
            if v.frame(ctx.sounds.effects_volume, skip_pressed(ctx)) {
                if ctx.campaign.is_some() {
                    Next::Strategy
                } else {
                    Next::Menu
                }
            } else {
                Next::Stay
            }
        }
    }
}
