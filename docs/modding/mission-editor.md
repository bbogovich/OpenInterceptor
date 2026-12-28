# The mission editor

Change missions inside the game: their map, briefing, texts and simple settings, and make,
copy, rename and remove missions. Of the
[design](../specification/design/mission-editor.md) are built: ME1 (app 0.22.133), ME2 (app 0.22.134, the
map) and the first half of ME3 (app 0.22.136, [the Groups page](#groups)). Orders, waves, triggers,
goals and the test flight come later; the editor shows these parts as *not editable yet* and keeps
them exactly as they are.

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
| **Briefing and texts** | Name, order, briefing, the debriefing for each result, and the words of the radio lines. |
| **Fields** | Every setting that fits on one line, with the help text of the file format: sort order, star field, sun, surroundings, the player's ship and start, time limit and so on. |
| **Other parts** | What cannot be edited yet (waves, objectives, outcomes …) and whether the mission uses it. |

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

Not on the map yet: the places of waves, paths, and a handle to set a heading (type it instead).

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
- **Orders** (`goal`, `behaviour`, `change`, `escort`) come with the next part. They are kept.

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
