//! # Starting the application
//!
//! What happens once, before the screen loop in [`super::run`]: load the content, make
//! the renderer and the sounds into an [`AppContext`], and choose the screen to open on
//! from the command line.

use super::{
    credits, cutscene, devices, flight, focus, launcher, load_bindings, menu, simulator, start_console, strategy, ui,
    video, viewer, widgets, AppContext, Screen, CONSOLE_OFF,
};
use crate::audio::SoundBank;
use crate::cli::Options;
use crate::content::Content;
use crate::render::Renderer;

/// Loads everything the screens share. The error is shown on screen by the caller.
pub(super) async fn create_context(options: &Options) -> Result<AppContext, String> {
    let content = Content::load(&options.content_config())?;
    for w in &content.warnings {
        eprintln!("warning: {w}");
    }
    let mut renderer = Renderer::new()?;
    if let Some(dir) = crate::cli::user_data_dir() {
        renderer.brightness = crate::settings::Settings::load(&dir).brightness.unwrap_or(1.0);
    }
    let mut sounds = SoundBank::load(&content).await;
    for e in &sounds.errors {
        eprintln!("sound: {e}");
    }
    let (console, console_status, console_port) = start_console(options);
    let console_failed = console.is_none() && console_status != CONSOLE_OFF;
    let mut notices = Vec::new();
    if let Some(problem) = crate::cli::user_data_dir().and_then(|d| crate::settings::Settings::load_checked(&d).1) {
        eprintln!("warning: {problem}");
        notices.push(problem);
    }
    let settings_now = crate::cli::user_data_dir().map(|d| crate::settings::Settings::load(&d)).unwrap_or_default();
    let loudness = if options.background { 0.0 } else { 1.0 };
    sounds.effects_volume = settings_now.effects_volume * loudness;
    // (Loaded before `content` moves into the context.)
    let skin = ui::Ui::load(&content);
    Ok(AppContext {
        content,
        renderer,
        sounds,
        bindings: load_bindings(),
        devices: devices::Devices::new(),
        console,
        remote: Default::default(),
        console_status,
        console_port,
        console_failed,
        notices,
        simple_physics: crate::cli::user_data_dir()
            .map(|d| crate::settings::Settings::load(&d).simple_physics)
            .unwrap_or(false),
        console_idle_tick: 0,
        campaign: None,
        battle_report: None,
        music: crate::audio::MusicPlayer::new(settings_now.music_volume * loudness),
        ui: skin,
        input: Default::default(),
        clicks: widgets::Clicks::new(options.clicks.clone()),
        keys: focus::Keys::new(options.keys.clone()),
        battle_result: options.battle_result.clone(),
        testing: None,
    })
}

/// The screen the command line asks for; without such an option, the campaign's main menu
/// or the launcher.
pub(super) async fn first_screen(ctx: &mut AppContext, options: &Options) -> Screen {
    let direct = match (&options.mission, &options.scenario) {
        (Some(m), _) => Some((m, true)),
        (None, Some(s)) => Some((s, false)),
        _ => None,
    };
    match direct {
        Some((id, is_mission)) => match if is_mission {
            flight::FlightSession::start_mission(ctx, id, options.ship.as_deref())
        } else {
            flight::FlightSession::start(ctx, id, options.ship.as_deref())
        } {
            Ok(mut s) => {
                for cmd in &options.press {
                    match cmd {
                        crate::input::Command::MessageLog => s.toggle_message_box(),
                        cmd => {
                            super::flight::apply_command(&mut s.world, s.player, *cmd);
                        }
                    }
                }
                if let Some(v) = options.view {
                    s.view = v;
                }
                if let Some(what) = &options.radio {
                    s.testbed_radio(what);
                }
                Screen::Flight(Box::new(s))
            }
            Err(e) => {
                eprintln!("error: {e}");
                Screen::Launcher(launcher::Launcher::new(ctx))
            }
        },
        None if options.credits => Screen::Credits(Box::new(credits::Credits::new(ctx))),
        None if options.cutscene.is_some() => {
            let id = options.cutscene.clone().unwrap_or_default();
            match cutscene::CutscenePlayer::new(ctx, &id) {
                Ok(mut c) => {
                    c.skip_to(options.cutscene_at.unwrap_or(0.0));
                    Screen::Cutscene(Box::new(c))
                }
                Err(e) => {
                    eprintln!("cutscene {id}: {e}");
                    Screen::Launcher(launcher::Launcher::new(ctx))
                }
            }
        }
        None if options.video.is_some() => {
            let r = options.video.clone().unwrap_or_default();
            match video::VideoPlayer::open(&ctx.content, &r, 0).await {
                Ok(v) => Screen::Video(Box::new(v)),
                Err(e) => {
                    eprintln!("video {r}: {e}");
                    Screen::Launcher(launcher::Launcher::new(ctx))
                }
            }
        }
        None if options.chapter.is_some() && !options.strategy => {
            eprintln!("--chapter only works with --strategy");
            Screen::Launcher(launcher::Launcher::new(ctx))
        }
        None if options.strategy => strategy_screen(ctx, options),
        None => match &options.model {
            Some(name) => Screen::Viewer(viewer::ModelViewer::open_at(ctx, name)),
            // A campaign with a strategy layer opens on its main menu.
            None if ctx.content.rules.strategy.is_some() => {
                // `--screen options`, `--screen load`, `--screen simulator`: open there.
                match options.screen.as_deref().unwrap_or("") {
                    "simulator" => Screen::Simulator(simulator::Simulator::new(ctx)),
                    "controls" => {
                        ctx.devices.read(&mut ctx.bindings); // (finds out what is plugged in)
                        Screen::Controls(super::controls::ControlsMenu::new(ctx))
                    }
                    page if page.starts_with("mods") || page.starts_with("packs") => {
                        let (list, part) = page.split_once('-').unwrap_or((page, ""));
                        let tab = if list == "mods" { super::workshop::Tab::Mods } else { super::workshop::Tab::Packs };
                        Screen::Workshop(Box::new(super::workshop::Workshop::new(ctx, tab).on(ctx, part)))
                    }
                    page => Screen::Menu(Box::new(menu::MainMenu::new(ctx).on_page(page))),
                }
            }
            None => Screen::Launcher(launcher::Launcher::new(ctx)),
        },
    }
}

/// `--strategy`: a new campaign, set up as the testbed options ask.
fn strategy_screen(ctx: &mut AppContext, options: &Options) -> Screen {
    match strategy::StrategyScreen::new_campaign(ctx, options.seed) {
        // `--chapter n`: played forward to the story's chapter n (testbed).
        Some(mut s) => {
            // `--chapter n`: played forward to the story's chapter n (testbed); the
            // options below apply to the played-forward campaign too.
            if options.chapter.is_some() {
                let def = ctx.content.rules.strategy.as_ref().expect("new_campaign found the strategy layer");
                let c = crate::campaign::autoplay_to_chapter(def, s.campaign, options.chapter.unwrap_or(0), 1500.0);
                s = strategy::StrategyScreen::from_campaign(c);
            }
            if let Some(id) = &options.screen {
                s.open_screen(ctx, id);
            }
            if let Some(text) = &options.notice {
                s.notice(text);
            }
            s.hover = options.hover;
            if options.map_demo {
                s.map_demo(ctx);
            }
            if let Some(name) = &options.map_box {
                s.map_box(ctx, name);
            }
            if let Some(level) = options.map_level {
                s.map_level(ctx, level);
            }
            Screen::Strategy(Box::new(s))
        }
        None => Screen::Launcher(launcher::Launcher::new(ctx)),
    }
}
