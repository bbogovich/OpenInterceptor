# Offering a mission in the campaign

A mission by itself is flown from the launcher. With an `offer:` block it also comes up in a campaign:
the block says how the player comes to it, when, what they must have first and whether it comes again.
Everything stands in the mission, so a mod with one mission is one file, and no file of the campaign has
to be changed. *(App 0.22.148; no mission of the default campaign or X-COM uses it.)*

| `by:` | The player … | Before `offer:` this was |
|---|---|---|
| `contact` | sees a flight cross the map and can go out to meet it | a [raid](strategy.md#raids) |
| `place` | finds something at a star that stays there for a while | a raid with `stays:` |
| `message` | is asked on the screen: fly it or decline | an [event](story.md#events) with `mission(…)` |
| `chapter` | comes to it as a step of the story | an event in an [arc](story.md#arcs) |

The examples are complete rules files for the `default` campaign: put one into `missions/` of a mod.

## A flight on the map: `contact`

```yaml
missions:
  night_raid:
    name: Night raid
    briefing: Two saucers are on their way. Stop them.
    player: {class: choose}
    roles:
      raider: {class: scout_saucer, count: 2, at: {distance: 6km}}
    objectives: {win: destroyed_all(raider)}
    offer:
      by: contact
      chance: 35%
      months: [2, 99]                       # from the third month on
      ready: {research: [heat_rays], craft: 2, pilots: 2}
      after: {lost: again, won: again, rest: 9d}
      approach: {faction: dominion, name: Night raiders, jumps: 3, to: base, speed: 180}
```

The raiders set out three lanes from one of the player's bases and fly to it along the lanes. If nobody
stops them they attack it, as any raid does (`strikes: no`: they only pass).

## Something at a star: `place`

```yaml
missions:
  the_wreck:
    name: The wreck
    briefing: Something drifts near the station, and it is not alone.
    player: {class: choose}
    roles:
      guard: {class: scout_saucer, count: 1, at: {distance: 5km}}
    objectives: {win: destroyed_all(guard)}
    offer:
      by: place
      chance: 30%
      after: {lost: never}                  # it is there once, for six days
      approach: {to: science_station, stays: 6d, known: yes, sighted: Something drifts near a science station.}
```

`to:` may be a star or a kind of place, here one of the systems with a science station.

## A question on the screen: `message`

```yaml
missions:
  distress_call:
    name: A call for help
    briefing: A freighter captain has seen saucers and would like somebody else to see them too.
    player: {class: choose}
    roles:
      raider: {class: scout_saucer, count: 1, at: {distance: 5km}}
    objectives: {win: destroyed_all(raider)}
    offer:
      by: message
      every: 6d
      chance: 40%
      requires: battles_won >= 2
      card: "A call for help | They are right behind us! Is anybody there?"
      after: {lost: again, won: never, rest: 12d}
```

It is asked when a craft is at home with a pilot who can fly, when nothing else is being offered, and
when [`tempo`](strategy.md#tempo) leaves some peace; until then it waits. With `waits: yes` it is an
assignment that stays at the base until it is flown, instead of now or not at all.

## A step of the story: `chapter`

```yaml
missions:
  interlude:
    name: Interlude
    briefing: The second movement is missing. So is the orchestra.
    player: {class: choose}
    roles:
      raider: {class: scout_saucer, count: 2, at: {distance: 5km}}
    objectives: {win: destroyed_all(raider)}
    offer:
      by: chapter
      arc: serial                           # may be left out: it is the campaign's only arc
      behind: ch02
      ready: {research: [heat_rays]}
      card: "Interlude | Somewhere between the chapters, a piano falls down the stairs."
```

It comes after `ch02`, and `ch03` waits until it is won. (With `after: {lost: never}` the story goes on
whatever the result.) `behind:` names an event or another mission with an offer, so a mod can carry on
where another one stops. Several mods may put chapters behind the same step: they come in the order the
packs are loaded. `arc(serial)` in conditions goes on counting the campaign's own steps only.

## All keys

| Key | For | Default | Meaning |
|---|---|---|---|
| `by` | all | *required* | `contact`, `place`, `message` or `chapter`. |
| `every` | contact, place, message | `9d` | Time between rolls. In a campaign with a `tempo:` contacts and places have no clock of their own. |
| `chance` | contact, place, message | 35 % | The chance of each roll. With a `tempo:` it is the weight of a contact or place beside the campaign's other raids. |
| `months` | all | always | `[first, last]`, whole 30-day months since the campaign began: `[0, 1]` is the first 60 days. |
| `requires` | all | none | Any [condition of the campaign](story.md#conditions) that must hold as well. |
| `ready` | all | none | The least the player must have (below). |
| `after.lost` | all | `again` | Once it was lost, declined or missed: `again` or `never`. |
| `after.won` | all | `never` | Once it was won: `never` or `again` (not for a chapter). |
| `after.rest` | all | `3d` | At least this long before it is offered again. |
| `card` | message, chapter | the mission's name | `"Title \| text"`: the card shown with it. Without the upright line it is a plain message. |
| `arc` | chapter | the only one | The arc it joins. Required where the campaign has several. |
| `behind` | chapter | the last step | The step it follows. |
| `waits` | message | no | It waits at the base until it is flown. |
| `approach` | contact, place | | Where it comes from and goes to: |
| `approach.faction` | contact, place | the first group hostile to the player | Who flies it. |
| `approach.name` | contact, place | the mission's name | What the map calls it. |
| `approach.sighted` | contact, place | the usual alert | What the alert says. |
| `approach.to` | contact, place | `base`; place: `system` | `base` (contact), `system` (any), a star, or a kind of place, such as `science_station`. While there is none of the kind, it does not come. |
| `approach.from` | contact | far away | A star, or a faction or company: one of its places. |
| `approach.jumps` | contact | | Instead of `from`: it sets out this many lanes from its target, or from the farthest star if none is so far. For maps with lanes. |
| `approach.speed` | contact | 600 | Map units an hour. |
| `approach.known` | contact, place | no | The player knows of it at once. Else a base's sensors must find it. |
| `approach.en_route` | contact | this mission | The battle when it is met on its way (with [`pursuit`](strategy.md#pursuit)). |
| `approach.strikes` | contact | yes | It attacks what it reaches. |
| `approach.stays` | place | *required* | How long it is there. |

A key that does not go with `by:` is an error that says which kind it is for. A mission that
[inherits](rulesets.md) another does not inherit its offer.

### `ready`

| Key | Met when |
|---|---|
| `research: [topics]` | all are finished |
| `craft: 2` | the player owns that many fighters (transports do not count) |
| `pilots: 2` | that many pilots are in service |
| `items: [ids]` | at least one of each is in a store or fitted to a craft |
| `tech: 2` | the enemy's level of technology, where the campaign has one, is that high |

Until all of it is met the mission is not offered. If something of it can **never** be met, such as a
topic nobody can research, the mission is left out of the campaign and `--check` says why. A chapter that
is left out does not hold up the story.

## What the content check says

Besides mistakes in the keys, `--check` warns of:

- `ready:` or `requires:` that can never be met;
- a chapter whose turn can come before its `ready:` can be met, with both days: the story stands still
  meanwhile;
- a chapter with a last month;
- a star no lane leads to, and a kind of place or a faction's place there never is;
- `every`, `chance` and `after` that bring it back so often that it is in the way of everything else.

The days are the earliest possible: research at the speed of the first base at the start, without a pause.

## Saved games

A mission is offered in games saved before the mod was added. A chapter that belongs before the point the
story has reached comes next; what was already told is not told again. Take the mod away and the rest goes on.

## What it is turned into

While the rules load, each block is written out as the raid or event you could have written yourself, with
the id `offer_<mission>`; other rules may ask for it: `fired(offer_interlude) >= 1`. The keys it needs
can be used directly as well: `jumps`, `after` and further values of `at` and `from` of
[raids](strategy.md#raids), `every`, `after` and `retry` of [events](story.md#events), and the condition
`fighters_owned`.

**Not possible with `offer:`:** attacks on a mine, a convoy or a station of a company (use `by: contact`
with `to:`, or the campaign's own [logistics rules](strategy.md#logistics)), and missions found by
intelligence (let a finding set a flag, and ask for it with `requires: flag(…)`).
