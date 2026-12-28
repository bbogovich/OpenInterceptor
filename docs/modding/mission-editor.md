# The mission editor

Change missions inside the game: their briefing and texts and their simple settings, and make,
copy, rename and remove missions. This is the first part (ME1, app 0.22.133) of the
[design](../specification/design/mission-editor.md). The map, the groups of ships, orders, waves,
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
| **Briefing and texts** | Name, order, briefing, the debriefing for each result, and the words of the radio lines. |
| **Fields** | Every setting that fits on one line, with the help text of the file format: sort order, star field, sun, surroundings, the player's ship and start, time limit and so on. |
| **Other parts** | What cannot be edited yet (groups, waves, objectives, outcomes …) and whether the mission uses it. |

Choose an entry at the left; at the right are its value, **Edit**, `<` `>` where there is a list
to pick from, and **Use default**, which takes your value away. A value marked *inherited* comes
from the base or from the mission it `inherit`s from. A number that is set per difficulty level
is shown as not editable.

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
- A gamepad can move about but not type.
