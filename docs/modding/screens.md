# Screen layouts

A **screen layout** says where a screen's parts go. The engine owns what each screen does and
what its parts are — the *widgets* — and gives each a default place; a pack moves the widgets it
wants, one at a time (app 0.16.0, plan item 6.1). It is the companion of a [skin](skins.md): the
skin decides how things look, the layout where they are.

Requirement: [R-CPN-011](../specification/requirements/campaigns.md#r-cpn-011-screens-and-skins).
Every key with its type: [Mod file reference › `screens`](reference.md#screens). How the screen
reads it: [Architecture › Presentation › Widgets and screen layouts](../implementation/architecture/presentation.md#widgets-and-screen-layouts-appwidgets-contentscreens).

A layout comes in two forms:

- **The testbed layout** — `testbed_layout` (app 0.22.76) moves the five widgets of the engine's single-grid
  strategy screen (below). Every campaign has it. In a campaign with a screen set the player
  chooses between the two with *Options › Strategy layout*, remembered per campaign. Its older
  place, `screens.starmap`, still works; `--check` asks you to move it.
- **A screen set** (app 0.17.0, plan item 6.9) — a campaign's strategy interface as several
  screens, as the original game has: each screen a background and widgets the pack defines itself,
  linked by buttons ([Screen sets](#screen-sets-app-0170)).

## The strategy screen's widgets

| Widget | What it holds |
|---|---|
| `top` | The top bar: date, funds and score; the base switcher; one button per clock speed (by default pause and four speeds; [`clock`](strategy.md#clock)); *Save*; *Menu*. |
| `map` | The star map, with the hover label and the legend along its bottom edge. |
| `nav` | The ten buttons that choose the list (two rows of five). |
| `info` | The selection on the map: its name, its details and up to four action buttons. |
| `panel` | The chosen list: its title, the rows, the selected row in full and its action buttons. |

The engine's own layout, in a 1280 × 720 design space:

```yaml
testbed_layout:
  design: [1280, 720]
  widgets:
    top: [0, 0, 1280, 44]          # x, y, width, height
    map: [8, 52, 790, 660]
    nav: [806, 52, 466, 72]
    info: [806, 132, 466, 212]
    panel: [806, 352, 466, 360]
```

## Moving a widget

Put a `testbed_layout` section in any rules file of your pack (for example `rules/screens.yaml`).
Name only what you move; the rest keep the engine's places:

```yaml
# rules/screens.yaml — the map on the right, the lists on the left
testbed_layout:
  widgets:
    map: [482, 52, 790, 660]
    nav: [8, 52, 466, 72]
    info: [8, 132, 466, 212]
    panel: [8, 352, 466, 360]
```

A later pack changes a layout the same way, so an addon can move one panel of a campaign's
screen without restating the others.

## The design space and the window

The rectangles are written in the layout's `design` space. Unlike a cockpit, which keeps its
proportions and is centred, a screen **fills the window**: the design space is stretched to the
window's width and height separately, so a rectangle at the right edge stays at the right edge on
any window shape. Text and button heights scale by the smaller of the two stretches (never below
half size), so they stay legible on a small window.

Write a new `design` when you lay a screen out from scratch at another size:

```yaml
testbed_layout:
  design: [1920, 1080]
  widgets:
    top: [0, 0, 1920, 60]
    map: [12, 72, 1200, 996]
    nav: [1224, 72, 684, 96]
    info: [1224, 180, 684, 320]
    panel: [1224, 512, 684, 556]
```

When you change `design`, give every widget a rectangle in the new space: one left out keeps the
engine's 1280 × 720 numbers, which are then read in your space.

Keep the `info` and `panel` widgets at least about 300 × 200 design units: they leave room for a
nine-slice frame's corners, the title, a few lines and a row of buttons.

## Background

`background: images/ui/starmap_frame.png` names an image drawn over the whole window, stretched
to fit, behind every widget (app 0.16.2; in 0.16.0 it was read but not drawn). It is loaded the
first time the screen draws; an image that cannot be loaded is reported once on standard error
(`screens.starmap.background <file>: …`, its internal name) and the screen falls back to the skin's `background`
colour. Leave room in the picture where the map and panels sit, since they draw over it.

## Screen sets (app 0.17.0)

Set `strategy_screen` in the campaign file to the id of the first screen, and the strategy layer
opens on that screen instead of the testbed layout:

```yaml
# campaign/campaign.yaml
campaign:
  strategy_screen: command      # screens.command is the first screen
```

Each screen is a `screens.<id>` entry whose widgets are written **in full** — a mapping with a
`kind` and a `rect` — rather than as a bare rectangle. The widget's name is yours (it is only used
in error messages and to replace it from a later pack); its `kind` says what it is.

```yaml
# rules/screens.yaml — a two-screen set
screens:
  command:
    design: [640, 480]
    background: images/ui/command.png
    widgets:
      map:     {kind: map, shape: round, rect: [20, 40, 380, 380]}
      overview: {kind: map, source: minimap, shape: round, rect: [480, 40, 120, 120]}
      day:     {kind: value, value: weekday, rect: [440, 360, 180, 16], size: 11, align: centre}
      date:    {kind: value, value: date_long, rect: [440, 380, 180, 16], size: 11, align: centre}
      funds:   {kind: value, value: money, rect: [440, 400, 180, 16], size: 11, align: centre}
      to_lab:  {kind: button, rect: [440, 200, 80, 28], label: Research, action: open(lab)}
      pause:   {kind: button, rect: [440, 240, 28, 28], images: {up: images/ui/pause.png, down: images/ui/pause_down.png}, action: speed(0)}
      run:     {kind: button, rect: [472, 240, 28, 28], images: {up: images/ui/run.png}, action: speed(1)}
      status:  {kind: value, value: selection, rect: [20, 450, 400, 16], size: 10}
  lab:
    design: [640, 480]
    background: images/ui/lab.png
    widgets:
      title:  {kind: text, text: "@ui.lab.title", rect: [20, 16, 600, 20], size: 14}
      topics: {kind: list, source: research, rect: [20, 48, 600, 380]}
      back:   {kind: button, rect: [560, 440, 60, 28], label: Back, action: back}
```

### Keyboard and gamepad

A set needs nothing for them (app 0.22.65): every button, list row, stepper, socket, knob stop, map
object and 3D view takes part, and the [focus](../user-guide/campaign.md#keys) goes to the nearest one in
the direction pressed. Two things help it: put controls that belong together in rows or columns, and
write the widgets in the order Tab should visit them. The frame has the skin's `text` colour.

A click on a `map` with `source: minimap` centres the big map there (app 0.22.65).

### Screen keys

| Key | Type | Default | Meaning |
|---|---|---|---|
| `design` | `[width, height]` | `[1280, 720]` | The space the rectangles are written in. |
| `background` | asset | none | Drawn over the whole design space, under the widgets. Any asset reference: a pack file or `original:<file>#<id>`. |
| `dialog` | bool | `false` | Drawn over the screen under it instead of on its own. |
| `frame` | `[x, y, w, h]` | none | A box in the look of the skin's [prompts](skins.md), drawn under the widgets, with what is under the dialog dimmed (app 0.22.57). |
| `frame_style` | 0 – 3 | 0 | Which of the skin's `dialog.kits` the box has: 0 is `rows2`, 1 – 3 are `style1` – `style3`. A skin without kits draws its panel. |
| `clock` | `run`, `pause` | `run` | Whether the campaign clock runs while this screen is on top (app 0.22.12). |
| `history` | whole number | 29 | On the first screen: how many screens Back remembers (app 0.22.12). |
| `widgets` | map name → widget | none | Drawn in the order written. |

A screen of a set **keeps its shape**: the design space is scaled by one factor to fit the window
and centred, as a [cockpit](cockpits.md) is — not stretched like the testbed layout. Only the top
screen (or dialog) takes the mouse; the ones under it are drawn but inert. Images are loaded once
and kept; one that cannot be loaded is reported on standard error once
(`strategy screen image <reference>: …`) and left out.

### Widget keys

| Key | Type | Default | Meaning |
|---|---|---|---|
| `kind` | `image`, `button`, `value`, `text`, `list`, `map`, `info`, `check`, `anim`, `graph`, `knob`, `model`, `dropdown`, `gauge`; since app 0.22.81 `pan`, `facts`, `stats`, `stations` | `image` | What the widget is (below). |
| `rect` | `[x, y, w, h]` | *required* | Where it goes, in the design space. |
| `image` | asset | none | An `image` widget's picture; a button's `up` image. |
| `images` | `{up, down, hover, disabled}` | none | A button's state images; a missing state draws `up`. |
| `action` | action | none | What a button does ([Actions](#actions)). |
| `value` | name | none | A `value` widget's value ([Values](#values)). |
| `source` | name | none | A `list` widget's list, or `minimap` on a `map`. |
| `text` | text or `@key` | none | A `text` widget's text. |
| `label` | text | none | A button's caption: drawn as a skin button when it has no images, else over its image in `font`, centred unless `at` says otherwise (over an image since app 0.22.55). |
| `size` | number | 12 | Text size in design pixels (at least 4). |
| `colour` | `[r, g, b]` or `[r, g, b, a]` | the skin's `text` colour | Text colour, 0 – 1. |
| `align` | `left`, `centre`, `right` | `left` | Text alignment in the rectangle. |
| `font` | name | none | A [sheet font](skins.md#sheet-fonts-app-0225) of the skin: the text is placed by the original's rules ([below](#text-in-sheet-fonts-app-0225)) and `size` is unused (app 0.22.5). |
| `at` | `[x, y]` | none | With `font`: an anchor point instead of the rectangle. |
| `monospace` | bool | `false` | With `font`: every character in a cell of the widest glyph. |
| `row_height`, `row_size`, `header`, `title_font`, `detail`, `detail_font`, `buttons` | | | A `list` in a sheet font: where its parts go ([Lists in sheet fonts](#lists-in-sheet-fonts-app-0227), app 0.22.7). |
| `style`, `columns`, `bar`, `up`, `down` | | | A `list` in a sheet font as the original's list box: rows, columns, the pulsing bar, scroll arrows ([Compact list boxes](#compact-list-boxes), app 0.22.9). |
| `centre`, `pos` | `[x, y]` | none | A sprite widget placed by its image's size: centred on the point, or its top-left at it (then `rect` may be left out). [Sprite buttons](#sprite-buttons-toggles-and-radio-groups), app 0.22.10. |
| `images.sprite`, `images.states` | asset, 1 – 8 | none, 2 | A button's states as consecutive sprites: `original:sprite#N` is state 0, `#N+k` state k. With 1 state nothing is drawn when up. |
| `fire_on_press`, `repeat` | bool, `[delay, interval]` | `false`, none | A button fires when pressed instead of released; held, it fires again after `delay` ticks every `interval` (1/60 s). |
| `group`, `selected` | name, bool | none, `false` | A radio group: the chosen member stays latched (pressed image); `selected` (else the first) starts latched. On a `check`: starts on. |
| `sound` | name | the skin's for the kind | The interface sound when pressed: a name in the rules' `sounds:`, or `none` (app 0.22.15). |
| `tip` | text or `@key` | none | Hover help: a floating box after the cursor rests on the widget (app 0.22.15; [Sounds, hover help and animations](#sounds-hover-help-and-animations)). |
| `travel` | `[dx, dy]` | `[0, 0]` | A `gauge`: how far its picture moves from empty to full — a slider (app 0.22.56). |
| `frames`, `interval`, `with_clock` | list of assets, ticks, bool | none, 6, `false` | An `anim`: its frames in turn, one every `interval` ticks (1/60 s), looping; `with_clock` only while the campaign clock runs. |
| `shape` | `rect`, `round` | `rect` | A map's viewport: `round` clips it to the circle inside the rectangle. |
| `outpost_marker` | asset | a small square | A `map`'s marker under a star with an outpost (app 0.22.26; `interceptor`: row 916, **verified**). |
| `markers` | map of kind → asset | shapes | A `map`'s icons (app 0.22.39, RQ-UI-19): `base` (with a red / green progress bar under it while the base is built), `alien_base` and `alien_outpost` (the rival's places the player knows of — within a base's sensor range, *derived*; the outpost's blinks on 3 of every 6 steps), `freighter` (an outpost freighter flying a load), `contact`. A kind without an image is drawn as a shape. `interceptor`: 902, 903, 917, 606, 608 (**verified**, unknowns §1.2). A battle fought off-screen shows as a translucent red square for 5 of every 10 steps. |
| `y_range`, `y_steps` | `[low, high]`, number | fitted, 18 / about 6 | A `graph`'s fixed y range in that many grid steps (the original's income report: `[0, 18000]`, 18); without it the range fits the values (app 0.22.22). |
| `span` | number | 12 | The months a relations graph shows ([The relations report](#the-relations-report-app-022152), app 0.22.152). |
| `marks` | list of numbers | none | Reputations, per cent, that a relations graph marks with a dashed line across it, named at the right (app 0.22.152). |
| `palette` | list of `[r, g, b]` | each one's own colour | A relations graph's line colours, by place among everyone charted: factions first (in `relations.start` order), then the corporations. The list beside it takes the same colours (app 0.22.152). |
| `chart` | `{grid, axis, text, mark, levels}` | the original's greens | The colours, `[r, g, b]` each, of a `graph` (its lines behind, axes, numbers and months, low and high lines; `colour` is the graph's own line) and of an activity `map` (`text` for the legend, `levels`: four colours for none, 1 – 5, 6 – 15 and 16+ a month) (app 0.22.62). |
| `base_portraits`, `base_portrait_frames` | list of assets, number | none, 1 | A `map`'s system picture for a system with the player's base (first) and, for when the map has them, enemy bases (second), animated over that many rows (app 0.22.22). |
| `knob` | `{frames, count, stops, reach, lamps_off, lamps_on, unavailable}` | none | A `knob`'s turning frames (rows N … N + count − 1, at `pos`), its click points (one per level), the px around a point that picks it (14), and a lamp per point (app 0.22.22). |
| `panel` | name | none | The panel the widget belongs to: `hide(<panel>)` and `show(<panel>)` hide and show it (app 0.22.23). The panel `own_probe` (app 0.22.108) shows itself, while one of the player's probes is selected. |
| `panel: "!<name>"` | text | none | Since app 0.22.79: the widget shows while that panel is hidden. The screen's own key `hidden: [<panel>, …]` lists the panels hidden when it is first opened. Since app 0.22.118 several may stand here, parted by commas (`"!reports,!topics"`): the widget shows only while all of them say so. |
| `hot` | `[x, y, w, h]` | the picture | Since app 0.22.79: where a button is pressed, when that is not its whole picture (keys whose pictures' corners overlap). |
| `zoom_levels` | list of numbers | none | A `map`'s fixed zoom levels in map units per design pixel, in place of free zoom (app 0.22.21, [Zoom levels](#zoom-levels)). |
| `months`, `legend` | list of text | Jan … Dec, none | A `graph`'s month names (January first), and the labels of a finance graph's low / high lines or of an activity map's four classes; text keys allowed (app 0.22.21). |
| `labels` | `{font, colour, base_colour, rise, base_rise, box, cycle, margin, size}` | none | A `map`'s labels the original's way ([Map labels](#map-labels), app 0.22.17). Without it every star's name is drawn beside it. |
| `slots`, `slot_size` | list of `[x, y]`, `[w, h]` | none, `[76, 75]` | A hangar `list`'s sockets on the art (centres): the selected craft's hard points as icons only — the hull's slots in order, each with its fitted item's icon; a click selects a socket (app 0.22.17; icons only since app 0.22.21). |
| `slot_icons`, `slot_unusable`, `slot_empty`, `slot_selected` | map of item id or kind → asset, then assets | none | The sockets' images: a fitted item's icon by item id, else the 3D model the item [`shows`](strategy.md#items-and-hulls) (app 0.22.146), else the icon of its kind; the image on sockets past the hull's hard points, the image on a hard point with nothing fitted (`slot_empty`, app 0.22.55), and the selected socket's overlay drawn at (+1, +1) (app 0.22.21; replaces 0.22.17's `slot_font`). An image larger than `slot_size` is scaled down to it, so art can be painted at twice the design size (app 0.22.55). |
| `slot_feather` | number | 0 | Since app 0.22.79: fades the outer pixels of `slot_selected`, for a halo painted on another background. |

| `kind` | Draws / does |
|---|---|
| `image` | A picture stretched over its rectangle. |
| `button` | Its state image, else its `label` as a skin button, else nothing — an invisible **hot spot** over art that already shows the button, outlined while the mouse is over it. A click runs its `action`. |
| `value` | A live value as one line of text. |
| `text` | Fixed text, wrapped to the rectangle; a value starting with `@` is a [text key](text.md). |
| `list` | One of the strategy screen's lists with its rows and buttons, as in the testbed layout: `bases`, `research`, `build`, `market`, `factory`, `hangar`, `contacts`, `supply`, `archive`, `reports`, `messages`; since app 0.22.17 also `databank` (the topics researched, each with its description, then the encyclopaedia's unlocked entries) and the six status reports `report_income`, `report_finance`, `report_alien`, `report_xcom`, `report_outpost`, `report_player`; since app 0.22.152 `report_relations`, `report_relations_factions` and `report_relations_companies`; since app 0.22.81 `debriefing` ([the table](#briefing-and-debriefing-displays-app-02281)). |
| `map` | The star map: pick, hover, zoom and pan as in the testbed layout. With `source: minimap` it is a small overview of the whole map instead — no names, no legend, not zoomed or panned. |
| `info` | The selected object's details and its action buttons. |
| `check` | A check row (app 0.22.10): a lamp at its left that a click toggles — `images: {sprite, states: 2}` (off, on) or `{up, down}` — and its `label` 20 px to the right in the skin's text-button font. |
| `graph` | A status report's line graph of a month-by-month `source` (app 0.22.21, [Report graphs](#report-graphs)), or of relations over time (app 0.22.152, [The relations report](#the-relations-report-app-022152)). |
| `knob` | A view knob that sets a `map`'s zoom level (app 0.22.22, [Zoom levels](#zoom-levels)). |
| `model` | A turning 3D model in its rectangle (app 0.22.51, [3D views](#3d-views)). |
| `dropdown` | The current base in a box; a click drops down the list of bases (app 0.22.52). |
| `gauge` | How full something is, on a [menu page](#the-options-and-the-simulator) (app 0.22.56). |
| `pan` | App 0.22.81: a [ball that moves the map's view](#the-star-map-app-02281). |
| `facts`, `stats` | App 0.22.81: [headings with live values, and a pilot's stat bars](#trade-crew-and-fitting-screens-app-02281). |
| `stations` | App 0.22.81: [the bases and what each researches](#the-research-screen-app-02281). |

#### 3D views

A `model` widget (app 0.22.51) draws a class's own model, lit, in its rectangle:

| Key | Default | Meaning |
|---|---|---|
| `source` | *required* | `base`: the current base with its modules ([`base_types.<id>.view`](strategy.md#the-bases-3d-view)); `selected`: what the screen's list has selected (an item, a hull, a module, or a topic's [`shows`](strategy.md#research-and-research_model)); `craft`: the chosen craft. |
| `spin` | 20 | Turning speed, degrees a second; 0 is still. |
| `pitch` | 20 | The angle it is seen from, degrees above its horizon. |
| `zoom` | 1 | At 1 it always fits its rectangle as it turns; more is larger. |

Something without a class draws nothing. `overlay(defences)` points out the base's working
defences, each group in its [`defence_marks`](strategy.md#the-bases-3d-view) colour, and
`overlay(damage)` sound modules in green, wrecked ones in red and those still being built in yellow;
`overlay(normal)` shows it plain. Since app 0.22.89 each is boxed in its colour, and one behind the hub
gets a ring instead (before, the hub was darkened and a dot put on each).

An `image` widget with `source: selected` (app 0.22.52) shows the selected row's picture: a databank
entry's [`picture`](story.md#encyclopaedia), or on a research list that of the entry about the topic.

#### Order forms and icon grids

Since app 0.22.51 a list with an editable column (`#` in its `columns`) is an **order form**: the
quantity of each row is set there, and nothing happens until a button runs `order(submit)`.

| Key of the `list` | Default | Meaning |
|---|---|---|
| `steppers` | text − and + | The editable column's buttons: `[normal, pressed]` images. |
| `grid` | none | Cell centres: the rows are drawn as icons (`slot_icons`) instead. A click runs the row's first action, and the row under the cursor fills `detail`. |
| `grid_size` | `[64, 56]` | A cell's clickable size. |
| `ring` | none | Since app 0.22.67, instead of `grid`: `{centre: [x, y], radius, count, start}`, `count` cells round a circle, clockwise from `start` degrees past the top (0). |
| `pick` | `false` | Since app 0.22.67: the cells are portraits. A click only selects, a second click soon after runs the row's first action; pictures are fitted into `grid_size`; `slot_selected` is drawn over the selected cell (give it a see-through middle) and `slot_empty` in cells without a row; `detail` is always about the selected one. `{kind: image, source: selected}` shows its picture large. The lists `pilots` and `recruits` have pictures (`pilots.faces`). |
| `kinds` | all | The slot kinds the sockets and a `fit` list are about (`[beam, missile]`), so one screen can show weapons and another equipment. |

### Actions

| Action | Does |
|---|---|
| `open(<screen>)` | Shows that screen and remembers this one for Back ([History and the clock](#history-and-the-clock)). A full screen closes any dialogs over the current one first; a dialog opens over it. The screen must exist (checked at load). |
| `menu(<screen>)` | Since app 0.22.12: like `open`, but a run of menu switches remembers only the first screen left (the original's menu bar). Without a screen, `menu` returns to the main menu (below). |
| `replace(<screen>)` | Since app 0.22.12: switches without remembering this screen (radio-style switches between screens). |
| `back` | Closes the top dialog, else returns to the last remembered screen. |
| `speed(<n>)` | Sets the clock to speed `n` of the campaign's [`clock.speeds`](strategy.md#clock), 0 = the first (by default 0 paused, 1 – 4 the four speeds; `interceptor`: 0 – 5, the dial's six). A number past the last picks the last. |
| `save` | The save prompt, as the testbed layout's *Save*. |
| `game_menu` | Since app 0.22.90: opens the box with *Save game*, *Load game* and *Main menu*, as F10 does on any strategy screen. Put a button with it on your first screen, so that players find it. |
| `menu` | Saves and returns to the main menu. |
| `testbed` | Switches to the testbed layout. |
| `traffic` | Shows or hides the supply ships' routes on the map (app 0.22.76); the button is lit while they show. The *Supply traffic* key (V) does the same on every screen with a map. |
| `hide(<panel>)`, `show(<panel>)` | Since app 0.22.23: hides or shows the widgets with that `panel:` (hidden ones are neither drawn nor clicked), e.g. Bases' side panel. |
| `toggle(<panel>)` | Since app 0.22.79: hides the panel if it shows, else shows it. |
| `list(prev)`, `list(next)`, `list(act)` | Since app 0.22.22: moves the screen's list selection up or down a row, or runs the selected row's first action (the original's one-at-a-time panels: Bases' previous, next and close-panel buttons). |

| `list(page_up)`, `list(page_down)`, `list(<n>)` | Since app 0.22.51: a page up or down, or the selected row's n-th action (1 = the first). |
| `list(text_up)`, `list(text_down)` | Since app 0.22.52: scrolls the selected row's text in `detail` by a line. |
| `order(submit)`, `order(cancel)` | Since app 0.22.51: places or clears the order form. |
| `craft(best)`, `craft(clear)`, `craft(remove)` | Since app 0.22.51: fits the chosen craft with the best in store, empties all its hard points, or empties the chosen one. |
| `craft(rename)`, `craft(save)`, `craft(delete)` | Since app 0.22.61: asks for a name for the chosen craft; saves its fit under a name; forgets the saved fit selected in the `configs` list. |
| `base(rename)`, `base(dismantle)` | Since app 0.22.61: asks for a name for the current base; takes it down, after a question. |
| `base(prev)`, `base(next)`, `destination` | Since app 0.22.51: the current base; the next base that transfers go to. |
| `origin`, `swap`, `carrier` | App 0.22.160, with [`logistics.carriers`](strategy.md#supply-ships): the next place that transfers leave from; *From* and *To* change places; the next kind of ship (first to arrive, the player's own, hired). `destination` then goes through bases, capital ships and the player's facilities. |
| `overlay(normal)`, `overlay(defences)`, `overlay(damage)` | Since app 0.22.52: what the base's [3D view](#3d-views) points out. |
| `overlay(next)` | Since app 0.22.79: the next of the three. An `anim` with `source: overlay` shows the frame of the current one. |
| `view(<yaw>, <pitch>)`, `turn(left)`, `turn(right)`, `turn(up)`, `turn(down)`, `zoom(in)`, `zoom(out)` | Since app 0.22.79: point the screen's 3D view, in degrees; turn it a step (give the button a `repeat`); bring it nearer or farther. A view that was turned stops spinning. |
| `period(prev)`, `period(next)` | Since app 0.22.67: the month the status reports are about, earlier or later; after the running month comes the whole campaign to date, where they start. The value `period` names it (*TO DATE*, *MAR 2084*). The graph marks the month and scrolls to it; the rows and the activity map are about it. |
| `category(prev)`, `category(next)` | Since app 0.22.52: the databank's heading. |
| `category(<n>)`, `category(<n>, <screen>)` | Since app 0.22.118: that heading, counted from 0 over all headings the entries name, also those with nothing known under them; with a screen it is opened there. |
| `new_base` | Since app 0.22.52: opens the set's first screen to choose a site for a new base. A click on a star asks whether to build there (app 0.22.153); with several `base_types` to build, or with `box_clicks`, it opens the star's menu instead. |
| `battle(launch)`, `battle(abort)` | Since app 0.22.53: on the [briefing](#briefing-and-debriefing), flies the battle, or goes back to the prompt it was started from. |
| `mission(launch)`, `mission(cancel)` | Since app 0.22.57: in the [launch dialog](#the-launch-dialog), sends the chosen craft, or nobody. |
| `topic(prev)`, `topic(next)`, `topic(assign)` | Since app 0.22.81: the topic a [research screen](#the-research-screen-app-02281) shows, and the current base set to work on it. |
| `links(up)`, `links(down)` | Since app 0.22.81: scrolls that screen's list of downlinks. |
| `mission(lead)` | Since app 0.22.98: in the launch dialog, the player flies the next of the chosen craft. |
| `probe(retire)` | Since app 0.22.108: asks whether the selected probe shall destroy itself (`probes.retire`). |
| `mission(choose)` | Since app 0.22.79: opens the launch dialog without a target; after `mission(launch)` the target is clicked on the map. |
| `title(<item>)` | Since app 0.22.54: an item of the [main menu](#the-main-menu-as-a-screen): `continue`, `new`, `load`, `battles`, `simulator`, `options`, `intro`, `credits` or `quit`. |
| `option(<row>)`, `option_back(<row>)` | Since app 0.22.56: steps a row of the [options or of the simulator](#the-options-and-the-simulator) on, or back. |

### Briefing and debriefing

Since app 0.22.53 a campaign can put a screen on either side of its battles:

```yaml
# campaign/campaign.yaml
campaign:
  strategy_screen: bridge
  briefing_screen: briefing       # opened by every prompt that starts a battle
  debriefing_screen: debriefing   # opened when the battle is over
```

Without `briefing_screen` the battle starts at once; without `debriefing_screen` the result is a
notice. A briefing needs a button with `battle(launch)`, and one with `battle(abort)`; a debriefing
needs `back`. Two widgets are made for them:

- `{kind: map, source: battle}` shows both sides' craft with their numbers. A class with an image in
  `markers: {<class>: <asset>}` is drawn as that image, any other as its own turning 3D model
  (`spin`, `pitch`).
- `{kind: text, value: briefing}` (or `debriefing`) is the scrolled text ([Values](#values)).

What the text may name is described with the mission's [`briefing`](missions.md). To see the screen
without playing up to a battle, `openinterceptor --strategy --screen briefing` shows the campaign's
first raid.

### The launch dialog

Since app 0.22.57 `campaign.launch_screen` names a dialog that opens when the player orders an
interception or an attack, to choose the craft (since app 0.22.93 also when they fly to the
defence of a convoy, a survey ship, a colony ship or a construction site):

```yaml
# campaign/campaign.yaml
campaign: {launch_screen: launch}
# strategy/raids.yaml
launch: {max_craft: 4}      # the most one mission takes; without it there is no limit
```

Its list, `source: launch`, has the craft of the current base with the columns name, pilot and state.
A click on a row takes the craft or leaves it out; those taken have the bar. The dialog opens with as
many ready craft chosen as the mission takes. `mission(launch)` sends them, and `mission(cancel)` or
`back` closes the dialog. The player flies the first craft chosen (for a mission with `needs`, the first that carries
it): its state reads *You fly*, the value `you_fly` names it, and `mission(lead)` gives the player the next one.
Without a `launch_screen` all ready craft fly, up to the same limit.
`openinterceptor --strategy --screen launch` shows it.

A squadron already on the map has its own menu (click it twice): *Return to base*, and *Select new
target*, after which the next contact clicked is its target. This needs nothing from the pack; where
[`clock.notices`](strategy.md#clock) is `ask`, a second button also slows the clock.

### Loading screens

Since app 0.22.60 `campaign.loading` names screens shown while a battle is set up:

```yaml
campaign:
  loading: {screens: [loading_yellow, loading_green], time: 1.2s}
```

One of them is taken each time, shown for `time` (default 1 s; a key or a click ends it), and stays in
the window while the models load. It may have pictures, texts and `anim` widgets, which move until the
loading itself starts, and the value `mission`, the mission's name. Without the key nothing is shown.
Battles of the campaign, missions from the menu and simulator battles have it.

### The main menu as a screen

Since app 0.22.54 `campaign.menu.screen: <id>` draws the main menu with one of the pack's screens in
place of the built-in page. Each item is a button with `title(<item>)`; an item that does not apply
now (such as `continue` without a save) cannot be pressed. An `info` widget says where the pages of
the menu (options, load game) put their lists. The keyboard and the gamepad work as on the built-in
menu, and the mouse works on both. `openinterceptor --screen options` and `--screen load` open those
pages directly.

### The options and the simulator

Since app 0.22.56 these two pages can be screens of their own:

```yaml
# campaign/campaign.yaml
campaign:
  menu: {screen: title, options_screen: options, simulator_screen: simulator, load_screen: load}
```

Without `options_screen` the options open as a list over the menu; without `simulator_screen` the
engine's own setup page is used. The parts for them:

```yaml
# resources/default/rules/screens.yaml (part of `options`)
list: {kind: info, rect: [20, 44, 292, 272], font: body, row_height: 26, bar: [0.62, 0.20, 0.12]}
music_less: {kind: button, rect: [348, 68, 16, 16], images: {up: textures/ui_arrow_left.png}, action: option_back(music)}
music_slider: {kind: gauge, source: music, rect: [372, 64, 24, 24], image: textures/ui_slider.png, travel: [188, 0]}
```

- An `info` widget with a sheet `font` lists every row with its value, `row_height` apart, a bar of
  the colour `bar` behind the selected one. The keys work on this list, so keep it unless every row
  has a button of its own.
- `option(<row>)` steps a row on and `option_back(<row>)` back; on the simulator the right mouse
  button also steps back.
- `{kind: value, value: <row>}` shows a row's value.
- `{kind: gauge, source: <row>}` shows how far along a row is: one of its `frames`, the first when
  empty and the last when full, or its `image` moved along `travel`.

| Page | Rows | Also |
|---|---|---|
| Options | `campaign`, `difficulty`, `physics`, `music`, `effects`, `fullscreen`, `tablet`, `controls` | `tablet` switches the [tablet console](../user-guide/console.md) (app 0.22.66); `{kind: value, value: tablet_address}` shows its address and pairing code. The `info` list has both by itself. `music_on` switches the music off, and on again as loud as it was. `back` closes the page. Gauges: all but `campaign` and `controls`. |
| Simulator | `mission`, `ship`, `environment`, `asteroids`, `minefield`, `black_hole`, `ion_storm`, `force` | `battle(launch)` flies it, `back` leaves. A `text` widget with `value: briefing` shows the mission's briefing, or why it cannot be flown; `list(text_up)` and `list(text_down)` scroll it. |

A row the campaign does not offer (`physics` without Simple physics) leaves its button dark.
`openinterceptor --screen simulator` opens the simulator directly.

### The load page, the credits and the endings

Since app 0.22.75 the last three pages of the engine's own can be screens of a set too:

| Page | Named by | What it needs |
|---|---|---|
| The load page | `campaign.menu.load_screen` | An `info` widget: the save slots' rows go there, drawn as the options' rows are. A button with `action: back` closes it. |
| The save prompt (app 0.22.83) | `campaign.save_screen` | An `info` widget, as the load page: nine slots and *Cancel*. `inherit: load` with another title is enough. The strategy screens' own load list uses `load_screen`. |
| The credits roll | `campaign.credits.screen` | An `info` widget: the lines roll through its rectangle, `row_height` apart (16 when not given), fading at its edges. Any press leaves. |
| An ending | `endings.<id>.screen` | Texts and buttons, below. Several endings may share one screen. |

Without the key, or for credits without an `info` widget, the engine draws the page its own way.
With `dialog: true` a load page lies over the main menu and an ending over the campaign's screen;
`frame:` then gives it the skin's box.

An ending's screen can show these values, with `kind: value`, or `kind: text` and `value: ending`
for the wrapped and scrolled text:

| Value | What it is |
|---|---|
| `ending` | The ending's text. `{system}`, or the `%s` of an original text, is the first black hole system of the map, or "frontier". |
| `record` | Date, score and battles won, in one line. |
| `date`, `score`, `battles_won`, `bases`, `craft` | Each on its own. |

`action: title(credits)` goes to the credits, `list(text_up)` and `list(text_down)` scroll the
text, and any other button leaves for the main menu, as Esc does. The campaign is saved on the
way out.

```yaml
endings:
  engine_lit: {text: "Night falls on the inner worlds.", screen: defeat}
```

To look at them without playing: `--screen load`, `--credits`, and
`--strategy --screen ending:<id>`.

### Values

| Value | Shows |
|---|---|
| `date` | The campaign date, `YYYY-MM-DD`. |
| `date_long` | The date as `JAN 01, 2067` (app 0.17.1). |
| `weekday` | The day of the week in capitals, `SATURDAY` (app 0.17.1; the Gregorian calendar). |
| `time` | The time of day, `HH:MM:SS`. |
| `money` (or `funds`) | The funds, `$1,000,000`. |
| `score` | The campaign score. |
| `base` | The current base's name. |
| `base_hull` | The current base's hull, `HULL 5,400 / 6,000`; empty when its type has none (app 0.22.39). |
| `speed` | The clock speed in words: the speed's `clock.labels` entry (`paused`, `1 hour/s`, `5 secs/s` …). |
| `selection` | The name of what is selected on the map. |
| `outpost_place`, `outpost_platforms`, `outpost_shields`, `outpost_hull`, `outpost_staff` | App 0.22.118: lines about the outpost chosen in a `report_outpost` list, in the `words:` of the same names. |
| `hover` | App 0.22.117: the name of what is under the pointer on the map; empty when nothing is. |
| `store` | The current base's store, used and available (app 0.22.51). |
| `order_total`, `order_size` | The order form's cost and storage size (app 0.22.51). |
| `destination` | The base transfers go to; empty with one base (app 0.22.51). |
| `origin`, `distance`, `arrival`, `carrier`, `carrier_kind` | App 0.22.160, with `logistics.carriers`: the place that transfers leave from; how far the goal is by lane; how long the goods take; the ship and its cost, or why none can go; the kind of ship asked for. |
| `craft`, `craft_pilot` | The chosen craft and its pilot (app 0.22.51). |
| `craft_power` | App 0.22.168: the chosen craft's power report, a line each: a verdict ([`power.steady_fire`](reference.md#power)), what the plant makes, what each kind of gun takes, how long all guns fire from a full battery, and what the shields, switched-on systems and engines take. Use it with `kind: text`, which scrolls. |
| `category` | The databank's heading (app 0.22.52). |
| `mission`, `briefing` | The name of the battle about to be flown, and its briefing (app 0.22.53). |
| `you_fly` | In the launch dialog: the craft the player will fly (app 0.22.98). |
| `target`, `chosen` | In the launch dialog: what the mission is against, and how many craft are chosen, `2 of 5` (app 0.22.57). |
| `result`, `debriefing` | How the last battle ended, and its report (app 0.22.53). |
| `debriefing_story` | App 0.22.81: the report's story alone, without the counting (the [table](#briefing-and-debriefing-displays-app-02281) has that). |
| `module`, `module_cost`, `module_days` | App 0.22.81: the module chosen on the Bases screen, its price and the days it takes. Empty when none is chosen. |
| `item`, `item_price`, `item_size`, `item_work` | App 0.22.81: the product chosen in the screen's list. |
| `pilot`, `callsign`, `pilot_rank`, `pilot_kills`, `pilot_salary` | App 0.22.81: the chosen pilot. |
| `room`, `hangar_room`, `quarters_room` | App 0.22.81: free store space (`no limit` without one), free hangar places and free quarters at the current base. |
| `order_craft`, `order_pilots` | App 0.22.81: how many craft and pilots the order form holds. |
| `topic`, `topic_status`, `topic_size`, `topic_done`, `topic_days`, `topic_hours`, `topic_minutes`, `topic_text`, `link_1` … | App 0.22.81: the [research screen's](#the-research-screen-app-02281). |

A long value goes in a `text` widget with `value:` instead of `text:` (app 0.22.53): it wraps to the
rectangle, and the wheel, `list(text_up)` and `list(text_down)` scroll it.

A name the engine does not know shows as `?<name>`.

### Text in sheet fonts (app 0.22.5)

A `value` or `text` widget with `font: <name>` is drawn in that [sheet font](skins.md#sheet-fonts-app-0225)
of the skin and placed by the two routines the original game uses for all its screen text
(Interceptor.exe, **verified**):

- **An anchor point** (`at: [x, y]`, the original's `DrawText`): the line starts at x (`align:
  left`), is centred on x (`centre`) or ends at x (`right`). **y is not the top of the text**: the
  glyph tops sit at y − the font's `top`. With the original's 14-pixel fonts and their `top` of 7,
  y is the middle of the line.
- **A rectangle** (no `at`, the original's `DrawTextRect`): a line that fits the width and has no
  `~` is drawn at the rectangle's left (or centre) and at y = its top + height / 2 — **centred
  vertically**. Longer text wraps at spaces, a `~` forces a new line, and lines step by the line
  height + a third. Centred text is centred as a block; left text starts at top + line height / 2
  + line height (+ the font's `wrap_offset`). Wrapped text is not clipped. `align: right` in a
  rectangle (one line, ending at its right edge) is an engine extension
  ([DEV-081](../implementation/deviations/index.md)).

All of it is whole pixels in the design space, so on a 640 × 480 screen the text lands on the
same pixels as in the original, then the whole screen is scaled. Without `font` (or with a name
the skin lacks) the widget keeps the TrueType path: `size`, `colour`, `align` in its rectangle.

```yaml
# packs/interceptor/rules/screens.yaml: the CSD's readouts and status bar
time:   {kind: value, value: time, rect: [495, 365, 133, 15], font: readout, at: [561, 370], align: centre, monospace: true}
funds:  {kind: value, value: money, rect: [495, 426, 133, 15], font: readout, at: [561, 430], align: centre}
status: {kind: value, value: selection, rect: [344, 457, 276, 15], font: readout, align: centre}
```

### Lists in sheet fonts (app 0.22.7)

A `list` with `font: <name>` is laid out from rectangles of its own instead of the testbed panel's
fixed layout. The fixed layout had put the title, the selected row's text and the buttons over
the art (audit D-32 – D-38). Each part goes where the art has room for it:

| Part | Placed |
|---|---|
| Title | In a strip `header` pixels tall at the top of `rect`, left, in `title_font` (no strip, no title). |
| Rows | Below the strip, one every `row_height` (default: the font's line height + 2, the original's list box), each `row_size` tall, text centred in it and cut with "..." to fit. The selected row has the skin's `highlight` behind it. Rows with no action are dimmed. A thin scroll bar shows when there are more rows than fit; the wheel scrolls by one. |
| Selected row in full | Wrapped from the top of `detail`, in `detail_font`; lines that would end below it are left out. |
| Its actions | Text buttons ([skin `text_button`](skins.md#text-buttons-and-dialogs-app-0227)) in `buttons`: a row of equal buttons when each is at least 60 px wide (at most 150), else a column of 20 px buttons. |

#### Figures before the text

App 0.22.168: a `list` with `statistics: yes` begins the selected row's `detail` with the figures of what the row is about:
a gun's damage, range and energy, a missile's reach, what a shield holds and costs to fill, a motor's speed and endurance,
a craft's hull, speed, arms and sockets. They are worked out from the rules, so they follow every change to them. It
works for the `databank` list (the entry's [`about`](story.md#encyclopaedia)) and the hangar's `fit` list. The default is `no`.

A double click on a row still does its first action. The compact list style of the original
(columns, the pulsing bar, scroll arrows) is plan M2 #124.

```yaml
# packs/interceptor/rules/screens.yaml: Research's topics on the art's eight slots
topics: {kind: list, source: research, rect: [330, 49, 250, 264], font: body, row_height: 34, row_size: 25,
         detail: [26, 374, 412, 64], buttons: [26, 442, 412, 20]}
```

#### Compact list boxes

`style: compact` (app 0.22.9, plan M2 #124, RQ-UI-13) draws a list in a sheet font as the
original's list box (ListBox.cpp, **verified** unless marked):

| Rule | |
|---|---|
| Rows | One row-font line + 2 px apart (the body font 23011: 16 px). A box `h` tall below its header strip shows `round((h − 7) / (line height + 2))` rows; the first sits 3 px below the strip (**derived**). |
| Columns | `columns: <template>` — text or a `@key`, such as `@orig.S_S6B_PURCHASE_HDR`. It splits at `~` and each column starts where the previous header text ends, trailing spaces included, measured in the `title_font`. So the template's padding sets the layout. A `#` before a header marks the editable column and is not shown. The headers are drawn in the `header` strip. A cell wider than its column is cut with "...". |
| Selection bar | The full row in `bar` (default green) at a pulsing level: 150 · (1 − n/74) falling to 75, then back up to 150, as `n` counts 0 – 74 every 2 ticks (2.5 s). A pressed row flashes amber, RGB(200, 150, 0), on alternate frames. |
| Scroll arrows | `up` and `down`: `[x, y, w, h]` or `{rect, images: [normal, pressed, disabled]}`. An arrow moves the list one row when pressed, then again after 20 ticks and every 5 ticks while held. At the ends it is disabled and shows its third image. Images are drawn with their corner colour transparent, the original sprites' key (since app 0.22.10; before, pure cyan only). Without images an arrow is a hot spot over the art. The mouse wheel also scrolls one row. |

Without `columns`, or for a row the engine gives no cells, the row's text spans the row. The
lists that fill columns, in this order:

| `source` | Cells |
|---|---|
| `market` | name, size, cost, stores (craft: name, —, cost) |
| `factory` | name, cost to make (labour, and whether parts are used), time at this base's workshops, stores; with [`manufacture.exclusive`](strategy.md#manufacture) name, size, price, stores (app 0.22.100) |
| `hangar` | craft, pilot, base and state (pilots and recruits span the row) |
| `fit` | equipment that goes on the chosen craft, how many in store |
| `configs` | *Best in store*, *Empty*, then the fits the player saved for the chosen craft's class, and what is in each (app 0.22.61); a double click fits one, as far as the store has the items |
| `launch` | in the [launch dialog](#the-launch-dialog): the base's craft, their pilots and state (app 0.22.57) |
| `pilots` | rank and name, state |
| `recruits` | name, fee |
| `sell`, `transfer` | name, in store, quantity, price (or size) |
| `shipments` | App 0.22.160, with `logistics.carriers`: the switch for hiring ships, buying a supply ship for the place chosen as `origin`, the ships and what they do, what is on its way and when it arrives, and the orders that no ship has loaded yet, each with *Cancel* |
| `modules` | the current base's modules, state |
| `construct` | what can be built: name, cost, days |
| `base_info`, `base_costs` | what, how much |
| `base_ships` | the craft that live at the current base: name, pilot, state; class and fit in the detail (app 0.22.83) |
| `base_stock` | the current base's store: item, count, space; the last row has the space used (app 0.22.83) |

`ships` (the craft), `production` (jobs under way) and `topics` (research, one row a topic) have a
line of text each. A `source` the engine does not know is a load error since app 0.22.52.

```yaml
# packs/interceptor/rules/screens.yaml: Equipment & Personnel's list box
items: {kind: list, source: market, rect: [18, 272, 538, 188], font: body, style: compact, header: 18, title_font: readout,
        columns: "@orig.S_S6B_PURCHASE_HDR", detail: [305, 46, 132, 115], buttons: [139, 46, 132, 115],
        up: {rect: [562, 290, 24, 24], images: ["original:WrappersDLL.dll#6911", "original:WrappersDLL.dll#6912", "original:WrappersDLL.dll#6913"]},
        down: {rect: [562, 314, 24, 24], images: ["original:WrappersDLL.dll#6914", "original:WrappersDLL.dll#6915", "original:WrappersDLL.dll#6913"]}}
```

`interceptor` (app 0.22.9):

- Purchase, Manufacture and Equip Ships use compact boxes with columns and their arrows. The
  arrows' positions and images are **verified**; Equip Ships' columns borrow the CSD's ship-list
  template (**derived**).
- Bases, Base Stats, UFOpedia and Reports use compact boxes without columns. Since app 0.22.21
  their arrows are placed where the exe puts them (`unknowns-2026-11.md` §13.3, **verified**):
  Base Stats' arrows at (list right + 8, list top + 65) and
  (list right + 8, list bottom − 20) (24 × 24 hot spots, **derived**); the UFOpedia topic list's
  scroll anchor (616, 222), its upper and lower halves (**derived**). The article text's anchor
  (616, 386) is not built.
- Bases has no scroll arrows (since app 0.22.22; 0.22.21 placed its panel buttons as arrows): its
  module panel shows one module at a time and steps with three 42 × 32 buttons (§14.2,
  **verified**): previous 402 at (387, 247) (rows 1377 / 1378), close panel 400 at (484, 247)
  (1381 / 1382) and next 401 at (580, 247) (1379 / 1380). Close panel closes the side panel in
  every mode: its buttons hidden, the slide sound, placement mode cleared. Since app 0.22.23
  `interceptor` puts the list and the three buttons in a `panel: side` that close panel hides
  (`hide(side)`, with `sndSlideSide`) and the add-module button 202 at (504, 324) shows again
  (`show(side)`; its rows 1343 / 1344 **derived** from the side buttons' numbering); previous
  and next step the list's selection and a double click builds (**derived**). The panel starts
  open (**derived**).
- Equip Ships' nine ring sockets (centres **verified**) show the selected ship's hard points as
  icons only, since app 0.22.21 (§13.2, **verified**): since app 0.22.22 the fitted item's icon
  (§14.3, a launcher and its missile sharing one), row 1237 where the hull has no hard point, the
  selection overlay 1235 at (+1, +1). Names and stats stay in the right-hand panel in the body
  font (23011). Probes by INI section (since app 0.22.23): HunterProbe 1429, SensorProbe 1438
  (CommunicationsProbe 1418 and CommunicationsJammerProbe 1417 are not in `interceptor`'s items);
  the ECM, Intel and IntelJammer probes have none.
- Research keeps its rows on the art's slots.
- Since app 0.22.52 the UFOpedia has the original's nine categories: `strategy/databank.yaml`, written by
  `tools/interceptor_databank.py` from the player's own `Interceptor.exe` (**verified**: the tables at
  0x52eb7b), holds text keys, picture numbers and topic ids only. 24 entries are left out: the exe opens
  them by a number that is not a research topic, and what sets it is **unknown**.

A `button` with a `label` and no images is drawn as a **text button** when the skin has
`text_button`: its caption is centred on its own rectangle in the caption font.

### Map labels

`labels:` on a `map` (app 0.22.17, plan M2 #128, D-39) labels it as the original's CSD does
(`notes/re/unknowns-2026-11.md` §1.3, **verified**): only the stars and bases inside a `box` × `box`
square around the cursor — and, on a round map, only while the cursor is inside the circle — are
labelled. The name is upper-cased, in `font` (a sheet font of the skin), centred on the object's x
and `rise` px above a star (`base_rise` above a base, with " BUILDING" while it is built). On a
round map the label is pushed sideways to stay `margin` px inside the circle at its row. When
several objects are in the box their labels take turns, one at a time, each for `cycle` ticks.

| Key | Default | The original's |
|---|---|---|
| `font` | none (required: without the font, every name is drawn) | the 6 px font |
| `colour`, `base_colour` | `[0.63, 0.63, 0]`, `[0.47, 0.47, 0]` | RGB(160, 160, 0), RGB(120, 120, 0) |
| `rise`, `base_rise` | 20, 8 | 20, 8 |
| `box` | 30 | 30 |
| `cycle` | 60 | 15 map-counter steps of 4 ticks |
| `margin` | 3 | 3 |
| `size` | 1 | – (app 0.22.110) How large the text over the map is: 1 is the font's own size, 0.5 half of it. It covers the hover labels, the supply lines' text and, zoomed in, all the text of a [star system](#one-star-system-system). The default campaign: 0.5. |

```yaml
# packs/interceptor/rules/screens.yaml: the CSD's star map
map: {kind: map, shape: round, rect: [66, 61, 333, 333], labels: {font: caption}}
# resources/default/rules/screens.yaml: the default starmap, its 5x9 body font
starmap:
  widgets:
    map: {kind: map, rect: [8, 52, 790, 660], labels: {font: body, rise: 16, base_rise: 12, box: 40}}
```

On a map that sets things apart (`objects`, app 0.22.114), the one thing under the pointer is named, over or under itself:
facilities, convoys and survey ships too. There is no other tooltip on a map with `labels`.

Since app 0.22.39 the hover labels also name the rival's known bases and outposts ("ALIEN BASE",
"ALIEN OUTPOST") and contacts (the raid's name) in RGB(200, 100, 50), freighters ("FREIGHTER")
in RGB(0, 120, 0) and battles under way ("ATTACK IN PROGRESS") in RGB(200, 200, 200), the
original's colours (**verified**; the texts *derived*); with labels, contacts' names show on hover
only.

A second click on the selected contact acts on it: **Intercept**, or **Join the battle** when it
is being fought off-screen (RQ-C-21) — for screens without an info panel, such as the CSD.
Since app 0.22.46 the rival's known bases and outposts can be selected too (they win over their
star); their info offers **Attack**, which sends the current base's ready craft as an
interception would (`Campaign::assault`, #142), and a second click on the selected place runs
it. A campaign without `alien_bases` has no such places, so nothing changes there.

The testbed layout (`starmap`) takes a full `map` definition too, for its `labels`; its
other keys are unused there. `--hover X,Y` puts the labels' cursor at a design-space point (for
screenshots).

### Report graphs

A `graph` widget (app 0.22.21, D-27) charts a month-by-month figure in its rect (the report's
panel) as the original's status reports do (StatusReports.cpp; since app 0.22.22 the axes of the
income report read in full, `unknowns-2026-11.md` §13.1, §14.8, **verified**):

- 1 px lines. The plot runs from the panel's left + 60 to right − 15 and top + 30 to bottom − 40.
- The y axis: `y_range` in `y_steps` steps of round(plot height / steps) px, the top moved to
  fit them (the income report: 0 – 18,000 in 18). A grid line in RGB(0, 50, 0) and a tick in
  RGB(0, 100, 0) per step; the values right-aligned in `font` in RGB(0, 200, 0).
- The x axis: 22 months in columns round(plot width / 22) px wide, ending at the month running
  now, a vertical grid line per column; each month's name (`months`) upper-cased, centred under
  its column at bottom + 10; each year at bottom + 25 between bracket lines at bottom + 20.
- "NO DATA" before there is a month.

| `source` | Series |
|---|---|
| `income` | Money received each month, in $1000s. |
| `finance` | The series the screen's list picks: its rows are income, expenditure, maintenance, balance and score. Also draws the low and high lines of the months shown, labelled by `legend`. |
| `alien`, `xcom` | Alien and X-COM incursions each month (below). |

Since app 0.22.23 the activity is the original's (§14.7, **verified**): an alien incursion is each
alien fleet sighting the player is alerted to, counted at the fleet's position; an X-COM
incursion is each mission launched, counted at its launch point. Each is binned into a 16 × 16
grid over the galaxy (3,750 units a cell on the 60,000-unit map; the map's size / 16) with a
count per cell per month. The graphs chart the months' totals.

A `map` with `source: activity_alien` or `activity_xcom` tints each grid cell by its average
incursions a month — none, 1 – 5, 6 – 15, 16 and more — and draws the systems in their cell's
colour, with the four `legend` texts under it, cut with "..." where one would pass the widget's
right edge. The months and the grid come from the campaign's history, which saves keep.

**Derived:** the panels, the other graphs' fitted ranges, the series line's colour (`colour`,
default green), and the activity colours and tint.

### The relations report (app 0.22.152)

Reputation with each faction and corporation over time: a `graph` with a line each, and a `list`
saying who stands where. Reputation is the standing shown as a percentage, (standing + 100) / 2:
50 % is neutral. Only a campaign with [dynamic relations](story.md#relations) has anything to show.

| Graph `source` | List `source` | Who is shown |
|---|---|---|
| `relations` | `report_relations` | Factions, then corporations. |
| `relations_factions` | `report_relations_factions` | The factions of `relations.start` (and any met since). |
| `relations_companies` | `report_relations_companies` | The `corporations:`. |

- The graph runs from 0 to 100 %, a column a month, up to `span` months ending now, at least
  three wide. `marks`, `palette`, `chart` (`grid`, `axis`, `text`; `mark` for the marked levels),
  `font` and `months` apply.
- The list's columns are, in order: a colour mark, the name, the reputation, the stance
  (`relations.stances`, or *with the enemy*) and the change since a month before. Give the
  first column of `columns` a title of spaces only, as the colour mark stands in it.
- The line of the list's selected row is drawn thicker, brighter and on top.
- `period(prev)` and `period(next)` end the graph at an earlier month; the list then gives that
  month's last figures and the change during it.
- A faction that is still `veiled:` is not shown.
- Names are the factions' and corporations' `name`, never their ids.

```yaml
# resources/default/rules/screens.yaml (shortened)
report_relations:
  inherit: reports
  widgets:
    graph: {source: relations_factions, rect: [18, 52, 604, 176], span: 12, marks: [10, 80]}
    companies: {kind: button, rect: [22, 268, 74, 18], label: COMPANIES, action: replace(report_companies)}
    report: {kind: list, source: report_relations_factions, rect: [106, 232, 514, 88], header: 14,
             style: compact, columns: "  ~NAME                  ~REPUTATION  ~STANCE      ~CHANGE"}
report_companies:
  inherit: report_relations
  widgets:
    graph: {source: relations_companies}
    report: {source: report_relations_companies}
```

`marks` only draws lines: they do not change any rule.

### Zoom levels

`zoom_levels: [45, 30]` on a `map` (app 0.22.21) replaces free zoom by the original CSD's levels
(`unknowns-2026-11.md` §1.1, §13.4, §14.4, **verified**): level 0 shows 45 map units a pixel,
level 1 30, centred on the first base's system. Level 2 is the opened system's picture: its
star class's `portrait`, or (app 0.22.22) `base_portraits` where the player has a base; a black hole
cannot be opened (a click only centres it). Clicking a system opens it; the wheel also steps the
levels (an engine extra). The picture's place (centred in the map) is **derived**. A minimap
ignores the levels.

A `knob` widget (app 0.22.22) picks the level as the CSD's view knob does (control 101, §14.5,
**verified**):

```yaml
# packs/interceptor/rules/screens.yaml: the CSD's view knob
view_knob: {kind: knob, pos: [13, 25], sound: ui_dial,
            knob: {frames: "original:sprite#978", count: 13, stops: [[9, 99], [29, 45], [90, 22]], reach: 14,
                   lamps_off: ["original:sprite#992", "original:sprite#994", "original:sprite#996"],
                   lamps_on: ["original:sprite#993", "original:sprite#995", "original:sprite#997"],
                   unavailable: "original:sprite#991"}}
```

A click within `reach` of stop k picks level k (the last stop: the system picture, only while a
system that can be opened is selected) and plays the widget's `sound`; the knob turns through
its frames to that stop (stop k at frame k × (count − 1) / (stops − 1)). A lamp per stop: on for
the level shown, off for the others, `unavailable` on a stop that cannot be chosen; each lamp
is centred on its stop and the knob frame is drawn over them (`0x4cda2d`, **verified** since app
NEXT). How fast the knob turns is **derived**.

### Sprite buttons, toggles and radio groups

Since app 0.22.10 (plan M2 #125, RQ-UI-01/02/07/08) a screen set's buttons behave as the original's
(Interceptor.exe button base 0x65f420, **verified**):

- **States are consecutive sprites.** `images: {sprite: "original:sprite#1345", states: 2}` uses
  row 1345 of the original's sprite table when up and row 1346 when pressed. With `states: 1`
  nothing is drawn when up — the background art already shows the button — and the one sprite is
  its pressed image (the CSD's screen buttons). There is no hover image unless a pack gives
  `images.hover` (plain image buttons only). A button with only `images: {up, down, disabled}`
  works as before.
- **Placement.** `centre: [x, y]` centres the image on the point; `pos: [x, y]` puts its top-left
  there. The clickable rect is the image plus 1 px all round. State images are drawn at their own
  size, centred. Without `centre`/`pos` the image is stretched over `rect` as before.
- **Buttons fire on release.** A press inside arms the button and shows its pressed image while
  the cursor stays inside; the release — anywhere — runs its `action`. `fire_on_press: true` runs
  it on the press instead; `repeat: [20, 5]` runs it again while held (the scroll arrows' timing).
  This applies to every screen-set button, labelled text buttons included.
- **Radio groups.** Buttons with the same `group` latch: the chosen one shows its pressed image
  until another member is chosen; `selected: true` marks the one latched at the start (else the
  first). The choice is kept per screen while the game runs.
- **Check rows** (`kind: check`) toggle a lamp — the original's TextButton2, lamps 431/432 — with
  the label 20 px to the right.

`original:sprite#N` is an asset reference to **row N of the original's sprite table**: the
engine reads the table from the player's `Interceptor.exe` (found by its content, any build) and
loads the row's image from whichever resource DLL holds it. `#N+k` is row N + k. A sprite is
drawn with its corner colour transparent (the original's sprites carry their key colour, red,
magenta or cyan, in their corners; **derived**) and without smoothing. `--check` loads each
sprite widget's first and last state.

```yaml
# packs/interceptor/rules/screens.yaml: the CSD's Bases button and E&P's category radios
bases: {kind: button, centre: [516, 194], images: {sprite: "original:sprite#372", states: 1}, action: open(bases)}
cat_purchase: {kind: button, pos: [81, 226], images: {sprite: "original:sprite#1053", states: 2}, group: category, selected: true, action: open(purchase)}
```

`interceptor` since app 0.22.10:

- The CSD's six screen buttons are sprite buttons on their **verified** centres (rows 372–382).
- Bases' three side buttons are sprite buttons (rows 1345/1347/1349).
- Purchase and Manufacture have the category radios purchase/manufacture (rows 1053/1059, the
  screen's own one latched) and the production button (row 1061).
- Equip Ships has its three tabs as a radio group (rows 1153/1155/1157). Their pages are not built,
  so the tabs only latch.

A pack's own PNG buttons use `images: {up, down, disabled}`; the `default` campaign has no screen
set yet.

### History and the clock

Since app 0.22.12 (plan M2 #127, RQ-UI-15/16) a screen set navigates as the original does
(Interceptor.exe 0x4b5bfe – 0x4b5e5b, **verified**):

- **The first screen is home.** Opening it — from anywhere — clears the history.
- **`open(x)` remembers** the screen it leaves, unless that screen is already remembered or the
  history is full (`history`, the original's 29). `menu(x)` remembers only the first of a run
  of menu switches; `replace(x)` never remembers. `back` closes the top dialog, else returns to the
  last remembered screen.
- **Dialogs** (`dialog: true`) stack over the current screen and close when the screen changes;
  they are not remembered.
- **The clock** runs only while the top screen has `clock: run` (the default). The original runs
  it on the CSD only: every other screen of `interceptor` has `clock: pause`, so leaving the
  CSD stops time and returning starts it again at the same speed. Prompts (an interception, a
  report …) always stop it while they are up. The testbed layout ignores `clock`.

`interceptor` since app 0.22.12: every screen with the art's red close button in its top-left
corner has `back` there, a 22 px hot spot centred on (16, 16), **derived** from the art. The old
`[596, 440]` hot spot was wrong. The UFOpedia's exit is control 106 (**verified**): a 23 × 23
sprite button (rows 4 / 5) centred at (619, 466), bottom right, which goes back. Purchase and Manufacture switch between each other with
`replace`, as the original's category radios do.

### Sounds, hover help and animations

Since app 0.22.15 (plan M2 #126, RQ-UI-09 – 12):

- **Sounds.** A widget's `sound` (or its skin's default for its kind) plays when it is pressed;
  prompts play the skin's `box_open` when they appear and its `capsule` (or `text_button`)
  sound when one of their buttons is clicked ([Skins](skins.md#interface-sounds-and-hover-help)).
- **Hover help.** A widget with `tip` opens a floating box once the cursor has stopped over it
  (the same position two frames running) and no mouse button is down; moving off closes it.
  The box (Floaters.cpp, **verified**) holds the text in the skin's `tooltip.font`, lines split
  at `~`, 16 px apart, the widest line + 20 wide. It sits with its last line 19 px above the
  widget at the cursor's x — under the widget when that would go above y = 4 — and is pushed
  left to end by `tooltip.right`. One line is centred in it; several start 10 px in.
- **Animations and lamps** (`kind: anim`): `frames` shown in turn, one every `interval` ticks,
  looping. With `with_clock` the animation moves only while the campaign clock runs.
- **Speed buttons light up.** A button whose action is `speed(n)` shows its pressed (lit) state
  while the clock runs at speed `n` — the time dial's hole lamps.

`interceptor` (app 0.22.15):

- The CSD's screen buttons, minimap and dial holes carry the original's help keys
  (`S_CSD_BASES` … `S_TIME_5SECS` … `S_TIME_24HOUR`, **verified**).
- Every control has the original's sound.
- The time dial's six holes are 20 px hot spots on their **verified** centres. Each hole's lamp
  pair (sprite rows 966 + 2k and 967 + 2k) lights for the current speed; the pairing is
  **derived** from the art.
- The globe in the dial (rows 918 – 965, 48 frames: one full turn) turns while the clock runs,
  one frame every 4 ticks (3.2 s a turn), centred in the dial's opening at (562, 289); its rate
  and place are **derived** from the art. (Until app 0.22.47 only the first 12 frames, a quarter
  turn, were listed, 15 px too low.)
- At the picture level (the last `zoom_levels` stop) the map's black background is drawn
  behind the picture as at the other levels, so the scope's art is only a frame.
- The four map-corner lamps (SpritesDLL 1900 – 1909) step every 4 ticks, looping over 10
  frames (`notes/re/unknowns-2026-11.md` §1.4, **verified**; their top-left placement is
  **derived**).
- The status lamp at (618, 453) cycles WrappersDLL 5060 – 5064 every 6 ticks.
- Keys 1 – 6 pick the six speeds (`clock.first_key: 0`).

### The testbed layout and `--screen`

**Ctrl+T** switches between the screen set and the testbed layout at any time; a `testbed`
button does the same one way. A campaign without `strategy_screen` uses the testbed layout only.
To try one screen of a set, start with it open:
`openinterceptor --strategy --screen lab` (the first screen is under it, so `back` works).

### The `interceptor` set (app 0.17.1)

The `interceptor` campaign's `rules/screens.yaml` lays out the original's strategy screens over the
original art **by reference** into the player's own `WrappersDLL.dll` (for example
`background: original:WrappersDLL.dll#<id>`) — nothing is copied. Its design space is the original's
640 × 480. The first screen is `csd` (the Command and Strategic Display): the round star map, the
minimap, the time, weekday, date and funds readouts, the six screen buttons, the time dial's six
holes and the help line. The others are `bases`, `equip_ships`, `purchase`, `manufacture`,
`research`, `base_stats`, `ufopedia` and the six status reports (`reports` is income, then
`report_finance`, `report_alien`, `report_xcom`, `report_outpost`, `report_player`, linked by the
art's next and previous buttons, app 0.22.17), each its background, its list where the original has
one, its links and a back button.

- **Verified**: the positions read from `Interceptor.exe`'s screen setup code (each screen's
  widgets, the button and dial centres).
- **Derived**: the readouts' rectangles and the buttons' sizes (measured from the art), the
  readouts' order (from the original running) and the back buttons' positions. Since app 0.21.0
  the dial's six holes select the original's six speeds (`speed(0)` – `speed(5)`, verified from the
  program's clock table; see [`clock`](strategy.md#clock)).
- **Since app 0.22.5** the readouts, the status bar, the base names and the Equipment & Personnel
  funds use the original's sheet fonts and anchors: the four readouts in 23010 centred on x 561 at
  y 370, 390, 410 and 430 (the time monospaced), the status bar centred in its bar, and the funds
  centred in the readout slot [299, 229, 145, 22] (was drawn 20 px above it, audit D-34).
- **Since app 0.22.7** every list is in the body font (23011) on the art's own panels (D-32 – D-38).
  Research's topics sit on its eight slots, 25-px rows every 34 px (**verified**). The selected
  row's text and actions go in a nearby black box (**derived**): E&P's info boxes 2 and 3, the
  Equip Ships stat panel, the Research description pane, the UFOpedia article box. The base names
  are centred on the drop-down strip (D-40). Prompts are message boxes in 23010 and 23011 with text
  buttons. Since app 0.22.17 the map labels are the original's hover labels in the 6 px font, the stars are drawn with the class icons and named from `starcorp1.txt`, and the UFOpedia lists the `databank`.
- **Unknown**: the buttons' own state images, which live in the original's sprite table
  (`SpritesDLL`), not yet read; until then the buttons are hot spots over the art.

The file's comments name the original's own screen numbers. Since app 0.22.54 the set includes the
title screen, since app 0.22.53 the briefing and the debriefing, and since app 0.22.56 the options
(screen 3) and the simulator (screen 4) on the original's art. The original's controls there do
things this engine has not, so some have another use ([DEV-107](../implementation/deviations/index.md)).

### The `default` set (app 0.22.55)

The default campaign's set, `resources/default/rules/screens.yaml`, is the worked example for a pack
with no original data. It is a rocketship from a 1930s film serial: navy hull plates, a sunburst,
brass frames, red enamel. The design space is 640 × 360 and the art is painted at 1280 × 720.

| Screen | Tabs (screens of their own) | Shows |
|---|---|---|
| `bridge` | | The first screen: the star map in a porthole, contacts, signals, the clock. |
| `bases` | `modules`, `base_facts`, `base_bills` | The base in 3D with its three views; building, modules, status, costs. |
| `hangar` | `armour`, `crew` | The craft in 3D with its sockets; weapons, armour and shields, pilots. |
| `market` | `sell`, `send`, `recruits`, `roster` | Order forms and hiring. |
| `works` | `jobs` | The manufacturing order form and the work under way. |
| `laboratory` | | Research topics, with a 3D view of what is studied. |
| `supply` | `contacts`, `signals` | Convoys, contacts and messages. |
| `archive` | | The encyclopaedia by heading, in 3D. |
| `reports` | `report_finance`, `report_alien`, `report_xcom`, `report_player` | The graphs and reports. |
| `briefing`, `debriefing`, `title` | | Either side of a battle, and the main menu. |
| `options`, `simulator` | | The menu's other pages (app 0.22.56). |
| `launch` | | The dialog that chooses the craft of a mission (app 0.22.57). |
| `loading_yellow`, `loading_green` (`default`: `loading`) | | Shown while a battle is set up (app 0.22.60). |

Two habits in it are worth copying:

- **A chassis.** `chassis` is never opened. The others `inherit:` its title strip and navigation
  buttons and write only what differs; a tab inherits its parent, moves `selected: true` to its own
  button, and removes a widget by naming it with nothing after the colon.
- **Art from a script.** `tools/default_assets/screens.py` paints every background, button and socket
  (`textures/ui_*.png`). The rectangles of the dark glasses are at its top; move one there and its
  widgets here. `make_all.py` runs it with the other generators.

### Change the art in a drawing program

Every `ui_*.png` that `screens.py` paints has a vector twin of the same name in
`resources/default/art/ui/` (app 0.22.98): `ui_bridge.svg` for `ui_bridge.png`. The game reads only the
PNG; the SVG is the source to edit. These steps are for Affinity; Inkscape and Illustrator open the files too.

1. **Open** the SVG. The document is exactly as large in pixels as the PNG. Parts are named groups
   (`fascia`, `glass`, `corner-panel`, `rocket`…), colours are plain fills and gradients, and nothing is a bitmap.
2. **Change** it. Keep the document's size. The text, lists and lamps on a screen are not in the picture: the
   game draws them at the rectangles in `rules/screens.yaml`. One unit there is two pixels of a full screen's PNG,
   so if you move a glass, move its widgets too.
3. **Save the SVG** over the old one (export as SVG), so that the next change starts from it.
4. **Export a PNG** at 100 % size over `resources/default/textures/<same name>.png`, 8 bits a channel, with transparency.
   The arrows, the ball, the pointer and the other pictures that are not rectangles need the transparency.
5. Look at it with `openinterceptor --campaign default --strategy --screen bridge`.

**Your version is safe from the generator.** A generated SVG starts with a checksum. Once a drawing program has
saved the file, it no longer matches, and `make_all.py` leaves that SVG and its PNG alone and lists them as
*left as edited by hand*. Delete the SVG to get the generated picture back. If you change only the PNG,
`make_all.py` writes over it.

In a mod of your own, put the PNG at the same path in your pack, or name your own file in `screens.yaml`; the
SVG need not ship with it.

Not everything has a twin: planets, stars, rocks, the ships' paint and the fonts are computed pixel by pixel. X-COM's
screens come from the player's own data as bitmaps, so there is no vector source for them.

### The order of the focus

With the keyboard or a gamepad the player moves a frame, the *focus*, from control to control. It
goes to the nearest one in the direction pressed, which suits most layouts. Where it does not, give
the screen its own order (app 0.22.76):

```yaml
screens:
  order_desk:
    focus: [list, amount_less, amount_more, submit, cancel]
```

Down, Right and Tab then go on along the list; Up, Left and Shift+Tab go back. Inside a list or a
map the arrows still move between its rows or stars. At either end, and on a widget the list
leaves out, the nearest control is taken again, so nothing becomes unreachable. The frame's look is
the skin's [`focus`](reference.md#skins).

### How the set differs from the format design

The screen sets were [specified](../specification/design/format-interface.md#screen-sets-screens-and-widgets)
before they were built, and the first build differs: widgets have `kind`, not `type`; values are
named with `value`, not `bind`; the minimap is a `map` with `source: minimap`; a button's caption
is `label`; the first screen is `campaign.strategy_screen`, not the `campaign.interface` keys;
and there are no toggles, labels, frames, lamps, clocks or model views yet
([DEV-062](../implementation/deviations/index.md)).


## The star map (app 0.22.81)

A `map` widget can have a picture behind it, lines about the chosen object, and a closest level
that shows one star system. A separate widget moves the view. All four are in the default set's
`rules/screens.yaml`.

```yaml
# resources/default/rules/screens.yaml (shortened)
map: {kind: map, shape: round, rect: [59, 85, 230, 230],
      backdrop: {image: textures/ui_starfield.png, travel: [200], scale: 2},
      details: {font: body, lines: ["{object}", "{class}", "{owner}"], places: [[15, 51, 138], [15, 69, 128], [15, 87, 86]],
                names: {own: The Guard, rival: The Dominion}}}
minimap: {kind: map, source: minimap, shape: round, rect: [259, 39, 70, 70], colour: [0.87, 0.71, 0.35]}
pan_ball: {kind: pan, centre: [36, 302], rect: [0, 0, 44, 44],
           pan: {frames: textures/ui_ball_0.png, count: 17, speed: 200, reach: 20}, tip: Steer the map}
```

With `finder: yes` in its `pan:` (app 0.22.118) the right mouse button on the ball opens the **quick finder**: a list
of the bases and of the squadrons under way. Choosing one brings the map to it. The headings are
`words.finder_bases` and `words.finder_flights`.

**`backdrop`** is a picture behind the stars. It slides less than they do, so the stars seem to float
in front of it (parallax).

| Key | Default | Meaning |
|---|---|---|
| `image` | *required* | The picture. |
| `travel` | none (0) | How far it slides, in picture pixels, while the view crosses the galaxy: one number for each zoom level; the last serves the rest. |
| `scale` | 1 | Picture pixels for one pixel of the design space. |

**`details`** writes three lines about the chosen object over the map, on the side away from it.
One bright letter runs along each line.

| Key | Default | Meaning |
|---|---|---|
| `font` | none | A sheet font of the skin. |
| `colour`, `bright` | `[0, 0.78, 0]`, `[0, 1, 0]` | The text, and the running letter. |
| `lines` | `Object: {object}`, `Class: {class}`, `Owner: {owner}` | Text or `@key`, with `{object}`, `{class}`, `{owner}`. |
| `names` | plain English | The words for kinds of object and owners: `star`, `installation`, `base`, `own`, `rival_installation`, `rival_base`, `rival_outpost`, `rival`, `squadron`, `rival_squadron`, `freighter`, `survey`, `probe`, `ship`, `colony`, `settlers`, `nobody`, `visitor` and `unknown` (app 0.22.109: a visitor's craft and its owner); how a facility stands (app 0.22.103): `building`, `attacked`, `disabled`, `repairing`, `depleted`, `working`. |
| `places` | none | `[left, foot, width]` of each line in design pixels (app 0.22.98): the lines then stand on a plate beside the map, cut with "..." at their width, and only the names of what the player points at are among the stars. The headings on the default campaign's plate are `text` widgets. |
| `size`, `gap`, `line_height` | `[180, 44]`, 30, 13 | The box, its distance from the map's middle, and the line pitch. |

**`objects`** (app 0.22.103) sets how the map shows its stars and what stands at them. Without it, everything at a star
shares one point and nothing is dimmed, as in the original.

```yaml
objects: {star: 1.7, apart: 11, mark: 1.75, zoom: 2.2, unseen: [0, 0.01, 0.04, 0.4], unreached: [0, 0.01, 0.04, 0.3]}
```

| Key | Default | Meaning |
|---|---|---|
| `star` | 2.5 | A star's radius with the whole map in view, design pixels. |
| `apart` | 0 | How far from its star each base, facility, ship and probe stands, design pixels. Above 0 each can be chosen by itself. What is under way keeps to its true place (app 0.22.105). |
| `mark` | 3.5 | App 0.22.115: the size of a facility's mark, from its middle to a corner, design pixels. |
| `ship` | 0 | App 0.22.120: the length of a convoy or freighter, design pixels, an arrow in its operator's colour (0: a dot). Each can then be clicked. |
| `icons` | none | App 0.22.120: kind → asset, a white picture tinted with the thing's state: `base`, `colony`, `gate`, `mining`, `manufacturing`, `research`. |
| `zoom` | 1 | The zoom the map opens at, about the first base (1: the whole map). |
| `unseen` | none | `[r, g, b, strength]` laid over what no radar of the player's sees. |
| `unreached` | none | The same over what is farther than the map's `base_reach` from every base. |

**`pan`** is the ball's widget. Pressed off its middle, it rolls that way and the view moves, faster
the farther out. `frames` is the picture at rest; the next `count − 1` pictures (the last number in
the name counted up: `ui_ball_0`, `ui_ball_1`, …) are the rolled ones, clockwise from up.
Defaults: `count` 17, `speed` 240 design pixels a second at the rim, `reach` 32.

A minimap can now be dragged, not only clicked, and the view follows. It draws stars as points and
marks the view with cross-hairs. A map's `markers` take `contact_2`: the rival's squadrons show
`contact` and `contact_2` in turn.

### One star system (`system`)

With `system`, the closest level shows one star with its orbits, planets, asteroid belts and
installations. On a map with `zoom_levels` it is the last level. On a map that zooms freely,
turning the wheel in over a star opens it once the zoom reaches `open_at`; turning it out returns.

```yaml
# resources/default/rules/screens.yaml (shortened)
system: {open_at: 3, star: 48, star_ticks: 12,
         orbits: [[29, 22], [46, 37], [64, 52], [81, 66], [98, 81]], number_font: small, speed: [2, 6],
         planets: {images: [textures/ui_planet_0_0.png, textures/ui_planet_1_0.png], frames: 8, ticks: 30,
                   sizes: [12, 15, 18], weights: [3, 4, 2]},
         belts: {image: textures/ui_rock_0.png, frames: 6, ticks: 9, sizes: [6, 3, 4], count: 48, turn: 240},
         installations: {outpost: textures/ui_beacon_outpost.png, rival: textures/ui_beacon_rival.png,
                         platform: textures/ui_beacon_platform.png, sizes: [10, 6], distance: 13,
                         label: "Platform {n}", fleet: 14},
         name: {font: body, y: 20}, owner: {font: body, y: -24}, nobody: {font: body, y: -24, text: Unsettled}}
```

| Key | Default | Meaning |
|---|---|---|
| `orbits` | *required* | `[half width, half height]` of each orbit, from the star out. |
| `star`, `star_drop`, `star_ticks` | picture's width, 0, 7 | The star's width, how far below the middle it stands, ticks per frame. |
| `orbit_colour` | `[0.78, 0.78, 0]` | An orbit is bright at its planet and fades away from there. |
| `number_font`, `number_gap` | none, 3 | Numbers over the orbits. |
| `speed` | `[2, 9]` | Slowest and fastest planet, in 1/65535 turns per game minute, divided by the orbit's number. |
| `planets` | none | `images` (first frame of each kind), `frames` (1), `ticks` (28), `sizes`, `weights`. |
| `belts` | none | `image`, `frames` (1), `ticks` (7), `sizes`, `count` (54), `turn` (seconds a round; 0 = still), `chances` (per orbit, 0 to 1, of a belt instead of a planet). |
| `installations` | none | `outpost`, `rival`, `platform` pictures; `sizes`; `distance` (10); `per_belt` (4); `label` (`{n}` or `%d` is the number); `fleet` (11: how far below its body a squadron stands). |
| `base` | none | `rings` (`[half width, half height, distance]` each) and `label`, drawn round a base's picture (`base_portraits`). |
| `name`, `owner`, `nobody` | y 20, −35, −20 | Lines `{font, colour, y, text}`; a negative `y` counts from the lower edge. `text` is used by `nobody`. |
| `open_at` | 4 | The zoom at which a freely zooming map opens a star. |

Which bodies a system has is worked out from the star's place on the map, so it is the same every
time, uses none of the campaign's dice and is not saved. A hand-made map can name them instead with
[`bodies`](strategy.md#maps-and-star_classes).

## Trade, crew and fitting screens (app 0.22.81)

A `list` widget has more keys:

| Key of the `list` | Meaning |
|---|---|
| `groups` | Products under headings, in this order: `{name, kinds}`; `craft` stands for hulls; empty `kinds` takes every other product. |
| `spinner` | `[up, down]` arrows after the number, instead of `steppers`. |
| `ticks` | A box before each row puts it on the order. |
| `pictures` | A picture by item or hull id, shown by an `image` with `source: selected`. |
| `socket_layout` | Which of the hull's [`sockets`](strategy.md#items-and-hulls) layouts places its hard points on `slots`. |
| `grid_cell` | A picture drawn in every cell of `grid`, under the item. |
| `point` | What `detail` says about the chosen hard point: `names` (slot kind → word), `suffix` (` hard point`), `empty` (`Empty`), `stock` (`%d in store`), `install` (`Click to fit %s`), `none` (`Nothing in store fits`). |

```yaml
# resources/default/rules/screens.yaml: the market's list (shortened)
list: {kind: list, source: market, groups: [{name: "ROCKETS", kinds: [craft]}, {name: "GUNS", kinds: [beam]},
       {name: "MISSILES", kinds: [launcher, missile]}, {name: "SUPPLIES", kinds: []}]}
```

The default set uses only `groups` of these. `interceptor` uses the rest.

**`facts`** writes a column of headings, each with a live value:

```yaml
# resources/default/rules/screens.yaml: the laboratory's card
card: {kind: facts, rect: [22, 258, 220, 66], font: body,
       facts: {first: 9, step: 12, across: 74, lines: [
         {title: "STATUS", value: topic_status}, {title: "SIZE", value: topic_size},
         {title: "DONE", value: topic_done}, {title: "TIME LEFT", value: topic_days}, {value: topic_hours}]}}
```

| Key of `facts` | Default | Meaning |
|---|---|---|
| `lines` | *required* | `{title, value, text, zero, when, step}`: heading; a [value](#values)'s name; words round it (`%s` or `%d`) or fixed text; said instead of 0; `craft` or `item` (shown only while one is chosen); pitch to the next line. |
| `title` | none | A first line: text, `@key` or `{value name}`. |
| `top`, `first` | `step`, 2 × `step` | From the box's top to the title, and to the first heading. |
| `step`, `indent` | 13, 0 | Line pitch; values indented under their headings. |
| `across` | 0 | Above 0: values stand this far right of their headings, on the same line. |
| `value_font` | the headings' | The values' sheet font. |

**`stats`** draws the chosen pilot's stats as rows of ticks. The default set does not use it:

```yaml
stats: {kind: stats, rect: [20, 200, 220, 18], font: body,
        stats: {rows: {flying: Flying, gunnery: Gunnery, health: Health}, step: 20, ticks: 30, pitch: 6}}
```

`rows` (required) maps a stat, or `health`, to its heading. Defaults: `step` 20, `ticks` 30, `pitch` 6.
`image` is the picture of a tick and `health_image` that of the health row; without them ticks are
drawn plain.

## The Bases screen's text (app 0.22.81)

| Key | Meaning |
|---|---|
| `font_lit` | A button's caption font while it is the chosen one. |
| `fill`, `line` | `[r, g, b]` or `[r, g, b, a]`: a box behind a `value`'s text, filled and framed. |
| `format` | The words round a `value`, `%s` standing for it: text or `@key`. |

The default set does not use them. An example:

```yaml
treasury: {kind: value, value: funds, rect: [90, 75, 180, 20], format: "In the vault: %s",
           fill: [0, 0, 0.39, 0.75], line: [0.35, 0.35, 0.55]}
```

## The research screen (app 0.22.81)

One topic is on show. `topic(prev|next)` steps through the topics open to research, and
`topic(assign)` gives it to the current base. An `image` or a `model` with `source: topic` shows it:
the image is the picture of the topic's encyclopaedia entry, the model is the topic's
[`shows`](strategy.md#research-and-research_model). `link_1`, `link_2`, … are the current base's
downlinks (the modules named by [`research_model.links`](strategy.md#research-and-research_model)).

```yaml
# resources/default/rules/screens.yaml (shortened)
view: {kind: model, source: topic, rect: [18, 38, 290, 198], spin: 20}
assign: {kind: button, rect: [506, 290, 112, 22], label: RESEARCH, action: topic(assign)}
bases: {kind: stations, rect: [336, 41, 284, 26], font: body,
        stations: {step: 28, count: 5, name_at: [6, 7], topic_at: [14, 19], bar: [0.36, 0.12, 0.08, 1],
                   picture_scale: 0.5, lamp: [textures/ui_lamp_0.png, textures/ui_lamp_1.png], lamp_at: [252, 13],
                   stop: [textures/ui_stop_0.png, textures/ui_stop_1.png], stop_at: [271, 13], stop_tip: "Stop the work at this base"}}
```

A `stations` widget's `rect` is the first row. A click on a row makes that base the current one.

With `rows: topics` (app 0.22.150) the rows are the topics the current base has in hand, for a campaign with
[`research_model.topics`](strategy.md#several-topics-at-once-topics). Each shows its name, the time left, its laboratories and
its keys; a click on a row shows that topic. `default` uses this; its bases are chosen at the top of the screen.

| Key of `stations` | Default | Meaning |
|---|---|---|
| `step`, `count` | 24, 8 | Row pitch and number of rows. |
| `name_at`, `topic_at` | `[6, 7]`, `[12, 17]` | The base's name and topic, from the row's corner. |
| `chosen`, `plate_at`, `bar` | none, `[0, 0]`, dark green | A picture on the current base's row, or a plain bar. |
| `cover` | none | Covers rows without a base (the first picture); on the others the pictures play once, row after row. |
| `lamp`, `lamp_at` | none | `[dark, lit]`; it blinks where a base stands. |
| `stop`, `stop_at`, `stop_tip` | none | `[up, pressed]`: stops that base's research. |
| `rows` | `bases` | `bases` or `topics`. |
| `text_width` | the row's | How wide a row's texts can be; longer ones end in dots. `rows: topics` only. |
| `less`, `less_at`, `less_tip`; `more`, `more_at`, `more_tip` | none | The keys that take a laboratory from a topic and give it one more: `[up, pressed]`, middle, hover help. `rows: topics` only. |
| `labs_at` | `[0, 0]` | The middle of the number of laboratories. `rows: topics` only. |
| `picture_scale` | 1 | 0.5 for art painted twice as fine. |

An `anim` can take `alarm`: frames shown instead while any base's downlink is wrecked. The words of
this screen are the `lab_*` [words](strategy.md#words).

## Briefing and debriefing displays (app 0.22.81)

A `map` with `source: battle` shows every ship with a caption, typed letter by letter, and a box
about the chosen ship's pilot and equipment. Click a ship to choose it; the player's own glows. `muster` lays it out. A `list` with
`source: debriefing` is the table of what counted; `ledger` lays it out, and
[`debrief`](strategy.md#debrief) says what counts.

```yaml
# resources/default/rules/screens.yaml (shortened)
forces: {kind: map, source: battle, rect: [52, 78, 536, 154], font: body,
         muster: {delay: 0.2, ship: 0.1, ward: [300, 138],
                  ours: {from: [92, 108], limit: 214, step: 54, gap: 18, shift: 32},
                  theirs: {from: [396, 106], limit: 570, step: 54},
                  words: {dominion: SAUCER}, badges: {raiders: textures/ui_badge_raider.png},
                  box: {rect: [382, 189, 204, 42], yours: YOU FLY THIS CRAFT, take: FLY THIS CRAFT, lines: ["{rank} {pilot}", "{ship}", "Missions: %d   Kills: %d"]}}}
table: {kind: list, source: debriefing, rect: [54, 84, 516, 142], font: body,
        ledger: {top: 92, step: 12, left: 60, rows: 70, count: 390, points: 476, won: Victory, lost: No victory}}
```

| Key of `muster` | Default | Meaning |
|---|---|---|
| `ours`, `theirs`, `wards` | a share of `rect` | Rows of ships: `from`, `limit`, `back` (`from`'s x), `shift` (0), `step` (64), `gap` (8). |
| `ward`, `title` | the middle, none | Where a single defended thing stands; where the mission's name is written. |
| `cell` | `[44, 40]` | The size of a ship drawn as its model. |
| `delay`, `letter`, `pause`, `ship`, `draw`, `rest` | 0, 0.033, 0.067, 0.133, 0.033, 5 | Seconds: before anything, a letter, between captions, a ship, a step of the line and box, before it is written again. |
| `fresh` | none | The colour of the letter just written. |
| `words`, `badges` | none | By class or faction id: what a ship is called; a small picture on it. |
| `badge_at`, `badge_size` | `[8, 6]`, own size | The badge's place from the ship's middle, and its size. |
| `box` | none | `rect`, `first`, `step` (11), `lines` with `{rank}`, `{pilot}`, `{ship}`, `{class}`, `{number}`; two `%d` are missions flown and kills. App 0.22.98: `yours`, a text over the box when the player flies this ship, and `take`, the button there on another one, which gives it to the player (without it the craft cannot be changed here); and further cards, as long as `lines`, with the weapons and the other equipment, turned by the two arrows in the box's right side. |

| Key of `ledger` | Default | Meaning |
|---|---|---|
| `title`, `title_at` | none | A heading; give both or neither. |
| `top`, `step`, `gap` | from `rect`, 12, ¾ `step` | First line, line pitch, space after a group. |
| `left`, `rows`, `count`, `points` | from `rect` | Where the columns start. |
| `won`, `lost` | `Mission accomplished`, `Mission failed` | The result. |
| `time`, `time_short` | `Time: %d:%d` | Minutes and seconds; `time_short` is used below ten seconds. |
| `score`, `rating` | `Score:`, `Rating:` | Their captions. |

Related widget keys:

| Key | Widget | Meaning |
|---|---|---|
| `once`, `delay`, `then` | `anim` | Play once from the opening of the screen, after `delay` ticks (0), then stay on the last frame, or go on from frame `then[0]`, one every `then[1]` ticks. |
| `frames` | `button` | A cover that opens when the mouse first comes near (`images.down`: pressed). |
| `leading` | `text` | Design pixels from line to line. |
| `up`, `down` | `text` with `value:` | Scroll arrows, shown only while there is more that way. |

**Testing tools.** `--strategy --map-box <alert|orders|arrival|object|new_base>` opens a box of the map
on a staged contact. `--strategy --screen report:<weekly|news|monthly|modules|research|cargo>` shows a
[report](strategy.md#reports) as it would be written now. `--map-demo` and `--map-level <n>` stage
the map's objects and open it at a zoom level.

## Capital ships on the screens

App 0.22.77. Three list sources serve [capital ships](capital-ships.md): `fleet` (ships to buy, the player's
ships, where they are, their orders and duty), `refit` (parts to build at the current base and to hand
to a ship in its system) and `wings` (craft to station aboard). They are there only when the
campaign has such ships. A map's `markers` take the kind `ship`, an icon for each of them.
Colony ships, colonies and prisons need nothing: the map draws them in every campaign that has them.

## Not built yet

- Layouts for the launcher, the controls page and the prompts: they are placed in code.
- In a screen set: image parts
  (`original:…@[x, y, w, h]`), the campaign `interface` keys, and the fallback to a built-in screen for one a set lacks.
- Not checked at load: a `value`'s name (shown as `?<name>`). Since app 0.22.56 every screen the
  campaign file names must exist.
  `--screen` with an unknown id shows an empty screen too.
- Custom panels bound to campaign queries.

## Errors

| Message | Cause |
|---|---|
| `testbed_layout: widgets.x: not one of top, map, nav, info, panel` | A widget the screen does not have. |
| `testbed_layout: widgets.x: expected [x, y, w, h]` | A rectangle without four numbers. |
| `testbed_layout: design: expected [width, height]` | `design` is not two positive numbers. |
| `screens.x: focus: the screen has no widget 'z'` | A `focus` list names a widget the screen does not have. |
| `screens.x: widgets.y: kind: 'z' is not one of image, button, value, text, list, map, info` | A widget kind the engine does not have. |
| `screens.x: widgets.y: rect: expected [x, y, w, h]` | A full widget without a four-number `rect`. |
| `screens.x: widgets.y: 'z' is not open(<screen>), back, speed(n), save, menu or testbed` | An unknown action. |
| `screens.x: widgets.y: speed(z): expected a speed number (0 = the first)` | A speed that is not a number. |
| `screens.x.widgets.y: open(z): no such screen` | A button opening a screen no pack defines. |

Each message is prefixed by the file it came from; `--check` reports them without a window.
