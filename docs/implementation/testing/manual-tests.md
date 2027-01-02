# Manual tests

Playtest cases for behaviour that unit tests cannot show (what is drawn, how it feels, sound,
real devices). Each stage's cases must be run and recorded as passed before the stage is
complete. Record results in the table (date, tester, platform, result, notes); keep earlier
rows when re-running a case.

**How to run**: `cargo build --release`, then `target/release/openinterceptor` (original data —
an installed copy in `resources/xcom/` or a CD copy in `resources/xcom-cd/` — is found
automatically; see [Settings](../architecture/settings.md)), or open
`dist/OpenInterceptor-<version>.app` built by `python3 tools/build_bundle.py`. Every case names its launcher entry; to jump
straight in use `--scenario <id> --ship <id>` (and `--view chase` for an outside view). Ship ids:
`lightning`, `firestar`, `avenger` (`interceptor` campaign); `comet`, `meteor`, `thunderbolt`
(`default` campaign — add `--campaign default`, or `--no-original`). Keys are the defaults on
[Controls](../../reference/original-game/controls.md).

## Stage 1 results

**Stage 1 was signed off by the developer's playtest on 2026-11-10.** The rows below keep what
was recorded case by case during development. In Stage 2 the `sample` pack became the `default`
campaign and `sample-arena` was retired: re-run MT-1-19 as MT-2-13, MT-1-24 in
`rocket-vs-saucer` (the default campaign also has `arena_radius: 30000`), MT-1-26 as MT-2-14;
MT-1-36 is retired with the Dart and ring station.

| ID | Case | Scenario | Result | Date | Tester / platform | Notes |
|---|---|---|---|---|---|---|
| MT-1-01 | Launcher lists scenarios | Launcher | partial | 2026-11-10 | developer / macOS | Seen with data; `--no-original` run seen in sample arena |
| MT-1-02 | Ship selection: all three hulls | `flight-test` | partial | 2026-11-10 | developer / macOS | Preview seen; Lightning, Firestar, Avenger flown |
| MT-1-03 | Model viewer | Model viewer | partial | 2026-11-10 | developer / macOS | Browsing and zoom checked |
| MT-1-04 | Keyboard flight: attitude | `flight-test` | partial | 2026-11-10 | developer / macOS | Yaw checked |
| MT-1-05 | Keyboard flight: throttle and afterburner | `flight-test` | partial | 2026-11-10 | developer / macOS | Full throttle checked (before the newtonian model; re-run) |
| MT-1-06 | Mouse flight | `flight-test` | not run | | | |
| MT-1-07 | Gamepad flight | `flight-test` | not run | | | Needs a physical controller |
| MT-1-08 | Cockpit per hull | `flight-test` | partial | 2026-11-10 | developer / macOS | A and C seen |
| MT-1-09 | Views F1–F8 | `flight-test` | partial | 2026-11-10 | developer / macOS | F1, F7 seen |
| MT-1-10 | Targeting, brackets and target MFD | `gunnery-range` | partial | 2026-11-10 | developer / macOS | R, G, MFD, off-screen arrow seen |
| MT-1-11 | Beams, energy and link modes | `gunnery-range` | partial | 2026-11-10 | developer / macOS | Beams and energy drain seen |
| MT-1-12 | Missile lock and hit | `gunnery-range` | partial | 2026-11-10 | developer / macOS | Lock seen |
| MT-1-13 | Destroying enemies, debris | `flight-test` | not run | | | |
| MT-1-14 | Wingmen formation and orders | `flight-test` | not run | | | |
| MT-1-15 | Station collision | `station-tour` | not run | | | |
| MT-1-16 | Hostile AI | `combat-test` | partial | 2026-11-10 | developer / macOS | Hostile fire seen in cockpit C |
| MT-1-17 | Nav points | `flight-test` | not run | | | |
| MT-1-18 | Sound effects | `gunnery-range` | not run | | | |
| MT-1-19 | Original-free sample pack | `sample-arena` | partial | 2026-11-10 | developer / macOS | Runs without data (before the 3D cockpit; re-run) |
| MT-1-20 | Pause, menu, restart, death | any | not run | | | |
| MT-1-21 | Linux build and run | `flight-test` | not run | | | Type-checks for Linux; not yet run on Linux |
| MT-1-22 | Newtonian flight: coast, reverse, brake | `flight-test` | not run | | | Build 0.2.0 |
| MT-1-23 | Match speed hold | `gunnery-range` | not run | | | |
| MT-1-24 | Arena edge | `sample-arena` | not run | | | |
| MT-1-25 | HD cockpit override | `flight-test` | **pass** | 2026-11-10 | developer / macOS | 2560×1920 red-tinted repaint of CockpitA#12000 replaced the original; instruments aligned; nav marker shown |
| MT-1-26 | 3D cockpit (sample Dart) | `sample-arena` | not run | | | Pending: implemented and validated by `--check`, not yet seen on screen |
| MT-1-27 | Extract the CD | — | **pass** | 2026-11-10 | developer / macOS | 297 models, 799 textures, 3244 images, 792 sounds, 27 files, 0 errors, ~2.4 s |
| MT-1-28 | Asset browser and override marking | Asset browser | not run | | | |
| MT-1-29 | Disable a pack | `flight-test` | not run | | | Covered by a unit test; needs an on-screen check |
| MT-1-30 | App bundle from Finder | Launcher | partial | 2026-11-10 | developer / macOS | Bundled binary run from `/` loads packs and the CD (`--check` 0 errors); not yet opened from Finder |
| MT-1-31 | Original meshes render correctly | Model viewer | partial | 2026-11-10 | developer / macOS | Build 0.2.1: XBASE7, CPAT, ROID100, ALIENC7, AVENGER16 seen solid, fully textured, no flicker; tester reports viewer models "look more correct". 1ASHB and close-ups pending |
| MT-1-32 | Viewer wireframe and face selection | Model viewer | not run | | | Build 0.2.1 |
| MT-1-33 | Overlay toggle | Model viewer | not run | | | Build 0.2.1 |
| MT-1-34 | Bolts leave from the nose (chase view) | `gunnery-range` | not run | | | Build 0.2.1; reported broken in 0.2.0 |
| MT-1-35 | Radar scopes aligned with cockpit art | `combat-test` | partial | 2026-11-10 | developer / macOS | Cockpit A seen aligned (contacts inside the painted glass); B and C pending |
| MT-1-36 | Sample models one-sided | `sample-arena` | not run | | | Build 0.2.1: ring station and Dart under back-face culling |

"partial" = seen working during development; the full steps below still need a recorded pass.

## Stage 1 cases

### MT-1-01 — Launcher lists scenarios

| Field | |
|---|---|
| Scenario | Launcher |
| Preconditions | Original data available. |
| Steps | 1. Run `openinterceptor --data game`.<br>2. Look at the list; move with Up/Down; read each description.<br>3. Quit (Esc) and run `openinterceptor --no-original`. |
| Expected | With data: Model viewer, Flight test: station patrol, Combat test: hostile arena, Gunnery range, Station tour, Sample pack arena (no original data) — since Stage 2 one campaign's scenarios at a time (see MT-2-12). The packs line names both packs. With `--no-original`: Model viewer and the Sample pack arena only, and an orange note that the Interceptor pack was skipped. Clicking a line selects it; clicking it again starts it. |

### MT-1-02 — Ship selection: all three hulls

| Field | |
|---|---|
| Scenario | Flight test: station patrol |
| Steps | 1. Select the scenario.<br>2. Press Left/Right repeatedly.<br>3. For each hull press Enter, fly briefly, Esc → L back. |
| Expected | A turning model, name, description and stats for X-1A Lightning II, S-2 Firestar and M-3 Super Avenger, wrapping round. Each starts the scenario in that hull (the MFD Status page shows its name). Scenarios with a fixed ship (Sample arena) show no choice. |

### MT-1-03 — Model viewer

| Field | |
|---|---|
| Scenario | Model viewer |
| Steps | 1. Open it. 2. PgDn/PgUp (or N/B) through the list. 3. Arrows or mouse drag to orbit; +/− or wheel to zoom. 4. L several times. 5. Space. 6. Esc. |
| Expected | Ship classes first (name and id), then every original mesh (`mesh NAME`). Each model is framed fully and textured; zoom never enters the model and does not run away. L cycles auto → LOD 0 → 1 → 2 → 3 → auto with visibly simpler models and the info line showing the forced LOD. Attachment points show as small RGB axes. Space stops/starts the spin. Esc returns to the launcher. |

### MT-1-04 — Keyboard flight: attitude

| Field | |
|---|---|
| Scenario | `flight-test`, Lightning II |
| Steps | 1. Press Up, then Down. 2. Left, Right. 3. Kp7/Q and Kp9/E. 4. Repeat at full throttle. |
| Expected | Up lowers the nose, Down raises it; Left/Right turn; Kp7/Q roll left, Kp9/E roll right. Response builds up smoothly and stops smoothly. At full throttle pitch and yaw are noticeably slower than at rest (roll is not). The Avenger turns more slowly than the Lightning. |

### MT-1-05 — Keyboard flight: throttle and afterburner

| Field | |
|---|---|
| Scenario | `flight-test`, any hull |
| Steps | 1. Press `=` (or keypad +) three times, `-` once. 2. Backspace. 3. Hold Tab, release. |
| Expected | THR reads 30 %, 20 %, then 100 %; each press changes the throttle exactly once. At 100 % speed climbs to the hull's MaxSpeed (600 m/s) and stops there. Tab: BURN shown, speed rises to MaxSpeed + Boost, energy gauge falls; released (or out of energy) the extra speed bleeds off back to MaxSpeed. (Coasting, reverse and braking: MT-1-22.) |

### MT-1-06 — Mouse flight

| Field | |
|---|---|
| Scenario | `flight-test` |
| Steps | 1. Press C. 2. Move the cursor up, down, left, right of centre. 3. Left button, right button. 4. Press C again. |
| Expected | The cursor hides and is confined; the caption says "mouse flight (C)". Cursor **down = nose down**, up = nose up, left/right turn, proportional to the distance from centre. Left button fires beams; right button fires a missile. C again restores the cursor. |

### MT-1-07 — Gamepad flight

| Field | |
|---|---|
| Scenario | `flight-test`; Xbox/PlayStation-style controller connected before starting |
| Steps | Use the left stick, right stick, triggers, shoulders, A/B/X/Y, D-pad, Back, Start; in the launcher use the D-pad and A. |
| Expected | Per [Controls → gamepad](../../reference/original-game/controls.md#openinterceptor-gamepad-defaults): left stick forward = nose down, sideways = yaw; right stick = roll and vertical slide (VCT hulls); RT beams, LT missile; RB/LB next/previous target; A afterburner; B nearest enemy; X match speed; Y chase view; D-pad throttle and MFD pages; Back link mode; Start pause. Small stick movements inside the dead zone do nothing. |

### MT-1-08 — Cockpit per hull

| Field | |
|---|---|
| Scenario | `flight-test` |
| Steps | Start once with each hull; stay in F1. |
| Expected | Lightning II → cockpit A, Firestar → B, Avenger → C, centred and scaled to the window height with no cyan fringe. Both radar scopes, the MFD, the four gauges (speed, energy, shields, hull) and the message line sit inside the art's instrument faces. |

### MT-1-09 — Views F1–F8

| Field | |
|---|---|
| Scenario | `flight-test` |
| Steps | Press F1 … F8; in F8 use Insert/Delete, PageUp/PageDown, Home/End, Kp5. |
| Expected | F1 cockpit art; F2 full forward with glass instruments; F3/F4 look left/right; F5/F6 rear-left/rear-right; F7 chase camera behind and above showing the ship with its engine glow; F8 orbit camera that moves with the keys and resets with Kp5. The caption names the view. Target brackets show only in F1, F2 and F7. |

### MT-1-10 — Targeting, brackets and target MFD

| Field | |
|---|---|
| Scenario | `gunnery-range` |
| Steps | 1. T several times, Y. 2. R. 3. Point the nose at a drone, G. 4. Turn away so the target leaves the screen. 5. `.` and `,` to cycle MFD pages. |
| Expected | Each target change shows "TARGET: NAME" and a click; brackets in the faction colour sized to the target, with name and range and a lead circle. R picks the nearest hostile; G picks the one nearest the reticle. Off screen, an arrow on a ring points to it. MFD pages: Target (name, faction, range, speed, shields, armour, hull, lock state), Weapons, Status, Nav. On the radar the target is boxed. |

### MT-1-11 — Beams, energy and link modes

| Field | |
|---|---|
| Scenario | `gunnery-range`, Firestar (four beams) |
| Steps | 1. Hold Enter (or LeftControl) at a drone. 2. Press X three times, firing in each mode. 3. Fire until energy runs out. |
| Expected | Coloured bolts leave the guns with sound and travel to their range. "WEAPONS FULL", "WEAPONS UNLINKED", "WEAPONS LINKED" messages; Linked fires pairs, Full all mounts, Unlinked one at a time. The energy gauge falls while firing and refills when not. At low energy "INSUFFICIENT POWER" and a denied sound; firing resumes once energy recovers. Hits flash the target and show sparks (blue on shields, orange on hull). |

### MT-1-12 — Missile lock and hit

| Field | |
|---|---|
| Scenario | `gunnery-range` |
| Steps | 1. R, keep the drone near the reticle. 2. Watch the lock ring. 3. Space when locked. 4. W to change missile type; fire one without a lock. |
| Expected | A red ring closes in on the target, then a red diamond with "LOCK" and "MISSILE LOCK" plus a lock tone; the MFD shows "locking", then "LOCKED". A locked missile homes in and explodes on the drone. W moves the `>` marker on the Weapons page. An unlocked missile flies straight and expires after its duration. Rack counts go down; an empty rack reports "NO MISSILES". |

### MT-1-13 — Destroying enemies, debris

| Field | |
|---|---|
| Scenario | `flight-test` |
| Steps | Destroy one of each kind of enemy (beams and missiles). |
| Expected | Shields, then armour, then hull fall on the target MFD. At zero hull: an explosion (bigger for bigger ships), a sound, tumbling debris chunks of that ship that fade after about 12 s, "NAME DESTROYED", and the target is cleared. |

### MT-1-14 — Wingmen formation and orders

| Field | |
|---|---|
| Scenario | `flight-test` (two Lightning wingmen, alpha2/alpha3) |
| Steps | 1. Fly turns at several throttles; F7 to watch. 2. Shift+F near the aliens. 3. Shift+I. 4. Target an enemy, Shift+A. |
| Expected | Wingmen hold slots beside and slightly behind the player, match speed and catch up with afterburner when far. Messages "WINGMEN: FIRE AT WILL", "WINGMEN: FORM ON ME", "WINGMEN: ATTACK MY TARGET"; they attack accordingly and return to formation. |

### MT-1-15 — Station collision

| Field | |
|---|---|
| Scenario | `station-tour` |
| Steps | Fly past each station; then fly slowly into the X-COM base's arms and hull. |
| Expected | Every station type renders textured with plausible LOD changes as you approach. Flying into the structure (not just its bounding sphere) bounces the ship back with a collision sound and hull damage; flying through the gaps between arms does not collide. |

### MT-1-16 — Hostile AI

| Field | |
|---|---|
| Scenario | `combat-test` |
| Steps | Fly towards the aliens and pirates; dogfight. |
| Expected | Enemies close in, lead their shots, fire beams and missiles, break off when about to ram, and jink sideways when targeted (VCT ships). The player can be destroyed (MT-1-20). |

### MT-1-17 — Nav points

| Field | |
|---|---|
| Scenario | `flight-test` |
| Steps | Press N three times; MFD Nav page (`,`/`.`). |
| Expected | "NAV BASE", "NAV ALIENS", "NAV PIRATES" cycle; a blue diamond with the name marks the point on screen; the Nav page shows its name and range. |

### MT-1-18 — Sound effects

| Field | |
|---|---|
| Scenario | `gunnery-range` |
| Steps | Fire each weapon, get a lock, hit and destroy a drone, collide gently, run out of energy, change target. |
| Expected | Original sounds play: beam sounds per weapon, missile launch, lock tone, shield/hull hits, explosions, collision, denied, target click. Distant events are quieter. |

### MT-1-19 — Original-free sample pack

| Field | |
|---|---|
| Scenario | Sample pack arena (retired in Stage 2 — see MT-2-13) |
| Steps | Run `openinterceptor --no-original` (or without `--data`); start the arena; fight. |
| Expected | The Dart (3D cockpit, see MT-1-26), two Dart wingmen, the textured ring station and three red raiders that attack. Everything works without any original file. The Model viewer lists only dart, raider and ring station. |

### MT-1-20 — Pause, menu, restart, death

| Field | |
|---|---|
| Scenario | `combat-test` |
| Steps | 1. P, P. 2. Esc, Esc. 3. Esc, R. 4. Get destroyed; press Enter. 5. Esc, L. |
| Expected | P freezes the simulation ("PAUSED (P)"). Esc dims the screen with the menu and a key summary; Esc resumes; R restarts the scenario with the same ship. On death: "SHIP DESTROYED", the camera orbits the wreck, Enter restarts. L returns to the launcher. |

### MT-1-21 — Linux build and run

| Field | |
|---|---|
| Scenario | `flight-test` |
| Preconditions | Linux with `libasound2-dev libx11-dev libxi-dev libgl1-mesa-dev`; an Xbox-style pad at `/dev/input/js0` if available. |
| Steps | `scripts/check.sh`, then run MT-1-01, 04, 07, 08, 18. |
| Expected | The gate passes; the cases behave as on macOS; `bindings.yaml` is created under `~/.local/share/openinterceptor/`. |

### MT-1-22 — Newtonian flight: coast, reverse, brake

| Field | |
|---|---|
| Scenario | `flight-test`, any hull, cockpit view |
| Steps | 1. Backspace (full throttle) until 600 m/s. 2. `\` (zero throttle). 3. Yaw hard right for two seconds, release. 4. Z (reverse) and Backspace. 5. Hold B. 6. Release B, Z again. |
| Expected | 2: speed stays at 600 m/s — the ship coasts. 3: the nose turns but the ship keeps travelling the old way (stars and targets slide sideways); the forward-speed reading falls as the nose turns away from the motion. 4: REV shown; the ship slows, stops and then backs up. 5: BRAKE shown; the ship comes to a full stop (0 m/s) and stays there. 6: thrust forward again. Repeat with `flight: {model: assisted}` in a test mod: zero throttle then slows the ship to a stop and turning carries the velocity round. |

### MT-1-23 — Match speed hold

| Field | |
|---|---|
| Scenario | `gunnery-range` |
| Steps | Target a drone (R); press D; fly behind it; then press `=`. |
| Expected | M shows `HOLD n` with the drone's speed; the ship settles at that speed and stops drifting sideways. Any throttle key (or B, Z) clears HOLD and returns to manual thrust. |

### MT-1-24 — Arena edge

| Field | |
|---|---|
| Scenario | `rocket-vs-saucer` (`arena_radius` 30 000 m; was `sample-arena`) |
| Steps | Full throttle with afterburner in one direction for about a minute (or use a test mod with `arena_radius: 3000`). |
| Expected | "ARENA BOUNDARY" appears once on the message line; the ship stops moving outwards at the edge but can still slide along it and fly back in. |

### MT-1-25 — HD cockpit override

| Field | |
|---|---|
| Preconditions | An extracted CD (MT-1-27). |
| Steps | 1. Scale `images/cockpita/12000.png` from the extraction to 2560×1920 and tint it (any image editor). 2. Save it as `<user data>/mods/hd-cockpit-test/images/cockpita/12000.png` with a `pack.yaml` (`id: hd-cockpit-test`, `kind: addon`, `targets: [interceptor]`, `requires_original: true`, `format: 2`; the Stage 1 run used the equivalent `pack.ini`). 3. `openinterceptor --check`. 4. Fly `flight-test` in the Lightning II. 5. Add `hd-cockpit-test` to `packs: {disabled: […]}` in `settings.yaml`; fly again. |
| Expected | 3: 0 errors, 3 packs. 4: the tinted, sharper cockpit replaces the original; windows are transparent; radars, MFD, gauges and message line sit exactly where they did. 5: the original cockpit is back. |
| Recorded | 2026-11-10, macOS: pass (steps 1–4). |

### MT-1-26 — 3D cockpit (sample Dart)

| Field | |
|---|---|
| Scenario | `sample-arena` (retired in Stage 2; the 3D cockpit is now tested by MT-2-14) |
| Steps | Start the arena; look around the cockpit view (F1); fly towards the ring station; switch to F7 and back. |
| Expected | A 3D cockpit around the pilot: dashboard slab, side consoles, canopy struts meeting above the nose, an overhead hoop, two green screens. It never disappears behind or into world objects (the station, other ships), struts directly ahead are not clipped, and it turns with the ship. Instruments are drawn in the 1280×720 layout along the bottom (radars at the corners, MFD left of centre, gauges right). F7 shows the Dart from outside without the cockpit. |

### MT-1-27 — Extract the CD

| Field | |
|---|---|
| Steps | `openinterceptor --extract ~/interceptor-extracted`; open a few files: a model in Blender (`models/inttypea.obj`), a texture, `images/cockpita/12000.png`, a sound. |
| Expected | A summary with 0 errors; the model imports with its textures (nose along −Z, metres); the cockpit PNG has transparent windows; sounds play in any player. |
| Recorded | 2026-11-10, macOS: pass for the run and counts (297 models, 799 textures, 3244 images, 792 sounds, 27 files, 0 errors); files not yet opened in Blender. |

### MT-1-28 — Asset browser and override marking

| Field | |
|---|---|
| Scenario | Launcher → Asset browser |
| Steps | Browse textures, Tab to images (find `cockpita.dll #12000`), Tab to sounds and press Enter on a few; with the MT-1-25 mod installed, look at `cockpita.dll #12000` again. |
| Expected | Textures and images draw over a checkerboard at their size; sounds play; with the mod, the entry reads `[overridden by hd-cockpit-test]` and shows the repaint. |

### MT-1-29 — Disable a pack

| Field | |
|---|---|
| Steps | With any mod installed, add its id to `packs: {disabled: […]}` in `settings.yaml`; run `--list` and fly. |
| Expected | `--list` omits the pack; a warning "pack '<id>' is disabled in settings" is printed; the originals are used again. |

### MT-1-30 — App bundle from Finder

| Field | |
|---|---|
| Steps | `python3 tools/build_bundle.py`; double-click `dist/OpenInterceptor-0.2.0.app` in Finder. |
| Expected | The launcher opens with both packs listed (the CD found through `settings.yaml`); Finder shows the build's version in Get Info; `bindings.yaml` and `mods/` exist in `~/Library/Application Support/OpenInterceptor/`. |

### MT-1-31 — Original meshes render correctly

| Field | |
|---|---|
| Scenario | Model viewer (`--model <NAME>` opens it on a mesh) |
| Preconditions | Original data available |
| Steps | Open each of `XBASE7`, `CPAT`, `ROID100`, `ALIENC7`, `1ASHB`, `AVENGER16`, `AL-OPP7`, `A-FRT3`, `A-SHIPA5`; orbit all the way round (arrows/drag) and zoom in close (+/wheel). |
| Expected | No flickering on flat areas (station panels, saucer underside circles, shield ring, Avenger fin); every textured face shows texture detail — no single-colour faces and no smeared stripes (the Patton's hull is fully textured, the asteroid is rock all over); faces seen only from outside, never inside-out. |
| Known, not bugs | `A-BMOD01`, `ALCLAW2`, `A-FRT4` (and other debris/parts) are **open shells** in the original data: looking into the opening shows no inside faces. `A-SHIPA4`'s stretched texture on one side matches its original UVs (unconfirmed against the original game). Faces flagged translucent are drawn opaque (the flag is not used yet). |

### MT-1-32 — Viewer wireframe and face selection

| Field | |
|---|---|
| Scenario | Model viewer, `--model A-SHIPA5` |
| Steps | Press **W** three times; press **]** several times, **Shift+]**, **[**; press **I**; press **PgDn** to the next model. |
| Expected | W cycles solid → solid + green face outlines with yellow vertex dots → outlines only (all edges visible) → solid; the info line names the mode. ] selects face 0, 1, …; Shift jumps 10; [ goes back and wraps; the selected face is outlined in yellow with its number, and the info line shows its corners, texture, flags, layer and UVs. I numbers every face towards the camera. Changing model clears the selection. |

### MT-1-33 — Overlay toggle

| Field | |
|---|---|
| Scenario | Model viewer, `--model XBASE7` |
| Steps | Zoom in to the station's flat panels; press **O** twice; press Esc and fly any scenario. |
| Expected | O hides the overlay-flagged panels (the base surface under them shows) and shows them again; the info line says "overlays hidden/shown". After Esc, stations in flight have their overlays (the setting is restored). |

### MT-1-34 — Bolts leave from the nose (chase view)

| Field | |
|---|---|
| Scenario | `gunnery-range`, `--view chase` |
| Steps | Fire beams (Space) while stationary, then at full throttle and with afterburner. |
| Expected | Every bolt streak starts at the front of the ship and grows forward; no streak reaches back past the ship. |

### MT-1-35 — Radar scopes aligned with cockpit art

| Field | |
|---|---|
| Scenario | `combat-test`, cockpit view, once with each hull (`--ship lightning`, `firestar`, `avenger`) |
| Steps | Look at both radar scopes; turn so contacts move to the edge of each scope. |
| Expected | Contacts stay inside the painted round glass, centred on the painted crosshair; no extra engine-drawn rings or F/R letters over the art; the glass HUD (F2 or a non-cockpit view) still shows rings and labels. |

### MT-1-36 — Sample models one-sided

| Field | |
|---|---|
| Scenario | `sample-arena`, `--no-original`, chase view (retired with the `sample` pack) |
| Steps | Fly around the ring station and past the wingmen's Darts; open the model viewer on `ring` and `dart`. |
| Expected | The ring is solid from every side (no missing walls); the Dart's canopy fin shows from both sides; the 3D cockpit is unchanged. |

## Stage 2 results

First delivery: build 0.2.2. Cases run in both campaigns where a scenario exists in both:
`systems-trial`. Fitted equipment — `interceptor`: tractor on the Firestar and Super Avenger,
cloak on the Super Avenger, ECM on all three (advanced ECM on the Avenger); `default`: tractor
on the Meteor and Thunderbolt, cloak on the Thunderbolt, ECM on all three rockets.

| ID | Case | Scenario | Result | Date | Tester / platform | Notes |
|---|---|---|---|---|---|---|
| MT-2-01 | Power keys and the `power` instrument | `systems-trial` | not run | | | |
| MT-2-02 | Shield balance | `systems-trial` | not run | | | |
| MT-2-03 | System damage and repair: messages and lamps | `rocket-vs-saucer` | not run | | | |
| MT-2-04 | Tractor tow and capture | `systems-trial` | not run | | | |
| MT-2-05 | Cloak and enemy sensors | `systems-trial` | not run | | | |
| MT-2-06 | ECM against missiles | `dominion-raid` | not run | | | |
| MT-2-07 | Hyperspace countdown and abort | `systems-trial` | not run | | | |
| MT-2-08 | Wingman menu and orders | `rocket-vs-saucer` | not run | | | |
| MT-2-09 | Controls menu: keyboard rebinding and saving | Launcher → Controls | not run | | | |
| MT-2-10 | Gamepad chord capture and modifier layer | Launcher → Controls | not run | | | Needs a physical controller |
| MT-2-11 | Stick layout and mouse invert | `rocket-vs-saucer` | not run | | | Gamepad part needs a controller |
| MT-2-12 | Campaign switch | Launcher | not run | | | |
| MT-2-13 | Default campaign look: cockpit and ships | `rocket-vs-saucer`, `dominion-raid`, `black-comet-ambush` | not run | | | Replaces MT-1-19 |
| MT-2-14 | 3D cockpit on 4:3 and 16:9 windows | `rocket-vs-saucer` | not run | | | Replaces MT-1-26 |
| MT-2-15 | Anchored 3D-cockpit instruments | `rocket-vs-saucer` | not run | | | Build `dd92045` |
| MT-2-16 | Cockpit layout editor: 2D instruments | `flight-test` (cockpit A) or any 2D cockpit | not run | | | |
| MT-2-17 | Cockpit layout editor: 3D placement and saving | `rocket-vs-saucer` | not run | | | |
| MT-2-18 | YAML mistakes reported with file and line | `--check` | not run | | | |
| MT-2-19 | Difficulty switch | Launcher | not run | | | |
| MT-2-20 | Enemy accuracy by difficulty | `rocket-vs-saucer` | not run | | | Also `--soak` numbers |
| MT-2-21 | HUD text fits the instruments | any | not run | | | |
| MT-2-22 | Station modules close up | `outpost-strike`, `base-assault` | not run | | | Build `a062822` |
| MT-2-23 | Shield modules and hub cascade | `outpost-strike`, `base-assault` | not run | | | |
| MT-2-24 | Missile guidance kinds and mines | `combat-test` (Super Avenger), `dominion-raid` | not run | | | |
| MT-2-25 | Debris and damage showcase; viewer looks | `debris-showcase`, model viewer | not run | | | |
| MT-2-26 | Original sound cues | `gunnery-range`, `systems-trial` | not run | | | Needs original data |
| MT-2-27 | Duels and target preferences | `duel-*`, `mixed-dogfight`, `escort`, `rocket-vs-saucer` | not run | | | |
| MT-2-28 | Protected objectives and radar colours | `systems-trial`, `rocket-vs-saucer` | not run | | | |
| MT-2-29 | Cockpit text legibility | `rocket-vs-saucer`, `systems-trial` (default) | not run | | | |
| MT-2-30 | Top display bar and shield rings | any `interceptor` duel, each hull; `rocket-vs-saucer` | not run | | | |
| MT-2-31 | Point defence | `base-assault`, `outpost-strike`, `duel-dreadnought` | not run | | | Build `a08c8bf` |
| MT-2-32 | Sensor and jamming probes | `probe-net` (both campaigns) | not run | | | |
| MT-2-33 | AI pilots use cloak, ECM and power | `duel-raider-saucer`, `duel-shade`, `rocket-vs-saucer` | not run | | | |
| MT-2-34 | Text keys and a translation addon | Launcher, `--language` | not run | | | |

## Stage 2 cases

### MT-2-01 — Power keys and the `power` instrument

| Field | |
|---|---|
| Scenario | `systems-trial` (either campaign), cockpit view |
| Steps | 1. Press F9 five times, watching the message line and the `power` instrument. 2. Press F10 five times. 3. Press `'` (power to beams) until it refuses, then `;` (power to shields) until it refuses. 4. Open the MFD Status page (`.` / `,`). 5. Fly from a cockpit without `power` rectangles (any `interceptor` hull). |
| Expected | 1–2: each press shows "BEAMS x n%  SHIELDS y n%" and steps the `B-<level>` / `S-<level>` column; after E it wraps to A. 3: raising one setting lowers the other once the budget is full; at the top it says "BEAM/SHIELD CHARGE AT MAXIMUM", and "INSUFFICIENT POWER" when the budget cannot be met; `used/budget` shows in yellow when the budget is full. 4: Status shows `BEAM x SHLD y PWR used/budget`. Beam capacitor and shield recharge visibly slow at A. 5: the power and systems panels appear at the top right of the cockpit's design space with a dark backdrop. |

### MT-2-02 — Shield balance

| Field | |
|---|---|
| Scenario | `systems-trial`, cockpit view, shields full |
| Steps | Press `S` three times, waiting a few seconds after each; watch the F and A bars of the `power` instrument. |
| Expected | "SHIELDS FULL FORWARD": the F label turns white, points flow from aft to fore and the fore bar can grow above the aft. "SHIELDS FULL AFT": the reverse. "SHIELDS BALANCED": both settle at equal capacity. The MFD Status line shows `FWD`, `AFT` or `EVEN`. |

### MT-2-03 — System damage and repair: messages and lamps

| Field | |
|---|---|
| Scenario | `rocket-vs-saucer`, cockpit view; let the saucers hit you after your shields are down |
| Steps | 1. Take hull hits; watch the message line, the `systems` lamps and the MFD Systems page. 2. Break away and wait. 3. Press `L` after a message has faded. |
| Expected | 1: a hit past the armour plays the system-damage sound and shows "… DAMAGED: HALF EFFICIENCY" (amber lamp, `DMG n%`) or "… INOPERATIVE: REPAIRS UNDERWAY" (red lamp, `OUT`); a damaged engine slows acceleration, damaged manoeuvring slows turns. 2: one system at a time is repaired, worst first (its red lamp blinks, `*` on the Systems page); an inoperative system comes "BACK ON-LINE" only after some repair, later "… REPAIRED" (green). 3: the last message is shown again. If engines and manoeuvring both go out: "ENGINES AND THRUSTERS OUT: SHIP DISABLED" and `DISABLED` in the status strip. |

### MT-2-04 — Tractor tow and capture

| Field | |
|---|---|
| Scenario | `systems-trial`; `default`: Meteor or Thunderbolt; `interceptor`: Super Avenger or Firestar |
| Steps | 1. Target the crippled ship (T) and press B from far away. 2. Close to within 250 m and press B. 3. Fly around for a while; try to fire beams. 4. Press H and wait for the jump. 5. Restart, tow the prize, then press B again. |
| Expected | 1: "NO TARGET IN TRACTOR RANGE". 2: "TRACTOR BEAM ON", the tractor sound, `TRACTOR` in the status strip and a cyan `TRC` lamp; the target follows at a fixed distance. 3: "BEAMS OFF-LINE: TRACTOR BEAM ON". 4: countdown, then "JUMPED TO HYPERSPACE" with "Captured: <ship>" on the end screen. 5: "TRACTOR BEAM OFF"; the prize drifts. A ship without a tractor gets "NO TRACTOR BEAM FITTED". |

### MT-2-05 — Cloak and enemy sensors

| Field | |
|---|---|
| Scenario | `systems-trial`; `default`: Thunderbolt; `interceptor`: Super Avenger |
| Steps | 1. Press C with the budget full, then lower a setting and press it again. 2. Fly away from the enemies, then close in. 3. Fire beams. 4. Watch an enemy cloaker (the Shade or a raider saucer) from a distance and close. |
| Expected | 1: "INSUFFICIENT POWER FOR …", then "… ON", the cloak sound and `CLOAKED`. 2: beyond the cloak's range enemies lose you ("TARGET LOST" on their side; they stop attacking); close in they find you again. 3: "CLOAK DROPPED". 4: a cloaked enemy vanishes from your radar and target cycling beyond its range and reappears nearer. |

### MT-2-06 — ECM against missiles

| Field | |
|---|---|
| Scenario | `dominion-raid` in a Comet (ECM fitted), or `combat-test` in any `interceptor` hull |
| Steps | 1. Let enemies lock and fire missiles with ECM off; note how often they hit. 2. Press E and repeat. 3. Watch your own lock time on an enemy with ECM on (if any). |
| Expected | 2: "… ON", the ECM sound and `ECM` in the status strip; incoming missiles more often lose their lock and fly past. 3: locking onto a jamming ship takes about twice as long. |

### MT-2-07 — Hyperspace countdown and abort

| Field | |
|---|---|
| Scenario | `systems-trial` |
| Steps | 1. Press H; press H again after two seconds. 2. Press H and wait. 3. (If possible) start a countdown with a damaged hyperdrive. |
| Expected | 1: "HYPERDRIVE ACTIVATED: JUMP IN n S", `JUMP n` in the status strip, then "HYPERJUMP ABORTED". 2: "JUMP IN 5" … "JUMP IN 1", the hyperspace sound, "HYPERJUMP COMPLETE" and the "JUMPED TO HYPERSPACE" end screen (Enter flies again, Esc menu). Countdown: 10 s in `interceptor`, 8 s in `default`. 3: twice as long; a hyperdrive knocked out during the countdown aborts it ("HYPERJUMP ABORTED: HYPERDRIVE DAMAGED"). |

### MT-2-08 — Wingman menu and orders

| Field | |
|---|---|
| Scenario | `rocket-vs-saucer` (two wingmen) |
| Steps | 1. Press `]`; choose 6 (status report). 2. `]`, 2 (attack my target) with a saucer targeted. 3. Shift+F (fire at will). 4. Shift+E (evasive). 5. Shift+I (ignore my target). 6. Shift+R (retreat). 7. With a gamepad: LB + left stick click, d-pad, A. |
| Expected | 1: a menu of six entries; one status line per wingman (name, hull %, shields %, order). 2: "WINGMEN: ATTACK MY TARGET"; both attack your target. 3: they engage saucers near you. 4: they weave unpredictably for about 10 s, then form up. 5: they return to formation and ignore your target. 6: they run and jump out ("… JUMPED OUT"). 7: the d-pad moves the highlight and A chooses; while the menu is open the d-pad does not change throttle or MFD; B closes it. Pressing `E` (roll) alone still rolls; Shift+E does not roll. |

### MT-2-09 — Controls menu: keyboard rebinding and saving

| Field | |
|---|---|
| Scenario | Launcher → *Controls (keyboard, gamepad, mouse)*; later the pause menu (Esc, K) in any scenario |
| Steps | 1. Select *Fire missile*, Key column, Enter, press `V`. 2. Select *Cloaking device*, Alt key column, Enter, press Shift+`B`. 3. Select *Brake*, Key column, Enter, press `V`. 4. Delete on a cell; D on an action; Shift+D. 5. Change *Mouse flight range* with Left/Right. 6. Esc; fly; open `bindings.yaml`. 7. Restart the game. |
| Expected | 1: the cell shows V; the status line confirms. 2: the cell shows Shift+B. 3: V moves to Brake and the status line says it was taken from *Fire missile* (whose cell is now empty). 4: the cell clears; D restores that action's defaults; Shift+D restores all. 6: the new bindings work at once; `bindings.yaml` contains them. 7: they persist. Esc during a capture cancels it; a capture with no input gives up after 8 s. |

### MT-2-10 — Gamepad chord capture and modifier layer

| Field | |
|---|---|
| Preconditions | An XInput-style controller. |
| Scenario | Launcher → Controls; then `systems-trial` |
| Steps | 1. On *ECM*, Gamepad column, press A (pad) to capture, then hold RB and press Y. 2. On *Next MFD page*, Alt gamepad column, capture a plain X (press and release). 3. Fly: hold LB and press each of A, B, X, Y, Back and the d-pad. 4. Press LB alone. 5. Press RB alone, then RB + Y. |
| Expected | 1: the cell shows the RB+Y chord. 2: plain X. 3: LB + A hyperspace, LB + B shield balance, LB + X tractor, LB + Y cloak, LB + Back ECM, LB + d-pad power controls (see Controls). 4: nothing happens (LB is a modifier). 5: RB is now a modifier too, so RB alone no longer cycles targets; RB + Y switches the ECM. Restore defaults with Y in the menu. |

### MT-2-11 — Stick layout and mouse invert

| Field | |
|---|---|
| Scenario | Launcher → Controls, then `rocket-vs-saucer` |
| Steps | 1. Set *Gamepad stick layout* to `aircraft`; fly with the left stick. 2. Set it back to `space`. 3. Toggle *Mouse flight: up = nose down*; press C in flight and move the mouse up and down. |
| Expected | 1: left stick X rolls, right stick X yaws. 2: left stick X yaws, right stick X rolls. 3: with the option off, moving the cursor down lowers the nose; with it on, moving it up lowers the nose. |

### MT-2-12 — Campaign switch

| Field | |
|---|---|
| Scenario | Launcher, with original data available |
| Steps | 1. Start the game; read the header. 2. Press Tab (pad Y). 3. Quit and start again. 4. Run `openinterceptor --list`, then `--campaign interceptor`. 5. Run with `--no-original`. |
| Expected | 1: "Campaign: X-COM: Interceptor (original data)   (Tab: switch campaign)" (or the last campaign chosen). 2: content reloads; the header says *Perils of the Void* and the scenario list shows the default campaign's scenarios only. 3: the last choice is remembered (`settings.yaml` `game.campaign`). 4: `--list` marks the loaded campaign with `*`; `--campaign` overrides the remembered choice. 5: only *Perils of the Void*; no Tab hint. |

### MT-2-13 — Default campaign look: cockpit and ships

| Field | |
|---|---|
| Scenario | `rocket-vs-saucer`, `dominion-raid`, `black-comet-ambush`; the model viewer; `--no-original` |
| Steps | 1. Fly each scenario in each rocket (Comet, Meteor, Thunderbolt), cockpit view and chase view. 2. Open the model viewer and step through every default-campaign class. 3. Destroy a few ships. 4. Listen. |
| Expected | 1: the art-deco Guard cockpit around the pilot with instruments in its bezels; rockets, flying saucers, robot sentinels, freighters and stations read as a 1950s film serial; faction colours on the radar. 2: every model solid from all sides, textured, no missing faces. 3: debris pieces and explosions. 4: the generated sounds (weapons, explosions, hits, tractor, cloak, ECM, hyperspace). No original file is needed. |

### MT-2-14 — 3D cockpit on 4:3 and 16:9 windows

| Field | |
|---|---|
| Scenario | `rocket-vs-saucer`, cockpit view (F1) |
| Steps | 1. Start in the default 1280×960 (4:3) window. 2. Resize the window to 16:9 (or go full screen on a 16:9 display). 3. Optionally: `openinterceptor --no-original --scenario rocket-vs-saucer --ship comet --screenshot pit.png`. |
| Expected | 1: the whole dashboard is visible, side to side; radars, MFD, gauges, message bar, `power` and `systems` sit inside their bezels (the view widens to fit the 16:9 design). 2: the normal 60° field; instruments still in their bezels. The cockpit never disappears into world objects and turns with the ship; F7 shows the rocket without the cockpit. 3: the PNG matches what step 1 shows. |

### MT-2-15 — Anchored 3D-cockpit instruments

| Field | |
|---|---|
| Scenario | `rocket-vs-saucer` in a Comet, cockpit view (F1) |
| Steps | 1. Fly in the default 4:3 window. 2. Resize to 16:9, then to a tall narrow window and a very wide one. 3. Look at the radars, MFD, gauges, message bar, `power` and `systems` close up while turning and firing. |
| Expected | Every instrument lies **on** the dashboard inside its bezel, in perspective (tilted with the dashboard surface), at every window shape; nothing floats over the bezels or drifts when the window changes. Lines and text stay sharp and readable; radar contacts, needles and lamps update live. In the chase view (F7) the instruments return to their 2D places. |

### MT-2-16 — Cockpit layout editor: 2D instruments

| Field | |
|---|---|
| Scenario | `flight-test` in the Lightning II (cockpit A, 2D art), cockpit view |
| Steps | 1. Press F12. 2. Tab to the MFD; drag it; drag its bottom-right corner; nudge with the arrows (and Shift+arrows); use the wheel and `+`/`-`. 3. Shift+Tab back. 4. Press S. 5. Esc; fly; then quit and fly again. |
| Expected | 1: the battle pauses; "COCKPIT LAYOUT: <name>" and a key summary at the top. 2: the rectangle moves and resizes with the mouse, nudges 1 or 10 design pixels, grows and shrinks by 5 % about its centre; never below a minimum size. 4: "Saved as an addon: …/mods/interceptor-cockpit-a/rules/cockpit-layout.yaml". 5: the new layout is used now and after a restart; `--list` shows the addon; disabling it restores the original layout. |

### MT-2-17 — Cockpit layout editor: 3D placement and saving

| Field | |
|---|---|
| Scenario | `rocket-vs-saucer` in a Comet, cockpit view |
| Steps | 1. F12; Tab to `mfd`. 2. Click a different spot on the dashboard; click empty space through the canopy. 3. Wheel up and down. 4. S, then Esc. 5. Open the saved `rules/cockpit-layout.yaml`; run `openinterceptor --check --no-original`. |
| Expected | 2: the MFD jumps to the clicked spot, lying flat on that surface and facing the pilot ("mfd placed at …"); clicking empty space says "No cockpit surface under the cursor". 3: it grows and shrinks keeping its shape. 4: saved under `<user data>/mods/default-cockpit-guard/`. 5: the file holds `cockpits: guard: instruments` and `anchors` in valid YAML; `--check` reports no errors. |

### MT-2-18 — YAML mistakes reported with file and line

| Field | |
|---|---|
| Preconditions | A test mod copied from `resources/default` (before app 0.4.2: `packs/default`) into the mods folder (id changed). |
| Steps | In the copy: 1. misspell a key (`max_sped: 700`); 2. give a bad unit (`range: 2.4kn`); 3. indent one line with a tab; 4. write a condition with a typo (`when: "hul < 20%"`); 5. put a format-1 `pack.ini` folder beside it. Run `openinterceptor --check --no-original` after each, then open the launcher. |
| Expected | Each problem is reported with the file, line and key path: 1: "unknown key (did you mean 'max_speed'?)"; 2: "unknown unit 'kn' … (use m, km)"; 3: a tab error with the line; 4: "unknown name 'hul'" for that behaviour; 5: "pack.ini is the old INI mod format (format 1) …". `--check` exits with status 1 for 1–4; the launcher shows the problems in orange and still offers the rest of the content. |

### MT-2-19 — Difficulty switch

| Field | |
|---|---|
| Scenario | Launcher, `default` campaign |
| Steps | 1. Read the header. 2. Press D repeatedly (pad X). 3. Quit and start again. 4. Run with `--difficulty space_ace`, then `--difficulty nonsense`. 5. Switch to the `interceptor` campaign (Tab) and press D. |
| Expected | 1: "Difficulty: ranger   (D: change)". 2: cadet → ranger → captain → space ace → cadet, content reloading each time. 3: the last level is remembered (`settings.yaml` `game.difficulty`). 4: space ace is used; an unknown level is reported and the middle level used. 5: beginner, experienced, veteran (default), genius, superhuman. |

### MT-2-20 — Enemy accuracy by difficulty

| Field | |
|---|---|
| Scenario | `rocket-vs-saucer` in a Comet, at **cadet** and at **space ace** |
| Steps | 1. At each level, fly straight towards the saucers without firing for 30 s; watch their bolts. 2. Fight normally. 3. Optionally run `openinterceptor --campaign default --soak rocket-vs-saucer --ship comet --difficulty cadet` and again with `space_ace`. |
| Expected | 1: at cadet most bolts miss wide, saucers fire short bursts with long pauses and no seeker rockets; at space ace bolts land close, bursts are long and rockets come. 2: cadet is clearly easier. Hurt saucers at captain and above sometimes flee. 3: the passive ship survives clearly longer at cadet than at space ace. |

### MT-2-21 — HUD text fits the instruments

| Field | |
|---|---|
| Scenario | Any, in a 2D cockpit, the 3D Guard cockpit and the glass HUD (F2); small and large windows |
| Steps | Page through every MFD page; trigger long messages (system damage, wingman status); watch the gauges, `power` and `systems`. |
| Expected | All text stays inside its instrument box at every window size; the MFD text size does not change between pages; nothing overlaps the next instrument. |

### MT-2-22 — Station modules close up

| Field | |
|---|---|
| Scenario | `outpost-strike` (default) and `base-assault` (interceptor); chase view (F7/F8) and cockpit |
| Steps | 1. Fly slowly round the station within a few hundred metres. 2. Watch the turrets/pods while the station turns. 3. Destroy one gun module. |
| Expected | 1: every module sits on the hull at its place, standing out from the surface (not sunk in, not floating, not upside down); no slot squares are visible anywhere. 2: modules stay locked to the hull as it turns; gun modules swivel and fire at you in bursts. 3: the module explodes with debris; on the default stations its blackened wreck stays mounted (wrecked texture); interceptor modules (no `destroyed` state) disappear. |

### MT-2-23 — Shield modules and hub cascade

| Field | |
|---|---|
| Scenario | `outpost-strike`, then `base-assault` |
| Steps | 1. Target the hub (T/R) and fire: watch the Target MFD's shields. 2. Destroy the shield pod (every shield module on the alien base). 3. Fire at the hub again. 4. Destroy the hub while some gun pods still live. |
| Expected | 1: hits land on the hub's shields first. 2: "STATION SHIELDS DOWN"; the hub's shields read 0 and stay at 0. 3: hits go to armour and hull at once. 4: the hub explodes and **every remaining module and wreck goes with it**, each with its own explosion. |

### MT-2-24 — Missile guidance kinds and mines

| Field | |
|---|---|
| Scenario | `combat-test` in the Super Avenger (`--ship avenger`; one of each special missile), and `dominion-raid` (default; mines) in the Meteor and the Thunderbolt |
| Steps | Cycle missiles (W) and fire each at a locked target: X-Winder, Sidestep, Permeator, Enveloping, Parallax, Passive Cloaking, Doppelganger; in the default campaign the cluster rocket (Thunderbolt) and the decoy rocket (Meteor). Let an enemy lock and fire at you after launching a parallax / decoy rocket. Fly near a Dominion space mine. |
| Expected | Sidestep weaves and turns hard near the target. Permeator's damage skips the target's shields; Enveloping drains both shield facings. Parallax/decoy: two decoys fly off; enemy missiles often chase them. Passive Cloaking: drops behind you, stops and waits; it strikes an enemy passing within about 800 m. Doppelganger: a copy of your ship flies off; enemies sometimes chase it; it vanishes after a while. Cluster: splits into six seekers before reaching the target. Mine: explodes when you come within ~100–160 m (by difficulty), damaging everything nearby, and is gone. |

### MT-2-25 — Debris and damage showcase; viewer looks

| Field | |
|---|---|
| Scenario | `debris-showcase` in both campaigns; the model viewer |
| Steps | 1. Look along the row of ships before firing. 2. Destroy them one by one with a single shot each, in cockpit and chase views. 3. In the model viewer, select a class and press D repeatedly. |
| Expected | 1: every ship already shows its worst damage textures (scorched/burnt). 2: each explodes with its effect (size, colour; a shock-wave ring on large ships and aliens), its debris pieces fly apart from where they belonged and tumble, rubble chunks scatter; pieces darken and vanish after their life. Interceptor wrecks use the original chunk meshes and, for aliens, floating body parts. 3: intact → each damage level → each state → debris pulled apart, with the look's name on the info line. |

### MT-2-26 — Original sound cues

| Field | |
|---|---|
| Preconditions | Original data. |
| Scenario | `gunnery-range`, `systems-trial` (interceptor) |
| Steps | Fire beams and missiles, lock on, take hits, destroy a drone, cycle targets, switch tractor/cloak/ECM, jump out (H). Run `--check`. |
| Expected | Each event plays the original's sound for its cue (laser `Beam1`, X-Winder `Missile1`, target lock, shield hit, small explosion, warp-out on the hyperjump …). `--check` reports no unknown cues. A test mod with `sounds: {lock: cue:Nope}` is reported as "unknown sound cue 'Nope'". |

### MT-2-27 — Duels and target preferences

| Field | |
|---|---|
| Scenario | Each `duel-<enemy>` arena of both campaigns; `mixed-dogfight`; `escort` (interceptor); `rocket-vs-saucer` (default) |
| Steps | 1. Fly each duel at the lowest and highest difficulty. 2. In `mixed-dogfight`, watch who attacks whom. 3. In `escort`, defend the freighter. 4. In `rocket-vs-saucer`, hang back behind your two wingmen. |
| Expected | 1: each enemy type flies and fights distinctly (saucers dart and dodge, the dreadnought's turrets track, the grappler/harbinger tries to tow disabled ships, robots are reckless); clearly harder at the top level. 2: several factions fight each other, not only the player. 3: the freighter is attacked and can be lost. 4: the saucers (`prefer: {player: …}`) still come for you, past wingmen up to about 1.3–1.5 times nearer; with no behaviour preference they would take the nearest ship. Station turrets (`station_turret`) shoot fighters before larger ships. |

### MT-2-28 — Protected objectives and radar colours

| Field | |
|---|---|
| Scenario | `systems-trial` (either campaign); `rocket-vs-saucer` (default) |
| Steps | 1. In `systems-trial`, look at the radar. 2. Press R (nearest enemy) repeatedly. 3. Press T until the prize is selected; read the MFD target page and the target brackets. 4. In `rocket-vs-saucer`, compare your wingmen's and the saucers' radar blips. |
| Expected | 1: the crippled saucer is cyan with a ring; enemies red; the asteroid yellow (neutral). 2: R never selects the prize while an enemy is detectable. 3: T reaches it; the MFD shows `OBJECTIVE: PROTECT` under its name and the bracket label starts `PROTECT`. 4: wingmen and your station green, saucers red. |

### MT-2-29 — Cockpit text legibility

| Field | |
|---|---|
| Scenario | `rocket-vs-saucer` and `systems-trial` (default), cockpit (3D) view and exterior view, at full screen and in a small window |
| Steps | 1. Read the throttle/speed line at the top left. 2. Read the dial labels (SPD NRG SHD HUL), the power labels and the system lamps. 3. Select a target and read the MFD. |
| Expected | All text is readable in both views; dials carry labels in the cockpit; the lamps rearrange into rows that fit their panel; long MFD lines end in `..` rather than shrinking the page. |

### MT-2-30 — Top display bar and shield rings

| Field | |
|---|---|
| Scenario | `duel-wraith` (interceptor) flown in a Lightning, Firestar and Avenger (the three cockpits); `rocket-vs-saucer` (default), cockpit view |
| Steps | 1. Read the top bar at start. 2. Throttle up, use afterburner. 3. Let the Wraith shoot your nose, then your tail. 4. Lower shield power (F10) and watch the power strip. |
| Expected | 1: the message sits in the lit band; `THR … m/s` in the left strip; `B-x S-x F100 A100` and `SYSTEMS OK` in the right strip; nothing overlaps the bar's dividers. 2: the throttle line updates and shows `BURN`. 3: the front scope's ring turns amber/red as the fore shield drops, then the rear's; a downed facing blinks red. 4: the power strip's letters change; a damaged system appears in the systems strip in amber/red. |

### MT-2-31 — Point defence

| Field | |
|---|---|
| Scenario | `outpost-strike` / `base-assault` (stations), `duel-dreadnought` (default) |
| Steps | 1. Lock a missile on the station or dreadnought from about 3 km and fire several. 2. Fire a parallax / decoy rocket near it. 3. Watch its energy on the Target MFD while it shoots. |
| Expected | 1: short tracers flash from the target towards your missiles inside about 1 km with the `point_defence` sound; roughly a third to two-fifths of shots destroy a missile, so some missiles still get through. 2: the guns also shoot at decoys. 3: each shot costs a little energy. Missile blasts show their own explosion effect (and sound, where the effect has one). |

### MT-2-32 — Sensor and jamming probes

| Field | |
|---|---|
| Scenario | `probe-net` in both campaigns |
| Steps | 1. At the start, look at the radar. 2. Fly towards the hostile jamming probe; watch the radar and try a missile lock inside 2.5 km of it. 3. Destroy the jamming probe and lock again. 4. Destroy your own sensor probe (or let the enemy do it). 5. Have a cloaked enemy in range (`duel-shade` / `duel-raider-saucer`). |
| Expected | 1: enemies around your sensor probe, 7 km ahead, already show on the radar, beyond your own radar range. 2: inside the jamming radius distant contacts disappear (half range) and the lock takes about twice as long. 3: normal again. 4: the far contacts vanish. 5: a cloaked enemy beyond its cloak range does not show on the radar, probe or not. |

### MT-2-33 — AI pilots use cloak, ECM and power

| Field | |
|---|---|
| Scenario | `duel-raider-saucer` (default), `duel-shade` (interceptor), `rocket-vs-saucer` |
| Steps | 1. Watch the raider saucers / Shade as they close in. 2. Fire missiles at enemies (and at the dreadnought or Guard pilots). 3. Damage an enemy below half hull and watch its shots. |
| Expected | 1: they stay cloaked (off the radar) until about 2 km from their target, then decloak to fire. 2: ships with ECM switch it on while your missiles are coming (your missiles lose lock more often). 3: hurt pilots favour shields: their shields recover faster and their beam fire slackens (slower capacitor recharge). |

### MT-2-34 — Text keys and a translation addon

| Field | |
|---|---|
| Steps | 1. Run the default campaign and read ship and scenario names. 2. Create `mods/default-de/` with `pack.yaml` (`kind: addon`, `targets: [default]`) and `text/de/ships.yaml` renaming `ship.comet.name`. 3. Run with `--language de`, then set `game: {language: de}` in `settings.yaml` and run without the option. 4. Add a rule with `name: "@ship.nope.name"` and run `--check`. 5. With the CD: `--check` in the interceptor campaign. |
| Expected | 1: names read normally (no `@` keys showing). 2–3: the Comet has the new name; every other string stays English (fallback to `text/en/`). 4: `--check` reports the missing key; in game it shows as the key. 5: the summary counts the texts, including the 3 645 imported `orig.*` strings. |

## Stage 3 results

App 0.3.0 (main `d7553f5`); MT-3-13 – MT-3-18 cover the interlude's playtest fixes in app 0.3.1
(main `c583659`); MT-3-19 – MT-3-23 cover the tablet console C1 (app 0.4.0, main `dfff71b`), and
MT-3-24 the lit-shader fix (0.4.1) and the `resources/` layout (0.4.2, main `bf7b7ce`). MT-3-19 was revised for
pairing from the launcher on the sixth digit (0.4.7, main `c42d773`); MT-3-25 covers Simple physics (0.4.6, main
`9671555`) MT-3-26 keeping the tablet awake (0.4.8, main `f1c8be8`) MT-3-27 press feedback and hit static (0.4.9) and MT-3-28 the start-key guard (0.4.10, main `4edc9d7`); MT-3-29 the two console layouts and tiles (C2, 0.4.11, main `db2f264`), MT-3-30 the target view (C3, 0.4.14, main `e51eca9`), MT-3-31 the map and tap to target (C4, 0.4.15, main `e2b5012`) and MT-3-32 the console themes (C2b, 0.5.0, main `0a1c340`); MT-3-33 – MT-3-36 the hazards (0.5.1, main `70d68e2`), MT-3-37 – MT-3-44 the environments, atmospheric flight, terrain, sky, fog and atmosphere HUD (0.6.0, main `af003f6`) MT-3-45 – MT-3-46 the ground installations (0.6.1, main `de417df`), MT-3-47 – MT-3-50 the radio voices (0.6.2, main `5bdb47f`), MT-3-51 – MT-3-54 the simulator (0.6.3, main `1d13b59`) and MT-3-55 – MT-3-59 the five new default missions (0.6.4, main `3866c34`) — their look, sound and feel could not be judged from the agent environment, so they need the user. MT-3-67 covers Tier 2 scripts (the scripted saucer ace) and MT-3-68 – MT-3-70 terrain detail textures, scatter and the draw-call index fix (app 0.18.0, main `040ca26`, `4a0bd03`, merged in `55999cb`). Each mission case: fly it once to a **win** and once to a **loss**, and read the
**debrief** each time.

| ID | Case | Scenario | Result | Date | Tester / platform | Notes |
|---|---|---|---|---|---|---|
| MT-3-01 | `defend_station` | Mission (default) | not run | | | |
| MT-3-02 | `convoy_ambush` | Mission (default) | not run | | | |
| MT-3-03 | `construction_defence` | Mission (default) | not run | | | |
| MT-3-04 | `intercept_scouts` | Mission (default) | not run | | | |
| MT-3-05 | `xcom_base_defense` | Mission (interceptor) | not run | | | Needs original data |
| MT-3-06 | `defend_freighter_convoy` | Mission (interceptor) | not run | | | Needs original data |
| MT-3-07 | `deep_space_encounter` | Mission (interceptor) | not run | | | Needs original data |
| MT-3-08 | `attack_alien_outpost` | Mission (interceptor) | not run | | | Needs original data |
| MT-3-09 | `destroy_alien_probe` | Mission (interceptor) | not run | | | Needs original data |
| MT-3-10 | Launcher mission list and scrolling | Launcher | not run | | | |
| MT-3-11 | `--mission` and retry from the debrief | — | not run | | | |
| MT-3-12 | Soak baseline | `--soak <mission>` | not run | | | Expected numbers below |
| MT-3-13 | Drift readout and flight-path marker | `rocket-vs-saucer` (default) | not run | | | |
| MT-3-14 | Shot streaks while drifting and turning | `rocket-vs-saucer` (default) | not run | | | Also `bolt_frame: ship` |
| MT-3-15 | Distant dots and rim light | `rocket-vs-saucer`; a mission | not run | | | Both campaigns |
| MT-3-16 | Brightness setting | any | not run | | | |
| MT-3-17 | The `killed` debrief | `defend_station`; `xcom_base_defense` | not run | | | |
| MT-3-18 | Keys overlay | any | not run | | | |
| MT-3-19 | Console: pairing from an iPad | Launcher and any scenario, with `--console` | not run | | | Needs the user. Revised for app 0.4.7: pairing from the launcher, the code accepted on the sixth digit; checked in headless Chrome against a live server (paired, 9 groups, 65 buttons, "Not flying (launcher)") |
| MT-3-20 | Console: hold and tap buttons | `rocket-vs-saucer` (default) | not run | | | Needs the user |
| MT-3-21 | Console: features not fitted | `rocket-vs-saucer`; `systems-trial` (default) | not run | | | Needs the user |
| MT-3-22 | Console: reconnecting and letting go | `rocket-vs-saucer` (default) | not run | | | Needs the user |
| MT-3-23 | Console: throttle slider | `rocket-vs-saucer` (default) | not run | | | Needs the user |
| MT-3-24 | Original data from `resources/xcom` or `resources/xcom-cd`; start-up without a shader error | Launcher | not run | | | App 0.4.1 / 0.4.2; needs original data for steps 2–4 |
| MT-3-25 | Simple physics for beginners | Launcher; `rocket-vs-saucer` (default) | not run | | | App 0.4.6 |
| MT-3-26 | Console: the tablet stays awake | any, with `--console` | not run | | | App 0.4.8; needs an iPad. Checked in headless Chrome only (localhost: wake lock; LAN address: video) |
| MT-3-27 | Console: press feedback and hit static | `rocket-vs-saucer` (default), with `--console` | not run | | | App 0.4.9; hit static confirmed by the user (2026-11-11): works well |
| MT-3-28 | No shot from the start key | Launcher; any mission | not run | | | App 0.4.10 |
| MT-3-29 | Console: two layouts and function-group tiles | `systems-trial` (default), with `--console` | not run | | | App 0.4.11; needs an iPad. Checked in Chrome over the LAN address only |
| MT-3-30 | Console: the target view | `mixed-dogfight` (default), with `--console` | not run | | | App 0.4.14; needs an iPad. Checked in Chrome (software WebGL) only |
| MT-3-31 | Console: map views, gestures and tap to target | `mixed-dogfight` (default), with `--console` | not run | | | App 0.4.15; needs an iPad. Checked in Chrome only |
| MT-3-32 | Console: themes per campaign and per cockpit | Launcher; `rocket-vs-saucer` (default); `combat-test` (`interceptor`), with `--console` | not run | | | App 0.5.0; needs an iPad and, for steps 4–6, original data. Checked in Chrome only |
| MT-3-33 | Hazard: asteroid field | `hazard-asteroids` (default) | not run | | | App 0.5.1; needs the user |
| MT-3-34 | Hazard: black hole | `hazard-black-hole` (default) | not run | | | App 0.5.1; needs the user |
| MT-3-35 | Hazard: minefield in an ion storm | `hazard-minefield` (default) | not run | | | App 0.5.1; needs the user |
| MT-3-36 | Hazards in the `interceptor` campaign | `hazard-asteroids`, `hazard-black-hole` (interceptor) | not run | | | App 0.5.1; needs the user and original data |
| MT-3-37 | Orbit: the planet backdrop | `env-orbit` (default) | not run | | | App 0.6.0; needs the user |
| MT-3-38 | Pocket: the small arena | `env-pocket` (default) | not run | | | App 0.6.0; needs the user |
| MT-3-39 | Moon surface: sky, stars, fog and cratered terrain | `surface-moon` (default) | not run | | | App 0.6.0; needs the user |
| MT-3-40 | Dusk hills: sky, fog and hill terrain | `surface-hills` (default) | not run | | | App 0.6.0; needs the user |
| MT-3-41 | Atmospheric flight feels distinct from space (Stage 3 exit) | `surface-hills`, `surface-moon`, `rocket-vs-saucer` (default) | not run | | | App 0.6.0; needs the user |
| MT-3-42 | Landing and crashing | `surface-moon` (default) | not run | | | App 0.6.0; needs the user |
| MT-3-43 | The ceiling exit | `surface-hills` (default) | not run | | | App 0.6.0; needs the user |
| MT-3-44 | ALT / VS and the artificial horizon | `surface-moon` (default); `env-orbit` | not run | | | App 0.6.0; needs the user |
| MT-3-45 | Ground installation: defend the colony | `surface-colony` (default) | not run | | | App 0.6.1; needs the user |
| MT-3-46 | Ground installations: flak strike | `surface-strike` (default) | not run | | | App 0.6.1; needs the user |
| MT-3-47 | Voices: wingmen answer orders and status requests | `rocket-vs-saucer` (default) | not run | | | App 0.6.2; needs the user |
| MT-3-48 | Voices: a wingman lost | `rocket-vs-saucer` (default) | not run | | | App 0.6.2; needs the user |
| MT-3-49 | Voices: spoken chatter | `colony_defence` (default) | not run | | | App 0.6.2; needs the user |
| MT-3-50 | Voices: the computer voice at the debrief | any default mission; `xcom_base_defense` (interceptor) | not run | | | App 0.6.2; needs the user, and original data for step 3 |
| MT-3-51 | Simulator: the setup rows | Launcher › Simulator (both campaigns) | not run | | | App 0.6.3; needs the user |
| MT-3-52 | Simulator: Fly with environment, hazards and force | Simulator, `defend_station` (default) | not run | | | App 0.6.3; needs the user |
| MT-3-53 | Simulator: again with the same setup | Simulator (default) | not run | | | App 0.6.3; needs the user |
| MT-3-54 | Simulator: a ship that cannot enter an atmosphere | Simulator with a test addon (default) | not run | | | App 0.6.3; needs the user |
| MT-3-55 | `colony_defence` | Mission (default) | not run | | | App 0.6.4; AI soak at cadet: win at 43 s |
| MT-3-56 | `ground_strike` | Mission (default) | not run | | | App 0.6.4; AI soak at cadet: still running at 300 s |
| MT-3-57 | `outpost_raid` | Mission (default) | not run | | | App 0.6.4; AI soak at cadet: win at 99 s |
| MT-3-58 | `asteroid_hunt` | Mission (default) | not run | | | App 0.6.4; AI soak at cadet: still running at 300 s |
| MT-3-59 | `pocket_ambush` | Mission (default) | not run | | | App 0.6.4; AI soak at cadet: still running at 300 s |
| MT-3-60 | Ground to the horizon | `surface-strike` (default) | not run | | | App 0.6.7; user feedback |
| MT-3-61 | Console: the textured target | `mixed-dogfight` (default); `combat-test` (interceptor) | not run | | | App 0.6.7; checked in headless Chrome only; needs the tablet |
| MT-3-62 | AI avoidance: wingmen do not ram | `rocket-vs-saucer` (default) | not run | | | App 0.6.7; user feedback |
| MT-3-63 | AI avoidance: enemies do not ram, firing passes go on | `mixed-dogfight` (default); `defend_station` | not run | | | App 0.6.7; user feedback |
| MT-3-64 | The battle runs on before the debrief | any mission (default) | not run | | | App 0.7.4; user request |
| MT-3-65 | Action descriptions: keys overlay and tablet | any mission (default); the tablet console | not run | | | Main `bb04952` (app 0.15.1), #6 |
| MT-3-66 | Condition console in battle | `colony_defence` (default); any scenario | not run | | | App 0.16.5; #20, R-TST-009 |
| MT-3-67 | A scripted enemy: the saucer ace | `duel-saucer-ace` (default) | not run | | | App 0.18.0; #16, R-MOD-015. The soak AI pilot (`--soak duel-saucer-ace --soak-pilot ai`, 90 s) scored 0 hits either way, so this must be flown by hand |
| MT-3-68 | Terrain detail textures | `surface-moon`, `surface-hills` (default) | not run | | | App 0.18.0; #12, R-FLT-012 |
| MT-3-69 | Scattered objects on the ground | `surface-moon`, `surface-hills` (default) | not run | | | App 0.18.0; #12, R-FLT-012 |
| MT-3-70 | The whole terrain is drawn | `surface-strike`, `surface-moon` (default) | not run | | | App 0.18.0; the 28 000-index chunk fix |

### The debrief (every mission case)

| Expected | When the mission ends the battle freezes behind a panel: the headline for the result (MISSION ACCOMPLISHED / MISSION FAILED / MISSION ENDED / LEFT THE BATTLE, and YOUR CRAFT WAS DESTROYED when the player died), the mission's debrief text for it (original text by key for `interceptor`), *Kills n   Losses n   Time m:ss*, each optional objective ticked or not, and "Campaign effects (applied by the strategy layer)" listing the outcome's campaign actions. Enter (pad A) flies the mission again; Esc or L returns to the launcher. Jumping out (H) before the end gives RETREAT; being destroyed gives YOUR CRAFT WAS DESTROYED with the mission's `killed` text or none (never the lose text). |
|---|---|

### MT-3-01 — `defend_station`

| Field | |
|---|---|
| Steps | Win: defend the Guard station with your two Comet wingmen until all raiders and the late robot sentinels are destroyed. Lose: let the saucers destroy the station (dying gives *killed*, MT-3-17). |
| Expected | Raiders arrive from a random bearing 6 km beyond the station; "saucers inbound" chatter; robots arrive after 75 s ("robots" chatter); reinforcements when fewer than two raiders remain; "station hurt" chatter below 50 % hull. Win: debrief WIN with optional *station untouched* / *no losses*; campaign effects `score(station_defended)`, `salvage`, `relation(guard, +5)`. Lose: LOSE with `lose(guard_station)`, `score(station_lost)`. |

### MT-3-02 — `convoy_ambush`

| Field | |
|---|---|
| Steps | Win: protect the two cargo clippers until the hot-rods and the saucer (arrives after 40 s) are destroyed, or survive 4 minutes. Lose: let both clippers die. |
| Expected | Clippers are marked PROTECT; "ambush" chatter; "clipper lost" when one dies. Win after 4 min even with enemies left (timer). Lose: `cargo_lost`, `score(convoy_lost)`; optional *both clippers*. |

### MT-3-03 — `construction_defence`

| Field | |
|---|---|
| Steps | Win: keep the research station at 60 % (scaffolding, no guns) alive; destroy the raiders and the wave after 90 s. Lose: let it fall. |
| Expected | The station shows its `build_60` model, has no turrets or point defence; win needs all raiders destroyed and more than 95 s elapsed. Lose: `lose(construction_site)`. |

### MT-3-04 — `intercept_scouts`

| Field | |
|---|---|
| Steps | Win: destroy every scout saucer. Draw: let 3 minutes pass with scouts alive. Lose: die. |
| Expected | Scouts ahead at 5 km (count by difficulty: 2 cadet … 4 space ace). After 3 min: DRAW with the draw debrief. |

### MT-3-05 — `xcom_base_defense`

| Field | |
|---|---|
| Steps | Win: destroy all Wraiths/Spectres attacking the X-COM base (a wave after 2 min). Lose: let the base fall. |
| Expected | Launcher name and briefing are the original's text (from `LangFile1.txt`, `%s` shown as written). Debriefs are the original's win/lose texts. |

### MT-3-06 — `defend_freighter_convoy`

| Field | |
|---|---|
| Steps | Win: protect two X-COM freighters until the Wraiths are destroyed or 4 minutes pass. Lose: let both freighters die. |
| Expected | Original texts; win by timer possible; lose lists `cargo_lost`. |

### MT-3-07 — `deep_space_encounter`

| Field | |
|---|---|
| Steps | Win: destroy every alien. Lose: die. |
| Expected | Original texts; campaign effects `score(aliens_destroyed)`, `salvage` on a win. |

### MT-3-08 — `attack_alien_outpost`

| Field | |
|---|---|
| Steps | Win: destroy the alien outpost (4 km ahead, below) through its defenders. Lose: die. |
| Expected | Original texts; the defenders fight back; win as soon as the outpost is destroyed. |

### MT-3-09 — `destroy_alien_probe`

| Field | |
|---|---|
| Steps | Win: destroy the alien probe (drone) moving away at 5 km; from experienced up a Wraith escorts it. Draw: let 3 minutes pass. Lose: die. |
| Expected | Original win, draw and lose debriefs. |

### MT-3-10 — Launcher mission list and scrolling

| Field | |
|---|---|
| Steps | Open the launcher in each campaign; move down the whole list with the arrows and back up; click visible entries; select a mission. |
| Expected | After the scenarios come *Mission: …* entries in their `order`, each with its briefing as the description and the ship choice when the player chooses. The list scrolls to keep the selection near the middle, with "^ more" / "v more" markers when entries are hidden; clicking a visible entry selects it, clicking again starts it. |

### MT-3-11 — `--mission` and retry from the debrief

| Field | |
|---|---|
| Steps | `openinterceptor --no-original --mission defend_station --ship meteor`; finish the mission; press Enter; finish again; press Esc. Also try the pause menu's R during a mission, and an unknown id. |
| Expected | The mission starts directly in the Meteor; Enter restarts the same mission with the same ship; Esc returns to the launcher; R in the pause menu restarts; an unknown id shows an error. |

### MT-3-12 — Soak baseline

| Field | |
|---|---|
| Steps | For each mission: `openinterceptor --campaign <c> --soak <mission> --soak-pilot ai --seconds 400 --difficulty <level>` (interceptor with `--ship avenger`); then the passive pilot; for the defence missions also `--soak-pilot idle`. |
| Expected (baseline at `d7553f5`) | **Default, ranger, AI pilot:** `defend_station` lose at 132 s; `convoy_ambush` win at 64 s; `construction_defence` win at 97 s; `intercept_scouts` win at 72 s. Passive pilots lose or draw. **Interceptor, Super Avenger:** beginner wins all five; veteran: base defence lose, convoy win, deep space lose, outpost win, probe lose; superhuman mostly lose (three elerium torpedoes kill an Avenger: the original values 400 impact against 250 armour + 200 shield + 400 hull). Re-run after balance changes; a mission that only ever wins or only ever loses at every level needs attention. |
| Expected (AI pilot, cadet, app 0.6.4, main `3866c34`) | `colony_defence` win at 43 s; `outpost_raid` win at 99 s; `ground_strike`, `asteroid_hunt` and `pocket_ambush` make kills (counted while running since 0.6.4) but are still running at 300 s. |
| Expected (idle pilot, `c583659`) | **Default, `defend_station`:** cadet still running at 400 s (the unit test holds ≥ 150 s); ranger lose at 140 s; space ace killed at 8 s. **Interceptor, `xcom_base_defense`, beginner:** the base still has about 2 390 of 6 000 hull at 400 s; the AI pilot wins in about 75 s with the base untouched. On veteran the result is *killed* at 15–18 s (elerium torpedoes), not *lose*. |

### MT-3-13 — Drift readout and flight-path marker

| Field | |
|---|---|
| Steps | `openinterceptor --no-original --scenario rocket-vs-saucer --ship comet --view chase` (glass HUD); full throttle until about 300 m/s; throttle to 0; yaw 90° right and hold the nose there; then pitch up. Repeat in the cockpit view and with `--campaign interceptor --ship avenger`. |
| Expected | The status line reads `THR n%  <forward> m/s  X<±n> Y<±n>`. Flying straight: X and Y near 0 and the flight-path marker (a circle with ticks left, right and up) on the crosshair. After the yaw right the forward speed falls towards 0 and X becomes about −300 (drifting to the ship's left), and the marker slides to the left edge or off screen; pitching up makes Y negative. Brake (`B`) or match speed brings X and Y back to 0. |

### MT-3-14 — Shot streaks while drifting and turning

| Field | |
|---|---|
| Steps | As MT-3-13: set up a sideways drift (X about ±200), then fire beams (Enter) in the cockpit and chase views; then fire while yawing hard. Then make an addon with `flight: {bolt_frame: ship, bolt_carry: 0.5s}` and repeat. |
| Expected | Physics (default): drifting, shots streak straight out of the guns from the pilot's view (they share the drift) and do not slant across the screen. While yawing, shots leave straight from the muzzles and then stay on their line: the nose turns away from them. With `bolt_frame: ship` the shots swing round with the nose for about half a second, then fly straight. |

### MT-3-15 — Distant dots and rim light

| Field | |
|---|---|
| Steps | `rocket-vs-saucer` (default) and `combat-test` (interceptor, needs original data): let the enemies close from beyond 5 km, and fly away from them; look at them against the stars and against the sun. Fly a mission with a protected object (`defend_station`). |
| Expected | Far craft on the radar show as a dot in their radar colour (red hostile, green friendly, cyan for the protected station) that fades into the model as they come near, without a pop. Hulls seen side-on have a bright outline, dark alien hulls included. A cloaked enemy beyond sensor range shows no dot. |

### MT-3-16 — Brightness setting

| Field | |
|---|---|
| Steps | Quit; in `settings.yaml` set `graphics: {brightness: 2}`, start and look at a ship in shadow; then `0.5`; then `9`; then delete the key. |
| Expected | 2: shadowed hull areas clearly lighter, lit faces not washed out. 0.5: darker. 9 behaves as 2 (clamped). Without the key: as authored (1). The HUD and cockpit art are not affected. |

### MT-3-17 — The `killed` debrief

| Field | |
|---|---|
| Steps | `--no-original --mission defend_station --ship comet --difficulty space_ace`: fly at the raiders and let them kill you. Then `--mission xcom_base_defense --ship lightning --difficulty veteran` (needs original data) and do the same. Then let the station fall while you survive. |
| Expected | When the player dies: headline YOUR CRAFT WAS DESTROYED, no base-lost text (or the mission's own `killed` text), campaign effects those of the mission's `lose` outcomes. When the station falls with the player alive: MISSION FAILED with the lose text. |

### MT-3-18 — Keys overlay

| Field | |
|---|---|
| Steps | In any flight press `?` (Shift+/); look through the list; press `?` again. Open it with Shift+F1 and close it with Esc. Rebind afterburner in the controls menu (Esc, K) to another key and clear its pad button, then open the overlay again. Press F1 (no Shift) in flight. Open the pause menu (Esc). |
| Expected | The battle pauses under a dark panel titled KEYS listing every action under its group (Flight, Throttle and speed, Weapons, Targeting, Power and systems, Wingmen and comms, Views, Chase camera, Interface), in several columns if needed, each with its current keys then pad buttons. After the rebinding the afterburner row shows the new key and no pad button (or "unbound" with neither). `?`, Shift+F1 and Esc close it and the battle resumes. Plain F1 still selects the cockpit view. The pause menu shows a line pointing to `?` instead of a key list. In a custom cockpit F12 still opens the layout editor. |

### MT-3-19 — Console: pairing from an iPad

| Field | |
|---|---|
| Preconditions | The computer and an iPad on the same Wi-Fi (not a guest network). App 0.4.7 or later. |
| Steps | 1. Start `openinterceptor --console --no-original` and stay on the **launcher**; read the terminal line and the launcher's console status. 2. On the iPad open the URL in Safari. 3. Type a wrong code three times. 4. Reload, and type the right code **without pressing anything after the sixth digit**. 5. Start `rocket-vs-saucer` with the Comet from the launcher; watch the telemetry while flying; open the menu (Esc) in the game. 6. Quit; start again with `console: {enabled: true, port: 9000}` in `settings.yaml` and no `--console`; open `http://<address>:9000/?code=<code>` directly. 7. Quit the game with the page open, then type a code. 8. Start a second program on the same port first (for example `python3 -m http.server 9000`), then the game. |
| Expected | 1: the terminal prints `console: open http://<address>:8765 on the tablet; pairing code NNNNNN`, and the launcher shows the console's address and code. 2: the pairing page asks for the code, with the number pad. 3: each wrong code shows *wrong pairing code*; after the third the page shows *Disconnected*. 4: *Connecting…* shows as the sixth digit is typed, then the console appears at once (no Enter needed), on the launcher; the craft cell reads *Not flying (launcher)* and every group and button is shown. 5: when the battle starts the buttons reflect the Comet (*not fitted* where it lacks equipment); craft, speed, drift, hull, energy, shields, missile and target update smoothly (about 20 times a second); the bottom-left hint shows again while the menu is open. 6: the page pairs from the address alone, on port 9000, without `--console`. 7: *Could not reach the game. Is it still running?* 8: the game reports that the port is not available and runs normally without the console. |

### MT-3-20 — Console: hold and tap buttons

| Field | |
|---|---|
| Preconditions | MT-3-19 paired. |
| Steps | 1. Hold *Yaw left* (or another turn) on the iPad for two seconds, then lift the finger. 2. Hold *Afterburner*; slide the finger off the button while still touching the screen. 3. Hold *Fire beams* with an enemy ahead. 4. Tap *Next target* several times; tap a view button (cockpit, chase). 5. Hold a turn on the iPad and the opposite turn on the keyboard at the same time. |
| Expected | 1: the craft turns for as long as the button is held and stops when it is released, exactly as with the key. 2: the afterburner lights while held and goes out when the finger leaves the button. 3: beams fire continuously while held. 4: each tap moves the target once and changes the view once (no repeats). 5: the two inputs combine as two keys would; nothing sticks afterwards. |

### MT-3-21 — Console: features not fitted

| Field | |
|---|---|
| Preconditions | MT-3-19 paired. |
| Steps | 1. In `rocket-vs-saucer` with the Comet, look at the Power and systems and Weapons groups. 2. Tap a disabled button. 3. Fly `systems-trial` (default) with the Thunderbolt, then with the Meteor, re-pairing if needed. 4. Run `tools/console_client.py <address> <code>` from the computer for each craft. |
| Expected | 1: every group is shown; actions the craft has no equipment for (for example cloak, ECM, tractor, the VCT slides, missiles or beams, whichever the craft lacks) are greyed and labelled *not fitted*; all other buttons are active. 2: nothing happens. 3: the Thunderbolt's cloak button is active; the list changes with the craft (the catalogue is resent when the craft class changes). 4: the client's `not fitted:` list matches the greyed buttons. |

### MT-3-22 — Console: reconnecting and letting go

| Field | |
|---|---|
| Preconditions | MT-3-19 paired. |
| Steps | 1. Hold *Yaw left* and, while holding, close the Safari tab with the other hand. 1b. Open the page again, pair, hold *Yaw left* and turn the iPad's Wi-Fi off; time how long the craft keeps turning. 2. Turn Wi-Fi back on and reload the page. 3. Quit the game with the page open; start it again; enter the new code. 4. Pair a second device (a phone or a laptop browser) at the same time; hold a turn on one and release on the other. |
| Expected | 1: the craft stops turning as soon as the tab closes (the console's held actions are released). 1b: the craft stops turning once the game notices the connection is gone; record the delay in the notes. C1 has no keep-alive or write timeout, so after a Wi-Fi drop this may take as long as the system's TCP timeout: a delay of more than a few seconds is a finding to file. 2: the page reconnects with the remembered code and the console returns. 3: the page shows *Disconnected. Enter the code to reconnect.*; the old code is refused (*wrong pairing code*), the new one pairs. 4: both devices show telemetry; one device releasing does not release the other's held button. |

### MT-3-23 — Console: throttle slider

| Field | |
|---|---|
| Preconditions | MT-3-19 paired. |
| Steps | 1. Drag the throttle slider from 0 to 100 % and back, slowly and then quickly. 2. Change the throttle from the keyboard (or stick) while not touching the slider. 3. Set 50 % on the slider, then hold the keyboard's throttle-up key. |
| Expected | 1: the craft's throttle (HUD `THR`) follows the slider and the percentage label; no lag beyond a frame or two. 2: the slider moves to follow the game's throttle. 3: the keyboard changes the throttle from 50 % and the slider follows; the slider does not fight it while untouched. |

### MT-3-24 — Original data from `resources/xcom` or `resources/xcom-cd`; start-up without a shader error

| Field | |
|---|---|
| Preconditions | A checkout at app 0.4.2 or later. For steps 2–4, your own original data. |
| Steps | 1. With `resources/xcom/` and `resources/xcom-cd/` empty and no other data configured, start the game and run `--list`. 2. Put a CD copy in `resources/xcom-cd/`; run `--list` and the launcher. 3. Also put an installed copy in `resources/xcom/`; run `--list`. 4. Run `scripts/check.sh`; `git status`. 5. Build the app with `python3 tools/build_bundle.py` and open it from Finder. |
| Expected | Every start shows no shader error (the lit shader links; app 0.4.1) and ships are lit. 1: only the default campaign loads, with no error. 2: `interceptor` loads from the CD copy. 3: the installed copy is used (it is tried first). 4: the gate runs the original-data checks on the folder found and passes; `git status` shows nothing under `resources/xcom*`. 5: the app opens with the default campaign (`Contents/Resources/resources/default`) and the bundled mods, and finds the original data through `settings.yaml`. |

### MT-3-25 — Simple physics for beginners

| Field | |
|---|---|
| Preconditions | App 0.4.6 or later. |
| Steps | 1. Start `openinterceptor --no-original`; on the launcher set difficulty (D) to the first level and press **P** until it reads *Physics: Simple*. 2. Start `rocket-vs-saucer` with the Comet. Full throttle, then yaw 90° and hold the nose there; throttle down to 0; collide gently with the saucer. 3. Back on the launcher, press P to *Realistic* and repeat step 2. 4. Step D through the levels to the fourth (`space_ace` in the default campaign) and press P. 5. Back on the first level, quit and start again. |
| Expected | 1: the launcher's campaign line reads *Physics: Simple (P: change)*; `settings.yaml` gets `game: {physics: simple}`. 2: the HUD status line shows **SIMPLE**; the craft always travels where its nose points — after the yaw the velocity turns with the nose and the drift readout stays X 0 Y 0; at throttle 0 the craft slows to a stop; after the collision any sideways drift is gone at once. Enemy craft behave as before. 3: no SIMPLE on the HUD; the craft drifts after the yaw, as in MT-3-13. 4: on the second and third levels Simple is still offered; on the fourth the line reads *Physics: Realistic (always, at this level)*, P does nothing and the HUD shows no SIMPLE. 5: the choice is remembered. |

### MT-3-26 — Console: the tablet stays awake

| Field | |
|---|---|
| Preconditions | MT-3-19 paired, on an iPad over plain http. iPad Auto-Lock set to its shortest time (for example 30 seconds). App 0.4.8 or later. |
| Steps | 1. Pair, then leave the iPad untouched on the console page for three times the Auto-Lock time, on the launcher and then in a battle. 2. Read the telemetry's **Tablet** cell. 3. Switch to another app and back to Safari; wait again. 4. Lock the iPad, unlock it and return to the page; tap once if the cell asks. 5. Repeat step 1 in a desktop browser opened on `http://127.0.0.1:8765` on the game's computer. |
| Expected | 1: the iPad's screen does not dim or lock while the page is open. 2: the cell reads *screen kept awake* (the silent video; Safari offers no wake lock over http). No video is visible and no sound plays. 3 and 4: after returning, the cell again reads *screen kept awake* (at most after one tap, when it says *tap the screen to keep it awake*), and the screen stays on. 5: the cell reads *screen kept awake (wake lock)*. If the iPad still sleeps, record it as a finding; the user-guide fallback is Settings › Display & Brightness › Auto-Lock. |

### MT-3-27 — Console: press feedback and hit static

| Field | |
|---|---|
| Preconditions | MT-3-19 paired, in `rocket-vs-saucer` with the Comet. App 0.4.9 or later. |
| Steps | 1. Hold *Yaw left* for two seconds, then release. 2. Tap *Next target* quickly, several times. 3. Let the saucer shoot you while your shields are up. 4. Let it keep shooting until hits reach the hull. 5. Fly clear and watch the console for a while without being hit. |
| Expected | 1: the button fills with its border colour and its text turns black for the whole hold, and returns to normal on release. 2: every tap visibly lights the button (at least about 0.15 s), even a very quick one. 3: each shield hit shows a light burst of static on the console, about 0.4 s, fading out. 4: hull hits show a stronger static burst. 5: no static without hits; the buttons stay readable during the effect. |

Hit static (steps 3–5): confirmed by the user, 2026-11-11 — "Hit static - correct, works well now". The full case is still to be recorded as run.

### MT-3-28 — No shot from the start key

| Field | |
|---|---|
| Preconditions | App 0.4.10 or later. |
| Steps | 1. In the launcher choose `defend_station` (default) and press **Enter**, holding it for a second. 2. Release Enter, then press it again. 3. Open the menu (Esc) and restart (R); then end the mission and press Enter on the debrief, holding it. 4. With a gamepad, start a mission with **A** and keep it held; release it and press again. 5. Start a mission while holding the fire mouse button (mouse flight on). |
| Expected | 1: no beam fires at the start, however long Enter is held. 2: the second press fires normally. 3: the retried mission starts without a shot. 4: no A action in flight until A is released and pressed again. 5: no shot until the mouse button is released and pressed again. |

### MT-3-29 — Console: two layouts and function-group tiles

| Field | |
|---|---|
| Preconditions | MT-3-19 paired, on an iPad in landscape, in `systems-trial` (default) with a craft that lacks some equipment (for example no cloak or no missiles). App 0.4.11 or later. |
| Steps | 1. Tap **All-in-one**, then **Cockpit** at the top. 2. Reload the page. 3. Open the address with `?mode=allinone`. 4. In Cockpit: read the HUD strip, the shield rings and the display console while flying, firing and taking hits. 5. Tap the shield balance buttons **Fore**, **Equal**, **Aft**. 6. Drag the beam and shield power sliders. 7. Tap the **Weapons** tile, then its title again, then the **Flight** tile's title while Weapons is open. 8. Look at the tiles' status cards. |
| Expected | 1: the layout switches at once; both show live values. 2: the last layout chosen comes back. 3: All-in-one is shown. 4: the strip shows speed, drift, throttle, hull, energy, target and status; the rings fill and colour with the shields; the display console shows the target's data. 5: the game's shield balance changes, and the button that matches it is lit. 6: the levels change in the game's power readout within the budget; a slider moves back if the budget does not allow it. 7: Weapons opens a full-width strip of its buttons and the other tiles fold to their titles; tapping its title closes the strip and all cards show; tapping Flight switches the strip to Flight. 8: a group with missing equipment says how many controls are *not fitted*; those buttons are greyed and cannot be pressed. Everything fits the iPad screen without scrolling sideways. |

### MT-3-30 — Console: the target view

| Field | |
|---|---|
| Preconditions | MT-3-19 paired, Cockpit layout, Target tab, in `mixed-dogfight` (default). App 0.4.14 or later. |
| Steps | 1. Without a target, look at the view. 2. Target a scout saucer (`next_target` until one is selected). 3. Turn so that it flies across your nose, then fly behind it, then let it come at you head-on. 4. Cycle to a craft of another class (a hotrod, then the hauler). 5. Reload the page and pair again while a target is selected. |
| Expected | 1: the view is empty; the data reads *No target*. 2: within a moment the saucer's model appears, flat-shaded in a few colours that match its look, lit from the upper left. 3: the model turns as its true orientation relative to your craft changes: side-on when crossing, tail towards you when you are behind it, nose towards you head-on; the motion is smooth (20 updates a second). 4: the model changes to the new class each time; switching back to an earlier class is immediate. 5: the model appears again after pairing. No stutter in the game while a model is sent. |

### MT-3-31 — Console: map views, gestures and tap to target

| Field | |
|---|---|
| Preconditions | MT-3-19 paired, Cockpit layout, **Map** tab, in `mixed-dogfight` (default). App 0.4.15 or later. |
| Steps | 1. Look at the map in the **Behind** view, then **Top**, then **Side**. 2. Drag with one finger left, right, up and down. 3. Pinch in and out. 4. Fly so that enemies are above and below you. 5. Tap an enemy's mark on the map. 6. Tap a row of the list beside the map. 7. Tap a contact just as it leaves radar range (fly away from a distant one). 8. Switch to the Target tab and watch the message lines while fighting. |
| Expected | 1: range rings at a quarter, half and full radar range on a grid at your height; your craft at the centre; in Top, ahead is up the screen. 2: the view orbits around you smoothly. 3: the map zooms in and out (within limits). 4: each contact has a stalk to the grid, up or down; colours: green friendly (your wingman), red hostile, yellow neutral, blue an objective; stations are squares; labels show name and range in km; a short tick points where each will be in two seconds. 5 and 6: the game's target changes to that craft at once (the HUD and the Target tab show it, and the contact is ringed on the map and highlighted in the list). 7: a contact no longer on radar is not targeted. 8: the last four lines of the game's message log appear under the target data, in step with the cockpit's message line. |

### MT-3-32 — Console: themes per campaign and per cockpit

| Field | |
|---|---|
| Preconditions | MT-3-19 paired on an iPad. App 0.5.0 or later. For steps 4–6, original data for the `interceptor` campaign. |
| Steps | 1. Start the game with the default campaign and pair from the launcher. 2. Start `rocket-vs-saucer` (default). 3. Press a few buttons, open a tile, look at the map and the shield rings. 4. Start the game with the `interceptor` campaign and pair again from the launcher. 5. Fly `combat-test` in the Lightning (cockpit A), then the Firestar (cockpit B), then the Avenger (cockpit C). 6. Return to the launcher. |
| Expected | 1–3: the art-deco look: brass lines on midnight panels, cream text, amber values, a Futura-like font, small corners; a pressed button fills with brass; every control keeps its label and stays readable. 4: the green instrument look on a dark background. 5: the frames and highlights take each cockpit's tint — olive bronze for A, steel blue for B, red for C — as each battle starts. 6: the base look of the current campaign. No original image appears anywhere on the console. |

### MT-3-33 — Hazard: asteroid field

| Field | |
|---|---|
| Preconditions | App 0.5.1 or later; `--no-original` is enough. |
| Steps | 1. Start `hazard-asteroids` (default) in any craft. 2. Fly into the field; watch the radar as you approach. 3. Shoot an asteroid until it breaks up. 4. Fly into one at moderate speed. 5. Quit and start the scenario again. |
| Expected | 1: 45 asteroids tumble slowly ahead, none near your start. 2: asteroids appear on the radar only once within radar range, not from the start; the two saucers fly among them. 3: hits land and the asteroid is destroyed with its explosion and debris. 4: a collision with its sound and damage. 5: the field is laid out the same way every time. |

### MT-3-34 — Hazard: black hole

| Field | |
|---|---|
| Preconditions | App 0.5.1 or later. |
| Steps | 1. Start `hazard-black-hole` (default). 2. Look towards the hole (ahead and slightly below). 3. Cut the throttle and let it pull you in, watching the speed. 4. Before the core, turn away and burn out with the afterburner. 5. Watch the saucers for a few minutes. 6. Finally, fly into the black core. |
| Expected | 2: a black sphere hides the stars behind it, ringed by a slowly turning ring of orange glows. 3: the speed towards it grows, faster the closer you get. 4: you can still escape outside the core with full thrust. 5: the saucers fight but veer away from the hole; none falls in. 6: your craft is destroyed as it crosses the core's edge, and missiles fired near it curve towards it. |

### MT-3-35 — Hazard: minefield in an ion storm

| Field | |
|---|---|
| Preconditions | App 0.5.1 or later. |
| Steps | 1. Start `hazard-minefield` (default). 2. Read the first message. 3. Watch the radar while flying towards the hauler ahead. 4. Try a missile lock on a mine or on the hauler. 5. Fly close to a mine. |
| Expected | 2: `ION STORM: SENSORS AT 50%` at the start. 3: contacts appear at about half the usual radar range, so the mines show up late. 4: the lock builds visibly slower than in `rocket-vs-saucer`. 5: the mine goes off as in the Stage 2 mine cases. |

### MT-3-36 — Hazards in the `interceptor` campaign

| Field | |
|---|---|
| Preconditions | App 0.5.1 or later; original data for the `interceptor` campaign. |
| Steps | 1. Start `hazard-asteroids` (interceptor). 2. Read the first message and watch the radar. 3. Start `hazard-black-hole` (interceptor) and fight the Wraith and the Spectre. |
| Expected | 1: the original's asteroid model fills the belt and tumbles. 2: `ION STORM: SENSORS AT 40%`; the radar range is short. 3: the black core and accretion ring as in MT-3-34; the aliens steer clear of the hole. |

### MT-3-37 — Orbit: the planet backdrop

| Field | |
|---|---|
| Preconditions | App 0.6.0 or later. |
| Steps | 1. Start `env-orbit` (default). 2. Look around, down and to the right. 3. Fight the two saucers. 4. Return to the launcher. |
| Expected | 2: a large blue planet below and ahead, lit on the sun's side with a darker limb, behind the stars and all craft. Flight is ordinary space flight. 4: the launcher and any other scenario show plain black space (no planet carried over). |

### MT-3-38 — Pocket: the small arena

| Field | |
|---|---|
| Preconditions | App 0.6.0 or later. |
| Steps | 1. Start `env-pocket` (default). 2. Note the purple planet behind you. 3. Fly straight out at full speed. |
| Expected | 2: a purple planet fills a large part of the sky behind the start. 3: within about 12 km of the centre the flight is halted with `ARENA BOUNDARY` (much sooner than in other scenarios). |

### MT-3-39 — Moon surface: sky, stars, fog and cratered terrain

| Field | |
|---|---|
| Preconditions | App 0.6.0 or later. |
| Steps | 1. Start `surface-moon` (default). 2. Look at the sky up, at the horizon and down. 3. Fly low over the ground towards the far edge. 4. Look at a distant crater and fly towards it. |
| Expected | 2: a dark violet sky shading to a lighter mauve horizon, stars showing faintly through; grey, cratered ground below, lit by the sun, with darker steep crater walls and raised rims. 3: the ground fades into the fog colour with distance; no hard terrain edge is visible before the fog. 4: the crater gains detail and colour as you near it; no seams or holes in the ground; no flicker. |

### MT-3-40 — Dusk hills: sky, fog and hill terrain

| Field | |
|---|---|
| Preconditions | App 0.6.0 or later. |
| Steps | 1. Start `surface-hills` (default). 2. Look around. 3. Fly low through the valleys. |
| Expected | 2: a warm dusk sky — deep blue above, orange at the horizon — with almost no stars; rolling green-brown hills with darker slopes. 3: hills ahead fade in out of an orange haze; the hills block the view of craft behind them. |

### MT-3-41 — Atmospheric flight feels distinct from space (Stage 3 exit)

| Field | |
|---|---|
| Preconditions | App 0.6.0 or later; Realistic physics (MT-3-25). |
| Steps | 1. In `surface-hills` with a Comet, fly level at full throttle, note the top speed; then cut the throttle. 2. Slow to under 120 m/s and hold the nose level. 3. Bank to 60° and pull. 4. Repeat 1 – 3 in `surface-moon`. 5. Compare with the same manoeuvres in `rocket-vs-saucer` (space). 6. Watch a saucer in `surface-hills`. |
| Expected | 1: the top speed is lower than in space; with the throttle cut the craft slows down by itself. 2: below the stall speed the craft sinks (VS negative) even with the nose level. 3: the craft turns by banking and loses some height if not pulled harder. 4: on the moon the top speed is higher, stalling needs more speed but the sink is slow (low gravity). 5: in space nothing slows or pulls the craft — the difference is plain. 6: saucers hover and do not sink. Record the developer's verdict on "feels distinct from space". |

### MT-3-42 — Landing and crashing

| Field | |
|---|---|
| Preconditions | App 0.6.0 or later. |
| Steps | 1. In `surface-moon`, descend to a flat crater floor and touch down gently (under 25 m/s of sink), wings level. 2. Take off again. 3. Dive into the ground steeply at speed. 4. Touch down gently but rolled over 60°. |
| Expected | 1: the craft lands: it stops sinking, slides to a halt, no damage, no collision sound. 2: it can climb away. 3: a crash: collision sound, heavy damage (or destruction at high speed), a bounce. 4: a crash, although slow, because the craft is not upright. |

### MT-3-43 — The ceiling exit

| Field | |
|---|---|
| Preconditions | App 0.6.0 or later. |
| Steps | 1. In `surface-hills`, climb steeply at full throttle, watching ALT. 2. Pass a height of 7 km (ALT plus the ground's height; the hills reach 1.4 km). |
| Expected | 2: the battle ends for you as by a hyperspace jump, with `LEFT THE ATMOSPHERE` in the message log (the `retreat` path in a mission). |

### MT-3-44 — ALT / VS and the artificial horizon

| Field | |
|---|---|
| Preconditions | App 0.6.0 or later. |
| Steps | 1. In `surface-moon`, read the status line while climbing and diving. 2. Fly over a crater rim and down into the crater at constant height. 3. Look at the forward view while pitching up and down and rolling. 4. Switch to chase and cockpit views. 5. Start `env-orbit`. |
| Expected | 1: `ALT n  VS ±n` after the speed: VS positive climbing, negative diving. 2: ALT changes with the ground below although your height does not. 3: a level horizon line ahead with rungs at ±10° and ±20°, labelled; the horizon line stays level with the real horizon as you roll, and the rungs move as you pitch. 4: the instruments stay readable in each view. 5: no ALT, VS or horizon in space. |

### MT-3-45 — Ground installation: defend the colony

| Field | |
|---|---|
| Preconditions | App 0.6.1 or later. |
| Steps | 1. Start `surface-colony` (default). 2. Find the colony (protected) on the ground ahead. 3. Fight off the two raider saucers. 4. Let a saucer attack the colony. |
| Expected | 2: the colony sits on the moon's surface — neither floating above it nor buried — in the objective colour with a PROTECT label and radar ring. 3 – 4: the saucers attack it; hits on it are shown; it does not move or fall. |

### MT-3-46 — Ground installations: flak strike

| Field | |
|---|---|
| Preconditions | App 0.6.1 or later. |
| Steps | 1. Start `surface-strike` (default). 2. Locate the three flak batteries on the hillside ahead. 3. Fly low and slow past one. 4. Attack fast and keep moving; destroy all three. |
| Expected | 2: each battery sits on the ground where it stands, at different heights on the slope. 3: the batteries turn and fire death rays at you across a wide arc. 4: each can be destroyed; the turret stops firing when destroyed. |

### MT-3-47 — Voices: wingmen answer orders and status requests

| Field | |
|---|---|
| Preconditions | App 0.6.2 or later; default campaign; sound on. |
| Steps | 1. Start `rocket-vs-saucer` in any ship (your two Comet wingmen have the `guard_pilot` voice). 2. Open the comms menu (`]`) and give each order in turn: 1 fire at will, 2 attack my target, 3 ignore my target, 4 evasive, 5 retreat. 3. Ask for a status report (6). 4. Repeat a few orders. |
| Expected | 2: each order plays the short *acknowledge* radio chirp, as well as the order's message line. 3: the status request plays the different *status* chirp, with one message line per wingman. 4: the radio answers every time; nothing plays when no wingman is alive. |

### MT-3-48 — Voices: a wingman lost

| Field | |
|---|---|
| Preconditions | App 0.6.2 or later; default campaign. |
| Steps | 1. Start `rocket-vs-saucer`. 2. Order the wingmen to attack (`]`, 2) and let the saucers destroy one (stay back). 3. Let the second be destroyed too. |
| Expected | 2: when the first wingman is destroyed, the *down* clip plays (said by the surviving wingman). 3: when the last one is destroyed, nothing is said — nobody is left to say it. |

### MT-3-49 — Voices: spoken chatter

| Field | |
|---|---|
| Preconditions | App 0.6.2 or later (the mission from 0.6.4). |
| Steps | 1. Start *Mission: Colony defence*. 2. Wait for the first chatter line (about 3 s). 3. Let the colony fall below half hull. |
| Expected | 2: "Colony control: saucers on the horizon, coming in low!" on the message line, with a radio clip playing at the same moment. 3: "we're taking hits" appears with no clip (that line has no `voice:`). |

### MT-3-50 — Voices: the computer voice at the debrief

| Field | |
|---|---|
| Preconditions | App 0.6.2 or later. Step 3 needs original data. |
| Steps | 1. Win any default mission (`intercept_scouts` is quick). 2. Lose one, or be shot down, or jump out (H). 3. In the `interceptor` campaign, win and lose `xcom_base_defense`. 4. In the `interceptor` campaign, give wing orders in `flight-test`. |
| Expected | 1: the *mission win* sting plays once as the debrief appears. 2: the *mission fail* sting plays once for lose, killed, draw or retreat. 3: the original computer voice says the mission was accomplished, or failed. 4: the wingmen answer silently (their pilot clips are not mapped yet; R-MSN-007 Open note). |

### MT-3-51 — Simulator: the setup rows

| Field | |
|---|---|
| Preconditions | App 0.6.3 or later. |
| Steps | 1. Open the launcher (default campaign); the selection starts on the first scenario. Move up to *Simulator (set up a mission and fly it)* and press Enter. 2. Move through every row with Up/Down; change each with Left and Right. 3. Choose a mission whose player craft is fixed, if the campaign has one. 4. Esc. 5. Tab to `interceptor` (original data) and open the simulator again. |
| Expected | 1: the SIMULATOR screen, rows Mission, Ship, Environment, Asteroids, Minefield, Black hole, Ion storm, Enemy force, Fly; the chosen row highlighted; the mission's briefing below. 2: Mission cycles every mission (briefing follows); Ship the playable ships; Environment "<id> (the mission's)" or "open space", then each environment; the four hazards on/off; Enemy force x0.5, x1, x1.5, x2; all wrap. 3: Ship shows "(the mission's own)". 4: back to the launcher. 5: the interceptor's missions; a hazard the campaign has no class for reads "(none in this campaign)" and does not change. |

### MT-3-52 — Simulator: Fly with environment, hazards and force

| Field | |
|---|---|
| Preconditions | App 0.6.3 or later; default campaign. |
| Steps | 1. Simulator: `Defend the station`, Comet, defaults; Fly. 2. Again with Environment `moon_surface`, all four hazards on, force x2. 3. Again with force x0.5 and `orbit`. |
| Expected | 1: the mission exactly as from the launcher. 2: the battle is over the moon (sky, craters, ALT/VS); asteroids and mines ahead, a black hole far ahead and below whose pull you feel when you approach, "ION STORM: SENSORS AT 40%" at the start; about twice the raiders (and robots) of a normal run, while your two wingmen and the station are unchanged. Note where the station sits: static objects other than ground installations are neither lifted nor set down over a terrain, so a space mission's station may sit partly inside a hill or crater rim — record what you see. 3: a planet in the sky; about half the raiders, never none. |

### MT-3-53 — Simulator: again with the same setup

| Field | |
|---|---|
| Preconditions | App 0.6.3 or later. |
| Steps | 1. Fly a simulator setup with a non-default environment and a hazard. 2. Finish the battle (win, lose or die) and press Enter at the debrief. 3. During that battle, open the pause menu and press R. 4. Esc or L from the debrief. |
| Expected | 2 – 3: the same mission starts again with the same ship, environment, hazards and force (not the unmodified mission). 4: back to the launcher. |

### MT-3-54 — Simulator: a ship that cannot enter an atmosphere

| Field | |
|---|---|
| Preconditions | App 0.6.3 or later. A test addon `mods/default-noair/` with `pack.yaml` (`kind: addon`, `targets: [default]`) and `rules/ships.yaml` setting `ships: {meteor: {atmospheric: false}}`. |
| Steps | 1. Simulator: a mission that lets you choose, Ship Meteor, Environment `dusk_hills`; Fly. 2. Change any row. 3. Environment `orbit`; Fly. 4. Remove the addon. |
| Expected | 1: nothing starts; "The Meteor cannot enter an atmosphere: choose another ship or environment." in orange under the rows. 2: the message clears. 3: the battle starts (space is fine). |

### MT-3-55 — `colony_defence`

| Field | |
|---|---|
| Steps | Win: keep the Guard colony on the moon alive and destroy every raider and the reinforcements that come after 90 s. Lose: let the saucers destroy the colony. Also be shot down once. |
| Expected | Over `moon_surface`; the colony 3 km ahead, set down on the ground, marked PROTECT; raiders 7 km beyond it, starting at least 300 m above the ground; "Colony control: saucers on the horizon" with a radio clip; "taking hits" below 50 %. Win: `score(colony_defended)`, `relation(guard, +5)`, optional *colony untouched*. Lose: `lose(guard_colony)`, `score(colony_lost)`. Killed: "Your rocket was shot down." |

### MT-3-56 — `ground_strike`

| Field | |
|---|---|
| Steps | Win: destroy every flak battery in the hills (3 at cadet … 6 at space ace). Draw: let 6 minutes pass. Also be shot down once. |
| Expected | Over `dusk_hills`; the batteries spread along the slopes 4 km ahead, on the ground, firing at you; two scout saucers arrive after 60 s ("saucers inbound"); "Flak batteries ahead" at the start. Win: `score(flak_destroyed)`, the flak win text. After 6 min: DRAW with "Some batteries still stand". |

### MT-3-57 — `outpost_raid`

| Field | |
|---|---|
| Steps | Win: destroy the Dominion outpost with your two Meteor wingmen. Also be shot down once, and jump out once. |
| Expected | In `orbit` (planet backdrop); the outpost 5 km ahead with guards (raider saucers, robot sentinels) around it; win when the outpost is destroyed, whatever guards remain: `score(outpost_destroyed)`, `salvage`. Killed and retreat show their own texts. |

### MT-3-58 — `asteroid_hunt`

| Field | |
|---|---|
| Steps | Win: find and destroy every scout among the asteroids. Draw: let 5 minutes pass. |
| Expected | Open space with 50 turning cosmium asteroids in a 5 km field ahead, shown on radar only within range; the scouts spread among them. Win: `score(scouts_destroyed)`; after 5 min: DRAW. |

### MT-3-59 — `pocket_ambush`

| Field | |
|---|---|
| Steps | Win: destroy every hot-rod. Also be shot down once. |
| Expected | The `pocket` environment (a 12 km arena under a purple planet); "ION STORM: SENSORS AT 65%" at the start and a shorter radar range; hot-rods 3 km away. Win: `score(raiders_destroyed)`, `relation(raiders, -5)`. |

### MT-3-60 — Ground to the horizon

| Field | |
|---|---|
| Preconditions | App 0.6.7 or later. |
| Steps | 1. Start `surface-strike` (default). 2. Climb to 3 km and look all round, then to the edge of the fog. 3. Fly straight in one direction for well over 15 km (past the field's edge), low over the ground. 4. Fly into a hill beyond the edge. |
| Expected | 1–2: ground everywhere up to the fog; no edge, gap or wall where the field ends. 3: the hills continue as a mirror image of the field; no seam, no step and no flicker where tiles meet; the frame rate stays smooth. 4: a hill beyond the edge is solid: the craft crashes or lands exactly where the drawn ground is (collision and drawing agree). |

### MT-3-61 — Console: the textured target

| Field | |
|---|---|
| Preconditions | MT-3-30 passes. App 0.6.7 or later. |
| Steps | 1. Default campaign, `mixed-dogfight`: target a scout saucer, then a hot-rod. 2. `interceptor` campaign (original data), `combat-test`: target an alien fighter and a station. 3. Cycle quickly between classes. |
| Expected | 1–2: the Target view shows the craft with its own textures, not flat colours: markings and panels where they are in the game, wrapped correctly (no stretched or smeared faces); for a moment after a class change the flat colours may show, then the textures appear. 3: no stutter in the game; each class's model appears within about a second. |

### MT-3-62 — AI avoidance: wingmen do not ram

| Field | |
|---|---|
| Preconditions | App 0.6.7 or later. |
| Steps | 1. Start `rocket-vs-saucer` (default) with wingmen. 2. Fly straight, then brake hard and turn sharply across their path. 3. Order *attack my target* (Shift+A), then *form up* (Shift+I), several times. 4. Fly head-on at a wingman as it forms up. |
| Expected | 1–3: wingmen break away and ease off instead of flying into you or each other; they return to their slots. 4: the wingman swerves well before contact. No collisions caused by the AI in several minutes. |

### MT-3-63 — AI avoidance: enemies do not ram, firing passes go on

| Field | |
|---|---|
| Preconditions | App 0.6.7 or later. |
| Steps | 1. Start `mixed-dogfight` (default); fly among the enemies, sometimes head-on at one. 2. Watch enemies attacking you and each other's paths crossing. 3. Fly `defend_station` at cadet without fighting (idle) and watch the raiders' runs on the station. |
| Expected | 1: an enemy on a collision course swerves late but in time; it still fires on its pass (firing passes are not broken off early). 2: enemies do not collide with each other. 3: raiders press their attacks close to the station without flying into it; the station holds at least 150 s (R-MSN-011). |

### MT-3-64 — The battle runs on before the debrief

| Field | |
|---|---|
| Preconditions | App 0.7.4 or later. Default campaign. |
| Steps | 1. Win `defend_station` (or any mission). 2. Win again and press Enter during the countdown. 3. Be shot down in a mission. 4. Leave a mission from the pause menu (L). 5. In an addon set `flight: {debrief_delay: 0s}` and win once more. |
| Expected | 1: "MISSION ACCOMPLISHED" at once with the computer voice; the battle keeps running (the last explosion plays out, wingmen fly on); "Debrief in 30 s (Enter: now)" counts down; the debrief appears at 0. 2: the debrief appears at once. 3: "YOUR CRAFT WAS DESTROYED", the camera on the wreck, then the debrief after the countdown. 4: the debrief at once (retreat). 5: the debrief at once. |


### MT-3-65 — Action descriptions: keys overlay and tablet

| Field | |
|---|---|
| Preconditions | App 0.15.1 or later (main `bb04952`). Default campaign. A tablet paired for steps 3 – 4 ([Tablet console](../../user-guide/console.md)). |
| Steps | 1. In a wide window start any mission and press `?`. 2. Make the window small (or the display narrow) and press `?` again. 3. On the paired tablet, open the Cockpit layout and a tile's strip; read the buttons. 4. Hover (or long-press) a button. 5. Leave the battle to the launcher and look at the tablet again. |
| Expected | 1: under each action's name and keys a dimmer one-sentence description (for example what the afterburner does); groups and columns as before. 2: one line per action, no descriptions, every action still listed (more columns if needed). 3: each button has its label and, beneath it, a small caption of at most two lines. 4: the full sentence as the button's tooltip. 5: the idle catalogue (every action available) shows the same captions. No caption overlaps the next button. |

### MT-3-66 — Condition console in battle

| Field | |
|---|---|
| Preconditions | App 0.16.5 or later. Default campaign. |
| Steps | 1. `openinterceptor --no-original --mission colony_defence --ship comet`. 2. After a few seconds press the backquote key (`` ` ``). 3. Type `count(raiders)`. 4. Change it to `alive(colony) and time > 10s`, then to `hull(colony)`. 5. Type `count(friends)`. 6. Clear the line with Backspace. 7. Type `random(0.5)` and watch it for a few seconds. 8. Press Esc (or `` ` `` again). 9. Start any scenario (`--scenario rocket-vs-saucer`) and press `` ` ``. |
| Expected | 2: a dark panel along the bottom with a sky-blue frame: *CONDITION CONSOLE (` or Esc to close; the battle is paused)*, a prompt `> _` with a blinking caret and the hint *(type a condition, e.g. alive(player) and time > 30s)*; the battle stops (ships, missiles and the clock). The backquote itself is not typed. 3: `= 2` (or the level's count of raiders) in green. 4: `= true` or `= false`, changing as you type; then a number. 5: an orange error naming the unknown role. 6: the hint again. 7: a steady `true` or `false` — it does not flicker, because the console evaluates on a copy of the battle's random generator. 8: the console closes and the battle carries on from where it stopped. 9: *no mission: conditions belong to missions* in orange. |

### MT-3-67 — A scripted enemy: the saucer ace

| Field | |
|---|---|
| Preconditions | App 0.18.0 or later. Default campaign. Fly at **ranger** or above for step 3 (no missiles at cadet). The automated soak with the AI pilot did not engage the ace (0 hits either way in 90 s, the same as `duel-harbinger`), so fly this by hand. |
| Steps | 1. Launcher › *Duel: saucer ace (scripted)* (`--scenario duel-saucer-ace`); pick any ship. 2. Close in and trade fire; watch the message line. 3. Bring the ace below half hull (or hit it repeatedly). 4. Fire a missile at it while it is furious. 5. Bring it below 20 % hull. 6. Restart, and this time do not fight for a minute. 7. Run `--check`. |
| Expected | 2: soon after the start one taunt line, *"Ace: You fly like a cargo barge, Guardsman!"*, once only; the ace fights at range (about 1.8 km) without missiles. 3: the fury line, *"Ace: Enough games. Now you burn!"*; it closes in (about 1.2 km), fires longer bursts and, at ranger and above, launches missiles. 4: often (about half the time) it breaks into a jinking evade for about two seconds, then resumes the attack. 5: the retreat line, *"Ace: This isn't over!"*; it runs and jumps out (hyperspace). 6: the taunt still comes once; no fury line while it is unhurt. 7: no errors. No `SCRIPT STOPPED` line at any time. |

### MT-3-68 — Terrain detail textures

| Field | |
|---|---|
| Preconditions | App 0.18.0 or later. Default campaign. |
| Steps | 1. Start `surface-moon`; fly below 500 m over flat ground and over a crater wall. 2. Climb slowly to 3 km looking down and ahead. 3. Start `surface-hills`; fly low across the field's edge (about 15 km from the start in a straight line) into the mirror-image tiles. 4. Look at a hillside in the distance while turning slowly. |
| Expected | 1: up close the ground has grain (dust on the flats, rock on steep crater walls) on top of its colours, not smooth painted plastic; the colours by height and slope remain. 2: the grain fades smoothly into an even colour with distance; no shimmering, crawling or moiré. 3: grass and rock continue across the tile edge with no visible seam or jump in the pattern. 4: no shimmer or sparkle in the distance. |

### MT-3-69 — Scattered objects on the ground

| Field | |
|---|---|
| Preconditions | App 0.18.0 or later. Default campaign. |
| Steps | 1. Start `surface-moon`; fly low over the plain and the craters. 2. Look at the crater walls. 3. Fly straight through a boulder. 4. Start `surface-hills`; fly over the low ground and climb the hills above 900 m. 5. Leave to the launcher and start `surface-moon` again; compare a landmark rock near the start. |
| Expected | 1: small rocks and larger boulders lie on the ground, sitting on it (not floating or buried), rocks tilted with the slope. 2: none on steep walls. 3: no collision — the craft passes through (decoration by design; installations are the solid objects). 4: trees on the lower, gentler ground, none above about 900 m or on steep slopes; boulders scattered. Scatter appears at a few kilometres (it may pop in; there is no fade). 5: the same pieces in the same places. The frame rate stays smooth. |

### MT-3-70 — The whole terrain is drawn

| Field | |
|---|---|
| Preconditions | App 0.18.0 or later (fixes terrain drawn only in part before it). Default campaign; run from a terminal to see the log. |
| Steps | 1. Start `surface-strike`; climb to 3 km and turn a full circle. 2. Fly low to the fog's edge in several directions. 3. Repeat 1 in `surface-moon`. 4. Read the terminal log. |
| Expected | 1 – 3: ground everywhere to the fog, in every direction: no missing squares, holes or strips of sky where ground should be. 4: no *exceeded max drawcall size* message. |

## Stage 4 results

| ID | Case | Scenario | Result | Date | Tester / platform | Notes |
|---|---|---|---|---|---|---|
| MT-4-01 | Formations: Shift+O | `rocket-vs-saucer` (default); `outpost_raid` | not run | | | App 0.6.6 |
| MT-4-02 | Campaign: a new game and the map | Launcher › Campaign: new game (default) | not run | | | App 0.7.1 |
| MT-4-03 | Campaign: the clock, speeds and auto-pause | Strategy screen | not run | | | App 0.7.1 |
| MT-4-04 | Campaign: interception → battle → back | Strategy screen | not run | | | App 0.7.1; the six-month unit test plays it headless |
| MT-4-05 | Campaign: breaking off, and an unopposed raid | Strategy screen | not run | | | App 0.7.1 |
| MT-4-06 | Campaign: Bases, Build, Market and Factory tabs | Strategy screen | not run | | | App 0.7.1; manufacture charges no money (known issue) |
| MT-4-07 | Campaign: the Research tab | Strategy screen | not run | | | App 0.7.1; salvage topics cannot start (known issue) |
| MT-4-08 | Campaign: the Hangar tab, pilots and recruits | Strategy screen | not run | | | App 0.7.1 |
| MT-4-09 | Campaign: the monthly report and messages | Strategy screen | not run | | | App 0.7.1 |
| MT-4-10 | Campaign: save and continue | Strategy screen, launcher | not run | | | App 0.7.1 |
| MT-4-11 | Campaign: lane travel | Strategy screen | not run | | | App 0.7.3 |
| MT-4-12 | Campaign: fitting a craft and flying its fit | Strategy screen, a battle | not run | | | App 0.7.2 |
| MT-4-13 | Supply: surveying a system | Strategy screen, Supply tab (default) | not run | | | App 0.9.0 |
| MT-4-14 | Supply: building facilities and the placement rules | Supply tab (default) | not run | | | App 0.9.0 |
| MT-4-15 | Supply: a hull built from components (the whole chain) | Supply and Factory tabs (default) | not run | | | App 0.9.0; long — use Ctrl+M and speed 4 |
| MT-4-16 | Supply: convoys, ambushes and short deliveries | Strategy screen, an addon | not run | | | App 0.9.0; since 0.9.2 the default campaign holds an ambushed convoy for the player (MT-4-28): press Esc to see the auto-resolve |
| MT-4-17 | Supply: a research station and a station-only topic | Supply and Research tabs (default) | not run | | | App 0.9.0 |
| MT-4-18 | Supply: save and continue with logistics under way | Strategy screen, launcher | not run | | | App 0.9.0 |
| MT-4-19 | Fixes: manufacture is paid; salvage topics open | Factory and Research tabs, a battle | not run | | | App 0.9.0 |
| MT-4-20 | Testbed cheats: payday, knowitall, quickbase | Strategy screen | not run | | | App 0.8.1 |
| MT-4-21 | Testbed cheat: jump to battle | Strategy screen, a battle | not run | | | App 0.8.1 |
| MT-4-22 | `interceptor`: a new campaign from the player's data | Launcher › Campaign: new game (`interceptor`) | not run | | | App 0.8.0; needs the player's data |
| MT-4-23 | `interceptor`: research, prerequisites and a six-month soak | Strategy screen; command line | not run | | | App 0.8.0; needs the player's data |
| MT-4-24 | Playtest: the nebula pocket | `pocket_ambush` (default) | not run | | | App 0.9.1; user report: the pocket showed a planet |
| MT-4-25 | Playtest: bulbous fighters and the bigger dreadnought | Model viewer; `rocket-vs-saucer`, `eclipse_assault` (default) | not run | | | App 0.9.1; user report: fighters too hard to hit |
| MT-4-26 | Convoy ambush: tugs, torn-off pods and escorts | `convoy_ambush` (default) | not run | | | App 0.9.2; the user's design |
| MT-4-27 | Convoy ambush: winning, losing and the 15-minute draw | `convoy_ambush` (default) | not run | | | App 0.9.2 |
| MT-4-28 | Campaign: flying an ambushed convoy's escort | Strategy screen (default), `convoy_ambush` | not run | | | App 0.9.2 |
| MT-4-29 | Strategy screen: top bar, clock and base switcher | Strategy screen (default) | not run | | | App 0.16.0; playtest: the screen was not usable |
| MT-4-30 | Strategy map: zoom, pan, hover and select | Strategy screen (default) | not run | | | App 0.16.0 |
| MT-4-31 | Strategy info panel: the selection's actions | Strategy screen (default) | not run | | | App 0.16.0 |
| MT-4-32 | Strategy lists: scrolling, the selected row, double click, keys | Strategy screen (default) | not run | | | App 0.16.0 |
| MT-4-33 | Strategy lists: the row buttons | Strategy screen (default) | not run | | | App 0.16.0; replaces the S and F keys |
| MT-4-34 | Strategy prompts: modals with buttons | Strategy screen (default) | not run | | | App 0.16.0 |
| MT-4-35 | Fitted shields and armour in battle | Strategy screen and a battle (`interceptor`; default with a test addon) | not run | | | App 0.15.0; #27 |
| MT-4-36 | `--balance` report | Command line | not run | | | App 0.15.0 |
| MT-4-37 | Durability: ships and stations last longer | `defend_station`, `mixed-dogfight` (default); an `interceptor` mission | not run | | | App 0.15.0; playtest: things died too easily |
| MT-4-38 | Default shields and armour: buy, research, fit and fly | Strategy screen and a battle (default) | not run | | | App 0.16.1; from the docs review |
| MT-4-39 | Survey report names reserves and features | Strategy screen, Supply (default) | not run | | | App 0.16.2; #36 |
| MT-4-40 | A save from another pack version loads with a notice | Main menu › Continue (default + a test addon) | not run | | | App 0.16.2; #31 |
| MT-4-41 | Construction strikes: fly the defence or let it be | Strategy screen, Supply; `construction_defence` (default) | not run | | | App 0.16.4; #19, R-STR-023 |
| MT-4-42 | Mission outcomes: capture, losing a facility, the escort's outcome | Strategy screen; a test addon; `convoy_ambush` (default) | not run | | | App 0.16.3; #8 |
| MT-4-43 | Research: `requires_any`, hidden topics and `discover` | Strategy screen (default + a test addon) | not run | | | App 0.16.6; #25 |
| MT-4-44 | Pilot training and dismissal | Strategy screen, Hangar (default) | not run | | | App 0.16.7; #28 |
| MT-4-45 | The monthly evaluation and the Reports list | Strategy screen (default); command line | not run | | | App 0.16.8 – 0.16.9; #29 |
| MT-4-46 | Base effects: quarters and defence; dismantling | Strategy screen, Bases, Build, Hangar (default) | not run | | | App 0.16.10; #26 |
| MT-4-47 | Factory queue: Move up and Cancel; delivery losses | Strategy screen, Factory and Market (default + a test addon) | not run | | | App 0.16.11; #24 |
| MT-4-48 | Auto-resolve an interception | Strategy screen (default) | not run | | | App 0.16.12; #23 |
| MT-4-49 | Logistics conditions in the Debug list | Strategy screen (default + a test addon) | not run | | | App 0.16.3; #8, R-MOD-014 |
| MT-4-50 | A delivery held for room in the store | Strategy screen, Build and Market (default) | not run | | | App 0.19.0; #24, R-STR-004 |
| MT-4-51 | A wrecked module: losses, Repair and Dismantle | Strategy screen, Build and Hangar (default) | not run | | | App 0.19.0; #26, R-STR-006 |
| MT-4-52 | Dismantle a whole base | Strategy screen, Bases and Build (default) | not run | | | App 0.19.0; #26, R-STR-006 |
| MT-4-53 | Placement: a base and a facility refused, with the reason | Strategy screen, Bases and Supply (default) | not run | | | App 0.19.0; #26, #34, R-STR-006, R-STR-014 |
| MT-4-54 | The Build list's store line and the supply depot | Strategy screen, Build (default) | not run | | | App 0.19.0; #24, R-STR-004 |
| MT-4-55 | Construction stages: map pips, the Supply line and the struck facility in its stage | Strategy screen, Supply; `construction_defence` (default + test addon) | not run | | | App 0.20.0; #34, R-STR-022, DEV-063; screenshots wanted |
| MT-4-56 | An attacked survey ship: the prompt, flying it, the report's *suits:* | Strategy screen, Supply; `convoy_ambush` as the survey battle (default + test addon) | not run | | | App 0.20.0; #36, R-STR-021; screenshots wanted |
| MT-4-57 | `interceptor`: the clock dial's six speeds | Strategy screen (`interceptor`) | not run | | | App 0.21.0; Track A B3; needs the player's data |
| MT-4-58 | `interceptor`: a Lightning reaches about 150 m/s at 50 % throttle and coasts to rest | `flight-test` (`interceptor`), Lightning | not run | | | App 0.21.0; Track A A6, `flight.drive` |
| MT-4-59 | `interceptor`: a Lightning rolls at about 286°/s | `flight-test` (`interceptor`), Lightning | not run | | | App 0.21.0; Track A A6, `flight.turning` |
| MT-4-60 | `interceptor`: shield balance routes the recharge | `duel-wraith` (`interceptor`), Lightning | not run | | | App 0.21.0; Track A A3, `power.balance: share` |
| MT-4-61 | `interceptor`: per-side armour in the HUD (`ARMOR f/a`) | `duel-wraith` (`interceptor`), Lightning; `rocket-vs-saucer` (default) | not run | | | App 0.21.0; Track A A1, `damage.armor: per_side` |
| MT-4-62 | `interceptor`: duel times against a Wraith, Beginner vs Veteran | `duel-wraith` (`interceptor`), Lightning | not run | | | App 0.21.0; Track A A1, `damage.difficulty`; record the times for #45 |
| MT-4-63 | `interceptor`: missile lock — 2.5 s in a 2.5° cone within 3 km, held at 5°, running down off target | `gunnery-range` (`interceptor`), Lightning | not run | | | App 0.22.0; Track A A5, sensor `lock_*`, `flight.lock_hold`, `lock_decay` |
| MT-4-64 | `interceptor`: bolts do not drift with your own sideways motion | `gunnery-range` (`interceptor`), Lightning; `rocket-vs-saucer` (default) | not run | | | App 0.22.0; Track A A2, `flight.bolt_inherit: false` |
| MT-4-65 | `interceptor`: the lead indicator | `gunnery-range` and `duel-wraith` (`interceptor`), Lightning | not run | | | App 0.22.0; Track A A2/A7, the lead follows `bolt_inherit` |
| MT-4-66 | Station shield pool and covered modules | `base-assault` (`interceptor`), Lightning; `outpost-strike` (default) | not run | | | App 0.22.4; #113, `shield_pool`, `shielded_by_hub`, `damage_model: station`, hull = `HP1` |
| MT-4-67 | `interceptor`: system damage, mounts and repair | `duel-wraith` (`interceptor`), Lightning | not run | | | App 0.22.50; #116, `system_table`, `repair_order`, `efficiency`, `disables_below` |
| MT-4-68 | `interceptor`: AI flying and missiles | `duel-wraith`, `duel-pirate-lightning`, a scenario with wingmen (`interceptor`), Lightning | not run | | | App 0.22.50; #118, `steer`, `lock_cone`, `pilot_grades`, speed requests |
| MT-4-69 | `interceptor`: station layouts, the connection point and minefields | `base-assault`, `station-tour` (`interceptor`) | not run | | | App 0.22.50; #114, `hard_points`, `modules` by `at`, `minefields` |
| MT-4-70 | `interceptor`: station and freighter turrets | `base-assault`, `station-tour`, `escort` (`interceptor`) | not run | | | App 0.22.50; #115, `aim: fixed`/`gimballed`, `interval`, `free_fire`, `line_of_sight` |
| MT-4-71 | `interceptor`: accumulator shields, the Tachyon Pulser, link modes | `duel-shade`, `duel-harbinger`, `gunnery-range` (`interceptor`), Avenger | not run | | | App 0.22.50; #117 |
| MT-4-72 | `interceptor`: retreat rolls, break-off, the Nova bomb | `duel-wraith` (`interceptor`), a campaign battle with the Nova Bomb fitted | not run | | | App 0.22.50; #119 |

## Stage 4 cases

How to start: the launcher with the default campaign (`--no-original`, or Tab to it) selects
*Campaign: continue* first; *Campaign: new game* is next. Or `--no-original --strategy`.
Keys: [User guide › Campaign](../../user-guide/campaign.md). Since app 0.16.0 every row action is
also a button and the S and F keys are gone: in MT-4-06 sell with *Sell 1*, in MT-4-12 fit with
*Fit best* (MT-4-29 – MT-4-34 cover the new screen).

### MT-4-01 — Formations: Shift+O

| Field | |
|---|---|
| Preconditions | App 0.6.6 or later. |
| Steps | 1. Start `rocket-vs-saucer` (default) with wingmen, chase view (F-key for chase or `--view chase`). 2. Press Shift+O five times, waiting a few seconds each time. 3. Press Shift+O once more. 4. Order evasive (Shift+E), wait 10 s. 5. Fly `outpost_raid` (two Meteor wingmen). 6. Interceptor campaign: repeat 2 in a scenario with wingmen. 7. A scenario with no wingmen: Shift+O. |
| Expected | 1: wingmen in a vee behind you. 2: each press shows *WINGMEN: FORM LINE ABREAST*, *ECHELON*, *BOX*, *DIAMOND*, *VEE* in turn, and the wingmen move into that shape: level beside you; a diagonal back and right; rows of two behind you; left, right and behind. 3: wraps to *LINE ABREAST*. 4: after evasive they return to the last formation ordered. 5: both wingmen in slots of a vee, not on top of each other. 6: the same shapes. 7: *NO WINGMEN*. |

### MT-4-02 — Campaign: a new game and the map

| Field | |
|---|---|
| Steps | 1. Launcher (default): note the first two entries. 2. *Campaign: new game*. 3. Look at the map and the Bases tab. 4. Click Ajax on the map; look at the Bases tab. 5. Click the far east of the map, where nothing is drawn. |
| Expected | 1: *Campaign: continue*, *Campaign: new game*, selection on *continue*. 2: the strategy screen, paused, dated 2084-03-01, funds 2,500,000, score 0. 3: six systems and seven lanes; the Gatehouse at Mercury Gate with its sensor circle; no dark moon. Bases tab: *\* Gatehouse - Mercury Gate: 3 modules (0 building); researching nothing*. 4: a row *Build a Guard base at Ajax (1,800,000)*. 5: nothing is chosen (hidden systems cannot be clicked). |

### MT-4-03 — Campaign: the clock, speeds and auto-pause

| Field | |
|---|---|
| Steps | 1. Press 1, 2, 3 and 4 in turn, watching the date. 2. Space twice. 3. Leave it at 4 until something happens. 4. Dismiss the banner with Enter, Esc and a click on three occasions. |
| Expected | 1: the top line shows *1 hour/s*, *6 hours/s*, *1 day/s*, *5 days/s* and the date advances at that pace. 2: *paused*, then 1 day/s. 3: the clock stops by itself with a banner (a contact, research complete, a module finished or the monthly report) and the speed reads *paused*. 4: each dismisses it; the clock stays paused until a speed is chosen. |

### MT-4-04 — Campaign: interception → battle → back

| Field | |
|---|---|
| Steps | 1. Run the clock until *Contact: Dominion scouts* (or another raid). 2. Contacts tab: Enter on the contact. 3. Run the clock; watch the craft fly. 4. At the banner, Enter. 5. Fly the battle and win; at the debrief press Enter. 6. Repeat with another contact; in the battle open the pause menu and press L. |
| Expected | 1: the banner, and the contact drawn on the map. 2: *Done.*; the craft leave the base on the map. 3: when they meet the contact the clock stops with a fly-or-break-off banner. 4: the raid's mission starts (for scouts `intercept_scouts`) with the first craft's hull (a Comet) as your ship. 5: after the debrief delay and Enter, back on the map with *Battle result: WIN (n destroyed)*; the contact is gone; score and funds changed by the outcome; the craft fly home; the pilot's kills and missions grew (Hangar). 6: back on the map at once, result RETREAT; the contact still flies. |

### MT-4-05 — Campaign: breaking off, and an unopposed raid

| Field | |
|---|---|
| Steps | 1. Intercept a contact; at the fly-or-break-off banner press Esc. 2. Let a saucer raid heading for the Gatehouse arrive without intercepting it. |
| Expected | 1: *Broke off the interception.*; the contact flies on; the craft fly home. 2: a banner *Saucer raid struck Gatehouse unopposed*; Build tab: the newest finished module is gone; Messages: the module destroyed; the score drops by 100. |

### MT-4-06 — Campaign: Bases, Build, Market and Factory tabs

| Field | |
|---|---|
| Steps | 1. Build tab: Enter on *Laboratory*; Enter on it again until refused. 2. Market: Enter on *Buy Blaster*; S on a Blaster row. 3. Factory: Enter on *Make Seeker rocket* several times; run the clock. 4. Choose Ajax on the map; Bases tab: Enter on *Build a Guard base at Ajax*; run the clock 21 days. 5. Left/Right; Build a module at the new base. |
| Expected | 1: funds drop by 300,000; the lab shows *building, 12.0 days*, later *working*; past the research limit (3) the message says the base already has the most research modules. 2: funds drop by 40,000; 48 hours later Messages: *Gatehouse: 1 x Blaster arrived*; S sells one for 20,000. 3: *Production: 0 units an hour* until a workshop is built — then the queue shows units left, and seekers arrive in store. (Known issue: funds do not drop for manufacture.) 4: *Ajax Station* under construction, complete after 21 days (banner). 5: the current base changes (marked \*); orders apply to it. |

### MT-4-07 — Campaign: the Research tab

| Field | |
|---|---|
| Steps | 1. Research tab: Enter on *Heat rays*. 2. Run at 5 days/s until complete. 3. Look at the Market and the list of topics. 4. Switch the base to another topic midway and back. |
| Expected | 1: *Gatehouse is researching: Heat rays*; the percentage grows with time (6 + 12 per lab work units an hour). 2: banner *Research complete: Heat rays*. 3: *Buy Heat ray* appears in the Market; *Ion rays* is now researchable. 4: progress is kept (`keep_progress`). Known issue: *Saucer hull analysis* and *Robot brains* never appear, even after salvage. |

### MT-4-08 — Campaign: the Hangar tab, pilots and recruits

| Field | |
|---|---|
| Steps | 1. Hangar tab: read the craft, pilots and recruits. 2. Enter on a recruit. 3. Buy a Comet; when it is ready, Enter on it. 4. Get a pilot shot down in a campaign battle. |
| Expected | 1: three Comets with pilots; four pilots with rank *cadet*, kills, missions, *ready*; five recruits with stats and the fee 40,000. 2: funds drop by 40,000; the pilot joins the roster. 3: the new Comet gets the free pilot (or *no free pilot*). 4: back on the map, the craft is gone and the pilot reads *injured, 12 days* (or *killed*); after 12 days *ready*. |

### MT-4-09 — Campaign: the monthly report and messages

| Field | |
|---|---|
| Steps | 1. Run the clock past 30 days. 2. Messages tab. |
| Expected | 1: banner *Monthly report: score … this month (… in all); costs … (modules …, craft …, salaries …); funds …*; a new set of recruits. 2: the newest lines first, dated: stipend, fuel, arrivals, battles. |

### MT-4-10 — Campaign: save and continue

| Field | |
|---|---|
| Steps | 1. Mid-campaign press F5. 2. Note date, funds, research progress and contacts; Esc. 3. Quit the program, start it, *Campaign: continue*. 4. Disable an addon the campaign was started with (if any) and continue. 5. *Campaign: new game*. |
| Expected | 1: *Saved to …/saves/default.yaml*. 2: back to the launcher. 3: the same date, funds, bases, modules (with build progress), research, craft (also those in flight), pilots and contacts. 4: the launcher shows *this save needs packs that are not loaded: …*. 5: a fresh campaign (the save is overwritten on the next save). |

### MT-4-11 — Campaign: lane travel

| Field | |
|---|---|
| Steps | 1. Run until a raid is detected; look at its line on the map. 2. Intercept a contact far from Mercury Gate; watch the craft. 3. Let the contact be destroyed or leave; watch the craft return. |
| Expected | 1: the raid enters at a system without a base (often the far east) and its way ahead is drawn along the lanes. 2: the craft follow the lanes from system to system to the one nearest the contact, then fly straight to it. 3: they come home along the lanes. |

### MT-4-12 — Campaign: fitting a craft and flying its fit

| Field | |
|---|---|
| Steps | 1. Hangar tab: on a Comet press F. 2. Press F on a second Comet. 3. Research *Heat rays*, buy two, press F on the first Comet again. 4. Intercept with that Comet and fly the battle; look at the weapons. |
| Expected | 1: *… fitted: Blaster, Blaster, Seeker rocket, …*; the row shows the fit; the store has fewer blasters and seekers. 2: what is left is fitted, or *nothing in store fits this craft*. 3: the better beams replace the blasters, which go back into the store. 4: the battle's craft fires the fitted beams and carries the fitted missiles with their rounds; other battles (launcher missions) keep the class's own weapons. |

### MT-4-13 — Supply: surveying a system

| Field | |
|---|---|
| Preconditions | App 0.9.0 or later. A new default campaign. |
| Steps | 1. Open the Supply tab with no system chosen. 2. Click a system inside the Gatehouse's radar circle (or Mercury Gate itself); on the Supply tab choose *Survey &lt;system&gt; from Gatehouse*. 3. Run the clock until the survey reports. 4. Choose the same row again. 5. Click a system outside every radar circle and try to survey it. |
| Expected | 1: *(choose a system on the map to survey it or build there)* and *0 orders open, 0 convoys under way, 0 survey ships out*. 2: *Done.*; a sky-blue ring leaves the base on the map; the count says *1 survey ships out*. 3: the clock stops with *Survey of &lt;system&gt;: &lt;deposits with rates per day&gt;; research site: …* (or, after an attack roll, *(after fighting off an attack)*, or *Survey ship attacked and lost on the way to &lt;system&gt;* — then survey again). Since app 0.20.0 the report ends with *suits: …* (the facility types the system suits), and an attacked ship stops at the system with the **Survey ship attacked** prompt instead (MT-4-56); a lost one reads *Survey ship attacked and lost at &lt;system&gt;*. 4: the Survey row is gone. 5: *&lt;system&gt; is outside Gatehouse's radar range*. |

### MT-4-14 — Supply: building facilities and the placement rules

| Field | |
|---|---|
| Preconditions | MT-4-13 done for a system with deposits; Ctrl+M once or twice for funds. |
| Steps | 1. Choose an unsurveyed system: read the three *Build* rows. 2. Choose the surveyed system: build a Mining facility. 3. Build a second Mining facility there. 4. Choose Mercury Gate: build a Manufacturing center. 5. Choose a system that is not a research site: read the Research station row. 6. Run the clock until the facilities are complete. |
| Expected | 1: Mining and Research station rows end *(… has not been surveyed)*. 2: *Done.*; funds drop by its cost (400,000); a grey diamond beside the system; the Supply tab lists *Mining facility at &lt;system&gt;: building, 10.0 days*. 3: *there is already one in this system*. 4: allowed (a base's system); a system more than two lanes away says *is more than two lanes from your bases*. 5: *(… is not a research site)*. 6: *Mining facility at &lt;system&gt; is complete* stops the clock; the diamond turns orange; the facility's row lists its store filling (*… Iron*). |

### MT-4-15 — Supply: a hull built from components (the whole chain)

| Field | |
|---|---|
| Preconditions | A Workshop at the Gatehouse (Build tab; Ctrl+B finishes it) for a production rate. A Manufacturing center within two lanes of the Gatehouse and Mining facilities on systems with iron, cosmium, gold and dilithium (the Comet needs hull plating, rocket motors and ray emitters). Ctrl+M for funds. |
| Steps | 1. Factory tab: queue one Comet. 2. Watch the Supply tab and the map at speed 3 – 4. 3. Wait until the Comet is built. |
| Expected | 1: the job is queued; no money is taken for it. 2: *n orders open* rises; gold dots (convoys) travel along the lanes from the mines to the center and from the center to the Gatehouse; the center's store shows iron, cosmium, … and then hull plating, rocket motors, ray emitters; the base's store row appears (*Gatehouse store: …*). 3: once the base holds 8 hull plating, 2 rocket motors and 2 ray emitters they disappear from its store, the job runs, and a Comet joins the Hangar. No goods move without an order. |

### MT-4-16 — Supply: convoys, ambushes and short deliveries

| Field | |
|---|---|
| Preconditions | An addon for the default campaign with `logistics: {ambush_chance: 100%, ambush_loss: 50%}`; the chain of MT-4-15 set up. |
| Steps | 1. Queue a Comet and watch the messages while convoys travel. 2. Look at the store the convoy was heading for when it arrives. 3. Wait for the Comet. |
| Expected | 1: every convoy stops the clock somewhere along its route with *Supply convoy (<amount> <goods>) ambushed: k of 3 vessels lost*. 2: the delivery is the surviving share (for 1 of 3 lost, two thirds). 3: further orders make up the difference; the Comet is still built, later. With 3 of 3 lost nothing arrives and the goods are ordered again. |

### MT-4-17 — Supply: a research station and a station-only topic

| Field | |
|---|---|
| Preconditions | Default campaign. *Deep radar* researched (Research tab; or wait). Tycho Drift surveyed (it has gold and the `pulsar_near` feature) — build a base nearer if it is out of radar range. Ctrl+M for funds. |
| Steps | 1. Research tab: look for *Pulsar navigation* and *Theremin shielding*. 2. Supply tab at Tycho Drift: build a Mining facility and a Research station; wait until both are complete. 3. Choose *Research Theremin shielding here*. 4. Choose *Research Pulsar navigation here*. 5. Run the clock. |
| Expected | 1: neither station-only topic is offered at a base. 2: under the station's row, *Research Theremin shielding here* and *Research Pulsar navigation here* (every station-only topic of this facility type not yet known). 3: *this station is not on a nebula_lab site*. 4: *Research station at Tycho Drift: …; researching Pulsar navigation (awaiting materials)*; an order for gold is opened. 5: a convoy delivers the gold; *(awaiting materials)* disappears; later *Research complete: Pulsar navigation*. |

### MT-4-18 — Supply: save and continue with logistics under way

| Field | |
|---|---|
| Preconditions | A default campaign with facilities, at least one convoy and one survey ship in flight. |
| Steps | 1. Note the Supply tab and the map. 2. F5; Esc to the launcher. 3. *Campaign: continue*. 4. Run the clock. |
| Expected | 3: the same facilities, stores, orders, convoys and survey ships, in the same places. 4: they carry on: convoys arrive (or are ambushed where they were going to be) and surveys report as before saving. |

### MT-4-19 — Fixes: manufacture is paid; salvage topics open

| Field | |
|---|---|
| Preconditions | App 0.9.0 or later. Default campaign with a Workshop at the Gatehouse (Build tab; Ctrl+B finishes it). |
| Steps | 1. Factory tab: queue two of an item (not a hull: hulls are paid in components); note the funds before and after the clock runs one hour, and when the second unit starts. 2. Set funds below an item's cost (spend them) and queue one. 3. Intercept and win a saucer raid whose outcome salvages; then open the Research tab. |
| Expected | 1: nothing is taken when queued; the first unit's cost is taken when it starts, the second's when it starts. 2: the job waits until money comes in. 3: *Saucer hull analysis* is offered (and, after a robot raid is salvaged, *Robot brains*). |

### MT-4-20 — Testbed cheats: payday, knowitall, quickbase

| Field | |
|---|---|
| Preconditions | App 0.8.1 or later. A new default campaign. |
| Steps | 1. Ctrl+M. 2. Build tab: order a module; Bases tab: order a new base. 3. Ctrl+B. 4. Ctrl+K; open the Research tab and the Market tab. 5. Build a facility (Supply tab) and press Ctrl+B. |
| Expected | 1: banner *Cheat: payday*; funds up by 1,000,000; a line in Messages. 2: both building. 3: *Cheat: quickbase*; the module and the base are finished at once. 4: *Cheat: knowitall*; nothing left to research; every item and hull on sale. 5: the facility keeps building (quickbase finishes bases and modules only). |

### MT-4-21 — Testbed cheat: jump to battle

| Field | |
|---|---|
| Preconditions | App 0.8.1 or later. A default campaign with a detected contact (wait at speed 4). |
| Steps | 1. Press Ctrl+J on the Bases tab. 2. Contacts tab: choose the contact; Ctrl+J. 3. Enter; fly or leave the battle. 4. Send every craft away (or lose them), choose a contact and press Ctrl+J. |
| Expected | 1: *Choose a contact on the Contacts tab first*. 2: the fly-or-break-off banner at once, without the craft flying there. 3: the raid's mission starts with that craft's hull; the debrief returns to the map as usual. 4: *no ready craft with a pilot*. |

### MT-4-22 — `interceptor`: a new campaign from the player's data

| Field | |
|---|---|
| Preconditions | App 0.8.0 or later with the player's data (`resources/xcom` or `resources/xcom-cd`). |
| Steps | 1. Launcher: Tab to `interceptor`; note the first entries. 2. *Campaign: new game* at two difficulty levels in turn (D in the launcher). 3. Look at the map, the Bases, Research, Build and Hangar tabs. 4. `openinterceptor --check --campaign interceptor`. |
| Expected | 1: *Campaign: continue*, *Campaign: new game*. 2: the starting funds differ by level (read from the level's section of `GameSettings.ini`). 3: a generated map of 30 – 45 systems; Frontier Base One with its template modules and a hangar; three craft; research offered only where its prerequisites are known; module costs and build times in the original's scale (thousands, days). 4: no errors. Compare against the original game where you can; note anything that feels wrong — every estimate is `DERIVED`. |

### MT-4-23 — `interceptor`: research, prerequisites and a six-month soak

| Field | |
|---|---|
| Preconditions | As MT-4-22. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy-soak 180`. 2. The same with `--campaign default`. 3. In a new `interceptor` campaign research a topic; see which topics and items appear once it is done. 4. Build a second downlink; compare the research speed. |
| Expected | 1: one line after 180 days — about 4 of 71 topics on one downlink at app 0.8.0, funds, score, battles. 2: about 12 of 14 topics. 3: the topics whose `Prereq` ids name it, and the items whose `TechRequired` names it, become available. 4: faster research (the rate counts every downlink type). Whether the pace matches the original is the play-test's question. |

### MT-4-24 — Playtest: the nebula pocket

| Field | |
|---|---|
| Preconditions | App 0.9.1 or later. `openinterceptor --no-original --mission pocket_ambush` (or the launcher). |
| Steps | 1. Look all round with the chase view and the cockpit view. 2. Fly a full circle at the arena's edge. 3. Compare the stars with an open-space mission (`rocket-vs-saucer`). |
| Expected | 1: soft violet and blue clouds all around, with gaps; no planet. 2: the clouds stay put as you move (they are a backdrop) and no seams or flicker show. 3: the stars are dimmer behind the clouds. The frame rate is the same as in open space. |

### MT-4-25 — Playtest: bulbous fighters and the bigger dreadnought

| Field | |
|---|---|
| Preconditions | App 0.9.1 or later, default campaign. |
| Steps | 1. Model viewer: the Comet, Meteor and Thunderbolt, and their debris. 2. Fly `rocket-vs-saucer` and shoot at a Guard wingman's shape from behind (or watch the AI fight). 3. Model viewer: the dreadnought; then fly `eclipse_assault` to the dreadnought's arrival (90 s). |
| Expected | 1: each is a teardrop "bullet with fins", widest about 40 % back, in the Flash Gordon / Captain Proton style; the Meteor's booster pylons start wide and thick at the hull and taper to the boosters; debris pieces match. 2: they are visibly bigger targets and easier to hit than before. 3: the dreadnought is a quarter larger, and shots and collisions meet its hull where it is drawn (its collision shape follows the scale). |

### MT-4-26 — Convoy ambush: tugs, torn-off pods and escorts

| Field | |
|---|---|
| Preconditions | App 0.9.2 or later. `openinterceptor --no-original --mission convoy_ambush`; chase view helps. |
| Steps | 1. Watch the clippers from the start. 2. At about 45 s, find the grappler and its saucers; do not attack yet. 3. Let the tug reach a clipper. 4. Attack the tug's escorts from 3 km, then from 1 km of the tug. 5. Destroy a tug while it hauls a pod. 6. Fire a missile at a clipper's escort fighter near the clipper (or watch enemy missiles near a clipper). |
| Expected | 1: two clippers, each with pods along its body and a laser turret on top, flying slowly and straight; the pods stay on as they move (no juddering). 2: *Grapplers inbound with escorts* on the radio; the saucers fly a vee around the tug. 3: the tug tractors a pod: *CARGO CONTAINER TORN AWAY*; the pod leaves the clipper and is hauled away about 3 km, then the tug jumps out with it. 4: the escorts stay in formation while you are far, and break off to attack once you come within about 1.5 km of the tug or of them. 5: the pod is left drifting (not captured). 6: the clipper's laser fires slowly at missiles and close fighters. More tugs keep arriving about every two minutes. |

### MT-4-27 — Convoy ambush: winning, losing and the 15-minute draw

| Field | |
|---|---|
| Preconditions | As MT-4-26. |
| Steps | 1. Defend well until the clippers jump (about ten minutes; *one minute to the jump point* is said near the end). 2. Fly again; do nothing and let the tugs work. 3. Fly again; help the raiders cripple one clipper (or wait until one is disabled) and keep the tugs off it for 15 minutes. |
| Expected | 1: the clippers go into hyperspace with their remaining pods; **win**, the debrief shows the cargo share and the optional objectives `all_cargo` / `both_clippers`. 2: *Convoy: we've lost a quarter of the cargo!* as pods go; **lose** when a clipper is captured or every pod is gone. 3: after 15 minutes a **draw**, with the convoy draw debrief text. |

### MT-4-28 — Campaign: flying an ambushed convoy's escort

| Field | |
|---|---|
| Preconditions | App 0.9.2 or later. A default campaign with a supply chain under way (MT-4-15), so convoys are moving; speed 4 until one is ambushed (30 % of convoys). |
| Steps | 1. When the clock stops with *Supply convoy ambushed! Enter: fly its escort   Esc: let it fight through*, look at the map. 2. Press Enter; fly the battle to a win with part of the cargo lost; return to the map. 3. At the next ambush press Esc. 4. At another, leave the battle early from the pause menu (L). 5. Send every craft away (or have no pilot) and wait for an ambush; press Enter. |
| Expected | 1: the convoy's gold dot has stopped and stays put while the banner is up; the message names its cargo. 2: the battle is `convoy_ambush` with the first ready craft; back on the map *Convoy escort: WIN - NN% of the cargo got through*; the delivery is that share. 3: *The convoy fought through alone: N of M vessels lost*. 4: the same as Esc. 5: *No ready craft: the convoy fights through alone.* |

### MT-4-29 — Strategy screen: top bar, clock and base switcher

| Field | |
|---|---|
| Preconditions | App 0.16.0 or later. A new default campaign (`--no-original --strategy`); build or cheat a second base for step 3 (Ctrl+M, then a base from a system's info panel). |
| Steps | 1. Read the top bar. 2. Click `||`, `1h`, `6h`, `1d`, `5d` in turn; then press Space and 1 – 4. 3. Click `<` and `>` beside the base name; press Left / Right. 4. Click *Save*. 5. Click *Menu*; choose *Continue*. 6. Resize the window to a tall narrow shape, then a very wide one; then full screen. |
| Expected | 1: date, *Funds* with thousands separators, *Score*; the current base's name between `<` and `>` (dimmed with one base); the speed buttons, *Save*, *Menu*. 2: the clock stops / runs at that speed; the running speed is outlined in the accent colour; the keys do the same. 3: the base name changes and orders (Build, Research) apply to it. 4: a yellow *Saved to …* line at the bottom of the map. 5: the main menu; *Continue* returns to the map as saved. 6: the top bar, map and panels always reach the window's edges (stretched, no black bars); text stays readable on a small window. |

### MT-4-30 — Strategy map: zoom, pan, hover and select

| Field | |
|---|---|
| Preconditions | App 0.16.0 or later. A default campaign with a detected contact and a convoy or craft in flight (speed 4 until one appears; Ctrl+J needs a contact). |
| Steps | 1. Put the pointer on a system near the map's edge and roll the wheel forward several times; then back. 2. Drag with the right button; then with the middle button. 3. Hover over systems, a contact, a convoy, a survey ship, a craft in flight. 4. Click a system; a system with your base; a contact; a convoy. 5. Click empty space. 6. Read the legend. |
| Expected | 1: the map zooms in about the pointer — the system under it stays under it — up to a limit, and out to half size. 2: the map follows the drag; release stops it; dragging that starts outside the map does nothing. 3: a dark label with the name follows the pointer (*Supply convoy*, *Survey ship*, the craft's name). 4: each is selected (the info panel changes); clicking a system with a base makes that base current in the top bar. A contact beside a system is chosen over the system when they are about as close. 5: the selection stays. 6: *square: base, red: hostile, gold: convoy, blue: survey/craft, diamond: facility, wheel: zoom, right-drag: pan*. |

### MT-4-31 — Strategy info panel: the selection's actions

| Field | |
|---|---|
| Preconditions | App 0.16.0 or later. A default campaign; Ctrl+M for money. |
| Steps | 1. With nothing selected, read the info panel. 2. Select a system without a base; press a *Build <base type> (<cost>)* button. 3. Select an unsurveyed system within radar range; press *Survey*. 4. After the survey, select a system where a facility may be built; press its *Build <facility>* button. 5. Select a system with a base that is not current; press *Make <base> current*. 6. Select a detected contact; press *Intercept*. 7. Select a convoy, a survey ship and a craft in flight. |
| Expected | 1: *Nothing selected* and a hint on clicking, the wheel and right-drag. 2: the base is ordered (funds drop) or a yellow line says why not. 3: a survey ship leaves (sky-blue ring). 4: the facility is ordered (grey diamond). 5: the top bar shows that base. 6: the contact's name, where it is heading and how many craft are ready; *Intercept* sends them (they appear on the map). 7: a one-line description and no buttons. The text wraps inside the panel and never overlaps the buttons; at most four buttons. |

### MT-4-32 — Strategy lists: scrolling, the selected row, double click, keys

| Field | |
|---|---|
| Preconditions | App 0.16.0 or later. A default campaign some months in (many messages and research topics); Ctrl+K optional. |
| Steps | 1. Click each of the ten list buttons. 2. Open Messages; roll the wheel over the list; drag nothing, just watch the scroll bar. 3. Use Up / Down past the visible rows; Tab / Shift+Tab. 4. Click a long row. 5. Double-click a Research topic. 6. Press Enter on another topic. 7. Click a grey (information) row. |
| Expected | 1: the list's title changes and the open button is outlined. 2: the list scrolls two rows per notch and stops at the ends; the bar's thumb shows the position and size of the view. 3: the selection moves and the list scrolls just enough to keep it in view; Tab moves to the next list. 4: rows too wide end in `...`; the selected row is shown in full (two lines) below the separator. 5: the base researches it (a second click within about half a second acts). 6: the same. 7: it is selected, shows in full, and has no buttons. |

### MT-4-33 — Strategy lists: the row buttons

| Field | |
|---|---|
| Preconditions | App 0.16.0 or later. A default campaign; Ctrl+M for money; a craft without a pilot and a free pilot for step 4 (hire a recruit). |
| Steps | 1. Market: select an item; press *Buy 1*, *Buy 5*. 2. After delivery press *Sell 1*. 3. Factory: *Make 1*, *Make 5*. 4. Hangar: on a craft press *Assign pilot*, then *Fit best*; on a recruit press *Hire*. 5. Research: *Research*; Build: *Build*; Bases: *Select*; Contacts: *Intercept*; Supply on a station topic: *Start*. 6. Press a button you cannot afford. |
| Expected | 1: funds drop by one and five prices; deliveries arrive at the current base. 2: the stock falls by one and funds rise by the sell price. 3: one and five jobs in the base's queue. 4: the craft gets the pilot (or *no free pilot*); its fit changes from *standard fit* to the items fitted; the recruit joins the roster. 5: each order takes effect with *Done.* in the yellow line. 6: the yellow line says why (not enough money, …). No order needs a key. |

### MT-4-34 — Strategy prompts: modals with buttons

| Field | |
|---|---|
| Preconditions | App 0.16.0 or later. A default campaign (a chapter's title card and offered mission come in the first weeks); a contact for step 2 (Ctrl+J). |
| Steps | 1. Wait for a report (a module finished, the monthly report); press *OK*. 2. Ctrl+J on a selected contact: *Interception*; press *Break off*; again, *Fly the battle* and return. 3. A title card: *Continue*; another: click anywhere. 4. *Mission offered*: *Decline*; at the next, *Fly it*. 5. A story choice: click an option; at another press its number key. 6. A convoy ambush: *Let it fight*. 7. While any prompt is up, click the map, the list buttons and the top bar; roll the wheel; press Enter and Esc on a two-button prompt. |
| Expected | 1: the clock stopped; the prompt over a dimmed screen with the text wrapped; *OK* closes it. 2: break off — *Broke off the interception.*; fly — the battle, then the map. 3: both dismiss. 4: declined — *Declined.*; fly — the mission with the first ready craft. 5: the choice applies (messages, money). 6: the convoy fights on alone. 7: nothing beneath reacts (no selection, no zoom, no speed change); Enter chooses the first button, Esc the last. |

### MT-4-35 — Fitted shields and armour in battle

| Field | |
|---|---|
| Preconditions | App 0.15.0 or later. **Either** the `interceptor` campaign with the player's data (its hulls have one shield and one armour slot; items `shield_type1` – `4`, `armor_type1` – `3`), **or** the default campaign with a test addon `mods/default-armour/` (`pack.yaml`: `kind: addon`, `targets: [default]`) whose `strategy/items.yaml` adds `items: {test_shield: {name: Test shield, kind: shield, cost: 1000, protection: 900}, test_armour: {name: Test armour, kind: armor, cost: 1000, protection: 700}}` and gives `hulls.comet` `slots: {beam: 2, missile: 2, special: 1, shield: 1, armor: 1}`. |
| Steps | 1. Before fitting, fly a campaign battle with a craft (*standard fit*); open the MFD Status page. 2. Buy a shield and an armour item for the craft's base; Hangar › *Fit best* on the craft. 3. Fly the next campaign battle with it (Ctrl+J); read the MFD Status page and the ship status display. 4. Take hits until the shield bands drop. 5. Fly a plain `--mission` of the same class. |
| Expected | 1: the class's own shields and armour (`interceptor`: those of its `fitted:` equipment from your data). 2: the Hangar row lists the fitted items. 3: the shields per facing and the armour are the fitted items' protection (addon: 900 per facing, 700 armour), both full at the start. 4: the bands go out one third at a time. 5: the class's own values again — the fit applies only to the campaign craft's battle. |

### MT-4-36 — `--balance` report

| Field | |
|---|---|
| Preconditions | App 0.15.0 or later; the player's data for step 3. |
| Steps | 1. `openinterceptor --no-original --balance`. 2. Again with `--difficulty cadet` and `--difficulty space_ace`. 3. `openinterceptor --campaign interceptor --balance`. |
| Expected | 1: *balance at difficulty <level>: …*, a header (`class`, `shield`, `armour`, `hull`, `eff.hp`, `dps`, then one column per playable ship id: `comet`, `meteor`, `thunderbolt`), then one row per class from the weakest to the toughest by effective hit points (shield + armour + hull): the seconds of perfect fire each playable ship needs to destroy it, `-` where the ship has no beams; the program exits without a window. Stations and capital ships take many times longer than fighters. 2: the numbers change with the level's variants. 3: the X-COM classes, with the craft's protection from their `fitted:` equipment and stations' hull from their HP charts — no zeros where your data has values. |

### MT-4-37 — Durability: ships and stations last longer

| Field | |
|---|---|
| Preconditions | App 0.15.0 or later. Default campaign; the player's data for step 3. |
| Steps | 1. Fly `mixed-dogfight` (default) at the middle level and count the bursts needed to kill a saucer; note how long your own craft survives. 2. Fly `defend_station` idle (do not fight) and time the station. 3. Fly an `interceptor` raid mission with the Lightning; attack an alien base or outpost in a later mission. 4. Compare with `--balance`. |
| Expected | 1: fighters take noticeably longer to destroy than before 0.15.0 (about four times the punishment), on both sides. 2: the station holds well beyond its old time (at least R-MSN-011's 150 s). 3: the Lightning survives a sustained exchange; stations take minutes of fire, not seconds. 4: the order of toughness matches the report. **Judge the feel**: is anything now too hard to kill? Record findings for a balance pass. |

### MT-4-38 — Default shields and armour: buy, research, fit and fly

| Field | |
|---|---|
| Preconditions | App 0.16.1 or later. A new default campaign (`--no-original --strategy`). |
| Steps | 1. Bases or Market: look at the opening store and the Market list. 2. Hangar › a Comet › *Fit best*. 3. Fly a battle with it (select a contact, Ctrl+J, *Fly the battle*) and open the MFD Status page. 4. Research list: look for *Force fields* and *Saucer alloys*; then Ctrl+K and the Market again. 5. Buy a force field and saucer-alloy plating, wait for the delivery, *Fit best* again and fly another battle. |
| Expected | 1: the store holds 3 deflector screens and 3 steel platings besides the blasters and seeker rockets; the Market offers *Deflector screen* (60,000) and *Steel plating* (30,000) but not yet the better two. 2: the Hangar row lists a deflector screen and steel plating. 3: shields 300 per facing and armour 180, full at the start. 4: *Force fields* opens after *Heat rays*, *Saucer alloys* after *Saucer hull analysis*; after Ctrl+K the Market adds *Force field* (140,000) and *Saucer-alloy plating* (110,000). 5: the better items are fitted (the old ones go back to the store); in battle shields 480 per facing, armour 380. |

### MT-4-39 — Survey report names reserves and features

| Field | |
|---|---|
| Preconditions | App 0.16.2 or later. A new default campaign. |
| Steps | 1. Survey Ajax from the Gatehouse (select Ajax, *Survey*). 2. Run the clock until the report. 3. Survey Cinder the same way. |
| Expected | 2: *Survey of Ajax: cosmium 6/day (1800 in reserve), iron 20/day (unlimited); features: none; research site: none* (resource names as the data spells them; *(after fighting off an attack)* after the name when the ship was attacked). 3: iron 30/day (unlimited) and gold 3/day (600 in reserve); features none. A system with features (Nebula Haven, Tycho Drift) names them, e.g. *features: nebula; research site: nebula_lab*. |

### MT-4-40 — A save from another pack version loads with a notice

| Field | |
|---|---|
| Preconditions | App 0.16.2 or later. A test addon `mods/default-ver/` (`pack.yaml`: `kind: addon`, `targets: [default]`) with `version: 1.0.0` and no other files. |
| Steps | 1. With the addon active, start a default campaign, play a day and leave with *Menu* (it saves). 2. Change the addon's `version:` to `1.1.0`. 3. Main menu › *Continue*. 4. Remove the addon and *Continue* again. |
| Expected | 3: the campaign loads and a Report says *Pack default-ver is now version 1.1.0 (this save was made with 1.0.0)*, with the clock stopped; after OK play goes on. 4: refused, with *this save needs packs that are not loaded: default-ver* in the menu. |

### MT-4-41 — Construction strikes: fly the defence or let it be

| Field | |
|---|---|
| Preconditions | App 0.16.4 or later. A new default campaign; Ctrl+M for money. Strikes are a 12 % daily roll in the second half of a build, so build several facilities (mining 10 days, manufacturing center 15) to see every branch. |
| Steps | 1. Survey Ajax and Cinder; build a mining facility at each and a manufacturing center. 2. Run at *1d*; watch for the first *Construction under attack* prompt. 3. *Let it be*. 4. At the next strike, *Fly the defence* and win. 5. At another, fly and lose (let the site be destroyed). 6. Keep the facilities building to completion and count the strikes per system. 7. With no ready craft (all away, or no pilot), press *Fly the defence*. |
| Expected | 2: no strike before a site is half built; the prompt *Enemy craft are striking the &lt;facility&gt; at &lt;system&gt; under construction. Fly its defence, or let the strike set the work back.* with *Fly the defence* and *Let it be*; the clock stopped. 3: a report *&lt;facility&gt; at &lt;system&gt; was struck: construction set back N days* (a quarter of its build time) and the site finishes that much later. 4: the *Construction defence* battle (until app 0.20.0 a research station at 60 % whatever was struck; since 0.20.0 the struck facility's own type in its stage, MT-4-55, and raiders); back on the map *Construction defence: WIN* and *…: the strike was beaten off*. 5: *… was destroyed under construction*; its diamond is gone from the map. 6: at most three strikes per system. 7: *No ready craft: the strike goes unopposed.* and the set-back report. |

### MT-4-42 — Mission outcomes: capture, losing a facility, the escort's outcome

| Field | |
|---|---|
| Preconditions | App 0.16.3 or later (and 0.16.13 for the Debug list). A test addon `mods/default-outcomes/` (`pack.yaml`: `kind: addon`, `targets: [default]`) with `missions/outcome_test.yaml`: `missions: {outcome_test: {name: Outcome test, player: {class: choose}, roles: {prize: {class: scout_saucer, count: 1, ai: idle, at: {distance: 2km, bearing: [0, 0]}}}, objectives: {win: destroyed_all(prize)}, outcomes: {win: ["lose(mining_facility)"], retreat: [capture]}}}` and `strategy/story.yaml`: `events: {outcome_test: {when: day >= 99999, do: ["mission(outcome_test)"]}}`. A Meteor or Thunderbolt (tractor beam) as the first ready craft: Ctrl+K, buy one, give it a pilot. |
| Steps | 1. Order a mining facility at a surveyed system. 2. Ctrl+D › *outcome_test* › *Fire now*; fly it and destroy the scout. 3. Fire it again; disable the scout, tow it with Shift+T and jump out with H (as in MT-2-04). 4. Research list. 5. Fly an ambushed convoy's escort (MT-4-28) once to a win and once to a loss; read the score and Messages. |
| Expected | 2: back on the map a report *Mining facility at &lt;system&gt; lost*; the facility is gone and its orders with it; *Lost: Mining facility at &lt;system&gt;* in the log. 3: *Captured: scout_saucer* in the log; the prize counts as salvage, so a topic with `requires: salvaged(scout_saucer)` could start. Without `capture` in the outcome nothing is kept. 4: nothing new: the default topics name raids in `salvaged(…)`, not classes. 5: the win adds the mission's `convoy_delivered` score; the loss records *Convoy cargo lost* and the `convoy_lost` score, as well as delivering nothing. |

### MT-4-43 — Research: `requires_any`, hidden topics and `discover`

| Field | |
|---|---|
| Preconditions | App 0.16.6 or later (0.16.13 for the Debug list). A test addon `mods/default-research/` (`pack.yaml`: `kind: addon`, `targets: [default]`) with `strategy/research.yaml`: `research: {either_way: {name: Either way, size: 500, requires_any: [heat_rays, rocketry]}, both_ways: {name: Both ways, size: 500, requires: research(rocketry), requires_any: [heat_rays, ion_rays]}, secret_lab: {name: Secret lab, size: 500, hidden: true}}` and `strategy/story.yaml`: `events: {find_secret: {when: day >= 99999, do: ["discover(secret_lab)"]}}`. |
| Steps | 1. A new default campaign (rocketry known): Research list. 2. Ctrl+D › *find_secret* › *Fire now*. 3. Research list. 4. Research *Heat rays* (or Ctrl+K) and look again. 5. Misspell `heat_rays` in `requires_any` and run `--check`. |
| Expected | 1: *Either way* is offered (one of the two is enough); *Both ways* is not; *Secret lab* is not listed. 2: a report *New research possible: Secret lab*. 3: *Secret lab* offered. 4: *Both ways* offered. 5: an error at `research.either_way.requires` naming the unknown topic. |

### MT-4-44 — Pilot training and dismissal

| Field | |
|---|---|
| Preconditions | App 0.16.7 or later. A new default campaign. |
| Steps | 1. Hangar: select a pilot row. 2. Press *Train*; note the funds; run five days at *1d*; save (*Save* › a slot) and open the save in a text editor. 3. Select the pilot again: *Stop training*. 4. Press Enter, then double-click a pilot row. 5. *Dismiss* a pilot without a craft, then one assigned to a craft. 6. Save, leave and load the slot: is training kept? |
| Expected | 2: the row ends *, training* and the button reads *Stop training*; funds fall by 400 a day for the pilot (beyond other costs); in the save the pilot's stats are about 2 points higher (0.4 a day), never above a stat's maximum (the pilots list shows no stats). 3: training stops. 4: Enter and a double click toggle training (the row's first action); they never dismiss. 5: the pilot leaves the roster; *Dismissed: <name>* in the log; the craft is without a pilot. 6: a pilot in training is still training. |

### MT-4-45 — The monthly evaluation and the Reports list

| Field | |
|---|---|
| Preconditions | App 0.16.9 or later. A new default campaign. |
| Steps | 1. Open the *Reports* list at once. 2. Run to the first monthly report, breaking off every interception. 3. Reports again. 4. Play a month winning battles (Ctrl+J), so the month scores 400 or more. 5. `openinterceptor --no-original --strategy-soak 90`. |
| Expected | 1: *Funds 2,500,000 - score 0 (+0 this month) - 1 bases, 3 craft, 4 pilots* and *No monthly report yet*. 2: the report ends *; rated <rating>*: *Satisfactory* for a score of 0 or more, *Poor* (−50,000) from −300, else *Unacceptable* (−150,000 and the news *The Senate cuts the Guard's funding*). 3: each report dated, newest first, without its *Monthly report:* prefix. 4: *rated Outstanding*, +150,000 and the news *The Senate commends the Guard's month*. 5: the last monthly report printed ends *rated …*. |

### MT-4-46 — Base effects: quarters and defence; dismantling

| Field | |
|---|---|
| Preconditions | App 0.16.10 or later. A new default campaign; Ctrl+M. |
| Steps | 1. Bases list: read the rows under the Gatehouse. 2. Hangar: hire a recruit. 3. Build › *Crew quarters*; Ctrl+B; hire again until refused. 4. Bases list: select a module row; press Enter and double-click it; then press *Dismantle*. 5. Build two *Ray batteries* (Ctrl+B) and let several raids reach the Gatehouse unopposed (*Break off*). 6. Market: buy many items. |
| Expected | 1: each module row has *Dismantle*; a line *Quarters: room for 4 pilots*. 2: refused with *no quarters: room for 4 pilots* (the four starting pilots fill it). 3: *room for 10 pilots*; hiring works until ten living pilots. 4: Enter and the double click do nothing; *Dismantle* removes the module and logs *Gatehouse: <module> dismantled (<half its cost> back)*. 5: about one raid in four on the Gatehouse is driven off — *<place>'s defences drove the raid off* — and loses nothing; the others destroy the newest finished module (since app 0.19.0 they wreck it: MT-4-51). 6: no store limit (the default campaign has no storage modules; since app 0.19.0 it has a store of 120: MT-4-54). |

### MT-4-47 — Factory queue: Move up and Cancel; delivery losses

| Field | |
|---|---|
| Preconditions | App 0.16.11 or later. A new default campaign; Ctrl+M, Ctrl+K. For step 5 a test addon `mods/default-losses/` (`pack.yaml`: `kind: addon`, `targets: [default]`) with `strategy/economy.yaml`: `economy: {delivery_loss: 50%}`. |
| Steps | 1. Factory: *Make 5* of one item, then *Make 1* of two others. 2. Select the third queued row: *Move up*. 3. Select the first row (being worked on): *Cancel*; again *Cancel*; then cancel a job not yet started. 4. Press Enter, then double-click a queued row. 5. With the addon: *Buy 1* five times and wait for the deliveries. |
| Expected | 1: rows *queued: 5 x <item> (… units left on this one)* with *Cancel*; every row but the first also has *Move up*. 2: it swaps with the row above. 3: the job at work drops to one unit (the paid one) and finishes; the second *Cancel* says *the last unit is already under way*; a job not yet started disappears, costing nothing. 4: Enter and the double click move a row up, never cancel. 5: about half arrive; each lost one gives a report *A delivery of 1 x <item> to Gatehouse was lost*, paid all the same. |

### MT-4-48 — Auto-resolve an interception

| Field | |
|---|---|
| Preconditions | App 0.16.12 or later. A new default campaign. |
| Steps | 1. Intercept a contact with three Comets; at the *Interception* prompt press *Auto-resolve*. 2. Repeat with one craft against a larger raid (Ctrl+J with a single ready craft). 3. After a win and after a loss read the map, the score and Messages. 4. At another prompt press Enter, then at another Esc. |
| Expected | 1: the prompt has *Fly the battle*, *Auto-resolve* and *Break off*; *Auto-resolve* flies nothing and reports *Auto-resolved (NN% odds): WIN* or *LOSE*. 2: lower odds. 3: a win removes the contact and applies the mission's win outcome (score, money, salvage); a loss leaves it flying and applies the lose outcome. 4: Enter flies the battle, Esc breaks off. |

### MT-4-49 — Logistics conditions in the Debug list

| Field | |
|---|---|
| Preconditions | App 0.16.13 or later. A test addon `mods/default-queries/` (`pack.yaml`: `kind: addon`, `targets: [default]`) with `strategy/story.yaml`: `events:` `q_survey: {when: survey_known(ajax), chance: 0%, do: ["news(q)"]}`, `q_deposit: {when: deposit(ajax, cosmium) > 5, …}`, `q_feature: {when: feature(nebula_haven, nebula) and research_site(nebula_haven, nebula_lab), …}`, `q_owned: {when: owned(ajax), …}`, `q_lanes: {when: lane_distance(mercury_gate, vesta_reach) == 2, …}`, `q_building: {when: facility_progress(ajax) < 1, …}`, `q_strikes: {when: construction_attacks(ajax) >= 1, …}` (each with `chance: 0%` and the same `do`). |
| Steps | 1. A new default campaign; Ctrl+D; read the `q_` rows. 2. Survey Ajax; read again. 3. Build a mining facility at Ajax; read. 4. After a strike on it (MT-4-41); read. 5. When it is finished; read. 6. Change `ajax` to `atlantis` in one condition and run `--check`. |
| Expected | 1: `q_feature` and `q_lanes` *condition holds*, the others *false*; all *fired 0*. 2: `q_survey` and `q_deposit` hold. 3: `q_owned` and `q_building` hold. 4: `q_strikes` holds. 5: `q_building` false again. 6: an error naming the unknown name `atlantis`. |

### MT-4-50 — A delivery held for room in the store

| Field | |
|---|---|
| Preconditions | App 0.19.0 or later. A new default campaign; Ctrl+M three times (funds for the purchases). |
| Steps | 1. Build › *Supply depot*; Ctrl+B; read the Build list's *Store* line. 2. Market: press *Buy 5* on the Blaster row 22 times (110 blasters on their way). 3. At once, before they arrive: Build list › select the Supply depot row › *Dismantle*; read the *Store* line. 4. Run at *1h* until the deliveries arrive (48 hours). 5. Market: *Buy 1* blaster. 6. Market: *Sell 1* on the Blaster row six times; run one more hour; read the Build list and Messages. |
| Expected | 1: *Store: 14 of 270 used* (the opening stock, 14.4; the hub's 120 and the depot's 150). 2: every purchase accepted. 3: *Gatehouse: Supply depot dismantled (75000 back)*; *Store: 14 of 120 used* (dismantling is allowed: the stock fits without the depot, and what is on its way is not stock yet). 4: the clock stops **once** with a report *Gatehouse: no room in store for 5 x Blaster; it waits until there is*; the store reads *119 of 120 used*. 5: refused in the yellow line: *no room in store: 119 of 120 used, 5 more on its way* (the held delivery counts). 6: an hour later the five blasters are stored without another report (*Store: 118 of 120 used*). |

### MT-4-51 — A wrecked module: losses, Repair and Dismantle

| Field | |
|---|---|
| Preconditions | App 0.19.0 or later. A new default campaign; Ctrl+M. |
| Steps | 1. Build › *Crew quarters*; Ctrl+B. Hangar: hire all five recruits (nine pilots; the Build list's *Quarters: room for 12 pilots*). 2. Run at *1d*; never intercept (break off any interception prompt) until a raid reaches the Gatehouse unopposed and the clock stops. 3. Read the report, the Build list and the Hangar's pilots. 4. Select the wrecked row; press *Repair*; note the funds and read the row. 5. Run 3.5 days; read. 6. Let another raid wreck a module; select its row and press *Dismantle*. 7. Save to a slot, load it, and read the Build list. |
| Expected | 3: a report *Gatehouse: Crew quarters wrecked; lost: &lt;three names&gt;* — the newest working module is the quarters, so room falls from 12 to 6 and the three newest pilots without a craft die; the Build list shows *Crew quarters: wrecked (repair 60,000)* with *Repair* and *Dismantle*, and *Quarters: room for 6 pilots*. 4: funds fall by 60 000; the row reads *Crew quarters: building, 3.5 days*. 5: *Gatehouse: Crew quarters is complete*; room for 12 pilots again. 6: *Gatehouse: &lt;module&gt; dismantled (0 back)* — a wreck brings nothing back. 7: a wreck still shows as wrecked after loading. |

### MT-4-52 — Dismantle a whole base

| Field | |
|---|---|
| Preconditions | App 0.19.0 or later. A new default campaign; Ctrl+M twice. |
| Steps | 1. Build list: look for a *the whole base* row. 2. Map: select Ajax; Bases › *Build a Guard base at Ajax*; Ctrl+B. 3. With the Gatehouse current: Market › Blaster *Buy 5*. 4. Build list: select *Gatehouse: the whole base*; press Enter, then double-click it. 5. Press *Dismantle base*. 6. Read the Bases list, the Hangar, Messages and, after 48 hours, Ajax Station's *Store* line. 7. Build list of Ajax Station: look for *the whole base* again. |
| Expected | 1: none — the last base cannot be dismantled. 2: *Ajax Station* is built (Ajax is about 2 400 units from Mercury Gate, within the Guard base's 3 500). 4: Enter and the double click do nothing. 5: *Gatehouse dismantled (1250000 back)* — half of the hub's 1 800 000 and of its hangar, radar and laboratory. 6: one base, Ajax Station; the three Comets are at Ajax Station (its hangar holds five); the opening stock is in Ajax Station's store, and the five blasters bought for the Gatehouse arrive there. 7: no such row (one base left). |

### MT-4-53 — Placement: a base and a facility refused, with the reason

| Field | |
|---|---|
| Preconditions | App 0.19.0 or later. A new default campaign; Ctrl+M. |
| Steps | 1. Map: select Vesta Reach; Bases › *Build a Guard base at Vesta Reach*. 2. Map: select Tycho Drift; open the Supply list; read the *Build* rows and the info panel's buttons; press the *Manufacturing center* row's button. 3. Select Ajax; Supply. 4. *Survey Ajax from Gatehouse*; run until the survey report; Supply again. 5. Select Mercury Gate; Supply. |
| Expected | 1: refused in the yellow line, *Guard base cannot be built at Vesta Reach* (it is about 4 400 units from the Gatehouse, beyond `base_distance(system) <= 3500`; app 0.19.1 wording). 2: each row ends with its reason — *(Tycho Drift does not suit a Mining facility (not surveyed yet))*, the same for the Research station; the Manufacturing center says only *does not suit a Manufacturing center* (three lanes from the Gatehouse: since app 0.19.1 the survey hint appears only when a survey would make the place suitable); the info panel offers no *Build* button; the button answers with the same reason. 3: the Manufacturing center has no reason (one lane); the Mining facility and Research station say *(not surveyed yet)*. 4: the Mining facility is allowed (Ajax has iron and cosmium); the Research station says *Ajax does not suit a Research station* (Ajax is no research site). 5: Mining facility allowed only after a survey; Manufacturing center allowed (the base's own system). |

### MT-4-54 — The Build list's store line and the supply depot

| Field | |
|---|---|
| Preconditions | App 0.19.0 or later. A new default campaign; Ctrl+M. |
| Steps | 1. Build list: read the *Store* line and the *Supply depot* row. 2. Build › *Supply depot*; read the *Store* line while it is building. 3. Ctrl+B; read. 4. Build a second; Ctrl+B; read. 5. Try a third. 6. Dismantle one depot; read. |
| Expected | 1: *Store: 14 of 120 used*; *Supply depot - 150,000, 7 days (storage)*. 2: *Supply depot: building, 7.0 days*; still *of 120* (a module adds room only once it works). 3: *of 270*. 4: *of 420*. 5: refused, *Gatehouse already has the most storage modules it can hold (2)*. 6: *Supply depot dismantled (75000 back)*; *of 270*. |

### MT-4-55 — Construction stages: map pips, the Supply line and the struck facility in its stage

| Field | |
|---|---|
| Preconditions | App 0.20.1 or later (0.20.0 started the stages at 0 / 50 / 80 %). A test addon `mods/default-stages-test/` with `pack.yaml` (`id: default-stages-test`, `kind: addon`, `targets: [default]`) and `strategy/logistics.yaml`: `logistics: {construction_strikes: {from: 60%, chance: 100%}}` (global sections merge key by key, so only these two change: a strike comes within about a day once a site is 60 % built, i.e. in its second stage). `openinterceptor --no-original --strategy` (default campaign, the addon active). Ctrl+M once or twice for funds. A screenshot tool (on macOS Cmd+Shift+4); the shots are of the original-free default campaign — attach them to the Stage 4 manual-test issue, do not commit them. |
| Steps | 1. Select Ajax; Supply › *Survey Ajax from Gatehouse*; run until the survey reports. 2. Build a **Mining facility** at Ajax (10 days); zoom the map onto Ajax and read the marker and the Supply list's facility row. **Screenshot.** 3. Run at *1d* and watch the pips at about day 6; read the Supply row. **Screenshot.** 4. At the first *Construction under attack* prompt (from 60 % built), **Fly the defence**; look at the site in the battle (from the cockpit, or target it and use the external view). **Screenshot.** Win it. 5. Let the next strike be (*Let it be*); read the pips and the Supply row. 6. Edit the addon to `construction_strikes: {from: 90%, chance: 100%}`; start a new campaign and build a **Manufacturing center** (15 days) at Mercury Gate (the base's own system needs no survey); fly the first strike. **Screenshot.** 7. Let a facility finish. 8. Remove the addon. |
| Expected | 2: a grey diamond beside Ajax with **three small pips** under it, the first filled orange, two hollow grey; the row reads *Mining facility at Ajax: building, stage 1 of 3, 10.0 days* (the days counting down). 3: from 60 % built (about 4.0 days left) two pips filled and *stage 2 of 3*; from 90 % (about 1.0 day left, seen in step 6 or once the strikes are over) three filled and *stage 3 of 3*. 4: the *Construction defence* battle shows a **mining facility** (not a research station) in its **60 % model** (`build_60`, the second construction mesh); raiders attack it; *Construction defence: WIN* on return. 5: *… construction set back 2.5 days*; the site drops back a stage (two pips → one when it falls below 60 %). 6: three pips filled before the strike; the battle shows a **manufacturing center** in its **90 % model** (`build_90`). 7: the diamond turns orange and the pips disappear; the row lists its store. 8: back to the default 12 % a day. |

### MT-4-56 — An attacked survey ship: the prompt, flying it, the report's *suits:*

| Field | |
|---|---|
| Preconditions | App 0.20.0 or later. A test addon `mods/default-survey-test/` with `pack.yaml` (`id: default-survey-test`, `kind: addon`, `targets: [default]`) and `strategy/logistics.yaml`: `logistics: {survey_attack_chance: 100%}` (every survey ship is attacked). `openinterceptor --no-original --strategy`; a ready Comet with a pilot at the Gatehouse (the starting craft are). A screenshot tool, as in MT-4-55. |
| Steps | 1. Select Ajax; Supply › *Survey Ajax from Gatehouse*; run the clock. 2. When it stops, read the prompt and the message log; look at the survey ship's ring on the map; leave the prompt up a moment. 3. **Fly the escort.** In the battle, find the ship you are protecting (target it, external view). **Screenshot.** Keep the grapplers off its two containers until it jumps out. 4. Back on the map, read the report and the Messages list. 5. Survey Cinder; at the prompt press **Fly the escort**, then leave the battle early from the pause menu. 6. Survey Mercury Gate; press **Let it be**. Repeat with other systems until one is lost. 7. Survey another system and fly the battle, but let the grapplers take both containers. 8. Remove the addon. |
| Expected | 2: the clock stopped; **Survey ship attacked** — *The survey ship at Ajax is under attack. Fly its escort, or let it try to get away alone.* — with **Fly the escort** and **Let it be**; the log has *Survey ship under attack at Ajax*; the sky-blue ring has stopped at Ajax. 3: the *Convoy ambush* battle, but the convoy is **one survey ship** — a slim hull with a sensor dish on a mast and **two sample containers** on pylons, two engine bells — not two clippers; grapplers and escorts arrive as in MT-4-28. **Screenshot.** On its jump: *Survey ship battle: WIN*. 4: a report *Survey of Ajax (after fighting off an attack): Cosmium 6/day (1800 in reserve), Iron 20/day (unlimited); features: none; research site: none; suits: Mining facility, Manufacturing center*; the Supply list's Build rows agree. 5: *Survey ship battle: RETREAT*; then either the Cinder report or *Survey ship attacked and lost at Cinder* (a 50 % chance). 6: the same coin flip without a battle; a lost ship leaves *Survey ship attacked and lost at …* and the system stays unsurveyed (its Survey row is back). 7: *Survey ship battle: LOSE* and *… lost at …*. 8: survey ships are attacked a quarter of the time again. (A ship waiting at its site is saved, `held`; that round trip is unit-tested.) |

### MT-4-57 — `interceptor`: the clock dial's six speeds

| Field | |
|---|---|
| Preconditions | App 0.21.0 or later; the player's data. A new `interceptor` campaign (`--campaign interceptor --strategy`) on its main screen (the CSD, as in MT-4-22). |
| Steps | 1. Click the time dial's six holes in turn, slowest (left) first, watching the time readout for about 10 s at each. 2. Press Space, then Space again. 3. Press 1, 2, 3, 4 and 5 in turn. 4. Run the clock until an event (a research topic finishing or a contact). 5. Ctrl+T (the testbed layout): read the clock buttons on the top bar; press Ctrl+T again. 6. Start a default campaign (`--no-original --strategy`) and read its clock buttons. |
| Expected | 1: in about 10 s the clock moves on about 50 s, 10 min, 50 min, 5 h, 10 h and 10 days — 5 s, 1 min, 5 min, 30 min, 1 h and 1 day per second; **the sixth hole is faster than the fifth** (before 0.21.0 both gave the same speed); no hole stops the clock. 2: Space switches between 30 min per second and 5 s per second. 3: 1 min, 5 min, 30 min, 1 h, 1 day per second. 4: the clock drops to 5 s per second (it does not stop) and the event is shown. 5: the buttons read `5s`, `1m`, `5m`, `30m`, `1h`, `1d`, *Save*, *Menu*, the running speed outlined. 6: the default campaign's clock is unchanged: a pause and `1h`, `6h`, `1d`, `5d`. |

### MT-4-58 — `interceptor`: a Lightning reaches about 150 m/s at 50 % throttle and coasts to rest

| Field | |
|---|---|
| Preconditions | App 0.21.0 or later; the player's data. `openinterceptor --campaign interceptor --scenario flight-test --ship lightning`. Beams and shields at their start setting C / C (the `power` instrument or the MFD Status page shows `BEAM C SHLD C`). The status line shows throttle and speed. |
| Steps | 1. Brake (hold B) to a stop if moving; throttle to zero (`\`). 2. Throttle up five steps (`=` five times: 50 %); time the climb and read the settled speed. 3. Full throttle (Backspace). 4. Cycle the beam and shield charge to A (F9 and F10) at full throttle. 5. Hold the afterburner. 6. Release it; throttle to zero (`\`) and time the slowdown. |
| Expected | 2: the speed climbs fast at first (about 130 m/s after 1 s) and settles at **about 150 m/s** (time constant 0.5 s). 3: about 300 m/s. 4: about 450 m/s (the settings no longer take engine power). 5: faster still, but never above 600 m/s (the Lightning's MaxSpeed). 6: the ship **coasts to rest**: speed halves about every 0.35 s and is near zero within about 3 s; it does not drift on. **Judge the feel** against the original if you can; record the numbers. |

### MT-4-59 — `interceptor`: a Lightning rolls at about 286°/s

| Field | |
|---|---|
| Preconditions | App 0.21.0 or later; the player's data. `openinterceptor --campaign interceptor --scenario flight-test --ship lightning`, at rest (throttle zero). |
| Steps | 1. Roll at full deflection (Q / E or the stick) for 3 s; count the turns; release. 2. Pitch at full deflection for 5 s at rest; count the loops. 3. Fly at about 300 m/s and pitch at full deflection again. 4. Watch an AI ship (the practice targets, then a Wraith in `duel-wraith`) turn. |
| Expected | 1: about **0.8 turns per second** (286°/s, 5 rad/s), reached within about half a second (time constant 0.31 s); the roll stops as quickly on release. 2: about 143°/s at rest — a loop in about 2.5 s. 3: slower, about 100°/s (pitch and yaw fall to zero at LockSpeed 1000 m/s; roll does not). 4: AI ships turn at a steady fixed rate with no ease-in; a Wraith rolls faster than it pitches. |

### MT-4-60 — `interceptor`: shield balance routes the recharge

| Field | |
|---|---|
| Preconditions | App 0.21.0 or later; the player's data. `openinterceptor --campaign interceptor --scenario duel-wraith --ship lightning`. The MFD Status page (`SHIELD F n A n EVEN`). |
| Steps | 1. Let the Wraiths hit you from ahead and from behind until both shield banks are well down; break off and fly clear (or let them lose interest). 2. Set the shield charge to E (F10). 3. Balance forward (`S` until the line reads `FWD`); watch both numbers for 10 s. 4. Balance aft (`AFT`); watch. 5. Balance even (`EVEN`); watch until both are full. |
| Expected | 3: **only the fore bank refills** (5 points a second at E); the aft bank stays put until the fore one is full, then the aft one takes all of it. 4: the reverse. 5: each bank gains half; once one is full the other gains all of it. Both banks always top out at the **same** maximum (the balance moves the recharge, not the capacity — in the default campaign it moves capacity instead). |

### MT-4-61 — `interceptor`: per-side armour in the HUD (`ARMOR f/a`)

| Field | |
|---|---|
| Preconditions | App 0.21.0 or later; the player's data. `openinterceptor --campaign interceptor --scenario duel-wraith --ship lightning`; the MFD Status page, then the Target page. |
| Steps | 1. Read the armour line at the start. 2. Let a Wraith hit you **from behind** until the aft shield falls and the armour drops. 3. Turn and take hits from ahead. 4. Target a Wraith and open the MFD Target page; hit it from behind. 5. `openinterceptor --no-original --scenario rocket-vs-saucer`: read the Status page. |
| Expected | 1: `ARMOR a/a  HULL h` — two equal, full banks (fore / aft). 2: only the **second** (aft) number falls; the fore bank stays full; the hull drops only after the aft bank reaches 0, even with fore armour left. 3: now the first number falls. 4: the Target page reads `SHD f/a  ARM f/a`, and the Wraith's aft armour falls. 5: one number, `ARMOR n  HULL h` (the default campaign keeps one pool). |

### MT-4-62 — `interceptor`: duel times against a Wraith, Beginner vs Veteran

| Field | |
|---|---|
| Preconditions | App 0.21.0 or later; the player's data. A stopwatch. |
| Steps | 1. `openinterceptor --campaign interceptor --scenario duel-wraith --ship lightning --difficulty beginner`. Fight both Wraiths with beams only; time each kill from your first hit, and note your shields, armour and hull at the end. 2. The same with `--difficulty veteran`. 3. Repeat each once more. |
| Expected | Beginner is **clearly shorter and less costly**: the Wraiths hold 40 % of their shield and 50 % of their armour protection (Veteran 64 % and 70 %), your hits do × 1.15 and theirs × 0.85, and your own banks hold 150 % / 130 % (Veteran 100 %). Expect kill times at Beginner of roughly two thirds of Veteran's or less. At Veteran the Wraiths are also faster (drive factor 430 – 480 against 350 – 400: top speeds about 215 – 240 m/s against 175 – 200 m/s). Record the times on #45 as the reference for later fidelity work. |

### MT-4-63 — `interceptor`: missile lock — 2.5 s in a 2.5° cone within 3 km, held at 5°, running down off target

| Field | |
|---|---|
| Preconditions | App 0.22.0 or later; the player's data. `openinterceptor --campaign interceptor --scenario gunnery-range --ship lightning`; X-Winders selected (`W`). A stopwatch helps. |
| Steps | 1. Target a drone (`T`) while it is **more than 3 km** away and hold it on the nose. 2. Close to under 3 km and hold the drone **dead centre**, timing from when the lock ring starts to `LOCK`. 3. With the lock held, let the drone drift a little off the nose — about the width of the reticle's centre, under 5° — and back. 4. Let it drift well off (10° or more) for about a second, then bring it back to centre. 5. Build a lock to about half, then swing off target and watch the ring. 6. Fire (`Space`) once locked, then once with no lock. 7. `openinterceptor --no-original --scenario rocket-vs-saucer`: build a lock. |
| Expected | 1: no lock progress beyond 3 km. 2: `LOCK` after **about 2.5 s**, and only while the target is within a **small** cone (2.5°: a drone noticeably off the reticle's centre does not lock). 3: the lock **holds** (the cone doubles to 5° once locked). 4: `LOCK` goes out, but the ring has not emptied: back on target the lock returns after about as long as it was off, not a full 2.5 s. 5: the ring **shrinks** as fast as it grew, not at once. 6: the locked missile homes, turning hard (about 143°/s) and leading the drone; the unlocked one flies straight. 7: the default campaign locks as before — a wide 10° cone, each missile's own lock time, lost at once off target. |

### MT-4-64 — `interceptor`: bolts do not drift with your own sideways motion

| Field | |
|---|---|
| Preconditions | App 0.22.0 or later; the player's data; a ship with VCT, or any ship turned so that it moves sideways. `openinterceptor --campaign interceptor --scenario gunnery-range --ship lightning --view chase`. |
| Steps | 1. Fly at full throttle, then turn the nose 90° without slowing so the ship slides sideways (or slide with the VCT keys). 2. Fire beams while sliding and watch the bolts in the chase view. 3. Fire straight ahead while flying fast forwards. 4. The same in `openinterceptor --no-original --scenario rocket-vs-saucer --view chase`. |
| Expected | 2: bolts leave **straight along the nose** at their muzzle speed and do **not** drift sideways with the ship; the ship slides away from the stream. 3: bolts flying forward pull away from the ship at their muzzle speed only, so a fast ship seems to close on its own shots. 4: in the default campaign bolts carry the ship's velocity and drift with the slide (physics, as before). |

### MT-4-65 — `interceptor`: the lead indicator

| Field | |
|---|---|
| Preconditions | App 0.22.0 or later; the player's data. `openinterceptor --campaign interceptor --scenario gunnery-range --ship lightning`. |
| Steps | 1. Target a circling drone and watch the lead circle as you fly parallel to it at the drone's speed. 2. Aim at the lead circle at 1 – 1.5 km and fire short bursts. 3. Stop dead (throttle 0, wait) and fire at the lead circle again. 4. `--scenario duel-wraith`: watch where the Wraiths' bolts go when you fly straight, then when you jink. |
| Expected | 1: the lead circle sits **ahead of the drone along its own course**, even when you match its speed (it no longer collapses onto the target as it would with relative velocity). 2 and 3: bolts aimed at the circle **hit** whether you are moving or stopped. 4: Wraith fire is close but not exact: about half the time it falls behind you and half the time ahead (a 50 % pilot leads half or one and a half times right), it tracks you less tightly when you jink, and it opens fire only within about 2 – 2.5 km. |


### MT-4-66 — Station shield pool and covered modules

| Field | |
|---|---|
| Preconditions | App 0.22.4 or later. `openinterceptor --campaign interceptor --scenario base-assault --ship lightning` (the player's data); then `openinterceptor --campaign default --scenario outpost-strike`. Target the base (`T`) and read the target box. |
| Steps | 1. Target the alien base: note its shield and hull. 2. Fire at a plasma pod while the base's shields are up; watch the pod's and the base's readouts. 3. Fire at the base from the front, then from behind. 4. Wear the shields down to 0 and hit a pod again. 5. Destroy both shield pods, stop firing and watch the base's shields for 20 s. 6. Default campaign: repeat 2, 4 and 5 on the Dominion outpost. |
| Expected | 1: hull **5,000** (an X-COM base: 6,000); shields **3,000** on both rings. 2: the pod does not lose hull; the base's shields fall instead. 3: both rings fall together, by the same amount, whichever side you hit. 4: once the shields are at 0 the pod takes the hits, and hits on the base go straight to its hull (no armour). 5: **interceptor**: the shields keep what they had and do not recharge; **default**: "STATION SHIELDS DOWN" and they go to 0 when the shield pod dies. While a generator stands the shields climb back at 2 points per second (interceptor) or 5 (default). |


### MT-4-67 — `interceptor`: system damage, mounts and repair

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's data. `openinterceptor --campaign interceptor --scenario duel-wraith --ship lightning`. The MFD Status page (systems) and the hull readout. |
| Steps | 1. Let the Wraiths hit you until the hull is below 75 % and system messages appear; break off and fly clear. 2. Watch the hull and the systems for 30 s. 3. Fight on until a beam mount or launcher is reported destroyed; fire the guns and the missiles. 4. Keep taking hits until the engine is badly damaged. 5. Shoot a Wraith's systems down the same way and watch how it fights. |
| Expected | 1: messages name beam mounts and launchers as well as systems. 2: the **hull climbs about 2 points a second** first if the engine is whole (the engine is repaired first when damaged); then the shield generator, flight control and so on; a system shown destroyed never comes back. 3: a destroyed mount no longer fires (one of two guns fires); a destroyed launcher's missiles are gone and the rack is skipped. 4: thrust falls to half, then a quarter; below 15 % the craft is **disabled** — no thrust, afterburner off — and the hull is repaired before the engine. Turning gets sluggish as flight control is hit but never stops. Missile lock and the hyperdrive work as usual however damaged the sensor and hyperdrive are. 5: a Wraith that lost its guns stops hurting you. |


### MT-4-68 — `interceptor`: AI flying and missiles

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's data. `openinterceptor --campaign interceptor --scenario duel-pirate-lightning --ship lightning`, then `duel-wraith`, then a scenario with wingmen (`mixed-dogfight` or `escort`). |
| Steps | 1. Fly straight and level, then jink, while the pirates attack; watch how they hold their aim. 2. Let a pirate close head-on. 3. In `duel-wraith`, count missile launches over a minute; note whether one comes while the Wraith's nose points well away from you. 4. Run away from the Wraiths, more than 3 km. 5. With wingmen, fly at about 200 m/s and watch them hold formation. |
| Expected | 1: pirates track you tightly (their aim corrects within a frame or two), but half the time lead too little or too much. 2: they break off at about 250 m. 3: Wraiths fire missiles only just after swinging onto you (within about 2.5 s of the aim settling), never with the nose away; launches are at least 5 s apart. 4: pirates and Wraiths sprint after you (slightly faster than their normal top speed); they never light an afterburner. 5: wingmen hold their slots at your speed instead of falling behind; an AI ship never runs out of energy from burning. |


### MT-4-69 — `interceptor`: station layouts, the connection point and minefields

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's data. `openinterceptor --campaign interceptor --scenario station-tour`; then `--scenario base-assault --difficulty superhuman` and `--difficulty beginner`. |
| Steps | 1. Fly round the pirate base and the arms dealer; count their turrets and watch where they sit. 2. Restart `station-tour` a few times. 3. In `base-assault` on Superhuman, look round the alien base from a distance before closing. 4. Bring its shields down, then fire at the underside of the hub (the connection point, about 217 m below its centre) until it is destroyed. 5. Repeat 3 on Beginner. |
| Expected | 1: the arms dealer has five laser turrets — on top, two on the underside angled down, and one on each side; the pirate base up to six — top, bottom and on its mid-ring — each standing on the hull and firing outwards. 2: the pirate base's turret count varies (each is there 75 % of the time on Beginner). 3: mines ring the base (most likely: two rings of four missile mines 4 km out and two of nine explosive mines 2 km out); they go off when you fly near. 4: shots at the underside drain the connection point first (the hull does not drop); "Connection Point Destroyed" appears; the base is not destroyed by it alone. 5: no minefields on Beginner. |


### MT-4-70 — `interceptor`: station and freighter turrets

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's data. `openinterceptor --campaign interceptor --scenario base-assault`, then `station-tour`, then `escort`. |
| Steps | 1. Approach the alien base from 5 km and fly across its front, then hold still at 3 km. 2. Watch an X-COM base's turrets engage an enemy (`station-tour` or a base defence mission). 3. Fly round the pirate base at 2 – 3 km. 4. In `escort`, watch the X-COM freighters' guns when enemies close. |
| Expected | 1: the plasma pods open fire from about 5 km, steadily (about one shot a second each, not bursts), and hit a still target most of the time but miss by up to 20 m sideways now and then; they do not fire at you from behind their facing. 2: X-COM turrets fire at the laser's rate and almost never miss a target in front of them. 3: pirate turrets fire singly at a steady pace, some stop when part of the station is between you and them. 4: each freighter fires from a nose turret and a tail turret (no longer from its own beams), within 2 km. |


### MT-4-71 — `interceptor`: accumulator shields, the Tachyon Pulser, link modes

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's data. `--scenario duel-shade --ship avenger`, then `duel-harbinger`, then `gunnery-range --ship avenger`. |
| Steps | 1. Fire beams at a Shade whose shields are up; watch its shield readout. 2. Bring its shields down with missiles, then fire beams. 3. Let the Harbinger's tachyon turrets hit you; watch hull, armour, systems and how fast they repair. 4. In `gunnery-range`, set linked (the Avenger mixes beam types) and fire; then full; hold the afterburner and watch the energy. |
| Expected | 1: the Shade's shields **rise** under beam fire instead of falling. 2: once down, beams hurt it. 3: the shields drop, then only systems are damaged (mostly the engine) — hull and armour stay — and repair crawls (ten times slower) until everything is whole. 4: linked fires every mount of one beam type together; with little energy, full fires the mounts it can pay for rather than none; energy still recharges while burning, so it drains more slowly than 100 per second. |


### MT-4-72 — `interceptor`: retreat rolls, break-off, the Nova bomb

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's data. `--scenario duel-wraith`, on Beginner and on Superhuman; a campaign craft with the Nova Bomb fitted. |
| Steps | 1. Damage a Wraith badly without destroying its guns; note whether it jumps out. 2. Destroy its beam mounts (system hits) and watch it for 20 s. 3. Fly head-on past a Wraith and time how long it stays away before turning back, on both levels. 4. In a battle, launch the Nova Bomb and watch the radio and the enemies. |
| Expected | 1: it never jumps out because of hull damage. 2: within about 5 – 10 s of losing its last gun it most likely (50 – 75 %) jumps out. 3: it breaks off under 250 m and comes round after about 5 s on Beginner, 3 s on Superhuman. 4: the bomb does not explode when it reaches a ship; "NOVA BOMB ARMED" at 30 s, "NOVA BOMB DETONATED" at 60 s (a flash, no damage), most enemies jump out soon after, then "BATTLE ENDS IN 32 SECONDS" and "… 13 SECONDS". |

## Stage 5 results

No case has been run yet; **no play-through of either campaign has been done**.

| ID | Case | Scenario | Result | Date | Tester / platform | Notes |
|---|---|---|---|---|---|---|
| MT-5-01 | Story: chapter messages and the arc's order | Strategy screen (default) | not run | | | App 0.10.1 |
| MT-5-02 | Story: a choice | Strategy screen (default) | not run | | | App 0.10.1; chapter 8 or the Black Comet truce |
| MT-5-03 | Story: an offered mission, flown and declined | Strategy screen (default) | not run | | | App 0.10.0 |
| MT-5-04 | Story: the Eclipse Engine's shipments and warnings | Strategy screen (default) | not run | | | App 0.10.1 |
| MT-5-05 | Relations: stances, raids and who fights whom | Strategy screen and a battle (default) | not run | | | App 0.10.0, 0.10.3 |
| MT-5-06 | The Archive tab and the encyclopaedia | Strategy screen (default) | not run | | | App 0.10.0 |
| MT-5-07 | Endings: defeat and victory | Strategy screen; `eclipse_assault` (default) | not run | | | App 0.10.1 |
| MT-5-08 | The default campaign played through | Strategy screen (default), middle difficulty | not run | | | Stage 5 exit; log milestone dates |
| MT-5-09 | `interceptor`: the Doomsday arc | Strategy screen (`interceptor`) | not run | | | App 0.10.2; needs the player's data; derived gates |
| MT-5-10 | `--strategy-soak` reports the story | Command line | not run | | | App 0.10.1 – 0.10.2 |
| MT-5-11 | A stance changed by a mission is announced | Strategy screen (default + a test addon) | not run | | | App 0.16.2; #40 |
| MT-5-12 | Event debugger: Ctrl+D and Fire now | Strategy screen (default) | not run | | | App 0.16.13; #47, R-TST-010 |
| MT-5-13 | Start at a chapter: `--strategy --chapter N` | Command line (default) | not run | | | App 0.16.13; #47, R-TST-010 |

## Stage 5 cases

How to start: as for Stage 4 (*Campaign: new game*, or `--no-original --strategy`). Speed 4
(5 days a second) and the cheats (Ctrl+M, Ctrl+K, Ctrl+B) shorten the waits. Keys:
[User guide › Campaign › The story](../../user-guide/campaign.md#the-story).

### MT-5-01 — Story: chapter messages and the arc's order

| Field | |
|---|---|
| Preconditions | App 0.10.1 or later. A new default campaign. |
| Steps | 1. Start the clock. 2. Decline the offered mission (Esc). 3. Run to day 15; then to day 30. 4. Look at Messages. |
| Expected | 1: within the first day the clock stops with *Chapter 1 - The Shadow Falls…* and a mission is offered. 2: *Declined.*; the clock can run on. 3: *Chapter 2* about day 15 and *Chapter 3* about day 30 (or earlier, if both heat rays and deep radar are researched), never out of order. 4: each chapter in the log with its date. |

### MT-5-02 — Story: a choice

| Field | |
|---|---|
| Preconditions | App 0.10.1 or later. A default campaign about to reach chapter 8 (the Cartel), or past month 2 with the raiders still hostile (the truce event may come with 30 % a month). |
| Steps | 1. When *Your choice - 1: … 2: …* appears, press another key (Space, 3). 2. Press 1. 3. In a later campaign (or the next offer) press 2. 4. Open the Archive tab after each. |
| Expected | 1: nothing happens; the clock stays stopped. 2: *Chose: …* in the log; money and the faction's standing change as the option says; a stance change, if any, is announced (*Relations: … are now … (were …)*). 3: the other option's effects. 4: the standings reflect the choice. |

### MT-5-03 — Story: an offered mission, flown and declined

| Field | |
|---|---|
| Preconditions | App 0.10.0 or later. A default campaign with a ready craft and pilot. |
| Steps | 1. At a chapter's offer press Enter; fly and win. 2. At the next offer press Enter and lose or retreat. 3. Send every craft away and wait for an offer; press Enter. |
| Expected | 1: the chapter's mission starts with that craft's hull and fit; back on the map *Mission: WIN (N destroyed)*; the outcome's score and money apply; Archive: battles won +1. 2: *Mission: LOSE* / *RETREAT*; no win counted. 3: *No ready craft to fly it.*, and the offer is gone. |

### MT-5-04 — Story: the Eclipse Engine's shipments and warnings

| Field | |
|---|---|
| Preconditions | App 0.10.1 or later. A default campaign past chapter 3 (*eclipse_known*). |
| Steps | 1. Look in Messages for *Intelligence: the rival's eclipse_engine has begun*. 2. Wait for an *Eclipse Engine shipment* contact; intercept it and win. 3. Let the next one through. 4. Watch the Archive tab over several shipments. |
| Expected | 1: present. 2: the battle is `intercept_scouts`; Archive progress unchanged. 3: *A shipment for the rival's eclipse_engine got through*; progress +1/18. 4: warnings at a third, two-thirds and 90 %; chapters 4, 8, 10 and 11 follow the progress. If it reaches 100 %, the campaign ends in defeat (*engine_lit*). |

### MT-5-05 — Relations: stances, raids and who fights whom

| Field | |
|---|---|
| Preconditions | App 0.10.3 or later. A default campaign where the Black Comet truce is offered (month 2 or later); Ctrl+M for the money. |
| Steps | 1. Archive: note the raiders' stance (hostile). 2. Accept the truce (pay). 3. Archive again; run a month. 4. Fly any battle in which raiders' craft appear (a story mission with hot-rods, e.g. `pocket_ambush` if offered). 5. In another campaign refuse the truce and fly the same battle. |
| Expected | 1: *raiders: hostile (−70)* or so. 2: *Relations: raiders are now neutral (were hostile)*. 3: neutral; *Black Comet* raids still come, but fewer (app 0.22.152); the standing falls by 3 each month. 4: the raiders' craft attack you all the same. 5: as in 4, and as many raids as before. |

### MT-5-06 — The Archive tab and the encyclopaedia

| Field | |
|---|---|
| Preconditions | App 0.10.0 or later. A new default campaign. |
| Steps | 1. Open the Archive tab on day 0. 2. After chapter 4, and after chapter 8, open it again. 3. Win battles three months running; then sit three months without fighting; read the aggression each month. |
| Expected | 1: every faction with its stance and standing; *Rival aggression x1.00; battles won 0*; entries for the Guard, the Dominion and cosmium. 2: the Engine's progress row and the Eclipse Engine entry after chapter 3; the Cartel entry after chapter 7. 3: aggression falls by 0.1 a month while you win three or more battles a month, rises by 0.1 while you do not (between 0.6 and 1.8); raids come more often as it rises. |

### MT-5-07 — Endings: defeat and victory

| Field | |
|---|---|
| Preconditions | App 0.10.1 or later. Default campaigns. |
| Steps | 1. Let the Eclipse Engine be completed: let its shipments through (Ctrl+M keeps you solvent). 2. Press Enter; then choose *Campaign: continue*. 3. Reach chapter 12 (research *victory_design* — Ctrl+K — after chapter 10) and fly `eclipse_assault` to a win; return to the map. |
| Expected | 1: *DEFEAT.* with the ending's text; the clock stops. 2: Enter saves and leaves to the launcher; *continue* shows the ending again (since app 0.12.1; see MT-6-11). 3: the nebula battle with the Engine, a guard fleet that keeps coming and a dreadnought after 90 s; on return *VICTORY.* with the Engine's ending. |

### MT-5-08 — The default campaign played through

| Field | |
|---|---|
| Preconditions | App 0.10.3 or later. A new default campaign at the second difficulty level; no cheats. |
| Steps | Play to an ending. Record the date of each chapter, the Cartel choice, each Engine warning and the ending. Note chapters whose mission did not fit their message (they fly existing missions). |
| Expected | All twelve chapters in order; the campaign ends in one of the four endings. The log of milestone dates is the Stage 5 exit record. |

### MT-5-09 — `interceptor`: the Doomsday arc

| Field | |
|---|---|
| Preconditions | App 0.10.2 or later with the player's data. A new `interceptor` campaign. |
| Steps | 1. Fly battles after 1 February until the first alien message. 2. Research the saucer examinations; watch for messages 2 – 5. 3. Watch the Archive tab for the Doomsday plan and its convoys; let some through. 4. With Ctrl+K, check MacArthur's message and the final mission's offer a week later; win it. |
| Expected | 1: the first message after a battle, not before 1 February. 2: each later message only after its date, its examination and (for 4 and 5) the plan's progress. 3: Doomsday convoys as contacts (`ambush_alien_freighters_escorted`); warnings shown with the original's own texts. 4: the original's MacArthur prompt; the final mission; on its win the victory ending. Note anything that differs from the original — the gates' topics are derived. |

### MT-5-10 — `--strategy-soak` reports the story

| Field | |
|---|---|
| Preconditions | App 0.10.1 or later. |
| Steps | 1. `openinterceptor --no-original --strategy-soak 365`. 2. With the player's data: `openinterceptor --campaign interceptor --strategy-soak 365`. |
| Expected | 1: the summary line, the last monthly report, and `story: arcs [serial N/12], plans [eclipse_engine NN%], aggression X.XX, ending …` with the serial well advanced. 2: the same form with `doomsday` and the Doomsday plan. |

### MT-5-11 — A stance changed by a mission is announced

| Field | |
|---|---|
| Preconditions | App 0.16.2 or later (0.16.13 for the Debug list). A test addon `mods/default-stance/` (`pack.yaml`: `kind: addon`, `targets: [default]`) with `missions/stance_test.yaml`: `missions: {stance_test: {name: Stance test, player: {class: choose}, roles: {foes: {class: scout_saucer, count: 1, at: {distance: 3km}}}, objectives: {win: destroyed_all(foes)}, outcomes: {win: ["relation(prospectors, +60)"]}}}` and `strategy/story.yaml`: `events: {stance_offer: {when: day >= 99999, do: ["mission(stance_test)"]}}`. |
| Steps | 1. A new default campaign; Archive: the prospectors' standing and stance. 2. Ctrl+D › *stance_offer* › *Fire now*; *Fly it*; destroy the scout. 3. Back on the map: OK the mission report. |
| Expected | 1: 15, neutral. 3: at once a second report *Relations: prospectors are now allied (were neutral)*, with the clock stopped; the Archive shows 75, allied. (Until 0.16.2 the change was only logged.) |

### MT-5-12 — Event debugger: Ctrl+D and Fire now

| Field | |
|---|---|
| Preconditions | App 0.16.13 or later. A new default campaign, past chapter 1's title card and mission offer. |
| Steps | 1. Press Ctrl+D. 2. Read the Debug list. 3. *Fire now* on `ch03` (not the arc's next step). 4. *Fire now* on `ch02` (the next step). 5. *Fire now* on `raider_bribe`. 6. Press Tab through the lists; press Ctrl+D again. |
| Expected | 1: a *Debug* button joins the list buttons and its list opens. 2: *Arc serial: step 1 of 12*, then every event as *<id> - fired n, condition holds* (or *false*). 3: ch03's actions run — its title card, the mission offer, the flag `regent_revealed` — and *Debug: fired event ch03* is logged, but the arc stays at step 1. 4: the arc moves to step 2, with ch02's card and offer. 5: the truce choice with both options. 6: Tab passes through Debug while it is shown; Ctrl+D hides the button and opens Bases. |

### MT-5-13 — Start at a chapter: `--strategy --chapter N`

| Field | |
|---|---|
| Preconditions | App 0.16.13 or later. |
| Steps | 1. `openinterceptor --no-original --strategy --chapter 6`. 2. Ctrl+D; Archive; Messages. 3. `--strategy --chapter 99`. 4. `--strategy --chapter six`. 5. `--chapter 3` without `--strategy`. |
| Expected | 1: after a pause (the campaign is played forward headless) the strategy screen opens months into the campaign, with no intro cutscene. 2: *Arc serial: step 6 of 12* or later; the log shows the earlier chapters and auto-played battles. 3: it stops after at most 1500 days or at an ending and opens there (record how long it takes). 4: *--chapter: expected a number*. 5: ignored: the main menu opens as usual. |

## Stage 6 results

No case has been run yet.

| ID | Case | Scenario | Result | Date | Tester / platform | Notes |
|---|---|---|---|---|---|---|
| MT-6-01 | Music in a battle: states and stingers | `colony_defence` or any default mission | not run | | | |
| MT-6-02 | Music on the strategy screen, silence elsewhere | Launcher; strategy screen (default) | not run | | | |
| MT-6-03 | `interceptor` music from the player's data | Any `interceptor` mission | not run | | | |
| MT-6-04 | Volumes: the launcher's M and V keys | Launcher, then any mission | not run | | | |
| MT-6-05 | Skins: art deco and X-COM | Launcher; strategy screen (both campaigns) | not run | | | |
| MT-6-06 | Title cards | Strategy screen (default) | not run | | | |
| MT-6-07 | A Smacker video from the command line | `--video` | not run | | | |
| MT-6-08 | `interceptor`: the alien transmissions | Strategy screen (`interceptor`) | not run | | | |
| MT-6-09 | The default campaign's intro cutscene | Launcher › *Campaign: new game* (default); `--cutscene intro` | not run | | | |
| MT-6-10 | `interceptor`: the opening film | Launcher › *Campaign: new game* (`interceptor`) | not run | | | |
| MT-6-11 | Endings: a film, and the ending shown again | Strategy screen (`interceptor`; default) | not run | | | |
| MT-6-12 | A mission outcome moves a standing | Strategy screen; `pocket_ambush` (default) | not run | | | |
| MT-6-13 | The comms panel | `colony_defence` (default); any mission with wingmen | not run | | | |
| MT-6-14 | Main menu: navigation | Start-up (default; `interceptor`) | not run | | | |
| MT-6-15 | Main menu: options round trip | Main menu › Options | not run | | | |
| MT-6-16 | Credits | Main menu › Credits; `--credits` | not run | | | |
| MT-6-17 | Ship status display: the default cockpit and the glass HUD | `mixed-dogfight` (default), cockpit and chase views | not run | | | App 0.15.1; user request (R-HUD-005) |
| MT-6-18 | Ship status display: X-COM cockpits A, B and C | An `interceptor` scenario with the Lightning, Firestar and Avenger | not run | | | App 0.15.1; placed by eye (derived) |
| MT-6-19 | Main menu: long option values fit | Main menu › Options (`interceptor` available) | not run | | | App 0.14.2 |
| MT-6-20 | Screen layouts: moving the strategy screen's widgets | Strategy screen (default) with a test addon | not run | | | App 0.16.0 |
| MT-6-21 | Good and bad stingers | Strategy screen (`interceptor`); default for comparison | not run | | | App 0.16.2; #49, R-CPN-012 |
| MT-6-22 | A screen layout's background picture | Strategy screen (default + a test addon) | not run | | | App 0.16.2 |
| MT-6-23 | Cutscene text keys; skipping with a click or the gamepad | `--cutscene intro` (default); `--video` (`interceptor`) | not run | | | App 0.16.2; #65 |
| MT-6-24 | `--check` loads voices, music and faces | Command line (default + a test addon; `interceptor`) | not run | | | App 0.16.2; #50 |
| MT-6-25 | Save slots and the Load game page | Strategy screen; main menu (default) | not run | | | App 0.16.14; #48 |
| MT-6-26 | The ending screen | Strategy screen (default + a test addon) | not run | | | App 0.16.14; #48 |
| MT-6-27 | Options: Full screen and Controls | Main menu › Options | not run | | | App 0.16.14; #48 |

## Stage 6 cases

How to start: the launcher, or `--no-original` for the default campaign. References: [Music](../../modding/music.md), [Skins](../../modding/skins.md), [Cutscenes](../../modding/cutscenes.md), [Radio voices › Faces](../../modding/voices.md#faces-on-the-comms-panel).

### MT-6-205 — Two gravities

| | |
|---|---|
| Scenario | `--scenario surface-hills` with `--difficulty cadet`, then `space_ace` |
| Preconditions | App 0.22.125 or later. |
| Steps | Cut the throttle at 2000 m, then recover. Do it in Simple and in Newtonian physics. |
| Expected | On Cadet the rocket sinks gently; on Space Ace it drops fast and needs height to recover. A hard landing damages or destroys it. |

### MT-6-204 — A saucer falls

| | |
|---|---|
| Scenario | A colony raid over a planet |
| Preconditions | App 0.22.125 or later. |
| Steps | Disable a saucer with magnet rays, or shoot its engines out, high above the ground. |
| Expected | It stops hovering, falls and crashes. |

### MT-6-203 — A prisoner's answers

| | |
|---|---|
| Scenario | Default campaign with a mind scanner and prisoners |
| Preconditions | App 0.22.125 or later. |
| Steps | Question several. Open the Archive. |
| Expected | Each takes one prisoner and gives something new. The whole answer is under *What prisoners say*. |

### MT-6-202 — What a captured saucer holds

| | |
|---|---|
| Scenario | Any won battle in the default campaign with a disabled saucer at the end |
| Preconditions | App 0.22.125 or later. |
| Steps | Read the debriefing, then the store and the research topics. |
| Expected | The pilot and the parts with more than half their strength are listed and in the store. *Mind scanner* can be researched. |

### MT-6-201 — The end of a raid on a building site

| | |
|---|---|
| Scenario | Default campaign, a raid on a station under construction |
| Preconditions | App 0.22.125 or later. |
| Steps | Disable or destroy every raider. Let one run after its hyperdrive is shot out. |
| Expected | It gives up over the radio. The mission is won and the countdown to the end starts. |

### MT-6-200 — Hits, energy and missiles

| | |
|---|---|
| Scenario | Any default campaign battle on Cadet and Ranger |
| Preconditions | App 0.22.123 or later. |
| Steps | Fly the first Comet. Let yourself be shot at. Set beams and shields as high as they go and keep firing. Take a missile on full shields. Fire an atomic torpedo at a saucer and at a frigate. |
| Expected | Enemies hit now and then on Cadet and often on Ranger. The energy runs down while you fire and the shields recharge. A missile takes most of a shield bank or all of it. The torpedo is too slow for a saucer that moves and hits the frigate. |

### MT-6-199 — The sight and the message line

| | |
|---|---|
| Scenario | `--no-original --mission runaway` |
| Preconditions | App 0.22.123 or later. |
| Steps | Bring the sight over an enemy at different ranges and while it crosses. Get a missile lock while somebody speaks on the radio. |
| Expected | The sight is red only while a shot would hit. The call stays on the dashboard for its four seconds; lock messages come after it. |

### MT-6-198 — Destroyed parts and the hangar

| | |
|---|---|
| Scenario | A default campaign battle flown from the strategy screen |
| Preconditions | App 0.22.123 or later. |
| Steps | Fight on with shields and armour gone until a gun is destroyed, and come home. Look at the hangar, fly again without a replacement, then fit one. |
| Expected | A notice names what was lost. Its slot is empty and nothing fires from it until it is replaced. Save and load keep it so. |

### MT-6-197 — Fire and arcs

| | |
|---|---|
| Scenario | `--no-original --scenario disabled-showcase`; then *Duel: grappler* with blasters, and with magnet rays |
| Preconditions | App 0.22.123 or later. |
| Steps | Look at the three craft and make each your target. Stop the grappler with either weapon and watch the target screen. |
| Expected | The saucer sparks, the other two burn. Shot with blasters the grappler loses its shields fore or aft to 0 before anything breaks; with broken engines it burns and the screen says ENGINE OUT. With magnet rays it sparks and the screen says DISABLED. It recovers after two to three minutes. |

### MT-6-196 — The man who knew

| | |
|---|---|
| Scenario | `--no-original --strategy --chapter 3`, or launcher mission *The Man Who Knew* |
| Preconditions | App 0.22.122 or later. |
| Steps | Win once with the shuttle never stopped. Another time let it be stopped and shoot the grappler off. Once destroy all three grapplers. Once let a grappler reach the frigate. |
| Expected | One grappler at a time, three waves of raiders. A stopped shuttle is towed towards the frigate; a Guard shuttle comes, stays alongside for thirty seconds and jumps out with the engineer: won. After the third grappler the raiders shoot to kill. If the frigate gets him the mission is lost and the frigate leaves. Winning opens the *Eclipse Engine* entry, and shipments begin. |

### MT-6-195 — Disabled is beaten

| | |
|---|---|
| Scenario | Launcher mission *Engine shipment*, then any battle with a magnet ray and wingmen |
| Preconditions | App 0.22.122 or later. |
| Steps | Disable the cargo while an escort is left, then beat the escort. In another battle disable the last enemy. In a third disable a saucer and wait for it to recover beside your wingmen. |
| Expected | Wingmen leave the disabled cargo alone; it blows up once the escort is gone. The battle is won with the last enemy disabled, and it is listed as captured. The saucer moves again after a minute or two; wingmen go for its systems, and shoot to kill once it fires at one of them. |

### MT-6-194 — Electric arcs

| | |
|---|---|
| Scenario | `--no-original --scenario disabled-showcase` |
| Preconditions | App 0.22.122 or later. |
| Steps | Look at the three craft, shoot one, fly up against one, and wait two minutes. |
| Expected | Arcs flicker irregularly round each. Shots and collisions meet the hull, not the arcs. The radar shows one blip a craft. The arcs stop when a craft has power again. |

### MT-6-193 — The energy focuser

| | |
|---|---|
| Scenario | Default campaign, Bases and Archive |
| Preconditions | App 0.22.120 or later. |
| Steps | Turn the station on the Bases screen to see its foot. Open *Quantum energy focuser* under Guard equipment. |
| Expected | Four red fins hold three white rings round the foot. The entry has its own model. |

### MT-6-192 — Visitors that slide

| | |
|---|---|
| Scenario | Launcher missions *Visitor contact* and *Visitor probe*, then a campaign with a hum drive |
| Preconditions | App 0.22.120 or later. |
| Steps | Fight a triangle, a sphere and the cubes. Bring a triangle to half its shields and chase it. Disable a sphere. |
| Expected | They move sideways and up without turning and can still be hit. The triangle leaves, firing; only a hum drive keeps up. The sphere blows up. |

### MT-6-191 — Jump points

| | |
|---|---|
| Scenario | Launcher missions *Convoy ambush* and *Pocket ambush*, and one over a planet |
| Preconditions | App 0.22.120 or later. |
| Steps | Watch the start; look at the radar; try H outside; fly to the other spiral and jump. Leave by the pause menu away from one. Over the planet climb. |
| Expected | Lightning goes by at the start. Two spirals in the convoy's battle. H is refused outside. The menu warns of losing the craft. Over the planet the line appears high up. |

### MT-6-190 — Finding lanes

| | |
|---|---|
| Scenario | Default campaign |
| Preconditions | App 0.22.120 or later. |
| Steps | Send a probe to a star with several unknown lanes, and a survey ship to another. Watch raiders on unknown lanes. |
| Expected | The probe finds one lane, the survey ship all. The raiders are seen, without a destination. |

### MT-6-189 — Traffic on the map

| | |
|---|---|
| Scenario | Default campaign, the first month |
| Preconditions | App 0.22.120 or later. |
| Steps | Watch the map; click freighters; order a rocket from Earth. |
| Expected | Small arrows in the companies' colours run between mines and works. The order comes from Gateway Station along the lanes. The icons tell the facilities apart. |

### MT-6-188 — Salvage to sell and to study

| | |
|---|---|
| Scenario | Default campaign |
| Preconditions | App 0.22.119 or later. |
| Steps | Win a battle against saucers. Read the debriefing, then open the Sell tab, the laboratory and the Archive. Sell all the wreckage. |
| Expected | *Brought home* lists what was found, and it is in the store. The first wreckage opens *Saucer hull analysis* with a message, and an Archive entry. The topic is still offered after everything is sold. |

### MT-6-187 — A workshop that earns

| | |
|---|---|
| Scenario | Default campaign, a base with a workshop |
| Preconditions | App 0.22.119 or later. |
| Steps | On Works select the Blaster and note its labour, parts and what it sells for. Make several and sell them one after the other. |
| Expected | Each sells for more than labour and ray emitter cost. The price falls a little with each sale, but never below that cost, and recovers in some weeks. |

### MT-6-186 — Limits and part-loaded racks

| | |
|---|---|
| Scenario | X-COM, a new campaign |
| Preconditions | App 0.22.118 or later, with the original's data. |
| Steps | On Purchase hold the arrow up of something dear. On Equip Ships give a craft a missile the base has fewer of than a full rack. |
| Expected | The number stops at what the money and the room allow, with a low beep. The missiles there are get loaded, and a box says they are too few. |

### MT-6-185 — A contact lost and found

| | |
|---|---|
| Scenario | X-COM, a new campaign, some weeks in |
| Preconditions | App 0.22.118 or later, with the original's data. |
| Steps | Send a squadron after a contact that leaves the range of every base and probe, slower than it. Wait until it is out of sight. Try each button in turn on later contacts. |
| Expected | The contact goes from the map, the squadron asks for orders, and without any flies to where it was last seen. If the contact comes back into range an alert says it was reacquired. |

### MT-6-184 — Finding things on the map

| | |
|---|---|
| Scenario | X-COM, a new campaign |
| Preconditions | App 0.22.118 or later, with the original's data. |
| Steps | Click where a base and its star or a squadron overlap. Press the right button on the ball that pans the map. |
| Expected | A list of names pops up; choosing one is like clicking it alone. The ball's list has the bases and the squadrons under way, and brings the map to the one chosen. A click beside a list closes it. |

### MT-6-183 — The plates over the main screen

| | |
|---|---|
| Scenario | X-COM, a new campaign |
| Preconditions | App 0.22.118 or later, with the original's data. |
| Steps | Click Status Reports, then each of its buttons and Back. Do the same with the UFOpaedia. Close each plate. Fly a battle, then open the player report. |
| Expected | A plate covers the six buttons. The six reports open; the UFOpaedia opens at the heading chosen. The close button brings the six buttons back. The player report shows the shots, hits, kills and losses of the battle. |

### MT-6-182 — Orders with one click

| | |
|---|---|
| Scenario | X-COM, a new campaign |
| Preconditions | App 0.22.117 or later, with the original's data. |
| Steps | Launch a squadron. Click it once on the map; click a star once, then twice. Move the pointer over things without clicking. |
| Expected | The squadron's orders open at one click. A click on a star moves nothing. The status bar names what is under the pointer and is empty over nothing. |

### MT-6-181 — A place under attack

| | |
|---|---|
| Scenario | X-COM, a new campaign, some months in |
| Preconditions | App 0.22.117 or later, with the original's data. |
| Steps | Leave a contact that heads for a base or an outpost alone. Let the clock run. |
| Expected | An alert names the place. Reports follow at the first damage and at each further quarter of the hull. If the station falls, a base is gone with all in it; an outpost is out of use for 49 days. |

### MT-6-180 — Questions before it is done

| | |
|---|---|
| Scenario | X-COM, a new campaign |
| Preconditions | App 0.22.117 or later, with the original's data. |
| Steps | Change a lab's topic; place an order; put goods on the form and leave the page; sell; dismiss a pilot; give a pilot another craft; build a better sensor. |
| Expected | Each asks first, and No changes nothing. |

### MT-6-179 — Buying and selling ships

| | |
|---|---|
| Scenario | X-COM, a new campaign |
| Preconditions | App 0.22.117 or later, with the original's data. |
| Steps | Purchase: look at the Lightning's price. Sell: sell a Lightning. Order more than the store has room for. |
| Expected | A new Lightning costs $1,029,100 at the start and sells for $823,280. The free cargo space is a number, never "no limit", and the order that is too big is refused. |

### MT-6-178 — The whole story

| | |
|---|---|
| Scenario | X-COM, a new campaign, played to the end |
| Preconditions | App 0.22.117 or later, with the original's data. |
| Steps | Follow the messages, capture a container, use the MacArthur and win the last mission. |
| Expected | The five messages come in order, a captured container opens its topic, and the ending plays. The simulated player never gets this far, so only play shows it. |

### MT-6-177 — Hidden ways

| | |
|---|---|
| Scenario | Default campaign, some weeks in |
| Preconditions | App 0.22.116 or later. |
| Steps | Watch Dominion craft come and go, with their course lines. Send craft after one. |
| Expected | They appear and vanish at stars such as Far Harbour and Styx Landing. Between those and their hidden places nothing shows: no mark, no line, no name in a list. Craft after one wait and do not follow. |

### MT-6-176 — Hit by a rocket

| | |
|---|---|
| Scenario | `--mission duel-hotrod`, then any battle with rockets on both sides |
| Preconditions | App 0.22.116 or later. |
| Steps | Hit a saucer with Seekers from behind, from the side and on a wing. Let one hit you. |
| Expected | A direct hit throws the craft into a spin that starts where it was struck. Control comes back after a second or two. Big ships turn little, stations not at all. |

### MT-6-175 — Running into things

| | |
|---|---|
| Scenario | Any battle |
| Preconditions | App 0.22.116 or later. |
| Steps | Look at the shield gauge and fly into a saucer; then into a station. |
| Expected | The shield on the side that hit loses a fifth of its full charge, once for each bump. |

### MT-6-174 — Parts come by themselves

| | |
|---|---|
| Scenario | New default campaign with a workshop, *Heat rays* researched |
| Preconditions | App 0.22.116 or later. |
| Steps | Queue heat rays. |
| Expected | The Works screen says what the parts cost and whom they come from. They arrive, and the rays are made. The Archive has *Ray emitter* and *Hull plating*. |

### MT-6-173 — The drive that needs no lanes

| | |
|---|---|
| Scenario | Default campaign, late, or `--chapter 13` |
| Preconditions | App 0.22.116 or later. |
| Steps | Fit the cosmium-115 drive to one craft of two, then to both, and send them to a star without a lane and to the Dark Moon. |
| Expected | Only when both have it do they go, straight across. |

### MT-6-172 — The science vessel and the flagship

| | |
|---|---|
| Scenario | `--mission belt_harvest`, `flagship`, `pod_115` |
| Preconditions | App 0.22.116 or later. |
| Steps | Disable each target, tow or board it, and jump. |
| Expected | The science vessel gives cosmium-115 for four drives, the pod for one. The flagship opens the topic *The flagship's charts*. |

### MT-6-171 — Interceptors keep to the lanes

| | |
|---|---|
| Scenario | Default campaign |
| Preconditions | App 0.22.116 or later. |
| Steps | Send craft after raiders on another lane. |
| Expected | They fly from star to star and never across. |

### MT-6-170 — Three errands of the Regent

| | |
|---|---|
| Scenario | `--mission mining_raid`, `strange_ring`, `survey_flight` |
| Preconditions | App 0.22.115 or later. |
| Steps | Fly each; let one of each run out. |
| Expected | Harvesters go from rock to rock and leave after the third. The ring is ready after ten minutes, with warnings before. The survey ship gives up at half its hull; holding within 300 m takes its charts. |

### MT-6-169 — A quieter first month

| | |
|---|---|
| Scenario | New default campaign |
| Preconditions | App 0.22.115 or later. |
| Steps | Play two months. |
| Expected | About five to eight contacts in the first month, some days apart, and not all of them saucer raids. Often a great attack at the end. |

### MT-6-168 — The defector

| | |
|---|---|
| Scenario | `--mission cargo_inspection` |
| Preconditions | App 0.22.115 or later. |
| Steps | Once find the defector and guard the shuttle; once let the pirates find them first and shoot their shuttle down to a drifting hull; once let it go. |
| Expected | A shuttle comes for each side that knows. Saucers come soon after either docks and shoot at everybody. Won only when our shuttle has jumped with the defector; a drifting pirate shuttle is boarded by ours. |

### MT-6-167 — How far fuel goes

| | |
|---|---|
| Scenario | Default campaign, a Comet and a rocket with a better engine |
| Preconditions | App 0.22.115 or later. |
| Steps | Send each to near and far stars. |
| Expected | Too far an order is refused with the hours it needs. Craft are home before their tanks are dry. |

### MT-6-166 — Lanes to be found

| | |
|---|---|
| Scenario | New default campaign |
| Preconditions | App 0.22.115 or later. |
| Steps | Look at the map; send craft to a star without a lane; send a probe to a star at the edge of the known lanes and wait. |
| Expected | Only the lanes at your base and the companies' works show. The order is refused. Halfway through its life the probe reports its lanes, and craft can take them. Facility marks are half as large as before. |

### MT-6-01 — Music in a battle: states and stingers

| Field | |
|---|---|
| Preconditions | App 0.11.0 or later. Default campaign (`--no-original`). Music volume above 0. |
| Steps | 1. Start a mission and hold position away from the enemy. 2. Fly towards the enemy until it is on radar within 10 km. 3. Close to under 3.5 km. 4. Win the mission; in another run lose or retreat. |
| Expected | 1: calm cruise music, two segments alternating. 2: at the end of the segment playing, the threat music (pulsing bass, theremin). 3: at the next segment end, the battle music (snare, brass stabs). Changes never cut a phrase. 4: a rising fanfare with the computer voice on a win; a falling figure on any other result. |

### MT-6-02 — Music on the strategy screen, silence elsewhere

| Field | |
|---|---|
| Preconditions | App 0.11.0 or later. Default campaign. |
| Steps | 1. Sit in the launcher. 2. *Campaign: new game* (skip the intro). 3. Fly an offered mission and return. 4. Open the model viewer. |
| Expected | 1: silence. 2: slow strategy music (pads, glockenspiel). 3: battle music during the battle, strategy music again on the map. 4: silence. |

### MT-6-03 — `interceptor` music from the player's data

| Field | |
|---|---|
| Preconditions | App 0.11.0 or later with the player's data. |
| Steps | 1. Fly several different missions; note the music in each. 2. Fly the same mission twice. 3. Open the strategy screen. |
| Expected | 1: the original's loop sets; different battles may use different sets. 2: the same set both times (chosen by the battle's seed). 3: cruise loops. No `sound: …` lines for `cruise*`, `threat*`, `battle*` or the stingers at start-up. |

### MT-6-04 — Volumes: the launcher's M and V keys

| Field | |
|---|---|
| Preconditions | App 0.12.1 or later. |
| Steps | 1. Read the packs line. 2. Press M repeatedly; then V. 3. Quit and look in `settings.yaml`. 4. With music 0 % and effects 100 % fly a mission; then music 100 % and effects 25 %. |
| Expected | 1: *Music 70% (M)   Effects 100% (V)*. 2: M goes 100, 0, 25, 50, 75, 100 %; V likewise from 100 to 0, 25 … Each change shows at once. 3: `audio: {music: …%, effects: …%}` with the last values. 4: silent music with full effects; then loud music and quiet weapons, explosions and voices. |

### MT-6-05 — Skins: art deco and X-COM

| Field | |
|---|---|
| Preconditions | App 0.11.1 or later; the player's data for step 3. |
| Steps | 1. Open the launcher with the default campaign. 2. *Campaign: new game*; look at the map and the tab panel. 3. Press Tab in the launcher to switch to `interceptor`; open its strategy screen. |
| Expected | 1: dark navy background, cream text, a dark-gold selection bar. 2: the map and the tab panel framed in gold with stepped corner ornaments that do not stretch; the active tab highlighted. 3: green-on-steel colours and plain bordered panels (no frame art). |

### MT-6-06 — Title cards

| Field | |
|---|---|
| Preconditions | App 0.11.1 or later. A new default campaign. |
| Steps | 1. Start the clock. 2. Press Enter on the card. 3. Run to about day 15. 4. Open Messages. |
| Expected | 1: within the first day a card fills the middle of the screen in the gold frame: *Chapter 1 - The Shadow Falls* large, its hook beneath, *(Enter)* bottom right; the clock stopped. 2: the card goes; the chapter's mission is offered. 3: the chapter 2 card. 4: each chapter title in the log. |

### MT-6-07 — A Smacker video from the command line

| Field | |
|---|---|
| Preconditions | App 0.12.0 or later with the player's data. |
| Steps | 1. `openinterceptor --video original:alientrans1.smk`. 2. Resize the window during playback. 3. Again, and press Esc half-way. 4. `--video original:mfdanim.mps#<member>` with a member name from the pack. |
| Expected | 1: the film plays centred and letterboxed, its sound in step with the picture; at the end the launcher. 2: the picture stays fitted. 3: picture and sound stop at once; the launcher. 4: a short talking-head clip plays (main `319a31b`). |

### MT-6-08 — `interceptor`: the alien transmissions

| Field | |
|---|---|
| Preconditions | App 0.12.0 or later with the player's data. An `interceptor` campaign about to receive the first alien message (fly battles after 1 February). |
| Steps | 1. Fly battles until the first message. 2. Let the film run to its end. 3. Look at the map. |
| Expected | 1: the message, then the transmission film fills the screen. 2: back to the strategy screen where it was, clock stopped, the message in the log. 3: no music during the film; strategy music again after it. |

### MT-6-09 — The default campaign's intro cutscene

| Field | |
|---|---|
| Preconditions | App 0.13.0 or later. Default campaign. |
| Steps | 1. *Campaign: new game*; watch to the end. 2. Again, press Esc after a few seconds. 3. `openinterceptor --no-original --cutscene intro`. |
| Expected | 1: black bars top and bottom; three Comets fly past the camera in the `orbit` environment; the camera cuts to a chase view behind the leader, which fires; the saucer explodes with debris and sound; a cut to the Gatehouse station; three captions in the bottom bar in the skin's font; then the strategy screen. 2: the strategy screen at once. 3: the same scene; then the launcher. |

### MT-6-10 — `interceptor`: the opening film

| Field | |
|---|---|
| Preconditions | App 0.13.0 or later with the player's data. |
| Steps | 1. *Campaign: new game*. 2. Skip with Enter. |
| Expected | 1: the original's opening film (`animation1`; *derived* that it is the opening) before the strategy screen. 2: the strategy screen. Note whether the film matches what the original shows first. |

### MT-6-11 — Endings: a film, and the ending shown again

| Field | |
|---|---|
| Preconditions | App 0.12.1 or later. An `interceptor` campaign at the final mission (Ctrl+K helps), and any campaign that has ended. |
| Steps | 1. Win the final mission. 2. Press Enter on the ending. 3. *Campaign: continue*. |
| Expected | 1: the credits film, then *VICTORY.* with the ending's text. 2: saved; the launcher. 3: the ending's banner again, not a stopped map. |

### MT-6-12 — A mission outcome moves a standing

| Field | |
|---|---|
| Preconditions | App 0.12.1 or later. A default campaign where `pocket_ambush` is offered (chapter 5, or the Cartel raid choice). |
| Steps | 1. Archive tab: note the raiders' standing. 2. Fly `pocket_ambush` and win. 3. Archive again; Messages. |
| Expected | 3: the raiders' standing 5 lower than before (beyond any monthly drift). A stance change, if one happens, is in the log; it does not stop the clock. |

### MT-6-13 — The comms panel

| Field | |
|---|---|
| Preconditions | App 0.13.1 or later. Default campaign. |
| Steps | 1. `--no-original --mission colony_defence`; wait. 2. Give a wing order (`]`, then 1 – 6) in a mission with wingmen.  |
| Expected | 1: about 3 s in, with the radio clip, a green-framed panel at the top left shows the generated CRT portrait of Colony Control and *COLONY CONTROL* beneath, for about 2.5 s. 2: the Guard Wing portrait and *GUARD WING* while the wingman answers. With a voice set that has no `face`, animated signal bars instead; with a chatter clip of no speaker, *COMMS*. |

### MT-6-14 — Main menu: navigation

| Field | |
|---|---|
| Preconditions | App 0.14.0 or later. Default campaign; first with no save, then with one. |
| Steps | 1. Start `openinterceptor --no-original` with no save. 2. Move through the items with Up/Down (and the pad's D-pad); press Enter on *Battles & tools*, then Esc. 3. *New campaign*; skip the intro; Esc on the map. 4. Look at the items again. 5. *Continue*; Esc. 6. Esc on the main page. |
| Expected | 1: the menu, not the launcher: *Perils of the Void* and its subtitle over a starfield, a Comet turning to the right, the items in the gold-framed panel, the strategy music (the default set has no `menu` state); no *Continue*. 2: the selection wraps; the launcher opens; Esc returns to the menu. 3: the intro, then the map; Esc saves and returns to the menu. 4: *Continue* now first. 5: the map as saved; Esc back to the menu. 6: the game quits. |

### MT-6-15 — Main menu: options round trip

| Field | |
|---|---|
| Preconditions | App 0.14.0 or later. Default campaign; the player's data for the campaign row. |
| Steps | 1. Options; Left/Right on Music and Effects; listen in a battle. 2. Change Physics (on a level that allows Simple). 3. Change Difficulty. 4. Change Campaign (with `interceptor` available). 5. Quit and restart; open Options; look at `settings.yaml`. |
| Expected | 1: each press moves a quarter and stops at 0 % and 100 %; the volumes apply at once. 2: Simple / Realistic toggles. 3: the campaign reloads and the menu reopens on Options with the new level. 4: the other campaign's menu, on Options, in its skin. 5: every choice kept; `settings.yaml` has `audio`, `game.physics`, `game.difficulty` and `game.campaign` to match. Physics is not listed on levels that do not allow Simple; Campaign only with more than one campaign. |

### MT-6-16 — Credits

| Field | |
|---|---|
| Preconditions | App 0.14.0 or later; the player's data for step 3. |
| Steps | 1. Default campaign: Credits; watch to the end. 2. Again, press Esc part-way. 3. `interceptor`: Credits. 4. `openinterceptor --no-original --credits`. |
| Expected | 1: the lines rise from below over the stars, headings (*Perils of the Void*, *Music*, …) in the skin's accent colour, then *Engine*, *OpenInterceptor* and the rest; back to the menu when the last line leaves the top. 2: the menu at once. 3: the CD's credits film plays, then the menu. 4: the roll at start-up, then the menu. |

### MT-6-17 — Ship status display: the default cockpit and the glass HUD

| Field | |
|---|---|
| Preconditions | App 0.15.1 or later. Default campaign. |
| Steps | 1. Start `mixed-dogfight` with the Comet in the cockpit view; look at the third gauge bezel right of the MFD. 2. Let enemies hit you from ahead, then from behind; watch the arcs. 3. Shift the shield balance forward and aft. 4. Let the hull take damage. 5. Lose one facing entirely. 6. Switch to the chase view (glass HUD). 7. Open the layout editor (F12) and Tab through the instruments. |
| Expected | 1: a round display with a small top-down craft in the middle, a three-band arc ahead and one behind, all lit green. 2: hits ahead put out fore bands one third at a time (green, then amber, then red); hits behind the aft. 3: the bands follow each facing's share. 4: the craft's colour moves from green through amber to red. 5: that arc blinks red. 6: the same display where gauge 3 (the shield needle) used to be, with a thin ring around it. 7: `ship_status` is one of the instruments and can be moved. |

### MT-6-18 — Ship status display: X-COM cockpits A, B and C

| Field | |
|---|---|
| Preconditions | App 0.15.1 or later; the player's data. |
| Steps | 1. Fly an `interceptor` scenario in the Lightning (cockpit A), cockpit view; look at the round ship display in the art. 2. The same in the Firestar (B) and the Avenger (C). 3. Take shield and hull damage. 4. Where the display sits off-centre, press F12, move `ship_status` onto the art's display, save; restart and check. |
| Expected | 1 – 2: the craft and its arcs sit inside the art's round display, centred, not spilling onto the panel around it (placed by eye: note any offset in pixels). 3: as MT-6-17. 4: the saved addon moves it; report the corrected rectangles so the pack's values can be updated. Gauges 1 – 4 still work. |

### MT-6-19 — Main menu: long option values fit

| Field | |
|---|---|
| Preconditions | App 0.14.2 or later; the player's data, so both campaigns are available. A small window for step 3. |
| Steps | 1. Main menu › Options; step the Campaign row to the X-COM campaign. 2. Step through the other rows. 3. Make the window small and look again. 4. The launcher's campaign line. |
| Expected | 1: the value reads *X-COM: Interceptor* (no *(original data)* suffix) and fits beside its label, drawn smaller if needed, never over the label. 2: short values keep the normal size. 3: a long value shrinks, but never below half size; it stays legible. 4: the campaign is named *X-COM: Interceptor*. |

### MT-6-20 — Screen layouts: moving the strategy screen's widgets

| Field | |
|---|---|
| Preconditions | App 0.16.0 or later. A test addon `mods/default-layout/` (`pack.yaml`: `kind: addon`, `targets: [default]`) with `rules/screens.yaml`: `screens: {starmap: {widgets: {map: [482, 52, 790, 660], nav: [8, 52, 466, 72], info: [8, 132, 466, 212], panel: [8, 352, 466, 360]}}}`. |
| Steps | 1. Open the default campaign's strategy screen. 2. Use the map, the lists and a prompt. 3. Change the addon to name a widget `radar`; run `--check`. 4. Change `map` to three numbers; run `--check`. 5. Remove the addon. |
| Expected | 1: the map on the right and the list buttons, info and list panels on the left; the top bar unchanged. 2: everything works as in MT-4-29 – MT-4-34 in the new places (clicks land on what is drawn). 3: an error naming the file and *widgets.radar: not one of top, map, nav, info, panel*. 4: *widgets.map: expected [x, y, w, h]*. 5: the engine's layout again. |

### MT-6-21 — Good and bad stingers

| Field | |
|---|---|
| Preconditions | App 0.16.2 or later. The `interceptor` campaign with the player's data: only its music sets have `good` and `bad` stingers (`goodre1.wav`, `badre1.wav`, …); the default campaign's music has only `victory` and `death`. |
| Steps | 1. On the strategy screen, let a research topic finish. 2. Fly a battle and win; return to the map. 3. Fly one and lose or retreat. 4. Reach an ending (MT-6-26). 5. The same in the default campaign. |
| Expected | 1: with the *Research complete* report a short upbeat sting plays over the strategy music. 2: the good sting as the map returns (after the battle's own victory sting). 3: the bad sting (any result but a win). 4: a victory plays the good sting, a defeat the bad. 5: no sting on the map (record it: the default music defines none). |

### MT-6-22 — A screen layout's background picture

| Field | |
|---|---|
| Preconditions | App 0.16.2 or later. A test addon `mods/default-backdrop/` (`pack.yaml`: `kind: addon`, `targets: [default]`) with `rules/screens.yaml`: `screens: {starmap: {background: textures/backdrop.png}}` and a picture of your own at `textures/backdrop.png`. |
| Steps | 1. Open the strategy screen. 2. Resize the window. 3. Point `background` at a file that does not exist; start from a terminal. |
| Expected | 1: the picture fills the window behind the map and the panels (they draw over it). 2: it stretches to the new size. 3: the screen draws without a picture, and standard error has *screens.starmap.background textures/<file>: …* once. |

### MT-6-23 — Cutscene text keys; skipping with a click or the gamepad

| Field | |
|---|---|
| Preconditions | App 0.16.2 or later. A gamepad for steps 4 – 5; the player's data for step 5. |
| Steps | 1. `openinterceptor --no-original --cutscene intro`; watch it to the end. 2. Again; click the left mouse button. 3. A test addon `mods/default-de/` (`pack.yaml`: `kind: addon`, `targets: [default]`) with `text/de/cutscenes.yaml` giving `cutscene.intro.line1` – `line3` your own words; run step 1 with `--language de`. 4. Again; press the pad's A (then B, then Start in later runs). 5. `--campaign interceptor --video original:alientrans1.smk`; press the pad's Start. 6. In a copy of `intro.yaml` in an addon, change a caption to `@cutscene.intro.nothing`; run `--check`. |
| Expected | 1: the captions *The frontier, 2084.*, *Regent Vexor's saucers prowl the cosmium belts...*, *Only the Interplanetary Guard stands in their way.* as before. 2: skipped at once. 3: your words. 4: skipped by each button. 5: the film is skipped. 6: an error *text: missing key …* naming the key and `cutscenes/intro`. |

### MT-6-24 — `--check` loads voices, music and faces

| Field | |
|---|---|
| Preconditions | App 0.16.2 or later. A test addon `mods/default-media/` (`pack.yaml`: `kind: addon`, `targets: [default]`) with `rules/media.yaml`: `music: {serial: {stingers: {good: music/missing.wav}}}` and `voices: {colony_control: {face: faces/nobody.png}}`. |
| Steps | 1. `openinterceptor --no-original --check` without the addon. 2. With the addon. 3. With the player's data: `--check --campaign interceptor`. |
| Expected | 1: passes. 2: errors naming `music/missing.wav` and *voices.colony_control.face faces/nobody.png: …*; exit status 1. 3: passes when the data is complete (every loop, stinger and voice clip found). |

### MT-6-25 — Save slots and the Load game page

Replaced by [MT-6-90](#mt-6-90-ten-save-slots-and-the-game-menu) since app 0.22.83.

| Field | |
|---|---|
| Preconditions | App 0.16.14 or later. No `saves/default-*.yaml` in the user data folder. |
| Steps | 1. A new default campaign; play a day; press *Save* in the top bar. 2. *Slot 2*. 3. *Save* again; *Cancel* (or Esc). 4. Play on a few days; *Menu*. 5. Main menu › *Load game*. 6. Enter on an empty slot; on *Slot 2*; then (from the menu again) on *Automatic save*. 7. Delete `saves/default-2.yaml` and restart. |
| Expected | 1: a *Save game* prompt — *Choose a slot. (F5 and leaving the map save automatically.)* — with *Slot 1*, *Slot 2*, *Slot 3*, *Cancel*; the clock stopped. 2: *Saved to slot 2*; the file `saves/default-2.yaml`. 3: nothing saved. 4: the menu lists *Continue*, *New campaign*, **Load game**, … 5: *Automatic save* and *Slot 1* – *Slot 3*, each *empty* or how long ago it was written (*just now*, *5 minutes ago*, *2 hours ago*, *3 days ago*), then *Back*; hint *Enter: load    Esc: back*. 6: an empty slot does nothing; *Slot 2* opens on the day it was saved; *Automatic save* on the later day. 7: no *Load game* item. |

### MT-6-26 — The ending screen

| Field | |
|---|---|
| Preconditions | App 0.16.14 or later. A test addon `mods/default-end/` (`pack.yaml`: `kind: addon`, `targets: [default]`) with `strategy/story.yaml`: `events: {end_win: {when: day >= 99999, do: ["victory(engine_destroyed)"]}, end_lose: {when: day >= 99999, do: ["defeat(last_base)"]}}`. (Or reach an ending as in MT-5-07.) |
| Steps | 1. A new default campaign; Ctrl+D › *end_win* › *Fire now*. 2. Read the screen. 3. *Credits*. 4. Main menu › *Continue*. 5. A new campaign; fire *end_lose*; press Enter (another time Esc, another *Main menu*). |
| Expected | 2: the map darkened; a large panel with *VICTORY* in the skin's border colour, the ending's text wrapped beneath, the record *<date> - final score N - n battles won - n bases, n craft*, and the buttons *Credits* and *Main menu*. 3: the credits, then the main menu; the campaign was saved. 4: the ending screen again. 5: *DEFEAT* in the accent colour; Enter, Esc and *Main menu* all save and go to the menu. |

### MT-6-27 — Options: Full screen and Controls

| Field | |
|---|---|
| Preconditions | App 0.16.14 or later. |
| Steps | 1. Options › *Full screen*: Left, Right or Enter. 2. Quit and start again. 3. Start with `--windowed`. 4. Set *Full screen* Off; restart. 5. Options › *Controls...*; Esc. 6. Battles & tools › the launcher's controls entry; Esc. |
| Expected | 1: the window goes full screen at once; the row reads *On*; `settings.yaml` has `graphics: fullscreen: true`. 2: starts full screen. 3: starts in a window (the setting stays on). 4: *Off*; starts in a window. 5: the controls screen; leaving it returns to the main menu. 6: since 0.16.14 leaving it also returns to the main menu, not the launcher (record whether that is wanted). |

### MT-6-28 — Sheet fonts on the original screens

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy` (the CSD). 2. Look at the four green readouts and the status bar. 3. `--screen purchase`, then `--screen manufacture`. 4. `--screen bases`, `equip_ships`. 5. `--no-original --check`. |
| Expected | 2: time, weekday, date and funds in the original's white-and-green font, each centred in its bar (the time with evenly spaced digits); the status bar's text centred in it. 3: the funds in yellow, centred in the dark slot under the shelf (not above it). 4: the base name in the white body font on the title strip. 5: no errors (the default skin's generated fonts load). Screenshots of app 0.22.5 are in the parity M2 report. |

### MT-6-29 — Lists, text buttons and dialogs on the original screens

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy --screen <id>` for `purchase`, `manufacture`, `research`, `bases`, `equip_ships`, `base_stats`, `ufopedia`, `reports`. 2. Click a row, then each action button; double-click a row; scroll with the wheel. 3. `--strategy --notice "Hello there"` with `interceptor`, then with `--no-original` (default). Press Enter. |
| Expected | 1: every list in the white body font inside its art panel; nothing drawn across the art; Research's rows on the eight black slots; the selected row's text and its buttons in their black boxes; the base name centred on the top strip. 2: the selected row highlighted; a pressed button shows a green fill and acts on the click; a double click does the first action. 3: a message box with the caption in the readout font, the text wrapped and an OK text button 25 px above the bottom; default: the same in its gold and cream. Enter closes it. |

### MT-6-30 — Compact list boxes: columns, pulsing bar, scroll arrows

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy --screen purchase`. 2. Watch the selected row for a few seconds. 3. Hold the mouse on a row. 4. Click the down arrow once; then hold it. 5. Scroll to the end; then to the top. 6. `--screen equip_ships`; `--screen manufacture`. |
| Expected | 1: eleven rows in the white body font under the green strip, the strip showing PURCHASE, SIZE, COST, STORES and QUANTITY (no `#`), each cell under its header. 2: the bar's green brightens and dims smoothly about every 2.5 s. 3: the row flashes amber while held. 4: one row per click; held, a pause of about a third of a second, then about 12 rows a second. 5: at the end the down arrow shows its disabled image and does nothing; at the top the up arrow does. 6: Equip Ships shows three rows with SHIP, PILOT and STATUS columns and its own arrows; Manufacture its own header. |

### MT-6-31 — Sprite buttons, release semantics and radio groups

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy` (the CSD). Press and hold the Bases button; move the cursor off it and back; release outside it. 2. Press Research and release on it. 3. On Bases, press each side button. 4. On Purchase, click the manufacture radio; then on Manufacture the purchase radio. 5. On Equip Ships, click each tab. |
| Expected | 1: while held inside, the button shows its pressed sprite; outside, the art's up look; releasing outside still opens Bases. 2: Research opens on release, not on press. 3: each shows its pressed image while held and opens its screen on release. 4: the radios switch screens; the current screen's radio shows pressed. 5: the clicked tab stays pressed and the others are released. No coloured box around any sprite. |

### MT-6-32 — History, the clock by screen, and message boxes

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy`; set the dial to 1 hour; watch the clock. 2. Open Bases; wait; then its close button (top-left). 7. Open the UFOpedia; press its exit. 3. CSD → Bases → Purchase → the manufacture radio → close; close again. 4. CSD → Research → close. 5. `--strategy --notice "Hello"`; click *OK (5-SECS)*; repeat with *OK*. 6. Play until a module finishes building. |
| Expected | 1: the clock runs. 2: on Bases the clock stands still; closing returns to the CSD and it runs again at 1 hour. 3: the first close returns from Manufacture to Bases (the radio did not add a step), the second to the CSD. 4: back on the CSD. 5: the original's red style-3 message box (frame kit, blinking ornament at the bottom right, caption in the black slot) with the fill and capsule buttons; *OK (5-SECS)* sets the dial to 5 s, *OK* leaves it (since app 0.22.15 a `--notice` is kind *other*: a plain OK). 6: the module report shows both buttons and the speed is unchanged until one is chosen; a story notice shows a plain OK. 7: the UFOpedia's exit (bottom right) goes back. |

### MT-6-33 — Interface sounds, hover help, the time dial and lamps

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data; sound on. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy`. Watch the four red map-corner lamps and the small lamp at the bottom right. 2. Rest the cursor on the Bases button, then on a dial hole, then on the minimap; move off. 3. Click each dial hole; press keys 1 – 6. 4. Press the Bases button; on Bases press a side button; on Purchase press a scroll arrow and an action button; open Equip Ships and press a tab. 5. `--strategy --notice "Hello"`, click OK. |
| Expected | 1: the corner lamps flicker through their frames about 1.5 times a second, all four together; the status lamp cycles. 2: after the cursor stops, a dark-blue box with the original's help text appears above the control (below it near the top of the screen); it closes when the cursor leaves. 3: each click turns the rotary switch (its sound), lights that hole's lamp and sets the speed; the globe turns faster or slower with the clock and stops on other screens; keys 1 – 6 pick speeds 5 s … 1 day. 4: each press makes the original's sound (beep, click, Beep8, Beep29b, Beep3025). 5: the box's opening sound, then MsgBoxBtn on OK. |

### MT-6-34 — Map hover labels, star icons and names, reports, databank, Equip Ships ring

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data for steps 1 – 4. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy`. Move the cursor over the map, rest it on a star, then on two stars close together, then outside the circle. 2. Look at the stars. 3. Open Reports; press next and previous through all six. 4. Open Equip Ships; click a craft in a socket. 5. `openinterceptor --campaign default --strategy`; move over the map; open Reports and Archive. |
| Expected | 1: no names until the cursor is within about 15 px of a star; then its name, upper-cased in the 6 px yellow font, centred 20 px above it, kept inside the circle near the rim; with two stars the labels alternate every second; outside the circle nothing. 2: the 9 × 9 class icons, not dots; real star names (Capella, …). 3: Income, Finance, Alien activity, X-COM activity, Outposts, Player status, each with its list; no value reads -0. 4: the craft name and pilot sit in the left sockets; the click selects that craft in the list. 5: hover labels in the default body font; Reports lists the six reports under their names; Archive lists the topics researched. |

### MT-6-35 — Report graphs, activity maps, zoom levels, sockets and arrows

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy --chapter 2 --screen reports`; step through all six with next. 2. On Finance click each of the five rows. 3. Start a new game: on the CSD turn the wheel over the map, then click a star, then turn the wheel back. 4. Open Equip Ships; click a socket. 5. Open Bases, Base Stats and the UFOpedia and use their arrows. |
| Expected | 1: green line graphs with a dark-green grid and month labels; the activity reports show a coloured system map and its legend; Outposts a table and a small map; Player status the pilots with their ranks. 2: the graph changes series, with LOW and HIGH lines. 3: the map shows a handful of stars around the base at 45 units a pixel, closer at 30; a star opens its animated picture; the wheel goes back. 4: the sockets show icons only; the unusable ones the dark sprite; the selected one an overlay. 5: each arrow scrolls its list one row and is greyed at the end. |

### MT-6-36 — The view knob, base pictures, Bases' panel buttons and the report axes

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy`. Click the view knob's three positions (lower left, middle, upper right) with and without a star selected. 2. Click the system with the base, then a black hole. 3. Open Bases; press previous, next and the check mark. 4. `--chapter 2 --screen reports`; look at the axes; step to Alien activity. |
| Expected | 1: each click turns the knob and plays the rotary sound; lower left = far view, middle = closer; upper right only with a star selected (its lamp shows unavailable otherwise) and shows the star's animated picture. 2: the base system shows the base picture; the black hole is only centred. 3: previous / next move the module selection; the check mark builds the selected module. 4: income 0 – 18,000 in 18 steps, 22 month columns with names under them and the years between brackets; the alien legend stays inside the panel. |

### MT-6-37 — A save loads at the difficulty it was played at

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data. No unit test covers it: the reload runs in the app's loop. |
| Steps | 1. Main menu → Options → Difficulty: **Genius**; New Game. Open an alien base raid's battle or note a `per_level` value that differs by level (e.g. the Doomsday piece work, 50,000 technician-hours at Genius against 100,000 at Beginner, seen as days between pieces with `--strategy-soak`; or an alien fighter's turn and speed in a flown battle). Save in slot 1. 2. Main menu → Options → Difficulty: **Beginner**. 3. Load slot 1. 4. Fly the next interception, or open Options. |
| Expected | 3: the campaign loads without an error. 4: the battle plays at Genius (alien pilots as at Genius, the X-COM shields and armour without Beginner's 150 % / 130 %), and Options shows **Genius**: the content was reloaded at the save's level before the save was read. Starting a New Game afterwards in this session uses Genius (the menu's remembered choice in `settings.yaml` stays Beginner for the next start). |

### MT-6-38 — The CSD's icons, joining an off-screen battle, base hull and craft condition

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data; `auto_resolve` on. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy --map-demo` (or let time run until a freighter carries a purchase and a contact is fought off-screen). 2. Hover the base, a freighter, a contact, a battle. 3. Click the contact under attack twice. 4. Open Bases and Equip Ships. 5. Repeat 1 – 4 with `--campaign default` (Ctrl+T layout). |
| Expected | 1: the base icon (902) with a progress bar while built; freighters (606) on their way; alien places in sensor range (903, 917 blinking); a blinking red square on a battle. 2: the labels name them in the original's colours. 3: the battle is flown from where it stands. 4: Bases shows "HULL x / 6,000"; a damaged craft's row gives its hull, shields and armour. 5: shapes instead of icons; the Contacts list offers "Join the battle"; the Bases list gives the hull. |

### MT-6-39 — Attacking the rival's places

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data; ready craft with pilots at the base. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy --map-demo` (the rival's base is selected). 2. Click the selected alien base again. 3. `--map-demo --screen testbed`: press **Attack** in the info panel. 4. `--campaign default --strategy --map-demo`. |
| Expected | 1: the status bar reads ALIEN BASE, a yellow ring marks it. 2 and 3: the base's ready craft fly to the place as an interception (a contact appears there); the battle follows on arrival. 4: no rival places, nothing offers Attack. |


### MT-6-40 — The dial globe's turn and the picture level's black scope

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy`; let the clock run at the slowest speed and watch the dial. 2. `--strategy --map-level 2` (or click a star twice on the map). |
| Expected | 1: the globe turns smoothly through a full rotation in about 3 s, centred in the dial's round opening (not low against its bottom edge); the corner lamps cycle in about 0.7 s. 2: the star's animated picture sits in the middle of a black scope — no grey panel art inside the circle — as at the other zoom levels. |

### MT-6-41 — Changing campaign and difficulty in the app bundle

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later, the **built bundle** (`python3 tools/build_bundle.py`), not `cargo run`; the player's Interceptor data. Run it with `open dist/OpenInterceptor-<version>.app`, and once more from another working directory (`cd /tmp && <repo>/dist/OpenInterceptor-<version>.app/Contents/MacOS/openinterceptor`). |
| Steps | 1. On the mission select (Battles and tools), press **D** several times, then **Tab**, then **Tab** again. 2. Main menu → Options: on the Difficulty row press **Right**, then **Left**, then **Left**; on the Campaign row press **Right**. 3. With the app running, rebuild the bundle (`python3 tools/build_bundle.py --skip-build --no-settings`) and press **D** again. |
| Expected | 1: each D shows the next level, each Tab the other campaign; no "Could not start". 2: Right goes to the next level, Left to the previous one (wrapping at the ends); after each change the Options page stays open with the same row selected; the Campaign row switches campaign. 3: the level changes (the bundle is swapped in whole). If a reload ever fails, the message names the folders searched and the screen stays where it was. |

### MT-6-42 — The craft in the middle of the ship status display

| Field | |
|---|---|
| Preconditions | App 0.22.50 or later; the player's Interceptor data for steps 1 – 2. |
| Steps | 1. `openinterceptor --campaign interceptor --scenario duel-drone --ship lightning --view cockpit` (then `firestar`, `avenger`). 2. Take hull damage. 3. `--campaign default --scenario debris-showcase --ship comet --view cockpit` (then `meteor`, `thunderbolt`). |
| Expected | 1: inside the innermost shield ring is the art's own small craft, tinted green — no drawn aeroplane over it. 2: the craft turns amber, then red, as the hull falls. 3: the ship status bezel shows the flown craft's own shape from above (the comet's rounded hull and fins), not an aeroplane. |

### MT-6-43 — Order forms, fitting and the databank in the original's screens

| Field | |
|---|---|
| Preconditions | App 0.22.52 or later; the player's Interceptor data. |
| Steps | 1. `openinterceptor --campaign interceptor --strategy --screen purchase`; set quantities with the − and + buttons, then place the order, then cancel another. 2. `--screen equip_ships`: click a socket, then an icon; use best, remove and clear. 3. `--screen bases`: pick a base from the drop-down; press the three view buttons; press new base and click a system twice. 4. `--screen ufopedia`: page through the categories, select entries, scroll a long article with the wheel and with the arrows. |
| Expected | 1: the total and size follow the quantities; funds change only when the order is placed. 2: the icon appears in the socket and leaves the store. 3: the turning base tints its defences, then its damaged modules; the CSD opens and the second click offers to build there. 4: only headings with a known entry appear; each entry shows its picture; the article stops at its last line and a new entry starts from its top. |

### MT-6-44 — Briefing and debriefing

| Field | |
|---|---|
| Preconditions | App 0.22.53 or later; once with `--campaign default`, once with `interceptor` and the player's data. |
| Steps | 1. `openinterceptor --strategy`; run the clock until a contact appears and intercept it. 2. On the briefing, scroll the text, then call it off. 3. Start the same battle again and launch. 4. Win or leave the battle. |
| Expected | 1: the briefing opens with both sides' craft and a text that names the place. 2: the prompt is back and nothing was lost. 3: the battle starts. 4: the debriefing shows the result, the losses and what the campaign noted; its button returns to the map. |

### MT-6-45 — The title screen and the mouse in the menus

| Field | |
|---|---|
| Preconditions | App 0.22.54 or later; both campaigns. |
| Steps | 1. Start the game; move the mouse over the items and click Options, change a row, go back. 2. Do the same with the keyboard. 3. Click Load game with and without saves. |
| Expected | 1 and 2: the item under the mouse, or chosen by the keys, is lit; the options appear in the page area. 3: without a save, Continue and Load game cannot be pressed. |

### MT-6-46 — The default campaign's rocketship screens

| Field | |
|---|---|
| Preconditions | App 0.22.55 or later; no original data (`--no-original`). |
| Steps | 1. `openinterceptor --campaign default --no-original --strategy`; open each screen with the buttons along the foot, and each tab. 2. Go to Bases, then Market, then press the red knob twice. 3. Hangar: click a socket, fit a Blaster, press Strip. 4. Market: order two Blasters. 5. Full screen, then a narrow window. |
| Expected | 1: the button of the open screen, and only that, is lit; no text leaves its glass. 2: Back returns to the bridge and the right button is lit. 3: the socket shows the ray gun, then is empty again. 4: total and size follow; funds fall when the order is placed. 5: the screen keeps its shape and stays sharp. |

### MT-6-47 — The options and the simulator as screens

| Field | |
|---|---|
| Preconditions | App 0.22.56 or later; both campaigns. |
| Steps | 1. Main menu → Options: change the music and the effects with the arrows beside their gauges, then with Left and Right on the list. 2. Press the music switch twice. 3. Turn the difficulty. 4. Open the controls from the page and come back. 5. Main menu → Simulator: step the mission, ship and place with the left and the right button; scroll a long briefing; launch; leave the battle. |
| Expected | 1: gauge, list and sound agree. 2: silence, then music as loud as before. 3: the page stays open at the new level. 4: the menu is back. 5: the right button undoes the left one; the briefing stays inside its display; the battle is the one set up. |

### MT-6-48 — Launching a mission and orders on the map

| Field | |
|---|---|
| Preconditions | App 0.22.57 or later; both campaigns. |
| Steps | 1. Run the clock until a contact appears; click it twice and choose Intercept. 2. Leave one craft out, take it again, then leave it out and launch. 3. Click the squadron on the map twice and choose Return to base. 4. Launch again; with two contacts on the map, choose Select new target and click the other. 5. Open the dialog once more and cancel it. |
| Expected | 1: the dialog lists the base's craft over the map, the ready ones chosen; the clock stands still. 2: only the chosen craft leave. 3: they turn round and are in the hangar later. 4: they turn to the other contact and the battle is with that one. 5: nobody leaves. |

### MT-6-49 — The loading screens

| Field | |
|---|---|
| Preconditions | App 0.22.60 or later; both campaigns. |
| Steps | 1. Fly a campaign battle a few times. 2. Start a simulator battle and click while the picture shows. |
| Expected | 1: `interceptor` shows one of its two pictures with moving eyes, `default` the film leader with the mission's name and running lamps; the flight follows. 2: the wait ends at once, and the click does not fire a weapon. |

### MT-6-50 — Names and saved fits

| Field | |
|---|---|
| Preconditions | App 0.22.61 or later; both campaigns. |
| Steps | 1. In the hangar rename a ship: type letters, digits and spaces, erase some, press Enter. 2. Give another ship the same name. 3. Fit a weapon, save the fit, put it on another ship, then on one whose items are not in store. 4. Delete it. 5. Rename a pilot and a base; open Dismantle base and answer No. 6. Save the game, load it, and look at the names and fits. |
| Expected | 1: only the name changes while typing: Space and digits do not change the clock's speed. 2: refused, and the prompt stays open. 3: the ship gets what there is, and a line says what is missing. 5: nothing is dismantled. 6: as they were. |

### MT-6-51 — The strategy screens without a mouse

| Field | |
|---|---|
| Preconditions | App 0.22.65 or later; both campaigns; a gamepad. |
| Steps | 1. With the keyboard only: buy two items through the order form, fit one to a ship, start research, save. 2. Run the clock, intercept a contact with the launch dialog, and answer the briefing. 3. Do the same with the gamepad only. 4. Hold a direction in a long list. 5. Move the map with the right stick, zoom with the triggers, turn a 3D view. 6. Press B on the first screen, then Back. 7. Click the minimap. |
| Expected | 1 – 3: every control can be reached and the frame is always visible; nothing is bought twice. 4: the list scrolls and the selection follows. 5: smooth, in the direction pushed. 6: B does nothing; Back saves and leaves. 7: the map shows that part. |

### MT-6-52 — The tablet console from the options

| Field | |
|---|---|
| Preconditions | App 0.22.66 or later; both campaigns; a tablet on the same network. |
| Steps | 1. Start the game without any option and open Options. 2. Open the address on the tablet and type the code. 3. Switch *Tablet console* off, then on. 4. Pair again with the new code and fly a battle; press Esc. 5. Switch it off, quit and start again. |
| Expected | 1: the address and code are listed. 2: the tablet pairs. 3: the tablet goes back to its code page; a new code is shown. 4: the buttons work; the address shows only with the menu open. 5: it is still off. |

### MT-6-53 — Portraits and the reports' month

| Field | |
|---|---|
| Preconditions | App 0.22.67 or later; a campaign some months old; in the default campaign, quarters for more than eight pilots. |
| Steps | 1. Default: open Market › Roster; click portraits, then a craft, then *Assign*. 2. Turn the pages with more than eight pilots. 3. Rename a pilot. 4. Hire from Recruits. 5. Save, load, look again. 6. Both campaigns: in the finance and activity reports step to earlier months and back. |
| Expected | 1: the large portrait and the text follow the choice, and the craft shows the new pilot. 2: free places show an empty frame. 3 – 5: every pilot keeps their face. 6: figures, map and the line in the graph are those of the month; after the running month it says *TO DATE*. |

### MT-6-54 — Combat against the original's rules

| | |
|---|---|
| Preconditions | App 0.22.68 or later, the X-COM campaign's data; the original game to compare with, if at hand. |
| Steps | 1. Fly *Duel: Wraith*, *Spectre*, *Phantasm* and *Shade* at Veteran. 2. Fire missiles from standstill and at speed, and watch them turn. 3. Hit the Phantasm repeatedly. 4. Ram an enemy slowly, then fast. 5. Switch ECM on with missiles inbound for half a minute. |
| Expected | 1: Wraiths carry one plasma cannon and no missiles; hit, Wraiths and Spectres often break off, the Shade never does while attacking. 2: missiles leave slowly, speed up in about a second and slide through turns. 3: it jumps aside but keeps firing. 4: no damage under 20 m/s, at most 60 when fast. 5: now and then, not steadily, missiles nearby lose their target. |

### MT-6-55 — Psi beams and knock-back

| | |
|---|---|
| Preconditions | App 0.22.69 or later; for steps 1 – 3 the X-COM data. |
| Steps | 1. Fly *Duel: Phantasm* above it, within 2 km. 2. Fight a Phantasm with wingmen near it. 3. In a campaign, mount a salvaged Psi Blaster and fire it at Wraiths flying in a group. 4. Hit a fighter with a Heavy Laser and with missiles, then a freighter. |
| Expected | 1: now and then *PSI ATTACK*, and your controls stay yours. 2: a wingman may turn on you, panic or run for 30 – 120 s, then fly as before. 3: *PSI: PILOT CONTROLLED*, *PANICKED* or *FLEEING*, or *RESISTED*; nobody loses shield points to it. 4: the fighter is nudged, by a few m/s at most; the freighter hardly moves. |

### MT-6-56 — Missile launch by physics mode

| | |
|---|---|
| Preconditions | App 0.22.69 or later; one of a campaign's first three difficulty levels. |
| Steps | 1. Physics: Realistic. Fly fast, turn 90° so that the craft drifts sideways, and fire a missile with no lock. 2. The same with Physics: Simple. 3. Repeat 1 with a Permeator. |
| Expected | 1: the missile keeps sliding with the craft at first, then straightens along the line it was fired. 2: it leaves straight ahead. 3: as 1, straightening in well under a second. |

### MT-6-57 — Fights stay within reach (default campaign)

| | |
|---|---|
| Preconditions | App 0.22.70 or later; default campaign, first difficulty level. |
| Steps | 1. Fly *Duel: Raider saucer* and *Duel: Scout saucer* a few times. 2. Fly *Convoy ambush*; draw the raiders away from the clippers. 3. Press **V** when shot at. |
| Expected | 1: the enemy stays near enough to follow, and pilots differ between tries: some pass, some turn away before you, some sit behind you. 2: raiders arrive in formation, turn on you when you come near, and go back to the clippers when the chase leads some 3 km away. 3: the target is the ship that is after you, or *NO TARGET*. |

### MT-6-58 — The secret war (default campaign)

| | |
|---|---|
| Preconditions | App 0.22.70 or later; default campaign. |
| Steps | 1. From the launcher fly *The agent who came in from the dark*, *The Regent's courier*, *Cargo inspection* and *Supply line*. 2. In a campaign, win one of the first three. 3. Intercept what the report gives away. |
| Expected | 1: each can be won and lost as its briefing says; a freighter counts as inspected after three seconds as the target within 350 m. 2: the debriefing or a notice says what was learnt: notes on a topic, the Dark Moon, a hidden outpost, or a supply run with its destination and hours. 3: the contact is on the map outside radar range and can be flown to. |

### MT-6-59 — X-COM enemies share their targets

| | |
|---|---|
| Preconditions | App 0.22.70 or later; the X-COM data. |
| Steps | Fly *Duel: Wraith* and a mission with three or more aliens and wingmen on the first and the last difficulty level. |
| Expected | First level: one alien at a time goes for you while the others take your wingmen. Last level: up to three. With no one else to attack they still come for you. |

### MT-6-60 — X-COM raids go for their target

| | |
|---|---|
| Preconditions | App 0.22.72 or later; the X-COM data. |
| Steps | Fly the base defence, a corporate outpost defence and an alien freighter ambush on the first and the last difficulty level. In the ambush, stay away from the freighters for a minute first. |
| Expected | Base: some raiders attack the base while others come for you; many more on the last level, where the base can fall. Outpost, first level: one raider attacks the outpost and the others come for you; last level: several attack it. Ambush: the escorts come for you wherever you are. |

### MT-6-61 — Aliens react as the original's do

| | |
|---|---|
| Preconditions | App 0.22.72 or later; the X-COM data; a craft that carries a Nova Bomb. |
| Steps | 1. Fire a Nova Bomb with several aliens near, on the first and the last level. 2. Fire homing missiles at a Wraith from 2 km. 3. On the last level, shoot out an alien's engines while another is near, and repeat with several aliens. |
| Expected | 1. The nearest alien (up to three on the last level, with one more flying along) turns to the bomb and shoots at it; if it is destroyed, its warnings stop and the battle does not end by it. 2. The Wraith breaks off as the missile closes. 3. About half the time another alien comes and destroys the drifting one. |

### MT-6-62 — After the audit: tablet, gamepad and prompts

| | |
|---|---|
| Preconditions | App 0.22.73 or later; a tablet or phone on the same network; a gamepad; the default campaign. |
| Steps | 1. Pair the tablet with a wrong code three times, wait, then with the right one; fly a battle with it. 2. With the gamepad only: open and leave the pause menu, the simulator, the model viewer and the asset browser; restart a simulator battle that you flew with the mouse. 3. On a campaign screen with a base drop-down, open it and press Esc. 4. Save while a convoy is under attack and load that save. |
| Expected | 1. The tablet names the seconds to wait, then pairs and works as before. 2. Each screen opens and closes with the pad; after the restart the cursor is free. 3. The drop-down closes and the screen still takes input. 4. The question about the convoy is asked again. |

### MT-6-63 — Each campaign names its own enemy

| | |
|---|---|
| Preconditions | App 0.22.74 or later; both campaigns (X-COM needs the original's data). |
| Steps | In each campaign: 1. Open the two activity reports. 2. With a rival base or outpost known, point at it on the map, then select it. 3. Let a base with craft be raided until one is lost while another craft is selected in the hangar. |
| Expected | 1. The default campaign speaks of the Dominion and the Guard, X-COM of aliens and X-COM; neither uses the other's words. 2. The same on the map. 3. The hangar still shows the craft that was selected. |

### MT-6-64 — Briefings with many ships

| | |
|---|---|
| Preconditions | App 0.22.74 or later; the default campaign. |
| Steps | Open the briefing of a convoy ambush in a campaign (or `--strategy --screen briefing:convoy_ambush`, and likewise `rescue_agent` and `eclipse_assault`). Fly one and read the debriefing. |
| Expected | Each ship's name stands under its own picture, on two or three lines when it is long, and touches no other. The mission's name is over the pictures and fits. In the debriefing the result is over the text and does not touch it. |

### MT-6-65 — The load page, the credits and the endings

| | |
|---|---|
| Preconditions | App 0.22.75 or later; both campaigns (X-COM with the CD's data, and once with an installed copy without films); a save in a numbered slot. |
| Steps | 1. Open **Load game** from the menu, with the mouse, the keys and a gamepad; go back; load the slot. 2. Open **Credits** and let them run to the end; open them again and leave with a click. 3. Start with `--strategy --screen ending:last_base`, and choose each button with the mouse, the keys and a gamepad. 4. Finish a campaign each way (Ctrl+D in the testbed layout helps). |
| Expected | Each page has the look of its campaign and no text crosses a frame. The credits roll inside the screen and fade at its edges; X-COM plays its film, or without it shows the picture over the roll. An X-COM ending plays its film first (one for the victory, another for a defeat). *Main menu* and *Credits* lead there, and *Continue* shows the ending again. |

### MT-6-66 — Supply traffic, the layout option and the screens' keys

| | |
|---|---|
| Preconditions | App 0.22.76 or later; both campaigns; a gamepad. |
| Steps | 1. With an outpost's freighter on its way, press V (and on the default bridge the *Supply lines* button); zoom and pan. Let a convoy be attacked and look again. 2. In X-COM turn the view knob, pan, and watch the minimap. 3. In *Options* change *Strategy layout*, load the campaign, then change it back and load again. 4. In *Controls › Campaign screens* give *Move up/down/left/right* W, S, A and D and *Press* another pad button; use the screens; rename a base with those letters in its name; fly a battle. |
| Expected | 1. A gold line leads from each ship to its base with the time left, red for the one attacked; no line crosses the map's edge; the line at the foot counts them. 2. The outline on the minimap follows the map. 3. The campaign continues in the other layout with nothing lost, and the other campaign keeps its own choice. 4. The new keys move the frame; the letters go into the name; the battle's keys are unchanged. |

### MT-6-67 — Capital ships: buying, fitting and sailing

| | |
|---|---|
| Preconditions | App 0.22.77 or later; the default campaign with money to spare (testbed cheats help). |
| Steps | 1. *Fleet › Ships*: buy a carrier and a frigate; look at what is on offer afterwards. 2. *Refit*: build two ray batteries and a radar; hand them over once the carrier lies in the base's system, and try it when it does not. 3. *Wings* and *Cargo*: station a craft aboard and move missiles over. 4. Send the carrier to another star; put the frigate on escort duty. 5. Save and load. |
| Expected | Prices are two thirds and 30 % of a base's; the next ship is offered only after its waiting time. Parts and cargo change hands only in the same system. The ship moves along the lanes, holds its system on arrival, and everything is as it was after loading. |

### MT-6-68 — Capital ships in battle

| | |
|---|---|
| Preconditions | App 0.22.77 or later; missions *Defend the ship* and *Defend the Guard station* from the battles page, and a carrier in a campaign. |
| Steps | 1. Fly *Defend the ship* on the easiest and the third level. 2. Let a raid reach your own carrier and fly its defence. 3. Fly *Defend the Guard station* on two levels. |
| Expected | Raiders shoot guns, radar and stores off before they turn to the hull. The carrier keeps its distance and fires; its shots never hit itself. In the campaign it carries exactly the modules you fitted, and those lost in the battle are wrecks afterwards. The station can be saved, and is in danger if nobody defends it on the higher levels. |

### MT-6-69 — Colony ships, prisoners and rescues

| | |
|---|---|
| Preconditions | App 0.22.77 or later; the default campaign; `--map-demo` shows a colony, a colony ship and a prison at once. |
| Steps | 1. Fly *colony_ship_boarders* and *colony_ship_defence*, once well and once letting the enemy do its work. 2. In a campaign let habitats be taken; wait for the report. 3. Intercept the prison without a transport, then buy one and intercept again. 4. Fly each of the three rescues; in one, let the transport be shot down. 5. Let a prison's time run out. |
| Expected | 1. Pirates dock, stay and flee with the loot; grapplers tow habitats off and the raiders then attack the ship. 2. The report puts the place on the map. 3. Without a transport the order is refused. 4. The transport comes after 90 seconds or with the first gun or guard shot down, docks or lands when the guns are silent, and leaves; its loss costs the craft and the prisoners. 5. The loss is announced and the monthly stipend is lower. |

### MT-6-70 — A squadron in a campaign battle

| | |
|---|---|
| Preconditions | App 0.22.78 or later; either campaign, at least three craft with different weapons, one of them damaged. |
| Steps | 1. Intercept a contact with all of them. 2. Let one wingman be shot down. 3. Look at the hangar and the roster afterwards. |
| Expected | Every craft you sent is there, under its pilot's name and with its own weapons and damage. Afterwards each has the damage and the missiles it came home with; the lost one is gone, and its pilot ejected, was hurt or died. |

### MT-6-71 — X-COM's final mission

| | |
|---|---|
| Preconditions | App 0.22.78 or later; X-COM. `--strategy --map-demo` has the MacArthur and the mission waiting; or the mission *Destroy the alien doomsday weapon* from the battles page. |
| Steps | 1. Click the current base's star twice, *Fly: …*, first without a Super Avenger that carries a Nova Bomb, then with one. 2. Win the first part on Beginner, then on Veteran; jump. 3. Set the Nova Bomb off inside; try to jump home far from the MacArthur, then near her. 4. Again, but let her be destroyed inside. 5. Again, and lose the last Nova Bomb. |
| Expected | 1. Without one the game says what is missing. 2. The first part can be won by a person; note how hard each level is. After the jump all are whole, and on these levels rearmed but for the Nova Bomb. 3. Far away she tells you to come closer; near her you get home: the first victory film. 4. The other victory film. 5. The defeat film. |

### MT-6-72 — The default campaign's finale

| | |
|---|---|
| Preconditions | App 0.22.78 or later; the default campaign, `--strategy --map-demo`, or the mission *Duel at the Eclipse Engine*. |
| Steps | 1. Answer *Later* when it is offered; fly it from the star's menu. 2. Leave before the pickets are gone; fly it again. 3. Clear the pickets, jump, destroy the Engine. |
| Expected | 1. The mission waits. 2. It still does. 3. The line about the gate comes with the last picket; the jump ends in the nebula with everyone repaired and rearmed; destroying the Engine wins the campaign. |

### MT-6-73 — The Bases screen's controls

| | |
|---|---|
| Preconditions | App 0.22.79 or later; X-COM, `--strategy --screen bases`. |
| Steps | 1. Press the dial's five keys, + and −. 2. Hold each arrow of the rotate pad; drag the view. 3. Choose *Defenses* and *Damage*, with the slots and with the switch beside them. 4. Press *Add module*, close the panel, press the exit key. |
| Expected | 1. Five views; the zoom changes. 2. The station turns the way the arrow points and stays. 3. Boxes mark the turrets (beams red, missiles blue), then sound modules in green and damaged ones in red; one behind the station has a ring instead (since 0.22.89; dots on a darkened station before). 4. The panel comes and goes; exit returns to the map. |

### MT-6-74 — Sending probes

| | |
|---|---|
| Preconditions | App 0.22.79 or later; once in X-COM and once in the default campaign. |
| Steps | 1. Press the probe button, choose a probe, click a point on the map, answer *Yes*. 2. Send another from a star's menu. 3. Let time run until they arrive, then until their life ends. 4. Save and load in between. 5. Press the mission button, choose craft and click a contact. |
| Expected | 1–2. The probe leaves the store and flies off with a line to its goal. 3. Contacts in its ring show on the map; a message tells of its end. A probe sent near a black hole drifts into it. 4. Probes are kept. 5. The craft fly to the contact. |

### MT-6-75 — From a detected contact into the battle

| | |
|---|---|
| Preconditions | App 0.22.79 or later; X-COM, a new campaign, no testbed options. |
| Steps | 1. Let time run until an alien probe is detected. 2. Launch fighters, wait for the briefing, press the red button. |
| Expected | The battle starts. If the game exits, keep `crash.log` from the user data folder and any message in the terminal. |

### MT-6-76 — Patrols, fuel and orders in flight

| | |
|---|---|
| Preconditions | App 0.22.80 or later; once in X-COM and once in the default campaign. |
| Steps | 1. Press the mission button, choose craft, click an empty part of the map, answer *Yes*. 2. Click the squadron twice; choose *Patrol here*, then *Select new target* and a star. 3. Let time run until the fuel is gone. 4. In X-COM, dismantle the Communications module with a patrol out and click it. 5. Save and load with a patrol out. |
| Expected | 1. The craft fly there and stay. 2. The box shows the fuel left; the orders are followed. 3. A message says they are out of fuel; they come home, slower, and can fly again. 4. No orders are offered, and the box says why. 5. The patrol and its fuel are kept. A contact that comes near a patrol is reported. |

### MT-6-77 — Production priorities

| | |
|---|---|
| Preconditions | App 0.22.80 or later; in both campaigns, with workers (a workshop, or outposts). |
| Steps | 1. Order three things to be made and open the production list. 2. Press *Priority* on one several times. 3. Let time run. |
| Expected | 1. Each job shows its level and share. 2. The level goes round, and the shares change. 3. Several jobs get on at once, as their shares say. |

### MT-6-78 — Map and its boxes

| | |
|---|---|
| Scenario | `--strategy` (both campaigns); `--map-box alert`, `orders`, `arrival`, `object`, `new_base` |
| Preconditions | App 0.22.81 or later. Original data for `interceptor`. |
| Steps | 1. Open each box. 2. Use every button. 3. Drag the minimap; press the view ball on each side. 4. Choose a new base's site inside and outside the disc. |
| Expected | The box stands beside the map and does what its button says; the view moves; the sky slides less than the stars; no base outside the disc. |

### MT-6-79 — System view

| | |
|---|---|
| Scenario | `--strategy --map-level 2`; default: turn the wheel in over a star |
| Preconditions | App 0.22.81 or later. A base and an outpost. |
| Steps | 1. Open several systems. 2. Run the clock. 3. Turn the wheel out. 4. Reopen a system. |
| Expected | Planets and belts circle, outer ones slower; platforms and names show; the base has range rings; the same system has the same bodies. |

### MT-6-80 — Purchase, sell, pilots, equip

| | |
|---|---|
| Scenario | Market, sell, recruits, roster and hangar screens, both campaigns |
| Preconditions | App 0.22.81 or later. Money and items in store. |
| Steps | 1. Buy and sell with arrows and ticks. 2. Hire a pilot. 3. Fit and empty hard points. |
| Expected | Rows stand under headings; facts and stat bars follow the chosen row; the hard point's line is right; sale money matches the price shown. |

### MT-6-81 — Bases screen

| | |
|---|---|
| Scenario | Bases screen, both campaigns |
| Preconditions | App 0.22.81 or later. A base. |
| Steps | 1. Choose modules to build. 2. Switch views. 3. Rest the pointer on controls. |
| Expected | Price and days show for the chosen module; the chosen view's caption is lit; tooltips appear. |

### MT-6-82 — Research

| | |
|---|---|
| Scenario | Research screen, both campaigns |
| Preconditions | App 0.22.81 or later. Two bases, each with a laboratory. |
| Steps | 1. Watch the screen open. 2. PREV, NEXT, RESEARCH. 3. Click the other base's row and assign it. 4. Stop one. 5. Scroll the laboratories. 6. Wreck a laboratory. |
| Expected | Rows open in turn and the iris plays once; each base keeps its own topic; lamps blink at bases; stop works; the picture turns red with a wrecked laboratory. |

### MT-6-83 — Reports

| | |
|---|---|
| Scenario | `--screen report:weekly`, `news`, `monthly`, `modules`, `research`; then play a month |
| Preconditions | App 0.22.81 or later. A campaign. |
| Steps | 1. Read and scroll each box. 2. Press each button. |
| Expected | Words fit; boxes follow one another; one button keeps the speed, the other slows it. |

### MT-6-84 — Briefing, plunger and debriefing

| | |
|---|---|
| Scenario | A battle from the map, both campaigns |
| Preconditions | App 0.22.81 or later. A squadron. |
| Steps | 1. Watch the briefing write itself. 2. Click ships. 3. Press and release the launch plunger. 4. Win, then lose. 5. Scroll the table. |
| Expected | No captions overlap; the pilot's box follows the chosen ship; the plunger's cover and press frames show; counts, points, score and rating match the battle and the campaign score. |

### MT-6-85 — Cockpit header and beams

| | |
|---|---|
| Scenario | A battle with a cockpit, both campaigns |
| Preconditions | App 0.22.81 or later. Missiles fired at you; ECM; two or more guns. |
| Steps | 1. Watch the top bar while locked on, with ECM, and while linking guns. 2. Fire every beam. 3. Lock a missile. |
| Expected | Warning blinks in both slots; ECM waves, gun link and charge bar are right; bolts and sparks look as their weapon; the ring fills and turns red. |

### MT-6-86 — Mouse pointer

| | |
|---|---|
| Scenario | Any campaign screen |
| Preconditions | App 0.22.81 or later. A skin with `pointer`. |
| Steps | 1. Move over buttons. 2. Resize the window. |
| Expected | The skin's pointer replaces the system's, grows with the window, and clicks land at its hot point. |

### MT-6-87 — An old save with shifted items

| | |
|---|---|
| Scenario | Load a save made before app 0.22.78 in `interceptor` |
| Preconditions | App 0.22.81 or later. Such a save, with numbered pilots. |
| Steps | 1. Load it. 2. Check bases, stores, research and pilots. 3. Save and load again. |
| Expected | The first base is a station, not a ship; items and topics are right; pilots have names. |

### MT-6-88 — The original's keys and beam choice

| | |
|---|---|
| Scenario | `openinterceptor --campaign interceptor --scenario gunnery-range --ship avenger` |
| Preconditions | App 0.22.82 or later; the player's data. A `bindings.yaml` from an earlier version, if there is one. |
| Steps | 1. Open *Controls* and compare the keys with the controls page. 2. Hold Enter with the guns unlinked. 3. Press X and fire; press X again and fire. 4. Press W and fire. 5. Press D, M, E, B and C. 6. Turn with Left, then hold Shift. |
| Expected | 1: old defaults have moved, changed keys have not. 2: the two heavy lasers take turns. 3: linked fires both; full fires all four guns. 4: the header names the laser cannon and only those fire. 5: speed match, next missile, and the systems the ship carries. 6: the ship rolls instead of turning. |

### MT-6-89 — Cover me, radio silence and station modules

| | |
|---|---|
| Scenario | A base assault and any battle with wingmen, in either campaign |
| Preconditions | App 0.22.82 or later. |
| Steps | 1. Let an enemy chase you and press Shift+C. 2. Press Shift+U and give an order; press it again. 3. Near a station press I, then T several times; press I again. |
| Expected | 1: wingmen attack the ship that is after you, and form up when there is none. 2: no voices until it is switched off; messages still show. 3: only the station itself is offered, then its modules too. |

### MT-6-90 — Ten save slots and the game menu

| | |
|---|---|
| Scenario | A campaign in progress, in either campaign |
| Preconditions | App 0.22.83 or later. |
| Steps | 1. On the first screen press Esc. 2. *Save game*, an empty slot. 3. Save into the same slot again; Cancel, then again and save over it. 4. Play on a day, Esc, *Load game*, that slot. 5. Intercept a contact, start the battle and close the game's window. Start the game and choose *Continue*. 6. Do 1 – 4 again with a gamepad only. |
| Expected | 1: a box with four buttons; Esc closes it. 2: a line says the slot. 3: it asks first. 4: it asks first, then the campaign is as it was saved. 5: the squadron is at its target, and the orders box comes up when time runs. 6: every row and button can be reached, in X-COM's boxes too. |

### MT-6-91 — A base's ships and store

| | |
|---|---|
| Scenario | A campaign with a damaged ship and something in store, in either campaign |
| Preconditions | App 0.22.83 or later. |
| Steps | 1. X-COM: a base's information screen; press the three buttons under the view, then the three pictures of the dial. 2. Default: *Bases*, *Status*, then *General*, *Rockets*, *Stores*. 3. Compare the numbers with the hangar and the market. |
| Expected | 1: general, ships, modules; general, inventory, monthly costs. 2: the base's facts, its rockets, its store. 3: they agree; a damaged ship shows its hull. |

### MT-6-92 — Orders to one wingman, and taunts

| | |
|---|---|
| Scenario | A mission with two or more wingmen, in either campaign, with sound |
| Preconditions | App 0.22.84 or later. |
| Steps | 1. `]`, 1, 1; then `]`, 2, 7. 2. `]`, 0, 5. 3. Damage a wingman's shields and hull and ask for reports. 4. `[` and a number; Shift+1 a few times, 20 s apart. 5. Shift+U, then an order and a taunt; Shift+U again. 6. Fly a craft whose wingman has a tractor beam and order it to tractor a disabled target. 7. Do 1 and 4 with a gamepad. |
| Expected | 1: only the first attacks; the second reports. 2: all jump out. 3: the words fit the damage (X-COM). 4: the taunt is heard and shown, and about every second time an enemy answers within 8 s; in X-COM under a moving alien face. 5: silence; the taunt is refused; then a wingman answers. 6: it closes in and holds the target. 7: the d-pad and A choose, left and right change the list. |

### MT-6-93 — A jammed laboratory and hired escorts

| | |
|---|---|
| Scenario | The default campaign, from day 18, with a base doing research and a mine sending convoys |
| Preconditions | App 0.22.85 or later. |
| Steps | 1. Play on until a *Dominion static buoy* is found; look at the laboratory. 2. Shoot the buoy down; look again. 3. *Supply*: press *Hire escorts*; let a convoy leave. 4. When a convoy is ambushed, let it fight. 5. Save, load, and look at *Supply*. |
| Expected | 1: the atom is red and the research takes twice as long. 2: both are normal again. 3: 15,000 is paid for each convoy. 4: fewer vessels are lost than without escorts (over several ambushes). 5: the switch is as it was. |

### MT-6-94 — Choosing where a base module goes

| | |
|---|---|
| Scenario | Both campaigns, the Bases screen |
| Preconditions | App 0.22.86 or later. |
| Steps | 1. X-COM: *Add module*; press the right and left arrows. 2. Choose a module, drag the base round, and click a yellow point. 3. Click a red point. 4. Press the tick. 5. Click the new module on the view; answer *No*, then again with *Yes*. 6. Save and load. 7. Repeat 2 and 5 in the default campaign (*Build*, then *Modules*). |
| Expected | 1: the arrows turn pages of eight modules. 2: the module is paid for and stands on that point; dragging builds nothing. 3: refused, nothing is paid. 4: the panel closes and nothing is built. 5: it is dismantled only after *Yes*, and the others stay where they were. 6: every module is where it was. |

### MT-6-95 — A jammer probe in the X-COM campaign

| | |
|---|---|
| Scenario | X-COM, a base with two downlinks doing research |
| Preconditions | App 0.22.87 or later. |
| Steps | 1. Play on until the animation on the Research screen turns red. 2. Find the alien probe near the base and shoot it down. |
| Expected | 1: that base's research slows by one downlink; the other goes on. 2: the animation is amber again and the research as fast as before. |

### MT-6-96 — Which points take a base module

| | |
|---|---|
| Scenario | Both campaigns, the Bases screen |
| Preconditions | App 0.22.88 or later. |
| Steps | 1. X-COM: *Add module*, choose the hangar, and turn the base all the way round, then to its underside. 2. The same with a downlink, the personnel module and a laser turret. 3. Build hangars until none is free, and try once more. 4. Close the panel and look at the underside from near by. 5. Load a save from 0.22.87 or earlier that has modules. 6. Default campaign: choose a module and turn the base. |
| Expected | 1: yellow points only under the hub; a point shows while it is on the near side and goes as the hub or ring covers it, never the other way round. 2: downlinks on the three points of the lower hub, personnel on the ring, turrets on their own points; no point is yellow for two of these kinds. 3: refused, nothing is paid. 4: the modules there hang outwards. 5: every module is there, on a point of its kind. 6: every free point is yellow while it is on the near side. |

### MT-6-97 — The defences view, and the lists on Equip Ships

| | |
|---|---|
| Scenario | Both campaigns, the Bases screen; X-COM, Equip Ships |
| Preconditions | App 0.22.89 or later. A base with a beam turret and a missile turret, and one still being built. |
| Steps | 1. Switch between *Normal*, *Defenses* and *Damage*, turning the base. 2. Open *Equip Ships*, then its configurations and its pilots. |
| Expected | 1: normal is plain; defenses boxes the finished beam turrets in red and missile turrets in blue, nothing else; damage boxes every module, the unfinished one in yellow. The station's own light never changes, and a box turns into a ring as it goes behind the station. 2: each list's headings stand in the green strip, and the first row begins under it. |

### MT-6-98 — Deliveries are announced

| | |
|---|---|
| Scenario | Both campaigns |
| Preconditions | App 0.22.89 or later. |
| Steps | 1. Order two kinds of item, hire a pilot and buy a ship. Let the clock run. 2. Order more than the store has room for. |
| Expected | 1: when a freighter has unloaded, a box names its outpost and the base and lists what it brought, each with its result; a ship comes in a box of its own (it fills a freighter). The first button keeps the clock's speed, the second slows it. 2: the box lists what was stored, and a notice says what waits for room. |

### MT-6-99 — Special topics wait for their find

| | |
|---|---|
| Scenario | X-COM, a new campaign; then an attack on an alien base at Experienced or above |
| Preconditions | App 0.22.89 or later. |
| Steps | 1. Page through the research screen's topics. 2. Destroy an explosive mine at an alien base, finish the battle and look again. |
| Expected | 1: Advanced Lasers, Solar Fusion, Synthetic Elerium and Tractor Beam, nothing else. 2: Alien Explosive Mine is offered too. Poltergeist and Drone never are. |

### MT-6-100 — Lists scroll without moving the selection

| | |
|---|---|
| Scenario | X-COM, a base with six ships, Equip Ships |
| Preconditions | App 0.22.89 or later. |
| Steps | 1. Scroll the ship list with its arrows, held and clicked, and with the wheel. 2. Click a ship. 3. Press Down. |
| Expected | 1: the list moves a row at a time to its end and stays there; the chosen ship does not change. 2: that ship is chosen. 3: the next one is, and it is in view. |

### MT-6-101 — A new ship brings only what is researched

| | |
|---|---|
| Scenario | X-COM, a new campaign; then the default campaign |
| Preconditions | App 0.22.89 or later. |
| Steps | 1. Open the purchase screen. 2. Buy a Lightning, let it arrive and look at it in Equip Ships. 3. Research Tri-Titanium Construction and buy a Firestar. 4. Research Gatling Lasers and buy another. 5. Load an older save that has a Firestar whose equipment was never changed. |
| Expected | 1: neither Firestar nor Avenger is on sale. 2: laser cannons, XWinder missiles, and the first shield, armour and engine. 3: the same on the Firestar. 4: two gatling lasers and two laser cannons; the first Firestar keeps what it has. 5: it carries basic equipment, nothing unresearched. |

### MT-6-102 — The rival's outpost on the map

| | |
|---|---|
| Scenario | X-COM, a probe that has found an alien outpost |
| Preconditions | App 0.22.89 or later. |
| Steps | 1. Click the star once, then zoom in to the closest view. 2. Zoom out and double-click the star. 3. Double-click your own base, then an empty star. 4. Click the outpost twice, slowly. |
| Expected | 1 and 2: the system of the outpost opens, with the outpost beside its planet. 3: the base screen; the star's system. 4: the box about the outpost, with the attack. |

### MT-6-103 — Launched ships can be found, and a mission waits visibly

| | |
|---|---|
| Scenario | X-COM and the default campaign |
| Preconditions | App 0.22.89 or later, two ready ships. |
| Steps | 1. Launch a mission without a target and choose two ships. 2. Wait ten seconds. 3. Click a star, answer No, then click it again and answer Yes. 4. Let time run; look at the minimap. 5. Hover over the squadron. 6. Choose ships again, then open another screen instead of clicking the map. |
| Expected | 1 and 2: a line asks for a target for the ships it names; it stays. 3: the question names the ships; No keeps waiting. 4: a ringed icon leaves the base, with a faint line back to it and a brighter one to its goal, on the minimap too. 5: its name. 6: the order is cancelled, and a line says so. |

### MT-6-104 — A long research text can be read

| | |
|---|---|
| Scenario | X-COM, Research, Gatling Lasers; the default laboratory |
| Preconditions | App 0.22.89 or later. |
| Steps | 1. Use the arrows beside the description, clicked and held, and the wheel over it. 2. With one base, click the arrows beside the downlinks. 3. Let a download finish; while the box about it is up, scroll the UFOpaedia entry behind it with its arrows and the wheel, and click elsewhere on that screen. |
| Expected | 1: the text scrolls to its end; an arrow is there only while there is more that way. 2: a line says that there is no other base. 3: the entry scrolls; nothing else on the screen reacts until the box is answered. |

### MT-6-105 — What is bought and what is made

| | |
|---|---|
| Scenario | X-COM, Equipment & Personnel, at the start and after Advanced and Heavy Lasers |
| Preconditions | App 0.22.90 or later. |
| Steps | 1. Scroll Purchase to its end, at both times. 2. Look at Manufacture, at both times, and order a Heavy Laser. |
| Expected | 1: the same goods both times: Lightning, Laser Cannon, XWinder and launcher, Shield, Armor, Engine and Targeting type 1, Sensor Probe. 2: empty at first; then the researched weapons with their price. Never mines, the jump drive or the jammer probe. |

### MT-6-106 — Saving to a slot

| | |
|---|---|
| Scenario | Both campaigns |
| Preconditions | App 0.22.90 or later. |
| Steps | 1. Click the game button on the map, *Save game*, an empty slot. 2. On another strategy screen press F10 and save over that slot. 3. F10, *Load game*, the slot. |
| Expected | 1: a line says which slot was written. 2: it asks before it writes over it. 3: it asks, then the game is as it was saved. |

### MT-6-107 — Zooming in on a probe

| | |
|---|---|
| Scenario | X-COM, the star map, a probe on station at a star without a base |
| Preconditions | App 0.22.91 or later. |
| Steps | 1. Click your base, then the probe, and pick the closest zoom level with the knob; again with the wheel. 2. Double-click the probe. 3. Choose a probe still on its way between the stars and look at the knob. |
| Expected | 1 and 2: the system the probe is at, not the base. 3: the closest level is not to be had (its lamp says so). |

### MT-6-108 — Scroll arrows without their black square

| | |
|---|---|
| Scenario | X-COM: Launch Mission, the UFOpaedia, a weekly report with more rows than fit |
| Preconditions | App 0.22.91 or later. |
| Steps | Look at the up and down arrows on each, at rest, pressed, and at the ends of a list. |
| Expected | Only the arrow is drawn, with what lies behind it showing round it; the lines inside the arrow are whole. |

### MT-6-109 — The trackpad on the map

| | |
|---|---|
| Scenario | The star map of the default campaign, then X-COM's; a Mac with a trackpad, and a mouse with a wheel |
| Preconditions | App 0.22.92 or later. |
| Steps | 1. Pointer over the map: move two fingers, then pinch both ways. 2. The same with the pointer beside the map. 3. Pinch in over a star, then out. 4. Turn the mouse's wheel over the map. 5. Move two fingers over a long list. |
| Expected | 1: the map follows the fingers; the pinch zooms smoothly about the pointer (X-COM: a level at a time). 2: the map stays. 3: the system opens and closes. 4: it zooms, a step a notch. 5: the list scrolls at a readable pace. |

### MT-6-110 — Long captions, and no pointer in battle

| | |
|---|---|
| Scenario | Default campaign |
| Preconditions | App 0.22.92 or later. |
| Steps | 1. Click a star twice and look at *Build Manufacturing center*. 2. Hold the pointer on it. 3. Start a battle; F12 in the cockpit view; Esc; pause menu, controls. |
| Expected | 1: the caption is cut at the button's edges. 2: it runs to its end, waits and starts again. 3: no pointer in the battle; one in the layout editor and the controls menu. |

### MT-6-111 — Choosing who defends

| | |
|---|---|
| Scenario | Default campaign, three ready craft; an attacked survey ship (or convoy, colony ship, construction site) |
| Preconditions | App 0.22.93 or later. |
| Steps | 1. *Fly the escort*. 2. *Stand down*. 3. *Fly the escort* again; leave one craft out; *Launch*. 4. Fly it. 5. Read the debriefing and the hangar. |
| Expected | 1: the launch dialog names what is defended, all three chosen. 2: the question is back. 3: the briefing lists the two chosen. 4: the second flies as wingman. 5: damage and losses are on the craft that flew. |

### MT-6-112 — Wingmen fight, and the enemy hits

| | |
|---|---|
| Scenario | Default campaign, base assault (`outpost_raid`) at cadet, Simple physics, two wingmen |
| Preconditions | App 0.22.94 or later. |
| Steps | 1. Fly at the outpost and give no order. 2. Shift+I. 3. Shift+F. 4. Fly straight at the outpost inside 1 km for half a minute. 5. Shoot at a hot-rod in another battle. |
| Expected | 1: the wingmen leave formation and shoot once an enemy is within 3 km. 2: they come back. 3: they attack again. 4: some shots hit your shields, without killing you at once. 5: shots that only just miss count as hits. |

### MT-6-113 — The craft and the lock ring

| | |
|---|---|
| Scenario | Default campaign; model viewer (`--model comet`, `meteor`, `thunderbolt`, `hotrod`), then any battle with missiles |
| Preconditions | App 0.22.94 or later. |
| Steps | 1. Look at each craft from behind and from the side. 2. Chase view (F-keys) of your own craft. 3. Cockpit view with a missile rack selected; lock a target. |
| Expected | 1: fat hulls widest well aft, thick curved fins, a ring through the fins. 2: exhaust and guns sit on the hull. 3: the ring just touches the top of the console and lights up as the lock builds. |

### MT-6-114 — Radars on the 3D cockpit

| | |
|---|---|
| Scenario | Default campaign, `dominion-raid` and a base assault, cockpit view, in a 4:3 and a wide window |
| Preconditions | App 0.22.94 or later. |
| Steps | 1. Look at both radars and the gauges. 2. Fight near a station with many modules. 3. F12, Tab to `radar_front`. 4. Follow step 6 of the 3D cockpit tutorial in Blender with a pane of your own. |
| Expected | 1: the green rings are round and sit evenly in their bezels. 2: contacts can be told apart; craft lie over the station's marks. 3: the editor says the model's material places it. 4: the instrument lies on the pane as in Blender. |

### MT-6-115 — Wingmen on their own

| | |
|---|---|
| Scenario | X-COM: `combat-test` or any interception with wingmen; default campaign: base assault |
| Preconditions | App 0.22.95 or later. |
| Steps | 1. Give no order. 2. Take a target and watch the wingmen. 3. Shift+I. 4. Shift+O. 5. Shift+F. |
| Expected | 1: they attack at once, armed enemies first. 2: they go for the others, and join you when yours is the last. 3: X-COM: they leave yours and fight on; default: they form up. 4: they form up. 5: they attack again. They do not shoot through you. |

### MT-6-116 — Taking a ship whole

| | |
|---|---|
| Scenario | Default campaign, `capture-trial`; X-COM with a Tachyon Pulser |
| Preconditions | App 0.22.95 or later. |
| Steps | 1. Target the saucer, order *attack my target*, fire the magnet rays. 2. Watch both wingmen until it drifts. 3. Tow it away. 4. Again, but once it drifts order *attack my target*. |
| Expected | 1: wing 1 fires magnet rays, wing 2 stops shooting when the shields are down. 2: the saucer is disabled, not destroyed, and both leave it alone. 3: captured. 4: they destroy it. |

### MT-6-117 — Sleeker fighters, and the bridges

| | |
|---|---|
| Scenario | Default campaign, model viewer: `comet`, `meteor`, `thunderbolt`, `hotrod`, `destroyer`, `frigate`, `carrier` |
| Preconditions | App 0.22.95 or later. |
| Steps | Look at each from the side, the front and behind; fly a Comet in the chase view. |
| Expected | Fighters: a long rounded nose, widest towards the back, tapering between the fins, with the ring. From 0.22.145 the Comet, Meteor and Thunderbolt are about a quarter slimmer, with thinner fins, and as easy to hit as before. Destroyer and frigate: a red bridge with blue forward windows on a cream tower, like the carrier's. |

### MT-6-118 — A right click opens the page about a thing

| | |
|---|---|
| Scenario | Both campaigns, a new game |
| Preconditions | App 0.22.96 or later. |
| Steps | Right-click: goods and craft in the shop; modules in the base's list and, after *add module*, on the module pictures; fitted equipment and the icons beside it on Equip Ships (X-COM), the hangar's lists (default). Close each page. Repeat one with the I key and with X on a gamepad. Pan the star map with the right button. |
| Expected | The UFOpaedia (Archive) opens at the page about that thing, and closing it returns to the same screen. Nothing is bought, built or fitted. The map still pans. |

### MT-6-119 — Flying with a joystick

| | |
|---|---|
| Scenario | Either campaign, any mission; Logitech Extreme 3D Pro |
| Preconditions | App 0.22.97 or later; the joystick plugged in. |
| Steps | Start the mission with the trigger. Pull back, push right, twist each way. Move the throttle dial from end to end. Fire with the trigger and the thumb button. Try the hat's four directions and buttons 3 – 12. Match a target's speed, then move the dial. |
| Expected | Back raises the nose, right turns right, the twist rolls the same way. The dial forward is 100 %, back 0 %. Nothing fires from the press that started the mission. Each control does what [Joysticks](../../user-guide/controls.md#joysticks) says. The matched speed holds until the dial moves. |

### MT-6-120 — A joystick and a gamepad together

| | |
|---|---|
| Scenario | Any mission |
| Preconditions | App 0.22.97 or later; both plugged in. |
| Steps | Steer with one and shoot with the other, then the other way round. Unplug and replug the joystick during the battle. |
| Expected | Both work at once. The craft flies on while the joystick is out, and it works again when it is back. |

### MT-6-121 — Joystick controls in the menu

| | |
|---|---|
| Scenario | Controls menu, from the launcher or the pause menu |
| Preconditions | App 0.22.97 or later. |
| Steps | Open the menu without a joystick, then plug it in. Press each button and watch the green line. Give *Cloak* another button; reverse the roll; leave, restart the game and look again. Choose *All its controls*. Move through the campaign's screens with the hat, trigger and thumb button. |
| Expected | The joystick's options and columns appear when it is plugged in. The green line names what is pressed. The changes are kept, and *All its controls* undoes them. |

### MT-6-122 — The craft you fly, and what it carries

| | |
|---|---|
| Scenario | Both campaigns, two or more craft with different equipment at a base |
| Preconditions | App 0.22.98 or later. |
| Steps | Open the launch dialog against a contact, press *Fly another* until the last craft is yours, and launch. On the briefing click each ship and turn its cards with the arrows, past the last and back past the first. Press *Fly this craft* on another ship; launch. Repeat for a defence, with the keys or a gamepad, and with a save made while the squadron is on its way. |
| Expected | The list marks your craft, and it is the one that glows on the briefing. Clicking a ship only shows it; the button moves the glow to it. The cards list what the hangar fitted, and the page stays when the ship changes. You fly the glowing ship. |

### MT-6-123 — The bridge's four corners

| | |
|---|---|
| Scenario | Default campaign, bridge |
| Preconditions | App 0.22.98 or later. |
| Steps | Choose a star, a base, a probe and an enemy, and point at other stars meanwhile. Pan and zoom until the chosen one is out of sight. Zoom in to a system. Click and drag on the minimap. Hold the ball in several directions. Press the button with three bars. |
| Expected | The upper left plate says what is chosen, and only names of what you point at appear on the map. The minimap moves the view and marks it. The ball and the button sit in the middle of their fins; the button opens the game menu. In X-COM the lines are still over the map. |

### MT-6-124 — A screen's art in Affinity

| | |
|---|---|
| Scenario | [Change the art in a drawing program](../../modding/screens.md#change-the-art-in-a-drawing-program) |
| Preconditions | App 0.22.98 or later; Affinity. |
| Steps | Follow the steps with `ui_bridge.svg`: change a colour, save the SVG, export the PNG. Run `python3 tools/default_assets/make_all.py`. Delete the SVG and run it again. |
| Expected | The picture opens as shapes in named groups and looks like the PNG. The game shows the change. The first run keeps your files and names them; the second brings the generated ones back. |

### MT-6-125 — A marked craft

| | |
|---|---|
| Scenario | An escort or convoy mission, both campaigns; `convoy-ambush` |
| Preconditions | App 0.22.99 or later. |
| Steps | Target the craft you guard and press K. Target enemies with every targeting key, and press G with nothing ahead. Turn round; fly out of radar range of it. Press Shift+K, then K. Mark it again and let it be destroyed or jump away. Repeat with LB + LT. |
| Expected | Cross-hairs stay on it on both scopes and in the view, with the distance, apart from the target's box. G at empty space keeps the target. The arrow leads back to it from any range. Shift+K targets it, K unmarks it, and a message tells of its loss. LB + LT does not fire a missile. |

### MT-6-126 — What making a thing costs

| | |
|---|---|
| Scenario | Default campaign, Works screen; a new game and an older save |
| Preconditions | App 0.22.100 or later. |
| Steps | Without a workshop, order a probe; read its row and the Jobs tab. Build a workshop and let time pass. Order more probes than there is cosmium for, then a Comet and a rescue transport. Set up a mine and a manufacturing center. |
| Expected | Each product shows its cost and time, and its materials when selected. The job names what it waits for: the workshop, then materials. Probes cost no money; craft take their components and their labour when work begins. |

### MT-6-129 — The large map and its facilities

| | |
|---|---|
| Scenario | Default campaign, a new game and a save from before 0.22.103 |
| Preconditions | App 0.22.103 or later. |
| Steps | Turn the wheel out and back. Click a star with a base, probes and facilities, then each thing beside it. Open the system's close-up and click a facility there. Open the boxes of facilities in several states. Compare with X-COM's map. |
| Expected | 41 stars, small; what is out of radar and reach is dimmed. The panel names exactly what was clicked. Each box gives the facility's state. X-COM's map is unchanged. |

### MT-6-132 — Chapters one after the other

| | |
|---|---|
| Scenario | Default campaign from before day 15, with Heat rays and Deep radar researched |
| Preconditions | App 0.22.105 or later. |
| Steps | Run the clock past day 15. Answer each card and offer. Go on for five days. |
| Expected | Chapter 2's card, then its mission. Chapter 3 follows at least four days later. Long titles take two lines inside the box. |

### MT-6-133 — The Regent's message

| | |
|---|---|
| Scenario | Mission `regents_message` (*The Regent's Ultimatum*), alone and with wingmen |
| Preconditions | App 0.22.105 or later. |
| Steps | Shoot the messenger down to half its hull, stop firing, keep it as the target and stay within 300 m. Another time destroy it; another time let it go. |
| Expected | It gives up and drifts; wingmen leave it alone. After four seconds the message is taken and the battle is won. Destroyed or jumped out, it is lost. |

### MT-6-134 — A radar upgraded in place

| | |
|---|---|
| Scenario | Default campaign with Deep radar researched; one base with a radar, one without |
| Preconditions | App 0.22.105 or later. |
| Steps | Select the Deep radar on Bases, Build, at each base. Order it where there is a radar. Save, load, wait two weeks. |
| Expected | 400,000 with a radar, 550,000 without. The radar's range stays until the deep radar takes its place. |

### MT-6-135 — Craft under way keep a steady line

| | |
|---|---|
| Scenario | Default campaign, a squadron sent past several stars with bases, probes and raiders about |
| Preconditions | App 0.22.105 or later. |
| Steps | Watch the squadron and its line at SLOW and FULL. |
| Expected | Both move evenly and never jump aside at a star. What stays at a star still stands beside it. |

### MT-6-136 — Battles end when they are decided

| | |
|---|---|
| Scenario | *Intercept the scouts* and the other chapter missions (3 to 12); a survey ship under attack |
| Preconditions | App 0.22.105 or later. |
| Steps | Fight on past three minutes with a saucer left. Fly each chapter's mission once and compare it with its briefing. |
| Expected | No battle stops while an enemy still fights. Each chapter has its own name, briefing and radio lines; the survey ship's speak of one ship. |

### MT-6-137 — Pictures in the Archive

| | |
|---|---|
| Scenario | Default campaign, Archive |
| Preconditions | App 0.22.106 or later. |
| Steps | Go through *Guard equipment*, *Station modules* and *General* with the arrows. Look at the ray and radar topics in the laboratory. |
| Expected | Every piece of equipment and every module shows its own turning model; no picture area is empty. |

### MT-6-138 — The chosen module on the station

| | |
|---|---|
| Scenario | Default campaign, Bases, *Modules* tab, a base with several modules and a ray battery |
| Preconditions | App 0.22.106 or later. |
| Steps | Select one module after another while the station turns. Build a ray battery. |
| Expected | A cyan ring stands round the selected module: bold when it is in view, thin when it is behind the station. Only turret points are offered to a ray battery, and only it takes them. |

### MT-6-139 — Saucers can be worn down

| | |
|---|---|
| Scenario | Default campaign, the mining colony or a facility under attack, alone and with two wingmen, at Ranger |
| Preconditions | App 0.22.106 or later. |
| Steps | Shoot at one saucer in several passes, watching SHIELDS on the target screen. |
| Expected | Between passes the shields come back by a few per cent only; with two wingmen the raiders fall in good time. |

### MT-6-140 — Buying from the companies

| | |
|---|---|
| Scenario | Default campaign, new game |
| Preconditions | App 0.22.107 or later. |
| Steps | Look at Ajax and Cinder on the map and at *Supply* > *Companies*. Under *Market* > *Buy* select a Seeker, buy more than are in stock, and let time run. |
| Expected | A mining facility and a manufacturing center of two companies. The text under the list names the seller, stock, price and arrival. The first part comes by transport within a day or so, the rest from Earth after five days. |

### MT-6-141 — A company under attack

| | |
|---|---|
| Scenario | Default campaign, after day 14, a company's site attacked |
| Preconditions | App 0.22.107 or later. |
| Steps | Send fighters and win; another time let it be. |
| Expected | Reputation with that company rises by 5, or falls by 5 when the site is lost. Later the company may buy a fighter. |

### MT-6-142 — Hired raiders

| | |
|---|---|
| Scenario | Default campaign, reputation with a company below 30 |
| Preconditions | App 0.22.107 or later. |
| Steps | Fly against the Black Comet raiders at a facility, and at the base. |
| Expected | Hot-rods, not saucers, and the mission is won when the last one is gone. |

### MT-6-143 — A company that joins the Dominion

| | |
|---|---|
| Scenario | Default campaign, reputation with a company at 0 |
| Preconditions | App 0.22.107 or later. |
| Steps | Wait for its hangar and the first saucer transfer. Shoot one transfer down, let one through, then destroy the hangar. |
| Expected | No attack comes from the hangar before a transfer has arrived. The hangar can be selected on the map beside its star. Destroyed, it is gone and so is the site. |

### MT-6-144 — Retiring a probe

| | |
|---|---|
| Scenario | Default campaign with some probes out |
| Preconditions | App 0.22.108 or later. |
| Steps | Select a probe on the map and press *Retire*; answer No, then again Yes. Click another probe twice and look at its box. With 12 out, try to send one more. |
| Expected | The button is there only while a probe is selected. No keeps the probe, Yes removes it and its circle. The box has the same order. At 12 the message says to retire one, and after that another can be sent. |

### MT-6-145 — The Archive on hyperspace lanes

| | |
|---|---|
| Scenario | A new default campaign |
| Preconditions | App 0.22.108 or later. |
| Steps | Open the Archive, turn to *Marvels*, choose *Hyperspace lanes* and read the text to its end. |
| Expected | The topic is there on the first day. A chart of five stars joined by lanes turns beside the text, and all of the text can be read. |

### MT-6-146 — Visitors on the map

| | |
|---|---|
| Scenario | Default campaign, from about day 12 |
| Preconditions | App 0.22.109 or later. |
| Steps | Let time run until something unknown is sighted; watch where it goes. Select it. |
| Expected | It comes from the edge of the map, crosses between stars without regard to the lanes, stays at some and leaves again. It is pale blue, and its owner is unknown. |

### MT-6-147 — A battle with visitors

| | |
|---|---|
| Scenario | `--mission visitor_contact`, then `visitor_probe`, `visitor_gathering` |
| Preconditions | App 0.22.109 or later. |
| Steps | Look at each craft from near and far. Listen to the music before and during the fight. Destroy the capsule. |
| Expected | The dark hulls can be made out against space and their lamps glow and pulse. The music is slow and uneasy, then led by theremins. The capsule can be destroyed and the battle is won. |

### MT-6-148 — Capturing a visitor

| | |
|---|---|
| Scenario | Default campaign with magnet rays and a Meteor or Thunderbolt |
| Preconditions | App 0.22.109 or later. |
| Steps | Disable a visitor's craft, tow it and jump. Look at the stores, the Hangar and the Lab. |
| Expected | Its equipment is in the store but cannot be fitted before it is researched. It is on neither Market nor Works. After the recording, the topics on what they want open one by one. |

### MT-6-149 — The Archive on the powers

| | |
|---|---|
| Scenario | A new default campaign |
| Preconditions | App 0.22.109 or later. |
| Steps | Read *Powers of the void* and *Marvels > Is anybody out there?*. |
| Expected | The Guard, the Dominion, the Regent, the Black Comet and four companies each have a page with a model. |

### MT-6-150 — A survey ship comes home

| | |
|---|---|
| Scenario | A new default campaign |
| Preconditions | App 0.22.109 or later. |
| Steps | Survey a star, and try to send a second ship at once. Wait for the report and the return, then survey again. Lose one, and buy another. Load a save from before 0.22.109. |
| Expected | The second order is refused: no ship at the base. The ship flies back after its report and is in the store again. A lost ship stays lost. The old save has one survey ship. |

### MT-6-165 — A tablet button held when the battle ends

| | |
|---|---|
| Scenario | Any battle, with the tablet console |
| Preconditions | App 0.22.114 or later; a paired tablet. |
| Steps | Hold *Fire* on the tablet while the craft changes or the battle ends. Start another battle without touching the tablet. |
| Expected | The guns are silent until the button is pressed again. |

### MT-6-164 — Leaving the window with a key held

| | |
|---|---|
| Scenario | Any battle, macOS |
| Preconditions | App 0.22.114 or later. |
| Steps | Hold a turn key, switch to another program with Command-Tab, let go there, and come back. |
| Expected | The craft does not go on turning. The key works again when pressed. |

### MT-6-163 — A chapter with a choice

| | |
|---|---|
| Scenario | `--no-original --strategy --chapter 8` |
| Preconditions | App 0.22.114 or later. |
| Steps | Choose the raid. In another try, choose the other answer and wait for a side mission. |
| Expected | The raid is offered at once, under the chapter's name. The later side mission does not bear that name. |

### MT-6-162 — How far a rocket reaches

Replaced by MT-6-167: since app 0.22.115 fuel, not a number of systems, decides.

### MT-6-161 — The courier and other special targets

| | |
|---|---|
| Scenario | Missions *The Regent's courier*, *The Regent's Ultimatum*, *Silence the buoy*, *Parts for the Eclipse* |
| Preconditions | App 0.22.114 or later. |
| Steps | Fly each. |
| Expected | The courier and the messenger are small transports with saucers round them, and the courier has a belly gun. The messenger gives up at half its hull. The buoy stands still and calls for help. All are ringed in red on the radar, and can be stopped in time. |

### MT-6-160 — Who the prompt names

| | |
|---|---|
| Scenario | Default campaign |
| Preconditions | App 0.22.114 or later. |
| Steps | Meet Dominion raiders, Black Comet raiders and a craft of unknown make. |
| Expected | The sighting and the orders box name whose craft they are, and so does the plate at the upper left. |

### MT-6-159 — Names on the map

| | |
|---|---|
| Scenario | Default campaign |
| Preconditions | App 0.22.114 or later. |
| Steps | Point at a star, a facility, a convoy, a probe and a contact. |
| Expected | One small name appears by the thing pointed at, clear of its star. No black box. |

### MT-6-158 — Priority targets

| | |
|---|---|
| Scenario | Mission *convoy_ambush*, then a plain interception |
| Preconditions | App 0.22.114 or later. |
| Steps | Wait for the grapplers. |
| Expected | Each grappler has a pulsing red ring on the radar scopes. The plain interception has no rings. |

### MT-6-157 — A base fights as it is built

| | |
|---|---|
| Scenario | Default campaign |
| Preconditions | App 0.22.114 or later. |
| Steps | Defend a new base. Then build a second ray battery and defend it again. |
| Expected | First one gun fires, from the top; then two. Other modules are on the hull, hangars on the pods, and each kind looks different. |

### MT-6-156 — A chapter's second chance

| | |
|---|---|
| Scenario | Default campaign |
| Preconditions | App 0.22.114 or later. |
| Steps | Lose or decline chapter 1. Let three days pass. |
| Expected | It is offered once more, and says it is the last time. Lost again, it is not offered again. |

### MT-6-155 — Defending a base on the way home

| | |
|---|---|
| Scenario | Default campaign, a raid heading for a base |
| Preconditions | App 0.22.113 or later. |
| Steps | Catch the raiders on their way, damage some, then jump out. Let time run until they reach the base. |
| Expected | The report says the raiders fly on. At the base your returning craft are offered the battle, which is now the station's defence, with only the raiders that were left and the hull damage you gave them. |

### MT-6-154 — The chase

| | |
|---|---|
| Scenario | Default campaign, a raid heading for a base |
| Preconditions | App 0.22.113 or later. |
| Steps | Send fighters at the raiders as soon as they are seen, and watch the map. Repeat with other raids. |
| Expected | A red course with target and hours, pulsing faster as they near. Mostly they break through and your craft follow close behind; now and then you catch them. A battle on the way is in open space, one at the base has the station. After it your craft are where it was fought. |

### MT-6-153 — Chapters by name

| | |
|---|---|
| Scenario | A new default campaign, run to day 2 |
| Preconditions | App 0.22.112 or later. |
| Steps | Click beside the title card, then double-click **Continue**. Read the offer, the briefing and, after the battle, the messages. Another time decline. |
| Expected | The click beside it does nothing and the double click answers nothing but the card. Each names *Chapter 1 - The Shadow Falls*; the messages also say won, lost, undecided or declined. |

### MT-6-152 — Enemies left after the result

| | |
|---|---|
| Scenario | Default campaign, a convoy's defence |
| Preconditions | App 0.22.111 or later. |
| Steps | Keep a clipper alive until it jumps while raiders are left. Fight on; destroy the last one. Again, and while some are left press Enter, then try to jump away from a jump point, then in one. Again, and leave from the pause menu. Once, be shot down after the verdict. |
| Expected | The verdict shows and the battle goes on, with a line that counts the enemies. The debrief comes 30 s after the last is destroyed or gone; Enter then shows it at once. While enemies are left Enter does nothing (app 0.22.141), the hyperdrive starts only in a jump point, and the line says so. The pause menu warns that it gives up the craft. Leaving early still reports a win. Shot down late, the craft is lost and the win stands. |

### MT-6-151 — Small text on the star map

| | |
|---|---|
| Scenario | Default campaign, Bridge; then X-COM's star map |
| Preconditions | App 0.22.110 or later. |
| Steps | Point at a star, a base and a contact. Turn on Supply Lines. Zoom into a star and point at a planet. Look at X-COM's map. |
| Expected | In the default campaign the names and the supply text are half as tall as the lists' text and can still be read. X-COM's labels are as before. |

### MT-6-131 — Room at the start of an escort

| | |
|---|---|
| Scenario | Default campaign, an attacked survey ship, with one and with three craft; also *Convoy ambush* |
| Preconditions | App 0.22.104 or later. |
| Steps | Start the battle and open the throttle at once. Later fly slowly into the ship's side and turn away. |
| Expected | The ship is about 200 m to one side and nothing collides at the start. After the bump you can fly away. |

### MT-6-130 — Help has to fly there

| | |
|---|---|
| Scenario | Default campaign with a convoy, a survey ship or a facility, until raiders are sighted |
| Preconditions | App 0.22.103 or later. |
| Steps | Send help from the notice; watch the condition fall; fly the defence. Another time let them be. Once, meet the raiders before they arrive. Let the last saucer jump out in a mine's defence. |
| Expected | Raiders show some hours ahead. The craft fly there and the battle opens on arrival, with the damage so far. Left alone, the target is destroyed. The battle ends as won when the last raider has gone. A damaged facility mends. |

### MT-6-128 — Equipment made from parts

| | |
|---|---|
| Scenario | Default campaign with a workshop, an iron mine and a manufacturing center |
| Preconditions | App 0.22.101 or later. |
| Steps | Select each gun, missile, shield and armour on the Works screen and compare with its Market price. Order ten Seekers and two steel platings; watch the Supply list and the Jobs tab. Load a save with such jobs queued. |
| Expected | Each costs about half its price, plus materials. The iron comes in a few convoys, not one for each Seeker. Jobs name what they wait for. |

### MT-6-127 — The hangar's socket and names

| | |
|---|---|
| Scenario | Default campaign, Hangar |
| Preconditions | App 0.22.100 or later. |
| Steps | Click each open socket on Weapons and Armour. Rename a craft there; also a base, a pilot and an X-COM ship. Lose or sell Comet-1 and buy a Comet. |
| Expected | A bright ring marks the chosen socket. A bar blinks behind the name while it is typed (app 0.22.102), spaces included. The new name shows everywhere. The new craft is COMET-1. |

### MT-6-206 — Chapter 1

| | |
|---|---|
| Scenario | Default campaign, `--strategy --chapter 1` |
| Preconditions | App 0.22.126 or later. |
| Steps | Fly the mission. Beat both bands of pirates. |
| Expected | Two squadrons of saucers appear and shoot at pirates and Guard alike; the briefing did not show them. Won: Dominion flights begin. Lost: it is offered again some days later, and chapter 2 waits. |

### MT-6-207 — Chapter 2

| | |
|---|---|
| Scenario | `--strategy --chapter 2` |
| Preconditions | App 0.22.126 or later. |
| Steps | Fly the mission to the end. |
| Expected | A strike force crosses the map first. In the battle raiders, grapplers and shuttles come out of the carrier's hangar and go back in; the next pair of shuttles comes a minute after the last; the carrier leaves after the third. |

### MT-6-208 — Docking

| | |
|---|---|
| Scenario | `--mission empty_chairs` |
| Preconditions | App 0.22.126 or later. |
| Steps | Follow a shuttle to the station. |
| Expected | It settles onto a dock point without a jolt or a gap, stays put, and lets go. |

### MT-6-209 — Carrier

| | |
|---|---|
| Scenario | `--mission empty_chairs` |
| Preconditions | App 0.22.126 or later. |
| Steps | Attack the carrier. |
| Expected | Several guns fire at once from all sides; its shields hold as long as a station's. Destroying it is nearly hopeless with a Comet. |

### MT-6-210 — Objectives

| | |
|---|---|
| Scenario | `--strategy --chapter 2` |
| Preconditions | App 0.22.126 or later. |
| Steps | Read the briefing, disable one shuttle, win. |
| Expected | Primary, secondary and tertiary objectives are listed; the debriefing says which were met; *taken scholars* can be researched. |

### MT-6-211 — Science stations on the map

| | |
|---|---|
| Scenario | Default campaign |
| Preconditions | App 0.22.126 or later. |
| Steps | Probe the Vesta Reach. |
| Expected | A flask appears beside the star; before, nothing hinted at it. The panel names the Consortium. |

### MT-6-212 — Science traffic

| | |
|---|---|
| Scenario | Default campaign, some weeks with probes out |
| Preconditions | App 0.22.126 or later. |
| Steps | Watch the map. |
| Expected | A research ship and freighters travel between stations. The research ship stops at a star before it goes on. |

### MT-6-213 — Attack on a station

| | |
|---|---|
| Scenario | Default campaign after chapter 2 |
| Preconditions | App 0.22.126 or later. |
| Steps | Answer one attack, ignore others. |
| Expected | The missions differ. A reward follows a win. Ignored: usually the station stands; now and then it is a wreck that is rebuilt. |

### MT-6-214 — A station that has gone over

| | |
|---|---|
| Scenario | `--mission station_turned` |
| Preconditions | App 0.22.126 or later. |
| Steps | Silence three modules and beat the guard without destroying the station. |
| Expected | Win. Judge the difficulty: the simulated pilot, who shoots at everything, won half the time. |

### MT-6-215 — An older save

| | |
|---|---|
| Scenario | A save from before app 0.22.126 |
| Preconditions | App 0.22.126 or later. |
| Steps | Load it and play some days. |
| Expected | The Dominion is not a secret in it, science stations are there, and the story goes on where it was. |

### MT-6-216 — The question ship: start and shuttles

| | |
|---|---|
| Scenario | Default campaign, mission `voyage_pirates` (Launcher, Missions, "The question ship") |
| Preconditions | App 0.22.127 or later. |
| Steps | Coast for ten seconds, then defend the ships. |
| Expected | You touch nobody. Fighters come first, then three shuttles one by one, from any of the three jump points. The next of each comes 60 to 90 seconds after the last is gone. |

### MT-6-217 — The question ship: boarded

| | |
|---|---|
| Scenario | As above |
| Preconditions | App 0.22.127 or later. |
| Steps | Let a shuttle dock. Shoot at the ship it has taken until it stops, then hold fire. |
| Expected | A message says the ship is taken; it turns enemy and runs. Stopped, a Guard shuttle docks and wins it back; then the fighters shoot at it. The battle ends when the last of the ships is off the map. |

### MT-6-218 — A wreck does not hold up the next wave

| | |
|---|---|
| Scenario | "They come for the people" |
| Preconditions | App 0.22.127 or later. |
| Steps | Break the engine of the last saucer of a wave and leave it. |
| Expected | The next wave comes 40 to 45 seconds later. |

### MT-6-219 — Nobody answers

| | |
|---|---|
| Scenario | Default campaign, mission `station_turned` (Launcher, Missions, "Nobody answers") |
| Preconditions | App 0.22.127 or later. |
| Steps | Shoot the station's three turrets away and hold fire on the station. Cover the shuttle for the half minute it is docked. Stay for the convoy at five minutes and fight the pirates. Fly it again and leave as soon as the station is ours. |
| Expected | Wingmen leave the silenced station alone. After the docking it counts as a friend and the saucers jump out. The research ship sends a mayday when the pirates come, 30 seconds after it. With all pirate shuttles beaten, the fighters shoot at the research ship. The battle ends when the convoy and the pirates are gone. Leaving early is a win without the secondary rewards. |

### MT-6-220 — Blockade

| | |
|---|---|
| Scenario | X-COM, month 2 or later |
| Preconditions | App 0.22.124 or later. |
| Steps | X-COM, month 2 or later. An "Alien squadron" waits near an outpost and stays about 14 days. Intercept it: the briefing's ships are the battle's. |
| Expected | broken off, the survivors fly home. |

### MT-6-221 — The same ships

| | |
|---|---|
| Scenario | X-COM, a base raid |
| Preconditions | App 0.22.124 or later. |
| Steps | Intercept a base raid, destroy two and jump out. |
| Expected | the battle report's ships are gone; the rest fly home. |

### MT-6-222 — Minor flight

| | |
|---|---|
| Scenario | X-COM |
| Preconditions | App 0.22.124 or later. |
| Steps | Leave one alone. |
| Expected | it passes near a base, attacks nothing and goes home. |

### MT-6-223 — Nova Bomb hijack

| | |
|---|---|
| Scenario | `--campaign interceptor --mission nova_bomb_hijack` |
| Preconditions | App 0.22.124 or later. |
| Steps | `--campaign interceptor --mission nova_bomb_hijack`. Disable the freighter. |
| Expected | win and $500,000. Destroy it instead: lost. Judge whether it is too quick (the simulated pilot won in 18 to 28 s on Veteran). |

### MT-6-224 — Doomsday convoy

| | |
|---|---|
| Scenario | X-COM, after the first alien message |
| Preconditions | App 0.22.124 or later. |
| Steps | After the first message, intercept a convoy. |
| Expected | one container, Spectres round it. |

### MT-6-225 — Dismantle a base

| | |
|---|---|
| Scenario | X-COM, two bases |
| Preconditions | App 0.22.124 or later. |
| Steps | Dismantle a base that has stock and a ship. |
| Expected | Both are sold; nothing moves to the other base. |

### MT-6-226 — Lost outpost

| | |
|---|---|
| Scenario | X-COM, an outpost under attack |
| Preconditions | App 0.22.124 or later. |
| Steps | Let one fall. |
| Expected | score falls, money does not. |

### MT-6-227 — Diplomatic envoy

| | |
|---|---|
| Scenario | Default campaign, mission `diplomatic_envoy` (Launcher, Missions, "Diplomatic envoy") |
| Preconditions | App 0.22.128 or later. |
| Steps | Escort the courier. Stay with the shuttle while it is docked, and until it is back in the hangar. See the courier out. Fly it three or four times. Once, let the first shuttle be shot down. |
| Expected | The courier stops about 4.8 km from its host; only then does the shuttle leave the hangar. It stays 3 to 5 minutes. Since app 0.22.131: two enemies come for the courier at 40 s, and again at 2:40 and 4:40. For the shuttle, which flies at half speed: two (Cadet: one) as it leaves and again 30 s after they are beaten, up to five times; two at a time while it is docked, up to four times; three (Cadet: two), twice, for its way home. Between two lots its shields have half a minute to come back. Now and then a loner attacks the host; in about one battle of four, pairs do. Once the talks are over all of them want the courier. A lost shuttle is replaced once. Place, host and enemy differ from battle to battle. |

### MT-6-228 — The Senate asks for an escort

| | |
|---|---|
| Scenario | Default campaign, after chapter 1 is won |
| Preconditions | App 0.22.128 or later; days pass until the Senate's message comes (a chance of 25 % every 6 to 9 days). |
| Steps | Take the mission. Compare the briefing with the battle. Win it. |
| Expected | The briefing names the host that is there. The debriefing shows 150 000 for the win and 50 000 more if both Senate rockets survived. |

### MT-6-229 — Mods and Packs in the options

| | |
|---|---|
| Scenario | Main menu, Options; once in the default campaign, once in X-COM |
| Preconditions | App 0.22.129 or later. |
| Steps | Reach *Back*, *Mods* and *Packs* with the mouse, the keyboard and a gamepad. In *Mods*, make a mod for the campaign being played. *Take from base*: take the mission `asteroid_hunt` and the model `comet.obj`. *Show folder*; change the mission's name in the file. Go back to the menu and start the mission from *Battles & tools*. Switch the mod off and look again. |
| Expected | The three buttons lie side by side and light up as they are reached. The mod's folder has the files named in the line at the bottom. The mission shows the new name while the mod is on, and the old one while it is off. |

### MT-6-230 — A new pack

| | |
|---|---|
| Scenario | Main menu, Options, Packs |
| Preconditions | App 0.22.129 or later. |
| Steps | Make a pack that extends *Perils of the Void*. *Play this*. Start a new campaign. Return to the first campaign the same way. Type a name that is in use already. |
| Expected | The new pack plays like the campaign it extends, and has its own saves. The name in use is refused with a message. |

### MT-6-231 — A jump point opens

| | |
|---|---|
| Scenario | Default campaign, missions `diplomatic_envoy` and `voyage_pirates` |
| Preconditions | App 0.22.130 or later. |
| Steps | Watch the radar and look towards the other jump points in the first minute, from far off and from near by. Fly through one as it opens. Stay for several waves. |
| Expected | 15 s before craft arrive a bubble of lightning grows in 2 s with a small flash; the spiral on the radar flashes in a closing ring. The craft come out of it, it collapses and is gone with a lens flare. With more craft on the way it stays open. |

### MT-6-232 — A craft jumps out

| | |
|---|---|
| Scenario | Default campaign, any battle with a convoy or fleeing saucers, e.g. `convoy_ambush` |
| Preconditions | App 0.22.131 or later. |
| Steps | Watch a freighter jump out from near by and from 5 km. Jump out yourself, once in the cockpit and once in an outside view. Break one jump off with `H`. |
| Expected | Three shells of purple lightning grow out of the craft at 0, 3 and 6 s to half as large again and fade; the craft fades in and out and is gone after 10 s with a lens flare, small far off but always seen. Broken off, all of it stops at once. Your own craft in the cockpit does not get in the way of the view. |

### MT-6-233 — Reinforcements by jump point

| | |
|---|---|
| Scenario | Default campaign: `defend_station`, `convoy_ambush`, `colony_ship_defence`, `station_turned` |
| Preconditions | App 0.22.131 or later. |
| Steps | Fly each to the end. |
| Expected | Everybody who comes later comes out of a jump point that opened 15 s before. As it opens a short alarm sounds, once, clearly unlike the damage alarm. The battles are about as hard as before. |

### MT-6-234 — A chapter left in the middle

| | |
|---|---|
| Scenario | Default campaign, a new game, at the offer of chapter 1 (or `--strategy --chapter 1`) |
| Preconditions | App 0.22.132 or later. |
| Steps | Fly the mission; close the program in the middle of the battle. Start it and choose Continue. |
| Expected | The chapter's card and its offer are shown again. Flown to the end, it is not offered again after the next loading. |

### MT-6-235 — Mission editor: change a base mission

| | |
|---|---|
| Scenario | *Options* > *Mods*, a mod of your own for the default campaign |
| Preconditions | App 0.22.133 or later. |
| Steps | *Edit missions*; open a mission of the base; change its briefing (with Shift+Enter for a second paragraph) and `order`; undo, redo; Save; Back; leave the Mods page and fly the mission from the simulator. Look at the mod's `missions/` and `text/en/` files. |
| Expected | The briefing shows as typed. The mission moved in the list. The copy in the mod has the comments of the original, the base's files are unchanged, and the list says *changed here*. |

### MT-6-236 — Mission editor: new, copy, rename, remove

| | |
|---|---|
| Scenario | The same mod |
| Preconditions | App 0.22.133 or later. |
| Steps | *New mission*; open and save a change; *Copy* a base mission; *Rename* the copy; *Remove* each (answer *Keep* once). Fly the new mission before removing it. |
| Expected | The new mission can be flown. Each question is asked and *Keep* keeps. Nothing of the base changes; `--check` reports no errors. |

### MT-6-237 — Mission editor: keyboard only

| | |
|---|---|
| Scenario | The same mod |
| Preconditions | App 0.22.133 or later; no mouse. |
| Steps | With arrows, Tab, Enter and Esc: open a mission, change a yes/no and a number, type a text, save, go back with an unsaved change and choose *Stay*, then *Discard*. |
| Expected | Every control can be reached and pressed. Typing is not disturbed by arrows or Enter. Cmd or Ctrl with Z, Y and S work. |

### MT-6-238 — Mission editor: typing and pasting

| | |
|---|---|
| Scenario | The same mod |
| Preconditions | App 0.22.133 or later. |
| Steps | Edit a briefing: type accented letters, move with arrows, Home and End, hold Backspace, paste with Cmd+V, cancel with Esc once and confirm with Enter once. |
| Expected | The cursor is where the next letter goes; held keys repeat; Esc leaves the old text. |

### MT-6-239 — Mission editor map: views

| | |
|---|---|
| Scenario | A mod of your own on `default`, with a mission that has a relative group (`from:`), a `bearing: random` group and a later group |
| Preconditions | App 0.22.134 or later. |
| Steps | Open the mission. Press V five times. In each view pan (right drag, two fingers), zoom (wheel, pinch, `+` `-`); in depth turn by dragging and by arrows, double click a station, press Above, Side, All. |
| Expected | The view under the pointer follows the gesture. Arrows turn the depth view only after a click in it. Labels stay readable and do not cover each other badly. |

### MT-6-240 — Mission editor map: dragging

| | |
|---|---|
| Scenario | A mod of your own on `default`, with a mission that has a relative group (`from:`), a `bearing: random` group and a later group |
| Preconditions | App 0.22.134 or later. |
| Steps | Drag the start, the relative group, the random group, a later group, a jump point, a field and a single object, in each view; hold Shift once, Alt once in depth. Undo each. Save and read the file. Try to drag a group that comes out of a hangar. |
| Expected | Things follow the pointer; one undo per drag; `from:` and `random` are still in the file; the hangar group does not move and the panel says why. |

### MT-6-241 — Mission editor map: putting down and removing

| | |
|---|---|
| Scenario | A mod of your own on `default`, with a mission that has a relative group (`from:`), a `bearing: random` group and a later group |
| Preconditions | App 0.22.134 or later. |
| Steps | With each tool put something down (field and single for Rock and Mine); change class and faction; remove with the button and with Del; try to remove a group that the objectives name. Type a distance, a count and a position. |
| Expected | Each thing appears where pressed and in the list. The named group stays, with a message saying who names it. Typed values move the thing. |

### MT-6-242 — Mission editor map: the battle agrees

| | |
|---|---|
| Scenario | A mod of your own on `default`, with a mission that has a relative group (`from:`), a `bearing: random` group and a later group |
| Preconditions | App 0.22.134 or later. |
| Steps | Set the environment in Surroundings, put down an object, two asteroid fields and a minefield; save; fly the mission. |
| Expected | Everything is where the map showed it; the mission loads with no `--check` errors. |

### MT-6-243 — Orders: change of order in a battle

| | |
|---|---|
| Scenario | A mod of your own on `default`, with a mission written by hand for the case |
| Preconditions | App 0.22.136 or later. |
| Steps | Give a group `orders:` with `hold`, then `{when: time > 30s, do: attack, of: <your side>}`, then `{when: time > 90s, do: escape}`. Fly it and watch. |
| Expected | They stand still for half a minute, then attack, then leave. No MISSION ERROR appears. |

### MT-6-244 — Orders: dock, follow, escort and return

| | |
|---|---|
| Scenario | A mod of your own on `default`, with a mission written by hand for the case |
| Preconditions | App 0.22.136 or later. |
| Steps | One group each with `dock`, `follow`, `escort` (on a friendly freighter) and `return` (with `home:` a capital ship). |
| Expected | The docker goes alongside and stays; the follower never breaks off; the escort fights and comes back to its place; the last group flies into the hangar. |

### MT-6-245 — Orders: tugs steal and capture

| | |
|---|---|
| Scenario | A mod of your own on `default`, with a mission written by hand for the case |
| Preconditions | App 0.22.136 or later. |
| Steps | A tug group with `steal_cargo` of a freighter carrying pods, `to:` a carrier; another with `capture` of a craft you disable. |
| Expected | Pods are torn off at once and brought to the carrier; the second tug waits until the craft is adrift, then tows it away. |

### MT-6-246 — Path flown

| | |
|---|---|
| Scenario | A mod of your own on `default`, with a mission written by hand for the case |
| Preconditions | App 0.22.136 or later. |
| Steps | A group with `path:` of three points, once with `then: loop`, once without; a wave with its own `path:`. |
| Expected | They fly point to point without circling a point for ever; the loop goes on, the other stops at the last; the wave takes its own way. |

### MT-6-247 — Orders: a craft that cannot

| | |
|---|---|
| Scenario | A mod of your own on `default`, with a mission written by hand for the case |
| Preconditions | App 0.22.136 or later. |
| Steps | Order `steal_cargo` to a class without a tractor beam and fly the mission. |
| Expected | One clear MISSION ERROR line naming the role, the order and the class; the battle goes on. |

### MT-6-248 — Mission editor groups: settings

| | |
|---|---|
| Scenario | A mod of your own on `default`; the *Diplomatic envoy* mission |
| Preconditions | App 0.22.136 or later. |
| Steps | Open **Groups**. Choose each group; change a class (mark two), the number (per difficulty level), a flag, *Comes by* (hangar, jump point), the distance. Undo all, redo all, save, reopen. |
| Expected | Values show as written, grey when not written; one press is one undo step; the saved mission loads with no `--check` errors and keeps its comments. |

### MT-6-249 — Mission editor groups: rename, copy, new, remove

| | |
|---|---|
| Scenario | As MT-6-248 |
| Preconditions | App 0.22.136 or later. |
| Steps | Make a new group and copy it. Rename `courier`. Try to remove `host`, then remove the copy. Undo. |
| Expected | Rename lists the places and changes them all in one step; the words of briefings are unchanged; a named group is not removed and the message says what names it. |

### MT-6-250 — Mission editor: condition builder

| | |
|---|---|
| Scenario | As MT-6-248 |
| Preconditions | App 0.22.136 or later. |
| Steps | Open *When* of `envoys` and of `chasers`. In the first, add a question, turn it with `not`, switch and/or, change a number. In the second, change the text to something wrong, then right. |
| Expected | The builder and the text agree; `chasers` is text only and unchanged after OK; a wrong text shows the parser's message and OK is off. |

### MT-6-251 — Mission editor groups: scanning and modules

| | |
|---|---|
| Scenario | As MT-6-248 |
| Preconditions | App 0.22.136 or later. |
| Steps | Make `courier` scannable and type a message. On `host`, change and empty an attachment point, then **As the class**. Fly the mission. |
| Expected | The scan shows the message; the station carries what was chosen. |

### MT-6-252 — Mission editor groups: keyboard only

| | |
|---|---|
| Scenario | As MT-6-248, no mouse |
| Preconditions | App 0.22.136 or later. |
| Steps | Reach every row, list and popup with arrows, Tab and Enter; type a name and a number; leave each popup with Esc. |
| Expected | Everything is reachable; Esc closes the popup, or ends the typing, and does not leave the mission. |

### MT-6-253 — The first base has quarters and a depot

| | |
|---|---|
| Scenario | Strategy screen, *Bases* (default) |
| Preconditions | App 0.22.135 or later; a new campaign, and a save from an older version. |
| Steps | Open *Bases* and the Modules tab of the Gatehouse, in the new campaign and in the old save. Save, load again. |
| Expected | Crew quarters and a supply depot stand on the station and in the list; 12 places for pilots, 270 of stores. The old save has one of each, and loading it again adds no more. |

### MT-6-254 — Journeys of days

| | |
|---|---|
| Scenario | Star map (default) |
| Preconditions | App 0.22.135 or later. |
| Steps | Send the survey ship to a neighbouring star and a rocket to the same place. Order goods from a company. |
| Expected | The rocket is there in hours, the survey ship in about two days, the freighter in a day or two. The hours shown on the map agree. |

### MT-6-255 — A survey ship caught between the stars

| | |
|---|---|
| Scenario | Star map (default) |
| Preconditions | App 0.22.135 or later; day 6 or later. An addon with `logistics: {survey_attack_chance: 90%}` saves waiting. |
| Steps | Send a survey ship. When raiders are reported, send rockets to meet them or to the ship; win. Another time, let it be. |
| Expected | Raiders are seen about four hours ahead, making for a point on the lane. The ship stops where they meet it and wears down. Relieved, it flies on, surveys and comes home; left alone, it is lost. |

### MT-6-256 — An ambush is a surprise

| | |
|---|---|
| Scenario | Star map (default) |
| Preconditions | App 0.22.137 or later; day 6 or later. |
| Steps | Keep rockets on patrol between stars for some days. When the clock stops with *Ambush!*, try Esc, then fly the battle and win. Another time leave it. |
| Expected | No message, contact or change of music before it. Esc does nothing. After the win the squadron goes on with its orders; after leaving it turns for home. No second ambush for four days. |

### MT-6-257 — Early battles hurt, and can be won

| | |
|---|---|
| Scenario | Star map (default) |
| Preconditions | App 0.22.137 or later; a new campaign with the first rockets as they come. |
| Steps | Fly three battles with pirates, then the first with saucers. |
| Expected | Pirates' craft take about eleven double shots of the blasters. Most battles leave some damage on your craft. Saucers take clearly more, and are frightening but not hopeless. |

### MT-6-258 — Chapter one waits for the pirates

| | |
|---|---|
| Scenario | Star map (default) |
| Preconditions | App 0.22.137 or later; a new campaign. |
| Steps | Play on, meeting pirates, until the first chapter's title card. |
| Expected | It does not come before three battles with pirates, nor before day 7. |

### MT-6-259 — A prisoner without a brig

| | |
|---|---|
| Scenario | Star map (default) |
| Preconditions | App 0.22.137 or later; no brig; a disabled enemy craft at the end of a won battle. |
| Steps | Read the debriefing. Build a brig, take another prisoner, read again. |
| Expected | First: *Unfortunately the prisoner expired before interrogation completed.* and no prisoner in store. With the brig: one prisoner in store, no such line. |

### MT-6-260 — Interrogation beside the laboratories

| | |
|---|---|
| Scenario | Research screen (default) |
| Preconditions | App 0.22.137 or later; a prisoner and a brig. |
| Steps | Talk to the prisoner without the scanner. Research *Mind scanner*, build it, question a prisoner while another topic is in hand. |
| Expected | The talk occupies the laboratories and gives a story without use. Afterwards the questioning runs beside the other topic, and the slot's line shows it. |

### MT-6-261 — The question first, the answer afterwards

| | |
|---|---|
| Scenario | Research screen and Archive (default) |
| Preconditions | App 0.22.137 or later; none. |
| Steps | Read a topic before and while it is studied, then in the Archive when it is done. Look at *Force fields* before *Heat rays* is known. |
| Expected | Before: a short question. Afterwards: the full report. *Force fields* says *Not understood yet* and what has to come first, and cannot be begun. |

### MT-6-262 — Music of the star map

| | |
|---|---|
| Scenario | Star map (default) |
| Preconditions | App 0.22.140 or later; music on. |
| Steps | Listen for five minutes. Let a raid come into sight, then defeat it. |
| Expected | The theme can be recognised in each piece, on other instruments, some with a theremin; none is quick, and none plays twice running. With the raid in sight the next piece is tense; without it calm again. |

### MT-6-263 — A chapter waits for the squadron

| | |
|---|---|
| Scenario | Star map (default) |
| Preconditions | App 0.22.137 or later; chapter 1 won; the carrier is on its way. |
| Steps | Send every craft on patrol before the carrier arrives. Answer the chapter's card with *Fly it*, another time with *Decline*. Call a craft home. |
| Expected | It says that the call comes again. When the first craft is home, the card and the mission are there again. |

### MT-6-264 — Nobody collides at the start

| | |
|---|---|
| Scenario | Any campaign battle with three or more craft (default) |
| Preconditions | App 0.22.137 or later; a joystick with a throttle lever, half open. |
| Steps | Start the battle and fly straight on for ten seconds; again with the lever shut and fully open. |
| Expected | The wingmen start well to the left and right, facing ahead. Nobody touches anybody. |

### MT-6-265 — Messages: picture and text

| | |
|---|---|
| Scenario | A default mission with chatter |
| Preconditions | App 0.22.138 or later; a page open on the MFD. |
| Steps | Wait for messages. |
| Expected | The speaker's face with static shows for 5 s, then the page returns. The words stay 10 s. |

### MT-6-266 — Messages: the burst of static

| | |
|---|---|
| Scenario | As MT-6-265 |
| Preconditions | App 0.22.138 or later; sound on. |
| Steps | Listen. Lock a target. |
| Expected | One short burst for each message, one for messages that arrive together; a voice stays clear over it. The lock makes none. |

### MT-6-267 — Messages: the list

| | |
|---|---|
| Scenario | As MT-6-265 |
| Preconditions | App 0.22.138 or later; several messages received. |
| Steps | Press Shift+M; wait; press it twice; press M. Start another mission. |
| Expected | A translucent box at the left, clear of the sight, the scopes and the MFD: newest first, with times; long lines move. It closes after 10 s, or at the second press. M alone changes the missile only. A new mission starts with an empty list. |

### MT-6-268 — Messages: several at once

| | |
|---|---|
| Scenario | A mod mission with four lines within a second |
| Preconditions | App 0.22.138 or later; none. |
| Steps | Lock a target while they come. |
| Expected | Two show together and the others follow, each for its full 10 s. The lock displaces none. |

### MT-6-269 — Messages: the X-COM cockpit

| | |
|---|---|
| Scenario | An interceptor mission with a wingman |
| Preconditions | App 0.22.138 or later; the player's CD data. |
| Steps | Give an order; let an alien answer. |
| Expected | Moving pictures on the MFD; the second row lies below the weapon names. No static. |

### MT-6-270 — Mission editor: change a group's orders

| | |
|---|---|
| Scenario | *Options* > *Mods* > *Edit missions* |
| Preconditions | A mod of the default campaign; a mission with a group written with `goal:`; app 0.22.139 or later. |
| Steps | Open the *Orders* tab. Choose the group, press another order, answer the question, save. Test by flying the mission. |
| Expected | Nothing is written before **Rewrite**; the file then has `orders:` in place of the old keys, comments elsewhere kept; the craft do what the page says. |

### MT-6-271 — Mission editor orders: add, move, remove

| | |
|---|---|
| Scenario | *Options* > *Mods* > *Edit missions* |
| Preconditions | As MT-6-270; app 0.22.139 or later. |
| Steps | **Add a change** with a condition; change its order and target; **Up**, **Down**, **Remove**; undo each. |
| Expected | Every step is one undo; a move that would leave a later line without a condition is refused with the reason. |

### MT-6-272 — Mission editor orders: waves, paths and wingmen

| | |
|---|---|
| Scenario | *Options* > *Mods* > *Edit missions* |
| Preconditions | As MT-6-270, with a wave, a group with `path:` and a wingmen group; app 0.22.139 or later. |
| Steps | Change a wave's order, then remove its lines. Add a change to the group with a path. Choose the wingmen. |
| Expected | The wave gets orders of its own and loses them again; the path is flown until the change counts; the wingmen cannot be changed and the page says why. |

### MT-6-273 — Mission editor orders: what a class cannot do

| | |
|---|---|
| Scenario | *Options* > *Mods* > *Edit missions* |
| Preconditions | As MT-6-270; app 0.22.139 or later. |
| Steps | Choose a fighter and press *Steal cargo*, *Scan*, *Board*. |
| Expected | Nothing changes; the reason stands below the grid and at the foot. |

### MT-6-274 — Mission editor orders: keyboard only

| | |
|---|---|
| Scenario | *Options* > *Mods* > *Edit missions* |
| Preconditions | As MT-6-270, no mouse; app 0.22.139 or later. |
| Steps | Reach the list, the lines, the order grid, the settings and every popup with arrows, Tab and Enter; type a distance; leave with Esc. |
| Expected | Everything is reachable; Esc closes the popup or ends the typing and does not leave the mission. |

### MT-6-275 — Mission editor waves: list and settings

| | |
|---|---|
| Scenario | A mod of your own on `default`; a mission with several waves (*Diplomatic envoy*) |
| Preconditions | App 0.22.139 or later. |
| Steps | Open **Waves**. Choose each wave. Change *Then waits* (`45s`, then `60s to 90s`), *At most*, *How many*, and type a wrong value. Undo all, redo all, save, reopen. |
| Expected | The list and the panel agree with the file; a wrong value says why and changes nothing; one change is one undo step; comments are kept and `--check` reports nothing. |

### MT-6-276 — Mission editor waves: add, copy, move, remove

| | |
|---|---|
| Scenario | As MT-6-275 |
| Preconditions | App 0.22.139 or later. |
| Steps | **Add a wave** for a group, **Copy** it, move it **Up** and **Down**, **Remove** it. Undo and redo. |
| Expected | The list follows; the other waves and their comments are unchanged in the saved file. |

### MT-6-277 — Mission editor waves: when, and where from

| | |
|---|---|
| Scenario | As MT-6-275 |
| Preconditions | App 0.22.139 or later. |
| Steps | Open *Comes when*, build and type conditions. Set *Comes by* to a hangar, a jump point, *simply there* and back to *as the group*; change distance and bearing. |
| Expected | A wrong condition cannot be taken; *as the group* removes the wave's `at:`; the saved mission flies with the waves where set. |

### MT-6-278 — Mission editor waves: time line and groups

| | |
|---|---|
| Scenario | As MT-6-275, with a wave `when: time > 60s`, `every: 30s`, `times: 3` |
| Preconditions | App 0.22.139 or later. |
| Steps | Look at the time line; fly the mission. Then rename that group on **Groups**, and try to remove it. |
| Expected | Waves come no earlier than the marks show; rename reaches the wave; removing is refused and names `waves`. |

### MT-6-279 — Mission editor waves: keyboard only

| | |
|---|---|
| Scenario | As MT-6-275, no mouse |
| Preconditions | App 0.22.139 or later. |
| Steps | Reach the tab, a wave, each row, each button and popup with arrows, Tab, Enter and Esc. |
| Expected | Everything can be reached and left; typing is not taken as shortcuts. |

### MT-6-280 — A carrier's batteries

| | |
|---|---|
| Scenario | *The Empty Chairs* (chapter 2) and *carrier_chase* from the mission list, default campaign |
| Preconditions | App 0.22.140 or later; two wingmen. |
| Steps | Fly straight at the carrier; then again, weaving, and shoot off the batteries on one side first. |
| Expected | Its violet lances are seen from beyond your own range and hurt at each hit; flying straight in ends badly, weaving and shooting off batteries makes it possible to win. Its green siege guns go on shooting at the station. |

### MT-6-281 — The humming ring calls for help

| | |
|---|---|
| Scenario | `--mission strange_ring` |
| Preconditions | App 0.22.151 or later; two wingmen. |
| Steps | 1. Shoot at the ring for a while. 2. Hurt a research ship (below 90 % hull); beat the saucers that come. 3. Hurt the second. 4. Hurt the third, then stop all three. 5. Try the hyperdrive away from a jump point, then in one. |
| Expected | 1: its shields come back faster than one craft can shoot them down. 2: the saucers come three times, 20 seconds apart or more, and go for you, not only for the wingmen. 3: two frigates come. 4: a carrier comes for you when the third is hurt; with all three stopped the mission is won, and the radio tells you four times within a minute to get out. 5: it works in the jump point only; the debriefing says that time was bought, no more. |

### MT-6-282 — Laser mines round the ring

| | |
|---|---|
| Scenario | `--mission strange_ring`, and the same operation in a campaign with two wingmen of different fits |
| Preconditions | App 0.22.144 or later. |
| Steps | 1. Fly towards the ring. 2. Shoot at a mine. 3. Go in for a research ship without clearing the mines round it. 4. In the campaign, look at the wingmen's craft after the battle. |
| Expected | 1: black balls with green lenses lie on every side of the ring, the radar calls them MINE, and the radio warns of them. 2: a few hits clear it. 3: thin violet rays come from several sides and wear the shields down. 4: each wingman flew the fit and has the damage of their own craft. |

### MT-6-283 — Wingmen and saucers over the hills

| | |
|---|---|
| Scenario | `--mission derelict`, Cadet, two wingmen |
| Preconditions | App 0.22.144 or later. |
| Steps | 1. Look for the derelict among the batteries. 2. Order the wingmen to attack the batteries. 3. Destroy a power house. 4. Fly slowly for a while with them in formation. 5. Wait for the saucers. |
| Expected | 1: a great broken saucer lies tilted in the ground; the batteries stand upright and shoot at you. 2: they attack in passes and climb away; none hangs in the air or lands. 3: the battery beside it is disabled and stops firing. 4: they pass you now and then and come round in a wide turn. 5: the saucers attack you as well as the wingmen. |

### MT-6-284 — The dreadnought fights back

| | |
|---|---|
| Scenario | `--scenario duel-dreadnought`, Cadet |
| Preconditions | App 0.22.144 or later. |
| Steps | 1. Fly past it and stay behind it. 2. Stay in front of it. |
| Expected | 1: it stops firing, turns and follows. 2: its rays come towards you, and one that hits hurts badly. |

### MT-6-285 — Mission editor goals: how a mission ends

| | |
|---|---|
| Scenario | A mod of your own for `default`, one of its missions open on **Goals** |
| Preconditions | A build with the Goals page. |
| Steps | 1. Press *Won when* and build a condition. 2. Type `10min` as time limit and choose `lose` at its end. 3. Type other goals words. 4. Empty *Won when*, *Lost when* and the time limit. 5. Undo until nothing is left to undo. |
| Expected | 1: the row shows the condition. 2, 3: the rows show them; a press on another row takes what was typed first. 4: the line below says the mission cannot end. 5: each change goes back by itself. |

### MT-6-286 — Mission editor goals: side objectives

| | |
|---|---|
| Scenario | As MT-6-285 |
| Preconditions | A mission with at least two side objectives, one of the mod's own. |
| Steps | 1. **Add objective**; type its name; build *Holds at end*; make it tertiary; make it hidden. 2. **Up**, **Down**, **Remove**. 3. Save and start the mission. |
| Expected | 1: the list and the rows follow; what the rows say is read without overlaps. 2: the objective moves and goes. 3: the briefing names the objectives that are not hidden. |

### MT-6-287 — Mission editor rewards

| | |
|---|---|
| Scenario | As MT-6-285 |
| Preconditions | A campaign with research and the Archive (`default`). |
| Steps | 1. On *won*, **Add** goods, a craft, a research topic and a page. 2. **Add** *one of several*, give each choice a reward and a weight, **Add a choice**. 3. **Change**, **Remove**, **Up**, **Down** on lines in and out of the lot. 4. Save and open the file. |
| Expected | 1, 2: each line reads in plain words; shares add up to 100%. 3: only the chosen line changes. 4: the actions are there, other lines and comments as before; the game finds no fault. |

### MT-6-288 — Mission rewards in the campaign

| | |
|---|---|
| Scenario | A campaign (`default`) with the mod of MT-6-287, its mission reached by a raid or event of the mod, or with a shipped mission overridden |
| Preconditions | Save before the battle. |
| Steps | 1. Win the battle. 2. Look at the base's craft and stores, the research, the Archive and the notices. 3. Load the save and win again. |
| Expected | 1, 2: what the mission hands out is there, and each new thing is told. A craft without a free hangar is named as not delivered. 3: the lot falls the same way. |

### MT-6-289 — Mission editor goals: keyboard only

| | |
|---|---|
| Scenario | As MT-6-285, no mouse |
| Preconditions | A build with the Goals page. |
| Steps | 1. Reach every row, list, button and box with arrows and Tab. 2. Add a reward, type an amount, confirm. 3. Esc out of each box. |
| Expected | 1, 2: the focus is always visible and the lists scroll. 3: Esc closes only what lies on top. |

### MT-6-290 — The validator on a mod with mistakes

| | |
|---|---|
| Scenario | `--check --no-original --campaign default --mods <a folder with a test mod>` |
| Preconditions | A build with the validator; a mod with one mission of the default campaign changed: a misspelt `behaviour`, a wave with `when: time > 20min` under `timer: {after: 10min}`, two `objects` on the same spot. |
| Steps | 1. Run the check. 2. Open the file at each line it names. 3. Correct the mistakes and run it again. |
| Expected | 1: the three faults are listed under the mission's name, one error and two warnings; the exit status is 1. 2: each line leads to the place. 3: they are gone and the exit status is 0. |

### MT-6-291 — One addon, and JSON

| | |
|---|---|
| Scenario | The mod of MT-6-290 |
| Preconditions | The mistakes are back. |
| Steps | 1. Run with `--addon <the mod's id>`. 2. Add `--json` and read the output with `python3 -m json.tool`. |
| Expected | 1: only the mod's findings, not the default campaign's own warnings. 2: it is read without complaint and holds the same findings. |

### MT-6-292 — Mission editor check: faults and Go there

| | |
|---|---|
| Scenario | *Options* > **Mods** > **Edit missions** > `defend_station` > **Check** |
| Preconditions | A mod of your own for `default`; a build with the Check page. |
| Steps | 1. Open the Check page. 2. In the mission file, give a group a class that does not exist and open the mission again. 3. Choose the fault, press **Go there**. 4. Make a wave whose condition has a spelling mistake, by hand, and repeat. |
| Expected | 1: *Nothing: the mission passes every check.* 2: a fault naming the group and the class. 3: the Groups page with that group chosen. 4: **Go there** opens the Waves page on that wave. |

### MT-6-293 — Mission editor check: trial runs and Stop

| | |
|---|---|
| Scenario | *Options* > **Mods** > **Edit missions** > `defend_station` > **Check** |
| Preconditions | A mod of your own for `default`; a build with the Check page. |
| Steps | 1. Choose 20 runs and press **Fly 20 battles**. 2. While they run, open another tab and come back; scroll the report. 3. Press **Stop**. |
| Expected | The page stays usable. Runs appear one by one in plain words. After **Stop** no more come and the finished ones stay. |

### MT-6-294 — Mission editor check: test flight and back

| | |
|---|---|
| Scenario | *Options* > **Mods** > **Edit missions** > `defend_station` > **Check** |
| Preconditions | A mod of your own for `default`; a build with the Check page. |
| Steps | 1. Change something without saving. 2. Choose a level, another craft and two wingmen; **Fly it now**. 3. In the menu press **O**, **O**, then **R**. 4. Leave with **L**. 5. Fly again, let the mission end, leave the debriefing with **Esc**. 6. **Undo**. 7. Look at your saved games. |
| Expected | 2: the change is in the battle, with the craft and wingmen chosen. 3: the box of orders and waves goes and comes; the battle starts anew. 4 and 5: the Check page as it was left, *not saved*. 6: the change is undone. 7: nothing new or changed. |

### MT-6-295 — Mission editor check: Show YAML

| | |
|---|---|
| Scenario | *Options* > **Mods** > **Edit missions** > `defend_station` > **Check** |
| Preconditions | A mod of your own for `default`; a build with the Check page. |
| Steps | 1. **Show YAML** before any change. 2. Change a text and the number of a group; **Show YAML**. 3. **Next file**, **Next change**, **Up**, **Down**, the wheel, **Close**. |
| Expected | 1: the base definition on both sides, nothing marked. 2: the mission file and the text file, changed lines marked. 3: each does as it says; long lines are wrapped, none cut. |

### MT-6-296 — Mission editor check: keyboard only

| | |
|---|---|
| Scenario | *Options* > **Mods** > **Edit missions** > `defend_station` > **Check** |
| Preconditions | A mod of your own for `default`; a build with the Check page. No mouse. |
| Steps | Do MT-6-292 to 295 with arrows, Tab, Enter and Esc. |
| Expected | Every button and row can be reached and pressed; Esc closes *Show YAML* and does not leave the mission with it. |

### MT-6-297 — Home by the lanes

| | |
|---|---|
| Scenario | Default campaign; a contact at least two lanes from your base |
| Preconditions | App 0.22.146. |
| Steps | 1. Intercept it and win the battle. 2. Look at the map before time goes on, then let it run. 3. Do the same and retreat. |
| Expected | The way home is drawn along the lanes at once, and the squadron keeps to them until it lands, after a victory and after a retreat. |

### MT-6-298 — Parts for the Eclipse: robots and second saucers

| | |
|---|---|
| Scenario | *Simulator* > `engine_shipment`, on Cadet and on Ranger |
| Preconditions | App 0.22.146. |
| Steps | 1. Destroy the saucers, not the orb. 2. Wait a minute. 3. Beat everybody, then the orb. |
| Expected | Three robot sentinels stay with the orb. A minute after the last saucer more come out of hyperspace near the orb, with a radio call. The battle is a challenge but can be won before the orb jumps. |

### MT-6-299 — Hangar: a model in each socket

| | |
|---|---|
| Scenario | Default campaign, **Hangar**, *Weapons* and *Systems* |
| Preconditions | App 0.22.146; several kinds of guns, rockets, shields, armour and motors in store. |
| Steps | 1. Fit each kind in turn. 2. Choose other sockets, empty one. 3. Open the list of the bases at the top, and a dialog. 4. Change the window's size. |
| Expected | Each item is told from the others by its model, which fills the socket and is not cut off. An empty socket looks as before. Nothing is drawn over a dialog or an open list. |

### MT-6-300 — An offered flight on the map

| | |
|---|---|
| Scenario | New default campaign; `night_raid` |
| Preconditions | App 0.22.148; a mod for `default` with the example of [Offering a mission](../../modding/offers.md) named here, `chance: 100%`, without `ready:` and `months:`. |
| Steps | 1. Let time run until *Night raiders* are sighted. 2. Meet them and win. 3. Let the next ones through. |
| Expected | They come along the lanes from a star three lanes from the base (the farthest, if none is so far) and the alert names them. The battle is that of the mission. Those let through attack the base. |

### MT-6-301 — An offered place

| | |
|---|---|
| Scenario | New default campaign; `the_wreck` |
| Preconditions | App 0.22.148; a mod for `default` with the example of [Offering a mission](../../modding/offers.md) named here, `chance: 100%`, without `ready:` and `months:`. |
| Steps | 1. Let time run until the alert. 2. Send no one for six days. 3. In a new game, send a squadron. |
| Expected | The mark stands at a star with a science station and is known at once. 2: it goes and does not come again. 3: the battle is that of the mission. |

### MT-6-302 — An offered message: declined, lost, won

| | |
|---|---|
| Scenario | New default campaign, two battles won; `distress_call` |
| Preconditions | App 0.22.148; a mod for `default` with the example of [Offering a mission](../../modding/offers.md) named here, `chance: 100%`, without `ready:` and `months:`. |
| Steps | 1. Decline it. 2. Save while it is offered the next time, and load. 3. Fly and lose. 4. Fly and win. |
| Expected | The card comes first, then the question. It comes again at least 12 days after 1 and 3, never after 4. After loading it is asked again. It never comes while no craft is ready. |

### MT-6-303 — An offered chapter in the story

| | |
|---|---|
| Scenario | New default campaign, `--chapter 2`; `interlude` |
| Preconditions | App 0.22.148; a mod for `default` with the example of [Offering a mission](../../modding/offers.md) named here, `chance: 100%`, without `ready:` and `months:`. |
| Steps | 1. Play on after chapter 2. 2. Lose it, wait. 3. Win it. |
| Expected | Its card comes after chapter 2 and before chapter 3. Lost, it comes again after three days, and the story waits. Won, chapter 3 follows. |

### MT-6-304 — A mod with offers in an old game

| | |
|---|---|
| Scenario | A default campaign saved after chapter 3 without the mod; `interlude` and `distress_call` |
| Preconditions | App 0.22.148; a mod for `default` with the example of [Offering a mission](../../modding/offers.md) named here, `chance: 100%`, without `ready:` and `months:`. |
| Steps | 1. Add the mod, load the game and play on. 2. Save, remove the mod, load. |
| Expected | 1: the game loads; the interlude comes next, chapters 1 to 3 are not told again, and the call comes. 2: the game loads and goes on without them. |

### MT-6-305 — Mission editor campaign: each way of offering

| | |
|---|---|
| Scenario | *Options* > **Mods** > **Edit missions** > `defend_station` > **Campaign** |
| Preconditions | A mod of your own for `default`; a build with the Campaign page. |
| Steps | 1. Choose each way at the left in turn. 2. For **An enemy crosses the map**, set a value in every row. 3. **Save**, leave, open the mission again. 4. **Undo** and **Redo**. 5. **Not offered**, **Change**, **Save**. |
| Expected | 1: each shows its own rows; the summary follows. 3: the values are as set, comments in the file are kept and grey values are not in it. 4: one step for each change. 5: the file has no `offer:`. |

### MT-6-306 — Mission editor campaign: another way asks first

| | |
|---|---|
| Scenario | *Options* > **Mods** > **Edit missions** > `defend_station` > **Campaign** |
| Preconditions | A mod of your own for `default`; a build with the Campaign page. The mission is offered as a contact with a speed, jumps and a chance set. |
| Steps | 1. Choose **A message**. 2. **Keep**. 3. Choose it again, **Change**. 4. **Undo**. |
| Expected | 1: the values that would be lost are listed. 2: nothing changes. 3: the chance stays, speed and jumps are gone. 4: all are back. |

### MT-6-307 — Mission editor campaign: typing and keyboard

| | |
|---|---|
| Scenario | *Options* > **Mods** > **Edit missions** > `defend_station` > **Campaign** |
| Preconditions | A mod of your own for `default`; a build with the Campaign page. The mission is offered. |
| Steps | 1. Type `soon` into *Tried every* and press **Enter**. 2. **Esc**. 3. Type `35` into *Chance* and click another row without pressing Enter. 4. Do the whole page with arrows, Tab, Enter and Esc only. |
| Expected | 1: the box stays, the reason is shown. 2: the old value. 3: *35%* is taken, then the other row acts. 4: every button and box is reached; Esc closes a popup and does not leave the mission with it. |

### MT-6-308 — Mission editor campaign: named already, and long names

| | |
|---|---|
| Scenario | *Options* > **Mods** > **Edit missions** > `defend_station` > **Campaign** |
| Preconditions | A mod of your own for `default`; a build with the Campaign page. A mission that a raid or event of the campaign names; another with a very long name and alert text. |
| Steps | 1. Open the page for the first. 2. For the second, look at the page in a small and a large window, and hover over rows that are cut. |
| Expected | 1: the left panel says where it is named and that it comes up in both ways. 2: nothing overlaps; the line under the page shows the whole value. |

### MT-6-309 — Mission editor campaign: conditions, lists and the campaign

| | |
|---|---|
| Scenario | *Options* > **Mods** > **Edit missions** > `defend_station` > **Campaign** |
| Preconditions | A mod of your own for `default`; a build with the Campaign page. |
| Steps | 1. *Only if*: build `relation(…) > -10 and day > 5`; open it again. 2. Mark two topics in *Research done*. 3. Press **Suggest** and **Take these**. 4. Save and play a new campaign until it is offered. |
| Expected | 1: the questions are the campaign's and the condition opens as questions. 2: both are named. 3: the lines suggested are written. 4: the mission is offered as the summary says. |

### MT-6-310 — Curiosities that prisoners leave behind

| | |
|---|---|
| **Scenario** | `default` campaign with a brig and a Dominion prisoner |
| **Steps** | 1. In the Lab, talk to or question the prisoner. 2. Choose *Dominion capes* and finish it. 3. Read its page in the Archive. 4. Look at *Saucer propulsion*. |
| **Expected** | *New research possible: Dominion capes* appears after the first talk only. The cape turns on its stand, open at the front. Finishing it unlocks nothing and earns no score. *Saucer propulsion* shows a black drum with rings and a green half ball, not a Guard fighter. |

### MT-6-311 — Taking the charts off a stopped survey ship

| | |
|---|---|
| **Scenario** | `--mission survey_flight`; then the same with `--mission regents_message` |
| **Steps** | 1. Shoot the ship down to half its hull. 2. Press **R** so that one of its robots is the target. 3. Fly up to the ship, leave its range once, and come back. |
| **Expected** | A line in the upper middle says that it has stopped, how near to come and how far it is. Within 300 m it counts down four seconds, whatever the target; leaving starts it again. Then *The charts are ours*, and the mission is won. |

### MT-6-312 — Two topics at one base

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A base with two working laboratories and two open topics. |
| **Steps** | LAB: choose a topic, RESEARCH; choose another, RESEARCH. Press the arrows and the red key on the rows. Let time pass. |
| **Expected** | Two rows, one laboratory each, with their times. A third topic is refused with a message. After stopping one, the other has both laboratories and half the time left. Hover help names each key. |

### MT-6-313 — What a prisoner said

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A brig, a mind scanner and a prisoner. |
| **Steps** | Question the prisoner and wait. Read the box, then press *New research*. |
| **Expected** | The title *From the laboratory* is one line inside its frame. The Archive behind it shows what the prisoner said, or is not opened if it was nothing new; never the Comet. |

### MT-6-314 — Damage and missiles after an ambush

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A squadron with missiles on its way to a contact, ambushed (`ambushes.chance` can be raised in a mod). |
| **Steps** | Fire missiles, take hull damage, win. Fly on to the contact and fight. |
| **Expected** | The same hull, damaged systems and missiles as after the ambush; full shields. Wingmen fired few missiles in the ambush. At home the racks are full and the damage goes within two days. |

### MT-6-315 — An engine lost in an ambush

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | As MT-6-314, with a wingman (or the player) whose engine is destroyed. |
| **Steps** | Win the ambush. |
| **Expected** | A message says that the craft is being towed home. The others fly on under the next leader. The towed craft takes no orders, and cannot be launched until it is half repaired (*Engine out*). |

### MT-6-316 — Selling a prisoner

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A prisoner in the brig. |
| **Steps** | MARKET, *Sell*: sell the prisoner. Look at the companies' standing before and after. |
| **Expected** | The price is several times that of a blaster. Every company thinks less of the Guard, the pirates a little more. About one time in three a message about a fruit basket appears. |

### MT-6-317 — Shot down with the trigger held

| | |
|---|---|
| **Scenario** | Campaign `default`, any battle, a joystick or gamepad |
| **Preconditions** | Enemies strong enough to shoot the player down. |
| **Steps** | Keep firing until the craft is destroyed, and go on pressing the trigger. |
| **Expected** | *YOUR CRAFT WAS DESTROYED*, then the campaign's debriefing. The battle does not start again. |

### MT-6-318 — The humming ring defends its scholars

| | |
|---|---|
| **Scenario** | `--mission strange_ring`, Cadet and Ranger |
| **Preconditions** | A Meteor or Comet with two wingmen. |
| **Steps** | Fly to a research ship. Hurt it without destroying it. Do the same to the second and the third, then stop all three. |
| **Expected** | Robots come from beside the ship, and mines close to it fire. Saucers come when the first ship is below 90 % of its hull, two frigates after the second, the carrier after the third, in that order. A fourth research ship comes with the carrier and stays near her, and a wingman says so. The mission is won only once all four ships are out of action. |

### MT-6-319 — A corporation that refuses to sell

| | |
|---|---|
| **Scenario** | Strategy screen, `default`, app 0.22.152 or later |
| **Preconditions** | A save in which Vulcan Armaments' standing is edited to −85 (`story: standing: vulcan`), with a workshop job that needs a ray emitter. |
| **Steps** | 1. Let an hour pass. 2. Open *Market* > *Buy* and select a blaster. 3. Try to buy one. 4. Read the waiting job in *Works*. 5. Win battles until the standing is above −80. |
| **Expected** | 1: one message that Vulcan sells you nothing. 2: the price column says *UNAVAILABLE*, and the text below names Vulcan. 3: refused, no money gone. 4: *unavailable: Vulcan Armaments refuses to sell to you*. 5: one message that it deals with you again; the price is back, dearer than usual. |

### MT-6-320 — Pirates who like you

| | |
|---|---|
| **Scenario** | Strategy screen, `default` |
| **Preconditions** | The raiders' standing at 70 or more (sell prisoners, or edit a save). |
| **Steps** | Play two months. Fly at least one battle with Black Comet hot-rods. |
| **Expected** | Fewer Black Comet raids than usual, but some. Their hot-rods are red on the radar and shoot at you; their contacts still set off the alert. The standing falls by 3 a month. |

### MT-6-321 — Help against the Dominion

| | |
|---|---|
| **Scenario** | Strategy screen, `default` |
| **Preconditions** | The raiders' standing at 60 or more. For a quick test a mod with `relations: {allies: {raiders: {chance: 100%}}}`. |
| **Steps** | Fly an interception of Dominion saucers and wait about a minute. |
| **Expected** | Two to four hot-rods jump in, shown as friends, with a radio line and the pirate's face. They fight the saucers and not you. The briefing did not mention them. None come in a battle with Black Comet enemies. |

### MT-6-322 — An invitation to a raid

| | |
|---|---|
| **Scenario** | Strategy screen, `default` |
| **Preconditions** | The raiders' standing at 60 or more; a craft ready. For a quick test a mod with `invites: {raiders: {chance: 100%}}`. |
| **Steps** | 1. Run the clock until the invitation comes. 2. Press Esc. 3. Save, load. 4. *Fly with them*, then leave the launch dialog. 5. Go again, and leave from the briefing. 6. Refuse. |
| **Expected** | 1: the clock stops; the text names a company, a target and a system that exist, and what each answer does to your reputations. 2: nothing happens. 3: the question is there again. 4 and 5: back to the question, no reputation changed. 6: only the raiders' standing falls, by 10. |

### MT-6-323 — Flying the raid

| | |
|---|---|
| **Scenario** | As MT-6-322; also `--mission joint_site` and `--mission joint_freighters` |
| **Preconditions** | Two or three craft. Note the Senate's stipend, the victim's stock (*Supply* > *Companies*) and all reputations. |
| **Steps** | 1. Accept and win, once against a site and once against freighters. 2. Read the debriefing. 3. In another campaign accept and leave the battle. |
| **Expected** | 1: the hot-rods are friends, company rockets and guns are enemies; the site has the look of the works really there. 2: your half of the loot, sent to your base, and money; the victim's stock is lower, or its freighter gone; the raiders' standing up by 10, the victim's down by 25, all others down by 12; the next stipend is about $136,000 less, and the text says so. 3: the same standings and stipend, no loot. |
### MT-6-324 — The relations report

| | |
|---|---|
| **Scenario** | Campaign `default`, a new campaign and one several months old |
| **Preconditions** | None. |
| **Steps** | REPORTS, RELATIONS. Click COMPANIES, then FACTIONS. Click several rows. Use the arrows beside *TO DATE*. Sell a prisoner or win a battle for a company and look again after a week. Save, load and look again. |
| **Expected** | Four or five factions and five companies by name, each with a line of its own colour from 0 to 100 %, dashed lines at 10 % and 80 %. The chosen row's line is thicker and on top. The arrows end the graph at the month named. The Dominion is absent before chapter 1 is won. The record is as it was after loading; a save from before this version starts it at the load. No text overlaps or is cut off. |

### MT-6-325 — Building a new base

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | At least $1,800,000. |
| **Steps** | 1. BASES, NEW BASE. 2. Click empty space, your own base's star, and a star outside the disc. 3. Click a star in the disc and answer No. 4. Click it again and answer Yes. |
| **Expected** | 1: the stars that can take a base have a green ring. 2: the box says why not, and names the radar range for a star out of it; stars by your probes are ringed too; you can go on choosing. 3: the question names the star, the price and the days; after No you can choose again. 4: the money is paid, the disc goes away and the base is on the map and in the list, under construction. |

### MT-6-326 — Each pilot has their own kills

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | Two or three craft with pilots. Note everyone's kills and missions (*Hangar* > *Crew*). |
| **Steps** | 1. Fly an interception; let a wingman shoot some enemies down. 2. Fly a chapter or an escort. 3. Lose a wingman who had shot something down. |
| **Expected** | Everyone's missions go up by one in each battle. Kills go to whoever shot, also for the one who was lost, if they lived. What a station, a collision or an ally destroyed counts for nobody. |

### MT-6-327 — A module is built only after a question

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | Money for a module, and a free attachment point. |
| **Steps** | 1. BASES, choose a module, click a free point on the base. 2. Answer No. 3. Click again and answer Yes. 4. Click a point where it does not fit. |
| **Expected** | 1: the question names the module, the base, the price and the days. 2: nothing is built or paid. 3: it is built on that point. 4: refused at once, without a question. |

### MT-6-328 — Guns, shields or speed

| | |
|---|---|
| **Scenario** | `duel-hotrod`, campaign `default`, once with Simple and once with Realistic physics |
| **Preconditions** | Full throttle. |
| **Steps** | 1. Note the speed. 2. Shields and beams to A (F9, F10). 3. Both to E. 4. Back to C. |
| **Expected** | The message line and the power panel give the engines 100 %, 33 % and 67 %; the top speed is about 130 %, 70 % and 100 % of the first. The craft feels livelier at A and heavy at E. |

### MT-6-329 — The X-COM dials

| | |
|---|---|
| **Scenario** | `flight-test`, campaign `interceptor`, with each of the three hulls |
| **Preconditions** | Original data. |
| **Steps** | 1. F9 and F10 through all settings, watching the four dials and the speed. 2. The same with Simple physics. |
| **Expected** | Dials 1 and 2 go from the left stop (A) to the right (E). Dials 3 and 4 go the other way, from full to a third. With more on guns and shields the craft gets slower in both kinds of physics. |

### MT-6-330 — The workshops get their parts

| | |
|---|---|
| **Scenario** | Default campaign with a workshop |
| **Preconditions** | The companies have no ray emitters left (Companies page). |
| **Steps** | 1. Order six blasters. 2. Let an hour pass. 3. Read the job on the Works screen. |
| **Expected** | The log says how many emitters come from Earth and what they cost. The job says they are on the way and for how long. After five days the workshop works without a break. |

### MT-6-331 — Raw materials on the market

| | |
|---|---|
| **Scenario** | Default campaign |
| **Preconditions** | None. |
| **Steps** | 1. Market, Buy, *Supplies*: order iron and gold. 2. Sell: sell some of the iron the base started with. 3. With two bases: Send some. |
| **Expected** | Each has a price, a picture in the Archive and a seller. The iron from the start is in the Sell list. Its price falls when much is sold. |

### MT-6-350 — A hit is felt

| | |
|---|---|
| **Scenario** | `cockpit-damage`, then any campaign battle |
| **Preconditions** | Cockpit view, sound on. |
| **Steps** | 1. Let a hot rod shoot at you with the shields up. 2. Let the shields go down. 3. Take a missile. |
| **Expected** | Each hit is heard, shakes the view, puts static on the screens and lights the edge on its side: blue on shields, red after that. A missile is much stronger than a ray. You can still aim, and nothing flickers fast. |

### MT-6-351 — The cockpit breaks

| | |
|---|---|
| **Scenario** | `cockpit-damage` (it starts with 42 % of the hull) |
| **Preconditions** | Cockpit view. |
| **Steps** | 1. Look at the instruments. 2. Lose more hull. 3. In a campaign, fly the same craft again before and after its repair. |
| **Expected** | Screens are cracked but can be read; one dial is dark. More go dark one after another, the forward radar last. Messages always show. The damage is there again in the next battle and gone after the repair. |

### MT-6-352 — X-COM's own cockpit damage

| | |
|---|---|
| **Scenario** | Campaign `interceptor`: `cockpit-damage`, with each of the three craft; then `systems-trial` |
| **Preconditions** | The original's data; cockpit view. |
| **Steps** | 1. Look at each cockpit in the first scenario. 2. In the second, let the enemies hit you until systems are damaged. |
| **Expected** | 1: smashed instruments lie exactly over the painted ones; the speedometer's needle and one dial run wild; the centre screen can be read now and then. 2: the part of the ship display that is hit flashes; instruments fail as systems are struck, and those of the engine, the shields and the sensors recover when that system is repaired. |

### MT-6-332 — The pirates get better

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A campaign in the third month or later, with heat rays researched and fitted. |
| **Steps** | 1. Meet the Black Comet three or four times and win without a loss. 2. Compare each briefing with the battle. |
| **Expected** | Works rods turn up among the hot-rods, more of them after easy victories, and later Magpies. The briefing shows the very craft that come. The first of each brings a message and an Archive page under *Powers of the void*. |

### MT-6-333 — A lost battle makes it easier

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | As MT-6-332, with Works rods in most battles. |
| **Steps** | 1. Lose two battles, or a craft in each. 2. Meet the Black Comet again. |
| **Expected** | Fewer of the new craft come than before. |

### MT-6-334 — The Bad Debt

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A late campaign (Thunderbolt, disintegrators, force fields). |
| **Steps** | 1. Meet the Black Comet until the Bad Debt leads a band. 2. Shoot her down to less than half her hull. 3. In a later battle, destroy her, and meet the Black Comet several times more. |
| **Expected** | 1: one at most in a battle; her message appears. 2: she makes for the jump point and leaves if nobody stops her. 3: she never comes again; the debriefing has a line for her. |

### MT-6-335 — Monocle and Marshal saucers

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A campaign in which the Dominion is back and has had some easy defeats. |
| **Steps** | 1. Meet a Monocle saucer: fly straight at it, then weave. 2. Meet a Marshal saucer: attack it from the front, then from behind. |
| **Expected** | 1: its ray reaches you beyond 3 km; it hits a straight course and seldom a weaving one; it turns away when you are near. 2: rockets come from far off and two green rays in front; from behind nothing. |

### MT-6-336 — The look of the new craft

| | |
|---|---|
| **Scenario** | — |
| **Preconditions** | Model viewer: `--model tuned_rod`, and so on for `magpie`, `bad_debt`, `monocle_saucer`, `marshal_saucer`, `screened_sentinel`. |
| **Steps** | 1. Turn each round. 2. Press D through its damaged looks. 3. In a battle, look at each from 1 km and shoot it to pieces. |
| **Expected** | Each has a shape of its own that can be told from the hot-rod, the raider and the robot at a distance. Scorched and burnt hulls (the Bad Debt has none). The wreckage is its own. |

### MT-6-337 — Skipping a battle is no way round it

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | As MT-6-332. |
| **Steps** | 1. Auto-resolve several battles with the Black Comet at good odds. 2. Fly the next one. |
| **Expected** | The rating rises as if they had been flown: better craft come. The odds shown fall as they do. |

### MT-6-360 — Send between any two places

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A campaign with a base, a finished mine and a manufacturing center at other stars, all on the chart. |
| **Steps** | 1. Open *Market > Send*. 2. Click *From* and *To* through all places, then *Swap*. 3. Click *By*. 4. Choose goods and send them. |
| **Expected** | The list shows the store of *From*. Distance, arrival and cost follow each choice. The goods leave the store, stand in *Transit*, and arrive when it said. |

### MT-6-361 — An own supply ship

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A campaign with a base, a finished mine and a manufacturing center at other stars, all on the chart. Cosmium in the mine's store. |
| **Steps** | 1. With *From* at the mine, buy a supply ship in *Transit*. 2. Wait three days. 3. Send iron from there to the base and watch the map. 4. Sell the ship once it is home. |
| **Expected** | $250,000 paid. The trip costs cosmium and no money. The ship flies back empty and is ready again; selling brings half. |

### MT-6-362 — Without cosmium

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A campaign with a base, a finished mine and a manufacturing center at other stars, all on the chart. A supply ship at the base, no cosmium anywhere. |
| **Steps** | 1. Set *From* to the base. 2. Set *By* to *Our own ship*. |
| **Expected** | 1: a hired ship is offered, with the remark that there is no fuel. 2: the reason stands in place of the price. |

### MT-6-363 — The switch for hiring

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A campaign with a base, a finished mine and a manufacturing center at other stars, all on the chart. No supply ship. |
| **Steps** | 1. Order a rocket whose parts lie at another base of yours. 2. While they wait for more (*Transit*), switch hiring off on the Supply list. 3. Wait two days. 4. Switch it on again. 5. Switch it off and order another. |
| **Expected** | 3: the order waits and says that there is no ship. 4: it leaves. 5: the parts are bought. |

### MT-6-364 — Parts come by themselves

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A campaign with a base, a finished mine and a manufacturing center at other stars, all on the chart. |
| **Steps** | 1. Order rockets in a workshop. 2. Follow *Transit* until they are built. |
| **Expected** | Parts come from your own places or are bought, whichever arrives first. Small loads for the same way share a ship. |

### MT-6-365 — Cancel

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A campaign with a base, a finished mine and a manufacturing center at other stars, all on the chart. |
| **Steps** | 1. Send goods with no idle ship and *By* at *Our own ship*. 2. Cancel them in *Transit*. |
| **Expected** | They are back in the store. What a ship has loaded has no *Cancel*. |

### MT-6-366 — A supply ship under attack

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A supply ship with cargo on its way, raiders on the map. |
| **Steps** | 1. Wait until it is ambushed. 2. Fly the escort and lose it; repeat and win. |
| **Expected** | The notice names our supply ship. Lost: ship and cargo are gone and the next transfer is offered a hired one. Won: the cargo arrives. |

### MT-6-380 — The Battle of Gateway, from the start

| | |
|---|---|
| **Scenario** | `--mission battle_of_gateway` |
| **Preconditions** | A Meteor or Thunderbolt, two wingmen, Cadet and Ranger. |
| **Steps** | 1. Read the briefing. 2. Fly to the station and fight what comes. 3. Listen to the radio. |
| **Expected** | Fleet out of hyperspace within 15 s; the first shuttles at 20 s; the ring at 1:00 at a jump point, announced as charging; 20 s after it, at 1:20, five pirate rods of five kinds through the fleet's point, and soon three pirate boats that go to the quays. One of each kind of saucer, both robots, a dreadnought beside the carrier and frigates. Neither briefing nor radio says that the station cannot be saved, and the ring and the friends are not in the briefing's picture. Enough to do, but not everybody is after you. |

### MT-6-381 — The ring charges

| | |
|---|---|
| **Scenario** | `--mission battle_of_gateway` |
| **Preconditions** | As MT-6-380. |
| **Steps** | 1. Fly to the ring at 1:00 and look at its mouth from in front, behind and the side. 2. Fly through it. 3. Shoot at it. |
| **Expected** | 1:10 to 2:00 it burns, 2:00 to 3:30 blue arcs jump about, in the last seconds a green light gathers and stays until the shot. Flat, see-through, the same from both sides; nothing stops you but the star and its needles. Shields fall as you shoot; the hull stays above 80 %. |

### MT-6-382 — The shot

| | |
|---|---|
| **Scenario** | `--mission battle_of_gateway` |
| **Preconditions** | As MT-6-380; sound on. |
| **Steps** | 1. Watch from a distance from 3:30 on. 2. Watch once from close to the station. |
| **Expected** | Senate rockets of three sizes and a Senate courier come at 3:00 and go for the big ships. The shot comes at the moment the gate closes, 3:30 to 3:45: a thick green beam from the middle of the ring, a sound to match, the station blows up a second and a half later. The ring is dark, arcs run over it, the target display says BROKEN. One radio line gives the new order. |

### MT-6-383 — The ring destroyed

| | |
|---|---|
| **Scenario** | `--mission battle_of_gateway` |
| **Preconditions** | After the shot. |
| **Steps** | 0. Before the shot, hit the ring with a rocket; again after it. 1. Target the ring, tell the wing to attack your target, and shoot. 2. Watch the fleet at half its hull. 3. Wait for the end. |
| **Expected** | Before the shot a rocket does not move the ring; after it each one sends it spinning, and it goes on. A Comet with two wingmen needs about half a minute of steady fire. At 50 % every Dominion craft makes for a jump point. When the ring and the fleet are gone the battle ends: MISSION FAILED, never a victory, and the debriefing tells of the ring's end, with its reward. |

### MT-6-384 — The shuttles

| | |
|---|---|
| **Scenario** | `--mission battle_of_gateway` |
| **Preconditions** | As MT-6-380. |
| **Steps** | 1. Follow a pair of shuttles. 2. Let a grappler take one. 3. Shoot a grappler off another. |
| **Expected** | Saucers with arrester rays stop them, grapplers tow them to a jump point. The debriefing says how many of the ten got away and pays for each. |

### MT-6-385 — Leaving Gateway early

| | |
|---|---|
| **Scenario** | `--mission battle_of_gateway` |
| **Preconditions** | — |
| **Steps** | 1. Jump out before the shot. 2. Again after it. 3. Get shot down before and after the ring is destroyed. |
| **Expected** | Every time words that fit what happened. |

### MT-6-386 — Chapter 15 in the campaign

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | The test beam has been flown; or Ctrl+D on the strategy screen, `gateway`, *Fire now* (`--chapter 15` does not get there: the Engine is lit first). |
| **Steps** | 1. Wait some days. 2. Fly the chapter and lose, as one must. 3. Play on for a month. |
| **Expected** | The card says Chapter 15. It is not offered again. No more Dominion research ships round a ring. The finale is Chapter 16 and comes as before. |

### MT-6-387 — Pirates who are enemies elsewhere

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | The Black Comet hostile. |
| **Steps** | 1. Fly chapter 15 to 0:30. 2. Target a pirate. 3. Meet pirates in a later battle. |
| **Expected** | Friends at Gateway, on the radar too; enemies again afterwards. |

### MT-6-388 — A superweapon for a mod

| | |
|---|---|
| **Scenario** | A pack of your own |
| **Preconditions** | Give any class a `superweapon:` ([Modding](../../modding/reference.md#superweapons)) and a mission a role that uses it. |
| **Steps** | 1. `--check`. 2. Fly it. 3. Open the mission in the mission editor. |
| **Expected** | It fires as written, with your colours and times. The editor shows *Superweapon at* and *Hull holds at* and keeps every key. |

### MT-6-389 — The frontier without Earth

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A copy of a late save; Ctrl+D, `gateway`, *Fire now*, and fly, lose or decline the battle. |
| **Steps** | 1. Look at the old Gateway system on the map and in the Archive. 2. Open *Market > Buy*. 3. Order a rocket in a workshop. 4. Race on for two months. 5. Save and load. |
| **Expected** | 1: *Gateway Wreck*, no gate; a page *The Fall of Gateway* in place of the station's. 2: nothing is offered from Earth; what no company has reads UNAVAILABLE. 3: parts come from the region or the job waits. 4: Meridian and Faraday have factories here, somebody digs dilithium, and everything is on sale again from time to time; no colony ship comes; the Senate pays less. 5: all as before. |

### MT-6-390 — The pirates' craft

| | |
|---|---|
| **Scenario** | Campaign `default`; `--mission pirate_siege`, `--mission pirate_ambush`, `--mission voyage_pirates` |
| **Preconditions** | None |
| **Steps** | 1. In each battle look at the pirates from close by, with the target view on. 2. In `pirate_siege` let the Charabanc dock and leave. 3. Fly it again and shoot the Charabanc down. 4. In `pirate_ambush` (fly it again if no Landlady comes) stop the Landlady. 5. After a pirate battle in a campaign open the Archive. |
| **Expected** | 1: the Patchwork is made of plates of several colours with a red fin; the Landlady is a hauler in flames with a chromed drill; the radar names them. 2: the radio tells of both, and the battle ends once all pirates are gone. 3, 4: won, and nothing was taken. 5: a page for each craft met. |

### MT-6-391 — The gate of Gateway

| | |
|---|---|
| **Scenario** | `--mission battle_of_gateway`; Archive, *Gateway Station* |
| **Preconditions** | Sound on; once defending the gate rings well, once leaving them alone. |
| **Steps** | 1. Fly round the station and through its gate; shoot through the funnel at something behind it. 2. Target each of the three rings. 3. Watch what the fleet shoots at. 4. Stay until the gate closes. 5. Open the Archive page. |
| **Expected** | 1: a hoop with twelve coil houses, three rings, a violet swirling funnel through them, the station with fins and rings in white, navy and gold below; nothing stops you or your shots but steel. 2, 3: the saucers, robots and big ships go for the rings; their shots hit steel and do not vanish through the middle. 4: with the outer ring gone (1:40 to 2:10) the funnel throws blue sparks, with the middle one (2:35 to 3:00) it burns, with the last (3:30 to 3:45) it is sucked in under a huge flare with a deep blow, and the big ring fires at once. The radio hopes to the end. 5: the whole station, not the bare hoop. |

### MT-6-392 — Repairs take days

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A rocket that came home with half its hull. |
| **Steps** | 1. Open the base's hangar and the launch list. 2. Let a day pass, then two more. |
| **Expected** | The hangar says *hull 50%, 2 d*, the launch list *50 %, 2 d*; the hull grows by a quarter of the whole a day, and afterwards the rocket is shown as whole. |

### MT-6-393 — A grappler at work

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A Guard grappler in the base, a rocket with magnet rays. |
| **Steps** | 1. Open the launch dialog for a raid with several saucers. 2. Launch with the grappler chosen. 3. Disable one saucer and keep the others busy. |
| **Expected** | The list shows the grappler with its own crew, CHOSEN counts it apart (*2 of 4 + 1*). Soon after the saucer stops, a jump point opens where you came in and the grappler comes out, takes the saucer in tow and jumps. It does not come again. The debriefing lists what was taken. |

### MT-6-394 — Saucers that have had enough

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A rocket with magnet rays, no grapplers. |
| **Steps** | 1. Disable a saucer and leave it for six minutes while another still fights. 2. Disable it again and wait. 3. Disable it a third time. |
| **Expected** | It gets going after four to six minutes. The second time it runs for a jump point or its carrier. The third time it blows up. |

### MT-6-395 — How many come home

| | |
|---|---|
| **Scenario** | Campaign `default` |
| **Preconditions** | A rocket without a tractor beam. |
| **Steps** | 1. Win a battle by disabling every saucer, with magnet rays. 2. Do it again with a grappler, then with a tractor beam fitted. |
| **Expected** | One craft is captured; with each grappler or tractor beam one more. With broken engines one in four blows up instead. |

### MT-6-396 — A disabled saucer comes down on the colony

| | |
|---|---|
| **Scenario** | Mission `colony_defence` (`--mission colony_defence`), Cadet, magnet rays |
| **Preconditions** | App 0.22.167 or later, default campaign |
| **Steps** | 1. Disable a saucer over the colony, so that it falls on a building or on the ground. 2. Listen for half a minute. 3. Do it again with a saucer flying fast and high. |
| **Expected** | It falls the way it was going. It is heard to hit once or a few times, never as a continuous hammering. A hard impact destroys it in an explosion; after a soft one it lies still, badly damaged. |

### MT-6-397 — Disabled craft drift

| | |
|---|---|
| **Scenario** | Any battle in space with saucers, magnet rays |
| **Preconditions** | App 0.22.167 or later, default campaign |
| **Steps** | 1. With simple physics, disable a saucer at full speed and watch it. 2. Do the same with realistic physics. |
| **Expected** | 1. It goes on the same way, still turning, and slows to a stop in about half a minute. 2. It goes on for ever. Wingmen get out of its way. |

### MT-6-398 — A crash without shields

| | |
|---|---|
| **Scenario** | Any battle with a station |
| **Preconditions** | App 0.22.167 or later, default campaign |
| **Steps** | 1. Touch the station at about 30 m/s with full shields. 2. Put all power in the guns until the shields are down, and do it again. 3. Ram it at full speed. |
| **Expected** | 1. The shield drops by a fifth. 2. The craft loses a good part of its armour and hull, and systems break. 3. It is destroyed. |

### MT-6-399 — The Archive by owner

| | |
|---|---|
| **Scenario** | Campaign › Archive |
| **Preconditions** | App 0.22.168 or later, default campaign |
| **Steps** | 1. Turn through all headings with the arrows. 2. Open a gun, a shield, a motor and a craft. 3. Open Regent Vexor under *Powers of the void*. |
| **Expected** | 1. Guard, Dominion, pirates, visitors and commercial craft have headings of their own. 2. Each text begins with figures. 3. A hat, a coat and a cape with nobody in them, and a monocle in the air. |

### MT-6-400 — The power report

| | |
|---|---|
| **Scenario** | Campaign › Hangar |
| **Preconditions** | App 0.22.168 or later, default campaign |
| **Steps** | 1. Choose a craft and fit one gun after another. 2. Do the same with the largest guns in store. 3. Scroll the report. 4. Open CREW and FITS. |
| **Expected** | 1. The report changes with every gun. 2. The first line goes from AMPLE towards OVERTAXED. 3. The last line is about the engines. 4. The report is not there. |

### MT-6-401 — The nerve ray

| | |
|---|---|
| **Scenario** | Any battle in a craft with two nerve rays |
| **Preconditions** | App 0.22.168 or later, default campaign |
| **Steps** | 1. Hold the trigger and turn hard. 2. Let go and keep turning. |
| **Expected** | 1. The craft turns more and more slowly, to about half. 2. Within two seconds it turns as usual. |

### MT-6-402 — A module being built

| | |
|---|---|
| **Scenario** | Campaign › Bases |
| **Preconditions** | App 0.22.168 or later, default campaign |
| **Steps** | 1. Order a module. 2. Let days go by and look again. |
| **Expected** | 1. A blue wire frame stands at its place. 2. It turns solid from the top down and is whole on the day it is finished. |

### MT-6-403 — A base being built

| | |
|---|---|
| **Scenario** | Campaign › Bases |
| **Preconditions** | App 0.22.168 or later, default campaign |
| **Steps** | 1. Order a new base. 2. Look at it after one and after two weeks. |
| **Expected** | The whole station is a wire frame that turns solid, and its modules with it. It is whole on the day it opens. |

### MT-6-404 — Disabled raiders at the base

| | |
|---|---|
| **Scenario** | Campaign, a saucer raid on a base |
| **Preconditions** | App 0.22.169 or later, default campaign, no grapplers, magnet rays |
| **Steps** | 1. Disable two or more saucers. 2. Win the battle. |
| **Expected** | The debriefing lists the parts and pilots of every saucer that was adrift. |

### MT-6-420 — A Dominion frigate adrift

| | |
|---|---|
| **Scenario** | `--mission hulk_frigate` |
| **Preconditions** | App 0.22.170 or later, default campaign |
| **Steps** | 1. Clear mines on the way to the frigate. 2. Cover the rescue transport until it has docked. 3. Follow the frigate to the jump point. |
| **Expected** | Mines, robots and a leaving shuttle at the start. The radio tells who has her. Once repaired she flies off under Guard colours, and the mission is won. |

### MT-6-421 — Three sides and a friend

| | |
|---|---|
| **Scenario** | `--mission hulk_carrier_pirates`, then `--mission hulk_carrier_helped` |
| **Preconditions** | App 0.22.170 or later, default campaign |
| **Steps** | 1. Look at the colours of the pirates on the radar in both. 2. Let the pirates dock in the first. |
| **Expected** | Hostile in the first, and the radio says when they have her. Friends in the second, and they attack the Dominion's craft. |

### MT-6-422 — Escape pods

| | |
|---|---|
| **Scenario** | `--mission hulk_own` |
| **Preconditions** | App 0.22.170 or later, default campaign |
| **Steps** | 1. Shoot nobody and let the Guard's crews be lost. 2. Cover the pods. |
| **Expected** | The ship's captain gives her up, pods fly to the jump point, and she blows up after 100 s. The debriefing counts the pods that got away. |

### MT-6-423 — A ship left adrift in the campaign

| | |
|---|---|
| **Scenario** | A campaign battle with a Dominion frigate |
| **Preconditions** | App 0.22.170 or later, default campaign |
| **Steps** | 1. Shoot out her engines with disabling weapons and win. 2. Look at the map. 3. Send a squadron, once with a rescue transport ready at the base and once without. 4. Win her. |
| **Expected** | A marker where the battle was, with her hull and the days left. The transport flies along if there is one, else shuttles come. She is then listed under FLEET with her hull, and can be sent about. |

### MT-6-424 — An own ship adrift

| | |
|---|---|
| **Scenario** | A campaign with a Guard frigate on escort duty |
| **Preconditions** | App 0.22.170 or later, default campaign |
| **Steps** | 1. Have her engines shot out in a battle. 2. Try to send her to another system. 3. Wait four days. |
| **Expected** | She is refused with the reason. After four days she has been towed away, and a notice says so. |

### MT-6-425 — Gateway, the second act

| | |
|---|---|
| **Scenario** | `--mission battle_of_gateway` |
| **Preconditions** | App 0.22.171 or later, default campaign |
| **Steps** | 1. Watch the humming ring from its arrival at 1:00 until it fires. 2. Watch the pirates at 1:20. 3. Be near the gate at 3:00. |
| **Expected** | The ring comes on steadily and is a mile from the station when it fires, with robots around it. Two pirate frigates and the rockets attack the carrier. Two Senate rockets and then the Senate's carrier come out of the gate, clear of its rings. |

### MT-6-426 — Cues

| | |
|---|---|
| **Scenario** | Any mission with wingmen and reinforcements; `--mission joint_freighters` |
| **Preconditions** | App 0.22.171 or later, default campaign |
| **Steps** | 1. Let reinforcements arrive. 2. Shoot an enemy down. 3. Let a wingman be lost. 4. Fly against pirates. |
| **Expected** | One short cue for each group that arrives, a very short one for your own kills, a dramatic one for the wingman; the music steps back meanwhile. Against pirates a shanty plays. |

### MT-6-427 — Going on in a wingman's craft

| | |
|---|---|
| **Scenario** | `--mission battle_of_gateway`, and a campaign battle with craft of two classes |
| **Preconditions** | App 0.22.171 or later, default campaign |
| **Steps** | 1. Be shot down with wingmen left. 2. Fly on, and win. 3. Look at the squadron afterwards. |
| **Expected** | After 3.5 s you have the next craft: its cockpit, instruments and equipment. In the campaign your first craft is lost and the one you ended in comes home. A joystick's throttle works at once. |

### MT-6-428 — Who calls

| | |
|---|---|
| **Scenario** | `--mission battle_of_gateway` |
| **Preconditions** | App 0.22.171 or later, default campaign |
| **Steps** | 1. Watch the MFD and the words as the pirates, the Senate and the freighters call. 2. Press Shift+M several times. |
| **Expected** | Pirates amber with a bandana and an eye patch, the Senate blue, companies teal, the Dominion purple, the Guard green. The list has every message, ten to a page, in the same colours. |

### MT-6-429 — Robot sentinels

| | |
|---|---|
| **Scenario** | `duel-robot-sentinel` in the launcher |
| **Preconditions** | App 0.22.171 or later, default campaign |
| **Steps** | 1. Hit one with a seeker. 2. Race another. |
| **Expected** | One missile destroys it. A Comet is faster than it is. |

### MT-6-430 — The Summit: the talks

| | |
|---|---|
| **Scenario** | `--mission the_summit` |
| **Preconditions** | App 0.22.172 or later, default campaign |
| **Steps** | 1. Look at the station from all sides. 2. Patrol until the fleet comes. 3. Watch who attacks whom. |
| **Expected** | The station is a building of its own, with six shuttles at its quays. The fleet comes out at 0:45. The Senate's big ships fight their opposite numbers and the pirates the dreadnought; there are enough saucers left for the Guard. |

### MT-6-431 — The Summit: the shuttles leave

| | |
|---|---|
| **Scenario** | `--mission the_summit` |
| **Preconditions** | App 0.22.172 or later, default campaign |
| **Steps** | 1. Hold out until 5:00. 2. Shoot the grapplers. 3. See the last shuttle off. |
| **Expected** | The shuttles cast off at 5:00 without touching the station or each other. A grappler goes for each, and there is time to stop it. The words on the screen say how to win. |

### MT-6-432 — The Summit: the visitors

| | |
|---|---|
| **Scenario** | `--mission the_summit`, twice |
| **Preconditions** | App 0.22.172 or later, default campaign |
| **Steps** | 1. At 3:00 look for the three strange ships and leave them alone. 2. The second time, shoot at one. |
| **Expected** | They pass at about a mile, hang there for half a minute and go at their leisure. The great wedge looks enormous. Shot at, all three turn on the Guard, and only on the Guard. |

### MT-6-433 — The Summit in the campaign

| | |
|---|---|
| **Scenario** | A campaign after the Battle of Gateway |
| **Preconditions** | App 0.22.172 or later, default campaign |
| **Steps** | 1. Before and after Gateway, open the star of Gateway. 2. Wait for chapter 16 and fly it. 3. Look at the next month's accounts. |
| **Expected** | Concordia is beside the fourth planet both times. Chapter 16 comes three to six days after the battle. Won, *Concordia levy* brings $150,000 a month, and chapter 17 can follow. |

### MT-6-434 — The pirates' pact

| | |
|---|---|
| **Scenario** | A campaign after the Battle of Gateway |
| **Preconditions** | App 0.22.172 or later, default campaign |
| **Steps** | 1. Read the message on the day of the battle. 2. Look at Reports > Relations. 3. Play on for two months. |
| **Expected** | The pirates stand at 100% and stay there. No pirate raid or ambush comes any more. Now and then hot-rods join a battle against the Dominion, on the Guard's side. |

### MT-6-435 — All In

| | |
|---|---|
| **Scenario** | `--mission all_in` |
| **Preconditions** | App 0.22.173 or later, default campaign |
| **Steps** | 1. Fly in with the fleet and help to bring the Citadel's shields down. 2. Watch the Regent's shuttle cross to his ship, and shoot at both. 3. Destroy the Citadel and the rest. |
| **Expected** | The three fleets fight side by side and keep getting fighters. The shuttle reaches the ship whatever you do; the pirates' grapplers come too late; ten seconds after docking both are gone. When the Citadel blows up the Regent speaks, with his own face on the screen: a monocle and no face. Then the debriefing, after the cutscene. |

### MT-6-436 — The Regent lives

| | |
|---|---|
| **Scenario** | `--no-original --campaign default --cutscene regent_escapes`; then the mission *All In*, won, in the campaign |
| **Preconditions** | App 0.22.173 or later, default campaign, sound on |
| **Steps** | 1. Watch the whole scene with the sound on. 2. Play it again and skip it with Esc. 3. Win *All In* and watch the scene; do it again and skip it. 4. Fly it once more and lose or leave. |
| **Expected** | The Regent's ship comes out of hyperspace and joins the Engine among capital ships and wings of saucers. The lens crackles green, the beam strikes, and the station and its five ships blow up in the same moment and go on burning. The captions can be read in time, and the music and the explosions fit. After *All In* the scene comes once, ahead of the debriefing; skipped or not, the result counts once. Lost or left, there is no scene. |

### MT-6-437 — Messages on the overhead screen

| | |
|---|---|
| **Scenario** | `--no-original --campaign default --mission all_in` |
| **Preconditions** | App 0.22.174 or later, default campaign, sound on |
| **Steps** | 1. Stay in the cockpit for the first minute and read every message. 2. Change targets while somebody speaks. 3. Look from outside (F2) during a message. 4. Press Shift+M. |
| **Expected** | Each message shows alone, with the speaker's face, the name under it and the words, in the colour of their side; the Regent's purple is easy to read. It stays ten seconds, or six when another waits. The face is on the MFD too. The new target is named on the dashboard strip and disturbs nothing. Outside, the same screen is a flat panel. |

### MT-6-438 — The overhead console in flight

| | |
|---|---|
| **Scenario** | Any battle of the default campaign, on your own screen |
| **Preconditions** | App 0.22.174 or later, Simple physics, then Realistic |
| **Steps** | 1. Fly, change weapons, link the guns, use the afterburner. 2. Look whether the console hides what you need to see. 3. Press Escape. 4. Repeat with Realistic physics, and over a planet. |
| **Expected** | Weapons, throttle and speed are under the screen, and nothing is left at the top left of the window. The console meets the canopy on your screen's shape. Escape says which physics is in use. The sideways drift shows only with Realistic, the height only over a planet. |

### MT-6-439 — A cracked screen

| | |
|---|---|
| **Scenario** | Scenario `cockpit-damage`, then a battle in which your hull fails |
| **Preconditions** | App 0.22.174 or later, default campaign |
| **Steps** | 1. Take damage and read a message. 2. Take more damage and read another. |
| **Expected** | The glass cracks in three steps like a broken phone's, with short bursts of interference. Every message can still be read. |

### MT-6-440 — The X-COM cockpit is unchanged

| | |
|---|---|
| **Scenario** | Any X-COM battle |
| **Preconditions** | App 0.22.174 or later, your own X-COM data |
| **Steps** | 1. Fly a battle with messages. |
| **Expected** | No console and no screen: messages and weapons are where they were. |

### MT-6-441 — The screen comes down for a message

| | |
|---|---|
| **Scenario** | `--no-original --campaign default --mission all_in` |
| **Preconditions** | App 0.22.175 or later, default campaign, sound on |
| **Steps** | 1. Stay in the cockpit for the first minute. 2. Look outside and back during a message and after it. 3. Pause while the screen moves. |
| **Expected** | At first only the weapons, throttle and speed hang from the top of the window. The screen slides down smoothly when somebody calls, stays while more messages wait, and goes up after the last. The letters stay on the console while it moves. Paused, it stops where it is. |

### MT-6-442 — The ECM, LOCK and BURN lamps

| | |
|---|---|
| **Scenario** | Any battle of the default campaign against craft with missiles, with an ECM unit fitted |
| **Preconditions** | App 0.22.176 or later, default campaign |
| **Steps** | 1. Use the afterburner until its energy runs out. 2. Switch the ECM on and off. 3. Let an enemy lock a missile on you and fire it. |
| **Expected** | BURN is bright red with bold white letters while the afterburner is on, flickers when the energy runs out, and is dark red with black letters otherwise. ECM is lit while the jammer runs. LOCK flashes while the enemy locks on, is steady once locked, and goes dark when the lock and the missile are gone. None of the three words is also in the throttle line. |

### MT-6-443 — The missile sign and the guns

| | |
|---|---|
| **Scenario** | Any battle of the default campaign against craft with missiles |
| **Preconditions** | App 0.22.176 or later, default campaign |
| **Steps** | 1. Let an enemy fire a missile at you. 2. Switch the gun link off and fire single shots. 3. Link the guns again. 4. Switch the tractor beam on, if you have one. 5. Lose a gun. |
| **Expected** | The missile in the left box is dim, blinks white on red while a missile is on its way and is dim again after it. Unlinked, one arrow is lit, and it changes sides with every shot. Linked, both are lit. With the tractor beam on both are dim, and a lost gun's arrow stays dim. |
