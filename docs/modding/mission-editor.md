# The mission editor

Change missions inside the game: their map, briefing, texts and simple settings, and make,
copy, rename and remove missions. Of the
[design](../specification/design/mission-editor.md) are built: ME1 (app 0.22.133), ME2 (app 0.22.134, the
map) and all of ME3: [the Groups page](#groups) (app 0.22.136), [the Orders page](#orders) and
[the Waves page](#waves) (app 0.22.139), and of ME4 [the Goals page](#goals) and
[the Check page](#check) with trial runs, the test flight and *Show YAML* (app 0.22.146), and of ME5
[the Campaign page](#campaign) (not yet released). Triggers come later; the editor shows what it cannot edit as *not editable yet* and keeps it
exactly as it is.

It writes the [mission format](missions.md) the game already reads, so a mission can be changed
in the editor one day and by hand the next.

## Opening it

*Options* > **Mods** (or **Packs**), choose a mod or pack **of your own**, then **Edit missions**.
The campaigns that came with the game are never changed: make a mod for them first (**New mod**).

## The list of missions

Your mod's missions stand first, then those of the campaign it builds on and of that campaign's
parents. The column at the right says where each comes from:

| From | Meaning |
|---|---|
| *this mod* | Only your mod has it. |
| *changed here* | One of the base that your mod changes. |
| a pack's name | Only the base has it. |

| Button | Does |
|---|---|
| **Open** | Edits the mission. |
| **New mission** | Writes `missions/new_mission.yaml`: the player's ship, one jump point, an order, and one group of enemies (a mission needs at least one group). The enemies' class is the one the base's missions use most. |
| **Copy** | A new mission beside the chosen one, with its own id and name. Comments come along if one file holds the whole mission. |
| **Rename** | Another id. Only for missions your mod made. Campaign files that name the old id are **not** changed. |
| **Remove** | Asks first. A mission of your own is deleted; one *changed here* is as the base has it again. |

**New**, **Copy**, **Rename** and **Remove** write to disk at once; undo does not cover them.

## A mission

| Tab | Holds |
|---|---|
| **Map** | Where everything is ([below](#the-map)). |
| **Groups** | Everything about each group of ships that is not on the map ([below](#groups)). |
| **Orders** | What each group and wave is told to do, and when that changes ([below](#orders)). |
| **Waves** | The mission's reinforcements ([below](#waves)). |
| **Goals** | How the mission ends, side objectives and what each result brings ([below](#goals)). |
| **Campaign** | Whether and how the campaign offers the mission ([below](#campaign)). |
| **Texts** | Name, order, briefing, the debriefing for each result, and the words of the radio lines. |
| **Fields** | Every setting that fits on one line, with the help text of the file format: sort order, star field, sun, surroundings, the player's ship and start, time limit and so on. |
| **Other parts** | What cannot be edited yet and whether the mission uses it. |
| **Check** | What does not fit, trial runs, the test flight and what will be saved ([below](#check)). |

Choose an entry at the left; at the right are its value, **Edit**, `<` `>` where there is a list
to pick from, and **Use default**, which takes your value away. A value marked *inherited* comes
from the base or from the mission it `inherit`s from. A number that is set per difficulty level
is shown as not editable.

## The map

The battlefield **from above** (ahead is up), **from the side** (ahead is to the right) and **in
depth**, a view that turns, pans and zooms. **V**, or the button under the tools, goes through:
all three, the two flat ones, and each alone. **Fit all** frames everything again. What is picked
in a view or in the list at the right is picked everywhere.

What you see is what a battle sets up: the editor runs the battle's own placing. Where a battle
draws lots, the map shows the range: a group with `bearing: random` has a ring it may stand
anywhere on, and `count: [2, 4]` reads *x2-4*. A group that arrives later is drawn hollow. One
that comes out of a hangar or a jump point is drawn there, with a line to its parent. *way in*
and *way out* are the jump points the game makes itself.

| Tool | Puts down |
|---|---|
| **Pick** | Nothing: picks and drags. |
| **Start** | The player's start. |
| **Group** | A group of the chosen class and faction (`roles.group_1` …). |
| **Jump** | A jump point. |
| **Rock**, **Mine** | A field, or with *How: one* a single object. |
| **Hole**, **Storm** | The black hole (a battle has one) and the ion storm. |
| **Box** | One other object of the pack: a pod, a hub, a wreck, a probe, a buoy. |

The class lists come from your pack and its bases, what the missions use most first. From above,
a thing is put at the height of the player's start; from the side, straight ahead or behind it.

**Dragging** in a flat view moves in that view's two directions, in steps of 10 m (**Shift**:
100 m). In depth it moves level; with **Alt**, up and down. One drag is one step to undo. A place
written as distance and bearing stays so, and stays relative to its `from:` group; a bearing
drawn by lot stays `random` and only the distance changes. A thing that stands where another
puts it (a hangar, a jump point) cannot be dragged, and the panel says why.

The panel shows the chosen thing's numbers: click one to type it, or use `<` `>`. **Remove**
takes it away. A group that conditions, waves or other groups name is not removed; the message
lists them. The same holds for the last group, and for a jump point that a role names by number.
**Surroundings**, first in the list, holds the environment, the sun's direction and the star
field's seed.

| In a view | Does |
|---|---|
| Right drag, two fingers, Shift+arrows | Pan. |
| Wheel, pinch, `+` `-` | Zoom. |
| Drag on empty space in depth, arrows after a click there | Turn. **Above**, **Side** and **All** are buttons in that view. |
| **F**, or double click in depth | Go to the picked thing. |
| Delete, Backspace | Remove the picked thing. |
| Esc | Put the tool away. |

Not on the map yet: the places of waves (they are set on the [Waves page](#waves)), paths, and a handle to set a heading (type it instead).

## Groups

A *group* is what the [mission format](missions.md) calls a role. The groups are listed at the
left with their number of ships; the chosen one's settings are in the middle and at the right.
Press a value to change it: you get a list to pick from, a box to type into, or one of the
editors below. A grey value is not written in the mission: it is what the game takes then. An
empty box typed in takes your value away.

| Panel | Holds |
|---|---|
| The group's own | Class, faction, how it is flown, how many, characters (`bold 3, cautious 1`), formation, aim, hull, speed, model state, broken systems, modules; *must survive*, *ring on radar*, *formation until near*, *not in briefing*, *never recovers*; while what holds the wingmen spare it, the hull it gives up at, when it scuttles itself or changes side. |
| How it comes in | When (at the start, or on a condition), the delay (`20s`, or `10s to 40s`), whether it is simply there, comes out of a ship's **hangar** or through a **jump point**, where it is measured from, distance, bearing, spread, room kept clear, heading and the ship it goes home to. |
| Scanning | Whether the player can scan it, how near, how long, whether only when disabled, and the message. |

- **Class.** Mark one or several: with several, every ship draws one. The lists hold what your
  pack and its bases define.
- **How many.** A number or a range (`2-4`), the same at every difficulty or one for each level.
- **Modules.** Each attachment point of a station or capital ship and what is mounted there.
  **As the class** goes back to the class's own. A class that places modules by position cannot
  be changed here, because a group's own list would drop them.
- **Kept.** A value the page cannot show in one box, such as one written per difficulty level,
  says so and is left as it is. A note below names the `random:` choices and difficulty
  `variants:` that also change the group, and the groups that only those bring.
- **Orders** are on [their own page](#orders); **Its orders** goes there for the chosen group.

**New** asks for a class and puts one ship (or station) 4 km ahead of the player. **Copy** makes
a second group with the same settings. **Rename** lists where the group is named and renames it
in all those places (roles, waves, conditions, objectives) as one step to undo; the words of
briefings and messages are not touched. **Remove** is refused while something names the group,
and says what does; the last group cannot be removed.

### The condition builder

Where the page asks *when*, a box opens with the condition as **questions**: what is asked
(every question of [the condition language](behaviours.md#the-condition-language), with its help), the group asked about, and for a
number a comparison. Each question can be turned round with `not`, and they are joined all with
*and* or all with *or*. The text they make stands below and can be typed instead. A condition
with brackets, both `and` and `or`, arithmetic or a question about one member is shown as text
only, and stays as written unless you change it. **OK** is only offered when the game's own
parser accepts the text.

## Orders

Choose a group or a wave at the left. Its orders stand at the top, one line each: **when** it counts,
the **order**, whom it is **about** and **how**. The last line whose condition has come true counts.
The page reads a group however the file writes it, with [`orders:`](missions.md) or with `goal:`,
`escort:`, `behaviour:` and `change:`. A grey line that reads *the craft's own way* is not in the file.

| To | Do |
|---|---|
| Change the order of a line | Choose the line, press an order. What that order cannot do without (whom, which behaviour, into whose hangar) is asked for first. |
| Add a change | **Add a change**, then build its condition. The new line copies the last; change its order. |
| Move or remove a line | **Up**, **Down**, **Remove**. Only the first line may do without a condition. |
| Change the rest | The right panel: **When** (the [condition builder](#the-condition-builder)), **About**, **Bring it to**, **Flown as** (a behaviour), and the distances and shares of the order. |

- **What the craft cannot do** is grey, and the reason stands below the grid: no tractor beam, no
  behaviour in the rules' `orders:` table, `board` without the mission's `boarding:`, or an order the
  engine does not have yet (*Scan*, *Mine*).
- **Old-style groups.** Nothing is rewritten until you change something. The first change of a group
  written with `goal:`, `escort:`, `change:` or `behaviour:` asks first: it writes `orders:` instead,
  and the battle is close to the old one but not the same, because each craft gets its own place in
  formation. **Undo** brings the old keys back. Lines you do not touch keep the file's wording.
- **Paths.** A `path:` is shown and kept. A *Travel* line with nobody and no place flies it; a line
  with a group or a place goes there instead.
- **Waves.** A wave follows its group's orders until you change them on its line in the list; then it
  has its own. Removing all of them makes it follow its group again.
- **Wingmen.** The player's orders take precedence, and the mission format takes no `orders:` for
  wingmen (`ai: wingman`, and likewise `target` and `idle`), so the page lists no lines for them and
  says why.
- A group whose orders are written per difficulty level is shown and left to the file.

## Waves

A *wave* sends more ships of a group: the mission's [`waves:`](missions.md). The list says for each
which group, how many, when, after which wait, how many times and out of what. A condition with a
plain meaning is put in words (*the wave before is beaten*, *90s of battle have passed*); any other
is shown as written.

| Button | Does |
|---|---|
| **Add a wave** | Asks for the group. The new wave comes once, when the group is beaten. |
| **Copy** | A second wave like the chosen one, below it. |
| **Remove** | Takes the wave away (**Undo** brings it back). |
| **Up**, **Down** | Change the order in the list, which matters only to the reader. |

At the right are the chosen wave's settings; press one to change it.

| Row | Key | What it takes |
|---|---|---|
| Group | `role` | One of the mission's groups. |
| Comes when | `when` | The [condition builder](#the-condition-builder). A wave needs a condition. |
| Then waits | `after` | `45s`, or `60s to 90s` for any time between. |
| Again every | `every` | It comes again this long after it last came, while the condition holds. |
| At most (times) | `times` | How often at most; with *Again every* there is no limit unless set. |
| How many | `count` | A number or a range; empty: as the group. |
| Comes by | `at` | *As the group*, *simply there*, a ship's **hangar** or a **jump point**. |
| Measured from, distance, bearing, spread, kept clear | `at.…` | Only once the wave has its own `at:`, which replaces the group's whole. A change of *Comes by* starts from the group's place. |

A value written per difficulty level, and a wave's own `orders:`, `path:` and `still:`, are named
and kept. A note names the `random:` choices and difficulty `variants:` that also change the waves.

### The time line

Above the list each group has a line. It shows **only what the file fixes**: groups there at the
start, and arrivals and waves whose condition is just a time (`time > 70s`), with their `delay:`,
`after:`, `every:` and `times:`. A bar's width is the range between the earliest and the latest.
Everything else depends on the battle and is written at the right (*when the wave before is
beaten*). The time a jump point is open before somebody comes out is counted; a busy hangar may hold a wave
back longer. No trial battle is flown.

Removing a group that a wave sends is refused until the wave is gone; renaming a group renames it
in the waves too.

## Goals

### How it ends

| Row | Key | Meaning |
|---|---|---|
| Won when, Lost when, Draw when | `objectives.win`, `lose`, `draw` | Built with the [condition builder](#the-condition-builder). *Lost* is asked first. |
| Secured when, Then over when | `objectives.secured`, `over` | *Secured*: won, while the battle goes on until the player leaves or is lost, or until *over* holds. |
| Time limit, At its end | `timer.after`, `then` | A time such as `20min`, and the result when it runs out (draw unless said). Emptying the time takes the whole limit away. |
| Goals, briefed | `orders` | The primary goals in a few words, as the briefing names them. |

A line under the rows warns when the mission **cannot end** (no *won*, *lost*, *secured* or time
limit) or **cannot be won**. A value written per difficulty level is left to the file.

### Side objectives

**Add objective** makes a secondary one that is met if the player is alive at the end; change it
from there. **Remove**, **Up** and **Down** act on the chosen one. The order of objectives that the
mission of a base campaign has is the base's and cannot be changed in a mod.

| Row | Key | Meaning |
|---|---|---|
| Kind | `secondary` or `tertiary` | A bonus, or for the intelligence service. |
| Name | `text` | What the briefing and debriefing call it (the id when not set). |
| Met once | `when` | Met once this has held. |
| Holds at end | `keep` | Met if this holds when the battle has been won. One of the two is needed. |
| Hidden | `hidden` | Not told until it is met. |
| About group | `about` | Dropped when a campaign sends none of that group. |

The `optional:` objectives of the [format](missions.md) are not on this page.

### What it brings

At the left are the results (*won*, *lost*, *draw*, *left early*, *shot down*) and the side
objectives, each with its rewards on one line. Choose one; at the right its rewards stand in plain
words, one to a line. **Add** and **Change** open a box: *What* (the kind of reward, with its help)
and its values. A name the pack knows (a topic, an item, a craft, a page …) is picked from a list;
**Type** enters another. **Remove**, **Up** and **Down** act on the chosen line.

**One of several, drawn by lot** is a kind of reward. Its choices stand below it, each with its
weight and share, and each choice's rewards below that. With a choice or one of its rewards chosen,
**Add** adds to that choice; **Add a choice** adds another; **Change** on a choice sets its weight.
The kinds are those of [the action list](missions.md#actions). A `script(…)` and anything the page
does not know is shown as text and kept.

## Campaign

A mission can bring itself into the campaign: its `offer:` block says how. Nothing else in the campaign's
files has to name it. The page edits that block; a value it does not show in grey is written in the mission,
a grey one is what is done anyway and is never written.

At the left, choose how it is offered:

| Choice | `by:` | The player |
|---|---|---|
| **Not offered** | no `offer:` | Flies it only from the Launcher and in the simulator. |
| **An enemy crosses the map** | `contact` | Sees it coming from star to star and can meet it. |
| **A place to go to** | `place` | Finds it at a star, where it stays a while. |
| **A message** | `message` | Takes the battle or lets it go. |
| **A chapter** | `chapter` | Gets it in its turn in a story, with a title card. |

Another choice keeps the values that still fit. If some do not, the page lists them and asks first.

In the middle, **When**:

| Row | Key | Takes |
|---|---|---|
| Tried every, Chance | `every`, `chance` | `9d`, `12h` (a plain number is days); `35%` (a plain number is percent). Not for a chapter. |
| From month, To month | `months` | 30-day months, 0 the first; empty is no end. |
| Only if | `requires` | The [condition builder](#the-condition-builder), with the campaign's questions. |
| Research done, Items owned | `ready.research`, `ready.items` | Marked from a list. |
| Fighters, Pilots, Enemy tech | `ready.craft`, `ready.pilots`, `ready.tech` | At least this many, or this level. |
| If lost, If won | `after.lost`, `after.won` | *again* or *never*. A chapter that was won is always over. |
| Rest after | `after.rest` | The shortest time before it is offered again. |

**Suggest** proposes what the player should have, each line with its reason: an item the mission needs, a gun that stops
engines where something is to be stopped, a gun that is a match for the toughest enemy, and the research that opens them.
It goes by the mission as it was last saved. **Take these** adds the lines to what is there.

In a campaign that plans the enemy's attacks by the month (`tempo:`), a contact or a place shares those
attacks: the chance is its weight in the draw and *Tried every* is not used. The page says so.

At the right, what belongs to the way chosen:

| Way | Rows | Keys |
|---|---|---|
| Contact | Who, Shown as, Alert says, Sets out from *or* jumps away, Goes to, Speed, Known at once, Met on its way, Attacks | `approach.faction`, `name`, `sighted`, `from`, `jumps`, `to`, `speed`, `known`, `en_route`, `strikes` |
| Place | Who, Shown as, Alert says, Goes to, Known at once, Stays | `approach.…`, with `stays` (a place needs it) |
| Message | Card title, Card text, Waits at base | `card`, `waits` |
| Chapter | Card title, Card text, Story, Comes after | `card`, `arc`, `behind` |

Below a contact's rows stands how long it is under way, and how long fighters from the first base need: the player's
warning. A map that is drawn anew for every game has no such times.

The names in the lists are those of your pack and its bases. *Sets out from* and *jumps away* exclude each
other: setting one takes the other away. A text the mission keeps as `@key` is shown and changed as its
words. The box at the bottom says the whole in plain words. A value typed into a box is taken before
anything else you press does its work; one that does not fit stays in its box with the reason below.

If the campaign's own raids, events, side missions or stories already name the mission, the left panel
lists where. An offer does not replace them: the mission then comes up in both ways.

A block the page cannot read (an unknown `by:`, or none) is named and left alone.

## Check

Everything here takes the mission **as it stands in the editor**, unsaved changes included.
Nothing is written.

### What does not fit

The mistakes in this mission that the [validator](validating.md) finds: unknown names, a group or
wave that can never come, a battle that cannot end, craft inside each other, a chapter that blocks the
story. A *fault* must be mended; a *warning* flies, but probably not as you meant. **Go there** (or a second press on the row) opens the page and chooses
the group, wave, text or field. **Check again** asks once more. The game stops reading a mission
at its first mistake, so another may show once that one is mended. A mission with a fault is left
out of the game.

### Test flight

Choose **Level**, **Craft** (unless the mission fixes it) and **Wingmen**, then **Fly it now**.
*Wingmen* takes that many of your craft along, in place of the ones the mission brings, as a
campaign's squadron does; they have the class's own weapons. A mission with `random:` choices
draws one, as any battle does.

With **Show orders and waves**, a box at the right of the screen lists each group (who is left, what it is
doing, how far the nearest is) and each wave (whether it has come). In the flight's menu (**Esc**),
**O** shows or hides it, **R** flies again and **L** goes back to the editor; so does **L** or
**Esc** on the debriefing. You come back to the same page with your changes and undo steps.

A test flight belongs to no campaign: its outcomes are not applied and no saved game is read or
changed.

### Trial runs

The computer's pilot flies the mission 1, 5, 10 or 20 times, without pictures, with the level,
craft and wingmen chosen for the test flight. The page stays usable meanwhile; **Stop** keeps the
runs already flown. A run that is not decided after 10 minutes of battle is stopped. Each run
says how it ended and when, who was left, and which groups and waves never came; a line at the top
sums them up. Run number *n* always draws the same lots, so the same mission gives the same report.

Trial runs find a mission that hangs and a wave that never comes. They are a **poor guide to how
hard a mission feels**: the computer does not fly as you do.

### Show YAML

Each file **Save** would write, with what is there now at the left and what will be saved at the
right; changed lines are marked. For a base mission that your mod does not have yet, the left side
is the base's definition. With nothing to save, the file is shown as it is.

## Saving

**Undo**, **Redo** and **Save** are at the top. Leaving with unsaved changes asks whether to save
them. Closing the game does **not** ask.

| Keys | Do |
|---|---|
| Arrows, Tab, Enter | Move between buttons and rows, and press. |
| Esc | Back. |
| Ctrl or ⌘ with Z, Y, S | Undo, redo, save. ⌘⇧Z also redoes. |
| While typing: Enter, Esc | Take the text, or leave it as it was. |
| While typing a long text: Shift+Enter | A new line. |
| While typing: ⌘V | Paste. |

## What Save writes

- The first time a mission of the base is saved, all of it is **copied into your mod** as
  `missions/<id>.yaml`, under the same id, so that it replaces the original. Later changes to the
  base mission then no longer reach your copy where it has a value of its own.
- Comments at the head of a mission are kept, and those inside it where that part was not
  changed. Other missions in the same file are not touched.
- A setting you removed that the base also has is written as `key: ~`, which
  [takes it away](rulesets.md).
- Texts go into `text/<language>/`, into the file that has the key or else `<id>.yaml`. A key that
  other missions use too (such as a shared debriefing) is left to them: your mission gets a key of
  its own.
- Each file is written beside its place and then renamed, so a crash leaves the old or the new
  file, never half of one.

After saving, the game reads your mod once as it would at the start and shows the first fault it
finds. That check is skipped for campaigns that need the original game's data.

## Limits

- Texts are edited in the language the game is set to; there is no language chooser yet.
- A mission that stands in two files of the same mod cannot be opened.
- A gamepad can move about but not type, and cannot drag on the map.
