# Mission editor

!!! warning "Status: ME1 and ME2 built (see [the mission editor](../../modding/mission-editor.md)), ME3 to ME7 designed only; first decisions made by the user on 2026-12-28"
    Written on 2026-12-28 for app 0.22.129. The *Mods* and *Packs* pages it starts from **are**
    built ([Packs](../../modding/packs.md#the-mods-and-packs-pages)). The screens below are mock-ups,
    except the first two; names and figures in them are examples. Decisions and
    open questions: [section 12](#12-decisions-and-questions). The same as a [PDF](mission-editor.pdf).

## 1. In short

A modder makes and changes missions **inside the game**: on a map seen from above, from the
side and in depth, with pages for the groups of ships, their orders, waves, triggers, goals and rewards,
and for how the campaign offers the mission.

- **It writes the mission format the game already has.** A mission made by hand opens in the
  editor, and a mission made in the editor can be changed by hand.
- **Nothing the engine can do is left out.** Every key of the mission format has its page. The
  program that writes the tables in this document stops if one has none.
- **Eleven additions to the engine** are needed for what the format cannot say today: variables,
  triggers started by events, lists of orders, items that change hands, and a mission that brings
  its own place in the campaign ([section 9](#9-what-the-engine-needs-first)).
- **It lives in the game, not in a program of its own.** This changes decision D5 of the
  [Mod Designer](designer.md) for missions.

## 2. Getting there

*Options* has three buttons at its foot: **Back**, **Mods** and **Packs**.

![The options page with the three buttons](mission-editor/01-options.png)

*Mods* switches mods on and off and makes new ones; *Packs* does the same for campaigns. Both kinds
name a base campaign, and *Take from base* copies missions, rules or art from it, to override or
extend.

![The Mods page as built](mission-editor/02-mods.png)

With the editor, that page gets a button **Edit**. It opens the mod's own pages, first of all its
missions. A mission of the base can be opened too. Saving puts the changed mission into the mod and
leaves the base alone. If the pack extends another one, the missions of all its parents are listed.

![The missions of a mod](mission-editor/03-missions.png)

| Button | Does |
|---|---|
| **Open** | Edits the mission. One of the base is copied into the mod at the first save, under the same id: it then **replaces** the original. |
| **New from this one** | A copy with a new id, **beside** the original. |
| **New, empty** | The player's start, one jump point and an order; everything else is up to you. |
| **Test flight** | Flies it at once, and comes back here. |

## 3. The map

![The map page: three views, tools at the left, the picked group at the right](mission-editor/04-map.png)

The left view looks **down** on the battle: left and right, ahead and back. The right view looks
**from the side**: ahead and back, up and down. Both show the same things and the same selection,
and dragging in either moves the group. **V** changes between
all three views, the two flat ones at full height, and one alone.

The third view shows the battle **in depth**, with the game's own models. It can be turned, panned
and zoomed freely.

![The view in depth alone](mission-editor/04b-depth.png)

| In the view in depth | Mouse | Trackpad | Keys |
|---|---|---|---|
| **Turn** round the middle of the view | drag empty space | drag empty space | arrows |
| **Pan** | drag with the right button | two fingers | Shift + arrows |
| **Zoom** | wheel | pinch | + and - |
| **Go to the picked group** | double click on it | double click on it | F |
| **Move the picked group** | drag it: level; with Alt: up and down | the same | |

- A thin line drops from everything to the level of the player's start, so that height can be read.
- *Above*, *Side* and *All* turn the camera to a fixed view, or fit everything into the window.
- Things keep a smallest size on the screen, so a fighter is still seen from 10 km. Close to, they
  have their true size.
- What is picked in one view is picked in all three.

| Tool | Puts down |
|---|---|
| **Pick** | Selects, moves and turns. The handle on the ring sets the heading. |
| **Start** | The player's start. The wingmen's group is placed the same way. |
| **Group** | A group of ships, a station or a facility: any class of the pack, for any faction of the pack. |
| **Jump** | A jump point. |
| **Rock**, **Mine**, **Hole**, **Storm** | An asteroid field or one asteroid; a minefield or one mine; a black hole; an ion storm. |
| **Box** | Any other object of the pack: cargo pod, colony hub, wreck, probe, buoy. |
| **Path** | Points a group flies through ([addition 8](#9-what-the-engine-needs-first)). |

A group that arrives later is drawn hollow where it will appear. One that comes out of a hangar or a
jump point is drawn there, with a line to its parent. A place drawn by lot (`bearing: random`) shows
as a ring.

![Placing objects and choosing the surroundings](mission-editor/05-place.png)

**What is saved** are the format's own places: a distance and a bearing from the player's start, or
from another group. The editor works them out from the map. If a place is given from another group, it
moves with that group.

## 4. Groups

A *group* is what the format calls a role: one or more craft or stations with the same task. This page
has everything about it that is not on the map.

![A group's settings](mission-editor/06-groups.png)

- **Faction, class, number.** The lists hold what the pack and its parents define. A list of
  classes draws one for every ship. The number may be a range, and may differ by difficulty level.
- **How it comes in.** At the start or when something happens, at once or after a delay. It comes
  out of a ship's or a station's **hangar**, through a **jump point**, or is simply there.
- **Can be scanned.** How near, how long, whether only when disabled, and the message. *Item
  aboard* names what a scan finds ([section 8](#8-story-and-special-things)).
- **Modules.** Each attachment point of a station or capital ship, with what is mounted there.

## 5. Orders and waves

![Orders of a group](mission-editor/07-orders.png)

Each group has an order at first, and changes that follow when something happens. The last line whose
condition has come true counts.

| Order | What it does | In the engine today |
|---|---|---|
| **Attack** | Fights the target; turns on defenders only near it | `goal: {attack: …}` |
| **Destroy** | The same, with a number of ships that always stay on it | `goal: {attack, at_least}` |
| **Disable** | Shoots until the target is adrift, then leaves it | `goal: {take: …}` |
| **Defend** | Stays with the charge and meets what comes near | `goal: {guard: …}` |
| **Follow**, **Escort** | Flies in formation on a ship; an escort also fights | `escort:`, manoeuvre `escort` |
| **Dock** | Goes alongside and stays for a time, fixed or drawn by lot | manoeuvre `dock` |
| **Steal cargo** | Tugs seize pods or modules and fly off with them | manoeuvre `tow`, `cargo:` |
| **Capture** | A tug seizes a disabled craft and brings it to a ship or a jump point | `goal: {take, to}`, `tow` |
| **Board** | Docks with a ship and takes it over | `boarding:` |
| **Scan** | Holds near each target for a time and tells its side what it finds | only for the passenger (`seekers:`) |
| **Travel** | Flies to a place, a ship or a jump point | manoeuvre `travel` |
| **Patrol**, **Circle** | Goes round an area or an object | manoeuvres `patrol`, `circle` |
| **Escape** | Makes for a jump point and leaves | manoeuvres `retreat`, `travel` |
| **Return to mothership** | Goes back into a hangar | manoeuvre `hangar`, `home:` |
| **Stand off** | Keeps its distance and shoots | manoeuvre `stand_off` |
| **Lay mines** | Lays mines on its way | manoeuvre `mine` |
| **Hold** | Stays where it is | manoeuvre `idle` |
| **Behaviour** | Any behaviour of the pack, by name | `behaviour:` |

Today a group can change its order **once**, and an order that needs a special behaviour needs it
named. Additions 3 and 4 make these a list and a choice.

**Player's wingmen** take orders from the player. The order given here is what they do until then.

![Waves, with a trial run above them](mission-editor/08-waves.png)

A **wave** sends more ships of a group: how many, when, after which delay, how many times and out of
what. *The wave before is beaten* counts ships that are destroyed, disabled, broken down, have given
up or have left. The chart comes from a battle flown by the computer, so that gaps and crowds can be
seen before anybody flies it.

## 6. Triggers

![The state of the mission, and its triggers](mission-editor/09-triggers.png)

- A **variable** belongs to the mission. It is a number with a value at the start; *yes* and *no* are
  1 and 0.
- A **trigger** says: when *this* happens, and only if *that* holds, do *these things*. It belongs to
  the mission or to one group, which only decides where it is listed and what *it* means.
- Whatever has a condition (a wave, an order, a radio line, an objective, an arrival) can use a
  variable, so one trigger can move several things.

![Choosing an event](mission-editor/10-event.png)

### Events

| Event | Happens when | Today |
|---|---|---|
| `arrived` | the group has entered the battle, or has reached a place | the first: `arrived(group)`; the second with `distance` |
| `departed`, `jumped`, `returned` | it has left: anyhow, by a jump, into its hangar | `retreated_all`, `escaped`, `delivered`, `returned` |
| `wave_beaten` | all ships of its latest wave are out of the fight | written out with `count` and `active` |
| `attacked` | somebody hits it, or its shield | **new** |
| `damaged` | its hull falls below a share | `hull(group) < 50%` |
| `component_destroyed` | a part or a module is shot away: any, or a named one | modules counted: `modules_lost`; parts: **new** |
| `disabled`, `recovered` | it is adrift; it is under way again | `disabled(group)`; the second is **new** |
| `destroyed` | one of it, or all of it, is destroyed | `destroyed_any`, `destroyed_all` |
| `docked` | it has come alongside | `docking(group)` |
| `docking_complete` | it has stayed its full time | `docked(group)` |
| `docking_failed` | it can no longer dock: its last wave is beaten or its target is gone | `docking_failed(group)` |
| `cargo_seized`, `cargo_delivered` | a tug has a pod; the pod has reached the ship or the jump point | the share left aboard: `cargo(group)`; the events are **new** |
| `boarded` | it has been taken over; it has been won back | `stolen`, `retaken` |
| `target_destroyed`, `target_disabled`, `target_seized` | what it was ordered to go for is destroyed, adrift or taken | the same questions asked about the target; as events of the attacker **new** |
| `target_distance` | the distance to a group is less than, at most, equal to, at least or more than a value, or inside or outside a range | `distance(a, b)` with `<`, `<=`, `>=`, `>`, `and`, `or` |
| `scanned` | the player has scanned it | `inspected(group)` |
| `target_scanned` | the group has scanned its target | `passenger_spotted`, for the passenger only |
| `item_found`, `item_moved` | somebody knows where an item is; it has changed hands | `passenger_found`, `passenger_aboard` |
| `started`, `timer` | the battle begins; a time has passed | `time > 70s` |
| `variable_changed` | a variable has a new value | **new** |
| *a condition holds* | any condition comes true | every `when:` |

Two notes. *Equal* is measured with a margin, 5 % unless set: two ships are never exactly 2,000 m
apart. And an event is seen in the tick in which it happens, so a trigger cannot miss one.

### What a trigger can do

| Action | Example | Today |
|---|---|---|
| Set, or add to, a variable | `set_var(lamp_lit, 1)` | **new** in missions |
| Give a group an order | `order(raiders, destroy, lamplighter)` | **new**; one `change:` |
| Send a group or a wave | `send(raiders)` | `arrive:` and `waves:` with a condition |
| Move an item, change what a scan finds | `move_item(lamp, boat, station)` | **new** |
| Change a group's side | `side(station, guard)` | `turns:`, once |
| Radio line, message | `say(lamp_lit)`, `message(…)` | `chatter:`, `message` |
| Mark as target of the mission | `priority(grapplers, yes)` | `priority:`, fixed |
| Open or close a jump point | `jump_point(2, open)` | **new** |
| Lead the squadron to the second place | `jump_ready` | `jump: {when: …}` |
| Win, lose, draw, or meet an objective | `win`, `lose`, `met(no_pod_lost)` | conditions of `objectives:` |
| Run a script | `script(scripts/lamp.ois:lit)` | at the end of a battle only |

Winning and losing can thus be set either way: by a condition on the *Goals* page or by a trigger.
Both are the same to the engine.

### An example

```yaml
missions:
  lamplighter:
    variables: {lamp_lit: 0, pods_lost: 0}
    triggers:
      - on: docking_complete(boat, station)
        do: ["set_var(lamp_lit, 1)", "move_item(lamp, boat, station)", "say(lamp_lit)"]
      - {of: lamplighter, on: cargo_seized, do: "add_var(pods_lost, 1)"}
      - {on: component_destroyed(carrier, hangar), if: var(lamp_lit) == 0, do: "order(raiders, destroy, lamplighter)"}
    roles:
      grapplers:
        class: grappler
        at: {hangar: carrier}
        orders:
          - {do: steal_cargo, of: lamplighter, to: carrier}
          - {when: destroyed(carrier), do: escape}
    objectives:
      win: var(lamp_lit) == 1 and gone(lamplighter) and not destroyed(lamplighter)
      lose: destroyed(lamplighter) or destroyed(station)
```

## 7. Goals, rewards and the campaign

### Goals and rewards

![How the mission ends, side objectives, and what each result brings](mission-editor/11-goals.png)

A mission needs a way to be won or lost, or a time limit. *Secured* means won while the battle goes
on until the player leaves. Side objectives are **secondary** (a bonus) or **tertiary** (for the
intelligence service), may be hidden, and are met either once they have held or if they hold at the end.

Every **result** (won, lost, draw, left early, shot down) and every **side objective** has its own
rewards. None is needed: what is shot down or taken whole yields salvage anyway, if the result has
`salvage` and `capture`.

| Reward | Today |
|---|---|
| Money, score, standing with a faction | `money`, `score`, `relation` |
| Salvage of wrecks, captured craft, prisoners | `salvage`, `capture`, `prisoners:` |
| Finish the research under way; intelligence | `finish_research`, `intel`, `advance` |
| Reveal or track an enemy flight | `reveal`, `track` |
| A flag that later missions and events ask about | `set_flag` |
| Goods or a craft; a research topic; a page of the archive | **new** as mission rewards (events can: a topic with `research`, a capital ship with `deliver`) |
| One of several, drawn by lot, with weights | **new** (only the science stations' rewards have it) |

### How the campaign offers it

![Availability, frequency and what the player must have](mission-editor/12-campaign.png)

Today a mission says nothing about when it is flown. Seven other places in the campaign's rules name
it, and a mod must change those files:

| Way | Rules | Seen on the map | Chance and conditions |
|---|---|---|---|
| Launcher, simulator | none | no | always there |
| Craft on the map | `raids:` `mission`, `en_route`, `siege`, `ambush` | **yes**, crossing the map | `every`, `chance`, `requires`; how many a month: `tempo` |
| Place to go to | `raids:` with `stays`, `at`, `known` | yes, at its star | as above, or started by an event |
| Message, side mission | `events:` with `mission(…)` or `assignment(…)`; `side_missions:` | no | `check_every`; `months` and `chance` of each; `when` |
| Chapter | `arcs:` with `events:` | only if a raid brings it (`fires`) | in order, `gap`, `retry`, `replayable`, `latest` |
| Attack on something of the player's or a company's | `logistics:`, `colony_ships:`, `base_types:`, `trade:`, `science:` | yes | by each rule's own chance |
| Found by intelligence | `intelligence:` with `track(…)` | from then on | by the progress of the agents |

The editor puts all this on one page and saves it **in the mission** (addition 9), so that a mod with one
mission is one file:

```yaml
    offer:
      by: contact                # contact, place, message, chapter, attack, intelligence
      every: 9d
      chance: 35%
      months: [2, 99]
      requires: fired(ch01) >= 1 and relation(consortium) > -10
      ready: {research: [heat_ray, deflector_screen], craft: 2, pilots: 2}
      after: {lost: again, won: again, rest: 3d}
      approach: {jumps: 3, from: dominion, to: science_station, speed: 180, known: no, en_route: intercept_raiders}
```

When the pack is loaded, `offer:` becomes the raid, event or chapter it describes. The campaign itself
works as before.

**Is the player ready?** `ready:` names the least the player must have: finished research, craft,
pilots, an item in store or fitted, or the enemy's level of technology. Until then the mission is not
drawn. *Suggest* fills it in from the mission:

1. what `needs:` asks for, such as the Nova Bomb;
2. a weapon that disables, if a goal asks for something to be disabled, scanned adrift or captured;
3. the weakest gun with which the toughest enemy **that must be beaten** falls in a fair number of
   hits, from its shields, armour and hull;
4. for each of these, the research that opens it, with the earliest day it can be finished.

The *Check* page warns when a chapter could come up before its needs can be met, because a chapter
that waits holds up the story.

### Seen coming

![The enemy's way across the map](mission-editor/13-approach.png)

*The enemy crosses the map* decides whether there is anything to see before the battle. If it is on:

- **Sets out from** a number of jumps away from the place of the mission, or from a star of a
  faction. The start is drawn from the stars that fit; if none is that far off, the farthest is taken.
- The page shows how long the journey takes, and how long rockets from the first base need. That is
  the player's warning.
- The enemy may be met on its way, in a battle of its own, or pass unhindered (as in chapter 2).
- **If nobody comes** it does what it came for, stays for a time or leaves.

If it is off, the mission comes as a message, or its place simply appears.

## 8. Story and special things

![Briefing, debriefing and radio](mission-editor/14-story.png)

Texts are saved under a key in `text/<language>/`, so a mission can be translated. Names in braces are
filled in for each battle, so a text can name the system, the enemy or the corporation.

![Items, boarding, a second place, and choices drawn by lot](mission-editor/15-special.png)

- **Items.** Something or somebody aboard one ship: a defector, a message, a lamp. A scan finds it. A
  docking, a tug or a trigger moves it to another ship or station, and the scan then finds it there.
  Today there is one per mission, the *passenger*, with rules of its own; addition 7 makes it general.
- **Boarding**, **a second place** (the battle goes on after a jump) and the rest are what the engine
  has today.
- **Drawn anew.** Groups of choices, one of each drawn for every battle: another place, enemy, host or
  station. *Edit as map* shows the mission with one choice, and what is changed then belongs to that
  choice alone. The diplomatic envoys are 32 forms of one mission in this way.

### Checking and flying it

![Faults, trial runs and the test flight](mission-editor/16-check.png)

- **What does not fit**: unknown names, a group that can never arrive, a mission that cannot end,
  ships placed inside each other, a trigger nobody can start, a chapter that can block the story.
  *Go there* opens the page and field.
- **Trial runs** by the computer's pilot, as `--soak` does today. They find missions that hang and
  waves that never come. They are a poor guide to how hard a mission feels.
- **Test flight** starts now, or at a trigger. Variables, events and orders can be shown while flying.
- **Show YAML** shows what will be saved, next to what was there.

A hand-written part that the pages cannot show, such as a long condition or a script, stays as it is
and is shown as text.

## 9. What the engine needs first

| # | Addition | Why | Size |
|---|---|---|---|
| 1 | `variables:`, `var(x)`, `set_var`, `add_var` in missions | the global triggers asked for | small: scripts have variables already |
| 2 | `triggers:` with events | what happens *once* cannot be asked today, only what *is* | medium: the battle reports hits, destruction and collisions already, the others are added |
| 3 | `orders:`, a list for each group and wave | today one `change:` | medium |
| 4 | An `orders:` table in the rules: which behaviour flies *dock*, *escape* … for a class | so that an order can be chosen without knowing behaviours | small |
| 5 | The order *Scan* for any group; *target* events | seekers exist for the passenger only | small |
| 6 | Single objects by position; several fields of rocks or mines | today one field of each kind, and one-off objects only as groups | small |
| 7 | `items:` that change hands | the passenger, made general; `passenger:` goes on working | medium |
| 8 | Paths: points a group flies through | *Travel* knows one goal | small |
| 9 | `offer:` in the mission, with `ready:` and `approach: {jumps}` | today spread over the campaign's files; a number of jumps cannot be given | large |
| 10 | Rewards: goods, craft, topics, pages, one of several by lot | today only events and science stations have them | small |
| 11 | Writing YAML | the game reads it but cannot write it. Comments at the head of a mission are kept, those inside it only where its part was not changed | medium |

Every addition is a new key. Missions written before go on working, and X-COM uses none of them.
Events must not depend on frame rate or drawing: they are collected in the simulation's fixed ticks, so
that a battle with the same seed runs the same way.

## 10. How it is built

- `content/mission_edit.rs`: a mission as an editable tree, with undo; it reads and writes YAML. No
  drawing, so it can be tested: every mission of both campaigns is read, written, read again and compared.
- `app/editor/`: one file for each page, drawn with the skin of the campaign like the *Mods* page.
- Fields are made from the **schema**, the same that checks the files: a key added to the engine
  appears in the editor with its help text, and lists offer the names the pack knows.
- The flat views draw the models' outlines from above and from the side, at their true size when near.
- The view in depth uses the renderer of the battle and the camera of the model viewer: one more
  view of the same scene, not a second renderer. All views share one list of what stands where.
- Mouse and keyboard; the gamepad can move about and fly the test, not edit.
- No new dependency.

## 11. Order of work

| Step | Brings | Usable for |
|---|---|---|
| ME1 | Writing YAML; list of missions; copy, new, remove; briefing, texts and simple fields | changing numbers and words of missions |
| ME2 | The map: the two flat views and the view in depth, placing, hazards, surroundings (addition 6) | new battles from existing parts |
| ME3 | Groups, orders and waves (3, 4, 8) | whole missions without writing |
| ME4 | Goals, rewards, check, test flight (10) | finished missions on the Launcher |
| ME5 | The campaign page and the approach (9) | missions that come up in a campaign |
| ME6 | Variables, triggers, events (1, 2, 5) | missions with turns |
| ME7 | Items, boarding, second place, drawn choices (7) | everything the default campaign does |

Each step is playable and leaves the format valid. ME5 comes before ME6 because conditions already do
much of what triggers will do, while a mission that never comes up in a campaign is of little use.

## 12. Decisions and questions

All but Q3 were decided by the user on 2026-12-28. For Q3 the proposal stands until it is changed.

| # | Question | Decision or proposal |
|---|---|---|
| Q1 | In the game, or in a program of its own as decided in D5? | **Decided: in the game.** *Mods* and *Packs* are there already, and a test flight is one click away. The cutscene and cockpit tools can follow later. |
| Q2 | The two views: from above and from the side? | **Decided: both, and a third view in depth** that can be panned, zoomed and turned. |
| Q3 | Shall the default campaign's missions move to `offer:`, `orders:` and `triggers:`? | Proposal: **not at once.** Both ways work; move one when it is changed anyway. |
| Q4 | May a mod change how many attacks a month there are? | **Decided: no.** Missions of mods share the campaign's `tempo`; otherwise five mods bring five times the attacks. |
| Q5 | What if a mission's needs can never be met, because a mod took the topic away? | **Decided: say so** on the *Check* page and at loading, and leave the mission out. |
| Q6 | Sharing mods: a file to send? | **Decided: later.** *Show folder* is enough for now. |

## 13. All options

The tables are made from the engine's own definitions (app 0.22.129).

### Mission

Under `missions.<id>`:

<!-- table: mission -->

**On the page Map**

| Key | Value | What it does |
|---|---|---|
| `environment` | text | the battle environment (environments.&lt;id>; default open space) |
| `hazards` | group | asteroids, a minefield, a black hole, an ion storm |
| `hazards.asteroids` | group | an asteroid field |
| `hazards.asteroids.class` | text | the asteroid object class |
| `hazards.asteroids.count` | number | how many |
| `hazards.asteroids.radius` | number or distance | the sphere they are scattered in |
| `hazards.asteroids.center` | 3 numbers | the sphere's centre [x, y, z], metres |
| `hazards.asteroids.spin` | number | largest turn rate, degrees per second |
| `hazards.asteroids.faction` | text | their faction (default: the class's own) |
| `hazards.minefield` | group | a minefield |
| `hazards.black_hole` | group | a black hole |
| `hazards.black_hole.position` | 3 numbers | where it is [x, y, z], metres |
| `hazards.black_hole.pull` | number | acceleration towards it at 1 km, m/s² (grows with 1/d²) |
| `hazards.black_hole.radius` | number or distance | craft closer than this are destroyed |
| `hazards.ion_storm` | group | an ion storm |
| `hazards.ion_storm.sensors` | number or fraction | radar range factor, e.g. 40% |
| `sun` | 3 numbers | direction of the sun |
| `starfield_seed` | number | the star field |
| `player` | group | the player's craft |
| `player.class` | text | the player's ship class, or choose |
| `player.position` | 3 numbers | the player's start |
| `player.ambushed` | yes or no | it starts deep in the battle, not coming out of a jump point (no) |
| `jump_points` | list of group | further ways out (flight.jump_points), besides the one the player comes by and those its travellers make for |
| `jump_points.distance` | number or distance | from the reference point |
| `jump_points.bearing` | [number, number] or random | [yaw, pitch] in degrees from straight ahead, or random |
| `jump_points.from` | text | a role to place it relative to (default: the player's start) |
| `jump_points.spread` | number or distance | how far apart the members are (default 120m) |
| `jump_points.hangar` | text | it comes out of the hangar of this role's ship, instead of the rest |
| `jump_points.jump_point` | random, nearest | it comes by one of the battle's jump points, instead of the rest: any, or the one nearest to from: |
| `jump_points.clear` | number or distance | free space kept to every craft already there, hull to hull (default the bigger hull's radius, at least 25m) |

**On the page Waves**

| Key | Value | What it does |
|---|---|---|
| `waves` | list of group | reinforcements |
| `waves.role` | text | the role that gets more craft |
| `waves.when` | text | when (once, unless every:) |
| `waves.count` | number or [number, number] | how many (default: the role's count) |
| `waves.at` | group | where (default: the role's arrival) |
| `waves.every` | number or time | comes again this long after it last came, while when holds |
| `waves.after` | number or time or list of number or time | how long after when: held it comes (0): 45s, or [60s, 90s] for any time between |
| `waves.times` | number | it comes this many times at most, whenever when: holds (1; with every: no limit) |

**On the page Goals**

| Key | Value | What it does |
|---|---|---|
| `objectives` | group | how the battle ends |
| `objectives.win` | text | the player wins when this holds |
| `objectives.lose` | text | the player loses when this holds (checked first) |
| `objectives.draw` | text | a draw |
| `objectives.secured` | text | once this holds the battle is won, but it goes on until the player leaves or is lost |
| `objectives.over` | text | with secured: the battle ends when this holds, and no sooner by itself |
| `optional` | group | optional objectives, reported on the debrief |
| `orders` | text | the primary objective in a few words, for the briefing (a @key) |
| `secondary` | group | objectives that are not needed to win, with a reward |
| `secondary.when` | text | met once this has held |
| `secondary.keep` | text | met if this holds when the battle has been won |
| `secondary.text` | text | what the briefing calls it (a @key) |
| `secondary.hidden` | yes or no | not told in the briefing (no) |
| `secondary.about` | text | the role it is about; dropped when a campaign sends none of that role |
| `secondary.reward` | list of text | actions, as in outcomes: (money(50000), score(x), intel(y) …) |
| `tertiary` | group | what the intelligence service would like, with a reward |
| `tertiary.when` | text | met once this has held |
| `tertiary.keep` | text | met if this holds when the battle has been won |
| `tertiary.text` | text | what the briefing calls it (a @key) |
| `tertiary.hidden` | yes or no | not told in the briefing (no) |
| `tertiary.about` | text | the role it is about; dropped when a campaign sends none of that role |
| `tertiary.reward` | list of text | actions, as in outcomes: (money(50000), score(x), intel(y) …) |
| `timer` | group | a time limit |
| `timer.after` | number or time | battle time |
| `timer.then` | win, lose, draw, retreat | the result when it runs out |
| `outcomes` | group | result: actions (score(x), salvage, relation(f, +n) …) |

**On the page Story**

| Key | Value | What it does |
|---|---|---|
| `name` | text | shown in the launcher (a @key) |
| `briefing` | text | the briefing text (a @key); &#123;system}, &#123;base}, &#123;enemy} and &#123;raid} are filled in |
| `briefing_names` | list of text | what the %s of an original briefing text name, in order |
| `order` | number | sort key in the launcher |
| `chatter` | list of group | radio lines |
| `chatter.when` | text | said once when this first holds |
| `chatter.line` | text | the line (a @key) |
| `chatter.voice` | text | a radio clip spoken with the line |
| `chatter.speaker` | text | who says it (voices.&lt;id>): its name and face on the comms panel |
| `debrief` | group | result: debrief text (a @key); &#123;system}, &#123;base}, &#123;corporation} … are filled in |
| `debrief_names` | group | result: what the %s of an original debrief text name, in order |

**On the page Special**

| Key | Value | What it does |
|---|---|---|
| `passenger` | group | somebody aboard one craft of a role, whom shuttles of both sides come to fetch |
| `passenger.aboard` | text | the role: they are on one of its craft, drawn by lot, which inspect: tells |
| `passenger.seekers` | group | how the enemy finds them |
| `passenger.seekers.role` | text | the enemy craft that look for them |
| `passenger.seekers.range` | number or distance | how near a craft they must be (400 m) |
| `passenger.seekers.time` | number or time | for how long, all in all (8 s) |
| `passenger.seekers.line` | text | the message when they have found them; &#123;name}: the craft |
| `passenger.known` | yes or no | both sides know from the start which craft it is (no) |
| `passenger.stopped` | yes or no | they can be taken off a craft only once it is disabled, also the first one (no) |
| `passenger.shuttles` | list of text | the roles of either side that dock and take them away |
| `passenger.found` | text | the message when the player has found them; &#123;name}: the craft |
| `passenger.taken` | text | the message when a shuttle has them aboard; &#123;name}: the shuttle |
| `boarding` | group | ships that enemy craft take over by docking with them, and how they are won back |
| `boarding.ships` | list of text | the roles whose ships can be taken over, the most wanted first |
| `boarding.boarders` | list of text | the enemy roles that dock with them; each goes for a ship of its own if it can |
| `boarding.rescue` | text | the role of the player's side that docks with a stopped one and wins it back |
| `boarding.avengers` | list of text | enemy roles that shoot at what has been won back |
| `boarding.destroy` | group | ships the avengers shoot at although nobody could take them |
| `boarding.destroy.ships` | list of text | the roles |
| `boarding.destroy.when` | text | from when on: docking_failed(shuttles) |
| `boarding.runs` | text | the behaviour (behaviours.&lt;id>) that flies a stolen ship away |
| `boarding.runs_at_least` | number or distance | it makes for the nearest jump point that is at least this far off, or for the farthest (0) |
| `boarding.stops_after` | number | damage to armour and hull after which a stolen ship gives up (never) |
| `boarding.taken` | text | the message when a ship is taken over; &#123;name}: the ship |
| `boarding.stopped` | text | the message when a stolen one gives up; &#123;name}: the ship |
| `boarding.retaken` | text | the message when it is won back; &#123;name}: the ship |
| `jump` | group | a second part of the battle, in another place |
| `jump.when` | text | when the player's hyperdrive leads there instead of home; it stays so |
| `jump.ready` | text | the line that says so (a @key) |
| `jump.environment` | text | the second part's environment (environments.&lt;id>; default open space) |
| `jump.at` | 3 numbers | where the player comes out, facing -Z; bearings count from here afterwards |
| `jump.spacing` | number or distance | how far apart the player's side stands (125m) |
| `jump.repair` | yes or no | the player's side is whole again (no) |
| `jump.rearm` | yes or no or text | the player's side's missile racks are full again: yes, or a condition (no) |
| `jump.rearm_except` | list of text | missiles that are not replaced |
| `jump.home` | group | the way home from the second part (default: from anywhere) |
| `jump.home.role` | text | the role whose ship takes the player home |
| `jump.home.within` | number or distance | how near to it the player must be to jump (1km) |
| `jump.home.line` | text | said when the player is farther away (a @key) |
| `hostile` | list of list of text | pairs of factions that are enemies in this battle, whatever they are elsewhere: [[dominion, raiders]] |
| `needs` | group | in a campaign, what one of the craft sent must carry |
| `needs.missile` | text | a missile (missiles.&lt;id>) |
| `needs.text` | text | said when nobody carries it (a @key) |
| `flagship` | text | in a campaign, the capital ship (base_types.&lt;id>) that takes the first protected role |
| `random` | group | groups of choices, one of each drawn for every battle and merged over the mission: &#123;place: [&#123;…}, &#123;…}], enemy: [&#123;…}, &#123;…}]} |
| `cargo` | text | the role whose cargo containers count: the debrief reports the share still aboard |
| `guards` | text | the role that is the attacked ship's own fighters: the campaign says how many it has |
| `prisoners` | yes or no | containers of the cargo role the enemy tows away hold people: the campaign can rescue them (no) |

**On the page Campaign** (app 0.22.148)

| Key | Value | What it does |
|---|---|---|
| `offer` | group | how the campaign offers it, without a raid or an event of its own |
| `offer.by` | contact, place, message, chapter | how the player comes to it: contact (an enemy flight on the map), place (it lies at a star for a while), message (an offer on the screen), chapter (a step of a story) |
| `offer.every` | number or time | contact, place, message: time between rolls (9d); not used by contact and place where the campaign has a tempo: |
| `offer.chance` | number or fraction | contact, place, message: the chance of each roll (35%); where the campaign has a tempo: the weight beside its other raids |
| `offer.months` | 2 numbers | [first, last]: whole 30-day months since the campaign began in which it may come (always) |
| `offer.requires` | text | any campaign condition that must hold as well |
| `offer.ready` | group | the least the player must have; until then it is not offered |
| `offer.ready.research` | list of text | topics that must be finished |
| `offer.ready.craft` | number | fighters the player must own; transports do not count |
| `offer.ready.pilots` | number | pilots the player must have |
| `offer.ready.items` | list of text | items the player must have, in a store or fitted |
| `offer.ready.tech` | number | the enemy's level of technology, 1 to 3, where the campaign has one |
| `offer.after` | group | what becomes of it once it was offered |
| `offer.after.lost` | again, never | once lost, declined or missed: does it come again? (again) |
| `offer.after.won` | again, never | once won: does it come again? (never) |
| `offer.after.rest` | number or time | at least this long before it comes again (3d) |
| `offer.card` | text | chapter, message: "Title \| text", the card shown with it; without a \|, a message (chapter: the mission's name) |
| `offer.arc` | text | chapter: the arc it joins (the campaign's only one) |
| `offer.behind` | text | chapter: the step it follows, an event or another mission with an offer (the last) |
| `offer.waits` | yes or no | message: it waits at the base until it is flown, instead of now or not at all (no) |
| `offer.approach` | group | contact, place: where it comes from and goes to |
| `offer.approach.faction` | text | who flies it or lies there (the first group that is the player's enemy) |
| `offer.approach.name` | text | what the map calls it (the mission's name) |
| `offer.approach.sighted` | text | what the alert says when it is found (words.alert_text) |
| `offer.approach.from` | text | contact: a star, or a faction or company for one of its places (from far away) |
| `offer.approach.jumps` | number | contact: it sets out this many lanes from its target, or from the farthest star there is; not with from |
| `offer.approach.to` | text | base (contact), system, a star's id, or a kind of place such as a facility type (contact: base, place: system) |
| `offer.approach.speed` | number | contact: map units an hour (600) |
| `offer.approach.known` | yes or no | the player knows of it from the start (no) |
| `offer.approach.en_route` | text | contact: the mission flown when it is met on its way (this one) |
| `offer.approach.strikes` | yes or no | contact: it attacks what it reaches unopposed (yes) |
| `offer.approach.stays` | number or time | place: how long it is there |

<!-- end -->

### Group

Under `roles.<name>`:

<!-- table: roles -->

**On the page Map**

| Key | Value | What it does |
|---|---|---|
| `roles.*.class` | text or list of text | a class id, or a list: each member picks one at random |
| `roles.*.faction` | text | faction id (default: the class's) |
| `roles.*.count` | number or [number, number] | how many: 3, or [min, max] |
| `roles.*.at` | group | where it enters |
| `roles.*.at.distance` | number or distance | from the reference point |
| `roles.*.at.bearing` | [number, number] or random | [yaw, pitch] in degrees from straight ahead, or random |
| `roles.*.at.from` | text | a role to place it relative to (default: the player's start) |
| `roles.*.at.spread` | number or distance | how far apart the members are (default 120m) |
| `roles.*.at.hangar` | text | it comes out of the hangar of this role's ship, instead of the rest |
| `roles.*.at.jump_point` | random, nearest | it comes by one of the battle's jump points, instead of the rest: any, or the one nearest to from: |
| `roles.*.at.clear` | number or distance | free space kept to every craft already there, hull to hull (default the bigger hull's radius, at least 25m) |
| `roles.*.heading` | [number, number] | which way they face, [yaw, pitch] in degrees as in bearing (default: towards the player's start) |
| `roles.*.speed` | number | starting speed, m/s |

**On the page Orders**

| Key | Value | What it does |
|---|---|---|
| `roles.*.goal` | group | whom the group attacks or guards (roles) |
| `roles.*.goal.attack` | text or list of text | destroy these; turn on a defender only near them |
| `roles.*.goal.guard` | text or list of text | stay with these and meet what comes near them |
| `roles.*.goal.take` | text or list of text | disable these and leave them to the tugs; tugs fetch them (passenger: whoever has the passenger aboard) |
| `roles.*.goal.to` | text | with take, tugs: the role they bring them to, instead of jumping out with them |
| `roles.*.goal.destroy_when` | text | with take: once this holds they are to be destroyed after all |
| `roles.*.goal.leash` | number or distance | how far from them a fight may drift (default: the behaviour's tactics.leash) |
| `roles.*.goal.respond` | number or distance | enemies nearer than this are met (default: tactics.respond) |
| `roles.*.goal.chance` | number or fraction | with attack: the chance that a pilot choosing a target takes the goal |
| `roles.*.goal.attackers` | number | with attack: no more than this many go for it at a time (0 = none) |
| `roles.*.goal.at_least` | number | with attack: this many stay on it whoever else comes (with chance: the next pilot goes without a roll) |
| `roles.*.goal.near_me` | number or distance | with guard: enemies nearer to the guard than this come first, then those nearest its charge |
| `roles.*.behaviour` | text | behaviour id instead of the class's |
| `roles.*.change` | group | its members take up another behaviour, or go for somebody else |
| `roles.*.change.when` | text | when it first holds, also after the mission is decided |
| `roles.*.change.behaviour` | text | the behaviour they fly from then on |
| `roles.*.change.goal` | group | whom they attack or guard from then on |
| `roles.*.home` | text | the role whose ship's hangar it goes back to (do: hangar) |
| `roles.*.escort` | text | escorts: the role whose newest member they fly in formation on (a tug) |

**On the page Groups**

| Key | Value | What it does |
|---|---|---|
| `roles.*.ai` | enemy, wingman, target, idle | how it is flown (default enemy) |
| `roles.*.personalities` | group | behaviours its pilots are drawn from, with weights: &#123;bold: 3, cautious: 1} |
| `roles.*.inspect` | group | the player can inspect its members: conditions ask inspected(role) |
| `roles.*.inspect.range` | number or distance | how near the player must hold it as the target (400 m) |
| `roles.*.inspect.time` | number or time | for how long (2 s) |
| `roles.*.inspect.line` | text | the message when it is done; &#123;name}: the craft |
| `roles.*.inspect.disabled` | yes or no | only a disabled craft can be inspected (no) |
| `roles.*.yields` | group | a member shot down to this gives up: it is disabled for good |
| `roles.*.yields.hull` | number or fraction | the hull below which it gives up (50 %) |
| `roles.*.yields.line` | text | the message then; &#123;name}: the craft |
| `roles.*.powers` | name | a role further up whose members these keep running, one each |
| `roles.*.stays_disabled` | yes or no | a disabled member never recovers: for craft the mission wants stopped (no) |
| `roles.*.scuttle` | text | a disabled member blows itself up while this holds (disabled enemies count as destroyed in it) |
| `roles.*.spare` | text | while it holds the player's wingmen leave its members and their modules alone |
| `roles.*.turns` | group | its members and their modules change sides |
| `roles.*.turns.when` | text | when it first holds |
| `roles.*.turns.faction` | text | the faction (factions.&lt;id>) they count for from then on |
| `roles.*.flight` | yes or no | they fly in formation until the enemy is near (the behaviour's tactics:) |
| `roles.*.protect` | yes or no | an objective the player must keep alive |
| `roles.*.priority` | yes or no | what the mission turns on (a grappler, a courier): the radar rings its members |
| `roles.*.state` | text | model-set state (a construction stage) |
| `roles.*.modules` | group | attachment point: the class mounted there, instead of the class's own modules |
| `roles.*.hull` | number or fraction | starting hull |
| `roles.*.destroyed_systems` | list of text | systems that start destroyed |
| `roles.*.formation` | text | wingmen and escorts: the formation they fly in (formations.&lt;id>) |
| `roles.*.surprise` | yes or no | the briefing's list of forces keeps quiet about it (no) |
| `roles.*.aim` | number or fraction | how well it and its turrets shoot, 100 % = without error (the behaviours' skill.aim) |
| `roles.*.arrive` | text | when it enters (default: at the start) |
| `roles.*.delay` | number or time or list of number or time | how long after arrive: first held it enters: 20s, or [10s, 40s] for a time drawn by lot |

<!-- end -->

### Questions a condition can ask in a battle

<!-- table: queries -->

| Name | What it says or does |
|---|---|
| `time` | seconds since the battle began |
| `alive(group)` | any of the role is still in the battle: alive(station) |
| `count(group)` | how many of the role are still in the battle |
| `destroyed_all(group)` | every member of the role (that has arrived) was destroyed |
| `destroyed_any(group)` | at least one member of the role was destroyed |
| `retreated_all(group)` | every member of the role has left the battle, none destroyed (hyperspace) |
| `captured_any(group)` | a member of the role was captured (towed out by a tractor beam) |
| `player_alive` | the player's ship is still in the battle |
| `player_hull` | the player's hull as a fraction |
| `player_retreated` | the player jumped out |
| `difficulty` | the difficulty level index (compare with level names) |
| `random(number)` | true with probability p per check (seeded) |
| `hull(group)` | the lowest hull fraction among the role's survivors (1 if none) |
| `near(group, distance)` | a member of the role is within a distance of the player: near(attackers, 2km) |
| `destroyed(group)` | the same as destroyed_all (reads better for one object) |
| `arrived(group)` | the role has entered the battle |
| `cargo(group)` | the share (0..1) of the role's cargo containers still aboard: not destroyed, torn off or captured |
| `members(group)` | how many craft have entered for the role, alive or not (what a script's for each loops over) |
| `member_alive(group, number)` | member_alive(role, m): the role's m-th member (from 0) is still in the battle |
| `member_hull(group, number)` | member_hull(role, m): the m-th member's hull fraction (0 once it is gone) |
| `member_distance(group, number)` | member_distance(role, m): the m-th member's distance from the player, m (very large once gone) |
| `nova_time` | seconds since a Nova bomb went off (-1 before) |
| `battle_over` | a Nova bomb's ends_battle_after has run out |
| `inspected(group)` | how many of the role the player has inspected (roles.&lt;id>.inspect), lost ones included |
| `docked(group)` | how many of the role have finished their stay alongside (do: dock) |
| `modules_lost(group)` | modules shot or torn off the role's ships and stations |
| `armed(group)` | modules with guns or missiles still standing on the role's ships and stations |
| `taken(group)` | modules of the role an enemy has carried off (containers, habitats) |
| `jumped` | the battle is in its second part (jump:) |
| `nova_bombs` | missiles with a fuse the player's side still has, aboard or in flight |
| `docking(group)` | how many of the role have come alongside (do: dock), their stay over or not |
| `passenger_found` | the player knows who has the passenger |
| `passenger_spotted` | the enemy knows who has the passenger |
| `passenger_aboard(group)` | the passenger is, or left, aboard a craft of the role: passenger_aboard(shuttle) |
| `passenger_away(group)` | a craft of the role has left the battle with the passenger aboard |
| `passenger_lost` | the craft with the passenger was destroyed |
| `disabled(group)` | how many of the role are disabled, adrift in the battle |
| `gone(group)` | the role has come, and none of it is at work any more: destroyed, disabled or away |
| `returned(group)` | how many of the role are back in their ship's hangar |
| `delivered(group)` | how many of the role have docked and then left the battle safely |
| `active(group)` | how many of the role are in the battle and able to fly: count() less the disabled and those who gave up |
| `stolen(group)` | how many of the role are in the hands of boarders (boarding:), or have left in them |
| `stranded(group)` | how many of the stolen ones have been stopped and wait to be won back |
| `retaken(group)` | how many of the role have been won back from boarders |
| `escaped(group)` | how many of the role have left the battle safely and in their own hands |
| `boardable(group)` | how many of the role boarders can still take over: in the battle, never taken yet |
| `docking_failed(group)` | none of the role has docked and none will: its last wave is beaten, or its target is gone |
| `distance(group, group)` | between the nearest members of two roles, m (very large while either is not there): distance(envoy, host) &lt; 5km |

<!-- end -->

### What a result or a side objective can do

<!-- table: outcomes -->

| Name | What it says or does |
|---|---|
| `discover(name)` | a hidden topic is discovered: it can be researched once its prerequisites are met |
| `intel(name)` | reveal one useful entry of an intelligence table (intelligence.&lt;table>) |
| `advance(name, number)` | notes worth a share (0 to 1) of a research topic; never the last tenth |
| `reveal(name)` | a hidden system is put on the map |
| `track(name)` | launch a raid's contact now with its course known, however far from any radar |
| `recover(name, number)` | so many of an item go into the store of the base the craft came from |
| `finish_research` | one of the topics the bases are working on is done at once |
| `wreck(name)` | the science station in this system is destroyed; its owner begins to rebuild it (science) |
| `message(text)` | show a line on the message display |
| `score(name)` | add a mission score entry |
| `money(number)` | add (or take) money |
| `relation(name, number)` | change a faction's relation |
| `salvage` | collect salvage from destroyed enemies |
| `capture` | keep the craft captured by tractor beam |
| `lose(name)` | the player loses an asset (an outpost, a facility) |
| `set_flag(name)` | set a campaign flag |
| `cargo_lost` | the convoy's cargo never arrives |
| `cargo_captured` | the enemy takes the cargo to a supply depot |
| `script(text)` | run a script function in the battle context: script(scripts/&lt;file>.ois:&lt;function>) |

<!-- end -->

### Craft on the map (`raids`)

<!-- table: raids -->

| Key | Value | What it does |
|---|---|---|
| `name` | text | display name |
| `mission` | text | the battle when it is intercepted |
| `faction` | text | who flies it |
| `every` | number or time | time between rolls |
| `chance` | number or fraction | chance per roll |
| `requires` | text | only while this holds |
| `target` | base, system | what it heads for |
| `sighted` | text | what the alert says when it is found (default: words.alert_text) |
| `react_on_detect` | number or fraction | chance it turns on the base whose sensors see it (per_level allowed) |
| `speed` | number | map units per hour |
| `siege` | text | the mission flown once it is attacking a facility (default: construction_strikes.mission) |
| `ambush` | text | the mission flown once it is attacking a convoy, a survey or a research ship (default: that of logistics) |
| `en_route` | text | the mission flown when it is met on its way (with pursuit); mission is then the one at its target |
| `strikes` | yes or no | attacks what it reaches unopposed (default yes); no: a courier or supply run |
| `stays` | number or time | does not fly: it is at one system for this long (a hidden base) |
| `at` | text | the system it stays at or flies to, or a facility type: one of the systems that have one, and while none has it does not come (any that suits) |
| `from` | text | the system it sets out from, or a faction or company: one of its places (far away) |
| `jumps` | number | on a map with lanes: it sets out this many lanes from its target, or from the farthest star there is; not used with from |
| `after` | group | whether it comes again once it was here (without this key: whenever its time is) |
| `known` | yes or no | the player knows of it at once, whatever the sensors see (no) |
| `transport` | yes or no | craft sent there take a free transport along, as on a rescue (no) |
| `fires` | text | a story event that fires when it arrives (it then leaves the map); nobody can go out to meet it |
| `capital` | yes or no | it has a capital ship: the map calls it a strike force, not a squadron (no) |
| `jams` | group | disturbs the research of bases near it until it is beaten or leaves |
| `jams.radius` | number | how near a base it must be, in map units |
| `jams.share` | number or fraction | the part of the base's research lost (default all; none with links) |
| `jams.links` | number | how many of one base's downlinks (research_model.links) it cuts off |
| `salvage_items` | list of group | artefacts a won battle may recover |
| `salvage_items.item` | text | the artefact item |
| `salvage_items.goodies` | text | the goodies table giving its chance |
| `kinds` | list of text | what each launch may be; a won battle reports kind(&lt;kind>) |

<!-- end -->

### Events of the campaign (`events`)

<!-- table: events -->

| Key | Value | What it does |
|---|---|---|
| `arc` | text | the arc it is a step of |
| `when` | text | when it may fire |
| `check` | daily, weekly, monthly, after_battle, on_research, scheduled | how often it is checked |
| `chance` | number or fraction | chance per check once when holds |
| `do` | list of text | actions |
| `choices` | list of group | a choice for the player |
| `choices.text` | text | button text |
| `choices.do` | list of text | actions |
| `once` | yes or no | fires only once (default true) |
| `cooldown` | number or time | repeating events: time between firings |
| `delay` | list of number or time | [min, max]: once it would fire, it fires this much later |
| `replayable` | yes or no | yes: its mission is offered again until it is won, and the arc's next step waits for it; no: never again (default: once more after the arc's retry) |
| `latest` | text | checked daily: once it holds the event fires for certain, whatever `check`, `when` and `chance` say |
| `retry` | number or time | a step of an arc: its mission comes round again after this, instead of the arc's retry |
| `every` | number or time | checked this often instead of check:; what it brings then waits until tempo: leaves some peace, a craft is ready and nothing else is offered |
| `after` | group | whether it comes again once its mission was flown or declined, instead of once: and cooldown: |

<!-- end -->

### What an event can do

<!-- table: actions -->

| Name | What it says or does |
|---|---|
| `message(text)` | a message that stops the clock |
| `transmission(text)` | an intercepted message: a notice of the kind `transmission` (clock.notice_titles, notice_links) |
| `news(text)` | a news line in the log |
| `video(text)` | play a video (a Smacker file) |
| `play_cutscene(name)` | play a cutscene (cutscenes/&lt;id>) |
| `card(text)` | a full-screen title card (a chapter title): 'Title \| text' |
| `set_flag(name)` | set a campaign flag |
| `clear_flag(name)` | clear a campaign flag |
| `money(number)` | add (or take) money |
| `score(name)` | add a score entry |
| `relation(name, number)` | change a faction's standing with the player |
| `research(name)` | a topic becomes known |
| `mission(name)` | offer a mission to fly now |
| `assignment(name)` | offer a mission that waits, at the player's base, until it is flown and won |
| `deliver(name)` | a capital ship of this base type joins the player for nothing, unless there is one already |
| `raid(name)` | launch a raid's contact now |
| `plan(name, number)` | add components to a rival plan |
| `aggression(number)` | change the rival's aggression |
| `victory(name)` | end the campaign in this victory |
| `defeat(name)` | end the campaign in this defeat |
| `script(text)` | run a script function in the campaign context: script(scripts/&lt;file>.ois:&lt;function>) |

<!-- end -->

### Questions a condition can ask in the campaign

<!-- table: campaign -->

| Name | What it says or does |
|---|---|
| `research(name)` | the topic has been researched |
| `researching(name)` | a base is working on the topic |
| `has(name)` | items of this id in stock, all bases |
| `module_count(name)` | working modules of this id (at the base being evaluated, else at all bases) |
| `bases` | the player's bases (capital ships not counted) |
| `money` | the player's money |
| `day` | days since the campaign began |
| `month` | whole months (30 days) since the campaign began |
| `difficulty` | the difficulty level (compare with level names) |
| `pilots` | pilots on the roster |
| `score` | the campaign score so far |
| `month_score` | score gained since the last monthly report |
| `random(number)` | true with this probability (0..1) |
| `flag(name)` | a campaign flag is set (set_flag) |
| `salvaged(name)` | this item or craft class has been salvaged or captured |
| `craft` | the player's craft, all bases |
| `arc(name)` | steps of the arc done so far |
| `plan(name)` | a rival plan's progress, 0..1 |
| `relation(name)` | a faction's standing with the player (-100..100) |
| `fired(name)` | times an event has fired |
| `battles_won` | battles the player has won |
| `deposit(name, name)` | deposit(system, resource): its daily rate there, once surveyed (else 0) |
| `feature(name, name)` | feature(system, tag): the system has it |
| `research_site(name, name)` | research_site(system, site): the system meets the site's features |
| `survey_known(name)` | the system has been surveyed |
| `owned(name)` | the player has a base or a facility in the system |
| `lane_distance(name, name)` | lane_distance(a, b): jumps along lanes between two systems (-1: no route) |
| `facility_progress(name)` | the construction progress (0..1) of the system's least finished facility; 1 when none is building |
| `construction_attacks(name)` | strikes against facilities built in the system while under construction |
| `base_distance(name)` | map units from the system to the player's nearest base (1e9 with no base) |
| `centre_distance(name)` | map units from the system to the map's centre (a generated map's middle, else the systems' bounding box's) |
| `alien_tech` | the aliens' tech level, 1 - 3 (strategist.economy) |
| `alien_bases` | the rival's bases on the map (alien_bases) |
| `alien_outposts` | the rival's outposts on the map (alien_bases) |
| `capital_ships` | the player's capital ships |
| `systems_held` | systems the player holds with a base, or with a capital ship that claims the one it lies in |
| `colonies` | systems settled by colony ships |
| `prisoners_held` | habitats of people in enemy hands |
| `prisoners_lost` | habitats of people never brought home |
| `prisoners_rescued` | habitats of people brought home |
| `fleet(name)` | the player's capital ships of a base type: fleet(carrier) |
| `told(name)` | how often the weekly report has given this tip (reports.advice.tips) |
| `probes_out` | the player's probes on the map |
| `alien_bases_known` | the rival's bases the player's sensors have in range |
| `alien_outposts_known` | the rival's outposts the player's sensors have in range |
| `bases_researching` | the player's bases with a research topic under way |
| `fitted(name)` | how many of this item the player's craft carry |
| `lost(name)` | how many of this item were lost with craft so far |
| `sees(name)` | whether a base or probe sees the map's first system of a star class: sees(black_hole) |
| `fighters_owned` | the player's craft without the transports, all bases |

<!-- end -->
