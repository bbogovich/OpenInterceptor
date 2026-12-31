# Mission editor

Stages ME1 to ME5 of the [design](../../specification/design/mission-editor.md). Three layers, each tested
on its own as far as it can be.

```mermaid
flowchart LR
  subgraph app["app (drawing and input)"]
    W["workshop.rs<br/>Mods and Packs pages"] --> E["editor/<br/>list, mission, texts, fields, textbox"]
  end
  subgraph content["content (no drawing)"]
    L["mission_edit.rs<br/>Library"] --- D["mission_edit/doc.rs<br/>Doc: undo, redo, save"]
    F["mission_edit/fields.rs"] --- S["files.rs + schema.rs"]
  end
  subgraph formats["formats"]
    R["yaml.rs (read)"] --- Y["yaml_write.rs (write, rewrite)"]
  end
  E --> L
  E --> D
  E --> F
  D --> Y
  L --> Y
  L --> R
```

## The map

```mermaid
flowchart LR
  P["app/editor/map.rs<br/>state and input"] --> V["view.rs<br/>projections, hit test, labels"]
  P --> Dr["draw.rs<br/>the three views"]
  P --> Pl["mission/plan.rs<br/>Plan: what stands where"]
  P --> M["content/mission_edit/map.rs<br/>drag, add, remove, properties"]
  Pl --> R["mission/mod.rs<br/>the battle's own set-up"]
  M --> Doc["Doc::set_all"]
```

`Plan::new` does not copy the battle's arithmetic: it **sets the battle up** with the same
functions, with every lot fixed (the largest count, the first class, a random bearing straight
ahead plus a ring that shows where else it may fall), brings the later groups in one by one,
parents first, and reads where the craft stand. A test compares the plan with real battles of the
default campaign's missions.

The editor loads its own `Content` (the campaign with this mod) once, with its own model cache,
because packs are numbered differently there than in the running game. The plan is made again only
when `Doc::revision` or the dragged changes differ, not every frame. During a drag it shows
`Doc::tried`, the mission as it would become; letting go calls `Doc::set_all`, one undo step.

## The Groups page

```mermaid
flowchart LR
  G["app/editor/groups.rs<br/>list, panels, popups"] --> Pk["pick.rs<br/>choose from a list"]
  G --> Cb["condition.rs<br/>the condition builder"]
  Cb --> Pk
  G --> Mg["content/mission_edit/groups.rs<br/>rows, set, rename"]
  Cb --> Mc["content/mission_edit/condition.rs<br/>split, text, check"]
  Mc --> S["script<br/>the game's own parser"]
  Mg --> Doc["Doc::set_all, rename_role"]
```

`groups::rows` turns one role into the page's rows, each with a `Control` that says how it is
changed; `groups::set` turns what was typed or picked into changes. A value that cannot be shown
whole becomes `Control::Kept`, so nothing is ever flattened.

`condition::split` offers the builder's shape only if writing that shape back gives **the same
syntax tree** as the original text, so the builder cannot change the meaning of a condition by
opening it. Another page can use the builder by making a `ConditionBox` and calling its `frame`.

A rename (`Doc::rename_role`) changes keys, name values and conditions in one undo step
(`groups::renamed`). Saving renames the key in the file's text first, so that the comments inside
the group survive.

A popup is drawn last (`GroupsPage::popup`), after the page and its *Back* button, and the page
under it is given no input. Each popup takes a focus layer of its own.

## The Orders page

```mermaid
flowchart LR
  O["app/editor/orders.rs<br/>list, lines, order grid, popups"] --> Pk["pick.rs"]
  O --> Cb["condition.rs"]
  O --> Mo["content/mission_edit/orders.rs<br/>group, possible, changes"]
  Mo --> W["content/orders/words.rs<br/>read, write, can"]
  Mo --> Doc["Doc::set_all"]
```

`orders::group` reads a role or wave into a `Group`: its lines (`words::read`) and what decides
whether they may be changed (`ai`, values per difficulty level). Every edit on the page makes a new
list of lines and hands it to `orders::changes`, which

1. writes nothing if the lines are the ones the group has;
2. checks them by the loader's rules, refusing only what **this** change would break;
3. calls `words::write`, puts back the file's own wording of unchanged lines, and returns one
   change for each of `orders`, `goal`, `escort`, `change`, so that undo takes them back together.

With a `path:` the implied *Travel* line is written out as soon as there are `orders:`, or the path
would no longer be flown. A wave without orders of its own shows its group's, as the loader does,
and gets a list of its own at its first change.

## The Waves page

```mermaid
flowchart LR
  W["app/editor/waves.rs<br/>time line, list, panel"] --> Pk["pick.rs"]
  W --> Cb["condition.rs<br/>the condition builder"]
  W --> Mw["content/mission_edit/waves.rs<br/>words, rows, list changes, time line"]
  Mw --> Mc["condition::split"]
  Mw --> Doc["Doc::set_all"]
```

A change builds the whole `waves:` list anew and writes it with `waves::write` (which also drops
`waves+:` and `waves-:` edits, since the list is then complete). An entry that was not touched is
the same tree as before, so `yaml_write::rewrite` copies its lines and comments. Waves are known by
their place in the list; nothing in the format names a wave by number.

`waves::timeline` is arithmetic on the file, not a battle: a time is shown only for a condition
that is one `time >` question, without `still:`. It is worked out again only when `Doc::revision`
changes. It takes the campaign's `jump_points.notice` as the least wait for
who comes by a jump point, and mirrors the order in `mission/mod.rs`: after a wave has come, `every` must pass and then
`after` runs again.

## The Goals page

```mermaid
flowchart LR
  G["app/editor/goals.rs<br/>ends, objectives, rewards, popups"] --> Pk["pick.rs"]
  G --> Cb["condition.rs"]
  G --> Mg["content/mission_edit/goals.rs<br/>rows, words, lines, changes"]
  Mg --> A["script/action.rs<br/>parse, one_of choices"]
  Mg --> Doc["Doc::set_all, together"]
```

A reward list is a list of action calls. `goals::lines` shows it as lines, with the choices and actions of a
`one_of(…)` below their lot; each line is found by an `At`, and `replace`, `add`, `remove` and `shift` make the
new list. A call is taken apart with the game's own parser (`split`) and put together again with `compose`, which
refuses what the loader would refuse. A list equal to the one the mission has is not written, so that a mission
keeps inheriting it. `Doc::together` makes the two changes of naming a one-line objective one step to undo.

**Rewards in the engine.** `one_of` stays one action through the battle. `Campaign::battle_result` replaces it
with the drawn choice's actions before anything reads them, so tally, salvage and capture see plain actions;
the lot is the campaign's saved `rng`, and none is drawn without a `one_of`.

## The Campaign page

```mermaid
flowchart LR
  P["app/editor/campaign.rs<br/>three panels, summary, popups"] --> Pk["pick.rs"]
  P --> Cb["condition.rs"]
  P --> O["content/mission_edit/offer.rs<br/>ways, keys, changes, summary"]
  O --> V["mission_edit/condition.rs<br/>Vocabulary"]
  O --> Doc["Doc::set_all, set_text, together"]
  O --> E["mission_edit/ready.rs<br/>suggest, journey"]
  O -.->|"same defaults, by a test"| L["content/offers.rs<br/>expand: the raid, event or chapter"]
```

The page knows the block through `offer::Key`, one entry for each value with its path, label, help,
control and the ways (`By`) it belongs to. `set` turns typed words into changes, writing each in one form
and refusing what cannot be meant; a value equal to the default is left out. `change_way` returns the
changes of another `by:` together with what would be lost, so that the page can ask. `apply` makes them
one undo step, and keeps a text written as `@key` in its text file. `summary` words the whole.

`named_by` looks through the YAML of the base chain and the mod (campaign, rules and strategy files) for
places that name the mission already.

**Two questions about the rules** are asked through `offer::suggest_ready` and `offer::journey_of`, once for each
revision of the mission. The suggestion reads the loaded rules, so it sees the mission as last saved; the journey
reads the block as it stands on the page. Because a value equal to its default is not written, the page's defaults
must be those of `content/offers.rs`: `the_defaults_are_the_engines` compares them.

**Conditions.** `condition::Vocabulary` is what the builder may ask about: the battle's questions about its
groups, or the campaign's about topics, factions, stars and so on (`script::campaign`). `ConditionBox::with`
takes either.

## The Check page

```mermaid
flowchart LR
  P["app/editor/check.rs<br/>the page, Show YAML"] --> K["content/mission_edit/check.rs<br/>check, target"]
  P --> Y["content/mission_edit/yaml_view.rs<br/>compare"]
  P --> T["app/editor/trial.rs<br/>a thread of runs"]
  P -->|"Next::TestFlight"| F["app/test_flight.rs<br/>swap content, fly, swap back"]
  K --> O["Doc::files → ContentConfig::overlay"]
  T --> O
  F --> O
  O --> L["Content::load<br/>the game's own loader"]
  T --> S["soak::run_def_watched"]
```

**Flying what is not saved.** `Doc::files` gives the files `save` would write, without writing
them; `ContentConfig::overlay` hands them to the loader (`content/overlay.rs`), which reads them
in place of the files on disk. Checks, trial runs and test flights therefore see exactly what a
saved mission would be, with the loader's own handling of texts, difficulty levels, `random:`
and scripts, and there is no second copy of that code.

`check::check` is the one place that says what does not fit: `Doc::problems` (the file schema) and
the validator's findings about this mission, each with the path of keys it names. The validator
(`crate::check::check_mission`) sets up battles and so lies above the content layer; the page
hands it in as a function.

A **trial** is a `std::thread` that owns a `ContentConfig`, loads the content itself and sends
each finished run through a channel; an `AtomicBool` stops it, and dropping the `Trial` sets it.
`MissionRun::groups_now` and `waves_now` (`mission/report.rs`) read what is told; they change
nothing, and the test flight's overlay uses them too.

A **test flight** may need other content than the game is playing, so `test_flight::start` swaps
`AppContext`'s content, sounds and skin and clears the model cache (it is keyed by pack number).
The mods page, with the editor and its undo steps, waits in `test_flight::Under`. While it does,
`transitions::switch` turns every way out of the flight into *fly again* or *back to the editor*.

## Data flow

1. `Library::open` reads the missions and texts of the base chain (merged in load order, as the
   loader does) and of the mod, keeping the mod's entries apart: each with its file.
2. `Doc::open` takes the mod's entry, or a copy of the base's. `Library::effective` merges base
   and entry and applies `inherit:`, so the pages show what would be flown.
3. Every change keeps the whole previous state (the entry and the typed texts): that is all undo
   and redo are.
4. `Doc::save` checks the entry against the schema, prepares every file, then writes texts before
   the mission.

## Writing without losing comments

The reader forgets comments and layout. `yaml_write::rewrite(old_text, new_tree)` therefore cuts
the old text into *chunks*, one per key or list item with the comments above it. A chunk whose
value is unchanged is copied; a changed block is gone into the same way; anything else is written
afresh under its old comments. The result is read back and compared with the wanted tree, and
nothing is written if they differ.

A scalar is left unquoted only if the reader itself reads it back unchanged in that place, so the
writer and reader cannot drift apart. The older `Node::to_yaml` is still used for saved games and
settings, which have no comments.

## Safety

`Library::open` accepts only a folder that, with links resolved, lies directly in the player's
mods folder. Every target file is checked again before writing: no symbolic link, and its folder
inside the mod. Files are replaced by `settings::write_whole` (write beside, rename). Writing
several files is not one transaction.

## Key symbols

| Symbol | Where | Does |
|---|---|---|
| `yaml_write::{write, rewrite, rename_key, same}` | `formats/yaml_write.rs` | Writing and comparing trees. |
| `Library` | `content/mission_edit.rs` | List, `new_mission`, `copy`, `rename`, `remove`, `effective`. |
| `Doc` | `content/mission_edit/doc.rs` | `set`, `set_text`, `undo`, `redo`, `save`. |
| `fields::{simple, later, read, show}` | `content/mission_edit/fields.rs` | The fields, from the schema. |
| `Plan`, `Stand` | `mission/plan.rs` | What stands where, without drawing. |
| `map::{drag, add, remove, properties}` | `content/mission_edit/map.rs` | A gesture on the map as changes to the mission. |
| `MapPage` | `app/editor/map.rs` | The Map tab. |
| `Flat`, `Orbit`, `hit`, `place_label` | `app/editor/view.rs` | The views' arithmetic. |
| `groups::{rows, set, renamed, check_name}` | `content/mission_edit/groups.rs` | The Groups page's rows and changes. |
| `condition::{split, check, rename, questions}` | `content/mission_edit/condition.rs` | A condition as questions, and back. |
| `GroupsPage`, `ConditionBox`, `Picker` | `app/editor/{groups,condition,pick}.rs` | The Groups tab and what lies over it. |
| `Editor` | `app/editor/mod.rs` | The pages, the questions, the check after saving. |
| `textbox::{TextBox, layout}` | `app/editor/textbox.rs` | Typing. |
| `orders::{group, possible, changes, new_line, move_line}` | `content/mission_edit/orders.rs` | The Orders page's lines, checks and changes. |
| `OrdersPage` | `app/editor/orders.rs` | The Orders tab. |

| `waves::{list, summary, fields, set, add, copy, shift, remove, timeline}` | `content/mission_edit/waves.rs` | The Waves page's words, rows, changes and time line. |
| `WavesPage` | `app/editor/waves.rs` | The Waves tab. |
| `goals::{value, set_end, warning, tasks, set_task, lines, compose, write}` | `content/mission_edit/goals.rs` | The Goals page's rows, words and changes. |
| `GoalsPage` | `app/editor/goals.rs` | The Goals tab. |
| `offer::{By, Key, Lists, way, set, change_way, apply, summary, named_by}` | `content/mission_edit/offer.rs` | The `offer:` block: what the Campaign page shows and changes. |
| `CampaignPage` | `app/editor/campaign.rs` | The Campaign tab. |
| `condition::Vocabulary` | `content/mission_edit/condition.rs` | The questions of a battle's or the campaign's conditions. |
| `action::{choices, write_choices, draw}` | `script/action.rs` | A `one_of(…)` taken apart, put together and drawn. |
| `words::{read, write, can, Line}` | `content/orders/words.rs` | A group's orders in words, whichever keys it is written with, and back to `orders:`; which orders a craft flies (app 0.22.136). |

## Orders as words

The pages need no knowledge of behaviours. `words::read` turns a role **as written** into
`Line`s: from `orders:` directly, else from `goal:`, `escort:`, `behaviour:` and `change:` (the
behaviour's first manoeuvre picks the word). A line with `own` set is how the craft fly anyway and
is never written. `words::write` puts the lines back as `orders:` and removes `goal:`, `escort:` and
`change:`. It is meant to be called only when the orders have been changed: a converted group gives
each craft its own formation place, so its battle is close to the old one but not the same.

| `check::{check, target, place}`, `yaml_view::{files, compare}` | `content/mission_edit/` | What does not fit; what will be saved. |
| `ready::{suggest, journey}` | `content/mission_edit/ready.rs` | Proposals for `offer.ready`; journey times. |
| `Trial`, `CheckPage` | `app/editor/{trial,check}.rs` | Trial runs; the Check tab. |
| `Request`, `Under` | `app/test_flight.rs` | The test flight and back. |
| `ContentConfig::overlay`, `overlay::{yaml_files, read_yaml}` | `content/overlay.rs` | Files read from memory. |

## What a mission asks of the player

`content/mission_edit/ready.rs` answers two questions for the page about the campaign, without drawing:

- `suggest(rules, mission)` proposes lines for `offer.ready`, each with its reason: the missile of `needs:`; a gun that
  disables, if a goal asks for something disabled, captured or scanned adrift; the first gun with which the toughest
  enemy that must be beaten falls in 80 hits (`FAIR_HITS`); and the research behind each, with its earliest day.
- `journey(rules, approach)` gives the shortest and longest time the enemy is under way and the time fighters from the
  first base need to the target, in hours. `None` where no way leads.

## Where later stages go

A new page is a module in `app/editor/` and a tab in `mission.rs`. A key leaves *Other parts* by
itself once the schema gives it a simple type; keys with pages of their own are filtered in
`fields.rs` as the texts are (`TEXTS`). `Doc::set` already takes a path into lists and maps.

## Debugging

A save that is refused says why in the line at the foot of the page. `--screen mods-edit` (or
`packs-edit`) opens the editor on your first mod; with `--click` and `--screenshot` this makes
pictures without a hand on the mouse.
