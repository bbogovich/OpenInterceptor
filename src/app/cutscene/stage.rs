//! # The stage of a cutscene: everything but the picture
//!
//! A [`Stage`] is the battle [`World`] a cutscene is played in, and the clock that moves its
//! actors: each entity is a craft (or a wing of them) spawned when it enters and placed every
//! tick on its keyframed path, and its timed actions call the battle's own code. It opens no
//! window and plays no sound, so the tests can play a whole scene through;
//! [`super::CutscenePlayer`] draws it.

use crate::content::cutscene::{catmull_rom, path_rotation, Action, Cutscene};
use crate::content::formation::FormationDef;
use crate::content::rules::Ruleset;
use crate::render::effects::Effects;
use crate::sim::{ai, combat, jump::JumpPoint, superweapon};
use crate::sim::{collision, Pilot, ShipId, SimEvent, World, TICK};
use glam::{Quat, Vec3};
use std::sync::Arc;

/// How long a jump point stays open after somebody has come out of it, seconds.
const CLOSES_AFTER: f32 = 1.5;

/// What an entity has become on the stage.
#[derive(Debug, Clone, Default)]
struct Actor {
    /// Its craft, once it has entered: the leader, then the others of its wing.
    craft: Vec<ShipId>,
    /// The next action to run.
    next_action: usize,
    /// Firing beams until this time.
    firing_until: f32,
    /// The jump point it comes out of: its place in the world's list.
    jump_point: Option<usize>,
}

/// A cutscene's world and its clock.
pub struct Stage {
    pub scene: Cutscene,
    pub world: World,
    pub effects: Effects,
    /// Seconds into the scene.
    pub time: f32,
    /// One for each entity of the scene, in its order.
    actors: Vec<Actor>,
    /// Sounds started so far.
    sounds_done: usize,
}

impl Stage {
    /// The world with its environment, and nobody on the stage yet.
    pub fn new(scene: Cutscene, rules: Ruleset, shapes: Arc<Vec<collision::Shape>>) -> Result<Stage, String> {
        let mut world = World::new(Arc::new(rules), shapes, scene.starfield_seed);
        if let Some(env) = &scene.environment {
            world.set_environment(env)?;
        }
        let actors = vec![Actor::default(); scene.entities.len()];
        Ok(Stage { scene, world, effects: Effects::default(), time: 0.0, actors, sounds_done: 0 })
    }

    /// The craft of an entity (the leader first); empty before it enters.
    pub fn craft(&self, entity: &str) -> &[ShipId] {
        let k = self.scene.entities.iter().position(|e| e.id == entity);
        k.map_or(&[], |k| self.actors[k].craft.as_slice())
    }

    /// Whom the sounds take for the listener's own craft: nobody, or the first on the stage.
    pub fn first_craft(&self) -> Option<ShipId> {
        self.actors.iter().flat_map(|a| &a.craft).next().copied()
    }

    /// Plays one tick. Returns the sounds (and their volumes) that are due in it.
    pub fn tick(&mut self) -> Vec<(String, f32)> {
        for k in 0..self.actors.len() {
            self.jump_point(k);
            self.enter_or_leave(k);
            self.place(k);
            self.act(k);
        }
        let mut sounds = Vec::new();
        while let Some((_, sound, volume)) = self.scene.sounds.get(self.sounds_done).filter(|s| s.0 <= self.time) {
            self.sounds_done += 1;
            sounds.push((sound.clone(), *volume));
        }
        self.world.step();
        self.effects.on_events(&self.world);
        self.burn();
        self.time += TICK;
        sounds
    }

    /// Plays on to `time` without showing or sounding anything (the testbed's `--cutscene-at`).
    pub fn skip_to(&mut self, time: f32) {
        while self.time < time.min(self.scene.length) {
            self.tick();
            self.effects.update(TICK);
        }
    }

    /// Opens the jump point of an entity that comes out of hyperspace, in time for it to be
    /// open when it enters, and closes it behind it.
    fn jump_point(&mut self, k: usize) {
        let e = &self.scene.entities[k];
        let Some(rules) = self.world.rules.flight.jump_points.as_ref().filter(|_| e.jumps_in) else { return };
        let (at, radius) = (catmull_rom(&e.path, e.enter), rules.radius);
        let now = self.world.time;
        match self.actors[k].jump_point {
            None if self.time >= e.enter - rules.open_time => {
                self.actors[k].jump_point = Some(self.world.jump_points.len());
                self.world.jump_points.push(JumpPoint { at, radius, opened: Some(now), closed: None });
            }
            Some(j) if self.time >= e.enter + CLOSES_AFTER => {
                // (`get_or_insert` writes the time only once.)
                self.world.jump_points[j].closed.get_or_insert(now);
            }
            _ => {}
        }
    }

    /// Spawns an entity when it enters, and takes it off the stage when it leaves.
    fn enter_or_leave(&mut self, k: usize) {
        let e = &self.scene.entities[k];
        let inside = self.time >= e.enter && e.leave.is_none_or(|l| self.time < l);
        if inside && self.actors[k].craft.is_empty() {
            let Some(class) = self.world.rules.ship_id(&e.class) else { return };
            let faction = e.faction.as_ref().and_then(|f| self.world.rules.faction_id(f));
            let faction = faction.unwrap_or(self.world.rules.ship(class).faction);
            for n in 0..e.count {
                let (pos, rot) = place(&self.world.rules, e, n, self.time);
                let id = self.world.spawn(class, faction, &e.id, pos, rot, Pilot::External);
                self.actors[k].craft.push(id);
                if e.harmless {
                    self.world.harmless.push(id);
                }
                if e.modules {
                    let first = self.world.ships.len();
                    if let Err(m) = self.world.spawn_modules(id, 0) {
                        eprintln!("cutscene {}: {m}", self.scene.id);
                    }
                    // Who shoots at whom is written in the scene: their gunners look on.
                    for s in self.world.ships[first..].iter_mut() {
                        s.pilot = Pilot::Ai(ai::AiState::new(ai::Behaviour::Idle, None, Vec3::ZERO));
                    }
                }
            }
        } else if !inside {
            // It leaves quietly, and what is mounted on it goes too.
            let craft = &self.actors[k].craft;
            for s in &mut self.world.ships {
                if s.mount.is_some_and(|(hub, ..)| craft.contains(&hub)) {
                    s.alive = false;
                }
            }
            for id in craft {
                if let Some(s) = self.world.get_mut(*id) {
                    s.alive = false;
                }
            }
        }
    }

    /// Puts an entity's craft on its path, moving at the path's speed (for the effects, and the
    /// bolts fired from it).
    fn place(&mut self, k: usize) {
        let e = &self.scene.entities[k];
        for (n, id) in self.actors[k].craft.iter().enumerate() {
            let (p, rotation) = place(&self.world.rules, e, n, self.time);
            let (ahead, _) = place(&self.world.rules, e, n, self.time + TICK);
            let Some(s) = self.world.get_mut(*id) else { continue };
            (s.position, s.rotation, s.velocity) = (p, rotation, (ahead - p) / TICK);
            s.angular_velocity = Vec3::ZERO;
            s.controls = Default::default();
            s.controls.fire_beams = self.time < self.actors[k].firing_until;
        }
    }

    /// Runs an entity's actions whose time has come.
    fn act(&mut self, k: usize) {
        while let Some((_, action)) =
            self.scene.entities[k].actions.get(self.actors[k].next_action).filter(|a| a.0 <= self.time).cloned()
        {
            self.actors[k].next_action += 1;
            let craft = self.actors[k].craft.clone();
            match action {
                Action::FireBeams(secs) => self.actors[k].firing_until = self.time + secs,
                Action::Missile(target) => {
                    let target = self.craft(&target).first().copied();
                    for id in craft {
                        if let Some(s) = self.world.get_mut(id) {
                            s.target = target;
                            s.controls.fire_missile = true;
                        }
                    }
                }
                Action::Destroy => {
                    for id in craft {
                        combat::blow_up(&mut self.world, id);
                    }
                }
                Action::Superweapon { charge, targets } => {
                    if let Some(firer) = craft.first() {
                        let targets: Vec<ShipId> = targets.iter().flat_map(|t| self.craft(t).to_vec()).collect();
                        self.charge(*firer, charge, &targets);
                    }
                }
            }
        }
    }

    /// `firer` charges its superweapon for `seconds` and fires at the first of `targets`, and at
    /// the others in the same moment.
    fn charge(&mut self, firer: ShipId, seconds: f32, targets: &[ShipId]) {
        let Some(class) = self.world.get(firer).map(|s| s.class) else { return };
        // The stages keep their proportions, however long the scene has for them. (The rules are
        // this stage's own, so that no battle charges any faster.)
        let rules = Arc::make_mut(&mut self.world.rules);
        let Some(gun) = rules.ships[class.0 as usize].superweapon.as_mut() else { return };
        let share = seconds / gun.charge_time().max(0.001);
        gun.stages.iter_mut().for_each(|s| s.time *= share);
        let Some((first, others)) = targets.split_first() else { return };
        let group = self.world.groups.len();
        self.world.groups.push(vec![*first]);
        superweapon::arm(&mut self.world, firer, group);
        if let Some(c) = self.world.superweapons.iter_mut().find(|c| c.firer == firer) {
            c.also = others.iter().map(|id| (*id, Vec3::ZERO)).collect();
        }
    }

    /// Sets the wrecks of this tick ablaze, where the scene wants that (`burns:`).
    fn burn(&mut self) {
        for e in &self.world.events {
            let SimEvent::Destroyed { ship, position, radius } = e else { continue };
            let whose = self.actors.iter().position(|a| a.craft.contains(ship));
            let Some(seconds) = whose.map(|k| self.scene.entities[k].burns).filter(|t| *t > 0.0) else { continue };
            let velocity = self.world.ships[ship.index as usize].velocity;
            self.effects.set_ablaze(*position, velocity, *radius, seconds);
        }
    }

    /// The craft destroyed in the tick just played (the tests ask).
    #[cfg(test)]
    fn destroyed(&self) -> impl Iterator<Item = ShipId> + '_ {
        self.world.events.iter().filter_map(|e| match e {
            SimEvent::Destroyed { ship, .. } => Some(*ship),
            _ => None,
        })
    }
}

/// Where craft `n` of an entity is at time `t`: the leader on its path, the others in their
/// slots of the formation, turning with it.
fn place(rules: &Ruleset, e: &crate::content::cutscene::Entity, n: usize, t: f32) -> (Vec3, Quat) {
    let (lead, rotation) = (catmull_rom(&e.path, t), path_rotation(&e.path, t));
    if n == 0 {
        return (lead, rotation);
    }
    let named = e.formation.as_ref().and_then(|f| rules.formations.iter().find(|x| &x.id == f));
    let slot = named.map_or_else(|| FormationDef::fallback().slot(n - 1), |f| f.slot(n - 1));
    (lead + rotation * slot, rotation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::schema::Get;
    use crate::content::{checkout_dirs, Content, ContentConfig};
    use crate::formats::yaml;

    /// The default campaign, without any original data.
    fn content() -> Content {
        let config = ContentConfig { pack_dirs: checkout_dirs(), no_original: true, ..Default::default() };
        Content::load(&config).unwrap()
    }

    /// The stage of a scene, every craft a ball.
    fn stage(content: &Content, scene: Cutscene) -> Stage {
        let shapes = content.rules.ships.iter().map(|_| collision::Shape::sphere(50.0)).collect();
        Stage::new(scene, content.rules.clone(), Arc::new(shapes)).unwrap()
    }

    fn scene(text: &str) -> Cutscene {
        Cutscene::parse(Get(&yaml::parse(text).unwrap()), 0).unwrap()
    }

    /// Plays to the end: who was destroyed, and in which tick.
    fn play(s: &mut Stage) -> Vec<(usize, ShipId)> {
        let mut lost = Vec::new();
        for tick in 0..(s.scene.length / TICK).ceil() as usize {
            s.tick();
            lost.extend(s.destroyed().map(|id| (tick, id)));
        }
        lost
    }

    /// The Engine with three targets, one of them a wing of two.
    const SHOT: &str =
        "id: shot\nlength: 8s\nentities:\n  lens: {class: eclipse_lens, keys: {position: [[0s, [0, 0, 0]]]}, \
        actions: [[1s, superweapon, 2s, station, wing]]}\n  \
        station: {class: summit_station, burns: 2s, keys: {position: [[0s, [0, 0, -5000]]]}}\n  \
        wing: {class: senate_frigate, count: 2, keys: {position: [[0s, [900, 0, -5000]]]}}\n  \
        far: {class: senate_frigate, keys: {position: [[0s, [-900, 0, -5000]]]}}\n";

    #[test]
    fn a_superweapon_destroys_all_its_targets_in_one_tick() {
        let content = content();
        let mut s = stage(&content, scene(SHOT));
        let lost = play(&mut s);
        let targets: Vec<ShipId> = s.craft("station").iter().chain(s.craft("wing")).copied().collect();
        assert_eq!(targets.len(), 3);
        assert!(targets.iter().all(|t| lost.iter().any(|(_, id)| id == t)), "{lost:?}");
        assert!(lost.iter().all(|(tick, _)| *tick == lost[0].0), "in the same moment: {lost:?}");
        // Two seconds of charging from the first, and what the beam takes to strike.
        let hits_after = content.rules.ships[content.rules.ship_id("eclipse_lens").unwrap().0 as usize]
            .superweapon
            .as_ref()
            .unwrap()
            .beam
            .hits_after;
        let at = lost[0].0 as f32 * TICK;
        assert!((at - (3.0 + hits_after)).abs() < 0.1, "{at}");
        assert!(s.world.get(s.craft("far")[0]).is_some(), "nobody else");
        assert!(s.world.get(s.craft("lens")[0]).is_some());
    }

    #[test]
    fn what_burns_is_set_ablaze() {
        let content = content();
        let mut s = stage(&content, scene(SHOT));
        let most = (0..480).map(|_| {
            s.tick();
            s.effects.blazes.len()
        });
        assert_eq!(most.max(), Some(1), "the station, and not the ships without `burns`");
    }

    #[test]
    fn a_wing_keeps_its_formation_and_leaves_quietly() {
        let content = content();
        let text = "id: w\nlength: 4s\nentities:\n  wing: {class: raider_saucer, count: 4, enter: 1s, leave: 3s, \
            keys: {position: [[0s, [0, 0, 0]], [4s, [0, 0, -2000]]]}}\n";
        let mut s = stage(&content, scene(text));
        s.skip_to(0.5);
        assert!(s.craft("wing").is_empty(), "not before it enters");
        s.skip_to(1.5);
        let at = |s: &Stage| -> Vec<Vec3> {
            s.craft("wing").iter().filter_map(|id| s.world.get(*id)).map(|c| c.position - Vec3::ZERO).collect()
        };
        let first = at(&s);
        assert_eq!(first.len(), 4);
        s.skip_to(2.5);
        let later = at(&s);
        for n in 1..4 {
            let (a, b) = (first[n] - first[0], later[n] - later[0]);
            assert!(a.length() > 1.0 && a.distance(b) < 0.5, "{a} {b}");
        }
        assert!(later[0].z < first[0].z - 100.0, "and flies on");
        s.skip_to(3.5);
        assert!(at(&s).is_empty() && s.effects.explosions.is_empty());
    }

    #[test]
    fn who_jumps_in_has_an_open_jump_point() {
        let content = content();
        let text = "id: j\nlength: 9s\nentities:\n  \
            r: {class: dominion_flagship, enter: 4s, jumps_in: yes, keys: {position: [[0s, [100, 0, 0]]]}}\n";
        let mut s = stage(&content, scene(text));
        let open_time = content.rules.flight.jump_points.as_ref().unwrap().open_time;
        s.skip_to(4.0 - open_time - 0.2);
        assert!(s.world.jump_points.is_empty());
        s.skip_to(3.9);
        let j = &s.world.jump_points[0];
        assert!(j.at.x == 100.0 && j.opened.is_some() && j.closed.is_none());
        s.skip_to(8.0);
        assert!(s.world.jump_points.len() == 1 && s.world.jump_points[0].closed.is_some());
    }

    #[test]
    fn every_scene_of_the_default_campaign_plays_through() {
        let content = content();
        assert!(content.errors.is_empty(), "{:?}", content.errors);
        for id in ["intro", "regent_escapes"] {
            let c = content.cutscenes.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("no {id}")).clone();
            assert!(c.unknown(&content.rules).is_empty());
            for e in &c.entities {
                assert!(content.rules.ship_id(&e.class).is_some(), "{id}: {} is a {}", e.id, e.class);
            }
            assert!(c.captions.iter().all(|t| !t.2.is_empty() && !t.2.starts_with('@')), "{id}: captions");
            let mut s = stage(&content, c);
            play(&mut s);
            assert!(s.actors.iter().all(|a| !a.craft.is_empty()), "{id}: everybody has been on the stage");
        }
    }

    #[test]
    fn the_engine_destroys_the_station_and_its_ships_together() {
        let content = content();
        let c = content.cutscenes.iter().find(|c| c.id == "regent_escapes").unwrap().clone();
        assert!((45.0..=60.0).contains(&c.length));
        let mut s = stage(&content, c);
        let lost = play(&mut s);
        let of = |s: &Stage, who: &str| s.craft(who)[0];
        let mut ticks = Vec::new();
        for who in ["station", "senate_carrier", "frigate1", "frigate2", "frigate3", "frigate4"] {
            let id = of(&s, who);
            ticks.push(lost.iter().find(|(_, x)| *x == id).unwrap_or_else(|| panic!("{who} lives")).0);
        }
        assert!(ticks.iter().all(|t| *t == ticks[0]), "{ticks:?}");
        for who in ["regent", "lens", "works"] {
            assert!(s.world.get(of(&s, who)).is_some(), "{who}");
        }
    }
}
