//! # Lists that pop up on the star map
//!
//! Two small things of the original: where several objects of the map overlap, a click lists
//! their **names** to choose from (`maps.<id>.name_list`); and the **quick finder**, which the
//! right button opens on the ball that pans the map, lists the player's bases and squadrons
//! and brings the map to the one chosen (`pan: {finder: yes}`).
//!
//! A list takes the frame's input like any other prompt ([`super::prompts`]). A click beside
//! it, or Esc, closes it.

use super::*;

/// What a row of the list does.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Choice {
    /// Nothing: a heading.
    Heading,
    /// As a click on that thing alone, at this point of the map.
    Pick(Sel, [f32; 2]),
    /// The map moves to the thing, which becomes the chosen one.
    Find(Sel),
}

/// A list that is up.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Popup {
    /// Its corner: where the mouse was, pixels.
    at: Vec2,
    rows: Vec<(String, Choice)>,
}

/// Rows of design pixels high, and the most of them the window has room for.
const ROW: f32 = 14.0;

/// Half a mark of the map, design pixels (they are 10 to 16 wide).
const HALF_MARK: f32 = 6.0;

impl StrategyScreen {
    /// Every object of the map under the mouse, nearest first: those whose picture, 8 design
    /// pixels larger on every side, holds it, as in the original.
    pub(super) fn all_at(&self, def: &StrategyDef, mouse: Vec2, s: f32, origin: Vec2) -> Vec<Sel> {
        // (Inside one system only what is there can be hit, and it stands apart.)
        if self.inside_one() {
            return Vec::new();
        }
        let reach = (8.0 + HALF_MARK) * screen_height() / 480.0;
        let mut out: Vec<(f32, Sel)> = Vec::new();
        self.each_placed(def, s, |q, sel, _, by| {
            let d = origin + vec2(q[0], q[1]) * s + by - mouse;
            if d.x.abs() <= reach && d.y.abs() <= reach && !out.iter().any(|(_, x)| *x == sel) {
                out.push((d.length(), sel));
            }
        });
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.into_iter().map(|(_, sel)| sel).collect()
    }

    /// Opens the list of the names of `there`; choosing one is a click on it at `point`.
    pub(super) fn list_names(&mut self, def: &StrategyDef, mouse: Vec2, point: [f32; 2], there: &[Sel]) {
        let rows = there.iter().map(|&sel| (self.name_of(def, sel), Choice::Pick(sel, point))).collect();
        self.popup = Some(Popup { at: mouse, rows });
    }

    /// The bases and the squadrons under way, each under its heading.
    fn finder_rows(&self, def: &StrategyDef) -> Vec<(String, Choice)> {
        let c = &self.campaign;
        let mut rows = Vec::new();
        let bases = c.bases.iter().filter(|b| b.ship.is_none());
        rows.extend(bases.map(|b| (b.name.clone(), Choice::Find(Sel::System(b.system)))));
        if !rows.is_empty() {
            rows.insert(0, (def.words.finder_bases.clone(), Choice::Heading));
        }
        // (One row for a squadron: the first of its craft stands for it.)
        let lead = |k: &usize| c.craft[*k].away.is_some() && c.squadron(*k).first() == Some(k);
        let flights: Vec<usize> = (0..c.craft.len()).filter(lead).collect();
        if !flights.is_empty() {
            rows.push((def.words.finder_flights.clone(), Choice::Heading));
            rows.extend(
                flights.into_iter().map(|k| (self.squadron_name(def, &c.squadron(k)), Choice::Find(Sel::Craft(k)))),
            );
        }
        rows
    }

    /// Opens the quick finder at the mouse.
    pub(super) fn open_finder(&mut self, ctx: &AppContext, mouse: Vec2) {
        let Some(def) = ctx.content.rules.strategy.as_ref() else { return };
        let rows = self.finder_rows(def);
        if !rows.is_empty() {
            self.popup = Some(Popup { at: mouse, rows });
        }
    }

    /// Draws the list and takes the frame's input for it.
    pub(super) fn popup_list(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) {
        let Some(p) = self.popup.clone() else { return };
        let ui = &ctx.ui;
        let design = ui.skin.dialog.as_ref().map_or([640.0, 480.0], |d| d.design);
        let layout = crate::hud::Layout::new(vec2(screen_width(), screen_height()), Vec2::from(design));
        let sheet = ui.skin.tooltip.as_ref().and_then(|t| t.font.as_deref()).and_then(|f| ui.sheet(f));
        let k = layout.scale;
        let size = 11.0 * k;
        let name = |i: usize| ctx.content.text.resolve(&p.rows[i].0).unwrap_or_else(|t| t);
        let wide = (0..p.rows.len())
            .map(|i| match sheet {
                Some(s) => text::width(&s.face(), &name(i), false) as f32 * k,
                None => ui.measure(&name(i), size),
            })
            .fold(40.0 * k, f32::max)
            + 12.0 * k;
        let row = ROW * k;
        let high = row * p.rows.len() as f32;
        // Kept inside the window.
        let x = p.at.x.min(screen_width() - wide - 2.0).max(0.0);
        let y = p.at.y.min(screen_height() - high - 2.0).max(0.0);
        ui.focus.layer("popup");
        draw_rectangle(x, y, wide, high, Color::new(0.0, 0.0, 0.0, 0.92));
        let mut glyphs = Vec::new();
        let mut hit = None;
        for (i, (_, choice)) in p.rows.iter().enumerate() {
            let r = [x, y + row * i as f32, wide, row];
            let heading = *choice == Choice::Heading;
            if !heading {
                ui.focus.spot_at(r, false);
                if widgets::contains(r, input.mouse) {
                    draw_rectangle(r[0], r[1], r[2], r[3], ui.colour("highlight"));
                    if input.clicked {
                        hit = Some(*choice);
                    }
                }
            }
            let inset = if heading { 2.0 } else { 6.0 } * k;
            match sheet {
                Some(s) => {
                    glyphs.clear();
                    let at = ((vec2(r[0] + inset, r[1]) - layout.offset) / k).round();
                    let (w, h) = ((wide / k) as i32, ROW as i32);
                    let cell = [at.x as i32, at.y as i32, w, h];
                    text::draw_text_rect(&s.face(), &name(i), cell, text::Align::Left, false, &mut glyphs);
                    let ink = if heading { Color::new(0.7, 0.7, 0.7, 1.0) } else { WHITE };
                    ui.draw_glyphs(s, &glyphs, &layout, ink);
                }
                None => {
                    let ink = ui.colour(if heading { "dim" } else { "text" });
                    ui.text_in(&name(i), r[0] + inset, r[1] + row * 0.5 + size * 0.35, size, ink);
                }
            }
        }
        draw_rectangle_lines(x, y, wide, high, 1.5, ui.colour("border"));
        // (The right button that opened the finder does not close it in the same frame: this
        // runs from the frame after.)
        if input.clicked || input.escape {
            self.popup = None;
        }
        match hit {
            Some(Choice::Pick(sel, point)) => {
                self.map_answer(def, point, Some(sel), false, true);
            }
            Some(Choice::Find(sel)) => self.find(def, sel),
            Some(Choice::Heading) | None => {}
        }
    }

    /// Brings the map to `sel`, which becomes the chosen object.
    fn find(&mut self, def: &StrategyDef, sel: Sel) {
        let mut at = None;
        self.each_object(def, |q, x, _| {
            if x == sel {
                at = Some(q);
            }
        });
        if let Some(at) = at {
            self.sel = Some(sel);
            self.centre_map(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{checkout_dirs, Content, ContentConfig};

    #[test]
    fn the_finder_lists_bases_and_one_row_for_a_squadron() {
        let config = ContentConfig { pack_dirs: checkout_dirs(), no_original: true, ..Default::default() };
        let content = Content::load(&config).unwrap();
        let def = content.rules.strategy.as_ref().unwrap();
        let mut s = StrategyScreen::from_campaign(Campaign::new(def, 0, 1));
        let bases = s.campaign.bases.iter().filter(|b| b.ship.is_none()).count();
        assert_eq!(s.finder_rows(def).len(), bases + 1, "a heading and the bases");
        assert!(s.campaign.craft.len() >= 2, "the campaign starts with a squadron");
        for craft in s.campaign.craft.iter_mut().take(2) {
            craft.away = Some((7, [10.0, 20.0]));
        }
        let rows = s.finder_rows(def);
        assert_eq!(rows.len(), bases + 3, "a second heading and one squadron: {rows:?}");
        assert_eq!(rows.last().unwrap().1, Choice::Find(Sel::Craft(0)));
        s.find(def, Sel::Craft(0));
        assert_eq!(s.sel, Some(Sel::Craft(0)));
    }

    #[test]
    fn a_name_chosen_is_a_click_on_that_thing() {
        let config = ContentConfig { pack_dirs: checkout_dirs(), no_original: true, ..Default::default() };
        let content = Content::load(&config).unwrap();
        let def = content.rules.strategy.as_ref().unwrap();
        let mut s = StrategyScreen::from_campaign(Campaign::new(def, 0, 1));
        let there = [Sel::System(0), Sel::System(1)];
        s.list_names(def, Vec2::ZERO, [0.0, 0.0], &there);
        assert_eq!(s.popup.as_ref().map(|p| p.rows.len()), Some(2));
        s.map_answer(def, [0.0, 0.0], Some(there[1]), false, true);
        assert_eq!((s.sel, s.system), (Some(Sel::System(1)), Some(1)));
    }

    #[test]
    fn a_step_beyond_the_money_does_not_count() {
        let config = ContentConfig { pack_dirs: checkout_dirs(), no_original: true, ..Default::default() };
        let content = Content::load(&config).unwrap();
        let mut def = content.rules.strategy.clone().unwrap();
        let mut s = StrategyScreen::from_campaign(Campaign::new(&def, 0, 1));
        s.tab = Tab::Market;
        let item = (0..def.items.len())
            .find(|&i| def.items[i].cost > 0.0 && s.campaign.clone().buy(&def, 0, Product::Item(i), 2).is_ok())
            .expect("something is on sale");
        let price = s.campaign.purchase_cost(&def, 0, Product::Item(item), 1);
        s.campaign.money = price * 1.5;
        assert!(s.step_order(&def, Product::Item(item), 5), "without the rule every step counts");
        assert_eq!(s.ordered(Product::Item(item)), 5);
        s.set_order(&def, Product::Item(item), -5);
        def.order_limits = true;
        assert!(s.step_order(&def, Product::Item(item), 5));
        assert_eq!(s.ordered(Product::Item(item)), 1, "as many as the money is enough for");
        assert!(!s.step_order(&def, Product::Item(item), 1));
        assert!(s.step_order(&def, Product::Item(item), -1), "down always goes");
    }
}
