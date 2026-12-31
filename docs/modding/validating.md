# Validating a mod

```sh
openinterceptor --check --mods ~/my-mods            # original-free mods
openinterceptor --check --mods ~/my-mods --data /path/to/interceptor   # an installed copy or the CD
openinterceptor --list  --mods ~/my-mods            # what loaded: packs, playable ships, scenarios
```

`--check` loads everything without opening a window and reports what it finds, grouped by the thing it is
about:

```text
mission patrol:
  error: mymod/missions/patrol.yaml:8: missions.patrol.roles.a.behaviour: unknown behaviour 'dance'
  warning: mymod/missions/patrol.yaml:12: missions.patrol.waves[0].when: this wave can never come
check default: 2 packs, …; 1 warnings, 1 errors
```

Each line gives the file, the line, the place inside the pack's data and what is wrong. A line number is
the nearest one known: for a key that is missing, it is the line of the definition. It exits with status 1
if there is any **error**; warnings do not fail it, so it can run in a script or CI.

| Switch (with `--check`) | What it does |
|---|---|
| `--campaign <id>` | Checks that campaign only. Without it, every campaign is checked. |
| `--addon <pack id>` | Shows only the findings in that pack's own files, for the campaigns that load it, and fails only on those. |
| `--hints` | Also lists definitions that nothing mentions (beams, missiles, behaviours, effects, debris sets, cockpits, environments, terrains, voices). The engine picks a few by a fixed name, so a hint is not a fault. |
| `--json` | Prints one JSON object instead: `{"campaigns": [{"campaign", "errors", "warnings", "findings": [{"severity", "kind", "id", "path", "pack", "file", "line", "message"}]}]}`. A finding about no definition in particular has an empty `kind`; `line` is 0 when unknown. |

### Errors

- A **file** that is not valid YAML or does not match its schema:
  `rules/ships.yaml:12: ships.comet.max_sped: unknown key (did you mean 'max_speed'?)`.
- A **definition** that failed to load: unknown beam, faction, class, role or condition word, a bad
  `inherit`, a missing `model`, a script that does not compile or calls a function that is not there.
- A **name or file** that leads nowhere: a model, texture, picture, sound, music segment or font that does
  not load; a file name anywhere in a pack's YAML that no pack has; an `@key` with no text; a
  `play_cutscene(x)` with no cutscene.
- A **scenario** that cannot spawn (with each playable ship for `player: choose`).
- In a **mission**: an unknown `behaviour`, `faction`, `destroyed_systems` entry, player class,
  `relation(…)` faction or jump point number; an order no behaviour can fly for that class; a battle that
  cannot be set up; a mission that cannot end, or cannot be won, because the conditions that would do it
  can never hold.
- In a **campaign**: a chapter whose `when:` can never hold, or whose mission `needs:` a missile the
  campaign never gives the player. Both block the story: the arc waits for that chapter.
- With original data: an original mesh or texture that does not decode.

### Warnings

- A group, wave, radio line or order that can never come, such as one that waits for a group that waits
  for it, or `time > 20min` in a battle whose timer ends it after ten.
- A craft that starts inside another craft or inside something solid; a place written under the ground.
- A mission without a name or briefing; a `state:` no class of the group has; a module slot the class
  does not list; `score(x)` for a score the campaign does not list (it then gives no points).
- A research topic that can never be researched (a circle of prerequisites, `salvaged()` of a craft that is not `capturable`, or a hidden topic nothing
  discovers); an item, hull or base module that can never be had; a part that no recipe can make.
- A mission whose [`offer:`](offers.md#what-the-content-check-says) can never be met or reached, holds up the story or comes too often.
- A pack skipped because it needs the original data.

What certainly never happens is reported, not what is unlikely: money, dates, chance and salvage are
assumed to come. `requires: "false"` is taken to mean "not in this campaign" and is not reported. Whether
craft overlap is judged by their shapes; `--check` loads every model for this.

The repository's own gate (`scripts/check.sh`) runs `--check --no-original` on every build, so
the `default` campaign — the template for mods — always validates. `--check` checks **every
campaign separately**, each with its own active set of packs (its parent chain, the addons that
target it and their dependencies), so an addon is validated with each campaign it applies to;
`--check --campaign <id>` checks just one.

Validation happens at the difficulty level being loaded (the default unless `--difficulty` is
given), so a typo inside one level's `variants` entry is reported whichever level is played.
For balance across levels, `--soak <scenario> --difficulty <level>` plays a battle without a
window and reports the player's fate; `--soak-pilot passive | ai | idle` chooses who flies the
player's craft (`idle` sits still: how long a defended object holds on its own).

**In your editor.** Point each file at its JSON Schema (`# yaml-language-server:
$schema=…`, see [Rulesets](rulesets.md#the-yaml-subset)) and most of these mistakes are
underlined as you type.
