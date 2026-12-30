//! # A test flight from the mission editor
//!
//! The mission is flown as it stands in the editor, unsaved changes included, and the editor
//! comes back as it was left, with its undo steps.
//!
//! How: the editor gives a [`Request`] with a [`ContentConfig`] whose `overlay` holds the
//! files *Save* would write. That content is loaded and **swapped** into the
//! [`AppContext`] with its sounds and skin, because it may differ from what the game is
//! playing; the game's own, and the whole mods page with the editor in it, wait in
//! [`Under`]. Nothing is written, and the battle is no campaign's, so no saved game is read
//! or changed.

use super::{flight, launcher, ui, workshop, AppContext, Next, Screen};
use crate::audio::SoundBank;
use crate::content::mission::MissionDef;
use crate::content::{Content, ContentConfig};
use macroquad::prelude::set_cursor_grab;

/// What the editor asks for.
pub struct Request {
    pub config: ContentConfig,
    /// The mission.
    pub id: String,
    /// The player's craft, where the mission lets one choose.
    pub ship: Option<String>,
    /// Craft of the player's class that fly along, as a campaign's squadron would.
    pub wingmen: usize,
    /// Show the groups' orders and the waves while flying.
    pub orders: bool,
}

/// What waits underneath a test flight.
pub(super) struct Under {
    workshop: Box<workshop::Workshop>,
    content: Content,
    sounds: SoundBank,
    skin: ui::Ui,
    mission: MissionDef,
    ship: Option<String>,
    orders: bool,
}

/// The mission to fly from the loaded content: one of its random forms, with the squadron.
fn mission(content: &Content, request: &Request) -> Result<(MissionDef, Option<String>), String> {
    let def = content.rules.missions.iter().find(|m| m.id == request.id);
    let def = def.ok_or("The game leaves this mission out: see What does not fit.")?;
    // (The clock picks among a mission's random choices, as for any battle.)
    let def = def.pick(macroquad::miniquad::date::now().to_bits());
    let ship = def.player_class.is_none().then(|| request.ship.clone()).flatten();
    if request.wingmen == 0 {
        return Ok((def, ship));
    }
    let class = def.player_class.clone().or_else(|| ship.clone()).ok_or("Choose a craft first.")?;
    let mates: Vec<(String, String)> =
        (0..request.wingmen).map(|k| (class.clone(), format!("Wing {}", k + 1))).collect();
    Ok((def.with_squadron(&mates, content.rules.flight.squadron_spacing), ship))
}

/// Starts the battle of the content now in `ctx`.
fn begin(ctx: &mut AppContext, under: &Under) -> Result<flight::FlightSession, String> {
    let mut session = flight::FlightSession::start_mission_def(ctx, under.mission.clone(), under.ship.as_deref())?;
    session.test = Some(under.orders);
    Ok(session)
}

/// `Next::TestFlight`: loads the content as the editor has it and flies the mission.
pub(super) async fn start(ctx: &mut AppContext, screen: &mut Screen, request: Box<Request>) {
    let loaded = Content::load(&request.config).and_then(|c| mission(&c, &request).map(|m| (c, m)));
    let (content, (def, ship)) = match loaded {
        Ok(found) => found,
        Err(e) => {
            if let Screen::Workshop(w) = screen {
                w.failed(e);
            }
            return;
        }
    };
    // The page is taken off the screen to be kept (the launcher stands in for a moment).
    let stand_in = Screen::Launcher(launcher::Launcher::new(ctx));
    let workshop = match std::mem::replace(screen, stand_in) {
        Screen::Workshop(w) => w,
        other => {
            *screen = other;
            return;
        }
    };
    let volume = ctx.sounds.effects_volume;
    let mut sounds = SoundBank::load(&content).await;
    sounds.effects_volume = volume;
    let skin = ui::Ui::load(&content);
    let under = Box::new(Under {
        workshop,
        content: std::mem::replace(&mut ctx.content, content),
        sounds: std::mem::replace(&mut ctx.sounds, sounds),
        skin: std::mem::replace(&mut ctx.ui, skin),
        mission: def,
        ship,
        orders: request.orders,
    });
    // (Models are cached by the number of their pack, which differs between the two.)
    ctx.renderer.forget_models();
    match begin(ctx, &under) {
        Ok(session) => {
            *screen = Screen::Flight(Box::new(session));
            ctx.testing = Some(under);
        }
        Err(e) => {
            end(ctx, screen, under);
            if let Screen::Workshop(w) = screen {
                w.failed(e);
            }
        }
    }
}

/// Puts the game's content back and the editor on the screen.
fn end(ctx: &mut AppContext, screen: &mut Screen, under: Box<Under>) {
    set_cursor_grab(false);
    ctx.music.stop(&ctx.sounds);
    let under = *under;
    (ctx.content, ctx.sounds, ctx.ui) = (under.content, under.sounds, under.skin);
    ctx.renderer.forget_models();
    *screen = Screen::Workshop(under.workshop);
}

/// What a test flight's `next` means: flying again, or back to the editor.
pub(super) fn after(ctx: &mut AppContext, screen: &mut Screen, under: Box<Under>, next: Next) {
    if matches!(next, Next::Mission { .. } | Next::Simulate { .. }) {
        match begin(ctx, &under) {
            Ok(session) => {
                *screen = Screen::Flight(Box::new(session));
                ctx.testing = Some(under);
                return;
            }
            Err(e) => eprintln!("test flight: {e}"),
        }
    }
    end(ctx, screen, under);
}
