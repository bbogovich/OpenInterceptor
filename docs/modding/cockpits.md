# Cockpits (HD and 3D)

A cockpit is an entry of the `cockpits:` section of a pack's rules; a ship uses it with
`cockpit: <id>`. It can be 2D art, a 3D model, or both, and it says where the instruments go —
as rectangles in a 2D design space, and for a 3D cockpit optionally as **anchors** on the
model's surface, drawn in perspective.

```yaml
cockpits:
  a:
    image: original:CockpitA.dll#12000   # 2D art: original, a pack image, or none
    design: [640, 480]                   # coordinate space of instruments (default 640, 480)
    model: models/cockpit.obj            # optional 3D cockpit around the pilot's eye
    model_offset: [0, 0, 0]              # metres from the eye (x right, y up, -z ahead)
    model_scale: 1
    instruments:
      message: [118, 12, 410, 24]
      radar_front: [111, 332, 60, 60]    # the round glass of the scope
      radar_rear: [473, 332, 60, 60]
      mfd: [246, 338, 156, 82]
      gauge1: [243, 299, 26, 26]         # speed
      gauge2: [288, 299, 26, 26]         # energy
      gauge3: [333, 299, 26, 26]         # shields
      gauge4: [378, 299, 26, 26]         # hull
      ship_status: [111, 407, 58, 58]    # the craft and its shields (app 0.15.1)
```

| Key | Default | Meaning |
|---|---|---|
| `image` | — | Asset reference of the 2D art, drawn over the whole design space; `none` for no 2D art. |
| `design` | `[640, 480]` | The size of the coordinate space the instruments use. The art is stretched to it whatever its pixel size. |
| `model` | none | Asset reference of a 3D cockpit model. |
| `model_offset` | `[0, 0, 0]` | Where the model's origin sits relative to the pilot's eye, in metres. |
| `model_scale` | `1` | Model units → metres. |
| `instruments` | — | `name: [x, y, w, h]` in design space. Names: `message`, `radar_front`, `radar_rear`, `mfd`, `gauge1`–`gauge4`, `power`, `systems`, `status` (the throttle/speed line; without it the line is plain screen text at the top left), `ship_status` ([below](#the-ship-status-display), app 0.15.1). A rectangle more than five times wider than tall is a **strip** and gets the instrument's one-line form (below). |
| `anchors` | none | 3D cockpits: `name: {at, normal, size}` — the instrument drawn in perspective on the model (below). |
| `wide` | none | Wide screens: side bands beside 4:3 art: `{blackout: true, color: [0,0,0], from: 305, left: images/left.png, right: images/right.png}`. The X-COM cockpits black out the dashboard sides from the height where each image's edges become solid (A 305, B 382, C 352) ([R-HUD-013](../specification/requirements/cockpit-hud.md#r-hud-013-wide-screen-side-bands)). |

All instrument text — MFD pages, the message line, gauge labels, the `power` and `systems`
labels — is sized to fit its instrument's box, so a small rectangle gets small text rather than
text spilling out of it.

A cockpit's id also selects the tablet console's per-cockpit colours (`console.cockpits.<id>`; [Console themes](console-themes.md)).

## Shield rings

Each radar scope carries a ring just inside its edge showing a shield facing: the front
scope the fore shield, the rear scope the aft. Green above 66 %, amber above 33 %, red
below, blinking red when the facing is down. Size the `radar_front` / `radar_rear`
rectangles to the scope glass and the ring sits on its rim.

## The ship status display

`ship_status` (app 0.15.1, [R-HUD-005](../specification/requirements/cockpit-hud.md#r-hud-005-radar-shield-rings-and-ship-status))
shows your craft from above in the middle of a round instrument, in the manner of *X-Wing*:

- the **craft** is a small top-down silhouette tinted by the hull left — green when whole,
  turning amber, then red as it nears destruction;
- an **arc ahead** is the fore shield and an **arc behind** the aft shield. Each has up to
  **three bands**, one per third of that facing's shield: three lit above two thirds, two above
  one third, one above 2 %, none below. The lit bands take the shield rings' colours (green,
  amber, red) and blink when the facing is down; unlit bands are dim.

Give it a square rectangle: the display is drawn in the largest circle that fits. On the glass
HUD it gets a thin ring of its own; over cockpit art it draws only the bands and the craft, so
put it over a round display in the art.

### Matching painted rings (app 0.22.2)

When the art paints its own rings, the cockpit's `ship_status` key (beside `instruments`, not
inside it) lays the bands exactly on them. Centre the instrument rectangle on the rings, then:

```yaml
cockpits:
  a:
    instruments:
      ship_status: [110.25, 408.5, 58, 58]
    ship_status: {rings: [0.833, 0.586, 0.327], width: 0.09, tilt: 6.8, arc: 166, craft: 0.25}
```

| Key | Default | Meaning |
|---|---|---|
| `rings` | `[0.989, 0.8405, 0.692]` | Radius of each band's centre line, as a fraction of the rectangle's half-size, in the order the bands light (the first stays lit at the lowest shield level). |
| `width` | `0.11` | Band thickness, a fraction of the half-size. |
| `tilt` | `0` | Rotates the whole display counter-clockwise by this many degrees (the craft too), for art drawn at an angle: the fore/aft split then follows the painted divider. |
| `arc` | `140` | Degrees each half spans; `180` leaves no gap at the sides. |
| `craft` | `0.42` | Size of the craft silhouette, a fraction of the half-size (its longer side). |
| `craft_art` | none | App 0.22.50 (#147): `[x, y, w, h]` in the art's design pixels where the cockpit art itself paints the craft in the middle of the rings. That region of the art is drawn again tinted by the hull's condition (green whole, through amber, to red), and no silhouette is drawn over it. |

**The craft in the middle** (app 0.22.50, #147) is, in order:

1. the art's own craft, when the cockpit has 2D art and a `craft_art` region;
2. otherwise the flown class's [`silhouette`](reference.md#ships-and-objects): an image of the
   craft from above, nose up, white on transparent, scaled to `craft` and turned with `tilt`;
3. otherwise a plain outline (fuselage, wings, tail) drawn by the engine.

Each is tinted by the hull. The `default` campaign's three flyable craft have silhouettes made
from their own models by `tools/default_assets/silhouettes.py` (each face projected straight
down and filled, 64 × 64 px with 4 × 4 supersampling).

The X-COM cockpits' values were measured from the art (DERIVED): three concentric rings per
display, with cockpit A's divider tilted 6.8° (right end up) and B's and C's level. Each art
paints its craft inside the innermost ring; the `craft_art` regions (A `[134.5, 432.5, 10, 9]`,
B `[89.5, 398.5, 10, 8]`, C `[187, 423.5, 9, 7.5]`) were measured from the art's bright pixels
(DERIVED). Until app 0.22.50 an outline aeroplane was drawn over them.

| Cockpit | Where it is |
|---|---|
| Glass HUD (no cockpit) | Where gauge 3 was, beside the other gauges. |
| `default` campaign's 3D cockpit | The third gauge bezel (in place of gauge 3, the summed shield needle). |
| `interceptor` A, B, C | The round ship display in each cockpit's art, placed **by eye** (*derived*). If yours sits off, adjust it with the layout editor (F12) and save the result as an addon. |

Gauge 3 is still an instrument: a cockpit that wants the needle as well can place both.

## The `power` and `systems` instruments (Stage 2)

| Instrument | Shows |
|---|---|
| `power` | Columns: `B-<level>` and `S-<level>` (beam and shield charge setting, A–E, one cell lit per level), `E<per cent>` with a bar for what is left for the engines (app 0.22.155; only with `power.engines` or `flight.drive`), then `F` and `A` bars for the fore and aft shields as a fraction of their balanced capacity (red below 25 %; the favoured facing's label is white). Without the engines' bar, when the power budget is fully used, `used/budget` appears in yellow. |
| `jammer`, `lock_warning`, `burn` | App 0.22.176: lamps with *ECM*, *LOCK* and *BURN* across them, dark with black letters and bright with white ones. They light while the jammer runs, while an enemy locks a missile on you (flashing until the lock holds) and while the afterburner burns. The `status` line leaves out what has a lamp. |
| `incoming` | App 0.22.176: a missile with *MSL* under it, dim until a missile homes on you, then blinking. Use it in place of `enemy_lock`. |
| `guns` | App 0.22.176: an upright arrow for each gun, from left to right. Lit are those that fire with the next shot: all that are linked, or the one whose turn it is. A broken gun is dim, and all are while the craft cannot fire. Use it in place of `link`. |
| `status` | The throttle, speed and drive/system flags line (`THR 20%  -274 m/s  BURN …`), fitted to the rectangle and clipped with `..` when long. |
| strips | In a strip, `power` reads `B-<level> S-<level>  F<fore %> A<aft %>` (red when a facing is below 25 %), and `systems` lists only the systems that are not plain OK in their lamp colours, or `SYSTEMS OK`. The `interceptor` cockpits put `status`, `power` and `systems` in the two strips of the top display bar. |
| `systems` | One lamp per fitted system with a three-letter label (`ENG`, `MAN`, `SEN`, `SHD`, `HYP`, `VCT`, `TRC`, `CLK`, `ECM`, `DCC`): green working, bright cyan switched on, amber damaged, red knocked out (blinking while being repaired), dark destroyed. |

A cockpit that does **not** place them still gets them: small panels at the top right of the
cockpit's own design space (from 87.5 % of the design width, 9 % of its height down), with a
dark backdrop over cockpit art. The original cockpits and the `interceptor` pack do not place
them, so they appear there; the `default` campaign's 3D cockpit has bezels for both.

**Radar rectangles enclose the scope's glass.** Contacts are placed in the circle inscribed in
the rectangle, so draw it tight around the round glass (centre on the painted crosshair).
Over cockpit art the engine draws **only the contacts** — the art supplies the scope rings; on
the glass HUD (no art) the engine adds two rings and an F/R label. The interceptor pack's
values were measured from the original art to ±1 px.

A cockpit needs an `image`, a `model`, or both. Without a cockpit (or in the non-cockpit
views) the HUD uses glass instruments in a default layout.

## How the screen is fitted

The design space is scaled as large as fits the window and centred
(`Layout::new(screen, design)`): a 640×480 cockpit fills the height of a 16:9 window with space
visible either side; a 1920×1080 design fills it exactly. So:

- **An HD repaint at the same proportions** (2560×1920 for 640×480) needs no rule changes at all:
  just [override the image](overrides.md#walkthrough-repaint-the-cockpit-in-hd).
- **A widescreen redesign** sets `design: [1920, 1080]` and new `instruments` rectangles.

## Pictures for the instruments (app 0.22.81)

More instruments can be placed in `instruments`: `speed` (a speedometer), `enemy_lock` (the left
header slot), `missile` (the chosen missile), `beam` (the chosen beam), `link` (how the guns are
linked) and `beam_charge` (the beams' charge bar).

`art:` replaces drawn instruments with pictures. An instrument without a picture is still drawn by
the engine. A picture that cannot be loaded is reported and left out.

```yaml
# an example
cockpits:
  guard:
    gauges: [speed, beam_power, shield_power, engine_power]
    ship_status: {show: layers}
    art:
      screen: {picture: true}
      missile_warning: {frames: [textures/hud_warning.png], rate: 1}
      ecm: {frames: [textures/hud_ecm_0.png, textures/hud_ecm_1.png, textures/hud_ecm_2.png], rate: 7.5}
      link: {frames: [textures/hud_link_1.png, textures/hud_link_2.png, textures/hud_link_3.png]}
```

Each entry is `{frames, size, rate}`. `frames` is a list of pictures, or `{first: <file>#<number>,
count: n}` for a run of numbered original resources. `size` is in design pixels (default: the
picture's own). `rate` is frames a second (10).

| Key of `art` | Frames |
|---|---|
| `radar_front`, `radar_rear` | The sweep, animated. |
| `gauges` | One dial from empty to full, used by `gauge1`–`gauge4`. |
| `speed` | Needle from full reverse, through zero, to full forward. `number_at: [x, y]` (fractions) places the printed speed. |
| `shields` | `shields_fore`, `shields_aft`, `armor_fore`, `armor_aft`, `hull`: each from gone to whole, centred on `ship_status`. |
| `screen` | `image` (behind every MFD page; with `size`) and `picture: true` (a turning 3D picture of the target). |
| `missile_warning` | Blinks in both header slots while a missile homes on you. |
| `ecm` | In the left slot while the ECM is on. |
| `link` | One picture per number of guns firing together. |
| `beam_charge` | From empty to full. |

| Cockpit key | Default | Meaning |
|---|---|---|
| `gauges` | `[speed, energy, shields, hull]` | What each dial shows: `speed`, `energy`, `shields`, `hull`, `beam_power`, `shield_power`, `system_power` (the share of the power that beams and shields leave for special systems), `engine_power` (the share left for the engines after those too). With `flight.drive` a step is worth `power_cost`, else `1 / budget` (app 0.22.155). |
| `hide` | none | Panels not to draw at all, for example `[power, systems, status]`. Without it a cockpit that places no `power` or `systems` gets one in the corner. |
| `ship_status.show` | `shields` | `layers`: the outer ring is the shields, the middle one the armour, the inner one the hull. |

### The sight, the radar and the target's crew

```yaml
# resources/default/rules/flight.yaml
flight:
  radar_colors: {neutral: [0.35, 0.55, 1.0], missile: [1.0, 0.9, 0.2]}
  sight: {dashes: 0, ticks: 8, radius: 45, max_radius: 48, color: [0.35, 0.75, 0.45]}
```

| Key | Default | Meaning |
|---|---|---|
| `sight.dashes` | 24 | Dashes of the missile-lock ring (4 to 96); 0 is a solid ring. |
| `sight.ticks` | 0 | Small triangles round the ring (up to 32). |
| `sight.radius` | 45 | The ring's smallest radius, design pixels. |
| `sight.max_radius` | 0 | App 0.22.94: its largest radius, design pixels, for a wide lock cone that would cover the view; 0 = no limit. The cone itself does not change: a target outside the ring can still be inside the cone. |
| `sight.aim`, `color`, `locked` | green, pale green, red | The sight, the ring while locking, the ring once locked. |
| `radar_colors.missile` | `[1.0, 0.9, 0.2]` | Missiles on the scopes. |
| `radar_colors.marked` | `[1.0, 0.55, 1.0]` | App 0.22.99: the cross-hairs of the craft the player marked, on the scopes and in the view. |

`ships.<id>.crew_label` is the word under the target screen's picture, for who flies it
(`default`: `Raider`, `Automaton`).

## A 3D cockpit instead of the overlay

With `model`, the cockpit is a 3D model drawn around the pilot's eye in the cockpit view
(F1). It is drawn after the world with a fresh depth buffer, so the world never pokes
through it, and with a 5 cm near plane, so struts right in front of the eye are not clipped.
Model it in metres around the eye at the origin, +Y up, looking along −Z.

Its instruments can be placed three ways:

| | Reserved material (`instrument_<name>`, app 0.22.94) | Anchor (`anchors`) | 2D rectangle (`instruments`) |
|---|---|---|---|
| Drawn | as a texture on the faces that have the material, by their UV map | as a texture on a flat rectangle on the model's surface | flat, over the view, at its design-space position |
| Placed in | your 3D program | the rules, or the game (F12) | the rules, or the game (F12) |
| Fits | any shape: round, tilted, off to the side, curved | flat, upright rectangles | cockpits without a model |

**Recommended for a new 3D cockpit: the reserved material.** When a model has one, it wins over an
anchor of the same name, and either wins over the 2D rectangle in the cockpit view.

### Instruments on the model: the `instrument_<name>` material

Give the faces that should show an instrument a material named `instrument_` and the
instrument's name. The engine draws the instrument as a picture and lays it on those faces by
their UV map, like any texture.

- **Names:** `radar_front`, `radar_rear`, `gauge1` – `gauge4`, `mfd`, `message`, `power`, `systems`, `status`, `ship_status`, `speed`, `enemy_lock`, `missile`, `beam`, `link`, `beam_charge`, `comms` (app 0.22.174), `jammer`, `lock_warning`, `burn`, `incoming`, `guns` (app 0.22.176). Capitals do not matter, and the number Blender adds to a
  second material of the same name (`instrument_mfd.001`) is ignored.
- **UV map:** 0 to 1 across is the whole instrument, with its top at the top (v = 1) and its left at
  the left (u = 0). A radar or gauge is the largest circle that fits, so its square of UV space
  should *look* square from the pilot's seat.
- **Behind the instrument** the faces are drawn as usual: give the material a dark colour for glass.
- **Faces must face the pilot.** The backs and sides of a solid pane may have the material too; they
  show nothing.
- The instrument is drawn over the cockpit, so a control stick in front of it does not cover it.
- `--check` reports an unknown instrument name and faces without a UV map.

Step by step in Blender: [the tutorial](3d-cockpit-tutorial.md#6-put-the-instruments-on-the-model).

### Anchors

An anchor is `{at: [x, y, z], normal: [x, y, z], size: [w, h]}` in metres from the eye: the
centre of the instrument on the model, the surface's outward normal, and the instrument's width
and height on the surface. Its "up" is world up projected onto the surface. An instrument with an
anchor is drawn only on the surface in the cockpit view; its 2D rectangle still serves the other
views and the fallback.

**Field of view.** The 3D view normally has a 60° vertical field. On a window narrower than
the cockpit's `design` proportions (a 4:3 window with a 16:9 cockpit), that would cut off the
cockpit's sides and misplace 2D instruments relative to their bezels, so the field widens until
the design's full width fits (`app::flight::cockpit_fov`). Windows as wide as the design or
wider keep 60°. Measure 2D rectangles for the camera they will be seen with: eye at the origin,
looking −Z, 60° vertical field, at the `design` aspect. Instruments on the model do not need this.

The `default` campaign's Guard rockets fly from one, an art-deco dashboard (original-free,
generated by `tools/default_assets/models.py`). Its panes have `instrument_<name>` materials. The
2D rectangles, measured from the bezels, are written to `models/guard_cockpit.instruments.yaml`
and copied into the rules:

```yaml
cockpits:
  guard:
    image: none
    model: models/guard_cockpit.obj
    model_offset: [0, 0, 0]
    design: [1280, 720]
    instruments:
      message: [404, 474, 472, 26]
      radar_front: [101, 540, 155, 156]
      mfd: [548, 514, 184, 186]
      power: [292, 628, 196, 64]
      systems: [792, 632, 196, 32]
      # … radar_rear, gauge1–gauge4
    # a model without instrument_<name> materials would add:
    # anchors:
    #   mfd: {at: [0, -0.311, -0.7995], normal: [0, 0.342, 0.9397], size: [0.2445, 0.2218]}
ships:
  comet:
    cockpit: guard
```

To give an original ship a 3D cockpit, a mod adds only:

```yaml
cockpits:
  a:
    image: none                    # or keep the art and add the model on top
    model: models/lightning_pit.obj
    design: [1280, 720]
    # … new instruments in 1280×720, and anchors (or place them with F12, below)
```

**Using your own X-COM cockpit art on a 3D model:** a model's material can name the original art directly (`map_Kd original:CockpitA.dll#12000`), so the mod ships no copy of it. See [Tutorial: a 3D X-COM cockpit](3d-cockpit-tutorial.md).

## The cockpit layout editor (F12)

In the cockpit view of any ship with a cockpit, **F12** opens the layout editor; the battle
pauses while it is open.

| Key / mouse | Effect |
|---|---|
| Tab / Shift+Tab | Select the next / previous instrument (its name is shown at the top). |
| 2D instrument: drag inside | Move it. |
| 2D instrument: drag the corner | Resize it. |
| 2D instrument: arrow keys | Nudge 1 design pixel (Shift: 10). |
| 3D (anchored) instrument: click the dashboard | Place it there: a ray from the eye through the cursor is intersected with the cockpit model; the hit point becomes the anchor's centre and the hit face's normal its facing. |
| 3D instrument on an `instrument_<name>` material | Cannot be moved here: move the faces or their UV map in your 3D program. |
| Mouse wheel, `+` / `-` | Grow / shrink the selected instrument by 5 % (2D about its centre; 3D keeps its proportions). |
| **S** | Save. |
| F12 or Esc | Leave the editor (unsaved changes stay for this flight only). |

**Save** writes a small addon into the user's mods folder,
`<user data>/mods/<campaign>-cockpit-<cockpit id>/`, with a `pack.yaml` (`kind: addon`,
`targets: [<campaign>]`) and `rules/cockpit-layout.yaml` holding the cockpit's `instruments` and
`anchors`. It loads with that campaign from then on and overrides the original layout key by
key; delete the folder (or disable the pack) to go back. To ship a layout with your own mod,
copy `cockpit-layout.yaml` into its `rules/`.

Status: the 3D cockpit path, anchors and the editor are implemented; the on-screen checks are
manual tests MT-2-14 to MT-2-17.

**Planned (Mod Designer, MD8 – MD9):** drag each instrument over the cockpit model with a live
preview on the face below the cursor, and *Create 3D cockpit*, which starts from the parent's
model or a generic base cockpit in `resources/default`
([design](../specification/design/designer.md#23-instruments-on-a-3d-cockpit)).

Open a model straight in the viewer: `openinterceptor --model <ship id or mesh name>`. In the
viewer, **W** cycles solid / solid + wireframe / wireframe, **[ ]** select faces (Shift: ten at
a time) and show each face's number, corner count, texture, flags, overlay layer and UVs, **I**
labels every face towards the camera, and **O** hides overlay-flagged faces.

## The radio's screen and the overhead console { #radio-screen }

*App 0.22.174.* In the default campaign radio messages appear on a wide, old-fashioned screen above the window: the speaker's
face with the name under it, the words beside it. Two settings make it:

```yaml
# rules/flight.yaml
flight:
  messages:
    text: 10s
    text_waiting: 6s                          # when another message waits
    tv: {panel: [0.27, 0.07, 0.46, 0.13]}     # outside the cockpit: left, top, width, height

# rules/cockpits.yaml
cockpits:
  comet:
    overhead: {model: models/guard_console.obj, rise: 74, tuck: 84, slide: 0.4s}
```

- **`flight.messages.tv`** turns the screen on. One message shows at a time; words that do not fit go on a second page. The glow takes
  the speaker's `color`, and the letters a much lighter tint of it, so even a dark colour can be read.
- **The instrument `comms`** is the screen in a cockpit: a material `instrument_comms`, an anchor or a rectangle, like any other
  instrument. When nobody speaks it shows damaged systems and what the craft is doing. The `message` strip then shows only short
  notices, such as a new target.
- **`overhead.model`** is a second model, placed and scaled like the cockpit's own. Its `instrument_<name>` materials work in the same
  way. The engine tilts it so that it stays at the top of the window on screens of different shapes; `rise` says how far it may go.
- **`tuck` and `slide`** (app 0.22.175) keep the view clear: while nobody speaks, the top `tuck` design pixels of the console are out of sight
  above the window. A message brings it down within `slide`, and after the last one it goes up again. Put the radio's screen at the top of the
  model and what must always show below it. Without `tuck` the console stays where it is.
- **`breaks: {comms: [70%, 45%, 25%]}`** cracks the glass in steps and adds bursts of interference. Unlike the other instruments it never
  goes dark: messages can still be read through the cracks.

A cockpit without `comms` and a campaign without `tv` work as before.

## Hits and damage in the cockpit

*App 0.22.157.* Two things are pack data: what a **hit** does while it is felt, and how the instruments **break** as the hull
gives way. Both are display only; the simulation is the same with and without them.

```yaml
flight:
  hit_feedback: {full: 40, shielded: 40%, shake: 1.2, time: 0.8s, interference: 80%, flash: 80%}
cockpits:
  guard:
    breaks:
      mfd: [75%, 55%, 35%, 20%]     # four steps: three times more cracks, then dark
      radar_rear: [70%, 40%]
    art:
      static: {frames: {first: images/static.png, count: 1}, rate: 15}
      broken:
        mfd: {frames: [images/crack1.png, images/crack2.png, images/crack3.png, images/dead.png]}
```

| `flight.hit_feedback` | Default | Meaning |
|---|---|---|
| `full` | 40 | Damage points of a blow at full strength. Weaker ones do less, but every hit is noticed. |
| `shielded` | 40% | How strong a hit is felt that the shields took. |
| `shake` | 1.2 | Degrees a full blow throws the view about. |
| `time` | 0.8s | How long until a full blow has died away. |
| `interference` | 80% | Static on the screens, and needles that jump. |
| `flash` | 80% | The light at the window's edge on the side of the hit: blue on the shields, red on the hull. A new flash waits until the last has faded: rapid fire gives about three a second at most. `0%`: none. |

A campaign without `hit_feedback` shows none of this.

`cockpits.<id>.breaks` names an instrument and the **shares of the hull** at which it takes another step. Before the last step
it can still be read; at the last it is dark. The state depends only on the hull, so it comes back with a damaged craft in its
next battle and goes when the craft is repaired. An instrument that is not named never breaks (leave out `message`: radio
messages should always show). Without pictures the engine draws the cracks; `art.broken.<instrument>` gives one picture per
step, and `art.static` the interference on the radar scopes.

### Instruments that fail when a system is struck {#cockpit-faults}

*X-COM: Interceptor* does it another way (app 0.22.159): an instrument suffers when a **system** of the craft is struck. The first
time it *fails*: needles run wild, scopes show noise, the centre screen can only be read now and then. The second time it is
*broken* for the rest of the battle. A pack may use this, `breaks`, or both.

```yaml
flight:
  cockpit_faults:
    rules:
      - {on: engines, chance: 25%, one_of: {speed: 1}}
      - {on: engines, destroyed: yes, one_of: {speed: 1}, smash: yes}
      - {on: any, chance: 50%, one_of: {mfd: 1, gauge1: 1, none: 6}}
    mends: {speed: engines}
```

| Key of a rule | Default | Meaning |
|---|---|---|
| `on` | `any` | A kind of [system](reference.md#systems), `special` (any but the five every craft has), or `any`: every blow that reaches the systems, whatever it finds. |
| `destroyed` | `no` | `no`: strikes that leave the system standing; `yes`: the one that destroys it; `both`. |
| `above` | none | Only while more than this share of the system is left. |
| `crosses` | none | Only the strike that takes it down past this share. |
| `chance` | 100% | How likely the rule is to do something. |
| `one_of` | required | Instruments with weights; one is drawn. `none` spares them all. |
| `smash` | `no` | Broken at once. |

`mends` names the system whose **full** repair ends an instrument's interference. What is broken stays broken.

| Key of `art` | Meaning |
|---|---|
| `failing.<instrument>` | Its noise, for the scopes and the `mfd` (there the picture is laid side by side inside the outline of `screen.image`). |
| `smashed.<instrument>` | How it looks broken: the frames once through at `rate`, then the last one; with `random: yes` one of them for good. |
| `shields.struck.<part>` | Two pictures with which `shields_fore`, `shields_aft`, `armor_fore`, `armor_aft` or `hull` flashes when it is hit. |

`at: [x, y]` puts a picture's top left corner somewhere on the cockpit picture; without it, it is centred on its instrument.
Instruments without pictures get drawn interference and cracks. `lamp1` to `lamp4` are rectangles for lamps that are painted on
the dashboard: nothing is drawn there until one breaks. The X-COM scenario `cockpit-damage` shows it, with
[`player_faults`](scenarios.md).

### Try it

For the wear by the hull, start the `default` scenario `cockpit-damage`, or give any scenario [`player_hull`](scenarios.md).
