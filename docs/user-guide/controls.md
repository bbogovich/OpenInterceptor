# Controls

OpenInterceptor is flown with the keyboard, the mouse or a gamepad. The default keys follow
the original game; every action can be rebound. The full table of actions with their default
keys and gamepad buttons is on the [controls reference](../reference/original-game/controls.md).

## The keys overlay

Press **`?`** (Shift + `/`) in flight — or **Shift+F1** — to see every key. The battle pauses
under a panel titled **KEYS** that lists every action, grouped, with **your current bindings**:
keys first, then gamepad buttons (`pad A`), or "unbound" if the action has none. Since app
0.15.1 each action also has a one-sentence **description** of what it does, in a dimmer line
beneath it when the window is wide enough for it; on a smaller window the list falls back to one
line per action, in several columns if needed.

Press `?`, Shift+F1 or **Esc** to close it; the battle resumes. The pause menu (Esc) has a line
pointing to it.

Plain **F1** is not the overlay: it selects the cockpit view, as in the original (F1–F8 are the
views). **F12** in the cockpit view of a ship with cockpit art opens the
[cockpit layout editor](../modding/cockpits.md) instead.

The overlay is built from the same action table as the bindings file and the controls menu, so
it always shows what the keys really do, including your own changes.

## Simple physics

OpenInterceptor flies **Realistic** (Newtonian) physics by default: the craft keeps drifting in
the direction it was going after you turn, until thrust or the brake changes it. Players used to
traditional space fighter games can choose **Simple** physics instead:

- In the **launcher**, press **P**. The campaign line shows *Physics: Simple (P: change)* or
  *Physics: Realistic (P: change)*. The choice is saved in `settings.yaml` (`game.physics`,
  [Settings](settings.md)).
- App 0.22.155: in the X-COM campaign the original's engines work in Simple too: how fast you go
  depends on the engine fitted, the mass and the power that guns and shields leave. Before, a craft
  in Simple always reached its hull's top speed.
- In Simple, your craft always travels where its nose points, at the speed the throttle sets,
  with no drift after a turn or a collision. The slide (VCT) keys still move it sideways.
  Enemy and wingman craft fly as before.
- **Missiles** (app 0.22.69) leave every ship as the mode says. In Simple they start along the ship's
  nose at its forward speed, the original's rule. In Realistic they keep all of the ship's motion, so a
  missile fired while you drift sideways drifts too until its motor has taken over.
- Simple is offered only on the campaign's **first three difficulty levels**. At higher levels
  the launcher shows *Physics: Realistic (always, at this level)* and P does nothing.
- In flight, the **Escape** screen says which one is in use: *Physics: Simple* or *Physics: Realistic* (app 0.22.174).



| Group | What is in it |
|---|---|
| Flight | Pitch, yaw, roll, the sideways and vertical slides (VCT) |
| Throttle and speed | Throttle steps and settings, reverse thrust, brake, afterburner, match speed |
| Weapons | Fire beams, fire a missile, link mode, missile choice |
| Targeting | Next / previous target, nearest hostile, nearest attacker (**V**, app 0.22.70: whoever is after you), target in sights (with nothing ahead the target stays, app 0.22.99), [mark the target](cockpit.md#a-marked-craft) (**K**, or LB + LT; app 0.22.99) and go back to it (**Shift+K**) |
| Power and systems | Beam and shield charge, power transfers, shield balance, tractor, cloak, ECM, hyperspace |
| Wingmen and comms | The comms menu and wingman orders, repeat message |
| Views | Cockpit, forward, side and rear views, chase and manual chase camera |
| Chase camera | Orbiting and zooming the manual chase camera |
| Interface | MFD pages, nav points, pause, the menu, mouse flight, the message list (`message_log`, Shift+M), the keys overlay (`help`) |

## Wingmen and formations

Your wingmen fly in a **formation** — a vee unless the mission names another. **Shift+O**
(*Wingmen: next formation*) moves them into the campaign's next formation: both campaigns have
vee, line abreast, echelon, box and diamond, in that order, and the list wraps. The cockpit
message says which (*WINGMEN: FORM LINE ABREAST*), or *NO WINGMEN*. The other wing orders —
Shift+F fire at will, Shift+A attack my target, Shift+I ignore my target, Shift+E
evasive, Shift+R retreat, Shift+S status — are unchanged; when they form up the
wingmen return to the formation last ordered (app 0.6.6). Formations are pack data
([Mod file reference › formations](../modding/reference.md#formations)).

**One wingman.** `]` lists your wingmen: press a number, or 0 for all, then the number of the order.
*Tractor my target* is offered when they carry a tractor beam. On a gamepad: left shoulder and left
stick click, then the d-pad and A.

**Taunts.** `[` opens the list, Shift+1 to Shift+5 call out the first five (app 0.22.84). They only
annoy the enemy, who may answer. Neither you nor your wingmen speak during radio silence (Shift+U).

**Without an order** wingmen fire at will from the start, in both campaigns (app 0.22.95). They leave your own
target to you while there are others, and keep off helpless ships that can be captured. In the default campaign
they stay within 3 km of you; in X-COM: Interceptor they go after enemies at any distance, as in the original.
**Shift+O** calls them back into formation. *Ignore my target* (Shift+I) does so too in the default campaign; in
X-COM they go on fighting the others. After *evasive*, or when the target you sent them at is gone, they fire at
will again.

**Disabled craft** (app 0.22.122, default campaign). Electric arcs play round a craft that has been disabled. Your wingmen leave
it alone. After four to six minutes (app 0.22.166; before, two to three) its crew gets the engines going again, and you have to stop it once more; your wingmen then
use their magnet rays, unless it shoots at one of them. A craft held by a tractor beam does not recover. When only disabled enemies are left,
they are beaten: the mission can be won, and some of those that can be captured are yours without towing ([who brings them home](campaign.md#bringing-them-home)). An Eclipse Engine
cargo blows itself up when it is disabled and its escort is beaten.

A disabled craft has no thrust (app 0.22.167): it goes on the way it was going, turning as it was turning. With simple physics it slows down and stops
after a while; with realistic physics it drifts until something stops it. Over a planet it falls. If it hits the ground slowly, it may survive and lie
there, badly damaged. In most cases it is destroyed.

**Collisions** (app 0.22.167, default campaign). Your shield cushions a collision, at the cost of a fifth of a full shield on that side. Without a
shield on that side, a collision is a crash: the damage grows with the square of the speed and breaks systems too, and the lighter craft takes most
of it. At 50 m/s into a station a Comet with no shield and no armour left is lost.

A craft that has been disabled **twice** has had enough: once it gets going again, it runs for the nearest jump point or a friendly hangar. A saucer that
is disabled a **third** time blows itself up (app 0.22.166).

**Giving up** (app 0.22.125, default campaign). An enemy with no gun and no missile left gives up, and so does one that is running away
with a dead hyperdrive. It counts as disabled, and is yours when you win.

**Gravity** (app 0.22.125, default campaign). Over a planet everything falls. Fly fast enough for your wings (about 120 m/s in thick air, 200 m/s in the
moon's thin air) or you sink; a craft whose engines are out comes down, saucers too. Touch the ground at less than 25 m/s and upright, or you crash.
The pull is a tenth of the Earth's on Cadet, 40 % on Ranger, 70 % on Captain and all of it on Space Ace.

**Damage to parts** (app 0.22.123, default campaign). A hit that gets through shields and armour also strikes one part of the craft, by
chance: engines, thrusters, shield generator, sensors, hyperdrive, a gun, a launcher or other equipment. Below a quarter of its strength
a part is broken and does nothing until the crew has mended it. A craft with broken engines **burns**; one stopped by magnet rays **sparks**. The target
screen says ENGINE OUT or DISABLED. A part can also be destroyed. Your guns, launchers and shield generator are then gone from the craft: buy or build
new ones and fit them in the hangar. Engines and thrusters break but are never destroyed. Ships your mission wants stopped stay stopped.

**The sight** turns red while a shot fired now would hit an enemy on its present course (app 0.22.123, default campaign). **Energy**: beams and shields draw on
the same store, so a high shield setting leaves less for the guns.

**Taking a ship whole** (app 0.22.95). When you fire a disabling beam — the Tachyon Pulser, or the default
campaign's magnet ray — wingmen on the same target help: with the same kind of beam if they carry one, otherwise
only until its shields are down. Launch a missile or put ordinary beams into the bare hull, and they take it that
you want it destroyed. To have a helpless ship destroyed, target it and order *attack my target*. In the default
campaign fit magnet rays on every beam mount: linked guns of two kinds fire in turn, and the other kind makes holes.

## Rebinding

Open the **controls menu** from the launcher (*Controls (keyboard, gamepad, mouse)*) or in
flight from the pause menu (**Esc**, then **K**):

- Each action has two key slots and two gamepad slots. Select a cell and press **Enter** (pad
  **A**), then press the new key — hold Shift for a Shift chord — or the new button (hold a
  modifier button and press a second one for a pad chord). **Esc** cancels.
- **Delete** (pad **X**) clears a cell, **D** (pad **Y**) restores the action's defaults,
  **Shift+D** restores every default.
- A key taken by another action is moved: the status line names the action that lost it.
- Leaving the menu applies the bindings at once and saves them to `bindings.yaml` in your user
  data folder (see [Settings](settings.md#where-the-files-are)).

The device settings at the end of the menu set the stick dead zone, pitch inversion, the stick
layout (`space`, as the original joystick, or `aircraft`), the mouse-flight range and mouse
inversion.

`bindings.yaml` can also be edited by hand; actions not mentioned keep their defaults, and the
names are those in the [controls reference](../reference/original-game/controls.md):

```yaml
keyboard:
  fire_beams: [Enter, LeftControl]
  help: [Shift+Slash, Shift+F1]
gamepad:
  fire_beams: [RightTrigger]
options:
  stick_layout: space
```

A broken file cannot lock you out: it is reported and the defaults are used. Deleting it
recreates the defaults on the next run.

## The gamepad outside the cockpit

Every screen works with a gamepad (app 0.22.73). In the pause menu **B** resumes, **X** restarts, **Y** opens the
controls and **Back** leaves; in the debrief **A** goes on and **B** leaves. In the simulator, the model
viewer and the asset browser the d-pad moves and **B** goes back.

## Joysticks

*App 0.22.97.* Plug a joystick in, before or while the game runs; it needs no driver. A joystick, a gamepad,
the keyboard and the mouse all work at the same time, and so do several joysticks.

The **Logitech Extreme 3D Pro** (and Force 3D Pro) has a profile of its own:

| Control | In a battle | On the campaign's screens |
|---|---|---|
| Stick | Nose up and down, turn | |
| Twist | Roll | |
| Throttle dial | Throttle, 0 – 100 % | |
| Trigger (1) | Fire beams | Press |
| Thumb button (2) | Fire a missile | Back |
| 3, 4 | Tractor beam, ECM | Map farther, previous control |
| 5, 6 | Next beam type, next missile type | Map closer, next control |
| 7, 8 | Power to beams, power to shields | Supply traffic, look up |
| 9, 10 | Beam charge, shield charge | |
| 11 | Shield balance | |
| 12 | Afterburner (hold) | |
| Hat forward / back | Target in sights / nearest enemy | Up / down |
| Hat right / left | Next / previous target | Right / left |

Any other joystick starts with the same buttons and hat, and with the axes it has: the twist rolls, and its
throttle lever or slider sets the throttle.

- **The throttle** follows the lever when you move it. In between, the keys and *match target speed* may change
  it. A battle starts at the lever's setting if you have used the joystick since you last pressed a gamepad button.
- **Changing it**: the Controls menu shows the options and two columns for each joystick that is plugged in, and
  none for one that is not. The green line at the bottom names what you press or move, to find out
  which button is which. *All its controls* gives the joystick its first settings back.
- **Each model keeps its own controls**, in `controllers/<vendor>-<product>.yaml` in the
  [user data folder](settings.md); the file is written when you change something. Delete it to start over.

```yaml
name: "Logitech Extreme 3D Pro"
devices: ["046d:c215"]        # USB vendor and product number
axes: {pitch: Y, turn: X, roll: Rz, throttle: -Slider}   # a minus reverses the axis
dead_zone: 0.1
labels: {Button1: Trigger}    # names shown in the menu
buttons:                      # the actions of bindings.yaml
  fire_beams: [Button1]
  cloak: [Button2+HatUp]      # hold the first, press the second
```

Axes are `X`, `Y`, `Z`, `Rx`, `Ry`, `Rz`, `Slider` and `Dial`; controls are `Button1` – `Button64`, `HatUp`,
`HatRight`, `HatDown` and `HatLeft`. What a file leaves out keeps its first setting. The hat's corners do nothing.

On Linux the joystick's `/dev/input/js*` must be readable by you. Windows is not supported yet.

## Mouse flight

Press **C** to fly with the mouse: the cursor's offset from the centre steers (cursor down
lowers the nose), the left button fires beams and the right button a missile. Press **C**
again to free the cursor.
