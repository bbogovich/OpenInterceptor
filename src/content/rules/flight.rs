//! The `flight:` and `console:` global sections: the rule types (re-exported by
//! [`super`], so their paths are `content::rules::FlightRules` and so on) and how they
//! are read.

use super::*;

/// Which flight model the ruleset uses (see [`crate::sim::flight`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlightModel {
    /// Throttle is thrust; ships coast; reverse thrust and the brake slow them.
    Newtonian,
    /// Throttle is a target speed with automatic deceleration (arcade).
    Assisted,
}

/// Global flight and sensor settings.
#[derive(Debug, Clone, PartialEq)]
pub struct FlightRules {
    /// `[flight] Model = newtonian | assisted` (default newtonian).
    pub model: FlightModel,
    /// Radius of the playable arena around the origin, metres (0 = unlimited). Ships
    /// reaching it are halted against the edge.
    pub arena_radius: f32,
    /// How far apart the craft of a campaign's squadron start a battle, side by side, metres.
    pub squadron_spacing: f32,
    /// Afterburner speed bonus, m/s.
    pub afterburner_boost: f32,
    /// Afterburner energy use, per second.
    pub afterburner_cost: f32,
    /// Missile lock cone half-angle, degrees.
    pub lock_angle: f32,
    /// Sensor range shown on radar, metres.
    pub radar_range: f32,
    /// How large a contact is on a radar scope, as a share of the scope (0.04 = 4 %).
    pub radar_blip: f32,
    /// Seconds of hyperdrive countdown before a ship jumps out of the battle.
    pub hyperspace_time: f32,
    /// The throttle every ship starts at (`start_throttle: 50%`; the original's power
    /// block starts at 50 %, flight README §2). Default 0.
    pub start_throttle: f32,
    /// Beam bolts can strike missiles (`beams_hit_missiles: {chance, radius}`; the
    /// original, flight README §4.4): `None` = bolts pass through them.
    pub beams_hit_missiles: Option<(f32, f32)>,
    /// Radar and target-marker colours by relation to the player:
    /// `flight: {radar_colors: {friendly: […], hostile: […], neutral: […]}}`.
    pub radar_colors: RadarColors,
    /// The sight and missile-lock ring of the head-up display (`flight: {sight: {…}}`).
    pub sight: SightLook,
    /// What wingmen do until told otherwise, and again after evading (`flight: {wing_order:
    /// fire_at_will}`).
    pub wing_order: WingStart,
    /// How wingmen choose and treat their targets (`flight: {wing: {…}}`).
    pub wing: WingRules,
    /// Taunts on the radio (`flight: {taunts: {…}}`).
    pub taunts: TauntRules,
    /// How a fired bolt moves: `flight: {bolt_frame: world | ship}` (see [`BoltFrame`]).
    pub bolt_frame: BoltFrame,
    /// With `bolt_frame: ship`, seconds a bolt stays in the firing ship's frame
    /// (`flight: {bolt_carry: 0.3s}`).
    pub bolt_carry: f32,
    /// True: a bolt leaves the gun with the firing ship's velocity plus its muzzle speed
    /// (physics); false: with its muzzle speed alone, as in the original
    /// (`flight: {bolt_inherit: false}`).
    pub bolt_inherit: bool,
    /// Off target, a part-built missile lock runs down as fast as it built up (the
    /// original) instead of being lost at once (`flight: {lock_decay: true}`).
    pub lock_decay: bool,
    /// Once locked, the lock cone is this many times wider (`flight: {lock_hold: 2}`).
    pub lock_hold: f32,
    /// Scene lighting: `flight: {lighting: {ambient, sun, rim, distant_dot}}`.
    pub lighting: Lighting,
    /// How collisions feel: `flight: {collision: {restitution, spin, tumble}}`.
    pub collision: CollisionRules,
    /// A wingman's formation slot is at least this many × the two ships' combined radii
    /// from its leader (`flight: {formation_gap: 3}`).
    pub formation_gap: f32,
    /// How many AI pilots go for one target at a time (`flight: {attackers: {player: 2,
    /// other: 3}}`); `None` = no limit.
    pub attackers: Option<Attackers>,
    /// The chance that an AI craft shot helpless is destroyed by its nearest mate, so that
    /// nobody salvages or captures it (`flight: {finish_own: 25%}`); 0 = never.
    pub finish_own: f32,
    /// The formation wingmen fly in when a role names none (`flight: {formation: vee}`).
    pub formation: String,
    /// Seconds the battle runs on after a mission's result before the debrief appears,
    /// so the last explosion can be watched (`flight: {debrief_delay: 30s}`).
    pub debrief_delay: f32,
    /// A battle whose result is in goes on while enemy craft are left to fight, until the
    /// last is gone or the player leaves by a jump point (`flight: {stay_for_enemies: yes}`).
    pub stay_for_enemies: bool,
    /// Seconds after the loss of the player's craft until the player goes on in a wingman's
    /// (`flight: {take_over: 3s}`); `None`: the battle is lost with the craft.
    pub take_over: Option<f32>,
    /// Craft whose engines ordinary damage has broken burn (`breakdown:`).
    pub breakdown: Option<Breakdown>,
    /// How the player is shown what others say on the radio (`flight: {messages: {…}}`).
    pub messages: MessageRules,
    /// What a hit on the player's craft does to the view and the instruments
    /// (`flight: {hit_feedback: {…}}`); none by default.
    pub hits: HitRules,
    /// Which instrument fails when a system of the player's craft is struck
    /// (`flight: {cockpit_faults: {…}}`); none by default.
    pub faults: FaultRules,
    /// While a received message shows, the notices of the craft's own instruments wait
    /// (`calls_first: yes`); otherwise they take a free row beside it.
    pub calls_first: bool,
    /// The target screen reads both shield banks (`target_facing: yes`).
    pub target_facing: bool,
    /// Where craft can leave a battle (`flight: {jump_points: {…}}`); `None`: from anywhere.
    pub jump_points: Option<JumpRules>,
    /// How a craft looks while it jumps out (`flight: {jump_effect: {…}}`); `None`: as ever.
    pub jump_effect: Option<JumpEffect>,
    /// Craft that dock hold on to each other, and there are hangars (`flight: {docking: yes}`,
    /// see `sim::docking`); `None`: a docking craft only stays close by.
    pub docking: Option<()>,
    /// What becomes of disabled craft (`flight: {disabled: {…}}`).
    pub disabled: Option<DisabledRules>,
    /// The original's motion model (`flight: {drive: {…}}`), if the campaign uses it.
    pub drive: Option<Drive>,
    /// AI pilots' grades (`flight: {pilot_grades: …}`): obstacle look-ahead and the long-range
    /// sprint, if the campaign uses them.
    pub pilot_grades: Option<PilotGrades>,
    /// How beam link modes group the mounts (`flight: {link_modes: engine | original}`).
    pub link_modes: LinkModes,
    /// The original's turn model (`flight: {turning: {…}}`), if the campaign uses it;
    /// otherwise turn rates are degrees per second, smoothed by `AngularDamp`.
    pub turning: Option<Turning>,
    /// The smaller numbers, in groups (see [`crate::content::tuning`]).
    pub ai: crate::content::tuning::AiTuning,
    pub missiles: crate::content::tuning::MissileTuning,
    pub physics: crate::content::tuning::PhysicsTuning,
}

/// The original Interceptor's motion model (`flight.drive`; Interceptor.exe and
/// xcgen.dll, verified). Every ship is slowed by drag, `dv/dt = a − drag × v`, so it
/// settles at `a / drag` and coasting ships come to rest.
///
/// - **Flown by the player:** `a = thrust (kN) × thrust_scale × power × throttle / mass`
///   along the nose, where `power = 1 − power_cost × (beam level + shield level +
///   switched-on system steps)`; reverse gives `reverse` of that; the afterburner adds
///   `afterburner × thrust × thrust_scale / mass` at any throttle. Speed is then held to
///   `MaxSpeed`.
/// - **AI pilots:** `a = S × throttle` (the class's `ai_speed`), with no mass and no
///   speed cap. Their speed requests are read as a share of the class's `max_speed`.
///
/// ```yaml
/// drive: {drag: 2, thrust_scale: 100000, power_cost: 8.333%, reverse: 50%, afterburner: 50%, shield_mass: 250}
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Drive {
    /// Drag, per second.
    pub drag: f32,
    /// Newtons of push per kN of thrust at full throttle (the original multiplies by its
    /// throttle percentage, so 100,000).
    pub thrust_scale: f32,
    /// Engine power lost per power level or system step in use.
    pub power_cost: f32,
    /// Reverse thrust as a share of forward thrust.
    pub reverse: f32,
    /// Afterburner thrust as a share of full thrust.
    pub afterburner: f32,
    /// Kilograms a fitted shield adds.
    pub shield_mass: f32,
    /// The range AI drive factors are held to.
    pub ai_speed_range: [f32; 2],
}

impl Drive {
    pub(super) fn parse(g: Get) -> Drive {
        let range = g.nums("ai_speed_range").filter(|v| v.len() == 2).unwrap_or(vec![100.0, 500.0]);
        Drive {
            drag: g.num("drag").unwrap_or(2.0).max(0.0),
            thrust_scale: g.num("thrust_scale").unwrap_or(1000.0).max(0.0),
            power_cost: g.qty("power_cost", Unit::Fraction).unwrap_or(0.0).max(0.0),
            reverse: g.qty("reverse", Unit::Fraction).unwrap_or(0.5).max(0.0),
            afterburner: g.qty("afterburner", Unit::Fraction).unwrap_or(0.5).max(0.0),
            shield_mass: g.num("shield_mass").unwrap_or(0.0).max(0.0),
            ai_speed_range: [range[0].min(range[1]), range[0].max(range[1])],
        }
    }
}

/// An AI drive factor (`ai_speed: 250` or `ai_speed: {min: 350, max: 400, level_step: 40}`):
/// each ship rolls one between `min` and `max`, plus `level_step` per difficulty level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiSpeed {
    pub min: f32,
    pub max: f32,
    pub level_step: f32,
}

impl AiSpeed {
    pub(super) fn parse(n: &Node) -> Result<AiSpeed, String> {
        if let Some(v) = n.as_str() {
            let v: f32 = v.parse().map_err(|_| format!("'{v}' is not a number"))?;
            return Ok(AiSpeed { min: v, max: v, level_step: 0.0 });
        }
        let g = Get(n);
        let min = g.num("min").ok_or("give a number or {min, max, level_step}")?;
        let max = g.num("max").unwrap_or(min).max(min);
        Ok(AiSpeed { min, max, level_step: g.num("level_step").unwrap_or(0.0) })
    }

    /// The factor for difficulty `level` and a roll `r` in 0..1, held to `range`.
    pub fn pick(&self, level: usize, r: f32, range: [f32; 2]) -> f32 {
        (self.min + (self.max - self.min) * r + self.level_step * level as f32).clamp(range[0], range[1])
    }
}

/// How the beam link modes pick the mounts that fire (`flight.link_modes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinkModes {
    /// The engine's: full = every mount, linked = the next two mounts, unlinked = the
    /// next mount; a group fires together once all its mounts are ready and its whole
    /// energy is there.
    #[default]
    Engine,
    /// The original's (flight README §3, verified): full = every mount, linked = every
    /// mount of the selected mount's beam type, unlinked = the selected mount; each mount
    /// fires on its own when its own timer has run out and the energy pays for its shot.
    Original,
}

/// `flight.attackers`: the most AI pilots on the player, and on any other ship. A pilot
/// that finds its target over the limit takes another, if there is one
/// ([`crate::sim::tactics`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attackers {
    pub player: usize,
    pub other: usize,
    /// Whether guns that cannot move (turrets, batteries, mines) count too. They cannot choose
    /// somebody else, so with them the limit may be reached before the first craft comes.
    pub guns: bool,
}

/// AI pilot grades (`flight.pilot_grades`; the original's pilot record +0x28, a grade
/// 0–4: X-COM 0, pirates 1, freighter crews 2, aliens 1–4; notes/re/unknowns-2026-11.md §5).
///
/// A grade sets how far ahead along its course an AI pilot looks for obstacles, and whether
/// it **sprints** when its target is far: with `sprint`, beyond `sprint_beyond` it flies at
/// `sprint_throttle` (the original's 1.0625 S) — so does every pilot from difficulty level
/// `sprint_from_level` on.
///
/// ```yaml
/// pilot_grades:
///   lookahead: 250m                     # no pilot, or a grade not listed
///   grades: [{lookahead: 225m, sprint: false}, {lookahead: 250m}, {lookahead: 100m}]
///   sprint: {beyond: 3km, throttle: 106.25%, from_level: 3}
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PilotGrades {
    /// Look-ahead in metres for a ship without a grade, or a grade beyond the list.
    pub lookahead: f32,
    /// Per grade, from 0: `(lookahead in metres, sprints)`.
    pub grades: Vec<(f32, bool)>,
    /// Per grade: the range a pilot without a full record rolls its psionics in
    /// (`psionics: [50, 80]`; `None`: 50).
    pub psionics: Vec<Option<[f32; 2]>>,
    pub sprint_beyond: f32,
    pub sprint_throttle: f32,
    /// Difficulty level index from which every pilot sprints (`usize::MAX` = never).
    pub sprint_from_level: usize,
}

impl PilotGrades {
    pub(super) fn parse(g: Get) -> PilotGrades {
        let lookahead = g.qty("lookahead", Unit::Distance).unwrap_or(250.0).max(0.0);
        let grades = g
            .node("grades")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .map(|item| {
                let gr = Get(item);
                (gr.qty("lookahead", Unit::Distance).unwrap_or(lookahead).max(0.0), gr.bool("sprint").unwrap_or(true))
            })
            .collect();
        let psionics = g
            .node("grades")
            .and_then(|n| n.as_seq())
            .unwrap_or(&[])
            .iter()
            .map(|item| Get(item).nums("psionics").filter(|v| v.len() == 2).map(|v| [v[0], v[1].max(v[0])]))
            .collect();
        let sp = g.node("sprint").map(Get);
        PilotGrades {
            lookahead,
            grades,
            psionics,
            sprint_beyond: sp.and_then(|s| s.qty("beyond", Unit::Distance)).unwrap_or(3000.0).max(0.0),
            sprint_throttle: sp.and_then(|s| s.qty("throttle", Unit::Fraction)).unwrap_or(1.0625).clamp(0.0, 1.25),
            sprint_from_level: sp.and_then(|s| s.num("from_level")).map(|l| l.max(0.0) as usize).unwrap_or(usize::MAX),
        }
    }

    /// `(look-ahead, sprints)` for a pilot of `grade` (`None`: no pilot record) at
    /// difficulty `level`.
    pub fn of(&self, grade: Option<u8>, level: usize) -> (f32, bool) {
        let (ahead, sprint) =
            grade.and_then(|k| self.grades.get(k as usize).copied()).unwrap_or((self.lookahead, true));
        (ahead, sprint || level >= self.sprint_from_level)
    }
}

/// The original Interceptor's turn model (`flight.turning`; Interceptor.exe, verified).
///
/// The hull's `RollRate`, `PitchRate` and `YawRate` are the original's own numbers, not
/// degrees. Per axis the stick asks for `u = rate × gain × stick` (pitch and yaw also
/// fall to zero at `LockSpeed`), and the turn rate approaches `u / k` with time constant
/// `1 / k`, where `k = damping × (1 − damp_step × AngularDamp) × q` and `q` is the
/// manoeuvring system's condition. AI pilots instead turn at their class's fixed
/// `ai_turn` rates (or `ai_rates`) with no smoothing.
///
/// ```yaml
/// turning: {gain: 0.08, damping: 4, damp_step: 0.1, ai_rates: {pitch: 2, yaw: 2, roll: 3}}
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Turning {
    pub gain: f32,
    pub damping: f32,
    pub damp_step: f32,
    /// AI turn rates, radians per second as `[pitch, yaw, roll]`, for classes without
    /// `ai_turn`.
    pub ai_rates: [f32; 3],
}

impl Turning {
    pub(super) fn parse(g: Get) -> Turning {
        let r = g.node("ai_rates").map(Get);
        let rate = |k: &str, d: f32| r.as_ref().and_then(|r| r.num(k)).unwrap_or(d).max(0.0);
        Turning {
            gain: g.num("gain").unwrap_or(0.08).max(0.0),
            damping: g.num("damping").unwrap_or(4.0).max(0.01),
            damp_step: g.num("damp_step").unwrap_or(0.1).max(0.0),
            ai_rates: [rate("pitch", 2.0), rate("yaw", 2.0), rate("roll", 3.0)],
        }
    }

    /// The steady turn rate (radians per second) the stick at full deflection gives on
    /// one axis at rest, for a hull `rate` and `angular_damp`, undamaged.
    pub fn steady_rate(&self, rate: f32, angular_damp: f32) -> f32 {
        rate * self.gain / self.k(angular_damp, 1.0)
    }

    /// The response constant `k` (1/s) for `angular_damp` and controls condition `q`.
    pub fn k(&self, angular_damp: f32, q: f32) -> f32 {
        // A very loose hull (AngularDamp near 10) would reach k = 0 and never settle:
        // keep a small floor so the maths stays finite.
        (self.damping * (1.0 - self.damp_step * angular_damp) * q).max(0.05)
    }
}

/// How ships respond to hitting each other (see `sim::combat::ship_collisions`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionRules {
    /// Bounciness of an impact: 0 = the ships stop together, 1 = a perfect bounce.
    pub restitution: f32,
    /// How strongly the angle of impact sets a ship spinning (1 = the engine's default).
    pub spin: f32,
    /// Longest time (seconds) a hard hit leaves the pilot without full control.
    pub tumble: f32,
    /// Damage each ship takes per m/s of closing speed (`damage: 0.5`; the engine's 0.1).
    pub damage: f32,
    /// Slower impacts than this (m/s) do no damage (`damage_above: 20`).
    pub damage_above: f32,
    /// The most one impact can do (`damage_max: 60`; 0 = no limit).
    pub damage_max: f32,
    /// The least an impact takes from the struck shield, as a share of a full one
    /// (`shields: 20%`); less for a ship much heavier than what hit it.
    pub shields: f32,
    /// Damage per (m/s)² of an impact on a craft without a shield to cushion it
    /// (`crash: 0.25`; 0 = no such rule). See [`crash_at`](CollisionRules::crash_at).
    pub crash: f32,
}

impl CollisionRules {
    /// What an impact at `closing` m/s does to two bare hulls of masses `own` and `other`. The
    /// energy of an impact grows with the *square* of the speed, and the lighter body takes most
    /// of the jolt: each feels the other's share of the whole mass.
    pub fn crash_at(&self, closing: f32, own: f32, other: f32) -> f32 {
        if closing <= self.damage_above {
            return 0.0;
        }
        self.crash * closing * closing * other / (own + other).max(1e-6)
    }

    /// The damage an impact at `closing` m/s does to each ship.
    pub fn damage_at(&self, closing: f32) -> f32 {
        if closing <= self.damage_above {
            return 0.0;
        }
        let d = closing * self.damage;
        if self.damage_max > 0.0 {
            d.min(self.damage_max)
        } else {
            d
        }
    }
}

impl Default for CollisionRules {
    fn default() -> Self {
        CollisionRules {
            restitution: 0.5,
            spin: 1.0,
            tumble: 2.5,
            damage: 0.1,
            damage_above: 10.0,
            damage_max: 0.0,
            shields: 0.0,
            crash: 0.0,
        }
    }
}

/// How a bolt (beam-weapon shot) moves once fired.
///
/// - `World` (the default) is plain physics: a bolt leaves with the ship's velocity,
///   plus the extra sideways speed the muzzle has from the ship's turn (ω × r), plus
///   its muzzle speed along the gun. After that it flies straight, whatever the ship
///   does. Seen from a drifting ship it still moves straight ahead of the guns,
///   because it shares the ship's drift.
/// - `Ship` is an arcade option: for `bolt_carry` seconds the bolt moves in the ship's
///   own frame, so it turns with the nose; then it continues in a straight line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoltFrame {
    #[default]
    World,
    Ship,
}

/// How ships are lit: `ambient` + `sun` × (facing the sun) + `rim` × (edge-on to the
/// camera). A bright rim outlines dark hulls against black space. `distant_dot` (pixels)
/// draws a ship smaller than that on screen as a dot in its radar colour, so far-off
/// craft never vanish into the starfield (0 = off).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lighting {
    pub ambient: f32,
    pub sun: f32,
    pub rim: f32,
    pub distant_dot: f32,
}

impl Default for Lighting {
    fn default() -> Self {
        Lighting { ambient: 0.30, sun: 0.85, rim: 0.0, distant_dot: 4.0 }
    }
}

/// The colour names a console theme may set (CSS variables of the console page).
pub const CONSOLE_COLORS: [&str; 9] = ["bg", "panel", "line", "ink", "dim", "hot", "warn", "danger", "off"];

/// One layer of a console theme: colours by name (see [`CONSOLE_COLORS`]), a CSS font
/// list, and the panels' corner radius in pixels. Unset values fall through to the layer
/// below (the campaign's base theme, then the page's own defaults).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ThemeLayer {
    pub colors: Vec<(String, [f32; 3])>,
    pub font: Option<String>,
    pub corner: Option<f32>,
}

/// The console theme of a campaign: a base, and overrides per cockpit id, so the console
/// can follow the craft being flown (X-COM: the colours of that craft's cockpit).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConsoleTheme {
    pub base: ThemeLayer,
    pub cockpits: HashMap<String, ThemeLayer>,
}

impl ConsoleTheme {
    /// The theme for a craft with cockpit `cockpit`: the base with that cockpit's
    /// overrides applied on top.
    pub fn for_cockpit(&self, cockpit: Option<&str>) -> ThemeLayer {
        let mut t = self.base.clone();
        if let Some(o) = cockpit.and_then(|c| self.cockpits.get(&c.to_ascii_lowercase())) {
            for (k, v) in &o.colors {
                t.colors.retain(|(n, _)| n != k);
                t.colors.push((k.clone(), *v));
            }
            t.font = o.font.clone().or(t.font);
            t.corner = o.corner.or(t.corner);
        }
        t
    }
}

/// What the player can call out to the enemy, and how the nearest one answers
/// (`flight: {taunts: {…}}`; see [`crate::sim::radio::taunt`]).
#[derive(Debug, Clone, PartialEq)]
pub struct TauntRules {
    /// The taunts, in menu order; the voice line of each is `taunt1`, `taunt2`…
    pub texts: Vec<String>,
    /// The chance of an answer, 0..1.
    pub answer_chance: f32,
    /// Seconds until the answer: at least this, plus up to `answer_spread` at random.
    pub answer_delay: f32,
    pub answer_spread: f32,
    /// Seconds after an answer in which there is no other.
    pub quiet: f32,
}

impl Default for TauntRules {
    /// The original's numbers, and no taunts.
    fn default() -> Self {
        TauntRules { texts: Vec::new(), answer_chance: 0.5, answer_delay: 4.0, answer_spread: 4.0, quiet: 15.0 }
    }
}

/// Reads `flight.taunts`.
fn taunts(g: Get) -> TauntRules {
    let d = TauntRules::default();
    let time = |k: &str, v: f32| g.qty(k, Unit::Time).unwrap_or(v).max(0.0);
    let mut texts = g.list("texts");
    texts.truncate(10); // the menu has ten digits
    TauntRules {
        texts,
        answer_chance: g.qty("answer_chance", Unit::Fraction).unwrap_or(d.answer_chance).clamp(0.0, 1.0),
        answer_delay: time("answer_delay", d.answer_delay),
        answer_spread: time("answer_spread", d.answer_spread),
        quiet: time("quiet", d.quiet),
    }
}

/// The order wingmen enter a battle with (`flight: {wing_order: …}`). The simulation has
/// more orders (`sim::ai::WingOrder`); these are the ones that make sense as a standing order,
/// and this layer may not depend on the simulation above it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WingStart {
    /// Hold formation and shoot at nothing until ordered.
    Formation,
    /// Engage enemies near the leader, and fly in formation while there are none (the
    /// original's too).
    #[default]
    FireAtWill,
    /// Attack whoever attacks the leader.
    Cover,
    /// Attack the leader's target.
    AttackMyTarget,
}

impl WingStart {
    /// The values `parse` reads, for the schema and error messages.
    pub const NAMES: [&'static str; 4] = ["formation", "fire_at_will", "cover", "attack_my_target"];

    /// Reads one of [`WingStart::NAMES`].
    pub fn parse(s: &str) -> Option<WingStart> {
        match s.to_ascii_lowercase().as_str() {
            "formation" => Some(WingStart::Formation),
            "fire_at_will" => Some(WingStart::FireAtWill),
            "cover" => Some(WingStart::Cover),
            "attack_my_target" => Some(WingStart::AttackMyTarget),
            _ => None,
        }
    }
}

/// What wingmen do about the leader's own target when nobody has told them to attack it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LeadersTarget {
    /// Take it only when there is nothing else to fight.
    #[default]
    Last,
    /// Treat it like any other.
    Any,
    /// Leave it to the leader (the original's).
    Never,
}

/// Which helpless (disabled) ships wingmen leave alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spare {
    /// None: they shoot on.
    Never,
    /// Those that can be captured.
    #[default]
    Capturable,
    /// Every craft: helpless is as good as beaten.
    All,
}

/// What becomes of disabled craft (`flight: {disabled: {…}}`). Without the key a disabled
/// ship simply repairs itself, and must be destroyed or towed away to count as beaten.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DisabledRules {
    /// The crew of an AI craft gets the engines going again after a time between these two,
    /// in seconds; `None`: it repairs them like anything else.
    pub recovers: Option<[f32; 2]>,
    /// How much of its engines and thrusters it then has back, 0..1.
    pub recovers_to: f32,
    /// Once no enemy that can fight is left, disabled ones count as destroyed for the
    /// mission's win and its waves, and those that can be captured are.
    pub beaten: bool,
    /// What the radio says when an enemy craft gives up because it can neither fight nor get
    /// away any more (`surrender:`); `None`: it never does.
    pub surrender: Option<String>,
    /// A craft that has been disabled this often has had enough: once it is under way again its
    /// pilot runs for the nearest jump point or hangar; 0 = never.
    pub flees_after: u32,
    /// How many helpless enemies fall to the winner besides one for each tractor beam and each
    /// grappler of the player's side; `None`: all of them.
    pub recovery_team: Option<u32>,
    /// The arcs drawn round one.
    pub effect: Option<DisabledEffect>,
}

/// How a disabled craft looks (`flight.disabled.effect`): its own model once more, a little
/// larger, with lightning running over it. Only drawn; nothing collides with it.
#[derive(Debug, Clone, PartialEq)]
pub struct DisabledEffect {
    /// A tiling picture of lightning on black (an asset).
    pub texture: String,
    pub color: [f32; 3],
    /// How much larger than the craft: 1.08 = 8 %.
    pub size: f32,
    /// How often the picture repeats along the craft's radius.
    pub repeat: f32,
}

impl DisabledEffect {
    /// Reads an effect's keys; `None` without a texture.
    pub(crate) fn parse(e: Get, color: [f32; 3]) -> Option<DisabledEffect> {
        Some(DisabledEffect {
            texture: e.str("texture")?.to_string(),
            color: rgb(e, "color", color),
            size: e.num("size").unwrap_or(1.08).clamp(1.0, 2.0),
            repeat: e.num("repeat").unwrap_or(1.0).max(0.01),
        })
    }

    pub(crate) fn schema() -> Vec<crate::content::schema::Field> {
        use crate::content::schema::{f, Ty};
        vec![
            f("texture", Ty::Asset, "a tiling picture on black, added to the scene"),
            f("color", Ty::Numbers(3), "[r, g, b], 0..1"),
            f("size", Ty::Num, "how much larger than the craft (1.08)"),
            f("repeat", Ty::Num, "how often the picture repeats along the craft's radius (1)"),
        ]
    }

    pub(crate) fn breakdown_schema() -> Vec<crate::content::schema::Field> {
        use crate::content::schema::{f, Ty};
        vec![
            f("effect", Ty::Struct(DisabledEffect::schema()), "the fire over a craft with broken engines"),
            f(
                "explodes",
                Ty::Qty(Unit::Fraction),
                "the chance that one blows up when a grappler, or the recovery team after the battle, tries to fetch it; never what the mission is about (0%)",
            ),
        ]
    }
}

/// `flight.breakdown`: a craft whose engines ordinary damage has broken (see
/// `sim::Ship::broken_down`) is told apart from a disabled one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Breakdown {
    /// The fire over it.
    pub effect: Option<DisabledEffect>,
    /// The chance that it blows up when it is fetched, 0..1 (`sim::systems::try_wreck`).
    pub explodes: f32,
}

impl DisabledRules {
    fn parse(g: Get) -> DisabledRules {
        let time = |t: &String| crate::content::schema::quantity(t, Unit::Time).unwrap_or(0.0).max(0.0);
        DisabledRules {
            recovers: match g.list("recovers").iter().map(time).collect::<Vec<f32>>().as_slice() {
                [lo, hi] => Some([lo.min(*hi), hi.max(*lo)]),
                _ => g.qty("recovers", Unit::Time).map(|t| [t.max(0.0); 2]),
            },
            recovers_to: g.qty("recovers_to", Unit::Fraction).unwrap_or(0.6).clamp(0.05, 1.0),
            beaten: g.bool("beaten").unwrap_or(false),
            surrender: g.str("surrender").map(str::to_string),
            flees_after: g.num("flees_after").map_or(0, |n| n.max(0.0) as u32),
            recovery_team: g.num("recovery_team").map(|n| n.max(0.0) as u32),
            effect: g.node("effect").map(Get).and_then(|e| DisabledEffect::parse(e, [0.55, 0.8, 1.0])),
        }
    }

    pub(crate) fn schema() -> Vec<crate::content::schema::Field> {
        use crate::content::schema::{f, Ty};
        let time = || Ty::Qty(Unit::Time);
        vec![
            f(
                "recovers",
                Ty::Either(Box::new(time()), Box::new(Ty::List(Box::new(time())))),
                "AI craft have their engines back after this long: 90s, or [75s, 120s] (default: as they repair them)",
            ),
            f("recovers_to", Ty::Qty(Unit::Fraction), "how much of the engines and thrusters works then (60%)"),
            f(
                "beaten",
                Ty::Bool,
                "once no enemy that can fight is left, disabled ones count as destroyed, or captured if they can be (no)",
            ),
            f(
                "surrender",
                Ty::Text,
                "an enemy craft with no gun or missile left, or that runs with a dead hyperdrive, gives up and says this; {name} is the craft (default: it never gives up)",
            ),
            f(
                "flees_after",
                Ty::Num,
                "a craft disabled this often runs for the nearest jump point or hangar once it is under way again (0 = never)",
            ),
            f(
                "recovery_team",
                Ty::Num,
                "after a won battle this many helpless enemies are brought home, the most valuable first, and one more for each tractor beam and each grappler of the player's side (default: all of them)",
            ),
            f(
                "effect",
                Ty::Struct(DisabledEffect::schema()),
                "electric arcs drawn round a disabled craft (default: none)",
            ),
        ]
    }
}

/// A wingman's judgement: `flight: {wing: {…}}` (used by `sim::wing`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WingRules {
    pub leaders_target: LeadersTarget,
    /// Which helpless ships they leave alone.
    pub spare_disabled: Spare,
    /// Join in when the leader disables a ship: with disabling beams, or else only until the
    /// shields are down.
    pub help_disable: bool,
    /// "Down" for that purpose: this share of the shield bank.
    pub hold_shields: f32,
    /// No shot with a friend in the way; no missile that would catch one or be wasted.
    pub careful: bool,
    /// Heavy missiles for big targets, nimble ones for craft.
    pub match_missiles: bool,
    /// "Ignore my target": fight the others instead of forming up.
    pub ignore_fights: bool,
}

impl Default for WingRules {
    fn default() -> Self {
        WingRules {
            leaders_target: LeadersTarget::Last,
            spare_disabled: Spare::Capturable,
            help_disable: true,
            hold_shields: 0.15,
            careful: true,
            match_missiles: true,
            ignore_fights: false,
        }
    }
}

fn wing(g: Get, errors: &mut Vec<String>) -> WingRules {
    let d = WingRules::default();
    let on = |key: &str, d: bool| g.bool(key).unwrap_or(d);
    WingRules {
        leaders_target: match g.str("leaders_target") {
            None | Some("last") => LeadersTarget::Last,
            Some("any") => LeadersTarget::Any,
            Some("never") => LeadersTarget::Never,
            Some(s) => {
                errors.push(format!("flight.wing: unknown leaders_target '{s}' (last, any or never)"));
                d.leaders_target
            }
        },
        spare_disabled: match (g.str("spare_disabled"), g.bool("spare_disabled")) {
            (Some("all"), _) => Spare::All,
            (_, Some(false)) => Spare::Never,
            _ => d.spare_disabled,
        },
        help_disable: on("help_disable", d.help_disable),
        hold_shields: g.qty("hold_shields", Unit::Fraction).unwrap_or(d.hold_shields).clamp(0.0, 1.0),
        careful: on("careful", d.careful),
        match_missiles: on("match_missiles", d.match_missiles),
        ignore_fights: on("ignore_fights", d.ignore_fights),
    }
}

/// The missile-lock ring round the sight (`flight: {sight: {…}}`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SightLook {
    /// Dashes round the ring, lighting up one by one as the lock builds; 0 draws a solid
    /// ring.
    pub dashes: u32,
    /// Small triangles round the outside of the ring, pointing at its centre; they light up
    /// like the dashes. 0: none.
    pub ticks: u32,
    /// The ring's smallest radius in design pixels. The ring is the lock cone as it appears
    /// on screen, but never smaller than this, so that a narrow cone stays readable.
    pub radius: f32,
    /// The ring's largest radius in design pixels, for a wide lock cone that would fill the
    /// screen; 0: no limit. A target anywhere in the cone still locks, inside the ring or not.
    pub max_radius: f32,
    /// The four triangles of the sight and the lead reticle.
    pub aim: [f32; 3],
    /// A lit dash while the lock is building.
    pub color: [f32; 3],
    /// Every dash, once locked.
    pub locked: [f32; 3],
    /// The sight and the lead reticle while a beam fired now would hit an enemy.
    pub on_target: Option<[f32; 3]>,
}

impl Default for SightLook {
    fn default() -> Self {
        SightLook {
            dashes: 24,
            ticks: 0,
            radius: 45.0,
            max_radius: 0.0,
            aim: [0.35, 1.0, 0.45],
            color: [0.7, 1.0, 0.75],
            locked: [1.0, 0.3, 0.2],
            on_target: None,
        }
    }
}

/// Reads `flight.sight`.
fn sight(g: Get) -> SightLook {
    let d = SightLook::default();
    SightLook {
        // Fewer than four dashes would not read as a ring, except none at all.
        dashes: g.num("dashes").map_or(d.dashes, |v| if v < 1.0 { 0 } else { v.clamp(4.0, 96.0) as u32 }),
        ticks: g.num("ticks").map_or(d.ticks, |v| v.clamp(0.0, 32.0) as u32),
        radius: g.num("radius").unwrap_or(d.radius).max(0.0),
        max_radius: g.num("max_radius").unwrap_or(d.max_radius).max(0.0),
        aim: rgb(g, "aim", d.aim),
        color: rgb(g, "color", d.color),
        locked: rgb(g, "locked", d.locked),
        on_target: g.node("on_target").map(|_| rgb(g, "on_target", d.locked)),
    }
}

/// The flight rules, with defaults for what `flight:` leaves out.
pub(super) fn flight_rules(node: Option<&Node>, errors: &mut Vec<String>) -> FlightRules {
    let fl = node.map(Get);
    let model = match fl.and_then(|g| g.str("model")).map(str::to_ascii_lowercase).as_deref() {
        None | Some("newtonian") => FlightModel::Newtonian,
        Some("assisted") => FlightModel::Assisted,
        Some(other) => {
            errors.push(format!("flight: unknown model '{other}' (newtonian or assisted)"));
            FlightModel::Newtonian
        }
    };
    let wing_order = match fl.and_then(|g| g.str("wing_order")) {
        None => WingStart::default(),
        Some(s) => WingStart::parse(s).unwrap_or_else(|| {
            errors.push(format!("flight: unknown wing_order '{s}' ({})", WingStart::NAMES.join(", ")));
            WingStart::default()
        }),
    };
    FlightRules {
        model,
        wing_order,
        wing: fl.and_then(|g| g.node("wing")).map(|n| wing(Get(n), errors)).unwrap_or_default(),
        arena_radius: fl.and_then(|g| g.qty("arena_radius", Unit::Distance)).unwrap_or(60_000.0).max(0.0),
        squadron_spacing: fl.and_then(|g| g.qty("squadron_spacing", Unit::Distance)).unwrap_or(90.0).max(0.0),
        afterburner_boost: fl.and_then(|g| g.num("boost")).unwrap_or(150.0),
        afterburner_cost: fl.and_then(|g| g.num("cost")).unwrap_or(50.0),
        lock_angle: fl.and_then(|g| g.qty("lock_angle", Unit::Angle)).unwrap_or(10.0),
        radar_blip: fl.and_then(|g| g.qty("radar_blip", Unit::Fraction)).unwrap_or(0.04).clamp(0.002, 0.25),
        radar_range: fl.and_then(|g| g.qty("radar_range", Unit::Distance)).unwrap_or(6000.0),
        hyperspace_time: fl.and_then(|g| g.qty("hyperspace_time", Unit::Time)).unwrap_or(10.0).max(0.0),
        start_throttle: fl.and_then(|g| g.qty("start_throttle", Unit::Fraction)).unwrap_or(0.0).clamp(0.0, 1.0),
        beams_hit_missiles: fl.and_then(|g| g.node("beams_hit_missiles")).map(|n| {
            let b = Get(n);
            (
                b.qty("chance", Unit::Fraction).unwrap_or(0.9).clamp(0.0, 1.0),
                b.qty("radius", Unit::Distance).unwrap_or(3.0).max(0.0),
            )
        }),
        radar_colors: {
            let d = RadarColors::default();
            match fl.and_then(|g| g.node("radar_colors")).map(Get) {
                Some(c) => RadarColors {
                    friendly: rgb(c, "friendly", d.friendly),
                    hostile: rgb(c, "hostile", d.hostile),
                    neutral: rgb(c, "neutral", d.neutral),
                    objective: rgb(c, "objective", d.objective),
                    missile: rgb(c, "missile", d.missile),
                    marked: rgb(c, "marked", d.marked),
                },
                None => d,
            }
        },
        sight: fl.and_then(|g| g.node("sight")).map(|n| sight(Get(n))).unwrap_or_default(),
        taunts: fl.and_then(|g| g.node("taunts")).map(|n| taunts(Get(n))).unwrap_or_default(),
        bolt_frame: match fl.and_then(|g| g.str("bolt_frame")).map(str::to_ascii_lowercase).as_deref() {
            None | Some("world") => BoltFrame::World,
            Some("ship") => BoltFrame::Ship,
            Some(other) => {
                errors.push(format!("flight: unknown bolt_frame '{other}' (world or ship)"));
                BoltFrame::World
            }
        },
        bolt_carry: fl.and_then(|g| g.qty("bolt_carry", Unit::Time)).unwrap_or(0.3).max(0.0),
        bolt_inherit: fl.and_then(|g| g.bool("bolt_inherit")).unwrap_or(true),
        lock_decay: fl.and_then(|g| g.bool("lock_decay")).unwrap_or(false),
        lock_hold: fl.and_then(|g| g.num("lock_hold")).unwrap_or(1.0).max(1.0),
        lighting: {
            let d = Lighting::default();
            match fl.and_then(|g| g.node("lighting")).map(Get) {
                Some(l) => Lighting {
                    ambient: l.num("ambient").unwrap_or(d.ambient).max(0.0),
                    sun: l.num("sun").unwrap_or(d.sun).max(0.0),
                    rim: l.num("rim").unwrap_or(d.rim).max(0.0),
                    distant_dot: l.num("distant_dot").unwrap_or(d.distant_dot).max(0.0),
                },
                None => d,
            }
        },
        collision: {
            let d = CollisionRules::default();
            match fl.and_then(|g| g.node("collision")).map(Get) {
                Some(c) => CollisionRules {
                    restitution: c.num("restitution").unwrap_or(d.restitution).clamp(0.0, 1.0),
                    spin: c.num("spin").unwrap_or(d.spin).max(0.0),
                    tumble: c.qty("tumble", Unit::Time).unwrap_or(d.tumble).max(0.0),
                    damage: c.num("damage").unwrap_or(d.damage).max(0.0),
                    damage_above: c.num("damage_above").unwrap_or(d.damage_above).max(0.0),
                    damage_max: c.num("damage_max").unwrap_or(d.damage_max).max(0.0),
                    shields: c.qty("shields", Unit::Fraction).unwrap_or(d.shields).clamp(0.0, 1.0),
                    crash: c.num("crash").unwrap_or(d.crash).max(0.0),
                },
                None => d,
            }
        },
        formation_gap: fl.and_then(|g| g.num("formation_gap")).unwrap_or(3.0).max(0.0),
        attackers: fl.and_then(|g| g.node("attackers")).map(|n| {
            // At least one: a limit of 0 would leave a target nobody may attack.
            let limit = |k: &str| Get(n).num(k).map_or(usize::MAX, |v| v.max(1.0) as usize);
            Attackers { player: limit("player"), other: limit("other"), guns: Get(n).bool("guns").unwrap_or(true) }
        }),
        finish_own: fl.and_then(|g| g.qty("finish_own", Unit::Fraction)).unwrap_or(0.0).clamp(0.0, 1.0),
        formation: fl.and_then(|g| g.str("formation")).unwrap_or("vee").to_string(),
        debrief_delay: fl.and_then(|g| g.qty("debrief_delay", Unit::Time)).unwrap_or(30.0).max(0.0),
        breakdown: fl.and_then(|g| g.node("breakdown")).map(|n| Breakdown {
            effect: Get(n).node("effect").and_then(|e| DisabledEffect::parse(Get(e), [1.0, 0.75, 0.5])),
            explodes: Get(n).qty("explodes", Unit::Fraction).unwrap_or(0.0).clamp(0.0, 1.0),
        }),
        hits: fl.and_then(|g| g.node("hit_feedback")).map(|n| HitRules::parse(Get(n))).unwrap_or_default(),
        faults: fl
            .and_then(|g| g.node("cockpit_faults"))
            .map(|n| FaultRules::parse(Get(n), errors))
            .unwrap_or_default(),
        messages: fl.and_then(|g| g.node("messages")).map(|n| MessageRules::parse(Get(n))).unwrap_or_default(),
        calls_first: fl.and_then(|g| g.bool("calls_first")).unwrap_or(false),
        target_facing: fl.and_then(|g| g.bool("target_facing")).unwrap_or(false),
        take_over: fl.and_then(|g| g.qty("take_over", Unit::Time)).map(|t| t.max(0.0)),
        stay_for_enemies: fl.and_then(|g| g.bool("stay_for_enemies")).unwrap_or(false),
        docking: fl.and_then(|g| g.bool("docking")).unwrap_or(false).then_some(()),
        jump_points: fl.and_then(|g| g.node("jump_points")).map(|n| JumpRules::parse(Get(n))),
        jump_effect: fl.and_then(|g| g.node("jump_effect")).and_then(|n| JumpEffect::parse(Get(n))),
        disabled: fl.and_then(|g| g.node("disabled")).map(|n| DisabledRules::parse(Get(n))),
        ai: crate::content::tuning::AiTuning::parse(fl.and_then(|g| g.node("ai")).map(Get)),
        missiles: crate::content::tuning::MissileTuning::parse(fl.and_then(|g| g.node("missiles")).map(Get)),
        physics: crate::content::tuning::PhysicsTuning::parse(fl.and_then(|g| g.node("physics")).map(Get)),
        turning: fl.and_then(|g| g.node("turning")).map(|n| Turning::parse(Get(n))),
        drive: fl.and_then(|g| g.node("drive")).map(|n| Drive::parse(Get(n))),
        pilot_grades: fl.and_then(|g| g.node("pilot_grades")).map(|n| PilotGrades::parse(Get(n))),
        link_modes: match fl.and_then(|g| g.str("link_modes")) {
            None | Some("engine") => LinkModes::Engine,
            Some("original") => LinkModes::Original,
            Some(other) => {
                errors.push(format!("flight.link_modes: '{other}' is not engine or original"));
                LinkModes::Engine
            }
        },
    }
}

/// How a craft looks while it jumps out (`flight: {jump_effect: {…}}`, see `render::jump_out`).
/// Only drawn: it takes as long as the hyperdrive does (`hyperspace_time`, `jump_points.time`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JumpEffect {
    /// The lightning on the shells: a tiling picture on black (an asset).
    pub texture: String,
    pub color: [f32; 3],
    /// How long the whole takes, seconds; its end falls on the end of the countdown.
    pub time: f32,
    /// When a shell comes out of the craft, seconds from the start of `time`.
    pub shells: Vec<f32>,
    /// How long each grows, and then fades, seconds.
    pub grow: f32,
    pub fade: f32,
    /// How large each gets: 1.5 = half as large again as the craft.
    pub size: f32,
    /// How often the picture repeats along the craft's radius.
    pub repeat: f32,
    /// How often the craft comes back before it is gone for good.
    pub blinks: f32,
}

impl JumpEffect {
    /// Reads an effect's keys; `None` without a texture.
    fn parse(e: Get) -> Option<JumpEffect> {
        let time = |key: &str, d: f32| e.qty(key, Unit::Time).unwrap_or(d).max(0.0);
        Some(JumpEffect {
            texture: e.str("texture")?.to_string(),
            color: rgb(e, "color", JumpRules::default().color),
            time: time("time", 10.0),
            shells: e.nums("shells").unwrap_or_else(|| vec![0.0, 3.0, 6.0]),
            grow: time("grow", 4.0),
            fade: time("fade", 1.0),
            size: e.num("size").unwrap_or(1.5).clamp(0.1, 5.0),
            repeat: e.num("repeat").unwrap_or(1.0).max(0.01),
            blinks: e.num("blinks").unwrap_or(3.0).max(0.0).floor(),
        })
    }

    pub(crate) fn schema() -> Vec<crate::content::schema::Field> {
        use crate::content::schema::{f, Ty};
        vec![
            f("texture", Ty::Asset, "the lightning on the shells: a tiling picture on black"),
            f("color", Ty::Numbers(3), "[r, g, b], 0..1 ([0.72, 0.35, 1.0])"),
            f("time", Ty::Qty(Unit::Time), "how long it all takes; it ends with the countdown (10s)"),
            f("shells", Ty::List(Box::new(Ty::Num)), "when a shell comes out of the craft, seconds ([0, 3, 6])"),
            f("grow", Ty::Qty(Unit::Time), "how long each grows (4s)"),
            f("fade", Ty::Qty(Unit::Time), "how long it then takes to fade (1s)"),
            f("size", Ty::Num, "how large each gets, 1 being the craft (1.5)"),
            f("repeat", Ty::Num, "how often the picture repeats along the craft's radius (1)"),
            f("blinks", Ty::Num, "how often the craft comes back before it is gone (3)"),
        ]
    }
}

/// The rules for jump points (`flight: {jump_points: {…}}`, see `sim::jump`).
#[derive(Debug, Clone, PartialEq)]
pub struct JumpRules {
    /// Metres from the middle of one to its edge.
    pub radius: f32,
    /// Seconds a hyperdrive takes there.
    pub time: f32,
    /// Whether a craft has to stay inside until the countdown is over, or only to start it there.
    pub stay: bool,
    /// How fast the player's side comes out of the one it arrives by, m/s.
    pub arrival_speed: f32,
    /// An ambushed player starts this far from the way in, metres.
    pub ambush_distance: f32,
    /// A jump point opens this many seconds before somebody comes out of it (0: it does not show).
    pub notice: f32,
    /// Seconds it takes to open; it closes in half of that.
    pub open_time: f32,
    pub color: [f32; 3],
    /// The lightning seen inside one: a tiling picture (an asset; `None`: nothing is drawn).
    pub texture: Option<String>,
}

impl Default for JumpRules {
    fn default() -> Self {
        JumpRules {
            radius: 800.0,
            time: 3.0,
            stay: true,
            arrival_speed: 0.0,
            ambush_distance: 6000.0,
            notice: 0.0,
            open_time: 2.0,
            color: [0.72, 0.35, 1.0],
            texture: None,
        }
    }
}

impl JumpRules {
    fn parse(g: Get) -> JumpRules {
        let d = JumpRules::default();
        JumpRules {
            radius: g.qty("radius", Unit::Distance).unwrap_or(d.radius).max(50.0),
            time: g.qty("time", Unit::Time).unwrap_or(d.time).max(0.0),
            stay: g.bool("stay").unwrap_or(d.stay),
            arrival_speed: g.num("arrival_speed").unwrap_or(d.arrival_speed).max(0.0),
            ambush_distance: g.qty("ambush_distance", Unit::Distance).unwrap_or(d.ambush_distance).max(0.0),
            notice: g.qty("notice", Unit::Time).unwrap_or(d.notice).max(0.0),
            open_time: g.qty("open_time", Unit::Time).unwrap_or(d.open_time).max(0.1),
            color: g.nums("color").filter(|v| v.len() == 3).map_or(d.color, |v| [v[0], v[1], v[2]]),
            texture: g.str("texture").map(str::to_string),
        }
    }

    pub(crate) fn schema() -> Vec<crate::content::schema::Field> {
        use crate::content::schema::{f, Ty};
        vec![
            f("radius", Ty::Qty(Unit::Distance), "from the middle of one to its edge (800m)"),
            f("time", Ty::Qty(Unit::Time), "how long a hyperdrive takes there (3s)"),
            f("stay", Ty::Bool, "it has to stay inside until then; no: only to start there (yes)"),
            f("arrival_speed", Ty::Num, "how fast the player's side comes out of the one it arrives by, m/s (0)"),
            f("ambush_distance", Ty::Qty(Unit::Distance), "how far from the way in an ambushed player starts (6km)"),
            f(
                "notice",
                Ty::Qty(Unit::Time),
                "one opens, for all to see, this long before somebody comes out of it (0: it does not)",
            ),
            f("open_time", Ty::Qty(Unit::Time), "how long it takes to open; it closes in half of that (2s)"),
            f("color", Ty::Numbers(3), "on the radar and of the lightning ([0.72, 0.35, 1.0])"),
            f("texture", Ty::Asset, "the lightning seen from inside: a tiling picture (none)"),
        ]
    }
}

/// The console theme (R-CON-020).
pub(super) fn console_theme(node: Option<&Node>, errors: &mut Vec<String>) -> ConsoleTheme {
    let layer = |g: Get, errors: &mut Vec<String>, at: &str| ThemeLayer {
        colors: g
            .map("colors")
            .iter()
            .filter_map(|(k, _)| {
                let k = k.to_ascii_lowercase();
                if !CONSOLE_COLORS.contains(&k.as_str()) {
                    errors
                        .push(format!("console.{at}colors.{k}: not a console colour ({})", CONSOLE_COLORS.join(", ")));
                    return None;
                }
                Some((k.clone(), rgb(g.node("colors").map(Get)?, &k, [0.0; 3])))
            })
            .collect(),
        font: g.str("font").map(str::to_string),
        corner: g.num("corner"),
    };
    match node.map(Get) {
        Some(c) => ConsoleTheme {
            base: c.node("theme").map(|t| layer(Get(t), errors, "theme.")).unwrap_or_default(),
            cockpits: c
                .map("cockpits")
                .iter()
                .map(|(id, v)| (id.to_ascii_lowercase(), layer(Get(v), errors, &format!("cockpits.{id}."))))
                .collect(),
        },
        None => ConsoleTheme::default(),
    }
}
