//! # Changing screens
//!
//! [`switch`] carries out what a screen asked for with [`Next`]: it builds the new
//! screen and replaces the current one. A campaign's strategy screen is moved into the
//! [`AppContext`] while a battle, film or cutscene covers it, and taken back afterwards.

use super::{
    assets, controls, credits, cutscene, flight, launcher, loading, menu, remember_choice, simulator, strategy, ui,
    video, viewer, workshop, AppContext, CampaignCarry, Next, Screen,
};
use crate::audio::SoundBank;
use crate::cli::Options;
use crate::content::Content;
use macroquad::prelude::set_cursor_grab;

/// Replaces `screen` with the one `next` asks for. `Stay` and `Quit` are the loop's own
/// business and do nothing here.
pub(super) async fn switch(
    ctx: &mut AppContext,
    options: &Options,
    screen: &mut Screen,
    controls_from_menu: &mut bool,
    next: Next,
) {
    // Whatever a test flight ends with leads back to the editor (or flies it again).
    if ctx.testing.is_some() && !matches!(next, Next::Stay | Next::Quit) {
        if let Some(under) = ctx.testing.take() {
            super::test_flight::after(ctx, screen, under, next);
        }
        return;
    }
    match next {
        Next::Stay | Next::Quit => {}
        Next::TestFlight(request) => super::test_flight::start(ctx, screen, request).await,
        Next::Launcher => {
            set_cursor_grab(false);
            *screen = Screen::Launcher(launcher::Launcher::new(ctx));
        }
        Next::Menu => {
            set_cursor_grab(false);
            *screen = if ctx.content.rules.strategy.is_some() {
                Screen::Menu(Box::new(menu::MainMenu::new(ctx)))
            } else {
                Screen::Launcher(launcher::Launcher::new(ctx))
            };
        }
        Next::Credits => match ctx.content.rules.credits.video.clone() {
            Some(r) => match video::VideoPlayer::open(&ctx.content, &r, 0).await {
                Ok(v) => *screen = Screen::Video(Box::new(v)),
                // The roll stands in for a film that is missing (an installed copy has none).
                Err(e) => {
                    eprintln!("credits video {r}: {e}");
                    *screen = Screen::Credits(Box::new(credits::Credits::new(ctx)));
                }
            },
            None => *screen = Screen::Credits(Box::new(credits::Credits::new(ctx))),
        },
        Next::Viewer => *screen = Screen::Viewer(viewer::ModelViewer::new(ctx)),
        Next::Assets => *screen = Screen::Assets(assets::AssetBrowser::new(ctx)),
        Next::Controls => {
            *controls_from_menu = matches!(screen, Screen::Menu(_));
            *screen = Screen::Controls(controls::ControlsMenu::new(ctx));
        }
        Next::Reload { campaign, difficulty } => reload(ctx, options, screen, campaign, difficulty).await,
        Next::Workshop(tab) => *screen = Screen::Workshop(Box::new(workshop::Workshop::new(ctx, tab))),
        Next::Simulator => *screen = Screen::Simulator(simulator::Simulator::new(ctx)),
        Next::NewCampaign | Next::LoadCampaign | Next::LoadSlot { .. } => {
            open_campaign(ctx, options, screen, next).await
        }
        Next::Strategy => back_to_campaign(ctx, screen),
        Next::Cutscene { id } => open_cutscene(ctx, screen, &id),
        Next::Video { reference } => open_video(ctx, screen, &reference).await,
        Next::CampaignBattle { .. } => campaign_battle(ctx, screen, next).await,
        Next::Fly { .. } | Next::Mission { .. } | Next::Simulate { .. } => start_battle(ctx, screen, next).await,
    }
}

/// `Next::Reload`: loads another campaign or difficulty level, staying put if that fails.
async fn reload(
    ctx: &mut AppContext,
    options: &Options,
    screen: &mut Screen,
    campaign: Option<String>,
    difficulty: Option<String>,
) {
    let from_menu = matches!(screen, Screen::Menu(_) | Screen::Workshop(_));
    // The options row the change was made on: kept across the reload (#144).
    let row = match screen {
        Screen::Menu(m) => m.options_row(),
        _ => None,
    };
    let mut cfg = options.content_config();
    // A campaign switch starts at that campaign's default difficulty.
    cfg.campaign = campaign.clone().or(ctx.content.campaign.clone());
    cfg.difficulty = difficulty.clone();
    let id = cfg.campaign.clone().unwrap_or_default();
    match Content::load(&cfg) {
        Ok(content) => {
            // Cached GPU models are keyed by pack index, which changes with
            // the active set: start the cache afresh.
            ctx.renderer.forget_models();
            ctx.sounds = SoundBank::load(&content).await;
            ctx.sounds.effects_volume =
                crate::cli::user_data_dir().map(|d| crate::settings::Settings::load(&d).effects_volume).unwrap_or(1.0);
            ctx.content = content;
            ctx.ui = ui::Ui::load(&ctx.content);
            let level = ctx.content.rules.difficulty_levels.get(ctx.content.rules.difficulty).cloned();
            remember_choice(&id, level.as_deref());
            // Back where the change was made: the menu's options, or the launcher.
            *screen = if from_menu && ctx.content.rules.strategy.is_some() {
                Screen::Menu(Box::new(menu::MainMenu::new(ctx).on_options_at(row.unwrap_or(0))))
            } else {
                Screen::Launcher(launcher::Launcher::new(ctx))
            };
        }
        Err(e) => {
            // The content stays as it was: stay on the screen the change was made
            // on (the menu's options or the launcher) and say why (#144).
            let msg = format!("campaign {id}: {e}");
            eprintln!("error: {msg}");
            match screen {
                Screen::Menu(m) => m.error = Some(msg),
                Screen::Workshop(w) => w.failed(msg),
                _ => {
                    let mut l = launcher::Launcher::new(ctx);
                    l.error = Some(msg);
                    *screen = Screen::Launcher(l);
                }
            }
        }
    }
}

/// `Next::NewCampaign`, `LoadCampaign` and `LoadSlot`: starts or loads a campaign.
async fn open_campaign(ctx: &mut AppContext, options: &Options, screen: &mut Screen, next: Next) {
    reload_at_saved_level(ctx, options, &next).await;
    let made = match next {
        Next::NewCampaign => {
            strategy::StrategyScreen::new_campaign(ctx, None).ok_or("this campaign has no strategy layer".to_string())
        }
        Next::LoadSlot { slot } => strategy::StrategyScreen::load_slot(ctx, slot),
        _ => strategy::StrategyScreen::load(ctx),
    };
    // A new campaign opens with its intro cutscene, if it has one.
    let intro = matches!(next, Next::NewCampaign).then(|| ctx.content.rules.intro.clone()).flatten();
    show_campaign(ctx, screen, next, made, intro).await;
}

/// Before a save is loaded: reloads the content at the save's difficulty level.
async fn reload_at_saved_level(ctx: &mut AppContext, options: &Options, next: &Next) {
    // A save played at another level than the content's: reload the content at
    // the save's level first, so its `per_level` values are the campaign's.
    let slot = match *next {
        Next::LoadSlot { slot } => Some(slot),
        Next::LoadCampaign => Some(0),
        _ => None,
    };
    if let Some(level) = slot.and_then(|k| strategy::StrategyScreen::saved_level(ctx, k)) {
        let mut cfg = options.content_config();
        cfg.campaign = ctx.content.campaign.clone();
        cfg.difficulty = Some(level);
        match Content::load(&cfg) {
            Ok(content) => {
                ctx.renderer.forget_models();
                let volume = ctx.sounds.effects_volume;
                ctx.sounds = SoundBank::load(&content).await;
                ctx.sounds.effects_volume = volume;
                ctx.content = content;
                ctx.ui = ui::Ui::load(&ctx.content);
            }
            Err(e) => eprintln!("error: reloading at the save's level: {e}"),
        }
    }
}

/// Puts the new or loaded campaign on screen, behind its `intro` cutscene or film when it
/// is a new one.
async fn show_campaign(
    ctx: &mut AppContext,
    screen: &mut Screen,
    next: Next,
    made: Result<strategy::StrategyScreen, String>,
    intro: Option<String>,
) {
    match made {
        Ok(s) if intro.is_some() => {
            ctx.campaign = Some(Box::new(s));
            match cutscene::CutscenePlayer::new(ctx, intro.as_deref().unwrap_or_default()) {
                Ok(c) => *screen = Screen::Cutscene(Box::new(c)),
                Err(e) => {
                    eprintln!("intro: {e}");
                    if let Some(s) = ctx.campaign.take() {
                        *screen = Screen::Strategy(s);
                    }
                }
            }
        }
        Ok(s) => {
            match ctx.content.rules.intro_video.clone().filter(|_| matches!(next, Next::NewCampaign)) {
                // Or with its intro film.
                Some(r) => {
                    ctx.campaign = Some(Box::new(s));
                    match video::VideoPlayer::open(&ctx.content, &r, 0).await {
                        Ok(v) => *screen = Screen::Video(Box::new(v)),
                        Err(e) => {
                            eprintln!("intro video {r}: {e}");
                            if let Some(s) = ctx.campaign.take() {
                                *screen = Screen::Strategy(s);
                            }
                        }
                    }
                }
                None => *screen = Screen::Strategy(Box::new(s)),
            }
        }
        // A save that cannot be loaded from inside a campaign leaves that campaign running.
        Err(e) if matches!(screen, Screen::Strategy(_)) => {
            if let Screen::Strategy(s) = screen {
                s.notice(&format!("The save could not be loaded: {e}"));
            }
        }
        Err(e) => {
            let mut l = launcher::Launcher::new(ctx);
            l.error = Some(e);
            *screen = Screen::Launcher(l);
        }
    }
}

/// `Next::Strategy`: back to the campaign, handing it the battle's report.
fn back_to_campaign(ctx: &mut AppContext, screen: &mut Screen) {
    set_cursor_grab(false);
    match ctx.campaign.take() {
        Some(mut s) => {
            if let Some(r) = ctx.battle_report.take() {
                s.battle_done(ctx, r);
            }
            *screen = Screen::Strategy(s);
        }
        None => *screen = Screen::Launcher(launcher::Launcher::new(ctx)),
    }
}

/// `Next::Cutscene`: plays it, keeping the campaign for afterwards.
fn open_cutscene(ctx: &mut AppContext, screen: &mut Screen, id: &str) {
    let old = std::mem::replace(screen, Screen::Launcher(launcher::Launcher::new(ctx)));
    if let Screen::Strategy(s) = old {
        ctx.campaign = Some(s);
    }
    match cutscene::CutscenePlayer::new(ctx, id) {
        Ok(c) => *screen = Screen::Cutscene(Box::new(c)),
        Err(e) => {
            eprintln!("cutscene {id}: {e}");
            if let Some(s) = ctx.campaign.take() {
                *screen = Screen::Strategy(s);
            }
        }
    }
}

/// `Next::Video`: plays it, keeping the campaign for afterwards.
async fn open_video(ctx: &mut AppContext, screen: &mut Screen, reference: &str) {
    // Keep the strategy screen while the video plays.
    let old = std::mem::replace(screen, Screen::Launcher(launcher::Launcher::new(ctx)));
    if let Screen::Strategy(s) = old {
        ctx.campaign = Some(s);
    }
    ctx.music.stop(&ctx.sounds);
    match video::VideoPlayer::open(&ctx.content, reference, 0).await {
        Ok(v) => *screen = Screen::Video(Box::new(v)),
        Err(e) => {
            eprintln!("video {reference}: {e}");
            if let Some(s) = ctx.campaign.take() {
                *screen = Screen::Strategy(s);
            }
        }
    }
}

/// `Next::CampaignBattle`: flies one of the campaign's battles.
async fn campaign_battle(ctx: &mut AppContext, screen: &mut Screen, next: Next) {
    // `let ... else` takes the variant's fields apart; the other branch cannot happen.
    let Next::CampaignBattle { mission, ship, loadout, stances, stand_in, carry } = next else {
        unreachable!("the caller matched this variant")
    };
    // Keep the strategy screen (and its campaign) while the battle is flown.
    let old = std::mem::replace(screen, Screen::Launcher(launcher::Launcher::new(ctx)));
    if let Screen::Strategy(s) = old {
        // As in the original, the game is saved before a mission starts.
        if let Err(e) = s.save(ctx) {
            eprintln!("warning: the automatic save failed: {e}");
        }
        ctx.campaign = Some(s);
    }
    loading::show(ctx, &mission).await;
    let started = strategy::mission_of(&ctx.content.rules, &mission, stand_in.as_deref(), &carry)
        .and_then(|m| flight::FlightSession::start_mission_def(ctx, m, ship.as_deref()));
    match started {
        Ok(mut f) => {
            prepare_battle(&mut f, &loadout, &stances, *carry);
            *screen = Screen::Flight(Box::new(f));
        }
        Err(e) => {
            // The battle cannot be flown: count it as broken off.
            eprintln!("error: {e}");
            ctx.battle_report = Some(strategy::BattleReport { result: "retreat".into(), ..Default::default() });
            if let Some(mut s) = ctx.campaign.take() {
                if let Some(r) = ctx.battle_report.take() {
                    s.battle_done(ctx, r);
                }
                *screen = Screen::Strategy(s);
            }
        }
    }
}

/// Gives a campaign battle's session what the campaign carries into it.
fn prepare_battle(
    f: &mut flight::FlightSession,
    loadout: &crate::campaign::Loadout,
    stances: &[(String, bool)],
    carry: CampaignCarry,
) {
    let CampaignCarry { pilot, month, condition, fits, squadron, grapplers, .. } = carry;
    f.campaign_battle = true;
    f.bring_squadron(squadron);
    f.grapplers = grapplers.iter().map(|t| t.craft).collect();
    f.apply_loadout(loadout);
    f.take_stances(stances);
    f.world.campaign_month(month);
    f.world.fit_context = fits;
    if let Some(v) = condition {
        f.set_condition(v);
    }
    // The campaign pilot's health in the player's seat.
    if let (Some(h), Some(s)) = (pilot.and_then(|p| p.health), f.world.get_mut(f.player)) {
        if s.pilot_health.is_some() {
            s.pilot_health = Some(h);
        }
    }
    // And what psi beams weigh: they fire one, and others fire at them.
    if let (Some(p), Some(s)) = (pilot, f.world.get_mut(f.player)) {
        s.mind = p.psionics.map(|n| crate::sim::psi::Mind { psionics: n, bravery: p.bravery });
    }
}

/// `Next::Fly`, `Mission` and `Simulate`: a battle outside the campaign.
async fn start_battle(ctx: &mut AppContext, screen: &mut Screen, next: Next) {
    match &next {
        Next::Mission { mission, .. } => loading::show(ctx, mission).await,
        Next::Simulate { mission, .. } => loading::show(ctx, &mission.id).await,
        _ => {}
    }
    let started = match &next {
        Next::Simulate { mission, ship } => {
            flight::FlightSession::start_custom(ctx, (**mission).clone(), ship.as_deref())
        }
        Next::Mission { mission, ship } => flight::FlightSession::start_mission(ctx, mission, ship.as_deref()),
        Next::Fly { scenario, ship } => flight::FlightSession::start(ctx, scenario, ship.as_deref()),
        _ => unreachable!("matched above"),
    };
    match started {
        Ok(s) => *screen = Screen::Flight(Box::new(s)),
        Err(e) => {
            eprintln!("error: {e}");
            let mut l = launcher::Launcher::new(ctx);
            l.error = Some(e);
            *screen = Screen::Launcher(l);
        }
    }
}
