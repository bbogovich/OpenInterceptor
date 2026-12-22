//! # The interactive application (the testbed)
//!
//! A small state machine of *screens*. Each frame the current screen draws itself and
//! may ask to switch to another:
//!
//! ```text
//!            ┌──────────────┐  Enter on a scenario   ┌──────────────┐
//!  start ───▶│   Launcher   │───────────────────────▶│ FlightSession│
//!            │ (scenarios,  │◀───────────────────────│  (play)      │
//!            │  ship choice)│   Esc menu → launcher  └──────────────┘
//!            └──────┬───────┘
//!                   │ Enter on "Model viewer"   ┌──────────────┐
//!                   ├──────────────────────────▶│ ModelViewer  │──Esc──▶ Launcher
//!                   │                           └──────────────┘
//!                   │ Enter on "Controls"       ┌──────────────┐
//!                   └──────────────────────────▶│ ControlsMenu │──Esc──▶ Launcher
//!                                               └──────────────┘
//!  (the flight session's pause menu also opens the ControlsMenu, over the battle)
//! ```
//!
//! The screens share one [`AppContext`] — content, renderer, sounds, bindings, devices
//! — passed to them as `&mut`, rather than living in global variables.
//!
//! ## `async` in a game loop
//!
//! macroquad runs the app as an `async fn`. `next_frame().await` hands control back to
//! the window system until the next frame is due — that is the only `await` that
//! matters here. Loading sounds is also `async` (macroquad's API), so it happens before
//! the loop starts.

pub mod assets;
pub mod button;
pub mod caption;
pub mod comms;
pub mod controls;
pub mod credits;
pub mod cutscene;
pub mod devices;
pub mod flight;
pub mod floater;
pub mod focus;
pub mod graph;
pub mod history;
mod images;
pub mod launcher;
pub mod listbox;
mod loading;
pub mod maplabel;
pub mod menu;
pub mod msgbox;
mod pages;
pub mod simulator;
pub mod strategy;
pub mod text;
pub mod ui;
pub mod video;
pub mod view3d;
pub mod viewer;
pub mod widgets;

use crate::audio::SoundBank;
use crate::cli::Options;
use crate::content::Content;
use crate::formats::ini::Ini;
use crate::input::Bindings;
use crate::render::Renderer;
use macroquad::prelude::*;

/// Shared state for every screen.
pub struct AppContext {
    pub content: Content,
    pub renderer: Renderer,
    pub sounds: SoundBank,
    pub bindings: Bindings,
    pub devices: devices::Devices,
    /// The tablet control console, when enabled (it is unless the options switched it off).
    pub console: Option<crate::remote::server::ConsoleServer>,
    /// What the console's buttons are holding or tapped, merged into each frame's input.
    pub remote: crate::remote::RemoteInput,
    /// One line on the launcher saying whether the console is on, and where to point the
    /// tablet (or why it could not start).
    pub console_status: String,
    /// The port the console uses, and whether it was asked for but could not start.
    pub console_port: u16,
    pub console_failed: bool,
    /// Problems the player should see on the launcher (a broken settings.yaml…).
    pub notices: Vec<String>,
    /// The player chose Simple physics (applies on the first three difficulty levels).
    pub simple_physics: bool,
    /// The half-second count of the last idle console status (see [`console_idle`]).
    pub console_idle_tick: u64,
    /// The campaign's strategy screen, kept here while one of its battles is flown.
    pub campaign: Option<Box<strategy::StrategyScreen>>,
    /// A campaign battle's result, left by the flight screen for the strategy screen.
    pub battle_report: Option<strategy::BattleReport>,
    /// The campaign's skin for the menu and strategy screens (Stage 6.1).
    pub ui: ui::Ui,
    /// The music playing (Stage 6.4): screens say which set and state they want.
    pub music: crate::audio::MusicPlayer,
    /// This frame's mouse and keys, for the menu, simulator and strategy screens.
    pub input: widgets::Input,
    /// `--click`: clicks played by themselves on those screens (testbed).
    pub clicks: widgets::Clicks,
    /// The keyboard's and gamepad's moves of the focus, and those of `--keys` (testbed).
    pub keys: focus::Keys,
    /// `--battle-result`: campaign battles end by themselves with this result (testbed).
    pub battle_result: Option<String>,
}

/// What a campaign battle starts with besides its mission and craft.
#[derive(Debug, Clone, PartialEq)]
pub struct CampaignCarry {
    /// The craft's pilot record (its health with `damage.pilot_injury`).
    pub pilot: Option<crate::content::behaviour::PilotStats>,
    /// The campaign month (0 = the first), for classes with `grade_rise`.
    pub month: u32,
    /// The craft's battle damage (`craft_damage`): fractions of hull and banks.
    pub condition: Option<[f32; 5]>,
    /// The rival's tech level and the known topics, for classes with `fits`.
    pub fits: crate::content::rules::FitContext,
    /// A planned raid's ships and escort (`alien_bases.raids.sizes`).
    pub size: Option<(u32, Option<String>)>,
}

/// What the app should do after a screen's frame.
pub enum Next {
    Stay,
    Launcher,
    Viewer,
    Assets,
    /// The controls menu (from the launcher).
    Controls,
    /// Reload the content for another campaign and/or difficulty level, then return to
    /// the launcher.
    Reload {
        campaign: Option<String>,
        difficulty: Option<String>,
    },
    /// Start a scenario: its id and the chosen player ship class id.
    Fly {
        scenario: String,
        ship: Option<String>,
    },
    /// Start a mission: its id and the chosen player ship class id.
    Mission {
        mission: String,
        ship: Option<String>,
    },
    /// The simulator's setup screen (from the launcher).
    Simulator,
    /// Start a new campaign (the strategy layer).
    NewCampaign,
    /// Continue the saved campaign.
    LoadCampaign,
    /// Back to the campaign kept in `AppContext::campaign` (after one of its battles).
    Strategy,
    /// Play a video, then come back (to the campaign if one is kept, else the launcher).
    Video {
        reference: String,
    },
    /// Play a cutscene, then come back the same way.
    Cutscene {
        id: String,
    },
    /// The main menu (a campaign with a strategy layer; otherwise the launcher).
    Menu,
    /// Load a saved campaign from a slot (0: the automatic save).
    LoadSlot {
        slot: usize,
    },
    /// The credits (or the campaign's credits film).
    Credits,
    /// Fly a campaign battle: a mission id and the player's hull.
    CampaignBattle {
        mission: String,
        ship: Option<String>,
        /// The craft's fitted beams and missiles (empty: the class's own).
        loadout: crate::campaign::Loadout,
        /// The campaign's relations: `(faction, hostile to the player)`.
        stances: Vec<(String, bool)>,
        /// A campaign object standing in for the mission's first protected role (a
        /// struck construction site, an attacked survey ship).
        stand_in: Option<crate::content::mission::StandIn>,
        /// What the campaign carries into the battle: the pilot, the month, the damage.
        /// Boxed: it would make every `Next` as big as this variant.
        carry: Box<CampaignCarry>,
    },
    /// Fly a simulator mission: a modified copy of a mission (see `simulator::apply`).
    Simulate {
        mission: Box<crate::content::mission::MissionDef>,
        ship: Option<String>,
    },
    Quit,
}

/// The active screen. An enum (rather than trait objects) keeps every screen visible in
/// one `match` and avoids heap allocation for dynamic dispatch.
enum Screen {
    Launcher(launcher::Launcher),
    Viewer(viewer::ModelViewer),
    Assets(assets::AssetBrowser),
    Controls(controls::ControlsMenu),
    Simulator(simulator::Simulator),
    Strategy(Box<strategy::StrategyScreen>),
    Video(Box<video::VideoPlayer>),
    Cutscene(Box<cutscene::CutscenePlayer>),
    Menu(Box<menu::MainMenu>),
    Credits(Box<credits::Credits>),
    Flight(Box<flight::FlightSession>),
}

/// Loads bindings from the user's `bindings.yaml` — or, once, from a `bindings.ini` of an
/// earlier build — creating the file with the defaults the first time so players have a
/// file to edit.
fn load_bindings() -> Bindings {
    let Some(dir) = crate::cli::user_data_dir() else { return Bindings::default() };
    if let Ok(text) = std::fs::read_to_string(dir.join("bindings.yaml")) {
        match crate::formats::yaml::parse(&text) {
            Ok(doc) => return Bindings::from_yaml(&doc),
            Err(e) => eprintln!("bindings.yaml: {e}; using the default controls"),
        }
        return Bindings::default();
    }
    let b = match std::fs::read(dir.join("bindings.ini")) {
        Ok(bytes) => Bindings::from_ini(&Ini::parse_bytes(&bytes)),
        Err(_) => Bindings::default(),
    };
    let _ = save_bindings(&b);
    b
}

/// Saves bindings to the user's `bindings.yaml`, returning the file written.
pub fn save_bindings(b: &Bindings) -> Result<std::path::PathBuf, String> {
    let dir = crate::cli::user_data_dir().ok_or("no user data folder on this system")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join("bindings.yaml");
    std::fs::write(&path, b.to_yaml_text()).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// Records the chosen campaign and difficulty in `settings.yaml` so the next start uses
/// them.
fn remember_choice(id: &str, difficulty: Option<&str>) {
    let Some(dir) = crate::cli::user_data_dir() else { return };
    let mut s = crate::settings::Settings::load(&dir);
    s.campaign = Some(id.to_string());
    s.difficulty = difficulty.map(str::to_string);
    if let Err(e) = s.save(&dir) {
        eprintln!("settings not saved: {e}");
    }
}

/// The tablet console while no battle is running (launcher and other screens): a
/// console that pairs gets the catalogue at once, and a "not flying" status twice a
/// second, so the page never sits waiting. Input is ignored until a battle starts.
pub fn console_idle(ctx: &mut AppContext, screen: &str) {
    let Some(server) = &ctx.console else { return };
    for e in server.poll() {
        if let crate::remote::server::Event::Paired(_) = e {
            server.broadcast(&crate::remote::protocol::catalogue_idle());
            server.broadcast(&crate::remote::protocol::theme(&ctx.content.rules.console.base));
        }
    }
    // Twice a second is plenty for a status line (get_time is seconds since start).
    let half = (get_time() * 2.0) as u64;
    if half != ctx.console_idle_tick {
        ctx.console_idle_tick = half;
        server.broadcast(&crate::remote::protocol::telemetry_idle(screen));
    }
}

/// Records the player's physics choice in `settings.yaml`.
/// Saves the music and effects volumes to `settings.yaml`.
pub fn remember_audio(music: f32, effects: f32) {
    let Some(dir) = crate::cli::user_data_dir() else { return };
    let mut s = crate::settings::Settings::load(&dir);
    (s.music_volume, s.effects_volume) = (music, effects);
    if let Err(e) = s.save(&dir) {
        eprintln!("settings not saved: {e}");
    }
}

/// Remembers the full-screen choice in the settings.
pub fn remember_fullscreen(on: bool) {
    let Some(dir) = crate::cli::user_data_dir() else { return };
    let mut s = crate::settings::Settings::load(&dir);
    s.fullscreen = on;
    if let Err(e) = s.save(&dir) {
        eprintln!("settings not saved: {e}");
    }
}

/// Whether the player asked to skip a film or cutscene this frame: Esc, Enter, a
/// click, or a gamepad's Start, A or B.
pub fn skip_pressed(ctx: &mut AppContext) -> bool {
    use crate::input::gamepad::Button;
    let raw = ctx.devices.read();
    let pad = |b| raw.pad.is_some_and(|p| p.button(b) && !raw.pad_previous.unwrap_or_default().button(b));
    is_key_pressed(KeyCode::Escape)
        || is_key_pressed(KeyCode::Enter)
        || is_mouse_button_pressed(MouseButton::Left)
        || pad(Button::Start)
        || pad(Button::A)
        || pad(Button::B)
}

/// Saves the player's physics choice in their settings file.
pub fn remember_physics(simple: bool) {
    let Some(dir) = crate::cli::user_data_dir() else { return };
    let mut s = crate::settings::Settings::load(&dir);
    s.simple_physics = simple;
    if let Err(e) = s.save(&dir) {
        eprintln!("settings not saved: {e}");
    }
}

/// Starts the console server unless the settings switch it off (`--console` overrides them). A port
/// that is taken is reported and the game carries on without the console. Also returns the
/// port it uses when it is switched on.
fn start_console(options: &crate::cli::Options) -> (Option<crate::remote::server::ConsoleServer>, String, u16) {
    let settings = crate::cli::user_data_dir().map(|d| crate::settings::Settings::load(&d)).unwrap_or_default();
    let port = options.console_port.or(settings.console_port).unwrap_or(crate::remote::server::DEFAULT_PORT);
    if !(options.console || settings.console) {
        return (None, CONSOLE_OFF.into(), port);
    }
    let (server, status) = open_console(port);
    (server, status, port)
}

/// The launcher's line while the console is off.
const CONSOLE_OFF: &str = "Tablet console: off   (switch it on in the options, or with --console)";

/// Starts the server on `port`, and says how that went.
fn open_console(port: u16) -> (Option<crate::remote::server::ConsoleServer>, String) {
    // The pairing code's seed: the clock, so each run gets a new code.
    let seed =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    match crate::remote::server::ConsoleServer::start(port, seed) {
        Ok(s) => {
            eprintln!("console: open {} on the tablet; pairing code {}", s.url, s.code);
            let status = format!("Tablet console: on   open {} on the tablet, pairing code {}", s.url, s.code);
            (Some(s), status)
        }
        Err(e) => {
            eprintln!("{e}");
            (None, format!("Tablet console: could not start: {e}"))
        }
    }
}

/// Switches the tablet console on or off from the options, and remembers the choice.
pub fn switch_console(ctx: &mut AppContext, on: bool) {
    // The old server goes first: it holds the port. With it goes whatever its consoles held.
    ctx.console = None;
    ctx.remote = Default::default();
    (ctx.console, ctx.console_status) =
        if on { open_console(ctx.console_port) } else { (None, CONSOLE_OFF.to_string()) };
    ctx.console_failed = on && ctx.console.is_none();
    let Some(dir) = crate::cli::user_data_dir() else { return };
    let mut s = crate::settings::Settings::load(&dir);
    s.console = on;
    if let Err(e) = s.save(&dir) {
        eprintln!("settings not saved: {e}");
    }
}

/// Shows an error on screen until the user presses a key (used when content fails).
async fn error_screen(message: &str) {
    loop {
        clear_background(Color::new(0.05, 0.0, 0.0, 1.0));
        draw_text("OpenInterceptor could not start", 40.0, 80.0, 32.0, WHITE);
        for (i, line) in message.lines().enumerate() {
            draw_text(line, 40.0, 130.0 + i as f32 * 24.0, 20.0, LIGHTGRAY);
        }
        draw_text("Press any key to quit. Run with --help for options.", 40.0, screen_height() - 40.0, 20.0, GRAY);
        if get_last_key_pressed().is_some() {
            return;
        }
        next_frame().await;
    }
}

/// Saves what has been drawn this frame as a PNG (the `--screenshot` option).
fn save_screenshot(path: &std::path::Path) -> Result<(), String> {
    let shot = get_screen_data();
    let (w, h) = (shot.width as usize, shot.height as usize);
    // OpenGL reads the frame bottom row first; PNG wants the top row first.
    let mut rgba = Vec::with_capacity(w * h * 4);
    for row in (0..h).rev() {
        rgba.extend_from_slice(&shot.bytes[row * w * 4..(row + 1) * w * 4]);
    }
    // The frame's alpha is whatever blending left behind; a screenshot is opaque.
    for px in rgba.chunks_mut(4) {
        px[3] = 255;
    }
    image::save_buffer(path, &rgba, w as u32, h as u32, image::ColorType::Rgba8).map_err(|e| e.to_string())
}

/// Runs the windowed application until the user quits.
pub async fn run(options: Options) {
    // First, before any other texture exists: fill the font's glyph atlas so it never
    // has to grow mid-frame (see `hud::glyphs` for the macroquad bug this avoids).
    crate::hud::glyphs::warm();
    let content = match Content::load(&options.content_config()) {
        Ok(c) => c,
        Err(e) => return error_screen(&e).await,
    };
    for w in &content.warnings {
        eprintln!("warning: {w}");
    }
    let mut renderer = match Renderer::new() {
        Ok(r) => r,
        Err(e) => return error_screen(&e).await,
    };
    if let Some(dir) = crate::cli::user_data_dir() {
        renderer.brightness = crate::settings::Settings::load(&dir).brightness.unwrap_or(1.0);
    }
    let mut sounds = SoundBank::load(&content).await;
    for e in &sounds.errors {
        eprintln!("sound: {e}");
    }
    let (console, console_status, console_port) = start_console(&options);
    let console_failed = console.is_none() && console_status != CONSOLE_OFF;
    let mut notices = Vec::new();
    if let Some(problem) = crate::cli::user_data_dir().and_then(|d| crate::settings::Settings::load_checked(&d).1) {
        eprintln!("warning: {problem}");
        notices.push(problem);
    }
    let settings_now = crate::cli::user_data_dir().map(|d| crate::settings::Settings::load(&d)).unwrap_or_default();
    sounds.effects_volume = settings_now.effects_volume;
    // (Loaded before `content` moves into the context.)
    let skin = ui::Ui::load(&content);
    let mut ctx = AppContext {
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
        music: crate::audio::MusicPlayer::new(settings_now.music_volume),
        ui: skin,
        input: Default::default(),
        clicks: widgets::Clicks::new(options.clicks.clone()),
        keys: focus::Keys::new(options.keys.clone()),
        battle_result: options.battle_result.clone(),
    };
    let direct = match (&options.mission, &options.scenario) {
        (Some(m), _) => Some((m, true)),
        (None, Some(s)) => Some((s, false)),
        _ => None,
    };
    let mut screen = match direct {
        Some((id, is_mission)) => match if is_mission {
            flight::FlightSession::start_mission(&mut ctx, id, options.ship.as_deref())
        } else {
            flight::FlightSession::start(&mut ctx, id, options.ship.as_deref())
        } {
            Ok(mut s) => {
                if let Some(v) = options.view {
                    s.view = v;
                }
                Screen::Flight(Box::new(s))
            }
            Err(e) => {
                eprintln!("error: {e}");
                Screen::Launcher(launcher::Launcher::new(&ctx))
            }
        },
        None if options.credits => Screen::Credits(Box::new(credits::Credits::new(&ctx))),
        None if options.cutscene.is_some() => {
            let id = options.cutscene.clone().unwrap_or_default();
            match cutscene::CutscenePlayer::new(&mut ctx, &id) {
                Ok(c) => Screen::Cutscene(Box::new(c)),
                Err(e) => {
                    eprintln!("cutscene {id}: {e}");
                    Screen::Launcher(launcher::Launcher::new(&ctx))
                }
            }
        }
        None if options.video.is_some() => {
            let r = options.video.clone().unwrap_or_default();
            match video::VideoPlayer::open(&ctx.content, &r, 0).await {
                Ok(v) => Screen::Video(Box::new(v)),
                Err(e) => {
                    eprintln!("video {r}: {e}");
                    Screen::Launcher(launcher::Launcher::new(&ctx))
                }
            }
        }
        None if options.chapter.is_some() && !options.strategy => {
            eprintln!("--chapter only works with --strategy");
            Screen::Launcher(launcher::Launcher::new(&ctx))
        }
        None if options.strategy => match strategy::StrategyScreen::new_campaign(&ctx, options.seed) {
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
                    s.open_screen(&ctx, id);
                }
                if let Some(text) = &options.notice {
                    s.notice(text);
                }
                s.hover = options.hover;
                if options.map_demo {
                    s.map_demo(&ctx);
                }
                if let Some(level) = options.map_level {
                    s.map_level(&ctx, level);
                }
                Screen::Strategy(Box::new(s))
            }
            None => Screen::Launcher(launcher::Launcher::new(&ctx)),
        },
        None => match &options.model {
            Some(name) => Screen::Viewer(viewer::ModelViewer::open_at(&ctx, name)),
            // A campaign with a strategy layer opens on its main menu.
            None if ctx.content.rules.strategy.is_some() => {
                // `--screen options`, `--screen load`, `--screen simulator`: open there.
                match options.screen.as_deref().unwrap_or("") {
                    "simulator" => Screen::Simulator(simulator::Simulator::new(&ctx)),
                    page => Screen::Menu(Box::new(menu::MainMenu::new(&ctx).on_page(page))),
                }
            }
            None => Screen::Launcher(launcher::Launcher::new(&ctx)),
        },
    };
    let mut frame_count: u32 = 0;
    // Where the controls screen returns: the main menu, or the launcher it was opened from.
    let mut controls_from_menu = false;
    loop {
        // Screens without music of their own are silent.
        if !matches!(screen, Screen::Flight(_) | Screen::Strategy(_) | Screen::Menu(_)) {
            ctx.music.stop(&ctx.sounds);
        }
        ctx.input = widgets::Input::read();
        let design = match &screen {
            Screen::Menu(m) => Some(m.design()),
            Screen::Simulator(s) => Some(s.design()),
            Screen::Strategy(s) => Some(s.design(&ctx)),
            _ => None,
        };
        // (The other screens do not follow them, so the clicks wait there.)
        if let Some(design) = design {
            ctx.clicks.play(&mut ctx.input, design);
        }
        // The campaign's screens are worked by one pointer, which the keyboard and the pad
        // move from control to control. (The menus read those devices themselves.)
        let focus = matches!(&screen, Screen::Strategy(s) if s.has_focus(&ctx));
        if focus {
            let raw = ctx.devices.read();
            let nav = ctx.keys.read(&raw, get_time());
            ctx.ui.focus.step(&nav, &mut ctx.input);
        }
        let next = match &mut screen {
            Screen::Launcher(l) => l.frame(&mut ctx),
            Screen::Menu(m) => m.frame(&mut ctx),
            Screen::Credits(c) => {
                if c.frame(&mut ctx) {
                    Next::Menu
                } else {
                    Next::Stay
                }
            }
            Screen::Viewer(v) => v.frame(&mut ctx),
            Screen::Assets(a) => a.frame(&mut ctx).await,
            Screen::Controls(c) => {
                if c.frame(&mut ctx) {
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
            Screen::Flight(f) => f.frame(&mut ctx),
            Screen::Simulator(s) => s.frame(&mut ctx),
            Screen::Strategy(s) => {
                let next = s.frame(&mut ctx);
                if focus {
                    // Over everything the screen drew.
                    ctx.ui.focus.draw(ctx.ui.colour("text"));
                }
                next
            }
            Screen::Cutscene(c) => {
                if c.frame(&mut ctx) {
                    c.finish(&mut ctx);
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
                if v.frame(ctx.sounds.effects_volume, skip_pressed(&mut ctx)) {
                    if ctx.campaign.is_some() {
                        Next::Strategy
                    } else {
                        Next::Menu
                    }
                } else {
                    Next::Stay
                }
            }
        };
        match next {
            Next::Stay => {}
            Next::Quit => break,
            Next::Launcher => {
                show_mouse(true);
                set_cursor_grab(false);
                screen = Screen::Launcher(launcher::Launcher::new(&ctx));
            }
            Next::Menu => {
                show_mouse(true);
                set_cursor_grab(false);
                screen = if ctx.content.rules.strategy.is_some() {
                    Screen::Menu(Box::new(menu::MainMenu::new(&ctx)))
                } else {
                    Screen::Launcher(launcher::Launcher::new(&ctx))
                };
            }
            Next::Credits => match ctx.content.rules.credits.video.clone() {
                Some(r) => match video::VideoPlayer::open(&ctx.content, &r, 0).await {
                    Ok(v) => screen = Screen::Video(Box::new(v)),
                    Err(e) => eprintln!("credits video {r}: {e}"),
                },
                None => screen = Screen::Credits(Box::new(credits::Credits::new(&ctx))),
            },
            Next::Viewer => screen = Screen::Viewer(viewer::ModelViewer::new(&ctx)),
            Next::Assets => screen = Screen::Assets(assets::AssetBrowser::new(&ctx)),
            Next::Controls => {
                controls_from_menu = matches!(screen, Screen::Menu(_));
                screen = Screen::Controls(controls::ControlsMenu::new(&ctx));
            }
            Next::Reload { campaign, difficulty } => {
                let from_menu = matches!(screen, Screen::Menu(_));
                // The options row the change was made on: kept across the reload (#144).
                let row = match &screen {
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
                        ctx.renderer.models = Default::default();
                        ctx.sounds = SoundBank::load(&content).await;
                        ctx.sounds.effects_volume = crate::cli::user_data_dir()
                            .map(|d| crate::settings::Settings::load(&d).effects_volume)
                            .unwrap_or(1.0);
                        ctx.content = content;
                        ctx.ui = ui::Ui::load(&ctx.content);
                        let level = ctx.content.rules.difficulty_levels.get(ctx.content.rules.difficulty).cloned();
                        remember_choice(&id, level.as_deref());
                        // Back where the change was made: the menu's options, or the launcher.
                        screen = if from_menu && ctx.content.rules.strategy.is_some() {
                            Screen::Menu(Box::new(menu::MainMenu::new(&ctx).on_options_at(row.unwrap_or(0))))
                        } else {
                            Screen::Launcher(launcher::Launcher::new(&ctx))
                        };
                    }
                    Err(e) => {
                        // The content stays as it was: stay on the screen the change was made
                        // on (the menu's options or the launcher) and say why (#144).
                        let msg = format!("campaign {id}: {e}");
                        eprintln!("error: {msg}");
                        match &mut screen {
                            Screen::Menu(m) => m.error = Some(msg),
                            _ => {
                                let mut l = launcher::Launcher::new(&ctx);
                                l.error = Some(msg);
                                screen = Screen::Launcher(l);
                            }
                        }
                    }
                }
            }
            Next::Simulator => screen = Screen::Simulator(simulator::Simulator::new(&ctx)),
            Next::NewCampaign | Next::LoadCampaign | Next::LoadSlot { .. } => {
                // A save played at another level than the content's: reload the content at
                // the save's level first, so its `per_level` values are the campaign's.
                let slot = match next {
                    Next::LoadSlot { slot } => Some(slot),
                    Next::LoadCampaign => Some(0),
                    _ => None,
                };
                if let Some(level) = slot.and_then(|k| strategy::StrategyScreen::saved_level(&ctx, k)) {
                    let mut cfg = options.content_config();
                    cfg.campaign = ctx.content.campaign.clone();
                    cfg.difficulty = Some(level);
                    match Content::load(&cfg) {
                        Ok(content) => {
                            ctx.renderer.models = Default::default();
                            let volume = ctx.sounds.effects_volume;
                            ctx.sounds = SoundBank::load(&content).await;
                            ctx.sounds.effects_volume = volume;
                            ctx.content = content;
                            ctx.ui = ui::Ui::load(&ctx.content);
                        }
                        Err(e) => eprintln!("error: reloading at the save's level: {e}"),
                    }
                }
                let made = match next {
                    Next::NewCampaign => strategy::StrategyScreen::new_campaign(&ctx, None)
                        .ok_or("this campaign has no strategy layer".to_string()),
                    Next::LoadSlot { slot } => strategy::StrategyScreen::load_slot(&ctx, slot),
                    _ => strategy::StrategyScreen::load(&ctx),
                };
                // A new campaign opens with its intro cutscene, if it has one.
                let intro = matches!(next, Next::NewCampaign).then(|| ctx.content.rules.intro.clone()).flatten();
                match made {
                    Ok(s) if intro.is_some() => {
                        ctx.campaign = Some(Box::new(s));
                        match cutscene::CutscenePlayer::new(&mut ctx, intro.as_deref().unwrap_or_default()) {
                            Ok(c) => screen = Screen::Cutscene(Box::new(c)),
                            Err(e) => {
                                eprintln!("intro: {e}");
                                if let Some(s) = ctx.campaign.take() {
                                    screen = Screen::Strategy(s);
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
                                    Ok(v) => screen = Screen::Video(Box::new(v)),
                                    Err(e) => {
                                        eprintln!("intro video {r}: {e}");
                                        if let Some(s) = ctx.campaign.take() {
                                            screen = Screen::Strategy(s);
                                        }
                                    }
                                }
                            }
                            None => screen = Screen::Strategy(Box::new(s)),
                        }
                    }
                    Err(e) => {
                        let mut l = launcher::Launcher::new(&ctx);
                        l.error = Some(e);
                        screen = Screen::Launcher(l);
                    }
                }
            }
            Next::Strategy => {
                show_mouse(true);
                set_cursor_grab(false);
                match ctx.campaign.take() {
                    Some(mut s) => {
                        if let Some(r) = ctx.battle_report.take() {
                            s.battle_done(&ctx, r);
                        }
                        screen = Screen::Strategy(s);
                    }
                    None => screen = Screen::Launcher(launcher::Launcher::new(&ctx)),
                }
            }
            Next::Cutscene { id } => {
                let old = std::mem::replace(&mut screen, Screen::Launcher(launcher::Launcher::new(&ctx)));
                if let Screen::Strategy(s) = old {
                    ctx.campaign = Some(s);
                }
                match cutscene::CutscenePlayer::new(&mut ctx, &id) {
                    Ok(c) => screen = Screen::Cutscene(Box::new(c)),
                    Err(e) => {
                        eprintln!("cutscene {id}: {e}");
                        if let Some(s) = ctx.campaign.take() {
                            screen = Screen::Strategy(s);
                        }
                    }
                }
            }
            Next::Video { reference } => {
                // Keep the strategy screen while the video plays.
                let old = std::mem::replace(&mut screen, Screen::Launcher(launcher::Launcher::new(&ctx)));
                if let Screen::Strategy(s) = old {
                    ctx.campaign = Some(s);
                }
                ctx.music.stop(&ctx.sounds);
                match video::VideoPlayer::open(&ctx.content, &reference, 0).await {
                    Ok(v) => screen = Screen::Video(Box::new(v)),
                    Err(e) => {
                        eprintln!("video {reference}: {e}");
                        if let Some(s) = ctx.campaign.take() {
                            screen = Screen::Strategy(s);
                        }
                    }
                }
            }
            Next::CampaignBattle { mission, ship, loadout, stances, stand_in, carry } => {
                // Keep the strategy screen (and its campaign) while the battle is flown.
                let old = std::mem::replace(&mut screen, Screen::Launcher(launcher::Launcher::new(&ctx)));
                if let Screen::Strategy(s) = old {
                    ctx.campaign = Some(s);
                }
                loading::show(&ctx, &mission).await;
                let started = strategy::mission_of(&ctx.content.rules, &mission, stand_in.as_ref(), &carry)
                    .and_then(|m| flight::FlightSession::start_mission_def(&mut ctx, m, ship.as_deref()));
                let CampaignCarry { pilot, month, condition, fits, .. } = *carry;
                match started {
                    Ok(mut f) => {
                        f.campaign_battle = true;
                        f.apply_loadout(&loadout);
                        flight::apply_stances(&mut f.world, f.player, &stances);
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
                        screen = Screen::Flight(Box::new(f));
                    }
                    Err(e) => {
                        // The battle cannot be flown: count it as broken off.
                        eprintln!("error: {e}");
                        ctx.battle_report =
                            Some(strategy::BattleReport { result: "retreat".into(), ..Default::default() });
                        if let Some(mut s) = ctx.campaign.take() {
                            if let Some(r) = ctx.battle_report.take() {
                                s.battle_done(&ctx, r);
                            }
                            screen = Screen::Strategy(s);
                        }
                    }
                }
            }
            Next::Fly { .. } | Next::Mission { .. } | Next::Simulate { .. } => {
                match &next {
                    Next::Mission { mission, .. } => loading::show(&ctx, mission).await,
                    Next::Simulate { mission, .. } => loading::show(&ctx, &mission.id).await,
                    _ => {}
                }
                let started = match &next {
                    Next::Simulate { mission, ship } => {
                        flight::FlightSession::start_custom(&mut ctx, (**mission).clone(), ship.as_deref())
                    }
                    Next::Mission { mission, ship } => {
                        flight::FlightSession::start_mission(&mut ctx, mission, ship.as_deref())
                    }
                    Next::Fly { scenario, ship } => flight::FlightSession::start(&mut ctx, scenario, ship.as_deref()),
                    _ => unreachable!("matched above"),
                };
                match started {
                    Ok(s) => screen = Screen::Flight(Box::new(s)),
                    Err(e) => {
                        eprintln!("error: {e}");
                        let mut l = launcher::Launcher::new(&ctx);
                        l.error = Some(e);
                        screen = Screen::Launcher(l);
                    }
                }
            }
        }
        frame_count += 1;
        if let Some(path) = &options.screenshot {
            if frame_count >= options.frames.unwrap_or(120) {
                match save_screenshot(path) {
                    Ok(()) => eprintln!("screenshot saved to {}", path.display()),
                    Err(e) => eprintln!("screenshot failed: {e}"),
                }
                break;
            }
        }
        next_frame().await;
    }
}
