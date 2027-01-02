# Campaign

A campaign with a strategy layer is played on the **strategy screen**: a star map with your
bases and the enemy's raids, a clock, and panels for research, building, buying, making,
craft and pilots (app 0.7.1 – 0.9.0), and — in the default campaign — a **supply chain** of
mines, factories and research stations (app 0.9.0). When your craft meet a raid you fly the
battle; the debrief brings you back to the map. The default campaign, *Perils of the Void*, has
one; so does the `interceptor` campaign since app 0.8.0, built from your own copy's data (not
yet play-tested, and without the supply chain, which the original does not have).

Since app 0.10.0 each campaign also has a **story** ([below](#the-story)): chapters or
messages that arrive as you play, choices to make, missions offered to you, a rival building
something you must stop, factions whose standing with you changes, and endings — victory or
defeat.

Since app 0.16.0 the screen is played with the **mouse**: a map you zoom and drag, a panel for
whatever you click on with its actions as buttons, lists that scroll with a button for every
order, and prompts with buttons. The keys still work. It is drawn in the campaign's **skin** —
the default campaign's art-deco navy and gold, `interceptor`'s green on steel (app 0.11.1) — and
fills the window. Since app 0.11.0 – 0.13.0 the campaign has **music**, chapter **title cards**,
**films** and **cutscenes** ([Films, cutscenes and music](#films-cutscenes-and-music)).

## Starting

- Since app 0.14.0 the game opens on the campaign's **main menu**: **Continue** (when there is a
  save), **New campaign** and, since app 0.16.14, **Load game** when one of your save slots holds
  a game ([Getting started › The main menu](getting-started.md#the-main-menu), [Saves](#saves)).
  The testbed launcher (*Battles & tools*) still lists **Campaign: continue** and
  **Campaign: new game** first.
- *New game* starts at the launcher's difficulty level. If the campaign has an introduction it
  plays first: the default campaign's opening cutscene, or `interceptor`'s opening film from your
  data (app 0.13.0). Esc, Enter, a click or the gamepad's Start, A or B skips it. *Continue*
  loads the campaign's automatic save; with no save, the launcher shows the error.
- From the command line: `openinterceptor --no-original --strategy` opens a new default campaign
  directly ([Getting started](getting-started.md#run)); add `--chapter 6` to start at chapter 6
  ([Testbed tools](#testbed-cheats-and-tools)).

## The screen

A campaign may have its own **screen set** — several screens in the style of its original, linked
by buttons (app 0.17.0). The `interceptor` campaign opens on its Command and Strategic Display with
a round star map, a minimap and the time, day, date and funds readouts; its screen buttons open
the Bases, Equip Ships, Reports, Research, Purchase and UFOpedia screens, each with a back button,
and the holes of the time dial set the clock (app 0.17.1, a first pass: the buttons are drawn by
the art and outlined under the mouse). **Ctrl+T** switches to the single testbed screen described
below and back. `--screen <id>` with `--strategy` opens one screen of the set directly
(`--strategy --screen research`).

Since app 0.22.55 the default campaign has a set of its own: the inside of the Guard's rocketship.
It opens on the **Bridge**, with the star map in the great porthole, the contacts and signals beside
it, and the clock's five buttons (*Hold* stops it). The nine buttons along the foot are on every
screen; the red knob at the top right goes back.

| Button | What is done there |
|---|---|
| **Bridge** | Watch the map, run the clock, send craft after contacts. |
| **Bases** | See the base in 3D, build and dismantle modules, read its status and monthly costs, start a new base. |
| **Hangar** | Choose a craft, fit its sockets with weapons, armour and shields, assign its rocketeer. |
| **Market** | Buy and sell with an order form, send goods between your bases and facilities, buy supply ships, hire and manage rocketeers. |
| **Works** | Order equipment and craft to be made; see the work under way. |
| **Lab** | Choose research topics. |
| **Supply** | Convoys, contacts and signals. |
| **Archive** | Everything known so far, by heading. |
| **Reports** | Income, finance, the Dominion's and the Guard's activity, the rocketeers' record, [relations](#relations). |

In the hangar a ship can be given a name and its fit saved under one, to be put on other ships of its
class (`interceptor`: the keyboard, the disk and the round button beside it; `default`: *Rename* on the hangar's Weapons, Armour and Fits tabs, *Save* on Fits).
Bases and pilots can be renamed too, and a base dismantled, on their screens (app 0.22.61). A new ship takes the lowest number
free in its class, a lost ship's for one (app 0.22.100).

Ordering an interception or an attack opens a list of the base's craft: click the ones to send, then
launch (app 0.22.57). Click a squadron on the map twice to call it home or give it another target.

In both campaigns a **briefing** opens before a battle (app 0.22.53): who will be there and what is
at stake, with a button to launch and one to call it off. A **debriefing** follows the battle.

The testbed screen:

```text
┌ 2084-03-14   Funds 2,140,000   Score 310     [<] Gatehouse [>]     [||][1h][6h][1d][5d][Save][Menu] ┐
┌──────────────────────────────────────────┐ ┌ Bases │ Research │ Build │ Market │ Factory ┐
│        ·Ajax ───────── ·Vesta Reach       │ │ Hangar│ Contacts │ Supply│ Archive│ Messages│
│       /            ▲ Saucer raid          │ ┌ Mercury Gate ──────────────────────────────┐
│  ■Mercury Gate  ◆                         │ │ yellow dwarf star. Gatehouse: 3 modules;   │
│                     ● convoy              │ │ researching Heat rays.                     │
│                                           │ │ [Survey]                                   │
│                                           │ └────────────────────────────────────────────┘
│                                           │ ┌ Market ────────────────────────────────────┐
│                                           │ │ Heat ray - 120,000 (have 2)                │
│ square: base  red: hostile  gold: convoy …│ │ Rocket rack - 45,000 (have 0)          ▮   │
└───────────────────────────────────────────┘ │ ─────────────────────────────────────────  │
                                              │ Heat ray - 120,000 (have 2)                │
                                              │ [Buy 1] [Buy 5] [Sell 1]                   │
                                              └────────────────────────────────────────────┘
```

Five parts (a mod may move them: [Screen layouts](../modding/screens.md)):

- **Top bar.** The date, your funds and the campaign score. In the middle the **current base**
  between `<` and `>` buttons: orders apply to it. On the right the clock — `||` pause, then
  `1h`, `6h`, `1d` and `5d` (campaign time per real second; the running speed is outlined; a
  campaign may set its own speeds: the `interceptor` campaign has the original's six, `5s` to `1d`,
  and no pause) —
  then **Save** and **Menu** (save and go to the main menu).
- **Map** (left). Star systems (hidden ones appear when your sensors reach them), lanes, your
  bases (squares) with their sensor ranges, enemy contacts once detected (red, with their way
  ahead), and your craft in flight. With a supply chain also your **facilities** (a diamond beside
  the system, grey while building, orange when working; since app 0.20.0 a building one has a
  row of small **stage pips** under it, one per construction stage, the stages reached filled),
  **supply convoys** (gold dots) and
  **survey ships** (sky-blue rings). A legend runs along the bottom.
  - **Wheel**: zoom in and out about the mouse pointer — the point under it stays put.
  - **Trackpad** (macOS, since app 0.22.92), with the pointer over the map: **two fingers** move
    the map, a **pinch** zooms. On Linux two fingers still count as the wheel.
  - **Right or middle drag**: pan.
  - A caption too long for its button is cut at the edges; hold the pointer on it and it runs along.
  - **Hover**: the name of what is under the pointer.
  - **Click**: select the nearest system, contact, convoy, survey ship or craft in flight
    (moving things win when they are as close as a system). Clicking a system with one of your
    bases also makes that base current.
- **Info panel** (right, top). What you selected, its details and its **actions as buttons**:
  - a system without a base: *Build <base type> (<cost>)*; with logistics, *Survey* and
    *Build <facility> (<cost>)* for each facility allowed there;
  - a system with a base that is not current: *Make <base> current*;
  - a contact: where it is heading, how many craft are ready at the current base, and
    **Intercept**;
  - up to six buttons (app 0.16.1); a system where more could be built shows the first six;
  - a convoy, a survey ship or a craft: what it is doing.

  With nothing selected it says how to use the map.
- **List buttons**: eleven buttons that open a list in the panel below (twelve with the testbed's
  *Debug* list); the open one is outlined.
- **Panel** (right, bottom). The open list ([The lists](#the-lists)). Rows that are too long end
  in `...`; the **selected row is shown in full** under the list, with **its actions as
  buttons**. Click a row to select it; **double-click** to do its first action. The wheel, the
  scroll bar or Up/Down scroll the list. Grey rows are information only. Buttons that cannot be
  undone — **Dismantle**, **Dismantle base**, **Dismiss** and **Cancel** — work only as
  buttons: Enter and a double click never do them (app 0.16.10 – 0.16.11, 0.19.0).

Every order answers in a short yellow line at the bottom of the map: *Done.*, or why not (not
enough money, not yet researched, the limit for that kind of module, a base type that cannot be
built in that system, no room in store, no free pilot, …).

## Prompts

When something needs you, the clock **stops by itself** and a **prompt** opens in the middle of
the screen with buttons; nothing else can be clicked until you answer.

| Prompt | Buttons |
|---|---|
| **Report** — a building or base finished, research complete, a contact detected, a raid struck or driven off by your defences, the monthly report and its rating, a facility completed or lost, a survey's findings, a story message, a stance changed (also by a mission you flew, as soon as the map is back — app 0.16.2), new research possible, a delivery lost, a game loaded from another version of a pack | **OK** (or Enter / Esc) |
| **Interception** — your craft reached a contact | **Fly the battle**, **Auto-resolve** (app 0.16.12), **Break off** (Enter / Esc) |
| **Ambush** — enemies fall on your craft between the stars (app 0.22.137) | **Fly the battle** (Enter), **Auto-resolve** |
| **Convoy ambushed** | **Fly the escort**, **Let it fight** (Enter / Esc) |
| **Construction under attack** — a facility being built is struck (app 0.16.4) | **Fly the defence**, **Let it be** (Enter / Esc) |
| **Survey ship attacked** — a survey ship is under attack at its survey site (app 0.20.0) | **Fly the escort**, **Let it be** (Enter / Esc) |
| **Game** — Esc on the first campaign screen (app 0.22.83) | **Save game**, **Load game**, **Main menu**, **Continue** (Esc) |
| **Save game** — the game menu's or the testbed layout's *Save* | **Slot 1** – **Slot 9**, **Cancel**; a slot in use asks before it is written over |
| **A decision** — a story choice | One button per option (or the keys 1 – 5) |
| **Mission offered** | **Fly it**, **Decline** (Enter / Esc) |
| **Title card** — a chapter opens | **Continue** (its button, Enter or Esc) |
| The **ending screen** — the end (app 0.16.14; [The story](#the-story)) | **Credits**, **Main menu** (Enter / Esc: the main menu; both save first) |

## Keys

The mouse does everything, and since app 0.22.65 so do the keyboard and a gamepad: on the campaign's
own screens they move a bright frame, the *focus*, from control to control.
All of these can be changed in the [controls menu](controls.md#rebinding), under *Campaign
screens* (app 0.22.76). A key may have one meaning there and another in battle. While a name is
typed the standard keys apply. The sticks are fixed.

| Keyboard | Gamepad | Does |
|---|---|---|
| Arrows | D-pad, left stick | Move the focus. The first press only shows it. In a list it selects the row it comes to, and at the edge of a long list the list scrolls. On the map it goes from star to star |
| Tab / Shift+Tab | RB / LB | The next / previous control; a list or the map counts as one |
| Enter | A | Press the control, held as long as the key is. On a list's row: do its first action, as a double click does |
| Esc | B, Back | Close the prompt, dialog or screen. On the first screen Esc and Back open the game menu (app 0.22.83); B does nothing |
| Shift + arrows | Right stick | Move the map, or turn a 3D view that has the focus |
| Page Up / Page Down | RT / LT | Map closer / away (the cursor or the focus is on the map) |
| V | Y | Supply traffic: show or hide the supply ships' routes, with the time to each arrival. The default campaign's bridge has a button for it. |
| I | X | Look it up: open the encyclopaedia at the item, craft or module in the frame, as a right click does (app 0.22.96) |

Moving the mouse hides the frame; the next key shows it where it was. These keys cannot be rebound yet.
A name can only be typed on a keyboard. The other keys:

| Key | Does |
|---|---|
| Space | Pause, or resume at 1 day a second (`interceptor`: 5 seconds or 30 minutes a second) |
| 1 – 4 | Clock speed: 1 hour, 6 hours, 1 day or 5 days a second (`interceptor`: 1 – 5, from 1 minute to 1 day a second) |
| Tab, Up / Down, Enter, Left / Right | On the testbed screen (Ctrl+T) only: the next list, choose a row, do its first action, change the current base |
| 1 – 5 | While a choice is offered: pick that option |
| Enter / Esc | In a prompt: the first / the last button |
| F5 | Save (the automatic save) |
| F10 | The game menu: save to a slot, load, main menu (app 0.22.90) |
| Ctrl+M, Ctrl+K, Ctrl+B, Ctrl+J | Testbed cheats ([below](#testbed-cheats-and-tools)) |
| Ctrl+D | Show or hide the testbed's *Debug* list (app 0.16.13) |
| Ctrl+T | Switch between the campaign's screen set and the testbed screen (app 0.17.0) |
| Esc | Save and leave to the main menu |

Since app 0.16.0 there are no hidden keys: selling (formerly **S**) and fitting (formerly **F**)
are the *Sell 1* and *Fit best* buttons.

## Looking things up

Right-click an item, craft or module to read its page in the UFOpaedia (the *Archive* in the default campaign):
in the shop and the workshop, among a base's modules and the modules to build, and on a craft's fitted equipment and
what could go there. Closing the page brings you back. What you have not learned about yet has no page.
(App 0.22.96.)

In the default campaign the Archive is sorted by who a thing belongs to (app 0.22.168): craft, weapons and technology of
the Guard and of the Dominion, pirate craft, visitors, commercial craft, and then the powers, papers and prisoners' stories.
The page of a craft, gun, rocket, shield, plating or motor begins with its figures, so that two of them can be compared.

### Will the plant feed the guns?

*App 0.22.168, default campaign.* Below the list on the hangar's **WEAPONS** and **SYSTEMS** tabs is the craft's power
report. It changes with everything that you fit:

| First line | All guns fire from a full battery for |
|---|---|
| **AMPLE** | 6 seconds or longer |
| **ENOUGH FOR SHORT BURSTS** | 3 to 6 seconds |
| **OVERTAXED** | less than 3 seconds |

The lines below say what the plant makes each second, what each kind of gun takes, and what the shields, a switched-on
system and the engines need. All of them are for the power settings with which a battle starts.

The **nerve ray** has a price that no plant can pay: each shot slows your craft's turning by 8%, up to half, and it
takes two seconds without firing to recover from the worst. Fire in short bursts and turn in between.

### What is being built

On the bases screen, a module under construction is a blue wire frame that turns solid from the top down as the work goes
on. A new base does the same, with the modules that come with it (app 0.22.168, default campaign).

## The lists

| List | Rows | Buttons on the selected row |
|---|---|---|
| **Bases** | Each base: system, modules (and how many are building), what it researches. With a system selected that has no base: *Build a &lt;type&gt; at &lt;system&gt;* with its cost | *Select* (make it current); *Build* |
| **Research** | What the current base researches; every topic that can be researched now, with progress and size; the topics known | *Research* |
| **Build** | Modules the current base can build, with cost and build time; then its modules and their state (building, days left / working / since app 0.19.0 *wrecked (repair &lt;cost&gt;)*); with more than one base, *&lt;base&gt;: the whole base*; *Store: n of m used* (a base type with a store limit) and *Quarters: room for n pilots* (app 0.16.10) | *Build*; on a module **Dismantle** (half its cost back; a wreck brings nothing); on a wreck **Repair** (half its cost and build time, app 0.19.0); on the whole-base row **Dismantle base** (app 0.19.0: half the hub's and modules' cost back, craft and stock moved to your other bases) |
| **Market** | Items and hulls on sale, with prices and what you have | *Buy 1*, *Buy 5* (delivered to the current base after the delivery time), *Sell 1* (items, from the current base's store) |
| **Factory** | The current base's production rate; what it can make, with [what it costs](#what-making-a-thing-costs) and how long it takes; its queue | *Make 1*, *Make 5*; on a queued job **Move up** (not the first) and **Cancel** (app 0.16.11) |
| **Hangar** | Every craft with its base, pilot (and *away* when out) and fit (*standard fit* or the items fitted); then your pilots with rank, kills, missions, state and *training*; then recruits with their stats and the fee | On a craft: *Assign pilot* (the next free, ready pilot), *Fit best* (the best equipment in its base's store). On a pilot (app 0.16.7): **Train** / **Stop training**, **Dismiss**. On a recruit: *Hire* (refused when your quarters are full) |
| **Contacts** | Detected enemy flights and where they head | *Intercept*: send the current base's craft that are at home and have a ready pilot |
| **Supply** | With a system selected: *Survey* it, and *Build* each kind of facility there (with the cost, and why not when it is not allowed). Then your facilities and what they hold or how long they take to build (since app 0.20.0 with the construction stage); on a working research station, the topics it can research; the current base's store of components; how many orders, convoys and survey ships are under way ([Supply](#supply)) | *Survey*; *Build*; *Start* (research at a station) |
| **Archive** | The rival's plans you know of, with how far each is built; every faction's stance and standing with you; the rival's aggression and the battles you have won; the encyclopaedia entries unlocked so far (app 0.10.0) | — |
| **Reports** | Your funds, score (and this month's), bases, craft and living pilots; then every monthly report, newest first, with its rating (app 0.16.8) | — |
| **Messages** | The log, newest first, with dates | — |
| **Debug** (testbed, Ctrl+D) | Each story arc's step; every story event, how often it has fired and whether its condition holds now (app 0.16.13) | **Fire now** |

**Fit best** fills every slot of the craft's hull with the best item of that kind in its base's
store — beams, missile racks and, since app 0.15.0, **shields and armour**. In battle the craft
flies with the strongest shield fitted and all its armour plates added up, in place of its hull's
standard protection (*standard fit* means the hull's own). In the default campaign every hull has
a shield and an armour slot, and you start with three deflector screens and three steel platings
in store; research *Force fields* and *Saucer alloys* for better ones (app 0.16.1).

**Training** (app 0.16.7): a pilot in training improves every stat a little each day (in the
default campaign 0.4 points, up to the stat's best) and costs money each day (400) until you
press *Stop training*. **Dismiss** removes a pilot from the roster for good. **Quarters**: you
can keep only as many pilots as your bases house. Since app 0.22.135 every Guard base comes with a *Crew quarters* module and a
*Supply depot*, the Gatehouse too: room for twelve pilots (six in the module, six bunks in the hub) and for 270 of stores
(150 in the depot, 120 in the hub). A campaign saved before is given both once, when it is loaded. **Defence**: each *Ray
battery* gives a base a 15 % chance of driving off a raid that reaches it unopposed (two: 28 %).

## Interceptions and battles

1. A raid is detected: the clock stops with *Contact: <raid>, heading for <base>*.
2. Click the contact on the map and press **Intercept** in the info panel — or select it in the
   Contacts list and press *Intercept*. Your ready craft fly to it on the map — along the lanes
   to the system nearest it, then straight to it (app 0.7.3). Raiders, too, come in along the
   lanes, and the map draws each one's way ahead.
3. When they reach it, the clock stops and the **Interception** prompt asks: **Fly the battle**,
   **Auto-resolve** (app 0.16.12), or **Break off** (the contact flies on). *Auto-resolve* rolls
   the result at once from the strength of your craft there against the raid's — more and
   better hulls give better odds — and reports *Auto-resolved (NN% odds): WIN* or *LOSE*; the
   result counts like a flown battle's (a win shares the raid's kills among your pilots there), but your
   craft and pilots come back unharmed even from a loss.
4. The battle is the raid's mission, with the first craft's hull as your ship and its fitted
   weapons, shields and armour (app 0.7.2, 0.15.0). Fly it as usual. When the result is decided the battle runs on until the
   debrief ([Debrief](getting-started.md#after-a-battle-the-debrief)); at the debrief, **Enter** or
   **Esc** returns to the map. Leaving from the pause menu (L or Q)
   counts as a retreat.
5. Back on the map, a report gives the result and the kills. The outcome's score and money
   apply; each pilot gains their own kills and experience (since app 0.22.154; before, the leader got them all); if you were shot down, the craft is lost and
   its pilot ejected injured — or was killed. A prize you towed home with the tractor beam is
   kept when the mission's outcome says so, and can then be researched (app 0.16.3). With the
   `interceptor` campaign's music a short sting plays as the map returns — upbeat after a win,
   darker otherwise (app 0.16.2).

In the default campaign raiders with a target mostly get past craft sent to meet them: see [The chase](#the-chase).

A raid you do not stop strikes its target: a base loses its newest finished module, and the
score drops.

## The star map and its boxes

Since app 0.22.81, on the campaign's own screens:

- A picture of the sky lies behind the stars and slides less than they do.
- Lines on the map say what the chosen object is, its class and its owner. In the default campaign they
  stand on a plate at the map's upper left instead (app 0.22.98), so the only names among the stars are
  of what you point at.
- Drag on the minimap (default campaign: at the map's upper right, app 0.22.98) to move the view. It shows stars as points and marks the view with
  cross-hairs. The enemy's squadrons are red.
- The ball below the map moves the view. Press it off its middle: it rolls that way, faster
  the farther out.
- Turn the wheel in over a star (in X-COM: pick the closest level) to see its **system**: planets and
  asteroid belts going round it, the outpost and its platforms, and whoever is there. A system with
  your base shows the base and rings for distance. Turn the wheel out to return.

The questions about the map stand in boxes **beside** it, so the map stays in sight:

| Box | When | Buttons (engine's words; a campaign has its own) |
|---|---|---|
| **Alert** | A craft is sighted | Launch mission, Centre on it, OK (slowest), Ignore |
| **Squadron orders** | You click a squadron twice | Its orders, and Close |
| **Squadron orders** | A squadron reaches its target | Attack, Let them fight it out, Select new destination, Return to base; or Attack, Let them fight it out, Break off when it can take no orders. Esc does nothing here. |
| **Object information** | You open the menu of an object | What can be done with it, and Close |
| **Build new base** | While you choose a site | Cancel; the box shows the price and your funds |

While you choose a site, a disc round each base shows where a new one may be built. Bases still stand
in star systems only.
Click a star in the disc: the game asks whether to build there, with the price and the days it takes
(since app 0.22.153). The stars that can take a base now have a green ring (since app 0.22.154). In *Perils of the
Void* a star must be in the radar range of one of your bases or probes, have no base yet, and be reached by a
charted lane. A better radar at a base, or a probe sent to a star, opens more of them. Click any other star and the box says exactly why it will not do, and
stays open for another try.

## Trading, crew and fitting

Since app 0.22.81 the lists group their products under headings. In X-COM rows have arrows for the
number and boxes to tick, and fact boxes, photographs and bars for a pilot's stats stand beside
them. Equip Ships shows each hard point at its own place on the ship, with a line saying what is in
it and what a click would fit. Sale prices in X-COM are now in dollars, as in the original.

On the Bases screen a chosen module shows its price and build time, and X-COM shows your funds in a
box.

*App 0.22.117, X-COM.* A new ship's price covers what it comes fitted with, and ships can be sold for 80 % of their
worth. Goods that find no room in the store are sent back for their price. The game asks before it places an order,
sells, dismisses a pilot, or lets a laboratory drop a topic, whose progress is lost.

## Research

Since app 0.22.81 the research screen shows **one topic** at a time: its model or picture, its
status, size, what is done and the time left.

- **PREV** and **NEXT** step through the topics open to you.
- **RESEARCH** gives the topic to the current base.
- The list shows your bases and what each works on. Click a row to make that base current. A lamp
  blinks beside each base. The small button stops its work.
- Below are the base's laboratories (X-COM: downlinks), with what each does. The arrows scroll them.
  The turning picture at the side turns red while one is wrecked.

*App 0.22.137.* A topic's text says what the **question** is. The **answer** is written when the work is done, and is then in the
Archive. Some things lie on the bench before anybody can make sense of them: they are listed as **Not understood yet**, and the
text says which kind of research has to come first.

In the default campaign, better guns and shields take a long time, and what comes out of a saucer longer still:

- *Saucer screens* need *Force fields* first. *Dominion ray guns* and *Disintegrators* need *Ion rays*.
- The saucer from the old training films can be studied once the first chapter is won, with or without prisoners.

### Prisoners

*App 0.22.125, default campaign.* Enemy craft that end a won battle disabled, with broken engines or having given up are captured. Every gun,
missile, shield generator, engine and power cell aboard that has more than half its strength left goes to your store, and the pilot to
the cells. The debriefing lists them all.

#### Bringing them home

*App 0.22.166, default campaign.* Somebody has to fetch a disabled craft. After a battle you win, you get one craft, plus one for every rocket in
your squadron with a working tractor beam, plus one for every Guard grappler that is left. The most valuable come first. What a mission
told you to stop or take is always yours, and does not count.

**When your base is attacked** and you win, the base brings in every craft that drifts, and none of them blows up
(app 0.22.169). You need no grapplers for that.

The **Guard grappler** ($600,000, on the market under *Rockets*, or from your workshops) brings its own crew and needs a hangar bay. Up to three
go along with a squadron; choose them in the launch dialog. They wait outside. When an enemy drifts helpless, one comes in by the jump
point you came by, takes it in tow and jumps out with it. Each fetches one craft and flies home. They are unarmed: a grappler that is shot down is
lost.

A craft whose engines were **shot to pieces** (ENGINE OUT) blows up one time in four when somebody tries to fetch it. Magnet rays
do no such harm. A craft your mission is about never does.

*App 0.22.137:*

1. Prisoners need cells: build a **Brig** (six cells). The prisoner of a base without a free cell does not live to be questioned, and
   the debriefing says so in one line.
2. The first prisoner opens the topic *Mind scanner*. It unlocks a station module of that name.
3. **Without the scanner** you can only talk to them. It takes the laboratories' time, and what they tell you is of no use
   to anybody, though it may be worth reading.
4. **With the topic known**, prisoners are questioned in a room of their own, beside whatever the laboratories do. The line
   *Interrogation* on the research screen shows who sits there.
5. **With a scanner built**, *Question a Dominion pilot* (or officer, or Black Comet pilot) appears among the topics while you hold one.
6. Each questioning takes one prisoner and gives one answer: a hint, notes for a topic, the course of a Dominion flight, or a piece of
   their story. Longer answers are kept in the Archive under *What prisoners say*.

Captured nerve rays (called paralyzer rays before app 0.22.168), death rays and saucer screens can be fitted once *Dominion ray guns* and *Saucer screens* are
researched. Nobody can make more of them.

## The scientists

*App 0.22.126, default campaign.* The **Interstellar Science Consortium** belongs to neither the Guard nor the companies. Its stations are not on your
map until a probe or a survey ship has looked at their star, or until they call for help.

- Its research ship travels from station to station with up to three freighters, and ore and parts are brought to it. Raiders go for all of them.
- Pirates want the research ship and its freighters whole (app 0.22.127). Three shuttles, each with two more behind it, try to dock. A ship they have
  boarded turns and runs for a jump point: shoot at it until it stops, then hold your fire, and a Guard shuttle wins it back. After that they shoot to
  destroy it. The battle goes on until the last of the ships has left. You win if the research ship gets away in its own hands; freighters earn more.
- Attacks on a station differ. Shuttles come for its **people**, guns for the **station**, grapplers for the **cargo**; a carrier brings all of them.
- **Big guns** (app 0.22.140): stations, bases and big ships have guns that hit harder and reach farther than a fighter's. A Dominion carrier
  has four batteries for fighters alone. Take wingmen, keep moving, and shoot the batteries off the side you attack from.
- Help, and there may be a reward: usually money, sometimes a page for the Archive, now and then a finished research topic.
- Nobody comes: one attack in ten destroys the station, and the Consortium takes 20 days to rebuild it. A station that is boarded three times goes over
  to the Dominion and shoots at you. Win it back by silencing its guns without destroying it: a Guard shuttle then docks and takes it over. There
  are three shuttles, and saucers keep coming until one has docked. After five minutes a research ship and two freighters pass through and run into
  pirates. Helping them is not needed to win, but each part pays (app 0.22.127).

Most of them are out of your first rockets' reach. New bases bring them into it.

**Diplomatic envoys** (app 0.22.128). Once the Dominion is back, the Senate now and then asks for an escort. Its courier, a small capital ship with one
poor gun, flies to within five kilometres of a science station, a research ship or a company's works or mine, and sends a shuttle across. The shuttle stays
three to five minutes and must get back into the courier's hangar; then the courier leaves by the nearest jump point. Saucers or pirates try to stop
it (more of them since app 0.22.131): two at a time for the courier, three times, from 40 seconds on; and for the shuttle one lot after another, on its
way over, while it is docked, and on its way home, the next half a minute after the last is beaten. Now and then a loner goes for the host, and one time in four pairs do.
The shuttle flies at half speed, so stay with it. After the talks all of them want the courier. If the first shuttle is lost a second one flies. The Senate pays for a success, and more if both
its rockets survive. No two of these battles need be alike.

**Objectives.** A briefing lists the primary objective, which decides the battle, then secondary ones, which are worth something, and tertiary ones from
Guard Intelligence, which open optional research. Some are not told beforehand. The debriefing says which you met.

**The opening.** The Dominion is not seen until chapter 1 is won: before that you only meet pirates. If you lose chapter 1 it comes round again. A
*strike force* on the map has a capital ship in it.

## Relations

REPORTS, **RELATIONS** (app 0.22.152) shows what the others think of the Guard, as a reputation from
0 to 100 % (50 % is neutral). **FACTIONS** and **COMPANIES** switch between the two groups.

- The graph shows up to the last twelve months, one coloured line each. Dashed lines mark 10 % and
  80 %.
- The list gives each one's reputation, stance and change since a month ago. Click a row to bring
  its line forward.
- The arrows beside *TO DATE* look back: the graph ends with the month named, and the list gives
  its figures.
- A company that has gone over to the enemy is marked *with the enemy*. A faction you have not heard of yet is not
  listed.

A campaign saved before this version has a record from the day you load it.

## Reports, news and advice

Since app 0.22.81 the campaign reports in boxes, one after another:

- **Weekly**: your score, a piece of advice or, every third week, a news article, and in the default
  campaign the missions flown.
- **Monthly**: the score, what each outpost's owner paid, costs, outposts founded or given up, and a
  rating.
- **Modules on-line** and **research complete**.

Each box has two buttons: one keeps the clock going as it was, the other slows it. Long reports
scroll.

## Briefing and debriefing

Since app 0.22.81 the briefing draws every ship in its place and types a caption for each. Click a
ship to read about its pilot and equipment. **Launch** flies; the other button calls it off.

The debriefing is a table: what was destroyed, captured, lost and brought home, with the number and
points of each. Under it are the pilots' fates, the result and score, the time and a rating. The
story of the battle is written below. The arrows and the wheel scroll. The points are added to your
score.

## Probes

Since app 0.22.79. A probe watches a part of the map where you have no base. Press the probe button on the map screen
(*Send probe* on the default campaign's bridge), choose a kind, and click where it should go; or click a star twice
and send one from its menu. It lasts some weeks. Do not send one close to a black hole: it is pulled in.
In X-COM the base needs a working Probe Launch module; the first base has one, and three sensor probes.

Since app 0.22.108, default campaign: only 12 probes can be out at once. To watch somewhere else, select a probe on the map
and press *Retire* on the plate at the upper left (or click the probe twice and choose it in the box). After you confirm, the
probe destroys itself, and you can send another. You do not get the old one back.

Probes fly straight to where you send them. Everything else keeps to the lanes between the stars: the Archive explains why, under
*Marvels > Hyperspace lanes*, open from the start (app 0.22.108).

The button beside it starts a mission the other way round: choose the craft first, then click the target.

A second click on a star opens its menu. Your own base's star has *Open …* there, which goes to the Bases screen.

## Patrols and fuel

Since app 0.22.80. After choosing the craft, click an empty part of the map (or a star) instead of a target, and they
patrol there. Craft that are out see what comes near them, so a patrol watches space your bases cannot.

Craft fly for a limited time: 24 hours in X-COM (36 or 48 with better engines), 18 in the default campaign. Then they
come home on their own, slower. Click a squadron twice for its orders: it shows the fuel left, and you can send it home,
to another target, or have it patrol where it is. In X-COM its base needs a working Communications module for that.

**How far a rocket reaches** (app 0.22.115, default campaign). Fuel has to last for the way out and home. A rocket's own motor
burns for **18 hours** in all; the box of a squadron shows what is left. An order that takes longer is refused, with the hours
it would need. Better engines fit the engine socket on the hangar's *Systems* tab: the **cosmium motor** has fuel for 26 hours
(research *Cosmium motors*), the **hum drive** for 38 (*Saucer propulsion*). A new base also brings the far stars into reach.

## Finding the lanes

*App 0.22.115, default campaign.* At the start you know only the lanes round your base and round the companies' works. The
others are not on the map, and your craft, convoys and survey ships cannot take them. To find them, send a **probe** to a star:
halfway through its life it has charted one of the lanes there (since app 0.22.120; before, all of them). A **survey ship** finds every lane of the star it
surveys. Click the probe to see how long that will take. Raiders know all the
lanes, so they may come from where you see none: such a craft is on the map while your radar sees it, but you must guess where it is going. A saved game from an earlier version knows the lanes it needs to reach what
you already have.

### Who flies there

*App 0.22.120, default campaign.* Freighters and convoys are small arrows on their lane, in the colour of whoever runs them: green yours, orange
Belt Mining, pink Vulcan Armaments, light blue Meridian Stores, violet Faraday Labs, pale yellow the Earth Line. Click one to see what it carries and where
to. Your own squadrons are a small blue rocket in a ring, pointing where they fly (app 0.22.121). Ore runs from the mines to the works all the time. What you order from Earth comes through **Gateway Station**, at the western edge, and flies
the lanes from there. The icons beside a star show what is there: a star in a ring for your base, a dome for a colony, a saw-toothed roof for
a works, a pick for a mine.

### Stars without lanes

*App 0.22.116, default campaign.* Interceptors keep to the lanes all the way: they meet raiders on the lane or at a star, and do not cut across.
Since app 0.22.146 they also fly home by the lanes after a battle; before, they went straight across open space.
Some stars have no lane at all. You can see them and send probes there, but no ordinary rocket gets to them.

The Dominion has places and lanes of its own that are on nobody's chart. Its craft are **not shown while they fly
there**: they drop off the map and turn up again at a star you know.

One engine needs no lanes, the **cosmium-115 drive**, and only with it can you reach the Eclipse Engine. To build it:

1. Capture a visitor's triangle and wedge, destroy a sphere in a battle you win (it leaves a *heavy grain*), and research each, and the visitors'
   engine. (Before app 0.22.147 the sphere had to be captured, which nobody could do.)
2. Research all other engines and rockets.
3. Take the science vessel in chapter 11. The cosmium-115 aboard is enough for **four** drives.
4. Research *The lane-free drive*, and make the drives at a workshop.

Every craft of a squadron needs the drive to leave the lanes. If a rocket is lost with one, a cargo pod with metal for
another turns up in an asteroid belt after a while.

## Production priorities

Since app 0.22.80. The jobs in a production queue are worked on together. Each shows its level and its share of the
workers; *Priority* on a job changes the level, *Move up* its place. Urgent asks for everyone, but the
queue is served from the top: a job far down gets only what those above it leave.

### What making a thing costs

*App 0.22.100, default campaign.* The Works screen shows for each product what it costs to make and how long one takes at
this base's workshops. Select a row for the full account: the money, and each material or component with the amount
the base has.

- **Craft**, the rescue transport too, need components *and* money for labour.
- **Probes** come off an automatic line: a little iron and cosmium, no money. You start with enough for a few; then a
  mining facility must bring more. Salvaged cosmium in the base's store is used as well.
- **Guns, missiles, shields and armour** (app 0.22.101) take materials or components *and* labour, together about half the
  price of buying them. Simple rockets need only iron; guns and shields need ray emitters, the best of them cosmium or dilithium too.

**Where parts come from** (app 0.22.116). You need not order parts. What your own mines and manufacturing centers cannot send, the base buys by itself:
from a company that has it, else from the company that makes it (Vulcan Armaments winds ray emitters, Meridian Stores rolls hull
plating), else from Earth, which is dearer and slower. The Works screen shows what the parts to come will cost, and a waiting job says whom
they come from and the price. Both parts have an entry in the Archive.

Since app 0.22.156 the workshops no longer wait for a company to make what it has none of: the base orders the missing parts
from Earth, for as many pieces as it can make until they arrive. They cost a quarter more and take five days.

You can still buy equipment ready made on the Market. Parts and raw materials are there as well, under *Supplies*: ray emitters, rocket
motors, hull plating, iron, gold, cosmium and dilithium. What your own mines and manufacturing centers sent to a base can be
sold on the Sell tab, or sent to another base; much of one thing at once lowers its price.

**Making things to sell** (app 0.22.119). Equipment normally sells for more than its labour and parts cost, so a workshop can
earn its keep. Select a product on the Works screen to see what one sells for now.

- Prices move. They rise when the companies' shelves are empty, and fall a little with every one you sell; in a few weeks
  the market has forgotten. A batch made from dear parts and sold into a full market can lose money.
- **Blasters, Seeker rockets, deflector screens and steel plating** always sell for more than they cost to make, even with
  every part bought at its dearest. You can make all four from the first day.
- Buying things to sell them again never pays.

### Salvage

*App 0.22.119.* Every battle you win, a convoy's or a mine's too, may leave wrecks worth having: saucer wreckage, hum engines,
burnt-out disintegrators, robot brains, power cells, hot-rod parts. The debriefing lists them under *Brought home*, and they go
to the store of the base your craft came from (from convoy, survey, construction, colony-ship and story battles: to your first
base). Sell them on the Sell tab.

The laboratory needs the first of each: *Saucer hull analysis* waits for wreckage, *Saucer propulsion* for a hum engine,
*Disintegrators* for a burnt-out one, *Robot brains* for a robot brain, *Power cell analysis* for a cell. A message says when a
find opens a topic. It then stays open, so you can sell the piece.

The base orders the parts for the whole job at once, those for the next unit first.

A base needs a **workshop** to make anything. A job that stands still says why: no workshop, parts missing, no room in the
store, or too little money. Its cost is paid when work on it begins. An older save is given the starting materials when it is loaded.

## Transfers and supply ships

*App 0.22.160, default campaign.* When you order something in a workshop you need not look for its parts. They come by themselves from
wherever they **arrive first**: a store of yours in the same system, another base, mine or manufacturing center of yours, a company, or Earth.
What you dig or make yourself is used before anything is bought, unless it would take two days longer.
Nothing has to be assigned to a base.

Within a system goods are handed over at once and for free. From star to star they need a ship:

| | Your own supply ship | Hired ship |
|---|---|---|
| Price | $250,000, then $12,000 a month, which pays the crew | none |
| Each trip | **cosmium**, one unit a light year; no money | $5,000, and $4,000 a light year |
| Carries | 120 units | 120 units; more goods take more ships |
| Then | it flies back; one trip at a time | |
| Lost in an ambush | the ship and its cargo | the cargo |

The ship that is there first goes. That is yours if it is stationed where the goods are; otherwise a hired one is usually sooner. So station
supply ships at your mines and manufacturing centers. Without cosmium where it loads, at its home or at its goal, your ship stays, and a
hired one goes instead.

Automatic orders for the same way travel together: a ship leaves when it is a quarter full, or after a day. If you do not want ships hired for
them, switch it off on the **Supply** list, beside *Hire escorts*, or on *Market > Transit*. Orders already given then wait for your own ships, and what
your ships cannot bring is bought instead.

**Market > Send** sends goods by hand. *From* and *To* are any two of your bases, capital ships and facilities; a click takes the next, **Swap**
turns them round. You see the distance, when the goods arrive, and what the ship costs or burns. *By* chooses the ship: the first to arrive,
your own, or a hired one. Facilities keep only raw materials and components, and prisoners go only to a base with a free cell. What
cannot be sent is refused with the reason. Goods sent by hand do not wait for company, and hire a ship even with the switch off.

**Market > Transit** lists your supply ships, all that is on its way with its arrival, and what has not left, with the reason. What no ship has loaded
can be **cancelled**: it goes back into the store. Here you also buy a supply ship for the place chosen under *From*, and sell one that is at home.

Goods that find no room wait aboard. If their goal is lost, they go to your nearest base. Nothing leaves a place that is under attack.

## Supply

*Default campaign, app 0.9.0.* The Guard builds its craft from **components** — hull plating,
rocket motors, ray emitters — made from mined **resources**. When you order a hull on the
Factory list, the base orders the components it lacks; a **manufacturing center** makes them
from resources it orders in turn from your **mining facilities**; everything is carried by
**supply ships** along the lanes, without your doing anything ([Transfers](#transfers-and-supply-ships)). You
decide where to survey and what to build.

1. **Survey.** Click a system on the map and press **Survey** in the info panel (or open the
   Supply list and choose *Survey &lt;system&gt; from &lt;base&gt;*). The system must be within the current base's radar range. The survey ship flies
   there (a sky-blue ring); when it arrives a message lists the deposits it found, with their
   rates a day and how much is in reserve (or *unlimited*), the system's features and any
   research site (reserves and features since app 0.16.2), and since app 0.20.0 which kinds of
   facility the system suits (*suits: Mining facility, Manufacturing center*). A survey ship may
   be attacked at the system: see [below](#survey-ship-attacked).
   In the default campaign (app 0.22.109) survey ships are your own, and you start with **one**. It leaves the base's
   store, reports, and **flies home** for its next survey; it can be attacked on the way out. A lost one is gone: buy
   another (*Market > Buy > Supplies*) or make one in a workshop. A second ship lets you survey two stars at once.
2. **Build.** With a system selected, the info panel offers each kind of facility that may be
   built there as a button with its cost, and the Supply list offers every kind:
   - a **mining facility** needs a surveyed system with deposits;
   - a **manufacturing center** must be within two lanes of one of your bases;
   - a **research station** needs a surveyed system that is a research site.

   The row says why when it cannot be built. A facility takes days to build (a grey diamond on
   the map) and a message says when it is complete. While it builds it goes through three
   **construction stages** — about a quarter, 60 % and 90 % built to look at — shown by the pips
   under its diamond and on the Supply list (*building, stage 2 of 3, 6.5 days*; app 0.20.0).
3. **Make.** Queue a hull on the Factory list as usual. Its row says which components it still waits
   for until they have arrived; the Supply list shows the base's store and the orders and convoys under way.
4. **Research at a station.** A finished research station lists the station-only topics of
   its kind (*Research Theremin shielding here*); a topic is refused when the station is not on
   its research site or its prerequisites are not known. The station first orders the topic's
   start materials; once they arrive it researches on its own.

**Convoys can be ambushed** on the way. Since app 0.9.2 the clock stops with the **Convoy
ambushed** prompt, and the convoy waits:

- **Fly the escort** — fly its escort, *Convoy ambush*, with the craft you choose in
  the launch dialog (since app 0.22.93; [below](#who-flies-a-defence)). Two cargo clippers, each with twelve cargo pods, make for their jump point about ten
  minutes away. Dominion grappler tugs come every couple of minutes, each with a squadron of
  saucers flying formation on it; a tug tears a pod off with its tractor beam, hauls it clear
  and jumps away with it, or takes a whole clipper once raiders have crippled it. Kill the tugs
  before they get away, keep the raiders off the clippers, and the clippers' own laser helps
  against missiles. The battle is won when the clippers have jumped with cargo aboard, lost if a
  clipper is captured or every pod is gone, and a draw after 15 minutes if a crippled clipper
  never makes its jump. Back on the map, the **share of the cargo still aboard** is delivered
  (a loss delivers nothing; leaving the battle early lets the convoy fight on alone).
- **Let it fight** — let it fight through alone: each vessel may be lost, a message says how many, and
  the survivors deliver their share. This is also what happens when no craft is ready.

What is missing is simply ordered again.

**Construction can be struck** (app 0.16.4). From the time a facility is half built, the Dominion
may strike it — in the default campaign a 12 % chance a day, at most three strikes per system.
The clock stops with **Construction under attack**:

- **Fly the defence** — fly *Construction defence* with the craft you choose: win, and the
  strike is beaten off; lose, and the site is destroyed.
- **Let it be** — the strike sets the work back by a quarter of its build time. This is also what
  happens when no craft is ready.

Since app 0.20.0 the defence shows the facility that was actually struck, in the stage it has
reached.

### Stars, facilities and what the radar sees

*App 0.22.103, default campaign. X-COM's map works as the original's does.*

- The map shows **all known stars** (45 since app 0.22.116) from the start. It opens near your first base; turn the wheel out for
  the rest. A save from an earlier version gains the new stars when it is loaded.
- What none of your radars and probes sees is **dimmed**, and what is too far from your bases for a new one is dimmed
  further. Probes can still be sent there.
- Bases, facilities, ships and probes at a star stand **beside it**, each with its own mark, so each can be clicked by
  itself. The star is the star alone.
- In a system's close-up each facility stands at its planet or belt and can be clicked there too.

A facility's box says how it stands:

| State | Meaning |
|---|---|
| Under construction | Not finished yet; the box says how far it is. |
| Operational | At work. |
| Under attack | Raiders are there, wearing it down. |
| Disabled | Less than half of it is left: it does nothing until enough is mended. |
| Under repair | Damaged but at work. It mends by itself, for money. |
| Depleted | A mine whose deposits are all dug out. |

### The enemy's months

*App 0.22.115, default campaign.* The Dominion plans by the month: about three operations in the first, and more as time goes
on, often with a great attack in the last week. After anything that calls your fighters out there are some quiet days.
Not every operation is an attack. You may find **harvesters** at a cosmium field, **research ships** round a humming ring (mind the laser mines, app 0.22.144), or a
**survey ship** with its charts. They leave after a few days if you let them be.

### When you are shot down

*App 0.22.171, default campaign.* As long as a wingman can still fly, the battle is not over. After three and a half seconds you sit in the
next craft of the squadron, with its cockpit, its equipment and whatever it has been through, at the throttle you had set, and the others follow you. Your own craft is lost, and its
pilot has the fate of any pilot who is shot down. What you shoot down now counts for the pilot whose craft it is. The mission is lost only with the last
craft that can fly.

### The Battle of Gateway

*App 0.22.161, default campaign.* Late in the story the Dominion comes for Gateway Station. The briefing says what is asked of you; this is
how to read what you see:

- **The gate** (app 0.22.163) is held open by three rings in the mouth of the station, and the fleet goes for them first. Each can be targeted.
  With one lost the violet funnel throws sparks, with two it burns, and with the third it closes. Keeping the saucers off them wins time.
- **Escape shuttles** leave the station two at a time, for the nearest jump point. Saucers stop them and **grapplers** drag them off: shoot
  the grappler and the shuttle can go on once its crew has mended it. Every shuttle that gets away is paid for.
- **The ring** can be targeted like any other craft, and the display shows its shields and hull. When its mouth begins to burn it is charging.
  All that time it drifts towards the station, and it is a mile away when it fires (app 0.22.171). Robot sentinels of its own stay around it.
- **Friends** (app 0.22.165): the Black Comet arrives twenty seconds after the ring, with one of everything they fly, and is on your side for the day;
  their boats take people off the quays. Two frigates of theirs go straight for the carrier (app 0.22.171). The Senate comes late: a patrol at
  three minutes, and at the same time its only carrier, out of the gate itself, behind two escorts.
- A craft shown as **BROKEN** has neither shields nor engines, and will never have them again. The ring, too heavy for a rocket to turn
  before, can then be sent spinning by one.
- Your wingmen leave the ring to you until it is worth their while. Then target it and tell them to attack your target.
- The Senate and the Black Comet may turn up. In this battle neither is your enemy.
- You can leave by any jump point, at any time.

**Afterwards there is no way to Earth**, however the battle went, and also if you did not fly it. The market sells what the companies have
here; a thing nobody has reads UNAVAILABLE until somebody makes one. Within a few weeks those that made theirs on Earth have built
factories on the frontier, and mines are opened for what is missing. New rockets come from your own workshops only, capital ships
not at all. Pilots still sign up. The Senate pays $150,000 a month less. What you had ordered before still arrives. Before the battle is a good
time to fill the stores.

**The pirates change sides** (app 0.22.172). Gateway was their living too. From that day the Black Comet thinks the world of you, for good:
its raids and ambushes stop, whoever of them was on the way turns back, and about one time in three some of them join you in a battle with the
Dominion. They no longer invite you to raids either.

### The Summit

*App 0.22.172, default campaign.* A few days after Gateway the Senate, the companies and the Black Comet meet at **Concordia**, the Senate's station
above Gateway-4, which has been on the map from the start.

- **Six shuttles**, two of each party, lie at the quays for five minutes. The Dominion's fleet comes after three quarters of a minute: a
  carrier, two frigates, a dreadnought and saucers.
- **Who takes whom:** the Senate's carrier and frigates go for their opposite numbers, the pirates for the dreadnought. The saucers are yours.
- **When the shuttles leave**, a grappler comes for each, with saucers that stop them. Shoot the grapplers first. A shuttle that was stopped can go on once
  its crew has mended it.
- **You win** when all shuttles are away or lost, the station stands, and at least one shuttle of **each** party got through. Every shuttle
  that gets through is paid for.
- **Somebody else** looks in at three minutes, hangs about for half a minute and leaves. They are nobody's enemy. Shoot at them and they are yours.

The treaty brings $150,000 a month and everybody's good opinion. If the talks fail, they are tried once more.

The battle is over when the last shuttle has gone, or seven minutes in, if each party has at least one delegate away by then: a shuttle that is left lying is fetched in by the station.

### All In

*App 0.22.173, default campaign.* One to two weeks after the summit the Guard, the Senate and the Black Comet attack the **Citadel**, the
Dominion's own base, together.

- **With you:** the Senate's carrier and two frigates with fighters in pairs, and two pirate frigates with two squadrons of three.
  New fighters keep coming while the battle lasts.
- **Against you:** the Citadel, a carrier, two frigates, squadrons of saucers and robot sentinels, and a ring of laser mines.
- **The shields are the clock.** When the Citadel's shields fall the Regent's own ship appears, his shuttle crosses over to it, and ten seconds
  later he is gone. No shot stops the shuttle, and the Citadel cannot be destroyed before he has left.
- **You win** when the Citadel and everybody who defends it are gone. Lost, the attack is offered once more.

### Enemies that get better

*App 0.22.158.* The Black Comet and the Dominion notice how you are doing. The more your laboratory knows, the longer the war lasts and
the more easily you won the last battles, the better the craft they send. Lose a battle or a rocket and the next squadron is an easier
one. Auto-resolved battles count as well. The briefing shows what is coming, and the first time you meet a new craft you get a
message and a page in the Archive (*Powers of the void*).

| Craft | What it does well | What to do |
|---|---|---|
| Hot-rod | The pirates' everyday craft. Later some have a heat ray, if you have them. | Any way you like. |
| Works rod | Faster than a Comet, more plate, more guns. | Do not chase it. It needs much room to come about: be there. |
| Magpie | A stolen saucer's screen and whatever gun was stolen last. Comes straight on. | It turns badly. Pass it, turn inside it and stay behind. |
| The Bad Debt | Captain Rook's rocket: four guns, and she flies well. One in a battle, and there is only one. | Two of you on her. Badly hurt she runs for the jump point. |
| Monocle saucer | One hard ray that reaches farther than any of yours. | Weave while it aims, then go to it. It has hardly any hull. |
| Marshal saucer | Rockets from far off, two death rays, a heavy screen. | Keep something back to dodge with. One draws it, the others go behind: it is unarmed there. |
| Robot sentinel | Stays on your tail and does not give up. | Any missile that hits it destroys it (app 0.22.171). It is no faster than your own rockets. |
| Screened sentinel | The same robot, with a screen against rays. | A missile goes through the screen and the robot. It never dodges. Make it overshoot. |

*App 0.22.162.* The pirates' old craft never go away altogether: about three in ten of them still come in a **Screamer** or a
**Patchwork**, however good you have become. Their big ones now turn up in ordinary raids as well:

| Craft | What it does | What to do |
|---|---|---|
| Charabanc | Comes to a raided site, loads for forty seconds and leaves. Slow, with a thick hull. | You have about a minute. Stopped and not blown up, it is worth more. |
| Landlady | Sometimes comes for your clippers with the second squadron: alongside, forty seconds, and away. No guns, strong shields. | Start on it as soon as it arrives. |
| Doorbell | Boards research ships and flies off with them. | Shoot at it before it docks, not after. |

Each of them has a page in the Archive once you have met it.

### Raiders on their way

*App 0.22.103, default campaign.* An attack on a facility, a construction site, a convoy, a survey ship or a colony
ship no longer happens on the spot:

1. The raiders are **sighted** about four hours before they arrive, and show on the map.
2. **Send help**: from the notice, or from the box of the raiders or of what they are after. Your craft
   have to fly there. They can also meet the raiders on the way.
3. Once the raiders arrive, what they attack loses about 7 % each hour, and is **destroyed** after some fourteen
   hours without help.
4. When your craft arrive, you fly the defence. What you protect starts the battle as damaged as it is by then,
   and keeps the damage it takes.

Far places cannot be reached in time, so build bases near what you want to keep. Raids stay within reach of
your bases.

### Repairs

A rocket that comes home damaged is repaired there, a quarter of the whole each day (app 0.22.164): a few scratches are gone by the next
day, a wreck takes four. The hangar shows what is left and the days until it is whole (*hull 33%, 3 d*), the launch list the same in short (*33 %, 3 d*). It may fly
before that, as it is.

### Ambushes

*App 0.22.137, default campaign.* Pirates, and saucers too once the second chapter has begun, lie in wait **between the stars** for your fighters. There
is no warning: no contact on the map and no message before it. The clock stops, and the battle is there. You can fly
it or have it resolved, but not avoid it.

- Any fighters under way can be caught, on the way out, on patrol or on the way home. Near a star they are safe.
- If you win, the squadron flies on with the orders it had. If you leave the battle or lose, those left turn for home.
- After one there are some quiet days.

Sending fighters out alone, or with empty racks, is a risk.

### The chase

*App 0.22.113, default campaign.* Raiders after a base, a colony or a facility want their target, not your fighters.
A red line on the map shows their course, with what they are after and how long they still need. It pulses faster the
nearer they get, and you are warned an hour before they arrive.

- **Meeting them on the way.** One time in four you catch them, and fight in open space, far from what they are
  after. Otherwise they break through and run for it, a little faster than your craft. Your squadron stays on their
  heels, with a small chance each hour of catching them after all.
- **Stopping them there** saves the target from any damage.
- **If you lose or leave that battle**, those still alive fly on, with the losses and the damage you gave them. Your
  craft turn for home.
- **At a base** they need about four hours before they strike. Craft in its hangar can fight at once. Craft on their
  way home to it cannot land past the raiders, so they fight too, even when you had broken off a battle before.
- **Leaving the battle over a base** gives it up: the raiders strike.

### Which craft is yours

*App 0.22.98.* You fly one of the craft sent, and the others are your wingmen. The launch dialog marks yours with
**You fly** in the list and names it below; **Fly another** gives you the next of the chosen craft. At first it is the
first in the list. The choice holds on the way to the target, too, and is saved with the game.

On the briefing your craft **glows**. Click any of your ships to open its box. The arrows at the box's right side turn
from the pilot to the weapons and the other equipment, a few lines at a time, and the box stays at the same page when
you click another ship, so loadouts can be compared. Looking changes nothing: to change craft, press **Fly this craft**
over the box. With the keys or a gamepad, move to a ship, an arrow or the button and press. On a mission that needs a
certain missile, only a craft that carries it can be yours.

### Who flies a defence

*In the default campaign since app 0.22.103, help [flies there first](#raiders-on-their-way). The rest of this section
holds for campaigns without `logistics.response`.*

*App 0.22.93.* For a convoy, a survey ship, a colony ship or a construction site the launch dialog
opens with all ready craft of the current base chosen, up to the campaign's limit (of another base
when this one has none ready). Click a row to leave a craft out or take it in. You fly one of them
([Which craft is yours](#which-craft-is-yours)) and the others are your wingmen, with their own equipment, damage and pilots; a craft shot down is
lost. If yours is, the convoy or survey ship is on its own, as if you had left early. **Stand down**, or Esc, goes back to the question.

### What a base fights with

*App 0.22.114, default campaign.* A battle over a base has the base as you built it: only its **ray batteries** shoot, from
where they stand. A new base has one, on top of the spire. Build more on the *Bases* screen, up to six, and look for the
sides they leave open. Hangars stand on the pods at the ends of the arms, and each kind of module has its own shape.
A module shot off is a wreck until it is repaired.

### How long journeys take

*App 0.22.135, default campaign.* A typical lane is 2,700 map units. Rockets cross it in three to four hours; everything
heavy is slow.

| Who | From star to star |
|---|---|
| Your rockets | 3 to 4 hours |
| Frigate, destroyer, carrier | half a day, 18 hours, a day |
| Freighters of the companies and the colonies | a day and a half |
| Your survey ships and supply convoys | two days |
| Colony ships | two and a half days |

**The longer the way, the greater the danger.** Raiders look for ships under way every day: a convoy has an 18 % chance a day
of being ambushed, a survey ship 16 % on its way out, a company's freighter 4 %. Two days are twice as dangerous as one. A
survey ship can be caught anywhere on the way out, not only at its star; raiders are seen four hours before they strike, and
rockets get there in time from a base one lane away. Beat them off, and it flies on. Yours are left alone for the first five
days and for three days after an alarm, counted from when the raiders would strike. So plan ahead: order parts early, and keep
bases near your routes.

### Survey ship attacked

*In the default campaign since app 0.22.103, the attackers are [seen first and help flies there](#raiders-on-their-way).
What follows holds for campaigns without `logistics.response`.*

*App 0.20.0.* A survey ship may be attacked at the system it went to survey (a 25 % chance in the
default campaign). It stops there, and the clock stops with **Survey ship attacked** — *The
survey ship at &lt;system&gt; is under attack. Fly its escort, or let it try to get away alone.*:

- **Fly the escort** — fly the *Convoy ambush* battle with the craft you choose, but the convoy
  is **the survey ship alone**: a light hull with a sensor dish and two sample containers,
  making for its jump point. Grappler tugs try to tear the containers off. If the ship jumps out
  with a container aboard (or the battle ends in a draw), it got away and its report comes in;
  if the battle is lost, the ship is lost. Leaving the battle early is the same as *Let it be*.
- **Let it be** — the ship tries to get away alone: in the default campaign it is lost half the
  time. This is also what happens when no craft is ready.

A lost survey ship leaves *Survey ship attacked and lost at &lt;system&gt;*; survey again.


## The companies

App 0.22.107, default campaign. Four companies followed the Guard to the frontier, each with its own trade:

| Company | Trade | At the start |
|---|---|---|
| Belt Mining Co. | Ore and metals | A mining facility at Ajax |
| Vulcan Armaments | Guns and rockets | A manufacturing center at Cinder |
| Meridian Stores | Probes and plating | An office on Earth |
| Faraday Labs | Shields and engines, made slowly | An office on Earth |

They buy from each other, sell to you and to others, and build more sites when they can pay for them.
*Supply* > *Companies* lists them, with your reputation and what each site has in stock. Their sites are on the
map like your own.

- **Buying.** What a company has in stock comes from the nearest one by transport, within a few days. The rest comes from
  Earth: a quarter dearer, in five days. Select an item under *Market* > *Buy* to see who has it. Craft
  always come from Earth.
- **Prices** rise when stock is low or something is in demand, and fall with your reputation: up to 40 % cheaper for a friend, up to
  40 % dearer for an enemy (app 0.22.152).
- **Reputation** starts at 50 of 100. Saving a company's site or convoy is worth 5, losing one costs 5,
  and every battle you win or lose counts a little.
- **Below 10** a company sells you nothing (app 0.22.152). What only it makes is marked **UNAVAILABLE** in the market, cannot come from Earth
  either, and holds up workshop jobs that need it. Select the item to see who refuses. Win battles and defend the company's sites, or give
  it time: above 10 it deals with you again. You are told when it stops and when it starts.
- **Below 30** a company may pay Black Comet raiders to attack you. They sometimes attack each other's sites too.
- **At 0** it joins the Dominion for good. The Dominion builds it a hangar, then flies saucers in. The hangar has
  nothing to attack with until they arrive, so intercept the transfers, or destroy the hangar and the site with it.
- **Their defence.** A company that has been attacked may buy fighters. They can drive raiders off by themselves.

## Leaving a battle

*App 0.22.120, default campaign.* A star drive needs a lane, and a lane opens into a battle only at its **jump points**: the one your squadron
comes out of, and the one a convoy is making for. On the radar each is a purple **spiral**, however far away. You see nothing in the view until you
are inside: then there is purple lightning all round, and the line *Press H to jump out*. The countdown takes three seconds and breaks off if you
leave the point.

- **Decided battles:** once the mission is won or lost and no enemy that can fight is left, you can jump from anywhere, press Enter, or wait
  for the debrief. While enemies are about, fly to a jump point (app 0.22.141); leaving by the pause menu gives up your craft.
- **Something is coming** (app 0.22.130): 15 seconds before craft come out of a jump point it opens, a bubble of lightning seen from far off, and
  its spiral on the radar flashes in a closing ring. It collapses with a flash once they are all here.
- **Jumping out takes ten seconds** (app 0.22.131). Lightning grows out of the craft, it fades in and out and is gone in a flash. The drive has to be
  started inside the jump point; then you may fly on. A craft that is jumping can still be shot down, and `H` breaks the jump off.
- **Over a planet** there are no jump points. Climb until the line appears.
- **Ambushes:** the squadron starts well away from its jump point, which lies behind it.
- **The pause menu** can still take you out before the end. Away from a jump point it costs you the craft, and says so.
- The **cosmium-115 drive** needs no lanes, and no jump points either.

## Visitors

*App 0.22.109, default campaign.* Now and then something nobody can name comes in from the edge of the map. It keeps to
no hyperspace lane, looks round a few stars and leaves the way it came. The visitors own nothing on the map and look for
no quarrel, but may fire on a facility, a convoy, a survey ship or a patrol they come across.

- **On the map** they are pale blue contacts, seen like any other once your radar or a probe covers them.
- **A white capsule** is one of their probes. Only drones guard it, unless one of their craft is at the same star.
- **Their craft** are black triangles, wedges and pearl spheres, all with lamps, and they fire plasma.
- **How they fly** (app 0.22.120). They slide in any direction without turning, and fire all round from guns nobody can find.
- **Triangles and wedges** make off when half their shields are gone, shooting as they go. They are faster than a rocket with the engine it comes with,
  so finish them quickly. A hum drive keeps up with them; the cosmium-115 drive is faster.
- **Spheres, cubes and capsules** fight to the end, and blow up when they are disabled. Only a triangle or a wedge can be taken.
- **Taking one whole.** Shoot it down with a magnet ray, take it in tow with a tractor ray (Meteor and Thunderbolt) and
  jump out. A captured craft yields equipment nobody sells or makes. Research it before you can fit it. A wreck yields nothing,
  except a sphere's: the heavy grain from its centre, which its topic needs (app 0.22.147).
- **What they want** can then be researched, one topic after another. It does not change the campaign.

The Archive has entries on the Guard, the Dominion, its Regent, the Black Comet, the four companies and the old ruins from
the first day (*Powers of the void* and *Marvels*).

## Capital ships

*App 0.22.77, default campaign.* The Guard can buy ships that are bases themselves. The **FLEET** plate opens them:

- **Ships**: buy a carrier (two thirds of a base's price), a destroyer (45 %) or a frigate (30 %).
  Few are on offer; after a purchase the next must be built and fly out from Earth, which takes
  longer for a larger ship. Send a ship to another system here (or from the star's own menu), and
  put destroyers and frigates on *escort* duty.
- **Refit**: build guns, radar and stores at a base, then hand them over while the ship lies in
  that base's system. A ship builds nothing itself.
- **Wings**: station craft you have bought at a base aboard a carrier.
- **Cargo**: move missiles and equipment between base and ship.

A carrier holds the system it lies in, as a base does. Escorts join the battles of convoys within
their reach. When a ship is attacked, the raiders shoot its guns, radar and stores off
first and go for the hull after that.

### Ships adrift

*App 0.22.170.* A capital ship whose engines are shot out does not vanish when the battle ends. She drifts where she is, with a marker on the
map, and both sides want her:

- **An enemy ship** lies there for four days after a battle you won or that ended undecided. Click her marker and send a squadron. If you
  do nothing, the Dominion fetches her.
- **One of your own** lies there for four days too. She cannot sail. If nobody brings her home, the Dominion tows her away and she is lost.

**In the battle** each side tries to get a crew aboard:

| Who | What it takes |
|---|---|
| Rescue ship | One visit: she is taken over and repaired. Yours comes along if a rescue transport is ready and in reach |
| Shuttles | Two visits: the first takes her over, the second repairs the engines. They come if there is no rescue ship, or if it is lost |
| Grapplers | The last resort. Two together tow a frigate or a destroyer, three a carrier or a dreadnought |

- **Your job** is to shoot a way in for your crews and keep everybody else's off her. Nobody fires at the ship unless you do.
- **Whoever repairs her** flies her to a jump point. She can be stopped again on the way.
- **A Dominion ship** has mines around her, and the shuttle that laid them is just leaving. Robot sentinels guard any ship, yours too.
- **Given up:** when her owners have nobody left to send, her crew launch the escape pods and she blows up 100 seconds later,
  unless you get aboard in time. Covering your own pods is a bonus. Leave the enemy's alone: shooting them earns nothing but a remark. Each
  grappler you brought can pick one of them up.
- **The Black Comet** may want her as well. If your reputation with the pirates is 80% or better, it sends craft to help you.

A Dominion ship you bring home joins your fleet with her own guns and the hull she has left. She can escort and be sent about like your
other ships, but nothing can be built aboard her.

## Colony ships and prisoners

*App 0.22.77, default campaign.* Every three to six months a **colony ship** comes from Earth, once
you have surveyed a system where people can live (the star's menu says so). It is a green ring on the map. If it
arrives, it founds a colony, which raises your stipend.

It may be attacked on the way; the clock stops, and you can *fly to her defence* or *let it be*.
Pirates dock and rob it. The Dominion tears the habitats off, tows them away and then destroys the ship.

People carried off are **prisoners**. After one or two weeks your agents report where they are held:
a station, a prison ship or a camp on the ground. The place stays on the map for 30 to 45 days.
To fetch them you need a **rescue transport** from the market. It has its own crew and goes along
when you intercept. In the battle, shoot the guns; the transport arrives after a minute and a half,
or as soon as the first gun or guard is down, docks and leaves with the people. Lose it, or let the time
run out, and they are lost: a heavy loss of score and money, and a lower stipend every month from then on.

## The final missions

*App 0.22.78.* The last mission of either campaign waits until you are ready. When it is offered you can answer
*Later*; to fly it, click the star of your current base twice and choose *Fly: …*, then pick the squadron.

It has two parts. When the last enemy of the first is gone, a line tells you that the way is open: engage the
hyperdrive (the same key that takes you home) and it leads on. Before that, the hyperdrive still takes you out of the
battle, and you can come back another day.

- **Default campaign:** clear the pickets, jump, destroy the Eclipse Engine. If it goes wrong, the mission waits for another try.
- **X-COM:** the *MacArthur* comes to your base and takes part. You need a **Super Avenger that carries a Nova
  Bomb**; it leads the squadron. Clear the black hole without losing the *MacArthur* or your last Nova
  Bomb, jump, and set a Nova Bomb off inside. The game is then won, and you have a minute to get back
  to within a kilometre of the *MacArthur* and jump home. The ending depends on whether she survives. There is only one
  chance inside: if it fails, the campaign is lost.

The whole squadron flies every campaign battle since this version: each craft with its own weapons, damage and
pilot, and each comes home, or does not, by itself.

## The story

*App 0.22.137, default campaign.* The first chapter begins after a week at the earliest, and not before you have met the pirates
three times in battle.

*App 0.10.0 – 0.10.3.* The story runs by itself as the days pass; you meet it as messages that
stop the clock, choices, offered missions and, finally, an ending.

- **Messages and news.** A story message stops the clock and shows in a report (a chapter of
  the default campaign's serial, an alien transmission in `interceptor`); news lines go into the
  log without stopping it.
- **Choices.** *A decision* lists the options as buttons; click one (or press its number). The
  clock does not run until you choose. What you choose changes money, relations, flags and
  sometimes offers a mission.
- **Offered missions.** *Mission offered* names it: **Fly it** flies it at once with the first
  ready craft that has a pilot; its result counts like a raid's battle
  (score, money, salvage, and the story flags it sets). With no ready craft it says so. Since
  app 0.22.137 a chapter of the story then waits, and comes again as soon as one is home; any other offer is gone.
- **The rival's plan.** A rival builds something from shipments that cross the map as contacts:
  intercept them and win, and the shipment is lost; let one reach its destination and the plan
  grows. Messages warn you as it nears completion, and the Archive list shows how far it is.
  If it is completed, you lose.
- **Relations** (default campaign). Every faction has a standing with you from −100 to 100 and
  a stance — hostile, wary, neutral, friendly or allied. Story events and, since app 0.12.1, the
  missions you fly move them (winning the nebula-pocket ambush lowers the raiders' standing), and
  they drift back towards neutral each month. A change of stance stops the clock with a report —
  one caused by a mission as soon as you are back on the map (app 0.16.2). A faction that is no
  longer **hostile** stops raiding you and does not attack you in battle; one that turns hostile
  does. The Senate's stipend grows with its standing.
- **The Black Comet** (app 0.22.152) is different: these pirates never stop raiding.
    - Selling prisoners improves your reputation with them; it falls back a little every month.
    - The better it is, the fewer raids and ambushes: at best about a third of the raids and a seventh of the ambushes.
      In battle, and on the map, they stay enemies.
    - **Above 80 %** a few hot-rods may turn up in a battle with the Dominion and fight for you. The radio says so.
    - **Above 80 %** they also invite you, every few weeks, to raid a company's works or freighters with them. The prompt says what either
      answer does to your reputations. *Refuse* offends the pirates. *Fly with them* pleases them and offends **everybody else**, most of
      all the victim; the Senate cuts your stipend, and takes three months to forget. If you win, half of what was there is yours: goods at
      your base and money. If you lose or leave, you get only the bad name.
    - Do not make a habit of it: if the Senate's standing falls to −60 it drops you, and the campaign is lost.
- **The rival's mood.** Sit back and the rival grows bolder — its raids come more often; win
  battles every month and it grows more careful.
- **The end.** When an ending is reached the **ending screen** fills the window (app 0.16.14):
  *VICTORY* or *DEFEAT*, the ending's text, and your record — the date, the final score, the
  battles won, your bases and craft — with **Credits** (the credits roll, then the main menu) and
  **Main menu**; both save first. In the default campaign you win by destroying the Eclipse Engine and
  lose if it is lit, if you lose your last base, or if the Senate turns against you; in
  `interceptor` you win by destroying the Doomsday weapon and lose if it is completed or your
  last base falls.

## Music on the star map

*App 0.22.137, all of them slow since 0.22.140; default campaign.* The Guard's theme comes in seven versions, from a theremin
over an organ to a low clarinet, in a different order each time. When your radar shows an enemy on the move, the music turns tense as soon as
the current piece ends, and calms down again once no enemy is in sight. Hidden bases, prisons and visitors who are only passing
through do not raise the alarm.

## Films, cutscenes and music

*App 0.11.0 – 0.13.0.*

- **One at a time** (app 0.22.105). Chapters of the default campaign are at least four days apart, and when several story
  boxes come up together each waits until the one before is answered.
- **Title cards.** Each chapter of the default campaign's serial opens with a full-screen card —
  the chapter's title and its hook — and the clock stops. **Continue** (or Enter or
  Esc) dismisses it, a click elsewhere does not (app 0.22.112), and the next question takes no click for half a second; then the chapter's mission is offered. Since app 0.22.112 the
  offer, the briefing and the message log name the chapter, and the log says how it ended
  (*Chapter 1 - The Shadow Falls: lost*).
- **A second chance** (app 0.22.114). A chapter you lose, decline or leave undecided is offered once more three days later.
- **Films.** In `interceptor`, each of the five alien transmissions plays the original's
  transmission film from your data, the victory plays the closing credits, and a new campaign
  opens with the original's opening film. The film fills the screen (letterboxed); **Enter**,
  **Esc**, a click or the gamepad's **Start**, **A** or **B** skips it, and the map comes back
  where you left it.
- **Cutscenes.** The default campaign opens with a short scene played by the engine itself —
  a Guard patrol meets a saucer over the Gatehouse — with captions and black bars. **Esc**,
  **Enter**, a click or the gamepad's **Start**, **A** or **B** skips it.
- **Music.** Battles play the campaign's music: calm while no enemy is near, tense when one
  is within radar range, driving when one is close, changing at the end of a musical phrase.
  A win plays a victory sting, any other result a darker one. The strategy screen has its own
  music; in `interceptor` it also plays a short good-news sting for a battle won and finished
  research, and a bad-news one for a battle lost (app 0.16.2). The launcher and the other testbed
  screens are silent. Set the music and effects
  volumes in the launcher with **M** and **V** ([Settings](settings.md#volumes-in-the-launcher)).
- **Who is speaking.** In any battle, when someone speaks on the radio a small panel at the top
  left shows their portrait and name for a moment (app 0.13.1) — in the default campaign the
  Guard Wing and Colony Control; voices without a portrait show moving signal bars.
- **The end.** An ending with a film plays it first, then the ending screen. Continuing a
  finished campaign shows its ending again (app 0.12.1).

## Money and the monthly report

Incomes (the default campaign's Senate stipend grows with your bases, your month's score and,
since app 0.10.1, the Senate's standing with you)
and expenses are paid on their own schedules and logged. Every 30 days the **monthly report**
charges module maintenance, craft upkeep and pilot salaries, shows the month's score, the total
and your funds, and a new set of recruits is offered. Since app 0.16.8 the patron also **rates
the month**: in the default campaign the Senate rates it *Outstanding* (a month's score of 400 or
more: a 150 000 bonus), *Satisfactory* (0 or more), *Poor* (−300 or more: 50 000 cut) or
*Unacceptable* (150 000 cut). The **Reports** list keeps every monthly report with its rating.
Pilots in training cost money every day. A purchase can be lost on its way when the campaign
says so (not in the default campaign) — paid for all the same.

## Saves

- **F10** on any campaign screen, the **Game Menu** button on X-COM's map or the round button with three bars on the default campaign's (F10 and the buttons: app 0.22.90), or **Esc** on the first campaign screen (also Back on a gamepad, or the red lamp on the default campaign's
  bridge) opens the **game menu** (app 0.22.83): save, load, or go to the main menu.
- Nine **slots** of your own and one **automatic save**. Each row shows the date in the campaign, the level and
  the money. Saving over a game asks first, and so does loading: what you did since your last save is lost.
- The automatic save is written by **F5**, when you go to the main menu, at the end of a campaign and, since
  app 0.22.83, just before each **battle**: if you leave a battle by closing the game, *Continue* brings you back to
  the squadron at its target. *Continue* loads it; it is the last row of the load page.
- The files are `<user data folder>/saves/<campaign>.yaml` (automatic) and `<campaign>-1.yaml` to `-9.yaml`. The user
  data folder is described on [Settings](settings.md).
- Since app 0.22.81 a save also records what its numbers stand for, so a new version of a pack that adds
  an item or a base type in the middle of a list does not shift them. Older saves are mended on
  loading where the mistake is certain: a base mistaken for a ship, and pilots named *Pilot 3*.
- A save records the packs it was played with. Loading refuses a save that needs a pack that
  is not active, or one whose rules no longer fit it (a mod was changed), with a message. A save
  made with another **version** of a pack that is active loads, with a report naming the two
  versions (app 0.16.2).

## Testbed cheats and tools

The testbed keeps the original game's own cheat list as debug keys on the strategy screen (app
0.8.1). Each says so in the yellow feedback line.

| Key | Cheat | Does |
|---|---|---|
| Ctrl+M | *payday* | A million more in funds. |
| Ctrl+K | *knowitall* | Every research topic known; bases stop researching. |
| Ctrl+B | *quickbase* | Every base and module under construction finished now (not supply facilities). |
| Ctrl+J | *jump to battle* | With a contact selected on the map (or its row selected in the Contacts list): a ready craft with a pilot is put at it at once, and the **Interception** prompt appears. Otherwise it says *Select a contact first*, or *no ready craft with a pilot*. |
| Ctrl+D | *debug* | Shows (or hides) the **Debug** list (app 0.16.13): *Arc serial: step n of 12* and every story event with how often it has fired and whether its condition holds now. **Fire now** fires the selected event at once — its title card, message, choice or offered mission appear as in play; the story moves on only if it is the next chapter. |

**Start at a chapter** (app 0.16.13): `openinterceptor --no-original --strategy --chapter 6`
plays a new default campaign forward by itself — researching, intercepting, flying the offered
missions automatically — until the serial reaches chapter 6, then opens the map there. It takes
a moment; it stops after at most 1500 days or at an ending.

## If the game closes by itself

Since app 0.22.79 a crash writes `crash.log` into the [user data folder](getting-started.md). Please send it with
what you did last.

## Limits in app 0.16.14

- Fitting takes the best items in store; you cannot choose them one by one yet.
- Facilities have no fighters of their own, and the Supply list is plain text.
- The info panel shows at most six action buttons; a system where more could be built shows
  the first six (the Bases and Supply lists offer them all).
- There is no separate screen per list and no 3D base view yet. The pilots list does not show a
  pilot's stats, so training is seen only in a save file.
- Auto-resolve counts your hulls, not their fitted equipment or pilots.
- Chapters 1 and 2 of the default campaign's serial fly an ordinary colony defence and convoy escort; the others have
  missions of their own (app 0.22.105). Allied factions do not yet fly at your side; two of the original's seven side
  missions are in `interceptor`. Neither campaign has been played through from start to finish yet.
- Films and cutscenes cannot be skipped from the tablet console yet (the gamepad skips them
  since app 0.16.2).
- The default campaign's music has no good-news or bad-news sting.
- The `interceptor` campaign's strategy layer has not been play-tested; its research is slow
  with one downlink. Its bases have no store limit (the original's cargo room is not known), so
  *cargo* modules change nothing (fixed in app 0.16.15: a base without one could buy nothing).
- In the default campaign a raid that gets through **wrecks** a module (app 0.19.0): repair it
  from the Build list, or dismantle it. A wrecked hangar or crew quarters loses the craft or
  pilots it no longer has room for. A purchase that arrives to a full store waits at the base
  until you make room.
- Fixed in app 0.9.0: manufacturing now costs money as each unit starts, and the default
  campaign's salvage topics (*Saucer hull analysis*, *Robot brains*) can be started after
  salvaging the right raid (since app 0.22.119 the right wreck: see [Salvage](#salvage)).
