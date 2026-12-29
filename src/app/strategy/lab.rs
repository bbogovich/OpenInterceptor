//! # The research screen
//!
//! The topic on show, the bases that can work on it (`kind: stations`) and the current
//! base's downlinks. What needs the campaign mutably (a rate is an expression, and
//! expressions may roll dice) is worked out once a frame into a [`Lab`], which the screen's
//! values are then read from.

use super::*;
use crate::content::screens::{Place, TopicOp, WidgetDef};
use crate::hud::Layout;

/// Ticks (1/60 s) one step of the screen's lamps and covers lasts (the original's 4).
const STEP: u64 = 4;

/// One of a base's downlinks (or laboratories): whether it is down, and its share of the
/// base's rate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Link {
    pub down: bool,
    pub rate: f32,
}

/// The state of the research screen, worked out anew each frame it is drawn.
#[derive(Debug, Clone, Default)]
pub(super) struct Lab {
    /// What can be researched now, and which of it is on show.
    topics: Vec<usize>,
    /// Those of them that cannot be begun yet (`early:`).
    early: Vec<usize>,
    pub topic: Option<usize>,
    /// The current base's work an hour, and its downlinks.
    rate: f32,
    /// The same for the topic on show, which may have a slot of its own.
    topic_rate: f32,
    links: Vec<Link>,
    /// Which of the slots (`research_model.slots`) are open.
    slots: Vec<bool>,
    /// The first downlink on show.
    first_link: usize,
    /// Some base's downlink is down or jammed: animations with an `alarm` show it.
    pub alarm: bool,
}

/// `hours` as whole days, hours and minutes, rounded up to a minute.
fn split_time(hours: f32) -> [u32; 3] {
    let minutes = (hours as f64 * 60.0 - 1e-3).ceil().max(0.0) as u32;
    [minutes / 1440, minutes / 60 % 24, minutes % 60]
}

/// `text` with its first `printf` number (`%d`, `%ld`, `%3.1f`) or `%s` replaced: the
/// original's texts carry them. A `%` that starts none of these is left alone.
pub(super) fn fill_number(text: &str, value: &str) -> String {
    let Some(at) = text.find('%') else { return text.to_string() };
    let rest = &text[at + 1..];
    match rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == 'l')) {
        Some(n) if rest[n..].starts_with(['d', 'f', 's']) => format!("{}{value}{}", &text[..at], &rest[n + 1..]),
        _ => text.to_string(),
    }
}

impl StrategyScreen {
    /// Works out the state of the screen for the current base. The topic on show stays while
    /// it can be researched; a base's own topic is shown when the screen opens.
    pub(super) fn update_lab(&mut self, def: &StrategyDef) {
        let mut topics = self.campaign.researchable(def);
        self.lab.early = self.campaign.glimpsed(def);
        topics.extend(&self.lab.early);
        let own = self.campaign.bases.get(self.base).and_then(|b| b.research);
        let keep = self.lab.topic.or(own).filter(|t| topics.contains(t));
        self.lab.topic = keep.or(topics.first().copied());
        self.lab.topics = topics;
        let c = &mut self.campaign;
        let here = c.bases.get(self.base).is_some_and(|b| b.ship.is_none());
        self.lab.rate = if here { c.research_rate(def, self.base) } else { 0.0 };
        self.lab.topic_rate = match self.lab.topic.filter(|_| here) {
            Some(t) => c.topic_rate(def, self.base, t),
            None => 0.0,
        };
        self.lab.slots = (0..def.research_model.slots.len()).map(|s| c.slot_open(def, s)).collect();
        self.lab.links = if here { links(c, def, self.base, self.lab.rate) } else { Vec::new() };
        self.lab.first_link = self.lab.first_link.min(self.lab.links.len().saturating_sub(1));
        let group = def.research_model.links.as_deref();
        self.lab.alarm = self
            .campaign
            .bases
            .iter()
            .flat_map(|b| &b.modules)
            .any(|m| m.wrecked && Some(def.modules[m.module].group.as_str()) == group)
            || (0..self.campaign.bases.len())
                .any(|b| self.campaign.jammed(def, b) > 0.0 || !self.campaign.jammed_links(def, b).is_empty());
    }

    /// `topic(…)` and `links(…)`.
    pub(super) fn topic_op(&mut self, def: &StrategyDef, op: TopicOp) {
        self.update_lab(def);
        let n = self.lab.topics.len();
        let at = self.lab.topics.iter().position(|t| Some(*t) == self.lab.topic);
        match (op, at) {
            (TopicOp::Prev, Some(k)) => self.lab.topic = Some(self.lab.topics[(k + n - 1) % n]),
            (TopicOp::Next, Some(k)) => self.lab.topic = Some(self.lab.topics[(k + 1) % n]),
            (TopicOp::Assign, Some(k)) => {
                let topic = self.lab.topics[k];
                if let Some((_, text)) = def.research[topic].early.as_ref().filter(|_| self.lab.early.contains(&topic))
                {
                    self.say(text.clone());
                    return;
                }
                if self.lab.topic_rate <= 0.0 {
                    let name = self.campaign.bases.get(self.base).map_or("", |b| b.name.as_str());
                    self.say(fill_number(&def.words.lab_no_links, name).trim().to_string());
                } else {
                    self.act(def, Act::Research(topic));
                }
            }
            (TopicOp::LinkUp, _) => self.lab.first_link = self.lab.first_link.saturating_sub(1),
            // (`update_lab` keeps it among the downlinks there are.)
            (TopicOp::LinkDown, _) => self.lab.first_link += 1,
            _ => {}
        }
    }

    /// The values the research screen adds to a `value` widget's (`None`: not one of them).
    pub(super) fn lab_value(&self, def: &StrategyDef, name: &str) -> Option<String> {
        let (w, lab) = (&def.words, &self.lab);
        if let Some(k) = name.strip_prefix("link_").and_then(|k| k.parse::<usize>().ok()) {
            return Some(self.link_text(def, lab.first_link + k.saturating_sub(1)));
        }
        // `slot_1`: the first slot beside the laboratories, and what is studied there.
        if let Some(k) = name.strip_prefix("slot_").and_then(|k| k.parse::<usize>().ok()) {
            let s = k.saturating_sub(1);
            let open = lab.slots.get(s).copied().unwrap_or(false);
            let Some(slot) = def.research_model.slots.get(s).filter(|_| open) else { return Some(String::new()) };
            let topic = self.campaign.bases.get(self.base).and_then(|b| b.slot(s));
            let what = topic.map_or(w.lab_idle.as_str(), |t| def.research[t].name.as_str());
            return Some(format!("{}: {what}", slot.name));
        }
        let Some(t) = lab.topic else {
            // Nothing to research: the title says so and the rest is empty.
            return match name {
                "topic" => Some(w.lab_none.clone()),
                n if n.starts_with("topic_") => Some(String::new()),
                _ => None,
            };
        };
        let (r, done) = (&def.research[t], self.campaign.progress[t]);
        let time = |k: usize| match lab.topic_rate > 0.0 {
            true => fill_number(
                [&w.lab_days, &w.lab_hours, &w.lab_minutes][k],
                &split_time((r.size - done).max(0.0) / lab.topic_rate)[k].to_string(),
            ),
            false if k == 0 => w.lab_never.clone(),
            false => String::new(),
        };
        let early = lab.early.contains(&t);
        let at_work = || self.campaign.bases.iter().any(|b| b.studies(t));
        Some(match name {
            "topic" => r.name.clone(),
            "topic_status" if early => w.lab_early.clone(),
            "topic_days" | "topic_hours" | "topic_minutes" if early => String::new(),
            "topic_text" if early => r.early.as_ref().map_or(String::new(), |(_, text)| text.clone()),
            "topic_status" if at_work() => w.lab_downloading.clone(),
            "topic_status" => w.lab_available.clone(),
            "topic_size" => fill_number(&w.lab_amount, &format!("{:.0}", r.size)),
            "topic_done" => fill_number(&w.lab_amount, &format!("{done:.0}")),
            "topic_days" => time(0),
            "topic_hours" => time(1),
            "topic_minutes" => time(2),
            "topic_text" => r.description.clone(),
            _ => return None,
        })
    }

    /// The `k`-th downlink of the current base in words.
    fn link_text(&self, def: &StrategyDef, k: usize) -> String {
        let w = &def.words;
        let Some(link) = self.lab.links.get(k) else { return w.lab_link_empty.clone() };
        let busy = self.campaign.bases.get(self.base).is_some_and(|b| b.research.is_some());
        let state = match link {
            Link { down: true, .. } => w.lab_link_down.clone(),
            _ if !busy => w.lab_link_idle.clone(),
            // (Work is reckoned an hour, the screen tells it a minute.)
            Link { rate, .. } => fill_number(&w.lab_link_rate, &format!("{:.1}", rate / 60.0)),
        };
        format!("{}{}{state}", w.lab_link, fill_number(&w.lab_link_number, &k.to_string()))
    }

    /// The databank picture of the topic on show.
    pub(super) fn topic_picture(&self, def: &StrategyDef) -> Option<String> {
        let id = def.research[self.lab.topic?].id.as_str();
        def.story.encyclopaedia.iter().find(|e| e.topic.as_deref() == Some(id))?.picture.clone()
    }

    /// Draws the bases and their topics; returns the hover help under the cursor, if any.
    pub(super) fn stations_widget(
        &mut self,
        ctx: &AppContext,
        def: &StrategyDef,
        wd: &WidgetDef,
        at: (usize, u64),
        layout: &Layout,
        input: &Input,
    ) -> Option<[f32; 4]> {
        let s = wd.stations.as_ref()?;
        let (pack, ticks) = at;
        let steps = (ticks.saturating_sub(self.entered.1) / STEP) as usize;
        // (Ships hold bases' places in the list but do no research.)
        let bases: Vec<usize> =
            (0..self.campaign.bases.len()).filter(|b| self.campaign.bases[*b].ship.is_none()).collect();
        let current = bases.iter().position(|b| *b == self.base).unwrap_or(0);
        let first = s.first(current, bases.len());
        let [x, y, w, h] = wd.rect;
        let mut help = None;
        for row in 0..s.count {
            let top = y + s.step * row as f32;
            let base = bases.get(first + row).copied();
            let r = layout.rect([x, top, w, h]);
            let plate = [x + s.plate_at[0], top + s.plate_at[1]];
            if let Some(b) = base {
                ctx.ui.focus.spot(r);
                if input.clicked_in(r) && b != self.base {
                    self.base = b;
                    self.lab.first_link = 0;
                    self.lab.topic = self.campaign.bases[b].research.or(self.lab.topic);
                    play_ui(ctx, wd.sound.as_deref(), ctx.ui.skin.sounds.button.as_deref());
                }
                if b == self.base {
                    match &s.chosen {
                        Some(i) => self.picture_at(ctx, i, Place::TopLeft(plate), s.picture_scale, pack, layout),
                        None => draw_rectangle(r[0], r[1], r[2], r[3], Color::from(s.bar)),
                    }
                }
            }
            if let Some(k) = s.cover_frame(row, base.is_some(), steps) {
                self.picture_at(ctx, &s.cover[k], Place::TopLeft(plate), s.picture_scale, pack, layout);
            } else if let (Some(b), Some(sheet)) = (base, wd.font.as_deref().and_then(|f| ctx.ui.sheet(f))) {
                let base = &self.campaign.bases[b];
                let topic = base.research.map_or(def.words.lab_idle.as_str(), |t| def.research[t].name.as_str());
                let mut glyphs = std::mem::take(&mut self.glyphs);
                for (text, at) in [(base.name.as_str(), s.name_at), (topic, s.topic_at)] {
                    glyphs.clear();
                    let shown = caption::ellipsize(&sheet.face(), &text.to_uppercase(), (w - at[0] - 4.0) as i32);
                    let (tx, ty) = ((x + at[0]) as i32, (top + at[1]) as i32);
                    text::draw_text(&sheet.face(), &shown, tx, ty, text::Align::Left, false, &mut glyphs);
                    ctx.ui.draw_glyphs(sheet, &glyphs, layout, WHITE);
                }
                self.glyphs = glyphs;
            }
            // The lamp: three steps lit, three dark.
            let lit = base.is_some() && steps % 6 < 3;
            if let Some(i) = s.lamp.get(lit as usize) {
                self.picture_at(
                    ctx,
                    i,
                    Place::Centre([x + s.lamp_at[0], top + s.lamp_at[1]]),
                    s.picture_scale,
                    pack,
                    layout,
                );
            }
            let Some(up) = s.stop.first() else { continue };
            let middle = [x + s.stop_at[0], top + s.stop_at[1]];
            let Some(tex) = self.image_keyed(ctx, up, pack, up.starts_with("original:")) else { continue };
            let (tw, th) = (tex.width() * s.picture_scale, tex.height() * s.picture_scale);
            let spot = [middle[0] - tw / 2.0, middle[1] - th / 2.0, tw, th];
            let hit = layout.rect(spot);
            let over = widgets::contains(hit, input.mouse);
            let working = base.filter(|b| self.campaign.bases[*b].research.is_some());
            let image = if over && input.down && working.is_some() { s.stop.last().unwrap_or(up) } else { up };
            self.picture_at(ctx, image, Place::Centre(middle), s.picture_scale, pack, layout);
            if over && base.is_some() {
                help = Some(spot);
            }
            if let Some(b) = working {
                ctx.ui.focus.spot(hit);
                if input.clicked_in(hit) {
                    self.campaign.bases[b].research = None;
                    play_ui(ctx, wd.sound.as_deref(), ctx.ui.skin.sounds.button.as_deref());
                }
            }
        }
        help
    }

    /// Draws a picture at its own size times `scale`, by its corner or its middle.
    fn picture_at(&mut self, ctx: &AppContext, image: &str, at: Place, scale: f32, pack: usize, layout: &Layout) {
        let Some(tex) = self.image_keyed(ctx, image, pack, image.starts_with("original:")) else { return };
        let (w, h) = (tex.width() * scale, tex.height() * scale);
        let [x, y] = match at {
            Place::Centre([x, y]) => [x - w / 2.0, y - h / 2.0],
            Place::TopLeft(p) => p,
        };
        let r = layout.rect([x, y, w, h]);
        let size = DrawTextureParams { dest_size: Some(vec2(r[2], r[3])), ..Default::default() };
        draw_texture_ex(&tex, r[0], r[1], WHITE, size);
    }
}

/// A base's downlinks that are built. Each one's rate is what the base would lose without
/// it, so the pack's one expression (`research_model.rate`) says it for every type.
fn links(c: &mut Campaign, def: &StrategyDef, base: usize, all: f32) -> Vec<Link> {
    let Some(group) = def.research_model.links.as_deref() else { return Vec::new() };
    let now = c.hours;
    let built: Vec<usize> = (0..c.bases[base].modules.len())
        .filter(|&m| {
            let m = &c.bases[base].modules[m];
            m.ready_at <= now && def.modules[m.module].group == group
        })
        .collect();
    built
        .into_iter()
        .map(|m| {
            if c.bases[base].modules[m].wrecked {
                return Link { down: true, rate: 0.0 };
            }
            c.bases[base].modules[m].wrecked = true;
            let without = c.research_rate(def, base);
            c.bases[base].modules[m].wrecked = false;
            Link { down: false, rate: (all - without).max(0.0) }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_split_and_rounded_up_to_a_minute() {
        // 8,000 units at 30 an hour, as the original's screen shows it.
        assert_eq!(split_time(8000.0 / 30.0), [11, 2, 40]);
        assert_eq!(split_time(30000.0 / 60.0), [20, 20, 0]);
        assert_eq!([split_time(0.0), split_time(0.001)], [[0, 0, 0], [0, 0, 1]]);
    }

    #[test]
    fn printf_numbers_are_filled_in() {
        assert_eq!(fill_number("%ld tq", "8000"), "8000 tq");
        assert_eq!(fill_number("at %3.1f a minute", "0.5"), "at 0.5 a minute");
        assert_eq!([fill_number("%s has none", "Vega"), fill_number(" %d: ", "0")], ["Vega has none", " 0: "]);
        assert_eq!([fill_number("100% sure", "1"), fill_number("plain", "1")], ["100% sure", "plain"]);
    }
}
