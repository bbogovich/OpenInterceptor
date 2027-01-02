# Implementation status

Updated as each stage progresses. Stage pages hold the detail; this page is the summary.

| Stage | Status | Notes |
|---|---|---|
| [0 Foundation](plan/stage-0-foundation.md) | **Done** | Repository, SpecItOut manifest, gate, docs site; every asset type for stages 1–2 decoded and verified |
| [1 Flight simulator](plan/stage-1-flight.md) | **Done** — signed off by the developer's playtest on 2026-11-10 (build 0.2.1) | See the checklist below |
| [2 Combat, objects and behaviours](plan/stage-2-combat.md) | **Complete** — app **0.3.0** (main `d7553f5`); deferred: XSPT explosions, model-set extras; manual passes outstanding | See [Stage 2 progress](#stage-2-progress) below |
| [3 Missions, environments and conditions](plan/stage-3-missions.md) | **Done** — app **0.18.0** (2026-11-20; main `55999cb`): terrain detail textures and scatter (3.5) and Tier 2 scripts (3.10, decision (c)); manual passes outstanding, C5 deferred. Earlier: part 1 in app 0.3.0; interlude feedback items F.1–F.5 in app **0.3.1**; console C1 in app **0.4.0**, a shader fix in **0.4.1** and the `resources/` layout in **0.4.2**; console C2 – C4 and C2b in **0.4.11 – 0.5.0** (C5 later); hazards in **0.5.1**; environments, atmospheric flight, terrain and the atmosphere HUD in **0.6.0**; ground installations in **0.6.1**; radio voices in **0.6.2**; the simulator in **0.6.3**; five default missions in **0.6.4**; all 26 `interceptor` mission types in **0.6.5**; playtest fixes (ground to the horizon, textured console target, AI collision avoidance) in **0.6.7**; the battle runs on after its result in **0.7.4**; the condition console in **0.16.5**; terrain detail and scatter and Tier 2 scripts in **0.18.0** | See [Stage 3 progress](#stage-3-progress) below |
| [4 Strategy layer](plan/stage-4-strategy.md) | **In progress** — MD1 formations in **0.6.6**; the campaign context in **0.6.7**; strategy data, the campaign runtime and saves in **0.7.0**; the default campaign's strategy layer and the strategy screen in **0.7.1**; fitting in **0.7.2**; lane travel in **0.7.3**; the `interceptor` strategy layer in **0.8.0**; testbed cheats in **0.8.1**; logistics in **0.9.0**; playtest changes (nebula, bulbous fighters, dreadnought) in **0.9.1**; flown supply-convoy battles in **0.9.2**; fitted shields and armour and `--balance` in **0.15.0**; the strategy screen rebuilt for the mouse in **0.16.0**; the issue-audit gaps in **0.16.1 – 0.16.14** (default shields and armour, logistics conditions and outcomes, construction strikes, `requires_any` and hidden topics, training, evaluations and the Reports list, base effects and dismantling, queue priorities and delivery losses, auto-resolve, save slots); fixes from the docs review in **0.16.15**; evaluation and plan texts as text keys in **0.18.1**; issue hygiene (Batch 4.0, 2026-11-20); bases and economy completeness (Batch 4.1: storage everywhere, wrecks and repair, dismantling a base, best-available templates, placement conditions) in **0.19.0**; logistics leftovers (Batch 4.2: cargo capacity, construction stages shown and standing in for the struck site, the survey battle and suitability, the logistics soak) in **0.20.0**. 4.1, 4.6, 4.9 and 4.11 done; 4.17 done; 4.4 done except markets per seller (Stage 5, #46); 4.10 done as the functional screen (leftovers in 6.9); 4.15 done except depots and capture (Stage 5, #46); 4.12 done as derived (not play-tested); 4.2, 4.3, 4.5, 4.7, 4.8, 4.13, 4.14 (upgrades), 4.16 (fighter pools) partial | See [Stage 4 progress](#stage-4-progress) below |
| [Track A: combat-stat fidelity](plan/track-a-fidelity.md) | **In progress** — app **0.21.0** (main `cb79f45`, 2026-11-21): the original's damage pipeline, energy pool and shields, flight model (drive and turning) and strategy clock; app **0.22.0** (main `2bc263b`): the original's AI fire control, missile lock and guidance — all as data the `interceptor` pack sets (A1, A2, A3, A5, A6, A7 largely done; B3 settled) | See [Track A progress](#track-a-progress) below |
| [5 Campaigns](plan/stage-5-campaign.md) | **In progress** — the story core in **0.10.0**; the default campaign's serial in **0.10.1**; the X-COM Doomsday arc in **0.10.2**; relations in battle and the year soak in **0.10.3**; stance changes from missions announced in **0.16.2**; the event debugger and start-at-chapter in **0.16.13**. 5.1, 5.2, 5.6 (engine), 5.7 done; 5.3 – 5.5, 5.8, 5.9 partial; 5.10 and 5.11 not started; the testbed tools done (0.16.13); no play-through yet | See [Stage 5 progress](#stage-5-progress) below |
| [6 Presentation](plan/stage-6-presentation.md) | **In progress** — fixes from the docs review in **0.14.1**; interactive music in **0.11.0**; skins in **0.11.1** and title cards; the Smacker decoder and player in **0.12.0**; volumes and the relation fix in **0.12.1**; endings' films; MD2 cutscenes in **0.13.0** and the X-COM opening film; MPSRC packs and the comms panel in **0.13.1**; the main menu and credits in **0.14.0**; menu values that fit in **0.14.2**; the ship status display in **0.15.1**; screen layouts and widgets in **0.16.0**; stingers, layout backgrounds, cutscene text keys and pad skipping in **0.16.2**; save slots, the ending screen and full screen in **0.16.14**; the default `good`/`bad` stingers in **0.16.15**; the screen-set framework in **0.17.0** and the `interceptor` campaign's original strategy screens, first pass, in **0.17.1**. 6.2 and 6.3 done; 6.1, 6.4, 6.6 (comms, ship status), 6.7, 6.8, **6.9** and MD2 partial; 6.5, MD3 not started; no manual pass yet | See [Stage 6 progress](#stage-6-progress) below |
| [7 Modding toolkit and Remastered](plan/stage-7-modding.md) | Not started | |
| [8 Platforms and release](plan/stage-8-release.md) | Not started | |

## Stage 0 results

- All **297** XMSH meshes in `xobjects1.dll` and `xobjects2.dll` parse, with 4 LODs each.
- The three player hulls and an alien saucer were rendered with their original textures by an
  independent prototype decoder, confirming the mesh, UV and texture layouts.
- XTXR textures (all sizes), cockpit TGAs (colour key), ADPCM sound effects and PCM music loops
  are understood. Balance data is plain INI.
- Unknowns that do not block stages 1–2: XSPT RLE details, a few mesh fields, the MFD animation
  file `mfdanim.mps` (resolved: an MPSRC pack, main `319a31b`), the AIFF-C codec of the extracted CD audio.

## Stage 1 checklist

Code as of main `bcd7706` (app build 0.2.1). "Done" = built, unit-tested and seen working against the reference
CD on macOS. **Signed off** by the developer's playtest on 2026-11-10; open items below
(Linux run, physical gamepad) carry over as manual tests.

| Item | Status | Where |
|---|---|---|
| Format readers: PE resources, XMSH, XTXR, TGA (raw/RLE, colour key, colour-mapped), WAV (PCM, MS ADPCM, IMA ADPCM), INI, OBJ/MTL | **Done** | `src/formats/` |
| Format-neutral model (handedness conversion, triangulation, groups, LODs, attachments, face table, overlay layers) | **Done** | `src/model.rs` |
| Packs, dependency order, original-data index, asset references, rules with `inherit`/layering/`delete`, scenarios, nav points | **Done** | `src/content/` |
| `--check` validation: 0 errors on the full reference CD (1 096 original resources) and on the sample pack | **Done** | `src/check.rs` |
| Rendering: camera-relative, lit shader, LODs, starfield, sun, engine glows, bolts, missiles, explosions, debris; back-face culling, repeating textures, overlay depth bias | **Done** | `src/render/` |
| Cockpits A/B/C (original art, data-driven instrument layout, any design space, HD art, 3D cockpit models), glass HUD, radars, gauges, MFD pages, messages, brackets, lead, lock, off-screen arrow, nav marker | **Done** | `src/hud/` |
| Views F1–F8 incl. manual chase camera | **Done** | `src/app/flight.rs` |
| Flight model per hull: **newtonian** default (thrust, coasting, reverse thrust, brake, speed cap, afterburner bleed-off, VCT thrust) and **assisted** option; turn-rate falloff and damping; speed-hold flight computer (match speed, AI); arena edge | **Done** | `src/sim/flight.rs` |
| Beams (link modes, energy, cooldowns), missiles (lock, homing, impact and proximity), layered damage, destruction, collisions with ships and station meshes | **Done** | `src/sim/combat.rs`, `collision.rs` |
| Targeting (next/prev/nearest hostile/in sights) | **Done** | `src/sim/targeting.rs` |
| AI: wingmen (formation and orders), enemy pursuit, practice targets, idle objects | **Done** | `src/sim/ai.rs` |
| Keyboard and mouse bindings (`bindings.ini`, now `bindings.yaml`), gamepad (macOS GameController shim, Linux joystick API) | **Done** (gamepad untested with hardware; Linux type-checked only) | `src/input/`, `src/platform/` |
| Sound effects from events | **Done** | `src/audio.rs` |
| Testbed: launcher with ship choice and preview, model viewer (wireframe, face selection, overlay toggle, `--model`), flight sessions, pause menu, `--scenario/--ship/--view` | **Done** | `src/app/` |
| `sample` original-free pack and generator, incl. a 3D cockpit | **Done**; in Stage 2 replaced by the `default` campaign and `tools/default_assets/` | `resources/default` (was `packs/sample`, then `packs/default` until app 0.4.2) |
| Settings and data discovery (`settings.ini`, now `settings.yaml`, user data folder, automatic CD discovery) | **Done** | `src/settings.rs` |
| Per-asset overrides (models, textures, images, sounds) and pack switch-off | **Done** — HD cockpit verified in game | `src/content/` |
| `--extract`: CD → OBJ/PNG/WAV at override paths (0 errors on the full CD) | **Done** | `src/extract.rs` |
| Asset browser in the testbed | **Done** (not yet seen on screen) | `src/app/assets.rs` |
| macOS app bundle with stage build numbers (0.2.0, 0.2.1) | **Done** | `tools/build_bundle.py` |
| 175 unit tests; clippy and fmt clean | **Done** | [Unit tests](testing/unit-tests.md) |
| Stage 1 [manual tests](testing/manual-tests.md) | **Signed off** 2026-11-10 by the developer's playtest; individual rows partly recorded | |
| Linux build run on Linux | **Not yet** | MT-1-21 |
| Gamepad tested with a physical controller | **Not yet** | MT-1-07 |

### Verified visually during development (macOS, reference CD)

Cockpit A view with radar contacts, gauges and MFD; chase views of the Lightning II and Super
Avenger (model orientation and engine glow); targeting with brackets, lead circle, lock ring,
"MISSILE LOCK" and the target MFD; throttle to 100 % and over 500 m/s, yaw; beams firing with
energy drain; the launcher with ship preview; cockpit C in `combat-test` under hostile fire;
`sample-arena` with no original data; the model viewer. After build 0.2.0's changes: a 2560×1920
HD repaint of cockpit A overriding the original in game (MT-1-25); `--extract` over the whole CD
(MT-1-27). Not yet seen after the changes: newtonian flight on screen, the 3D cockpit, the asset
browser, the app opened from Finder (the screen locked during development).

Build 0.2.1 fixes playtest reports against 0.2.0: original meshes had stretched or missing
textures (clamped instead of tiled UVs), flicker on stations, saucers, shields and the Avenger fin
(no back-face culling; coplanar decals), weapon streaks that seemed to start behind the ship in
chase view, and radar scopes offset from cockpit A's art. Seen fixed in the model viewer
(XBASE7, CPAT, ROID100, ALIENC7, AVENGER16) and in cockpit A (`combat-test`).

## Stage 2 progress

Builds 0.2.2 → **0.3.0** (Stage 2 complete, with Stage 3 part 1). Up to main `162bec7`
(first delivery `7594041`; YAML formats `13d8d19`; behaviours, conditions and difficulty
`1e8a598`; anchored instruments and layout editor `dd92045`; enemy behaviours for both campaigns
and `--soak` `f638b44`; looks `b097c83`; guidance and mines `7997e53`; station modules `c7d9301`,
`a062822`; cue table `8369fe9`; target preferences `47629c0`; point defence `a08c8bf`; probes
`69d247a`, `d798f30`; AI systems use `c0a470d`; text keys `162bec7`); **262 unit tests** on macOS;
`--check` runs per campaign.

| Item | Status | Where |
|---|---|---|
| Mod kinds `campaign` / `addon` / `library`, `parent`, `targets`, `format`, active set, one campaign at a time (`--campaign`, `settings.yaml` `game.campaign`, launcher Tab), `--check` per campaign, `--list` campaigns (2.1) | **Done** (text keys done in `162bec7`) | `src/content/pack.rs`, `src/content/mod.rs` |
| Ship systems with hit points, conditions (OK / damaged / inoperative / destroyed), damage to a random system, repair worst first, damage control, disabled ships (2.5) | **Done** | `src/content/equipment.rs`, `src/sim/systems.rs` |
| Power: beam and shield charge A–E within a budget, transfers, shield balance, recharge by setting (2.6) | **Done** | `src/sim/systems.rs` |
| Special systems: VCT, tractor (tow, capture on hyperjump), cloak (hidden beyond range, dropped by firing), ECM (missiles lose lock, enemy lock halved), damage control, afterburner (2.7) | **Done** (cloak lock-break by difficulty with 2.8) | `src/sim/systems.rs`, `combat.rs`, `flight.rs` |
| Hyperspace out: countdown, abort, departure; jumped-out end screen with captured prizes | **Done** | `src/sim/systems.rs`, `src/app/flight.rs` |
| Wingman orders: formation (ignore my target), attack my target, fire at will, evasive (10 s), retreat (flee and jump), status report; comms menu (`]`) | **Done** | `src/sim/ai.rs`, `src/app/flight.rs` |
| Input: one `ACTIONS` table; every original piloting key bound; gamepad modifier chords and LB layer; stick layout; mouse invert | **Done** (pad untested with hardware) | `src/input/mod.rs` |
| Controls menu (launcher and pause menu `K`): two key and two pad slots per action, key and chord capture, clear, defaults, device settings, saved to `bindings.yaml` | **Done** | `src/input/editor.rs`, `src/app/controls.rs` |
| HUD: `power` and `systems` instruments, status flags, MFD Systems page, power line on Status, fallback panels | **Done** | `src/hud/` |
| 3D cockpit field of view on narrow windows; `--screenshot`, `--frames` | **Done** | `src/app/flight.rs`, `src/app/mod.rs` |
| Sounds `system_damage`, `tractor`, `cloak`, `ecm`, `hyperspace` | **Done** | `src/audio.rs` |
| `default` campaign *Perils of the Void*: rules, four scenarios, generated models, textures and sounds, 3D cockpit (2.14) | **Partial** (behaviours, difficulty variants, model sets to come) | `resources/default` (was `packs/default`), `tools/default_assets/` |
| `interceptor`: `rules/systems.yaml`, equipment fits, `systems-trial`, behaviours for every enemy type with five per-level values (derived), `campaign/campaign.yaml` (2.13) | **Partial** | `packs/interceptor` |
| **Mod files in YAML with schemas** (mod format 2): strict YAML subset reader, schemas as data with file:line:path errors, did-you-mean, units, `{per_level: …}`, `variants`, `key+`/`key-` list edits, JSON Schema export (`--write-schemas`, `schemas/` checked by the gate); `settings.yaml`, `bindings.yaml` with one-time migration | **Done** | `src/formats/yaml.rs`, `src/content/schema.rs`, `src/content/files.rs`, `src/content/rules.rs` |
| Behaviours (Tier 1 state machines, eight manoeuvres, skill, fire discipline, turrets, tugs) and the condition language (object context) (2.8, 2.9) | **Done** | `src/content/behaviour.rs`, `src/script/`, `src/sim/ai.rs` |
| Difficulty levels: `campaign.difficulty`, launcher D, `--difficulty`, `settings.yaml`; `--soak` balance runs | **Done** | `src/content/rules.rs`, `src/app/launcher.rs`, `src/soak.rs` |
| HUD text fitted to instruments; 3D-cockpit instruments anchored in perspective; cockpit layout editor (F12) | **Done** | `src/hud/`, `src/app/flight.rs` |
| Looks: model sets (texture swaps, damage levels, states), debris sets, effects with shock waves; viewer D (2.2–2.4) | **Done** (XSPT sprite explosions deferred) | `src/content/looks.rs`, `src/render/` |
| Missile guidance (homing, dumbfire, sidestep, parallax, cloaked wait, cluster, doppelganger), damage modes, mines and area blasts (2.10) | **Done** | `src/sim/guidance.rs` |
| Point defence (`point_defence`), missile explosion effects and effect sounds (2.10, 2.4) | **Done** | `src/sim/combat.rs`, `src/render/effects.rs`, `src/audio.rs` |
| Probes: sensor and jamming (`probe`); radar hides cloaked ships; `probe-net` arenas (2.10) | **Done** | `src/sim/systems.rs` |
| AI systems use: `systems: {cloak, ecm, shields_first, beams_first}`, `missiles_incoming(d)` (2.7, 2.8) | **Done** | `src/content/behaviour.rs`, `src/sim/ai.rs` |
| Text keys: `text/<language>/`, `@key`, original `LangFile1.txt` imported by reference, `--language`, `game.language`, `text.schema.json` (2.1) | **Done** | `src/content/text.rs`, `src/formats/langfile.rs` |
| Station modules: OBJ `slot_<name>` and original attachment points, follow, shield generators, cascade, wrecks; both campaigns' stations (2.11) | **Done** | `src/sim/mod.rs`, `src/formats/obj.rs` |
| Sound cue table: `audio.cue_table`, `cue:<Name>` (2.12) | **Done** | `src/content/rules.rs` |
| AI target preferences (`prefer`) | **Done** | `src/content/behaviour.rs`, `src/sim/targeting.rs` |
| Testbed arenas: a duel per enemy type, mixed dogfight, escort, debris showcase, base assault, outpost strike | **Done** | `packs/*/scenarios/` |
| Remaining: XSPT explosions (deferred), model-set extras | **Not started** | [plan](plan/stage-2-combat.md#deferred-and-outstanding) |
| Stage 2 [manual tests](testing/manual-tests.md#stage-2-results) MT-2-01 … MT-2-34 | **Not yet run** | |

## Stage 3 progress

App **0.3.0**, main `d7553f5`; then app **0.3.1**, main `c583659` (the interlude's playtest
fixes); app **0.4.0**, main `dfff71b` (console C1); **0.4.1**, main `42716d1` (lit shader link
fix); **0.4.2**, main `bf7b7ce` (`resources/` layout); **292 unit tests** on macOS at 0.4.2. Then
the console C2 – C4 and C2b: app **0.4.11** (`db2f264`), **0.4.14** (`e51eca9`), **0.4.15**
(`e2b5012`) and **0.5.0** (`0a1c340`). Then Stage 3.2 – 3.6: app **0.5.1** (`70d68e2`, hazards), **0.6.0**
(`af003f6`, environments, atmospheric flight, terrain, atmosphere HUD) and **0.6.1** (`de417df`,
ground installations); at 0.6.1, **321 unit tests** on macOS by a count of the sources (not a build; see
[Unit tests](testing/unit-tests.md)). Then Stage 3.7, 3.9 and 3.12: app **0.6.2** (`5bdb47f`, radio voices),
**0.6.3** (`1d13b59`, `c3fb959`, the simulator) and **0.6.4** (`3866c34`, `90653b9`, default missions); at
0.6.4, **325 unit tests** on macOS by the same count.
Stage 3 closed with app **0.18.0** (2026-11-20): `4a0bd03` (3.5 terrain detail textures and scatter, and the draw-call index fix), `040ca26` (3.10 Tier 2 scripts), merged in `55999cb`, and `5d05ba2` (RE notes: the original's INI files, online sources, patch 1.2 comparison — `notes/re/` in the code repository); **437 unit tests** on macOS by the same count.

| Item | Status | Where |
|---|---|---|
| Battle condition context (role names as constants) and checked outcome actions (battle / campaign scope) (3.1) | **Done** (campaign context: Stage 4) | `src/script/battle.rs`, `src/script/action.rs` |
| Missions as data: roles, arrivals (`at:`, `arrive:`), waves, objectives, optional objectives, timer, outcomes, chatter, debrief (3.2) | **Done** | `src/content/mission.rs`, `src/mission/` |
| Hazards (3.2): asteroid fields and minefields scattered clear of craft (asteroids are radar scenery), black hole (1/d² pull capped at 20×, swallowing, black core and accretion ring, AI escape), ion storm (radar × `sensors`, half-speed locks, start message); `--check` validates hazard classes | **Done** (0.5.1, main `70d68e2`; soaked with the AI pilot; MT-3-33 – MT-3-36 not yet run) | `src/content/hazards.rs`, `src/sim/hazards.rs`, `src/sim/ai.rs`, `src/render/mod.rs` |
| Battle environments (3.3): `environments:` and `environment: <id>`, arena, planet backdrop, sky | **Done** (0.6.0, main `af003f6`; backdrops from the map location in Stage 4; MT-3-37 – MT-3-40 not yet run) | `src/content/environment.rs`, `src/sim/env.rs`, `resources/default/rules/environments.yaml` |
| Atmospheric flight (3.4): drag, gravity, lift, hover, landing, crashing, ceiling exit, AI ground avoidance; ship keys `atmosphere_max_speed`, `lift`, `hover`, `atmospheric` | **Done** (0.6.0; MT-3-41 – MT-3-43 not yet run) | `src/sim/env.rs`, `src/sim/ai.rs`, `src/content/rules.rs` |
| Terrain (3.5): generated and heightmap heightfields, coloured terrain mesh, sky dome, distance fog; ground installations (`kind: ground`) and anti-air batteries | **Done** (0.6.0; installations 0.6.1, main `de417df`; **detail textures and scattered objects 0.18.0**, main `4a0bd03`, with the fix for terrain chunks over the 30 000-index draw limit; MT-3-45, MT-3-46, MT-3-68 – MT-3-70 not yet run) | `src/content/environment.rs`, `src/render/terrain.rs`, `src/render/mod.rs`, `src/sim/mod.rs`, `resources/default/rules/ground.yaml` |
| Atmosphere HUD (3.6): `ALT` / `VS` on the status line, artificial horizon and pitch ladder | **Done** (0.6.0; MT-3-44 not yet run) | `src/hud/draw.rs` |
| Radio voices (3.7): `voices:` sets, ship `voice:`, wingmen answer orders and status requests, another reports a wingman lost, chatter `voice:` clips, the computer voice at the debrief; default `guard_pilot` clips; `interceptor` computer voice from the cue table; original-data index eight levels deep | **Done** (0.6.2, main `5bdb47f`; MT-3-47 – MT-3-50 not yet run). `interceptor` **pilot clips not mapped** until the user identifies their lines (R-MSN-007 Open note) | `src/content/rules.rs`, `src/audio.rs`, `src/app/flight.rs`, `src/mission/mod.rs`, `src/content/vfs.rs`, `resources/default/rules/voices.yaml` |
| Simulator (3.9): setup screen (mission, ship, environment, four hazards, enemy force ×0.5 – ×2), a modified copy of the mission, "again" with the same setup, `atmospheric: false` refused in an atmosphere; the launcher starts on the first scenario by search | **Done** (0.6.3, main `1d13b59`, `c3fb959`; MT-3-51 – MT-3-54 not yet run) | `src/app/simulator.rs`, `src/app/launcher.rs`, `src/app/flight.rs`, `src/app/mod.rs` |
| Debrief screen; player jumping out = `retreat` (3.8) | **Done** (salvage/score applied in Stage 4) | `src/app/flight.rs` |
| Launcher mission entries with scrolling; `--mission`; `--soak <mission>` | **Done** | `src/app/launcher.rs`, `src/soak.rs` |
| AI missile launches only when closing in, staggered; per-pilot random sequences | **Done** | `src/sim/ai.rs`, `src/sim/mod.rs` |
| `interceptor`: the mission types (3.11) | **Done** (0.6.5, main `b1f57ab`): 26 types — 21 added; compositions derived (DEV-041); soaked with the AI pilot at beginner (veteran for the hardest). Open: briefing types 2, 6, 10, 17 undefined against the earlier count of 27; simulator types and the final mission's two parts | `packs/interceptor/missions/missions.yaml` |
| Playtest fixes from the user's report (app 0.6.7, main `c0e2516`): **ground to the horizon** (mirror-image tiles, `Heightfield::fold`, `render::terrain::tile_placement`); **textured console target** (PNG data URLs and uvs, `formats::png`); **predictive AI collision avoidance** for every moving AI pilot (`ai::avoid_collision`, `AVOID_HORIZON` 2.5 s); `guard_station` 11 000 hit points at cadet, `defend_station` 2 raiders at cadet | **Done** (MT-3-60 – MT-3-63 not yet run; the console texture checked in headless Chrome) | `src/content/environment.rs`, `src/render/terrain.rs`, `src/render/mod.rs`, `src/formats/png.rs`, `src/remote/protocol.rs`, `web/console/console.js`, `src/sim/ai.rs`, `resources/default/` |
| `cue:` names in `voices:` and chatter `voice:`; static objects spawned over a ground lifted one radius clear; time quantities in `d` (app 0.6.7, main `65141dc`) | **Done** | `src/content/rules.rs`, `src/sim/mod.rs`, `src/content/schema.rs` |
| The battle runs on after its result: verdict and computer voice at once, debrief after `flight.debrief_delay` (30 s) with a countdown, Enter to skip, at once on a retreat (app 0.7.4, main `9295707`; user request) | **Done** (MT-3-64 not yet run) | `src/app/flight.rs`, `src/content/rules.rs` |
| `default`: 9 missions incl. the logistics missions; `colony_defence`, `ground_strike`, `outpost_raid`, `asteroid_hunt`, `pocket_ambush` (3.12, 3.13); craft spawned low over a ground lifted to 300 m; soak kills counted while running | **Done for Stage 3** (0.6.4, main `3866c34`, `90653b9`; MT-3-55 – MT-3-59 not yet run). AI pilot at cadet: `colony_defence` win 43 s, `outpost_raid` win 99 s, the others run past 300 s. Generated types: Stage 4; chapter missions: Stage 5 | `resources/default/missions/`, `src/sim/mod.rs`, `src/soak.rs` |
| Tier 2 scripts (3.10): decision (c) on 2026-11-20 ([decision record](../learning/best-practices/dependencies.md#tier-2-scripting-evaluated-stage-310)); `scripts/<name>.ois`; hooks `do: script` (with `vars`, `goto`, `set_var`, `message`) and `script(...)` in outcomes and campaign lists; checked at load, no recursion, budget 10 000; `SimEvent::Radio`, `ScriptStopped`; default `saucer_ace` and `duel-saucer-ace` | **Done** (0.18.0, main `040ca26`; MT-3-67 not yet run — the soak AI pilot did not engage the ace, so it needs flying by hand) | `src/script/stmt.rs`, `src/script/*.rs`, `src/content/behaviour.rs`, `src/sim/ai.rs`, `src/mission/mod.rs`, `src/campaign/story.rs`, `resources/default/scripts/` |
| Condition-language console (testbed add) | **Done** (0.16.5, MT-3-66; see *Condition console* below; the mission browser is the simulator, the terrain sandbox its environments and the surface scenarios) | |
| Interlude F.1 — drift readout (`THR 60%  312 m/s  X+45 Y-12`) and flight-path marker | **Done** (0.3.1) | `src/sim/mod.rs` (`Ship::body_velocity`), `src/hud/draw.rs` |
| Interlude F.2 — shot physics: bolts leave with ship velocity + ω × r + muzzle speed, then fly straight; `flight.bolt_frame: world \| ship`, `bolt_carry`; streaks relative to the viewer | **Done** (0.3.1) | `src/sim/combat.rs`, `src/content/rules.rs`, `src/render/` |
| Interlude F.3 — visibility: `flight.lighting` (ambient, sun, rim, distant dots), `graphics.brightness` | **Done** (0.3.1) | `src/render/mod.rs`, `src/settings.rs` |
| Interlude F.4 — base defence: measured with `--soak-pilot idle`; the `killed` result; cadet regression test | **Done** (0.3.1) | `src/mission/mod.rs`, `src/soak.rs` |
| Interlude F.5 — keys overlay (`?`, action `help`) from `input::ACTIONS` | **Done** (0.3.1) | `src/input/mod.rs`, `src/app/flight.rs` |
| Interlude C1 — tablet console server and protocol: in-crate HTTP/1.1 and WebSocket (SHA-1, base64), JSON, protocol v1 (`hello`, `welcome`, `denied`, `catalogue` with per-action availability, 20 Hz `telemetry`, `action`, `throttle`), local-network peers only, 6-digit pairing code (three wrong codes close the connection), `--console` / `console.enabled`, port 8765; console input through `RawInput`; the C1 page (`oi-pairing`, `oi-telemetry`, `oi-throttle`, `oi-actions`); `tools/console_client.py` | **Done** (0.4.0; manual cases MT-3-19 – MT-3-23 not yet run) | `src/remote/`, `web/console/`, `src/app/flight.rs`, `src/input/mod.rs` |
| Interlude C2 — two layouts (All-in-one, Cockpit), HUD strip, shield rings and balance, display console, power sliders (`power {beam, shield, balance}`), function-group tiles; visible keep-awake indicator | **Done** (0.4.11, main `db2f264`; MT-3-29 not yet run) | `web/console/`, `src/remote/protocol.rs`, `src/sim/systems.rs` |
| Interlude C3 — target viewport: `model` message (≤ 3000-triangle LOD, radius 1, a colour per material group), hand-written WebGL view turned by the target's relative rotation | **Done** (0.4.14, main `e51eca9`; MT-3-30 not yet run) | `src/remote/protocol.rs`, `src/app/flight.rs`, `web/console/console.js` |
| Interlude C4 — map: `contacts` at 5 Hz in the player's axes, `event` from the message log, `target {id}`; TIE Fighter-style map with views, orbit, zoom and tap to target; last four log lines | **Done** (0.4.15, main `e2b5012`; MT-3-31 not yet run) | `src/remote/protocol.rs`, `src/app/flight.rs`, `src/hud/mod.rs`, `web/console/console.js` |
| Interlude C2b — campaign console themes: `console: {theme, cockpits}` rules, `theme {vars}` CSS variables; default art-deco, `interceptor` tinted per cockpit | **Done** (0.5.0, main `0a1c340`; MT-3-32 not yet run) | `src/content/rules.rs`, `src/content/files.rs`, `resources/default/rules/console.yaml`, `packs/interceptor/rules/console.yaml` |
| Interlude C5 — physical panel over USB serial (Arduino) | **Deferred beyond Stage 3** (GitHub #5) | |
| Lit shader: the `Light` uniform states `mediump` in both stages (GLSL ES link error at start-up) | **Done** (0.4.1) | `src/render/mod.rs` |
| `resources/` layout: `resources/default` (the default campaign), git-ignored `resources/xcom` (installed copy, tried first) and `resources/xcom-cd` (CD copy); `packs/` keeps the bundled mods; gate guard; app bundle ships `resources/default` (F-CMP-005, R-CMP-014, R-CMP-015) | **Done** (0.4.2) | `src/cli.rs`, `src/settings.rs`, `scripts/check.sh`, `tools/build_bundle.py` |
| Condition console (R-TST-009, #20): backquote over any mission battle; type a condition or expression and see its value or the parse error; the battle waits; `MissionRun::evaluate` parses with the mission's role names and difficulty levels and evaluates on a copy of the mission's generator | **Done** (0.16.5, main `f227494`; MT-3-66 not yet run) | `src/app/flight.rs`, `src/mission/mod.rs` |
| Stage 3 [manual tests](testing/manual-tests.md#stage-3-results) MT-3-01 … MT-3-70 | **Not yet run** (MT-3-27's hit static confirmed by the user). The look of the hazards, sky, fog, terrain and horizon, and how the voices sound, could not be judged from the agent environment: MT-3-33 – MT-3-59 need the user | |

**Stage 3 is done** (app 0.18.0, 2026-11-20). What remains is outside its work items: the open questions of 3.11 (`interceptor` briefing types 2, 6, 10, 17; simulator types; the final mission's two parts), C5 (the Arduino panel, deferred), and the manual passes.

**Next**: the console's iPad pass (MT-3-19 – MT-3-23, MT-3-26, MT-3-29 – MT-3-32) and the Stage 2 and Stage 3 manual passes, including the hazard and environment cases MT-3-33 – MT-3-46, the voices, simulator and new-mission cases MT-3-47 – MT-3-59, and the 0.18.0 cases MT-3-67 (the scripted ace, by hand) and MT-3-68 – MT-3-70 (terrain detail, scatter, the whole terrain drawn); identifying the `interceptor` pilot clips by ear. Stage 4's remaining work is planned in batches ([Stage 4 › Remaining work in batches](plan/stage-4-strategy.md#remaining-work-in-batches)).

## Stage 4 progress

App **0.6.6** (`6d390d7`, MD1 formations), **0.6.7** (`65141dc` the campaign context; `c0e2516`
playtest fixes), **0.7.0** (`77d6c9f`, the core), **0.7.1** (`10f7fce`, the default campaign's
strategy layer and the strategy screen), **0.7.2** (`94d66c1`, fitting), **0.7.3** (`076203e`,
`1e600db`, lane travel), **0.7.4** (`9295707`, the debrief delay, a Stage 3 item), **0.8.0**
(`c64d178`, the `interceptor` strategy layer from the player's data), **0.8.1** (`8e96338`, testbed
cheats), **0.9.0** (`ff9d8fc`, logistics and two fixes), main `2ed1149` (PNG encoding through
the `image` crate), **0.9.1** (`3b19dea`, playtest changes) and **0.9.2** (`0d1c522`, `146195b`,
flown supply-convoy battles), **0.15.0** (`1ff754b`, durability: fitted shields and armour,
`--balance`) and **0.16.0** (`ac7ae62`, the strategy screen rebuilt), then the issue-audit gaps **0.16.1 –
0.16.14** (`f82a6ab` … `de30c2a`, below), Batch 4.1 in **0.19.0** (`c28fc2c`) and Batch 4.2 in **0.20.0** (`9064f59`). At `2ed1149`, **355 unit
tests** on macOS by a count of the sources; at `76bda5c` (app 0.10.3), **366**; at `ac7ae62` (app
0.16.0), **394**; at `de30c2a` (app 0.16.14), **408**; at `3ea5177` (app 0.18.1), **438**; at
`c28fc2c` (app 0.19.0), **443** by the gate's run; at `9064f59` (app 0.20.0), **449** ([Unit tests](testing/unit-tests.md)).

**Issue hygiene** ([Batch 4.0](plan/stage-4-strategy.md#batch-40-issue-hygiene-small-do-first-can-share-a-session-with-41),
2026-11-20, no code change): #29 (4.9) closed — X-COM evaluation rules → #45, the finances screen → #106;
#35 (4.15) closed — depots and captured cargo → Stage 5, #46; #30 (4.10) closed as the functional
screen — its leftovers are the 6.9 issues #98 – #108 and #111, strategy text keys Batch 4.5; #37
renamed *4.17 Supply convoy cargo capacity (R-STR-026)*, its supply-traffic view moved to #99;
stale notes corrected on #22, #27 and #36.

**Logistics leftovers** ([Batch 4.2](plan/stage-4-strategy.md#batch-42-logistics-leftovers-m-parts-blocked-by-decisions-d1-d3),
app **0.20.0**, main `9064f59`; #34, #36, #37, #47; R-STR-021, R-STR-022, R-STR-026, R-TST-011; decisions D1 and D3):
`logistics.cargo_capacity` per vessel splits a large order into several convoys; construction
stages (`logistics.construction_stages`, default 0 / 60 / 90 % as R-STR-022 says since app 0.20.1, `7345fc3` — 0.20.0 had 0 / 50 / 80 % by mistake; one list for every type, DEV-063) shown as pips on the map
marker and on the Supply list, and the struck facility **stands in** for the defence mission's
first protected role as its type's `hub` in its stage; the survey report lists the facility
types the system suits, and an attacked survey ship waits at its site and fights
`survey_mission` as one `survey_class` (the new `survey_ship` in `convoy_ambush`), flown or
auto-resolved with `survey_loss`; load checks for stand-in missions, `hub` and `survey_class`;
the logistics soak (`autoplay_day`, `LogisticsStats` saved, a *logistics:* line).
`--strategy-soak 180` at `9064f59`: `default` 12 of 16 topics, 39 battles, 3 facilities, 3
systems surveyed, 26 convoys (11 ambushed, 11 vessels lost), 134 goods shipped and 108
delivered, every store within its capacity.

**Bases and economy completeness** ([Batch 4.1](plan/stage-4-strategy.md#batch-41-bases-and-economy-completeness-m-no-blockers),
app **0.19.0**, main `c28fc2c`; #24, #26, #34; R-STR-004, R-STR-006, R-STR-014): the store limit
holds on purchases (counting what is on its way), manufactured items and deliveries (held at the
base until there is room), and at every facility; raids wreck modules (`on_destroyed` losses,
repair, a wreck dismantled for nothing); a whole base can be dismantled; templates may name a
module group; `placement:` conditions for base types (replacing `max_distance`) and facility
types (the roles' defaults as conditions), with `base_distance` and the reserved names
`system`, `nearest_base`, `any`. The default campaign gains a hub store of 120 and a supply
depot. `--strategy-soak 180` at `c28fc2c`: `default` 14 of 16 topics, 47 battles, every store
within its capacity; `interceptor` 4 of 71 topics, 1 battle, every store within its capacity.

| Item | Status | Where |
|---|---|---|
| MD1 shared formations: `formations:` (five shapes or custom slots, `spacing`) in both campaigns, role `formation:`, `flight.formation`, successive slots across wingman roles, unknown = load error, Shift+O *Wingmen: next formation* | **Done** (0.6.6; MT-4-01 not yet run) | `src/content/formation.rs`, `src/mission/mod.rs`, `src/sim/ai.rs`, `rules/formations.yaml` |
| Campaign context (`script::campaign`, 16 queries, every id a checked constant; the story's 5 in 0.10.0; the eight logistics queries `deposit`, `feature`, `research_site`, `survey_known`, `owned`, `lane_distance`, `facility_progress`, `construction_attacks` in 0.16.3 — R-MOD-014; `base_distance` and the reserved names `system`, `nearest_base`, `any` in 0.19.0) | **Done** (0.6.7, 0.16.3, 0.19.0; MT-4-49 not yet run) | `src/script/campaign.rs` |
| Strategy data (`content::strategy`): `start`, `maps`, `star_classes`, `research`, `research_model`, `items`, `hulls`, `base_modules`, `base_types`, `raids`, `incomes`, `expenses`, `pilots`, `scores`, `flags`, `economy`; names checked at load | **Done** (0.7.0; `rounds` 0.7.2; `tech_ids`, `cost_scale`, `module_time`, `money_from` 0.8.0) | `src/content/strategy.rs`, `src/content/rules.rs`, `schemas/rules.schema.json` |
| Campaign runtime: the hour step, construction, research, manufacture (paid per unit since 0.9.0), deliveries, flows, the monthly report, recruits, raids, detection, interception, the battle hand-off, unopposed strikes | **Done** for 4.1, partial for 4.2 – 4.9 (see the [plan](plan/stage-4-strategy.md)) | `src/campaign/mod.rs` |
| Saves (4.11) | **Done** (0.7.0; logistics state 0.9.0) | `src/campaign/save.rs` |
| Default campaign strategy data (4.13) | **Partial** (0.7.1; logistics data 0.9.0) | `resources/default/strategy/` |
| Strategy screen (4.10), launcher entries, `--strategy`, `Next::CampaignBattle` / `Next::Strategy`; the Supply tab and map markers (0.9.0) | **Partial** (0.7.1, 0.9.0; MT-4-02 – MT-4-10, MT-4-13 – MT-4-18 not yet run) | `src/app/strategy.rs`, `src/app/mod.rs`, `src/app/launcher.rs`, `src/app/flight.rs`, `src/cli.rs` |
| Fitting (4.7) | **Done** for best-available fitting (0.7.2; MT-4-12 not yet run) | `src/campaign/mod.rs`, `src/app/flight.rs` |
| **Durability** (0.15.0, playtest: things died too easily): item `protection` and `strategy::protection_of`; the `Loadout` struct carrying a fitted shield and armour into battle; `fitted: {shield, armor}` on ship classes (`rules::apply_fitted`); X-COM hulls with one shield and one armour slot, X-COM classes' protection and stations' hulls from the player's data (DEV-056); the default campaign's fighters ×4, capital ships, stations and installations ×3 | **Done** (MT-4-35 – MT-4-37 not yet run). No unit test of `fitted:`, `protection_of` or the `HP1` – `HP4` sum | `src/content/strategy.rs`, `src/content/rules.rs`, `src/campaign/mod.rs`, `src/app/flight.rs`, `packs/interceptor/`, `resources/default/rules/` |
| `--balance` report (0.15.0) | **Done** (MT-4-36 not yet run) | `src/balance.rs`, `src/cli.rs`, `src/main.rs` |
| **Strategy screen rebuilt** (0.16.0, playtest: displayed but not usable): top bar with buttons, map zoom / pan / pick / hover / legend, info panel with actions, scrolling lists with per-row buttons and double click, modal prompts; layout from `screens.starmap`, stretched to the window | **Done** (MT-4-29 – MT-4-34 not yet run). The screen itself has no unit test; the widgets' arithmetic does | `src/app/strategy.rs`, `src/app/widgets.rs`, `src/content/screens.rs` |
| Default shields and armour (0.16.1, from the docs review): deflector screen, force field, steel plating, saucer-alloy plating (`protection:`); research `force_fields`, `saucer_alloys`; a shield and an armour slot on every default hull; three of each starter in the opening store; tests of `fitted:`, `protection_of` and the `HP1` – `HP4` sum; the info panel shows up to six actions; the `app::strategy` module doc describes the rebuilt screen | **Done** (MT-4-38 not yet run) | `resources/default/strategy/`, `src/content/rules.rs`, `src/content/strategy.rs`, `src/app/strategy.rs` |
| Issue-audit gaps (0.16.2): stance changes from a debrief announced (`Campaign::notices`, #40); a save from another pack version loads with a notice (#31); a unit test for generated maps (#22); the survey report names reserves and features (#36) | **Done** (MT-5-11, MT-4-40, MT-4-39 not yet run) | `src/campaign/mod.rs`, `src/campaign/save.rs`, `src/campaign/logistics.rs`, `src/app/strategy.rs` |
| Outcome actions (0.16.3, #8): `capture` keeps the tractor's prizes (`captured(<class>)`) as salvage; `lose(<facility type>)` loses the latest such facility (`Campaign::remove_facility` renumbers orders and convoys); `cargo_lost`, `cargo_captured` recorded; a flown convoy escort applies its outcome's actions; facilities count `attacks` (saved) | **Done** (MT-4-42 not yet run) | `src/campaign/mod.rs`, `src/campaign/logistics.rs`, `src/app/flight.rs`, `src/app/strategy.rs` |
| Construction strikes (0.16.4, #19, R-STR-023): `logistics.construction_strikes {from, max, chance, mission, setback}`, `Event::Strike`, the *Construction under attack* prompt, `PendingBattle::Strike`, `Campaign::strike_result`; the default campaign 12 % a day with `construction_defence` | **Done** (MT-4-41 not yet run) | `src/content/logistics.rs`, `src/campaign/logistics.rs`, `src/app/strategy.rs`, `resources/default/strategy/logistics.yaml` |
| Research (0.16.6, #25): `requires_any`, `hidden`, the event action `discover(<topic>)` (the flag `discovered.<topic>`) | **Done** (MT-4-43 not yet run) | `src/content/strategy.rs`, `src/campaign/mod.rs`, `src/campaign/story.rs`, `src/script/action.rs` |
| Pilots (0.16.7, #28): `pilots.training {gain, cost}`, `Campaign::set_training`, `Campaign::dismiss`; Hangar *Train* / *Stop training*, *Dismiss*; saved | **Done** (MT-4-44 not yet run). The Hangar's pilot rows show stats since 0.16.15 | `src/campaign/mod.rs`, `src/campaign/save.rs`, `src/app/strategy.rs` |
| Evaluations (0.16.8 – 0.16.9, #29): `evaluations: [{rating, when, do}]`, a strategy global (0.16.9 fixed it never reaching the campaign); the **Reports** list; the default Senate's four ratings | **Done** (MT-4-45 not yet run) | `src/content/strategy.rs`, `src/content/rules.rs`, `src/campaign/mod.rs`, `src/app/strategy.rs` |
| Base effects and dismantling (0.16.10, #26): `quarters` limits the roster, `storage` limits purchases (item sizes), `defence` turns away 1 − 0.85^points of unopposed raids; `Campaign::dismantle_module` refunding `economy.dismantle` (50 %); destructive actions only from their buttons (`Row::default_act`) | **Done** (MT-4-46 not yet run); `storage` everywhere since 0.19.0 (below) | `src/campaign/mod.rs`, `src/app/strategy.rs` |
| Queues and deliveries (0.16.11, #24): `Campaign::raise_job`, `cancel_job` (*Move up*, *Cancel*); `economy.delivery_loss` (default 0 %) | **Done** (MT-4-47 not yet run) | `src/campaign/mod.rs`, `src/app/strategy.rs` |
| Auto-resolve (0.16.12, #23): *Auto-resolve* on the Interception prompt; `balance::power` = √(effective hp × sustained dps), `balance::win_chance` = P² / (P² + E²) against the hostile roles at their average counts; the mission's own outcome actions | **Done** (MT-4-48 not yet run) | `src/balance.rs`, `src/app/strategy.rs` |
| Fixes from the docs review of 0.16 (0.16.15, `00c7da5`): only a base type with hub `storage` (new `base_types` key) limits its store, plus its `storage` modules — `interceptor` purchases were refused at bases without a `cargo` module; the default hub houses 6 pilots (the opening crew filled 4); the Hangar's pilot rows show each pilot's stats; dismantling refuses a hangar or quarters module whose craft or pilots would have nowhere to go; `lose(<facility type>)` takes the one at the battle's system first; `discover(<unknown topic>)` is logged, not flagged; the strike prompt says when there is no defence mission; auto-resolved kills count hostile roles only (`balance::hostile_count`); the default-campaign soak test asserts its evaluations reach the strategy layer | **Done** (no new manual case; MT-4-46 covers dismantling) | `src/campaign/mod.rs`, `src/campaign/story.rs`, `src/content/strategy.rs`, `src/balance.rs`, `src/app/strategy.rs`, `resources/default/strategy/economy.yaml` |
| Text keys in evaluations and plan completion lists (0.18.1, `3ea5177`; found by the 0.18.0 docs pass): `@keys` in `evaluations[].do` (and scripts they call) and in `plans.<id>.complete` text actions are resolved when the content loads, and `--check` reports a missing one | **Done**; tested by `content::tests::evaluation_texts_are_resolved` | `src/content/mod.rs` |
| Bases and economy completeness (0.19.0, `c28fc2c`, Batch 4.1; #24, #26, #34): storage on purchases (`Campaign::room` counts deliveries on their way), manufacture (an item waits, unpaid, for room) and deliveries (`Delivery::held`, saved); `facility_room` at every facility (orders and recipe runs wait for room); `Campaign::over_capacity`, checked daily by `--strategy-soak` and by the year-long test; wrecks (`ModuleInst::wrecked`, saved) with `on_destroyed: [craft, pilots, stock]`, `repair_module` (`economy.repair`), a wreck dismantled for nothing, `dismantle_module` refusing a store module in use; `dismantle_base`; template module groups (`template_modules`); `placement:` on base and facility types (`placement_ok`, `Role::default_placement`, `base_distance`, `RESERVED`); the Build list's *Repair* and *Dismantle base*; data: the default hub store 120, the supply depot, `on_destroyed` on the hangar and quarters, the `sensor` group in the template, the manufacturing center's placement written out; `interceptor` placement within 9000, the downlink, shield and sensor groups in the template (*derived*), `on_destroyed` on hangar, personnel and cargo | **Done** (MT-4-50 – MT-4-54 not yet run) | `src/campaign/mod.rs`, `src/campaign/logistics.rs`, `src/campaign/save.rs`, `src/content/strategy.rs`, `src/content/logistics.rs`, `src/script/campaign.rs`, `src/app/strategy.rs`, `src/main.rs`, `resources/default/strategy/`, `packs/interceptor/strategy/campaign.yaml` |
| Lane travel (4.2) | **Done** (0.7.3; MT-4-11 not yet run) | `src/campaign/mod.rs`, `src/app/strategy.rs` |
| `interceptor` strategy data (4.12): the tech-id table and inherit references generated from the player's files; the authored campaign with every estimate `DERIVED` | **Done as derived** (0.8.0; **not play-tested**; MT-4-22, MT-4-23 not yet run). Six-month soak: 4 of 71 topics on one downlink | `tools/interceptor_strategy.py`, `packs/interceptor/strategy/` |
| Logistics data (4.14, 4.17): resources, components, recipes, facility types, research sites, deposits, features, hull components, station-only topics, supply settings | **Done** (0.9.0) | `src/content/logistics.rs`, `resources/default/strategy/logistics.yaml` |
| Logistics runtime (4.14 – 4.16): surveys, placement (conditions since 0.19.0), construction, mining, recipes, demand-driven orders, convoys with ambush rolls (auto-resolved), station research; storage at every facility (0.19.0) | **Partial** (0.9.0; MT-4-13 – MT-4-18 not yet run): fighter pools, depots, upgrades open (flown ambushes since 0.9.2, construction strikes since 0.16.4, cargo capacity, construction stages and the survey battle since 0.20.0) | `src/campaign/logistics.rs` |
| Logistics leftovers (0.20.0, `9064f59`, Batch 4.2; #34, #36, #37, #47): `cargo_capacity` (orders split into convoys); `construction_stages`, `LogisticsDef::stage_at`, `Campaign::construction_stage`, stage pips and *stage N of M*; `MissionDef::with_stand_in`, `StandIn`, `strike_stand_in`, `survey_stand_in`, `Next::CampaignBattle::stand_in`, `FlightSession::start_mission_def`; `survey_mission`, `survey_class`, `survey_loss`, `Survey::held` (saved), `Event::Survey`, `PendingBattle::Survey`, `survey_result`, the *Survey ship attacked* prompt, the report's *suits:*; load checks; `logistics::autoplay_day`, `LogisticsStats` (saved), the soak's *logistics:* line; data: `survey_ship` (rules, looks, text keys, generated model and debris) | **Done** (MT-4-55, MT-4-56 not yet run — screenshots wanted) | `src/campaign/logistics.rs`, `src/content/{logistics,mission,rules}.rs`, `src/app/{strategy,flight,mod}.rs`, `src/campaign/save.rs`, `src/main.rs`, `resources/default/`, `tools/default_assets/models.py` |
| Testbed: cheats (payday, knowitall, quickbase, jump to battle), `--strategy-soak` | **Done** (0.8.0 – 0.8.1; MT-4-20, MT-4-21 not yet run) | `src/campaign/mod.rs`, `src/app/strategy.rs`, `src/main.rs`, `src/cli.rs` |
| Fixes: manufacture paid per unit; salvage recorded by raid id; station-only topics not offered to bases | **Done** (0.9.0; MT-4-19 not yet run) | `src/campaign/mod.rs` |
| Playtest changes from the user (0.9.1): a **nebula backdrop** (`backdrop: {nebula: …}`) for the `pocket` in place of a planet; the Comet, Meteor and Thunderbolt rebuilt as bulbous teardrop "bullets with fins" (maximum radius 0.9 / 1.1 / 1.6 m → 1.5 / 1.8 / 2.4 m) so they are fair targets; the dreadnought model set scaled 1.25 | **Done** (MT-4-24, MT-4-25 not yet run) | `src/content/environment.rs`, `src/render/mod.rs`, `tools/default_assets/models.py`, `resources/default/` |
| **Supply-convoy battles** to the user's design (0.9.2): cargo pods and a point-defence laser as modules of the clipper (`towable`, `cargo`); grappler tugs that tear pods off and haul them away (`tow` `escape:`); escorts in formation on their tug (`escort:`, manoeuvre `escort`); repeating waves (`every:`); clippers running for their jump point (manoeuvre `travel`); `cargo(role)` and the mission key `cargo:`; a 15-minute draw; engine fixes for modules on moving hubs; the campaign hand-off (`logistics.ambush_mission`, `Event::Convoy`, `Campaign::convoy_result`, `PendingBattle::Convoy`) | **Done** (MT-4-26 – MT-4-28 not yet run) | `src/sim/`, `src/mission/mod.rs`, `src/content/`, `src/campaign/logistics.rs`, `src/app/strategy.rs`, `resources/default/` |

**Gaps** (recorded honestly, at main `76bda5c`, updated at `de30c2a`, `c28fc2c` and `9064f59`): captured cargo goes
nowhere (`cargo_captured` is only recorded; no enemy depots); not built: facility fighter pools
and escorts, enemy supply depots, third-party convoys, facility upgrades;
the nearest supplier is measured in a straight line (DEV-049); the Supply tab is
plain; a unit test round-trips a save with a survey ship waiting at its site and the totals
(0.20.0), but none yet with convoys and orders in flight. Not built either: choosing
items slot by slot, fitting rules, power draw, stock designs; bravery and stat effects in battle;
markets per seller; endurance and stranding.
Texts in the strategy files are plain English (DEV-047; Batch 4.5). The screen's leftovers
(separate screens per list, the 3D base view, the briefing, the supply-traffic view) are 6.9
work since #30 closed on 2026-11-20. Closed since `76bda5c`: construction strikes
(0.16.4), save pack versions compared (0.16.2), generated maps tested (0.16.2), the outcome
actions `relation` (0.12.1), `capture`, `lose` and cargo (0.16.3), a report screen (the Reports
list, 0.16.8), the module doc (0.16.1), pilot stats in the Hangar (0.16.15), and in 0.19.0
`placement:` conditions, `on_destroyed`, repair, dismantling a base, best-available templates and
storage on deliveries, manufacture and facilities; in 0.20.0 construction stages, cargo
capacity, the survey craft and battle, and the logistics soak.

**Known issues** (found reading the code at `de30c2a`, updated at `3ea5177` and `c28fc2c`; not yet confirmed by a run): the
default campaign has a store limit since 0.19.0 (a hub store of 120 and the supply depot), but
the `interceptor` base type still sets no hub `storage`, so its `cargo` modules limit nothing —
the original hub's cargo capacity is unknown, an open fidelity item; the
`lose(construction_site)` outcome of the default `construction_defence` names no facility type,
so it is only logged (the strike's own result destroys the site); auto-resolve rates each craft
by its hull's class, not its fitted items, and a lost auto-resolve does not hurt craft or
pilots. Found reading `9064f59` (0.20.0), small: as the survey battle the default
`convoy_ambush`'s optional objective *both clippers* (`count(clippers) == 2`) can never be met
by the one survey ship; a survey battle ending `killed` (the player's craft destroyed) counts
as the ship getting away, as any result other than `lose` and `retreat` does.

**Exit** of Stage 4 (both campaigns run 6 months; save/load round trips; a manual long run): both
strategy layers run six months headless (`--strategy-soak 180` at `c28fc2c`: `default` 14 of 16
topics and 47 battles, `interceptor` 4 of 71 and 1 battle, every store within its capacity in
both; at `9064f59` `default` 12 of 16 topics and 39 battles with the supply chain running —
3 facilities, 26 convoys, 134 shipped and 108 delivered — and every store within its capacity,
and `interceptor`, which has no logistics, within its capacity too), and the default campaign's run is a unit test with a save round trip
(`the_default_campaign_runs_six_months`). Outstanding: the manual long run, the `interceptor`
play-test and balance, and the open items above.

## Track A progress

App **0.21.0** (main `cb79f45`, 2026-11-21; #45), from the analysis of the player's own
`Interceptor.exe` and `xcgen.dll` (`notes/re/flight`, facts only), all as data — the default
campaign sets none of the new keys and plays as before:

- **Strategy clock** (B3): `clock:` with `speeds`, `labels`, `on_event` and `run`; `speed(n)`
  indexes it. `interceptor`: the dial's six speeds, 5 s to 1 day per second, no pause; the sixth
  hole now selects the sixth speed.
- **Energy and shields** (A3): `power.energy`, `energy_recharge`, `balance: share`.
  `interceptor`: a 1000-point pool at 0 / 7 / 10 / 15 / 22 per second, start C / C, afterburner
  100 per second.
- **Damage** (A1, A2): `damage.spread`, `armor: per_side`, `system_below`, `system_divert`,
  `difficulty`; the beam `shield_factor`; the class `protection_scale`; ships keep per-ship bank
  maxima (`shield_max`, `armor_max`). The HUD shows both armour banks (`ARMOR f/a`).
- **Flight** (A6): `flight.turning` (the original's damped turn model; per-class AI rates
  `ai_turn`) and `flight.drive` (drag; thrust × engine power × throttle / mass for the player,
  held to `MaxSpeed`; the per-class drive factor `ai_speed` for AI ships); ship, missile and
  system `mass`; `fitted: {engine: …}` and `thrust`.

Deviations revised: DEV-008 (confirmed), DEV-011, DEV-012, DEV-024, DEV-029, DEV-043, DEV-056;
new DEV-064 – DEV-073 for what is still approximated. Manual cases MT-4-57 – MT-4-62. At
`cb79f45`, **462** `#[test]` functions by a count of the sources (452 at `9064f59`).

App **0.22.0** (main `2bc263b`, 2026-11-21; #45), from `notes/re/flight` §5.1 – 5.2, all as
data — the default campaign again sets none of the new keys:

- **Bolts** (A2): `flight.bolt_inherit` (`interceptor`: `false`, the muzzle speed alone); the
  AI's lead and the HUD's lead indicator follow it.
- **Missile lock** (A5): the sensor's `lock_time`, `lock_angle` and `lock_range`
  (`interceptor`: 2.5 s, 2.5°, 3 km); `flight.lock_decay` and `flight.lock_hold` (2).
- **Guidance** (A5): the missile `lead_speed` (`interceptor`: 200 m/s); every `interceptor`
  homing type turns at 143.2°/s (2.5 rad/s).
- **AI** (A7): `skill.accuracy` and `skill.lead_range`, the state's `missile_range`;
  `interceptor`'s fighters inherit `original_attack` (cone 1.5° – 2.5° and range 2 – 2.5 km by
  level, missiles within half that and 5 s apart; Wraith, Spectre and drone trigger intervals).

Deviations revised: DEV-009, DEV-013 (resolved in `interceptor`), DEV-032, DEV-038, DEV-043
(resolved in `interceptor`), DEV-073; new DEV-074 – DEV-080. Manual cases MT-4-63 – MT-4-65. At
`2bc263b`, **466** `#[test]` functions by a count of the sources. What remains:
[Track A](plan/track-a-fidelity.md).

**Parity M1** (app 0.22.4; issue #113, RQ-C-01 – 04 and D-16 of `notes/re/parity-plan.md`, facts
from `notes/re/flight` §8): a station's hull is its chart's `HP1` alone (the X-COM base 6,000,
the alien base 5,000, outposts 3,500; DEV-056's sum resolved); `shield_pool` (one pool,
`recharge`, `on_generator_lost: keep | drop`), generator `shield_capacity`, `shielded_by_hub`
modules and `damage_model: station`, in the new `sim::stations`. `interceptor`: the X-COM and
alien bases have one 2,000 / 3,000 pool at 2 per second that drops to 0 when the last generator
falls (`keep` in 0.22.4; corrected in app 0.22.6 from `notes/re/unknowns-2026-11.md` §8, which also
gives the outposts and ore plants pools of their chart's `SD`, 1,500 / 1,000, at 2 per second); every base module is covered; the six station hubs take hull hits without
armour, difficulty factor or system hits. `default`: the Dominion outpost has a pool (its 3,600
`shields`, 5 per second, `drop`) covering its pods; the Guard station is unchanged. Manual case
MT-4-66; **474** `#[test]` functions. Not yet: the alien base's hard points (#114), the outposts'
own shield routines, `--balance` showing pools (#121).

**Parity M1, #116** (app 0.22.6; D-02, D-05, D-06, RQ-C-16, RQ-C-17 of the parity plan, facts from
`notes/re/flight` §3 – §5, §11): system `efficiency` tables (steps, `linear`, `ignore`),
`min_hit_points` and the engine's `disables_below`; beam `hit_points` and missile
`launcher_hit_points` with `damage.mounts`; `damage.system_table` and `damage.repair_order`.
`interceptor`: the original's engine, shield, flight-control, sensor and hyperdrive behaviour,
its system table (mounts 20 %, launchers 30 %, …), its repair (2 per second, 4 with a damage
control computer, hull second; nothing at 0 is repaired). `default`: unchanged. Soak
`duel-wraith` with `--soak-pilot ai` (veteran): the Lightning now survives about 98 s instead of
16 s — the Wraiths lose beam mounts to system hits (to re-measure in #121); passive runs
are unchanged (about 10 s). Manual case MT-4-67; **482** `#[test]` functions. Not yet: pilot
injury (D-08, with the pilots of #133), the flight-control wobble.

**Parity M1, #118** (app 0.22.8; D-19 – D-23, RQ-C-10 and RQ-C-23, facts from `notes/re/flight`
§5, §5.1, §9 and `notes/re/unknowns-2026-11.md` §5): AI speed requests are m/s against the drive
factor (`ai::top_speed`; throttle `v × drag ÷ S`), no AI afterburner under the drive; behaviour
keys `break_off`, `lock_cone`, `missile_chance`; skill keys `accuracy: pilot`, `pilot_clamp`,
`steer: original`, `fire_mode: pilot`; ship `pilot_grade`; `flight.pilot_grades` (look-ahead
and sprint); a scenario object's `pilot:` record. `interceptor`'s `original_attack` uses all of
them. Soak (veteran, `--seconds 180`) against 0.22.6: `duel-wraith` passive 9.7 → 22.1 s, ai 8.4
→ 14.0 s (the Wraiths' missiles now need their own lock window); `duel-pirate-lightning` passive
32.4 → 9.9 s, ai 36.9 → 9.1 s (the original steering tracks far better); to re-measure in #121.
`default`: unchanged. Manual case MT-4-68; **505** `#[test]` functions. Not yet: weapon choice,
campaign pilots in battle (#133), the miss axis.

**Parity M1, #114** (app 0.22.11; RQ-C-05 and RQ-C-07, facts from `notes/re/flight` §8.4 and §8.6,
which this change extends with the pirate turret tables and the mine rings read from the
player's exe): `modules` by `at`/`facing` and `chance`; `hard_points` and `destroyed_when`;
`minefields`. `interceptor`: the pirate base's six and the arms dealer's five laser turrets at
the original's positions (the base's each with 75 − 5 × level %), the alien base's connection
point (1,400, 124 m) and its two minefields. `default`: unchanged. Manual case MT-4-69; **519**
`#[test]` functions. Not yet: the tendrils (positions not traced), turret fire control (#115).

**#114 follow-up** (app 0.22.13; `notes/re/flight` §8.4 and `notes/re/unknowns-2026-11.md` §9): hard points
take what reaches them whole (no overflow to the hull), with `hits: direct | any` and an `explosion`;
the alien base is destroyed by hull or all four points, its tendrils placed at the model's attachment
points 1 – 3 (derived) with a 100 m radius (assumed); mine rings start from the unit X vector as the
original's; mines with `range: 0` go off on contact (the alien base's).

**Parity M1, #115** (app 0.22.13; RQ-C-06, RQ-C-08, RQ-C-09 and RQ-C-22, facts from `notes/re/flight`
§8.6, §8.8 and `notes/re/unknowns-2026-11.md` §6, plus the freighter turret set-up read from the
player's exe): `turret` states with `aim: fixed | gimballed`, `lead_speed`, `accuracy` (band,
value or `pilot`), `accuracy_factor`, `miss`, `miss_beyond`, `interval` (or `rate_of_fire`),
`interval_jitter`, `line_of_sight`, `free_fire`, `lock_time`; missile turrets. `interceptor`: the
X-COM base's turrets gimballed, the alien base's fixed, the pirate stations' with their table
values, two fixed laser turrets on the X-COM and rogue freighters. `default`: unchanged. Manual case
MT-4-70; **530** `#[test]` functions. Not yet: capital-ship turrets, missile-defence modules on the
bases (DEV-090).

**#115 follow-up** (app 0.22.14; `notes/re/flight` §8.8): both bases' turrets check their line of
sight; `aim:` turrets default to 500 ms and 2,500 m; `accuracy_unpiloted` and `accuracy_minus`; the
Phantasm, Shade, Harbinger and Spirit carry the original's turrets (the Harbinger and Spirit no
guns of their own); the freighter accuracies are S and int(S × 0.75) (the RE table's "25" and "from
the pilot" are that S's no-pilot value and factor; both readings on #115).

**Parity M1, #117** (app 0.22.14; D-03, D-04, D-07, D-11, D-14): `accumulator_shields`; beam `effect:
systems` and `repair_slowdown` with `damage.tachyon_table`; missile `damage: permeator` and
`enveloping` as the original's fore/aft chains; `power.recharge_while_burning`; `flight.link_modes:
original`. `interceptor` uses all of them (the Shade and Harbinger accumulate; the Tachyon Pulser
hits systems and slows repair tenfold). `default`: unchanged (with its one armour pool `enveloping`
lands as before). Manual case MT-4-71; **537** `#[test]` functions.

**Parity M1, #119** (app 0.22.16; RQ-C-11 – RQ-C-14, facts from `notes/re/flight` §9, §10, §12):
behaviour keys `retreat_when_disarmed`, `retreat_on_nova` and `break_time`; the pilot record's
`rank`; missile keys `fuse`, `ends_battle_after` and `warnings`; mission queries `nova_time` and
`battle_over`. `interceptor`: `original_attack` rolls the original's tables (and no longer flees
on hull damage), breaks off for 5 s − 0.5 s × level, and the `nova_bomb` goes off 60 s after
launch with the battle over 60 s later. `default`: unchanged. Manual case MT-4-72; **549**
`#[test]` functions.

**#119 follow-up** (app 0.22.19; `notes/re/flight` §10, §12): the original's break-off (`reengage_beyond`,
`reengage_chance`, `break_manoeuvre`, `break_call`); the Nova's warnings as wingman voice lines
(`line`; waves 33 – 36); `RadioLine` events voiced by the speaker or a wingman; a battle ended by
`battle_over` with no deciding objective is a draw. Then (unknowns §11): `interceptor`'s voice sets
`mpilot1` … `fpilot5` map waves 33 – 36 to the original's chatter clips (the X-COM craft speak with
`mpilot1`); the final missions' (5, 3) / (5, 1) are music stingers, played as for any won or lost
mission.

**#120** (app 0.22.19; audit D-09, D-10, D-12, D-13, D-15, D-17; `notes/re/flight` §3 – 5, §12):
beam bolts strike missiles (`flight.beams_hit_missiles`, missile `hit_points`; `interceptor` has no
point defence any more); the cloak's `drain`, `shields_off` and `no_missiles`; the original's missile
flight (`flight: original`, `pass_fuse`, `blast`, `dud_on_expiry`, `lose_lock_beyond`); `launcher_rate`
and the launchers' rounds; `flight.start_throttle`; Parallax `images`, Passive Cloaking `max_life`,
Doppelganger `retarget_every`; the pirate and corporate hulls from their own sections. D-18 (the
Patton's protection from its fit) is open: DEV-095.

**#120 follow-up** (app 0.22.20; `notes/re/flight` §3, §12): the Patton is an X-COM ship with its fit
(ShieldType3, ArmorType3, EngineType3) and `protection_scale: {shields: 3, armor: 4}` — 1,500 / 1,700
from Veteran up; `interceptor`'s `original_attack` has no `break_call` (message 7 is rejected).

**#121** (app 0.22.20; audit D-31, D-42, D-43): `--balance` fills the banks as the battle does
(difficulty, `protection_scale`, station pools), spends the energy pool at the start beam setting
before the sustained rate, and applies `player_hits`; a soak reports the first hit and hits on
friends. Re-measured with `--soak <duel> --difficulty <level> --seconds 180` (`interceptor`, app 0.22.20):
each cell is *destroyed at* (time under fire); enemies destroyed — or *lives* with the hull left.

`passive` pilot

| Scenario | beginner | experienced | veteran | genius | superhuman |
|---|---|---|---|---|---|
| `duel-wraith` | 43.5 s (35.8); 0/2 | 49.2 s (42.0); 0/2 | 21.2 s (14.4); 0/2 | 10.6 s (4.3); 0/2 | 10.1 s (3.8); 0/2 |
| `duel-spectre` | 52.3 s (43.9); 0/2 | 36.8 s (29.5); 0/2 | 18.0 s (11.2); 0/2 | 17.1 s (10.3); 0/2 | 10.1 s (3.8); 0/2 |
| `duel-phantasm` | lives, 29 %; 4/4 | 10.5 s (3.5); 0/4 | 9.9 s (3.2); 0/4 | 9.5 s (3.0); 0/4 | 9.3 s (3.1); 0/4 |
| `duel-shade` | 83.8 s (76.8); 0/2 | 10.5 s (3.7); 0/2 | 9.4 s (2.9); 0/2 | 9.2 s (2.9); 0/2 | 8.9 s (2.8); 0/2 |
| `duel-drone` | lives, 100 %; 0/3 | lives, 100 %; 0/3 | lives, 100 %; 0/3 | lives, 100 %; 0/3 | lives, 100 %; 0/3 |
| `duel-harbinger` | lives, 100 %; 0/4 | lives, 100 %; 0/4 | lives, 100 %; 0/4 | lives, 100 %; 0/4 | lives, 100 %; 0/4 |
| `duel-pirate-lightning` | 65.4 s (58.4); 0/2 | 10.5 s (3.7); 0/2 | 9.4 s (2.9); 0/2 | 9.6 s (3.3); 0/2 | 9.7 s (3.6); 0/2 |
| `duel-pirate-firestar` | 9.6 s (2.6); 0/1 | 8.6 s (1.8); 0/1 | 8.1 s (1.6); 0/1 | 7.9 s (1.6); 0/1 | 7.7 s (1.7); 0/1 |
| `duel-pirate-avenger` | 10.9 s (3.4); 0/1 | 10.1 s (2.6); 0/1 | 9.6 s (2.1); 0/1 | 9.6 s (2.1); 0/1 | 9.6 s (2.1); 0/1 |

`ai` pilot

| Scenario | beginner | experienced | veteran | genius | superhuman |
|---|---|---|---|---|---|
| `duel-wraith` | lives, 100 %; 2/2 | lives, 100 %; 2/2 | lives, 100 %; 2/2 | 24.9 s (19.3); 1/2 | 9.6 s (4.3); 0/2 |
| `duel-spectre` | 25.2 s (18.3); 0/2 | 35.6 s (29.1); 2/2 | 11.2 s (5.1); 0/2 | 17.9 s (12.2); 0/2 | 12.8 s (7.1); 1/2 |
| `duel-phantasm` | 17.0 s (10.6); 0/4 | 9.6 s (3.5); 0/4 | 9.0 s (3.1); 0/4 | 8.7 s (3.1); 0/4 | 8.4 s (3.0); 0/4 |
| `duel-shade` | 18.6 s (12.5); 0/2 | 9.7 s (3.7); 0/2 | 18.8 s (13.0); 0/2 | 9.1 s (3.6); 0/2 | 9.1 s (3.8); 0/2 |
| `duel-drone` | lives, 100 %; 3/3 | lives, 100 %; 3/3 | lives, 100 %; 3/3 | lives, 100 %; 3/3 | lives, 100 %; 3/3 |
| `duel-harbinger` | lives, 100 %; 4/4 | lives, 100 %; 0/4 | lives, 100 %; 4/4 | lives, 100 %; 0/4 | lives, 100 %; 4/4 |
| `duel-pirate-lightning` | 17.5 s (11.4); 1/2 | 9.7 s (3.7); 1/2 | 9.0 s (3.2); 0/2 | 9.2 s (3.7); 0/2 | 8.9 s (3.6); 0/2 |
| `duel-pirate-firestar` | 8.4 s (2.2); 0/1 | 7.7 s (1.8); 0/1 | 7.4 s (1.7); 0/1 | 7.1 s (1.7); 0/1 | 6.6 s (1.4); 0/1 |
| `duel-pirate-avenger` | 9.5 s (2.9); 0/1 | 9.1 s (2.5); 0/1 | 8.6 s (2.0); 0/1 | 8.5 s (2.0); 0/1 | 8.5 s (2.0); 0/1 |

**D-42 closed.** The time under fire matches perfect fire from `--balance`: a pirate Firestar
(367 dps at full fire) takes a veteran Lightning's 650 points in 1.8 s by the report and 1.6 – 1.7 s
in the soaks; a pirate Avenger 3.0 s and 2.0 – 2.1 s. The original's beams have no hit roll and its
AI leads a target that does not move perfectly, so a pilot who does not evade dies this fast in the
original too; most of the 6 – 7 s before the first hit is the approach. Alien fighters take longer
by their refire interval (500 + 60 (4 − d) ms), and on Beginner and Experienced the protection
factors stretch every fight. The `ai` pilot in the player's seat flies the enemy behaviour and dies
about as fast; the drone and Harbinger duels do not hurt the player (the Harbinger runs no attack
routine).

**D-43 closed.** `rocket-vs-saucer` and `black-comet-ambush` do engage: the saucers go for the guard
station (257 hits in 60 s at cadet) and the hot-rods for the freighter (11), not the player; the
soak now shows it (`soak::tests::default_scenarios_engage_the_players_friends`).

## Stage 5 progress

App **0.10.0** (`485d01e`, the story core), **0.10.1** (`66d0b5a`, the default campaign's serial),
**0.10.2** (`8926d11`, the X-COM Doomsday arc) and **0.10.3** (`76bda5c`, relations in battle and
the year-long soak). **366 unit tests** on macOS at `76bda5c` by a count of the sources.

| Item | Status | Where |
|---|---|---|
| Story data (`content::story`): `events` (`when`, `check`, `chance`, `do`, `choices`, `once`, `cooldown`, `arc`), `arcs`, `plans` (owner, stages, `start_when`, `every`/`chance`, `raid`, `warnings`, `complete`), `relations` (`dynamic`, `start`, `drift`, `stances`), `strategist`, `endings`, `campaign_end`, `encyclopaedia`; actions checked against `script::action::EVENT_ACTIONS` (14); queries `arc`, `plan`, `relation`, `fired`, `battles_won` | **Done** (0.10.0) | `src/content/story.rs`, `src/script/action.rs`, `src/script/campaign.rs`, `schemas/rules.schema.json` |
| Story runtime (`campaign::story`): events on their period and arc order, choices, offered missions, plans from shipments that get through, warnings and completion, monthly drift, a non-hostile faction stops raiding, aggression scales raids, the end conditions; all saved | **Done** (0.10.0; MT-5-01 – MT-5-06 not yet run) | `src/campaign/story.rs`, `src/campaign/mod.rs`, `src/campaign/save.rs` |
| Strategy screen: choices (number keys), mission offers, the ending, the **Archive** tab | **Done**, plain (0.10.0) | `src/app/strategy.rs` |
| `@keys` in strategy and story texts; a single text argument keeps its commas | **Done** (0.10.1 – 0.10.2) | `src/content/mod.rs`, `src/script/action.rs` |
| Default serial (5.9): twelve chapters, the Cartel's choice, side events, the Eclipse Engine plan, relations, strategist, four endings, encyclopaedia, the finale `eclipse_assault` | **Partial** (0.10.1; MT-5-07, MT-5-08 not yet run): bespoke chapter missions not built (chapters fly existing ones) | `resources/default/strategy/story.yaml`, `resources/default/missions/missions.yaml` |
| X-COM Doomsday arc (5.8): five messages, MacArthur, the final mission, the Doomsday plan, two side missions, endings with `@orig` keys | **Partial** (0.10.2; MT-5-09 not yet run): five of seven side missions and the `Think.ini` strategist missing; derived gates | `packs/interceptor/strategy/story.yaml` |
| Relations in battle (`flight::apply_stances`, `Ruleset::set_hostile`) | **Done** (0.10.3; MT-5-05 not yet run) | `src/app/flight.rs`, `src/content/rules.rs` |
| Year-long consistency soak (`campaign::autoplay_from`); `--strategy-soak` reports the story | **Done** for the default campaign (0.10.1, 0.10.3) | `src/campaign/mod.rs`, `src/main.rs` |
| A stance changed by a mission outcome is announced and stops the clock (`Campaign::notices`, #40) | **Done** (0.16.2, main `6b45fcb`; MT-5-11 not yet run) | `src/campaign/mod.rs`, `src/app/strategy.rs` |
| Testbed tools (#47): the **Debug** list (Ctrl+D: each arc's step, every event's fired count and whether its condition holds; *Fire now* — `Campaign::fire_event`) and `--strategy --chapter N` (`campaign::autoplay_to_chapter`, up to 1500 days) | **Done** (0.16.13, main `52e9e7f`; MT-5-12, MT-5-13 not yet run) | `src/campaign/story.rs`, `src/campaign/mod.rs`, `src/app/strategy.rs`, `src/app/mod.rs`, `src/cli.rs` |

**Gaps** (at main `76bda5c`): the default chapters' bespoke special missions are not built (they
reuse existing missions); 5.11 is not built — rival logistics, enemy supply depots and seizing
them, third-party convoys; two of the seven X-COM side missions; not built: allied factions
fighting at the player's side (the event debugger and start-at-chapter arrived in 0.16.13), the X-COM
`Think.ini` strategist values, `relation` effects on prices, relation rules, budgets and the
rest of the strategist, partial victories in either campaign's data. (Mission outcomes' `relation(…)` was fixed in app 0.12.1, main `563c93f`, and a stance change it causes is announced since 0.16.2.) **Derived**: the X-COM gates use the
`type_1/2/3_saucer_examination` topics for the guide's Wraith, Spectre and Phantasm
examinations — unconfirmed. **No play-through of either campaign has been done.**

## Stage 6 progress

App **0.11.0** (`1f183d1`, music), **0.11.1** (`2dd85dd` skins; `a7ea7b6` title cards), **0.12.0**
(`5163a57`, `644b218`, Smacker), **0.12.1** (`563c93f` volumes and the relation fix; `87b04f3`
endings' films), **0.13.0** (`a59ffce` MD2 cutscenes; `76d64d5` the X-COM opening film) and
**0.13.1** (`319a31b` MPSRC packs; `747d1e9` the comms panel) and **0.14.0** (`a18a7b4`, the main
menu and credits). **384 unit tests** on macOS at `a18a7b4` by a count of the sources.

| Item | Status | Where |
|---|---|---|
| 6.4 Interactive music: `music:` sets, `MusicPlayer` (state changes at a segment's end), the battle state from the nearest hostile, stingers, strategy music; `interceptor` loop sets by name; default music synthesised | **Partial** (0.11.0; `good`/`bad` stingers 0.16.2): no `switch:` data, `.wtl` tables, CD audio | `src/content/music.rs`, `src/audio.rs`, `tools/default_assets/music.py` |
| 6.1 Skins: colours, nine-slice panel, font; `campaign.skin`; `app::ui::Ui`; launcher and strategy screen | **Partial** (0.11.1): no screen layouts, buttons or custom panels; other screens unskinned | `src/content/skin.rs`, `src/app/ui.rs` |
| 6.8 Default presentation: the art-deco skin and panel, title cards (`card`), synthesised music | **Partial** (0.11.0 – 0.11.1): no recaps or stings beyond victory and death; no generator for other UI art | `resources/default/rules/skin.yaml`, `tools/default_assets/textures.py` |
| 6.3 Smacker decoder (`SMK2`/`SMK4`, verified on all 11 CD videos) and `VideoPlayer`; `video(…)`, `--video`; the X-COM transmissions; `Content::read_asset` | **Done** for the original's films (0.12.0); image-sequence video is MD3 | `src/formats/smacker.rs`, `src/app/video.rs` |
| Options: `audio: {music, effects}`, launcher M / V | **Done** (0.12.1); the options screen is 6.2 | `src/settings.rs`, `src/app/launcher.rs` |
| Endings' `video`; a finished campaign shows its ending on continuing | **Done** (0.12.1) | `src/content/story.rs`, `src/app/strategy.rs` |
| MD2 cutscenes: format, schema, `CutscenePlayer`, `campaign.intro`, `play_cutscene`, `--cutscene`; the default intro; `campaign.intro_video` (X-COM `animation1`, derived) | **Partial** (0.13.0): see [R-MOD-033 – R-MOD-046](../specification/requirements/modding.md#r-mod-033-cutscene-files); `harmless` does not do what it says | `src/content/cutscene.rs`, `src/app/cutscene.rs`, `resources/default/cutscenes/intro.yaml` |
| 6.2 Main menu (`app::menu`: Continue, New campaign, Battles & tools, Options, Credits, Quit), options (campaign, difficulty, physics, volumes), credits roll (`app::credits`) or film; `campaign.menu`, `campaign.credits`; `--credits`; the menu's music state | **Done** (0.14.0; save slots, Load game, the ending screen, Full screen and Controls in 0.16.14) | `src/app/menu.rs`, `src/app/credits.rs`, `src/content/front.rs` |
| 6.6 MPSRC packs (`original:<pack>.mps#<member>`); the comms panel: voices' `name` and `face`, chatter `speaker`, signal bars; default portraits and `colony_control` | **Partial** (0.13.1): no X-COM faces (clip prefixes unmapped); custom instruments not built | `src/formats/mpsrc.rs`, `src/app/comms.rs`, `resources/default/rules/voices.yaml` |

**Fixed in app 0.14.1** (main `16a9954`, from the docs review): cutscene `harmless` (bolts and
missiles hit but do no damage, `World::harmless`); films' sound follows the effects volume; a
pack-path video is found in any pack, latest first; `campaign.intro` naming no cutscene is a load
error; the default music WAVs are committed. **385 unit tests** on macOS at `16a9954`.

**App 0.14.2 – 0.16.0** (main `dcf9563`, `bf963b4`, `bb04952`, `cb4db01`, `ac7ae62`). **394 unit
tests** on macOS at `ac7ae62` by a count of the sources.

| Item | Status | Where |
|---|---|---|
| 6.1 Menu option values shrink to fit (`menu::fit_size`, never below half); the `interceptor` pack named *X-COM: Interceptor*; `check.sh` allows `resources/default/music/` | **Done** (0.14.2; MT-6-19 not yet run). `fit_size` has no unit test | `src/app/menu.rs`, `packs/interceptor/pack.yaml`, `scripts/check.sh` |
| 6.6 Ship status display (`ship_status`; R-HUD-005, a user request): X-COM A – C (by eye), the default cockpit and glass HUD in place of gauge 3 | **Done** (0.15.1; MT-6-17, MT-6-18 not yet run) | `src/hud/draw.rs`, `src/hud/mod.rs`, `packs/interceptor/rules/cockpits.yaml`, `resources/default/` |
| Console: action descriptions in the catalogue, the tablet and the keys overlay (#6, R-CON-007) | **Done** (0.15.1; MT-3-65 not yet run) | `src/input/mod.rs`, `src/remote/protocol.rs`, `src/app/flight.rs`, `web/console/` |
| 6.1 Screen layouts (`screens.<id>`, `content::screens`) and widgets (`app::widgets`) | **Partial** (0.16.0; MT-6-20, MT-4-29 – MT-4-34 not yet run): only `starmap` is laid out; `background` is not drawn | `src/content/screens.rs`, `src/app/widgets.rs`, `src/app/strategy.rs` |

**App 0.16.2 – 0.16.14** (main `6b45fcb`, `de30c2a`). **408 unit tests** on macOS at `de30c2a`.

| Item | Status | Where |
|---|---|---|
| 6.4 The `good` and `bad` stingers: a battle won or lost (on return to the map), research complete, the ending (#49) | **Done** (0.16.2; MT-6-21 not yet run). Only `interceptor` defines them: the default campaign's music has `victory` and `death` only, so nothing plays there | `src/app/strategy.rs` |
| `--check` loads voice and chatter clips, music segments and stingers, and the voice sets' faces (#50) | **Done** (0.16.2; MT-6-24 not yet run) | `src/check.rs` |
| MD2 cutscene titles and captions as text keys (the default intro's in `text/en/cutscenes.yaml`); films and cutscenes skip on a click or a gamepad's Start, A or B (`app::skip_pressed`, #65) | **Done** (0.16.2; MT-6-23 not yet run) | `src/content/mod.rs`, `src/app/mod.rs`, `src/app/cutscene.rs`, `src/app/video.rs` |
| 6.1 `screens.<id>.background` drawn on the strategy screen | **Done** (0.16.2; MT-6-22 not yet run) | `src/app/strategy.rs` |
| 6.2 Save slots 1 – 3 (`strategy::slot_path`, `save_slot`, `load_slot`, `Next::LoadSlot`), the main menu's **Load game** page (`menu::age_text`), the **ending screen** (title, text, the record, Credits / Main menu), options **Full screen** (`graphics.fullscreen`; `--windowed` overrides) and **Controls** (#48) | **Done** (0.16.14, main `de30c2a`; MT-6-25 – MT-6-27 not yet run) | `src/app/menu.rs`, `src/app/strategy.rs`, `src/app/mod.rs`, `src/settings.rs`, `src/main.rs`, `src/cli.rs` |

**App 0.16.15 – 0.17.1** (main `00c7da5`, `4c29f89`, `deba9f5`). **410 unit tests** on macOS at
`deba9f5` by a count of the sources.

| Item | Status | Where |
|---|---|---|
| 6.4 / 6.8 The default music's `good` and `bad` stingers reuse its `victory` and `death` clips; Controls returns to where it was opened (the menu or the launcher); the Load game page reads the slots' ages when it opens (0.16.15, `00c7da5`) | **Done** (MT-6-21 now applies to `default` too) | `resources/default/rules/music.yaml`, `src/app/menu.rs`, `src/app/mod.rs` |
| 6.9.1 Screen-set framework (0.17.0, `4c29f89`): `screens.<id>.widgets` entries as full widgets `{kind, rect, …}` — `image`, `button` (state images or a `label`; an action), `value`, `text` (a text key, wrapped), `list` (one of the strategy screen's lists), `map` (`shape: round`), `info`; actions `open(<screen>)`, `back`, `speed(n)`, `save`, `menu`, `testbed`; `dialog: true`; `open()` targets checked at load; `campaign.strategy_screen` names the first screen; a stack of open screens and dialogs, each scaled to the window keeping its shape, only the top one taking input; images cached; Ctrl+T or a `testbed` button switches to the single-grid testbed layout and back | **Partial** (no manual case yet). Tested by `content::screens::tests::widgets_and_actions_parse_for_the_screen_sets`. Not built from 6.9.1: the campaign `interface` keys, toggles and radio groups, labels and frames as widget kinds, keyboard and pad focus, interface sounds, image parts `@[x, y, w, h]`, the partial-set fallback; see DEV-062 | `src/content/screens.rs`, `src/content/rules.rs`, `src/content/files.rs`, `src/app/strategy.rs` |
| 6.9.2 / 6.7 The `interceptor` set, first pass (0.17.1, `deba9f5`): `packs/interceptor/rules/screens.yaml` over the original's art by reference (`original:WrappersDLL.dll#<id>`) in its 640 × 480 space — `csd` (the round star map, the minimap, the time / weekday / date / funds readouts, the six screen buttons, the time dial's six holes, the help line), `bases`, `equip_ships`, `purchase`, `manufacture`, `research`, `base_stats`, `ufopedia`, `reports`; `campaign.strategy_screen: csd`. Positions read from `Interceptor.exe`'s screen setup code are *verified*; sizes and the back buttons measured from the art are *derived*. Engine: the `weekday` and `date_long` values (`Date::weekday`), the minimap (`kind: map, source: minimap`), `--screen <id>` with `--strategy` | **Partial** (no manual case yet). Buttons are hot spots over the art until the original's sprite table (`SpritesDLL`) is read. Tested: `content::strategy::tests::weekdays_follow_the_calendar` | `packs/interceptor/rules/screens.yaml`, `packs/interceptor/campaign/campaign.yaml`, `src/app/strategy.rs`, `src/content/strategy.rs`, `src/cli.rs`, `src/app/mod.rs` |

**Gaps** (at main `16a9954`, updated at `de30c2a` and `3ea5177`): 6.5, 6.7 (the X-COM wrapper screens — a first
pass of nine screens in 0.17.1; the dialogs, the button sprites and the other screens are not mapped),
MD3 (OS video frameworks; needs the dependency/FFI evaluation first); the rest
of the cutscene format, including `harmless` per action;
`play_cutscene` ids checked only when they play; X-COM talking-head mapping; screen layouts for
the main menu, the launcher and the prompts (only the strategy screens are laid out as data), and custom cockpit instruments bound to queries;
skipping from the tablet console (the default music has `good` and `bad` stingers since 0.16.15). Since
0.16.14 the Controls screen returns to the main menu also when opened from the launcher. No Stage 6 manual test has been run.

## Parity M2 progress: text and widgets on the original screens

From the X-COM parity plan (`notes/re/parity-plan.md`, issues #122 – #128) and the playtest's
finding that text on the strategy screens was *sized differently and not aligned with the UI
elements it belongs to*. Branch `parity/m2`.

| Item | Status | Where |
|---|---|---|
| #122 RQ-UI-03/04: grid sheet fonts (`skins.<id>.fonts`, `formats::sheetfont`), the original's DrawText / DrawTextRect anchor rules (`app::text`), widget `font`, `at`, `monospace`; `interceptor`'s nine SpritesDLL fonts; the CSD readouts (D-41) and status bar in 23010 at the exe's anchors, base names in 23011, the E&P funds in its slot (D-34); the default campaign's generated `font_body` / `font_title` sheets (`tools/default_assets/fonts.py`) checked by `--check` | **Done** (app 0.22.5; MT-6-28 not yet run; DEV-081, DEV-082) | `src/formats/sheetfont.rs`, `src/app/text.rs`, `src/app/ui.rs`, `src/content/skin.rs`, `src/content/screens.rs`, `src/app/strategy.rs`, `packs/interceptor/rules/skin.yaml`, `screens.yaml`, `resources/default/rules/skin.yaml` |
| #123 RQ-UI-05/06, D-32 – D-40: captions from their control's rect (`app::caption`: TextButton, capsule, check row, dialog stacking); the engine's 6 px caption font `builtin:small` with the exe's advances; skin `text_button` and `dialog`; lists in sheet fonts with their own title, row, detail and button rectangles (`draw_list_art` replaces `draw_panel` on the original screens; Research on its 34 px slots); base names centred; prompts as message boxes in both campaigns; `--notice` | **Done** (app 0.22.7; MT-6-29 not yet run; DEV-083, DEV-084) | `src/app/caption.rs`, `src/content/smallfont.rs`, `src/app/strategy.rs`, `src/app/widgets.rs`, `src/content/skin.rs`, `src/content/screens.rs`, `packs/interceptor/rules/{skin,screens}.yaml`, `resources/default/rules/skin.yaml` |
| #124 RQ-UI-13, D-33/D-35 – D-38: the compact list box (`app::listbox`; list `style: compact`, `columns`, `bar`, `up`, `down`): rows a line + 2 apart and `round((h − 7)/(lh + 2))` of them, columns from the LangFile header templates with cells for market, factory and hangar, "...", the pulsing bar and pressed amber, scroll arrows with the original's images that fire on press and repeat 20/5 ticks; sprite colour key `0x03FF` | **Done** (app 0.22.9; MT-6-30 not yet run; DEV-086) | `src/app/listbox.rs`, `src/app/strategy.rs`, `src/content/screens.rs`, `src/content/mod.rs`, `src/formats/tga.rs`, `src/check.rs`, `packs/interceptor/rules/screens.yaml` |
| #125 RQ-UI-01/02/07/08: `original:sprite#N(+k)` from the exe's sprite table (`formats::spritetable`, `Content::sprite`), corner-colour keying; buttons with consecutive state sprites (`images.sprite`, `states`), `centre`/`pos` placement, firing on release (`fire_on_press`, `repeat`), radio `group`/`selected`, `kind: check`; `interceptor`: CSD screen buttons, Bases side buttons, E&P category radios and production button, Equip Ships tabs | **Done** (app 0.22.10; MT-6-31 not yet run; DEV-087) | `src/formats/spritetable.rs`, `src/app/button.rs`, `src/content/mod.rs`, `src/content/screens.rs`, `src/formats/tga.rs`, `src/app/strategy.rs`, `src/check.rs`, `packs/interceptor/rules/screens.yaml` |
| #127 RQ-UI-14/15/16, RQ-S-18: the history stack (`app::history`: home clears, no duplicates, 29, `menu(x)`, `replace(x)`, dialogs); `screens.<id>.clock` (the CSD runs it, the rest pause) and `history`; message boxes with the fill surface and capsule buttons (`dialog.fill`, `capsule`, `frame`); `clock.notices: ask` with `notice_buttons` (OK / OK (5 secs)); `interceptor` close buttons on the art's top-left X | **Done** (app 0.22.12; MT-6-32 not yet run; DEV-089) | `src/app/history.rs`, `src/app/caption.rs`, `src/app/ui.rs`, `src/app/strategy.rs`, `src/content/{screens,skin,strategy}.rs`, `src/content/rules.rs` (one constructor), `src/check.rs`, `packs/interceptor/rules/{screens,skin}.yaml`, `packs/interceptor/strategy/campaign.yaml` |
| #126 RQ-UI-09 – 12: interface sounds (`sounds:` names as `SoundKey::Ui`; skin `sounds`, widget `sound`; prompts' open and button sounds), hover help (`tip`, skin `tooltip`, `app::floater`), `kind: anim` lamps and animations (`frames`, `interval`, `with_clock`), speed buttons lit by the clock, `clock.first_key`; `interceptor`: the original's sound table, CSD help keys, the dial's holes, lamps and globe, the corner and status lamps | **Done** (app 0.22.15; MT-6-33 not yet run; DEV-092) | `src/app/floater.rs`, `src/audio.rs`, `src/app/strategy.rs`, `src/content/{screens,skin,strategy}.rs`, `src/check.rs`, `packs/interceptor/rules/{screens,skin}.yaml`, `packs/interceptor/strategy/campaign.yaml`, `resources/default/rules/skin.yaml` |
| #127 follow-up (RE of MsgBox.cpp): the original's message box (`app::msgbox`: size, frame kit tiled with corners last, fill, per-style insets, padding, rounding and live pieces, button rows and offsets; `dialog.kit`, `frame_style`, `fill_large`); notices tagged by kind and `clock.ask_for`; the UFOpedia exit (control 106) | **Done** (app 0.22.15; DEV-089 updated) | `src/app/msgbox.rs`, `src/app/caption.rs`, `src/campaign/{mod,logistics,story}.rs`, `src/content/{skin,strategy}.rs`, `src/app/strategy.rs`, `packs/interceptor/rules/{skin,screens}.yaml`, `packs/interceptor/strategy/campaign.yaml` |
| #127 fixes: text and buttons kept in the box; then, from the re-read (§4.2, §4.6), the style per dialog kind (`dialog.kits`, `dialog.styles`), the exe's button rows and the 242 / 250 kits for several rows, no growth and no clip for long text | **Done** (app 0.22.17; DEV-089 rewritten) | `src/app/msgbox.rs`, `src/app/caption.rs`, `src/app/widgets.rs`, `src/app/strategy.rs`, `src/content/skin.rs`, `packs/interceptor/rules/skin.yaml` |
| #127 fill: centred on and clipped to the text rect, under the frame (§4.8); the RE's worked one-line style-1 box as a unit test | **Done** (app 0.22.18) | `src/app/msgbox.rs`, `src/app/caption.rs` |
| #127 multi-row buttons (§4.9): rows by the running sum of (width + 10), `~` full-width buttons, the style change after the on-screen push (boxes may overhang), the two-row worked example as a unit test | **Done** (app 0.22.21) | `src/app/msgbox.rs`, `src/app/caption.rs` |
| #127 content width past 465 px of buttons: the buttons that fit + 10 (§14.1) | **Done** (app 0.22.22) | `src/app/msgbox.rs` |
| #128 D-39 map hover labels (`labels:`, `app::maplabel`), star-class icons (`star_classes.<id>.icon`), D-28 star names from `starcorp1.txt` (`names: [original:<file>/<section>]`), D-29 no negative zero (`campaign::shown`), D-26 the UFOpedia databank, D-27 the six status reports, D-30 Equip Ships' ring sockets (`slots`); default: hover labels on the starmap, six reports and databank in the grid | **Done** (app 0.22.17; DEV-094; MT-6-34). Not built: zoom levels 0 / 1 / 2 and the original's map transform, the reports' graphs, the Bases module plan | `src/app/maplabel.rs`, `src/app/strategy.rs`, `src/content/screens.rs`, `src/content/strategy.rs`, `src/content/mod.rs`, `src/campaign/mod.rs`, `packs/interceptor/rules/screens.yaml`, `packs/interceptor/strategy/campaign.yaml`, `resources/default/rules/screens.yaml` |
| #128 follow-up (§13): report graphs (`graph` widget, `app::graph`; campaign month history and activity, saved), activity maps, finance series; Equip Ships' sockets as icons only; the verified scroll arrows of Bases, Base Stats and the UFOpedia; the CSD's zoom levels 0 / 1 and the level-2 star picture; the original's galaxy (`system_counts`, nine star classes by the roll table, portraits) | **Done** (app 0.22.21; DEV-094 rewritten; MT-6-35). Not built: the view knob, the item icons' table, planets per system (#130), the UFOpedia article scroll | `src/app/graph.rs`, `src/app/strategy.rs`, `src/campaign/mod.rs`, `src/campaign/save.rs`, `src/content/screens.rs`, `src/content/strategy.rs`, `packs/interceptor/…` |
| #128 follow-up (§14): the CSD view knob (`knob` widget) and base pictures; Bases' three panel buttons (`list(prev|next|act)`) in place of arrows; item icons in the sockets; black holes placed as the original (`black_hole_spacing`); the report axes (`y_range`, 22 months, years); legends kept in their panel | **Done** (app 0.22.22; MT-6-36) | `src/app/graph.rs`, `src/app/strategy.rs`, `src/content/screens.rs`, `src/content/strategy.rs`, `src/campaign/mod.rs`, `packs/interceptor/…` |
| #128 last RE answers: probe icons; the knob's lamps under its frame (verified); Bases' close panel hides the side panel (`panel:`, `hide` / `show`, sndSlideSide, add-module 202); the activity reports from the original's incursions on a 16 × 16 grid per month (`ActivityCell`, saved) | **Done** (app 0.22.23) | `src/app/strategy.rs`, `src/campaign/mod.rs`, `src/campaign/save.rs`, `src/content/screens.rs`, `packs/interceptor/rules/screens.yaml` |

Not yet: map labels in the TrueType font (#128); the list box's spinners, row icons, blinking
rows and sounds (DEV-086); the TextButton end caps and `enabled_when` (DEV-087); the message box's opening animation and progress row (DEV-089). The default campaign has no
screen set: its sheet fonts show in its dialogs only.

## Parity M3 progress: strategy logic

**#130** (app 0.22.24; RQ-S-07; strategy README §3.2, §6.3; unknowns §13.5): `interceptor`'s sensors scan
2,000 / 4,000 / 6,000 map units and the hub nothing; `raids.<id>.react_on_detect` (alien raids 25 +
10 × level %) turns a seen contact on the base that saw it; `star_classes.<id>.planets` gives
generated systems their planets (the original's per-class table, read from the exe). A 90-day
`interceptor` strategy soak: 4 battles, 3/71 topics, 0 craft left (D-24 is #134's). DEV-096.

**#129** (app 0.22.25; RQ-S-02, RQ-S-03; strategy README §2.4, §4.2; unknowns §11.2): a finished topic
earns `research_model.score_by_level` at its `level` (`interceptor` 250 / 250 / 500 / 750);
artefact-gated topics (`requires_item`) open once a won battle recovers their item through the
raid's `salvage_items` and a `goodies` chance (`interceptor` inherits the original's `*Goodies`
tables), and close when the item leaves the stores; `requires_all` adds Nova Bomb's five extras.
`default`: a Dominion power cell from saucer raids opens *Power cell analysis*. DEV-097.

**#131** (app 0.22.26; RQ-S-04/05/06; strategy README §2.2 – §2.3): corporate outposts as campaign
objects (`outposts:`, `campaign::outposts`, saved): monthly income from their OPPs at the
exchange rate and funding, the funding drift by each system's month scores, withdrawal under 3 %,
growth after a good month; every score goes to its system or a pool. `interceptor`: three
starting outposts in place of its flat corporate income, the marker 916 on the map, the Outposts
report lists them; `default`: one colony beside the stipend. DEV-098.

**#129 follow-up** (app 0.22.27; unknowns §15): the exe's artefact table — eleven topics need an item
(`requires_item` may list a launcher and its torpedoes), the others open on battle events
(`unlock_on`, `complete_on`: `destroyed(<class>)`, `captured(<class>)`, `won(<raid>#<n>)`), salvage
follows the destroyed ships' fits (`salvage_fits`; battles now report `destroyed(<class>)`); the
saucer, probe and drone artefact items are gone. DEV-097 rewritten.

**#132** (app 0.22.29; RQ-S-08/09/16; README §2.5, §3.1 – §3.2): a new base's price from its template
(`price_share`, `hub_cost`), `centre_distance(s)` for placement, the hub's `hull` and its `repair`
over time (`strike_damage` from unopposed strikes), production by outpost technicians
(`manufacture:`). `interceptor`: 0.75 × (1.5M + the template), 29 days, 8 bases (20 until app 0.22.63), within 5,850 of a
base and 30,000 of the centre, 6,000 hull, technicians; `default`: a 4,000-point hull. DEV-100.

**#129 probes** (app 0.22.30; unknowns §15.3): raids' `kinds` and the event `kind(<kind>)`; the
alien probe raid's seven probe types, of which the sensor, intel jammer and comm jammer probes open
their topics. DEV-097 updated.

**#135** (app 0.22.31; RQ-S-12/13/14/15, D-25; README §4.3, §6; unknowns §11.2, §12.2): the alien
messages intercepted after battles by month and prerequisites (the topics hidden until then);
events' `delay` (the MacArthur 24 – 48 hours later) and `check: scheduled`; the side-mission
scheduler (`side_missions:`); the aliens' treasury and tech level (`strategist.economy`,
`alien_tech`); aggression from 0.7; the Doomsday piece counts. Not built: alien bases, their
raid planner and expansion. DEV-101.

**#137** (app 0.22.33; RQ-S-19/21/22/28; unknowns §2, §12.6): deliveries by the outposts' freighters
(`shipments:`: queued, 100-unit loads in order, travel, unloading and refuelling, ships without a
bay refunded), map speed by mass (`speed_by_mass`, hull and item `mass`, engines'
`strategic_factor`), versioned save sections (`save::SECTIONS`). `interceptor`: the original's
values and slower raids by fleet mass; `default`: colony freighters. Not built: the aliens'
harassment of freighters (#139). DEV-103.

**#140** (app 0.22.39; RQ-C-21, RQ-UI-19/20): joining an off-screen battle (`Act::JoinBattle`: the
info panel, the Contacts list, a second click on the contact); the base hull (value `base_hull`,
the Bases rows) and craft condition (the hangar rows); the map's `markers` — bases with a build
bar, the rival's known bases and outposts, freighters in flight (`Campaign::freighters_in_flight`,
for #141 to extend), battles under way — and their hover labels. MT-6-38.

**#147** (app 0.22.50; a playtest of 0.22.48): the ship status display drew an outline aeroplane
in the middle of the shield rings, over the craft the original cockpit art paints there. New
cockpit key `ship_status.craft_art` (the art region, redrawn tinted by the hull) with the three
X-COM regions measured from the art (derived), and class key `silhouette` (an image of the craft
from above) for cockpits without such art. The `default` campaign's comet, meteor and
thunderbolt get silhouettes generated from their models (`tools/default_assets/silhouettes.py`).
The outline remains the last fallback. MT-6-42.

**#146** (app 0.22.49; a playtest of 0.22.48): impacts sent a station spinning. Collisions were not
the cause (a station is immovable there); every class had a pilot under `damage.pilot_injury`, so
fighter hits and rams killed the station's "pilot" and `hurt_pilot` made it a tumbling wreck. The
original injures pilots only on ship objects (rt type 1; flight notes §4.2, §8.3, verified). New
class key `crewed` (default by kind: fighters, freighters, capitals, drones); a static class is
anchored even when crewed. Checked: a fighter's ram leaves a capital ship or a freighter (radius
cubed: 125 × the mass at 5 × the radius) nearly unspun. Unit test
`fighter_impacts_leave_stations_and_heavy_hulls_steady`.

**#145** (app 0.22.47; a playtest of 0.22.46): the CSD's dial globe listed only rows 918 – 929, a
quarter of its 48-frame turn, so it looped a quarter turn every 0.8 s (too fast, frames missing);
it now lists 918 – 965 and sits 15 px higher, at (562, 289). The picture level (level 2) draws the
map's black disc before the star or base picture, so the scope is black around it. Frame timing
checked: every animation is per frame from the 60 Hz tick clock (wall time), never advanced per
call — lamps 4 ticks over 10 frames (verified), status lamp 6 ticks, level-2 pictures and the globe
4 ticks. `--map-level N` opens the CSD at a zoom level for screenshots. MT-6-40.

**#142 screens** (app 0.22.46): the rival's known bases and outposts are selectable (`Sel::Alien`);
their info offers **Attack** (`Act::Attack`, the current base's ready craft, `Campaign::assault`),
and on the CSD a second click on the selected place runs it. `--screen testbed`. MT-6-39.

**#133** (app 0.22.28; RQ-S-10, RQ-S-11, RQ-C-10's campaign link, RQ-C-23, D-08; strategy README §5,
flight README §4.2, with the generator, salary and bracket tables read from the exe): `pilots.generate`,
`pilots.health`, the periodic `pilots.training`, the salary table and `stat_max`; `damage.pilot_injury`
in battle; the campaign hands the flying pilot's record and health into a battle and takes the health
back; `grade_rise` with `World::campaign_month`. DEV-099. Note for RQ-C-23: the generator's stat
bonuses are indexed by the pilot's **rank**, not its grade (tables 0x65f0a8…0x65f0c0 are read with the
rank just rolled); the grade only picks the Psionics range (0 – 100, 0 – 9, 0, 50 – 79, 45 – 69,
75 – 99 for grades 0 – 5).

**#134** (app 0.22.32; RQ-C-18/19/20/21, D-24; flight README §13 – 14): `auto_resolve:` runs an
auto-resolved interception as the original's hourly simulation (`campaign::autoresolve`), in game
time, with the station's part at a base; `craft_damage:` keeps battle damage on craft (flown or
not) and on the base's hull; `Campaign::join_offscreen` stops a running battle with its damage; the
autoplayer fights off-screen and rebuys a hull when it has none. The original's simulation has no
system hits, so it never disables or captures a ship: the soak's story still waits for a captured
saucer. `interceptor` `--strategy-soak` (app 0.22.32, seed 7):

| Days | Battles | Off-screen won / lost | Craft lost | Craft at the end | Topics |
|---|---|---|---|---|---|
| 30 | 4 | 1 / 1 | 2 | 1 | 1 / 71 |
| 90 | 11 | 4 / 1 | 2 | 1 | 3 / 71 |
| 180 | 28 | 12 / 1 | 7 | 1 | 5 / 71 |
| 365 | 52 | 21 / 2 | 12 | 1 | 13 / 71 |

D-24 closed: the soak keeps a craft and fights 52 battles in a year (it lost them all by day 30
and fought one). DEV-102.

**#139** (app 0.22.34; RQ-S-23 – 26; unknowns §2.4, §3, §11.3, §12.1 – 12.2): `alien_bases:` and
`campaign::aliens` — the rival's A and B bases and outposts as saved campaign objects (save section
`aliens`), ship queues, the 20-hour expansion and 5-day re-founding, 25-day outposts, the raid planner
sending raids from its A bases, the freighter harassment check, the outposts' income, and
`plans.<id>.work` for pieces built by the outposts (not enabled in `interceptor`). DEV-104.
`interceptor` `--strategy-soak` (seed 7):

| Days | Battles | Alien bases | Ships queued | Alien outposts | Alien tech | Doomsday fund |
|---|---|---|---|---|---|---|
| 30 | 0 | 2 (A) | 12 | 2 | 1 | 273,375 |
| 90 | 6 | 2 (A) | 12 | 4 | 1 | 820,125 |
| 180 | 17 | 2 (A) | 12 | 5 | 3 | 3,143,813 |
| 365 | 45 | 2 (A) | 12 | 5 | 3 | 7,927,875 |

No B base in the first year: none of the original's triggers holds (5 outposts are fewer than
3 × 2 bases; ⌊month / 8⌋ first exceeds 2 in month 24).

**#139 follow-up** (app 0.22.35; unknowns §12.2 corrected): piece work by the rival's **technicians**
(10 + 10 per platform per alien outpost) at the 20-hour update; `interceptor`'s Doomsday pieces are
built that way instead of the convoy rolls. `--strategy-soak 900` (seed 7, rules at Veteran: 70,000
technician-hours a piece): the plan begins with the first alien message (about day 272); the pieces
complete on days 287, 301, 316, 330, 345, 359, 374, 388, 403, 418, 433, 447, 462, 476, 491, 505,
520 (200 technicians), 533, 545 (240), 556, 567, 577, 588, 598 (280) and 607 (340), about 14 days a
piece at first and 10 at the end as the rival's outposts grow to 18; the last shipment lands and the
campaign ends with `doomsday_complete`.

**Difficulty fix** (app 0.22.36, #139): `per_level` values resolve when the content loads, so the
content must be at the campaign's level. New Game and the menu's difficulty choice already agree
(the choice reloads the content); loading a save played at another level now reloads the content
at the save's level first (`save::difficulty_of`), and `--strategy-soak` starts its campaign at the
content's level (`--difficulty`, else the default) instead of level 1.

**#143** (app 0.22.38, test tooling): `--soak-fleet` and `--soak-capture` for `--strategy-soak`;
the automatic player keeps its fleet and researches event-opened topics first. `interceptor`
Veteran, 365 days with `--soak-capture`: the Type 1 and Type 2 saucer examinations are researched
on days 122 and 192 (never without the flag); 3 craft at the end. The Doomsday arc still waits on
the first alien message (5 % per won battle at Veteran, none in this seed's first year); in 730
days it comes, and the Doomsday completes (day ≈ 700) before the second message's prerequisites.

**#141** (app 0.22.41; RQ-S-19, RQ-S-23, unknowns §2, §3.3, §11.3): `Campaign::freighters_in_flight` (the freighters
in flight, one source for the map and the rival's hunts); a harassed freighter gets a raid after it (`raids.freighter`)
that the player can intercept; raid sizes and escorts by alien tech (`raids.sizes`, `escorts`) size
the battle; hired pilots travel as shipments. DEV-105. `interceptor` `--strategy-soak` (Veteran,
seed 7): 90 days 9 battles, 180 days 24, 365 days 57, 3 craft at the end; no freighter passed near
the rival's places in this seed's year.

**#142** (app 0.22.44; unknowns §3.4): the player attacks the rival's bases and outposts
(`alien_bases.assault`, `Campaign::assault`; a win removes the place and its technicians), the A
bases' scouts, hangar growth and the queue by hangars; `--soak-assault` for soaks. DEV-106. A
730-day `interceptor` soak (Veteran, `--soak-assault --soak-capture --soak-fleet 6`): the first alien
message on day 103, the Doomsday warning on day 227, the Doomsday complete before the second
message (the automatic player rarely has two crewed craft free, so it attacks no outpost); the
story cannot be won by the automatic player.

**#141 follow-up** (app 0.22.45; unknowns §16): hunters from the nearest A base with 3 queued, taken
from its queue (3 / 4 / 3 / 4 / 5); the base case's own chance (25 + 10d %); meeting within 600 is a
battle (the hourly simulation, freighter against the raid; the player can join or intercept), the
cargo lost only if the freighter is destroyed; `Campaign::battle_rules` lets the campaign start that
battle itself. DEV-105 revised.

**#144** (bug, app 0.22.48): content reloads in the app bundle (D, Tab, the Options campaign and
difficulty rows). The likely cause of "no content packs found": `tools/build_bundle.py` deleted and
rebuilt `dist/<app>` in place, so a copy running from `dist/` lost its Resources; the bundle is now
built beside it and renamed into place. Also: pack folders resolve to absolute paths; a failed
reload keeps the content and its screen and names the folders searched; Options Left steps back
and Right forward, and the selected row survives the reload. Manual test MT-6-41.

**Screens, third round** (app 0.22.51 and 0.22.52; #101, #102, #104 – #107; branch `strategy/screens`): order forms
(purchase, sell, transfer, manufacture), hiring, assignment and hard-point fitting on the original's
screens, turning 3D views (`kind: model`), the base drop-down, the three base view modes, base
statistics pages, the UFOpedia's nine categories with pictures and articles, new bases started from
the map. Unit tests cover the orders, the overlays, the databank and the list sources; clicking through them is
manual test MT-6-43, not yet run.

**Screens, fourth round** (app 0.22.53 – 0.22.55; #108, #109, #110; branch `strategy/screens`): a
briefing and a debriefing around campaign battles; the main menu as a pack's screen, with the
original's title screen for `interceptor` and the mouse in every menu; the default campaign's own
set of screens with generated art. Checked by unit tests, `--check` and screenshots of the screens.
Clicking through them, and the debriefing after a real battle, are manual tests MT-6-44 to MT-6-46,
not yet run. App 0.22.56 adds the options and the simulator as screens in both campaigns (DEV-107,
MT-6-47). App 0.22.57 (#100) adds the launch dialog, the limit of craft per mission, and orders to a
squadron on the map (`Campaign::recall`, `redirect`; MT-6-48). App 0.22.58 adds `--click`, which plays
clicks on a screen, and fixes what the first such pass found: two quick clicks on a `+` also bought one
item at once, a long prompt ran off the original's screen (DEV-108), pilots shared names (DEV-109), and
the `default` prompts' buttons and notices were in the plain style. That pass went through ordering,
selling, hiring, fitting, research, the launch dialog, the interception prompt and the briefing up to
the flight; it does not replace the manual cases, which are still to be played. App 0.22.59 (#100) gives research
news and transmissions their buttons to the research screen and the encyclopaedia; the transmission's
film plays full screen before its prompt. App 0.22.60 adds the flight loading screens to both campaigns
(`app::loading`, MT-6-49). App 0.22.61 (#101, #103, #105) adds names for ships, bases and pilots, saved
ship configurations and the button that dismantles a base (MT-6-50). App 0.22.62 gives the default
campaign's reports their own colours (`chart`) and its base status its values, keeps the line breaks in
prompts, adds `--seed`, and ends the rare abort at start-up (the glyph atlas, see
[Presentation](architecture/presentation.md#the-glyph-atlas-at-start-up-hudglyphs)). App 0.22.63 lets `--click` work the
menu, the options and the simulator too, and limits X-COM to the original's 8 bases. App 0.22.64 adds
`--battle-result`; with it the way from the map through interception, briefing, loading, battle and
debriefing back to the map was run in both campaigns (the battle itself not flown). The original's campaign start
screen (27) is left out: three buttons without a text over a title picture, whose use was not traced.

**Keyboard and gamepad on the strategy screens** (app 0.22.65; #98, #99; branch `strategy/focus`): a focus
over every control of both campaigns' screens and prompts (`app::focus`), and a click on the minimap
centres the map. Checked by unit tests and by `--keys` runs in both campaigns; no gamepad was used, and
manual test MT-6-51 is not yet run. Left out of R-UI-014: rebinding these keys, a pack's own `focus`
order and a skin's `focus` image. Left out of R-UI-010: the main map's view marked on the minimap.

**Tablet console on by default** (app 0.22.66; user request; branch `strategy/remote-address`): the options
page of both campaigns shows the console's address and pairing code and switches it on and off. Checked by
unit tests (a real socket is let go, the port reused) and scripted clicks; manual test MT-6-52 not yet run.

**Portraits and report months** (app 0.22.67; #103, #106; branch `strategy/portraits-periods`): the default
campaign's roster and recruits show painted portraits in a ring, with the craft beside it to assign them to;
both campaigns' reports can be turned to any month. Checked by unit tests and scripted clicks; a second page of
portraits was not seen (quarters hold six at the start), and MT-6-53 is not yet run.

**Combat checked against the original again** (app 0.22.68; user request; branch `combat/accuracy`): missile
drag and launch, ECM, cloak, collisions, pilot injury, reactions to hits and the aliens' and pirates' fits
were read from the program and corrected (DEV-110). New keys: missile `drag` and `side_thrust`, system
`every`, `strength_per_level` and `lock_factor`, `flight.collision` damage, `pilot_injury.destroyed`,
behaviour `dodge` and class [`fits`](../modding/reference.md#fits). `--soak` takes `--seed`. Checked by unit
tests and by simulated duels; not flown by a person (MT-6-54). Not compared in this pass: turrets, stations,
mines, freighters and off-screen battles.

**Knock-back and the Psi Blaster** (app 0.22.69; branch `combat/psi-knockback`): hits of heavy beams and
missiles shove ships by their mass (`knock`), and a [`psi`](../modding/reference.md#psi-beams) beam makes an
AI pilot turn on its side, panic or flee (new module `sim::psi`). The Phantasm has its Psi Blaster turret;
the default campaign's Dominion gets a hypno ray. AI pilots that fire "all mounts" now fire all of one
type, as the original. Checked by unit tests and simulated duels; not flown by a person (MT-6-55).

**Load page, credits and endings as screens** (app 0.22.75; #109, #110; branch `strategy/pages`). Both campaigns
draw these three on [screens of their own](../modding/screens.md#the-load-page-the-credits-and-the-endings): a flight log,
a picture palace and two last reels in the default campaign; the original's load box and message box, and its credits
picture, in `interceptor`. The X-COM endings play the original's films, found in the program (DEV-055). A credits film that is
missing no longer leaves the button without effect, and an ending reached through a decision plays its film too. Not played
by a person yet (MT-6-65).

**The MacArthur and the final missions** (app 0.22.78; branch `campaign/macarthur-finale`). X-COM's MacArthur is a
[capital ship](../modding/capital-ships.md) that the story delivers, and the last mission has the original's
two parts, with a Nova Bomb, a way home and its third ending film (DEV-114). The default campaign's finale has two parts as
well. Story missions can [wait](../modding/story.md#actions) for the player. *Found on the way*: only the
first craft of a squadron had flown a campaign battle; now all do, each with its own fit, damage, pilot and fate. A dismantled base's
craft no longer move to a ship without a hangar. *Measured*: with the computer flying a squadron of five
Super Avengers, the X-COM mission's first part is lost within about a minute on Beginner, Veteran and Superhuman (the levels tried), mostly to the Phantasms; the enemies' numbers are the original's. How hard it is for a person is
not known. Not played by a person yet (MT-6-70 to MT-6-72).

**Playtest fixes, probes and the manual review** (app 0.22.79; user playtest; branch `fix/strategy-playtest`). X-COM's Bases
screen has its dial, rotate pad, mode switch and exit key, and its modes point modules out; the UFOpaedia has its arrows; the
chosen socket of Equip Ships has no grey fringe. [Probes](../modding/strategy.md#probes) are new in both campaigns, with buttons
for them and for a mission whose target is picked on the map. A star's menu opens its base. *Found on the way*: a black hole
could be placed on the player's first system. The game *exiting when a mission starts*, as reported, was **not reproduced** in
20 battles started from the briefing; a crash now leaves a `crash.log`. The pack was compared with the printed manual
(DEV-117). Not played by a person yet (MT-6-73 to MT-6-75).

**Fuel, patrols and production priorities** (app 0.22.80; from the manual review; branch `strategy/flight-rules`). Craft
turn back after 24 to 48 hours, slower; they can patrol a point and see what comes near; orders in flight need the base's
Communications module; and jobs share the workers by priority. All four were traced in the original program. The special
system that gives 60 hours of flight is not identified (DEV-118). Not played by a person yet (MT-6-76, MT-6-77).

**Capital ships, colony ships and prisoners** (app 0.22.77; user request; branch `strategy/capital-ships`).
The default campaign sells carriers, destroyers and frigates: bases that move, fitted out at a base, attacked
module by module. Settlers come from Earth and may be robbed or carried off; prisoners are found by
agents and fetched with a transport ([guide](../modding/capital-ships.md)). Seven new missions. *Found on the way*:
the turrets of a large ship or station could shoot their own hull, and the *Defend the station* mission had been lost
to that; now they hold fire, raiders keep some craft on the station, and it has fewer hit points. X-COM's
MacArthur is still an item of its story, not a ship. Not played by a person yet (MT-6-67 to MT-6-69).

**Supply traffic, layout option and rebindable screen keys** (app 0.22.76; #99, #111, #98; branch
`strategy/traffic-layout-keys`). The map can show every supply ship's route and arrival time, and the
minimap marks the main map's view. *Options › Strategy layout* chooses the campaign's screens or
the single screen, per campaign; the latter's data key is now `testbed_layout`. The keys and
buttons of the campaign's screens are actions of the controls menu; a screen may give its own
`focus` order and a skin its frame. Not played by a person yet (MT-6-66).

**What the audit had left** (app 0.22.74; user request; branch `chore/pack-values`). *Values*: about forty that were
fixed in the code are pack keys with the same defaults
([`flight.ai`, `flight.missiles`, `flight.physics`](../modding/reference.md#flightai-flightmissiles-and-flightphysics)
and five in the systems and strategy sections); seeded battles give the same results as 0.22.73. *Wording*: what the strategy
texts call the two sides is [`words:`](../modding/strategy.md#words), so the default campaign no longer speaks
of aliens and X-COM. *Screens*: no copy of the screen's layout and no unused list per frame; two packs' pictures of the
same name no longer mix; the chosen craft stays chosen when another is lost. *Long functions*: split into
helpers without a change in behaviour. *Briefing* (user report): the names under the ships are wrapped to their own columns,
and the mission's name moved from its plate to the display. *Decoys*: a missile with a `pass_fuse` and no `blast` that passes a decoy
no longer damages the ship it was fired at. Not played by a person yet (MT-6-63, MT-6-64).

**Code audit** (app 0.22.73; user request; branch `chore/audit`): four reviews of the whole code, and fixes with tests.
*Tablet server*: limits on wrong codes, connections and queues, and only its own page may connect. *Files*:
settings with a mistake are never overwritten, files are replaced whole, and damaged models, sounds, images, YAML
and saves give errors instead of crashes. *Battles*: a mission no longer forgets a destroyed ship when another
arrives, and minefield mines are live. *Campaign*: ejected pilots return to duty, component-built ships wait for a
bay instead of earning money, a topic finished by other means frees its base, and a convoy under attack is asked
about again after loading. *Screens*: gamepad everywhere, Esc closes a drop-down, Enter on the map no longer
orders from a hidden list. Every public item is documented; large test modules have their own files. Values, wording
and long functions it had left were dealt with in 0.22.74 (above). Not played by a person yet (MT-6-62).

**The original's reactions** (app 0.22.72; user request; branch `ai/original-reactions`): alien ships shoot down
Nova Bombs in flight, may destroy a mate that was shot helpless, and Wraiths and Spectres break off from a missile;
a freighter's escorts choose as the original's do. At least one raider always attacks an outpost or mining
platform. New keys `goal: {at_least, near_me}`, `intercept`, `flight.finish_own`. The limit of raiders on a
target now holds when several choose at once. Not flown yet (MT-6-60, MT-6-61).

**Raids that go for their target** (app 0.22.71; user request; branch `ai/mission-rules`): which mission uses which of
the original's target rules is traced (flight README §17.2) and in the X-COM pack: raiders on a base, outpost or
mining platform split between it and the ships by level, and escorts stay with their freighters. New mission keys
`goal: {chance, attackers}`. Not flown yet (MT-6-60).

**Pilots with a purpose, and the secret war** (app 0.22.70; user request; branch `ai/pilots`): AI pilots have
[personalities](../modding/behaviours.md#personalities-pilots-that-differ), goals with a leash, flights that break
and form up again, and a limit on attackers. Measured in the default campaign with the computer flying the
player's ship: at the easiest level the nearest enemy is now typically 340 – 570 m away in duels, where it was about
1,000 – 1,130 m. Four intelligence missions and [`intelligence:`](../modding/story.md#intelligence) tables were
added, with raids that are tracked beyond radar range. New key **V**: nearest attacker. Checked by unit tests and
simulated battles; not flown by a person (MT-6-57 – 59).

**The strategy screens as in the original** (app 0.22.81; branch `strategy/flight-rules`). The star map has a sky,
a view ball, object lines and a system view; its questions stand in boxes beside it. The trade, crew, fitting, bases
and research screens follow the original's layout. Weekly and monthly reports, the briefing display and the
debriefing table are built, with rating. In battle, beam bolts, the cockpit's instrument pictures and the skin's mouse
pointer are new. Saves record what their numbers mean. All of it is pack data. See DEV-119 on. Not played by a person
yet (MT-6-78 on).

**Orders to one wingman, and taunts** (app 0.22.84; branch `cockpit/wingman-orders`). The radio menu asks who is
meant first; ten taunts, which the nearest enemy may answer; X-COM pilots now answer orders and reports with the
original's clips. `--background` runs the game out of sight for scripted checks (MT-6-92 not run yet).

**Save slots and base pages** (app 0.22.83; branch `strategy/saves-base-pages`). Nine slots and the automatic save,
listed with date, level and money; a game menu on Esc; the game is saved before each battle. A base's ships and
store have pages of their own, and X-COM's general page has its three buttons. The buttons of X-COM's message
boxes can be reached with the keys and the gamepad (MT-6-90, MT-6-91 not run yet).

**The original's keys and guns** (app 0.22.82; branch `cockpit/keys-beams`). The default keys follow the manual's key
chart, and older `bindings.yaml` files are brought up to date. The player chooses the type of beam; unlinked guns take
turns, and X-COM's computer pilots choose guns by range, all as in the original program. New: *cover me*, radio
silence, and targeting without station modules. Not flown by a person yet (MT-6-88, MT-6-89).

**Wingmen's judgement** (app 0.22.95; branch `combat/wingman-judgement`). Wingmen fire at will from the start in both
campaigns, which is also what the original does; an earlier note here said otherwise. They choose targets by threat,
help to disable a ship without destroying it, and mind friends when they shoot. New in the default campaign: the magnet
ray and the `capture-trial` scenario; sleeker fighters; bridges for the destroyer and frigate. Checked by unit tests and
simulated battles; not flown by a person yet (MT-6-115 – 117).

**A right click opens the UFOpaedia** (app 0.22.96; branch `strategy/right-click-pages`). On any list, icon or fitted
item, as in the original's manual; the I key and the pad's X do the same. The default campaign's archive gained an entry
for each craft, item and module that is there from the start. Checked by unit tests and screenshots, with the key
in place of the right button (MT-6-118).

**Joysticks** (app 0.22.97; branch `input/joystick-profiles`). A profile for each model, with a built-in one for the
Logitech Extreme 3D Pro and a general one; they work beside a gamepad, and the Controls menu shows what is plugged in.
macOS reads the joystick without a driver. Checked by unit tests and with the real stick connected on the Controls
screen; not flown yet (MT-6-119 – 121). The Linux reader is tested by its unit tests only.

**Which craft the player flies** (app 0.22.98; same branch). The launch dialog shows it and can change it (`you_fly`,
`mission(lead)`). Interceptions, attacks and patrols used to ignore the choice; the leader is now kept (`Craft::leads`).
On the briefing it glows, the box has cards with weapons and equipment (`Campaign::carried`), and a button in it changes
craft; before, a click on a ship did so without a word. Checked by unit tests and screenshots (MT-6-122).

**The bridge's corners** (app 0.22.98; default campaign). The lines about the chosen object moved from the map to a
plate at the upper left (`details.places`), a minimap fills the upper right, and the ball and a round menu
button stand in the middle of the lower fins. The map is a seventh smaller for it. X-COM is unchanged. Checked by a unit
test and screenshots (MT-6-123).

**Vector sources for the screens' art** (app 0.22.98). `tools/default_assets/vector.py` writes an SVG beside each picture
`screens.py` paints, in `resources/default/art/ui/`; files a person has saved are never overwritten. Compared with the PNGs
through macOS's own SVG renderer; not opened in Affinity yet (MT-6-124).

**What making costs, craft numbers and the chosen socket** (app 0.22.100; branch `flight/kept-target`). Items take `components:` like hulls, both with
`labour:`, and `start.materials` stocks the first base; `Campaign::job_wait` says why a job stands still and `app/strategy/making.rs` words it. The
default campaign's probes, hulls and transport use them. A new craft takes the lowest free number of its class. The default hangar rings the chosen
socket and has a *Rename* button. Checked by unit tests and screenshots, a copy of a real save among them; not played yet (MT-6-126, MT-6-127).

**Archive models, the chosen module, slower saucer shields** (app 0.22.106; branch `strategy/archive-pictures`).
`shows:` also names a model set (`view3d::Subject::named`); `tools/default_assets/equipment.py` builds 24 models of guns,
rockets, shields and station modules. `base_types.<id>.view.chosen` rings the module selected in the list; the guard
station has 16 more mounting points (`dock1`–`dock16`) and keeps its turret points for guns. In battle the station still
carries its class's own six turrets, whatever batteries the base has. Saucers' shields recharge at 1 a second a side (the
engine's default 5 before), not at all for 15 s after a hit (the new class key `shield_delay`, `Ship::shield_hold`), and
hold 200 (scout) and 320 (raider): in simulated battles for the mining colony, eight seeds at Ranger with three Comets,
20 saucers fell instead of 4. MT-6-137 to MT-6-139.

**Corporations in the default campaign** (app 0.22.107; branch `strategy/corporations`). Four companies with their
own trades, mines and factories (`corporations:`, `trade:`): purchases from their stock or from Earth, supply and
demand, reputation, hired raiders, fighters of their own, new sites, and going over to the Dominion, which gives them
a hangar and flies saucers in. The simulated campaigns ran seven months. In battles a company's fighters are not
flown: they count only while an attack runs on the map. MT-6-140 to MT-6-143.

**Retiring probes** (app 0.22.108; branch `strategy/retire-probes`). `probes.retire`, on in the default campaign: a
selected probe destroys itself after a question, which makes room for another. MT-6-144. The Archive's *Hyperspace lanes* says why ships keep to the lanes and probes need
not. MT-6-145.

**Bases that fight as built, special targets, engine range** (app 0.22.114; branch `strategy/station-guns`). Base views with
`fixed` and `fights`; `priority` roles ringed on the radar; `retry` for story steps; `called` factions and `{foe}`; `launch.range`
and item `range`; the dispatch boat, `buoy_hunt` and `engine_shipment`; one small label under the pointer on the map. Automated
tests cover the rules; MT-6-156 to MT-6-162 are still to be played.

*Code audit* (same version). Six independent readings of the code, each finding checked before it was mended: a crash when
raiders destroyed a facility with a convoy on its way to it; squadrons that turned home just after launch; a chapter's choice of
missions that offered none; side missions that took a chapter's name; mine stores and orders that could block each other; keys held
after leaving the window; hand-edited control files that were overwritten; and mod files that could end the program (limits the
wrong way round, endless nesting) or lose settings (an empty heading, an apostrophe). MT-6-163 to MT-6-165.

**The chase** (app 0.22.113; branch `strategy/the-chase`). `pursuit:` and `raids.<id>.en_route`, on in the default campaign: raiders
run for their target, station battles are fought at the station, survivors fly on with their damage, and craft coming home
have to fight past them. Their course and time left are drawn on the map. X-COM is unchanged. MT-6-154, MT-6-155.

**Chapters by name** (app 0.22.112; branch `strategy/chapter-names`). A chapter's offer, briefing and result name it. MT-6-153.

**Decided battles wait for the last enemy** (app 0.22.111; branch `strategy/visitors`). `flight.stay_for_enemies`, on in the
default campaign: `src/mission/after.rs`. Leaving from the pause menu after the result keeps it, in every campaign. MT-6-152.

**Places nobody can reach, parts that come by themselves, harder knocks** (app 0.22.116; branch `strategy/charted-lanes`). Squadrons keep to the
lanes (`campaign/lanes.rs`); five stars have none, and two systems and their lanes are the Dominion's own (`secret:`), with nobody shown on them. The
cosmium-115 drive (`off_lanes`), chapters 10 to 12 and the cargo pod lead to the Eclipse Engine. The companies supply the workshops
(`campaign/supplies.rs`). A collision takes a fifth of the struck shield (`flight.collision.shields`), and missiles spin what they hit
(`missiles.<id>.spin`). The way to the Engine is played by a unit test, and the flagship was won in 3 simulated battles of 3. Towing the science vessel and the pod
has not been simulated or flown. MT-6-171 to MT-6-177.

**Lanes to find, months with a plan, errands of the Regent** (app 0.22.115; branch `strategy/charted-lanes`). The default campaign's lanes
are charted by probes (`campaign/lanes.rs`); fuel has to last there and back (`launch.round_trip`); the enemy plans its operations by the month
(`campaign/tempo.rs`: 5 to 8 contacts in the first month in three simulated campaigns, 15 to 21 before). `cargo_inspection` has a second part with
shuttles (`mission/passenger.rs`), and `mining_raid`, `strange_ring` and `survey_flight` are new, with five models. The defector's three
endings are played through by a unit test; the new missions were simulated, none flown by hand yet (MT-6-166 to MT-6-170).

**Smaller text on the star map** (app 0.22.110; branch `strategy/visitors`). `labels.size` sets how large a map's text is;
the default campaign draws it at half size. MT-6-151.

**Visitors, and survey ships that come home** (app 0.22.109; branch `strategy/visitors`). A faction of its own that tours the
map (`visitors:`), with five models, plasma weapons, six missions, a music set (`music.<id>.factions`), prizes from captures
(`capture_fits`, `study`) and topics; `modelsets.<id>.lights` draws glowing lamps; Archive entries for every power.
`logistics.survey_item` makes a survey ship an owned item that returns. Simulated for six months with three seeds. Capturing a
visitor is unit-tested, not flown. MT-6-146 to MT-6-150.

**Chapters with missions of their own** (app 0.22.105; branch `strategy/story-radar-lines`). `resources/default/missions/chapters.yaml`
holds a mission for each of chapters 3 to 11, and `survey_escort` is the attacked survey ship's. Chapter 3 is a capture:
`yields:` and `inspect: {disabled: yes}`. `arcs.<id>.gap` keeps chapters apart, and cards, choices and offers wait for each
other (`StrategyScreen::told`). Battles of the default campaign no longer end by the clock while enemies fight; the convoy's
(15 min) and the colony ship's (20 min) keep a last limit. `base_modules.<id>.upgrades` turns a module into a better one that
works meanwhile. Things under way are drawn at their true place on the map.

**Room at the start of a battle** (app 0.22.104). Craft enter clear of those already there (`at.clear`), and a craft inside a
large hull is eased out. Unit-tested; not played yet (MT-6-131).

**Code audit of everything since 0.22.117** (app 0.22.132; branch `audit/fixes-131`). Fixed: an older save whose later
chapters had been told stood still for good behind a chapter added since; a chapter left in the middle of its battle was
lost on loading, and with chapter 1 the whole story (now it is put to the player again, `story.open` in the save);
`strange_ring` could be lost and `mining_raid` never end when the ships to stop were all disabled; the courier's attackers
came in the wrong order; craft in the hangar of a disabled ship never came out; the robots of `test_beam` appeared on top
of the colony; `station_turned` gave no penalty for a destroyed station; the places of chapters 11 to 15 could be settled
by the dice (`must_fly`); a retreat reported full missile racks and no kills; a mod's model was ignored when another mod
changed the ship; the glow of a disabled craft could keep the shape of a model of the pack before. New keys: `still`
(waves), `must_fly` (raids). Unit-tested; not yet tried by hand (MT-6-234).

**Jumping out, and arrivals by jump point everywhere** (app 0.22.131; branch `missions/jump-out`). A jump takes ten seconds and shows
(`flight.jump_effect`, `render/jump_out.rs`); the drive only has to be started inside the jump point (`stay: no`). In 24 more missions those who come later come out of a
jump point; craft launched from a ship or station, and battles over a planet, stay as they were. `jump_point:` takes a number. The Senate's shuttle flies at half speed (`speed` now counts for `do: dock` and `do: hangar`) and is attacked all the way. Unit-tested, simulated,
with screenshots; not played yet (MT-6-232, MT-6-233).

**Envoys under attack, jump points that open** (app 0.22.130; branch `missions/envoy-waves`). The envoy mission has five groups of attackers in waves, one of them
only one time in four (64 forms). A jump point opens 15 s before craft come out of it (`flight.jump_points.notice`); `jump_point: other`. Only missions whose
craft come by a jump point show it: `voyage_pirates` and `diplomatic_envoy`; the others follow in 0.22.131. Unit-tested,
simulated, with screenshots; not played yet (MT-6-227, MT-6-231).

**Mods and Packs** (app 0.22.129; branch `modding/workshop`). Two pages in the options list mods and packs, switch and play them, make new ones, and copy
definitions and files from their base (`content/workshop.rs`, `app/workshop.rs`). A mod's file now replaces its base's file of the same path. The mission
editor is [designed](../specification/design/mission-editor.md), not built. Unit-tested, with screenshots; MT-6-229, 230.

**Diplomatic envoys** (app 0.22.128; branch `story/consortium`). One new mission in 32 forms, drawn per battle by `random:` (place, host, enemy), with the
Senate's courier and shuttle as new craft. New for modders: `random:`, `distance(role, role)`, `change: {goal:}`, `duration: [least, most]` for docking.
Unit-tested and simulated; not played yet (MT-6-227 and MT-6-228).

**The question ship** (app 0.22.127; branch `story/consortium`). Pirates board the research ship and its freighters (`boarding:`), which can be stopped
and won back; arrivals from a random jump point; travelling ships enter with a heading of their own, clear of the squadron; waves no longer wait for
wrecks that drift. "Nobody answers" (`station_turned`) is a new battle: the silenced station is taken back by a Guard
shuttle (`turns:`), more saucers come until then, and a convoy meets pirates in the middle of it; it ends with `objectives.over`. A docking can fail
(`docking_failed`). Unit-tested and simulated; not played yet (MT-6-216 to MT-6-219).

**The Consortium and the first two chapters** (app 0.22.126; branch `story/consortium`). The Dominion is a secret until chapter 1 is won. Carriers with
hangars, dock points on every craft, secondary and tertiary objectives, waves that wait for the one before, chapters that come round until they are won,
raids that start a chapter when they arrive. The neutral Interstellar Science Consortium has six stations, a research ship, freight and escorts; ten new
missions. Every chapter's own mission is in `chapters.yaml`. Unit-tested and simulated; `interceptor` is unchanged (two simulated 60-day campaigns match
0.22.125). Not played yet: MT-6-206 to 215.

**Prisoners and gravity** (app 0.22.125; branch `battle/prisoners`). Enemies that can neither fight nor leave give up, which ends battles that used to
stay open. Captured craft yield their sound parts and their pilots; the mind scanner module and repeatable topics question them. Craft without
engine power fall, gravity goes with the difficulty, and pilots see the ground ahead. Unit-tested on the default campaign's own data and simulated;
not played yet (MT-6-201 to MT-6-205).

**X-COM's squadrons** (app 0.22.124; branch `xcom/alien-behaviour`). In `interceptor` the alien bases queue ships of real classes and raids fly exactly
those (`campaign::fleets`); blockades, patrolling scouts and minor flights; Doomsday pieces need a tech level, money and time, and travel with their own
escorts; the Nova Bomb hijack; the score of lost outposts; bodies by who flew the ship; a dismantled base is sold off. The default campaign is unchanged:
two simulated 90-day campaigns match 0.22.123. What still differs from the original is DEV-130. Not played yet: MT-6-220 to 226.

**Breakdowns** (app 0.22.123; branch `battle/breakdowns`). In the default campaign parts break and can be destroyed, chosen by chance; broken engines burn, disabled craft spark, and
destroyed guns, launchers and shields have to be replaced in the hangar. Enemies aim better, first shields are weaker and cost energy, missiles hit harder, the atomic torpedo is
slow. In *The Man Who Knew* the shuttle starts beside the frigate and each grappler waits for the one before. In nine simulated battles the shuttle was stopped in five
(none of the three on Cadet) and towed in four. `interceptor` is unchanged: ten simulated battles match 0.22.122. MT-6-197 to 200.
Grapplers have 700 hull and 200 armour (2,400 and 600 before): about 40 blaster hits once the
shields are down. The runaway shuttle has 1,200 hull.

**Disabled craft and the runaway** (app 0.22.122; branch `battle/disabled-craft`). In the default campaign electric arcs play round a disabled craft,
its crew recovers after a minute or two, wingmen spare it, and it counts as beaten and captured once nobody is left to fight. Engine cargo scuttles itself. A new
chapter 3, *The Man Who Knew*, tells of the Eclipse Engine and starts its shipments; the serial has sixteen chapters (since app 0.22.161). `interceptor` is unchanged.

**Traffic, jump points and gliding visitors** (app 0.22.120; branch `strategy/traffic-and-jump-points`). In the default campaign freighters fly the
lanes in their operator's colour, ships from Earth come by Gateway Station, and facilities have icons. A probe finds one lane, a survey ship all.
Craft leave a battle only from jump points (`sim/jump.rs`, `flight.jump_points`), which the squadron comes out of. Visitors move along all axes
(`glide`), fire all round, and flee or blow up by their kind. `interceptor` sets none of it: its simulated battles are unchanged. MT-6-189 to 193.

**Salvage and making to sell** (app 0.22.119; branch `strategy/salvage-and-profit`). In the default campaign equipment sells for more
than it costs to make, at prices that move with stock, demand and what the player sold (`trade.selling`, `sell_floor`); wrecks are goods
to sell (`salvage_fits`) and open the topics about them (`salvaged(<item>)`). `interceptor` is unchanged. MT-6-187, 188.

**X-COM's missing screens** (app 0.22.118; branch `xcom/missing-screens`). The plates of Status Reports and the UFOpaedia,
the list of names where things overlap, the quick finder, contacts that can be lost and found again, the launch dialog
that starts empty, limits while an order is filled in, racks loaded in part, the fuller outpost and player reports, and the
24 UFOpaedia entries that open when the player first meets a thing in battle.
Every one is a key a campaign switches on; the default campaign is unchanged.

**X-COM's strategy layer reviewed** (app 0.22.117; branch `xcom/strategy-audit`). The default campaign's additions were checked not to change X-COM: one
real fault, contacts hidden at stars not yet discovered, was fixed. Then the strategy layer was read again against the program and corrected
(DEV-129); what still differs is in DEV-130. Unit-tested, and run for 420 simulated days with three seeds; the later story is not reached by the
simulated player and has not been played (MT-6-178 to MT-6-182).

**The large map and raiders that cross it** (app 0.22.103; branch `strategy/equipment-parts`). The default campaign's map has 41 stars, with each
thing at a star chosen by itself (map widget `objects:`) and facility states on the map and in the close-up. With `logistics.response`, raiders are
seen ahead, wear down what they reach, and help flies there (`campaign/threats.rs`). Defences end when the last raider escapes. X-COM sets none of it.
Unit-tested, with screenshots of a staged copy of a real save; not played yet (MT-6-129, MT-6-130).

**A text cursor in the name prompts** (app 0.22.102; branch `strategy/equipment-parts`). A prompt whose text ends with `widgets::CARET` shows a
blinking bar there, in every skin; the name stands on its own line. Checked by unit tests and screenshots (MT-6-127).

**Equipment from parts** (app 0.22.101; branch `strategy/equipment-parts`). The default campaign's guns, missiles, shields and armour take
`components:` and `labour:`; probes sell for a token sum. `order_components` orders for all queued units, the next ones first. The joystick
(MT-6-119) was flown by the user on a Logitech Extreme 3D Pro: all controls right, the dial among them. Unit-tested; not played yet (MT-6-128).

**A marked craft** (app 0.22.99; branch `flight/kept-target`). `mark_target` keeps one craft (`Ship::marked`) on the scopes and in the view with
cross-hairs and its distance while the target changes; `target_marked` returns to it. *Target in sights* no longer drops the target when nothing
is ahead. Checked by unit tests and screenshots; not flown yet (MT-6-125).

**Slow ships and a furnished base** (app 0.22.135; branch `bases/starting-quarters`). Guard bases come with crew quarters and a supply
depot, older saves too (`housing:` marks a save). Convoys, survey ships, freighters and capital ships of the default campaign are slow;
`logistics.attacks_per_day` makes the chance of an attack grow with the days under way, and survey ships are caught between the stars
(`Survey::ambush_in`, `LogisticsDef::attack_chance`). Unit-tested. Over 80 campaigns of six months played by the computer: research,
battles and facilities as before, funds 12 % and score about 20 % lower. X-COM is unchanged. Not played yet (MT-6-253 to 255).

**Ambushes, prisoners and slower science** (app 0.22.137; branch `campaign/ambush-brig`). `ambushes` springs battles on craft
between stars without notice (`Campaign::spring_ambush`). A brig with cells, `research_model.slots`, talks without a mind scanner.
Topics have a `report` apart from their `description`, and can be seen `early`. The first chapter waits for three encounters with
pirates (query `encounters`). Weaker blasters and shields, tougher saucers, longer research, and `flight.ai.aim_bias`: enemies
miss by less. Eight versions of the star map's theme and three for contacts (`strategy_contacts`, `shuffle`). Unit-tested, and
measured with battles flown by the computer. A chapter offered while
no craft was ready waits for one (`Campaign::wait_for_craft`), and a save that missed one gets it back. Squadrons start
220 m apart (`flight.squadron_spacing`) and face ahead: before, they faced the player and flew into each other in 56 of 64 missions.
Not played or heard yet (MT-6-256 to 264).

**Received messages** (app 0.22.138; branch `hud/message-log`). The talking picture had only ever been shown with a voice clip, and nearly
all lines are text: now every message has its speaker's picture, a burst of static and ten seconds of text, with a queue, and the mission's
list opens on Shift+M (`hud/received.rs`, `content/rules/messages.rs`). Unit-tested and seen in screenshots; not heard or flown yet (MT-6-265 to 269).

## Mission editor

**ME1** (app 0.22.133; branch `modding/mission-editor`). *Edit missions* on the Mods and Packs pages: the
list of a mod's missions and its base's, New, Copy, Rename, Remove; briefing and texts; the simple fields, made
from the schema; undo, redo, save. A YAML writer that changes only what was edited. Unit-tested (every mission of
both campaigns is saved into a mod and read back); pages seen in screenshots; not yet tried by hand
(MT-6-235 to 238).

**ME2**, the map (app 0.22.134; branch `modding/mission-editor-map`): a Map tab with views from above, from the side and in depth;
placing, dragging, typing and removing; surroundings. The plan of the battlefield runs the battle's own set-up. New
keys `objects`, `hazards.asteroid_fields`, `hazards.minefields`. Unit-tested; pages seen in screenshots, where
placing by click was tried; dragging, panning, turning, zooming and typing on the map are not yet tried by hand
(MT-6-239 to 242). Not built: heading handle, paths, the places of waves. ME3b, the Groups page and the condition builder (app 0.22.136, branch `modding/editor-groups-page`):
every setting of a group that is not on the map and not an order; new, copy, rename in every place and
remove; classes, counts per difficulty level and modules; a condition builder checked by the script
parser (MT-6-248 to 252). Orders, waves and ME4 to ME7 were not built then. See
[Mission editor](../modding/mission-editor.md).

**ME3a**, the engine part of groups, orders and waves (app 0.22.136; branch `modding/editor-orders-engine`):
`orders:` on roles and waves, the rules' `orders:` table, `path:`, manoeuvres `hold` and `path`, and the reading and
writing of orders as words for the pages that follow. Unit-tested, each order in a small battle; old missions fly as
before (states of every `default` mission for two seeds, and the output of soaks of both campaigns). Not yet tried
by hand (MT-6-243 to 247). Not built: `lay_mines`, `scan`, the pages; `interceptor` has no orders table yet.

**ME3c**, the Orders page (app 0.22.139): each group's and wave's orders as lines
with their conditions; add, change, move and remove; only what the class can fly, with reasons for the rest; old-style
groups are rewritten only after a question. `words::read` no longer makes a line `orders:` would refuse (an attack
about nobody, `to:` on a disable). Unit-tested and seen in screenshots; not yet tried by hand (MT-6-270 to 274). See
[Mission editor](../modding/mission-editor.md#orders).

**ME3c**, the Waves page (app 0.22.139): the waves in words; add, copy,
move, change and remove; the condition builder for *when*; a time line of what the file alone fixes in
time (no trial battle is flown, unlike the design's picture). Per-level values and a wave's own orders and
path are kept. Unit-tested; pages seen in screenshots, where adding, moving, choosing *Comes by* and saving
were tried by scripted clicks; typing and the keyboard are not tried (MT-6-275 to 279). See
[Waves](../modding/mission-editor.md#waves).

**ME4a**, goals and rewards (branch `mission-editor/goals-test-flight`, not yet released): the Goals page (how a mission ends,
side objectives, the rewards of every result and objective), and the actions `craft`, `page` and `one_of`,
with `research` and `deliver` now usable by missions; encyclopaedia entries may be `given: yes`.
`finish_research` in a mission's outcomes, ignored until now, works. Unit-tested, and every default mission
is read and written back through the page with its meaning unchanged. Pages seen in screenshots, where adding
a reward and saving were tried by scripted clicks; typing and the keyboard are not tried (MT-6-285 to 289).
See [Goals](../modding/mission-editor.md#goals).

**Big guns and slower music** (app 0.22.140; branch `music/slower`). Turrets of stations, ground batteries and capital ships have heavy guns of
their own; the Dominion carrier has siege guns for the station and batteries for fighters ([Stations](../modding/stations.md#guns-of-stations-and-big-ships)).
The star map's tracks are all as slow as the theme or slower, and the xylophone waltz is gone. Not yet tried by hand (MT-6-262, MT-6-280).

**The humming ring calls for help** (app 0.22.141; branch `missions/humming-ring`): squadrons in three waves, a carrier with two frigates, a ring that
practically cannot be destroyed, and calls to get out once it is won (`chatter: after`): the Guard delays the research and is driven off. A decided
battle with enemies about is left by a jump point only. Unit-tested; not yet tried by hand (MT-6-281, MT-6-152).

**The lane-free drive can be researched** (app 0.22.147): it needs the topic of the visitors' sphere, which asked for a captured
sphere, and since app 0.22.121 spheres cannot be captured. Chapters 13 and 15 are only reached with that drive. A destroyed
sphere now leaves a *heavy grain* (`salvage_fits`), which opens the topic. The content check reports a topic that waits for a
craft nobody can take (`check::campaign::salvageable`).

**Every piece of equipment has its own look** (app 0.22.146): the hangar's sockets show the 3D model of what is fitted
(`items.<id>.shows`, `forms::model_of`), the ones of the Archive and the laboratory. New models: the cosmium motor and the hum
drive.

**Home by the lanes, and a stronger escort** (app 0.22.146): after a battle a squadron flies home by the lanes, also one that an
older save has under way (`Campaign::battle_result`, `fly_interceptions`). *Parts for the Eclipse* (`engine_shipment`) adds
three robot sentinels and a second group of saucers, 60 s after the first is beaten. The orb is slower (`heavy_run`), so that there is
time for all of it before it jumps.

**Slimmer Guard fighters** (app 0.22.145): the hulls of the Comet, Meteor and Thunderbolt are about a quarter
thinner, and their fins too. Shots test a fighter against a sphere that reaches to the model's outermost point, so the
fin tips and the length stayed where they were, and the model generator stops if they move (`FIGHTER_REACH` in
`tools/default_assets/models.py`). Battles play exactly as in 0.22.144.

**Laser mines round the humming ring** (app 0.22.144; branch `missions/humming-ring`): a ball of mines that shoot
([Stations](../modding/stations.md#mines)), with the research ships more than 2 km apart among them. The saucers are sent for the player (`goal: {attack: player}`). Also cured: a mission's own group called
`squadron_1` was taken for the player's first wingman, who then flew without their own fit, pilot and damage. The
first research ship lost calls the saucers, the second the frigates, the third the carrier, and the hyperdrive works at a jump point
only (`jump_only`). Unit-tested; not yet tried by hand (MT-6-281, MT-6-282).

**Flying over a planet, and the dreadnought** (app 0.22.144; same branch). AI pilots on wings never slow down below the speed that carries
them: they attack slow targets and ground batteries in passes and turn level instead of looping. Swivelling guns hold their fire while
the target is outside their arc, and the dreadnought turns to its target (`closes: yes`) and aims better. Guns that cannot move no
longer take the places of the enemies who may attack one craft at a time (`flight.attackers: {guns: no}`), which kept saucers off a lone player.
Batteries on the ground never fired, because the rule that makes pilots pull up near the ground held for them too; they do now, stand
upright in a model of their own, and each has a generator beside it whose loss kills it (`powers:`). The derelict itself lies between them. Unit-tested; not yet tried by
hand (MT-6-283, MT-6-284).

**Text no longer ends the program** (app 0.22.136; branch `fix/glyph-sizes`). The rare crash on the Mods page and in the mission editor, and
their memory use, are cured: see [the glyph atlas](architecture/presentation.md#the-glyph-atlas-at-start-up-hudglyphs). Renaming a group in
the editor also reaches the `orders:` that name it.

**ME4c**, the Check page of the mission editor (branch `mission-editor/check-page`): what does not fit, with *Go there*; trial runs by the
computer's pilot on a thread of their own; a test flight of the unsaved mission that comes back to the editor, with the groups' orders and
waves shown on demand; *Show YAML*. The tab *Briefing and texts* is now *Texts*. The faults are those of the file schema and of the
full validator (below). Test flights "at a trigger" and variables wait for ME6. Unit-tested; the pages, a test flight and the way
back seen in screenshots; flying, leaving by the keys, *Stop* and the keyboard are not yet tried by hand (MT-6-292 to 296). See
[Mission editor](../modding/mission-editor.md#check).

**ME5b**, the Campaign page of the mission editor (app 0.22.148): how the campaign offers a
mission (`offer:`), when, what the player must have, and the enemy's approach, the message or the chapter, with a summary in plain words.
*Suggest* proposes what the player should have, with reasons, and a contact's journey is timed. Not
built from the design: the map preview of the approach, *Latest*, *Flown by*, *Must carry*, *Starts event*, and the attack and
intelligence ways. Unit-tested; the page and its popups seen in screenshots; typing and the keyboard are not yet tried by hand
(MT-6-305 to 309). See [Campaign](../modding/mission-editor.md#campaign).

**Taking the charts off a stopped ship** (app 0.22.150): in *The map maker* and *The Regent's message* the player had to keep the
stopped ship as the target, which nothing on the screen said. Being within 300 m is enough now, and a line in the upper middle says how
near to come and how long to stay (manual test MT-6-311).

**The relations report** (app 0.22.152): REPORTS has a RELATIONS tab in the default skin, with reputation with every faction and
corporation over time (a graph and a list, factions and companies on two pages). The record behind it is `campaign::standings`
(weekly and at each month's change, at most 600, saved; no random numbers), the screen `app::strategy::relations`; new screen keys
`span`, `marks`, `palette`, sources `relations*` / `report_relations*`. The X-COM skin has no such tab. Unit-tested; seen in
screenshots of a new and a 17-month campaign (manual test MT-6-324).

**The humming ring defends its scholars** (app 0.22.151; branch `ring-defences`): each research ship has robot sentinels and a cluster of
laser mines of its own, and help is called when a ship is below 90 % of its hull, not when it is lost. Saucers, frigates and
carrier keep their order, ten seconds or more apart. New for every mission: the condition `hurt(role, share)`, `at: {each: yes}` and
`around:` for minefields and rocks. Unit-tested; the battle flown by the computer only (MT-6-318).

**Relations that do something** (app 0.22.152): the pirates' standing falls back by itself (`relations.returns`); they raid whatever they
think of the player, less often the better (`raiding`); above 80 % they may help against the Dominion (`allies`) and invite the player to
raid a company (`invites`, with two new missions and a split of what is really there). Companies' prices move by 40 % with their
reputation, and below 10 % they refuse to sell: their goods are unavailable (`trade.refuses_below`). All of it is data, and off without its keys: `interceptor` has none
of them. `campaign/relations.rs`, `content/relations.rs`. Unit-tested; the missions flown by the computer; the prompt, the market and the
battles are not yet tried by hand (MT-6-319 to 323).

**Hits you notice** (app 0.22.157): a hit shakes the view, puts static on the instruments and lights the edge it came from; as the
hull gives way the instruments crack and go dark (`hud/trauma.rs`, `flight.hit_feedback`, `cockpits.<id>.breaks`, scenario
`cockpit-damage`). In the X-COM cockpits instruments fail when a system is struck, by the original's own rules and with its
own pictures (app 0.22.159; `hud/faults.rs`, `flight.cockpit_faults`, scenario `cockpit-damage` of that campaign).

**Workshops that do not stand still** (app 0.22.156): with `trade.supply_from_earth` a job's missing parts come from Earth when no
company has them in stock; before, one factory wound all ray emitters, three in six days. An emitter's recipe takes one day
instead of two. Iron, gold, cosmium and dilithium are wares to buy, sell and send (`strategy/wares.yaml`), and so is
what supply convoys brought. Unit-tested; MT-6-330, 331 by hand. The rest of the idea is an
analysis: [Transfers](../specification/design/transfers.md).

**Guns, shields or speed** (app 0.22.155): the original's manual (p. 93) and program agree that the engines get whatever power the guns,
the shields and special systems leave. The default campaign now does the same through `power.engines` (twelve steps; at the start settings
every craft flies as before; computer pilots are not bound by it, as in the original). In X-COM the third and fourth dial show the real
shares (they measured against a budget the original does not have, and hardly moved), and Simple physics uses the original's engines
instead of flying at the hull's top speed. Unit-tested; MT-6-328, 329 by hand. X-Wing and TIE Fighter work
alike, by [their players' accounts](https://www.gog.com/forum/star_wars_tie_fighter_special_edition/protips_for_the_confused_normal_recharge_speed_no_recharge)
(read 2026-12-31): recharging guns and shields faster lowers the top speed.

**Gateway Station** (app 0.22.163) is the structure of the technical manual: a hoop 800 m across with twelve coil houses, three gate rings in its
mouth, and a manned station below with fins and rings in the Senate's colours; the rings and the station are modules. New for every pack:
a class's `portal:` (`content/portal.rs`, `sim/portal.rs`, `render/portal.rs`) and `aim_ring:`, a role's `part_of:` and `falls:`, and
`superweapon.fires:`. In the Battle of Gateway the fleet goes for the rings first; the portal sparks with one lost, burns with two and
collapses with the third, and only then does the big ring fire. Tested with the real data (`soak/gateway.rs`); by hand: MT-6-391.

**Ships adrift** (app 0.22.170): a capital ship left helpless stays on the map for four days, and a battle decides who gets her: twelve
missions with the new `claim:` (`mission/claim.rs`), the campaign's side in `hulks:` (`campaign/hulks.rs`), escape pods and a Dominion
tender. A Dominion ship that is won joins the fleet. Tested with the real data (`soak/hulks.rs`) and flown by the computer pilot; by hand:
MT-6-420 to 424. `interceptor` is unchanged.

**Recovery at the base** (app 0.22.169): after a won battle at one of the player's bases every disabled enemy is recovered (`recovers_all`). Hand test
MT-6-404 is open.

**The Archive, figures and power** (app 0.22.168): the Archive is sorted by owner, and the pages of craft and equipment begin with figures worked out
from the rules (`app/strategy/specs.rs`); the hangar has a power report; the Regent has a figure of his own; the Paralyzer ray is now the Nerve ray
and slows whoever fires it (`beams.numbs`); what is being built is a wire frame that turns solid (`base_types.view.wire`). Hand tests MT-6-399 to 403
are open.

**Crashes and drifting** (app 0.22.167): disabled craft keep their way and spin, and come to rest on what they fall on instead of hammering on it;
a collision without shields does damage by the square of the speed (`flight.collision.crash`). Hand tests MT-6-396 to 398 are open.

**Grapplers and recovery** (app 0.22.166): disabled craft drift for four to six minutes, run after the second time, and saucers blow themselves up the
third. The Guard grappler tows disabled enemies out of a battle (`mission/recovery.rs`), and after a win only as many come home as there is somebody to fetch
them. Tested with the real data (`soak/recovery.rs`); by hand: MT-6-393 to 395. `interceptor` is unchanged.

**The Summit and the pirates' pact** (app 0.22.172): chapter 16, `the_summit`, at the Senate's station Concordia, which the map shows from the first day
(`landmarks:`). New in the engine: ships that begin moored (`at: {docked: …}`), a measure of the harm the player does to bystanders
(`player_damage`), and a faction that becomes an ally for good (`relations.pacts`). Tests: `soak/summit.rs`, `campaign/relations/tests.rs`. Manual tests MT-6-430 to
MT-6-434.

**The overhead console** (app 0.22.174; since 0.22.175 its screen comes down only for a message, `tuck` and `slide`; lamps for the jammer, an enemy's lock and the afterburner, a missile sign and the guns that fire next in 0.22.176): radio messages on a screen of their own (`flight.messages.tv`, `text_waiting`, the instrument `comms`), a second cockpit model (`overhead`), and the weapons and engine line beneath it.

**All In** (app 0.22.173): chapter 17, `all_in`, the attack on the Dominion's Citadel and the Regent's escape; cutscenes before and after missions; the condition `shields()`; docked craft leave with the
ship that holds them. Tests: `soak/all_in.rs`. Manual tests MT-6-435, MT-6-436.

**The Battle of Gateway as a second act** (app 0.22.171): the humming ring drifts to within 1.5 km of the station while it charges
(`superweapon.closes_to`), with robots of its own; two pirate frigates attack the carrier; the Senate's carrier comes out of the gate at three
minutes (`at: {portal: …}`). A player who is shot down goes on in a wingman's craft (`flight.take_over`, `src/mission/relay.rs`). Music: a set for the pirates and
cues for arrivals, kills and losses (`MusicPlayer::cue`). Radio: a colour for each side (`voices.<id>.color`), new faces, and a message list that
keeps everything. Robot sentinels are slower and weaker, and no missile leaves one standing (`missiles_kill`). Manual tests MT-6-425 to MT-6-429.

**The Battle of Gateway, faster and fuller** (app 0.22.164): the ring comes at 1:00 and fires at 3:30 to 3:45, with half its hull; the pirates
come 20 s after the ring (app 0.22.165), into a fight under way; every pirate craft, every kind of saucer and robot, a dreadnought and the fleet's train take part, and the
Senate sends rockets of three sizes (new: `senate_scout`, `senate_heavy`). New for every pack: a role's `in_turn:`.

**The pirates' own craft** (app 0.22.162): the Patchwork and the Landlady have models of their own (`tools/default_assets/models.py`), all
the Black Comet's craft go by the names on their hulls, with Archive pages. A Charabanc comes to `pirate_siege`, sometimes a Landlady to
`pirate_ambush`. `escalation.<faction>.keeps` holds back a share of pilots in the usual craft. `interceptor` is unchanged.

**The Battle of Gateway** (app 0.22.161): chapter 15 of `default`, between the test beam and the finale. A Dominion fleet and the humming
ring, now a superweapon, fall on Gateway Station; the station cannot be saved, its shuttles and the Guard's honour can. New for every
pack: a class's `superweapon:` (`content/superweapon.rs`, `sim/superweapon.rs`, `render/superweapon.rs`), a role's `superweapon:` and
`holds_out:`, a mission's `friendly:` and `debrief_if:`, counted objectives (`each:`, `of:`), `fired()` and `time_to_fire()`. Tested with the
real data (`soak/gateway.rs`: its clock, massed fire, the breakdown, every ending, its place in the story) and flown by the computer pilot
(`--soak-targets`); not yet flown by hand (MT-6-380 to 388). Its fall cuts the frontier off
from Earth (`trade.earth.until`, an event's `settled:`, an Archive page's `until:`): the companies build here what they lack; a test
runs the default campaign 300 days without Earth and finds everything they make on sale (by hand: MT-6-389).

**Enemies that keep up with the player** (app 0.22.158): a rating for each faction (`escalation:`, `content/escalation.rs` and
`campaign/escalation.rs`), from research, months, story, the rival's technology and how easily the last battles were won. Ship classes
have `better:` (what their pilots come in instead) and `fits:` with `rating:`. The exchange is made in the mission once its dice are
thrown (`escalate`), so the briefing, the battle and an auto-resolved one agree; no random number is drawn for it. Auto-resolve now
counts what the player's craft and the enemies' really carry. `default` has six new craft (`rules/ladder.yaml`): Works rod, Magpie, the
Bad Debt, Monocle saucer, Marshal saucer, Screened sentinel. `interceptor` has no `escalation:` and is unchanged. Unit-tested; balanced by
soaks (`--soak-rating`, `--soak-topics`, `--soak-tech`, `--soak-fit`); not yet flown by hand (MT-6-332 to 337).

**Transfers and supply ships** (app 0.22.160): with `logistics.carriers` goods between stars need a ship, the player's own (bought, fuelled
with cosmium) or a hired one, and a job's parts and a facility's materials come from wherever they arrive first
(`campaign/haulage.rs`, `campaign/sources.rs`, `content/carriers.rs`, `app/strategy/shipping.rs`). Market has *Send* between any two places and
*Transit*. `interceptor` and campaigns without the key are unchanged (180 days, three seeds, the same to the dollar). Unit-tested, one test for
each case of the [design](../specification/design/transfers.md#cases); the pages looked at in screenshots; not yet played by hand (MT-6-360 to
366). Not yet: selling what facilities make, standing orders, new prices, balance. As the design has it, a company often delivers
sooner than an own mine two stars away, so mines are used less for one's own jobs than before.

**Every pilot has their own record** (app 0.22.154): without `pilots.promotion` the leader was credited with everything the squadron
shot down, and chapters and escorts counted for nobody. `Campaign::pilots_flew` writes the record now in every campaign, from what each
ship shot down (`World::credits`). Kills recorded before cannot be told apart and stay the leader's. Unit-tested (MT-6-326).

**A module is built after a question** (app 0.22.154): `words.ask_build`; `interceptor` has none, as the original (MT-6-327).

**Choosing a new base's star** (app 0.22.153): the first click asks whether to build there, or says why not. Since app 0.22.154 the stars that can take a base
are ringed (`maps.<id>.site_colour`) and the box gives the reason for any other (`Campaign::base_site`). The limit is the
radar range of your bases and probes (`maps.<id>.base_in_radar`), no longer one lane (MT-6-325).

**The program has an icon** (app 0.22.150): a Comet firing both guns, painted from the game's own model by
`tools/default_assets/icon.py` into `assets/icon/`. The macOS app and the window on Windows and Linux use it.

**A campaign battle is not flown twice** (app 0.22.150): with the player's craft shot down, the joystick's trigger or a gamepad's A
started the mission again before its debrief. The new battle did not belong to the campaign: standard weapons, no result, and the
pause menu led to the launcher. Only Enter or a fresh press of A goes on now, and a campaign battle always ends in its result
(MT-6-317).

**Selling prisoners** (app 0.22.150, `items.<id>.sold`): the market pays a high price for one. Every corporation's standing with the
Guard falls by 6 and the pirates' rises by 3; about one sale in three brings a card and a fruit basket. The Archive says that nobody
is certain where questioned prisoners go (MT-6-316).

**Several research topics at one base** (app 0.22.150, `campaign::labs`): up to five in `default`, each with one or more of the base's
laboratories; the Lab screen lists them with keys to move laboratories (MT-6-312). The box *From the laboratory* writes a title that
is too wide a little smaller, and lies over the page that the finished work opened: for a prisoner's talk, what was said. If it opened
none, the box does not turn to the Archive (MT-6-313).

**Two battles on one flight** (app 0.22.150, `campaign::wear`): after an ambush the squadron meets its target with the hull, parts and
missiles it has left; shields recover. A craft without an engine is towed home. Wingmen fire about a third of their usual missiles in
an ambush. Damage is repaired at home, half of it a day, after any battle (MT-6-314, MT-6-315).

**What prisoners leave behind** (app 0.22.149): *Saucer propulsion* and the salvaged hum engine show a new model, a shallow black
drum with its rings one above another and a green half ball inside. The first talk with anybody from the Dominion opens the topic
*Dominion capes*; seven more curiosities follow from single answers. They unlock nothing and earn nothing. On the Lab screen the
line for the prisoners (*BRIG*) stands inside its panel.

**A game that could not start** (app 0.22.148): macOS sometimes refused the sound output at start-up, and the sound library ended
the program (4 of 88 scripted starts on a busy computer). The start is now tried again, in the end in the background: see
[Audio](architecture/audio.md). Its retries are unit-tested.

**The full validator** (#53; branch `validator/full`). `--check` reports findings with severity, file, line and
place; checks missions (groups that never come, battles that cannot end, craft inside each other), what
research and chapters can reach, and every `@key` and file name; new switches `--json`, `--addon`, `--hints`;
`check::check_mission` for the editor's *Check* page ([Validating a mod](../modding/validating.md)).
Unit-tested; both campaigns give 0 errors; not yet tried by hand (MT-6-290, MT-6-291). It found four scores the
default campaign's missions gave but `scores:` did not list (`construction_saved`, `construction_lost`,
`scouts_intercepted`, `flagship_lost`); they count now.

**ME5a**, the engine side of `offer:` (app 0.22.148): a mission says itself how a campaign offers it, as a flight on the
map, a place, a message or a chapter ([Offering a mission](../modding/offers.md)). It is written out as a raid or an event while the rules
load. New for raids: `jumps`, `after`, a facility type as `at`, a faction as `from`; for events: `every`, `after`, `retry`; a condition
`fighters_owned`. The content check reports offers that can never be met or reached, hold up the story or come too often.
`mission_edit::ready` proposes `ready:` and gives journey times for the editor's page, which is ME5b. Unit-tested with a made-up
campaign, each kind offered, declined, lost and won; `default` plays 400 and 700 days with fixed seeds exactly as before.
Not yet tried by hand (MT-6-300 to 304).
