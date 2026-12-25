# The printed manual against the `interceptor` pack (2026-12-22)

The manual is `Manual.pdf` of the GOG release (124 scanned pages, read by OCR; page numbers are the
printed ones). Facts only, in our own words. "Program" says whether the rule was also seen in
`Interceptor.exe`. The pack was checked at app 0.22.79 by reading the code and data, not by playing.

## The GOG release and the CD copy

1,002 files are the same. Three differ: `Interceptor.exe` (GOG 2 Jul 1998, 3,008,000 bytes; CD
28 May 1998, 3,008,512 bytes), `EReg/eregreg2.ini` and the sound `at_5-4.wav`. The GOG program has the size, date and
build string of the official patch 1.2: a rebuild whose text changes are mostly about multiplayer and logging. Its code has
not been compared further; every address in these notes is the CD copy's. The pack loads from either copy without
a warning.

## Same in the pack, or made so in 0.22.79

| Manual | Pack |
|---|---|
| Launch controls: a probe button over a mission button; the target is picked on the map (p. 45-59) | Since 0.22.79 |
| Three map levels, the Frontier Map recentres on a click | Yes; the zoom steps were checked again in the program and are right |
| Bases: five views, zoom, rotate pad, three-way switch; defences in red; damage green and red; the module panel hidden until asked for (p. 67-72) | Since 0.22.79 |
| A few sensor probes in store at the start | Since 0.22.79 (three: *derived*) |
| Training and medical modules, five pilots each; ranks | Yes |
| One research topic a base; up to three downlinks add up | Yes |
| Eight bases | Yes |
| Six status reports | Yes |
| Interceptors turn back after 24 hours; a mission can patrol a region; redirecting needs a Communications Module (p. 45, 58) | Since 0.22.80 (`unknowns-2026-11.md` §21) |
| Production priority: Normal, High, Urgent (p. 69) | Since 0.22.80 (§21) |
| The pan ball and a drag on the minimap move the map | Since 0.22.81 (§24) |
| A pilot's photo in the dossier (p. 70) | Since 0.22.81 (§24) |
| Weekly report with advice; news; module and research boxes; debriefing table; briefing with every ship | Since 0.22.81 (§23, `strategy/README.md`) |
| Research: topic card, eight base rows with stop buttons, downlink monitor (p. 82) | Since 0.22.81 (§24) |
| Ships repair their systems in flight | Yes |
| Beam link key; hyperdrive countdown that can be aborted | Yes |

## Different, or missing

| Manual | Pack today | Program |
|---|---|---|
| An alien jammer probe interrupts research | Yes (0.22.87): one downlink a probe | On station (`0x55a2f4`), a probe of type 23 takes the first downlink not jammed of a base less than 2,000 units away (`0x4b7b6f`, flag +0x1c set by `0x421ea2`); its loss frees the link (`0x4b7d2c`). VERIFIED |
| A freighter's escort of corporate pilots can be hired when an order is sent (p. 68) | No (the engine has `logistics.escort_fee` since 0.22.85); the player may fly the escort when it is ambushed | not traced |
| Cancelling an order keeps the finished units (p. 69) | Not compared | not traced |
| A saved ship configuration can be ordered like a stock ship | Saved fits are put on ships that are there | not traced |
| A right click on an item or module opens its UFOpaedia page (p. 71, 81) | Yes, on every list (0.22.96) | not traced; which entry is about which item is DERIVED from their titles |
| A click on a module in the base's view dismantles it, and one on a free point places a new one | Yes, or from the list (0.22.86); each point takes its own kind of module (0.22.88) | `0x47e090` marks the points, `0x420aaf` decides (strategy README §3.3) |
| Help Wizards and the screen tour (p. 46-47) | Tips under the cursor only | not traced |
| Ten save slots, the last the automatic save, written before each mission (p. 111) | Since 0.22.83 (DEV-112); no names for them | `0x465af4` |
| Keys: D match speed, W cycle beam, M cycle missile, E ECM, B tractor, C cloak, I base modules as targets (p. 124) | Since 0.22.82 | `0x606cd8`, `0x4fff7b` |
| A pull-down menu bar over every strategy screen (p. 21-23) | None | `0x4a7f26` |
| Base information with inventory and ship pages (p. 78-79) | Since 0.22.83; the store is one list, not one for each cargo module | texts, buttons 200-202 |
| A module is put on a hardpoint by clicking it (p. 65) | Since 0.22.86; free points that take it yellow, those in use red | `0x47e090`, `0x47e2bc` |
| Reports and UFOpaedia open a sliding panel of icons first (p. 52, 84) | They open at once | WrappersDLL 5057, 5052 |
| Cockpit display: target, tracking, alien picture, damage, beam, missile, missile camera, radio (p. 86-101) | Five pages | in part |
| Orders to one wingman; taunts (p. 102-104) | Since 0.22.84 | flight README §22 |
| Simulator with its own pilots, records and mission kinds (p. 29-31) | One page of settings | in part |
| Injured pilots are sent to the medical module; health in the dossier (p. 71-78) | They heal by themselves | not traced |
| Months in debt, and shooting friends, have consequences (p. 33, 43) | No | not traced |
| A new campaign asks for the difficulty and the first base's name (p. 32, 45) | Difficulty is in the options | not traced |
| Quick Finder and a menu for objects close together (p. 48-49) | No | not traced |
| A switch between an entry's text and its figures in the UFOpaedia (p. 84) | No | not traced |
| Choose which pilot to fly as (p. 58-60) | On the briefing, by clicking a ship (0.22.81) | not traced |
| Wingmen retreat when the player's ship is lost | The mission ends | not traced |

The default keys follow the key chart (p. 124) since 0.22.82. Not built: the default display key (Esc) and
letterbox. Esc opens our menu.
