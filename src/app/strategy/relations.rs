//! # The RELATIONS report
//!
//! How every faction and corporation has felt about the player over time: a graph of
//! reputation (0 – 100 %, 50 neutral) with a line each, and a list of who stands where. The
//! numbers come from the campaign's diary ([`crate::campaign::standings`]) and its standings
//! now; this module turns them into list rows and into points on the graph, both plain
//! arithmetic tested without a window, and draws the graph.
//!
//! A screen names it by source, so a pack can lay it out as it likes:
//!
//! | graph `source` | list `source` | who is shown |
//! |---|---|---|
//! | `relations` | `report_relations` | everyone |
//! | `relations_factions` | `report_relations_factions` | the factions |
//! | `relations_companies` | `report_relations_companies` | the corporations |
//!
//! The list's columns are a colour mark, name, reputation, stance and the change since a
//! month before. The graph's line for the list's selected row is drawn brighter and over the
//! others.

use super::*;
use crate::campaign::standings::Standings;
use crate::content::Content;

/// Which part of everyone a graph or list is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    All,
    Factions,
    Companies,
}

impl Group {
    /// The group a list's `source` names.
    pub(super) fn of_list(source: &str) -> Option<Group> {
        Group::of_graph(source.strip_prefix("report_")?)
    }

    /// The group a graph's `source` names.
    pub(super) fn of_graph(source: &str) -> Option<Group> {
        match source {
            "relations" => Some(Group::All),
            "relations_factions" => Some(Group::Factions),
            "relations_companies" => Some(Group::Companies),
            _ => None,
        }
    }
}

/// What a faction or corporation is called and painted, from the pack's data.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Face {
    pub id: String,
    pub name: String,
    pub colour: [f32; 3],
}

/// The faces of every faction and corporation the loaded content has.
pub(super) fn faces(content: &Content, def: &StrategyDef) -> Vec<Face> {
    let say = |t: &str| content.text.resolve(t).unwrap_or_else(|k| k);
    let corporations = def.logistics.iter().flat_map(|l| &l.corporations).map(|c| Face {
        id: c.id.clone(),
        name: say(&c.name),
        colour: c.color.unwrap_or([0.8, 0.8, 0.8]),
    });
    // (A corporation is a faction too in some packs: its own entry, first, is the one found.)
    let factions =
        content.rules.factions.iter().map(|f| Face { id: f.id.clone(), name: say(&f.name), colour: f.color });
    corporations.chain(factions).collect()
}

/// One line of the graph and row of the list.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Side {
    pub id: String,
    pub name: String,
    pub colour: [f32; 3],
    /// Its index among the corporations; `None`: a faction.
    pub corporation: Option<usize>,
}

/// Who `group` shows now, factions before corporations. A faction nobody has seen yet
/// (`veiled:`) is left out. `palette`, if the screen gives one, colours them by their place
/// among all of them, so that nobody changes colour when another is revealed.
pub(super) fn sides(c: &Campaign, def: &StrategyDef, faces: &[Face], palette: &[[f32; 3]], group: Group) -> Vec<Side> {
    let corporations: Vec<&str> = def.logistics.iter().flat_map(|l| &l.corporations).map(|x| x.id.as_str()).collect();
    let mut all: Vec<Side> = c
        .standings_now(def)
        .into_iter()
        .map(|(id, _)| {
            let face = faces.iter().find(|f| f.id == id);
            Side {
                // (Someone the pack gives no name: the id made readable.)
                name: face.map_or_else(|| readable(&id), |f| f.name.clone()),
                colour: face.map_or([0.8, 0.8, 0.8], |f| f.colour),
                corporation: corporations.iter().position(|x| *x == id),
                id,
            }
        })
        .collect();
    // Factions first (a stable sort keeps the data's order within each).
    all.sort_by_key(|s| s.corporation);
    for (k, s) in all.iter_mut().enumerate() {
        if let Some(colour) = palette.get(k % palette.len().max(1)) {
            s.colour = *colour;
        }
    }
    all.retain(|s| {
        !c.veiled(def, &s.id)
            && match group {
                Group::All => true,
                Group::Factions => s.corporation.is_none(),
                Group::Companies => s.corporation.is_some(),
            }
    });
    all
}

/// `star_traders` → `Star traders`.
fn readable(id: &str) -> String {
    let t = id.replace('_', " ");
    let mut letters = t.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// Reputation as the player sees it, per cent, from a standing of -100 … 100.
fn reputation(standing: f32) -> f32 {
    (standing + 100.0) * 0.5
}

/// The standing of `id` when month `month` began: the first sample of that month, or, where
/// none was taken then, the last before it.
fn at_start(st: &Standings, id: &str, month: usize) -> Option<f32> {
    let month = month as u32;
    st.samples
        .iter()
        .find(|s| s.month == month)
        .or_else(|| st.samples.iter().rev().find(|s| s.month < month))
        .and_then(|s| st.value(s, id))
}

/// The standing of `id` a month (`ago` hours) before `now`; in a younger campaign, the first
/// recorded.
fn before(st: &Standings, id: &str, now: f64, ago: f64) -> Option<f32> {
    st.samples.iter().rev().find(|s| s.hour <= now - ago).or_else(|| st.samples.first()).and_then(|s| st.value(s, id))
}

/// The standing shown for `id` and the one it is compared with: now against a month ago, or
/// a past `month`'s end against its beginning. `None`: not recorded.
fn then_and_now(c: &Campaign, id: &str, month: Option<usize>) -> (Option<f32>, Option<f32>) {
    let running = c.history.len();
    match month {
        Some(m) if m < running => (at_start(&c.standings, id, m + 1), at_start(&c.standings, id, m)),
        Some(m) => (Some(c.story.standing(id)), at_start(&c.standings, id, m)),
        None => (Some(c.story.standing(id)), before(&c.standings, id, c.hours, 30.0 * 24.0)),
    }
}

/// The list's rows, one for each of `sides` in the same order.
pub(super) fn rows(c: &Campaign, def: &StrategyDef, sides: &[Side], month: Option<usize>) -> Vec<Row> {
    sides
        .iter()
        .map(|side| {
            let (now, then) = then_and_now(c, &side.id, month);
            // (Said of now only: in a past month it may still have been with us.)
            let gone = month.is_none_or(|m| m >= c.history.len())
                && side.corporation.is_some_and(|k| c.logistics.firms.list.get(k).is_some_and(|f| f.defected));
            let shown = now.map_or("-".to_string(), |v| format!("{:.0}%", reputation(v)));
            let stance = match (&def.story.relations, now) {
                _ if gone => "with the enemy".to_string(),
                (Some(r), Some(v)) => r.stance(v).to_string(),
                _ => "-".to_string(),
            };
            // (The difference of the figures as written, so that they add up.)
            let change = match (now, then) {
                (Some(a), Some(b)) => match reputation(a).round() - reputation(b).round() {
                    0.0 => "0".to_string(),
                    d => format!("{d:+.0}"),
                },
                _ => "-".to_string(),
            };
            let text = format!("{}: {shown}, {stance} ({change})", side.name);
            let mut row =
                Row::new(text, Act::None).cells(vec![String::new(), side.name.clone(), shown, stance, change]);
            row.swatch = Some(side.colour);
            row
        })
        .collect()
}

/// The time the graph spans, in campaign hours.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Window {
    /// Where each month of the axis begins, and where the last one ends.
    pub bounds: Vec<f64>,
    /// The campaign month the axis begins with.
    pub first: usize,
    /// Where the lines end: now, or the end of the chosen month.
    pub until: f64,
    /// Whether that is now, so that the standings of this moment end the lines.
    pub live: bool,
}

/// The fewest months an axis spans, so that a young campaign is not one month stretched
/// over the whole panel.
const LEAST_MONTHS: usize = 3;

/// The axis for the chosen `month` (`None`: to date): up to `span` months ending with it,
/// not beginning before the diary does.
pub(super) fn window(c: &Campaign, def: &StrategyDef, month: Option<usize>, span: usize) -> Window {
    let running = c.history.len();
    let end = month.unwrap_or(running).min(running);
    let span = span.max(LEAST_MONTHS);
    let recorded = c.standings.samples.first().map_or(0, |s| s.month as usize);
    let first = (end + 1).saturating_sub(span).max(recorded.min(end));
    let months = (end + 1 - first).max(LEAST_MONTHS);
    let mut at = 0.0;
    let mut bounds = Vec::with_capacity(months + 1);
    let mut until = c.hours;
    for m in 0..=first + months {
        if m >= first {
            bounds.push(at);
        }
        if m == end + 1 && end < running {
            until = at;
        }
        at = Campaign::month_after(def, at);
    }
    Window { bounds, first, until, live: end == running }
}

impl Window {
    /// The x of `hour` on a plot from `left`, `width` wide.
    pub fn x(&self, hour: f64, left: f32, width: f32) -> f32 {
        let (a, b) = (self.bounds[0], self.bounds[self.bounds.len() - 1]);
        left + width * ((hour - a) / (b - a).max(1.0)).clamp(0.0, 1.0) as f32
    }
}

/// The `(hour, reputation)` points of `id`'s line in the window, oldest first.
pub(super) fn line_of(c: &Campaign, id: &str, w: &Window) -> Vec<(f64, f32)> {
    let st = &c.standings;
    let from = w.bounds[0];
    let mut points = Vec::new();
    // The last sample before the axis: where the line comes in from.
    if let Some(v) = st.samples.iter().rev().find(|s| s.hour < from).and_then(|s| st.value(s, id)) {
        points.push((from, reputation(v)));
    }
    // (A month's first sample is taken in the hour after it begins.)
    for s in st.samples.iter().filter(|s| s.hour >= from && s.hour <= w.until + 1.0) {
        if let Some(v) = st.value(s, id) {
            points.push((s.hour.min(w.until), reputation(v)));
        }
    }
    if w.live {
        points.push((w.until, reputation(c.story.standing(id))));
    }
    points
}

/// The plot's place in a graph widget `[x, y, w, h]`: room at the left for the percentages,
/// at the right for the marks' labels and below for months and years.
pub(super) fn plot_of(r: [f32; 4]) -> [f32; 4] {
    [r[0] + 34.0, r[1] + 6.0, (r[2] - 34.0 - 30.0).max(1.0), (r[3] - 6.0 - 24.0).max(1.0)]
}

/// The y of a reputation on a plot.
pub(super) fn y_of(plot: [f32; 4], reputation: f32) -> f32 {
    plot[1] + plot[3] * (1.0 - (reputation / 100.0).clamp(0.0, 1.0))
}

impl StrategyScreen {
    /// Draws the graph of a `source: relations…` widget.
    pub(super) fn draw_relations(
        &mut self,
        ctx: &AppContext,
        def: &StrategyDef,
        wd: &crate::content::screens::WidgetDef,
        group: Group,
        layout: &crate::hud::Layout,
    ) {
        // The list is drawn after the graph and takes its colours from here.
        if self.palette != wd.palette {
            self.palette = wd.palette.clone();
        }
        let ui = &ctx.ui;
        let c = &self.campaign;
        let sides = sides(c, def, &self.faces, &self.palette, group);
        let month = self.period.month(c.history.len());
        let w = window(c, def, month, if wd.span > 0 { wd.span } else { 12 });
        let plot = plot_of(wd.rect);
        let [pl, pt, pw, ph] = plot;
        let px = layout.scale;
        let of = |c: [f32; 4]| Color::new(c[0], c[1], c[2], c[3]);
        let (grid, axis, ink, mark) = (of(wd.chart.grid), of(wd.chart.axis), of(wd.chart.text), of(wd.chart.mark));
        let sheet = wd.font.as_deref().and_then(|f| ui.sheet(f));
        let mut glyphs = Vec::new();
        let mut label = |s: &str, x: f32, y: f32, align: text::Align, colour: Color| {
            if let Some(sh) = sheet {
                glyphs.clear();
                text::draw_text(&sh.face(), s, x as i32, y as i32, align, false, &mut glyphs);
                ui.draw_glyphs(sh, &glyphs, layout, colour);
            }
        };
        let at = |x: f32, y: f32| vec2(layout.offset.x + x * px, layout.offset.y + y * px);
        let line = |x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: Color| {
            let (a, b) = (at(x0, y0), at(x1, y1));
            draw_line(a.x, a.y, b.x, b.y, (width * px).max(1.0), c)
        };
        let bottom = pt + ph;
        for step in 0..=5 {
            let v = step as f32 * 20.0;
            let y = y_of(plot, v);
            line(pl, y, pl + pw, y, 1.0, grid);
            label(&format!("{v:.0}%"), pl - 4.0, y, text::Align::Right, ink);
        }
        // The levels that matter, dashed, named at the right.
        for &v in &wd.marks {
            let y = y_of(plot, v);
            let mut x = pl;
            while x < pl + pw {
                line(x, y, (x + 4.0).min(pl + pw), y, 1.0, mark);
                x += 8.0;
            }
            label(&format!("{v:.0}%"), pl + pw + 4.0, y, text::Align::Left, mark);
        }
        // The months under their own stretch of the axis, the year under the first and
        // under each January.
        let names: Vec<String> = if wd.months.len() == 12 {
            wd.months.iter().map(|m| ctx.content.text.resolve(m).unwrap_or(m.clone())).collect()
        } else {
            MONTHS.map(String::from).to_vec()
        };
        let start = def.start.date.month.max(1) as usize - 1;
        for (k, pair) in w.bounds.windows(2).enumerate() {
            let (x0, x1) = (w.x(pair[0], pl, pw), w.x(pair[1], pl, pw));
            line(x0, pt, x0, bottom, 1.0, grid);
            let m = start + w.first + k;
            let mid = (x0 + x1) / 2.0;
            label(&names[m % 12].to_uppercase(), mid, bottom + 8.0, text::Align::Centre, ink);
            if k == 0 || m % 12 == 0 {
                let year = def.start.date.year + (m / 12) as i32;
                label(&year.to_string(), mid, bottom + 18.0, text::Align::Centre, ink);
            }
        }
        line(pl, pt, pl, bottom, 1.0, axis);
        line(pl, bottom, pl + pw, bottom, 1.0, axis);
        // The lines, the chosen one last so that it lies on top. Each is set a pixel from
        // its neighbour: several that agree would otherwise be one line.
        let chosen = self.list.selected.min(sides.len().saturating_sub(1));
        let mut order: Vec<usize> = (0..sides.len()).filter(|&k| k != chosen).collect();
        order.extend((!sides.is_empty()).then_some(chosen));
        for k in order {
            let [r, g, b] = sides[k].colour;
            let on = k == chosen;
            let colour = Color::new(r, g, b, if on { 1.0 } else { 0.6 });
            let (width, nudge) = (if on { 2.5 } else { 1.0 }, k as f32 - (sides.len() as f32 - 1.0) / 2.0);
            let points: Vec<[f32; 2]> = line_of(c, &sides[k].id, &w)
                .iter()
                .map(|&(hour, v)| [w.x(hour, pl, pw), (y_of(plot, v) + nudge).clamp(pt, bottom)])
                .collect();
            for p in points.windows(2) {
                line(p[0][0], p[0][1], p[1][0], p[1][1], width, colour);
            }
            // Where it stands at the end.
            if let Some(p) = points.last() {
                let (a, side) = (at(p[0], p[1]), if on { 5.0 } else { 3.0 } * px);
                draw_rectangle(a.x - side / 2.0, a.y - side / 2.0, side, side, colour);
            }
        }
    }
}

#[cfg(test)]
mod tests;
