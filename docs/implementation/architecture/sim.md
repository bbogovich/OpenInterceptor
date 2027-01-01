# Simulation

`src/sim/`: the battle as plain data, advanced by exactly `TICK` = 1/60 s per `World::step`.
No rendering, no input devices, no clock reads, no macroquad — only `glam` maths and the
`Ruleset`. That makes it deterministic and unit-testable (80+ tests). Plan: Stage 1 (flight,
weapons, basic AI); Stage 2 (in progress) adds ship systems, power, damage to systems, special
equipment, hyperspace and wingman orders (`sim::systems`), and will deepen the AI. Stage 3 adds
battle hazards (`sim::hazards`, app 0.5.1) and the battle environment — atmosphere, ground and
ceiling (`sim::env`, app 0.6.0; ground installations 0.6.1).

## Architecture Overview

### One tick: `World::step()`

```mermaid
flowchart TD
    A["events.clear()"] --> B["ai::think<br/>AI pilots write Controls (two-phase)"]
    B --> B2["systems::handle_requests<br/>power settings, shield balance,<br/>tractor / cloak / ECM switches, hyperdrive"]
    B2 --> C["match speed resolved<br/>(sets Ship::speed_hold to the target's speed)"]
    C --> AIR["env::air for every live ship<br/>drag, gravity, lift (atmosphere only)"]
    AIR --> D["flight::step for every live ship<br/>throttle, turn rates, rotation, thrust/velocity, position<br/>(scaled by engine / manoeuvring / VCT efficiency)"]
    D --> D2["flight::hold_in_arena<br/>halt ships at the arena radius ('ARENA BOUNDARY')<br/>(env.arena overrides flight.arena_radius)"]
    D2 --> GC["env::ground_and_ceiling<br/>landing / crash on the terrain, ceiling exit"]
    GC --> HZ["hazards::step<br/>black-hole pull, swallowed craft destroyed"]
    HZ --> E["combat::step<br/>lock → beams → missile controls → link mode<br/>→ point_defence → move_bolts → guidance::step"]
    E --> F["combat::ship_collisions"]
    F --> S["systems::step<br/>recharge → disabled check → repair<br/>→ tractors → countermeasures → hyperdrives"]
    S --> WR["destroyed modules with a destroyed look → wrecks"]
    WR --> MO["update_modules<br/>modules follow hubs, cascade, shield generators"]
    MO --> EX["expiring ships (doppelgangers) counted down"]
    EX --> G["clear one-shot controls and requests,<br/>since_hit += TICK, time += TICK"]
```

In short: **AI → requests → air → flight → ground and ceiling → hazards → combat (incl. missile
guidance) → collisions → systems → modules**. The atmosphere's forces act before `flight::step`
so the flight model integrates them with thrust in the same tick; the ground is checked after the
move, so a craft never ends a tick below it. Requests run before
flight so a switch pressed this tick (a cloak, a power change) already counts; systems run last
so that damage done this tick can knock a system out before repair and recharge look at it.

The player and the AI produce the **same** `Controls` struct and fly the same flight model.

### Flight model (`sim::flight`)

Two models, chosen per ruleset with `flight.model`:

```mermaid
flowchart TD
    C["Controls (player or AI)"] --> T["update_throttle<br/>set / delta / reverse;<br/>any manual input clears speed_hold"]
    T --> R["turn(): desired rates × turn_factor,<br/>exponential smoothing, quaternion update"]
    R --> D{"flight.drive?"}
    D -- yes --> O["driven(): a = thrust × power × throttle / mass<br/>(AI: S × throttle);<br/>v ← a/drag + (v − a/drag)·e^(−drag·dt);<br/>player held to max_speed"]
    D -- no --> M{"flight.model"}
    O --> P
    M -- newtonian --> N["brake? approach_vec(v, 0)<br/>hold? approach_vec(v, nose × hold)<br/>else thrust = nose × acceleration × throttle<br/>(reverse: −nose; afterburner: ×2)<br/>+ VCT thrust; cap at max_speed (+boost)"]
    M -- assisted --> A["forward speed → throttle × max_speed;<br/>drift damped; brake = 0"]
    N --> P["position += velocity × dt"]
    A --> P
```

**`newtonian` (default).** Space has no drag.

- **Throttle is thrust**: `acceleration × throttle` along the nose. At zero throttle the ship
  coasts at its current velocity — it does not slow down.
- **Reverse** (`Z`) points the thrust backwards along the nose.
- **Brake** (hold `/`, gamepad B) retro-thrusts *against the velocity* at full
  `acceleration` and stops exactly at zero (`approach_vec`).
- **Speed limit**: `max_speed`, or `max_speed + boost` while the afterburner burns (double
  thrust, `cost` energy per second). Thrust may not push past the cap; excess speed (after the
  burner stops) bleeds off at `acceleration` per second.
- **Turning** changes the nose, not the velocity: a hard turn at speed makes the ship slide.
  VCT hulls add sideways/vertical thrust at `0.5 × acceleration` (`VCT_THRUST_FRACTION`).
- **Flight computer (speed hold)**: `Controls::hold_speed` (set every tick by AI pilots) or
  `Ship::speed_hold` (set by match speed, `D`) drives the velocity towards
  `nose × hold` within the hull's acceleration — holding a forward speed *and* cancelling
  drift. Any manual throttle, reverse or brake input clears `speed_hold`. AI pilots therefore
  obey exactly the same thrust limits as the player.

**`assisted`** (the previous arcade model, kept for mods that want it): throttle sets a target
forward speed (`throttle × max_speed`, reverse −½), the ship accelerates or decelerates towards
it, sideways drift is damped, VCT slides at 25 % of `max_speed` (`VCT_SPEED_FRACTION`), brake
targets zero.

**The original's motion (`flight.drive`, app 0.21.0).** When the ruleset has
`content::rules::Drive`, `driven()` replaces both models for every ship not on simple physics.
Drag acts on every ship, `dv/dt = a·fwd − drag·v`, stepped with its exact solution
`v ← target + (v − target)·e^(−drag·dt)`, `target = a·fwd / drag` — frame-rate independent and
never overshooting, so a ship settles at `a / drag` and coasts to rest. The **player's** push is
`thrust × thrust_scale × engine_power × efficiency(Engines) × throttle / mass` (a class with no
`thrust` uses its `acceleration`); reverse is `reverse` of it, the afterburner adds
`afterburner` of the full push, match speed solves for the throttle whose settling speed is the
wanted one, and the speed is then scaled back to `max_speed`. An **AI** ship with a
`drive_factor` S pushes with `S × throttle`, throttle clamped to −0.25 … 1, where a behaviour's
speed request (`hold_speed`) becomes `request / max_speed`; it has no mass and no cap.
`flight::update_drive(ship, rules)`, called for every ship each tick before flight, refreshes
`Ship::mass` (hull `mass`, `shield_mass` if it has shields, the `mass` of every missile still in
its racks and of every fitted system) and `Ship::engine_power` (`1 − power_cost × power_used`,
the beam and shield levels plus switched-on system steps). The drive factor is rolled once when
the ship is placed (`AiSpeed::pick`: a uniform roll between `min` and `max`, plus `level_step` ×
the difficulty level, clamped to `ai_speed_range`).

**The original's turning (`flight.turning`, app 0.21.0).** `original_turn(ship, class, turning,
controls) -> (target rate, τ)`: per axis `u = rate × gain × stick`, pitch and yaw times
`turn_factor` (roll not slowed), `k = damping × (1 − damp_step × angular_damp) × q` with
`q = max(efficiency(Manoeuvring), 1/40)`, giving the steady rate `u / k` and `τ = 1 / k`; the
same exact first-order step as below then blends the angular velocity toward it. Hull rates are
read in the original's units, not degrees: a Lightning rolls at 5 rad/s with τ 0.31 s
(`Turning::steady_rate`, `Turning::k`). AI pilots get their class's `ai_turn` (or `ai_rates`)
and `τ = 0`: they turn at the fixed rate at once. A collision tumble still quarters the stick
and slows the response sixfold.

**Both models** (without `flight.turning`): pitch and yaw rates scale with
`turn_factor(speed, lock_speed) = clamp(1 − |speed| / lock_speed, 0, 1)`; roll is not reduced.
Angular velocity approaches the desired value with `blend = 1 − exp(−dt / τ)`,
`τ = damping_time(angular_damp) = 0.05 + 0.06 × angular_damp`. Orientation is a quaternion
(`rotation × from_scaled_axis(ω·dt)`); body axes x = pitch (+ nose up), −y = yaw right,
−z = roll right. Static objects (`kind: station`, mines) never translate but may spin.
Recharge of energy and shields moved to `systems::recharge` in Stage 2 (it now depends on the
power settings).

**System efficiencies.** Thrust and the afterburner scale with `efficiency(Engines)` (no
afterburner at 0), turn rates with `efficiency(Manoeuvring)`, VCT slides with
`efficiency(Vct)`. A craft whose list lacks engines, manoeuvring or sensors is treated as
having working ones that are not modelled; any other missing system does not work.

**Arena edge.** After flight, `hold_in_arena(ship, arena_radius)` places any ship beyond the
radius back on the boundary sphere and removes its outward velocity (tangential motion is
kept), emitting `Message "ARENA BOUNDARY"` when it first arrives. `arena_radius: 0` means no
limit. Default 60 000 m.

### Combat (`sim::combat`)

- **Lock** (`update_lock`): the target inside a cone ahead of the nose and within range for
  the lock time → `locked`, `SimEvent::LockAcquired`. Since app 0.22.0 the **sensor** sets the
  three values: the fitted `Sensors` system's `SystemDef::lock_time`, `lock_angle` and
  `lock_range`, each falling back when 0 to the selected missile's `lock_time`,
  `flight.lock_angle` and the missile's reach `speed × duration` (a small closure `pick` does
  the "0 means fall back" choice once for all three). Once locked the cone is
  `flight.lock_hold` times wider (capped at 180°). Progress builds at `efficiency(Sensors)`
  speed, halved while the target jams or an ion storm rages, and is **capped at the lock time**
  (DEV-074). Off target it is reset — or, with `flight.lock_decay`, runs down by `dt` per tick
  and clears `locked` while the progress is kept, as the original's timer does.
- **Tractor and cloak**: while the tractor beam is on, beams do not fire ("BEAMS OFF-LINE:
  TRACTOR BEAM ON"); firing beams or a missile drops an active cloak ("CLOAK DROPPED").
- **Beams**: `LinkMode::Linked` fires mounts in pairs, `Full` all at once, `Unlinked` one at a
  time; each mount has a cooldown of `1 / rate_of_fire`; energy is checked for the whole group
  (`NoEnergy` event and a 0.5 s hold if short). Life = range / speed.
- **Bolt launch (app 0.3.1, R-CMB-021).** A bolt starts at its muzzle, `pos + r` with
  `r = rotation × mount_offset`, and leaves with exactly the muzzle's velocity plus its own
  muzzle speed along the gun: `velocity = ship.velocity + ω × r + dir × beam.speed`. `ω` is the
  ship's turn rate in world axes; `Ship::angular_velocity` is kept in body axes, so
  `ω = rotation × angular_velocity`. A gun on the right wing of a ship yawing left is swinging
  forwards, and its shot keeps that speed. After launch the bolt flies straight, whatever the
  ship does (`flight.bolt_frame: world`, the default). With `flight.bolt_inherit: false`
  (app 0.22.0, the original) the carried part `ship.velocity + ω × r` is dropped and the bolt
  leaves at `dir × beam.speed` alone; the AI's `aim_point` and the HUD's lead indicator then
  lead with the target's own velocity instead of its velocity relative to the shooter.
- **`bolt_frame: ship`** (the arcade option): the bolt also stores its offset and velocity in
  the owner's body axes (`local_offset`, `local_velocity`, made with `rotation.conjugate()`)
  and a `carry` time from `flight.bolt_carry`. While `carry > 0` and the owner lives,
  `move_bolts` places it from the owner each tick (`owner.position + owner.rotation ×
  local_offset`), so it turns with the nose; its `velocity` is set to the move it makes, so the
  hit test sweeps the real path. When the carry runs out it keeps that last velocity and flies
  straight.
- **Body velocity.** `Ship::body_velocity()` is the velocity in the ship's own axes,
  `rotation.conjugate() × velocity`, with z negated so forward reads positive: `x` sideways
  drift (+ right), `y` vertical drift (+ up), `z` forward speed. The HUD's drift readout shows
  it ([Cockpit and HUD](hud.md)).
- **Bolts and missiles** test the *segment* travelled this tick against every other ship's
  `collision::Shape` (sphere broad phase, triangle mesh for stations) so fast shots cannot
  tunnel.
- **Missiles** are launched and flown by `sim::guidance` (below); impact damage on a hit; the
  proximity fuse detonates on a near *miss* (inside `proximity_radius` and moving away);
  expired missiles pop harmlessly.
- **Damage** (app 0.21.0: `apply_hit(world, id, amount, at, mode, shield_factor)`; `apply_damage`
  is the plain beam case). A hit's `amount` comes from `roll_damage(world, base)` — between
  `damage.spread` and all of `base`, on the world's seeded generator so a battle replays
  identically — times `beam_factor(world, owner, target)` for beams (the difficulty's
  `player_hits` when the owner is the `Pilot::External` craft, `hits_on_player` when the target
  is). Then the pipeline (diagram below): the shield bank on the side that was hit, the armour,
  the systems' share, the hull. `DamageMode::BypassShields` skips the shield step; `Enveloping`
  puts half the amount on each shield bank. Hull ≤ 0 → `alive = false`, `Destroyed`, and every
  ship targeting or towing it lets go (`forget_ship`).
- **Protection.** `sim::protection_max(rules, class, faction) -> (shield, armour)` is the class's
  protection × its `protection_scale` × (with `damage.difficulty`) the level's `own_*` factor for
  the `side` faction or `other_*` for everyone else. `sim::fill_protection(ship, rules)` stores
  them as `Ship::shield_max` / `armor_max` and fills every bank (both shields; `armor`, and
  `armor_aft` with `per_side`); it runs when a ship is spawned and when a campaign craft's fit is
  applied (`app::flight::apply_loadout`).
- **Inside a hull** (app 0.22.104): a craft whose centre is inside a large ship's mesh
  (`collision::inside_shape`) is moved outward at 40 m/s without damage or bounce, so it cannot be held there.
- **Collisions**: fighter–fighter spheres (60 % of radius) push apart and swap half their
  velocities; a fighter sweeping into a station mesh is backed out and bounced. Damage =
  relative speed × 0.1.

**The damage pipeline** (`combat::apply_hit`, app 0.21.0):

```mermaid
flowchart TD
    H["hit: amount, side (fore if in front of the target's centre)"] --> S{"shield bank on that side<br/>≥ amount × shield_factor?"}
    S -- yes --> X["bank −= amount × shield_factor; done"]
    S -- no --> S2["amount −= bank / shield_factor; bank = 0<br/>('FORE/AFT SHIELD DOWN')"]
    S2 --> A["armour: the pool, or with armor: per_side<br/>armor (fore) / armor_aft; absorbs what it holds"]
    A --> Y{"hull < system_below × max?"}
    Y -- yes --> Z["system_share of the rest → systems::damage_system<br/>(taken off the hull with system_divert)"]
    Y -- no --> U["hull −= rest"]
    Z --> U
    U --> K{"hull ≤ 0?"}
    K -- yes --> Q["alive = false, Destroyed, forget_ship"]
```

### Point defence (Stage 2)

`combat::point_defence` runs before the missiles move: each ship with a `PointDefence`
(`range`, `rate`, `chance`, `energy`) whose gun is cooled down and that has the energy fires at
the **nearest hostile missile** within `range` (decoys included); `chance` is rolled on the
world's seeded generator; a hit removes the missile. Each shot costs `energy`, sets
`Ship::pd_cooldown = 1 / rate` and emits `SimEvent::PointDefence { ship, from, to, hit }` (tracer and
sound).

### Probes and radar (Stage 2)

`systems::on_radar(world, observer, other)` decides what a radar shows: `detectable` (a cloak
hides a ship of another faction beyond its range), then within `flight.radar_range` — **halved
while `systems::jammed(observer)`**, i.e. inside the `jamming` radius of a live hostile probe —
or within the `sensors` range of any live probe of the observer's faction. Objects that never
move always show. Missile lock also builds at half speed while jammed. Probes are ordinary
objects with a `ProbeDef { sensors, jamming }`.

Since app 0.5.1 an **ion storm** multiplies the radar range by its `sensors` factor (after the
jamming halving) and halves missile-lock speed again. **Scenery** (`Ship::scenery`, set on
asteroids placed by a hazard) is the exception to "objects that never move always show": it shows
only within range, so an asteroid field does not flood the scopes.

### Hazards (`sim::hazards`, app 0.5.1)

The definitions come from a mission's or scenario's `hazards:` (`content::hazards::Hazards`:
`Scatter` for asteroids and mines, `BlackHole`, the ion storm's factor; [modder's
guide](../../modding/missions.md#hazards)). `World::apply_hazards` runs **last** when a battle is
built — after every scenario object or mission role — and does two things:

- **Asteroid fields and minefields are ordinary objects**, spawned once by `World::scatter`, so
  collisions, shots, damage and destruction need no new code. Points are uniform in the ball: a
  random direction times `radius × u^(1/3)` (volume grows with r³, so a plain `u` would crowd the
  centre). A point within `CLEARANCE` = 300 m of a live craft is rejected; at most 20 × `count` tries
  are made, so a crowded sphere places fewer rather than looping. Each gets a random orientation
  and an angular velocity up to `spin` °/s. Everything uses the world's seeded `random()`, so a
  battle is the same every time.
- **Field hazards** (the black hole and the ion storm) are stored as `ActiveHazards` on
  `World::hazards` and act every tick. `hazards::step` adds `black_hole_accel` to every live,
  non-static craft and to every missile, then destroys any craft inside the hole's `radius`
  (shields and armour zeroed, then `combat::apply_damage` with an overwhelming amount, so the
  usual `Destroyed` event, explosion and mission bookkeeping follow). The ion storm acts through
  `systems::on_radar` and the lock code (above).

`black_hole_accel(b, p)` = `pull × (1000 / d)²` towards the hole, capped at `PULL_CAP` = 20 ×
`pull` — without the cap the 1/d² term would fling a craft very near the centre across the map
in one tick. The flight screen announces an ion storm as the battle starts (`ION STORM: SENSORS
AT n%`), and the renderer draws the hole ([Rendering](rendering.md#black-hole)).

### The battle environment (`sim::env`, app 0.6.0)

`World::env: Env` holds the environment the battle runs in: `id`, `physics` (`Space` or
`Atmosphere`), `gravity`, `air_density`, `ceiling`, `ground` (an `Arc<Heightfield>`, shared with
the rules rather than copied per battle) and `arena`. `World::set_environment(id)` copies it from
`Ruleset::environments` and finds the terrain's heightfield; it runs **first**, right after
`World::new` in `World::from_scenario` and before the roles in `MissionRun::start`, so that ground
installations placed afterwards can be set on the ground. Without an `environment:` the default
`Env` is open space and nothing below applies.

| Step | Function | Rule |
|---|---|---|
| Drag | `env::air` | `v −= v · min(k·ρ·|v|·dt, 1)`, `k = acceleration / atmosphere_max_speed²`: full thrust balances drag at `atmosphere_max_speed` when ρ = 1. The `min` keeps one tick from reversing the velocity. |
| Gravity | `env::air` | `v.y −= g·dt`, unless the class has `hover`. |
| Lift | `env::air` | `v += up · min(g·ρ·(forward/lift)², 2g) · dt` for classes with `lift` > 0; `forward` is the velocity along the nose (never negative). |
| Ground | `env::ground_and_ceiling` | Below `ground_height + clearance` (the shape radius × `BODY_RADIUS_FRACTION`) the craft is put back on the ground. Speed into the ground (along the terrain's normal) ≤ `LANDING_SPEED` = 25 m/s with `up · n > 0.7` lands (the into-ground motion removed, ×0.97 slide friction); otherwise a crash: a bounce (`+n × into × 1.3`, then ×0.5), a `Collision` event and `apply_damage(into² × 0.5)`. |
| Ceiling | `env::ground_and_ceiling` | Above `ceiling`: `alive = false`, `departed = true`, `Departed` and the message `LEFT THE ATMOSPHERE` — the same path as a hyperspace jump, so missions count it as leaving. |

Static classes (`max_speed` 0) feel none of it. A craft in Simple physics feels the forces, but
`flight::step` then sets its velocity along the nose as usual. **Ground installations**
(`ShipKind::Ground`, app 0.6.1) are static (`is_static`); `World::spawn` replaces the y of such an
object with `ground_height + 0.25 × shape radius` when the battle has a ground.

```mermaid
flowchart LR
    R["Ruleset::environments / terrains<br/>(Heightfield built once)"] --> SE["World::set_environment(id)<br/>first, before placement"]
    SE --> ENV["World::env<br/>physics, g, ρ, ceiling, ground, arena"]
    ENV --> AIR["env::air (each tick)"]
    ENV --> GC["env::ground_and_ceiling (each tick)"]
    ENV --> SP["World::spawn<br/>kind: ground set down"]
    ENV --> AG["ai::avoid_ground"]
    ENV --> HUD["hud: ALT / VS, horizon"]
    ENV --> RN["render: terrain mesh, sky, fog"]
```

### Attacks on the pilot (`sim::psi`)

A bolt whose beam has a `psi` rule never reaches the damage chain: `combat::move_bolts` hands it to
`psi::psi_hit`, which weighs the two pilots' minds (`Ship::mind`, rolled when first needed) and leaves a
`Spell` in the target's `AiState`. While a spell runs, `ai::think` calls `psi::fly` in place of the
pilot's behaviour, so nothing else has to know about it.

### Missile guidance (`sim::guidance`, Stage 2)

`combat` fires a missile through `guidance::launch`, which applies the class's launch-time
behaviour; `guidance::step` (called by `combat::step` every tick) steers, moves and detonates
every missile, collecting blasts first and applying them after the loop (the same two-phase
pattern as the AI).

```mermaid
flowchart TD
    L["guidance::launch(missile)"] --> CW{"guidance"}
    CW -- cloaked_wait --> D1["slow to 20 %, life × 4"]
    CW -- parallax --> D2["release decoys: harmless missiles<br/>flying away from the launcher"]
    CW -- doppelganger --> D3["spawn a fragile copy of the launcher<br/>(expires); enemies may switch to it"]
    S["guidance::step"] --> LU["lure: a missile homing on a decoy's launcher,<br/>within lure_range (2.5 km), switches to the decoy<br/>at lure_chance (0.8) per second"]
    LU --> ST["steer: homing / sidestep (2 × turn inside 600 m, weave)<br/>/ cluster (split near the target or at half fuel)<br/>/ cloaked_wait (sleep until prey in trigger_range)<br/>/ dumbfire"]
    ST --> HIT["segment test against ships → impact;<br/>proximity fuse; fuel out"]
    HIT --> BL["blasts → apply_damage_mode<br/>(normal / bypass_shields / enveloping)"]
```

**Lead (app 0.22.0).** With a class `lead_speed` above 0, a homing missile that is not chasing a
decoy aims at `guidance::lead_aim(target, target_velocity, distance, lead_speed, speed)` =
`target + v̂ × lead_speed × distance / speed`: the original assumes the target flies at a fixed
speed along its heading rather than at its real speed. Targets slower than `flight.missiles.lead_min_speed`
(50 m/s) or nearer than `lead_min_distance` (100 m) get no lead. Sidestep and the other kinds
then steer as before towards that aim point at the class's `turn_rate`.

`area_blast(world, at, radius, damage, except)` damages every ship in `radius`, falling off
linearly, `enveloping`; mines use it (`systems::handle_requests` on a `detonate` request:
radius = 4 × the warhead's `proximity_radius`, at least 100 m). The modder's view:
[Missiles and mines](../../modding/weapons.md).

### Station modules (Stage 2)

`World::spawn_modules(hub, depth)` (called by `from_scenario` for every placed object) spawns
each `modules` entry of the hub's class at its attachment point — an OBJ `slot_<name>` or an
original manipulator index, looked up in the class's `collision::Shape::mounts` — turned so the
module's −Z follows the slot's facing, with the hub's faction and `Ship::mount = (hub, offset,
rotation)`; modules with a behaviour fly it (`turret`), the rest are idle; up to five levels.
`update_modules` (every tick, after systems) puts each module back on its hub, destroys the
modules of a destroyed hub, removes wrecks whose hub is gone, and calls
`stations::update_shields`, which zeroes a station's banks while none of its `shield_generator`
modules survives ("STATION SHIELDS DOWN") or, for a `shield_pool` station, sets the pool's
maximum from its first standing generator (`Ruleset::pool_capacity`) and clears
`Ship::pool_powered` (and, with `drop`, the points) when none stands.

**Module layouts, hard points and minefields** (app 0.22.11, #114). `rules::ModuleSlot` is a
`modules:` entry: an attachment `slot` or an `at` position with `facing`, and a `chance`;
`spawn_modules` rolls `World::random` only for entries with a chance below 1 (so worlds without
them draw the same numbers as before). `World::spawn_minefields(hub)` (after `spawn_modules` in
`spawn_placement`) lays each `rules::Minefield` its `chance` allows: per ring
(`euler(yaw, pitch, roll)`) `count` mines at `center + ring × rot_y(2πk/count) × X × radius`,
named `<hub>.mine<n>`. `rules::HardPoint`s give each ship `hard_hp: Vec<f32>`; in `combat::apply_hit`, after armour and
systems, the first standing hard point whose sphere holds the impact point (`direct_only` points
only for a `DamageMode::Normal` hit) takes all of what is left — its points may go below 0 and the
hull gets nothing — and emits `SimEvent::HardPointDestroyed { position, explosion, … }` when it falls
(`app::flight::event_messages` shows its text, `render::effects` the explosion). `DestroyedWhen`
(`Hull`, `HardPoints`, `Either`) decides destruction from the hull and `hard_hp`. A `mine` state
with `range: 0` goes off when its hull touches a hostile's.

**Retreat rolls and the Nova** (app 0.22.16, #119). `ai::retreat_rolls` runs in `run_behaviour`
after the transition check: with `retreat_when_disarmed`, a `disarmed` ship (all damageable beam
mounts at 0) rolls `RetreatRule::chance` (its record, or the `no_pilot` band) at most every
`every` and `settle` after its last change of state (`AiState::last_retreat_roll`); with
`retreat_on_nova`, every pilot rolls once after `World::nova_at` is set (`AiState::nova_rolled`).
`guidance::launch` gives a `fuse` missile its fuse as life and schedules its `warnings` in
`World::timed_lines` (emitted as `Radio` events by `World::step`); `guidance::step` skips its
contact and proximity checks and, when the fuse runs out, sets `nova_at` and `battle_over_at`
and emits `NovaDetonated`. The mission queries `nova_time` and `battle_over` read them.

**Damage modes** (app 0.22.14, #117). `combat::apply_hit` dispatches on `DamageMode`: `Normal` and
`BypassShields` run one `hit_chain` (with or without the shield step); `Enveloping` runs two half
chains with the side forced fore and aft (`front: Some(true/false)`) at the same impact point;
`Permeator` a half with the shield and a half without; `Systems` calls `tachyon_hit` (shield 1:1,
the rest to `systems::damage_by_table` with `damage.tachyon_table`, `Ship::repair_slow` raised to the
beam's `repair_slowdown`; static objects ignore it). `hit_chain`'s `direct` flag marks the common
path: only it accumulates on `accumulator_shields` banks and strikes `hits: direct` hard points. Bolts
carry the beam's `mode` and `repair_slowdown`. Repair divides by `repair_slow` and resets it to 1 when
nothing is left to repair. `fire_beams` with `flight.link_modes: original` builds the linked group
from the selected mount's beam type and keeps only the mounts whose own cooldown has run out and
whose shot the remaining energy pays (`charge > cost`), one by one.

**Turret fire control** (app 0.22.13, #115). A `turret` state whose `Params::turret.aim` is not
`Engine` runs `ai::original_turret`: the lead (`dist ÷ beam speed`, or `lead_speed` when
gimballed), for fixed turrets an accuracy rolled once into `AiState::turret_accuracy` (band, or the
pilot record's of the turret or its carrier) and a per-tick miss along the target's `right()` or
`up()`; the arc test (`turret_arc` off the mount's forward, or in front for gimballed); the
interval gate `AiState::next_shot`; `sight_clear` (`combat::first_hit` along 5 km); and the
controls `aim`, `link: Unlinked`, `free_fire` (read by `combat::fire_beams`: no energy, no
cooldown). A turret class with missiles and no beams starts `AiState::lock_start` in arc and range
and launches homing (`guide_missile`) after `lock_time`, one per interval.

**`sim::stations`** (app 0.22.4, #113) holds the station shield rules. A pool is stored in both
banks (`shield_fore == shield_aft`), so the HUD, the remote console and the AI read it without
knowing pools exist; only `stations::absorb`, `stations::recharge` and `update_shields` change
it, and they write both banks together. `fill_protection` sizes it with
`stations::initial_capacity` (no scale, no difficulty factor); `systems::recharge` hands a pool
class to `stations::recharge` (`recharge` points per second, `max − pool` clamped as the
original's `min(max − pool, 2)`). `combat::apply_hit` first asks `stations::hit_target`, which
returns the hub for a `shielded_by_hub` module while the hub's pool holds points (counted as 0
while the hub is cloaked), so the hub's pool and then the hub's hull take the hit;
`combat::beam_factor` resolves the same taker and returns 1 for a `damage_model: station` class,
and `apply_hit` skips armour and the system roll for such a class. A destroyed
module whose model set has a `destroyed` state becomes a `Wreck { class, hub, offset, rotation }`
in `World::wrecks`, drawn by the renderer on its hub. Modder's view:
[Stations and modules](../../modding/stations.md).

**Modules on moving hubs** (app 0.9.2). Any ship class may carry modules — the default
campaign's cargo clipper has twelve cargo pods and a point-defence turret — and three fixes
make a moving hub work, each found while building the convoy ambush:

- **No collisions within one craft.** `combat::ship_collisions` skips a pair when one is
  mounted on the other or both are mounted on the same hub (`Ship::mount.0`). Before, the pods'
  overlapping hulls collided with the clipper every tick and braked it.
- **Modules jump with their hub.** `systems::depart` departs, recursively, every live module
  still mounted on the ship that leaves, so a convoy that jumps takes its cargo with it
  (`departed`, not destroyed — `mission::cargo_share` counts it as delivered).
- **Avoidance ignores its own modules.** The AI's collision avoidance skips objects mounted on
  itself.
- **Torn off by a tractor.** A `towable` class (a cargo container) may be tractored even when
  not disabled; in `systems::tractors` a pull on a mounted one takes its `mount` (`Option::take`),
  so it is no longer placed back on the hub, and emits "CARGO CONTAINER TORN AWAY". The tug that
  jumps holding it captures it like a disabled ship.

`sim::tests::cargo_modules_count_until_torn_off_destroyed_or_jumped_away_with_the_hub` and
`a_tug_tears_a_container_off_and_prefers_a_disabled_ship` cover these.

### Systems (`sim::systems`, Stage 2)

Everything a pilot manages *inside* the ship. Data comes from the `systems`, `power` and
`damage` sections ([Rulesets](../../modding/rulesets.md)); each ship has `power: Power`,
`systems: Vec<SystemState>` (one per fitted system), `repairing`, `towing`, `hyperspace`,
`disabled` and `departed`.

```mermaid
flowchart TD
    subgraph req["handle_requests (early in the tick)"]
      R1["F9/F10: cycle() a setting, wrapping E → A"]
      R2["; and ': raise() one setting,<br/>lowering the other to stay within Budget"]
      R3["S: balance Equal → Forward → Aft"]
      R4["tractor / cloak / ECM: toggle()<br/>needs fitting, condition > 0, free steps;<br/>tractor also a target in Range"]
      R5["H: start countdown (hyperspace_time / efficiency)<br/>or abort"]
    end
    subgraph step["step (after combat)"]
      S1["recharge(): energy × beam_recharge[level] (not while afterburning);<br/>shields × shield_recharge[level] × efficiency;<br/>shift: excess over a facing's cap flows to the other;<br/>share: share_recharge routes the stream by balance"]
      S3["is_disabled(): engines and manoeuvring both at 0,<br/>or engines below disables_below"]
      S2["repair(): one system, worst first, or<br/>repair_in_order() with damage.repair_order;<br/>repair_rate × damage-control multiplier"]
      S4["tractors(): collect Tow::Pull / Tow::Release, then apply"]
      S5["countermeasures(): sensors lose cloaked targets;<br/>missiles may lose cloaked / jamming targets"]
      S6["hyperdrives(): count down, 'JUMP IN n',<br/>depart(); a held disabled capturable ship is Captured"]
      S1 --> S3 --> S2 --> S4 --> S5 --> S6
    end
```

**Conditions.** `SystemState::condition()` is `Ok` above half its hit points (efficiency 1),
`Damaged` at half or below (0.5), `Inoperative` once its hit points reach 0 (0) and
`Destroyed` below `−destroy_below × max` (0, for the battle). `SystemState::set_hp` keeps an
`offline` flag: a knocked-out system stays `Inoperative` until repaired back to
`ONLINE_AT` = 25 % of its hit points, so the first moments of repair do not bring a wreck
straight back. A knocked-out switchable system switches off; a knocked-out hyperdrive aborts a
countdown.

**Efficiency** (app 0.22.6, #116). Each `SystemState` carries a copy of its definition's
`efficiency: Efficiency` (a `Copy` enum with a fixed four-step array, so no allocation per
ship) and its `min_hp`; `SystemState::efficiency()` applies it — `Standard` is the condition
table above, `Steps` the first-below rule, `Linear` hit points ÷ maximum, `Ignore` always 1 —
and `Ship::efficiency(kind)` reads it. `Ship::thrust_factor()` is 0 while the ship is
`disabled` and is what `flight` multiplies thrust and the afterburner by (the AI's drive too).

**Damage.** `damage_system` strikes one random non-destroyed system with the share of the hit
that `combat::apply_hit` set aside (`system_share` of what reached the hull, below
`system_below`), and emits `SystemChanged` when the condition changes. With
`damage.system_table` it calls `damage_by_table` instead: up to `tries` rolls on the world's
generator walk the cumulative `chance`s; a system kind, a random beam mount (`Ship::beam_hp`), a
random rack (`Ship::rack_hp`; at 0 its rounds are cleared) or a random "special" system takes
the damage, the rest carrying to the next try for `carry` entries. `strike_system` is the
shared single-system step: `set_hp` (never below `min_hp`), destroyed below
`−destroy_below × max` — or at 0 when `destroy_below` is 0 — switched off when it stops working.
`combat::mount_rate` and `rack_rate` turn a mount's hit points into 1, ½ or 0 by `damage.mounts`
for `fire_beams` (a mount out of action is dropped from its group; half rate doubles its
cooldown) and `handle_missile_controls` (a wrecked rack is skipped, "LAUNCHER INOPERATIVE").

**Repair.** `repair` keeps working on the current job; otherwise it takes the worst-off system
(first in fitting order on a tie). Speed = class `repair_rate` × (1 + (`repair_rate` of the damage
control computer − 1) × its efficiency); the computer does not speed up its own repair. With
`damage.repair_order`, `repair_in_order` gives the whole amount to the first `RepairItem` that
needs it (`Hull`, `System(kind)`, `Beams`, `Launchers`, `Others`; a `Job` enum names what was
found); nothing at 0 is repaired, a disabled ship's hull comes first, and static kinds never
repair their hull. **Disabled** (`is_disabled`) is checked before repair, so a ship disabled by
this tick's hit already repairs its hull first; on the change it drops the afterburner and the
cloak.

**Power.** `raise` and `cycle` work on a plain `Power` value and the `PowerRules`, not on the
world, so they are tested exhaustively. With `power.balance: shift`, `shield_caps(shield_max,
balance, shift)` gives the fore and aft capacities `shield_max × (1 ± shift)`. With `share` (app
0.21.0, the original) both banks hold `shield_max` and `share_recharge(ship, gain)` routes the
tick's gain: *forward* fills the fore bank and sends the overflow aft, *aft* the reverse, *equal*
gives each half and a full bank's half to the other. A class without its own `energy` /
`energy_recharge` takes `power.energy` / `power.energy_recharge`.

**Tractor.** The beam holds its target on its current bearing at a distance between 1.2 × the
two radii and 0.6 × `range`, steering the target's velocity towards the captor's by at most
`strength × efficiency` m/s². The hold is lost beyond 1.5 × `range`, if the target goes, or if
the tractor is knocked out ("TRACTOR BEAM RELEASED"). Because a pull changes *another* ship,
decisions are collected as `Tow` values first and applied afterwards (the two-phase pattern of
`ai::think`).

**Cloak and ECM.** `detectable(world, observer, other)` hides a cloaked ship of another faction
beyond its cloak's `range`; targeting (`targeting::cycle`, nearest enemy) only offers detectable
ships and a sensor that loses its target says "TARGET LOST". Each second, a missile homing on a
ship loses its target with chance `strength / 100 × efficiency` per active cloak, plus per active
ECM within `range` of the missile.

**Hyperspace.** The countdown announces the last five seconds; at zero `depart` removes the
ship (`alive = false`, `departed = true`, `Departed` event), and its mounted modules with it
(app 0.9.2). If its tractor holds a disabled, `capturable` ship — or anything `towable` — that
ship departs too and `Captured { captor, prize }` is emitted.

### AI (`sim::ai`)

`think` reads the whole world into a list of decisions, then writes them (two-phase update).
Each AI ship has a **role** from its scenario (`ai::Behaviour`): `Idle`, `Target` (slow circle,
never fires), `Wingman` (formation and orders, below) or `Enemy`. A **disabled** AI ship does
nothing but drift.

Enemies fly a **behaviour** from the rules (`content::behaviour`, [modder's
guide](../../modding/behaviours.md)): the scenario object's `behaviour`, else the class's, else the
engine's `builtin_attack`.

```mermaid
flowchart TD
    T["think: for each Enemy"] --> B["behaviour_of: object → class → builtin_attack"]
    B --> RB["run_behaviour"]
    RB --> CK{"check_clock ≤ 0?<br/>(4 × per second)"}
    CK -->|yes| TR["first transition with matching from,<br/>a different to, and when.test(ObjectContext)"]
    TR --> ST["state, state_time = 0"]
    CK -->|no| FL
    ST --> FL["fly(manoeuvre, params, skill)"]
    FL --> AT["attack / turret: aim_point<br/>(reaction lag, aim error ≤ (1 − aim) × 8°),<br/>in_burst (burst/pause), fire_cone"]
    FL --> OT["idle, circle, patrol, evade,<br/>retreat (jump), tow (tractor, haul, jump),<br/>escort (formation or attack), travel (run, jump)"]
    AT --> C["Controls"]
    OT --> C
```

- **Aim.** Every `skill.reaction` seconds (`aim_point`) the pilot takes a fresh look at its
  target (position and velocity) and draws a new aim error, uniform over a disc of radius
  `(1 − aim) × MAX_AIM_ERROR` (8°). Between looks it assumes the target flies straight on from
  the last sighting. The lead point uses the target's velocity relative to the shooter
  (bolts carry the shooter's velocity), or the target's own with `flight.bolt_inherit: false`.
- **The accuracy model (app 0.22.0).** With `skill.accuracy` set, `aim_point` reuses the
  `aim_error: Vec2` slot for two different numbers — `x` the lead-time scale for this look
  (`accuracy` or `2 − accuracy`, 50/50) and `y` a sideways miss in metres (15 – 25 m, either
  sign, only when `accuracy < 0.5` and a roll fails). The aim point is then
  `believed + velocity × (distance / bolt_speed × scale) + target.right() × miss` (no miss within
  200 m), or the target itself beyond `skill.lead_range`. In `attack`, each tick a roll against
  `accuracy` fails, the commanded pitch, yaw and roll are multiplied by `SLUGGISH` (0.06), the
  original's sluggish turn. The rolls come from the ship's own `AiState::rng`, so a seeded battle
  replays exactly.
- **Fire discipline.** `in_burst` alternates `burst` seconds of firing with `pause` seconds of
  holding; guns fire only inside `fire_cone` and inside `range` (and 95 % of the first beam's
  reach). Missiles every `missiles` seconds (± 25 %) when locked and within `missile_range`
  (default 2.5 × `range`, at least 2 km; 0 = never).
- **The original's AI (app 0.22.8, #118).** `top_speed(w, ship)` is S ÷ drag under
  `flight.drive` (else `max_speed`), and every manoeuvre's `hold_speed` is m/s against it;
  `flight::driven` turns it into the throttle `v × drag ÷ S` (−0.25 … 1.25) and refuses the
  afterburner to AI ships under the drive. `pilot_skill` swaps in the pilot's Accuracy for
  `accuracy: pilot` (`AiState::pilot: Option<PilotStats>`, from a scenario's `pilot:`; 50 % with
  none; `PilotClamp::apply` on the easy levels, own side = the player's faction).
  `steer_original` gives each axis the stick `error° × k ÷ max_rate` (k = 1, or `SLUGGISH` on a
  failed roll), so the AI turn rate is the error in degrees as rad/s. `aim_errors` measures
  pitch and yaw in their own planes, used for the 5° fire-mode test (`Controls::link`, applied
  in `combat::fire_beams`) and the `lock_cone` timer (`AiState::lock_start`, the window from
  `lock_time`: the sensor's, else the selected missile's, 0 with no sensor; `last_missile`,
  `missile_chance`; `Controls::guide_missile` makes the launch home without a sensor lock).
  `break_off` replaces the engine's break-off distance. `grade_of` is the record's grade or the
  class's `pilot_grade`; `PilotGrades::of(grade, level)` gives its look-ahead and whether it
  sprints (`hold_speed` = top × `sprint_throttle` beyond `sprint_beyond`); `avoid` picks
  `avoid_ahead` (a ray along the velocity, `lookahead` long, against each object's sphere;
  ½ or ¾ of top speed) over `avoid_collision` when the campaign has `pilot_grades`.
- **Systems use.** At each transition check, `systems:` conditions of the behaviour are evaluated
  (`ObjectContext`) and turned into ordinary `Requests`: `cloak` / `ecm` switched to match their
  condition, `power_to_shields` while `shields_first` holds and shields are below the top level,
  else `power_to_beams` while `beams_first` holds. The requests go through
  `systems::handle_requests` like the player's keys, and reach the ship once (they are cleared
  after the tick).
- **Missiles (Stage 3).** An attacker launches only within 2.5 × its `attack` range (at least
  2 km); its first launch comes 3 s plus a random part of one interval into the attack, and each
  interval varies by ±25 %. Every AI pilot's random sequence is seeded per ship in `World::spawn`
  (from its slot and the world's generator), so pilots that start together do not fire together.
- **Target choice.** `attack` and `turret` keep the current target while it lives and stays
  visible; otherwise they pick `targeting::preferred_hostile` with the behaviour's `prefer`
  weights (a matching hostile counts as `distance / weight`; several matches multiply), within
  8 km (`attack`) or `range` (`turret`).
- **Mines.** The `mine` manoeuvre sets `Requests::detonate` when a hostile is within `range`.
- **Turrets.** `Controls::aim` (a world direction) lets a ship with `turret_arc > 0` fire its
  beams along the aim instead of the nose, if the aim is within the arc (`combat::fire_beams`);
  the `turret` manoeuvre stays put and sets it.
- **Tow.** The `tow` manoeuvre finds a prize (`nearest_prize`): a disabled, capturable hostile
  first, else the nearest `towable` hostile, skipping anything another ship is already towing.
  It closes in, requests the tractor within 90 % of its range, then hauls the prize away; it
  remembers where it took it (`AiState::anchor`) and requests the hyperdrive once it is
  `escape` (default 2.5 km) from there (app 0.9.2).
- **Escort** (app 0.9.2). An escort's `AiState::leader` and `offset` are set when it spawns, from
  the mission role's `escort:` (the newest live member of that role) and its formation slot.
  `escort` flies to the slot with `fly_to_slot` — the formation code wingmen use, split out of
  the wingman manoeuvre so both share it — and attacks the nearest hostile within `range` of the
  leader or of itself; with no leader left it just fights.
- **Travel** (app 0.9.2). Holds `speed` × top speed straight on and requests the hyperdrive
  once it is `range` from where the state began (`AiState::anchor` again): a supply ship
  making for its jump point.
- **Scripted states** (app 0.18.0). A state with `do: script` flies its `fly:` manoeuvre and, on
  its first tick and then every `every` seconds (`AiState::script_clock`), runs its compiled
  script in the object context through an `ObjectHost`: queries read the world as conditions do
  (plus `var(name)` from `AiState::vars`), `set_var` writes the variable at once, `goto` picks the
  next state (the last wins, applied when the script returns), `message` becomes a
  `SimEvent::Radio`. The script runs in the read phase of `think`, so its events are added after
  the reading is done. Out of budget it stops and raises `SimEvent::ScriptStopped` once per pilot
  (`AiState::script_warned`). The vars are a fixed array, so copying the pilot each tick costs no
  allocation. Language and hosts: [Conditions and scripts](script.md#scripts-tier-2-app-0180).
- Each pilot has its own seeded random stream (`AiState::rng`), so `random(p)` and aim errors
  are deterministic.
- **Escapes (Stage 3).** Whatever its behaviour wants, every AI pilot except `Idle` objects first
  checks two overrides, in this order: `escape_black_hole` — inside 4 × the hole's radius, or
  inside 10 × while its velocity points towards the hole, it steers directly away, holds its top
  speed and burns the afterburner while energy is above 20 %; then `avoid_ground` — below 150 m
  above the terrain, or when `altitude + 3 s × vertical speed` is below 100 m, it steers for a
  point 800 m ahead and 600 m up and holds `1.4 × lift` (clamped between half and all of its top
  speed), a speed its wings can climb at. Either returns `None` when clear, and the behaviour's
  own controls are used. Since the black-hole escape, no AI craft falls in during the soaks.
- **Collision avoidance (app 0.6.7, from the user's playtest).** Third in the override chain,
  `avoid_collision(world, id)` runs for **every moving AI pilot** (static objects and turrets
  never avoid; they cannot move out of the way and must keep aiming). For each other object it
  takes the relative position `r` and velocity `v` and finds the time of **closest approach**
  `t* = −(r·v)/|v|²`; objects that cannot reach it within the horizon are skipped early. The
  horizon is `AVOID_HORIZON` = 2.5 s, but **1 s** for static objects and for the pilot's own
  target — those are attacked head-on, and a firing pass must not be broken off early. Danger is
  a miss `|r + v·t*|` under 1.5 × the combined radii + 10 m (static objects: the combined radii
  + 30 m, so attack runs on a station still get close), or something already inside twice the
  combined radii and closing. Against the soonest danger the pilot steers away from where the
  other will be at closest approach (a dead-on course breaks to its own upper right), mostly
  sideways, and eases off to the other's speed if it is ahead. A **leader ignores its own
  wingmen** (they keep clear of it; swerving from them as they form up, it would never fly
  straight). The fire buttons are kept, so avoiding does not stop a pilot shooting. Before, only
  wingmen avoided, and only when something was already inside twice the combined radii; the user
  saw wingmen and enemies ram. Test: `collision_avoidance_predicts_the_closest_approach`.
- **Formations (MD1, app 0.6.6).** A wingman's `AiState::offset` is its slot in the leader's
  frame. `MissionRun` gives wingmen successive slots of their role's formation
  (`Ruleset::formation(role.formation)`, else `flight.formation`; `FormationDef::slot(k)`),
  counting the wingmen of every role already spawned. `ai::next_formation(world, leader)` (the
  Shift+O order) takes the formation after `World::wing_formation` in `rules.formations`
  (wrapping), gives each of the leader's living wingmen the next slot in ship order and orders
  them to form up; it returns the formation's id, or `None` with no formations or no wingmen.
  Slots are still pushed out to `flight.formation_gap` by `formation_slot`.

Wingmen follow `WingOrder`s from their leader (`order_wingmen`); they fend for themselves if
the leader dies. When they engage they fly `attack` with the parameters and skill of their
class's behaviour (its first `attack` state):

| Order | Behaviour |
|---|---|
| `Formation` ("next formation"; also "ignore my target" without `wing.ignore_fights`) | Hold the formation slot. |
| `AttackMyTarget` | Attack the leader's current target if it is hostile; without one, back to `flight.wing_order`. |
| `Ignore` | Becomes `FireAtWill` with the leader's target of that moment left out (`AiState::ignoring`). |
| `FireAtWill` (default) | Engage hostiles near the leader (`wing::pick`, below). |
| `Evasive` | Break formation and weave near the leader for `flight.ai.evasive_time` (10 s), then form up. |
| `Retreat` | Run from the nearest hostile at full speed (afterburner while energy lasts) and start the hyperdrive. |

**Judgement (`sim::wing`, app 0.22.95).** `wing::pick` chooses whom a wingman attacks unasked: armed before
unarmed, the leader's target and disabled ships last or never, then the distance times one plus the pilots already
on it; the present target counts as 40 % nearer. `ai::wing_attack` wraps `attack`: `wing::plan` says how to go about
it (`Destroy`, `Disable(mount)`, `Strip`), and `wing::restrain` edits the controls `attack` returned — mount, rack,
and whether to hold beams or missile. The cue comes from `Ship::disabling`, which `wing::note_shot` sets when the
leader's shot is all `effect: systems`. Keys: [`flight.wing`](../../modding/reference.md#flightwing).

`wing_status(world, leader)` returns one line per wingman: name, hull and shield percentages,
current order, and `DISABLED` if so.

### Tactics: whom a pilot goes for (`sim::tactics`, app 0.22.70)

`ai` flies *at* something; `tactics` decides at what. It only reads the world; what a pilot
remembers (`goal`, `flight`, `loose`, `retarget_clock`) is in its `AiState`.

```mermaid
flowchart TD
    A[attack state] --> F{in a flight and<br/>not broken up?}
    F -- yes --> S[hold the formation slot]
    F -- "enemy within break_at, or hit" --> G{has a goal?}
    G -- no --> N[nearest or preferred hostile<br/>not over flight.attackers]
    G -- yes --> L{"enemy within respond or shooting at it,<br/>and fight within leash of the goal?"}
    L -- yes --> N
    L -- "no, attack" --> O[the nearest ship of the goal]
    L -- "no, guard" --> K[keep station on the ward]
```

Groups are lists in `World::groups` (one per mission role, then one per flight), so a goal
names a group and ships that arrive later belong to it. The attackers' limit is looked at every
1.75 s, the original's interval.

**Where the rules come from.** The attackers' limit, the preference for an enemy nobody attacks
and formation that breaks near an enemy are the original's (**verified**, flight README §17). The
original has no leash and no personalities. Those follow other simulators: FreeSpace's guard
order engages near its ward and gives up when both have drifted off, and it limits attackers on
the player by difficulty ([aicode.cpp](https://github.com/scp-fs2open/fs2open.github.com/blob/master/code/ai/aicode.cpp));
TIE Fighter's flight groups have orders (attack, protect, escort, inspect) and skill ratings
([Platform, Strings.cs](https://github.com/MikeG621/Platform/blob/master/Tie/Strings.cs)). Both
checked 2026-12-22. How LucasArts' pilots break off and form up again is not documented anywhere
we found, so nothing here claims to copy it.

**Tailing.** `close: tail` flies at the target's speed plus half the gap a second, capped at the
speed it can still brake from (v² = 2·a·d with half the acceleration in hand). It never flies
faster than 80 % of a slower target's speed once in place, or it would slide into it.

**Shared goals** (app 0.22.71). `Goal::share` (`content::scenario::Share`, from `chance:` and `attackers:`) replaces the
leash with the original's raid rule: `share_of` rolls when the pilot has no target or a crowded one, counts who is on
the group already, and otherwise calls `fight` for everyone outside it. All pilots think before any choice is
stored, so several could take the last place in one tick; `my_turn` gives each ship its own tick to choose
(app 0.22.72).

**Errands** (app 0.22.72) come before goals and fights. `intercept` sends the nearest craft at a bomb in flight
(`AiState::bomb`); a missile is not a ship and cannot be a target, so `ai::shoot_at_point` flies at its
position. `finish_crippled` runs once per tick after `think`, decides once per crippled craft
(`AiState::given_up`) and gives the nearest mate `AiState::finish`.

**Slots and results** (app 0.22.73). A mission's ships are counted by their slots, so `World::spawn` reuses only the
slots of dead short-lived ships (`Ship::expires`: doppelgangers and the like). Before, a late arrival could take a
destroyed ship's slot, and the mission forgot the loss. `Ship::is_player` tells the player's ship from scenery,
which is also flown from outside (`PilotState` external); targeting and damage rules ask it rather than the pilot
kind.

## Key Symbols

| Symbol | What it is |
|---|---|
| `World` | `rules: Arc<Ruleset>`, `shapes: Arc<Vec<Shape>>`, `ships`, `bolts`, `missiles`, `events`, `time`, deterministic xorshift `random()`; `seed` (app 0.18.0): the seed the battle was created with, unchanged while it runs (unlike the generator) — what is fixed for the whole battle, such as where terrain scatter lies, uses it. |
| `ShipId` | `{ index, generation }` — a generational handle. A destroyed ship's slot can be reused; the generation changes, so old ids resolve to `None`. |
| `Ship` | Class, faction, name, position, rotation (`Quat`), velocity, angular velocity, throttle, reverse, afterburning, `braking`, `speed_hold`, hull/armor/shields/energy, `controls`, `pilot`, `target`, link mode, beam cooldowns, missile racks, `lock`, `since_hit`, `alive`; Stage 2: `power`, `systems`, `repairing`, `towing`, `hyperspace`, `disabled`, `departed`; app 0.21.0: `armor_aft` (the aft bank with `damage.armor: per_side`; `armor` is then the fore bank), `shield_max` and `armor_max` (one bank's maximum, from `protection_max`), `mass` and `engine_power` (refreshed by `flight::update_drive`), `drive_factor` (the AI drive factor S it rolled; 0 = none). Helpers `system(kind)`, `efficiency(kind)`, `is_on(kind)`, `cloaked()`. |
| `Controls` | Pilot input for one tick: axes, slide, throttle set/delta, reverse toggle, match speed, afterburner, `brake` (held), `hold_speed` (flight computer target, m/s), `aim` (turret direction), fire, link/missile cycling, `requests`. `carry_unconsumed` keeps unconsumed one-shot presses across frames that run no tick. |
| `Requests` | Edge-triggered power and equipment presses: `beam_charge`, `shield_charge`, `power_to_shields`, `power_to_beams`, `shield_balance`, `tractor`, `cloak`, `ecm`, `hyperspace`, `detonate` (mines); `merge`. |
| `Wreck`, `World::wrecks` | A destroyed module left on its hub. |
| `Ship::mount`, `Ship::expires` | A module's hub and place on it; seconds left for a short-lived ship (a doppelganger). |
| `content::tuning::{AiTuning, MissileTuning, PhysicsTuning}` | App 0.22.74: the smaller numbers as pack data ([`flight.ai`, `flight.missiles`, `flight.physics`](../../modding/reference.md#flightai-flightmissiles-and-flightphysics)), in `FlightRules` as `ai`, `missiles`, `physics`. One macro table writes the fields, defaults, reader and schema. |
| `guidance::lead_aim` | The original's missile lead (target + heading × `lead_speed × distance / speed`); no lead below 50 m/s or within 100 m (app 0.22.0). |
| `combat::update_lock` | One ship's lock for one tick: sensor-set time, cone and range, `lock_hold`, `lock_decay` (app 0.22.0). |
| `content::rules::Guidance`, `DamageMode` | The missile's steering kind and warhead mode. |
| `Power`, `ShieldBalance` | Beam and shield level indices (0 = A) and `Equal` / `Forward` / `Aft`. |
| `SystemState`, `Condition` | One fitted system: `id`, `kind`, `hp`, `max`, `destroyed`, `offline`, `on`; `set_hp`, `condition()`, `online_at`. `Condition::{Ok, Damaged, Inoperative, Destroyed}` with `efficiency()` 1 / 0.5 / 0 / 0. |
| `systems::Setting`, `systems::Tow` | Beam or shield (for `raise` / `cycle`); a tractor decision (`Pull(target, velocity, max accel)` or `Release(captor)`). |
| `ai::WingOrder` | Wingman orders (above). |
| `ai::AiState` | Per-ship AI memory: role (`behaviour`), behaviour override `def`, leader, offset, order and order time; behaviour `state`, `state_time`, `check_clock`; app 0.18.0: `vars: [f32; MAX_VARS]` (object variables), `script_clock`, `script_warned`; `break_timer`, `missile_timer`, `burst_clock`; `reaction_clock`, `seen` (last sighting), `aim_error`; `home`; `rng`. |
| `ai::ObjectContext` | Answers condition queries about one ship ([Conditions](script.md)). |
| `AiTuning::sluggish` | 0.06: the share of the usual turn a pilot with `skill.accuracy` makes on a tick it fails its accuracy roll (app 0.22.0). |
| `ai::CHECKS_PER_SECOND` | 4: how often a pilot reconsiders. |
| `FlightModel` | `Newtonian` or `Assisted` (`flight.model`), in `FlightRules` with `arena_radius`. |
| `content::rules::Drive`, `FlightRules::drive` | App 0.21.0: the original's motion model (`flight.drive`): `drag`, `thrust_scale`, `power_cost`, `reverse`, `afterburner`, `shield_mass`, `ai_speed_range`. |
| `content::rules::Turning`, `FlightRules::turning` | App 0.21.0: the original's turn model (`flight.turning`): `gain`, `damping`, `damp_step`, `ai_rates`; `steady_rate(rate, angular_damp)`, `k(angular_damp, q)`. |
| `content::rules::AiSpeed`, `ShipClass::ai_speed`, `ShipClass::ai_turn` | App 0.21.0: an AI drive factor `{min, max, level_step}` and `pick(level, roll, range)`; the class's fixed AI turn rates `[pitch, yaw, roll]` in rad/s. `ShipClass` also gains `mass`, `thrust`, `shield_scale`, `armor_scale`; `Beam::shield_factor`, `Missile::mass`, `System::mass`. |
| `content::equipment::DamageRules`, `ArmorMode`, `DifficultyFactors`, `BalanceMode` | App 0.21.0: `spread`, `armor` (`Pool` / `PerSide`), `system_share`, `system_below`, `system_divert`, `difficulty` (per-level lists; `DifficultyFactors::at(table, level)` gives 1 past the end); `PowerRules::balance` (`Shift` / `Share`), `energy`, `energy_recharge`. |
| `sim::protection_max`, `sim::fill_protection` | App 0.21.0: a class's bank maxima for a faction at the current level; set them on a ship and fill every bank. |
| `combat::apply_hit`, `combat::roll_damage`, `combat::beam_factor` | App 0.21.0: the damage pipeline with a shield factor; a hit's spread roll; the difficulty factor on a beam hit. |
| `flight::update_drive`, `flight::original_turn` | App 0.21.0: refresh a ship's mass and engine power; the original's turn target and time constant. |
| `systems::share_recharge` | App 0.21.0: route one shield recharge stream by the balance setting (`balance: share`). |
| `Pilot` | `External` (the player) or `Ai(AiState)`. `#[allow(clippy::large_enum_variant)]` with a comment: `Ai` is much bigger than `External`, but nearly every ship is AI-flown, so boxing `AiState` would add an allocation and a pointer hop per ship to save bytes on one. |
| `SimEvent` | App 0.18.0: `Radio { ship, text }` (a behaviour script's `message`, shown on the message display) and `ScriptStopped { ship, call }` (a behaviour script used its whole operation budget; once per pilot). Earlier: `BeamFired`, `MissileLaunched`, `Hit`, `Destroyed`, `MissileExploded { position, effect }`, `LockAcquired`, `Collision`, `Message`, `NoEnergy`; Stage 2: `SystemChanged { ship, system, condition, repaired }`, `Disabled { ship }`, `Departed { ship, position }`, `Captured { captor, prize }`, `Switched { ship, kind, on }`, `PointDefence { ship, from, to, hit }`. |
| `Bolt`, `Missile`, `Lock`, `LinkMode` | Projectiles and weapon state. `Bolt::carry`, `local_offset`, `local_velocity`: the `bolt_frame: ship` carry (above). |
| `content::rules::BoltFrame`, `FlightRules::bolt_carry` | `World` (default) or `Ship`; the carry time (0.3 s). |
| `FlightRules::bolt_inherit`, `lock_decay`, `lock_hold`; `MissileClass::lead_speed`; `SystemDef::lock_time`, `lock_angle`, `lock_range`; `behaviour::Skill::accuracy`, `lead_range`; `Params::missile_range` | App 0.22.0: the original's fire control as data (true / false / 1; 0; 0 = fall back; `None` / 0; 0 = 2.5 × `range`, at least 2 km). |
| `collision::Shape`, `TriMesh` | Bounding radius plus optional triangle mesh. |
| `TICK` | `1.0 / 60.0`. |
| `hazards::ActiveHazards`, `World::hazards` | The field hazards acting every tick: `black_hole: Option<BlackHole>`, `ion_storm: Option<f32>` (the radar factor). |
| `hazards::PULL_CAP`, `CLEARANCE` | 20 (× `pull`), 300 m. |
| `Ship::scenery` | Shown on radar only within range although it never moves (hazard asteroids). |
| `env::Env`, `World::env` | The battle environment: `id`, `physics`, `gravity`, `air_density`, `ceiling`, `ground: Option<Arc<Heightfield>>`, `arena`. |
| `env::LANDING_SPEED` | 25 m/s: the hardest touchdown that is a landing. |
| `content::environment::Heightfield` | `n`, `size`, row-major `heights`; `height_at` (bilinear), `normal_at`, `coord`, `generate`, `from_image`, `scaled`. |
| `content::rules::ShipKind::Ground` | A ground installation: static, set down on the terrain. |

## API Reference

- `World::new(rules, shapes, seed)`, `World::from_scenario(&Scenario, rules, shapes, player_class) -> Result<(World, ShipId), String>`.
- `world.spawn(class, faction, name, position, rotation, pilot) -> ShipId`, `get`, `get_mut`,
  `id_of(index)`, `live_ids()`, `step()`.
- `flight::step(&mut Ship, &ShipClass, &FlightRules, dt)`, `turn_factor`, `damping_time`,
  `approach`, `approach_vec(v, target, max_step)`, `update_throttle`,
  `hold_in_arena(&mut Ship, radius) -> bool`; constants `VCT_THRUST_FRACTION`,
  `VCT_SPEED_FRACTION`.
- `combat::step(&mut World, dt)`, `apply_damage(world, id, amount, at)`, `ship_collisions`,
  `rotate_towards`, `mount_offset`; app 0.21.0: `apply_hit(world, id, amount, at, DamageMode,
  shield_factor)`, `roll_damage(&mut World, base) -> f32`, `beam_factor(&World, owner, target) -> f32`.
- `sim::protection_max(&Ruleset, ShipClassId, FactionId) -> (f32, f32)`,
  `sim::fill_protection(&mut Ship, &Ruleset)` (app 0.21.0).
- `flight::update_drive(&mut Ship, &Ruleset)`, `flight::original_turn(&Ship, &ShipClass, &Turning,
  &Controls) -> (Vec3, f32)` (app 0.21.0).
- `combat::forget_ship(world, id)` — every ship targeting or towing `id` lets go.
- `guidance::launch(&mut World, Missile)`, `guidance::step(&mut World, dt, &Ruleset)`,
  `guidance::area_blast(world, at, radius, damage, except)`,
  `guidance::lead_aim(target, target_velocity, distance, lead_speed, missile_speed) -> Vec3`
  (app 0.22.0).
- `world.spawn_placement(&Placement, player) -> Result<ShipId, String>` (one scenario object or
  mission role member: class, faction, pilot, modules, starting damage and speed);
  `world.same_slot(id)`.
- `world.spawn_modules(hub, depth) -> Result<(), String>` (an unknown slot is an error).
- `targeting::preferred_hostile(world, me, &[(Selector, f32)]) -> Option<(ShipId, distance)>` —
  the nearest hostile with distances divided by matching preference weights.
- `systems::handle_requests(&mut World)`, `systems::step(&mut World, dt)`,
  `raise(&mut Power, Setting, &PowerRules, switched) -> bool`, `cycle(...) -> bool`,
  `shield_caps(shields, balance, shift) -> (f32, f32)`, `share_recharge(&mut Ship, gain)` (app 0.21.0), `power_message(&Power, &PowerRules)`,
  `switched_power(&Ship, &Ruleset)`, `power_used(&Ship, &Ruleset)`,
  `recharge(&mut Ship, &ShipClass, &PowerRules, dt)`,
  `repair(&mut Ship, &ShipClass, &Ruleset, dt) -> Option<(index, before, after)>`,
  `damage_system(world, id, amount)`, `detectable(world, observer, other) -> bool`,
  `on_radar(world, observer, other) -> bool`, `jammed(world, ship) -> bool`.
- `ai::think`, `ai::order_wingmen(world, leader, WingOrder) -> usize`,
  `ai::wing_status(world, leader) -> Vec<String>`, `steer_towards`, `lead_point`,
  `ai::nearest_prize(world, me, within) -> Option<ShipId>`.
- `tactics::choose`, `with_goal`, `objective`, `attackers_on`, `flight_leader` (app 0.22.70);
  `intercept`, `finish_crippled`, `to_finish` (app 0.22.72).
- `targeting::cycle`, `nearest_hostile`, `nearest_attacker(world, me)`, `in_sights(world, me, max_angle_deg)`, `marked(world, me)` (the craft in `Ship::marked`, if it may be shown), `off_nose_angle`.
- `collision::segment_sphere`, `segment_triangle` (Möller–Trumbore), `segment_shape`.
- `ship.body_velocity() -> Vec3` — velocity in body axes (x right, y up, z forward).
- `sim::euler(Vec3 degrees)` — yaw/pitch/roll to a quaternion (positive yaw turns left).
- `world.apply_hazards(&Hazards) -> Result<(), String>` (an unknown class or faction is an error),
  `hazards::black_hole_accel(&BlackHole, p) -> Vec3`, `hazards::step(&mut World, dt)`.
- `world.set_environment(id) -> Result<(), String>`, `world.ground_height(x, z) -> Option<f32>`,
  `env::air(&mut Ship, &ShipClass, &Env, dt)`, `env::ground_and_ceiling(&mut World)`.
- `ai::escape_black_hole(world, &Ship) -> Option<Controls>`, `ai::avoid_ground(world, &Ship) -> Option<Controls>`, `ai::avoid_collision(world, ShipId) -> Option<Controls>` (app 0.6.7), `ai::AVOID_HORIZON`.
- `ai::next_formation(&mut World, leader) -> Option<String>`; `World::wing_formation` (app 0.6.6).

## Debugging

- To compare the two flight models, set `flight: {model: assisted}` in a mod's rules (or a
  small addon to the `default` campaign) and fly the same scenario; the HUD status line shows `BRAKE` while braking and
  `HOLD n` while a speed hold is active.

- Because `step` is deterministic, a bug can be reproduced as a unit test: build a world with
  `sim::test_support::world()` (a tiny in-memory ruleset), place ships, set `controls`, call
  `step` in a loop, assert. Most tests in `sim/` are written exactly this way.
- `--view chase` or `--view chase-manual` shows the player's own ship to check orientation and
  engine glow; the MFD Status page shows shields, armour, hull and energy live, and the
  Systems page each system's condition.
- The `systems-trial` scenario (both campaigns) exercises power, tractor tow and capture,
  cloak and hyperspace. Scenario objects with `destroyed_systems = engines, manoeuvring` start
  disabled, and `hull = 0.3` starts them damaged, so a system state can be set up without
  fighting for it.
- Every power or equipment refusal is a pilot message ("INSUFFICIENT POWER FOR …",
  "NO TARGET IN TRACTOR RANGE", "… INOPERATIVE"); the message line and `L` (repeat) show why a
  switch did nothing.
- An enemy that "does nothing": check its role (`ai: enemy` in the scenario) and that its
  behaviour's states can act (an `attack` state with a `range` its beams reach). `--check`
  reports behaviours whose conditions do not parse.
- Balance by numbers: `--soak <scenario> --ship <id> --difficulty <level> [--soak-pilot ai|idle]`
  plays the battle without a window and reports how long the player lasted, hits taken and
  enemies destroyed; the default campaign's balance promise is held by a unit test of the
  same runner (`soak`).
- Hazards and environments: the testbed scenarios `hazard-asteroids`, `hazard-black-hole`,
  `hazard-minefield`, `env-orbit`, `env-pocket`, `surface-moon`, `surface-hills`,
  `surface-colony` and `surface-strike` (default) set each up on its own; `--soak <scenario>
  --soak-pilot ai` shows whether craft survive them. A craft "vanishing" in an atmosphere has
  usually climbed through the `ceiling` (the message log says LEFT THE ATMOSPHERE). Physics
  questions make good unit tests: `sim::env`'s tests build an `Env` with a flat ground by hand.
- Missions sit **above** the simulation: `mission::MissionRun::update` runs after each
  `World::step` and spawns through `World::spawn_placement` ([Missions](mission.md)); `sim`
  itself knows nothing about them.

## Disabled craft (app 0.22.122)

`Ship::recovers_in` is the clock until a disabled craft's crew has its engines back (`systems::recover`, `SimEvent::Recovered`). `Ship::wanted_whole` stays
set afterwards: `wing::plan` then answers `Plan::Disable`, until `wing::note_shot` sees the craft fire at a wingman. `tactics::GoalKind::Take` is the
goal of those who want a craft whole; `ai` flies it with the same `to_disable` and `restrain` as a wingman's help, and a tug's `tow` hauls to `Goal::to`.

## Broken parts (app 0.22.123)

`SystemState::fitted`, `beam_points` and `rack_points` give a craft its parts, as tough as `damage.hull_share` says; `DamageRules::mending` makes repairs keep pace.
`Ship::ray_struck` remembers what kind of hit struck a system last. When `systems::step` finds the engines out, it sets `Ship::broken_down` unless that was a ray; the renderer
and the target screen read it, nothing else does. `Ship::stays_disabled` comes from the mission's role. After a battle `flight::squadron::parts_lost` lists
what was destroyed and `Campaign::parts_lost` takes it off the craft; `Craft::bare` keeps the basic issue from filling the gap.
`targeting::would_hit` answers for the sight: it follows one bolt as seen from each enemy, where its path is a straight line.

Debugging: a tug that hovers beside its prey without towing has no free power step for the tractor (`power.budget`, `systems.tractor.power`).

## Superweapons (`sim::superweapon`, app 0.22.161)

`World::superweapons` has one `Charge` for every gun a mission has armed (`superweapon::arm`): its clock, the `Shot` while the beam stands,
and `spent`. `superweapon::step` runs in each tick between the collisions and the systems. A battle without one has an empty list and
does nothing here. The strike is `combat::blow_up` or an ordinary `apply_hit` in the firer's name; afterwards `break_systems` sets
`Ship::burnt_out`, which `systems::is_disabled` honours for ever. `Ship::hull_floor` and `shield_floor` are the mission's `holds_out`, applied
where a hit reaches the hull or a bank; at 0 the arithmetic is the old one to the last bit. `SimEvent::SuperweaponFired` plays the sound.

## Portals and hollow targets (`sim::portal`, app 0.22.163)

`World::portals` has one entry for each station placed with a `portal:` and at least one of its rings. `portal::step` counts the rings that
stand, after the modules of destroyed stations are gone, and writes down when the last fell (`closed`, `SimEvent::PortalClosed`). Nothing
touches a portal and it does nothing to anybody; the list is empty in other battles, and no random number is drawn.

`World::mark(id, from)` is where somebody at `from` aims at a ship: its position, or for a class with `aim_ring:` the nearest point of that
circle. The AI's picture of its target, the missiles' guidance and the lead marker use it.

## Jump points (`sim::jump`, app 0.22.120)

`World::jump_points` holds the ways out of a battle in space. `World::may_jump` is the one question everybody asks: the hyperdrive
(`systems::toggle_hyperspace` and the countdown), the AI (`ai::make_for`), and the screen. `World::way_out` says where a craft has to go, and
`World::jump_free` names the side that no longer needs one. `MissionRun` places them (`jump_points`, `mark_way_out`) and sets `jump_free` each tick
(`open_ways`). Without `flight.jump_points` all of it answers "anywhere". Debugging: a craft that circles a jump point is usually too fast for its
turning circle; `make_for` slows it down.

**Opening** (app 0.22.130). `mission/gates.rs` chooses the jump point of an arrival `notice` seconds before it is due (`announce`), remembers it in
`RoleRun::gate` or `waves_gate`, and closes every open one nobody is on the way to (`close_gates`). A `JumpPoint` holds only the times `opened` and
`closed`; `size()` and `flash()` work out the picture from them, so the simulation knows nothing of drawing. `render::draw_open_jump_points` draws the
bubble with the shells of `render/jump.rs` and the lens flare (`jump::flare`).

**Jumping out** (app 0.22.131). `render/jump_out.rs` works the picture out from the seconds left of `Ship::hyperspace`: `shell()` the size and light of each
copy, `shown()` how much of the craft is left. `draw_jump_outs` draws the copies with the same `arcs::Shell` as disabled craft. The craft itself fades in the
lit shader (`Tint.w`), which leaves out dots in a 4 by 4 pattern, so nothing has to be sorted. `SimEvent::Departed { jumped: true }` hands the craft to
`Effects::vanished` for the flash and the last copy's fading.

## Gliding (`ai::glide`, `Controls::glide`, app 0.22.120)

The AI writes the velocity it wants into `Controls::glide`, and `flight::step` brings a class with `glide` to it before any other flight model is
asked. Steering stays as it was, so the nose and the course are independent.
