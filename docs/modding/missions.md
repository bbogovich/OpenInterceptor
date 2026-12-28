# Missions

A **scenario** places fixed objects. A **mission** describes a battle by **roles** — groups of
craft whose classes, counts and arrivals vary — and says when it is won, lost or drawn, and what
happens then. Implemented in Stage 3 (part 1, app 0.3.0): `src/content/mission.rs` (the
definitions), `src/mission/` (the runtime, [architecture](../implementation/architecture/mission.md)),
`src/script/battle.rs` (the battle conditions) and `src/script/action.rs` (outcome actions).

Missions are a **rules section**, `missions:`, so they live in any rules folder (by convention
`missions/*.yaml`) and get everything rules offer: `inherit`, `variants` per difficulty level and
`{per_level: […]}` values. They appear on the launcher as *Mission: …* entries and start with
`--mission <id>`; the strategy layer (Stage 4) will generate them from the campaign.

## A worked example

```yaml
# missions/missions.yaml
missions:
  defend_station:
    name: "@mission.defend_station.name"
    briefing: "@mission.defend_station.brief"
    order: 1
    starfield_seed: 101
    player: {class: choose}
    roles:
      station: {class: guard_station, ai: idle, protect: true, at: {distance: 1.2km, bearing: [0, -8]}}
      wing: {class: comet, ai: wingman, count: 2, at: {distance: 0m, spread: 80m}}
      raiders:
        class: [scout_saucer, raider_saucer]          # each member picks one at random
        count: {per_level: [[2, 3], [3, 4], [4, 5], [5, 6]]}
        at: {distance: 6km, from: station, bearing: random}
      robots:                                          # a late arrival
        class: robot_sentinel
        count: 2
        arrive: "time > 75s and alive(station)"
        at: {distance: 5km, from: station, bearing: random}
    waves:
      - {role: raiders, when: "count(raiders) < 2 and time > 30s", count: [1, 2]}
    objectives:
      lose: destroyed(station) or not player_alive
      win: destroyed_all(raiders) and destroyed_all(robots)
    optional:
      station_untouched: hull(station) > 90%
      no_losses: count(wing) == 2
    outcomes:
      win: [score(station_defended), salvage, "relation(guard, +5)"]
      lose: [lose(guard_station), score(station_lost)]
      retreat: [score(station_abandoned)]
    chatter:
      - {when: "time > 3s", line: "@chat.saucers_inbound"}
      - {when: arrived(robots), line: "@chat.robots"}
      - {when: "hull(station) < 50%", line: "@chat.station_hurt"}
    debrief:
      win: "@debrief.defend_station.win"
      lose: "@debrief.defend_station.lose"
      retreat: "@debrief.retreat"
```

## Keys

### The mission

| Key | Type | Default | Meaning |
|---|---|---|---|
| `name` | text | the id | Shown in the launcher (usually a `@key`). |
| `briefing` | text | empty | The briefing, shown in the launcher and on a campaign's [briefing screen](screens.md#briefing-and-debriefing). There `{system}`, `{base}`, `{enemy}` and `{raid}` are replaced by the names of the battle (app 0.22.53). |
| `briefing_names` | list of names | none | For a briefing text of the original with `%s` in it: what each `%s` names, in order (`[system, enemy]`; app 0.22.53). |
| `debrief_names` | `{result: [names]}` | none | App 0.22.81. The same for the texts of `debrief`, one list for each result: `{win: [system, corporation]}`. A `%s` without a name is an error. In a text of your own write the name itself, `{system}`; known are `system`, `base`, `corporation` (the outposts' owner there) and `raid`. |
| `order` | number | 100 | Sort key among the launcher's missions. |
| `starfield_seed` | number | 1 | The star field; also seeds the mission's random choices (counts, classes, random bearings). |
| `sun` | 3 numbers | default sun | Direction towards the sun. |
| `player` | `{class, position}` | `choose`, `[0, 0, 0]` | The player's ship class (or `choose`: picked in the launcher, `--ship`) and start position. |
| `roles` | mapping name: role | — | Groups of craft (below). `player` is reserved. |
| `waves` | list | none | Reinforcements (below). |
| `objectives` | `{win, lose, draw}` | none | Conditions that end the battle (below). |
| `optional` | mapping name: condition | none | Optional objectives, latched when first met and reported on the debrief. |
| `timer` | `{after, then}` | none | A time limit: after `after` (a time) the result is `then` (`win`, `lose`, `draw`, `retreat` or `killed`; default `draw`). |
| `outcomes` | mapping result: list of actions | none | What each result does (below). Results: `win`, `lose`, `draw`, `retreat`, `killed`. A mission without `killed` outcomes uses its `lose` outcomes for it. |
| `chatter` | list of `{when, line, voice, speaker}` | none | Radio lines, each said once when its condition first holds. `voice` (optional, app 0.6.2) is a sound asset spoken on the radio with the line: `voice: sounds/colony_control.wav`, or a `cue:<Name>` (app 0.6.7). `speaker` (optional, app 0.13.1) is the voice set whose name and face the comms panel shows while the clip plays ([Radio voices › Faces](voices.md#faces-on-the-comms-panel)). |
| `debrief` | mapping result: text | none | The debrief text for each result (usually `@key`s). `killed` shows its own text if given, otherwise none: the `lose` text usually describes the objective failing, which is not what happened. The debrief appears `flight.debrief_delay` (30 s) after the result; the battle runs on meanwhile (app 0.7.4, [reference](reference.md#flight)). |
| `environment` | id | open space | Where the battle happens: an [environment](environments.md) such as `orbit` or `moon_surface`. |
| `hazards` | mapping | none | Asteroid field, minefield, black hole, ion storm ([below](#hazards)). |
| `needs` | `{missile, text}` | none | A missile that one of the player's craft must carry (app 0.22.78). In a campaign the first craft that carries it leads the squadron; if none does, `text` is said and nobody starts. Outside a campaign the player's craft is given one. |
| `flagship` | base type | none | The [capital ship](capital-ships.md) of the player's that takes the first `protect` role, with its damage (app 0.22.78). If it is lost in the battle, it is lost in the campaign. |
| `jump` | mapping | none | The mission has a [second part](#missions-in-two-parts) (app 0.22.78). |
| `jump_points` | list of arrivals | none | App 0.22.120: further [jump points](#jump-points), each placed like a role's `at` (`{distance, bearing, from}`). |
| `player.ambushed` | bool | no | App 0.22.120: the player is taken by surprise: it starts away from its jump point and standing still. |
| `cargo` | role name | none | The role whose **cargo containers** count for the campaign (app 0.9.2): the debrief reports the share still aboard (`cargo(<role>)` at the end), and a flown [convoy escort](strategy.md#logistics) delivers that share. An unknown role is a load error. |

### Roles

| Key | Type | Default | Meaning |
|---|---|---|---|
| `class` | id, or list of ids | *required* | A class, or a list: **each member picks one at random** (repeat an id to weight it). |
| `count` | number or `[min, max]` | 1 | How many; a range is rolled when the role spawns. Per level: `{per_level: [[2, 3], [3, 4], …]}`. |
| `faction` | id | the class's | Side. |
| `ai` | `enemy`, `wingman`, `target`, `idle` | `enemy` | How it is flown (wingmen follow the player). |
| `behaviour` | id | the class's | A behaviour to fly instead of the class's. |
| `protect` | bool | `false` | An objective the player must keep alive (marked on the HUD, skipped by nearest-enemy targeting). The **first** protected role is also where a campaign object stands in when the strategy layer flies this mission for a struck construction site or an attacked survey ship (app 0.20.0; [Strategy layer › The stand-in rule](strategy.md#the-stand-in-rule)). |
| `priority` | bool | `false` | App 0.22.114: what the mission turns on, such as a grappler that comes for the cargo or a courier to stop. Its members have a pulsing ring on the radar in their own colour, at any range unless cloaked. A plain fight has none. A scenario object takes the key too. |
| `state` | id | none | Model-set state, e.g. a construction stage (`build_60`): no modules or point defence. |
| `hull` | fraction | 100 % | Starting hull. |
| `destroyed_systems` | ids | none | Systems that start destroyed. |
| `speed` | number | 0 | Starting speed, m/s. |
| `formation` | id | `flight.formation` (`vee`) | Wingmen (`ai: wingman`): the [formation](reference.md#formations) they fly in (app 0.6.6). Wingmen of every wingman role take successive slots of it, so two roles never share a slot. An unknown formation is a load error. Escorts (below) use it too. |
| `escort` | role name | none | **Escorts** (app 0.9.2): each member flies in `formation` on the **newest live member** of that role (a tug), with a behaviour whose manoeuvre is [`escort`](behaviours.md#manoeuvres). A role that is not defined is a load error (`roles.x.escort: no role 'y'`). |
| `goal` | `{attack: roles}`, `{guard: roles}` or `{take: roles}` | none | What the group was sent to do ([below](#goals-and-flights)), with optional `respond` and `leash` distances (app 0.22.70). |
| `flight` | bool | `false` | They arrive as one flight, in `formation` behind the first of them, until an enemy is near (app 0.22.70). |
| `personalities` | id: weight | the class's | Behaviours each member draws from ([Behaviours](behaviours.md#personalities-pilots-that-differ), app 0.22.70). |
| `inspect` | `{range, time, line, disabled}` | none | The player can inspect its members: keep one as the target within `range` (400 m) for `time` (2 s). `line` is shown then, `{name}` being the craft (app 0.22.70). `disabled: yes` (app 0.22.105): only a disabled craft can be inspected. |
| `yields` | `{hull, line}` | none | App 0.22.105: a member shot down to `hull` (a fraction, 50 %) gives up: it is disabled for good, whatever the weapon. `line` is shown then, `{name}` being the craft. With `inspect: {disabled: yes}` it makes a capture that needs no special gun (`regents_message`). |
| `scuttle` | condition | none | App 0.22.122: while it holds, a disabled member blows itself up. The default Engine cargo: `count(guards) == 0`. [Disabled enemies](#disabled-enemies) count as gone in it. |
| `stays_disabled` | bool | no | App 0.22.123: once disabled, its members never recover. For those a mission wants stopped or taken. |
| `change` | `{when, behaviour}` | none | App 0.22.122: once `when` holds, also after the result, the members fly that behaviour and forget their goal. |
| `at` | arrival | the player's start | **Where** it enters (below). |
| `arrive` | condition | at the start | **When** it enters: the role spawns the first time this holds. |
| `delay` | time, or `[least, most]` | none | App 0.22.115: how long after `arrive` first held it really enters; with two times, drawn by lot. |

**Arrival (`at:`).**

| Key | Type | Default | Meaning |
|---|---|---|---|
| `distance` | distance | 0 m | From the reference point. |
| `bearing` | `[yaw, pitch]` degrees, or `random` | random | Direction from the reference point; `[0, 0]` is straight ahead of the player's start (−Z), positive yaw to the left. Random picks any yaw and a pitch within ±20°. |
| `from` | role name | the player's start | Place it relative to a role (the centre of its surviving members). |
| `spread` | distance | 120 m | How far apart the members are, side by side across the line of sight. |
| `clear` | distance | the bigger hull's radius, at least 25 m | App 0.22.104: free space, hull to hull, to every craft already in the battle. A member that would enter closer is moved sideways until it has it, so one ship to protect `at: {distance: 0m}` stands beside the player, not on top. |

Members face the player's start. A role placed `from` another role that has not arrived (or has
no survivors) is placed relative to the player's start.

### Goals and flights

A `goal` keeps a battle about something, and in one place (app 0.22.70):

```yaml
raiders: {class: raider_saucer, flight: true, goal: {attack: clippers, respond: 2.5km, leash: 3km}}
guards:  {class: raider_saucer, goal: {guard: outpost, respond: 3km, leash: 4km}}
escorts: {class: raider_saucer, goal: {guard: clippers, near_me: 3.5km, leash: 40km}}
```

- **`attack`**: they go for the named roles. An enemy within `respond`, or one that shoots at
  them, is met, but only while the fight is within `leash` of the goal. Once it has drifted
  farther, they return to the goal, until the defenders come back.
- **`guard`**: they keep formation on the named roles, meet hostiles that come within
  `respond` of them, and go back beyond `leash`.
- **`guard` with `near_me`** (app 0.22.72): a guard takes the nearest enemy that nobody attacks
  within `near_me` of itself; if there is none, the enemy nearest to what it guards. `respond` then
  does nothing; `leash` still counts.

- **`take`** (app 0.22.122): they want the named craft whole. Fighters shoot it only until it is disabled, with a
  disabling beam if they have one, and then fight whoever is about. A tug (`do: tow`) stays near it until it is disabled and
  drags it off. With `to: role` the tug brings it to a ship of that role, which takes it aboard with everybody in it; without, it jumps out with it.
  Once `destroy_when: condition` holds, fighters shoot to kill. The name `passenger` stands for whichever craft the
  [passenger](#somebody-aboard) is on, and works with `guard` and `attack` too.

Without `respond` or `leash` the pilot's own [`tactics:`](behaviours.md#goals-leashes-and-flights)
count. With several names each member takes one in turn. When no goal ship is left, they fight
whoever is nearest. Scenario objects take `goal:` too, naming objects.

**A shared goal** (app 0.22.71) draws only part of an attacking group; the others fight the ships:

```yaml
raiders: {class: wraith, count: 6, goal: {attack: base, chance: 75%, attackers: {per_level: [2, 3, 4, 5, 6]}}}
```

| Key | Default | Meaning |
|---|---|---|
| `chance` | 100 % | How likely a pilot that needs a target takes the goal. |
| `attackers` | no limit | No more than this many go for it at a time. `0` = none does. |
| `at_least` | 0 | While fewer than this are on it, the next pilot to choose goes, without the `chance` roll (app 0.22.72). Without `chance` and `attackers` (app 0.22.77) everyone is after the goal, and this many stay on it whoever comes to its defence. |

A pilot chooses when it has no target, or when too many others are on the one it has. Whoever is on the
goal stays on it, and the rest pick the nearest hostile outside the goal's roles. Any of these keys makes the
goal a shared one: `respond` and `leash` then do nothing. They go with `attack`, not `guard`. The
`interceptor` campaign uses this for raids on bases, outposts and mining platforms, as the original does, except that at least one
raider always goes for an outpost or platform (the original sends none on the first level).

### Waves

| Key | Type | Default | Meaning |
|---|---|---|---|
| `role` | role name | *required* | The role that gets more craft (they count as members of that role). |
| `when` | condition | *required* | Fires **once**, the first time it holds (unless `every`). |
| `count` | number or `[min, max]` | the role's count | How many. |
| `at` | arrival | the role's `at` | Where. |
| `every` | time | none | A **repeating** wave (app 0.9.2): it comes again this long after it last came, for as long as `when` still holds (`every: 120s`). |

### Jump points

*App 0.22.120; only with `flight.jump_points` in the rules (the `default` campaign has it, `interceptor` not).* Without it a
craft can start its hyperdrive anywhere. With it only inside a **jump point**: a sphere, seen on the radar as a spiral and in
the view only from inside, as lightning.

```yaml
flight:
  jump_points: {radius: 800m, time: 3s, arrival_speed: 260, ambush_distance: 6km,
                color: [0.72, 0.35, 1.0], texture: textures/jump_lightning.png}
```

| Key | Default | Meaning |
|---|---|---|
| `radius` | 800 m | From the middle to the edge |
| `time` | 3 s | The hyperdrive's countdown there. A craft carried out of the sphere breaks it off |
| `arrival_speed` | 0 | How fast the player and the wingmen come out of theirs, m/s |
| `ambush_distance` | 6 km | How far behind an `ambushed` player the way in lies |
| `color` | purple | The spiral and the lightning |
| `texture` | none | The lightning: a picture that repeats on all sides, bright on black. Without it nothing is drawn |

Which jump points a battle has:

- the one the player comes out of, at `player.position`;
- one where each role whose behaviour starts with `do: travel` is going, so a convoy's battle has two;
- those of the mission's own `jump_points:`.

Two never overlap, and none lies outside the arena. **Over a planet** (an environment with atmosphere and a `ceiling`) there are
none: the way out is up, above the ceiling, where the player is asked instead of being taken out of the battle.

AI craft with `travel`, `retreat` (`jump: true`), `tow` and `dock` fly to one before they jump. Not bound to jump points are classes
with [`free_jump`](reference.md#ship-classes), a craft with an [`off_lanes`](strategy.md#items-and-hulls) engine, the player's side once the mission is
decided or `secured`, and the step into a [second part](#missions-in-two-parts), which has a new jump point where it begins.

Leaving a campaign battle by the pause menu before it is decided, away from a jump point, is a `retreat` that costs the craft; the menu says so.

### Objectives and results

Every tick after the simulation step the mission checks, in this order:

1. the player jumped out (hyperspace) → **`retreat`**;
2. the player's craft was destroyed → **`killed`** (set by the engine, before the mission's own
   conditions);
3. `lose` → **`lose`** (checked first, so a simultaneous win and loss is a loss);
4. `win` → **`win`**;
5. `draw` → **`draw`**;
6. the `timer` → its `then`.

**`killed`** is the player's death as its own result. Its debrief headline is "YOUR CRAFT WAS
DESTROYED"; it applies the mission's `outcomes: {killed: […]}` if there are any, else the `lose`
outcomes, and shows `debrief: {killed: …}` if given, else no text. A `lose` condition such as
`destroyed(station) or not player_alive` therefore no longer reports the player's death as the
station falling: the station's text is shown only when the station falls.

```yaml
    outcomes:
      lose: [lose(guard_station), score(station_lost)]
      killed: [score(pilot_lost)]          # optional; else the lose outcomes apply
    debrief:
      lose: "@debrief.defend_station.lose"
      killed: "@debrief.killed"            # optional; else no text
```

The battle then freezes behind the **debrief**: the result, the debrief text, kills, losses and
time, the optional objectives (met or not), and the outcome's campaign actions. **Enter** (pad
**A**) flies the mission again; **Esc** or **L** returns to the launcher.

## Missions in two parts

App 0.22.78. With `jump:` the player's hyperdrive leads on to a second place instead of away, once
its condition holds:

```yaml
    roles:
      pickets: {class: raider_saucer, count: 3, at: {distance: 5km}}
      engine: {class: dominion_outpost, arrive: jumped, at: {distance: 6km}}
    jump:
      when: count(pickets) == 0
      ready: "@msg.eclipse_assault.jump"
      environment: pocket
      repair: yes
      rearm: difficulty <= captain
    objectives:
      win: destroyed(engine)
```

| Key | Type | Default | Meaning |
|---|---|---|---|
| `when` | condition | *required* | From when on the hyperdrive leads to the second part. Before that a jump leaves the battle, as ever. |
| `ready` | text | "The way is open: engage the hyperdrive" | Said when it does. |
| `environment` | id | open space | The [environment](environments.md) of the second part. |
| `at` | 3 numbers | `[0, 0, 0]` | Where the player comes out. |
| `spacing` | distance | 125 m | The player's side comes out in a row, this far apart. |
| `repair` | yes/no | no | Hull, shields, armour and systems of the player's side are whole again. |
| `rearm` | yes/no, or a condition | no | So are its missile racks. |
| `rearm_except` | list of missiles | none | These racks stay as they are. |
| `home` | `{role, within, line}` | none | In the second part the player can only jump home within this distance of the role; farther away `line` is said. `within` is 1 km if not given. If that ship is lost there is no way home any more: give the mission another end (a Nova bomb's `battle_over`, a `timer`). |

What was left of the first part (enemies, shots, wrecks, hazards) stays behind; the player's side
comes along. Roles and waves with `arrive: jumped` or `when: jumped` belong to the second part.

**`objectives.secured`** is a win that does not end the battle: from then on every way out counts as
the win, and only the player's own craft can still be lost. A win gained this way is reported when the player
jumps home, is shot down or the battle is over (`battle_over`).

The squadron a campaign sends along takes the places of the mission's own `wingman` craft, one for
one, so that a mission balanced for three wingmen does not suddenly have six.

## Somebody aboard

*App 0.22.115.* A mission can hang on a passenger: they are on one craft of a role, drawn by lot, and shuttles come
to fetch them. The default campaign's `cargo_inspection`:

```yaml
hostile: [[dominion, raiders]]      # enemies in this battle, whatever they are elsewhere
passenger:
  aboard: freighters                # the role; its inspect: tells the player which craft
  found: "The defector is aboard {name}!"
  taken: "{name} has the defector aboard"
  shuttles: [shuttle, raider_shuttle]
  seekers: {role: spotter, range: 400m, time: 20s, line: "The pirates have found them!"}
roles:
  shuttle: {class: guard_shuttle, ai: enemy, arrive: passenger_found or passenger_aboard(raider_shuttle), delay: [5s, 12s]}
  saucers: {class: scout_saucer, arrive: docking(shuttle) > 0 or docking(raider_shuttle) > 0, delay: [4s, 25s]}
objectives:
  win: passenger_away(shuttle)
  lose: passenger_lost or passenger_away(raider_shuttle)
```

| Key | Meaning |
|---|---|
| `aboard` | The role that carries them. |
| `shuttles` | Roles of either side. Give their class a behaviour with `do: dock, waits: yes` (`shuttle_pilot`): once anybody knows the craft, it becomes their goal. A shuttle that has them can be robbed when it is disabled. |
| `seekers` | How the enemy finds them: craft of `role` within `range` of a carrier for `time`, all in all. Their goal is the craft not looked at yet (`raider_spotter`). |
| `known` | `yes`: both sides know from the start which craft it is (no; app 0.22.122). |
| `stopped` | `yes`: they can be taken off a craft only once it is disabled, also the first one (no; app 0.22.122). |
| `found`, `taken` | The messages; `{name}` is the craft. |

A hostile tug that jumps out with the craft in tow has the passenger. Do not give shuttles or seekers a `goal` of their own. Once anybody knows, the craft with the passenger has the ring of
a [priority target](#roles).

**`hostile`** is a list of pairs of factions. It works in any mission, and for that battle only.

## Disabled enemies

A craft that broke down (its engines shot out) counts as disabled, and since app 0.22.125 so does one that has
[given up](reference.md#flightdisabled). What is taken from them is the campaign's [`captures`](strategy.md#captures).

With [`flight.disabled`](reference.md#flightdisabled)` {beaten: yes}` (app 0.22.122; the default campaign) disabled is as good as destroyed as soon as
**no enemy that can fight is left**, station guns included. `win`, `secured`, `arrive`, `scuttle` and the `when` of a wave then see
disabled enemies as destroyed (`destroyed_all`, `destroyed_any`), as gone (`count`), and as captured (`captured_any`) if their class is
`capturable` or `towable`. `lose` and `draw` do not. After a win those that can be taken count as captured
without being towed out. While anybody can still fight for them, disabled craft can recover.

## Hazards

`hazards:` (app 0.5.1) puts a battle in an asteroid belt, a minefield, next to a black hole or in
an ion storm. It works the same in a mission and in a [scenario](scenarios.md). Each part is
optional, and everything is deterministic for the mission's `starfield_seed`.

```yaml
hazards:
  asteroids:  {class: cosmium_asteroid, count: 45, radius: 4km, center: [0, 0, -4500], spin: 8}
  minefield:  {class: space_mine, count: 24, radius: 2500m, center: [0, 0, -3500]}
  black_hole: {position: [0, -500, -7000], pull: 12, radius: 450}
  ion_storm:  {sensors: 50%}
```

| Hazard | Keys (defaults) | What happens |
|---|---|---|
| `asteroids` | `class` (required), `count` (40), `radius` (5 km), `center` (origin), `spin` (4 °/s), `faction` | `count` objects of `class` scattered uniformly through the sphere, never within 300 m of a craft already placed; each turns at a random rate up to `spin`. They are ordinary objects: they collide, stop shots and can be shot to pieces. Asteroids are **scenery**: they show on the radar only within radar range, so a field does not flood the scopes (stations still always show). |
| `minefield` | the same; `count` (20), `radius` (2 km) | Mines of a `kind: mine` class ([Missiles and mines](weapons.md)), placed the same way, belonging to `faction` (default: the class's own). |
| `black_hole` | `position` (origin), `pull` (15 m/s²), `radius` (400 m) | Every craft and missile that can move is pulled towards `position`: `pull` m/s² at 1 km, growing with 1/d² and capped at 20 × `pull` (so at 224 m and closer it pulls its hardest). A craft that crosses `radius` is destroyed. It is drawn as a black sphere of `radius` with a turning ring of orange glows. AI pilots turn away and burn out inside 4 × `radius`, or inside 10 × `radius` while heading in. |
| `ion_storm` | `sensors` (40 %, at least 5 %) | Radar range is multiplied by `sensors`; missile locks build at half speed; the pilot is told `ION STORM: SENSORS AT 50%` as the battle starts. |

Hazards are placed **last**, after every role (and in a scenario after every object), so the
asteroids and mines keep clear of everyone. Stations and other objects that never move are not
pulled by a black hole. Choosing numbers: a black hole's pull at distance d is
`pull × (1000 / d)²`. With `pull: 12` and `radius: 450`, the pull at the edge of the radius is
12 × (1000 / 450)² ≈ 59 m/s², so a craft that accelerates at 150 m/s² can still climb out from
anywhere outside it if it thrusts away in time; one that coasts is drawn in.

Testbed scenarios: `hazard-asteroids`, `hazard-black-hole` and `hazard-minefield` (default);
`hazard-asteroids` (in an ion storm) and `hazard-black-hole` (interceptor).

## The battle context

Mission conditions (`objectives`, `optional`, `waves.when`, `arrive`, `chatter.when`) use the
[condition language](behaviours.md#the-condition-language) with the **battle context**. The
mission's **role names are constants**, so `alive(raiders)` is checked when the rules load — a
misspelled role is an error with file and line. Difficulty level names are constants too.

| Query | Type | Meaning |
|---|---|---|
| `time` | number | Seconds since the battle began. |
| `alive(role)` | true/false | Any of the role is still in the battle. |
| `count(role)` | number | How many of the role are still in the battle. |
| `destroyed_all(role)` | true/false | Every member that has arrived was destroyed. |
| `destroyed(role)` | true/false | The same as `destroyed_all` (reads better for one object). |
| `destroyed_any(role)` | true/false | At least one member was destroyed. |
| `retreated_all(role)` | true/false | Every member has left the battle by hyperspace, none destroyed. |
| `captured_any(role)` | true/false | A member was captured (towed out by a tractor beam). |
| `hull(role)` | number | The lowest hull fraction among the role's survivors (1 if none). |
| `near(role, d)` | true/false | A member is within distance `d` of the player: `near(attackers, 2km)`. |
| `arrived(role)` | true/false | The role has entered the battle. |
| `cargo(role)` | number | The share (0..1) of the role's cargo containers still aboard (app 0.9.2): modules of a `cargo: true` class, alive and mounted on a live member — or gone into hyperspace with it — over every cargo slot the members' classes have. A container shot off, torn away by a tractor or captured is no longer aboard. 0 when the role has no cargo. |
| `inspected(role)` | number | How many of the role the player has inspected (`inspect:`), lost ones included (app 0.22.70). |
| `disabled(role)` | number | How many of the role are disabled, adrift in the battle (app 0.22.115). |
| `docking(role)` | number | How many of the role have come alongside their goal (`do: dock`), done or not (app 0.22.115). |
| `passenger_found`, `passenger_spotted` | true/false | The player, or the enemy, knows which craft the [passenger](#somebody-aboard) is on (app 0.22.115). |
| `passenger_aboard(role)`, `passenger_away(role)` | true/false | The passenger is aboard a craft of the role, or has left the battle with it (app 0.22.115). |
| `passenger_lost` | true/false | The craft they were on was destroyed (app 0.22.115). |
| `player_alive` | true/false | The player's ship is still in the battle. |
| `player_hull` | number | The player's hull fraction. |
| `player_retreated` | true/false | The player jumped out. |
| `nova_time` | number | Seconds since a Nova bomb (a missile with `fuse`) went off; −1 before (app 0.22.16). |
| `jumped` | true/false | The battle is in its [second part](#missions-in-two-parts) (app 0.22.78). |
| `nova_bombs` | number | Nova bombs (missiles with a `fuse`) left on the player's side, in racks or in flight (app 0.22.78). |
| `battle_over` | true/false | A Nova bomb's `ends_battle_after` has run out (app 0.22.16). When no objective decides the battle then, it ends as a **draw** (app 0.22.19); the original's final missions count it a win when an X-COM Patton is still in the battle — `win: battle_over and alive(patton)`. |
| `difficulty` | number | The difficulty level's index (compare with level names). |
| `random(p)` | true/false | True with probability `p` per check (seeded). |

!!! warning "Enemies that escape"
    An enemy that jumps out was not destroyed, so `win: destroyed_all(raiders)` alone never comes true once one has
    got away, and the battle does not end. When driving them off is enough, write
    `win: arrived(raiders) and count(raiders) == 0`; otherwise add a `draw:` for it or a time limit.

## Actions

`outcomes` lists **actions**, written as calls: `score(station_defended)`, `relation(guard, +5)`,
or a bare name (`salvage`). They are checked when the rules load — an unknown action or a wrong
argument is an error. **Battle** actions run in the battle; **campaign** actions are listed on
the debrief now and will be applied by the strategy layer (Stage 4).

| Action | Arguments | Scope | Meaning |
|---|---|---|---|
| `message(text)` | text (a `@key` or words) | battle | Show a line on the message display. |
| `intel(table)` | name | campaign | Reveal one useful entry of an [intelligence table](story.md#intelligence) (app 0.22.70). |
| `advance(topic, share)`, `discover(topic)`, `reveal(system)`, `track(raid)` | names, number | campaign | The [story's actions](story.md#intelligence) of the same names (app 0.22.70). |
| `score(name)` | id | campaign | Add a mission score entry. |
| `money(n)` | number | campaign | Add (or take) money. |
| `relation(faction, n)` | id, number | campaign | Change the player's standing with a faction (applied by the strategy layer since app 0.12.1, campaigns with dynamic relations only; a faction not in `relations.start` starts from 0 — the default campaign's `relation(guard, +5)` gives the player's own faction a standing nothing reads). |
| `salvage` | — | campaign | Collect salvage from destroyed enemies. |
| `capture` | — | campaign | Keep the craft captured by tractor beam. |
| `lose(asset)` | id | campaign | The player loses an asset (an outpost, a facility). |
| `set_flag(name)` | id | campaign | Set a campaign flag. |
| `recover(<item>, <count>)` | App 0.22.116: so many of the item go into the store of the base the craft came from: what a captured ship had aboard. |
| `cargo_lost` | — | campaign | The convoy's cargo never arrives. |
| `cargo_captured` | — | campaign | The enemy takes the cargo to a supply depot. |
| `script(file:function)` | `scripts/<file>.ois:<function>` | battle | Run a [Tier 2 script](scripts.md) at the battle's end, in the battle context (app 0.18.0): its battle actions show on the message display, its campaign actions join the debrief's list. It may loop over a role's members with `for each` and the `members`, `member_alive`, `member_hull`, `member_distance` queries. |

Quote an action that contains a comma or a `+` sign in a YAML flow list:
`[score(x), "relation(guard, +5)"]`.

## The missions shipped

| Campaign | Missions |
|---|---|
| `default` | `defend_station`, `convoy_ambush`, `construction_defence`, `intercept_scouts`, and since app 0.6.4 `colony_defence`, `ground_strike`, `outpost_raid`, `asteroid_hunt`, `pocket_ambush`; since app 0.10.1 the serial's finale `eclipse_assault` ([Story layer](story.md#the-default-campaigns-serial)) (`missions/missions.yaml`; text in `text/en/missions.yaml`). Construction defence and convoy ambush are the [logistics](../specification/design/logistics.md) missions; the convoy ambush is flown from the strategy map since app 0.9.2 ([below](#the-convoy-ambush-app-092)), construction defence is not generated yet. The five from app 0.6.4 are worked examples of environments, hazards and ground installations (below). |
| `interceptor` | `xcom_base_defense`, `defend_freighter_convoy`, `deep_space_encounter`, `attack_alien_outpost`, `destroy_alien_probe` — five of the original's 27 types, with the original's own names, briefings and debriefs by key (`@orig.BRIEFING_TYPE_1`, `@orig.DEBRIEF_XBASE_WIN` …, read from the CD); the force compositions are derived (DEV-041). `%s` in an original briefing is filled by the strategy layer later and shows as written for now. |

### Capital ships, colonists and prisoners (app 0.22.77)

| Mission | The player | Shows |
|---|---|---|
| `defend_capital` | keeps the raiders off a carrier, destroyer or frigate | a campaign object in a protected role, with the modules the player fitted |
| `colony_ship_boarders` | stops pirates from boarding a colony ship | `do: dock`, `docked(role)` |
| `colony_ship_defence` | keeps grapplers from towing the habitats away | `prisoners: true`, `taken(role)` |
| `rescue_station`, `rescue_prison_ship`, `rescue_fort` | silences the guns so that a transport can take the prisoners off | `armed(role)`, an `arrive` condition with a time and an event |

How the campaign uses them: [Capital ships, colony ships and prisoners](capital-ships.md).

### The secret war (app 0.22.70)

Four default-campaign missions whose reward is what the Guard *learns*
([intelligence tables](story.md#intelligence)):

| Mission | The player | Shows |
|---|---|---|
| `rescue_agent` | keeps saucers off an unarmed rocket until it jumps | `goal: attack` with a short leash, `retreated_all` as the win |
| `courier_hunt` | shoots down a courier before it jumps | `goal: guard` on a moving ship |
| `cargo_inspection` | finds a defector on one of three freighters, then guards the shuttle that fetches them | [`passenger:`](#somebody-aboard), `hostile:`, `delay:` |
| `mining_raid` | stops harvesters that dig at rocks in turn | `do: dock` with `stops:` |
| `strange_ring` | destroys a ring, or disables its research ships, within five minutes | `timer: {after: 5min, then: lose}` |
| `survey_flight` | stops a survey ship and takes its charts | `yields:`, `inspect: {disabled: yes}` |
| `runaway` | sees a stolen shuttle to its jump point while tugs try to drag it back to a frigate | `goal: {take: passenger, to:, destroy_when:}`, `change:`, `passenger: {known:, stopped:}` |
| `regents_message` | stops a messenger without destroying it, then holds close to take the message off | `yields:`, `inspect: {disabled: yes}`, `inherit:` |
| `supply_raid` | destroys two guarded supply ships beyond radar range | reached through `track(raid)` |

### Examples: environments, hazards and ground installations (app 0.6.4)

Five missions of the default campaign each show one feature a mission can use. Read them in
`resources/default/missions/missions.yaml`; copy one as the start of your own.

| Mission | Shows | How |
|---|---|---|
| `colony_defence` | A surface battle protecting a ground installation | `environment: moon_surface`; the role `colony: {class: guard_colony, ai: idle, protect: true}` (a `kind: ground` class, set down on the terrain); raiders placed `from: colony`; a wave while the colony lives; `lose: destroyed(colony)`; an optional `colony_untouched: hull(colony) > 90%`; a chatter line with a radio `voice:`. |
| `ground_strike` | Attacking ground turrets | `environment: dusk_hills`; `flak: {class: dominion_flak, ai: enemy, at: {…, spread: 1200m}}` — anti-air batteries spread along the hills; an escort that arrives after 60 s (`arrive:`). |
| `outpost_raid` | A raid in orbit, with wingmen | `environment: orbit` (the planet backdrop); a `dominion_outpost` with guards placed `from: outpost`; two Meteor wingmen; `outcomes: {win: [score(outpost_destroyed), salvage]}`. |
| `asteroid_hunt` | A hazard in open space | No environment; `hazards: {asteroids: {class: cosmium_asteroid, count: 50, radius: 5km, center: [0, 0, -5000], spin: 8}}`; scouts spread among the rocks; a draw when the last has got away. |
| `pocket_ambush` | A small arena with a sensor hazard | `environment: pocket` (a 12 km arena); `hazards: {ion_storm: {sensors: 65%}}`; hot-rods close by. |

Each has a `killed` debrief (`@debrief.killed`) so that being shot down never shows the text for
the objective failing. Over a terrain, craft placed less than 300 m above the ground start at
300 m (app 0.6.4), so a role placed `from` a ground installation does not start inside a hill;
installations themselves are set down on the ground, and other static objects (a station over a
surface) float one radius clear of it (app 0.6.7).

Measured with `--soak <mission> --soak-pilot ai --difficulty cadet` (app 0.6.4):
`colony_defence` win at 43 s, `outpost_raid` win at 99 s; `ground_strike`, `asteroid_hunt` and
`pocket_ambush` make kills but are still running at 300 s — the AI pilot is a weaker pilot than a
player, so these are not balance verdicts.

The launcher's **Simulator** flies any mission with another environment, added hazards and a
larger or smaller enemy force, without editing its file ([User guide › Simulator](../user-guide/simulator.md)).

`--soak <mission id>` plays a mission without a window and prints its result
(`soak mission defend_station (ranger, ai): lose after 132 s; …`, then hits taken, shots fired by enemies and friends, and kills); see
[Validating a mod](validating.md). `--soak-pilot` chooses who flies the player's craft:
`passive` (flies at the nearest enemy, never shoots), `ai` (its class's behaviour) or `idle`
(sits still and does nothing). The idle pilot measures how long a defended object holds on its
own — the balance check for a defence mission: at the lowest level an undefended station or base
should hold for at least 150 s (R-MSN-011; the default campaign's `defend_station` is held to it
by a unit test).

### The convoy ambush (app 0.9.2)

`convoy_ambush` was rebuilt to the user's design for supply-convoy battles, and is the worked
example of cargo, tugs, escorts and repeating waves:

- **The convoy**: two cargo clippers (`supply_ship`, role `clippers`, `protect: true`) making for
  their jump point at 47 m/s with the behaviour `supply_run` (manoeuvre `travel`, 24 km, then
  the hyperdrive: about ten minutes). Each clipper is built to take punishment and carries
  **twelve cargo pods** (`supply_pod`: `cargo`, `towable`, `capturable`) and one slow-recharging
  **point-defence laser** (`supply_pd`, a turret that shoots missiles and close fighters) as
  [modules](stations.md#cargo-containers-and-moving-hubs). `cargo: clippers` makes the pods count.
- **Grappler tugs** (role `tugs`, behaviour `tug`: `tow` with `range: 8km`, `escape: 3km`) come
  45 s in, then again every two minutes from 140 s (`waves: … every: 120s`) while a clipper lives. A tug goes
  for a disabled clipper if there is one, else the nearest pod; a tractored pod is **torn off**
  its clipper ("CARGO CONTAINER TORN AWAY"), hauled 3 km from where it was taken, and the tug
  jumps out with it — captured.
- **Escorts** (role `escorts`, `escort: tugs`, `formation: vee`, behaviour `tug_escort`) arrive
  with each tug and fly in formation on it, breaking off to attack anything hostile within
  1.5 km of the tug or of themselves.
- **Raiders** (behaviour `freighter_raider`, `prefer: {freighter: 4, player: 1.2}`) go for the
  clippers to cripple them for the tugs; hot-rods go for the escort fighters.
- **Win and lose**: `lose: captured_any(clippers) or destroyed_all(clippers) or cargo(clippers) == 0`
  — the Dominion wins by taking a clipper or every pod; `win: count(clippers) == 0 and
  cargo(clippers) > 0` — every clipper has left (jumped, or lost) with cargo still aboard. A
  crippled clipper that never makes its jump ends the battle after 15 minutes in a **draw**
  (`timer: {after: 15min, then: draw}`), and what is still aboard is delivered. Optional
  objectives: `all_cargo` and `both_clippers`.
- **Chatter** marks the grapplers' arrival, a quarter of the cargo lost and a minute to the jump.
- **As the survey battle** (app 0.20.0): the default campaign's `logistics.survey_mission` is
  this mission too. One `survey_ship` — a light hull with two sample containers — stands in for
  the `clippers` role (its first protected role), so everything above applies to that one ship
  and its two containers ([Strategy layer › Survey ships and their battle](strategy.md#survey-ships-and-their-battle)).

## Common errors

| Message | Cause |
|---|---|
| `missions.x: roles.y.class: needed (a class id or a list)` | A role without `class`. |
| `roles: 'player' is reserved (the player's craft)` | A role named `player`. |
| `unknown name 'raider'` (in a condition) | A misspelled role or query; role names are checked. |
| `waves[0]: unknown role 'z'` / `at.from: unknown role 'z'` | A wave or arrival names a role that does not exist. |
| `roles.y.ai: 'x' is not enemy, wingman, target or idle` | A bad `ai`. |
| `timer.then: 'x' is not win, lose, draw, retreat or killed` | A bad timer result. |
| `outcomes.x: results are win, lose, draw, retreat and killed` | An unknown result name. |
| `outcomes.win: unknown action 'teleport' (known: …)` | An unknown action, or a wrong argument. |
| `chatter[2]: needs line:` | A chatter entry without its line. |
| a chatter `voice:` clip that does not load | The start-up `sound: …` line names it (`--check` does not load voice clips yet); the line is still shown, silently. |
| `hazards.minefield: needs a class` | A hazard without `class`. |
| `hazards: position needs [x, y, z]` (or `center`) | A position with the wrong number of values. |
| `mission x: hazards: unknown class 'y'` (`--check`) | A hazard class that the rules do not define. |
| `hazards.asteroids: unknown faction 'y'` | A bad `faction` (reported when the battle starts). |
| `mission x: unknown environment 'y'` (`--check`) | An `environment:` that no `environments:` entry defines. |
