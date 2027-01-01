# Capital ships, colony ships and prisoners

*App 0.22.77.* A campaign can sell the player **capital ships**: bases that move. It can also
send **colony ships** through the war, and let the enemy carry people off to be **rescued**.
The default campaign does all three; everything below is data, and a campaign without the
blocks has none of it.

| What | Where in the default campaign |
|---|---|
| Carrier, destroyer, frigate as things to buy | `strategy/capital.yaml` |
| The ships, turrets, pods and pilots in battle | `rules/capital.yaml` |
| Colony ships and prisoners | `strategy/colonies.yaml` |
| Their missions | `missions/missions.yaml` (`defend_capital` to `rescue_fort`) |

## A capital ship is a base type

Give a [base type](strategy.md#base_modules-and-base_types) a `capital:` block and it is a ship.
Its hangar, quarters, store, module slots, sensors and hull are the base type's own keys.

```yaml
base_types:
  carrier:
    name: Carrier
    build_time: 6d              # the voyage from Earth
    max_bases: 3
    hangar: 3
    storage: 60
    limits: {hangar: 1, sensor: 1, defence: 4, storage: 2}
    hull: 6000
    view: {class: carrier, slots: [mount1, mount2], modules: {defence: naval_turret, default: none}}
    capital:
      class: carrier
      speed: 110
      price: {of: guard_base, share: 66.7%}
      stock: 1
      restock: 90d
      claims: yes
      mission: defend_capital
```

| Key | Type | Default | Meaning |
|---|---|---|---|
| `class` | id | *required* | Its ship class in a battle. |
| `speed` | number | 200 | Map units an hour. |
| `price` | `{of, share}` | the type's `cost` | Its price as a share of another base type's. |
| `stock` | number | 1 | How many are on offer when the campaign begins. 0: never for sale; only the story's [`deliver`](story.md#actions) brings one (app 0.22.78). |
| `safe` | bool | no | Raids never go for it (app 0.22.78). |
| `restock` | time | 60 d | After a purchase, the time until the next is on offer. |
| `claims` | bool | no | It holds the system it lies in, as a base does. |
| `faction` | faction | its class's | Whose colours it flies in battle, for a ship taken from the enemy (app 0.22.170). |
| `as_built` | bool | no | It fights with the guns of its ship class, not with modules built at a base (app 0.22.170). |
| `escort` | bool | no | It can be put on escort duty, and then joins the battles near it. |
| `escort_range` | number | 0 | Map units within which it reaches a convoy under attack. |
| `guard` | fraction | 0 | The share of an unflown convoy's losses that each escort prevents. |
| `mission` | id | the raid's own | The mission flown when it is attacked. It takes the mission's first `protect` role. |
| `upkeep` | number | 0 | Money a month. |
| `names` | list | the type's name and a number | Names for new ships, in order. |

`view.modules` says which object stands on the hull for each module, in the order of `slots`;
`none` is a module inside the hull, with nothing to shoot at.

**How it plays.** A ship makes nothing itself. A base builds a module as a *part* and hands it
over while the ship lies in the same system; stores change hands the same way. A fighter is
bought at a base and then stationed aboard. A raid that nobody meets wrecks the ship's modules
one at a time, and only then its hull. A ship that is lost takes everything in it along.

A ship without a hangar, a store or module slots is no place to work at: the base switchers pass it
by. X-COM's MacArthur is one; she waits for her mission, which names her as its
[`flagship`](missions.md#the-mission).

The lists [`fleet`, `refit` and `wings`](screens.md#capital-ships-on-the-screens) put this on a
campaign's screens.

## In battle

- **A class with `modules` uses its real hull shape** for hits and collisions, as stations do.
  Its turrets hold fire while their own hull or a friend is in the way.
- **`tactics.modules_first: yes`** in a behaviour: the pilot shoots the target's modules off,
  guns first, before its hull.
- **`do: stand_off`** with `keep` and `range`: stay about `keep` away from the enemy and shoot
  within `range`. Carriers use a long one, gun ships a short one.
- **`do: dock`** with `duration`: match speed with the goal, go alongside and stay. When the time
  is over, the object query `docked` is true and the mission's `docked(role)` counts it.
- A role's **`modules: {<slot>: <class>}`** replaces the class's own modules. The campaign uses it to show
  exactly what the player fitted.

| Mission query | Meaning |
|---|---|
| `docked(role)` | How many have finished their stay alongside. |
| `modules_lost(role)` | Modules shot or torn off the role's ships and stations. |
| `armed(role)` | Modules with guns or missiles still standing. |
| `taken(role)` | Modules an enemy has carried off (containers, habitats). |

Behaviours have `goal_armed` (guns still standing on the ship its goal names) and `docked`.

`--soak <mission> --soak-log 10` prints every role's ships, their state and cover each ten seconds; `--soak-wing 4`
adds four more craft of the player's class, as a campaign's squadron would.

## `colony_ships`

A colony ship belongs to nobody in the war. After a random time one comes from Earth, if there
is a system that is **surveyed**, **habitable**, on the chart and not settled. If there is none
it stays due, and comes when a survey finds a place. (A campaign without logistics has no
surveys; every habitable system will do.) `habitable: yes` stands on a map's system, or on a
star class for generated maps; the system's own word wins.

```yaml
colony_ships:
  every: [90d, 180d]
  speed: 90
  from: mercury_gate
  attack: 65%
  names: [Mayflower, New Hope]
  raiders:
    - {mission: colony_ship_boarders, weight: 2, loss: 55%, fatal: no, lost: [score(colonists_robbed)]}
    - {mission: colony_ship_defence, weight: 3, loss: 60%, prisoners: [1, 4], lost: [score(colonists_lost)]}
  founded: [score(colony_founded), "relation(senate, 5)"]
```

| Key | Type | Default | Meaning |
|---|---|---|---|
| `every` | `[time, time]` | 90 d, 180 d | The least and the most time between two. |
| `speed` | number | 100 | Map units an hour. |
| `from` | id | the first base's system | The system they enter by. |
| `attack` | fraction | 50 % | The chance that one is attacked on its way. |
| `raiders` | list | none | Who attacks: `mission` (required), `weight` (1), `loss` (50 %), `fatal` (yes), `prisoners` (`[0, 0]`), `lost`. |
| `founded` | actions | none | What a new colony brings. |
| `names` | list | numbered | The ships' names, in order. |

An attacked ship waits for the player's answer. Flown, the mission's result counts: a win or a draw
saves it; a loss destroys it if the raider is `fatal`, and otherwise it goes on. Not flown (or left early, or the player shot
down), it is lost with chance `loss`; then `lost` runs, and `prisoners` habitats of people are taken.

## `prisoners`

A mission with `prisoners: true` counts the containers of its `cargo:` role that the enemy tows
away as people. When it ends they are prisoners, whether it was a colony ship's battle, a story
mission or any other.

```yaml
prisoners:
  report: [6d, 14d]
  rescues: [prison_station, prison_transport, prison_camp]
  rescued: ["relation(senate, 10)"]
  lost: [score(captives_lost), "money(-300000)"]

hulls:
  rescue_transport: {cost: 650000, speed: 700, transport: yes}
```

| Key | Type | Default | Meaning |
|---|---|---|---|
| `report` | `[time, time]` | 6 d, 14 d | The least and the most time until it is known where they are. |
| `rescues` | ids | none | Raids that are rescues; one is drawn. Each needs [`stays`](strategy.md#raids): how long they are held there. |
| `rescued`, `lost` | actions | none | What bringing them home, and losing them, does. |

The prison is an ordinary contact on the map, however far from any radar. The battle won, they
are home. The battle lost, or the time over, they are gone for good. Broken off, they are still there.

**A rescue needs a transport**: a hull with `transport: yes`. It has its own crew, goes along by
itself, and is never the player's craft. Its class should be the one the mission's transport role uses, because the
campaign takes it away when the battle reports that class lost. In the three missions it arrives after 90 seconds, or at once when the first gun or guard is down:

```yaml
transport:
  class: rescue_transport
  protect: true
  arrive: "time > 90s or modules_lost(prison) > 0 or destroyed_any(guards)"
```

## Ships adrift

*App 0.22.170.* With `hulks:` a capital ship that is helpless when a battle ends stays where she is, as a contact on the map, and the battle with
that contact is the race for her ([`claim:`](missions.md#a-disabled-ship-that-several-sides-want)). Without the block nothing stays.

```yaml
hulks:
  rival: raiders
  friend: 60
  chance: 40%
  classes:
    dominion_frigate: {raid: hulk_frigate, rivals: hulk_frigate_pirates, helped: hulk_frigate_helped, joins: taken_frigate}
  own: {raid: hulk_own, rivals: hulk_own_pirates, helped: hulk_own_helped}
```

| Key | Type | Default | Meaning |
|---|---|---|---|
| `classes` | by ship class | none | The enemy's ships that can be won. They stay after a battle that was won or drawn |
| `own` | entry | none | The player's own capital ships, after any battle they come out of helpless |
| `rival` | faction | none | A third side that may turn up |
| `friend` | number | 60 | The standing with it (-100 to 100) from which it comes to help; 60 is a reputation of 80% |
| `chance` | fraction | 0% | The chance that it comes for the ship itself when it is no friend |
| `text`, `own_text` | text | a short one | What the map says of her. `{ship}`, `{hull}` and `{days}` are filled in |

An entry has:

| Key | Meaning |
|---|---|
| `raid` | The [raid](strategy.md#raids) whose contact she is: its `mission` is the race with two sides, its `stays` how long she lies there. Give it `chance: 0%`, so that it never comes by itself, and `must_fly: yes` |
| `rivals`, `helped` | The mission when the rival wants her too, and when it helps. Without one, the raid's mission |
| `joins` | The base type she becomes once she is won, with `capital:`, `stock: 0`, and for a ship of the enemy's `faction:` and `as_built: yes`. Without it she is only out of the way |

- **The hull** she has left goes with her from battle to battle and into the fleet.
- **A transport** (`transport: yes`) goes along if one is ready and in reach. Without one the campaign takes the protected `rescue:` role out of
  the mission, and that side begins with its shuttles.
- **An own ship adrift** cannot sail, escort or be raided. When her time is over, or the other side has won her, she is lost.

## Campaign queries

| Query | Meaning |
|---|---|
| `bases` | The player's bases; capital ships do not count. |
| `capital_ships` | The player's capital ships. |
| `fleet(<base type>)` | The player's ships of that type (app 0.22.78). |
| `systems_held` | Systems held by a base, or by a ship that `claims` the one it lies in. |
| `colonies` | Systems settled by colony ships. |
| `prisoners_held`, `prisoners_lost`, `prisoners_rescued` | Habitats of people in enemy hands now, lost for good, brought home. |

The default campaign's stipend uses them, so a lost habitat costs money every month:

```yaml
amount: 400000 + 60000 * systems_held + 40000 * colonies - 30000 * prisoners_held - 20000 * prisoners_lost + …
```

An id may not be spelt like one of the campaign's queries without arguments (a score called
`prisoners_lost`, say): the id would hide the query. Since app 0.22.77 this is a load error.
