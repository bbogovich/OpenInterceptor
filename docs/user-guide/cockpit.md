# Cockpit and HUD

What the instruments in front of you show. In the cockpit view (F1) they sit in the cockpit's
own art or 3D dashboard; in the other views, and for a craft without a cockpit, the same
instruments are drawn as a plain **glass HUD**. Where each instrument sits is the cockpit's
choice ([Modding › Cockpits](../modding/cockpits.md)); what follows is what each one means.

## Radar scopes and shield rings

Two round scopes: the **front** scope shows what is ahead of you, the **rear** scope what is
behind (mirrored, as in a rear-view mirror). A contact's distance from the centre is its angle
off your nose (or tail): the rim is 90°. Contacts are in their side's colours, stations drawn
larger, your target boxed.

Just inside each scope's rim a **ring** shows one shield facing: the front scope the fore
shield, the rear scope the aft. Green above two thirds, amber above one third, red below,
**blinking red** when that facing is down.

## The ship status display

*App 0.15.1.* A round display with **your craft seen from above** in the middle:

- The craft is **tinted by its hull**: green when whole, turning amber, then red as it nears
  destruction.
- An **arc ahead of it** is your **fore shield**, an **arc behind it** the **aft shield**. Each
  has up to **three bands**, one for every third of that shield: three lit means more than two
  thirds left, two more than a third, one a little, none — the facing is down. The bands take
  the same green / amber / red as the shield rings and blink when the facing is down.

So you can see at a glance which side is exposed: turn the stronger facing towards the enemy,
or shift power to the weak one (the shield balance keys, see [Controls](controls.md)).

Where it is:

| Cockpit | Place |
|---|---|
| Glass HUD | Beside the gauges, where the shield needle used to be. |
| The default campaign's 3D cockpit | The third gauge bezel, right of the MFD. |
| The X-COM cockpits | The round ship display in the cockpit art. Its place was set by eye; if it sits off, press **F12** in the cockpit view to move it ([layout editor](../modding/cockpits.md#the-cockpit-layout-editor-f12)). |

## Gauges

Round needles: **speed**, **energy**, **shields** (both facings added up) and **hull**; a needle
turns red below a quarter. The default cockpit and the glass HUD show the ship status display in
place of the shield needle.

*App 0.22.81:* a cockpit may show these as its own pictures, with a speedometer in place of the
speed needle. In the default campaign's cockpit the two dials show beam power and engine power (the
speed is on the first instrument), and the round ship display shows shields outside, armour in the middle and hull inside.

## Messages

*App 0.22.138.* When somebody calls you, you hear a short burst of static and the speaker appears on the MFD for five seconds; then
the page you had returns. The words stay for **ten seconds**, and nothing removes them sooner.

*App 0.22.174, default campaign:* messages have a **screen of their own**, in the console above the window. The screen slides down when a message
comes and up again after the last one (app 0.22.175); the weapons, throttle and speed below it always show. It shows the speaker's face, the name
under it and the words, in the colour of their side. One message shows at a time, for ten seconds, or six when another waits; a long one goes
on a second page. Damaged systems are on the dashboard. The screen's glass cracks as your hull fails, and
interference crosses it, but you can always read it. In the outside views the same screen is a flat panel. In the X-COM campaign two messages can show at
once on the message display; more wait their turn.

- **Shift+M** opens the list of this mission's messages: the ten newest, newest first, each with the mission time at which it came. Long
  lines move sideways. Press the key again for the ten before those (`2/3` above the list says where you are); after the last page it closes, and
  by itself after ten seconds.
- The **colour** says who calls (app 0.22.171): the Guard and the colonies green, pirates amber, the Dominion purple, the Senate blue, the
  companies teal. The speaker on the MFD has the same colour.
- **L** shows the last message again.
- Both keys can be changed in the controls (*Message list*).

## The MFD

The multi-function display has five pages — **Target** (name, side, range, speed, its shields,
armour and hull, lock state), **Weapons** (beams, link mode, missile racks with the selected one
marked), **Status** (your shields with their balance, armour, hull, energy and the power line),
**Systems** (each fitted system: OK, on, damaged, out, destroyed) and **Nav**. The MFD key cycles
them ([controls reference](../reference/original-game/controls.md)).

*App 0.22.81:* the **Target** page can show a turning picture of the target, with a word for who
flies it.

## The top bar

*App 0.22.81.* Where a cockpit has a top bar it shows, from the left: a blinking **incoming
missile** sign (or waves while your ECM is on), the chosen missile, the chosen beam with its charge
bar, and how many guns are linked. The sign also covers the gun link while a missile homes on you.

## Power and systems

- **Power**: the beam and shield charge settings (`B-` and `S-`, A to E), what they leave for the
  engines (`E67`, per cent), then bars for the fore and aft shields.
- **Systems**: one lamp per fitted system with a three-letter label — green working, cyan
  switched on, amber damaged, red knocked out (blinking while being repaired), dark destroyed.

A cockpit that has no place for them shows them as small panels at the top right.

### Guns, shields or speed

*App 0.22.155.* One power plant feeds everything. Guns and shields take up to a third of it each, a
switched-on system its share (the invisibility screen half of all there is), and **the engines get
all that is left**, by themselves. Craft start with guns and shields at C, which leaves the engines
67 %; that is the speed in the craft's data sheet. In the default campaign:

| Guns / shields | Engines | Top speed | Acceleration |
|---|---|---|---|
| A / A | 100 % | 130 % | 150 % |
| B / B | 83 % | 115 % | 125 % |
| C / C (start) | 67 % | 100 % | 100 % |
| D / D | 50 % | 85 % | 75 % |
| E / E | 33 % | 70 % | 50 % |

At A nothing recharges: empty the guns, then run. The afterburner comes on top. Computer pilots,
your wingmen among them, fly at the same speed whatever they switch on, as in the original.

The X-COM campaign follows the original's own formula. Its four dials show, from left to right, the
power of the guns, of the shields, what those two leave for special systems, and what drives the
engines.

## The status line and messages

- **Status line**: throttle and forward speed (`THR 60%  312 m/s`), then flags such as `BURN`, `BRAKE`, `HOLD n`, `CLOAKED`, `ECM`,
  `JUMP n`. Over a planet it adds `ALT` (height above the ground) and `VS` (vertical speed). With realistic
  physics it also shows the drift (`X+45 Y-12`: sideways and vertical slide in m/s). In the default campaign's cockpit this line and
  the weapons are on the console above the window (app 0.22.174).
- **Lamps** beside it in the default campaign's cockpit (app 0.22.176), dark until they light:
    - **ECM** (green): your jammer is running.
    - **LOCK** (amber): flashing while an enemy is locking a missile on you, steady once it has the lock or a missile is on its way.
    - **BURN** (red): the afterburner is on. It flickers when the energy for it runs out.
- **The boxes at both ends** (app 0.22.176):
    - **MSL**, left: a dim missile that blinks brightly while one is on its way to you.
    - **The guns**, right: an arrow for each gun. Lit arrows fire with the next shot: all linked guns, or with the link off the one whose turn it is. A
      gun that is shot away is dim, and all are dim while you cannot fire, for example with the tractor beam on.
- **Message line**: the newest message, for a few seconds.
- In a battle, a **comms panel** at the top left shows who is speaking on the radio (app 0.13.1).

## Targeting

In the forward views: a reticle; brackets around the target; its name and range; a **lead
circle** where to aim beams; a ring that fills while a missile locks, then a red diamond and
`LOCK` (since app 0.22.81 the default and X-COM cockpits draw a solid ring with eight small triangles
that light up as the lock builds); an arrow at the edge when the target is off screen; a blue diamond on a nav point. A small
circle with three ticks is the **flight-path marker**: where you are actually moving. Over a
planet an artificial horizon with a pitch ladder is drawn ahead.

### A marked craft

*App 0.22.99.* On an escort mission, target the craft you guard and press **K** (LB + LT on a gamepad): it is now
**marked**, and stays so while you target others.

- On the radar scopes a marked craft has violet **cross-hairs**; your target has a white box. One craft can have both.
- What a mission turns on (a grappler, a courier, an outpost) has a pulsing **ring** in its own colour, red for an enemy (app 0.22.114).
  Not every mission has such a target.
- In the forward views it has cross-hairs with its **distance**. Off screen, a small hollow arrow points to it, also with
  the distance.
- It shows at any range, so you can always find your way back. A marked enemy shows only while it is on your radar.
- **Shift+K** makes it your target again. **K** on the marked craft, or with no target, takes the mark off; **K** on
  another craft moves it there.
- The message line says when the marked craft is destroyed or jumps away.

A joystick's profile leaves both without a button; give them one in the Controls menu.

## When you are hit

*App 0.22.157.* A hit throws the view about, puts static on the screens and makes the needles jump. The edge of the window lights
up on the side it came from: **blue** when the shields took it, **red** when it went through to the armour or hull.

As the hull gives way the instruments of the default campaign's cockpit break. The centre screen cracks first, below three quarters
of the hull. Below half, some of them go dark for good, and below an eighth none is left. The message line, the weapons at the top and
the sight always work. The instruments work again once the craft has been repaired.
