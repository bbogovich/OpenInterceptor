//! # Playing a cutscene (MD2)
//!
//! A [`CutscenePlayer`] shows a [`Cutscene`](crate::content::cutscene::Cutscene) that runs on a
//! [`Stage`]: an ordinary battle world
//! whose craft fly keyframed paths, so bolts, explosions, debris and sounds are exactly a
//! battle's. The camera follows the cuts; captions are drawn at the bottom. Esc (or Enter)
//! skips. The world is stepped at the fixed 60 Hz tick with a fixed seed, so a cutscene plays
//! the same every time.
//!
//! It plays as a screen of its own (`Screen::Cutscene`: a campaign's opening, a story's
//! `play_cutscene`), or inside a battle's screen, ahead of it and ahead of its debriefing
//! ([`super::flight`], `scenes.rs`).

pub mod stage;

use super::AppContext;
use crate::audio::Cue;
use crate::content::cutscene::{catmull_rom, level, path_rotation, scalar, Camera, Target};
use crate::content::music::choose_set;
use crate::render::camera::SpaceCamera;
use crate::sim::{collision, ShipId, TICK};
use glam::{Quat, Vec3};
use macroquad::prelude::*;
use stage::Stage;
use std::sync::Arc;

/// A cutscene being played.
pub struct CutscenePlayer {
    stage: Stage,
    accumulator: f32,
}

impl CutscenePlayer {
    /// Prepares a cutscene: the world with its environment, nothing spawned yet.
    pub fn new(ctx: &mut AppContext, id: &str) -> Result<CutscenePlayer, String> {
        let scene = ctx.content.cutscenes.iter().find(|c| c.id == id).cloned().ok_or(format!("no cutscene '{id}'"))?;
        let content = &ctx.content;
        let rules = content.rules.clone();
        let mut shapes = Vec::with_capacity(rules.ships.len());
        for class in &rules.ships {
            shapes.push(match ctx.renderer.models.get(content, &class.model, class.model_pack, class.model_scale) {
                Some(m) => collision::Shape::from_model(&m.model, class.solid()),
                None => collision::Shape::sphere(10.0),
            });
        }
        Ok(CutscenePlayer { stage: Stage::new(scene, rules, Arc::new(shapes))?, accumulator: 0.0 })
    }

    /// Starts `time` seconds into the scene (`--cutscene-at`, for a look at one moment).
    pub fn skip_to(&mut self, time: f32) {
        self.stage.skip_to(time);
    }

    /// One tick of the scene, and what is heard of it.
    fn tick(&mut self, ctx: &mut AppContext) {
        let rules = self.stage.world.rules.clone();
        for (sound, volume) in self.stage.tick() {
            if rules.sounds.contains_key(&sound) {
                // (An event sound of the engine, or any other name of `sounds:`.)
                ctx.sounds.play_named(&sound, volume);
                ctx.sounds.play_ui(&sound);
            } else {
                // A stinger of the music that plays.
                ctx.music.cue(&ctx.sounds, &rules, Cue::Great, &[sound], get_time());
            }
        }
        let ear = self.camera().position;
        let nobody = ShipId { index: u32::MAX, generation: 0 };
        ctx.sounds.play_events(&self.stage.world, self.stage.first_craft().unwrap_or(nobody), ear);
    }

    /// The scene's music, or silence.
    fn music(&self, ctx: &mut AppContext) {
        let rules = &self.stage.world.rules;
        match &self.stage.scene.music {
            Some(state) => {
                let set = choose_set(&rules.music, self.stage.scene.starfield_seed as usize, &[]);
                ctx.music.frame(&ctx.sounds, rules, set, state, get_time());
            }
            None => ctx.music.stop(&ctx.sounds),
        }
    }

    /// The camera at the current time.
    fn camera(&self) -> SpaceCamera {
        let (t, scene) = (self.stage.time, &self.stage.scene);
        let aspect = screen_width() / screen_height().max(1.0);
        let entity_pos = |id: &str| {
            let e = scene.entities.iter().find(|e| e.id == id)?;
            Some((catmull_rom(&e.path, t), path_rotation(&e.path, t)))
        };
        match scene.camera_at(t).map(|c| &scene.cameras[c].1) {
            Some(Camera::Fixed { position, look_at, fov }) => {
                let p = catmull_rom(position, t);
                let target = match look_at {
                    Target::Entity(e) => entity_pos(e).map(|(q, _)| q).unwrap_or(Vec3::ZERO),
                    Target::Point(q) => *q,
                };
                let rot = level((target - p).normalize_or(Vec3::NEG_Z));
                SpaceCamera::new(p, rot, fov.to_radians(), aspect)
            }
            Some(Camera::Attach { entity, distance, orbit, fov }) => {
                let (p, r) = entity_pos(entity).unwrap_or((Vec3::ZERO, Quat::IDENTITY));
                let d = scalar(distance, t).max(1.0);
                let yaw = scalar(&orbit.iter().map(|(k, v)| (*k, v[0])).collect::<Vec<_>>(), t).to_radians();
                let pitch = scalar(&orbit.iter().map(|(k, v)| (*k, v[1])).collect::<Vec<_>>(), t).to_radians();
                let rot = r * Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch);
                SpaceCamera::new(p + rot * Vec3::new(0.0, 0.0, d), rot, fov.to_radians(), aspect)
            }
            None => SpaceCamera::new(Vec3::new(0.0, 50.0, 300.0), Quat::IDENTITY, 1.0, aspect),
        }
    }

    /// One frame: advance by the frame's time, draw. `true` when over (or skipped).
    pub fn frame(&mut self, ctx: &mut AppContext) -> bool {
        if super::skip_pressed(ctx) {
            return true;
        }
        self.music(ctx);
        self.accumulator += get_frame_time().min(0.1);
        while self.accumulator >= TICK {
            self.accumulator -= TICK;
            self.tick(ctx);
            if self.stage.time >= self.stage.scene.length {
                return true;
            }
        }
        self.stage.effects.update(get_frame_time().min(0.1));
        let cam = self.camera();
        let (world, effects, scene) = (&self.stage.world, &self.stage.effects, &self.stage.scene);
        let env = world.env.id.as_ref().and_then(|id| world.rules.environments.iter().find(|e| &e.id == id));
        ctx.renderer.env_sky = env.and_then(|e| e.sky);
        ctx.renderer.planet = env.and_then(|e| e.planet);
        ctx.renderer.nebula = env.and_then(|e| e.nebula);
        ctx.renderer.lighting = world.rules.flight.lighting;
        clear_background(match ctx.renderer.env_sky {
            Some(s) => Color::new(s.horizon[0], s.horizon[1], s.horizon[2], 1.0),
            None => BLACK,
        });
        ctx.renderer.draw_sky(&cam, scene.starfield_seed, scene.sun);
        ctx.renderer.draw_world(&ctx.content, world, effects, &cam, scene.sun, None);
        ctx.renderer.draw_glows(&ctx.content, world, effects, &cam, None, None);
        ctx.renderer.draw_superweapons(&ctx.content, world, &cam);
        ctx.renderer.draw_open_jump_points(&ctx.content, world, &cam);
        gl_use_default_material();
        set_default_camera();
        // Letterbox bars and captions.
        let (w, h) = (screen_width(), screen_height());
        let bar = h * 0.1;
        draw_rectangle(0.0, 0.0, w, bar, BLACK);
        draw_rectangle(0.0, h - bar, w, bar, BLACK);
        let size = (h * 0.035).max(18.0);
        for (from, to, text) in &scene.captions {
            if self.stage.time >= *from && self.stage.time < *to {
                // A long one takes two lines; both fit into the bar.
                let lines = super::widgets::wrap(text, w * 0.9, &|t| ctx.ui.measure(t, size));
                let first = h - bar * 0.5 + size * (0.25 - 0.6 * (lines.len() as f32 - 1.0));
                for (k, line) in lines.iter().enumerate() {
                    let tw = ctx.ui.measure(line, size);
                    ctx.ui.text_in(line, (w - tw) * 0.5, first + k as f32 * size * 1.2, size, WHITE);
                }
            }
        }
        false
    }

    /// Clears what the scene set on the renderer (the next screen draws its own sky).
    pub fn finish(&self, ctx: &mut AppContext) {
        ctx.renderer.env_sky = None;
        ctx.renderer.planet = None;
        ctx.renderer.nebula = None;
    }
}
