# Reverse-engineering notes: flight, combat and the strategy clock

Facts read from the player's own `Interceptor.exe` and `xcgen.dll` (CD release, 2026-11-21): formulas,
constants, table layouts and addresses. Neither code nor text from the originals is reproduced here.
**Verified** means read from the machine code. **Derived** means inferred from how the code uses a
value. Addresses are for the CD build (see `../wrappers/re-notes.md` for the PE layout; patch 1.2 is a
full rebuild with different addresses).

How it was read: Hopper Disassembler 5 headless (`hopper -e Interceptor.exe -l PE --intel-32 -a -Y
script.py`; the script walks `Document.getCurrentDocument().getSegmentByName('.text')` and writes
`proc.decompile()` for all 20,286 procedures to a scratch file; three procedures crash the decompiler),
plus `../wrappers/tools/d.py` for x87 code, which Hopper leaves as inline `asm`. Outputs stay in scratch.

## 1. GameSettings.ini → memory (verified)

The loader `0x5ee000..0x5f0b00` reads each key with `GetPrivateProfileInt`-style `0x44cd50(section,
key, default, file)` and stores it in a static table. Index order is fixed by the caller
(`0x4349c9`), not by the INI's section order.

| Table | Base (record 0) | Stride | Key fields (offset in record) |
|---|---|---|---|
| Hulls `Ship_*` | 0x73b830 | 0x70 | name +0x00 (0x18), Side +0x19, ProdTime +0x1c, Cost +0x20 (×1000), MaintCost +0x3c (×1000), HitPoints +0x48, CargoCapacity +0x4c, RollRate +0x54, YawRate +0x58, PitchRate +0x5c, AngularDamp +0x60, LockSpeed +0x64, MaxSpeed +0x68, Restrictions +0x6c |
| Beams | 0x740680 | 0x94 | Side +0x1, WeaponClass +0x52, Range +0x58, Damage +0x5c, EnergyCost +0x60, HitPoints +0x64, RepairRate +0x68 (never read), RechargeRate +0x6c, RateOfFire +0x70, Penalty +0x74 (float), Speed +0x78 |
| Missile launchers | 0x73c210 | 0x84 | AmmoType +0x58, Rounds +0x5c, HitPoints +0x60, RateOfFire +0x68 |
| Missiles | 0x73eee8 | 0x84 | WeaponClass +0x52, Speed +0x58, Duration +0x5c (s), ImpactDamage +0x60, ProximityDamage +0x64, HitPoints +0x68; `Range` and `Penalty` are never loaded (§5.2) |
| Equipment (armour, shields, engines, …) | 0x73f820 | 0x88 | EnergyCost +0x58, RechargeRate +0x5c, HitPoints +0x60, RepairRate +0x64 (never read), Range +0x68, Special +0x6c |
| `BeamRechargeRate` A–E | 0x73dc20 | 5 × int | |
| `ShieldRechargeRate` A–E | 0x73f7f0 | 5 × int | |
| `SensorsSetting{A,B,C}` LockTime / LockAngle | 0x740ba8 | 3 × (int, float) | |
| `Afterburners` Boost / Cost | 0x740660 / 0x740ba0 | | read, then used **only** by the multiplayer settings sync (`0x435814`); flight never reads them |
| Station HP charts `*HP` HP1–HP4, SD | 0x73f628 | 0x14 per chart, 11 charts in INI order | only **HP1** is read: `0x41f9fe` returns it as the station's maximum HP (XCOMBase, AlienBase, PirateArms/Raider/Base, Science, NovaScience); HP2–HP4, SD and the four Outpost/OPP charts have no references |

Indexes. Beams: 0 LaserCannon, 1 HeavyLaser, 2 GatlingLaser, 3 TracerCannon, 4 TrackingTracerCannon,
5 PhaseCannon, 6 PlasmaCannon, 7 PsiBlaster, 8 TachyonPulser. Missiles: 0 XWinder, 1 Fusion,
2 Permeator, 3 Doppelganger, 4 NovaBomb, 5 EleriumTorpedo, 6 EnvelopingFusionTorpedo, 7 Sidestep,
8 PassiveCloakingTorpedo, 9 ParallaxTorpedo. Equipment: 0–2 ArmorType1–3, 3–5 ShieldType1–3,
6 ShipDamageControlComputer, 7–9 EngineType1–3, 10 VectorControlThrusters, 11 DimensionJumpDrive,
12–14 SensorTargetingSystem1–3, 15 CloakingDevice, 16–17 ECMPodType1–2, 18 TractorBeam, 19–25 probes,
**26 ShieldType4 = accumulator shields** (`R_ACCUMULATOR_SHIELDS`). Hulls: 0–2 IntType1–3,
3 XCOMFreighter, 4 OutpostFreighter, 5–10 AlienType1–6, 11 AlienFreighter, 12–14 PirateType1–3,
15 PirateFreighter, 16–18 CorporateType1–3, **19 PattonClass**.

Difficulty is the global `0x740b9c`, 0 = Beginner … 4 = Superhuman (it indexes the five-entry
Goodies tables).

## 2. Ship record in flight (verified offsets, derived names)

`0x40ae10(class, owner)` creates a ship instance. Hull +0xec (from the hull's HitPoints, no difficulty
factor), shields fore +0xf0 / aft +0xf4, armour fore +0xf8 / aft +0xfc, mass +0xe8, hull class +0x12e,
fitted engine +0x12f, armour +0x130, shield +0x131, owner +0x133 (0 = X-COM), special systems +0x134
(6 bytes; masses in §5), beam mounts +0xa0 (6 × {next-fire ms, hit points, beam type}), flight-control health
+0x124 (starts at 40), engine health +0x118.

A per-ship **power block** (`0x4d44f9(ship)`): beam setting +0xc, shield setting +0xe (0–100 in steps
of 25 = A–E), special-system draw +0x10, **charge** +0x12 (0–1000), throttle +0x14 (−100…+100 %),
shield balance +0x16 (0 fore first, 1 split, 2 aft first). Start values: beams 50, shields 50,
draw 0, charge 1000, throttle 50, balance 1.

## 3. Energy, beam fire and shields

Once per second (`0x45a3cf` → `0x45813b` for each ship, verified):

* charge += `BeamRechargeRate[beam_setting / 25]` (0, 7, 10, 15, 22 per s), capped at 1000.
* **Cloaked** (flag bit 0 at ship +0x40): charge −= 50 per second instead of shield recharge. At
  0 the cloak drops, draw −= 50, and the object's motion fields reset.
* Otherwise shields gain `ShieldRechargeRate[shield_setting / 25]` (0, 1, 2, 3, 5 per s), halved
  when the shield generator is below 50 % of its HitPoints and zero below 25 %. The gain is shared
  by the balance setting (`0x457f1a`): fore first then the overflow aft, half each, or aft first.
  Each bank is capped at the maximum below.

Beam fire (`0x4fed62`, verified). Mode 2 fires every mount, mode 1 every mount of the selected type,
and mode 0 the selected mount. A mount fires when its timer has expired and charge > `EnergyCost`.
Each shot costs `EnergyCost` and sets the next shot `1000 / RateOfFire` ms later, so **RateOfFire is
shots per second per mount**. A mount above 50 % of its `HitPoints` fires at the full rate, one at
25–50 % at half rate, and one at 25 % or below cannot fire.

Mode 0 in full (`0x4ff6d3`–`0x4ff840`, verified): after a shot the selection moves to the next mount of the
same type, whose timer is set to `500 / RateOfFire` ms (doubled at 25–50 % health); the mount that fired gets
no timer. With no other mount of the type that can fire, the shot sets its own full period. So two guns take
turns half a period apart, and the type never changes by itself. The block starts at mode 0 with the first
filled mount (`0x4d0f7f`, `0x4d0f98`). The link key (`0x606cd8`) steps 0 → 1 → 2 → 0 whatever is fitted
(the manual, p. 88, says *full* is offered only with several types). The beam key (`0x4fff7b`) selects the next
mount of another type, wrapping round.

Bolts (`0x4fd32d`). Velocity is `Speed × aim direction`, **without the firing ship's velocity**.
Lifetime is `Range × 1,000,000 / Speed` ms, so **Range is in km** (DEV-008 confirmed).

Afterburner (flag bit 4, `0x601d95`). While on, it costs 100 charge per second (frame ms × 100 / 1000)
and adds `Thrust × 50 / mass` to the acceleration. It switches off when the charge cannot pay.

Maximum shield per bank (`0x40c333`) = `Special × f`. Maximum armour per bank (`0x40c4ca`) =
armour `HitPoints × g`. **Both banks start full; armour is per side.**

| Difficulty | f, X-COM | f, others | g, X-COM | g, others |
|---|---|---|---|---|
| Beginner | 1.50 | 0.40 | 1.30 | 0.50 |
| Experienced | 1.25 | 0.52 | 1.15 | 0.60 |
| Veteran | 1.00 | 0.64 | 1.00 | 0.70 |
| Genius | 1.00 | 0.76 | 1.00 | 0.80 |
| Superhuman | 1.00 | 0.88 | 1.00 | 0.90 |

Others: `f = max(0.1, 1 − (5 − d) × 0.12)`, `g = max(0.1, 1 − (5 − d) × 0.1)`. X-COM:
`1 + (2 − d) × 0.25` and `1 + (2 − d) × 0.15` when d < 2. The Patton class has shields × 3 and
armour × 4.

**Patton fit** (verified, `0x4094d2` → hull case `0x40a27a`; the Patton is created as an X-COM ship,
owner 0, by `0x55b0fe`): EngineType3 (9), SensorTargetingSystem2 (13), **ShieldType3** (5),
**ArmorType3** (2), and special system DimensionJumpDrive (11, `0x408662`). Its protection is therefore
**max shield per bank = ShieldType3 `Special` × f(X-COM) × 3** and **max armour per bank = ArmorType3
`HitPoints` × g(X-COM) × 4** (`0x40c333`, `0x40c4ca`); with the player's INI (500 and 425) that is
1,500 shields and 1,700 armour per bank from Veteran up (2,250 / 2,210 on Beginner, 1,875 / 1,955 on
Experienced). (Other X-COM-built ships get the best researched engine, armour, shield and targeting
system the same way: topics 35/36, 65/68, 67/27, 1/29.)

## 4. Damage (verified)

A beam hit (`0x45352c`) does `Damage − rand() % (Damage / 4 + 1)`, which is 75–100 % of `Damage`.
On Beginner and Experienced the player's own hits are × 1.15. On Beginner, hits **on** the player are
× 0.85. Then:

* PhaseCannon (5): × 1.5 against shields (multiplier `m` below).
* HeavyLaser (1) and PlasmaCannon (6) also knock the target (`0x45127b`).
* PsiBlaster (7): no damage; its own effect (`0x452bd0`).
* TachyonPulser (8): its own routine (`0x451b1e`).
* Accumulator shields (26): while the struck bank is up, an ordinary hit is not damage; a quarter
  of it is added to the shields.

A missile hit (`0x4539ec`) does `ImpactDamage` (direct) or `ProximityDamage`, each × 75–100 %.
Permeator (2) uses `0x451d75` and Enveloping (6) uses `0x45261b`; all others use the common path.
No difficulty factor applies.

Common path `0x454d25(target, attacker, damage, side, m)`, with side = fore or aft of the target:

1. **Shield bank** of that side (skipped entirely while the target is cloaked). If
   `shield ≥ damage × m`, the shield loses `damage × m` and nothing else happens. Otherwise
   `damage −= shield / m` and the bank goes to 0.
2. **Armour bank** of that side. If `armour ≥ damage` it absorbs everything. Otherwise
   `damage −= armour` and the bank goes to 0.
3. **Hull.** If the hull is below 75 % of the hull's HitPoints, 30 % of the remaining damage goes to
   the ship's systems instead (`0x44ddee`, §4.1). If `rand(100) < damage` (a chance of
   `min(damage, 100)` %), the **pilot** loses 1–3 health (`0x4516ae`, §4.2). *Corrected: this was
   earlier read as further system hits.*
4. If the hull is greater than the damage, it loses the damage. Otherwise the ship is destroyed
   (`0x4a10cf`).

### 4.1 System damage `0x44ddee(rt, damage)` (verified)

This routine takes the 30 % share. It makes up to 5 tries, each with `roll = rand(100) + 1`. A try
that finds the system missing or already at 0 still counts.

| Roll | System | HP field (maximum) | When damage ≥ the system's HP |
|---|---|---|---|
| 1–10, 26–35 | a random fitted beam mount | mount +0xa4 (beam `HitPoints`) | HP 0, the rest is lost |
| 11–25, 36–50 | a random fitted launcher | +0x54 (launcher `HitPoints`) | HP 0, its rounds (+0x50) cleared, the rest is lost |
| 51–60 | shield generator | +0x120 (equipment `HitPoints`) | HP 0, **the rest carries to the next try** |
| 61–70 | flight control | +0x124 (40) | HP set to **1**, the rest is lost |
| 71–80 | targeting sensor (type +0x132) | +0x11c | carries |
| 81–90 | main engine | +0x118 | carries; `0x44d874` (engine off) runs when destroyed, and also on some non-destroying hits (threshold not decoded) |
| 91–95 | hyperdrive | +0x128 (80) | not traced |
| 96–98 | a random special system (+0x134) | +0x100 + 4i | HP 0 |
| 99–100 | none; the damage is discarded | | |

The 50 % and 25 % thresholds inside this routine only choose messages. The effects themselves are
those in §3 (beams, shields) and §5 (engine, control). What a damaged sensor or hyperdrive does is
unknown.

### 4.2 Pilot injury `0x4516ae(rt, n)` (verified)

This applies only to ship objects (rt +0x44 = 1) whose pilot is alive. The pilot's health (pilot
record +0x24, a dword) drops by `n`:

* At 0 the pilot is unconscious: rt flag 0x1000 is set.
* Below 0 the pilot is dead: flag 0x1000 is cleared and 0x2000 set.
* Unless rt flag 0x8 is set, a dead pilot's ship becomes a tumbling wreck: thrust is zeroed, the
  object's angular fields +0x68/+0x6c/+0x70 get `rand() / 100` and +0x74 gets 1.0, and the velocity
  becomes 10 × an object axis.

Callers:

| Caller | n |
|---|---|
| Common path | 1–3, when the `min(damage, 100)` % roll succeeds |
| Permeator, Enveloping, a beam path | rand(3) + 1, always |
| `0x4a1372` (loss of the ship; corrected 2026-12-22, not a collision) | 5–10 |
| `0x605f58` | 20 |

### 4.3 Repair `0x458534` (verified)

Repair runs from the 1 s systems tick after the recharge (`0x45813b`). Each call repairs **2 points,
or 4 with a ShipDamageControlComputer** (special type 6, test `0x4092b6`), and all of them go to the
first item in this order that needs repair:

1. Engine
2. Hull +0xec
3. Shield generator
4. Flight control, up to 40
5. Hyperdrive, up to 80
6. Sensor
7. The first damaged beam mount, then launcher, then special system

**A destroyed system (HP 0) is never repaired**; for the engine, shield, sensor, mounts and
specials, repair needs HP > 0. With rt flag 0x8 (meaning unknown), a different branch repairs the
hull first. **The INI `RepairRate` keys are never read**: beams +0x68 (0x7406e8) and equipment +0x64
(0x73f884) have no code references.

### 4.4 Special beams and point defence (verified)

**TachyonPulser (8)** (`0x451b1e`) affects ships only. The struck side's shield absorbs 1:1, with no
`m` factor, and is skipped while the target is cloaked. Whatever is left **bypasses armour and hull**
and goes to a second system table, `0x44fe59`:

| Roll | System hit |
|---|---|
| 1–5, 11–15 | beam mount |
| 6–10, 16–20 | none (wasted try) |
| 21–30 | shield generator |
| 31–35 | sensor |
| 36–85 | engine |
| 86–95 | hyperdrive |
| 96–98 | special system |

The table has no launcher or control entries. A Tachyon hit also sets rt flag 0x10000, which slows
repair from every 1 s to every 10 s (`0x45a3cf`). Repair clears the flag once nothing is left to
repair.

**PsiBlaster (7)** (`0x452bd0`) does no damage.

* It needs pilots on both ships, and the target's pilot health must be > 0.
* Chance: `t = attacker.Psionics + 10 − target.Psionics`, minus 50 when the target carries
  ShieldType3 (equipment 5). The attack fails when `rand(100) > t`.
* Effect, with `b = 100 − target.Bravery`: b > 80 takes control (agent mode 2), 41–79 panic
  (mode 1), b < 40 flee (mode 3). At exactly 40 or 80 nothing happens (a quirk of the original).
* Duration: rand[30,000, 120,000) ms, through `0x5a49aa(mode, ms)`.
* It never affects the local player, who only hears a sound.

**Point defence.** There is no automatic PD turret. A beam bolt that strikes a missile object has a
90 % chance of applying the beam's `Damage`, with no 75–100 % roll. A missile with less HP than that
is destroyed (`0x455dfa`, so it detonates); otherwise its HP drops by the damage. Missile HP =
clamp(`HitPoints`, 10, 500), set at launch. Station `*_DEFENSE_MODULE_*` defences were not traced.

## 5. Flight model

### Player (`0x602154`, every frame; verified)

Per axis, with frame time `t` in seconds and stick input `s ∈ [−1, 1]` (keys give ±1):

* `x = min(speed / LockSpeed, 1)`.
* `u_roll = RollRate × s × 0.08`.
* `u_pitch = PitchRate × s × 0.08 × (1 − x)`, and the same for yaw with YawRate. **Roll is not slowed
  by speed.**
* `k = (1 − 0.1 × AngularDamp) × 4 × q`, where `q = max(control health, 1) / 40`; undamaged, `q = 1`.
* Exact first-order step (`0x6020b2` / `0x6020fc`): `ω ← ω·e^(−kt) + (u/k)(1 − e^(−kt))`. The
  rotation angle is the integral of that, so **the steady rate is `u/k` rad/s** and the time constant
  is `1/k`.
* When `q < 1` (damaged controls), a random wobble proportional to `(1 − q)` and to `x` is added.
* Angles are in **radians**: `XCGENRotateObject` → `xcgen 0x10008dd0` integrates the orientation
  quaternion directly by them.

Worked example, Lightning (Roll 200, Pitch/Yaw 100, AngularDamp 2, LockSpeed 1000): `k = 3.2`,
τ = 0.31 s. Roll is 5.0 rad/s (286°/s). Pitch and yaw are 2.5 rad/s (143°/s) at rest, falling
linearly to 0 at 1000 m/s.

Thrust (`0x601d95`). Engine power `p = (100 − ((beam + shield) / 3 + draw)) / 100`, which is 0.67 at
the start. `a = EngineType.Special × 1000 (N) × p × throttle% / mass`. Reverse throttle is halved.
An engine below 50 % health gives × 0.5, below 25 % × 0.25, and below 15 % nothing. A tractor-beam
tow adds the towed ship's mass, or 100,000 kg for anything else. The thrust is applied along the nose.

Linear motion (`xcgen 0x10007300`). **`dv/dt = a − 2v`**, stepped exactly with `e^(−2t)`. So the
terminal speed is `a / 2` and the speed time constant is 0.5 s. Then, for the player, velocity is
**scaled back to MaxSpeed** whenever it exceeds it (`0x60313c`), afterburner or not.

Mass (`0x407880`, kg) = hull base + 250 with a shield + Σ rounds × per-missile mass + special
systems (jump tables 0x407e57 / 0x407e73): ShipDamageControlComputer 100, VectorControlThrusters 450,
DimensionJumpDrive 350, CloakingDevice 550, ECMPodType1 and 2 200 each, TractorBeam 300, engines and
sensors 0. Hull bases: IntType1 / Pirate1 / Corp1 6,700; IntType2 / Pirate2 /
Corp2 12,700; IntType3 / Pirate3 / Corp3 22,700; AlienType1 5,500; AlienType2 and 4 11,000;
AlienType3 19,000; AlienType5 and AlienFreighter 110,000; AlienType6, all freighters 157,000;
Patton 250,000. Per missile: XWinder 85, Fusion 940, Permeator 370, Doppelganger 1,145, Nova 11,000,
Elerium 70, Enveloping 670, Sidestep 230, PassiveCloaking 440, Parallax 210.

Worked example, Lightning (75 kN, ≈ 8,300 kg as fitted): at the start settings and 50 % throttle,
`a ≈ 300 m/s²` and terminal speed ≈ 150 m/s. At full throttle it is ≈ 300 m/s. With beams and
shields at A it is ≈ 450 m/s. The afterburner adds ≈ 450 m/s² (+225 m/s terminal), and MaxSpeed
600 caps the total.

### AI (`Agents.cpp`; verified)

AI ships do **not** use the hull's RollRate etc. Each agent turns at a constant clamped rate,
`clamp(request, ±max) × t`, with no damping (`0x585bf6`). Its per-axis maximum is
`table[class] × (2.0, 2.0, 3.0)` rad/s (`0x58645f`; table at 0x67cee0, 3 floats per class):

| Class | × 2.0 | × 2.0 | × 3.0 |
|---|---|---|---|
| IntType1, Corp1 | 1.05 | 1.00 | 0.85 |
| IntType2, Pirate2, Corp2 | 0.85 | 0.70 | 0.50 |
| IntType3, Pirate3, Corp3 | 0.75 | 0.65 | 0.50 |
| XCOMFreighter | 0.50 | 0.50 | 0.10 |
| AlienType1 | 1.15 | 1.05 | 1.25 |
| AlienType2 | 0.85 | 0.85 | 0.25 |
| AlienType3 | 0.65 | 0.65 | 0.50 |
| AlienFreighter | 0.35 | 0.35 | 0.10 |
| Patton | 0.15 | 0.15 | 0.05 |
| Others (OutpostFreighter, AlienType4–6, Pirate1, PirateFreighter) | 1.00 | 1.00 | 1.00 |

Which axis is which is derived; the third (× 3) is probably roll. Agents with no class get
(2, 2, 3). The value 225, 100 or 250 at agent +0x144 (`0x5863dd`) is **not a cruise speed**: it is
the obstacle look-ahead distance in metres (see §5.1 below).

Units of the turn request (verified): the requested angle errors come from `0x5f4371`, which returns
**degrees** (`× 180 / π`), while `XCGENRotateObject` takes radians. So the clamp is applied to a
degree error and the result is used as radians: above the per-axis maximum the agent turns at the
maximum, below it the per-frame step is `error° × t` rad, which closes almost all of a small error
in one 60 Hz frame. When the pilot's accuracy roll fails (below), `0x585bf6` runs in its second mode
for that frame: step = `error° × 0.06 × t`, no clamp (a sluggish frame).

### 5.1 AI speed, attack and fire control (`Agents.cpp`; verified unless marked)

**Agent record** (offsets in the agent object): rt index +0x8, rt record pointer +0xc, hull class
+0x10, **speed factor S** +0x14, **throttle** +0x18, target rt index +0x6c, target distance +0x70,
turn maxima +0x27c/+0x280/+0x284, look-ahead +0x144, trigger interval +0x148 (ms), last beam shot
+0x14c, last missile +0x150, last weapon choice +0x154, pilot temperament +0x2bc.

**Thrust.** AI ships never run the player's thrust routine (`0x601d95` is called only from the player
routine `0x602154`). An agent writes its acceleration straight into the xcgen object:
`a = S × throttle` along the nose (`0x585b5f`). xcgen's motion step (`0x100073e0` → `0x10007300`)
applies `dv/dt = a − 2v` to every object, so **terminal speed = S × throttle / 2**. Mass, engine
type, engine damage, power settings, afterburner and the hull's `MaxSpeed` play **no part**: the
MaxSpeed cap (`0x60313c`) sits inside the player routine, and no Agents code reads engine health
+0x118 or control health +0x124.

Throttle setters: `SetThrottle(x)` (`0x585a1b`) clamps x to [−0.25, 1.0]; `SetSpeed(v)`
(`0x585a79`) sets throttle = v / S (formation keeping); `0x585aec` scales it (× 1.25 is used). The
constructor default is 0.5. Seen in manoeuvres: 0.25, 0.5, 0.75, 1.0, and in obstacle avoidance 0.5
when the obstacle is nearer than half the look-ahead, else 0.75.

S per hull class (agent factory `0x5a3152`, jump table by hull class; then `0x58645f` clamps S to
**[100, 500]**, a value below 100 becoming 100). `rand[a,b)` is `0x4050d0`, d the difficulty 0–4:

| Classes | Constructor | S before clamp | S used | Top speed (S/2) |
|---|---|---|---|---|
| IntType1, Pirate1, Corp1 | `0x592205` | rand[100,150) + 25d + 500 | 500 | 250 m/s |
| IntType2, Pirate2, Corp2 | `0x592ba4` | … + 550 | 500 | 250 m/s |
| IntType3, Pirate3, Corp3 | `0x593305` | … + 600 | 500 | 250 m/s |
| XCOM, Outpost, Pirate freighters | `0x593be9` | 100 + rand % 75 | 100–174 | 50–87 m/s |
| AlienType1, 2 | `0x58ca7b` | rand[50,100) + 40d + 300 | 350–500 | 175–250 m/s |
| AlienType3 | `0x58d92c` | rand[50,100) + 30d + 400 | 450–500 | 225–250 m/s |
| AlienType4 | `0x58f153` | rand[100,150) + 600 | 500 | 250 m/s |
| AlienType5 | `0x590790` | uniform float [200, 250) | 200–250 | 100–125 m/s |
| AlienType6 (base agent) | `0x585133` | 175 + rand % 175 | 175–349 | 87–175 m/s |
| AlienFreighter | `0x5912ed` | 100 + rand % 75 | 100–174 | 50–87 m/s |
| Patton | `0x59444a` | 0 | 100 | 50 m/s |
| Drone (`drone01`, `0x5a3edd`) | `0x58c5ed` | 250 | 250 | 125 m/s |

So the difficulty term only matters for AlienType1–3 (every fighter class is at the 500 cap).

**Look-ahead** +0x144 (`0x5863dd`, from pilot record **+0x28** via `0x410a56` — the pilot **grade** 0–4,
`../unknowns-2026-11.md` §5; earlier called "temperament"): 0 → 225 m, 2 → 100 m, anything else (and no pilot) → 250 m. `0x587065` / `0x58f33b`
cast `XCGENLineOfSight` from the ship along its **velocity** for that distance and steer and slow
when it hits something.

**Pilot record** (from `0x40fb76` on the pilot table at 0x6bb8d8; labels from the pilot screen at
`0x537ef1`): Intelligence +0x2a, Stamina +0x2b, **Accuracy +0x2c**, Flying ability +0x2d,
Aggressiveness +0x2e, Bravery +0x2f, Psionics +0x30, health +0x24. A ship with no pilot record uses
50 wherever a pilot value is needed (25 in weapon choice). Whether alien ships carry pilot records is
not confirmed (derived: they do not, so they use the defaults).

**Attack routine** `0x588891`, used by every fighter class (IntType/Pirate/Corp 1–3, AlienType1–4,
drone); the freighters, AlienType5–6 and Patton do not call it. Per frame against a ship target:

1. Range `dist` = agent +0x70. Beyond 1,750 m the aim point is the target's position (pure
   pursuit), the fire mode is set to 0, and beyond 3,000 m, when the temperament is non-zero or
   d > 2, the agent sprints: `a = 1.25 × 0.85 × S` (terminal ≈ 0.53 S).
2. Within 1,750 m it **leads**: aim = target position + target velocity × `T` + offset, with
   `T = dist / Speed` of the selected beam type (beam table +0x78; power block +0x1c). The accuracy
   `A` (%) is: with no pilot, 50; with d ≥ 2, the pilot's Accuracy; with d < 2, agents whose side byte
   (+0x1c, from object +0xc0 bits 24–31; 0 = X-COM, derived) is 0 get clamp(Accuracy, 50, 100) and others clamp(Accuracy, 25 + 10d, 50 + 10d). Then with 50 % chance
   `T × = A/100`, otherwise `T × = 2 − A/100` (under- or over-lead by `1 − A/100`). If `A < 50`,
   the roll `chance(A)` fails and `dist > 200 m`, a lateral offset of uniform 15–25 m, random sign,
   along the target's x or y axis (50/50) is added.
3. It turns toward the aim point (`0x585bf6`), in the sluggish mode when `chance(A)` fails.
4. Fire mode (power block +0x18): when the yaw error is under 5°, `chance((Intelligence + Accuracy)
   / 2)` sets mode 1 (all mounts of the selected type), otherwise mode 0 (the selected mount).
5. **Beam fire** when all hold: |yaw| and |pitch| error < `C = 2.5 − 0.25 (4 − d)` degrees (1.5° on
   Beginner … 2.5° on Superhuman); `dist < R = 2500 − 125 (4 − d)` m (2,000 … 2,500); a line of
   sight along the nose for `R` hits the target or nothing; and `now − last shot > +0x148`. Then
   `0x4ff900` fires through the player's beam path (`0x4fed62`: charge, `EnergyCost`, `RateOfFire`
   and mount damage all apply). +0x148 is 0 for every class except the drone
   (1,500 + 50 (4 − d) ms) and AlienType1–2 (500 + 60 (4 − d) ms). An rt object without a power
   block fires beam type 6 (PlasmaCannon) through `0x50040e` instead.
6. **Missile fire** is tried first, in the same cone/range block: a missile slot is selected (power
   block +0x1e), the lock timer (power block +0x20) is running, `dist < R / 2`, more than 5,000 ms
   since the last missile, and `chance(5 + 2d)` per frame. The lock timer starts when both errors are
   within ±5° and resets to "none" when either leaves. A NovaBomb (missile 4) fires at once when the
   agent's flag +0x2b8 is set. Otherwise the code fires only while `now < lock start + LockTime`
   (`0x458c12`: LockTime of the fitted SensorTargetingSystem1–3, 0 with no sensor). As read, that
   makes an AI ship without a sensor unable to fire missiles; the comparison may be inverted in the
   original (derived).
7. Under 250 m it switches to state 3 (break off, `0x585828`).

Against a non-ship target (rt types 2 and 10–20), it aims at the target position or a hardpoint
without lead.

**Weapon choice** `0x5853b8`, at most every 3,000 ms (+0x154). With `W = 0.75 × Intelligence +
0.25 × Flying` (25 with no pilot) it re-picks the selected beam type from its mounts:

| Range | Preferred | Alternatives (each later one replaces with 33 %) | Never chosen |
|---|---|---|---|
| ≤ 1,500 m | GatlingLaser, PhaseCannon | LaserCannon, PlasmaCannon, TachyonPulser | Heavy, Tracer, TrackingTracer, Psi |
| > 1,500 m | HeavyLaser, PhaseCannon | Laser, Gatling, Tracer, TrackingTracer, Plasma | Psi, Tachyon |

It takes the preferred mount with `chance(W)`, else an alternative with a second `chance(W)`, else
keeps the current one. If the selected missile slot is empty, it selects the first launcher slot
with rounds left that is not a NovaBomb. Hull classes 8–10 (AlienType4–6) skip the whole routine
and keep their initial selection.

### 5.2 Missiles (verified unless marked)

**Sensor lock.** The loader (`0x5f0093`) stores `LockAngle` as `180 / (LockAngle / 1000)` and
`0x458e37` turns it back into `π / stored`, so **`LockAngle` is in millidegrees** and `LockTime` in ms:

| Sensor (ship +0x132) | Setting | LockTime | Cone half-angle | Range vs ships | Range vs rt types 2–5 |
|---|---|---|---|---|---|
| SensorTargetingSystem1 (12) | A | 2,500 ms | 2.5° | 3,000 m | 5,000 m |
| SensorTargetingSystem2 (13) | B | 2,000 ms | 5° | 4,000 m | 6,000 m |
| SensorTargetingSystem3 (14) | C | 1,500 ms | 6° | 5,000 m | 7,000 m |

`0x458c12` returns the LockTime: 0 with no sensor or while the ship is cloaked. The lock update
`0x458cf8` runs every frame **for the local player only** (`0x45a646`), on power block +0x20
(−1 = none):

* A target counts as on target when it is within range and the angle between the nose and the
  target is within the cone. For rt types 2, 4 and 5, a line of sight along the nose to that range
  must hit the target instead.
* On target, the timer grows by the frame ms. Off target, it shrinks by the frame ms and becomes −1
  below 0, so a lock decays as fast as it builds.
* Once the timer passes LockTime, the cone doubles (`0x459064`).
* A guided shot with timer < LockTime launches **unguided** (`0x4ff972`).
* Cloaked ships cannot fire missiles.
* The AI keeps its own lock timer (§5.1).

**Launchers** (`0x4ff972`). There are 5 mounts at ship +0x50 + 16·i: rounds (word) +0x50, next fire
(ms) +0x58, launcher type +0x5c. A mount fires only when its HP / launcher `HitPoints` > 0.25 and it
has rounds left. The next shot is `1000 / RateOfFire` ms later (**shots per second**), doubled at
≤ 50 % mount health. Mounts of the same type alternate, and the next one is ready after
`500 / RateOfFire` ms. `Rounds` fills +0x50 (derived).

**Units and unread keys.** `Duration` is in seconds (expiry `now + Duration × 1000`, `0x4fe74d`).
PassiveCloaking (8) never expires. An expired missile is removed by `0x457855` without a blast,
so it is a dud (derived). **The missile `Range` and `Penalty` keys are never read** (loader block
`0x5eea3c–0x5eec6a`). Missile `HitPoints` is clamped to [10, 500] (`0x4fe77b`); its final use is
unknown.

**Guidance** (base class `0x5952c3`, per frame `0x596227` → `0x595721`). Agent fields: Speed +0x2c,
mode +0x28 (0 straight, 1 homing, 2 aim point), throttle +0x38 (starts at 1.0), turn limit
+0x3c = 2.5.

* For the first 250 ms it flies straight: accel = nose × Speed.
* Homing aim point: the target's position when d < 100 m (always for Permeator). Otherwise **lead =
  target position + v̂ × 200 × d / Speed**, a fixed 200 m/s rather than the target's real speed.
  Targets slower than 50 m/s get no lead.
* Turn (`0x595520`): each axis `clamp(error°, ±2.5) × t` rad, so **at most 2.5 rad/s**, plus
  roll = 0.3 × yaw (none for Sidestep).
* Throttle, with e = max(|yaw|, |pitch|) error in degrees:
  * Off target (e > 5°, d < 7,500 m and throttle > 0.2): −0.1 per frame when e > 15°, −0.05 when
    e > 10°, −0.025 when e > 5°.
  * On target (e ≤ 2° and throttle ≤ 0.9): +0.05 per frame.
* Commanded acceleration is `max(throttle × Speed, 250)` along the nose.
* xcgen drag **does** apply to missiles (§15.1), so the speed settles at half the command.
  Permeator writes its velocity directly.
* Lock loss: when |yaw| and |pitch| both exceed 170°, the lock is lost, except for Enveloping (6)
  and PassiveCloaking (8).
* Cloaked target: every 2–3 s the missile keeps the lock with chance `50 + 2d` % when the
  launcher's side code (rt +0x2c) is 9, otherwise `50 − 5d` %. This is the only difficulty term in
  missiles.
* Sidestep (7) adds a lateral 2.5 m/s² per degree of error beyond ±10°.
* The target gets rt flag 0x8000, an incoming-missile warning (derived).

**Fuse and blast** (`0x455dfa`). A collision (`0x4574cc`, rt types 10–20) counts as d = 1 for the
struck object. A missile also detonates when it is within 25 m and the error exceeds 45° (passing
the target). Every object at d < 15 m takes `ImpactDamage`, and at 15–200 m `ProximityDamage`. Each
hit is × 75–100 %, with no distance falloff. rt types 3 and 0x20 are skipped for proximity, and no
side filter was seen (derived).

**Permeator (2)** (`0x451d75`) and **Enveloping (6)** (`0x45261b`) against ships:

* Permeator: half the damage runs the struck side's normal chain (shield, skipped while cloaked →
  armour → hull). The other half **skips the shield** and goes armour → hull.
* Enveloping: half the damage runs the **fore** chain and half the **aft** chain, whatever side was
  hit. Its per-frame routine `0x596955` only adds particles.
* Hull step in both: below 75 % hull, 30 % of the hull damage goes to systems (`0x44ddee`), and
  the **pilot always loses 1–3 health** (`0x4516ae`, §4.2). There is no `min(damage, 100)` %
  roll, and no shield factor m.
* Non-ship targets use `0x45481f`.

Missile agent classes (factory `0x5a425d`): base for 0–2, 5 and 7; Doppelganger `0x596320` (per
frame `0x5965b0`); Nova `0x596af0` (`0x596dea`); Enveloping `0x596796`; PassiveCloaking `0x597a37`
(`0x597b9b`); Parallax `0x597386` (`0x5974e4`). The Doppelganger, Nova, PassiveCloaking and
Parallax per-frame routines are not traced.

## 6. Strategy clock (verified)

`GameClock::SetSpeed(n)` = `0x411f74` (n = 0–5). Game time (seconds) advances by
`elapsed_ms / 1000 × rate[n]`, with `rate` at 0x66f6f0 = **5, 60, 300, 1800, 3600, 86400** game-seconds
per real second (5 s, 1 min, 5 min, 30 min, 1 h, 1 day per second). The dial has no pause hole: the
slowest speed is 5× real time, and the "OK (5 SECS)" / "Return to base (5 secs)" buttons select it.
Modal dialogs pause and resume the clock with `0x4120b7` / `0x41207f`.

## 7. Still open

Settled since the first pass (2026-11-22): the station HP charts, station shields and damage routing,
the alien base hard points and the station turrets (§8). How pilot stats act in battle (§9). The agent
states, so that `0x5a5be0` is a heading-alignment helper rather than speed matching (§10). The
engine-off threshold, the meaning of rt flag 0x8, and the fact that sensor and hyperdrive damage
change nothing (§11). Nova, Doppelganger, Parallax and PassiveCloaking (§12, which corrects §5.2 on
PassiveCloaking expiry). Off-screen battles (§13) and how results reach the campaign (§14).

Still open:

* Settled (`../unknowns-2026-11.md`): the "temperament" field is the pilot grade, pilot +0x28 (§5); the
  gimballed turret aim (§6); outpost/OPP pools (§8).
* AI: (was) what the pilot "temperament" field means. It is read only by `0x58645f`
  (look-ahead) and by two strategy routines (`0x5b35a9`, `0x5b4262`), and no pilot screen labels
  it — now settled as the pilot grade. Whether alien ships carry pilot records: the AlienType3 agent reads one when it exists, with
  a fallback when it does not (§8.8), so this is still not settled. Whether the AI missile-lock
  comparison (§5.1 step 6) is really inverted.
* Missiles: whether xcgen drag applies to missile objects, and the final use of missile
  `HitPoints` beyond point defence.
* Stations: whether destroying a hub also destroys its modules (no cascade code was found). The per-difficulty interval
  formulas of the capital-ship turrets (§8.8).
* Auto-resolve: what `0x406a1a(side, −1500 / −1000)` stands for after a successful defence of an
  outpost or OPP (§13.5). It is applied to the side's money field (+0xd0 + 4·side) on `0x6c7a70`
  (derived).

## 8. Stations in flight (verified unless marked)

### 8.1 Station record and the `*HP` charts

The base manager object `0x6c49c0` holds up to 20 station records (`0x14`, asserted in
`BaseData.cpp`) with a stride of 0x26c. The fields used in battle are: side +0x00 (byte; 0 =
X-COM, 9 = alien, 0xa = pirate), subtype +0x04 (word), **hull** +0x34 (`0x41f9ad` reads it, and
`0x4205d9` / `0x420577` add to it), **shield pool** +0x38 (`0x41f774` reads it; `0x41f922` adds
to it and clamps at 0), the shield-generator slot index +0xc4, and a module table at +0x40
(33 slots, `rand % 33` in §13).

The chart table at 0x73f628 is described in §1. **Only HP1 is ever read.** The loader stores HP2,
HP3, HP4 and SD at 0x73f62c…0x73f638 (`0x5f053d…0x5f059a`), and nothing else reads those
addresses. `0x41f9fe` chooses the chart by side and subtype:

| Side | Subtype | Chart |
|---|---|---|
| 0 | any | XCOMBaseHP |
| 9 | any | AlienBaseHP |
| 0xa | 1 / 2 / other | PirateArmsHP / PirateRaiderHP / PirateBaseHP |
| other | 3 / 4 / other | ScienceHP / NovaScienceHP / XCOMBaseHP |

The Outpost and OPP charts are never selected here, but `0x5f0bc1` copies their **HP1 and SD** into the
outpost manager's table at 0x73f3f8 (HP max and shield max of outposts and OPPs; `../unknowns-2026-11.md`
§8). Outposts and OPPs keep their own HP in other managers (§8.3).

### 8.2 Station shields: one pool

Each station has **one shield pool**, with no fore and aft banks. Its maximum (`0x41f7c5`) is
hard-coded by the type of the module in the station's shield slot (+0xc4), and is 0 when the slot
is empty or the module is gone:

| Module type (exe enum, §8.6) | Maximum |
|---|---|
| 8 / 9 / 10 = M_XCOMShieldGeneratorType1 / 2 / 3 | 2,000 / 3,000 / 4,000 |
| 63 / 64 = M_ALIENShieldGeneratorType2 / 3 | 3,000 / 4,000 |

The INI has no key for these capacities. Only one shield module counts; generators do not add up.

* **Recharge.** `0x45a17a`, called from the 1 s systems tick `0x45a3cf`, adds `min(max − pool, 2)`,
  so **2 points per second**. A quirk of the original: the maximum is read through the rt at
  `0x684720` (the mission's station, derived), not through the station being recharged.
* **Generator destroyed:** the pool **drops to 0** — module removal `0x4244ff` (reached from module damage
  `0x4204cd` when the module's HP hits 0) clears slot +0xc4 and sets the pool +0x38 = 0; the recharge has no
  `max > 0` test but adds nothing when `max ≤ pool`. A newly added generator starts full.
* **Outposts and OPPs.** rt types 4 and 5 recharge their own pools in the same way (+2 per tick,
  `0x427d0b` / `0x427a7c` and `0x427d5d` / `0x427b21`).

### 8.3 Damage routing (`0x454d25`, by rt type at rt +0x44)

The rt table `*0x684710` has a stride of 0x4c. Fields: object +0x00, extension +0x1c, owner id
+0x20, base id +0x24, side code +0x2c, parent rt +0x30, flags +0x40, type +0x44.

* **Type 2, station hub** → `0x454854(rt, attacker, dmg, hit point, direct)`.
  * The pool absorbs the hit. The pool counts as 0 while rt flag bit 0 (cloak) is set. If the pool
    drops to 0, the overflow is `dmg − old pool`.
  * The overflow, or the whole hit when the pool is already 0, goes to the hull (`0x4205d9`). At
    hull ≤ 0 the station is destroyed (`0x4a10cf`).
  * On an alien base it first tries the hard points (§8.4).
  * There is no difficulty factor and no armour.
* **Type 3, station module.** While the station's pool is above 0, the hit goes to the **hub's
  pool**: `0x454854` is called on the parent rt +0x30. When the pool is 0, the module's own HP
  takes it (`0x420387(base, module, −dmg)`, from the module's `HitPoints`, derived). At 0 the
  module is destroyed (`0x4a10cf`).
* **Type 0x20, alien base tendril.** The same rule applies: the hub's pool while it is up, then
  the tendril's slot in the hard-point table (§8.4).
* **Types 4 and 5, outpost and OPP.** These have their own shield and hull calls (`0x427d0b`,
  `0x427bc6`, `0x4279bf`; `0x427d5d`, `0x427c4e`, `0x428a9e`).
* **Type 1, ship.** The §4 path.

### 8.4 Alien base hard points (`0x4cf9e1`, side 9 → `al-base01`)

The station gets a 0xa0-byte extension (rt +0x1c) with 8 slots: a position (3 floats at 12·i), a
radius at +0x60 + 4i, and HP at +0x80 + 4i. Unused slots have HP −1.

| Slot | What | HP | Radius / position |
|---|---|---|---|
| 0 | Connection point (`S_GREP_363`) | 1,400 | 124 m sphere at model (0, −217, 0) |
| 1–3 | Tendrils: the objects found in **attach slots 1–3** of the `al-base01` XCGEN object (object +0xa0 table, 12-byte entries, child pointer at +8), each registered as its own rt object of type 0x20 (`0x4d2ac9`); `S_GREP_364` | 550 each | none: the exe leaves position 0 and radius −1; a tendril is hit through its own object's geometry |
| 4–7 | unused | −1 | — |

* **Connection point.** A *direct* beam or missile hit carries an impact point and the flag
  `direct = 1` (passed by `0x45352c` and `0x4539ec`; the half-damage paths through `0x45481f`
  pass 0). When such a hit lands within 124 m of the connection point while the pool is down,
  `0x45336b` takes it from the connection point instead of the hull.
* **Destruction.** When no slot has HP > 0, the alien base is destroyed (`0x4a10cf`), **whatever
  its hull**.

So an alien base falls to hull 0 *or* to its four hard points (1,400 + 3 × 550 = 3,050 points
behind the shields) — **either** (verified: both `0x454854` and the hard-point paths call `0x4a10cf`).

**No overflow from hard points to the hull** (verified): a connection-point hit is consumed whole (its
HP may go negative); a tendril hit is consumed whole while the slot is above 0 and ignored once it is at
0 (`0x454d25`, type 0x20 branch). Only *pool* overflow (`dmg − old pool`) continues to the connection
point or hull. A destroyed tendril triggers a 100 m explosion effect and `0x4a397d` (derived: removes the
part). Where the attach slots' children come from (xcgen's object loader, not the exe) is **unknown**;
the XMSH manipulators of `al-base01` with ids 1–3 sit 120° apart at radius ≈ 287 m and height ≈ 213 m
(derived candidate positions).

### 8.5 What destroys a station

| Station | Destroyed by |
|---|---|
| Any | Hull (+0x34) ≤ 0 |
| Alien base | Also: all hard points at 0 (§8.4) |

Modules are separate rt objects. **No code was found that destroys a hub's modules with it**
(unknown). When the shield generator is destroyed, module removal (`0x4244ff`) clears its slot and
sets the pool to 0 (`0x4246db`, verified; see §8.2); a newly added generator starts full.

### 8.6 Station turrets (`*DEFENSE_MODULE*` modules in flight)

The `*_DEFENSE_MODULE_*` sections of **Think.ini** are the alien strategic AI's build priorities
(`PriorityA/B`, `DCountA/B`, `ReservesA/B`). They have nothing to do with flight.

The exe's own module enum (loader `0x5f1b3c…0x5f206b`, the second argument of `0x5ef513`) is not
the INI order:

| Module | X-COM | Alien |
|---|---|---|
| Hub | 0 | 37 |
| Beam defence: Laser, Heavy, Gatling, TrackingTracer, Phase, Plasma, Tachyon | 25–31 | 52–58 |
| Missile defence: XWinder, Permeator, Elerium, Enveloping, Sidestep, Parallax | 19–24 | 46–51 |
| Shield generator 1–3 | 8–10 | — |
| Shield generator 2–3 | — | 63–64 |
| ECM 1 | 15 | 43 |

Other ids: hangar 1, personnel 2, cargo 3, probe 4, downlinks 5–7, cloaking 11, sensors 12–14,
ECM 2 16, training 17, advanced damage control 18 (alien 35), communications 32, medical 33,
tractor 34; alien 36 = cargo … 66 = training.

**Beam type of a defence module** (`0x598143`): Laser 0, Heavy 1, Gatling 2, TrackingTracer 4,
Phase 5, Plasma 6, Tachyon 8. **No module fires TracerCannon (3) or PsiBlaster (7).**

**Turret object** (class vtable 0x6628e0, constructor `0x598347`, per frame `0x59a962`). Fields:
beam type +0x04, rt +0x0c, target +0x10, last shot +0x34, interval +0x38 (default 500 ms),
accuracy % +0x2c (clamped 1–99), kind +0x28 (0 = fixed beam, 1–3 = gimballed), sub-object
+0x1c, arc +0x5c (degrees × π/180), range +0x60 (default 2,500 m), side code (byte, derived)
+0x18, LOS flag +0x190. Shots are taken only after `last + interval`.

**Fixed beam turret** (`0x59a500`, per frame):

1. If the target is within range, it aims at target + target velocity × (distance / beam `Speed`):
   the full lead, with no error in the lead time.
2. When `chance(accuracy)` fails and the distance is over 200 m, it adds a lateral offset of
   uniform ±20 m along the target's x or y axis (50/50).
3. It fires (`0x500338` → `0x50040e`) when the aim lies within the arc of the turret's facing and,
   with the LOS flag set, a 5,000 m line of sight hits nothing, the target, or an object of
   another side.

It uses **no energy and no charge**, and its damage is the beam's `Damage`. The gimballed kinds
(`0x5992b9` / `0x599d0a` / `0x59970f`) slew two axes by at most 0x4000 angle units per frame and
fire alternately from two barrels (±1.2 m) once aligned. Their aim leads the target at a fixed 2,000 m/s,
they apply **no accuracy error**, and they accept only targets in front of the mount
(`../unknowns-2026-11.md` §6).

**Missile turret** (class `0x59abcb`, per frame `0x59afa7`). Range 5,000 m, arc 85°, a 2,000 ms
value at +0x2c (lock time, derived), interval `5000 − 25d + rand[0, 50)` ms, a count at +0x34
(5 on the alien base; from the module on the X-COM base: rounds, derived). The missile type comes
from `0x598251` (module type → missile).

**Per station** (dispatcher `0x59db90`; d = difficulty 0–4). Accuracy values are `rand[a, b)`.

| Station | Builder | Turrets | Range / arc | Accuracy | Interval (ms) |
|---|---|---|---|---|---|
| X-COM base (side 0) | `0x59c124` | one gimballed turret (kind 1 or 2) per beam-defence module of its 33 slots; missile turrets per missile module | 5,000 m | rand[60 − 5d, 100 − 5d) (**worse on harder levels**) | `1000 / RateOfFire` of the module's beam (the INI key) |
| Alien base (side 9) | `0x59cc07` | one fixed turret per beam-defence module; missile turrets per missile module | 5,000 m, 85° | rand[40 + 5d, 75 + 5d) | `1000 − 25d + rand[0, 50)` |
| Pirate arms dealer (subtype 1) | `0x59d6c9` | 5 Laser turrets, all always built (no chance roll), table 0x67d430 (stride 0x38: beam, position, facing, range, arc, acc base, acc per d, interval base, per d, LOS) | 2,000–3,000 m, 85–125° | 65–75 + 5d | 950–1,250 ± 10–25·d, + rand[0, 50) |
| Pirate raider / pirate base (subtypes 2, 5) | `0x59d8fc` | table 0x67d548 has 10 rows but rows 3, 5, 6, 8 are **never** built: raider (subtype 2) = the 6 rows always; pirate base (subtype 5) = each of the 6 rows **skipped** when `chance(25 + 5d)` succeeds, so present with 75 − 5d % (verified, `0x59d936`; `0x405070` = `rand % 100 < p`) | 2,250–3,000 m, 75–125° | 50–60 + 7d | 800–950 − 15–25·d, + rand[0, 50) |
| Science stations (3, 4) | — | none | | | |

**Pirate turret tables** (read for #114 from the player's exe, Track A, 2026-11-22; verified). Rows of
0x38 bytes: beam type, position xyz, facing xyz (model space, the original's axes), range m, arc°,
accuracy base, per d, interval base ms, per d, LOS flag. Every row is Laser (0).

| Table | Row | Position | Facing | Range | Arc | Acc | Interval |  LOS |
|---|---|---|---|---|---|---|---|---|
| 0x67d430 arms dealer | 0 | (0, 188, 0) | (0, 1, 0) | 3,000 | 125 | 75 + 5d | 950 + 25d | 0 |
| | 1 | (77.119, −101.5, 0) | (0.70711, −0.70711, 0) | 2,000 | 85 | 65 + 5d | 1,250 − 25d | 1 |
| | 2 | (−72.997, −101.5, 0) | (−0.70711, −0.70711, 0) | 2,000 | 85 | 65 + 5d | 1,250 − 25d | 1 |
| | 3 | (0, 82.587, 74.832) | (0, 0, 1) | 3,000 | 90 | 65 + 5d | 1,000 − 10d | 0 |
| | 4 | (0, 82.587, −75.168) | (0, 0, −1) | 3,000 | 90 | 65 + 5d | 1,000 − 10d | 0 |
| 0x67d548 pirate raider / base | 0 | (0, 337, 0) | (0, 1, 0) | 3,000 | 125 | 50 + 7d | 950 − 25d | 0 |
| | 1 | (0, −287, 0) | (0, −1, 0) | 3,000 | 125 | 50 + 7d | 950 − 25d | 0 |
| | 2–9 | (0, ±115.443, ±91) and (±91, ±115.443, 0) | outward along x or z | 2,250 | 75 | 60 + 7d | 800 − 15d | 1 |

(Rows 2–9 in order: (0, 115.443, 91) +z; (91, 115.443, 0) +x; (−91, 115.443, 0) −x; (0, 115.443, −91) −z; then the
same four at y −115.443.) The positions lie on the `ARMS4` and `PBASE3` meshes' surfaces (their bounding
boxes reach y 188 and y 337). The dispatcher `0x59db90` calls the arms dealer builder `0x59d6c9`
for subtype 1 (all 5 rows), and `0x59d8fc(arg)` for subtype 2 with arg 0 and subtype 5 with arg 1
(jump table 0x59df3a; subtypes 3–4 build nothing). `0x59d8fc` **never builds rows 3, 5, 6 and 8**
(it skips them before creating the turret), and with arg 1 skips each remaining row when
`chance(25 + 5d)` **succeeds** (`0x405070` returns 1 when `rand % 100 < p`). So the raider has 6
turrets and the pirate base 6, each present with 75 − 5d %. *This corrects "10 turrets, some only
with chance(25 + 5d)" above.*

**Mine rings** (`0x4d12fe(type, ?, centre, orientation, count, radius)`, verified): mine `k` of
`count` is placed at `centre + R × rotate(orientation · angle(k × 0x10000 / count, 0, 0)) · (0, 0, 1)`,
so a ring of evenly spaced mines `radius` out, in the plane the orientation sets. Mesh by type
(table 0x73f4ac and the names it loads): 0 `albeam3` (beam mine), 1 `a_expmin` (explosive), 2
`missmine` (missile). The alien base lays type 2 at radius 4,000 m round its centre with
orientations (0x4000, 0, ±0x4000), and type 1 at 2,000 m round its centre + its rotation × (0, 500, 0)
with orientations (±0x2000, 0, 0). Which axis each angle of `0x49a811` turns about, the mines'
trigger and what a missile mine does are not traced.

The alien base also gets **mines** (`0x4d12fe`, mine table 0x73f4ac):

* With d > 3 and `chance(50 + 5d)`: two lines of `d/2 + 2` missile mines, 4,000 m apart.
* With d > 0 and `chance(25 + 5d)`: two lines of `d + 5` type-1 mines, 2,000 m apart.
* **Layout** (verified, `0x4d12fe`): each "line" is a **ring**: mine k of n sits at the unit X vector
  rotated by yaw `65536·k/n` (`0x49a811(yaw, pitch, roll)`: angle 1 about Y, 2 about X, 3 about Z, 65,536
  units per turn), then by the set's orientation, scaled by the ring radius and added to the centre.
* **Trigger** (derived): contact. Mines are collidable objects with radius field 10.0 (object +0x78) and
  a collision callback (`0x4574cc`); the mine record keeps the INI `Range` (0 for all three mine types).
  Beam mines (`albeam3`) also get a turret agent.

+0x118 of the station agent is 2,000 (alien), 2,500 (X-COM) or 3,000 (others); its use was not
traced.

### 8.7 How strong a station is in the auto-resolve

See §13.2. There, a station's beam and missile modules count with fixed weights. Its ECM type 1
modules add 100 each to its defence.

### 8.8 Turrets on capital ships and freighters (verified, #115)

Set-up API (`0x5985bc` fixed: beam, position, facing, rt, side, range; `0x59865a` gimballed: beam,
kind, sub-object, rt, side, range; then arc `0x59852c` (degrees), accuracy `0x598574` (clamped 1–99),
interval `0x598553` (ms), LOS flag `0x59a1e2`). Defaults from the constructor `0x598347`: kind 0
(fixed), accuracy 50, interval 500 ms, range 2,500 m when ≤ 0, **LOS off**. `S` = the ship's turret
skill base (25 with no pilot; AlienType3/4 take it from the pilot, see the AlienType3 row). d = difficulty
0–4. Positions and facings are model co-ordinates (m).

**Every capital-ship and freighter turret is a fixed turret (kind 0); none is gimballed.** Only the
X-COM base uses gimballed turrets.

| Class (set-up) | # | Beam | Position | Facing | Range | Arc | Accuracy | Interval (ms) | LOS |
|---|---|---|---|---|---|---|---|---|---|
| AlienType3 (`0x58dd9b`) | 1 | Phase | (0, −2, 0) | down (0, −1, 0) | 3,000 | 85° | S − rand[5,15) | 50(4 − d) + 900 | off |
| | 2 | Plasma | (0, −4.25, 0) | down | 2,500 | 95° | S | 25(4 − d) + 750 | off |
| | 3 | PsiBlaster | (0, 3, 0) | up (0, 1, 0) | 2,000 | 90° | S − rand[10,35) | 200(4 − d) + 4,500 | off |
| | 4 | Plasma | (0, 4.25, 0) | up | 1,500 | 92° | S − rand[5,15) | 50(4 − d) + 500 | off |
| AlienType4 (`0x58fac7`) | 1 | Phase | (0, −0.41, −9.82) | (copied, not decoded) | 1,500 | 45° | S − rand[5,15) | 50(4 − d) + 750 | off |
| AlienType5 (`0x59098b`) | 2 | TachyonPulser | (±13.27, 7.2, 10.31) | (copied) | 1,000 | 85° | 50 + 5d | rand[1,000, 1,250) − 25d | off |
| | 1 | TachyonPulser | (0, −5, −15) | back (0, 0, −1) | 275 | 15° | 0 → clamped to 1 | 0 (every frame) | off |
| AlienFreighter (`0x591527`) | 1 | Plasma | (0, −23, 0) | down | 1,000 | 85° | 25 | rand[750, 850) − 25d | off |
| | 2 | Plasma | (0, 27, 0) | up | 1,000 | 95° | from the pilot (float → int) | rand[750, 850) − 25d | off |
| X-COM, Outpost, Pirate freighters (`0x593e13`) | 1 | LaserCannon | (0, 4.27, 161.68) | forward (0, 0, 1) | 2,000 | 85° | 25 | rand[750, 850) − 25d | **on** |
| | 2 | LaserCannon | (0, 40.94, −77) | back (0, 0, −1) | 2,000 | 80° | from the pilot | rand[750, 850) − 25d | **on** |

**Patton:** its constructor (`0x59444a`) is the base agent `0x585133` with no turret set-up, so it
has **no turrets** (derived). The earlier "Patton (`0x5946c2`)" row was wrong: `0x5946c2` is the
**beam-mine turret** helper, called only from the mine set-ups `0x4d12fe` / `0x4d193e` (2 turrets,
arc 75°, interval rand[1,500, 2,500 − 125d), beam, range and side from the caller).

**Stations:** the X-COM base's turrets (`0x59c124`, gimballed kinds 1 and 2) and the alien base's
fixed turrets (`0x59cc07`, arc 85°) both set **LOS on** (`0x59a1e2(1)`); the pirate tables carry their
own LOS byte per row (+0x34).

**Freighter turrets in detail** (`0x593e13`, read for #115 from the player's exe, Track A; verified).
`S` = the pilot record's Accuracy byte (+0x2c), 25 with no pilot. Two fixed (kind 0) Laser turrets:

| Turret | Position (model, original axes) | Facing | Range | Arc | Accuracy | Interval (ms) | LOS |
|---|---|---|---|---|---|---|---|
| 1 | (0, 4.27, 161.68) | (0, 0, 1) | 2,000 | 85° | S | rand[750, 850) − 25d | on |
| 2 | (0, 40.937, −77) | (0, 0, −1) | 2,000 | 80° | (int)(S × 0.75) | rand[750, 850) − 25d | on |

Both positions lie inside the `XFRE98-5` / `P-FRE98-5` meshes (z −176 … 179, y −55 … 55).

*Reconciling the two freighter readings (Track A, #115 follow-up):* in both `0x593e13` and the alien
freighter's `0x591527` the value passed to `0x598574` for turret 1 is the local at ebp−0x10, which is
the pilot record's +0x2c byte when a pilot exists and `0x19` (25) only when it does not; turret 2 passes
`(int)(that × 0.75)` (`fild` / `fmul [0x662098]` = 0.75 / `0x64d888`). So turret 1 = S (25 with no
pilot) and turret 2 = int(S × 0.75): the table above's "25" and "from the pilot" are the no-pilot value
and the 0.75 factor of the same S. The engine follows this reading.

## 9. Pilot stats in battle (verified)

Pilot record: Intelligence +0x2a, Stamina +0x2b, Accuracy +0x2c, Flying +0x2d, Aggressiveness
+0x2e, Bravery +0x2f, Psionics +0x30, **rank +0x29** (derived: ranks 0–4), health +0x24.

| Stat | Flight (real time) | Auto-resolve (§13) |
|---|---|---|
| Accuracy | lead-time error and offset aim, sluggish turn frame (§5.1); fire mode; turret accuracy on AlienType3/4 | offence 0.95; defence 0.05 |
| Intelligence | fire mode `chance((Int + Acc)/2)`; weapon choice `W = 0.75 Int + 0.25 Fly`; retreat rolls (below) | offence 0.5; defence 0.75 |
| Flying | weapon choice (0.25) | offence 0.6; defence 0.4 |
| Bravery | Psi effect band (§4.4); retreat rolls | offence 0.7; defence 0.6 |
| Stamina | retreat on a Nova (below) | offence 0.35; defence 0.55 |
| Aggressiveness | not read by any flight routine | offence 0.75; defence **−0.75 × Agg when Agg > 85, −0.5 × Agg when 70 < Agg ≤ 85** |
| Psionics | Psi attack and defence (§4.4) | — |
| Health | injury and death (§4.2) | — |

No stat changes the player's own turn rates or hit rate; for the player, aim is the player's.

**AI retreat** (`0x587949`, per frame for fighter agents). Each roll succeeds with `chance(p)`;
success sends radio message 8 or 0x20 and `0x586b63(1)` (state 5, jump out).

1. **Nova detonation.** Once per ship (flag +0x2b9), when a Nova bomb has gone off
   (`0x6a3e18` and `0x6a3e14` set, §12) and the mission type is not 18. With `b = 100 − Bravery`,
   `i = 100 − Intelligence` and `s = 100 − Stamina`; **p** is clamped to [5, 95]:

   | Rank | p |
   |---|---|
   | > 3 | 0.5b + 0.25i + 0.25s − 25 |
   | 2–3 | 0.6b + 0.1i + 0.05s + 25 |
   | ≤ 1 | 0.25b + 0.1i + 0.05s + 50 |
   | no pilot | rand[50, 75) |

2. **Disarmed.** At most every 5 s (+0x158), at least 5 s after the last state change (+0x278),
   and for combat hulls only (`0x5a5710`: not the freighters 3, 4, 11, 15 or Patton 19). When the
   ship has **no beam mount left** (all six +0xa8 type bytes −1), with `b = 100 − Bravery`;
   p clamped to [5, 85]:

   | Rank | p |
   |---|---|
   | < 2 | 0.7b + 40 |
   | 2 | 0.6b + 25 |
   | ≥ 3 | 0.5b |
   | no pilot | rand[50, 75) |

There is **no retreat on hull damage** and no fatigue model: Stamina is read only here and in the
auto-resolve. "Temperament" (+0xa0) remains unknown (§7).

## 10. AI agent states (`0x585828`, verified for the fighter family)

`0x585828(n)` sets the state +0x274 and its start time +0x278. Entering state 2 runs the weapon
choice `0x5853b8`. The IntType1 per-frame routine `0x59289c` (the same pattern recurs for every
fighter class):

| State | Meaning | Exit |
|---|---|---|
| 1 | Search | acquire a target (`0x58070f` when `0x6a3e0c` is set, else the preset target +0x5c) → 2 |
| 2 | Attack (`0x59262d` → `0x588891`) | target gone → 1; under 250 m → 3, then with `chance(25)` and d > 1 a radio call `0x5862be(7, 4000 ms)` |
| 3 | Break off (`0x592730` → manoeuvre `0x58a316`) | only when the manoeuvre ends (verified): no target → 1; else back to 2 if the target is **more than 1,200 m** away, or, once more than `5000 − 500d` ms have passed in state 3, with `chance(25)` regardless of range; otherwise another break-off manoeuvre. On re-engaging it resets the fire mode (`0x58843d(0)`), sets +0x5c0, picks manoeuvre 6 and stores the target's position |
| 4 | Re-evaluate (`0x592825`) | flag +0x5c0 → 3; a target → 2; else → 1 |
| 5 | Retreat / jump out (`0x586b63`) | |
| other | | → 1 |

`0x5a5be0` (one caller, `0x58c500`) turns an object toward another object's heading and returns
the angle error. It is **not speed matching**, which is `SetSpeed` (`0x585a79`, §5.1).

## 11. Systems (verified)

* **Engine off.** In `0x44ddee`, when an engine hit leaves the engine with HP / engine `HitPoints`
  **below 0.15**, it runs `0x44d874`, the same as when the engine is destroyed. `0x44d874`:
  * zeroes the object's thrust (+0x5c…+0x64) and power-block fields +0x18…+0x20;
  * sets **rt flag 0x8**;
  * drops the afterburner and related flags;
  * de-cloaks (`S_GREP_337`, cloak drag values 200 / 0.3 / 1.0).

  So **rt flag 0x8 means "engine dead / disabled"**. That explains the repair branch (hull first)
  and the dead pilot without a tumble (§4.2–4.3).
* **Sensor and hyperdrive damage do nothing.** The sensor HP +0x11c and the hyperdrive HP +0x128 are
  read only by creation (`0x40ae10`), damage (`0x44ddee`, `0x44fe59`, network copies `0x4ee28a` /
  `0x4f0726`), repair (`0x458534`), save/copy (`0x408118`, `0x40d574`, `0x40da2a`, `0x4f8368`) and
  display. The lock routines (`0x458c12`, `0x458cf8`) and the jump code never read them.

## 12. Special missiles (verified unless marked)

* **NovaBomb** (per frame `0x596dea`; its constructor `0x596af0` sets `0x6a3e14`). Verified
  2026-11-22 for #119:
  * **The detonation does no damage**: there is no radius and no damage call in `0x596dea`,
    `0x501228` or the object removal `0x4d2d08(bomb, 1, 2)`; no ship is destroyed by it. Its effects
    are the message 0x47, `0x6a3e18` = 1 (which triggers the AI retreat roll, §9) and the mission
    check: in mission type 8 the bomb object is just removed; in every other mission the "Nova
    fired" flag `0x684768` is set and the mission is evaluated at once (`0x4db064`).
  * **60 s later** (`0x5011e6(1)`): the flag is set, the mission is evaluated, and the flight ends
    (`0x461413`). The final-mission evaluators (`0x4dc1f5`, `0x4dee7d`) count a fired Nova as a **win
    (outcome 1) when an X-COM Patton (hull 19) is still in the battle**; the other branch was not
    traced. A win plays message 0x3a and the **victory music cue** (5, 3) (`0x550fd5` is the music system,
    `../unknowns-2026-11.md` §11.1), a loss message 0x39 and the defeat cue (5, 1). Counter 0x71c458 (index 134, outside the scored 0–133) counts Nova endings.
  * **Messages 0x46–0x49** are wingman radio messages; `0x4035c2` maps them to voice-phrase (wave)
    numbers **33, 34, 35, 36** (case table 0x404568 → 0x404418; logged as "Incoming Message ...
    WAVE %d"). Each wave n plays the speaker's clip `{M|F}Pilot{v}{nn}` (`../unknowns-2026-11.md` §11.4).
  * **Radio message → wave** (`0x4035c2`, byte table 0x404568 → case table 0x404418; verified): fixed
    waves 4→5, 5→6, 9→11, 10→12, 11→13, 12→14, 13→15, 14→55, 15→16, 23→56, 24…32→52…60,
    35→39, 36…45→37, 48…52→51, 53→37, 54→49, 55→50, 56→8, 57→16, 58→15, 59…74→22…37 (so the Nova
    messages 70…73 → 33…36), 75→39, 76→38, 78→3, 82→3, 86→6, 91→4, 113→7, 114→8. Other ids pick a
    random wave from a small set (e.g. 1 or 4; 9, 10 or 1) or compute it (`0x402361`), and some are
    **rejected** (no wave, logged "Rejected Wingman Message"). **Message 7 — the break-off call — is
    rejected: it plays nothing** (its case `0x40397d` leaves the wave at −1).
  * Timeline from launch: +2.5 s it spins; +20 s it grows ×1.1; +30 s message 0x46, particles,
    ×1.5; +55 s it grows ×1.25 per frame; **+60 s it detonates** (message 0x47, the object is
    removed, `0x6a3e18` = 1).
  * Then 60 s more: message 0x48 at 32 s before the end, 0x49 at 13 s before, and at the end
    `0x5011e6(1)` ends the flight (`0x461413`, derived).
  * The detonation triggers the AI retreat roll of §9.
* **Doppelganger** (`0x5965b0`). While the launcher and its decoy object (+0x110) live, every
  rand[5,000, 6,000) ms, if flag +0x48 is set, it calls `0x586691(0x5a6760(0))`. This makes AI
  agents retarget the decoy (derived). When either dies, the decoy is removed.
* **Parallax** (`0x5974e4`). 1 s after launch it spawns two extra `al-prlx5` objects, ±20 m
  along the missile's lateral axes, with their own particle emitters (decoy images, derived).
* **PassiveCloaking** (`0x597b9b`). 1 s after launch it cloaks (`0x47bd69(rt, 10.0, 1)`) and drops
  its emitters. When near its target it de-cloaks and homes (`0x595473(1, target)`).
  **Correction to §5.2:** it does expire, after `min(Duration × 1000, 10,000)` ms. It is then
  removed through `0x457855` 500 ms later, as a dud.

## 13. Off-screen battles: the combat simulation (`CombatSim.cpp`, verified)

### 13.1 When it runs

`SceneManager` `0x4e634b(plan, flown)`: when the player does not fly the encounter (`flown` = 0),
a `CombatSim` object (0xc2c bytes, constructor `0x4845a2`) is created and started
(`0x488ec5` → `0x486f71`). The encounter kind (`0x44ccc0`) decides the set-up:

| Kind | Set-up |
|---|---|
| 5 | ship vs ship (both flight plans) |
| 0 / 1 / 2 | X-COM base / outpost / OPP (base type 1 / 2 / 3) |
| 3, 4, 6 | assert: never simulated |

* **Who takes part.** Up to 10 flight plans (+0xc04). Their ships go into three lists of 50
  entries of 0x14 bytes: X-COM +0x08, aliens +0x3f4, others +0x7e4, with counts +0x3f0, +0x7dc and
  +0xbcc.
* **When.** The first round is 18,000 game-seconds (5 h) after the start, then one every 3,600 s
  (`0x487f85`; game time from `0x412181` on the clock `0x6bb700`).
* **Joining.** If one of its ships enters real-time combat, the sim ends with "exited due to
  realtime resolution" (`0x4893aa`, called from agent code), and the fight continues in flight.

### 13.2 Ratings (fixed at the start, ships re-rated after each hit)

Each entry holds: id +0, **offence A** +4, **evasion B** +8, **attack C** +0xc, **defence D** +0x10.

From the pilot (`0x485900`; A = B = 0 with no pilot):

* `A = (0.6 Fly + 0.7 Brav + 0.5 Int + 0.35 Sta + 0.75 Agg + 0.95 Acc) / 385`
* `B = (0.4 Fly + 0.6 Brav + 0.75 Int + 0.55 Sta + 0.05 Acc − k·Agg) / 235`, with `k = 0.75`
  when Agg > 85, 0.5 when 70 < Agg ≤ 85, else 0.

From the ship (`0x48568d`; C = D = 1 with no ship record). Base values by hull class (jump table
0x48577b):

| Hull classes | C | D |
|---|---|---|
| XCOMFreighter, OutpostFreighter | 10 | 5 |
| IntType1, AlienFreighter, PirateType1 | 25 | 10 |
| IntType2, AlienType1, PirateType2 | 50 | 35 |
| IntType3, AlienType2, PirateType3 | 60 | 45 |
| AlienType3 | 95 | 50 |
| AlienType4 | 150 | 100 |
| AlienType5, AlienType6 | 10 | 10 |
| classes ≥ 15 (PirateFreighter, Corporate 1–3, Patton) | uninitialised (a quirk of the original) | |

Then:

* `C += 50·(sensor − 11)` for SensorTargetingSystem1–3 (50 / 100 / 150), and +25 with
  VectorControlThrusters.
* `D += 0.75 hull + 0.85 (armour fore + aft) + 0.95 (shield fore + aft)`, then +75 with a
  CloakingDevice, +50 with VCT, +75 with a ShipDamageControlComputer, and +60 with an ECM pod.
* **The weapons fitted do not count.**

A station (`0x484de0` and `0x485549`):

| Base type | C | D | A, B (uniform) |
|---|---|---|---|
| 1 (base) | Σ beam modules × (Laser 10, Heavy 20, Gatling 25, TrackingTracer 28, Phase 30, Plasma 35, Tachyon 17) + Σ missile modules × (XWinder 5, Permeator 15, Elerium 25, Enveloping 35, Sidestep 15, Parallax 10) | 1,000 + 100 × ECM-1 modules + current shield pool | [0.65, 0.95), [0.65, 0.95) |
| 2 (outpost) | uniform [150, 250) | uniform [350, 1,000) | [0.5, 0.95), [0.75, 0.9) |
| 3 (OPP) | 100 + rand % 50 | 250 + rand % 500 | [0.5, 0.95), [0.5, 0.8) |
| 4 | 0 | 10 | 0.01, 0.05 |

### 13.3 One round (`0x487f85`)

1. **Who wins the hour.** Each side with ships scores `rand % 50 + 50 · N_side / N_total`, where
   N is a **ship count**. The highest score wins the hour. Only the winning side attacks.
2. **Share sent against the station** (f; only when the station exists and is not the winner's own;
   integer division):
   * f = 1 when one enemy side is empty;
   * otherwise `max(N_enemy) / N_winner` is 0 or ≥ 1, so **f ∈ {0, 0.9, 1}**.
3. **Each winning ship i (slot order).** It attacks the station (`0x487478`) when f ≥ 1 or
   `i·f ≥ rand(100)/100` (the alien list uses `(i + 1)·f`, a quirk). Otherwise it attacks a random live ship (`0x4878a3`): of the
   second-listed enemy side with probability 1/3 (`rand % 3 == 0`), else the first, and the k-th
   live entry with `k = rand % 50`.
4. **Duel, ship vs ship.** Up to `clamp(dt / 3600, 1, 10)` exchanges, where dt is the elapsed time
   passed in. Each exchange is an attacker shot, then a return shot if the target survives:
   * The shot hits with `chance(100·A_att)`.
   * The target then dodges with `chance(100·B_tgt)`: `frac = clamp((C_att − D_tgt)/D_tgt, 0.01, 1)`.
     If it does not dodge: `frac = clamp((C_att + D_tgt)/D_tgt, 1, 1.5)`.
   * `0x486571` applies the damage. It clamps frac to [0.25, 1.5] and then **does not use it**
     (a quirk of the original): **a hit always does full damage.**
5. **Duel, ship vs station.** Up to `clamp(dt / 3600, 1, 5)` exchanges: the ship shoots, then the
   station returns fire if its C > 0.

### 13.4 Damage in the sim

**A hit on a ship** (`0x486571`). The damage is:

* with chance 1/50, when the attacker has missile rounds (+0x50) and a launcher type (+0x5c): one
  round is spent and the damage is the missile's `ImpactDamage`;
* otherwise the first beam mount's `Damage` (+0xa8);
* with no beam mount, 25 + rand % 10;
* from a station: by base type, 25 + rand % 100, 25 + rand % 50, 10 + rand % 20, or none.

There is no 75–100 % roll and no difficulty factor. Then:

1. A random shield bank (50/50) absorbs it. If the bank holds, the hit ends there.
2. The rest goes to a random armour bank (50/50). If it holds, the hit ends there.
3. Then the hull: if `hull ≥ damage`, the hull loses the damage.
4. Otherwise the ship is destroyed: event 5 (`0x48740e`, `0x48962e`), the hull is set to 0, the
   **pilot record is deleted** (`0x40fcb9`) and the ship is deleted (`0x40d3bf`). The ejection
   chance +0xbfc (0.1) is rolled, but both outcomes are the same code, so **the pilot always dies**.

There are no system hits and no pilot injuries.

**A hit on a station** (`0x485aea`, X-COM base path). The damage is:

* with chance 1/25, a missile's `ImpactDamage` (one round spent);
* otherwise the first beam's `Damage`;
* with no beam, 25 + rand % 50.

It is multiplied by frac (here frac *is* used, clamped to [0.25, 1.5]). Then:

1. The pool absorbs it; overflow goes on, with the message "Shields killed on base".
2. With `chance(75)` (`0x405070(75)`), a random slot of 33 (`0x42ca30`). If a module is there,
   damage ≥ its HP destroys it: event 7, `0x424491`, and on an X-COM station `0x4270e9(0, −1, 250)`
   (250 to the aliens' tally, derived). Otherwise the module loses HP (`0x42030d`). **Damage that
   hits a module never reaches the hull.**
3. An empty slot, or the other 25 %: the hull. Damage ≥ hull destroys the station: event 6,
   `0x424457`, and on an X-COM station `0x4270e9(0, −1, 2500)`. Otherwise the hull loses it, and a
   **damage stage** counter +0xbe4 rises (event 1) each time the hull falls below
   `(4 − stage) × HP1 / 4`.

Outposts and OPPs use the same pattern on their own managers (`0x6c7a70`; "Shields killed on
outpost").

### 13.5 End (`0x486bae`, after each round)

The lists are recounted. The sim ends when only one side, or only the station's side, is left.

When the station is X-COM's and every attacker is gone, event 0xc runs, and `0x406a1a(side, x)`
applies −1,500 for an outpost or −1,000 for an OPP to the side's money (meaning unknown, §7).

The end routine `0x486a37` logs "Base %d hitpoints after combat" and frees the flight plans.

## 14. Flight results and the campaign (derived)

Flight and the auto-resolve work on **the same ship records** (`0x40bd59` on the ship table
`0x6bb7c0`): hull +0xec, shields and armour +0xf0…+0xfc, mounts, system HP. **Damage taken in
either mode stays on the craft.** A craft destroyed in the sim is deleted with its pilot
(`0x40d3bf`, `0x40fcb9`). Station hull, shields and modules likewise live in the base manager
record (§8.1), so a damaged base stays damaged. The between-battle repair rate on the strategy
layer was not traced.

## 15. Second pass over the combat code (2026-12-22, app 0.22.68; verified unless marked)

d is the difficulty index 0–4.

### 15.1 Missile motion

* The xcgen object constructor (`0x1000eb00`) sets flags = 1 and the launch ORs in only 0x82, never
  the no-drag bit 0x1000. So a missile moves like a ship: `v = v·e^(−2t) + (a/2)(1 − e^(−2t))`, with
  its push along the nose. It settles at max(throttle × Speed, 250) / 2 and slides through turns.
* It is launched with velocity = nose × max(ship velocity · nose, 1 m/s). PassiveCloaking is pushed
  out sideways instead: velocity 1, acceleration 75, both against the launcher's axis.
* With its target lost it pushes along the nose at full Speed.
* OpenInterceptor uses this launch under Simple physics only; under Realistic the missile keeps the ship's
  whole velocity (the developer's decision, 2026-12-22).

### 15.2 ECM

Every 10 s (0x2710 ms) each ECM pod checks every missile that has a target, whoever fired it
(`0x459cfb`). Within Range (250 / 500 m) the missile loses its target when
`(rand(1024) & 0x64) < Special`. The masked value is one of 0, 4, 32, 36, 64, 68, 96, 100, so
Special 10 and 25 both give 2 in 8 = 25 %. The code measures the range to object number i, the
missile's slot, instead of to the missile: a bug in the original. No effect of ECM on sensor locks was
found.

### 15.3 Collisions

Each ship takes `min(trunc(closing speed / 2), 60)` through the ordinary chain, on the side struck,
only above 20 m/s and only against objects of more than 4 m radius.

### 15.4 When hit (vtable slot 9)

| Class | Routine | Effect |
|---|---|---|
| AlienType1, 2 | `0x58cb47` | breaks off: 45 % (always in state 4) |
| AlienType3 | `0x58efac` | at most every 750 ms, 50 + 5d %: a sideways or vertical acceleration of ±250–450 m/s², × 0.95 a frame (`0x58ef6f`); 35 %: its direction of travel is reversed; 10 %: a turret takes the attacker |
| AlienType4 | `0x59036a` | breaks off only while searching, or 75 % in state 4; not while attacking |

AlienType3's thrust follows a direction of travel (+0x2c0) that is separate from its nose.
Hits also knock the ship (§16.1).

**A missile on its way** (AlienType1 and 2, `0x58d100`, vtable slot 4; traced 2026-12-22): one that tracks the
pilot and is nearer than 1,000 + 150d m makes it break off (state 3) with the missile as its target; with
25 + 10d % it also starts manoeuvre 6 (`0x588534`), whose steps are not traced.

### 15.5 What the aliens carry (`0x5a3657`)

By alien tech level 1–3 (1 outside a campaign); m = 12 × (year − 2067) + month. ArmorType1 only at
d ≥ 2, else none. At tech 1–2, ShieldType1 at d ≤ 1, else ShieldType2.

| Class | Fit |
|---|---|
| AlienType1 | one Plasma. Tech 3: ShieldType2, Phase instead with (15 + m) % |
| AlienType2 | three Plasma. Tech 1: Elerium × 3. Tech 2: the first beam Phase with (25 + m) %; 25 % Elerium × 3, else Parallax × 3. Tech 3: ShieldType2, cloak, the first beam Phase with (50 + m) %, 50 % two launchers of Elerium × 3, else one of Parallax × 3 (it replaces the first, `0x5a3d3f`) |
| AlienType3 | Phase, Plasma, Psi, Plasma; three launchers of Enveloping × 3. Tech 2: ShieldType2 and cloak. Tech 3: ShieldType3 and cloak |
| AlienType4 | accumulator shield, cloak, Phase × 2, Tracer × 2, Psi; PassiveCloaking × 3 and Fusion × 3 (× 4 at tech 3) |
| AlienType5 | EngineType1, tractor, Tachyon × 2 |
| AlienType6 | ShieldType1, ArmorType1 |

### 15.6 What the pirates carry (`0x409579`)

It follows the topics X-COM knows. Engine 3 with 25 % (topic 35), else 2 with 50 % (36); armour 3
with 25 % (65), else 2 with 50 % (68), else 1 (PirateType3 always 2); shield 2 with 50 % (27), else 1;
sensor 2 with 50 % (29). Each pair of beams: Gatling with (25 + 5d) % (34), else Plasma with
(15 + 5d) % (48), else Laser. Missiles only at d ≥ 2, a random type up to the best X-COM knows; a
launcher is empty with 25 / 15 / 10 % by type. No ECM and no damage control.

## 16. Knock-back and the Psi Blaster's effects (2026-12-22, app 0.22.69; verified unless marked)

### 16.1 Knock-back (`0x45127b`)

`velocity += normalise(ship − hit point) × strength × 10,000 / mass` for ships (kind 1); kinds 6–8 are
shoved without the mass factor, everything else not at all. The callers also pass three random spins,
which the routine scales and then **never uses**: a hit does not turn a ship (§15.4 said otherwise
before).

| Caller | Strength |
|---|---|
| HeavyLaser and PlasmaCannon hits (`0x4539d7`) | 2 |
| missile hits, impact and proximity (`0x453cad`) | damage / 100 |
| explosions with falloff (`0x451482`: damage × (1 − distance / radius)) | damage × 10 |
| `0x4593aa` | damage |

`0x4593aa` belongs to a list of up to 50 objects of type 1 that go off when a ship of another side comes
within 200 m and then damage everything within 200 m (derived: the explosive mines). It and the callers
of `0x451482` (seven, `0x4a1f8d`–`0x4a55d5`) were not traced further.

### 16.2 What a Psi attack does (`0x585f0c` sets, `0x586014` runs it every frame)

While it lasts the pilot skips its own target choice and its retreat rolls, and still flies its attack
routine. +0x3c is the nearest ship of an allied side, +0x4c the nearest of any other.

| Mode | Effect |
|---|---|
| 1 panic | every 5–10 s: 50 % target the nearest other, else the nearest ally; each frame 10 % fire the beams. A 5 % missile shot is coded but can never happen (it tests bit 0 of the time shifted left by 10) |
| 2 control | every 10–25 s: target the nearest ally |
| 3 flee | runs (state 5), as from a lost fight |

When the time is up the target is dropped and the ship breaks off (state 3).

Because the pilots' beam choice (§5.1) never picks a Psi Blaster, and AlienType4 keeps its first
selection, only AlienType3's third **turret** ever fires one at the player's side (derived).

## 17. Whom the original's pilots go for (2026-12-22, app 0.22.70; verified unless marked)

### 17.1 The team controller (`0x5849d1`, one per side)

| Every | What | Code |
|---|---|---|
| 500 ms | the list of the other side's ships is refreshed | `0x584373` |
| 1,750 ms | attackers are balanced | `0x582e91` |
| 2,000 ms | a forced target list is checked | `0x5847a5` |

At most `d / 2 + 1` ships (d = difficulty, 0–4) attack the player; a surplus one is moved to the enemy
with the fewest attackers (`0x5837a6`). Side 9 also watches up to five **Nova Bombs in flight** (`0x7235a8`;
the Nova agent enters itself at `0x596cf1` and leaves at `0x596c19`; corrected 2026-12-22, they were taken for
mission objects): when fewer than `d / 2 + 1` ships are on one, its nearest is sent, and with d > 2 and fewer than two, a second with an
escort (`0x582c30`, 500 / 850 m).

### 17.2 Choosing a target, by mission mode (`0x58323b`, jump table `0x58370a`)

| Mode | Target |
|---|---|
| 1 | the mission object (`0x6fd784`) with 75 % while it has fewer than d + 2 attackers, else as 4–6 |
| 2, 3 | the same while it has fewer than d |
| 4–6, others | the nearest enemy nobody attacks (`0x5839de`), else the one with the fewest attackers |
| 7 | protects its freighter: the nearest free enemy within 3,500 m of the ship, else the enemy nearest to the freighter, else formation at 500–2,500 m |
| 8 | none |

The "nearest enemy" of the ordinary choice comes from the list of **ships** (`0x7028d8`, filled for rt
type 1 only, `0x4d2601`). Stations, outposts and OPPs (rt types 2, 4, 5) go into the mission-object list
`0x6fd784` instead, so a pilot attacks one only through modes 1–3.

**What sets the mode** (traced 2026-12-22, app 0.22.71; verified). The setter is `0x582a10`; a controller
starts at 0, which chooses as 4–6 do.

*Ordinary battles:* the tactical agent hands its strategic mission to the controller of its side
(`0x5a07ba` → `0x57795b`, jump table `0x577ae5`), except in side missions (flight type 16).

| Agent's mission | Target's location kind (`+0xc`, §12.4 of the unknowns) | Mode |
|---|---|---|
| 1 | — ; its plan has a freighter (hull class 11, `0x55d628`) | 7 |
| 2 (raid) | 0 base | 1 |
| 2 | 1 outpost | 2 |
| 2 | 2 OPP | 3 |
| 3 (outpost raid with the special armament), 4, 5, 6, 7 | any | left at 0 |

So a raid on a base draws up to d + 2 ships onto it, one on an outpost or OPP up to d (**none** on the
first level; the engine sends at least one, by the owner's wish), and mission 3 never attacks the outpost itself.

*Corporate ships* (side 11, `0x58220f`): mode 5 at an X-COM-side outpost (flight type 14 or rt type 4), 6 at an
OPP (type 13 or rt type 5). Both choose as 4 does; they serve as a mark for the next step, which adds
1 defender (`0x4050d0(1, 2)`) when d ≤ 2 and none above.

*Side missions* set it in the agent's virtual method +0x4c (vtables `0x663718` + 0x50 · (k − 1)):

| k | Kind | X-COM (0) | Aliens (9) | Pirates (10) |
|---|---|---|---|---|
| 1, 6, 7 | raiders, science station, recon | – | – | – |
| 2 | rogue freighter | 1 | – | 4 |
| 3 | pirate rescue | 4 | 1 | 4 |
| 4 | Nova Bomb hijack | – | – | 7 |
| 5 | arms dealer | 1 | 4 | 4 |

(– = not set, so 0.) They also write the 4 × 4 table of who fights whom (`0x5a4b57`, `0x6a3e28`): in the pirate
rescue aliens and pirates fight each other and X-COM sides with the pirates.

The two shares each of these also sets (`0x581c5a`: 0.75 / 0.25 with mode 7, 0.9 / 0.1 or the reverse with 5
and 6, 1 / 0 otherwise) become ship counts at +0x2b4 / +0x2b8 that **nothing reads**.

### 17.3 Formation (state 4) and leaving it

Orders in the struct at +0x23c (set by `0x587008`; defaults in `0x5886d8`: near 200 m, far 1,000 m).
Beyond 1.25 × far: throttle × 1.25 until inside 0.6 × (near + far). Inside near: turns away, throttle 0.25,
or 0.75 when within 45°. Between: matches the leader's heading (within 60°) and speed.

A pilot in formation leaves it (`0x583106`, in the 1,750 ms pass; corrected 2026-12-22) when its nearest enemy
is nearer than its order's **far** distance and has fewer than `d / 2 + 1` attackers, and in 25 % of cases
anyway. Far is 1,000 m by default, 2,500 m for a freighter's escorts and 3,500 m for a pilot with no target
(`0x583740`). Mode 7 itself (a freighter alive) does not wait in formation: it takes the nearest enemy nobody
is on within 3,500 m of the pilot, else the enemy nearest to the freighter.

### 17.4 A crippled ship is finished by its own side (`0x5840c9`)

Corrected 2026-12-22: this was read as a mate avenging a lost ship, with chances of 35 + 2d and 25 + 2d %.
No killer is involved. It runs when a ship is left without a working pilot or drive (`0x5a41a1`, called from
the engine-off routine `0x44d881` and the damage routine `0x451885`). The ship leaves its side's roster;
with 35 + 10d % it goes onto that side's **enemy list**, and then with 25 + 10d % the nearest of its former
mates attacks it at once (`0x582b6f(nearest, ship, 1)`). Why is *derived*: a wreck can be captured and salvaged.

There is no leash: nothing calls an attacker back because the fight has drifted, and no pilot has a character
of its own beyond its record (§9). Both are this engine's additions.

## 18. How a beam weapon's bolt is drawn (2026-12-23, CD build; verified unless marked)

Read from the program (`Interceptor.exe`) and its renderer (`xcgen.dll`, marked *x*). A pack describes all of
this with a beam's `look:` keys (`src/content/beam_look.rs`; drawn by `src/render/beams.rs`).

### 18.1 The object

The fire routine (`0x4fd32d`; turrets `0x50040e`) makes one beam object per bolt (constructor *x* `0x10004920`)
from a 0x58-byte record: +0x00 head, +0x0c tail, +0x18 and +0x24 their velocities, +0x48 and +0x4c the widths at
head and tail in metres, +0x54 the RGB colour of the far-off line. The beam type picks the rest (switch
`0x4fdf75`).

- **Growth.** The head starts at the muzzle + h x velocity, the tail at the muzzle. For 150 ms the tail flies at
  0.7 x the head's speed, then a callback (`0x4fceb0`) gives it the head's: the bolt grows from h x v to
  (h + 0.045) x v. h is 0.03 s, Heavy Laser 0.04, Gatling Laser 0.02.
- **Tracers** (speed 20,000) are placed at full length (2 km) at once; the head stands still, and the tail runs
  after it at 2,000 m/s for 150 ms.
- **Width** 0.4 m at the tail, 1.0 m at the head; Heavy Laser 0.6 and 1.2. **Opacity** 0.9.

| Beam | Texture (`XTXR`) | Frames | Length, m | Far-off line (RGB) | Sparks, first to last colour |
|---|---|---|---|---|---|
| 0 Laser | FBEAML | 1 | 60-150 | 236,96,47 | 255,156,82 - 173,0,0 |
| 1 Heavy | FBEAMH | 1 | 60-127.5 | 243,114,19 | 255,181,33 - 173,0,0 |
| 2 Gatling | FBEAMG | 1 | 50-162.5 | 233,81,80 | 255,57,57 - 165,0,0 |
| 3, 4 Tracers | BBEAM | 7 x 67 ms | 2,000 | 45,39,145 | 82,82,222 - 8,0,107 |
| 5 Phase | PHAS | 5 x 67 ms | 60-150 | 152,140,181 | 206,148,255 - 74,0,148 |
| 6 Plasma | PLPS | 4 x 67 ms | 60-150 | 168,153,188 | 206,239,66 - 8,41,0 |
| 7 Psi | BIGBEAM | 20 x 40 ms | 30-75 | 51,61,162 | 140,173,255 - 8,41,140 |
| 8 Tachyon | TACH | 2 x 33 ms | 75-187.5 | 206,162,212 | 247,57,189 - 123,0,82 |

### 18.2 The ribbon (*x* `0x1000bc20`, `0x1000b240`)

- A trapezoid turned to face the camera, in two halves that share the centre line. Texture v runs across it, u
  along it; one copy of the texture covers (width at the thick end) x (texture width / height) metres.
- The centre shows v = 0.5 at the thick end but only 0.5 x thin / thick at the thin end, so the pale core fades in
  towards the head.
- Each end has a camera-facing hexagon of the same radius (`0x1000b1c0`), rim v = 0, centre as the ribbon's. These
  caps, added over the ribbon, are the bright round tips: there is no separate glow sprite.
- Blending adds light (source alpha, one), with the depth test on and depth writing off (`0x1000f460`).
- When both ends are thinner than 2 pixels, a one-pixel line in the +0x54 colour is drawn instead (`0x10009b90`).

### 18.3 Around the bolt

- **Light**: every bolt carries a point light of its colour, range 150 m (tracers 1,200, turrets 800); fields
  +0x78 and +0x7c, used at *x* `0x10010521`. This engine does not have it.
- **Trail** (table `0x6f2b28`, attached at `0x4fe0bf`): only Phase (500 specks a second, 0.1 s, yellow) and Psi
  (two of 500 a second, 0.2 and 0.3 s, blue), dropped at the tail and left standing in space.
- **Impact** (`0x4fd085`): 12 particles at 15 m/s for 0.8 s on top of the target's velocity, in the beam's 16-step
  colour ramp (`0x6f2a08`), also when a missile is hit. Particles are 0.1 m dots, at most 4 pixels.
- **Muzzle flash**: none found in the beam path; the moving light is all that brightens the gun (*derived*: not
  every caller was traced).

### 18.4 Animated `XTXR` textures

Bit 0 of the u16 at 0x26 marks an animated texture: u32 frame count at 0x2028, u32 milliseconds per frame at
0x202C, then the frames of width x height bytes from 0x2038, with no smaller copies. The renderer picks frame
(time / ms + an offset per object) mod count (*x* `0x1000a4bd`).

## 22. The radio: orders, reports and taunts (2026-12-23, CD build; verified unless marked)

* **Messages** go through `0x4035c2(from, message, …)`. Nothing is sent while the player's ship has the
  radio-silence flag (+0x40, bit 0x4000), taunts included. A byte table at `0x404568` and a jump table at
  `0x404418` give each message its voice wave; where several are listed, one is drawn at random. The files:
  `notes/re/unknowns-2026-11.md` §11.4.
* **The menu** (`0x5bbc3e`): recipients 1.. and, with more than one, 0 = all (`0x5bc54e`); orders 1 fire at will,
  2 attack target, 3 ignore target, 4 evasive, 5 retreat, 6 radio silence, 7 status, 8 tractor target (only if the
  recipient has a tractor, `0x5c33e3`). *Cover me* is not on it, only on a key.

| Order | Routine | Message | Waves |
|---|---|---|---|
| fire at will | `0x40140e` | 0x00 | 1, 4 |
| attack my target | `0x40148f` | 0x02 | 1, 2, 3, 4 |
| ignore my target | `0x401513` | 0x03 | 7, 4, 1 |
| evasive | `0x401597` | 0x06 | 8, 1, 4 |
| retreat | `0x401618` | 0x08 | 9, 10, 1 |

* **Status** (`0x4017fa`): hull whole, shields full 0x09 (wave 11); one of them not 0x0b (13); hull hurt and shields
  not full, or hull below half with full shields 0x0c (14); below half and shields not full 0x0d (15).
* **Taunts** are messages 0x24-0x2d, wave = message + 3 (39-48), in the player's own voice; Shift+1 to 5 send the
  first five (`0x603c9c`). No words for them were found. The nearest enemy then answers if a roll passes 50
  (`0x60051a`, about half the time, derived), after 4,000 ms plus a random part below 4,000 ms, with message 0x22.
* **The answer** (`0x401f49`): one of seven clips `at_<race>-<n>.wav`, not within 15 s of the last answer, with a
  clip `at_<race>-<1-3>.smk` from `mfdanim.mps`. Which race flies which craft: not traced.

## 23. The player's wingmen (2026-12-25, CD build; verified unless marked)

One controller (`0x6a3e0c`, created at `0x5a05df`, tick `0x581173`) steers all of the player's wingmen.

* **Every 3,000 ms** (+0x110) each wingman without a target gets one from `0x58070f(wingman, 0, player's target)` and
  attacks it (`0x586691`), unless it is ordered to cover the player. The search takes the **nearest** ship (`0x7028d8`)
  or mission object (`0x702920`), with **no limit of distance**, leaving out the player's target and the ignored one
  (+0x104). So wingmen fight without any order; they do not wait in formation.
* A wingman found on the player's target, without an explicit order (+0x108), is moved to another: always below level
  2, else with a chance of 75 - 5 x level %.
* **Every 5,000 ms** (+0x114) a wingman with no target and nobody to attack flies in formation on the player (1,000 m
  near, 3,000 m far).
* The target test `0x570f62(x, 0)` refuses ships with run-time flag 0x8 (**disabled**), 0x1 or 0x100: a disabled ship is
  never chosen. Nothing was found that reacts to the player firing a Tachyon Pulser.
* **Orders** (`0x580d68`, table `0x580f26`): 0 fire at will clears the ignored target; 1 attack my target keeps the
  target of that moment (+0x108); 2 cover me (`0x5858bd`); 3 ignore my target marks it ignored and drops it, and the
  wingman goes on fighting others; 4 drop the target; 7 retreat (`0x586b63(1)`), also given when the player is dead or
  jumped out over 4 s ago.
