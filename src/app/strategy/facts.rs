//! # Lists about a base and its research
//!
//! Another child of the strategy screen, beside `forms`: the rows that tell the player
//! about the current base (its modules, its state, what it costs a month) and about the
//! topics it can research, and the two controls that choose a base: the **drop-down** and
//! the **object menu** a map click opens.

use super::*;

/// What a 3D view of a base points out (`overlay(<mode>)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overlay {
    #[default]
    Normal,
    Defences,
    Damage,
}

/// The heading of the known topics no encyclopaedia entry is about, and of entries without
/// a `category:`.
pub(super) const GENERAL: &str = "General";

/// Whether an encyclopaedia entry is about topic `t` (which then has no row of its own).
fn has_entry(def: &StrategyDef, t: usize) -> bool {
    def.story.encyclopaedia.iter().any(|e| e.topic.as_deref() == Some(def.research[t].id.as_str()))
}

/// The topic that a page is about, when it is a topic's.
fn page_topic(page: Option<Page>) -> Option<usize> {
    match page {
        Some(Page::Topic(t)) => Some(t),
        _ => None,
    }
}

/// The base's working defence modules, a line for each kind: "2 x Laser turret".
fn defences(c: &Campaign, def: &StrategyDef, b: &crate::campaign::Base, groups: &[String]) -> Vec<String> {
    let mut kinds: Vec<(usize, u32)> = Vec::new();
    for m in b.modules.iter().filter(|m| m.working(c.hours) && groups.contains(&def.modules[m.module].group)) {
        match kinds.iter_mut().find(|(k, _)| *k == m.module) {
            Some((_, n)) => *n += 1,
            None => kinds.push((m.module, 1)),
        }
    }
    let text: Vec<String> = kinds.iter().map(|(k, n)| format!("{n} x {}", def.modules[*k].name)).collect();
    if text.is_empty() {
        vec!["none".into()]
    } else {
        text
    }
}

/// The outpost nearest to base `base`, and its system.
fn nearest_outpost(c: &Campaign, base: usize) -> Option<String> {
    let at = c.base_pos(base);
    let far = |s: usize| {
        let p = c.systems[s].pos;
        (p[0] - at[0]).hypot(p[1] - at[1])
    };
    let o = c.outposts.iter().min_by(|a, b| far(a.system).total_cmp(&far(b.system)))?;
    Some(format!("{} system", c.systems[o.system].name))
}

/// A craft's state in a word or two: out, sound, or what is damaged most and, at home, how many
/// days its repair still takes.
pub(super) fn craft_state(def: &StrategyDef, cr: &crate::campaign::Craft, sound: &str) -> String {
    if cr.away.is_some() {
        return "away".into();
    }
    if cr.adrift {
        return "engine out".into();
    }
    let days = cr.repair_days(def).map_or(String::new(), |d| format!(", {:.0} d", d.ceil()));
    // (Fractions: hull, shields, armour. The hull is what matters, so it goes before the armour.)
    match cr.condition {
        Some(v) if v[0] >= 0.995 && v[3].min(v[4]) < 0.995 => format!("armour {:.0}%{days}", v[3].min(v[4]) * 100.0),
        Some(v) => format!("hull {:.0}%{days}", v[0] * 100.0),
        None if !cr.wear.is_empty() => format!("parts hurt{days}"),
        None => sound.into(),
    }
}

impl StrategyScreen {
    /// The databank's headings with something under them, in the order in which all its entries
    /// give them (so one does not move when an earlier entry is opened), then the topics'.
    pub(super) fn categories(&mut self, def: &StrategyDef) -> Vec<String> {
        let entries = &def.story.encyclopaedia;
        let of_entry = |k: usize| entries[k].category.as_deref().unwrap_or(GENERAL);
        let of_topic = |t: usize| def.research[t].category.as_deref().unwrap_or(GENERAL);
        let topics = (0..def.research.len()).filter(|&t| self.campaign.known[t] && !has_entry(def, t));
        let mut used: Vec<&str> = topics.map(of_topic).collect();
        used.extend(self.campaign.open_entries(def).into_iter().map(of_entry));
        // A button's heading is there even while nothing under it is known.
        used.extend(self.heading.as_deref());
        let all = (0..entries.len()).map(of_entry).chain((0..def.research.len()).map(of_topic));
        let mut out: Vec<String> = Vec::new();
        for c in all.chain(self.heading.as_deref()) {
            if used.contains(&c) && !out.iter().any(|x| x == c) {
                out.push(c.to_string());
            }
        }
        out
    }

    /// The item, craft or module a row is about, as the rules name it (`items.blaster`).
    pub(super) fn thing(&self, def: &StrategyDef, row: &Row) -> Option<String> {
        let c = &self.campaign;
        let item = |i: usize| def.items.get(i).map(|x| format!("items.{}", x.id));
        let module = |m: usize| def.modules.get(m).map(|x| format!("modules.{}", x.id));
        let craft = |k: usize| c.craft.get(k).and_then(|x| def.hulls.get(x.hull)).map(|h| format!("hulls.{}", h.id));
        let product = |p: Product| match p {
            Product::Item(i) => item(i),
            Product::Hull(h) => def.hulls.get(h).map(|x| format!("hulls.{}", x.id)),
            Product::Pilot(_) => None,
            Product::Craft(k) => craft(k),
        };
        let by_act = |a: Act| match a {
            Act::Buy(p, _) | Act::Make(p, _) => product(p),
            Act::Sell(i) | Act::Fit(i) | Act::Probe(i) => item(i),
            Act::Build(m) | Act::BuildAt(m, _) => module(m),
            Act::Dismantle(m) | Act::Repair(m) => {
                let base = c.bases.get(self.base)?;
                module(base.modules.get(m)?.module)
            }
            Act::FitBest(k) | Act::ClearFit(k) | Act::Pick(k) | Act::AssignPilot(k) => craft(k),
            _ => None,
        };
        let named = row.order.and_then(product).or_else(|| row.about.and_then(by_act));
        named.or_else(|| row.acts.iter().find_map(|(_, a)| by_act(*a))).or_else(|| row.icon.and_then(item))
    }

    /// The databank's page about a thing: the entry that says so (`about:`), else the topic
    /// that unlocked it. `None`: nothing is known of it yet.
    pub(super) fn page_about(&mut self, def: &StrategyDef, thing: &str) -> Option<Page> {
        let says = |k: &usize| def.story.encyclopaedia[*k].about.iter().any(|a| a == thing);
        let entry = self.campaign.open_entries(def).into_iter().find(says).map(Page::Entry);
        entry.or_else(|| def.unlocked_by(thing).filter(|&t| self.campaign.known[t]).map(Page::Topic))
    }

    /// Opens the databank at what was right-clicked this frame, if anything was.
    pub(super) fn open_looked_up(&mut self, ctx: &AppContext, def: &StrategyDef) {
        let Some(thing) = self.look_up.take() else { return };
        let Some(page) = self.page_about(def, &thing) else {
            self.say("There is no entry about that yet");
            return;
        };
        // The campaign's own screen with the databank on it, remembering this one; or the
        // testbed's panel.
        let shows = |s: &&crate::content::screens::ScreenLayout| {
            s.items.iter().any(|w| w.source.as_deref().and_then(tab_of) == Some(Tab::Databank))
        };
        let screen = ctx.content.rules.screens.iter().find(shows).map(|s| s.id.clone());
        match (self.history.as_mut().filter(|_| !self.testbed), screen) {
            (Some(h), Some(id)) => h.push(&id),
            _ => self.tab = Tab::Databank,
        }
        self.entry_about = Some(page);
    }

    /// The databank under its current heading: each entry's text in the detail box and its
    /// picture beside it.
    fn databank_rows(&mut self, def: &StrategyDef) -> Vec<Row> {
        let headings = self.categories(def);
        // Called for one page (`entry_about`): its heading, and below its row.
        let about = self.entry_about.take();
        let entry = about.and_then(|page| match page {
            Page::Entry(k) => Some(k),
            Page::Topic(t) => {
                let id = &def.research[t].id;
                let open = self.campaign.open_entries(def);
                open.into_iter().find(|&k| def.story.encyclopaedia[k].topic.as_ref() == Some(id))
            }
        });
        if about.is_some() {
            let e = entry.map(|k| &def.story.encyclopaedia[k]);
            let heading = match (e, page_topic(about)) {
                (None, Some(t)) => def.research[t].category.as_deref(),
                (e, _) => e.and_then(|e| e.category.as_deref()),
            };
            let heading = heading.unwrap_or(GENERAL);
            self.category = headings.iter().position(|h| h == heading).unwrap_or(self.category);
        }
        self.category = self.category.min(headings.len().saturating_sub(1));
        self.category_name = headings.get(self.category).cloned().unwrap_or_default();
        let mut rows = Vec::new();
        for k in self.campaign.open_entries(def) {
            let e = &def.story.encyclopaedia[k];
            if e.category.as_deref().unwrap_or(GENERAL) == self.category_name {
                let mut row = Row::new(e.title.clone(), Act::None).detail(e.text.clone());
                row.picture = e.picture.clone();
                row.shows = e.shows.clone();
                row.things = e.about.clone();
                rows.push(row);
            }
        }
        for t in (0..def.research.len()).filter(|&t| self.campaign.known[t] && !has_entry(def, t)) {
            let r = &def.research[t];
            if r.category.as_deref().unwrap_or(GENERAL) == self.category_name {
                let mut row = Row::new(r.name.clone(), Act::None).detail(r.findings().to_string());
                row.about = Some(Act::Research(t));
                // (What it unlocked may have a page of its own, with its figures.)
                let told = |u: &String| def.story.encyclopaedia.iter().any(|e| e.about.contains(u));
                row.things = r.unlocks.iter().filter(|u| !told(u)).cloned().collect();
                rows.push(row);
            }
        }
        if let Some(page) = about {
            let title = match (entry, page) {
                (Some(k), _) | (None, Page::Entry(k)) => &def.story.encyclopaedia[k].title,
                (None, Page::Topic(t)) => &def.research[t].name,
            };
            if let Some(k) = rows.iter().position(|r| &r.text == title) {
                self.list.selected = k;
            }
        }
        if rows.is_empty() {
            rows.push(Row::new("No entries yet".into(), Act::None));
        }
        rows
    }

    /// The rows of the lists this module adds (`None`: another list).
    pub(super) fn fact_rows(&mut self, def: &StrategyDef) -> Option<Vec<Row>> {
        if self.tab == Tab::Databank {
            return Some(self.databank_rows(def));
        }
        // What needs the campaign mutably (conditions may roll dice) is asked first.
        let here = self.base < self.campaign.bases.len();
        let mut topics = Vec::new();
        let mut rates = Vec::new();
        let mut early = Vec::new();
        let mut plans = Vec::new();
        match self.tab {
            Tab::Topics if here => {
                topics = self.campaign.researchable(def);
                early = self.campaign.glimpsed(def);
                let here = self.base;
                rates = topics.iter().map(|&t| (t, self.campaign.topic_rate(def, here, t))).collect();
            }
            Tab::Construct => {
                plans = (0..def.modules.len())
                    .filter(|&m| self.campaign.available(def, &format!("modules.{}", def.modules[m].id)))
                    .collect();
            }
            _ => {}
        }
        let c = &self.campaign;
        let base = c.bases.get(self.base);
        let mut rows = Vec::new();
        let line = |a: &str, b: String| Row::new(format!("{a} {b}"), Act::None).cells(vec![a.into(), b]);
        match (self.tab, base) {
            (Tab::Topics, Some(b)) => {
                // What this base is working on comes first, so the screen opens on it.
                topics.sort_by_key(|t| (!b.in_labs(*t), !b.studies(*t)));
                for t in topics {
                    let r = &def.research[t];
                    let (done, here) = (c.progress[t], b.studies(t));
                    let rate = rates.iter().find(|(x, _)| *x == t).map_or(0.0, |(_, r)| *r);
                    let elsewhere = c.bases.iter().find(|x| x.studies(t)).map(|x| x.name.as_str());
                    let state = match elsewhere {
                        _ if here => "in progress".to_string(),
                        Some(name) => format!("in progress at {name}"),
                        None => "available".into(),
                    };
                    let time = if rate > 0.0 {
                        let days = ((r.size - done).max(0.0) / rate / 24.0).ceil();
                        format!("{days:.0} days")
                    } else {
                        "no laboratory at work here".into()
                    };
                    let mark = if here { "> " } else { "" };
                    let part = if done > 0.0 { format!(" - {:.0}%", 100.0 * done / r.size) } else { String::new() };
                    let mut detail =
                        format!("{}\nStatus: {state}\nSize: {:.0} of {:.0}\nTime left: {time}", r.name, done, r.size);
                    if !r.description.is_empty() {
                        detail += &format!("\n{}", r.description);
                    }
                    let mut row = Row::new(format!("{mark}{}{part}", r.name), Act::Research(t)).detail(detail);
                    // Its databank picture, so the screen shows what is being looked into.
                    let entry = def.story.encyclopaedia.iter().find(|e| e.topic.as_deref() == Some(r.id.as_str()));
                    row.picture = entry.and_then(|e| e.picture.clone());
                    rows.push(row);
                }
                // What lies on the bench and waits for the scientists to know more.
                for t in early {
                    let r = &def.research[t];
                    let text = r.early.as_ref().map_or("", |(_, text)| text.as_str());
                    let state = &def.words.lab_early;
                    let detail = format!("{}\nStatus: {}\n{text}", r.name, state.to_lowercase());
                    let mut row = Row::new(format!("{} - {}", r.name, state.to_lowercase()), Act::None).detail(detail);
                    row.about = Some(Act::Research(t));
                    rows.push(row);
                }
                if rows.is_empty() {
                    rows.push(Row::new("No research available".into(), Act::None));
                }
            }
            // The base's modules: name, state.
            (Tab::Modules, Some(b)) => {
                for (mi, m) in b.modules.iter().enumerate() {
                    let md = &def.modules[m.module];
                    let days = (m.ready_at - c.hours) / 24.0;
                    let state = if m.wrecked {
                        "wrecked".to_string()
                    } else if days > 0.0 {
                        format!("{:.0} days to complete", days.ceil())
                    } else if let Some((_, at)) = m.upgrade {
                        format!("upgrade, {:.0} days", ((at - c.hours) / 24.0).ceil())
                    } else {
                        "working".into()
                    };
                    let effects: Vec<String> =
                        md.effects.iter().map(|(k, v)| format!("{} {v}", k.replace('_', " "))).collect();
                    let detail = format!(
                        "{}\n{state}\n{}\nUpkeep {} a month",
                        md.name,
                        effects.join(", "),
                        money(md.maintenance as f64)
                    );
                    let mut row = Row::new(format!("{} - {state}", md.name), Act::None)
                        .cells(vec![md.name.clone(), state])
                        .detail(detail);
                    row.about = Some(Act::Dismantle(mi));
                    if m.wrecked {
                        row = row.with("Repair", Act::Repair(mi));
                    }
                    rows.push(row.with("Dismantle", Act::Dismantle(mi)));
                }
            }
            // The base at a glance.
            (Tab::BaseInfo, Some(b)) => {
                let bt = &def.base_types[b.base_type];
                let place = match b.ship {
                    Some(_) => fleet::whereabouts(c, def, self.base),
                    None => format!("{} system", c.systems[b.system].name),
                };
                rows.push(line("Location", place));
                if b.ready_at > c.hours {
                    rows.push(line("Ready in", format!("{:.0} days", ((b.ready_at - c.hours) / 24.0).ceil())));
                }
                if bt.hull > 0.0 {
                    rows.push(line("Hull", format!("{:.0} of {:.0}", b.hull, bt.hull)));
                }
                if let Some(v) = bt.view.as_ref().filter(|v| !v.defences.is_empty()) {
                    // One line for each kind; the first names what they are.
                    for (k, text) in defences(c, def, b, &v.defences).into_iter().enumerate() {
                        rows.push(line(if k == 0 { "Defences" } else { "" }, text));
                    }
                }
                if let Some(o) = nearest_outpost(c, self.base) {
                    rows.push(line("Nearest outpost", o));
                }
                rows.push(line("Sensors", format!("{:.0}", c.sensor_range(def, self.base))));
                let craft = c.craft.iter().filter(|x| x.base == self.base).count();
                rows.push(line("Hangar", format!("{craft} of {} bays", c.hangar(def, self.base))));
                rows.push(line("Store", self.value(def, "store")));
                let pilots = c.pilots.iter().filter(|p| p.state != PilotState::Dead).count();
                rows.push(line("Quarters", format!("{pilots} of {} pilots", c.quarters(def))));
                rows.push(line("Research", tabs::in_hand(def, b)));
                rows.push(line("Jobs", format!("{} in production", b.jobs.len())));
            }
            // The craft that live here: name, pilot, state; the rest of each below the list.
            (Tab::BaseShips, Some(_)) => {
                for (k, cr) in c.craft.iter().enumerate().filter(|(_, cr)| cr.base == self.base) {
                    let state = craft_state(def, cr, &def.words.sound);
                    let pilot = c.flown_by(def, k, "no pilot");
                    let fit = cr.fit.iter().map(|(_, i)| def.items[*i].name.as_str()).collect::<Vec<_>>().join(", ");
                    let fit = if fit.is_empty() { "Standard fit".to_string() } else { fit };
                    let detail =
                        format!("{} - {}\nPilot: {pilot}\nState: {state}\n{fit}", cr.name, def.hulls[cr.hull].name);
                    rows.push(
                        Row::new(format!("{} - {pilot} - {state}", cr.name), Act::None)
                            .cells(vec![cr.name.clone(), pilot, state])
                            .detail(detail),
                    );
                }
                if rows.is_empty() {
                    rows.push(Row::new("No ships".into(), Act::None));
                }
            }
            // The store: each item, how many, the space they take; the total last.
            (Tab::BaseStock, Some(b)) => {
                for (i, n) in b.stock.iter().filter(|(_, n)| *n > 0) {
                    let it = &def.items[*i];
                    let space = format!("{:.0}", it.size * *n as f32);
                    rows.push(
                        Row::new(format!("{}: {n}", it.name), Act::None)
                            .cells(vec![it.name.clone(), n.to_string(), space.clone()])
                            .detail(format!("{}\n{n} in store, taking {space} of the space", it.name)),
                    );
                }
                let (cap, used) = c.storage(def, self.base);
                let total = cap.map_or(format!("{used:.0}"), |cap| format!("{used:.0} of {cap:.0}"));
                rows.push(Row::new(format!("Space used: {total}"), Act::None).cells(vec![
                    "Space used".into(),
                    total,
                    String::new(),
                ]));
            }
            // What the base costs a month, as the month's end charges it.
            (Tab::BaseCosts, Some(b)) => {
                let first = rows.len();
                let mut total = 0.0;
                let mut add = |rows: &mut Vec<Row>, name: String, cost: f32| {
                    if cost > 0.0 {
                        total += cost as f64;
                        rows.push(line(&name, money(cost as f64)));
                    }
                };
                for m in b.modules.iter().filter(|m| m.working(c.hours)) {
                    let md = &def.modules[m.module];
                    add(&mut rows, md.name.clone(), md.maintenance);
                }
                for cr in c.craft.iter().filter(|x| x.base == self.base) {
                    add(&mut rows, cr.name.clone(), def.hulls[cr.hull].upkeep);
                }
                // Pilots belong to the campaign, not to a base: the ones flying from here, and at
                // the first base those without a craft, who are paid as well.
                for p in c.pilots.iter().filter(|p| p.state != crate::campaign::PilotState::Dead) {
                    if p.craft.and_then(|k| c.craft.get(k)).map_or(0, |x| x.base) == self.base {
                        add(&mut rows, p.name.clone(), Campaign::salary(def, p));
                    }
                }
                // First, where a long list cannot push it off the page.
                rows.insert(first, line("Total a month", money(total)));
            }
            // The modules that can be built: name, cost, days.
            (Tab::Construct, Some(_)) => {
                for m in plans {
                    let md = &def.modules[m];
                    let (cost, time) = self.campaign.module_price(def, self.base, m);
                    let days = format!("{:.0}", time / 24.0);
                    let old = self.campaign.module_to_upgrade(def, self.base, m);
                    let old = old.map(|k| &def.modules[self.campaign.bases[self.base].modules[k].module].name);
                    let how = old
                        .map(|n| format!(". Upgrade of the {n}, which works until it is ready."))
                        .unwrap_or_default();
                    let effects: Vec<String> =
                        md.effects.iter().map(|(k, v)| format!("{} {v}", k.replace('_', " "))).collect();
                    rows.push(
                        Row::new(md.name.clone(), Act::Build(m))
                            .cells(vec![md.name.clone(), money(cost as f64), days])
                            .detail(format!(
                                "{} ({}) {}{how}",
                                md.name,
                                md.group.replace('_', " "),
                                effects.join(", ")
                            )),
                    );
                }
            }
            (
                Tab::Topics
                | Tab::Modules
                | Tab::BaseInfo
                | Tab::BaseShips
                | Tab::BaseStock
                | Tab::BaseCosts
                | Tab::Construct,
                None,
            ) => {
                rows.push(Row::new("No base".into(), Act::None));
            }
            _ => return None,
        }
        Some(rows)
    }

    /// The menu of a map object clicked twice (or a site chosen for a new base): its
    /// details, and all it can be asked to do as buttons.
    pub(super) fn object_menu(&mut self, ctx: &AppContext, def: &StrategyDef, input: &Input) {
        self.price_bases(def);
        if self.object_box(ctx, def, input).is_some() {
            return;
        }
        let (title, text, mut acts) = self.info(def);
        // The message box holds a few buttons; the testbed's panels have the rest.
        acts.truncate(5);
        let mut labels: Vec<&str> = acts.iter().map(|(l, _)| l.as_str()).collect();
        labels.push(if matches!(self.sel, Some(Sel::Craft(_))) { "Continue" } else { "Close" });
        let Some(k) = ask(ctx, input, "contact", &title, &text, &labels) else { return };
        self.menu_open = false;
        self.placing = false;
        if let Some((_, act)) = acts.get(k) {
            self.act(def, *act);
        }
    }

    /// The open drop-down's list under its box, over everything else on the screen: a click
    /// on a base takes it, a click anywhere closes the list.
    pub(super) fn draw_dropdown(
        &mut self,
        ctx: &AppContext,
        def: &StrategyDef,
        wd: &crate::content::screens::WidgetDef,
        layout: &crate::hud::Layout,
        input: &Input,
    ) {
        let ui = &ctx.ui;
        let row = wd.rect[3].max(14.0);
        let bases: Vec<usize> = (0..self.campaign.bases.len()).filter(|&b| self.campaign.workplace(def, b)).collect();
        let n = bases.len();
        let all = layout.rect([wd.rect[0], wd.rect[1] + wd.rect[3], wd.rect[2], row * n as f32]);
        draw_rectangle(all[0], all[1], all[2], all[3], Color::new(0.0, 0.0, 0.0, 0.92));
        ui.focus.layer("dropdown");
        let mut glyphs = std::mem::take(&mut self.glyphs);
        for (k, &b) in bases.iter().enumerate() {
            let r = [wd.rect[0], wd.rect[1] + wd.rect[3] + row * k as f32, wd.rect[2], row];
            let sr = layout.rect(r);
            ui.focus.spot_at(sr, b == self.base);
            if widgets::contains(sr, input.mouse) {
                draw_rectangle(sr[0], sr[1], sr[2], sr[3], ui.colour("highlight"));
                if input.clicked {
                    self.base = b;
                }
            }
            let name = &self.campaign.bases[b].name;
            match wd.font.as_deref().and_then(|f| ui.sheet(f)) {
                Some(sheet) => {
                    glyphs.clear();
                    let (align, r) = (text::Align::parse(&wd.align), r.map(|v| v as i32));
                    let shown = caption::ellipsize(&sheet.face(), name, r[2]);
                    text::draw_text_rect(&sheet.face(), &shown, r, align, false, &mut glyphs);
                    ui.draw_glyphs(sheet, &glyphs, layout, WHITE);
                }
                None => {
                    let size = wd.size * layout.scale;
                    ui.text_in(name, sr[0] + 4.0, sr[1] + sr[3] * 0.5 + size * 0.35, size, ui.colour("text"));
                }
            }
        }
        self.glyphs = glyphs;
        draw_rectangle_lines(all[0], all[1], all[2], all[3], 1.5, ui.colour("border"));
        if input.clicked {
            self.dropdown = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{checkout_dirs, Content, ContentConfig};

    fn screen() -> (Content, StrategyScreen) {
        let config = ContentConfig { pack_dirs: checkout_dirs(), no_original: true, ..Default::default() };
        let content = Content::load(&config).unwrap();
        let def = content.rules.strategy.as_ref().unwrap();
        let s = StrategyScreen::from_campaign(Campaign::new(def, 0, 1));
        (content, s)
    }

    #[test]
    fn a_new_bases_star_is_asked_about_at_the_first_click() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        s.campaign.money = 1e7;
        let star = |s: &StrategyScreen, id: &str| s.campaign.systems.iter().position(|x| x.id == id).unwrap();
        let (ajax, home, far) = (star(&s, "ajax"), star(&s, "mercury_gate"), star(&s, "marrow"));
        let click = |s: &mut StrategyScreen, sel| s.map_answer(def, [0.0, 0.0], sel, false, true);
        s.placing = true;
        // Beside the stars, at our own base and out of reach: no question, and still choosing.
        let whys = [(None, ""), (Some(home), "already a base"), (Some(far), "out of radar range")];
        for (star, why) in whys {
            assert!(click(&mut s, star.map(Sel::System)));
            assert!(s.confirm.is_none() && s.placing && !s.menu_open);
            assert!(s.site_why.as_deref().unwrap_or_default().contains(why), "{:?}", s.site_why);
        }
        // The ringed stars are those the base's radar sees; with too little money there are none.
        s.find_sites(def, def.base_types.iter().position(|t| t.capital.is_none()).unwrap());
        let mut ids: Vec<&str> = s.sites.iter().map(|&i| s.campaign.systems[i].id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["ajax", "cinder", "halley_post", "lantern", "port_meridian"]);
        // A probe's radar opens the star it stands at, once a lane there is charted.
        let vesta = star(&s, "vesta_reach");
        let hq = def.base_types.iter().position(|t| t.capital.is_none()).unwrap();
        assert!(s.campaign.base_site(def, hq, vesta).unwrap_err().contains("radar"));
        s.campaign.probes.list.push(crate::campaign::probes::Probe {
            name: "Test".into(),
            kind: 0,
            pos: s.campaign.systems[vesta].pos,
            dest: s.campaign.systems[vesta].pos,
            corner: None,
            caught: false,
            launched: 0.0,
            expires: 1e9,
            charted: 0,
        });
        s.campaign.base_site(def, hq, vesta).unwrap();
        s.campaign.probes.list.clear();
        s.campaign.money = 1000.0;
        assert!(click(&mut s, Some(Sel::System(ajax))));
        assert!(s.site_why.as_deref().unwrap().contains("not enough money"), "{:?}", s.site_why);
        s.find_sites(def, def.base_types.iter().position(|t| t.capital.is_none()).unwrap());
        assert!(s.sites.is_empty());
        s.campaign.money = 1e7;
        assert!(click(&mut s, Some(Sel::System(ajax))));
        assert!(!s.menu_open, "the question, not the star's details");
        assert_eq!(s.campaign.bases.len(), 1, "nothing is built before the answer");
        let (text, act) = s.confirm.take().unwrap();
        assert!(text.contains("Ajax") && text.contains("1,800,000"), "{text}");
        s.act(def, act);
        assert_eq!(s.campaign.bases.last().unwrap().system, ajax);
        assert!(!s.placing, "the site is chosen");
    }

    #[test]
    fn a_module_is_only_built_after_a_yes() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        s.campaign.money = 1e7;
        let (lab, before) = (def.module("laboratory").unwrap(), s.campaign.bases[0].modules.len());
        let free = |s: &StrategyScreen, k: usize| s.campaign.clone().build_module_at(def, 0, lab, k).is_ok();
        let (slot, taken) = ((0..40).find(|&k| free(&s, k)).unwrap(), (0..40).find(|&k| !free(&s, k)).unwrap());
        // Where it does not fit it is refused at once.
        s.act(def, Act::BuildAt(lab, taken));
        assert!(s.confirm.is_none());
        s.act(def, Act::BuildAt(lab, slot));
        let (text, yes) = s.confirm.take().expect("a question");
        assert!(text.contains(&def.modules[lab].name) && text.contains("Gatehouse") && !text.contains('{'), "{text}");
        assert_eq!((s.campaign.bases[0].modules.len(), s.campaign.money), (before, 1e7), "not built yet");
        s.act(def, yes);
        assert!(s.confirm.is_none(), "asked once");
        assert_eq!(s.campaign.bases[0].modules.len(), before + 1);
        assert_eq!(s.campaign.bases[0].modules.last().unwrap().slot, Some(slot));
        assert_eq!(s.campaign.money, 1e7 - def.modules[lab].cost as f64);
    }

    #[test]
    fn leaving_a_page_with_goods_on_its_form_asks_first() {
        use crate::content::screens::UiAction;
        let (content, mut s) = screen();
        let mut def = content.rules.strategy.clone().unwrap();
        let away = || Some(UiAction::Back);
        s.set_order(&def, Product::Item(0), 1);
        assert_eq!(s.leave_form(&def, away()), away(), "a campaign without the question lets go");
        def.words.ask_leave_form = "Leave?".into();
        assert_eq!(s.leave_form(&def, away()), None, "held back");
        assert!(matches!(s.confirm, Some((_, Act::LeaveForm))));
        assert_eq!(s.leave_form(&def, None), None, "still unanswered");
        s.act(&def, Act::LeaveForm);
        assert!(s.order.lines.is_empty(), "the order is dropped");
        assert_eq!(s.leave_form(&def, None), away(), "and the page is left");
        assert_eq!(s.leave_form(&def, None), None, "once");
    }

    #[test]
    fn everything_the_default_campaign_sells_or_builds_has_a_page_once_it_is_known() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        let things: Vec<String> = def
            .items
            .iter()
            .map(|x| format!("items.{}", x.id))
            .chain(def.hulls.iter().map(|x| format!("hulls.{}", x.id)))
            .chain(def.modules.iter().map(|x| format!("modules.{}", x.id)))
            .collect();
        let mut without = Vec::new();
        for thing in things {
            // (Salvage is not on sale: its entry opens with the first find.)
            let salvage = thing.strip_prefix("items.").and_then(|i| def.item(i));
            let salvage = salvage.is_some_and(|i| def.items[i].kind == "artefact");
            if !salvage && s.campaign.available(def, &thing) && s.page_about(def, &thing).is_none() {
                without.push(thing.clone());
            }
            if let Some(t) = def.unlocked_by(&thing) {
                s.campaign.known[t] = false;
                assert_eq!(s.page_about(def, &thing), None, "{thing} is not known yet");
                s.campaign.known[t] = true;
                assert!(s.page_about(def, &thing).is_some(), "{thing} is known now");
                s.campaign.known[t] = false;
            }
        }
        assert!(without.is_empty(), "offered from the start without a page: {without:?}");
    }

    #[test]
    fn the_default_campaigns_equipment_can_be_made_to_sell() {
        use crate::campaign::{parts_of, production::unit_cost};
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        let l = def.logistics.as_ref().unwrap();
        let price = |id: &str| def.item(id).map_or_else(|| l.trade.material(id), |i| def.items[i].cost);
        for (i, item) in def.items.iter().enumerate().filter(|(_, it)| it.prod_time > 0.0 && it.cost > 0.0) {
            // (A raw material has its trade price, whatever a store's item of that name costs.)
            let each = |id: &str| if l.is_resource(id) { l.trade.material(id) } else { price(id) };
            let parts: f64 = parts_of(def, Product::Item(i)).iter().map(|(id, n)| (each(id) * n) as f64).sum();
            let made = unit_cost(&s.campaign, def, Product::Item(i)) + parts;
            assert!(parts > 0.0, "{} is made from parts", item.id);
            assert!(made < item.sell_price as f64 * 0.8, "{} earns something: {made}", item.id);
            assert!(item.sell_price < item.cost * 0.81, "{} is not bought to be sold", item.id);
        }
        // What can be made on the first day never sells below the most it can cost, at any
        // standing with its makers and however many are sold; and still nobody gains by buying
        // to sell.
        for standing in [-100.0, -40.0, 0.0, 40.0, 70.0, 100.0] {
            for corp in &l.corporations {
                let by = standing - s.campaign.story.standing(&corp.id);
                s.campaign.change_standing(def, &corp.id, by, &mut Vec::new());
            }
            for id in ["blaster", "seeker", "deflector_screen", "steel_plating"] {
                let i = def.item(id).unwrap();
                assert!(def.items[i].sell_floor > 1.0);
                let all = s.campaign.sale_value(def, i, 200) / 200.0;
                let labour = def.items[i].labour as f64;
                let parts: f64 = parts_of(def, Product::Item(i))
                    .iter()
                    .map(|(p, n)| {
                        s.campaign.buy_plan(def, 0, def.item(p).unwrap_or(i), 1).map_or(0.0, |o| {
                            // (A company that refuses to sell leaves no offer: then nobody gets the
                            // parts to make it from, whatever they would cost.)
                            if def.item(p).is_some() && !l.is_resource(p) {
                                o.first().map_or(0.0, |o| o.each) * *n as f64
                            } else {
                                (l.trade.material(p) * n) as f64
                            }
                        })
                    })
                    .sum();
                assert!(all > labour + parts, "{id} at {standing}: {all} for {}", labour + parts);
                let buy = s.campaign.purchase_cost(def, 0, Product::Item(i), 1);
                assert!(s.campaign.sale_price(def, i) < buy, "{id} at {standing}: no money pump ({buy})");
            }
        }
    }

    #[test]
    fn the_market_says_what_nobody_will_sell_and_why() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        let part = def.items[def.item("ray_emitter").unwrap()].name.clone();
        let row = |s: &mut StrategyScreen| {
            let rows = super::super::tabs::market(&mut s.campaign, def, 0);
            let row = rows.into_iter().find(|r| r.cells.iter().any(|c| c.contains(&part))).expect("still listed");
            format!("{:?} {:?}", row.cells, row.detail)
        };
        assert!(!row(&mut s).contains("navailable"));
        let at = s.campaign.story.standing("vulcan");
        s.campaign.change_standing(def, "vulcan", -90.0 - at, &mut Vec::new());
        let now = row(&mut s);
        assert!(now.contains("UNAVAILABLE") && now.contains("Vulcan Armaments refuses to sell"), "{now}");
    }

    #[test]
    fn every_sale_fills_the_market_until_it_is_forgotten() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        let c = &mut s.campaign;
        let wreck = def.item("saucer_wreck").unwrap();
        (0..10).for_each(|_| c.recover_artefact(def, 0, wreck));
        let (first, ten, money) = (c.sale_price(def, wreck), c.sale_value(def, wreck, 10), c.money);
        assert_eq!(first, 8000.0);
        assert!(ten < first * 10.0, "each one sold lowers the next one's price");
        c.sell(def, 0, wreck, 10).unwrap();
        assert_eq!(c.money, money + ten);
        assert!(c.sale_price(def, wreck) < first);
        let back = crate::campaign::save::read(&crate::campaign::save::write(c, def, "x", &[]), def, &[]).unwrap();
        assert_eq!(back.sale_price(def, wreck), c.sale_price(def, wreck), "a save keeps it");
        assert!(back.salvaged.contains(&"saucer_wreck".to_string()), "sold, and still known");
        let hulls = def.topic("saucer_hulls").unwrap();
        assert!(c.researchable(def).contains(&hulls), "the topic stays open");
        for _ in 0..24 * 40 {
            c.advance(def, 1.0);
        }
        assert!(c.sale_price(def, wreck) > first * 0.98, "in a month it is as it was");
    }

    #[test]
    fn what_salvage_opens_can_be_salvaged() {
        let (content, _) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        for id in ["saucer_wreck", "hum_engine", "burnt_disintegrator", "robot_brain"] {
            assert!(
                def.salvage_fits.iter().any(|(_, fit)| fit.iter().any(|(i, _)| i == id)),
                "{id} is found somewhere"
            );
        }
    }

    #[test]
    fn a_row_names_the_thing_it_is_about() {
        let (content, s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        let blaster = def.item("blaster").unwrap();
        let row = |act| Row { acts: vec![("x", act)], ..Row::default() };
        assert_eq!(s.thing(def, &row(Act::Sell(blaster))).as_deref(), Some("items.blaster"));
        let hangar = def.module("hangar").unwrap();
        assert_eq!(s.thing(def, &row(Act::Build(hangar))).as_deref(), Some("modules.hangar"));
        assert_eq!(s.thing(def, &row(Act::Buy(Product::Hull(0), 1))), Some(format!("hulls.{}", def.hulls[0].id)));
        assert_eq!(s.thing(def, &row(Act::None)), None, "a heading is about nothing");
    }

    #[test]
    fn the_databank_turns_to_the_page_asked_for() {
        let (content, mut s) = screen();
        let def = content.rules.strategy.as_ref().unwrap();
        let page = s.page_about(def, "modules.radar").unwrap();
        s.entry_about = Some(page);
        let rows = s.databank_rows(def);
        assert!(rows[s.list.selected].text.contains("Radar dish"), "{}", rows[s.list.selected].text);
        let modules = s.categories(def).iter().position(|c| c == "Station modules");
        assert_eq!(Some(s.category), modules);
    }
}
