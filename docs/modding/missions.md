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
      win: [score(station_defended), salvage, "relation(senate, +5)"]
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
| `orders` | text | none | App 0.22.126: the primary objective in a few words, for the briefing (a `@key`). |
| `secondary`, `tertiary` | mapping id: objective | none | App 0.22.126: objectives that do not decide the battle ([below](#three-classes-of-objectives)). |
| `guards` | role name | none | App 0.22.126: the attacked ship's own fighters. A campaign that knows how many it has says so (a research ship's escorts). |
| `recovers_all` | bool | `no` | After a win every disabled enemy craft is brought home, whoever there is to fetch them, and none blows up in tow ([Recovery](#recovery); app 0.22.169). For battles at a base, which can send its own people out. Default campaign: `defend_station` and `pirate_strike`. |
| `jump_only` | bool | `no` | The hyperdrive works at a jump point only, to the very end: also when the battle is decided and no enemy is left for the moment (app 0.22.144). |
| `timer` | `{after, then}` | none | A time limit: after `after` (a time) the result is `then` (`win`, `lose`, `draw`, `retreat` or `killed`; default `draw`). |
| `outcomes` | mapping result: list of actions | none | What each result does (below). Results: `win`, `lose`, `draw`, `retreat`, `killed`. A mission without `killed` outcomes uses its `lose` outcomes for it. |
| `chatter` | list of `{when, after, line, voice, speaker}` | none | Radio lines, each said once when its condition first holds, or with `after: 15s` (app 0.22.141) once it has held for that long without a break. `voice` (optional, app 0.6.2) is a sound asset spoken on the radio with the line: `voice: sounds/colony_control.wav`, or a `cue:<Name>` (app 0.6.7). `speaker` (optional, app 0.13.1) is the voice set whose name and face the comms panel shows while the clip plays ([Radio voices › Faces](voices.md#faces-on-the-comms-panel)). |
| `debrief` | mapping result: text | none | The debrief text for each result (usually `@key`s). `killed` shows its own text if given, otherwise none: the `lose` text usually describes the objective failing, which is not what happened. The debrief appears `flight.debrief_delay` (30 s) after the result; the battle runs on meanwhile (app 0.7.4, [reference](reference.md#flight)). |
| `debrief_if` | list of `{result, when, text}` | none | App 0.22.161: other words for the same result: the first entry for that result whose condition holds at the end is said instead of its `debrief`. |
| `cutscene` | mapping `before` or a result: cutscene id | none | App 0.22.173. Short films around the battle ([Cutscenes](cutscenes.md)): `before` plays ahead of the flight, and `win`, `lose`, `draw`, `retreat` and `killed` when the battle has ended so, ahead of the debriefing. `killed` has to be named itself: `lose` does not stand in for it. An id without a file `cutscenes/<id>.yaml` is a load error. |
| `environment` | id | open space | Where the battle happens: an [environment](environments.md) such as `orbit` or `moon_surface`. |
| `hazards` | mapping | none | Asteroid field, minefield, black hole, ion storm ([below](#hazards)). |
| `offer` | mapping | none | App 0.22.148: [how a campaign offers the mission](offers.md): as a flight on the map, a place, a message or a chapter. Not inherited. |
| `needs` | `{missile, text}` | none | A missile that one of the player's craft must carry (app 0.22.78). In a campaign the first craft that carries it leads the squadron; if none does, `text` is said and nobody starts. Outside a campaign the player's craft is given one. |
| `flagship` | base type | none | The [capital ship](capital-ships.md) of the player's that takes the first `protect` role, with its damage (app 0.22.78). If it is lost in the battle, it is lost in the campaign. |
| `hostile`, `friendly` | list of faction pairs | none | Who is at war, or at peace, in this battle only: `hostile: [[dominion, raiders]]`, `friendly: [[guard, raiders]]` (app 0.22.161). Both go before what the campaign thinks of them. |
| `jump` | mapping | none | The mission has a [second part](#missions-in-two-parts) (app 0.22.78). |
| `objects` | list | none | App 0.22.134: [single objects](#single-objects) by position. |
| `jump_points` | list of arrivals | none | App 0.22.120: further [jump points](#jump-points), each placed like a role's `at` (`{distance, bearing, from}`). |
| `player.ambushed` | bool | no | App 0.22.120: the player is taken by surprise: it starts away from its jump point and standing still. |
| `cargo` | role name | none | The role whose **cargo containers** count for the campaign (app 0.9.2): the debrief reports the share still aboard (`cargo(<role>)` at the end), and a flown [convoy escort](strategy.md#logistics) delivers that share. An unknown role is a load error. |

### Roles

| Key | Type | Default | Meaning |
|---|---|---|---|
| `class` | id, or list of ids | *required* | A class, or a list: **each member picks one at random** (repeat an id to weight it), or takes the next with `in_turn`. |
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
| `in_turn` | bool | `false` | App 0.22.164: with a list as `class`, the members take its classes one after the other (and from the first again) instead of by lot. `class: [a, b, c], in_turn: yes, count: 3` brings one of each. A wave begins with the first again. |
| `as_written` | bool | `false` | App 0.22.158: its members come in the very classes given here, whatever the enemy has by now ([Better craft](reference.md#better-craft)). For craft the story names. |
| `flight` | bool | `false` | They arrive as one flight, in `formation` behind the first of them, until an enemy is near (app 0.22.70). |
| `personalities` | id: weight | the class's | Behaviours each member draws from ([Behaviours](behaviours.md#personalities-pilots-that-differ), app 0.22.70). |
| `inspect` | `{range, time, line, disabled}` | none | The player can inspect its members: keep one as the target within `range` (400 m) for `time` (2 s). `line` is shown then, `{name}` being the craft (app 0.22.70). `disabled: yes` (app 0.22.105): only a disabled craft can be inspected; since app 0.22.150 it need not be the target, being near is enough. The screen shows how near to come and how long to stay. |
| `yields` | `{hull, line}` | none | App 0.22.105: a member shot down to `hull` (a fraction, 50 %) gives up: it is disabled for good, whatever the weapon. `line` is shown then, `{name}` being the craft. With `inspect: {disabled: yes}` it makes a capture that needs no special gun (`regents_message`). |
| `scuttle` | condition | none | App 0.22.122: while it holds, a disabled member blows itself up. The default Engine cargo: `count(guards) == 0`. [Disabled enemies](#disabled-enemies) count as gone in it. |
| `powers` | role name | none | App 0.22.144: **generators**. One of them stands `at.distance` from each member of that role (`count` is then not needed), and when it is destroyed its own one is disabled for good. The role must stand further up in `roles:`. Test for `active(flak) == 0`, not `count`, so that a battery without power counts as beaten. |
| `flees` | bool | yes | App 0.22.166: `no`: its members fight on, however often they are disabled ([`flees_after`](reference.md#flightdisabled)). |
| `stays_disabled` | bool | no | App 0.22.123: once disabled, its members never recover. For those a mission wants stopped or taken. |
| `change` | `{when, behaviour}` | none | App 0.22.122: once `when` holds, also after the result, the members fly that behaviour and forget their goal. App 0.22.128: `goal:` as well, or instead of `behaviour`, gives them another goal: `{when: gone(envoys), goal: {attack: [courier, escorts]}}`. |
| `orders` | list | none | App 0.22.136: what they are told to do, line by line ([Orders](#orders-and-paths)). Not together with `goal`, `change` or `escort`; only for `ai: enemy`. |
| `path` | points, or `{points, then}` | none | App 0.22.136: points they fly through ([Paths](#paths)). |
| `at` | arrival | the player's start | **Where** it enters (below). |
| `arrive` | condition | at the start | **When** it enters: the role spawns the first time this holds. |
| `delay` | time, or `[least, most]` | none | App 0.22.115: how long after `arrive` first held it really enters; with two times, drawn by lot. |
| `surprise` | bool | no | App 0.22.126: the briefing's picture of the forces keeps quiet about it. |
| `home` | role name | none | App 0.22.126: the role whose ship has the hangar its members go back to (`do: hangar`). |
| `turns` | `{when, faction}` | none | App 0.22.127: once `when` holds, its members and their modules count for `faction`. The turned station: `{when: docked(rescuers) > 0, faction: guard}`. |
| `spare` | condition | none | App 0.22.127: while it holds, the player's wingmen do not shoot at its members or their modules unless ordered to. `armed(station) == 0` keeps a silenced station standing. |
| `part_of` | role name | none | App 0.22.163: its members are not new craft but modules of that role's members: those whose class is in `class:`. Goals, conditions, `holds_out:`, `falls:` and `protect:` can then speak of a station's parts. The role it names must stand before it; `count:`, `at:` and `arrive:` have no meaning here. Two roles may share a part. |
| `falls` | condition | none | App 0.22.163: once it holds, every member is destroyed, whatever it has left. It is nobody's kill. |
| `superweapon` | `{target, when, fires, closes_to}` | none | App 0.22.161: its members charge the [superweapon](#superweapons-and-lost-causes) of their class and fire it at the nearest member of the role `target`; from `when` on, or as soon as they are there. App 0.22.163: with `fires: <condition>` a charged gun holds its shot until that is true. |
| `holds_out` | `{hull, shields, while}` | none | App 0.22.161: while the condition `while` holds (without it: to the end) no shot takes the hull below the share `hull`, or a shield bank below the share `shields`. With `hull` shots do not disable it either. Everything it does lose shows. A superweapon is not bound by it. |
| `heading` | `[yaw, pitch]` degrees | towards the player's start | App 0.22.127: which way its members face and move when they enter, as in `bearing`. Give a ship that travels the player's own heading, or the two fly at each other. |
| `aim` | fraction | the behaviour's `skill.aim` | App 0.22.126: how well its members and their gun modules shoot, all of them alike. Without it each gun has the skill of its own behaviour: the carrier's siege guns never miss a station, its batteries do miss fighters. |

**Arrival (`at:`).**

| Key | Type | Default | Meaning |
|---|---|---|---|
| `distance` | distance | 0 m | From the reference point. |
| `bearing` | `[yaw, pitch]` degrees, or `random` | random | Direction from the reference point; `[0, 0]` is straight ahead of the player's start (−Z), positive yaw to the left. Random picks any yaw and a pitch within ±20°. |
| `from` | role name | the player's start | Place it relative to a role (the centre of its surviving members). |
| `each` | yes/no | no | App 0.22.151, with `from`: the members are shared out among the members of that role, each placed `distance` and `bearing` from its own one (a `random` bearing is drawn for each). `spread` then holds between those with the same one. Escorts for every ship: `count: 6, at: {from: scholars, each: yes, distance: 250m, bearing: random}`. |
| `spread` | distance | 120 m | How far apart the members are, side by side across the line of sight. |
| `clear` | distance | the bigger hull's radius, at least 25 m | App 0.22.104: free space, hull to hull, to every craft already in the battle. A member that would enter closer is moved sideways until it has it, so one ship to protect `at: {distance: 0m}` stands beside the player, not on top. |
| `hangar` | role name | none | App 0.22.126: it comes out of the hangar of that role's ship, instead of everything above ([Carriers](#carriers-and-docking)). |
| `portal` | role name | none | App 0.22.171: it comes out of the hyperspace portal of that role's station (`portal:` of its class), while that is open; once it has closed nobody comes. Not together with `hangar`. |
| `docked` | role name | none | App 0.22.172: it lies at a berth of that role's ship or station (its `dock` points) when it appears, and its `do: dock` begins there: the time it stays counts from that moment. With no such ship left nobody comes. App 0.22.173: whoever is docked with a ship that leaves by hyperspace goes with it. |
| `jump_point` | `random`, `other`, `nearest`, `entry` or a number | none | App 0.22.127: it comes out of one of the battle's [jump points](#jump-points): any, drawn by lot for each arrival; any but the player's own (`other`, app 0.22.130); the one nearest to `from`; the one the player came by (`entry`, app 0.22.166); or, by its number from 1, one of the mission's own `jump_points:` (app 0.22.131). It faces the `from` role. `distance` and `bearing` do not count then. |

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
  farther, they return to the goal, until the defenders come back. The name `player` stands for the
  player's craft (app 0.22.144): they go for it past nearer wingmen, and `flight.attackers` does not hold them back.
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

### Orders and paths

App 0.22.136. `orders:` says in words what a group does, without naming behaviours:

```yaml
grapplers:
  class: grappler
  at: {distance: 6km, bearing: [30, 0]}
  orders:
    - {do: steal_cargo, of: lamplighter, to: carrier}
    - {when: destroyed_all(carrier), do: escape}
```

The **last line in the list whose `when:` has held** counts. Only the first line may leave
`when:` out; it then counts from the start. A list whose first line has a `when:` leaves the craft
to their own behaviour until then. A line that begins to count is a fresh start: the stay of a
docking, the leader and the goal of the line before are forgotten. A line, once passed, never
comes back. Craft that enter later are given the line that counts at that time.

| `do:` | What they do | `of:` | Also |
|---|---|---|---|
| `attack` | fight the named groups ([goal](#goals-and-flights) `attack`) | needed | `leash`, `respond`, `chance`, `attackers`, `at_least` |
| `destroy` | the same, and at least one (`at_least`) stays on it whoever defends it | needed | as `attack` |
| `disable` | shoot until it is adrift, then leave it (goal `take`) | needed | `leash`, `respond`, `at_least` |
| `defend` | stay with it and meet what comes near (goal `guard`) | needed | `leash`, `respond`, `near_me` |
| `follow` | keep formation on its newest member and leave the fighting to others | needed | |
| `escort` | keep formation and fight what comes near | needed | |
| `dock` | go alongside and stay as long as the behaviour says | needed | |
| `steal_cargo` | tugs take pods and modules at once and fly off with them | optional: without it, whatever is nearest | `to:` |
| `capture` | tugs wait for the craft to be disabled and tow it away | needed | `to:` (else they jump out with it) |
| `board` | dock and take it over; only for the `boarders` or `rescue` of the mission's [`boarding:`](#ships-that-can-be-boarded) | from `boarding:` | |
| `travel` | fly to the group, to `point:` or along the `path:`; with none, straight on | optional | `point: [x, y, z]` |
| `patrol`, `circle` | go round the group, `point:`, or where they are | optional | `point:`, `radius:` |
| `escape` | run for a jump point, or jump from where they are | | |
| `return` | back into a hangar | | `to:` a role (else the role's `home:`) |
| `stand_off` | keep their distance and shoot | optional | |
| `hold` | stay where they are | | |
| *(no `do:`)* | `behaviour: id`, flown as that behaviour | optional: whom it attacks | |

- `of:` and `to:` are role names (`of:` may be a list: each member takes one in turn, and
  `passenger` works as in a goal). The [distances and shares](#goals-and-flights) mean what they mean in `goal:`.
- A line may name a `behaviour:` to fly the order with. It must have a state that can do it
  (for `dock` a `do: dock` state, for `capture` a `do: tow` one), else the mission says so.
- `lay_mines` and `scan` are not in the engine yet, and are refused when the mission is read.
- `change:` and `goal:` keep working in missions that do not use `orders:`.

**Who flies an order.** The line's `behaviour:`; else the role's `behaviour:`, if it can do this;
else the [rules' `orders:` table](behaviours.md#the-orders-table); else the class's own behaviour, if
it can. If nothing can, the battle shows `MISSION ERROR: roles.x: dock: the rules do not say how
y flies this` once, and the craft carry on as before. `steal_cargo` and `capture` also need a
class with a tractor beam. `--check` reports every line that no behaviour can fly for one of the
role's classes.

### Paths

App 0.22.136. `path:` is a list of points `[x, y, z]` in metres, in the mission's coordinates (as
`player.position`; straight ahead of the player's usual start is −z):

```yaml
rounds:
  class: scout_saucer
  path: {points: [[0, 0, -3000], [1500, 200, -4500]], then: loop}
```

`then: stop` (the default, and what the plain list `path: [[…]]` does) stops at the last point;
`then: loop` begins again. A role with a `path:` and no `orders:` travels it from the start (and
then takes no `goal:` or `escort:`). With `orders:`, the path is flown while the line that counts is
`travel` without `of:` or `point:`, or names a `behaviour:` with a `do: path` state. Each member keeps its
own place beside the points, and a point counts as passed when a craft is near enough to turn
for the next, so slow turners cut the corners more widely.

### Waves

| Key | Type | Default | Meaning |
|---|---|---|---|
| `role` | role name | *required* | The role that gets more craft (they count as members of that role). |
| `when` | condition | *required* | Fires **once**, the first time it holds (unless `every`). |
| `count` | number or `[min, max]` | the role's count | How many. |
| `at` | arrival | the role's `at` | Where. |
| `every` | time | none | A **repeating** wave (app 0.9.2): it comes again this long after it last came, for as long as `when` still holds (`every: 120s`). |
| `after` | time, or `[least, most]` | 0 | App 0.22.126: how long after `when` first held it comes; since 0.22.127 also two times, drawn by lot each time. |
| `times` | number | 1 (with `every`: no limit) | App 0.22.126: it comes whenever `when` holds again, this many times at most. |
| `still` | condition | none | App 0.22.132, with `after`: checked while the wave is on its way. Once it no longer holds the wave is called off, does not count, and may be due again when `when` holds. |
| `orders` | list | the role's | App 0.22.136: the [orders](#orders-and-paths) of those who come with this wave. |
| `path` | points, or `{points, then}` | the role's | App 0.22.136: their own [path](#paths). |

Craft that come out of a `hangar` wait while the ship they are aboard is disabled and will recover (app 0.22.132).

So a wave may wait for the one before: `{role: shuttles, when: gone(shuttles), after: 60s, times: 2}` sends the next pair a minute after the last of a
pair is destroyed, disabled or home again. With `when: returned(shuttles) > 0` a pair that succeeds brings the next one; with
`gone(shuttles) and returned(shuttles) == 0` a pair that succeeds is the last.

**Wait for `gone(role)` or `active(role)`, not `count(role)`.** `count(raiders) == 0` also waits for a wreck with a broken engine that drifts
about; `active(raiders) == 0` does not. The default campaign's waves use the latter since app 0.22.127.

### Jump points

*App 0.22.120; only with `flight.jump_points` in the rules (the `default` campaign has it, `interceptor` not).* Without it a
craft can start its hyperdrive anywhere. With it only inside a **jump point**: a sphere, seen on the radar as a spiral and in
the view only from inside, as lightning.

```yaml
flight:
  jump_points: {radius: 800m, time: 10s, stay: no, arrival_speed: 260, ambush_distance: 6km,
                notice: 15s, open_time: 2s, color: [0.72, 0.35, 1.0], texture: textures/jump_lightning.png}
```

| Key | Default | Meaning |
|---|---|---|
| `radius` | 800 m | From the middle to the edge |
| `time` | 3 s | The hyperdrive's countdown there. A craft carried out of the sphere breaks it off |
| `stay` | yes | App 0.22.131. `no`: a craft only has to *start* its hyperdrive inside; carried out of the sphere, the countdown goes on |
| `arrival_speed` | 0 | How fast the player and the wingmen come out of theirs, m/s |
| `ambush_distance` | 6 km | How far behind an `ambushed` player the way in lies |
| `notice` | 0 | App 0.22.130: a jump point opens this long before a role or a wave comes out of it: a bubble of lightning seen from outside, and a flashing spiral on the radar; since app 0.22.131 the sound `jump_alarm` too. 0: it does not |
| `open_time` | 2 s | How long the bubble takes to grow. It collapses in half of that, with a flash, once nobody else is on the way there |
| `color` | purple | The spiral and the lightning |
| `texture` | none | The lightning: a picture that repeats on all sides, bright on black. Without it nothing is drawn |

Which jump points a battle has:

- the one the player comes out of, at `player.position`;
- one where each role whose behaviour starts with `do: travel` is going, so a convoy's battle has two;
- those of the mission's own `jump_points:`.

Two never overlap, and none lies outside the arena. **Over a planet** (an environment with atmosphere and a `ceiling`) there are
none: the way out is up, above the ceiling, where the player is asked instead of being taken out of the battle.

**Announced arrivals** (`notice`). They hold for whoever comes with `at: {jump_point: …}`, not for arrivals at a `distance` and not for hangars. The point is
chosen when it opens. An arrival never comes sooner than `notice` after its condition holds, whatever its `delay` or `after` says; so for craft that
should be there when something happens, ask for something that happens 15 seconds before.

AI craft with `travel`, `retreat` (`jump: true`), `tow` and `dock` fly to one before they jump. Not bound to jump points are classes
with [`free_jump`](reference.md#ship-classes), a craft with an [`off_lanes`](strategy.md#items-and-hulls) engine, the player's side once the mission is
decided or `secured` (and, since app 0.22.141 with [`stay_for_enemies`](reference.md#flight), no enemy that can fight is left), and the step into a [second part](#missions-in-two-parts), which has a new jump point where it begins.

Leaving a campaign battle by the pause menu before it is decided, away from a jump point, is a `retreat` that costs the craft; the menu says so.

**When to use one.** Whoever comes later into a battle in space should come out of a jump point, so that the player is warned; the default campaign does
so throughout. Give the mission a `jump_points:` where the enemy should come from, and the role or wave `at: {jump_point: other}`. Three exceptions: craft that
launch from a ship or a station (`hangar:`, or close by it), craft that were there all along but out of sight, and battles over a planet.

### Jumping out

*App 0.22.131.* `flight.jump_effect` says how a craft looks while its hyperdrive counts down. Copies of its own model, covered in lightning, grow out of its middle;
the craft fades in and out, and is gone in a lens flare as the countdown ends. It is only a picture. Without the key a craft just vanishes.

```yaml
flight:
  hyperspace_time: 10s                 # the countdown away from jump points
  jump_effect: {texture: textures/jump_lightning.png, color: [0.72, 0.35, 1.0], time: 10s,
                shells: [0, 3, 6], grow: 4s, fade: 1s, size: 1.5, repeat: 0.8, blinks: 3}
```

| Key | Default | Meaning |
|---|---|---|
| `texture` | required | The lightning: a picture that repeats on all sides, bright on black |
| `color` | purple | Its colour and that of the flare |
| `time` | 10 s | How long the whole takes. Its end falls on the end of the countdown: keep it equal to `jump_points.time` and `hyperspace_time`. A damaged drive takes longer and shows nothing at first |
| `shells` | `[0, 3, 6]` | When each copy leaves the craft, seconds |
| `grow`, `fade` | 4 s, 1 s | How long each grows, and then fades |
| `size` | 1.5 | Its size at the end, 1 being the craft |
| `repeat` | 1 | How often the picture repeats along the craft's radius |
| `blinks` | 3 | How often the craft comes back before it is gone |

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

### A cutscene before or after the battle

App 0.22.173.

```yaml
missions:
  all_in:
    cutscene: {before: fleet_gathers, win: regent_escapes}
```

Each key is optional. A scene is shown once for a battle, in the campaign, for a mission from the
list, in the simulator and in the editor's test flight; flying the mission again shows it again.
Esc, Enter, a click or the gamepad skips it. The closing scene comes when the debriefing is due
(or when the player leaves a campaign battle before that), and the campaign takes the result
once, whether the scene is watched or skipped. Battles without a screen (off-screen battles,
`--soak`) have no cutscenes. The mission editor shows the keys with the other simple ones.

### Three classes of objectives

*App 0.22.126.* `win` and `lose` are the **primary** objectives: they decide the battle. Two more classes do not:

- **secondary**: not needed to win, often rewarded;
- **tertiary**: what the intelligence service would like. The default campaign rewards these with research topics nobody needs to go on.

```yaml
    orders: "@orders.empty_chairs"
    objectives:
      lose: destroyed(station)
      win: retreated_all(carrier) or destroyed(carrier)
    secondary:
      clippers_safe: {keep: not destroyed_any(clippers), text: "@task.clippers_safe", reward: ["money(60000)"]}
      carrier_down: {when: destroyed(carrier), text: "@task.carrier_down", hidden: true, reward: ["money(600000)"]}
    tertiary:
      shuttle_taken: {keep: disabled(shuttles) > 0, text: "@task.shuttle_taken", reward: ["discover(taken_scholars)"]}
```

| Key | Default | Meaning |
|---|---|---|
| `when` | none | Met once this has held |
| `keep` | none | Met if this holds when the battle has been **won**. `when`, `keep` or `each` is required; `id: <condition>` is short for `when` |
| `each`, `of` | none | App 0.22.161: instead of `when` and `keep`, an objective that is **counted**: `each` is a number, `reward` is paid that many times, whatever the result, and the debriefing says *(7 of 10)* with `of`. |
| `text` | the id | What the briefing and the debriefing call it |
| `hidden` | no | Not told until it is met |
| `about` | none | App 0.22.127: the role it is about. A campaign that sends none of that role (a research ship without freighters) drops the objective |
| `reward` | none | [Actions](#actions), as in `outcomes` |

### Carriers and docking

*App 0.22.126; only with `flight: {docking: yes}` (the `default` campaign has it, `interceptor` not).* Without it a craft that docks just stays close by.

**Dock points.** Every craft has one on its back and one under its belly, found from its model. A model may place its own: attachment points whose names
begin with `dock` (in Blender an empty or a face group, as for [other attachments](models.md)). `do: dock` flies to the nearest free one, the two craft
are turned until the points meet, and the smaller one is then held by the bigger and moves with it. A station holds whatever docks at it. The hold ends
when `duration` is over, when either is destroyed, or when the one that came is disabled.

**Hangars.** An attachment point named `hangar` (`slot_hangar` in the default models) is where craft come out (`at: {hangar: carrier}`) and go back in
(`home: carrier` and [`do: hangar`](behaviours.md#manoeuvres)). A craft that is home has left the battle safely.

**A carrier** is a class of kind `capital` with a hangar and modules: guns that look every way, each with a target of its own, and shield generators. The
example is `dominion_carrier` in `resources/default/rules/consortium.yaml`: four siege guns for stations (`carrier_gun`, which leaves fighters alone with
`prefer: {fighter: 0}`) and four batteries for fighters (`carrier_battery`), by turns round the hull (app 0.22.140).

What a docking is worth is the mission's business: `docking(role)` counts those that came alongside, `returned(role)` those that got back into their
hangar, `delivered(role)` those that docked and then left safely by either way. Use one or several in `win`, `lose`, `secondary` or a score.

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

**`objectives.over`** (app 0.22.127) says when a secured battle ends by itself: when the condition holds, and no sooner, even with no enemy left.
Use it when something is still to come. In `station_turned` the station is won back (`secured`), but the battle goes on until the convoy has come
through or been stopped and the pirates are gone. The player may leave at any time and has won; while enemies are about, by a jump point (app 0.22.141). `secondary` objectives with `keep:` are judged at
the end.

The squadron a campaign sends along takes the places of the mission's own `wingman` craft, one for
one, so that a mission balanced for three wingmen does not suddenly have six.

## One mission, many battles

`random:` (app 0.22.128) saves writing the same mission several times. It holds groups of choices. For every battle one choice of each group is drawn and
merged over the mission, by the same rules as [inheritance](rulesets.md): keys replace, `key+` adds to a list, an empty value removes.

```yaml
diplomatic_envoy:
  roles:
    host: {class: science_station, ai: idle, protect: true, at: {distance: 10.5km, bearing: [0, 0]}}
    raiders: {class: raider_saucer, count: 3, arrive: arrived(envoys), at: {jump_point: random}}
  # … the rest of the mission …
  random:
    place:
      - {}                                    # as above: open space
      - {environment: orbit}
      - {environment: pocket}
    host:
      - {weight: 2, briefing: "@mission.envoy_station.brief"}
      - {briefing: "@mission.envoy_mine.brief", roles: {host: {class: mining_facility, faction: prospectors}}}
    enemy:
      - {}
      - {roles: {raiders: {class: [patched_rod, hotrod]}}, chatter+: [{when: arrived(raiders), line: "@chat.envoy_pirates"}]}
```

- The groups' names are yours; the groups are merged in the order they are written.
- `weight` (default 1) says how likely a choice is beside the others of its group.
- A choice may hold any key of a mission except `random` itself. Give all choices the same `name`: the offer is made before the draw.
- There may be 64 combinations at most. `--check` reads every one, and an error names the choice: `missions.diplomatic_envoy (random.host[1]): …`.
- In a campaign the draw is made for the briefing, which shows the battle that will be flown. In the Launcher every start draws again. `--soak` draws by
  its `--seed`.

## Ships that can be boarded

*App 0.22.127.* Enemy shuttles can take a ship over by docking with it. It then belongs to them and makes for a jump point. Shot at enough, it
stops, and a shuttle of the player's side can win it back. The default campaign's `voyage_pirates` ("The question ship"):

```yaml
boarding:
  ships: [scholar, clippers]
  boarders: [shuttle_a, shuttle_b, shuttle_c]
  rescue: rescue
  avengers: [raiders]
  runs: stolen_run
  runs_at_least: 6km
  stops_after: {per_level: [700, 900, 1100, 1300]}
  taken: "{name} has been boarded! Shoot until it stops"
roles:
  shuttle_a: {class: hijack_shuttle, arrive: "time > 40s", at: {jump_point: random, from: scholar}}
  rescue: {class: guard_shuttle, behaviour: rescue_shuttle, ai: enemy, protect: true,
           arrive: stranded(scholar) + stranded(clippers) > 0, at: {jump_point: nearest, from: scholar}}
waves:
  - {role: shuttle_a, when: gone(shuttle_a) and boardable(scholar) + boardable(clippers) > 0, after: [60s, 90s], times: 2}
```

| Key | Type | Default | Meaning |
|---|---|---|---|
| `ships` | roles | *required* | Whose ships can be taken over, the most wanted first. |
| `boarders` | roles | *required* | The enemy craft that dock with them. Each role picks a ship of its own while there are enough. |
| `rescue` | role | none | The craft of the player's side that docks with a stopped ship and wins it back. |
| `avengers` | roles | none | Enemy craft that shoot at a ship once it has been won back. |
| `destroy` | `{ships, when}` | none | Ships the `avengers` shoot at from `when` on although nobody has taken them: `{ships: [scholar], when: docking_failed(shuttle_a)}`. |
| `runs` | behaviour | *required* | What flies a stolen ship away. |
| `runs_at_least` | distance | 0 | It makes for the nearest jump point at least this far off, or for the farthest if none is. |
| `stops_after` | number | never | Damage to armour and hull after which it gives up and drifts. |
| `taken`, `stopped`, `retaken` | text | plain English | The messages; `{name}` is the ship. |

- `boarders` and `rescue` need a behaviour with `do: dock`; how long they stay alongside is that state's `duration`. Do not give them a `goal`.
- A stolen ship has no shields. The player's side does not destroy it on purpose, but it can be destroyed.
- A ship that has been won back is not boarded again.
- A stolen ship that jumps out is lost: it does not count in `escaped`, `cargo` or as a kill.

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

## Superweapons and lost causes

*App 0.22.161.* A ship class can have a [`superweapon:`](reference.md#superweapons): a gun that charges for minutes, for all to
see, fires once, and may break its owner. The mission says at whom and from when. Its conditions `time_to_fire(role)` and
`fired(role)` let everything else follow the gun's clock instead of repeating its numbers: change a stage's time and the
reinforcements and radio lines move with it.

```yaml
    friendly: [[guard, raiders]]                 # for this battle only
    roles:
      station: {class: gateway_station, holds_out: {hull: 25%, while: not fired(ring)}}
      ring:
        class: gateway_ring                      # a class with a superweapon:
        arrive: "time >= 105s"
        at: {jump_point: 2, from: station}       # faces the station
        superweapon: {target: station}
        holds_out: {hull: 80%, while: not fired(ring)}
      patrols: {class: senate_patrol, arrive: "time_to_fire(ring) <= 45s", at: {jump_point: 3, from: carrier}}
    objectives:
      lose: destroyed(ring) and active(carrier) == 0      # no win: this battle cannot be won
    secondary:
      shuttles_away: {each: escaped(shuttles), of: members(shuttles), text: "@task.shuttles_away", reward: ["money(25000)"]}
    debrief: {lose: "@debrief.gateway.left"}
    debrief_if:
      - {result: lose, when: destroyed(ring), text: "@debrief.gateway.ring"}
```

A story sometimes needs a battle that is lost whatever the player does. What keeps it worth flying:

- **Leave out `win`.** The result is then `lose`, and no screen says *victory*. Put what the player did achieve into `secondary`
  objectives with rewards of their own, and tell of it with `debrief_if`.
- **`holds_out` instead of enormous hit points.** The target shows every hit it takes, and still falls at its time and not before.
- **Lose it piece by piece** (app 0.22.163). `part_of:` makes a station's modules roles, each with its own `holds_out:` and a `falls:` a little
  later: a good defence wins time, and the piece goes all the same. `superweapon: {fires: gone(coils)}` ties the shot to the last of them.
  The Battle of Gateway does this with the three rings of its [portal](reference.md#portals).
- **Do not give it away.** Neither the briefing nor the radio should say that the station is lost before it is. Roles with
  `surprise: yes` stay out of the briefing's picture of the forces.
- **Give a new order after the shot**, with a radio line at `fired(role)`.
- In the story give the event `replayable: no`, or an arc's `retry:` offers it again because it was lost.

`superweapon: {closes_to: 1.5km}` (app 0.22.171) moves the firer in a straight line towards its target while it charges, so that it is this
far from it, centre to centre, when it is charged. Nothing that hits it changes its pace. Without the key it stays where it arrived.

The checker reports a role with `superweapon:` whose class has none.

## Disabled enemies

A craft that broke down (its engines shot out) counts as disabled, and since app 0.22.125 so does one that has
[given up](reference.md#flightdisabled). What is taken from them is the campaign's [`captures`](strategy.md#captures).

With [`flight.disabled`](reference.md#flightdisabled)` {beaten: yes}` (app 0.22.122; the default campaign) disabled is as good as destroyed as soon as
**no enemy that can fight is left**, station guns included. `win`, `secured`, `arrive`, `scuttle` and the `when` of a wave then see
disabled enemies as destroyed (`destroyed_all`, `destroyed_any`), as gone (`count`), and as captured (`captured_any`) if their class is
`capturable` or `towable`. `lose` and `draw` do not. After a win those that can be taken count as captured
without being towed out. While anybody can still fight for them, disabled craft can recover. Craft that were towed out of the battle, or ran from it for good
(`flees_after`), count as destroyed too (app 0.22.166).

### Recovery

*App 0.22.166; with `flight.disabled.recovery_team`.* Somebody has to bring a disabled craft home.

- **During the battle:** the campaign's [grapplers](strategy.md#grapplers) wait outside. For each enemy fighter, drone or freighter that drifts
  helpless, one comes in by the jump point the player came by (`flight.jump_points`; without it, where the player started), takes it in tow
  and jumps out. If its craft is destroyed or recovers, it goes for the next. Each comes once and takes one craft.
- **After a win:** as many come home as there is somebody for: one for each grappler not lost, one for each craft of the player's squadron with
  a working tractor beam, and `recovery_team` more, less those already towed out. What is in tow comes first, then the most valuable,
  by the prices of the parts and the crew that [`captures`](strategy.md#captures) makes of them.
- **What the mission wants** is not counted and always comes home: craft of a role with `stays_disabled`, or one that `win` or `secured` asks about with
  `disabled`, `captured_any`, `inspected` or `active`. Grapplers leave it alone, and it never blows up in tow.
- **With `recovers_all: yes`** (app 0.22.169) all of them come home after a win, and none blows up. Grapplers work as usual during the battle.

## A disabled ship that several sides want

*App 0.22.170.* `claim:` makes a battle a race for one big ship that drifts without engines. Each side sends recovery craft, one kind after
another, and whoever gets her going flies her home.

```yaml
roles:
  hulk: {class: dominion_frigate, ai: enemy, hull: 45%, at: {distance: 3.5km}}
  their_shuttles: {class: dominion_shuttle, behaviour: hulk_shuttle, ai: enemy, count: 2, arrive: "false", at: {jump_point: 1, from: hulk}}
  our_rescue: {class: rescue_transport, behaviour: hulk_rescue, ai: enemy, protect: true, arrive: "false", at: {jump_point: 2, from: hulk}}
  pods: {class: dominion_escape_pod, ai: enemy, count: 3, arrive: "false", at: {distance: 150m, from: hulk}}
claim:
  ship: hulk
  sides:
    dominion: {shuttles: their_shuttles}     # her owner first
    guard: {rescue: our_rescue, grapplers: yes}
  tugs: 2
  tugs_for: {dominion_carrier: 3}
  flees: heads_home
  leaves: heads_home
  pods: pods
objectives:
  win: salvaged(hulk) or destroyed(hulk)
  lose: carried_off(hulk)
```

| Key | Type | Default | Meaning |
|---|---|---|---|
| `ship` | role | needed | The ship, one craft. She is helpless from the start: no engines and no guns, and she does not recover by herself |
| `sides` | by faction | needed | Who wants her, **the side she belongs to first** |
| `sides.<faction>.rescue` | role | none | One visit takes her over and repairs her |
| `sides.<faction>.shuttles` | role | none | The first to dock takes her over, the second repairs her |
| `sides.<faction>.tugs` | role | none | Tugs (`do: tow`) that drag her out together |
| `sides.<faction>.grapplers` | bool | no | The player's [grapplers](strategy.md#grapplers) are this side's tugs |
| `sides.<faction>.first` | time | `first` | When this side's first craft come |
| `sides.<faction>.taken`, `repaired` | text | none | The messages when she changes hands and when she is under way. `{name}` is the ship |
| `tugs`, `tugs_for` | number, by class | 2 | How many tugs it takes to move her |
| `first`, `next` | time | 30s, 15s | The first craft come after `first`; when all of one kind are lost, the next kind comes after `next` |
| `repair` | fraction | 60% | The share of their hit points her engines get back |
| `flees` | behaviour | needed | Flies her out once she is repaired |
| `leaves` | behaviour | needed | Takes the recovery craft home when there is nothing left to do |
| `fuse` | time | 60s | When her owners have nobody left to send, she blows up after this long, unless somebody gets aboard |
| `pods` | role | none | Her escape pods, launched at that moment. They are nobody's kill |
| `abandoned` | text | none | The message then |

Every role a side names needs `arrive: "false"`: the race calls it in. A kind with `count: 0` is passed over. A repaired ship can be stopped
again, and then the race goes on with the craft that are left. Once repaired she belongs to the faction that did it, guns and all.
One of the player's grapplers may take an enemy's escape pod in tow instead; each fetches one.

| Condition | Meaning |
|---|---|
| `salvaged(role)` | The ship has left in the hands of the player's side |
| `carried_off(role)` | She has left in somebody else's |
| `abandoned(role)` | Her owners have given her up |

The campaign starts such battles by itself: see [Ships adrift](capital-ships.md#ships-adrift). The twelve of the default campaign are in
`resources/default/missions/hulks.yaml`.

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

**Several fields** (App 0.22.134). `asteroid_fields:` and `minefields:` are lists whose entries take
the keys of `asteroids` and `minefield`, and stand beside them. A mission without them reads and
flies as before.

```yaml
hazards:
  asteroids: {class: cosmium_asteroid, count: 30, radius: 2km, center: [0, 0, -5000]}
  asteroid_fields:
    - {class: cosmium_asteroid, count: 20, radius: 1km, center: [3000, 0, -2000]}
  minefields:
    - {class: space_mine, count: 8, radius: 500m, center: [-2000, 0, -3000]}
```

**Round a role** (App 0.22.151). An entry of `minefields:` or `asteroid_fields:` with `around: role` lays one such
field round *each* member of that role; `center` is then measured from the member. The role has to be there from the start
(no `arrive:`), and a scenario, which has no roles, cannot use it.

```yaml
hazards:
  minefields:
    - {class: laser_mine, around: scholars, count: 6, radius: 900m}   # three scholars: 18 mines
```

Hazards are placed **last**, after every role (and in a scenario after every object), so the
asteroids and mines keep clear of everyone. Stations and other objects that never move are not
pulled by a black hole. Choosing numbers: a black hole's pull at distance d is
`pull × (1000 / d)²`. With `pull: 12` and `radius: 450`, the pull at the edge of the radius is
12 × (1000 / 450)² ≈ 59 m/s², so a craft that accelerates at 150 m/s² can still climb out from
anywhere outside it if it thrusts away in time; one that coasts is drawn in.

Testbed scenarios: `hazard-asteroids`, `hazard-black-hole` and `hazard-minefield` (default);
`hazard-asteroids` (in an ion storm) and `hazard-black-hole` (interceptor).

## Single objects

App 0.22.134. `objects:` puts one thing each at a position, without a group: a wreck, a buoy, one
rock or one mine.

```yaml
objects:
  - {class: cosmium_asteroid, position: [2500, 300, -1500], scenery: yes, spin: 2}
  - {class: space_mine, position: [-800, -200, -1800]}
```

| Key | Type | Default | Meaning |
|---|---|---|---|
| `class` | id | *required* | A ship or object class. |
| `position` | `[x, y, z]` metres | *required* | Where it is. |
| `heading` | `[yaw, pitch]` degrees | `[0, 0]` | Which way it faces. |
| `faction` | id | the class's | Its side. |
| `scenery` | bool | `no` | Part of the landscape, like a field's rocks: nobody's target. |
| `spin` | °/s | 0 | How fast it tumbles. |

Objects are placed after the roles and jump points and before the hazards. They belong to no role,
so conditions cannot count them: use a role for what the mission turns on.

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
| `modules_lost(role)` | number | Modules shot or torn off the ships and stations of the role ([capital ships](capital-ships.md)). |
| `docking(role)` | number | How many of the role have come alongside their goal (`do: dock`), done or not (app 0.22.115). Since app 0.22.132 one destroyed while alongside no longer counts. |
| `returned(role)` | number | App 0.22.126: how many are back in their hangar. |
| `delivered(role)` | number | App 0.22.126: how many docked and then left the battle safely, by hangar or jump. |
| `active(role)` | number | App 0.22.127: how many are in the battle and at work: not disabled, broken down or beaten. |
| `hurt(role, share)` | number | App 0.22.151: how many of the role have less than that share of their hull left, or are out of the fight altogether (disabled, destroyed or away), so a ship destroyed after it was hurt still counts once. Help that comes ship by ship: `arrive: "hurt(scholars, 90%) >= 2"`. |
| `fired(role)` | true/false | App 0.22.161: a member has fired its [superweapon](#superweapons-and-lost-causes), and the beam has ended. |
| `time_to_fire(role)` | number | App 0.22.161: seconds until the next member is charged; 0 from then on (also while it holds its shot, `fires:`), and very large while nobody charges. |
| `stolen(role)`, `stranded(role)`, `retaken(role)` | number | App 0.22.127, with [`boarding:`](#ships-that-can-be-boarded): how many have been taken over so far and not won back; how many of those are stopped and still there; how many have been won back. |
| `boardable(role)` | number | App 0.22.127: how many boarders can still take over: in the battle and never taken yet. |
| `escaped(role)` | number | App 0.22.127: how many have left the battle safely in their own hands. |
| `shields(role)` | number | App 0.22.173: the lowest share of their shields the role's survivors have left, both banks together (1 if none, and for craft without shields): `arrive: shields(base) < 3%`. |
| `player_damage(role)` | number | App 0.22.172: the damage the player has done to ships of this role while they were not the player's enemies, in points before shields and armour. For `turns:`: bystanders who mind being shot at, but not a stray shot. Shots of wingmen and anybody else do not count. |
| `distance(role, role)` | metres | App 0.22.128: between the nearest members of two roles; very large while either is not there. A trigger for arriving: `arrive: distance(courier, host) < 5km`. |
| `docking_failed(role)` | true/false | App 0.22.127: the role came to dock (`do: dock`), none of it has, and none will: its last wave is beaten, or what it was to dock with (its `goal`, or the `ships` of [`boarding:`](#ships-that-can-be-boarded)) is gone. |
| `gone(role)` | true/false | App 0.22.126: the role has arrived, and none of it is at work any more: all destroyed, disabled, beaten or away. |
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

`outcomes` lists **actions**, written as calls: `score(station_defended)`, `relation(senate, +5)`,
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
| `relation(faction, n)` | id, number | campaign | Change the player's standing with a faction (applied by the strategy layer since app 0.12.1, campaigns with dynamic relations only; a faction not in `relations.start` starts from 0 — the default campaign's `relation(senate, +5)` gives the player's own faction a standing nothing reads). |
| `salvage` | — | campaign | Collect salvage from destroyed enemies. |
| `capture` | — | campaign | Keep the craft captured by tractor beam. |
| `lose(asset)` | id | campaign | The player loses an asset (an outpost, a facility). |
| `set_flag(name)` | id | campaign | Set a campaign flag. |
| `recover(item, count)` | item, number | campaign | App 0.22.116: so many of the item go into the store of the base the craft came from: what a captured ship had aboard, or goods as a reward. |
| `craft(hull)` | [hull](strategy.md) | campaign | A craft of this class joins the base the player flew from, or the first base whose hangar has room; with no room anywhere it is not delivered, and the log says so. Not yet in a released version. |
| `deliver(type)` | base type | campaign | A [capital ship](capital-ships.md) joins for nothing, once only, as the story's action does. Not yet in a released version. |
| `research(topic)` | topic | campaign | The topic is finished and known. Not yet in a released version. |
| `page(entry)` | [encyclopaedia](story.md#encyclopaedia) id | campaign | Opens that page of the Archive, whatever its `unlock`. A page that should only be had this way has `given: yes`. Not yet in a released version. |
| `finish_research` | none | campaign | One topic being worked on is finished at once. |
| `one_of(…)` | choices | campaign | One of several, [drawn by lot](#one-of-several-drawn-by-lot). Not yet in a released version. |
| `cargo_lost` | — | campaign | The convoy's cargo never arrives. |
| `cargo_captured` | — | campaign | The enemy takes the cargo to a supply depot. |
| `script(file:function)` | `scripts/<file>.ois:<function>` | battle | Run a [Tier 2 script](scripts.md) at the battle's end, in the battle context (app 0.18.0): its battle actions show on the message display, its campaign actions join the debrief's list. It may loop over a role's members with `for each` and the `members`, `member_alive`, `member_hull`, `member_distance` queries. |

### One of several, drawn by lot

`one_of(…)` holds choices separated by `|`. Each is a weight, a colon and what it does; several
actions are joined with `&`, and `nothing` does nothing:

```yaml
    outcomes:
      win:
        - "one_of(6: money(150000) | 1: page(late_echo) | 1: finish_research & set_flag(thanked) | 2: nothing)"
```

A choice is as likely as its weight is of the sum (here 6 in 10, 1 in 10, 1 in 10 and 2 in 10). It
is drawn when the campaign takes the battle's result, with the campaign's own random numbers, so
that a saved game draws the same again; without a `one_of` nothing is drawn. A choice cannot hold
`message`, `script` or another `one_of`. Its names are checked like any others. The debriefing of
a battle flown without a campaign shows the call as written. For a lot that hands out each thing
only once, use an [intelligence table](story.md#intelligence) with `intel(table)`.

Quote an action that contains a comma, a colon or a `+` sign in a YAML flow list:
`[score(x), "relation(senate, +5)"]`.

## The missions shipped

| Campaign | Missions |
|---|---|
| `default` | `defend_station`, `convoy_ambush`, `construction_defence`, `intercept_scouts`, and since app 0.6.4 `colony_defence`, `ground_strike`, `outpost_raid`, `asteroid_hunt`, `pocket_ambush`; since app 0.10.1 the serial's finale `eclipse_assault` ([Story layer](story.md#the-default-campaigns-serial)) (`missions/missions.yaml`; text in `text/en/missions.yaml`). Construction defence and convoy ambush are the [logistics](../specification/design/logistics.md) missions; the convoy ambush is flown from the strategy map since app 0.9.2 ([below](#the-convoy-ambush-app-092)), construction defence is not generated yet. The five from app 0.6.4 are worked examples of environments, hazards and ground installations (below). |
| `interceptor` | `xcom_base_defense`, `defend_freighter_convoy`, `deep_space_encounter`, `attack_alien_outpost`, `destroy_alien_probe` — five of the original's 27 types, with the original's own names, briefings and debriefs by key (`@orig.BRIEFING_TYPE_1`, `@orig.DEBRIEF_XBASE_WIN` …, read from the CD); the force compositions are derived (DEV-041). `%s` in an original briefing is filled by the strategy layer later and shows as written for now. |

### The Consortium (app 0.22.126)

| Mission | What it is |
|---|---|
| `shadow_falls` | Chapter 1: two bands of pirates at two survey ships, then two squadrons of saucers that shoot at everybody. They are a `surprise` |
| `empty_chairs` | Chapter 2: a carrier at a science station, with three waves each of raiders and shuttles, five grapplers and a squadron at two clippers |
| `science_boarding`, `science_siege`, `science_robbery`, `science_carrier` | Dominion raids on a station: its people, the station itself, the cargo, and all of it with a carrier |
| `science_pirates`, `voyage_ambush`, `voyage_pirates`, `pirate_ambush` | Pirates at a station; either enemy at a research ship, the pirates with boarding shuttles ([`boarding:`](#ships-that-can-be-boarded)); pirates at a convoy or survey ship |
| `carrier_chase` | A strike force met on its way |
| `station_turned` | A science station that has changed sides: silence its guns, cover the Guard shuttle that takes it back, and help a convoy that runs into pirates meanwhile (`secured`, `over`, `turns`, `spare`, `docking_failed`) |
| `diplomatic_envoy` | A Senate courier calls on a station, a company's works or a research ship; its shuttle must get there, stay and come home (`random:`, `distance()`, `change: {goal:}`) |

They are in `missions/chapters.yaml` and `missions/consortium.yaml`.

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
| `strange_ring` | stops a ring's research ships within ten minutes; they are far apart in a ball of laser mines, each with a cluster of mines and robots of its own; the first one hurt calls saucers in three waves, the second two frigates, the third a carrier, which brings a last research ship that has to be stopped beside her (app 0.22.159) | `arrive: "hurt(scholars, 90%) >= 2 and arrived(saucers)"`, `at: {from:, each: yes}`, `minefields: [{around:}]`, `waves:` with `times: 2`, `secured`, `jump_only`, `timer` |
| `survey_flight` | stops a survey ship and takes its charts | `yields:`, `inspect: {disabled: yes}` |
| `runaway` | sees a stolen shuttle to its jump point while tugs try to drag it back to a frigate | `goal: {take: passenger, to:, destroy_when:}`, `change:`, `passenger: {known:, stopped:}` |
| `regents_message` | stops a messenger without destroying it, then holds close to take the message off | `yields:`, `inspect: {disabled: yes}`, `inherit:` |
| `battle_of_gateway` | defends a station that cannot be saved, sees its shuttles away, and destroys the ring that burns it (app 0.22.161) | [`superweapon:`, `holds_out:`](#superweapons-and-lost-causes), `part_of:`, `falls:`, `friendly:`, `debrief_if:`, `each:`, no `win:` |
| `the_summit` | defends a station with six shuttles moored at it (`at: {docked: …}`), sees them off after five minutes, and has neutral visitors who turn on a player who shoots at them (`turns`, `player_damage`) (app 0.22.172) |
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
| `missions.m.cutscene.win: no cutscene 'x' (cutscenes/<id>.yaml)` | `cutscene` names a file that does not exist (app 0.22.173). |
| `cutscene.after: a cutscene plays before, or after win, lose, draw, retreat or killed` | A key that is neither `before` nor a result. |
| `missions.x: roles.y.class: needed (a class id or a list)` | A role without `class`. |
| `orders[0]: do: 'x' is not an order` | A misspelled order ([Orders](#orders-and-paths)). |
| `orders[0]: do: attack needs of: (a role)` | An order about somebody, without saying who. |
| `orders[1]: needs when:, as every line but the first` | A later line without a condition. |
| `roles.y.orders: and goal: together` | Old and new keys on one role; write the goal as a line. |
| `MISSION ERROR: roles.y: dock: the rules do not say how z flies this` | No `orders:` table entry for that class: add one, or give the line a `behaviour:`. |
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
