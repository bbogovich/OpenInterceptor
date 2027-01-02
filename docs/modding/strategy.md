# Strategy layer

The campaign around the battles — the star map, bases, research, the economy, craft, pilots and
the enemy raids that start battles — is **pack data** (app 0.7.0 – 0.7.3), and so is the optional
**logistics** layer of mining, manufacturing, research stations and supply convoys (app 0.9.0,
[Logistics](#logistics)). The story on top of it — events, arcs, the rival's plans, relations,
the strategist, endings and the encyclopaedia (app 0.10.0) — has its own page,
[Story layer](story.md). A campaign that has a
`start:` section has a strategy layer: the launcher then leads with *Campaign: continue* and
*Campaign: new game* ([User guide › Campaign](../user-guide/campaign.md)). A campaign without
`start:` is battles only, as before.

Requirements: [R-STR-001 – R-STR-027](../specification/requirements/strategy-logistics.md).
Design (the full planned format, of which this page is the built part):
[Format: strategy layer](../specification/design/format-strategy.md). How the engine plays these
rules: [Architecture › Campaign](../implementation/architecture/campaign.md).

## Where the files go

Strategy sections are ordinary rules sections, so they may sit in any rules file; by convention
they go in `<pack>/strategy/*.yaml`, which the loader reads like `rules/`, `campaign/` and
`missions/`. The default campaign splits them by subject:

| File | Sections |
|---|---|
| `resources/default/strategy/start.yaml` | `start`, `flags` |
| `resources/default/strategy/map.yaml` | `maps`, `star_classes` |
| `resources/default/strategy/research.yaml` | `research_model`, `research` |
| `resources/default/strategy/economy.yaml` | `economy`, `incomes`, `expenses`, `items`, `hulls`, `base_modules`, `base_types` |
| `resources/default/strategy/raids.yaml` | `raids` |
| `resources/default/strategy/pilots.yaml` | `pilots`, `scores` |
| `resources/default/strategy/logistics.yaml` | `resources`, `components`, `recipes`, `facility_types`, `research_sites`, `logistics`; and, merged into the `reach` map, the hulls and the research tree: `deposits`, `features`, hull `components`, two station-only topics (app 0.9.0) |
| `resources/default/strategy/story.yaml` | `events`, `arcs`, `plans`, `relations`, `strategist`, `endings`, `campaign_end`, `encyclopaedia` (app 0.10.1; [Story layer](story.md)) |

The `interceptor` campaign has two (app 0.8.0, [below](#the-interceptor-campaign-from-the-players-data)):
`packs/interceptor/strategy/references.yaml`, generated from the player's own files, and
`packs/interceptor/strategy/campaign.yaml`, written by hand; and since app 0.10.2 its story,
`packs/interceptor/strategy/story.yaml` ([Story layer](story.md#the-interceptor-campaigns-doomsday-arc)).

Each file starts with `# yaml-language-server: $schema=../../../schemas/rules.schema.json`, so
an editor offers every key below. Definition sections (`maps`, `research`, `items`, …) layer
across packs like any other definitions: an addon may add a research topic, `inherit` an item or
`delete: true` a raid ([Rulesets](rulesets.md#layering-inherit-delete-and-list-edits)).

## Units

- **Times** — `build_time`, `every`, `delivery` — take a time unit: `10d` (days, new in app
  0.6.7 for every time quantity), `36h`, `90min`; a plain number is hours in the strategy layer.
- **Map units** — positions, `speed`, `sensor_range`, `base_distance(…)` — are the map's own units;
  `unit_ly` says how many light years one is (for display). `speed` is map units per hour.
- **Money** is a plain number. `upkeep`, `maintenance` and `salary` are per month (720 hours).
  `economy.cost_scale` multiplies every item, hull and module cost, sell price, upkeep and
  maintenance (app 0.8.0; for data in thousands, like the original's).
- **Work units** — research `size`, `prod_time` — are consumed at a rate per hour: a base's
  research rate (`research_model.rate`) or production rate (module effect `production_rate`).

## Expressions: the campaign context

Prerequisites (`requires:`), amounts (`incomes`, `expenses`) and the research rate are written in
the [condition language](behaviours.md#the-condition-language) with the **campaign context**
(`script::campaign`, app 0.6.7). Plain numbers are expressions too. Every id the strategy layer
defines — topics, items, hulls, modules, base types, raids, flags — and every faction, ship class
and mission id is a named constant, so a misspelt name (`research(lazers)`) is a load error that
names it. Difficulty level ids are constants as well (`difficulty >= veteran`).

| Query | Result | Meaning |
|---|---|---|
| `research(x)` | true/false | Topic `x` has been researched. |
| `researching(x)` | true/false | A base is working on topic `x`. |
| `has(x)` | number | Items `x` in store, all bases. |
| `module_count(x)` | number | Working modules `x` — at the base being evaluated (in a research rate), else at all bases. |
| `bases` | number | The player's bases. |
| `money` | number | The player's money. |
| `day` | number | Days since the campaign began. |
| `month` | number | Whole months (30 days) since the campaign began. |
| `difficulty` | number | The difficulty level (compare with level names). |
| `pilots` | number | Pilots on the roster. |
| `score` | number | The campaign score so far. |
| `month_score` | number | Score gained since the last monthly report. |
| `random(p)` | true/false | True with probability `p` (0..1), from the campaign's seeded generator. |
| `flag(x)` | true/false | Campaign flag `x` is set (by a mission outcome's `set_flag(x)`). |
| `salvaged(x)` | true/false | Something named `x` has been salvaged (see [Battles](#raids-and-battles)). Since app 0.22.119 `x` can also be an **item**: true from the day the first one is recovered from a battle, even when it has been sold since. |
| `craft` | number | The player's craft, all bases. |
| `fighters_owned` | number | App 0.22.148: the same without transports. |
| `joint_raids` | number | App 0.22.152: raids flown with a faction that invited the player, each fading from 1 to 0 ([`relations.invites`](story.md#invitations)). |
| `encounters(faction)` | number | App 0.22.137: battles the player has met that faction in, flown or auto-resolved. `default` begins its first chapter `when: day >= 7 and encounters(raiders) >= 3`. |
| `met(class)` | number | App 0.22.158: battles in which the enemy flew that ship class, flown or auto-resolved. `default` opens an Archive page with it and says something the first time. |
| `rating(faction)` | number | App 0.22.158: how hard that faction tries ([`escalation`](#escalation)); 0 without a rule for it. |
| `arc(x)`, `plan(x)`, `relation(x)`, `fired(x)`, `battles_won` | number | The story's queries (app 0.10.0): see [Story layer › Conditions](story.md#conditions). |
| `deposit(s, r)` | number | The daily rate of resource `r` in system `s` — **0 until the system is surveyed** ([logistics](#logistics), app 0.16.3). |
| `feature(s, tag)` | true/false | System `s` has the feature `tag` (known without a survey). |
| `research_site(s, site)` | true/false | System `s` meets research site `site`'s features. |
| `survey_known(s)` | true/false | System `s` has been surveyed. |
| `owned(s)` | true/false | The player has a base or a facility (finished or not) in system `s`. |
| `lane_distance(a, b)` | number | Jumps along the map's lanes from `a` to `b` (breadth-first; each lane one jump); 0 for the same system, −1 when no route exists; on a map without lanes every pair is 1 apart. |
| `facility_progress(s)` | number | The construction progress (0..1) of the least finished facility in system `s`; 1 when none is building (also when there is none). |
| `construction_attacks(s)` | number | [Construction strikes](#construction-strikes) suffered by the facilities built in system `s`. |
| `base_distance(s)` | number | Map units from system `s` to the player's nearest base, in a straight line; 1 000 000 000 with no base (app 0.19.0). |
| `alien_tech` | number | App 0.22.50: the rival's tech level, 1 – 3 ([`strategist.economy`](story.md#strategist); 1 without it). |
| `capital_ships`, `systems_held`, `colonies`, `prisoners_held`, `prisoners_lost`, `prisoners_rescued` | number | App 0.22.77: [Capital ships, colony ships and prisoners](capital-ships.md#campaign-queries). |
| `alien_bases`, `alien_outposts` | number | App 0.22.50: the rival's bases and outposts on the map ([`alien_bases`](#alien_bases); 0 without it). |
| `alien_bases_known`, `alien_outposts_known` | number | How many of them the player's sensors have in range. |
| `centre_distance(s)` | number | App 0.22.50: map units from system `s` to the map's centre — a generated map's middle, else the middle of the systems' bounding box. `interceptor`'s bases must be within 30,000 (5 ly) of it (**verified**). |
| `fitted(x)`, `lost(x)` | number | App 0.22.116: how many of item `x` the player's craft carry now, and how many have been lost with craft so far. |

Systems are named by their map id (`ajax`, `nebula_haven`) and are checked names like everything
else, as are resource ids, feature tags and research-site ids (app 0.16.3).

**Reserved names** (app 0.19.0). Three words have a meaning of their own as a system query's
argument and are in every campaign's name table, so a modder should not use them as ids:

| Name | Meaning |
|---|---|
| `system` | In a [`placement:`](#where-a-base-or-facility-may-be-built) condition, the candidate system being asked about. Elsewhere it names no system, and the query answers 0 (false). |
| `nearest_base` | In a `placement:` condition, the system of the player's base fewest lane jumps from the candidate (ties, and systems no lane reaches, by straight-line distance). With no base it names no system. |
| `any` | As `deposit`'s resource: the richest deposit's rate (`deposit(system, any) > 0`: the system has a deposit). As `research_site`'s site: any research site (`research_site(system, any)`). |

```text
research(ion_rays) and research(saucer_hulls)
6 + module_count(laboratory) * 12
400000 + 60000 * bases + month_score * 200
survey_known(nebula_haven) and deposit(nebula_haven, dilithium) > 10
owned(ajax) and lane_distance(mercury_gate, tycho_drift) <= 3
base_distance(system) <= 3500                      # a placement: condition
```

## Sections

### `start`

How a new campaign begins. **Without `start:` the campaign has no strategy layer.**

| Key | Type | Default | Meaning |
|---|---|---|---|
| `date` | text | *required* | The first day, `YYYY-MM-DD` (Gregorian calendar, leap years counted). A missing or malformed date is a load error. |
| `money` | number | 0 | Starting money. |
| `map` | id | the first map | The map (`maps.<id>`). |
| `bases` | list of `{type, system, name, modules}` | none | Bases the player starts with: a base type, the system it is in, its name, and modules beyond the type's `template`. Starting bases and their modules are finished. |
| `craft` | list of `{hull, base, count}` | none | Craft the player starts with; `base` is an index into `bases` (0 = the first). |
| `pilots` | number | 0 | Pilots on the starting roster; they take the starting craft in order. |
| `research` | ids | none | Topics already known. |
| `stock` | mapping item: count | none | Items in store at the first base. |
| `materials` | mapping resource or component: amount | none | App 0.22.100, with [logistics](#logistics): what the first base has to build with. `default` starts with 40 iron and 10 cosmium. |
| `money_from` | `original:<file>/<key>` | none | The starting money read from the player's original file, from the section named after the difficulty level (its id with a capital first letter: `veteran` → `[Veteran]`); the key's name is matched without regard to case. Replaces `money`. Not found = load error (app 0.8.0). |

### `maps` and `star_classes`

`maps: {<id>: …}` — the star map.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `kind` | `fixed` / `generated` | `fixed` | Hand-made (the systems as written) or generated when a campaign starts. |
| `systems` | fixed: mapping id: `{name, pos, class, hidden}`; generated: `[min, max]` or a count | — | Fixed: each system's display `name` (default the id), `pos: [x, y]` (required), star `class` (default `yellow`) and `hidden` (not shown until a base's sensors reach it; default false). Generated: how many systems (default 30). |
| `lanes` | list of `{between: [a, b], secret}` | none | Lanes between two of the map's systems (drawn on the map). `secret: yes`: [the enemy's own](#stars-without-lanes-and-secret-lanes) (app 0.22.116). |
| `travel` | `free` / `lanes` | `free` | Straight lines anywhere (the original) or along the lanes (app 0.7.3; see [Travel](#travel)). |
| `size` | `[w, h]` | `[60000, 60000]` | Generated: the rectangle, map units. |
| `names` | list of text | none | Generated: system names to draw from (then numbered). An entry `original:<file>/<section>` (app 0.22.17) stands for the lines of `[section]` in a text file of the player's data — `interceptor` uses `original:starcorp1.txt/STAR NAMES`, the original's 101 star names. A missing file or section is a load warning. |
| `system_counts` | map of count → weight | none | Generated: the system count rolled from this table instead of `systems` (app 0.22.21). `interceptor`: `{65: 11, 70: 10, 75: 70, 80: 9}`, the original's roll (**verified**, `unknowns-2026-11.md` §13.5). |
| `seed` | number | the campaign's | Generated: a fixed seed, so every campaign gets the same map. |
| `black_holes` | number or `[min, max]` | 1 | Generated: how many systems are hidden black holes. |
| `black_hole_spacing` | number | 0 | Generated: with a spacing (app 0.22.22), the black holes are `black_holes` (rolled in its range) existing systems picked at random, each at least this far from the others; without, the last systems become them. `interceptor`: `[4, 5]` and 7,500 (1.25 ly), the original's (**verified**, §14.6). |
| `unit_ly` | number | 0.001 | Light years per map unit (display only). |
| `base_reach` | number | 0 (anywhere) | App 0.22.81: how far from one of the player's bases a new one may be built, map units. |
| `base_in_radar` | yes/no | no | App 0.22.154: instead of `base_reach`, a new base may be built at any star in the radar range (`sensor_range`, a probe's `sensors`) of one of the player's bases, capital ships or probes. `default`: yes. |
| `site_colour` | `[r, g, b]` or `[r, g, b, a]` | none | App 0.22.154: a ring round each star that can take a new base now, while its site is chosen. `default`: green. |
| `reach_colour` | `[r, g, b]` or `[r, g, b, a]` | `[0.07, 0.12, 0]` | App 0.22.81: the disc that shows that reach while a site is chosen. `default`: `[0.1, 0.16, 0.3, 0.8]`. |
| `frontier` | number | 0 (everywhere) | App 0.22.103: raids keep to stars at most this far from one of the player's bases, map units, so a large map does not send them out of reach. `default`: 6,500. |

**Adding stars to a fixed map.** Saves number the stars by their order. Put new ones at the **end** of the list: a save
from before then gains them when it is loaded (app 0.22.103). Packs' files are read in the order of their names, so when
another file (such as `logistics.yaml`) names the same systems, list them there in the same order.

Fixed-map systems and star classes take `habitable: yes` (app 0.22.77): a
[colony ship](capital-ships.md#colony_ships) may settle there.

Fixed-map systems also take `bodies`: what is on each orbit, from the star out. Since app 0.22.81 the
map's [system view](screens.md#one-star-system-system) shows it: `planet`, `planet 2` (the second
planet picture), `belt` or `none`, for example `ajax: {pos: [3300, 1500], class: red_dwarf, bodies: [planet 2, none, belt, planet 5]}`.
A system's `landmarks` (app 0.22.172) are places that belong to nobody's economy, shown beside the body of their `orbit` (1 is next to the star):
`landmarks: [{name: Concordia, orbit: 4, icon: senate, color: [0.55, 0.75, 1.0], text: "Here the Senate meets."}]`. `icon` is one of the screen's
[`icons`](screens.md), and `text` is added to what the star's box says.
Without it the bodies come from the star's place on the map. For
a campaign with [logistics](#logistics), `deposits` and `features` (app 0.9.0).

#### Stars without lanes, and secret lanes

App 0.22.116, for maps with `travel: lanes`. A star that no lane joins can be seen but not reached: only craft whose engine
has [`off_lanes`](#items-and-hulls) go there, straight across the map. Probes and visitors fly straight anyway.

A system or a lane may be `secret: yes`:

```yaml
systems:
  umbra: {name: Umbra, pos: [11400, 1250], class: red_dwarf, secret: yes}
lanes:
  - {between: [umbra, far_harbour], secret: yes}
```

- A secret **system** is `hidden`, and no sensor finds it. Only the action [`reveal(<system>)`](story.md#actions) puts it on the map.
- A secret **lane** is flown by the enemy alone. No probe charts it, and it is never drawn.
- **Nobody on one is shown.** While a contact flies along a secret lane, or stands at a hidden star, it is not on the
  map, in the lists or in anyone's sensors, and it cannot be chosen or intercepted. The line ahead of a contact ends at the star where
  its secret way begins. It shows again when it comes out at a star the player knows. So the map
  does not give away which stars have such a lane. Craft that were after it wait for it.

`star_classes: {<id>: {color: [r, g, b], weight, icon}}` — how a star of that class is drawn, and
(for generated maps) how often it appears relative to the others (`weight`, default 1; 0 = never
rolled). `icon` (asset, app 0.22.17) draws that image at its own size, centred on the star, instead
of a dot; `interceptor` uses the CSD's 9 × 9 class icons (`original:sprite#893` – `#901`,
**verified**; which original class each of its six classes stands for is **derived**). Generated systems are scattered at least a little apart, take a class by weight and a
name from `names`. `portrait` (asset) and `portrait_frames` (number, default 1; app
NEXT) are the system picture a map with [zoom levels](screens.md#zoom-levels) shows for a
system of that class, animated through rows N … N + frames − 1.

Since app 0.22.21 `interceptor` has the original's nine classes (red giant, blue giant, white
dwarf, blue, white, yellow, orange, red dwarf, black hole) weighted by its class roll (**verified**,
§13.5; black holes weigh 0 and are placed by `black_holes`), each with its CSD icon and a
portrait: five 20-frame star pictures (**verified** since app 0.22.22, §14.4): 454 yellow, 474
orange, 494 red giant and red dwarf, 514 blue giant and blue, 534 white dwarf and white; black
holes have none.

`planets` (list of numbers, app 0.22.24): the planet counts a generated system of the class draws one
from at random (empty: none; drawn after the positions and classes, so a map is otherwise the
same). `interceptor` gives each class the original's results (**verified**, `0x5dab1e`): 1 plus the
class's entry in a 10 × 9 table (row `rand % 10`), held to 2 – 5 — a yellow star `[3, 3, 3, 4, 4, 5,
5, 5, 5, 5]`, a red dwarf always 2. The count is kept with the system and saved; no screen shows it
yet.

### `research` and `research_model`

`research: {<id>: …}` — the research tree.

App 0.22.81: `research_model.links` names the module group research comes through. The
[research screen](screens.md#the-research-screen-app-02281) lists a base's modules of that group and
raises the alarm when one is wrecked. `default`: `links: research`. A topic's `description` may be a
[text key](text.md).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `name` | text | the id | Display name. |
| `size` | number | 1000 | Work units to finish (also read from the original's `file_size`, in thousands, through inheritance). |
| `requires` | condition | none | Available to research only while this holds: `research(x)`, `salvaged(x)`, any campaign query. |
| `requires_any` | list of topic ids | none | Available once **any one** of these topics is known — shorthand for `research(a) or research(b)`, joined to `requires` with `and` (app 0.16.6). |
| `hidden` | bool | `false` | Not offered at all until a story event's [`discover(<topic>)`](story.md#actions) action has run (then its `requires` must still hold; a notice says *New research possible: <name>*). The discovery is kept as the campaign flag `discovered.<topic>` (app 0.16.6). |
| `unlocks` | list | none | What finishing it makes available: `items.<id>`, `hulls.<id>`, `modules.<id>` (or `base_modules.<id>`), `base_types.<id>`. Something a topic unlocks cannot be bought, made or built until the topic is known. |
| `description` | text | empty | What the question is: shown while the topic can be, or is being, studied. |
| `report` | text | `description` | App 0.22.137: what the answer is. Shown in the Archive once the topic is known, never before. |
| `category` | text | `General` | App 0.22.168: the Archive heading under which the topic is listed while no entry is about it. |
| `early` | `{when, text}` | none | App 0.22.137: the topic is listed while `when` holds although its `requires` does not yet. It cannot be begun, and `text`, shown instead of `description`, says what has to be learnt first. |
| `slot` | slot id | none | App 0.22.137: where it is studied once that slot is open: see [`slots`](#a-second-topic-slots). |
| `shows` | ship or object class, or (app 0.22.106) a [model set](looks.md) | the first hull it unlocks | What a screen's [3D view](screens.md#3d-views) shows for the topic (app 0.22.51). |
| `prereq1`, `prereq2`, `prereq3` | numbers | none | The original's numeric prerequisites, read through inheritance; with a [`tech_ids`](#tech_ids) table and no `requires`, they become `research(a) and research(b)` (app 0.8.0). |
| `requires_all` | list of topic ids | none | App 0.22.50: topics that must **all** be known as well — `research(a) and research(b)` joined to `requires` (and to the translated `prereq*`). `interceptor`: Nova Bomb's five extra prerequisites, which the original's code adds to its INI ones (**verified**). |
| `level` | number | 0 | App 0.22.50: the original's `Level` (read through inheritance); a finished topic earns `research_model.score_by_level` at its level. |
| `requires_item` | item id or list | none | App 0.22.25: an **artefact-gated** topic (the original's Prereq 127, RQ-S-03): offered only once one of these items has been *recovered* by salvage (the destroyed ships' [`salvage_fits`](#research-and-research_model), raids' [`salvage_items`](#raids)) and only while one stays in some base's stores. A list (app 0.22.27) accepts any of them — the original takes a launcher or its torpedoes. When none is left (sold, lost) the topic closes, and stays closed until another is recovered. Unknown item: load error. |
| `unlock_on` | list of events | none | App 0.22.50: an **event-gated** special topic, offered once any of these battle events has happened: `destroyed(<class>)` (an enemy of that class destroyed; since app 0.22.89 also a mine), `captured(<class>)` (captured or disabled), `won(<raid>)` or `won(<raid>#<n>)` (that raid's n-th won battle), `kind(<kind>)` (a won raid's [`kinds`](#raids) pick, app 0.22.30). It stays open. |
| `complete_on` | list of events | none | App 0.22.50: the same events finish the topic outright (the original's topics 74 / 75 for captured freighters and AlienType5). |
| `uses_item` | bool | `false` | App 0.22.125: finishing it uses up one of its `requires_item`s. With none left by then it gives nothing. |
| `repeat` | bool | `false` | App 0.22.125: it never counts as known, and can be begun again as often as its conditions hold. |
| `do` | list of [actions](story.md#actions) | none | App 0.22.125: what happens when it is finished, as in a story event, often [`intel(<table>)`](story.md#intelligence). |
| `lab`, `site`, `start_cost` | | none | A **station-only** topic: see [Logistics › research stations](#research-stations-and-station-only-topics) (app 0.9.0). |

`research_model:` — how research progresses.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `mode` | `download` / `labs` | `download` | How it is described: the original's downloads, or staff in labs. The rule is the same: each base works on one topic at a time, or on as many as `topics` allows. |
| `topics` | number | 1 | App 0.22.150: how many topics a base can have in hand at once; see [below](#several-topics-at-once-topics). |
| `links` | module group | none | The modules research comes through: the research screen lists them, and with `topics` they are what the topics share. |
| `rate` | expression | 10 | Work units per hour at one base, evaluated per base (so `module_count` counts that base's modules). |
| `switching` | `keep_progress` / `lose_progress` | `keep_progress` | Whether switching a base to another topic keeps the work done on the old one (with `lose_progress` it is lost unless another base is still working on it). |
| `score_by_level` | list of numbers | none | App 0.22.50: the score a finished topic earns, by its `level` (a level past the list takes the last). `interceptor`: `[250, 250, 500, 750]` (**verified** +250 / +500 / +750 for Levels 1 – 3; Level 0 taking 250 is *derived*). `default`: `[100, 200, 300]`. |
| `notes_limit` | fraction | 90 % | App 0.22.74: the most of a topic that a story's `advance(topic, share)` can give; the rest has to be researched. |

#### Several topics at once: `topics`

*App 0.22.150.*

```yaml
research_model: {rate: 6 + module_count(laboratory) * 12, links: research, topics: 5}
```

Each topic in hand has one or more of the base's working laboratories (the modules of the group `links`) and gets that share of
the base's `rate`. The base does as much in all as with one topic. A base with two laboratories can have two topics.

- A new topic takes a laboratory from the one with the most. When each has only one, the player has to stop a topic first. With
  one laboratory the new topic replaces the old one, as with `topics: 1`.
- No laboratory stands idle while there is a topic: one that is built, repaired or set free goes to the topic with the fewest.
  When laboratories are wrecked, the topics lowest in the list may have to wait.
- With `switching: lose_progress` only a topic that is replaced loses its progress.

The research screen shows and shares them with [`stations: {rows: topics}`](screens.md#the-research-screen-app-02281). A save keeps
the number of each topic's laboratories; an older save's one topic gets them all.

#### A second topic: `slots`

*App 0.22.137.* Beside the laboratories a base can have rooms for one kind of topic:

```yaml
research_model:
  slots:
    interrogation: {name: Interrogation, requires: research(mind_scanner), rate: 6 + module_count(mind_scanner) * 12}
research:
  question_pilot: {slot: interrogation, …}
```

While `requires` holds, topics with that `slot` are studied there, at the slot's own `rate`, and the laboratories go on with
theirs. Until then they take the laboratories like any other topic. The research screen's value `slot_1` (`slot_2`, …) shows a
slot's name and what is in hand there. A name too long
for the widget's `rect` is cut off with dots.

Topics can also be pure story. `default` has eight that a prisoner's answer leads to (app 0.22.149): `hidden: yes`, opened by
`discover(<topic>)` in the question's `do:` or in one answer of an `intelligence` table, with no `unlocks` and a `level` whose
`score_by_level` is 0. They cost laboratory time and give a page in the Archive.

A topic finishes when its work reaches `size`; every base working on it stops, a message
says so, and its `score_by_level` score is added to the month's.

`goodies: {<id>: …}` (app 0.22.25) — salvage chances for raids' `salvage_items`.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `chances` | list of numbers | none | Per cent by difficulty level, easiest first; a level past the list takes the last. |
| `beginner` … `superhuman` | number | none | The same as the original's keys, read through inheritance: `interceptor` inherits `original:GameSettings.ini/BeamGoodies`, `MissileGoodies`, `FreighterGoodies` and `AlienCorpseGoodies` (**verified** tables, `unknowns-2026-11.md` §11.2). |

`interceptor` (app 0.22.27, `unknowns-2026-11.md` §15, **verified** unless marked) follows the exe's
table at 0x66f768: eleven special topics need an item — the five corpses, the three torpedoes (the
launcher or its torpedoes) and the Phase, Plasma and Psi beams. The others open on an event: the
saucer examinations on `captured(wraith | spectre | phantasm)`, Shade on `captured(shade)`, the
probes by the probe's type (`kind(sensor_probe | intel_jammer_probe | comm_jammer_probe)`; of the
original's seven types the other four give nothing; the `alien_probe` raid's `kinds` stand for
them, one per contact, all as likely: *derived*),
the Doomsday pieces on `won(doomsday_convoy#1 | #2 | #3)` (the n-th convoy carrying piece n:
*derived*), and since app 0.22.89 the mines on `destroyed(<mine class>)` (**verified**, `0x4d9141`; no
battle of the pack has beam mines yet, so that topic stays closed). Poltergeist, and the Drone behind it,
are `hidden`: nothing in the original's normal play opens them (*derived* by elimination). Topics 74 and 75 are not in this pack's tree.

#### Salvage as the key to a topic

*App 0.22.119.* A topic that needs a find has two ways to ask for it:

- `requires: research(saucer_hulls) and salvaged(hum_engine)`: open for good once the first one is brought home. The
  player may sell it. The campaign says *New research possible* when the find opens the topic. `default` does this.
- `requires_item: hum_engine`: open only while one is in store, as in the original.

Give every such item an entry in `salvage_fits` for a class that the player meets early enough, or the topic is a dead end.

`salvage_fits: {<ship class>: [{item, goodies}]}` (app 0.22.27) — what a destroyed enemy of that
class may yield: after a **won** battle each enemy destroyed (reported by the battle as
`destroyed(<class>)`) rolls each item of its class with the goodies chance, into the home base
of the first craft in the battle. `interceptor`: the special topics' weapons each alien class
carries (§15.2, **verified** fits; tech levels are not modelled, so each class lists every such
weapon it carries at any level: *derived*).

### `items` and `hulls`

`items: {<id>: …}` — equipment, ammunition and goods.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `name` | text | the id | Display name. |
| `kind` | id | `goods` | `beam`, `launcher`, `missile`, `armor`, `shield`, `engine`, `sensor`, `special`, `probe`, `mine` or `goods`; matched against hull `slots`. |
| `cost` | number | 0 | Purchase price; 0 = cannot be bought. |
| `sell_price` | number | 0 | What one fetches on the market; with [`trade.selling`](#making-to-sell) the middle of what it fetches. |
| `sell_floor` | fraction | none | App 0.22.119, with `trade.selling`: it never fetches less than this share of the **most** that making one can cost (its `labour`, and every part bought when it is scarcest). `105%` keeps a product worth making whatever the market does. |
| `sold` | list of actions | none | App 0.22.150: what follows each one the player sells: `relation(vulcan, -6)`, `intel(<table>)` for a message now and then. Such an item is not sold with the rest when a base is given up. `default`: prisoners. |
| `prod_time` | number | 0 | Work units to manufacture one; 0 = bought only. |
| `components` | mapping resource or component: amount | none | App 0.22.100, with [logistics](#logistics): what one is made from, as for [hulls](#made-from-parts). |
| `labour` | number | 0 | App 0.22.100, with `components`: the money for the work on one. |
| `size` | number | 1 | Storage space: what one takes of a base's store at a base type with hub [`storage`](#base_modules-and-base_types) (app 0.16.10; since 0.16.15 the base type decides). |
| `rounds` | number | 1 | Missiles: the rounds one missile slot holds; fitting a slot takes this many from the store (app 0.7.2). `interceptor` (app 0.22.19): each `*Launcher`'s `Rounds` — X-Winder 5, Permeator 3, Sidestep 4, Fusion 2, Elerium 4, Enveloping 3, Parallax 3, Passive Cloaking 2, Doppelganger 1, Nova 1 (**verified**). |
| `protection` | number | 0 | A `shield`: shield points per facing; an `armor`: armour points (app 0.15.0). An item that inherits the original's equipment and sets none takes the original's `Special` (shields) or `HitPoints` (armour) — *derived*. In battle a craft flies with the **strongest** fitted shield and the **sum** of its fitted armour, in place of its class's `shields` / `armor`; with none fitted it keeps the class's own (which `fitted:` on the [ship class](reference.md#ships-and-objects) may supply). |
| `thrust` | number | 0 | App 0.22.89: an engine's thrust in battle, kN, when fitted (also read from the original engines' `Special`). 0: the ship class's own. |
| `mass` | number | 0 | App 0.22.50: mass it adds to a craft when fitted (a missile's per round), for [`speed_by_mass`](#shipments-and-speed_by_mass). `interceptor`: shields 250 (**verified**), armour 150 / 300 / 450 (*derived*). |
| `strategic_factor` | number | 1 | App 0.22.50: a fitted engine's factor on the craft's map speed (the best one counts). `interceptor`: Engine Type 2 × 1.15, Type 3 × 1.4 (**verified**). |
| `endurance` | time | none | App 0.22.80: an engine: how long a craft flies with it, instead of [`launch.endurance`](#launch) (the longest counts). `interceptor`: Engine Type 2 36 h, Type 3 48 h (**verified**). |
| `range` | number | none | App 0.22.114: an engine: how many systems from its base a craft reaches with it, instead of [`launch.range`](#launch) (the farthest counts). The default campaign uses `endurance` instead since app 0.22.115 (cosmium motor 26 h, hum drive 38 h). |
| `off_lanes` | bool | no | App 0.22.116: an engine: a craft with it flies straight, without lanes. A squadron does so only when every craft in it can. |
| `shows` | name | none | App 0.22.146: the 3D model the hangar shows in a socket that carries the item: a model set (`modelsets:`) or a ship or object class. It goes before the picture of the item's kind in the list's [`slot_icons`](screens.md#widget-keys); a picture there for the item's own id goes before both. |
| `speed` | fraction | 0 | App 0.22.120: an engine: in battle a craft with it has this much more top speed, acceleration and thrust (`50%`). |
| `sensors` | number | 0 | App 0.22.80: how far a craft under way sees with it, map units, instead of [`launch.sensors`](#launch) (the farthest counts). `interceptor`: targeting systems 2 and 3 see 2,000 and 3,000 (**verified**). |
| `requires` | condition | none | Available only while this holds (as well as any topic that unlocks it). |
| `tech_required`, `tech_required2` | numbers | none | The original's numeric tech ids, read through inheritance; with a [`tech_ids`](#tech_ids) table and no `requires`, they become the prerequisite (app 0.8.0). Also on hulls and modules. |

`hulls: {<id>: …}` — the strategy side of a ship class. **The id must be a ship class's id**
(`hulls.comet` is `ships.comet`); another id is a load error.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `cost` | number | 0 | Purchase price. |
| `prod_time` | number | 0 | Work units to manufacture one. |
| `upkeep` | number | 0 | Per month, per craft (also read from the original's `maint_cost` through inheritance). |
| `speed` | number | 1000 | Map units per hour on the star map. |
| `range` | number | none | App 0.22.114: how many systems from its base it reaches by itself, if more than [`launch.range`](#launch). For craft without an engine slot, such as a rescue transport. |
| `endurance` | time | none | App 0.22.115: how long this hull flies, if more than [`launch.endurance`](#launch). For craft without an engine slot, such as a rescue transport. |
| `mass` | number | 0 | App 0.22.50: with [`speed_by_mass`](#shipments-and-speed_by_mass), the hull's base mass sets its map speed instead of `speed`. `interceptor`: 6,700 / 12,700 / 22,700 (**verified**). |
| `slots` | mapping kind: count | none | Equipment slots: `{beam: 2, missile: 2, shield: 1, armor: 1}` (also read from the original's mount counts through inheritance). `beam`, `missile`, `shield` and `armor` slots change the craft in battle; other kinds are filled but have no effect yet. The `interceptor` hulls have one `shield` and one `armor` slot (app 0.15.0, *derived*). |
| `requires` | condition | none | Available only while this holds. |
| `components` | mapping resource or component: amount | none | With [logistics](#logistics): what a main base builds one from (app 0.9.0; resources too since 0.22.100). See [below](#made-from-parts). |
| `labour` | number | 0 | App 0.22.100, with `components`: the money for the work on one. |

#### Made from parts

An item or hull with `components` is not paid for with its `cost` when it is made (that stays its price on
the market). Each unit waits until its parts are at the base and there is money for its `labour`; then the parts are used and
the labour paid. What is missing is ordered from the player's mines (resources) and manufacturing centers
(components): since app 0.22.101 for all the units of all the base's jobs, each job's next unit first, in
orders of at most an eighth of the supplier's `storage`. An item in the base's store with the **same id** as a resource counts as that resource: salvaged `cosmium`
is cosmium to build with. `labour: 0` makes a product of materials alone:

```yaml
items:
  sky_eye: {name: Sky-Eye probe, kind: probe, cost: 45000, prod_time: 250, components: {iron: 4, cosmium: 1}}
hulls:
  comet: {cost: 450000, prod_time: 6000, labour: 90000, components: {hull_plating: 8, rocket_motor: 2, ray_emitter: 2}}
```

The works screen lists the labour and the time at the current base's workshops; the parts, with what the base
has of each, are in the selected row's text. Without `logistics` both keys do nothing and making costs `cost`.

App 0.22.81 adds keys to `hulls` for the screens. The default pack uses none of them, so these
examples are made up:

```yaml
hulls:
  comet:
    name: Comet mk II
    sockets: {weapons: [none, beam 1, missile 1, none, beam 2]}
    standard: {beam: [blaster, blaster]}
```

| Key | Default | Meaning |
|---|---|---|
| `name` | the id as words | What the screens call the hull (text or `@key`). |
| `sockets` | none | Layouts for a list's sockets ([`socket_layout`](screens.md#trade-crew-and-fitting-screens-app-02281)): per socket `none` or `<slot kind> <number>`, numbered from 1. |
| `standard` | none | Per slot kind, the items shown while nothing of that kind is fitted. They are only shown, not stored. |
| `factory` | none | App 0.22.89: what a new ship comes with. Per slot kind, one number for each hard point: 1 the best of [`factory_fit`](#factory_fit) that is available when the ship is delivered, 2 the next best, 0 nothing. With fewer items available than asked for, the plainest is taken. |

### `factory_fit`

`factory_fit: {<slot kind>: [<item>, …]}` (app 0.22.89) — the equipment new ships are fitted with, **best
first**. Together with a hull's `factory` it keeps a ship from bringing weapons that nobody has
researched yet:

```yaml
factory_fit:
  beam: [disintegrator, ion_ray, heat_ray, blaster]
hulls:
  meteor: {slots: {beam: 4}, factory: {beam: [1, 1, 2, 2]}}
```

A Meteor delivered after *Heat rays* has two heat rays and two blasters; before it, four blasters.

- An item counts as available when its `requires` holds and the topic that `unlocks` it is known.
- **The last item of each list is the basic issue**: a ship with `factory` for that kind carries it, for
  nothing, while nothing of the kind is fitted. Name one that needs no research.
- What the works fitted belongs to the ship: taken out, it goes into the base's store.
- A kind that a hull's `factory` leaves out keeps the ship class's own weapons, as before.
- An unknown item, an item of another kind, or more numbers than hard points is a load error.

`interceptor` follows the original (**verified**, `0x409e42`): the best equipment researched, and on the
inner mounts the next best. There the Firestar needs *Tri-Titanium Construction* and the Avenger *Alien
Hull Alloys* (**verified**, `0x5685dc`); the INI's own `TechRequired` of a hull is never used.

### `base_modules` and `base_types`

`base_modules: {<id>: …}` — what a base is built from.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `name` | text | the id | Display name. |
| `group` | id | the id | Its limits group (`research`, `hangar`, `sensor`, …): a base type's `limits` cap modules per group. |
| `cost` | number | 0 | Build price, paid when ordered. |
| `upgrades` | module id | none | App 0.22.105: the module this one can be made from. At a base with a working one, ordering this turns that one into it: no free place or group limit is needed, and the old module works until the new one is ready. Without one it is built from nothing at the full `cost`. |
| `upgrade_cost` | number | `cost` less the other's `cost` | The price of the upgrade. |
| `upgrade_time` | time | `build_time` | How long the upgrade takes. |
| `build_time` | time | 72 h | Time to build; the module works from then on. With `economy.module_time: days`, a module without `build_time` takes its `prod_time` (the original's key) in days (app 0.8.0). |
| `maintenance` | number | 0 | Per month. |
| `effects` | mapping name: number | none | Campaign quantities it adds while working: `research_rate`, `production_rate`, `sensor_range`, `hangar` (craft housed), `quarters` (pilots housed), `storage` (store capacity, in item `size`s), `defence` (points), `income`. |
| `requires` | condition | none | Available only while this holds. |
| `on_destroyed` | list of `craft`, `pilots`, `stock` | none | What is lost with it when a raid wrecks it (app 0.19.0; [Wrecks and repair](#wrecks-and-repair)). Another word is a load error. |

As built, the engine reads `production_rate` (manufacturing), `sensor_range` (detection and
revealing hidden systems) and `hangar` (craft a base houses). `research_rate` is a number the
`research_model.rate` expression may use through `module_count`. Since app 0.16.10:

- **`quarters`**: the pilots the player can keep — every base type's `quarters` plus every
  working `quarters` module, all bases together. Hiring is refused at the limit (*no quarters:
  room for n pilots*). A campaign that gives no quarters anywhere has no limit.
- **`storage`**: a base's store capacity, counted in item `size`s — its base type's hub
  `storage` plus its working `storage` modules. Since app 0.16.15 only a base type with hub
  `storage` above 0 has a limit; at any other base there is none, and its `storage` modules add
  nothing. (In 0.16.10 – 0.16.14 one `storage` module anywhere in the campaign limited every
  base, so an `interceptor` base without a `cargo` module could buy nothing.) What the limit
  does is under [Storage](#storage) below.
- **`defence`**: each point of a base's working modules' defence turns away 15 %
  ([`economy.defence_point`](#flags-and-economy)) of unopposed
  raids on that base on its own — 1 − 0.85^points in all (two points: 28 %, four: 48 %). A raid
  turned away is reported and destroys nothing.
- **`income`** stays a tag: an `incomes:` formula counts the modules with `module_count`.

**Upgrades** (app 0.22.105). The default campaign's deep radar is one:

```yaml
radar:      {name: Radar dish, group: sensor, cost: 150000, …}
deep_radar: {name: Deep radar array, group: sensor, upgrades: radar, cost: 550000, …}   # 400,000 on top of a radar
```

A module wrecked while it is being upgraded loses the work; repair it and order the upgrade again.

**Dismantling** (app 0.16.10): any module of a base can be dismantled from the Build list; it is
removed at once and `economy.dismantle` of its `cost` (50 %) is refunded. Since app 0.16.15 a
`hangar` or `quarters` module is refused when the craft or pilots it houses would have nowhere to
go (*… houses craft that would have nowhere to go*), and since app 0.19.0 a `storage` module
whose stock would have nowhere to go (*… holds stock that would have nowhere to go*). A wrecked
module is cleared for nothing; a module still building, or a wreck, houses nothing, so it is
never refused. A whole base can be dismantled too ([below](#dismantling-a-whole-base)).

`base_types: {<id>: …}` — kinds of base.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `name` | text | the id | Display name. |
| `cost` | number | 0 | Build price. |
| `build_time` | time | 168 h | Time to build the hub and its template modules; the base is under construction until then. |
| `max_bases` | number | 8 | The most bases of this type. |
| `limits` | mapping group: count | none | The most modules of each group. |
| `template` | ids | none | Modules a new base comes with. An entry names a module, or (app 0.19.0) a module **group**: then the best module of that group available when the base is ordered — the costliest whose `requires` holds, the later one in the file on a tie — and nothing while none is. A starting base's template is taken at the start, with the start's research known. |
| `sensor_range` | number | 0 | The hub's own sensor range, map units (modules add to it). `interceptor`: 0 since app 0.22.24 — the original's base sees only through its sensor module: SensorType1 – 3 scan 2,000 / 4,000 / 6,000 map units (⅓, ⅔, 1 ly; **verified**, strategy README §3.2). |
| `hangar`, `quarters` | number | 0 | Craft and pilots the hub alone houses. The default Guard base houses 6 pilots (4 before app 0.16.15, which the opening crew filled), besides the crew quarters in its `template` (app 0.22.135). A save from before is given, once, the `quarters` and `storage` modules of the template that a base with room of its own has none of. |
| `storage` | number | 0 | The hub's store capacity in item `size`s (app 0.16.15). 0: no store limit at bases of this type; above 0, its `storage` modules add to it. |
| `placement` | condition | none (anywhere) | Where a base of this type may be built: a condition over the candidate `system` (app 0.19.0; [below](#where-a-base-or-facility-may-be-built)). `base_distance(system) <= 3500` is "within 3500 map units of one of your bases". |
| `price_share`, `hub_cost` | number | 0, 0 | App 0.22.50 (RQ-S-08): when `price_share` is above 0, a new base costs `price_share` × (`hub_cost` + its `template`'s modules as they would be chosen now), in place of `cost`. `interceptor`: 0.75 and 1,500,000 (**verified**, README §3.1). |
| `hull` | number | 0 | App 0.22.50: the hub's hull points (0: none). An unopposed strike takes `strike_damage`; `repair` mends them. `interceptor`: 6,000, the station chart's HP1 (**verified**); `default`: 4,000. |
| `repair` | `{per_minute, min_step, boost}` | none | App 0.22.50 (RQ-S-16): `per_minute` hull points a game minute, at least `min_step` a step (an hour at most), times each `boost: {<module>: factor}` while one works. `interceptor`: 2, 5, Advanced Damage Control × 2 (**verified**, README §3.2). |
| `strike_damage` | number | 0 | App 0.22.50: hull points an unopposed strike takes (`interceptor`: 1,500, *derived*). |

!!! warning "Breaking change in app 0.19.0: `max_distance` is gone"
    `base_types.<id>.max_distance` was removed in app 0.19.0; `placement:` replaces it. A mod
    that still sets `max_distance: 3500` gets *`base_types.<id>.max_distance: unknown key`* when
    the content loads and from `--check`, and the value is ignored — its bases may then be built
    **anywhere**. Write
    `placement: base_distance(system) <= 3500` instead (`max_distance: 0`, "anywhere", needs no
    `placement:`).

Both campaigns' base types since app 0.19.0:

```yaml
base_modules:
  supply_depot: {name: Supply depot, group: storage, cost: 150000, build_time: 7d, maintenance: 3000,
                 effects: {storage: 150}, on_destroyed: [stock]}

base_types:
  guard_base:                                   # the default campaign
    storage: 120                                # the hub's store, in item sizes
    limits: {…, storage: 2}                     # at most two supply depots
    # sensor: a group — the deep radar once known
    template: [hangar, sensor, laboratory, quarters, supply_depot, ray_battery]
```

The default campaign limits its bases to radar range on the map instead (`base_in_radar`, app 0.22.154).
The `interceptor` base type sets `placement: base_distance(system) <= 9000` (1.5 light years)
and `template: [beam_defense_laser, beam_defense_laser, downlink, shield, sensor]` — the best
downlink, shield and sensor available (*derived* from the guide). It sets no hub `storage`, so
its `cargo` modules limit nothing: the original hub's own cargo room is unknown.

### Capital ships, `colony_ships` and `prisoners`

App 0.22.77: a base type with a `capital:` block is a ship, `colony_ships:` sends settlers and
`prisoners:` says what becomes of people the enemy takes. A hull with `transport: yes` carries
them home. See [Capital ships, colony ships and prisoners](capital-ships.md).

`hulks:` (app 0.22.170) keeps a capital ship that was shot helpless on the map, to be fetched: see
[Ships adrift](capital-ships.md#ships-adrift).

#### Grapplers { #grapplers }

App 0.22.166: a hull with `grappler: yes` is a tug. It takes a hangar bay, has its own crew, and is never the player's craft. In the launch dialog it is
chosen besides the fighters, up to `launch.max_grapplers`, and it does not fly without one. In the battle it waits until an enemy is
disabled ([Recovery](missions.md#recovery)). Its ship class needs a tractor beam, a hyperdrive and a behaviour with `do: tow`:

```yaml
hulls:
  guard_grappler: {cost: 600000, speed: 800, grappler: yes}
```

One that is lost in the battle is gone; damage to one that comes home is repaired like any other craft's.

### `raids`

`raids: {<id>: …}` — enemy flights the campaign launches now and then. Meeting one is a battle.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `name` | text | the id | Shown on the map and in messages. |
| `mission` | id | *required* | The mission flown when it is intercepted (`missions.<id>`; unknown = load error). |
| `en_route` | id | none | App 0.22.113: with [`pursuit`](#pursuit), the mission flown when it is met **on its way**; `mission` is then the battle at its target. The raid makes for that target instead of stopping for whoever meets it. Unknown = load error. `default`: `intercept_raiders`, `intercept_robots`, `pocket_ambush`. |
| `faction` | id | *required* | Who flies it (`factions.<id>`; unknown = load error). |
| `every` | time | 72 h | Time between rolls. |
| `chance` | fraction | 50 % | Chance per roll that a raid launches (`45%`). |
| `requires` | condition | none | Rolled only while this holds (`day >= 10`). |
| `target` | `base` / `system` | `base` | What it heads for: one of the player's bases, or any system. |
| `speed` | number | 600 | Map units per hour. |
| `kinds` | list of ids | none | App 0.22.50: what a launch of this raid may be (`interceptor`'s `alien_probe`: the original's seven probe types); one is picked per contact and a **won** battle reports it as the event `kind(<kind>)` for research's `unlock_on`. Every kind is as likely. |
| `salvage_items` | list of `{item, goodies}` | none | App 0.22.25: artefacts a **won** battle with this raid may recover besides the destroyed ships' `salvage_fits` (`interceptor`: the alien corpses, which raid yields which race *derived*): each is rolled once with its [`goodies`](#research-and-research_model) table's chance at the campaign's difficulty and goes to the home base of the first craft in the battle (base 0 if none), opening the topics whose `requires_item` it is. Unknown item or table: load error. |
| `react_on_detect` | fraction (`per_level`) | 0 | App 0.22.50: once a base's sensors see the contact, with this chance it turns on that base — it heads for it (along the lanes on a lane map) and strikes it if not stopped. A plan's shipment keeps its course. `interceptor`: alien raids `{per_level: [25%, 35%, 45%, 55%, 65%]}` (the original's 25 + 10 × level %, **verified**; that it re-tasks against the detector is *derived*). |
| `strikes` | bool | yes | It attacks what it reaches unopposed. No: a courier or a supply run, which just gets through (app 0.22.70). |
| `stays` | time | none | It does not fly: it is at one system without a base of the player's for this long, then gone (app 0.22.70). |
| `at`, `from` | ids | none | App 0.22.116: the system it stays at or flies to, and the one it sets out from. App 0.22.148: `at` may be a facility type (one of the systems that have one; while there is none the raid does not come), `from` a faction or company (one of its places). |
| `jumps` | number | none | App 0.22.148: on a lane map, it sets out this many lanes from its target, drawn from the stars that far away; from the farthest there is if none is. Not used with `from`. |
| `after` | `{lost, won, rest}` | none | App 0.22.148: whether it comes again once it was here: after a defeat or when it was missed (`lost`: `again`, `never`), after a victory (`won`: `never`, `again`), and no sooner than `rest` (`3d`). Without this key it comes whenever its time is. |
| `ambush` | mission | that of `logistics` | App 0.22.126: the battle once it is attacking a convoy, a survey ship or a research ship. |
| `capital` | bool | no | App 0.22.126: there is a capital ship in it: the map calls it a *strike force*, not a squadron. |
| `fires` | event | none | App 0.22.126: the [event](story.md#events) that happens when it arrives; it then leaves the map. Nobody can intercept it. `default`: the carrier that opens chapter 2. |
| `known` | bool | no | App 0.22.116: the player knows of it at once, wherever it is. |
| `must_fly` | bool | no | App 0.22.132: the battle can only be flown. The order to let the craft fight it out is not offered, so a place of the story cannot be settled by a roll of the dice. |
| `transport` | bool | no | App 0.22.116: craft sent there take a free transport along, as on a [rescue](capital-ships.md); without one they cannot go. |
| `jams` | `{radius, share, links}` | none | App 0.22.85: while the contact is within `radius` map units of a base, the base loses `share` (default all) of its research rate, seen or not. Several do not add up: the strongest counts. With `stays`, it appears at a system from which it reaches a base, else (app 0.22.87) in open space near one. The research screen's `alarm` frames show while any base is jammed. `default`: the Dominion static buoy, 2,800 units, 50%. App 0.22.87: `links: 1` cuts off that many downlinks of one base in reach instead (modules of the group `research_model.links`), the first still free; each further contact takes the next. |

On a free-travel map a launched raid appears well outside the map, in a random direction, and
flies straight for its target; on a lane map it enters at a system and follows the lanes
([Travel](#travel)). See [Raids and battles](#raids-and-battles).

### `veiled`

*App 0.22.126, optional.* A faction that is a secret when the campaign begins. Until the flag `until` is set, none of its raids, plans or transfers
happen; whoever it would have sent at a mine or a convoy, the raid `meanwhile` is sent instead.

```yaml
# resources/default/strategy/raids.yaml
veiled: {faction: dominion, until: dominion_returned, meanwhile: comet_raiders}
```

A game saved before the campaign had this rule goes on with the faction known.

### `incomes` and `expenses`

`incomes: {<id>: {name, every, amount}}` and `expenses: {<id>: {name, every, amount}}` — an
amount (an expression) added or taken every period (`every`, default 30 days). Each payment is a line in the message log.
Module `maintenance`, hull `upkeep` and pilot `salary` are charged monthly on their own; use
`expenses` for anything else.

App 0.22.161: either may have a `when:` condition and is then only paid while it holds: `when: flag(gateway_fallen)`.

### `shipments` and `speed_by_mass`

`shipments: {capacity, speed, unload, refuel}` (app 0.22.33, RQ-S-19/21) — purchases and finished
manufacture are carried from the [outposts](#outposts) by their freighters instead of arriving
after `economy.delivery`. They queue at the outposts; an idle freighter (one per outpost) loads
them **in order** into `capacity` units (default 100) — a hull fills the freighter and only an
empty one; an item takes `size` × count units and a stack that does not fit is split, the rest
waiting for the next trip — all bound for the first one's base. It flies there at `speed` map
units an hour (default 135), takes `unload` (30 min) to unload and `refuel` (1 h) to refuel, and
flies home. A ship arriving at a base with no free hangar bay is sent back and its price
refunded. A hired pilot (app 0.22.41) is a shipment too: one cargo unit, "on the way" until a
freighter lands them at the first base, lost with a lost delivery. `interceptor` follows the original (unknowns §2.1 – §2.2, **verified**; the freighter's
0.0375 units a second is its 157,000 mass); the return trip home and taking the idle freighter
nearest the base first are *derived*. Hired pilots and transfers between bases are not shipped
yet. `default`: 300 units an hour, an hour to unload and two to refuel.

`speed_by_mass: [[mass bound, map units a second], …]` (app 0.22.33, RQ-S-22) — a craft whose hull
has a `mass` moves at the speed of the first band its mass (the hull's plus its fitted items')
does not pass, × 3600 an hour, × its fitted engines' best `strategic_factor`. `interceptor`: the
original's seven bands, 0.1875 … 0.0375 (**verified**, unknowns §2.3), and raids' speeds set from
their fleets' slowest ship × 0.85 (the original's random 0.75 – 0.95: *derived*).

### `manufacture`

`manufacture: {per_outpost, per_opp, exclusive}` (app 0.22.29, RQ-S-09) — production by the
[outposts](#outposts)' technicians instead of the bases' `production_rate`: the capacity is
`per_outpost` + `per_opp` × its OPPs technicians for each outpost (default 10 and 10), and a job
gains one work unit per technician-hour, so an item's `prod_time` is in technician-hours. The
capacity is one pool taken in queue order across the bases (the first base's first job first);
what a base leaves over goes on to the next. `interceptor` has it (README §2.5, **verified**: two
outposts with two OPPs are 60 technicians, and a 500-hour item takes 8.3 hours); how
the jobs share it is set by [`production_priorities`](#production_priorities). `default`
keeps its workshops.

`exclusive: true` (app 0.22.90; default `false`) — items and hulls with a `prod_time` are **only made,
never bought**: the market does not list them, and the works list shows their size and price
instead of the cost to make one and the time it takes. `interceptor` has it (**verified**: its Purchase list holds what has `ProdTime` 0, its
Manufacture list the rest). Without it such goods can be had either way, as in `default`.

### `tempo`

*App 0.22.115.* Without this section every raid has dice of its own (`every`, `chance`), and with many kinds of raid there
is trouble every day. With it the enemy plans whole months:

```yaml
tempo:
  months: [3, 4, 5, 6, 6, 7, 8]   # operations in the first month, the second, ...; the last number stays
  first: 5d                        # peace at the start
  gap: 3d                          # peace after anything that calls the fighters out
  climax: {chance: 70%, days: [23, 28], raids: [saucer_raid, colony_raid, robot_raid]}
```

| Key | Default | Meaning |
|---|---|---|
| `months` | 4 | Operations a month, spread over it. More as the enemy gets angrier (`aggression`). |
| `gap`, `first` | 2 d, none | Quiet times. Ambushes, strikes on facilities, hired pirates and side missions keep them too; story chapters and [visitors](#visitors) do not. |
| `climax` | none | A great attack that may end a month: `chance`, the `days` of the month it falls between, and the `raids` it is drawn from. |

What an operation is, is drawn when its day comes: a raid whose `requires` holds, by its `chance` as a **weight**, never the
same twice running. `every` is not used. A raid with `chance: 0%` is never drawn. The idea follows the first X-COM game,
which plans its alien missions by the month and adds a terror mission
([OpenXcom's description](https://temp.ufopaedia.org/Alien_Missions_in_Enemy_Unknown_(OpenXcom))).

### `escalation`

*App 0.22.158.* Enemies that keep up with the player. Each faction named here has a **rating**, a number from 0 up, and the ship
classes say what is flown at which rating: [`better:`](reference.md#better-craft) for other craft, [`fits:`](reference.md#fits) with
`rating:` for other equipment. Without the section nothing changes.

```yaml
escalation:
  raiders:
    months: {each: 0.4, most: 3}
    chapters: {each: 0.4, most: 3}
    topics: {heat_rays: 1.5, ion_rays: 1, force_fields: 1, thunderbolt_design: 1.5}
    topics_most: 8
    scale: {per_level: [0.8, 1, 1.15, 1.3]}
    easy: {hull: 80%, odds: 85%, win: 1, lose: 1.5, least: -2, most: 3, fades: 1}
    more: {from: 3, each: 0.25, most: 1}
    most: 12
```

| Key | Default | Meaning |
|---|---|---|
| `start` | 0 | What it has from the first day. |
| `months` | none | Points for each month of the campaign, at the `most` so many. |
| `chapters` | none | The same for each step of the story's `arcs` that is behind the player. |
| `alien_tech` | none | The same for each of the rival's tech levels above the first (`strategist.economy`). |
| `topics` | none | Points for what the player has researched, topic by topic; `topics_most` limits their sum. |
| `scale` | 1 | Multiplies the sum of all these, for example by difficulty level. |
| `easy` | see below | How the last battles with it went. Added after `scale`. |
| `more` | none | Reinforcements: up to rating `from` (0) nobody; then `each` craft for a point, at the `most` so many (1), in the largest band of a battle whose classes have `better:`. A fraction is the chance of one more. |
| `keeps` | 0 % | App 0.22.162: the share of its pilots who keep their usual craft at any rating. Where the chances in `better:` come to more than the rest, the better craft share that much between them. `default`: 30 % for the pirates. |
| `most` | 12 | The highest rating. |

`easy`: a victory in which no craft was lost and the squadron kept at least `hull` (80 %) of its hulls on average adds `win` (1). So
does one that was auto-resolved at odds of at least `odds` (80 %). A battle lost, or won at the price of a craft, takes off `lose` (1.5).
The sum stays between `least` (-2) and `most` (3) and goes back towards 0 by `fades` (0.5) a month. It is the only part that a save
keeps (`easy_wins`); all the rest is worked out from the campaign, so an old save has its rating at once.

**Worked example.** A Cadet in the third month has two months behind them (0.8 points), three steps of the story (1.2) and heat rays
(1.5): 3.5 × 0.8 = 2.8. Two easy victories make it 4.8. A hot-rod now turns into a Works rod with 20 % + 1.8 × 11 % = 40 %, and there is
nearly an even chance of one more pirate. If the next battle costs a craft, the rating is 3.3 and the Works rods are down to 23 %.

To try a rating without playing up to it: `--soak comet_band --soak-rating 6 --soak-wing 2 --soak-pilot lead`
([options](../user-guide/getting-started.md)).

### `ambushes`

*App 0.22.137.* Attacks on the player's craft between two stars, without any notice. Off without the key.

```yaml
ambushes:
  chance: 4%        # for each hour a squadron is under way
  gap: 4d           # none for so long after one
  clear: 350        # none so near to a star, in map units
  raids: [comet_ambush, saucer_ambush]
  title: Ambush!
  text: "{craft} has been fallen upon by {enemy} {place}."
```

| Key | Meaning |
|---|---|
| `chance`, `gap`, `clear` | How often, and where not. |
| `raids` | Who does it: one whose `requires` holds, with the raid's `mission`. Give such a raid `chance: 0%`, so that it never comes by itself. |
| `missile_use` | App 0.22.150: how many of their usual missiles wingmen fire in a flown ambush (100 %; `default`: 30 %). What they fire is missing at their target if [`craft_damage.rounds_spent`](#craft_damage-battles-one-after-another) says so. |
| `title`, `text` | The prompt. `{craft}`, `{enemy}` and `{place}` are filled in. |

Winners go on with their orders; the others turn for home. The attackers are gone afterwards either way.

### `craft_damage`: battles one after another

A squadron that wins an ambush flies on to the battle it was sent to. `craft_damage` says in what state:

```yaml
craft_damage: {persist: yes, repair_per_day: 25%, shields_recover: yes, parts: yes, rounds_spent: in_flight}
```

In `default` (app 0.22.150) the hull, armour and parts stay as they were, the missiles fired are gone and the shields recover.
Everything is repaired at home, a quarter of the whole a day (app 0.22.164; before, half), so a wreck takes four days, and the racks are filled there. The hangar and the launch list show the days left. Without the key craft are whole for every battle.

### `pursuit`

*App 0.22.113.* Raiders with a target run for it, and the battle over a place is fought at that place.
Without this section (`interceptor`) every meeting is a battle where it happens.

```yaml
pursuit: {catch: 25%, chase: 5%, pace: 105%, alarm: 1h, siege: 4h}
```

| Key | Type | Default | Meaning |
|---|---|---|---|
| `catch` | fraction | 25 % | The chance that the first meeting on the way is a battle. Otherwise the raiders break through. |
| `chase` | fraction | 5 % | After that, the chance per hour that craft within an hour's flight behind them catch them. |
| `pace` | fraction | 105 % | How fast they run then, as a multiple of the fastest craft behind them (at least 100 %; never slower than the raid's own `speed`). |
| `alarm` | time | 1 h | The player is warned, once, when they are this near their target (0: not). |
| `siege` | time | 4 h | How long raiders stay at a base before they strike it (0: they strike at once). |

It holds for raids with an `en_route` mission and for those sent after a facility, convoy, survey or colony ship
(`logistics.response`), which wear down their target as before instead of using `siege`. Visitors, `stays` raids and
plan shipments are not affected.

* **At the base.** Ready craft there take off at once, unless others are due in time to fight with them. Craft that
  come home during the siege cannot land: they have to fight. If that battle is lost or broken off, the raiders strike.
* **Survivors.** Raiders that outlive a lost or abandoned battle fly on. The next battle has exactly those craft, with
  the hull they have left (shields recover), in the mission's first enemy role; its other enemy roles stay empty and
  its waves do not come. A battle settled without being flown leaves them as they were.

### `production_priorities`

App 0.22.80. How the jobs of a queue share the workers. Without it the first job takes them all.

```yaml
production_priorities:
  levels: [{name: Low, share: 10%}, {name: Normal, share: 25%}, {name: High, share: 50%}, {name: Urgent, share: 100%}]
  start: Normal            # the level of a new job (default: the first)
  even_below: 4
```

Each job, first in the queue first, takes the share its level asks for, or what is left. A lone job takes all. A job
that cannot go on (no money, no parts, no room) takes none. The player changes a job's level on the production list.

| Key | Default | Meaning |
|---|---|---|
| `levels` | | `{name, share}`, least first. |
| `start` | the first | The level a new job starts at. |
| `even_below` | 0 | With fewer jobs than this, those at the starting level split what is left evenly. |
| `idle_rest` | no | That split as the original does it: two jobs get 50 % and 25 %, and the rest stand idle. |

With [`manufacture`](#manufacture) all the bases' queues count as one, base after base. The shares are the original's
(**verified**); the name *Low* is ours: the manual names only the other three.

### `launch`

The rules of craft under way.

```yaml
launch: {max_craft: 5, endurance: 24h, empty_speed: 75%, sensors: 1000, orders_need: comms}
```

| Key | Default | Meaning |
|---|---|---|
| `max_craft` | no limit | The most craft one mission takes. |
| `max_grapplers` | 3 | App 0.22.166: the most [grapplers](#grapplers) that go along besides. |
| `choose` | `ready` | The craft chosen when the launch dialog opens: all that are `ready`, or `none` (app 0.22.118). Launching with none chosen then brings a box (`words.none_chosen`). |
| `endurance` | no limit | App 0.22.80: how long a squadron flies out or patrols before it is sent home; its first craft to run dry decides. The way home burns nothing. |
| `round_trip` | no | App 0.22.115: `endurance` has to last for the way out **and** home. An order that would take longer is refused, with the hours it needs, and craft turn back while they still can. |
| `range` | anywhere | App 0.22.114: how many systems from its base a craft can be sent, counted along the lanes (`travel: lanes` only). A squadron goes no farther than its shortest-ranged craft, and gives up a contact that leads it more than one system past that. The default campaign: 3. |
| `empty_speed` | 75 % | App 0.22.80: the share of its speed it then has. |
| `sensors` | 0 | App 0.22.80: how far a craft under way sees, map units. |
| `orders_need` | none | App 0.22.80: the module group its home base needs working for orders in flight. Without it the craft go on with the orders they have. |

`interceptor` has the original's values (**verified**, unknowns §21).

### `outposts`

App 0.22.81: `outposts.owners` lists names; each system's outpost belongs to one. The map shows it as
`{owner}` and the monthly report sums payments by it. `original:<file>/<section>` entries are
expanded as in `names`. The default pack does not set it: an outpost's system name is used.

`outposts:` (app 0.22.26, RQ-S-04/05) — corporate outposts as campaign objects: they pay the
player, and how well funded they are follows how the player does against the aliens where they
are. Without the section there are none, and `incomes` pay as written. `interceptor` has them in
place of its old flat corporate income; `default` has a small set beside the Senate's stipend.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `exchange_rate` | number | 250 | Money per yield point. `exchange_rate_from: original:<file>/<key>` reads it from the difficulty level's section, as `start.money_from` does (`interceptor`: `GameSettings.ini/ExchangeRate`, 250 / 250 / 225 / 225 / 200). |
| `yield_table` | rows of numbers | none | An OPP's yield by its body class (row 1 – 3) and richness (column 0 – 4). `interceptor`: the exe's table at 0x65f860 (**verified**). |
| `start_funding`, `max_funding` | fraction | 0.75, 0.95 | A new outpost's funding, and its ceiling. |
| `min_age` | time | 638.4 h | An outpost pays only once this old (0.95 × 28 days). |
| `withdraw_below`, `withdraw_cost`, `withdraw_score` | number | 0.03, 1500, 1000 | Funding under `withdraw_below` makes the outpost withdraw: `withdraw_cost` is lost and `withdraw_score` taken from the player's score. |
| `evaluation.pool_weights` | `[w0, w1]` | `[0.1, 0.2]` | Weights of the player's and the aliens' month totals in each system's evaluation. |
| `evaluation.steps` | list of `[threshold, step]` | the original's | The first threshold ≥ the evaluation gives the step; funding moves by 1 … \|step\| percentage points at random, with the step's sign. |
| `growth` | `{per_level, max_per_month, max}` | none | After a month the player out-scored the aliens: `[min, max]` new outposts by difficulty level, at most `max_per_month` a month and `max` in all. |
| `start` | `[min, max]` | `[0, 0]` | Outposts at the start. |
| `min_opps`, `max_opps` | number | 1, 20 | OPPs per outpost at least and at most; between them, one per planet of its system. (`max_opps`: app 0.22.74.) |

Each month, before the report (strategy README §2.2 – §2.3, **verified**):

1. **Income.** Every outpost old enough pays round(`exchange_rate` × Σ its OPPs' yields ×
   funding). Three class-2, richness-2 OPPs at Veteran: 225 × 2,700 × 0.75 = 455,625.
2. **Evaluation.** With X and A the player's and the aliens' month totals (systems and pools), each
   system with outposts gets e = X[i] + X × w0 − (A[i] + A × w1), and its outposts' funding moves
   by the step, clamped to [0, `max_funding`].
3. **Withdrawal** of outposts under `withdraw_below`.
4. **Growth** when X > A: new outposts in the best-scoring systems (each picked once a month).
5. The month's system scores start again.

**Scores belong to systems** (RQ-S-06): a battle's score goes to the system nearest the contact
when an outpost is there, else to a pool; research and story scores go to the pool. A positive
score counts for the player, a negative one for the aliens (*derived*: the engine's score names
carry their side in their sign). The map marks a system with an outpost (`outpost_marker`, see
[Screens](screens.md#widget-keys)); the Outposts report lists them.

**Derived** (DEV-098): the starting outposts (`interceptor`: 3, in the systems nearest the base),
the OPPs' body classes and richness (random), where new outposts go among the candidates (best
score, then nearest a base), and the score sign convention. Mission scores by the original's
`MissionScores` are not read yet: which counter is which event needs the flight layer to report
kills by type.

### `alien_bases`

`alien_bases:` (app 0.22.34, RQ-S-23 – 26) — the rival owns **bases** and **outposts** on the map, kept
and saved with the campaign, as the original's alien strategist (unknowns §3, §12.1, **verified**).
Without the section its raids follow their own `every` / `chance` schedules.

* **Bases.** `start.bases` are founded at the start — variant **A** — at least `base_distance`
  from every player base; every later base is variant **B**. Only A bases queue ships (one every
  `queue.every`, up to `queue.max`), so only they send raids.
* **Expansion.** Every `expansion.every` (20 h) a B base is founded when there are fewer than
  `max_bases`, `min_gap` has passed since the last, and one of the original's triggers holds:
  3 × bases < outposts, bases − ⌊d / 2⌋ < player bases, or ⌊month / 8⌋ > bases. Every
  `refound.every` (5 d), with no base left, one is founded, a second with `second` +
  `second_per_level` × d, and with `grow` + `grow_per_level` × d the outposts grow.
* **Outposts.** `start.outposts` at the start (old enough to pay at once); every `outposts.every`
  (25 d) more within `outpost_range` of an alien base: before month 4 one with 50 %, later
  rand[0, min(⌊month / 8⌋, 3)), one whenever there are fewer than 2.
* **The raid planner.** It sends the raids named in `raids.base`, `raids.outpost` and `raids.opp`
  — their own schedules no longer roll. The next raid comes rand[from, to) days later by the
  `interval` row for the month (`[[below month, from, to], …]`); it goes at a random player base
  with the `base_chance` row's chance + `base_per_level` × d (the first `base` raid whose
  `requires` holds), else with `outpost_chance` at a corporate outpost or one of its platforms
  (`opp`, when a random one of 20 places holds one), else with `outpost_only_chance` at an
  outpost; the richest outpost with `richest` + `richest_per_level` × d, else a random one. The
  nearest A base with `min_queued` ships queued sends it, from its own system, and the ships leave
  the queue; with none, no raid.
* **Sizes and escorts** (app 0.22.41). `raids.sizes: {<kind>: [[from, to), ...]}` gives a raid's ships
  by target kind (`base`, `outpost`, `opp`, `freighter`) and difficulty level, capped by the ships
  queued (all of them leave the queue; without a table it takes `min_queued`). `raids.escorts`
  (`[{class, tech, after_month, kinds, chance, per_level}, ...]`): the first rule whose alien tech
  level, month and target kind apply and whose roll wins adds one ship of `class`. The battle
  uses them: its mission's first enemy role flies that many, the escort joins.
* **Harassment** (RQ-S-23). Every `harass.every` + `every_per_level` × d hours each freighter in
  flight within `outpost_radius` of an alien outpost is attacked with `chance` +
  `chance_per_level` × d, else within `base_radius` of an alien base with `base_chance` +
  `base_chance_per_level` × d. Since app 0.22.45 the raid (`raids.freighter`) comes from the A base
  nearest the freighter with `min_queued` ships queued — none, no raid — and takes `sizes.freighter`
  ships from that queue. It tracks the freighter; within `meet` (600) they fight: the hourly
  simulation of the freighter (class `harass.freighter`) against the raid, which the player can
  join, unless the player's craft intercept the raid first. The cargo is lost only if the freighter
  is destroyed; if it survives it flies on; if it lands before the raid reaches it, the raid turns
  back. Without `raids.freighter` the cargo is lost at once.
* **Attacks on the rival** (app 0.22.44). `assault: {base, outpost}` names the raids whose missions
  the player flies against an alien base or outpost (`Campaign::assault`, from the map): a contact
  sits at the place and the chosen craft intercept it as any contact (fly it or auto-resolve it);
  a won battle removes the place — an outpost's technicians with it, so the plans' piece work
  (updated every `piece_every`, 20 h; a key since app 0.22.74) slows — and any other result ends the attack.
* **Scouts** (app 0.22.44). `scouts: {every, min_queued, ships, raid, range}`: every `every` an A base
  with `min_queued` ships queued sends up to `ships` of them (`raid`) to a free system without an
  outpost within rand[`range`); arriving unopposed they strike nothing.
* **Growth** (app 0.22.44). `growth: {every, start_hangars, max_hangars, chance, per_hangar,
  queue_per_hangar}`: a base builds every rand[`every`) hours; while it has fewer than
  `max_hangars` hangars it adds one with `chance` + `per_hangar` × hangars; its ship queue holds
  `queue_per_hangar` × hangars (instead of `queue.max`).
* **Squadrons of real ships** (app 0.22.124; off without `queue.classes`). `queue.classes: [wraith, spectre, …]`
  names the classes the bases build, the plainest first. Raids then fly the ships that are queued
  and only those: the briefing, the battle and the off-screen fight all use the same ships, and those
  who are left fly home and queue again. `queue.picks: [{class, tech, after_month, below, by_progress}]`:
  the next ship's class is the first rule that applies, else the first of `classes`; `below` is a
  share of the queue, `by_progress` makes the chance the rival's progress to its next tech level.
  `raids.draw: {base, outpost, opp, blockade, freighter, scout: [classes]}`: which queued classes fly
  to such a target, the first ones first (a kind not listed takes any). `raids.later_month` and
  `raids.later_sizes`: other sizes from a month on.
* **Blockades** (app 0.22.124). `raids.blockade: {raid, after_month, offset, bounds, stays, every, chance,
  per_level, reach}`: when the planner finds no target, and no blockade is out, it sends a squadron
  to lie in wait `offset` beyond an outpost's sensors for `stays`; every `every` it may go after a
  freighter within `reach`. `raids.sizes.blockade` gives its ships.
* **Patrols and minor flights** (app 0.22.124). `scouts.go_on` is the chance to fly on from each system and
  `scouts.out_for` the time after which they go home. `minor: {raid, gap, look, chance, most, ships:
  [[from, to), …] by level, class, freighter, freighter_chance, offset, bounds}`: flights that pass
  near a base, attack nothing and go home.
* **Bodies** (app 0.22.124). `bodies: {goodies, rules: [{classes, before_month, item, chance, per_month, else}]}`:
  whose body a won battle yields, by the craft and the month. Wrecks roll the `goodies` table; a
  captured craft's is certain.
* **Income.** `outpost_income`: what each outpost older than `income_after` pays the treasury per
  [`strategist.economy`](story.md#strategist) income period (with two or more outposts).

`interceptor` has the original's numbers: two A bases, 20 h, 8 bases, 12.5 days, 25 days, 6 h,
the raid intervals 9 – 12 … 6 – 9 days, 5 / 25 / 40 + 5d %, 45 %, 25 %, 40 + 10d %, 4,000 / 2,000
and 50 + 5d %; *derived*: two starting outposts, 15,000-unit distances, a queue of 6 (3 × two
hangars), 455,625 per outpost, where a freighter's hunters come from; since app 0.22.41 its raid sizes
(unknowns §11.3: a base [5, 7) … [9, 13), an outpost [4, 6) … [7, 10), a platform [3, 5) … [5, 7),
a freighter's hunters 3 / 4 / 3 / 4 / 5; Beginner's base row held to [5, 7) is *derived*) and escorts at
tech 3 (a Shade after month 5 at a base or outpost with 25 %, else a Phantasm with 25 + 5d %) are
the original's (**verified**), and `freighter_attack` hunts freighters. Since app 0.22.44 the player
attacks its places with the `attack_alien_outpost` / `attack_alien_base` missions, its A bases send
3-ship scouts every 5 days and grow to 2 hangars (75 − 10n %, 3 queued a hangar; **verified**; one
hangar to start is *derived*); its planner raids are
`heavy_base_attack` / `base_attack`, `outpost_attack` and `opp_attack`. `--strategy-soak` prints
the rival's places.

### `auto_resolve` and `craft_damage`

`auto_resolve:` (app 0.22.32) — an auto-resolved interception is fought as the original's hourly
combat simulation (flight README §13, **verified**) instead of one roll of odds; without the section
(or with `model: odds`) the roll stays (DEV-057). The craft at the contact, with their fits,
battle damage and pilots, fight the raid's mission's hostile roles (each at a count rolled in its
range, each with a pilot rolled like a recruit); the mission's friendly roles join the craft, and
at a targeted base its station (below) fights too. The contact stops while the battle runs.

1. The first round comes `first_round` after the start, then one every `round`.
2. Each round both sides score `rand % score_random + score_share × N_side / N_all` (N: ships);
   only the hour's winner attacks. Each of its ships duels a random enemy for as many
   exchanges as hours have passed (1 – `max_exchanges`), shot for shot — or, when the player's
   side lost the hour and the station stands, the station (1 – `station_exchanges`).
3. A shot hits with the shooter's **offence** A — its pilot's stats weighted by `offence` over
   its divisor; no pilot, 0 — and does its **full** damage: a missile's impact damage with
   `missile_chance` while rounds last, else its first beam's damage, else `fallback_damage`.
   It goes through a random shield bank, a random armour bank, then the hull. A craft destroyed
   is lost with its pilot. No systems are hit and no ship is disabled or captured (the
   original's simulation has no system hits).
4. At a station the damage is × frac — from the ship's attack C against the station's defence D,
   with the station's evasion B deciding the dodge — held to `frac_range`; the station's pool
   takes it first, then with `module_hit` one of `slots` module places: a module there is
   wrecked when the hit beats its hit points (that damage never reaches the hull), else the hull.
   The station fires back with its offence for `return_fire`. The base keeps the hull damage.
5. It ends when one side is left: the mission's `win` or `lose` outcome applies, plus
   `destroyed(<class>)` for each enemy killed; `give_up_after` (72 h; an engine safeguard)
   ends an undecided battle as a retreat.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `model` | `hourly`, `odds` | `hourly` | `odds`: the one roll. |
| `first_round`, `round` | time | 5 h, 1 h | When the rounds come. |
| `score_random`, `score_share` | number | 50, 50 | The hour's score. |
| `max_exchanges`, `station_exchanges` | number | 10, 5 | Most exchanges a duel. |
| `missile_chance`, `station_missile_chance` | fraction | 2 %, 4 % | A shot is a missile. |
| `fallback_damage`, `station_fallback_damage` | `[min, max]` | [25, 34], [25, 74] | Damage of a ship with no beam (whole numbers). |
| `frac_range` | `[min, max]` | [0.25, 1.5] | Station damage factor. |
| `module_hit`, `slots` | fraction, number | 75 %, 33 | A station hit strikes a module place. |
| `offence`, `evasion` | `{<stat>: weight, divisor, aggression_penalty}` | — | The ratings; `aggression_penalty: [[above, k], ...]` takes k × Aggressiveness off evasion for the first `above` exceeded. |
| `system_attack`, `system_defence` | `{<system id>: number}` | none | C and D bonuses for fitted systems. |
| `give_up_after` | time | 72 h | An undecided battle ends as a retreat (0 = never). |

A ship class's `auto_resolve: {attack, defence}` ([reference](reference.md#ships-and-objects)) is
its base C and D. A base module's `auto_resolve: {attack, defence, hit_points}` adds to its
station's C and D and is a module place with those hit points. A base type's
`auto_resolve: {shields, defence, offence, evasion, return_fire, hull}` gives it a station: its
pool, base D (1,000), A and B drawn from their ranges per battle, its return fire; its hull is
the base's own `hull` (as damaged and repaired), else `hull` here.

`craft_damage: {persist: true, repair_per_day: 10%}` (app 0.22.32) — battle damage stays on a craft
(flown or off-screen) and mends at home by `repair_per_day` of each bank's maximum a day; a flown
battle starts the craft with it.

`interceptor` has both with the original's values: the ratings `(0.6 Fly + 0.7 Brav + 0.5 Int +
0.35 Sta + 0.75 Agg + 0.95 Acc) / 385` and `(0.4 Fly + 0.6 Brav + 0.75 Int + 0.55 Sta + 0.05 Acc −
k·Agg) / 235`, the hull classes' C and D, the station's module weights, ECM 1's +100 and the
modules' hit points (**verified**); its station pool (the chart's SD) and the craft repair rate
(10 % a day) are *derived*.

### `pilots` and `scores`

`pilots:` — pilot rules.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `stats` | mapping stat: `[min, max]` | none | Each pilot's stats, rolled in the range. Any names. |
| `ranks` | mapping rank: experience | none | Ranks in ascending order with the experience each needs. |
| `salary` | number or table | 0 | Per month, per living pilot. App 0.22.50: or the original's table `{base, rank, brackets, kills, max_health}` — a month's pay is `base` + (the rank's entry of `rank` + every bracket bonus) / 12, where `brackets: {<stat>: [[from, bonus], …]}`, `kills` and `max_health` give the bonus of the last entry whose `from` the value reaches (the first when none does). `interceptor`: 4,000 + the exe's rank and bracket tables (**verified**, `0x410297`). |
| `recruit_fee` | number | 0 | Cost to hire one. |
| `pool` | number | 6 | Recruits offered at a time (refreshed every month). |
| `face_sets` | list of `{names, faces}` | none | App 0.22.81: pictures by first name: the first set whose `names` hold the pilot's gives the picture; others use `faces`. The default pack does not use it. |
| `names` | list of text | none | Names to draw from; one in use is not given twice while others are free (app 0.22.58). Without names pilots are numbered. |
| `faces` | list of assets | none | Pilots' pictures (app 0.22.67), for screens with portraits: the k-th of `names` has the k-th face, counted round when there are fewer; a name from `name_parts` takes one by its letters. A pilot keeps the face when renamed. |
| `name` | text | none | A name put together from parts, `'{first} "{callsign}" {last}'` (app 0.22.58). When a part's list is empty, `names` is used. |
| `name_parts` | part → list of text | none | The words for each `{part}` of `name`, one drawn from each. An entry `original:<file>/<section>` stands for the lines of that section of the player's text file, as in the map's `names`; `interceptor` takes its pilots' names so. |
| `heal_days` | number | 14 | Days an injured pilot is out. |
| `survive` | fraction | 60 % | Chance that a pilot shot down ejects (injured) rather than dies. |
| `training` | `{gain, cost}` | none | Pilot training (app 0.16.7): a ready pilot put into training gains `gain` points in **every** stat a day, up to the top of that stat's `stats` range, and costs `cost` money a day. Without it (or with `gain: 0`) the Hangar offers no *Train* button. Training continues until stopped; it is saved. |
| `training` (periodic) | `{every, stats, factor, add, scale_by, capacity}` | — | App 0.22.50, the original's training: every `every` a pilot in training gains, in each of `stats`, `trunc(scale_by / 100 × stat × factor + add)` up to `stat_max`; at most the bases' `capacity` module effect train at once, the rest drop out. `interceptor`: every 5 days, Accuracy, Flying and Psionics, `trunc(Int / 100 × stat × 0.1 / 6 + 1)`, 5 per Training module (**verified**). |
| `generate` | `{rank_roll, bonus}` | none | App 0.22.50, the original's recruit generator: a starting rank — the last of `rank_roll`'s thresholds a 1 – 100 roll reaches (the pilot gets that rank's experience) — and `bonus: {<stat>: [by rank]}` or `{<stat>: {add: [by rank], times: <stat>}}` (the bonus × that stat / 100, truncated) added up to `stat_max`. `interceptor`: thresholds 41/61/81/96; Stamina +0/3/6/9/12, Accuracy +0/5/10/15/20 and Flying +0/5/15/20/30 times Intelligence / 100, Aggressiveness −5/0/5/10/15 (**verified**, `0x40e8b6`). |
| `health` | `{max, per_day, in_medical, medical, fly_from}` | none | App 0.22.50: pilots have health. `max: {base, per_rank}` (whole-number ranges) rolls a recruit's maximum (`base` + rank × `per_rank`) and the pilot starts at it; every day each hurt pilot heals `per_day`, or `in_medical` while the bases' `medical` module effect has room; a pilot below `fly_from` (100 %) of the maximum is grounded. A battle's injuries come back with the pilot ([`damage.pilot_injury`](reference.md#damage)); below 0 the pilot is dead. Without it, injuries last `heal_days`. `interceptor`: 5 – 15 + rank × 1 – 5, 1 a day, 2 in a medical bay (5 per Medical module, *derived*), grounded until whole (*derived*). |
| `stat_max` | number | each range's maximum | App 0.22.50: the most training or a generator bonus raises a stat to. `interceptor`: 100. |

`scores: {<name>: points}` — mission score names. A mission outcome's `score(<name>)` adds the
points to the campaign score and the month's score; the name `undefended` is used when a raid
reaches its target unopposed.

### `evaluations`

`evaluations: [{rating, when, do}]` (app 0.16.8; a global section like `scores`) — the patron's
monthly evaluation. At each monthly report the ratings are tried **in order** and the **first**
whose `when` holds rates the month: its `do` actions run (the [event actions](story.md#actions):
`money(-50000)`, `news(…)`, `relation(…)`, `set_flag(…)`, …) and the report ends *rated
<rating>*. A rating without `when` always applies, so put a catch-all last. No rating holds: the
report has none.

| Key | Type | Meaning |
|---|---|---|
| `rating` | text | The month's rating, shown in the report and the Reports list. |
| `when` | condition | When it applies (the campaign context; `month_score` is the month being rated). None: always. |
| `do` | list of actions | Run when it rates the month. Checked when the rules load. |

```yaml
evaluations:
  - {rating: Outstanding, when: month_score >= 400, do: ["money(150000)", "news(The Senate commends the Guard's month)"]}
  - {rating: Satisfactory, when: month_score >= 0}
  - {rating: Poor, when: month_score >= -300, do: ["money(-50000)"]}
  - {rating: Unacceptable, do: ["money(-150000)", "news(The Senate cuts the Guard's funding)"]}
```

Text in the actions may be a [text key](text.md) (`"news(@eval.cut)"`): since app 0.18.1 the
keys in `do` — and in the scripts it calls — are resolved when the content loads, and `--check`
reports a missing one (before, they stayed as the raw `@key`).

Before app 0.16.9 the section was dropped when the rules were built (it was missing from the list
of strategy globals), so a pack's ratings never reached the campaign.

### `debrief`

App 0.22.81. What a battle is worth. The sum of the points is added to the campaign's score, so the
[debriefing table](screens.md#briefing-and-debriefing-displays-app-02281) and the score agree.
Without the section every battle is worth its outcomes' `score(…)`.

```yaml
# resources/default/strategy/pilots.yaml (shortened)
debrief:
  groups: {mission: "THE MISSION", craft: "CRAFT", goods: "BROUGHT HOME"}
  outcomes: mission
  rows:
    scouts: {name: Scout saucers destroyed, group: craft, points: 4, on: [destroyed(scout_saucer)]}
    rockets_lost: {name: Our craft lost, group: craft, points: -10, on: [lost(comet), lost(meteor)]}
  items: {group: goods, each: 3, points: {dominion_power_cell: 8}}
  rating:
    result: [1, -1]
    score: [1, -1]
    counts:
      - {of: [rockets_lost], steps: [[0, 0], [1, -0.5], [3, -1]]}
    grades: [{above: 3, name: "Splendid!"}, {above: 1, name: Well flown}, {name: Fair}]
```

| Key | Default | Meaning |
|---|---|---|
| `groups` | one, no heading | Id → heading, in order. |
| `rows` | none | `{name, group, points, on}`. `on` counts `destroyed(<class>)`, `captured(<class>)`, `lost(<class>)`, `saved(<class>)` (protected and still there after a win) and `score(<key>)`. `points` is each one's worth, a number or a key of this section (useful with `inherit:`); without it, what [`scores`](#pilots-and-scores) gives the outcome. |
| `outcomes` | the first group | Where a `score(<key>)` without a row of its own is listed. |
| `items` | | `group`, `each` (points for any item brought home), `points` (by item). |
| `rating` | none | `result: [won, not won]`, `score: [above 0, else]`, `counts` (`{of: [row ids], steps: [[count, change]]}`: the last step reached counts), `grades` (best first; `{above, name}`, the last without `above`). The changes are added up and the first grade they pass is the rating. |
| `killed`, `injured`, `promoted` | `%s was killed in action` … | Said about pilots; `%s` is the pilot, a second one the new rank. |

### `reports`

App 0.22.81. The weekly and monthly reports, the box of modules that came on line, the box of a
finished research topic, the advice and the news. Without the section these are plain notices as
before. A report is a `title` and a list of `sections`, shown in the skin's
[report boxes](skins.md#report-boxes-app-02281). The default campaign's is
`strategy/reports.yaml`:

```yaml
# resources/default/strategy/reports.yaml (shortened)
reports:
  date: "{d} {month} {year}"
  money: "$%s"
  weekly:
    title: "Dispatch of %s"
    sections:
      - {show: score, heading: Standing of the Guard, total: "%d points in all", month: "%d this month"}
      - {show: bulletin}
      - {show: text, when: bases_researching == 0, strong: yes, text: The laboratories stand idle!}
  research: {title: "Eureka!", text: "The professors have finished their work: %s."}
  advice:
    heading: The Admiral advises
    tips:
      sky_eyes: {when: day < 28 and probes_out == 0, text: "Send a Sky-Eye beyond our radar."}
  news:
    heading: Interplanetary Newsreel
    every: 3
    stories:
      expedition:
        articles:
          - {headline: Quill Expedition Silent, text: "Four weeks without a word."}
```

| Key | Default | Meaning |
|---|---|---|
| `date` | `{month} {d}, {year}` | How a date is written; also `{dd}`. |
| `months` | Jan … Dec | Twelve names. |
| `money` | `%s` | How an amount is written. |
| `weekly`, `monthly`, `modules`, `research` | none | `title` (`%s` is the date), `subtitle` (`%s` month, `%d` year), `text` (research: `%s` the topic), `sections`. A report left out is not given. |
| `cargo` | none | App 0.22.89: a freighter's load has reached a base (one report for each freighter). `title`, `text` (`%s` the outpost, `%s` the base), `text_direct` (`%s` the base: goods no outpost's freighter brought), and the line under each name: `item` (`%d` how many), `pilot`, `ship`. Without it a plain `delivery` notice tells what arrived. |

Each section has `show`, and may have `heading`, `when` (a condition), `strong`, and `gap` (empty
rows after it, 1). Its words may be one text or a list of texts put together.

| `show` | Words | Writes |
|---|---|---|
| `score` | `total` (`%d`), `month` | The score in all and this month's. |
| `bulletin` | | A piece of advice; every `news.every`th weekly report, a news article. |
| `missions` | `text` (three `%d`) | Flown, won, lost. |
| `text` | `text` | Plain words. |
| `outposts` | `sum`, `more`, `less`, `same` (`%s`), `dashes`, `separator` | What each outpost's owner paid, the sum and the change. |
| `costs` | `total` (`%s`) | The month's costs. |
| `founded`, `withdrawn` | `text` (`%s` owner, `%s` system), `none` | Outposts founded or given up. |
| `rating` | `bands` | `[least score, text]` rows, best first, `[text]` for the rest; without bands, the month's [evaluation](#evaluations). |

A line break in `total` or `month` divides two columns.

**Advice** (`advice.tips.<id>`): the first tip that applies is given. Keys: `text`, `when`, `times`
(1; 0 = any number), `chance` (100 %), `apart` (not twice running), `about` (`rival_outpost` or
`best_outpost` fill the `%s`), `mislead` (how often a star near the true one is named),
`mislead_within` (5,000). The condition `told(<tip>)` is how often a tip was given.

**News** (`news`): `heading`, `every` (3), `stories.<id>` with `when`, `after` (only once that story
has begun) and `articles` in order: `{headline, text}`, or `"@key"`, which means `@key.headline` and
`@key.text` of an [imported news file](text.md#the-originals-text-by-reference). A story, once
begun, is told to its end. Report rolls use a generator of their own, so writing a report never
changes what happens in the campaign.

### `flags` and `economy`

`flags: [<id>, …]` — campaign flags that conditions may test with `flag(x)` before any mission
sets them (`set_flag(x)` names in mission outcomes are added automatically).

`economy:`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `delivery` | time | 48 h | Time for a purchase to arrive. |
| `delivery_loss` | fraction | 0 % | Chance that a purchase is lost on the way (app 0.16.11): it is paid for all the same, and a notice says so. |
| `dismantle` | fraction | 50 % | The share of a module's `cost` refunded when it is dismantled (app 0.16.10); since app 0.19.0 also of a whole base's hub and working modules, and of the hulls of craft sold when it is dismantled. |
| `defence_point` | fraction | 15 % | App 0.22.74: the share of unopposed raids each point of a base's `defence` turns away. |
| `repair` | fraction | 50 % | The share of a wrecked module's `cost` paid, and of its `build_time` taken, to repair it (app 0.19.0). |
| `salvage_per_kill` | number | 0 | Money per enemy destroyed when an outcome says `salvage`. |
| `sell_scale` | number | `cost_scale` | App 0.22.81: multiplies `sell_price` instead of `cost_scale`. `interceptor` sets 1: the original's sale prices are whole dollars. The default pack does not set it. |
| `cost_scale` | number | 1 | Multiplies every item and hull `cost`, `sell_price` (see `sell_scale`), hull `upkeep` and module `cost` and `maintenance` (app 0.8.0). The `interceptor` campaign sets 1000: the original's money is in thousands. |
| `module_time` | `days` | — | Modules without `build_time` take their `prod_time` in days (app 0.8.0; the original's module times are days). |

### `clock`

The time controls (app 0.21.0): how much campaign time passes per real second at each speed,
and what an event does to the clock. Without `clock:` a campaign keeps the engine's own: a pause
and 1 hour, 6 hours, 1 day and 5 days per second.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `speeds` | list of times | `[0, 1h, 6h, 1d, 5d]` | Campaign time per real second at each speed, slowest first; `0` is a pause. |
| `labels` | list of text | made from the rates | What the `speed` readout shows for each speed (`5 secs/s`, `1 hour/s`, `paused`); speeds without one get one made from their rate. |
| `on_event` | number | 0 | The speed (0 = the first) an event, notice, prompt or return from a battle drops the clock to. |
| `run` | number | 3 | The speed Space toggles to from `on_event`. |
| `notices` | `drop`, `keep`, `ask` | `drop` | What a notice (a Report prompt) does to the speed (app 0.22.12): drop to `on_event`, keep it, or ask with two buttons — the first keeps it, the second drops to `on_event`. Battles, offers and choices still drop it. |
| `notice_buttons` | two captions | `[OK, "OK (slow)"]` | With `ask`: the Report's buttons (text or `@key`). `interceptor`: `[@orig.S_OK, @orig.S_OK5SECS]`, the original's "OK" and "OK (5 secs)" (RQ-S-18, **verified**: 0x46bdc4 → `SetSpeed(0)`). |
| `first_key` | number | `on_event` + 1 | The speed the number key 1 picks; 2 the next, up to 6 (app 0.22.15). `interceptor`: 0 — keys 1 – 6 pick the six speeds (**verified**, OnCommand 49 – 54). |
| `ask_for` | list of notice kinds | all | With `notices: ask`: the kinds of notice that offer the two buttons; the rest are a plain OK that keeps the speed (app 0.22.15). Kinds: `base_built`, `module_built`, `research_complete`, `delivery`, `report`, `contact`, `damage`, `transmission`, `other`. `interceptor`: all but `other` — the original offers "OK (5 secs)" for ships damaged, people killed, modules and bases built, research complete, the reports, deliveries and sightings, and a plain OK otherwise (**verified**, `ui-framework.md` §4.5). An unknown kind is an error. |
| `notice_titles` | kind → text | none | The title of that kind's prompt, instead of *Report* (app 0.22.59). |
| `notice_links` | kind → list of `{label, open}` | none | More buttons on that kind's prompt, each opening a screen of the campaign and dropping the speed to `on_event` (app 0.22.59). `interceptor`: *Allocate New Research* and *View UFOpedia* when a topic is complete (**verified**). Not shown on the testbed layout, which has no such screens. |

The screen-set action `speed(n)` picks speed `n` ([Screen layouts](screens.md#actions)); the
testbed layout shows one button per speed (`||`, `5s`, `30m`, `1d` …); the number keys pick the
speeds after `on_event` (with a pause first, 1 is the first running speed). Errors:
`clock.speeds: 'fast' is not a time per second (e.g. 5s, 1h, 1d)`; `clock.run: 7 is not one of
the 3 speeds (0–2)` (the index is then clamped to the last speed); `clock.notices: 'x' is not drop,
keep or ask`; `clock.notice_buttons: expected two captions [keep, slow]`.

```yaml
# packs/interceptor/strategy/campaign.yaml — the original's dial (verified)
clock:
  speeds: [5s, 1min, 5min, 30min, 1h, 1d]   # six speeds and no pause
  on_event: 0                               # events drop to 5 s per second
  run: 3                                    # Space: 30 min per second
  notices: ask                              # a Report offers OK and OK (5 secs)
  notice_buttons: ["@orig.S_OK", "@orig.S_OK5SECS"]
  first_key: 0                              # keys 1-6 pick the six speeds
  ask_for: [base_built, module_built, research_complete, delivery, report, contact, damage]
```

The original's dial has six holes and no pause: its slowest speed is five times real time, and
its "(5 secs)" buttons select it.

### `words`

What the strategy texts call the two sides (app 0.22.74). The engine's own words are neutral, so a
campaign without aliens does not mention any. A value may be a [text key](text.md) (`@…`); the part in
braces is filled in.

| Key | Default | Where it shows |
|---|---|---|
| `rival_base`, `rival_outpost` | Enemy base, Enemy outpost | The rival's places on the map, and their title when selected. |
| `rival_place` | Held by the enemy in the {system} system. | Under that title. |
| `rival_activity`, `own_activity` | Enemy activity, Our activity | The titles of the two activity reports. |
| `nothing_seen` | No enemy activity seen | The rival's report when it is empty. |
| `base_destroyed`, `outpost_destroyed` | The enemy base (outpost) at {system} is destroyed | Messages. |
| `freighter_attacked` | A freighter bound for {base} is under attack | Notice. |
| `freighter_caught` | A freighter bound for {base} was caught: its cargo is lost | Notice. |

App 0.22.81 adds the words of the map's [boxes](skins.md#boxes-beside-the-map-app-02281) and of the
[research screen](screens.md#the-research-screen-app-02281). `~` starts a new line.

| Key | Default |
|---|---|
| `alert_title`, `alert_text` (`{foe}`) | Alert; Enemy craft detected! Orders? `{foe}` is whose craft they are: the faction's [`called`](reference.md#factions) (app 0.22.114). |
| `second_call` | The call comes a second time, and it will not come again. The card of a chapter offered once more ([`retry`](story.md); app 0.22.114). |
| `launch_mission`, `centre_on_site`, `alert_slow`, `ignore` | Launch mission; Centre on it; OK (slowest); Ignore |
| `orders_title`, `squadron` (`%d`), `in_range` (`%s`, `{foe}`) | Squadron orders; Squadron %d; %s is within range of the enemy. What are your orders? |
| `ship_status`, `sound` | Ship status; Fully functional |
| `attack`, `auto_resolve`, `break_off` | Attack; Let them fight it out; Break off |
| `new_destination`, `patrol_here`, `return_to_base`, `return_slow`, `close` | Select new destination; Patrol here; Return to base; Return to base (slowest); Close |
| `object_title`, `object_headings` | Object information; `Object\|Name\|Class\|Owner\|Description` |
| `new_base_marked`, `new_base_none` | Ringed stars can take a base; No star can take a base now. Added where the map has a `site_colour` (app 0.22.154). |
| `new_base_title`, `new_base_text`, `new_base_cost` (`%s`), `new_base_funds` (`%s`), `cancel` | Build new base; Choose location for base; Cost: $%s; Current funds: $%s; Cancel |
| `lab_none`, `lab_available`, `lab_downloading`, `lab_idle` | Nothing to research; Available; In progress; Nothing in hand |
| `lab_early` | Not understood yet (app 0.22.137) |
| `lab_free`, `lab_waits` | Room for another topic; Waits for a laboratory (app 0.22.150) |
| `lab_amount`, `lab_days`, `lab_hours`, `lab_minutes` (`%d`), `lab_never` | %d units; %d days; %d hours; %d minutes; Never |
| `lab_no_links` (`%s`), `lab_link`, `lab_link_number` (`%d`), `lab_link_rate` (`%d`) | %s has no laboratory; Laboratory; ` %d: `; %d units a minute |
| `lab_link_idle`, `lab_link_down`, `lab_link_empty` | Idle; Out of order; Empty |

```yaml
# resources/default/campaign/campaign.yaml
words:
  alert_title: Red alert
  launch_mission: Scramble the rockets
```

A raid can have its own alert text: `raids.<id>.sighted` (text or `@key`; default
`words.alert_text`). The default pack does not set it.

```yaml
# resources/default/campaign/campaign.yaml
words:
  rival_base: Dominion base
  freighter_attacked: "The Dominion is attacking a freighter bound for {base}"
```

### `tech_ids`

`tech_ids: {<number>: <research id>}` (app 0.8.0) — for data inherited from a game that names
prerequisites by **number**. A topic's `prereq1` – `prereq3`, and an item's, hull's or module's
`tech_required` and `tech_required2`, are looked up in the table and become
`research(<id>)` conditions joined with `and`. Rules:

- A written `requires:` always wins; the numbers are used only when there is none.
- For a **topic**, a number the table does not list is **left out** of the condition (the original's
  127 stands for topics an event opens).
- For an **item, hull or module**, a number the table does not list (since app 0.22.90) means it can
  **never** be bought or made: the original's mines and jump drive ask for topics that do not exist.
  A negative number asks for nothing.
- Without a `tech_ids` table the numeric keys are ignored.
- The research ids are checked like any other name: a table entry naming an unknown topic is a
  load error once a condition uses it.

### The base's 3D view

`base_types.<id>.view` (app 0.22.51) says how a screen's [`model` widget](screens.md#3d-views) shows a
base; without it nothing is drawn.

| Key | Meaning |
|---|---|
| `class` | The hub's object class. |
| `slots` | The hub's attachment points in the order modules fill them: indices, or an OBJ model's `slot_<name>` names. Modules past the last are not shown. The player may choose another free one (app 0.22.86, below). |
| `takes` | App 0.22.86: attachment point → the module ids or groups it accepts, e.g. `{turret1: [defence]}`; a name without its number stands for every such point (`turret`, app 0.22.114). A point not listed accepts any module. Where a base type lists any (app 0.22.88), a module is only built, or fitted to a capital ship, while a point that accepts it is free; without `takes` modules past the last point are built and not shown. `interceptor` (**verified**, `0x420aaf`): points 0–14 take turrets, 15–26 the ordinary modules, 27–29 downlinks alone and 30–32 hangars. |
| `fixed` | App 0.22.114: attachment point → class of the parts that belong to the hub itself, whatever has been built, e.g. `{shield1: guard_shield_generator}`. |
| `fights` | App 0.22.114: `yes`: a battle over such a base is fought with the modules it has, where they stand, instead of the class's own `modules:`. Only the defence modules built shoot. Modules shot off are wrecks at the base; the base itself is not lost with them. |
| `modules` | Module id, module group or `default` → the class that stands for it, looked up in that order. |
| `chosen` | App 0.22.106: `[r, g, b]` (0 to 1), the colour of a ring round the module selected in a `modules` list: bold where it is seen, thin where the hub hides it. Without it there is no ring, as in the original. |
| `wire` | App 0.22.168: `[r, g, b]` (0 to 1). A module that is being built, or a whole base, then stands as a wire frame of this colour, and the finished share of it is solid, from the top down. What comes with a new base grows together with its hub. Without it, modules being built are shown whole, in amber, as in the original. |
| `defences` | The module groups that `overlay(defences)` points out (app 0.22.52). |
| `defence_marks` | App 0.22.89: module group → `[r, g, b]` (0 to 1), the colour that view points it out in; groups not named are then left out. Without it all of `defences` are red. `interceptor`: beam turrets red, missile turrets blue (**verified**, `0x47ddd9`). |

```yaml
# resources/default/strategy/economy.yaml
view:
  class: guard_station
  slots: [shield1, turret1, turret2, turret3, turret4, turret5, turret6, shield2, dock1, dock2]  # ... to dock16
  takes: {turret1: [defence], turret2: [defence]}   # ... to turret6: kept for guns
  chosen: [0.2, 1.0, 1.0]
  defences: [defence]
  modules: {defence: guard_turret, default: guard_shield_generator}
```

**Choosing the point** (app 0.22.86). While a screen shows a list with `source: construct`, its `model`
widget with `source: base` holds still and marks the points the hub does not hide: yellow where the
selected module can go, red where one stands. A free point that does not accept it is not marked; turn
the base to see the points behind the hub. (Before app 0.22.88 a point's own facing decided whether it
was shown, which is wrong for models whose points face inwards.) A click on a yellow point builds the module there.
Without such a list, a click on a module's point asks whether to dismantle it. The list's own *Build*
action still takes the first free point. A module keeps its point when others are removed or wrecked,
in the view, in saves and, for a capital ship, in battle. One that a save has on a point that does not
accept it moves to the first free one that does (app 0.22.88).

A module is drawn with its nose (−Z) along its point's facing. An original model's points also say which
way is up, so that modules on the underside of a station hang from it; an OBJ model's `slot_<name>` gives
the facing only, and the module stands as upright as that allows.

## How a campaign plays the data

- **Time** passes an hour at a time (smaller at the end of a jump). Each hour: construction
  finishes, each base researches its topic at `research_model.rate`, each base manufactures its
  queue (first job first) at its `production_rate`, deliveries arrive, incomes and expenses pay,
  pilots heal, raids roll and move, sensors detect, interceptions fly.
- **The month** (every 720 hours): maintenance, upkeep and salaries are charged; the first
  [evaluation](#evaluations) that holds rates the month and runs its actions (app 0.16.8); the
  **monthly report** gives the month's score, the total, the costs, the funds and the rating; a
  new pool of recruits is offered.
- **Training** (app 0.16.7): every hour each ready pilot in training gains `training.gain` / 24
  in every stat and the campaign pays `training.cost` / 24.
- **Bases.** A new base is built in a system that has none, at most `max_bases` of a type,
  where its type's `placement:` holds; it comes with its `template` modules and is finished
  after `build_time`. A module is refused beyond its group's limit or while not available.
- **Buying** pays now and delivers to the current base after `economy.delivery` — unless the
  base's store has no room for it, counting what is already on its way
  ([Storage](#storage)) — and with the chance `economy.delivery_loss` the delivery is lost.
  **Selling** takes one item from the current
  base's store at `sell_price`. **Manufacture** queues at the base; finished units go into its
  store (hulls become craft there). The player can move a queued job up one place and cancel a
  job: a job not yet started goes without cost, a job at work keeps only the unit already paid
  for (app 0.16.11). Each unit is **paid for as
  it starts** (its `cost`); a job waits while the money is short (app 0.9.0; until then
  manufacture was free). With logistics, a hull that has `components` is paid in components
  instead: it starts when they are in the base's store.
- **Interception** sends every craft of the current base that is at home and has a ready pilot.
- **Fitting** (app 0.7.2): *fit best* fills each of the craft's hull `slots` with the costliest
  item of that `kind` in its base's store, as many as the hull has slots of that kind (a missile
  slot takes the item's `rounds`); what was fitted before goes back into the store first. A
  campaign battle flies the fit: fitted **beam** items become the player's class's beams and
  fitted **missile** items its racks, matched to `beams:` and `missiles:` of the **same id**
  (`items.blaster` ↔ `beams.blaster`); ids with no such weapon are skipped, and with no beams
  fitted the class keeps its own. The refit changes only that battle's copy of the rules
  (wingmen of the same class fly it too).

## Bases: storage, wrecks and placement

*App 0.19.0, plan items 4.4, 4.6 and 4.14 (Batch 4.1).*

### Storage

A base's store holds items up to its capacity in item `size`s: the base type's hub `storage`
plus its working `storage` modules (no hub `storage`: no limit). The **Build** list shows
*Store: n of m used* for a base with a limit. Since app 0.19.0 the limit is kept everywhere an
item enters the store:

- **Purchases** count what is already on its way. A purchase is refused when the items bought,
  the stock, the deliveries still coming to that base (those waiting for room too) and the item
  being made there do not fit: *no room in store: 100 of 120 used, 16 more on its way*.
- **Manufacture** of an item waits, unpaid, until the item it will make has room (counting the
  deliveries on their way). Hulls take no store room.
- **Deliveries** that find no room — a `storage` module was wrecked or dismantled while they
  were on their way — **wait at the base**: what fits is stored, the rest is held, and a
  notice says so once (*Gatehouse: no room in store for 3 x Blaster; it waits until there is*).
  A held delivery is tried again every hour and stored as soon as there is room (sell something,
  build or repair a supply depot). Its loss roll (`delivery_loss`) was made when it first
  arrived, never again. Held deliveries are saved.
- **Salvage** and captured prizes are not items in store, so they are not limited.

With logistics, facilities keep their own `storage`
([`facility_types`](#facility_types)):

- A **mining facility** stops extracting when its store is full (since app 0.9.0).
- A **manufacturing center** or **research station** orders only what its store has room for —
  its `storage` less its goods, its open orders, the convoys bound for it and the output of its
  running recipes — and a recipe starts only when its output fits once its inputs are used. A
  large order is then delivered in several smaller shipments.

A base's store of **components** (`base_goods`, what hull jobs are built from) has no limit.

A store can still end up above its capacity when a raid wrecks a `storage` module that has no
`on_destroyed: [stock]`: nothing more is stored there until it fits again.
`--strategy-soak` checks every store every day and prints *storage: every store within its
capacity* or the first day one was over ([Trying a campaign out](#trying-a-campaign-out)).

### Wrecks and repair

An unopposed raid **wrecks** the newest working module of the base it reaches. A wreck does
nothing (its `effects` stop), costs no `maintenance`, and still fills its slot (it counts towards
the group's `limits`). The Build list shows it as *Hangar: wrecked (repair 125,000)* with two
buttons:

- **Repair** pays `economy.repair` (50 %) of the module's `cost` now; the module works again
  after the same share of its `build_time` (from when the base itself is finished).
- **Dismantle** clears the wreck for nothing (no refund) and frees the slot.

`on_destroyed` on the module decides what is lost with it — whatever **no longer has room** once
it stops working:

| Entry | Lost |
|---|---|
| `craft` | Craft at the base, not away, beyond its remaining hangar room — the newest first. Their pilots eject, injured for `pilots.heal_days`. |
| `pilots` | Living pilots beyond the remaining quarters (all bases together) — those without a craft first, the newest first. They are killed. A campaign with no quarters anywhere has no limit, and loses none. |
| `stock` | Items from the end of the base's store, one at a time, until the stock fits the remaining capacity. |

A module without `on_destroyed` loses nothing with it. One notice names the module and what was
lost: *Gatehouse: Hangar wrecked; lost: COMET-3* (craft are named by hull and number). Wrecks
are saved.

```yaml
base_modules:
  hangar:   {…, effects: {hangar: 3}, on_destroyed: [craft]}
  quarters: {…, effects: {quarters: 6}, on_destroyed: [pilots]}
  supply_depot: {…, effects: {storage: 150}, on_destroyed: [stock]}
```

The `interceptor` pack sets `on_destroyed` on its `hangar` (`craft`), `personnel` (`pilots`) and
`cargo` (`stock`) modules — authored, from what the guide says is lost with them.

### Dismantling a whole base

With more than one base, the Build list's row *&lt;base&gt;: the whole base* has **Dismantle base**
(a button only; Enter and a double click never do it). It is refused for the last base, and when
the base's quarters house pilots who would have nowhere else to sleep. Otherwise:

- `economy.dismantle` (50 %) of the base type's `cost` and of each working module's `cost` comes
  back (wrecks bring nothing);
- its **craft** move to the other bases with hangar room (or no hangar limit), nearest first;
  those with nowhere to go
  are sold for the same share of their hull's `cost`;
- its **stock** moves to the nearest bases with room; what does not fit is sold at `sell_price`;
- **deliveries** and **convoys** bound for it, and its store of components, go to the nearest
  other base; its open orders are dropped (they are ordered again from the new base's demand);
- its manufacturing queue stops, and its research stops (the topic keeps its progress);
- a raid heading for it loses its target.

The log says *&lt;base&gt; dismantled (&lt;refund&gt; back)*, adding *; 2 craft sold for want of hangar
room* when some were.

### Where a base or facility may be built

`placement:` on a base type or a facility type is a [campaign condition](#expressions-the-campaign-context)
about the **candidate system**: in it `system` names the system being asked about, and
`nearest_base` the player's base fewest lanes from it. It is checked when the player orders the
base or facility, and on the Supply list and the info panel for every facility type (the
Supply list offers a refused facility with the reason, *Tycho Drift does not suit a
Manufacturing center*, adding *(not surveyed yet)* whenever the system has not been surveyed,
whichever part of the condition failed; the info panel leaves it out). A base refused by
it says *&lt;type name&gt; cannot be built at &lt;system&gt;* (app 0.19.1). Asking never changes the game: a
`random(p)` in a placement condition rolls a copy of the generator.

Rules that hold besides `placement:`: one base per system and at most `max_bases` of a type; at
most one facility of each type per system.

A facility type without `placement:` follows its **role's default rule**, which is itself a
condition (app 0.19.0; until then they were fixed rules in the code):

| Role | Default `placement:` | Meaning |
|---|---|---|
| `mining` | `survey_known(system) and deposit(system, any) > 0` | A surveyed system with at least one deposit. |
| `research` | `survey_known(system) and research_site(system, any)` | A surveyed system that meets at least one research site. |
| `manufacturing` | `bases > 0 and lane_distance(system, nearest_base) <= 2` | A system at most two lanes from one of the player's bases (0 for the base's own system; a system no lane reaches answers −1, so it is allowed, as before). |

To change a rule, copy the default and edit it:

```yaml
facility_types:
  # a mine only on a rich deposit, and not in the middle of nowhere
  mining_facility: {…, placement: "survey_known(system) and deposit(system, any) >= 3 and base_distance(system) <= 6000"}
  # a plant only in a nebula
  manufacturing_center: {…, placement: "feature(system, nebula) and lane_distance(system, nearest_base) <= 3"}
```

A base type without `placement:` may be built anywhere (but one per system). The default
campaign's manufacturing center writes its role's rule out in full, as an example.

## Probes

**Lanes that must be found** (app 0.22.115). With `maps.<id>.uncharted: yes` the player knows only the lanes at
their own bases and facilities and at the companies' works. The others are not drawn and nobody of the player's can take
them. A probe at a star charts its lanes after `charts_after` of its life (`probes: {charts_after: 50%}`, the default).
The enemy knows them all.

App 0.22.120: `probes: {charts: 1}` lets one probe find only so many lanes (without it: all). `logistics: {survey_charts: yes}` has a survey chart every
lane of its star. A contact on a lane nobody has charted is still shown when it is seen, but not where it is going.

Since app 0.22.79. A probe is an unmanned watcher: an item in a base's stores until it is sent to a point
on the map, then a small moving sensor. What comes within its `sensors` is seen as if a base were there.

```yaml
probes:
  module: probe            # group of the module a base needs (leave out: any base can)
  max: 12                  # the most out at once
  hazards: [black_hole]    # star classes that draw in a probe sent near them
  hazard_radius: 250
  hazard_pull: 20
  retire: yes              # a probe can be told to destroy itself
  kinds:
    sky_eye: {sensors: 700, life: [20d, 30d], speed: 400}
    watch_hound: {sensors: 500, life: [30d, 45d], speed: 400, max: 4, patrol: {radius: 500, points: 8, speed: 60}}
```

| Key | Default | Meaning |
|---|---|---|
| `module` | none | The group of the working module a base needs to launch one. |
| `max` | 0 | The most out at once (0: no limit). |
| `within`, `reach` | none | How far from the map's middle, and from its base, one can be sent. |
| `hazards`, `hazard_radius`, `hazard_pull` | none, 0, 50 | Star classes that catch a probe whose journey **ends** within the radius; it drifts there at `hazard_pull` units an hour and is lost. One that only flies past is not caught. |
| `retire` | no | App 0.22.108: the player can have a selected probe destroy itself, which makes room under `max`. X-COM has no such order, so its campaign leaves this out. |
| `kinds.<item>` | | The kinds, by their item (give the item `kind: probe`). |
| … `sensors`, `speed` | 1000, 1000 | How far it sees; map units an hour. |
| … `life` | `[21d, 35d]` | The least and the most time it lasts. |
| … `max` | 0 | The most of this kind out at once. |
| … `patrol` | none | `{radius, points, speed}`: it circles its point; without it, it stays there. |

A screen offers them with a list of the source `probes` and `list(act)`; the packs' `probe` screens are
examples. A star's menu offers the kinds the current base can send. Black holes of a generated map are never placed on the
systems of `start.bases`.

## Travel

On a `travel: free` map everything flies straight. On a `travel: lanes` map (app 0.7.3):

- a **raid** enters at the system farthest from its target that has none of the player's bases,
  and follows the shortest way along the lanes to the system nearest its target;
- an **interception** follows the lanes all the way (app 0.22.116; before, it left them at the system nearest the contact). It
  meets a contact on the lane they are both on, waits at the last star when it knows no way on, and comes home along the lanes;
- the map draws each contact's way ahead. Routes are kept in saves.

The shortest way is by distance along the lanes (Dijkstra's algorithm, `Campaign::lane_route`);
systems no lane joins are reached in one straight hop.

Since app 0.22.80 a squadron can also **patrol** a point: it flies there (on a lane map to the star nearest it, then
straight; since app 0.22.116 it stays on the lanes), stays, and sees what comes near ([`launch.sensors`](#launch)) until its fuel is gone. Stranding is not built.

## Raids and battles

1. A raid's roll succeeds: a **contact** starts outside the map and heads for its target.
2. When a contact comes within a base's sensor range (hub plus `sensor_range` effects) it is
   **detected** — the clock stops with a message — and shows on the map.
3. The player sends the current base's ready craft to **intercept** it. They fly at their hull's
   `speed`; when they reach it the clock stops and the player chooses: **fly** the raid's
   `mission`, with the first craft's hull as the player's ship, **auto-resolve** it (app
   0.16.12), or **break off** (the contact flies on). Auto-resolve rolls the result from both
   sides' strength: each craft's power is √(effective hit points × sustained damage per second)
   of its class (the [`--balance`](#trying-a-campaign-out) numbers), a side's power the sum —
   the player's craft at the contact against the mission's hostile roles at their average
   counts — and the player wins with p = P² / (P² + E²). The mission's own outcome actions for
   the rolled `win` or `lose` apply as for a flown battle (DEV-057). A won auto-resolve credits
   the kills of the hostile roles only, each at its smallest count (`balance::hostile_count`,
   app 0.16.15). With an [`auto_resolve:`](#auto_resolve-and-craft_damage) section (app 0.22.32)
   the battle is instead **fought off-screen in game time**, as the original's: the result
   arrives hours later as a notice, the craft keep their damage and lost craft are gone with
   their pilots.
4. The battle's debrief comes back to the campaign: the outcome's actions apply —
   `score(<name>)`, `money(<n>)`, `set_flag(<id>)`, `relation(<faction>, <n>)`, `salvage` (money:
   `salvage_per_kill` × kills, and the raid's **id** is recorded, so `salvaged(<raid id>)` holds
   from then on — fixed in app 0.9.0; before, the display name was recorded and never matched),
   and since app 0.16.3:
   - `capture` — every prize the player's tractor beam brought home (the battle reports each as
     `captured(<class>)`) is kept as **salvage**, so `salvaged(<class id>)` holds and research
     can start from a capture; without `capture` in the outcome nothing is kept;
   - `lose(<facility type>)` — the player's facility of that type in the system of the raid's target base is
     lost (since app 0.16.15; else the most recently built one of that type) — its orders and the
     convoys bound for it go too, and a notice says so; any other argument is only logged;
   - `cargo_lost`, `cargo_captured` — recorded in the log (a convoy escort's own `cargo:` share
     settles the cargo).

   A stance change that a `relation(…)` outcome causes is announced as soon as the map is back,
   and stops the clock (app 0.16.2). A flown convoy escort or construction defence applies its
   outcome's actions too (app 0.16.3, 0.16.4), and so does a flown survey-ship battle unless it
   was left early (app 0.20.0).
   Every pilot who flew is credited a mission, their own kills (mines do not count) and
   experience (kills + 1); a battle settled without being flown shares its kills among the
   party. Before app 0.22.154 the leader got all the kills and experience, and battles without
   a contact (chapters, escorts) counted for nobody. With `promotion` its own rules apply. A `killed` result loses the craft, and its pilot ejects injured (`survive`) or dies.
   `win` and `draw` remove the contact; `lose` and `retreat` leave it flying. Leaving a campaign
   battle early from the pause menu is a `retreat`.
5. A contact that reaches its target **unopposed**: a base target's newest working module is
   **wrecked** ([Wrecks and repair](#wrecks-and-repair); until app 0.19.0 it was removed), and
   the `undefended` score applies — unless the base's [`defence`](#base_modules-and-base_types)
   turns it away (app 0.16.10).

## Visitors

*App 0.22.109.* `visitors:` brings craft that belong to nobody on the map and only pass through. Each comes in from the
edge of the map, flies straight (whatever `travel:` says) to a few stars, stays at each, and leaves where it came in. It
avoids stars where the player has a base. What it meets it may fire on for a while: a facility, a convoy, a survey ship or a patrol.
Without the section there are none.

```yaml
visitors:
  notices: 150                 # how near something must pass, map units
  flights:
    visitor_craft: {first: 20d, every: [16d, 34d], stars: [2, 4], stay: [10h, 26h], max: 1, engage: 40%, siege: 6h,
                    convoy: visitor_convoy, survey: visitor_survey, together: visitor_gathering}
raids:                         # its name, speed, faction and battles
  visitor_craft: {name: Craft of unknown make, mission: visitor_contact, siege: visitor_siege, faction: visitors,
                  every: 30d, chance: 0%, target: system, speed: 520, strikes: false}
```

| Key of a flight (named after a raid) | Meaning |
|---|---|
| `first` | None come before this time of the campaign. |
| `every` | `[least, most]` time from one to the next. |
| `stars`, `stay` | How many stars it visits, and how long it stays at each: `[least, most]`. |
| `max` | The most of this kind on the map at once. |
| `engage`, `siege` | The chance that it fires on something it meets, and for how long. |
| `convoy`, `survey` | The missions flown when it is caught attacking one (at a facility: the raid's `siege`). |
| `together` | The mission flown when another visitor is at the same place: one battle with both. |

Give the raid `chance: 0%`, or it comes as an ordinary raid as well.

**Prizes.** `capture_fits: {<ship class>: [{item, goodies}]}` is what a craft brought home by tractor ray holds, rolled like
`salvage_fits`. An item with `study: yes` cannot be fitted before a topic that `unlocks` it is known. An item without a
`cost` is never sold, and without a `prod_time` never made: such things come from captures only.

## `captures`

*App 0.22.125.* What is found in enemy craft taken in a won battle: those towed home, and those that ended it disabled, broken
down or [given up](reference.md#flightdisabled). Off without the key.

```yaml
captures:
  always: yes
  above: 50%
  parts:
    saucer: {death_ray: death_ray, shields: saucer_screen, engines: hum_engine}
  craft:
    raider_saucer: {parts: saucer, crew: dominion_pilot}
```

| Key | Default | Meaning |
|---|---|---|
| `always` | `no` | Every won battle brings them home. Otherwise only a mission whose outcome says `capture`. |
| `above` | 50% | A part comes home if **more** than this share of its hit points is left. |
| `parts` | none | Named lists that classes share. In a list: a beam, missile or [system](reference.md) id, and the item it becomes. Two like guns make two items. |
| `cells` | none | App 0.22.137: the name of a module [effect](#base_modules-and-base_types) that counts cells. Each prisoner needs one at the base; those without one are lost. Without the key there is room for all. |
| `expired`, `expired_many` | none | App 0.22.137: what the debriefing says when one prisoner, or several, had no cell. |
| `craft` | none | By ship class: its list in `parts`, and `crew`, the item its pilot becomes. A class that is not here yields nothing. |

A **prisoner** is an ordinary item without a price. Questioning one is a topic with `requires_item`, `uses_item`, `repeat` and `do`:

```yaml
research:
  question_pilot:
    name: Question a Dominion pilot
    size: 800
    requires: module_count(mind_scanner) >= 1
    requires_item: dominion_pilot
    uses_item: yes
    repeat: yes
    do: [intel(pilot_answers)]
```

The answers are an [`intelligence`](story.md#intelligence) table. In `default` each `once` entry says one line and sets a flag; an Archive entry
with `unlock: flag(<flag>)` holds the whole answer. An entry cannot start a mission itself: let it set a flag, and an event with
`when: flag(<flag>)` start it (`comrade` in `story.yaml`).

## Logistics

*App 0.9.0, plan items 4.14 – 4.17.* An optional layer of the strategy game: raw **resources**
are mined from **deposits** in star systems, **manufacturing centers** turn them into
**components** by **recipes**, and main bases build hulls from components. Nothing is shipped
on speculation: **demand pulls supply** up the chain, and automatic government **supply
convoys** carry each filled order along the lanes. **Survey ships** find out what a system
holds; **research stations** work on topics no ordinary base can. The design is
[Logistics: facilities and supply lines](../specification/design/logistics.md); requirements
R-STR-012 – R-STR-027.

**A campaign has logistics only if it defines at least one `facility_types` entry.** Without
one, every key below is ignored and the campaign plays as before (the `interceptor` campaign
has none, deliberately). The definition sections (`resources`, `components`, `recipes`,
`facility_types`, `research_sites`) layer across packs like any other definitions.

Amounts are plain numbers in the resource's unit. Mining `rate` is **per day**; everything
else in time takes the usual units (`24h`, `10d`).

### `resources` and `components`

| Section | Key | Type | Default | Meaning |
|---|---|---|---|---|
| `resources.<id>` | `name` | text | the id | Display name of a raw resource (mined). |
| | `unit` | text | empty | The unit shown after amounts (`t`, `kg`). |
| `components.<id>` | `name` | text | the id | Display name of a manufactured component. |

### `recipes`

`recipes: {<id>: …}` — what a manufacturing center makes.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `component` | id | the recipe's id | The component made. One recipe per component is used (the first). |
| `inputs` | mapping resource or component: amount | none | What one run consumes, taken from the center's store when the run starts. |
| `time` | time | 24 h | How long one run takes (at least 0.1 h). |
| `output` | number | 1 | How much one run makes. |

An input or output that is neither a resource nor a component is a load error.

### `facility_types`

`facility_types: {<id>: …}` — what the player may build in a star system.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `name` | text | the id | Display name. |
| `role` | `mining` / `manufacturing` / `research` | *required* | What it does. Another value is a load error. |
| `cost` | number | 0 | Build price, paid when ordered. |
| `time` | time | 10 d | Time to build; it works from then on. |
| `storage` | number | 500 | The most goods its store holds. Mining: extraction stops when it is full. Since app 0.19.0 manufacturing centers and research stations keep it too: they order only what fits, and a recipe starts only when its output fits ([Storage](#storage)). |
| `lines` | number | 1 | Manufacturing: recipes running at once. |
| `research_rate` | number | 0 | Research: work units an hour on its project. |
| `hub` | ship or object class | none | The battle object at the facility. Since app 0.20.0 it **stands in** for the site in its construction-strike defence, in the site's current [construction stage](#construction-stages-and-the-stand-in) (its model set should have those states). Without it, the defence mission's own object is shown, still in the right stage. A class that does not exist is a load error. |
| `placement` | condition | its role's rule | Where it may be built: a condition over the candidate `system` (app 0.19.0). Without it, its role's default rule. |
| `buildable` | bool | yes | App 0.22.126: `no`: the player cannot order one. |

**Where a facility may be built**: at most one facility of each type per system, where its
`placement:` holds — by default its role's rule (a surveyed system with a deposit for mining, a
surveyed research site for research, at most two lanes from a base for manufacturing). The
rules, the reserved names and examples are under
[Where a base or facility may be built](#where-a-base-or-facility-may-be-built). Until app
0.19.0 these were fixed rules in the code (DEV-049).

A mine's `storage` is shared out evenly among the deposits of its system, so that one nobody orders
from cannot fill it (app 0.22.114). When a deposit is exhausted, orders for it leave with what is
left, and the rest is ordered from another mine.

### `research_sites`

`research_sites: {<id>: {features: [<tag>, …]}}` — a site is any system whose `features` include
**all** the listed tags. Station-only topics name the site they need (below).

### On the map, hulls and topics

| Where | Key | Type | Meaning |
|---|---|---|---|
| A map system (`maps.<id>.systems.<id>`) | `deposits` | mapping resource: `{rate, reserve, body}` | What a mining facility there extracts: `rate` per day (default 1), `reserve` a number or `unlimited` (the default), `body` descriptive. An unknown resource is a load error. Only the **start map's** systems are read. |
| | `features` | list of tags | Matched against `research_sites`. |
| A hull (`hulls.<id>`) | `components` | mapping component: amount | What a main base builds one from (instead of money). An unknown component is a load error. |
| A topic (`research.<id>`) | `lab` | facility type | Only a facility of this type may research it; the topic is **not offered to bases**. Unknown = load error. |
| | `site` | research site | Only a station in a system meeting this site. Unknown = load error. |
| | `start_cost` | mapping resource or component: amount | Materials delivered **once** to begin; then research runs without further supply. |

### `logistics`

The supply settings (a global section).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `vessels` | number | 3 | Vessels in each supply convoy; each carries an even share of the cargo. |
| `cargo_capacity` | number | none (unlimited) | Goods **one vessel** carries (app 0.20.0, R-STR-026). A convoy carries `vessels` × `cargo_capacity`; a filled order larger than that leaves as **several convoys**, each with its own ambush roll. Without it (or 0) one convoy carries any order, as before app 0.20.0. Amounts of every resource and component count alike. |
| `ambush_chance` | fraction | 30 % | Chance, rolled when a convoy launches, that it will be attacked on its way; the point along its route is rolled then too. |
| `ambush_loss` | fraction | 35 % | Chance that each vessel of an ambushed convoy is lost when the ambush is auto-resolved (no `ambush_mission`, or the player lets it fight through). |
| `escort_fee` | number | none | App 0.22.85: what hired escorts cost for each convoy. With it the supply list has a switch, *Hire escorts*: while it is on, each convoy that leaves pays the fee, or goes without if the money is short. Without the key none are for hire. |
| `escort_guard` | fraction | 50 % | The part of an auto-resolved ambush's losses that hired escorts prevent (app 0.22.85). |
| `survey_attack_chance` | fraction | 25 % | Chance, rolled when a survey ship launches, that it is attacked — since app 0.20.0 **at the survey site**, on arrival ([Survey ships and their battle](#survey-ships-and-their-battle)). |
| `survey_mission` | mission id | none | The battle an attacked survey ship fights at the site (app 0.20.0). With it, the ship **waits** there and the clock stops: the player flies it or lets it be auto-resolved. Without it every attack is auto-resolved on arrival. The mission needs a protected role (`protect: true`) for the ship to [stand in for](#the-stand-in-rule); an unknown mission, or one without a protected role, is a load error. The default campaign sets `convoy_ambush`. |
| `survey_class` | ship or object class | none | The survey ship's class in that battle (app 0.20.0): **one** of it replaces the mission's first protected role. Without it the role keeps its own class and only its count becomes one. An unknown class is a load error. The default campaign sets `survey_ship`. |
| `survey_loss` | fraction | 50 % | Chance that an attacked survey ship is lost when its battle is **not flown** — auto-resolved, let be, or left early (app 0.20.0; before, a fixed 50 % in the code). |
| `survey_item` | item id | none | App 0.22.109: the item that **is** a survey ship. A survey then takes one from the base's store, and the ship flies back there after its report (to the nearest base if that one is gone). Give the player the first in `start.stock`, and give the item a price or a `prod_time`. Without the key survey ships are free and gone after the survey. |
| `survey_speed` | number | 900 | Survey ship speed, map units an hour. |
| `convoy_speed` | number | 500 | Convoy speed, map units an hour. `default`: 60 for both since app 0.22.135 (before, 900 and 450). |
| `carriers` | mapping | none | App 0.22.160: who carries the player's goods, and what it costs ([below](#supply-ships)). Without the key convoys are free and find themselves, as before. |
| `attacks_per_day` | yes/no | no | App 0.22.135: `ambush_chance`, `survey_attack_chance` and `trade.transports.ambush_chance` are for **each day under way** instead of for a trip: a trip of *h* hours is attacked with 1 − (1 − chance)^(*h* / 24). With `response`, a survey ship is then caught anywhere on its way out, and `tempo`'s peace after an alarm is asked for when the raiders would set out, not when the ship does. `default`: yes, with 18 %, 16 % and 4 %. |
| `construction_strikes` | `{from, max, chance, mission, setback}` | none | Enemy strikes on facilities under construction ([below](#construction-strikes), app 0.16.4). Without it there are none. Its `mission` needs a protected role too (a load error since app 0.20.0). |
| `construction_stages` | mapping model-set state: fraction | `{build_25: 0%, build_60: 60%, build_90: 90%}` (since app 0.20.1; 0.20.0 used 0 / 50 / 80 %) | The construction stages (app 0.20.0, R-STR-022): each **state of the hub's model set** with the progress it starts at. Listed in any order; sorted by where they start. A site shows the last stage it has reached, on the map and in its defence battle; when finished, the intact model. A value that is not a percentage is a load error. See [Construction stages and the stand-in](#construction-stages-and-the-stand-in). |
| `ambush_mission` | mission id | none | The battle flown when the player escorts an ambushed convoy (app 0.9.2). With it, an ambushed convoy **waits** where it is and the clock stops: the player flies its escort, and the share of the mission's [`cargo:`](missions.md#the-mission) role still aboard at the end is delivered — or lets it fight through (auto-resolved as below). Without it every ambush is auto-resolved. An unknown mission is a load error. The default campaign sets `convoy_ambush`. |

### How the chain runs

Every hour, after the rest of the hour step ([Architecture › Campaign](../implementation/architecture/campaign.md#logistics)):

1. **Demand at bases.** Each hull job not yet started needs its hull's `components`. What the
   base's store lacks, less what is already on its way, is **ordered** from the nearest ready
   manufacturing center (nearest by straight-line distance). A manufacturing center or research
   station orders no more than its store has room for (app 0.19.0).
2. **Mining facilities** extract each deposit of their system at `rate` / 24 an hour, until the
   store is full (`storage`) or the reserve runs out.
3. **Manufacturing centers** finish runs (the output goes into the store), then look at the
   orders they must fill: when the store plus the runs under way do not cover an order, a free
   line starts the component's recipe if its inputs are in store and (app 0.19.0) its output
   fits the store once they are used; if the inputs are not there, the missing ones are ordered
   from the nearest mining facility whose system has a deposit of them.
4. **Research stations** with a project first order its `start_cost`; when it is in store it
   is used up, and from then on the station adds `research_rate` an hour to the topic.
5. **Filled orders leave as convoys.** When a facility's store holds an order's amount, it is
   taken out and a convoy of `vessels` vessels leaves along the lanes for the order's base or
   facility. The ambush roll and point are decided now. With `cargo_capacity` (app 0.20.0) an
   order larger than `vessels` × `cargo_capacity` leaves as several full convoys and one with
   the rest, each rolling its own ambush: with 3 vessels of 40, an order of 100 is one convoy
   and an order of 300 is three, carrying 120, 120 and 60.
   With [`carriers`](#supply-ships) (app 0.22.160) steps 1 and 3 order from wherever goods arrive first, and orders for the same way
   share a ship.
6. **Convoys travel** at `convoy_speed`. At the ambush point each vessel may be lost
   (`ambush_loss`) and a message says how many; on arrival the surviving share of the cargo is
   delivered. A short delivery is simply wanted again: the next hour's demand orders the rest.
7. **Hull jobs** whose components are in the base's store start, using them up; the factory
   then works on them as usual.
8. **Survey ships** arrive. One that was attacked **waits at the site** for its battle when there
   is a `survey_mission`, or is lost with `survey_loss` at once when there is none
   ([below](#survey-ships-and-their-battle)); a waiting ship stays put until the player decides.
   Otherwise the system is **surveyed** and a message lists its deposits (with rates a day and
   the reserve, or *unlimited*), its features, the research sites it meets (reserves and
   features since app 0.16.2) and, since app 0.20.0, **which facility types it suits** — those
   whose [`placement:`](#where-a-base-or-facility-may-be-built) holds there now that it is
   surveyed.
9. **Construction strikes** (app 0.16.4, with `construction_strikes`): see below.

An order is placed only when a facility exists that can fill it: a base without a reachable
manufacturing center simply waits. Facilities report when they are complete.

### Supply ships

*App 0.22.160.* With `logistics.carriers` nothing of the player's moves from star to star for nothing, and a facility belongs to
no base: whatever lacks something gets it from where it **arrives first**, with a head start for the player's own places (`prefer_own`).

```yaml
logistics:
  carriers:
    fuel: cosmium
    own: {price: 250000, upkeep: 12000, delivery: 3d, resale: 50%, capacity: 120, speed: 60, burns: 1}
    hired: {fee: 5000, per_ly: 4000, capacity: 120, speed: 60}
    bundle: {part: 25%, wait: 24h, barred: 10d}
    prefer_own: 2d
```

| Key | Type | Default | Meaning |
|---|---|---|---|
| `fuel` | resource or item id | none | What the player's own ships burn. Without it they fly for nothing. |
| `own` | mapping | none | The supply ship the player can buy for a base or a facility. Without it there is none. |
| `own.price`, `own.upkeep` | money | 0 | What it costs once, and every month (its crew). |
| `own.delivery` | time | 0 | How long it takes to come after it was bought. |
| `own.resale` | fraction | 50 % | The part of the price that selling it brings. |
| `own.burns` | number | 1 | Units of `fuel` for each light year with cargo. Flying empty burns none. |
| `hired` | mapping | none | Ships for hire. Without it there are none. |
| `hired.fee`, `hired.per_ly` | money | 0 | What a trip costs, and what each light year adds. |
| `capacity` | number | `vessels` × `cargo_capacity` | In both: units one ship carries. More goods take more ships. |
| `speed` | number | `convoy_speed` | In both: map units an hour. |
| `bundle.part` | fraction | 25 % | Automatic orders for the same way leave together, once they fill this part of a ship … |
| `bundle.wait` | time | 24 h | … or once the first of them has waited this long. Transfers by hand leave at once. |
| `bundle.barred` | time | 10 days | An automatic order that the player cancels is not given to the same place again for so long. |
| `prefer_own` | time | 0 | The player's own goods are taken before bought ones, unless they would come this much later. 0: whatever is there first. |

Light years are map units × the map's `unit_ly`, along the lanes on the chart.

**Which source.** A job's missing parts and a facility's materials come from the place they arrive from first, the cheaper of two that
are equally fast (within an hour): a store in the same system (at once and free), another base, mine or center of the player's (counting the
time to dig or to make the goods, to wait for company and to fly), a company (`trade`), Earth. Two rules narrow that. A base gives away
only what its own jobs do not need, and nobody hires a ship for more than the goods cost to buy. Capital ships and research
stations are never emptied for others.

**Which ship.** The idle own ship that delivers soonest, its flight to the goods included; a hired one if that is there more than an hour sooner, or
if there is no fuel. The fuel is taken when the ship loads: where it loads, else at its home, else at its goal. An own ship makes one trip
at a time and flies back. It counts as **one** vessel: an auto-resolved ambush either takes it, cargo and all, or does not. A hired one is a
convoy of `vessels` vessels. Escorts (`escort_fee`) work for both.

**On arrival** goods that find no room wait aboard and try again every day. If the goal is lost, they go to the player's nearest base; if it was a
capital ship that has sailed, after a day. Nothing leaves a place under attack.

The player's page is made with the list `transfer`, the list `shipments` and the actions and values `origin`, `destination`, `swap`,
`carrier` ([Screens](screens.md)). Saves from before the key was set load: goods under way arrive, open orders are filled by the new rules.

### Construction strikes

`logistics.construction_strikes` (app 0.16.4, R-STR-023) lets the enemy strike a facility while
it is being built:

| Key | Type | Default | Meaning |
|---|---|---|---|
| `from` | fraction | 50 % | Construction progress from which a site can be struck. |
| `max` | number | 3 | Strikes at most per **location** (all facilities in one system together). |
| `chance` | fraction | 10 % | Chance per day for each eligible site. |
| `mission` | mission id | none | The defence the player flies (`construction_defence`). None: every strike is let be. |
| `setback` | fraction | 25 % | A strike not flown sets construction back this share of the facility type's `time`. |

```yaml
logistics:
  construction_strikes: {from: 50%, max: 3, chance: 12%, mission: construction_defence, setback: 25%}
```

Each hour every site past `from` whose system has had fewer than `max` strikes rolls
`chance` (per day); one strike at a time stops the clock with a prompt:

- **Fly the defence** — the `mission` with the first ready craft: a **win** beats the strike
  off; a **loss** destroys the site (removed with its orders); a retreat or draw counts as not
  flown. The mission's own outcome actions apply too.
- **Let it be** — or no ready craft, or no `mission` — the strike sets the site back by
  `setback` × its build time.

Every strike counts towards `construction_attacks(<system>)` (saved).

### Attacks that cross the map

*App 0.22.103.* Without `logistics.response`, an attack on a convoy, a survey or colony ship or a facility stops the
clock and the battle is flown on the spot. With it, raiders fly there, and so must help:

| Key | Type | Meaning |
|---|---|---|
| `raid` | raid id | The [raid](#raids) the attackers are on the map: their name, speed, and the battle when they are met on their way. An unknown one is a load error. Give it `chance: 0%` when it should come only this way. |
| `warning` | hours | How long before they arrive they are seen. |
| `wear` | fraction | The share of what they attack that goes each hour. At nothing it is destroyed. |
| `disabled` | fraction | A facility with less than this left does no work. |
| `repair` | fraction | The share a facility mends each day once left alone. |
| `repair_cost` | fraction | What mending all of it costs, as a share of its price. |

```yaml
logistics:
  construction_strikes: {from: 50%, max: 3, chance: 12%, built: 0.6%, mission: construction_defence, setback: 25%}
  response: {raid: strike_force, warning: 4h, wear: 7%, disabled: 50%, repair: 12%, repair_cost: 40%}
```

- `construction_strikes.built` is the chance per day that a **finished** facility is attacked (default 0 %). It needs `response`.
- Which battle is flown still comes from `ambush_mission`, `survey_mission`, `construction_strikes.mission` and the colony
  ships' mission. The protected ship starts it with the hull it has left.
- A facility's `condition` is saved. `interceptor` sets no `response`: it keeps the original's behaviour.

### `corporations` and `trade`: other builders

App 0.22.107, optional. A **corporation** owns mines and factories on the same map, buys materials,
makes only what is its own trade, and sells it to the player, the market and pirates. A campaign
without `corporations:` has none of this, and purchases keep their price and `delivery_time`.

```yaml
corporations:
  belt_mining: {name: Belt Mining Co., trade: Ore and metals, money: 500000, income: 90000,
                max_sites: 4, start: [{facility: mining_facility, system: ajax}]}
  vulcan: {name: Vulcan Armaments, trade: Guns and rockets, money: 600000, income: 150000, rate: 10,
           makes: {blaster: 4, seeker: 24}, start: [{facility: manufacturing_center, system: cinder}]}
relations: {start: {belt_mining: 0, vulcan: 0}}      # the standing, in story.yaml
```

| Key of a corporation | Default | Meaning |
|---|---|---|
| `name`, `trade` | id, empty | What it is called, and what it does in a few words |
| `money`, `income` | 0 | Money at the start, and what its business elsewhere brings in every 30 days |
| `makes` | none | `item: stock it likes to have`. Without it the corporation is a mining company |
| `rate` | 10 | Work an hour in one of its factories, against the items' `prod_time`. A low rate makes a slow specialist |
| `max_sites` | 3 | The most sites it will own |
| `start` | none | `{facility, system}` of its first sites. Without any it begins with an office on Earth and builds when it can |

A factory makes the item it is shortest of, among those the player has researched. Materials come from
a corporation's mine by convoy, or from Earth when nobody here digs them. The item's
`components` (through their `recipes`) say what goes into it.

| Key of `trade` | Default | Meaning |
|---|---|---|
| `rival` | the enemy | What the side a corporation may go over to is called |
| `<company>.color` | white | App 0.22.120: `[r, g, b]` of its ships on the map; `logistics: {color}` is the player's |
| `peace` | 0 | How long after the start nobody attacks the corporations. Their sites are never attacked while being built |
| `materials` | none | `resource: price of a unit` |
| `swing` | 30% | How far a price moves with stock and demand |
| `reputation` | 20% | The discount at the best standing, and the surcharge at the worst. `default` has 40% (app 0.22.152) |
| `refuses_below` | never | App 0.22.152: below this reputation a corporation sells the player nothing, see [Refusal](#refusal) |
| `selling` | off | App 0.22.119: what the player's goods fetch moves, see [Making to sell](#making-to-sell) |
| `demand_fade` | 10d | The time in which half of a demand, or of a glut, is forgotten |
| `sales` | 10% | Chance a day that one of an item is sold on the open market |
| `earth` | `{price: 125%, time: 5d}` | Purchases that no corporation here has in stock. Craft always come from Earth, at their list price |
| `freight` | none | App 0.22.120: `{stock: 40, load: 10}`: a works keeps so many units of each material it uses, and sends for a `load` when that much is gone. Without it, only what the next item needs is carried |
| `earth.gate` | none | App 0.22.120: `{system, carrier, color, text}`: ships from Earth appear at this system and fly the lanes from there; `sales` go out through it. Its lanes are known from the start |
| `earth.until` | none | App 0.22.161: a campaign flag. Once it is set, [Earth is out of reach](#cut-off-from-earth) |
| `earth.gate.lost` | none | App 0.22.161: `{name, text}`: what the gate's system is called, and what its box says, from then on |
| `transports` | `{speed: 200, unload: 1h, ambush_chance: 5%}` | Purchases from stock, and the convoys with their materials |
| `supply_from_earth` | no | App 0.22.156: what no company has in stock for a job comes from Earth, instead of waiting for a maker |
| `supply_jobs` | no | App 0.22.116: the companies supply the player's workshops, see [Parts for the workshops](#parts-for-the-workshops) |
| `standing` | `{defended: 10, lost: -10, battle_won: 1, battle_lost: -2}` | Changes of standing. The first two are for the owner of the site or convoy, the others for every corporation |
| `pirates` | none | `raid`, `base_raid` (raid ids), `fee`, `below` (the standing under which they are hired against the player), `against_player` and `against_rivals` (chances a day), `buys` (chance a day that pirates buy) and `share` (of the stock) |
| `fighters` | none | `cost`, `max` at a site, `chance` a day for each attack suffered, `repel` and `loss` (chances an hour under attack), `guard` (damage each prevents) |
| `expand` | `{chance: 5%, money: 1.3, reach: 5000}` | Building: chance a day when there is a need, money it must have as a multiple of the cost, distance from a base |
| `defection` | 0 | Added to the rival's aggression when one changes sides |
| `hangar` | none | What the rival gives it then: see below |


#### Science stations that belong to nobody

*App 0.22.126, optional.* One of the `corporations` may be a neutral **science consortium**. Its stations are facilities of a type with `buildable: no`, are
unknown to the player until a probe or survey ship has looked at the system (or they call for help), and trade with nobody. Its money never runs out.

```yaml
# resources/default/strategy/logistics.yaml
science:
  corporation: consortium
  voyages: {every: 4d, stay: 30h, freighters: [0, 3]}
  freight: {every: 30h, goods: cosmium}
  escorts: {max: 2, time: 12d, repel: 5%}
  ship: {refinery: 5, factory: 5}
  attacks:
    every: 8d
    chance: 60%
    warning: 12h
    ships: 35%
    raids:
      - {raid: science_raid, boards: yes, weight: 3}
      - {raid: voyage_raid, ships: yes, weight: 3}
  fall: {chance: 10%, rebuild: 20d, boardings: 3, raid: turned_station}
```

| Key | Meaning |
|---|---|
| `corporation` | Which one it is. Its `start` sites are its stations |
| `voyages` | Every so often the one research ship goes from a station to a star that is drawn by lot, works there for `stay`, goes on to another station and leaves the map. `freighters`: how many go along, least and most |
| `freight` | Every so often a load: ore from a mine, parts from a factory, or from station to station |
| `escorts` | Rockets it builds, one at a time, and keeps up to `max`. Each drives attackers off with the chance `repel` an hour, and flies in the battle (the mission's `guards`) |
| `ship` | A lost research ship is built again from this many loads that arrive from mines and from factories |
| `attacks` | Every so often, with a `chance`, one of `raids` appears `warning` before it strikes. `ships` is the part that goes for the research ship. The raid's `siege` (stations) or `ambush` (ships) is the battle; `boards: yes` means it wants the people |
| `fall` | Nobody came: with `chance` the station is a wreck, rebuilt in `rebuild`; otherwise a raid that `boards` counts as one boarding. After `boardings` of them the station changes sides, and `raid` stands for it on the map until it is freed |

What a battle for a station means: **win**, it is saved; **draw**, it stands but was boarded; **lose**, it is a wreck. An attack on its ships that nobody
meets succeeds, unless the escorts drive it off. The rewards for saving a station are the mission's: the default campaign gives money most often, then a
page for the Archive, then `finish_research` ([`station_thanks`](story.md#intelligence)).

#### Making to sell

*App 0.22.119, `trade.selling`.* Without it the player gets an item's `sell_price`, always. With it one fetches

`sell_price × (1 + swing × (shortage + demand − glut))`

- `shortage` runs from −0.5, when the shelves of the corporations that make it are full, to 0.5, when they are empty.
- `demand` (0 to 1) is what has been bought lately.
- `glut` (0 to 1) is what the player sold lately. Each one sold lowers the price of the next, in one sale too.

| Key | Default | Meaning |
|---|---|---|
| `glut` | 20% | How far selling a full stock (the number in the makers' `makes`) fills the market |
| `stock` | 10 | A full stock of what no corporation makes, salvage for instance |
| `materials` | 100 | App 0.22.156: a full stock of a raw resource, in units |
| `below_purchase` | 95% | The most one fetches, as a share of what one costs to buy now, so that nobody gains by buying to sell |

An item's `sell_floor` comes last. Keep `labour` plus parts well below `sell_price`, and `sell_price` below 80 % of `cost`.

```yaml
trade:
  selling: {glut: 20%, stock: 10, below_purchase: 95%}
items:
  blaster: {cost: 40000, sell_price: 32000, sell_floor: 105%, labour: 7000, components: {ray_emitter: 1}, prod_time: 300}
```

#### Parts for the workshops

App 0.22.116, with `trade.supply_jobs: yes`. What a job at the player's workshop lacks is ordered by itself, from
the first of these that has it:

1. the player's own mine or manufacturing center, if that can get what it needs itself;
2. a corporation with the part in stock;
3. a corporation that makes it: the order goes before everything the factory makes for its own shelves;
4. Earth, at the dearer price and time of `trade.earth`.

With `trade.supply_from_earth: yes` (app 0.22.156) a job does not wait for step 3. What is on a maker's bench already is counted, and the
rest comes from Earth at once: parts for as many units as the workshop makes while they travel, and one more, as far as money and
room in the store allow.

#### Cut off from Earth

App 0.22.161. `trade.earth.until: <flag>` names a campaign flag. A story action sets it (`set_flag(gateway_fallen)` in the default campaign,
as part of an event's [`settled`](story.md#events)), and from then on

- nothing can be bought from Earth: goods, craft and capital ships. What no company here has in stock reads UNAVAILABLE;
- the companies sell nothing there and get no ore from there; the gate is off the map, and no colony ship comes;
- a company that makes things and has no factory here builds one, and a mining company opens a mine for each raw material nobody
  digs, one after the other, however far it is and however little money it has;
- what had already been paid for still arrives, and pilots can still be hired.

A company that refuses to sell, or has changed sides, is not replaced by anybody: then only the player's own works make its goods.

**Raw materials as wares** (app 0.22.156). An item with the id of a resource and a `cost` is on the market: it comes from the
stores of the mines, else from Earth. What supply convoys brought to a base, resources and components alike, can be sold and sent
when an item has its id. Give it the price it has in `trade.materials`. **Add new items after all others**
(`default` has them in `strategy/wares.yaml`, read last): saved games know items by their place in the list.

A part is an item with the id of a component, a `cost`, and a place in some corporation's `makes`:

```yaml
items:
  ray_emitter: {name: Ray emitter, cost: 15000, sell_price: 4000, prod_time: 60, components: {gold: 2, dilithium: 1}}
corporations:
  vulcan: {makes: {ray_emitter: 8, blaster: 4}}
```

A corporation keeps a part in stock only while the player can make something that needs it. The Works screen says what the parts still
to come will cost, and each waiting job says where they come from.

**Standing.** It is a [relation](story.md) under the corporation's id, from -100 to 100. The player
sees it as a reputation of 0 to 100, with 50 neutral. At 0 the corporation changes sides for good.

#### Refusal

*App 0.22.152.* With `trade: {refuses_below: 10%}` a corporation whose reputation (0 to 100 %) is lower sells the player nothing. An item is
**unavailable** when *every* corporation that makes it refuses: Earth does not send it either, as an order or as a part for a workshop. The
market says *UNAVAILABLE* and who refuses, and a waiting job names the company. A raw material is unavailable while the only mines here that dig it belong to
companies that refuse. As before: items no corporation makes, craft, and what a corporation makes that has **changed sides** (Earth
sends it). The player is told once when a corporation stops selling and once when it starts again. Battles won, sites defended and the
monthly drift all bring trust back. Without the key they always sell.

**The hangar** of one that changed sides: `raid` stands for it on the map (give it `stays:` and
a mission to destroy it; winning removes the hangar and the site), `transfer` is the flight that brings craft,
`attack` and `base_attack` are the raids it sends. `time` is how long it takes to build, `every` and `trip` how
often a transfer leaves and how long it flies, `capacity`, `brings` and `flight` count craft, `chance`
is the chance of an attack a day. It starts **empty**: only craft that arrived can attack, and a transfer or
an attack that the player shoots down is lost to it. A corporation without a site is given one.

A raid may name a `siege:` mission, flown when it is attacking a facility, in place of
`construction_strikes.mission`. The default campaign's hired raiders use it.

On a screen, the list source `corporations` shows them all; the `market` list's detail text says who has an
item, at what price and how soon.

### Construction stages and the stand-in

*App 0.20.0, R-STR-022.* A facility under construction passes through **stages**, each a
**state** of its hub's model set (the meshes and debris of [Looks](looks.md) — the default
facilities have `build_25`, `build_60` and `build_90`). `logistics.construction_stages` names
them with the progress each starts at:

```yaml
logistics:
  construction_stages: {build_25: 0%, build_60: 60%, build_90: 90%}   # the engine default too (app 0.20.1)
```

Progress is `1 − (time left / the type's time)`, so a strike's `setback` can move a site back a
stage. A site is in the **last stage whose start it has reached** (below the first start,
the first stage). A pack may name its own states and any number of them —
`{frame: 0%, top: 70%}` gives two stages — but every facility type's hub then needs those states
in its model set. Leave the key out for the default three.

Where the stage shows:

- **On the strategy map** a facility under construction (a grey diamond) has one small **pip**
  per stage underneath, the stages it has reached filled in orange; a finished facility (an
  orange diamond) has none.
- **On the Supply list** a building facility reads *building, stage 2 of 3, 6.5 days*.
- **In the construction-strike defence**: the struck facility **stands in** for the mission's
  first protected role — as its type's `hub` class, in its current stage. The default
  `construction_defence` therefore shows the mining facility, manufacturing center or research
  station that was actually struck, at 25, 60 or 90 % built, instead of always its own research
  station at 60 % (before app 0.20.0). A type without `hub` keeps the mission's own class, in
  the site's stage.

#### The stand-in rule

Two campaign battles put a strategy-layer object into a ready-made mission: a **struck
construction site** (`construction_strikes.mission`) and an **attacked survey ship**
(`survey_mission`). The object stands in for the mission's **first protected role** — the first
role, in the mission file's order, with `protect: true`:

| What stands in | Class | Model-set state | Count |
|---|---|---|---|
| A struck construction site | the facility type's `hub` (else the role's own) | its construction stage | the role's own |
| An attacked survey ship | `survey_class` (else the role's own) | the role's own | **one** |

The rest of the mission is unchanged: the role keeps its id, so objectives and conditions that
name it (`destroyed(site)`, `cargo(clippers)`) now mean the stand-in; later protected roles keep
their own classes. The change is made on a **copy** of the mission for that battle only — the
same mission flown from the launcher or the simulator, or the next campaign battle, is the
original. A mission named by either key must have a protected role: `--check` reports
*logistics.survey_mission: mission 'x' has no protected role (protect: true) to stand in for*
(and the same for `logistics.construction_strikes.mission`). When writing such a mission, make
the role the stand-in replaces the first `protect: true` role and keep its objectives about that
role.

### Survey ships and their battle

*App 0.20.0, R-STR-021 (decision D3).* A survey ship is rolled for attack at launch
(`survey_attack_chance`); the attack happens **at the survey site** when it arrives.

- **With `survey_mission`** the ship stops at the site (the message *Survey ship under attack
  at &lt;system&gt;*) and the clock stops with the **Survey ship attacked** prompt:
  - **Fly the escort** — the first ready craft flies `survey_mission`, with one `survey_class`
    standing in for the mission's first protected role ([the stand-in rule](#the-stand-in-rule)).
    A **loss** loses the survey ship; leaving early (a **retreat**) settles it as if not flown;
    any other result — a win, a draw, or even the player's craft destroyed — means it got away,
    and it reports. The mission's outcome actions apply for every result but a retreat.
  - **Let it be** (or no ready craft) — the ship is lost with `survey_loss`, else it reports.
- **Without `survey_mission`** the attack is settled on arrival: lost with `survey_loss`, else
  it reports.

A ship that got away reports as usual with *(after fighting off an attack)*; a lost one leaves
the message *Survey ship attacked and lost at &lt;system&gt;*, and the system stays unsurveyed
(survey again). A ship waiting at its site is saved (`held`).

**The report** (every survey) ends with the facility types the system now suits:

```text
Survey of Ajax: Cosmium 6/day (1800 in reserve), Iron 20/day (unlimited); features: none; research site: none; suits: Mining facility, Manufacturing center
```

(The default campaign's Ajax, from its own data.) A type is listed when its
`placement:` condition — or its role's default rule — holds for the system at that moment, so a
rule that depends on other things (money, bases, lanes) can change later; the Supply list's
*Build* rows always give the current answer.

The default campaign's survey ship is the `survey_ship` class (`rules/logistics.yaml`, text keys
`ship.survey_ship.name` and `.desc`, model set and debris in `rules/looks.yaml`, the model
generated by `tools/default_assets/models.py`): a light Guard hull with a sensor dish and **two
sample containers** (`supply_pod` modules), behaviour `supply_run`. Its `survey_mission` is the
[convoy ambush](missions.md#the-convoy-ambush-app-092): the survey ship replaces the two
clippers (`clippers`, the first protected role), so the grapplers go for its two containers and
it wins by jumping out with cargo aboard. The mission's optional objective *both clippers*
(`count(clippers) == 2`) cannot be met by one ship.

### The player's orders

On the strategy screen's **Supply** tab ([User guide › Campaign](../user-guide/campaign.md#supply)):

- **Survey** the chosen system from the current base — it must be within that base's sensor
  range (hub plus `sensor_range` effects), not already surveyed and with no survey ship on its way there. With
  `logistics.survey_item` the base must have a survey ship in store.
- **Build** a facility of any type in the chosen system, paying its `cost` (the row says why
  not when it is not allowed).
- **Research here**: on a finished research station, start a station-only topic whose `lab`
  is its type, whose `site` its system meets and whose `requires` holds.

### Research stations and station-only topics

```yaml
research:
  theremin_shielding:
    name: Theremin shielding
    size: 24000
    requires: research(heat_rays)
    lab: research_station        # only this facility type researches it
    site: nebula_lab             # only in a system meeting this site
    start_cost: {cosmium: 20, dilithium: 2}
```

The topic's progress is shared with the rest of the tree: when it reaches `size` it is known,
like any other topic, and its `unlocks` apply.

### The default campaign's logistics

`resources/default/strategy/logistics.yaml`: four resources (iron, gold, cosmium, dilithium),
three components (hull plating, rocket motors, ray emitters) with a recipe each, the three
facility types (mining facility, manufacturing center, research station), two research sites
(`nebula_lab`, `pulsar_array`), deposits in every one of the Reach's six systems and two features, the
components of all five hulls and the two probes, and two station-only topics (`theremin_shielding`,
`pulsar_navigation`). Every hull of the default campaign is therefore built from components:
a Guard player who wants more craft must survey, mine and manufacture first. Since app 0.20.0:
`cargo_capacity: 40` (a convoy of three carries 120), the survey battle (`survey_mission:
convoy_ambush`, `survey_class: survey_ship`, `survey_loss: 50%`) and the default
construction stages spelled out; every facility type names its own hub (`mining_facility`,
`manufacturing_center`, `research_station`).

### Not built yet

Convoy ambushes can be **flown** since app 0.9.2 (`ambush_mission`; the battle is described in
[Missions › The convoy ambush](missions.md#the-convoy-ambush-app-092)), construction sites are
struck since app 0.16.4 ([above](#construction-strikes)), and since app 0.20.0 cargo capacity,
construction stages and the survey battle are built. Not built: facility fighter pools and
escorts (R-STR-025), captured cargo and enemy supply depots (R-STR-020), third-party convoys
(R-STR-027) and facility upgrades. `placement:` conditions and storage at every facility are
built since app 0.19.0.

## The `interceptor` campaign from the player's data

*App 0.8.0, plan item 4.12.* The X-COM campaign's strategy layer is built from the player's
own `GameSettings.ini` and `Interceptor.exe`; the pack holds **no values** from them.

- `tools/interceptor_strategy.py` (Python, standard library) reads the player's files and
  writes `packs/interceptor/strategy/references.yaml`: the **tech-id table** (`tech_ids:`) and
  `inherit: original:GameSettings.ini/<section>` references for 71 research topics, 55 items and
  34 X-COM base modules — section names and ids only. Run it on the player's data and review
  the diff:

  ```sh
  python3 tools/interceptor_strategy.py resources/xcom-cd/Game/ProgramFiles \
      > packs/interceptor/strategy/references.yaml
  ```

- The tech-id numbering is the numbered topic list in a comment of the player's
  `GameSettings.ini` (`00 ACCUMULATOR_SHIELDS` … `73 VECTOR_CONTROL_THRUSTERS`): the executable
  indexes its topic records by it and its loader is called with that index (*verified* from the
  executable, app 0.22.3). A numbered name maps to the `R_<NAME>` section; numbers without a
  section (the minefield placeholders 21/32/41, the alien craft and modules from 74, and 127,
  "special": an artefact must be recovered) are left out of conditions. With it, 4 `Prereq`
  links point to a topic of a higher `Level`, as in the original's own data. Up to app 0.22.2
  the tool read a 12-byte table in the executable whose third field is a databank entry number,
  not the tech id; that shifted every id from 4 on by one and made 16 topics unreachable.
- `packs/interceptor/strategy/campaign.yaml` is written by hand on top: a generated **Frontier**
  map, **downlink** research (`research_model.rate` from the three downlink module types,
  switching loses progress), hulls inheriting `Ship_IntType1` – `Ship_IntType3`, missile
  `rounds`, module groups and effects, the X-COM base type, corporate funding, raids flying the
  original mission types, pilots and scores. `economy.cost_scale: 1000` and
  `economy.module_time: days` adapt the original's units; `start.money_from` reads the starting
  treasury for the chosen difficulty. **Every estimate is marked `DERIVED`** in the file
  (DEV-050): the start, the map's size in systems, delivery, salvage, hull speeds, rounds, module
  groups and effects, the base type's cost and hub sensor range, funding and raids. Pilot rules
  and score points are authored values too.
- Research has no authored `unlocks`: items, hulls and modules are gated by their own
  `TechRequired` through `tech_ids`.

It has **not been play-tested**. A six-month `--strategy-soak` with the automatic player
researches 4 of the 71 topics on the starting base's one downlink (the default campaign: 14 of
16) and fights one battle (app 0.19.0, main `c28fc2c`), so the research pace in particular needs
the developer's judgement.

## Rules of the original, off by default

App 0.22.117. The review of *X-COM: Interceptor* against its program brought these keys. A campaign that does
not set them plays as before; the `interceptor` pack sets them all, with the evidence beside each. The value in
brackets is what holds without the key. `<id>` stands for a name of yours, `[]` for each entry of a list.

| Key | What it does |
|---|---|
| `ships.<id>.kill_points` | added to the kill points of the pilot who shoots it down (by default by its kind) |
| `objects.<id>.kill_points` | added to the kill points of the pilot who shoots it down (by default by its kind) |
| `start.clustered` | generated maps: the first system (s0) is among near neighbours in a random half of the map (no) |
| `maps.<id>.box_clicks` | one click on a squadron opens its orders, a double click an object's box, and no click moves the map (off) |
| `maps.<id>.name_list` | app 0.22.118: a click where several things of the map overlap lists their names to choose from (off: the nearest is chosen) |
| `maps.<id>.lose_contacts` | app 0.22.118: a contact that no sensor reaches any more is lost again. A squadron after it flies on to where it was last seen and asks for orders; when it is found again an alert says so (off) |
| `research.<id>.opened_by_item` | items (any of them) that open it whatever it requires, once one is recovered and while one is in stock |
| `shipments.replace` | time until a freighter shot down is replaced (0) |
| `shipments.refund_no_room` | goods with no room on arrival go back for their price (off: they wait) |
| `shipments.lost_score` | score for a freighter lost: [player, rival] ([0, 0]) |
| `manufacture.pay_order` | an order is paid whole when placed, the unmade rest refunded on cancelling (off: unit by unit) |
| `outposts.growth.per_base` | by difficulty level: [outposts per base, how far one month may pass that]; none are founded above it (levels past the list: no such limit) |
| `outposts.sensors` | how far an outpost's sensors see, in map units (0) |
| `outposts.fallen` | out of use for this long after it fell |
| `outposts.fallen.outpost` | an outpost |
| `outposts.fallen.platform` | one of its platforms |
| `outposts.fallen_score` | app 0.22.124: score when a place falls, `{outpost, platform: [player, rival]}` (0) |
| `outposts.fallen_penalty` | app 0.22.124: taken off the player's total as well, `{outpost, platform}` (0) |
| `outposts.stations` | what defends them in an off-screen battle (`auto_resolve.undefended`) |
| `outposts.stations.outpost` | its station |
| `outposts.stations.outpost.class` | the ship class whose hull and shields it has |
| `outposts.stations.outpost.attack` | attack C, drawn from [from, to] |
| `outposts.stations.outpost.defence` | defence D, likewise |
| `outposts.stations.outpost.offence` | offence A, likewise |
| `outposts.stations.outpost.evasion` | evasion B, likewise |
| `outposts.stations.platform` | its station |
| `outposts.stations.platform.class` | the ship class whose hull and shields it has |
| `outposts.stations.platform.attack` | attack C, drawn from [from, to] |
| `outposts.stations.platform.defence` | defence D, likewise |
| `outposts.stations.platform.offence` | offence A, likewise |
| `outposts.stations.platform.evasion` | evasion B, likewise |
| `outposts.judged_first` | outposts come, go and are re-funded before the month is paid (off) |
| `hulls.<id>.fixed` | slot kinds whose item can be exchanged but not taken out |
| `base_types.<id>.replaces` | groups whose new module replaces the old at full price |
| `base_types.<id>.prefer` | the modules a template's group takes first, best first (then by price) |
| `base_types.<id>.storage_limited` | a hub storage of 0 means no room, not no limit (off) |
| `pilots.fee_year_less` | hiring costs the recruit's pay for a year less this, in place of recruit_fee |
| `pilots.pool_per_outpost` | candidates per outpost, at most pool, made up as they are hired (0: pool, new each month) |
| `pilots.promotion` | every pilot who comes back rises when kill points / missions + missions is above the next rank's figure |
| `pilots.promotion.stats` | stat: [by the new rank] or {add: [by the new rank], times: stat} |
| `pilots.promotion.stats.<id>.add` | by the new rank |
| `pilots.promotion.stats.<id>.times` | a stat: the gain x stat / 100, truncated |
| `pilots.promotion.health` | [from, to]: added to the health and its maximum |
| `pilots.rescue` | a pilot shot down: survives by the survive chance, or is brought home only from a won battle |
| `alien_bases.start.queued` | ships each base has queued (0) |
| `alien_bases.remembered` | a place once seen stays on the map (off) |
| `alien_bases.queue.all` | every base queues, not only the first ones (off) |
| `alien_bases.raids.else_outpost` | no target yet: any outpost (0) |
| `alien_bases.raids.else_outpost_per_level` | + per level (0) |
| `alien_bases.raids.else_base` | still none: any base (0) |
| `alien_bases.raids.else_base_per_level` | + per level (0) |
| `alien_bases.raids.else_base_after` | ... after this month (0) |
| `auto_resolve.undefended` | raiders at a place nobody defends fight its station, and a place whose station falls is lost (off) |
| `auto_resolve.status` | what is told while a place is under fire: four texts, for the first hit on its hull and for each quarter lost after it; {place} or %s (nothing) |
| `auto_resolve.status.base` | of a base |
| `auto_resolve.status.outpost` | of an outpost |
| `auto_resolve.status.platform` | of one of its platforms |
| `craft_damage.rounds_spent` | missiles fired are gone; landing craft reload from their base's store (off: always full). `in_flight` (app 0.22.150): they are missing until the craft is home, and cost nothing |
| `craft_damage.shields_recover` | shields are full again before the next battle, away from home too (off; app 0.22.150) |
| `craft_damage.parts` | damaged guns, launchers and systems stay damaged until repaired at home, at `repair_per_day`; a craft whose engine is destroyed is towed home, takes no orders, and starts again when every part is half whole (off; app 0.22.150) |
| `craft_damage.banks_on_landing` | shields and armour are full as soon as the craft lands (off) |
| `words.ask_switch` | asked before a topic is left whose progress would be lost, `%s` or {topic}: the topic (empty: not asked) |
| `words.ask_buy` | asked before a purchase or production order is placed (empty: not asked) |
| `words.ask_sell` | asked before the goods on the form are sold (empty: not asked) |
| `words.ask_dismiss` | asked before the pilots on the form are dismissed (empty: not asked) |
| `words.ask_build` | asked before a base module is ordered; %s: the module, {cost}, {days}, {base} (empty: not asked) |
| `words.ask_replace` | asked before a module takes the place of another (base_types.replaces); {group}, %s: the new one (empty: not asked) |
| `words.ask_leave_form` | asked before a page is left with goods still on its order form (empty: they are dropped) |
| `words.ask_reassign` | asked before a pilot leaves their craft for another, `%s`: the craft (empty: not asked) |
| `words.ask_dismantle_base` | asked before a base is dismantled, `%s`: the base (empty: a plain question) |
| `words.cannot_remove` | why an item of a hull's `fixed` slots stays |
| `words.lost_contact`, `words.reacquired`, `words.last_known` | the boxes of `lose_contacts` and the button that lets the squadron fly on (app 0.22.118) |
| `words.none_chosen`, `words.part_loaded` | a mission launched without craft; a rack that could be loaded only in part (empty: nothing is said) (app 0.22.118) |
| `words.outpost_place` … `words.outpost_gone` | the lines about the chosen outpost (app 0.22.118) |
| `words.attack_text` | the alert when raiders engage a place nobody defends; what follows is one of the next three |
| `words.attack_base` | a base; {place} or `%s` |
| `words.attack_outpost` | an outpost; {place} or `%s`: its system |
| `words.attack_platform` | one of its platforms, likewise |
| `words.ask_drop_fit` | asked before a saved configuration is deleted (empty: not asked) |
| `clock.calendar_months` | months end with the calendar's, not every 30 days (no) |
| `economy.dismantle_sells` | app 0.22.124: a dismantled base's stock and craft are sold, its hub brings nothing and goods on their way are paid back (off: they move to other bases) |
| `economy.craft_equipment` | share of what it comes fitted with that is added to a new craft's price (0 %) |
| `economy.parts_lost` | app 0.22.123: beams, launchers and shield generators destroyed in battle leave the craft's slots and have to be replaced in the hangar; until then not even the basic issue flies there (no). Their hit points: `beams.<id>.hit_points`, `missiles.<id>.launcher_hit_points` |
| `economy.craft_sale` | what a craft sells for: [share of its hull's cost, share of its equipment's] (not sold) |
| `economy.order_limits` | app 0.22.118: a quantity on an order form stops where the money or the room does; the step beyond is undone with the sound `ui_refuse` (off: the order is refused when it is placed) |
| `events.<id>.latest` | checked daily: once it holds the event fires for certain, whatever `check`, `when` and `chance` say |
| `plans.<id>.stages[].topic` | with `container`: the topic (hidden until then) a captured piece of the stage opens |
| `plans.<id>.stages[].ship_when` | finished pieces wait for this before they are shipped (`rebuild`) |
| `plans.<id>.stages[].half_until` | until this holds only half of the stage's pieces count on arrival |
| `plans.<id>.container` | the ship class that carries the pieces; capturing one opens its stage's `topic` |
| `plans.<id>.stages[].tech` | app 0.22.124: with `order`, the rival's tech level a piece of this stage needs |
| `plans.<id>.order` | app 0.22.124: with `work` and `rebuild`, `{every, price}`: each piece is ordered at most this often and paid for from the plan's share of the treasury |
| `plans.<id>.convoy` | app 0.22.124: `{ships, escort, decoy_ships, decoy_escorts, extra: {class, tech, chance}}`: shipments leave a random outpost of the rival's with just these ships |
| `plans.<id>.decoys` | with `rebuild`: convoys carrying a piece the player lacks, which add nothing to the plan |
| `plans.<id>.decoys.after_piece` | chance of a decoy after each real shipment |
| `plans.<id>.decoys.idle` | chance at each work update while no convoy is out |
| `plans.<id>.decoys.known` | app 0.22.124: chances by stage: decoys go on when the player lacks no piece (none) |
| `plans.<id>.decoys.give_up` | after more decoys than this for a stage its topic opens by itself (0: never) |
| `plans.<id>.rebuild` | with `work`: one piece is under way at a time, and a lost one is made again (off) |
| `plans.<id>.warnings[].left` | or: the pieces still to come |
| `side_missions.first_check` | [min, max] time to the first check (the least of `check_every`) |

A script can also ask `sees(<class>)`: whether a base or probe sees the map's first system of that star class.

!!! example "Craft that are sold, and priced with what they carry"

    ```yaml
    economy:
      craft_equipment: 90%      # a new craft costs its hull and 90 % of what the works fit
      craft_sale: [80%, 72%]    # and is sold for 80 % of that
    ```

    Use the two together. With `craft_sale` alone a craft whose equipment is worth more than its hull is sold
    for more than it cost.

## Trying a campaign out

- `openinterceptor --campaign <id> --strategy-soak <days>` (app 0.8.0) plays the strategy layer
  without a window for that many days with a simple automatic player (`campaign::autoplay`:
  every base researches the first topic it can, a lab and a workshop are built when there is
  money, every detected contact is intercepted, battles alternate win, win, retreat) and prints
  one line: the date, funds, score, bases, craft, topics known, battles and messages. Since app
  0.19.0 the automatic player also stocks the first base's store with the cheapest item that takes
  room (buying while it has more than 3 000 000, making it while the queue is idle), the soak
  plays day by day, and a line *storage: every store within its capacity* — or *storage: OVER
  CAPACITY first on day n: &lt;place&gt;: &lt;used&gt; of &lt;capacity&gt;* — checks every base's and facility's
  store each day (`Campaign::over_capacity`). Since app 0.20.0, in a campaign with logistics,
  the automatic player also runs the **supply chain** once a day (`logistics::autoplay_day`):
  it keeps a survey ship out to the nearest unsurveyed system it can reach, builds one facility
  of each type (two mines) in supply-chain order — manufacturing, then mining, then research —
  where placement allows and while it keeps 500 000 in hand, sets an idle research station on a
  station-only topic, and keeps one hull (the cheapest built from components) on order so the
  chain has demand. Attacked survey ships are let be. A **logistics** line follows:
  *logistics: 3 facilities (0 building), 3 systems surveyed; surveys 3 sent, 0 attacked, 0
  lost; convoys 26 (11 ambushed, 11 vessels lost); goods shipped 134, delivered 108; 2 orders
  open* — the running totals are part of the save (`stats` in its `logistics:` block).
- On the strategy screen the testbed has the original's own **cheats** (app 0.8.1): Ctrl+M
  *payday* (a million), Ctrl+K *knowitall* (every topic known), Ctrl+B *quickbase* (every base
  and module under construction finished — not facilities) and Ctrl+J *jump to battle* from
  the contact chosen on the Contacts tab ([User guide › Campaign](../user-guide/campaign.md#testbed-cheats-and-tools)).
- **Ctrl+D** shows the **Debug** list (app 0.16.13): each arc's step and every story event with
  how often it has fired and whether its condition holds now — the quickest way to check a
  condition you have written (the [logistics queries](#expressions-the-campaign-context)
  included); *Fire now* fires one ([Story layer › Trying a story out](story.md#trying-a-story-out)).
- `openinterceptor --campaign <id> --strategy --chapter <n>` (app 0.16.13) plays a new campaign
  forward headless with the automatic player until its first arc reaches step *n* (at most 1500
  days), then opens the strategy screen there.

## The default campaign as the example

*Perils of the Void* (`resources/default/strategy/`) uses every section:

- **Start**: 1 March 2084, 2 500 000 in funds, the Gatehouse base (`guard_base`) at Mercury
  Gate, three Comets, four pilots, `rocketry` known, six blasters, twelve seeker rockets, three
  deflector screens and three steel platings (app 0.16.1).
- **Map** `reach`: fixed, lane travel, 1 unit = 0.001 ly; six systems — Mercury Gate, Ajax,
  Cinder, Vesta Reach, Tycho Drift, Nebula Haven — joined by seven lanes, and **The Dark Moon**,
  a hidden black hole far to the east, found only when a base's sensors reach it.
- **Research**: labs (`6 + module_count(laboratory) * 12` per hour, `keep_progress`); twelve
  topics from `rocketry` through `heat_rays`, `ion_rays`, `saucer_hulls` (requires
  `salvaged(saucer_wreck) or salvaged(saucer_raid)`), `saucer_propulsion` (needs a salvaged `hum_engine`), `disintegrators` (a `burnt_disintegrator`),
  `deep_radar`, `shipyards`, `thunderbolt_design`, `robot_brains` (`salvaged(robot_brain) or salvaged(robot_raid)`),
  `victory_design` and `regents_engine`, plus `force_fields` (after `heat_rays`) and
  `saucer_alloys` (after `saucer_hulls`) since app 0.16.1 — fourteen in all — unlocking beams,
  missiles, the force field and saucer-alloy plating, the Meteor, Thunderbolt and Victory hulls and
  the deep-radar and shipyard modules; and two station-only topics,
  `theremin_shielding` and `pulsar_navigation` (app 0.9.0, [Logistics](#the-default-campaigns-logistics)).
- **Economy**: delivery 48 h; salvage is goods since app 0.22.119 (`salvage_fits`; before, 15 000 a kill); the **Senate stipend** every 30 days,
  `400000 + 60000 * bases + month_score * 200 + relation(senate) * 3000` (the standing term since
  app 0.10.1); cosmium sales every 7 days,
  `12000 * module_count(cosmium_refinery)`; fuel and stores `4000 * craft` a week. Twelve items
  (four beams, three missiles, cosmium, and since app 0.16.1 two shields — deflector screen 300,
  force field 480 — and two armours — steel plating 180, saucer-alloy plating 380), four hulls
  (each with a `shield` and an `armor` slot since 0.16.1), ten module kinds (hangar, quarters, radar,
  deep radar, laboratory, workshop, shipyard, cosmium refinery, ray battery and, since app 0.19.0,
  the supply depot: 150 more store room, at most two a base) and the `guard_base` type
  (template hangar, the best `sensor` — the radar, the deep radar once known —, laboratory, ray battery and, since
  app 0.22.135, crew quarters and supply depot;
  at most 6 bases, within radar range (`maps.reach.base_in_radar`; until app 0.22.153 `placement: base_distance(system) <= 3500`); a hub store of 120 since app
  0.19.0). The hangar loses its craft and the quarters their pilots when wrecked
  (`on_destroyed`); `economy.dismantle` and `economy.repair` are both 50 %.
- **Raids**: Dominion scouts (`intercept_scouts`), saucer raids (`defend_station`, from day
  10), colony raids (`colony_defence`, day 20), robot assaults (`outpost_raid`, day 45) and the
  Black Comet ambush by raiders (`pocket_ambush`, day 15) — each a mission of the default
  campaign ([Missions](missions.md#the-missions-shipped)); and since app 0.10.1 the Eclipse
  Engine's shipments (`eclipse_shipment`, `chance: 0%`: launched only by the
  [plan](story.md#plans)).
- **Pilots**: flying, gunnery and nerve; five ranks from cadet to commander; salary 6000,
  recruit fee 40 000, five recruits a month, 12 days to heal, 70 % survive; training 0.4 points
  and 400 a day (app 0.16.7); twelve mission scores. The Gatehouse's `guard_base` houses six
  pilots (four until app 0.16.15, which the four you start with filled); more need a Crew
  quarters module (app 0.16.10).
- **Evaluations** (app 0.16.8): the Senate rates each month *Outstanding* (a month's score of 400
  or more: +150 000 and praise), *Satisfactory* (0 or more), *Poor* (−300 or more: −50 000) or
  *Unacceptable* (−150 000 and a funding-cut notice).
- **Logistics**: construction strikes at 12 % a day from half-built, three at most per system,
  flown as `construction_defence`, a quarter of the build time set back when let be (app 0.16.4),
  the struck facility shown in its construction stage (app 0.20.0); convoys of three vessels of
  40 each; an attacked survey ship flies the convoy ambush as the `survey_ship` (app 0.20.0).

The unit test `campaign::tests::the_default_campaign_runs_six_months` plays it for six months
with an automatic player: it stays solvent, researches at least four topics, fights raids and
round-trips through a save; the year-long test also asserts that no store is ever above its
capacity (app 0.19.0). `--strategy-soak 180` with the same player (app 0.8.0) reached 12 of
the 14 topics then; at app 0.19.0 (main `c28fc2c`) it reaches **14 of the 16** (the twelve
topics plus `force_fields` and `saucer_alloys`) and fights 47 battles, with every store within
its capacity — the automatic player built no facilities then, so the two station-only topics
stayed unknown. At app 0.20.0 (main `9064f59`) the automatic player also runs the supply chain:
**12 of 16** topics and 39 battles (money now goes into facilities and hulls built from
components), 3 facilities, 3 systems surveyed, 26 convoys (11 ambushed, 11 vessels lost), 134
goods shipped and 108 delivered, every store within its capacity.

## Errors

| Message | Cause |
|---|---|
| `research.x.requires: unknown name 'y'` (and the same for other expressions) | A name in an expression that nothing defines. |
| `maps.x.systems.y: pos: expected [x, y]` | A system without two coordinates. |
| `maps.x.lanes: between needs two of the map's systems` | A lane naming an unknown system. |
| `maps.x: kind: 'y' is not fixed or generated` | A wrong map kind. |
| `raids.x: unknown mission 'y'` / `unknown faction 'y'` | A raid naming a mission or faction that does not exist. |
| `hulls.x: no ship class with this id` | A hull without a ship class of the same id. |
| `incomes.x.amount: expected a number, not a condition` | An amount (or rate) written as a true/false condition. |
| `research.x.unlocks: unknown item, hull, module or base type 'y'` | An unlock naming something not defined. |
| `start.bases[0].system: unknown system 'y'` (and `type`, `modules`, `start.craft[0].hull`, `start.map`) | The start names something the strategy data does not define. |
| `start.date: expected YYYY-MM-DD` | A missing or malformed start date. |
| `start.money_from: original:<file>/<key> not found for level <Level>` | The original file, the difficulty level's section or the key is missing (app 0.8.0). |
| `facility_types.x.role: 'y' is not mining, manufacturing or research` | A wrong facility role (app 0.9.0). |
| `recipes.x: unknown resource or component 'y'` | A recipe input or output that is not defined. |
| `maps: system x: unknown resource 'y'` | A deposit of an undefined resource. |
| `hulls.x.components: unknown resource or component 'y'` (or `items.x…`) | A hull or item built from something undefined. |
| `research.x.lab: unknown facility type 'y'` / `research.x.site: unknown research site 'y'` | A station-only topic naming something not defined. |
| `facility_types.x.hub: no ship or object class 'y'` / `logistics.survey_class: no ship or object class 'y'` | A hub or survey class that is not a ship or object class (app 0.20.0). |
| `logistics.survey_mission: unknown mission 'y'` / `logistics.construction_strikes.mission: unknown mission 'y'` | A survey or defence mission that does not exist (app 0.20.0). |
| `logistics.survey_mission: mission 'y' has no protected role (protect: true) to stand in for` (and `construction_strikes.mission`) | The mission has no role for the survey ship or the struck site to [stand in for](#the-stand-in-rule) (app 0.20.0). |
| `logistics.construction_stages.x: not a percentage` | A stage's start that is not a fraction (app 0.20.0). |
| `evaluations[0].when: …` / `evaluations[0].do: …` | A rating's condition or action that does not parse or names something not defined (app 0.16.8). |
| `research.x.requires: unknown name 'y'` | Also for a misspelt topic in `requires_any` (it becomes part of `requires`). |
| `base_modules.x.on_destroyed: 'y' is not craft, pilots or stock` | A wrong `on_destroyed` entry (app 0.19.0). |
| `base_types.x.template: unknown module or module group 'y'` | A template entry that is neither a module id nor a module group (app 0.19.0). |
| `base_types.x.placement: …` / `facility_types.x.placement: …` | A placement condition that does not parse or names something not defined (app 0.19.0). |
| `base_types.x.max_distance: unknown key` | A mod written before app 0.19.0: use `placement: base_distance(system) <= <n>`. |
| `this save needs packs that are not loaded: …` | Loading a save made with a mod that is not active. |
| `save: this save has logistics but the loaded campaign has none` | Loading a save with facilities into a campaign whose logistics was removed. |
| `save: … does not match the loaded rules (was a mod changed?)` | Loading a save whose research, modules, items, incomes or raids no longer fit the rules. |

## Limits in app 0.20.0

- No endurance or stranding on the map; no fitting rules (`fits`), power draw or stock designs —
  fitting is *best available* only, and slots of kinds other than `beam`, `missile` and (since app
  0.15.0) `shield` and `armor` are filled but have no effect in battle.
- `cargo_lost` and `cargo_captured` are only recorded: captured cargo goes to no enemy depot.
  `lose(<x>)` acts only on a facility type; a base type or anything else is logged.
- **Logistics**: see [Not built yet](#not-built-yet) — fighter pools, depots, third-party
  convoys and facility upgrades are not built. Construction stages are one list for every
  facility type (`logistics.construction_stages`), not a list per type.
- No designs, bravery, stat effects in battle, or the 3D base view yet. Without `auto_resolve:`,
  auto-resolve counts hull classes only (not fitted items or pilots) and does not damage the
  player's craft (DEV-057).
- A store limit applies only at a base type with hub `storage`. The default campaign's Guard base
  has 120 (and supply depots add 150 each); the `interceptor` base type sets none, so its
  `cargo` modules limit nothing — the original hub's cargo capacity is unknown (an open fidelity
  item).
- Names and descriptions in the default campaign's strategy files are plain English, not text
  keys, so they are not yet translatable.
- The `interceptor` strategy layer is built but not play-tested, and its estimates are
  `DERIVED` ([above](#the-interceptor-campaign-from-the-players-data)).
- A save made with another version of a loaded pack loads with a notice naming the versions
  (app 0.16.2); its rules may differ.
- Fixed in app 0.9.0: manufacture is paid per unit as each starts (it was free), and
  `salvaged(<raid id>)` now holds after a salvage (it compared the display name).

## The player's record

App 0.22.118. The campaign counts what the player has done since it began, and the report `report_player` can show it.
`reports.player` lists its lines; without it the engine writes a short report of its own.

```yaml
reports:
  player:
    - {text: "PILOTS"}                                             # a heading
    - {pilots: yes}                                                # a line for each pilot, with their rank
    - {text: " ~Bolts fired:~%d", count: [beams_fired]}            # ~ starts a column
    - {text: " ~Hits:~%d%%", ratio: [beam_hits, beams_fired]}      # a percentage
    - {text: " ~Raiders shot down:~%d", count: [destroyed(raider_saucer), destroyed(command_saucer)]}
```

| Counter | Counts |
|---|---|
| `score`, `month_score`, `pilots_killed` | As the campaign has them now. |
| `missions`, `missions_won`, `missions_lost` | Battles the player flew. One left early is neither won nor lost. |
| `beams_fired`, `beam_hits`, `missiles_fired`, `missile_hits` | The player's own shooting in them. |
| `destroyed(<class>)`, `lost(<class>)` | Craft of a class destroyed, and lost, in those battles. |
| `bases_lost`, `modules_lost`, `outposts_lost`, `platforms_lost` | The player's side's places. |
| `rival_bases_destroyed`, `rival_outposts_destroyed`, `rival_platforms_destroyed` | The rival's. |

Several names in one `count:` are added up. A counter nobody has counted yet is 0. Campaigns saved by an older app start
counting when they are loaded.
