# Music

Battles and the strategy screen play **interactive music** (app 0.11.0, plan item 6.4): a
music set has **states** — calm, threatened, fighting, the star map — each a list of
**segments**, and **stingers** played once when a mission is won or lost. The music changes
state only when a segment ends, so it never cuts off mid-phrase. Music is **rules data**: a
campaign without a `music:` section is silent, and a mod can replace or add sets without code.

Requirement: [R-CPN-012](../specification/requirements/campaigns.md#r-cpn-012-video-and-music).
Every key with its type: [Mod file reference › `music`](reference.md#music). How the engine plays
it: [Architecture › Audio › Music](../implementation/architecture/audio.md#music-app-0110).
The player sets the music volume in the launcher ([User guide › Settings](../user-guide/settings.md#settingsyaml)).

## The states

| State | When it plays |
|---|---|
| `cruise` | In a battle with no hostile craft within `threat_range` of the player. Also the fallback for any state a set does not define. |
| `threat` | A hostile craft is within `threat_range` (default 12 km), but none within `battle_range`. |
| `battle` | A hostile craft is within `battle_range` (default 4 km). |
| `strategy` | On the strategy screen; also on the main menu when the set has no `menu` state. |
| `strategy_contacts` | App 0.22.137: on the strategy screen while the player sees a hostile contact on the map. Without it `strategy` goes on. |
| `menu` | On the main menu (app 0.14.0), when the first set defines it. |

"Hostile" means a live ship of a faction hostile to the player's; stations and other static
objects do not count. Only these state names are used by the engine; a set may define
others, but nothing will ask for them.

**What counts as a contact.** Raids that `stays`, places the player is attacking, visitors that are not attacking anything, and
factions that are not hostile do not. The state changes when a segment ends, so keep segments under half a minute.

**Mixed order** (app 0.22.137). `shuffle: [strategy, strategy_contacts]` plays all segments of those states once, in a mixed
order, before any is repeated. It suits whole tunes. An addon that replaces only the `strategy` list of the default campaign
keeps its `strategy_contacts`: replace both.

Without it each state's segments play **in turn** (the first, the second, … then the first again). When a
segment ends the player starts the next segment of whatever state is wanted *now*, so a fight
that starts in the middle of a cruise segment brings in the battle music at the end of that
segment.

## Stingers

| Stinger | When it plays |
|---|---|
| `victory` | A mission's result is decided as a win (with the computer voice, before the debrief). |
| `death` | Any other result (lose, draw, retreat, killed). |
| `good`, `bad` | On the strategy screen (app 0.16.2): `good` when a battle flown from the map was won (as the map returns), when research completes and when the campaign ends in a victory; `bad` after any other battle result and on a defeat (DEV-059). The `interceptor` sets map them to the CD's loops; the default campaign's music has none, so nothing plays there. |

A stinger plays once, over the segment that is playing.

### Cues in a battle

*App 0.22.171.* A set can have stingers for what happens in a battle. While one plays, the music goes on at a third of its level. A set
without them is silent at these moments, as the `interceptor` sets are.

| Stinger | When it plays | Rank |
|---|---|---|
| `setback` | A station that the mission protects (`protect: yes`) is destroyed. | 5 |
| `wingman_lost` | A wingman is destroyed, or the player's own craft while another can be [taken over](reference.md#flight). | 4 |
| `arrival_big` | An enemy capital ship, or a craft with a superweapon, arrives. | 3 |
| `arrival_<faction id>` | Anybody else of that faction arrives, friend or enemy (`arrival_raiders`). | 2 |
| `arrival_enemy`, `arrival_friend` | Somebody arrives whose faction has no cue of its own. | 2 |
| `kill` | The player destroys an enemy craft (not a mine). | 1 |

One cue plays at a time: a cue of a higher rank cuts a lower one short, and any other is dropped, not put off. The same arrival cue is not
heard again for eight seconds, so a squadron that comes one by one, or several groups together, has one. Craft that are there from the start
have none. (A friendly capital ship ranks with `arrival_big`.)

## Which set plays

- **In a battle** one of the campaign's sets is chosen by the battle's star-field seed (set
  `seed mod number of sets`), so the same battle always has the same music and different
  battles vary.
- A set with **`factions: [<faction>]`** (app 0.22.109) plays only in battles where one of them takes part, and is then the
  only choice. The default campaign's `strange` set does this for the visitors: unresolved chords and a slow
  heartbeat, and theremins in the battle. The `pirates` set (app 0.22.171) has a shanty for battles with the `raiders`.
  A faction that the mission makes the player's [friend](missions.md) counts only if it brought at least as many craft as there are enemies.
- **On the strategy screen** the first set plays its `strategy` state (or its `cruise`).
- **On the main menu** the first set plays its `menu` state, else its `strategy` state.
- Every other screen — the launcher, the credits roll, the viewer, the asset browser, videos and cutscenes — is
  silent.

## A worked example: the default campaign

The default campaign's music is synthesised by `tools/default_assets/music.py` (Python standard
library only, deterministic): cruise, threat and battle of two seamless four-bar loops each, eight versions of one theme for the
star map and three tense ones for contacts (app 0.22.137), a shanty for the pirates in six loops and the seven cues of a battle (app 0.22.171), and two stingers, written as 16 kHz mono WAVs to `resources/default/music/`.

```yaml
# resources/default/rules/music.yaml
music:
  serial:
    states:
      cruise: [music/cruise1.wav, music/cruise2.wav]
      threat: [music/threat1.wav, music/threat2.wav]
      battle: [music/battle1.wav, music/battle2.wav]
      strategy: [music/strategy1.wav, music/strategy2.wav]
    stingers: {victory: music/victory.wav, death: music/death.wav}
    threat_range: 10km
    battle_range: 3500m
    volume: 55%
```

The generated WAVs are committed (since main `16a9954`, an exception to the repository's
`*.wav` safety net); run `music.py` again only after changing its score.

## The `interceptor` campaign

`packs/interceptor/rules/music.yaml` maps the original's three loop sets by file name from the
player's own data (`Loops/` on the CD; `original:<file>.wav` finds a file by name in any
layout): for each set, five `cruise`, five `threat` and five `battle` segments, and the `death`,
`victory`, `good` and `bad` stingers. The strategy screen plays each set's cruise segments as
its `strategy` state (*derived*: what the original plays on its strategy screens is not mapped).

The original also has **transition tables** (`Loops/*.wtl`) that say how one segment leads to
another; they are not read. The engine always changes at the end of a segment
([DEV-053](../implementation/deviations/index.md)).

## Writing your own

1. Make loops that start and end at the same point in the bar, so a segment can follow itself
   or another state's segment without a click. Any WAV the engine reads works (PCM 8/16-bit,
   MS ADPCM, IMA ADPCM).
2. Put them in your pack (`music/…`) and list them under `states`. A state may be a single file
   instead of a list: `threat: music/threat.wav`.
3. Set `threat_range` and `battle_range` for your battles' scale, and `volume` for the set's
   level against the effects.
4. `--check` validates the section; the sounds themselves are loaded when the game starts, and
   a file that fails prints a `sound: …` line.

Several sets in one campaign are allowed: a battle picks one by its seed. An addon can add a set
or replace one by id like any other definition ([Rulesets](rulesets.md#layering-inherit-delete-and-list-edits)).

## Volume

What you hear is `volume` (the set's) × the player's **music** volume (`settings.yaml`
`audio.music`, 70 % by default). The player's **effects** volume scales every other sound —
weapons, explosions, voices, the computer voice — but not the music or its stingers.

## Not built yet

- Switching rules as data (the design's `switch:` list with conditions); the states are chosen
  by the fixed nearest-hostile rule above.
- The original's `.wtl` transition tables; CD audio tracks; `good` and `bad` stingers for the
  default campaign (the strategy screen plays them since app 0.16.2, but the default music has
  none).
- Music in cutscenes (a cutscene's `sounds` are named event sounds) and over videos (a video's
  own soundtrack plays).

## Errors

| Message | Cause |
|---|---|
| `music.x: a music set needs states (cruise, threat, battle, strategy)` | No `states`. |
| `music.x: shuffle: there is no state 'y'` | `shuffle` names a state the set does not have. |
| `music.x: states.y: no segments` | A state with an empty list. |
| `sound: <file>: …` (at start-up; since app 0.16.2 also from `--check`) | A segment or stinger file that is missing or does not decode. |
