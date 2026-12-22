//! # Before and after a battle: the briefing and the debriefing
//!
//! A campaign with a screen set can put a screen on either side of its battles
//! (`campaign.briefing_screen`, `campaign.debriefing_screen`), as the original does. The
//! prompt that starts a battle then opens the **briefing** first: what the mission is and
//! who will be there. `battle(launch)` flies it; `battle(abort)` goes back to the prompt.
//! Afterwards the **debriefing** tells how it went and what it changed.
//!
//! Both screens are ordinary ones (`screens.<id>`): this module only holds what they show.

use super::*;
use crate::app::CampaignCarry;
use crate::content::mission::{MissionDef, StandIn};
use crate::content::rules::Ruleset;

/// Some of the craft in a battle: one role of its mission.
#[derive(Debug, Clone, PartialEq)]
pub struct Force {
    /// The class it is shown as (the first a role can send).
    pub class: String,
    pub name: String,
    /// The fewest and the most that come.
    pub count: (u32, u32),
    pub hostile: bool,
}

impl Force {
    /// `RAIDER`, `RAIDER x3`, `RAIDER x2-4`.
    pub(super) fn caption(&self) -> String {
        let name = self.name.to_uppercase();
        match self.count {
            (a, b) if a != b => format!("{name} x{a}-{b}"),
            (1, _) => name,
            (n, _) => format!("{name} x{n}"),
        }
    }
}

/// A battle waiting on the briefing screen.
pub struct Briefing {
    /// What starts it; `None` in a preview (`--screen <the briefing screen>`).
    pub next: Option<Next>,
    pub mission: String,
    pub title: String,
    pub text: String,
    pub forces: Vec<Force>,
}

/// What the debriefing screen says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Debriefing {
    pub result: String,
    pub text: String,
}

/// The mission a campaign battle flies: the pack's, with the campaign object standing in
/// for its protected role, and sized for a planned raid.
pub fn mission_of(
    rules: &Ruleset,
    mission: &str,
    stand_in: Option<&StandIn>,
    carry: &CampaignCarry,
) -> Result<MissionDef, String> {
    let m = rules.missions.iter().find(|m| m.id == mission).ok_or(format!("no mission '{mission}'"))?;
    let m = match stand_in {
        Some(s) => m.with_stand_in(s)?,
        None => m.clone(),
    };
    Ok(match &carry.size {
        Some((ships, escort)) => m.with_size(*ships, escort.as_deref()),
        None => m,
    })
}

/// Who will be there: the player's craft, then the mission's roles, those of one class
/// and side together. `stances` are the campaign's relations, which override the factions'
/// own hostility.
pub fn forces(rules: &Ruleset, m: &MissionDef, ship: Option<&str>, stances: &[(String, bool)]) -> Vec<Force> {
    let mut out: Vec<Force> = Vec::new();
    let me = ship.and_then(|s| rules.ship_id(s));
    if let Some(id) = me {
        let s = rules.ship(id);
        out.push(Force { class: s.id.clone(), name: s.name.clone(), count: (1, 1), hostile: false });
    }
    for role in &m.roles {
        let Some(id) = role.classes.iter().find_map(|c| rules.ship_id(c)) else { continue };
        let ship = rules.ship(id);
        let faction = role.faction.as_deref().and_then(|f| rules.faction_id(f)).unwrap_or(ship.faction);
        let hostile = stances
            .iter()
            .find(|(f, _)| rules.faction_id(f) == Some(faction))
            .map(|(_, h)| *h)
            .unwrap_or_else(|| me.is_none_or(|me| rules.hostile(rules.ship(me).faction, faction)));
        match out.iter_mut().find(|f| f.class == ship.id && f.hostile == hostile) {
            Some(f) => f.count = (f.count.0 + role.count.0, f.count.1 + role.count.1),
            None => out.push(Force { class: ship.id.clone(), name: ship.name.clone(), count: role.count, hostile }),
        }
    }
    out
}

/// Cells for `n` pictures in the rectangle `r` (x, y, w, h): as square as they can be, a
/// short last row centred.
pub fn cells(r: [f32; 4], n: usize) -> Vec<[f32; 4]> {
    // The number of columns whose cells hold the largest square.
    let side = |cols: usize| {
        let rows = n.div_ceil(cols);
        (r[2] / cols as f32).min(r[3] / rows as f32)
    };
    let cols = (1..=n).max_by(|a, b| side(*a).total_cmp(&side(*b)).then(b.cmp(a))).unwrap_or(1);
    let rows = n.div_ceil(cols).max(1);
    let (w, h) = (r[2] / cols as f32, r[3] / rows as f32);
    (0..n)
        .map(|k| {
            let (col, row) = (k % cols, k / cols);
            let in_row = if row + 1 == rows { n - row * cols } else { cols };
            let left = r[0] + (r[2] - in_row as f32 * w) * 0.5;
            [left + col as f32 * w, r[1] + row as f32 * h, w, h]
        })
        .collect()
}

/// The debriefing's text: the mission's own words, the figures, then what the campaign
/// noted because of it.
fn debrief_text(report: &BattleReport, notes: &[String]) -> String {
    let mut lines = Vec::new();
    if !report.text.is_empty() {
        lines.push(report.text.clone());
        lines.push(String::new());
    }
    let s = report.seconds.max(0.0) as u32;
    lines.push(format!("Destroyed: {}   Lost: {}   Time: {}:{:02}", report.kills, report.losses, s / 60, s % 60));
    for (what, met) in &report.optional {
        lines.push(format!("{}: {}", what.replace('_', " "), if *met { "done" } else { "not done" }));
    }
    lines.extend(notes.iter().cloned());
    lines.join("\n")
}

/// A result in words.
fn result_title(result: &str) -> &'static str {
    match result {
        "win" => "MISSION ACCOMPLISHED",
        "lose" => "MISSION FAILED",
        "killed" => "YOUR CRAFT WAS DESTROYED",
        "draw" => "MISSION ENDED",
        _ => "LEFT THE BATTLE",
    }
}

impl StrategyScreen {
    /// Whether screen `id` can be shown now: it exists, and the set is not switched off
    /// for the testbed's layout.
    fn has_screen(&self, rules: &Ruleset, id: Option<&str>) -> bool {
        !self.testbed && self.history.is_some() && id.is_some_and(|id| rules.screens.iter().any(|s| s.id == id))
    }

    /// A battle about to start waits on the briefing screen, if the campaign has one;
    /// anything else (and any battle without one) goes ahead.
    pub(super) fn brief(&mut self, rules: &Ruleset, def: &StrategyDef, next: Next) -> Next {
        let Next::CampaignBattle { mission, ship, stances, stand_in, carry, .. } = &next else { return next };
        let Some(screen) = rules.briefing_screen.clone().filter(|s| self.has_screen(rules, Some(s))) else {
            return next;
        };
        // A mission that cannot be made is refused where battles start, with its message.
        let Ok(m) = mission_of(rules, mission, stand_in.as_ref(), carry) else { return next };
        let forces = forces(rules, &m, ship.as_deref(), stances);
        let (mission, title, text) = (mission.clone(), m.name.clone(), self.brief_text(def, &m, &forces));
        self.briefing = Some(Briefing { next: Some(next), mission, title, text, forces });
        self.text_of.clear();
        if let Some(h) = self.history.as_mut() {
            h.push(&screen);
        }
        Next::Stay
    }

    /// `--screen <the briefing screen>`: something to show on it, the first raid's mission.
    pub(super) fn preview_briefing(&mut self, rules: &Ruleset, def: &StrategyDef) {
        let Some(m) = def.raids.first().and_then(|r| rules.missions.iter().find(|m| m.id == r.mission)) else {
            return;
        };
        let ship = self.campaign.craft.first().map(|c| def.hulls[c.hull].id.as_str());
        let forces = forces(rules, m, ship, &[]);
        let text = self.brief_text(def, m, &forces);
        self.briefing = Some(Briefing { next: None, mission: m.id.clone(), title: m.name.clone(), text, forces });
    }

    /// The mission's briefing with the names of this battle: where it is, which base is
    /// attacked, what is in the way.
    fn brief_text(&self, def: &StrategyDef, m: &MissionDef, forces: &[Force]) -> String {
        let c = &self.campaign;
        let nearest = |p: [f32; 2]| {
            let d = |q: [f32; 2]| (q[0] - p[0]).hypot(q[1] - p[1]);
            (0..c.systems.len()).min_by(|&a, &b| d(c.systems[a].pos).total_cmp(&d(c.systems[b].pos)))
        };
        let contact = match self.flying {
            Some(PendingBattle::Contact(id)) => c.contacts.iter().find(|x| x.id == id),
            _ => None,
        };
        let base = contact.and_then(|x| x.target_base).and_then(|b| c.bases.get(b)).or(c.bases.get(self.base));
        let system = match self.flying {
            Some(PendingBattle::Contact(_)) => contact.and_then(|x| nearest(x.pos)),
            Some(PendingBattle::Convoy(v)) => c.logistics.convoys.get(v).and_then(|x| nearest(x.pos)),
            Some(PendingBattle::Strike(f)) => c.logistics.facilities.get(f).map(|x| x.system),
            Some(PendingBattle::Survey(s)) => c.logistics.surveys.get(s).map(|x| x.system),
            Some(PendingBattle::Story) | None => base.map(|b| b.system),
        };
        m.brief(&|key| match key {
            "system" => system.map(|s| c.systems[s].name.clone()),
            "base" => base.map(|b| b.name.clone()),
            "enemy" => forces.iter().find(|f| f.hostile).map(|f| f.name.clone()),
            "raid" => contact.map(|x| def.raids[x.raid].name.clone()),
            _ => None,
        })
    }

    /// `battle(launch)`: flies the battle the briefing is about.
    pub(super) fn launch(&mut self) -> Option<Next> {
        let b = self.briefing.take()?;
        self.leave_screen();
        b.next
    }

    /// `battle(abort)`: back to the prompt the battle was started from. Returns whether
    /// there was a briefing to leave.
    pub(super) fn abort(&mut self) -> bool {
        let Some(b) = self.briefing.take() else { return false };
        self.flying_craft = None;
        match self.flying.take() {
            Some(PendingBattle::Contact(id)) => self.battle = Some(id),
            Some(PendingBattle::Convoy(v)) => self.convoy = Some(v),
            Some(PendingBattle::Story) => self.offer = Some(b.mission),
            Some(PendingBattle::Strike(f)) => self.strike = Some(f),
            Some(PendingBattle::Survey(s)) => self.survey = Some(s),
            None => {}
        }
        self.leave_screen();
        true
    }

    fn leave_screen(&mut self) {
        if let Some(h) = self.history.as_mut() {
            h.back();
        }
    }

    /// Opens the debriefing screen after a battle, in place of the result's notice.
    /// `noted` is how many messages the campaign had before the result was applied.
    pub(super) fn debrief(&mut self, rules: &Ruleset, report: &BattleReport, noted: usize) {
        let Some(screen) = rules.debriefing_screen.clone().filter(|s| self.has_screen(rules, Some(s))) else {
            return;
        };
        let notes: Vec<String> = self.campaign.messages.iter().skip(noted).map(|m| m.text.clone()).collect();
        self.debriefing =
            Debriefing { result: result_title(&report.result).into(), text: debrief_text(report, &notes) };
        self.banner = None;
        self.text_of.clear();
        if let Some(h) = self.history.as_mut() {
            h.push(&screen);
        }
    }

    /// The briefing's battle display (`kind: map, source: battle`): our side's craft on the
    /// left third, the other side's on the rest, each class as its picture (`markers:
    /// {<class>: image}`) or, without one, its turning model.
    pub(super) fn draw_forces(
        &mut self,
        ctx: &AppContext,
        wd: &crate::content::screens::WidgetDef,
        layout: &crate::hud::Layout,
        pack: usize,
        top: bool,
    ) {
        let Some(b) = self.briefing.as_ref() else { return };
        let r = wd.rect;
        // (Cloned so that `self` is free for the image cache below.)
        let (theirs, ours): (Vec<Force>, Vec<Force>) = b.forces.iter().cloned().partition(|f| f.hostile);
        let split = if theirs.is_empty() { 1.0 } else { 0.34 };
        let left = [r[0], r[1], r[2] * split, r[3]];
        let right = [r[0] + r[2] * split, r[1], r[2] * (1.0 - split), r[3]];
        for (side, area) in [(ours, left), (theirs, right)] {
            for (f, cell) in side.iter().zip(cells(area, side.len())) {
                // The caption's line at the cell's foot, the picture above it.
                let line = 16.0;
                let room = [cell[0] + 4.0, cell[1] + 4.0, cell[2] - 8.0, cell[3] - line - 8.0];
                let picture = wd.markers.iter().find(|(c, _)| *c == f.class).map(|(_, i)| i.clone());
                let tex = picture.and_then(|i| self.image_keyed(ctx, &i, pack, i.starts_with("original:")));
                if let Some(tex) = tex {
                    // Its own size in the design space, smaller if the cell is.
                    let k = (room[2] / tex.width()).min(room[3] / tex.height()).min(1.0);
                    let (w, h) = (tex.width() * k, tex.height() * k);
                    let d = layout.rect([room[0] + (room[2] - w) * 0.5, room[1] + (room[3] - h) * 0.5, w, h]);
                    let size = DrawTextureParams { dest_size: Some(vec2(d[2], d[3])), ..Default::default() };
                    draw_texture_ex(&tex, d[0], d[1], WHITE, size);
                } else if let (true, Some(id)) = (top, ctx.content.rules.ship_id(&f.class)) {
                    let spin = (get_time() * wd.spin.to_radians() as f64) % std::f64::consts::TAU;
                    self.views.push(view3d::View {
                        subject: view3d::Subject::Class(id),
                        zoom: wd.zoom,
                        rect: layout.rect(room),
                        yaw: spin as f32,
                        pitch: wd.pitch.to_radians(),
                    });
                }
                let at = [cell[0] + cell[2] * 0.5, cell[1] + cell[3] - line * 0.5];
                self.caption(&ctx.ui, wd, &f.caption(), at, layout);
            }
        }
    }

    /// One centred line at the design point `at`, in the widget's font or the skin's.
    pub(super) fn caption(
        &mut self,
        ui: &Ui,
        wd: &crate::content::screens::WidgetDef,
        s: &str,
        at: [f32; 2],
        layout: &crate::hud::Layout,
    ) {
        let colour = wd.colour.map(|c| Color::new(c[0], c[1], c[2], c[3]));
        if let Some(sheet) = wd.font.as_deref().and_then(|f| ui.sheet(f)) {
            self.glyphs.clear();
            text::draw_text(&sheet.face(), s, at[0] as i32, at[1] as i32, text::Align::Centre, false, &mut self.glyphs);
            ui.draw_glyphs(sheet, &self.glyphs, layout, colour.unwrap_or(WHITE));
        } else {
            let size = wd.size * layout.scale;
            let p = layout.rect([at[0], at[1], 0.0, 0.0]);
            ui.text_in(
                s,
                p[0] - ui.measure(s, size) * 0.5,
                p[1] + size * 0.35,
                size,
                colour.unwrap_or(ui.colour("text")),
            );
        }
    }

    /// A `text` widget with a `value:`: the live text wrapped in its rectangle, scrolled by
    /// the wheel over it or by `list(text_up)` / `list(text_down)`.
    pub(super) fn draw_live_text(
        &mut self,
        ui: &Ui,
        wd: &crate::content::screens::WidgetDef,
        s: &str,
        layout: &crate::hud::Layout,
        input: &Input,
    ) {
        if self.text_of != s {
            self.text_of = s.to_string();
            self.text_line = 0;
        }
        let r = layout.rect(wd.rect);
        if input.wheel != 0.0 && widgets::contains(r, input.mouse) {
            self.text_line = if input.wheel > 0.0 { self.text_line.saturating_sub(1) } else { self.text_line + 1 };
        }
        let colour = wd.colour.map(|c| Color::new(c[0], c[1], c[2], c[3]));
        let (lines, fit) = if let Some(sheet) = wd.font.as_deref().and_then(|f| ui.sheet(f)) {
            self.glyphs.clear();
            let rect = wd.rect.map(|v| v as i32);
            let size = text::draw_text_from(&sheet.face(), s, rect, self.text_line, &mut self.glyphs);
            ui.draw_glyphs(sheet, &self.glyphs, layout, colour.unwrap_or(WHITE));
            size
        } else {
            let size = wd.size * layout.scale;
            let step = size * 1.3;
            let fit = (r[3] / step) as usize;
            let lines = widgets::wrap(s, r[2], &|t| ui.measure(t, size));
            for (i, l) in lines.iter().skip(self.text_line).take(fit).enumerate() {
                ui.text_in(l, r[0], r[1] + size + i as f32 * step, size, colour.unwrap_or(ui.colour("text")));
            }
            (lines.len(), fit)
        };
        self.text_line = self.text_line.min(lines.saturating_sub(fit));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_force_says_how_many_come() {
        let f = |count| Force { class: "r".into(), name: "Raider".into(), count, hostile: true }.caption();
        assert_eq!((f((1, 1)), f((3, 3)), f((2, 4))), ("RAIDER".into(), "RAIDER x3".into(), "RAIDER x2-4".into()));
    }

    #[test]
    fn cells_are_as_square_as_they_can_be_and_stay_inside() {
        assert!(cells([0.0, 0.0, 10.0, 10.0], 0).is_empty());
        assert_eq!(cells([0.0, 0.0, 30.0, 10.0], 3)[2], [20.0, 0.0, 10.0, 10.0], "a wide box: one row");
        assert_eq!(cells([0.0, 0.0, 10.0, 30.0], 3)[2], [0.0, 20.0, 10.0, 10.0], "a tall one: one column");
        // Three in a square: two by two, the last one centred.
        assert_eq!(cells([0.0, 0.0, 20.0, 20.0], 3)[2], [5.0, 10.0, 10.0, 10.0]);
    }

    #[test]
    fn the_debriefing_lists_the_figures_the_objectives_and_the_consequences() {
        let report = BattleReport {
            result: "win".into(),
            text: "Well flown.".into(),
            kills: 4,
            losses: 1,
            seconds: 125.9,
            optional: vec![("save_the_tug".into(), true), ("no_losses".into(), false)],
            ..Default::default()
        };
        assert_eq!(
            debrief_text(&report, &["Salvage: 2 scrap".into()]),
            "Well flown.\n\nDestroyed: 4   Lost: 1   Time: 2:05\nsave the tug: done\nno losses: not done\nSalvage: 2 scrap"
        );
        assert_eq!(result_title("retreat"), "LEFT THE BATTLE");
    }
}
