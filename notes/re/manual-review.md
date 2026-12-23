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
| Ships repair their systems in flight | Yes |
| Beam link key; hyperdrive countdown that can be aborted | Yes |

## Different, or missing

| Manual | Pack today | Program |
|---|---|---|
| Interceptors turn back after 24 hours of flight | No limit | An out-of-fuel notice exists (`0x5626d1`); the rule is not traced |
| A mission can be sent to patrol a region | Only to a contact or an enemy place | not traced |
| Redirecting ships in flight needs a Communications Module at the base | Always possible | not traced |
| An alien jammer probe interrupts research | No effect | not traced |
| A freighter's escort of corporate pilots can be hired when an order is sent (p. 68) | No; the player may fly the escort when it is ambushed | not traced |
| Production priority: Normal, High, Urgent (p. 69) | The queue's order only | not traced |
| Cancelling an order keeps the finished units (p. 69) | Not compared | not traced |
| A saved ship configuration can be ordered like a stock ship | Saved fits are put on ships that are there | not traced |
| A right click on an item opens its UFOpaedia page | No | not traced |
| A click on a module in the base's view dismantles it | From the list of modules | not traced |
| A drag on the Frontier Map, and the pan ball, pan the map | Right-drag pans; the ball is not built | pan ball: not traced |
| Help Wizards and the screen tour (p. 46-47) | Tips under the cursor only | not traced |
| Ten save slots | Three and the automatic one (DEV-112) | `0x465af4` |
| A pilot's photo in the dossier (p. 70) | None; no pilot pictures have been found in the data | search again |
| Wingmen retreat when the player's ship is lost | The mission ends | not traced |

The key chart (p. 124) differs from the engine's keys, which can all be changed in the controls menu.
