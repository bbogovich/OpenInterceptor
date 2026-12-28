# Mission editor

Stages ME1 and ME2 of the [design](../../specification/design/mission-editor.md). Three layers, each tested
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
| `Editor` | `app/editor/mod.rs` | The pages, the questions, the check after saving. |
| `textbox::{TextBox, layout}` | `app/editor/textbox.rs` | Typing. |

## Where later stages go

A new page is a module in `app/editor/` and a tab in `mission.rs`. A key leaves *Other parts* by
itself once the schema gives it a simple type; keys with pages of their own are filtered in
`fields.rs` as the texts are (`TEXTS`). `Doc::set` already takes a path into lists and maps.

## Debugging

A save that is refused says why in the line at the foot of the page. `--screen mods-edit` (or
`packs-edit`) opens the editor on your first mod; with `--click` and `--screenshot` this makes
pictures without a hand on the mouse.
