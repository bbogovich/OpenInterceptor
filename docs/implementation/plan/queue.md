# Order of the open issues

*Reviewed 2026-12-28 against app 0.22.131: all 117 open issues, each read against the code, the pack data, the tests and
the docs. This page says what is left and in which order it is built. It replaces the batches of
[Stage 4](stage-4-strategy.md#remaining-work-in-batches) and the order of Stages 5 to 8, whose pages keep the detail.
Issues are closed only on the developer's word; "ready to close" here is a proposal.*

## Where the queue stands

| Group | Issues | Count |
|---|---|---|
| Built, ready to close | #25, #32, #34, #37, #50; parity #113, #114, #116, #118 – #123, #127 – #138, #140, #141, #143, #147 | 30 |
| Built, ready to close after wave 0 (their requirement pages) | #101 – #108, #110 | 9 |
| Built, one short look by the developer first | #144 (Left and Right on the difficulty in the packaged app), #145 (globe and star zoom), #146 (ram a station) | 3 |
| Manual test lists, to be replaced by one issue with a short list | #74 – #97 | 24 |
| Work left | below | 51 |

The 24 test lists name 154 cases. 53 are covered by automatic tests, 33 are outdated, 56 are about looks and sound that
ordinary play shows, and 12 need a person. Those 12 and a few newer cases make eleven short sittings: gamepad, joystick, tablet,
sound, atmosphere, the default screens, the X-COM films, an ending in each campaign, the packaged app, and Linux.

## Order

The [mission editor](../../specification/design/mission-editor.md) (ME1 to ME7) comes first, then a code audit, then
these waves. Tasks in one wave touch different files and can be built at the same time; those marked "in turn" cannot.

| Wave | Task | Issues | Size | Why here |
|---|---|---|---|---|
| 0 | Requirement states, deviations and stage pages brought up to date | #98 – #112, DEV-051, 052, 086 – 104 | S, docs only | Makes nine issues closable; may run beside the editor |
| 1a | X-COM base defences fire what was built (missiles, plasma, phase); the shield accumulator | #115, #117 | S | Errors in what the player has paid for |
| 1b | Pilots' `gunnery` and `nerve` count in battles of the default campaign; then fitted sensors and special devices work in battle (in turn) | #28, #27 | S, M | The same: things that can be bought and do nothing |
| 1c | The default campaign's own rules for battles left to fight themselves out; the soak fights them; a partial victory | #23, #47, #41 | S – M | Balance of every battle not flown |
| 1d | The full validator | #53 | M | Needed by the editor's *Check* page (ME4): built before that stage |
| 2a | X-COM: the recon mission, alien base modules; then pilots, training and medicine per base, bases in open space (in turn) | #43, #139, #142, DEV-130 | M – L | The last differences in the strategy game |
| 2b | Rival bases, depots and captured cargo in the default campaign; then allies and standings between factions (in turn) | #39, #33, #46, #40, #44 | L | |
| 2c | Mission intros and outros, sounds and camera moves in cutscenes | #65 | M | Changes the mission format: after ME7 |
| 3a | Modding tutorials on the Mods and Packs pages and the editor | #56 | M, docs | When the editor is finished |
| 3b | The original's explosion sprites | #51 | M | |
| 3c | Import of models with all they need, and where they came from; instruments dragged in the cockpit editor; the example cockpit mod | #68, #71, #72 | M | #72 needs a model by the developer |
| 3d | Learning pages: mathematics, physics and the 3D pipeline, game design | #60, #61, #62 | M, docs | Any time |
| 4a | A first release: tags, notes, the macOS package | #59 | S – M | |
| 4b | Linux run and package; Windows | #57, #58 | M, L | Need those machines |
| 4c | Cutscene editor in the game | #69 | L | After #65 and ME2 |
| 4d | `.glb` models; games packed for release | #73, #70 | M | #70 after #53 and #68 |
| Later | Recipes and *Remastered*; films by the platform's player; the USB panel | #54, #55; #66; #5 | L | Nobody waits for them; #5 needs the hardware |

Small remainders to be gathered in one issue, or dropped: `run_for` buttons and hotkeys of widgets (#98), cargo drawn on the
supply routes (#99), the film inside its dialog (#100), a controls screen in the pack's style (#109), the single-screen layout
compared with the full one (#111), blinking rows (#124), `enabled_when` and saved radio choices (#125), an option for hover
help (#126), stranded craft and the map's rest (#22), fighter pools (#36), the open measurements (#45), custom panels (#48,
#52) and music (#49). With them #112 closes too.

## Dependencies corrected

- Batch 4.4 waited for the original's combat figures, and fighter pools for squadrons: both exist.
- #72 does not wait for #67, #68 or #71: the reserved `instrument_` materials and the Mods page do that work.
- #71 and #69 do not need a separate designer program (#67). #69 needs #65 and the first two stages of the editor.
- #70 needs the validator (#53) and the origin of assets (#68). #55 needs #54.
- #65 and the editor both change the mission format, so they are not built side by side.

## Decisions waiting for the developer

| # | Question | Proposal |
|---|---|---|
| Q1 | Drop the separate Mod Designer program (#67)? The Mods and Packs pages and the mission editor are part of the game. | Yes: close #67, its rest goes to #68 |
| Q2 | Replace the 24 manual test lists by one issue with eleven sittings? | Yes |
| Q3 | Are these still wanted: stranded craft (#22), power drawn by equipment (#27), fighter pools (#36), a research tree of the Dominion's own (#33)? | No: record them as deviations |
| Q4 | Is *Interceptor Remastered* (#54, #55) still wanted? | Keep it, last |

Decisions D2, D4 and D5 of [Stage 4](stage-4-strategy.md#decisions-needed-ask-before-the-batch-that-needs-them) are
overtaken: the research pace was read from the original program, the corporations are the sellers, and range is hours of fuel.
