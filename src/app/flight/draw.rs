//! # Drawing the flight screen
//!
//! The second half of [`FlightSession::frame`], in drawing order: the 3D world, then the
//! HUD and cockpit over it, then banners and menus on top. The GPU keeps state between
//! calls (the active camera, the sky), so the order of these methods matters.
//!
//! A child module of `flight` (see [`FlightSession`]'s fields there).

use super::{
    cockpit_fov, craft_image, draw_centered, draw_debrief, draw_help, draw_patches, leave_line, shows_own_ship,
    view_pose, FlightSession,
};
use crate::app::AppContext;
use crate::content::rules::GaugeValue;
use crate::hud::glyphs::{self, draw_text};
use crate::hud::received::Picture;
use crate::hud::tv::Call;
use crate::hud::{self, draw::HudFrame, layout, Layout, MfdPage};
use crate::input::View;
use crate::render::camera::SpaceCamera;
use glam::{Quat, Vec2};
use macroquad::prelude::*;

impl FlightSession {
    /// Draws the sky, the battle and the 3D cockpit, and leaves the 2D camera active.
    /// Returns the camera used and the view shown, for what is drawn over them.
    pub(super) fn draw_scene(&mut self, ctx: &mut AppContext, alive: bool) -> (SpaceCamera, View) {
        // --- Camera -----------------------------------------------------------------
        let me = &self.world.ships[self.player.index as usize];
        let radius = self.world.shapes[me.class.0 as usize].radius;
        // After death, keep watching the wreck from outside.
        let view = if alive { self.view } else { View::ChaseManual };
        let (pos, rot) = view_pose(view, me.position, me.rotation, radius, &self.chase);
        // A hit throws the pilot about; whoever watches from outside sits still.
        let shaken = alive && !shows_own_ship(view);
        let shake = self.trauma.shake(&self.world.rules.flight.hits, self.world.time as f32);
        let rot = if shaken { rot * shake } else { rot };
        let aspect = screen_width() / screen_height();
        // A 3D cockpit (no 2D art) keeps its whole design width on narrow screens.
        let fov = if alive && view == View::Cockpit && self.cockpit_model.is_some() && self.cockpit.is_none() {
            cockpit_fov(self.design.x / self.design.y, aspect)
        } else {
            60f32.to_radians()
        };
        let cam = SpaceCamera::new(pos, rot, fov, aspect).with_velocity(me.velocity);
        ctx.renderer.lighting = self.world.rules.flight.lighting;
        let hide = if shows_own_ship(view) { None } else { Some(self.player) };

        // --- Drawing ----------------------------------------------------------------
        // The battle's environment: a sky and fog (atmosphere), a planet (orbit).
        let env = self.world.env.id.as_ref().and_then(|id| self.world.rules.environments.iter().find(|e| &e.id == id));
        ctx.renderer.env_sky = env.and_then(|e| e.sky);
        ctx.renderer.planet = env.and_then(|e| e.planet);
        ctx.renderer.nebula = env.and_then(|e| e.nebula);
        clear_background(match ctx.renderer.env_sky {
            Some(s) => Color::new(s.horizon[0], s.horizon[1], s.horizon[2], 1.0),
            None => BLACK,
        });
        ctx.renderer.draw_sky(&cam, self.seed, self.sun);
        ctx.renderer.draw_world(&ctx.content, &self.world, &self.effects, &cam, self.sun, hide);
        ctx.renderer.draw_glows(&ctx.content, &self.world, &self.effects, &cam, hide, Some(self.player));
        ctx.renderer.draw_arcs(&ctx.content, &self.world, &cam, hide);
        ctx.renderer.draw_portals(&ctx.content, &self.world, &cam);
        ctx.renderer.draw_superweapons(&ctx.content, &self.world, &cam);
        ctx.renderer.draw_jump_outs(&ctx.content, &self.world, &self.effects, &cam);
        ctx.renderer.draw_jump_point(&ctx.content, &self.world, &cam);
        ctx.renderer.draw_open_jump_points(&ctx.content, &self.world, &cam);
        if let (true, View::Cockpit, Some((model, offset))) = (alive, view, &self.cockpit_model) {
            ctx.renderer.draw_cockpit_model(&cam, model, *offset, Quat::IDENTITY, self.sun);
            if let Some(over) = &mut self.overhead {
                // With nobody on the radio its screen is out of sight above the window.
                let (now, calls) = (self.world.time, self.received.row(0).is_some());
                over.place = hud::tv::slid(over.place, calls, (now - over.seen) as f32, over.def.slide);
                over.seen = now;
                let down = hud::tv::console_tilt(self.design, aspect, over.def.rise);
                let tilt = if over.def.tuck > 0.0 {
                    let up = hud::tv::tucked_tilt(self.design, aspect, over.def.tuck);
                    // It starts and stops gently ("smoothstep").
                    let p = over.place * over.place * (3.0 - 2.0 * over.place);
                    up + (down - up) * p
                } else {
                    down
                };
                let turn = Quat::from_rotation_x(tilt);
                // Only while it moves are its instruments placed anew. (A tilt that is not a number
                // yet is different from every other.)
                if over.tilt != tilt {
                    over.tilt = tilt;
                    self.surfaces.extend(over.patches.iter().map(|(name, p)| (name.clone(), p.turned(turn))));
                }
                ctx.renderer.draw_cockpit_model(&cam, &over.model, over.offset, turn, self.sun);
            }
        }
        set_default_camera();
        (cam, view)
    }

    /// The HUD over the world: targeting marks, the cockpit art and its instruments, the
    /// radio panel and the nav marker.
    pub(super) fn draw_hud(&mut self, ctx: &mut AppContext, cam: &SpaceCamera, view: View, alive: bool, screen: Vec2) {
        let in_cockpit = alive && view == View::Cockpit;
        let with_art = in_cockpit && self.cockpit.is_some();
        let custom = in_cockpit && (self.cockpit.is_some() || self.cockpit_model.is_some());
        let nav = self.nav.get(self.nav_index).map(|n| (n.name.as_str(), n.position));
        let default_instruments;
        let (instruments, layout) = if custom {
            (&self.instruments, Layout::new(screen, self.design))
        } else {
            default_instruments = hud::default_instruments();
            (&default_instruments, Layout::new(screen, hud::DESIGN))
        };
        // The turning picture of the target, drawn off screen before anything shows it.
        let target = self.world.get(self.player).and_then(|me| me.target).and_then(|t| self.world.get(t));
        let target_class =
            target.map(|t| self.world.rules.ship(t.class)).filter(|_| alive && custom && self.mfd == MfdPage::Target);
        let target_picture = match (&self.portrait, target_class) {
            // One turn in about ten seconds.
            (Some(p), Some(class)) => p.draw(&mut ctx.renderer, &ctx.content, class, (self.world.time * 0.6) as f32),
            _ => None,
        };
        // A 3D cockpit's anchored instruments are drawn on its surface instead.
        let anchored: std::collections::HashSet<String> = if in_cockpit && !with_art {
            self.anchors.keys().chain(self.surfaces.keys()).cloned().collect()
        } else {
            Default::default()
        };
        // Whoever is talking on the radio takes the MFD's place for a while.
        let picture = self.received.picture();
        if let Some(p) = picture {
            self.comms.load(&ctx.content, &self.world.rules, p.speaker);
        }
        // On the radio's screen the face stays as long as the words do.
        let messages = &self.world.rules.flight.messages;
        let panel = messages.tv;
        let words = panel.and_then(|_| self.received.row(0));
        let speaker = self.received.row_speaker(0);
        if words.is_some() {
            self.comms.load(&ctx.content, &self.world.rules, speaker);
        }
        let talk = picture.map(|p| self.comms.talk(p, self.world.time));
        let call = words.map(|(words, from)| {
            let shown = Picture { speaker, from, until: from + f64::from(messages.text) };
            let within = messages.text_waiting.unwrap_or(messages.text);
            Call { words, talk: self.comms.talk(shown, self.world.time), within }
        });
        // Without an MFD (its panel is hidden, or the craft is gone) it is a small panel.
        let on_mfd = alive && instruments.contains_key("mfd") && !(custom && self.hide.iter().any(|h| h == "mfd"));
        let frame = HudFrame {
            world: &self.world,
            player: self.player,
            camera: cam,
            layout,
            instruments,
            mfd: self.mfd,
            nav,
            messages: &self.messages,
            received: &self.received,
            talk,
            tv: panel.is_some(),
            call,
            now: self.world.time,
            glass: !with_art,
            backdrops: !custom,
            forward_view: alive && matches!(view, View::Cockpit | View::Forward | View::Chase),
            anchored: &anchored,
            text_scale: 1.0,
            // The built-in layout has no painted rings to match: the engine's own look.
            ship_status: if custom { self.ship_status_look } else { Default::default() },
            // Field by field (not a `&self` method), so `instrument_targets` can still be
            // borrowed mutably while the frame lives.
            craft_image: craft_image(
                with_art.then_some(self.cockpit.as_ref()).flatten(),
                self.ship_status_look.craft_art,
                self.design,
                self.silhouette.as_ref(),
            ),
            art: custom.then_some(&self.art),
            gauges: if custom { self.gauges } else { GaugeValue::DEFAULT },
            hide: if custom { &self.hide } else { &[] },
            screen_picture: custom && self.portrait.is_some(),
            target_picture,
            harm: in_cockpit.then_some(hud::draw::Harm {
                trauma: &self.trauma,
                breaks: &self.breaks,
                faults: &self.faults,
                noise: self.comms.noise(),
            }),
        };
        if alive && !anchored.is_empty() {
            let offset = self.cockpit_model.as_ref().map(|(_, o)| *o).unwrap_or_default();
            let grids: Vec<(&String, layout::Patch)> = self
                .anchors
                .iter()
                .filter(|(name, _)| !self.surfaces.contains_key(*name))
                .map(|(name, a)| (name, layout::Patch::from_anchor(a, offset, 6)))
                .collect();
            let patches: Vec<(&str, &layout::Patch)> =
                self.surfaces.iter().chain(grids.iter().map(|(n, p)| (*n, p))).map(|(n, p)| (n.as_str(), p)).collect();
            draw_patches(&frame, &patches, &mut self.instrument_targets, cam, screen);
        }
        hud::draw::draw_targeting(&frame);
        if alive {
            hud::draw::draw_flash(&self.trauma, self.world.rules.flight.hits.flash, screen);
        }
        if let (true, Some(tex)) = (with_art, &self.cockpit) {
            hud::draw::draw_cockpit(tex, layout);
            if let Some(def) = &self.cockpit_wide {
                hud::draw::draw_side_bands(layout, def, self.wide_art[0].as_ref(), self.wide_art[1].as_ref());
            }
        }
        if alive {
            hud::draw::draw_instruments(&frame);
        }
        // The radio's screen, where no cockpit has it. It shows the speaker too.
        let in_console = custom && instruments.contains_key("comms");
        if let (Some([x, y, w, h]), Some(call), false) = (panel, call, in_console) {
            let r = [x * screen.x, y * screen.y, w * screen.x, h * screen.y];
            hud::draw::draw_comms_panel(r, call, self.world.time);
        }
        if let Some(talk) = talk.filter(|_| !on_mfd && call.is_none()) {
            // Top left, under the status line, and below the message list while that is open.
            let look = &self.world.rules.flight.messages.log;
            let list = self.message_box.since(get_time(), look.time).map(|_| hud::draw::log_rect(look, screen));
            let h = (screen.y * 0.2).clamp(90.0, 220.0);
            let y = list.map_or(screen.y * 0.09, |r| r[1] + r[3] + 8.0);
            hud::draw::draw_talk([12.0, y, h * 4.0 / 3.0, h], &talk, 1.0);
        }
        // Nav point marker.
        if let Some((name, p)) = nav {
            if let Some(s) = cam.project(p, screen) {
                draw_poly_lines(s.x, s.y, 4, 8.0, 45.0, 1.5, SKYBLUE);
                draw_text(&name.to_uppercase(), s.x + 10.0, s.y, 16.0, SKYBLUE);
            }
        }
    }

    /// The list of received messages, while it is open.
    pub(super) fn draw_message_box(&self, screen: Vec2) {
        let look = &self.world.rules.flight.messages.log;
        if let Some(since) = self.message_box.since(get_time(), look.time).filter(|_| !self.debrief_shown()) {
            let page = self.message_box.page();
            let rules = &self.world.rules;
            hud::draw::draw_log(rules, &self.received, page, self.world.time, since, screen);
        }
    }

    /// The lines of text over the battle: the caption, what became of the craft, the
    /// wingman menu, the pause and the debrief.
    pub(super) fn draw_banners(&self, view: View, alive: bool, departed: bool, screen: Vec2) {
        let caption = format!(
            "{} - {:?} view{}",
            self.scenario_title,
            view,
            if self.mouse_flight { " - mouse flight" } else { "" }
        );
        hud::draw::draw_caption(&caption, false);
        if departed {
            draw_centered("JUMPED TO HYPERSPACE", screen.y * 0.4, 40.0, SKYBLUE);
            if !self.captured.is_empty() {
                draw_centered(&format!("Captured: {}", self.captured.join(", ")), screen.y * 0.4 + 36.0, 24.0, GOLD);
            }
            if self.mission.is_none() {
                draw_centered("Enter: fly again    Esc: menu", screen.y * 0.4 + 70.0, 22.0, WHITE);
            }
        } else if !alive {
            draw_centered("SHIP DESTROYED", screen.y * 0.4, 40.0, RED);
            // (After a mission the debrief says what the keys do.)
            if self.between_craft() {
                draw_centered("Another craft of the squadron is yours", screen.y * 0.4 + 40.0, 22.0, WHITE);
            }
            if self.mission.is_none() {
                draw_centered("Enter: try again    Esc: menu", screen.y * 0.4 + 40.0, 22.0, WHITE);
            }
        }
        if let Some(menu) = &self.radio_menu {
            let ink = Color::new(0.35, 1.0, 0.45, 0.9);
            let rows = menu.rows(&self.world, self.player, self.radio_silence);
            let title = menu.title(&self.world);
            let line = |r: &super::radio_menu::Row| format!("{}  {}", r.digit, r.label);
            // Wide enough for the longest row (a taunt is a sentence).
            let widest = rows.iter().map(|r| glyphs::width(&line(r), 20.0)).fold(0.0, f32::max);
            let w = (widest + 32.0).max(300.0).min(screen.x - 20.0);
            let h = 34.0 + rows.len().max(1) as f32 * 26.0;
            let (x, y) = (screen.x * 0.5 - w * 0.5, screen.y * 0.18);
            draw_rectangle(x, y, w, h, Color::new(0.0, 0.06, 0.02, 0.85));
            draw_rectangle_lines(x, y, w, h, 1.5, Color::new(0.35, 1.0, 0.45, 0.8));
            draw_text(&title, x + 12.0, y + 24.0, 22.0, Color::new(0.35, 1.0, 0.45, 1.0));
            if rows.is_empty() {
                let none = if menu.page == super::radio_menu::Page::Taunts { "No taunts" } else { "No wingmen" };
                draw_text(none, x + 16.0, y + 50.0, 20.0, ink);
            }
            for (i, r) in rows.iter().enumerate() {
                let c = if i == menu.row { WHITE } else { ink };
                draw_text(&line(r), x + 16.0, y + 50.0 + i as f32 * 26.0, 20.0, c);
            }
        }
        if self.paused {
            draw_centered("PAUSED (P)", screen.y * 0.3, 36.0, YELLOW);
        }
        let key = self.jump_key.as_deref().unwrap_or("H");
        // In a jump point, before anything is decided: this is where it can leave.
        let undecided = self.mission.as_ref().is_none_or(|m| m.debrief.is_none() && !m.secured);
        let me = self.world.get(self.player);
        if me.is_some_and(|s| s.hyperspace.is_none())
            && undecided
            && self.world.jump_rules().is_some()
            && self.world.may_jump(self.player)
        {
            draw_centered(&format!("Press {key} to jump out"), screen.y * 0.22 + 34.0, 22.0, LIGHTGRAY);
        }
        // Something to be taken off a stopped craft: how near, and how long (`inspect:`).
        if let Some(hint) = self.mission.as_ref().and_then(|m| m.inspection_hint(&self.world)) {
            draw_centered(&hint, screen.y * 0.22, 24.0, YELLOW);
        }
        let how_to_leave = |verdict: &str| {
            let sky = self.world.sky_exit().is_some();
            let here = self.world.may_jump(self.player);
            leave_line(verdict, self.enemies_holding(), here, sky, key)
        };
        // Won, and it goes on: whoever stays does so of their own free will.
        if self.mission.as_ref().is_some_and(|m| m.secured && m.debrief.is_none() && !m.player_out(&self.world)) {
            draw_centered(&how_to_leave("MISSION ACCOMPLISHED"), screen.y * 0.22 + 34.0, 22.0, LIGHTGRAY);
        }
        if let Some(d) = self.mission.as_ref().and_then(|m| m.debrief.as_ref()) {
            if self.debrief_shown() {
                draw_debrief(d, screen, self.test.is_some());
            } else {
                // The result is in; the battle plays on until the debrief.
                let left = self.debrief_wait_left().ceil();
                let verdict = match d.result.as_str() {
                    "win" => "MISSION ACCOMPLISHED",
                    "lose" => "MISSION FAILED",
                    "killed" => "YOUR CRAFT WAS DESTROYED",
                    _ => "MISSION ENDED",
                };
                if self.enemies_holding() > 0 {
                    // The fight goes on: the verdict large at first, then only a line.
                    let large = self.world.time - self.decided_at < 6.0;
                    if large {
                        draw_centered(verdict, screen.y * 0.22, 36.0, YELLOW);
                    }
                    draw_centered(&how_to_leave(verdict), screen.y * 0.22 + 34.0, 22.0, LIGHTGRAY);
                    return;
                }
                draw_centered(verdict, screen.y * 0.22, 36.0, YELLOW);
                draw_centered(
                    &format!("Debrief in {left:.0} s  (Enter: now)"),
                    screen.y * 0.22 + 34.0,
                    22.0,
                    LIGHTGRAY,
                );
            }
        }
    }

    /// The cockpit layout editor's outline and help bar, while it is open.
    pub(super) fn draw_layout_editor(&self, cam: &SpaceCamera, screen: Vec2) {
        if let Some(ed) = &self.editor {
            let name = hud::draw::INSTRUMENTS[ed.selected];
            let gold = Color::new(1.0, 0.8, 0.2, 1.0);
            match self.anchors.get(name) {
                Some(a) => {
                    let offset = self.cockpit_model.as_ref().map(|(_, o)| *o).unwrap_or_default();
                    let c = layout::anchor_corners(a, offset);
                    let pts: Vec<Option<Vec2>> =
                        c.iter().map(|p| cam.project(cam.position + cam.rotation * *p, screen)).collect();
                    for k in 0..4 {
                        if let (Some(p), Some(q)) = (pts[k], pts[(k + 1) % 4]) {
                            draw_line(p.x, p.y, q.x, q.y, 2.0, gold);
                        }
                    }
                }
                None => {
                    if let Some(r) = self.instruments.get(name) {
                        let r = Layout::new(screen, self.design).rect(*r);
                        draw_rectangle_lines(r[0], r[1], r[2], r[3], 2.0, gold);
                        draw_rectangle(r[0] + r[2] - 6.0, r[1] + r[3] - 6.0, 12.0, 12.0, gold);
                    }
                }
            }
            draw_rectangle(0.0, 0.0, screen.x, 54.0, Color::new(0.0, 0.0, 0.0, 0.7));
            draw_text(&format!("COCKPIT LAYOUT: {name}"), 12.0, 22.0, 22.0, gold);
            draw_text(&ed.message, 12.0, 44.0, 18.0, WHITE);
        }
    }

    /// What lies over everything else: the pause menu, the keys help and the condition
    /// console.
    pub(super) fn draw_menus(&self, ctx: &AppContext, screen: Vec2) {
        // With the menu open, where to point a tablet and the code to type. (Not during the
        // fight: the console is always on, and most players have no tablet.)
        if let Some(server) = ctx.console.as_ref().filter(|_| self.menu_open) {
            let hint = format!("CONSOLE  {}   CODE {}", server.url, server.code);
            // One line above the view caption in the bottom-left corner.
            draw_text(&hint, 12.0, screen.y - 36.0, 18.0, Color::new(0.5, 0.9, 0.6, 0.85));
        }
        if self.menu_open {
            draw_rectangle(0.0, 0.0, screen.x, screen.y, Color::new(0.0, 0.0, 0.0, 0.6));
            draw_centered("MENU", screen.y * 0.35, 40.0, WHITE);
            let back = if self.test.is_some() { "editor" } else { "launcher" };
            draw_centered(
                &format!("Esc  resume      R  restart      K  controls      L  back to {back}"),
                screen.y * 0.35 + 44.0,
                22.0,
                LIGHTGRAY,
            );
            if self.leaving_costs_the_craft() {
                let warning = "Not at a jump point: leaving now (L) gives up your craft";
                draw_centered(warning, screen.y * 0.35 + 120.0, 20.0, ORANGE);
            }
            let pad = "Pad:  B  resume      X  restart      Y  controls      Back  leave";
            draw_centered(pad, screen.y * 0.35 + 68.0, 18.0, GRAY);
            draw_centered("?  or  Shift+F1   every key, grouped", screen.y * 0.35 + 94.0, 18.0, GRAY);
            let simple = self.world.get(self.player).is_some_and(|s| s.simple_physics);
            let physics = format!("Physics: {}", if simple { "Simple" } else { "Realistic" });
            draw_centered(&physics, screen.y * 0.35 + 172.0, 18.0, LIGHTGRAY);
            if self.test.is_some() {
                let line = "Test flight:  O  shows or hides the orders and waves";
                draw_centered(line, screen.y * 0.35 + 146.0, 18.0, SKYBLUE);
            }
        }
        if self.help_open {
            draw_help(&ctx.bindings, screen);
        }
        if let Some(text) = &self.cond {
            let levels = &self.world.rules.difficulty_levels;
            let answer = match &self.mission {
                Some(m) if !text.trim().is_empty() => m.evaluate(&self.world, text, levels),
                Some(_) => Ok("(type a condition, e.g. alive(player) and time > 30s)".into()),
                None => Err("no mission: conditions belong to missions".into()),
            };
            let (x, y, w) = (20.0, screen.y - 120.0, screen.x - 40.0);
            draw_rectangle(x, y, w, 96.0, Color::new(0.0, 0.0, 0.0, 0.85));
            draw_rectangle_lines(x, y, w, 96.0, 1.0, SKYBLUE);
            draw_text(
                "CONDITION CONSOLE  (`  or Esc to close; the battle is paused)",
                x + 10.0,
                y + 22.0,
                18.0,
                SKYBLUE,
            );
            let caret = if (get_time() * 2.0) as i64 % 2 == 0 { "_" } else { " " };
            draw_text(&format!("> {text}{caret}"), x + 10.0, y + 52.0, 22.0, WHITE);
            match answer {
                Ok(v) => draw_text(&format!("= {v}"), x + 10.0, y + 82.0, 22.0, GREEN),
                Err(e) => draw_text(&e, x + 10.0, y + 82.0, 18.0, ORANGE),
            };
        }
    }

    /// The test flight's look behind the scenes: what each group is doing and which waves
    /// have come. Not under the menu, the keys' help or the debrief.
    pub(super) fn draw_test_view(&self, screen: Vec2) {
        let Some(run) = self.mission.as_ref().filter(|_| self.test == Some(true)) else { return };
        if self.menu_open || self.help_open || self.debrief_shown() {
            return;
        }
        let mut lines =
            vec![(format!("TEST FLIGHT  {}:{:02}", self.world.time as u32 / 60, self.world.time as u32 % 60), SKYBLUE)];
        for g in run.groups_now(&self.world).into_iter().filter(|g| !g.name.starts_with("squadron")) {
            let line = match (g.arrived, g.left) {
                (false, _) => (format!("{}: not here yet", g.name), GRAY),
                (true, 0) => (format!("{}: none left of {}", g.name, g.entered), GRAY),
                (true, n) => {
                    let near = g.nearest.map_or(String::new(), |d| format!(", {:.1} km", d / 1000.0));
                    let doing = if g.doing.is_empty() { String::new() } else { format!(": {}", g.doing) };
                    (format!("{} {n}/{}{doing}{near}", g.name, g.entered), WHITE)
                }
            };
            lines.push(line);
        }
        for w in run.waves_now() {
            let come = match w.come {
                0 => ("not yet".to_string(), GRAY),
                1 => ("has come".to_string(), WHITE),
                n => (format!("has come {n} times"), WHITE),
            };
            lines.push((format!("wave {} ({}): {}", w.number, w.group, come.0), come.1));
        }
        // What does not fit on the screen is counted, not cut.
        let fit = ((screen.y * 0.5) / 18.0) as usize;
        if lines.len() > fit {
            let more = lines.len() + 1 - fit;
            lines.truncate(fit - 1);
            lines.push((format!("and {more} more"), GRAY));
        }
        let wide = lines.iter().map(|(l, _)| glyphs::width(l, 16.0)).fold(0.0, f32::max) + 20.0;
        let (x, y) = (screen.x - wide - 8.0, 40.0);
        draw_rectangle(x, y, wide, lines.len() as f32 * 18.0 + 10.0, Color::new(0.0, 0.02, 0.05, 0.7));
        for (k, (line, colour)) in lines.iter().enumerate() {
            draw_text(line, x + 10.0, y + 19.0 + k as f32 * 18.0, 16.0, *colour);
        }
    }
}
