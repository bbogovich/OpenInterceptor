# Story layer

The story layer (app 0.10.0 – 0.10.3, plan items 5.1 – 5.9) is what turns a
[strategy layer](strategy.md) into a campaign with a beginning, a middle and an end: **events**
that fire on conditions and may offer the player a choice or a mission, **arcs** that put events
in order, a rival's **plans** built from shipments the player can intercept, **relations** with
the other factions, a **strategist** whose aggression answers the player, **endings**, and an
**encyclopaedia**. All of it is pack data in the strategy files; a campaign without these
sections plays exactly as before.

Requirements: [R-CPN-007 – R-CPN-010](../specification/requirements/campaigns.md#r-cpn-007-events-and-arcs).
Design (the full planned format, of which this page is the built part):
[Format: campaign and game flow](../specification/design/format-campaign.md#arcs-story-progression),
[Campaign events](../specification/design/format-missions.md#campaign-events-eventid),
[Dynamic relations](../specification/design/format-strategy.md#dynamic-relations-optional-per-campaign).
How the engine runs it: [Architecture › Campaign › The story](../implementation/architecture/campaign.md#the-story-app-0100).
What the player sees: [User guide › Campaign › The story](../user-guide/campaign.md#the-story).

## Where the files go

Like every strategy section the story sections may sit in any rules file; by convention they go
in `<pack>/strategy/story.yaml`:

| File | What it holds |
|---|---|
| `resources/default/strategy/story.yaml` | The default campaign's eighteen-chapter serial, side events, the Eclipse Engine plan, relations, the Dominion's strategist, four endings, the encyclopaedia (app 0.10.1), with an entry for each thing that is there from the start (app 0.22.96) |
| `packs/interceptor/strategy/story.yaml` | The X-COM Doomsday arc, the Doomsday plan, two side missions, the alien strategist, three endings (app 0.10.2) |

`events`, `arcs`, `plans`, `endings` and `encyclopaedia` are **definition sections**: they
layer across packs like any other definitions, so an addon may add an event, `inherit` a plan
or `delete: true` an ending ([Rulesets](rulesets.md#layering-inherit-delete-and-list-edits)).
`relations`, `strategist` and `campaign_end` are **global sections**: the last pack to write one
wins. Every id these sections define is a named constant in the campaign's conditions, so a
misspelt event, arc, plan or ending id is a load error that names it.

The campaign's **presentation** keys sit beside the story: `campaign.skin` ([Skins](skins.md)),
`campaign.intro` and `campaign.intro_video` ([Cutscenes](cutscenes.md)), and the `music` sets
([Music](music.md)).

## A worked example

A three-step arc with a choice, a rival plan and two endings:

```yaml
# mypack/strategy/story.yaml
flags: [rival_revealed, beacon_destroyed]   # every flag a condition reads; one flags: list per campaign

arcs:
  main: {steps: [opening, reveal, finale]}

events:
  opening:
    when: day >= 0
    do: ["message(The frontier is quiet. Too quiet.)"]
  reveal:
    when: day >= 30 or research(deep_radar)
    do: ["message(Their fleet is building a beacon!)", set_flag(rival_revealed)]
    choices:
      - {text: "Ask the Senate for funds", do: ["money(200000)", "relation(senate, -10)"]}
      - {text: "Go it alone", do: ["relation(senate, 5)"]}
  finale:
    when: plan(beacon) >= 0.5
    do: ["message(Strike the beacon now!)", "mission(beacon_assault)"]

plans:
  beacon:
    owner: dominion
    stages: [{name: Frame, count: 4}, {name: Core, count: 4}]
    start_when: flag(rival_revealed)
    every: 7d
    chance: 60%
    raid: beacon_shipment                # a raid with chance: 0%, launched only by the plan
    warnings: [{at: 75%, do: ["message(The beacon is nearly complete.)"]}]
    complete: ["defeat(beacon_lit)"]

endings:
  beacon_destroyed: {victory: true, text: "The beacon is gone."}
  beacon_lit: {text: "The beacon is lit, and the frontier is theirs."}

campaign_end:
  victory: [{when: "flag(beacon_destroyed)", ending: beacon_destroyed}]
  defeat: [{when: "bases == 0", ending: beacon_lit}]
```

The mission `beacon_assault` sets the flag in its win outcome
(`outcomes: {win: [set_flag(beacon_destroyed)]}`), which the next daily check turns into the
victory.

## `events`

An event is a condition, a chance, a list of actions and, optionally, choices for the player.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `when` | condition | always | When it may fire, in the [campaign context](#conditions). |
| `check` | `daily`, `weekly`, `monthly`, `after_battle`, `on_research`, `scheduled` | `daily` | How often it is checked: at each day, week (168 h) or month (720 h) boundary, after any battle the player flies, or after any research topic is finished. `scheduled` (app 0.22.31): only the [side-mission scheduler](#side_missions) fires it. |
| `chance` | fraction | 100 % | The chance per check, once `when` holds. |
| `do` | list of [actions](#actions) (or one action) | none | What it does when it fires. |
| `choices` | list of `{text, do}` | none | A choice for the player, made after `do` has run: `text` is the option (a `@key` or words), `do` its actions. Up to five are offered on number keys. |
| `once` | bool | `true` | Fires only once. |
| `cooldown` | time | 0 | For a repeating event (`once: false`): the least time between firings (`60d`). |
| `delay` | `[min, max]` times | none | App 0.22.50: once the event would fire (its check, condition and chance passed), it fires a random time in this range later instead, whatever its `check` (`interceptor`: the MacArthur arrives `[24h, 48h]` after the request, RQ-S-15, **verified**). |
| `arc` | arc id | none | The arc it is a step of. Not needed when the arc lists it in `steps`. |
| `replayable` | bool | none | App 0.22.126: `yes`: the mission it offers is offered again (after the arc's `retry`, else 3 days) **until it is won**, and the arc's next step waits for that. For chapters that open something the story needs. `no`: never again. Not given: once more after the arc's `retry`. |
| `retry` | time | the arc's | App 0.22.148: for a step of an arc: its mission comes round again after this, instead of the arc's `retry`. |
| `every` | time | none | App 0.22.148: checked this often, in place of `check`. What it brings then waits until [`tempo`](strategy.md#tempo) leaves some peace, a craft is ready and nothing else is offered. |
| `after` | `{lost, won, rest}` | none | App 0.22.148: whether it comes again once its mission was flown or declined (as for [raids](strategy.md#raids)), in place of `once` and `cooldown`. |
| `settled` | actions | none | App 0.22.161: what happens once its mission has been flown or declined, whatever came of it. While the mission only waits for a craft to be ready nothing is settled yet. |

A mission can also [offer itself](offers.md), without an event.

An event fires when, at a check, it is not spent (`once`) or cooling down, it is its arc's next
step (if it belongs to an arc), `when` holds, and its chance comes up. Events are checked in the
order they are defined.

## `arcs`

```yaml
arcs:
  serial: {steps: [ch01, ch02, ch03], gap: 4d}
```

`retry` (a time; app 0.22.114) offers a step's mission once more that long after it was lost, declined or left
undecided. The default campaign: `3d`.

App 0.22.137: a mission that came when **no craft was ready** has not been offered yet, whatever `replayable` says. In an arc with `retry` it
waits, and its card comes again as soon as a craft is home with a pilot who can fly.

`gap` (a time, default 0; app 0.22.105) is the least time between one step and the next. Without it, a step
whose condition already holds fires in the same hour as the step before it. The default serial has `4d`, so a
chapter has its days even when research has run ahead of the story.

Cards, choices and offered missions that come up together are shown one after the other, each when the one
before is answered.

`steps` lists events in order. A step can fire only after the step before it has fired, so
each step's `when` needs to say only what *this* step waits for; `arc(serial)` reads how many
steps have fired. A campaign may run several arcs side by side. An event listed in `steps`
belongs to that arc whether or not it says `arc:`; an unknown event in `steps` is an error.

## `plans`

A rival's project, built from **shipments** the player can intercept. A plan's completion
usually loses the campaign.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `owner` | faction id | — | Whose plan it is (shown in the Archive; not otherwise used yet). |
| `stages` | list of `{name, count}` | — | The plan's parts in order; `count` components each (at least 1; `{per_level: …}` allowed). The plan's size is the sum. |
| `start_when` | condition | at once | When work begins (logged: *Intelligence: the rival's … has begun*). |
| `every` | time | `7d` | How often a shipment is rolled once work has begun. |
| `chance` | fraction | 100 % | The chance per roll that a shipment leaves (`{per_level: …}` allowed). |
| `work` | number | 0 | With [`alien_bases`](strategy.md#alien_bases) (app 0.22.34): each piece takes this many **technician-hours** — every 20 game hours the hours since the last update × the rival's technicians (10 + 10 per platform for each alien outpost, from [`manufacture`](strategy.md), app 0.22.35) go to the current piece — and is shipped (the plan's `raid`, from an alien base) when done; `every` and `chance` then do not apply. 0 = the rolls. `interceptor` (app 0.22.35): 100,000 / 80,000 / 70,000 / 50,000 / 30,000 by level (unknowns §12.2, **verified**); an alien outpost's platforms are one per planet of its system (*derived*). |
| `raid` | raid id | none | The [raid](strategy.md#raids) a shipment flies as: a contact on the map, detected, intercepted and fought like any raid. Without it the plan grows only through the `plan(…)` action. |
| `warnings` | list of `{at, do}` | none | Actions run once when progress passes `at` (a fraction), in order. |
| `complete` | actions | none | Actions run when the last component arrives (usually `defeat(<ending>)`). |

A shipment that **reaches its destination unopposed adds one component**; one the player
intercepts and wins (or draws) against is gone and adds nothing; one the player loses to or
breaks off from flies on and may still arrive. A plan's shipments go only while the player has
a base. Give the shipment raid `chance: 0%` so that the ordinary raid roll never launches it:
only the plan does.

`plan(<id>)` in a condition reads the progress, 0 to 1.

## `relations`

The player's standing with each other faction, from −100 to 100 (a global section).

| Key | Type | Default | Meaning |
|---|---|---|---|
| `dynamic` | bool | `false` | Standings change: actions move them, they drift, and stances take effect. Without it standings are fixed and the factions' own `hostile` lists decide everything. |
| `start` | mapping faction: number | none | Starting standings; an unlisted faction is 0. |
| `own` | faction | – | The player's own faction (app 0.22.152). It has no standing: `relation(<own>, …)` does nothing, and the RELATIONS report leaves it out. |
| `drift` | number | 0 | Each month every standing moves this much towards 0. A corporation that has changed sides keeps its standing (app 0.22.152). |
| `stances` | mapping stance: upper bound | hostile −40, wary −10, neutral 20, friendly 60 | Stance names and the highest standing each covers, sorted by bound; above the last bound a faction is `allied`. |
| `returns` | mapping | none | App 0.22.152: [a standing that goes back to a place of its own](#a-faction-that-forgets). |
| `raiding` | mapping | none | App 0.22.152: [a faction that never stops raiding](#a-faction-that-never-stops-raiding). |
| `allies` | mapping | none | App 0.22.152: [help in the player's battles](#help-in-battle). |
| `invites` | mapping | none | App 0.22.152: [an invitation to raid a corporation](#invitations). |

The player sees a standing as a **reputation** of 0 to 100 %: (standing + 100) / 2, so 50 % is neutral and 80 % is a
standing of 60. Keys in per cent below mean the reputation; changes (`refused: -10`) are standings.

With `dynamic: true`:

- `relation(faction, n)` moves a standing; a change of stance stops the clock with *Relations:
  X are now Y (were Z)*.
- **Raids stop**: a raid of a faction that has a standing flies only while that faction is
  `hostile`, unless `raiding` lists it.
- **Battles follow the stances** (app 0.10.3): when a campaign battle starts, every faction with
  a standing is made hostile to the player's faction if its stance is `hostile`, and not
  hostile otherwise — in that battle's own copy of the rules. A faction befriended stops
  attacking; one turned hostile attacks.
- `relation(<faction>)` in a condition reads the standing, and expressions may use it — the
  default campaign's Senate stipend adds `relation(senate) * 3000`.

Corporations' prices follow their standing, and one that is badly offended sells nothing: see
[`trade.reputation` and `trade.refuses_below`](strategy.md#corporations-and-trade-other-builders).

Not built yet: the design's `relation_rules`, and standings between factions other than the player.

### A faction that forgets

*App 0.22.152.* `returns: {raiders: {to: -70, by: 3}}`: each month the standing of `raiders` moves `by` (default 2)
towards `to` (default 0) instead of `drift` towards 0. What the player does for them has to be repeated.

### A faction that never stops raiding

*App 0.22.152.* `raiding: {raiders: {least: 35%, ambush: 15%}}`: its raids come whatever its stance. All of them come while it is
hostile; from the bound of `hostile` the share falls evenly to `least` (default 35 %) at a standing of 100. `ambush`
(default: as `least`) is the same for [ambushes](strategy.md#ambushes). A raid that is called off is not replaced by somebody else's. It holds for
planned months (`tempo:`), raids with dice of their own, ambushes, pirates hired by a corporation and attacks on science stations.
Such a faction stays an enemy in battles and on the map.

### A pact

*App 0.22.172.* From the day a flag is set a faction can be the player's ally for good:

```yaml
relations:
  pacts:
    raiders: {since: gateway_fallen, reputation: 100%, help: 35%, instead: dominion,
              classes: {hotrod: raider_saucer, patched_rod: scout_saucer}}
```

| Key | Default | Meaning |
|---|---|---|
| `since` | required | The flag it begins with |
| `reputation` | 100% | What it thinks of the player from then on. Nothing changes it any more, neither deeds nor time |
| `help` | `allies.<faction>.chance` | How likely its help in a battle is then |
| `instead` | none | The faction that takes its places among the enemies in missions |
| `classes` | none | Ship class: the class that comes for it then. Others keep their craft and fly for `instead` |

While it holds, the faction sends no raids and no ambushes, whatever `raiding` says; its raids under way turn back; nobody can hire it against
anybody; it does not invite the player to raids; and it is a friend at [ships adrift](capital-ships.md#ships-adrift). `instead` leaves a mission alone that says itself
(`hostile:`, `friendly:`) how the player and the faction stand. The pact depends on nothing but the flag, so it holds in older saved games too.

### Help in battle

*App 0.22.152.* A faction that likes the player may join a battle with somebody else, some time after it has begun:

```yaml
relations:
  allies:
    raiders: {above: 80%, against: dominion, chance: 10%, class: hotrod, count: [2, 4], arrive: 50s,
              line: "@chat.comet_help", speaker: raider_pilot}
```

| Key | Default | Meaning |
|---|---|---|
| `above` | 80% | The reputation it takes |
| `against` | required | A battle qualifies when it has enemies of this faction |
| `chance` | 10% | How likely help is in such a battle |
| `class`, `count` | required, 2 | What comes, and how many: a number or `[min, max]` |
| `arrive` | 60s | When they jump in, from the start |
| `line`, `speaker` | none | What they say then, and the voice set that says it |

They count for the player's faction in that battle, and the briefing does not know of them. Nobody comes when ships of the same faction are
in the battle, or over a planet when the class cannot fly there (`atmospheric: no`). The lot belongs to the battle: called off and
briefed again, the answer is the same. Battles that are auto-resolved get no help.

### Invitations

*App 0.22.152.* Now and then a faction asks the player to raid a [corporation](strategy.md#corporations-and-trade-other-builders) with it. The target is real: a
working site, or a freighter under way to one, that the player knows of. Never the science corporation's, nor one that has
changed sides, nor a convoy with something the player has paid for.

```yaml
relations:
  invites:
    raiders:
      above: 80%
      chance: 10%              # a day, once `rest` is over
      refused: -10             # with them
      accepted: 10             # with them
      others: -12              # with every other faction in `start`
      victim: -25              # with the corporation raided
      site: joint_site         # missions
      freighter: joint_freighters
      sites: {mining_facility: company_mine}
      words: {title: "@invite.comet.title", to_site: "@invite.comet.site"}
```

| Key | Default | Meaning |
|---|---|---|
| `above` | 80% | The reputation it takes |
| `every`, `chance` | 1d, 8% | How often it is rolled for, and how likely it is then |
| `rest` | 7d | The least time from one to the next |
| `stands` | 24h | How long it stands. One that lapses, or whose target is gone, costs nothing |
| `refused`, `accepted` | −10, 10 | Changes of standing with the faction that asks |
| `others`, `victim` | −12, −25 | Saying yes: with every other faction that has a standing, and with the victim instead |
| `takes`, `share` | 60%, 50% | How much of the site's stock and store is taken (a freighter: all of it), and how much of that is the player's |
| `purse` | 150000 | The most money taken besides; never more than the victim has |
| `delivery` | 24h | Until the player's part of the finished goods is at the base. Raw materials come back with the squadron |
| `fades` | 90d | How long the query `joint_raids` remembers a raid |
| `site`, `freighter` | none | The missions; at least one. In `site` the first role with `priority: true` is the site |
| `sites` | the type's `hub` | `facility type: class` that stands for the site in that battle, with guns to suit |
| `words` | plain ones | `title`, `to_site`, `to_freighter`, `join`, `refuse`, `lapsed`, `paid_less` (`{less}`), `loot` (`{loot}`, `{base}`). The invitations know `{victim}`, `{target}` and `{system}`; so do the missions' briefings |

It comes only in quiet hours (`tempo: {gap:}`), with a craft ready and nothing else being asked. The clock stops until the player has
answered. Yes opens the launch dialog, and what it costs is booked **when the battle is over**, whatever the result: a launch
or briefing called off costs nothing, and the invitation asks again. Only a battle won brings loot; what does not divide is paid
in money. The missions' own `outcomes:` are not used, and a raid is not one of the player's `battles_won`.

`joint_raids` in an expression counts the raids flown, each fading evenly from 1 to 0 over `fades`. The default campaign's
stipend subtracts `100000 * joint_raids`; when a raid lowers the next payments, `paid_less` says by how much.

Make the pirates friends with `faction: guard` on their role, and give the defenders a faction of their own that is an enemy in this
battle only: `hostile: [[guard, company]]` (`missions/joint_raids.yaml`).

### The record of relations (app 0.22.152)

A campaign with `dynamic: true` notes every faction's and corporation's standing when it begins,
at every change of month and a week after the last note. [The relations report](screens.md#the-relations-report-app-022152)
draws it. Saves keep it (`standings:`); a save from before this version starts its record when it
is loaded. At most 600 notes are kept (about ten years of weeks): past that the oldest weekly ones
go first and each month's beginning stays. Keeping it uses none of the campaign's random numbers
and there is no key to set.

## `strategist`

The rival's mood (a global section). Its **aggression** multiplies the chance of **every raid**.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `aggression.start` | number | 1 | Starting aggression. |
| `aggression.min`, `aggression.max` | number | 0.5, 2 | Its limits. |
| `aggression.up` | number | 0.1 | Monthly rise while the player wins fewer than `calm_after_wins` battles that month (sits back). |
| `aggression.down` | number | 0.1 | Monthly fall when the player wins at least that many. |
| `calm_after_wins` | number | 2 | Battles won in a month that count as winning. |

Without a `strategist` section aggression stays at 1. The `aggression(n)` action moves it
directly. `interceptor` starts at 0.7, `Think.ini`'s `StartingAggression` (D-25, **verified**).

`strategist.economy` (app 0.22.31, RQ-S-14) — the rival's treasury and tech level:

| Key | Type | Default | Meaning |
|---|---|---|---|
| `income_every`, `income` | time, expression | 25 d, `125000 * (difficulty + 1)` | Money the treasury gets each period. |
| `split_every`, `ratios` | time, `[research, goods, doomsday]` | 6.25 d, `[0.3, 0.4, 0.3]` | Each period the treasury is split into the three funds by these shares. |
| `spend_every`, `research_per_downlink`, `downlinks` | time, number, number | 20 h, 20000, 0 | Each period up to `research_per_downlink` × `downlinks` / 7 (/ 14 with none) moves from the research fund into research. |
| `tech_levels` | list of `[to 2, to 3]` per difficulty level | none | Research money at which the tech level rises to 2 and to 3. |

Conditions read the level as `alien_tech` (1 – 3). With [`alien_bases`](strategy.md#alien_bases)
and its `outpost_income` (app 0.22.34) the rival's outposts pay instead, each once old enough; with one
outpost or none the `income` formula applies. `interceptor` follows the original (README
§6.1, **verified**): its outposts pay (455,625 each a period, *derived*: the README's example
outpost), else the fallback 125,000 × (difficulty + 1), `Think.ini`'s
ratios, 20,000 per downlink and the thresholds 1.0M / 1.5M (Beginner) … 0.5M / 0.9M (Superhuman);
its 3 alien downlinks and the missing aggression adjustment of the split are *derived*.

## `side_missions`

`side_missions: {check_every, list}` (app 0.22.31, RQ-S-13) — a scheduler for side missions: every
`check_every` (a random time in `[min, max]`) the entries of `list` are tried **in order**, and
the first whose `months` window holds (whole 30-day months since the start), whose event is not
spent (`once`) and whose `when` holds fires, with its own `chance`; at most one a check. The
events are `check: scheduled`.

| Entry key | Type | Meaning |
|---|---|---|
| `event` | event id | The side mission's event (unknown: load error). |
| `months` | `[first, last]` | Months it may fire in (default: any). |
| `chance` | fraction | The chance when it qualifies (default 100 %). |

`interceptor` (README §6.2, **verified** order, months and chances): alien raiders (months 2 – 7,
10 %), rogue freighter (5 – 17, 20 %), pirate rescue (9 – 23, 20 %), arms dealer (from 6, 70 %:
*derived*, the original uses the aliens' aggression), every 6 – 9 days. Which mission stands for
each, and the month offset (the original's month value − 1), are *derived*; since app 0.22.124 the
Nova Bomb hijack (25 % once it is researched or being researched) is one of them. The recon mission
is not built. `default`: Dominion scouts and a Black Comet ambush call.

## `intelligence`

What spies, defectors and captured papers reveal (app 0.22.70). The action `intel(<table>)`, in a
mission's outcomes, an event's `do` or a topic's `do` ([questioning prisoners](strategy.md#captures)), draws one entry of the table by weight, among those whose
`when` holds, and runs its actions. With none left the player is told there was nothing new.

```yaml
intelligence:
  dominion_files:
    - {once: true, weight: 2, when: not research(deep_radar), do: ["advance(deep_radar, 0.5)"]}
    - {once: true, when: day >= 40, do: [reveal(dark_moon)]}
    - {weight: 3, do: [track(supply_run)]}
```

| Key | Default | Meaning |
|---|---|---|
| `when` | always | When it is of use. |
| `weight` | 1 | How likely against the others of use. |
| `once` | `false` | Drawn at most once a campaign (kept as the flag `intel.<table>.<n>`). |
| `do` | *required* | The actions. Not `mission`, `card`, `video`, `play_cutscene`, `victory`, `defeat` or `intel`: the entry is drawn while a debriefing is on screen. |

| Action | What the player learns |
|---|---|
| `advance(topic, share)` | Notes worth that share (0 to 1) of a topic's work. Never the last tenth: laboratories finish it. |
| `discover(topic)` | A `hidden` topic can be researched. |
| `reveal(system)` | A `hidden` system is on the map. |
| `track(raid)` | The raid flies now and its contact is on the map from the start, however far from any radar, with its destination and hours to go. |

`track` works best with two [raid](strategy.md#raids) keys: `strikes: false` for a flight that
only passes through, and `stays: 20d` for something that does not move, such as a hidden outpost.
With `chance: 0%` such a raid flies only when it is given away. A misspelt table, topic or raid
is a load error.

## `endings` and `campaign_end`

```yaml
endings:
  engine_destroyed: {victory: true, text: "…"}
  last_base: {text: "…"}
campaign_end:
  defeat: [{when: "bases == 0", ending: last_base}]
  victory: [{when: "flag(engine_destroyed)", ending: engine_destroyed}]
```

An ending has a `text` (a `@key` or words), `victory` (default `false`) and, since app 0.12.1,
an optional `video` — an asset played full screen when the campaign ends this way, before its
text (X-COM's victory and defeats play the original's films). `screen` names the [screen that shows the ending](screens.md#the-load-page-the-credits-and-the-endings) (app 0.22.75). `campaign_end`
lists conditions for each: they are checked every day and after every battle, **defeats
first**, and the first that holds ends the campaign. The `victory(<ending>)` and
`defeat(<ending>)` actions end it at once. Once ended, the campaign stops; the screen shows
the ending's own screen, or *VICTORY* or *DEFEAT* with the text, and Enter saves and leaves. Continuing a finished campaign
shows its ending again (app 0.12.1). A partial victory is simply another ending with
`victory: true` and its own condition.

## `encyclopaedia`

```yaml
encyclopaedia:
  dominion: {title: The Umbral Dominion, text: "…", unlock: day >= 0}
```

Each entry has a `title` (default the id), a `text` and an `unlock` condition; entries whose
condition holds are listed on the strategy screen's **Archive** tab and in a `databank` list. Since app
0.22.52 an entry may also have:

| Key | Default | Meaning |
|---|---|---|
| `category` | `General` | The heading it is listed under (text or `@key`). A `databank` list shows one heading at a time, in the order the entries first name them in the file (since app 0.22.168 whether those are open yet or not), then the topics' own; `category(next)` turns the page. |
| `met` | none | App 0.22.118: ship, station or module classes. The entry is listed once the player has met one of them in a battle they flew. |
| `score` | 0 | App 0.22.118: what the first such meeting scores. |
| `until` | none | App 0.22.161: a condition; the entry is taken out again once it holds. |
| `picture` | none | An image shown by an `image` widget with `source: selected`. |
| `shows` | none | What a [`model` widget](screens.md#3d-views) with `source: selected` shows (app 0.22.55): a ship or object class or, since app 0.22.106, a [model set](looks.md), so that a gun, a rocket or a station module needs no object of its own. |
| `topic` | none | The research topic it is about. Without an `unlock`, the entry opens when that topic is known; it replaces the topic's own row, and the research screen shows its picture. |
| `given` | `no` | `yes`: the entry is listed only once a `page(id)` action has handed it out, such as a [mission's reward](missions.md#actions). Not yet in a released version. |
| `about` | none | A list of the things it describes: `items.x`, `hulls.x`, `modules.x`. A right click on one of them opens this entry (app 0.22.96). Since app 0.22.168 also `ships.x`, `beams.x` and `missiles.x`, for what the player cannot own. A list with [`statistics: yes`](screens.md#figures-before-the-text) puts the figures of all of them before the text, so the text need not repeat any. |

A known topic that no entry is about is listed with its own `report` under the topic's [`category`](strategy.md), or else under `General`.

### A model for an entry

A thing that never appears in a battle needs only a model and a model set (app 0.22.106):

```yaml
# rules/equipment.yaml
modelsets:
  item_blaster: {intact: models/item_blaster.obj}
# strategy/story.yaml
encyclopaedia:
  blaster: {title: Blaster, about: [items.blaster], shows: item_blaster, text: "…"}
```

The view fits any size, so model it in metres at whatever scale is handy: +Y up, the front along -Z. A gun or rocket
lies along -Z; a building stands on +Y. The view
looks at the origin, so put the middle of the model there. A class with the same name goes before a model set. `--check` reports a name
that is neither. The default campaign's are built by `tools/default_assets/equipment.py`.

### A right click opens the page

Since app 0.22.96 a right click on an item, craft or module, in any list, icon grid or socket, opens the
screen that has a `databank` list, turned to the page about it. The page is the first of:

1. an open entry that names the thing in `about`;
2. the research topic that `unlocks` the thing, once it is known, shown by the entry with that `topic` or by the
   topic's own description.

Without either, a short message says that there is no entry yet. So a new weapon that research unlocks needs nothing
more than its topic's `description`; what is there from the start needs an entry:

```yaml
encyclopaedia:
  blaster: {category: Guard weapons, title: Blaster, about: [items.blaster], text: "The standard ray gun…", unlock: day >= 0}
```

## Actions

Every action list in the story — `do`, `choices[].do`, `warnings[].do`, `complete` — and the
strategy layer's [`evaluations`](strategy.md#evaluations) `do` lists are checked when the rules
load against the event actions (`script::action::EVENT_ACTIONS`, with `script(...)` since app 0.18.0): an unknown action or a
wrong argument is an error with its place. A text argument may be a [text key](text.md) (`message(@story.beacon)`); its key is resolved when the content loads in every one of these lists — in a plan's `complete` list and in evaluations only since app 0.18.1 (before, they kept the raw `@key` and `--check` did not report a missing one).

| Action | Arguments | Does |
|---|---|---|
| `message(text)` | text | A message that stops the clock (and goes in the log). |
| `transmission(text)` | text | The same for an intercepted message: a notice of the kind `transmission`, whose title and buttons are the campaign's [`clock.notice_titles` and `notice_links`](strategy.md#clock) (app 0.22.59). |
| `news(text)` | text | A *News:* line in the log; the clock runs on. |
| `card(Title \| text)` | text | A full-screen **title card** in the campaign's [skin](skins.md) (app 0.11.1): the title large in the skin's `border` colour, the text after `\|` wrapped beneath. The clock stops; its button, Enter or Esc dismisses it. The title goes in the log. Made for chapter openings. The mission offered next (`mission(…)`) goes by the card's title in its prompt, briefing and log (app 0.22.112). |
| `video(ref)` | asset | Play a **video** full screen (app 0.12.0): `original:<file>.smk` from the player's data, or a pack path; Smacker only. The strategy screen waits and comes back afterwards ([Cutscenes › Videos](cutscenes.md#videos)). |
| `play_cutscene(id)` | cutscene | Play the engine **cutscene** `cutscenes/<id>.yaml` (app 0.13.0, [Cutscenes](cutscenes.md)); back to the strategy screen afterwards. |
| `set_flag(x)`, `clear_flag(x)` | flag | Set or clear a campaign flag. |
| `money(n)` | number | Add (or, negative, take) money. |
| `score(x)` | score id | Add a score entry ([`scores`](strategy.md#pilots-and-scores)). |
| `relation(faction, n)` | faction, number | Change a standing (dynamic relations only). |
| `research(x)` | topic | The topic becomes known. |
| `page(x)` | encyclopaedia id | Opens that page of the [Archive](#encyclopaedia), whatever its `unlock`. Not yet in a released version. |
| `craft(x)` | hull | A craft of this class joins the first base whose hangar has room. Not yet in a released version. |
| `one_of(…)` | choices | One of several, [drawn by lot](missions.md#one-of-several-drawn-by-lot). Not yet in a released version. |
| `finish_research` | none | App 0.22.126: one topic being worked on is finished at once. Without any, nothing happens. |
| `wreck(system)` | system | App 0.22.126: the [science station](strategy.md#science-stations-that-belong-to-nobody) there is destroyed; its owner rebuilds it. |
| `discover(x)` | topic | A [`hidden`](strategy.md#research-and-research_model) topic is discovered: from now on it is offered once its prerequisites hold. A notice says *New research possible: <name>*; kept as the flag `discovered.<x>` (app 0.16.6). An unknown topic is logged and sets no flag (app 0.16.15). |
| `mission(x)` | mission | **Offer** a mission to fly now: the player accepts with Enter (the first ready craft with a pilot flies it) or declines with Esc. The outcome's campaign actions (`score`, `money`, `set_flag`, `salvage`, `relation`, and since app 0.16.3 `capture`, `lose`, `cargo_lost`, `cargo_captured`) apply as for a raid's battle ([Raids and battles](strategy.md#raids-and-battles)), and a win counts towards `battles_won`. |
| `assignment(x)` | mission | The mission **waits** until it is won (app 0.22.78). It is offered at once, with *Later* instead of declining; after that the menu of the current base's star has *Fly: &lt;name&gt;*. The player picks the squadron as for an interception. |
| `deliver(x)` | base type | Bring the player a [capital ship](capital-ships.md), for nothing, at the first base; once only (app 0.22.78). |
| `raid(x)` | raid | Launch that raid's contact now. |
| `plan(x, n)` | plan, number | Add `n` components to a plan (warnings and completion follow). |
| `aggression(n)` | number | Change the rival's aggression, within its limits. |
| `script(file:function)` | `scripts/<file>.ois:<function>` | Run a [Tier 2 script](scripts.md) in the campaign context (app 0.18.0): it reads the campaign's queries and takes these actions, each applied at once. |
| `victory(x)`, `defeat(x)` | ending | End the campaign in that ending. |

When one day's events ask for several videos or cutscenes, the last video asked for plays, and
a cutscene only when no video was asked for; a video and a cutscene in the same event's list do
not both play. An unknown video or `play_cutscene` id is reported on standard error when it would
play (`video …: …`, `cutscene x: no cutscene 'x'`), not when the rules load (`campaign.intro` is
checked at load since app 0.14.1).

An action with a single text argument takes everything between the brackets, commas included:
`message(Hold on, Guardsman!)` (app 0.10.1). In a YAML flow list, quote an action that contains
a comma, a colon or a `+`.

**Text keys.** Message, news and card texts, choice texts, ending texts and encyclopaedia titles and
texts may be `@keys` (app 0.10.2), resolved like any other text: `@msg.chapter_1` from the
pack's `text/`, or `@orig.KEY` from the player's original language files.

## Conditions

Story conditions — `when`, `start_when`, `campaign_end` and `unlock` — use the
[campaign context](strategy.md#expressions-the-campaign-context), including its logistics
queries (`deposit`, `feature`, `research_site`, `survey_known`, `owned`, `lane_distance`,
`facility_progress`, `construction_attacks`; app 0.16.3) and `base_distance` (app 0.19.0), with
five more queries:

| Query | Result | Meaning |
|---|---|---|
| `arc(x)` | number | Steps of arc `x` fired so far, without chapters that missions with [`offer:`](offers.md) added. |
| `plan(x)` | number | Rival plan `x`'s progress, 0..1. |
| `relation(x)` | number | Faction `x`'s standing with the player (−100..100). |
| `fired(x)` | number | Times event `x` has fired. |
| `battles_won` | number | Battles the player has won, story missions included. |

## The default campaign's serial

`resources/default/strategy/story.yaml` (app 0.10.1) is *Perils of the Void*'s serial, as in
the [campaign definition](../definition/campaigns/default-campaign.md):

- **Arc `serial`**, eighteen chapters (`ch01`, `ch02`, `runaway` (app 0.22.122), `ch03` – `ch09`, `harvest`, `flagship`, `ch10`, `ch11`, `gateway` (app 0.22.161), `summit` (app 0.22.172), `all_in` (app 0.22.173), `ch12`; saves know them by these ids), each a title card (`card(Chapter N -
  Title | hook)`, app 0.11.1; a `message` before that) and a `mission` offer. Chapters are triggered by the Guard's progress (days,
  research, bases), its relations and the Eclipse Engine's progress (`plan(eclipse_engine)`).
  Chapter 1 is `replayable` and lifts the [veil](strategy.md#veiled) from the Dominion when it is won; chapter 2 begins when the carrier that
  `carrier_sails` puts on the map reaches the Vesta Reach (app 0.22.126); chapter 3, `runaway`, sets `eclipse_known` when it is won, which starts the plan; chapter 4 sets `regent_revealed`; chapter 8 is **the Cartel's choice** —
  escort the Cartel's shipment (the Cartel becomes an ally, money) or raid it (the Cartel turns
  hostile, the Dominion's aggression falls, a mission); since app 0.22.116
  chapters 11 to 13 and the last are places on the map (`track`) that wait until they are won: **11** a mining station in an asteroid
  belt, where a science vessel is to be captured for its cosmium-115; **12** the flagship, to be disabled and taken with a rescue
  transport, whose charts open the topic `engine_location`; **13** the Engine's site at the Dark Moon (sets
  `engine_site_found`); **14** the test beam; **15** the Battle of Gateway, some days after it (app 0.22.161): it cannot be won, so it is
  `replayable: no` and offered once, and sets `gateway_fallen` as it begins and `ring_destroyed` if the ring is destroyed; from then on the
  raid `strange_ring` does not come again; **16** *The Summit*, a few days
  after Gateway (app 0.22.172): won, it sets `treaty_signed`, which brings a monthly income; lost, it is offered once more; **17** *All In* (app 0.22.173), one to two weeks after the summit however that
  ended: the attack on the Citadel. Won, it sets `citadel_fallen` and plays the cutscene `regent_escapes`; **18** the finale `eclipse_assault`.
- **Chapters whose bespoke mission is not built yet fly the nearest existing mission**
  (`intercept_scouts`, `pocket_ambush`, `ground_strike`, `defend_station`, `outpost_raid` …).
- **`pod_115`** (app 0.22.116): when a cosmium-115 drive is lost, a cargo pod with metal for one more is hidden in an asteroid belt. An example
  of `fitted()` and `lost()`.
- **Side events**: the Cartel's offers (monthly, 40 %, `once: false`, `cooldown: 60d`), the Belt
  Prospectors' tithe to friends (monthly while `relation(prospectors) >= 20`) and the Black
  Comet's truce, a choice that can buy the raiders off (standing +70 → neutral: since app 0.22.152 they raid less often,
  and are still enemies in battle).
- **Plan `eclipse_engine`**: Lens, Coils and Heart, six components each; starts with
  `eclipse_known`, or on day 45 if chapter 3 was lost; a shipment every 9 days at 70 % as the raid `eclipse_shipment`
  (`intercept_scouts`, `chance: 0%`); warnings at 33 %, 66 % and 90 %; complete =
  `defeat(engine_lit)`.
- **Relations**: dynamic; Senate 40, Cartel −5, Prospectors 15, raiders −70, Dominion −100;
  drift 2 a month; the default stances. The Senate stipend follows the Senate's standing. The raiders use `returns`, `raiding`,
  `allies` and `invites` (app 0.22.152).
- **Strategist**: aggression 1.0 (0.6 – 1.8, ±0.1 a month), calm after 3 wins.
- **Endings**: `engine_destroyed` (victory, set by `eclipse_assault`'s win), `engine_lit`,
  `last_base` (no bases left) and `senate_recognises` (`relation(senate) <= -60`).
- **Encyclopaedia**: the Guard, the Dominion, cosmium, the Eclipse Engine (once it is known
  of) and the Cartel (once chapter 8 has fired).

The finale mission `eclipse_assault` (in `missions/chapters.yaml`, with every other chapter) is an `assignment`: it waits until it
is won. It has [two parts](missions.md#missions-in-two-parts) (app 0.22.78): pickets at the Dark Moon, then a jump
into the `pocket` nebula to the Engine (a `dominion_outpost`), a guard fleet that comes again
every two minutes while the Engine stands, and a dreadnought. Three Thunderbolt wingmen come along.
Its win scores `engine_destroyed` and sets the flag.

The unit test `campaign::tests::the_default_campaign_runs_a_year_with_its_story_and_stays_consistent`
plays it for a year with the automatic player (which takes each choice's first option and
alternates mission results), a month at a time, checking that nothing refers to something that
is not there, that arcs only move forward, and that the serial and the Engine are under way.

## The `interceptor` campaign's Doomsday arc

`packs/interceptor/strategy/story.yaml` (app 0.10.2) expresses the original's story from the
[design analysis](../specification/design/original-analysis.md) — the gate chain the strategy
guide describes. Every estimate is marked `DERIVED` in the file.

- **Arc `doomsday`**: `alien_message_1` – `alien_message_5`, `summon_macarthur`,
  `final_mission`. Since app 0.22.31 (RQ-S-12, README §4.3, unknowns §11.2, **verified**) each message
  is intercepted after a battle with the AlienMessage goodies chance (7 / 7 / 5 / 5 / 4 %), from
  its month (February, April, June, August, November 2067 — here whole 30-day months 1 / 3 / 5 /
  7 / 10, *derived*) once its prerequisites are known: the previous message, the saucer
  examinations and the Doomsday pieces; it opens its (hidden) research topic. MacArthur needs
  three research topics; the final mission (`destroy_doomsday_weapon`) follows 24 – 48 hours later
  (`delay`, **verified**). It brings the MacArthur (`deliver`) and waits as an `assignment` (app 0.22.78).
- **Plan `doomsday`**: three stages (Structural, Weapon, Drive) with the original's counts by
  difficulty (8/8/9, 9/8/8, 10/8/7, 7/7/6, 7/6/5, unknowns §12.2, **verified** since app 0.22.31),
  shipments as the raid `doomsday_convoy` (the escorted alien freighter ambush) with a chance by
  difficulty, three warnings and `defeat(doomsday_complete)`.
- **Side missions**: the [scheduler](#side_missions) with four of the original's seven; Kabron
  pirates stay as a *derived* stand-in for the minor missions.
- **Strategist**: aggression from 0.7 (rise and fall *derived*) and the [aliens' economy](#strategist).
- **Videos** (app 0.12.0): each alien message also plays the original's transmission film,
  `video(original:alientrans1.smk)` – `alientrans5.smk`; the endings play the original's
  films (since app 0.22.75, **verified**: `animation2.smk` for the victory, `animation2-5.smk` for one that cost the MacArthur, `animation3.smk` for every defeat); and a new campaign opens with
  `campaign.intro_video: original:animation1.smk` (app 0.13.0) — which of the CD's films is the
  original's opening is *derived*.
- **Final mission** (app 0.22.78): two parts, as in the original (notes §19, **verified** but for the enemies' places):
  the squad at the black hole, then the base inside, to be destroyed with a Nova Bomb. It needs a Super Avenger
  that carries one. The outcome depends on where the player left: `scripts/finale.ois`.
- **Endings**: `doomsday_destroyed` and `doomsday_costly` (victories, with and without the MacArthur),
  `doomsday_failed`, `doomsday_complete` and `last_base`.
- **Texts from the original**: the warnings, MacArthur's prompt and two endings use the
  original's own text keys — `@orig.DD_WARNING1` – `DD_WARNING3`, `@orig.MAC_PROMPT1`,
  `@orig.DD_TOOLATE`, `@orig.S_LASTBASEDEAD` — read from the player's data at load.

The saucer examinations the message gates name are the original's topics 70 – 72 (**verified**
since app 0.22.27).

## Trying a story out

- `openinterceptor --campaign <id> --strategy-soak 365` plays a year headless and now prints the
  last monthly report and a story line: each arc's steps (`serial 12/12`), each plan's progress,
  the aggression and the ending reached (or `none`).
- `--check --campaign <id>` reports every story error below.
- On the strategy screen the **Archive** tab shows the plans under way, every standing and
  stance, the aggression, battles won and the unlocked encyclopaedia.
- **The event debugger** (app 0.16.13): **Ctrl+D** on the strategy screen adds a *Debug* list —
  *Arc <id>: step n of m* for each arc, then every event as *<id> - fired n, condition holds*
  (or *false*), evaluated now. *Fire now* on an event fires it whatever its condition
  (`Campaign::fire_event`): it counts as fired, its arc advances **only if it is the arc's next
  step**, its actions run and its choice is offered; the log records *Debug: fired event <id>*.
  A test event with `when: day >= 99999` is a handy way to run any action list by hand.
- **Start at a chapter** (app 0.16.13): `openinterceptor --campaign <id> --strategy --chapter
  <n>` plays a new campaign forward headless with the automatic player (`--strategy-soak`'s)
  until its **first** arc reaches step *n*, or for at most 1500 days, then opens the strategy
  screen there.

Not built yet: setting flags and plan progress directly (fire an event that does it).

## Errors

| Message | Cause |
|---|---|
| `events.x.check: 'y' is not daily, weekly, monthly, after_battle or on_research` | A wrong check period. |
| `events.x.arc: unknown arc 'y'` / `arcs.x.steps: unknown event 'y'` | An arc or step that is not defined. |
| `events.x.do: unknown action 'y' (known: …)` (also `.choices`, `plans.x.warnings`, `plans.x.complete`) | An action that is not an event action, or a wrong argument. |
| `events.x.when: …` (also `plans.x.start_when`, `encyclopaedia.x.unlock`, `campaign_end.victory`) | A condition that does not parse, or names something not defined. |
| `encyclopaedia.x.about: …` | A name that is no item, hull or module. |
| `plans.x.raid: unknown raid 'y'` | A plan shipping as a raid that is not defined. |
| `campaign_end.victory: unknown ending 'y'` (or `defeat`) | An end condition naming an ending that is not defined. |
| `save: the story's events or arcs do not match the loaded rules (was a mod changed?)` (or `plans`) | Continuing a save after events, arcs or plans were added or removed. |
