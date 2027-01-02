//! # Headless battle runs (`--soak`)
//!
//! Balancing a fight by playing it again and again is slow and subjective. A soak run
//! plays a scenario without a window, as fast as the computer allows, and reports what
//! happened to the player's ship. Two pilots stand in for the player:
//!
//! - `passive` — flies at the nearest enemy at 60 % throttle and never shoots: how long
//!   does an undefended rocket last against these enemies at this difficulty?
//! - `ai` — flown by the ship class's own behaviour, like a wingman: roughly, can an
//!   average pilot in this ship win?
//! - `idle` — sits still and does nothing: in a defence mission, how long does the
//!   player have before the enemy wins on its own?
//!
//! ```text
//! openinterceptor --campaign default --soak rocket-vs-saucer --ship comet --difficulty cadet
//! soak rocket-vs-saucer (comet, cadet, passive): destroyed at 41.2 s; 214 hits taken; 0/3 enemies destroyed
//! ```

use crate::content::rules::FitContext;
use crate::content::Content;
use crate::sim::{ai, collision, Pilot, SimEvent, World, TICK};
use std::sync::Arc;

/// Who flies the player's ship during a soak run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoakPilot {
    Passive,
    Ai,
    /// As a wingman without a leader: it looks round for the best target all the time, and leaves
    /// alone what its behaviour does not `prefer`. Nearest to how a player flies.
    Lead,
    Idle,
}

impl SoakPilot {
    /// Reads `passive`, `ai` or `idle` (the `--soak-pilot` values), or `lead`.
    pub fn parse(s: &str) -> Option<SoakPilot> {
        match s {
            "passive" => Some(SoakPilot::Passive),
            "ai" => Some(SoakPilot::Ai),
            "lead" => Some(SoakPilot::Lead),
            "idle" => Some(SoakPilot::Idle),
            _ => None,
        }
    }

    /// The behaviour that flies the player's craft; `None`: `drive` does.
    fn flies_as(self) -> Option<ai::Behaviour> {
        match self {
            SoakPilot::Ai => Some(ai::Behaviour::Enemy),
            SoakPilot::Lead => Some(ai::Behaviour::Wingman),
            SoakPilot::Passive | SoakPilot::Idle => None,
        }
    }

    /// The name `parse` reads.
    pub fn name(self) -> &'static str {
        match self {
            SoakPilot::Passive => "passive",
            SoakPilot::Ai => "ai",
            SoakPilot::Lead => "lead",
            SoakPilot::Idle => "idle",
        }
    }
}

/// What a soak run found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SoakReport {
    /// Seconds until the player was destroyed, if it was.
    pub destroyed_at: Option<f32>,
    pub seconds: f32,
    pub hits_taken: usize,
    /// Hostile ships destroyed and present at the start.
    pub kills: usize,
    pub enemies: usize,
    /// The player's hull fraction at the end.
    pub hull: f32,
    /// When the first hit landed on the player: `destroyed_at` minus this is the time
    /// under fire, the figure to compare with `--balance`'s kill times.
    pub first_hit: Option<f32>,
    /// Hits on the player's friends (wingmen, a defended station or freighter): a
    /// scenario whose enemies go for those shows its fight here, not in `hits_taken`.
    pub friends_hit: usize,
    /// Shots the enemies fired, and shots the player's friends fired: next to the hits they
    /// say whether somebody misses or never shoots at all.
    pub enemy_shots: usize,
    pub friend_shots: usize,
    /// Missiles the player's friends launched.
    pub friend_missiles: usize,
    /// Hostile ships shot helpless.
    pub disabled: usize,
    /// How spread out the fight was for the player, sampled twice a second.
    pub spread: Spread,
    /// What is left of the hulls of the player's craft and its wing on average (0 for a lost
    /// one), how many were lost, and how many there were.
    pub squadron: (f32, usize, usize),
    /// The classes the enemy flew, and how many of each.
    pub foes: Vec<(String, usize)>,
}

/// What a campaign would bring into a soaked mission: how hard the enemies try, what the player
/// knows, and what the squadron's craft are fitted with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Situation {
    /// The rating of every faction that has a rule for one (`escalation:`); `None`: the mission is
    /// flown as it is written, as outside a campaign.
    pub rating: Option<f32>,
    /// The rival's tech level (0: the first) and the campaign's month.
    pub tech: u32,
    pub month: u32,
    /// The topics the player has researched.
    pub topics: Vec<String>,
    /// Items (`items:`) in every craft of the squadron, instead of what its class carries.
    pub fit: Vec<String>,
    /// Roles the squadron goes for, the most important first ([`choose_targets`]); empty: the
    /// pilots shoot at what they like.
    pub targets: Vec<String>,
}

/// Plays the leader who has read the orders: the player's craft goes for the nearest member of the
/// first of `roles` that has one worth a shot, and the squadron is told to attack the same.
///
/// Not worth a shot is what cannot be brought down yet (`holds_out`), and what is disabled, unless
/// it is broken for good: that will not be of any other use.
fn choose_targets(w: &mut World, run: &crate::mission::MissionRun, roles: &[String]) {
    let Some(me) = w.get(run.player) else { return };
    let (at, now) = (me.position, me.target);
    let worth = |id: &crate::sim::ShipId| {
        let s = w.get(*id)?;
        (s.hull_floor <= 0.0 && (!s.disabled || s.burnt_out)).then_some((*id, s.position.distance_squared(at)))
    };
    let of = |name: &String| {
        let r = run.def.roles.iter().position(|r| r.name == *name)?;
        // (The one it is after already stays the one: no turning back halfway.)
        let there = || run.roles[r].members.iter().filter_map(worth);
        there().find(|(id, _)| Some(*id) == now).or_else(|| there().min_by(|a, b| a.1.total_cmp(&b.1)))
    };
    let target = roles.iter().find_map(of).map(|(id, _)| id);
    if let Some(s) = w.get_mut(run.player) {
        s.target = target.or(s.target);
        if let Pilot::Ai(state) = &mut s.pilot {
            // A wingman who follows himself, and has been told to attack what he has targeted.
            state.leader = target.map(|_| run.player);
        }
    }
    let order = if target.is_some() { ai::WingOrder::AttackMyTarget } else { ai::WingOrder::FireAtWill };
    ai::order_wingmen(w, run.player, order, None);
}

impl Situation {
    /// The fitted items as a craft's loadout.
    fn loadout(&self, content: &Content) -> Result<Option<crate::campaign::Loadout>, String> {
        if self.fit.is_empty() {
            return Ok(None);
        }
        let def = content.rules.strategy.as_ref().ok_or("--soak-fit: this campaign has no items")?;
        let mut l = crate::campaign::Loadout::default();
        for id in &self.fit {
            let it = &def.items[def.item(id).ok_or(format!("--soak-fit: no item '{id}'"))?];
            match it.kind.as_str() {
                "beam" => l.beams.push(it.id.clone()),
                "missile" => l.missiles.push((it.id.clone(), it.rounds)),
                "shield" => l.shields = Some(it.protection),
                "armor" => l.armor = Some(l.armor.unwrap_or(0.0) + it.protection),
                "engine" => l.speed = it.speed,
                other => return Err(format!("--soak-fit: '{id}' is no equipment but of kind {other}")),
            }
        }
        Ok(Some(l))
    }

    /// What the battle gets to know (`World::fit_context`).
    fn context(&self, content: &Content, own: crate::content::rules::ShipClassId, lot: u64) -> FitContext {
        let rules = &content.rules;
        let climbs = rules.strategy.iter().flat_map(|s| &s.escalation.factions);
        FitContext {
            tech: self.tech.max(1),
            month: self.month,
            topics: self.topics.clone(),
            ratings: self.rating.iter().flat_map(|r| climbs.clone().map(|c| (c.faction.clone(), *r))).collect(),
            against: Some(rules.faction(rules.ship(own).faction).id.clone()),
            lot,
            ..Default::default()
        }
    }
}

/// Distances from the player to the enemy fighters during a run: what decides whether a
/// person can find, follow and hit them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Spread {
    /// Metres to the nearest enemy craft at each sample.
    nearest: Vec<f32>,
    /// That craft's speed relative to the player at each sample, m/s.
    closing: Vec<f32>,
    /// The farthest an enemy craft ever was, metres.
    pub farthest: f32,
}

impl Spread {
    /// Adds one sample of the world as it is now.
    fn sample(&mut self, w: &World, player: crate::sim::ShipId) {
        let Some(me) = w.get(player) else { return };
        let mut best: Option<(f32, f32)> = None;
        for s in &w.ships {
            if !s.alive || !w.rules.hostile(me.faction, s.faction) || w.rules.ship(s.class).max_speed < 1.0 {
                continue;
            }
            let d = s.position.distance(me.position);
            self.farthest = self.farthest.max(d);
            if best.is_none_or(|(b, _)| d < b) {
                best = Some((d, (s.velocity - me.velocity).length()));
            }
        }
        if let Some((d, v)) = best {
            self.nearest.push(d);
            self.closing.push(v);
        }
    }

    /// The value below which `part` (0..1) of the samples lie; 0 without samples.
    fn quantile(v: &[f32], part: f32) -> f32 {
        let mut v = v.to_vec();
        v.sort_by(f32::total_cmp);
        v.get(((v.len() as f32 * part) as usize).min(v.len().saturating_sub(1))).copied().unwrap_or(0.0)
    }

    /// `nearest enemy 900 m (90 %: 2400 m), relative speed 310 m/s, farthest 4100 m`.
    pub fn summary(&self) -> String {
        format!(
            "nearest enemy {:.0} m (90 %: {:.0} m), relative speed {:.0} m/s, farthest {:.0} m",
            Self::quantile(&self.nearest, 0.5),
            Self::quantile(&self.nearest, 0.9),
            Self::quantile(&self.closing, 0.5),
            self.farthest
        )
    }
}

impl SoakReport {
    /// Counts what happened in the tick that ended at `now`.
    fn count(&mut self, w: &World, player: crate::sim::ShipId, now: f32) {
        let me = w.ships[player.index as usize].faction;
        let hostile = |id: crate::sim::ShipId| w.rules.hostile(me, w.ships[id.index as usize].faction);
        for e in &w.events {
            match e {
                SimEvent::Hit { ship, .. } if *ship == player => {
                    self.first_hit.get_or_insert(now);
                    self.hits_taken += 1
                }
                SimEvent::Hit { ship, .. } if !hostile(*ship) => self.friends_hit += 1,
                SimEvent::BeamFired { ship, .. } if hostile(*ship) => self.enemy_shots += 1,
                SimEvent::BeamFired { ship, .. } if *ship != player => self.friend_shots += 1,
                SimEvent::MissileLaunched { ship, .. } if *ship != player && !hostile(*ship) => {
                    self.friend_missiles += 1
                }
                SimEvent::Disabled { ship, .. } if hostile(*ship) => self.disabled += 1,
                SimEvent::Destroyed { ship, .. } if *ship == player => self.destroyed_at = Some(now),
                SimEvent::Destroyed { ship, .. } if hostile(*ship) => self.kills += 1,
                _ => {}
            }
        }
    }

    /// One line for the console.
    pub fn summary(&self) -> String {
        let fate = match self.destroyed_at {
            Some(t) => format!("destroyed at {t:.1} s"),
            None => format!("survived {:.0} s with {:.0}% hull", self.seconds, self.hull * 100.0),
        };
        let mut out = format!("{fate}; {} hits taken", self.hits_taken);
        if let Some(t) = self.first_hit {
            out.push_str(&format!(" (the first at {t:.1} s)"));
        }
        out.push_str(&format!(
            "; {} hits on friends; {}/{} enemies destroyed, {} disabled; shots: enemies {}, friends {} and {} missiles",
            self.friends_hit,
            self.kills,
            self.enemies,
            self.disabled,
            self.enemy_shots,
            self.friend_shots,
            self.friend_missiles
        ));
        out.push_str(&format!("; {}", self.spread.summary()));
        let (hull, lost, of) = self.squadron;
        if of > 0 {
            out.push_str(&format!("; squadron: {:.0}% hull, {lost} of {of} lost", hull * 100.0));
            let foes: Vec<String> = self.foes.iter().map(|(c, n)| format!("{n} {c}")).collect();
            out.push_str(&format!("; against {}", foes.join(", ")));
        }
        out
    }
}

/// Collision shapes for every ship class, from the models (as the game builds them).
pub fn collision_shapes(content: &Content) -> Vec<collision::Shape> {
    content
        .rules
        .ships
        .iter()
        .map(|class| match content.load_model(&class.model, class.model_pack, class.model_scale) {
            Ok(m) => collision::Shape::from_model(&m, class.solid()),
            Err(_) => collision::Shape::sphere(10.0),
        })
        .collect()
}

/// One line on each role of a mission as it stands: who is left and in what state, for
/// `--soak-log`.
fn role_log(w: &World, run: &crate::mission::MissionRun) -> String {
    let mut out = format!("t={:.0}", w.time);
    let me = w.ships[run.player.index as usize].position;
    for (def, r) in run.def.roles.iter().zip(&run.roles).filter(|(_, r)| r.arrived) {
        let live: Vec<_> = r.members.iter().filter_map(|m| w.get(*m)).collect();
        let near = live.iter().map(|s| s.position.distance(me)).fold(f32::INFINITY, f32::min);
        let hull = live.iter().map(|s| s.hull / w.rules.ship(s.class).hull.max(1.0)).fold(1.0, f32::min);
        out.push_str(&format!(" | {} {}/{}", def.name, live.len(), r.members.len()));
        if !live.is_empty() {
            let cover: f32 = live.iter().map(|s| s.shield_fore + s.shield_aft + s.armor + s.armor_aft).sum();
            out.push_str(&format!(" hull {:.0}% cover {cover:.0} at {near:.0} m", hull * 100.0));
            let helpless = live.iter().filter(|s| s.disabled).count();
            if helpless > 0 {
                out.push_str(&format!(", {helpless} disabled"));
            }
            // What the first of them is doing.
            if let Some(s) = live.first() {
                out.push_str(&format!(", {:.0} m/s", s.velocity.length()));
                let on = |id: Option<crate::sim::ShipId>| id.and_then(|t| w.get(t));
                if let Some(t) = on(s.towing) {
                    out.push_str(&format!(", tows {} to {:.0} m", t.name, t.position.distance(s.position)));
                } else if let Some(t) = on(s.target) {
                    out.push_str(&format!(", after {} at {:.0} m", t.name, t.position.distance(s.position)));
                }
            }
        }
        if !r.mounts.is_empty() {
            let left = r.mounts.iter().filter(|(_, m)| w.get(*m).is_some_and(|s| s.mount.is_some())).count();
            out.push_str(&format!(" modules {left}/{}", r.mounts.len()));
        }
        if r.taken + r.retreated > 0 {
            out.push_str(&format!(" taken {} left {}", r.taken, r.retreated));
        }
    }
    out
}

/// Plays mission `id` for up to `seconds` with `pilot` in the player's seat, and returns
/// the report and the mission's result (`None` if it was still running). With `log`, prints
/// the state of its roles every so many seconds. `wing` more craft of the player's class fly
/// along, as a campaign's squadron does, and `situation` is what else a campaign brings.
#[allow(clippy::too_many_arguments)] // one per command line option
pub fn run_mission(
    content: &Content,
    id: &str,
    ship: Option<&str>,
    seconds: f32,
    pilot: SoakPilot,
    seed: Option<u64>,
    log: Option<f32>,
    wing: usize,
    situation: &Situation,
) -> Result<(SoakReport, Option<String>), String> {
    let def = content.rules.missions.iter().find(|m| m.id == id).ok_or(format!("no mission '{id}'"))?;
    let lot = seed.unwrap_or(0);
    let mut def = def.pick(lot);
    let own = match ship.map(str::to_string).or(def.player_class.clone()) {
        Some(s) => content.rules.ship_id(&s).ok_or(format!("no ship class '{s}'"))?,
        None => *content.rules.playable_ships().first().ok_or("no playable ship defined")?,
    };
    let cx = situation.context(content, own, lot);
    if situation.rating.is_some() {
        def = crate::content::escalation::escalate(&content.rules, &def.settled(lot), &cx);
    }
    let loadout = situation.loadout(content)?;
    let bring = |w: &mut World, squadron: &[crate::sim::ShipId]| {
        w.fit_context = cx.clone();
        let Some(mut l) = loadout.clone() else { return };
        for id in squadron {
            crate::app::flight::apply_loadout(w, *id, &l);
            // They are all of one class: an engine makes it faster once, not once for each craft.
            l.speed = 0.0;
        }
    };
    run_def_watched(content, &def, ship, seconds, pilot, seed, log, wing, &bring, &situation.targets, &mut |_, _| true)
}

/// [`run_mission`] with a mission made up already, such as one with a campaign's base in it.
#[allow(clippy::too_many_arguments)]
pub fn run_def(
    content: &Content,
    def: &crate::content::mission::MissionDef,
    ship: Option<&str>,
    seconds: f32,
    pilot: SoakPilot,
    seed: Option<u64>,
    log: Option<f32>,
    wing: usize,
) -> Result<(SoakReport, Option<String>), String> {
    run_def_watched(content, def, ship, seconds, pilot, seed, log, wing, &|_, _| {}, &[], &mut |_, _| true)
}

/// [`run_def`] with somebody looking on: `watch` sees the battle after every tick, and the run
/// stops early when it answers `false`. The mission editor's trial runs note with it when the
/// waves came, and stop with it. `bring` may change the world before the first tick; it also gets
/// the craft of the player's squadron. `targets`: [`Situation::targets`].
#[allow(clippy::too_many_arguments)]
pub fn run_def_watched(
    content: &Content,
    def: &crate::content::mission::MissionDef,
    ship: Option<&str>,
    seconds: f32,
    pilot: SoakPilot,
    seed: Option<u64>,
    log: Option<f32>,
    wing: usize,
    bring: &dyn Fn(&mut World, &[crate::sim::ShipId]),
    targets: &[String],
    watch: &mut dyn FnMut(&World, &crate::mission::MissionRun) -> bool,
) -> Result<(SoakReport, Option<String>), String> {
    let rules = Arc::new(content.rules.clone());
    let choice = match ship {
        Some(s) => Some(rules.ship_id(s).ok_or(format!("no ship class '{s}'"))?),
        None => None,
    };
    let shapes = Arc::new(collision_shapes(content));
    let (mut w, mut run) = crate::mission::MissionRun::start(def, rules.clone(), shapes.clone(), choice)?;
    if wing > 0 {
        // The class is known once the player is there; then it starts again, with the wing.
        let class = rules.ship(w.ships[run.player.index as usize].class).id.clone();
        let mates: Vec<(String, String)> = (0..wing).map(|k| (class.clone(), format!("Wing {}", k + 1))).collect();
        (w, run) = crate::mission::MissionRun::start(
            &def.with_squadron(&mates, content.rules.flight.squadron_spacing),
            rules,
            shapes,
            choice,
        )?;
    }
    w.reseed(seed);
    let player = run.player;
    // The player's craft first, then the wing: a role each (`MissionDef::with_squadron`).
    let mates = (0..wing).map(crate::content::mission::squadron_role);
    let mates = mates.filter_map(|name| {
        let r = run.def.roles.iter().rposition(|r| r.name == name)?;
        run.roles[r].members.first().copied()
    });
    let squadron: Vec<crate::sim::ShipId> = std::iter::once(player).chain(mates).collect();
    bring(&mut w, &squadron);
    if let Some(as_a) = pilot.flies_as() {
        if let Some(s) = w.get_mut(player) {
            s.pilot = Pilot::Ai(ai::AiState::new(as_a, None, glam::Vec3::ZERO));
        }
    }
    let ticks = (seconds / TICK) as usize;
    let mut tally = SoakReport::default();
    for k in 0..ticks {
        drive(&mut w, player, pilot);
        if k % 30 == 0 && !targets.is_empty() && pilot == SoakPilot::Lead {
            choose_targets(&mut w, &run, targets);
        }
        w.step();
        if k % 30 == 0 {
            tally.spread.sample(&w, player);
        }
        tally.count(&w, player, (k + 1) as f32 * TICK);
        run.update(&mut w);
        if pilot.flies_as().is_some() {
            second_part(&mut w, &run);
        }
        if log.is_some_and(|every| k % ((every / TICK) as usize).max(1) == 0) {
            println!("{}", role_log(&w, &run));
        }
        if !watch(&w, &run) || run.debrief.is_some() {
            break;
        }
    }
    let d = run.debrief.clone();
    let s = &w.ships[player.index as usize];
    let hull_of = |id: &crate::sim::ShipId| {
        let s = &w.ships[id.index as usize];
        (s.alive || s.departed).then(|| (s.hull / w.rules.ship(s.class).hull.max(1.0)).clamp(0.0, 1.0) + 0.0)
    };
    let hulls: Vec<Option<f32>> = squadron.iter().map(hull_of).collect();
    let mut foes: Vec<(String, usize)> = Vec::new();
    for e in w.ships.iter().filter(|e| w.rules.hostile(s.faction, e.faction) && e.mount.is_none()) {
        let id = &w.rules.ship(e.class).id;
        match foes.iter_mut().find(|(c, _)| c == id) {
            Some((_, n)) => *n += 1,
            None => foes.push((id.clone(), 1)),
        }
    }
    let report = SoakReport {
        squadron: (
            hulls.iter().flatten().sum::<f32>() / hulls.len().max(1) as f32,
            hulls.iter().filter(|h| h.is_none()).count(),
            hulls.len(),
        ),
        foes,
        destroyed_at: (!s.alive && !s.departed).then_some((w.time - 0.0) as f32),
        seconds: d.as_ref().map(|d| d.seconds).unwrap_or(seconds),
        kills: run.kills() as usize,
        hull: (s.hull / w.rules.ship(s.class).hull.max(1.0)).clamp(0.0, 1.0) + 0.0,
        ..tally
    };
    Ok((report, d.map(|d| d.result)))
}

/// What a mission in two parts asks of the player besides fighting: jump when the way is
/// open, and set off the Nova bomb on the other side.
fn second_part(w: &mut World, run: &crate::mission::MissionRun) {
    let id = run.player;
    if w.jump_held == Some(id) {
        if let Some(s) = w.get_mut(id).filter(|s| s.hyperspace.is_none()) {
            s.hyperspace = Some(5.0);
        }
    } else if run.jumped {
        let rules = w.rules.clone();
        let bomb = |s: &crate::sim::Ship| s.missiles.iter().position(|(m, n)| *n > 0 && rules.missile(*m).fuse > 0.0);
        let Some(rack) = w.get(id).and_then(bomb) else { return };
        let Some(s) = w.get_mut(id) else { return };
        s.missiles[rack].1 -= 1;
        let class = s.missiles[rack].0;
        let (at, v) = (s.position, s.velocity + s.forward() * 20.0);
        let life = rules.missile(class).duration;
        let m = crate::sim::Missile::new(class, id, s.faction, None, at, v, life);
        crate::sim::guidance::launch(w, m);
    }
}

/// Sets the player's controls for this tick (the AI pilot flies itself).
fn drive(w: &mut World, player: crate::sim::ShipId, pilot: SoakPilot) {
    match pilot {
        SoakPilot::Passive => passive_controls(w, player),
        SoakPilot::Idle => {
            if let Some(s) = w.get_mut(player) {
                s.controls = crate::sim::Controls { throttle_set: Some(0.0), ..Default::default() };
            }
        }
        SoakPilot::Ai | SoakPilot::Lead => {}
    }
}

/// The passive pilot: 60 % throttle, nose on the nearest enemy, never shooting.
fn passive_controls(w: &mut World, player: crate::sim::ShipId) {
    let aim = crate::sim::targeting::nearest_hostile(w, player).map(|t| w.ships[t.index as usize].position);
    if let Some(s) = w.get_mut(player) {
        let mut c = crate::sim::Controls { throttle_set: Some(0.6), ..Default::default() };
        if let Some(p) = aim {
            let (pitch, yaw, roll, _) = ai::steer_towards(s, p);
            (c.pitch, c.yaw, c.roll) = (pitch, yaw, roll);
        }
        s.controls = c;
    }
}

/// Plays `scenario` for up to `seconds` with `pilot` in the player's seat.
pub fn run(
    content: &Content,
    scenario: &str,
    ship: Option<&str>,
    seconds: f32,
    pilot: SoakPilot,
    seed: Option<u64>,
) -> Result<SoakReport, String> {
    let sc = content.scenario(scenario).ok_or(format!("no scenario '{scenario}'"))?;
    let rules = Arc::new(content.rules.clone());
    let choice = match ship {
        Some(s) => Some(rules.ship_id(s).ok_or(format!("no ship class '{s}'"))?),
        None => None,
    };
    let (mut w, player) = World::from_scenario(sc, rules.clone(), Arc::new(collision_shapes(content)), choice)?;
    w.reseed(seed);
    let me = w.get(player).expect("just spawned").faction;
    let enemies = w.ships.iter().filter(|s| s.alive && rules.hostile(me, s.faction)).count();
    if let Some(as_a) = pilot.flies_as() {
        if let Some(s) = w.get_mut(player) {
            s.pilot = Pilot::Ai(ai::AiState::new(as_a, None, glam::Vec3::ZERO));
        }
    }
    let mut report = SoakReport {
        destroyed_at: None,
        seconds,
        hits_taken: 0,
        kills: 0,
        enemies,
        hull: 1.0,
        first_hit: None,
        friends_hit: 0,
        enemy_shots: 0,
        friend_shots: 0,
        spread: Spread::default(),
        disabled: 0,
        friend_missiles: 0,
        squadron: (0.0, 0, 0), // (a scenario has no squadron)
        foes: Vec::new(),
    };
    let ticks = (seconds / TICK) as usize;
    for k in 0..ticks {
        drive(&mut w, player, pilot);
        w.step();
        if k % 30 == 0 {
            report.spread.sample(&w, player);
        }
        report.count(&w, player, (k + 1) as f32 * TICK);
        if report.destroyed_at.is_some() {
            break;
        }
    }
    let s = &w.ships[player.index as usize];
    report.hull = (s.hull / w.rules.ship(s.class).hull.max(1.0)).clamp(0.0, 1.0) + 0.0;
    Ok(report)
}

#[cfg(test)]
mod all_in;
#[cfg(test)]
mod gateway;
#[cfg(test)]
mod hulks;
#[cfg(test)]
mod recovery;
#[cfg(test)]
mod summit;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentConfig;

    pub(super) fn content(level: &str) -> Content {
        let packs = crate::content::checkout_dirs();
        Content::load(&ContentConfig {
            pack_dirs: packs,
            no_original: true,
            difficulty: Some(level.into()),
            ..Default::default()
        })
        .unwrap()
    }

    /// With the default campaign's own pace: what the hangar promises is what it takes, and a
    /// wreck takes a few days.
    #[test]
    fn a_damaged_rocket_is_repaired_in_a_few_days() {
        let c = content("cadet");
        let def = c.rules.strategy.as_ref().expect("the default campaign");
        let mut game = crate::campaign::Campaign::new(def, 0, 5);
        assert_eq!(game.craft[0].repair_days(def), None);
        game.set_condition(def, 0, [0.2, 1.0, 1.0, 0.6, 0.6]);
        let days = game.craft[0].repair_days(def).unwrap();
        assert!((3.0..4.0).contains(&days), "{days}");
        let began = game.hours;
        while game.craft[0].condition.is_some() {
            game.advance(def, 1.0);
            assert!(game.hours < began + 240.0, "it is never repaired");
        }
        let took = (game.hours - began) as f32 / 24.0;
        assert!((took - days).abs() < 0.1, "{took} days, not {days}");
    }

    /// The balance promise of the default campaign: at cadet, an undefended rocket is not
    /// shot down in the first minute of the Dominion raid (whose enemies are after the
    /// station), and enemies that are after the rocket itself hit it far more at space_ace
    /// than at cadet. Three seeds each: which personalities the pilots draw differs.
    #[test]
    fn default_campaign_difficulty_scales_enemy_lethality() {
        let easy = run(&content("cadet"), "dominion-raid", Some("meteor"), 60.0, SoakPilot::Passive, None).unwrap();
        assert!(easy.destroyed_at.is_none(), "cadet: {}", easy.summary());
        let hits = |level: &str| -> usize {
            let c = content(level);
            let one = |s| run(&c, "duel-raider-saucer", Some("meteor"), 60.0, SoakPilot::Passive, Some(s));
            (1..=3).map(|s| one(s).unwrap().hits_taken).sum()
        };
        let (cadet, ace) = (hits("cadet"), hits("space_ace"));
        assert!(ace > cadet * 2, "hits in three duels: cadet {cadet}, space_ace {ace}");
    }

    /// The default campaign's enemies keep up with the player (`escalation:`, `better:`): at the
    /// start they come as their missions say; late, new craft take the place of the old ones, never
    /// more of a kind than may come, and never in a role that is `as_written`.
    #[test]
    fn default_enemies_come_in_better_craft_as_the_rating_climbs() {
        let c = content("cadet");
        let rules = &c.rules;
        let me = rules.ship_id("comet").unwrap();
        let (mut met, mut largest) = (Vec::new(), 0);
        for m in &rules.missions {
            for lot in 0..12 {
                let plain = m.settled(lot);
                let at = |rating| {
                    let s = Situation { rating: Some(rating), ..Default::default() };
                    crate::content::escalation::escalate(rules, &plain, &s.context(&c, me, lot))
                };
                assert!(at(1.0).roles == plain.roles, "{}: rating 1 is as written", m.id);
                let late = at(10.0);
                for (new, old) in late.roles.iter().zip(&plain.roles).filter(|(new, _)| new.settled) {
                    assert!(!old.as_written || new.classes == old.classes, "{}: {}", m.id, old.name);
                    largest = largest.max(new.classes.len() as i32 - old.classes.len() as i32);
                }
                let now: Vec<&String> = late.roles.iter().filter(|r| r.settled).flat_map(|r| &r.classes).collect();
                let count = |class: &str| now.iter().filter(|c| **c == class).count();
                assert!(count("bad_debt") <= 1 && count("marshal_saucer") <= 2, "{}: {now:?}", m.id);
                met.extend(now.into_iter().cloned());
            }
        }
        for class in ["tuned_rod", "magpie", "bad_debt", "monocle_saucer", "marshal_saucer", "screened_sentinel"] {
            assert!(met.iter().any(|c| c == class), "nobody ever meets {class}");
            // Each flies in its own way, not in that of the craft it is made from.
            let class = rules.ship(rules.ship_id(class).unwrap());
            let own = class.behaviour.is_some_and(|b| {
                class.personalities.is_empty() || class.personalities.iter().any(|(p, w)| *p == b && *w > 0.0)
            });
            assert!(own && class.better.is_empty(), "{}", class.id);
        }
        assert_eq!(largest, 2, "reinforcements");
    }

    /// However good the player has become, the pirates' old craft are still about (`keeps:`).
    #[test]
    fn the_old_hot_rods_never_die_out() {
        let c = content("cadet");
        let rules = &c.rules;
        let me = rules.ship_id("comet").unwrap();
        let band = rules.missions.iter().find(|m| m.id == "comet_band").unwrap();
        let (mut old, mut all) = (0, 0);
        for lot in 0..200 {
            let s = Situation { rating: Some(12.0), ..Default::default() };
            let m = crate::content::escalation::escalate(rules, &band.settled(lot), &s.context(&c, me, lot));
            all += m.roles[0].classes.len();
            old += m.roles[0].classes.iter().filter(|c| *c == "hotrod" || *c == "patched_rod").count();
        }
        let share = old as f32 / all as f32;
        assert!((0.25..0.5).contains(&share), "{share}");
    }

    /// Left alone, the pirates' big craft come alongside, take what they came for and leave.
    #[test]
    fn the_charabanc_and_the_landlady_call_and_go() {
        let c = content("captain");
        let rules = Arc::new(c.rules.clone());
        for (mission, role) in [("pirate_siege", "charabanc"), ("pirate_ambush", "landlady")] {
            let def = rules.missions.iter().find(|m| m.id == mission).unwrap();
            let shapes = Arc::new(collision_shapes(&c));
            let (mut w, mut run) = crate::mission::MissionRun::start(def, rules.clone(), shapes, None).unwrap();
            w.reseed(Some(3));
            let r = def.roles.iter().position(|r| r.name == role).unwrap();
            let mut left = false;
            for _ in 0..(400.0 / TICK) as usize {
                passive_controls(&mut w, run.player);
                // The hot-rods are shot down at once, and nothing else comes to any harm.
                let rods: Vec<_> = (0..def.roles.len())
                    .filter(|k| def.roles[*k].name.contains("hotrods"))
                    .flat_map(|k| run.roles[k].members.clone())
                    .collect();
                for id in rods {
                    if let Some(s) = w.get_mut(id) {
                        s.hull = 0.0;
                    }
                }
                w.step();
                run.update(&mut w);
                let there = run.roles[r].members.iter().any(|m| w.get(*m).is_some());
                if !run.roles[r].docked.is_empty() && !there {
                    left = true;
                    break;
                }
            }
            assert!(left, "{mission}: docked {}", run.roles[r].docked.len());
        }
    }

    /// Equipment for a soak comes from the campaign's items, and an unknown one is an error.
    #[test]
    fn a_situation_fits_the_squadron() {
        let c = content("cadet");
        let with = |fit: &[&str]| Situation { fit: fit.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        let l = with(&["heat_ray", "heat_ray", "force_field", "seeker"]).loadout(&c).unwrap().unwrap();
        assert_eq!((l.beams.len(), l.missiles.len(), l.shields.is_some(), l.armor), (2, 1, true, None));
        assert!(with(&["teapot"]).loadout(&c).is_err() && with(&["robot_brain"]).loadout(&c).is_err());
        assert_eq!(with(&[]).loadout(&c).unwrap(), None);
    }

    /// The default campaign keeps its fights together: the nearest enemy is within 1.2 km
    /// for at least half of a duel, and never more than a few kilometres off. (Before
    /// app 0.22.70 that median was up to 3 km.)
    #[test]
    fn default_duels_stay_within_reach() {
        let c = content("cadet");
        for sc in ["duel-scout-saucer", "duel-raider-saucer", "duel-hotrod"] {
            let r = run(&c, sc, None, 90.0, SoakPilot::Ai, Some(1)).unwrap();
            let (half, most) = (Spread::quantile(&r.spread.nearest, 0.5), Spread::quantile(&r.spread.nearest, 0.9));
            assert!(half < 1200.0 && most < 2500.0, "{sc}: {}", r.summary());
        }
    }

    /// Both missions with something to be taken off a stopped ship are won by flying up to it,
    /// with one of its escort as the target.
    #[test]
    fn what_a_stopped_ship_carries_is_taken_by_coming_near() {
        let c = content("cadet");
        let rules = Arc::new(c.rules.clone());
        for (mission, ship, escort) in
            [("survey_flight", "surveyor", "robots"), ("regents_message", "courier", "escort")]
        {
            let def = rules.missions.iter().find(|m| m.id == mission).unwrap();
            let shapes = Arc::new(collision_shapes(&c));
            let (mut w, mut run) = crate::mission::MissionRun::start(def, rules.clone(), shapes, None).unwrap();
            let first = |n: &str| run.roles[def.roles.iter().position(|r| r.name == n).unwrap()].members[0];
            let (ship, escort) = (first(ship), first(escort));
            w.get_mut(ship).unwrap().hull = rules.ship(w.get(ship).unwrap().class).hull * 0.4;
            for k in 0..(10.0 / TICK) as usize {
                passive_controls(&mut w, run.player);
                // Nobody's guns do any harm, and the player stays alongside after two seconds.
                let beside = w.get(ship).unwrap().position + glam::Vec3::Y * 150.0;
                let me = w.get_mut(run.player).unwrap();
                (me.hull, me.target) = (1.0e6, Some(escort));
                if k as f32 * TICK > 2.0 {
                    me.position = beside;
                }
                w.step();
                run.update(&mut w);
            }
            assert_eq!(run.debrief.as_ref().map(|d| d.result.as_str()), Some("win"), "{mission}");
        }
    }

    /// Plays `cargo_inspection` with nobody shooting. At 5 s the player knows who has the
    /// defector if `found`; `rob`: the pirates' shuttle is shot to a drifting hull once it has
    /// them. Returns the result, the time, and whether the pirates' shuttle ever had them.
    fn fetch_the_defector(c: &Content, seed: u64, found: bool, rob: bool) -> (String, f32, bool) {
        let rules = Arc::new(c.rules.clone());
        let def = rules.missions.iter().find(|m| m.id == "cargo_inspection").unwrap();
        let shapes = Arc::new(collision_shapes(c));
        let (mut w, mut run) = crate::mission::MissionRun::start(def, rules.clone(), shapes, None).unwrap();
        w.reseed(Some(seed));
        let role = |n: &str| def.roles.iter().position(|r| r.name == n).unwrap();
        let (ours, theirs, saucers) = (role("shuttle"), role("raider_shuttle"), role("saucers"));
        let mut robbed = false;
        for k in 0..(900.0 / TICK) as usize {
            passive_controls(&mut w, run.player);
            // Nobody's guns do any harm: only the errand itself is under test.
            for s in &mut w.ships {
                s.hull = s.hull.max(rules.ship(s.class).hull);
            }
            if found && k == 300 {
                run.passenger.found = true;
            }
            let has = run.passenger.carrier.filter(|id| run.roles[theirs].members.contains(id));
            robbed |= has.is_some();
            if let Some(s) = has.filter(|_| rob).and_then(|id| w.get_mut(id)) {
                s.yielded = true;
            }
            w.step();
            run.update(&mut w);
            let docked = [ours, theirs].iter().any(|&r| {
                run.roles[r]
                    .members
                    .iter()
                    .any(|m| matches!(&w.ships[m.index as usize].pilot, Pilot::Ai(a) if a.alongside > 0.0))
            });
            assert!(docked || !run.roles[saucers].arrived || k > 600, "saucers before anybody docked");
            if let Some(d) = &run.debrief {
                return (d.result.clone(), k as f32 * TICK, robbed);
            }
        }
        ("nothing".into(), 900.0, robbed)
    }

    /// The defector is fetched by whoever finds them, and can be taken back from the pirates.
    #[test]
    fn the_defector_is_fetched_by_the_shuttles() {
        let c = content("cadet");
        for seed in 1..=2 {
            let found = fetch_the_defector(&c, seed, true, true);
            let theirs = fetch_the_defector(&c, seed, false, false);
            let back = fetch_the_defector(&c, seed, false, true);
            println!("found {found:?}, left to the pirates {theirs:?}, taken back {back:?}");
            assert_eq!((found.0.as_str(), back.0.as_str()), ("win", "win"), "{found:?} {back:?}");
            assert!(theirs.0 == "lose" && theirs.2 && back.2, "{theirs:?} {back:?}");
            assert!(back.1 > 30.0 && theirs.1 > 60.0);
        }
    }

    /// Wingmen help to disable a ship and do not destroy it: in `capture-trial` one of them
    /// has only ordinary guns and rockets, and the saucer lives through every battle.
    #[test]
    fn wingmen_leave_the_prize_of_the_capture_trial_whole() {
        let c = content("cadet");
        let runs: Vec<_> =
            (1..=3).map(|s| run(&c, "capture-trial", None, 90.0, SoakPilot::Ai, Some(s)).unwrap()).collect();
        assert!(runs.iter().all(|r| r.kills == 0), "destroyed: {runs:?}");
        assert!(runs.iter().any(|r| r.disabled > 0), "never disabled: {runs:?}");
    }

    /// The balance promise for defence missions: at the easiest level the defended
    /// station holds for at least 150 s with nobody defending it, so a player always has
    /// time to engage more than one attacker.
    /// D-43: in the two default scenarios where the player is never hit, the enemies
    /// do engage: they go for the guard station and the freighter.
    #[test]
    fn default_scenarios_engage_the_players_friends() {
        let content = content("cadet");
        for sc in ["rocket-vs-saucer", "black-comet-ambush"] {
            let r = run(&content, sc, None, 60.0, SoakPilot::Ai, None).unwrap();
            assert!(r.friends_hit > 0, "{sc}: {}", r.summary());
        }
    }

    #[test]
    fn at_cadet_an_undefended_station_holds_for_150_seconds() {
        let (r, result) = run_mission(
            &content("cadet"),
            "defend_station",
            None,
            150.0,
            SoakPilot::Idle,
            None,
            None,
            0,
            &Situation::default(),
        )
        .unwrap();
        assert_eq!(result, None, "still running at 150 s, not {result:?} ({})", r.summary());
    }

    /// And so does a new campaign's base, which has a single gun of its own.
    #[test]
    fn at_cadet_a_new_base_with_one_gun_holds_too() {
        let content = content("cadet");
        let def = content.rules.strategy.as_ref().unwrap();
        let base = crate::campaign::Campaign::new(def, 0, 1).ship_in_battle(def, 0);
        let m = content.rules.missions.iter().find(|m| m.id == "defend_station").unwrap();
        let m = m.with_ships(base.as_ref(), &[], None).unwrap();
        for seed in 1..4 {
            let (r, result) = run_def(&content, &m, None, 150.0, SoakPilot::Idle, Some(seed), None, 0).unwrap();
            println!("seed {seed}: {}", r.summary());
            assert_eq!(result, None, "still running at 150 s, not {result:?} ({})", r.summary());
        }
    }

    /// The default campaign's Tier 2 example: the scripted saucer ace taunts once, and
    /// turns furious (its `fury` state, with its own radio line) once badly hurt.
    #[test]
    fn the_default_campaigns_scripted_ace_taunts_and_turns_furious() {
        let content = content("captain");
        let sc = content.scenario("duel-saucer-ace").unwrap();
        let rules = Arc::new(content.rules.clone());
        let (mut w, player) =
            World::from_scenario(sc, rules.clone(), Arc::new(collision_shapes(&content)), rules.ship_id("comet"))
                .unwrap();
        let ace = w.live_ids().into_iter().find(|&id| id != player).unwrap();
        let mut radio = Vec::new();
        let mut step = |w: &mut World, secs: f32| {
            for _ in 0..(secs / TICK) as usize {
                w.step();
                radio.extend(w.events.iter().filter_map(|e| match e {
                    SimEvent::Radio { text, .. } => Some(text.clone()),
                    _ => None,
                }));
            }
        };
        step(&mut w, 2.0);
        let state = |w: &World| match &w.get(ace).unwrap().pilot {
            Pilot::Ai(st) => st.state,
            _ => usize::MAX,
        };
        let def = rules.behaviour(rules.behaviour_id("saucer_ace").unwrap());
        assert_eq!(def.states[state(&w)].name, "duel");
        let hull = w.rules.ship(w.get(ace).unwrap().class).hull;
        w.get_mut(ace).unwrap().hull = 0.4 * hull;
        step(&mut w, 1.0);
        assert_eq!(def.states[state(&w)].name, "fury");
        assert_eq!(radio.len(), 2, "{radio:?}");
        assert!(radio[0].starts_with("Ace: You fly") && radio[1].starts_with("Ace: Enough"), "{radio:?}");
    }

    /// A mission of the default campaign under way, the player's craft out of harm's way.
    fn started(def: &crate::content::mission::MissionDef, c: &Content) -> (World, crate::mission::MissionRun) {
        let shapes = Arc::new(collision_shapes(c));
        let (mut w, run) = crate::mission::MissionRun::start(def, Arc::new(c.rules.clone()), shapes, None).unwrap();
        w.harmless.clear();
        (w, run)
    }

    fn mission<'a>(c: &'a Content, id: &str) -> &'a crate::content::mission::MissionDef {
        c.rules.missions.iter().find(|m| m.id == id).unwrap()
    }

    /// Runs until the mission ends or `seconds` have passed; `each` acts on every tick.
    fn play(
        w: &mut World,
        run: &mut crate::mission::MissionRun,
        seconds: f32,
        mut each: impl FnMut(&mut World, &crate::mission::MissionRun),
    ) {
        for _ in 0..(seconds / TICK) as usize {
            each(w, run);
            w.step();
            run.update(w);
            if run.debrief.is_some() {
                break;
            }
        }
    }

    fn role(run: &crate::mission::MissionRun, name: &str) -> usize {
        run.def.roles.iter().position(|r| r.name == name).unwrap()
    }

    /// A raid on a building site used to stay open for good once a beaten raider could no longer
    /// leave: it ran from the fight with a dead hyperdrive, for ever. Now it gives up.
    #[test]
    fn a_raid_ends_when_the_raiders_can_neither_fight_nor_leave() {
        use crate::content::equipment::SystemKind;
        let c = content("captain");
        for guns_gone in [false, true] {
            let (mut w, mut run) = started(mission(&c, "construction_defence"), &c);
            let raiders = role(&run, "raiders");
            let mut said = Vec::new();
            for _ in 0..(180.0 / TICK) as usize {
                w.get_mut(run.player).unwrap().hull = 1e6;
                let late = w.time > 100.0;
                for id in run.roles[raiders].members.clone().into_iter().filter(|_| late) {
                    // (One may have flown into the site by now.)
                    let Some(full) = w.get(id).map(|s| w.rules.ship(s.class).hull) else { continue };
                    let Some(s) = w.get_mut(id) else { continue };
                    if guns_gone {
                        s.beam_hp.iter_mut().for_each(|h| *h = 0.0);
                        s.missiles.iter_mut().for_each(|(_, n)| *n = 0);
                    } else {
                        s.hull = full * 0.05; // badly hurt, every kind of raider runs
                        let (k, _) = s.system(SystemKind::Hyperdrive).unwrap();
                        s.systems[k].set_hp(0.0);
                    }
                }
                w.step();
                said.extend(run.update(&mut w));
                if run.debrief.is_some() {
                    break;
                }
            }
            assert_eq!(run.debrief.as_ref().map(|d| d.result.as_str()), Some("win"), "guns gone: {guns_gone}");
            assert!(said.iter().any(|l| l.contains("gives up")), "{said:?}");
            assert_eq!(run.enemies_left(&w), 0);
            // (As many as somebody can fetch: the recovery team's one, without a tractor beam.)
            assert_eq!(run.prizes(&w).len(), 1, "one is taken, the rest drift away");
        }
    }

    #[test]
    fn the_finale_leads_through_the_gate_to_the_engine() {
        let c = content("cadet");
        let (mut w, mut run) = started(mission(&c, "eclipse_assault"), &c);
        let (pickets, engine) = (role(&run, "pickets"), role(&run, "engine"));
        play(&mut w, &mut run, 5.0, |_, _| {});
        assert!(!run.jumped && !run.roles[engine].arrived, "first the pickets");
        // The pickets fall; the player's hyperdrive then leads on instead of away.
        play(&mut w, &mut run, 60.0, |w, run| {
            w.get_mut(run.player).unwrap().hull = 1e6;
            for id in run.roles[pickets].members.clone() {
                crate::sim::combat::apply_damage(w, id, 1e6, glam::Vec3::ZERO);
            }
            second_part(w, run);
        });
        assert!(run.jumped && run.roles[engine].arrived && run.debrief.is_none());
        play(&mut w, &mut run, 60.0, |w, run| {
            w.get_mut(run.player).unwrap().hull = 1e6;
            for id in run.roles[engine].members.clone() {
                crate::sim::combat::apply_damage(w, id, 1e6, glam::Vec3::ZERO);
            }
        });
        assert_eq!(run.debrief.as_ref().map(|d| d.result.as_str()), Some("win"));
    }

    #[test]
    fn a_rescue_goes_in_when_the_guns_are_silent_and_gets_everyone_out() {
        let c = content("cadet");
        for id in ["rescue_station", "rescue_prison_ship", "rescue_fort"] {
            let (mut w, mut run) = started(mission(&c, id), &c);
            let (guards, transport) = (role(&run, "guards"), role(&run, "transport"));
            // The guards are gone from the start; the guns fall after ten seconds.
            play(&mut w, &mut run, 400.0, |w, run| {
                let player = run.player;
                w.get_mut(player).unwrap().hull = 1e6;
                for g in run.roles[guards].members.clone() {
                    crate::sim::combat::apply_damage(w, g, 1e6, glam::Vec3::ZERO);
                }
                if w.time > 10.0 {
                    // (Not the shield pod: what strikes that passes on to the station.)
                    for (_, m) in run.roles[0].mounts.clone() {
                        if w.get(m).is_some_and(|s| crate::sim::tactics::armed(w, s)) {
                            crate::sim::combat::apply_damage(w, m, 2000.0, glam::Vec3::ZERO);
                        }
                    }
                }
            });
            assert!(run.roles[transport].arrived, "{id}: it comes at once when the first guard falls");
            let d = run.debrief.unwrap_or_else(|| panic!("{id}: still going after 400 s: {}", w.time));
            assert_eq!(d.result, "win", "{id} after {} s", d.seconds);
        }
    }

    #[test]
    fn boarders_loot_a_colony_ship_and_grapplers_take_its_people() {
        let c = content("cadet");
        let idle = |id: &str, seconds: f32| {
            let (mut w, mut run) = started(mission(&c, id), &c);
            play(&mut w, &mut run, seconds, |w, run| w.get_mut(run.player).unwrap().hull = 1e6);
            run
        };
        let run = idle("colony_ship_boarders", 400.0);
        assert_eq!(run.debrief.map(|d| d.result), Some("lose".into()), "nobody stopped them");
        let run = idle("colony_ship_defence", 1210.0);
        let d = run.debrief.expect("the timer ends it");
        assert!(d.prisoners > 0, "{d:?}");
    }

    /// A pilot who stays on the capsule and leads it a little brings it down: it never leaves.
    #[test]
    fn a_players_guns_destroy_the_visitors_capsule_and_win() {
        let c = content("cadet");
        let (mut w, mut run) = started(mission(&c, "visitor_probe"), &c);
        let (capsule, cubes) = (role(&run, "capsule"), role(&run, "cubes"));
        play(&mut w, &mut run, 90.0, |w, run| {
            for id in run.roles[cubes].members.clone() {
                crate::sim::combat::apply_damage(w, id, 1e6, glam::Vec3::ZERO);
            }
            let Some(s) = run.roles[capsule].members.first().and_then(|id| w.get(*id)) else { return };
            let (at, course) = (s.position, s.velocity);
            let me = w.get_mut(run.player).unwrap();
            me.hull = 1e6;
            me.velocity = course;
            (me.position, me.rotation) = (at + glam::Vec3::Z * 300.0, glam::Quat::IDENTITY);
            me.controls.fire_beams = true;
        });
        assert_eq!(run.debrief.map(|d| d.result), Some("win".into()));
    }

    /// A convoy's battle has the way in, where the squadron starts at speed, and the way out,
    /// where the clippers are going; they leave there and nowhere else.
    #[test]
    fn a_convoy_travels_from_one_jump_point_to_the_other() {
        let c = content("cadet");
        let (mut w, mut run) = started(mission(&c, "convoy_ambush"), &c);
        let clippers = role(&run, "clippers");
        assert_eq!(w.jump_points.len(), 3, "in, out, and the enemy's: {:?}", w.jump_points);
        let start = run.def.player_position;
        assert_eq!(w.jump_points.iter().filter(|j| j.at.distance(start) > 15_000.0).count(), 1);
        assert!(w.may_jump(run.player), "it starts in the jump point");
        assert!(w.get(run.player).unwrap().velocity.length() > 200.0, "and comes out of it");
        let out = w.jump_points.iter().map(|j| j.at).max_by(|a, b| a.length().total_cmp(&b.length())).unwrap();
        let mut last = glam::Vec3::ZERO;
        play(&mut w, &mut run, 900.0, |w, run| {
            // Nobody else is there to stop them.
            for (k, r) in run.roles.iter().enumerate().filter(|(k, _)| *k != clippers) {
                let _ = k;
                for id in r.members.clone() {
                    crate::sim::combat::apply_damage(w, id, 1e6, glam::Vec3::ZERO);
                }
            }
            if let Some(s) = run.roles[clippers].members.iter().find_map(|id| w.get(*id)) {
                last = s.position;
            }
        });
        assert!(w.ships[run.roles[clippers].members[0].index as usize].departed, "{last} of {out}");
        assert!(last.distance(out) < 900.0, "{last} of {out}");
    }

    #[test]
    fn an_ambushed_squadron_is_away_from_its_jump_point() {
        let c = content("cadet");
        let (w, run) = started(mission(&c, "pocket_ambush"), &c);
        assert_eq!(w.jump_points.len(), 1);
        assert!(!w.may_jump(run.player));
        assert!(w.get(run.player).unwrap().velocity.length() < 1.0);
    }

    /// The visitors' craft: triangles and wedges turn to leave at half their shields, shooting
    /// on their way; spheres and cubes stay, and none of those is left to be taken.
    #[test]
    fn visitors_slide_about_and_only_the_big_ones_leave() {
        let c = content("cadet");
        for (class, leaves) in
            [("visitor_triangle", true), ("visitor_wedge", true), ("visitor_sphere", false), ("visitor_drone", false)]
        {
            let mut w = World::new(Arc::new(c.rules.clone()), Arc::new(collision_shapes(&c)), 3);
            let (me, it) = (w.rules.ship_id("comet").unwrap(), w.rules.ship_id(class).unwrap());
            let mine = w.rules.ship(me).faction;
            let theirs = w.rules.ship(it).faction;
            let me = w.spawn(me, mine, "me", glam::Vec3::ZERO, glam::Quat::IDENTITY, Pilot::External);
            let ai = crate::sim::ai::AiState::new(crate::sim::ai::Behaviour::Enemy, None, glam::Vec3::ZERO);
            let at = glam::Vec3::new(0.0, 0.0, -900.0);
            let it = w.spawn(it, theirs, "it", at, glam::Quat::from_rotation_y(3.1), Pilot::Ai(ai));
            let (mut aside, mut fired) = (0.0f32, false);
            let mut run = |w: &mut World, secs: f32| {
                for _ in 0..(secs / TICK) as usize {
                    w.get_mut(me).unwrap().hull = 1e6;
                    w.step();
                    fired |= w.bolts.iter().any(|b| b.owner == it);
                    let Some(s) = w.get(it) else { return };
                    let along = s.forward() * s.velocity.dot(s.forward());
                    aside = aside.max((s.velocity - along).length());
                }
            };
            run(&mut w, 20.0);
            let s = w.get_mut(it).unwrap_or_else(|| panic!("{class} left unhurt"));
            (s.shield_fore, s.shield_aft) = (s.shield_fore * 0.2, s.shield_aft * 0.2);
            run(&mut w, 40.0);
            assert!(aside > 60.0 && fired, "{class}: {aside} m/s sideways, fired: {fired}");
            assert_eq!(w.ships[it.index as usize].departed, leaves, "{class}");
            assert_eq!(w.rules.ship(w.ships[it.index as usize].class).capturable, leaves, "{class}");
        }
    }

    #[test]
    fn a_campaigns_ship_fights_with_its_own_fit_and_its_losses_come_back() {
        use crate::content::mission::ShipInBattle;
        let c = content("cadet");
        let ship = |base, name: &str, class: &str, modules: &[(&str, &str, usize)]| ShipInBattle {
            faction: None,
            as_built: false,
            base,
            name: name.into(),
            class: class.into(),
            modules: modules.iter().map(|(s, m, k)| (s.to_string(), m.to_string(), *k)).collect(),
            hull: 0.5,
        };
        let hit = ship(3, "Aurora", "carrier", &[("mount1", "guard_radar", 2), ("mount2", "naval_turret", 5)]);
        let escort = ship(4, "Kestrel", "frigate", &[("mount1", "naval_turret", 0)]);
        let def = mission(&c, "defend_capital").with_ships(Some(&hit), std::slice::from_ref(&escort), None).unwrap();
        let (mut w, mut run) = started(&def, &c);
        let aurora = run.roles[role(&run, "ship")].clone();
        let (id, radar) = aurora.mounts[0];
        assert_eq!(aurora.mounts.len(), 2, "what it was fitted with, not its class's list");
        assert_eq!(w.get(id).unwrap().name, "Aurora");
        assert!((w.get(id).unwrap().hull / w.rules.ship(w.get(id).unwrap().class).hull - 0.5).abs() < 0.01);
        // The enemy goes for the modules, the armed one first.
        let raider = run.roles[role(&run, "raiders")].members[0];
        assert_eq!(crate::sim::tactics::part_of(&w, raider, id), aurora.mounts[1].1);
        crate::sim::combat::apply_damage(&mut w, radar, 1e6, glam::Vec3::ZERO);
        let raiders: Vec<_> = ["raiders", "robots"].iter().map(|r| role(&run, r)).collect();
        play(&mut w, &mut run, 200.0, |w, run| {
            for r in &raiders {
                for m in run.roles[*r].members.clone() {
                    crate::sim::combat::apply_damage(w, m, 1e6, glam::Vec3::ZERO);
                }
            }
        });
        let d = run.debrief.expect("nobody is left to attack");
        assert_eq!(d.result, "win");
        let of = |b: usize| d.ships.iter().find(|s| s.base == b).unwrap();
        assert_eq!((of(3).lost, of(3).wrecked.clone()), (false, vec![2]), "the radar, by its place in the base");
        assert_eq!((of(4).lost, of(4).wrecked.is_empty()), (false, true));
    }

    /// A mission of the default campaign, with nobody at the player's stick.
    pub(super) fn battle(c: &Content, id: &str) -> (World, crate::mission::MissionRun) {
        let def = c.rules.missions.iter().find(|m| m.id == id).unwrap();
        let shapes = Arc::new(collision_shapes(c));
        let (mut w, run) = crate::mission::MissionRun::start(def, Arc::new(c.rules.clone()), shapes, None).unwrap();
        let player = run.player;
        drive(&mut w, player, SoakPilot::Passive);
        (w, run)
    }

    pub(super) fn break_engine(s: &mut crate::sim::Ship) {
        let (k, _) = s.system(crate::content::equipment::SystemKind::Engines).unwrap();
        s.systems[k].hp = 0.0;
    }

    /// Who runs into whom in the first seconds of a mission, flown straight on at `throttle` with
    /// `wing` craft: the time, and the two ships.
    fn early_collisions(c: &Content, id: &str, wing: usize, throttle: f32, seconds: f32) -> Vec<(f32, String, String)> {
        let def = c.rules.missions.iter().find(|m| m.id == id).unwrap();
        let mates: Vec<_> = (0..wing).map(|k| ("comet".to_string(), format!("Wing {}", k + 1))).collect();
        let shapes = Arc::new(collision_shapes(c));
        let rules = Arc::new(c.rules.clone());
        let own = rules.ship_id("comet");
        let def = def.pick(1).with_squadron(&mates, c.rules.flight.squadron_spacing);
        let (mut w, mut run) = crate::mission::MissionRun::start(&def, rules, shapes, own).unwrap();
        let mut found = Vec::new();
        for _ in 0..(seconds / TICK) as usize {
            let straight = crate::sim::Controls { throttle_set: Some(throttle), ..Default::default() };
            w.ships[run.player.index as usize].controls = straight;
            w.step();
            for e in &w.events {
                if let SimEvent::Collision { ship, position } = e {
                    // (The event names one of the two; the other is the nearest besides.)
                    let near = |s: &&crate::sim::Ship| s.alive && !std::ptr::eq(*s, &w.ships[ship.index as usize]);
                    let far = |s: &crate::sim::Ship| s.position.distance(*position);
                    let other = w.ships.iter().filter(near).min_by(|a, b| far(a).total_cmp(&far(b)));
                    let one = w.ships[ship.index as usize].name.clone();
                    found.push((w.time as f32, one, other.map_or(String::new(), |s| s.name.clone())));
                }
            }
            run.update(&mut w);
        }
        found
    }

    /// The squadron starts side by side, facing ahead, with room between: nobody touches anybody
    /// in the first seconds of any mission, whether the player's throttle is open or shut.
    #[test]
    fn a_squadron_does_not_collide_at_the_start() {
        let c = content("cadet");
        for m in &c.rules.missions {
            for (throttle, wing) in [(0.0, 2), (1.0, 3)] {
                let hits = early_collisions(&c, &m.id, wing, throttle, 4.0);
                assert!(hits.is_empty(), "{} at throttle {throttle}: {hits:?}", m.id);
            }
        }
    }

    /// The humming ring: the first research ship hurt brings saucers in three waves, the second
    /// two frigates, the third a carrier. The victory comes only with all three out of action,
    /// and is not yet the end.
    #[test]
    fn each_research_ship_hurt_calls_stronger_help() {
        let c = content("cadet");
        let (mut w, mut run) = battle(&c, "strange_ring");
        // The player and the wing look on, and nobody can hurt them.
        let kill = |w: &mut World, id| {
            if let Some(s) = w.get_mut(id) {
                (s.hull, s.alive) = (0.0, false);
            }
        };
        let hurt = |w: &mut World, id, share: f32| {
            let whole = w.rules.ship(w.get(id).unwrap().class).hull;
            w.get_mut(id).unwrap().hull = whole * share;
        };
        let fly = |w: &mut World, run: &mut crate::mission::MissionRun, seconds: f32| {
            for _ in 0..(seconds / TICK) as usize {
                hold_fire(w);
                w.step();
                run.update(w);
            }
        };
        // (Rockets are not held back: the player's craft has to stand them.)
        w.get_mut(run.player).unwrap().hull = 1e9;
        let scholars = members(&run, "scholars");
        assert_eq!(scholars.len(), 3);
        let count = |run: &crate::mission::MissionRun, r: &str| members(run, r).len();
        let came = |run: &crate::mission::MissionRun| ["saucers", "frigates", "carrier"].map(|r| count(run, r));
        hurt(&mut w, scholars[0], 0.95);
        fly(&mut w, &mut run, 20.0);
        assert_eq!(came(&run), [0, 0, 0], "a scratch is nothing to call for");
        hurt(&mut w, scholars[0], 0.85);
        fly(&mut w, &mut run, 20.0);
        assert_eq!(came(&run), [2, 0, 0]);
        // Destroyed after it was hurt, it is still one, not two.
        kill(&mut w, scholars[0]);
        fly(&mut w, &mut run, 30.0);
        assert_eq!(came(&run), [2, 0, 0]);
        // Three waves, and no fourth.
        for wave in [4, 6, 6] {
            for m in members(&run, "saucers") {
                kill(&mut w, m);
            }
            fly(&mut w, &mut run, 40.0);
            assert_eq!(count(&run, "saucers"), wave);
        }
        hurt(&mut w, scholars[1], 0.85);
        fly(&mut w, &mut run, 30.0);
        assert_eq!((came(&run), run.secured), ([6, 2, 0], false));
        hurt(&mut w, scholars[2], 0.85);
        fly(&mut w, &mut run, 30.0);
        assert_eq!((came(&run), run.secured), ([6, 2, 1], false), "all have come, and two still work");
        kill(&mut w, scholars[1]);
        kill(&mut w, scholars[2]);
        fly(&mut w, &mut run, 0.5);
        // The carrier has brought one more, which stays near her.
        let last = members(&run, "professor");
        assert_eq!((last.len(), run.secured), (1, false), "the last one is still at work");
        let at = |w: &World, m| w.get(m).unwrap().position;
        let far = at(&w, last[0]).distance(at(&w, members(&run, "carrier")[0]));
        assert!((200.0..3000.0).contains(&far), "{far} m from the carrier");
        kill(&mut w, last[0]);
        fly(&mut w, &mut run, 0.5);
        assert!(run.secured && w.jump_free.is_none(), "won, and out by a jump point only");
        assert!(run.debrief.is_none(), "the carrier is still there");
        for r in ["carrier", "frigates"] {
            for m in members(&run, r) {
                kill(&mut w, m);
            }
        }
        fly(&mut w, &mut run, 2.0);
        assert_eq!(run.debrief.as_ref().map(|d| d.result.as_str()), Some("win"));
    }

    /// All three research ships hurt in the same moment: the help still comes one after the other.
    #[test]
    fn the_rings_help_keeps_its_order() {
        let c = content("ranger");
        let (mut w, mut run) = battle(&c, "strange_ring");
        for m in members(&run, "scholars") {
            w.get_mut(m).unwrap().hull *= 0.5;
        }
        let mut when = [None; 3];
        for _ in 0..(60.0 / TICK) as usize {
            hold_fire(&mut w);
            w.get_mut(run.player).unwrap().hull = 1e9;
            w.step();
            run.update(&mut w);
            for (k, r) in ["saucers", "frigates", "carrier"].iter().enumerate() {
                if when[k].is_none() && !members(&run, r).is_empty() {
                    when[k] = Some(w.time);
                }
            }
        }
        let [a, b, c] = when.map(|t| t.expect("all three come"));
        assert!(b - a > 8.0 && c - b > 8.0, "{a} {b} {c}");
    }

    /// Every research ship has robots beside it, which stay with it.
    #[test]
    fn every_research_ship_has_its_own_escort() {
        for (level, each) in [("cadet", 1), ("ranger", 2)] {
            let c = content(level);
            let (mut w, mut run) = battle(&c, "strange_ring");
            let near = |w: &World, run: &crate::mission::MissionRun, reach: f32| -> Vec<usize> {
                let at = |m: &crate::sim::ShipId| w.get(*m).unwrap().position;
                let robots = members(run, "escorts");
                let by = |s: &crate::sim::ShipId| robots.iter().filter(|r| at(r).distance(at(s)) < reach).count();
                members(run, "scholars").iter().map(by).collect()
            };
            assert_eq!(near(&w, &run, 500.0), vec![each; 3], "{level}");
            // (The player stays away, so that nobody has anybody to meet.)
            for _ in 0..(20.0 / TICK) as usize {
                hold_fire(&mut w);
                let me = w.get_mut(run.player).unwrap();
                (me.hull, me.position) = (1e9, glam::Vec3::Z * 6000.0);
                w.step();
                run.update(&mut w);
            }
            assert_eq!(near(&w, &run, 1500.0), vec![each; 3], "{level}: after 20 s");
        }
    }

    /// Over a planet nobody who flies on wings stops in the air: attacking a battery on the ground
    /// they keep flying, do not crash, and hit it.
    #[test]
    fn wingmen_attack_ground_batteries_in_passes() {
        let c = content("cadet");
        let rules = Arc::new(c.rules.clone());
        let def = rules.missions.iter().find(|m| m.id == "derelict").unwrap();
        let mates: Vec<_> = (1..=2).map(|k| ("comet".to_string(), format!("Wing {k}"))).collect();
        let shapes = Arc::new(collision_shapes(&c));
        let (mut w, mut run) =
            crate::mission::MissionRun::start(&def.with_squadron(&mates, 220.0), rules.clone(), shapes, None).unwrap();
        let wing: Vec<_> = (0..2).map(|k| members(&run, &crate::content::mission::squadron_role(k))[0]).collect();
        let lead = SoakPilot::Lead.flies_as().unwrap();
        w.get_mut(run.player).unwrap().pilot = Pilot::Ai(ai::AiState::new(lead, None, glam::Vec3::ZERO));
        let (mut slow, mut crashes, mut hits, mut at_generators, mut at_wreck) = (0, 0, 0, 0, 0);
        for k in 0..(90.0 / TICK) as usize {
            // (Only the flying is under test: nothing brings them down but the ground.)
            for id in wing.iter().chain([&run.player]) {
                w.get_mut(*id).unwrap().hull = 1e6;
            }
            w.step();
            run.update(&mut w);
            for e in &w.events {
                match e {
                    SimEvent::Collision { ship, .. } if wing.contains(ship) => crashes += 1,
                    SimEvent::Hit { ship, .. } if members(&run, "flak").contains(ship) => hits += 1,
                    SimEvent::Hit { ship, .. } if members(&run, "generators").contains(ship) => at_generators += 1,
                    _ => {}
                }
            }
            let wreck = |m: &&crate::sim::ShipId| {
                w.get(**m).unwrap().target.is_some_and(|t| w.get(t).is_some_and(|t| t.scenery))
            };
            at_wreck += wing.iter().filter(wreck).count();
            let hangs = |m: &&crate::sim::ShipId| w.get(**m).unwrap().velocity.length() < 80.0;
            slow += if k > 600 { wing.iter().filter(hangs).count() } else { 0 };
        }
        assert_eq!(at_wreck, 0, "it is what they came for");
        assert_eq!(crashes, 0, "into the ground");
        assert!(slow < 2 * 80 * 60 / 20, "hanging in the air for {} s", slow / 60);
        assert!(at_generators > 5, "{at_generators} hits on the generators, {hits} on the batteries");
    }

    /// Batteries on the ground shoot at what flies over them: the rule that makes pilots pull up
    /// near the ground does not hold for them.
    #[test]
    fn batteries_on_the_ground_shoot() {
        let c = content("cadet");
        let (mut w, mut run) = battle(&c, "derelict");
        let batteries = members(&run, "flak");
        let place = w.get(batteries[0]).unwrap().position + glam::Vec3::Y * 1500.0;
        let mut bolts = 0;
        for _ in 0..(20.0 / TICK) as usize {
            let s = w.get_mut(run.player).unwrap();
            (s.hull, s.position, s.velocity) = (1e6, place, glam::Vec3::NEG_Z * 150.0);
            w.step();
            run.update(&mut w);
            bolts += w.bolts.iter().filter(|b| batteries.contains(&b.owner) && b.age < 1.5 * TICK).count();
        }
        assert!(bolts > 5, "{bolts} shots in 20 s");
        assert!(run.objects_placed().iter().any(|o| w.get(*o).is_some_and(|s| s.scenery)), "the derelict lies there");
    }

    /// Every battery has its own generator near it; with that destroyed it shoots no more, and with
    /// all of them gone the battle is won.
    #[test]
    fn a_battery_without_its_generator_is_dead() {
        let c = content("cadet");
        let (mut w, mut run) = battle(&c, "ground_strike");
        let (guns, houses) = (members(&run, "flak"), members(&run, "generators"));
        assert_eq!((guns.len(), houses.len()), (3, 3));
        let tick = |w: &mut World, run: &mut crate::mission::MissionRun, n: usize| {
            for _ in 0..n {
                w.get_mut(run.player).unwrap().hull = 1e6;
                w.step();
                run.update(w);
            }
        };
        for (g, h) in guns.iter().zip(&houses) {
            let gap = w.get(*g).unwrap().position - w.get(*h).unwrap().position;
            assert!((glam::Vec2::new(gap.x, gap.z).length() - 150.0).abs() < 5.0, "beside it: {gap}");
        }
        w.get_mut(houses[0]).unwrap().alive = false;
        tick(&mut w, &mut run, 3);
        let dead = |w: &World| guns.iter().map(|g| w.get(*g).unwrap().disabled).collect::<Vec<_>>();
        assert_eq!(dead(&w), [true, false, false], "its own and no other");
        assert!(run.debrief.is_none());
        for h in &houses[1..] {
            w.get_mut(*h).unwrap().alive = false;
        }
        tick(&mut w, &mut run, 60);
        assert_eq!(dead(&w), [true; 3]);
        assert_eq!(run.debrief.as_ref().map(|d| d.result.as_str()), Some("win"));
    }

    /// Three batteries have the player in their sights, and the saucers attack all the same: guns
    /// that cannot move take nobody's place (`flight.attackers: {guns: no}`).
    #[test]
    fn saucers_attack_a_lone_player_over_the_batteries() {
        let c = content("cadet");
        let (mut w, mut run) = battle(&c, "derelict");
        let me = run.player;
        let batteries = members(&run, "flak");
        let place = w.get(batteries[0]).unwrap().position + glam::Vec3::Y * 1500.0;
        let mut after = 0;
        for _ in 0..(100.0 / TICK) as usize {
            let s = w.get_mut(me).unwrap();
            (s.hull, s.position, s.velocity) = (1e6, place, glam::Vec3::NEG_Z * 150.0);
            for b in &batteries {
                w.get_mut(*b).unwrap().hull = 1e6;
            }
            w.step();
            run.update(&mut w);
            after +=
                members(&run, "escort").iter().filter(|m| w.get(**m).is_some_and(|s| s.target == Some(me))).count();
        }
        assert!(batteries.iter().any(|b| w.get(*b).unwrap().target == Some(me)), "the batteries are on it");
        assert!(after > 10 * 60, "after the player for {} s only", after / 60);
    }

    /// The dreadnought turns to whoever it fights, and shoots at nobody its guns do not reach: a
    /// craft that lies still behind it is hit after a while, and no shot goes the other way.
    #[test]
    fn a_dreadnought_comes_round_to_its_target() {
        let c = content("cadet");
        let rules = Arc::new(c.rules.clone());
        let mut w = World::new(rules.clone(), Arc::new(collision_shapes(&c)), 5);
        let (big, small) = (rules.ship_id("dreadnought").unwrap(), rules.ship_id("comet").unwrap());
        let (them, us) = (rules.ship(big).faction, rules.ship(small).faction);
        // Its stern towards the comet: that is where its guns cannot turn.
        let foe = ai::AiState::new(ai::Behaviour::Enemy, None, glam::Vec3::ZERO);
        let d = w.spawn(big, them, "d", glam::Vec3::ZERO, glam::Quat::IDENTITY, Pilot::Ai(foe));
        let at = glam::Vec3::Z * 2000.0;
        let me = w.spawn(small, us, "me", at, glam::Quat::IDENTITY, Pilot::External);
        let (mut hits, mut wild) = (0, 0);
        for _ in 0..(90.0 / TICK) as usize {
            (w.get_mut(me).unwrap().hull, w.get_mut(me).unwrap().position) = (1e6, at);
            w.step();
            for b in w.bolts.iter().filter(|b| b.owner == d && b.age < 1.5 * TICK) {
                wild += usize::from(b.velocity.normalize().dot((at - b.position).normalize()) < 0.9);
            }
            hits += w.events.iter().filter(|e| matches!(e, SimEvent::Hit { ship, .. } if *ship == me)).count();
        }
        assert_eq!(wild, 0, "shots into empty space");
        assert!(hits > 0, "it never hits");
    }

    /// The saucers that come to the ring go for the player, wingmen or no wingmen; and the research
    /// ships are so far apart that nobody shoots at two of them from one place.
    #[test]
    fn the_rings_saucers_go_for_the_player() {
        for level in ["cadet", "ranger"] {
            let c = content(level);
            let rules = Arc::new(c.rules.clone());
            let def = rules.missions.iter().find(|m| m.id == "strange_ring").unwrap();
            let mates: Vec<_> = (1..=2).map(|k| ("comet".to_string(), format!("Wing {k}"))).collect();
            let (def, shapes) = (def.with_squadron(&mates, 220.0), Arc::new(collision_shapes(&c)));
            let (mut w, mut run) = crate::mission::MissionRun::start(&def, rules.clone(), shapes, None).unwrap();
            let me = run.player;
            let at = |w: &World, m: crate::sim::ShipId| w.get(m).unwrap().position;
            let ring = at(&w, members(&run, "ring")[0]);
            let ships = members(&run, "scholars");
            for (a, b) in [(0, 1), (1, 2), (0, 2)] {
                assert!(at(&w, ships[a]).distance(at(&w, ships[b])) > 2200.0, "{level}: {a} and {b}");
            }
            w.get_mut(ships[0]).unwrap().alive = false;
            let (mut after, mut others, mut hits) = (0, 0, 0);
            for k in 0..(80.0 / TICK) as usize {
                // A slow round of the ring.
                let turn = k as f32 * TICK * 0.08;
                let s = w.get_mut(me).unwrap();
                s.hull = 1e6;
                s.position = ring + glam::Vec3::new(turn.cos(), 0.1, turn.sin()) * 1300.0;
                s.velocity = glam::Vec3::new(-turn.sin(), 0.0, turn.cos()) * 104.0;
                w.step();
                run.update(&mut w);
                let saucers = members(&run, "saucers");
                let targets = saucers.iter().filter_map(|m| w.get(*m).and_then(|s| s.target));
                targets.for_each(|t| if t == me { after += 1 } else { others += 1 });
                hits += w.bolts.iter().filter(|b| saucers.contains(&b.owner) && b.age < 1.5 * TICK).count();
            }
            assert!(
                after > 60 * 60 && others < after / 10,
                "{level}: {after} ticks after the player, {others} after others"
            );
            assert!(hits > 5, "{level}: {hits} shots");
        }
    }

    /// The Engine's shipment has three robots with it, and a minute after its first saucers are
    /// beaten the second ones come, near enough to the orb to matter.
    #[test]
    fn the_engine_shipment_gets_more_saucers_a_minute_after_the_first_are_beaten() {
        for level in ["cadet", "ranger"] {
            let c = content(level);
            let (mut w, mut run) = battle(&c, "engine_shipment");
            assert_eq!(members(&run, "robots").len(), 3, "{level}");
            let (mut beaten, mut came) = (None, None);
            for k in 0..(100.0 / TICK) as usize {
                w.get_mut(run.player).unwrap().hull = 1e6;
                if k as f32 * TICK > 10.0 && beaten.is_none() {
                    members(&run, "guards").into_iter().for_each(|m| w.get_mut(m).unwrap().alive = false);
                    beaten = Some(w.time);
                }
                w.step();
                run.update(&mut w);
                if let (None, Some(first)) = (came, members(&run, "relief").first()) {
                    came = Some(w.time);
                    let at = |m| w.get(m).unwrap().position;
                    let far = at(*first).distance(at(members(&run, "haulers")[0]));
                    assert!(far < 4000.0, "{level}: {far} m from the orb");
                }
            }
            let wait = came.expect("they come") - beaten.unwrap();
            assert!((59.0..63.0).contains(&wait), "{level}: after {wait} s");
        }
    }

    /// From the third research ship lost until the battle is over the hyperdrive works in a jump
    /// point and nowhere else, whether anybody is left to fight at the moment or not.
    #[test]
    fn the_humming_ring_is_left_by_a_jump_point_only() {
        let c = content("cadet");
        let (mut w, mut run) = battle(&c, "strange_ring");
        let me = run.player;
        let free = w.get(members(&run, "ring")[0]).unwrap().position + glam::Vec3::Y * 1500.0;
        assert!(w.jump_point_at(free).is_none());
        for m in members(&run, "scholars") {
            w.get_mut(m).unwrap().alive = false;
        }
        for k in 0..(90.0 / TICK) as usize {
            // (Every enemy craft gone at once, each time some come: the emptiest it can be.)
            for name in ["sentinels", "escorts", "saucers", "frigates", "carrier", "professor"] {
                for m in members(&run, name) {
                    if let Some(s) = w.get_mut(m) {
                        s.alive = false;
                    }
                }
            }
            let s = w.get_mut(me).unwrap();
            (s.hull, s.position, s.velocity) = (1e6, free, glam::Vec3::ZERO);
            s.controls.requests.hyperspace = k % 60 == 0;
            w.step();
            run.update(&mut w);
            assert!(!w.may_jump(me), "after {:.1} s", k as f32 * TICK);
            assert!(w.get(me).is_some_and(|s| s.hyperspace.is_none()), "after {:.1} s", k as f32 * TICK);
        }
        let gate = w.jump_points[0].at;
        w.get_mut(me).unwrap().position = gate;
        assert!(w.may_jump(me), "in a jump point it works");
    }

    /// The humming ring lies in the middle of a ball of laser mines, and its scholars work among
    /// them. The mines shoot at the Guard, never at their own, and one of them alone is no danger.
    #[test]
    fn laser_mines_guard_the_humming_ring_on_every_side() {
        for (level, count) in [("cadet", 36 + 3 * 6), ("ranger", 42 + 3 * 8)] {
            let c = content(level);
            let (mut w, run) = battle(&c, "strange_ring");
            let ring = w.get(members(&run, "ring")[0]).unwrap().position;
            let mines: Vec<_> = w
                .live_ids()
                .into_iter()
                .filter(|m| w.rules.ship(w.get(*m).unwrap().class).id == "laser_mine")
                .collect();
            assert_eq!(mines.len(), count, "{level}");
            let from_ring: Vec<glam::Vec3> = mines.iter().map(|m| w.get(*m).unwrap().position - ring).collect();
            assert!(from_ring.iter().all(|d| d.length() < 3900.0), "the ball is centred on the ring");
            // On every side: some in each of the eight corners of space.
            for corner in 0..8 {
                let on = |d: &&glam::Vec3| {
                    usize::from(d.x > 0.0) + 2 * usize::from(d.y > 0.0) + 4 * usize::from(d.z > 0.0) == corner
                };
                assert!(from_ring.iter().any(|d| on(&d)), "{level}: none in corner {corner}");
            }
            // The scholars start inside the field, far from each other.
            let scholars: Vec<glam::Vec3> =
                members(&run, "scholars").iter().map(|s| w.get(*s).unwrap().position).collect();
            for (k, s) in scholars.iter().enumerate() {
                assert!(s.distance(ring) < 3000.0, "{level}: {s} is outside");
                assert!(scholars[..k].iter().all(|o| o.distance(*s) > 2200.0), "{level}: side by side");
            }
            if level != "cadet" {
                continue;
            }
            // Each has mines about it that reach whoever comes for it (their rays go 1.2 km).
            for s in &scholars {
                let near = mines.iter().filter(|m| w.get(**m).unwrap().position.distance(*s) < 1100.0).count();
                assert!(near >= 6, "{level}: {near} mines about the scholar at {s}");
            }
            if level != "cadet" {
                continue;
            }
            // A craft that waits beside one is shot at; the scholars are not.
            let hull: Vec<f32> = members(&run, "scholars").iter().map(|s| w.get(*s).unwrap().hull).collect();
            let robots = members(&run, "sentinels").into_iter().chain(members(&run, "escorts"));
            for m in robots.chain(members(&run, "wing")) {
                w.get_mut(m).unwrap().alive = false;
            }
            let me = run.player;
            let mut hits = 0;
            for _ in 0..(30.0 / TICK) as usize {
                let s = w.get_mut(me).unwrap();
                (s.position, s.velocity, s.hull) = (scholars[1] + glam::Vec3::Y * 300.0, glam::Vec3::ZERO, 1e6);
                w.step();
                hits += w.events.iter().filter(|e| matches!(e, SimEvent::Hit { ship, .. } if *ship == me)).count();
            }
            assert!(hits > 0, "the mines fire at whoever comes in");
            let after: Vec<f32> = members(&run, "scholars").iter().map(|s| w.get(*s).unwrap().hull).collect();
            assert_eq!(hull, after, "never at their own");
        }
    }

    /// Stopped craft count as beaten, also when they are all that is left.
    #[test]
    fn harvesters_stopped_for_good_win_the_battle() {
        let c = content("ranger");
        for (id, whole, guards, one_away) in
            [("mining_raid", "harvesters", "escorts", false), ("mining_raid", "harvesters", "escorts", true)]
        {
            let (mut w, mut run) = battle(&c, id);
            for m in members(&run, guards) {
                let s = w.get_mut(m).unwrap();
                (s.hull, s.alive) = (0.0, false);
            }
            for (k, m) in members(&run, whole).into_iter().enumerate() {
                let s = w.get_mut(m).unwrap();
                if one_away && k == 0 {
                    (s.departed, s.alive) = (true, false);
                } else {
                    (s.disabled, s.stays_disabled, s.pilot) = (true, true, crate::sim::Pilot::External);
                    break_engine(s);
                }
            }
            for _ in 0..(5.0 / TICK) as usize {
                w.step();
                run.update(&mut w);
            }
            assert_eq!(run.debrief.as_ref().map(|d| d.result.as_str()), Some("win"), "{id}, one away: {one_away}");
        }
    }

    /// While the courier is disabled its shuttle cannot leave; it does when she is under way again.
    #[test]
    fn a_shuttle_waits_until_its_disabled_ship_recovers() {
        let c = content("ranger");
        let (mut w, mut run) = battle(&c, "diplomatic_envoy");
        let courier = members(&run, "courier")[0];
        let mut stopped = false;
        for _ in 0..(400.0 / TICK) as usize {
            hold_fire(&mut w);
            w.step();
            // Struck just as the shuttle is due.
            if !stopped && run.roles[role(&run, "envoys")].due.is_some() {
                let s = w.get_mut(courier).unwrap();
                (s.disabled, s.recovers_in) = (true, Some(30.0));
                break_engine(s);
                stopped = true;
            }
            let off = w.get(courier).is_some_and(|s| s.disabled);
            run.update(&mut w);
            assert!(!off || members(&run, "envoys").is_empty(), "out of a dead ship");
            if !members(&run, "envoys").is_empty() {
                return;
            }
        }
        panic!("no shuttle (stopped: {stopped})");
    }

    /// Docking for real: a shuttle that has docked with the station is held at one of its dock
    /// points, point to point, and does not drift; then it is let go and goes home into the
    /// carrier's hangar, which takes it out of the battle. The next pair comes a minute later.
    #[test]
    fn shuttles_dock_point_to_point_and_go_home_into_the_hangar() {
        let c = content("cadet");
        let (mut w, mut run) = battle(&c, "empty_chairs");
        let class = w.rules.ships.iter().position(|s| s.id == "dominion_boarder").unwrap();
        let (mut met, mut home, mut again) = (false, None, None);
        for k in 0..(420.0 / TICK) as usize {
            // Nobody may stop them, and nobody may lose the battle meanwhile.
            for s in w.ships.iter_mut().filter(|s| s.alive) {
                s.hull = s.hull.max(5000.0);
            }
            w.step();
            run.update(&mut w);
            let t = k as f32 * TICK;
            let held =
                |s: &&crate::sim::Ship| s.alive && s.class.0 as usize == class && s.hold.is_some_and(|h| !h.leaving);
            if let Some(s) = w.ships.iter().find(held) {
                let by = w.get(s.hold.unwrap().by).unwrap();
                let at = |x: &crate::sim::Ship| -> Vec<glam::Vec3> {
                    let own = crate::sim::docking::points(&w.shapes[x.class.0 as usize]);
                    own.iter().map(|(p, _)| x.position + x.rotation * *p).collect()
                };
                let near =
                    at(s).iter().flat_map(|p| at(by).into_iter().map(|q| q.distance(*p))).fold(f32::MAX, f32::min);
                met |= near < 0.5;
            }
            let holds = |text: &str| run.evaluate(&w, text, &[]).as_deref() == Ok("true");
            // (The station's guns may have stopped one of the two.)
            if holds("gone(shuttles)") && home.is_none() {
                assert!(holds("returned(shuttles) >= 1"));
                home = Some(t);
            }
            if home.is_some() && run.evaluate(&w, "members(shuttles) >= 4", &[]).as_deref() == Ok("true") {
                again = Some(t);
                break;
            }
        }
        assert!(met, "the dock points meet");
        let wait = again.expect("a second pair") - home.expect("the first pair went home");
        assert!((58.0..=63.0).contains(&wait), "{wait} s");
    }

    /// A reactor feeds the guns of stations and big ships: a shot of theirs strikes harder, and
    /// reaches farther, than one of any gun a playable craft can mount - at every level.
    #[test]
    fn emplacements_outgun_every_fighter() {
        for level in ["cadet", "captain"] {
            let c = content(level);
            let beam = |id: &str| c.rules.beams.iter().find(|b| b.id == id).unwrap_or_else(|| panic!("no beam {id}"));
            let fighters =
                ["blaster", "heat_ray", "ion_ray", "magnet_ray", "disintegrator", "death_ray", "plasma_lance"];
            let damage = fighters.iter().map(|b| beam(b).damage).fold(0.0, f32::max);
            let range = fighters.iter().map(|b| beam(b).range).fold(0.0, f32::max);
            for id in ["guard_turret", "base_battery", "naval_turret", "dominion_turret_pod", "carrier_battery"] {
                let class = c.rules.ships.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("no class {id}"));
                let gun = c.rules.beam(class.beams[0]);
                assert!(gun.damage > damage && gun.range > range, "{id} at {level}: {} at {} m", gun.damage, gun.range);
            }
        }
    }

    /// A carrier's siege guns are for the station alone; its batteries for fighters alone.
    #[test]
    fn a_carriers_guns_share_the_work() {
        let c = content("cadet");
        let (mut w, mut run) = battle(&c, "empty_chairs");
        let mut aims = std::collections::BTreeSet::new();
        for _ in 0..(60.0 / TICK) as usize {
            w.step();
            run.update(&mut w);
            for s in w.ships.iter().filter(|s| s.alive) {
                let id = &w.rules.ship(s.class).id;
                if let (true, Some(t)) = (id.starts_with("carrier_"), s.target.and_then(|t| w.get(t))) {
                    aims.insert((id.clone(), w.rules.ship(t.class).kind == crate::content::rules::ShipKind::Fighter));
                }
            }
        }
        let has = |gun: &str, fighter: bool| aims.contains(&(gun.to_string(), fighter));
        assert!(has("carrier_gun", false) && has("carrier_battery", true), "{aims:?}");
        assert!(!has("carrier_gun", true), "{aims:?}");
    }

    /// The carrier's guns cover it all round, and several targets at once.
    #[test]
    fn a_carrier_shoots_at_several_targets_at_once() {
        let c = content("cadet");
        let (mut w, mut run) = battle(&c, "empty_chairs");
        let mut most = 0;
        for _ in 0..(60.0 / TICK) as usize {
            w.step();
            run.update(&mut w);
            let gun = |s: &&crate::sim::Ship| s.alive && w.rules.ship(s.class).id.starts_with("carrier_");
            let mut aims: Vec<_> = w.ships.iter().filter(gun).filter_map(|s| s.target).map(|t| t.index).collect();
            aims.sort();
            aims.dedup();
            most = most.max(aims.len());
        }
        assert!(most >= 2, "{most}");
    }

    /// Craft whose engines are shot out make way for the next wave as destroyed ones do.
    #[test]
    fn the_next_wave_does_not_wait_for_drifting_wrecks() {
        for (id, role) in [("science_boarding", "raiders"), ("convoy_ambush", "raiders"), ("voyage_pirates", "raiders")]
        {
            let c = content("cadet");
            let (mut w, mut run) = battle(&c, id);
            let r = run.def.roles.iter().position(|x| x.name == role).unwrap();
            let mut first = 0;
            for _ in 0..(330.0 / TICK) as usize {
                w.step();
                run.update(&mut w);
                if first == 0 {
                    first = run.roles[r].members.len();
                }
                for m in run.roles[r].members.iter().take(first) {
                    // What an ordinary hit on the engines does.
                    if let Some(s) = w.get_mut(*m) {
                        let engines =
                            |x: &&mut crate::sim::SystemState| x.kind == crate::content::equipment::SystemKind::Engines;
                        if let Some(e) = s.systems.iter_mut().find(engines) {
                            e.set_hp(e.max * 0.1);
                        }
                    }
                }
                if run.roles[r].members.len() > first {
                    break;
                }
            }
            let adrift = run.roles[r].members.iter().take(first).filter_map(|m| w.get(*m));
            assert!(adrift.filter(|s| s.disabled && s.broken_down).count() == first, "{id}: still there, adrift");
            assert!(run.roles[r].members.len() > first, "{id}: no second wave");
        }
    }

    /// A squadron that comes out of its jump point and touches nothing meets nobody's hull.
    #[test]
    fn nobody_starts_a_mission_on_a_collision_course() {
        let c = content("ranger");
        let mut bad = Vec::new();
        let shapes = Arc::new(collision_shapes(&c));
        let rules = Arc::new(c.rules.clone());
        for m in c.rules.missions.iter().flat_map(|m| m.choices()) {
            let (mut w, run) = crate::mission::MissionRun::start(m, rules.clone(), shapes.clone(), None).unwrap();
            drive(&mut w, run.player, SoakPilot::Passive);
            let player = w.ships.iter().position(|s| s.is_player()).unwrap();
            let id = w.id_of(player);
            for k in 0..(6.0 / TICK) as usize {
                if let Some(s) = w.get_mut(id) {
                    s.controls = Default::default();
                }
                w.step();
                let hit =
                    |e: &crate::sim::SimEvent| matches!(e, crate::sim::SimEvent::Collision { ship, .. } if *ship == id);
                if w.events.iter().any(hit) {
                    bad.push(format!("{} after {:.1} s", m.id, k as f32 * TICK));
                    break;
                }
            }
        }
        assert!(bad.is_empty(), "{bad:?}");
    }

    /// The question ship: boarded, it changes sides and runs; stopped, it is won back by a Guard
    /// shuttle; and then it goes on its way and gets off the map in its own hands.
    #[test]
    fn a_boarded_ship_is_lost_stopped_won_back_and_brought_through() {
        let c = content("cadet");
        let (mut w, mut run) = battle(&c, "voyage_pirates");
        let at = |n: &str| run.def.roles.iter().position(|x| x.name == n).unwrap();
        let (scholar, raiders, rescue) = (at("scholar"), at("raiders"), at("rescue"));
        let ship = run.roles[scholar].members[0];
        let own = w.get(ship).unwrap().faction;
        let exit = w.jump_points.len();
        assert_eq!(exit, 3, "three jump points: {:?}", w.jump_points);
        // Only the pirates' shuttles are in this: no fighters, no guns.
        let (mut stolen, mut stopped, mut back) = (false, false, false);
        let mut lines = Vec::new();
        for _ in 0..(1100.0 / TICK) as usize {
            for i in 0..w.ships.len() {
                w.ships[i].hull = w.ships[i].hull.max(300.0);
                w.ships[i].controls.fire_beams = false;
                let gun = w.ships[i].mount.is_some() || run.roles[raiders].members.contains(&w.id_of(i));
                if gun && w.ships[i].alive && !w.rules.ship(w.ships[i].class).cargo {
                    w.ships[i].beam_cooldown.iter_mut().for_each(|b| *b = 9.0);
                }
            }
            w.step();
            lines.extend(run.update(&mut w));
            if run.roles[scholar].stolen.contains(&ship) && !stolen {
                stolen = true;
                let s = w.get(ship).unwrap();
                assert!(s.faction != own && s.shield_fore == 0.0 && !s.disabled);
                assert!(run.debrief.is_none());
            }
            if stolen && !stopped {
                // Somebody shoots at it.
                let hull = w.rules.ship(w.get(ship).unwrap().class).hull;
                let s = w.get_mut(ship).unwrap();
                s.armor = 0.0;
                s.hull = hull * 0.6;
                stopped = s.disabled;
            }
            if stopped && !back && run.roles[scholar].retaken.contains(&ship) {
                back = true;
                assert_eq!(w.get(ship).unwrap().faction, own);
                assert!(run.roles[rescue].arrived);
            }
            if run.debrief.is_some() {
                break;
            }
        }
        assert!(stolen && stopped && back, "stolen {stolen}, stopped {stopped}, won back {back}: {lines:#?}");
        assert!(run.roles[scholar].stolen.is_empty());
        let d = run.debrief.expect("over when the last ship is off the map");
        assert_eq!(d.result, "win", "{lines:#?}");
        assert!(!d.destroyed.iter().any(|x| x == "science_ship"));
    }

    /// Without freighters there is nothing to be paid for bringing them home.
    #[test]
    fn an_objective_about_nobody_is_dropped() {
        let c = content("cadet");
        let m = c.rules.missions.iter().find(|m| m.id == "voyage_pirates").unwrap();
        let with = |n| {
            let s = crate::content::mission::StandIn { freighters: Some(n), ..Default::default() };
            m.with_stand_in(&s).unwrap().tasks.len()
        };
        assert_eq!((with(0), with(2)), (0, 1));
    }

    /// Runs "Nobody answers" with nobody shooting but what `each` does; its lines, and whether it
    /// has ended.
    fn act(
        w: &mut World,
        run: &mut crate::mission::MissionRun,
        seconds: f32,
        mut each: impl FnMut(&mut World, &crate::mission::MissionRun),
        until: impl Fn(&World, &crate::mission::MissionRun) -> bool,
    ) -> (bool, Vec<String>) {
        let mut lines = Vec::new();
        for _ in 0..(seconds / TICK) as usize {
            each(w, run);
            w.step();
            lines.extend(run.update(w));
            if until(w, run) {
                return (true, lines);
            }
        }
        (false, lines)
    }

    /// No beam of anybody's fires.
    pub(super) fn hold_fire(w: &mut World) {
        w.ships.iter_mut().for_each(|s| s.beam_cooldown.iter_mut().for_each(|b| *b = 9.0));
    }

    pub(super) fn members(run: &crate::mission::MissionRun, name: &str) -> Vec<crate::sim::ShipId> {
        let r = run.def.roles.iter().position(|r| r.name == name).unwrap();
        run.roles[r].members.clone()
    }

    pub(super) fn says(run: &crate::mission::MissionRun, w: &World, what: &str) -> String {
        run.evaluate(w, what, &[]).unwrap()
    }

    /// Without its guns the station is docked with and changes sides, which wins the battle; the
    /// saucers go home, the convoy still comes, and the battle ends when it is through and the
    /// pirates are gone.
    #[test]
    fn a_turned_station_is_silenced_taken_back_and_the_battle_waits_for_the_convoy() {
        let c = content("cadet");
        let (mut w, mut run) = battle(&c, "station_turned");
        let station = members(&run, "station")[0];
        let (_, _) = act(&mut w, &mut run, 5.0, |w, _| hold_fire(w), |_, _| false);
        assert!(members(&run, "rescuers").is_empty(), "not while its guns are there");
        for i in 0..w.ships.len() {
            let gun =
                w.ships[i].mount.is_some_and(|m| m.0 == station) && !w.rules.ship(w.ships[i].class).beams.is_empty();
            if gun {
                w.ships[i].hull = 0.0;
                w.ships[i].alive = false;
            }
        }
        let (won, lines) = act(&mut w, &mut run, 150.0, |w, _| hold_fire(w), |_, r| r.secured);
        assert!(won, "{lines:?}");
        assert_eq!(w.rules.faction(w.get(station).unwrap().faction).id, "guard");
        // (One that the station's guns or the wing stopped before cannot leave, and is no danger.)
        let gone = |w: &World, r: &crate::mission::MissionRun| {
            members(r, "keepers").iter().all(|m| w.get(*m).is_none_or(|s| s.disabled))
        };
        assert!(act(&mut w, &mut run, 120.0, |w, _| hold_fire(w), gone).0, "the saucers go home");
        assert!(w.time < 300.0 && run.debrief.is_none(), "{} s: the convoy is still to come", w.time);
        let (over, lines) = act(
            &mut w,
            &mut run,
            800.0,
            |w, run| {
                hold_fire(w);
                // Somebody sees to the shuttles and grapplers, not to the fighters.
                for r in ["shuttle_a", "shuttle_b", "shuttle_c", "thieves"] {
                    for m in members(run, r) {
                        if let Some(s) = w.get_mut(m) {
                            s.disabled = true;
                            s.yielded = true;
                        }
                    }
                }
            },
            |_, r| r.debrief.is_some(),
        );
        assert!(over, "{lines:?} {}", says(&run, &w, "active(scholar) + active(clippers)"));
        let d = run.debrief.as_ref().unwrap();
        assert_eq!(d.result, "win");
        assert!(d.optional.iter().all(|(_, met)| *met) && d.optional.len() == 2, "{:?}", d.optional);
        assert_eq!(
            members(&run, "raiders").len() as u32,
            run.def.roles[role(&run, "raiders")].count.0,
            "nobody shot them: one wave"
        );
    }

    /// Three shuttles lost, and it is lost; and a docking counts as failed only after the last.
    #[test]
    fn a_docking_has_failed_when_the_last_wave_is_beaten() {
        let c = content("cadet");
        let (mut w, mut run) = battle(&c, "station_turned");
        let station = members(&run, "station")[0];
        for i in 0..w.ships.len() {
            if w.ships[i].mount.is_some_and(|m| m.0 == station) {
                w.ships[i].alive = false;
            }
        }
        for wave in 1..=3 {
            let n = |r: &crate::mission::MissionRun| members(r, "rescuers").len();
            assert!(act(&mut w, &mut run, 60.0, |w, _| hold_fire(w), |_, r| n(r) == wave).0, "wave {wave}");
            assert_eq!(says(&run, &w, "docking_failed(rescuers)"), "false");
            assert!(run.debrief.is_none());
            let last = *members(&run, "rescuers").last().unwrap();
            crate::sim::combat::blow_up(&mut w, last);
        }
        act(&mut w, &mut run, 1.0, |w, _| hold_fire(w), |_, _| false);
        assert_eq!(run.debrief.as_ref().map(|d| d.result.as_str()), Some("lose"));
    }

    /// Once no shuttle is left to take the research ship, the pirates shoot at it.
    #[test]
    fn what_the_pirates_cannot_take_they_destroy() {
        let c = content("cadet");
        let (mut w, mut run) = battle(&c, "station_turned");
        act(&mut w, &mut run, 335.0, |w, _| hold_fire(w), |_, r| !members(r, "raiders").is_empty());
        let scholar = members(&run, "scholar")[0];
        let after = |w: &World, r: &crate::mission::MissionRun| {
            let aims = |m: &crate::sim::ShipId| {
                let at = w.get(*m).and_then(|s| s.target);
                at.is_some_and(|t| t == scholar || w.get(t).and_then(|s| s.mount).is_some_and(|m| m.0 == scholar))
            };
            members(r, "raiders").iter().any(aims)
        };
        assert!(!act(&mut w, &mut run, 40.0, |w, _| hold_fire(w), after).0, "they want it whole");
        let beat = |w: &mut World, run: &crate::mission::MissionRun| {
            hold_fire(w);
            for r in ["shuttle_a", "shuttle_b", "shuttle_c"] {
                members(run, r).iter().for_each(|m| {
                    w.get_mut(*m).into_iter().for_each(|s| (s.disabled, s.yielded) = (true, true));
                });
            }
        };
        assert!(act(&mut w, &mut run, 150.0, beat, after).0, "{}", says(&run, &w, "docking_failed(shuttle_a)"));
    }

    /// One definition, drawn anew for each battle: the same seed gives the same one, and the
    /// seeds between them give every combination of place, host and enemy.
    #[test]
    fn a_missions_random_choices_are_drawn_by_the_seed() {
        let c = content("ranger");
        let def = mission(&c, "diplomatic_envoy");
        assert_eq!(def.choices().count(), 4 * 4 * 2 * 2);
        assert_eq!(c.rules.missions.iter().filter(|m| m.id == def.id).count(), 1, "one mission in every list");
        let form = |m: &crate::content::mission::MissionDef| {
            let role = |n: &str| m.roles.iter().find(|r| r.name == n).unwrap().classes.clone();
            (m.environment.clone(), m.hazards.classes().count() > 0, role("host"), role("raiders"))
        };
        let mut seen: Vec<_> = Vec::new();
        let (mut stations, mut sieges) = (0, 0);
        for seed in 0..600 {
            let m = def.pick(seed);
            assert!(m.others.is_empty());
            assert_eq!(m, def.pick(seed));
            assert_eq!(m.pick(seed + 1), m, "picked once is picked");
            stations += usize::from(form(&m).2 == ["science_station"]);
            // Those who do come arrive with the others, once the shuttle has docked.
            let arrive = |n: &str| m.roles.iter().find(|r| r.name == n).unwrap().arrive.clone();
            sieges += usize::from(arrive("besiegers") == arrive("dock_raiders"));
            if !seen.contains(&form(&m)) {
                seen.push(form(&m));
            }
        }
        assert_eq!(seen.len(), 32);
        assert!((180..300).contains(&stations), "weight 2 of 5: {stations} of 600");
        assert!((110..190).contains(&sieges), "one in four: {sieges} of 600");
        let plain = mission(&c, "voyage_pirates");
        assert_eq!(&plain.pick(7), plain, "a mission without choices is itself");
    }

    /// An envoy's visit without the raiders: the courier stops within five kilometres, only then
    /// does the shuttle leave its hangar; it stays three to five minutes, is taken aboard again,
    /// and the courier jumps out. At every host.
    #[test]
    fn an_envoy_calls_talks_and_goes_home() {
        let c = content("ranger");
        let def = mission(&c, "diplomatic_envoy");
        let mut stays = Vec::new();
        for host in ["science_station", "science_ship", "manufacturing_center", "mining_facility"] {
            let named = |m: &&crate::content::mission::MissionDef| {
                m.roles.iter().any(|r| r.name == "host" && r.classes == [host])
            };
            let m = def.choices().find(named).unwrap().pick(0);
            let shapes = Arc::new(collision_shapes(&c));
            let (mut w, mut run) =
                crate::mission::MissionRun::start(&m, Arc::new(c.rules.clone()), shapes, None).unwrap();
            let player = run.player;
            drive(&mut w, player, SoakPilot::Passive);
            let (envoys, raiders, courier) = (role(&run, "envoys"), role(&run, "raiders"), role(&run, "courier"));
            let (mut from, mut until) = (None, None);
            for _ in 0..(900.0 / TICK) as usize {
                hold_fire(&mut w);
                w.step();
                run.update(&mut w);
                let there = |r: usize| run.roles[r].members.first().and_then(|m| w.get(*m)).map(|s| s.position);
                if let (Some(a), Some(b), None) = (there(courier), there(role(&run, "host")), from) {
                    assert!(run.roles[envoys].members.is_empty() || a.distance(b) < 5000.0, "{host}: too early");
                }
                let shuttle = run.roles[envoys].members.first().and_then(|m| w.get(*m));
                if let Some(crate::sim::Pilot::Ai(a)) = shuttle.map(|s| &s.pilot) {
                    from = from.or((a.alongside > 0.0).then_some(w.time));
                    until = until.or(a.docked.then_some(w.time));
                }
                if run.debrief.is_some() {
                    break;
                }
            }
            let stay = (until.expect(host) - from.unwrap()) as f32;
            assert!((179.0..301.0).contains(&stay), "{host}: {stay} s");
            stays.push(stay);
            assert_eq!(run.roles[envoys].members.len(), 1, "{host}: no second shuttle is needed");
            let d = run.debrief.as_ref().unwrap_or_else(|| panic!("{host}: the courier never left"));
            assert_eq!(d.result, "win", "{host}");
            assert!(!run.roles[raiders].members.is_empty());
        }
        assert!(stays.iter().any(|s| (s - stays[0]).abs() > 5.0), "each its own length: {stays:?}");
    }

    /// Who comes when: two for the courier after 40 s and every two minutes, not by the player's
    /// jump point, which opens 15 s before; one as the shuttle leaves; two once it has docked.
    #[test]
    fn an_envoys_enemies_come_in_waves_through_open_jump_points() {
        let c = content("ranger");
        let (mut w, mut run) = battle(&c, "diplomatic_envoy");
        let of = |n: &str| role(&run, n);
        let (hunters, raiders, dock, envoys) = (of("hunters"), of("raiders"), of("dock_raiders"), of("envoys"));
        let start = w.time;
        let (mut opened, mut waves, mut docked) = (None, Vec::new(), None);
        let (mut launched, mut raided, mut besieged) = (None, None, None);
        for _ in 0..(300.0 / TICK) as usize {
            hold_fire(&mut w);
            w.step();
            run.update(&mut w);
            let now = (w.time - start) as f32;
            let come = |r: usize| (!run.roles[r].members.is_empty()).then_some(now);
            if w.jump_points.iter().any(|j| j.open()) {
                opened = opened.or(Some(now));
            }
            let count = run.roles[hunters].members.len();
            if count > waves.len() * 2 {
                assert_eq!(count, (waves.len() + 1) * 2, "two at a time");
                let at = w.get(run.roles[hunters].members[count - 1]).unwrap().position;
                assert!(at.distance(run.def.player_position) > 5000.0, "by the player's own way: {at}");
                waves.push(now);
            }
            (launched, raided) = (launched.or(come(envoys)), raided.or(come(raiders)));
            besieged = besieged.or(come(dock));
            let alongside = run.roles[envoys]
                .members
                .first()
                .and_then(|m| w.get(*m))
                .is_some_and(|s| matches!(&s.pilot, crate::sim::Pilot::Ai(a) if a.alongside > 0.0));
            docked = docked.or(alongside.then_some(now));
        }
        let near = |a: Option<f32>, b: f32, by: f32| assert!((a.unwrap() - b).abs() < by, "{a:?}, not {b}");
        near(opened, 25.0, 0.5);
        assert_eq!(waves.len(), 3, "{waves:?}");
        [40.0, 160.0, 280.0].iter().zip(&waves).for_each(|(b, a)| near(Some(*a), *b, 0.5));
        near(raided, launched.unwrap(), 6.0);
        near(besieged, docked.unwrap() + 15.0, 1.0);
    }

    /// The first shuttle shot down is no defeat: a second one flies. With that gone too the
    /// raiders go for the courier, which runs for it, and the mission is lost.
    #[test]
    fn an_envoy_has_two_shuttles_and_then_the_raiders_want_the_courier() {
        let c = content("ranger");
        let (mut w, mut run) = battle(&c, "diplomatic_envoy");
        let (envoys, raiders, courier) = (role(&run, "envoys"), role(&run, "raiders"), role(&run, "courier"));
        let mut hunted = false;
        for _ in 0..(700.0 / TICK) as usize {
            hold_fire(&mut w);
            for m in run.roles[envoys].members.clone() {
                if let Some(s) =
                    w.get_mut(m).filter(|s| matches!(&s.pilot, crate::sim::Pilot::Ai(a) if a.alongside > 5.0))
                {
                    (s.hull, s.alive) = (0.0, false);
                }
            }
            w.step();
            run.update(&mut w);
            hunted |=
                run.roles[raiders].members.iter().filter_map(|m| w.get(*m)).any(
                    |s| matches!(&s.pilot, crate::sim::Pilot::Ai(a) if a.goal.is_some_and(|g| g.group == courier)),
                );
            if run.debrief.is_some() {
                break;
            }
        }
        assert_eq!(run.roles[envoys].members.len(), 2);
        assert!(hunted, "nobody went for the courier");
        assert_eq!(run.debrief.as_ref().map(|d| d.result.as_str()), Some("lose"));
    }
}
