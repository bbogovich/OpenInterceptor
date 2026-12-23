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
/// for its protected role, sized for a planned raid, and with the capital ships that are there.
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
    let m = match &carry.size {
        Some((ships, escort)) => m.with_size(*ships, escort.as_deref()),
        None => m,
    };
    let m = m.with_ships(carry.attacked.as_ref(), &carry.escorts, None)?;
    let mates: Vec<(String, String)> = carry.squadron.iter().map(|m| (m.class.clone(), m.name.clone())).collect();
    Ok(m.with_squadron(&mates))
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

/// Space around a picture and its caption in a cell, design units.
const GAP: f32 = 4.0;

/// The cells of `n` pictures in the rectangle `r` (x, y, w, h), in `cols` columns; a short
/// last row is centred.
fn grid(r: [f32; 4], n: usize, cols: usize) -> Vec<[f32; 4]> {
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

/// A picture's place on the battle display and its caption's lines under it.
#[derive(Debug, PartialEq)]
struct Slot {
    room: [f32; 4],
    /// Each line with the middle of its place.
    lines: Vec<(String, [f32; 2])>,
}

/// Places a side's pictures in `r` with their captions wrapped to their own cells, so that
/// neighbours never run into each other. Of the possible numbers of columns it takes the one
/// that leaves the largest pictures; one whose cells are too narrow for a word is taken only
/// when all are. The captions get room for `least` lines or more. `width` measures a text, `line` is a line's height.
///
/// (Rust: `&dyn Fn` is a borrowed closure of any kind, so that a test can measure without a
/// font.)
fn arrange(r: [f32; 4], captions: &[String], line: f32, least: usize, width: &dyn Fn(&str) -> f32) -> Vec<Slot> {
    let n = captions.len();
    let wrapped = |cols: usize| -> Vec<Vec<String>> {
        captions.iter().map(|c| wrap_words(c, r[2] / cols as f32 - 2.0 * GAP, width)).collect()
    };
    // The side of the picture's square, and whether every word fits its cell.
    let score = |cols: usize| {
        let (w, h) = (r[2] / cols as f32, r[3] / n.div_ceil(cols) as f32);
        let lines = wrapped(cols);
        let most = lines.iter().map(Vec::len).max().unwrap_or(1).max(least);
        let fits = lines.iter().flatten().all(|l| width(l) <= w - 2.0 * GAP);
        (fits, (w - 2.0 * GAP).min(h - most as f32 * line - 2.0 * GAP))
    };
    let better = |a: &usize, b: &usize| {
        let (x, y) = (score(*a), score(*b));
        x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)).then(b.cmp(a))
    };
    let Some(cols) = (1..=n).max_by(better) else { return Vec::new() };
    let texts = wrapped(cols);
    // The captions of all start on one height, whatever their number of lines.
    let most = texts.iter().map(Vec::len).max().unwrap_or(1).max(least) as f32;
    grid(r, n, cols)
        .into_iter()
        .zip(texts)
        .map(|(c, text)| {
            let top = c[1] + c[3] - GAP - most * line;
            let middle = |k: usize| [c[0] + c[2] * 0.5, top + (k as f32 + 0.5) * line];
            Slot {
                room: [c[0] + GAP, c[1] + GAP, c[2] - 2.0 * GAP, (top - c[1] - 2.0 * GAP).max(1.0)],
                lines: text.into_iter().enumerate().map(|(k, l)| (l, middle(k))).collect(),
            }
        })
        .collect()
}

/// `s` in lines no wider than `max`, broken at spaces. (A word wider than that stays whole.)
fn wrap_words(s: &str, max: f32, width: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in s.split_whitespace() {
        match lines.last_mut() {
            Some(l) if width(&format!("{l} {word}")) <= max => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// Our side's share of the display's width: a third, more when we bring more kinds of craft.
fn our_share(ours: usize, theirs: usize) -> f32 {
    match (ours, theirs) {
        (_, 0) => 1.0,
        (0 | 1, _) => 0.34,
        (o, t) => (o as f32 / (o + t) as f32).clamp(0.34, 0.6),
    }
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

    /// `--screen <the briefing screen>[:<mission>]`: something to show on it, the named mission
    /// or the first raid's.
    pub(super) fn preview_briefing(&mut self, rules: &Ruleset, def: &StrategyDef, mission: Option<&str>) {
        let Some(id) = mission.or(def.raids.first().map(|r| r.mission.as_str())) else { return };
        let Some(m) = rules.missions.iter().find(|m| m.id == id) else {
            eprintln!("--screen: the campaign has no mission '{id}'");
            return;
        };
        // A raid's mission is a real battle: its contact beside the base, met by the base's
        // ready craft. Launching it flies the same battle as an interception does.
        let next = def.raids.iter().position(|r| r.mission == m.id).and_then(|raid| self.stage_raid(def, raid, id));
        let ship = self.campaign.craft.first().map(|c| def.hulls[c.hull].id.as_str());
        let forces = forces(rules, m, ship, &[]);
        let text = self.brief_text(def, m, &forces);
        self.briefing = Some(Briefing { next, mission: m.id.clone(), title: m.name.clone(), text, forces });
    }

    /// Puts a contact of raid type `raid` beside the current base, already met by the base's
    /// ready craft, and gives the battle against it. `None` when nobody can fly.
    fn stage_raid(&mut self, def: &StrategyDef, raid: usize, mission: &str) -> Option<Next> {
        let craft = super::launch::ready(&self.campaign, def, self.base);
        let lead = craft.first().copied()?;
        let base = self.campaign.bases.get(self.base)?.system;
        let pos = self.campaign.systems[base].pos;
        let id = u32::MAX - 2;
        self.campaign.contacts.push(crate::campaign::Contact {
            id,
            raid,
            pos,
            dest: pos,
            target_base: None,
            detected: true,
            route: Vec::new(),
            plan: None,
            leaves_at: None,
        });
        for k in craft {
            self.campaign.craft[k].away = Some((id, pos));
        }
        Some(self.fly(def, lead, mission.to_string(), PendingBattle::Contact(id)))
    }

    /// `--screen <the debriefing screen>`: a made-up result to show on it.
    pub(super) fn preview_debriefing(&mut self) {
        let report = BattleReport {
            result: "win".into(),
            text: "The mission's own words about how it ended stand here.".into(),
            kills: 4,
            losses: 1,
            seconds: 312.0,
            optional: vec![("an_optional_objective".into(), true)],
            ..Default::default()
        };
        let notes: Vec<String> = (1..=8).map(|n| format!("What the campaign noted, line {n}")).collect();
        self.debriefing =
            Debriefing { result: result_title(&report.result).into(), text: debrief_text(&report, &notes) };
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
            Some(PendingBattle::Colony(k)) => c.colonies.ships.get(k).and_then(|x| nearest(x.pos)),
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
            Some(PendingBattle::Colony(k)) => self.colony = Some(k),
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
    /// left, the other side's on the rest, each class as its picture (`markers:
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
        let split = our_share(ours.len(), theirs.len());
        let left = [r[0], r[1], r[2] * split, r[3]];
        let right = [r[0] + r[2] * split, r[1], r[2] * (1.0 - split), r[3]];
        let sheet = wd.font.as_deref().and_then(|f| ctx.ui.sheet(f));
        // Measured in the design space, with the font `caption` draws in.
        let width = |s: &str| match sheet {
            Some(sheet) => text::width(&sheet.face(), s, false) as f32,
            None => ctx.ui.measure(s, wd.size * layout.scale) / layout.scale,
        };
        let line = sheet.map_or(wd.size * 1.2, |s| s.font.line_height as f32 + 1.0);
        let sides = [(ours, left), (theirs, right)].map(|(side, area)| {
            let captions: Vec<String> = side.iter().map(Force::caption).collect();
            (side, area, captions)
        });
        // Both sides give their captions the same number of lines, so that they line up.
        let most = |(_, area, captions): &(Vec<Force>, [f32; 4], Vec<String>)| {
            arrange(*area, captions, line, 0, &width).iter().map(|s| s.lines.len()).max().unwrap_or(0)
        };
        let least = sides.iter().map(most).max().unwrap_or(0);
        for (side, area, captions) in sides {
            for (f, slot) in side.iter().zip(arrange(area, &captions, line, least, &width)) {
                let room = slot.room;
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
                for (text, at) in &slot.lines {
                    self.caption(&ctx.ui, wd, text, *at, layout);
                }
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
        let (lines, fit) = crate::app::pages::text_from(ui, wd, s, layout, self.text_line, &mut self.glyphs);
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

    /// Every letter six units wide.
    fn six(s: &str) -> f32 {
        s.len() as f32 * 6.0
    }

    #[test]
    fn a_grid_centres_its_short_last_row() {
        assert!(grid([0.0, 0.0, 10.0, 10.0], 0, 1).is_empty());
        assert_eq!(grid([0.0, 0.0, 20.0, 20.0], 3, 2)[2], [5.0, 10.0, 10.0, 10.0]);
    }

    #[test]
    fn captions_stay_in_their_own_cells() {
        let names: Vec<String> =
            ["DOMINION RAIDER SAUCER x2-4", "SCOUT SAUCER x3", "PROSPECTOR HAULER x3", "TUG"].map(String::from).into();
        for area in [[0.0, 0.0, 350.0, 170.0], [50.0, 58.0, 182.0, 170.0]] {
            for n in 1..=names.len() {
                let slots = arrange(area, &names[..n], 11.0, 0, &six);
                assert_eq!(slots.len(), n);
                for (slot, name) in slots.iter().zip(&names) {
                    let (l, r) = (slot.room[0], slot.room[0] + slot.room[2]);
                    assert!(l >= area[0] && r <= area[0] + area[2] && slot.room[3] > 20.0, "{slot:?}");
                    for (text, at) in &slot.lines {
                        assert!(at[0] - six(text) / 2.0 >= l && at[0] + six(text) / 2.0 <= r, "{text} leaves {slot:?}");
                        assert!(at[1] > slot.room[1] + slot.room[3] && at[1] < area[1] + area[3]);
                    }
                    let whole: Vec<&str> = slot.lines.iter().map(|(t, _)| t.as_str()).collect();
                    assert_eq!(whole.join(" "), *name, "nothing is cut");
                }
            }
        }
        assert!(arrange([0.0, 0.0, 10.0, 10.0], &[], 11.0, 0, &six).is_empty());
    }

    #[test]
    fn our_side_gets_more_room_when_it_brings_more() {
        assert_eq!((our_share(1, 0), our_share(1, 3), our_share(2, 2)), (1.0, 0.34, 0.5));
        assert_eq!(our_share(9, 1), 0.6);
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
