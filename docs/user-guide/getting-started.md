# Getting started

## What you need

- **Rust** 1.86 or newer (`rustup`, stable). The project is checked with 1.99.
- **macOS** 11+ (Apple silicon) with the Xcode command line tools, or **Linux** with X11
  (Wayland through XWayland) and OpenGL 3. On Debian/Ubuntu install
  `libasound2-dev libx11-dev libxi-dev libgl1-mesa-dev` first.
- Nothing else for the default campaign: everything the game ships is in the repository, in
  editable formats. Original data is optional: to play the `interceptor` campaign you need
  your own *X-COM: Interceptor*, an installed copy or the CD.

## Build

```sh
git clone https://github.com/bbogovich/OpenInterceptor.git
cd OpenInterceptor
cargo build --release
```

## Folder layout

| Folder | Holds | In Git |
|---|---|---|
| `resources/default/` | The default campaign, *Perils of the Void*: everything the game ships, in editable formats (YAML, OBJ, PNG, WAV) | yes |
| `resources/xcom/` | Your installed copy of *X-COM: Interceptor* (optional; tried first) | no, git-ignored |
| `resources/xcom-cd/` | A copy of your *X-COM: Interceptor* CD (optional) | no, git-ignored |
| `resources/xcom-gog/` | A folder for the unpacked GOG release; name its `app` folder with `--data resources/xcom-gog/app` (optional) | no, git-ignored |
| `packs/` | Bundled mods, such as `interceptor` (which needs your original data). Mods override resources | yes |
| `<user data folder>/mods/` | Your own mods (`--mods` or `settings.yaml` `paths.mods` moves it) | no |

Content is loaded from `resources/` first, then `packs/`, then your mods; a later pack
overrides an earlier one. `--packs DIR` replaces only the bundled-mods folder.

## Put your original data in place (optional)

Most players will play the default campaign and can skip this. If you own *X-COM:
Interceptor*, copy **an installed copy** of the game to `resources/xcom/` in your checkout, or
**the CD contents** (the folder with `Resources/`, `ProgramFiles/` and `Animations/`) to
`resources/xcom-cd/`. If your copy has the CD audio tracks extracted, put them in a
`CD Audio/` folder inside it. Both folders are git-ignored, and each counts only once it
holds files.

You rarely need `--data`: the engine looks, in order, at `--data`, the
`OPENINTERCEPTOR_DATA` variable, `settings.yaml` `paths: {original: …}` in the user data folder,
`<user data folder>/original`, then `resources/xcom/` and finally `resources/xcom-cd/` in the
development checkout ([Settings and data discovery](../implementation/architecture/settings.md)).
An installed app keeps your original data (or a copy of it), `settings.yaml`, `bindings.yaml`
and `mods/` in the user data folder (a `settings.ini` or `bindings.ini` from an earlier build
is read once and replaced by the YAML file).

## Build the macOS app

```sh
python3 tools/build_bundle.py            # dist/OpenInterceptor-<version>.app
```

The app contains the engine, `resources/default` and the bundled mods in `packs/`, never
original data. The script points `settings.yaml` at `resources/xcom/` (else
`resources/xcom-cd/`, or `--data PATH`); `--install-data` clones that data into the user data
folder instead, as a real install would. Open the app from Finder. See
[Packaging](../implementation/build/packaging.md).

## Run

```sh
# The main menu of the chosen campaign (the original data is found automatically); a
# campaign without a strategy layer opens on the testbed launcher instead:
target/release/openinterceptor

# Only original-free packs (the default campaign, your own mods):
target/release/openinterceptor --no-original

# Choose the campaign (default: the last one chosen in the launcher, else interceptor
# when original data is found, else default):
target/release/openinterceptor --campaign default

# ... at a chosen difficulty level:
target/release/openinterceptor --campaign default --difficulty space_ace

# Open a new campaign's strategy screen directly (a campaign with a strategy layer):
target/release/openinterceptor --no-original --strategy

# Go straight to one mission (or scenario) with one ship:
target/release/openinterceptor --no-original --mission defend_station --ship comet

# How long each playable ship needs to destroy each class (shields, armour, hull, dps):
target/release/openinterceptor --no-original --balance --difficulty captain

# Play a mission headless with the AI pilot and print the result:
target/release/openinterceptor --no-original --soak defend_station --soak-pilot ai --seconds 400

# Go straight to one scenario with one ship:
target/release/openinterceptor --data resources/xcom --scenario flight-test --ship lightning

# ... and start in the chase view:
target/release/openinterceptor --data resources/xcom --scenario flight-test --ship firestar --view chase

# Serve the tablet control console on another port (it is on by default; the options show its address):
target/release/openinterceptor --console-port 9000

# Headless validation of every campaign, pack, model and texture; list what loaded:
target/release/openinterceptor --check
target/release/openinterceptor --list

# Render a scenario's starting screen to a PNG and exit:
target/release/openinterceptor --no-original --scenario rocket-vs-saucer --ship comet --screenshot shot.png

# Open the model viewer on one model (ship id or original mesh name):
target/release/openinterceptor --model XBASE7

# Convert the original data to OBJ/PNG/WAV for modding (personal use only):
target/release/openinterceptor --extract ~/interceptor-extracted

# The quality gate (tests, build, checks):
scripts/check.sh
```

### Command-line options

| Option | Meaning |
|---|---|
| `--data <PATH>` | Your original data: an installed *Interceptor* or the CD. Without it: `OPENINTERCEPTOR_DATA`, then `settings.yaml`, then `<user data>/original`, then `resources/xcom` (installed copy) and `resources/xcom-cd` (CD copy) in a checkout. |
| `--mods <DIR>` | Folder of user mods (default: `settings.yaml` `paths: {mods: …}`, else `mods/` in the user data folder). |
| `--packs <DIR>` | Folder of bundled mods (default: `packs/` next to the program, or the source tree). It replaces only that folder: `resources/` (the default campaign) is always loaded first. |
| `--console` | Serve the [tablet control console](console.md) even if the settings switch it off (`console.disabled`). |
| `--console-port <N>` | The console's port (default 8765; settings: `console.port`); implies `--console`. |
| `--no-original` | Ignore the original data even if available. |
| `--campaign <ID>` | Load this campaign (default: the last one chosen in the launcher, else `interceptor` when the data is available, else `default`). |
| `--difficulty <ID>` | Play at this difficulty level, a level id of the campaign (default: the last one chosen, else the campaign's `default_difficulty`). |
| `--scenario <ID>` | Start this scenario, skipping the launcher. |
| `--mission <ID>` | Start this mission, skipping the launcher ([Missions](../modding/missions.md)). |
| `--strategy` | Start a new campaign on the strategy screen, skipping the launcher (app 0.7.1; [Campaign](campaign.md)). Without a strategy layer the launcher opens. The campaign's intro cutscene or film is not played this way. |
| `--chapter <N>` | With `--strategy`: play the new campaign forward by itself until just before chapter *N* of its story (its first arc's step *N*; at most 1500 days; before app 0.22.114 it could overshoot), which then comes within hours, then open the strategy screen there (app 0.16.13; [Campaign › Testbed cheats and tools](campaign.md#testbed-cheats-and-tools)). Ignored without `--strategy` (since app 0.16.15 it says so on standard error). Since app 0.22.21 `--screen`, `--notice` and `--hover` apply to it too. |
| `--screen <ID>` | With `--strategy`: open this screen of the campaign's [screen set](../modding/screens.md#screen-sets-app-0170) over its first screen (app 0.17.1). Ignored for a campaign without a set and with `--chapter`. Since app 0.22.46 `--screen testbed` opens the testbed's single-screen layout (as Ctrl+T). |
| `--click <X,Y;X,Y>` | On the menu, simulator and strategy screens (testbed): clicks at these points of the screen's design space, one after another, 12 frames each; they wait while another screen (a battle, a film) is open. With `--screenshot` and `--frames` (24 + 12 for each click) it shows what a control does. Only the strategy screens until app 0.22.63. |
| `--keys <K,K>` | On the strategy screens (testbed, app 0.22.65): these keys pressed one after another, 12 frames each: `up`, `down`, `left`, `right`, `tab`, `backtab`, `enter`, `escape`, `pageup`, `pagedown`. The real keyboard and mouse are ignored meanwhile, so do not use it with `--click`. |
| `--hover <X,Y>` | With `--strategy`: the map's hover labels act as if the cursor were at X,Y of the screen's design space (for screenshots). |
| `--map-level <N>` | With `--strategy` (testbed): open the CSD at zoom level N; at 2, the picture of the star nearest your first base (app 0.22.47). |
| `--battle-result <R>` | (Testbed) Every campaign battle ends a second after it starts with this result: `win`, `lose`, `draw`, `killed` or `retreat`. With `--click` it plays the way from the map through the briefing and the battle to the debriefing (app 0.22.64). |
| `--seed <N>` | With `--strategy` (testbed): the new campaign's random seed, for the same galaxy each time (app 0.22.62). |
| `--map-demo` | With `--strategy` (testbed): a fixed-seed campaign with the rival's first base and outpost next to yours and shown, a purchase flying on an outpost freighter and a contact fought off-screen — the CSD's icons and labels for screenshots (app 0.22.40). |
| `--notice <TEXT>` | With `--strategy`: show TEXT in a prompt at start, to try the skin's [dialog look](../modding/skins.md#text-buttons-and-dialogs-app-0227) (app 0.22.7). `KIND\|TEXT` shows a notice of that kind, such as `research_complete\|…`, with its title and buttons (app 0.22.59). |
| `--credits` | Open on the campaign's credits roll (or its credits film), then the main menu (app 0.14.0). |
| `--cutscene <ID>` | Play this cutscene of the campaign, then open the main menu (or the launcher, for a campaign without a strategy layer) (app 0.13.0; [Cutscenes](../modding/cutscenes.md)). |
| `--video <REF>` | Play this video, then open the main menu (or the launcher) (app 0.12.0): `original:<file>.smk` from your data (for example `original:alientrans1.smk`) or a pack path; Smacker files only. |
| `--strategy-soak <DAYS>` | Play the campaign's strategy layer without a window for that many days with a simple automatic player, print one line (date, funds, score, bases, craft, topics, battles, messages) and exit (app 0.8.0; [Strategy layer](../modding/strategy.md#trying-a-campaign-out)). Use with `--campaign`. |
| `--soak-fleet <N>` | With `--strategy-soak` (app 0.22.38): the automatic player keeps N craft, buying a hull (one a day) while fewer are flying or on order; default the campaign's starting craft. It also researches event-opened topics (the saucer examinations) first. |
| `--soak-capture` | With `--strategy-soak` (app 0.22.38, test tooling): a won battle's first destroyed ship of each class some topic needs `captured(<class>)` counts as captured, so a soak can open those topics. The game itself never does this. |
| `--soak-assault` | With `--strategy-soak` (app 0.22.44): every 10 days, with two or more free crewed craft, the automatic player attacks the rival's outpost (else base) nearest its first base. |
| `--ship <ID>` | Player ship for `--scenario` when the scenario lets you choose. |
| `--view <VIEW>` | Start view: `cockpit`, `forward`, `left`, `right`, `rear-left`, `rear-right`, `chase`, `chase-manual`. |
| `--model <NAME>` | Open the model viewer on this model: a ship class id (`comet`) or an original mesh name (`XBASE7`). |
| `--screenshot <PNG>` | With `--scenario` or `--model`: render the starting screen for `--frames` frames, save it as a PNG and exit. |
| `--frames <N>` | Frames to run before `--screenshot` (default 120). |
| `--check` | Validate all content without a window, then exit (status 1 on errors). Every campaign is checked separately, with its own addons; `--campaign` checks one. With it: `--json`, `--addon <id>`, `--hints` ([Validating a mod](../modding/validating.md)). |
| `--balance` | Print a balance report and exit (app 0.15.0): for every class of the campaign at the difficulty level — shield per facing, armour, hull (as the battle fills them: `protection_scale`, the level's factor for the class's side and a station's shield pool, app 0.22.20), effective hit points against beams from one side (the three added up), beam damage per second at full fire (`dps`) and once the energy pool is spent (`sust.`, at the beam setting ships start with) — and, for each playable ship, the **seconds of perfect beam fire** it needs to destroy that class: full fire while its pool lasts, then what the recharge pays for, with the level's factor on the player's hits. Real fights take longer (bolts miss, shields recharge); compare the ratios. Use with `--campaign` and `--difficulty`. |
| `--soak <SCENARIO or MISSION>` | Play a scenario — or a mission, which then prints its result (`soak mission <id> (<level>, <pilot>): <result> after <n> s; <k> kills`) — without a window for `--seconds` (default 60) and report what happened to the player's ship (balance testing); the player is `--soak-pilot passive` (default: flies at the nearest enemy and never shoots), `ai` (its class's behaviour) or `idle` (sits still and does nothing: how long a defended object holds on its own). Use with `--ship`, `--campaign`, `--difficulty`. A scenario soak also reports when the first hit landed (the time under fire is the gap to `destroyed at`) and the hits on the player's friends — a wingman, a defended station or freighter (app 0.22.20). |
| `--soak-wing <N>` | With `--soak` on a mission: N more craft of the player's class fly along, as a campaign's squadron does (app 0.22.78). |
| `--soak-rating <N>` | With `--soak` on a mission: the enemies come as in a campaign in which their side has that [rating](../modding/strategy.md#escalation) (app 0.22.158). Without it the mission is as written. |
| `--soak-topics <A,B>`, `--soak-tech <N>` | With `--soak` on a mission: what the player has researched, and the rival's tech level (app 0.22.158). |
| `--soak-fit <A,B>` | With `--soak` on a mission: items that every craft of the squadron is fitted with, e.g. `heat_ray,heat_ray,deflector_screen,steel_plating` (app 0.22.158). The report ends with the squadron's average hull, its losses and what it met. |
| `--soak-targets <A,B>` | With `--soak` on a mission and `--soak-pilot lead`: the roles the squadron goes for, the most important first, e.g. `ring,grapplers,raiders` (app 0.22.161). What cannot be brought down yet is left alone. |
| `--language <CODE>` | Text language: the packs' `text/<CODE>/` folders (default `en`, or `settings.yaml` `game.language`). |
| `--write-schemas <DIR>` | Write the JSON Schema files of the mod file types (`pack.schema.json`, `rules.schema.json`, `scenario.schema.json`) for editor completion and checking, then exit. |
| `--extract <DIR>` | Convert the original data to OBJ/PNG/WAV at the paths where mod files override it ([Overrides and extraction](../modding/overrides.md)), then exit. |
| `--list` | List campaigns (`*` = loaded), packs, playable ships and scenarios, then exit. |
| `--windowed` / `--fullscreen` | Window mode for this run. Without either, the game starts as `settings.yaml` `graphics.fullscreen` says (windowed by default; app 0.16.14); `--windowed` overrides the setting. |
| `--background` | For scripts and screenshots: the window stays out of sight, does not take the keyboard and the game is silent (macOS, app 0.22.84). Frames are not tied to the screen, so they pass faster. |
| `--help` | Usage. |

Environment: `OPENINTERCEPTOR_DATA` (default for `--data`), `OI_DEBUG_KEYS=1` (print key
names as you press them).

The user data folder (`settings.yaml`, `bindings.yaml`, `original/`, `mods/`) is `~/Library/Application Support/OpenInterceptor/`
on macOS and `$XDG_DATA_HOME/openinterceptor/` (default `~/.local/share/openinterceptor/`) on
Linux.

### The main menu

Since app 0.14.0 a campaign with a strategy layer — the default campaign and `interceptor` —
opens on its **main menu**: the campaign's title and subtitle over a starfield, a ship turning
behind, the campaign's skin and its menu music. Up/Down (or the pad's D-pad) choose, Enter (pad
A or Start) selects, Esc (pad B or Back) goes back or, on the main page, quits. Since app 0.22.54 the
mouse works too, and both campaigns draw the menu with a title screen of their own.

| Item | Does |
|---|---|
| **Continue** | Loads the campaign's automatic save (shown only when there is one). |
| **New campaign** | Starts a new campaign at the chosen difficulty, after its introduction ([Campaign](campaign.md#starting)). |
| **Load game** | Shown when one of the nine save slots holds a game: a page listing *Slot 1* – *Slot 9* and the automatic save, each with its date in the campaign, its level and its money, or *empty* (app 0.22.83), then *Back*. Enter loads the chosen one; Esc goes back ([Campaign › Saves](campaign.md#saves)). |
| **Battles & tools** | The testbed launcher (below): scenarios, missions, the simulator, the viewers. Esc there returns to the menu. |
| **Options** | Campaign, difficulty, physics (on the levels that allow Simple), music and effects volume, **Full screen** and **Controls...** (app 0.16.14); Left/Right changes the row (Enter too for Full screen; Enter opens Controls), Esc or *Back* returns. **Mods** and **Packs** at the foot open their lists (app 0.22.129). Changing the campaign or the difficulty reloads and comes back to the options. Everything is saved in `settings.yaml` ([Settings](settings.md)). |
| **Credits** | The campaign's credits roll, then the engine's (Esc or Enter ends it); `interceptor` plays the CD's credits film instead. |
| **Quit** | Leaves the game. |

Leaving the strategy map (Esc), the end of a film or cutscene, the ending screen's *Main menu*,
leaving the controls screen (since app 0.16.14, also when it was opened from the launcher) and Esc
in the launcher all come back to the menu.

### The testbed launcher

The launcher (*Battles & tools*, or the first screen of a campaign without a strategy layer)
lists the model viewer, the asset browser and the test scenarios from every loaded pack: Up/Down
to choose, Left/Right to pick a ship, Enter to start, Esc to return to the main menu (or to quit,
for a campaign without one). In flight, Esc opens the menu
(R restart, L back to the launcher) and `?` lists every key ([Controls](controls.md)). Default controls follow the original game; see the [controls reference](../reference/original-game/controls.md).
Flight is newtonian by default: throttle is thrust and the ship coasts; `Z` reverses thrust,
hold `/` to brake, `D` holds the target's speed.
New to space sims? Press **P** in the launcher for **Simple** physics: the craft always flies
where its nose points, with no drift ([Controls › Simple physics](controls.md#simple-physics)).

#### The condition console

In any mission battle — from the launcher, the simulator, `--mission` or a campaign — the
backquote key (`` ` ``) opens the **condition console** along the bottom of the screen (app
0.16.5): type a [condition or expression](../modding/behaviours.md#the-condition-language) in the
battle context — `count(raiders)`, `alive(colony) and time > 30s`, `hull(colony)` — and its value
shows beneath as you type (`= 3`, `= true`), or the error in orange (an unknown role, a typo). The
battle is **paused** while the console is open; Esc or `` ` `` closes it and the battle carries on.
Looking never changes the battle: even `random(p)` is evaluated on a copy of the battle's dice.
Role names are the mission's own; difficulty level names work as in mission files. A scenario
(not a mission) has no conditions: the console says *no mission: conditions belong to missions*.

## After a battle: the debrief

When a mission's result is decided, the verdict appears at once — *MISSION ACCOMPLISHED*,
*MISSION FAILED*, *YOUR CRAFT WAS DESTROYED* or *MISSION ENDED* — and the computer voice speaks,
but the battle **keeps running** so you can watch it end: the last explosion, your wingmen
forming up. In the default campaign (app 0.22.111) it goes on for as long as enemy craft are left
to fight: a line shows how many. Hunt them down, or fly to a jump point and jump out; what you have won stays won. (Since app 0.22.141
**Enter** works only when nobody is left, and the pause menu gives up your craft.) After that, a countdown, *Debrief in 30 s (Enter: now)*, shows when the debrief will appear;
**Enter** shows it at once (app 0.7.4). Leaving the battle from the pause menu before the result is in (a retreat)
shows the debrief at once. A campaign sets the wait with `flight.debrief_delay`
([Mod file reference](../modding/reference.md#flight)).

## Documentation site

From the `docs` worktree (`engine-docs/` in the main checkout):

```sh
./docs.sh serve     # live preview on http://127.0.0.1:8000
./docs.sh build     # strict build
./docs.sh deploy    # publish to the pages branch (needs a remote)
```

## Next

- New to Rust? Start at [Learn Rust with this codebase](../learning/rust/index.md).
- Want to make a mod? Start at [Modding](../modding/index.md).
- Want to work on the engine? Read [Architecture](../implementation/architecture/index.md) and
  [Best practices](../learning/best-practices/index.md), then run `scripts/check.sh`.
