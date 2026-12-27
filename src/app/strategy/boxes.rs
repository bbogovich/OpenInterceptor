//! # Facts about what a list has chosen
//!
//! Draws `kind: facts` and `kind: stats` (see `content::screens::boxes`), and works out the
//! values they show: the product or the pilot the screen's list has selected, and what the
//! order form comes to.

use super::*;
use crate::campaign::Pilot;
use crate::content::screens::WidgetDef;
use crate::hud::Layout;

/// A pilot's name without the callsign, and the callsign: `Ann "Ace" Lee` → `Ann Lee`, `Ace`.
pub(super) fn name_parts(name: &str) -> (String, String) {
    let mut parts = name.splitn(3, '"');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(first), Some(call), Some(last)) => (format!("{} {}", first.trim(), last.trim()), call.to_string()),
        _ => (name.to_string(), String::new()),
    }
}

impl StrategyScreen {
    /// The pilot or recruit the screen's list has selected.
    fn chosen_pilot(&self) -> Option<&Pilot> {
        match self.focus? {
            Act::Hire(i) => self.campaign.recruits.get(i),
            Act::PutInCraft(i) => self.campaign.pilots.get(i),
            _ => None,
        }
    }

    /// How many of each kind the order form holds: craft (`true`) or pilots.
    fn ordered_kind(&self, craft: bool) -> u32 {
        let is = |p: &Product| match p {
            Product::Hull(_) | Product::Craft(_) => craft,
            Product::Pilot(_) => !craft,
            Product::Item(_) => false,
        };
        self.order.lines.iter().filter(|(p, _)| is(p)).map(|(_, n)| n).sum()
    }

    /// The values these boxes add to a `value` widget's (`None`: not one of them).
    pub(super) fn box_value(&self, def: &StrategyDef, name: &str) -> Option<String> {
        let c = &self.campaign;
        let item = match self.product {
            Some(Product::Item(i)) => def.items.get(i),
            _ => None,
        };
        let hull = match self.product {
            Some(Product::Hull(h)) => def.hulls.get(h),
            _ => None,
        };
        let module = match self.focus {
            Some(Act::Build(m)) => def.modules.get(m).map(|d| (d, c.module_price(def, self.base, m))),
            _ => None,
        };
        let text = match name {
            "module" => module.map(|(m, _)| m.name.clone()),
            "module_cost" => module.map(|(_, (cost, _))| money(cost as f64)),
            "module_days" => module.map(|(_, (_, time))| format!("{:.0}", time / 24.0)),
            "item" => item.map(|i| i.name.clone()).or(hull.map(|h| h.name.clone())),
            "item_price" => match self.product {
                Some(Product::Hull(h)) if h < def.hulls.len() => Some(c.hull_price(def, h)),
                _ => item.map(|i| i.cost as f64),
            }
            .map(|v| format!("${}", money(v))),
            "item_size" => item.map(|i| format!("{}", i.size)).or(hull.map(|_| "1".into())),
            "item_work" => item.map(|i| i.prod_time).or(hull.map(|h| h.prod_time)).map(|v| money(v as f64)),
            "room" => Some(match c.room(def, self.base) {
                Some(r) => format!("{:.0}", r.max(0.0)),
                None => "no limit".into(),
            }),
            "hangar_room" => {
                let here = c.craft.iter().filter(|k| k.base == self.base).count() as u32;
                let coming =
                    |d: &&crate::campaign::Delivery| d.base == self.base && matches!(d.product, Product::Hull(_));
                let coming: u32 = c.deliveries.iter().filter(coming).map(|d| d.count).sum();
                Some(c.hangar(def, self.base).saturating_sub(here + coming).to_string())
            }
            "quarters_room" => {
                let living = c.pilots.iter().filter(|p| p.state != PilotState::Dead).count() as u32;
                Some(c.quarters(def).saturating_sub(living).to_string())
            }
            "order_craft" => Some(self.ordered_kind(true).to_string()),
            "order_pilots" => Some(self.ordered_kind(false).to_string()),
            _ => {
                let p = self.chosen_pilot();
                match name {
                    "pilot" => p.map(|p| name_parts(&p.name).0),
                    "callsign" => p.map(|p| name_parts(&p.name).1),
                    "pilot_rank" => p.map(|p| {
                        let rank = def.pilots.as_ref().and_then(|r| r.ranks.get(Campaign::rank(def, p)));
                        rank.map(|r| r.0.replace('_', " ")).unwrap_or_default()
                    }),
                    "pilot_kills" => p.map(|p| p.kills.to_string()),
                    "pilot_salary" => p.map(|p| format!("${}", money(Campaign::salary(def, p) as f64))),
                    _ => return None,
                }
            }
        };
        Some(text.unwrap_or_default())
    }

    /// A box of facts: headings, underlined, with their values under them.
    pub(super) fn draw_facts(&mut self, ctx: &AppContext, def: &StrategyDef, wd: &WidgetDef, layout: &Layout) {
        let Some(b) = &wd.facts else { return };
        let Some(sheet) = wd.font.as_deref().and_then(|f| ctx.ui.sheet(f)) else { return };
        let title_sheet =
            b.title.as_ref().and(wd.list.title_font.as_deref()).and_then(|f| ctx.ui.sheet(f)).unwrap_or(sheet);
        let say = |t: &str| ctx.content.text.resolve(t).unwrap_or_else(|k| k);
        let [x, y, w, h] = wd.rect;
        let centred = matches!(wd.align.as_str(), "centre" | "center");
        let align = if centred { text::Align::Centre } else { text::Align::Left };
        let at = if centred { x + w / 2.0 } else { x };
        let mut glyphs = std::mem::take(&mut self.glyphs);
        if let Some(t) = &b.title {
            let t = match t.strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
                Some(value) => self.value(def, value),
                None => say(t),
            };
            glyphs.clear();
            let t = caption::ellipsize(&title_sheet.face(), &t, w as i32);
            text::draw_text(&title_sheet.face(), &t, at as i32, (y + b.top) as i32, align, false, &mut glyphs);
            ctx.ui.draw_glyphs(title_sheet, &glyphs, layout, WHITE);
        }
        let of = match self.product {
            Some(Product::Hull(_)) => "craft",
            _ => "item",
        };
        let value_sheet = b.value_font.as_deref().and_then(|f| ctx.ui.sheet(f)).unwrap_or(sheet);
        let ink = wd.colour.map_or(Color::new(0.78, 0.78, 0.78, 1.0), |c| Color::new(c[0], c[1], c[2], c[3]));
        let mut line = y + b.first;
        for l in b.lines.iter().filter(|l| l.when.as_deref().is_none_or(|w| w == of)) {
            if line + b.step > y + h {
                break;
            }
            let title = say(&l.title);
            glyphs.clear();
            // Without a heading the value has its line to itself.
            let below = if title.is_empty() || b.across > 0.0 { 0.0 } else { b.step };
            text::draw_text(&sheet.face(), &title, at as i32, line as i32, align, false, &mut glyphs);
            ctx.ui.draw_glyphs(sheet, &glyphs, layout, ink);
            let tw = text::width(&sheet.face(), &title, false) as f32;
            // Close under the letters, whose middle is `line`.
            let under =
                layout.rect([if centred { at - tw / 2.0 } else { at }, line + sheet.font.size as f32 / 2.0, tw, 1.0]);
            if !title.is_empty() && b.across == 0.0 {
                draw_rectangle(under[0], under[1], under[2], under[3].max(1.0), ink);
            }
            let value = l.value.as_deref().map(|v| self.value(def, v));
            let shown = match (&l.text, value) {
                (_, Some(v)) if v == "0" && l.zero.is_some() => say(l.zero.as_deref().unwrap_or_default()),
                // Words for a value ("no limit") need no unit.
                (Some(t), Some(v)) if say(t).contains("%d") && v.starts_with(char::is_alphabetic) => v,
                // Nothing chosen: no "$" or "MAN HOURS" without a number.
                (_, Some(v)) if v.is_empty() => String::new(),
                // (`~` is the original's new line; here every value starts one.)
                (Some(t), Some(v)) => say(t).trim_matches([' ', '~']).replace("%s", &v).replace("%d", &v),
                (Some(t), None) => say(t),
                (None, v) => v.unwrap_or_default(),
            };
            glyphs.clear();
            let vx = if centred { at } else { at + b.across.max(b.indent) };
            let shown = caption::ellipsize(
                &value_sheet.face(),
                &shown.to_uppercase(),
                (x + w - if centred { x } else { vx }) as i32,
            );
            text::draw_text(&value_sheet.face(), &shown, vx as i32, (line + below) as i32, align, false, &mut glyphs);
            ctx.ui.draw_glyphs(value_sheet, &glyphs, layout, WHITE);
            line += l.step.unwrap_or(b.step) + below;
        }
        self.glyphs = glyphs;
    }

    /// The chosen pilot's stats, each a heading, a row of ticks and the number.
    pub(super) fn draw_stats(
        &mut self,
        ctx: &AppContext,
        def: &StrategyDef,
        wd: &WidgetDef,
        pack: usize,
        layout: &Layout,
    ) {
        let Some(b) = &wd.stats else { return };
        let (Some(rules), Some(p)) = (def.pilots.as_ref(), self.chosen_pilot()) else { return };
        let Some(sheet) = wd.font.as_deref().and_then(|f| ctx.ui.sheet(f)) else { return };
        // What each row shows: the value and what a full bar stands for.
        let values: Vec<(f32, f32)> = b
            .rows
            .iter()
            .map(|(stat, _)| match rules.stats.iter().position(|(n, _)| n == stat) {
                Some(k) => (p.stats.get(k).copied().unwrap_or(0.0), 100.0),
                None => (p.health, p.max_health),
            })
            .collect();
        let line = Color::new(0.35, 0.45, 0.35, 1.0);
        let [x, y, w, h] = wd.rect;
        for (k, ((stat, title), (value, full))) in b.rows.iter().zip(values).enumerate() {
            let top = y + b.step * k as f32;
            let r = layout.rect([x, top, w, h]);
            draw_rectangle_lines(r[0], r[1], r[2], r[3], layout.scale.max(1.0), line);
            let image = if stat == "health" { b.health_image.as_ref().or(b.image.as_ref()) } else { b.image.as_ref() };
            let tex = image.and_then(|i| self.image_keyed(ctx, i, pack, i.starts_with("original:")));
            for t in 0..b.lit(value, full) {
                let at = x + 3.0 + b.pitch * t as f32;
                match &tex {
                    Some(tex) => {
                        let tr = layout.rect([at, top + (h - tex.height()) / 2.0, tex.width(), tex.height()]);
                        let size = DrawTextureParams { dest_size: Some(vec2(tr[2], tr[3])), ..Default::default() };
                        draw_texture_ex(tex, tr[0], tr[1], WHITE, size);
                    }
                    None => {
                        let tr = layout.rect([at, top + 3.0, b.pitch * 0.6, h - 6.0]);
                        draw_rectangle(tr[0], tr[1], tr[2], tr[3], ctx.ui.colour("accent"));
                    }
                }
            }
            let title = ctx.content.text.resolve(title).unwrap_or_else(|k| k).to_uppercase();
            let mut glyphs = std::mem::take(&mut self.glyphs);
            glyphs.clear();
            let mid = (top + h / 2.0) as i32;
            text::draw_text(&sheet.face(), &title, x as i32 - 5, mid, text::Align::Right, false, &mut glyphs);
            text::draw_text(
                &sheet.face(),
                &format!("{value:.0}"),
                (x + w) as i32 - 3,
                mid,
                text::Align::Right,
                false,
                &mut glyphs,
            );
            ctx.ui.draw_glyphs(sheet, &glyphs, layout, WHITE);
            self.glyphs = glyphs;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_callsign_is_taken_out_of_a_name() {
        assert_eq!(name_parts("Ann \"Ace\" Lee"), ("Ann Lee".into(), "Ace".into()));
        assert_eq!(name_parts("Jet Ramirez"), ("Jet Ramirez".into(), String::new()));
        assert_eq!(name_parts("Odd \"Name"), ("Odd \"Name".into(), String::new()));
    }
}
