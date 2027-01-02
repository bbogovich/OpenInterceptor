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
pub mod editor;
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
pub mod reportbox;
pub mod saves;
pub mod side_box;
pub mod simulator;
mod startup;
pub mod strategy;
pub mod test_flight;
pub mod text;
mod transitions;
pub mod ui;
mod update;
pub mod video;
pub mod view3d;
pub mod viewer;
pub mod widgets;
pub mod workshop;

use crate::audio::SoundBank;
use crate::cli::Options;
use crate::content::Content;
use crate::formats::ini::Ini;
use crate::hud::glyphs::draw_text;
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
    /// While a test flight of the mission editor is flown: the game's content and the
    /// editor, which wait underneath ([`test_flight`]).
    testing: Option<Box<test_flight::Under>>,
}

/// What a campaign battle starts with besides its mission and craft.
#[derive(Debug, Clone, PartialEq, Default)]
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
    pub size: Option<crate::campaign::aliens::RaidSize>,
    /// What an earlier battle left of these raiders: classes and hulls.
    pub band: Option<Vec<crate::campaign::pursuit::Survivor>>,
    /// The capital ship under attack, and those that join the battle as escorts.
    pub attacked: Option<crate::content::mission::ShipInBattle>,
    pub escorts: Vec<crate::content::mission::ShipInBattle>,
    /// The other craft of the squadron, which fly as the player's wingmen.
    pub squadron: Vec<flight::Mate>,
    /// The grapplers that come along.
    pub grapplers: Vec<flight::Tug>,
    pub hulk: Option<HulkCarry>,
    /// The seed the briefing settled the mission's numbers with ([`crate::content::mission::MissionDef::settled`]);
    /// `None`: the battle throws its own dice.
    pub roll: Option<u64>,
    /// The battle's names (`system`, `base`, `corporation` …) for the mission's texts.
    pub names: Vec<(String, String)>,
    /// Somebody who comes to help (`relations.allies`), drawn when the battle is briefed.
    pub help: Option<crate::content::mission::Reinforcement>,
}

/// The ship adrift that a battle is the race for (`hulks:`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HulkCarry {
    /// The hull she has left, 0 to 1.
    pub hull: f32,
    /// A transport has come along that can repair her.
    pub rescue: bool,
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
    /// The mods or the packs (from the options).
    Workshop(workshop::Tab),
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
        /// (Boxed: it is large, and most screens never ask for a battle.)
        stand_in: Option<Box<crate::content::mission::StandIn>>,
        /// What the campaign carries into the battle: the pilot, the month, the damage.
        /// Boxed: it would make every `Next` as big as this variant.
        carry: Box<CampaignCarry>,
    },
    /// Fly a simulator mission: a modified copy of a mission (see `simulator::apply`).
    Simulate {
        mission: Box<crate::content::mission::MissionDef>,
        ship: Option<String>,
    },
    /// Fly the mission that is open in the mission editor.
    TestFlight(Box<test_flight::Request>),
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
    Workshop(Box<workshop::Workshop>),
    Flight(Box<flight::FlightSession>),
}

/// Loads bindings from the user's `bindings.yaml` — or, once, from a `bindings.ini` of an
/// earlier build — creating the file with the defaults the first time so players have a
/// file to edit.
fn load_bindings() -> Bindings {
    let Some(dir) = crate::cli::user_data_dir() else { return Bindings::default() };
    match std::fs::read_to_string(dir.join("bindings.yaml")) {
        Ok(text) => {
            return crate::formats::yaml::parse(&text).map(|doc| Bindings::from_yaml(&doc)).unwrap_or_else(|e| {
                eprintln!("bindings.yaml: {e}; using the default controls");
                Bindings::default()
            });
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        // It is there, but cannot be read: it must not be replaced.
        Err(e) => {
            eprintln!("bindings.yaml: {e}; using the default controls");
            return Bindings::default();
        }
    }
    let b = match std::fs::read(dir.join("bindings.ini")) {
        Ok(bytes) => {
            let mut b = Bindings::from_ini(&Ini::parse_bytes(&bytes));
            b.modernise(); // such a file is older than today's default keys
            b
        }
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
    crate::settings::keep_broken(&path)?;
    crate::settings::write_whole(&path, b.to_yaml_text().as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// The folder of the player's joystick profiles, in the user data folder.
const PROFILES: &str = "controllers";

/// The profile of a joystick: the player's own file for its model, over the built-in one.
fn load_profile(info: &crate::input::stick::StickInfo) -> crate::input::stick::Profile {
    use crate::input::stick::Profile;
    let base = Profile::built_in(info);
    let Some(dir) = crate::cli::user_data_dir() else { return base };
    let path = dir.join(PROFILES).join(info.model.file_name());
    let Ok(text) = std::fs::read_to_string(&path) else { return base };
    match crate::formats::yaml::parse(&text) {
        Ok(doc) => Profile::from_yaml(&doc, &base),
        Err(e) => {
            eprintln!("{}: {e}; using this joystick's default controls", path.display());
            base
        }
    }
}

/// Saves a joystick's profile, returning the file written.
pub fn save_profile(p: &crate::input::stick::Profile) -> Result<std::path::PathBuf, String> {
    let dir = crate::cli::user_data_dir().ok_or("no user data folder on this system")?.join(PROFILES);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(p.model.file_name());
    crate::settings::keep_broken(&path)?;
    crate::settings::write_whole(&path, p.to_yaml_text().as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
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
    // What was held when the last battle ended is not held in the next.
    ctx.remote = Default::default();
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

/// Whether the player chose the single-screen layout for the campaign that is loaded. (Only a
/// choice where the campaign has screens of its own.)
pub fn single_screen(ctx: &AppContext) -> bool {
    let (Some(dir), Some(id)) = (crate::cli::user_data_dir(), &ctx.content.campaign) else { return false };
    crate::settings::Settings::load(&dir).single_screen.contains(id)
}

/// Remembers the layout chosen for the campaign that is loaded.
pub fn remember_layout(ctx: &AppContext, single: bool) {
    let (Some(dir), Some(id)) = (crate::cli::user_data_dir(), &ctx.content.campaign) else { return };
    let mut s = crate::settings::Settings::load(&dir);
    s.single_screen.retain(|c| c != id);
    if single {
        s.single_screen.push(id.clone());
    }
    if let Err(e) = s.save(&dir) {
        eprintln!("settings not saved: {e}");
    }
}

/// Whether the player asked to skip a film or cutscene this frame: Esc, Enter, a
/// click, or a gamepad's Start, A or B.
pub fn skip_pressed(ctx: &mut AppContext) -> bool {
    use crate::input::gamepad::Button;
    let raw = ctx.devices.read(&mut ctx.bindings);
    let pad = |b| raw.pad_pressed(b);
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
    match crate::remote::server::ConsoleServer::start(port, crate::remote::server::random_seed()) {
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
    let mut ctx = match startup::create_context(&options).await {
        Ok(c) => c,
        Err(e) => return error_screen(&e).await,
    };
    let mut screen = startup::first_screen(&mut ctx, &options).await;
    let mut frame_count: u32 = 0;
    // Where the controls screen returns: the main menu, or the launcher it was opened from.
    let mut controls_from_menu = false;
    // Whether the system's pointer shows. Only changes are passed on: macOS counts the calls.
    let mut system_pointer = true;
    loop {
        // Screens without music of their own are silent.
        if !matches!(screen, Screen::Flight(_) | Screen::Strategy(_) | Screen::Menu(_) | Screen::Cutscene(_)) {
            ctx.music.stop(&ctx.sounds);
        }
        let next = update::frame(&mut ctx, &mut screen, controls_from_menu).await;
        if matches!(next, Next::Quit) {
            break;
        }
        transitions::switch(&mut ctx, &options, &mut screen, &mut controls_from_menu, next).await;
        // A battle has no pointer (`FlightSession::has_pointer`); elsewhere it is the skin's own,
        // drawn over everything, or the system's. (A screenshot has it with `--hover` only.)
        let hidden = matches!(&screen, Screen::Flight(f) if !f.has_pointer());
        let own = ctx.ui.has_pointer();
        if system_pointer != !(hidden || own) {
            system_pointer = !system_pointer;
            show_mouse(system_pointer);
        }
        if own && !hidden {
            match (options.screenshot.is_some(), options.hover) {
                (true, None) => {}
                (true, Some(at)) => ctx.ui.draw_pointer(Vec2::from(at) * screen_height() / 480.0),
                (false, _) => ctx.ui.draw_pointer(mouse_position().into()),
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
