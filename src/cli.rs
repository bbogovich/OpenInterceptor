//! # Command-line options
//!
//! Parsed by hand: the options are few, and a hand-written parser is ~80 lines that a
//! beginner can read, versus a dependency with its own macro language. The parser is a
//! pure function from a list of strings to [`Options`], so it is unit-tested.

use crate::content::ContentConfig;
use crate::settings::{resolve_original, Settings};
use std::path::{Path, PathBuf};

/// The text `--help` prints.
pub const USAGE: &str = "\
OpenInterceptor — moddable space-combat engine

USAGE:
    openinterceptor [OPTIONS]

OPTIONS:
    --data <PATH>       The X-COM: Interceptor CD or install folder. Without it:
                        OPENINTERCEPTOR_DATA, then settings.yaml paths.original, then
                        <user data>/original, then resources/xcom (an installed copy)
                        or resources/xcom-cd (a CD copy) in a development checkout.
                        If none is found, only original-free packs load.
    --mods <DIR>        Folder of user mods (default: the user data folder's mods/)
    --packs <DIR>       Folder of built-in packs (default: packs/ next to the program)
    --no-original       Ignore the original data even if available
    --difficulty <ID>   Play at this difficulty level (a level id of the campaign)
    --language <CODE>   Text language: the packs' text/<CODE>/ folders (default en)
    --campaign <ID>     Load this campaign (default: the last one chosen, else
                        interceptor when the data is available, else default)
    --scenario <ID>     Start this scenario directly, skipping the launcher
    --mission <ID>      Start this mission directly, skipping the launcher
    --strategy          Start a new campaign's strategy layer directly
    --chapter <N>       With --strategy: play the new campaign forward to story chapter N
    --screen <ID>       With --strategy: open this strategy screen (screens.<id>);
                        <briefing screen>:<MISSION> previews that mission's briefing
    --notice <TEXT>     With --strategy: show TEXT in a prompt at start (to try the
                        skin's dialog look); KIND|TEXT for a notice of a kind, as
                        research_complete|TEXT
    --hover <X,Y>       With --strategy: the map's labels act as if the cursor were at
                        X,Y of the screen set's design space (for screenshots)
    --click <X,Y;X,Y>   (Testbed) On the menu, simulator and strategy screens: click at
                        these points of the screen's design space, one after another
                        (12 frames each)
    --keys <K,K>        With --strategy (testbed): press these keys one after another
                        (12 frames each): up, down, left, right, tab, backtab, enter,
                        escape, pageup, pagedown, traffic, lookup
    --map-level <N>     With --strategy (testbed): open the CSD at zoom level N (2: the
                        picture of the nearest star that has one; for screenshots)
    --map-box <BOX>     With --strategy (testbed): open a box of the map: alert, orders,
                        arrival, object or new_base
    --radio <WHAT>      (Testbed) Start a battle with the radio menu open: recipient, orders
                        or taunts; or with a taunt called out: taunt
    --map-demo          With --strategy (testbed): put the rival's first base and
                        outpost next to yours, reveal them, send a freighter with a
                        purchase and start an off-screen battle nearby (screenshots)
    --seed <N>          With --strategy or --strategy-soak (testbed): the new campaign's random seed, for
                        the same galaxy each time (default: from the clock)
    --battle-result <R> (Testbed) End every campaign battle a second after it starts with
                        this result: win, lose, draw, killed or retreat
    --credits           Show the campaign's credits roll
    --cutscene <ID>     Play a cutscene of the campaign
    --cutscene-at <S>   With --cutscene (testbed): start S seconds into it
    --video <REF>       Play a video (original:<file>.smk or a pack path) and quit to the launcher
    --strategy-soak <D> Play the strategy layer automatically for D days and report
    --soak-fleet <N>    With --strategy-soak: keep N craft, buying one while fewer are
                        flying or on order (default: the campaign's starting craft)
    --soak-assault      With --strategy-soak: attack the rival's nearest outpost (else
                        base) every 10 days with the free craft
    --soak-capture      With --strategy-soak: count a won battle's first destroyed
                        ship of each class a topic needs captured as captured (test
                        tooling: the game itself never does this)
    --console           Serve the tablet control console even if it is switched off in the
                        settings (console.disabled)
    --console-port <N>  Its port (default 8765; settings: console.port)
    --ship <ID>         Player ship for --scenario when the scenario lets you choose
    --press <A,A>       With --scenario (testbed): carry out these targeting or wingman
                        actions at the start, by their names in bindings.yaml
    --view <VIEW>       Start view for --scenario: cockpit, forward, left, right,
                        rear-left, rear-right, chase, chase-manual
    --model <NAME>      Open the model viewer on this model: a ship class id or an
                        original mesh name (for example XBASE7)
    --screenshot <PNG>  Render the starting screen (with --scenario or --model) for
                        --frames frames (default 120), save it as a PNG and exit
    --frames <N>        Frames to run before --screenshot
    --soak <SCENARIO>   Play a scenario without a window for --seconds (default 60) and
                        report what happened to the player (balance testing); the
                        player is --soak-pilot passive (default), ai or idle
    --seconds <N>       Length of a --soak run
    --soak-pilot <P>    passive, ai, idle or lead (an AI pilot who picks targets as a player would)
    --soak-wing <N>     With --soak on a mission: N more craft of the player's class fly along,
                        as a campaign's squadron does
    --soak-log <N>      With --soak on a mission: print the state of its roles every N
                        seconds
    --soak-rating <N>   With --soak on a mission: how hard the enemies try (escalation:), as in
                        a campaign with that rating; without it the mission is as written
    --soak-topics <A,B> With --soak on a mission: topics the player has researched
    --soak-tech <N>     With --soak on a mission: the rival's tech level (default 1)
    --soak-targets <A,B> With --soak on a mission and --soak-pilot lead: the roles the squadron goes
                        for, the most important first
    --soak-fit <A,B>    With --soak on a mission: items every craft of the squadron is fitted with,
                        e.g. heat_ray,heat_ray,deflector_screen,steel_plating
    --write-schemas <DIR>  Write JSON Schema files for the mod file types (pack.yaml,
                        rules, scenarios) for editor completion and checking, then exit
    --balance           Print each class's toughness and kill times for the playable ships
    --check             Validate all content without opening a window, then exit
    --json              With --check: print the findings as JSON
    --hints             With --check: list unused definitions too
    --addon <ID>        With --check: only what is wrong in this pack's own files
    --extract <DIR>     Convert the original data to OBJ/PNG/WAV at override paths
                        (personal modding use only), then exit
    --list              List packs, playable ships and scenarios, then exit
    --background        Run out of sight and silent, for scripted screenshots: the window does
                        not appear or take the keyboard (macOS; implies --windowed)
    --windowed          Start in a window instead of full screen (default)
    --fullscreen        Start full screen
    --help              Show this help
";

/// Everything the command line can ask for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    pub data: Option<PathBuf>,
    pub mods: Option<PathBuf>,
    pub packs: Option<PathBuf>,
    pub no_original: bool,
    pub campaign: Option<String>,
    pub difficulty: Option<String>,
    pub language: Option<String>,
    /// `--console`: serve the tablet control console even if the settings switch it off.
    pub console: bool,
    pub console_port: Option<u16>,
    pub scenario: Option<String>,
    pub mission: Option<String>,
    /// `--strategy`: open a new campaign's strategy screen directly.
    pub strategy: bool,
    /// `--credits`: open on the credits roll.
    pub credits: bool,
    /// `--chapter <n>`: with `--strategy`, start at this story chapter.
    pub chapter: Option<usize>,
    /// `--screen <id>`: with `--strategy`, open this screen of the campaign's set.
    pub screen: Option<String>,
    /// `--notice <text>`: with `--strategy`, a prompt shown at start (testbed).
    pub notice: Option<String>,
    /// `--hover <x,y>`: with `--strategy`, where the map's labels think the cursor is.
    pub hover: Option<[f32; 2]>,
    /// `--click <x,y;x,y>`: clicks played by themselves on the menu, simulator and strategy
    /// screens (testbed).
    pub clicks: Vec<[f32; 2]>,
    /// `--keys <name,name>`: keys played by themselves on the strategy screens (testbed).
    pub keys: Vec<String>,
    /// `--map-box <box>`: a box of the strategy map, opened on a staged contact (testbed).
    pub map_box: Option<String>,
    /// `--map-demo`: the strategy map's objects staged near the base (testbed).
    pub map_demo: bool,
    /// `--battle-result <r>`: campaign battles end by themselves with this result (testbed).
    pub battle_result: Option<String>,
    /// `--radio <what>`: a battle starts with the radio menu open, or a taunt (testbed).
    pub radio: Option<String>,
    /// `--seed <n>`: the new campaign's, or the `--soak` battle's, random seed (testbed).
    pub seed: Option<u64>,
    /// `--map-level <n>`: the CSD's zoom level at start (testbed).
    pub map_level: Option<usize>,
    /// `--video <ref>`: play a video first.
    pub video: Option<String>,
    /// `--cutscene <id>`: play a cutscene first.
    pub cutscene: Option<String>,
    /// `--cutscene-at <seconds>`: and start it there.
    pub cutscene_at: Option<f32>,
    pub ship: Option<String>,
    pub view: Option<crate::input::View>,
    pub model: Option<String>,
    pub screenshot: Option<PathBuf>,
    pub write_schemas: Option<PathBuf>,
    pub soak: Option<String>,
    /// `--strategy-soak <days>`: play the campaign's strategy layer automatically.
    pub strategy_soak: Option<f64>,
    /// `--soak-fleet <n>`: the craft the strategy soak keeps.
    pub soak_fleet: Option<usize>,
    /// `--soak-capture`: the strategy soak counts kills of capturable classes as captures.
    pub soak_capture: bool,
    /// `--soak-assault`: the strategy soak attacks the rival's places.
    pub soak_assault: bool,
    pub seconds: Option<f32>,
    pub soak_pilot: Option<crate::soak::SoakPilot>,
    /// `--soak-wing <n>`: the squadron that flies along in a soaked mission.
    pub soak_wing: usize,
    /// `--soak-log <n>`: seconds between two lines on a soaked mission's roles.
    pub soak_log: Option<f32>,
    /// `--soak-rating`, `--soak-topics`, `--soak-tech`, `--soak-fit`: what a campaign would bring.
    pub soak_situation: crate::soak::Situation,
    pub frames: Option<u32>,
    /// `--press <action,…>`: targeting and wingman actions carried out as a battle starts.
    pub press: Vec<crate::input::Command>,
    pub check: bool,
    /// `--json`: `--check` writes its findings as JSON.
    pub json: bool,
    /// `--hints`: `--check` lists unused definitions too.
    pub hints: bool,
    /// `--addon <id>`: `--check` shows only the findings in this pack's files.
    pub addon: Option<String>,
    /// `--balance`: print the balance report and exit.
    pub balance: bool,
    pub extract: Option<PathBuf>,
    pub list: bool,
    pub fullscreen: bool,
    /// `--background`: the window stays out of sight and the game silent.
    pub background: bool,
    /// `--windowed` given: overrides the settings' full screen.
    pub windowed: bool,
    pub help: bool,
}

/// The names in a list with commas: `a, b` is `["a", "b"]`.
fn names(list: &str) -> Vec<String> {
    list.split(',').map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).collect()
}

/// Parses arguments (without the program name). `env_data` is the value of the
/// `OPENINTERCEPTOR_DATA` environment variable, passed in so tests control it.
pub fn parse(args: &[String], env_data: Option<String>) -> Result<Options, String> {
    let mut o = Options { data: env_data.filter(|s| !s.is_empty()).map(PathBuf::from), ..Default::default() };
    let mut it = args.iter();
    // `while let` keeps pulling items until the iterator is exhausted; options that
    // take a value pull the next item themselves.
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or(format!("{name} needs a value"));
        match a.as_str() {
            "--data" => o.data = Some(PathBuf::from(value("--data")?)),
            "--mods" => o.mods = Some(PathBuf::from(value("--mods")?)),
            "--packs" => o.packs = Some(PathBuf::from(value("--packs")?)),
            "--scenario" => o.scenario = Some(value("--scenario")?),
            "--mission" => o.mission = Some(value("--mission")?),
            "--strategy" => o.strategy = true,
            "--credits" => o.credits = true,
            "--screen" => o.screen = Some(value("--screen")?),
            "--notice" => o.notice = Some(value("--notice")?),
            "--map-box" => o.map_box = Some(value("--map-box")?),
            "--map-demo" => o.map_demo = true,
            "--battle-result" => {
                let v = value("--battle-result")?;
                if !["win", "lose", "draw", "killed", "retreat"].contains(&v.as_str()) {
                    return Err(format!("--battle-result: expected win, lose, draw, killed or retreat, not '{v}'"));
                }
                o.battle_result = Some(v);
            }
            "--seed" => {
                let v = value("--seed")?;
                o.seed = Some(v.parse().map_err(|_| format!("--seed: expected a whole number, not '{v}'"))?);
            }
            "--map-level" => {
                let v = value("--map-level")?;
                o.map_level = Some(v.parse().map_err(|_| format!("--map-level: expected a number, not '{v}'"))?);
            }
            "--radio" => {
                let v = value("--radio")?;
                if !["recipient", "orders", "taunts", "taunt"].contains(&v.as_str()) {
                    return Err(format!("--radio: expected recipient, orders, taunts or taunt, not '{v}'"));
                }
                o.radio = Some(v);
            }
            "--keys" => {
                let v = value("--keys")?;
                for key in v.split(',').map(|k| k.trim().to_lowercase()) {
                    if !crate::app::focus::Keys::NAMES.contains(&key.as_str()) {
                        let known = crate::app::focus::Keys::NAMES.join(", ");
                        return Err(format!("--keys: '{key}' is not one of {known}"));
                    }
                    o.keys.push(key);
                }
            }
            "--click" => {
                let v = value("--click")?;
                for point in v.split(';') {
                    let p: Vec<f32> = point.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    match p.as_slice() {
                        [x, y] => o.clicks.push([*x, *y]),
                        _ => return Err(format!("--click: expected X,Y;X,Y, not '{v}'")),
                    }
                }
            }
            "--hover" => {
                let v = value("--hover")?;
                let p: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                match p.as_slice() {
                    [x, y] => o.hover = Some([*x, *y]),
                    _ => return Err(format!("--hover: expected X,Y, not '{v}'")),
                }
            }
            "--chapter" => {
                o.chapter = Some(value("--chapter")?.parse().map_err(|_| "--chapter: expected a number".to_string())?)
            }
            "--video" => o.video = Some(value("--video")?),
            "--cutscene" => o.cutscene = Some(value("--cutscene")?),
            "--campaign" => o.campaign = Some(value("--campaign")?),
            "--difficulty" => o.difficulty = Some(value("--difficulty")?),
            "--language" => o.language = Some(value("--language")?),
            "--console" => o.console = true,
            "--console-port" => {
                let v = value("--console-port")?;
                o.console_port = Some(v.parse().map_err(|_| format!("--console-port needs a port number, not '{v}'"))?);
                o.console = true;
            }
            "--ship" => o.ship = Some(value("--ship")?),
            "--model" => o.model = Some(value("--model")?),
            "--screenshot" => o.screenshot = Some(PathBuf::from(value("--screenshot")?)),
            "--write-schemas" => o.write_schemas = Some(PathBuf::from(value("--write-schemas")?)),
            "--soak" => o.soak = Some(value("--soak")?),
            "--strategy-soak" => {
                o.strategy_soak =
                    Some(value("--strategy-soak")?.parse().map_err(|_| "--strategy-soak needs a number of days")?)
            }
            "--soak-fleet" => {
                o.soak_fleet = Some(value("--soak-fleet")?.parse().map_err(|_| "--soak-fleet needs a number of craft")?)
            }
            "--soak-capture" => o.soak_capture = true,
            "--soak-assault" => o.soak_assault = true,
            "--seconds" => {
                let v = value("--seconds")?;
                o.seconds = Some(v.parse().map_err(|_| format!("--seconds needs a number, not '{v}'"))?);
            }
            "--soak-wing" => {
                o.soak_wing = value("--soak-wing")?.parse().map_err(|_| "--soak-wing needs a number of craft")?
            }
            "--soak-rating" => {
                let n = value("--soak-rating")?.parse().map_err(|_| "--soak-rating needs a number")?;
                o.soak_situation.rating = Some(n);
            }
            "--soak-tech" => {
                o.soak_situation.tech = value("--soak-tech")?.parse().map_err(|_| "--soak-tech needs a number")?
            }
            "--soak-topics" => o.soak_situation.topics = names(&value("--soak-topics")?),
            "--soak-targets" => o.soak_situation.targets = names(&value("--soak-targets")?),
            "--soak-fit" => o.soak_situation.fit = names(&value("--soak-fit")?),
            "--soak-log" => {
                o.soak_log = Some(value("--soak-log")?.parse().map_err(|_| "--soak-log needs a number of seconds")?)
            }
            "--soak-pilot" => {
                let v = value("--soak-pilot")?;
                o.soak_pilot = Some(
                    crate::soak::SoakPilot::parse(&v)
                        .ok_or(format!("--soak-pilot is passive, ai, idle or lead, not '{v}'"))?,
                );
            }
            "--cutscene-at" => {
                let v = value("--cutscene-at")?;
                let at = v.parse::<f32>().ok().filter(|t| t.is_finite() && *t >= 0.0);
                o.cutscene_at = Some(at.ok_or(format!("--cutscene-at needs a number of seconds, not '{v}'"))?);
            }
            "--frames" => {
                let v = value("--frames")?;
                o.frames = Some(v.parse().map_err(|_| format!("--frames needs a number, not '{v}'"))?);
            }
            "--press" => {
                let v = value("--press")?;
                for name in v.split(',').map(str::trim) {
                    let c = crate::input::command_named(name);
                    o.press.push(c.ok_or(format!("--press: '{name}' is no one-press action of a battle"))?);
                }
            }
            "--view" => {
                let v = value("--view")?;
                o.view = Some(crate::input::View::parse(&v).ok_or(format!("unknown view '{v}'"))?);
            }
            "--no-original" => o.no_original = true,
            "--check" => o.check = true,
            "--json" => o.json = true,
            "--hints" => o.hints = true,
            "--addon" => o.addon = Some(value("--addon")?),
            "--balance" => o.balance = true,
            "--extract" => o.extract = Some(PathBuf::from(value("--extract")?)),
            "--list" => o.list = true,
            "--fullscreen" => o.fullscreen = true,
            "--background" => {
                o.background = true;
                o.windowed = true;
                o.fullscreen = false;
            }
            "--windowed" => {
                o.fullscreen = false;
                o.windowed = true;
            }
            "--help" | "-h" => o.help = true,
            other => return Err(format!("unknown option '{other}' (try --help)")),
        }
    }
    Ok(o)
}

/// The per-user data folder: `~/Library/Application Support/OpenInterceptor` on macOS,
/// `$XDG_DATA_HOME/openinterceptor` (or `~/.local/share/openinterceptor`) on Linux.
pub fn user_data_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    if cfg!(target_os = "macos") {
        Some(home.join("Library/Application Support/OpenInterceptor"))
    } else {
        let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
        Some(base.join("openinterceptor"))
    }
}

/// Finds the built-in `packs/` folder: the current folder, next to the program, inside a
/// macOS app bundle's `Resources`, or the source tree (for `cargo run`).
pub fn find_packs_dir(exe: Option<&Path>) -> Option<PathBuf> {
    find_dir("packs", exe)
}

/// Finds the `resources` folder (the default campaign; see [`content_dirs`]).
pub fn find_resources_dir(exe: Option<&Path>) -> Option<PathBuf> {
    find_dir("resources", exe)
}

/// The first existing `name` folder: in the working directory, next to the program,
/// in a macOS app's `Resources`, then in the development checkout. The result is
/// absolute (canonical where the system allows): a folder found relative to the working
/// directory must not change meaning later in the run (#144).
fn find_dir(name: &str, exe: Option<&Path>) -> Option<PathBuf> {
    find_dir_from(name, std::env::current_dir().ok().as_deref(), exe)
}

/// [`find_dir`] with the working directory given (for tests).
fn find_dir_from(name: &str, cwd: Option<&Path>, exe: Option<&Path>) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = cwd.map(|d| d.join(name)).into_iter().collect();
    if let Some(dir) = exe.and_then(Path::parent) {
        candidates.push(dir.join(name));
        candidates.push(dir.join("../Resources").join(name));
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(name));
    let found = candidates.into_iter().find(|p| p.is_dir())?;
    Some(found.canonicalize().unwrap_or(found))
}

/// Where packs are loaded from, in order: `resources/` (what ships with the game: the
/// default campaign in `resources/default`) then `packs/` (bundled mods such as
/// `interceptor`). `--packs` replaces the second. Later packs override earlier ones, so
/// mods override resources.
pub fn content_dirs(resources: Option<PathBuf>, packs: Option<PathBuf>) -> Vec<PathBuf> {
    resources.into_iter().chain(packs).collect()
}

impl Options {
    /// Turns options into the content layer's configuration.
    pub fn content_config(&self) -> ContentConfig {
        let exe = std::env::current_exe().ok();
        let user = user_data_dir();
        let settings = user.as_deref().map(Settings::load).unwrap_or_default();
        // `--data` (or the environment variable, already merged into `data`) wins;
        // otherwise settings.yaml, <user data>/original, then a development checkout.
        let dev_tree = Path::new(env!("CARGO_MANIFEST_DIR"));
        let original = resolve_original(self.data.as_deref(), None, &settings, user.as_deref(), Some(dev_tree));
        ContentConfig {
            pack_dirs: content_dirs(
                find_resources_dir(exe.as_deref()),
                self.packs.clone().or_else(|| find_packs_dir(exe.as_deref())),
            ),
            mods_dir: self.mods.clone().or(settings.mods.clone()).or_else(|| user.map(|d| d.join("mods"))),
            original: original.map(|(p, _)| p),
            no_original: self.no_original,
            disabled: settings.disabled_packs,
            // The remembered difficulty belongs to the remembered campaign: it is used only
            // when that campaign is the one being loaded (levels differ between campaigns).
            difficulty: self.difficulty.clone().or_else(|| {
                let same = self.campaign.is_none() || self.campaign == settings.campaign;
                settings.difficulty.clone().filter(|_| same)
            }),
            language: self.language.clone().or(settings.language.clone()),
            campaign: self.campaign.clone().or(settings.campaign),
            overlay: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn parses_every_option() {
        let o = parse(
            &args("--data /cd --mods m --packs p --no-original --scenario s --ship x --check --json --hints --addon a --list --fullscreen --campaign c"),
            None,
        )
        .unwrap();
        assert_eq!(o.data, Some(PathBuf::from("/cd")));
        assert_eq!(o.mods, Some(PathBuf::from("m")));
        assert_eq!(o.packs, Some(PathBuf::from("p")));
        assert!(o.no_original && o.check && o.list && o.fullscreen);
        assert!(o.json && o.hints);
        assert_eq!(o.addon.as_deref(), Some("a"));
        assert_eq!((o.scenario.as_deref(), o.ship.as_deref()), (Some("s"), Some("x")));
        assert_eq!(o.campaign.as_deref(), Some("c"));
        let shot = parse(&args("--screenshot a.png --frames 30"), None).unwrap();
        assert_eq!((shot.screenshot, shot.frames), (Some(PathBuf::from("a.png")), Some(30)));
        assert_eq!(parse(&args("--strategy --notice hello"), None).unwrap().notice.as_deref(), Some("hello"));
        assert_eq!(parse(&args("--strategy --hover 120,200"), None).unwrap().hover, Some([120.0, 200.0]));
        assert!(parse(&args("--hover x"), None).is_err());
        assert_eq!(parse(&args("--strategy --click 1,2;3,4"), None).unwrap().clicks, [[1.0, 2.0], [3.0, 4.0]]);
        assert!(parse(&args("--click 1,2;x"), None).is_err());
        assert_eq!(parse(&args("--strategy --keys down,Enter"), None).unwrap().keys, ["down", "enter"]);
        assert!(parse(&args("--keys jump"), None).is_err());
        assert_eq!(parse(&args("--press next_target,mark_target"), None).unwrap().press.len(), 2);
        assert!(parse(&args("--press pitch_up"), None).is_err());
        assert_eq!(parse(&args("--strategy --map-box alert"), None).unwrap().map_box.as_deref(), Some("alert"));
        assert!(parse(&args("--strategy --map-demo"), None).unwrap().map_demo);
        assert_eq!(parse(&args("--radio taunts"), None).unwrap().radio.as_deref(), Some("taunts"));
        assert!(parse(&args("--radio loud"), None).is_err());
        let o = parse(&args("--background"), None).unwrap();
        assert!(o.background && o.windowed && !o.fullscreen);
        assert_eq!(parse(&args("--strategy --seed 7"), None).unwrap().seed, Some(7));
        assert!(parse(&args("--strategy --seed x"), None).is_err());
        assert_eq!(parse(&args("--battle-result lose"), None).unwrap().battle_result.as_deref(), Some("lose"));
        assert!(parse(&args("--battle-result nothing"), None).is_err());
        assert_eq!(parse(&args("--strategy --map-level 2"), None).unwrap().map_level, Some(2));
        assert!(parse(&args("--strategy --map-level x"), None).is_err());
        let o = parse(&args("--cutscene a --cutscene-at 12.5"), None).unwrap();
        assert_eq!((o.cutscene.as_deref(), o.cutscene_at), (Some("a"), Some(12.5)));
        assert!(parse(&args("--cutscene a --cutscene-at soon"), None).is_err());
        assert!(parse(&args("--frames many"), None).is_err());
        assert!(parse(&args("--help"), None).unwrap().help);
        assert!(!parse(&args("--fullscreen --windowed"), None).unwrap().fullscreen);
    }

    #[test]
    fn environment_supplies_data_and_flags_override_it() {
        assert_eq!(parse(&[], Some("/env".into())).unwrap().data, Some(PathBuf::from("/env")));
        assert_eq!(parse(&[], Some(String::new())).unwrap().data, None);
        assert_eq!(parse(&args("--data /flag"), Some("/env".into())).unwrap().data, Some(PathBuf::from("/flag")));
    }

    #[test]
    fn errors_for_unknown_or_incomplete_options() {
        assert!(parse(&args("--bogus"), None).unwrap_err().contains("unknown option"));
        assert!(parse(&args("--data"), None).unwrap_err().contains("needs a value"));
        assert!(parse(&args("--view sideways"), None).unwrap_err().contains("unknown view"));
        assert_eq!(parse(&args("--extract out"), None).unwrap().extract, Some(PathBuf::from("out")));
        assert_eq!(parse(&args("--view chase"), None).unwrap().view, Some(crate::input::View::Chase));
        assert_eq!(parse(&args("--model XBASE7"), None).unwrap().model.as_deref(), Some("XBASE7"));
    }

    #[test]
    fn folders_are_found_in_an_app_bundle_whatever_the_working_directory() {
        // A fake bundle: Contents/MacOS/openinterceptor and Contents/Resources/{packs,resources}.
        let root = std::env::temp_dir().join(format!("oi-bundle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let contents = root.join("Test.app/Contents");
        for d in ["MacOS", "Resources/packs", "Resources/resources"] {
            std::fs::create_dir_all(contents.join(d)).unwrap();
        }
        let exe = contents.join("MacOS/openinterceptor");
        let elsewhere = root.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        for cwd in [Some(elsewhere.as_path()), Some(Path::new("/")), None] {
            let packs = find_dir_from("packs", cwd, Some(&exe)).unwrap();
            assert!(packs.is_absolute(), "{packs:?}");
            assert_eq!(packs, contents.join("Resources/packs").canonicalize().unwrap());
            let res = find_dir_from("resources", cwd, Some(&exe)).unwrap();
            assert_eq!(res, contents.join("Resources/resources").canonicalize().unwrap());
        }
        // A folder in the working directory wins, and comes back absolute.
        std::fs::create_dir_all(elsewhere.join("packs")).unwrap();
        let p = find_dir_from("packs", Some(&elsewhere), Some(&exe)).unwrap();
        assert_eq!(p, elsewhere.join("packs").canonicalize().unwrap());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn content_dirs_are_resources_then_packs() {
        assert!(find_packs_dir(None).is_some());
        let resources = find_resources_dir(None).expect("the checkout has resources/");
        assert!(resources.join("default/pack.yaml").is_file(), "the default campaign lives in resources/default");
        let cfg = parse(&args("--packs /x"), None).unwrap().content_config();
        assert_eq!(cfg.pack_dirs, vec![resources, PathBuf::from("/x")], "--packs replaces only the mods folder");
        assert!(cfg.pack_dirs[0].is_absolute());
        assert!(user_data_dir().is_some());
    }
}
