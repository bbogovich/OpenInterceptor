//! # The management screens' lists: order forms, hard points, pilots
//!
//! A child of the strategy screen (a child module may use its parent's private fields).
//! It holds what the hangar and trading screens need beyond plain lists:
//!
//! * **per-list state** ([`ListState`]): a screen may show several lists at once (the
//!   docked craft, and the items that fit the chosen hard point), each with its own
//!   selection and scroll. The strategy screen's code works on *the* list; [`swap`]
//!   puts one list's state in that place while it is drawn;
//! * the **order form** ([`Order`]): quantities per product, edited in the list's `#`
//!   column and submitted or cancelled as a whole;
//! * the **rows** of the lists `ships`, `fit`, `pilots`, `recruits`, `sell`, `transfer`.
//!
//! [`swap`]: StrategyScreen::swap_list

use super::*;
use crate::campaign::orders::OrderKind;
use crate::content::screens::UiAction;

/// One list's own state, kept while other lists are drawn.
#[derive(Debug, Clone, Default)]
pub(super) struct ListState {
    tab: Tab,
    list: ListView,
    last_click: (usize, f64),
    arrows: [listbox::Repeat; 2],
    /// The chosen hard point, counted among the list's `kinds`.
    socket: usize,
    kinds: Vec<String>,
    ring: Option<String>,
    groups: Vec<(String, Vec<String>)>,
    /// The chosen craft when a `ships` list was last drawn.
    followed: Option<usize>,
}

/// The order form being filled in: quantities for one kind of order at one base.
#[derive(Debug, Clone, Default)]
pub(super) struct Order {
    /// The list and base the quantities are for; another list or base starts a new form.
    pub(super) of: Option<(Tab, usize)>,
    pub(super) lines: Vec<(Product, u32)>,
}

impl Order {
    /// The quantity ordered of a product.
    pub(super) fn count(&self, p: Product) -> u32 {
        self.lines.iter().find(|(q, _)| *q == p).map_or(0, |(_, n)| *n)
    }

    /// Changes a product's quantity by `by`, between 0 and `max`.
    pub(super) fn change(&mut self, p: Product, by: i32, max: u32) {
        let n = (self.count(p) as i64 + by as i64).clamp(0, max as i64) as u32;
        self.lines.retain(|(q, _)| *q != p);
        if n > 0 {
            self.lines.push((p, n));
        }
    }
}

/// Most of one product a form orders at once.
const MOST: u32 = 999;

/// The hard points of a hull whose slot kind is one of `kinds` (empty: all of them), in
/// order: `(slot kind, number within its kind)`.
pub(super) fn hard_points(slots: &[(String, u32)], kinds: &[String]) -> Vec<(String, usize)> {
    slots
        .iter()
        .filter(|(k, _)| kinds.is_empty() || kinds.contains(k))
        .flat_map(|(k, n)| (0..*n as usize).map(move |i| (k.clone(), i)))
        .collect()
}

/// The hard points by socket: the hull's `layout` where it has one (what it does not name
/// takes the free sockets after it), else simply in order. `None`: a closed socket.
pub(super) fn ring_points(
    hull: &crate::content::strategy::Hull,
    layout: Option<&str>,
    kinds: &[String],
) -> crate::content::strategy::Ring {
    let mut left = hard_points(&hull.slots, kinds);
    let Some((_, sockets)) = layout.and_then(|l| hull.sockets.iter().find(|(name, _)| name == l)) else {
        return left.into_iter().map(Some).collect();
    };
    let mut ring: Vec<_> = sockets
        .iter()
        .map(|s| {
            let k = left.iter().position(|p| Some(p) == s.as_ref())?;
            Some(left.remove(k))
        })
        .collect();
    // (A pack may give a hull more hard points than its layout knows: none is lost.)
    ring.extend(left.into_iter().map(Some));
    ring
}

/// The item fitted in hard point `n` of slot `kind`.
pub(super) fn fitted(cr: &crate::campaign::Craft, kind: &str, n: usize) -> Option<usize> {
    cr.fit.iter().filter(|(k, _)| k == kind).map(|(_, i)| *i).nth(n)
}

/// What hard point `n` of slot `kind` carries: the item fitted, or while the craft has
/// nothing of that kind the basic issue (`factory_fit`), else the class's standard one.
fn carried(def: &StrategyDef, cr: &crate::campaign::Craft, kind: &str, n: usize) -> Option<usize> {
    if cr.fit.iter().any(|(k, _)| k == kind) {
        return fitted(cr, kind, n);
    }
    if let Some((_, ranks)) = def.hulls[cr.hull].factory.iter().find(|(k, _)| k == kind) {
        let points = ranks.iter().filter(|r| **r > 0).count();
        return def.basic_issue(kind).filter(|_| n < points);
    }
    let (_, items) = def.hulls[cr.hull].standard.iter().find(|(k, _)| k == kind)?;
    let id = items.get(n)?;
    def.items.iter().position(|i| i.id == *id)
}

/// Parts rows of products under the headings `groups` names, in that order; a heading without
/// rows is left out. Rows that are no product come last, as they were.
pub(super) fn grouped(def: &StrategyDef, rows: Vec<Row>, groups: &[(String, Vec<String>)]) -> Vec<Row> {
    let kind = |r: &Row| match r.order {
        Some(Product::Item(i)) => Some(def.items[i].kind.as_str()),
        Some(Product::Hull(_) | Product::Craft(_)) => Some("craft"),
        _ => None,
    };
    let named = |k: &str| groups.iter().any(|(_, kinds)| kinds.iter().any(|x| x == k));
    let mut out = Vec::with_capacity(rows.len() + groups.len());
    for (name, kinds) in groups {
        let mine =
            |r: &&Row| kind(r).is_some_and(|k| if kinds.is_empty() { !named(k) } else { kinds.iter().any(|x| x == k) });
        let start = out.len();
        out.push(Row { text: name.clone(), heading: true, ..Default::default() });
        out.extend(rows.iter().filter(mine).cloned().map(|mut r| {
            // Set in a little under their heading.
            if let Some(first) = r.cells.first_mut() {
                first.insert_str(0, "  ");
            }
            r
        }));
        if out.len() == start + 1 {
            out.pop();
        }
    }
    out.extend(rows.into_iter().filter(|r| kind(r).is_none()));
    out
}

/// A pilot's picture (`pilots.faces`; none without them).
fn face_picture(def: &StrategyDef, p: &crate::campaign::Pilot) -> Option<String> {
    let rules = def.pilots.as_ref()?;
    let first = p.name.split_whitespace().next().unwrap_or_default();
    let set = rules.face_sets.iter().find(|(names, _)| names.iter().any(|n| n.trim() == first));
    let faces = set.map_or(&rules.faces, |(_, faces)| faces);
    faces.get(p.face.checked_rem(faces.len())?).cloned()
}

/// An item's icon among a list's `slot_icons`: by its id, else by its kind.
pub(super) fn icon_of(
    style: &crate::content::screens::ListStyle,
    item: &crate::content::strategy::Item,
) -> Option<String> {
    let by = |key: &str| style.slot_icons.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    by(&item.id).or_else(|| by(&item.kind))
}

/// The 3D model that stands for an item in a socket (`items.<id>.shows`), unless the list has a
/// picture made for this very item.
pub(super) fn model_of(
    rules: &crate::content::rules::Ruleset,
    style: &crate::content::screens::ListStyle,
    item: &crate::content::strategy::Item,
) -> Option<view3d::Subject> {
    if style.slot_icons.iter().any(|(k, _)| *k == item.id) {
        return None;
    }
    view3d::Subject::named(rules, item.shows.as_deref()?)
}

/// The picture a list's `pictures` table has for an id.
fn named_picture(style: &crate::content::screens::ListStyle, id: &str) -> Option<String> {
    style.pictures.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone())
}

impl StrategyScreen {
    /// Exchanges the state of the list `key` with the one in use. Calling it twice puts
    /// everything back.
    pub(super) fn swap_list(&mut self, key: (usize, usize)) {
        let mut s = self.lists.remove(&key).unwrap_or_default();
        std::mem::swap(&mut s.tab, &mut self.tab);
        std::mem::swap(&mut s.list, &mut self.list);
        std::mem::swap(&mut s.last_click, &mut self.last_click);
        std::mem::swap(&mut s.arrows, &mut self.arrows);
        std::mem::swap(&mut s.socket, &mut self.socket);
        std::mem::swap(&mut s.kinds, &mut self.kinds);
        std::mem::swap(&mut s.ring, &mut self.ring);
        std::mem::swap(&mut s.groups, &mut self.groups);
        std::mem::swap(&mut s.followed, &mut self.followed);
        self.lists.insert(key, s);
    }

    /// Makes `key` the list in use, starting it on `tab` when it is new or changed. The
    /// last list drawn stays in use after the frame: the keyboard and `list(…)` act on it.
    pub(super) fn enter_list(&mut self, key: (usize, usize), tab: Tab, kinds: &[String], ring: Option<&str>) {
        if self.active != Some(key) {
            if let Some(old) = self.active {
                self.swap_list(old);
            }
            self.swap_list(key);
            self.active = Some(key);
        }
        if self.tab != tab {
            self.open(tab);
        }
        if self.kinds != kinds {
            self.kinds = kinds.to_vec();
        }
        if self.ring.as_deref() != ring {
            self.ring = ring.map(str::to_string);
        }
    }

    /// The craft the hangar's lists are about: the one chosen, else the current base's
    /// first.
    pub(super) fn chosen_craft(&self) -> Option<usize> {
        let craft = &self.campaign.craft;
        let here = |k: &usize| craft.get(*k).is_some_and(|c| c.base == self.base);
        Some(self.craft).filter(here).or_else(|| (0..craft.len()).find(here))
    }

    /// Keeps the `ships` list's selection and the chosen craft together: whichever changed
    /// since the list was last drawn wins, so every screen of the hangar shows one craft.
    pub(super) fn follow_craft(&mut self, rows: &[Row]) {
        if self.tab != Tab::Ships {
            return;
        }
        let craft_of = |r: &Row| match r.about {
            Some(Act::AssignPilot(k)) => Some(k),
            _ => None,
        };
        let chosen = self.chosen_craft();
        if self.followed != chosen {
            self.list.selected = rows.iter().position(|r| craft_of(r) == chosen).unwrap_or(0);
        } else if let Some(k) = rows.get(self.list.selected).and_then(craft_of) {
            self.craft = k;
        }
        self.followed = self.chosen_craft();
    }

    /// The chosen craft's hard points among the list's kinds, by socket, each with what it
    /// carries (`None`: a closed socket).
    pub(super) fn sockets(&self, def: &StrategyDef) -> Vec<Option<Option<usize>>> {
        let Some(k) = self.chosen_craft() else { return Vec::new() };
        let cr = &self.campaign.craft[k];
        let points = ring_points(&def.hulls[cr.hull], self.ring.as_deref(), &self.kinds);
        points.iter().map(|p| p.as_ref().map(|(kind, n)| carried(def, cr, kind, *n))).collect()
    }

    /// The chosen socket: the one clicked, or the first that is open.
    fn chosen_socket(&self, open: impl Fn(usize) -> bool, count: usize) -> Option<usize> {
        Some(self.socket).filter(|s| *s < count && open(*s)).or_else(|| (0..count).find(|s| open(*s)))
    }

    /// The sockets of a list with `slots`: the chosen craft's hard points of its `kinds`.
    pub(super) fn draw_sockets(
        &mut self,
        ctx: &AppContext,
        def: &StrategyDef,
        style: &crate::content::screens::ListStyle,
        pack: usize,
        layout: &crate::hud::Layout,
        input: &Input,
    ) {
        // Sockets on the art (Equip Ships' ring, §13.2): the selected craft's hard points
        // as icons only — the fitted item's icon by kind, the unusable sprite past the
        // hull's hard points, the selection overlay at (+1, +1). A click selects a socket.
        if !style.slots.is_empty() {
            let points = self.sockets(def);
            let open = |j: usize| points.get(j).is_some_and(|p| p.is_some());
            let chosen = self.chosen_socket(open, points.len());
            for (j, slot) in style.slots.iter().enumerate() {
                let [sw, sh] = style.slot_size;
                let sr = layout.rect([slot[0] - sw / 2.0, slot[1] - sh / 2.0, sw, sh]);
                if open(j) {
                    ctx.ui.focus.spot(sr);
                }
                if input.clicked_in(sr) && open(j) {
                    self.socket = j;
                }
                if let (true, Some(Some(Some(item)))) = (input.looked_up_in(sr), points.get(j)) {
                    self.look_up = Some(format!("items.{}", def.items[*item].id));
                }
                // A model of what is fitted, on the empty socket, seen from the side and a little
                // from the front and above, so that long things lie across it.
                let fitted = points.get(j).copied().flatten().flatten().filter(|_| !self.covered);
                let model = fitted.and_then(|i| model_of(&ctx.content.rules, style, &def.items[i]));
                let modelled = model.is_some();
                self.views.extend(model.map(|subject| view3d::View {
                    subject,
                    rect: sr,
                    yaw: 0.9,
                    pitch: 0.35,
                    // (Just fits: the socket's rim is round, and so is what the camera leaves room for.)
                    zoom: 1.0,
                }));
                let image = match points.get(j) {
                    Some(Some(Some(_))) if modelled => style.slot_empty.clone(),
                    None | Some(None) => style.slot_unusable.clone(),
                    Some(Some(Some(item))) => icon_of(style, &def.items[*item]),
                    Some(Some(None)) => style.slot_empty.clone(),
                };
                let mut images = vec![(image, 0.0)];
                if Some(j) == chosen {
                    images.push((style.slot_selected.clone(), 1.0));
                }
                for (img, d) in images {
                    let Some(img) = img else { continue };
                    // (The overlay is the one drawn a pixel off.)
                    let soft = if d > 0.0 { style.slot_feather } else { 0 };
                    let key = img.starts_with("original:");
                    // (Only the original's overlay sits a pixel off its socket.)
                    let d = if key { d } else { 0.0 };
                    let Some(tex) = self.images.feathered(ctx, &img, pack, key, soft) else { continue };
                    // Its own size, or the socket's if that is smaller (art painted larger
                    // than the design space, to stay sharp).
                    let fit = (sw / tex.width()).min(sh / tex.height()).min(1.0);
                    let (w, h) = (tex.width() * fit, tex.height() * fit);
                    let rr = layout.rect([slot[0] - w / 2.0 + d, slot[1] - h / 2.0 + d, w, h]);
                    draw_texture_ex(
                        &tex,
                        rr[0],
                        rr[1],
                        WHITE,
                        DrawTextureParams { dest_size: Some(vec2(rr[2], rr[3])), ..Default::default() },
                    );
                }
            }
        }
    }

    /// A list as a grid of icons (`grid:`), a page at a time. Returns the act of the cell
    /// clicked; the row under the cursor (else the selected one) fills `detail`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_icons(
        &mut self,
        ctx: &AppContext,
        def: &StrategyDef,
        wd: &crate::content::screens::WidgetDef,
        pack: usize,
        layout: &crate::hud::Layout,
        input: &Input,
        rows: &[Row],
    ) -> Option<Act> {
        let style = &wd.list;
        let sheet = wd.font.as_deref().and_then(|f| ctx.ui.sheet(f))?;
        self.page = style.grid.len();
        // Whole pages only, so a cell keeps its place when the grid turns.
        self.list.selected = self.list.selected.min(rows.len().saturating_sub(1));
        self.list.first = self.list.first.min(rows.len().saturating_sub(1)) / self.page * self.page;
        let mut glyphs = std::mem::take(&mut self.glyphs);
        let mut shown = None;
        let mut hit = None;
        // The cells themselves, whether anything is in them or not.
        if let Some(t) =
            style.grid_cell.clone().and_then(|i| self.image_keyed(ctx, &i, pack, i.starts_with("original:")))
        {
            for at in &style.grid {
                let [w, h] = [t.width().min(style.grid_size[0]), t.height().min(style.grid_size[1].max(t.height()))];
                let r = layout.rect([at[0] - w / 2.0, at[1] - h / 2.0, w, h]);
                let size = DrawTextureParams { dest_size: Some(vec2(r[2], r[3])), ..Default::default() };
                draw_texture_ex(&t, r[0], r[1], WHITE, size);
            }
        }
        // With words for the hard point, rows without an item (nothing fits; take it out)
        // are told there or are a button's work, and have no cell.
        let items = |r: &&Row| style.point.is_none() || matches!(r.acts.first(), Some((_, Act::Fit(_))));
        let rows: Vec<Row> = rows.iter().filter(items).cloned().collect();
        let rows = rows.as_slice();
        for ((i, row), at) in rows.iter().enumerate().skip(self.list.first).zip(&style.grid) {
            let [w, h] = style.grid_size;
            let cell = [at[0] - w / 2.0, at[1] - h / 2.0, w, h];
            let sr = layout.rect(cell);
            let inside = widgets::contains(sr, input.mouse);
            if inside {
                shown = Some(i);
            }
            ctx.ui.focus.spot_at(sr, i == self.list.selected);
            if input.looked_up_in(sr) {
                self.look_up = self.thing(def, row);
            }
            if input.clicked_in(sr) {
                let now = get_time();
                let again = self.last_click.0 == i && now - self.last_click.1 < 0.4;
                if !style.pick || again {
                    hit = row.default_act();
                }
                self.last_click = (i, now);
                self.list.selected = i;
            }
            let icon = row.icon.and_then(|k| icon_of(style, &def.items[k])).or_else(|| match row.acts.first() {
                Some((_, Act::Build(m))) => named_picture(style, &def.modules[*m].id),
                _ => row.picture.clone(),
            });
            let mut images = vec![(icon, 0.0)];
            if style.pick && i == self.list.selected {
                images.push((style.slot_selected.clone(), 0.0));
            } else if inside && !style.pick && style.grid_cell.is_none() {
                images.push((style.slot_selected.clone(), 1.0));
            }
            let mut drawn = false;
            for (img, d) in images {
                let soft = if d > 0.0 { style.slot_feather } else { 0 };
                let load = |i: String| self.images.feathered(ctx, &i, pack, i.starts_with("original:"), soft);
                let Some(t) = img.and_then(load) else { continue };
                drawn |= d == 0.0;
                // Portraits are painted larger than their cells, to stay sharp.
                let fit = if style.pick { (w / t.width()).min(h / t.height()) } else { 1.0 };
                let (tw, th) = (t.width() * fit, t.height() * fit);
                let r = layout.rect([at[0] - tw / 2.0 + d, at[1] - th / 2.0 + d, tw, th]);
                let size = DrawTextureParams { dest_size: Some(vec2(r[2], r[3])), ..Default::default() };
                draw_texture_ex(&t, r[0], r[1], WHITE, size);
            }
            // An item without a picture is named in its cell.
            if !drawn {
                glyphs.clear();
                text::draw_text_top(&sheet.face(), &row.text, cell.map(|v| v as i32), &mut glyphs);
                ctx.ui.draw_glyphs(sheet, &glyphs, layout, WHITE);
            }
        }
        // Cells nobody has, on the last page.
        let used = rows.len() - self.list.first.min(rows.len());
        if let Some(t) = style
            .slot_empty
            .clone()
            .filter(|_| style.pick)
            .and_then(|i| self.image_keyed(ctx, &i, pack, i.starts_with("original:")))
        {
            for at in style.grid.iter().skip(used) {
                let [w, h] = style.grid_size;
                let r = layout.rect([at[0] - w / 2.0, at[1] - h / 2.0, w, h]);
                let size = DrawTextureParams { dest_size: Some(vec2(r[2], r[3])), ..Default::default() };
                draw_texture_ex(&t, r[0], r[1], WHITE, size);
            }
        }
        // The one selected, whoever the pointer passes, when its buttons are elsewhere.
        let selected = rows.get(shown.filter(|_| !style.pick).unwrap_or(self.list.selected));
        if style.pick {
            self.picture = selected.and_then(|r| r.picture.clone());
            self.focus = selected.and_then(|r| r.about.or(r.acts.first().map(|(_, a)| *a)));
        }
        if let (Some(p), Some(d)) = (&style.point, style.detail) {
            let df = style.detail_font.as_deref().and_then(|f| ctx.ui.sheet(f)).unwrap_or(sheet);
            let words = self.point_words(ctx, def, p, rows.is_empty(), shown.and_then(|i| rows.get(i)));
            // Two parts, one above the other: what it is, and what is in it.
            for (k, part) in words.iter().enumerate() {
                glyphs.clear();
                let half = d[3] / 2.0;
                let r = [d[0], d[1] + half * k as f32, d[2], half].map(|v| v as i32);
                text::draw_text_rect(&df.face(), part, r, text::Align::Centre, false, &mut glyphs);
                ctx.ui.draw_glyphs(df, &glyphs, layout, WHITE);
            }
        } else if let (Some(row), Some(d)) = (selected, style.detail) {
            let df = style.detail_font.as_deref().and_then(|f| ctx.ui.sheet(f)).unwrap_or(sheet);
            glyphs.clear();
            let words = row.detail.as_deref().unwrap_or(&row.text);
            text::draw_text_top(&df.face(), words, d.map(|v| v as i32), &mut glyphs);
            ctx.ui.draw_glyphs(df, &glyphs, layout, WHITE);
        }
        self.glyphs = glyphs;
        hit
    }

    /// The two texts about the chosen hard point: its name; and what it carries, or what a
    /// click on the item under the cursor would fit.
    fn point_words(
        &self,
        ctx: &AppContext,
        def: &StrategyDef,
        p: &crate::content::screens::PointText,
        nothing: bool,
        under: Option<&Row>,
    ) -> [String; 2] {
        let say = |t: &str| ctx.content.text.resolve(t).unwrap_or_else(|k| k);
        let Some((craft, kind, n)) = self.chosen_point(def) else { return Default::default() };
        let name =
            p.names.iter().find(|(k, _)| *k == kind).map_or_else(|| crate::content::label(&kind), |(_, v)| say(v));
        let title = format!("{name}{}", say(&p.suffix));
        if let Some(item) = under.and_then(|r| r.icon) {
            let install = say(&p.install).replace("%s", &def.items[item].name);
            return [
                title,
                format!(
                    "{install}{}",
                    say(&p.stock).replace("%d", &self.campaign.stock_at(self.base, item).to_string())
                ),
            ];
        }
        let now = carried(def, &self.campaign.craft[craft], &kind, n);
        let mut text = now.map_or_else(|| say(&p.empty), |i| def.items[i].name.clone());
        if nothing {
            text += &format!("~({})", say(&p.none));
        }
        [title, text]
    }

    /// An editable cell: the ordered quantity between a - and a +. Returns the change asked
    /// for; Shift steps by ten, and holding the button repeats.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_stepper(
        &mut self,
        ctx: &AppContext,
        wd: &crate::content::screens::WidgetDef,
        pack: usize,
        layout: &crate::hud::Layout,
        input: &Input,
        cell: [i32; 4],
        product: Product,
        glyphs: &mut Vec<text::Placed>,
    ) -> Option<i32> {
        let sheet = wd.font.as_deref().and_then(|f| ctx.ui.sheet(f))?;
        let held = input.down;
        let ticks = (get_time() * 60.0) as u64;
        if let [up, down] = wd.list.spinner.as_slice() {
            // The number, then an arrow up and one down.
            let images = [up, down].map(|i| self.image_keyed(ctx, i, pack, i.starts_with("original:")));
            glyphs.clear();
            let n = self.ordered(product).to_string();
            let number = [cell[0], cell[1], 22, cell[3]];
            text::draw_text_rect(&sheet.face(), &n, number, text::Align::Left, false, glyphs);
            ctx.ui.draw_glyphs(sheet, glyphs, layout, WHITE);
            glyphs.clear();
            let mut change = None;
            for (k, tex) in images.into_iter().enumerate() {
                let (w, h) = tex.as_ref().map_or((10.0, 12.0), |t| (t.width(), t.height()));
                let x = (cell[0] + 24) as f32 + k as f32 * (w + 2.0);
                let r = layout.rect([x, cell[1] as f32 + (cell[3] as f32 - h) / 2.0 + 2.0, w, h]);
                ctx.ui.focus.spot(r);
                if self.step_held(product, k, r, input) {
                    let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
                    let step = if shift { 10 } else { 1 };
                    change = Some(if k == 0 { step } else { -step });
                }
                if let Some(t) = tex {
                    let lit = if input.down && widgets::contains(r, input.mouse) { 0.6 } else { 1.0 };
                    let size = DrawTextureParams { dest_size: Some(vec2(r[2], r[3])), ..Default::default() };
                    draw_texture_ex(&t, r[0], r[1], Color::new(lit, lit, lit, 1.0), size);
                }
            }
            return change;
        }
        // Each side's hot spot is wider than its picture, which is only a few pixels.
        let side = 14.min(cell[2] / 3);
        let mut change = None;
        for (k, x) in [cell[0], cell[0] + cell[2] - side].into_iter().enumerate() {
            let hot = [x, cell[1], side, cell[3]];
            let sr = layout.rect(hot.map(|v| v as f32));
            let inside = widgets::contains(sr, input.mouse);
            ctx.ui.focus.spot(sr);
            let down = held && inside;
            // One repeat timer serves every row: only one button can be held at a time.
            if input.clicked && inside {
                self.stepping = Some((product, k, Default::default()));
            }
            if let Some((p, side, repeat)) = &mut self.stepping {
                let here = *p == product && *side == k;
                if here && repeat.update(ticks, input.clicked && inside, down, 20, 5) {
                    let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
                    let step = if shift { 10 } else { 1 };
                    change = Some(if k == 0 { -step } else { step });
                }
            }
            let image = wd.list.steppers.get(usize::from(down)).or(wd.list.steppers.first()).cloned();
            match image.and_then(|i| self.image_keyed(ctx, &i, pack, i.starts_with("original:"))) {
                Some(t) => {
                    let (w, h) = (t.width(), t.height());
                    let at =
                        [x as f32 + (side as f32 - w) / 2.0, cell[1] as f32 + (cell[3] as f32 - h) / 2.0 + 2.0, w, h];
                    let r = layout.rect(at);
                    let size = DrawTextureParams { dest_size: Some(vec2(r[2], r[3])), ..Default::default() };
                    draw_texture_ex(&t, r[0], r[1], WHITE, size);
                }
                None => {
                    glyphs.clear();
                    let sign = if k == 0 { "-" } else { "+" };
                    text::draw_text_rect(&sheet.face(), sign, hot, text::Align::Centre, false, glyphs);
                    ctx.ui.draw_glyphs(sheet, glyphs, layout, WHITE);
                }
            }
        }
        glyphs.clear();
        let n = self.ordered(product).to_string();
        text::draw_text_rect(&sheet.face(), &n, cell, text::Align::Centre, false, glyphs);
        ctx.ui.draw_glyphs(sheet, glyphs, layout, WHITE);
        glyphs.clear();
        change
    }

    /// Whether the arrow `side` of a product's quantity, at `r`, steps now: on the press, then
    /// repeating while it is held.
    fn step_held(&mut self, product: Product, side: usize, r: [f32; 4], input: &Input) -> bool {
        let inside = widgets::contains(r, input.mouse);
        let pressed = input.clicked && inside;
        if pressed {
            self.stepping = Some((product, side, Default::default()));
        }
        let ticks = (get_time() * 60.0) as u64;
        match &mut self.stepping {
            Some((p, s, repeat)) if *p == product && *s == side => {
                repeat.update(ticks, pressed, input.down && inside, 20, 5)
            }
            _ => false,
        }
    }

    /// The chosen hard point of the chosen craft, for the list in use.
    pub(super) fn chosen_point(&self, def: &StrategyDef) -> Option<(usize, String, usize)> {
        let k = self.chosen_craft()?;
        let points = ring_points(&def.hulls[self.campaign.craft[k].hull], self.ring.as_deref(), &self.kinds);
        let socket = self.chosen_socket(|j| points[j].is_some(), points.len())?;
        let (kind, n) = points[socket].clone()?;
        Some((k, kind, n))
    }

    /// What a list's order form does (`None`: the list orders nothing).
    fn order_kind(&self, def: &StrategyDef, tab: Tab) -> Option<OrderKind> {
        match tab {
            Tab::Market => Some(OrderKind::Buy),
            Tab::Factory => Some(OrderKind::Make),
            Tab::Sell => Some(OrderKind::Sell),
            Tab::Transfer if crate::campaign::haulage::carriers(def).is_some() => {
                let [from, to] = self.ways(def)?;
                Some(OrderKind::Send { from, to, by: self.ship_choice() })
            }
            Tab::Transfer => Some(OrderKind::Transfer(self.destination(def))),
            _ => None,
        }
    }

    /// The base transfers go to: the one chosen, else the next one after the current.
    pub(super) fn destination(&self, def: &StrategyDef) -> usize {
        match self.dest {
            Some(d) if d != self.base && self.campaign.workplace(def, d) => d,
            _ => self.campaign.next_workplace(def, self.base, 1),
        }
    }

    /// Chooses the next base to send transfers to.
    pub(super) fn next_destination(&mut self, def: &StrategyDef) {
        let mut d = self.campaign.next_workplace(def, self.destination(def), 1);
        if d == self.base {
            d = self.campaign.next_workplace(def, d, 1);
        }
        self.dest = Some(d);
    }

    /// The form's quantity of a product in the list in use.
    pub(super) fn ordered(&self, p: Product) -> u32 {
        if self.order.of == Some((self.tab, self.base)) {
            self.order.count(p)
        } else {
            0
        }
    }

    /// A step of a product's quantity. With `economy.order_limits` one beyond the money or the
    /// room there is does not count, and is heard to be refused.
    pub(super) fn change_order(&mut self, ctx: &AppContext, def: &StrategyDef, p: Product, by: i32) {
        if self.step_order(def, p, by) {
            return;
        }
        if ctx.content.rules.sounds.contains_key("ui_refuse") {
            ctx.sounds.play_ui("ui_refuse");
        }
    }

    /// Changes the form as far as the limits allow; `false`: not at all.
    pub(super) fn step_order(&mut self, def: &StrategyDef, p: Product, by: i32) -> bool {
        if by <= 0 || !def.order_limits {
            self.set_order(def, p, by);
            return true;
        }
        // (A step of ten may fit in part.)
        for n in (1..=by).rev() {
            let before = self.order.clone();
            self.set_order(def, p, n);
            if self.order_fits(def) {
                return true;
            }
            self.order = before;
        }
        false
    }

    /// Whether the form could be carried out as it stands: tried on a copy of the campaign,
    /// which knows every rule already.
    fn order_fits(&self, def: &StrategyDef) -> bool {
        let Some((tab, _)) = self.order.of else { return true };
        let mut trial = self.campaign.clone();
        match self.order_kind(def, tab) {
            // (Production is paid and stored unit by unit, later.)
            Some(OrderKind::Make) => true,
            Some(kind) => trial.place_order(def, self.base, kind, &self.order.lines).is_ok(),
            None if tab == Tab::Recruits => {
                let mut hired: Vec<usize> = self
                    .order
                    .lines
                    .iter()
                    .filter_map(|(p, _)| match p {
                        Product::Pilot(i) => Some(*i),
                        _ => None,
                    })
                    .collect();
                hired.sort_unstable_by(|a, b| b.cmp(a));
                hired.into_iter().all(|i| trial.hire(def, i).is_ok())
            }
            None => true,
        }
    }

    /// Changes the form's quantity of a product: never below 0, and never more than the
    /// store holds when it is sold or sent away.
    pub(super) fn set_order(&mut self, def: &StrategyDef, p: Product, by: i32) {
        let of = Some((self.tab, self.base));
        if self.order.of != of {
            self.order = Order { of, lines: Vec::new() };
        }
        let max = match (self.tab, p) {
            (Tab::Sell | Tab::Transfer, Product::Item(i)) => self.here(def, i),
            // A person is one.
            (_, Product::Pilot(_) | Product::Craft(_)) => 1,
            _ => MOST,
        };
        self.order.change(p, by, max);
    }

    /// How many of an item the current base has in store.
    fn here(&self, def: &StrategyDef, item: usize) -> u32 {
        if self.tab == Tab::Transfer && crate::campaign::haulage::carriers(def).is_some() {
            return self.campaign.sendable(def, self.origin(def), item);
        }
        self.campaign.on_hand(def, self.base, item)
    }

    /// Submits the form, after the campaign's question if it has one (`words.ask_…`).
    pub(super) fn submit_order(&mut self, def: &StrategyDef) {
        let w = &def.words;
        let text = match self.order.of.map(|(tab, _)| tab) {
            _ if self.order.lines.is_empty() => "",
            Some(Tab::Pilots) => &w.ask_dismiss,
            Some(Tab::Sell) => &w.ask_sell,
            Some(Tab::Transfer) | None => "",
            Some(_) => &w.ask_buy,
        };
        if text.is_empty() {
            self.place_form(def);
        } else {
            self.confirm = Some((text.to_string(), Act::PlaceOrder));
        }
    }

    /// Carries out the form; it is emptied only when the order was taken.
    pub(super) fn place_form(&mut self, def: &StrategyDef) {
        if let Some((tab @ (Tab::Recruits | Tab::Pilots), _)) = self.order.of {
            return self.submit_pilots(def, tab);
        }
        let Some(kind) = self.order.of.and_then(|(tab, _)| self.order_kind(def, tab)) else {
            self.say("Nothing is on the order form");
            return;
        };
        let lines = std::mem::take(&mut self.order.lines);
        match self.campaign.place_order(def, self.base, kind, &lines) {
            Ok(()) => self.say(match kind {
                OrderKind::Buy => "Purchase order placed",
                OrderKind::Sell => "Sold",
                OrderKind::Make => "Production order placed",
                OrderKind::Transfer(_) | OrderKind::Send { .. } => "Transfer on its way",
            }),
            Err(e) => {
                self.order.lines = lines;
                self.say(e);
            }
        }
    }

    /// Hires the recruits ticked, or dismisses the pilots ticked.
    fn submit_pilots(&mut self, def: &StrategyDef, tab: Tab) {
        let pilot = |(p, _): &(Product, u32)| match p {
            Product::Pilot(i) => Some(*i),
            _ => None,
        };
        let mut chosen: Vec<usize> = std::mem::take(&mut self.order.lines).iter().filter_map(pilot).collect();
        if chosen.is_empty() {
            self.say("Nobody is on the order form");
            return;
        }
        // From the last to the first: each one leaving moves up those after them.
        chosen.sort_unstable_by(|a, b| b.cmp(a));
        let mut done = 0;
        for i in chosen {
            let result = if tab == Tab::Recruits { self.campaign.hire(def, i) } else { self.campaign.dismiss(i) };
            match result {
                Ok(()) => done += 1,
                Err(e) => {
                    self.say(e);
                    return;
                }
            }
        }
        self.say(match tab {
            Tab::Recruits => format!("{done} hired"),
            _ => format!("{done} dismissed"),
        });
    }

    /// Holds back `action` when it leaves the page with goods still on the form, and asks
    /// (`words.ask_leave_form`); lets the one held back go once the answer was yes.
    pub(super) fn leave_form(&mut self, def: &StrategyDef, action: Option<UiAction>) -> Option<UiAction> {
        if let Some((held, true)) = &self.leaving {
            let held = held.clone();
            self.leaving = None;
            return Some(held);
        }
        let leaves = matches!(
            action,
            Some(UiAction::Open(_) | UiAction::MenuOpen(_) | UiAction::Replace(_) | UiAction::Back | UiAction::Base(_))
        );
        let ask = &def.words.ask_leave_form;
        if !leaves || ask.is_empty() || self.order.lines.is_empty() {
            return action;
        }
        self.confirm = Some((ask.clone(), Act::LeaveForm));
        self.leaving = action.map(|a| (a, false));
        None
    }

    pub(super) fn cancel_order(&mut self) {
        self.order.lines.clear();
    }

    /// The money the form comes to.
    pub(super) fn order_total(&self, def: &StrategyDef) -> f64 {
        if matches!(self.order.of, Some((Tab::Recruits, _))) {
            // (Each candidate may have a price of their own.)
            let fee = |(p, _): &(Product, u32)| match p {
                Product::Pilot(i) => self.campaign.recruits.get(*i).map_or(0.0, |p| Campaign::hire_fee(def, p) as f64),
                _ => 0.0,
            };
            return self.order.lines.iter().map(fee).sum();
        }
        let kind = self.order.of.and_then(|(tab, _)| self.order_kind(def, tab));
        kind.map_or(0.0, |k| self.campaign.order_total(def, self.base, k, &self.order.lines))
    }

    /// The store room the form's items take.
    pub(super) fn order_size(&self, def: &StrategyDef) -> f32 {
        let size = |(p, n): &(Product, u32)| match p {
            Product::Item(i) => def.items[*i].size * *n as f32,
            _ => 0.0,
        };
        // (An empty sum of f32 is -0.0, which would print its sign.)
        self.order.lines.iter().map(size).sum::<f32>() + 0.0
    }

    /// The rows of the lists this module adds (`None`: another list).
    pub(super) fn form_rows(&self, def: &StrategyDef) -> Option<Vec<Row>> {
        let c = &self.campaign;
        let mut rows = Vec::new();
        match self.tab {
            // The craft docked at the current base: name, pilot, hull class.
            Tab::Ships => {
                for (k, cr) in c.craft.iter().enumerate().filter(|(_, cr)| cr.base == self.base) {
                    let pilot = c.flown_by(def, k, "Not assigned");
                    let away = if cr.away.is_some() { " (away)" } else { "" };
                    // (What a battle left of it, while it is being repaired.)
                    let hurt = match cr.repair_days(def).filter(|_| cr.away.is_none()) {
                        Some(_) => format!(" - {}", super::facts::craft_state(def, cr, "")),
                        None => String::new(),
                    };
                    let mut row = Row::new(format!("{}{away} - {pilot}{hurt}", cr.name), Act::None).cells(vec![
                        format!("{}{away}", cr.name),
                        pilot,
                        def.hulls[cr.hull].name.clone(),
                    ]);
                    row.about = Some(Act::AssignPilot(k));
                    rows.push(row.with("Fit best", Act::FitBest(k)).with("Clear", Act::ClearFit(k)));
                }
            }
            // The craft of the base a mission leaves from (see `launch`).
            Tab::Launch => rows = self.launch_rows(def),
            Tab::Configs => rows = self.config_rows(def),
            Tab::Probes => rows = self.probe_rows(def),
            // What goes in the chosen hard point.
            Tab::Fit => {
                let Some((k, kind, n)) = self.chosen_point(def) else {
                    return Some(vec![Row::new("No craft here".into(), Act::None)]);
                };
                let now = fitted(&c.craft[k], &kind, n);
                for i in c.fitting_items(def, k, &kind) {
                    let it = &def.items[i];
                    let have = self.campaign.stock_at(self.base, i);
                    let mut row =
                        Row::new(it.name.clone(), Act::Fit(i)).cells(vec![it.name.clone(), have.to_string()]).detail({
                            let mut text = format!("{}\n{have} in store", it.name);
                            if it.range > 0 {
                                text += &format!("\nReaches {} systems from base", it.range);
                            }
                            if it.endurance > 0.0 {
                                let hours = it.endurance.max(def.flights.endurance.unwrap_or(0.0));
                                text += &format!("\nFuel for {hours:.0} hours");
                            }
                            text
                        });
                    row.icon = Some(i);
                    row.things = vec![format!("items.{}", it.id)];
                    rows.push(row);
                }
                if let Some(i) = now {
                    let mut row = Row::new(format!("Remove {}", def.items[i].name), Act::Unfit);
                    row.icon = Some(i);
                    row.things = vec![format!("items.{}", def.items[i].id)];
                    rows.push(row);
                }
                if rows.is_empty() {
                    rows.push(Row::new(format!("Nothing in store for this {kind} point"), Act::None));
                }
            }
            // The roster: name, assignment, state.
            Tab::Pilots => {
                for (pi, p) in c.pilots.iter().enumerate().filter(|(_, p)| p.state != PilotState::Dead) {
                    let craft = p.craft.and_then(|k| c.craft.get(k)).map(|k| k.name.clone());
                    let state = match p.state {
                        PilotState::Injured(until) => {
                            format!("Injured, {:.0} days", ((until - c.hours) / 24.0).max(0.0).ceil())
                        }
                        PilotState::Arriving => "On the way".into(),
                        _ if p.training => "In training".into(),
                        _ => craft.unwrap_or_else(|| "Unassigned".into()),
                    };
                    let rank = def.pilots.as_ref().and_then(|r| r.ranks.get(Campaign::rank(def, p)));
                    let rank = rank.map(|r| r.0.replace('_', " ")).unwrap_or_default();
                    let mut detail =
                        format!("{} {}\n{state}\nKills {}   Missions {}", rank, p.name, p.kills, p.missions);
                    if let Some(r) = &def.pilots {
                        for ((name, _), v) in r.stats.iter().zip(&p.stats) {
                            detail += &format!("\n{} {v:.0}", name.replace('_', " "));
                        }
                        detail += &format!("\nSalary {}", money(Campaign::salary(def, p) as f64));
                    }
                    rows.push(
                        Row::new(p.name.clone(), Act::PutInCraft(pi))
                            .with("Unassign", Act::TakeOut(pi))
                            .with("Train", Act::Train(pi, !p.training))
                            .with("Dismiss", Act::Dismiss(pi))
                            .with("Rename", Act::RenamePilot(pi))
                            .cells(vec![format!("{rank} {}", p.name), state])
                            .detail(detail.trim_start().to_string())
                            .order(Product::Pilot(pi))
                            .pictured(face_picture(def, p)),
                    );
                }
            }
            Tab::Recruits => {
                let rules = def.pilots.as_ref();
                for (i, p) in c.recruits.iter().enumerate() {
                    let fee = Campaign::hire_fee(def, p);
                    let mut detail = p.name.clone();
                    for ((name, _), v) in rules.map(|r| r.stats.as_slice()).unwrap_or_default().iter().zip(&p.stats) {
                        detail += &format!("\n{} {v:.0}", name.replace('_', " "));
                    }
                    detail += &format!("\nFee {}", money(fee as f64));
                    let row = Row::new(p.name.clone(), Act::Hire(i)).pictured(face_picture(def, p));
                    let row = row.order(Product::Pilot(i));
                    rows.push(row.cells(vec![p.name.clone(), money(fee as f64)]).detail(detail));
                }
                if rows.is_empty() {
                    rows.push(Row::new("No recruits".into(), Act::None));
                }
            }
            Tab::Transfer if crate::campaign::haulage::carriers(def).is_some() => rows = self.origin_rows(def),
            Tab::Shipments => rows = self.shipment_rows(def),
            // The base's store: name, quantity, the order, then the price or the size.
            Tab::Sell | Tab::Transfer => {
                // In the order things came, then what only the supply chain brought.
                let stock = c.bases.get(self.base).map(|b| b.stock.as_slice()).unwrap_or_default();
                let mut here: Vec<usize> = stock.iter().map(|(i, _)| *i).collect();
                here.extend((0..def.items.len()).filter(|i| !stock.iter().any(|(j, _)| j == i)));
                for i in here {
                    let n = c.on_hand(def, self.base, i);
                    if n == 0 {
                        continue;
                    }
                    let it = &def.items[i];
                    let last = if self.tab == Tab::Sell { money(c.sale_price(def, i)) } else { format!("{}", it.size) };
                    let row = Row::new(it.name.clone(), Act::None).order(Product::Item(i));
                    rows.push(row.cells(vec![it.name.clone(), n.to_string(), String::new(), last]));
                }
                // The craft standing here, each with what it carries.
                for (k, x) in c.craft.iter().enumerate().filter(|(_, x)| x.base == self.base && x.away.is_none()) {
                    let value = c.craft_value(def, k);
                    if self.tab == Tab::Sell && value > 0.0 {
                        let row = Row::new(x.name.clone(), Act::None).order(Product::Craft(k));
                        rows.push(row.cells(vec![x.name.clone(), "1".into(), String::new(), money(value)]));
                    }
                }
                if rows.is_empty() {
                    rows.push(Row::new("The store is empty".into(), Act::None));
                }
            }
            // The base's production queue: the first job is worked on.
            Tab::Production => {
                let jobs = c.bases.get(self.base).map(|b| b.jobs.as_slice()).unwrap_or_default();
                let shares = c.job_shares(def).into_iter().nth(self.base).unwrap_or_default();
                for (ji, j) in jobs.iter().enumerate() {
                    let what = match j.product {
                        Product::Item(i) => def.items[i].name.clone(),
                        Product::Hull(h) => def.hulls[h].name.clone(),
                        Product::Pilot(_) | Product::Craft(_) => "pilot".into(),
                    };
                    let sooner = if ji > 0 { Act::RaiseJob(ji) } else { Act::None };
                    let mut text = format!("{} x {what}", j.count);
                    let state = making::progress(c, def, self.base, ji);
                    let mut left = format!("{text}: {state}");
                    let mut row = Row::new(String::new(), sooner).with("Cancel", Act::CancelJob(ji));
                    if let Some(p) = &def.priorities {
                        let share = shares.get(ji).copied().unwrap_or(0.0) * 100.0;
                        let level = p.levels.get(j.priority).map_or("", |(name, _)| name.as_str());
                        text += &format!(" - {level}, {share:.0}%");
                        left += &format!("\nPriority: {level}; {share:.0}% of the workers are on it");
                        row = row.with("Priority", Act::NextPriority(ji));
                    }
                    row.text = format!("{text} - {state}");
                    rows.push(row.detail(left));
                }
                if rows.is_empty() {
                    rows.push(Row::new("Nothing is being made".into(), Act::None));
                }
            }
            _ => return None,
        }
        Some(rows)
    }

    /// The acts this module adds (`None`: another act).
    pub(super) fn form_act(&mut self, def: &StrategyDef, act: Act) -> Option<Result<(), String>> {
        Some(match act {
            Act::ApplyConfig(i) => match self.chosen_craft() {
                Some(k) => self.campaign.apply_config(def, k, i).map(|missing| {
                    if !missing.is_empty() {
                        self.say(format!("Not in store: {}", missing.join(", ")));
                    }
                }),
                None => Err("choose a craft first".into()),
            },
            Act::DeleteConfig(i) => self.campaign.delete_config(i),
            Act::RenamePilot(p) => {
                self.ask_name(naming::Naming::Pilot(p));
                Ok(())
            }
            Act::Fit(item) => match self.chosen_point(def) {
                Some((k, kind, n)) => {
                    let done = self.campaign.fit_point(def, k, &kind, n, Some(item));
                    let words = &def.words.part_loaded;
                    if done.is_ok() && !words.is_empty() && self.campaign.short_of(k, item) > 0 {
                        self.waiting.push_back((words.clone(), NoticeKind::Other, None));
                    }
                    done
                }
                None => Err("choose a craft first".into()),
            },
            Act::Unfit => match self.chosen_point(def) {
                Some((k, kind, n)) => self.campaign.fit_point(def, k, &kind, n, None),
                None => Err("choose a craft first".into()),
            },
            Act::ClearFit(k) => self.campaign.clear_fit(def, k),
            Act::PutInCraft(p) => match (self.chosen_craft(), self.campaign.pilots.get(p).map(|p| p.state)) {
                (Some(k), _) if self.campaign.is_transport(def, k) => Err("a transport has its own crew".into()),
                (Some(k), Some(PilotState::Ready)) => {
                    self.campaign.assign(p, Some(k));
                    Ok(())
                }
                (None, _) => Err("choose a craft first".into()),
                _ => Err("this pilot is not fit to fly".into()),
            },
            Act::TakeOut(p) if p < self.campaign.pilots.len() => {
                self.campaign.assign(p, None);
                Ok(())
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_form_keeps_quantities_within_limits() {
        let mut o = Order::default();
        let (a, b) = (Product::Item(0), Product::Hull(0));
        o.change(a, 5, 3);
        o.change(b, 1, MOST);
        assert_eq!((o.count(a), o.count(b)), (3, 1), "no more than there are");
        o.change(a, -10, 3);
        assert_eq!((o.count(a), o.lines.len()), (0, 1), "a line at 0 leaves the form");
    }

    #[test]
    fn a_layout_puts_the_hard_points_on_their_sockets() {
        let hull = |sockets: &[Option<(String, usize)>]| {
            use crate::content::strategy::tests::{build, SAMPLE};
            let (def, errors) = build(SAMPLE);
            let mut hull = def.unwrap_or_else(|| panic!("{errors:?}")).hulls[0].clone();
            hull.slots = vec![("beam".into(), 2), ("missile".into(), 1)];
            hull.sockets = vec![("w".to_string(), sockets.to_vec())];
            hull
        };
        let at = |v: &[Option<(String, usize)>]| -> Vec<String> {
            v.iter().map(|p| p.as_ref().map_or("-".into(), |(k, n)| format!("{k}{n}"))).collect()
        };
        assert_eq!(
            at(&ring_points(&hull(&[]), Some("other"), &[])),
            ["beam0", "beam1", "missile0"],
            "no layout: in order"
        );
        let on = |kind: &str, n: usize| Some((kind.to_string(), n));
        let h = hull(&[None, on("beam", 1), None, on("beam", 0), on("missile", 3)]);
        assert_eq!(at(&ring_points(&h, Some("w"), &[])), ["-", "beam1", "-", "beam0", "-", "missile0"]);
        assert_eq!(at(&ring_points(&h, Some("w"), &["beam".into()])), ["-", "beam1", "-", "beam0", "-"]);
    }

    #[test]
    fn hard_points_are_counted_within_the_kinds_a_list_shows() {
        let slots = [("beam".to_string(), 2), ("shield".to_string(), 1), ("missile".to_string(), 1)];
        let weapons = hard_points(&slots, &["beam".to_string(), "missile".to_string()]);
        assert_eq!(weapons, [("beam".to_string(), 0), ("beam".to_string(), 1), ("missile".to_string(), 0)]);
        assert_eq!(hard_points(&slots, &[]).len(), 4, "no kinds: every hard point");
    }

    /// Whatever can be fitted in the default campaign has a model of its own for its socket, and a
    /// picture made for one item goes before its model.
    #[test]
    fn everything_that_can_be_fitted_has_a_model_of_its_own() {
        let content = crate::content::Content::load(&crate::content::ContentConfig {
            pack_dirs: crate::content::checkout_dirs(),
            no_original: true,
            ..Default::default()
        })
        .unwrap();
        let def = content.rules.strategy.as_ref().unwrap();
        let fits = |i: &&crate::content::strategy::Item| {
            def.hulls.iter().any(|h| h.slots.iter().any(|(kind, _)| *kind == i.kind))
        };
        let mut style = crate::content::screens::ListStyle::default();
        let mut seen = std::collections::HashMap::new();
        for item in def.items.iter().filter(fits) {
            let model = item.shows.clone().unwrap_or_else(|| panic!("{} has no model", item.id));
            assert!(model_of(&content.rules, &style, item).is_some(), "{}: no model set '{model}'", item.id);
            if let Some(other) = seen.insert(model, item.id.clone()) {
                panic!("{} and {other} look the same", item.id);
            }
        }
        assert!(seen.len() >= 18, "{}", seen.len());
        let item = def.items.iter().find(|i| i.id == "blaster").unwrap();
        style.slot_icons.push(("beam".into(), "a.png".into()));
        assert!(model_of(&content.rules, &style, item).is_some(), "a picture of the kind is for those without");
        style.slot_icons.push(("blaster".into(), "b.png".into()));
        assert!(model_of(&content.rules, &style, item).is_none());
    }
}
