---
spec_version: 1.22.0
status: draft
updated: 2026-12-31
---

# Transfers, supply ships and selling what facilities make

**Status: decided by the developer on 2026-12-31 ([Decisions](#decisions)); being built.** Step 1,
transfers, is built (app 0.22.160), and so is what [Already changed](#already-changed) lists. It extends [Logistics](logistics.md), for the default campaign only;
X-COM keeps its own transfers. Prices and times are proposals, all of them pack data.

## The question

Mines and manufacturing centers must be worth having, their goods must reach the base that needs them, and the player
must not have to keep books. The developer's wishes: a transfers screen at base level; distance and time shown; a
supply ship of one's own costs only fuel, a hired one costs more the farther it flies; free within a system; every
facility has a store and a pace, and may own a ship; goods can be sold automatically at a price that falls as the
market fills; and parts for a job are found and sent by themselves.

## Which base does a facility belong to?

**To none.** A facility belongs to the player, and stands in a system. Every need (a job's parts, a center's materials)
is met by the source from which the goods *arrive first*, the cheaper of two that are equally fast:

1. the store of the same base; 2. a store in the same system (at once, free); 3. any other own store or mine, by lane;
4. a company's stock; 5. Earth.

Nothing has to be assigned, and a new base nearer by is used without being told. Today the nearest supplier is measured
in a straight line (DEV-049) and an own source is always preferred, however late; both change.

## The transfers screen

The Market's *Send* page grows into it. It keeps its list (goods, in store, quantity) and gains:

| Element | What it does |
|---|---|
| **From / To** | Any two of: bases, capital ships, own facilities. The current base is one of them at first; a button swaps them |
| **Distance** | Lane length in light years, and the arrival time |
| **Carrier** | *Same system: free* / *own supply ship: fuel* / *hired: price*, chosen as own ship first |
| **On the way** | Transfers under way, also the automatic ones, with their arrival; those not yet loaded can be cancelled |

## Carriers

| | Own supply ship | Hired ship |
|---|---|---|
| Price | about $250,000 once, then a monthly upkeep that pays its crew | none |
| Per trip | **cosmium** as fuel, about one unit a light year; no money | $5,000 and $4,000 a light year |
| Capacity | 120 units, as a convoy now | the same; more goods, more ships |
| When | only one trip at a time; it must fly back | always |
| If lost | gone, with its cargo | only the cargo |

**Fuel.** The trip's cosmium is taken when the ship is loaded: from the store it loads at, else from its home, else from
the destination. If there is none, the transfer goes by hired ship, and the screen says why. A trip within a system
needs neither ship nor fuel.

A supply ship is stationed at a base or a facility. For a transfer the game takes the idle ship that delivers soonest,
its flight to the loading place included, and hires one when that is later than a hired ship would be. Both fly at the
convoys' pace (about two days from star to star) and can be ambushed, with the same escort battle.

## Facilities

Each good a facility has gets one setting: **keep** (fill the store, wait for orders; the start setting), or
**sell above** a number of units. *Sell above 0* sells everything. Buyers fetch the goods themselves, so the player gets
a little less than at a base (85 %) and pays for no ship.

A manufacturing center today works only to order. To earn money it needs a **standing order** for each line: a
component, made as long as it sells for more than its materials cost. It fetches the materials as any order does.

## What the numbers say

Checked against the pack's data of app 0.22.156:

- **Mines would earn too much.** The mine at Ajax digs 20 iron and 6 cosmium a day: 20 × 150 + 6 × 1,150 = $9,900 a day.
  It costs $400,000, so it would be paid back in six weeks, and every further one as well. The market forgets
  half a glut in ten days, so today's glut hardly slows it. Automatic sales need a market that fills for good: suggested is a limit on the
  units a month the market takes at full price, shared by all the player's mines, so that the second mine of a kind
  earns clearly less than the first. Aim: four to five months to pay a mine back.
- **Making parts for sale does not pay yet.** At what the materials cost to buy, a ray emitter takes $12,000 and sells for
  $10,000; four hull plates take $7,000 and sell for $6,400. Only rocket motors earn ($11,000 against $20,000). Either
  the materials come from own mines, or these two prices go up. Suggested: emitter $16,000 and plate $2,200, with
  their purchase prices raised to match.
- **Transport must stay small beside the goods.** A blaster's parts are worth $15,000. A hired ship over two light years at
  $13,000 for one emitter would be absurd, so automatic orders are bundled: a ship leaves when it is a quarter full,
  or after one day.

- **Own goods have a start of two days** (`prefer_own`, app 0.22.160). The companies fly faster, so by "arrives first" alone
  a mine of the player's own hardly ever fed the player's own workshops.

## Cases

| Case | Proposal |
|---|---|
| Two bases want the same goods | They are reserved when ordered; the older order first |
| The store at the destination is full on arrival | What fits is unloaded, the rest waits aboard a day at a time |
| The destination is lost while the ship is under way | It goes to the nearest own base |
| The origin is under attack | Nothing leaves until the attack is over |
| The origin is lost before loading | The order looks for another source |
| No cosmium for the own ship | A hired ship goes instead (automatic orders only while hiring is switched on); the screen says so |
| Not enough money for the ship | The transfer waits and says so; a job's parts too |
| No lane leads there | It cannot be chosen, and the reason is shown |
| A capital ship has left when the goods arrive | They wait at the system for a day, then go to the nearest base |
| A job is cancelled with its parts under way | They arrive and stay in the store |
| A company refuses to sell | The next source on the list |
| Prisoners | Only to a base with a free cell |
| Craft and pilots | Not here: craft fly themselves |
| Own ship lost in an ambush | The facility goes back to hired ships by itself |

## What it changes

- The decision of 2026-11-11, *supply ships are automatic, provided by the government, not bought*, is
  **withdrawn**: they stay automatic, but own ships burn cosmium and hired ones cost money. A campaign that sets no carrier prices keeps free convoys.
- Facilities become part of the player's income, so the Senate's funding and the difficulty need another balance run.

## Order of work

1. **Transfers:** the screen, places as *From* and *To*, hired ships, supply ships, sources by arrival time.
2. **Selling:** *keep* or *sell above* at each facility, the market's monthly limit, standing orders, new prices.
3. **Balance:** simulated campaigns with none, one and four facilities, against today's income.

## Already changed

App 0.22.156: iron, gold, cosmium and dilithium are bought, sold and sent like other goods; what a supply convoy brought to a
base can be sold or sent too; a workshop's missing parts come from Earth when no company has them.

App 0.22.160: step 1. As built:

- A trip without cargo, to fetch goods or to go home, burns nothing and is not ambushed.
- Goods sent by hand leave at once; only automatic orders wait for company, and only they obey the switch.
- A ship is not hired for more than its goods would cost to buy.
- An own ship away from the goods is hardly ever quicker than a hired one at the same speed. With hiring on, own ships are therefore mostly
  used from the place they are stationed at.
- A cancelled automatic order is not given to the same place again for ten days; else it would be back within the hour.

## Decisions

By the developer, 2026-12-31:

1. Moving the player's own goods costs **cosmium as fuel, not money**: the supply ship and its salaried crew are already paid
   for as part of the operating costs.
2. A mine pays for itself in four to five months.
3. A hired ship is taken for automatic orders without asking, with a switch beside *Hire escorts* to turn it off.
